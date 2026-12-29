//! Pure-Rust port of `videolan/vlc` `src/playlist/request.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `src/playlist/request.c`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements high-level playlist request operations (`vlc_playlist_RequestInsert`,
//! `vlc_playlist_RequestMove`, `vlc_playlist_RequestRemove`, `vlc_playlist_RequestGoTo`)
//! that adapt to concurrent playlist mutations (reordering, sorting, deletions)
//! using optional index hints and batched contiguous slice operations.

use std::cmp::Ordering;
use std::sync::Arc;

use crate::prelude::*;

/// Input media descriptor (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input media item with invalid/unset duration.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Reference-counted playlist entry (`vlc_playlist_item_t`).
///
/// Identity within a playlist matches upstream pointer identity (`Arc::ptr_eq`),
/// distinct from the numeric `id` field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item wrapping `media` with `id` (`vlc_playlist_item_New`).
    pub fn new(media: InputItem, id: u64) -> Arc<Self> {
        Arc::new(Self { id, media })
    }
}

/// Observable playlist mutation events emitted by core playlist operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistEvent {
    ItemsAdded {
        index: usize,
        count: usize,
    },
    ItemsMoved {
        index: usize,
        count: usize,
        target: usize,
    },
    ItemsRemoved {
        index: usize,
        count: usize,
    },
    CurrentIndexChanged(Option<usize>),
}

/// Self-contained playlist state backing `src/playlist/request.c` operations (`vlc_playlist_t`).
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    items: Vec<Arc<VlcPlaylistItem>>,
    current: Option<usize>,
    idgen: u64,
    locked: bool,
    events: Vec<PlaylistEvent>,
}

