//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSColor+VLCAdditions.h`.
//!
//! Upstream file: `modules/gui/macosx/extensions/NSColor+VLCAdditions.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.
//!
//! Declares VLC's macOS UI semantic color palette extension (`NSColor (VLCAdditions)`)
//! as safe, platform-independent pure Rust types, traits, and color-derivation logic.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Clamps a color component to the unit interval `[0.0, 1.0]`, mapping `NaN` to `0.0`.
#[inline]
fn clamp_unit(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// Color space / origin metadata mirroring AppKit `NSColor` construction semantics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcColorSpace {
    /// Device / sRGB RGBA components (`colorWithRed:green:blue:alpha:`).
    #[default]
    Srgb,
    /// Calibrated grayscale (`colorWithCalibratedWhite:alpha:`).
    CalibratedWhite,
    /// Dynamic system semantic color (`controlAccentColor`, `controlBackgroundColor`, etc.).
    DynamicSystem,
    /// Named asset catalog color (`colorNamed:`).
    NamedAsset,
}

/// macOS appearance mode used to resolve dynamic system semantic colors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAppearance {
    #[default]
    Light,
    Dark,
}

/// Pure-Rust representation of AppKit's `NSColor` in normalized `[0.0, 1.0]` RGBA channels.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
    pub color_space: VlcColorSpace,
}

impl Default for NsColor {
    fn default() -> Self {
        Self::from_rgba(0.0, 0.0, 0.0, 1.0)
    }
}

impl fmt::Display for NsColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [r, g, b, a] = self.to_rgba8();
        write!(f, "#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

impl NsColor {
    /// Equivalent to `+[NSColor colorWithRed:green:blue:alpha:]`.
    pub fn from_rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: clamp_unit(red),
            green: clamp_unit(green),
            blue: clamp_unit(blue),
            alpha: clamp_unit(alpha),
            color_space: VlcColorSpace::Srgb,
        }
    }

    /// Equivalent to `+[NSColor colorWithCalibratedWhite:alpha:]`.
    pub fn from_calibrated_white(white: f64, alpha: f64) -> Self {
        let w = clamp_unit(white);
        Self {
            red: w,
            green: w,
            blue: w,
            alpha: clamp_unit(alpha),
            color_space: VlcColorSpace::CalibratedWhite,
        }
    }

    /// Constructs an sRGB color from 8-bit integer RGBA channels.
    pub fn from_u8_rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self::from_rgba(
            f64::from(red) / 255.0,
            f64::from(green) / 255.0,
            f64::from(blue) / 255.0,
            f64::from(alpha) / 255.0,
        )
    }

    /// Equivalent to `+[NSColor whiteColor]`.
    pub fn white() -> Self {
        Self::from_calibrated_white(1.0, 1.0)
    }

    /// Equivalent to `-[NSColor colorWithAlphaComponent:]`.
    pub fn with_alpha_component(&self, alpha: f64) -> Self {
        Self {
            red: self.red,
            green: self.green,
            blue: self.blue,
            alpha: clamp_unit(alpha),
            color_space: self.color_space,
        }
    }

    /// Equivalent to `-[NSColor blendedColorWithFraction:ofColor:]`.
    ///
    /// Linearly interpolates each RGBA channel from `self` (`fraction = 0.0`)
    /// toward `other` (`fraction = 1.0`).
    pub fn blended_with_fraction(&self, fraction: f64, other: &Self) -> Self {
        let t = clamp_unit(fraction);
        let inv = 1.0 - t;
        Self {
            red: clamp_unit(self.red * inv + other.red * t),
            green: clamp_unit(self.green * inv + other.green * t),
            blue: clamp_unit(self.blue * inv + other.blue * t),
            alpha: clamp_unit(self.alpha * inv + other.alpha * t),
            color_space: VlcColorSpace::Srgb,
        }
    }

    /// Quantizes normalized RGBA channels to `[0, 255]` bytes.
    pub fn to_rgba8(&self) -> [u8; 4] {
        [
            (clamp_unit(self.red) * 255.0).round() as u8,
            (clamp_unit(self.green) * 255.0).round() as u8,
            (clamp_unit(self.blue) * 255.0).round() as u8,
            (clamp_unit(self.alpha) * 255.0).round() as u8,
        ]
    }
}

