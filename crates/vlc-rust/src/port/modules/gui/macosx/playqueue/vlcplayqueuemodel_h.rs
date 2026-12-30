//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/playqueue/VLCPlayQueueModel.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/playqueue/VLCPlayQueueModel.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne
//! - License: GPL-2.0-or-later (within VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)
//!
//! This module provides the macOS play queue model interface (`VLCPlayQueueModel`),
//! representing an ordered collection of play queue items managed on behalf of a
//! `VLCPlayQueueController`, supporting indexed lookup, ranged insertion/removal,
//! item reordering, in-place refresh/update, and replacement.

use std::ops::Range;

use crate::prelude::*;

/// Pure-Rust representation of Foundation's `NSRange` (`location`, `length`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsRange {
    pub location: usize,
    pub length: usize,
}

impl NsRange {
    /// Creates a new `NsRange` from a starting `location` and `length`.
    pub const fn new(location: usize, length: usize) -> Self {
        Self { location, length }
    }

    /// Returns the exclusive end index (`location + length`), or `None` on overflow.
    pub const fn end(self) -> Option<usize> {
        self.location.checked_add(self.length)
    }

    /// Converts this range into a `std::ops::Range<usize>` if it does not overflow
    /// and fits within `total_len`.
    pub fn to_checked_range(self, total_len: usize) -> VlcResult<Range<usize>> {
        let end = self.end().ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "NSRange overflow: location={} length={}",
                self.location, self.length
            ))
        })?;
        if end > total_len {
            return Err(VlcError::InvalidArg(format!(
                "NSRange ({}..{}) out of bounds for length {}",
                self.location, end, total_len
            )));
        }
        Ok(self.location..end)
    }
}

/// Upstream Objective-C spelling alias for [`NsRange`].
pub type NSRange = NsRange;

/// Lightweight handle representing an assigned `VLCPlayQueueController` reference
/// (`@property (readwrite, assign) VLCPlayQueueController *playQueueController`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayQueueControllerRef {
    pub id: u64,
    pub label: String,
}

impl VlcPlayQueueControllerRef {
    /// Creates a controller handle with an identifier and descriptive label.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Upstream Objective-C spelling alias for [`VlcPlayQueueControllerRef`].
pub type VLCPlayQueueController = VlcPlayQueueControllerRef;

/// Self-contained representation of a macOS play queue entry (`VLCPlayQueueItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayQueueItem {
    pub input_id: u64,
    pub title: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub update_revision: u64,
}

impl VlcPlayQueueItem {
    /// Creates a new play queue item with default metadata and `VLC_TICK_INVALID` duration.
    pub fn new(input_id: u64, title: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            input_id,
            title: title.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            update_revision: 0,
        }
    }

    /// Sets the item duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Marks the item as refreshed/updated (`updateItemAtIndex:`).
    pub fn mark_updated(&mut self) {
        self.update_revision = self.update_revision.saturating_add(1);
    }
}

/// Upstream Objective-C spelling alias for [`VlcPlayQueueItem`].
pub type VLCPlayQueueItem = VlcPlayQueueItem;

/// Model backing the macOS VLC play queue view (`@interface VLCPlayQueueModel`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPlayQueueModel {
    play_queue_controller: Option<VlcPlayQueueControllerRef>,
    items: Vec<VlcPlayQueueItem>,
}

/// Upstream Objective-C spelling alias for [`VlcPlayQueueModel`].
pub type VLCPlayQueueModel = VlcPlayQueueModel;

impl VlcPlayQueueModel {
    /// Creates an empty `VlcPlayQueueModel` with no attached controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VlcPlayQueueModel` bound to the given controller reference.
    pub fn with_controller(controller: VlcPlayQueueControllerRef) -> Self {
        Self {
            play_queue_controller: Some(controller),
            items: Vec::new(),
        }
    }

    /// Returns the assigned controller reference (`playQueueController`), if set.
    pub fn play_queue_controller(&self) -> Option<&VlcPlayQueueControllerRef> {
        self.play_queue_controller.as_ref()
    }

    /// Assigns or clears the controller reference (`setPlayQueueController:`).
    pub fn set_play_queue_controller(&mut self, controller: Option<VlcPlayQueueControllerRef>) {
        self.play_queue_controller = controller;
    }

