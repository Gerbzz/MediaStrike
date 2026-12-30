//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCDefaultValueSliderCell.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/views/VLCDefaultValueSliderCell.m`
//! - Copyright (C) 2016 VLC authors and VideoLAN (Marvin Scholz)
//! - Portions derived from GNUstep `NSSliderCell`
//!   Copyright (C) 1996, 1999 Free Software Foundation, Inc.
//! - License: GPL-2.0-or-later (and compatible LGPL-2.1-or-later crate provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel value indicating that no default slider value is configured (`DBL_MAX` in C/ObjC).
pub const DEFAULT_VALUE_UNSET: f64 = f64::MAX;

/// Thickness in points of the default value tick mark (`VLCUIUnits.sliderTickThickness`).
pub const SLIDER_TICK_THICKNESS: f64 = 1.0;

/// 2D point in Cocoa/AppKit view coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SliderPoint {
    pub x: f64,
    pub y: f64,
}

impl SliderPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in Cocoa/AppKit view coordinates (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SliderSize {
    pub width: f64,
    pub height: f64,
}

impl SliderSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in Cocoa/AppKit view coordinates (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SliderRect {
    pub origin: SliderPoint,
    pub size: SliderSize,
}

impl SliderRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: SliderPoint::new(x, y),
            size: SliderSize::new(width, height),
        }
    }

    pub const fn width(self) -> f64 {
        self.size.width
    }

    pub const fn height(self) -> f64 {
        self.size.height
    }

    pub fn mid_x(self) -> f64 {
        self.origin.x + (self.size.width * 0.5)
    }

    pub fn mid_y(self) -> f64 {
        self.origin.y + (self.size.height * 0.5)
    }
}

/// RGBA color representation mirroring `NSColor` for tick mark rendering.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SliderColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl SliderColor {
    /// Default tick mark color matching `[NSColor grayColor]`.
    pub const GRAY: Self = Self {
        r: 0.5,
        g: 0.5,
        b: 0.5,
        a: 1.0,
    };

    pub const fn rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for SliderColor {
    fn default() -> Self {
        Self::GRAY
    }
}

/// User interface layout direction (`NSUserInterfaceLayoutDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Backing alignment bitmask mirroring AppKit `NSAlignmentOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AlignmentOptions(pub u32);

impl AlignmentOptions {
    pub const MIN_X_INWARD: u32 = 1 << 0;
    pub const MIN_Y_INWARD: u32 = 1 << 1;
    pub const MAX_X_INWARD: u32 = 1 << 2;
    pub const MAX_Y_INWARD: u32 = 1 << 3;
    pub const WIDTH_INWARD: u32 = 1 << 4;
    pub const HEIGHT_INWARD: u32 = 1 << 5;

    pub const MIN_X_OUTWARD: u32 = 1 << 8;
    pub const MIN_Y_OUTWARD: u32 = 1 << 9;
    pub const MAX_X_OUTWARD: u32 = 1 << 10;
    pub const MAX_Y_OUTWARD: u32 = 1 << 11;
    pub const WIDTH_OUTWARD: u32 = 1 << 12;
    pub const HEIGHT_OUTWARD: u32 = 1 << 13;

    pub const MIN_X_NEAREST: u32 = 1 << 16;
    pub const MIN_Y_NEAREST: u32 = 1 << 17;
    pub const MAX_X_NEAREST: u32 = 1 << 18;
    pub const MAX_Y_NEAREST: u32 = 1 << 19;

    pub const ALL_EDGES_NEAREST: Self = Self(
        Self::MIN_X_NEAREST | Self::MIN_Y_NEAREST | Self::MAX_X_NEAREST | Self::MAX_Y_NEAREST,
    );

    pub const DEFAULT_TICK_ALIGN: Self = Self(
        Self::MIN_X_OUTWARD | Self::MIN_Y_OUTWARD | Self::WIDTH_OUTWARD | Self::MAX_Y_OUTWARD,
    );

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }
}

