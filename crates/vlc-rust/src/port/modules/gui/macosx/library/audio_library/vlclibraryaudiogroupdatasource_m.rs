//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/audio-library/VLCLibraryAudioGroupDataSource.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/audio-library/VLCLibraryAudioGroupDataSource.m`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification emitted when the audio media list in the library model is reset.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str = "VLCLibraryModelAudioMediaListReset";
/// Notification emitted when all caches in the library model are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
/// Notification emitted when an audio media item in the library model is updated.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelAudioMediaItemUpdated";
/// Notification emitted when an audio media item in the library model is deleted.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelAudioMediaItemDeleted";
/// Notification emitted when the album list in the library model is reset.
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
/// Notification emitted when an album in the library model is updated.
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
/// Notification emitted when an album in the library model is deleted.
pub const VLC_LIBRARY_MODEL_ALBUM_DELETED: &str = "VLCLibraryModelAlbumDeleted";

/// KVO key path for attached collection views (`@"collectionViews"`).
pub const KEY_PATH_COLLECTION_VIEWS: &str = "collectionViews";
/// KVO key path for attached table views (`@"tableViews"`).
pub const KEY_PATH_TABLE_VIEWS: &str = "tableViews";

/// Supplementary view kind for collection view section headers (`NSCollectionElementKindSectionHeader`).
pub const VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str =
    "NSCollectionElementKindSectionHeader";
/// Reuse identifier for `VLCLibraryHeaderView`.
pub const VLC_LIBRARY_HEADER_VIEW_IDENTIFIER: &str = "VLCLibraryHeaderViewIdentifier";
/// Reuse identifier for `VLCLibraryCollectionViewItem`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";
/// Supplementary view kind & identifier for `VLCLibraryCollectionViewMediaItemListSupplementaryDetailView`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";
/// Pasteboard UTI for VLC media library items.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.medialibraryitem";

/// Mirrors `VLCMediaLibraryParentGroupType` from `VLCLibraryDataTypes.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ParentGroupType {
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

/// Mirrors `NSIndexPath` item/section addressing for collection views.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an index path for `item` in `section` (`+[NSIndexPath indexPathForItem:inSection:]`).
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Row animation style mirroring `NSTableViewAnimationOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TableViewAnimation {
    None,
    SlideUp,
}

/// Audio media item stored inside an album (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaItem {
    pub library_id: i64,
    pub title: String,
    pub album_id: i64,
    pub artist_name: String,
    pub duration: VlcTick,
    pub track_number: u32,
}

impl MediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, album_id: i64) -> Self {
        Self {
            library_id,
            title: title.into(),
            album_id,
            artist_name: String::new(),
            duration: VLC_TICK_INVALID,
            track_number: 0,
        }
    }
}

/// Album model (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Album {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub genre_string: String,
    pub artist_id: i64,
    pub duration: VlcTick,
    pub year: u32,
    pub number_of_present_tracks: u32,
    pub media_items: Vec<MediaItem>,
    pub favorited: bool,
}

impl Album {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        artist_name: impl Into<String>,
        media_items: Vec<MediaItem>,
    ) -> Self {
        let count = media_items.len() as u32;
        Self {
            library_id,
            title: title.into(),
            summary: String::new(),
            artist_name: artist_name.into(),
            genre_string: String::new(),
            artist_id: 0,
            duration: VLC_TICK_INVALID,
            year: 0,
            number_of_present_tracks: count,
            media_items,
            favorited: false,
        }
    }
}

/// Audio group model (`id<VLCMediaLibraryAudioGroupProtocol>` / `VLCAbstractMediaLibraryAudioGroup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioGroup {
    pub library_id: i64,
    pub name: String,
    pub matching_parent_type: ParentGroupType,
    pub albums: Vec<Album>,
    pub number_of_tracks: u32,
}

