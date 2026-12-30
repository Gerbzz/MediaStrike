//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemCell.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselItemCell.m`
//!   (and companion interface `VLCLibraryHomeViewBrowseCarouselItemCell.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later
//!   VLC port tree).
//!
//! This module models the layout, color/tint resolution, icon aspect-fit compositing, text
//! attributes, focus-ring mask geometry, and drawing sequence of `VLCLibraryHomeViewBrowseCarouselItemCell`
//! without AppKit or FFI dependencies.

use crate::prelude::{VlcError, VlcResult};

/// `VLCUIUnits.borderThickness` (`1.0` pt).
pub const BORDER_THICKNESS: f64 = 1.0;
/// `VLCUIUnits.extraSmallSpacing` (`smallSpacing / 2.0 = 2.0` pt).
pub const EXTRA_SMALL_SPACING: f64 = 2.0;
/// `VLCUIUnits.smallSpacing` (`4.0` pt).
pub const SMALL_SPACING: f64 = 4.0;
/// `VLCUIUnits.mediumSpacing` (`8.0` pt).
pub const MEDIUM_SPACING: f64 = 8.0;
/// `VLCUIUnits.largeSpacing` (`16.0` pt).
pub const LARGE_SPACING: f64 = 16.0;
/// Combined horizontal/internal padding (`VLCUIUnits.mediumSpacing + VLCUIUnits.smallSpacing = 12.0` pt).
pub const CONTENT_SPACING: f64 = MEDIUM_SPACING + SMALL_SPACING;
/// `VLCUIUnits.mediumCornerRadius` (`10.0` pt).
pub const MEDIUM_CORNER_RADIUS: f64 = 10.0;
/// `VLCUIUnits.largeCornerRadius` (`12.0` pt).
pub const LARGE_CORNER_RADIUS: f64 = 12.0;
/// `VLCUIUnits.largeIconContainerSize` (`40.0` pt).
pub const LARGE_ICON_CONTAINER_SIZE: f64 = 40.0;
/// `VLCUIUnits.mediumIconSize` (`VLCUIUnits.largeSpacing + VLCUIUnits.smallSpacing = 20.0` pt).
pub const MEDIUM_ICON_SIZE: f64 = LARGE_SPACING + SMALL_SPACING;
/// `VLCUIUnits.disabledOpacity` (`0.5`).
pub const DISABLED_OPACITY: f64 = 0.5;
/// `VLCUIUnits.libraryCompactCardSize` (`200.0 x 72.0` pt).
pub const LIBRARY_COMPACT_CARD_SIZE: Size = Size {
    width: 200.0,
    height: 72.0,
};

