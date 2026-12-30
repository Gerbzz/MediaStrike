//! Pure-Rust port of `modules/gui/macosx/views/VLCPlaybackButtonCell.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/macosx/views/VLCPlaybackButtonCell.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)

#[allow(unused_imports)]
use crate::prelude::*;

/// Default bezel inset spacing matching `VLCUIUnits.extraSmallSpacing` (`smallSpacing / 2.0` = `2.0` pt).
pub const EXTRA_SMALL_SPACING: f64 = 2.0;

/// 2D point in AppKit view coordinates (`NSPoint` / `CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    /// Creates a new point at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in AppKit view coordinates (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Creates a new size with `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Rectangle in AppKit view coordinates (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    /// Creates a new rectangle (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Returns a rectangle inset on each horizontal edge by `dx` and each vertical edge by `dy`,
    /// matching Cocoa `NSInsetRect(frame, dx, dy)`.
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            self.size.width - 2.0 * dx,
            self.size.height - 2.0 * dy,
        )
    }

    /// Returns `true` if `width <= 0.0` or `height <= 0.0` (`NSIsEmptyRect`).
    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    /// Returns `true` if the point lies within the rectangle bounds (`NSPointInRect`).
    pub fn contains_point(self, point: Point) -> bool {
        !self.is_empty()
            && point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// AppKit button bezel styles (`NSBezelStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezelStyle {
    #[default]
    Automatic,
    Push,
    FlexiblePush,
    Disclosure,
    ShadowlessSquare,
    Circular,
    TexturedSquare,
    HelpButton,
    SmallSquare,
    TexturedRounded,
    /// `NSBezelStyleRoundRect` — inset by `VLCUIUnits.extraSmallSpacing` in `VLCPlaybackButtonCell`.
    RoundRect,
    Recessed,
    RoundedDisclosure,
    Inline,
}

/// Minimal pure-Rust representation of an AppKit `NSView` passed as `controlView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControlView {
    pub identifier: String,
    pub bounds: Rect,
}

impl ControlView {
    /// Creates a `ControlView` with an identifier and bounds rectangle.
    pub fn new(identifier: impl Into<String>, bounds: Rect) -> Self {
        Self {
            identifier: identifier.into(),
            bounds,
        }
    }
}

/// Superclass `NSButtonCell` bezel drawing hook (`[super drawBezelWithFrame:frame inView:controlView]`).
pub trait BezelDrawer {
    fn draw_bezel(&mut self, frame: Rect, control_view: Option<&ControlView>);
}

/// Default recording `NSButtonCell` super-drawer for headless verification and state tracking.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecordingBezelDrawer {
    pub calls: Vec<(Rect, Option<String>)>,
}

impl RecordingBezelDrawer {
    /// Creates an empty recording bezel drawer.
    pub const fn new() -> Self {
        Self { calls: Vec::new() }
    }
}

impl BezelDrawer for RecordingBezelDrawer {
    fn draw_bezel(&mut self, frame: Rect, control_view: Option<&ControlView>) {
        self.calls
            .push((frame, control_view.map(|view| view.identifier.clone())));
    }
}

/// Pure-Rust port of `VLCPlaybackButtonCell` (`NSButtonCell` subclass).
///
/// Insets `RoundRect` button bezels by `VLCUIUnits.extraSmallSpacing` while keeping the full
/// control frame available for hit testing and click handling.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackButtonCell {
    bezel_style: BezelStyle,
    extra_small_spacing: f64,
    last_drawn_bezel_frame: Option<Rect>,
}

impl Default for VlcPlaybackButtonCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaybackButtonCell {
    /// Creates a new `VLCPlaybackButtonCell` with `BezelStyle::Automatic` and
    /// `EXTRA_SMALL_SPACING` (`2.0` pt).
    pub const fn new() -> Self {
        Self {
            bezel_style: BezelStyle::Automatic,
            extra_small_spacing: EXTRA_SMALL_SPACING,
            last_drawn_bezel_frame: None,
        }
    }

    /// Creates a `VLCPlaybackButtonCell` configured with the specified `BezelStyle`.
    pub const fn with_bezel_style(bezel_style: BezelStyle) -> Self {
        Self {
            bezel_style,
            extra_small_spacing: EXTRA_SMALL_SPACING,
            last_drawn_bezel_frame: None,
        }
    }

    /// Returns the cell's current bezel style (`self.bezelStyle`).
    pub const fn bezel_style(&self) -> BezelStyle {
        self.bezel_style
    }

    /// Updates the cell's bezel style (`self.bezelStyle = ...`).
    pub fn set_bezel_style(&mut self, bezel_style: BezelStyle) {
        self.bezel_style = bezel_style;
    }

