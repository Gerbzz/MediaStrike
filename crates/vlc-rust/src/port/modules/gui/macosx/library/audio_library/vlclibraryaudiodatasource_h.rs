//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioDataSource.h`
//! (with faithful state-machine and descriptor semantics from the companion `.m`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/audio-library/VLCLibraryAudioDataSource.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne `<fkuehne # videolan -dot- org>`
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`; project-wide `LGPL-2.1-or-later` / `GPL-2.0-or-later`).

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::fmt;

use crate::prelude::*;

/// Column identifier for the currently-playing indicator column in the songs table view
/// (`VLCLibrarySongsTableViewSongPlayingColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewSongPlayingColumnIdentifier";
/// Column identifier for the song title column (`VLCLibrarySongsTableViewTitleColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewTitleColumnIdentifier";
/// Column identifier for the song duration column (`VLCLibrarySongsTableViewDurationColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewDurationColumnIdentifier";
/// Column identifier for the artist column (`VLCLibrarySongsTableViewArtistColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewArtistColumnIdentifier";
/// Column identifier for the album column (`VLCLibrarySongsTableViewAlbumColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewAlbumColumnIdentifier";
/// Column identifier for the genre column (`VLCLibrarySongsTableViewGenreColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewGenreColumnIdentifier";
/// Column identifier for the play count column (`VLCLibrarySongsTableViewPlayCountColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewPlayCountColumnIdentifier";
/// Column identifier for the release year column (`VLCLibrarySongsTableViewYearColumnIdentifier`).
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER: &str =
    "VLCLibrarySongsTableViewYearColumnIdentifier";

/// All declared songs table view column identifiers in declaration order.
pub const VLC_LIBRARY_SONGS_TABLE_VIEW_COLUMN_IDENTIFIERS: [&str; 8] = [
    VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_GENRE_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER,
    VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER,
];

/// Sort descriptor key for title (`VLCLibraryTitleSortDescriptorKey`).
pub const VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryTitleSortDescriptorKey";
/// Sort descriptor key for duration (`VLCLibraryDurationSortDescriptorKey`).
pub const VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryDurationSortDescriptorKey";
/// Sort descriptor key for artist (`VLCLibraryArtistSortDescriptorKey`).
pub const VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryArtistSortDescriptorKey";
/// Sort descriptor key for album (`VLCLibraryAlbumSortDescriptorKey`).
pub const VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryAlbumSortDescriptorKey";
/// Sort descriptor key for play count (`VLCLibraryPlayCountSortDescriptorKey`).
pub const VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryPlayCountSortDescriptorKey";
/// Sort descriptor key for release year (`VLCLibraryYearSortDescriptorKey`).
pub const VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryYearSortDescriptorKey";
/// Sort descriptor key for rating (`VLCLibraryRatingSortDescriptorKey`).
pub const VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY: &str = "VLCLibraryRatingSortDescriptorKey";

/// All declared sort descriptor keys in declaration order.
pub const VLC_LIBRARY_SORT_DESCRIPTOR_KEYS: [&str; 7] = [
    VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY,
    VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY,
];

/// Notification name posted when `displayedCollection` changes
/// (`VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification";

/// Default collection view item identifier used by `VLCLibraryCollectionViewItem`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Supplementary detail view kind/identifier registered in `setupCollectionView:`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Sentinel index mirroring Objective-C `NSNotFound` when signed (`-1`).
pub const VLC_AUDIO_ROW_NOT_FOUND: isize = -1;

/// Pure-Rust port of `typedef NS_ENUM(NSInteger, VLCAudioLibrarySegment)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(isize)]
pub enum VlcAudioLibrarySegment {
    /// `VLCAudioLibraryUnknownSegment = -1`
    #[default]
    Unknown = -1,
    /// `VLCAudioLibraryArtistsSegment = 0`
    Artists = 0,
    /// `VLCAudioLibraryAlbumsSegment = 1`
    Albums = 1,
    /// `VLCAudioLibrarySongsSegment = 2`
    Songs = 2,
    /// `VLCAudioLibraryGenresSegment = 3`
    Genres = 3,
    /// `VLCAudioLibraryRecentsSegment = 4`
    Recents = 4,
}