impl AudioGroup {
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        matching_parent_type: ParentGroupType,
        albums: Vec<Album>,
    ) -> Self {
        let tracks = albums.iter().map(|a| a.media_items.len() as u32).sum();
        Self {
            library_id,
            name: name.into(),
            matching_parent_type,
            albums,
            number_of_tracks: tracks,
        }
    }
}

/// Polymorphic library item reference mirroring `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LibraryItem {
    Media(MediaItem),
    Album(Album),
    AudioGroup(AudioGroup),
}

impl LibraryItem {
    /// Returns the underlying `libraryID`.
    pub fn library_id(&self) -> i64 {
        match self {
            Self::Media(m) => m.library_id,
            Self::Album(a) => a.library_id,
            Self::AudioGroup(g) => g.library_id,
        }
    }

    /// Returns the human-readable `displayString`.
    pub fn display_string(&self) -> &str {
        match self {
            Self::Media(m) => &m.title,
            Self::Album(a) => &a.title,
            Self::AudioGroup(g) => &g.name,
        }
    }
}

/// Mirrors `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RepresentedItem {
    pub item: Option<LibraryItem>,
    pub parent_type: ParentGroupType,
}

impl RepresentedItem {
    pub fn new(item: Option<LibraryItem>, parent_type: ParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Mirrors `NSPasteboardItem` created by `+[NSPasteboardItem pasteboardItemWithLibraryItem:]`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PasteboardItem {
    pub uti: String,
    pub library_id: i64,
    pub display_string: String,
}

impl PasteboardItem {
    pub fn from_library_item(item: &LibraryItem) -> Self {
        Self {
            uti: VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_string(),
            library_id: item.library_id(),
            display_string: item.display_string().to_string(),
        }
    }
}

/// Read-only abstraction over `VLCLibraryModel` queries used by `VLCLibraryAudioGroupDataSource`.
pub trait LibraryModel {
    fn list_of_albums(&self) -> Vec<Album>;
    fn list_albums_of_parent_type(&self, parent_type: ParentGroupType, parent_id: i64)
        -> Vec<Album>;
    fn album_with_id(&self, album_id: i64) -> Option<Album>;
}

/// Deterministic in-memory `LibraryModel` for testing and headless execution.
#[derive(Debug, Default, Clone)]
pub struct InMemoryLibraryModel {
    pub albums: Vec<Album>,
    pub artist_albums: Vec<(i64, Vec<Album>)>,
    pub genre_albums: Vec<(i64, Vec<Album>)>,
}

impl InMemoryLibraryModel {
    pub fn new(albums: Vec<Album>) -> Self {
        Self {
            albums,
            artist_albums: Vec::new(),
            genre_albums: Vec::new(),
        }
    }
}

impl LibraryModel for InMemoryLibraryModel {
    fn list_of_albums(&self) -> Vec<Album> {
        self.albums.clone()
    }

    fn list_albums_of_parent_type(
        &self,
        parent_type: ParentGroupType,
        parent_id: i64,
    ) -> Vec<Album> {
        match parent_type {
            ParentGroupType::Artist => self
                .artist_albums
                .iter()
                .find(|(id, _)| *id == parent_id)
                .map(|(_, list)| list.clone())
                .unwrap_or_default(),
            ParentGroupType::Genre => self
                .genre_albums
                .iter()
                .find(|(id, _)| *id == parent_id)
                .map(|(_, list)| list.clone())
                .unwrap_or_default(),
            _ => self.albums.clone(),
        }
    }

    fn album_with_id(&self, album_id: i64) -> Option<Album> {
        self.albums
            .iter()
            .find(|a| a.library_id == album_id)
            .cloned()
    }
}

/// State model for an attached `NSTableView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableViewState {
    pub data_source_id: u64,
    pub reload_count: usize,
    pub reloaded_cells: Vec<(usize, usize)>,
    pub removed_rows: Vec<(usize, TableViewAnimation)>,
}

impl TableViewState {
    pub fn new(data_source_id: u64) -> Self {
        Self {
            data_source_id,
            reload_count: 0,
            reloaded_cells: Vec::new(),
            removed_rows: Vec::new(),
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn reload_data_for_row_and_column(&mut self, row: usize, column: usize) {
        self.reloaded_cells.push((row, column));
    }

    pub fn remove_rows_at_index(&mut self, row: usize, animation: TableViewAnimation) {
        self.removed_rows.push((row, animation));
    }
}

/// State model for an attached `NSCollectionView` and optional `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CollectionViewState {
    pub data_source_id: u64,
    pub is_flow_layout: bool,
    pub flow_layout_reset_count: usize,
    pub reload_count: usize,
    pub registered_supplementary: Vec<(String, String)>,
    pub reloaded_index_paths: Vec<IndexPath>,
    pub deleted_index_paths: Vec<IndexPath>,
}

impl CollectionViewState {
    pub fn new(data_source_id: u64, is_flow_layout: bool) -> Self {
        Self {
            data_source_id,
            is_flow_layout,
            flow_layout_reset_count: 0,
            reload_count: 0,
            registered_supplementary: Vec::new(),
            reloaded_index_paths: Vec::new(),
            deleted_index_paths: Vec::new(),
        }
    }

