//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryItemInternalMediaItemsDataSource.m`
//! (and its public interface in `VLCLibraryItemInternalMediaItemsDataSource.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryItemInternalMediaItemsDataSource.m`
//! - Copyright (C) 2019, 2022 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides a table-view data source that presents the internal `mediaItems` of a
//! represented media library container (such as an album or playlist), tracking
//! asynchronous fetch generations and buffering live media-item playback-state
//! updates while a fetch is in flight so stale fetches are discarded and
//! incoming rows receive up-to-date playback state.

use std::collections::HashMap;
use std::sync::Arc;

use crate::prelude::*;

/// Default row height for internal media items in the macOS library table view
/// (`VLCLibraryInternalMediaItemRowHeight`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT: f64 = 40.0;

/// Sentinel returned by Cocoa APIs when a library item row is not found (`NSNotFound`).
pub const VLC_LIBRARY_ROW_NOT_FOUND: isize = -1;

/// Parent group classification for library table views (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Common interface implemented by media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    /// Unique media library database identifier (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary human-readable display string (`displayString`).
    fn display_string(&self) -> &str;

    /// Child media items contained by this library item (`mediaItems`).
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;

    /// Whether this item represents a playlist container (`VLCMediaLibraryPlaylist`).
    fn is_playlist(&self) -> bool {
        false
    }
}

/// Media item entry stored in the library data source (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
    pub duration_ms: i64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub last_played_tick: VlcTick,
    pub progress: f32,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with default playback state.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            mrl: String::new(),
            duration_ms: 0,
            play_count: 0,
            last_played_date: 0,
            last_played_tick: VLC_TICK_INVALID,
            progress: 0.0,
            meta: VlcMeta::new(),
        }
    }

    /// Updates playback state fields (`playCount`, `lastPlayedDate`, `progress`)
    /// from an updated snapshot of the same media item (`updatePlaybackStateFromMediaItem:`).
    pub fn update_playback_state_from_media_item(&mut self, other: &Self) -> VlcResult<()> {
        if self.library_id != other.library_id {
            return Err(VlcError::InvalidArg(format!(
                "library_id mismatch: expected {}, got {}",
                self.library_id, other.library_id
            )));
        }
        self.play_count = other.play_count;
        self.last_played_date = other.last_played_date;
        self.last_played_tick = other.last_played_tick;
        self.progress = other.progress;
        Ok(())
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        vec![self.clone()]
    }
}

/// Album container item (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            items,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }
}

/// Playlist container item (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
    pub read_only: bool,
}

impl VlcMediaLibraryPlaylist {
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            name: name.into(),
            items,
            read_only: false,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }

    fn is_playlist(&self) -> bool {
        true
    }
}

/// Drag-and-drop pasteboard payload produced by `tableView:pasteboardWriterForRow:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPasteboardItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
}

impl VlcPasteboardItem {
    /// Builds a pasteboard representation for a media library item (`pasteboardItemWithLibraryItem:`).
    pub fn from_media_item(item: &VlcMediaLibraryMediaItem) -> Self {
        Self {
            library_id: item.library_id,
            title: item.title.clone(),
            mrl: item.mrl.clone(),
        }
    }
}

/// Token representing an in-flight media-items fetch initiated by
/// `begin_set_represented_item`.
pub struct PendingFetch {
    generation: u64,
    item: Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>,
}

impl PendingFetch {
    /// Returns the generation identifier for this fetch.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Executes the underlying `media_items()` query for the target item.
    pub fn fetch_media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.item.media_items()
    }
}

#[derive(Debug, Clone)]
struct PendingMediaUpdates {
    generation: u64,
    updates: HashMap<i64, VlcMediaLibraryMediaItem>,
}

/// Data source backing an internal media-items table view
/// (`VLCLibraryItemInternalMediaItemsDataSource`).
pub struct VlcLibraryItemInternalMediaItemsDataSource {
    internal_item: Option<Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>>,
    internal_media_items: Vec<VlcMediaLibraryMediaItem>,
    pending_media_updates: Option<PendingMediaUpdates>,
    next_generation: u64,
}