/// Host AppKit system semantic colors injected into `NSColor (VLCAdditions)` resolution.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcSystemPalette {
    pub appearance: VlcAppearance,
    /// `NSColor.controlAccentColor` on macOS 10.14+; `None` triggers `VLCOrangeElementColor`.
    pub control_accent_color: Option<NsColor>,
    /// `NSColor.controlBackgroundColor`.
    pub control_background_color: NsColor,
    /// `NSColor.labelColor`.
    pub label_color: NsColor,
    /// `NSColor.secondaryLabelColor`.
    pub secondary_label_color: NsColor,
    /// `[NSColor colorNamed:@"VLCSubtleBorderColor"]`.
    pub subtle_border_named_color: NsColor,
}

impl Default for VlcSystemPalette {
    fn default() -> Self {
        Self::light()
    }
}

impl VlcSystemPalette {
    /// Default light-appearance macOS palette using VLC's fallback orange accent.
    pub fn light() -> Self {
        Self {
            appearance: VlcAppearance::Light,
            control_accent_color: None,
            control_background_color: NsColor {
                red: 1.0,
                green: 1.0,
                blue: 1.0,
                alpha: 1.0,
                color_space: VlcColorSpace::DynamicSystem,
            },
            label_color: NsColor {
                red: 0.0,
                green: 0.0,
                blue: 0.0,
                alpha: 0.85,
                color_space: VlcColorSpace::DynamicSystem,
            },
            secondary_label_color: NsColor {
                red: 0.0,
                green: 0.0,
                blue: 0.0,
                alpha: 0.5,
                color_space: VlcColorSpace::DynamicSystem,
            },
            subtle_border_named_color: NsColor {
                red: 0.85,
                green: 0.85,
                blue: 0.85,
                alpha: 1.0,
                color_space: VlcColorSpace::NamedAsset,
            },
        }
    }

    /// Default dark-appearance macOS palette using VLC's fallback orange accent.
    pub fn dark() -> Self {
        Self {
            appearance: VlcAppearance::Dark,
            control_accent_color: None,
            control_background_color: NsColor {
                red: 0.118,
                green: 0.118,
                blue: 0.118,
                alpha: 1.0,
                color_space: VlcColorSpace::DynamicSystem,
            },
            label_color: NsColor {
                red: 1.0,
                green: 1.0,
                blue: 1.0,
                alpha: 0.85,
                color_space: VlcColorSpace::DynamicSystem,
            },
            secondary_label_color: NsColor {
                red: 1.0,
                green: 1.0,
                blue: 1.0,
                alpha: 0.55,
                color_space: VlcColorSpace::DynamicSystem,
            },
            subtle_border_named_color: NsColor {
                red: 0.3,
                green: 0.3,
                blue: 0.3,
                alpha: 1.0,
                color_space: VlcColorSpace::NamedAsset,
            },
        }
    }

    /// Returns a copy of this palette with an explicit `controlAccentColor`.
    pub fn with_control_accent(mut self, accent: NsColor) -> Self {
        self.control_accent_color = Some(accent);
        self
    }
}

/// All 21 class properties declared on `@interface NSColor (VLCAdditions)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcColorRole {
    VlcAccentColor,
    VlcSubtlerAccentColor,
    VlcLibrarySubtitleColor,
    VlcLibraryAnnotationColor,
    VlcLibraryAnnotationBackgroundColor,
    VlcLibraryCardBackgroundColor,
    VlcLibrarySeparatorLightColor,
    VlcLibrarySeparatorDarkColor,
    VlcLibraryProgressIndicatorBackgroundColor,
    VlcSliderFillColor,
    VlcSliderLightBackgroundColor,
    VlcSliderDarkBackgroundColor,
    VlcLightSubtleBorderColor,
    VlcDarkSubtleBorderColor,
    VlcSubtleBorderColor,
    VlcActionButtonBackgroundColor,
    VlcActionButtonPressedBackgroundColor,
    VlcActionButtonPressedBorderColor,
    VlcDropTargetBackgroundColor,
    VlcDropTargetHighlightColor,
    VlcDropTargetBorderColor,
}

