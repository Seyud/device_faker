// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! companion 线路协议：请求/响应类型与长度前缀（`[4-byte LE][JSON]`）帧读写。

use std::{
    collections::HashMap,
    io::{Read, Write},
    os::unix::net::UnixStream,
};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct WriteLogRequest {
    pub lines: Vec<String>,
}

pub(super) fn read_companion_request(stream: &mut UnixStream) -> anyhow::Result<CompanionRequest> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf)?;
    let payload_len = u32::from_le_bytes(len_buf) as usize;
    if payload_len == 0 {
        anyhow::bail!("empty request payload");
    }

    let mut payload = vec![0u8; payload_len];
    stream.read_exact(&mut payload)?;
    let request = serde_json::from_slice::<CompanionRequest>(&payload)?;
    Ok(request)
}

pub(crate) fn write_companion_response(
    stream: &mut UnixStream,
    response: &CompanionResponse,
) -> anyhow::Result<()> {
    let bytes = serde_json::to_vec(response)?;
    stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
    stream.write_all(&bytes)?;
    stream.flush()?;
    Ok(())
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct ResetpropSessionRequest {
    pub(crate) pid: u32,
    pub(crate) props: HashMap<String, String>,
    /// `custom_props` 里用户显式写出的 key：不受「本机不存在就不写」门控。
    #[serde(default)]
    pub(crate) explicit_props: Vec<String>,
    pub(crate) delete_props: Vec<String>,
    pub(crate) package_name: String,
    #[serde(default)]
    pub(crate) density: Option<u32>,
    /// 全局 debug 开关：debug=false 时 companion 完全不打印日志。
    #[serde(default)]
    pub(crate) debug: bool,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SpecRequest {
    pub keys: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct RestoreRequest {
    pub(crate) props: HashMap<String, String>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "cmd", content = "payload")]
pub enum CompanionRequest {
    /// 空请求：仅用于尽早拉起 companion（触发 spec 预渲染）。
    Ping,
    /// 取某个包的预渲染 TOML（按顺序尝试多个键：pkg@uid → pkg）。
    GetSpec(SpecRequest),
    Apply(ResetpropSessionRequest),
    Restore(RestoreRequest),
    WriteLog(WriteLogRequest),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CompanionResponse {
    pub status: i32,
    pub message: Option<String>,
    pub backups: Option<HashMap<String, String>>,
    /// `GetSpec` 的响应：命中包的 TOML 文本。
    #[serde(default)]
    pub spec: Option<String>,
}

impl CompanionResponse {
    pub fn ok() -> Self {
        Self {
            status: 0,
            message: None,
            backups: None,
            spec: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            status: -1,
            message: Some(msg.into()),
            backups: None,
            spec: None,
        }
    }

    pub fn ok_with_backups(backups: HashMap<String, String>) -> Self {
        Self {
            status: 0,
            message: None,
            backups: Some(backups),
            spec: None,
        }
    }
}
