//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryArtistTracksDataSourceTest.m`.
//!
//! Original provenance:
//!   Copyright (C) 2026 VLC authors and VideoLAN
//!   Authors: Claudio Cambra <developer@claudiocambra.com>
//!   License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Ported as a self-contained pure-Rust test suite and data-source test fixture
//! covering `VLCLibraryArtistTracksDataSource`, `VLCArtistTracksTestAlbum`,
//! `VLCArtistTracksTestMediaItem`, and `VLCLibraryArtistTracksDataSourceTest`.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Sentinel returned by `row_for_library_item` when no matching track row exists (`NSNotFound`).
pub const NS_NOT_FOUND: isize = isize::MAX;

static NEXT_INSTANCE_ID: AtomicU64 = AtomicU64::new(1);

fn next_instance_id() -> u64 {
    NEXT_INSTANCE_ID.fetch_add(1, Ordering::Relaxed)
}

/// Mirrors `VLCMediaLibraryParentGroupType` from `VLCLibraryDataTypes.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
}

/// Mirrors `struct vlc_ml_album_t` fields used by `ArtistTracksTestAlbum`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlAlbum {
    pub i_id: i64,
    pub psz_title: String,
}

/// Common media library item contract (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Mock `NSTableView` passed to `NSTableViewDataSource` / `VLCLibrarySectionedTableViewDataSource` calls.
#[derive(Debug, Default, Clone)]
pub struct NsTableView;

impl NsTableView {
    pub fn new() -> Self {
        Self
    }
}

/// Test double mirroring `VLCArtistTracksTestMediaItem : VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcArtistTracksTestMediaItem {
    instance_id: u64,
    pub test_library_id: i64,
    pub title: String,
}

impl Default for VlcArtistTracksTestMediaItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcArtistTracksTestMediaItem {
    pub fn new() -> Self {
        Self {
            instance_id: next_instance_id(),
            test_library_id: 0,
            title: String::new(),
        }
    }

    pub fn with_library_id(library_id: i64) -> Self {
        Self {
            instance_id: next_instance_id(),
            test_library_id: library_id,
            title: String::new(),
        }
    }

    pub fn library_id(&self) -> i64 {
        self.test_library_id
    }
}

impl VlcMediaLibraryItemProtocol for VlcArtistTracksTestMediaItem {
    fn library_id(&self) -> i64 {
        self.test_library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Test double mirroring `VLCArtistTracksTestAlbum : VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcArtistTracksTestAlbum {
    instance_id: u64,
    pub library_id_value: i64,
    pub title: String,
    pub test_media_items: Vec<VlcArtistTracksTestMediaItem>,
}

impl VlcArtistTracksTestAlbum {
    pub fn init_with_album(album: &VlcMlAlbum) -> Self {
        Self {
            instance_id: next_instance_id(),
            library_id_value: album.i_id,
            title: album.psz_title.clone(),
            test_media_items: Vec::new(),
        }
    }

    pub fn media_items(&self) -> &[VlcArtistTracksTestMediaItem] {
        &self.test_media_items
    }

    pub fn library_id(&self) -> i64 {
        self.library_id_value
    }

    pub fn display_string(&self) -> &str {
        &self.title
    }
}

impl VlcMediaLibraryItemProtocol for VlcArtistTracksTestAlbum {
    fn library_id(&self) -> i64 {
        self.library_id_value
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Helper mirroring `ArtistTracksTestAlbum(int64_t libraryID, const char *title)`.
pub fn artist_tracks_test_album(library_id: i64, title: &str) -> VlcArtistTracksTestAlbum {
    let album = VlcMlAlbum {
        i_id: library_id,
        psz_title: title.to_string(),
    };
    VlcArtistTracksTestAlbum::init_with_album(&album)
}

/// Polymorphic item stored inside `VLCLibraryRepresentedItem` (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMediaLibraryItem {
    Album(VlcArtistTracksTestAlbum),
    MediaItem(VlcArtistTracksTestMediaItem),
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        match self {
            Self::Album(album) => album.library_id(),
            Self::MediaItem(media) => media.library_id(),
        }
    }

    fn display_string(&self) -> &str {
        match self {
            Self::Album(album) => album.display_string(),
            Self::MediaItem(media) => media.display_string(),
        }
    }
}

/// Mirrors `VLCLibraryRepresentedItem` from `VLCLibraryRepresentedItem.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_item: Option<VlcMediaLibraryItem>,
    pub position_in_parent: isize,
}

impl VlcLibraryRepresentedItem {
    pub fn init_with_item(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item: None,
            position_in_parent: 0,
        }
    }

    pub fn init_with_item_and_parent(
        item: VlcMediaLibraryItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<VlcMediaLibraryItem>,
        position_in_parent: isize,
    ) -> Self {
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
        }
    }
}

