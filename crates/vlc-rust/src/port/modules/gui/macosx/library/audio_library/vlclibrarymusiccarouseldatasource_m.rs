//! Pure-Rust port of `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselDataSource.m`
//! (and its public interface in `VLCLibraryMusicCarouselDataSource.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselDataSource.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike VLC pure-Rust port)
//!
//! This module implements the macOS Music carousel collection-view data source,
//! including notification-driven asynchronous reload coalescing via generation counters,
//! library item identity lookup (`class` + `libraryID`), and represented-item wrapping.

#![allow(dead_code)]

use std::collections::HashSet;
use std::sync::Arc;

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification posted when `VlcLibraryMusicCarouselDataSource` finishes applying
/// a new set of items and reloading its collection view.
///
/// Mirrors `VLCLibraryMusicCarouselDataSourceReloaded`.
pub const VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED: &str =
    "VLCLibraryMusicCarouselDataSourceReloaded";

/// Notification posted by `VLCLibraryModel` when all cached media library lists
/// are dropped and must be re-queried.
///
/// Mirrors `VLCLibraryModelAllCachesDropped`.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Media library parent group types (`VLCMediaLibraryParentGroupType`).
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

/// Zero-based collection view index path (`NSIndexPath` for `NSCollectionView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an `IndexPath` matching `[NSIndexPath indexPathForItem:item inSection:section]`.
    pub const fn new(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust representation of a media library item conforming to `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MediaLibraryItem {
    pub library_id: i64,
    pub item_class: String,
    pub display_string: String,
    pub small_artwork_mrl: Option<String>,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub duration: VlcTick,
    pub favorited: bool,
}

impl MediaLibraryItem {
    /// Creates a new media library item with the given class name, ID, and display title.
    pub fn new(
        item_class: impl Into<String>,
        library_id: i64,
        display_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            item_class: item_class.into(),
            display_string: display_string.into(),
            small_artwork_mrl: None,
            primary_detail_string: None,
            secondary_detail_string: None,
            duration: VLC_TICK_INVALID,
            favorited: false,
        }
    }

    /// Compares item identity matching `item.class == libraryItem.class && item.libraryID == libraryItem.libraryID`.
    pub fn matches_identity(&self, other: &Self) -> bool {
        self.item_class == other.item_class && self.library_id == other.library_id
    }
}

/// Item wrapper pairing a `MediaLibraryItem` with its `VlcMediaLibraryParentGroupType`
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: MediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `[[VLCLibraryRepresentedItem alloc] initWithItem:item parentType:parentType]`.
    pub fn new(item: MediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Collection view item produced by `collection_view_item_for_represented_object_at_index_path`
/// (`VLCLibraryCarouselCollectionViewItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCarouselCollectionViewItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Lightweight library model snapshot passed to `VlcLibraryMusicCarouselItemsProvider`
/// (`VLCLibraryModel`).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryModel {
    pub audio_media: Vec<MediaLibraryItem>,
    pub albums: Vec<MediaLibraryItem>,
    pub artists: Vec<MediaLibraryItem>,
    pub genres: Vec<MediaLibraryItem>,
    pub recent_audio_media: Vec<MediaLibraryItem>,
    pub recently_added_audio_media: Vec<MediaLibraryItem>,
    pub favorite_audio_media: Vec<MediaLibraryItem>,
    pub metadata: VlcMeta,
}

impl VlcLibraryModel {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Callback fetching items for a Music carousel (`VLCLibraryMusicCarouselItemsProvider`).
///
/// Returning `None` keeps current items visible while a model cache loads.
/// Returning `Some(Vec::new())` clears the carousel when there are no items to show.
pub type VlcLibraryMusicCarouselItemsProvider =
    Arc<dyn Fn(&VlcLibraryModel) -> Option<Vec<MediaLibraryItem>> + Send + Sync>;

/// Pending background query token carrying the captured `_reloadGeneration`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ReloadJob {
    pub generation: usize,
}

