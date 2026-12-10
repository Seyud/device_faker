// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 进程工具：存活判定（`kill(pid, 0)` + `starttime`）与僵尸子进程收割。

use std::fs;

use rustix::process::{WaitOptions, waitpid};

use crate::sys::process_exists;

/// 会话进程是否仍存活。
///
/// `kill(pid, 0)` 之外再比对 `/proc/<pid>/stat` 的 `starttime`：pid 会被系统回收
/// 复用，只看 `kill` 会把「已经死掉、pid 被别的进程接手」的会话判成存活，于是
/// 全局伪装值永远等不到恢复。
///
/// **不能用 `/proc/<pid>/cmdline` 做身份校验**（2026-11-30 真机实测踩坑）：app
/// 进程 specialize 早期（~90ms）cmdline 会短暂为空，用它判定会把**活着的**会话
/// 判死，于是 companion 模式刚 Apply 就被 reap、属性再也激活不了。`starttime`
/// 对同一进程恒定、对复用 pid 必然不同，且不会被运行期改写。
pub(super) fn session_process_alive(pid: u32, start_time: Option<u64>) -> bool {
    if !process_exists(pid) {
        return false;
    }
    match start_time {
        // 读不到（权限 / 竞态 / 进程退出中）时按存活处理：宁可晚一点恢复，
        // 也不要在目标 app 还在跑的时候把属性抽回去。
        Some(expected) => process_start_time(pid).is_none_or(|now| now == expected),
        None => true,
    }
}

/// 读取进程启动时刻（`/proc/<pid>/stat` 第 22 个字段 `starttime`，单位 clock tick）。
///
/// comm 字段（第 2 项）可能含空格和括号，所以从**最后一个 `')'`** 之后开始切分，
/// 那里正好是第 3 个字段 `state`；`starttime` 是它之后的第 19 项（0 基）。
pub(super) fn process_start_time(pid: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let tail = stat.get(stat.rfind(')')? + 1..)?;
    tail.split_whitespace().nth(19)?.parse::<u64>().ok()
}

/// 收割已退出的 fork 子进程（CPU spoof 挂载子进程等），避免僵尸积累。
pub(super) fn reap_zombie_children() {
    // `None` = 任意子进程（`-1`）；`Ok(None)` = 没有已退出的子进程，
    // `Err`（典型是 ECHILD：根本没有子进程）同样结束。两者都等价于旧实现的 `0 | -1`。
    while let Ok(Some(_)) = waitpid(None, WaitOptions::NOHANG) {}
}
