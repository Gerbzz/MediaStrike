//! Pure-Rust port of `modules/gui/macosx/library/favorites-library/VLCLibraryFavoritesDataSource.m`
//! (and its companion interface `VLCLibraryFavoritesDataSource.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (preserving upstream VLC provenance).

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// Notification posted when the favorites data source reloads its displayed collection.
pub const VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryFavoritesDataSourceDisplayedCollectionChangedNotification";

/// Notification names observed by `VlcLibraryFavoritesDataSource::connect`.
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
pub const VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAlbumsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteArtistsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET: &str =
    "VLCLibraryModelFavoriteGenresListReset";

/// Collection view item & supplementary element identifiers/kinds.
pub const NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItem";
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementView";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewAudioGroupSupplementaryDetailViewIdentifier";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemListSupplementaryDetailViewIdentifier";

/// Sections exposed by `VLCLibraryFavoritesDataSource` (`VLCLibraryFavoritesSection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum VlcLibraryFavoritesSection {
    AllFavorites = 0,
    VideoMedia = 1,
    AudioMedia = 2,
    Albums = 3,
    Artists = 4,
    Genres = 5,
    Count = 6,
}

impl VlcLibraryFavoritesSection {
    /// Concrete sections in display evaluation order (`1..Count`).
    pub const CONCRETE_SECTIONS: [Self; 5] = [
        Self::VideoMedia,
        Self::AudioMedia,
        Self::Albums,
        Self::Artists,
        Self::Genres,
    ];

    /// Converts a raw index into a `VlcLibraryFavoritesSection`.
    pub const fn from_usize(value: usize) -> Self {
        match value {
            0 => Self::AllFavorites,
            1 => Self::VideoMedia,
            2 => Self::AudioMedia,
            3 => Self::Albums,
            4 => Self::Artists,
            5 => Self::Genres,
            _ => Self::Count,
        }
    }
}

/// Parent group classification (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    Unknown,
    AllFavorites,
    VideoLibrary,
    AudioLibrary,
    Album,
    Artist,
    Genre,
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    DefaultItem,
    VideoItem,
}

/// Target table view in the master-detail split (`NSTableView` role).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcFavoritesTableRole {
    Master,
    Detail,
}

/// Zero-based `(section, item)` coordinate (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Common media library item protocol (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_detail_string(&self) -> &str;
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.media_items().into_iter().next()
    }
}

/// Individual media item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub primary_detail: String,
    pub duration: VlcTick,
    pub last_played_date: i64,
    pub progress: f32,
    pub play_count: u32,
    pub is_video: bool,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>, is_video: bool) -> Self {
        Self {
            library_id,
            title: title.into(),
            primary_detail: String::new(),
            duration: VLC_TICK_INVALID,
            last_played_date: 0,
            progress: 0.0,
            play_count: 0,
            is_video,
            meta: VlcMeta::new(),
        }
    }

    /// Mirrors `-[VLCMediaLibraryMediaItem updatePlaybackStateFromMediaItem:]`.
    pub fn update_playback_state_from(&mut self, updated: &Self) {
        self.last_played_date = updated.last_played_date;
        self.progress = updated.progress;
        self.play_count = updated.play_count;
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        vec![self.clone()]
    }
}

/// Album item (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub primary_detail: String,
    pub tracks: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        tracks: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        let count = tracks.len();
        Self {
            library_id,
            title: title.into(),
            primary_detail: format!("{count} tracks"),
            tracks,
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

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.tracks.clone()
    }
}

/// Audio group item (`VLCMediaLibraryAudioGroupProtocol`: `VLCMediaLibraryArtist` / `VLCMediaLibraryGenre`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAudioGroup {
    pub library_id: i64,
    pub name: String,
    pub primary_detail: String,
    pub is_genre: bool,
    pub albums: Vec<VlcMediaLibraryAlbum>,
}

impl VlcMediaLibraryAudioGroup {
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        is_genre: bool,
        albums: Vec<VlcMediaLibraryAlbum>,
    ) -> Self {
        let count = albums.len();
        Self {
            library_id,
            name: name.into(),
            primary_detail: format!("{count} albums"),
            is_genre,
            albums,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryAudioGroup {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items = Vec::new();
        for album in &self.albums {
            items.extend(album.tracks.iter().cloned());
        }
        items
    }
}

/// Synthetic section group descriptor (`VLCMediaLibraryDummyItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryDummyItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryDummyItem {
    /// Mirrors `-[VLCMediaLibraryDummyItem initWithDisplayString:withMediaItems:]`.
    pub fn with_display_string(
        display_string: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        let primary_detail_string = format!("{} items", media_items.len());
        Self {
            library_id: 0,
            display_string: display_string.into(),
            primary_detail_string,
            media_items,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryDummyItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.media_items.clone()
    }
}

/// Polymorphic media library item wrapper representing `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryItem {
    MediaItem(VlcMediaLibraryMediaItem),
    Album(VlcMediaLibraryAlbum),
    AudioGroup(VlcMediaLibraryAudioGroup),
    Dummy(VlcMediaLibraryDummyItem),
}

impl VlcMediaLibraryItemProtocol for VlcLibraryItem {
    fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem(item) => item.library_id(),
            Self::Album(album) => album.library_id(),
            Self::AudioGroup(group) => group.library_id(),
            Self::Dummy(dummy) => dummy.library_id(),
        }
    }

    fn display_string(&self) -> &str {
        match self {
            Self::MediaItem(item) => item.display_string(),
            Self::Album(album) => album.display_string(),
            Self::AudioGroup(group) => group.display_string(),
            Self::Dummy(dummy) => dummy.display_string(),
        }
    }

    fn primary_detail_string(&self) -> &str {
        match self {
            Self::MediaItem(item) => item.primary_detail_string(),
            Self::Album(album) => album.primary_detail_string(),
            Self::AudioGroup(group) => group.primary_detail_string(),
            Self::Dummy(dummy) => dummy.primary_detail_string(),
        }
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        match self {
            Self::MediaItem(item) => item.media_items(),
            Self::Album(album) => album.media_items(),
            Self::AudioGroup(group) => group.media_items(),
            Self::Dummy(dummy) => dummy.media_items(),
        }
    }
}