impl Default for VlcLibraryItemInternalMediaItemsDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryItemInternalMediaItemsDataSource {
    /// Creates a new empty data source (`init`).
    pub fn new() -> Self {
        Self {
            internal_item: None,
            internal_media_items: Vec::new(),
            pending_media_updates: None,
            next_generation: 1,
        }
    }

    /// Returns whether a background fetch is currently active.
    pub fn has_pending_fetch(&self) -> bool {
        self.pending_media_updates.is_some()
    }

    /// Handles a `VLCLibraryModelMediaItemUpdated` notification (`mediaItemUpdated:`).
    ///
    /// Buffers the updated item in `pending_media_updates` (when a fetch is in flight)
    /// and updates any matching currently displayed item in `internal_media_items`.
    pub fn media_item_updated(&mut self, media_item: &VlcMediaLibraryMediaItem) {
        if let Some(pending) = self.pending_media_updates.as_mut() {
            pending
                .updates
                .insert(media_item.library_id, media_item.clone());
        }

        for item in &mut self.internal_media_items {
            if item.library_id == media_item.library_id {
                let _ = item.update_playback_state_from_media_item(media_item);
            }
        }
    }

    /// Returns the currently represented library item (`representedItem`).
    pub fn represented_item(&self) -> Option<&Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>> {
        self.internal_item.as_ref()
    }