impl VlcAudioLibrarySegment {
    /// Converts a raw `isize` (`NSInteger`) into a [`VlcAudioLibrarySegment`].
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            -1 => Some(Self::Unknown),
            0 => Some(Self::Artists),
            1 => Some(Self::Albums),
            2 => Some(Self::Songs),
            3 => Some(Self::Genres),
            4 => Some(Self::Recents),
            _ => None,
        }
    }

    /// Maps the segment to the corresponding [`VlcMediaLibraryParentGroupType`].
    pub const fn to_parent_group_type(self) -> VlcMediaLibraryParentGroupType {
        match self {
            Self::Unknown => VlcMediaLibraryParentGroupType::Unknown,
            Self::Artists => VlcMediaLibraryParentGroupType::Artist,
            Self::Albums => VlcMediaLibraryParentGroupType::Album,
            Self::Songs => VlcMediaLibraryParentGroupType::AudioLibrary,
            Self::Genres => VlcMediaLibraryParentGroupType::Genre,
            Self::Recents => VlcMediaLibraryParentGroupType::RecentAudios,
        }
    }

    /// Canonical upstream enum symbol name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "VLCAudioLibraryUnknownSegment",
            Self::Artists => "VLCAudioLibraryArtistsSegment",
            Self::Albums => "VLCAudioLibraryAlbumsSegment",
            Self::Songs => "VLCAudioLibrarySongsSegment",
            Self::Genres => "VLCAudioLibraryGenresSegment",
            Self::Recents => "VLCAudioLibraryRecentsSegment",
        }
    }
}

impl fmt::Display for VlcAudioLibrarySegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Parent group classification mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Genre = 4,
    AudioLibrary = 8,
    RecentAudios = 9,
}

/// Media library sorting criteria mirroring `vlc_ml_sorting_criteria_t`.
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

impl VlcMlSortingCriteria {
    /// Maps a `vlc_ml_sorting_criteria_t` value to its `VLCLibrary*SortDescriptorKey`.
    pub const fn to_sort_descriptor_key(self) -> &'static str {
        match self {
            Self::Default => VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY,
            Self::Duration => VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY,
            Self::Artist => VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY,
            Self::Album => VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY,
            Self::PlayCount => VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY,
            Self::ReleaseDate => VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY,
            Self::Rating => VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY,
        }
    }

    /// Maps a `VLCLibrary*SortDescriptorKey` string back to [`VlcMlSortingCriteria`].
    pub fn from_sort_descriptor_key(key: &str) -> Self {
        match key {
            VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY => Self::Default,
            VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY => Self::Duration,
            VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY => Self::Artist,
            VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY => Self::Album,
            VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY => Self::PlayCount,
            VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY => Self::ReleaseDate,
            VLC_LIBRARY_RATING_SORT_DESCRIPTOR_KEY => Self::Rating,
            _ => Self::Default,
        }
    }
}

/// Pure-Rust representation of an `NSSortDescriptor`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcSortDescriptor {
    pub key: String,
    pub ascending: bool,
}

impl VlcSortDescriptor {
    /// Creates a new sort descriptor with `key` and sort direction.
    pub fn new(key: impl Into<String>, ascending: bool) -> Self {
        Self {
            key: key.into(),
            ascending,
        }
    }
}

/// Returns the prototype [`VlcSortDescriptor`] for a songs table column identifier,
/// matching `sortDescriptorPrototypeForSongsTableViewColumnIdentifier:`.
pub fn sort_descriptor_prototype_for_column_identifier(
    column_identifier: &str,
) -> Option<VlcSortDescriptor> {
    let key = match column_identifier {
        VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY
        }
        VLC_LIBRARY_SONGS_TABLE_VIEW_DURATION_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_DURATION_SORT_DESCRIPTOR_KEY
        }
        VLC_LIBRARY_SONGS_TABLE_VIEW_ARTIST_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_ARTIST_SORT_DESCRIPTOR_KEY
        }
        VLC_LIBRARY_SONGS_TABLE_VIEW_ALBUM_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_ALBUM_SORT_DESCRIPTOR_KEY
        }
        VLC_LIBRARY_SONGS_TABLE_VIEW_PLAY_COUNT_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_PLAY_COUNT_SORT_DESCRIPTOR_KEY
        }
        VLC_LIBRARY_SONGS_TABLE_VIEW_YEAR_COLUMN_IDENTIFIER => {
            VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY
        }
        _ => return None,
    };
    Some(VlcSortDescriptor::new(key, true))
}

/// Kind of item contained in [`VlcLibraryAudioDataSource`]'s displayed collection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAudioLibraryItemKind {
    #[default]
    AudioMedia,
    Artist,
    Album,
    Genre,
    /// Synthetic "All artists" / "All genres" header entry (`VLCLibraryAllAudioGroupsMediaLibraryItem`).
    AllAudioGroups,
}

/// Pure-Rust representation of `@class VLCMediaLibraryAlbum` forward-declared in
/// `VLCLibraryAudioDataSource.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub album_id: i64,
    pub title: String,
    pub artist_name: String,
    pub release_year: u32,
    pub number_of_tracks: usize,
    pub duration: VlcTick,
}

impl VlcMediaLibraryAlbum {
    /// Creates a new album metadata record.
    pub fn new(album_id: i64, title: impl Into<String>, artist_name: impl Into<String>) -> Self {
        Self {
            album_id,
            title: title.into(),
            artist_name: artist_name.into(),
            release_year: 0,
            number_of_tracks: 0,
            duration: VLC_TICK_INVALID,
        }
    }
}

