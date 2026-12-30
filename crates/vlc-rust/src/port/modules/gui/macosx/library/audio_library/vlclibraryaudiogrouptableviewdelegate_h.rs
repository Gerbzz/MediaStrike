//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryAudioGroupTableViewDelegate.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares `VlcLibraryAudioGroupTableViewDelegate`, the Rust counterpart to
//! `@interface VLCLibraryAudioGroupTableViewDelegate : VLCLibraryTableViewDelegate`
//! under `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, along with the
//! inherited `VLCLibraryTableViewDelegate` / `NSTableViewDelegate` interface
//! contracts so this module remains 100% self-contained.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Default cell view reuse identifier for audio-group album table rows
/// (`VLCAudioLibraryCellIdentifier` in upstream macOS audio library views).
pub const VLC_AUDIO_LIBRARY_CELL_IDENTIFIER: &str = "VLCAudioLibraryCellIdentifier";

/// Default fallback row height (in points) for audio-group table rows.
pub const VLC_AUDIO_GROUP_DEFAULT_ROW_HEIGHT: f64 = 150.0;

/// Rust representation of `NSView<VLCLibraryTableCellViewProtocol>`.
pub trait LibraryTableViewCellView {
    /// Returns the non-null reuse identifier assigned to this cell view.
    fn identifier(&self) -> &str;

    /// Updates the cell view reuse identifier.
    fn set_identifier(&mut self, identifier: &str) -> VlcResult<()>;

    /// Returns whether mark-unplayed actions are shown for this cell view.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Configures whether mark-unplayed actions are shown for this cell view.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);
}

/// Concrete cell view model matching `VLCLibraryAlbumTableCellView`
/// conformance to `VLCLibraryTableCellViewProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryAudioGroupCellView {
    identifier: String,
    shows_mark_unplayed_actions: bool,
    configured: bool,
}

impl LibraryAudioGroupCellView {
    /// Creates a new cell view initialized with the default audio library cell identifier.
    pub fn new() -> Self {
        Self {
            identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_owned(),
            shows_mark_unplayed_actions: false,
            configured: false,
        }
    }

    /// Creates a new cell view with a validated non-empty identifier.
    pub fn with_identifier(identifier: impl Into<String>) -> VlcResult<Self> {
        let identifier = validate_nonnull_identifier(identifier.into())?;
        Ok(Self {
            identifier,
            shows_mark_unplayed_actions: false,
            configured: false,
        })
    }

    /// Returns whether [`LibraryTableViewDelegate::configure_cell_view`] has been applied.
    pub fn is_configured(&self) -> bool {
        self.configured
    }

    fn mark_configured(&mut self) {
        self.configured = true;
    }
}

impl Default for LibraryAudioGroupCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryTableViewCellView for LibraryAudioGroupCellView {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: &str) -> VlcResult<()> {
        self.identifier = validate_nonnull_identifier(identifier.to_owned())?;
        Ok(())
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }
}

/// Subset of AppKit's `NSTableViewDelegate` protocol relevant to library table delegates.
pub trait TableViewDelegate {
    /// Mirrors `- (BOOL)tableView:(NSTableView *)tableView shouldSelectRow:(NSInteger)rowIndex`.
    fn should_select_row(&self, row_index: isize) -> bool;

    /// Mirrors `- (CGFloat)tableView:(NSTableView *)tableView heightOfRow:(NSInteger)row`.
    fn height_of_row(&self, row_index: isize) -> VlcResult<f64>;
}

/// Interface contract inherited from `@interface VLCLibraryTableViewDelegate : NSObject <NSTableViewDelegate>`.
pub trait LibraryTableViewDelegate: TableViewDelegate {
    /// Concrete cell view type produced by [`make_cell_view`](Self::make_cell_view).
    type CellView: LibraryTableViewCellView;

    /// Mirrors `@property (readwrite, assign) NSString *cellViewIdentifier`.
    fn cell_view_identifier(&self) -> &str;

    /// Sets `cellViewIdentifier`, enforcing `NS_ASSUME_NONNULL_BEGIN` non-empty contract.
    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()>;