impl VlcColorRole {
    /// Complete ordered list matching the declarations in `NSColor+VLCAdditions.h`.
    pub const ALL: &'static [Self] = &[
        Self::VlcAccentColor,
        Self::VlcSubtlerAccentColor,
        Self::VlcLibrarySubtitleColor,
        Self::VlcLibraryAnnotationColor,
        Self::VlcLibraryAnnotationBackgroundColor,
        Self::VlcLibraryCardBackgroundColor,
        Self::VlcLibrarySeparatorLightColor,
        Self::VlcLibrarySeparatorDarkColor,
        Self::VlcLibraryProgressIndicatorBackgroundColor,
        Self::VlcSliderFillColor,
        Self::VlcSliderLightBackgroundColor,
        Self::VlcSliderDarkBackgroundColor,
        Self::VlcLightSubtleBorderColor,
        Self::VlcDarkSubtleBorderColor,
        Self::VlcSubtleBorderColor,
        Self::VlcActionButtonBackgroundColor,
        Self::VlcActionButtonPressedBackgroundColor,
        Self::VlcActionButtonPressedBorderColor,
        Self::VlcDropTargetBackgroundColor,
        Self::VlcDropTargetHighlightColor,
        Self::VlcDropTargetBorderColor,
    ];

    /// Exact Objective-C `@property (class, readonly)` name from `NSColor+VLCAdditions.h`.
    pub const fn as_objc_property_name(self) -> &'static str {
        match self {
            Self::VlcAccentColor => "VLCAccentColor",
            Self::VlcSubtlerAccentColor => "VLCSubtlerAccentColor",
            Self::VlcLibrarySubtitleColor => "VLClibrarySubtitleColor",
            Self::VlcLibraryAnnotationColor => "VLClibraryAnnotationColor",
            Self::VlcLibraryAnnotationBackgroundColor => "VLClibraryAnnotationBackgroundColor",
            Self::VlcLibraryCardBackgroundColor => "VLCLibraryCardBackgroundColor",
            Self::VlcLibrarySeparatorLightColor => "VLClibrarySeparatorLightColor",
            Self::VlcLibrarySeparatorDarkColor => "VLClibrarySeparatorDarkColor",
            Self::VlcLibraryProgressIndicatorBackgroundColor => {
                "VLClibraryProgressIndicatorBackgroundColor"
            }
            Self::VlcSliderFillColor => "VLCSliderFillColor",
            Self::VlcSliderLightBackgroundColor => "VLCSliderLightBackgroundColor",
            Self::VlcSliderDarkBackgroundColor => "VLCSliderDarkBackgroundColor",
            Self::VlcLightSubtleBorderColor => "VLCLightSubtleBorderColor",
            Self::VlcDarkSubtleBorderColor => "VLCDarkSubtleBorderColor",
            Self::VlcSubtleBorderColor => "VLCSubtleBorderColor",
            Self::VlcActionButtonBackgroundColor => "VLCActionButtonBackgroundColor",
            Self::VlcActionButtonPressedBackgroundColor => "VLCActionButtonPressedBackgroundColor",
            Self::VlcActionButtonPressedBorderColor => "VLCActionButtonPressedBorderColor",
            Self::VlcDropTargetBackgroundColor => "VLCDropTargetBackgroundColor",
            Self::VlcDropTargetHighlightColor => "VLCDropTargetHighlightColor",
            Self::VlcDropTargetBorderColor => "VLCDropTargetBorderColor",
        }
    }

    /// Parses an Objective-C `NSColor (VLCAdditions)` class property name.
    pub fn from_objc_property_name(name: &str) -> VlcResult<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|role| role.as_objc_property_name() == name)
            .ok_or_else(|| VlcError::NotFound(format!("unknown NSColor(VLCAdditions) property: {name}")))
    }

    /// Resolves this color role against the provided [`VlcSystemPalette`].
    pub fn resolve(self, palette: &VlcSystemPalette) -> NsColor {
        match self {
            Self::VlcAccentColor => NsColor::vlc_accent_color_in(palette),
            Self::VlcSubtlerAccentColor => NsColor::vlc_subtler_accent_color_in(palette),
            Self::VlcLibrarySubtitleColor => NsColor::vlc_library_subtitle_color(),
            Self::VlcLibraryAnnotationColor => NsColor::vlc_library_annotation_color(),
            Self::VlcLibraryAnnotationBackgroundColor => {
                NsColor::vlc_library_annotation_background_color()
            }
            Self::VlcLibraryCardBackgroundColor => {
                NsColor::vlc_library_card_background_color_in(palette)
            }
            Self::VlcLibrarySeparatorLightColor => NsColor::vlc_library_separator_light_color(),
            Self::VlcLibrarySeparatorDarkColor => NsColor::vlc_library_separator_dark_color(),
            Self::VlcLibraryProgressIndicatorBackgroundColor => {
                NsColor::vlc_library_progress_indicator_background_color()
            }
            Self::VlcSliderFillColor => NsColor::vlc_slider_fill_color_in(palette),
            Self::VlcSliderLightBackgroundColor => NsColor::vlc_slider_light_background_color(),
            Self::VlcSliderDarkBackgroundColor => NsColor::vlc_slider_dark_background_color(),
            Self::VlcLightSubtleBorderColor => NsColor::vlc_light_subtle_border_color(),
            Self::VlcDarkSubtleBorderColor => NsColor::vlc_dark_subtle_border_color(),
            Self::VlcSubtleBorderColor => NsColor::vlc_subtle_border_color_in(palette),
            Self::VlcActionButtonBackgroundColor => {
                NsColor::vlc_action_button_background_color_in(palette)
            }
            Self::VlcActionButtonPressedBackgroundColor => {
                NsColor::vlc_action_button_pressed_background_color_in(palette)
            }
            Self::VlcActionButtonPressedBorderColor => {
                NsColor::vlc_action_button_pressed_border_color_in(palette)
            }
            Self::VlcDropTargetBackgroundColor => {
                NsColor::vlc_drop_target_background_color_in(palette)
            }
            Self::VlcDropTargetHighlightColor => {
                NsColor::vlc_drop_target_highlight_color_in(palette)
            }
            Self::VlcDropTargetBorderColor => NsColor::vlc_drop_target_border_color_in(palette),
        }
    }
}