/// Self-contained audio library item mirroring `id<VLCMediaLibraryItemProtocol>`
/// and `id<VLCMediaLibraryAudioGroupProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub year: u32,
    pub rating: u8,
    pub kind: VlcAudioLibraryItemKind,
    pub meta: VlcMeta,
}

impl Default for VlcAudioLibraryItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            artist: String::new(),
            album: String::new(),
            genre: String::new(),
            duration: VLC_TICK_INVALID,
            play_count: 0,
            year: 0,
            rating: 0,
            kind: VlcAudioLibraryItemKind::AudioMedia,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcAudioLibraryItem {
    /// Creates a new audio library item with the given ID, title, and kind.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        kind: VlcAudioLibraryItemKind,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            kind,
            ..Self::default()
        }
    }

    /// Formats `self.duration` (`VlcTick`) as `MM:SS` or `HH:MM:SS`.
    pub fn formatted_duration(&self) -> String {
        if self.duration <= VLC_TICK_INVALID {
            return String::from("00:00");
        }
        let total_secs = sec_from_vlc_tick(self.duration).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        if hours > 0 {
            format!("{hours:02}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }
}

/// Pure-Rust representation of `@class VLCLibraryRepresentedItem` forward-declared in
/// `VLCLibraryAudioDataSource.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcAudioLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `initWithItem:parentType:`.
    pub fn new(item: VlcAudioLibraryItem, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of `@class VLCLibraryModel` forward-declared in
/// `VLCLibraryAudioDataSource.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryModel {
    pub audio_media: Vec<VlcAudioLibraryItem>,
    pub recent_audio_media: Vec<VlcAudioLibraryItem>,
    pub albums: Vec<VlcAudioLibraryItem>,
    pub artists: Vec<VlcAudioLibraryItem>,
    pub genres: Vec<VlcAudioLibraryItem>,
    pub filter_string: String,
    pub sorting_criteria: VlcMlSortingCriteria,
    pub descending_sorting: bool,
}

impl VlcLibraryModel {
    /// Returns the number of audio media items (`numberOfAudioMedia`).
    pub fn number_of_audio_media(&self) -> usize {
        self.audio_media.len()
    }

    /// Returns the number of recent audio media items (`numberOfRecentAudioMedia`).
    pub fn number_of_recent_audio_media(&self) -> usize {
        self.recent_audio_media.len()
    }

    /// Returns the number of albums (`numberOfAlbums`).
    pub fn number_of_albums(&self) -> usize {
        self.albums.len()
    }

    /// Returns the number of artists (`numberOfArtists`).
    pub fn number_of_artists(&self) -> usize {
        self.artists.len()
    }

    /// Returns the number of genres (`numberOfGenres`).
    pub fn number_of_genres(&self) -> usize {
        self.genres.len()
    }
}

/// Pure-Rust representation of `@class VLCLibraryAudioGroupDataSource` forward-declared in
/// `VLCLibraryAudioDataSource.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryAudioGroupDataSource {
    pub represented_audio_group: Option<VlcAudioLibraryItem>,
    pub connected: bool,
}

impl VlcLibraryAudioGroupDataSource {
    /// Connects the audio group data source.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Disconnects the audio group data source.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Lightweight AppKit `NSTableView` state mirror for pure-Rust table view bindings.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTableView {
    pub identifier: String,
    pub selected_rows: BTreeSet<usize>,
    pub sort_descriptors: Vec<VlcSortDescriptor>,
    pub hidden_columns: BTreeSet<String>,
    pub autosave_name: Option<String>,
    pub autosave_table_columns: bool,
    pub reload_count: usize,
    pub last_scrolled_row: Option<usize>,
}

impl VlcTableView {
    /// Creates a new table view handle with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ..Self::default()
        }
    }

    /// Returns the first selected row, or `None` when empty (mirrors `NSTableView.selectedRow`).
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_rows.iter().next().copied()
    }

    /// Clears the current selection (mirrors `deselectAll:`).
    pub fn deselect_all(&mut self) {
        self.selected_rows.clear();
    }

    /// Replaces the selected row indices and scrolls to the first index if present.
    pub fn select_row_indices(&mut self, indices: &BTreeSet<usize>) {
        if &self.selected_rows != indices {
            self.selected_rows = indices.clone();
            self.last_scrolled_row = indices.iter().next().copied();
        }
    }

    /// Records a table reload (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Lightweight AppKit `NSCollectionView` state mirror for pure-Rust collection bindings.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcCollectionView {
    pub identifier: String,
    pub registered_item_identifiers: BTreeSet<String>,
    pub registered_supplementary_views: Vec<(String, String)>,
    pub selection_index_paths: BTreeSet<usize>,
    pub reload_count: usize,
}

