//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCVolumeSliderCell.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCVolumeSliderCell.m`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Marvin Scholz <epirat07 at gmail dot com>
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Corner radius (`trackBorderRadius`) used for both the empty and filled track paths.
pub const TRACK_BORDER_RADIUS: f64 = 1.0;

/// Default knob thickness when no external cell metric override is supplied.
pub const DEFAULT_KNOB_THICKNESS: f64 = 12.0;

/// Light-theme empty slider track color (`NSColor.VLCSliderLightBackgroundColor`: calibrated white 0.5, alpha 0.5).
pub const VLC_SLIDER_LIGHT_BACKGROUND_COLOR: RgbaColor = RgbaColor::from_calibrated_white(0.5, 0.5);

/// Dark-theme empty slider track color (`NSColor.VLCSliderDarkBackgroundColor`: calibrated white 1.0, alpha 0.2).
pub const VLC_SLIDER_DARK_BACKGROUND_COLOR: RgbaColor = RgbaColor::from_calibrated_white(1.0, 0.2);

/// Default filled slider track color (`NSColor.VLCSliderFillColor` -> `VLCAccentColor` / `VLCOrangeElementColor`).
pub const VLC_SLIDER_FILL_COLOR: RgbaColor = RgbaColor::new(1.0, 0.38, 0.04, 1.0);

/// RGBA color representation replacing AppKit `NSColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    /// Creates an RGBA color from `[0.0, 1.0]` channel values.
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    /// Mirrors `[NSColor colorWithCalibratedWhite:alpha:]`.
    pub const fn from_calibrated_white(white: f64, alpha: f64) -> Self {
        Self {
            r: white,
            g: white,
            b: white,
            a: alpha,
        }
    }
}

/// User interface layout direction (`NSUserInterfaceLayoutDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Visual appearance preset for the volume slider track.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SliderStyle {
    #[default]
    Light,
    Dark,
}

/// 2D rectangle matching AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    /// Creates a rectangle from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Rounded rectangle geometry matching `[NSBezierPath bezierPathWithRoundedRect:xRadius:yRadius:]`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RoundedRectPath {
    pub rect: NsRect,
    pub x_radius: f64,
    pub y_radius: f64,
}

impl RoundedRectPath {
    /// Constructs a rounded rectangle path with explicit horizontal and vertical corner radii.
    pub const fn with_rounded_rect(rect: NsRect, x_radius: f64, y_radius: f64) -> Self {
        Self {
            rect,
            x_radius,
            y_radius,
        }
    }
}

/// A single fill operation emitted by `drawBarInside:flipped:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FillCommand {
    pub path: RoundedRectPath,
    pub color: RgbaColor,
}

/// Complete rendering output for `VLCVolumeSliderCell::draw_bar_inside`.
///
/// The commands are ordered identically to upstream AppKit drawing:
/// 1. Empty track background fill
/// 2. Filled track foreground fill
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SliderBarDrawPlan {
    pub empty_track: FillCommand,
    pub filled_track: FillCommand,
}

impl SliderBarDrawPlan {
    /// Returns the ordered sequence of fill commands (`[empty_track, filled_track]`).
    pub const fn commands(&self) -> [FillCommand; 2] {
        [self.empty_track, self.filled_track]
    }
}

/// Custom volume slider cell matching `VLCVolumeSliderCell`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCVolumeSliderCell {
    is_rtl: bool,
    style: SliderStyle,
    empty_slider_background_color: RgbaColor,
    filled_color: RgbaColor,
    knob_thickness: f64,
}

impl Default for VLCVolumeSliderCell {
    fn default() -> Self {
        Self::new(LayoutDirection::LeftToRight)
    }
}

impl VLCVolumeSliderCell {
    /// Initializes a new cell (`-init`), defaulting to light slider style and detecting RTL layout.
    pub fn new(layout_direction: LayoutDirection) -> Self {
        let mut cell = Self {
            is_rtl: layout_direction == LayoutDirection::RightToLeft,
            style: SliderStyle::Light,
            empty_slider_background_color: VLC_SLIDER_LIGHT_BACKGROUND_COLOR,
            filled_color: VLC_SLIDER_FILL_COLOR,
            knob_thickness: DEFAULT_KNOB_THICKNESS,
        };
        cell.set_slider_style_light();
        cell
    }

    /// Initializes a cell from a decoded archive (`-initWithCoder:`), matching `-init` setup.
    pub fn init_with_coder(layout_direction: LayoutDirection) -> Self {
        Self::new(layout_direction)
    }

    /// Switches the empty track background to light mode (`-setSliderStyleLight`).
    pub fn set_slider_style_light(&mut self) {
        self.style = SliderStyle::Light;
        self.empty_slider_background_color = VLC_SLIDER_LIGHT_BACKGROUND_COLOR;
    }

    /// Switches the empty track background to dark mode (`-setSliderStyleDark`).
    pub fn set_slider_style_dark(&mut self) {
        self.style = SliderStyle::Dark;
        self.empty_slider_background_color = VLC_SLIDER_DARK_BACKGROUND_COLOR;
    }

    /// Returns whether the cell uses right-to-left layout (`_isRTL`).
    pub const fn is_rtl(&self) -> bool {
        self.is_rtl
    }

    /// Returns the active slider style (`Light` or `Dark`).
    pub const fn style(&self) -> SliderStyle {
        self.style
    }

