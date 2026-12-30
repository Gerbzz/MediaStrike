//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCDefaultValueSlider.m`
//! (with interface declarations from `modules/gui/macosx/views/VLCDefaultValueSlider.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCDefaultValueSlider.m`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Authors: Marvin Scholz <epirat07 -at- gmail -dot- com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel value (`DBL_MAX`) indicating no `defaultValue` is set on the slider.
pub const DEFAULT_VALUE_UNSET: f64 = f64::MAX;

/// Scroll multiplier used when `NSEvent.hasPreciseScrollingDeltas` is true.
pub const PRECISE_SCROLL_SENSITIVITY: f64 = 0.002;

/// Scroll multiplier used for discrete (non-precise) scroll wheel steps.
pub const COARSE_SCROLL_SENSITIVITY: f64 = 0.01;

/// Class name returned by `+[VLCDefaultValueSlider cellClass]`.
pub const DEFAULT_SLIDER_CELL_CLASS: &str = "VLCDefaultValueSliderCell";

/// Subset of AppKit `NSEvent` scroll-wheel properties consumed by `-[VLCDefaultValueSlider scrollWheel:]`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollWheelEvent {
    /// `[event scrollingDeltaY]`
    pub scrolling_delta_y: f64,
    /// `event.hasPreciseScrollingDeltas`
    pub has_precise_scrolling_deltas: bool,
    /// `event.isDirectionInvertedFromDevice`
    pub is_direction_inverted_from_device: bool,
}

impl ScrollWheelEvent {
    /// Constructs a new scroll-wheel event descriptor.
    pub const fn new(
        scrolling_delta_y: f64,
        has_precise_scrolling_deltas: bool,
        is_direction_inverted_from_device: bool,
    ) -> Self {
        Self {
            scrolling_delta_y,
            has_precise_scrolling_deltas,
            is_direction_inverted_from_device,
        }
    }
}

/// Outcome of handling a scroll-wheel event in `-[VLCDefaultValueSlider scrollWheel:]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollWheelOutcome {
    /// `_isScrollable` was false; forwarded to `[super scrollWheel:event]`.
    ForwardedToSuper,
    /// Non-precise scroll event had `deltaY == 0.0`; returned early without modifying value or sending action.
    IgnoredZeroDelta,
    /// Slider `doubleValue` was updated and `sendAction:to:` was invoked.
    Updated { new_value: f64 },
}

/// Pure-Rust representation of `VLCDefaultValueSliderCell : NSSliderCell` backing `VLCDefaultValueSlider`.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultValueSliderCell {
    min_value: f64,
    max_value: f64,
    double_value: f64,
    default_value: f64,
    draw_tick_mark_for_default: bool,
    snaps_to_default: bool,
    needs_display: bool,
}

impl Default for DefaultValueSliderCell {
    fn default() -> Self {
        Self::new(0.0, 100.0, 0.0)
    }
}

impl DefaultValueSliderCell {
    /// Creates a slider cell with `[min_value, max_value]` bounds and an initial `double_value`.
    pub fn new(min_value: f64, max_value: f64, double_value: f64) -> Self {
        let mut cell = Self {
            min_value,
            max_value,
            double_value,
            default_value: DEFAULT_VALUE_UNSET,
            draw_tick_mark_for_default: false,
            snaps_to_default: false,
            needs_display: false,
        };
        cell.set_double_value(double_value);
        cell
    }

    pub const fn min_value(&self) -> f64 {
        self.min_value
    }

    pub const fn max_value(&self) -> f64 {
        self.max_value
    }

    pub const fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Sets the slider value, clamping to `[min_value, max_value]` when `min_value <= max_value`
    /// (matching AppKit `NSSliderCell` bounds clamping).
    pub fn set_double_value(&mut self, value: f64) {
        self.double_value = if self.min_value <= self.max_value && !value.is_nan() {
            value.clamp(self.min_value, self.max_value)
        } else {
            value
        };
        self.needs_display = true;
    }

    pub fn set_min_value(&mut self, min_value: f64) {
        self.min_value = min_value;
        self.set_double_value(self.double_value);
    }

    pub fn set_max_value(&mut self, max_value: f64) {
        self.max_value = max_value;
        self.set_double_value(self.double_value);
    }

