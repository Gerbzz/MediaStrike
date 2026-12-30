//! Pure-Rust port of `modules/gui/macosx/views/VLCDefaultValueSlider.h` from `videolan/vlc`.
//!
//! Upstream file: `modules/gui/macosx/views/VLCDefaultValueSlider.h`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Authors: Marvin Scholz <epirat07 -at- gmail -dot- com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel value (`DBL_MAX` in upstream C/Objective-C) indicating that no
/// default value is currently configured on [`VlcDefaultValueSlider`].
pub const VLC_DEFAULT_VALUE_SLIDER_UNSET: f64 = f64::MAX;

/// Contract mirroring the Objective-C `@interface VLCDefaultValueSlider : NSSlider`
/// declared in `modules/gui/macosx/views/VLCDefaultValueSlider.h`.
pub trait DefaultValueSliderInterface {
    /// Indicates if the slider is scrollable with the mouse or trackpad scrollwheel.
    fn is_scrollable(&self) -> bool;

    /// Sets whether the slider is scrollable with the mouse or trackpad scrollwheel.
    fn set_is_scrollable(&mut self, scrollable: bool);

    /// Sets the default value to which the slider will snap and draw a tickmark for.
    ///
    /// To unset the default value, pass [`VLC_DEFAULT_VALUE_SLIDER_UNSET`] (`f64::MAX`).
    /// When setting a default value, it must lie within `[min_value, max_value]` and
    /// be strictly smaller than `f64::MAX`.
    fn set_default_value(&mut self, value: f64) -> VlcResult<()>;

    /// Gets the default value.
    ///
    /// If the returned value equals [`VLC_DEFAULT_VALUE_SLIDER_UNSET`] (`f64::MAX`),
    /// no default value is currently set.
    fn default_value(&self) -> f64;
}

/// Custom slider model allowing a `default_value` tickmark/snap target and
/// optional mouse/trackpad scroll-wheel adjustment.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDefaultValueSlider {
    /// Indicates if the slider is scrollable with the mouse or trackpad scrollwheel.
    pub is_scrollable: bool,
    min_value: f64,
    max_value: f64,
    double_value: f64,
    default_value: f64,
}

impl Default for VlcDefaultValueSlider {
    fn default() -> Self {
        Self {
            is_scrollable: false,
            min_value: 0.0,
            max_value: 100.0,
            double_value: 0.0,
            default_value: VLC_DEFAULT_VALUE_SLIDER_UNSET,
        }
    }
}

impl VlcDefaultValueSlider {
    /// Creates a new slider with the given `[min_value, max_value]` bounds.
    ///
    /// Returns [`VlcError::InvalidArg`] if either bound is non-finite, reaches
    /// `f64::MAX`, or if `min_value > max_value`.
    pub fn new(min_value: f64, max_value: f64) -> VlcResult<Self> {
        Self::validate_bounds(min_value, max_value)?;
        Ok(Self {
            is_scrollable: false,
            min_value,
            max_value,
            double_value: min_value,
            default_value: VLC_DEFAULT_VALUE_SLIDER_UNSET,
        })
    }

