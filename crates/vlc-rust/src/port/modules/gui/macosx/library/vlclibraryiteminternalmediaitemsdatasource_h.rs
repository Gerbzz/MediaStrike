//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryItemInternalMediaItemsDataSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryItemInternalMediaItemsDataSource.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Declares the macOS library internal media items table data source interface,
//! its standard row height constant (`VLCLibraryInternalMediaItemRowHeight`),
//! and the `representedItem` / `setRepresentedItem:withCompletion:` contract.

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard row height (in points) for internal media item rows
/// (`VLCLibraryInternalMediaItemRowHeight`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 40.0;

/// Upstream C/Objective-C symbol alias for [`VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryInternalMediaItemRowHeight: f64 =
    VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT;

/// Parent group category for library table data sources
/// (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    Audio,
    Video,
}

/// Representation of a media item owned by a parent library item
/// (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub last_played_date: VlcTick,
    pub progress: f32,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with default playback state.
    pub fn new(library_id: i64, title: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration,
            play_count: 0,
            last_played_date: VLC_TICK_INVALID,
            progress: 0.0,
            meta: VlcMeta::new(),
        }
    }

    /// Synchronizes playback state fields from an updated media item snapshot
    /// (`updatePlaybackStateFromMediaItem:`).
    pub fn update_playback_state_from(&mut self, other: &Self) {
        if self.library_id != other.library_id {
            return;
        }
        self.play_count = other.play_count;
        self.last_played_date = other.last_played_date;
        self.progress = other.progress;
    }
}

/// Protocol contract for media library container/item objects
/// (`@protocol VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    /// Unique persistent identifier in the media library (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary human-readable label (`displayString`).
    fn display_string(&self) -> &str;

    /// Parent group classification for table presentation.
    fn parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Child media items contained by this library item (`mediaItems`).
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;
}

/// Table view data source protocol (`@protocol VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource {
    /// Current parent group category (`currentParentType`).
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Number of rows currently exposed to the table view (`numberOfRowsInTableView:`).
    fn number_of_rows(&self) -> usize;

    /// Returns the row index matching a given library item ID (`rowForLibraryItem:`).
    fn row_for_library_id(&self, library_id: i64) -> Option<usize>;

    /// Returns the media item at `row`, or `None` if out of bounds (`libraryItemAtRow:forTableView:`).
    fn media_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem>;

    /// Returns the parent library item when applicable (e.g. playlists) (`parentItemForTableView:`).
    fn parent_item(&self) -> Option<&dyn VlcMediaLibraryItemProtocol>;
}

/// Data source managing the internal media items of a represented library item
/// (`@interface VLCLibraryItemInternalMediaItemsDataSource`).
#[derive(Default)]
pub struct VlcLibraryItemInternalMediaItemsDataSource {
    internal_item: Option<Box<dyn VlcMediaLibraryItemProtocol>>,
    internal_media_items: Vec<VlcMediaLibraryMediaItem>,
    pending_media_updates: Option<HashMap<i64, VlcMediaLibraryMediaItem>>,
    fetch_generation: u64,
}

impl VlcLibraryItemInternalMediaItemsDataSource {
    /// Creates an empty data source with no represented item.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently represented library item (`representedItem`).
    pub fn represented_item(&self) -> Option<&dyn VlcMediaLibraryItemProtocol> {
        self.internal_item.as_deref()
    }