/// Subtle icon tile background alpha (`-[NSColor VLCSubtleTintColor]`).
pub const SUBTLE_TINT_ALPHA: f64 = 0.15;
/// Highlighted icon tile background alpha (`-[NSColor VLCHighlightedTintColor]`).
pub const HIGHLIGHTED_TINT_ALPHA: f64 = 0.25;

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Creates a new `Size`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle in points (`NSRect` / `CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Creates a new `Rect` (`NSMakeRect`).
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Left edge (`NSMinX`).
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Right edge (`NSMaxX`).
    pub fn max_x(self) -> f64 {
        self.x + self.width
    }

    /// Horizontal midpoint (`NSMidX`).
    pub fn mid_x(self) -> f64 {
        self.x + self.width / 2.0
    }

    /// Bottom/top origin edge (`NSMinY`).
    pub const fn min_y(self) -> f64 {
        self.y
    }

    /// Far vertical edge (`NSMaxY`).
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }

    /// Vertical midpoint (`NSMidY`).
    pub fn mid_y(self) -> f64 {
        self.y + self.height / 2.0
    }

    /// Returns a rectangle inset by `(dx, dy)` on both sides (`NSInsetRect`).
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: (self.width - 2.0 * dx).max(0.0),
            height: (self.height - 2.0 * dy).max(0.0),
        }
    }

    /// Validates that dimensions are finite and non-negative.
    pub fn validate(self) -> VlcResult<()> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "cellFrame contains non-finite coordinates".to_string(),
            ));
        }
        if self.width < 0.0 || self.height < 0.0 {
            return Err(VlcError::InvalidArg(
                "cellFrame width and height must be non-negative".to_string(),
            ));
        }
        Ok(())
    }
}

/// Rounded rectangle geometry (`NSBezierPath` with `xRadius` / `yRadius`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedRect {
    pub rect: Rect,
    pub x_radius: f64,
    pub y_radius: f64,
}

impl RoundedRect {
    /// Creates a rounded rectangle with uniform corner radius.
    pub const fn uniform(rect: Rect, radius: f64) -> Self {
        Self {
            rect,
            x_radius: radius,
            y_radius: radius,
        }
    }
}

/// Normalized RGBA color (`NSColor`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbaColor {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl RgbaColor {
    /// Creates an RGBA color with components clamped to `[0.0, 1.0]`.
    pub fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self {
            r: r.clamp(0.0, 1.0),
            g: g.clamp(0.0, 1.0),
            b: b.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        }
    }

    /// Returns a copy of this color with a new alpha (`colorWithAlphaComponent:`).
    pub fn with_alpha(self, alpha: f64) -> Self {
        Self {
            a: alpha.clamp(0.0, 1.0),
            ..self
        }
    }

    /// Blends `self` toward `other` by `fraction` (`blendedColorWithFraction:ofColor:`).
    pub fn blended(self, fraction: f64, other: Self) -> Self {
        let t = fraction.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self::new(
            self.r * inv + other.r * t,
            self.g * inv + other.g * t,
            self.b * inv + other.b * t,
            self.a * inv + other.a * t,
        )
    }

    /// `-[NSColor VLCSubtleTintColor]`: returns `self` at `0.15` alpha.
    pub fn vlc_subtle_tint(self) -> Self {
        self.with_alpha(SUBTLE_TINT_ALPHA)
    }

    /// `-[NSColor VLCHighlightedTintColor]`: returns `self` at `0.25` alpha.
    pub fn vlc_highlighted_tint(self) -> Self {
        self.with_alpha(HIGHLIGHTED_TINT_ALPHA)
    }
}

/// System/theme color palette mirroring AppKit + `NSColor+VLCAdditions`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarouselCellPalette {
    /// `NSColor.selectedControlColor`.
    pub selected_control: RgbaColor,
    /// `NSColor.VLCLibraryCardBackgroundColor` (`controlBackgroundColor` blended 4% with `labelColor`).
    pub card_background: RgbaColor,
    /// `NSColor.VLCSubtleBorderColor`.
    pub subtle_border: RgbaColor,
    /// `NSColor.controlTextColor`.
    pub control_text: RgbaColor,
    /// `NSColor.disabledControlTextColor`.
    pub disabled_control_text: RgbaColor,
    /// `NSColor.secondaryLabelColor`.
    pub secondary_label: RgbaColor,
}

impl Default for CarouselCellPalette {
    fn default() -> Self {
        let control_bg = RgbaColor::new(1.0, 1.0, 1.0, 1.0);
        let label = RgbaColor::new(0.0, 0.0, 0.0, 0.85);
        Self {
            selected_control: RgbaColor::new(0.70, 0.84, 1.0, 1.0),
            card_background: control_bg.blended(0.04, label),
            subtle_border: RgbaColor::new(0.85, 0.85, 0.85, 1.0),
            control_text: label,
            disabled_control_text: RgbaColor::new(0.0, 0.0, 0.0, 0.25),
            secondary_label: RgbaColor::new(0.0, 0.0, 0.0, 0.55),
        }
    }
}

/// Font metrics matching AppKit `NSFont` properties used for line-height calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub point_size: f64,
    pub ascender: f64,
    /// Negative below baseline, following `NSFont.descender`.
    pub descender: f64,
    pub leading: f64,
}

impl FontMetrics {
    /// Upstream line height: `ceil(font.ascender - font.descender + font.leading)`.
    pub fn line_height(self) -> f64 {
        (self.ascender - self.descender + self.leading)
            .ceil()
            .max(0.0)
    }
}

/// Title and subtitle font metrics for the browse carousel item cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellFontMetrics {
    /// `NSFont.VLCLibrarySubsectionSubheaderFont` (15 pt medium).
    pub title: FontMetrics,
    /// `NSFont.VLCLibraryItemAnnotationFont` (Caption1 / 10 pt regular).
    pub subtitle: FontMetrics,
}

impl Default for CellFontMetrics {
    fn default() -> Self {
        Self {
            title: FontMetrics {
                point_size: 15.0,
                ascender: 14.5,
                descender: -3.5,
                leading: 0.0,
            },
            subtitle: FontMetrics {
                point_size: 10.0,
                ascender: 9.5,
                descender: -2.5,
                leading: 0.0,
            },
        }
    }
}

/// Line-breaking strategy (`NSLineBreakMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBreakMode {
    /// `NSLineBreakByTruncatingTail`.
    TruncatingTail,
}

/// Image compositing operator (`NSCompositingOperation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositingOperation {
    SourceOver,
    SourceIn,
}

