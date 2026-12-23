// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 预渲染的 per-package TOML 配置（全内存，不落盘）。
//!
//! Zygisk Next 1.5.3 起，模块的 `pre_app_specialize` 运行在 zygote 域，读 `/data/adb`
//! （`adb_data_file`）会被 SELinux 拒绝。为不改动系统策略，改由 companion（root 域）
//! 把用户配置**按包预合并**成 TOML 文本放在内存里，模块每次启动通过 companion IPC
//! 取自己那份；不产生任何文件、不需要任何 sepolicy 规则。
//!
//! 设计要点：
//! - companion 持有 `HashMap<pkg, TOML>`，`config.toml` 的 mtime 变化时重渲染；
//! - 重渲染由 inotify 事件驱动（不轮询）；
//! - 模块侧只做一次 `GetSpec{keys}` 往返 + 一次 TOML 解析，无磁盘 IO。

use crate::collections::HashMap;
use crate::config::{Config, MergedAppConfig, NumberSetting};
use log::{info, warn};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// 已渲染的 spec 表：包名 → TOML 文本。
static SPECS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
/// 渲染状态（见 [`FileId`]）：最近一次成功渲染 / 解析失败时依据的文件身份。
static RENDER_STATE: Mutex<RenderState> = Mutex::new(RenderState {
    rendered: None,
    failed: None,
});
static WATCHER: OnceLock<()> = OnceLock::new();

#[derive(Default)]
struct RenderState {
    /// 已按这份内容渲染进 [`SPECS`]
    rendered: Option<FileId>,
    /// 这份内容解析失败过；同一份内容不再重试、不重复告警
    failed: Option<FileId>,
}

/// `config.toml` 的身份：mtime + 长度。
///
/// 只比 mtime 不够：内核给文件时间戳用的是粗粒度时钟（一个 jiffy，几 ms），一次
/// 「截断 → 写入」可以整个落在同一刻里——写完后的 mtime 与刚截断时相同。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileId {
    mtime: SystemTime,
    len: u64,
}

fn file_id_at(path: &str) -> Option<FileId> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(FileId {
        mtime: metadata.modified().ok()?,
        len: metadata.len(),
    })
}

/// 读文件，返回「内容 + 该内容对应的身份」。
///
/// inotify 线程可能在写入进行到一半时被唤醒：读完再取一次身份，与读之前不一致
/// 说明还在写，重读；直到前后一致、且长度与读到的内容相符，这时的内容才与返回的
/// 身份对应。连续 8 次都在变就放弃，留给下一次事件/请求。
fn read_stable_at(path: &str) -> Option<(String, FileId)> {
    for _ in 0..8 {
        let before = file_id_at(path)?;
        let content = std::fs::read_to_string(path).ok()?;
        let after = file_id_at(path)?;
        if before == after && content.len() as u64 == after.len {
            return Some((content, after));
        }
    }
    None
}

/// 按顺序返回第一个命中的 spec 文本（`pkg@uid` → 裸包名）。
pub fn lookup_first(keys: &[String]) -> Option<String> {
    let guard = SPECS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let table = guard.as_ref()?;
    keys.iter().find_map(|key| table.get(key).cloned())
}

fn push_opt(table: &mut toml::map::Map<String, toml::Value>, key: &str, value: &Option<String>) {
    if let Some(value) = value {
        table.insert(key.to_string(), toml::Value::String(value.clone()));
    }
}