/// Aligns a rectangle to the backing pixel grid for `scale` (`-[NSView backingAlignedRect:options:]`).
pub fn backing_aligned_rect(rect: SliderRect, scale: f64, options: AlignmentOptions) -> SliderRect {
    let s = if scale > 0.0 && scale.is_finite() {
        scale
    } else {
        1.0
    };

    let min_x = if options.contains(AlignmentOptions::MIN_X_OUTWARD) {
        (rect.origin.x * s).floor() / s
    } else if options.contains(AlignmentOptions::MIN_X_INWARD) {
        (rect.origin.x * s).ceil() / s
    } else if options.contains(AlignmentOptions::MIN_X_NEAREST) {
        (rect.origin.x * s).round() / s
    } else {
        rect.origin.x
    };

    let min_y = if options.contains(AlignmentOptions::MIN_Y_OUTWARD) {
        (rect.origin.y * s).floor() / s
    } else if options.contains(AlignmentOptions::MIN_Y_INWARD) {
        (rect.origin.y * s).ceil() / s
    } else if options.contains(AlignmentOptions::MIN_Y_NEAREST) {
        (rect.origin.y * s).round() / s
    } else {
        rect.origin.y
    };

    let width = if options.contains(AlignmentOptions::WIDTH_OUTWARD) {
        (rect.size.width * s).ceil() / s
    } else if options.contains(AlignmentOptions::WIDTH_INWARD) {
        (rect.size.width * s).floor() / s
    } else if options.contains(AlignmentOptions::MAX_X_OUTWARD) {
        let max_x = ((rect.origin.x + rect.size.width) * s).ceil() / s;
        (max_x - min_x).max(0.0)
    } else if options.contains(AlignmentOptions::MAX_X_INWARD) {
        let max_x = ((rect.origin.x + rect.size.width) * s).floor() / s;
        (max_x - min_x).max(0.0)
    } else if options.contains(AlignmentOptions::MAX_X_NEAREST) {
        let max_x = ((rect.origin.x + rect.size.width) * s).round() / s;
        (max_x - min_x).max(0.0)
    } else {
        rect.size.width
    };

    let height = if options.contains(AlignmentOptions::HEIGHT_OUTWARD) {
        (rect.size.height * s).ceil() / s
    } else if options.contains(AlignmentOptions::HEIGHT_INWARD) {
        (rect.size.height * s).floor() / s
    } else if options.contains(AlignmentOptions::MAX_Y_OUTWARD) {
        let max_y = ((rect.origin.y + rect.size.height) * s).ceil() / s;
        (max_y - min_y).max(0.0)
    } else if options.contains(AlignmentOptions::MAX_Y_INWARD) {
        let max_y = ((rect.origin.y + rect.size.height) * s).floor() / s;
        (max_y - min_y).max(0.0)
    } else if options.contains(AlignmentOptions::MAX_Y_NEAREST) {
        let max_y = ((rect.origin.y + rect.size.height) * s).round() / s;
        (max_y - min_y).max(0.0)
    } else {
        rect.size.height
    };

    SliderRect::new(min_x, min_y, width, height)
}

/// Recorded draw operation for `drawDefaultTickMarkWithFrame:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TickMarkDrawCommand {
    pub rect: SliderRect,
    pub color: SliderColor,
}

/// Result of a full `drawWithFrame:inView:` pass.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SliderDrawPass {
    pub tick_mark: Option<TickMarkDrawCommand>,
    pub knob_redrawn: bool,
}

/// Pure-Rust port of `VLCDefaultValueSliderCell` (`NSSliderCell` subclass).
///
/// Tracks a configurable default value, draws a tick mark at the knob position
/// corresponding to that default value, and snaps the knob to the default value
/// when dragged across it within a knob-width-proportional threshold.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDefaultValueSliderCell {
    pub draw_tick_mark_for_default: bool,
    pub snaps_to_default: bool,
    is_rtl: bool,
    is_flipped: bool,
    default_value: f64,
    normalized_default_value: f64,
    default_tick_mark_color: SliderColor,

    // NSSliderCell / NSControl backing properties used by the cell methods.
    min_value: f64,
    max_value: f64,
    double_value: f64,
    track_rect: SliderRect,
    knob_thickness: f64,
    is_vertical: bool,
    backing_scale_factor: f64,
    needs_display: bool,
}

