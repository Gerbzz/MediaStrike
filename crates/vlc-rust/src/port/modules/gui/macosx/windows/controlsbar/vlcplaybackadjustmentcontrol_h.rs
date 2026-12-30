//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCPlaybackAdjustmentControl.h`
//! from `videolan/vlc`.
//!
//! Upstream header:
//! - Path: `modules/gui/macosx/windows/controlsbar/VLCPlaybackAdjustmentControl.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).
//!
//! Upstream declares `@interface VLCPlaybackAdjustmentControl : NSStackView` inside
//! `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`. In Rust, non-nullability of
//! `label`, `unit`, `resetLabel`, and the `change` callback is enforced statically by
//! value types and trait bounds.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/windows/controlsbar/VLCPlaybackAdjustmentControl.h";

/// Upstream superclass declared by `VLCPlaybackAdjustmentControl`.
pub const UPSTREAM_SUPERCLASS: &str = "NSStackView";

/// Stack-view layout orientation mirroring `NSUserInterfaceLayoutOrientationHorizontal`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Number formatting and range constraints derived from `limit` and `fractionDigits`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AdjustmentFormatterSpec {
    pub minimum: f64,
    pub maximum: f64,
    pub allows_floats: bool,
    pub maximum_fraction_digits: usize,
    pub uses_grouping_separator: bool,
}

impl AdjustmentFormatterSpec {
    /// Creates a formatter specification for symmetric bounds `[-limit, limit]`.
    pub fn new(limit: f64, fraction_digits: usize) -> VlcResult<Self> {
        if !limit.is_finite() || limit < 0.0 {
            return Err(VlcError::InvalidArg(
                "adjustment limit must be finite and non-negative".to_string(),
            ));
        }
        Ok(Self {
            minimum: -limit,
            maximum: limit,
            allows_floats: fraction_digits > 0,
            maximum_fraction_digits: fraction_digits,
            uses_grouping_separator: false,
        })
    }

    /// Clamps `value` into `[minimum, maximum]` and normalizes `-0.0` to `0.0`.
    pub fn clamp(&self, value: f64) -> f64 {
        let clamped = value.clamp(self.minimum, self.maximum);
        if clamped == 0.0 { 0.0 } else { clamped }
    }

    /// Formats a value using up to `maximum_fraction_digits` without grouping separators.
    pub fn format_value(&self, value: f64) -> String {
        let clamped = self.clamp(value);
        if !self.allows_floats || self.maximum_fraction_digits == 0 {
            let rounded = clamped.round();
            let normalized = if rounded == 0.0 { 0.0 } else { rounded };
            return format!("{normalized:.0}");
        }

        let formatted = format!("{clamped:.prec$}", prec = self.maximum_fraction_digits);
        if let Some((int_part, frac_part)) = formatted.split_once('.') {
            let trimmed_frac = frac_part.trim_end_matches('0');
            if trimmed_frac.is_empty() {
                if int_part == "-0" {
                    "0".to_string()
                } else {
                    int_part.to_string()
                }
            } else {
                format!("{int_part}.{trimmed_frac}")
            }
        } else {
            formatted
        }
    }
}

/// Configuration parameters passed to
/// `initWithLabel:unit:resetLabel:limit:fractionDigits:increment:change:`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustmentControlConfig {
    pub label: String,
    pub unit: String,
    pub reset_label: String,
    pub limit: f64,
    pub fraction_digits: usize,
    pub increment: f64,
    pub orientation: LayoutOrientation,
}

impl AdjustmentControlConfig {
    /// Validates and constructs an `AdjustmentControlConfig`.
    pub fn new(
        label: impl Into<String>,
        unit: impl Into<String>,
        reset_label: impl Into<String>,
        limit: f64,
        fraction_digits: usize,
        increment: f64,
    ) -> VlcResult<Self> {
        if !limit.is_finite() || limit < 0.0 {
            return Err(VlcError::InvalidArg(
                "limit must be finite and non-negative".to_string(),
            ));
        }
        if !increment.is_finite() || increment <= 0.0 {
            return Err(VlcError::InvalidArg(
                "increment must be finite and strictly positive".to_string(),
            ));
        }
        Ok(Self {
            label: label.into(),
            unit: unit.into(),
            reset_label: reset_label.into(),
            limit,
            fraction_digits,
            increment,
            orientation: LayoutOrientation::Horizontal,
        })
    }
}

