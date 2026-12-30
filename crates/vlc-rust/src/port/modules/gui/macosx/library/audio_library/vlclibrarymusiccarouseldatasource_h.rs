//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselDataSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/audio-library/VLCLibraryMusicCarouselDataSource.h` (~48 LOC)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module declares the pure-Rust equivalent of
//! `VLCLibraryMusicCarouselDataSource`, its notification constant
//! (`VLCLibraryMusicCarouselDataSourceReloaded`), the
//! `VLCLibraryMusicCarouselItemsProvider` callback contract, and the supporting
//! `VLCLibraryCollectionViewDataSource` / `VLCMediaLibraryItemProtocol` types
//! required to operate a music carousel data source without Cocoa/AppKit.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Notification name posted when the music carousel data source finishes
/// applying a new snapshot (`VLCLibraryMusicCarouselDataSourceReloaded`).
pub const VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED: &str =
    "VLCLibraryMusicCarouselDataSourceReloaded";

/// Notification name broadcast when all library model caches are dropped
/// (`VLCLibraryModelAllCachesDropped`).
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Media library parent group categories (`VLCMediaLibraryParentGroupType`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `usize` discriminant to [`VlcMediaLibraryParentGroupType`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            8 => Some(Self::AudioLibrary),
            9 => Some(Self::RecentAudios),
            10 => Some(Self::RecentVideos),
            11 => Some(Self::VideoLibrary),
            12 => Some(Self::RecentlyAddedVideos),
            13 => Some(Self::RecentlyAddedAudios),
            14 => Some(Self::FavoriteAudios),
            15 => Some(Self::MostPlayedAudios),
            16 => Some(Self::AllFavorites),
            _ => None,
        }
    }

    /// Returns the raw discriminant value.
    pub const fn as_raw(self) -> usize {
        self as usize
    }
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Section-and-item coordinate inside a collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    /// Creates a new [`VlcIndexPath`] for `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Lightweight handle representing an attached `NSCollectionView`
/// (`VLCLibraryMusicCarouselDataSource.collectionView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcCollectionViewHandle {
    pub id: u64,
    pub identifier: String,
    pub reload_count: usize,
}

impl VlcCollectionViewHandle {
    /// Creates a new [`VlcCollectionViewHandle`] with a numeric ID and identifier.
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            reload_count: 0,
        }
    }

    /// Records a `reloadData` invocation on the collection view.
    pub fn mark_reloaded(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Protocol surface for media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    /// Unique persistent identifier of the library item (`libraryID`).
    fn library_id(&self) -> i64;

    /// Concrete item type tag (used when matching items across reloads).
    fn item_kind(&self) -> &str;

    /// Primary display title (`displayString`).
    fn display_string(&self) -> &str;

    /// Secondary detail text (`detailString`).
    fn detail_string(&self) -> &str {
        ""
    }

    /// Total duration in VLC ticks, or [`VLC_TICK_INVALID`] when inapplicable.
    fn duration(&self) -> VlcTick {
        VLC_TICK_INVALID
    }
}