    pub fn register_supplementary_view(&mut self, kind: &str, identifier: &str) {
        let entry = (kind.to_string(), identifier.to_string());
        if !self.registered_supplementary.contains(&entry) {
            self.registered_supplementary.push(entry);
        }
    }

    pub fn reset_flow_layout(&mut self) {
        if self.is_flow_layout {
            self.flow_layout_reset_count += 1;
        }
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn reload_items_at_index_paths(&mut self, index_paths: &[IndexPath]) {
        self.reloaded_index_paths.extend_from_slice(index_paths);
    }

    pub fn delete_items_at_index_paths(&mut self, index_paths: &[IndexPath]) {
        self.deleted_index_paths.extend_from_slice(index_paths);
    }
}

/// Constructed collection view item (`VLCLibraryCollectionViewItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CollectionViewItemView {
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: RepresentedItem,
}

/// Supplementary view returned by `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SupplementaryView {
    MediaItemListDetail {
        kind: String,
        identifier: String,
        index_path: IndexPath,
        represented_item: RepresentedItem,
        selected_item_index: usize,
        scroll_parent_y: bool,
    },
    Header {
        kind: String,
        identifier: String,
        index_path: IndexPath,
        represented_item: RepresentedItem,
    },
}

/// Notifications handled by `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum LibraryNotification {
    AudioMediaListReset,
    AllCachesDropped,
    AudioMediaItemUpdated(MediaItem),
    AudioMediaItemDeleted(i64),
    AlbumListReset,
    AlbumUpdated(Album),
    AlbumDeleted(i64),
}

/// Port of `VLCLibraryAudioGroupDataSource` (`VLCLibraryAudioGroupDataSource.h/.m`).
pub struct LibraryAudioGroupDataSource<M: LibraryModel> {
    data_source_id: u64,
    library_model: Arc<M>,
    represented_audio_group: Mutex<Option<AudioGroup>>,
    current_parent_type: ParentGroupType,
    represented_list_of_albums: Vec<Album>,
    pub table_views: Vec<TableViewState>,
    pub collection_view: Option<CollectionViewState>,
    kvo_observed_key_paths: Vec<&'static str>,
    observed_notifications: Vec<&'static str>,
    connected: bool,
    diagnostics: Vec<String>,
}