/// Public method contract declared by `VLCPlaybackAdjustmentControl.h`.
pub trait PlaybackAdjustmentControl {
    /// Mirrors `- (void)updateValue:(double)value enabled:(BOOL)enabled preservingEdit:(BOOL)preservingEdit`.
    fn update_value(
        &mut self,
        value: f64,
        enabled: bool,
        preserving_edit: bool,
    ) -> VlcResult<()>;

    /// Returns whether the text field and stepper are currently enabled.
    fn is_enabled(&self) -> bool;

    /// Returns whether the reset button is currently enabled (`enabled && value != 0.0`).
    fn is_reset_enabled(&self) -> bool;

    /// Returns the current stepper value.
    fn stepper_value(&self) -> f64;
}

/// Pure-Rust representation of `VLCPlaybackAdjustmentControl`.
///
/// Combines a numeric value field, unit label, continuous stepper, and reset button
/// arranged in a horizontal stack view.
pub struct VlcPlaybackAdjustmentControl {
    config: AdjustmentControlConfig,
    formatter: AdjustmentFormatterSpec,
    text_value: f64,
    stepper_value: f64,
    enabled: bool,
    reset_enabled: bool,
    editing: bool,
    change: Box<dyn FnMut(f64)>,
}

impl fmt::Debug for VlcPlaybackAdjustmentControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPlaybackAdjustmentControl")
            .field("config", &self.config)
            .field("formatter", &self.formatter)
            .field("text_value", &self.text_value)
            .field("stepper_value", &self.stepper_value)
            .field("enabled", &self.enabled)
            .field("reset_enabled", &self.reset_enabled)
            .field("editing", &self.editing)
            .finish_non_exhaustive()
    }
}

impl VlcPlaybackAdjustmentControl {
    /// Mirrors `- (instancetype)initWithLabel:unit:resetLabel:limit:fractionDigits:increment:change:`.
    pub fn init_with_label(
        label: impl Into<String>,
        unit: impl Into<String>,
        reset_label: impl Into<String>,
        limit: f64,
        fraction_digits: usize,
        increment: f64,
        change: impl FnMut(f64) + 'static,
    ) -> VlcResult<Self> {
        let config = AdjustmentControlConfig::new(
            label,
            unit,
            reset_label,
            limit,
            fraction_digits,
            increment,
        )?;
        Self::new(config, change)
    }

    /// Constructs a control from a pre-validated [`AdjustmentControlConfig`].
    pub fn new(
        config: AdjustmentControlConfig,
        change: impl FnMut(f64) + 'static,
    ) -> VlcResult<Self> {
        let formatter = AdjustmentFormatterSpec::new(config.limit, config.fraction_digits)?;
        Ok(Self {
            config,
            formatter,
            text_value: 0.0,
            stepper_value: 0.0,
            enabled: true,
            reset_enabled: false,
            editing: false,
            change: Box::new(change),
        })
    }

    /// Returns the immutable configuration for this adjustment control.
    pub const fn config(&self) -> &AdjustmentControlConfig {
        &self.config
    }

    /// Returns the formatter specification governing min/max bounds and precision.
    pub const fn formatter(&self) -> &AdjustmentFormatterSpec {
        &self.formatter
    }

    /// Returns the current value displayed by the numeric field.
    pub const fn text_value(&self) -> f64 {
        self.text_value
    }

    /// Returns whether the numeric field currently has an active text editor.
    pub const fn is_editing(&self) -> bool {
        self.editing
    }

    /// Updates whether the numeric field currently has an active field editor.
    pub fn set_editing(&mut self, editing: bool) {
        self.editing = editing;
    }

    /// Formats the current `text_value` according to `formatter`.
    pub fn formatted_text(&self) -> String {
        self.formatter.format_value(self.text_value)
    }

