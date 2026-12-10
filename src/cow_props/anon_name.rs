// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 匿名 VMA 命名（中性名 `linker_alloc`，含内核能力探测）。
//!
//! 名字**必须中性**：maps 里出现的任何模块相关字样（device_faker / zygisk / libdf /
//! prop-area / memfd…）本身就会变成新的指纹。用 `linker_alloc`——bionic/linker 本就
//! 大量产出 `r--p [anon:linker_alloc]`，同形易混。

use std::ffi::c_void;

use log::{info, warn};
use rustix::mm::{MapFlags, ProtFlags, mmap_anonymous, munmap};

use crate::procmaps;

/// 副本匿名映射的 VMA 名。**必须中性**：maps 里出现的任何模块相关字样
/// （device_faker / zygisk / libdf / prop-area / memfd …）本身就会变成新的指纹。
/// 用 linker_alloc——bionic/linker 本就大量产出 `r--p [anon:linker_alloc]`，同形易混。
pub(super) const CLONE_ANON_NAME: &std::ffi::CStr = c"linker_alloc";

/// [`CLONE_ANON_NAME`] 的 `&str` 视图（核对 maps 时用；与上面的名字同源）。
pub(super) const CLONE_ANON_NAME_STR: &str = match CLONE_ANON_NAME.to_str() {
    Ok(name) => name,
    Err(_) => "",
};

/// 命名能力：0=未知，1=可用，2=不可用。
static ANON_NAME_OK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// 内核的匿名 VMA 命名能力是否**已确认可用**（探针通过）。
pub(super) fn anon_naming_available() -> bool {
    ANON_NAME_OK.load(std::sync::atomic::Ordering::Relaxed) == 1
}

/// 尽力给副本打上中性 VMA 名；**探测失败则永久回退无名**（不 `uname`、不版本判断）。
///
/// 不能拿正式副本做试验：部分 OEM 4.x 内核上 `prctl` 看似成功，maps 却变成
/// `[anon:<fault>]`，且清名抹不掉——比 stock 无名更扎眼。先用一次性探针映射试。
pub(super) fn name_anon_vma(ptr: *mut c_void, size: usize) {
    use std::sync::atomic::Ordering;
    match ANON_NAME_OK.load(Ordering::Relaxed) {
        1 => {
            set_anon_name(ptr, size);
        }
        2 => {}
        _ => {
            let ok = probe_anon_naming();
            info!("VMA anon naming probe: ok={ok}");
            if ok {
                ANON_NAME_OK.store(1, Ordering::Relaxed);
                set_anon_name(ptr, size);
            } else {
                ANON_NAME_OK.store(2, Ordering::Relaxed);
                warn!("VMA anon naming unusable on this kernel; clones stay unnamed");
            }
        }
    }
}

/// 一次性探针：临时匿名页上试命名，核对 maps；失败则丢弃，不碰真实副本。
fn probe_anon_naming() -> bool {
    let size = 0x20000usize; // 与属性区副本同尺寸（128KiB）
    let Ok(page) = (unsafe { anonymous_mapping(size) }) else {
        return false;
    };
    let set_ok = set_anon_name(page, size);
    let name_ok = anon_vmas_named(&[page as usize], CLONE_ANON_NAME_STR)[0];
    info!("VMA anon naming probe page={page:p} set_ok={set_ok} name_ok={name_ok}");
    let _ = unsafe { munmap(page, size) };
    set_ok && name_ok
}

/// `mmap(NULL, size, RW, MAP_PRIVATE | MAP_ANONYMOUS)`。
///
/// # Safety
///
/// 调用方要保证返回的映射按请求的大小与权限使用；`size` 不能为 0。
pub(super) unsafe fn anonymous_mapping(size: usize) -> std::io::Result<*mut c_void> {
    // `mmap_anonymous` 自带 `MAP_ANONYMOUS`（`MapFlags` 刻意不暴露 `ANON`）。
    // rustix 返回它自己的 `Errno`；在边界上转成 `std::io::Error`（保留 errno，日志里
    // 显示的是同一种 "N os error" 文案）。
    unsafe {
        mmap_anonymous(
            std::ptr::null_mut(),
            size,
            ProtFlags::READ | ProtFlags::WRITE,
            MapFlags::PRIVATE,
        )
    }
    .map_err(std::io::Error::from)
}

/// 设置 VMA 名；返回 prctl 是否成功。
///
/// 名字必须放在**不随 Zygisk DlClose 卸载**的堆上：部分内核对
/// `PR_SET_VMA_ANON_NAME` 不 `strndup` 而是持用户指针，so 卸载后
/// maps 读名 fault，显示成 `[anon:<fault>]`。
pub(super) fn set_anon_name(ptr: *mut c_void, size: usize) -> bool {
    // `region` 只在系统调用期间被读取（内核按地址区间取 VMA）。
    let region = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size) };
    // SAFETY: `anon_name()` 返回的 `&CStr` 指向故意泄漏在堆上的缓冲，活到进程结束，
    // 内核在 prctl 里对它 strndup——部分 OEM 内核不复制而是一直持有这个指针，
    // 所以**不能**换成常量 `CLONE_ANON_NAME`（在 so 的 .rodata 里，DlClose 后读它 fault）。
    let name = anon_name();
    rustix::process::set_virtual_memory_region_name(region, Some(name)).is_ok()
}

