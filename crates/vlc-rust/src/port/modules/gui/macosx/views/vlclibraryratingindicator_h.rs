//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCLibraryRatingIndicator.h`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2025 VLC authors and VideoLAN.
//! Author: Bob Moriasi <official.bobmoriasi@gmail.com>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// CoreGraphics floating-point scalar (`CGFloat`).
pub type CgFloat = f64;

/// `NSTrackingMouseEnteredAndExited` option flag.
pub const NS_TRACKING_MOUSE_ENTERED_AND_EXITED: u32 = 0x01;
/// `NSTrackingMouseMoved` option flag.
pub const NS_TRACKING_MOUSE_MOVED: u32 = 0x02;
/// `NSTrackingActiveInKeyWindow` option flag.
pub const NS_TRACKING_ACTIVE_IN_KEY_WINDOW: u32 = 0x20;

/// Combined `NSTrackingAreaOptions` configured by `VLCLibraryRatingIndicator`.
pub const DEFAULT_RATING_TRACKING_OPTIONS: u32 = NS_TRACKING_ACTIVE_IN_KEY_WINDOW
    | NS_TRACKING_MOUSE_ENTERED_AND_EXITED
    | NS_TRACKING_MOUSE_MOVED;

/// 2D point mirroring AppKit/CoreGraphics `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: CgFloat,
    pub y: CgFloat,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: CgFloat, y: CgFloat) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions mirroring AppKit/CoreGraphics `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: CgFloat,
    pub height: CgFloat,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: CgFloat, height: CgFloat) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit/CoreGraphics `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from coordinates and dimensions.
    pub const fn new(x: CgFloat, y: CgFloat, width: CgFloat, height: CgFloat) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Mouse-tracking region descriptor mirroring `NSTrackingArea`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsTrackingArea {
    pub rect: NsRect,
    pub options: u32,
}

impl NsTrackingArea {
    /// Creates a tracking area covering `rect` with the given option bitmask.
    pub const fn new(rect: NsRect, options: u32) -> Self {
        Self { rect, options }
    }
}

/// Interface state and hover-preview controller mirroring `VLCLibraryRatingIndicator : NSLevelIndicator`.
///
/// Tracks pointer hover previews over the level indicator, restoring `original_value`
/// on pointer exit unless `commit_current_value` is called.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRatingIndicator {
    /// `@property (nonatomic) BOOL isHovering`
    pub is_hovering: bool,
    /// `@property (nonatomic) CGFloat originalValue`
    pub original_value: CgFloat,
    /// `@property (nonatomic) NSTrackingArea *trackingArea`
    pub tracking_area: Option<NsTrackingArea>,
    /// Inherited `NSLevelIndicator.doubleValue`.
    pub double_value: f64,
    /// Inherited `NSLevelIndicator.minValue` (defaults to `0.0`).
    pub min_value: f64,
    /// Inherited `NSLevelIndicator.maxValue` (defaults to `5.0`).
    pub max_value: f64,
    /// Inherited `NSView.bounds`.
    pub bounds: NsRect,
}

impl Default for VlcLibraryRatingIndicator {
    fn default() -> Self {
        Self {
            is_hovering: false,
            original_value: 0.0,
            tracking_area: None,
            double_value: 0.0,
            min_value: 0.0,
            max_value: 5.0,
            bounds: NsRect::default(),
        }
    }
}

impl VlcLibraryRatingIndicator {
    /// Creates a rating indicator with explicit view `bounds`, `initial_value`, and `max_value`.
    pub fn new(bounds: NsRect, initial_value: f64, max_value: f64) -> Self {
        let clamped_max = if max_value.is_finite() && max_value >= 0.0 {
            max_value
        } else {
            0.0
        };
        let clamped_val = if initial_value.is_finite() {
            initial_value.clamp(0.0, clamped_max)
        } else {
            0.0
        };
        let mut indicator = Self {
            is_hovering: false,
            original_value: clamped_val,
            tracking_area: None,
            double_value: clamped_val,
            min_value: 0.0,
            max_value: clamped_max,
            bounds,
        };
        indicator.update_tracking_areas();
        indicator
    }

    /// Initializes tracking areas and synchronizes `original_value` (`-awakeFromNib`).
    pub fn awake_from_nib(&mut self) {
        self.update_tracking_areas();
        self.original_value = self.double_value;
    }

    /// Commits the currently displayed rating value (`- (void)commitCurrentValue`).
    pub fn commit_current_value(&mut self) {
        self.original_value = self.double_value;
    }

