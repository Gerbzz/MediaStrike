//! Pure-Rust port of `videolan/vlc`'s `VLCLibraryPlaylistDataSource`.
//!
//! Upstream source: `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistDataSource.m`
//! (and accompanying declarations in `VLCLibraryPlaylistDataSource.h`).
//!
//! Original copyright & license:
//! Copyright (C) 2023 VLC authors and VideoLAN (Claudio Cambra).
//! Licensed under the GNU General Public License as published by the Free Software Foundation;
//! either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later /
//! LGPL-2.1-or-later provenance preserved for MediaStrike).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};

use crate::prelude::*;

/// Notification name posted when a media item is updated in the library model.
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelMediaItemUpdated";
/// Notification name posted when a playlist is added in the library model.
pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str = "VLCLibraryModelPlaylistAdded";
/// Notification name posted when a playlist is updated in the library model.
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str = "VLCLibraryModelPlaylistUpdated";
/// Notification name posted when a playlist is deleted in the library model.
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str = "VLCLibraryModelPlaylistDeleted";

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";
/// Nib name for the playlist media-item list supplementary detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_NIB: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailView";
/// Supplementary element kind for the media-item list detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";
/// Supplementary element identifier for the media-item list detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Localized fallback detail string when no playlist is selected (`_NS("Select a playlist")`).
pub const FALLBACK_SELECT_PLAYLIST_DETAIL: &str = "Select a playlist";

/// Cache mutation action triggered by library model notifications (`VLCLibraryDataSourceCacheAction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryDataSourceCacheAction {
    /// Replace an existing cached playlist in place (`VLCLibraryDataSourceCacheUpdateAction`).
    Update,
    /// Remove an existing cached playlist (`VLCLibraryDataSourceCacheDeleteAction`).
    Delete,
}

/// Media library playlist type filter (`vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlPlaylistType {
    /// Include all playlists (`VLC_ML_PLAYLIST_TYPE_ALL`).
    #[default]
    All = 0,
    /// Playlists containing at least one audio item (`VLC_ML_PLAYLIST_TYPE_AUDIO`).
    Audio = 1,
    /// Playlists containing at least one video item (`VLC_ML_PLAYLIST_TYPE_VIDEO`).
    Video = 2,
    /// Playlists containing strictly audio items (`VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`).
    AudioOnly = 3,
    /// Playlists containing strictly video items (`VLC_ML_PLAYLIST_TYPE_VIDEO_ONLY`).
    VideoOnly = 4,
}

/// Parent group context used when constructing `VLCLibraryRepresentedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaLibraryParentGroupType {
    /// Unknown parent group (`VLCMediaLibraryParentGroupTypeUnknown`).
    #[default]
    Unknown,
    /// Playlist parent group (`VLCMediaLibraryParentGroupTypePlaylist`).
    Playlist,
    /// Album parent group.
    Album,
    /// Artist parent group.
    Artist,
    /// Genre parent group.
    Genre,
}

/// Notification observer channels managed by `LibraryPlaylistDataSource`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryNotificationKind {
    MediaItemUpdated,
    PlaylistAdded,
    PlaylistUpdated,
    PlaylistDeleted,
}

/// Incoming library model event dispatched to the data source.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryNotification {
    MediaItemUpdated(MediaLibraryMediaItem),
    PlaylistsReset,
    PlaylistUpdated(MediaLibraryPlaylist),
    PlaylistDeleted(i64),
}

/// Common protocol implemented by library media items and playlists (`VLCMediaLibraryItemProtocol`).
pub trait MediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn primary_detail_string(&self) -> &str;
    fn secondary_detail_string(&self) -> &str;
}

/// Cached media item stored inside a media library playlist (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub secondary_detail: String,
    pub duration: VlcTick,
    pub last_position: f32,
    pub play_count: u32,
    pub meta: VlcMeta,
}

impl MediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            secondary_detail: String::new(),
            duration: VLC_TICK_INVALID,
            last_position: 0.0,
            play_count: 0,
            meta: VlcMeta::new(),
        }
    }
}

impl MediaLibraryItemProtocol for MediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn primary_detail_string(&self) -> &str {
        &self.title
    }

    fn secondary_detail_string(&self) -> &str {
        &self.secondary_detail
    }
}

/// Cached playlist entry (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub playlist_type: VlcMlPlaylistType,
    pub media_items: Vec<MediaLibraryMediaItem>,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
}

impl MediaLibraryPlaylist {
    pub fn new(library_id: i64, name: impl Into<String>, playlist_type: VlcMlPlaylistType) -> Self {
        let name = name.into();
        Self {
            library_id,
            primary_detail_string: name.clone(),
            secondary_detail_string: String::new(),
            name,
            playlist_type,
            media_items: Vec::new(),
        }
    }