impl Default for VlcDefaultValueSliderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDefaultValueSliderCell {
    /// Port of `-[VLCDefaultValueSliderCell init]`.
    pub fn new() -> Self {
        let mut cell = Self {
            draw_tick_mark_for_default: false,
            snaps_to_default: false,
            is_rtl: false,
            is_flipped: false,
            default_value: DEFAULT_VALUE_UNSET,
            normalized_default_value: DEFAULT_VALUE_UNSET,
            default_tick_mark_color: SliderColor::GRAY,
            min_value: 0.0,
            max_value: 100.0,
            double_value: 0.0,
            track_rect: SliderRect::new(0.0, 0.0, 100.0, 20.0),
            knob_thickness: 15.0,
            is_vertical: false,
            backing_scale_factor: 1.0,
            needs_display: false,
        };
        cell.setup_self(LayoutDirection::LeftToRight, false);
        cell
    }

    /// Port of `-[VLCDefaultValueSliderCell initWithCoder:]` with explicit view traits.
    pub fn with_layout(layout_direction: LayoutDirection, is_flipped: bool) -> Self {
        let mut cell = Self::new();
        cell.setup_self(layout_direction, is_flipped);
        cell
    }

    /// Port of `-[VLCDefaultValueSliderCell setupSelf]`.
    fn setup_self(&mut self, layout_direction: LayoutDirection, is_flipped: bool) {
        self.default_value = DEFAULT_VALUE_UNSET;
        self.normalized_default_value = DEFAULT_VALUE_UNSET;
        self.is_rtl = layout_direction == LayoutDirection::RightToLeft;
        self.is_flipped = is_flipped;
        self.default_tick_mark_color = SliderColor::GRAY;
    }

    pub fn min_value(&self) -> f64 {
        self.min_value
    }

    pub fn set_min_value(&mut self, min_value: f64) {
        self.min_value = min_value;
        if self.default_value != DEFAULT_VALUE_UNSET {
            let v = self.default_value;
            self.set_default_value(v);
        }
    }

    pub fn max_value(&self) -> f64 {
        self.max_value
    }

    pub fn set_max_value(&mut self, max_value: f64) {
        self.max_value = max_value;
        if self.default_value != DEFAULT_VALUE_UNSET {
            let v = self.default_value;
            self.set_default_value(v);
        }
    }

    pub fn double_value(&self) -> f64 {
        self.double_value
    }

    pub fn set_double_value(&mut self, double_value: f64) {
        self.double_value = double_value;
    }

    pub fn track_rect(&self) -> SliderRect {
        self.track_rect
    }

    pub fn set_track_rect(&mut self, track_rect: SliderRect) {
        self.track_rect = track_rect;
    }

    pub fn knob_thickness(&self) -> f64 {
        self.knob_thickness
    }

    pub fn set_knob_thickness(&mut self, knob_thickness: f64) {
        self.knob_thickness = knob_thickness;
    }

    pub fn is_vertical(&self) -> bool {
        self.is_vertical
    }

    pub fn set_vertical(&mut self, vertical: bool) {
        self.is_vertical = vertical;
    }

    pub fn is_rtl(&self) -> bool {
        self.is_rtl
    }

    pub fn set_rtl(&mut self, rtl: bool) {
        self.is_rtl = rtl;
    }

    pub fn is_flipped(&self) -> bool {
        self.is_flipped
    }

    pub fn set_flipped(&mut self, flipped: bool) {
        self.is_flipped = flipped;
    }

    pub fn backing_scale_factor(&self) -> f64 {
        self.backing_scale_factor
    }

    pub fn set_backing_scale_factor(&mut self, scale: f64) {
        self.backing_scale_factor = scale;
    }

    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    pub fn clear_needs_display(&mut self) {
        self.needs_display = false;
    }

