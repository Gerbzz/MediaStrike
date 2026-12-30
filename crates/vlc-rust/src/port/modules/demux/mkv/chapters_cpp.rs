//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/chapters.cpp` (and its
//! companion declarations in `chapters.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mkv/chapters.cpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Unique identifier for a Matroska chapter atom (`mkv::chapter_uid`).
pub type ChapterUid = u64;

/// Matroska chapter codec identifiers (`mkv::chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    /// Native Matroska chapter script codec (`MATROSKA_CHAPTER_CODEC_NATIVE`).
    #[default]
    Native = 0,
    /// DVD chapter command codec (`MATROSKA_CHAPTER_CODEC_DVD`).
    Dvd = 1,
}

/// Predicate matching a chapter codec command object (`mkv::chapter_cmd_match`).
pub type ChapterCmdMatch<'a> = &'a mut dyn FnMut(&dyn ChapterCodecCmds) -> bool;

/// Interface for chapter codec command processors (`mkv::chapter_codec_cmds_c`).
pub trait ChapterCodecCmds: fmt::Debug {
    /// Returns the codec identifier (`i_codec_id`).
    fn codec_id(&self) -> ChapterCodecId;

    /// Executes chapter enter commands. Returns `true` if a seek/jump occurred.
    fn enter(&mut self) -> bool {
        false
    }

    /// Executes chapter leave commands. Returns `true` if a seek/jump occurred.
    fn leave(&mut self) -> bool {
        false
    }

    /// Returns the codec-derived chapter or title display name.
    fn get_codec_name(&self, _for_title: bool) -> String {
        String::new()
    }

    /// Returns the codec-derived title number, or `-1` if unavailable.
    fn get_title_number(&self) -> i16 {
        -1
    }

    /// Returns optional raw codec private payload (`p_private_data`).
    fn private_data(&self) -> Option<&[u8]> {
        None
    }
}

/// Chapter translation mapping (`mkv::chapter_translation_c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChapterTranslation {
    /// Translated chapter ID bytes (`KaxChapterTranslateID`).
    pub translated: Option<Vec<u8>>,
    /// Chapter codec ID (`u32::MAX` indicates unset/invalid).
    pub codec_id: u32,
    /// Edition UIDs covered by this translation.
    pub editions: Vec<u64>,
}

impl Default for ChapterTranslation {
    fn default() -> Self {
        Self::new()
    }
}

impl ChapterTranslation {
    /// Creates an empty, initially invalid chapter translation entry.
    pub fn new() -> Self {
        Self {
            translated: None,
            codec_id: u32::MAX,
            editions: Vec::new(),
        }
    }

    /// Returns `true` when both `translated` and `codec_id` are populated.
    pub fn is_valid(&self) -> bool {
        self.translated.is_some() && self.codec_id != u32::MAX
    }
}

/// Matroska chapter atom node (`mkv::chapter_item_c`).
///
/// In upstream C++, parent links are raw non-owning pointers (`p_parent`).
/// In pure safe Rust, tree ownership flows downward via `sub_chapters`, and
/// hierarchy traversals such as [`ChapterItem::enter_and_leave`] operate via
/// index paths from the edition/root chapter item.
#[derive(Debug)]
pub struct ChapterItem {
    pub start_time: VlcTick,
    pub end_time: Option<VlcTick>,
    pub sub_chapters: Vec<ChapterItem>,
    pub segment_uid: Option<Vec<u8>>,
    pub segment_edition_uid: Option<u64>,
    pub uid: ChapterUid,
    pub display_seekpoint: bool,
    pub user_display: bool,
    pub name: String,
    pub is_leaving: bool,
    pub codecs: Vec<Box<dyn ChapterCodecCmds>>,
}

impl Default for ChapterItem {
    fn default() -> Self {
        Self::new()
    }
}

impl ChapterItem {
    /// Constructs a chapter item with upstream default field values.
    pub fn new() -> Self {
        Self {
            start_time: 0,
            end_time: None,
            sub_chapters: Vec::new(),
            segment_uid: None,
            segment_edition_uid: None,
            uid: 0,
            display_seekpoint: true,
            user_display: true,
            name: String::new(),
            is_leaving: false,
            codecs: Vec::new(),
        }
    }

