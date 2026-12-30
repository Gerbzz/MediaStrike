//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryArtistTracksDataSource.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryArtistTracksDataSource.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel returned by Cocoa `NSArray::indexOfObjectPassingTest:` when no row matches.
pub const NS_NOT_FOUND: isize = isize::MAX;

/// Parent container category mirroring `VLCMediaLibraryParentGroupType` (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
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

/// Pure-Rust representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub display_string: String,
    pub duration_ms: i64,
    pub track_number: u32,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            duration_ms: 0,
            track_number: 0,
        }
    }
}

/// Pure-Rust representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub display_string: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub duration_ms: i64,
    pub year: u32,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        let title = title.into();
        Self {
            library_id,
            display_string: title.clone(),
            title,
            artist_name: String::new(),
            artist_id: 0,
            duration_ms: 0,
            year: 0,
            media_items,
        }
    }
}

/// Polymorphic media-library item mirroring `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMediaLibraryItemRef {
    Album(VlcMediaLibraryAlbum),
    MediaItem(VlcMediaLibraryMediaItem),
}

impl VlcMediaLibraryItemRef {
    /// Returns the media library identifier (`libraryID`).
    pub fn library_id(&self) -> i64 {
        match self {
            Self::Album(album) => album.library_id,
            Self::MediaItem(item) => item.library_id,
        }
    }

    /// Returns the human-readable display string (`displayString`).
    pub fn display_string(&self) -> &str {
        match self {
            Self::Album(album) => &album.display_string,
            Self::MediaItem(item) => &item.display_string,
        }
    }
}

/// Represented item wrapper mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItemRef,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<Box<VlcMediaLibraryItemRef>>,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(item: VlcMediaLibraryItemRef, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: 0,
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: VlcMediaLibraryItemRef,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItemRef>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item: parent_item.map(Box::new),
            position_in_parent,
        }
    }
}

/// A single row in `VLCLibraryArtistTracksDataSource.rows`:
/// either an album header (`VLCMediaLibraryAlbum`) or a represented track (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcArtistTrackRow {
    Header(VlcMediaLibraryAlbum),
    Track(VlcLibraryRepresentedItem),
}

/// Sectioned table-view data source for an artist's tracks grouped by album.
///
/// Mirrors `VLCLibraryArtistTracksDataSource` implementing `VLCLibrarySectionedTableViewDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryArtistTracksDataSource {
    pub rows: Vec<VlcArtistTrackRow>,
}

impl VlcLibraryArtistTracksDataSource {
    /// Creates an empty data source.
    pub fn new() -> Self {
        Self { rows: Vec::new() }
    }

    /// Builds a data source directly from the provided albums.
    pub fn from_albums(albums: &[VlcMediaLibraryAlbum]) -> Self {
        Self {
            rows: Self::rows_for_albums(albums),
        }
    }

    /// Builds sectioned rows for `albums`, inserting an album header row followed by each track
    /// wrapped in a `VlcLibraryRepresentedItem`. Albums with zero tracks are skipped.
    ///
    /// Mirrors `+[VLCLibraryArtistTracksDataSource rowsForAlbums:]`.
    pub fn rows_for_albums(albums: &[VlcMediaLibraryAlbum]) -> Vec<VlcArtistTrackRow> {
        let mut rows = Vec::new();
        for album in albums {
            let tracks = &album.media_items;
            if tracks.is_empty() {
                continue;
            }
            rows.push(VlcArtistTrackRow::Header(album.clone()));
            for (position, track) in tracks.iter().enumerate() {
                let represented_track = VlcLibraryRepresentedItem::with_parent(
                    VlcMediaLibraryItemRef::MediaItem(track.clone()),
                    VlcMediaLibraryParentGroupType::Album,
                    Some(VlcMediaLibraryItemRef::Album(album.clone())),
                    position as isize,
                );
                rows.push(VlcArtistTrackRow::Track(represented_track));
            }
        }
        rows
    }

