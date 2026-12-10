// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! 属性区私有副本：建立、迁移 bionic context 节点、seal。
//!
//! 副本用 `MAP_PRIVATE|MAP_ANONYMOUS` 建立并逐字节复制，seal 后形态与 stock
//! 共享只读属性区一致（`r--p [anon:linker_alloc]` 或无名）。
//! 原始 `/dev/__properties__/*` 映射**不做任何改动**。

use std::{cell::RefCell, ffi::c_void};

use log::{info, warn};
use prop_rs_android::mmap_prop_area::MmapPropArea;
use rustix::mm::{MprotectFlags, mprotect, munmap};

use crate::prop_backend::PropBackend;

use super::anon_name::{
    CLONE_ANON_NAME_STR, anon_naming_available, anon_vmas_named, anonymous_mapping, name_anon_vma,
    set_anon_name,
};
use super::inplace::ensure_prop_area_private;
use super::mappings::PropAreaMapping;
use super::relabel::readable_context_label;

/// 一个真实属性区的进程私有副本。副本随进程存活，**不回收**
/// （bionic 的 context 节点长期指向它，提前 munmap 会悬空）。
struct AreaClone {
    /// 原始 `/dev/__properties__/*` 映射起始地址
    orig_start: usize,
    clone_start: usize,
    clone_end: usize,
    /// 副本当前是否可写：建立时即可写，[`seal_area_clones`] 降为只读。
    writable: bool,
}

impl AreaClone {
    fn size(&self) -> usize {
        self.clone_end - self.clone_start
    }

    fn contains(&self, addr: usize) -> bool {
        addr >= self.clone_start && addr < self.clone_end
    }
}

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static AREA_CLONES: RefCell<Vec<AreaClone>> = const { RefCell::new(Vec::new()) };
}

// ── 可写属性区：私有副本 / 降级原地 COW ─────────────────────────────────

/// 构造某个可写属性区上的 `MmapPropArea` 视图（`ManuallyDrop`：区随进程存活）。
///
/// 调用方必须保证 `addr` 指向一个内容自洽的 `prop_area`（真实
/// `/dev/__properties__/<ctx>` 映射，或本模块的逐字节副本）——`MmapPropArea::new`
/// 校验失败时会 drop 掉 `MmapMut`（即 munmap 掉这块映射，而它并不归我们所有）。
/// 现有调用点只传真实属性区与自身副本，`properties_serial` 同样是合法的 prop_area；
/// `property_info` 不是，但它被 `is_build_area` / `context_area_path` 过滤在外。
pub(super) fn open_area(
    addr: usize,
    size: usize,
) -> anyhow::Result<std::mem::ManuallyDrop<MmapPropArea>> {
    use memmap2::MmapMut;

    let mmap_mut =
        unsafe { std::mem::transmute::<(*mut u8, usize), MmapMut>((addr as *mut u8, size)) };
    Ok(std::mem::ManuallyDrop::new(MmapPropArea::new(mmap_mut)?))
}

/// 只读探测某个真实属性区（不 COW、不克隆）。
///
/// 用于「这个区里到底有没有这个 key」的预判：先探测再决定是否值得建私有副本，
/// 避免为无关的区白白克隆（每个副本都会让该区在本进程内冻结成快照）。
pub(super) fn readonly_area(
    mapping: &PropAreaMapping,
) -> Option<std::mem::ManuallyDrop<MmapPropArea>> {
    open_area(mapping.start, mapping.end - mapping.start).ok()
}

/// `addr` 所属的**原始**属性区起始地址（若 `addr` 落在私有副本里，映射回原区）。
pub(super) fn original_area_start(addr: usize, mappings: &[PropAreaMapping]) -> Option<usize> {
    let from_clone = AREA_CLONES.with(|c| {
        c.borrow()
            .iter()
            .find(|cl| cl.contains(addr))
            .map(|cl| cl.orig_start)
    });
    from_clone.or_else(|| {
        mappings
            .iter()
            .find(|m| addr >= m.start && addr < m.end)
            .map(|m| m.start)
    })
}

/// 取包含 `addr` 的可写属性区，返回 `(区域起始地址, 大小)`。
pub(super) fn writable_area_for(
    addr: usize,
    mappings: &[PropAreaMapping],
    backend: Option<&PropBackend>,
) -> anyhow::Result<(usize, usize)> {
    if let Some(range) = writable_clone(|cl| cl.contains(addr)) {
        return Ok(range);
    }
    let mapping = mappings
        .iter()
        .find(|m| addr >= m.start && addr < m.end)
        .ok_or_else(|| anyhow::anyhow!("prop_info at {addr:#x} not in any prop area mapping"))?;
    writable_area_for_mapping(mapping, mappings, backend)
}

