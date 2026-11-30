// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! Apply 编排：去重、接管、采样 originals、登记未激活会话。

use std::collections::{HashMap, HashSet};

use log::info;

use super::{
    density::query_density_override,
    fgsource::{fg_ready, spawn_fg_observer_once, warn_fg_unavailable},
    logfile::sync_log_level,
    procs::{process_start_time, reap_zombie_children, session_process_alive},
    props::{backup_property, property_exists},
    protocol::ResetpropSessionRequest,
    session::{Originals, SESSION, Session, SessionSpec, deactivate_session, handle_fg_event},
};

use crate::config::{DPI_MAX, DPI_MIN};

/// Apply 请求处理器：只采样备份 + 登记未激活会话（D1），
/// 不急切应用任何全局态；激活由 FG 事件驱动。
pub(super) fn apply_resetprop_session(
    mut request: ResetpropSessionRequest,
) -> anyhow::Result<HashMap<String, String>> {
    sync_log_level(request.debug);

    if request.props.is_empty() && request.delete_props.is_empty() && request.density.is_none() {
        return Ok(HashMap::new());
    }

    if let Some(density) = request.density
        && !(DPI_MIN..=DPI_MAX).contains(&density)
    {
        anyhow::bail!(
            "DPI {} is outside the supported range {}..={}",
            density,
            DPI_MIN,
            DPI_MAX
        );
    }

    // 「本机可能不存在」的 key（ro.product.{dlkm 分区}.* / ro.{dlkm 分区}.build.*、
    // OEM 营销名族 `ro.product[.<分区>].marketname` 与别名 `ro.vendor.oplus.market.name`）
    // 只在部分 ROM 上存在，且都是模块**自动展开**出来的副本。resetprop `set()` 会在设备上
    // 不存在的 key 上创建**全局**幽灵属性（shell `getprop` 全量 dump 可见，比进程内副本
    // 显眼得多），且 backup/restore 还会把它留成空值 ⇒ 登记前先剔除真机不存在的 key
    // （连带不进 originals 备份，restore 也就不会重建它）。
    //
    // 例外：`custom_props` 里用户显式写出的 key（`explicit_props`）是明确指令，照写不误。
    //
    // 存在性用 `sys_prop::find`（bionic `__system_property_find`，本进程直接查属性区，
    // 首次查询触发该 context area 的惰性映射）——**不 fork/exec `getprop`**。判定不了
    // （bionic 符号加载失败）时保守放行，保持旧行为。
    if request
        .props
        .keys()
        .any(|key| crate::config::is_patch_only_key(key))
    {
        let explicit: HashSet<&str> = request.explicit_props.iter().map(String::as_str).collect();
        let mut dropped_keys: Vec<String> = Vec::new();
        request.props.retain(|key, _| {
            let keep = !crate::config::is_patch_only_key(key)
                || explicit.contains(key.as_str())
                || property_exists(key) != Some(false);
            if !keep {
                dropped_keys.push(key.clone());
            }
            keep
        });
        if !dropped_keys.is_empty() {
            info!(
                "Apply for '{}': dropped {} keys absent on this ROM: {}",
                request.package_name,
                dropped_keys.len(),
                dropped_keys.join(", ")
            );
        }
    }

    // 首次 Apply 时惰性启动前台源（UidObserver 事件驱动；失败退 0.5s 轮询）。
    spawn_fg_observer_once();

    // D2 语义：前台源未就绪时不急切应用任何全局态；但**照常采样登记 session**。
    // 之前这里直接 return（连 session 都不登记），observer 注册完成后到达的首次
    // TOP 事件会因 `SESSION == None` 无法激活 → 本次启动属性永不应用（首启竞态，
    // 冷启动后首个 companion app 必命中，极易误报"某版本属性失效"）。
    // 修复：不 return 不等待——session 登记后，registerUidObserver 完成时 AMS 会
    // 回放当前 uid 状态（或 0.5s dumpsys 轮询兜底）产生 FG 事件驱动激活。
    if !fg_ready() {
        warn_fg_unavailable();
        info!(
            "Apply for '{}' session will be registered; awaiting fg source ready to activate",
            request.package_name
        );
    }

    // 收割 CPU spoof 等 fork 子进程的僵尸（轻量兜底）。
    reap_zombie_children();

    let mut guard = SESSION.lock().unwrap();

    // 同包去重：同包 + 旧进程存活 + dpi 未变 → 幂等返回现有备份。
    // 存活判定带 cmdline 校验：旧实现只看 `kill(pid, 0)`，pid 被系统回收后会把
    // 已经死掉的会话判成「还活着」，于是新进程的 Apply 被当重复请求跳过。
    if let Some(sess) = guard.as_ref()
        && sess.package == request.package_name
        && session_process_alive(sess.app_pid, sess.app_start_time)
        && sess.spec.density == request.density
    {
        info!(
            "Skipping duplicate Apply for '{}' (pid {}), session already registered",
            request.package_name, request.pid
        );
        return Ok(sess.originals.prop_backups.clone());
    }

    // 接管：已有会话先收敛（激活中的恢复，未激活的直接丢弃），保证采样干净。
    if let Some(old) = guard.take() {
        if old.activated {
            info!(
                "Taking over active session '{}' (pid {}) for '{}'",
                old.package, old.app_pid, request.package_name
            );
            let mut old = old;
            deactivate_session(&mut old, &request.package_name);
        } else {
            info!(
                "Discarding inactive session '{}' for '{}'",
                old.package, request.package_name
            );
        }
    }

    // 采样原始值（此刻全局干净）。真机上不存在的 key 记入 `absent_props`，
    // restore 时走 delete（set 空串会造出"空值属性"这种幽灵 key）。
    let mut prop_backups = HashMap::new();
    let mut absent_props = HashSet::new();
    for key in request.props.keys().chain(request.delete_props.iter()) {
        if property_exists(key) == Some(false) {
            absent_props.insert(key.clone());
            prop_backups.insert(key.clone(), String::new());
        } else {
            prop_backups.insert(key.clone(), backup_property(key)?);
        }
    }
    let orig_density = if request.density.is_some() {
        query_density_override()?
    } else {
        None
    };

    let backups_for_response = prop_backups.clone();

    info!(
        "Apply registered session for '{}' (pid {}, density={:?}, orig_density={:?}, {} props, {} deletes, {} absent on this ROM)",
        request.package_name,
        request.pid,
        request.density,
        orig_density,
        prop_backups.len(),
        request.delete_props.len(),
        absent_props.len()
    );

    *guard = Some(Session {
        package: request.package_name.clone(),
        app_pid: request.pid,
        app_start_time: process_start_time(request.pid),
        spec: SessionSpec {
            props: request.props,
            delete_props: request.delete_props,
            density: request.density,
        },
        originals: Originals {
            prop_backups,
            absent_props,
            orig_density,
        },
        activated: false,
    });
    drop(guard);

    // 关闭竞态：焦点早已在本包（事件先于 Apply 到达 / 热重载重登记），立即激活。
    let top = crate::fg_observer::current_top();
    if top.iter().any(|p| p == &request.package_name) {
        handle_fg_event(&top);
    }

    Ok(backups_for_response)
}
