//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSColor+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/extensions/NSColor+VLCAdditions.m` (and `NSColor+VLCAdditions.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)
//!
//! Provides the `NSColor (VLCAdditions)` semantic color palette, dynamic accent/theme
//! resolution (including the `@available(macOS 10.14, *)` fallback to
//! `VLCOrangeElementColor`), color alpha/blending operations, and tint helpers.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;

/// Asset-catalog color name used by `+[NSColor(VLCAdditions) VLCSubtleBorderColor]`.
pub const VLC_SUBTLE_BORDER_COLOR_NAME: &str = "VLCSubtleBorderColor";

/// Minimum macOS version required for `NSColor.controlAccentColor` (`@available(macOS 10.14, *)`).
pub const MACOS_10_14: MacOsVersion = MacOsVersion::new(10, 14, 0);

/// Semantic macOS version used to evaluate `@available(macOS 10.14, *)` guards.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Constructs a [`MacOsVersion`] from `(major, minor, patch)` components.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Returns `true` if `self` is greater than or equal to `minimum`.
    pub const fn is_at_least(self, minimum: Self) -> bool {
        if self.major != minimum.major {
            return self.major > minimum.major;
        }
        if self.minor != minimum.minor {
            return self.minor > minimum.minor;
        }
        self.patch >= minimum.patch
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        MACOS_10_14
    }
}

/// Color space provenance for [`NsColor`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsColorSpace {
    #[default]
    Rgba,
    CalibratedWhite,
    DynamicSystem,
    NamedAsset,
}

/// Pure-Rust representation of AppKit's `NSColor` (`RGBA` floating-point components in `0.0..=1.0`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
    pub color_space: NsColorSpace,
}

