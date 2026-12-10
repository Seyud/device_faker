// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) 2025-2026 Seyud
// Device Faker: https://github.com/Seyud/device_faker

//! `/proc/self/maps` 的解析——模块内唯一实现。
//!
//! 这里原先有四份各自为政的行解析（`prop_backend` 的全量映射表、`cow_props::mappings`
//! 的属性区收集、`hide_maps` 卸载、匿名 VMA 名字核对），口径略有出入。统一成零拷贝的
//! 行解析：所有字段都借用 maps 文本，解析过程不产生堆分配。

/// 本进程的映射快照。
pub(crate) const SELF_MAPS: &str = "/proc/self/maps";

/// bionic 属性区文件所在目录（`/dev/__properties__/<context>`）。
pub(crate) const PROP_AREA_PREFIX: &str = "/dev/__properties__/";

/// 一行映射记录：`start-end perms offset dev inode [path]`。
///
/// 字段全部借用 maps 文本；无名映射的 `path` 为空串。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Region<'a> {
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// `rwx{sp}` 四个权限字符
    pub(crate) perms: [u8; 4],
    pub(crate) offset: u64,
    /// `major:minor`
    pub(crate) dev: &'a str,
    pub(crate) inode: u64,
    pub(crate) path: &'a str,
}

impl Region<'_> {
    pub(crate) fn writable(&self) -> bool {
        self.perms[1] == b'w'
    }

    pub(crate) fn exec(&self) -> bool {
        self.perms[2] == b'x'
    }

    pub(crate) fn size(&self) -> usize {
        self.end - self.start
    }

    pub(crate) fn contains(&self, addr: usize) -> bool {
        addr >= self.start && addr < self.end
    }

    /// 与另一个映射是否来自同一个文件（同一 `dev:inode`）。
    pub(crate) fn same_file(&self, other: &Region<'_>) -> bool {
        self.inode != 0 && self.dev == other.dev && self.inode == other.inode
    }
}

/// 解析一行 maps 记录；格式不符返回 `None`。
///
/// `path` 取 inode 之后的**整段剩余文本**（路径可以含空格，如 `... (deleted)`）。
pub(crate) fn parse_region(line: &str) -> Option<Region<'_>> {
    let (range, rest) = line.split_once(' ')?;
    let (start, end) = range.split_once('-')?;
    let (perms, rest) = rest.trim_start_matches(' ').split_once(' ')?;
    let (offset, rest) = rest.trim_start_matches(' ').split_once(' ')?;
    let (dev, rest) = rest.trim_start_matches(' ').split_once(' ')?;
    // inode 之后是路径；无名映射没有第 6 个字段。
    let rest = rest.trim_start_matches(' ');
    let (inode, path) = match rest.split_once(' ') {
        Some((inode, path)) => (inode, path.trim_start_matches(' ')),
        None => (rest, ""),
    };

    Some(Region {
        start: usize::from_str_radix(start, 16).ok()?,
        end: usize::from_str_radix(end, 16).ok()?,
        perms: perms.as_bytes().try_into().ok()?,
        offset: u64::from_str_radix(offset, 16).ok()?,
        dev,
        inode: inode.parse().ok()?,
        path: path.trim_end(),
    })
}

/// 逐行解析 maps 文本；无法解析的行按「不存在」跳过。
pub(crate) fn regions(text: &str) -> impl Iterator<Item = Region<'_>> {
    text.lines().filter_map(parse_region)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_file_backed_mapping() {
        let line = "7ee3200000-7ee3400000 r--p 00000000 fd:01 12345 /system/lib64/bootclasspath.so";
        let region = parse_region(line).unwrap();
        assert_eq!(region.start, 0x7ee3200000);
        assert_eq!(region.end, 0x7ee3400000);
        assert_eq!(region.size(), 0x200000);
        assert_eq!(region.perms, *b"r--p");
        assert!(!region.writable() && !region.exec());
        assert_eq!(region.offset, 0);
        assert_eq!(region.dev, "fd:01");
        assert_eq!(region.inode, 12345);
        assert_eq!(region.path, "/system/lib64/bootclasspath.so");
    }

    #[test]
    fn parses_anonymous_and_special_mappings() {
        let region = parse_region(
            "12b00000-12c00000 rw-p 00000000 00:00 0                          [anon:.bss]",
        )
        .unwrap();
        assert!(region.writable());
        assert_eq!(region.path, "[anon:.bss]");

        // 路径含空格：取整段剩余文本，而不是首个空白分隔的 token
        let region =
            parse_region("70000000-70001000 r--p 00000000 fd:05 999 /memfd:jit-cache (deleted)")
                .unwrap();
        assert_eq!(region.path, "/memfd:jit-cache (deleted)");
    }

    #[test]
    fn unnamed_mapping_has_empty_path() {
        let region = parse_region("1000-2000 r-xp 00000000 00:00 0").unwrap();
        assert_eq!(region.path, "");
        assert!(region.exec());
    }

    #[test]
    fn same_file_compares_dev_and_inode() {
        let a = parse_region("1000-2000 r--p 00000000 fd:01 7 /a").unwrap();
        let b = parse_region("2000-3000 rw-p 00001000 fd:01 7 /b").unwrap();
        let c = parse_region("3000-4000 r--p 00000000 fd:02 7 /c").unwrap();
        let anon = parse_region("4000-5000 rw-p 00000000 00:00 0").unwrap();
        assert!(a.same_file(&b));
        assert!(!a.same_file(&c));
        assert!(!anon.same_file(&anon));
    }

    #[test]
    fn rejects_malformed_lines() {
        for line in [
            "",
            "garbage",
            "1000-2000",
            "1000-2000 r--p",
            "zzzz-2000 r--p 0 00:00 0",
            "1000-2000 rwx 0 00:00 0",
        ] {
            assert!(parse_region(line).is_none(), "expected None for {line:?}");
        }
    }

    #[test]
    fn regions_skip_bad_lines() {
        let text = "not a mapping\n1000-2000 r--p 0 00:00 0\n2000-3000 r--p 0 00:00 0 [anon:x]\n";
        let regions: Vec<_> = regions(text).collect();
        assert_eq!(
            regions.iter().map(|r| r.start).collect::<Vec<_>>(),
            [0x1000, 0x2000]
        );
    }

    /// 真机 / 当前进程的 maps：每行都能解析，且内核输出按地址升序、互不重叠。
    #[test]
    fn parses_this_process_maps_in_order() {
        let text = std::fs::read_to_string(SELF_MAPS).unwrap();
        let regions: Vec<_> = regions(&text).collect();
        assert!(regions.len() > 5);
        assert_eq!(
            regions.len(),
            text.lines().filter(|l| !l.is_empty()).count()
        );
        for pair in regions.windows(2) {
            assert!(pair[0].start <= pair[0].end);
            assert!(
                pair[1].start >= pair[0].end,
                "overlapping or unsorted: {pair:?}"
            );
        }
    }
}
