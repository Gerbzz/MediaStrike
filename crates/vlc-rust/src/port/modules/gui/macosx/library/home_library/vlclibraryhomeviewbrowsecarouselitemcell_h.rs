//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemCell.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream Author: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Pure-Rust representation of AppKit's `NSColor` in normalized RGBA space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl Default for NsColor {
    fn default() -> Self {
        Self::black()
    }
}

impl NsColor {
    /// Creates a validated RGBA color where each channel lies in `0.0..=1.0`.
    pub fn new(red: f64, green: f64, blue: f64, alpha: f64) -> VlcResult<Self> {
        for (name, val) in [
            ("red", red),
            ("green", green),
            ("blue", blue),
            ("alpha", alpha),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(VlcError::InvalidArg(format!(
                    "NsColor channel `{name}` out of 0.0..=1.0 range: {val}"
                )));
            }
        }
        Ok(Self {
            red,
            green,
            blue,
            alpha,
        })
    }

    /// Creates an RGBA color by clamping non-NaN values to `0.0..=1.0` (NaN maps to `0.0`).
    pub fn from_rgba_clamped(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        let clamp01 = |v: f64| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        Self {
            red: clamp01(red),
            green: clamp01(green),
            blue: clamp01(blue),
            alpha: clamp01(alpha),
        }
    }

    /// Parses a `#RRGGBB` or `#RRGGBBAA` hexadecimal color string.
    pub fn from_hex(hex: &str) -> VlcResult<Self> {
        let raw = hex.strip_prefix('#').unwrap_or(hex);
        if !raw.is_ascii() {
            return Err(VlcError::InvalidArg(format!(
                "expected ASCII #RRGGBB or #RRGGBBAA hex color, got `{hex}`"
            )));
        }
        let parse_byte = |slice: &str| -> VlcResult<f64> {
            u8::from_str_radix(slice, 16)
                .map(|b| f64::from(b) / 255.0)
                .map_err(|_| VlcError::InvalidArg(format!("invalid hex color component: {slice}")))
        };

        match raw.len() {
            6 => Ok(Self {
                red: parse_byte(&raw[0..2])?,
                green: parse_byte(&raw[2..4])?,
                blue: parse_byte(&raw[4..6])?,
                alpha: 1.0,
            }),
            8 => Ok(Self {
                red: parse_byte(&raw[0..2])?,
                green: parse_byte(&raw[2..4])?,
                blue: parse_byte(&raw[4..6])?,
                alpha: parse_byte(&raw[6..8])?,
            }),
            _ => Err(VlcError::InvalidArg(format!(
                "expected #RRGGBB or #RRGGBBAA hex color, got `{hex}`"
            ))),
        }
    }

    /// Formats the color as `#RRGGBBAA`.
    pub fn to_hex_rgba(self) -> String {
        let [r, g, b, a] = self.to_rgba_u8();
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }

    /// Converts normalized channels to 8-bit `[R, G, B, A]` components.
    pub fn to_rgba_u8(self) -> [u8; 4] {
        let to_u8 = |v: f64| -> u8 {
            if v.is_nan() {
                0
            } else {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        };
        [
            to_u8(self.red),
            to_u8(self.green),
            to_u8(self.blue),
            to_u8(self.alpha),
        ]
    }

    /// Returns a copy of this color with an updated validated alpha channel.
    pub fn with_alpha(self, alpha: f64) -> VlcResult<Self> {
        Self::new(self.red, self.green, self.blue, alpha)
    }

    pub const fn black() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        }
    }

    pub const fn white() -> Self {
        Self {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
            alpha: 1.0,
        }
    }

    pub const fn clear() -> Self {
        Self {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        }
    }
}

/// Control state corresponding to AppKit's `NSControlStateValue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NsControlState {
    #[default]
    Off,
    On,
    Mixed,
}

