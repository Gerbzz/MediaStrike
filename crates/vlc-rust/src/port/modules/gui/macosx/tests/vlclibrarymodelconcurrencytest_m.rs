//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryModelConcurrencyTest.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! Models cache generation ordering, superseded query/write rejection,
//! owning-queue serialization barriers, recently-added typed caches,
//! overlap reconciliation, and notification publication guarantees.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Maximum number of entries cached in each typed recently-added list.
pub const RECENTLY_ADDED_LIMIT: usize = 20;

/// Notification emitted when all model caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
/// Notification emitted when a media item thumbnail finishes generating.
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED: &str =
    "VLCLibraryModelMediaItemThumbnailGenerated";

/// Notification emitted when the audio media list is reset.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str = "VLCLibraryModelAudioMediaListReset";
/// Notification emitted when an audio media item is updated.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelAudioMediaItemUpdated";
/// Notification emitted when an audio media item is deleted.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelAudioMediaItemDeleted";

/// Notification emitted when the video media list is reset.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
/// Notification emitted when a video media item is updated.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";
/// Notification emitted when a video media item is deleted.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelVideoMediaItemDeleted";

/// Notification emitted when the artist list is reset.
pub const VLC_LIBRARY_MODEL_ARTIST_LIST_RESET: &str = "VLCLibraryModelArtistListReset";
/// Notification emitted when an artist item is updated.
pub const VLC_LIBRARY_MODEL_ARTIST_ITEM_UPDATED: &str = "VLCLibraryModelArtistItemUpdated";
/// Notification emitted when an artist item is deleted.
pub const VLC_LIBRARY_MODEL_ARTIST_ITEM_DELETED: &str = "VLCLibraryModelArtistItemDeleted";

/// Notification emitted when the album list is reset.
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
/// Notification emitted when an album item is updated.
pub const VLC_LIBRARY_MODEL_ALBUM_ITEM_UPDATED: &str = "VLCLibraryModelAlbumItemUpdated";
/// Notification emitted when an album item is deleted.
pub const VLC_LIBRARY_MODEL_ALBUM_ITEM_DELETED: &str = "VLCLibraryModelAlbumItemDeleted";

/// Notification emitted when the genre list is reset.
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str = "VLCLibraryModelGenreListReset";
/// Notification emitted when a genre item is updated.
pub const VLC_LIBRARY_MODEL_GENRE_ITEM_UPDATED: &str = "VLCLibraryModelGenreItemUpdated";
/// Notification emitted when a genre item is deleted.
pub const VLC_LIBRARY_MODEL_GENRE_ITEM_DELETED: &str = "VLCLibraryModelGenreItemDeleted";

/// Notification emitted when the show list is reset.
pub const VLC_LIBRARY_MODEL_SHOW_LIST_RESET: &str = "VLCLibraryModelShowListReset";
/// Notification emitted when a show item is updated.
pub const VLC_LIBRARY_MODEL_SHOW_ITEM_UPDATED: &str = "VLCLibraryModelShowItemUpdated";
/// Notification emitted when a show item is deleted.
pub const VLC_LIBRARY_MODEL_SHOW_ITEM_DELETED: &str = "VLCLibraryModelShowItemDeleted";

/// Notification emitted when the movie list is reset.
pub const VLC_LIBRARY_MODEL_MOVIE_LIST_RESET: &str = "VLCLibraryModelMovieListReset";
/// Notification emitted when a movie item is updated.
pub const VLC_LIBRARY_MODEL_MOVIE_ITEM_UPDATED: &str = "VLCLibraryModelMovieItemUpdated";
/// Notification emitted when a movie item is deleted.
pub const VLC_LIBRARY_MODEL_MOVIE_ITEM_DELETED: &str = "VLCLibraryModelMovieItemDeleted";

/// Notification emitted when the recent audio media list is reset.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";
/// Notification emitted when a recent audio media item is updated.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentAudioMediaItemUpdated";
/// Notification emitted when a recent audio media item is deleted.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";

/// Notification emitted when the recent video/mixed media list is reset.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";
/// Notification emitted when a recent media item is updated.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentsMediaItemUpdated";
/// Notification emitted when a recent media item is deleted.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";

/// Notification emitted when the recently added video media list is reset.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";
/// Notification emitted when a recently added video item is updated.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaItemUpdated";
/// Notification emitted when a recently added video item is deleted.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaItemDeleted";

/// Notification emitted when the recently added audio media list is reset.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";
/// Notification emitted when a recently added audio item is updated.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaItemUpdated";
/// Notification emitted when a recently added audio item is deleted.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaItemDeleted";

/// Action that supersedes an in-flight cache query or queued cache write (`VLCLibraryModelSupersedingAction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryModelSupersedingAction {
    Reset,
    Filter,
    Sort,
    Drop,
}

/// Overlapping mutation kind delivered while a full refresh is paused (`VLCLibraryModelOverlapChange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryModelOverlapChange {
    NoChange,
    Update,
    Deletion,
    PendingItemDeletion,
}

/// Cache slot under test (`VLCLibraryModelTestCacheKind`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryModelTestCacheKind {
    Audio,
    Video,
    Artist,
    Album,
    Genre,
    Show,
    Movie,
    RecentAudio,
    RecentVideo,
    RecentlyAddedVideo,
    RecentlyAddedAudio,
}

impl VlcLibraryModelTestCacheKind {
    /// Returns `[reset, update, deletion]` notification names for this cache kind.
    pub const fn change_notifications(self) -> [&'static str; 3] {
        match self {
            Self::Audio => [
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
            ],
            Self::Video => [
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            ],
            Self::Artist => [
                VLC_LIBRARY_MODEL_ARTIST_LIST_RESET,
                VLC_LIBRARY_MODEL_ARTIST_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_ARTIST_ITEM_DELETED,
            ],
            Self::Album => [
                VLC_LIBRARY_MODEL_ALBUM_LIST_RESET,
                VLC_LIBRARY_MODEL_ALBUM_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_ALBUM_ITEM_DELETED,
            ],
            Self::Genre => [
                VLC_LIBRARY_MODEL_GENRE_LIST_RESET,
                VLC_LIBRARY_MODEL_GENRE_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_GENRE_ITEM_DELETED,
            ],
            Self::Show => [
                VLC_LIBRARY_MODEL_SHOW_LIST_RESET,
                VLC_LIBRARY_MODEL_SHOW_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_SHOW_ITEM_DELETED,
            ],
            Self::Movie => [
                VLC_LIBRARY_MODEL_MOVIE_LIST_RESET,
                VLC_LIBRARY_MODEL_MOVIE_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_MOVIE_ITEM_DELETED,
            ],
            Self::RecentAudio => [
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
            ],
            Self::RecentVideo => [
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
            ],
            Self::RecentlyAddedVideo => [
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_ITEM_DELETED,
            ],
            Self::RecentlyAddedAudio => [
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_ITEM_DELETED,
            ],
        }
    }

    /// Returns true if this cache kind belongs to typed recently-added media.
    pub const fn is_recently_added(self) -> bool {
        matches!(self, Self::RecentlyAddedVideo | Self::RecentlyAddedAudio)
    }
}

/// Media library sorting criteria (`enum vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    #[default]
    Alpha,
    Duration,
    ReleaseDate,
    Artist,
    TrackNumber,
    InsertionDate,
}

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Parent group type (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    RecentlyAddedVideos,
    RecentlyAddedAudios,
}

/// Media library event types (`enum vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    ArtistUpdated,
    ArtistDeleted,
    AlbumUpdated,
    AlbumDeleted,
    GenreUpdated,
    GenreDeleted,
    ShowUpdated,
    ShowDeleted,
}

/// Persisted/cached item snapshot representing `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub cache_kind: VlcLibraryModelTestCacheKind,
    pub media_type: VlcMlMediaType,
    pub display_string: String,
    pub artist_name: String,
    pub summary: String,
    pub labels: Vec<String>,
    pub favorited: bool,
    pub played: bool,
    pub present: bool,
    pub duration: i64,
    pub year: u32,
    pub track_count: u32,
    pub insertion_date: VlcTick,
    pub last_played_date: VlcTick,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
}