    /// Mirrors `-[VLCMediaLibraryPlaylist updatePlaybackStateForCachedMediaItem:]`.
    /// Updates any cached media item matching `media_item.library_id` in place.
    pub fn update_playback_state_for_cached_media_item(
        &mut self,
        media_item: &MediaLibraryMediaItem,
    ) -> bool {
        let mut updated = false;
        for cached in &mut self.media_items {
            if cached.library_id == media_item.library_id {
                cached.last_position = media_item.last_position;
                cached.play_count = media_item.play_count;
                cached.duration = media_item.duration;
                updated = true;
            }
        }
        updated
    }
}

impl MediaLibraryItemProtocol for MediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn secondary_detail_string(&self) -> &str {
        &self.secondary_detail_string
    }
}

/// Polymorphic wrapper representing `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaLibraryItem {
    Playlist(MediaLibraryPlaylist),
    MediaItem(MediaLibraryMediaItem),
}

impl MediaLibraryItemProtocol for MediaLibraryItem {
    fn library_id(&self) -> i64 {
        match self {
            Self::Playlist(p) => p.library_id(),
            Self::MediaItem(m) => m.library_id(),
        }
    }

    fn primary_detail_string(&self) -> &str {
        match self {
            Self::Playlist(p) => p.primary_detail_string(),
            Self::MediaItem(m) => m.primary_detail_string(),
        }
    }

    fn secondary_detail_string(&self) -> &str {
        match self {
            Self::Playlist(p) => p.secondary_detail_string(),
            Self::MediaItem(m) => m.secondary_detail_string(),
        }
    }
}

/// Represented item pairing a library item with its parent group type (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRepresentedItem {
    pub item: Option<MediaLibraryItem>,
    pub parent_type: MediaLibraryParentGroupType,
}

impl LibraryRepresentedItem {
    pub fn new(item: Option<MediaLibraryItem>, parent_type: MediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Drag-and-drop pasteboard payload (`NSPasteboardItem` + `VLCAdditions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteboardItem {
    pub library_id: i64,
    pub primary_detail: String,
    pub is_playlist: bool,
}

impl PasteboardItem {
    pub fn from_library_item(item: &MediaLibraryItem) -> Self {
        Self {
            library_id: item.library_id(),
            primary_detail: item.primary_detail_string().to_string(),
            is_playlist: matches!(item, MediaLibraryItem::Playlist(_)),
        }
    }
}

/// Collection view item index path (`NSIndexPath` for item/section).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Backing library model store (`VLCLibraryModel`).
#[derive(Debug, Clone, Default)]
pub struct LibraryModel {
    playlists: Vec<MediaLibraryPlaylist>,
}

impl LibraryModel {
    pub fn new(playlists: Vec<MediaLibraryPlaylist>) -> Self {
        Self { playlists }
    }

    pub fn set_playlists(&mut self, playlists: Vec<MediaLibraryPlaylist>) {
        self.playlists = playlists;
    }

    /// Mirrors `-[VLCLibraryModel listOfPlaylistsOfType:]`.
    pub fn list_of_playlists_of_type(
        &self,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<MediaLibraryPlaylist> {
        if playlist_type == VlcMlPlaylistType::All {
            return self.playlists.clone();
        }
        self.playlists
            .iter()
            .filter(|p| p.playlist_type == playlist_type || p.playlist_type == VlcMlPlaylistType::All)
            .cloned()
            .collect()
    }
}

/// Stateful representation of an AppKit `NSTableView` driven by the data source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableViewState {
    pub id: usize,
    pub selected_row: Option<usize>,
    pub number_of_columns: usize,
    pub reload_count: usize,
    pub reloaded_row_column_batches: Vec<(Vec<usize>, Vec<usize>)>,
    pub removed_row_batches: Vec<Vec<usize>>,
}

impl TableViewState {
    pub fn new(id: usize, number_of_columns: usize) -> Self {
        Self {
            id,
            selected_row: None,
            number_of_columns,
            reload_count: 0,
            reloaded_row_column_batches: Vec::new(),
            removed_row_batches: Vec::new(),
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn reload_data_for_rows_and_columns(&mut self, rows: Vec<usize>, columns: Vec<usize>) {
        self.reloaded_row_column_batches.push((rows, columns));
    }

    pub fn remove_rows(&mut self, rows: Vec<usize>) {
        self.removed_row_batches.push(rows);
    }
}

/// Collection view item (`VLCLibraryCollectionViewItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: LibraryRepresentedItem,
}

/// Collection view supplementary detail view (`VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`).
#[derive(Debug, Clone, PartialEq)]
pub struct SupplementaryDetailView {
    pub kind: String,
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: LibraryRepresentedItem,
    pub selected_item: Option<LibraryCollectionViewItem>,
}

/// Stateful representation of an AppKit `NSCollectionView` and its `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionViewState {
    pub id: usize,
    pub registered_item_classes: HashMap<String, String>,
    pub registered_supplementary_nibs: HashMap<(String, String), String>,
    pub data_source_attached: bool,
    pub layout_reset_count: usize,
    pub reload_count: usize,
    pub reloaded_index_paths: Vec<IndexPath>,
    pub deleted_index_paths: Vec<IndexPath>,
    pub selected_index_paths: HashSet<IndexPath>,
}

impl CollectionViewState {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            registered_item_classes: HashMap::new(),
            registered_supplementary_nibs: HashMap::new(),
            data_source_attached: false,
            layout_reset_count: 0,
            reload_count: 0,
            reloaded_index_paths: Vec::new(),
            deleted_index_paths: Vec::new(),
            selected_index_paths: HashSet::new(),
        }
    }

    pub fn register_class(&mut self, class_name: &str, identifier: &str) {
        self.registered_item_classes
            .insert(identifier.to_string(), class_name.to_string());
    }

    pub fn register_nib(&mut self, nib_name: &str, kind: &str, identifier: &str) {
        self.registered_supplementary_nibs
            .insert((kind.to_string(), identifier.to_string()), nib_name.to_string());
    }

    pub fn reset_layout(&mut self) {
        self.layout_reset_count += 1;
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn reload_items_at_index_paths(&mut self, paths: &[IndexPath]) {
        self.reloaded_index_paths.extend_from_slice(paths);
    }

    pub fn delete_items_at_index_paths(&mut self, paths: &[IndexPath]) {
        self.deleted_index_paths.extend_from_slice(paths);
    }
}