    /// Mirrors `-[VLCDefaultValueSliderCell setDefaultValue:]`.
    ///
    /// Values outside `[min_value, max_value]` (or `NaN`) reset `default_value` to `DEFAULT_VALUE_UNSET` (`DBL_MAX`).
    pub fn set_default_value(&mut self, mut value: f64) {
        if value.is_nan() || value > self.max_value || value < self.min_value {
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
        self.needs_display = true;
    }

    /// Mirrors `-[VLCDefaultValueSliderCell defaultValue]`.
    pub const fn default_value(&self) -> f64 {
        self.default_value
    }

    pub const fn draw_tick_mark_for_default(&self) -> bool {
        self.draw_tick_mark_for_default
    }

    pub const fn snaps_to_default(&self) -> bool {
        self.snaps_to_default
    }

    pub const fn needs_display(&self) -> bool {
        self.needs_display
    }

    pub fn clear_needs_display(&mut self) {
        self.needs_display = false;
    }
}

/// Pure-Rust representation of `VLCDefaultValueSlider : NSSlider`.
///
/// Supports an optional `defaultValue` delegated to its `DefaultValueSliderCell` and
/// optional scroll-wheel adjustment controlled by `is_scrollable`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDefaultValueSlider {
    cell: DefaultValueSliderCell,
    is_scrollable: bool,
    action: Option<String>,
    target: Option<String>,
    sent_action_count: u64,
}

impl Default for VlcDefaultValueSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDefaultValueSlider {
    /// Creates a scrollable `VLCDefaultValueSlider` with a default `[0.0, 100.0]` cell.
    pub fn new() -> Self {
        Self {
            cell: DefaultValueSliderCell::default(),
            is_scrollable: true,
            action: None,
            target: None,
            sent_action_count: 0,
        }
    }

    /// Creates a scrollable `VLCDefaultValueSlider` with explicit range and initial value.
    pub fn with_range(min_value: f64, max_value: f64, double_value: f64) -> Self {
        Self {
            cell: DefaultValueSliderCell::new(min_value, max_value, double_value),
            is_scrollable: true,
            action: None,
            target: None,
            sent_action_count: 0,
        }
    }

    /// Mirrors `-[VLCDefaultValueSlider initWithCoder:]`.
    ///
    /// Enforces `NSAssert([self.cell isKindOfClass:[VLCDefaultValueSliderCell class]], ...)`
    /// by returning `VlcError::InvalidArg` if `cell_class != DEFAULT_SLIDER_CELL_CLASS`,
    /// and initializes `_isScrollable = YES`.
    pub fn init_with_coder(cell_class: &str, cell: DefaultValueSliderCell) -> VlcResult<Self> {
        if cell_class != DEFAULT_SLIDER_CELL_CLASS {
            return Err(VlcError::InvalidArg(
                "VLCDefaultSlider cell is not VLCDefaultValueSliderCell".to_string(),
            ));
        }

        Ok(Self {
            cell,
            is_scrollable: true,
            action: None,
            target: None,
            sent_action_count: 0,
        })
    }