impl VlcCollectionView {
    /// Creates a new collection view handle with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ..Self::default()
        }
    }

    /// Clears selected items (mirrors `deselectAll:`).
    pub fn deselect_all(&mut self) {
        self.selection_index_paths.clear();
    }

    /// Records a collection reload (`reloadData`).
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Pure-Rust port of `@protocol VLCLibraryGroupHeaderDelegate` referenced by
/// `VLCLibraryAudioDataSource.headerDelegate`.
pub trait VlcLibraryGroupHeaderDelegate {
    /// Mirrors `updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:`.
    fn update_header_for_table_view(
        &mut self,
        table_view: &VlcTableView,
        represented_item: Option<&VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    );
}

/// Pure-Rust protocol mirror of `VLCLibraryTableViewDataSource` conformance.
pub trait VlcLibraryTableViewDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
    fn number_of_rows_in_table_view(&self, table_view: &VlcTableView) -> usize;
    fn row_for_library_item(&self, library_item: &VlcAudioLibraryItem) -> Option<usize>;
    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableView>,
    ) -> Option<&VlcAudioLibraryItem>;
}

/// Pure-Rust protocol mirror of `VLCLibraryCollectionViewDataSource` conformance.
pub trait VlcLibraryCollectionViewDataSource {
    fn number_of_sections_in_collection_view(&self, collection_view: &VlcCollectionView) -> usize;
    fn number_of_items_in_section(
        &self,
        collection_view: &VlcCollectionView,
        section: usize,
    ) -> usize;
    fn library_item_at_index(
        &self,
        index: usize,
        collection_view: &VlcCollectionView,
    ) -> Option<&VlcAudioLibraryItem>;
    fn index_for_library_item(&self, library_item: &VlcAudioLibraryItem) -> Option<usize>;
}

/// Snapshot of the last header update dispatched to a [`VlcLibraryGroupHeaderDelegate`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HeaderUpdateEvent {
    pub table_view_identifier: String,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
}

/// Default recording implementation of [`VlcLibraryGroupHeaderDelegate`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingHeaderDelegate {
    pub updates: Vec<HeaderUpdateEvent>,
}

impl VlcLibraryGroupHeaderDelegate for RecordingHeaderDelegate {
    fn update_header_for_table_view(
        &mut self,
        table_view: &VlcTableView,
        represented_item: Option<&VlcLibraryRepresentedItem>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.updates.push(HeaderUpdateEvent {
            table_view_identifier: table_view.identifier.clone(),
            represented_item: represented_item.cloned(),
            fallback_title: fallback_title.map(str::to_owned),
            fallback_detail: fallback_detail.map(str::to_owned),
        });
    }
}

/// Pure-Rust port of `@interface VLCLibraryAudioDataSource` from
/// `modules/gui/macosx/library/audio-library/VLCLibraryAudioDataSource.h`.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryAudioDataSource {
    /// `@property (readwrite, weak) VLCLibraryModel *libraryModel;`
    pub library_model: Option<VlcLibraryModel>,
    /// `@property (readwrite, weak, nonatomic) NSTableView *collectionSelectionTableView;`
    pub collection_selection_table_view: Option<VlcTableView>,
    /// `@property (readwrite, weak, nonatomic) NSTableView *songsTableView;`
    pub songs_table_view: Option<VlcTableView>,
    /// `@property (readwrite, weak, nonatomic) NSCollectionView *collectionView;`
    pub collection_view: Option<VlcCollectionView>,
    /// `@property (readwrite, copy, nonatomic) NSUserInterfaceItemIdentifier collectionViewItemIdentifier;`
    pub collection_view_item_identifier: String,
    /// `@property (readwrite, weak, nullable) id<VLCLibraryGroupHeaderDelegate> headerDelegate;`
    pub header_delegate: Option<RecordingHeaderDelegate>,
    /// `@property (nonatomic, readwrite, assign) VLCAudioLibrarySegment audioLibrarySegment;`
    audio_library_segment: VlcAudioLibrarySegment,
    /// `@property (readwrite, strong) VLCLibraryAudioGroupDataSource *audioGroupDataSource;`
    pub audio_group_data_source: VlcLibraryAudioGroupDataSource,

    current_parent_type: VlcMediaLibraryParentGroupType,
    displayed_collection: Vec<VlcAudioLibraryItem>,
    displayed_collection_updating: bool,
    connected: bool,
    displayed_collection_changed_notifications: usize,
}

impl VlcLibraryAudioDataSource {
    /// Creates a new [`VlcLibraryAudioDataSource`] initialized with upstream defaults
    /// (`displayedCollectionUpdating = NO`, `collectionViewItemIdentifier = VLCLibraryCollectionViewItemIdentifier`).
    pub fn new() -> Self {
        Self {
            collection_view_item_identifier: String::from(
                VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            ),
            audio_library_segment: VlcAudioLibrarySegment::Unknown,
            current_parent_type: VlcMediaLibraryParentGroupType::Unknown,
            displayed_collection_updating: false,
            ..Self::default()
        }
    }

