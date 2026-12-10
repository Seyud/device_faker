// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 系统调用与 C 库接口的统一入口。
//!
//! 系统调用与 C 库接口的统一入口。
//!
//! 绝大多数系统调用走 [`rustix`]（失败返回 `Result`，没有 `MAP_FAILED` / `-1` 这类
//! 可漏判的哨兵值；fd 由 `OwnedFd` 管理）。只有下面四种情况 rustix **在 android 目标上
//! 不提供**，在本文件里显式声明 `unsafe extern "C"` 直接链到 bionic：
//!
//! | 接口 | rustix 为什么没有 |
//! | --- | --- |
//! | [`dlsym`] | rustix 不做动态链接器接口；而解析 bionic 的 `__system_property_find` 是硬需求 |
//! | [`kill`] 的信号 0 | `rustix::process::Signal` 是 `NonZeroI32`，表达不了「零信号存在性探测」 |
//! | [`syscall`] 发 `pidfd_open` | `rustix::process::pidfd_open` 用 `#[cfg(target_os = "linux")]` 门控，**android 目标上不存在** |
//! | [`localtime_r`] / [`Tm`] | rustix 没有时区转换 |
//!
//! 这些声明都对照过 NDK 的 bionic 头文件（`dlfcn.h` / `signal.h` / `unistd.h` / `time.h`），
//! 改签名前先对一遍。
//!
//! 关于 libc：本 crate 自己**不写** `libc::`，C 类型一律用 `std::ffi`；但 libc crate
//! 仍在依赖树里（rustix 在 android 上走它的 libc 后端，memmap2 / prop-rs-android /
//! zygisk-api 也各自直接依赖），二进制并没有甩掉 libc。

use std::ffi::{c_char, c_int, c_long, c_uint, c_void};

// ── bionic 动态符号 ────────────────────────────────────────────────────────

/// bionic `const prop_info* __system_property_find(const char* name)` 的函数签名。
pub(crate) type FnSystemPropertyFind = unsafe extern "C" fn(*const c_char) -> *const c_void;

/// `RTLD_DEFAULT`：在已加载的全部对象里按加载顺序查符号。
///
/// bionic `dlfcn.h` 对 64 位目标定义为 `((void*) 0)`。
const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();