/// 进程堆上的名字缓冲（**故意泄漏**，活到进程结束），以 `&'static CStr` 的形式交出去。
///
/// 用 `OnceLock` 保证只分配一次；`Box::leak` 让缓冲的生命周期是 `'static`，与内核
/// 持有指针的时长一致。
fn anon_name() -> &'static std::ffi::CStr {
    // `CStr` 是 DST，`OnceLock` 里存不了它本身——存 `&'static CStr`。
    // 分配一份**带结尾 NUL 的堆副本并故意泄漏**（`Box::leak`），常量本体仍留在 so 里。
    static NAME: std::sync::OnceLock<&'static std::ffi::CStr> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        // `Box::leak` 是关联函数而不是方法：`Box::leak(x)`，不能写成 `x.leak()`。
        let bytes: &'static [u8] = Box::leak(
            CLONE_ANON_NAME
                .to_bytes_with_nul()
                .to_vec()
                .into_boxed_slice(),
        );
        // SAFETY: 来源是合法 `&CStr` 的完整字节（含结尾 NUL），中间无 NUL。
        unsafe { std::ffi::CStr::from_bytes_with_nul_unchecked(bytes) }
    })
}

/// 一次读取 `/proc/self/maps`，核对多个 VMA 的名字是否等于 `want`。
///
/// 返回值与 `starts` 一一对应；maps 读不到、或某个起点在 maps 里没有对应行时为 `false`。
/// 做成批量的是因为每次核对都是一次全量读取：封印阶段逐副本各核对 2~3 次时，
/// 十来个副本就是二三十次全量读取，曾是 COW 路径里最贵的一步。
pub(super) fn anon_vmas_named(starts: &[usize], want: &str) -> Vec<bool> {
    let mut named = vec![false; starts.len()];
    let Ok(text) = std::fs::read_to_string(procmaps::SELF_MAPS) else {
        return named;
    };
    for region in procmaps::regions(&text) {
        let Some(slot) = starts.iter().position(|&start| start == region.start) else {
            continue;
        };
        named[slot] = anon_name_of(region.path) == want;
    }
    named
}

/// 取 maps 路径段里 `[anon:NAME]` 的 `NAME`；不是具名匿名映射时为空串。
fn anon_name_of(path: &str) -> &str {
    path.rfind("[anon:")
        .map_or("", |pos| path[pos + "[anon:".len()..].trim_end_matches(']'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_anon_vma_name() {
        assert_eq!(anon_name_of("[anon:linker_alloc]"), "linker_alloc");
        assert_eq!(anon_name_of("[anon:.bss]"), ".bss");
        // 内核读名失败时的形态
        assert_eq!(anon_name_of("[anon:<fault>]"), "<fault>");
        assert_eq!(anon_name_of(""), "");
        assert_eq!(anon_name_of("/dev/__properties__/build_prop"), "");
        assert_eq!(anon_name_of("[anon:a] [anon:b]"), "b");
    }

    /// 内核确实支持命名时：命名 → 只读，名字保留；探针只跑一次。
    #[cfg(any(target_os = "android", target_os = "linux"))]
    #[test]
    fn naming_a_scratch_mapping_is_verifiable() {
        let size = 0x20000usize;
        let page = unsafe { anonymous_mapping(size) }.expect("mmap");

        // 另一块不命名的对照映射，用来确认批量核对能区分「具名 / 无名」
        let blank = unsafe { anonymous_mapping(size) }.expect("mmap");

        name_anon_vma(page, size);
        let starts = [page as usize, blank as usize];
        let named = anon_vmas_named(&starts, CLONE_ANON_NAME_STR);
        if anon_naming_available() {
            assert_eq!(named, [true, false]);
        } else {
            // 本内核不支持命名：两块都是无名，且不再反复探测
            assert_eq!(named, [false, false]);
            assert_eq!(ANON_NAME_OK.load(std::sync::atomic::Ordering::Relaxed), 2);
        }

        unsafe {
            let _ = munmap(page, size);
            let _ = munmap(blank, size);
        }
    }

    #[test]
    fn missing_or_unreadable_entries_are_unnamed() {
        assert_eq!(anon_vmas_named(&[], "linker_alloc"), Vec::<bool>::new());
        // 0 不是任何映射的起点
        assert_eq!(anon_vmas_named(&[0], "linker_alloc"), vec![false]);
    }
}
