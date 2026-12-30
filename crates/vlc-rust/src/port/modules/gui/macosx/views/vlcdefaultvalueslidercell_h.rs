//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/views/VLCDefaultValueSliderCell.h`
//!
//! Original copyright and license:
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 -at- gmail -dot- com>
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / compatible with MediaStrike's LGPL-2.1-or-later crate.
//!
//! `VLCDefaultValueSliderCell.h` declares the public interface of
//! `VLCDefaultValueSliderCell`, an `NSSliderCell` subclass used by
//! `VLCDefaultValueSlider` to display a customizable tick mark at a default
//! value and optionally snap the slider knob to that default value.

use std::fmt;

use crate::prelude::*;

/// Sentinel value (`DBL_MAX`) indicating that no `defaultValue` is configured.
///
/// Mirrors the header note on `VLCDefaultValueSliderCell.defaultValue`:
/// setting `defaultValue` to `DBL_MAX` disables the default tick mark and snap.
pub const NO_DEFAULT_VALUE: f64 = f64::MAX;

/// Two-dimensional point in Cocoa cell/view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The origin point `(0.0, 0.0)` (`NSZeroPoint`).
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Returns `true` if both coordinates are finite numbers.
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Two-dimensional extent in Cocoa cell/view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The zero size `(0.0, 0.0)` (`NSZeroSize`).
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Returns `true` if both dimensions are finite and non-negative.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

/// Axis-aligned rectangle in Cocoa cell/view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a rectangle from explicit components (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// The zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        origin: NsPoint::ZERO,
        size: NsSize::ZERO,
    };

    /// Returns `true` if origin and size are finite and dimensions are non-negative.
    pub fn is_valid(self) -> bool {
        self.origin.is_finite() && self.size.is_valid()
    }

    /// Returns `true` if the rectangle has strictly positive finite area.
    pub fn is_non_empty(self) -> bool {
        self.is_valid() && self.size.width > 0.0 && self.size.height > 0.0
    }
}

/// RGBA color value mirroring AppKit's `NSColor` for tick-mark rendering.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl NsColor {
    /// Default gray tick-mark color matching `[NSColor grayColor]` (`0.5` white).
    pub const GRAY: Self = Self {
        red: 0.5,
        green: 0.5,
        blue: 0.5,
        alpha: 1.0,
    };

    /// Creates a validated RGBA color with components clamped to `[0.0, 1.0]`.
    pub fn rgba(red: f64, green: f64, blue: f64, alpha: f64) -> VlcResult<Self> {
        if !red.is_finite() || !green.is_finite() || !blue.is_finite() || !alpha.is_finite() {
            return Err(VlcError::InvalidArg(
                "NsColor components must be finite".to_owned(),
            ));
        }
        Ok(Self {
            red: red.clamp(0.0, 1.0),
            green: green.clamp(0.0, 1.0),
            blue: blue.clamp(0.0, 1.0),
            alpha: alpha.clamp(0.0, 1.0),
        })
    }
}

impl Default for NsColor {
    fn default() -> Self {
        Self::GRAY
    }
}

/// Recorded fill operation emitted by `drawDefaultTickMarkWithFrame:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TickMarkDrawOp {
    pub rect: NsRect,
    pub color: NsColor,
}

/// Subclass customization hook mirroring `- (void)drawDefaultTickMarkWithFrame:(NSRect)rect`.
///
/// Upstream notes that subclasses may override `drawDefaultTickMarkWithFrame:` to
/// customize how the default-value tick mark is drawn within `rect`.
pub trait VlcDefaultValueSliderCellDrawing {
    /// Draws the tick mark for `defaultValue` in the given `rect`.
    fn draw_default_tick_mark_with_frame(&mut self, rect: NsRect) -> VlcResult<TickMarkDrawOp>;
}

/// Pure-Rust representation of `@interface VLCDefaultValueSliderCell : NSSliderCell`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDefaultValueSliderCell {
    /// Indicates if a tick mark should be drawn for `defaultValue` (`drawTickMarkForDefault`).
    draw_tick_mark_for_default: bool,
    /// Indicates if the slider knob should snap to `defaultValue` (`snapsToDefault`).
    snaps_to_default: bool,
    /// The default value of the slider, or `NO_DEFAULT_VALUE` (`DBL_MAX`) when unset.
    default_value: f64,
    /// Normalized default value in `[0.0, 100.0]`, or `NO_DEFAULT_VALUE` when unset.
    normalized_default_value: f64,
    /// Color of the default tick mark (`defaultTickMarkColor`).
    default_tick_mark_color: NsColor,
    /// Slider minimum value (`NSSliderCell.minValue`).
    min_value: f64,
    /// Slider maximum value (`NSSliderCell.maxValue`).
    max_value: f64,
    /// Current slider value (`NSSliderCell.doubleValue`).
    double_value: f64,
    /// Control-view redraw invalidation flag (`setNeedsDisplay:`).
    needs_display: bool,
    /// Most recent tick-mark draw operation executed by `draw_default_tick_mark_with_frame`.
    last_drawn_tick_mark: Option<TickMarkDrawOp>,
}