fn app_table(merged: &MergedAppConfig, package: &str) -> toml::Value {
    let mut app = toml::map::Map::new();
    app.insert(
        "package".to_string(),
        toml::Value::String(package.to_string()),
    );

    push_opt(&mut app, "manufacturer", &merged.manufacturer);
    push_opt(&mut app, "brand", &merged.brand);
    push_opt(&mut app, "marketname", &merged.marketname);
    push_opt(&mut app, "model", &merged.model);
    push_opt(&mut app, "name", &merged.name);
    push_opt(&mut app, "device", &merged.device);
    push_opt(&mut app, "product", &merged.product);
    push_opt(&mut app, "hardware", &merged.hardware);
    push_opt(&mut app, "board", &merged.board);
    push_opt(&mut app, "soc_model", &merged.soc_model);
    push_opt(&mut app, "fingerprint", &merged.fingerprint);
    push_opt(&mut app, "build_id", &merged.build_id);
    push_opt(&mut app, "display_id", &merged.display_id);
    push_opt(&mut app, "incremental", &merged.incremental);
    push_opt(&mut app, "security_patch", &merged.security_patch);
    push_opt(&mut app, "characteristics", &merged.characteristics);
    push_opt(&mut app, "android_version", &merged.android_version);

    match &merged.sdk_int {
        Some(NumberSetting::Value(value)) => {
            app.insert(
                "sdk_int".to_string(),
                toml::Value::Integer(i64::from(*value)),
            );
        }
        Some(NumberSetting::Delete) => {
            app.insert(
                "sdk_int".to_string(),
                toml::Value::String(crate::config::DELETE_MARKER.to_string()),
            );
        }
        None => {}
    }

    if let Some(dpi) = merged.dpi {
        app.insert("dpi".to_string(), toml::Value::Integer(i64::from(dpi)));
    }

    if let Some(props) = &merged.custom_props {
        let mut table = toml::map::Map::new();
        for (key, value) in props {
            // 派生键（指纹解析出的 ro.build.type/tags）不写进 spec：模块解析 spec 后
            // 会再用 fingerprint 重新派生一次，写成显式条目会改变 patch-only 门控语义。
            if merged.derived_props.contains(key) {
                continue;
            }
            table.insert(key.clone(), toml::Value::String(value.clone()));
        }
        if !table.is_empty() {
            app.insert("custom_props".to_string(), toml::Value::Table(table));
        }
    }

    app.insert(
        "force_denylist_unmount".to_string(),
        toml::Value::Boolean(merged.force_denylist_unmount),
    );
    app.insert(
        "hide_maps".to_string(),
        toml::Value::Array(
            merged
                .hide_maps
                .iter()
                .map(|value| toml::Value::String(value.clone()))
                .collect(),
        ),
    );
    app.insert(
        "companion_resetprop".to_string(),
        toml::Value::Boolean(merged.companion_resetprop),
    );

    toml::Value::Table(app)
}

fn render_doc(config: &Config, merged: &MergedAppConfig, package: &str) -> String {
    let mut root = toml::map::Map::new();
    root.insert("debug".to_string(), toml::Value::Boolean(config.debug));
    root.insert(
        "default_force_denylist_unmount".to_string(),
        toml::Value::Boolean(config.default_force_denylist_unmount),
    );
    root.insert(
        "default_hide_maps".to_string(),
        toml::Value::Array(
            config
                .default_hide_maps
                .iter()
                .map(|value| toml::Value::String(value.clone()))
                .collect(),
        ),
    );
    root.insert(
        "apps".to_string(),
        toml::Value::Array(vec![app_table(merged, package)]),
    );
    toml::to_string(&toml::Value::Table(root)).unwrap_or_default()
}

/// 把所有配置包渲染成 `pkg → TOML` 的内存表。
fn render_map(config: &Config) -> HashMap<String, String> {
    let mut packages: Vec<String> = config.apps.iter().map(|app| app.package.clone()).collect();
    for template in config.templates.values() {
        packages.extend(template.packages.iter().cloned());
    }
    packages.sort();
    packages.dedup();

    let mut table = HashMap::with_capacity_and_hasher(packages.len(), Default::default());
    for package in packages {
        if let Some(merged) = config.get_merged_config(&package) {
            table.insert(package.clone(), render_doc(config, &merged, &package));
        }
    }
    table
}

/// companion 侧调用：`config.toml` 的内容变了（mtime 或长度）才重新渲染内存表。
///
/// 身份只在**渲染成功之后**登记。原先先登记 mtime 再读文件，inotify 线程在写入
/// 进行到一半时被唤醒就会踩空：读到空文件（合法 TOML）⇒ 渲染出 0 个 spec，或者
/// 解析失败 ⇒ 沿用旧表，而随后写完的那次事件因为 mtime 没变被当成「已渲染」跳过，
/// 于是 companion 一直端着一张坏表——所有 app 的 `GetSpec` 都拿不到配置，模块
/// 对全部 app 静默失效（日志里只有 companion 自己的 fg observer 行），直到有人
/// 再碰一下配置文件（2026-12-06 真机实锤：同一份配置原地 `cp` 12 次，1 次打出
/// `Rendered 0 per-package spec(s)`）。
///
/// 现在登记的是「读完之后」的 (mtime, 长度)：写入完成后两者至少一个会变，inotify
/// 线程的后续事件、以及每个请求开头的这次检查，都会重新渲染——模块取 spec 之前
/// 先走到这里，所以同一个请求就能拿到修好的表。
///
/// 解析失败不登记为已渲染（下次事件/请求重试），但记住失败的身份：同一份坏文件
/// 不反复重试、不重复告警。
pub fn maybe_render() {
    maybe_render_at(crate::CONFIG_PATH);
}

