//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioGroupTableViewDelegate.m`
//! (and its interface in `VLCLibraryAudioGroupTableViewDelegate.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later; see upstream `COPYING`).

use crate::prelude::*;

/// Cell identifier used for album group rows in the audio library table view
/// (`VLCAudioLibraryCellIdentifier` in `VLCLibraryAlbumTableCellView.m`).
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Default cell height fallback in points (`VLCLibraryAlbumTableCellViewDefaultHeight`).
pub const VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT: f64 = 168.0;

/// Inter-cell vertical spacing inside the album tracks table view
/// (`VLCLibraryInternalMediaItemIntercellSpacing`).
pub const VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING: f64 = 2.0;

/// Standard macOS VLC UI spacing constants (`VLCUIUnits`).
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;
pub const VLC_UI_SMALL_SPACING: f64 = 4.0;

/// Represents the kind of parent library view for a `LibraryRepresentedItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryParentType {
    #[default]
    Unknown,
    Audio,
    Video,
    Playlist,
}

/// Lightweight pure-Rust representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_name: String,
    pub number_of_tracks: usize,
    pub duration: VlcTick,
    pub year: u32,
    pub explicit_height: Option<f64>,
}

impl MediaLibraryAlbum {
    pub fn new(
        library_id: i64,
        title: impl Into<String>,
        artist_name: impl Into<String>,
        number_of_tracks: usize,
    ) -> Self {
        Self {
            library_id,
            title: title.into(),
            artist_name: artist_name.into(),
            number_of_tracks,
            duration: VLC_TICK_INVALID,
            year: 0,
            explicit_height: None,
        }
    }
}

/// Prototype view metrics extracted from the XIB for computing
/// `[VLCLibraryAlbumTableCellView heightForAlbum:]`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AlbumCellLayoutMetrics {
    pub album_name_height: f64,
    pub artist_name_height: f64,
    pub artwork_height: f64,
    pub summary_height: f64,
    pub year_height: f64,
    pub internal_media_item_row_height: f64,
    pub intercell_spacing: f64,
    pub large_spacing: f64,
    pub medium_spacing: f64,
    pub small_spacing: f64,
    pub default_height: f64,
}

impl Default for AlbumCellLayoutMetrics {
    fn default() -> Self {
        Self {
            album_name_height: 22.0,
            artist_name_height: 18.0,
            artwork_height: 100.0,
            summary_height: 16.0,
            year_height: 16.0,
            internal_media_item_row_height: 24.0,
            intercell_spacing: VLC_LIBRARY_INTERNAL_MEDIA_ITEM_INTERCELL_SPACING,
            large_spacing: VLC_UI_LARGE_SPACING,
            medium_spacing: VLC_UI_MEDIUM_SPACING,
            small_spacing: VLC_UI_SMALL_SPACING,
            default_height: VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT,
        }
    }
}

/// Item returned by a library table data source for a given row
/// (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryRowItem {
    Album(MediaLibraryAlbum),
    Other {
        library_id: i64,
        display_string: String,
    },
}

/// Represented item assigned to a `VLCLibraryTableCellViewProtocol` view.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRepresentedItem {
    pub item: LibraryRowItem,
    pub parent_type: LibraryParentType,
}

/// Protocol equivalent of `VLCLibraryTableCellViewProtocol`.
pub trait LibraryTableCellViewProtocol {
    fn identifier(&self) -> &str;
    fn set_identifier(&mut self, identifier: String);
    fn represented_item(&self) -> Option<&LibraryRepresentedItem>;
    fn set_represented_item(&mut self, represented_item: LibraryRepresentedItem);
}

/// Pure-Rust representation of `VLCLibraryAlbumTableCellView`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryAlbumTableCellView {
    pub identifier: String,
    pub owner_tag: String,
    pub represented_item: Option<LibraryRepresentedItem>,
    pub shows_mark_unplayed_button: bool,
}