/// Item paired with its parent group context (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item: VlcLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Drag-and-drop pasteboard payload (`NSPasteboardItem` via `pasteboardItemWithLibraryItem:`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPasteboardItem {
    pub library_id: i64,
    pub display_string: String,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryPasteboardItem {
    pub fn from_library_item(item: &VlcLibraryItem) -> Self {
        Self {
            library_id: item.library_id(),
            display_string: item.display_string().to_string(),
            media_items: item.media_items(),
        }
    }
}

/// Collection view item descriptor returned by `itemForRepresentedObjectAtIndexPath:`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCollectionViewItem {
    pub identifier: &'static str,
    pub index_path: VlcIndexPath,
    pub represented_item: VlcLibraryRepresentedItem,
}

/// Supplementary view descriptor returned by `viewForSupplementaryElementOfKind:atIndexPath:`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcSupplementaryView {
    SectionHeader {
        identifier: &'static str,
        title: String,
    },
    MediaItemDetail {
        identifier: &'static str,
        represented_item: VlcLibraryRepresentedItem,
        selected_index_path: VlcIndexPath,
    },
    AudioGroupDetail {
        identifier: &'static str,
        represented_item: VlcLibraryRepresentedItem,
        selected_index_path: VlcIndexPath,
    },
    MediaItemListDetail {
        identifier: &'static str,
        represented_item: VlcLibraryRepresentedItem,
        selected_index_path: VlcIndexPath,
    },
}

/// Model provider interface corresponding to `VLCLibraryModel`.
pub trait VlcLibraryModelProvider {
    fn list_of_favorite_video_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn list_of_favorite_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn list_of_favorite_albums(&self) -> Vec<VlcMediaLibraryAlbum>;
    fn list_of_favorite_artists(&self) -> Vec<VlcMediaLibraryAudioGroup>;
    fn list_of_favorite_genres(&self) -> Vec<VlcMediaLibraryAudioGroup>;
    fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem>;
}

/// In-memory library model store suitable for testing and standalone driving.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcLibraryModelStore {
    pub favorite_video_media: Vec<VlcMediaLibraryMediaItem>,
    pub favorite_audio_media: Vec<VlcMediaLibraryMediaItem>,
    pub favorite_albums: Vec<VlcMediaLibraryAlbum>,
    pub favorite_artists: Vec<VlcMediaLibraryAudioGroup>,
    pub favorite_genres: Vec<VlcMediaLibraryAudioGroup>,
    pub all_favorites: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryModelProvider for VlcLibraryModelStore {
    fn list_of_favorite_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.favorite_video_media.clone()
    }

    fn list_of_favorite_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.favorite_audio_media.clone()
    }

    fn list_of_favorite_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        self.favorite_albums.clone()
    }

    fn list_of_favorite_artists(&self) -> Vec<VlcMediaLibraryAudioGroup> {
        self.favorite_artists.clone()
    }

    fn list_of_favorite_genres(&self) -> Vec<VlcMediaLibraryAudioGroup> {
        self.favorite_genres.clone()
    }

    fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        match parent_type {
            VlcMediaLibraryParentGroupType::AllFavorites => self.all_favorites.clone(),
            VlcMediaLibraryParentGroupType::VideoLibrary => self.favorite_video_media.clone(),
            VlcMediaLibraryParentGroupType::AudioLibrary => self.favorite_audio_media.clone(),
            _ => Vec::new(),
        }
    }
}

/// Header update payload forwarded to `VLCLibraryGroupHeaderDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHeaderUpdate {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
}

/// Header delegate protocol (`VLCLibraryGroupHeaderDelegate`).
pub trait VlcLibraryGroupHeaderDelegate {
    fn update_header_for_table_view(&mut self, update: VlcLibraryHeaderUpdate);
}

/// Default stateful header delegate recording the latest header update.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcLibraryHeaderState {
    pub last_update: Option<VlcLibraryHeaderUpdate>,
}

impl VlcLibraryGroupHeaderDelegate for VlcLibraryHeaderState {
    fn update_header_for_table_view(&mut self, update: VlcLibraryHeaderUpdate) {
        self.last_update = Some(update);
    }
}

/// Flow layout state (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcCollectionViewFlowLayoutState {
    pub reset_count: u64,
}

impl VlcCollectionViewFlowLayoutState {
    pub fn reset_layout(&mut self) {
        self.reset_count += 1;
    }
}

/// Lightweight table view state tracking selection and reloads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcTableViewState {
    pub selected_row: Option<usize>,
    pub reload_count: u64,
    pub wired_to_data_source: bool,
}

impl VlcTableViewState {
    pub fn new(wired_to_data_source: bool) -> Self {
        Self {
            selected_row: None,
            reload_count: 0,
            wired_to_data_source,
        }
    }
}

/// Lightweight collection view state tracking selection and reloads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcCollectionViewState {
    pub selection_index_paths: BTreeSet<VlcIndexPath>,
    pub reload_count: u64,
    pub wired_to_data_source: bool,
}

impl VlcCollectionViewState {
    pub fn new(wired_to_data_source: bool) -> Self {
        Self {
            selection_index_paths: BTreeSet::new(),
            reload_count: 0,
            wired_to_data_source,
        }
    }
}

/// Notifications handled or posted by `VlcLibraryFavoritesDataSource`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryFavoritesNotification {
    MediaItemUpdated(VlcMediaLibraryMediaItem),
    FavoriteVideoMediaListReset,
    AllCachesDropped,
    FavoriteAudioMediaListReset,
    FavoriteAlbumsListReset,
    FavoriteArtistsListReset,
    FavoriteGenresListReset,
}

