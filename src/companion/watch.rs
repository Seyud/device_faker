// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 会话死亡监视：pidfd + epoll 事件驱动，老内核退 1 Hz 轮询。

use std::{
    os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    sync::atomic::{AtomicI32, AtomicU64, Ordering},
    time::Duration,
};

use log::{debug, info, warn};

use super::{
    procs::{process_start_time, session_process_alive},
    session::reap_dead_session,
};

/// 会话代次：激活 / 失活 / 接管都会 +1，让上一轮的会话死亡监视线程自行退出。
pub(super) static SESSION_GEN: AtomicU64 = AtomicU64::new(0);

/// 会话死亡监视的轮询周期（只在**已激活**、且内核没有 `pidfd_open` 时使用）。
pub(super) const SESSION_WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// 会话监视的唤醒 fd（`eventfd`，pidfd 路径专用）：失活/接管时写一下让线程立刻退出。
/// `-1` = 当前没有登记的监视线程。
pub(super) static SESSION_WAKE_FD: AtomicI32 = AtomicI32::new(-1);

/// `epoll` 事件 token：pidfd 可读 = 目标进程退出。
pub(super) const EXIT_TOKEN: u64 = 1;

/// `epoll` 事件 token：eventfd 可读 = 本轮监视作废。
pub(super) const WAKE_TOKEN: u64 = 2;

/// `pidfd_open` 的 syscall 号（asm-generic 编号，arm64 与 x86_64 同为 434）。
/// 用常量而不是 `libc::SYS_pidfd_open`：libc crate 对 android target 没导出它。
pub(super) const SYS_PIDFD_OPEN: libc::c_long = 434;

/// 会话死亡监视：会话激活期间盯住进程，一旦消失立刻恢复全局属性。
///
/// 为什么不只靠前台事件：`handle_fg_event` 的搭车式回收需要「有事件到达」，而
/// 会话进程在**非 TOP 状态**死亡时（空 TOP 过渡态、或同包其它进程把 uid 撑住）
/// 前台源可能再也不发事件，全局属性就一直停在伪装值上——真机实测：force-stop
/// 后 `getprop ro.product.model` 仍是伪装值，直到用户再切一个 app 才恢复。
///
/// 两条实现路径，运行时探测后二选一：
/// 1. **pidfd + epoll（内核 ≥ 5.3）**：`pidfd_open` 拿到的 fd 在目标进程退出时变为
///    可读，`epoll_wait` 直接阻塞在内核态，**零轮询**；失活/接管由 eventfd 唤醒
///    （`SESSION_WAKE_FD`），连超时唤醒都不需要。
/// 2. **1 Hz `kill(pid, 0)` 轮询（没有 pidfd 的老内核）**：只能轮询。
///
/// 两条路径都只在**已激活**期间存在，`SESSION_GEN` 代次变化即刻退出。
pub(super) fn spawn_session_watch(pid: u32, start_time: Option<u64>, package: String) {
    let generation = SESSION_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let spawned = std::thread::Builder::new()
        .name("fg-session-watch".into())
        .spawn(move || match pidfd_open(pid) {
            Ok(pidfd) => wait_pidfd(pidfd, generation, pid, package),
            Err(err) => {
                info!("session watch: pidfd unavailable ({err}); falling back to 1s poll");
                wait_poll(generation, pid, start_time, package);
            }
        });
    if let Err(e) = spawned {
        warn!("failed to spawn session death watcher: {e}");
    }
}

/// 纯事件驱动路径：`pidfd` 可读 = 目标进程已退出；`eventfd` 可读 = 本轮监视作废
/// （失活 / 接管 / 新一轮激活），立刻收摊。
pub(super) fn wait_pidfd(pidfd: OwnedFd, generation: u64, pid: u32, package: String) {
    let mut fds = WatchFds {
        pidfd: Some(pidfd),
        epfd: None,
        wakefd: None,
    };

    let (epfd, wakefd) = match epoll_new().and_then(|epfd| Ok((epfd, EventFd::new()?))) {
        Ok(pair) => pair,
        Err(e) => {
            info!("session watch: epoll/eventfd unavailable ({e}); falling back to 1s poll");
            wait_poll(generation, pid, process_start_time(pid), package);
            return;
        }
    };
    let registered = epoll_add(
        epfd.as_raw_fd(),
        fds.pidfd.as_ref().expect("pidfd present").as_raw_fd(),
        EXIT_TOKEN,
    )
    .and_then(|()| epoll_add(epfd.as_raw_fd(), wakefd.as_raw_fd(), WAKE_TOKEN));
    if let Err(e) = registered {
        info!("session watch: epoll registration failed ({e}); falling back to 1s poll");
        wait_poll(generation, pid, process_start_time(pid), package);
        return;
    }

    fds.epfd = Some(epfd);
    fds.wakefd = Some(wakefd);
    SESSION_WAKE_FD.store(
        fds.wakefd.as_ref().expect("wakefd present").as_raw_fd(),
        Ordering::Release,
    );
    debug!("session watch: pidfd + epoll armed for pid {pid}");

    loop {
        match epoll_wait_one(fds.epfd.as_ref().expect("epfd present").as_raw_fd()) {
            Ok(tokens) => {
                if tokens.contains(&WAKE_TOKEN) || generation_stale(generation) {
                    return; // fds 随 `WatchFds` 析构关闭，同时注销 SESSION_WAKE_FD
                }
                if tokens.contains(&EXIT_TOKEN) {
                    reap_dead_session(generation, pid, &package);
                    return;
                }
            }
            // EINTR：回到循环重新等；其它错误才收摊（此时交给前台事件兜底）。
            Err(e) => {
                if !e.retryable() {
                    warn!("session watch: epoll_wait failed ({e}); giving up on this session");
                    return;
                }
            }
        }
    }
}

