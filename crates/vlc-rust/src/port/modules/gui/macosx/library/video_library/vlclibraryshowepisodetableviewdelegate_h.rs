//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/video-library/VLCLibraryShowEpisodeTableViewDelegate.h`.
//!
//! Upstream source:
//! `modules/gui/macosx/library/video-library/VLCLibraryShowEpisodeTableViewDelegate.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Default cell-view reuse identifier associated with
/// `VLCLibraryShowEpisodeTableViewDelegate`.
pub const VLC_LIBRARY_SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER: &str =
    "VLCLibraryShowEpisodeTableCellViewIdentifier";

/// Default Nib name used when instantiating video/episode library table cells.
pub const VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB_NAME: &str = "VLCLibraryVideoTableCellView";

/// Detail display mode for `VLCLibraryTableCellView` rows.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryTableCellDetailMode {
    #[default]
    Unspecified,
    Duration,
    ItemCount,
}

/// Pure-Rust mirror of Cocoa `@protocol VLCLibraryTableCellViewProtocol`
/// inherited from `VLCLibraryTableViewDelegate.h`.
pub trait LibraryTableCellViewProtocol {
    fn identifier(&self) -> &str;
    fn detail_mode(&self) -> LibraryTableCellDetailMode;
    fn set_detail_mode(&mut self, mode: LibraryTableCellDetailMode);
    fn duration(&self) -> VlcTick;
    fn set_duration(&mut self, duration: VlcTick);
}

/// Pure-Rust representation of `VLCLibraryTableCellView` created and configured
/// by `VLCLibraryShowEpisodeTableViewDelegate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryTableCellView {
    pub nib_name: String,
    pub identifier: String,
    pub detail_mode: LibraryTableCellDetailMode,
    pub duration: VlcTick,
}

impl LibraryTableCellView {
    /// Creates a new cell view from the given Nib name and reuse identifier.
    pub fn from_nib(nib_name: impl Into<String>, identifier: impl Into<String>) -> Self {
        Self {
            nib_name: nib_name.into(),
            identifier: identifier.into(),
            detail_mode: LibraryTableCellDetailMode::Unspecified,
            duration: VLC_TICK_INVALID,
        }
    }
}

impl LibraryTableCellViewProtocol for LibraryTableCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn detail_mode(&self) -> LibraryTableCellDetailMode {
        self.detail_mode
    }

    fn set_detail_mode(&mut self, mode: LibraryTableCellDetailMode) {
        self.detail_mode = mode;
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }

    fn set_duration(&mut self, duration: VlcTick) {
        self.duration = duration;
    }
}

/// Interface contract inherited from `VLCLibraryTableViewDelegate` and
/// `VLCLibraryVideoTableViewDelegate` (`<NSTableViewDelegate>`).
pub trait LibraryTableViewDelegate<C: LibraryTableCellViewProtocol = LibraryTableCellView> {
    fn cell_view_identifier(&self) -> &str;
    fn set_cell_view_identifier(&mut self, identifier: String) -> VlcResult<()>;
    fn shows_mark_unplayed_actions(&self) -> bool;
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);
    fn make_cell_view(&self) -> C;
    fn configure_cell_view(&self, cell_view: &mut C);
}

/// Interface contract inherited from `VLCLibrarySectionedTableViewDelegate`.
pub trait LibrarySectionedTableViewDelegate<C: LibraryTableCellViewProtocol = LibraryTableCellView>:
    LibraryTableViewDelegate<C>
{
    fn row_height(&self) -> f64;
    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()>;
}

/// Pure-Rust port of
/// `@interface VLCLibraryShowEpisodeTableViewDelegate : VLCLibraryVideoTableViewDelegate`
/// declared in
/// `modules/gui/macosx/library/video-library/VLCLibraryShowEpisodeTableViewDelegate.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryShowEpisodeTableViewDelegate {
    cell_view_identifier: String,
    shows_mark_unplayed_actions: bool,
    row_height: f64,
}

impl Default for VLCLibraryShowEpisodeTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryShowEpisodeTableViewDelegate {
    /// Initializes a `VLCLibraryShowEpisodeTableViewDelegate` with its
    /// show-episode table cell view identifier and default Cocoa state.
    pub fn new() -> Self {
        Self {
            cell_view_identifier: VLC_LIBRARY_SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER.to_string(),
            shows_mark_unplayed_actions: false,
            row_height: 0.0,
        }
    }

