//! Pure-Rust port of `videolan/vlc` `lib/media_list_path.h`.
//!
//! Internal hierarchical media list path helpers originally used by
//! `libvlc_media_list_player` to address items in nested `media_list` trees.
//!
//! # Upstream Provenance
//! - Upstream file: `lib/media_list_path.h` (~244 LOC)
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Authors: Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashSet;
use std::fmt;
use std::io::Write;
use std::ops::Index;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Sentinel terminator value used in the C `int *` representation of `libvlc_media_list_path_t`.
pub const MEDIA_LIST_PATH_SENTINEL: i32 = -1;

/// Pure-Rust representation of `libvlc_media_list_path_t`.
///
/// In C, `libvlc_media_list_path_t` is a `-1`-terminated heap-allocated `int *`.
/// In safe Rust, the indices are stored in a `Vec<usize>` without requiring a raw
/// pointer or trailing sentinel, while still supporting conversion to and from the
/// `-1`-terminated representation.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, Ord, PartialOrd)]
pub struct MediaListPath {
    indices: Vec<usize>,
}

/// Type alias matching the upstream C type name `libvlc_media_list_path_t`.
pub type LibvlcMediaListPath = MediaListPath;

impl MediaListPath {
    /// Creates an empty media list path (`libvlc_media_list_path_empty`).
    pub fn empty() -> Self {
        Self {
            indices: Vec::new(),
        }
    }

    /// Creates a path containing a single root index (`libvlc_media_list_path_with_root_index`).
    pub fn with_root_index(index: usize) -> Self {
        Self {
            indices: vec![index],
        }
    }

    /// Creates a path directly from a `Vec<usize>` of child indices.
    pub fn from_indices(indices: Vec<usize>) -> Self {
        Self { indices }
    }

    /// Creates a path from a slice of non-negative `i32` indices (without sentinel).
    pub fn try_from_i32_indices(indices: &[i32]) -> VlcResult<Self> {
        let mut out = Vec::with_capacity(indices.len());
        for &idx in indices {
            if idx < 0 {
                return Err(VlcError::InvalidArg(format!(
                    "media list path index must be non-negative, got {idx}"
                )));
            }
            out.push(idx as usize);
        }
        Ok(Self { indices: out })
    }

    /// Parses a C-style `-1`-terminated `i32` slice into a `MediaListPath`.
    ///
    /// Stops at the first [`MEDIA_LIST_PATH_SENTINEL`] (`-1`). Returns an error if
    /// any index before the sentinel is negative (`< -1`) or if the sentinel is missing.
    pub fn from_sentinel_slice(slice: &[i32]) -> VlcResult<Self> {
        let mut out = Vec::new();
        for &val in slice {
            if val == MEDIA_LIST_PATH_SENTINEL {
                return Ok(Self { indices: out });
            }
            if val < 0 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid negative index {val} in media list path"
                )));
            }
            out.push(val as usize);
        }
        Err(VlcError::InvalidArg(
            "media list path slice is missing -1 sentinel terminator".to_string(),
        ))
    }

    /// Encodes this path as a C-style `-1`-terminated `Vec<i32>`.
    pub fn to_sentinel_vec(&self) -> VlcResult<Vec<i32>> {
        let mut out = Vec::with_capacity(self.indices.len() + 1);
        for &idx in &self.indices {
            let val = i32::try_from(idx).map_err(|_| {
                VlcError::InvalidArg(format!("path index {idx} overflows i32"))
            })?;
            out.push(val);
        }
        out.push(MEDIA_LIST_PATH_SENTINEL);
        Ok(out)
    }

    /// Returns the number of elements in the path (`libvlc_media_list_path_depth`).
    pub fn depth(&self) -> usize {
        self.indices.len()
    }

    /// Returns `true` if the path has depth `0`.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Returns the underlying slice of indices.
    pub fn as_slice(&self) -> &[usize] {
        &self.indices
    }

    /// Iterates over the path indices from root to leaf.
    pub fn iter(&self) -> std::slice::Iter<'_, usize> {
        self.indices.iter()
    }

    /// Appends `index` to this path in place (`libvlc_media_list_path_append`).
    pub fn append(&mut self, index: usize) {
        self.indices.push(index);
    }

    /// Returns a copy of this path with `index` appended (`libvlc_media_list_path_copy_by_appending`).
    pub fn copy_by_appending(&self, index: usize) -> Self {
        let mut next = Vec::with_capacity(self.indices.len() + 1);
        next.extend_from_slice(&self.indices);
        next.push(index);
        Self { indices: next }
    }

    /// Returns a deep copy of this path (`libvlc_media_list_path_copy`).
    pub fn copy(&self) -> Self {
        self.clone()
    }

    /// Formats a path (or `None` for C `NULL`) using the upstream `libvlc_media_list_path_dump` format.
    ///
    /// Returns `"NULL path"` when `path` is `None`, or `/`-separated indices otherwise.
    pub fn format_dump(path: Option<&Self>) -> String {
        match path {
            None => "NULL path".to_string(),
            Some(p) => p.to_string(),
        }
    }

    /// Writes the `libvlc_media_list_path_dump` representation followed by a newline to `writer`.
    pub fn dump_to<W: Write>(path: Option<&Self>, writer: &mut W) -> VlcResult<()> {
        writeln!(writer, "{}", Self::format_dump(path))
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    /// Prints the path to standard output (`libvlc_media_list_path_dump`).
    pub fn dump(&self) {
        println!("{self}");
    }
}