    /// Port of `-[VLCDefaultValueSliderCell setDefaultValue:]`.
    pub fn set_default_value(&mut self, mut value: f64) {
        if value > self.max_value || value < self.min_value {
            value = DEFAULT_VALUE_UNSET;
        }

        if self.default_value == DEFAULT_VALUE_UNSET && value != DEFAULT_VALUE_UNSET {
            self.draw_tick_mark_for_default = true;
            self.snaps_to_default = true;
        } else if value == DEFAULT_VALUE_UNSET {
            self.draw_tick_mark_for_default = false;
            self.snaps_to_default = false;
        }

        self.default_value = value;
        self.normalized_default_value = if value == DEFAULT_VALUE_UNSET {
            DEFAULT_VALUE_UNSET
        } else {
            self.normalized_value(self.default_value)
        };
        self.needs_display = true;
    }

    /// Port of `-[VLCDefaultValueSliderCell defaultValue]`.
    pub fn default_value(&self) -> f64 {
        self.default_value
    }

    /// Port of `-[VLCDefaultValueSliderCell setDefaultTickMarkColor:]`.
    pub fn set_default_tick_mark_color(&mut self, color: SliderColor) {
        self.default_tick_mark_color = color;
        self.needs_display = true;
    }

    /// Port of `-[VLCDefaultValueSliderCell defaultTickMarkColor]`.
    pub fn default_tick_mark_color(&self) -> SliderColor {
        self.default_tick_mark_color
    }

    /// Port of `-[VLCDefaultValueSliderCell drawDefaultTickMarkWithFrame:]`.
    pub fn draw_default_tick_mark_with_frame(&self, rect: SliderRect) -> TickMarkDrawCommand {
        TickMarkDrawCommand {
            rect,
            color: self.default_tick_mark_color,
        }
    }

    /// Port of `-[VLCDefaultValueSliderCell normalizedValue:]`.
    ///
    /// Normalizes `value` from `[min_value, max_value]` onto `[0.0, 100.0]`.
    pub fn normalized_value(&self, value: f64) -> f64 {
        let min = self.min_value;
        let span = self.max_value - min;
        if span == 0.0 {
            return 0.0;
        }
        ((value - min) / span) * 100.0
    }

    /// Port of `-[VLCDefaultValueSliderCell knobRectFlipped:forValue:]`.
    ///
    /// Calculates the knob rect for a given slider value, used to center the
    /// default tick mark where the knob would sit at `default_value`.
    pub fn knob_rect_flipped(&self, _flipped: bool, double_value: f64) -> SliderRect {
        let track_rect = self.track_rect;
        let val = self.normalized_value(double_value) / 100.0;

        let mut result_rect = SliderRect::default();
        if self.is_vertical {
            result_rect.origin.x = -1.0;
            result_rect.origin.y = (track_rect.height() - self.knob_thickness) * val;
            if self.is_rtl {
                result_rect.origin.y =
                    (track_rect.height() - self.knob_thickness) - result_rect.origin.y;
            }
        } else {
            result_rect.origin.x = (track_rect.width() - self.knob_thickness) * val;
            result_rect.origin.y = -1.0;
            if self.is_rtl {
                result_rect.origin.x =
                    (track_rect.width() - self.knob_thickness) - result_rect.origin.x;
            }
        }

        result_rect.size.height = self.knob_thickness;
        result_rect.size.width = self.knob_thickness;

        backing_aligned_rect(
            result_rect,
            self.backing_scale_factor,
            AlignmentOptions::ALL_EDGES_NEAREST,
        )
    }