    /// Constructs a chapter item with an explicit UID and name.
    pub fn with_uid(uid: ChapterUid, name: impl Into<String>) -> Self {
        let mut item = Self::new();
        item.uid = uid;
        item.name = name.into();
        item
    }

    /// Checks whether any codec command entry on this chapter matches `codec_id`
    /// and `match_fn`, returning `Some(self)` on match.
    pub fn browse_codec_private<F>(
        &mut self,
        codec_id: ChapterCodecId,
        mut match_fn: F,
    ) -> Option<&mut ChapterItem>
    where
        F: FnMut(&dyn ChapterCodecCmds) -> bool,
    {
        let matched = self
            .codecs
            .iter()
            .any(|codec| codec.codec_id() == codec_id && match_fn(codec.as_ref()));
        if matched { Some(self) } else { None }
    }

    /// Immutable variant of [`ChapterItem::browse_codec_private`].
    pub fn browse_codec_private_ref<F>(
        &self,
        codec_id: ChapterCodecId,
        mut match_fn: F,
    ) -> Option<&ChapterItem>
    where
        F: FnMut(&dyn ChapterCodecCmds) -> bool,
    {
        let matched = self
            .codecs
            .iter()
            .any(|codec| codec.codec_id() == codec_id && match_fn(codec.as_ref()));
        if matched { Some(self) } else { None }
    }

    /// Merges sub-chapters from `chapter` into `self` by UID.
    ///
    /// If a sub-chapter UID already exists in `self`'s subtree, its children
    /// are recursively appended to that existing chapter; otherwise the
    /// sub-chapter is pushed onto `self.sub_chapters`.
    pub fn append(&mut self, chapter: ChapterItem) {
        for sub in chapter.sub_chapters {
            if let Some(existing) = self.find_chapter_mut(sub.uid) {
                existing.append(sub);
            } else {
                self.sub_chapters.push(sub);
            }
        }
    }

    /// Recursively searches `self` and its sub-chapters for `find_uid`.
    pub fn find_chapter(&self, find_uid: ChapterUid) -> Option<&ChapterItem> {
        if self.uid == find_uid {
            return Some(self);
        }
        for sub in &self.sub_chapters {
            if let Some(found) = sub.find_chapter(find_uid) {
                return Some(found);
            }
        }
        None
    }

    /// Mutable recursive search for `find_uid`.
    pub fn find_chapter_mut(&mut self, find_uid: ChapterUid) -> Option<&mut ChapterItem> {
        if self.uid == find_uid {
            return Some(self);
        }
        for sub in &mut self.sub_chapters {
            if let Some(found) = sub.find_chapter_mut(find_uid) {
                return Some(found);
            }
        }
        None
    }

    /// Finds the index path from `self` to the first chapter matching `find_uid`.
    pub fn find_chapter_path(&self, find_uid: ChapterUid) -> Option<Vec<usize>> {
        if self.uid == find_uid {
            return Some(Vec::new());
        }
        for (idx, sub) in self.sub_chapters.iter().enumerate() {
            if let Some(mut child_path) = sub.find_chapter_path(find_uid) {
                let mut full = Vec::with_capacity(child_path.len() + 1);
                full.push(idx);
                full.append(&mut child_path);
                return Some(full);
            }
        }
        None
    }

    /// Returns a reference to the node at `path` relative to `self`.
    pub fn node_at(&self, path: &[usize]) -> Option<&ChapterItem> {
        let mut cur = self;
        for &idx in path {
            cur = cur.sub_chapters.get(idx)?;
        }
        Some(cur)
    }

    /// Returns a mutable reference to the node at `path` relative to `self`.
    pub fn node_at_mut(&mut self, path: &[usize]) -> Option<&mut ChapterItem> {
        let mut cur = self;
        for &idx in path {
            cur = cur.sub_chapters.get_mut(idx)?;
        }
        Some(cur)
    }

    /// Returns the first non-empty codec-provided name, or an empty string.
    pub fn get_codec_name(&self, for_title: bool) -> String {
        for codec in &self.codecs {
            let name = codec.get_codec_name(for_title);
            if !name.is_empty() {
                return name;
            }
        }
        String::new()
    }