impl fmt::Display for MediaListPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, idx) in self.indices.iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            write!(f, "{idx}")?;
        }
        Ok(())
    }
}

impl Index<usize> for MediaListPath {
    type Output = usize;

    fn index(&self, index: usize) -> &Self::Output {
        &self.indices[index]
    }
}

impl From<Vec<usize>> for MediaListPath {
    fn from(indices: Vec<usize>) -> Self {
        Self { indices }
    }
}

impl AsRef<[usize]> for MediaListPath {
    fn as_ref(&self) -> &[usize] {
        &self.indices
    }
}

impl<'a> IntoIterator for &'a MediaListPath {
    type Item = &'a usize;
    type IntoIter = std::slice::Iter<'a, usize>;

    fn into_iter(self) -> Self::IntoIter {
        self.indices.iter()
    }
}

impl IntoIterator for MediaListPath {
    type Item = usize;
    type IntoIter = std::vec::IntoIter<usize>;

    fn into_iter(self) -> Self::IntoIter {
        self.indices.into_iter()
    }
}

/// Self-contained pure-Rust representation of `libvlc_media_t` for hierarchical media lists.
#[derive(Debug)]
pub struct MediaItem {
    pub mrl: String,
    pub meta: VlcMeta,
    subitems: Mutex<Option<Arc<MediaList>>>,
}

impl MediaItem {
    /// Creates a leaf `MediaItem` with no subitems.
    pub fn new(mrl: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta: VlcMeta::new(),
            subitems: Mutex::new(None),
        })
    }

    /// Creates a `MediaItem` with attached metadata and no subitems.
    pub fn with_meta(mrl: impl Into<String>, meta: VlcMeta) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta,
            subitems: Mutex::new(None),
        })
    }

    /// Creates a `MediaItem` with an associated `subitems` list.
    pub fn with_subitems(mrl: impl Into<String>, subitems: Arc<MediaList>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta: VlcMeta::new(),
            subitems: Mutex::new(Some(subitems)),
        })
    }

    /// Returns a retained handle to this item's subitems list (`libvlc_media_subitems`).
    pub fn subitems(&self) -> Option<Arc<MediaList>> {
        let guard = self.subitems.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map(Arc::clone)
    }

    /// Sets or clears this item's subitems list.
    pub fn set_subitems(&self, subitems: Option<Arc<MediaList>>) {
        let mut guard = self.subitems.lock().unwrap_or_else(|e| e.into_inner());
        *guard = subitems;
    }
}

/// Self-contained pure-Rust representation of `libvlc_media_list_t`.
#[derive(Debug, Default)]
pub struct MediaList {
    items: Mutex<Vec<Arc<MediaItem>>>,
}