impl VlcPlaylist {
    /// Creates a new empty playlist (`vlc_playlist_New`).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current: None,
            idgen: 0,
            locked: true,
            events: Vec::new(),
        }
    }

    /// Asserts that the playlist lock is held (`vlc_playlist_AssertLocked`).
    pub fn assert_locked(&self) {
        debug_assert!(self.locked, "vlc_playlist must be locked");
    }

    /// Sets the lock state (mirrors `vlc_playlist_Lock` / `vlc_playlist_Unlock`).
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    /// Returns the number of items in the playlist (`vlc_playlist_Count`).
    pub fn count(&self) -> usize {
        self.assert_locked();
        self.items.len()
    }

    /// Returns the item at `index`, or `None` if out of bounds (`vlc_playlist_Get`).
    pub fn get(&self, index: usize) -> Option<&Arc<VlcPlaylistItem>> {
        self.assert_locked();
        self.items.get(index)
    }

    /// Returns the index of `item` by reference identity (`vlc_playlist_IndexOf`).
    pub fn index_of(&self, item: &Arc<VlcPlaylistItem>) -> Option<usize> {
        self.assert_locked();
        self.items.iter().position(|entry| Arc::ptr_eq(entry, item))
    }

    /// Returns the currently selected playlist index (`vlc_playlist_GetCurrentIndex`).
    pub fn current_index(&self) -> Option<usize> {
        self.assert_locked();
        self.current
    }

    /// Returns recorded mutation events for inspection.
    pub fn events(&self) -> &[PlaylistEvent] {
        &self.events
    }

    /// Clears recorded mutation events.
    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    /// Inserts `media` items at `index` (`vlc_playlist_Insert`).
    pub fn insert(&mut self, index: usize, media: &[InputItem]) -> VlcResult<()> {
        self.assert_locked();
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} exceeds playlist size {}",
                self.items.len()
            )));
        }
        if media.is_empty() {
            return Ok(());
        }

        let count = media.len();
        self.items
            .try_reserve(count)
            .map_err(|_| VlcError::NoMem)?;

        let mut created = Vec::with_capacity(count);
        for item_media in media {
            let id = self.idgen;
            self.idgen = self.idgen.wrapping_add(1);
            created.push(VlcPlaylistItem::new(item_media.clone(), id));
        }

        self.items.splice(index..index, created);

        if let Some(cur) = self.current {
            if cur >= index {
                self.current = Some(cur + count);
            }
        }

        self.events.push(PlaylistEvent::ItemsAdded { index, count });
        Ok(())
    }

    /// Appends `media` items to the end of the playlist (`vlc_playlist_Append`).
    pub fn append(&mut self, media: &[InputItem]) -> VlcResult<()> {
        let len = self.items.len();
        self.insert(len, media)
    }

    /// Moves a contiguous slice `[index .. index + count)` so its new start is `target`
    /// (`vlc_playlist_Move`).
    pub fn move_slice(&mut self, index: usize, count: usize, target: usize) {
        self.assert_locked();
        let len = self.items.len();
        assert!(count > 0, "move_slice count must be > 0");
        assert!(index + count <= len, "move_slice source out of bounds");
        assert!(target + count <= len, "move_slice target out of bounds");

        if index < target {
            self.items[index..target + count].rotate_left(count);
        } else if index > target {
            self.items[target..index + count].rotate_right(count);
        }

        if let Some(cur) = self.current {
            if index < target {
                if cur >= index && cur < index + count {
                    self.current = Some(cur + (target - index));
                } else if cur >= index + count && cur < target + count {
                    self.current = Some(cur - count);
                }
            } else if index > target {
                if cur >= index && cur < index + count {
                    self.current = Some(cur - (index - target));
                } else if cur >= target && cur < index {
                    self.current = Some(cur + count);
                }
            }
        }

        self.events.push(PlaylistEvent::ItemsMoved {
            index,
            count,
            target,
        });
    }

    /// Removes a contiguous slice `[index .. index + count)` (`vlc_playlist_Remove`).
    pub fn remove(&mut self, index: usize, count: usize) {
        self.assert_locked();
        let len = self.items.len();
        assert!(count > 0, "remove count must be > 0");
        assert!(index + count <= len, "remove range out of bounds");

        self.items.drain(index..index + count);
        let new_len = self.items.len();

        if let Some(cur) = self.current {
            if cur >= index && cur < index + count {
                if index < new_len {
                    self.current = Some(index);
                } else {
                    self.current = None;
                }
            } else if cur >= index + count {
                self.current = Some(cur - count);
            }
        }

        self.events
            .push(PlaylistEvent::ItemsRemoved { index, count });
    }

    /// Selects the item at `index` (or clears selection when `None`) (`vlc_playlist_GoTo`).
    pub fn go_to(&mut self, index: Option<usize>) -> VlcResult<()> {
        self.assert_locked();
        if let Some(idx) = index {
            if idx >= self.items.len() {
                return Err(VlcError::InvalidArg(format!(
                    "goto index {idx} out of bounds (len {})",
                    self.items.len()
                )));
            }
        }

        self.current = index;
        self.events.push(PlaylistEvent::CurrentIndexChanged(index));
        Ok(())
    }
}

/// Inserts `media` at `index`, clamping `index` to the current playlist length
/// (`vlc_playlist_RequestInsert`).
pub fn vlc_playlist_request_insert(
    playlist: &mut VlcPlaylist,
    mut index: usize,
    media: &[InputItem],
) -> VlcResult<()> {
    playlist.assert_locked();

    let size = playlist.count();
    if index > size {
        index = size;
    }

    playlist.insert(index, media)
}

/// Resolves the real index of `item` in `playlist`, checking `index_hint` first
/// (`vlc_playlist_FindRealIndex`).
fn vlc_playlist_find_real_index(
    playlist: &VlcPlaylist,
    item: &Arc<VlcPlaylistItem>,
    index_hint: Option<usize>,
) -> Option<usize> {
    if let Some(hint) = index_hint {
        if let Some(existing) = playlist.get(hint) {
            if Arc::ptr_eq(item, existing) {
                /* we are lucky */
                return Some(hint);
            }
        }
    }

    /* we are unlucky, we need to find the item */
    playlist.index_of(item)
}

/// Resolves the current playlist indices of `items` starting from `index_hint`
/// (`vlc_playlist_FindIndices`).
fn vlc_playlist_find_indices(
    playlist: &VlcPlaylist,
    items: &[Arc<VlcPlaylistItem>],
    mut index_hint: Option<usize>,
    out: &mut Vec<usize>,
) {
    for item in items {
        if let Some(real_index) = vlc_playlist_find_real_index(playlist, item, index_hint) {
            out.push(real_index);
            /* the next item is expected after this one */
            index_hint = real_index.checked_add(1);
        }
    }
}