/// Pure-Rust representation of AppKit's `NSButtonCell` base class state.
#[derive(Debug, Clone, PartialEq)]
pub struct NsButtonCell {
    pub title: String,
    pub image_identifier: Option<String>,
    pub enabled: bool,
    pub highlighted: bool,
    pub state: NsControlState,
}

impl Default for NsButtonCell {
    fn default() -> Self {
        Self {
            title: String::new(),
            image_identifier: None,
            enabled: true,
            highlighted: false,
            state: NsControlState::Off,
        }
    }
}

impl NsButtonCell {
    /// Creates an enabled, unhighlighted `NsButtonCell` with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }
}

/// Rust port of `@interface VLCLibraryHomeViewBrowseCarouselItemCell : NSButtonCell`.
///
/// Mirrors the non-null Objective-C properties declared in
/// `VLCLibraryHomeViewBrowseCarouselItemCell.h`:
/// - `@property (nonatomic, readwrite, copy) NSString *subtitle;`
/// - `@property (nonatomic, readwrite, strong) NSColor *iconTint;`
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VLCLibraryHomeViewBrowseCarouselItemCell {
    /// Inherited `NSButtonCell` base state.
    pub button_cell: NsButtonCell,
    /// Secondary subtitle text displayed beneath the cell title (`copy`).
    pub subtitle: String,
    /// Tint color applied to the cell's icon badge and image (`strong`).
    pub icon_tint: NsColor,
}

impl Deref for VLCLibraryHomeViewBrowseCarouselItemCell {
    type Target = NsButtonCell;

    fn deref(&self) -> &Self::Target {
        &self.button_cell
    }
}

impl DerefMut for VLCLibraryHomeViewBrowseCarouselItemCell {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.button_cell
    }
}

impl VLCLibraryHomeViewBrowseCarouselItemCell {
    /// Constructs a new carousel item cell with title, subtitle, and icon tint.
    pub fn new(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        icon_tint: NsColor,
    ) -> Self {
        Self {
            button_cell: NsButtonCell::new(title),
            subtitle: subtitle.into(),
            icon_tint,
        }
    }

    /// Returns the cell's primary title (inherited from `NSButtonCell`).
    pub fn title(&self) -> &str {
        &self.button_cell.title
    }

