//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCPlaybackAdjustmentControl.m`
//! (and its interface in `VLCPlaybackAdjustmentControl.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

/// Horizontal spacing between arranged subviews (`VLCUIUnits.smallSpacing`, 4 pt).
pub const SMALL_SPACING: f64 = 4.0;

/// AppKit `NSLayoutPriorityFittingSizeCompression` priority used for the value text field.
pub const FITTING_SIZE_COMPRESSION_PRIORITY: f32 = 250.0;

/// macOS 11+ SF Symbol name used for the reset button image.
pub const RESET_SYSTEM_SYMBOL_NAME: &str = "arrow.counterclockwise";

/// Legacy AppKit fallback image name (`NSImageNameRefreshTemplate`).
pub const RESET_FALLBACK_IMAGE_NAME: &str = "NSRefreshTemplate";

/// Text alignment matching `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TextAlignment {
    Left,
    Right,
    Center,
    Justified,
    Natural,
}

/// Stack view layout orientation matching `NSUserInterfaceLayoutOrientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Stack view alignment matching `NSLayoutAttribute` values used by `NSStackView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAlignment {
    CenterY,
    Top,
    Bottom,
    Leading,
    Trailing,
}

/// Stack view distribution matching `NSStackViewDistribution`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StackDistribution {
    Fill,
    FillEqually,
    FillProportionally,
    EqualSpacing,
    EqualCentering,
}

/// Ordered subview roles arranged in `VLCPlaybackAdjustmentControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ControlChild {
    ValueField,
    UnitLabel,
    Stepper,
    ResetButton,
}

/// Control that initiated an `adjust:` action.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdjustmentSource {
    ValueField,
    Stepper,
}

/// Number formatter mirroring `AdjustmentFormatter(limit, fractionDigits)`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentFormatter {
    limit: f64,
    fraction_digits: usize,
    uses_grouping_separator: bool,
    allows_floats: bool,
}

impl AdjustmentFormatter {
    /// Creates a decimal formatter bounded to `[-limit, +limit]` with `fraction_digits` decimals.
    pub fn new(limit: f64, fraction_digits: usize) -> Self {
        let sanitized_limit = if limit.is_finite() { limit.abs() } else { 0.0 };
        Self {
            limit: sanitized_limit,
            fraction_digits,
            uses_grouping_separator: false,
            allows_floats: fraction_digits > 0,
        }
    }

    /// Lower bound (`-limit`).
    pub fn minimum(&self) -> f64 {
        if self.limit == 0.0 { 0.0 } else { -self.limit }
    }

    /// Upper bound (`+limit`).
    pub fn maximum(&self) -> f64 {
        self.limit
    }

    /// Maximum number of fractional digits permitted (`maximumFractionDigits`).
    pub fn maximum_fraction_digits(&self) -> usize {
        self.fraction_digits
    }

    /// Whether decimal separators / floating-point values are permitted (`allowsFloats`).
    pub fn allows_floats(&self) -> bool {
        self.allows_floats
    }

    /// Whether grouping separators are emitted (`usesGroupingSeparator`, always `false`).
    pub fn uses_grouping_separator(&self) -> bool {
        self.uses_grouping_separator
    }

    /// Formats a value using decimal style with no grouping separator and trimmed trailing zeros.
    pub fn format(&self, value: f64) -> String {
        if !value.is_finite() {
            return String::new();
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        let mut formatted = format!("{normalized:.prec$}", prec = self.fraction_digits);
        if self.fraction_digits > 0 {
            while formatted.ends_with('0') {
                formatted.pop();
            }
            if formatted.ends_with('.') {
                formatted.pop();
            }
        }
        if formatted == "-0" {
            formatted.clear();
            formatted.push('0');
        }
        formatted
    }

    /// Parses and bounds-checks a numeric string, returning `None` if invalid.
    pub fn parse(&self, text: &str) -> Option<f64> {
        self.parse_result(text).ok()
    }

    /// Parses and bounds-checks a numeric string, returning a `VlcResult<f64>`.
    pub fn parse_result(&self, text: &str) -> VlcResult<f64> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty adjustment value".to_owned()));
        }
        if !self.allows_floats && trimmed.contains('.') {
            return Err(VlcError::InvalidArg(
                "fractional digits disallowed when fraction_digits == 0".to_owned(),
            ));
        }
        let parsed: f64 = trimmed
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid number: {trimmed:?}")))?;
        if !parsed.is_finite() {
            return Err(VlcError::InvalidArg(
                "non-finite adjustment value".to_owned(),
            ));
        }
        if parsed < -self.limit || parsed > self.limit {
            return Err(VlcError::InvalidArg(format!(
                "adjustment value {parsed} outside [{}, {}]",
                -self.limit, self.limit
            )));
        }
        Ok(if parsed == 0.0 { 0.0 } else { parsed })
    }
}