impl fmt::Display for VlcColorRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_objc_property_name())
    }
}

/// Instance-level category methods from `@interface NSColor (VLCAdditions)`.
pub trait VlcColorAdditions: Sized {
    /// `@property (nonatomic, readonly) NSColor *VLCSubtleTintColor;`
    fn vlc_subtle_tint_color(&self) -> Self;

    /// `@property (nonatomic, readonly) NSColor *VLCHighlightedTintColor;`
    fn vlc_highlighted_tint_color(&self) -> Self;
}

impl VlcColorAdditions for NsColor {
    fn vlc_subtle_tint_color(&self) -> Self {
        self.with_alpha_component(0.15)
    }

    fn vlc_highlighted_tint_color(&self) -> Self {
        self.with_alpha_component(0.25)
    }
}

impl NsColor {
    /// VLC brand orange fallback (`VLCOrangeElementColor`, pre-macOS 10.14 accent).
    pub fn vlc_orange_element_color() -> Self {
        Self::from_rgba(1.0, 0.38, 0.04, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLCAccentColor;`
    pub fn vlc_accent_color() -> Self {
        Self::vlc_accent_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCAccentColor`.
    pub fn vlc_accent_color_in(palette: &VlcSystemPalette) -> Self {
        palette
            .control_accent_color
            .unwrap_or_else(Self::vlc_orange_element_color)
    }

    /// `@property (class, readonly) NSColor *VLCSubtlerAccentColor;`
    pub fn vlc_subtler_accent_color() -> Self {
        Self::vlc_subtler_accent_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCSubtlerAccentColor`.
    pub fn vlc_subtler_accent_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette).with_alpha_component(0.8)
    }

    /// `@property (class, readonly) NSColor *VLClibrarySubtitleColor;`
    pub fn vlc_library_subtitle_color() -> Self {
        Self::from_rgba(0.52, 0.57, 0.61, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLClibraryAnnotationColor;`
    pub fn vlc_library_annotation_color() -> Self {
        Self::white()
    }

    /// `@property (class, readonly) NSColor *VLClibraryAnnotationBackgroundColor;`
    pub fn vlc_library_annotation_background_color() -> Self {
        Self::from_rgba(0.0, 0.0, 0.0, 0.2)
    }

    /// `@property (class, readonly) NSColor *VLCLibraryCardBackgroundColor;`
    pub fn vlc_library_card_background_color() -> Self {
        Self::vlc_library_card_background_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCLibraryCardBackgroundColor`.
    pub fn vlc_library_card_background_color_in(palette: &VlcSystemPalette) -> Self {
        palette
            .control_background_color
            .blended_with_fraction(0.04, &palette.label_color)
    }

    /// `@property (class, readonly) NSColor *VLClibrarySeparatorLightColor;`
    pub fn vlc_library_separator_light_color() -> Self {
        Self::from_rgba(0.89, 0.91, 0.93, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLClibrarySeparatorDarkColor;`
    pub fn vlc_library_separator_dark_color() -> Self {
        Self::from_rgba(0.11, 0.09, 0.07, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLClibraryProgressIndicatorBackgroundColor;`
    pub fn vlc_library_progress_indicator_background_color() -> Self {
        Self::from_rgba(37.0 / 255.0, 41.0 / 255.0, 44.0 / 255.0, 0.8)
    }

    /// `@property (class, readonly) NSColor *VLCSliderFillColor;`
    pub fn vlc_slider_fill_color() -> Self {
        Self::vlc_slider_fill_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCSliderFillColor`.
    pub fn vlc_slider_fill_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette)
    }

    /// `@property (class, readonly) NSColor *VLCSliderLightBackgroundColor;`
    pub fn vlc_slider_light_background_color() -> Self {
        Self::from_calibrated_white(0.5, 0.5)
    }

    /// `@property (class, readonly) NSColor *VLCSliderDarkBackgroundColor;`
    pub fn vlc_slider_dark_background_color() -> Self {
        Self::from_calibrated_white(1.0, 0.2)
    }

    /// `@property (class, readonly) NSColor *VLCLightSubtleBorderColor;`
    pub fn vlc_light_subtle_border_color() -> Self {
        Self::from_calibrated_white(0.85, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLCDarkSubtleBorderColor;`
    pub fn vlc_dark_subtle_border_color() -> Self {
        Self::from_calibrated_white(0.3, 1.0)
    }

    /// `@property (class, readonly) NSColor *VLCSubtleBorderColor;`
    pub fn vlc_subtle_border_color() -> Self {
        Self::vlc_subtle_border_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCSubtleBorderColor`.
    pub fn vlc_subtle_border_color_in(palette: &VlcSystemPalette) -> Self {
        palette.subtle_border_named_color
    }

    /// `@property (class, readonly) NSColor *VLCActionButtonBackgroundColor;`
    pub fn vlc_action_button_background_color() -> Self {
        Self::vlc_action_button_background_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCActionButtonBackgroundColor`.
    pub fn vlc_action_button_background_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette).with_alpha_component(0.04)
    }

    /// `@property (class, readonly) NSColor *VLCActionButtonPressedBackgroundColor;`
    pub fn vlc_action_button_pressed_background_color() -> Self {
        Self::vlc_action_button_pressed_background_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCActionButtonPressedBackgroundColor`.
    pub fn vlc_action_button_pressed_background_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette).with_alpha_component(0.16)
    }

    /// `@property (class, readonly) NSColor *VLCActionButtonPressedBorderColor;`
    pub fn vlc_action_button_pressed_border_color() -> Self {
        Self::vlc_action_button_pressed_border_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCActionButtonPressedBorderColor`.
    pub fn vlc_action_button_pressed_border_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette).with_alpha_component(0.55)
    }

    /// `@property (class, readonly) NSColor *VLCDropTargetBackgroundColor;`
    pub fn vlc_drop_target_background_color() -> Self {
        Self::vlc_drop_target_background_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCDropTargetBackgroundColor`.
    pub fn vlc_drop_target_background_color_in(palette: &VlcSystemPalette) -> Self {
        palette.control_background_color.with_alpha_component(0.5)
    }

    /// `@property (class, readonly) NSColor *VLCDropTargetHighlightColor;`
    pub fn vlc_drop_target_highlight_color() -> Self {
        Self::vlc_drop_target_highlight_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCDropTargetHighlightColor`.
    pub fn vlc_drop_target_highlight_color_in(palette: &VlcSystemPalette) -> Self {
        Self::vlc_accent_color_in(palette).with_alpha_component(0.08)
    }

    /// `@property (class, readonly) NSColor *VLCDropTargetBorderColor;`
    pub fn vlc_drop_target_border_color() -> Self {
        Self::vlc_drop_target_border_color_in(&VlcSystemPalette::default())
    }

    /// Palette-aware resolution of `VLCDropTargetBorderColor`.
    pub fn vlc_drop_target_border_color_in(palette: &VlcSystemPalette) -> Self {
        palette.secondary_label_color.with_alpha_component(0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn test_fixed_and_calibrated_vlc_colors() {
        let accent = NsColor::vlc_accent_color();
        assert!(approx_eq(accent.red, 1.0));
        assert!(approx_eq(accent.green, 0.38));
        assert!(approx_eq(accent.blue, 0.04));
        assert!(approx_eq(accent.alpha, 1.0));

        let prog = NsColor::vlc_library_progress_indicator_background_color();
        assert_eq!(prog.to_rgba8(), [37, 41, 44, 204]);

        let light_border = NsColor::vlc_light_subtle_border_color();
        assert_eq!(light_border.color_space, VlcColorSpace::CalibratedWhite);
        assert!(approx_eq(light_border.red, 0.85));
        assert!(approx_eq(light_border.alpha, 1.0));

        let dark_slider = NsColor::vlc_slider_dark_background_color();
        assert!(approx_eq(dark_slider.blue, 1.0));
        assert!(approx_eq(dark_slider.alpha, 0.2));
    }

    #[test]
    fn test_accent_derived_alpha_and_instance_tints() {
        let custom_accent = NsColor::from_rgba(0.1, 0.4, 0.9, 1.0);
        let palette = VlcSystemPalette::light().with_control_accent(custom_accent);

        let subtler = NsColor::vlc_subtler_accent_color_in(&palette);
        assert!(approx_eq(subtler.red, 0.1));
        assert!(approx_eq(subtler.alpha, 0.8));

        assert!(approx_eq(
            NsColor::vlc_action_button_background_color_in(&palette).alpha,
            0.04
        ));
        assert!(approx_eq(
            NsColor::vlc_action_button_pressed_background_color_in(&palette).alpha,
            0.16
        ));
        assert!(approx_eq(
            NsColor::vlc_action_button_pressed_border_color_in(&palette).alpha,
            0.55
        ));
        assert!(approx_eq(
            NsColor::vlc_drop_target_highlight_color_in(&palette).alpha,
            0.08
        ));

        let subtle_tint = custom_accent.vlc_subtle_tint_color();
        let hi_tint = custom_accent.vlc_highlighted_tint_color();
        assert!(approx_eq(subtle_tint.alpha, 0.15));
        assert!(approx_eq(hi_tint.alpha, 0.25));
        assert!(approx_eq(hi_tint.blue, 0.9));
    }

    #[test]
    fn test_card_background_blending_and_dark_palette() {
        let light = VlcSystemPalette::light();
        let card_light = NsColor::vlc_library_card_background_color_in(&light);
        // White (1.0) blended 0.04 toward black (0.0) => 0.96 RGB.
        assert!(approx_eq(card_light.red, 0.96));
        assert!(approx_eq(card_light.green, 0.96));
        assert!(approx_eq(card_light.blue, 0.96));

        let dark = VlcSystemPalette::dark();
        let drop_bg = NsColor::vlc_drop_target_background_color_in(&dark);
        let drop_border = NsColor::vlc_drop_target_border_color_in(&dark);
        assert!(approx_eq(drop_bg.alpha, 0.5));
        assert!(approx_eq(drop_border.alpha, 0.5));
        assert_eq!(
            NsColor::vlc_subtle_border_color_in(&dark),
            dark.subtle_border_named_color
        );
    }

    #[test]
    fn test_role_roundtrip_and_clamping() {
        assert_eq!(VlcColorRole::ALL.len(), 21);
        let palette = VlcSystemPalette::default();
        for &role in VlcColorRole::ALL {
            let name = role.as_objc_property_name();
            let parsed = VlcColorRole::from_objc_property_name(name).expect("valid role name");
            assert_eq!(parsed, role);
            let resolved = parsed.resolve(&palette);
            assert!(resolved.alpha >= 0.0 && resolved.alpha <= 1.0);
        }

        assert!(VlcColorRole::from_objc_property_name("NonExistentColor").is_err());

        let clamped = NsColor::from_rgba(-0.5, 1.5, f64::NAN, 2.0);
        assert!(approx_eq(clamped.red, 0.0));
        assert!(approx_eq(clamped.green, 1.0));
        assert!(approx_eq(clamped.blue, 0.0));
        assert!(approx_eq(clamped.alpha, 1.0));
    }
}