impl VlcMediaLibraryItem {
    /// Creates a new item with sensible defaults for concurrency tests.
    pub fn new(
        library_id: i64,
        cache_kind: VlcLibraryModelTestCacheKind,
        media_type: VlcMlMediaType,
        display_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            cache_kind,
            media_type,
            display_string: display_string.into(),
            artist_name: "Artist Default".to_owned(),
            summary: String::new(),
            labels: Vec::new(),
            favorited: false,
            played: false,
            present: true,
            duration: 180_000,
            year: 2020,
            track_count: 10,
            insertion_date: vlc_tick_from_sec(1_000 + library_id),
            last_played_date: VLC_TICK_INVALID,
            artist_id: 1,
            album_id: 1,
            genre_id: 1,
        }
    }

    fn matches_filter(&self, filter: &str) -> bool {
        if filter.is_empty() {
            return true;
        }
        let needle = filter.to_ascii_lowercase();
        self.display_string.to_ascii_lowercase().contains(&needle)
            || self.artist_name.to_ascii_lowercase().contains(&needle)
            || self
                .labels
                .iter()
                .any(|l| l.to_ascii_lowercase().contains(&needle))
    }
}

/// Target object attached to a published notification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NotificationObject {
    Model,
    Item(VlcMediaLibraryItem),
}

/// Recorded model or item notification delivered on the main thread.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryNotification {
    pub name: &'static str,
    pub object: NotificationObject,
    pub on_main_thread: bool,
}

/// In-memory persisted media library backing store (`VLCLibraryDataTypesIntegration`).
#[derive(Debug, Clone, Default)]
pub struct VlcMediaLibraryStore {
    items: HashMap<i64, VlcMediaLibraryItem>,
    next_id: i64,
}

impl VlcMediaLibraryStore {
    /// Creates an empty backing store.
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            next_id: 1,
        }
    }

    /// Inserts or replaces an item in the backing store.
    pub fn insert(&mut self, item: VlcMediaLibraryItem) {
        if item.library_id >= self.next_id {
            self.next_id = item.library_id.saturating_add(1);
        }
        self.items.insert(item.library_id, item);
    }

    /// Creates and stores a new scanned media item, returning its `library_id`.
    pub fn create_scanned_media(
        &mut self,
        name: impl Into<String>,
        media_type: VlcMlMediaType,
        cache_kind: VlcLibraryModelTestCacheKind,
    ) -> i64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let item = VlcMediaLibraryItem::new(id, cache_kind, media_type, name);
        self.items.insert(id, item);
        id
    }

    /// Looks up an item by `library_id`.
    pub fn get(&self, library_id: i64) -> Option<&VlcMediaLibraryItem> {
        self.items.get(&library_id)
    }

    /// Mutably looks up an item by `library_id`.
    pub fn get_mut(&mut self, library_id: i64) -> Option<&mut VlcMediaLibraryItem> {
        self.items.get_mut(&library_id)
    }

    /// Deletes an item by `library_id`, returning true if it existed.
    pub fn delete(&mut self, library_id: i64) -> bool {
        self.items.remove(&library_id).is_some()
    }

    /// Sets favorite status on a persisted item.
    pub fn set_favorite(&mut self, library_id: i64, favorite: bool) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(&library_id)
            .ok_or_else(|| VlcError::NotFound(format!("library item {library_id}")))?;
        item.favorited = favorite;
        Ok(())
    }

    /// Sets played status on a persisted item.
    pub fn set_played(&mut self, library_id: i64, played: bool) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(&library_id)
            .ok_or_else(|| VlcError::NotFound(format!("library item {library_id}")))?;
        item.played = played;
        Ok(())
    }

    /// Adds a label to a persisted media item.
    pub fn add_label(&mut self, library_id: i64, label: &str) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(&library_id)
            .ok_or_else(|| VlcError::NotFound(format!("library item {library_id}")))?;
        if !item.labels.iter().any(|existing| existing == label) {
            item.labels.push(label.to_owned());
        }
        Ok(())
    }

    /// Removes a label from a persisted media item.
    pub fn remove_label(&mut self, library_id: i64, label: &str) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(&library_id)
            .ok_or_else(|| VlcError::NotFound(format!("library item {library_id}")))?;
        let before = item.labels.len();
        item.labels.retain(|existing| existing != label);
        if item.labels.len() == before {
            return Err(VlcError::NotFound(format!("label {label}")));
        }
        Ok(())
    }

    /// Queries items for `cache_kind` using the active `filter` and `sorting`.
    pub fn query_items(
        &self,
        cache_kind: VlcLibraryModelTestCacheKind,
        filter: &str,
        sorting: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryItem> {
        let mut results: Vec<VlcMediaLibraryItem> = self
            .items
            .values()
            .filter(|item| item.present && item.matches_filter(filter))
            .filter(|item| match cache_kind {
                VlcLibraryModelTestCacheKind::Audio => {
                    item.cache_kind == VlcLibraryModelTestCacheKind::Audio
                        || (item.media_type == VlcMlMediaType::Audio
                            && item.cache_kind == VlcLibraryModelTestCacheKind::RecentlyAddedAudio)
                }
                VlcLibraryModelTestCacheKind::Video => {
                    item.cache_kind == VlcLibraryModelTestCacheKind::Video
                        || (item.media_type == VlcMlMediaType::Video
                            && item.cache_kind == VlcLibraryModelTestCacheKind::RecentlyAddedVideo)
                }
                VlcLibraryModelTestCacheKind::RecentlyAddedVideo => {
                    item.media_type == VlcMlMediaType::Video
                }
                VlcLibraryModelTestCacheKind::RecentlyAddedAudio => {
                    item.media_type == VlcMlMediaType::Audio
                }
                VlcLibraryModelTestCacheKind::RecentAudio => {
                    item.media_type == VlcMlMediaType::Audio
                        && (item.played
                            || item.cache_kind == VlcLibraryModelTestCacheKind::RecentAudio)
                }
                VlcLibraryModelTestCacheKind::RecentVideo => {
                    item.media_type == VlcMlMediaType::Video
                        && (item.played
                            || item.cache_kind == VlcLibraryModelTestCacheKind::RecentVideo)
                }
                other => item.cache_kind == other,
            })
            .cloned()
            .collect();

        if cache_kind.is_recently_added() {
            results.sort_by(|a, b| {
                b.insertion_date
                    .cmp(&a.insertion_date)
                    .then_with(|| a.library_id.cmp(&b.library_id))
            });
            results.truncate(RECENTLY_ADDED_LIMIT);
            return results;
        }

        fn cmp_nocase(a: &str, b: &str) -> std::cmp::Ordering {
            a.bytes()
                .map(|byte| byte.to_ascii_lowercase())
                .cmp(b.bytes().map(|byte| byte.to_ascii_lowercase()))
                .then_with(|| a.cmp(b))
        }

        results.sort_by(|a, b| {
            let ord = match sorting {
                VlcMlSortingCriteria::Alpha => cmp_nocase(&a.display_string, &b.display_string)
                    .then_with(|| cmp_nocase(&a.artist_name, &b.artist_name)),
                VlcMlSortingCriteria::Duration => a
                    .duration
                    .cmp(&b.duration)
                    .then_with(|| cmp_nocase(&a.display_string, &b.display_string)),
                VlcMlSortingCriteria::ReleaseDate => a
                    .year
                    .cmp(&b.year)
                    .then_with(|| cmp_nocase(&a.display_string, &b.display_string)),
                VlcMlSortingCriteria::Artist => cmp_nocase(&a.artist_name, &b.artist_name)
                    .then_with(|| cmp_nocase(&a.display_string, &b.display_string)),
                VlcMlSortingCriteria::TrackNumber => a
                    .track_count
                    .cmp(&b.track_count)
                    .then_with(|| cmp_nocase(&a.display_string, &b.display_string)),
                VlcMlSortingCriteria::InsertionDate => a.insertion_date.cmp(&b.insertion_date),
            };
            let directed = if descending { ord.reverse() } else { ord };
            directed.then_with(|| a.library_id.cmp(&b.library_id))
        });
        results
    }
}