impl MediaList {
    /// Creates an empty `MediaList`.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            items: Mutex::new(Vec::new()),
        })
    }

    /// Creates a `MediaList` pre-populated with `items`.
    pub fn from_items(items: Vec<Arc<MediaItem>>) -> Arc<Self> {
        Arc::new(Self {
            items: Mutex::new(items),
        })
    }

    /// Returns the number of items in the list (`libvlc_media_list_count`).
    pub fn count(&self) -> usize {
        let guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    /// Returns `true` if the list contains no items.
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Returns a retained handle to the item at `index` (`libvlc_media_list_item_at_index`).
    pub fn item_at_index(&self, index: usize) -> Option<Arc<MediaItem>> {
        let guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(index).map(Arc::clone)
    }

    /// Appends a media item to the end of the list.
    pub fn add_media(&self, item: Arc<MediaItem>) {
        let mut guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(item);
    }

    /// Inserts a media item at `index`.
    pub fn insert_media(&self, item: Arc<MediaItem>, index: usize) -> VlcResult<()> {
        let mut guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if index > guard.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} out of bounds (len {})",
                guard.len()
            )));
        }
        guard.insert(index, item);
        Ok(())
    }

    /// Removes and returns the media item at `index`.
    pub fn remove_index(&self, index: usize) -> VlcResult<Arc<MediaItem>> {
        let mut guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        if index >= guard.len() {
            return Err(VlcError::NotFound(format!(
                "remove index {index} out of bounds (len {})",
                guard.len()
            )));
        }
        Ok(guard.remove(index))
    }

    /// Returns a point-in-time snapshot of the items in this list without holding the lock.
    pub fn snapshot(&self) -> Vec<Arc<MediaItem>> {
        let guard = self.items.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }
}

/// Recursive helper corresponding to `get_path_rec` in `lib/media_list_path.h`.
///
/// Tracks currently active ancestor `MediaList` pointers so cyclic graphs cannot
/// cause infinite recursion, and snapshots each level under its mutex so multiple
/// locks are never held simultaneously.
fn get_path_rec(
    path: &MediaListPath,
    current_mlist: &MediaList,
    searched_md: &Arc<MediaItem>,
    active_lists: &mut HashSet<usize>,
) -> Option<MediaListPath> {
    let list_addr = (current_mlist as *const MediaList) as usize;
    if !active_lists.insert(list_addr) {
        return None;
    }

    let items = current_mlist.snapshot();
    let mut found = None;

    for (i, md) in items.iter().enumerate() {
        if Arc::ptr_eq(md, searched_md) {
            found = Some(path.copy_by_appending(i));
            break;
        }

        if let Some(subitems) = md.subitems() {
            let new_path = path.copy_by_appending(i);
            if let Some(ret) = get_path_rec(&new_path, &subitems, searched_md, active_lists) {
                found = Some(ret);
                break;
            }
        }
    }

    active_lists.remove(&list_addr);
    found
}

/// Dumps a `MediaListPath` (or `"NULL path"` when `None`) to stdout (`libvlc_media_list_path_dump`).
pub fn libvlc_media_list_path_dump(path: Option<&MediaListPath>) {
    println!("{}", MediaListPath::format_dump(path));
}

/// Creates an empty `MediaListPath` (`libvlc_media_list_path_empty`).
pub fn libvlc_media_list_path_empty() -> MediaListPath {
    MediaListPath::empty()
}

/// Creates a `MediaListPath` with a single root index (`libvlc_media_list_path_with_root_index`).
pub fn libvlc_media_list_path_with_root_index(index: usize) -> MediaListPath {
    MediaListPath::with_root_index(index)
}

/// Returns the depth of `path` (`libvlc_media_list_path_depth`).
pub fn libvlc_media_list_path_depth(path: &MediaListPath) -> usize {
    path.depth()
}

/// Appends `index` to `path` in place (`libvlc_media_list_path_append`).
pub fn libvlc_media_list_path_append(path: &mut MediaListPath, index: usize) {
    path.append(index);
}

/// Returns a cloned path with `index` appended (`libvlc_media_list_path_copy_by_appending`).
pub fn libvlc_media_list_path_copy_by_appending(
    path: &MediaListPath,
    index: usize,
) -> MediaListPath {
    path.copy_by_appending(index)
}

