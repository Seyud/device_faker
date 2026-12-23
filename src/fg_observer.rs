// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 前台观察者（UidObserver）：companion 内嵌的"事件驱动前台真值"。
//!
//! 数据源 = ActivityManager 的 `PROCESS_STATE_TOP`（top resumed activity 所在
//! 进程的状态），**与 top-app cgroup 解耦**——OEM 把无焦点进程提升进 top-app
//! 不会污染前台判定（assistantscreen 之类没有 resumed activity，不是 TOP）。
//!
//! 机制（root，经 rsbinder，android_11_plus/binderfs）：
//! 1. `ProcessState::init_default()` + `hub::wait_for_interface("activity")`；
//! 2. rsbinder-aidl 生成的 `BnUidObserver` 实现回调（onUidStateChanged 事务码
//!    与真实 AOSP `android.app.IUidObserver` 一致）；
//! 3. `BpActivityManager::register_uid_observer(observer, which, cutpoint, pkg)`
//!    ——事务码 2（IActivityManager native 侧稳定区段，占位 openContentUri
//!    code=1 对齐真实顺序）；**cutpoint = -1（全量回调，用户态过滤）**——
//!    内核侧 cutpoint 过滤在部分 OEM ROM 上会丢掉非配置 app 首次进入 TOP 的
//!    事件，前台门控随之失效；正确性优先，保留全量回调；
//! 4. `ProcessState::start_thread_pool()` 接收回调；
//! 5. uid → 包名 用 `/data/system/packages.list`（root 可读）全量映射。
//!
//! 发布语义（喂给 companion 的 `handle_fg_event`）：
//! - 某 uid 进入 TOP → 发布该包名（A 前台）；
//! - 当前 TOP uid 离开 → 发布剩余集合（可能为空 = `-` 过渡态，保持现状，D1）；
//! - 任何 uid 的进程死亡（GONE）→ **无条件**发布一次当前集合，哪怕集合没变
//!   （否则"会话进程在非 TOP 状态死亡"永远收不到下一次事件，见
//!   `on_process_gone` 的注释）；
//! - 下一个 TOP 事件（无论配置与否）→ 触发真正的 apply/restore。
//!
//! 失败兜底：无法注册（无 binder/服务不可用）→ 0.5s `dumpsys window` 轮询
//! 解析 mCurrentFocus/mFocusedApp。

use crate::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use log::{debug, error, info};
use rsbinder::{ProcessState, Strong, hub};

include!(concat!(env!("OUT_DIR"), "/fg_binder.rs"));

use self::android::app::IActivityManager::IActivityManager;
use self::android::app::IUidObserver::{BnUidObserver, IUidObserver};

/// 前台源是否就绪（observer 注册成功，或轮询兜底已接管）。
pub static FG_READY: AtomicBool = AtomicBool::new(false);

/// 当前处于 TOP 的包名**集合**（observer/轮询维护），供 Apply 关闭"事件先于
/// Apply"竞态。
///
/// 必须是集合而不是单值：多窗口/小窗/分屏下多个 uid 可以同时处于
/// `PROCESS_STATE_TOP`（Android 的 TOP 语义是「进程承载某个 task 的栈顶 Activity
/// 且该 task 可见」，多窗口下每个可见 task 的栈顶都算）。单槽实现会把「另一个
/// app 也进 TOP」误判成本 app 失活，于是 companion 把整批全局属性 restore——用户
/// 中途切一次小窗，目标 app 立刻掉回真值，检测侧就是
/// 「Build 仍是伪装值 / Java+Native 全是真值」的三源不一致。
static CURRENT_TOP: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// 返回当前 TOP 包名集合的副本（空 = 过渡/未知）。
pub fn current_top() -> Vec<String> {
    CURRENT_TOP.lock().unwrap().clone()
}

/// AMS 进程状态：前台（top resumed activity 所在进程）。
pub const PROCESS_STATE_TOP: i32 = 2;
/// `ActivityManager.UID_OBSERVER_PROCSTATE = 1 << 0`（Android 定义）。
const UID_OBSERVER_PROCSTATE: i32 = 1 << 0;
/// `ActivityManager.UID_OBSERVER_GONE = 1 << 1`。
const UID_OBSERVER_GONE: i32 = 1 << 1;
const PACKAGES_LIST: &str = "/data/system/packages.list";
/// 兜底轮询周期。
const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// 前台变化回调：入参 = 当前 TOP 包名集合（空切片 = 过渡/未知）。
/// 用 Arc 包裹以便注册失败后轮询兜底复用同一闭包。
pub type FgSink = Arc<dyn Fn(&[String]) + Send + Sync>;

/// UidObserver 回调状态。
pub struct UidObserverState {
    /// uid → 包名（全量，来自 packages.list）。
    /// 注册时快照可能过期（新装/更新 app 不在快照内）：
    /// 查询 miss 时重读 packages.list 定向刷新，保证"即装即测"不被前台门控漏判。
    uid_to_pkg: Mutex<HashMap<i32, String>>,
    /// 当前处于 TOP 的 uid 集合（多窗口/小窗下可同时有多个）。
    top_uids: Mutex<HashSet<i32>>,
    sink: FgSink,
}