    fn validate_bounds(min_value: f64, max_value: f64) -> VlcResult<()> {
        if !min_value.is_finite() || !max_value.is_finite() {
            return Err(VlcError::InvalidArg(
                "slider bounds must be finite".to_string(),
            ));
        }
        if min_value >= VLC_DEFAULT_VALUE_SLIDER_UNSET
            || max_value >= VLC_DEFAULT_VALUE_SLIDER_UNSET
        {
            return Err(VlcError::InvalidArg(
                "slider bounds must be smaller than f64::MAX".to_string(),
            ));
        }
        if min_value > max_value {
            return Err(VlcError::InvalidArg(
                "min_value cannot exceed max_value".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns the minimum slider bound.
    pub fn min_value(&self) -> f64 {
        self.min_value
    }

    /// Returns the maximum slider bound.
    pub fn max_value(&self) -> f64 {
        self.max_value
    }

    /// Updates the slider's `[min_value, max_value]` bounds, clamping the current
    /// value and unsetting `default_value` if it falls outside the new range.
    pub fn set_bounds(&mut self, min_value: f64, max_value: f64) -> VlcResult<()> {
        Self::validate_bounds(min_value, max_value)?;
        self.min_value = min_value;
        self.max_value = max_value;
        self.double_value = self.double_value.clamp(min_value, max_value);
        if self.has_default_value()
            && (self.default_value < min_value || self.default_value > max_value)
        {
            self.default_value = VLC_DEFAULT_VALUE_SLIDER_UNSET;
        }
        Ok(())
    }

    /// Returns the current slider value.
    pub fn double_value(&self) -> f64 {
        self.double_value
    }

    /// Sets the current slider value, clamped to `[min_value, max_value]`.
    pub fn set_double_value(&mut self, value: f64) -> VlcResult<()> {
        if !value.is_finite() {
            return Err(VlcError::InvalidArg(
                "slider value must be finite".to_string(),
            ));
        }
        self.double_value = value.clamp(self.min_value, self.max_value);
        Ok(())
    }

    /// Sets the slider value, snapping to `default_value` when configured and
    /// `|value - default_value| <= snap_tolerance`.
    pub fn set_double_value_snapped(
        &mut self,
        value: f64,
        snap_tolerance: f64,
    ) -> VlcResult<bool> {
        if !value.is_finite() || !snap_tolerance.is_finite() || snap_tolerance < 0.0 {
            return Err(VlcError::InvalidArg(
                "slider value and snap tolerance must be finite and non-negative".to_string(),
            ));
        }
        let clamped = value.clamp(self.min_value, self.max_value);
        if self.has_default_value() && (clamped - self.default_value).abs() <= snap_tolerance {
            self.double_value = self.default_value;
            return Ok(true);
        }
        self.double_value = clamped;
        Ok(false)
    }

    /// Applies a scroll-wheel delta when [`Self::is_scrollable`] is `true`,
    /// clamping the resulting value to `[min_value, max_value]`.
    ///
    /// Returns `Ok(true)` if scrolling is enabled and the value was updated, or
    /// `Ok(false)` if scrolling is disabled.
    pub fn apply_scroll_delta(&mut self, delta: f64) -> VlcResult<bool> {
        if !delta.is_finite() {
            return Err(VlcError::InvalidArg(
                "scroll delta must be finite".to_string(),
            ));
        }
        if !self.is_scrollable {
            return Ok(false);
        }
        self.double_value = (self.double_value + delta).clamp(self.min_value, self.max_value);
        Ok(true)
    }

    /// Returns `true` when a default value other than [`VLC_DEFAULT_VALUE_SLIDER_UNSET`]
    /// is configured.
    pub fn has_default_value(&self) -> bool {
        self.default_value != VLC_DEFAULT_VALUE_SLIDER_UNSET
    }

    /// Unsets the default value by resetting it to [`VLC_DEFAULT_VALUE_SLIDER_UNSET`].
    pub fn unset_default_value(&mut self) {
        self.default_value = VLC_DEFAULT_VALUE_SLIDER_UNSET;
    }

    /// Returns the default value as `Option<f64>`, mapping [`VLC_DEFAULT_VALUE_SLIDER_UNSET`]
    /// to `None`.
    pub fn default_value_opt(&self) -> Option<f64> {
        if self.has_default_value() {
            Some(self.default_value)
        } else {
            None
        }
    }

    /// Returns the normalized tickmark position in `[0.0, 1.0]` for the configured
    /// `default_value`, or `None` when unset or when `min_value == max_value`.
    pub fn default_tickmark_ratio(&self) -> Option<f64> {
        let def = self.default_value_opt()?;
        let span = self.max_value - self.min_value;
        if span <= 0.0 {
            return None;
        }
        Some(((def - self.min_value) / span).clamp(0.0, 1.0))
    }
}

impl DefaultValueSliderInterface for VlcDefaultValueSlider {
    fn is_scrollable(&self) -> bool {
        self.is_scrollable
    }

    fn set_is_scrollable(&mut self, scrollable: bool) {
        self.is_scrollable = scrollable;
    }

    fn set_default_value(&mut self, value: f64) -> VlcResult<()> {
        if value == VLC_DEFAULT_VALUE_SLIDER_UNSET {
            self.default_value = VLC_DEFAULT_VALUE_SLIDER_UNSET;
            return Ok(());
        }
        if !value.is_finite() || value >= VLC_DEFAULT_VALUE_SLIDER_UNSET {
            return Err(VlcError::InvalidArg(
                "defaultValue must be finite and smaller than f64::MAX".to_string(),
            ));
        }
        if value < self.min_value || value > self.max_value {
            return Err(VlcError::InvalidArg(
                "defaultValue must be within the slider value range".to_string(),
            ));
        }
        self.default_value = value;
        Ok(())
    }

    fn default_value(&self) -> f64 {
        self.default_value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_value_starts_unset_and_unsets_via_dbl_max() {
        let mut slider = VlcDefaultValueSlider::new(0.0, 200.0).expect("valid bounds");
        assert_eq!(slider.default_value(), VLC_DEFAULT_VALUE_SLIDER_UNSET);
        assert!(!slider.has_default_value());
        assert_eq!(slider.default_value_opt(), None);
        assert_eq!(slider.default_tickmark_ratio(), None);

        slider.set_default_value(100.0).expect("in range");
        assert!(slider.has_default_value());
        assert_eq!(slider.default_value(), 100.0);
        assert_eq!(slider.default_value_opt(), Some(100.0));
        assert_eq!(slider.default_tickmark_ratio(), Some(0.5));

        slider
            .set_default_value(VLC_DEFAULT_VALUE_SLIDER_UNSET)
            .expect("DBL_MAX unsets default");
        assert!(!slider.has_default_value());
        assert_eq!(slider.default_value(), f64::MAX);
    }

    #[test]
    fn set_default_value_rejects_out_of_range_and_non_finite() {
        let mut slider = VlcDefaultValueSlider::new(-10.0, 10.0).expect("valid bounds");
        assert!(slider.set_default_value(-10.1).is_err());
        assert!(slider.set_default_value(10.1).is_err());
        assert!(slider.set_default_value(f64::NAN).is_err());
        assert!(slider.set_default_value(f64::INFINITY).is_err());
        assert_eq!(slider.default_value(), VLC_DEFAULT_VALUE_SLIDER_UNSET);
    }

    #[test]
    fn snapping_and_scrollable_behavior() {
        let mut slider = VlcDefaultValueSlider::default();
        slider.set_default_value(50.0).expect("valid default");

        assert!(!slider.is_scrollable());
        assert!(!slider.apply_scroll_delta(15.0).expect("valid delta"));
        assert_eq!(slider.double_value(), 0.0);

        slider.set_is_scrollable(true);
        assert!(slider.apply_scroll_delta(48.5).expect("valid delta"));
        assert_eq!(slider.double_value(), 48.5);

        let snapped = slider
            .set_double_value_snapped(slider.double_value(), 2.0)
            .expect("valid snap");
        assert!(snapped);
        assert_eq!(slider.double_value(), 50.0);
    }

    #[test]
    fn bounds_update_clamps_value_and_clears_invalid_default() {
        let mut slider = VlcDefaultValueSlider::new(0.0, 100.0).expect("valid bounds");
        slider.set_default_value(80.0).expect("valid default");
        slider.set_double_value(90.0).expect("valid value");

        slider.set_bounds(0.0, 50.0).expect("valid new bounds");
        assert_eq!(slider.double_value(), 50.0);
        assert!(!slider.has_default_value());
    }
}