/// Returns a clone of `path` (`libvlc_media_list_path_copy`).
pub fn libvlc_media_list_path_copy(path: &MediaListPath) -> MediaListPath {
    path.copy()
}

/// Finds the hierarchical path to `searched_md` starting from `mlist` (`libvlc_media_list_path_of_item`).
///
/// Performs a depth-first search by object identity (`Arc::ptr_eq`), returning `None`
/// if `searched_md` is not present anywhere in `mlist` or its subitems.
pub fn libvlc_media_list_path_of_item(
    mlist: &MediaList,
    searched_md: &Arc<MediaItem>,
) -> Option<MediaListPath> {
    let path = MediaListPath::empty();
    let mut active_lists = HashSet::new();
    get_path_rec(&path, mlist, searched_md, &mut active_lists)
}

/// Resolves the `MediaItem` at `path` inside `mlist` (`libvlc_media_list_item_at_path`).
///
/// Returns `None` if `path` is empty, any index is out of bounds, or an intermediate
/// item has no `subitems` list.
pub fn libvlc_media_list_item_at_path(
    mlist: &MediaList,
    path: &MediaListPath,
) -> Option<Arc<MediaItem>> {
    let depth = path.depth();
    if depth == 0 {
        return None;
    }

    let mut current_sublist: Option<Arc<MediaList>> = None;

    for (i, &idx) in path.iter().enumerate() {
        let current_ref: &MediaList = match current_sublist.as_deref() {
            Some(sub) => sub,
            None => mlist,
        };

        let md = current_ref.item_at_index(idx)?;
        if i + 1 == depth {
            return Some(md);
        }

        current_sublist = Some(md.subitems()?);
    }

    None
}

/// Returns the parent `MediaList` that contains the item addressed by `path`
/// (`libvlc_media_list_parentlist_at_path`).
///
/// Returns `None` if `path` is empty or if any intermediate ancestor path step fails
/// to resolve to a subitems list.
pub fn libvlc_media_list_parentlist_at_path(
    mlist: &Arc<MediaList>,
    path: &MediaListPath,
) -> Option<Arc<MediaList>> {
    let depth = path.depth();
    if depth == 0 {
        return None;
    }

    let mut current = Arc::clone(mlist);

    for (i, &idx) in path.iter().enumerate() {
        if i + 1 == depth {
            return Some(current);
        }

        let md = current.item_at_index(idx)?;
        current = md.subitems()?;
    }

    None
}