/// Text attributes resolved for drawing title or subtitle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextAttributes {
    pub font: FontMetrics,
    pub foreground_color: RgbaColor,
    pub line_break_mode: LineBreakMode,
}

/// Computed layout and styling snapshot for `VLCLibraryHomeViewBrowseCarouselItemCell`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarouselItemCellLayout {
    pub card_path: RoundedRect,
    pub card_fill_color: RgbaColor,
    pub card_border_color: RgbaColor,
    pub border_thickness: f64,
    pub tile_path: RoundedRect,
    pub tile_fill_color: RgbaColor,
    pub icon_rect: Rect,
    /// Aspect-fit destination inside local `(0, 0, icon_size, icon_size)` offscreen buffer.
    pub tinted_icon_local_image_rect: Option<Rect>,
    pub icon_opacity: f64,
    pub title_rect: Rect,
    pub title_attributes: TextAttributes,
    pub subtitle_rect: Rect,
    pub subtitle_attributes: TextAttributes,
}

/// Drawing sink mirroring the AppKit draw sequence of `VLCLibraryHomeViewBrowseCarouselItemCell`.
pub trait CarouselItemCanvas {
    fn fill_rounded_rect(&mut self, rounded_rect: RoundedRect, color: RgbaColor);
    fn stroke_rounded_rect(
        &mut self,
        rounded_rect: RoundedRect,
        color: RgbaColor,
        line_width: f64,
    );
    fn draw_tinted_icon(
        &mut self,
        icon_rect: Rect,
        local_image_rect: Option<Rect>,
        tint: RgbaColor,
        operation: CompositingOperation,
        fraction: f64,
    );
    fn draw_text(&mut self, text: &str, rect: Rect, attributes: TextAttributes);
}

/// Recorded draw operation emitted by [`RecordedCanvas`].
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    FillRoundedRect {
        rounded_rect: RoundedRect,
        color: RgbaColor,
    },
    StrokeRoundedRect {
        rounded_rect: RoundedRect,
        color: RgbaColor,
        line_width: f64,
    },
    DrawTintedIcon {
        icon_rect: Rect,
        local_image_rect: Option<Rect>,
        tint: RgbaColor,
        operation: CompositingOperation,
        fraction: f64,
    },
    DrawText {
        text: String,
        rect: Rect,
        attributes: TextAttributes,
    },
}

/// Deterministic in-memory canvas capturing draw commands for inspection and tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordedCanvas {
    pub commands: Vec<DrawCommand>,
}

impl RecordedCanvas {
    /// Creates an empty recorded canvas.
    pub fn new() -> Self {
        Self::default()
    }
}

impl CarouselItemCanvas for RecordedCanvas {
    fn fill_rounded_rect(&mut self, rounded_rect: RoundedRect, color: RgbaColor) {
        self.commands.push(DrawCommand::FillRoundedRect {
            rounded_rect,
            color,
        });
    }

    fn stroke_rounded_rect(
        &mut self,
        rounded_rect: RoundedRect,
        color: RgbaColor,
        line_width: f64,
    ) {
        self.commands.push(DrawCommand::StrokeRoundedRect {
            rounded_rect,
            color,
            line_width,
        });
    }

    fn draw_tinted_icon(
        &mut self,
        icon_rect: Rect,
        local_image_rect: Option<Rect>,
        tint: RgbaColor,
        operation: CompositingOperation,
        fraction: f64,
    ) {
        self.commands.push(DrawCommand::DrawTintedIcon {
            icon_rect,
            local_image_rect,
            tint,
            operation,
            fraction,
        });
    }