    /// Port of `-[VLCDefaultValueSliderCell drawWithFrame:inView:]`.
    pub fn draw_with_frame(&self, cell_frame: SliderRect) -> SliderDrawPass {
        let tick_mark = if self.draw_tick_mark_for_default
            && self.default_value != DEFAULT_VALUE_UNSET
        {
            let tick_thickness = SLIDER_TICK_THICKNESS;
            let mut tick_frame = self.knob_rect_flipped(self.is_flipped, self.default_value);

            if self.is_vertical {
                let mid = tick_frame.mid_y();
                tick_frame.origin.x = cell_frame.origin.x;
                tick_frame.origin.y = mid - tick_thickness / 2.0;
                tick_frame.size.width = cell_frame.size.width;
                tick_frame.size.height = tick_thickness;
            } else {
                let mid = tick_frame.mid_x();
                // Ugly workaround: corrects minor alignment issue on non-retina
                let scale = self.backing_scale_factor;
                tick_frame.size.height = cell_frame.size.height;
                tick_frame.origin.y = cell_frame.origin.y;
                if scale > 1.0 {
                    tick_frame.origin.x = mid;
                } else {
                    tick_frame.origin.x = mid - tick_thickness;
                    tick_frame.size.height = cell_frame.size.height - 1.0;
                    tick_frame.origin.y = cell_frame.origin.y - 1.0;
                }
                tick_frame.size.width = tick_thickness;
            }

            let aligned_rect = backing_aligned_rect(
                tick_frame,
                self.backing_scale_factor,
                AlignmentOptions::DEFAULT_TICK_ALIGN,
            );
            Some(self.draw_default_tick_mark_with_frame(aligned_rect))
        } else {
            None
        };

        SliderDrawPass {
            tick_mark,
            knob_redrawn: true,
        }
    }

    /// Port of `-[VLCDefaultValueSliderCell continueTracking:at:inView:]` given the
    /// superclass-updated `tracked_double_value` and `super_result`.
    pub fn apply_continue_tracking(&mut self, tracked_double_value: f64, super_result: bool) -> bool {
        let old_value = self.normalized_value(self.double_value);
        self.double_value = tracked_double_value;
        let new_value = self.normalized_value(self.double_value);

        // If no change, nothing to do.
        if new_value == old_value {
            return super_result;
        }

        // Determine in which direction slider is moving
        let slider_moving_forward = !(old_value > new_value);

        // Calculate snap-threshold
        let track_width = self.track_rect.size.width;
        let thresh = if track_width > 0.0 {
            100.0 * (self.knob_thickness / 3.0) / track_width
        } else {
            0.0
        };

        // Snap to default value
        if self.snaps_to_default
            && self.default_value != DEFAULT_VALUE_UNSET
            && (new_value - self.normalized_default_value).abs() < thresh
        {
            if slider_moving_forward && new_value > self.normalized_default_value {
                self.set_double_value(self.default_value);
            } else if !slider_moving_forward && new_value < self.normalized_default_value {
                self.set_double_value(self.default_value);
            }
        }

        super_result
    }