    /// Mirrors `+ (void)setupCollectionView:(NSCollectionView *)collectionView;`.
    ///
    /// Registers the default collection view item identifier and the media item
    /// supplementary detail view kind/identifier.
    pub fn setup_collection_view(collection_view: &mut VlcCollectionView) {
        collection_view
            .registered_item_identifiers
            .insert(String::from(VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER));
        let supplementary = (
            String::from(VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND),
            String::from(
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
            ),
        );
        if !collection_view
            .registered_supplementary_views
            .contains(&supplementary)
        {
            collection_view
                .registered_supplementary_views
                .push(supplementary);
        }
    }

    /// Mirrors `- (void)setup;`.
    ///
    /// Resets `audioLibrarySegment` to `VLCAudioLibraryUnknownSegment`, connects the
    /// data source and its `audioGroupDataSource`, and triggers an initial `reload_data`.
    pub fn setup(&mut self) {
        self.audio_library_segment = VlcAudioLibrarySegment::Unknown;
        self.current_parent_type = VlcMediaLibraryParentGroupType::Unknown;
        self.connected = true;
        self.audio_group_data_source.connect();
        self.reload_data();
    }

    /// Disconnects the data source and its nested `audioGroupDataSource`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.audio_group_data_source.disconnect();
    }

    /// Returns whether the data source is currently connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Attaches a collection view and configures it via [`Self::setup_collection_view`].
    pub fn set_collection_view(&mut self, mut collection_view: VlcCollectionView) {
        Self::setup_collection_view(&mut collection_view);
        self.collection_view = Some(collection_view);
    }

    /// Returns the currently active audio library segment.
    pub fn audio_library_segment(&self) -> VlcAudioLibrarySegment {
        self.audio_library_segment
    }

    /// Sets `audioLibrarySegment`, updates `currentParentType`, clears group selection
    /// and view selections, and reloads displayed data (`- (void)setAudioLibrarySegment:`).
    pub fn set_audio_library_segment(&mut self, segment: VlcAudioLibrarySegment) {
        if segment == self.audio_library_segment {
            return;
        }

        self.displayed_collection_updating = true;
        self.audio_library_segment = segment;
        self.current_parent_type = segment.to_parent_group_type();
        self.audio_group_data_source.represented_audio_group = None;

        if let Some(songs_table) = &mut self.songs_table_view {
            songs_table.deselect_all();
        }
        if let Some(selection_table) = &mut self.collection_selection_table_view {
            selection_table.deselect_all();
        }
        if let Some(collection_view) = &mut self.collection_view {
            collection_view.deselect_all();
        }

        self.reload_data();
    }

    /// Returns whether a search filter is currently active in `library_model`.
    pub fn is_search_active(&self) -> bool {
        self.library_model
            .as_ref()
            .is_some_and(|model| !model.filter_string.is_empty())
    }

    /// Returns whether the synthetic "All artists" / "All genres" list row is shown.
    pub fn display_all_artists_genres_table_entry(&self) -> bool {
        !self.is_search_active()
            && matches!(
                self.current_parent_type,
                VlcMediaLibraryParentGroupType::Genre | VlcMediaLibraryParentGroupType::Artist
            )
    }

    /// Offset between table rows and collection view items caused by the leading
    /// "All artists" / "All genres" row.
    pub fn collection_view_item_offset(&self) -> usize {
        if self
            .displayed_collection
            .first()
            .is_some_and(|item| item.kind == VlcAudioLibraryItemKind::AllAudioGroups)
        {
            1
        } else {
            0
        }
    }

    /// Mirrors `@property (readonly) size_t collectionToDisplayCount;`.
    pub fn collection_to_display_count(&self) -> usize {
        let Some(model) = &self.library_model else {
            return 0;
        };
        match self.current_parent_type {
            VlcMediaLibraryParentGroupType::AudioLibrary => model.number_of_audio_media(),
            VlcMediaLibraryParentGroupType::RecentAudios => model.number_of_recent_audio_media(),
            VlcMediaLibraryParentGroupType::Album => model.number_of_albums(),
            VlcMediaLibraryParentGroupType::Artist => model.number_of_artists(),
            VlcMediaLibraryParentGroupType::Genre => model.number_of_genres(),
            VlcMediaLibraryParentGroupType::Unknown => 0,
        }
    }

    /// Mirrors `@property (readonly) NSInteger displayedCollectionCount;`.
    pub fn displayed_collection_count(&self) -> isize {
        let count = self
            .displayed_collection
            .len()
            .saturating_sub(self.collection_view_item_offset());
        isize::try_from(count).unwrap_or(isize::MAX)
    }

    /// Mirrors `@property (readonly) BOOL displayedCollectionUpdating;`.
    pub fn displayed_collection_updating(&self) -> bool {
        self.displayed_collection_updating
    }

    /// Returns the number of `VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification`
    /// notifications emitted by `reload_data`.
    pub fn displayed_collection_changed_notifications(&self) -> usize {
        self.displayed_collection_changed_notifications
    }

    /// Returns a slice of the currently materialized `displayedCollection`.
    pub fn displayed_collection(&self) -> &[VlcAudioLibraryItem] {
        &self.displayed_collection
    }

    fn source_collection_for_current_parent(&self) -> Vec<VlcAudioLibraryItem> {
        let Some(model) = &self.library_model else {
            return Vec::new();
        };
        let mut items = match self.current_parent_type {
            VlcMediaLibraryParentGroupType::AudioLibrary => model.audio_media.clone(),
            VlcMediaLibraryParentGroupType::RecentAudios => model.recent_audio_media.clone(),
            VlcMediaLibraryParentGroupType::Album => model.albums.clone(),
            VlcMediaLibraryParentGroupType::Artist => model.artists.clone(),
            VlcMediaLibraryParentGroupType::Genre => model.genres.clone(),
            VlcMediaLibraryParentGroupType::Unknown => Vec::new(),
        };

        if !model.filter_string.is_empty() {
            let needle = model.filter_string.to_lowercase();
            items.retain(|item| {
                item.display_string.to_lowercase().contains(&needle)
                    || item.artist.to_lowercase().contains(&needle)
                    || item.album.to_lowercase().contains(&needle)
                    || item.genre.to_lowercase().contains(&needle)
            });
        }

        items
    }

    /// Mirrors `- (void)reloadData;`.
    pub fn reload_data(&mut self) {
        self.displayed_collection_updating = true;

        let previously_selected_id = self
            .collection_selection_table_view
            .as_ref()
            .and_then(VlcTableView::selected_row)
            .and_then(|row| self.displayed_collection.get(row))
            .map(|item| item.library_id);

        let mut next_collection = self.source_collection_for_current_parent();

        if self.display_all_artists_genres_table_entry() {
            let title = match self.current_parent_type {
                VlcMediaLibraryParentGroupType::Genre => "All genres",
                VlcMediaLibraryParentGroupType::Artist => "All artists",
                _ => "All items",
            };
            next_collection.insert(
                0,
                VlcAudioLibraryItem::new(-1, title, VlcAudioLibraryItemKind::AllAudioGroups),
            );
        }

        self.displayed_collection = next_collection;
        self.displayed_collection_updating = false;

        if let Some(collection_view) = &mut self.collection_view {
            collection_view.reload_data();
        }
        if let Some(selection_table) = &mut self.collection_selection_table_view {
            selection_table.reload_data();
        }
        if let Some(songs_table) = &mut self.songs_table_view {
            songs_table.reload_data();
        }

        let preserved_selection_index = previously_selected_id.and_then(|prev_id| {
            self.displayed_collection
                .iter()
                .position(|item| item.library_id == prev_id)
        });

        if let Some(new_index) = preserved_selection_index {
            let mut indices = BTreeSet::new();
            indices.insert(new_index);
            if let Some(mut selection_table) = self.collection_selection_table_view.take() {
                let _ = self.table_view_select_row_indices(&mut selection_table, &indices);
                self.collection_selection_table_view = Some(selection_table);
            }
        } else if self.is_search_active()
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
                .is_some_and(|t| t.selected_row().is_none())
        {
            let mut indices = BTreeSet::new();
            indices.insert(0);
            if let Some(mut selection_table) = self.collection_selection_table_view.take() {
                let _ = self.table_view_select_row_indices(&mut selection_table, &indices);
                self.collection_selection_table_view = Some(selection_table);
            }
        }

        self.displayed_collection_changed_notifications += 1;
    }

    /// Mirrors `- (void)tableView:(NSTableView * const)tableView selectRowIndices:(NSIndexSet * const)indices;`.
    pub fn table_view_select_row_indices(
        &mut self,
        table_view: &mut VlcTableView,
        indices: &BTreeSet<usize>,
    ) -> VlcResult<()> {
        let is_collection_selection_table = self
            .collection_selection_table_view
            .as_ref()
            .is_some_and(|t| t.identifier == table_view.identifier);
        if !is_collection_selection_table {
            return Ok(());
        }

        table_view.select_row_indices(indices);
        if let Some(stored) = &mut self.collection_selection_table_view {
            stored.select_row_indices(indices);
        }

        if let Some(&selected_row) = indices.iter().next() {
            if selected_row >= self.displayed_collection.len() {
                return Err(VlcError::NotFound(format!(
                    "selected row {selected_row} out of bounds for displayed collection len {}",
                    self.displayed_collection.len()
                )));
            }
        }

        self.apply_selection_for_table_view(table_view);
        Ok(())
    }

    /// Mirrors `- (void)applySelectionForTableView:(NSTableView *)tableView;`.
    pub fn apply_selection_for_table_view(&mut self, table_view: &VlcTableView) {
        let is_collection_selection_table = self
            .collection_selection_table_view
            .as_ref()
            .is_some_and(|t| t.identifier == table_view.identifier);
        if !is_collection_selection_table {
            return;
        }

        let selected_row = table_view.selected_row();
        if let Some(row) = selected_row {
            if row >= self.displayed_collection.len() {
                return;
            }
        }

        let should_clear_selection = matches!(
            self.current_parent_type,
            VlcMediaLibraryParentGroupType::AudioLibrary
                | VlcMediaLibraryParentGroupType::RecentAudios
        ) || selected_row.is_none()
            || self.displayed_collection_updating;

        let selected_item = if should_clear_selection {
            None
        } else {
            selected_row.and_then(|row| self.displayed_collection.get(row).cloned())
        };

        self.audio_group_data_source.represented_audio_group = selected_item.clone();

        let (represented_item, fallback_title, fallback_detail) = match selected_item {
            Some(item) => {
                let fallback_detail = Some(item.primary_detail_string.clone());
                let fallback_title =
                    if self.display_all_artists_genres_table_entry() && selected_row == Some(0) {
                        if self.current_parent_type == VlcMediaLibraryParentGroupType::Genre {
                            Some(String::from("All genres"))
                        } else {
                            Some(String::from("All artists"))
                        }
                    } else {
                        Some(item.display_string.clone())
                    };
                let represented =
                    VlcLibraryRepresentedItem::new(item, self.current_parent_type);
                (Some(represented), fallback_title, fallback_detail)
            }
            None => (None, None, None),
        };

        if let Some(delegate) = &mut self.header_delegate {
            delegate.update_header_for_table_view(
                table_view,
                represented_item.as_ref(),
                fallback_title.as_deref(),
                fallback_detail.as_deref(),
            );
        }
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryAudioDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.current_parent_type
    }

    fn number_of_rows_in_table_view(&self, _table_view: &VlcTableView) -> usize {
        self.displayed_collection.len()
    }

    fn row_for_library_item(&self, library_item: &VlcAudioLibraryItem) -> Option<usize> {
        self.displayed_collection
            .iter()
            .position(|item| item.library_id == library_item.library_id)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        _table_view: Option<&VlcTableView>,
    ) -> Option<&VlcAudioLibraryItem> {
        self.displayed_collection.get(row)
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryAudioDataSource {
    fn number_of_sections_in_collection_view(&self, _collection_view: &VlcCollectionView) -> usize {
        1
    }

    fn number_of_items_in_section(
        &self,
        _collection_view: &VlcCollectionView,
        section: usize,
    ) -> usize {
        if section == 0 {
            usize::try_from(self.displayed_collection_count().max(0)).unwrap_or(0)
        } else {
            0
        }
    }

    fn library_item_at_index(
        &self,
        index: usize,
        _collection_view: &VlcCollectionView,
    ) -> Option<&VlcAudioLibraryItem> {
        let count = usize::try_from(self.displayed_collection_count().max(0)).unwrap_or(0);
        if index >= count {
            return None;
        }
        self.displayed_collection
            .get(index + self.collection_view_item_offset())
    }

    fn index_for_library_item(&self, library_item: &VlcAudioLibraryItem) -> Option<usize> {
        let row = self.row_for_library_item(library_item)?;
        row.checked_sub(self.collection_view_item_offset())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_library_segment_discriminants_and_mapping() {
        assert_eq!(VlcAudioLibrarySegment::Unknown as isize, -1);
        assert_eq!(VlcAudioLibrarySegment::Artists as isize, 0);
        assert_eq!(VlcAudioLibrarySegment::Albums as isize, 1);
        assert_eq!(VlcAudioLibrarySegment::Songs as isize, 2);
        assert_eq!(VlcAudioLibrarySegment::Genres as isize, 3);
        assert_eq!(VlcAudioLibrarySegment::Recents as isize, 4);

        assert_eq!(
            VlcAudioLibrarySegment::from_raw(-1),
            Some(VlcAudioLibrarySegment::Unknown)
        );
        assert_eq!(
            VlcAudioLibrarySegment::from_raw(4),
            Some(VlcAudioLibrarySegment::Recents)
        );
        assert_eq!(VlcAudioLibrarySegment::from_raw(5), None);

        assert_eq!(
            VlcAudioLibrarySegment::Songs.to_parent_group_type(),
            VlcMediaLibraryParentGroupType::AudioLibrary
        );
        assert_eq!(
            VlcAudioLibrarySegment::Recents.to_parent_group_type(),
            VlcMediaLibraryParentGroupType::RecentAudios
        );
        assert_eq!(
            VlcAudioLibrarySegment::Artists.to_string(),
            "VLCAudioLibraryArtistsSegment"
        );
    }

    #[test]
    fn column_identifiers_and_sort_descriptor_keys() {
        assert_eq!(VLC_LIBRARY_SONGS_TABLE_VIEW_COLUMN_IDENTIFIERS.len(), 8);
        assert_eq!(VLC_LIBRARY_SORT_DESCRIPTOR_KEYS.len(), 7);
        assert_eq!(
            VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification"
        );

        let title_desc = sort_descriptor_prototype_for_column_identifier(
            VLC_LIBRARY_SONGS_TABLE_VIEW_TITLE_COLUMN_IDENTIFIER,
        )
        .expect("title column should have sort descriptor");
        assert_eq!(title_desc.key, VLC_LIBRARY_TITLE_SORT_DESCRIPTOR_KEY);
        assert!(title_desc.ascending);
        assert_eq!(
            VlcMlSortingCriteria::from_sort_descriptor_key(&title_desc.key),
            VlcMlSortingCriteria::Default
        );

        assert_eq!(
            VlcMlSortingCriteria::ReleaseDate.to_sort_descriptor_key(),
            VLC_LIBRARY_YEAR_SORT_DESCRIPTOR_KEY
        );
        assert!(
            sort_descriptor_prototype_for_column_identifier(
                VLC_LIBRARY_SONGS_TABLE_VIEW_SONG_PLAYING_COLUMN_IDENTIFIER
            )
            .is_none()
        );
    }

    #[test]
    fn setup_collection_view_and_segment_reload_flow() {
        let mut collection_view = VlcCollectionView::new("AudioCollectionView");
        VlcLibraryAudioDataSource::setup_collection_view(&mut collection_view);
        assert!(
            collection_view
                .registered_item_identifiers
                .contains(VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER)
        );
        assert_eq!(collection_view.registered_supplementary_views.len(), 1);

        let mut model = VlcLibraryModel::default();
        model.artists = vec![
            VlcAudioLibraryItem::new(10, "Artist A", VlcAudioLibraryItemKind::Artist),
            VlcAudioLibraryItem::new(11, "Artist B", VlcAudioLibraryItemKind::Artist),
        ];
        let mut song = VlcAudioLibraryItem::new(20, "Track 1", VlcAudioLibraryItemKind::AudioMedia);
        song.duration = vlc_tick_from_sec(185);
        assert_eq!(song.formatted_duration(), "03:05");
        model.audio_media = vec![song];

        let mut ds = VlcLibraryAudioDataSource::new();
        ds.library_model = Some(model);
        ds.set_collection_view(collection_view);
        ds.setup();
        assert!(ds.is_connected());
        assert_eq!(ds.audio_library_segment(), VlcAudioLibrarySegment::Unknown);

        ds.set_audio_library_segment(VlcAudioLibrarySegment::Artists);
        assert!(!ds.displayed_collection_updating());
        assert_eq!(ds.collection_to_display_count(), 2);
        // Includes synthetic "All artists" row at index 0 in table view, excluded in collection view.
        assert_eq!(
            ds.number_of_rows_in_table_view(&VlcTableView::new("SelectionTable")),
            3
        );
        assert_eq!(ds.displayed_collection_count(), 2);
        assert_eq!(
            ds.displayed_collection()[0].kind,
            VlcAudioLibraryItemKind::AllAudioGroups
        );
        let cv = ds.collection_view.as_ref().expect("collection view set");
        assert_eq!(ds.number_of_items_in_section(cv, 0), 2);
        assert_eq!(
            ds.library_item_at_index(0, cv).map(|i| i.library_id),
            Some(10)
        );
        assert!(ds.displayed_collection_changed_notifications() >= 2);
    }

    #[test]
    fn table_view_select_row_indices_and_apply_selection() {
        let mut model = VlcLibraryModel::default();
        let mut genre = VlcAudioLibraryItem::new(42, "Jazz", VlcAudioLibraryItemKind::Genre);
        genre.primary_detail_string = String::from("12 songs");
        model.genres = vec![genre];

        let mut selection_table = VlcTableView::new("CollectionSelectionTableView");
        let mut ds = VlcLibraryAudioDataSource::new();
        ds.library_model = Some(model);
        ds.collection_selection_table_view = Some(selection_table.clone());
        ds.header_delegate = Some(RecordingHeaderDelegate::default());
        ds.setup();
        ds.set_audio_library_segment(VlcAudioLibrarySegment::Genres);

        // Row 0 is "All genres", row 1 is "Jazz".
        let mut indices = BTreeSet::new();
        indices.insert(1);
        ds.table_view_select_row_indices(&mut selection_table, &indices)
            .expect("valid row selection should succeed");

        assert_eq!(selection_table.selected_row(), Some(1));
        assert_eq!(
            ds.audio_group_data_source
                .represented_audio_group
                .as_ref()
                .map(|g| g.library_id),
            Some(42)
        );

        let delegate = ds.header_delegate.as_ref().expect("delegate present");
        let last_event = delegate.updates.last().expect("header update recorded");
        assert_eq!(last_event.fallback_title.as_deref(), Some("Jazz"));
        assert_eq!(last_event.fallback_detail.as_deref(), Some("12 songs"));
        assert_eq!(
            last_event
                .represented_item
                .as_ref()
                .map(|r| r.parent_type),
            Some(VlcMediaLibraryParentGroupType::Genre)
        );

        let mut out_of_bounds = BTreeSet::new();
        out_of_bounds.insert(99);
        assert!(matches!(
            ds.table_view_select_row_indices(&mut selection_table, &out_of_bounds),
            Err(VlcError::NotFound(_))
        ));
    }
}
