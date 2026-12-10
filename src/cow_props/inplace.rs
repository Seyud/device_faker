// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 降级路径：原地 COW remap（`PropBackend::resolve` 失败时）与 `hide_maps` 卸载。

use std::{cell::RefCell, ffi::c_void};

use log::info;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

use crate::procmaps;

use super::mappings::PropAreaMapping;

// ── COW 范围缓存（per-thread，避免重复 remap 同一区域）────────────────────

struct PropRange {
    start: usize,
    end: usize,
}

thread_local! {
    // 已用 const {} 包裹，此 nightly 的 lint 仍误报（bug），allow 压制。
    #[allow(clippy::missing_const_for_thread_local)]
    static COW_RANGES: RefCell<Vec<PropRange>> = const { RefCell::new(Vec::new()) };
}

// ── 降级路径：原地 COW remap ───────────────────────────────────────────────

/// 确保 `prop_ptr` 所在的 `/dev/__properties__/*` 映射已被原地 COW remap。
///
/// ⚠️ 这条路径会让该映射在 `/proc/self/maps` 里从 `r--s` 变成 `rw-p`，
/// 仅在后端解析失败（`PropBackend::resolve` 返回 Err）时使用。
pub(super) fn ensure_prop_area_private(
    prop_ptr: *const u8,
    mappings: &[PropAreaMapping],
) -> anyhow::Result<()> {
    let addr = prop_ptr as usize;

    // 缓存命中检查
    let cached = COW_RANGES.with(|r| {
        r.borrow()
            .iter()
            .any(|range| addr >= range.start && addr < range.end)
    });
    if cached {
        return Ok(());
    }

    // 找到包含 prop_ptr 的映射
    let mapping = mappings
        .iter()
        .find(|m| addr >= m.start && addr < m.end)
        .ok_or_else(|| {
            anyhow::anyhow!("prop_info at {addr:#x} not in any /dev/__properties__ mapping")
        })?;

    let size = mapping.end - mapping.start;

    // `OwnedFd`：fd 在 mmap 之前打开、由 RAII 在 mmap 之后关闭（作用域到函数尾）。
    let fd = rustix::fs::open(
        mapping.path.as_str(),
        rustix::fs::OFlags::RDONLY,
        rustix::fs::Mode::empty(),
    )
    .map_err(|err| anyhow::anyhow!("open({path}): {err}", path = mapping.path))?;

    // SAFETY: `MAP_FIXED` 原地替换 [start, start+size) 这一段已存在的映射（来自
    // `/proc/self/maps` 快照）；`size` 与 `offset` 均取自同一快照，且 offset 为页对齐。
    let ret = unsafe {
        mmap(
            mapping.start as *mut c_void,
            size,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::PRIVATE | MapFlags::FIXED,
            &fd,
            mapping.offset,
        )
    };
    drop(fd);

    if let Err(err) = ret {
        anyhow::bail!(
            "mmap COW remap failed for {path}: {err}",
            path = mapping.path
        );
    }

    COW_RANGES.with(|r| {
        r.borrow_mut().push(PropRange {
            start: mapping.start,
            end: mapping.end,
        });
    });

    info!(
        "COW remapped {path} [{start:#x}-{end:#x}]",
        path = mapping.path,
        start = mapping.start,
        end = mapping.end
    );
    Ok(())
}

/// munmap `/dev/__properties__/*` 中路径匹配指定模式的映射（`hide_maps` 配置项）。
/// 这些属性值为空，munmap 不影响任何功能。
///
/// **不会**卸载任何真实属性区映射（真实映射保留，副本另行建立）；
/// 这里只处理用户显式配置的 `hide_maps` 模式。因此被 `hide_maps` 清掉的区不会再
/// 参与后续克隆（`collect_prop_area_mappings` 已看不到它），行为与改动前一致。
pub fn unmap_prop_areas(patterns: &[String]) {
    if patterns.is_empty() {
        return;
    }

    let Ok(maps) = std::fs::read_to_string(procmaps::SELF_MAPS) else {
        return;
    };

    for line in maps.lines() {
        if !line.contains(procmaps::PROP_AREA_PREFIX) {
            continue;
        }
        if !patterns.iter().any(|p| line.contains(p.as_str())) {
            continue;
        }

        let Some(region) = procmaps::parse_region(line) else {
            continue;
        };

        // SAFETY: `region` 来自刚读取的 `/proc/self/maps`，起点与大小如实传给内核。
        if unsafe { munmap(region.start as *mut c_void, region.size()) }.is_ok() {
            info!("Unmapped prop area: {:x}-{:x}", region.start, region.end);
        }
    }
}

/// 清空本线程的原地 COW 范围缓存（一次 Apply 结束后调用）。
pub(super) fn clear_ranges() {
    COW_RANGES.with(|r| r.borrow_mut().clear());
}