#[derive(Debug, Clone)]
struct PendingQueryCapture {
    cache_kind: VlcLibraryModelTestCacheKind,
    generation: u64,
    token: u64,
    snapshot: Vec<VlcMediaLibraryItem>,
    queued_write_mode: bool,
    captured: bool,
    processed: bool,
}

#[derive(Debug, Clone)]
enum QueuedQueueOp {
    HandleEvent {
        event_type: VlcMlEventType,
        library_id: i64,
    },
    DropAllCaches,
}

#[derive(Debug, Clone, Default)]
struct CacheSlotState {
    items: Option<Vec<VlcMediaLibraryItem>>,
    generation: u64,
    active_token: Option<u64>,
    query_count: usize,
}

/// Controlled cache model and query/write gate (`VLCLibraryModelTestQueryGate`).
#[derive(Debug)]
pub struct VlcLibraryModelTestQueryGate {
    slots: HashMap<VlcLibraryModelTestCacheKind, CacheSlotState>,
    pub cached_history_media: Option<Vec<VlcMediaLibraryItem>>,
    pub cached_list_of_monitored_folders: Option<Vec<VlcMediaLibraryItem>>,
    pub cached_media_titles: Option<Vec<String>>,
    pub filter_string: String,
    pub sorting_criteria: VlcMlSortingCriteria,
    pub sort_descending: bool,
    next_token: u64,
    hold_next_query_for: Option<(VlcLibraryModelTestCacheKind, bool)>,
    held_query: Option<PendingQueryCapture>,
    pub did_execute_held_cache_write: bool,
    hold_writes_after_read: bool,
    read_barrier_engaged: bool,
    queued_ops: Vec<QueuedQueueOp>,
    pub notifications: Vec<VlcLibraryNotification>,
}

impl Default for VlcLibraryModelTestQueryGate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryModelTestQueryGate {
    /// Initializes a clean model with empty cache slots.
    pub fn new() -> Self {
        let mut slots = HashMap::new();
        for kind in [
            VlcLibraryModelTestCacheKind::Audio,
            VlcLibraryModelTestCacheKind::Video,
            VlcLibraryModelTestCacheKind::Artist,
            VlcLibraryModelTestCacheKind::Album,
            VlcLibraryModelTestCacheKind::Genre,
            VlcLibraryModelTestCacheKind::Show,
            VlcLibraryModelTestCacheKind::Movie,
            VlcLibraryModelTestCacheKind::RecentAudio,
            VlcLibraryModelTestCacheKind::RecentVideo,
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo,
            VlcLibraryModelTestCacheKind::RecentlyAddedAudio,
        ] {
            slots.insert(kind, CacheSlotState::default());
        }
        Self {
            slots,
            cached_history_media: None,
            cached_list_of_monitored_folders: None,
            cached_media_titles: None,
            filter_string: String::new(),
            sorting_criteria: VlcMlSortingCriteria::Alpha,
            sort_descending: false,
            next_token: 1,
            hold_next_query_for: None,
            held_query: None,
            did_execute_held_cache_write: false,
            hold_writes_after_read: false,
            read_barrier_engaged: false,
            queued_ops: Vec::new(),
            notifications: Vec::new(),
        }
    }

    fn slot(&self, kind: VlcLibraryModelTestCacheKind) -> &CacheSlotState {
        &self.slots[&kind]
    }

    fn slot_mut(&mut self, kind: VlcLibraryModelTestCacheKind) -> &mut CacheSlotState {
        self.slots
            .get_mut(&kind)
            .expect("all VlcLibraryModelTestCacheKind variants are initialized")
    }

    /// Reads the cached items for `kind`, triggering read-barrier capture if armed.
    pub fn cached_items(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
    ) -> Option<Vec<VlcMediaLibraryItem>> {
        if self.hold_writes_after_read {
            self.hold_writes_after_read = false;
            self.read_barrier_engaged = true;
        }
        self.slot(kind).items.clone()
    }

    /// Seeds a cache slot directly without incrementing query count.
    pub fn seed_cache(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
        items: Option<Vec<VlcMediaLibraryItem>>,
    ) {
        let next_tok = self.next_token;
        self.next_token = self.next_token.saturating_add(1);
        let slot = self.slot_mut(kind);
        slot.generation = slot.generation.saturating_add(1);
        slot.active_token = Some(next_tok);
        slot.items = items;
    }

    /// Returns the number of database queries executed for `kind`.
    pub fn query_count(&self, kind: VlcLibraryModelTestCacheKind) -> usize {
        self.slot(kind).query_count
    }

    /// Arms a hold on the next query result (before write submission) for `kind`.
    pub fn hold_next_query_result(&mut self, kind: VlcLibraryModelTestCacheKind) {
        self.hold_next_query_for = Some((kind, false));
        self.did_execute_held_cache_write = false;
    }

    /// Arms a hold on the next queued cache write (behind owning-queue barrier) for `kind`.
    pub fn hold_next_cache_write(&mut self, kind: VlcLibraryModelTestCacheKind) {
        self.hold_next_query_for = Some((kind, true));
        self.did_execute_held_cache_write = false;
    }

    /// Arms a barrier that pauses subsequent writes after the next cache read.
    pub fn hold_writes_following_next_cache_read(&mut self) {
        self.hold_writes_after_read = true;
    }

    /// Returns true when the held query/write has been captured.
    pub fn is_held_captured(&self) -> bool {
        self.held_query.as_ref().is_some_and(|h| h.captured)
    }

    /// Returns true when the held query/write has finished processing.
    pub fn is_held_processed(&self) -> bool {
        self.held_query.as_ref().is_some_and(|h| h.processed)
    }

    /// Returns true if the read barrier is currently holding owning-queue writes.
    pub fn is_read_barrier_engaged(&self) -> bool {
        self.read_barrier_engaged
    }

    fn emit(&mut self, name: &'static str, object: NotificationObject) {
        self.notifications.push(VlcLibraryNotification {
            name,
            object,
            on_main_thread: true,
        });
    }

    fn invalidate_all_caches_immediate(&mut self) {
        for slot in self.slots.values_mut() {
            slot.items = None;
            slot.generation = slot.generation.saturating_add(1);
            slot.active_token = None;
        }
        self.cached_history_media = None;
        self.cached_list_of_monitored_folders = None;
        self.cached_media_titles = None;
        self.emit(
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            NotificationObject::Model,
        );
    }

    /// Drops all caches, deferring completion until any held owning-queue writes complete.
    pub fn drop_caches(&mut self) {
        if self.read_barrier_engaged {
            self.queued_ops.push(QueuedQueueOp::DropAllCaches);
        } else {
            self.invalidate_all_caches_immediate();
        }
    }

    /// Updates `filter_string` and drops caches if changed.
    pub fn set_filter_string(&mut self, filter: impl Into<String>) {
        let next = filter.into();
        if self.filter_string != next {
            self.filter_string = next;
            self.drop_caches();
        }
    }