/// Concrete pure-Rust media library item implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub item_kind: String,
    pub display_string: String,
    pub detail_string: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryItem {
    /// Creates a new media library item with the given identity and display title.
    pub fn new(
        library_id: i64,
        item_kind: impl Into<String>,
        display_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            item_kind: item_kind.into(),
            display_string: display_string.into(),
            detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches a secondary detail string.
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail_string = detail.into();
        self
    }

    /// Attaches a duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Attaches metadata fields.
    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn item_kind(&self) -> &str {
        &self.item_kind
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn detail_string(&self) -> &str {
        &self.detail_string
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Pairs a media library item with its parent group type (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Constructs a represented item (`initWithItem:parentType:`).
    pub fn new(item: VlcMediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of `VLCLibraryModel` passed to
/// [`VlcLibraryMusicCarouselItemsProvider`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryModel {
    pub cache_ready: bool,
    pub items: Vec<VlcMediaLibraryItem>,
}

impl VlcLibraryModel {
    /// Creates a model snapshot with explicit cache readiness and items.
    pub fn new(cache_ready: bool, items: Vec<VlcMediaLibraryItem>) -> Self {
        Self { cache_ready, items }
    }
}

/// Callback invoked to fetch items for a Music carousel
/// (`VLCLibraryMusicCarouselItemsProvider`).
///
/// Matches the upstream contract:
/// - Return `None` (`nil`) to keep the currently visible items unchanged while a
///   model cache loads.
/// - Return `Some(vec![])` (empty array) when there are no items to show.
/// - Return `Some(items)` to replace the visible carousel items.
pub type VlcLibraryMusicCarouselItemsProvider =
    Arc<dyn Fn(&VlcLibraryModel) -> Option<Vec<VlcMediaLibraryItem>> + Send + Sync>;

/// Base lifecycle protocol (`VLCLibraryDataSource`).
pub trait VlcLibraryDataSource {
    fn connect(&mut self);
    fn disconnect(&mut self);
}

/// Collection view data source protocol (`VLCLibraryCollectionViewDataSource`).
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> &str;

    fn number_of_items_in_section(&self, section: usize) -> usize;

    fn library_item_at_index_path(&self, index_path: VlcIndexPath)
    -> Option<&VlcMediaLibraryItem>;

    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryItem,
    ) -> Option<VlcIndexPath>;

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem>;

    fn reload_data(&mut self);
}

/// Outcome of applying an asynchronous or synchronous reload step.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcCarouselReloadOutcome {
    /// Data source is disconnected; no reload occurred.
    Disconnected,
    /// A reload is already in flight; the newer generation will coalesce on completion.
    CoalescedInFlight { generation: usize },
    /// A stale generation finished and triggered a follow-up reload.
    SupersededNeedsReload,
    /// Provider returned `None`; existing items remain visible unchanged.
    KeptExistingItems,
    /// Snapshot was replaced, the collection view was reloaded, and
    /// [`VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED`] should be posted.
    Reloaded { item_count: usize },
}

/// Pure-Rust port of `@interface VLCLibraryMusicCarouselDataSource`.
#[derive(Clone)]
pub struct VlcLibraryMusicCarouselDataSource {
    parent_type: VlcMediaLibraryParentGroupType,
    items_provider: VlcLibraryMusicCarouselItemsProvider,
    reset_notifications: Vec<String>,
    item_identifier: String,
    collection_view: Option<VlcCollectionViewHandle>,
    items: Vec<VlcMediaLibraryItem>,
    reload_generation: usize,
    connected: bool,
    loading: bool,
    notifications_posted: usize,
}

impl fmt::Debug for VlcLibraryMusicCarouselDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryMusicCarouselDataSource")
            .field("parent_type", &self.parent_type)
            .field("reset_notifications", &self.reset_notifications)
            .field("item_identifier", &self.item_identifier)
            .field("collection_view", &self.collection_view)
            .field("items_len", &self.items.len())
            .field("reload_generation", &self.reload_generation)
            .field("connected", &self.connected)
            .field("loading", &self.loading)
            .field("notifications_posted", &self.notifications_posted)
            .finish()
    }
}

impl VlcLibraryMusicCarouselDataSource {
    /// Initializes a carousel data source
    /// (`initWithParentType:itemsProvider:resetNotifications:itemIdentifier:`).
    ///
    /// Automatically appends [`VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED`] to
    /// `reset_notifications`, matching upstream behavior.
    pub fn new(
        parent_type: VlcMediaLibraryParentGroupType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        mut reset_notifications: Vec<String>,
        item_identifier: impl Into<String>,
    ) -> Self {
        if !reset_notifications
            .iter()
            .any(|n| n == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED)
        {
            reset_notifications.push(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED.to_string());
        }
        Self {
            parent_type,
            items_provider,
            reset_notifications,
            item_identifier: item_identifier.into(),
            collection_view: None,
            items: Vec::new(),
            reload_generation: 0,
            connected: false,
            loading: false,
            notifications_posted: 0,
        }
    }

