//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryTableViewDataSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryTableViewDataSource.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (with project-wide LGPL-2.1-or-later / GPL-2.0-or-later compatibility)
//!
//! Defines the [`VlcLibraryTableViewDataSource`] trait and supporting pure-Rust
//! abstractions mirroring the macOS Cocoa `VLCLibraryTableViewDataSource`
//! protocol (`<NSTableViewDataSource, VLCLibraryDataSource>`), including
//! [`VlcMediaLibraryParentGroupType`], [`VlcMediaLibraryItemProtocol`],
//! [`VlcLibraryRepresentedItem`], and [`VlcTableView`].

#![allow(dead_code)]

use std::fmt;

use crate::prelude::*;

/// Sentinel index mirroring Objective-C/AppKit `NSNotFound` (`-1` when signed).
pub const VLC_TABLE_ROW_NOT_FOUND: isize = -1;

/// Pure-Rust mirror of `VLCMediaLibraryParentGroupType` from
/// `modules/gui/macosx/library/VLCLibraryDataTypes.h` and `enum vlc_ml_parent_type`
/// in `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    /// `VLC_ML_PARENT_UNKNOWN` (0)
    #[default]
    Unknown = 0,
    /// `VLC_ML_PARENT_ALBUM` (1)
    Album = 1,
    /// `VLC_ML_PARENT_ARTIST` (2)
    Artist = 2,
    /// `VLC_ML_PARENT_SHOW` (3)
    Show = 3,
    /// `VLC_ML_PARENT_GENRE` (4)
    Genre = 4,
    /// `VLC_ML_PARENT_GROUP` (5)
    Group = 5,
    /// `VLC_ML_PARENT_FOLDER` (6)
    Folder = 6,
    /// `VLC_ML_PARENT_PLAYLIST` (7)
    Playlist = 7,
    /// `VLCMediaLibraryParentGroupTypeAudioLibrary` (8)
    AudioLibrary = 8,
    /// `VLCMediaLibraryParentGroupTypeRecentAudios` (9)
    RecentAudios = 9,
    /// `VLCMediaLibraryParentGroupTypeRecentVideos` (10)
    RecentVideos = 10,
    /// `VLCMediaLibraryParentGroupTypeVideoLibrary` (11)
    VideoLibrary = 11,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedVideos` (12)
    RecentlyAddedVideos = 12,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedAudios` (13)
    RecentlyAddedAudios = 13,
    /// `VLCMediaLibraryParentGroupTypeFavoriteAudios` (14)
    FavoriteAudios = 14,
    /// `VLCMediaLibraryParentGroupTypeMostPlayedAudios` (15)
    MostPlayedAudios = 15,
    /// `VLCMediaLibraryParentGroupTypeAllFavorites` (16)
    AllFavorites = 16,
}

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw discriminant into a [`VlcMediaLibraryParentGroupType`].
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

    /// Returns `true` if this parent type maps directly to `enum vlc_ml_parent_type`.
    pub const fn is_core_ml_parent(self) -> bool {
        (self as usize) <= (Self::Playlist as usize)
    }

    /// Returns `true` for the contiguous home video groups (`RecentVideos..=VideoLibrary`).
    pub const fn is_home_video_group(self) -> bool {
        matches!(self, Self::RecentVideos | Self::VideoLibrary)
    }
}

/// Lightweight table view descriptor mirroring Cocoa's `NSTableView` reference
/// passed to `VLCLibraryTableViewDataSource` methods.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcTableView {
    /// Identifier of the table view (e.g. AppKit `NSUserInterfaceItemIdentifier`).
    pub identifier: String,
    /// Optional tag used to distinguish multiple tables managed by one data source.
    pub tag: isize,
}

impl VlcTableView {
    /// Creates a new table view descriptor with an identifier and default tag `0`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            tag: 0,
        }
    }

    /// Creates a new table view descriptor with an identifier and numeric tag.
    pub fn with_tag(identifier: impl Into<String>, tag: isize) -> Self {
        Self {
            identifier: identifier.into(),
            tag,
        }
    }
}

