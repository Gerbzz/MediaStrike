//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryTwoPaneSplitViewDelegate.m`.
//!
//! Upstream license provenance: GPL-2.0-or-later (Copyright (C) 2023 VLC authors and VideoLAN,
//! originally authored by Claudio Cambra).

use std::collections::HashMap;

use crate::prelude::*;

/// User-defaults key storing the persisted detail-pane width (`VLCLibrarySplitViewDetailViewWidthKey`).
pub const VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY: &str = "VLCLibrarySplitViewDetailViewWidth";

/// Minimum width (in points) for the library split-view selection/detail pane
/// (`VLCUIUnits.librarySplitViewSelectionViewMinimumWidth`).
pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH: f64 = 220.0;

/// Default width (in points) for the library split-view selection/detail pane
/// (`VLCUIUnits.librarySplitViewSelectionViewDefaultWidth`).
pub const LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH: f64 = 280.0;

/// Minimum width (in points) reserved for the library split-view main pane
/// (`VLCUIUnits.librarySplitViewMainViewMinimumWidth`).
pub const LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH: f64 = 400.0;

/// Dimension tokens from `VLCUIUnits` referenced by `VLCLibraryTwoPaneSplitViewDelegate`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitViewUnits {
    pub selection_view_minimum_width: f64,
    pub selection_view_default_width: f64,
    pub main_view_minimum_width: f64,
}

impl Default for SplitViewUnits {
    fn default() -> Self {
        Self {
            selection_view_minimum_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH,
            selection_view_default_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH,
            main_view_minimum_width: LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH,
        }
    }
}

/// Minimal pure-Rust model of `NSUserDefaults` floating-point preferences.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserDefaults {
    floats: HashMap<String, f64>,
}

impl UserDefaults {
    /// Creates an empty preferences store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[NSUserDefaults floatForKey:]`, returning `0.0` when unset.
    pub fn float_for_key(&self, key: &str) -> f64 {
        self.floats.get(key).copied().unwrap_or(0.0)
    }

    /// Mirrors `-[NSUserDefaults setFloat:forKey:]`.
    pub fn set_float_for_key(&mut self, value: f64, key: impl Into<String>) {
        self.floats.insert(key.into(), value);
    }
}

/// Geometry of a pane within an `NSSplitView` (`NSView.frame.size`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SplitPaneSize {
    pub width: f64,
    pub height: f64,
}

impl SplitPaneSize {
    /// Creates a new pane size from width and height in points.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Pure-Rust representation of `NSSplitView` state relevant to `VLCLibraryTwoPaneSplitViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitViewState {
    pub has_window: bool,
    pub subviews: Vec<SplitPaneSize>,
    pub arranged_subviews: Vec<SplitPaneSize>,
    pub divider_positions: Vec<f64>,
}

impl SplitViewState {
    /// Constructs a two-pane split view attached (or detached) from a window.
    pub fn two_pane(has_window: bool, detail_width: f64, main_width: f64, height: f64) -> Self {
        let panes = vec![
            SplitPaneSize::new(detail_width, height),
            SplitPaneSize::new(main_width, height),
        ];
        Self {
            has_window,
            subviews: panes.clone(),
            arranged_subviews: panes,
            divider_positions: vec![detail_width],
        }
    }

    /// Returns the number of subviews in the split view.
    pub fn subview_count(&self) -> usize {
        self.subviews.len()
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
        Ok(())
    }

    /// Returns the current width of the first arranged subview (`arrangedSubviews[0]`).
    pub fn detail_view_width(&self) -> VlcResult<f64> {
        self.arranged_subviews
            .first()
            .map(|pane| pane.width)
            .ok_or_else(|| VlcError::InvalidArg("split view has no arranged subviews".to_string()))
    }
}

/// Port of Cocoa `VLCLibraryTwoPaneSplitViewDelegate` (`NSObject<NSSplitViewDelegate>`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VlcLibraryTwoPaneSplitViewDelegate {
    pub units: SplitViewUnits,
}

impl VlcLibraryTwoPaneSplitViewDelegate {
    /// Creates a delegate configured with standard `VLCUIUnits` constants.
    pub const fn new() -> Self {
        Self {
            units: SplitViewUnits {
                selection_view_minimum_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH,
                selection_view_default_width: LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH,
                main_view_minimum_width: LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH,
            },
        }
    }

    /// Creates a delegate with custom `SplitViewUnits`.
    pub const fn with_units(units: SplitViewUnits) -> Self {
        Self { units }
    }