impl Default for VlcDefaultValueSliderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDefaultValueSliderCell {
    /// Creates a new `VlcDefaultValueSliderCell` with default `[0.0, 100.0]` bounds
    /// and no default value configured (`NO_DEFAULT_VALUE`).
    pub const fn new() -> Self {
        Self {
            draw_tick_mark_for_default: false,
            snaps_to_default: false,
            default_value: NO_DEFAULT_VALUE,
            normalized_default_value: NO_DEFAULT_VALUE,
            default_tick_mark_color: NsColor::GRAY,
            min_value: 0.0,
            max_value: 100.0,
            double_value: 0.0,
            needs_display: false,
            last_drawn_tick_mark: None,
        }
    }

    /// Creates a `VlcDefaultValueSliderCell` with explicit `[min_value, max_value]` bounds.
    pub fn with_range(min_value: f64, max_value: f64) -> VlcResult<Self> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(VlcError::InvalidArg(
                "slider min_value and max_value must be finite with min_value <= max_value"
                    .to_owned(),
            ));
        }
        let mut cell = Self::new();
        cell.min_value = min_value;
        cell.max_value = max_value;
        cell.double_value = min_value;
        Ok(cell)
    }

    /// Returns whether a tick mark should be drawn for `default_value` (`drawTickMarkForDefault`).
    pub const fn draw_tick_mark_for_default(&self) -> bool {
        self.draw_tick_mark_for_default
    }

    /// Sets whether a tick mark should be drawn for `default_value` (`setDrawTickMarkForDefault:`).
    pub fn set_draw_tick_mark_for_default(&mut self, draw: bool) {
        if self.draw_tick_mark_for_default != draw {
            self.draw_tick_mark_for_default = draw;
            self.needs_display = true;
        }
    }

    /// Returns whether the slider knob should snap to `default_value` (`snapsToDefault`).
    pub const fn snaps_to_default(&self) -> bool {
        self.snaps_to_default
    }

    /// Sets whether the slider knob should snap to `default_value` (`setSnapsToDefault:`).
    pub fn set_snaps_to_default(&mut self, snaps: bool) {
        self.snaps_to_default = snaps;
    }

    /// Returns the default value of the slider, or `NO_DEFAULT_VALUE` (`f64::MAX`) when disabled.
    pub const fn default_value(&self) -> f64 {
        self.default_value
    }

    /// Returns `true` when a concrete `default_value` (not `NO_DEFAULT_VALUE`) is active.
    pub fn has_default_value(&self) -> bool {
        self.default_value != NO_DEFAULT_VALUE
    }

    /// Sets the default value of the slider (`setDefaultValue:`).
    ///
    /// Values outside `[min_value, max_value]` or non-finite values normalize to
    /// `NO_DEFAULT_VALUE` (`DBL_MAX`), disabling the default tick mark and snapping.
    /// Transitioning from `NO_DEFAULT_VALUE` to a valid value automatically enables
    /// both `draw_tick_mark_for_default` and `snaps_to_default`.
    pub fn set_default_value(&mut self, value: f64) {
        let clamped = if !value.is_finite() || value > self.max_value || value < self.min_value {
            NO_DEFAULT_VALUE
        } else {
            value
        };

        if self.default_value == NO_DEFAULT_VALUE && clamped != NO_DEFAULT_VALUE {
            self.draw_tick_mark_for_default = true;
            self.snaps_to_default = true;
        } else if clamped == NO_DEFAULT_VALUE {
            self.draw_tick_mark_for_default = false;
            self.snaps_to_default = false;
        }

        self.default_value = clamped;
        self.normalized_default_value = if clamped == NO_DEFAULT_VALUE {
            NO_DEFAULT_VALUE
        } else {
            self.normalized_value(clamped)
        };
        self.needs_display = true;
    }

    /// Returns the cached normalized default value in `[0.0, 100.0]`, or `NO_DEFAULT_VALUE`.
    pub const fn normalized_default_value(&self) -> f64 {
        self.normalized_default_value
    }

    /// Returns the color used to render the default tick mark (`defaultTickMarkColor`).
    pub const fn default_tick_mark_color(&self) -> NsColor {
        self.default_tick_mark_color
    }

    /// Sets the color used to render the default tick mark (`setDefaultTickMarkColor:`).
    pub fn set_default_tick_mark_color(&mut self, color: NsColor) {
        self.default_tick_mark_color = color;
        self.needs_display = true;
    }

    /// Returns the slider's minimum value (`minValue`).
    pub const fn min_value(&self) -> f64 {
        self.min_value
    }

    /// Returns the slider's maximum value (`maxValue`).
    pub const fn max_value(&self) -> f64 {
        self.max_value
    }

    /// Returns the slider's current value (`doubleValue`).
    pub const fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Sets the slider's current value, clamping within `[min_value, max_value]`.
    pub fn set_double_value(&mut self, value: f64) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "slider double_value must be finite".to_owned(),
            ));
        }
        self.double_value = value.clamp(self.min_value, self.max_value);
        self.needs_display = true;
        Ok(())
    }

    /// Normalizes `value` from `[min_value, max_value]` into `[0.0, 100.0]`.
    pub fn normalized_value(&self, value: f64) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= 0.0 || !span.is_finite() {
            return 0.0;
        }
        ((value - self.min_value) / span) * 100.0
    }

    /// Returns whether the owning control view needs redrawing (`needsDisplay`).
    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Clears or sets the redraw flag.
    pub fn set_needs_display(&mut self, needs_display: bool) {
        self.needs_display = needs_display;
    }

    /// Returns the most recent tick-mark draw operation recorded by
    /// `draw_default_tick_mark_with_frame`.
    pub const fn last_drawn_tick_mark(&self) -> Option<TickMarkDrawOp> {
        self.last_drawn_tick_mark
    }

    /// Draws the tick mark for `default_value` in `rect` (`drawDefaultTickMarkWithFrame:`).
    pub fn draw_default_tick_mark_with_frame(
        &mut self,
        rect: NsRect,
    ) -> VlcResult<TickMarkDrawOp> {
        if !rect.is_valid() {
            return Err(VlcError::InvalidArg(
                "tick mark rect must have finite origin and non-negative finite size".to_owned(),
            ));
        }
        let op = TickMarkDrawOp {
            rect,
            color: self.default_tick_mark_color,
        };
        self.last_drawn_tick_mark = Some(op);
        Ok(op)
    }
}