/// Pure-Rust port of `VLCLibraryFavoritesDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibraryFavoritesDataSource {
    all_favorites_array: Vec<VlcMediaLibraryMediaItem>,
    favorite_video_media_array: Vec<VlcMediaLibraryMediaItem>,
    favorite_audio_media_array: Vec<VlcMediaLibraryMediaItem>,
    favorite_albums_array: Vec<VlcMediaLibraryAlbum>,
    favorite_artists_array: Vec<VlcMediaLibraryAudioGroup>,
    favorite_genres_array: Vec<VlcMediaLibraryAudioGroup>,

    visible_section_mapping: Vec<VlcLibraryFavoritesSection>,
    flattened_row_mappings: HashMap<VlcLibraryFavoritesSection, Vec<VlcLibraryItem>>,

    pub collection_view_flow_layout: VlcCollectionViewFlowLayoutState,
    pub master_table_view: Option<VlcTableViewState>,
    pub detail_table_view: Option<VlcTableViewState>,
    pub collection_view: Option<VlcCollectionViewState>,
    pub header_state: VlcLibraryHeaderState,

    observed_notifications: Vec<&'static str>,
    posted_notifications: Vec<&'static str>,
    connected: bool,
}

impl Default for VlcLibraryFavoritesDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryFavoritesDataSource {
    /// Creates an initialized data source with observer registrations active (`init` + `connect`).
    pub fn new() -> Self {
        let mut ds = Self {
            all_favorites_array: Vec::new(),
            favorite_video_media_array: Vec::new(),
            favorite_audio_media_array: Vec::new(),
            favorite_albums_array: Vec::new(),
            favorite_artists_array: Vec::new(),
            favorite_genres_array: Vec::new(),
            visible_section_mapping: Vec::new(),
            flattened_row_mappings: HashMap::new(),
            collection_view_flow_layout: VlcCollectionViewFlowLayoutState::default(),
            master_table_view: None,
            detail_table_view: None,
            collection_view: None,
            header_state: VlcLibraryHeaderState::default(),
            observed_notifications: Vec::new(),
            posted_notifications: Vec::new(),
            connected: false,
        };
        ds.connect_observers();
        ds
    }

    /// Registers the 7 library model notification observers and reloads if a model is supplied.
    pub fn connect(&mut self, library_model: Option<&dyn VlcLibraryModelProvider>) -> VlcResult<()> {
        self.connect_observers();
        if let Some(model) = library_model {
            self.reload_data(Some(model))?;
        }
        Ok(())
    }

    fn connect_observers(&mut self) {
        self.observed_notifications = vec![
            VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED,
            VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET,
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET,
            VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET,
            VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET,
            VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET,
        ];
        self.connected = true;
    }

    /// Unregisters all notification observers (`disconnect`).
    pub fn disconnect(&mut self) {
        self.observed_notifications.clear();
        self.connected = false;
    }

    /// Returns whether notification observers are currently registered.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns currently observed notification names.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Returns notifications emitted by this data source (`DisplayedCollectionChanged`).
    pub fn posted_notifications(&self) -> &[&'static str] {
        &self.posted_notifications
    }

    /// Clears recorded posted notifications (useful between test assertions).
    pub fn clear_posted_notifications(&mut self) {
        self.posted_notifications.clear();
    }