    fn draw_text(&mut self, text: &str, rect: Rect, attributes: TextAttributes) {
        self.commands.push(DrawCommand::DrawText {
            text: text.to_string(),
            rect,
            attributes,
        });
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewBrowseCarouselItemCell` (`NSButtonCell` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewBrowseCarouselItemCell {
    /// Primary title (`NSButtonCell.title`).
    pub title: String,
    /// Secondary subtitle (`VLCLibraryHomeViewBrowseCarouselItemCell.subtitle`).
    pub subtitle: String,
    /// Icon tint color (`VLCLibraryHomeViewBrowseCarouselItemCell.iconTint`).
    pub icon_tint: RgbaColor,
    /// Dimensions of the source icon image (`self.image.size`), if present.
    pub image_size: Option<Size>,
    /// Highlight state (`self.isHighlighted`).
    pub highlighted: bool,
    /// Enabled state (`self.isEnabled`).
    pub enabled: bool,
    /// Resolved color palette.
    pub palette: CarouselCellPalette,
    /// Font metrics used for title & subtitle line-height calculation.
    pub font_metrics: CellFontMetrics,
}

impl Default for VlcLibraryHomeViewBrowseCarouselItemCell {
    fn default() -> Self {
        Self {
            title: String::new(),
            subtitle: String::new(),
            icon_tint: RgbaColor::new(1.0, 0.38, 0.04, 1.0),
            image_size: None,
            highlighted: false,
            enabled: true,
            palette: CarouselCellPalette::default(),
            font_metrics: CellFontMetrics::default(),
        }
    }
}

impl VlcLibraryHomeViewBrowseCarouselItemCell {
    /// Creates a new cell with title, subtitle, and icon tint.
    pub fn new(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        icon_tint: RgbaColor,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            icon_tint,
            ..Self::default()
        }
    }

    /// Port of `-(NSSize)cellSize`: returns `VLCUIUnits.libraryCompactCardSize` (`200 x 72`).
    pub const fn cell_size(&self) -> Size {
        LIBRARY_COMPACT_CARD_SIZE
    }

    /// Computes aspect-fit image bounds inside a `(0, 0, icon_size, icon_size)` offscreen surface.
    pub fn compute_tinted_icon_image_rect(image_size: Size, icon_size: f64) -> Option<Rect> {
        if !image_size.width.is_finite()
            || !image_size.height.is_finite()
            || image_size.width <= 0.0
            || image_size.height <= 0.0
            || icon_size <= 0.0
        {
            return None;
        }
        let icon_rect = Rect::new(0.0, 0.0, icon_size, icon_size);
        let scale =
            (icon_rect.width / image_size.width).min(icon_rect.height / image_size.height);
        let scaled_width = image_size.width * scale;
        let scaled_height = image_size.height * scale;
        Some(Rect::new(
            icon_rect.mid_x() - scaled_width / 2.0,
            icon_rect.mid_y() - scaled_height / 2.0,
            scaled_width,
            scaled_height,
        ))
    }

    /// Computes full card, tile, icon, and text geometry & styling for `cell_frame`.
    pub fn compute_layout(&self, cell_frame: Rect) -> VlcResult<CarouselItemCellLayout> {
        cell_frame.validate()?;

        let border_thickness = BORDER_THICKNESS;
        let content_spacing = CONTENT_SPACING;
        let card_corner_radius = LARGE_CORNER_RADIUS;

        let card_path = RoundedRect::uniform(
            cell_frame.inset(border_thickness, border_thickness),
            card_corner_radius,
        );
        let card_fill_color = if self.highlighted {
            self.palette.selected_control
        } else {
            self.palette.card_background
        };

        let tile_size = LARGE_ICON_CONTAINER_SIZE;
        let tile_rect = Rect::new(
            cell_frame.min_x() + content_spacing,
            cell_frame.mid_y() - tile_size / 2.0,
            tile_size,
            tile_size,
        );
        let tile_path = RoundedRect::uniform(tile_rect, MEDIUM_CORNER_RADIUS);
        let tile_fill_color = if self.highlighted {
            self.icon_tint.vlc_highlighted_tint()
        } else {
            self.icon_tint.vlc_subtle_tint()
        };

        let icon_size = MEDIUM_ICON_SIZE;
        let icon_rect = Rect::new(
            tile_rect.mid_x() - icon_size / 2.0,
            tile_rect.mid_y() - icon_size / 2.0,
            icon_size,
            icon_size,
        );
        let tinted_icon_local_image_rect = self
            .image_size
            .and_then(|sz| Self::compute_tinted_icon_image_rect(sz, icon_size));
        let icon_opacity = if self.enabled {
            1.0
        } else {
            DISABLED_OPACITY
        };

        let title_height = self.font_metrics.title.line_height();
        let subtitle_height = self.font_metrics.subtitle.line_height();
        let text_spacing = EXTRA_SMALL_SPACING;
        let text_height = title_height + text_spacing + subtitle_height;
        let text_y = cell_frame.mid_y() - text_height / 2.0;
        let text_x = tile_rect.max_x() + content_spacing;
        let text_width = (cell_frame.max_x() - content_spacing - text_x).max(0.0);

        let title_attributes = TextAttributes {
            font: self.font_metrics.title,
            foreground_color: if self.enabled {
                self.palette.control_text
            } else {
                self.palette.disabled_control_text
            },
            line_break_mode: LineBreakMode::TruncatingTail,
        };
        let subtitle_attributes = TextAttributes {
            font: self.font_metrics.subtitle,
            foreground_color: self.palette.secondary_label,
            line_break_mode: LineBreakMode::TruncatingTail,
        };

        Ok(CarouselItemCellLayout {
            card_path,
            card_fill_color,
            card_border_color: self.palette.subtle_border,
            border_thickness,
            tile_path,
            tile_fill_color,
            icon_rect,
            tinted_icon_local_image_rect,
            icon_opacity,
            title_rect: Rect::new(text_x, text_y, text_width, title_height),
            title_attributes,
            subtitle_rect: Rect::new(
                text_x,
                text_y + title_height + text_spacing,
                text_width,
                subtitle_height,
            ),
            subtitle_attributes,
        })
    }

    /// Port of `-(void)drawWithFrame:(NSRect)cellFrame inView:(NSView *)controlView`.
    pub fn draw_with_frame<C: CarouselItemCanvas>(
        &self,
        cell_frame: Rect,
        canvas: &mut C,
    ) -> VlcResult<()> {
        let layout = self.compute_layout(cell_frame)?;

        canvas.fill_rounded_rect(layout.card_path, layout.card_fill_color);
        canvas.stroke_rounded_rect(
            layout.card_path,
            layout.card_border_color,
            layout.border_thickness,
        );

        canvas.fill_rounded_rect(layout.tile_path, layout.tile_fill_color);

        canvas.draw_tinted_icon(
            layout.icon_rect,
            layout.tinted_icon_local_image_rect,
            self.icon_tint,
            CompositingOperation::SourceOver,
            layout.icon_opacity,
        );

        canvas.draw_text(&self.title, layout.title_rect, layout.title_attributes);
        canvas.draw_text(
            &self.subtitle,
            layout.subtitle_rect,
            layout.subtitle_attributes,
        );

        Ok(())
    }

    /// Port of `-(void)drawFocusRingMaskWithFrame:(NSRect)cellFrame inView:(NSView *)controlView`.
    pub fn draw_focus_ring_mask_with_frame<C: CarouselItemCanvas>(
        &self,
        cell_frame: Rect,
        canvas: &mut C,
    ) -> VlcResult<()> {
        cell_frame.validate()?;
        let mask_path = RoundedRect::uniform(
            cell_frame.inset(BORDER_THICKNESS, BORDER_THICKNESS),
            LARGE_CORNER_RADIUS,
        );
        canvas.fill_rounded_rect(mask_path, RgbaColor::new(0.0, 0.0, 0.0, 1.0));
        Ok(())
    }

    /// Port of `-(NSRect)focusRingMaskBoundsForFrame:(NSRect)cellFrame inView:(NSView *)controlView`.
    pub const fn focus_ring_mask_bounds_for_frame(&self, cell_frame: Rect) -> Rect {
        cell_frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_size_matches_compact_card_units() {
        let cell = VlcLibraryHomeViewBrowseCarouselItemCell::default();
        assert_eq!(cell.cell_size(), Size::new(200.0, 72.0));
        assert_eq!(CONTENT_SPACING, 12.0);
        assert_eq!(MEDIUM_ICON_SIZE, 20.0);
    }

    #[test]
    fn layout_geometry_and_highlight_tints_match_upstream() {
        let tint = RgbaColor::new(0.2, 0.6, 0.9, 1.0);
        let mut cell = VlcLibraryHomeViewBrowseCarouselItemCell::new("Music", "128 albums", tint);
        cell.image_size = Some(Size::new(40.0, 20.0));
        let frame = Rect::new(0.0, 0.0, 200.0, 72.0);

        let normal = cell.compute_layout(frame).expect("valid frame");
        assert_eq!(normal.card_path.rect, Rect::new(1.0, 1.0, 198.0, 70.0));
        assert_eq!(normal.card_path.x_radius, 12.0);
        assert_eq!(normal.tile_path.rect, Rect::new(12.0, 16.0, 40.0, 40.0));
        assert_eq!(normal.tile_path.x_radius, 10.0);
        assert_eq!(normal.icon_rect, Rect::new(22.0, 26.0, 20.0, 20.0));
        // 40x20 image scaled into 20x20 box -> 20x10 centered at (0, 5)
        assert_eq!(
            normal.tinted_icon_local_image_rect,
            Some(Rect::new(0.0, 5.0, 20.0, 10.0))
        );
        assert!((normal.tile_fill_color.a - 0.15).abs() < 1e-9);
        assert_eq!(normal.icon_opacity, 1.0);
        // textX = 52 + 12 = 64, textWidth = 200 - 12 - 64 = 124
        assert_eq!(normal.title_rect.x, 64.0);
        assert_eq!(normal.title_rect.width, 124.0);
        assert_eq!(
            normal.subtitle_rect.y,
            normal.title_rect.y + normal.title_rect.height + EXTRA_SMALL_SPACING
        );

        cell.highlighted = true;
        cell.enabled = false;
        let highlighted = cell.compute_layout(frame).expect("valid frame");
        assert_eq!(highlighted.card_fill_color, cell.palette.selected_control);
        assert!((highlighted.tile_fill_color.a - 0.25).abs() < 1e-9);
        assert_eq!(highlighted.icon_opacity, 0.5);
        assert_eq!(
            highlighted.title_attributes.foreground_color,
            cell.palette.disabled_control_text
        );
    }

    #[test]
    fn draw_and_focus_ring_emit_expected_commands() {
        let mut cell = VlcLibraryHomeViewBrowseCarouselItemCell::new(
            "Videos",
            "42 items",
            RgbaColor::new(1.0, 0.5, 0.0, 1.0),
        );
        cell.image_size = Some(Size::new(0.0, 10.0)); // degenerate image skipped cleanly
        let frame = Rect::new(10.0, 20.0, 200.0, 72.0);
        let mut canvas = RecordedCanvas::new();

        cell.draw_with_frame(frame, &mut canvas)
            .expect("draw succeeds");
        assert_eq!(canvas.commands.len(), 6);
        assert!(matches!(
            canvas.commands[2],
            DrawCommand::FillRoundedRect { .. }
        ));
        assert!(matches!(
            canvas.commands[3],
            DrawCommand::DrawTintedIcon {
                local_image_rect: None,
                operation: CompositingOperation::SourceOver,
                ..
            }
        ));

        let mut focus_canvas = RecordedCanvas::new();
        cell.draw_focus_ring_mask_with_frame(frame, &mut focus_canvas)
            .expect("focus ring mask succeeds");
        assert_eq!(focus_canvas.commands.len(), 1);
        assert_eq!(cell.focus_ring_mask_bounds_for_frame(frame), frame);
    }

    #[test]
    fn invalid_cell_frame_returns_error() {
        let cell = VlcLibraryHomeViewBrowseCarouselItemCell::default();
        let bad_frame = Rect::new(0.0, 0.0, -10.0, 72.0);
        assert!(matches!(
            cell.compute_layout(bad_frame),
            Err(VlcError::InvalidArg(_))
        ));
        let nan_frame = Rect::new(f64::NAN, 0.0, 200.0, 72.0);
        assert!(matches!(
            cell.compute_layout(nan_frame),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
