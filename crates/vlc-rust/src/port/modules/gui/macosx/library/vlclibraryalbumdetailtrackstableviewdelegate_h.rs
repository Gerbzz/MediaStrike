//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryAlbumDetailTracksTableViewDelegate.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`; upstream VLC macOS interface module, alongside
//! `LGPL-2.1-or-later` / `GPL-2.0-or-later` project provenance).
//!
//! In upstream Objective-C, this header declares:
//! ```objc
//! #import "library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.h"
//!
//! @interface VLCLibraryAlbumDetailTracksTableViewDelegate : VLCLibraryAlbumTracksTableViewDelegate
//! @end
//! ```

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/VLCLibraryAlbumDetailTracksTableViewDelegate.h";

/// Objective-C `#import` dependency declared by this header.
pub const SUPERCLASS_HEADER_PATH: &str =
    "library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.h";

/// Objective-C class name declared by this `@interface`.
pub const DELEGATE_CLASS_NAME: &str = "VLCLibraryAlbumDetailTracksTableViewDelegate";

/// Objective-C superclass name inherited by this `@interface`.
pub const DELEGATE_SUPERCLASS_NAME: &str = "VLCLibraryAlbumTracksTableViewDelegate";

/// Pure-Rust representation of a table row view descriptor produced by the
/// album detail tracks table view delegate (`VLCLibraryTrackRowView`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryTrackRowView {
    /// Zero-based row index in the album detail tracks table.
    pub row: usize,
    /// Whether the row is currently selected.
    pub selected: bool,
    /// Whether the row is emphasized as the active/playing track.
    pub emphasized: bool,
    /// Optional track metadata snapshot associated with the row.
    pub meta: VlcMeta,
}

impl VLCLibraryTrackRowView {
    /// Creates a new row view descriptor for the given zero-based `row`.
    pub fn new(row: usize) -> Self {
        Self {
            row,
            selected: false,
            emphasized: false,
            meta: VlcMeta::new(),
        }
    }
}

/// Abstract delegate contract corresponding to the Objective-C superclass
/// `VLCLibraryAlbumTracksTableViewDelegate`.
pub trait VLCLibraryAlbumTracksTableViewDelegate {
    /// Returns the Objective-C class name of the delegate.
    fn class_name(&self) -> &'static str {
        DELEGATE_SUPERCLASS_NAME
    }

    /// Returns the row view descriptor for `row`, validating non-negative bounds.
    fn row_view_for_row(&self, row: isize) -> VlcResult<VLCLibraryTrackRowView>;

    /// Selects `row` in the table delegate.
    fn select_row(&mut self, row: isize) -> VlcResult<()>;

    /// Returns the currently selected row index, if any.
    fn selected_row(&self) -> Option<usize>;
}

/// Pure-Rust interface type corresponding to Objective-C
/// `@interface VLCLibraryAlbumDetailTracksTableViewDelegate : VLCLibraryAlbumTracksTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCLibraryAlbumDetailTracksTableViewDelegate {
    table_identifier: String,
    selected_row: Option<usize>,
    active_playing_row: Option<usize>,
}

impl VLCLibraryAlbumDetailTracksTableViewDelegate {
    /// Creates a new `VLCLibraryAlbumDetailTracksTableViewDelegate` instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a delegate bound to a specific table identifier.
    pub fn with_table_identifier(table_identifier: impl Into<String>) -> Self {
        Self {
            table_identifier: table_identifier.into(),
            selected_row: None,
            active_playing_row: None,
        }
    }

    /// Returns the bound table view identifier, if configured.
    pub fn table_identifier(&self) -> &str {
        &self.table_identifier
    }