    /// Updates sorting criteria and drops caches.
    pub fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool) {
        self.sorting_criteria = criteria;
        self.sort_descending = descending;
        self.drop_caches();
    }

    /// Begins or executes a cache refresh for `kind` against `store`.
    pub fn refresh_cache(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
        store: &VlcMediaLibraryStore,
    ) {
        let token = self.next_token;
        self.next_token = self.next_token.saturating_add(1);

        let generation = {
            let slot = self.slot_mut(kind);
            slot.generation = slot.generation.saturating_add(1);
            slot.active_token = Some(token);
            slot.query_count = slot.query_count.saturating_add(1);
            slot.generation
        };

        let snapshot = store.query_items(
            kind,
            &self.filter_string,
            self.sorting_criteria,
            self.sort_descending,
        );

        if let Some((held_kind, queued_write_mode)) = self.hold_next_query_for {
            if held_kind == kind {
                self.hold_next_query_for = None;
                self.held_query = Some(PendingQueryCapture {
                    cache_kind: kind,
                    generation,
                    token,
                    snapshot,
                    queued_write_mode,
                    captured: true,
                    processed: false,
                });
                return;
            }
        }

        self.commit_cache_write(kind, generation, token, snapshot, false);
    }

    /// Lazy accessor for `listOfLibraryItemsOfParentType`.
    pub fn list_of_parent_type(
        &mut self,
        parent_type: VlcMediaLibraryParentGroupType,
        store: &VlcMediaLibraryStore,
    ) -> Vec<VlcMediaLibraryItem> {
        let kind = match parent_type {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                VlcLibraryModelTestCacheKind::RecentlyAddedVideo
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                VlcLibraryModelTestCacheKind::RecentlyAddedAudio
            }
        };
        if let Some(items) = self.cached_items(kind) {
            return items;
        }
        self.refresh_cache(kind, store);
        self.cached_items(kind).unwrap_or_default()
    }

    fn commit_cache_write(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
        generation: u64,
        token: u64,
        snapshot: Vec<VlcMediaLibraryItem>,
        from_held_queued_write: bool,
    ) {
        let accepted = {
            let slot = self.slot(kind);
            slot.generation == generation && slot.active_token == Some(token)
        };
        if !accepted {
            return;
        }
        if from_held_queued_write {
            self.did_execute_held_cache_write = true;
        }
        self.slot_mut(kind).items = Some(snapshot);
        let reset_name = kind.change_notifications()[0];
        self.emit(reset_name, NotificationObject::Model);
    }

    /// Releases a held query or queued cache write.
    pub fn release_held_query_or_write(&mut self) {
        let Some(mut held) = self.held_query.take() else {
            return;
        };
        let is_queued_write = held.queued_write_mode;
        self.commit_cache_write(
            held.cache_kind,
            held.generation,
            held.token,
            held.snapshot.clone(),
            is_queued_write,
        );
        held.processed = true;
        self.held_query = Some(held);
    }

    /// Releases the read barrier and drains all queued mutations/drop operations in order.
    pub fn release_cache_reads(&mut self, store: &VlcMediaLibraryStore) {
        self.read_barrier_engaged = false;
        let ops = std::mem::take(&mut self.queued_ops);
        for op in ops {
            match op {
                QueuedQueueOp::HandleEvent {
                    event_type,
                    library_id,
                } => self.apply_event_immediate(event_type, library_id, store),
                QueuedQueueOp::DropAllCaches => self.invalidate_all_caches_immediate(),
            }
        }
    }

    /// Dispatches a medialibrary event, queueing behind the read barrier if engaged.
    pub fn deliver_event(
        &mut self,
        event_type: VlcMlEventType,
        library_id: i64,
        store: &VlcMediaLibraryStore,
    ) {
        if self.read_barrier_engaged {
            self.queued_ops.push(QueuedQueueOp::HandleEvent {
                event_type,
                library_id,
            });
        } else {
            self.apply_event_immediate(event_type, library_id, store);
        }
    }

    /// Handles thumbnail generation without invalidating or re-querying caches.
    pub fn media_item_thumbnail_generated(&mut self, item: &VlcMediaLibraryItem) {
        self.emit(
            VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED,
            NotificationObject::Item(item.clone()),
        );
    }

    fn apply_event_immediate(
        &mut self,
        event_type: VlcMlEventType,
        library_id: i64,
        store: &VlcMediaLibraryStore,
    ) {
        let affected_kinds = Self::affected_caches_for_event(event_type);
        match event_type {
            VlcMlEventType::MediaAdded => {
                let Some(fresh) = store.get(library_id) else {
                    return;
                };
                for kind in affected_kinds {
                    let matches_type = match kind {
                        VlcLibraryModelTestCacheKind::Audio
                        | VlcLibraryModelTestCacheKind::RecentAudio
                        | VlcLibraryModelTestCacheKind::RecentlyAddedAudio => {
                            fresh.media_type == VlcMlMediaType::Audio
                        }
                        VlcLibraryModelTestCacheKind::Video
                        | VlcLibraryModelTestCacheKind::RecentVideo
                        | VlcLibraryModelTestCacheKind::RecentlyAddedVideo => {
                            fresh.media_type == VlcMlMediaType::Video
                        }
                        _ => true,
                    };
                    if matches_type && (self.slot(kind).items.is_some() || kind.is_recently_added())
                    {
                        self.refresh_cache(kind, store);
                    }
                }
            }
            VlcMlEventType::MediaUpdated
            | VlcMlEventType::ArtistUpdated
            | VlcMlEventType::AlbumUpdated
            | VlcMlEventType::GenreUpdated
            | VlcMlEventType::ShowUpdated => {
                for kind in affected_kinds {
                    self.reconcile_updated_item(kind, library_id, store);
                }
            }
            VlcMlEventType::MediaDeleted
            | VlcMlEventType::ArtistDeleted
            | VlcMlEventType::AlbumDeleted
            | VlcMlEventType::GenreDeleted
            | VlcMlEventType::ShowDeleted => {
                for kind in affected_kinds {
                    self.reconcile_deleted_item(kind, library_id, store);
                }
            }
        }
    }

    fn affected_caches_for_event(event_type: VlcMlEventType) -> Vec<VlcLibraryModelTestCacheKind> {
        match event_type {
            VlcMlEventType::MediaAdded
            | VlcMlEventType::MediaUpdated
            | VlcMlEventType::MediaDeleted => vec![
                VlcLibraryModelTestCacheKind::Audio,
                VlcLibraryModelTestCacheKind::Video,
                VlcLibraryModelTestCacheKind::Movie,
                VlcLibraryModelTestCacheKind::RecentAudio,
                VlcLibraryModelTestCacheKind::RecentVideo,
                VlcLibraryModelTestCacheKind::RecentlyAddedVideo,
                VlcLibraryModelTestCacheKind::RecentlyAddedAudio,
            ],
            VlcMlEventType::ArtistUpdated | VlcMlEventType::ArtistDeleted => {
                vec![VlcLibraryModelTestCacheKind::Artist]
            }
            VlcMlEventType::AlbumUpdated | VlcMlEventType::AlbumDeleted => {
                vec![VlcLibraryModelTestCacheKind::Album]
            }
            VlcMlEventType::GenreUpdated | VlcMlEventType::GenreDeleted => {
                vec![VlcLibraryModelTestCacheKind::Genre]
            }
            VlcMlEventType::ShowUpdated | VlcMlEventType::ShowDeleted => {
                vec![VlcLibraryModelTestCacheKind::Show]
            }
        }
    }

    fn reconcile_updated_item(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
        library_id: i64,
        store: &VlcMediaLibraryStore,
    ) {
        let is_loaded = self.slot(kind).items.is_some();
        let has_in_flight_for_kind = self
            .held_query
            .as_ref()
            .is_some_and(|h| h.cache_kind == kind);
        if !is_loaded && !has_in_flight_for_kind {
            return;
        }
        // If an older query/refresh is currently held for this cache, supersede it so
        // the resulting cache snapshot incorporates both the refresh and this update.
        if has_in_flight_for_kind {
            self.refresh_cache(kind, store);
            return;
        }

        let Some(fresh) = store.get(library_id) else {
            return;
        };

        let existing_idx = self
            .slot(kind)
            .items
            .as_ref()
            .and_then(|items| items.iter().position(|it| it.library_id == library_id));

        let matches_now = fresh.present && fresh.matches_filter(&self.filter_string);
        let type_matches_kind = match kind {
            VlcLibraryModelTestCacheKind::Audio
            | VlcLibraryModelTestCacheKind::RecentAudio
            | VlcLibraryModelTestCacheKind::RecentlyAddedAudio => {
                fresh.media_type == VlcMlMediaType::Audio
            }
            VlcLibraryModelTestCacheKind::Video
            | VlcLibraryModelTestCacheKind::RecentVideo
            | VlcLibraryModelTestCacheKind::RecentlyAddedVideo => {
                fresh.media_type == VlcMlMediaType::Video
            }
            VlcLibraryModelTestCacheKind::Movie => {
                fresh.cache_kind == VlcLibraryModelTestCacheKind::Movie
            }
            _ => true,
        };
        if !type_matches_kind {
            return;
        }

        if !matches_now {
            if existing_idx.is_some() {
                self.refresh_cache(kind, store);
            }
            return;
        }

        if let Some(idx) = existing_idx {
            let needs_reload = {
                let old = &self.slot(kind).items.as_ref().expect("loaded")[idx];
                let sort_field_changed = match self.sorting_criteria {
                    VlcMlSortingCriteria::Alpha => {
                        old.display_string != fresh.display_string
                            || old.artist_name != fresh.artist_name
                    }
                    VlcMlSortingCriteria::Duration => old.duration != fresh.duration,
                    VlcMlSortingCriteria::ReleaseDate => old.year != fresh.year,
                    VlcMlSortingCriteria::Artist => old.artist_name != fresh.artist_name,
                    VlcMlSortingCriteria::TrackNumber => old.track_count != fresh.track_count,
                    VlcMlSortingCriteria::InsertionDate => {
                        old.insertion_date != fresh.insertion_date
                    }
                };
                let filter_relevant_changed = !self.filter_string.is_empty()
                    && (old.display_string != fresh.display_string
                        || old.artist_name != fresh.artist_name
                        || old.labels != fresh.labels);
                sort_field_changed
                    || filter_relevant_changed
                    || kind == VlcLibraryModelTestCacheKind::Show
            };
            if needs_reload {
                self.refresh_cache(kind, store);
            } else {
                // Unchanged search and sort fields allow in-place replacement without re-querying.
                let fresh_clone = fresh.clone();
                if let Some(items) = self.slot_mut(kind).items.as_mut() {
                    items[idx] = fresh_clone.clone();
                }
                let update_name = kind.change_notifications()[1];
                self.emit(update_name, NotificationObject::Item(fresh_clone));
            }
        } else {
            // Item absent from filtered/typed cache now matches: reload cache.
            self.refresh_cache(kind, store);
        }
    }

    fn reconcile_deleted_item(
        &mut self,
        kind: VlcLibraryModelTestCacheKind,
        library_id: i64,
        store: &VlcMediaLibraryStore,
    ) {
        let is_loaded = self.slot(kind).items.is_some();
        let has_in_flight_for_kind = self
            .held_query
            .as_ref()
            .is_some_and(|h| h.cache_kind == kind);

        if !is_loaded && !has_in_flight_for_kind {
            return;
        }
        if !is_loaded && has_in_flight_for_kind {
            self.refresh_cache(kind, store);
            return;
        }

        let removed = {
            let items = self.slot_mut(kind).items.as_mut().expect("loaded");
            if let Some(pos) = items.iter().position(|it| it.library_id == library_id) {
                Some(items.remove(pos))
            } else {
                None
            }
        };

        if let Some(old_item) = removed {
            if kind.is_recently_added() || has_in_flight_for_kind {
                // Cached recently-added item deleted: backfill up to 20 items from store.
                self.refresh_cache(kind, store);
            } else {
                let delete_name = kind.change_notifications()[2];
                self.emit(delete_name, NotificationObject::Item(old_item));
            }
        } else if has_in_flight_for_kind {
            // Pending refresh would otherwise restore an uncached item that was deleted.
            self.refresh_cache(kind, store);
        }
    }
}