/// Removes sorted `sorted_indices` from `playlist` in descending contiguous slices
/// so earlier removals do not invalidate remaining indices (`vlc_playlist_RemoveBySlices`).
fn vlc_playlist_remove_by_slices(playlist: &mut VlcPlaylist, sorted_indices: &[usize]) {
    let count = sorted_indices.len();
    assert!(count > 0);

    let mut last_index = sorted_indices[count - 1];
    let mut slice_size = 1usize;

    /* iterate backwards without relying on signed underflow */
    for i in (1..count).rev() {
        let index = sorted_indices[i - 1];
        if last_index.checked_sub(1) == Some(index) {
            slice_size += 1;
        } else {
            /* the previous slice is complete */
            playlist.remove(last_index, slice_size);
            slice_size = 1;
        }
        last_index = index;
    }

    /* remove the last slice */
    playlist.remove(last_index, slice_size);
}

/// Moves all items specified by `indices[..=head_index]` to form a contiguous slice
/// in order, returning the start index of the resulting slice (`vlc_playlist_Regroup`).
fn vlc_playlist_regroup(
    playlist: &mut VlcPlaylist,
    indices: &mut [usize],
    head_index: usize,
) -> usize {
    let mut head = indices[head_index];
    if head_index == 0 {
        /* nothing to regroup */
        return head;
    }

    let mut slice_size = 1usize;
    let mut last_index = indices[head_index - 1];

    /* iterate backwards without relying on signed underflow */
    for i in (1..head_index).rev() {
        let mut index = indices[i - 1];
        if last_index.checked_sub(1) == Some(index) {
            slice_size += 1;
        } else {
            assert_ne!(last_index, head);
            if last_index < head {
                assert!(head >= slice_size);
                head -= slice_size;

                /* update index of items that will be moved as a side-effect */
                for idx in &mut indices[..=i] {
                    if *idx >= last_index + slice_size && *idx < head {
                        *idx -= slice_size;
                    }
                }
            } else {
                /* update index of items that will be moved as a side-effect */
                for idx in &mut indices[..=i] {
                    if *idx >= head && *idx < last_index {
                        *idx += slice_size;
                    }
                }
            }
            /* current index might have been updated */
            index = indices[i - 1];

            /* the slice is complete, move it to build the unique slice */
            playlist.move_slice(last_index, slice_size, head);
            slice_size = 1;
        }

        last_index = index;
    }

    /* move the last slice to build the unique slice */
    if last_index < head {
        assert!(head >= slice_size);
        head -= slice_size;
    }
    playlist.move_slice(last_index, slice_size, head);
    head
}

/// Regroups `indices` into a single contiguous slice and moves it to `target`
/// (`vlc_playlist_MoveBySlices`).
fn vlc_playlist_move_by_slices(
    playlist: &mut VlcPlaylist,
    indices: &mut [usize],
    target: usize,
) {
    let count = indices.len();
    assert!(count > 0);

    /* pass the last contiguous slice */
    let mut head_index = count - 1;
    while head_index != 0 {
        if indices[head_index].checked_sub(1) != Some(indices[head_index - 1]) {
            break;
        }
        head_index -= 1;
    }

    /* regroup items to form a unique slice */
    let head = vlc_playlist_regroup(playlist, indices, head_index);

    /* move the unique slice to the requested target */
    if head != target {
        playlist.move_slice(head, count, target);
    }
}

/// Comparator for sorting `usize` indices ascending (`cmp_size`).
#[inline]
pub fn cmp_size(lhs: &usize, rhs: &usize) -> Ordering {
    lhs.cmp(rhs)
}

/// Moves `items` (preserving their requested order) so that the resulting contiguous
/// block starts at `target` (clamped so the block ends at most at the playlist end)
/// (`vlc_playlist_RequestMove`).
pub fn vlc_playlist_request_move(
    playlist: &mut VlcPlaylist,
    items: &[Arc<VlcPlaylistItem>],
    mut target: usize,
    index_hint: Option<usize>,
) -> VlcResult<()> {
    playlist.assert_locked();

    let mut vector = Vec::new();
    vector
        .try_reserve(items.len())
        .map_err(|_| VlcError::NoMem)?;

    vlc_playlist_find_indices(playlist, items, index_hint, &mut vector);

    let move_count = vector.len();
    if move_count > 0 {
        let size = playlist.count();
        assert!(size >= move_count);
        /* move at most to the end of the list */
        if target.saturating_add(move_count) > size {
            target = size - move_count;
        }

        /* keep the items in the same order as the request (do not sort them) */
        vlc_playlist_move_by_slices(playlist, &mut vector, target);
    }

    Ok(())
}

