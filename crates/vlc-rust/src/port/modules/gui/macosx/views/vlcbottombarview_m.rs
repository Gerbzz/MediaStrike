//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCBottomBarView.m`
//! (and its interface declaration in `modules/gui/macosx/views/VLCBottomBarView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCBottomBarView.m`
//! - Copyright (C) 2017-2018 VLC authors and VideoLAN
//! - Authors: Marvin Scholz, Felix Paul Kühne
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Default corner radius from `VLCUIUnits.cornerRadius` (`4.0` pt).
pub const DEFAULT_CORNER_RADIUS: f64 = 4.0;

/// Default border thickness from `VLCUIUnits.borderThickness` (`1.0` pt).
pub const DEFAULT_BORDER_THICKNESS: f64 = 1.0;

/// Named asset color used by `NSColor.VLCSubtleBorderColor`.
pub const SUBTLE_BORDER_COLOR_NAME: &str = "VLCSubtleBorderColor";

/// 2D point mirroring AppKit `NSPoint` / CoreGraphics `CGPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize` / CoreGraphics `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle mirroring AppKit `NSRect` / CoreGraphics `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }
}

/// RGBA color representation for AppKit stroke/fill operations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorRgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl ColorRgba {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    /// Light-mode fallback corresponding to `NSColor.VLCLightSubtleBorderColor` (`white: 0.85, alpha: 1.0`).
    pub const LIGHT_SUBTLE_BORDER: Self = Self::new(0.85, 0.85, 0.85, 1.0);

    /// Dark-mode fallback corresponding to `NSColor.VLCDarkSubtleBorderColor` (`white: 0.3, alpha: 1.0`).
    pub const DARK_SUBTLE_BORDER: Self = Self::new(0.3, 0.3, 0.3, 1.0);
}

/// Color specification matching either a named catalog color or an explicit RGBA value.
#[derive(Debug, Clone, PartialEq)]
pub enum ColorSpec {
    Named(&'static str),
    Rgba(ColorRgba),
}

impl Default for ColorSpec {
    fn default() -> Self {
        Self::Named(SUBTLE_BORDER_COLOR_NAME)
    }
}

/// CoreAnimation backing-layer properties touched in `-[VLCBottomBarView commonInit]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayerState {
    pub masks_to_bounds: bool,
}

/// Rounded-rectangle bezier stroke emitted by `-[VLCBottomBarView drawRect:]`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedRectStrokeCommand {
    pub rect: Rect,
    pub x_radius: f64,
    pub y_radius: f64,
    pub line_width: f64,
    pub stroke_color: ColorSpec,
}

/// Pure-Rust representation of `VLCBottomBarView : NSView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcBottomBarView {
    pub frame: Rect,
    pub wants_layer: bool,
    pub needs_display: bool,
    pub draw_border: bool,
    pub layer: LayerState,
    pub corner_radius: f64,
    pub border_thickness: f64,
    pub border_color: ColorSpec,
}

impl Default for VlcBottomBarView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcBottomBarView {
    /// Mirrors `-[VLCBottomBarView init]`.
    pub fn new() -> Self {
        let mut view = Self::uninitialized_with_frame(Rect::ZERO);
        view.common_init();
        view
    }

    /// Mirrors `-[VLCBottomBarView initWithFrame:]`.
    pub fn with_frame(frame_rect: Rect) -> Self {
        let mut view = Self::uninitialized_with_frame(frame_rect);
        view.common_init();
        view
    }

    /// Mirrors `-[VLCBottomBarView initWithCoder:]` using a decoded frame rectangle.
    pub fn with_coder(decoded_frame: Rect) -> Self {
        let mut view = Self::uninitialized_with_frame(decoded_frame);
        view.common_init();
        view
    }

    fn uninitialized_with_frame(frame: Rect) -> Self {
        Self {
            frame,
            wants_layer: false,
            needs_display: false,
            draw_border: false,
            layer: LayerState::default(),
            corner_radius: DEFAULT_CORNER_RADIUS,
            border_thickness: DEFAULT_BORDER_THICKNESS,
            border_color: ColorSpec::Named(SUBTLE_BORDER_COLOR_NAME),
        }
    }

