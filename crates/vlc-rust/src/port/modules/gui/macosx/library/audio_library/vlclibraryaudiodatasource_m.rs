//! Pure-Rust port of `videolan/vlc` macOS audio library data source.
//!
//! Upstream source: `modules/gui/macosx/library/audio-library/VLCLibraryAudioDataSource.m`
//! (and matching header `modules/gui/macosx/library/audio-library/VLCLibraryAudioDataSource.h`).
//!
//! Original copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashSet;

use crate::prelude::*;

/// Autosave identifier for the songs table view (`VLCLibrarySongsTableViewAutosaveName`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_AUTOSAVE_NAME: &str = "VLCLibrarySongsTableView";

/// User defaults preference key for hidden columns (`VLCLibrarySongsTableViewHiddenColumnsPreferenceKey`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_HIDDEN_COLUMNS_PREFERENCE_KEY: &str =
    "VLCLibrarySongsTableViewHiddenColumns";

/// Column identifier for the currently playing indicator column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingColumnIdentifier";
/// Column identifier for the song title column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewTitleColumnIdentifier";
/// Column identifier for the duration column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewDurationColumnIdentifier";
/// Column identifier for the artist column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewArtistColumnIdentifier";
/// Column identifier for the album column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewAlbumColumnIdentifier";
/// Column identifier for the genre column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewGenreColumnIdentifier";
/// Column identifier for the play count column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewPlayCountColumnIdentifier";
/// Column identifier for the release year column.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewYearColumnIdentifier";

/// Sort descriptor key for title sorting (`VLCLibraryTitleSortDescriptorKey`).
pub const VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryTitleSortDescriptorKey";
/// Sort descriptor key for duration sorting (`VLCLibraryDurationSortDescriptorKey`).
pub const VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryDurationSortDescriptorKey";
/// Sort descriptor key for artist sorting (`VLCLibraryArtistSortDescriptorKey`).
pub const VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryArtistSortDescriptorKey";
/// Sort descriptor key for album sorting (`VLCLibraryAlbumSortDescriptorKey`).
pub const VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryAlbumSortDescriptorKey";
/// Sort descriptor key for play count sorting (`VLCLibraryPlayCountSortDescriptorKey`).
pub const VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryPlayCountSortDescriptorKey";
/// Sort descriptor key for release year sorting (`VLCLibraryYearSortDescriptorKey`).
pub const VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryYearSortDescriptorKey";
/// Sort descriptor key for rating sorting (`VLCLibraryRatingSortDescriptorKey`).
pub const VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryRatingSortDescriptorKey";

/// Notification posted whenever `displayed_collection` finishes reloading.
pub const VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification";

/// Default collection view item reuse identifier.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";
/// Nib / class name registered for collection view items.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_CLASS_NAME: &str = "VLCLibraryCollectionViewItem";
/// Supplementary detail view kind (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
/// Supplementary detail view identifier (`VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";
/// Supplementary detail view nib name.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB_NAME: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailView";

/// Audio library segment selector (`VLCAudioLibrarySegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcAudioLibrarySegment {
    #[default]
    Unknown = -1,
    Artists = 0,
    Albums = 1,
    Songs = 2,
    Genres = 3,
    Recents = 4,
}

/// Parent group category for media library items (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    AudioLibrary,
    RecentAudios,
    Album,
    Artist,
    Genre,
}

/// Media library sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default,
    Duration,
    Artist,
    Album,
    PlayCount,
    ReleaseDate,
    Rating,
}

/// Collection view flow layout scroll direction (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Subscribed library and player notifications handled in `-connect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioNotification {
    AudioMediaListReset,
    AllCachesDropped,
    AudioMediaItemUpdated,
    AudioMediaItemDeleted,
    ArtistListReset,
    ArtistUpdated,
    ArtistDeleted,
    AlbumListReset,
    AlbumUpdated,
    AlbumDeleted,
    GenreListReset,
    GenreUpdated,
    GenreDeleted,
    CurrentMediaItemChanged,
}

impl AudioNotification {
    /// Returns the upstream Cocoa notification name string.
    pub const fn notification_name(self) -> &'static str {
        match self {
            Self::AudioMediaListReset => "VLCLibraryModelAudioMediaListReset",
            Self::AllCachesDropped => "VLCLibraryModelAllCachesDropped",
            Self::AudioMediaItemUpdated => "VLCLibraryModelAudioMediaItemUpdated",
            Self::AudioMediaItemDeleted => "VLCLibraryModelAudioMediaItemDeleted",
            Self::ArtistListReset => "VLCLibraryModelArtistListReset",
            Self::ArtistUpdated => "VLCLibraryModelArtistUpdated",
            Self::ArtistDeleted => "VLCLibraryModelArtistDeleted",
            Self::AlbumListReset => "VLCLibraryModelAlbumListReset",
            Self::AlbumUpdated => "VLCLibraryModelAlbumUpdated",
            Self::AlbumDeleted => "VLCLibraryModelAlbumDeleted",
            Self::GenreListReset => "VLCLibraryModelGenreListReset",
            Self::GenreUpdated => "VLCLibraryModelGenreUpdated",
            Self::GenreDeleted => "VLCLibraryModelGenreDeleted",
            Self::CurrentMediaItemChanged => "VLCPlayerCurrentMediaItemChanged",
        }
    }

    /// All 14 notifications registered by `connect`.
    pub const ALL_OBSERVED: [Self; 14] = [
        Self::AudioMediaListReset,
        Self::AllCachesDropped,
        Self::AudioMediaItemUpdated,
        Self::AudioMediaItemDeleted,
        Self::ArtistListReset,
        Self::ArtistUpdated,
        Self::ArtistDeleted,
        Self::AlbumListReset,
        Self::AlbumUpdated,
        Self::AlbumDeleted,
        Self::GenreListReset,
        Self::GenreUpdated,
        Self::GenreDeleted,
        Self::CurrentMediaItemChanged,
    ];
}

/// Pure-Rust representation of `NSSortDescriptor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SortDescriptor {
    pub key: String,
    pub ascending: bool,
}

impl SortDescriptor {
    /// Creates a new sort descriptor with key and direction.
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
        }
    }
}

/// Pure-Rust representation of `NSIndexPath` (`item`, `section`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an index path for `(item, section)` matching `[NSIndexPath indexPathForItem:inSection:]`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Kind of library item held inside `displayed_collection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioLibraryItemKind {
    MediaItem,
    Artist,
    Album,
    Genre,
    AllAudioGroups,
}

/// Pure-Rust model of `id<VLCMediaLibraryItemProtocol>` / `VLCMediaLibraryMediaItem` /
/// `VLCLibraryAllAudioGroupsMediaLibraryItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryItem {
    pub library_id: i64,
    pub kind: AudioLibraryItemKind,
    pub display_string: String,
    pub primary_detail_string: String,
    pub mrl: Option<String>,
    pub duration: VlcTick,
    pub play_count: u32,
    pub release_year: u32,
    pub rating: u8,
    pub meta: VlcMeta,
}

