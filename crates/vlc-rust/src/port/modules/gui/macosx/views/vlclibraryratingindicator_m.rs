//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCLibraryRatingIndicator.m`
//! (and interface `modules/gui/macosx/views/VLCLibraryRatingIndicator.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Bob Moriasi <official.bobmoriasi@gmail.com>
//! - License: GPL-2.0-or-later (distributed within the LGPL-2.1-or-later / GPL-2.0-or-later
//!   MediaStrike `vlc-rust` port).

use crate::prelude::*;

/// Default maximum rating value for Cocoa star-rating level indicators.
pub const DEFAULT_MAX_RATING: f64 = 5.0;

/// Tracking option matching `NSTrackingMouseEnteredAndExited`.
pub const NS_TRACKING_MOUSE_ENTERED_AND_EXITED: u32 = 1 << 0;
/// Tracking option matching `NSTrackingMouseMoved`.
pub const NS_TRACKING_MOUSE_MOVED: u32 = 1 << 1;
/// Tracking option matching `NSTrackingActiveInKeyWindow`.
pub const NS_TRACKING_ACTIVE_IN_KEY_WINDOW: u32 = 1 << 5;

/// Combined tracking-area mask configured by `VLCLibraryRatingIndicator::updateTrackingAreas`.
pub const RATING_TRACKING_OPTIONS: u32 = NS_TRACKING_ACTIVE_IN_KEY_WINDOW
    | NS_TRACKING_MOUSE_ENTERED_AND_EXITED
    | NS_TRACKING_MOUSE_MOVED;

/// 2D point mirroring AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D extent mirroring AppKit `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }
}

/// Minimal mouse event representation mirroring `NSEvent` location data.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MouseEvent {
    pub location_in_window: Point,
}

