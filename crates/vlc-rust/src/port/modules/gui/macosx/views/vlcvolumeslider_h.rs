//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCVolumeSlider.h`.
//!
//! Upstream header: `modules/gui/macosx/views/VLCVolumeSlider.h`
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 at gmail dot com>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Sentinel value indicating no default value is set on a default-value slider
/// (mirrors Objective-C `DBL_MAX` from `VLCDefaultValueSlider.h`).
pub const DEFAULT_VALUE_UNSET: f64 = f64::MAX;

/// Objective-C cell class name associated with `VLCVolumeSlider`.
pub const VLC_VOLUME_SLIDER_CELL_CLASS: &str = "VLCVolumeSliderCell";

/// Visual appearance style applied to the volume slider cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VolumeSliderStyle {
    #[default]
    Light,
    Dark,
}

/// Interface contract inherited from `VLCDefaultValueSlider` (`NSSlider` subclass).
pub trait DefaultValueSlider {
    /// Returns whether the slider responds to mouse/trackpad scroll-wheel input.
    fn is_scrollable(&self) -> bool;

    /// Enables or disables scroll-wheel adjustments on the slider.
    fn set_scrollable(&mut self, scrollable: bool);

    /// Returns the configured default value, or [`DEFAULT_VALUE_UNSET`] if unset.
    fn default_value(&self) -> f64;

    /// Sets the default snap/tickmark value, or unsets it when given [`DEFAULT_VALUE_UNSET`].
    fn set_default_value(&mut self, value: f64) -> VlcResult<()>;
}

/// Custom volume slider inheriting `VLCDefaultValueSlider` behavior (`VLCVolumeSlider`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVolumeSlider {
    min_value: f64,
    max_value: f64,
    value: f64,
    default_value: f64,
    is_scrollable: bool,
    clips_to_bounds: bool,
    style: VolumeSliderStyle,
}

impl Default for VlcVolumeSlider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVolumeSlider {
    /// Creates a new `VlcVolumeSlider` with normalized `[0.0, 1.0]` bounds and no default value.
    pub const fn new() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            value: 0.0,
            default_value: DEFAULT_VALUE_UNSET,
            is_scrollable: false,
            clips_to_bounds: true,
            style: VolumeSliderStyle::Light,
        }
    }

    /// Creates a `VlcVolumeSlider` with an explicit finite `[min, max]` range.
    pub fn with_range(min: f64, max: f64) -> VlcResult<Self> {
        let mut slider = Self::new();
        slider.set_range(min, max)?;
        Ok(slider)
    }

    /// Returns the associated cell class identifier (`VLCVolumeSliderCell`).
    pub const fn cell_class() -> &'static str {
        VLC_VOLUME_SLIDER_CELL_CLASS
    }

    /// Returns the minimum slider value.
    pub const fn min_value(&self) -> f64 {
        self.min_value
    }

    /// Returns the maximum slider value.
    pub const fn max_value(&self) -> f64 {
        self.max_value
    }

    /// Updates the slider range and clamps the current value to `[min, max]`.
    ///
    /// If an active default value falls outside the new range, it is unset.
    pub fn set_range(&mut self, min: f64, max: f64) -> VlcResult<()> {
        if !min.is_finite() || !max.is_finite() || min > max {
            return Err(VlcError::InvalidArg(format!(
                "invalid slider range [{min}, {max}]"
            )));
        }
        self.min_value = min;
        self.max_value = max;
        self.value = self.value.clamp(min, max);
        if self.has_default_value() && (self.default_value < min || self.default_value > max) {
            self.default_value = DEFAULT_VALUE_UNSET;
        }
        Ok(())
    }

    /// Returns the current slider value.
    pub const fn value(&self) -> f64 {
        self.value
    }

    /// Sets the current slider value, clamping finite inputs to `[min_value, max_value]`.
    pub fn set_value(&mut self, value: f64) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(format!(
                "slider value must be finite, got {value}"
            )));
        }
        self.value = value.clamp(self.min_value, self.max_value);
        Ok(())
    }

    /// Returns `true` when a default value other than [`DEFAULT_VALUE_UNSET`] is configured.
    pub fn has_default_value(&self) -> bool {
        self.default_value < DEFAULT_VALUE_UNSET
    }

    /// Clears the configured default value back to [`DEFAULT_VALUE_UNSET`].
    pub fn unset_default_value(&mut self) {
        self.default_value = DEFAULT_VALUE_UNSET;
    }

    /// Returns whether subviews/drawing clip to the slider bounds.
    pub const fn clips_to_bounds(&self) -> bool {
        self.clips_to_bounds
    }

    /// Sets whether drawing clips to the slider bounds.
    pub fn set_clips_to_bounds(&mut self, clips: bool) {
        self.clips_to_bounds = clips;
    }

    /// Returns the active appearance style (`Light` or `Dark`).
    pub const fn style(&self) -> VolumeSliderStyle {
        self.style
    }

    /// Updates the slider appearance style based on effective dark-mode state.
    pub fn update_effective_appearance(&mut self, should_show_dark: bool) {
        self.style = if should_show_dark {
            VolumeSliderStyle::Dark
        } else {
            VolumeSliderStyle::Light
        };
    }
}

