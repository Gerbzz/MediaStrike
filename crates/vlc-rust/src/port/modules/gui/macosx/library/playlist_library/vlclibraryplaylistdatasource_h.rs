//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistDataSource.h`
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistDataSource.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (consistent with VLC upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module preserves the public Objective-C `@interface VLCLibraryPlaylistDataSource`
//! contract, its conformed collection/master-detail table view data-source protocols, and
//! the `vlc_ml_playlist_type_t` enum imported from `<vlc_media_library.h>` in 100% safe,
//! self-contained Rust.

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Rust representation of `vlc_ml_playlist_type_t` from `<vlc_media_library.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i32)]
pub enum VlcMlPlaylistType {
    /// `VLC_ML_PLAYLIST_TYPE_ALL`: Playlist containing any kind of tracks.
    #[default]
    All = 0,
    /// `VLC_ML_PLAYLIST_TYPE_AUDIO`: Playlist containing at least one audio track.
    Audio = 1,
    /// `VLC_ML_PLAYLIST_TYPE_VIDEO`: Playlist containing at least one video track.
    Video = 2,
    /// `VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`: Playlist containing audio tracks only.
    AudioOnly = 3,
    /// `VLC_ML_PLAYLIST_TYPE_VIDEO_ONLY`: Playlist containing video tracks only.
    VideoOnly = 4,
}

#[allow(non_camel_case_types)]
pub type vlc_ml_playlist_type_t = VlcMlPlaylistType;

impl VlcMlPlaylistType {
    /// Returns the raw `i32` discriminant matching `vlc_ml_playlist_type_t`.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Converts a raw `i32` value into `VlcMlPlaylistType`.
    pub fn from_raw(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::All),
            1 => Ok(Self::Audio),
            2 => Ok(Self::Video),
            3 => Ok(Self::AudioOnly),
            4 => Ok(Self::VideoOnly),
            other => Err(VlcError::InvalidArg(format!(
                "invalid vlc_ml_playlist_type_t value: {other}"
            ))),
        }
    }

    /// Returns whether a playlist with the given track composition matches this filter type.
    pub const fn matches_tracks(self, has_audio: bool, has_video: bool) -> bool {
        match self {
            Self::All => true,
            Self::Audio => has_audio,
            Self::Video => has_video,
            Self::AudioOnly => has_audio && !has_video,
            Self::VideoOnly => has_video && !has_audio,
        }
    }
}

impl TryFrom<i32> for VlcMlPlaylistType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

impl fmt::Display for VlcMlPlaylistType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::All => "all",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::AudioOnly => "audio_only",
            Self::VideoOnly => "video_only",
        };
        f.write_str(name)
    }
}

/// Parent group classification corresponding to `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Playlist,
    AudioLibrary,
    VideoLibrary,
}

/// Aspect ratio category corresponding to `VLCLibraryCollectionViewItemAspectRatio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    Default,
    Video,
}

/// Index path identifying an item within a collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct LibraryIndexPath {
    pub section: usize,
    pub item: usize,
}

impl LibraryIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Weak-style opaque identifier referencing a `VLCLibraryModel` instance.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibraryModelRef {
    pub id: u64,
    pub label: String,
}

impl LibraryModelRef {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Weak-style handle identifying an `NSTableView` instance (`masterTableView` / `detailTableView`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct TableViewHandle {
    pub id: u64,
    pub identifier: String,
}

impl TableViewHandle {
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
        }
    }
}

/// Handle identifying an `NSCollectionView` instance in `collectionViews`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct CollectionViewHandle {
    pub id: u64,
    pub identifier: String,
}

impl CollectionViewHandle {
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
        }
    }
}

/// Lightweight playlist item metadata entry tracked by the playlist data source.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistLibraryItem {
    pub library_id: i64,
    pub name: String,
    pub duration: VlcTick,
    pub playlist_type: VlcMlPlaylistType,
    pub nb_media: u32,
}

impl PlaylistLibraryItem {
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        duration: VlcTick,
        playlist_type: VlcMlPlaylistType,
        nb_media: u32,
    ) -> Self {
        Self {
            library_id,
            name: name.into(),
            duration,
            playlist_type,
            nb_media,
        }
    }
}

/// Represented item descriptor corresponding to `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryRepresentedItem {
    pub library_id: i64,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub display_title: String,
}

/// Base data-source lifecycle contract (`@protocol VLCLibraryDataSource`).
pub trait VlcLibraryDataSource {
    fn connect(&mut self);
    fn disconnect(&mut self);
    fn is_connected(&self) -> bool;
}