    /// Returns the current slice of displayed internal media items.
    pub fn internal_media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.internal_media_items
    }

    /// Sets or clears the represented item synchronously (`setRepresentedItem:`).
    pub fn set_represented_item(
        &mut self,
        represented_item: Option<Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>>,
    ) {
        match represented_item {
            None => {
                self.pending_media_updates = None;
                self.internal_item = None;
                self.internal_media_items.clear();
            }
            Some(item) => {
                self.set_represented_item_with_completion::<fn()>(item, None);
            }
        }
    }

    /// Begins a fetch for `item`, recording a fresh pending-updates map, fetching
    /// items, applying buffered updates, publishing state, and invoking `completion_handler`
    /// (`setRepresentedItem:withCompletion:`).
    pub fn set_represented_item_with_completion<F>(
        &mut self,
        item: Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>,
        completion_handler: Option<F>,
    ) where
        F: FnOnce(),
    {
        if let Some(fetch) = self.begin_set_represented_item(Some(item)) {
            let media_items = fetch.fetch_media_items();
            if self.complete_fetch(fetch, media_items) {
                if let Some(handler) = completion_handler {
                    handler();
                }
            }
        }
    }

    /// Starts an asynchronous fetch transition (`begin_set_represented_item`).
    ///
    /// Passing `None` clears the represented item, any pending fetch, and displayed rows.
    /// Passing `Some(item)` replaces any prior `pending_media_updates` map with a new
    /// generation so stale fetch completions are discarded.
    pub fn begin_set_represented_item(
        &mut self,
        item: Option<Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>>,
    ) -> Option<PendingFetch> {
        let Some(item) = item else {
            self.pending_media_updates = None;
            self.internal_item = None;
            self.internal_media_items.clear();
            return None;
        };

        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        self.pending_media_updates = Some(PendingMediaUpdates {
            generation,
            updates: HashMap::new(),
        });

        Some(PendingFetch { generation, item })
    }

    /// Publishes a previously started fetch if its generation is still current.
    ///
    /// Returns `true` if the fetch was active and committed, or `false` if it was
    /// superseded by a newer fetch or cleared.
    pub fn complete_fetch(
        &mut self,
        fetch: PendingFetch,
        mut media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> bool {
        let is_current = self
            .pending_media_updates
            .as_ref()
            .is_some_and(|pending| pending.generation == fetch.generation);
        if !is_current {
            return false;
        }

        let updates = self
            .pending_media_updates
            .take()
            .map(|pending| pending.updates)
            .unwrap_or_default();

        for media_item in &mut media_items {
            if let Some(update) = updates.get(&media_item.library_id) {
                let _ = media_item.update_playback_state_from_media_item(update);
            }
        }

        self.internal_item = Some(fetch.item);
        self.internal_media_items = media_items;
        true
    }

    /// Returns the number of rows in the table view (`numberOfRowsInTableView:`).
    pub fn number_of_rows(&self) -> usize {
        if self.internal_item.is_none() {
            0
        } else {
            self.internal_media_items.len()
        }
    }

    /// Returns a pasteboard writer payload for `row`, if valid (`tableView:pasteboardWriterForRow:`).
    pub fn pasteboard_writer_for_row(&self, row: isize) -> Option<VlcPasteboardItem> {
        self.library_item_at_row(row)
            .map(VlcPasteboardItem::from_media_item)
    }

    /// Returns the media item at `row`, or `None` if `row` is negative or out of bounds
    /// (`libraryItemAtRow:forTableView:`).
    pub fn library_item_at_row(&self, row: isize) -> Option<&VlcMediaLibraryMediaItem> {
        if row < 0 {
            return None;
        }
        self.internal_media_items.get(row as usize)
    }

    /// Finds the row index matching `library_item.library_id()` (`rowForLibraryItem:`).
    ///
    /// Returns `None` if `library_item` is `None` or not present in `internal_media_items`.
    pub fn row_for_library_item(
        &self,
        library_item: Option<&dyn VlcMediaLibraryItemProtocol>,
    ) -> Option<usize> {
        let target_id = library_item?.library_id();
        self.internal_media_items
            .iter()
            .position(|item| item.library_id == target_id)
    }

    /// Returns `VLC_LIBRARY_ROW_NOT_FOUND` (`-1`) when not found, matching Objective-C `NSInteger`
    /// semantics for `rowForLibraryItem:`.
    pub fn row_index_for_library_item(
        &self,
        library_item: Option<&dyn VlcMediaLibraryItemProtocol>,
    ) -> isize {
        self.row_for_library_item(library_item)
            .and_then(|idx| isize::try_from(idx).ok())
            .unwrap_or(VLC_LIBRARY_ROW_NOT_FOUND)
    }

    /// Returns the parent group type of the current represented item (`currentParentType`).
    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        if self
            .internal_item
            .as_ref()
            .is_some_and(|item| item.is_playlist())
        {
            VlcMediaLibraryParentGroupType::Playlist
        } else {
            VlcMediaLibraryParentGroupType::Album
        }
    }

    /// Returns the parent item when the represented item is a playlist (`parentItemForTableView:`).
    pub fn parent_item(&self) -> Option<&Arc<dyn VlcMediaLibraryItemProtocol + Send + Sync>> {
        self.internal_item
            .as_ref()
            .filter(|item| item.is_playlist())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_track(id: i64, title: &str) -> VlcMediaLibraryMediaItem {
        let mut item = VlcMediaLibraryMediaItem::new(id, title);
        item.mrl = format!("file:///music/{id}.flac");
        item.duration_ms = 180_000;
        item
    }

    #[test]
    fn row_height_and_empty_state_match_upstream() {
        assert_eq!(VLC_LIBRARY_INTERNAL_MEDIA_ITEM_ROW_HEIGHT, 40.0);

        let ds = VlcLibraryItemInternalMediaItemsDataSource::new();
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds.represented_item().is_none());
        assert!(ds.library_item_at_row(-1).is_none());
        assert!(ds.library_item_at_row(0).is_none());
        assert!(ds.pasteboard_writer_for_row(0).is_none());
        assert_eq!(ds.row_for_library_item(None), None);
        assert_eq!(ds.row_index_for_library_item(None), VLC_LIBRARY_ROW_NOT_FOUND);
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert!(ds.parent_item().is_none());
    }

    #[test]
    fn set_represented_album_and_playlist_parent_behavior() {
        let mut ds = VlcLibraryItemInternalMediaItemsDataSource::new();
        let track1 = make_track(101, "Track One");
        let track2 = make_track(102, "Track Two");

        let album = Arc::new(VlcMediaLibraryAlbum::new(
            10,
            "Sample Album",
            vec![track1.clone(), track2.clone()],
        ));
        let mut completed = false;
        ds.set_represented_item_with_completion(album, Some(|| completed = true));
        assert!(completed);
        assert_eq!(ds.number_of_rows(), 2);
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert!(ds.parent_item().is_none());
        assert_eq!(ds.row_for_library_item(Some(&track2)), Some(1));
        assert_eq!(
            ds.pasteboard_writer_for_row(0),
            Some(VlcPasteboardItem {
                library_id: 101,
                title: "Track One".to_string(),
                mrl: "file:///music/101.flac".to_string(),
            })
        );

        let playlist = Arc::new(VlcMediaLibraryPlaylist::new(
            20,
            "Favorites",
            vec![track2.clone()],
        ));
        ds.set_represented_item(Some(playlist));
        assert_eq!(ds.number_of_rows(), 1);
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::Playlist
        );
        assert_eq!(ds.parent_item().map(|p| p.library_id()), Some(20));

        ds.set_represented_item(None);
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds.represented_item().is_none());
        assert!(ds.internal_media_items().is_empty());
    }

    #[test]
    fn pending_updates_apply_to_incoming_fetch_and_discard_stale_fetch() {
        let mut ds = VlcLibraryItemInternalMediaItemsDataSource::new();
        let album1 = Arc::new(VlcMediaLibraryAlbum::new(
            1,
            "First Album",
            vec![make_track(50, "Old Track")],
        ));
        let album2 = Arc::new(VlcMediaLibraryAlbum::new(
            2,
            "Second Album",
            vec![make_track(60, "New Track")],
        ));

        let stale_fetch = ds.begin_set_represented_item(Some(album1)).unwrap();
        let active_fetch = ds.begin_set_represented_item(Some(album2)).unwrap();
        assert!(ds.has_pending_fetch());

        // Simulate a media item update arriving while the second fetch is in flight.
        let mut updated_track = make_track(60, "New Track");
        updated_track.play_count = 3;
        updated_track.last_played_date = 1_700_000_000;
        updated_track.last_played_tick = vlc_tick_from_sec(42);
        updated_track.progress = 0.75;
        ds.media_item_updated(&updated_track);

        // Stale fetch completion must be discarded.
        let stale_items = stale_fetch.fetch_media_items();
        assert!(!ds.complete_fetch(stale_fetch, stale_items));
        assert!(ds.represented_item().is_none());

        // Active fetch commits and inherits the buffered playback update.
        let active_items = active_fetch.fetch_media_items();
        assert!(ds.complete_fetch(active_fetch, active_items));
        assert!(!ds.has_pending_fetch());
        assert_eq!(ds.represented_item().map(|p| p.library_id()), Some(2));
        let committed = ds.library_item_at_row(0).unwrap();
        assert_eq!(committed.play_count, 3);
        assert_eq!(committed.last_played_date, 1_700_000_000);
        assert_eq!(committed.last_played_tick, vlc_tick_from_sec(42));
        assert!((committed.progress - 0.75).abs() < f32::EPSILON);

        // Subsequent live notification updates displayed rows directly.
        updated_track.play_count = 4;
        updated_track.progress = 1.0;
        ds.media_item_updated(&updated_track);
        let after_live_update = ds.library_item_at_row(0).unwrap();
        assert_eq!(after_live_update.play_count, 4);
        assert!((after_live_update.progress - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn clearing_represented_item_cancels_in_flight_fetch() {
        let mut ds = VlcLibraryItemInternalMediaItemsDataSource::new();
        let album = Arc::new(VlcMediaLibraryAlbum::new(
            7,
            "Canceled Album",
            vec![make_track(77, "Track 77")],
        ));
        let fetch = ds.begin_set_represented_item(Some(album)).unwrap();
        ds.set_represented_item(None);
        assert!(!ds.has_pending_fetch());

        let items = fetch.fetch_media_items();
        assert!(!ds.complete_fetch(fetch, items));
        assert_eq!(ds.number_of_rows(), 0);
    }
}
