//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryTwoPaneSplitViewDelegate.h`
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra `<developer@claudiocambra.com>`
//!
//! Licensed under GPL-2.0-or-later (upstream macOS interface module) /
//! LGPL-2.1-or-later (MediaStrike `vlc-rust` crate provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// User defaults key used to persist the width of the detail/selection pane.
pub const VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY: &str =
    "VLCLibrarySplitViewDetailViewWidth";

/// Minimum width (in points) for the selection/detail pane (`dividerIndex == 0`).
/// Matches `VLCUIUnits.librarySplitViewSelectionViewMinimumWidth`.
pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH: f64 = 220.0;

/// Default width (in points) for the selection/detail pane when no persisted width exists.
/// Matches `VLCUIUnits.librarySplitViewSelectionViewDefaultWidth`.
pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH: f64 = 280.0;

/// Minimum width (in points) preserved for the main library pane.
/// Matches `VLCUIUnits.librarySplitViewMainViewMinimumWidth`.
pub const LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH: f64 = 400.0;

/// Pure-Rust representation of a subview/pane hosted inside an `NSSplitView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SplitViewPane {
    pub identifier: String,
    pub width: f64,
}

impl SplitViewPane {
    /// Creates a new [`SplitViewPane`] with the given identifier and width in points.
    pub fn new(identifier: impl Into<String>, width: f64) -> Self {
        Self {
            identifier: identifier.into(),
            width,
        }
    }
}

/// Pure-Rust descriptor representing an `NSSplitView` and its enclosing library window geometry.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SplitViewRef {
    pub identifier: String,
    pub has_window: bool,
    pub window_width: f64,
    pub divider_positions: Vec<f64>,
    pub arranged_subviews: Vec<SplitViewPane>,
}

impl SplitViewRef {
    /// Creates a two-pane [`SplitViewRef`] attached to a window of `window_width` points.
    pub fn two_pane(
        identifier: impl Into<String>,
        window_width: f64,
        detail_pane_width: f64,
        main_pane_width: f64,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            has_window: true,
            window_width,
            divider_positions: vec![detail_pane_width],
            arranged_subviews: vec![
                SplitViewPane::new("detail", detail_pane_width),
                SplitViewPane::new("main", main_pane_width),
            ],
        }
    }

    /// Returns the number of arranged subviews (`splitView.subviews.count`).
    pub fn subview_count(&self) -> usize {
        self.arranged_subviews.len()
    }

    /// Returns the current width of the first arranged subview (`arrangedSubviews[0]`).
    pub fn detail_view_width(&self) -> Option<f64> {
        self.arranged_subviews.first().map(|pane| pane.width)
    }

    /// Mirrors `-[NSSplitView setPosition:ofDividerAtIndex:]`.
    pub fn set_position_of_divider(&mut self, position: f64, divider_index: usize) -> VlcResult<()> {
        if divider_index >= self.divider_positions.len() {
            return Err(VlcError::InvalidArg(format!(
                "divider index {divider_index} out of bounds for {} dividers",
                self.divider_positions.len()
            )));
        }
        self.divider_positions[divider_index] = position;
        if divider_index == 0 {
            if let Some(detail) = self.arranged_subviews.first_mut() {
                detail.width = position;
            }
        }
        Ok(())
    }

    /// Returns the divider position at `divider_index`, if present.
    pub fn divider_position(&self, divider_index: usize) -> Option<f64> {
        self.divider_positions.get(divider_index).copied()
    }
}

/// Interface contract of `@interface VLCLibraryTwoPaneSplitViewDelegate : NSObject<NSSplitViewDelegate>`.
pub trait LibraryTwoPaneSplitViewDelegate {
    /// Port of `- (void)resetDefaultSplitForSplitView:(NSSplitView *)splitView`.
    ///
    /// Applies the persisted detail view width if `> 0`, otherwise falls back to
    /// [`LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH`], and moves divider `0`.
    fn reset_default_split_for_split_view(&mut self, split_view: &mut SplitViewRef)
        -> VlcResult<f64>;

    /// Port of `- (CGFloat)splitView:(NSSplitView *)splitView constrainMinCoordinate:(CGFloat)proposedMinimumPosition ofSubviewAt:(NSInteger)dividerIndex`.
    fn constrain_min_coordinate(
        &self,
        split_view: &SplitViewRef,
        proposed_minimum_position: f64,
        divider_index: isize,
    ) -> f64;

