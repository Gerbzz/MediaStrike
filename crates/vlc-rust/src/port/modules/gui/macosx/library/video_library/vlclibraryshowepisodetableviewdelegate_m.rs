//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/video-library/VLCLibraryShowEpisodeTableViewDelegate.m`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! Upstream provenance: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), mirroring `VLCLibraryShowEpisodeTableViewDelegate`
//! from the macOS X interface module.

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Default cell view reuse identifier set in `-[VLCLibraryShowEpisodeTableViewDelegate init]`.
pub const SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER: &str =
    "VLCLibraryShowEpisodeTableCellViewIdentifier";

/// Nib name loaded by `-[VLCLibraryShowEpisodeTableViewDelegate makeCellView]`.
pub const VIDEO_LIBRARY_TABLE_CELL_VIEW_NIB_NAME: &str = "VLCLibraryVideoTableCellView";

/// Objective-C class name expected for the instantiated cell view.
pub const VIDEO_LIBRARY_TABLE_CELL_VIEW_CLASS_NAME: &str = "VLCLibraryTableCellView";

/// Inherited row height from `VLCLibraryVideoTableViewDelegate`
/// (`VLCUIUnits.videoLibraryTableViewRowHeight = 42`).
pub const VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 42.0;

/// Detail display mode for a library table cell view
/// (mirrors `VLCLibraryTableCellDetailMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u64)]
pub enum VlcLibraryTableCellDetailMode {
    #[default]
    PrimaryDetail = 0,
    Duration = 1,
}

/// Thumbnail image aspect ratio mode for a library table cell view
/// (mirrors `VLCLibraryTableCellImageAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u64)]
pub enum VlcLibraryTableCellImageAspectRatio {
    #[default]
    Square = 0,
    Video = 1,
}

/// Protocol contract for table cell views configured by library table delegates
/// (mirrors `VLCLibraryTableCellViewProtocol`).
pub trait VlcLibraryTableCellViewProtocol {
    fn set_represented_item_id(&mut self, represented_item_id: Option<String>);
    fn represented_item_id(&self) -> Option<&str>;
}

/// Pure-Rust representation of `VLCLibraryTableCellView` instantiated from nib
/// `"VLCLibraryVideoTableCellView"`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableCellView {
    pub identifier: String,
    pub nib_name: String,
    pub class_name: String,
    pub owner_class_name: String,
    pub detail_mode: VlcLibraryTableCellDetailMode,
    pub represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio,
    pub shows_mark_unplayed_button: bool,
    pub represented_item_id: Option<String>,
    pub represented_video_library_section: usize,
}

impl VlcLibraryTableCellView {
    /// Mirrors `+[NSView fromNibNamed:withClass:withOwner:]` for `VLCLibraryTableCellView`.
    pub fn from_nib_named(
        nib_name: impl Into<String>,
        class_name: impl Into<String>,
        owner_class_name: impl Into<String>,
    ) -> Self {
        Self {
            identifier: String::new(),
            nib_name: nib_name.into(),
            class_name: class_name.into(),
            owner_class_name: owner_class_name.into(),
            detail_mode: VlcLibraryTableCellDetailMode::PrimaryDetail,
            represented_image_aspect_ratio: VlcLibraryTableCellImageAspectRatio::Square,
            shows_mark_unplayed_button: false,
            represented_item_id: None,
            represented_video_library_section: 0,
        }
    }
}

impl Default for VlcLibraryTableCellView {
    fn default() -> Self {
        Self::from_nib_named(
            VIDEO_LIBRARY_TABLE_CELL_VIEW_NIB_NAME,
            VIDEO_LIBRARY_TABLE_CELL_VIEW_CLASS_NAME,
            "VLCLibraryShowEpisodeTableViewDelegate",
        )
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibraryTableCellView {
    fn set_represented_item_id(&mut self, represented_item_id: Option<String>) {
        self.represented_item_id = represented_item_id;
    }

    fn represented_item_id(&self) -> Option<&str> {
        self.represented_item_id.as_deref()
    }
}

/// Table view delegate for show episode rows in the macOS video library
/// (mirrors `VLCLibraryShowEpisodeTableViewDelegate : VLCLibraryVideoTableViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryShowEpisodeTableViewDelegate {
    cell_view_identifier: String,
    row_height: f64,
    shows_mark_unplayed_actions: bool,
}

impl VlcLibraryShowEpisodeTableViewDelegate {
    /// Creates a new `VlcLibraryShowEpisodeTableViewDelegate` matching `-[init]`.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            row_height: VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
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

    /// Returns the inherited video library table row height.
    pub fn row_height(&self) -> f64 {
        self.row_height
    }