fn maybe_render_at(path: &str) {
    // 串行化整个「检查 → 读 → 渲染」：inotify 线程与各请求线程同时进来时，
    // 后进的要能看到先进的登记结果，否则旧内容可能覆盖新内容。
    let mut state = RENDER_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let Some(current) = file_id_at(path) else {
        return;
    };
    if state.rendered == Some(current) || state.failed == Some(current) {
        return;
    }

    // 读完后身份若又变了，这里登记的是读完那一刻的身份；文件之后仍在变的话，
    // 下一次事件/请求会再渲染一次。写入方「截断后、落笔前」的空文件同样只是一份
    // 瞬时快照：它登记的身份长度是 0，写完后长度一变就会重渲染。
    let Some((content, id)) = read_stable_at(path) else {
        return;
    };

    match Config::from_toml(&content) {
        Ok(config) => {
            let table = render_map(&config);
            let count = table.len();
            *SPECS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(table);
            state.rendered = Some(id);
            state.failed = None;
            info!("Rendered {count} per-package spec(s) in memory");
        }
        Err(err) => {
            state.failed = Some(id);
            warn!("Spec render skipped, config load failed: {err:#}");
        }
    }
}

/// companion 侧调用一次：起一个 inotify 监听线程，配置文件被写入/替换时立刻重渲染。
/// 纯事件驱动，不做周期轮询。
pub fn ensure_watcher() {
    WATCHER.get_or_init(|| {
        std::thread::spawn(|| {
            #[cfg(target_os = "android")]
            watch_config_events();
        });
    });
}

#[cfg(target_os = "android")]
fn watch_config_events() {
    use rustix::fs::inotify::{self, WatchFlags};

    // `OwnedFd`：fd 由 RAII 关闭，不必手工 `close`，也不会在出错路径上泄漏。
    let fd = match inotify::init(inotify::CreateFlags::CLOEXEC) {
        Ok(fd) => fd,
        Err(err) => {
            warn!("inotify_init1 failed: {err}");
            return;
        }
    };

    let mask = WatchFlags::CLOSE_WRITE
        | WatchFlags::MOVED_TO
        | WatchFlags::MODIFY
        | WatchFlags::ATTRIB
        | WatchFlags::CREATE
        | WatchFlags::DELETE;
    let mut watched = false;
    for dir in [
        "/data/adb/device_faker/config",
        "/data/adb/device_faker",
        "/data/adb",
    ] {
        if inotify::add_watch(&fd, dir, mask).is_ok() {
            watched = true;
            break;
        }
    }
    if !watched {
        warn!("inotify_add_watch failed, config hot reload disabled");
        return;
    }

    // 只需要「有事件」这个信号，事件内容读完即丢。读不到（EOF / 出错）即退出线程。
    // `rustix::io::read` **不**自动重试 EINTR（它只是 `syscall!` 的一层解码），所以这里
    // 的行为与旧实现一致：被信号打断返回 `Err(INTR)` 时同样结束监视线程。
    let mut buf = [0u8; 4096];
    while rustix::io::read(&fd, &mut buf).is_ok_and(|n| n > 0) {
        maybe_render();
    }
}