    /// Ports `-[VLCLibraryTwoPaneSplitViewDelegate resetDefaultSplitForSplitView:]`.
    ///
    /// Validates that the split view is attached to a window and has at least two subviews,
    /// then positions divider `0` at the persisted `VLCLibrarySplitViewDetailViewWidth` if
    /// strictly positive, or `VLCUIUnits.librarySplitViewSelectionViewDefaultWidth` otherwise.
    pub fn reset_default_split_for_split_view(
        &self,
        split_view: &mut SplitViewState,
        defaults: &UserDefaults,
    ) -> VlcResult<f64> {
        if !split_view.has_window {
            return Err(VlcError::InvalidArg(
                "splitView.window must not be nil".to_string(),
            ));
        }
        if split_view.subview_count() < 2 {
            return Err(VlcError::InvalidArg(format!(
                "splitView must have at least 2 subviews, found {}",
                split_view.subview_count()
            )));
        }

        let mut width = defaults.float_for_key(VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        if width <= 0.0 || !width.is_finite() {
            width = self.units.selection_view_default_width;
        }

        split_view.set_position_of_divider(width, 0)?;
        Ok(width)
    }

    /// Ports `-[VLCLibraryTwoPaneSplitViewDelegate splitView:constrainMinCoordinate:ofSubviewAt:]`.
    pub fn constrain_min_coordinate(
        &self,
        _split_view: &SplitViewState,
        proposed_minimum_position: f64,
        divider_index: isize,
    ) -> f64 {
        if divider_index != 0 {
            return proposed_minimum_position;
        }
        self.units.selection_view_minimum_width
    }

    /// Ports `-[VLCLibraryTwoPaneSplitViewDelegate splitView:constrainMaxCoordinate:ofSubviewAt:]`.
    pub fn constrain_max_coordinate(
        &self,
        _split_view: &SplitViewState,
        proposed_position: f64,
        divider_index: isize,
        library_window_width: f64,
    ) -> f64 {
        if divider_index != 0 {
            return proposed_position;
        }
        library_window_width - self.units.main_view_minimum_width
    }

    /// Ports `-[VLCLibraryTwoPaneSplitViewDelegate splitViewDidResizeSubviews:]`.
    ///
    /// Returns `Ok(true)` if the detail-view width was persisted to `defaults`, or `Ok(false)` if
    /// skipped because the stored preference is not strictly positive (`<= 0`).
    pub fn split_view_did_resize_subviews(
        &self,
        split_view: &SplitViewState,
        defaults: &mut UserDefaults,
    ) -> VlcResult<bool> {
        if split_view.subview_count() < 2 {
            return Err(VlcError::InvalidArg(format!(
                "splitView must have at least 2 subviews, found {}",
                split_view.subview_count()
            )));
        }

        let stored_width = defaults.float_for_key(VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        if stored_width <= 0.0 {
            return Ok(false);
        }

        let detail_view_width = split_view.detail_view_width()?;
        defaults.set_float_for_key(detail_view_width, VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_default_split_uses_fallback_and_saved_widths() {
        let delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let mut split_view = SplitViewState::two_pane(true, 100.0, 600.0, 500.0);
        let mut defaults = UserDefaults::new();

        // Unset key (0.0) falls back to default 280.0.
        let applied = delegate
            .reset_default_split_for_split_view(&mut split_view, &defaults)
            .expect("valid split view");
        assert_eq!(applied, LIBRARY_SPLIT_VIEW_SELECTION_VIEW_DEFAULT_WIDTH);
        assert_eq!(split_view.divider_positions[0], 280.0);

        // Non-positive stored value also falls back to default.
        defaults.set_float_for_key(-12.0, VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        let applied = delegate
            .reset_default_split_for_split_view(&mut split_view, &defaults)
            .expect("valid split view");
        assert_eq!(applied, 280.0);

        // Positive stored value is respected.
        defaults.set_float_for_key(340.0, VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        let applied = delegate
            .reset_default_split_for_split_view(&mut split_view, &defaults)
            .expect("valid split view");
        assert_eq!(applied, 340.0);
        assert_eq!(split_view.divider_positions[0], 340.0);
    }

    #[test]
    fn reset_default_split_rejects_missing_window_or_subviews() {
        let delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let defaults = UserDefaults::new();

        let mut no_window = SplitViewState::two_pane(false, 280.0, 600.0, 500.0);
        assert!(matches!(
            delegate.reset_default_split_for_split_view(&mut no_window, &defaults),
            Err(VlcError::InvalidArg(_))
        ));

        let mut single_pane = SplitViewState {
            has_window: true,
            subviews: vec![SplitPaneSize::new(280.0, 500.0)],
            arranged_subviews: vec![SplitPaneSize::new(280.0, 500.0)],
            divider_positions: vec![],
        };
        assert!(matches!(
            delegate.reset_default_split_for_split_view(&mut single_pane, &defaults),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn constrain_min_and_max_coordinates_apply_only_to_divider_zero() {
        let delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let split_view = SplitViewState::two_pane(true, 280.0, 600.0, 500.0);

        assert_eq!(
            delegate.constrain_min_coordinate(&split_view, 150.0, 0),
            LIBRARY_SPLIT_VIEW_SELECTION_VIEW_MINIMUM_WIDTH
        );
        assert_eq!(
            delegate.constrain_min_coordinate(&split_view, 150.0, 1),
            150.0
        );

        assert_eq!(
            delegate.constrain_max_coordinate(&split_view, 900.0, 0, 1024.0),
            1024.0 - LIBRARY_SPLIT_VIEW_MAIN_VIEW_MINIMUM_WIDTH
        );
        assert_eq!(
            delegate.constrain_max_coordinate(&split_view, 900.0, 1, 1024.0),
            900.0
        );
    }

    #[test]
    fn did_resize_subviews_persists_only_when_existing_default_is_positive() {
        let delegate = VlcLibraryTwoPaneSplitViewDelegate::new();
        let split_view = SplitViewState::two_pane(true, 315.0, 685.0, 500.0);
        let mut defaults = UserDefaults::new();

        // When unset (<= 0.0), resize notifications do not write the key.
        assert!(!delegate
            .split_view_did_resize_subviews(&split_view, &mut defaults)
            .expect("valid split view"));
        assert_eq!(
            defaults.float_for_key(VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY),
            0.0
        );

        // Once initialized to a positive value, resizes update the stored width.
        defaults.set_float_for_key(280.0, VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY);
        assert!(delegate
            .split_view_did_resize_subviews(&split_view, &mut defaults)
            .expect("valid split view"));
        assert_eq!(
            defaults.float_for_key(VLC_LIBRARY_SPLIT_VIEW_DETAIL_VIEW_WIDTH_KEY),
            315.0
        );
    }
}