    /// Updates the cell's primary title (inherited from `NSButtonCell`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.button_cell.title = title.into();
    }

    /// Returns the cell's `subtitle` property.
    pub fn subtitle(&self) -> &str {
        &self.subtitle
    }

    /// Sets the cell's `subtitle` property (copy semantics).
    pub fn set_subtitle(&mut self, subtitle: impl Into<String>) {
        self.subtitle = subtitle.into();
    }

    /// Returns the cell's `iconTint` property.
    pub fn icon_tint(&self) -> NsColor {
        self.icon_tint
    }

    /// Sets the cell's `iconTint` property.
    pub fn set_icon_tint(&mut self, icon_tint: NsColor) {
        self.icon_tint = icon_tint;
    }

    /// Returns whether the cell is enabled (`NSButtonCell.enabled`).
    pub fn is_enabled(&self) -> bool {
        self.button_cell.enabled
    }

    /// Sets whether the cell is enabled (`NSButtonCell.enabled`).
    pub fn set_enabled(&mut self, enabled: bool) {
        self.button_cell.enabled = enabled;
    }

    /// Returns whether the cell is currently highlighted (`NSButtonCell.highlighted`).
    pub fn is_highlighted(&self) -> bool {
        self.button_cell.highlighted
    }

    /// Sets whether the cell is highlighted (`NSButtonCell.highlighted`).
    pub fn set_highlighted(&mut self, highlighted: bool) {
        self.button_cell.highlighted = highlighted;
    }

    /// Returns the optional image identifier (`NSButtonCell.image`).
    pub fn image_identifier(&self) -> Option<&str> {
        self.button_cell.image_identifier.as_deref()
    }

    /// Sets the optional image identifier (`NSButtonCell.image`).
    pub fn set_image_identifier(&mut self, image_identifier: Option<String>) {
        self.button_cell.image_identifier = image_identifier;
    }

    /// Serializes cell display properties into a `VlcMeta` record.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("title", self.title());
        meta.set("subtitle", self.subtitle());
        meta.set("icon_tint", self.icon_tint.to_hex_rgba());
        if let Some(image) = self.image_identifier() {
            meta.set("image", image);
        }
        meta
    }

    /// Reconstructs a cell from a `VlcMeta` record (`title` and `subtitle` default to empty).
    pub fn from_meta(meta: &VlcMeta) -> VlcResult<Self> {
        let title = meta.get("title").unwrap_or_default();
        let subtitle = meta.get("subtitle").unwrap_or_default();
        let icon_tint = match meta.get("icon_tint") {
            Some(hex) => NsColor::from_hex(hex)?,
            None => NsColor::default(),
        };
        let mut cell = Self::new(title, subtitle, icon_tint);
        cell.set_image_identifier(meta.get("image").map(str::to_owned));
        Ok(cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cell_initializes_nonnull_properties() {
        let cell = VLCLibraryHomeViewBrowseCarouselItemCell::default();
        assert_eq!(cell.title(), "");
        assert_eq!(cell.subtitle(), "");
        assert_eq!(cell.icon_tint(), NsColor::black());
        assert!(cell.is_enabled());
        assert!(!cell.is_highlighted());
        assert_eq!(cell.state, NsControlState::Off);
    }

    #[test]
    fn readwrite_properties_and_inherited_button_cell_state_update() {
        let tint = NsColor::new(1.0, 0.5, 0.0, 1.0).expect("valid RGBA");
        let mut cell =
            VLCLibraryHomeViewBrowseCarouselItemCell::new("Movies", "24 items", tint);
        assert_eq!(cell.title(), "Movies");
        assert_eq!(cell.subtitle(), "24 items");
        assert_eq!(cell.icon_tint(), tint);

        let updated_tint = NsColor::from_hex("#336699CC").expect("valid hex");
        cell.set_title("TV Shows");
        cell.set_subtitle("12 series");
        cell.set_icon_tint(updated_tint);
        cell.set_highlighted(true);
        cell.set_enabled(false);
        cell.set_image_identifier(Some("tv.fill".to_string()));
        cell.state = NsControlState::On;

        assert_eq!(cell.title(), "TV Shows");
        assert_eq!(cell.subtitle(), "12 series");
        assert_eq!(cell.icon_tint(), updated_tint);
        assert!(cell.is_highlighted());
        assert!(!cell.is_enabled());
        assert_eq!(cell.image_identifier(), Some("tv.fill"));
        assert_eq!(cell.state, NsControlState::On);
    }

    #[test]
    fn color_validation_and_meta_roundtrip() {
        assert!(NsColor::new(-0.1, 0.0, 0.0, 1.0).is_err());
        assert!(NsColor::new(0.0, f64::NAN, 0.0, 1.0).is_err());
        assert!(NsColor::from_hex("#12345").is_err());

        let tint = NsColor::from_hex("#FF8000").expect("6-digit hex");
        let mut cell =
            VLCLibraryHomeViewBrowseCarouselItemCell::new("Music", "480 tracks", tint);
        cell.set_image_identifier(Some("music.note".to_string()));

        let meta = cell.to_meta();
        let restored = VLCLibraryHomeViewBrowseCarouselItemCell::from_meta(&meta)
            .expect("roundtrip from VlcMeta");
        assert_eq!(restored.title(), "Music");
        assert_eq!(restored.subtitle(), "480 tracks");
        assert_eq!(restored.image_identifier(), Some("music.note"));
        assert_eq!(restored.icon_tint().to_rgba_u8(), [255, 128, 0, 255]);
    }
}