/// State for the editable numeric `NSTextField` (`_value`).
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentTextFieldState {
    pub text: String,
    pub double_value: f64,
    pub has_valid_object_value: bool,
    pub enabled: bool,
    pub is_editing: bool,
    pub sends_action_on_end_editing: bool,
    pub accessibility_label: String,
    pub monospaced_digits: bool,
    pub alignment: TextAlignment,
    pub horizontal_hugging_priority: f32,
    pub formatter: AdjustmentFormatter,
}

/// State for the `NSStepper` (`_stepper`).
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentStepperState {
    pub double_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub increment: f64,
    pub value_wraps: bool,
    pub continuous: bool,
    pub enabled: bool,
    pub has_valid_object_value: bool,
    pub accessibility_label: String,
}

/// State for the reset `NSButton` (`_reset`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjustmentResetButtonState {
    pub enabled: bool,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub symbol_name: &'static str,
    pub fallback_image_name: &'static str,
}

/// Stack layout configuration of `VLCPlaybackAdjustmentControl`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentStackLayout {
    pub orientation: LayoutOrientation,
    pub alignment: LayoutAlignment,
    pub spacing: f64,
    pub distribution: StackDistribution,
    pub arranged_subviews: [ControlChild; 4],
}

/// Pure-Rust representation of `VLCPlaybackAdjustmentControl` (`NSStackView`).
pub struct VlcPlaybackAdjustmentControl {
    value: AdjustmentTextFieldState,
    unit: String,
    stepper: AdjustmentStepperState,
    reset: AdjustmentResetButtonState,
    layout: AdjustmentStackLayout,
    change: Box<dyn FnMut(f64)>,
}

impl fmt::Debug for VlcPlaybackAdjustmentControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlaybackAdjustmentControl")
            .field("value", &self.value)
            .field("unit", &self.unit)
            .field("stepper", &self.stepper)
            .field("reset", &self.reset)
            .field("layout", &self.layout)
            .finish_non_exhaustive()
    }
}

impl VlcPlaybackAdjustmentControl {
    /// Initializes a playback adjustment control mirroring
    /// `initWithLabel:unit:resetLabel:limit:fractionDigits:increment:change:`.
    pub fn new(
        label: impl Into<String>,
        unit: impl Into<String>,
        reset_label: impl Into<String>,
        limit: f64,
        fraction_digits: usize,
        increment: f64,
        change: impl FnMut(f64) + 'static,
    ) -> Self {
        let label = label.into();
        let unit = unit.into();
        let reset_label = reset_label.into();
        let formatter = AdjustmentFormatter::new(limit, fraction_digits);
        let min_value = formatter.minimum();
        let max_value = formatter.maximum();
        let sanitized_increment = if increment.is_finite() {
            increment.abs()
        } else {
            0.0
        };

        let value = AdjustmentTextFieldState {
            text: String::new(),
            double_value: 0.0,
            has_valid_object_value: false,
            enabled: true,
            is_editing: false,
            sends_action_on_end_editing: true,
            accessibility_label: label.clone(),
            monospaced_digits: true,
            alignment: TextAlignment::Right,
            horizontal_hugging_priority: FITTING_SIZE_COMPRESSION_PRIORITY,
            formatter,
        };

        let stepper = AdjustmentStepperState {
            double_value: 0.0,
            min_value,
            max_value,
            increment: sanitized_increment,
            value_wraps: false,
            continuous: true,
            enabled: true,
            has_valid_object_value: true,
            accessibility_label: label,
        };

        let reset = AdjustmentResetButtonState {
            enabled: true,
            tool_tip: reset_label.clone(),
            accessibility_label: reset_label,
            symbol_name: RESET_SYSTEM_SYMBOL_NAME,
            fallback_image_name: RESET_FALLBACK_IMAGE_NAME,
        };

        let layout = AdjustmentStackLayout {
            orientation: LayoutOrientation::Horizontal,
            alignment: LayoutAlignment::CenterY,
            spacing: SMALL_SPACING,
            distribution: StackDistribution::Fill,
            arranged_subviews: [
                ControlChild::ValueField,
                ControlChild::UnitLabel,
                ControlChild::Stepper,
                ControlChild::ResetButton,
            ],
        };

        Self {
            value,
            unit,
            stepper,
            reset,
            layout,
            change: Box::new(change),
        }
    }

