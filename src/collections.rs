// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 不使用 `RandomState` 的哈希集合类型别名。
//!
//! `std::collections::HashMap::new()` / `HashSet::new()` 以及 `indexmap::IndexMap`
//! 的默认 `new()` 都使用 `RandomState`，而 `RandomState::new()` 会访问 std 内部的
//! `thread_local!(KEYS)`。Android 上 Rust std 的 `thread_local!` 走 `pthread_key_create`，
//! 析构函数位于本模块的 std 代码里；模块随后被 `DlCloseModuleLibrary` 卸载，进程的
//! pthread_key 表里就留下指向已卸载代码的悬空析构。
//!
//! 这里统一换成固定密钥的 `DefaultHasher`（SipHash-1-3，不访问 TLS）。键都是本机配置 /
//! 属性名，不面向不可信输入做抗碰撞保护；固定种子也让输出顺序确定、便于复现。
//!
//! 用法注意：别名类型没有 `new()`（那只是默认 `RandomState` 的特有 impl），
//! 用 `Default::default()` 构造空表，`with_capacity_and_hasher` 带容量构造。

use std::collections::hash_map::DefaultHasher;
use std::hash::BuildHasherDefault;

/// 确定性哈希（无 TLS）的 `HashMap`。
pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<DefaultHasher>>;
/// 确定性哈希（无 TLS）的 `HashSet`。
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<DefaultHasher>>;
/// 保留插入顺序、确定性哈希（无 TLS）的 `IndexMap`。
pub type IndexMap<K, V> = indexmap::IndexMap<K, V, BuildHasherDefault<DefaultHasher>>;
