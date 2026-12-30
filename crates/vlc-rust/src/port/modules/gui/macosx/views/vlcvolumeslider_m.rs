//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCVolumeSlider.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/views/VLCVolumeSlider.m` (and `VLCVolumeSlider.h`)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later (and compatible with videolan/vlc LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;

/// Name of the custom `NSSliderCell` subclass returned by `+[VLCVolumeSlider cellClass]`.
pub const CELL_CLASS_NAME: &str = "VLCVolumeSliderCell";

/// Visual appearance style applied to the volume slider cell.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SliderAppearanceStyle {
    #[default]
    Light,
    Dark,
}

/// Pure-Rust representation of AppKit's `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    /// Creates a new rectangle from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// macOS deployment/runtime version used for `@available(macOS 10.14, *)` checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Creates a semantic macOS version tuple.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Returns `true` when running on macOS 10.14 (Mojave) or newer,
    /// matching `@available(macOS 10.14, *)`.
    pub const fn supports_effective_appearance(self) -> bool {
        self.major > 10 || (self.major == 10 && self.minor >= 14)
    }
}

impl Default for MacOsVersion {
    fn default() -> Self {
        Self::new(10, 14, 0)
    }
}

/// Runtime class identity of the cell attached to the slider.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum VlcSliderCellKind {
    VolumeSliderCell,
    Other(String),
}

/// State model for `VLCVolumeSliderCell` manipulated by `VLCVolumeSlider`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVolumeSliderCellState {
    pub kind: VlcSliderCellKind,
    pub style: SliderAppearanceStyle,
}

impl Default for VlcVolumeSliderCellState {
    fn default() -> Self {
        Self {
            kind: VlcSliderCellKind::VolumeSliderCell,
            style: SliderAppearanceStyle::Light,
        }
    }
}

impl VlcVolumeSliderCellState {
    /// Creates a valid `VLCVolumeSliderCell` instance in the default light style.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a cell state with an arbitrary class name (used to test type validation).
    pub fn with_other_class(class_name: impl Into<String>) -> Self {
        Self {
            kind: VlcSliderCellKind::Other(class_name.into()),
            style: SliderAppearanceStyle::Light,
        }
    }

    /// Returns `true` if this cell is an instance of `VLCVolumeSliderCell`.
    pub fn is_volume_slider_cell(&self) -> bool {
        matches!(self.kind, VlcSliderCellKind::VolumeSliderCell)
    }

    /// Mirrors `-[VLCVolumeSliderCell setSliderStyleLight]`.
    pub fn set_slider_style_light(&mut self) {
        self.style = SliderAppearanceStyle::Light;
    }

    /// Mirrors `-[VLCVolumeSliderCell setSliderStyleDark]`.
    pub fn set_slider_style_dark(&mut self) {
        self.style = SliderAppearanceStyle::Dark;
    }
}

/// Pure-Rust representation of `VLCVolumeSlider` (`VLCDefaultValueSlider` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVolumeSlider {
    cell: VlcVolumeSliderCellState,
    bounds: NsRect,
    last_invalidated_rect: Option<NsRect>,
    clips_to_bounds: bool,
    should_show_dark_appearance: bool,
    default_value: f64,
    is_scrollable: bool,
}