impl rsbinder::Interface for UidObserverState {}

impl UidObserverState {
    /// 维护 TOP uid 集合，并把「包名集合」发布给 companion。
    ///
    /// 发布语义：
    /// - 集合非空 ⇒ 这些包当前都处于 TOP（多窗口下可能不止一个）；
    /// - 集合为空 ⇒ 过渡/未知，companion 保持现状（宁可晚不错，D1）；
    /// - 只有「会话包不在集合里」时 companion 才 restore。
    fn on_top_change(&self, uid: i32, is_top: bool) {
        // ① 更新 TOP 集合（幂等：状态没变就什么都不发布）。
        let uids: Vec<i32> = {
            let mut top = self.top_uids.lock().unwrap();
            let changed = if is_top {
                top.insert(uid)
            } else {
                top.remove(&uid)
            };
            if !changed {
                return;
            }
            top.iter().copied().collect()
        };

        self.publish(&uids, uid, TopEvent::StateChanged(is_top));
    }

    /// 进程死亡（`onUidGone`）：**无论该 uid 是否在 TOP 集合里都发布一次**。
    ///
    /// `on_top_change` 是「集合变化才发布」的边沿触发。会话进程在**非 TOP 状态**
    /// 死亡时集合本来就不含它 ⇒ `remove` 返回 false ⇒ 一个事件都不发 ⇒ companion
    /// 的搭车式回收（D5）永远等不到下一次前台事件，全局伪装值就一直留在属性区里
    /// （真机实测：force-stop 后 `getprop ro.product.model` 仍是伪装值，直到另有
    /// app 进入 TOP 才恢复）。GONE 是一次性的确定性通知，不存在刷屏，故不去重。
    fn on_process_gone(&self, uid: i32) {
        let uids: Vec<i32> = {
            let mut top = self.top_uids.lock().unwrap();
            top.remove(&uid);
            top.iter().copied().collect()
        };

        self.publish(&uids, uid, TopEvent::Gone);
    }

    /// ② 解析成包名集合（miss 时重读 packages.list 定向刷新）；③ 先落基线、
    /// 再喂 companion（Apply 用 `current_top()` 关掉竞态）。
    fn publish(&self, uids: &[i32], changed_uid: i32, event: TopEvent) {
        let (changed_pkg, pkgs) = {
            let mut map = self.uid_to_pkg.lock().unwrap();
            let changed_pkg = pkg_for_uid(&mut map, changed_uid).unwrap_or_else(|| "-".to_string());
            let mut pkgs: Vec<String> = Vec::with_capacity(uids.len());
            for &u in uids {
                if let Some(p) = pkg_for_uid(&mut map, u)
                    && !pkgs.contains(&p)
                {
                    pkgs.push(p);
                }
            }
            (changed_pkg, pkgs)
        };

        match event {
            TopEvent::StateChanged(true) => {
                info!("fg observer: uid {changed_uid} entered TOP -> {changed_pkg} (top={pkgs:?})");
            }
            TopEvent::StateChanged(false) => {
                info!("fg observer: uid {changed_uid} left TOP -> {changed_pkg} (top={pkgs:?})");
            }
            TopEvent::Gone => {
                info!("fg observer: uid {changed_uid} gone -> {changed_pkg} (top={pkgs:?})");
            }
        }
        *CURRENT_TOP.lock().unwrap() = pkgs.clone();
        (self.sink)(&pkgs);
    }
}

/// 一次 TOP 集合发布事件的来源。
enum TopEvent {
    /// `onUidStateChanged` 引起的集合变化；`true` = 进入 TOP。
    StateChanged(bool),
    /// `onUidGone`：进程已消失。集合可能因此变化，也可能根本没变。
    Gone,
}

/// uid → 包名；miss 时重读 `/data/system/packages.list` 后重试。
fn pkg_for_uid(map: &mut HashMap<i32, String>, uid: i32) -> Option<String> {
    if let Some(p) = map.get(&uid) {
        return Some(p.clone());
    }
    if let Ok(fresh) = read_packages_list() {
        *map = fresh;
    }
    map.get(&uid).cloned()
}

impl IUidObserver for UidObserverState {
    fn r#onUidStateChanged(
        &self,
        uid: i32,
        proc_state: i32,
        _seq: i64,
        _capability: i32,
    ) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidStateChanged uid={uid} proc_state={proc_state}");
        self.on_top_change(uid, proc_state == PROCESS_STATE_TOP);
        Ok(())
    }

    fn r#onUidGone(&self, uid: i32, _disabled: bool) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidGone uid={uid}");
        self.on_process_gone(uid);
        Ok(())
    }

    fn r#onUidActive(&self, uid: i32) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidActive uid={uid}");
        Ok(())
    }

    fn r#onUidIdle(&self, uid: i32, _disabled: bool) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidIdle uid={uid}");
        Ok(())
    }

    fn r#onUidProcAdjChanged(&self, uid: i32, adj: i32) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidProcAdjChanged uid={uid} adj={adj}");
        Ok(())
    }

    fn r#onUidCachedChanged(&self, uid: i32, _cached: bool) -> rsbinder::BinderResult<()> {
        debug!("fg observer: onUidCachedChanged uid={uid}");
        Ok(())
    }
}