    /// Returns the Objective-C superclass name from the `@interface` declaration.
    pub const fn superclass_name(&self) -> &'static str {
        DELEGATE_SUPERCLASS_NAME
    }

    /// Marks the currently playing row so row views can reflect emphasis state.
    pub fn set_active_playing_row(&mut self, row: Option<isize>) -> VlcResult<()> {
        match row {
            None => {
                self.active_playing_row = None;
                Ok(())
            }
            Some(idx) if idx >= 0 => {
                self.active_playing_row = Some(idx as usize);
                Ok(())
            }
            Some(idx) => Err(VlcError::InvalidArg(format!(
                "negative row index {idx} in {DELEGATE_CLASS_NAME}"
            ))),
        }
    }

    /// Returns the currently active playing row index, if any.
    pub fn active_playing_row(&self) -> Option<usize> {
        self.active_playing_row
    }

    /// Clears the current selection.
    pub fn clear_selection(&mut self) {
        self.selected_row = None;
    }
}

impl VLCLibraryAlbumTracksTableViewDelegate for VLCLibraryAlbumDetailTracksTableViewDelegate {
    fn class_name(&self) -> &'static str {
        DELEGATE_CLASS_NAME
    }

    fn row_view_for_row(&self, row: isize) -> VlcResult<VLCLibraryTrackRowView> {
        if row < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative row index {row} in {DELEGATE_CLASS_NAME}"
            )));
        }
        let idx = row as usize;
        let mut view = VLCLibraryTrackRowView::new(idx);
        view.selected = self.selected_row == Some(idx);
        view.emphasized = self.active_playing_row == Some(idx);
        Ok(view)
    }

    fn select_row(&mut self, row: isize) -> VlcResult<()> {
        if row < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative row index {row} in {DELEGATE_CLASS_NAME}"
            )));
        }
        self.selected_row = Some(row as usize);
        Ok(())
    }

    fn selected_row(&self) -> Option<usize> {
        self.selected_row
    }
}

impl fmt::Display for VLCLibraryAlbumDetailTracksTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{DELEGATE_CLASS_NAME} : {DELEGATE_SUPERCLASS_NAME} (table={:?}, selected={:?})",
            self.table_identifier, self.selected_row
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_provenance_and_inheritance_metadata() {
        let delegate = VLCLibraryAlbumDetailTracksTableViewDelegate::new();
        assert_eq!(delegate.class_name(), "VLCLibraryAlbumDetailTracksTableViewDelegate");
        assert_eq!(delegate.superclass_name(), "VLCLibraryAlbumTracksTableViewDelegate");
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/VLCLibraryAlbumDetailTracksTableViewDelegate.h"
        );
        assert_eq!(
            SUPERCLASS_HEADER_PATH,
            "library/audio-library/VLCLibraryAlbumTracksTableViewDelegate.h"
        );
    }

    #[test]
    fn row_view_reflects_selection_and_playing_state() {
        let mut delegate = VLCLibraryAlbumDetailTracksTableViewDelegate::with_table_identifier(
            "VLCLibraryAlbumDetailTracksTableView",
        );
        assert_eq!(delegate.table_identifier(), "VLCLibraryAlbumDetailTracksTableView");
        assert_eq!(delegate.selected_row(), None);

        delegate.select_row(2).expect("valid row index");
        delegate
            .set_active_playing_row(Some(2))
            .expect("valid playing row");

        let selected_view = delegate.row_view_for_row(2).expect("valid row view");
        assert_eq!(selected_view.row, 2);
        assert!(selected_view.selected);
        assert!(selected_view.emphasized);

        let other_view = delegate.row_view_for_row(0).expect("valid row view");
        assert_eq!(other_view.row, 0);
        assert!(!other_view.selected);
        assert!(!other_view.emphasized);

        delegate.clear_selection();
        assert_eq!(delegate.selected_row(), None);
    }

    #[test]
    fn negative_row_indices_return_invalid_arg() {
        let mut delegate = VLCLibraryAlbumDetailTracksTableViewDelegate::new();
        assert!(matches!(delegate.row_view_for_row(-1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(delegate.select_row(-3), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            delegate.set_active_playing_row(Some(-1)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