/// 取某个**原始**属性区对应的可写区（已有副本直接复用，否则新建）。
pub(super) fn writable_area_for_mapping(
    mapping: &PropAreaMapping,
    mappings: &[PropAreaMapping],
    backend: Option<&PropBackend>,
) -> anyhow::Result<(usize, usize)> {
    let size = mapping.end - mapping.start;
    if let Some(range) = writable_clone(|cl| cl.orig_start == mapping.start) {
        return Ok(range);
    }
    match backend {
        // 整块克隆 + 迁移 context 节点指针，原映射不动
        Some(b) => {
            // 同一份属性区文件在本进程里可能被映射多次（活跃/非活跃两套
            // ContextsSerialized 各映射一遍）。只有被 context 节点引用的那一份
            // 才值得克隆 —— 否则克隆出来也没有指针指向它，白 mmap/munmap 一轮。
            if !b.references_area(mapping.start) {
                anyhow::bail!(
                    "no context node references {:#x} ({path})",
                    mapping.start,
                    path = mapping.path
                );
            }
            Ok((create_area_clone(mapping, b)?, size))
        }
        // 降级：原地 COW remap（maps 里该区会变成 rw-p）
        None => {
            ensure_prop_area_private(mapping.start as *const u8, mappings)?;
            Ok((mapping.start, size))
        }
    }
}

/// 按条件取已有副本并确保它可写，返回 `(起始地址, 大小)`；没有匹配的副本返回 `None`。
///
/// 只在副本当前是只读的（即 seal 之后又被取用）才发 `mprotect(RW)`。patch 循环里
/// 每个属性 × 每个命中区都会经过这里，原先无条件发系统调用——一次 Apply 是
/// 近千次冗余的 `mprotect`，而副本在 seal 之前本来就一直是可写的。
fn writable_clone(pred: impl Fn(&AreaClone) -> bool) -> Option<(usize, usize)> {
    AREA_CLONES.with(|c| {
        let mut clones = c.borrow_mut();
        let cl = clones.iter_mut().find(|cl| pred(cl))?;
        if !cl.writable {
            make_writable(cl.clone_start, cl.size());
            // 失败也标记为已尝试：调用方随后照旧写入（真不可写即 SIGSEGV，与旧行为
            // 一致），不必每个属性都重试一遍再各刷一条 WARN。
            cl.writable = true;
        }
        Some((cl.clone_start, cl.size()))
    })
}

fn make_writable(addr: usize, size: usize) {
    // SAFETY: `addr`/`size` 取自登记在案的副本（`AreaClone`），区间完整落在该映射内。
    if let Err(err) = unsafe {
        rustix::mm::mprotect(
            addr as *mut std::ffi::c_void,
            size,
            MprotectFlags::READ | MprotectFlags::WRITE,
        )
    } {
        warn!("mprotect(RW) on prop area clone @{addr:#x} failed: {err}");
    }
}