impl<M: LibraryModel> LibraryAudioGroupDataSource<M> {
    /// Mirrors `+[VLCLibraryAudioGroupDataSource setupCollectionView:]`.
    pub fn setup_collection_view(collection_view: &mut CollectionViewState) {
        collection_view.register_supplementary_view(
            VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
            VLC_LIBRARY_HEADER_VIEW_IDENTIFIER,
        );
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource init]` + `setup` + `connect`.
    pub fn new(data_source_id: u64, library_model: Arc<M>) -> Self {
        let mut ds = Self {
            data_source_id,
            library_model,
            represented_audio_group: Mutex::new(None),
            current_parent_type: ParentGroupType::Unknown,
            represented_list_of_albums: Vec::new(),
            table_views: Vec::new(),
            collection_view: None,
            kvo_observed_key_paths: Vec::new(),
            observed_notifications: Vec::new(),
            connected: false,
            diagnostics: Vec::new(),
        };
        ds.setup();
        ds
    }

    /// Returns the data source identity used to verify view ownership assertions.
    pub fn data_source_id(&self) -> u64 {
        self.data_source_id
    }

    /// Returns the current `ParentGroupType` (`_currentParentType`).
    pub fn current_parent_type(&self) -> ParentGroupType {
        self.current_parent_type
    }

    /// Returns the current `representedListOfAlbums` snapshot.
    pub fn represented_list_of_albums(&self) -> &[Album] {
        &self.represented_list_of_albums
    }

    /// Returns whether notification observers are currently registered.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the list of currently observed notification names.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Returns the list of KVO-observed key paths.
    pub fn kvo_observed_key_paths(&self) -> &[&'static str] {
        &self.kvo_observed_key_paths
    }

    /// Returns non-fatal diagnostic messages logged during updates.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource setup]`.
    fn setup(&mut self) {
        self.kvo_observed_key_paths = vec![KEY_PATH_COLLECTION_VIEWS, KEY_PATH_TABLE_VIEWS];
        self.connect();
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource observeValueForKeyPath:ofObject:change:context:]`.
    pub fn observe_value_for_key_path(&mut self, key_path: &str, is_self: bool) -> VlcResult<()> {
        if !is_self {
            return Ok(());
        }

        if key_path == KEY_PATH_COLLECTION_VIEWS {
            self.reload_collection_view()?;
        } else if key_path == KEY_PATH_TABLE_VIEWS {
            self.reload_table_views()?;
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource connect]`.
    pub fn connect(&mut self) {
        self.observed_notifications = vec![
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
            VLC_LIBRARY_MODEL_ALBUM_LIST_RESET,
            VLC_LIBRARY_MODEL_ALBUM_UPDATED,
            VLC_LIBRARY_MODEL_ALBUM_DELETED,
        ];
        self.connected = true;
        let _ = self.reload_data();
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.observed_notifications.clear();
        self.connected = false;
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource representedAudioGroup]`.
    pub fn represented_audio_group(&self) -> Option<AudioGroup> {
        self.represented_audio_group
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or(None)
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource setRepresentedAudioGroup:]`.
    pub fn set_represented_audio_group(&mut self, represented_audio_group: Option<AudioGroup>) {
        let changed = {
            let mut guard = match self.represented_audio_group.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if *guard == represented_audio_group {
                false
            } else {
                self.current_parent_type = represented_audio_group
                    .as_ref()
                    .map(|g| g.matching_parent_type)
                    .unwrap_or(ParentGroupType::Unknown);
                *guard = represented_audio_group;
                true
            }
        };

        if changed {
            self.update_represented_list_of_albums();
        }
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource rowContainingMediaItem:]`.
    pub fn row_containing_media_item(&self, media_item_library_id: i64) -> Option<usize> {
        let guard = match self.represented_audio_group.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let group = guard.as_ref()?;
        group.albums.iter().position(|album| {
            album
                .media_items
                .iter()
                .any(|item| item.library_id == media_item_library_id)
        })
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource handleAlbumUpdate:inRow:]`.
    pub fn handle_album_update(&mut self, album: Album, row: usize) -> VlcResult<()> {
        if row >= self.represented_list_of_albums.len() {
            return Err(VlcError::InvalidArg(format!(
                "row {row} out of bounds for {} albums",
                self.represented_list_of_albums.len()
            )));
        }

        self.represented_list_of_albums[row] = album;

        let index_path = IndexPath::for_item_in_section(row, 0);
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reload_items_at_index_paths(&[index_path]);
        }

