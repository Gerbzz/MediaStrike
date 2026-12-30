//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryAlbumDetailTracksTableViewDelegate.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryAlbumDetailTracksTableViewDelegate.m`
//!   (and `VLCLibraryAlbumDetailTracksTableViewDelegate.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (with MediaStrike `vlc-rust` crate provenance
//!   LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the `NSTableViewDelegate` subclass used for album-detail track
//! listings, overriding `tableView:rowViewForRow:` to supply a freshly
//! allocated `VLCLibraryTrackRowView` for each row while preserving the
//! inherited `VLCLibraryAlbumTracksTableViewDelegate` song-cell configuration.

use crate::prelude::*;

/// Default cell identifier inherited from `VLCLibraryAlbumTracksTableViewDelegate`
/// (`VLCAudioLibrarySongCellIdentifier` in `VLCLibrarySongTableCellView.m`).
pub const VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Lightweight descriptor mirroring the `NSTableView *` argument passed to
/// `-[VLCLibraryAlbumDetailTracksTableViewDelegate tableView:rowViewForRow:]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTableViewRef {
    /// Optional table view identifier.
    pub identifier: Option<String>,
    /// Number of rows currently hosted by the table view.
    pub row_count: usize,
}

impl VlcTableViewRef {
    /// Creates a new table view reference with an optional identifier and row count.
    pub fn new(identifier: Option<String>, row_count: usize) -> Self {
        Self {
            identifier,
            row_count,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryTrackRowView` (`NSTableRowView` subclass),
/// instantiated by `tableView:rowViewForRow:`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryTrackRowView {
    /// Whether this row is currently selected (`NSTableRowView.selected`).
    pub selected: bool,
    /// Whether the row draws in emphasized selection style (`NSTableRowView.emphasized`).
    pub emphasized: bool,
    /// Whether the view uses flipped coordinates (`NSView.isFlipped`).
    pub flipped: bool,
}

impl VlcLibraryTrackRowView {
    /// Allocates and initializes a default `VlcLibraryTrackRowView`, matching
    /// `[[VLCLibraryTrackRowView alloc] init]`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Pure-Rust port of `VLCLibraryAlbumDetailTracksTableViewDelegate`
/// (subclass of `VLCLibraryAlbumTracksTableViewDelegate` / `VLCLibraryTableViewDelegate`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryAlbumDetailTracksTableViewDelegate {
    /// Inherited `VLCLibraryTableViewDelegate.cellViewIdentifier`, initialized to
    /// `VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER` by `VLCLibraryAlbumTracksTableViewDelegate`.
    pub cell_view_identifier: String,
    /// Inherited `VLCLibraryTableViewDelegate.showsMarkUnplayedActions` flag.
    pub shows_mark_unplayed_actions: bool,
}

impl Default for VlcLibraryAlbumDetailTracksTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryAlbumDetailTracksTableViewDelegate {
    /// Initializes a new `VlcLibraryAlbumDetailTracksTableViewDelegate` with
    /// the inherited `VLCAudioLibrarySongCellIdentifier` cell view identifier.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
        }
    }

    /// Returns the configured cell view reuse identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Updates the cell view reuse identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.cell_view_identifier = identifier.into();
    }

    /// Port of `-[VLCLibraryAlbumDetailTracksTableViewDelegate tableView:rowViewForRow:]`.
    ///
    /// Upstream unconditionally allocates and returns a new `VLCLibraryTrackRowView`.
    pub fn row_view_for_row(
        &self,
        _table_view: &VlcTableViewRef,
        _row: isize,
    ) -> VlcLibraryTrackRowView {
        VlcLibraryTrackRowView::new()
    }

    /// Checked variant of [`Self::row_view_for_row`] that rejects negative row indices.
    pub fn try_row_view_for_row(
        &self,
        table_view: &VlcTableViewRef,
        row: isize,
    ) -> VlcResult<VlcLibraryTrackRowView> {
        if row < 0 {
            return Err(VlcError::InvalidArg(format!(
                "table row index must be non-negative, got {row}"
            )));
        }
        Ok(self.row_view_for_row(table_view, row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initializes_inherited_song_cell_identifier() {
        let delegate = VlcLibraryAlbumDetailTracksTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions);
        assert_eq!(delegate, VlcLibraryAlbumDetailTracksTableViewDelegate::default());
    }

    #[test]
    fn row_view_for_row_returns_fresh_track_row_view() {
        let delegate = VlcLibraryAlbumDetailTracksTableViewDelegate::new();
        let table = VlcTableViewRef::new(Some("AlbumDetailTracksTable".to_string()), 12);

        let row0 = delegate.row_view_for_row(&table, 0);
        let row5 = delegate.row_view_for_row(&table, 5);

        assert_eq!(row0, VlcLibraryTrackRowView::new());
        assert_eq!(row5, VlcLibraryTrackRowView::new());
        assert!(!row0.selected);
        assert!(!row0.emphasized);
        assert!(!row0.flipped);
    }

    #[test]
    fn try_row_view_for_row_validates_negative_row() {
        let delegate = VlcLibraryAlbumDetailTracksTableViewDelegate::new();
        let table = VlcTableViewRef::default();

        let err = delegate.try_row_view_for_row(&table, -1).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let ok = delegate.try_row_view_for_row(&table, 3).unwrap();
        assert_eq!(ok, VlcLibraryTrackRowView::new());
    }

    #[test]
    fn cell_view_identifier_can_be_reassigned() {
        let mut delegate = VlcLibraryAlbumDetailTracksTableViewDelegate::new();
        delegate.set_cell_view_identifier("CustomTrackCell");
        assert_eq!(delegate.cell_view_identifier(), "CustomTrackCell");
    }
}