#[cfg(all(test, target_os = "android"))]
mod tests {
    use super::*;
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };

    use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, UTIME_OMIT, utimensat};

    const STALE: &str = "com.devicefaker.spec_stale";

    fn lookup() -> Option<String> {
        lookup_first(&[STALE.to_string()])
    }

    /// 把文件的 mtime 钉到指定时刻，模拟「两次写入落在内核同一个时钟刻度里」。
    fn pin_mtime(path: &str, at: SystemTime) {
        let since_epoch = at.duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let times = Timestamps {
            // 访问时间不动
            last_access: Timespec {
                tv_sec: 0,
                tv_nsec: UTIME_OMIT,
            },
            last_modification: Timespec {
                tv_sec: since_epoch.as_secs() as i64,
                tv_nsec: since_epoch.subsec_nanos() as i64,
            },
        };
        utimensat(CWD, path, &times, AtFlags::empty()).expect("utimensat failed");
    }

    /// 清掉被测试动过的全局状态。
    fn reset_state() {
        *SPECS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        let mut state = RENDER_STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.rendered = None;
        state.failed = None;
    }

    /// 写入方反复原地重写同一个文件（与 `cp` 覆盖已有文件同形：先截断再写），读取方
    /// 拿到的「内容 + 身份」必须自洽：身份描述的就是读到的内容，且内容是某一刻的
    /// 完整快照（某一个版本的空前缀——不会是两个版本拼起来的）。
    #[test]
    fn stable_read_returns_a_self_consistent_snapshot() {
        let path = "/data/local/tmp/df_spec_stable.toml";
        let small = "[[apps]]\npackage = \"a\"\n".to_string();
        let large = format!("# {}\n[[apps]]\npackage = \"a\"\n", "x".repeat(400_000));
        let running = Arc::new(AtomicBool::new(true));

        std::thread::spawn({
            let (small, large) = (small.clone(), large.clone());
            let running = Arc::clone(&running);
            move || {
                while running.load(Ordering::Relaxed) {
                    for text in [&small, &large] {
                        let _ = std::fs::write(path, text);
                    }
                }
            }
        });

        let mut reads = 0;
        while reads < 300 {
            if let Some((content, id)) = read_stable_at(path) {
                assert_eq!(
                    id.len as usize,
                    content.len(),
                    "identity does not describe the content that was read"
                );
                assert!(
                    small.starts_with(&content) || large.starts_with(&content),
                    "mixed content: {} bytes",
                    content.len()
                );
                reads += 1;
            }
        }

        running.store(false, Ordering::Relaxed);
        let _ = std::fs::remove_file(path);
    }

    /// 回归：inotify 线程撞上「截断后、落笔前」的空文件，渲染出 0 个 spec；文件写满时
    /// mtime 与空文件那一刻相同（同一个内核时钟刻度）。只比 mtime 的旧实现会把这张
    /// 空表一直端着，所有 app 静默失效；带长度的身份会在写满后重新渲染。
    #[test]
    fn refill_with_unchanged_mtime_is_rerendered() {
        let path = "/data/local/tmp/df_spec_refill.toml";
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);

        std::fs::write(path, "").unwrap();
        pin_mtime(path, at);
        maybe_render_at(path);
        assert!(
            lookup().is_none(),
            "an empty config must not produce a spec"
        );

        std::fs::write(path, format!("[[apps]]\npackage = \"{STALE}\"\n")).unwrap();
        pin_mtime(path, at);
        maybe_render_at(path);
        assert!(
            lookup().is_some(),
            "the refilled config was never re-rendered (mtime unchanged)"
        );

        let _ = std::fs::remove_file(path);
        reset_state();
    }

    /// 回归：解析失败不能登记成「已渲染」——用户修好文件时 mtime 可能和坏文件那一刻
    /// 相同，旧实现会跳过修复后的内容，继续沿用旧表。
    #[test]
    fn broken_config_is_retried_after_it_is_fixed() {
        let path = "/data/local/tmp/df_spec_broken.toml";
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_001);

        std::fs::write(path, "[[apps]\npackage = ").unwrap();
        pin_mtime(path, at);
        maybe_render_at(path);
        assert!(lookup().is_none(), "broken config produced a spec");

        std::fs::write(path, format!("[[apps]]\npackage = \"{STALE}\"\n")).unwrap();
        pin_mtime(path, at);
        maybe_render_at(path);
        assert!(
            lookup().is_some(),
            "the fixed config was never re-rendered (failure had been marked as rendered)"
        );

        let _ = std::fs::remove_file(path);
        reset_state();
    }

    /// 同一份坏文件不反复解析：第二次 `maybe_render` 不应再产生告警。
    #[test]
    fn unchanged_broken_config_is_not_retried() {
        let path = "/data/local/tmp/df_spec_broken_once.toml";

        std::fs::write(path, "[[apps]\npackage = ").unwrap();
        maybe_render_at(path);
        let failed = RENDER_STATE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .failed;
        assert!(failed.is_some(), "broken config must be recorded as failed");

        // 内容不变 → 身份不变 → 跳过。这里只验证「失败身份」确实被记住；
        // 是否真的跳过解析，看 WARN 只出现一次（日志断言不在单测范围内）。
        maybe_render_at(path);
        assert_eq!(
            RENDER_STATE
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .failed,
            failed
        );

        let _ = std::fs::remove_file(path);
        reset_state();
    }
}