    /// Returns the total number of rows in the table view.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows(&self) -> isize {
        self.rows.len() as isize
    }

    /// Returns the album if `row` is a valid index pointing to a header row, or `None` otherwise.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource albumForHeaderRow:]`.
    pub fn album_for_header_row(&self, row: isize) -> Option<&VlcMediaLibraryAlbum> {
        if row < 0 {
            return None;
        }
        match self.rows.get(row as usize) {
            Some(VlcArtistTrackRow::Header(album)) => Some(album),
            _ => None,
        }
    }

    /// Returns `true` if `row` corresponds to an album header row.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource isHeaderRow:]`.
    pub fn is_header_row(&self, row: isize) -> bool {
        self.album_for_header_row(row).is_some()
    }

    /// Returns the display title for a header row, or `""` if `row` is out of bounds or not a header.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource titleForRow:]`.
    pub fn title_for_row(&self, row: isize) -> &str {
        self.album_for_header_row(row)
            .map(|album| album.display_string.as_str())
            .unwrap_or("")
    }

    /// Returns a `VlcLibraryRepresentedItem` for the album at header `row`, with `Unknown` parent type,
    /// or `None` if `row` is not a header row.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource representedItemForHeaderRow:]`.
    pub fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
        let album = self.album_for_header_row(row)?;
        Some(VlcLibraryRepresentedItem::new(
            VlcMediaLibraryItemRef::Album(album.clone()),
            VlcMediaLibraryParentGroupType::Unknown,
        ))
    }

    /// Returns the current parent group type (`Album`).
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource currentParentType]`.
    pub const fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }

    /// Returns the `VlcLibraryRepresentedItem` at `row` when `row` is in bounds and not a header row.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource representedItemAtRow:forTableView:]`.
    pub fn represented_item_at_row(&self, row: isize) -> Option<&VlcLibraryRepresentedItem> {
        if row < 0 || self.is_header_row(row) {
            return None;
        }
        match self.rows.get(row as usize) {
            Some(VlcArtistTrackRow::Track(represented)) => Some(represented),
            _ => None,
        }
    }

    /// Returns the underlying media-library item at `row` for non-header rows.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource libraryItemAtRow:forTableView:]`.
    pub fn library_item_at_row(&self, row: isize) -> Option<&VlcMediaLibraryItemRef> {
        self.represented_item_at_row(row).map(|rep| &rep.item)
    }

    /// Finds the row index of the first `VlcLibraryRepresentedItem` whose `item.library_id` matches
    /// `library_item.library_id()`, returning `None` if not present.
    ///
    /// Mirrors `-[VLCLibraryArtistTracksDataSource rowForLibraryItem:]` (skipping header rows).
    pub fn row_for_library_item(&self, library_item: &VlcMediaLibraryItemRef) -> Option<usize> {
        let target_id = library_item.library_id();
        self.rows.iter().position(|row| match row {
            VlcArtistTrackRow::Track(represented) => represented.item.library_id() == target_id,
            VlcArtistTrackRow::Header(_) => false,
        })
    }

    /// Cocoa-compatible variant of [`Self::row_for_library_item`] returning `NS_NOT_FOUND` on miss.
    pub fn row_index_for_library_item(&self, library_item: &VlcMediaLibraryItemRef) -> isize {
        self.row_for_library_item(library_item)
            .map(|idx| idx as isize)
            .unwrap_or(NS_NOT_FOUND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_albums() -> Vec<VlcMediaLibraryAlbum> {
        let empty_album = VlcMediaLibraryAlbum::new(10, "Empty Album", vec![]);
        let album_a = VlcMediaLibraryAlbum::new(
            1,
            "First Album",
            vec![
                VlcMediaLibraryMediaItem::new(101, "Track 1"),
                VlcMediaLibraryMediaItem::new(102, "Track 2"),
            ],
        );
        let album_b = VlcMediaLibraryAlbum::new(
            2,
            "Second Album",
            vec![VlcMediaLibraryMediaItem::new(201, "Track 3")],
        );
        vec![empty_album, album_a, album_b]
    }

    #[test]
    fn rows_for_albums_skips_empty_albums_and_sets_parent_positions() {
        let ds = VlcLibraryArtistTracksDataSource::from_albums(&sample_albums());

        assert_eq!(ds.number_of_rows(), 5);
        assert!(ds.is_header_row(0));
        assert_eq!(ds.title_for_row(0), "First Album");

        let track0 = ds.represented_item_at_row(1).expect("row 1 is track");
        assert_eq!(track0.item.library_id(), 101);
        assert_eq!(track0.parent_type, VlcMediaLibraryParentGroupType::Album);
        assert_eq!(track0.position_in_parent, 0);
        assert_eq!(
            track0.parent_item.as_deref().map(VlcMediaLibraryItemRef::library_id),
            Some(1)
        );

        let track1 = ds.represented_item_at_row(2).expect("row 2 is track");
        assert_eq!(track1.item.library_id(), 102);
        assert_eq!(track1.position_in_parent, 1);

        assert!(ds.is_header_row(3));
        assert_eq!(ds.title_for_row(3), "Second Album");

        let track2 = ds.represented_item_at_row(4).expect("row 4 is track");
        assert_eq!(track2.item.library_id(), 201);
        assert_eq!(track2.position_in_parent, 0);
    }

    #[test]
    fn bounds_and_header_accessors_behave_safely() {
        let ds = VlcLibraryArtistTracksDataSource::from_albums(&sample_albums());

        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Album);
        assert!(ds.album_for_header_row(-1).is_none());
        assert!(ds.album_for_header_row(5).is_none());
        assert!(!ds.is_header_row(-1));
        assert!(!ds.is_header_row(1));
        assert_eq!(ds.title_for_row(-1), "");
        assert_eq!(ds.title_for_row(1), "");
        assert_eq!(ds.title_for_row(99), "");

        assert!(ds.represented_item_at_row(-1).is_none());
        assert!(ds.represented_item_at_row(0).is_none());
        assert!(ds.represented_item_at_row(5).is_none());
        assert!(ds.library_item_at_row(0).is_none());
        assert_eq!(
            ds.library_item_at_row(2).map(VlcMediaLibraryItemRef::library_id),
            Some(102)
        );

        let header_rep = ds
            .represented_item_for_header_row(0)
            .expect("header row should yield represented item");
        assert_eq!(header_rep.item.library_id(), 1);
        assert_eq!(header_rep.parent_type, VlcMediaLibraryParentGroupType::Unknown);
        assert!(ds.represented_item_for_header_row(1).is_none());
    }

    #[test]
    fn row_for_library_item_ignores_header_rows_and_reports_not_found() {
        let ds = VlcLibraryArtistTracksDataSource::from_albums(&sample_albums());

        // Album header has library_id = 1, which must not match as a track row.
        let album_ref = VlcMediaLibraryItemRef::Album(VlcMediaLibraryAlbum::new(1, "First Album", vec![]));
        assert_eq!(ds.row_for_library_item(&album_ref), None);
        assert_eq!(ds.row_index_for_library_item(&album_ref), NS_NOT_FOUND);

        let track_ref = VlcMediaLibraryItemRef::MediaItem(VlcMediaLibraryMediaItem::new(201, "Track 3"));
        assert_eq!(ds.row_for_library_item(&track_ref), Some(4));
        assert_eq!(ds.row_index_for_library_item(&track_ref), 4);

        let missing_ref = VlcMediaLibraryItemRef::MediaItem(VlcMediaLibraryMediaItem::new(999, "Missing"));
        assert_eq!(ds.row_for_library_item(&missing_ref), None);
        assert_eq!(ds.row_index_for_library_item(&missing_ref), NS_NOT_FOUND);
    }
}