    /// Returns the configured inset spacing (`VLCUIUnits.extraSmallSpacing`).
    pub const fn extra_small_spacing(&self) -> f64 {
        self.extra_small_spacing
    }

    /// Overrides the inset spacing (useful when UI scaling overrides `VLCUIUnits.extraSmallSpacing`).
    pub fn set_extra_small_spacing(&mut self, spacing: f64) {
        self.extra_small_spacing = spacing;
    }

    /// Returns the most recent bezel frame passed to `[super drawBezelWithFrame:inView:]`.
    pub const fn last_drawn_bezel_frame(&self) -> Option<Rect> {
        self.last_drawn_bezel_frame
    }

    /// Computes the bezel rectangle for `frame`.
    ///
    /// When `self.bezel_style == BezelStyle::RoundRect`, the bezel is inset on both axes by
    /// `extra_small_spacing` (`NSInsetRect(frame, inset, inset)`). Otherwise `frame` is returned
    /// unmodified.
    pub fn bezel_frame_for_bounds(&self, frame: Rect) -> Rect {
        if self.bezel_style == BezelStyle::RoundRect {
            let inset = self.extra_small_spacing;
            frame.inset(inset, inset)
        } else {
            frame
        }
    }

    /// Returns the interactive hit-test frame for clicks.
    ///
    /// Matches upstream intent: inset the drawn bezel while keeping the full control frame
    /// available for clicks.
    pub const fn hit_test_frame(&self, frame: Rect) -> Rect {
        frame
    }

    /// Equivalent to `-[VLCPlaybackButtonCell drawBezelWithFrame:inView:]`.
    ///
    /// Insets `frame` by `VLCUIUnits.extraSmallSpacing` if `bezel_style == BezelStyle::RoundRect`,
    /// records the drawn frame, and delegates to `super_drawer` (`[super drawBezelWithFrame:inView:]`).
    pub fn draw_bezel_with_frame(
        &mut self,
        frame: Rect,
        control_view: Option<&ControlView>,
        super_drawer: &mut dyn BezelDrawer,
    ) -> Rect {
        let adjusted = self.bezel_frame_for_bounds(frame);
        self.last_drawn_bezel_frame = Some(adjusted);
        super_drawer.draw_bezel(adjusted, control_view);
        adjusted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_rect_bezel_is_inset_while_click_frame_remains_full() {
        let mut cell = VlcPlaybackButtonCell::with_bezel_style(BezelStyle::RoundRect);
        let mut drawer = RecordingBezelDrawer::new();
        let control_frame = Rect::new(0.0, 0.0, 32.0, 24.0);
        let view = ControlView::new("playButton", control_frame);

        let drawn = cell.draw_bezel_with_frame(control_frame, Some(&view), &mut drawer);

        assert_eq!(drawn, Rect::new(2.0, 2.0, 28.0, 20.0));
        assert_eq!(cell.last_drawn_bezel_frame(), Some(drawn));
        assert_eq!(drawer.calls, vec![(drawn, Some("playButton".to_string()))]);

        // Edge points remain clickable within the un-inset control frame even though they are
        // outside the inset bezel rectangle.
        let edge_click = Point::new(0.5, 0.5);
        assert!(cell.hit_test_frame(control_frame).contains_point(edge_click));
        assert!(!drawn.contains_point(edge_click));
    }

    #[test]
    fn non_round_rect_bezel_passes_frame_through_unmodified() {
        let mut cell = VlcPlaybackButtonCell::with_bezel_style(BezelStyle::Push);
        let mut drawer = RecordingBezelDrawer::new();
        let frame = Rect::new(10.0, 20.0, 40.0, 30.0);

        let drawn = cell.draw_bezel_with_frame(frame, None, &mut drawer);

        assert_eq!(drawn, frame);
        assert_eq!(drawer.calls, vec![(frame, None)]);

        cell.set_bezel_style(BezelStyle::Circular);
        let drawn_circular = cell.draw_bezel_with_frame(frame, None, &mut drawer);
        assert_eq!(drawn_circular, frame);
    }

    #[test]
    fn custom_spacing_and_empty_inset_edge_cases() {
        let mut cell = VlcPlaybackButtonCell::new();
        cell.set_bezel_style(BezelStyle::RoundRect);
        cell.set_extra_small_spacing(3.5);

        let small_frame = Rect::new(4.0, 4.0, 6.0, 10.0);
        let adjusted = cell.bezel_frame_for_bounds(small_frame);
        assert_eq!(adjusted, Rect::new(7.5, 7.5, -1.0, 3.0));
        assert!(adjusted.is_empty());
        assert!(!adjusted.contains_point(Point::new(7.5, 8.0)));
    }
}