impl MediaLibraryItem {
    /// Creates a synthetic "All artists" / "All genres" group item (`VLCLibraryAllAudioGroupsMediaLibraryItem`).
    pub fn all_audio_groups(display_string: impl Into<String>) -> Self {
        Self {
            library_id: 0,
            kind: AudioLibraryItemKind::AllAudioGroups,
            display_string: display_string.into(),
            primary_detail_string: String::new(),
            mrl: None,
            duration: VLC_TICK_INVALID,
            play_count: 0,
            release_year: 0,
            rating: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a standard media or group item.
    pub fn new(
        library_id: i64,
        kind: AudioLibraryItemKind,
        display_string: impl Into<String>,
        primary_detail_string: impl Into<String>,
    ) -> Self {
        Self {
            library_id,
            kind,
            display_string: display_string.into(),
            primary_detail_string: primary_detail_string.into(),
            mrl: None,
            duration: VLC_TICK_INVALID,
            play_count: 0,
            release_year: 0,
            rating: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches an MRL (typically for audio media items).
    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.mrl = Some(mrl.into());
        self
    }

    /// Attaches a duration tick value.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RepresentedItem {
    pub item: MediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl RepresentedItem {
    /// Creates a represented item wrapper for playback or UI presentation.
    pub fn new(item: MediaLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of an `NSTableColumn` in the songs table.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableColumnState {
    pub identifier: String,
    pub title: String,
    pub hidden: bool,
    pub sort_descriptor_prototype: Option<SortDescriptor>,
}

impl TableColumnState {
    /// Creates a visible table column with an identifier and header title.
    pub fn new(identifier: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            hidden: false,
            sort_descriptor_prototype: None,
        }
    }
}

/// Pure-Rust representation of an `NSMenuItem` in the songs table header menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MenuItemState {
    pub title: String,
    pub column_identifier: String,
    pub checked: bool,
    pub enabled: bool,
}

/// Pure-Rust representation of `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioGroupDataSourceState {
    pub connected: bool,
    pub represented_audio_group: Option<MediaLibraryItem>,
}

impl AudioGroupDataSourceState {
    /// Connects the audio group sub-data-source.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Disconnects the audio group sub-data-source.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Snapshot emitted to `VLCLibraryGroupHeaderDelegate`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GroupHeaderUpdate {
    pub represented_item: Option<RepresentedItem>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
}

/// State of the songs `NSTableView`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SongsTableViewState {
    pub attached: bool,
    pub is_self_data_source: bool,
    pub autosave_name: String,
    pub autosave_table_columns: bool,
    pub columns: Vec<TableColumnState>,
    pub sort_descriptors: Vec<SortDescriptor>,
    pub header_menu: Vec<MenuItemState>,
    pub selected_rows: Vec<usize>,
    pub visible_row_scrolled_to: Option<usize>,
    pub reload_count: usize,
    pub reloaded_cells: Vec<(Vec<usize>, Vec<usize>)>,
    pub removed_rows_history: Vec<Vec<usize>>,
}

impl SongsTableViewState {
    /// Creates an attached songs table view with the given columns.
    pub fn with_columns(columns: Vec<TableColumnState>) -> Self {
        Self {
            attached: true,
            is_self_data_source: true,
            columns,
            ..Self::default()
        }
    }

    /// Returns the primary selected row (`selectedRow`).
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_rows.first().copied()
    }

    /// Deselects all rows (`deselectAll:`).
    pub fn deselect_all(&mut self) {
        self.selected_rows.clear();
    }

    /// Scrolls the specified row into view (`scrollRowToVisible:`).
    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.visible_row_scrolled_to = Some(row);
    }

    /// Reloads the entire table (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// State of the collection-selection `NSTableView` (artist/album/genre list mode).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CollectionSelectionTableViewState {
    pub attached: bool,
    pub is_self_data_source: bool,
    pub has_double_action: bool,
    pub selected_rows: Vec<usize>,
    pub visible_row_scrolled_to: Option<usize>,
    pub reload_count: usize,
}

impl CollectionSelectionTableViewState {
    /// Creates an attached collection selection table view.
    pub fn attached() -> Self {
        Self {
            attached: true,
            is_self_data_source: true,
            ..Self::default()
        }
    }

    /// Returns the primary selected row (`selectedRow`), or `None` when unselected (`-1`).
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_rows.first().copied()
    }

    /// Deselects all rows (`deselectAll:`).
    pub fn deselect_all(&mut self) {
        self.selected_rows.clear();
    }

    /// Selects the given row indices (`selectRowIndexes:byExtendingSelection:NO`).
    pub fn select_row_indices(&mut self, indices: &[usize]) {
        self.selected_rows = indices.to_vec();
    }

    /// Scrolls the specified row into view (`scrollRowToVisible:`).
    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.visible_row_scrolled_to = Some(row);
    }

    /// Reloads the entire table (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// State of the `NSCollectionView` and its `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CollectionViewState {
    pub attached: bool,
    pub is_self_data_source: bool,
    pub registered_item_classes: Vec<(String, String)>,
    pub registered_supplementary_views: Vec<(String, String, String)>,
    pub selection_index_paths: Vec<IndexPath>,
    pub scroll_direction: VlcCollectionViewScrollDirection,
    pub flow_layout_reset_count: usize,
    pub reload_count: usize,
    pub reloaded_index_paths: Vec<IndexPath>,
    pub deleted_index_paths: Vec<IndexPath>,
}

impl CollectionViewState {
    /// Creates an attached collection view with default vertical scroll layout.
    pub fn attached() -> Self {
        Self {
            attached: true,
            is_self_data_source: true,
            ..Self::default()
        }
    }

    /// Deselects all items (`deselectAll:`).
    pub fn deselect_all(&mut self) {
        self.selection_index_paths.clear();
    }

    /// Resets the flow layout (`[collectionViewFlowLayout resetLayout]`).
    pub fn reset_layout(&mut self) {
        self.flow_layout_reset_count += 1;
    }

    /// Reloads the entire collection view (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Backing `VLCLibraryModel` + `VLCLibraryController` state needed by the audio data source.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioLibraryModel {
    pub filter_string: String,
    pub audio_media: Vec<MediaLibraryItem>,
    pub recent_audio_media: Vec<MediaLibraryItem>,
    pub albums: Vec<MediaLibraryItem>,
    pub artists: Vec<MediaLibraryItem>,
    pub genres: Vec<MediaLibraryItem>,
    pub last_sorting_criteria: VlcMlSortingCriteria,
    pub descending_library_sorting: bool,
}

impl AudioLibraryModel {
    /// Applies sorting parameters matching `[libraryController sortByCriteria:andDescending:]`.
    pub fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool) {
        self.last_sorting_criteria = criteria;
        self.descending_library_sorting = descending;
    }

    /// Number of audio media items (`numberOfAudioMedia`).
    pub fn number_of_audio_media(&self) -> usize {
        self.audio_media.len()
    }

    /// Number of recent audio media items (`numberOfRecentAudioMedia`).
    pub fn number_of_recent_audio_media(&self) -> usize {
        self.recent_audio_media.len()
    }

    /// Number of albums (`numberOfAlbums`).
    pub fn number_of_albums(&self) -> usize {
        self.albums.len()
    }

    /// Number of artists (`numberOfArtists`).
    pub fn number_of_artists(&self) -> usize {
        self.artists.len()
    }

    /// Number of genres (`numberOfGenres`).
    pub fn number_of_genres(&self) -> usize {
        self.genres.len()
    }
}

/// Pasteboard entry produced by `tableView:pasteboardWriterForRow:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PasteboardEntry {
    pub library_id: i64,
    pub display_string: String,
    pub mrl: Option<String>,
}

/// Supplementary view payload produced by `collectionView:viewForSupplementaryElementOfKind:atIndexPath:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SupplementaryDetailViewData {
    pub kind: String,
    pub identifier: String,
    pub represented_item: RepresentedItem,
    pub selected_item_index_path: IndexPath,
    pub layout_scroll_direction: VlcCollectionViewScrollDirection,
}