    /// Returns a slice of the currently loaded internal media items.
    pub fn internal_media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.internal_media_items
    }

    /// Clears the represented item and all cached/pending media items
    /// (`setRepresentedItem:nil`).
    pub fn clear_represented_item(&mut self) {
        self.fetch_generation = self.fetch_generation.wrapping_add(1);
        self.pending_media_updates = None;
        self.internal_item = None;
        self.internal_media_items.clear();
    }

    /// Sets or clears the represented item synchronously (`setRepresentedItem:`).
    pub fn set_represented_item(&mut self, item: Option<Box<dyn VlcMediaLibraryItemProtocol>>) {
        match item {
            None => self.clear_represented_item(),
            Some(item) => {
                let no_completion: Option<fn()> = None;
                self.set_represented_item_with_completion(item, no_completion);
            }
        }
    }

    /// Sets the represented item, loads its media items, applies any pending
    /// playback updates, and invokes the optional completion callback
    /// (`setRepresentedItem:withCompletion:`).
    pub fn set_represented_item_with_completion<F>(
        &mut self,
        item: Box<dyn VlcMediaLibraryItemProtocol>,
        completion_handler: Option<F>,
    ) where
        F: FnOnce(),
    {
        let generation = self.begin_represented_item_fetch();
        let media_items = item.media_items();
        let _ = self.complete_represented_item_fetch(
            generation,
            item,
            media_items,
            completion_handler,
        );
    }

    /// Begins an asynchronous fetch cycle, resetting the pending update buffer
    /// and returning a monotonic generation token to detect superseded fetches.
    pub fn begin_represented_item_fetch(&mut self) -> u64 {
        self.fetch_generation = self.fetch_generation.wrapping_add(1);
        self.pending_media_updates = Some(HashMap::new());
        self.fetch_generation
    }

    /// Completes a previously started fetch cycle if `generation` matches the
    /// active fetch. Returns `true` if committed, or `false` if superseded/cleared.
    pub fn complete_represented_item_fetch<F>(
        &mut self,
        generation: u64,
        item: Box<dyn VlcMediaLibraryItemProtocol>,
        mut media_items: Vec<VlcMediaLibraryMediaItem>,
        completion_handler: Option<F>,
    ) -> bool
    where
        F: FnOnce(),
    {
        if generation != self.fetch_generation || self.pending_media_updates.is_none() {
            return false;
        }

        if let Some(updates) = self.pending_media_updates.take() {
            for media_item in &mut media_items {
                if let Some(update) = updates.get(&media_item.library_id) {
                    media_item.update_playback_state_from(update);
                }
            }
        }

        self.internal_item = Some(item);
        self.internal_media_items = media_items;

        if let Some(cb) = completion_handler {
            cb();
        }
        true
    }

    /// Handles a media item update notification (`mediaItemUpdated:`), buffering
    /// updates during an active fetch and updating any currently displayed rows.
    pub fn notify_media_item_updated(&mut self, updated: VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_updates.as_mut() {
            pending.insert(updated.library_id, updated.clone());
        }
        for existing in &mut self.internal_media_items {
            if existing.library_id == updated.library_id {
                existing.update_playback_state_from(&updated);
            }
        }
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryItemInternalMediaItemsDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        match self.internal_item.as_deref() {
            Some(item) if item.parent_type() == VlcMediaLibraryParentGroupType::Playlist => {
                VlcMediaLibraryParentGroupType::Playlist
            }
            _ => VlcMediaLibraryParentGroupType::Album,
        }
    }

    fn number_of_rows(&self) -> usize {
        if self.internal_item.is_none() {
            0
        } else {
            self.internal_media_items.len()
        }
    }

    fn row_for_library_id(&self, library_id: i64) -> Option<usize> {
        self.internal_media_items
            .iter()
            .position(|item| item.library_id == library_id)
    }

    fn media_item_at_row(&self, row: usize) -> Option<&VlcMediaLibraryMediaItem> {
        self.internal_media_items.get(row)
    }

    fn parent_item(&self) -> Option<&dyn VlcMediaLibraryItemProtocol> {
        match self.internal_item.as_deref() {
            Some(item) if item.parent_type() == VlcMediaLibraryParentGroupType::Playlist => {
                Some(item)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct MockLibraryItem {
        id: i64,
        name: String,
        kind: VlcMediaLibraryParentGroupType,
        tracks: Vec<VlcMediaLibraryMediaItem>,
    }

    impl VlcMediaLibraryItemProtocol for MockLibraryItem {
        fn library_id(&self) -> i64 {
            self.id
        }

        fn display_string(&self) -> &str {
            &self.name
        }

        fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
            self.kind
        }

        fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
            self.tracks.clone()
        }
    }

    #[test]
    fn row_height_constant_matches_upstream() {
        assert_eq!(VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT, 40.0);
        assert_eq!(VLCLibraryInternalMediaItemRowHeight, 40.0);
    }

    #[test]
    fn set_and_clear_represented_item_with_completion() {
        let mut ds = VlcLibraryItemInternalMediaItemsDataSource::new();
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds.represented_item().is_none());

        let item = MockLibraryItem {
            id: 10,
            name: "Playlist One".to_string(),
            kind: VlcMediaLibraryParentGroupType::Playlist,
            tracks: vec![
                VlcMediaLibraryMediaItem::new(101, "Track A", vlc_tick_from_sec(180)),
                VlcMediaLibraryMediaItem::new(102, "Track B", vlc_tick_from_sec(240)),
            ],
        };

        let mut completed = false;
        ds.set_represented_item_with_completion(
            Box::new(item),
            Some(|| {
                completed = true;
            }),
        );

        assert!(completed);
        assert_eq!(ds.number_of_rows(), 2);
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Playlist);
        assert_eq!(ds.parent_item().map(|p| p.library_id()), Some(10));
        assert_eq!(ds.row_for_library_id(102), Some(1));
        assert_eq!(
            ds.media_item_at_row(0).map(|m| m.title.as_str()),
            Some("Track A")
        );
        assert!(ds.media_item_at_row(5).is_none());

        ds.set_represented_item(None);
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds.represented_item().is_none());
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert!(ds.parent_item().is_none());
    }

    #[test]
    fn stale_fetch_discarded_and_pending_updates_merged() {
        let mut ds = VlcLibraryItemInternalMediaItemsDataSource::new();

        let gen1 = ds.begin_represented_item_fetch();
        let gen2 = ds.begin_represented_item_fetch();

        let mut updated = VlcMediaLibraryMediaItem::new(201, "Track X", vlc_tick_from_sec(90));
        updated.play_count = 3;
        updated.progress = 0.75;
        ds.notify_media_item_updated(updated);

        let stale_item = Box::new(MockLibraryItem {
            id: 1,
            name: "Stale Album".to_string(),
            kind: VlcMediaLibraryParentGroupType::Album,
            tracks: vec![VlcMediaLibraryMediaItem::new(
                999,
                "Old Track",
                vlc_tick_from_sec(60),
            )],
        });
        let stale_committed = ds.complete_represented_item_fetch::<fn()>(
            gen1,
            stale_item,
            vec![VlcMediaLibraryMediaItem::new(
                999,
                "Old Track",
                vlc_tick_from_sec(60),
            )],
            None,
        );
        assert!(!stale_committed);
        assert_eq!(ds.number_of_rows(), 0);

        let fresh_tracks = vec![VlcMediaLibraryMediaItem::new(
            201,
            "Track X",
            vlc_tick_from_sec(90),
        )];
        let fresh_item = Box::new(MockLibraryItem {
            id: 2,
            name: "Fresh Album".to_string(),
            kind: VlcMediaLibraryParentGroupType::Album,
            tracks: fresh_tracks.clone(),
        });
        let fresh_committed =
            ds.complete_represented_item_fetch::<fn()>(gen2, fresh_item, fresh_tracks, None);
        assert!(fresh_committed);
        assert_eq!(ds.number_of_rows(), 1);
        let row0 = ds.media_item_at_row(0).expect("row 0 must exist");
        assert_eq!(row0.play_count, 3);
        assert_eq!(row0.progress, 0.75);
        assert!(ds.parent_item().is_none());
    }
}
