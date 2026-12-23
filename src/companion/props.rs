// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 属性机械层：resetprop 写入/删除、备份采样、属性区垃圾回收。

use std::collections::BTreeSet;

use crate::collections::{HashMap, HashSet};
use std::time::Instant;

use log::{info, warn};
use prop_rs_android::{resetprop::ResetProp, sys_prop};

/// 一批全局属性写入，以及结束后的属性区垃圾回收（按 context 记账）。
///
/// `sys_prop::rebuild()` 会把整个属性区读出来、重新排布，再整块覆写回**全局共享**的
/// 活跃映射——所有进程都在并发读它。它唯一的用途是回收垃圾，而写入只会留下两种垃圾：
///
/// - **长值更新**：`update()` 给新值另分配 long buffer，旧 buffer 成为孤儿
///   （`ResetProp::set()` 的返回值 `need_rebuild` 说的就是这个）；
/// - **删除**：`remove()` 只把记录清零，空间不归还，成为空洞。
///
/// inline → inline 的更新、新属性的插入都不产生垃圾，属性区不需要动。所以批次内只把
/// 产生过垃圾的 context 记下来，离开作用域时重建它们；其余被写到的 context 原样保留。
/// 原先每次激活/恢复都把触碰到的**全部** context 无条件重建一遍。
///
/// 为什么不「先扫描、脏了再重建」（`sys_prop::rebuild(ctx, check = true, ..)`）：扫描
/// 走的是通用的 `Read + Seek` 解析器，2026-12-06 真机实测它比重建本身还慢约 3 倍
/// （如 build_prop：扫描 2.6 ms vs 重建 0.7 ms），白扫一遍是净亏；写入时的返回值是零成本的。
///
/// 回收放在 [`Drop`] 里：批次中途出错提前返回时，已经产生的垃圾同样会被回收。
#[derive(Default)]
pub(super) struct PropBatch {
    /// 本批次写到过的 context
    touched: BTreeSet<String>,
    /// 产生过垃圾、需要重建的 context
    reclaim: BTreeSet<String>,
}

impl PropBatch {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// 写一个属性。新旧值只要有一个是 long 布局（≥ `PROP_VALUE_MAX`），就留下孤儿 buffer。
    pub(super) fn set(&mut self, key: &str, value: &str) -> anyhow::Result<()> {
        // ksu_props ≥ ddb6ee7：`set()` 原地支持任意长度的新值（≥ PROP_VALUE_MAX 时内部
        // 重新分配 long buffer 并改写 prop_info 的 long offset），不再需要
        // delete+set 兜底——后者是全局可见的破坏性操作（delete 与 set 之间其他进程
        // 读到空值，set 再失败则属性永久丢失）。
        let need_rebuild = new_resetprop()?
            .set(key, value)
            .map_err(|e| anyhow::anyhow!("resetprop set failed for {key}: {e}"))?;
        self.note(key, need_rebuild);
        Ok(())
    }

    /// 删除一个属性；返回它此前是否存在（存在过 = 留下空洞）。
    pub(super) fn delete(&mut self, key: &str) -> anyhow::Result<bool> {
        let deleted = new_resetprop()?
            .delete(key)
            .map_err(|_| anyhow::anyhow!("resetprop delete failed for {key}"))?;
        // 属性族展开后，删除列表包含设备上可能不存在的分区副本
        // （如旧设备没有 system_dlkm/vendor_dlkm 构建 props）；
        // 本来就不存在的属性视为已删除，避免整个 Apply 会话失败回滚。
        if !deleted {
            info!("resetprop delete: '{key}' not present, treating as deleted");
        }
        self.note(key, deleted);
        Ok(deleted)
    }

    fn note(&mut self, key: &str, garbage: bool) {
        if let Ok(ctx) = sys_prop::get_context(key) {
            self.touched.insert(ctx.clone());
            if garbage {
                self.reclaim.insert(ctx);
            }
        }
    }
}

impl Drop for PropBatch {
    /// 批次结束：只重建产生过垃圾的属性区。
    fn drop(&mut self) {
        if self.touched.is_empty() {
            return;
        }
        if self.reclaim.is_empty() {
            info!(
                "prop areas: {} context(s) written, none needs reclaiming",
                self.touched.len()
            );
            return;
        }

        let started = Instant::now();
        for ctx in &self.reclaim {
            rebuild_context(ctx);
        }
        info!(
            "prop areas: reclaimed {} of {} written context(s) [{}] in {} µs",
            self.reclaim.len(),
            self.touched.len(),
            self.reclaim
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", "),
            started.elapsed().as_micros()
        );
    }
}