/// Recorded header update event sent to `headerDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderUpdateRecord {
    pub table_view_id: usize,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub fallback_title: String,
    pub fallback_detail: String,
}

/// Delegate receiving master-detail header updates (`VLCLibraryMasterDetailViewTableViewDelegate`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryMasterDetailHeaderDelegate {
    pub updates: Vec<HeaderUpdateRecord>,
}

impl LibraryMasterDetailHeaderDelegate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_header_for_table_view(
        &mut self,
        table_view_id: usize,
        represented_item: Option<LibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        self.updates.push(HeaderUpdateRecord {
            table_view_id,
            represented_item,
            fallback_title: fallback_title.to_string(),
            fallback_detail: fallback_detail.to_string(),
        });
    }
}

#[derive(Debug, Clone)]
struct PendingCacheAction {
    action: LibraryDataSourceCacheAction,
    playlist_id: i64,
    playlist: Option<MediaLibraryPlaylist>,
}

/// Pure-Rust port of `VLCLibraryPlaylistDataSource`.
///
/// Manages thread-safe cached playlist state (`_playlistQueue` semantics via `RwLock`),
/// library model notification subscriptions (`connect`/`disconnect`), master-detail table
/// data source queries, and collection view data source queries.
#[derive(Debug)]
pub struct LibraryPlaylistDataSource {
    playlists: Arc<RwLock<Vec<MediaLibraryPlaylist>>>,
    library_model: Arc<RwLock<LibraryModel>>,
    connected: bool,
    registered_observers: HashSet<LibraryNotificationKind>,
    master_table_view: Option<TableViewState>,
    detail_table_view: Option<TableViewState>,
    collection_views: Vec<CollectionViewState>,
    playlist_type: VlcMlPlaylistType,
    header_delegate: Option<LibraryMasterDetailHeaderDelegate>,
    pending_main_actions: Mutex<Vec<PendingCacheAction>>,
}

impl LibraryPlaylistDataSource {
    /// Mirrors `-[VLCLibraryPlaylistDataSource init]` and `-[VLCLibraryPlaylistDataSource setup]`.
    pub fn new(library_model: Arc<RwLock<LibraryModel>>) -> Self {
        let mut ds = Self {
            playlists: Arc::new(RwLock::new(Vec::new())),
            library_model,
            connected: false,
            registered_observers: HashSet::new(),
            master_table_view: None,
            detail_table_view: None,
            collection_views: Vec::new(),
            playlist_type: VlcMlPlaylistType::All,
            header_delegate: None,
            pending_main_actions: Mutex::new(Vec::new()),
        };
        ds.setup();
        ds
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource setup]`.
    /// Cached playlist members survive disconnecting the views (`MediaItemUpdated` stays registered).
    fn setup(&mut self) {
        self.registered_observers
            .insert(LibraryNotificationKind::MediaItemUpdated);
        self.connect();
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource playlists]` (`dispatch_sync` concurrent read).
    pub fn playlists(&self) -> Vec<MediaLibraryPlaylist> {
        self.playlists
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource setPlaylists:]` (`dispatch_barrier_async` write).
    pub fn set_playlists(&self, playlists: Vec<MediaLibraryPlaylist>) {
        if let Ok(mut guard) = self.playlists.write() {
            *guard = playlists;
        }
    }

    /// Returns whether playlist change observers are currently connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the currently registered notification observer kinds.
    pub fn registered_observers(&self) -> &HashSet<LibraryNotificationKind> {
        &self.registered_observers
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource connect]`.
    pub fn connect(&mut self) {
        if self.connected {
            return;
        }
        self.connected = true;
        self.registered_observers
            .insert(LibraryNotificationKind::PlaylistAdded);
        self.registered_observers
            .insert(LibraryNotificationKind::PlaylistUpdated);
        self.registered_observers
            .insert(LibraryNotificationKind::PlaylistDeleted);
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.registered_observers
            .remove(&LibraryNotificationKind::PlaylistAdded);
        self.registered_observers
            .remove(&LibraryNotificationKind::PlaylistUpdated);
        self.registered_observers
            .remove(&LibraryNotificationKind::PlaylistDeleted);
    }