/// Self-contained fixture corresponding to `VLCLibraryModelTestOverlapFixture`.
#[derive(Debug)]
pub struct VlcLibraryModelTestOverlapFixture {
    pub cache_kind: VlcLibraryModelTestCacheKind,
    pub store: VlcMediaLibraryStore,
    pub model: VlcLibraryModelTestQueryGate,
    pub changed_id: i64,
    pub pending_id: i64,
    pub extra_audio_id: i64,
    pub extra_video_id: i64,
    pending_inserted: bool,
}

impl VlcLibraryModelTestOverlapFixture {
    /// Builds a realistic persisted fixture for `cache_kind`.
    pub fn new(cache_kind: VlcLibraryModelTestCacheKind) -> Self {
        let mut store = VlcMediaLibraryStore::new();
        let media_type = match cache_kind {
            VlcLibraryModelTestCacheKind::Audio
            | VlcLibraryModelTestCacheKind::RecentAudio
            | VlcLibraryModelTestCacheKind::RecentlyAddedAudio => VlcMlMediaType::Audio,
            VlcLibraryModelTestCacheKind::Video
            | VlcLibraryModelTestCacheKind::Movie
            | VlcLibraryModelTestCacheKind::RecentVideo
            | VlcLibraryModelTestCacheKind::RecentlyAddedVideo => VlcMlMediaType::Video,
            _ => VlcMlMediaType::Unknown,
        };

        let mut changed = VlcMediaLibraryItem::new(101, cache_kind, media_type, "Alpha Fixture");
        changed.played = matches!(
            cache_kind,
            VlcLibraryModelTestCacheKind::RecentAudio | VlcLibraryModelTestCacheKind::RecentVideo
        );
        changed.duration = 240_000;
        changed.year = 2022;
        changed.track_count = 12;
        changed.insertion_date = vlc_tick_from_sec(1_000);

        let mut pending = VlcMediaLibraryItem::new(102, cache_kind, media_type, "Zulu Fixture");
        pending.played = changed.played;
        pending.duration = 120_000;
        pending.year = 2018;
        pending.track_count = 8;
        pending.insertion_date = vlc_tick_from_sec(2_000);

        let extra_audio = VlcMediaLibraryItem::new(
            201,
            VlcLibraryModelTestCacheKind::Audio,
            VlcMlMediaType::Audio,
            "Unrelated Audio",
        );
        let extra_video = VlcMediaLibraryItem::new(
            202,
            VlcLibraryModelTestCacheKind::Video,
            VlcMlMediaType::Video,
            "Unrelated Video",
        );

        store.insert(changed);
        store.insert(pending);
        store.insert(extra_audio);
        store.insert(extra_video);

        Self {
            cache_kind,
            store,
            model: VlcLibraryModelTestQueryGate::new(),
            changed_id: 101,
            pending_id: 102,
            extra_audio_id: 201,
            extra_video_id: 202,
            pending_inserted: true,
        }
    }

    /// Returns persisted items matching this fixture's `cache_kind` and model query params.
    pub fn library_items(&self) -> Vec<VlcMediaLibraryItem> {
        self.store.query_items(
            self.cache_kind,
            &self.model.filter_string,
            self.model.sorting_criteria,
            self.model.sort_descending,
        )
    }

    /// Returns the currently cached items for `cache_kind`.
    pub fn cached_items(&mut self) -> Option<Vec<VlcMediaLibraryItem>> {
        self.model.cached_items(self.cache_kind)
    }

    /// Returns ordered `library_id` values for `items`.
    pub fn ordered_ids(items: &[VlcMediaLibraryItem]) -> Vec<i64> {
        items.iter().map(|it| it.library_id).collect()
    }

    /// Returns the unique set of `library_id` values for `items`.
    pub fn id_set(items: &[VlcMediaLibraryItem]) -> HashSet<i64> {
        items.iter().map(|it| it.library_id).collect()
    }

    /// Finds an item by `library_id` inside `items`.
    pub fn item_with_id(items: &[VlcMediaLibraryItem], library_id: i64) -> Option<&VlcMediaLibraryItem> {
        items.iter().find(|it| it.library_id == library_id)
    }

    /// Seeds the model cache slot with `items`.
    pub fn seed_cache_with_items(&mut self, items: Option<Vec<VlcMediaLibraryItem>>) {
        self.model.seed_cache(self.cache_kind, items);
    }

    /// Ensures the pending item exists in the persisted store.
    pub fn prepare_pending_change(&mut self) -> bool {
        if !self.pending_inserted {
            let media_type = self
                .store
                .get(self.changed_id)
                .map(|it| it.media_type)
                .unwrap_or(VlcMlMediaType::Unknown);
            let mut pending = VlcMediaLibraryItem::new(
                self.pending_id,
                self.cache_kind,
                media_type,
                "Zulu Fixture",
            );
            pending.played = matches!(
                self.cache_kind,
                VlcLibraryModelTestCacheKind::RecentAudio
                    | VlcLibraryModelTestCacheKind::RecentVideo
            );
            pending.insertion_date = vlc_tick_from_sec(2_000);
            self.store.insert(pending);
            self.pending_inserted = true;
        }
        self.store.get(self.pending_id).is_some()
    }

