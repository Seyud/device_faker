// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! `/proc/self/maps` 属性区映射收集与路径判定。

use crate::procmaps::{self, PROP_AREA_PREFIX};

// ── 映射收集 ───────────────────────────────────────────────────────────────

pub(super) struct PropAreaMapping {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) path: String,
    pub(super) offset: u64,
}

pub(super) fn collect_prop_area_mappings() -> Vec<PropAreaMapping> {
    let Ok(text) = std::fs::read_to_string(procmaps::SELF_MAPS) else {
        return vec![];
    };
    procmaps::regions(&text)
        .filter(|r| r.path.starts_with(PROP_AREA_PREFIX))
        .map(|r| PropAreaMapping {
            start: r.start,
            end: r.end,
            path: r.path.to_string(),
            offset: r.offset,
        })
        .collect()
}

/// 判断路径是否为 build 相关的 prop_area。
pub(super) fn is_build_area(path: &str) -> bool {
    path.contains("build_prop")
        || path.contains("build_odm_prop")
        || path.contains("build_vendor_prop")
        || path.contains("default_prop")
}

/// 路径是否命中 `hide_maps` 配置的模式。
pub(super) fn path_is_hidden(path: &str, patterns: &[String]) -> bool {
    patterns
        .iter()
        .any(|p| !p.is_empty() && path.contains(p.as_str()))
}