    /// Mirrors `@property (readwrite) BOOL showsMarkUnplayedActions`.
    fn shows_mark_unplayed_actions(&self) -> bool;

    /// Sets `showsMarkUnplayedActions`.
    fn set_shows_mark_unplayed_actions(&mut self, shows: bool);

    /// Mirrors `- (NSView<VLCLibraryTableCellViewProtocol> *)makeCellView`.
    fn make_cell_view(&self) -> VlcResult<Self::CellView>;

    /// Mirrors `- (void)configureCellView:(NSView<VLCLibraryTableCellViewProtocol> *)cellView`.
    fn configure_cell_view(&self, cell_view: &mut Self::CellView) -> VlcResult<()>;
}

/// Inherited superclass state corresponding to `VLCLibraryTableViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryTableViewDelegateBase {
    cell_view_identifier: String,
    shows_mark_unplayed_actions: bool,
    default_row_height: f64,
}

impl LibraryTableViewDelegateBase {
    /// Constructs a base delegate state with validated non-null defaults.
    pub fn new(cell_view_identifier: impl Into<String>, default_row_height: f64) -> VlcResult<Self> {
        let cell_view_identifier = validate_nonnull_identifier(cell_view_identifier.into())?;
        if !default_row_height.is_finite() || default_row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "default_row_height must be a finite positive number".to_owned(),
            ));
        }
        Ok(Self {
            cell_view_identifier,
            shows_mark_unplayed_actions: false,
            default_row_height,
        })
    }

    /// Returns the configured cell view identifier.
    pub fn cell_view_identifier(&self) -> &str {
        &self.cell_view_identifier
    }

    /// Updates the configured cell view identifier.
    pub fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        self.cell_view_identifier = validate_nonnull_identifier(identifier.into())?;
        Ok(())
    }

    /// Returns whether mark-unplayed actions are enabled.
    pub fn shows_mark_unplayed_actions(&self) -> bool {
        self.shows_mark_unplayed_actions
    }

    /// Sets whether mark-unplayed actions are enabled.
    pub fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.shows_mark_unplayed_actions = shows;
    }

    /// Returns the configured default row height.
    pub fn default_row_height(&self) -> f64 {
        self.default_row_height
    }
}

/// Pure-Rust declaration of `@interface VLCLibraryAudioGroupTableViewDelegate : VLCLibraryTableViewDelegate`.
///
/// This delegate manages outer audio-group table rows whose cells embed
/// `VLCLibraryAlbumTableCellView` instances. Outer rows reject direct selection
/// so selection is handled by the inner album track table.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAudioGroupTableViewDelegate {
    super_delegate: LibraryTableViewDelegateBase,
}

impl VlcLibraryAudioGroupTableViewDelegate {
    /// Initializes a new audio-group table view delegate with the upstream default
    /// `VLCAudioLibraryCellIdentifier` cell identifier.
    pub fn new() -> Self {
        Self {
            super_delegate: LibraryTableViewDelegateBase {
                cell_view_identifier: VLC_AUDIO_LIBRARY_CELL_IDENTIFIER.to_owned(),
                shows_mark_unplayed_actions: false,
                default_row_height: VLC_AUDIO_GROUP_DEFAULT_ROW_HEIGHT,
            },
        }
    }

    /// Initializes the delegate with a custom cell view identifier and default row height.
    pub fn with_config(
        cell_view_identifier: impl Into<String>,
        default_row_height: f64,
    ) -> VlcResult<Self> {
        Ok(Self {
            super_delegate: LibraryTableViewDelegateBase::new(
                cell_view_identifier,
                default_row_height,
            )?,
        })
    }

    /// Borrows the inherited `VLCLibraryTableViewDelegate` state.
    pub fn as_super(&self) -> &LibraryTableViewDelegateBase {
        &self.super_delegate
    }

    /// Mutably borrows the inherited `VLCLibraryTableViewDelegate` state.
    pub fn as_super_mut(&mut self) -> &mut LibraryTableViewDelegateBase {
        &mut self.super_delegate
    }
}

impl Default for VlcLibraryAudioGroupTableViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for VlcLibraryAudioGroupTableViewDelegate {
    type Target = LibraryTableViewDelegateBase;

    fn deref(&self) -> &Self::Target {
        &self.super_delegate
    }
}

impl DerefMut for VlcLibraryAudioGroupTableViewDelegate {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.super_delegate
    }
}

impl TableViewDelegate for VlcLibraryAudioGroupTableViewDelegate {
    fn should_select_row(&self, _row_index: isize) -> bool {
        // Outer audio-group rows host nested album cell views; selection belongs to inner rows.
        false
    }

    fn height_of_row(&self, row_index: isize) -> VlcResult<f64> {
        if row_index < 0 {
            return Err(VlcError::InvalidArg(format!(
                "row_index must be non-negative, got {row_index}"
            )));
        }
        Ok(self.super_delegate.default_row_height())
    }
}

impl LibraryTableViewDelegate for VlcLibraryAudioGroupTableViewDelegate {
    type CellView = LibraryAudioGroupCellView;

    fn cell_view_identifier(&self) -> &str {
        self.super_delegate.cell_view_identifier()
    }

    fn set_cell_view_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        self.super_delegate.set_cell_view_identifier(identifier)
    }

    fn shows_mark_unplayed_actions(&self) -> bool {
        self.super_delegate.shows_mark_unplayed_actions()
    }

    fn set_shows_mark_unplayed_actions(&mut self, shows: bool) {
        self.super_delegate.set_shows_mark_unplayed_actions(shows);
    }

    fn make_cell_view(&self) -> VlcResult<Self::CellView> {
        let mut cell = LibraryAudioGroupCellView::with_identifier(self.cell_view_identifier())?;
        self.configure_cell_view(&mut cell)?;
        Ok(cell)
    }

    fn configure_cell_view(&self, cell_view: &mut Self::CellView) -> VlcResult<()> {
        cell_view.set_identifier(self.cell_view_identifier())?;
        cell_view.set_shows_mark_unplayed_actions(self.shows_mark_unplayed_actions());
        cell_view.mark_configured();
        Ok(())
    }
}

fn validate_nonnull_identifier(identifier: String) -> VlcResult<String> {
    if identifier.trim().is_empty() {
        return Err(VlcError::InvalidArg(
            "NS_ASSUME_NONNULL cellViewIdentifier cannot be empty".to_owned(),
        ));
    }
    Ok(identifier)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_delegate_matches_upstream_header_contract() {
        let delegate = VlcLibraryAudioGroupTableViewDelegate::new();
        assert_eq!(
            delegate.cell_view_identifier(),
            VLC_AUDIO_LIBRARY_CELL_IDENTIFIER
        );
        assert!(!delegate.shows_mark_unplayed_actions());
        assert!(!delegate.should_select_row(0));
        assert!(!delegate.should_select_row(42));
        assert_eq!(
            delegate.height_of_row(0),
            Ok(VLC_AUDIO_GROUP_DEFAULT_ROW_HEIGHT)
        );
    }

    #[test]
    fn make_and_configure_cell_view_propagates_superclass_properties() {
        let mut delegate = VlcLibraryAudioGroupTableViewDelegate::default();
        delegate
            .set_cell_view_identifier("CustomAudioAlbumCell")
            .expect("valid identifier should succeed");
        delegate.set_shows_mark_unplayed_actions(true);

        let cell = delegate
            .make_cell_view()
            .expect("cell view creation should succeed");
        assert_eq!(cell.identifier(), "CustomAudioAlbumCell");
        assert!(cell.shows_mark_unplayed_actions());
        assert!(cell.is_configured());
    }

    #[test]
    fn nonnull_and_row_bounds_validation_rejects_invalid_inputs() {
        let mut delegate = VlcLibraryAudioGroupTableViewDelegate::new();
        assert!(matches!(
            delegate.set_cell_view_identifier("   "),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            delegate.height_of_row(-1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryAudioGroupTableViewDelegate::with_config("ValidId", 0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryAudioGroupTableViewDelegate::with_config("ValidId", f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