    /// Returns the items backing `section` as uniform `VlcLibraryItem` values (`arrayForSection:`).
    pub fn array_for_section(&self, section: VlcLibraryFavoritesSection) -> Vec<VlcLibraryItem> {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => self
                .all_favorites_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::MediaItem)
                .collect(),
            VlcLibraryFavoritesSection::VideoMedia => self
                .favorite_video_media_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::MediaItem)
                .collect(),
            VlcLibraryFavoritesSection::AudioMedia => self
                .favorite_audio_media_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::MediaItem)
                .collect(),
            VlcLibraryFavoritesSection::Albums => self
                .favorite_albums_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::Album)
                .collect(),
            VlcLibraryFavoritesSection::Artists => self
                .favorite_artists_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::AudioGroup)
                .collect(),
            VlcLibraryFavoritesSection::Genres => self
                .favorite_genres_array
                .iter()
                .cloned()
                .map(VlcLibraryItem::AudioGroup)
                .collect(),
            VlcLibraryFavoritesSection::Count => Vec::new(),
        }
    }

    fn section_len(&self, section: VlcLibraryFavoritesSection) -> usize {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => self.all_favorites_array.len(),
            VlcLibraryFavoritesSection::VideoMedia => self.favorite_video_media_array.len(),
            VlcLibraryFavoritesSection::AudioMedia => self.favorite_audio_media_array.len(),
            VlcLibraryFavoritesSection::Albums => self.favorite_albums_array.len(),
            VlcLibraryFavoritesSection::Artists => self.favorite_artists_array.len(),
            VlcLibraryFavoritesSection::Genres => self.favorite_genres_array.len(),
            VlcLibraryFavoritesSection::Count => 0,
        }
    }

    /// Returns the localized display title for `section` (`titleForSection:`).
    pub fn title_for_section(&self, section: VlcLibraryFavoritesSection) -> &'static str {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => "All Favorites",
            VlcLibraryFavoritesSection::VideoMedia => "Favorite Videos",
            VlcLibraryFavoritesSection::AudioMedia => "Favorite Music",
            VlcLibraryFavoritesSection::Albums => "Favorite Albums",
            VlcLibraryFavoritesSection::Artists => "Favorite Artists",
            VlcLibraryFavoritesSection::Genres => "Favorite Genres",
            VlcLibraryFavoritesSection::Count => "",
        }
    }

    /// Maps a favorites section to its `VlcMediaLibraryParentGroupType` (`parentTypeForSection:`).
    pub fn parent_type_for_section(
        &self,
        section: VlcLibraryFavoritesSection,
    ) -> VlcMediaLibraryParentGroupType {
        match section {
            VlcLibraryFavoritesSection::AllFavorites => {
                VlcMediaLibraryParentGroupType::AllFavorites
            }
            VlcLibraryFavoritesSection::VideoMedia => VlcMediaLibraryParentGroupType::VideoLibrary,
            VlcLibraryFavoritesSection::AudioMedia => VlcMediaLibraryParentGroupType::AudioLibrary,
            VlcLibraryFavoritesSection::Albums => VlcMediaLibraryParentGroupType::Album,
            VlcLibraryFavoritesSection::Artists => VlcMediaLibraryParentGroupType::Artist,
            VlcLibraryFavoritesSection::Genres => VlcMediaLibraryParentGroupType::Genre,
            VlcLibraryFavoritesSection::Count => VlcMediaLibraryParentGroupType::Unknown,
        }
    }

    /// Resolves a visible section index to its `VlcLibraryFavoritesSection` (`sectionForVisibleIndex:`).
    /// Returns `VlcLibraryFavoritesSection::Count` if out of bounds.
    pub fn section_for_visible_index(&self, visible_index: isize) -> VlcLibraryFavoritesSection {
        if visible_index < 0 {
            return VlcLibraryFavoritesSection::Count;
        }
        self.visible_section_mapping
            .get(visible_index as usize)
            .copied()
            .unwrap_or(VlcLibraryFavoritesSection::Count)
    }

    /// Returns `true` for sections showing the audio group view (`Artists` and `Genres`).
    pub fn is_audio_group_section(&self, section: VlcLibraryFavoritesSection) -> bool {
        matches!(
            section,
            VlcLibraryFavoritesSection::Artists | VlcLibraryFavoritesSection::Genres
        )
    }

    /// Returns `true` for sections showing the media list view (`Albums`).
    pub fn is_media_list_section(&self, section: VlcLibraryFavoritesSection) -> bool {
        section == VlcLibraryFavoritesSection::Albums
    }

    /// Returns the visible section index for `section`, or `None` if hidden (`visibleIndexForSection:`).
    pub fn visible_index_for_section(&self, section: VlcLibraryFavoritesSection) -> Option<usize> {
        self.visible_section_mapping
            .iter()
            .position(|&s| s == section)
    }

    /// Returns the current visible section mapping slice.
    pub fn visible_sections(&self) -> &[VlcLibraryFavoritesSection] {
        &self.visible_section_mapping
    }

    /// Recomputes `_visibleSectionMapping` (`updateVisibleSectionMapping`).
    /// Includes every concrete section with > 0 items, and prepends `AllFavorites`
    /// only when more than one concrete section is non-empty.
    pub fn update_visible_section_mapping(&mut self) {
        let mut visible = Vec::with_capacity(VlcLibraryFavoritesSection::Count as usize);
        for section in VlcLibraryFavoritesSection::CONCRETE_SECTIONS {
            if self.section_len(section) > 0 {
                visible.push(section);
            }
        }
        if visible.len() > 1 {
            visible.insert(0, VlcLibraryFavoritesSection::AllFavorites);
        }
        self.visible_section_mapping = visible;
    }

    /// Finds the index of an item with `library_id` in `items` (`indexOfMediaItem:inArray:`).
    pub fn index_of_media_item(library_id: i64, items: &[VlcLibraryItem]) -> Option<usize> {
        items.iter().position(|item| item.library_id() == library_id)
    }

    fn index_of_raw_media_item(library_id: i64, items: &[VlcMediaLibraryMediaItem]) -> Option<usize> {
        items.iter().position(|item| item.library_id == library_id)
    }

    /// Creates a `VlcMediaLibraryDummyItem` summarizing `section` (`createGroupDescriptorForSection:`).
    pub fn create_group_descriptor_for_section(
        &self,
        section: VlcLibraryFavoritesSection,
    ) -> VlcMediaLibraryDummyItem {
        let title = self.title_for_section(section);
        match section {
            VlcLibraryFavoritesSection::VideoMedia => VlcMediaLibraryDummyItem::with_display_string(
                title,
                self.favorite_video_media_array.clone(),
            ),
            VlcLibraryFavoritesSection::AudioMedia => VlcMediaLibraryDummyItem::with_display_string(
                title,
                self.favorite_audio_media_array.clone(),
            ),
            _ => {
                let section_array = self.array_for_section(section);
                let mut media_items = Vec::new();
                for item in &section_array {
                    media_items.extend(item.media_items());
                }
                VlcMediaLibraryDummyItem::with_display_string(title, media_items)
            }
        }
    }

    /// Builds a flattened list interleaving each audio group followed by its albums
    /// (`buildFlattenedArrayForAudioGroupSection:`).
    pub fn build_flattened_array_for_audio_group_section(
        &self,
        section: VlcLibraryFavoritesSection,
    ) -> VlcResult<Vec<VlcLibraryItem>> {
        if !self.is_audio_group_section(section) {
            return Err(VlcError::InvalidArg(format!(
                "section {section:?} is not an audio group section"
            )));
        }

        let groups = match section {
            VlcLibraryFavoritesSection::Artists => &self.favorite_artists_array,
            VlcLibraryFavoritesSection::Genres => &self.favorite_genres_array,
            _ => unreachable!(),
        };

        let mut flattened = Vec::new();
        for group in groups {
            flattened.push(VlcLibraryItem::AudioGroup(group.clone()));
            for album in &group.albums {
                flattened.push(VlcLibraryItem::Album(album.clone()));
            }
        }
        Ok(flattened)
    }

    /// Dispatches a library model notification (`libraryModelFavoriteListReset:` / `libraryModelMediaItemUpdated:`).
    pub fn handle_notification(
        &mut self,
        notification: VlcLibraryFavoritesNotification,
        library_model: Option<&dyn VlcLibraryModelProvider>,
    ) -> VlcResult<()> {
        if !self.connected {
            return Ok(());
        }

        match notification {
            VlcLibraryFavoritesNotification::MediaItemUpdated(media_item) => {
                for list in [
                    &mut self.all_favorites_array,
                    &mut self.favorite_audio_media_array,
                    &mut self.favorite_video_media_array,
                ] {
                    if let Some(index) = Self::index_of_raw_media_item(media_item.library_id, list)
                    {
                        list[index].update_playback_state_from(&media_item);
                    }
                }
                Ok(())
            }
            VlcLibraryFavoritesNotification::FavoriteVideoMediaListReset
            | VlcLibraryFavoritesNotification::AllCachesDropped
            | VlcLibraryFavoritesNotification::FavoriteAudioMediaListReset
            | VlcLibraryFavoritesNotification::FavoriteAlbumsListReset
            | VlcLibraryFavoritesNotification::FavoriteArtistsListReset
            | VlcLibraryFavoritesNotification::FavoriteGenresListReset => {
                self.reload_data(library_model)
            }
        }
    }

    /// Reloads all favorite collections from `library_model`, updates mappings, tables, and
    /// collection view, and posts `DisplayedCollectionChanged` (`reloadData`).
    pub fn reload_data(
        &mut self,
        library_model: Option<&dyn VlcLibraryModelProvider>,
    ) -> VlcResult<()> {
        let Some(model) = library_model else {
            return Ok(());
        };

        self.collection_view_flow_layout.reset_layout();
        if let Some(cv) = self.collection_view.as_mut() {
            if !cv.selection_index_paths.is_empty() {
                cv.selection_index_paths.clear();
            }
        }

        self.favorite_video_media_array = model.list_of_favorite_video_media();
        self.favorite_audio_media_array = model.list_of_favorite_audio_media();
        self.favorite_albums_array = model.list_of_favorite_albums();
        self.favorite_artists_array = model.list_of_favorite_artists();
        self.favorite_genres_array = model.list_of_favorite_genres();
        self.all_favorites_array =
            model.list_of_media_items_for_parent_type(VlcMediaLibraryParentGroupType::AllFavorites);

        self.update_visible_section_mapping();
        self.flattened_row_mappings.clear();
        self.update_header_for_master_selection();

        let previous_master_selection = self.master_table_view.as_ref().and_then(|tv| tv.selected_row);
        if let Some(master_tv) = self.master_table_view.as_ref() {
            if !master_tv.wired_to_data_source {
                return Err(VlcError::InvalidArg(
                    "Cannot reload master table view with a different data source".to_string(),
                ));
            }
        }

        let master_rows = self.visible_section_mapping.len();
        if let Some(master_tv) = self.master_table_view.as_mut() {
            master_tv.reload_count += 1;
            master_tv.selected_row = match previous_master_selection {
                Some(row) if row < master_rows => Some(row),
                _ => None,
            };
        }

        if let Some(detail_tv) = self.detail_table_view.as_mut() {
            if !detail_tv.wired_to_data_source {
                return Err(VlcError::InvalidArg(
                    "Cannot reload detail table view with a different data source".to_string(),
                ));
            }
            detail_tv.reload_count += 1;
        }

        if let Some(cv) = self.collection_view.as_mut() {
            if !cv.wired_to_data_source {
                return Err(VlcError::InvalidArg(
                    "Cannot reload collection view with a different data source".to_string(),
                ));
            }
            cv.reload_count += 1;
        }

        self.posted_notifications
            .push(VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION);

        Ok(())
    }

    // -------------------------------------------------------------------------
    // NSTableViewDataSource (Master-Detail View)
    // -------------------------------------------------------------------------

    /// Mirrors `numberOfRowsInTableView:`. Populates `_flattenedRowMappings` lazily for
    /// audio group sections in the detail table view.
    pub fn number_of_rows_in_table_view(&mut self, table_role: VlcFavoritesTableRole) -> usize {
        match table_role {
            VlcFavoritesTableRole::Master => self.visible_section_mapping.len(),
            VlcFavoritesTableRole::Detail => {
                let Some(selected_row) = self
                    .master_table_view
                    .as_ref()
                    .and_then(|tv| tv.selected_row)
                else {
                    return 0;
                };
                let section = self.section_for_visible_index(selected_row as isize);
                if section == VlcLibraryFavoritesSection::Count {
                    return 0;
                }

                if self.is_audio_group_section(section) {
                    if let Some(cached) = self.flattened_row_mappings.get(&section) {
                        return cached.len();
                    }
                    let Ok(flattened) = self.build_flattened_array_for_audio_group_section(section)
                    else {
                        return 0;
                    };
                    let len = flattened.len();
                    self.flattened_row_mappings.insert(section, flattened);
                    len
                } else {
                    self.section_len(section)
                }
            }
        }
    }

    /// Mirrors `tableView:pasteboardWriterForRow:`.
    pub fn pasteboard_writer_for_row(
        &self,
        row: usize,
        table_role: VlcFavoritesTableRole,
    ) -> VlcResult<VlcLibraryPasteboardItem> {
        let item = self.library_item_at_row(row, table_role)?;
        Ok(VlcLibraryPasteboardItem::from_library_item(&item))
    }

    /// Mirrors `libraryItemAtRow:forTableView:`.
    pub fn library_item_at_row(
        &self,
        row: usize,
        table_role: VlcFavoritesTableRole,
    ) -> VlcResult<VlcLibraryItem> {
        match table_role {
            VlcFavoritesTableRole::Master => {
                if row >= self.visible_section_mapping.len() {
                    return Err(VlcError::InvalidArg(format!(
                        "master row {row} out of bounds ({})",
                        self.visible_section_mapping.len()
                    )));
                }
                let section = self.section_for_visible_index(row as isize);
                Ok(VlcLibraryItem::Dummy(
                    self.create_group_descriptor_for_section(section),
                ))
            }
            VlcFavoritesTableRole::Detail => {
                let selected_row = self
                    .master_table_view
                    .as_ref()
                    .and_then(|tv| tv.selected_row)
                    .ok_or_else(|| {
                        VlcError::InvalidArg(
                            "detail row requested without master selection".to_string(),
                        )
                    })?;

                let section = self.section_for_visible_index(selected_row as isize);
                if section == VlcLibraryFavoritesSection::Count {
                    return Err(VlcError::InvalidArg(
                        "invalid master section selection".to_string(),
                    ));
                }

                if self.is_audio_group_section(section) {
                    if let Some(flattened) = self.flattened_row_mappings.get(&section) {
                        flattened.get(row).cloned().ok_or_else(|| {
                            VlcError::InvalidArg(format!(
                                "detail row {row} out of bounds ({})",
                                flattened.len()
                            ))
                        })
                    } else {
                        let flattened = self.build_flattened_array_for_audio_group_section(section)?;
                        flattened.get(row).cloned().ok_or_else(|| {
                            VlcError::InvalidArg(format!(
                                "detail row {row} out of bounds ({})",
                                flattened.len()
                            ))
                        })
                    }
                } else {
                    let section_array = self.array_for_section(section);
                    section_array.get(row).cloned().ok_or_else(|| {
                        VlcError::InvalidArg(format!(
                            "detail row {row} out of bounds ({})",
                            section_array.len()
                        ))
                    })
                }
            }
        }
    }

    /// Mirrors `rowForLibraryItem:` — searches visible sections for `library_item.library_id()`.
    pub fn row_for_library_item(&self, library_item: Option<&VlcLibraryItem>) -> Option<usize> {
        let item = library_item?;
        let target_id = item.library_id();

        for &section in &self.visible_section_mapping {
            let section_array = self.array_for_section(section);
            if let Some(idx) = Self::index_of_media_item(target_id, &section_array) {
                return Some(idx);
            }
        }
        None
    }

    /// Mirrors `updateHeaderForMasterSelection` and `updateHeaderInTableView:forMasterSelection:`.
    pub fn update_header_for_master_selection(&mut self) {
        let update = if let Some(selected_row) = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row)
        {
            let section = self.section_for_visible_index(selected_row as isize);
            let group_descriptor = self.create_group_descriptor_for_section(section);
            let fallback_detail = Some(group_descriptor.primary_detail_string().to_string());
            let parent_type = self.parent_type_for_section(section);
            let represented_item = Some(VlcLibraryRepresentedItem::new(
                VlcLibraryItem::Dummy(group_descriptor),
                parent_type,
            ));

            let fallback_title = match section {
                VlcLibraryFavoritesSection::VideoMedia => Some("Favorite Videos".to_string()),
                VlcLibraryFavoritesSection::AudioMedia => Some("Favorite Audio".to_string()),
                VlcLibraryFavoritesSection::Albums => Some("Favorite Albums".to_string()),
                VlcLibraryFavoritesSection::Artists => Some("Favorite Artists".to_string()),
                VlcLibraryFavoritesSection::Genres => Some("Favorite Genres".to_string()),
                VlcLibraryFavoritesSection::AllFavorites | VlcLibraryFavoritesSection::Count => {
                    None
                }
            };

            VlcLibraryHeaderUpdate {
                represented_item,
                fallback_title,
                fallback_detail,
            }
        } else {
            let total_count = self.favorite_video_media_array.len()
                + self.favorite_audio_media_array.len()
                + self.favorite_albums_array.len()
                + self.favorite_artists_array.len()
                + self.favorite_genres_array.len();
            VlcLibraryHeaderUpdate {
                represented_item: None,
                fallback_title: Some("Favorites".to_string()),
                fallback_detail: Some(format!("{total_count} items")),
            }
        };

        self.header_state.update_header_for_table_view(update);
    }

    /// Mirrors `currentParentType`. Defaults to `VideoLibrary` when no master row is selected.
    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        if let Some(selected_row) = self
            .master_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row)
        {
            let section = self.section_for_visible_index(selected_row as isize);
            return self.parent_type_for_section(section);
        }
        VlcMediaLibraryParentGroupType::VideoLibrary
    }

    // -------------------------------------------------------------------------
    // NSCollectionViewDataSource / VLCLibraryCollectionViewDataSource
    // -------------------------------------------------------------------------

    /// Mirrors `numberOfSectionsInCollectionView:`.
    pub fn number_of_sections_in_collection_view(&self) -> usize {
        self.visible_section_mapping.len()
    }

    /// Mirrors `collectionView:numberOfItemsInSection:`.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        let favorites_section = self.section_for_visible_index(section as isize);
        self.section_len(favorites_section)
    }

    /// Mirrors `collectionView:itemForRepresentedObjectAtIndexPath:`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> VlcResult<VlcCollectionViewItem> {
        let section = self.section_for_visible_index(index_path.section as isize);
        let parent_type = self.parent_type_for_section(section);
        let item = self
            .library_item_at_index_path(index_path)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "no library item at section {} item {}",
                    index_path.section, index_path.item
                ))
            })?;

        Ok(VlcCollectionViewItem {
            identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            index_path,
            represented_item: VlcLibraryRepresentedItem::new(item, parent_type),
        })
    }

    /// Mirrors `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        kind: &str,
        index_path: VlcIndexPath,
    ) -> Option<VlcSupplementaryView> {
        let section = self.section_for_visible_index(index_path.section as isize);

        if kind == NS_COLLECTION_ELEMENT_KIND_SECTION_HEADER {
            return Some(VlcSupplementaryView::SectionHeader {
                identifier: VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
                title: self.title_for_section(section).to_string(),
            });
        }

        if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            if self.is_audio_group_section(section) {
                return self.view_for_supplementary_element_of_kind(
                    VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                    index_path,
                );
            } else if self.is_media_list_section(section) {
                return self.view_for_supplementary_element_of_kind(
                    VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                    index_path,
                );
            }

            let item = self.library_item_at_index_path(index_path)?;
            item.first_media_item()?;
            let parent_type = self.parent_type_for_section(section);
            return Some(VlcSupplementaryView::MediaItemDetail {
                identifier: VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                represented_item: VlcLibraryRepresentedItem::new(item, parent_type),
                selected_index_path: index_path,
            });
        }

        if kind == VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            let item = self.library_item_at_index_path(index_path)?;
            let parent_type = self.parent_type_for_section(section);
            return Some(VlcSupplementaryView::AudioGroupDetail {
                identifier:
                    VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
                represented_item: VlcLibraryRepresentedItem::new(item, parent_type),
                selected_index_path: index_path,
            });
        }

        if kind == VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            let item = self.library_item_at_index_path(index_path)?;
            let parent_type = self.parent_type_for_section(section);
            return Some(VlcSupplementaryView::MediaItemListDetail {
                identifier:
                    VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
                represented_item: VlcLibraryRepresentedItem::new(item, parent_type),
                selected_index_path: index_path,
            });
        }

        None
    }

    /// Mirrors `collectionView:aspectRatioForSection:`.
    pub fn aspect_ratio_for_section(
        &self,
        section: usize,
    ) -> VlcLibraryCollectionViewItemAspectRatio {
        if self.section_for_visible_index(section as isize) == VlcLibraryFavoritesSection::VideoMedia
        {
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        } else {
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        }
    }

    /// Mirrors `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(&self, index_path: VlcIndexPath) -> Option<VlcLibraryItem> {
        let section = self.section_for_visible_index(index_path.section as isize);
        let section_array = self.array_for_section(section);
        section_array.get(index_path.item).cloned()
    }

    /// Mirrors `indexPathForLibraryItem:`.
    pub fn index_path_for_library_item(
        &self,
        library_item: Option<&VlcLibraryItem>,
    ) -> Option<VlcIndexPath> {
        let item = library_item?;
        let target_id = item.library_id();

        for (visible_index, &section) in self.visible_section_mapping.iter().enumerate() {
            let section_array = self.array_for_section(section);
            if let Some(item_index) = Self::index_of_media_item(target_id, &section_array) {
                return Some(VlcIndexPath::new(visible_index, item_index));
            }
        }
        None
    }

    /// Mirrors `representedItemsAtIndexPaths:forCollectionView:`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<VlcIndexPath>,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            let section = self.section_for_visible_index(index_path.section as isize);
            let parent_type = self.parent_type_for_section(section);
            if let Some(item) = self.library_item_at_index_path(index_path) {
                represented_items.push(VlcLibraryRepresentedItem::new(item, parent_type));
            }
        }
        represented_items
    }

    /// Mirrors `supplementaryDetailViewKind`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        if let Some(cv) = self.collection_view.as_ref() {
            if let Some(first_index_path) = cv.selection_index_paths.iter().next() {
                let section = self.section_for_visible_index(first_index_path.section as isize);
                if self.is_audio_group_section(section) {
                    return VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND;
                } else if self.is_media_list_section(section) {
                    return VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_LIST_SUPPLEMENTARY_DETAIL_VIEW_KIND;
                }
            }
        }
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Mirrors `allFavoritesArray` accessor.
    pub fn all_favorites_array(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.all_favorites_array
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video(id: i64, title: &str) -> VlcMediaLibraryMediaItem {
        let mut item = VlcMediaLibraryMediaItem::new(id, title, true);
        item.duration = vlc_tick_from_ms(120_000);
        item
    }

    fn sample_audio(id: i64, title: &str) -> VlcMediaLibraryMediaItem {
        let mut item = VlcMediaLibraryMediaItem::new(id, title, false);
        item.duration = vlc_tick_from_ms(210_000);
        item
    }

    #[test]
    fn test_visible_section_mapping_threshold_and_metadata() {
        let mut ds = VlcLibraryFavoritesDataSource::new();
        let mut store = VlcLibraryModelStore::default();

        // Empty model -> 0 visible sections
        ds.reload_data(Some(&store)).unwrap();
        assert!(ds.visible_sections().is_empty());
        assert_eq!(
            ds.section_for_visible_index(0),
            VlcLibraryFavoritesSection::Count
        );
        assert_eq!(
            ds.section_for_visible_index(-1),
            VlcLibraryFavoritesSection::Count
        );

        // Single concrete section -> AllFavorites is NOT inserted
        store.favorite_video_media.push(sample_video(10, "Clip A"));
        store.all_favorites = store.favorite_video_media.clone();
        ds.reload_data(Some(&store)).unwrap();
        assert_eq!(
            ds.visible_sections(),
            &[VlcLibraryFavoritesSection::VideoMedia]
        );
        assert_eq!(
            ds.aspect_ratio_for_section(0),
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );

        // Two+ concrete sections -> AllFavorites is prepended at index 0
        let track = sample_audio(20, "Track 1");
        store
            .favorite_albums
            .push(VlcMediaLibraryAlbum::new(200, "Album X", vec![track]));
        ds.reload_data(Some(&store)).unwrap();
        assert_eq!(
            ds.visible_sections(),
            &[
                VlcLibraryFavoritesSection::AllFavorites,
                VlcLibraryFavoritesSection::VideoMedia,
                VlcLibraryFavoritesSection::Albums,
            ]
        );
        assert_eq!(
            ds.visible_index_for_section(VlcLibraryFavoritesSection::Albums),
            Some(2)
        );
        assert_eq!(
            ds.title_for_section(VlcLibraryFavoritesSection::AudioMedia),
            "Favorite Music"
        );
        assert_eq!(
            ds.parent_type_for_section(VlcLibraryFavoritesSection::Albums),
            VlcMediaLibraryParentGroupType::Album
        );
        assert_eq!(
            ds.aspect_ratio_for_section(0),
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        );
        assert_eq!(
            ds.aspect_ratio_for_section(1),
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );
    }

    #[test]
    fn test_audio_group_flattening_and_supplementary_redirects() {
        let mut ds = VlcLibraryFavoritesDataSource::new();
        ds.master_table_view = Some(VlcTableViewState::new(true));
        ds.detail_table_view = Some(VlcTableViewState::new(true));
        ds.collection_view = Some(VlcCollectionViewState::new(true));

        let t1 = sample_audio(1, "Song One");
        let t2 = sample_audio(2, "Song Two");
        let album1 = VlcMediaLibraryAlbum::new(101, "Debut", vec![t1]);
        let album2 = VlcMediaLibraryAlbum::new(102, "Encore", vec![t2]);
        let artist = VlcMediaLibraryAudioGroup::new(
            1001,
            "Artist Alpha",
            false,
            vec![album1.clone(), album2],
        );

        let store = VlcLibraryModelStore {
            favorite_albums: vec![album1],
            favorite_artists: vec![artist],
            ..Default::default()
        };
        ds.reload_data(Some(&store)).unwrap();

        // Visible sections: [AllFavorites(0), Albums(1), Artists(2)]
        ds.master_table_view.as_mut().unwrap().selected_row = Some(2);
        assert_eq!(ds.number_of_rows_in_table_view(VlcFavoritesTableRole::Detail), 3);
        let row0 = ds
            .library_item_at_row(0, VlcFavoritesTableRole::Detail)
            .unwrap();
        let row1 = ds
            .library_item_at_row(1, VlcFavoritesTableRole::Detail)
            .unwrap();
        assert_eq!(row0.display_string(), "Artist Alpha");
        assert_eq!(row1.display_string(), "Debut");

        // Supplementary detail view redirects by section type
        let artist_view = ds
            .view_for_supplementary_element_of_kind(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                VlcIndexPath::new(2, 0),
            )
            .unwrap();
        assert!(matches!(
            artist_view,
            VlcSupplementaryView::AudioGroupDetail { .. }
        ));

        let album_view = ds
            .view_for_supplementary_element_of_kind(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                VlcIndexPath::new(1, 0),
            )
            .unwrap();
        assert!(matches!(
            album_view,
            VlcSupplementaryView::MediaItemListDetail { .. }
        ));

        ds.collection_view
            .as_mut()
            .unwrap()
            .selection_index_paths
            .insert(VlcIndexPath::new(2, 0));
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_AUDIO_GROUP_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
    }

    #[test]
    fn test_reload_selection_header_and_notifications() {
        let mut ds = VlcLibraryFavoritesDataSource::new();
        assert!(ds.is_connected());
        assert_eq!(ds.observed_notifications().len(), 7);

        let mut master = VlcTableViewState::new(true);
        master.selected_row = Some(1);
        ds.master_table_view = Some(master);
        ds.detail_table_view = Some(VlcTableViewState::new(true));
        let mut cv = VlcCollectionViewState::new(true);
        cv.selection_index_paths.insert(VlcIndexPath::new(0, 0));
        ds.collection_view = Some(cv);

        let v1 = sample_video(11, "V1");
        let a1 = sample_audio(22, "A1");
        let store = VlcLibraryModelStore {
            favorite_video_media: vec![v1],
            favorite_audio_media: vec![a1.clone()],
            all_favorites: vec![a1.clone()],
            ..Default::default()
        };

        ds.reload_data(Some(&store)).unwrap();
        assert_eq!(
            ds.posted_notifications(),
            &[VLC_LIBRARY_FAVORITES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION]
        );
        // Collection view selection cleared; master selection preserved at row 1 (VideoMedia)
        assert!(
            ds.collection_view
                .as_ref()
                .unwrap()
                .selection_index_paths
                .is_empty()
        );
        assert_eq!(ds.master_table_view.as_ref().unwrap().selected_row, Some(1));
        assert_eq!(
            ds.header_state
                .last_update
                .as_ref()
                .and_then(|u| u.fallback_title.as_deref()),
            Some("Favorite Videos")
        );

        // Select AudioMedia (row 2) -> header uses "Favorite Audio"
        ds.master_table_view.as_mut().unwrap().selected_row = Some(2);
        ds.update_header_for_master_selection();
        assert_eq!(
            ds.header_state
                .last_update
                .as_ref()
                .and_then(|u| u.fallback_title.as_deref()),
            Some("Favorite Audio")
        );

        // Clear selection -> header uses "Favorites" + concrete total count (2 items)
        ds.master_table_view.as_mut().unwrap().selected_row = None;
        ds.update_header_for_master_selection();
        let header = ds.header_state.last_update.as_ref().unwrap();
        assert_eq!(header.fallback_title.as_deref(), Some("Favorites"));
        assert_eq!(header.fallback_detail.as_deref(), Some("2 items"));
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::VideoLibrary
        );

        // MediaItemUpdated updates playback state in place
        let mut updated = a1;
        updated.progress = 0.75;
        updated.play_count = 4;
        updated.last_played_date = 1_700_000_000;
        ds.handle_notification(
            VlcLibraryFavoritesNotification::MediaItemUpdated(updated),
            None,
        )
        .unwrap();
        assert_eq!(ds.all_favorites_array()[0].progress, 0.75);
        assert_eq!(ds.all_favorites_array()[0].play_count, 4);
    }

    #[test]
    fn test_item_lookup_and_pasteboard_writer() {
        let mut ds = VlcLibraryFavoritesDataSource::new();
        let v1 = sample_video(55, "Demo Movie");
        let a1 = sample_audio(66, "Demo Song");
        let store = VlcLibraryModelStore {
            favorite_video_media: vec![v1.clone()],
            favorite_audio_media: vec![a1.clone()],
            all_favorites: vec![v1.clone(), a1],
            ..Default::default()
        };
        ds.reload_data(Some(&store)).unwrap();

        let target = VlcLibraryItem::MediaItem(v1);
        assert_eq!(
            ds.index_path_for_library_item(Some(&target)),
            Some(VlcIndexPath::new(0, 0))
        );
        assert_eq!(ds.row_for_library_item(Some(&target)), Some(0));

        let pasteboard = ds
            .pasteboard_writer_for_row(0, VlcFavoritesTableRole::Master)
            .unwrap();
        assert_eq!(pasteboard.display_string, "All Favorites");
        assert_eq!(pasteboard.media_items.len(), 2);

        let mut selected = BTreeSet::new();
        selected.insert(VlcIndexPath::new(0, 1));
        let represented = ds.represented_items_at_index_paths(&selected);
        assert_eq!(represented.len(), 1);
        assert_eq!(represented[0].item.library_id(), 66);
        assert_eq!(
            represented[0].parent_type,
            VlcMediaLibraryParentGroupType::AllFavorites
        );

        ds.disconnect();
        assert!(!ds.is_connected());
    }
}