impl NsColor {
    /// Creates an RGBA color (`+[NSColor colorWithRed:green:blue:alpha:]`).
    pub const fn from_rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: clamp_unit(red),
            green: clamp_unit(green),
            blue: clamp_unit(blue),
            alpha: clamp_unit(alpha),
            color_space: NsColorSpace::Rgba,
        }
    }

    /// Creates a calibrated grayscale color (`+[NSColor colorWithCalibratedWhite:alpha:]`).
    pub const fn from_calibrated_white(white: f64, alpha: f64) -> Self {
        let w = clamp_unit(white);
        Self {
            red: w,
            green: w,
            blue: w,
            alpha: clamp_unit(alpha),
            color_space: NsColorSpace::CalibratedWhite,
        }
    }

    /// Creates a dynamic system-resolved RGBA color (`NSColor.controlAccentColor`, etc.).
    pub const fn from_system_rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red: clamp_unit(red),
            green: clamp_unit(green),
            blue: clamp_unit(blue),
            alpha: clamp_unit(alpha),
            color_space: NsColorSpace::DynamicSystem,
        }
    }

    /// `+[NSColor whiteColor]`.
    pub const fn white() -> Self {
        Self::from_rgba(1.0, 1.0, 1.0, 1.0)
    }

    /// Returns a copy of this color with its alpha component replaced (`-[NSColor colorWithAlphaComponent:]`).
    pub const fn with_alpha_component(self, alpha: f64) -> Self {
        Self {
            red: self.red,
            green: self.green,
            blue: self.blue,
            alpha: clamp_unit(alpha),
            color_space: self.color_space,
        }
    }

    /// Linearly blends `self` toward `other` by `fraction` (`-[NSColor blendedColorWithFraction:ofColor:]`).
    pub const fn blended_color_with_fraction(self, fraction: f64, other: Self) -> Self {
        let t = clamp_unit(fraction);
        let inv = 1.0 - t;
        Self {
            red: clamp_unit(self.red * inv + other.red * t),
            green: clamp_unit(self.green * inv + other.green * t),
            blue: clamp_unit(self.blue * inv + other.blue * t),
            alpha: clamp_unit(self.alpha * inv + other.alpha * t),
            color_space: self.color_space,
        }
    }

    /// Converts normalized `[0.0, 1.0]` RGBA components to 8-bit `[R, G, B, A]`.
    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (clamp_unit(self.red) * 255.0).round() as u8,
            (clamp_unit(self.green) * 255.0).round() as u8,
            (clamp_unit(self.blue) * 255.0).round() as u8,
            (clamp_unit(self.alpha) * 255.0).round() as u8,
        ]
    }

    /// `+[NSColor(VLCAdditions) VLCOrangeElementColor]`.
    pub const fn vlc_orange_element_color() -> Self {
        Self::from_rgba(1.0, 0.38, 0.04, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLCAccentColor]` using the default macOS 10.14+ light theme.
    pub fn vlc_accent_color() -> Self {
        NsColorTheme::default().vlc_accent_color()
    }

    /// `+[NSColor(VLCAdditions) VLCSubtlerAccentColor]` using the default theme.
    pub fn vlc_subtler_accent_color() -> Self {
        NsColorTheme::default().vlc_subtler_accent_color()
    }

    /// `+[NSColor(VLCAdditions) VLClibrarySubtitleColor]`.
    pub const fn vlc_library_subtitle_color() -> Self {
        Self::from_rgba(0.52, 0.57, 0.61, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLClibraryAnnotationColor]`.
    pub const fn vlc_library_annotation_color() -> Self {
        Self::white()
    }

    /// `+[NSColor(VLCAdditions) VLClibraryAnnotationBackgroundColor]`.
    pub const fn vlc_library_annotation_background_color() -> Self {
        Self::from_rgba(0.0, 0.0, 0.0, 0.2)
    }

    /// `+[NSColor(VLCAdditions) VLCLibraryCardBackgroundColor]` using the default theme.
    pub fn vlc_library_card_background_color() -> Self {
        NsColorTheme::default().vlc_library_card_background_color()
    }

    /// `+[NSColor(VLCAdditions) VLClibrarySeparatorLightColor]`.
    pub const fn vlc_library_separator_light_color() -> Self {
        Self::from_rgba(0.89, 0.91, 0.93, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLClibrarySeparatorDarkColor]`.
    pub const fn vlc_library_separator_dark_color() -> Self {
        Self::from_rgba(0.11, 0.09, 0.07, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLClibraryProgressIndicatorBackgroundColor]`.
    pub const fn vlc_library_progress_indicator_background_color() -> Self {
        Self::from_rgba(37.0 / 255.0, 41.0 / 255.0, 44.0 / 255.0, 0.8)
    }

    /// `+[NSColor(VLCAdditions) VLCSliderFillColor]` using the default theme.
    pub fn vlc_slider_fill_color() -> Self {
        NsColorTheme::default().vlc_slider_fill_color()
    }

    /// `+[NSColor(VLCAdditions) VLCSliderLightBackgroundColor]`.
    pub const fn vlc_slider_light_background_color() -> Self {
        Self::from_calibrated_white(0.5, 0.5)
    }

    /// `+[NSColor(VLCAdditions) VLCSliderDarkBackgroundColor]`.
    pub const fn vlc_slider_dark_background_color() -> Self {
        Self::from_calibrated_white(1.0, 0.2)
    }

    /// `+[NSColor(VLCAdditions) VLCLightSubtleBorderColor]`.
    pub const fn vlc_light_subtle_border_color() -> Self {
        Self::from_calibrated_white(0.85, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLCDarkSubtleBorderColor]`.
    pub const fn vlc_dark_subtle_border_color() -> Self {
        Self::from_calibrated_white(0.3, 1.0)
    }

    /// `+[NSColor(VLCAdditions) VLCSubtleBorderColor]` using the default theme.
    pub fn vlc_subtle_border_color() -> Self {
        NsColorTheme::default().vlc_subtle_border_color()
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonBackgroundColor]` using the default theme.
    pub fn vlc_action_button_background_color() -> Self {
        NsColorTheme::default().vlc_action_button_background_color()
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonPressedBackgroundColor]` using the default theme.
    pub fn vlc_action_button_pressed_background_color() -> Self {
        NsColorTheme::default().vlc_action_button_pressed_background_color()
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonPressedBorderColor]` using the default theme.
    pub fn vlc_action_button_pressed_border_color() -> Self {
        NsColorTheme::default().vlc_action_button_pressed_border_color()
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetBackgroundColor]` using the default theme.
    pub fn vlc_drop_target_background_color() -> Self {
        NsColorTheme::default().vlc_drop_target_background_color()
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetHighlightColor]` using the default theme.
    pub fn vlc_drop_target_highlight_color() -> Self {
        NsColorTheme::default().vlc_drop_target_highlight_color()
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetBorderColor]` using the default theme.
    pub fn vlc_drop_target_border_color() -> Self {
        NsColorTheme::default().vlc_drop_target_border_color()
    }

    /// `-[NSColor(VLCAdditions) VLCSubtleTintColor]`.
    pub const fn vlc_subtle_tint_color(self) -> Self {
        self.with_alpha_component(0.15)
    }

    /// `-[NSColor(VLCAdditions) VLCHighlightedTintColor]`.
    pub const fn vlc_highlighted_tint_color(self) -> Self {
        self.with_alpha_component(0.25)
    }
}

/// Trait modeling the Objective-C category `NSColor (VLCAdditions)` instance properties.
pub trait NsColorVlcAdditions {
    /// Returns `[self colorWithAlphaComponent:0.15]`.
    fn vlc_subtle_tint_color(&self) -> NsColor;

    /// Returns `[self colorWithAlphaComponent:0.25]`.
    fn vlc_highlighted_tint_color(&self) -> NsColor;
}

impl NsColorVlcAdditions for NsColor {
    fn vlc_subtle_tint_color(&self) -> NsColor {
        (*self).vlc_subtle_tint_color()
    }

    fn vlc_highlighted_tint_color(&self) -> NsColor {
        (*self).vlc_highlighted_tint_color()
    }
}

/// System appearance and OS version context used to resolve dynamic `NSColor` class properties.
#[derive(Debug, Clone, PartialEq)]
pub struct NsColorTheme {
    pub os_version: MacOsVersion,
    pub is_dark: bool,
    pub control_accent_color: NsColor,
    pub control_background_color: NsColor,
    pub label_color: NsColor,
    pub secondary_label_color: NsColor,
    pub named_colors: HashMap<String, NsColor>,
}

impl Default for NsColorTheme {
    fn default() -> Self {
        Self::light()
    }
}

impl NsColorTheme {
    /// Standard macOS 10.14+ light Aqua system colors and asset catalog entries.
    pub fn light() -> Self {
        let mut named_colors = HashMap::new();
        let subtle_border = NsColor {
            color_space: NsColorSpace::NamedAsset,
            ..NsColor::vlc_light_subtle_border_color()
        };
        named_colors.insert(VLC_SUBTLE_BORDER_COLOR_NAME.to_owned(), subtle_border);

        Self {
            os_version: MACOS_10_14,
            is_dark: false,
            control_accent_color: NsColor::from_system_rgba(0.0, 0.478, 1.0, 1.0),
            control_background_color: NsColor::from_system_rgba(1.0, 1.0, 1.0, 1.0),
            label_color: NsColor::from_system_rgba(0.0, 0.0, 0.0, 0.85),
            secondary_label_color: NsColor::from_system_rgba(0.0, 0.0, 0.0, 0.5),
            named_colors,
        }
    }

    /// Standard macOS 10.14+ dark Aqua system colors and asset catalog entries.
    pub fn dark() -> Self {
        let mut named_colors = HashMap::new();
        let subtle_border = NsColor {
            color_space: NsColorSpace::NamedAsset,
            ..NsColor::vlc_dark_subtle_border_color()
        };
        named_colors.insert(VLC_SUBTLE_BORDER_COLOR_NAME.to_owned(), subtle_border);

        Self {
            os_version: MACOS_10_14,
            is_dark: true,
            control_accent_color: NsColor::from_system_rgba(0.039, 0.518, 1.0, 1.0),
            control_background_color: NsColor::from_system_rgba(0.118, 0.118, 0.118, 1.0),
            label_color: NsColor::from_system_rgba(1.0, 1.0, 1.0, 0.85),
            secondary_label_color: NsColor::from_system_rgba(1.0, 1.0, 1.0, 0.55),
            named_colors,
        }
    }

    /// Pre-Mojave (`macOS 10.13.6`) theme where `controlAccentColor` is unavailable.
    pub fn pre_mojave() -> Self {
        let mut theme = Self::light();
        theme.os_version = MacOsVersion::new(10, 13, 6);
        theme
    }

    /// Resolves `+[NSColor colorNamed:]` against this theme's named color catalog.
    pub fn color_named(&self, name: &str) -> VlcResult<NsColor> {
        if let Some(&color) = self.named_colors.get(name) {
            return Ok(color);
        }
        if name == VLC_SUBTLE_BORDER_COLOR_NAME {
            let fallback = if self.is_dark {
                NsColor::vlc_dark_subtle_border_color()
            } else {
                NsColor::vlc_light_subtle_border_color()
            };
            return Ok(NsColor {
                color_space: NsColorSpace::NamedAsset,
                ..fallback
            });
        }
        Err(VlcError::NotFound(format!("named color {name:?} not found")))
    }

    /// `+[NSColor(VLCAdditions) VLCAccentColor]`:
    /// returns `controlAccentColor` on macOS 10.14+ and falls back to
    /// `VLCOrangeElementColor` on earlier macOS versions.
    pub fn vlc_accent_color(&self) -> NsColor {
        if self.os_version.is_at_least(MACOS_10_14) {
            self.control_accent_color
        } else {
            NsColor::vlc_orange_element_color()
        }
    }

    /// `+[NSColor(VLCAdditions) VLCSubtlerAccentColor]`.
    pub fn vlc_subtler_accent_color(&self) -> NsColor {
        self.vlc_accent_color().with_alpha_component(0.8)
    }

    /// `+[NSColor(VLCAdditions) VLCLibraryCardBackgroundColor]`.
    pub fn vlc_library_card_background_color(&self) -> NsColor {
        self.control_background_color
            .blended_color_with_fraction(0.04, self.label_color)
    }

    /// `+[NSColor(VLCAdditions) VLCSliderFillColor]`.
    pub fn vlc_slider_fill_color(&self) -> NsColor {
        self.vlc_accent_color()
    }

    /// `+[NSColor(VLCAdditions) VLCSubtleBorderColor]`.
    pub fn vlc_subtle_border_color(&self) -> NsColor {
        self.color_named(VLC_SUBTLE_BORDER_COLOR_NAME)
            .unwrap_or_else(|_| {
                if self.is_dark {
                    NsColor::vlc_dark_subtle_border_color()
                } else {
                    NsColor::vlc_light_subtle_border_color()
                }
            })
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonBackgroundColor]`.
    pub fn vlc_action_button_background_color(&self) -> NsColor {
        self.vlc_accent_color().with_alpha_component(0.04)
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonPressedBackgroundColor]`.
    pub fn vlc_action_button_pressed_background_color(&self) -> NsColor {
        self.vlc_accent_color().with_alpha_component(0.16)
    }

    /// `+[NSColor(VLCAdditions) VLCActionButtonPressedBorderColor]`.
    pub fn vlc_action_button_pressed_border_color(&self) -> NsColor {
        self.vlc_accent_color().with_alpha_component(0.55)
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetBackgroundColor]`.
    pub fn vlc_drop_target_background_color(&self) -> NsColor {
        self.control_background_color.with_alpha_component(0.5)
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetHighlightColor]`.
    pub fn vlc_drop_target_highlight_color(&self) -> NsColor {
        self.vlc_accent_color().with_alpha_component(0.08)
    }

    /// `+[NSColor(VLCAdditions) VLCDropTargetBorderColor]`.
    pub fn vlc_drop_target_border_color(&self) -> NsColor {
        self.secondary_label_color.with_alpha_component(0.5)
    }
}

const fn clamp_unit(v: f64) -> f64 {
    if v != v || v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn static_palette_colors_match_upstream_rgba_values() {
        let orange = NsColor::vlc_orange_element_color();
        assert_eq!(orange, NsColor::from_rgba(1.0, 0.38, 0.04, 1.0));

        let subtitle = NsColor::vlc_library_subtitle_color();
        assert_eq!(subtitle, NsColor::from_rgba(0.52, 0.57, 0.61, 1.0));

        let annotation = NsColor::vlc_library_annotation_color();
        assert_eq!(annotation, NsColor::white());

        let annotation_bg = NsColor::vlc_library_annotation_background_color();
        assert_eq!(annotation_bg, NsColor::from_rgba(0.0, 0.0, 0.0, 0.2));

        let sep_light = NsColor::vlc_library_separator_light_color();
        assert_eq!(sep_light, NsColor::from_rgba(0.89, 0.91, 0.93, 1.0));

        let sep_dark = NsColor::vlc_library_separator_dark_color();
        assert_eq!(sep_dark, NsColor::from_rgba(0.11, 0.09, 0.07, 1.0));

        let progress_bg = NsColor::vlc_library_progress_indicator_background_color();
        assert!(approx_eq(progress_bg.red, 37.0 / 255.0));
        assert!(approx_eq(progress_bg.green, 41.0 / 255.0));
        assert!(approx_eq(progress_bg.blue, 44.0 / 255.0));
        assert!(approx_eq(progress_bg.alpha, 0.8));

        assert_eq!(
            NsColor::vlc_slider_light_background_color(),
            NsColor::from_calibrated_white(0.5, 0.5)
        );
        assert_eq!(
            NsColor::vlc_slider_dark_background_color(),
            NsColor::from_calibrated_white(1.0, 0.2)
        );
        assert_eq!(
            NsColor::vlc_light_subtle_border_color(),
            NsColor::from_calibrated_white(0.85, 1.0)
        );
        assert_eq!(
            NsColor::vlc_dark_subtle_border_color(),
            NsColor::from_calibrated_white(0.3, 1.0)
        );
    }

    #[test]
    fn accent_color_respects_macos_10_14_availability_and_derived_alphas() {
        let mojave = NsColorTheme::light();
        assert_eq!(mojave.vlc_accent_color(), mojave.control_accent_color);
        assert_eq!(mojave.vlc_slider_fill_color(), mojave.vlc_accent_color());
        assert!(approx_eq(mojave.vlc_subtler_accent_color().alpha, 0.8));
        assert!(approx_eq(mojave.vlc_action_button_background_color().alpha, 0.04));
        assert!(approx_eq(
            mojave.vlc_action_button_pressed_background_color().alpha,
            0.16
        ));
        assert!(approx_eq(
            mojave.vlc_action_button_pressed_border_color().alpha,
            0.55
        ));
        assert!(approx_eq(mojave.vlc_drop_target_highlight_color().alpha, 0.08));

        let pre_mojave = NsColorTheme::pre_mojave();
        assert_eq!(
            pre_mojave.vlc_accent_color(),
            NsColor::vlc_orange_element_color()
        );
        assert_eq!(
            pre_mojave.vlc_action_button_pressed_border_color(),
            NsColor::vlc_orange_element_color().with_alpha_component(0.55)
        );
    }

    #[test]
    fn card_background_blending_drop_target_and_named_colors() {
        let light = NsColorTheme::light();
        let card = light.vlc_library_card_background_color();
        assert!(approx_eq(card.red, 0.96));
        assert!(approx_eq(card.green, 0.96));
        assert!(approx_eq(card.blue, 0.96));
        assert!(approx_eq(card.alpha, 0.994));

        assert!(approx_eq(light.vlc_drop_target_background_color().alpha, 0.5));
        assert!(approx_eq(light.vlc_drop_target_border_color().alpha, 0.5));

        let light_border = light.vlc_subtle_border_color();
        assert_eq!(light_border.color_space, NsColorSpace::NamedAsset);
        assert!(approx_eq(light_border.red, 0.85));

        let dark = NsColorTheme::dark();
        let dark_border = dark.vlc_subtle_border_color();
        assert_eq!(dark_border.color_space, NsColorSpace::NamedAsset);
        assert!(approx_eq(dark_border.red, 0.3));

        assert!(matches!(
            light.color_named("NonExistentColor"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn instance_tint_helpers_and_rgba8_conversion() {
        let base = NsColor::vlc_orange_element_color();
        let subtle = NsColorVlcAdditions::vlc_subtle_tint_color(&base);
        let highlighted = NsColorVlcAdditions::vlc_highlighted_tint_color(&base);

        assert!(approx_eq(subtle.red, base.red));
        assert!(approx_eq(subtle.green, base.green));
        assert!(approx_eq(subtle.blue, base.blue));
        assert!(approx_eq(subtle.alpha, 0.15));

        assert!(approx_eq(highlighted.red, base.red));
        assert!(approx_eq(highlighted.green, base.green));
        assert!(approx_eq(highlighted.blue, base.blue));
        assert!(approx_eq(highlighted.alpha, 0.25));

        assert_eq!(base.to_rgba8(), [255, 97, 10, 255]);
    }
}