/// patch 全部完成：尽量 seal 成只读；命名与 mprotect 在部分内核上互相打架，
/// 最终形态是 `r--p [anon:linker_alloc]` 或退回 `rw-p [anon:linker_alloc]`（stock 同有），
/// 内核不支持命名时则是无名 `r--p`（与 stock 无名只读区同形）。
pub(super) fn seal_area_clones() {
    AREA_CLONES.with(|c| {
        let mut clones = c.borrow_mut();
        if clones.is_empty() {
            return;
        }

        // ① 必须在仍可写时命名（RO 后 PR_SET 会变成 [anon:<fault>]），随后降为只读。
        for cl in clones.iter_mut() {
            let (addr, size) = (cl.clone_start as *mut c_void, cl.size());
            name_anon_vma(addr, size);
            // 尽力而为：失败也只是副本保持可写，形态退回 `rw-p`（stock 同有）。
            let _ = unsafe { mprotect(addr, size, MprotectFlags::READ) };
            cl.writable = false;
        }

        // ② 一次 maps 快照核对全部副本的最终形态。
        let starts: Vec<usize> = clones.iter().map(|cl| cl.clone_start).collect();
        let named = anon_vmas_named(&starts, CLONE_ANON_NAME_STR);

        // ③ 没有名字的副本：分「名字被 RO 丢掉」与「内核不支持命名」两种情况。
        let mut fell_back = Vec::new();
        for (idx, (cl, &is_named)) in clones.iter_mut().zip(&named).enumerate() {
            let size = cl.size();
            let addr = cl.clone_start as *mut c_void;
            if is_named {
                info!("seal clone @{addr:p} size={size:#x} named_ro=true");
            } else if anon_naming_available() {
                // mprotect(RO) 把名字丢了（部分 OEM 4.x 内核）：退回 rw-p 并重新命名
                // ——命名必须趁 VMA 可写时做。
                let _ = unsafe { mprotect(addr, size, MprotectFlags::READ | MprotectFlags::WRITE) };
                set_anon_name(addr, size);
                cl.writable = true;
                fell_back.push(idx);
            } else {
                // 内核不支持匿名 VMA 命名：保持无名只读。这里不能再走上面的 RW 回退——
                // 回退里的 `set_anon_name` 会绕过探针的结论，在不支持命名的内核上
                // 把副本变成 `[anon:<fault>]`，而 rw-p 本身也比 r--p 扎眼。
                info!("seal clone @{addr:p} size={size:#x} ro unnamed (VMA naming unavailable)");
            }
        }

        // ④ 回退过的副本再核对一次。
        if !fell_back.is_empty() {
            let named = anon_vmas_named(&starts, CLONE_ANON_NAME_STR);
            for idx in fell_back {
                let cl = &clones[idx];
                info!(
                    "seal clone @{:p} fallback rw named={}",
                    cl.clone_start as *mut c_void, named[idx]
                );
            }
        }
    });
}

/// 把真实属性区整块复制到进程私有匿名映射，并让 bionic 的 context 节点指向副本。
///
/// 原始 `/dev/__properties__/*` 映射**不做任何改动**（权限形态保持 `r--s`）。
/// 副本用 MAP_PRIVATE|MAP_ANONYMOUS：seal 后呈 `r--p`，再视内核能力命名成
/// `[anon:linker_alloc]`（≥5.17）或保持无名（空路径，与 stock 无名 `r--p` 同形）。
/// （不用 MAP_SHARED|ANON——那会被内核挂成 `/dev/zero (deleted)`，反而非典型；
/// 也不 bind-mount 伪路径——maple 等 mountinfo 扫描直接命中。）
pub(super) fn create_area_clone(
    mapping: &PropAreaMapping,
    backend: &PropBackend,
) -> anyhow::Result<usize> {
    let size = mapping.end - mapping.start;
    // SAFETY: `size` 是真实属性区映射的大小（非零、页对齐）。
    let ptr = match unsafe { anonymous_mapping(size) } {
        Ok(ptr) => ptr,
        Err(err) => anyhow::bail!("anonymous mmap clone failed: {err}"),
    };

    // 命名放在 seal 之后（部分内核 mprotect 会丢掉 VMA name）。
    build_area_clone(ptr, mapping, size, backend)
}

fn build_area_clone(
    ptr: *mut c_void,
    mapping: &PropAreaMapping,
    size: usize,
    backend: &PropBackend,
) -> anyhow::Result<usize> {
    // 整块逐字节复制（header / trie / 全部 prop_info）。副本必须与原区完全一致，
    // 否则 bionic 的 trie 遍历会读到错误节点。
    unsafe { std::ptr::copy_nonoverlapping(mapping.start as *const u8, ptr as *mut u8, size) };

    let clone = ptr as usize;
    let nodes = backend.repoint_area_and_relabel(mapping.start, clone, readable_context_label());
    if nodes == 0 {
        // 没有任何 context 节点引用这个区（正常情况下已被 `references_area`
        // 预检挡掉），迁移无意义 —— 回滚，避免留下一个无人使用的私有映射。
        let _ = unsafe { munmap(ptr, size) };
        anyhow::bail!("no context node references {:#x}", mapping.start);
    }

    AREA_CLONES.with(|c| {
        c.borrow_mut().push(AreaClone {
            orig_start: mapping.start,
            clone_start: clone,
            clone_end: clone + size,
            writable: true,
        })
    });

    info!(
        "cloned prop area {path} [{start:#x}-{end:#x}] -> [{clone:#x}-{cend:#x}] ({nodes} context node(s) repointed)",
        path = mapping.path,
        start = mapping.start,
        end = mapping.end,
        cend = clone + size,
    );
    Ok(clone)
}