/// Pure-Rust port of `VLCLibraryAudioDataSource`.
#[derive(Debug, Clone)]
pub struct VlcLibraryAudioDataSource {
    pub library_model: Option<AudioLibraryModel>,
    pub collection_selection_table_view: Option<CollectionSelectionTableViewState>,
    pub songs_table_view: Option<SongsTableViewState>,
    pub collection_view: Option<CollectionViewState>,
    pub collection_view_item_identifier: String,
    pub audio_library_segment: VlcAudioLibrarySegment,
    pub current_parent_type: VlcMediaLibraryParentGroupType,
    pub audio_group_data_source: AudioGroupDataSourceState,
    pub displayed_collection: Vec<MediaLibraryItem>,
    pub displayed_collection_updating: bool,
    pub hidden_columns_preference: Vec<String>,
    pub subscribed_notifications: Vec<AudioNotification>,
    pub last_header_update: Option<GroupHeaderUpdate>,
    pub played_items: Vec<RepresentedItem>,
    pub displayed_collection_changed_count: usize,
}

impl Default for VlcLibraryAudioDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryAudioDataSource {
    /// Initializes a new audio library data source matching `-init`.
    pub fn new() -> Self {
        Self {
            library_model: None,
            collection_selection_table_view: None,
            songs_table_view: None,
            collection_view: None,
            collection_view_item_identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            audio_library_segment: VlcAudioLibrarySegment::Unknown,
            current_parent_type: VlcMediaLibraryParentGroupType::Unknown,
            audio_group_data_source: AudioGroupDataSourceState::default(),
            displayed_collection: Vec::new(),
            displayed_collection_updating: false,
            hidden_columns_preference: Vec::new(),
            subscribed_notifications: Vec::new(),
            last_header_update: None,
            played_items: Vec::new(),
            displayed_collection_changed_count: 0,
        }
    }

    /// Attaches a collection view and runs `setup_collection_view`.
    pub fn set_collection_view(&mut self, collection_view: Option<CollectionViewState>) {
        self.collection_view = collection_view;
        if let Some(cv) = self.collection_view.as_mut() {
            Self::setup_collection_view(cv);
        }
    }

    /// Attaches a songs table view and runs `setup_songs_table_view`.
    pub fn set_songs_table_view(&mut self, songs_table_view: Option<SongsTableViewState>) {
        self.songs_table_view = songs_table_view;
        if self.songs_table_view.is_some() {
            let _ = self.setup_songs_table_view();
        }
    }

    /// Attaches the collection selection table view and configures double-click targeting.
    pub fn set_collection_selection_table_view(
        &mut self,
        collection_selection_table_view: Option<CollectionSelectionTableViewState>,
    ) {
        self.collection_selection_table_view = collection_selection_table_view;
        if let Some(tv) = self.collection_selection_table_view.as_mut() {
            tv.has_double_action = true;
        }
    }

