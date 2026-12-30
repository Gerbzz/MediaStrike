//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryTrackRowView.h`
//!
//! Upstream copyright & license:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// Cocoa superclass name inherited by `VLCLibraryTrackRowView`.
pub const VLC_LIBRARY_TRACK_ROW_VIEW_SUPERCLASS: &str = "NSTableRowView";

/// Objective-C class name constant for `VLCLibraryTrackRowView`.
pub const VLC_LIBRARY_TRACK_ROW_VIEW_CLASS_NAME: &str = "VLCLibraryTrackRowView";

/// Pure-Rust representation of AppKit's `NSRect` (`CGRect`) used by row drawing hooks.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RowRect {
    /// Creates a new [`RowRect`] from origin `(x, y)` and dimensions `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `width <= 0.0` or `height <= 0.0`.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// Returns the minimum X coordinate (`NSMinX`).
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Returns the minimum Y coordinate (`NSMinY`).
    pub const fn min_y(self) -> f64 {
        self.y
    }

    /// Returns the maximum Y coordinate (`NSMaxY`).
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }
}

/// Trait modeling the `NSTableRowView` interface inherited by `VLCLibraryTrackRowView`.
pub trait NsTableRowViewInterface {
    /// Returns the row view's current bounds rectangle.
    fn bounds(&self) -> RowRect;

    /// Updates the row view's bounds rectangle.
    fn set_bounds(&mut self, bounds: RowRect);

    /// Returns whether the view uses a flipped coordinate system (`isFlipped`).
    fn is_flipped(&self) -> bool;

    /// Returns whether the row view is currently selected (`selected`).
    fn is_selected(&self) -> bool;

    /// Sets the row view's selection state.
    fn set_selected(&mut self, selected: bool);

    /// Returns whether the row view is drawn emphasized (`emphasized`).
    fn is_emphasized(&self) -> bool;

    /// Sets the row view's emphasized state.
    fn set_emphasized(&mut self, emphasized: bool);

    /// Draws the row background within `dirty_rect` (`drawBackgroundInRect:`).
    fn draw_background_in_rect(&mut self, dirty_rect: RowRect);

    /// Draws the row selection highlight within `dirty_rect` (`drawSelectionInRect:`).
    fn draw_selection_in_rect(&mut self, dirty_rect: RowRect);
}

/// Pure-Rust representation of `@interface VLCLibraryTrackRowView : NSTableRowView`
/// declared in `modules/gui/macosx/library/VLCLibraryTrackRowView.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryTrackRowView {
    bounds: RowRect,
    flipped: bool,
    selected: bool,
    emphasized: bool,
    last_background_dirty_rect: Option<RowRect>,
    last_selection_dirty_rect: Option<RowRect>,
}

impl Default for VLCLibraryTrackRowView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryTrackRowView {
    /// Creates a new `VLCLibraryTrackRowView` with default `NSTableRowView` state.
    pub const fn new() -> Self {
        Self {
            bounds: RowRect::new(0.0, 0.0, 0.0, 0.0),
            flipped: false,
            selected: false,
            emphasized: true,
            last_background_dirty_rect: None,
            last_selection_dirty_rect: None,
        }
    }

    /// Creates a new `VLCLibraryTrackRowView` initialized with explicit bounds.
    pub const fn with_bounds(bounds: RowRect) -> Self {
        Self {
            bounds,
            flipped: false,
            selected: false,
            emphasized: true,
            last_background_dirty_rect: None,
            last_selection_dirty_rect: None,
        }
    }

    /// Sets whether the row view uses flipped Cocoa coordinates.
    pub fn set_flipped(&mut self, flipped: bool) {
        self.flipped = flipped;
    }

    /// Returns the most recent `dirty_rect` passed to `draw_background_in_rect`.
    pub const fn last_background_dirty_rect(&self) -> Option<RowRect> {
        self.last_background_dirty_rect
    }