    /// Mirrors `- (void)updateValue:(double)value enabled:(BOOL)enabled preservingEdit:(BOOL)preservingEdit`.
    pub fn update_value(&mut self, value: f64, enabled: bool, preserving_edit: bool) {
        let clamped = if value.is_finite() {
            let v = value.clamp(self.stepper.min_value, self.stepper.max_value);
            if v == 0.0 { 0.0 } else { v }
        } else {
            self.stepper.double_value
        };

        self.value.enabled = enabled;
        if !preserving_edit || !self.value.is_editing {
            self.value.double_value = clamped;
            self.value.text = self.value.formatter.format(clamped);
            self.value.has_valid_object_value = true;
        }
        self.stepper.double_value = clamped;
        self.stepper.enabled = enabled;
        self.reset.enabled = enabled && value != 0.0;
    }

    /// Mirrors `- (void)adjust:(NSControl *)sender`.
    pub fn adjust(&mut self, sender: AdjustmentSource) {
        let (sender_enabled, sender_has_object, sender_value) = match sender {
            AdjustmentSource::ValueField => (
                self.value.enabled,
                self.value.has_valid_object_value,
                self.value.double_value,
            ),
            AdjustmentSource::Stepper => (
                self.stepper.enabled,
                self.stepper.has_valid_object_value,
                self.stepper.double_value,
            ),
        };

        if !sender_enabled || !sender_has_object {
            let reverted = self.stepper.double_value;
            self.value.double_value = reverted;
            self.value.text = self.value.formatter.format(reverted);
            self.value.has_valid_object_value = true;
            return;
        }

        (self.change)(sender_value);
    }

    /// Mirrors `- (void)reset:(NSButton *)sender`, invoking the change callback with `0.0`.
    pub fn reset(&mut self) {
        (self.change)(0.0);
    }

    /// Simulates clicking the reset button, invoking `reset()` only when enabled.
    pub fn press_reset(&mut self) {
        if self.reset.enabled {
            self.reset();
        }
    }

    /// Marks the text field as having an active field editor (`currentEditor != nil`).
    pub fn begin_editing(&mut self) {
        self.value.is_editing = true;
    }

    /// Ends text editing (`currentEditor == nil`).
    pub fn end_editing(&mut self) {
        self.value.is_editing = false;
    }

    /// Updates the text field's raw input and parsed `objectValue` validity using its formatter.
    pub fn set_text_input(&mut self, input: &str) {
        self.value.text = input.to_owned();
        match self.value.formatter.parse(input) {
            Some(parsed) => {
                self.value.double_value = parsed;
                self.value.has_valid_object_value = true;
            }
            None => {
                self.value.has_valid_object_value = false;
            }
        }
    }

    /// Steps the stepper by `steps * increment` (clamped without wrapping) and triggers `adjust`.
    pub fn step_by(&mut self, steps: i32) {
        if self.stepper.enabled {
            let next = (self.stepper.double_value + f64::from(steps) * self.stepper.increment)
                .clamp(self.stepper.min_value, self.stepper.max_value);
            self.stepper.double_value = if next == 0.0 { 0.0 } else { next };
        }
        self.adjust(AdjustmentSource::Stepper);
    }