    /// Registers item class and supplementary nib on `collection_view` (`+setupCollectionView:`).
    pub fn setup_collection_view(collection_view: &mut CollectionViewState) {
        let item_reg = (
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_CLASS_NAME.to_string(),
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
        );
        if !collection_view.registered_item_classes.contains(&item_reg) {
            collection_view.registered_item_classes.push(item_reg);
        }

        let supp_reg = (
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB_NAME.to_string(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER.to_string(),
        );
        if !collection_view.registered_supplementary_views.contains(&supp_reg) {
            collection_view.registered_supplementary_views.push(supp_reg);
        }
    }

    /// Configures the songs table view, sort descriptors, header menu, and hidden columns.
    pub fn setup_songs_table_view(&mut self) -> VlcResult<()> {
        {
            let tv = self
                .songs_table_view
                .as_mut()
                .ok_or_else(|| VlcError::InvalidArg("Songs table view must not be nil".into()))?;
            tv.autosave_name = VLC_LIBRARY_SONGS_TABLE_VIEW_AUTOSAVE_NAME.to_string();
            tv.autosave_table_columns = true;
        }

        self.setup_prototype_sort_descriptors_for_songs_table_view();
        self.setup_existing_sort_for_songs_table_view();
        self.setup_column_visibility_menu_for_songs_table_view();
        self.restore_hidden_columns_for_songs_table_view();
        Ok(())
    }

    /// Populates `sort_descriptor_prototype` on every column of `songs_table_view`.
    pub fn setup_prototype_sort_descriptors_for_songs_table_view(&mut self) {
        if let Some(tv) = self.songs_table_view.as_mut() {
            Self::setup_prototype_sort_descriptors_for_table_view(tv);
        }
    }

    /// Populates `sort_descriptor_prototype` on every column of `table_view`.
    pub fn setup_prototype_sort_descriptors_for_table_view(table_view: &mut SongsTableViewState) {
        for column in &mut table_view.columns {
            if let Some(desc) =
                Self::sort_descriptor_prototype_for_songs_table_view_column_identifier(
                    &column.identifier,
                )
            {
                column.sort_descriptor_prototype = Some(desc);
            }
        }
    }

    /// Returns the prototype `SortDescriptor` for a songs table column identifier.
    pub fn sort_descriptor_prototype_for_songs_table_view_column_identifier(
        column_identifier: &str,
    ) -> Option<SortDescriptor> {
        match column_identifier {
            VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY, true))
            }
            VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY, true))
            }
            VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY, true))
            }
            VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY, true))
            }
            VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY, true))
            }
            VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER => {
                Some(SortDescriptor::new(VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY, true))
            }
            _ => None,
        }
    }

    /// Syncs `songs_table_view.sort_descriptors` from `library_model` sorting state.
    pub fn setup_existing_sort_for_songs_table_view(&mut self) {
        let (criteria, descending) = match self.library_model.as_ref() {
            Some(model) => (model.last_sorting_criteria, model.descending_library_sorting),
            None => (VlcMlSortingCriteria::Default, false),
        };
        let key = Self::sort_descriptor_key_from_vlc_ml_sorting_criteria(criteria);
        let descriptor = SortDescriptor::new(key, !descending);
        if let Some(tv) = self.songs_table_view.as_mut() {
            tv.sort_descriptors = vec![descriptor];
        }
    }

    /// Maps `VlcMlSortingCriteria` to the corresponding sort descriptor key constant.
    pub const fn sort_descriptor_key_from_vlc_ml_sorting_criteria(
        criteria: VlcMlSortingCriteria,
    ) -> &'static str {
        match criteria {
            VlcMlSortingCriteria::Default => VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::Duration => VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::Artist => VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::Album => VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::PlayCount => VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::ReleaseDate => VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY,
            VlcMlSortingCriteria::Rating => VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY,
        }
    }

    /// Maps a sort descriptor key back to `VlcMlSortingCriteria`.
    pub fn sort_descriptor_key_to_vlc_ml_sorting_criteria(
        sort_descriptor_key: &str,
    ) -> VlcMlSortingCriteria {
        match sort_descriptor_key {
            VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::Default,
            VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::Duration,
            VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::Artist,
            VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::Album,
            VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::PlayCount,
            VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::ReleaseDate,
            VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY => VlcMlSortingCriteria::Rating,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Builds the header context menu for toggling column visibility.
    pub fn setup_column_visibility_menu_for_songs_table_view(&mut self) {
        let Some(tv) = self.songs_table_view.as_mut() else {
            return;
        };

        let mut menu = Vec::new();
        for column in &tv.columns {
            if column.identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER {
                continue;
            }
            menu.push(MenuItemState {
                title: column.title.clone(),
                column_identifier: column.identifier.clone(),
                checked: !column.hidden,
                enabled: column.identifier != VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
            });
        }
        tv.header_menu = menu;
    }

    /// Restores column visibility from `hidden_columns_preference`, keeping SongPlaying and Title visible.
    pub fn restore_hidden_columns_for_songs_table_view(&mut self) {
        let hidden_set: HashSet<&str> = self
            .hidden_columns_preference
            .iter()
            .map(String::as_str)
            .collect();

        if let Some(tv) = self.songs_table_view.as_mut() {
            for column in &mut tv.columns {
                if column.identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER
                    || column.identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER
                {
                    column.hidden = false;
                } else {
                    column.hidden = hidden_set.contains(column.identifier.as_str());
                }
            }
        }
        self.menu_needs_update();
    }

    /// Persists hidden column identifiers (excluding SongPlaying and Title) into `hidden_columns_preference`.
    pub fn persist_hidden_columns_for_songs_table_view(&mut self) {
        let Some(tv) = self.songs_table_view.as_ref() else {
            return;
        };

        let mut hidden = Vec::new();
        for column in &tv.columns {
            if column.hidden
                && column.identifier != VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER
                && column.identifier != VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER
            {
                hidden.push(column.identifier.clone());
            }
        }
        self.hidden_columns_preference = hidden;
    }

    /// Toggles visibility for a songs table column (ignoring the mandatory Title column).
    pub fn toggle_songs_table_column_visibility(&mut self, column_identifier: &str) {
        if column_identifier == VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER {
            return;
        }

        let mut toggled = false;
        if let Some(tv) = self.songs_table_view.as_mut() {
            if let Some(col) = tv
                .columns
                .iter_mut()
                .find(|c| c.identifier == column_identifier)
            {
                col.hidden = !col.hidden;
                toggled = true;
            }
        }

        if toggled {
            self.persist_hidden_columns_for_songs_table_view();
            self.menu_needs_update();
        }
    }

    /// Refreshes checked and enabled states in `songs_table_view.header_menu` (`menuNeedsUpdate:`).
    pub fn menu_needs_update(&mut self) {
        let Some(tv) = self.songs_table_view.as_mut() else {
            return;
        };

        for item in &mut tv.header_menu {
            if let Some(col) = tv
                .columns
                .iter()
                .find(|c| c.identifier == item.column_identifier)
            {
                item.checked = !col.hidden;
                item.enabled =
                    col.identifier != VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER;
            }
        }
    }

    /// Handles `VLCPlayerCurrentMediaItemChanged` by scrolling the matching song row into view.
    pub fn currently_playing_item_changed(&mut self, current_item_mrl: Option<&str>) {
        let Some(mrl) = current_item_mrl else {
            return;
        };

        if self.current_parent_type == VlcMediaLibraryParentGroupType::AudioLibrary {
            let found = self
                .displayed_collection
                .iter()
                .position(|item| item.mrl.as_deref() == Some(mrl));

            if let Some(row) = found {
                if let Some(tv) = self.songs_table_view.as_mut() {
                    tv.scroll_row_to_visible(row);
                }
            }
        }
    }

    /// Returns the total item count from `library_model` for `current_parent_type`.
    pub fn collection_to_display_count(&self) -> VlcResult<usize> {
        let Some(model) = self.library_model.as_ref() else {
            return Ok(0);
        };

        match self.current_parent_type {
            VlcMediaLibraryParentGroupType::AudioLibrary => Ok(model.number_of_audio_media()),
            VlcMediaLibraryParentGroupType::RecentAudios => Ok(model.number_of_recent_audio_media()),
            VlcMediaLibraryParentGroupType::Album => Ok(model.number_of_albums()),
            VlcMediaLibraryParentGroupType::Artist => Ok(model.number_of_artists()),
            VlcMediaLibraryParentGroupType::Genre => Ok(model.number_of_genres()),
            VlcMediaLibraryParentGroupType::Unknown => Err(VlcError::InvalidArg(
                "current parent type should not be unknown, no collection to display".into(),
            )),
        }
    }

    /// Returns the count of collection view items excluding the leading list-only entry if present.
    pub fn displayed_collection_count(&self) -> usize {
        self.displayed_collection
            .len()
            .saturating_sub(self.collection_view_item_offset())
    }

    /// Extracts the raw collection slice for `current_parent_type` from `library_model`.
    pub fn collection_to_display(&self) -> Vec<MediaLibraryItem> {
        let Some(model) = self.library_model.as_ref() else {
            return Vec::new();
        };

        match self.current_parent_type {
            VlcMediaLibraryParentGroupType::AudioLibrary => model.audio_media.clone(),
            VlcMediaLibraryParentGroupType::RecentAudios => model.recent_audio_media.clone(),
            VlcMediaLibraryParentGroupType::Album => model.albums.clone(),
            VlcMediaLibraryParentGroupType::Artist => model.artists.clone(),
            VlcMediaLibraryParentGroupType::Genre => model.genres.clone(),
            VlcMediaLibraryParentGroupType::Unknown => Vec::new(),
        }
    }

    /// Initializes the segment to `Unknown` and subscribes to notifications (`-setup`).
    pub fn setup(&mut self) {
        self.audio_library_segment = VlcAudioLibrarySegment::Unknown;
        self.connect();
    }

    /// Subscribes to library & player notifications, connects `audio_group_data_source`, and reloads.
    pub fn connect(&mut self) {
        self.subscribed_notifications = AudioNotification::ALL_OBSERVED.to_vec();
        self.audio_group_data_source.connect();
        self.reload_data();
    }

    /// Unsubscribes all notifications and disconnects `audio_group_data_source`.
    pub fn disconnect(&mut self) {
        self.subscribed_notifications.clear();
        self.audio_group_data_source.disconnect();
    }

    /// Dispatches an observed notification (`AudioNotification`) with optional item or MRL payload.
    pub fn handle_notification(
        &mut self,
        notification: AudioNotification,
        item: Option<MediaLibraryItem>,
        current_item_mrl: Option<&str>,
    ) -> VlcResult<()> {
        match notification {
            AudioNotification::AllCachesDropped => {
                self.library_model_reset();
            }
            AudioNotification::AudioMediaListReset => {
                self.library_model_audio_media_items_reset();
            }
            AudioNotification::ArtistListReset => {
                self.library_model_artists_reset();
            }
            AudioNotification::AlbumListReset => {
                self.library_model_albums_reset();
            }
            AudioNotification::GenreListReset => {
                self.library_model_genres_reset();
            }
            AudioNotification::AudioMediaItemUpdated => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("AudioMediaItemUpdated requires a media item".into())
                })?;
                self.library_model_audio_media_item_updated(&item);
            }
            AudioNotification::ArtistUpdated => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("ArtistUpdated requires an artist item".into())
                })?;
                self.library_model_artist_updated(&item);
            }
            AudioNotification::AlbumUpdated => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("AlbumUpdated requires an album item".into())
                })?;
                self.library_model_album_updated(&item);
            }
            AudioNotification::GenreUpdated => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("GenreUpdated requires a genre item".into())
                })?;
                self.library_model_genre_updated(&item);
            }
            AudioNotification::AudioMediaItemDeleted => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("AudioMediaItemDeleted requires a media item".into())
                })?;
                self.library_model_audio_media_item_deleted(&item);
            }
            AudioNotification::ArtistDeleted => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("ArtistDeleted requires an artist item".into())
                })?;
                self.library_model_artist_deleted(&item);
            }
            AudioNotification::AlbumDeleted => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("AlbumDeleted requires an album item".into())
                })?;
                self.library_model_album_deleted(&item);
            }
            AudioNotification::GenreDeleted => {
                let item = item.ok_or_else(|| {
                    VlcError::InvalidArg("GenreDeleted requires a genre item".into())
                })?;
                self.library_model_genre_deleted(&item);
            }
            AudioNotification::CurrentMediaItemChanged => {
                self.currently_playing_item_changed(current_item_mrl);
            }
        }
        Ok(())
    }

    /// Reloads data when the library model resets and is non-`None`.
    pub fn library_model_reset(&mut self) {
        if self.library_model.is_none() {
            return;
        }
        self.reload_data();
    }

    /// Handles `VLCLibraryModelAudioMediaListReset`.
    pub fn library_model_audio_media_items_reset(&mut self) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::AudioLibrary
            && self.current_parent_type != VlcMediaLibraryParentGroupType::RecentAudios
        {
            return;
        }
        self.library_model_reset();
    }

    /// Handles `VLCLibraryModelArtistListReset`.
    pub fn library_model_artists_reset(&mut self) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Artist {
            return;
        }
        self.library_model_reset();
    }

    /// Handles `VLCLibraryModelAlbumListReset`.
    pub fn library_model_albums_reset(&mut self) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Album {
            return;
        }
        self.library_model_reset();
    }

    /// Handles `VLCLibraryModelGenreListReset`.
    pub fn library_model_genres_reset(&mut self) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Genre {
            return;
        }
        self.library_model_reset();
    }

    /// Updates a single item in place if `library_model` is present.
    pub fn library_model_audio_item_updated(&mut self, item: &MediaLibraryItem) {
        if self.library_model.is_none() {
            return;
        }
        self.reload_data_for_media_library_item(item);
    }

    /// Handles `VLCLibraryModelAudioMediaItemUpdated`.
    pub fn library_model_audio_media_item_updated(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::AudioLibrary
            && self.current_parent_type != VlcMediaLibraryParentGroupType::RecentAudios
        {
            return;
        }
        self.library_model_audio_item_updated(item);
    }

    /// Handles `VLCLibraryModelArtistUpdated`.
    pub fn library_model_artist_updated(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Artist {
            return;
        }
        self.library_model_audio_item_updated(item);
    }

    /// Handles `VLCLibraryModelAlbumUpdated`.
    pub fn library_model_album_updated(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Album {
            return;
        }
        self.library_model_audio_item_updated(item);
    }

    /// Handles `VLCLibraryModelGenreUpdated`.
    pub fn library_model_genre_updated(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Genre {
            return;
        }
        self.library_model_audio_item_updated(item);
    }

    /// Deletes a single item if `library_model` is present.
    pub fn library_model_audio_item_deleted(&mut self, item: &MediaLibraryItem) {
        if self.library_model.is_none() {
            return;
        }
        self.delete_data_for_media_library_item(item);
    }

    /// Handles `VLCLibraryModelAudioMediaItemDeleted`.
    pub fn library_model_audio_media_item_deleted(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::AudioLibrary
            && self.current_parent_type != VlcMediaLibraryParentGroupType::RecentAudios
        {
            return;
        }
        self.library_model_audio_item_deleted(item);
    }

    /// Handles `VLCLibraryModelArtistDeleted`.
    pub fn library_model_artist_deleted(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Artist {
            return;
        }
        self.library_model_audio_item_deleted(item);
    }

    /// Handles `VLCLibraryModelAlbumDeleted`.
    pub fn library_model_album_deleted(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Album {
            return;
        }
        self.library_model_audio_item_deleted(item);
    }

    /// Handles `VLCLibraryModelGenreDeleted`.
    pub fn library_model_genre_deleted(&mut self, item: &MediaLibraryItem) {
        if self.current_parent_type != VlcMediaLibraryParentGroupType::Genre {
            return;
        }
        self.library_model_audio_item_deleted(item);
    }

    /// Returns the currently selected item in `collection_view` (`selectedCollectionViewItem`).
    pub fn selected_collection_view_item(&self) -> Option<&MediaLibraryItem> {
        let index_path = self
            .collection_view
            .as_ref()?
            .selection_index_paths
            .first()
            .copied()?;
        self.library_item_at_index_path(index_path)
    }

    /// Finds the index of `item` in `displayed_collection` by `library_id` (`findSelectedItemNewIndex:`).
    pub fn find_selected_item_new_index(&self, item: &MediaLibraryItem) -> Option<usize> {
        self.index_for_media_library_item_with_id(item.library_id)
    }

    /// Finds the index of the item matching `item_id` (`indexForMediaLibraryItemWithId:`).
    pub fn index_for_media_library_item_with_id(&self, item_id: i64) -> Option<usize> {
        self.displayed_collection
            .iter()
            .position(|item| item.library_id == item_id)
    }

    /// Resets the collection view flow layout, runs `operation`, and reapplies existing table sort.
    pub fn reset_layouts_for_operation<F>(&mut self, operation: F)
    where
        F: FnOnce(&mut Self),
    {
        if let Some(cv) = self.collection_view.as_mut() {
            cv.reset_layout();
        }
        operation(self);
        self.setup_existing_sort_for_songs_table_view();
    }

    /// Reloads `displayed_collection` from `library_model`, preserving list selection when possible.
    pub fn reload_data(&mut self) {
        self.displayed_collection_updating = true;

        let selected_list_mode_item_id = self
            .collection_selection_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row())
            .and_then(|row| self.displayed_collection.get(row))
            .map(|item| item.library_id);

        self.displayed_collection = self.collection_to_display();

        if self.display_all_artists_genres_table_entry() {
            let group = match self.current_parent_type {
                VlcMediaLibraryParentGroupType::Genre => {
                    Some(MediaLibraryItem::all_audio_groups("All genres"))
                }
                VlcMediaLibraryParentGroupType::Artist => {
                    Some(MediaLibraryItem::all_audio_groups("All artists"))
                }
                _ => None,
            };

            if let Some(group_item) = group {
                self.displayed_collection.insert(0, group_item);
            }
        }

        self.displayed_collection_updating = false;

        self.reset_layouts_for_operation(|ds| {
            if let Some(cv) = ds.collection_view.as_mut() {
                if cv.is_self_data_source {
                    cv.reload_data();
                }
            }
            if let Some(tv) = ds.collection_selection_table_view.as_mut() {
                if tv.is_self_data_source {
                    tv.reload_data();
                }
            }
            if let Some(tv) = ds.songs_table_view.as_mut() {
                if tv.is_self_data_source {
                    tv.reload_data();
                }
            }
        });

        if let Some(item_id) = selected_list_mode_item_id {
            if let Some(new_index) = self.index_for_media_library_item_with_id(item_id) {
                self.select_row_indices_for_collection_selection_table_view(&[new_index]);
            }
        }

        let should_auto_select_first = self.is_search_active()
            && matches!(
                self.current_parent_type,
                VlcMediaLibraryParentGroupType::Artist
                    | VlcMediaLibraryParentGroupType::Album
                    | VlcMediaLibraryParentGroupType::Genre
            )
            && !self.displayed_collection.is_empty()
            && self
                .collection_selection_table_view
                .as_ref()
                .is_some_and(|tv| tv.selected_row().is_none());

        if should_auto_select_first {
            self.select_row_indices_for_collection_selection_table_view(&[0]);
        }

        self.displayed_collection_changed_count += 1;
    }

    /// Replaces `item` in `displayed_collection` and reloads its collection item & songs table row.
    pub fn reload_data_for_media_library_item(&mut self, item: &MediaLibraryItem) {
        let Some(index) = self.index_for_media_library_item_with_id(item.library_id) else {
            return;
        };

        self.displayed_collection[index] = item.clone();
        let offset = self.collection_view_item_offset();

        if let Some(cv) = self.collection_view.as_mut() {
            if let Some(cv_item) = index.checked_sub(offset) {
                cv.reloaded_index_paths
                    .push(IndexPath::for_item_in_section(cv_item, 0));
            }
        }

        if let Some(tv) = self.songs_table_view.as_mut() {
            let col_indices: Vec<usize> = (0..tv.columns.len()).collect();
            tv.reloaded_cells.push((vec![index], col_indices));
        }
    }

    /// Removes `item` from `displayed_collection` and updates collection view & songs table view.
    pub fn delete_data_for_media_library_item(&mut self, item: &MediaLibraryItem) {
        let item_id = item.library_id;
        self.reset_layouts_for_operation(|ds| {
            let Some(index) = ds.index_for_media_library_item_with_id(item_id) else {
                return;
            };

            let offset = ds.collection_view_item_offset();
            ds.displayed_collection.remove(index);

            if let Some(cv) = ds.collection_view.as_mut() {
                if let Some(cv_item) = index.checked_sub(offset) {
                    cv.deleted_index_paths
                        .push(IndexPath::for_item_in_section(cv_item, 0));
                }
            }

            if let Some(tv) = ds.songs_table_view.as_mut() {
                tv.removed_rows_history.push(vec![index]);
            }
        });
    }

    /// Switches the active audio library segment and reloads displayed data (`setAudioLibrarySegment:`).
    pub fn set_audio_library_segment(&mut self, segment: VlcAudioLibrarySegment) {
        if segment == self.audio_library_segment {
            return;
        }

        self.displayed_collection_updating = true;
        self.audio_library_segment = segment;

        self.current_parent_type = match self.audio_library_segment {
            VlcAudioLibrarySegment::Artists => VlcMediaLibraryParentGroupType::Artist,
            VlcAudioLibrarySegment::Albums => VlcMediaLibraryParentGroupType::Album,
            VlcAudioLibrarySegment::Songs => VlcMediaLibraryParentGroupType::AudioLibrary,
            VlcAudioLibrarySegment::Recents => VlcMediaLibraryParentGroupType::RecentAudios,
            VlcAudioLibrarySegment::Genres => VlcMediaLibraryParentGroupType::Genre,
            VlcAudioLibrarySegment::Unknown => self.current_parent_type,
        };

        self.audio_group_data_source.represented_audio_group = None;

        if let Some(tv) = self.songs_table_view.as_mut() {
            tv.deselect_all();
        }
        if let Some(tv) = self.collection_selection_table_view.as_mut() {
            tv.deselect_all();
        }
        if let Some(cv) = self.collection_view.as_mut() {
            cv.deselect_all();
        }

        self.reload_data();
    }

    /// Returns `true` when `library_model.filter_string` is non-empty (`isSearchActive`).
    pub fn is_search_active(&self) -> bool {
        self.library_model
            .as_ref()
            .is_some_and(|m| !m.filter_string.is_empty())
    }

    /// Returns `true` when the leading "All artists" / "All genres" table row should be shown.
    pub fn display_all_artists_genres_table_entry(&self) -> bool {
        !self.is_search_active()
            && (self.current_parent_type == VlcMediaLibraryParentGroupType::Genre
                || self.current_parent_type == VlcMediaLibraryParentGroupType::Artist)
    }

    /// Returns the number of table rows (`numberOfRowsInTableView:`).
    pub fn number_of_rows_in_table_view(&self) -> usize {
        self.displayed_collection.len()
    }

    /// Finds the row index matching `library_item` (`rowForLibraryItem:`).
    pub fn row_for_library_item(&self, library_item: Option<&MediaLibraryItem>) -> Option<usize> {
        let item = library_item?;
        self.index_for_media_library_item_with_id(item.library_id)
    }

    /// Returns the library item at `row` (`libraryItemAtRow:forTableView:`).
    pub fn library_item_at_row(&self, row: usize) -> Option<&MediaLibraryItem> {
        self.displayed_collection.get(row)
    }

    /// Applies the current selection in `collection_selection_table_view` to `audio_group_data_source`
    /// and updates `last_header_update` (`applySelectionForTableView:`).
    pub fn apply_selection_for_collection_selection_table_view(&mut self) {
        let Some(tv) = self.collection_selection_table_view.as_ref() else {
            return;
        };

        let selected_row = tv.selected_row();
        if let Some(row) = selected_row {
            if row >= self.displayed_collection.len() {
                return;
            }
        }

        let should_clear_selection = self.current_parent_type
            == VlcMediaLibraryParentGroupType::AudioLibrary
            || self.current_parent_type == VlcMediaLibraryParentGroupType::RecentAudios
            || selected_row.is_none()
            || self.displayed_collection_updating;

        let selected_item = if should_clear_selection {
            None
        } else {
            selected_row.and_then(|row| self.displayed_collection.get(row).cloned())
        };

        self.audio_group_data_source.represented_audio_group = selected_item.clone();

        let mut represented_item = None;
        let mut fallback_title = None;
        let mut fallback_detail = None;

        if let Some(item) = selected_item {
            represented_item = Some(RepresentedItem::new(item.clone(), self.current_parent_type));
            fallback_detail = Some(item.primary_detail_string.clone());

            if self.display_all_artists_genres_table_entry() && selected_row == Some(0) {
                fallback_title = Some(
                    if self.current_parent_type == VlcMediaLibraryParentGroupType::Genre {
                        "All genres".to_string()
                    } else {
                        "All artists".to_string()
                    },
                );
            } else {
                fallback_title = Some(item.display_string);
            }
        }

        self.last_header_update = Some(GroupHeaderUpdate {
            represented_item,
            fallback_title,
            fallback_detail,
        });
    }

    /// Selects `indices` in `collection_selection_table_view`, scrolls, and applies selection.
    pub fn select_row_indices_for_collection_selection_table_view(&mut self, indices: &[usize]) {
        let Some(tv) = self.collection_selection_table_view.as_mut() else {
            return;
        };

        let first_index = indices.first().copied();
        if tv.selected_rows != indices {
            tv.select_row_indices(indices);
            if let Some(row) = first_index {
                tv.scroll_row_to_visible(row);
            }
        }

        if let Some(row) = first_index {
            if row >= self.displayed_collection.len() {
                return;
            }
        }

        self.apply_selection_for_collection_selection_table_view();
    }

    /// Handles sort descriptor changes on the songs table view (`tableView:sortDescriptorsDidChange:`).
    pub fn sort_descriptors_did_change(&mut self, new_descriptors: &[SortDescriptor]) {
        if let Some(tv) = self.songs_table_view.as_mut() {
            tv.sort_descriptors = new_descriptors.to_vec();
        }

        let first = new_descriptors.first();
        let sort_criteria = first
            .map(|d| Self::sort_descriptor_key_to_vlc_ml_sorting_criteria(&d.key))
            .unwrap_or(VlcMlSortingCriteria::Default);
        let descending = first.is_some_and(|d| !d.ascending);

        if let Some(model) = self.library_model.as_mut() {
            model.sort_by_criteria(sort_criteria, descending);
        }
        self.reload_data();
    }

    /// Builds a pasteboard entry for `row` (`tableView:pasteboardWriterForRow:`).
    pub fn pasteboard_writer_for_row(&self, row: usize) -> Option<PasteboardEntry> {
        let item = self.library_item_at_row(row)?;
        Some(PasteboardEntry {
            library_id: item.library_id,
            display_string: item.display_string.clone(),
            mrl: item.mrl.clone(),
        })
    }

    /// Plays the selected item from `collection_selection_table_view` (`collectionSelectionDoubleClickAction:`).
    pub fn collection_selection_double_click_action(&mut self) -> VlcResult<RepresentedItem> {
        let row = self
            .collection_selection_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row())
            .ok_or_else(|| VlcError::NotFound("No row selected in collection selection table".into()))?;
        let item = self
            .displayed_collection
            .get(row)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("Selected row out of bounds".into()))?;

        let represented = RepresentedItem::new(item, self.current_parent_type);
        self.played_items.push(represented.clone());
        Ok(represented)
    }

    /// Plays the selected song from `songs_table_view` (`songDoubleClickAction:`).
    pub fn song_double_click_action(&mut self) -> VlcResult<RepresentedItem> {
        if self.audio_library_segment != VlcAudioLibrarySegment::Songs {
            return Err(VlcError::InvalidArg(
                "Should not be possible to trigger this action from a non-song library view"
                    .into(),
            ));
        }

        let row = self
            .songs_table_view
            .as_ref()
            .and_then(|tv| tv.selected_row())
            .ok_or_else(|| VlcError::NotFound("No row selected in songs table".into()))?;
        let item = self
            .displayed_collection
            .get(row)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("Selected song row out of bounds".into()))?;

        let represented = RepresentedItem::new(item, self.current_parent_type);
        self.played_items.push(represented.clone());
        Ok(represented)
    }

    /// Returns `1` when the first item is the list-only `AllAudioGroups` entry, else `0`.
    pub fn collection_view_item_offset(&self) -> usize {
        match self.displayed_collection.first() {
            Some(first) if first.kind == AudioLibraryItemKind::AllAudioGroups => 1,
            _ => 0,
        }
    }

    /// Number of items in section `0` (`collectionView:numberOfItemsInSection:`).
    pub fn collection_view_number_of_items_in_section(&self, _section: usize) -> usize {
        self.displayed_collection_count()
    }

    /// Number of sections in the collection view (`numberOfSectionsInCollectionView:`).
    pub const fn number_of_sections_in_collection_view(&self) -> usize {
        1
    }

    /// Creates the `RepresentedItem` for a collection view item (`collectionView:itemForRepresentedObjectAtIndexPath:`).
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<RepresentedItem> {
        let actual_item = self.library_item_at_index_path(index_path)?;
        Some(RepresentedItem::new(
            actual_item.clone(),
            self.current_parent_type,
        ))
    }

    /// Creates supplementary detail view data if `kind` matches the media item detail view kind.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        kind: &str,
        index_path: IndexPath,
    ) -> Option<SupplementaryDetailViewData> {
        if kind != VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            return None;
        }

        let actual_item = self.library_item_at_index_path(index_path)?;
        let represented_item = RepresentedItem::new(actual_item.clone(), self.current_parent_type);
        let scroll_direction = self
            .collection_view
            .as_ref()
            .map(|cv| cv.scroll_direction)
            .unwrap_or_default();

        Some(SupplementaryDetailViewData {
            kind: kind.to_string(),
            identifier: VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
                .to_string(),
            represented_item,
            selected_item_index_path: index_path,
            layout_scroll_direction: scroll_direction,
        })
    }

    /// Resolves the library item for a collection view `IndexPath` (`libraryItemAtIndexPath:forCollectionView:`).
    pub fn library_item_at_index_path(&self, index_path: IndexPath) -> Option<&MediaLibraryItem> {
        if index_path.item >= self.displayed_collection_count() {
            return None;
        }

        let offset = self.collection_view_item_offset();
        self.displayed_collection.get(index_path.item + offset)
    }

    /// Computes the collection view `IndexPath` for `library_item` (`indexPathForLibraryItem:`).
    pub fn index_path_for_library_item(
        &self,
        library_item: Option<&MediaLibraryItem>,
    ) -> Option<IndexPath> {
        let row = self.row_for_library_item(library_item)?;
        let offset = self.collection_view_item_offset();
        if row < offset {
            return None;
        }
        Some(IndexPath::for_item_in_section(row - offset, 0))
    }

    /// Resolves `RepresentedItem` instances for a set of index paths (`representedItemsAtIndexPaths:forCollectionView:`).
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &[IndexPath],
    ) -> Vec<RepresentedItem> {
        let mut represented_items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if let Some(library_item) = self.library_item_at_index_path(index_path) {
                represented_items.push(RepresentedItem::new(
                    library_item.clone(),
                    self.current_parent_type,
                ));
            }
        }
        represented_items
    }

    /// Returns the supplementary detail view kind for the active segment (`supplementaryDetailViewKind`).
    pub const fn supplementary_detail_view_kind(&self) -> Option<&'static str> {
        match self.audio_library_segment {
            VlcAudioLibrarySegment::Artists
            | VlcAudioLibrarySegment::Genres
            | VlcAudioLibrarySegment::Albums => None,
            VlcAudioLibrarySegment::Songs
            | VlcAudioLibrarySegment::Recents
            | VlcAudioLibrarySegment::Unknown => {
                Some(VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_songs_columns() -> Vec<TableColumnState> {
        vec![
            TableColumnState::new(
                VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER,
                "",
            ),
            TableColumnState::new(VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER, "Title"),
            TableColumnState::new(
                VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER,
                "Duration",
            ),
            TableColumnState::new(
                VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER,
                "Artist",
            ),
            TableColumnState::new(VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER, "Album"),
            TableColumnState::new(VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER, "Genre"),
            TableColumnState::new(
                VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER,
                "Play Count",
            ),
            TableColumnState::new(VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER, "Year"),
        ]
    }

    fn sample_model() -> AudioLibraryModel {
        AudioLibraryModel {
            filter_string: String::new(),
            audio_media: vec![
                MediaLibraryItem::new(101, AudioLibraryItemKind::MediaItem, "Track One", "Artist A")
                    .with_mrl("file:///music/one.flac")
                    .with_duration(vlc_tick_from_sec(180)),
                MediaLibraryItem::new(102, AudioLibraryItemKind::MediaItem, "Track Two", "Artist B")
                    .with_mrl("file:///music/two.flac")
                    .with_duration(vlc_tick_from_sec(210)),
            ],
            recent_audio_media: vec![MediaLibraryItem::new(
                102,
                AudioLibraryItemKind::MediaItem,
                "Track Two",
                "Artist B",
            )],
            albums: vec![MediaLibraryItem::new(
                201,
                AudioLibraryItemKind::Album,
                "Album One",
                "Artist A",
            )],
            artists: vec![
                MediaLibraryItem::new(301, AudioLibraryItemKind::Artist, "Artist A", "2 songs"),
                MediaLibraryItem::new(302, AudioLibraryItemKind::Artist, "Artist B", "1 song"),
            ],
            genres: vec![MediaLibraryItem::new(
                401,
                AudioLibraryItemKind::Genre,
                "Electronic",
                "3 songs",
            )],
            last_sorting_criteria: VlcMlSortingCriteria::Default,
            descending_library_sorting: false,
        }
    }

    #[test]
    fn sort_descriptor_key_mapping_and_column_prototypes() {
        let pairs = [
            (VlcMlSortingCriteria::Default, VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::Duration, VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::Artist, VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::Album, VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::PlayCount, VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::ReleaseDate, VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY),
            (VlcMlSortingCriteria::Rating, VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY),
        ];

        for (criteria, key) in pairs {
            assert_eq!(
                VlcLibraryAudioDataSource::sort_descriptor_key_from_vlc_ml_sorting_criteria(criteria),
                key
            );
            assert_eq!(
                VlcLibraryAudioDataSource::sort_descriptor_key_to_vlc_ml_sorting_criteria(key),
                criteria
            );
        }

        assert_eq!(
            VlcLibraryAudioDataSource::sort_descriptor_key_to_vlc_ml_sorting_criteria("unknown"),
            VlcMlSortingCriteria::Default
        );

        assert_eq!(
            VlcLibraryAudioDataSource::sort_descriptor_prototype_for_songs_table_view_column_identifier(
                VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER
            ),
            Some(SortDescriptor::new(
                VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY,
                true
            ))
        );
        assert_eq!(
            VlcLibraryAudioDataSource::sort_descriptor_prototype_for_songs_table_view_column_identifier(
                VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER
            ),
            None
        );
    }

    #[test]
    fn all_artists_and_genres_offset_and_search_auto_selection() {
        let mut ds = VlcLibraryAudioDataSource::new();
        ds.library_model = Some(sample_model());
        ds.set_collection_view(Some(CollectionViewState::attached()));
        ds.set_collection_selection_table_view(Some(CollectionSelectionTableViewState::attached()));
        ds.setup();

        ds.set_audio_library_segment(VlcAudioLibrarySegment::Artists);
        assert_eq!(ds.current_parent_type, VlcMediaLibraryParentGroupType::Artist);
        assert_eq!(ds.supplementary_detail_view_kind(), None);
        assert_eq!(ds.number_of_rows_in_table_view(), 3);
        assert_eq!(ds.collection_view_item_offset(), 1);
        assert_eq!(ds.displayed_collection_count(), 2);
        assert_eq!(
            ds.library_item_at_row(0).map(|i| i.display_string.as_str()),
            Some("All artists")
        );
        assert_eq!(
            ds.library_item_at_index_path(IndexPath::for_item_in_section(0, 0))
                .map(|i| i.library_id),
            Some(301)
        );
        let all_row = ds.displayed_collection[0].clone();
        assert_eq!(ds.index_path_for_library_item(Some(&all_row)), None);
        let artist_b = ds.displayed_collection[2].clone();
        assert_eq!(
            ds.index_path_for_library_item(Some(&artist_b)),
            Some(IndexPath::for_item_in_section(1, 0))
        );

        // Selecting row 0 applies "All artists" fallback title to header delegate.
        ds.select_row_indices_for_collection_selection_table_view(&[0]);
        assert_eq!(
            ds.last_header_update
                .as_ref()
                .and_then(|h| h.fallback_title.as_deref()),
            Some("All artists")
        );

        // Activating search suppresses the "All artists" entry and auto-selects row 0.
        ds.library_model.as_mut().unwrap().filter_string = "Art".to_string();
        if let Some(tv) = ds.collection_selection_table_view.as_mut() {
            tv.deselect_all();
        }
        ds.reload_data();
        assert_eq!(ds.collection_view_item_offset(), 0);
        assert_eq!(ds.number_of_rows_in_table_view(), 2);
        assert_eq!(
            ds.collection_selection_table_view
                .as_ref()
                .and_then(|tv| tv.selected_row()),
            Some(0)
        );
    }

    #[test]
    fn column_visibility_menu_and_mandatory_column_guards() {
        let mut ds = VlcLibraryAudioDataSource::new();
        ds.hidden_columns_preference = vec![
            VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER.to_string(),
            VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER.to_string(),
        ];
        ds.set_songs_table_view(Some(SongsTableViewState::with_columns(
            sample_songs_columns(),
        )));

        let tv = ds.songs_table_view.as_ref().unwrap();
        assert_eq!(tv.autosave_name, VLC_LIBRARY_SONGS_TABLE_VIEW_AUTOSAVE_NAME);
        assert!(tv.autosave_table_columns);
        // SongPlaying is excluded from header menu, Title is always visible & disabled in menu.
        assert_eq!(tv.header_menu.len(), 7);
        assert!(!tv.columns[1].hidden);
        assert!(tv.columns[5].hidden);

        // Attempt to hide Title column must be ignored.
        ds.toggle_songs_table_column_visibility(VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER);
        assert!(!ds.songs_table_view.as_ref().unwrap().columns[1].hidden);

        // Toggle Year column hidden and verify persisted preferences.
        ds.toggle_songs_table_column_visibility(VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER);
        assert!(ds.songs_table_view.as_ref().unwrap().columns[7].hidden);
        assert_eq!(
            ds.hidden_columns_preference,
            vec![
                VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER.to_string(),
                VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER.to_string(),
            ]
        );
    }

    #[test]
    fn notifications_update_delete_and_scroll_playing_song() {
        let mut ds = VlcLibraryAudioDataSource::new();
        ds.library_model = Some(sample_model());
        ds.set_collection_view(Some(CollectionViewState::attached()));
        ds.set_songs_table_view(Some(SongsTableViewState::with_columns(
            sample_songs_columns(),
        )));
        ds.setup();
        assert_eq!(ds.subscribed_notifications.len(), 14);
        assert!(ds.audio_group_data_source.connected);

        ds.set_audio_library_segment(VlcAudioLibrarySegment::Songs);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            Some(VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND)
        );
        assert_eq!(ds.collection_to_display_count().unwrap(), 2);

        // Scroll to currently playing song by MRL.
        ds.handle_notification(
            AudioNotification::CurrentMediaItemChanged,
            None,
            Some("file:///music/two.flac"),
        )
        .unwrap();
        assert_eq!(
            ds.songs_table_view
                .as_ref()
                .and_then(|tv| tv.visible_row_scrolled_to),
            Some(1)
        );

        // Mismatched group notification (ArtistUpdated while on Songs) must be ignored.
        let unrelated_artist =
            MediaLibraryItem::new(301, AudioLibraryItemKind::Artist, "Changed Artist", "0 songs");
        ds.handle_notification(AudioNotification::ArtistUpdated, Some(unrelated_artist), None)
            .unwrap();
        assert_eq!(ds.displayed_collection.len(), 2);

        // Update and delete Track One.
        let updated_song =
            MediaLibraryItem::new(101, AudioLibraryItemKind::MediaItem, "Track One (Remaster)", "Artist A");
        ds.handle_notification(AudioNotification::AudioMediaItemUpdated, Some(updated_song.clone()), None)
            .unwrap();
        assert_eq!(
            ds.displayed_collection[0].display_string,
            "Track One (Remaster)"
        );

        ds.handle_notification(AudioNotification::AudioMediaItemDeleted, Some(updated_song), None)
            .unwrap();
        assert_eq!(ds.displayed_collection.len(), 1);
        assert_eq!(ds.displayed_collection[0].library_id, 102);

        ds.disconnect();
        assert!(ds.subscribed_notifications.is_empty());
        assert!(!ds.audio_group_data_source.connected);
    }

    #[test]
    fn double_click_playback_and_sort_change() {
        let mut ds = VlcLibraryAudioDataSource::new();
        ds.library_model = Some(sample_model());
        ds.set_songs_table_view(Some(SongsTableViewState::with_columns(
            sample_songs_columns(),
        )));
        ds.set_audio_library_segment(VlcAudioLibrarySegment::Albums);
        assert!(ds.song_double_click_action().is_err());

        ds.set_audio_library_segment(VlcAudioLibrarySegment::Songs);
        ds.songs_table_view.as_mut().unwrap().selected_rows = vec![0];
        let played = ds.song_double_click_action().unwrap();
        assert_eq!(played.item.library_id, 101);
        assert_eq!(ds.played_items.len(), 1);

        ds.sort_descriptors_did_change(&[SortDescriptor::new(
            VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY,
            false,
        )]);
        let model = ds.library_model.as_ref().unwrap();
        assert_eq!(model.last_sorting_criteria, VlcMlSortingCriteria::ReleaseDate);
        assert!(model.descending_library_sorting);
    }
}