    /// Returns the current empty-track background color (`_emptySliderBackgroundColor`).
    pub const fn empty_slider_background_color(&self) -> RgbaColor {
        self.empty_slider_background_color
    }

    /// Returns the current filled-track color (`VLCSliderFillColor`).
    pub const fn filled_color(&self) -> RgbaColor {
        self.filled_color
    }

    /// Overrides the filled-track accent color (e.g., system `controlAccentColor`).
    pub fn set_filled_color(&mut self, color: RgbaColor) {
        self.filled_color = color;
    }

    /// Returns the knob thickness (`self.knobThickness`) used to compute the knob center.
    pub const fn knob_thickness(&self) -> f64 {
        self.knob_thickness
    }

    /// Sets the knob thickness (`self.knobThickness`).
    pub fn set_knob_thickness(&mut self, thickness: f64) {
        self.knob_thickness = thickness;
    }

    /// Computes the empty and filled rounded-rect draw plan (`-drawBarInside:flipped:`).
    ///
    /// `knob_rect` corresponds to `[self knobRectFlipped:NO]` from `NSSliderCell`.
    pub fn draw_bar_inside(
        &self,
        rect: NsRect,
        knob_rect: NsRect,
        _flipped: bool,
    ) -> SliderBarDrawPlan {
        let empty_track_path =
            RoundedRectPath::with_rounded_rect(rect, TRACK_BORDER_RADIUS, TRACK_BORDER_RADIUS);

        let mut filled_track_rect = rect;
        let slider_center = knob_rect.x + (self.knob_thickness / 2.0);

        if self.is_rtl {
            filled_track_rect.width = rect.x + rect.width - slider_center;
            filled_track_rect.x = slider_center;
        } else {
            filled_track_rect.width = slider_center;
        }

        let filled_track_path = RoundedRectPath::with_rounded_rect(
            filled_track_rect,
            TRACK_BORDER_RADIUS,
            TRACK_BORDER_RADIUS,
        );

        SliderBarDrawPlan {
            empty_track: FillCommand {
                path: empty_track_path,
                color: self.empty_slider_background_color,
            },
            filled_track: FillCommand {
                path: filled_track_path,
                color: self.filled_color,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_init_and_style_switching() {
        let mut cell = VLCVolumeSliderCell::init_with_coder(LayoutDirection::LeftToRight);
        assert!(!cell.is_rtl());
        assert_eq!(cell.style(), SliderStyle::Light);
        assert_eq!(
            cell.empty_slider_background_color(),
            VLC_SLIDER_LIGHT_BACKGROUND_COLOR
        );
        assert_eq!(cell.filled_color(), VLC_SLIDER_FILL_COLOR);

        cell.set_slider_style_dark();
        assert_eq!(cell.style(), SliderStyle::Dark);
        assert_eq!(
            cell.empty_slider_background_color(),
            VLC_SLIDER_DARK_BACKGROUND_COLOR
        );

        cell.set_slider_style_light();
        assert_eq!(cell.style(), SliderStyle::Light);
        assert_eq!(
            cell.empty_slider_background_color(),
            VLC_SLIDER_LIGHT_BACKGROUND_COLOR
        );
    }

    #[test]
    fn draw_bar_inside_ltr_computes_filled_width_from_slider_center() {
        let mut cell = VLCVolumeSliderCell::new(LayoutDirection::LeftToRight);
        cell.set_knob_thickness(10.0);

        let bar_rect = NsRect::new(0.0, 4.0, 100.0, 4.0);
        let knob_rect = NsRect::new(35.0, 0.0, 10.0, 12.0);
        let plan = cell.draw_bar_inside(bar_rect, knob_rect, false);

        assert_eq!(plan.empty_track.path.rect, bar_rect);
        assert_eq!(plan.empty_track.path.x_radius, TRACK_BORDER_RADIUS);
        assert_eq!(plan.empty_track.path.y_radius, TRACK_BORDER_RADIUS);
        assert_eq!(plan.empty_track.color, VLC_SLIDER_LIGHT_BACKGROUND_COLOR);

        // slider_center = 35.0 + 10.0 / 2.0 = 40.0
        assert_eq!(plan.filled_track.path.rect, NsRect::new(0.0, 4.0, 40.0, 4.0));
        assert_eq!(plan.filled_track.color, VLC_SLIDER_FILL_COLOR);
    }

    #[test]
    fn draw_bar_inside_rtl_anchors_filled_origin_at_slider_center() {
        let mut cell = VLCVolumeSliderCell::new(LayoutDirection::RightToLeft);
        cell.set_slider_style_dark();
        cell.set_knob_thickness(12.0);

        let bar_rect = NsRect::new(10.0, 2.0, 100.0, 6.0);
        let knob_rect = NsRect::new(64.0, 0.0, 12.0, 10.0);
        let plan = cell.draw_bar_inside(bar_rect, knob_rect, true);

        assert!(cell.is_rtl());
        assert_eq!(plan.empty_track.color, VLC_SLIDER_DARK_BACKGROUND_COLOR);

        // slider_center = 64.0 + 12.0 / 2.0 = 70.0
        // width = 10.0 + 100.0 - 70.0 = 40.0; origin.x = 70.0
        assert_eq!(
            plan.filled_track.path.rect,
            NsRect::new(70.0, 2.0, 40.0, 6.0)
        );
        assert_eq!(plan.commands().len(), 2);
    }
}