/// 1 Hz 轮询路径（老内核）：每秒 `kill(pid, 0)` + `starttime` 比对。
pub(super) fn wait_poll(generation: u64, pid: u32, start_time: Option<u64>, package: String) {
    loop {
        std::thread::sleep(SESSION_WATCH_INTERVAL);
        if generation_stale(generation) {
            return;
        }
        if session_process_alive(pid, start_time) {
            continue;
        }
        reap_dead_session(generation, pid, &package);
        return;
    }
}

pub(super) fn generation_stale(generation: u64) -> bool {
    SESSION_GEN.load(Ordering::Acquire) != generation
}

/// 唤醒仍在 `epoll_wait` 里的会话监视线程（失活 / 接管 / 新一轮激活时调用）。
///
/// `eventfd` 写入是非阻塞的；读端已经退出（fd 已关）时最多拿到 EBADF，忽略即可。
/// 本轮监视作废：代次 +1 让监视线程判作废，并唤醒仍阻塞在 `epoll_wait` 里的线程。
pub(super) fn invalidate() {
    SESSION_GEN.fetch_add(1, Ordering::AcqRel);
    poke_session_watch();
}

pub(super) fn poke_session_watch() {
    let fd = SESSION_WAKE_FD.load(Ordering::Acquire);
    if fd >= 0 {
        let one: u64 = 1;
        // SAFETY: fd 由监视线程创建、在它退出前关闭；这里只做一次 8 字节写入。
        // 写入失败（EBADF / EAGAIN）不影响正确性——线程下一轮代次校验也会退出。
        unsafe {
            libc::write(fd, (&one as *const u64).cast(), std::mem::size_of::<u64>());
        }
    }
}

/// 监视线程持有的 fd 集合；析构时关闭它们并注销 `SESSION_WAKE_FD`。
pub(super) struct WatchFds {
    pidfd: Option<OwnedFd>,
    epfd: Option<OwnedFd>,
    wakefd: Option<EventFd>,
}

impl Drop for WatchFds {
    fn drop(&mut self) {
        if let Some(wakefd) = self.wakefd.take() {
            let raw = wakefd.as_raw_fd();
            // 只有登记的仍是我们自己时才清空，避免踩掉新一轮监视的登记。
            let _ = SESSION_WAKE_FD.compare_exchange(raw, -1, Ordering::AcqRel, Ordering::Acquire);
            drop(wakefd);
        }
    }
}

/// `pidfd_open(2)`。上游内核 5.3 才有它，未 backport 的老内核返回 `ENOSYS`，此时退回轮询。
///
/// `pidfd_open`（ `syscall(434, pid, 0) -> 3`，pidfd 可读唤醒实测
/// 301ms 精确命中子进程退出），所以这里只按 syscall 的真实返回值探测。
pub(super) fn pidfd_open(pid: u32) -> std::io::Result<OwnedFd> {
    // SAFETY: 只有整型参数，无指针。
    let fd = unsafe { libc::syscall(SYS_PIDFD_OPEN, pid as libc::c_int, 0 as libc::c_uint) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: fd 由上面的 syscall 返回，所有权归我们。
    Ok(unsafe { OwnedFd::from_raw_fd(fd as libc::c_int) })
}

pub(super) fn epoll_new() -> std::io::Result<OwnedFd> {
    // SAFETY: 无指针参数；失败返回 -1，原因在 errno。
    let fd = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: fd 归我们所有。
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub(super) fn epoll_add(epfd: RawFd, fd: RawFd, token: u64) -> std::io::Result<()> {
    let mut event = libc::epoll_event {
        events: libc::EPOLLIN as u32,
        u64: token,
    };
    // SAFETY: `event` 是调用期间有效的栈上对象。
    let rc = unsafe { libc::epoll_ctl(epfd, libc::EPOLL_CTL_ADD, fd, &mut event) };
    if rc < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

/// 阻塞等一次 epoll 事件（无超时：只由 `pidfd` 可读或 `eventfd` 唤醒结束）。
pub(super) fn epoll_wait_one(epfd: RawFd) -> std::io::Result<Vec<u64>> {
    let mut events = [libc::epoll_event { events: 0, u64: 0 }; 2];
    // SAFETY: `events` 是容量 2 的栈上数组，长度如实传给内核。
    let n = unsafe { libc::epoll_wait(epfd, events.as_mut_ptr(), events.len() as libc::c_int, -1) };
    if n < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(events[..n as usize].iter().map(|e| e.u64).collect())
}

/// `Interrupted`（EINTR）可以原地重试，其它错误交给前台事件兜底。
pub(super) trait RetryableError {
    fn retryable(&self) -> bool;
}

impl RetryableError for std::io::Error {
    fn retryable(&self) -> bool {
        self.kind() == std::io::ErrorKind::Interrupted
    }
}

/// `eventfd(2)` 包装（EFD_NONBLOCK：写不进也不阻塞）。
pub(super) struct EventFd(OwnedFd);

impl EventFd {
    fn new() -> std::io::Result<Self> {
        // SAFETY: 无指针参数。
        let fd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: fd 归我们所有。
        Ok(Self(unsafe { OwnedFd::from_raw_fd(fd) }))
    }

    fn as_raw_fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

// ── 协议与机械层（保持不变）──────────────────────────────────────────────────