/// Table view data-source contract (`@protocol VLCLibraryTableViewDataSource`).
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
    fn row_for_library_item(&self, library_id: i64) -> Option<usize>;
    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&TableViewHandle>,
    ) -> Option<&PlaylistLibraryItem>;
    fn parent_item_for_table_view(&self, table_view: &TableViewHandle)
        -> Option<&PlaylistLibraryItem>;
    fn represented_item_at_row(
        &self,
        row: usize,
        table_view: &TableViewHandle,
    ) -> Option<LibraryRepresentedItem>;
}

/// Master-detail table view data-source contract
/// (`@protocol VLCLibraryMasterDetailViewTableViewDataSource`).
pub trait VlcLibraryMasterDetailViewTableViewDataSource: VlcLibraryTableViewDataSource {
    fn master_table_view(&self) -> Option<&TableViewHandle>;
    fn set_master_table_view(&mut self, table_view: Option<TableViewHandle>);

    fn detail_table_view(&self) -> Option<&TableViewHandle>;
    fn set_detail_table_view(&mut self, table_view: Option<TableViewHandle>);

    fn update_header_in_table_view(
        &mut self,
        detail_table_view: &TableViewHandle,
        master_table_view: &TableViewHandle,
    ) -> VlcResult<()>;
}

/// Collection view data-source contract (`@protocol VLCLibraryCollectionViewDataSource`).
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> &str;

    fn library_item_at_index_path(
        &self,
        index_path: LibraryIndexPath,
        collection_view: &CollectionViewHandle,
    ) -> Option<&PlaylistLibraryItem>;

    fn index_path_for_library_item(&self, library_id: i64) -> Option<LibraryIndexPath>;

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<LibraryIndexPath>,
        collection_view: &CollectionViewHandle,
    ) -> Vec<LibraryRepresentedItem>;

    fn reload_data(&mut self);

    fn aspect_ratio_for_section(
        &self,
        _collection_view: &CollectionViewHandle,
        _section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        VlcLibraryCollectionViewItemAspectRatio::Default
    }
}

/// Rust port of `@interface VLCLibraryPlaylistDataSource`.
///
/// Mirrors the properties and protocol conformances declared in
/// `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistDataSource.h`:
/// - `libraryModel` (readonly, weak)
/// - `masterTableView` (readwrite, weak)
/// - `detailTableView` (readwrite, weak)
/// - `collectionViews` (readwrite, nonatomic)
/// - `playlistType` (readwrite, nonatomic)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryPlaylistDataSource {
    library_model: Option<LibraryModelRef>,
    master_table_view: Option<TableViewHandle>,
    detail_table_view: Option<TableViewHandle>,
    collection_views: Vec<CollectionViewHandle>,
    playlist_type: VlcMlPlaylistType,
    playlists: Vec<PlaylistLibraryItem>,
    selected_master_row: Option<usize>,
    connected: bool,
    reload_count: u64,
    supplementary_detail_view_kind: String,
}

#[allow(non_camel_case_types)]
pub type VLCLibraryPlaylistDataSource = VlcLibraryPlaylistDataSource;

impl Default for VlcLibraryPlaylistDataSource {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcLibraryPlaylistDataSource {
    /// Default supplementary detail view identifier for playlist collection views.
    pub const DEFAULT_SUPPLEMENTARY_DETAIL_VIEW_KIND: &'static str =
        "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";

    /// Creates a new `VlcLibraryPlaylistDataSource` bound to an optional `VLCLibraryModel`.
    pub fn new(library_model: Option<LibraryModelRef>) -> Self {
        Self {
            library_model,
            master_table_view: None,
            detail_table_view: None,
            collection_views: Vec::new(),
            playlist_type: VlcMlPlaylistType::All,
            playlists: Vec::new(),
            selected_master_row: None,
            connected: false,
            reload_count: 0,
            supplementary_detail_view_kind: Self::DEFAULT_SUPPLEMENTARY_DETAIL_VIEW_KIND
                .to_string(),
        }
    }

    /// Builder-style setter for `playlistType`.
    pub fn with_playlist_type(mut self, playlist_type: VlcMlPlaylistType) -> Self {
        self.playlist_type = playlist_type;
        self
    }

    /// Readonly `libraryModel` property.
    pub fn library_model(&self) -> Option<&LibraryModelRef> {
        self.library_model.as_ref()
    }

    /// Readwrite `collectionViews` getter.
    pub fn collection_views(&self) -> &[CollectionViewHandle] {
        &self.collection_views
    }

    /// Readwrite `collectionViews` setter.
    pub fn set_collection_views(&mut self, collection_views: Vec<CollectionViewHandle>) {
        self.collection_views = collection_views;
    }

    /// Appends a collection view if not already registered.
    pub fn add_collection_view(&mut self, collection_view: CollectionViewHandle) {
        if !self.collection_views.iter().any(|cv| cv == &collection_view) {
            self.collection_views.push(collection_view);
        }
    }