    /// Dispatches an incoming `LibraryNotification` if the matching observer is registered.
    pub fn handle_notification(
        &mut self,
        notification: LibraryNotification,
        is_main_thread: bool,
    ) -> VlcResult<()> {
        match notification {
            LibraryNotification::MediaItemUpdated(item) => {
                if self
                    .registered_observers
                    .contains(&LibraryNotificationKind::MediaItemUpdated)
                {
                    self.media_item_updated(&item);
                }
                Ok(())
            }
            LibraryNotification::PlaylistsReset => {
                if self
                    .registered_observers
                    .contains(&LibraryNotificationKind::PlaylistAdded)
                {
                    self.playlists_reset();
                }
                Ok(())
            }
            LibraryNotification::PlaylistUpdated(playlist) => {
                if self
                    .registered_observers
                    .contains(&LibraryNotificationKind::PlaylistUpdated)
                {
                    self.apply_cache_action(
                        LibraryDataSourceCacheAction::Update,
                        playlist.library_id,
                        Some(playlist),
                        is_main_thread,
                    )?;
                }
                Ok(())
            }
            LibraryNotification::PlaylistDeleted(playlist_id) => {
                if self
                    .registered_observers
                    .contains(&LibraryNotificationKind::PlaylistDeleted)
                {
                    self.apply_cache_action(
                        LibraryDataSourceCacheAction::Delete,
                        playlist_id,
                        None,
                        is_main_thread,
                    )?;
                }
                Ok(())
            }
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource mediaItemUpdated:]`.
    pub fn media_item_updated(&self, media_item: &MediaLibraryMediaItem) {
        if let Ok(mut guard) = self.playlists.write() {
            for playlist in guard.iter_mut() {
                playlist.update_playback_state_for_cached_media_item(media_item);
            }
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource playlistsReset:]`.
    pub fn playlists_reset(&mut self) {
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource playlistUpdated:]`.
    pub fn playlist_updated(&mut self, playlist: MediaLibraryPlaylist) -> VlcResult<()> {
        let playlist_id = playlist.library_id;
        self.apply_cache_action(
            LibraryDataSourceCacheAction::Update,
            playlist_id,
            Some(playlist),
            true,
        )
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource playlistDeleted:]`.
    pub fn playlist_deleted(&mut self, playlist_id: i64) -> VlcResult<()> {
        self.apply_cache_action(LibraryDataSourceCacheAction::Delete, playlist_id, None, true)
    }

    /// Drains any cache actions queued from background threads onto the main thread.
    pub fn drain_main_queue(&mut self) -> VlcResult<()> {
        let queued = {
            let mut guard = self
                .pending_main_actions
                .lock()
                .map_err(|_| VlcError::Generic("main action queue poisoned".to_string()))?;
            std::mem::take(&mut *guard)
        };
        for item in queued {
            self.apply_cache_action(item.action, item.playlist_id, item.playlist, true)?;
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource reloadData]`.
    pub fn reload_data(&mut self) {
        let list_of_playlists = self
            .library_model
            .read()
            .map(|model| model.list_of_playlists_of_type(self.playlist_type))
            .unwrap_or_default();
        self.set_playlists(list_of_playlists);
        self.reload_views();
        self.update_header_in_table_view();
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource reloadViews]`.
    pub fn reload_views(&mut self) {
        if let Some(master) = &mut self.master_table_view {
            master.reload_data();
        }
        if let Some(detail) = &mut self.detail_table_view {
            detail.reload_data();
        }
        for collection_view in &mut self.collection_views {
            collection_view.reset_layout();
            collection_view.reload_data();
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource reloadViewsAtIndex:dueToCacheAction:]`.
    pub fn reload_views_at_index(&mut self, index: usize, action: LibraryDataSourceCacheAction) {
        let selected_master_row = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row);
        let affects_selected_detail =
            self.detail_table_view.is_some() && selected_master_row == Some(index);

        if let Some(master) = &mut self.master_table_view {
            match action {
                LibraryDataSourceCacheAction::Update => {
                    let columns: Vec<usize> = (0..master.number_of_columns).collect();
                    master.reload_data_for_rows_and_columns(vec![index], columns);
                }
                LibraryDataSourceCacheAction::Delete => {
                    master.remove_rows(vec![index]);
                }
            }
        }

        if affects_selected_detail {
            if let Some(detail) = &mut self.detail_table_view {
                detail.reload_data();
            }
            self.update_header_in_table_view();
        }

        let index_path = IndexPath::for_item_in_section(index, 0);
        for collection_view in &mut self.collection_views {
            match action {
                LibraryDataSourceCacheAction::Update => {
                    collection_view.reload_items_at_index_paths(&[index_path]);
                }
                LibraryDataSourceCacheAction::Delete => {
                    collection_view.reset_layout();
                    collection_view.delete_items_at_index_paths(&[index_path]);
                }
            }
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource applyCacheAction:withPlaylistID:playlist:]`.
    pub fn apply_cache_action(
        &mut self,
        action: LibraryDataSourceCacheAction,
        playlist_id: i64,
        playlist: Option<MediaLibraryPlaylist>,
        is_main_thread: bool,
    ) -> VlcResult<()> {
        if !is_main_thread {
            let mut queue = self
                .pending_main_actions
                .lock()
                .map_err(|_| VlcError::Generic("main action queue poisoned".to_string()))?;
            queue.push(PendingCacheAction {
                action,
                playlist_id,
                playlist,
            });
            return Ok(());
        }

        let mut mutable_playlists = self.playlists();
        let Some(idx) = mutable_playlists
            .iter()
            .position(|item| item.library_id == playlist_id)
        else {
            return Ok(());
        };

        match action {
            LibraryDataSourceCacheAction::Update => {
                let updated = playlist.ok_or_else(|| {
                    VlcError::InvalidArg("Playlist must not be nil for update action".to_string())
                })?;
                mutable_playlists[idx] = updated;
            }
            LibraryDataSourceCacheAction::Delete => {
                mutable_playlists.remove(idx);
            }
        }

        self.set_playlists(mutable_playlists);
        self.reload_views_at_index(idx, action);
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Table view configuration & data source
    // -------------------------------------------------------------------------

    pub fn set_master_table_view(&mut self, table_view: Option<TableViewState>) {
        self.master_table_view = table_view;
    }

    pub fn master_table_view(&self) -> Option<&TableViewState> {
        self.master_table_view.as_ref()
    }

    pub fn master_table_view_mut(&mut self) -> Option<&mut TableViewState> {
        self.master_table_view.as_mut()
    }

    pub fn set_detail_table_view(&mut self, table_view: Option<TableViewState>) {
        self.detail_table_view = table_view;
    }

    pub fn detail_table_view(&self) -> Option<&TableViewState> {
        self.detail_table_view.as_ref()
    }

    pub fn detail_table_view_mut(&mut self) -> Option<&mut TableViewState> {
        self.detail_table_view.as_mut()
    }

    pub fn set_header_delegate(&mut self, delegate: Option<LibraryMasterDetailHeaderDelegate>) {
        self.header_delegate = delegate;
    }

    pub fn header_delegate(&self) -> Option<&LibraryMasterDetailHeaderDelegate> {
        self.header_delegate.as_ref()
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self, table_view_id: usize) -> usize {
        let playlists = self.playlists();
        if self
            .master_table_view
            .as_ref()
            .is_some_and(|tv| tv.id == table_view_id)
        {
            return playlists.len();
        }

        if let Some(selected_master_row) = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row)
        {
            if let Some(playlist) = playlists.get(selected_master_row) {
                return playlist.media_items.len();
            }
        }

        0
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource libraryItemAtRow:forTableView:]`.
    pub fn library_item_at_row(
        &self,
        row: usize,
        table_view_id: usize,
    ) -> Option<MediaLibraryItem> {
        let playlists = self.playlists();
        if self
            .master_table_view
            .as_ref()
            .is_some_and(|tv| tv.id == table_view_id)
        {
            return playlists.get(row).cloned().map(MediaLibraryItem::Playlist);
        }

        let is_detail = self
            .detail_table_view
            .as_ref()
            .is_some_and(|tv| tv.id == table_view_id);
        let selected_master_row = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row);

        if is_detail {
            if let Some(selected) = selected_master_row {
                if let Some(playlist) = playlists.get(selected) {
                    return playlist
                        .media_items
                        .get(row)
                        .cloned()
                        .map(MediaLibraryItem::MediaItem);
                }
            }
        }

        None
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource tableView:pasteboardWriterForRow:]`.
    pub fn pasteboard_writer_for_row(
        &self,
        table_view_id: usize,
        row: usize,
    ) -> Option<PasteboardItem> {
        self.library_item_at_row(row, table_view_id)
            .as_ref()
            .map(PasteboardItem::from_library_item)
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource rowForLibraryItem:]`.
    pub fn row_for_library_item(&self, library_item: Option<&MediaLibraryItem>) -> Option<usize> {
        let item = library_item?;
        let target_id = item.library_id();
        self.playlists()
            .iter()
            .position(|playlist| playlist.library_id == target_id)
    }

    // -------------------------------------------------------------------------
    // Collection view configuration & data source
    // -------------------------------------------------------------------------

    /// Mirrors `-[VLCLibraryPlaylistDataSource setCollectionViews:]`.
    pub fn set_collection_views(&mut self, mut collection_views: Vec<CollectionViewState>) {
        for cv in &mut collection_views {
            self.setup_collection_view(cv);
        }
        self.collection_views = collection_views;
    }

    pub fn collection_views(&self) -> &[CollectionViewState] {
        &self.collection_views
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource setupCollectionView:]`.
    pub fn setup_collection_view(&self, collection_view: &mut CollectionViewState) {
        collection_view.register_class(
            "VLCLibraryCollectionViewItem",
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
        );
        collection_view.register_nib(
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_NIB,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
        );
        collection_view.data_source_attached = true;
        collection_view.reload_data();
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, _collection_view_id: usize, _section: usize) -> usize {
        self.playlists().len()
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource numberOfSectionsInCollectionView:]`.
    pub const fn number_of_sections_in_collection_view(&self, _collection_view_id: usize) -> usize {
        1
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        _collection_view_id: usize,
        index_path: IndexPath,
    ) -> VlcResult<LibraryCollectionViewItem> {
        let playlists = self.playlists();
        let playlist = playlists.get(index_path.item).cloned().ok_or_else(|| {
            VlcError::NotFound(format!(
                "playlist index {} out of bounds (len {})",
                index_path.item,
                playlists.len()
            ))
        })?;
        // NOTE: Unknown parent type represented items default to playing the represented item only.
        // We want this behaviour as it feels unnatural to handle any parent types for playlists.
        let represented_item = LibraryRepresentedItem::new(
            Some(MediaLibraryItem::Playlist(playlist)),
            MediaLibraryParentGroupType::Unknown,
        );
        Ok(LibraryCollectionViewItem {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            index_path,
            represented_item,
        })
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        collection_view: &CollectionViewState,
        kind: &str,
        index_path: IndexPath,
    ) -> Option<SupplementaryDetailView> {
        if kind != VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            return None;
        }
        let item = self.library_item_at_index_path(index_path, collection_view.id);
        let represented_item = LibraryRepresentedItem::new(item, self.current_parent_type());
        let selected_item = if collection_view.selected_index_paths.contains(&index_path) {
            self.item_for_represented_object_at_index_path(collection_view.id, index_path)
                .ok()
        } else {
            None
        };

        Some(SupplementaryDetailView {
            kind: kind.to_string(),
            identifier:
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
                    .to_string(),
            index_path,
            represented_item,
            selected_item,
        })
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource libraryItemAtIndexPath:forCollectionView:]`.
    pub fn library_item_at_index_path(
        &self,
        index_path: IndexPath,
        _collection_view_id: usize,
    ) -> Option<MediaLibraryItem> {
        self.playlists()
            .get(index_path.item)
            .cloned()
            .map(MediaLibraryItem::Playlist)
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource indexPathForLibraryItem:]`.
    pub fn index_path_for_library_item(
        &self,
        library_item: &MediaLibraryItem,
    ) -> Option<IndexPath> {
        let MediaLibraryItem::Playlist(target_playlist) = library_item else {
            return None;
        };
        self.playlists()
            .iter()
            .position(|p| p == target_playlist)
            .map(|idx| IndexPath::for_item_in_section(idx, 0))
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource representedItemsAtIndexPaths:forCollectionView:]`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[IndexPath],
        collection_view_id: usize,
    ) -> Vec<LibraryRepresentedItem> {
        index_paths
            .iter()
            .map(|&index_path| {
                let library_item = self.library_item_at_index_path(index_path, collection_view_id);
                LibraryRepresentedItem::new(library_item, self.current_parent_type())
            })
            .collect()
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource currentParentType]`.
    pub const fn current_parent_type(&self) -> MediaLibraryParentGroupType {
        MediaLibraryParentGroupType::Playlist
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource parentItemForTableView:]`.
    pub fn parent_item_for_table_view(&self, table_view_id: usize) -> Option<MediaLibraryItem> {
        let detail_id = self.detail_table_view.as_ref().map(|tv| tv.id)?;
        if table_view_id != detail_id {
            return None;
        }
        let selected_row = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row)?;
        self.playlists()
            .get(selected_row)
            .cloned()
            .map(MediaLibraryItem::Playlist)
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource supplementaryDetailViewKind]`.
    pub const fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Returns the active `vlc_ml_playlist_type_t` filter.
    pub const fn playlist_type(&self) -> VlcMlPlaylistType {
        self.playlist_type
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource setPlaylistType:]`.
    pub fn set_playlist_type(&mut self, playlist_type: VlcMlPlaylistType) {
        if self.playlist_type == playlist_type {
            return;
        }
        self.playlist_type = playlist_type;
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryPlaylistDataSource updateHeaderInTableView:forMasterSelection:]`.
    pub fn update_header_in_table_view(&mut self) {
        let Some(detail_id) = self.detail_table_view.as_ref().map(|tv| tv.id) else {
            return;
        };
        let selected_row = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row);
        let parent_type = self.current_parent_type();
        let playlists = self.playlists();

        let Some(delegate) = &mut self.header_delegate else {
            return;
        };

        let Some(playlist) = selected_row.and_then(|row| playlists.get(row)) else {
            delegate.update_header_for_table_view(
                detail_id,
                None,
                "",
                FALLBACK_SELECT_PLAYLIST_DETAIL,
            );
            return;
        };

        let represented_item =
            LibraryRepresentedItem::new(Some(MediaLibraryItem::Playlist(playlist.clone())), parent_type);
        delegate.update_header_for_table_view(
            detail_id,
            Some(represented_item),
            &playlist.primary_detail_string,
            &playlist.secondary_detail_string,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_playlists() -> Vec<MediaLibraryPlaylist> {
        let mut p1 = MediaLibraryPlaylist::new(101, "Chill Mix", VlcMlPlaylistType::AudioOnly);
        p1.secondary_detail_string = "2 songs".to_string();
        let mut m1 = MediaLibraryMediaItem::new(1001, "Track One");
        m1.duration = vlc_tick_from_sec(180);
        let mut m2 = MediaLibraryMediaItem::new(1002, "Track Two");
        m2.duration = vlc_tick_from_sec(240);
        p1.media_items = vec![m1, m2];

        let mut p2 = MediaLibraryPlaylist::new(202, "Cinema Clips", VlcMlPlaylistType::VideoOnly);
        p2.secondary_detail_string = "1 video".to_string();
        let m3 = MediaLibraryMediaItem::new(2001, "Clip Alpha");
        p2.media_items = vec![m3];

        vec![p1, p2]
    }

    #[test]
    fn setup_connect_disconnect_preserves_media_item_observer() {
        let model = Arc::new(RwLock::new(LibraryModel::new(sample_playlists())));
        let mut ds = LibraryPlaylistDataSource::new(model);

        assert!(ds.is_connected());
        assert_eq!(ds.playlists().len(), 2);
        assert!(ds
            .registered_observers()
            .contains(&LibraryNotificationKind::MediaItemUpdated));
        assert!(ds
            .registered_observers()
            .contains(&LibraryNotificationKind::PlaylistAdded));

        ds.disconnect();
        assert!(!ds.is_connected());
        assert!(ds
            .registered_observers()
            .contains(&LibraryNotificationKind::MediaItemUpdated));
        assert!(!ds
            .registered_observers()
            .contains(&LibraryNotificationKind::PlaylistUpdated));

        // Media item updates still propagate to cached playlists while views are disconnected.
        let mut updated_m1 = MediaLibraryMediaItem::new(1001, "Track One");
        updated_m1.last_position = 0.75;
        updated_m1.play_count = 3;
        updated_m1.duration = vlc_tick_from_sec(180);
        ds.handle_notification(LibraryNotification::MediaItemUpdated(updated_m1), true)
            .expect("media item update notification");

        let playlists = ds.playlists();
        assert_eq!(playlists[0].media_items[0].play_count, 3);
        assert_eq!(playlists[0].media_items[0].last_position, 0.75);
    }

    #[test]
    fn cache_update_and_delete_sync_table_collection_and_header() {
        let model = Arc::new(RwLock::new(LibraryModel::new(sample_playlists())));
        let mut ds = LibraryPlaylistDataSource::new(model);

        let mut master = TableViewState::new(1, 3);
        master.selected_row = Some(0);
        let detail = TableViewState::new(2, 2);
        ds.set_master_table_view(Some(master));
        ds.set_detail_table_view(Some(detail));
        ds.set_header_delegate(Some(LibraryMasterDetailHeaderDelegate::new()));
        ds.set_collection_views(vec![CollectionViewState::new(10)]);

        // Off-main-thread action queues instead of mutating immediately.
        let mut updated_p1 = sample_playlists().remove(0);
        updated_p1.name = "Chill Mix (Edited)".to_string();
        updated_p1.primary_detail_string = "Chill Mix (Edited)".to_string();
        ds.apply_cache_action(
            LibraryDataSourceCacheAction::Update,
            101,
            Some(updated_p1),
            false,
        )
        .expect("queue off-main-thread update");
        assert_eq!(ds.playlists()[0].name, "Chill Mix");

        ds.drain_main_queue().expect("drain main queue");
        assert_eq!(ds.playlists()[0].name, "Chill Mix (Edited)");
        assert_eq!(
            ds.master_table_view().unwrap().reloaded_row_column_batches,
            vec![(vec![0], vec![0, 1, 2])]
        );
        assert_eq!(ds.detail_table_view().unwrap().reload_count, 1);
        assert_eq!(
            ds.collection_views()[0].reloaded_index_paths,
            vec![IndexPath::for_item_in_section(0, 0)]
        );
        let last_header = ds.header_delegate().unwrap().updates.last().unwrap();
        assert_eq!(last_header.fallback_title, "Chill Mix (Edited)");

        // Delete first playlist -> detail reloads & header updates to remaining playlist 202.
        ds.playlist_deleted(101).expect("delete playlist");
        assert_eq!(ds.playlists().len(), 1);
        assert_eq!(ds.playlists()[0].library_id, 202);
        assert_eq!(
            ds.master_table_view().unwrap().removed_row_batches,
            vec![vec![0]]
        );
        assert_eq!(ds.collection_views()[0].layout_reset_count, 1);
        assert_eq!(
            ds.collection_views()[0].deleted_index_paths,
            vec![IndexPath::for_item_in_section(0, 0)]
        );
        let next_header = ds.header_delegate().unwrap().updates.last().unwrap();
        assert_eq!(next_header.fallback_title, "Cinema Clips");

        // Delete remaining playlist -> selected_row >= playlists.len(), header falls back.
        ds.playlist_deleted(202).expect("delete second playlist");
        assert!(ds.playlists().is_empty());
        let fallback_header = ds.header_delegate().unwrap().updates.last().unwrap();
        assert!(fallback_header.represented_item.is_none());
        assert_eq!(fallback_header.fallback_detail, FALLBACK_SELECT_PLAYLIST_DETAIL);
    }

    #[test]
    fn master_detail_table_and_collection_queries_match_upstream_contracts() {
        let model = Arc::new(RwLock::new(LibraryModel::new(sample_playlists())));
        let mut ds = LibraryPlaylistDataSource::new(model);

        let mut master = TableViewState::new(1, 2);
        master.selected_row = Some(0);
        let detail = TableViewState::new(2, 2);
        ds.set_master_table_view(Some(master));
        ds.set_detail_table_view(Some(detail));
        let mut cv = CollectionViewState::new(10);
        cv.selected_index_paths
            .insert(IndexPath::for_item_in_section(1, 0));
        ds.set_collection_views(vec![cv]);

        assert_eq!(ds.number_of_rows_in_table_view(1), 2);
        assert_eq!(ds.number_of_rows_in_table_view(2), 2);

        let detail_item = ds
            .library_item_at_row(1, 2)
            .expect("second track in selected playlist");
        assert_eq!(detail_item.library_id(), 1002);
        assert_eq!(detail_item.primary_detail_string(), "Track Two");

        let pb = ds
            .pasteboard_writer_for_row(1, 0)
            .expect("pasteboard for master row 0");
        assert!(pb.is_playlist);
        assert_eq!(pb.library_id, 101);

        let parent = ds.parent_item_for_table_view(2).expect("detail parent");
        assert_eq!(parent.library_id(), 101);
        assert!(ds.parent_item_for_table_view(1).is_none());

        // Collection view item uses Unknown parent group; supplementary view uses Playlist parent group.
        let cv_item = ds
            .item_for_represented_object_at_index_path(10, IndexPath::for_item_in_section(0, 0))
            .expect("collection item");
        assert_eq!(
            cv_item.represented_item.parent_type,
            MediaLibraryParentGroupType::Unknown
        );

        let supp = ds
            .view_for_supplementary_element_of_kind(
                &ds.collection_views()[0],
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                IndexPath::for_item_in_section(1, 0),
            )
            .expect("supplementary detail view");
        assert_eq!(
            supp.represented_item.parent_type,
            MediaLibraryParentGroupType::Playlist
        );
        assert!(supp.selected_item.is_some());
    }

    #[test]
    fn playlist_type_filter_reloads_on_change_and_rejects_nil_update() {
        let model = Arc::new(RwLock::new(LibraryModel::new(sample_playlists())));
        let mut ds = LibraryPlaylistDataSource::new(model);
        assert_eq!(ds.playlists().len(), 2);

        ds.set_playlist_type(VlcMlPlaylistType::VideoOnly);
        assert_eq!(ds.playlist_type(), VlcMlPlaylistType::VideoOnly);
        assert_eq!(ds.playlists().len(), 1);
        assert_eq!(ds.playlists()[0].library_id, 202);

        let err = ds
            .apply_cache_action(LibraryDataSourceCacheAction::Update, 202, None, true)
            .expect_err("nil playlist on update must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