    /// Convenience port of `continueTracking:at:inView:` computing the slider's
    /// tracked value directly from `current_point` inside `track_rect`.
    pub fn continue_tracking_at(
        &mut self,
        _last_point: SliderPoint,
        current_point: SliderPoint,
    ) -> bool {
        let ratio = if self.is_vertical {
            let usable = (self.track_rect.height() - self.knob_thickness).max(1.0);
            let offset = current_point.y - (self.track_rect.origin.y + self.knob_thickness * 0.5);
            let r = (offset / usable).clamp(0.0, 1.0);
            if self.is_rtl { 1.0 - r } else { r }
        } else {
            let usable = (self.track_rect.width() - self.knob_thickness).max(1.0);
            let offset = current_point.x - (self.track_rect.origin.x + self.knob_thickness * 0.5);
            let r = (offset / usable).clamp(0.0, 1.0);
            if self.is_rtl { 1.0 - r } else { r }
        };

        let tracked_value = self.min_value + ratio * (self.max_value - self.min_value);
        self.apply_continue_tracking(tracked_value, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_value_lifecycle_and_range_clamping() {
        let mut cell = VlcDefaultValueSliderCell::new();
        cell.set_min_value(-10.0);
        cell.set_max_value(10.0);

        assert_eq!(cell.default_value(), DEFAULT_VALUE_UNSET);
        assert!(!cell.draw_tick_mark_for_default);
        assert!(!cell.snaps_to_default);

        // Setting a valid default enables tick mark and snapping.
        cell.set_default_value(0.0);
        assert_eq!(cell.default_value(), 0.0);
        assert!(cell.draw_tick_mark_for_default);
        assert!(cell.snaps_to_default);
        assert!((cell.normalized_value(0.0) - 50.0).abs() < 1e-12);
        assert!(cell.needs_display());

        // Out-of-range value resets to DEFAULT_VALUE_UNSET and disables flags.
        cell.clear_needs_display();
        cell.set_default_value(25.0);
        assert_eq!(cell.default_value(), DEFAULT_VALUE_UNSET);
        assert!(!cell.draw_tick_mark_for_default);
        assert!(!cell.snaps_to_default);
        assert!(cell.needs_display());
    }

    #[test]
    fn snap_to_default_on_forward_and_backward_drag() {
        let mut cell = VlcDefaultValueSliderCell::new();
        cell.set_min_value(0.0);
        cell.set_max_value(100.0);
        cell.set_track_rect(SliderRect::new(0.0, 0.0, 100.0, 20.0));
        cell.set_knob_thickness(15.0); // thresh = 100 * (15/3) / 100 = 5.0
        cell.set_default_value(50.0);

        // Moving forward past 50.0 within threshold (52.0 < 55.0) snaps to 50.0.
        cell.set_double_value(48.0);
        assert!(cell.apply_continue_tracking(52.0, true));
        assert_eq!(cell.double_value(), 50.0);

        // Moving backward past 50.0 within threshold (47.5 > 45.0) snaps to 50.0.
        cell.set_double_value(53.0);
        assert!(cell.apply_continue_tracking(47.5, true));
        assert_eq!(cell.double_value(), 50.0);

        // Moving outside threshold (60.0) does not snap.
        cell.set_double_value(50.0);
        assert!(cell.apply_continue_tracking(60.0, true));
        assert_eq!(cell.double_value(), 60.0);
    }

    #[test]
    fn draw_tick_mark_non_retina_and_retina_alignment() {
        let mut cell = VlcDefaultValueSliderCell::new();
        cell.set_min_value(0.0);
        cell.set_max_value(100.0);
        cell.set_track_rect(SliderRect::new(0.0, 0.0, 115.0, 20.0));
        cell.set_knob_thickness(15.0);
        cell.set_default_value(50.0);
        cell.set_default_tick_mark_color(SliderColor::rgba(0.2, 0.4, 0.6, 1.0));

        let cell_frame = SliderRect::new(0.0, 0.0, 115.0, 20.0);

        // Non-retina (scale 1.0) subtracts 1pt from height and origin.y and shifts x by tickThickness.
        cell.set_backing_scale_factor(1.0);
        let non_retina = cell.draw_with_frame(cell_frame);
        assert!(non_retina.knob_redrawn);
        let tick_nr = non_retina.tick_mark.expect("expected tick mark");
        assert_eq!(tick_nr.rect, SliderRect::new(56.0, -1.0, 1.0, 19.0));
        assert_eq!(tick_nr.color, SliderColor::rgba(0.2, 0.4, 0.6, 1.0));

        // Retina (scale 2.0) places tick at mid with full cell height.
        cell.set_backing_scale_factor(2.0);
        let retina = cell.draw_with_frame(cell_frame);
        let tick_r = retina.tick_mark.expect("expected tick mark");
        assert_eq!(tick_r.rect, SliderRect::new(57.5, 0.0, 1.0, 20.0));
    }

    #[test]
    fn vertical_and_rtl_knob_rect_calculation() {
        let mut cell = VlcDefaultValueSliderCell::with_layout(LayoutDirection::RightToLeft, false);
        cell.set_min_value(0.0);
        cell.set_max_value(100.0);
        cell.set_track_rect(SliderRect::new(0.0, 0.0, 20.0, 115.0));
        cell.set_knob_thickness(15.0);
        cell.set_vertical(true);
        cell.set_default_value(25.0);

        // At 25%, non-RTL y = 100 * 0.25 = 25; RTL mirrors to 100 - 25 = 75.
        let knob = cell.knob_rect_flipped(false, 25.0);
        assert_eq!(knob, SliderRect::new(-1.0, 75.0, 15.0, 15.0));

        let pass = cell.draw_with_frame(SliderRect::new(0.0, 0.0, 20.0, 115.0));
        let tick = pass.tick_mark.expect("expected vertical tick mark");
        assert_eq!(tick.rect, SliderRect::new(0.0, 82.0, 20.0, 1.0));
    }
}