    /// Port of `- (CGFloat)splitView:(NSSplitView *)splitView constrainMaxCoordinate:(CGFloat)proposedMaximumPosition ofSubviewAt:(NSInteger)dividerIndex`.
    fn constrain_max_coordinate(
        &self,
        split_view: &SplitViewRef,
        proposed_maximum_position: f64,
        divider_index: isize,
    ) -> f64;

    /// Port of `- (void)splitViewDidResizeSubviews:(NSNotification *)notification`.
    fn split_view_did_resize_subviews(
        &mut self,
        split_view: &SplitViewRef,
    ) -> VlcResult<Option<f64>>;
}

/// Pure-Rust port of `@interface VLCLibraryTwoPaneSplitViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTwoPaneSplitViewDelegate {
    /// Cached width stored under [`VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY`].
    pub persisted_detail_view_width: Option<f64>,
    /// Minimum width for the selection/detail pane.
    pub selection_view_minimum_width: f64,
    /// Default width for the selection/detail pane.
    pub selection_view_default_width: f64,
    /// Minimum width reserved for the main library pane.
    pub main_view_minimum_width: f64,
}

impl Default for VlcLibraryTwoPaneSplitViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryTwoPaneSplitViewDelegate {
    /// Creates a new [`VlcLibraryTwoPaneSplitViewDelegate`] with VLC's upstream `VLCUIUnits` metrics.
    pub const fn new() -> Self {
        Self {
            persisted_detail_view_width: None,
            selection_view_minimum_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH,
            selection_view_default_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH,
            main_view_minimum_width: LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH,
        }
    }

    /// Creates a delegate seeded with a previously persisted detail-pane width.
    pub const fn with_persisted_width(persisted_detail_view_width: Option<f64>) -> Self {
        Self {
            persisted_detail_view_width,
            ..Self::new()
        }
    }

    /// Resolves the target split width from persisted defaults or the upstream default width.
    pub fn resolved_default_split_width(&self) -> f64 {
        match self.persisted_detail_view_width {
            Some(width) if width > 0.0 && width.is_finite() => width,
            _ => self.selection_view_default_width,
        }
    }

    /// Validates that `split_view` has at least two subviews (matching `NSParameterAssert`).
    fn validate_split_view_subviews(split_view: &SplitViewRef) -> VlcResult<()> {
        if split_view.subview_count() < 2 {
            return Err(VlcError::InvalidArg(format!(
                "splitView '{}' must have at least 2 subviews, found {}",
                split_view.identifier,
                split_view.subview_count()
            )));
        }
        Ok(())
    }

    /// Port of `- (void)resetDefaultSplitForSplitView:(NSSplitView *)splitView`.
    pub fn reset_default_split_for_split_view(
        &mut self,
        split_view: &mut SplitViewRef,
    ) -> VlcResult<f64> {
        if !split_view.has_window {
            return Err(VlcError::InvalidArg(format!(
                "splitView '{}' must be attached to a window",
                split_view.identifier
            )));
        }
        Self::validate_split_view_subviews(split_view)?;

        let width = self.resolved_default_split_width();
        split_view.set_position_of_divider(width, 0)?;
        Ok(width)
    }

    /// Constrains the minimum coordinate for divider `divider_index`.
    pub fn constrain_min_coordinate(
        &self,
        _split_view: &SplitViewRef,
        proposed_minimum_position: f64,
        divider_index: isize,
    ) -> f64 {
        if divider_index != 0 {
            return proposed_minimum_position;
        }
        self.selection_view_minimum_width
    }

    /// Constrains the maximum coordinate for divider `divider_index`.
    pub fn constrain_max_coordinate(
        &self,
        split_view: &SplitViewRef,
        proposed_maximum_position: f64,
        divider_index: isize,
    ) -> f64 {
        if divider_index != 0 {
            return proposed_maximum_position;
        }
        split_view.window_width - self.main_view_minimum_width
    }

    /// Records the resized detail view width when a positive persisted width preference is active.
    pub fn split_view_did_resize_subviews(
        &mut self,
        split_view: &SplitViewRef,
    ) -> VlcResult<Option<f64>> {
        Self::validate_split_view_subviews(split_view)?;

        let has_positive_persisted = matches!(
            self.persisted_detail_view_width,
            Some(width) if width > 0.0 && width.is_finite()
        );
        if !has_positive_persisted {
            return Ok(None);
        }

        let detail_width = split_view.detail_view_width().ok_or_else(|| {
            VlcError::InvalidArg("splitView missing arranged detail subview".to_string())
        })?;
        self.persisted_detail_view_width = Some(detail_width);
        Ok(Some(detail_width))
    }
}