/// Pure-Rust equivalent of Cocoa's `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Unique persistent identifier in the VLC media library (`libraryID`).
    fn library_id(&self) -> i64;

    /// Primary human-readable title (`displayString`).
    fn display_string(&self) -> &str;

    /// Primary detail line (`primaryDetailString`).
    fn primary_detail_string(&self) -> &str;

    /// Secondary detail line (`secondaryDetailString`).
    fn secondary_detail_string(&self) -> &str;

    /// Formatted duration label (`durationString`).
    fn duration_string(&self) -> &str;

    /// Whether this library item is backed by local/remote files (`isFileBacked`).
    fn is_file_backed(&self) -> bool;

    /// Whether this item is marked as favorite (`favorited`).
    fn favorited(&self) -> bool;

    /// Optional metadata attached to this library item.
    fn meta(&self) -> Option<&VlcMeta> {
        None
    }
}

/// Concrete self-contained library item implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration: VlcTick,
    pub is_file_backed: bool,
    pub favorited: bool,
    pub meta: VlcMeta,
}

impl VlcLibraryItem {
    /// Constructs a new [`VlcLibraryItem`] with the given ID and display title.
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            primary_detail_string: String::new(),
            secondary_detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            is_file_backed: true,
            favorited: false,
            meta: VlcMeta::new(),
        }
    }

    /// Formats `self.duration` (`VlcTick`) as `HH:MM:SS` or `MM:SS`.
    pub fn formatted_duration(&self) -> String {
        if self.duration <= VLC_TICK_INVALID {
            return "00:00".to_string();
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

impl VlcMediaLibraryItemProtocol for VlcLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn primary_detail_string(&self) -> &str {
        &self.primary_detail_string
    }

    fn secondary_detail_string(&self) -> &str {
        &self.secondary_detail_string
    }

    fn duration_string(&self) -> &str {
        self.meta.get("duration").unwrap_or("00:00")
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn meta(&self) -> Option<&VlcMeta> {
        Some(&self.meta)
    }
}

/// Pure-Rust mirror of `VLCLibraryRepresentedItem` forward-declared in
/// `VLCLibraryTableViewDataSource.h` and defined in `VLCLibraryRepresentedItem.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem<T> {
    /// The underlying library item (`item`).
    pub item: T,
    /// Parent grouping context (`parentType`).
    pub parent_type: VlcMediaLibraryParentGroupType,
    /// Optional explicit parent item, e.g. a containing playlist (`parentItem`).
    pub parent_item: Option<T>,
    /// Index of the item within the parent (`itemIndexInParent`), if known.
    pub item_index_in_parent: Option<usize>,
    /// Explicit position within the parent (`positionInParent`), used for playlists
    /// where `library_id` lookup can collapse duplicate entries.
    pub position_in_parent: usize,
}

impl<T> VlcLibraryRepresentedItem<T> {
    /// Mirrors `initWithItem:parentType:`.
    pub fn new(item: T, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            item_index_in_parent: None,
            position_in_parent: 0,
        }
    }

    /// Mirrors `initWithItem:parentType:parentItem:positionInParent:`.
    pub fn with_parent(
        item: T,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<T>,
        position_in_parent: usize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            item_index_in_parent: Some(position_in_parent),
            position_in_parent,
        }
    }
}

/// Pure-Rust mirror of AppKit's `NSTableViewDataSource` base protocol requirements
/// inherited by `VLCLibraryTableViewDataSource`.
pub trait VlcTableViewDataSource {
    /// Mirrors `numberOfRowsInTableView:`.
    fn number_of_rows_in_table_view(&self, table_view: &VlcTableView) -> usize;
}

/// Pure-Rust mirror of `VLCLibraryDataSource` (`library/VLCLibraryDataSource.h`)
/// inherited by `VLCLibraryTableViewDataSource`.
pub trait VlcLibraryDataSource {
    /// Optional lifecycle hook (`@optional - (void)connect;`).
    fn connect(&mut self) {}

    /// Optional lifecycle hook (`@optional - (void)disconnect;`).
    fn disconnect(&mut self) {}
}

/// Pure-Rust port of `@protocol VLCLibraryTableViewDataSource <NSTableViewDataSource, VLCLibraryDataSource>`
/// from `modules/gui/macosx/library/VLCLibraryTableViewDataSource.h`.
pub trait VlcLibraryTableViewDataSource: VlcTableViewDataSource + VlcLibraryDataSource {
    /// Concrete item type satisfying `id<VLCMediaLibraryItemProtocol>`.
    type Item: VlcMediaLibraryItemProtocol;

    /// Mirrors `@property (readonly) VLCMediaLibraryParentGroupType currentParentType;`.
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Mirrors `- (NSInteger)rowForLibraryItem:(id<VLCMediaLibraryItemProtocol>)libraryItem;`.
    ///
    /// Returns `Some(row)` when found or `None` when the item is not present
    /// (corresponding to `NSNotFound` / [`VLC_TABLE_ROW_NOT_FOUND`]).
    fn row_for_library_item(&self, library_item: &Self::Item) -> Option<usize>;

