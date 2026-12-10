// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! bionic 属性接口的常量与符号入口。
//!
//! `__system_property_find` 的地址统一由 [`crate::sys::system_property_find`] 解析
//! （`dlsym` 的 `extern "C"` 声明也在那里），这里只做再导出，方便 `cow_props` 内部引用。

pub(crate) use crate::sys::{FnSystemPropertyFind, system_property_find as sys_prop_find};

/// bionic `PROP_VALUE_MAX`：inline 值上限（更长的值走 long 布局）。
pub(crate) const PROP_VALUE_MAX: usize = 92;
