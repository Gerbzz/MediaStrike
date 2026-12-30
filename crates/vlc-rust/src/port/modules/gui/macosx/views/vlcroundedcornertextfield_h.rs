//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCRoundedCornerTextField.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCRoundedCornerTextField.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Defines the pure-Rust interface contract for `@interface VLCRoundedCornerTextField : NSTextField`,
//! exposing `@property (readwrite, assign, nonatomic) BOOL useStrongRounding` along with the
//! underlying `NSTextField` / `CALayer` state modeled by the macOS view header.

use crate::prelude::*;

/// Text alignment modeled after AppKit's `NSTextAlignment` for `VLCRoundedCornerTextField`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlignment {
    Left,
    Right,
    #[default]
    Center,
    Justified,
    Natural,
}

/// Pure-Rust representation of `@interface VLCRoundedCornerTextField : NSTextField`.
///
/// Mirrors the header's `useStrongRounding` property (`BOOL`, `readwrite`, `assign`, `nonatomic`)
/// together with the non-nullable text field and layer-backed appearance state.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcRoundedCornerTextField {
    /// Mirrors `@property (readwrite, assign, nonatomic) BOOL useStrongRounding`.
    pub use_strong_rounding: bool,
    /// Current corner radius (`CALayer.cornerRadius`) derived from `use_strong_rounding`.
    pub corner_radius: f64,
    /// Whether the layer clips sublayers/contents to its rounded bounds (`CALayer.masksToBounds`).
    pub masks_to_bounds: bool,
    /// Whether the text field itself draws a background (`NSTextField.drawsBackground`).
    pub draws_background: bool,
    /// Whether the view is layer-backed (`NSView.wantsLayer`).
    pub wants_layer: bool,
    /// Whether the text field draws a bezel (`NSTextField.bezeled`).
    pub bezeled: bool,
    /// Whether the text field is user-editable (`NSTextField.editable`).
    pub editable: bool,
    /// Text alignment (`NSTextField.alignment`).
    pub alignment: TextAlignment,
    /// Non-null text content (`NS_ASSUME_NONNULL_BEGIN`, `NSControl.stringValue`).
    pub string_value: String,
}

impl Default for VlcRoundedCornerTextField {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcRoundedCornerTextField {
    /// Default light corner radius (`VLCRoundedCornerTextFieldLightCornerRadius = 3.0`).
    pub const LIGHT_CORNER_RADIUS: f64 = 3.0;

    /// Strong corner radius (`VLCRoundedCornerTextFieldStrongCornerRadius = 10.0`).
    pub const STRONG_CORNER_RADIUS: f64 = 10.0;

    /// Creates a new `VlcRoundedCornerTextField` configured with default appearance state
    /// (`useStrongRounding = false`, centered non-editable, layer-backed with light rounding).
    pub const fn new() -> Self {
        Self {
            use_strong_rounding: false,
            corner_radius: Self::LIGHT_CORNER_RADIUS,
            masks_to_bounds: true,
            draws_background: false,
            wants_layer: true,
            bezeled: false,
            editable: false,
            alignment: TextAlignment::Center,
            string_value: String::new(),
        }
    }

    /// Creates a new `VlcRoundedCornerTextField` initialized with the given label text.
    pub fn with_string(text: impl Into<String>) -> Self {
        let mut field = Self::new();
        field.string_value = text.into();
        field
    }

    /// Returns whether strong corner rounding is enabled (`useStrongRounding`).
    pub const fn use_strong_rounding(&self) -> bool {
        self.use_strong_rounding
    }

    /// Sets `useStrongRounding` (`setUseStrongRounding:`) and updates the active corner radius
    /// to `STRONG_CORNER_RADIUS` when `true` or `LIGHT_CORNER_RADIUS` when `false`.
    pub fn set_use_strong_rounding(&mut self, use_strong_rounding: bool) {
        self.use_strong_rounding = use_strong_rounding;
        self.corner_radius = Self::corner_radius_for_rounding(use_strong_rounding);
    }

    /// Maps a `useStrongRounding` boolean to its corresponding corner radius in points.
    pub const fn corner_radius_for_rounding(use_strong_rounding: bool) -> f64 {
        if use_strong_rounding {
            Self::STRONG_CORNER_RADIUS
        } else {
            Self::LIGHT_CORNER_RADIUS
        }
    }

    /// Returns the active corner radius in points.
    pub const fn corner_radius(&self) -> f64 {
        self.corner_radius
    }

    /// Explicitly overrides the corner radius after validating it is finite and non-negative.
    pub fn set_corner_radius(&mut self, corner_radius: f64) -> VlcResult<()> {
        if !corner_radius.is_finite() || corner_radius < 0.0 {
            return Err(VlcError::InvalidArg(
                "corner radius must be finite and non-negative".to_string(),
            ));
        }
        self.corner_radius = corner_radius;
        Ok(())
    }

    /// Returns the current text content (`stringValue`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Sets the text content (`setStringValue:`).
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initializes_with_light_rounding_and_non_editable_layer_state() {
        let field = VlcRoundedCornerTextField::default();
        assert_eq!(field, VlcRoundedCornerTextField::new());
        assert!(!field.use_strong_rounding());
        assert_eq!(
            field.corner_radius(),
            VlcRoundedCornerTextField::LIGHT_CORNER_RADIUS
        );
        assert!(field.wants_layer);
        assert!(field.masks_to_bounds);
        assert!(!field.draws_background);
        assert!(!field.bezeled);
        assert!(!field.editable);
        assert_eq!(field.alignment, TextAlignment::Center);
        assert_eq!(field.string_value(), "");
    }

    #[test]
    fn set_use_strong_rounding_toggles_corner_radius() {
        let mut field = VlcRoundedCornerTextField::with_string("4K HDR");
        assert_eq!(field.string_value(), "4K HDR");

        field.set_use_strong_rounding(true);
        assert!(field.use_strong_rounding());
        assert_eq!(
            field.corner_radius(),
            VlcRoundedCornerTextField::STRONG_CORNER_RADIUS
        );

        field.set_use_strong_rounding(false);
        assert!(!field.use_strong_rounding());
        assert_eq!(
            field.corner_radius(),
            VlcRoundedCornerTextField::LIGHT_CORNER_RADIUS
        );
    }

    #[test]
    fn set_corner_radius_rejects_invalid_values() {
        let mut field = VlcRoundedCornerTextField::new();
        assert!(matches!(
            field.set_corner_radius(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            field.set_corner_radius(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            field.set_corner_radius(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            field.corner_radius(),
            VlcRoundedCornerTextField::LIGHT_CORNER_RADIUS
        );

        assert!(field.set_corner_radius(6.5).is_ok());
        assert_eq!(field.corner_radius(), 6.5);
    }

    #[test]
    fn set_string_value_updates_label_text() {
        let mut field = VlcRoundedCornerTextField::new();
        field.set_string_value("1080p");
        assert_eq!(field.string_value(), "1080p");
    }
}
