//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryHeaderCell.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryHeaderCell.m` (and `VLCLibraryHeaderCell.h`)
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// 2D point matching AppKit `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D extent matching AppKit `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle matching AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    pub fn is_empty(self) -> bool {
        self.size.width <= 0.0 || self.size.height <= 0.0
    }

    pub fn is_finite(self) -> bool {
        self.origin.x.is_finite()
            && self.origin.y.is_finite()
            && self.size.width.is_finite()
            && self.size.height.is_finite()
    }
}

/// RGBA color matching AppKit `NSColor`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl NsColor {
    /// Transparent color (`NSColor.clearColor`).
    pub const CLEAR: Self = Self {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.0,
    };

    pub const fn rgba(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// Returns `NSColor.clearColor`.
    pub const fn clear_color() -> Self {
        Self::CLEAR
    }
}

/// Compositing operation matching AppKit `NSCompositingOperation`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum NsCompositingOperation {
    /// `NSCompositingOperationClear` (`R = 0`).
    Clear,
    /// `NSCompositingOperationCopy` (`R = S`).
    Copy,
    /// `NSCompositingOperationSourceOver` (`R = S + D*(1 - Sa)`).
    #[default]
    SourceOver,
}

/// Recorded rectangle fill command emitted by `NSRectFillUsingOperation`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillOperation {
    pub rect: NsRect,
    pub color: NsColor,
    pub operation: NsCompositingOperation,
}

/// Lightweight view descriptor mirroring AppKit `NSView` passed as `controlView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsView {
    pub identifier: String,
    pub bounds: NsRect,
    pub hosts_background_visuals: bool,
}

impl NsView {
    pub fn new(identifier: impl Into<String>, bounds: NsRect) -> Self {
        Self {
            identifier: identifier.into(),
            bounds,
            hosts_background_visuals: true,
        }
    }
}

/// Pure-Rust graphics state capturing `NSColor setFill` and
/// `NSRectFillUsingOperation` invocations during header cell drawing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HeaderDrawContext {
    pub current_fill: Option<NsColor>,
    pub operations: Vec<FillOperation>,
    pub super_background_drawn: bool,
}

impl HeaderDrawContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Equivalent to `[color setFill]`.
    pub fn set_fill(&mut self, color: NsColor) {
        self.current_fill = Some(color);
    }

    /// Equivalent to `NSRectFillUsingOperation(rect, op)`.
    pub fn rect_fill_using_operation(&mut self, rect: NsRect, operation: NsCompositingOperation) {
        let color = self.current_fill.unwrap_or(NsColor::CLEAR);
        self.operations.push(FillOperation {
            rect,
            color,
            operation,
        });
    }

    /// Records whether a superclass (`NSTableHeaderCell`) default background draw ran.
    pub fn draw_super_background(&mut self, rect: NsRect) {
        self.super_background_drawn = true;
        self.rect_fill_using_operation(rect, NsCompositingOperation::SourceOver);
    }
}

/// Pure-Rust counterpart of `VLCLibraryHeaderCell : NSTableHeaderCell`.
///
/// Suppresses AppKit's default table-header cell background drawing so the
/// hosting header view can render its own glass/effect/solid background visuals.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHeaderCell {
    pub title: String,
    pub draws_super_background: bool,
}

impl VlcLibraryHeaderCell {
    pub fn new() -> Self {
        Self {
            title: String::new(),
            draws_super_background: false,
        }
    }

    pub fn with_title(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            draws_super_background: false,
        }
    }

    /// Port of `-[VLCLibraryHeaderCell drawWithFrame:(NSRect)cellFrame inView:(NSView *)controlView]`.
    ///
    /// Intentionally does not invoke superclass drawing to prevent AppKit from
    /// drawing its default background; fills `cell_frame` with `NSColor.clearColor`
    /// using `NSCompositingOperationClear`.
    pub fn draw_with_frame(
        &self,
        cell_frame: NsRect,
        _control_view: Option<&NsView>,
        ctx: &mut HeaderDrawContext,
    ) {
        let _suppress_super = !self.draws_super_background;
        ctx.set_fill(NsColor::clear_color());
        ctx.rect_fill_using_operation(cell_frame, NsCompositingOperation::Clear);
    }

    /// Validated variant of [`Self::draw_with_frame`] that rejects non-finite coordinates.
    pub fn draw_with_frame_checked(
        &self,
        cell_frame: NsRect,
        control_view: Option<&NsView>,
        ctx: &mut HeaderDrawContext,
    ) -> VlcResult<()> {
        if !cell_frame.is_finite() {
            return Err(VlcError::InvalidArg(
                "cellFrame must have finite origin and size".to_string(),
            ));
        }
        self.draw_with_frame(cell_frame, control_view, ctx);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_color_is_fully_transparent() {
        let c = NsColor::clear_color();
        assert_eq!(c, NsColor::CLEAR);
        assert_eq!(c.red, 0.0);
        assert_eq!(c.green, 0.0);
        assert_eq!(c.blue, 0.0);
        assert_eq!(c.alpha, 0.0);
    }

    #[test]
    fn draw_with_frame_clears_cell_without_calling_super() {
        let cell = VlcLibraryHeaderCell::with_title("Artist");
        let view = NsView::new("VLCLibraryHeaderView", NsRect::new(0.0, 0.0, 640.0, 28.0));
        let frame = NsRect::new(12.0, 0.0, 180.0, 28.0);
        let mut ctx = HeaderDrawContext::new();

        cell.draw_with_frame(frame, Some(&view), &mut ctx);

        assert!(!ctx.super_background_drawn);
        assert_eq!(ctx.current_fill, Some(NsColor::CLEAR));
        assert_eq!(ctx.operations.len(), 1);
        assert_eq!(
            ctx.operations[0],
            FillOperation {
                rect: frame,
                color: NsColor::CLEAR,
                operation: NsCompositingOperation::Clear,
            }
        );
    }

    #[test]
    fn draw_with_frame_works_with_nil_control_view_and_empty_rect() {
        let cell = VlcLibraryHeaderCell::new();
        let empty = NsRect::new(0.0, 0.0, 0.0, 0.0);
        assert!(empty.is_empty());

        let mut ctx = HeaderDrawContext::new();
        ctx.set_fill(NsColor::rgba(1.0, 0.0, 0.0, 1.0));
        cell.draw_with_frame(empty, None, &mut ctx);

        assert_eq!(ctx.current_fill, Some(NsColor::CLEAR));
        assert_eq!(ctx.operations.len(), 1);
        assert_eq!(ctx.operations[0].operation, NsCompositingOperation::Clear);
        assert_eq!(ctx.operations[0].color, NsColor::CLEAR);
    }

    #[test]
    fn draw_with_frame_checked_rejects_non_finite_rect() {
        let cell = VlcLibraryHeaderCell::new();
        let bad_frame = NsRect::new(f64::NAN, 0.0, 100.0, 24.0);
        let mut ctx = HeaderDrawContext::new();

        let err = cell
            .draw_with_frame_checked(bad_frame, None, &mut ctx)
            .expect_err("non-finite frame must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(ctx.operations.is_empty());
    }
}
