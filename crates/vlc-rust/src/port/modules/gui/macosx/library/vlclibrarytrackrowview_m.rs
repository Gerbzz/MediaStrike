//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryTrackRowView.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryTrackRowView.m` (and `VLCLibraryTrackRowView.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later)
//!
//! `VLCLibraryTrackRowView` is an `NSTableRowView` subclass used in the macOS media
//! library track list. It renders a bottom hairline separator in `drawBackgroundInRect:`
//! (accounting for flipped vs. non-flipped view coordinates and pre-10.14 color
//! fallback) and a rounded-rect selection highlight in `drawSelectionInRect:` on
//! macOS 10.14+ (respecting `emphasized` state, or delegating to `super` on older macOS).

#[allow(unused_imports)]
use crate::prelude::*;

/// `VLCUIUnits.borderThickness` (`1.0` pt) from `views/VLCUIUnits.m`.
pub const BORDER_THICKNESS: f64 = 1.0;

/// `VLCUIUnits.cornerRadius` (`4.0` pt) from `views/VLCUIUnits.m`.
pub const CORNER_RADIUS: f64 = 4.0;

/// Minimum macOS version (`10.14`) required for modern semantic `NSColor` properties
/// (`separatorColor`, `selectedContentBackgroundColor`, `unemphasizedSelectedContentBackgroundColor`).
pub const MACOS_10_14: MacOsVersion = MacOsVersion::new(10, 14, 0);

/// Semantic macOS version used to evaluate `@available(macOS 10.14, *)` checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    /// Creates a new [`MacOsVersion`].
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// Returns `true` when `self >= minimum`.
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

/// 2D point mirroring AppKit `NSPoint` / `CGPoint`.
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

/// 2D size mirroring AppKit `NSSize` / `CGSize`.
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

/// Rectangle mirroring AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Mirrors `NSMakeRect(x, y, w, h)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Mirrors `NSMinX(rect)`.
    pub const fn min_x(self) -> f64 {
        let end = self.origin.x + self.size.width;
        if self.origin.x <= end { self.origin.x } else { end }
    }

    /// Mirrors `NSMinY(rect)`.
    pub const fn min_y(self) -> f64 {
        let end = self.origin.y + self.size.height;
        if self.origin.y <= end { self.origin.y } else { end }
    }

    /// Mirrors `NSMaxX(rect)`.
    pub const fn max_x(self) -> f64 {
        let end = self.origin.x + self.size.width;
        if self.origin.x >= end { self.origin.x } else { end }
    }

    /// Mirrors `NSMaxY(rect)`.
    pub const fn max_y(self) -> f64 {
        let end = self.origin.y + self.size.height;
        if self.origin.y >= end { self.origin.y } else { end }
    }

    /// Mirrors `NSWidth(rect)`.
    pub const fn width(self) -> f64 {
        if self.size.width < 0.0 { -self.size.width } else { self.size.width }
    }

    /// Mirrors `NSHeight(rect)`.
    pub const fn height(self) -> f64 {
        if self.size.height < 0.0 { -self.size.height } else { self.size.height }
    }
}

/// AppKit compositing operation used by `NSRectFillUsingOperation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositingOperation {
    /// `NSCompositingOperationSourceOver`.
    SourceOver,
}

/// Semantic AppKit `NSColor` variants referenced by `VLCLibraryTrackRowView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RowColor {
    /// `NSColor.separatorColor` (macOS 10.14+).
    SeparatorColor,
    /// `NSColor.gridColor` (pre-macOS 10.14 fallback).
    GridColor,
    /// `NSColor.selectedContentBackgroundColor` (macOS 10.14+, `emphasized == true`).
    SelectedContentBackgroundColor,
    /// `NSColor.unemphasizedSelectedContentBackgroundColor` (macOS 10.14+, `emphasized == false`).
    UnemphasizedSelectedContentBackgroundColor,
}

/// Recorded AppKit draw operations emitted by [`VlcLibraryTrackRowView`].
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    /// `[super drawBackgroundInRect:dirtyRect]`
    SuperDrawBackground { dirty_rect: NsRect },
    /// `[super drawSelectionInRect:dirtyRect]`
    SuperDrawSelection { dirty_rect: NsRect },
    /// `NSRectFillUsingOperation(rect, compositing)` with the active fill color.
    FillRect {
        rect: NsRect,
        color: RowColor,
        compositing: CompositingOperation,
    },
    /// `[[NSBezierPath bezierPathWithRoundedRect:rect xRadius:x_radius yRadius:y_radius] fill]`
    FillRoundedRect {
        rect: NsRect,
        x_radius: f64,
        y_radius: f64,
        color: RowColor,
    },
}

/// Drawing environment and command sink modeling AppKit's graphics context during
/// `drawBackgroundInRect:` and `drawSelectionInRect:`.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawContext {
    pub os_version: MacOsVersion,
    pub active_fill_color: Option<RowColor>,
    pub commands: Vec<DrawCommand>,
}

impl Default for DrawContext {
    fn default() -> Self {
        Self::new(MACOS_10_14)
    }
}

