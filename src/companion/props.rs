// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 属性机械层：resetprop 写入/删除、备份采样、属性区 rebuild。

use std::collections::{HashMap, HashSet};

use log::{info, warn};
use prop_rs_android::{resetprop::ResetProp, sys_prop};

use super::protocol::RestoreRequest;

/// Rebuild property areas for ALL distinct contexts touched by the given keys.
/// More complete than single-context rebuild; handles custom_props spanning
/// multiple SELinux contexts (e.g. ro.* + debug.* + gsm.*).
pub(super) fn rebuild_all_contexts(keys_iter: impl Iterator<Item = impl AsRef<str>>) {
    let mut contexts: std::collections::HashSet<String> = std::collections::HashSet::new();
    for key in keys_iter {
        if let Ok(ctx) = sys_prop::get_context(key.as_ref()) {
            contexts.insert(ctx);
        }
    }
    for ctx in &contexts {
        // ksu_props ≥ ddb6ee7：`rebuild(context, check, appcompat)` 一次只处理一个
        // area；normal 与 appcompat 各调一次以覆盖两侧（与旧版单参 rebuild 等价）。
        // check=false：无条件重建，保留旧行为（长值 update 后旧 long buffer 会成为
        // 孤儿，需要重建回收）。
        if let Err(e) = sys_prop::rebuild(ctx, false, false) {
            warn!("prop area rebuild for {ctx} failed (non-fatal): {e}");
        }
        if let Err(e) = sys_prop::rebuild(ctx, false, true) {
            warn!("appcompat prop area rebuild for {ctx} failed (non-fatal): {e}");
        }
    }
}

pub(super) fn restore_properties(request: RestoreRequest) -> anyhow::Result<()> {
    if request.props.is_empty() {
        return Ok(());
    }

    for (key, value) in &request.props {
        apply_resetprop(key, value)?;
    }

    // Rebuild after restoring originals to reclaim any holes.
    rebuild_all_contexts(request.props.keys());

    Ok(())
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

pub(super) fn apply_resetprop(key: &str, value: &str) -> anyhow::Result<()> {
    let rp = new_resetprop()?;

    // ksu_props ≥ ddb6ee7：`set()` 原地支持任意长度的新值（≥ PROP_VALUE_MAX 时内部
    // 重新分配 long buffer 并改写 prop_info 的 long offset），不再需要
    // delete+set 兜底——后者是全局可见的破坏性操作（delete 与 set 之间其他进程
    // 读到空值，set 再失败则属性永久丢失）。
    // 返回的 bool 表示旧 long buffer 成为孤儿、需要 rebuild 回收；调用方
    // （apply_props_batch / restore）结束时会统一 rebuild_all_contexts。
    rp.set(key, value)
        .map_err(|e| anyhow::anyhow!("resetprop set failed for {key}: {e}"))?;
    Ok(())
}

pub(super) fn resetprop_delete(key: &str) -> anyhow::Result<()> {
    let rp = new_resetprop()?;

    match rp.delete(key) {
        Ok(true) => Ok(()),
        // 属性族展开后，删除列表包含设备上可能不存在的分区副本
        // （如旧设备没有 system_dlkm/vendor_dlkm 构建 props）；
        // 本来就不存在的属性视为已删除，避免整个 Apply 会话失败回滚。
        Ok(false) => {
            info!("resetprop delete: '{key}' not present, treating as deleted");
            Ok(())
        }
        Err(_) => anyhow::bail!("resetprop delete failed for {key}"),
    }
}

pub(super) fn apply_props_batch(
    props: &HashMap<String, String>,
    delete_props: &[String],
) -> anyhow::Result<()> {
    for (key, value) in props {
        apply_resetprop(key, value)?;
    }

    for key in delete_props {
        resetprop_delete(key)?;
    }

    rebuild_all_contexts(props.keys().chain(delete_props.iter()));

    Ok(())
}

pub(super) fn restore_props_batch(
    backups: &HashMap<String, String>,
    absent_props: &HashSet<String>,
) -> anyhow::Result<()> {
    for (key, value) in backups {
        if absent_props.contains(key) {
            // 备份时该 key 不存在 ⇒ 恢复"不存在"，而不是写成空值属性。
            // delete 一个本就不存在的 key 是幂等空操作，失败也不影响其它 key。
            if let Err(e) = resetprop_delete(key) {
                warn!("restore: delete of originally-absent '{key}' failed: {e}");
            }
        } else {
            apply_resetprop(key, value)?;
        }
    }

    // Rebuild using all backup keys to find the contexts.
    rebuild_all_contexts(backups.keys());

    Ok(())
}