/// Entry in `VLCLibraryArtistTracksDataSource.rows`: either an album header or a represented track.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcArtistTracksRow {
    AlbumHeader(VlcArtistTracksTestAlbum),
    RepresentedTrack(VlcLibraryRepresentedItem),
}

/// Mirrors `VLCLibraryArtistTracksDataSource` exercised by `VLCLibraryArtistTracksDataSourceTest`.
#[derive(Debug, Default, Clone)]
pub struct VlcLibraryArtistTracksDataSource {
    pub rows: Vec<VlcArtistTracksRow>,
}

impl VlcLibraryArtistTracksDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `+[VLCLibraryArtistTracksDataSource rowsForAlbums:]`.
    pub fn rows_for_albums(albums: &[VlcArtistTracksTestAlbum]) -> Vec<VlcArtistTracksRow> {
        let mut rows = Vec::new();
        for album in albums {
            let tracks = album.media_items();
            if tracks.is_empty() {
                continue;
            }
            rows.push(VlcArtistTracksRow::AlbumHeader(album.clone()));
            for (position, track) in tracks.iter().enumerate() {
                let represented_track = VlcLibraryRepresentedItem::init_with_item_and_parent(
                    VlcMediaLibraryItem::MediaItem(track.clone()),
                    VlcMediaLibraryParentGroupType::Album,
                    Some(VlcMediaLibraryItem::Album(album.clone())),
                    position as isize,
                );
                rows.push(VlcArtistTracksRow::RepresentedTrack(represented_track));
            }
        }
        rows
    }

    pub fn number_of_rows_in_table_view(&self, _table_view: &NsTableView) -> isize {
        self.rows.len() as isize
    }

    pub fn album_for_header_row(&self, row: isize) -> Option<&VlcArtistTracksTestAlbum> {
        if row < 0 || (row as usize) >= self.rows.len() {
            return None;
        }
        match &self.rows[row as usize] {
            VlcArtistTracksRow::AlbumHeader(album) => Some(album),
            VlcArtistTracksRow::RepresentedTrack(_) => None,
        }
    }

    pub fn is_header_row(&self, row: isize) -> bool {
        self.album_for_header_row(row).is_some()
    }

    pub fn title_for_row(&self, row: isize) -> &str {
        self.album_for_header_row(row)
            .map(VlcArtistTracksTestAlbum::display_string)
            .unwrap_or("")
    }

    pub fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
        let album = self.album_for_header_row(row)?;
        Some(VlcLibraryRepresentedItem::init_with_item(
            VlcMediaLibraryItem::Album(album.clone()),
            VlcMediaLibraryParentGroupType::Unknown,
        ))
    }

    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }

    pub fn represented_item_at_row(
        &self,
        row: isize,
        _table_view: &NsTableView,
    ) -> Option<&VlcLibraryRepresentedItem> {
        if row < 0 || (row as usize) >= self.rows.len() || self.is_header_row(row) {
            return None;
        }
        match &self.rows[row as usize] {
            VlcArtistTracksRow::RepresentedTrack(item) => Some(item),
            VlcArtistTracksRow::AlbumHeader(_) => None,
        }
    }

    pub fn library_item_at_row(
        &self,
        row: isize,
        table_view: &NsTableView,
    ) -> Option<&VlcMediaLibraryItem> {
        self.represented_item_at_row(row, table_view)
            .map(|represented| &represented.item)
    }

    pub fn row_for_library_item(&self, library_item: &dyn VlcMediaLibraryItemProtocol) -> isize {
        let target_id = library_item.library_id();
        for (index, row) in self.rows.iter().enumerate() {
            if let VlcArtistTracksRow::RepresentedTrack(represented) = row {
                if represented.item.library_id() == target_id {
                    return index as isize;
                }
            }
        }
        NS_NOT_FOUND
    }

    /// Validates a row index against the current snapshot using `VlcResult`.
    pub fn validate_row_index(&self, row: isize) -> VlcResult<usize> {
        if row < 0 || (row as usize) >= self.rows.len() {
            return Err(VlcError::InvalidArg(format!("row {row} out of bounds")));
        }
        Ok(row as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mixed_rows_preserve_album_and_track_context() {
        let mut source = VlcLibraryArtistTracksDataSource::new();
        let table = NsTableView::new();
        let mut first_album = artist_tracks_test_album(1, "First Album");
        let mut second_album = artist_tracks_test_album(2, "Second Album");
        let empty_album = artist_tracks_test_album(3, "Empty Album");
        let first_media = VlcArtistTracksTestMediaItem::new();
        let second_media = VlcArtistTracksTestMediaItem::new();
        let last_media = VlcArtistTracksTestMediaItem::new();
        first_album.test_media_items = vec![first_media.clone(), second_media.clone()];
        second_album.test_media_items = vec![last_media.clone()];
        source.rows = VlcLibraryArtistTracksDataSource::rows_for_albums(&[
            first_album.clone(),
            empty_album,
            second_album.clone(),
        ]);

        assert_eq!(source.number_of_rows_in_table_view(&table), 5);
        assert_eq!(
            source.current_parent_type(),
            VlcMediaLibraryParentGroupType::Album
        );
        assert!(source.is_header_row(0));
        assert!(source.is_header_row(3));
        assert_eq!(source.title_for_row(0), "First Album");
        assert_eq!(source.title_for_row(3), "Second Album");
        let header = source
            .represented_item_for_header_row(3)
            .expect("row 3 should have a header represented item");
        assert_eq!(
            header.item,
            VlcMediaLibraryItem::Album(second_album.clone())
        );
        assert_eq!(header.parent_type, VlcMediaLibraryParentGroupType::Unknown);
        assert!(source.represented_item_at_row(3, &table).is_none());
        assert!(source.library_item_at_row(3, &table).is_none());

        assert!(!source.is_header_row(1));
        assert!(!source.is_header_row(2));
        assert!(!source.is_header_row(4));
        assert_eq!(source.title_for_row(4), "");
        assert!(source.represented_item_for_header_row(4).is_none());
        assert_eq!(
            source.library_item_at_row(1, &table),
            Some(&VlcMediaLibraryItem::MediaItem(first_media))
        );
        assert_eq!(
            source.library_item_at_row(2, &table),
            Some(&VlcMediaLibraryItem::MediaItem(second_media))
        );
        assert_eq!(
            source.library_item_at_row(4, &table),
            Some(&VlcMediaLibraryItem::MediaItem(last_media))
        );

        let second_track = source
            .represented_item_at_row(2, &table)
            .expect("row 2 should have a represented track");
        assert_eq!(
            second_track.parent_item.as_ref(),
            Some(&VlcMediaLibraryItem::Album(first_album))
        );
        assert_eq!(
            second_track.parent_type,
            VlcMediaLibraryParentGroupType::Album
        );
        assert_eq!(second_track.position_in_parent, 1);

        let last_track = source
            .represented_item_at_row(4, &table)
            .expect("row 4 should have a represented track");
        assert_eq!(
            last_track.parent_item.as_ref(),
            Some(&VlcMediaLibraryItem::Album(second_album))
        );
        assert_eq!(last_track.position_in_parent, 0);
    }

    #[test]
    fn test_empty_albums_generate_no_rows() {
        let empty_album = artist_tracks_test_album(1, "Empty Album");
        assert_eq!(
            VlcLibraryArtistTracksDataSource::rows_for_albums(&[empty_album]),
            Vec::new()
        );
        assert_eq!(
            VlcLibraryArtistTracksDataSource::rows_for_albums(&[]),
            Vec::new()
        );
    }

    #[test]
    fn test_rejects_rows_outside_the_snapshot() {
        let mut source = VlcLibraryArtistTracksDataSource::new();
        let table = NsTableView::new();
        source.rows = vec![VlcArtistTracksRow::AlbumHeader(artist_tracks_test_album(
            1, "Album",
        ))];

        for invalid_row in [-1_isize, source.rows.len() as isize] {
            assert!(!source.is_header_row(invalid_row));
            assert_eq!(source.title_for_row(invalid_row), "");
            assert!(source.represented_item_for_header_row(invalid_row).is_none());
            assert!(source.represented_item_at_row(invalid_row, &table).is_none());
            assert!(source.library_item_at_row(invalid_row, &table).is_none());
            assert!(source.validate_row_index(invalid_row).is_err());
        }
    }

    #[test]
    fn test_finds_track_by_id_without_matching_album_headers() {
        let mut source = VlcLibraryArtistTracksDataSource::new();
        let album = artist_tracks_test_album(1, "Album");
        let media = VlcArtistTracksTestMediaItem::with_library_id(album.library_id());
        let track = VlcLibraryRepresentedItem::init_with_item(
            VlcMediaLibraryItem::MediaItem(media.clone()),
            VlcMediaLibraryParentGroupType::Album,
        );
        let same_track = VlcArtistTracksTestMediaItem::with_library_id(media.library_id());
        let missing_track = VlcArtistTracksTestMediaItem::with_library_id(media.library_id() + 1);

        source.rows = vec![
            VlcArtistTracksRow::AlbumHeader(album),
            VlcArtistTracksRow::RepresentedTrack(track),
        ];
        assert_eq!(source.row_for_library_item(&same_track), 1);
        assert_eq!(source.row_for_library_item(&missing_track), NS_NOT_FOUND);

        source.rows.clear();
        assert_eq!(source.row_for_library_item(&same_track), NS_NOT_FOUND);
    }
}