impl LibraryAlbumTableCellView {
    /// Mirrors `[VLCLibraryAlbumTableCellView defaultHeight]`.
    pub const fn default_height() -> f64 {
        VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
    }

    /// Mirrors `[VLCLibraryAlbumTableCellView fromNibWithOwner:owner]`.
    pub fn from_nib_with_owner(owner_tag: impl Into<String>) -> Self {
        Self {
            identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
            owner_tag: owner_tag.into(),
            represented_item: None,
            shows_mark_unplayed_button: false,
        }
    }

    /// Mirrors `[VLCLibraryAlbumTableCellView heightForAlbum:]`.
    pub fn height_for_album(album: &MediaLibraryAlbum, metrics: &AlbumCellLayoutMetrics) -> f64 {
        if let Some(explicit) = album.explicit_height {
            return explicit.max(metrics.default_height);
        }

        let artwork_and_secondary_labels_height = metrics.large_spacing
            + metrics.artwork_height
            + metrics.medium_spacing
            + metrics.summary_height
            + metrics.small_spacing
            + metrics.year_height
            + metrics.large_spacing;

        let tracks_height = (album.number_of_tracks as f64)
            * (metrics.internal_media_item_row_height + metrics.intercell_spacing);

        let title_and_table_view_height = metrics.large_spacing
            + metrics.album_name_height
            + metrics.small_spacing
            + metrics.artist_name_height
            + metrics.medium_spacing
            + tracks_height
            + metrics.large_spacing;

        title_and_table_view_height
            .max(artwork_and_secondary_labels_height)
            .max(metrics.default_height)
    }
}

impl LibraryTableCellViewProtocol for LibraryAlbumTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: String) {
        self.identifier = identifier;
    }

    fn represented_item(&self) -> Option<&LibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    fn set_represented_item(&mut self, represented_item: LibraryRepresentedItem) {
        self.represented_item = Some(represented_item);
    }
}

/// Data source interface queried by `tableView:heightOfRow:`.
pub trait LibraryAudioGroupDataSource {
    fn library_item_at_row(&self, row: isize, table_view_id: &str) -> Option<LibraryRowItem>;
}

/// Lightweight context representing an `NSTableView` passed to delegate callbacks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableViewContext {
    pub identifier: String,
    pub number_of_rows: usize,
}

impl TableViewContext {
    pub fn new(identifier: impl Into<String>, number_of_rows: usize) -> Self {
        Self {
            identifier: identifier.into(),
            number_of_rows,
        }
    }
}

/// Delegate for the audio library album-group table view
/// (`VLCLibraryAudioGroupTableViewDelegate`).
///
/// Subclasses `VLCLibraryTableViewDelegate` in Objective-C to:
/// - configure `cellViewIdentifier` to `VLCAudioLibraryCellIdentifier`,
/// - instantiate `VLCLibraryAlbumTableCellView` cells,
/// - disallow outer-row selection because selection happens inside nested album track tables,
/// - compute per-row heights dynamically for `VLCMediaLibraryAlbum` items.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryAudioGroupTableViewDelegate {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
    pub layout_metrics: AlbumCellLayoutMetrics,
}