    /// Returns the number of items in the play queue (`numberOfPlayQueueItems`).
    pub fn number_of_play_queue_items(&self) -> usize {
        self.items.len()
    }

    /// Returns an immutable slice of all play queue items (`playQueueItems`).
    pub fn play_queue_items(&self) -> &[VlcPlayQueueItem] {
        &self.items
    }

    /// Removes all items from the model (`- (void)dropExistingData`).
    pub fn drop_existing_data(&mut self) {
        self.items.clear();
    }

    /// Returns a reference to the item at `index` (`- (VLCPlayQueueItem *)playQueueItemAtIndex:(NSInteger)index`).
    ///
    /// Rejects negative `NSInteger` indices or indices `>= numberOfPlayQueueItems`.
    pub fn play_queue_item_at_index(&self, index: isize) -> VlcResult<&VlcPlayQueueItem> {
        if index < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative play queue index: {index}"
            )));
        }
        let idx = index as usize;
        self.items.get(idx).ok_or_else(|| {
            VlcError::NotFound(format!(
                "play queue index {idx} out of bounds (count = {})",
                self.items.len()
            ))
        })
    }

    /// Appends all items from `array` to the end of the play queue (`- (void)addItems:(NSArray<VLCPlayQueueItem *> *)array`).
    pub fn add_items(&mut self, array: &[VlcPlayQueueItem]) {
        self.items.extend(array.iter().cloned());
    }

    /// Inserts `count` items from `array` starting at `index`
    /// (`- (void)addItems:(NSArray<VLCPlayQueueItem *> *)array atIndex:(size_t)index count:(size_t)count`).
    ///
    /// Validates that `index <= numberOfPlayQueueItems` and `count <= array.len()`.
    pub fn add_items_at_index(
        &mut self,
        array: &[VlcPlayQueueItem],
        index: usize,
        count: usize,
    ) -> VlcResult<()> {
        if index > self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert index {index} exceeds play queue length {}",
                self.items.len()
            )));
        }
        if count > array.len() {
            return Err(VlcError::InvalidArg(format!(
                "requested count {count} exceeds input array length {}",
                array.len()
            )));
        }
        if count == 0 {
            return Ok(());
        }
        self.items
            .splice(index..index, array[..count].iter().cloned());
        Ok(())
    }

    /// Moves the item at `index` so that it occupies `target`
    /// (`- (void)moveItemAtIndex:(size_t)index toTarget:(size_t)target`).
    pub fn move_item_at_index_to_target(&mut self, index: usize, target: usize) -> VlcResult<()> {
        let len = self.items.len();
        if index >= len || target >= len {
            return Err(VlcError::InvalidArg(format!(
                "move index ({index}) or target ({target}) out of bounds (len = {len})"
            )));
        }
        if index == target {
            return Ok(());
        }
        let item = self.items.remove(index);
        self.items.insert(target, item);
        Ok(())
    }

    /// Removes all items covered by `range` (`- (void)removeItemsInRange:(NSRange)range`)
    /// and returns the removed items in order.
    pub fn remove_items_in_range(&mut self, range: NsRange) -> VlcResult<Vec<VlcPlayQueueItem>> {
        let checked = range.to_checked_range(self.items.len())?;
        Ok(self.items.drain(checked).collect())
    }

    /// Refreshes/marks updated the item at `index` (`- (void)updateItemAtIndex:(size_t)index`).
    pub fn update_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        let len = self.items.len();
        let item = self.items.get_mut(index).ok_or_else(|| {
            VlcError::NotFound(format!(
                "cannot update play queue index {index} (len = {len})"
            ))
        })?;
        item.mark_updated();
        Ok(())
    }

    /// Replaces the item at `index` with `new_item`
    /// (`- (void)replaceItemAtIndex:(size_t)index withItem:(VLCPlayQueueItem *)newItem`),
    /// returning the replaced item.
    pub fn replace_item_at_index(
        &mut self,
        index: usize,
        new_item: VlcPlayQueueItem,
    ) -> VlcResult<VlcPlayQueueItem> {
        let len = self.items.len();
        let slot = self.items.get_mut(index).ok_or_else(|| {
            VlcError::NotFound(format!(
                "cannot replace play queue index {index} (len = {len})"
            ))
        })?;
        Ok(std::mem::replace(slot, new_item))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_item(id: u64, title: &str) -> VlcPlayQueueItem {
        VlcPlayQueueItem::new(id, title, format!("file:///media/{id}.mkv"))
            .with_duration(vlc_tick_from_sec(id as i64 * 10))
    }

    #[test]
    fn add_lookup_and_drop_items() {
        let ctrl = VlcPlayQueueControllerRef::new(1, "main-play-queue");
        let mut model = VlcPlayQueueModel::with_controller(ctrl.clone());
        assert_eq!(model.play_queue_controller(), Some(&ctrl));
        assert_eq!(model.number_of_play_queue_items(), 0);

        let batch = vec![sample_item(1, "One"), sample_item(2, "Two")];
        model.add_items(&batch);
        assert_eq!(model.number_of_play_queue_items(), 2);
        assert_eq!(model.play_queue_item_at_index(0).unwrap().title, "One");
        assert_eq!(model.play_queue_item_at_index(1).unwrap().title, "Two");
        assert!(matches!(
            model.play_queue_item_at_index(-1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            model.play_queue_item_at_index(2),
            Err(VlcError::NotFound(_))
        ));

        model.drop_existing_data();
        assert_eq!(model.number_of_play_queue_items(), 0);
        assert!(model.play_queue_items().is_empty());
    }

    #[test]
    fn insert_at_index_with_count_and_move() {
        let mut model = VlcPlayQueueModel::new();
        model.add_items(&[sample_item(1, "A"), sample_item(4, "D")]);

        let mid = vec![
            sample_item(2, "B"),
            sample_item(3, "C"),
            sample_item(99, "Ignored"),
        ];
        model.add_items_at_index(&mid, 1, 2).unwrap();
        let titles: Vec<&str> = model
            .play_queue_items()
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert_eq!(titles, vec!["A", "B", "C", "D"]);

        // Move "A" (0) to index 2 -> ["B", "C", "A", "D"]
        model.move_item_at_index_to_target(0, 2).unwrap();
        // Move "D" (3) to index 1 -> ["B", "D", "C", "A"]
        model.move_item_at_index_to_target(3, 1).unwrap();
        let titles: Vec<&str> = model
            .play_queue_items()
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert_eq!(titles, vec!["B", "D", "C", "A"]);

        assert!(model.move_item_at_index_to_target(0, 10).is_err());
        assert!(model.add_items_at_index(&mid, 0, 5).is_err());
    }

    #[test]
    fn remove_range_update_and_replace() {
        let mut model = VlcPlayQueueModel::new();
        model.add_items(&[
            sample_item(1, "Track 1"),
            sample_item(2, "Track 2"),
            sample_item(3, "Track 3"),
            sample_item(4, "Track 4"),
        ]);

        model.update_item_at_index(1).unwrap();
        assert_eq!(model.play_queue_item_at_index(1).unwrap().update_revision, 1);

        let old = model
            .replace_item_at_index(2, sample_item(30, "Track 30"))
            .unwrap();
        assert_eq!(old.title, "Track 3");
        assert_eq!(model.play_queue_item_at_index(2).unwrap().title, "Track 30");

        let removed = model.remove_items_in_range(NsRange::new(1, 2)).unwrap();
        assert_eq!(removed.len(), 2);
        assert_eq!(removed[0].title, "Track 2");
        assert_eq!(removed[1].title, "Track 30");

        let remaining: Vec<&str> = model
            .play_queue_items()
            .iter()
            .map(|i| i.title.as_str())
            .collect();
        assert_eq!(remaining, vec!["Track 1", "Track 4"]);
    }

    #[test]
    fn range_overflow_and_bounds_errors() {
        let mut model = VlcPlayQueueModel::new();
        model.add_items(&[sample_item(1, "Only")]);

        assert!(matches!(
            model.remove_items_in_range(NsRange::new(usize::MAX, 1)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            model.remove_items_in_range(NsRange::new(0, 2)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            model.update_item_at_index(5),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            model.replace_item_at_index(5, sample_item(2, "X")),
            Err(VlcError::NotFound(_))
        ));
    }
}