/// Outcome of applying a fetched item batch via `apply_items`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ApplyOutcome {
    /// Another notification arrived while the query was in flight (or the data source
    /// disconnected); caller should coalesce into a single follow-up reload if still connected.
    CoalescedReloadNeeded,
    /// Provider returned `None` (`nil`); existing items remain visible unchanged.
    KeptExistingItems,
    /// Items were applied, the collection view was reloaded, and
    /// `VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED` was posted.
    Reloaded { item_count: usize },
}

/// Data source for macOS Music carousel collection views (`VLCLibraryMusicCarouselDataSource`).
pub struct VlcLibraryMusicCarouselDataSource {
    parent_type: VlcMediaLibraryParentGroupType,
    items_provider: VlcLibraryMusicCarouselItemsProvider,
    reset_notifications: Vec<String>,
    item_identifier: String,
    items: Vec<MediaLibraryItem>,
    reload_generation: usize,
    connected: bool,
    loading: bool,
    active_observers: Vec<String>,
    posted_notifications: Vec<String>,
    collection_view_reload_count: usize,
}

impl VlcLibraryMusicCarouselDataSource {
    /// Initializes a carousel data source with its parent group type, provider closure,
    /// reset notification list (automatically appending `VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED`),
    /// and collection-view item reuse identifier.
    ///
    /// Mirrors `initWithParentType:itemsProvider:resetNotifications:itemIdentifier:`.
    pub fn new<I, S>(
        parent_type: VlcMediaLibraryParentGroupType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: I,
        item_identifier: impl Into<String>,
    ) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut notifications: Vec<String> =
            reset_notifications.into_iter().map(Into::into).collect();
        notifications.push(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED.to_owned());