        self.perform_action_on_table_views(|table_view| {
            table_view.reload_data_for_row_and_column(row, 0);
        })
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource handleLibraryItemChange:]`.
    pub fn handle_library_item_change(&mut self, item_library_id: i64) -> VlcResult<()> {
        let Some(row) = self.row_containing_media_item(item_library_id) else {
            self.diagnostics.push(format!(
                "VLCLibraryAudioGroupDataSource: Unable to find row for library item {item_library_id}, can't change"
            ));
            return Ok(());
        };

        if row >= self.represented_list_of_albums.len() {
            self.diagnostics.push(format!(
                "VLCLibraryAudioGroupDataSource: Row {row} out of range for library item {item_library_id}, can't change"
            ));
            return Ok(());
        }

        let existing_album_id = self.represented_list_of_albums[row].library_id;
        let Some(refreshed_album) = self.library_model.album_with_id(existing_album_id) else {
            return Ok(());
        };

        self.handle_album_update(refreshed_album, row)
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource performActionOnTableViews:]`.
    pub fn perform_action_on_table_views<F>(&mut self, mut table_view_action: F) -> VlcResult<()>
    where
        F: FnMut(&mut TableViewState),
    {
        let expected_id = self.data_source_id;
        for table_view in &mut self.table_views {
            if table_view.data_source_id != expected_id {
                return Err(VlcError::InvalidArg(
                    "Cannot perform action on a table view with a different data source".to_string(),
                ));
            }
            table_view_action(table_view);
        }
        Ok(())
    }

    /// Dispatches one of the 7 `VLCLibraryModel*` notifications observed in `connect`.
    pub fn handle_notification(&mut self, notification: LibraryNotification) -> VlcResult<()> {
        if !self.connected {
            return Ok(());
        }

        match notification {
            LibraryNotification::AudioMediaListReset
            | LibraryNotification::AllCachesDropped
            | LibraryNotification::AudioMediaItemDeleted(_)
            | LibraryNotification::AlbumListReset => {
                self.update_represented_list_of_albums();
                Ok(())
            }
            LibraryNotification::AudioMediaItemUpdated(item) => {
                self.handle_library_item_change(item.library_id)
            }
            LibraryNotification::AlbumUpdated(album) => {
                let Some(row) = self.row_for_library_item(album.library_id) else {
                    self.diagnostics.push(format!(
                        "VLCLibraryAudioGroupDataSource: Unable to find row for library item {}, can't update",
                        album.library_id
                    ));
                    return Ok(());
                };
                self.handle_album_update(album, row)
            }
            LibraryNotification::AlbumDeleted(album_id) => {
                let Some(row) = self.row_for_library_item(album_id) else {
                    return Ok(());
                };

                self.represented_list_of_albums.remove(row);

                let index_path = IndexPath::for_item_in_section(row, 0);
                if let Some(cv) = self.collection_view.as_mut() {
                    cv.delete_items_at_index_paths(&[index_path]);
                }

                self.perform_action_on_table_views(|table_view| {
                    table_view.remove_rows_at_index(row, TableViewAnimation::SlideUp);
                })
            }
        }
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource reloadTableViews]`.
    pub fn reload_table_views(&mut self) -> VlcResult<()> {
        let expected_id = self.data_source_id;
        for table_view in &mut self.table_views {
            if table_view.data_source_id != expected_id {
                return Err(VlcError::InvalidArg(
                    "Cannot perform action on a table view with a different data source".to_string(),
                ));
            }
            table_view.reload_data();
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource reloadCollectionView]`.
    pub fn reload_collection_view(&mut self) -> VlcResult<()> {
        let expected_id = self.data_source_id;
        if let Some(collection_view) = self.collection_view.as_mut() {
            if collection_view.data_source_id != expected_id {
                return Err(VlcError::InvalidArg(
                    "Cannot perform action on a collection view with a different data source"
                        .to_string(),
                ));
            }
            collection_view.reset_flow_layout();
            collection_view.reload_data();
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource reloadData]`.
    pub fn reload_data(&mut self) -> VlcResult<()> {
        self.reload_table_views()?;
        self.reload_collection_view()
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource updateRepresentedListOfAlbums]`.
    pub fn update_represented_list_of_albums(&mut self) {
        let group = self.represented_audio_group();
        let albums = match group {
            None => self.library_model.list_of_albums(),
            Some(_) if self.current_parent_type == ParentGroupType::Unknown => {
                self.library_model.list_of_albums()
            }
            Some(ref grp) if grp.albums.is_empty() => {
                let parent_type = self.current_parent_type;
                if parent_type == ParentGroupType::Artist
                    || parent_type == ParentGroupType::Genre
                {
                    self.library_model
                        .list_albums_of_parent_type(parent_type, grp.library_id)
                } else {
                    self.library_model.list_of_albums()
                }
            }
            Some(grp) => grp.albums,
        };

        self.represented_list_of_albums = albums;
        let _ = self.reload_data();
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.represented_list_of_albums.len()
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource libraryItemAtRow:forTableView:]`.
    pub fn library_item_at_row(&self, row: usize) -> Option<&Album> {
        self.represented_list_of_albums.get(row)
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource rowForLibraryItem:]`.
    pub fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        self.represented_list_of_albums
            .iter()
            .position(|album| album.library_id == library_id)
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, _section: usize) -> usize {
        self.represented_list_of_albums.len()
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource numberOfSectionsInCollectionView:]`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> CollectionViewItemView {
        let library_item = self
            .library_item_at_index_path(index_path)
            .cloned()
            .map(LibraryItem::Album);
        let represented_item = RepresentedItem::new(library_item, self.current_parent_type);
        CollectionViewItemView {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            index_path,
            represented_item,
        }
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        kind: &str,
        index_path: IndexPath,
    ) -> Option<SupplementaryView> {
        if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            let album = self.represented_list_of_albums.get(index_path.item)?.clone();
            let represented_item =
                RepresentedItem::new(Some(LibraryItem::Album(album)), self.current_parent_type);

            Some(SupplementaryView::MediaItemListDetail {
                kind: kind.to_string(),
                identifier: VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
                    .to_string(),
                index_path,
                represented_item,
                selected_item_index: index_path.item,
                scroll_parent_y: true,
            })
        } else if kind == VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER {
            let group_item = self.represented_audio_group().map(LibraryItem::AudioGroup);
            let represented_item = RepresentedItem::new(group_item, self.current_parent_type);

            Some(SupplementaryView::Header {
                kind: kind.to_string(),
                identifier: VLC_LIBRARY_HEADER_VIEW_IDENTIFIER.to_string(),
                index_path,
                represented_item,
            })
        } else {
            None
        }
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource tableView:pasteboardWriterForRow:]`.
    pub fn pasteboard_writer_for_row(&self, row: usize) -> Option<PasteboardItem> {
        let album = self.library_item_at_row(row)?.clone();
        Some(PasteboardItem::from_library_item(&LibraryItem::Album(album)))
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource libraryItemAtIndexPath:forCollectionView:]`.
    pub fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<&Album> {
        self.represented_list_of_albums.get(index_path.item)
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource indexPathForLibraryItem:]`.
    pub fn index_path_for_library_item(&self, library_id: Option<i64>) -> Option<IndexPath> {
        let id = library_id?;
        let row = self.row_for_library_item(id)?;
        Some(IndexPath::for_item_in_section(row, 0))
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource representedItemsAtIndexPaths:forCollectionView:]`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<IndexPath>,
    ) -> Vec<RepresentedItem> {
        let mut sorted_paths: Vec<IndexPath> = index_paths.iter().copied().collect();
        sorted_paths.sort();

        let mut represented_items = Vec::with_capacity(sorted_paths.len());
        for index_path in sorted_paths {
            let library_item = self
                .library_item_at_index_path(index_path)
                .cloned()
                .map(LibraryItem::Album);
            represented_items.push(RepresentedItem::new(
                library_item,
                self.current_parent_type,
            ));
        }
        represented_items
    }

    /// Mirrors `-[VLCLibraryAudioGroupDataSource supplementaryDetailViewKind]`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_model() -> Arc<InMemoryLibraryModel> {
        let track1 = MediaItem::new(101, "Intro", 10);
        let track2 = MediaItem::new(102, "Finale", 10);
        let track3 = MediaItem::new(201, "B-Side", 20);

        let album1 = Album::new(10, "First Album", "Artist A", vec![track1, track2]);
        let album2 = Album::new(20, "Second Album", "Artist B", vec![track3]);

        let mut model = InMemoryLibraryModel::new(vec![album1.clone(), album2.clone()]);
        model.artist_albums.push((500, vec![album1]));
        model.genre_albums.push((600, vec![album2]));
        Arc::new(model)
    }

    #[test]
    fn setup_connect_and_group_parent_type_resolution() {
        let model = sample_model();
        let mut ds = LibraryAudioGroupDataSource::new(1, Arc::clone(&model));

        assert!(ds.is_connected());
        assert_eq!(ds.observed_notifications().len(), 7);
        assert_eq!(
            ds.kvo_observed_key_paths(),
            &[KEY_PATH_COLLECTION_VIEWS, KEY_PATH_TABLE_VIEWS]
        );

        let mut cv = CollectionViewState::new(1, true);
        LibraryAudioGroupDataSource::<InMemoryLibraryModel>::setup_collection_view(&mut cv);
        assert_eq!(
            cv.registered_supplementary,
            vec![(
                VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER.to_string(),
                VLC_LIBRARY_HEADER_VIEW_IDENTIFIER.to_string()
            )]
        );
        ds.collection_view = Some(cv);
        ds.table_views.push(TableViewState::new(1));

        // Setting an Artist group with empty cached albums queries the model by Artist parent type.
        let artist_group = AudioGroup::new(500, "Artist A", ParentGroupType::Artist, Vec::new());
        ds.set_represented_audio_group(Some(artist_group));
        assert_eq!(ds.current_parent_type(), ParentGroupType::Artist);
        assert_eq!(ds.number_of_rows_in_table_view(), 1);
        assert_eq!(ds.represented_list_of_albums()[0].library_id, 10);
        assert_eq!(ds.table_views[0].reload_count, 1);
        assert_eq!(
            ds.collection_view.as_ref().map(|c| c.reload_count),
            Some(1)
        );
        assert_eq!(
            ds.collection_view
                .as_ref()
                .map(|c| c.flow_layout_reset_count),
            Some(1)
        );
    }

    #[test]
    fn media_item_and_album_updates_and_deletions() {
        let mut track1 = MediaItem::new(101, "Intro", 10);
        track1.duration = vlc_tick_from_sec(180);
        let album1 = Album::new(10, "First Album", "Artist A", vec![track1.clone()]);
        let album2 = Album::new(20, "Second Album", "Artist B", Vec::new());

        let updated_album1 = Album::new(10, "First Album (Remastered)", "Artist A", vec![track1]);
        let model = Arc::new(InMemoryLibraryModel::new(vec![
            updated_album1,
            album2.clone(),
        ]));

        let mut ds = LibraryAudioGroupDataSource::new(7, Arc::clone(&model));
        ds.collection_view = Some(CollectionViewState::new(7, false));
        ds.table_views.push(TableViewState::new(7));

        let group = AudioGroup::new(42, "All", ParentGroupType::Genre, vec![album1, album2]);
        ds.set_represented_audio_group(Some(group));

        assert_eq!(ds.row_containing_media_item(101), Some(0));
        assert_eq!(ds.row_containing_media_item(999), None);

        // Media item update triggers lookup of parent album and refreshes row 0.
        ds.handle_notification(LibraryNotification::AudioMediaItemUpdated(
            MediaItem::new(101, "Intro", 10),
        ))
        .expect("media item update succeeds");
        assert_eq!(
            ds.represented_list_of_albums()[0].title,
            "First Album (Remastered)"
        );
        assert_eq!(ds.table_views[0].reloaded_cells, vec![(0, 0)]);

        // Album deletion removes row 1 and slides up table view rows.
        ds.handle_notification(LibraryNotification::AlbumDeleted(20))
            .expect("album delete succeeds");
        assert_eq!(ds.number_of_rows_in_table_view(), 1);
        assert_eq!(
            ds.table_views[0].removed_rows,
            vec![(1, TableViewAnimation::SlideUp)]
        );
        assert_eq!(
            ds.collection_view.as_ref().unwrap().deleted_index_paths,
            vec![IndexPath::for_item_in_section(1, 0)]
        );
    }

    #[test]
    fn collection_view_items_supplementary_views_and_pasteboard() {
        let model = sample_model();
        let mut ds = LibraryAudioGroupDataSource::new(3, model);
        let group = AudioGroup::new(
            99,
            "Jazz",
            ParentGroupType::Genre,
            ds.library_model.list_of_albums(),
        );
        ds.set_represented_audio_group(Some(group));

        assert_eq!(ds.number_of_sections_in_collection_view(), 1);
        assert_eq!(ds.number_of_items_in_section(0), 2);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let idx = ds.index_path_for_library_item(Some(20)).unwrap();
        assert_eq!(idx, IndexPath::for_item_in_section(1, 0));
        assert_eq!(ds.index_path_for_library_item(None), None);

        let item_view = ds.item_for_represented_object_at_index_path(idx);
        assert_eq!(
            item_view.identifier,
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert_eq!(item_view.represented_item.parent_type, ParentGroupType::Genre);

        let detail = ds
            .view_for_supplementary_element_of_kind(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                idx,
            )
            .expect("detail view returned");
        match detail {
            SupplementaryView::MediaItemListDetail {
                scroll_parent_y,
                selected_item_index,
                ..
            } => {
                assert!(scroll_parent_y);
                assert_eq!(selected_item_index, 1);
            }
            _ => panic!("expected MediaItemListDetail"),
        }

        let header = ds
            .view_for_supplementary_element_of_kind(
                VLC_COLLECTION_ELEMENT_KIND_SECTION_HEADER,
                IndexPath::for_item_in_section(0, 0),
            )
            .expect("header view returned");
        assert!(matches!(header, SupplementaryView::Header { .. }));

        let pb = ds.pasteboard_writer_for_row(0).expect("pasteboard item");
        assert_eq!(pb.library_id, 10);
        assert_eq!(pb.display_string, "First Album");

        let mut set = HashSet::new();
        set.insert(IndexPath::for_item_in_section(0, 0));
        set.insert(IndexPath::for_item_in_section(1, 0));
        let items = ds.represented_items_at_index_paths(&set);
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn kvo_disconnect_and_mismatched_data_source_guard() {
        let model = sample_model();
        let mut ds = LibraryAudioGroupDataSource::new(10, model);
        ds.table_views.push(TableViewState::new(999));

        assert!(ds
            .observe_value_for_key_path(KEY_PATH_TABLE_VIEWS, false)
            .is_ok());
        assert!(ds
            .observe_value_for_key_path(KEY_PATH_TABLE_VIEWS, true)
            .is_err());

        ds.disconnect();
        assert!(!ds.is_connected());
        assert!(ds.observed_notifications().is_empty());
        assert!(ds
            .handle_notification(LibraryNotification::AlbumListReset)
            .is_ok());
    }
}
