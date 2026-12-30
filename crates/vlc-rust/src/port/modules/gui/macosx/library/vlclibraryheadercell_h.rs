//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/gui/macosx/library/VLCLibraryHeaderCell.h`
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! In upstream macOS Cocoa/AppKit, `VLCLibraryHeaderCell` subclasses
//! `NSTableHeaderCell` within `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`
//! to suppress AppKit's default header cell background rendering so the hosting
//! header view can supply its own background visuals.

use crate::prelude::*;

/// 2D point corresponding to Cocoa's `NSPoint` (`CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions corresponding to Cocoa's `NSSize` (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle corresponding to Cocoa's `NSRect` (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const ZERO: Self = Self {
        origin: NsPoint::new(0.0, 0.0),
        size: NsSize::new(0.0, 0.0),
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    pub fn contains_point(&self, point: NsPoint) -> bool {
        !self.is_empty()
            && point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// Normalized RGBA color corresponding to Cocoa's `NSColor`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct NsColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl NsColor {
    pub const CLEAR: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    pub const fn rgba(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for NsColor {
    fn default() -> Self {
        Self::CLEAR
    }
}

/// Porter-Duff / AppKit compositing mode corresponding to `NSCompositingOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsCompositingOperation {
    #[default]
    Clear,
    Copy,
    SourceOver,
    SourceIn,
    SourceOut,
    SourceAtop,
}

/// Recorded drawing command emitted onto an `NSView` backing surface.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RectFillOp {
    pub rect: NsRect,
    pub color: NsColor,
    pub operation: NsCompositingOperation,
}

/// Minimal pure-Rust abstraction of the `NSView` (`controlView`) drawing target
/// passed into `-[NSCell drawWithFrame:inView:]`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsViewSurface {
    pub bounds: NsRect,
    pub fill_ops: Vec<RectFillOp>,
    pub default_bezel_drawn: bool,
}

impl NsViewSurface {
    pub fn new(bounds: NsRect) -> Self {
        Self {
            bounds,
            fill_ops: Vec::new(),
            default_bezel_drawn: false,
        }
    }

    /// Mirrors `NSRectFillUsingOperation(rect, op)` with the active fill color.
    pub fn fill_rect_using_operation(
        &mut self,
        rect: NsRect,
        color: NsColor,
        operation: NsCompositingOperation,
    ) {
        self.fill_ops.push(RectFillOp {
            rect,
            color,
            operation,
        });
    }
}

/// Base interface contract corresponding to AppKit's `NSTableHeaderCell`.
pub trait NsTableHeaderCell {
    fn title(&self) -> &str;
    fn set_title(&mut self, title: impl Into<String>);
    fn draws_default_background(&self) -> bool {
        true
    }
    fn draw_with_frame(&self, cell_frame: NsRect, control_view: &mut NsViewSurface);
}

/// Pure-Rust representation of `@interface VLCLibraryHeaderCell : NSTableHeaderCell`.
///
/// Upstream header declares `VLCLibraryHeaderCell` inside
/// `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` with no additional
/// properties; all customization is achieved by overriding
/// `drawWithFrame:inView:` to clear the cell frame without calling `super`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryHeaderCell {
    title: String,
    enabled: bool,
    tag: isize,
}

impl Default for VLCLibraryHeaderCell {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryHeaderCell {
    /// Creates a new enabled `VLCLibraryHeaderCell` with an empty non-null title.
    pub fn new() -> Self {
        Self {
            title: String::new(),
            enabled: true,
            tag: 0,
        }
    }

    /// Creates a `VLCLibraryHeaderCell` initialized with the given column title.
    pub fn with_title(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            tag: 0,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn tag(&self) -> isize {
        self.tag
    }

    pub fn set_tag(&mut self, tag: isize) {
        self.tag = tag;
    }

    /// Returns `true` to indicate the subclass intentionally suppresses
    /// `NSTableHeaderCell`'s default AppKit background drawing.
    pub const fn suppresses_default_background(&self) -> bool {
        true
    }

    /// Validates that a cell frame is non-empty before drawing, returning
    /// `VlcResult` for pure-Rust callers.
    pub fn try_draw_with_frame(
        &self,
        cell_frame: NsRect,
        control_view: &mut NsViewSurface,
    ) -> VlcResult<()> {
        if cell_frame.is_empty() {
            return Err(VlcError::InvalidArg(
                "cell_frame must have positive width and height".to_owned(),
            ));
        }
        self.draw_with_frame(cell_frame, control_view);
        Ok(())
    }
}

impl NsTableHeaderCell for VLCLibraryHeaderCell {
    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    fn draws_default_background(&self) -> bool {
        false
    }

    fn draw_with_frame(&self, cell_frame: NsRect, control_view: &mut NsViewSurface) {
        // Mirrors upstream `-drawWithFrame:inView:` contract: do not invoke
        // super default bezel drawing; clear `cell_frame` with `NSColor.clearColor`.
        control_view.fill_rect_using_operation(
            cell_frame,
            NsColor::CLEAR,
            NsCompositingOperation::Clear,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_cell_defaults_and_metadata() {
        let mut cell = VLCLibraryHeaderCell::new();
        assert_eq!(cell.title(), "");
        assert!(cell.is_enabled());
        assert_eq!(cell.tag(), 0);
        assert!(cell.suppresses_default_background());
        assert!(!cell.draws_default_background());

        cell.set_title("Title");
        cell.set_enabled(false);
        cell.set_tag(42);
        assert_eq!(cell.title(), "Title");
        assert!(!cell.is_enabled());
        assert_eq!(cell.tag(), 42);
    }

    #[test]
    fn draw_with_frame_clears_without_default_bezel() {
        let cell = VLCLibraryHeaderCell::with_title("Artist");
        let frame = NsRect::new(10.0, 0.0, 120.0, 28.0);
        let mut surface = NsViewSurface::new(NsRect::new(0.0, 0.0, 400.0, 28.0));

        cell.draw_with_frame(frame, &mut surface);

        assert!(!surface.default_bezel_drawn);
        assert_eq!(surface.fill_ops.len(), 1);
        assert_eq!(
            surface.fill_ops[0],
            RectFillOp {
                rect: frame,
                color: NsColor::CLEAR,
                operation: NsCompositingOperation::Clear,
            }
        );
    }

    #[test]
    fn try_draw_rejects_empty_frame_and_geometry_bounds() {
        let cell = VLCLibraryHeaderCell::with_title("Duration");
        let mut surface = NsViewSurface::new(NsRect::ZERO);

        let err = cell
            .try_draw_with_frame(NsRect::new(0.0, 0.0, 0.0, 24.0), &mut surface)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(surface.fill_ops.is_empty());

        let valid = NsRect::new(4.0, 2.0, 80.0, 20.0);
        assert!(valid.contains_point(NsPoint::new(4.0, 2.0)));
        assert!(!valid.contains_point(NsPoint::new(84.0, 2.0)));
        cell.try_draw_with_frame(valid, &mut surface).unwrap();
        assert_eq!(surface.fill_ops.len(), 1);
    }
}