    /// Readwrite `playlistType` getter.
    pub fn playlist_type(&self) -> VlcMlPlaylistType {
        self.playlist_type
    }

    /// Readwrite `playlistType` setter.
    pub fn set_playlist_type(&mut self, playlist_type: VlcMlPlaylistType) {
        self.playlist_type = playlist_type;
        let filtered_len = self.playlists().len();
        if let Some(row) = self.selected_master_row {
            if row >= filtered_len {
                self.selected_master_row = None;
            }
        }
    }

    /// Replaces the cached playlist items held by the data source.
    pub fn set_playlists(&mut self, playlists: Vec<PlaylistLibraryItem>) {
        self.playlists = playlists;
        let filtered_len = self.playlists().len();
        if let Some(row) = self.selected_master_row {
            if row >= filtered_len {
                self.selected_master_row = None;
            }
        }
    }

    /// Returns all cached playlist items matching `self.playlist_type`.
    pub fn playlists(&self) -> Vec<&PlaylistLibraryItem> {
        self.playlists
            .iter()
            .filter(|item| {
                self.playlist_type == VlcMlPlaylistType::All
                    || item.playlist_type == self.playlist_type
            })
            .collect()
    }

    /// Selects a master table row for master-detail header synchronization.
    pub fn set_selected_master_row(&mut self, row: Option<usize>) -> VlcResult<()> {
        if let Some(r) = row {
            if r >= self.playlists().len() {
                return Err(VlcError::InvalidArg(format!(
                    "master row {r} out of bounds"
                )));
            }
        }
        self.selected_master_row = row;
        Ok(())
    }

    /// Returns the number of times `reload_data` has been invoked.
    pub fn reload_count(&self) -> u64 {
        self.reload_count
    }
}

impl VlcLibraryDataSource for VlcLibraryPlaylistDataSource {
    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryPlaylistDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Playlist
    }

    fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        self.playlists()
            .iter()
            .position(|item| item.library_id == library_id)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        _table_view: Option<&TableViewHandle>,
    ) -> Option<&PlaylistLibraryItem> {
        self.playlists().into_iter().nth(row)
    }

    fn parent_item_for_table_view(
        &self,
        table_view: &TableViewHandle,
    ) -> Option<&PlaylistLibraryItem> {
        if self.detail_table_view.as_ref() == Some(table_view) {
            self.selected_master_row
                .and_then(|row| self.playlists().into_iter().nth(row))
        } else {
            None
        }
    }

    fn represented_item_at_row(
        &self,
        row: usize,
        table_view: &TableViewHandle,
    ) -> Option<LibraryRepresentedItem> {
        self.library_item_at_row(row, Some(table_view))
            .map(|item| LibraryRepresentedItem {
                library_id: item.library_id,
                parent_type: self.current_parent_type(),
                display_title: item.name.clone(),
            })
    }
}

impl VlcLibraryMasterDetailViewTableViewDataSource for VlcLibraryPlaylistDataSource {
    fn master_table_view(&self) -> Option<&TableViewHandle> {
        self.master_table_view.as_ref()
    }

    fn set_master_table_view(&mut self, table_view: Option<TableViewHandle>) {
        self.master_table_view = table_view;
    }

    fn detail_table_view(&self) -> Option<&TableViewHandle> {
        self.detail_table_view.as_ref()
    }

    fn set_detail_table_view(&mut self, table_view: Option<TableViewHandle>) {
        self.detail_table_view = table_view;
    }