impl DrawContext {
    /// Creates a new [`DrawContext`] for the given macOS runtime version.
    pub fn new(os_version: MacOsVersion) -> Self {
        Self {
            os_version,
            active_fill_color: None,
            commands: Vec::new(),
        }
    }

    /// Mirrors `[color setFill]`.
    pub fn set_fill(&mut self, color: RowColor) {
        self.active_fill_color = Some(color);
    }

    /// Mirrors `[super drawBackgroundInRect:dirtyRect]`.
    pub fn super_draw_background(&mut self, dirty_rect: NsRect) {
        self.commands.push(DrawCommand::SuperDrawBackground { dirty_rect });
    }

    /// Mirrors `[super drawSelectionInRect:dirtyRect]`.
    pub fn super_draw_selection(&mut self, dirty_rect: NsRect) {
        self.commands.push(DrawCommand::SuperDrawSelection { dirty_rect });
    }

    /// Mirrors `NSRectFillUsingOperation(rect, op)`.
    pub fn rect_fill_using_operation(
        &mut self,
        rect: NsRect,
        compositing: CompositingOperation,
    ) -> VlcResult<()> {
        let color = self.active_fill_color.ok_or_else(|| {
            VlcError::InvalidArg("no active fill color set before NSRectFillUsingOperation".into())
        })?;
        self.commands.push(DrawCommand::FillRect {
            rect,
            color,
            compositing,
        });
        Ok(())
    }

    /// Mirrors `[[NSBezierPath bezierPathWithRoundedRect:rect xRadius:x_radius yRadius:y_radius] fill]`.
    pub fn fill_rounded_rect(&mut self, rect: NsRect, x_radius: f64, y_radius: f64) -> VlcResult<()> {
        let color = self.active_fill_color.ok_or_else(|| {
            VlcError::InvalidArg("no active fill color set before NSBezierPath fill".into())
        })?;
        self.commands.push(DrawCommand::FillRoundedRect {
            rect,
            x_radius,
            y_radius,
            color,
        });
        Ok(())
    }
}

/// Pure-Rust port of `@implementation VLCLibraryTrackRowView : NSTableRowView`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcLibraryTrackRowView {
    /// `self.bounds`
    pub bounds: NsRect,
    /// `self.isFlipped` (`NSView` coordinate orientation)
    pub is_flipped: bool,
    /// `self.emphasized` (`NSTableRowView` active focus emphasis)
    pub emphasized: bool,
}

impl Default for VlcLibraryTrackRowView {
    fn default() -> Self {
        Self {
            bounds: NsRect::default(),
            is_flipped: true,
            emphasized: false,
        }
    }
}

impl VlcLibraryTrackRowView {
    /// Constructs a track row view with the given bounds (`is_flipped = true`, `emphasized = false`).
    pub const fn new(bounds: NsRect) -> Self {
        Self {
            bounds,
            is_flipped: true,
            emphasized: false,
        }
    }

    /// Constructs a track row view with explicit bounds, coordinate flip, and emphasis state.
    pub const fn with_state(bounds: NsRect, is_flipped: bool, emphasized: bool) -> Self {
        Self {
            bounds,
            is_flipped,
            emphasized,
        }
    }

    /// Computes the bottom hairline separator rectangle within `self.bounds`.
    ///
    /// In flipped coordinates (`y` grows downward), the bottom edge sits at
    /// `NSMaxY(bounds) - thickness`; in unflipped AppKit coordinates (`y` grows upward),
    /// the bottom edge sits at `NSMinY(bounds)`.
    pub const fn separator_rect(&self) -> NsRect {
        let thickness = BORDER_THICKNESS;
        let bottom = if self.is_flipped {
            self.bounds.max_y() - thickness
        } else {
            self.bounds.min_y()
        };
        NsRect::new(
            self.bounds.min_x(),
            bottom,
            self.bounds.width(),
            thickness,
        )
    }

    /// Resolves the separator fill color for the active macOS version.
    pub const fn separator_color_for_os(os_version: MacOsVersion) -> RowColor {
        if os_version.is_at_least(MACOS_10_14) {
            RowColor::SeparatorColor
        } else {
            RowColor::GridColor
        }
    }

    /// Resolves the selection fill color on macOS 10.14+, or `None` when pre-10.14
    /// should delegate to `[super drawSelectionInRect:]`.
    pub const fn selection_color_for_os(&self, os_version: MacOsVersion) -> Option<RowColor> {
        if os_version.is_at_least(MACOS_10_14) {
            if self.emphasized {
                Some(RowColor::SelectedContentBackgroundColor)
            } else {
                Some(RowColor::UnemphasizedSelectedContentBackgroundColor)
            }
        } else {
            None
        }
    }

    /// Port of `-[VLCLibraryTrackRowView drawBackgroundInRect:]`.
    pub fn draw_background_in_rect(&self, dirty_rect: NsRect, ctx: &mut DrawContext) -> VlcResult<()> {
        ctx.super_draw_background(dirty_rect);
        let separator_rect = self.separator_rect();
        ctx.set_fill(Self::separator_color_for_os(ctx.os_version));
        ctx.rect_fill_using_operation(separator_rect, CompositingOperation::SourceOver)
    }