impl LibraryTwoPaneSplitViewDelegate for VlcLibraryTwoPaneSplitViewDelegate {
    fn reset_default_split_for_split_view(
        &mut self,
        split_view: &mut SplitViewRef,
    ) -> VlcResult<f64> {
        VlcLibraryTwoPaneSplitViewDelegate::reset_default_split_for_split_view(self, split_view)
    }

    fn constrain_min_coordinate(
        &self,
        split_view: &SplitViewRef,
        proposed_minimum_position: f64,
        divider_index: isize,
    ) -> f64 {
        VlcLibraryTwoPaneSplitViewDelegate::constrain_min_coordinate(
            self,
            split_view,
            proposed_minimum_position,
            divider_index,
        )
    }

    fn constrain_max_coordinate(
        &self,
        split_view: &SplitViewRef,
        proposed_maximum_position: f64,
        divider_index: isize,
    ) -> f64 {
        VlcLibraryTwoPaneSplitViewDelegate::constrain_max_coordinate(
            self,
            split_view,
            proposed_maximum_position,
            divider_index,
        )
    }

    fn split_view_did_resize_subviews(
        &mut self,
        split_view: &SplitViewRef,
    ) -> VlcResult<Option<f64>> {
        VlcLibraryTwoPaneSplitViewDelegate::split_view_did_resize_subviews(self, split_view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_default_split_uses_default_or_persisted_width() {
        let mut delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let mut split_view = SplitViewRef::two_pane("librarySplit", 1200.0, 100.0, 1100.0);

        let applied = delegate
            .reset_default_split_for_split_view(&mut split_view)
            .expect("valid split view resets to default width");
        assert_eq!(applied, LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH);
        assert_eq!(
            split_view.divider_position(0),
            Some(LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH)
        );
        assert_eq!(
            split_view.detail_view_width(),
            Some(LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH)
        );

        let mut persisted_delegate =
            VlcLibraryTwoPaneSplitViewDelegate::with_persisted_width(Some(340.0));
        let applied_persisted = persisted_delegate
            .reset_default_split_for_split_view(&mut split_view)
            .expect("persisted width overrides default");
        assert_eq!(applied_persisted, 340.0);
        assert_eq!(split_view.divider_position(0), Some(340.0));
    }

    #[test]
    fn reset_default_split_validates_window_and_subview_count() {
        let mut delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let mut detached = SplitViewRef::two_pane("detached", 1000.0, 280.0, 720.0);
        detached.has_window = false;
        assert!(matches!(
            delegate.reset_default_split_for_split_view(&mut detached),
            Err(VlcError::InvalidArg(_))
        ));

        let mut single_pane = SplitViewRef {
            identifier: "single".to_string(),
            has_window: true,
            window_width: 1000.0,
            divider_positions: vec![280.0],
            arranged_subviews: vec![SplitViewPane::new("only", 1000.0)],
        };
        assert!(matches!(
            delegate.reset_default_split_for_split_view(&mut single_pane),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn constrains_min_and_max_coordinates_for_primary_divider_only() {
        let delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let split_view = SplitViewRef::two_pane("librarySplit", 1280.0, 280.0, 1000.0);

        assert_eq!(
            delegate.constrain_min_coordinate(&split_view, 50.0, 0),
            LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH
        );
        assert_eq!(
            delegate.constrain_max_coordinate(&split_view, 1200.0, 0),
            1280.0 - LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH
        );

        assert_eq!(delegate.constrain_min_coordinate(&split_view, 75.0, 1), 75.0);
        assert_eq!(
            delegate.constrain_max_coordinate(&split_view, 999.0, 1),
            999.0
        );
    }

    #[test]
    fn resize_persists_width_only_when_existing_preference_is_positive() {
        let split_view = SplitViewRef::two_pane("librarySplit", 1200.0, 360.0, 840.0);

        let mut no_pref = VlcLibraryTwoPaneSplitViewDelegate::new();
        assert_eq!(
            no_pref
                .split_view_did_resize_subviews(&split_view)
                .expect("resize succeeds without stored pref"),
            None
        );
        assert_eq!(no_pref.persisted_detail_view_width, None);

        let mut with_pref = VlcLibraryTwoPaneSplitViewDelegate::with_persisted_width(Some(280.0));
        let boxed: &mut dyn LibraryTwoPaneSplitViewDelegate = &mut with_pref;
        let updated = boxed
            .split_view_did_resize_subviews(&split_view)
            .expect("resize updates positive persisted pref");
        assert_eq!(updated, Some(360.0));
        assert_eq!(with_pref.persisted_detail_view_width, Some(360.0));
        assert_eq!(
            VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY,
            "VLCLibrarySplitViewDetailViewWidth"
        );
    }
}
