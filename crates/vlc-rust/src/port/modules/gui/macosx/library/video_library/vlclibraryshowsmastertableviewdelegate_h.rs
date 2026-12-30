//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/video-library/VLCLibraryShowsMasterTableViewDelegate.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov `<esphynox@gmail.com>`
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares `VLCLibraryShowsMasterTableViewDelegate`, a subclass of
//! `VLCLibraryVideoTableViewDelegate` (which itself extends
//! `VLCLibrarySectionedTableViewDelegate` and `VLCLibraryTableViewDelegate`)
//! for the macOS library shows master table view.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Upstream relative header path in `videolan/vlc`.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/library/video-library/VLCLibraryShowsMasterTableViewDelegate.h";

/// Upstream superclass header imported by `VLCLibraryShowsMasterTableViewDelegate.h`.
pub const SUPERCLASS_HEADER_IMPORT: &str =
    "library/video-library/VLCLibraryVideoTableViewDelegate.h";

/// Default reuse identifier associated with `VLCLibraryShowsMasterTableViewDelegate`.
pub const SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER: &str =
    "VLCLibraryShowsMasterTableCellViewIdentifier";

/// Default row height (`CGFloat`) inherited from `VLCLibrarySectionedTableViewDelegate`.
pub const DEFAULT_SECTIONED_ROW_HEIGHT: f64 = 100.0;

/// Image aspect ratio mode for a library table cell view (`VLCLibraryTableCellImageAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryTableCellImageAspectRatio {
    /// Standard square/default artwork aspect ratio.
    #[default]
    Standard,
    /// Video 16:9 / widescreen artwork aspect ratio.
    Video,
}

/// Rust trait mirroring Objective-C `VLCLibraryTableCellViewProtocol`.
pub trait LibraryTableCellViewProtocol {
    /// Returns the cell reuse identifier.
    fn identifier(&self) -> &str;

    /// Returns the configured image aspect ratio.
    fn represented_image_aspect_ratio(&self) -> LibraryTableCellImageAspectRatio;

    /// Sets the represented image aspect ratio.
    fn set_represented_image_aspect_ratio(&mut self, ratio: LibraryTableCellImageAspectRatio);

    /// Returns whether mark-unplayed actions are shown on the cell.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Sets whether mark-unplayed actions are shown on the cell.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);
}

/// Pure-Rust representation of a library table cell view (`VLCLibraryTableCellView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryTableCellView {
    pub identifier: String,
    pub represented_image_aspect_ratio: LibraryTableCellImageAspectRatio,
    pub shows_mark_unplayed_actions: bool,
}

impl Default for LibraryTableCellView {
    fn default() -> Self {
        Self {
            identifier: SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            represented_image_aspect_ratio: LibraryTableCellImageAspectRatio::Standard,
            shows_mark_unplayed_actions: false,
        }
    }
}

impl LibraryTableCellView {
    /// Creates a new cell view with the provided non-empty identifier.
    pub fn new(identifier: impl Into<String>) -> VlcResult<Self> {
        let identifier = identifier.into();
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cell view identifier must not be empty".to_string(),
            ));
        }
        Ok(Self {
            identifier,
            represented_image_aspect_ratio: LibraryTableCellImageAspectRatio::Standard,
            shows_mark_unplayed_actions: false,
        })
    }
}

impl LibraryTableCellViewProtocol for LibraryTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn represented_image_aspect_ratio(&self) -> LibraryTableCellImageAspectRatio {
        self.represented_image_aspect_ratio
    }

    fn set_represented_image_aspect_ratio(&mut self, ratio: LibraryTableCellImageAspectRatio) {
        self.represented_image_aspect_ratio = ratio;
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }
}

/// Contract inherited from `VLCLibraryTableViewDelegate`,
/// `VLCLibrarySectionedTableViewDelegate`, and `VLCLibraryVideoTableViewDelegate`.
pub trait LibraryTableViewDelegate {
    /// `@property (readwrite, assign) NSString *cellViewIdentifier`
    fn cell_view_identifier(&self) -> &str;

    /// Updates `cellViewIdentifier`.
    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()>;

    /// `@property (readwrite) BOOL showsMarkUnplayedActions`
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Updates `showsMarkUnplayedActions`.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);

    /// `@property (readwrite) CGFloat rowHeight`
    fn row_height(&self) -> f64;

    /// Updates `rowHeight`, rejecting non-finite or non-positive heights.
    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()>;

    /// `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView`
    fn make_cell_view(&self) -> VlcResult<LibraryTableCellView>;

    /// `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView`
    fn configure_cell_view(&self, cell_view: &mut dyn LibraryTableCellViewProtocol);
}

/// Base delegate state corresponding to `VLCLibraryVideoTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryVideoTableViewDelegate {
    pub cell_view_identifier: String,
    pub shows_mark_unplayed_actions: bool,
    pub row_height: f64,
}

impl Default for VlcLibraryVideoTableViewDelegate {
    fn default() -> Self {
        Self {
            cell_view_identifier: String::from("VLCLibraryVideoTableCellViewIdentifier"),
            shows_mark_unplayed_actions: true,
            row_height: DEFAULT_SECTIONED_ROW_HEIGHT,
        }
    }
}