        Self {
            parent_type,
            items_provider,
            reset_notifications: notifications,
            item_identifier: item_identifier.into(),
            items: Vec::new(),
            reload_generation: 0,
            connected: false,
            loading: false,
            active_observers: Vec::new(),
            posted_notifications: Vec::new(),
            collection_view_reload_count: 0,
        }
    }

    pub fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    pub fn reset_notifications(&self) -> &[String] {
        &self.reset_notifications
    }

    pub fn item_identifier(&self) -> &str {
        &self.item_identifier
    }

    pub fn items(&self) -> &[MediaLibraryItem] {
        &self.items
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    pub fn reload_generation(&self) -> usize {
        self.reload_generation
    }

    pub fn active_observers(&self) -> &[String] {
        &self.active_observers
    }

    pub fn posted_notifications(&self) -> &[String] {
        &self.posted_notifications
    }

    pub fn collection_view_reload_count(&self) -> usize {
        self.collection_view_reload_count
    }

    /// Subscribes to reset notifications and triggers an initial reload if not already connected.
    ///
    /// Returns `Some(ReloadJob)` when an initial reload was scheduled, or `None` if already connected
    /// or already loading. Mirrors `connect` (when the model query is dispatched asynchronously).
    pub fn connect(&mut self) -> Option<ReloadJob> {
        if self.connected {
            return None;
        }
        self.connected = true;
        self.active_observers = self.reset_notifications.clone();
        self.begin_reload()
    }

    /// Unsubscribes all notification observers, marks the data source disconnected, and
    /// increments `reload_generation` to invalidate any in-flight background load.
    ///
    /// Mirrors `disconnect`.
    pub fn disconnect(&mut self) {
        self.active_observers.clear();
        self.connected = false;
        self.reload_generation = self.reload_generation.wrapping_add(1);
    }

    /// Handles a model-change notification by scheduling a reload.
    ///
    /// Mirrors `modelChanged:`.
    pub fn model_changed(&mut self, _notification_name: &str) -> Option<ReloadJob> {
        self.begin_reload()
    }

    /// Begins a reload cycle on the main thread if connected.
    ///
    /// Always increments `reload_generation` when connected so notifications arriving while
    /// `loading` is `true` coalesce into a follow-up reload upon completion.
    /// Mirrors the main-thread preamble of `reloadData`.
    pub fn begin_reload(&mut self) -> Option<ReloadJob> {
        if !self.connected {
            return None;
        }

        let generation = self.reload_generation.wrapping_add(1);
        self.reload_generation = generation;
        if self.loading {
            return None;
        }
        self.loading = true;
        Some(ReloadJob { generation })
    }

    /// Executes the provider closure against an optional library model snapshot.
    ///
    /// Mirrors `model != nil ? [provider(model) copy] : @[]`.
    pub fn fetch_items(&self, model: Option<&VlcLibraryModel>) -> Option<Vec<MediaLibraryItem>> {
        match model {
            Some(m) => (self.items_provider)(m),
            None => Some(Vec::new()),
        }
    }

    /// Applies the fetched items for `generation` on the main thread.
    ///
    /// Mirrors `applyItems:generation:`. Note that when `ApplyOutcome::CoalescedReloadNeeded` is
    /// returned, the caller should invoke `begin_reload()` (which is a no-op if disconnected).
    pub fn apply_items(
        &mut self,
        items: Option<Vec<MediaLibraryItem>>,
        generation: usize,
    ) -> ApplyOutcome {
        self.loading = false;
        if generation != self.reload_generation {
            // Coalesce notifications received during the previous query into one reload.
            return ApplyOutcome::CoalescedReloadNeeded;
        }
        let Some(new_items) = items else {
            return ApplyOutcome::KeptExistingItems;
        };

        self.items = new_items;
        self.collection_view_reload_count = self.collection_view_reload_count.saturating_add(1);
        self.posted_notifications
            .push(VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED.to_owned());

        ApplyOutcome::Reloaded {
            item_count: self.items.len(),
        }
    }

    /// Synchronous convenience driver mirroring `reloadData` + background fetch + `applyItems:generation:`.
    ///
    /// If `disconnect` was not called and a generation mismatch occurs, coalesces into one
    /// follow-up reload; if disconnected, stops cleanly.
    pub fn reload_data_sync(&mut self, model: Option<&VlcLibraryModel>) -> Option<ApplyOutcome> {
        let mut job = self.begin_reload()?;
        loop {
            let fetched = self.fetch_items(model);
            match self.apply_items(fetched, job.generation) {
                ApplyOutcome::CoalescedReloadNeeded => {
                    if let Some(next_job) = self.begin_reload() {
                        job = next_job;
                        continue;
                    }
                    return Some(ApplyOutcome::CoalescedReloadNeeded);
                }
                outcome => return Some(outcome),
            }
        }
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn collection_view_number_of_items_in_section(&self, _section: usize) -> usize {
        self.items.len()
    }

    /// Mirrors `representedItemAtIndexPath:`.
    pub fn represented_item_at_index_path(
        &self,
        index_path: Option<IndexPath>,
    ) -> Option<VlcLibraryRepresentedItem> {
        let item = self.library_item_at_index_path(index_path)?;
        Some(VlcLibraryRepresentedItem::new(item.clone(), self.parent_type))
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn collection_view_item_for_represented_object_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> VlcLibraryCarouselCollectionViewItem {
        VlcLibraryCarouselCollectionViewItem {
            identifier: self.item_identifier.clone(),
            index_path,
            represented_item: self.represented_item_at_index_path(Some(index_path)),
        }
    }

    /// Mirrors `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(
        &self,
        index_path: Option<IndexPath>,
    ) -> Option<&MediaLibraryItem> {
        let path = index_path?;
        if path.section != 0 || path.item >= self.items.len() {
            return None;
        }
        self.items.get(path.item)
    }

    /// Mirrors `indexPathForLibraryItem:`.
    pub fn index_path_for_library_item(
        &self,
        library_item: &MediaLibraryItem,
    ) -> Option<IndexPath> {
        self.items
            .iter()
            .position(|item| item.matches_identity(library_item))
            .map(|index| IndexPath::new(index, 0))
    }

    /// Mirrors `representedItemsAtIndexPaths:forCollectionView:`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<IndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(represented) = self.represented_item_at_index_path(Some(index_path)) {
                represented_items.push(represented);
            }
        }
        represented_items
    }

    /// Mirrors `supplementaryDetailViewKind`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_album(id: i64, title: &str) -> MediaLibraryItem {
        MediaLibraryItem::new("VLCMediaLibraryAlbum", id, title)
    }

    #[test]
    fn init_appends_all_caches_dropped_and_connect_is_idempotent() {
        let provider: VlcLibraryMusicCarouselItemsProvider =
            Arc::new(|model| Some(model.albums.clone()));
        let mut ds = VlcLibraryMusicCarouselDataSource::new(
            VlcMediaLibraryParentGroupType::Album,
            provider,
            ["VLCLibraryModelAlbumListReset"],
            "VLCLibraryCarouselCollectionViewItemIdentifier",
        );

        assert_eq!(
            ds.reset_notifications(),
            &[
                "VLCLibraryModelAlbumListReset".to_owned(),
                VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED.to_owned(),
            ]
        );
        assert!(!ds.is_connected());
        assert!(ds.active_observers().is_empty());

        let first_job = ds.connect();
        assert_eq!(first_job, Some(ReloadJob { generation: 1 }));
        assert!(ds.is_connected());
        assert!(ds.is_loading());
        assert_eq!(ds.active_observers(), ds.reset_notifications());

        // Second connect must be a no-op.
        assert_eq!(ds.connect(), None);
        assert_eq!(ds.reload_generation(), 1);
    }

    #[test]
    fn reload_coalesces_notifications_while_loading() {
        let provider: VlcLibraryMusicCarouselItemsProvider =
            Arc::new(|model| Some(model.albums.clone()));
        let mut ds = VlcLibraryMusicCarouselDataSource::new(
            VlcMediaLibraryParentGroupType::Album,
            provider,
            ["VLCLibraryModelAlbumListReset"],
            "CarouselItem",
        );

        let job1 = ds.connect().expect("initial connect schedules reload");
        assert_eq!(job1.generation, 1);

        // Two notifications arrive while the first query is still running.
        assert_eq!(ds.model_changed("VLCLibraryModelAlbumListReset"), None);
        assert_eq!(ds.model_changed("VLCLibraryModelAllCachesDropped"), None);
        assert_eq!(ds.reload_generation(), 3);
        assert!(ds.is_loading());

        // Stale generation completes: must not overwrite items or post notification,
        // and must signal coalesced reload.
        let outcome1 = ds.apply_items(Some(vec![sample_album(1, "Stale")]), job1.generation);
        assert_eq!(outcome1, ApplyOutcome::CoalescedReloadNeeded);
        assert!(!ds.is_loading());
        assert!(ds.items().is_empty());
        assert_eq!(ds.collection_view_reload_count(), 0);
        assert!(ds.posted_notifications().is_empty());

        // Coalesced follow-up reload succeeds on the latest generation.
        let job2 = ds.begin_reload().expect("coalesced reload starts");
        assert_eq!(job2.generation, 4);
        let outcome2 = ds.apply_items(Some(vec![sample_album(2, "Fresh")]), job2.generation);
        assert_eq!(outcome2, ApplyOutcome::Reloaded { item_count: 1 });
        assert_eq!(ds.items().len(), 1);
        assert_eq!(ds.items()[0].display_string, "Fresh");
        assert_eq!(ds.collection_view_reload_count(), 1);
        assert_eq!(
            ds.posted_notifications(),
            &[VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED.to_owned()]
        );
    }

    #[test]
    fn nil_provider_keeps_existing_items_while_missing_model_clears() {
        let return_none = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&return_none);
        let provider: VlcLibraryMusicCarouselItemsProvider = Arc::new(move |model| {
            if flag.load(std::sync::atomic::Ordering::Relaxed) {
                None
            } else {
                Some(model.albums.clone())
            }
        });

        let mut ds = VlcLibraryMusicCarouselDataSource::new(
            VlcMediaLibraryParentGroupType::Album,
            provider,
            ["VLCLibraryModelAlbumListReset"],
            "CarouselItem",
        );

        let mut model = VlcLibraryModel::new();
        model.albums.push(sample_album(10, "Keep Me"));

        let job = ds.connect().unwrap();
        let fetched = ds.fetch_items(Some(&model));
        assert_eq!(
            ds.apply_items(fetched, job.generation),
            ApplyOutcome::Reloaded { item_count: 1 }
        );
        assert_eq!(ds.collection_view_reload_count(), 1);

        // Provider returning None preserves existing items without reloading collectionView.
        return_none.store(true, std::sync::atomic::Ordering::Relaxed);
        let outcome = ds.reload_data_sync(Some(&model));
        assert_eq!(outcome, Some(ApplyOutcome::KeptExistingItems));
        assert_eq!(ds.items().len(), 1);
        assert_eq!(ds.items()[0].library_id, 10);
        assert_eq!(ds.collection_view_reload_count(), 1);

        // Missing model (None) evaluates to empty array, clearing items and reloading.
        let outcome = ds.reload_data_sync(None);
        assert_eq!(outcome, Some(ApplyOutcome::Reloaded { item_count: 0 }));
        assert!(ds.items().is_empty());
        assert_eq!(ds.collection_view_reload_count(), 2);
    }

    #[test]
    fn collection_view_lookup_and_identity_matching() {
        let provider: VlcLibraryMusicCarouselItemsProvider =
            Arc::new(|model| Some(model.audio_media.clone()));
        let mut ds = VlcLibraryMusicCarouselDataSource::new(
            VlcMediaLibraryParentGroupType::RecentAudios,
            provider,
            ["VLCLibraryModelRecentAudioMediaListReset"],
            "CarouselCell",
        );

        let mut model = VlcLibraryModel::new();
        let track = MediaLibraryItem::new("VLCMediaLibraryMediaItem", 42, "Track 42");
        let album = MediaLibraryItem::new("VLCMediaLibraryAlbum", 42, "Album 42");
        model.audio_media.push(track.clone());
        model.audio_media.push(album.clone());

        ds.connect();
        let _ = ds.apply_items(ds.fetch_items(Some(&model)), 1);

        assert_eq!(ds.collection_view_number_of_items_in_section(0), 2);
        assert_eq!(ds.supplementary_detail_view_kind(), "");

        // Out-of-bounds and non-zero section queries return None.
        assert!(ds.library_item_at_index_path(None).is_none());
        assert!(ds.library_item_at_index_path(Some(IndexPath::new(0, 1))).is_none());
        assert!(ds.library_item_at_index_path(Some(IndexPath::new(2, 0))).is_none());

        let view_item =
            ds.collection_view_item_for_represented_object_at_index_path(IndexPath::new(1, 0));
        assert_eq!(view_item.identifier, "CarouselCell");
        assert_eq!(
            view_item.represented_item.as_ref().unwrap().parent_type,
            VlcMediaLibraryParentGroupType::RecentAudios
        );
        assert_eq!(
            view_item.represented_item.as_ref().unwrap().item.display_string,
            "Album 42"
        );

        // Identity matching checks both class and library_id.
        let same_id_other_class = MediaLibraryItem::new("VLCMediaLibraryArtist", 42, "Artist 42");
        assert_eq!(ds.index_path_for_library_item(&same_id_other_class), None);
        assert_eq!(
            ds.index_path_for_library_item(&album),
            Some(IndexPath::new(1, 0))
        );

        let mut paths = HashSet::new();
        paths.insert(IndexPath::new(0, 0));
        paths.insert(IndexPath::new(99, 0));
        let represented = ds.represented_items_at_index_paths(&paths);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].item.library_id, 42);
        assert_eq!(represented[0].item.item_class, "VLCMediaLibraryMediaItem");
    }

    #[test]
    fn disconnect_invalidates_inflight_reload_and_stops_reloading() {
        let provider: VlcLibraryMusicCarouselItemsProvider =
            Arc::new(|model| Some(model.albums.clone()));
        let mut ds = VlcLibraryMusicCarouselDataSource::new(
            VlcMediaLibraryParentGroupType::Album,
            provider,
            ["VLCLibraryModelAlbumListReset"],
            "CarouselItem",
        );

        let job = ds.connect().unwrap();
        assert_eq!(job.generation, 1);

        ds.disconnect();
        assert!(!ds.is_connected());
        assert!(ds.active_observers().is_empty());
        assert_eq!(ds.reload_generation(), 2);

        // Completion of pre-disconnect load observes mismatch and cannot schedule a new load.
        let outcome = ds.apply_items(Some(vec![sample_album(7, "Ignored")]), job.generation);
        assert_eq!(outcome, ApplyOutcome::CoalescedReloadNeeded);
        assert_eq!(ds.begin_reload(), None);
        assert!(!ds.is_loading());
        assert!(ds.items().is_empty());
        assert_eq!(ds.collection_view_reload_count(), 0);
        assert!(ds.posted_notifications().is_empty());
    }
}
