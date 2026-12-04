// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 前台门控会话状态机（D1/D4）：会话登记、激活/恢复、死亡回收。

use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
};

use log::{error, info};

use super::{
    density::{restore_density, set_density},
    procs::session_process_alive,
    props::{apply_props_batch, restore_props_batch},
    watch::{generation_stale, invalidate, spawn_session_watch},
};

pub(super) static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// 单个前台门控会话：Apply 登记，FG 事件驱动激活/恢复。
pub(super) struct Session {
    pub(super) package: String,
    pub(super) app_pid: u32,
    /// 会话进程的启动时刻（`/proc/<pid>/stat` 的 `starttime`，取自 Apply 那一刻）。
    /// pid 会被系统回收复用，用 `(pid, starttime)` 才能确定"还是同一个进程"；
    /// 读不到时为 `None`，存活判定退化为只看 `kill(pid, 0)`。
    pub(super) app_start_time: Option<u64>,
    /// 本次伪装规格（来自 Apply 请求）
    pub(super) spec: SessionSpec,
    /// Apply 时采样的原始值备份（此刻全局处于干净状态）
    pub(super) originals: Originals,
    /// 是否已随 FG 事件中央激活
    pub(super) activated: bool,
}

pub(super) struct SessionSpec {
    pub(super) props: HashMap<String, String>,
    pub(super) delete_props: Vec<String>,
    pub(super) density: Option<u32>,
}

pub(super) struct Originals {
    pub(super) prop_backups: HashMap<String, String>,
    /// 备份时**真机上不存在**的 key（`prop_backups` 里只是空串占位）。restore 时
    /// 必须 `delete` 而不是 `set ""`——否则会把"本来没有的属性"写成**空值属性**：
    /// key 存在但值为空，`getprop` 读出来同样是空串，与"不存在"难以区分，在
    /// `__system_property_foreach` / 全量 dump 里就是真机没有的可枚举幽灵属性。
    pub(super) absent_props: HashSet<String>,
    pub(super) orig_density: Option<u32>,
}

pub(super) fn handle_fg_event(top: &[String]) {
    let mut guard = SESSION.lock().unwrap();

    // 惰性回收（D5 搭车式）：进程已死则收敛——未激活直接丢弃；已激活先恢复，
    // 否则伪装值会永久留在全局（没有任何进程再等焦点移交）。
    let dead_session = guard.as_ref().and_then(|sess| {
        (!session_process_alive(sess.app_pid, sess.app_start_time))
            .then(|| (sess.package.clone(), sess.app_pid, sess.activated))
    });
    if let Some((package, pid, activated)) = dead_session {
        if activated {
            let mut taken = guard.take().expect("session present");
            info!("FG reap: session '{package}' process (pid {pid}) is gone; restoring props");
            deactivate_session(&mut taken, "-");
        } else {
            info!("Reaping dead session '{package}' (pid {pid})");
            *guard = None;
        }
    }

    if top.is_empty() {
        // 过渡态/未知：保持现状，等下一次真正的 TOP 事件。
        return;
    }

    let Some(sess) = guard.as_mut() else {
        return;
    };
    if top.iter().any(|p| p == &sess.package) {
        if !sess.activated {
            activate_session(sess);
        }
    } else if sess.activated {
        let mut taken = guard.take().expect("session present");
        let label = top.join(",");
        deactivate_session(&mut taken, &label);
        *guard = Some(taken);
    }
}

pub(super) fn activate_session(sess: &mut Session) {
    if let Err(e) = apply_props_batch(&sess.spec.props, &sess.spec.delete_props) {
        // 标记已激活（即使部分失败），保证失活路径总能恢复到采样基线。
        error!(
            "FG activation: prop batch failed for '{}': {e}",
            sess.package
        );
    }
    if let Some(density) = sess.spec.density
        && let Err(e) = set_density(Some(density))
    {
        error!("FG activation: density failed for '{}': {e}", sess.package);
    }
    sess.activated = true;
    info!(
        "FG == {}: density/props activated ({} set, {} delete, dpi={:?})",
        sess.package,
        sess.spec.props.len(),
        sess.spec.delete_props.len(),
        sess.spec.density
    );
    spawn_session_watch(sess.app_pid, sess.app_start_time, sess.package.clone());
}

pub(super) fn deactivate_session(sess: &mut Session, focused: &str) {
    if let Err(e) = restore_props_batch(&sess.originals.prop_backups, &sess.originals.absent_props)
    {
        error!(
            "FG handoff: prop restore failed for '{}': {e}",
            sess.package
        );
    }
    // 只有本次会话真的改过密度（spec 里有 dpi）才需要还原；没配 dpi 的会话
    // 从未调用过 `wm density`，此时 `orig_density` 只是 Apply 时的采样占位（None），
    // 无条件还原会执行 `wm density reset`，把用户自己在系统里设的全局密度覆写清掉。
    if sess.spec.density.is_some()
        && let Err(e) = restore_density(sess.originals.orig_density)
    {
        error!(
            "FG handoff: density restore failed for '{}': {e}",
            sess.package
        );
    }
    sess.activated = false;
    // 本轮结束：代次 +1 让监视线程判作废；pidfd 路径阻塞在 epoll 里，顺手唤醒它。
    invalidate();
    info!(
        "FG -> {focused}: density/props restored for '{}' (deactivated, orig_density={:?}, {} props)",
        sess.package,
        sess.originals.orig_density,
        sess.originals.prop_backups.len()
    );
}

/// 会话进程已退出时的收口动作：重校验后恢复全局属性。
pub(super) fn reap_dead_session(generation: u64, pid: u32, package: &str) {
    let mut guard = SESSION.lock().unwrap();
    // 期间可能已被前台事件接管 / 失活，重校验后再动手。
    if generation_stale(generation) {
        return;
    }
    let matched = guard
        .as_ref()
        .is_some_and(|sess| sess.app_pid == pid && sess.activated);
    if !matched {
        return;
    }
    let mut taken = guard.take().expect("session present");
    info!("FG reap (watcher): session '{package}' process (pid {pid}) is gone; restoring props");
    deactivate_session(&mut taken, "-");
}