/// Returns the `subitems` `MediaList` of the item at `path` (`libvlc_media_list_sublist_at_path`).
pub fn libvlc_media_list_sublist_at_path(
    mlist: &MediaList,
    path: &MediaListPath,
) -> Option<Arc<MediaList>> {
    let md = libvlc_media_list_item_at_path(mlist, path)?;
    md.subitems()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree() -> (
        Arc<MediaList>,
        Arc<MediaItem>,
        Arc<MediaItem>,
        Arc<MediaItem>,
        Arc<MediaList>,
    ) {
        let root_first = MediaItem::new("file:///a.mp4");
        let deep_leaf = MediaItem::new("file:///folder/sub/deep.mkv");

        let sub_sub_list = MediaList::from_items(vec![Arc::clone(&deep_leaf)]);
        let folder_inner = MediaItem::with_subitems("file:///folder/sub", Arc::clone(&sub_sub_list));
        let folder_sib = MediaItem::new("file:///folder/other.mp3");

        let sub_list = MediaList::from_items(vec![folder_sib, folder_inner]);
        let folder = MediaItem::with_subitems("file:///folder", Arc::clone(&sub_list));

        let root = MediaList::from_items(vec![Arc::clone(&root_first), folder]);
        (root, root_first, deep_leaf, MediaItem::new("file:///missing.wav"), sub_sub_list)
    }

    #[test]
    fn path_construction_copy_and_sentinel_roundtrip() {
        let mut p = libvlc_media_list_path_empty();
        assert_eq!(libvlc_media_list_path_depth(&p), 0);
        assert!(p.is_empty());
        assert_eq!(MediaListPath::format_dump(Some(&p)), "");
        assert_eq!(MediaListPath::format_dump(None), "NULL path");

        let r = libvlc_media_list_path_with_root_index(3);
        assert_eq!(libvlc_media_list_path_depth(&r), 1);
        assert_eq!(r[0], 3);

        libvlc_media_list_path_append(&mut p, 1);
        libvlc_media_list_path_append(&mut p, 4);
        let p2 = libvlc_media_list_path_copy_by_appending(&p, 2);
        let p2_clone = libvlc_media_list_path_copy(&p2);
        assert_eq!(p2, p2_clone);
        assert_eq!(p2.to_string(), "1/4/2");
        assert_eq!(p.to_string(), "1/4");

        let sentinel = p2.to_sentinel_vec().unwrap();
        assert_eq!(sentinel, vec![1, 4, 2, MEDIA_LIST_PATH_SENTINEL]);
        let parsed = MediaListPath::from_sentinel_slice(&sentinel).unwrap();
        assert_eq!(parsed, p2);

        assert!(MediaListPath::from_sentinel_slice(&[1, 2]).is_err());
        assert!(MediaListPath::from_sentinel_slice(&[1, -2, -1]).is_err());
    }

    #[test]
    fn path_of_item_and_lookup_resolution() {
        let (root, root_first, deep_leaf, missing, sub_sub_list) = build_sample_tree();

        let p_first = libvlc_media_list_path_of_item(&root, &root_first).unwrap();
        assert_eq!(p_first.as_slice(), &[0]);
        assert!(Arc::ptr_eq(
            &libvlc_media_list_item_at_path(&root, &p_first).unwrap(),
            &root_first
        ));

        let p_deep = libvlc_media_list_path_of_item(&root, &deep_leaf).unwrap();
        assert_eq!(p_deep.as_slice(), &[1, 1, 0]);
        assert!(Arc::ptr_eq(
            &libvlc_media_list_item_at_path(&root, &p_deep).unwrap(),
            &deep_leaf
        ));

        assert!(libvlc_media_list_path_of_item(&root, &missing).is_none());

        let parent_root = libvlc_media_list_parentlist_at_path(&root, &p_first).unwrap();
        assert!(Arc::ptr_eq(&parent_root, &root));

        let parent_deep = libvlc_media_list_parentlist_at_path(&root, &p_deep).unwrap();
        assert!(Arc::ptr_eq(&parent_deep, &sub_sub_list));

        let sub_path = MediaListPath::from_indices(vec![1, 1]);
        let resolved_sub = libvlc_media_list_sublist_at_path(&root, &sub_path).unwrap();
        assert!(Arc::ptr_eq(&resolved_sub, &sub_sub_list));
    }

    #[test]
    fn empty_and_out_of_bounds_paths_and_cycle_guard() {
        let (root, _, _, _, _) = build_sample_tree();
        let empty = libvlc_media_list_path_empty();

        assert!(libvlc_media_list_item_at_path(&root, &empty).is_none());
        assert!(libvlc_media_list_parentlist_at_path(&root, &empty).is_none());
        assert!(libvlc_media_list_sublist_at_path(&root, &empty).is_none());

        let oob = MediaListPath::from_indices(vec![0, 0]);
        assert!(libvlc_media_list_item_at_path(&root, &oob).is_none());
        assert!(libvlc_media_list_parentlist_at_path(&root, &oob).is_none());

        // Cyclic media list must terminate cleanly without infinite recursion or deadlock.
        let cyclic = MediaList::new();
        let self_node = MediaItem::with_subitems("file:///loop", Arc::clone(&cyclic));
        cyclic.add_media(self_node);
        let target = MediaItem::new("file:///never_added");
        assert!(libvlc_media_list_path_of_item(&cyclic, &target).is_none());
    }

    #[test]
    fn dump_to_writer_matches_upstream_output() {
        let mut buf = Vec::new();
        MediaListPath::dump_to(None, &mut buf).unwrap();
        let p = MediaListPath::from_indices(vec![2, 0, 5]);
        MediaListPath::dump_to(Some(&p), &mut buf).unwrap();

        let text = String::from_utf8(buf).unwrap();
        assert_eq!(text, "NULL path\n2/0/5\n");
    }
}
