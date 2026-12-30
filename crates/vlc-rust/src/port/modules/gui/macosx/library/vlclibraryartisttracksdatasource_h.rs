//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/VLCLibraryArtistTracksDataSource.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Defines [`VlcLibraryArtistTracksDataSource`], a sectioned table-view data
//! source representing an artist's albums and tracks as a flat list of album
//! header rows interleaved with represented track rows.

use crate::prelude::*;

/// Parent group category for a represented media library item
/// (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    AudioLibrary,
    VideoLibrary,
}

/// Common interface shared by media library items (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Pure-Rust representation of a media library track (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub track_number: u32,
    pub disc_number: u32,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            track_number: 0,
            disc_number: 0,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Pure-Rust representation of a media library album (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_name: String,
    pub year: i32,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            artist_name: String::new(),
            year: 0,
            media_items,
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
}

/// Polymorphic media library item returned by table-view row lookups
/// (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMediaLibraryItem {
    Album(VlcMediaLibraryAlbum),
    MediaItem(VlcMediaLibraryMediaItem),
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        match self {
            Self::Album(album) => album.library_id(),
            Self::MediaItem(item) => item.library_id(),
        }
    }

    fn display_string(&self) -> &str {
        match self {
            Self::Album(album) => album.display_string(),
            Self::MediaItem(item) => item.display_string(),
        }
    }
}

/// Wrapper pairing a library item with its parent context and position
/// (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
    pub parent_album: Option<VlcMediaLibraryAlbum>,
    pub position_in_parent: usize,
}

impl VlcLibraryRepresentedItem {
    pub fn with_parent_album(
        item: VlcMediaLibraryMediaItem,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_album: VlcMediaLibraryAlbum,
        position_in_parent: usize,
    ) -> Self {
        Self {
            item: VlcMediaLibraryItem::MediaItem(item),
            parent_type,
            parent_album: Some(parent_album),
            position_in_parent,
        }
    }

    pub fn for_header_album(
        album: VlcMediaLibraryAlbum,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            item: VlcMediaLibraryItem::Album(album),
            parent_type,
            parent_album: None,
            position_in_parent: 0,
        }
    }
}

/// Entry stored in `VLCLibraryArtistTracksDataSource.rows`.
#[derive(Debug, Clone, PartialEq)]
pub enum ArtistTracksRow {
    AlbumHeader(VlcMediaLibraryAlbum),
    Track(VlcLibraryRepresentedItem),
}

/// Sectioned table-view data-source contract
/// (`@protocol VLCLibrarySectionedTableViewDataSource`).
pub trait VlcLibrarySectionedTableViewDataSource {
    fn number_of_rows(&self) -> usize;
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
    fn is_header_row(&self, row: isize) -> bool;
    fn title_for_row(&self, row: isize) -> String;
    fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem>;
    fn represented_item_at_row(&self, row: isize) -> Option<&VlcLibraryRepresentedItem>;
    fn library_item_at_row(&self, row: isize) -> Option<VlcMediaLibraryItem>;
    fn row_for_library_item(&self, library_id: i64) -> Option<usize>;
}

/// Data source backing an artist's sectioned album/track table view
/// (`@interface VLCLibraryArtistTracksDataSource`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcLibraryArtistTracksDataSource {
    /// Nullable array of interleaved album headers and represented track items
    /// (`@property (nonatomic, copy, nullable) NSArray *rows`).
    pub rows: Option<Vec<ArtistTracksRow>>,
}

impl VlcLibraryArtistTracksDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_rows(rows: Option<Vec<ArtistTracksRow>>) -> Self {
        Self { rows }
    }

    pub fn rows(&self) -> Option<&[ArtistTracksRow]> {
        self.rows.as_deref()
    }

    pub fn set_rows(&mut self, rows: Option<Vec<ArtistTracksRow>>) {
        self.rows = rows;
    }

    /// Builds flat sectioned rows for the supplied albums
    /// (`+ (NSArray *)rowsForAlbums:(nullable NSArray<VLCMediaLibraryAlbum *> *)albums`).
    ///
    /// Albums with no tracks are skipped. Each non-empty album emits an
    /// [`ArtistTracksRow::AlbumHeader`] followed by one
    /// [`ArtistTracksRow::Track`] per track in album order.
    pub fn rows_for_albums(albums: Option<&[VlcMediaLibraryAlbum]>) -> Vec<ArtistTracksRow> {
        let Some(albums) = albums else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for album in albums {
            if album.media_items.is_empty() {
                continue;
            }
            rows.push(ArtistTracksRow::AlbumHeader(album.clone()));
            for (position, track) in album.media_items.iter().enumerate() {
                let represented = VlcLibraryRepresentedItem::with_parent_album(
                    track.clone(),
                    VlcMediaLibraryParentGroupType::Album,
                    album.clone(),
                    position,
                );
                rows.push(ArtistTracksRow::Track(represented));
            }
        }
        rows
    }

    /// Returns the album if `row` is a valid header row index.
    pub fn album_for_header_row(&self, row: isize) -> Option<&VlcMediaLibraryAlbum> {
        if row < 0 {
            return None;
        }
        let rows = self.rows.as_deref()?;
        match rows.get(row as usize)? {
            ArtistTracksRow::AlbumHeader(album) => Some(album),
            ArtistTracksRow::Track(_) => None,
        }
    }
}