    /// Returns the first non-negative title number reported by `codecs`, or `-1`.
    pub fn get_title_number(&self) -> i16 {
        for codec in &self.codecs {
            let num = codec.get_title_number();
            if num >= 0 {
                return num;
            }
        }
        -1
    }

    /// Returns `true` if `self` is `item` (by identity) or an ancestor of `item`.
    pub fn parent_of(&self, item: &ChapterItem) -> bool {
        if std::ptr::eq(self, item) {
            return true;
        }
        self.sub_chapters.iter().any(|sub| sub.parent_of(item))
    }

    /// Shared non-short-circuiting helper matching upstream `EnterLeaveHelper_`.
    ///
    /// Upstream uses `std::count_if`, so every codec (and every sub-chapter when
    /// `do_subs` is `true`) is visited without short-circuiting.
    fn enter_leave_helper<FC, FS>(
        &mut self,
        do_subs: bool,
        mut codec_cb: FC,
        mut sub_cb: FS,
    ) -> bool
    where
        FC: FnMut(&mut dyn ChapterCodecCmds) -> bool,
        FS: FnMut(&mut ChapterItem, bool) -> bool,
    {
        let mut result = self
            .codecs
            .iter_mut()
            .fold(false, |acc, codec| acc | codec_cb(codec.as_mut()));

        if do_subs {
            result |= self
                .sub_chapters
                .iter_mut()
                .fold(false, |acc, sub| acc | sub_cb(sub, true));
        }

        result
    }

    /// Runs enter commands on `self`, and recursively on sub-chapters if `do_subs`.
    pub fn enter(&mut self, do_subs: bool) -> bool {
        self.enter_leave_helper(do_subs, |c| c.enter(), |sub, s| sub.enter(s))
    }

    /// Runs leave commands on `self`, guarding against re-entrancy via `is_leaving`.
    pub fn leave(&mut self, do_subs: bool) -> bool {
        self.is_leaving = true;
        let result = self.enter_leave_helper(do_subs, |c| c.leave(), |sub, s| sub.leave(s));
        self.is_leaving = false;
        result
    }

    /// Transitions from `leaving_path` to `enter_path` within the same chapter tree.
    ///
    /// Mirrors `chapter_item_c::EnterAndLeave`:
    /// 1. Leaves nodes from `leaving_path` upward until reaching the lowest common
    ///    ancestor of `enter_path` (skipping any node with `is_leaving == true`).
    /// 2. Enters intermediate nodes downward toward `enter_path` with `do_subs = false`.
    /// 3. Calls `enter(true)` on the target node at `enter_path`.
    /// 4. If `leaving_path` is `None`, enters `enter_path` with `enter(true)` only
    ///    when `final_enter` is `true`.
    pub fn enter_and_leave(
        &mut self,
        enter_path: &[usize],
        leaving_path: Option<&[usize]>,
        final_enter: bool,
    ) -> bool {
        if let Some(leave_path) = leaving_path {
            let mut common_len = leave_path.len();
            while !enter_path.starts_with(&leave_path[..common_len]) {
                if let Some(node) = self.node_at_mut(&leave_path[..common_len]) {
                    if !node.is_leaving && node.leave(false) {
                        return true;
                    }
                }
                if common_len == 0 {
                    // No shared root in this path; fall back to final_enter below.
                    return if final_enter {
                        self.node_at_mut(enter_path).is_some_and(|n| n.enter(true))
                    } else {
                        false
                    };
                }
                common_len -= 1;
            }

            let mut depth = common_len;
            loop {
                if depth == enter_path.len() {
                    return self.node_at_mut(enter_path).is_some_and(|n| n.enter(true));
                }
                depth += 1;
                if depth < enter_path.len() {
                    let Some(mid) = self.node_at_mut(&enter_path[..depth]) else {
                        return false;
                    };
                    if mid.enter(false) {
                        return true;
                    }
                }
            }
        } else if final_enter {
            self.node_at_mut(enter_path).is_some_and(|n| n.enter(true))
        } else {
            false
        }
    }

