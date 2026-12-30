//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/views/VLCVolumeSliderCell.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/views/VLCVolumeSliderCell.h` (videolan/vlc)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Author: Marvin Scholz
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use crate::prelude::*;

/// Sentinel value matching `DBL_MAX` in `VLCDefaultValueSliderCell.h` when no default value is set.
pub const DEFAULT_VALUE_UNSET: f64 = f64::MAX;

/// Visual theme style for `VLCVolumeSliderCell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SliderStyle {
    /// Light appearance (`-setSliderStyleLight`).
    #[default]
    Light,
    /// Dark appearance (`-setSliderStyleDark`).
    Dark,
}

/// Symbolic or custom RGBA color token corresponding to `NSColor` slider additions.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum SliderColorToken {
    /// `NSColor.VLCSliderLightBackgroundColor`
    #[default]
    VlcSliderLightBackgroundColor,
    /// `NSColor.VLCSliderDarkBackgroundColor`
    VlcSliderDarkBackgroundColor,
    /// `NSColor.VLCSliderFillColor`
    VlcSliderFillColor,
    /// Explicit normalized RGBA color.
    CustomRgba { r: f64, g: f64, b: f64, a: f64 },
}

/// 2D rectangle geometry mirroring `NSRect` for slider cell layout queries.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VolumeSliderRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl VolumeSliderRect {
    /// Creates a new rectangle with the given origin and size.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when the rectangle has positive area.
    pub fn is_non_empty(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// Pure-Rust representation of inherited `VLCDefaultValueSliderCell` properties
/// imported by `VLCVolumeSliderCell.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCDefaultValueSliderCellBase {
    /// Indicates whether a tick mark should be drawn for `default_value`.
    pub draw_tick_mark_for_default: bool,
    /// Indicates whether the slider knob should snap to `default_value`.
    pub snaps_to_default: bool,
    /// The default value of the slider (`DEFAULT_VALUE_UNSET` when disabled).
    pub default_value: f64,
    /// Color token of the default tick mark.
    pub default_tick_mark_color: Option<SliderColorToken>,
}

impl Default for VLCDefaultValueSliderCellBase {
    fn default() -> Self {
        Self {
            draw_tick_mark_for_default: false,
            snaps_to_default: false,
            default_value: DEFAULT_VALUE_UNSET,
            default_tick_mark_color: None,
        }
    }
}

impl VLCDefaultValueSliderCellBase {
    /// Creates a new base slider cell configuration with no active default value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when a finite default value other than `DEFAULT_VALUE_UNSET` is configured.
    pub fn has_default_value(&self) -> bool {
        self.default_value != DEFAULT_VALUE_UNSET && self.default_value.is_finite()
    }

    /// Validates and returns the frame in which the default tick mark would be drawn
    /// (`-drawDefaultTickMarkWithFrame:`).
    pub fn draw_default_tick_mark_with_frame(
        &self,
        rect: VolumeSliderRect,
    ) -> Option<VolumeSliderRect> {
        if self.draw_tick_mark_for_default && self.has_default_value() && rect.is_non_empty() {
            Some(rect)
        } else {
            None
        }
    }
}

/// Trait capturing the public interface declared by `VLCVolumeSliderCell.h`.
pub trait VolumeSliderCellStyling {
    /// Switches the slider cell to its light appearance (`- (void)setSliderStyleLight`).
    fn set_slider_style_light(&mut self);

    /// Switches the slider cell to its dark appearance (`- (void)setSliderStyleDark`).
    fn set_slider_style_dark(&mut self);

    /// Returns the currently active slider style.
    fn slider_style(&self) -> SliderStyle;
}

/// Pure-Rust port of `@interface VLCVolumeSliderCell : VLCDefaultValueSliderCell`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCVolumeSliderCell {
    /// Inherited `VLCDefaultValueSliderCell` configuration.
    pub base: VLCDefaultValueSliderCellBase,
    style: SliderStyle,
    is_rtl: bool,
    empty_slider_background_color: SliderColorToken,
}

impl Default for VLCVolumeSliderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCVolumeSliderCell {
    /// Constructs a `VLCVolumeSliderCell` initialized with the light slider style.
    pub fn new() -> Self {
        let mut cell = Self {
            base: VLCDefaultValueSliderCellBase::new(),
            style: SliderStyle::Light,
            is_rtl: false,
            empty_slider_background_color: SliderColorToken::VlcSliderLightBackgroundColor,
        };
        cell.set_slider_style_light();
        cell
    }