impl VlcDefaultValueSliderCellDrawing for VlcDefaultValueSliderCell {
    fn draw_default_tick_mark_with_frame(&mut self, rect: NsRect) -> VlcResult<TickMarkDrawOp> {
        VlcDefaultValueSliderCell::draw_default_tick_mark_with_frame(self, rect)
    }
}

impl fmt::Display for VlcDefaultValueSliderCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.has_default_value() {
            write!(
                f,
                "VlcDefaultValueSliderCell(range=[{}, {}], value={}, default={}, draw_tick={}, snap={})",
                self.min_value,
                self.max_value,
                self.double_value,
                self.default_value,
                self.draw_tick_mark_for_default,
                self.snaps_to_default
            )
        } else {
            write!(
                f,
                "VlcDefaultValueSliderCell(range=[{}, {}], value={}, default=none)",
                self.min_value, self.max_value, self.double_value
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cell_starts_with_no_default_value_and_gray_color() {
        let cell = VlcDefaultValueSliderCell::new();
        assert_eq!(cell.default_value(), NO_DEFAULT_VALUE);
        assert!(!cell.has_default_value());
        assert!(!cell.draw_tick_mark_for_default());
        assert!(!cell.snaps_to_default());
        assert_eq!(cell.default_tick_mark_color(), NsColor::GRAY);
        assert_eq!(cell.min_value(), 0.0);
        assert_eq!(cell.max_value(), 100.0);
    }

    #[test]
    fn setting_and_clearing_default_value_toggles_tick_and_snap_flags() {
        let mut cell = VlcDefaultValueSliderCell::with_range(-12.0, 12.0).expect("valid range");
        cell.set_default_value(0.0);
        assert!(cell.has_default_value());
        assert_eq!(cell.default_value(), 0.0);
        assert_eq!(cell.normalized_default_value(), 50.0);
        assert!(cell.draw_tick_mark_for_default());
        assert!(cell.snaps_to_default());
        assert!(cell.needs_display());

        // Out-of-range value disables default value and resets both flags.
        cell.set_needs_display(false);
        cell.set_default_value(20.0);
        assert!(!cell.has_default_value());
        assert_eq!(cell.default_value(), NO_DEFAULT_VALUE);
        assert!(!cell.draw_tick_mark_for_default());
        assert!(!cell.snaps_to_default());
        assert!(cell.needs_display());
    }

    #[test]
    fn default_tick_mark_color_and_draw_frame_record_fill_op() {
        let mut cell = VlcDefaultValueSliderCell::new();
        let accent = NsColor::rgba(0.95, 0.45, 0.1, 1.0).expect("finite color");
        cell.set_default_tick_mark_color(accent);
        assert_eq!(cell.default_tick_mark_color(), accent);
        assert!(cell.needs_display());

        let rect = NsRect::new(49.5, 0.0, 1.0, 16.0);
        let op = cell
            .draw_default_tick_mark_with_frame(rect)
            .expect("valid tick rect");
        assert_eq!(op.rect, rect);
        assert_eq!(op.color, accent);
        assert_eq!(cell.last_drawn_tick_mark(), Some(op));
    }

    #[test]
    fn invalid_inputs_are_rejected_cleanly() {
        assert!(matches!(
            VlcDefaultValueSliderCell::with_range(10.0, 5.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            NsColor::rgba(f64::NAN, 0.0, 0.0, 1.0),
            Err(VlcError::InvalidArg(_))
        ));

        let mut cell = VlcDefaultValueSliderCell::new();
        assert!(matches!(
            cell.set_double_value(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            cell.draw_default_tick_mark_with_frame(NsRect::new(0.0, 0.0, -2.0, 8.0)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