    /// Mirrors `+ (Class)cellClass`.
    pub const fn cell_class() -> &'static str {
        DEFAULT_SLIDER_CELL_CLASS
    }

    pub const fn is_scrollable(&self) -> bool {
        self.is_scrollable
    }

    pub fn set_is_scrollable(&mut self, scrollable: bool) {
        self.is_scrollable = scrollable;
    }

    pub const fn min_value(&self) -> f64 {
        self.cell.min_value()
    }

    pub fn set_min_value(&mut self, min_value: f64) {
        self.cell.set_min_value(min_value);
    }

    pub const fn max_value(&self) -> f64 {
        self.cell.max_value()
    }

    pub fn set_max_value(&mut self, max_value: f64) {
        self.cell.set_max_value(max_value);
    }

    pub const fn double_value(&self) -> f64 {
        self.cell.double_value()
    }

    pub fn set_double_value(&mut self, value: f64) {
        self.cell.set_double_value(value);
    }

    pub const fn cell(&self) -> &DefaultValueSliderCell {
        &self.cell
    }

    pub fn cell_mut(&mut self) -> &mut DefaultValueSliderCell {
        &mut self.cell
    }

    pub fn action(&self) -> Option<&str> {
        self.action.as_deref()
    }

    pub fn set_action(&mut self, action: Option<String>) {
        self.action = action;
    }

    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    pub fn set_target(&mut self, target: Option<String>) {
        self.target = target;
    }

    pub const fn sent_action_count(&self) -> u64 {
        self.sent_action_count
    }

    /// Mirrors `-[VLCDefaultValueSlider scrollWheel:]`.
    ///
    /// Computes an increment proportional to `maxValue - minValue` using `0.002` for precise
    /// scrolling deltas or `0.01` for coarse wheel deltas, reverses direction unless
    /// `isDirectionInvertedFromDevice` is set, updates `doubleValue`, and sends `action` to `target`.
    pub fn scroll_wheel(&mut self, event: ScrollWheelEvent) -> ScrollWheelOutcome {
        if !self.is_scrollable {
            return ScrollWheelOutcome::ForwardedToSuper;
        }

        let delta_y = event.scrolling_delta_y;
        let range = self.max_value() - self.min_value();

        // Scroll less for high precision, else it's too fast
        let mut increment = if event.has_precise_scrolling_deltas {
            (range * PRECISE_SCROLL_SENSITIVITY) * delta_y
        } else {
            if delta_y == 0.0 {
                return ScrollWheelOutcome::IgnoredZeroDelta;
            }
            range * COARSE_SCROLL_SENSITIVITY * delta_y
        };

        // If scrolling is inversed, increment in other direction
        if !event.is_direction_inverted_from_device {
            increment = -increment;
        }

        self.set_double_value(self.double_value() - increment);
        self.send_action();

        ScrollWheelOutcome::Updated {
            new_value: self.double_value(),
        }
    }

    /// Mirrors `-[VLCDefaultValueSlider setDefaultValue:]`.
    pub fn set_default_value(&mut self, value: f64) {
        self.cell.set_default_value(value);
    }

    /// Mirrors `-[VLCDefaultValueSlider defaultValue]`.
    pub const fn default_value(&self) -> f64 {
        self.cell.default_value()
    }

    fn send_action(&mut self) {
        self.sent_action_count = self.sent_action_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_coder_validates_cell_class_and_enables_scrolling() {
        assert_eq!(VlcDefaultValueSlider::cell_class(), "VLCDefaultValueSliderCell");

        let cell = DefaultValueSliderCell::new(-50.0, 50.0, 0.0);
        let slider = VlcDefaultValueSlider::init_with_coder("VLCDefaultValueSliderCell", cell)
            .expect("valid cell class should construct slider");
        assert!(slider.is_scrollable());
        assert_eq!(slider.default_value(), DEFAULT_VALUE_UNSET);

        let err = VlcDefaultValueSlider::init_with_coder(
            "NSSliderCell",
            DefaultValueSliderCell::default(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            VlcError::InvalidArg("VLCDefaultSlider cell is not VLCDefaultValueSliderCell".to_string())
        );
    }

    #[test]
    fn scroll_wheel_respects_precision_and_inversion_flags() {
        let mut slider = VlcDefaultValueSlider::with_range(0.0, 100.0, 50.0);

        // Coarse, non-inverted: increment = -(100 * 0.01 * 2) = -2.0; 50 - (-2) = 52.0
        let outcome = slider.scroll_wheel(ScrollWheelEvent::new(2.0, false, false));
        assert_eq!(outcome, ScrollWheelOutcome::Updated { new_value: 52.0 });
        assert_eq!(slider.double_value(), 52.0);
        assert_eq!(slider.sent_action_count(), 1);

        // Precise, inverted: increment = 100 * 0.002 * 5 = 1.0; 52 - 1.0 = 51.0
        let outcome = slider.scroll_wheel(ScrollWheelEvent::new(5.0, true, true));
        assert_eq!(outcome, ScrollWheelOutcome::Updated { new_value: 51.0 });
        assert_eq!(slider.double_value(), 51.0);
        assert_eq!(slider.sent_action_count(), 2);
    }

    #[test]
    fn scroll_wheel_handles_disabled_and_zero_coarse_delta() {
        let mut slider = VlcDefaultValueSlider::with_range(0.0, 100.0, 25.0);

        // Coarse zero delta returns early without firing action
        assert_eq!(
            slider.scroll_wheel(ScrollWheelEvent::new(0.0, false, false)),
            ScrollWheelOutcome::IgnoredZeroDelta
        );
        assert_eq!(slider.double_value(), 25.0);
        assert_eq!(slider.sent_action_count(), 0);

        // Disabled scrolling forwards to super without changing value or firing action
        slider.set_is_scrollable(false);
        assert_eq!(
            slider.scroll_wheel(ScrollWheelEvent::new(10.0, false, false)),
            ScrollWheelOutcome::ForwardedToSuper
        );
        assert_eq!(slider.double_value(), 25.0);
        assert_eq!(slider.sent_action_count(), 0);
    }

    #[test]
    fn default_value_delegates_to_cell_and_validates_bounds() {
        let mut slider = VlcDefaultValueSlider::with_range(0.0, 200.0, 100.0);
        assert_eq!(slider.default_value(), DEFAULT_VALUE_UNSET);

        slider.set_default_value(100.0);
        assert_eq!(slider.default_value(), 100.0);
        assert!(slider.cell().draw_tick_mark_for_default());
        assert!(slider.cell().snaps_to_default());

        // Out-of-range value unsets defaultValue to DBL_MAX
        slider.set_default_value(250.0);
        assert_eq!(slider.default_value(), DEFAULT_VALUE_UNSET);
        assert!(!slider.cell().draw_tick_mark_for_default());
        assert!(!slider.cell().snaps_to_default());
    }
}