    /// Updates the changed item in the backing store (favorite or show summary).
    pub fn update_changed_item(&mut self) -> bool {
        let is_show = self.cache_kind == VlcLibraryModelTestCacheKind::Show;
        if let Some(item) = self.store.get_mut(self.changed_id) {
            if is_show {
                item.summary = "Overlap Updated Show".to_owned();
            } else {
                item.favorited = true;
            }
            true
        } else {
            false
        }
    }

    /// Sets favorite on `changed_id`.
    pub fn set_changed_item_favorite(&mut self, favorite: bool) -> bool {
        self.store.set_favorite(self.changed_id, favorite).is_ok()
    }

    /// Sets presence on `changed_id`.
    pub fn set_changed_item_present(&mut self, present: bool) -> bool {
        if let Some(item) = self.store.get_mut(self.changed_id) {
            item.present = present;
            true
        } else {
            false
        }
    }

    /// Renames `library_id` in the backing store.
    pub fn rename_item(&mut self, library_id: i64, name: &str) -> bool {
        if let Some(item) = self.store.get_mut(library_id) {
            item.display_string = name.to_owned();
            true
        } else {
            false
        }
    }

    /// Deletes `changed_id` from the backing store.
    pub fn delete_changed_item(&mut self) -> bool {
        self.store.delete(self.changed_id)
    }

    /// Deletes `pending_id` from the backing store.
    pub fn delete_pending_item(&mut self) -> bool {
        self.pending_inserted = false;
        self.store.delete(self.pending_id)
    }

    /// Triggers a cache refresh for `cache_kind`.
    pub fn refresh_cache(&mut self) {
        self.model.refresh_cache(self.cache_kind, &self.store);
    }

    /// Delivers a full refresh event.
    pub fn deliver_refresh_event(&mut self) {
        self.model.refresh_cache(self.cache_kind, &self.store);
    }

    fn update_event_type(&self) -> VlcMlEventType {
        match self.cache_kind {
            VlcLibraryModelTestCacheKind::Artist => VlcMlEventType::ArtistUpdated,
            VlcLibraryModelTestCacheKind::Album => VlcMlEventType::AlbumUpdated,
            VlcLibraryModelTestCacheKind::Genre => VlcMlEventType::GenreUpdated,
            VlcLibraryModelTestCacheKind::Show => VlcMlEventType::ShowUpdated,
            _ => VlcMlEventType::MediaUpdated,
        }
    }

    fn deletion_event_type(&self) -> VlcMlEventType {
        match self.cache_kind {
            VlcLibraryModelTestCacheKind::Artist => VlcMlEventType::ArtistDeleted,
            VlcLibraryModelTestCacheKind::Album => VlcMlEventType::AlbumDeleted,
            VlcLibraryModelTestCacheKind::Genre => VlcMlEventType::GenreDeleted,
            VlcLibraryModelTestCacheKind::Show => VlcMlEventType::ShowDeleted,
            _ => VlcMlEventType::MediaDeleted,
        }
    }

    /// Delivers an update event for `changed_id`.
    pub fn deliver_update_event(&mut self) {
        let ev = self.update_event_type();
        self.model.deliver_event(ev, self.changed_id, &self.store);
    }

    /// Delivers an update event for an arbitrary `library_id`.
    pub fn deliver_update_event_for_id(&mut self, library_id: i64) {
        let ev = self.update_event_type();
        self.model.deliver_event(ev, library_id, &self.store);
    }

    /// Delivers a deletion event for `changed_id`.
    pub fn deliver_deletion_event(&mut self) {
        let ev = self.deletion_event_type();
        self.model.deliver_event(ev, self.changed_id, &self.store);
    }

    /// Delivers a deletion event for `pending_id`.
    pub fn deliver_pending_deletion_event(&mut self) {
        let ev = self.deletion_event_type();
        self.model.deliver_event(ev, self.pending_id, &self.store);
    }

    /// Delivers a deletion event for an arbitrary `library_id`.
    pub fn deliver_deletion_event_for_id(&mut self, library_id: i64) {
        let ev = self.deletion_event_type();
        self.model.deliver_event(ev, library_id, &self.store);
    }
}

/// Runs the core concurrency, overlap, and shared-cache verification routines from
/// `VLCLibraryModelConcurrencyTest.m`.
pub struct VlcLibraryModelConcurrencySuite;

impl VlcLibraryModelConcurrencySuite {
    /// Prepares a settled fixture for `kind`.
    pub fn prepare_cache_kind(kind: VlcLibraryModelTestCacheKind) -> VlcLibraryModelTestOverlapFixture {
        let mut fixture = VlcLibraryModelTestOverlapFixture::new(kind);
        fixture.prepare_pending_change();
        let initial = fixture.library_items();
        fixture.seed_cache_with_items(Some(initial));
        fixture.model.notifications.clear();
        fixture
    }

    /// Verifies that superseded queries or already-queued writes are rejected without
    /// publishing stale snapshots or duplicate reset notifications.
    pub fn verify_superseded_result(
        kind: VlcLibraryModelTestCacheKind,
        action: VlcLibraryModelSupersedingAction,
        queued_write: bool,
    ) {
        let mut fixture = Self::prepare_cache_kind(kind);
        let old_ids = VlcLibraryModelTestOverlapFixture::ordered_ids(
            &fixture.cached_items().expect("seeded cache"),
        );

        if queued_write {
            fixture.model.hold_next_cache_write(kind);
        } else {
            fixture.model.hold_next_query_result(kind);
        }

        fixture.refresh_cache();
        assert!(fixture.model.is_held_captured());

        match action {
            VlcLibraryModelSupersedingAction::Reset => {
                assert!(fixture.delete_changed_item());
            }
            VlcLibraryModelSupersedingAction::Filter => {
                let filter = fixture
                    .store
                    .get(fixture.changed_id)
                    .expect("changed item")
                    .display_string
                    .clone();
                fixture.model.set_filter_string(filter);
            }
            VlcLibraryModelSupersedingAction::Sort => {
                fixture
                    .model
                    .sort_by_criteria(VlcMlSortingCriteria::Alpha, true);
            }
            VlcLibraryModelSupersedingAction::Drop => {
                fixture.model.drop_caches();
            }
        }

        if action != VlcLibraryModelSupersedingAction::Drop {
            fixture.refresh_cache();
        }

        fixture.model.release_held_query_or_write();
        assert!(fixture.model.is_held_processed());

        if queued_write {
            assert!(!fixture.model.did_execute_held_cache_write);
        }

        let reset_name = kind.change_notifications()[0];
        let reset_count = fixture
            .model
            .notifications
            .iter()
            .filter(|n| n.name == reset_name && n.on_main_thread)
            .count();

        if action == VlcLibraryModelSupersedingAction::Drop {
            assert!(fixture.cached_items().is_none());
            assert_eq!(reset_count, 0);
        } else {
            let expected = VlcLibraryModelTestOverlapFixture::ordered_ids(&fixture.library_items());
            assert_ne!(expected, old_ids);
            let actual = VlcLibraryModelTestOverlapFixture::ordered_ids(
                &fixture.cached_items().expect("reconciled cache"),
            );
            assert_eq!(actual, expected);
            assert_eq!(reset_count, 1);
        }
    }