/// 启动前台源：先试 UidObserver（事件驱动），失败退 0.5s 轮询。
/// 顶层调用一次；内部线程常驻。
pub fn spawn_fg_source(sink: FgSink) {
    std::thread::Builder::new()
        .name("fg-observer".into())
        .spawn(move || {
            if let Err(e) = register_observer(sink.clone()) {
                error!("UidObserver registration failed ({e}); falling back to 0.5s dumpsys poll");
                poll_loop(sink);
            }
        })
        .expect("failed to spawn fg-observer thread");
}

/// 注册 UidObserver 并启动 binder 线程池接收回调。返回 Ok 表示已接管前台源。
fn register_observer(sink: FgSink) -> anyhow::Result<()> {
    ProcessState::init_default()
        .map_err(|e| anyhow::anyhow!("binder ProcessState init failed: {e}"))?;

    let uid_to_pkg = read_packages_list()?;
    if uid_to_pkg.is_empty() {
        return Err(anyhow::anyhow!("{PACKAGES_LIST} empty/unreadable"));
    }

    // 阻塞等 ActivityManager 服务可用，返回强类型代理（BpActivityManager）。
    let bp: Strong<dyn IActivityManager> = hub::wait_for_interface("activity")?;

    let state = UidObserverState {
        uid_to_pkg: Mutex::new(uid_to_pkg),
        top_uids: Mutex::new(HashSet::default()),
        sink,
    };
    let observer: Strong<dyn IUidObserver> = BnUidObserver::new_binder(state);

    bp.r#registerUidObserver(
        &observer,
        UID_OBSERVER_PROCSTATE | UID_OBSERVER_GONE,
        // 必须用 -1（全量回调，用户态过滤）：内核侧 cutpoint 过滤在部分 OEM ROM 上
        // 会丢掉非配置 app 首次进入 TOP 的事件，导致前台门控不恢复 density/props。
        // 正确性优先：全量回调 + on_top_change 的 proc_state==TOP 判断。
        -1,
        "device_faker",
    )?;

    // 启动 binder 线程池接收 onUidStateChanged/onUidGone 回调。
    ProcessState::start_thread_pool();

    FG_READY.store(true, Ordering::Release);
    info!("UidObserver active: event-driven foreground (PROCESS_STATE_TOP)");
    Ok(())
}

/// 读 `/data/system/packages.list`（每行 `<pkg> <uid> ...`）构建 uid→包名。
fn read_packages_list() -> anyhow::Result<HashMap<i32, String>> {
    let content = std::fs::read_to_string(PACKAGES_LIST)?;
    let mut map = HashMap::default();
    for line in content.lines() {
        let mut it = line.split_whitespace();
        let (Some(pkg), Some(uid)) = (it.next(), it.next()) else {
            continue;
        };
        let Ok(uid) = uid.parse::<i32>() else {
            continue;
        };
        map.entry(uid).or_insert_with(|| pkg.to_string());
    }
    if map.is_empty() {
        return Err(anyhow::anyhow!("no entries parsed from {PACKAGES_LIST}"));
    }
    Ok(map)
}

/// 兜底：0.5s `dumpsys window` 轮询解析 mCurrentFocus/mFocusedApp。
/// 只在变化时调用 sink（避免无效 churn）。
/// 轮询只有单焦点信息，非 `-` 时视作单元素 TOP 集合。
fn poll_loop(sink: FgSink) {
    FG_READY.store(true, Ordering::Release);
    info!("foreground fallback: 0.5s dumpsys window poll");
    let mut last = String::new();
    loop {
        let focus = exec_dumpsys_focus();
        if focus != last {
            last = focus.clone();
            let pkgs: Vec<String> = if focus == "-" {
                Vec::new()
            } else {
                vec![focus.clone()]
            };
            *CURRENT_TOP.lock().unwrap() = pkgs.clone();
            info!("fg poll focus -> {focus}");
            (sink)(&pkgs);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

fn exec_dumpsys_focus() -> String {
    let out = std::process::Command::new("dumpsys")
        .args(["window"])
        .output();
    let text = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => return "-".to_string(),
    };
    // 优先 mCurrentFocus，其次 mFocusedApp
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("mCurrentFocus=") {
            return parse_window_ref(v);
        }
    }
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("mFocusedApp=") {
            return parse_window_ref(v);
        }
    }
    "-".to_string()
}

/// 从 `Window{... u0 com.example.app/...}` 或 `ActivityRecord{...}` 提取包名。
fn parse_window_ref(v: &str) -> String {
    for tok in v.split_whitespace() {
        if let Some(pkg) = tok.split('/').next()
            && pkg.contains('.')
            && !pkg.contains('{')
            && !pkg.contains('}')
        {
            return pkg.to_string();
        }
    }
    "-".to_string()
}
