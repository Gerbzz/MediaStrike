//! Pure-Rust port of `modules/gui/macosx/library/video-library/VLCLibraryShowsMasterTableViewDelegate.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Serhii Bykov <esphynox@gmail.com>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Cell view reuse identifier configured by `VLCLibraryShowsMasterTableViewDelegate::new`.
pub const VLC_LIBRARY_SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER: &str =
    "VLCLibraryShowsMasterTableCellViewIdentifier";

/// Default cell view reuse identifier inherited from `VLCLibraryVideoTableViewDelegate`.
pub const VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCVideoLibraryTableViewCellIdentifier";

/// Default row height from `VLCUIUnits.videoLibraryTableViewRowHeight` (42 pt).
pub const VLC_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 42.0;

/// Image aspect ratio mode for a library table cell view (`VLCLibraryTableCellImageAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryTableCellImageAspectRatio {
    /// Square aspect ratio (`VLCLibraryTableCellImageAspectRatioSquare`).
    #[default]
    Square = 0,
    /// Video (widescreen) aspect ratio (`VLCLibraryTableCellImageAspectRatioVideo`).
    Video = 1,
}

/// Detail display mode for a library table cell view (`VLCLibraryTableCellDetailMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryTableCellDetailMode {
    /// Show primary item detail (`VLCLibraryTableCellDetailModePrimaryDetail`).
    #[default]
    PrimaryDetail = 0,
    /// Show media duration (`VLCLibraryTableCellDetailModeDuration`).
    Duration = 1,
}

/// Protocol interface mirroring `VLCLibraryTableCellViewProtocol` and the properties
/// mutated by `VLCLibraryTableViewDelegate::configureCellView:` and
/// `VLCLibraryShowsMasterTableViewDelegate::configureCellView:`.
pub trait VLCLibraryTableCellViewProtocol {
    fn identifier(&self) -> Option<&str>;
    fn set_identifier(&mut self, identifier: &str);
    fn set_represented_item(&mut self, represented_item: Option<String>);
    fn set_shows_mark_unplayed_button(&mut self, shows: bool);
    fn set_represented_image_aspect_ratio(&mut self, aspect_ratio: VLCLibraryTableCellImageAspectRatio);
}

/// Pure-Rust representation of `VLCLibraryTableCellView` used by table view delegates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryTableCellView {
    pub identifier: Option<String>,
    pub detail_mode: VLCLibraryTableCellDetailMode,
    pub represented_image_aspect_ratio: VLCLibraryTableCellImageAspectRatio,
    pub shows_mark_unplayed_button: bool,
    pub represented_item: Option<String>,
    pub represented_video_library_section: usize,
}

impl Default for VLCLibraryTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryTableCellView {
    /// Creates a new `VLCLibraryTableCellView` with default property values.
    pub fn new() -> Self {
        Self {
            identifier: None,
            detail_mode: VLCLibraryTableCellDetailMode::PrimaryDetail,
            represented_image_aspect_ratio: VLCLibraryTableCellImageAspectRatio::Square,
            shows_mark_unplayed_button: false,
            represented_item: None,
            represented_video_library_section: 0,
        }
    }
}

impl VLCLibraryTableCellViewProtocol for VLCLibraryTableCellView {
    fn identifier(&self) -> Option<&str> {
        self.identifier.as_deref()
    }

    fn set_identifier(&mut self, identifier: &str) {
        self.identifier = Some(identifier.to_owned());
    }

    fn set_represented_item(&mut self, represented_item: Option<String>) {
        self.represented_item = represented_item;
    }

    fn set_shows_mark_unplayed_button(&mut self, shows: bool) {
        self.shows_mark_unplayed_button = shows;
    }

    fn set_represented_image_aspect_ratio(
        &mut self,
        aspect_ratio: VLCLibraryTableCellImageAspectRatio,
    ) {
        self.represented_image_aspect_ratio = aspect_ratio;
    }
}

/// Table view delegate for the master shows list in the macOS video library
/// (`VLCLibraryShowsMasterTableViewDelegate : VLCLibraryVideoTableViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryShowsMasterTableViewDelegate {
    pub cell_view_identifier: String,
    pub row_height: f64,
    pub shows_mark_unplayed_actions: bool,
}

impl Default for VLCLibraryShowsMasterTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryShowsMasterTableViewDelegate {
    /// Initializes a new delegate matching `-[VLCLibraryShowsMasterTableViewDelegate init]`.
    ///
    /// Inherits `row_height = VLCUIUnits.videoLibraryTableViewRowHeight` (`42.0`) from
    /// `VLCLibraryVideoTableViewDelegate` and sets `cell_view_identifier` to
    /// `"VLCLibraryShowsMasterTableCellViewIdentifier"`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_LIBRARY_SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER.to_owned(),
            row_height: VLC_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
            shows_mark_unplayed_actions: false,
        }
    }

    /// Returns the configured cell view identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Updates the cell view identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) {
        self.cell_view_identifier = identifier.into();
    }

    /// Returns the configured row height in points.
    pub fn row_height(&self) -> f64 {
        self.row_height
    }

    /// Updates the row height in points.
    pub fn set_row_height(&mut self, row_height: f64) {
        self.row_height = row_height;
    }

    /// Returns whether mark-unplayed actions and cell buttons are shown.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Sets whether mark-unplayed actions and cell buttons are shown.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Creates a new `VLCLibraryTableCellView` tagged with `self.cell_view_identifier`.
    pub fn make_cell_view(&self) -> VLCLibraryTableCellView {
        let mut cell_view = VLCLibraryTableCellView::new();
        cell_view.set_identifier(&self.cell_view_identifier);
        cell_view
    }

    /// Configures a table cell view, matching
    /// `-[VLCLibraryShowsMasterTableViewDelegate configureCellView:]`:
    /// 1. Delegates to superclass (`VLCLibraryTableViewDelegate::configureCellView:`),
    ///    propagating `shows_mark_unplayed_actions` to `cell_view.shows_mark_unplayed_button`.
    /// 2. Sets `represented_image_aspect_ratio` to `VLCLibraryTableCellImageAspectRatio::Video`.
    pub fn configure_cell_view<V: VLCLibraryTableCellViewProtocol + ?Sized>(
        &self,
        cell_view: &mut V,
    ) {
        // [super configureCellView:cellView]
        cell_view.set_shows_mark_unplayed_button(self.shows_mark_unplayed_actions);

        // libraryCellView.representedImageAspectRatio = VLCLibraryTableCellImageAspectRatioVideo;
        cell_view.set_represented_image_aspect_ratio(VLCLibraryTableCellImageAspectRatio::Video);
    }

    /// Convenience helper combining `make_cell_view` and `configure_cell_view`.
    pub fn make_and_configure_cell_view(&self) -> VLCLibraryTableCellView {
        let mut cell_view = self.make_cell_view();
        self.configure_cell_view(&mut cell_view);
        cell_view
    }

    /// Validates that the delegate configuration has a non-empty identifier and a positive finite row height.
    pub fn validate(&self) -> VlcResult<()> {
        if self.cell_view_identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_view_identifier must not be empty".to_owned(),
            ));
        }
        if !self.row_height.is_finite() || self.row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "row_height must be finite and positive".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_shows_master_identifier_and_video_row_height() {
        let delegate = VLCLibraryShowsMasterTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            "VLCLibraryShowsMasterTableCellViewIdentifier"
        );
        assert_eq!(delegate.row_height(), 42.0);
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(delegate.validate().is_ok());
    }

    #[test]
    fn configure_cell_view_sets_video_aspect_ratio_and_super_properties() {
        let mut delegate = VLCLibraryShowsMasterTableViewDelegate::new();
        delegate.set_shows_mark_unplayed_actions(true);

        let mut cell_view = VLCLibraryTableCellView::new();
        assert_eq!(
            cell_view.represented_image_aspect_ratio,
            VLCLibraryTableCellImageAspectRatio::Square
        );
        assert!(!cell_view.shows_mark_unplayed_button);

        delegate.configure_cell_view(&mut cell_view);
        assert_eq!(
            cell_view.represented_image_aspect_ratio,
            VLCLibraryTableCellImageAspectRatio::Video
        );
        assert!(cell_view.shows_mark_unplayed_button);
    }

    #[test]
    fn make_and_configure_cell_view_applies_identifier_and_configuration() {
        let delegate = VLCLibraryShowsMasterTableViewDelegate::default();
        let cell_view = delegate.make_and_configure_cell_view();

        assert_eq!(
            cell_view.identifier(),
            Some(VLC_LIBRARY_SHOWS_MASTER_TABLE_CELL_VIEW_IDENTIFIER)
        );
        assert_eq!(
            cell_view.represented_image_aspect_ratio,
            VLCLibraryTableCellImageAspectRatio::Video
        );
        assert!(!cell_view.shows_mark_unplayed_button);
    }

    #[test]
    fn validate_rejects_empty_identifier_or_invalid_row_height() {
        let mut delegate = VLCLibraryShowsMasterTableViewDelegate::new();
        delegate.set_cell_view_identifier("");
        assert!(matches!(delegate.validate(), Err(VlcError::InvalidArg(_))));

        let mut delegate = VLCLibraryShowsMasterTableViewDelegate::new();
        delegate.set_row_height(0.0);
        assert!(matches!(delegate.validate(), Err(VlcError::InvalidArg(_))));
    }
}