    /// Verifies that a reset notification is emitted only after its accepted write executes.
    pub fn verify_reset_notification_waits_for_write(kind: VlcLibraryModelTestCacheKind) {
        let mut fixture = Self::prepare_cache_kind(kind);
        fixture.model.hold_next_cache_write(kind);
        fixture.refresh_cache();
        assert!(fixture.model.is_held_captured());
        assert!(!fixture.model.did_execute_held_cache_write);

        let reset_name = kind.change_notifications()[0];
        let before_count = fixture
            .model
            .notifications
            .iter()
            .filter(|n| n.name == reset_name)
            .count();
        assert_eq!(before_count, 0);

        fixture.model.release_held_query_or_write();
        assert!(fixture.model.is_held_processed());
        assert!(fixture.model.did_execute_held_cache_write);

        let after_count = fixture
            .model
            .notifications
            .iter()
            .filter(|n| n.name == reset_name && n.on_main_thread)
            .count();
        assert_eq!(after_count, 1);

        let actual = VlcLibraryModelTestOverlapFixture::ordered_ids(
            &fixture.cached_items().expect("cached"),
        );
        let expected = VlcLibraryModelTestOverlapFixture::ordered_ids(&fixture.library_items());
        assert_eq!(actual, expected);
    }

    /// Verifies that a pending rename query is superseded by a later update or deletion.
    pub fn verify_pending_rename(kind: VlcLibraryModelTestCacheKind, delete_item: bool) {
        let mut fixture = Self::prepare_cache_kind(kind);
        let original_order = VlcLibraryModelTestOverlapFixture::ordered_ids(
            &fixture.cached_items().expect("cached"),
        );
        let renamed_id = fixture.changed_id;
        let other_id = fixture.pending_id;
        let new_name = "ZZZ Pending Rename";
        assert!(fixture.rename_item(renamed_id, new_name));
        let reordered = VlcLibraryModelTestOverlapFixture::ordered_ids(&fixture.library_items());
        assert_ne!(reordered, original_order);

        fixture.model.hold_next_query_result(kind);
        fixture.deliver_update_event();
        assert!(fixture.model.is_held_captured());

        if delete_item {
            assert!(fixture.delete_pending_item());
            fixture.deliver_pending_deletion_event();
        } else {
            assert!(fixture.store.set_favorite(other_id, true).is_ok());
            fixture.deliver_update_event_for_id(other_id);
        }

        fixture.model.release_held_query_or_write();
        assert!(fixture.model.is_held_processed());

        let actual = fixture.cached_items().expect("cached");
        let persisted = fixture.library_items();
        assert_eq!(
            VlcLibraryModelTestOverlapFixture::ordered_ids(&actual),
            VlcLibraryModelTestOverlapFixture::ordered_ids(&persisted)
        );
        assert_eq!(
            VlcLibraryModelTestOverlapFixture::item_with_id(&actual, renamed_id)
                .expect("renamed item")
                .display_string,
            new_name
        );
        if delete_item {
            assert!(VlcLibraryModelTestOverlapFixture::item_with_id(&actual, other_id).is_none());
            assert!(VlcLibraryModelTestOverlapFixture::item_with_id(&persisted, other_id).is_none());
        } else {
            assert!(
                VlcLibraryModelTestOverlapFixture::item_with_id(&actual, other_id)
                    .expect("other item")
                    .favorited
            );
        }
    }

    /// Verifies back-to-back mutations queued behind an owning-queue read barrier.
    pub fn verify_back_to_back_mutations(
        kind: VlcLibraryModelTestCacheKind,
        delete_other_item: bool,
    ) {
        let mut fixture = Self::prepare_cache_kind(kind);
        let changed_id = fixture.changed_id;
        let other_id = fixture.pending_id;
        let original_order = VlcLibraryModelTestOverlapFixture::ordered_ids(
            &fixture.cached_items().expect("cached"),
        );

        fixture.model.hold_writes_following_next_cache_read();
        assert!(fixture.cached_items().is_some());
        assert!(fixture.model.is_read_barrier_engaged());

        assert!(fixture.set_changed_item_favorite(true));
        if delete_other_item {
            assert!(fixture.delete_pending_item());
        } else {
            assert!(fixture.store.set_favorite(other_id, true).is_ok());
        }

        fixture.deliver_update_event();
        if delete_other_item {
            fixture.deliver_pending_deletion_event();
        } else {
            fixture.deliver_update_event_for_id(other_id);
        }

        fixture.model.release_cache_reads(&fixture.store);
        let actual = fixture.cached_items().expect("cached");
        let persisted = fixture.library_items();
        assert_eq!(
            VlcLibraryModelTestOverlapFixture::ordered_ids(&actual),
            VlcLibraryModelTestOverlapFixture::ordered_ids(&persisted)
        );
        assert!(
            VlcLibraryModelTestOverlapFixture::item_with_id(&actual, changed_id)
                .expect("changed")
                .favorited
        );
        if delete_other_item {
            assert!(VlcLibraryModelTestOverlapFixture::item_with_id(&actual, other_id).is_none());
        } else {
            assert_eq!(
                VlcLibraryModelTestOverlapFixture::ordered_ids(&actual),
                original_order
            );
            assert!(
                VlcLibraryModelTestOverlapFixture::item_with_id(&actual, other_id)
                    .expect("other")
                    .favorited
            );
        }
    }

    /// Verifies independent 20-item limit and deletion backfill for recently-added caches.
    pub fn verify_recently_added_limit_and_backfill(kind: VlcLibraryModelTestCacheKind) {
        let mut fixture = Self::prepare_cache_kind(kind);
        let is_video = kind == VlcLibraryModelTestCacheKind::RecentlyAddedVideo;
        let target_type = if is_video {
            VlcMlMediaType::Video
        } else {
            VlcMlMediaType::Audio
        };
        let other_type = if is_video {
            VlcMlMediaType::Audio
        } else {
            VlcMlMediaType::Video
        };

        let mut target_ids = Vec::new();
        for idx in 0..22 {
            let id = fixture.store.create_scanned_media(
                format!("Recently Added Backfill {idx}"),
                target_type,
                kind,
            );
            if let Some(item) = fixture.store.get_mut(id) {
                item.insertion_date = vlc_tick_from_sec(3_000 + idx);
            }
            target_ids.push(id);
        }
        // Make opposite-type items newer than every target item.
        for idx in 0..5 {
            let other_kind = if is_video {
                VlcLibraryModelTestCacheKind::RecentlyAddedAudio
            } else {
                VlcLibraryModelTestCacheKind::RecentlyAddedVideo
            };
            let id = fixture.store.create_scanned_media(
                format!("Other Type Newer {idx}"),
                other_type,
                other_kind,
            );
            if let Some(item) = fixture.store.get_mut(id) {
                item.insertion_date = vlc_tick_from_sec(100_000 + idx);
            }
        }

        let all_persisted = fixture.library_items();
        fixture.seed_cache_with_items(Some(all_persisted));
        let initial_ids = VlcLibraryModelTestOverlapFixture::ordered_ids(
            &fixture.cached_items().expect("cached"),
        );
        assert_eq!(initial_ids.len(), RECENTLY_ADDED_LIMIT);

        let excluded_id = target_ids
            .iter()
            .copied()
            .find(|id| !initial_ids.contains(id))
            .expect("at least 2 excluded items");
        let initial_queries = fixture.model.query_count(kind);

        assert!(fixture.store.delete(excluded_id));
        fixture.deliver_deletion_event_for_id(excluded_id);
        assert_eq!(
            VlcLibraryModelTestOverlapFixture::ordered_ids(&fixture.cached_items().expect("cached")),
            initial_ids
        );
        assert_eq!(fixture.model.query_count(kind), initial_queries);

        let cached_id = initial_ids[0];
        assert!(fixture.store.delete(cached_id));
        fixture.deliver_deletion_event_for_id(cached_id);
        let final_items = fixture.cached_items().expect("backfilled cache");
        let final_ids = VlcLibraryModelTestOverlapFixture::ordered_ids(&final_items);
        assert_eq!(final_ids.len(), RECENTLY_ADDED_LIMIT);
        assert!(!final_ids.contains(&cached_id));
        for item in &final_items {
            assert_eq!(item.media_type, target_type);
        }
        assert_eq!(fixture.model.query_count(kind), initial_queries + 1);
    }