impl DefaultValueSlider for VlcVolumeSlider {
    fn is_scrollable(&self) -> bool {
        self.is_scrollable
    }

    fn set_scrollable(&mut self, scrollable: bool) {
        self.is_scrollable = scrollable;
    }

    fn default_value(&self) -> f64 {
        self.default_value
    }

    fn set_default_value(&mut self, value: f64) -> VlcResult<()> {
        if value == DEFAULT_VALUE_UNSET {
            self.default_value = DEFAULT_VALUE_UNSET;
            return Ok(());
        }
        if !value.is_finite() || value < self.min_value || value > self.max_value {
            return Err(VlcError::InvalidArg(format!(
                "default value {value} outside slider range [{}, {}]",
                self.min_value, self.max_value
            )));
        }
        self.default_value = value;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_constants_match_header_contract() {
        let slider = VlcVolumeSlider::new();
        assert_eq!(VlcVolumeSlider::cell_class(), "VLCVolumeSliderCell");
        assert_eq!(slider.default_value(), DEFAULT_VALUE_UNSET);
        assert!(!slider.has_default_value());
        assert!(!slider.is_scrollable());
        assert!(slider.clips_to_bounds());
        assert_eq!(slider.style(), VolumeSliderStyle::Light);
        assert_eq!(slider.min_value(), 0.0);
        assert_eq!(slider.max_value(), 1.0);
    }

    #[test]
    fn default_value_validation_and_unset() {
        let mut slider = VlcVolumeSlider::with_range(0.0, 200.0).unwrap();
        assert!(slider.set_default_value(100.0).is_ok());
        assert!(slider.has_default_value());
        assert_eq!(slider.default_value(), 100.0);

        assert!(slider.set_default_value(250.0).is_err());
        assert!(slider.set_default_value(f64::NAN).is_err());
        assert_eq!(slider.default_value(), 100.0);

        assert!(slider.set_default_value(DEFAULT_VALUE_UNSET).is_ok());
        assert!(!slider.has_default_value());
    }

    #[test]
    fn range_clamping_scrollable_and_appearance() {
        let mut slider = VlcVolumeSlider::with_range(0.0, 100.0).unwrap();
        slider.set_default_value(90.0).unwrap();
        slider.set_value(150.0).unwrap();
        assert_eq!(slider.value(), 100.0);

        slider.set_range(0.0, 50.0).unwrap();
        assert_eq!(slider.value(), 50.0);
        assert!(!slider.has_default_value());

        slider.set_scrollable(true);
        assert!(slider.is_scrollable());

        slider.update_effective_appearance(true);
        assert_eq!(slider.style(), VolumeSliderStyle::Dark);
        slider.update_effective_appearance(false);
        assert_eq!(slider.style(), VolumeSliderStyle::Light);
    }
}