    /// Returns the value text field state.
    pub fn value_field(&self) -> &AdjustmentTextFieldState {
        &self.value
    }

    /// Returns the unit label string.
    pub fn unit_label(&self) -> &str {
        &self.unit
    }

    /// Returns the stepper state.
    pub fn stepper(&self) -> &AdjustmentStepperState {
        &self.stepper
    }

    /// Returns the reset button state.
    pub fn reset_button(&self) -> &AdjustmentResetButtonState {
        &self.reset
    }

    /// Returns the stack view layout configuration.
    pub fn layout(&self) -> &AdjustmentStackLayout {
        &self.layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn formatter_bounds_and_decimal_rules() {
        let float_fmt = AdjustmentFormatter::new(60.0, 2);
        assert!(float_fmt.allows_floats());
        assert!(!float_fmt.uses_grouping_separator());
        assert_eq!(float_fmt.minimum(), -60.0);
        assert_eq!(float_fmt.maximum(), 60.0);
        assert_eq!(float_fmt.format(1.5), "1.5");
        assert_eq!(float_fmt.format(-0.0), "0");
        assert_eq!(float_fmt.parse(" -12.25 "), Some(-12.25));
        assert_eq!(float_fmt.parse("61.0"), None);

        let int_fmt = AdjustmentFormatter::new(10.0, 0);
        assert!(!int_fmt.allows_floats());
        assert_eq!(int_fmt.parse("5"), Some(5.0));
        assert_eq!(int_fmt.parse("5.5"), None);
    }

    #[test]
    fn update_value_preserves_active_edit_and_updates_reset_enabled() {
        let recorded = Rc::new(RefCell::new(Vec::new()));
        let recorded_cb = Rc::clone(&recorded);
        let mut control = VlcPlaybackAdjustmentControl::new(
            "Audio delay",
            "ms",
            "Reset audio delay",
            5000.0,
            0,
            50.0,
            move |v| recorded_cb.borrow_mut().push(v),
        );

        assert_eq!(control.layout().spacing, 4.0);
        assert_eq!(control.layout().orientation, LayoutOrientation::Horizontal);
        assert_eq!(control.unit_label(), "ms");

        control.update_value(0.0, true, false);
        assert!(!control.reset_button().enabled);
        assert_eq!(control.value_field().text, "0");

        control.begin_editing();
        control.set_text_input("250");
        control.update_value(100.0, true, true);
        assert_eq!(control.value_field().text, "250");
        assert_eq!(control.stepper().double_value, 100.0);
        assert!(control.reset_button().enabled);

        control.update_value(100.0, true, false);
        assert_eq!(control.value_field().text, "100");
        assert!(recorded.borrow().is_empty());
    }

    #[test]
    fn invalid_input_reverts_to_stepper_without_firing_callback() {
        let recorded = Rc::new(RefCell::new(Vec::new()));
        let recorded_cb = Rc::clone(&recorded);
        let mut control = VlcPlaybackAdjustmentControl::new(
            "Subtitle delay",
            "s",
            "Reset subtitle delay",
            60.0,
            1,
            0.5,
            move |v| recorded_cb.borrow_mut().push(v),
        );

        control.update_value(2.5, true, false);
        control.set_text_input("not-a-number");
        control.adjust(AdjustmentSource::ValueField);

        assert_eq!(control.value_field().double_value, 2.5);
        assert_eq!(control.value_field().text, "2.5");
        assert!(control.value_field().has_valid_object_value);
        assert!(recorded.borrow().is_empty());
    }

    #[test]
    fn stepper_and_reset_emit_expected_values() {
        let recorded = Rc::new(RefCell::new(Vec::new()));
        let recorded_cb = Rc::clone(&recorded);
        let mut control = VlcPlaybackAdjustmentControl::new(
            "Speed",
            "x",
            "Reset speed",
            4.0,
            2,
            0.25,
            move |v| recorded_cb.borrow_mut().push(v),
        );

        control.update_value(1.0, true, false);
        control.step_by(2);
        control.step_by(100);
        control.press_reset();

        assert_eq!(&*recorded.borrow(), &[1.5, 4.0, 0.0]);
    }
}