    /// Transitions from a leaving chapter in a potentially distinct root tree
    /// (`leaving_root`, `leaving_path`) into `enter_root` at `enter_path`.
    ///
    /// Use [`ChapterItem::enter_and_leave`] when both chapters belong to the same
    /// root tree; use this method when leaving a chapter in another edition/segment.
    pub fn enter_and_leave_across(
        enter_root: &mut ChapterItem,
        enter_path: &[usize],
        leaving: Option<(&mut ChapterItem, &[usize])>,
        final_enter: bool,
    ) -> bool {
        if let Some((leaving_root, leave_path)) = leaving {
            if std::ptr::eq(enter_root, leaving_root) {
                return enter_root.enter_and_leave(enter_path, Some(leave_path), final_enter);
            }
            for len in (0..=leave_path.len()).rev() {
                if let Some(node) = leaving_root.node_at_mut(&leave_path[..len]) {
                    if !node.is_leaving && node.leave(false) {
                        return true;
                    }
                }
            }
        }

        if final_enter {
            enter_root
                .node_at_mut(enter_path)
                .is_some_and(|n| n.enter(true))
        } else {
            false
        }
    }
}

/// Matroska chapter edition (`mkv::chapter_edition_c`).
#[derive(Debug, Default)]
pub struct ChapterEdition {
    pub item: ChapterItem,
    pub ordered: bool,
    pub default: bool,
    pub hidden: bool,
}

impl ChapterEdition {
    /// Constructs a chapter edition with `ordered = false`, `default = false`, `hidden = false`.
    pub fn new() -> Self {
        Self {
            item: ChapterItem::new(),
            ordered: false,
            default: false,
            hidden: false,
        }
    }

    /// Returns the codec-derived main title name from the first sub-chapter, if any.
    pub fn get_main_name(&self) -> String {
        if let Some(first) = self.item.sub_chapters.first() {
            return first.get_codec_name(true);
        }
        String::new()
    }
}

impl Deref for ChapterEdition {
    type Target = ChapterItem;

    fn deref(&self) -> &Self::Target {
        &self.item
    }
}