    /// Signed row index helper matching Objective-C `NSInteger` (`-1` when absent).
    fn row_index_for_library_item(&self, library_item: &Self::Item) -> isize {
        match self.row_for_library_item(library_item) {
            Some(row) => isize::try_from(row).unwrap_or(VLC_TABLE_ROW_NOT_FOUND),
            None => VLC_TABLE_ROW_NOT_FOUND,
        }
    }

    /// Mirrors `- (id<VLCMediaLibraryItemProtocol>)libraryItemAtRow:(NSInteger)row forTableView:(nullable NSTableView *)tableView;`.
    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableView>,
    ) -> Option<&Self::Item>;

    /// Mirrors `@optional - (nullable id<VLCMediaLibraryItemProtocol>)parentItemForTableView:(NSTableView *)tableView;`.
    fn parent_item_for_table_view(&self, _table_view: &VlcTableView) -> Option<&Self::Item> {
        None
    }

    /// Mirrors `@optional - (VLCLibraryRepresentedItem *)representedItemAtRow:(NSInteger)row forTableView:(NSTableView *)tableView;`.
    fn represented_item_at_row(
        &self,
        _row: usize,
        _table_view: &VlcTableView,
    ) -> Option<VlcLibraryRepresentedItem<Self::Item>> {
        None
    }
}

/// Validates a signed AppKit `NSInteger` row index against a table row count,
/// returning `Ok(row)` or a `VlcError::InvalidArg` / `VlcError::NotFound`.
pub fn validate_table_row(row: isize, total_rows: usize) -> VlcResult<usize> {
    if row < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative table row index: {row}"
        )));
    }
    let idx = row as usize;
    if idx >= total_rows {
        return Err(VlcError::NotFound(format!(
            "table row {idx} out of bounds for {total_rows} rows"
        )));
    }
    Ok(idx)
}

/// Reference in-memory implementation of [`VlcLibraryTableViewDataSource`]
/// demonstrating the complete protocol contract without external dependencies.
#[derive(Debug, Clone, Default)]
pub struct InMemoryLibraryTableViewDataSource<T> {
    parent_type: VlcMediaLibraryParentGroupType,
    parent_item: Option<T>,
    items: Vec<T>,
    connected: bool,
}

impl<T> InMemoryLibraryTableViewDataSource<T> {
    /// Creates a new data source with the specified parent group type and items.
    pub fn new(
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<T>,
        items: Vec<T>,
    ) -> Self {
        Self {
            parent_type,
            parent_item,
            items,
            connected: false,
        }
    }

    /// Returns whether `connect` has been called without a matching `disconnect`.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Replaces the backing items while preserving the parent type and connection state.
    pub fn set_items(&mut self, items: Vec<T>) {
        self.items = items;
    }

    /// Returns a slice of all backing items.
    pub fn items(&self) -> &[T] {
        &self.items
    }
}

impl<T> VlcTableViewDataSource for InMemoryLibraryTableViewDataSource<T> {
    fn number_of_rows_in_table_view(&self, _table_view: &VlcTableView) -> usize {
        self.items.len()
    }
}