/// Removes `items` from `playlist`, resolving current positions from `index_hint`
/// and coalescing adjacent deletions into descending slice removals
/// (`vlc_playlist_RequestRemove`).
pub fn vlc_playlist_request_remove(
    playlist: &mut VlcPlaylist,
    items: &[Arc<VlcPlaylistItem>],
    index_hint: Option<usize>,
) -> VlcResult<()> {
    playlist.assert_locked();

    let mut vector = Vec::new();
    vector
        .try_reserve(items.len())
        .map_err(|_| VlcError::NoMem)?;

    vlc_playlist_find_indices(playlist, items, index_hint, &mut vector);

    if !vector.is_empty() {
        /* sort so that removing an item does not shift the other indices */
        vector.sort_unstable_by(cmp_size);

        vlc_playlist_remove_by_slices(playlist, &vector);
    }

    Ok(())
}

/// Navigates the playlist to `item` (or clears current selection if `None` or missing)
/// (`vlc_playlist_RequestGoTo`).
pub fn vlc_playlist_request_goto(
    playlist: &mut VlcPlaylist,
    item: Option<&Arc<VlcPlaylistItem>>,
    index_hint: Option<usize>,
) -> VlcResult<()> {
    playlist.assert_locked();
    let real_index = item.and_then(|it| vlc_playlist_find_real_index(playlist, it, index_hint));
    playlist.go_to(real_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_media(count: usize) -> Vec<InputItem> {
        (0..count)
            .map(|i| InputItem::new(format!("vlc://item-{i}"), format!("item-{i}")))
            .collect()
    }

    fn item_names(playlist: &VlcPlaylist) -> Vec<String> {
        (0..playlist.count())
            .map(|i| playlist.get(i).unwrap().media.name.clone())
            .collect()
    }

    #[test]
    fn test_request_insert_clamps_out_of_bounds_index() {
        let mut pl = VlcPlaylist::new();
        let media = make_media(5);
        pl.append(&media[..3]).unwrap();
        pl.clear_events();

        vlc_playlist_request_insert(&mut pl, 10, &media[3..5]).unwrap();

        assert_eq!(pl.count(), 5);
        assert_eq!(
            item_names(&pl),
            vec!["item-0", "item-1", "item-2", "item-3", "item-4"]
        );
        assert_eq!(
            pl.events(),
            &[PlaylistEvent::ItemsAdded { index: 3, count: 2 }]
        );
    }

    #[test]
    fn test_request_remove_matching_and_no_hint() {
        for hint in [Some(3), None] {
            let mut pl = VlcPlaylist::new();
            let media = make_media(10);
            pl.append(&media).unwrap();
            pl.clear_events();

            let to_remove = vec![
                pl.get(3).unwrap().clone(),
                pl.get(4).unwrap().clone(),
                pl.get(5).unwrap().clone(),
                pl.get(6).unwrap().clone(),
            ];

            vlc_playlist_request_remove(&mut pl, &to_remove, hint).unwrap();

            assert_eq!(pl.count(), 6);
            assert_eq!(
                item_names(&pl),
                vec!["item-0", "item-1", "item-2", "item-7", "item-8", "item-9"]
            );
            assert_eq!(
                pl.events(),
                &[PlaylistEvent::ItemsRemoved { index: 3, count: 4 }]
            );
        }
    }

    #[test]
    fn test_request_remove_adapt_unsorted_and_missing() {
        let mut pl = VlcPlaylist::new();
        let media = make_media(11);
        pl.append(&media[..10]).unwrap();
        pl.clear_events();

        let dummy = VlcPlaylistItem::new(media[10].clone(), 0);
        let to_remove = vec![
            pl.get(3).unwrap().clone(),
            pl.get(2).unwrap().clone(),
            pl.get(6).unwrap().clone(),
            pl.get(9).unwrap().clone(),
            pl.get(1).unwrap().clone(),
            dummy,
            pl.get(8).unwrap().clone(),
        ];

        vlc_playlist_request_remove(&mut pl, &to_remove, Some(3)).unwrap();

        assert_eq!(pl.count(), 4);
        assert_eq!(item_names(&pl), vec!["item-0", "item-4", "item-5", "item-7"]);
        assert_eq!(
            pl.events(),
            &[
                PlaylistEvent::ItemsRemoved { index: 8, count: 2 },
                PlaylistEvent::ItemsRemoved { index: 6, count: 1 },
                PlaylistEvent::ItemsRemoved { index: 1, count: 3 },
            ]
        );
    }

    #[test]
    fn test_request_move_adapt_and_to_end() {
        // Test 1: target inside playlist (mirrors upstream test_request_move_adapt)
        let mut pl = VlcPlaylist::new();
        let media = make_media(16);
        pl.append(&media[..15]).unwrap();
        pl.clear_events();

        let dummy = VlcPlaylistItem::new(media[15].clone(), 0);
        let to_move = vec![
            pl.get(7).unwrap().clone(),
            pl.get(8).unwrap().clone(),
            pl.get(5).unwrap().clone(),
            pl.get(12).unwrap().clone(),
            dummy.clone(),
            pl.get(3).unwrap().clone(),
            pl.get(13).unwrap().clone(),
            pl.get(14).unwrap().clone(),
            pl.get(1).unwrap().clone(),
        ];

        vlc_playlist_request_move(&mut pl, &to_move, 3, Some(2)).unwrap();

        assert_eq!(pl.count(), 15);
        assert_eq!(
            item_names(&pl),
            vec![
                "item-0", "item-2", "item-4", "item-7", "item-8", "item-5", "item-12", "item-3",
                "item-13", "item-14", "item-1", "item-6", "item-9", "item-10", "item-11"
            ]
        );
        assert_eq!(pl.events().len(), 6);

        // Test 2: target beyond end of playlist (mirrors upstream test_request_move_to_end_adapt)
        let mut pl_end = VlcPlaylist::new();
        pl_end.append(&media[..15]).unwrap();
        pl_end.clear_events();

        let to_move_end = vec![
            pl_end.get(7).unwrap().clone(),
            pl_end.get(8).unwrap().clone(),
            pl_end.get(5).unwrap().clone(),
            pl_end.get(12).unwrap().clone(),
            dummy,
            pl_end.get(3).unwrap().clone(),
            pl_end.get(13).unwrap().clone(),
            pl_end.get(14).unwrap().clone(),
            pl_end.get(1).unwrap().clone(),
        ];

        vlc_playlist_request_move(&mut pl_end, &to_move_end, 20, Some(2)).unwrap();

        assert_eq!(pl_end.count(), 15);
        assert_eq!(
            item_names(&pl_end),
            vec![
                "item-0", "item-2", "item-4", "item-6", "item-9", "item-10", "item-11", "item-7",
                "item-8", "item-5", "item-12", "item-3", "item-13", "item-14", "item-1"
            ]
        );
        assert_eq!(pl_end.events().len(), 6);
    }

    #[test]
    fn test_request_goto_hint_adapt_and_none() {
        let mut pl = VlcPlaylist::new();
        let media = make_media(10);
        pl.append(&media).unwrap();
        pl.clear_events();

        let item4 = pl.get(4).unwrap().clone();

        // Matching hint
        vlc_playlist_request_goto(&mut pl, Some(&item4), Some(4)).unwrap();
        assert_eq!(pl.current_index(), Some(4));

        // Wrong hint still resolves real index
        vlc_playlist_request_goto(&mut pl, Some(&item4), Some(7)).unwrap();
        assert_eq!(pl.current_index(), Some(4));

        // Missing item clears selection
        let dummy = VlcPlaylistItem::new(media[0].clone(), 0);
        vlc_playlist_request_goto(&mut pl, Some(&dummy), Some(0)).unwrap();
        assert_eq!(pl.current_index(), None);

        // Explicit None clears selection
        vlc_playlist_request_goto(&mut pl, Some(&item4), None).unwrap();
        assert_eq!(pl.current_index(), Some(4));
        vlc_playlist_request_goto(&mut pl, None, None).unwrap();
        assert_eq!(pl.current_index(), None);
    }
}