impl LibraryTableViewDelegate for VlcLibraryVideoTableViewDelegate {
    fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        let identifier = identifier.into();
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cellViewIdentifier must not be empty".to_string(),
            ));
        }
        self.cell_view_identifier = identifier;
        Ok(())
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    fn row_height(&self) -> f64 {
        self.row_height
    }

    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "rowHeight must be a finite positive value".to_string(),
            ));
        }
        self.row_height = row_height;
        Ok(())
    }

    fn make_cell_view(&self) -> VlcResult<LibraryTableCellView> {
        let mut cell = LibraryTableCellView::new(self.cell_view_identifier.clone())?;
        self.configure_cell_view(&mut cell);
        Ok(cell)
    }

    fn configure_cell_view(&self, cell_view: &mut dyn LibraryTableCellViewProtocol) {
        cell_view.set_shows_mark_unplayed_actions(self.shows_mark_unplayed_actions);
        cell_view.set_represented_image_aspect_ratio(LibraryTableCellImageAspectRatio::Video);
    }
}

/// Pure-Rust declaration of `@interface VLCLibraryShowsMasterTableViewDelegate : VLCLibraryVideoTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryShowsMasterTableViewDelegate {
    base: VlcLibraryVideoTableViewDelegate,
}

impl Default for VlcLibraryShowsMasterTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryShowsMasterTableViewDelegate {
    /// Initializes a new `VLCLibraryShowsMasterTableViewDelegate` instance.
    pub fn new() -> Self {
        Self {
            base: VlcLibraryVideoTableViewDelegate {
                cell_view_identifier: SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
                shows_mark_unplayed_actions: true,
                row_height: DEFAULT_SECTIONED_ROW_HEIGHT,
            },
        }
    }

    /// Returns an immutable reference to the superclass `VLCLibraryVideoTableViewDelegate`.
    pub fn as_super(&self) -> &VlcLibraryVideoTableViewDelegate {
        &self.base
    }

    /// Returns a mutable reference to the superclass `VLCLibraryVideoTableViewDelegate`.
    pub fn as_super_mut(&mut self) -> &mut VlcLibraryVideoTableViewDelegate {
        &mut self.base
    }

    /// Consumes `self` and returns the underlying superclass instance.
    pub fn into_super(self) -> VlcLibraryVideoTableViewDelegate {
        self.base
    }
}

impl Deref for VlcLibraryShowsMasterTableViewDelegate {
    type Target = VlcLibraryVideoTableViewDelegate;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryShowsMasterTableViewDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl LibraryTableViewDelegate for VlcLibraryShowsMasterTableViewDelegate {
    fn cell_view_identifier(&self) -> &str {
        self.base.cell_view_identifier()
    }

    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        self.base.set_cell_view_identifier(identifier)
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.base.shows_mark_unplayed_actions()
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.base.set_shows_mark_unplayed_actions(shows);
    }

    fn row_height(&self) -> f64 {
        self.base.row_height()
    }

    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        self.base.set_row_height(row_height)
    }

    fn make_cell_view(&self) -> VlcResult<LibraryTableCellView> {
        let mut cell = LibraryTableCellView::new(self.cell_view_identifier().to_string())?;
        self.configure_cell_view(&mut cell);
        Ok(cell)
    }

    fn configure_cell_view(&self, cell_view: &mut dyn LibraryTableCellViewProtocol) {
        self.base.configure_cell_view(cell_view);
        cell_view.set_represented_image_aspect_ratio(LibraryTableCellImageAspectRatio::Video);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_upstream_constants_match_header_contract() {
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/library/video-library/VLCLibraryShowsMasterTableViewDelegate.h"
        );
        assert_eq!(
            SUPERCLASS_HEADER_IMPORT,
            "library/video-library/VLCLibraryVideoTableViewDelegate.h"
        );

        let delegate = VlcLibraryShowsMasterTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER
        );
        assert!(delegate.shows_mark_unplayed_actions());
        assert_eq!(delegate.row_height(), DEFAULT_SECTIONED_ROW_HEIGHT);
    }

    #[test]
    fn make_and_configure_cell_view_sets_video_aspect_ratio() {
        let delegate = VlcLibraryShowsMasterTableViewDelegate::default();
        let cell = delegate.make_cell_view().expect("valid default identifier");
        assert_eq!(cell.identifier(), SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER);
        assert_eq!(
            cell.represented_image_aspect_ratio(),
            LibraryTableCellImageAspectRatio::Video
        );
        assert!(cell.shows_mark_unplayed_actions());

        let mut custom = LibraryTableCellView::new("CustomShowCell").expect("valid custom id");
        custom.set_represented_image_aspect_ratio(LibraryTableCellImageAspectRatio::Standard);
        delegate.configure_cell_view(&mut custom);
        assert_eq!(
            custom.represented_image_aspect_ratio(),
            LibraryTableCellImageAspectRatio::Video
        );
    }

    #[test]
    fn rejects_invalid_identifier_and_row_height() {
        let mut delegate = VlcLibraryShowsMasterTableViewDelegate::new();
        assert!(matches!(
            delegate.set_cell_view_identifier("   "),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        delegate
            .set_cell_view_identifier("ShowMasterCustomCell")
            .expect("non-empty identifier");
        delegate.set_row_height(72.0).expect("positive finite height");
        assert_eq!(delegate.cell_view_identifier(), "ShowMasterCustomCell");
        assert_eq!(delegate.row_height(), 72.0);
    }
}