impl DerefMut for ChapterEdition {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.item
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug)]
    struct MockCodec {
        id: ChapterCodecId,
        label: String,
        title_num: i16,
        enter_seek: bool,
        leave_seek: bool,
        log: Rc<RefCell<Vec<String>>>,
        priv_bytes: Option<Vec<u8>>,
    }

    impl MockCodec {
        fn new(id: ChapterCodecId, label: &str, log: Rc<RefCell<Vec<String>>>) -> Self {
            Self {
                id,
                label: label.to_string(),
                title_num: -1,
                enter_seek: false,
                leave_seek: false,
                log,
                priv_bytes: None,
            }
        }
    }

    impl ChapterCodecCmds for MockCodec {
        fn codec_id(&self) -> ChapterCodecId {
            self.id
        }

        fn enter(&mut self) -> bool {
            self.log.borrow_mut().push(format!("enter:{}", self.label));
            self.enter_seek
        }

        fn leave(&mut self) -> bool {
            self.log.borrow_mut().push(format!("leave:{}", self.label));
            self.leave_seek
        }

        fn get_codec_name(&self, for_title: bool) -> String {
            if self.label.is_empty() {
                String::new()
            } else if for_title {
                format!("Title:{}", self.label)
            } else {
                self.label.clone()
            }
        }

        fn get_title_number(&self) -> i16 {
            self.title_num
        }

        fn private_data(&self) -> Option<&[u8]> {
            self.priv_bytes.as_deref()
        }
    }

    #[test]
    fn append_and_find_chapter_merges_by_uid() {
        let mut root = ChapterItem::with_uid(1, "Edition");
        let mut c10 = ChapterItem::with_uid(10, "Part 1");
        c10.sub_chapters.push(ChapterItem::with_uid(100, "Scene A"));
        root.sub_chapters.push(c10);

        let mut incoming = ChapterItem::with_uid(1, "Edition Incoming");
        let mut c10_dup = ChapterItem::with_uid(10, "Part 1 Dup");
        c10_dup.sub_chapters.push(ChapterItem::with_uid(101, "Scene B"));
        incoming.sub_chapters.push(c10_dup);
        incoming.sub_chapters.push(ChapterItem::with_uid(20, "Part 2"));

        root.append(incoming);

        let part1 = root.find_chapter(10).expect("chapter 10 exists");
        assert_eq!(part1.sub_chapters.len(), 2);
        assert_eq!(part1.sub_chapters[0].uid, 100);
        assert_eq!(part1.sub_chapters[1].uid, 101);
        assert!(root.find_chapter(20).is_some());
        assert!(root.find_chapter(999).is_none());
    }

    #[test]
    fn codec_queries_and_edition_main_name() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut edition = ChapterEdition::new();
        assert_eq!(edition.get_main_name(), "");

        let mut ch = ChapterItem::with_uid(42, "Menu");
        let mut c1 = MockCodec::new(ChapterCodecId::Native, "", log.clone());
        c1.title_num = -1;
        let mut c2 = MockCodec::new(ChapterCodecId::Dvd, "MainMenu", log.clone());
        c2.title_num = 3;
        c2.priv_bytes = Some(vec![0xAA, 0xBB]);
        ch.codecs.push(Box::new(c1));
        ch.codecs.push(Box::new(c2));

        assert_eq!(ch.get_codec_name(false), "MainMenu");
        assert_eq!(ch.get_title_number(), 3);
        assert!(
            ch.browse_codec_private(ChapterCodecId::Dvd, |c| {
                c.private_data() == Some(&[0xAA, 0xBB][..])
            })
            .is_some()
        );
        assert!(
            ch.browse_codec_private(ChapterCodecId::Native, |_| true)
                .is_some()
        );

        edition.item.sub_chapters.push(ch);
        assert_eq!(edition.get_main_name(), "Title:MainMenu");
    }

    #[test]
    fn enter_and_leave_walks_lca_without_short_circuiting() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut root = ChapterItem::with_uid(1, "Root");
        root.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "root",
            log.clone(),
        )));

        let mut branch_a = ChapterItem::with_uid(10, "A");
        branch_a.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "A",
            log.clone(),
        )));
        let mut leaf_a1 = ChapterItem::with_uid(11, "A1");
        leaf_a1.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "A1",
            log.clone(),
        )));
        branch_a.sub_chapters.push(leaf_a1);

        let mut branch_b = ChapterItem::with_uid(20, "B");
        branch_b.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "B",
            log.clone(),
        )));
        let mut leaf_b1 = ChapterItem::with_uid(21, "B1");
        leaf_b1.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "B1",
            log.clone(),
        )));
        let mut sub_b1 = ChapterItem::with_uid(22, "B1_sub");
        sub_b1.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Native,
            "B1_sub",
            log.clone(),
        )));
        leaf_b1.sub_chapters.push(sub_b1);
        branch_b.sub_chapters.push(leaf_b1);

        root.sub_chapters.push(branch_a);
        root.sub_chapters.push(branch_b);

        let path_a1 = root.find_chapter_path(11).unwrap();
        let path_b1 = root.find_chapter_path(21).unwrap();
        assert_eq!(path_a1, vec![0, 0]);
        assert_eq!(path_b1, vec![1, 0]);

        // Transition from A1 ([0, 0]) to B1 ([1, 0]):
        // leaves A1 and A (stops before root LCA), enters B (do_subs=false), enters B1 (do_subs=true -> B1 and B1_sub).
        let seeked = root.enter_and_leave(&path_b1, Some(&path_a1), true);
        assert!(!seeked);
        assert_eq!(
            *log.borrow(),
            vec![
                "leave:A1",
                "leave:A",
                "enter:B",
                "enter:B1",
                "enter:B1_sub"
            ]
        );
    }

    #[test]
    fn enter_and_leave_respects_final_enter_and_translation_validity() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut root = ChapterItem::with_uid(1, "Root");
        let mut c1 = ChapterItem::with_uid(2, "C1");
        c1.codecs.push(Box::new(MockCodec::new(
            ChapterCodecId::Dvd,
            "C1",
            log.clone(),
        )));
        root.sub_chapters.push(c1);

        assert!(!root.enter_and_leave(&[0], None, false));
        assert!(log.borrow().is_empty());

        let mut tr = ChapterTranslation::new();
        assert!(!tr.is_valid());
        tr.translated = Some(vec![1, 2, 3, 4]);
        assert!(!tr.is_valid());
        tr.codec_id = 1;
        assert!(tr.is_valid());
    }
}