    /// Constructs a `VLCVolumeSliderCell` with an explicit right-to-left layout flag.
    pub fn with_rtl(is_rtl: bool) -> Self {
        let mut cell = Self::new();
        cell.is_rtl = is_rtl;
        cell
    }

    /// Sets the slider cell appearance to light (`- (void)setSliderStyleLight`).
    pub fn set_slider_style_light(&mut self) {
        self.style = SliderStyle::Light;
        self.empty_slider_background_color = SliderColorToken::VlcSliderLightBackgroundColor;
    }

    /// Sets the slider cell appearance to dark (`- (void)setSliderStyleDark`).
    pub fn set_slider_style_dark(&mut self) {
        self.style = SliderStyle::Dark;
        self.empty_slider_background_color = SliderColorToken::VlcSliderDarkBackgroundColor;
    }

    /// Applies the requested `SliderStyle` directly.
    pub fn set_style(&mut self, style: SliderStyle) {
        match style {
            SliderStyle::Light => self.set_slider_style_light(),
            SliderStyle::Dark => self.set_slider_style_dark(),
        }
    }

    /// Returns the currently selected `SliderStyle`.
    pub const fn style(&self) -> SliderStyle {
        self.style
    }

    /// Returns the active empty-track background color token.
    pub const fn empty_slider_background_color(&self) -> SliderColorToken {
        self.empty_slider_background_color
    }

    /// Returns whether right-to-left UI layout direction is active.
    pub const fn is_rtl(&self) -> bool {
        self.is_rtl
    }

    /// Updates the right-to-left UI layout direction flag.
    pub fn set_rtl(&mut self, is_rtl: bool) {
        self.is_rtl = is_rtl;
    }

    /// Validates that a normalized slider value falls within `[min, max]` and returns it,
    /// or a `VlcError::InvalidArg` if the range or value is invalid.
    pub fn validate_value(&self, value: f64, min: f64, max: f64) -> VlcResult<f64> {
        if !value.is_finite() || !min.is_finite() || !max.is_finite() || min > max {
            return Err(VlcError::InvalidArg(
                "slider value and bounds must be finite with min <= max".to_string(),
            ));
        }
        Ok(value.clamp(min, max))
    }
}

impl VolumeSliderCellStyling for VLCVolumeSliderCell {
    fn set_slider_style_light(&mut self) {
        VLCVolumeSliderCell::set_slider_style_light(self);
    }

    fn set_slider_style_dark(&mut self) {
        VLCVolumeSliderCell::set_slider_style_dark(self);
    }

    fn slider_style(&self) -> SliderStyle {
        self.style()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initializes_light_style() {
        let cell = VLCVolumeSliderCell::new();
        assert_eq!(cell.style(), SliderStyle::Light);
        assert_eq!(
            cell.empty_slider_background_color(),
            SliderColorToken::VlcSliderLightBackgroundColor
        );
        assert!(!cell.is_rtl());
        assert!(!cell.base.has_default_value());
        assert_eq!(cell.base.default_value, DEFAULT_VALUE_UNSET);
    }

    #[test]
    fn switches_between_light_and_dark_styles() {
        let mut cell = VLCVolumeSliderCell::default();
        cell.set_slider_style_dark();
        assert_eq!(cell.style(), SliderStyle::Dark);
        assert_eq!(
            cell.empty_slider_background_color(),
            SliderColorToken::VlcSliderDarkBackgroundColor
        );

        let trait_obj: &mut dyn VolumeSliderCellStyling = &mut cell;
        trait_obj.set_slider_style_light();
        assert_eq!(trait_obj.slider_style(), SliderStyle::Light);
        assert_eq!(
            cell.empty_slider_background_color(),
            SliderColorToken::VlcSliderLightBackgroundColor
        );
    }

    #[test]
    fn default_tick_mark_rtl_and_value_validation() {
        let mut cell = VLCVolumeSliderCell::with_rtl(true);
        assert!(cell.is_rtl());
        cell.base.draw_tick_mark_for_default = true;
        cell.base.default_value = 100.0;
        let rect = VolumeSliderRect::new(0.0, 0.0, 80.0, 12.0);
        assert_eq!(cell.base.draw_default_tick_mark_with_frame(rect), Some(rect));
        assert_eq!(
            cell.base
                .draw_default_tick_mark_with_frame(VolumeSliderRect::default()),
            None
        );

        assert_eq!(cell.validate_value(150.0, 0.0, 100.0), Ok(100.0));
        assert!(cell.validate_value(f64::NAN, 0.0, 100.0).is_err());
    }
}