    /// Returns the non-null `cellViewIdentifier` property.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Updates `cellViewIdentifier`, enforcing `NS_ASSUME_NONNULL_BEGIN` by
    /// rejecting empty identifiers.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        let identifier = identifier.into();
        if identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cellViewIdentifier must not be empty".to_string(),
            ));
        }
        self.cell_view_identifier = identifier;
        Ok(())
    }

    /// Returns the `showsMarkUnplayedActions` property.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Sets the `showsMarkUnplayedActions` property.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Returns the `rowHeight` property inherited from
    /// `VLCLibrarySectionedTableViewDelegate`.
    pub fn row_height(&self) -> f64 {
        self.row_height
    }

    /// Updates `rowHeight`, rejecting non-finite or negative `CGFloat` values.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height < 0.0 {
            return Err(VlcError::InvalidArg(
                "rowHeight must be finite and non-negative".to_string(),
            ));
        }
        self.row_height = row_height;
        Ok(())
    }

    /// Instantiates a `LibraryTableCellView` using the video library cell Nib
    /// and this delegate's `cellViewIdentifier`.
    pub fn make_cell_view(&self) -> LibraryTableCellView {
        LibraryTableCellView::from_nib(
            VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB_NAME,
            self.cell_view_identifier.as_str(),
        )
    }

    /// Configures a `LibraryTableCellViewProtocol` instance for show episodes
    /// by setting `detailMode` to `Duration`.
    pub fn configure_cell_view<C: LibraryTableCellViewProtocol + ?Sized>(&self, cell_view: &mut C) {
        cell_view.set_detail_mode(LibraryTableCellDetailMode::Duration);
    }
}

impl LibraryTableViewDelegate<LibraryTableCellView> for VLCLibraryShowEpisodeTableViewDelegate {
    fn cell_view_identifier(&self) -> &str {
        VLCLibraryShowEpisodeTableViewDelegate::cell_view_identifier(self)
    }

    fn set_cell_view_identifier(&mut self, identifier: String) -> VlcResult<()> {
        VLCLibraryShowEpisodeTableViewDelegate::set_cell_view_identifier(self, identifier)
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        VLCLibraryShowEpisodeTableViewDelegate::shows_mark_unplayed_actions(self)
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        VLCLibraryShowEpisodeTableViewDelegate::set_shows_mark_unplayed_actions(self, shows);
    }

    fn make_cell_view(&self) -> LibraryTableCellView {
        VLCLibraryShowEpisodeTableViewDelegate::make_cell_view(self)
    }

    fn configure_cell_view(&self, cell_view: &mut LibraryTableCellView) {
        VLCLibraryShowEpisodeTableViewDelegate::configure_cell_view(self, cell_view);
    }
}

impl LibrarySectionedTableViewDelegate<LibraryTableCellView>
    for VLCLibraryShowEpisodeTableViewDelegate
{
    fn row_height(&self) -> f64 {
        VLCLibraryShowEpisodeTableViewDelegate::row_height(self)
    }

    fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        VLCLibraryShowEpisodeTableViewDelegate::set_row_height(self, row_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_delegate_uses_show_episode_cell_identifier() {
        let delegate = VLCLibraryShowEpisodeTableViewDelegate::default();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_LIBRARY_SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert_eq!(delegate.row_height(), 0.0);
    }

    #[test]
    fn make_and_configure_cell_view_sets_duration_detail_mode() {
        let delegate = VLCLibraryShowEpisodeTableViewDelegate::new();
        let mut cell = delegate.make_cell_view();
        assert_eq!(cell.nib_name, VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB_NAME);
        assert_eq!(
            cell.identifier(),
            VLC_LIBRARY_SHOW_EPISODE_TABLE_CELL_VIEW_IDENTIFIER
        );
        assert_eq!(cell.detail_mode(), LibraryTableCellDetailMode::Unspecified);

        delegate.configure_cell_view(&mut cell);
        assert_eq!(cell.detail_mode(), LibraryTableCellDetailMode::Duration);

        cell.set_duration(vlc_tick_from_sec(2700));
        assert_eq!(sec_from_vlc_tick(cell.duration()), 2700);
    }

    #[test]
    fn validates_nonnull_identifier_and_row_height() {
        let mut delegate = VLCLibraryShowEpisodeTableViewDelegate::new();

        assert!(matches!(
            delegate.set_cell_view_identifier("   "),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.set_row_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        delegate
            .set_cell_view_identifier("CustomEpisodeCell")
            .expect("valid identifier");
        delegate.set_row_height(52.0).expect("valid row height");
        delegate.set_shows_mark_unplayed_actions(true);

        assert_eq!(delegate.cell_view_identifier(), "CustomEpisodeCell");
        assert_eq!(delegate.row_height(), 52.0);
        assert!(delegate.shows_mark_unplayed_actions());
    }

    #[test]
    fn trait_interface_delegates_consistently() {
        fn configure_sectioned<D: LibrarySectionedTableViewDelegate>(delegate: &mut D) {
            delegate.set_row_height(48.0).expect("valid height");
            delegate.set_shows_mark_unplayed_actions(true);
            let mut cell = delegate.make_cell_view();
            delegate.configure_cell_view(&mut cell);
            assert_eq!(cell.detail_mode(), LibraryTableCellDetailMode::Duration);
        }

        let mut delegate = VLCLibraryShowEpisodeTableViewDelegate::new();
        configure_sectioned(&mut delegate);
        assert_eq!(delegate.row_height(), 48.0);
        assert!(delegate.shows_mark_unplayed_actions());
    }
}