impl MouseEvent {
    pub const fn with_window_location(x: f64, y: f64) -> Self {
        Self {
            location_in_window: Point::new(x, y),
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTrackingArea`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackingArea {
    pub id: u64,
    pub rect: Rect,
    pub options: u32,
}

impl TrackingArea {
    pub const fn new(id: u64, rect: Rect, options: u32) -> Self {
        Self { id, rect, options }
    }
}

/// Clips `value` to `[min, max]` matching VLC's `VLC_CLIP(v, min, max)` macro
/// (`__MIN(__MAX(v, min), max)`) without panicking on `NaN` or non-finite inputs.
pub fn vlc_clip_f64(value: f64, min: f64, max: f64) -> f64 {
    let clamped_low = if value > min { value } else { min };
    if clamped_low < max {
        clamped_low
    } else {
        max
    }
}

/// Interactive rating level indicator state machine ported from `VLCLibraryRatingIndicator`.
///
/// Tracks hover preview state independently from the committed `original_value` so that
/// moving the cursor over the indicator previews a candidate rating without overwriting
/// the persisted value unless [`Self::commit_current_value`] or a non-hovering
/// [`Self::set_double_value`] occurs.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryRatingIndicator {
    is_hovering: bool,
    original_value: f64,
    double_value: f64,
    max_value: f64,
    bounds: Rect,
    window_origin: Point,
    tracking_area: Option<TrackingArea>,
    tracking_areas: Vec<TrackingArea>,
    next_tracking_area_id: u64,
}

impl Default for VlcLibraryRatingIndicator {
    fn default() -> Self {
        Self {
            is_hovering: false,
            original_value: 0.0,
            double_value: 0.0,
            max_value: DEFAULT_MAX_RATING,
            bounds: Rect::default(),
            window_origin: Point::default(),
            tracking_area: None,
            tracking_areas: Vec::new(),
            next_tracking_area_id: 1,
        }
    }
}

impl VlcLibraryRatingIndicator {
    /// Creates a new rating indicator with the given view `bounds` and `max_value`.
    pub fn new(bounds: Rect, max_value: f64) -> Self {
        Self {
            bounds,
            max_value,
            ..Self::default()
        }
    }

    /// Validated constructor checking finite non-negative bounds and maximum rating.
    pub fn try_new(bounds: Rect, max_value: f64) -> VlcResult<Self> {
        if !max_value.is_finite() || max_value < 0.0 {
            return Err(VlcError::InvalidArg(
                "max_value must be finite and non-negative".to_string(),
            ));
        }
        if !bounds.size.width.is_finite()
            || !bounds.size.height.is_finite()
            || bounds.size.width < 0.0
            || bounds.size.height < 0.0
        {
            return Err(VlcError::InvalidArg(
                "bounds size must be finite and non-negative".to_string(),
            ));
        }
        Ok(Self::new(bounds, max_value))
    }

    /// Returns whether the pointer is currently hovering inside the indicator.
    pub const fn is_hovering(&self) -> bool {
        self.is_hovering
    }

    /// Returns the stored non-hover baseline value (`originalValue`).
    pub const fn original_value(&self) -> f64 {
        self.original_value
    }

    /// Returns the currently displayed rating value (`doubleValue`).
    pub const fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Returns the maximum rating value (`maxValue`).
    pub const fn max_value(&self) -> f64 {
        self.max_value
    }

    /// Updates `maxValue`.
    pub fn set_max_value(&mut self, max_value: f64) {
        self.max_value = max_value;
    }

    /// Returns the view bounds rectangle (`bounds`).
    pub const fn bounds(&self) -> Rect {
        self.bounds
    }

    /// Updates the view bounds rectangle (`bounds`).
    pub fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    /// Returns the view origin in window coordinates used by [`Self::convert_point_from_window`].
    pub const fn window_origin(&self) -> Point {
        self.window_origin
    }

    /// Sets the view origin in window coordinates used by [`Self::convert_point_from_window`].
    pub fn set_window_origin(&mut self, window_origin: Point) {
        self.window_origin = window_origin;
    }

    /// Returns the active tracking area (`trackingArea`), if installed.
    pub const fn tracking_area(&self) -> Option<TrackingArea> {
        self.tracking_area
    }

    /// Returns all currently registered tracking areas on the view.
    pub fn tracking_areas(&self) -> &[TrackingArea] {
        &self.tracking_areas
    }

    /// Converts a window-space point to view-local coordinates (`[self convertPoint:p fromView:nil]`).
    pub fn convert_point_from_window(&self, location_in_window: Point) -> Point {
        Point {
            x: location_in_window.x - self.window_origin.x + self.bounds.origin.x,
            y: location_in_window.y - self.window_origin.y + self.bounds.origin.y,
        }
    }

    /// Port of `- (void)awakeFromNib`.
    ///
    /// Installs tracking areas and snapshots `double_value` into `original_value`.
    pub fn awake_from_nib(&mut self) {
        self.update_tracking_areas();
        self.original_value = self.double_value;
    }

    /// Port of `- (void)mouseEntered:(NSEvent *)event`.
    ///
    /// Enters hover-preview mode and snapshots the current `double_value` into `original_value`.
    pub fn mouse_entered(&mut self, _event: &MouseEvent) {
        self.is_hovering = true;
        self.original_value = self.double_value;
    }

    /// Port of `- (void)mouseExited:(NSEvent *)event`.
    ///
    /// Exits hover-preview mode and restores `double_value` back to `original_value`.
    pub fn mouse_exited(&mut self, _event: &MouseEvent) {
        self.is_hovering = false;
        self.set_double_value(self.original_value);
    }

    /// Port of `- (void)mouseMoved:(NSEvent *)event`.
    ///
    /// While hovering, maps horizontal cursor position within `bounds` to `[0, max_value]`,
    /// rounds up via `ceil`, clips via `VLC_CLIP`, and updates `double_value` for preview.
    pub fn mouse_moved(&mut self, event: &MouseEvent) {
        if self.is_hovering {
            let location_in_view = self.convert_point_from_window(event.location_in_window);
            let mut hover_value = (location_in_view.x / self.bounds.size.width) * self.max_value;
            hover_value = hover_value.ceil();
            hover_value = vlc_clip_f64(hover_value, 0.0, self.max_value);
            self.set_double_value(hover_value);
        }
    }

    /// Port of `- (void)commitCurrentValue`.
    ///
    /// Persists the currently displayed `double_value` as `original_value`.
    pub fn commit_current_value(&mut self) {
        self.original_value = self.double_value;
    }

    /// Port of `- (void)setDoubleValue:(double)doubleValue`.
    ///
    /// Updates `double_value`, and synchronizes `original_value` when not hovering.
    pub fn set_double_value(&mut self, double_value: f64) {
        self.double_value = double_value;
        if !self.is_hovering {
            self.original_value = self.double_value;
        }
    }

    /// Port of `- (void)updateTrackingAreas`.
    ///
    /// Removes any previously installed `tracking_area` and registers a fresh one covering
    /// `self.bounds` with [`RATING_TRACKING_OPTIONS`].
    pub fn update_tracking_areas(&mut self) {
        if let Some(previous) = self.tracking_area.take() {
            self.tracking_areas.retain(|area| area.id != previous.id);
        }

        let new_area = TrackingArea::new(
            self.next_tracking_area_id,
            self.bounds,
            RATING_TRACKING_OPTIONS,
        );
        self.next_tracking_area_id = self.next_tracking_area_id.saturating_add(1);
        self.tracking_areas.push(new_area);
        self.tracking_area = Some(new_area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_sets_tracking_area_and_baseline() {
        let bounds = Rect::new(0.0, 0.0, 100.0, 20.0);
        let mut indicator = VlcLibraryRatingIndicator::new(bounds, DEFAULT_MAX_RATING);
        indicator.set_double_value(3.0);
        indicator.awake_from_nib();

        let area = indicator
            .tracking_area()
            .expect("tracking area should be installed");
        assert_eq!(area.rect, bounds);
        assert_eq!(area.options, RATING_TRACKING_OPTIONS);
        assert_eq!(indicator.tracking_areas().len(), 1);
        assert_eq!(indicator.original_value(), 3.0);
        assert!(!indicator.is_hovering());
    }

    #[test]
    fn hover_preview_and_exit_restores_original_value() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(Rect::new(0.0, 0.0, 100.0, 20.0), 5.0);
        indicator.set_double_value(2.0);
        indicator.awake_from_nib();

        indicator.mouse_entered(&MouseEvent::with_window_location(10.0, 10.0));
        assert!(indicator.is_hovering());
        assert_eq!(indicator.original_value(), 2.0);

        // 51.0 / 100.0 * 5.0 = 2.55 -> ceil = 3.0
        indicator.mouse_moved(&MouseEvent::with_window_location(51.0, 10.0));
        assert_eq!(indicator.double_value(), 3.0);
        assert_eq!(indicator.original_value(), 2.0);

        indicator.mouse_exited(&MouseEvent::with_window_location(120.0, 10.0));
        assert!(!indicator.is_hovering());
        assert_eq!(indicator.double_value(), 2.0);
        assert_eq!(indicator.original_value(), 2.0);
    }

    #[test]
    fn commit_current_value_persists_hovered_rating() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(Rect::new(0.0, 0.0, 100.0, 20.0), 5.0);
        indicator.set_window_origin(Point::new(50.0, 10.0));
        indicator.set_double_value(1.0);
        indicator.awake_from_nib();

        indicator.mouse_entered(&MouseEvent::with_window_location(55.0, 15.0));
        // Window x = 125.0 -> view x = 75.0 -> (75 / 100) * 5 = 3.75 -> ceil = 4.0
        indicator.mouse_moved(&MouseEvent::with_window_location(125.0, 15.0));
        assert_eq!(indicator.double_value(), 4.0);

        indicator.commit_current_value();
        assert_eq!(indicator.original_value(), 4.0);

        indicator.mouse_exited(&MouseEvent::with_window_location(200.0, 15.0));
        assert_eq!(indicator.double_value(), 4.0);
        assert_eq!(indicator.original_value(), 4.0);
    }

    #[test]
    fn mouse_moved_clamps_bounds_and_ignores_when_not_hovering() {
        let mut indicator =
            VlcLibraryRatingIndicator::new(Rect::new(0.0, 0.0, 100.0, 20.0), 5.0);
        indicator.set_double_value(2.0);

        // Not hovering yet: mouse_moved must be ignored.
        indicator.mouse_moved(&MouseEvent::with_window_location(90.0, 10.0));
        assert_eq!(indicator.double_value(), 2.0);

        indicator.mouse_entered(&MouseEvent::with_window_location(0.0, 0.0));
        indicator.mouse_moved(&MouseEvent::with_window_location(-25.0, 10.0));
        assert_eq!(indicator.double_value(), 0.0);

        indicator.mouse_moved(&MouseEvent::with_window_location(150.0, 10.0));
        assert_eq!(indicator.double_value(), 5.0);

        // Zero-width bounds must clip safely without panicking on NaN / infinity.
        let mut zero_width = VlcLibraryRatingIndicator::new(Rect::new(0.0, 0.0, 0.0, 20.0), 5.0);
        zero_width.mouse_entered(&MouseEvent::with_window_location(0.0, 0.0));
        zero_width.mouse_moved(&MouseEvent::with_window_location(0.0, 10.0));
        assert_eq!(zero_width.double_value(), 0.0);
        zero_width.mouse_moved(&MouseEvent::with_window_location(10.0, 10.0));
        assert_eq!(zero_width.double_value(), 5.0);
    }

    #[test]
    fn update_tracking_areas_replaces_prior_area_and_try_new_validates() {
        assert!(VlcLibraryRatingIndicator::try_new(Rect::new(0.0, 0.0, -1.0, 20.0), 5.0).is_err());
        assert!(VlcLibraryRatingIndicator::try_new(Rect::new(0.0, 0.0, 50.0, 20.0), -1.0).is_err());

        let mut indicator =
            VlcLibraryRatingIndicator::try_new(Rect::new(0.0, 0.0, 80.0, 16.0), 5.0)
                .expect("valid bounds and max_value");
        indicator.awake_from_nib();
        let first_id = indicator.tracking_area().expect("first area").id;

        let new_bounds = Rect::new(0.0, 0.0, 120.0, 24.0);
        indicator.set_bounds(new_bounds);
        indicator.update_tracking_areas();

        let second_area = indicator.tracking_area().expect("second area");
        assert_ne!(second_area.id, first_id);
        assert_eq!(second_area.rect, new_bounds);
        assert_eq!(indicator.tracking_areas().len(), 1);
    }
}