impl<T> VlcLibraryDataSource for InMemoryLibraryTableViewDataSource<T> {
    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl<T> VlcLibraryTableViewDataSource for InMemoryLibraryTableViewDataSource<T>
where
    T: VlcMediaLibraryItemProtocol + Clone,
{
    type Item = T;

    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    fn row_for_library_item(&self, library_item: &Self::Item) -> Option<usize> {
        let target_id = library_item.library_id();
        self.items
            .iter()
            .position(|candidate| candidate.library_id() == target_id)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        _table_view: Option<&VlcTableView>,
    ) -> Option<&Self::Item> {
        self.items.get(row)
    }

    fn parent_item_for_table_view(&self, _table_view: &VlcTableView) -> Option<&Self::Item> {
        self.parent_item.as_ref()
    }

    fn represented_item_at_row(
        &self,
        row: usize,
        table_view: &VlcTableView,
    ) -> Option<VlcLibraryRepresentedItem<Self::Item>> {
        let item = self.library_item_at_row(row, Some(table_view))?.clone();
        let parent = self.parent_item_for_table_view(table_view).cloned();
        Some(VlcLibraryRepresentedItem::with_parent(
            item,
            self.current_parent_type(),
            parent,
            row,
        ))
    }
}

impl fmt::Display for VlcMediaLibraryParentGroupType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Unknown => "Unknown",
            Self::Album => "Album",
            Self::Artist => "Artist",
            Self::Show => "Show",
            Self::Genre => "Genre",
            Self::Group => "Group",
            Self::Folder => "Folder",
            Self::Playlist => "Playlist",
            Self::AudioLibrary => "AudioLibrary",
            Self::RecentAudios => "RecentAudios",
            Self::RecentVideos => "RecentVideos",
            Self::VideoLibrary => "VideoLibrary",
            Self::RecentlyAddedVideos => "RecentlyAddedVideos",
            Self::RecentlyAddedAudios => "RecentlyAddedAudios",
            Self::FavoriteAudios => "FavoriteAudios",
            Self::MostPlayedAudios => "MostPlayedAudios",
            Self::AllFavorites => "AllFavorites",
        };
        f.write_str(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_group_type_discriminants_and_classification() {
        assert_eq!(VlcMediaLibraryParentGroupType::Unknown as usize, 0);
        assert_eq!(VlcMediaLibraryParentGroupType::Playlist as usize, 7);
        assert_eq!(VlcMediaLibraryParentGroupType::AllFavorites as usize, 16);

        assert_eq!(
            VlcMediaLibraryParentGroupType::from_raw(10),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );
        assert_eq!(VlcMediaLibraryParentGroupType::from_raw(99), None);

        assert!(VlcMediaLibraryParentGroupType::Album.is_core_ml_parent());
        assert!(!VlcMediaLibraryParentGroupType::AudioLibrary.is_core_ml_parent());
        assert!(VlcMediaLibraryParentGroupType::RecentVideos.is_home_video_group());
        assert!(VlcMediaLibraryParentGroupType::VideoLibrary.is_home_video_group());
        assert!(!VlcMediaLibraryParentGroupType::RecentAudios.is_home_video_group());
    }

    #[test]
    fn data_source_row_lookup_and_represented_item() {
        let playlist = VlcLibraryItem::new(100, "Favorites Playlist");
        let mut track0 = VlcLibraryItem::new(1, "Track One");
        track0.duration = vlc_tick_from_sec(185);
        let mut track1 = VlcLibraryItem::new(2, "Track Two");
        track1.duration = vlc_tick_from_sec(3661);
        let missing = VlcLibraryItem::new(999, "Absent");

        assert_eq!(track0.formatted_duration(), "03:05");
        assert_eq!(track1.formatted_duration(), "01:01:01");

        let table = VlcTableView::with_tag("VLCLibrarySongsTableView", 42);
        let mut ds = InMemoryLibraryTableViewDataSource::new(
            VlcMediaLibraryParentGroupType::Playlist,
            Some(playlist),
            vec![track0.clone(), track1.clone()],
        );

        assert!(!ds.is_connected());
        ds.connect();
        assert!(ds.is_connected());

        assert_eq!(ds.number_of_rows_in_table_view(&table), 2);
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::Playlist
        );
        assert_eq!(ds.row_for_library_item(&track1), Some(1));
        assert_eq!(ds.row_index_for_library_item(&track1), 1);
        assert_eq!(ds.row_for_library_item(&missing), None);
        assert_eq!(
            ds.row_index_for_library_item(&missing),
            VLC_TABLE_ROW_NOT_FOUND
        );

        assert_eq!(
            ds.library_item_at_row(0, None).map(|i| i.library_id()),
            Some(1)
        );
        assert!(ds.library_item_at_row(5, Some(&table)).is_none());

        let represented = ds
            .represented_item_at_row(1, &table)
            .expect("represented item at row 1 should exist");
        assert_eq!(represented.item.library_id(), 2);
        assert_eq!(
            represented.parent_type,
            VlcMediaLibraryParentGroupType::Playlist
        );
        assert_eq!(represented.parent_item.as_ref().map(|p| p.library_id()), Some(100));
        assert_eq!(represented.position_in_parent, 1);

        ds.disconnect();
        assert!(!ds.is_connected());
    }

    #[test]
    fn validate_table_row_bounds() {
        assert_eq!(validate_table_row(0, 3), Ok(0));
        assert_eq!(validate_table_row(2, 3), Ok(2));
        assert!(matches!(validate_table_row(-1, 3), Err(VlcError::InvalidArg(_))));
        assert!(matches!(validate_table_row(3, 3), Err(VlcError::NotFound(_))));
    }
}