    /// Port of `-[VLCLibraryTrackRowView drawSelectionInRect:]`.
    pub fn draw_selection_in_rect(&self, dirty_rect: NsRect, ctx: &mut DrawContext) -> VlcResult<()> {
        let Some(color) = self.selection_color_for_os(ctx.os_version) else {
            ctx.super_draw_selection(dirty_rect);
            return Ok(());
        };
        ctx.set_fill(color);
        let radius = CORNER_RADIUS;
        ctx.fill_rounded_rect(self.bounds, radius, radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_background_places_separator_at_bottom_for_flipped_and_unflipped_views() {
        let bounds = NsRect::new(10.0, 20.0, 320.0, 42.0);
        let dirty = NsRect::new(10.0, 20.0, 320.0, 42.0);

        let flipped = VlcLibraryTrackRowView::with_state(bounds, true, false);
        let mut ctx_flipped = DrawContext::new(MACOS_10_14);
        flipped.draw_background_in_rect(dirty, &mut ctx_flipped).unwrap();
        assert_eq!(
            ctx_flipped.commands,
            vec![
                DrawCommand::SuperDrawBackground { dirty_rect: dirty },
                DrawCommand::FillRect {
                    rect: NsRect::new(10.0, 61.0, 320.0, BORDER_THICKNESS),
                    color: RowColor::SeparatorColor,
                    compositing: CompositingOperation::SourceOver,
                },
            ]
        );

        let unflipped = VlcLibraryTrackRowView::with_state(bounds, false, false);
        let mut ctx_unflipped = DrawContext::new(MACOS_10_14);
        unflipped
            .draw_background_in_rect(dirty, &mut ctx_unflipped)
            .unwrap();
        assert_eq!(
            ctx_unflipped.commands,
            vec![
                DrawCommand::SuperDrawBackground { dirty_rect: dirty },
                DrawCommand::FillRect {
                    rect: NsRect::new(10.0, 20.0, 320.0, BORDER_THICKNESS),
                    color: RowColor::SeparatorColor,
                    compositing: CompositingOperation::SourceOver,
                },
            ]
        );
    }

    #[test]
    fn draw_background_uses_grid_color_before_macos_10_14() {
        let bounds = NsRect::new(0.0, 0.0, 200.0, 25.0);
        let row = VlcLibraryTrackRowView::with_state(bounds, true, false);
        let mut ctx = DrawContext::new(MacOsVersion::new(10, 13, 6));

        row.draw_background_in_rect(bounds, &mut ctx).unwrap();
        assert_eq!(
            ctx.commands[1],
            DrawCommand::FillRect {
                rect: NsRect::new(0.0, 24.0, 200.0, 1.0),
                color: RowColor::GridColor,
                compositing: CompositingOperation::SourceOver,
            }
        );
    }

    #[test]
    fn draw_selection_draws_rounded_rect_with_emphasis_colors_on_mojave_and_later() {
        let bounds = NsRect::new(0.0, 0.0, 400.0, 50.0);
        let dirty = NsRect::new(0.0, 0.0, 100.0, 50.0);

        let emphasized_row = VlcLibraryTrackRowView::with_state(bounds, true, true);
        let mut ctx_emph = DrawContext::new(MACOS_10_14);
        emphasized_row
            .draw_selection_in_rect(dirty, &mut ctx_emph)
            .unwrap();
        assert_eq!(
            ctx_emph.commands,
            vec![DrawCommand::FillRoundedRect {
                rect: bounds,
                x_radius: CORNER_RADIUS,
                y_radius: CORNER_RADIUS,
                color: RowColor::SelectedContentBackgroundColor,
            }]
        );

        let unemphasized_row = VlcLibraryTrackRowView::with_state(bounds, true, false);
        let mut ctx_unemph = DrawContext::new(MacOsVersion::new(15, 0, 0));
        unemphasized_row
            .draw_selection_in_rect(dirty, &mut ctx_unemph)
            .unwrap();
        assert_eq!(
            ctx_unemph.commands,
            vec![DrawCommand::FillRoundedRect {
                rect: bounds,
                x_radius: CORNER_RADIUS,
                y_radius: CORNER_RADIUS,
                color: RowColor::UnemphasizedSelectedContentBackgroundColor,
            }]
        );
    }

    #[test]
    fn draw_selection_delegates_to_super_on_pre_mojave_macos() {
        let bounds = NsRect::new(0.0, 0.0, 300.0, 40.0);
        let dirty = NsRect::new(4.0, 4.0, 292.0, 32.0);
        let row = VlcLibraryTrackRowView::with_state(bounds, true, true);
        let mut ctx = DrawContext::new(MacOsVersion::new(10, 13, 6));

        row.draw_selection_in_rect(dirty, &mut ctx).unwrap();
        assert_eq!(
            ctx.commands,
            vec![DrawCommand::SuperDrawSelection { dirty_rect: dirty }]
        );
    }
}