impl VlcLibrarySectionedTableViewDataSource for VlcLibraryArtistTracksDataSource {
    fn number_of_rows(&self) -> usize {
        self.rows.as_ref().map_or(0, Vec::len)
    }

    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }

    fn is_header_row(&self, row: isize) -> bool {
        self.album_for_header_row(row).is_some()
    }

    fn title_for_row(&self, row: isize) -> String {
        self.album_for_header_row(row)
            .map(|album| album.display_string().to_owned())
            .unwrap_or_default()
    }

    fn represented_item_for_header_row(&self, row: isize) -> Option<VlcLibraryRepresentedItem> {
        self.album_for_header_row(row).map(|album| {
            VlcLibraryRepresentedItem::for_header_album(
                album.clone(),
                VlcMediaLibraryParentGroupType::Unknown,
            )
        })
    }

    fn represented_item_at_row(&self, row: isize) -> Option<&VlcLibraryRepresentedItem> {
        if row < 0 || self.is_header_row(row) {
            return None;
        }
        let rows = self.rows.as_deref()?;
        match rows.get(row as usize)? {
            ArtistTracksRow::Track(represented) => Some(represented),
            ArtistTracksRow::AlbumHeader(_) => None,
        }
    }

    fn library_item_at_row(&self, row: isize) -> Option<VlcMediaLibraryItem> {
        self.represented_item_at_row(row)
            .map(|represented| represented.item.clone())
    }

    fn row_for_library_item(&self, library_id: i64) -> Option<usize> {
        self.rows.as_deref()?.iter().position(|row| match row {
            ArtistTracksRow::Track(represented) => represented.item.library_id() == library_id,
            ArtistTracksRow::AlbumHeader(_) => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_albums() -> Vec<VlcMediaLibraryAlbum> {
        let mut t1 = VlcMediaLibraryMediaItem::new(101, "Opening");
        t1.duration = vlc_tick_from_sec(180);
        let mut t2 = VlcMediaLibraryMediaItem::new(102, "Finale");
        t2.duration = vlc_tick_from_sec(240);

        let empty_album = VlcMediaLibraryAlbum::new(1, "Empty Album", Vec::new());
        let filled_album = VlcMediaLibraryAlbum::new(2, "Debut LP", vec![t1, t2]);
        vec![empty_album, filled_album]
    }

    #[test]
    fn rows_for_albums_handles_none_and_skips_empty_albums() {
        assert!(VlcLibraryArtistTracksDataSource::rows_for_albums(None).is_empty());

        let albums = sample_albums();
        let rows = VlcLibraryArtistTracksDataSource::rows_for_albums(Some(&albums));
        assert_eq!(rows.len(), 3);
        assert!(matches!(rows[0], ArtistTracksRow::AlbumHeader(ref a) if a.library_id == 2));
        assert!(matches!(
            rows[1],
            ArtistTracksRow::Track(ref r)
                if r.item.library_id() == 101
                    && r.position_in_parent == 0
                    && r.parent_type == VlcMediaLibraryParentGroupType::Album
        ));
        assert!(matches!(
            rows[2],
            ArtistTracksRow::Track(ref r) if r.item.library_id() == 102 && r.position_in_parent == 1
        ));
    }

    #[test]
    fn sectioned_queries_and_bounds_behave_faithfully() {
        let albums = sample_albums();
        let rows = VlcLibraryArtistTracksDataSource::rows_for_albums(Some(&albums));
        let ds = VlcLibraryArtistTracksDataSource::with_rows(Some(rows));

        assert_eq!(ds.number_of_rows(), 3);
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::Album
        );
        assert!(ds.is_header_row(0));
        assert!(!ds.is_header_row(1));
        assert!(!ds.is_header_row(-1));
        assert!(!ds.is_header_row(99));

        assert_eq!(ds.title_for_row(0), "Debut LP");
        assert_eq!(ds.title_for_row(1), "");
        assert_eq!(ds.title_for_row(-1), "");

        let header = ds.represented_item_for_header_row(0).expect("header row");
        assert_eq!(header.item.library_id(), 2);
        assert_eq!(header.parent_type, VlcMediaLibraryParentGroupType::Unknown);
        assert!(ds.represented_item_for_header_row(1).is_none());

        assert!(ds.represented_item_at_row(0).is_none());
        let track_item = ds.library_item_at_row(2).expect("track at row 2");
        assert_eq!(track_item.library_id(), 102);
        assert_eq!(track_item.display_string(), "Finale");

        assert_eq!(ds.row_for_library_item(101), Some(1));
        assert_eq!(ds.row_for_library_item(2), None);
    }

    #[test]
    fn empty_data_source_returns_safe_defaults() {
        let mut ds = VlcLibraryArtistTracksDataSource::new();
        assert_eq!(ds.number_of_rows(), 0);
        assert!(ds.rows().is_none());
        assert!(!ds.is_header_row(0));
        assert!(ds.library_item_at_row(0).is_none());
        assert!(ds.row_for_library_item(101).is_none());

        ds.set_rows(Some(Vec::new()));
        assert_eq!(ds.rows().map(<[ArtistTracksRow]>::len), Some(0));
    }
}