    /// Validated constructor returning [`VlcError::InvalidArg`] if
    /// `item_identifier` is empty.
    pub fn try_new(
        parent_type: VlcMediaLibraryParentGroupType,
        items_provider: VlcLibraryMusicCarouselItemsProvider,
        reset_notifications: Vec<String>,
        item_identifier: impl Into<String>,
    ) -> VlcResult<Self> {
        let item_identifier = item_identifier.into();
        if item_identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "item_identifier must not be empty".to_string(),
            ));
        }
        Ok(Self::new(
            parent_type,
            items_provider,
            reset_notifications,
            item_identifier,
        ))
    }

    /// Convenience constructor accepting a plain closure or function pointer.
    pub fn from_provider_fn<F>(
        parent_type: VlcMediaLibraryParentGroupType,
        provider: F,
        reset_notifications: Vec<String>,
        item_identifier: impl Into<String>,
    ) -> Self
    where
        F: Fn(&VlcLibraryModel) -> Option<Vec<VlcMediaLibraryItem>> + Send + Sync + 'static,
    {
        Self::new(
            parent_type,
            Arc::new(provider),
            reset_notifications,
            item_identifier,
        )
    }

    /// Returns the configured [`VlcMediaLibraryParentGroupType`].
    pub const fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    /// Returns the subscribed reset notification names.
    pub fn reset_notifications(&self) -> &[String] {
        &self.reset_notifications
    }

    /// Returns the collection view item reuse identifier (`itemIdentifier`).
    pub fn item_identifier(&self) -> &str {
        &self.item_identifier
    }

    /// Returns the currently attached collection view handle, if any.
    pub fn collection_view(&self) -> Option<&VlcCollectionViewHandle> {
        self.collection_view.as_ref()
    }

    /// Returns a mutable reference to the attached collection view handle, if any.
    pub fn collection_view_mut(&mut self) -> Option<&mut VlcCollectionViewHandle> {
        self.collection_view.as_mut()
    }

    /// Attaches or clears the target collection view (`setCollectionView:`).
    pub fn set_collection_view(&mut self, collection_view: Option<VlcCollectionViewHandle>) {
        self.collection_view = collection_view;
    }

    /// Returns whether the data source is currently connected to notifications.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns whether a background provider fetch is currently marked in flight.
    pub const fn is_loading(&self) -> bool {
        self.loading
    }

    /// Returns the monotonic reload generation counter.
    pub const fn reload_generation(&self) -> usize {
        self.reload_generation
    }

    /// Returns the number of [`VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED`]
    /// notifications emitted.
    pub const fn notifications_posted(&self) -> usize {
        self.notifications_posted
    }

    /// Returns the currently visible carousel items.
    pub fn items(&self) -> &[VlcMediaLibraryItem] {
        &self.items
    }

    /// Returns a [`VlcLibraryRepresentedItem`] for `index_path` if valid.
    pub fn represented_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<VlcLibraryRepresentedItem> {
        self.library_item_at_index_path(index_path)
            .cloned()
            .map(|item| VlcLibraryRepresentedItem::new(item, self.parent_type))
    }

    /// Begins an asynchronous reload cycle, returning `Some(generation)` when a
    /// fetch should be dispatched, or `None` if disconnected or coalesced into an
    /// already running fetch.
    pub fn begin_reload(&mut self) -> Option<usize> {
        if !self.connected {
            return None;
        }
        self.reload_generation = self.reload_generation.saturating_add(1);
        if self.loading {
            return None;
        }
        self.loading = true;
        Some(self.reload_generation)
    }

    /// Completes an asynchronous reload cycle with `fetched_items` (`None` keeps
    /// existing items visible; `Some(vec)` replaces them).
    pub fn apply_items(
        &mut self,
        fetched_items: Option<Vec<VlcMediaLibraryItem>>,
        generation: usize,
    ) -> VlcCarouselReloadOutcome {
        self.loading = false;
        if generation != self.reload_generation {
            return VlcCarouselReloadOutcome::SupersededNeedsReload;
        }
        let Some(new_items) = fetched_items else {
            return VlcCarouselReloadOutcome::KeptExistingItems;
        };

        let item_count = new_items.len();
        self.items = new_items;
        if let Some(cv) = self.collection_view.as_mut() {
            cv.mark_reloaded();
        }
        self.notifications_posted = self.notifications_posted.saturating_add(1);
        VlcCarouselReloadOutcome::Reloaded { item_count }
    }

    /// Synchronously evaluates the configured items provider against `model`
    /// (passing `Some(empty)` when `model` is `None`, matching upstream) and
    /// applies the result.
    pub fn reload_with_model(&mut self, model: Option<&VlcLibraryModel>) -> VlcCarouselReloadOutcome {
        if !self.connected {
            return VlcCarouselReloadOutcome::Disconnected;
        }
        let generation = match self.begin_reload() {
            Some(g) => g,
            None => {
                return VlcCarouselReloadOutcome::CoalescedInFlight {
                    generation: self.reload_generation,
                };
            }
        };
        let fetched = match model {
            Some(m) => (self.items_provider)(m),
            None => Some(Vec::new()),
        };
        self.apply_items(fetched, generation)
    }

    /// Handles a notification by name if it is registered in
    /// [`reset_notifications`](Self::reset_notifications).
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        model: Option<&VlcLibraryModel>,
    ) -> Option<VlcCarouselReloadOutcome> {
        if !self.connected {
            return None;
        }
        if self
            .reset_notifications
            .iter()
            .any(|name| name == notification_name)
        {
            Some(self.reload_with_model(model))
        } else {
            None
        }
    }
}

