// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! companion 日志落盘与日志级别同步。

use std::{
    fs::{self, OpenOptions},
    io::Write,
    sync::OnceLock,
};

use log::{LevelFilter, info};

use super::protocol::WriteLogRequest;

/// 版本 banner 去重：每个 companion 进程只打一条。
///
/// companion 在开机后由首个配置应用惰性拉起、常驻到下次重启，因此「每个
/// companion 进程一次」≈「每次开机一条」。不能放在 `pre_app_specialize`：那是
/// 每个 app 进程各跑一遍，一个应用（尤其多进程应用）会把 banner 刷成几十行。
pub(super) static BUILD_BANNER_LOGGED: OnceLock<()> = OnceLock::new();

/// 同步 companion 日志级别：debug=true 保持 Debug（保留 fg_observer/会话等观察性日志），
/// debug=false → Off（完全不写日志）。fork 出来的 CPU spoof 子进程会继承该级别，
/// 因此调用点必须在 fork 之前。
pub(super) fn sync_log_level(debug: bool) {
    crate::file_logger::set_level(if debug {
        LevelFilter::Debug
    } else {
        LevelFilter::Off
    });

    // 日志刚被打开的这一刻打版本 banner（真机排障第一现场：此前日志里没有任何
    // 版本信息，「用户装的是哪个构建」只能靠日志形态反推）。
    if debug {
        BUILD_BANNER_LOGGED.get_or_init(|| {
            info!("device_faker {}", crate::build_ident());
        });
    }
}

pub(super) const LOG_PATH: &str = "/data/adb/device_faker/logs/device_faker.log";

pub(super) fn write_log_lines(request: WriteLogRequest) -> anyhow::Result<()> {
    if request.lines.is_empty() {
        return Ok(());
    }

    write_log_lines_to_path(LOG_PATH, &request.lines)
}

pub(super) fn write_log_lines_to_path(path: &str, lines: &[String]) -> anyhow::Result<()> {
    if let Some(parent) = std::path::Path::new(path).parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;

    for line in lines {
        writeln!(file, "{line}")?;
    }

    file.flush()?;
    Ok(())
}