    fn update_header_in_table_view(
        &mut self,
        detail_table_view: &TableViewHandle,
        master_table_view: &TableViewHandle,
    ) -> VlcResult<()> {
        if self.detail_table_view.as_ref() != Some(detail_table_view) {
            return Err(VlcError::InvalidArg(
                "detail_table_view does not match configured detailTableView".to_string(),
            ));
        }
        if self.master_table_view.as_ref() != Some(master_table_view) {
            return Err(VlcError::InvalidArg(
                "master_table_view does not match configured masterTableView".to_string(),
            ));
        }
        Ok(())
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryPlaylistDataSource {
    fn supplementary_detail_view_kind(&self) -> &str {
        &self.supplementary_detail_view_kind
    }

    fn library_item_at_index_path(
        &self,
        index_path: LibraryIndexPath,
        collection_view: &CollectionViewHandle,
    ) -> Option<&PlaylistLibraryItem> {
        if index_path.section != 0 || !self.collection_views.contains(collection_view) {
            return None;
        }
        self.playlists().into_iter().nth(index_path.item)
    }

    fn index_path_for_library_item(&self, library_id: i64) -> Option<LibraryIndexPath> {
        self.row_for_library_item(library_id)
            .map(|item| LibraryIndexPath::new(0, item))
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<LibraryIndexPath>,
        collection_view: &CollectionViewHandle,
    ) -> Vec<LibraryRepresentedItem> {
        let parent_type = self.current_parent_type();
        index_paths
            .iter()
            .filter_map(|&path| {
                self.library_item_at_index_path(path, collection_view)
                    .map(|item| LibraryRepresentedItem {
                        library_id: item.library_id,
                        parent_type,
                        display_title: item.name.clone(),
                    })
            })
            .collect()
    }

    fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_type_roundtrip_and_track_matching() {
        for (raw, variant) in [
            (0, VlcMlPlaylistType::All),
            (1, VlcMlPlaylistType::Audio),
            (2, VlcMlPlaylistType::Video),
            (3, VlcMlPlaylistType::AudioOnly),
            (4, VlcMlPlaylistType::VideoOnly),
        ] {
            assert_eq!(variant.as_raw(), raw);
            assert_eq!(VlcMlPlaylistType::try_from(raw), Ok(variant));
        }
        assert!(matches!(
            VlcMlPlaylistType::try_from(99),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(VlcMlPlaylistType::All.matches_tracks(false, false));
        assert!(VlcMlPlaylistType::Audio.matches_tracks(true, true));
        assert!(!VlcMlPlaylistType::AudioOnly.matches_tracks(true, true));
        assert!(VlcMlPlaylistType::AudioOnly.matches_tracks(true, false));
        assert!(VlcMlPlaylistType::VideoOnly.matches_tracks(false, true));
        assert!(!VlcMlPlaylistType::VideoOnly.matches_tracks(true, true));
    }

    #[test]
    fn datasource_properties_and_filtering() {
        let model = LibraryModelRef::new(1, "default-library-model");
        let mut ds = VlcLibraryPlaylistDataSource::new(Some(model.clone()))
            .with_playlist_type(VlcMlPlaylistType::AudioOnly);

        assert_eq!(ds.library_model(), Some(&model));
        assert_eq!(ds.playlist_type(), VlcMlPlaylistType::AudioOnly);
        assert!(!ds.is_connected());

        ds.connect();
        assert!(ds.is_connected());

        ds.set_playlists(vec![
            PlaylistLibraryItem::new(
                10,
                "Mix",
                vlc_tick_from_sec(120),
                VlcMlPlaylistType::AudioOnly,
                4,
            ),
            PlaylistLibraryItem::new(
                20,
                "Clips",
                vlc_tick_from_sec(300),
                VlcMlPlaylistType::VideoOnly,
                2,
            ),
        ]);

        assert_eq!(ds.playlists().len(), 1);
        assert_eq!(ds.row_for_library_item(10), Some(0));
        assert_eq!(ds.row_for_library_item(20), None);

        ds.set_playlist_type(VlcMlPlaylistType::All);
        assert_eq!(ds.playlists().len(), 2);
        assert_eq!(ds.row_for_library_item(20), Some(1));

        ds.disconnect();
        assert!(!ds.is_connected());
    }

    #[test]
    fn master_detail_and_collection_view_contracts() {
        let master = TableViewHandle::new(1, "master");
        let detail = TableViewHandle::new(2, "detail");
        let collection = CollectionViewHandle::new(3, "playlistCollection");

        let mut ds = VlcLibraryPlaylistDataSource::default();
        ds.set_master_table_view(Some(master.clone()));
        ds.set_detail_table_view(Some(detail.clone()));
        ds.add_collection_view(collection.clone());
        ds.set_playlists(vec![PlaylistLibraryItem::new(
            42,
            "Favorites",
            vlc_tick_from_ms(95_000),
            VlcMlPlaylistType::Audio,
            3,
        )]);

        ds.set_selected_master_row(Some(0)).unwrap();
        assert_eq!(
            ds.parent_item_for_table_view(&detail).map(|p| p.library_id),
            Some(42)
        );
        assert!(ds.parent_item_for_table_view(&master).is_none());
        assert!(ds.update_header_in_table_view(&detail, &master).is_ok());

        let unknown_table = TableViewHandle::new(99, "other");
        assert!(matches!(
            ds.update_header_in_table_view(&unknown_table, &master),
            Err(VlcError::InvalidArg(_))
        ));

        let mut paths = BTreeSet::new();
        paths.insert(LibraryIndexPath::new(0, 0));
        let represented = ds.represented_items_at_index_paths(&paths, &collection);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].library_id, 42);
        assert_eq!(represented[0].display_title, "Favorites");
        assert_eq!(
            ds.index_path_for_library_item(42),
            Some(LibraryIndexPath::new(0, 0))
        );

        ds.reload_data();
        assert_eq!(ds.reload_count(), 1);
    }
}