    /// Verifies full-refresh overlap reconciliation across `NoChange`, `Update`, `Deletion`,
    /// and `PendingItemDeletion`.
    pub fn verify_overlap_refresh(
        kind: VlcLibraryModelTestCacheKind,
        change: VlcLibraryModelOverlapChange,
    ) {
        let mut fixture = VlcLibraryModelTestOverlapFixture::new(kind);
        let pending_id = fixture.pending_id;
        let changed_id = fixture.changed_id;
        let persisted = fixture.library_items();
        let previous: Vec<VlcMediaLibraryItem> = persisted
            .into_iter()
            .filter(|it| it.library_id != pending_id)
            .collect();
        fixture.seed_cache_with_items(Some(previous));
        assert!(fixture.prepare_pending_change());

        fixture.model.hold_next_query_result(kind);
        fixture.deliver_refresh_event();
        assert!(fixture.model.is_held_captured());

        match change {
            VlcLibraryModelOverlapChange::NoChange => {}
            VlcLibraryModelOverlapChange::PendingItemDeletion => {
                assert!(fixture.delete_pending_item());
                fixture.deliver_pending_deletion_event();
            }
            VlcLibraryModelOverlapChange::Update => {
                assert!(fixture.update_changed_item());
                fixture.deliver_update_event();
            }
            VlcLibraryModelOverlapChange::Deletion => {
                assert!(fixture.delete_changed_item());
                fixture.deliver_deletion_event();
            }
        }

        fixture.model.release_held_query_or_write();
        assert!(fixture.model.is_held_processed());

        let expected = fixture.library_items();
        let actual = fixture.cached_items().expect("reconciled cache");
        assert_eq!(
            VlcLibraryModelTestOverlapFixture::id_set(&actual),
            VlcLibraryModelTestOverlapFixture::id_set(&expected)
        );
        if change == VlcLibraryModelOverlapChange::PendingItemDeletion {
            assert!(VlcLibraryModelTestOverlapFixture::item_with_id(&actual, pending_id).is_none());
            assert!(
                VlcLibraryModelTestOverlapFixture::item_with_id(&actual, changed_id).is_some()
            );
        } else if change == VlcLibraryModelOverlapChange::Update {
            let updated =
                VlcLibraryModelTestOverlapFixture::item_with_id(&actual, changed_id).expect("item");
            if kind == VlcLibraryModelTestCacheKind::Show {
                assert_eq!(updated.summary, "Overlap Updated Show");
            } else {
                assert!(updated.favorited);
            }
        } else if change == VlcLibraryModelOverlapChange::Deletion {
            assert!(VlcLibraryModelTestOverlapFixture::item_with_id(&actual, changed_id).is_none());
        }
    }

    /// Verifies that `drop_caches` defers `AllCachesDropped` until owning-queue writes drain.
    pub fn verify_cache_drop_waits_for_owning_queue_writes() {
        let mut fixture = Self::prepare_cache_kind(VlcLibraryModelTestCacheKind::Audio);
        let video = fixture
            .store
            .get(fixture.extra_video_id)
            .expect("video item")
            .clone();
        fixture
            .model
            .seed_cache(VlcLibraryModelTestCacheKind::Video, Some(vec![video.clone()]));
        fixture
            .model
            .seed_cache(VlcLibraryModelTestCacheKind::RecentVideo, Some(vec![video]));
        fixture.model.cached_media_titles = Some(vec!["Alpha Fixture".to_owned()]);
        fixture.model.notifications.clear();

        fixture.model.hold_writes_following_next_cache_read();
        assert!(fixture.cached_items().is_some());
        assert!(fixture.model.is_read_barrier_engaged());

        fixture.model.drop_caches();
        // Premature AllCachesDropped must not fire while the owning queue is blocked.
        assert!(
            !fixture
                .model
                .notifications
                .iter()
                .any(|n| n.name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED)
        );

        fixture.model.release_cache_reads(&fixture.store);
        assert!(
            fixture
                .model
                .notifications
                .iter()
                .any(|n| n.name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED && n.on_main_thread)
        );
        assert!(fixture.cached_items().is_none());
        assert!(
            fixture
                .model
                .cached_items(VlcLibraryModelTestCacheKind::Video)
                .is_none()
        );
        assert!(
            fixture
                .model
                .cached_items(VlcLibraryModelTestCacheKind::RecentVideo)
                .is_none()
        );
        assert!(fixture.model.cached_media_titles.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superseded_queries_and_queued_writes_are_rejected_without_duplicate_resets() {
        for kind in [
            VlcLibraryModelTestCacheKind::Audio,
            VlcLibraryModelTestCacheKind::Video,
            VlcLibraryModelTestCacheKind::Artist,
            VlcLibraryModelTestCacheKind::Album,
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo,
        ] {
            let actions: &[VlcLibraryModelSupersedingAction] = if kind.is_recently_added() {
                &[
                    VlcLibraryModelSupersedingAction::Reset,
                    VlcLibraryModelSupersedingAction::Filter,
                    VlcLibraryModelSupersedingAction::Drop,
                ]
            } else {
                &[
                    VlcLibraryModelSupersedingAction::Reset,
                    VlcLibraryModelSupersedingAction::Filter,
                    VlcLibraryModelSupersedingAction::Sort,
                    VlcLibraryModelSupersedingAction::Drop,
                ]
            };
            for &action in actions {
                VlcLibraryModelConcurrencySuite::verify_superseded_result(kind, action, false);
                VlcLibraryModelConcurrencySuite::verify_superseded_result(kind, action, true);
            }
            VlcLibraryModelConcurrencySuite::verify_reset_notification_waits_for_write(kind);
        }
    }

    #[test]
    fn pending_rename_and_back_to_back_mutations_preserve_consistency() {
        VlcLibraryModelConcurrencySuite::verify_pending_rename(
            VlcLibraryModelTestCacheKind::Audio,
            false,
        );
        VlcLibraryModelConcurrencySuite::verify_pending_rename(
            VlcLibraryModelTestCacheKind::Album,
            true,
        );
        VlcLibraryModelConcurrencySuite::verify_back_to_back_mutations(
            VlcLibraryModelTestCacheKind::RecentAudio,
            false,
        );
        VlcLibraryModelConcurrencySuite::verify_back_to_back_mutations(
            VlcLibraryModelTestCacheKind::RecentVideo,
            true,
        );
    }

    #[test]
    fn recently_added_caches_enforce_independent_limit_and_backfill() {
        VlcLibraryModelConcurrencySuite::verify_recently_added_limit_and_backfill(
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo,
        );
        VlcLibraryModelConcurrencySuite::verify_recently_added_limit_and_backfill(
            VlcLibraryModelTestCacheKind::RecentlyAddedAudio,
        );
    }

    #[test]
    fn overlap_refresh_and_shared_cache_updates_reconcile_cleanly() {
        for change in [
            VlcLibraryModelOverlapChange::NoChange,
            VlcLibraryModelOverlapChange::Update,
            VlcLibraryModelOverlapChange::Deletion,
            VlcLibraryModelOverlapChange::PendingItemDeletion,
        ] {
            VlcLibraryModelConcurrencySuite::verify_overlap_refresh(
                VlcLibraryModelTestCacheKind::Movie,
                change,
            );
            VlcLibraryModelConcurrencySuite::verify_overlap_refresh(
                VlcLibraryModelTestCacheKind::Show,
                change,
            );
        }

        // Favorite update stays in-place without triggering a database re-query.
        let mut fixture =
            VlcLibraryModelConcurrencySuite::prepare_cache_kind(VlcLibraryModelTestCacheKind::Album);
        let initial_queries = fixture.model.query_count(VlcLibraryModelTestCacheKind::Album);
        assert!(fixture.set_changed_item_favorite(true));
        fixture.deliver_update_event();
        assert_eq!(
            fixture.model.query_count(VlcLibraryModelTestCacheKind::Album),
            initial_queries
        );
        let cached = fixture.cached_items().expect("cached");
        assert!(
            VlcLibraryModelTestOverlapFixture::item_with_id(&cached, fixture.changed_id)
                .expect("item")
                .favorited
        );
    }

    #[test]
    fn drop_caches_waits_for_owning_queue_writes_before_notifying() {
        VlcLibraryModelConcurrencySuite::verify_cache_drop_waits_for_owning_queue_writes();
    }
}