impl VlcVolumeSlider {
    /// Mirrors `+[VLCVolumeSlider cellClass]`, returning `"VLCVolumeSliderCell"`.
    pub const fn cell_class() -> &'static str {
        CELL_CLASS_NAME
    }

    /// Mirrors `-[VLCVolumeSlider initWithCoder:]`.
    ///
    /// Validates that `cell` is a `VLCVolumeSliderCell` (corresponding to `NSAssert`),
    /// and on macOS 10.14+ synchronizes effective appearance and enables `clips_to_bounds`.
    /// On earlier macOS releases it forces the light slider style.
    pub fn init_with_coder(
        cell: VlcVolumeSliderCellState,
        bounds: NsRect,
        os_version: MacOsVersion,
        should_show_dark_appearance: bool,
    ) -> VlcResult<Self> {
        if !cell.is_volume_slider_cell() {
            return Err(VlcError::InvalidArg(
                "VLCVolumeSlider cell is not VLCVolumeSliderCell".to_string(),
            ));
        }

        let mut slider = Self {
            cell,
            bounds,
            last_invalidated_rect: None,
            clips_to_bounds: false,
            should_show_dark_appearance,
            default_value: f64::MAX,
            is_scrollable: true,
        };

        if os_version.supports_effective_appearance() {
            slider.view_did_change_effective_appearance();
            slider.clips_to_bounds = true;
        } else {
            slider.cell.set_slider_style_light();
        }

        Ok(slider)
    }

    /// Mirrors `-[VLCVolumeSlider setNeedsDisplayInRect:]`.
    ///
    /// Workaround for macOS 10.7 custom `NSSliderCell` redraw clipping: ignores
    /// `_invalid_rect` and marks the entire `bounds` rectangle as needing display.
    pub fn set_needs_display_in_rect(&mut self, _invalid_rect: NsRect) {
        self.last_invalidated_rect = Some(self.bounds);
    }

    /// Mirrors `-[VLCVolumeSlider viewDidChangeEffectiveAppearance]`.
    pub fn view_did_change_effective_appearance(&mut self) {
        if self.should_show_dark_appearance {
            self.cell.set_slider_style_dark();
        } else {
            self.cell.set_slider_style_light();
        }
    }

    /// Updates `shouldShowDarkAppearance` and applies the effective appearance transition.
    pub fn set_should_show_dark_appearance(&mut self, dark: bool) {
        self.should_show_dark_appearance = dark;
        self.view_did_change_effective_appearance();
    }

    /// Returns whether the view should currently display dark appearance.
    pub const fn should_show_dark_appearance(&self) -> bool {
        self.should_show_dark_appearance
    }

    /// Returns a reference to the underlying `VLCVolumeSliderCell` state.
    pub const fn cell(&self) -> &VlcVolumeSliderCellState {
        &self.cell
    }

    /// Returns the slider view bounds.
    pub const fn bounds(&self) -> NsRect {
        self.bounds
    }

    /// Updates the slider view bounds.
    pub fn set_bounds(&mut self, bounds: NsRect) {
        self.bounds = bounds;
    }

    /// Returns whether `clipsToBounds` is enabled.
    pub const fn clips_to_bounds(&self) -> bool {
        self.clips_to_bounds
    }

    /// Returns the most recent rect forwarded to `[super setNeedsDisplayInRect:]`.
    pub const fn last_invalidated_rect(&self) -> Option<NsRect> {
        self.last_invalidated_rect
    }

    /// Returns the `VLCDefaultValueSlider` default snap value (`f64::MAX` when unset).
    pub const fn default_value(&self) -> f64 {
        self.default_value
    }

    /// Sets the `VLCDefaultValueSlider` default snap value (`f64::MAX` to unset).
    pub fn set_default_value(&mut self, value: f64) {
        self.default_value = value;
    }

    /// Returns whether the slider responds to mouse/trackpad scroll wheel events.
    pub const fn is_scrollable(&self) -> bool {
        self.is_scrollable
    }

    /// Sets whether the slider responds to mouse/trackpad scroll wheel events.
    pub fn set_scrollable(&mut self, scrollable: bool) {
        self.is_scrollable = scrollable;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_class_returns_vlc_volume_slider_cell() {
        assert_eq!(VlcVolumeSlider::cell_class(), "VLCVolumeSliderCell");
    }

    #[test]
    fn init_with_coder_rejects_non_volume_slider_cell() {
        let wrong_cell = VlcVolumeSliderCellState::with_other_class("NSSliderCell");
        let err = VlcVolumeSlider::init_with_coder(
            wrong_cell,
            NsRect::new(0.0, 0.0, 100.0, 20.0),
            MacOsVersion::new(14, 0, 0),
            true,
        )
        .unwrap_err();

        assert_eq!(
            err,
            VlcError::InvalidArg("VLCVolumeSlider cell is not VLCVolumeSliderCell".to_string())
        );
    }

    #[test]
    fn init_with_coder_macos_10_14_plus_applies_appearance_and_clips() {
        let bounds = NsRect::new(0.0, 0.0, 120.0, 24.0);
        let mut slider = VlcVolumeSlider::init_with_coder(
            VlcVolumeSliderCellState::new(),
            bounds,
            MacOsVersion::new(10, 14, 0),
            true,
        )
        .expect("valid VLCVolumeSliderCell should initialize");

        assert!(slider.clips_to_bounds());
        assert_eq!(slider.cell().style, SliderAppearanceStyle::Dark);

        slider.set_should_show_dark_appearance(false);
        assert_eq!(slider.cell().style, SliderAppearanceStyle::Light);
    }

    #[test]
    fn init_with_coder_pre_10_14_forces_light_without_clipping() {
        let bounds = NsRect::new(0.0, 0.0, 120.0, 24.0);
        let mut cell = VlcVolumeSliderCellState::new();
        cell.set_slider_style_dark();

        let slider = VlcVolumeSlider::init_with_coder(
            cell,
            bounds,
            MacOsVersion::new(10, 13, 6),
            true,
        )
        .expect("valid VLCVolumeSliderCell should initialize");

        assert!(!slider.clips_to_bounds());
        assert_eq!(slider.cell().style, SliderAppearanceStyle::Light);
    }

    #[test]
    fn set_needs_display_in_rect_invalidates_full_bounds() {
        let bounds = NsRect::new(10.0, 20.0, 150.0, 22.0);
        let mut slider = VlcVolumeSlider::init_with_coder(
            VlcVolumeSliderCellState::new(),
            bounds,
            MacOsVersion::new(13, 5, 0),
            false,
        )
        .expect("valid VLCVolumeSliderCell should initialize");

        let partial = NsRect::new(12.0, 22.0, 10.0, 10.0);
        slider.set_needs_display_in_rect(partial);
        assert_eq!(slider.last_invalidated_rect(), Some(bounds));
    }
}
