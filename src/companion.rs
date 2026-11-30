// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! companion（root 常驻进程）侧的协议入口与模块装配。
//!
//! 分层（子模块各管一件事，避免单文件膨胀成上帝模块）：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`protocol`] | 线路协议类型 + 长度前缀帧读写 |
//! | [`apply`] | `Apply` 编排：去重、接管、采样 originals、登记未激活会话 |
//! | [`session`] | 前台门控会话状态机（D1/D4）：登记、激活/恢复、死亡回收 |
//! | [`watch`] | 会话死亡监视：pidfd+epoll 事件驱动，老内核退 1 Hz 轮询 |
//! | [`fgsource`] | 前台源装配：惰性启动 UidObserver（失败退 dumpsys 轮询） |
//! | [`props`] | 属性机械层：resetprop 写入/删除、备份采样、属性区 rebuild |
//! | [`density`] | 密度（`wm density`）读写与恢复 |
//! | [`logfile`] | 日志落盘与日志级别同步 |
//! | [`procs`] | 进程工具：存活判定、僵尸子进程收割 |
//!
//! 前台门控真值来自 [`crate::fg_observer`]（ActivityManager `PROCESS_STATE_TOP`），
//! 具体语义见 [`session`] 的状态机表。

mod apply;
mod density;
mod fgsource;
mod logfile;
mod procs;
mod props;
mod protocol;
mod session;
mod watch;

use std::{
    collections::{HashMap, HashSet},
    io::{Read, Write},
    os::unix::net::UnixStream,
};

use log::{error, warn};
use zygisk_api::api::{V4, ZygiskApi};

use self::{
    apply::apply_resetprop_session,
    logfile::write_log_lines,
    props::restore_properties,
    protocol::{ResetpropSessionRequest, read_companion_request, write_companion_response},
};

pub use self::protocol::{CompanionRequest, CompanionResponse, SpecRequest, WriteLogRequest};

pub fn spoof_system_props_via_companion(
    api: &mut ZygiskApi<V4>,
    prop_map: &HashMap<String, String>,
    explicit_props: &HashSet<String>,
    delete_props: &[String],
    package_name: &str,
    density: Option<u32>,
    debug: bool,
) -> anyhow::Result<()> {
    if prop_map.is_empty() && delete_props.is_empty() && density.is_none() {
        return Ok(());
    }

    let request = CompanionRequest::Apply(ResetpropSessionRequest {
        pid: std::process::id(),
        props: prop_map.clone(),
        explicit_props: explicit_props.iter().cloned().collect(),
        delete_props: delete_props.to_vec(),
        package_name: package_name.to_string(),
        density,
        debug,
    });

    let response = send_companion_command(api, &request)?;
    if response.status != 0 {
        anyhow::bail!(
            response
                .message
                .unwrap_or_else(|| "companion resetprop failed".to_string())
        );
    }

    // companion 侧现在自己管理会话状态与前台门控逻辑；
    // Zygisk 模块侧不再需要 ACTIVE_RESET_SESSION。
    Ok(())
}

pub fn send_companion_command(
    api: &mut ZygiskApi<V4>,
    request: &CompanionRequest,
) -> anyhow::Result<CompanionResponse> {
    let payload = serde_json::to_vec(request)?;
    let response = api
        .with_companion(|stream| -> anyhow::Result<CompanionResponse> {
            stream.write_all(&(payload.len() as u32).to_le_bytes())?;
            stream.write_all(&payload)?;
            stream.flush()?;

            let mut len_buf = [0u8; 4];
            stream.read_exact(&mut len_buf)?;
            let resp_len = u32::from_le_bytes(len_buf) as usize;
            let mut resp_buf = vec![0u8; resp_len];
            stream.read_exact(&mut resp_buf)?;

            let resp = serde_json::from_slice::<CompanionResponse>(&resp_buf)?;
            Ok(resp)
        })
        .map_err(|e| anyhow::anyhow!("Failed to talk to companion: {e}"))??;

    Ok(response)
}

pub fn handle_companion_request(stream: &mut UnixStream) {
    // companion 进程不会调用 ZygiskModule::on_load，因此需要自行初始化日志。
    #[cfg(target_os = "android")]
    crate::file_logger::init();

    // 配置热更新：inotify 监听 config.toml，变更时重渲染内存里的 per-package spec。
    crate::spec::ensure_watcher();
    crate::spec::maybe_render();

    let request = match read_companion_request(stream) {
        Ok(request) => request,
        Err(err) => {
            error!("Companion failed to parse request: {err}");
            let response = CompanionResponse::err("invalid request");
            if let Err(e) = write_companion_response(stream, &response) {
                warn!("Failed to write companion response: {e}");
            }
            return;
        }
    };

    match request {
        CompanionRequest::Apply(request) => {
            let response = match apply_resetprop_session(request) {
                Ok(backups) => CompanionResponse::ok_with_backups(backups),
                Err(err) => {
                    error!("Companion failed to apply resetprop session: {err}");
                    CompanionResponse::err(err.to_string())
                }
            };
            if let Err(e) = write_companion_response(stream, &response) {
                warn!("Failed to write companion response: {e}");
            }
        }
        CompanionRequest::Restore(request) => {
            let response = match restore_properties(request) {
                Ok(_) => CompanionResponse::ok(),
                Err(err) => {
                    error!("Companion failed to restore properties: {err}");
                    CompanionResponse::err(err.to_string())
                }
            };
            if let Err(e) = write_companion_response(stream, &response) {
                warn!("Failed to write companion response: {e}");
            }
        }
        CompanionRequest::Ping => {
            if let Err(e) = write_companion_response(stream, &CompanionResponse::ok()) {
                warn!("Failed to write companion response: {e}");
            }
        }
        CompanionRequest::GetSpec(request) => {
            let mut response = CompanionResponse::ok();
            response.spec = crate::spec::lookup_first(&request.keys);
            if let Err(e) = write_companion_response(stream, &response) {
                warn!("Failed to write companion response: {e}");
            }
        }
        CompanionRequest::WriteLog(request) => {
            let response = match write_log_lines(request) {
                Ok(_) => CompanionResponse::ok(),
                Err(err) => {
                    error!("Companion failed to write log: {err}");
                    CompanionResponse::err(err.to_string())
                }
            };
            if let Err(e) = write_companion_response(stream, &response) {
                warn!("Failed to write companion response: {e}");
            }
        }
    }
}