unsafe extern "C" {
    /// `dlsym(RTLD_DEFAULT, name)`。bionic 导出；`dlfcn.h`。
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// 按 `RTLD_DEFAULT` 查找已加载的 C 符号；找不到返回 `None`。
///
/// # Safety
///
/// 调用方要保证返回的指针只按符号真实的签名使用。
unsafe fn dlsym_default(name: &std::ffi::CStr) -> Option<*mut c_void> {
    let sym = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
    if sym.is_null() { None } else { Some(sym) }
}

/// bionic `__system_property_find` 的函数指针；符号不存在时为 `None`。
///
/// 这是该地址在 crate 内的**唯一**来源：`cow_props`（属性伪装）与
/// `prop_backend`（定位 bionic 后端结构）都从这里取，别处不要再各写一遍 `dlsym`。
pub(crate) fn system_property_find() -> Option<FnSystemPropertyFind> {
    // SAFETY: 符号名是 bionic 导出的 `const prop_info* __system_property_find(const char*)`，
    // 与 `FnSystemPropertyFind` 的签名一致。
    let sym = unsafe { dlsym_default(c"__system_property_find") }?;
    Some(unsafe { std::mem::transmute::<*mut c_void, FnSystemPropertyFind>(sym) })
}

// ── 进程存在性 ─────────────────────────────────────────────────────────────

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

/// `kill(pid, 0)`：只做权限与存在性检查、不投递信号。返回进程是否存在（且有权发信号）。
///
/// `rustix::process::kill_process` 收的是 `Signal`（`NonZeroI32`），没法表达信号 0，
/// 所以这里直接声明。会话存活判定依赖它的精确语义（ESRCH = 不存在；EPERM = 存在但无权限，
/// 视为存活），**不要换成读 `/proc/<pid>` 或 `cmdline`**（app 进程 specialize 早期
/// cmdline 会短暂为空，曾把活着的会话判死）。
///
/// `pid == 0` 恒返回 `false`：`kill(0, 0)` 的 0 是「调用方所在进程组」，不是无效 pid，
/// 内核会真的去检查整个进程组并返回成功。
pub(crate) fn process_exists(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    // SAFETY: 只有整型参数，无指针。
    unsafe { kill(pid as c_int, 0) == 0 }
}

// ── pidfd ──────────────────────────────────────────────────────────────────

/// `pidfd_open(2)` 的系统调用号（asm-generic 编号，arm64 与 x86_64 同为 434）。
const SYS_PIDFD_OPEN: c_long = 434;

unsafe extern "C" {
    /// `syscall(number, ...)`。bionic 自 API 1 起稳定导出；`unistd.h`。
    fn syscall(number: c_long, ...) -> c_long;
}

/// `pidfd_open(pid, 0)`：拿到一个在进程退出时变为可读的 fd。
///
/// 为什么是裸系统调用而不是 bionic 的 `pidfd_open()` 包装：包装函数标注
/// `__INTRODUCED_IN(31)`，而本 crate 的链接目标是 API 29。硬链接引用一个目标设备
/// bionic 里可能没有的符号，会让整个 so 在加载期解析失败（模块直接加载不了）。
/// 裸系统调用在内核 < 5.3（未 backport）时返回 `ENOSYS`，调用方据此退回轮询——
/// 这正是原有的探测语义。
///
/// **不能按内核版本号判断是否支持**：evergo 的 `4.14.357-Mix` 自定义内核已 backport
/// （实测 pidfd 可读唤醒精确命中子进程退出），所以只按系统调用的真实返回值探测。
///
/// 为什么不用 `rustix::process::pidfd_open`：它被 `#[cfg(target_os = "linux")]`
/// 门控，`target_os = "android"` 不在其列。
pub(crate) fn pidfd_open(pid: u32) -> std::io::Result<std::os::fd::OwnedFd> {
    use std::os::fd::{FromRawFd, OwnedFd};

    // SAFETY: 只有整型参数，无指针。
    let fd: c_long = unsafe { syscall(SYS_PIDFD_OPEN, pid as c_int, 0 as c_uint) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: fd 由上面的系统调用返回，所有权归我们。
    Ok(unsafe { OwnedFd::from_raw_fd(fd as std::os::fd::RawFd) })
}

// ── 本地时间 ───────────────────────────────────────────────────────────────

/// bionic `struct tm`（`time.h`）。只用到日志时间戳需要的字段。
///
/// 布局必须与 bionic 一致：9 个 `int` + `long tm_gmtoff` + `char* tm_zone`。
#[repr(C)]
pub(crate) struct Tm {
    pub sec: c_int,
    pub min: c_int,
    pub hour: c_int,
    pub mday: c_int,
    pub mon: c_int,
    /// 距 1900 年的年数
    pub year: c_int,
    pub wday: c_int,
    pub yday: c_int,
    pub isdst: c_int,
    pub gmtoff: c_long,
    pub zone: *const c_char,
}

/// 全零：等价于日志时间戳里的 1900-01-01 00:00:00。含裸指针字段，不能 derive。
impl Default for Tm {
    fn default() -> Self {
        Self {
            sec: 0,
            min: 0,
            hour: 0,
            mday: 0,
            mon: 0,
            year: 0,
            wday: 0,
            yday: 0,
            isdst: 0,
            gmtoff: 0,
            zone: std::ptr::null(),
        }
    }
}

unsafe extern "C" {
    /// `localtime_r(timer, result)`：成功返回 `result`，失败返回空指针。
    fn localtime_r(timer: *const i64, result: *mut Tm) -> *mut Tm;
}

/// 把 Unix 秒数转成设备本地时间（跟随系统时区，等价于 `localtime_r`）。
/// 失败（`localtime_r` 返回空）返回 `None`。
pub(crate) fn local_time(unix_secs: i64) -> Option<Tm> {
    // SAFETY: `tm` 全零对 libc 是合法输入，`localtime_r` 会覆盖它；返回值非空即写入成功。
    // bionic 的 `time_t` 在 64 位目标上是 64 位。
    let mut tm = Tm::default();
    let ok = !unsafe { localtime_r(&unix_secs, &mut tm) }.is_null();
    ok.then_some(tm)
}

/// 本地时间 → `YYYY-MM-DD HH:MM:SS ±HH:MM`（日志横幅用）。
pub(crate) fn format_local_offset(tm: &Tm) -> String {
    let offset = tm.gmtoff;
    let sign = if offset < 0 { '-' } else { '+' };
    let abs = offset.unsigned_abs();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}{:02}:{:02}",
        tm.year + 1900,
        tm.mon + 1,
        tm.mday,
        tm.hour,
        tm.min,
        tm.sec,
        sign,
        abs / 3600,
        (abs % 3600) / 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `kill(pid, 0)`：自己存在 ⇒ true；pid 0 被显式当作无效 ⇒ false。
    #[test]
    fn process_exists_matches_reality() {
        assert!(process_exists(std::process::id()));
        // 0 是「调用方进程组」而不是一个进程；存在性探测必须把它当无效，
        // 否则任何调用方漏判都会得到「永远存在」。
        assert!(!process_exists(0));
    }

    /// `localtime_r` 的结构体布局与 bionic 一致时，零点时间能还原出合理的年月日。
    #[test]
    fn local_time_decodes_a_known_instant() {
        // 2026-01-01 00:00:00 UTC
        let tm = local_time(1_767_225_600).expect("localtime_r failed");
        assert_eq!(tm.year + 1900, 2026);
        assert_eq!(tm.mon, 0);
        assert_eq!(tm.mday, 1);
        // 时区偏移是 15 分钟的整数倍
        assert_eq!(tm.gmtoff % 900, 0);

        let text = format_local_offset(&tm);
        // 精确的时分随设备时区变化，只校验形状
        assert_eq!(text.len(), "YYYY-MM-DD HH:MM:SS +HH:MM".len());
        assert!(text.starts_with("2026-01-01"), "{text}");
    }
}