    /// Returns the most recent `dirty_rect` passed to `draw_selection_in_rect`.
    pub const fn last_selection_dirty_rect(&self) -> Option<RowRect> {
        self.last_selection_dirty_rect
    }

    /// Computes the bottom separator rectangle for a given border thickness.
    pub fn separator_rect(&self, thickness: f64) -> RowRect {
        let clamped_thickness = if thickness.is_finite() && thickness > 0.0 {
            thickness
        } else {
            0.0
        };
        let y = if self.flipped {
            self.bounds.max_y() - clamped_thickness
        } else {
            self.bounds.min_y()
        };
        RowRect::new(
            self.bounds.min_x(),
            y,
            self.bounds.width,
            clamped_thickness,
        )
    }
}

impl NsTableRowViewInterface for VLCLibraryTrackRowView {
    fn bounds(&self) -> RowRect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: RowRect) {
        self.bounds = bounds;
    }

    fn is_flipped(&self) -> bool {
        self.flipped
    }

    fn is_selected(&self) -> bool {
        self.selected
    }

    fn set_selected(&mut self, selected: bool) {
        self.selected = selected;
    }

    fn is_emphasized(&self) -> bool {
        self.emphasized
    }

    fn set_emphasized(&mut self, emphasized: bool) {
        self.emphasized = emphasized;
    }

    fn draw_background_in_rect(&mut self, dirty_rect: RowRect) {
        self.last_background_dirty_rect = Some(dirty_rect);
    }

    fn draw_selection_in_rect(&mut self, dirty_rect: RowRect) {
        if self.selected {
            self.last_selection_dirty_rect = Some(dirty_rect);
        }
    }
}

impl fmt::Display for VLCLibraryTrackRowView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{VLC_LIBRARY_TRACK_ROW_VIEW_CLASS_NAME}(selected={}, emphasized={}, bounds={}x{})",
            self.selected, self.emphasized, self.bounds.width, self.bounds.height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_metadata_and_defaults_match_header() {
        assert_eq!(VLC_LIBRARY_TRACK_ROW_VIEW_CLASS_NAME, "VLCLibraryTrackRowView");
        assert_eq!(VLC_LIBRARY_TRACK_ROW_VIEW_SUPERCLASS, "NSTableRowView");

        let row = VLCLibraryTrackRowView::default();
        assert!(row.bounds().is_empty());
        assert!(!row.is_selected());
        assert!(row.is_emphasized());
        assert!(!row.is_flipped());
        assert_eq!(row.last_background_dirty_rect(), None);
        assert_eq!(row.last_selection_dirty_rect(), None);
    }

    #[test]
    fn separator_rect_respects_flipped_coordinates() {
        let bounds = RowRect::new(0.0, 10.0, 320.0, 44.0);
        let mut row = VLCLibraryTrackRowView::with_bounds(bounds);

        assert_eq!(row.separator_rect(1.0), RowRect::new(0.0, 10.0, 320.0, 1.0));

        row.set_flipped(true);
        assert_eq!(row.separator_rect(1.0), RowRect::new(0.0, 53.0, 320.0, 1.0));
        assert_eq!(row.separator_rect(-2.0), RowRect::new(0.0, 54.0, 320.0, 0.0));
    }

    #[test]
    fn drawing_hooks_record_dirty_rects_and_selection_state() {
        let bounds = RowRect::new(0.0, 0.0, 400.0, 36.0);
        let mut row = VLCLibraryTrackRowView::with_bounds(bounds);

        row.draw_background_in_rect(bounds);
        assert_eq!(row.last_background_dirty_rect(), Some(bounds));

        row.draw_selection_in_rect(bounds);
        assert_eq!(row.last_selection_dirty_rect(), None);

        row.set_selected(true);
        row.set_emphasized(false);
        row.draw_selection_in_rect(bounds);
        assert!(row.is_selected());
        assert!(!row.is_emphasized());
        assert_eq!(row.last_selection_dirty_rect(), Some(bounds));
    }
}