/// 重建一个 context 的属性区（normal 与 appcompat 两侧），回收空洞与孤儿 long buffer。
///
/// ksu_props ≥ ddb6ee7：`rebuild(context, check, appcompat)` 一次只处理一个 area，
/// normal 与 appcompat 各调一次才覆盖两侧。`check = false`：走到这里就已经确定有垃圾，
/// 无条件重建（扫描判定见 [`PropBatch`] 的说明）。
// 上游签名收的就是 `&String`。
#[allow(clippy::ptr_arg)]
fn rebuild_context(ctx: &String) {
    if let Err(e) = sys_prop::rebuild(ctx, false, false) {
        warn!("prop area rebuild for {ctx} failed (non-fatal): {e}");
    }
    if let Err(e) = sys_prop::rebuild(ctx, false, true) {
        warn!("appcompat prop area rebuild for {ctx} failed (non-fatal): {e}");
    }
}

/// 属性在真机是否存在。返回 `None` = 无法判定（bionic 符号加载失败），调用方保守放行。
///
/// 走 `sys_prop::find`（本进程直接查属性区）——**不 fork/exec `getprop`**。
pub(super) fn property_exists(key: &str) -> Option<bool> {
    sys_prop::init().ok()?;
    Some(sys_prop::find(key).is_some())
}

/// 读属性当前值（`None` = 本进程读不到：不存在，或该 area 未映射/无可读权限）。
pub(super) fn property_value(key: &str) -> Option<String> {
    sys_prop::init().ok()?;
    sys_prop::get(key)
}

/// 备份单个属性的当前全局值。
///
/// 快路径：`sys_prop::get` 在本进程直接读属性区（已存在的属性**零 fork**）。
/// 回落：读不到时用 `getprop` 子进程取真值（root 视角，能覆盖"属性存在但本进程
/// 读不到该 area"的情形），保持与旧实现完全一致的备份语义（不存在 → 空串）。
/// 因此每次 Apply 的 `getprop` 子进程数量从「属性数」降到「不存在的属性数」。
pub(super) fn backup_property(key: &str) -> anyhow::Result<String> {
    if let Some(value) = property_value(key) {
        return Ok(value);
    }

    let output = std::process::Command::new("getprop").arg(key).output()?;
    if !output.status.success() {
        anyhow::bail!("getprop failed for {key}");
    }

    let value = String::from_utf8_lossy(&output.stdout)
        .trim_end_matches(['\n', '\r'])
        .to_string();
    Ok(value)
}

pub(super) fn new_resetprop() -> anyhow::Result<ResetProp> {
    sys_prop::init()
        .map_err(|e| anyhow::anyhow!("failed to initialize system property API: {e}"))?;

    Ok(ResetProp {
        // `-n`: bypass property_service, direct mmap write.
        // All properties we set (ro.*, persist.*, etc.) benefit from direct
        // mmap — no SELinux policy denials, no init service restarts, no
        // PROP_VALUE_MAX limit.  ro.* is forced to mmap regardless, but
        // skip_svc=true also covers non-ro keys in custom_props.
        skip_svc: true,
        persistent: false,
        persist_only: false,
        verbose: false,
        show_context: false,
        rebuild: false,
    })
}

/// 前台激活：写入整批伪装属性，再删掉 `__DELETE__` 列表里的属性。
pub(super) fn apply_props_batch(
    props: &HashMap<String, String>,
    delete_props: &[String],
) -> anyhow::Result<()> {
    let mut batch = PropBatch::new();
    for (key, value) in props {
        batch.set(key, value)?;
    }

    for key in delete_props {
        batch.delete(key)?;
    }

    Ok(())
}

/// 失活恢复：把备份值写回去；备份时本就不存在的 key 重新删除。
pub(super) fn restore_props_batch(
    backups: &HashMap<String, String>,
    absent_props: &HashSet<String>,
) -> anyhow::Result<()> {
    let mut batch = PropBatch::new();
    for (key, value) in backups {
        if absent_props.contains(key) {
            // 备份时该 key 不存在 ⇒ 恢复"不存在"，而不是写成空值属性。
            // delete 一个本就不存在的 key 是幂等空操作，失败也不影响其它 key。
            if let Err(e) = batch.delete(key) {
                warn!("restore: delete of originally-absent '{key}' failed: {e}");
            }
        } else {
            batch.set(key, value)?;
        }
    }

    Ok(())
}