    /// Sets `double_value`, synchronizing `original_value` when not actively hovering.
    pub fn set_double_value(&mut self, value: f64) {
        let low = self.min_value.min(self.max_value);
        let high = self.min_value.max(self.max_value);
        let sanitized = if value.is_finite() {
            value.clamp(low, high)
        } else {
            low
        };
        self.double_value = sanitized;
        if !self.is_hovering {
            self.original_value = self.double_value;
        }
    }

    /// Returns the current displayed rating value.
    pub const fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Handles pointer entry (`-mouseEntered:`), entering hover-preview mode.
    pub fn mouse_entered(&mut self) {
        self.is_hovering = true;
        self.original_value = self.double_value;
    }

    /// Handles pointer exit (`-mouseExited:`), restoring `original_value`.
    pub fn mouse_exited(&mut self) {
        self.is_hovering = false;
        self.double_value = self.original_value;
    }

    /// Updates the hovered rating preview from a view-local cursor position (`-mouseMoved:`).
    pub fn mouse_moved(&mut self, location_in_view: NsPoint) {
        if !self.is_hovering {
            return;
        }
        let width = self.bounds.size.width;
        if !width.is_finite() || width <= 0.0 || !location_in_view.x.is_finite() {
            return;
        }
        let max_val = if self.max_value.is_finite() && self.max_value >= 0.0 {
            self.max_value
        } else {
            return;
        };
        let raw = (location_in_view.x / width) * max_val;
        let hover_value = raw.ceil().clamp(0.0, max_val);
        self.double_value = hover_value;
    }

    /// Rebuilds the active `NSTrackingArea` from current `bounds` (`-updateTrackingAreas`).
    pub fn update_tracking_areas(&mut self) {
        self.tracking_area = Some(NsTrackingArea::new(
            self.bounds,
            DEFAULT_RATING_TRACKING_OPTIONS,
        ));
    }

    /// Validates that the indicator bounds contain finite non-negative dimensions.
    pub fn validate_bounds(&self) -> VlcResult<()> {
        let s = self.bounds.size;
        if !s.width.is_finite() || !s.height.is_finite() || s.width < 0.0 || s.height < 0.0 {
            return Err(VlcError::InvalidArg(
                "VLCLibraryRatingIndicator bounds must have finite non-negative dimensions"
                    .to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_initializes_tracking_area_and_original_value() {
        let bounds = NsRect::new(0.0, 0.0, 100.0, 20.0);
        let mut indicator = VlcLibraryRatingIndicator {
            bounds,
            double_value: 3.0,
            ..Default::default()
        };
        indicator.awake_from_nib();

        assert!(!indicator.is_hovering);
        assert_eq!(indicator.original_value, 3.0);
        assert_eq!(
            indicator.tracking_area,
            Some(NsTrackingArea::new(bounds, DEFAULT_RATING_TRACKING_OPTIONS))
        );
        assert!(indicator.validate_bounds().is_ok());
    }

    #[test]
    fn hover_preview_and_exit_restores_original_value() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(NsRect::new(0.0, 0.0, 100.0, 20.0), 2.0, 5.0);

        indicator.mouse_entered();
        assert!(indicator.is_hovering);

        indicator.mouse_moved(NsPoint::new(65.0, 10.0));
        assert_eq!(indicator.double_value(), 4.0);
        assert_eq!(indicator.original_value, 2.0);

        indicator.mouse_moved(NsPoint::new(-5.0, 10.0));
        assert_eq!(indicator.double_value(), 0.0);

        indicator.mouse_exited();
        assert!(!indicator.is_hovering);
        assert_eq!(indicator.double_value(), 2.0);
    }

    #[test]
    fn commit_current_value_persists_hovered_rating() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(NsRect::new(0.0, 0.0, 100.0, 20.0), 1.0, 5.0);

        indicator.mouse_entered();
        indicator.mouse_moved(NsPoint::new(82.0, 10.0));
        assert_eq!(indicator.double_value(), 5.0);

        indicator.commit_current_value();
        assert_eq!(indicator.original_value, 5.0);

        indicator.mouse_exited();
        assert_eq!(indicator.double_value(), 5.0);
    }

    #[test]
    fn set_double_value_respects_hover_state_and_bounds_guard() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(NsRect::new(0.0, 0.0, 0.0, 20.0), 1.0, 5.0);

        indicator.set_double_value(4.0);
        assert_eq!(indicator.double_value(), 4.0);
        assert_eq!(indicator.original_value, 4.0);

        indicator.mouse_entered();
        indicator.set_double_value(2.0);
        assert_eq!(indicator.double_value(), 2.0);
        assert_eq!(indicator.original_value, 4.0);

        // Zero-width bounds should not divide by zero or mutate double_value.
        indicator.mouse_moved(NsPoint::new(50.0, 10.0));
        assert_eq!(indicator.double_value(), 2.0);
    }
}