    /// Mirrors `-[VLCBottomBarView commonInit]`.
    pub fn common_init(&mut self) {
        self.wants_layer = true;
        self.needs_display = true;
        self.draw_border = true;
        self.layer.masks_to_bounds = true;
    }

    /// Returns whether the rounded border should be drawn during `draw_rect`.
    pub fn draw_border(&self) -> bool {
        self.draw_border
    }

    /// Updates `drawBorder` and marks the view as needing display when changed.
    pub fn set_draw_border(&mut self, draw_border: bool) {
        if self.draw_border != draw_border {
            self.draw_border = draw_border;
            self.needs_display = true;
        }
    }

    /// Updates the view frame rectangle.
    pub fn set_frame(&mut self, frame: Rect) {
        self.frame = frame;
    }

    /// Mirrors `-[VLCBottomBarView drawRect:]`.
    ///
    /// Upstream notes:
    /// - Calls `[super drawRect:dirtyRect]` (no-op at this abstraction level).
    /// - Returns early when `!self.drawBorder`.
    /// - Constructs an `NSBezierPath` rounded rect over `self.frame` with
    ///   `cornerRadius = VLCUIUnits.cornerRadius`, strokes it with
    ///   `NSColor.VLCSubtleBorderColor` and `lineWidth = VLCUIUnits.borderThickness`.
    pub fn draw_rect(&self, _dirty_rect: Rect) -> Option<RoundedRectStrokeCommand> {
        if !self.draw_border {
            return None;
        }

        Some(RoundedRectStrokeCommand {
            rect: self.frame,
            x_radius: self.corner_radius,
            y_radius: self.corner_radius,
            line_width: self.border_thickness,
            stroke_color: self.border_color.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializers_apply_common_init_defaults() {
        let frame = Rect::new(10.0, 20.0, 480.0, 48.0);

        let v_default = VlcBottomBarView::new();
        let v_frame = VlcBottomBarView::with_frame(frame);
        let v_coder = VlcBottomBarView::with_coder(frame);

        for view in [&v_default, &v_frame, &v_coder] {
            assert!(view.wants_layer);
            assert!(view.needs_display);
            assert!(view.draw_border);
            assert!(view.layer.masks_to_bounds);
            assert_eq!(view.corner_radius, DEFAULT_CORNER_RADIUS);
            assert_eq!(view.border_thickness, DEFAULT_BORDER_THICKNESS);
            assert_eq!(view.border_color, ColorSpec::Named(SUBTLE_BORDER_COLOR_NAME));
        }

        assert_eq!(v_default.frame, Rect::ZERO);
        assert_eq!(v_frame.frame, frame);
        assert_eq!(v_coder.frame, frame);
    }

    #[test]
    fn draw_rect_emits_rounded_border_using_self_frame() {
        let frame = Rect::new(0.0, 0.0, 640.0, 48.0);
        let dirty = Rect::new(10.0, 0.0, 100.0, 48.0);
        let view = VlcBottomBarView::with_frame(frame);

        let cmd = view
            .draw_rect(dirty)
            .expect("border stroke should be emitted when draw_border is true");

        assert_eq!(cmd.rect, frame);
        assert_eq!(cmd.x_radius, 4.0);
        assert_eq!(cmd.y_radius, 4.0);
        assert_eq!(cmd.line_width, 1.0);
        assert_eq!(cmd.stroke_color, ColorSpec::Named("VLCSubtleBorderColor"));
    }

    #[test]
    fn draw_rect_returns_none_when_draw_border_disabled() {
        let mut view = VlcBottomBarView::with_frame(Rect::new(0.0, 0.0, 320.0, 48.0));
        view.needs_display = false;
        view.set_draw_border(false);

        assert!(!view.draw_border());
        assert!(view.needs_display);
        assert!(view.draw_rect(view.frame).is_none());
    }

    #[test]
    fn rect_is_empty_handles_zero_and_positive_dimensions() {
        assert!(Rect::ZERO.is_empty());
        assert!(Rect::new(0.0, 0.0, 100.0, 0.0).is_empty());
        assert!(!Rect::new(0.0, 0.0, 100.0, 48.0).is_empty());
        assert_eq!(ColorRgba::LIGHT_SUBTLE_BORDER.r, 0.85);
        assert_eq!(ColorRgba::DARK_SUBTLE_BORDER.r, 0.3);
    }
}