impl VlcLibraryDataSource for VlcLibraryMusicCarouselDataSource {
    fn connect(&mut self) {
        if self.connected {
            return;
        }
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
        self.loading = false;
        self.reload_generation = self.reload_generation.saturating_add(1);
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryMusicCarouselDataSource {
    fn supplementary_detail_view_kind(&self) -> &str {
        ""
    }

    fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 { self.items.len() } else { 0 }
    }

    fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<&VlcMediaLibraryItem> {
        if index_path.section != 0 {
            return None;
        }
        self.items.get(index_path.item)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryItem,
    ) -> Option<VlcIndexPath> {
        self.items
            .iter()
            .position(|item| {
                item.item_kind() == library_item.item_kind()
                    && item.library_id() == library_item.library_id()
            })
            .map(|idx| VlcIndexPath::new(0, idx))
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        index_paths
            .iter()
            .filter_map(|&path| self.represented_item_at_index_path(path))
            .collect()
    }

    fn reload_data(&mut self) {
        let _ = self.begin_reload();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_album(id: i64, title: &str) -> VlcMediaLibraryItem {
        VlcMediaLibraryItem::new(id, "VLCMediaLibraryAlbum", title)
            .with_duration(vlc_tick_from_sec(180))
    }

    #[test]
    fn test_constructor_appends_all_caches_dropped_and_validates_id() {
        let ds = VlcLibraryMusicCarouselDataSource::from_provider_fn(
            VlcMediaLibraryParentGroupType::Album,
            |model| Some(model.items.clone()),
            vec!["VLCLibraryModelAudioMediaListReset".to_string()],
            "CarouselItemIdentifier",
        );

        assert_eq!(ds.parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert_eq!(ds.item_identifier(), "CarouselItemIdentifier");
        assert_eq!(
            ds.reset_notifications(),
            &[
                "VLCLibraryModelAudioMediaListReset".to_string(),
                VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED.to_string(),
            ]
        );
        assert!(!ds.is_connected());
        assert_eq!(
            VLC_LIBRARY_MUSIC_CAROUSEL_DATA_SOURCE_RELOADED,
            "VLCLibraryMusicCarouselDataSourceReloaded"
        );

        let err = VlcLibraryMusicCarouselDataSource::try_new(
            VlcMediaLibraryParentGroupType::Artist,
            Arc::new(|_| None),
            Vec::new(),
            "",
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_provider_none_preserves_existing_items_and_empty_clears() {
        let mut ds = VlcLibraryMusicCarouselDataSource::from_provider_fn(
            VlcMediaLibraryParentGroupType::RecentAudios,
            |model| {
                if model.cache_ready {
                    Some(model.items.clone())
                } else {
                    None
                }
            },
            vec!["VLCLibraryModelRecentsListReset".to_string()],
            "CarouselCell",
        );
        ds.set_collection_view(Some(VlcCollectionViewHandle::new(1, "MusicCarousel")));
        ds.connect();

        let populated = VlcLibraryModel::new(
            true,
            vec![sample_album(10, "First"), sample_album(20, "Second")],
        );
        assert_eq!(
            ds.reload_with_model(Some(&populated)),
            VlcCarouselReloadOutcome::Reloaded { item_count: 2 }
        );
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.collection_view().unwrap().reload_count, 1);
        assert_eq!(ds.notifications_posted(), 1);

        // Returning None while cache reloads must keep existing items visible.
        let uncached = VlcLibraryModel::new(false, Vec::new());
        assert_eq!(
            ds.reload_with_model(Some(&uncached)),
            VlcCarouselReloadOutcome::KeptExistingItems
        );
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(ds.collection_view().unwrap().reload_count, 1);
        assert_eq!(ds.notifications_posted(), 1);

        // Returning Some(empty) clears items and emits reload notification.
        let empty_ready = VlcLibraryModel::new(true, Vec::new());
        assert_eq!(
            ds.handle_notification(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, Some(&empty_ready)),
            Some(VlcCarouselReloadOutcome::Reloaded { item_count: 0 })
        );
        assert_eq!(ds.number_of_items_in_section(0), 0);
        assert_eq!(ds.collection_view().unwrap().reload_count, 2);
        assert_eq!(ds.notifications_posted(), 2);
    }

    #[test]
    fn test_generation_coalescing_and_disconnect_invalidation() {
        let mut ds = VlcLibraryMusicCarouselDataSource::from_provider_fn(
            VlcMediaLibraryParentGroupType::FavoriteAudios,
            |model| Some(model.items.clone()),
            Vec::new(),
            "CarouselCell",
        );

        assert_eq!(ds.begin_reload(), None);
        ds.connect();

        let generation_1 = ds.begin_reload().expect("first reload starts");
        assert!(ds.is_loading());
        // Coalesced while in flight; bumps generation internally.
        assert_eq!(ds.begin_reload(), None);
        assert!(ds.reload_generation() > generation_1);

        assert_eq!(
            ds.apply_items(Some(vec![sample_album(1, "Stale")]), generation_1),
            VlcCarouselReloadOutcome::SupersededNeedsReload
        );
        assert!(!ds.is_loading());
        assert!(ds.items().is_empty());

        let generation_3 = ds.begin_reload().expect("follow-up reload starts");
        ds.disconnect();
        assert_eq!(
            ds.apply_items(Some(vec![sample_album(2, "AfterDisconnect")]), generation_3),
            VlcCarouselReloadOutcome::SupersededNeedsReload
        );
        assert!(ds.items().is_empty());
    }

    #[test]
    fn test_collection_view_data_source_index_paths_and_represented_items() {
        let mut ds = VlcLibraryMusicCarouselDataSource::from_provider_fn(
            VlcMediaLibraryParentGroupType::MostPlayedAudios,
            |model| Some(model.items.clone()),
            Vec::new(),
            "CarouselCell",
        );
        ds.connect();

        let a = sample_album(101, "Alpha");
        let b = sample_album(202, "Beta");
        let model = VlcLibraryModel::new(true, vec![a.clone(), b.clone()]);
        assert_eq!(
            ds.reload_with_model(Some(&model)),
            VlcCarouselReloadOutcome::Reloaded { item_count: 2 }
        );

        assert_eq!(ds.supplementary_detail_view_kind(), "");
        assert_eq!(ds.number_of_items_in_section(1), 0);
        assert_eq!(
            ds.library_item_at_index_path(VlcIndexPath::new(0, 1))
                .map(|i| i.display_string()),
            Some("Beta")
        );
        assert_eq!(
            ds.library_item_at_index_path(VlcIndexPath::new(1, 0)),
            None
        );
        assert_eq!(
            ds.index_path_for_library_item(&b),
            Some(VlcIndexPath::new(0, 1))
        );

        let mut query = BTreeSet::new();
        query.insert(VlcIndexPath::new(0, 0));
        query.insert(VlcIndexPath::new(0, 5));
        let represented = ds.represented_items_at_index_paths(&query);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].item, a);
        assert_eq!(
            represented[0].parent_type,
            VlcMediaLibraryParentGroupType::MostPlayedAudios
        );
    }
}