    /// Updates the row height.
    pub fn set_row_height(&mut self, row_height: f64) {
        self.row_height = row_height;
    }

    /// Returns whether mark-unplayed actions are shown for rows.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Sets whether mark-unplayed actions are shown for rows.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Instantiates a show episode table cell view from `"VLCLibraryVideoTableCellView"`
    /// with class `VLCLibraryTableCellView` and `self` as owner, mirroring `-makeCellView`.
    pub fn make_cell_view(&self) -> VlcLibraryTableCellView {
        let mut cell = VlcLibraryTableCellView::from_nib_named(
            VIDEO_LIBRARY_TABLE_CELL_VIEW_NIB_NAME,
            VIDEO_LIBRARY_TABLE_CELL_VIEW_CLASS_NAME,
            "VLCLibraryShowEpisodeTableViewDelegate",
        );
        cell.identifier = self.cell_view_identifier.clone();
        cell
    }

    /// Configures a cell view for show episode display by setting `detail_mode`
    /// to `VlcLibraryTableCellDetailMode::Duration`, mirroring `-configureCellView:`.
    pub fn configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellView) {
        cell_view.detail_mode = VlcLibraryTableCellDetailMode::Duration;
    }

    /// Validates that `cell_view` is an instance of `VLCLibraryTableCellView`
    /// before configuring it.
    pub fn try_configure_cell_view(&self, cell_view: &mut VlcLibraryTableCellView) -> VlcResult<()> {
        if cell_view.class_name != VIDEO_LIBRARY_TABLE_CELL_VIEW_CLASS_NAME {
            return Err(VlcError::InvalidArg(format!(
                "expected cell view class `{VIDEO_LIBRARY_TABLE_CELL_VIEW_CLASS_NAME}`, got `{}`",
                cell_view.class_name
            )));
        }
        self.configure_cell_view(cell_view);
        Ok(())
    }

    /// Convenience helper that constructs and configures a show episode cell view.
    pub fn make_and_configure_cell_view(&self) -> VlcLibraryTableCellView {
        let mut cell = self.make_cell_view();
        self.configure_cell_view(&mut cell);
        cell
    }
}

impl Default for VlcLibraryShowEpisodeTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcLibraryShowEpisodeTableViewDelegate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryShowEpisodeTableViewDelegate(identifier={}, row_height={})",
            self.cell_view_identifier, self.row_height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_episode_cell_identifier_and_inherited_row_height() {
        let delegate = VlcLibraryShowEpisodeTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            "VLCLibraryShowEpisodeTableCellViewIdentifier"
        );
        assert_eq!(delegate.row_height(), 42.0);
        assert!(!delegate.shows_mark_unplayed_actions());
    }

    #[test]
    fn make_cell_view_uses_video_table_cell_nib_and_delegate_identifier() {
        let delegate = VlcLibraryShowEpisodeTableViewDelegate::default();
        let cell = delegate.make_cell_view();

        assert_eq!(cell.nib_name, "VLCLibraryVideoTableCellView");
        assert_eq!(cell.class_name, "VLCLibraryTableCellView");
        assert_eq!(cell.owner_class_name, "VLCLibraryShowEpisodeTableViewDelegate");
        assert_eq!(cell.identifier, SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER);
        assert_eq!(cell.detail_mode, VlcLibraryTableCellDetailMode::PrimaryDetail);
    }

    #[test]
    fn configure_cell_view_sets_duration_detail_mode() {
        let delegate = VlcLibraryShowEpisodeTableViewDelegate::new();
        let mut cell = delegate.make_cell_view();
        assert_eq!(cell.detail_mode, VlcLibraryTableCellDetailMode::PrimaryDetail);

        delegate.configure_cell_view(&mut cell);
        assert_eq!(cell.detail_mode, VlcLibraryTableCellDetailMode::Duration);
    }

    #[test]
    fn try_configure_cell_view_rejects_unexpected_class_and_protocol_updates_item() {
        let delegate = VlcLibraryShowEpisodeTableViewDelegate::new();
        let mut valid_cell = delegate.make_and_configure_cell_view();
        assert_eq!(valid_cell.detail_mode, VlcLibraryTableCellDetailMode::Duration);

        valid_cell.set_represented_item_id(Some("episode-s01e01".to_string()));
        assert_eq!(valid_cell.represented_item_id(), Some("episode-s01e01"));

        let mut wrong_class = VlcLibraryTableCellView::from_nib_named(
            "OtherNib",
            "OtherTableCellView",
            "OtherDelegate",
        );
        let err = delegate
            .try_configure_cell_view(&mut wrong_class)
            .expect_err("wrong class name must fail validation");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