    /// Mirrors `- (void)updateValue:(double)value enabled:(BOOL)enabled preservingEdit:(BOOL)preservingEdit`.
    pub fn update_value(
        &mut self,
        value: f64,
        enabled: bool,
        preserving_edit: bool,
    ) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "adjustment value must be finite".to_string(),
            ));
        }

        let clamped = self.formatter.clamp(value);
        self.enabled = enabled;
        if !preserving_edit || !self.editing {
            self.text_value = clamped;
        }
        self.stepper_value = clamped;
        self.reset_enabled = enabled && clamped != 0.0;
        Ok(())
    }

    /// Simulates an `adjust:` action from the text field (`None` represents invalid/empty objectValue).
    ///
    /// When disabled or given `None` / non-finite input, reverts `text_value` to `stepper_value`
    /// without invoking `change`, matching the upstream `adjust:` guard.
    pub fn commit_text_input(&mut self, input: Option<f64>) -> bool {
        match (self.enabled, input) {
            (true, Some(val)) if val.is_finite() => {
                let clamped = self.formatter.clamp(val);
                (self.change)(clamped);
                true
            }
            _ => {
                self.text_value = self.stepper_value;
                false
            }
        }
    }

    /// Simulates stepping the `NSStepper` by `steps * increment` and invoking `change`.
    pub fn step_by(&mut self, steps: i32) -> bool {
        if !self.enabled {
            self.text_value = self.stepper_value;
            return false;
        }
        let next = self
            .formatter
            .clamp(self.stepper_value + (steps as f64) * self.config.increment);
        (self.change)(next);
        true
    }

    /// Simulates clicking the reset button, invoking `change(0.0)` when enabled.
    pub fn reset(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        (self.change)(0.0);
        true
    }
}

impl PlaybackAdjustmentControl for VlcPlaybackAdjustmentControl {
    fn update_value(
        &mut self,
        value: f64,
        enabled: bool,
        preserving_edit: bool,
    ) -> VlcResult<()> {
        VlcPlaybackAdjustmentControl::update_value(self, value, enabled, preserving_edit)
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn is_reset_enabled(&self) -> bool {
        self.reset_enabled
    }

    fn stepper_value(&self) -> f64 {
        self.stepper_value
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn initializes_and_validates_bounds() {
        assert!(AdjustmentControlConfig::new("Delay", "ms", "Reset", -10.0, 0, 50.0).is_err());
        assert!(AdjustmentControlConfig::new("Delay", "ms", "Reset", 100.0, 0, 0.0).is_err());
        assert!(
            AdjustmentControlConfig::new("Delay", "ms", "Reset", f64::NAN, 0, 50.0).is_err()
        );

        let control = VlcPlaybackAdjustmentControl::init_with_label(
            "Audio Delay",
            "ms",
            "Reset Audio Delay",
            10_000.0,
            0,
            50.0,
            |_| {},
        )
        .expect("valid control parameters");

        assert_eq!(control.config().label, "Audio Delay");
        assert_eq!(control.config().unit, "ms");
        assert_eq!(control.config().reset_label, "Reset Audio Delay");
        assert_eq!(control.config().orientation, LayoutOrientation::Horizontal);
        assert!(!control.formatter().allows_floats);
        assert!(!control.is_reset_enabled());
    }

    #[test]
    fn update_value_preserves_edit_and_toggles_reset() {
        let mut control = VlcPlaybackAdjustmentControl::init_with_label(
            "Playback Rate",
            "x",
            "Reset Speed",
            8.0,
            2,
            0.25,
            |_| {},
        )
        .expect("valid control");

        control
            .update_value(1.5, true, false)
            .expect("update should succeed");
        assert_eq!(control.text_value(), 1.5);
        assert_eq!(control.stepper_value(), 1.5);
        assert!(control.is_enabled());
        assert!(control.is_reset_enabled());
        assert_eq!(control.formatted_text(), "1.5");

        control.set_editing(true);
        control
            .update_value(0.0, true, true)
            .expect("update while editing");
        assert_eq!(control.text_value(), 1.5);
        assert_eq!(control.stepper_value(), 0.0);
        assert!(!control.is_reset_enabled());

        control
            .update_value(-0.0, false, false)
            .expect("non-preserving update");
        assert_eq!(control.text_value(), 0.0);
        assert!(!control.is_enabled());
        assert!(!control.is_reset_enabled());
    }

    #[test]
    fn step_commit_and_reset_invoke_change_callback() {
        let recorded = Rc::new(RefCell::new(Vec::new()));
        let recorded_cb = Rc::clone(&recorded);

        let mut control = VlcPlaybackAdjustmentControl::init_with_label(
            "Subtitle Delay",
            "s",
            "Reset Subtitle Delay",
            1.0,
            3,
            0.5,
            move |val| recorded_cb.borrow_mut().push(val),
        )
        .expect("valid control");

        assert!(control.step_by(3));
        assert!(!control.commit_text_input(None));
        assert!(control.commit_text_input(Some(-0.25)));
        assert!(control.reset());

        control
            .update_value(0.5, false, false)
            .expect("disable control");
        assert!(!control.step_by(1));
        assert!(!control.reset());

        assert_eq!(*recorded.borrow(), vec![1.0, -0.25, 0.0]);
    }
}