impl Default for LibraryAudioGroupTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryAudioGroupTableViewDelegate {
    /// Mirrors `-[VLCLibraryAudioGroupTableViewDelegate init]`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
            layout_metrics: AlbumCellLayoutMetrics::default(),
        }
    }

    /// Creates a delegate with explicit album cell layout metrics.
    pub fn with_layout_metrics(layout_metrics: AlbumCellLayoutMetrics) -> Self {
        Self {
            cell_view_identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
            layout_metrics,
        }
    }

    /// Mirrors `-[VLCLibraryAudioGroupTableViewDelegate makeCellView]`.
    pub fn make_cell_view(&self) -> LibraryAlbumTableCellView {
        let mut cell =
            LibraryAlbumTableCellView::from_nib_with_owner("VLCLibraryAudioGroupTableViewDelegate");
        cell.set_identifier(self.cell_view_identifier.clone());
        cell.shows_mark_unplayed_button = self.shows_mark_unplayed_actions;
        cell
    }

    /// Mirrors `-[VLCLibraryAudioGroupTableViewDelegate tableView:shouldSelectRow:]`.
    ///
    /// Used with nested table views where the outer table view cell is a
    /// `VLCLibraryAlbumTableCellView`: outer cells must not be selected so only
    /// inner cells in the album view's track table can be selected.
    pub fn should_select_row(&self, _table_view: &TableViewContext, _row_index: isize) -> bool {
        false
    }

    /// Mirrors `-[VLCLibraryAudioGroupTableViewDelegate tableView:heightOfRow:]`.
    pub fn height_of_row(
        &self,
        table_view: &TableViewContext,
        data_source: &dyn LibraryAudioGroupDataSource,
        row: isize,
    ) -> f64 {
        match data_source.library_item_at_row(row, &table_view.identifier) {
            Some(LibraryRowItem::Album(album)) => {
                LibraryAlbumTableCellView::height_for_album(&album, &self.layout_metrics)
            }
            Some(LibraryRowItem::Other { .. }) | None => LibraryAlbumTableCellView::default_height(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioGroupDataSource {
        rows: Vec<LibraryRowItem>,
    }

    impl LibraryAudioGroupDataSource for MockAudioGroupDataSource {
        fn library_item_at_row(&self, row: isize, _table_view_id: &str) -> Option<LibraryRowItem> {
            if row < 0 {
                return None;
            }
            self.rows.get(row as usize).cloned()
        }
    }

    #[test]
    fn init_sets_audio_library_cell_identifier_and_creates_album_cell_view() {
        let delegate = LibraryAudioGroupTableViewDelegate::new();
        assert_eq!(delegate.cell_view_identifier, VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);

        let cell = delegate.make_cell_view();
        assert_eq!(cell.identifier(), VLC_AUDIO_LIBRARY_CELL_IDENTIFIER);
        assert!(cell.represented_item().is_none());
    }

    #[test]
    fn outer_rows_are_never_selectable() {
        let delegate = LibraryAudioGroupTableViewDelegate::new();
        let table = TableViewContext::new("audio_group_table", 4);

        for row in [-1, 0, 1, 2, 3] {
            assert!(!delegate.should_select_row(&table, row));
        }
    }

    #[test]
    fn height_of_row_uses_album_height_for_albums_and_default_otherwise() {
        let delegate = LibraryAudioGroupTableViewDelegate::new();
        let table = TableViewContext::new("audio_group_table", 3);

        let mut short_album = MediaLibraryAlbum::new(1, "EP", "Artist A", 1);
        short_album.explicit_height = Some(120.0);

        let mut long_album = MediaLibraryAlbum::new(2, "Double LP", "Artist B", 16);
        long_album.duration = vlc_tick_from_sec(3600);

        let data_source = MockAudioGroupDataSource {
            rows: vec![
                LibraryRowItem::Album(short_album),
                LibraryRowItem::Album(long_album.clone()),
                LibraryRowItem::Other {
                    library_id: 3,
                    display_string: "Non-album entry".to_string(),
                },
            ],
        };

        // Clamped to default height (168.0).
        assert_eq!(
            delegate.height_of_row(&table, &data_source, 0),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );

        // 16 tracks exceeds default height.
        let expected_long_height =
            LibraryAlbumTableCellView::height_for_album(&long_album, &delegate.layout_metrics);
        assert!(expected_long_height > VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT);
        assert_eq!(
            delegate.height_of_row(&table, &data_source, 1),
            expected_long_height
        );

        // Non-album and out-of-bounds rows return default height.
        assert_eq!(
            delegate.height_of_row(&table, &data_source, 2),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );
        assert_eq!(
            delegate.height_of_row(&table, &data_source, -1),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );
        assert_eq!(
            delegate.height_of_row(&table, &data_source, 99),
            VLC_LIBRARY_ALBUM_TABLE_CELL_VIEW_DEFAULT_HEIGHT
        );
    }
}
