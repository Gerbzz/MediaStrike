//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewActionButtonCell.m`.
//!
//! Original copyright (C) 2024 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under GPL-2.0-or-later (VLC macOS interface module; crate provenance:
//! LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Implements the layout geometry, typography, image tinting/scaling, text
//! measurement/positioning, and bezel rendering plan for the macOS home-view
//! library action button cell (`VLCLibraryHomeViewActionButtonCell`).

#[allow(unused_imports)]
use crate::prelude::*;

/// `VLCUIUnits.largeSpacing` (16 pt).
pub const LARGE_SPACING: f64 = 16.0;
/// `VLCUIUnits.mediumSpacing` (8 pt).
pub const MEDIUM_SPACING: f64 = 8.0;
/// `VLCUIUnits.smallSpacing` (4 pt).
pub const SMALL_SPACING: f64 = 4.0;
/// `VLCUIUnits.extraSmallSpacing` (`smallSpacing / 2.0` = 2 pt).
pub const EXTRA_SMALL_SPACING: f64 = SMALL_SPACING / 2.0;
/// `VLCUIUnits.compactControlPadding` (`smallSpacing + extraSmallSpacing` = 6 pt).
pub const COMPACT_CONTROL_PADDING: f64 = SMALL_SPACING + EXTRA_SMALL_SPACING;
/// `VLCUIUnits.borderThickness` (1 pt).
pub const BORDER_THICKNESS: f64 = 1.0;

/// `VLCUIUnits.smallIconSize` (`largeSpacing` = 16 pt).
pub const SMALL_ICON_SIZE: f64 = LARGE_SPACING;
/// `VLCUIUnits.mediumIconSize` (`largeSpacing + smallSpacing` = 20 pt).
pub const MEDIUM_ICON_SIZE: f64 = LARGE_SPACING + SMALL_SPACING;
/// `VLCUIUnits.largeIconSize` (26 pt).
pub const LARGE_ICON_SIZE: f64 = 26.0;

/// `VLCUIUnits.actionButtonCompactWidthThreshold` (130 pt).
pub const ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD: f64 = 130.0;
/// `VLCUIUnits.actionButtonNarrowWidthThreshold` (160 pt).
pub const ACTION_BUTTON_NARROW_WIDTH_THRESHOLD: f64 = 160.0;
/// `VLCUIUnits.actionButtonMaximumTitleLines` (2 lines).
pub const ACTION_BUTTON_MAXIMUM_TITLE_LINES: usize = 2;

/// `NSPoint` / `CGPoint` equivalent in logical points.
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

/// `NSSize` / `CGSize` equivalent in logical points.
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

/// `NSRect` / `CGRect` equivalent in logical points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// `NSZeroRect`.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// `NSMakeRect(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// `NSMinX`.
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// `NSMidX`.
    pub fn mid_x(self) -> f64 {
        self.x + self.width / 2.0
    }

    /// `NSMaxX`.
    pub fn max_x(self) -> f64 {
        self.x + self.width
    }

    /// `NSMinY`.
    pub const fn min_y(self) -> f64 {
        self.y
    }

    /// `NSMidY`.
    pub fn mid_y(self) -> f64 {
        self.y + self.height / 2.0
    }

    /// `NSMaxY`.
    pub fn max_y(self) -> f64 {
        self.y + self.height
    }

    /// `NSWidth`.
    pub const fn width(self) -> f64 {
        self.width
    }

    /// `NSHeight`.
    pub const fn height(self) -> f64 {
        self.height
    }

    /// `NSIsEmptyRect`.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// `NSInsetRect(self, dx, dy)`.
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: self.width - 2.0 * dx,
            height: self.height - 2.0 * dy,
        }
    }
}

/// `NSUserInterfaceLayoutDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// `NSTextAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlignment {
    Left,
    Right,
    Center,
}

/// `NSWritingDirection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WritingDirection {
    LeftToRight,
    RightToLeft,
}

/// `NSLineBreakMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineBreakMode {
    ByWordWrapping,
}

/// `NSCompositingOperation` subset used by `VLCLibraryHomeViewActionButtonCell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompositingOperation {
    SourceIn,
    SourceOver,
}

/// Semantic `NSColor` tokens referenced by `VLCLibraryHomeViewActionButtonCell.m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionButtonColorToken {
    VlcSubtlerAccentColor,
    DisabledControlTextColor,
    ControlTextColor,
    ControlBackgroundColor,
    VlcActionButtonBackgroundColor,
    VlcActionButtonPressedBackgroundColor,
    VlcActionButtonPressedBorderColor,
    VlcSubtleBorderColor,
}

/// Semantic `NSFont` tokens referenced by `VLCLibraryHomeViewActionButtonCell.m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionButtonFontToken {
    VlcLibrarySmallSubsectionSubheaderFont,
    VlcLibraryCompactSubsectionSubheaderFont,
    VlcLibrarySubsectionSubheaderFont,
}

impl ActionButtonFontToken {
    /// Point size matching `NSFont+VLCAdditions.m`.
    pub const fn point_size(self) -> f64 {
        match self {
            Self::VlcLibrarySmallSubsectionSubheaderFont => 12.0,
            Self::VlcLibraryCompactSubsectionSubheaderFont => 13.0,
            Self::VlcLibrarySubsectionSubheaderFont => 15.0,
        }
    }

    /// Default single-line height approximation in points.
    pub fn default_line_height(self) -> f64 {
        (self.point_size() * 1.25).ceil()
    }
}

/// `NSMutableParagraphStyle` fields configured in `drawInteriorWithFrame:inView:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParagraphStyle {
    pub alignment: TextAlignment,
    pub base_writing_direction: WritingDirection,
    pub line_break_mode: LineBreakMode,
}

/// Attributed string styling dictionary for the button title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleAttributes {
    pub font: ActionButtonFontToken,
    pub foreground_color: ActionButtonColorToken,
    pub paragraph_style: ParagraphStyle,
}

/// `NSStringDrawingOptions` flags used when measuring and drawing the title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringDrawingOptions {
    pub uses_line_fragment_origin: bool,
    pub truncates_last_visible_line: bool,
}

/// Representation of the cell's `NSImage` metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionButtonImage {
    pub size: Size,
    pub name: String,
}

impl ActionButtonImage {
    pub fn new(name: impl Into<String>, size: Size) -> Self {
        Self {
            size,
            name: name.into(),
        }
    }
}

/// Recorded offscreen tinting and drawing operations for `drawImage:withFrame:inView:`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDrawCommand {
    pub image_name: String,
    pub tint_destination_rect: Rect,
    pub tint_color: ActionButtonColorToken,
    pub tint_operation: CompositingOperation,
    pub draw_rect: Rect,
    pub from_rect: Rect,
    pub draw_operation: CompositingOperation,
    pub fraction: f64,
    pub respect_flipped: bool,
}

/// Recorded text drawing operation from `drawInteriorWithFrame:inView:`.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleDrawCommand {
    pub title: String,
    pub rect: Rect,
    pub options: StringDrawingOptions,
    pub attributes: TitleAttributes,
}

/// Combined interior drawing output from `drawInteriorWithFrame:inView:`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InteriorDrawCommands {
    pub image: Option<ImageDrawCommand>,
    pub title: Option<TitleDrawCommand>,
}

/// Recorded bezel rounded-rect path and fill/stroke operations from `drawBezelWithFrame:inView:`.
#[derive(Debug, Clone, PartialEq)]
pub struct BezelDrawCommand {
    pub rounded_rect: Rect,
    pub x_radius: f64,
    pub y_radius: f64,
    pub line_width: f64,
    pub base_fill_color: ActionButtonColorToken,
    pub overlay_fill_color: ActionButtonColorToken,
    pub stroke_color: ActionButtonColorToken,
    pub pressed: bool,
}

/// Text measurement abstraction corresponding to `NSString boundingRectWithSize:options:attributes:`.
pub trait TextMeasurer {
    fn measure_single_line_height(&self, attributes: &TitleAttributes) -> f64;

    fn bounding_rect(
        &self,
        text: &str,
        constraint: Size,
        options: StringDrawingOptions,
        attributes: &TitleAttributes,
    ) -> Rect;
}

/// Deterministic pure-Rust word-wrapping text measurer for `VLCLibraryHomeViewActionButtonCell`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultTextMeasurer;

impl TextMeasurer for DefaultTextMeasurer {
    fn measure_single_line_height(&self, attributes: &TitleAttributes) -> f64 {
        attributes.font.default_line_height()
    }

    fn bounding_rect(
        &self,
        text: &str,
        constraint: Size,
        _options: StringDrawingOptions,
        attributes: &TitleAttributes,
    ) -> Rect {
        let line_height = self.measure_single_line_height(attributes);
        if constraint.width <= 0.0 || constraint.height <= 0.0 {
            return Rect::ZERO;
        }
        if text.is_empty() {
            return Rect::new(0.0, 0.0, 0.0, line_height.min(constraint.height));
        }

        let char_advance = attributes.font.point_size() * 0.55;
        let space_advance = char_advance * 0.6;
        let mut lines: usize = 1;
        let mut line_width = 0.0_f64;
        let mut max_line_width = 0.0_f64;

        for raw_line in text.split('\n') {
            if line_width > 0.0 {
                max_line_width = max_line_width.max(line_width);
                lines += 1;
                line_width = 0.0;
            }
            for word in raw_line.split_whitespace() {
                let word_width = word.chars().count() as f64 * char_advance;
                if line_width == 0.0 {
                    if word_width <= constraint.width {
                        line_width = word_width;
                    } else {
                        let chars_per_line =
                            ((constraint.width / char_advance).floor() as usize).max(1);
                        let char_count = word.chars().count();
                        let wrapped_lines = char_count.div_ceil(chars_per_line);
                        lines += wrapped_lines.saturating_sub(1);
                        let remainder = char_count % chars_per_line;
                        line_width = if remainder == 0 {
                            chars_per_line as f64 * char_advance
                        } else {
                            remainder as f64 * char_advance
                        };
                        max_line_width = max_line_width.max(constraint.width);
                    }
                } else if line_width + space_advance + word_width <= constraint.width {
                    line_width += space_advance + word_width;
                } else {
                    max_line_width = max_line_width.max(line_width);
                    lines += 1;
                    if word_width <= constraint.width {
                        line_width = word_width;
                    } else {
                        let chars_per_line =
                            ((constraint.width / char_advance).floor() as usize).max(1);
                        let char_count = word.chars().count();
                        let wrapped_lines = char_count.div_ceil(chars_per_line);
                        lines += wrapped_lines.saturating_sub(1);
                        let remainder = char_count % chars_per_line;
                        line_width = if remainder == 0 {
                            chars_per_line as f64 * char_advance
                        } else {
                            remainder as f64 * char_advance
                        };
                        max_line_width = max_line_width.max(constraint.width);
                    }
                }
            }
            max_line_width = max_line_width.max(line_width);
        }

        let total_height = (lines as f64 * line_height).min(constraint.height);
        Rect::new(0.0, 0.0, max_line_width.min(constraint.width), total_height)
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewActionButtonCell : NSButtonCell`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewActionButtonCell {
    pub title: String,
    pub image: Option<ActionButtonImage>,
    pub enabled: bool,
    pub highlighted: bool,
    pub layout_direction: LayoutDirection,
    pub control_view_flipped: bool,
}

impl Default for VlcLibraryHomeViewActionButtonCell {
    fn default() -> Self {
        Self {
            title: String::new(),
            image: None,
            enabled: true,
            highlighted: false,
            layout_direction: LayoutDirection::LeftToRight,
            control_view_flipped: true,
        }
    }
}

impl VlcLibraryHomeViewActionButtonCell {
    pub fn new(title: impl Into<String>, image: Option<ActionButtonImage>) -> Self {
        Self {
            title: title.into(),
            image,
            ..Self::default()
        }
    }

    /// `- (CGFloat)contentPaddingForBounds:(NSRect)bounds`
    pub fn content_padding_for_bounds(&self, bounds: Rect) -> f64 {
        if bounds.width() < ACTION_BUTTON_NARROW_WIDTH_THRESHOLD {
            MEDIUM_SPACING
        } else {
            MEDIUM_SPACING + SMALL_SPACING
        }
    }

    /// `- (NSRect)imageRectForBounds:(NSRect)bounds`
    pub fn image_rect_for_bounds(&self, bounds: Rect) -> Rect {
        self.image_rect_for_bounds_flipped(bounds, self.control_view_flipped)
    }

    /// `- (NSRect)imageRectForBounds:(NSRect)bounds flipped:(BOOL)flipped`
    pub fn image_rect_for_bounds_flipped(&self, bounds: Rect, flipped: bool) -> Rect {
        if bounds.width() < ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD {
            let side = SMALL_ICON_SIZE.min((bounds.height() - MEDIUM_SPACING).max(0.0));
            let origin_y = if flipped {
                bounds.min_y() + SMALL_SPACING
            } else {
                bounds.max_y() - SMALL_SPACING - side
            };
            return Rect::new(bounds.mid_x() - side / 2.0, origin_y, side, side);
        }

        let padding = self.content_padding_for_bounds(bounds);
        let preferred_side = if bounds.width() < ACTION_BUTTON_NARROW_WIDTH_THRESHOLD {
            MEDIUM_ICON_SIZE
        } else {
            LARGE_ICON_SIZE
        };
        let side = preferred_side.min((bounds.height() - 2.0 * padding).max(0.0));
        let right_to_left = self.layout_direction == LayoutDirection::RightToLeft;
        let origin_x = if right_to_left {
            bounds.max_x() - padding - side
        } else {
            bounds.min_x() + padding
        };
        Rect::new(origin_x, bounds.mid_y() - side / 2.0, side, side)
    }

    /// `- (NSRect)titleRectForBounds:(NSRect)bounds`
    pub fn title_rect_for_bounds(&self, bounds: Rect) -> Rect {
        self.title_rect_for_bounds_flipped(bounds, self.control_view_flipped)
    }

    /// `- (NSRect)titleRectForBounds:(NSRect)bounds flipped:(BOOL)flipped`
    pub fn title_rect_for_bounds_flipped(&self, bounds: Rect, flipped: bool) -> Rect {
        if bounds.width() < ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD {
            let image_rect = self.image_rect_for_bounds_flipped(bounds, flipped);
            let origin_y = if flipped {
                image_rect.max_y() + EXTRA_SMALL_SPACING
            } else {
                bounds.min_y() + SMALL_SPACING
            };
            return Rect::new(
                bounds.min_x() + COMPACT_CONTROL_PADDING,
                origin_y,
                (bounds.width() - COMPACT_CONTROL_PADDING * 2.0).max(0.0),
                (bounds.height()
                    - image_rect.height()
                    - 2.0 * SMALL_SPACING
                    - EXTRA_SMALL_SPACING)
                    .max(0.0),
            );
        }

        let padding = self.content_padding_for_bounds(bounds);
        let gap = MEDIUM_SPACING;
        let image_rect = self.image_rect_for_bounds_flipped(bounds, flipped);
        let right_to_left = self.layout_direction == LayoutDirection::RightToLeft;
        let origin_x = if right_to_left {
            bounds.min_x() + padding
        } else {
            image_rect.max_x() + gap
        };
        let width = (bounds.width() - 2.0 * padding - image_rect.width() - gap).max(0.0);
        Rect::new(
            origin_x,
            bounds.min_y() + MEDIUM_SPACING,
            width,
            (bounds.height() - 2.0 * MEDIUM_SPACING).max(0.0),
        )
    }

    /// `- (void)drawImage:(NSImage *)image withFrame:(NSRect)frame inView:(NSView *)controlView`
    pub fn draw_image(
        &self,
        image: &ActionButtonImage,
        frame: Rect,
    ) -> Option<ImageDrawCommand> {
        if image.size.width <= 0.0 || image.size.height <= 0.0 || frame.is_empty() {
            return None;
        }

        let tint = if self.enabled {
            ActionButtonColorToken::VlcSubtlerAccentColor
        } else {
            ActionButtonColorToken::DisabledControlTextColor
        };

        let tint_destination_rect = Rect::new(0.0, 0.0, image.size.width, image.size.height);
        let scale = (frame.width() / image.size.width).min(frame.height() / image.size.height);
        let scaled_size = Size::new(image.size.width * scale, image.size.height * scale);
        let image_rect = Rect::new(
            frame.mid_x() - scaled_size.width / 2.0,
            frame.mid_y() - scaled_size.height / 2.0,
            scaled_size.width,
            scaled_size.height,
        );

        Some(ImageDrawCommand {
            image_name: image.name.clone(),
            tint_destination_rect,
            tint_color: tint,
            tint_operation: CompositingOperation::SourceIn,
            draw_rect: image_rect,
            from_rect: Rect::ZERO,
            draw_operation: CompositingOperation::SourceOver,
            fraction: 1.0,
            respect_flipped: true,
        })
    }

    /// `- (void)drawInteriorWithFrame:(NSRect)cellFrame inView:(NSView *)controlView`
    pub fn draw_interior_with_frame(
        &self,
        cell_frame: Rect,
        control_view_flipped: bool,
        text_measurer: &dyn TextMeasurer,
    ) -> InteriorDrawCommands {
        let image_frame = self.image_rect_for_bounds_flipped(cell_frame, control_view_flipped);
        let image_cmd = self
            .image
            .as_ref()
            .and_then(|img| self.draw_image(img, image_frame));

        let text_rect = self.title_rect_for_bounds_flipped(cell_frame, control_view_flipped);
        if text_rect.is_empty() {
            return InteriorDrawCommands {
                image: image_cmd,
                title: None,
            };
        }

        let compact = cell_frame.width() < ACTION_BUTTON_COMPACT_WIDTH_THRESHOLD;
        let right_to_left = self.layout_direction == LayoutDirection::RightToLeft;
        let paragraph_style = ParagraphStyle {
            alignment: if compact {
                TextAlignment::Center
            } else if right_to_left {
                TextAlignment::Right
            } else {
                TextAlignment::Left
            },
            base_writing_direction: if right_to_left {
                WritingDirection::RightToLeft
            } else {
                WritingDirection::LeftToRight
            },
            line_break_mode: LineBreakMode::ByWordWrapping,
        };

        let title_font = if cell_frame.width() < ACTION_BUTTON_NARROW_WIDTH_THRESHOLD {
            if compact {
                ActionButtonFontToken::VlcLibrarySmallSubsectionSubheaderFont
            } else {
                ActionButtonFontToken::VlcLibraryCompactSubsectionSubheaderFont
            }
        } else {
            ActionButtonFontToken::VlcLibrarySubsectionSubheaderFont
        };

        let title_color = if self.enabled {
            ActionButtonColorToken::ControlTextColor
        } else {
            ActionButtonColorToken::DisabledControlTextColor
        };

        let title_attributes = TitleAttributes {
            font: title_font,
            foreground_color: title_color,
            paragraph_style,
        };

        let options = StringDrawingOptions {
            uses_line_fragment_origin: true,
            truncates_last_visible_line: true,
        };

        let title_line_height = text_measurer
            .measure_single_line_height(&title_attributes)
            .ceil();
        let maximum_title_height =
            (title_line_height * ACTION_BUTTON_MAXIMUM_TITLE_LINES as f64).min(text_rect.height());
        let measured_title_rect = text_measurer.bounding_rect(
            &self.title,
            Size::new(text_rect.width(), maximum_title_height),
            options,
            &title_attributes,
        );
        let title_height = measured_title_rect
            .height()
            .ceil()
            .min(maximum_title_height);
        let title_min_y = text_rect.mid_y() - title_height / 2.0;
        let title_rect = Rect::new(
            text_rect.min_x(),
            title_min_y,
            text_rect.width(),
            title_height,
        );

        InteriorDrawCommands {
            image: image_cmd,
            title: Some(TitleDrawCommand {
                title: self.title.clone(),
                rect: title_rect,
                options,
                attributes: title_attributes,
            }),
        }
    }

    /// `- (void)drawBezelWithFrame:(NSRect)frame inView:(NSView *)controlView`
    pub fn draw_bezel_with_frame(&self, frame: Rect) -> BezelDrawCommand {
        let pressed = self.enabled && self.highlighted;
        let half_border = BORDER_THICKNESS / 2.0;
        let rounded_rect = frame.inset(half_border, half_border);

        BezelDrawCommand {
            rounded_rect,
            x_radius: MEDIUM_SPACING,
            y_radius: MEDIUM_SPACING,
            line_width: BORDER_THICKNESS,
            base_fill_color: ActionButtonColorToken::ControlBackgroundColor,
            overlay_fill_color: if pressed {
                ActionButtonColorToken::VlcActionButtonPressedBackgroundColor
            } else {
                ActionButtonColorToken::VlcActionButtonBackgroundColor
            },
            stroke_color: if pressed {
                ActionButtonColorToken::VlcActionButtonPressedBorderColor
            } else {
                ActionButtonColorToken::VlcSubtleBorderColor
            },
            pressed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_and_image_rect_across_width_thresholds_and_directions() {
        let mut cell = VlcLibraryHomeViewActionButtonCell::new("Open File", None);

        // Regular width (>= 160): padding = 12, preferred icon = 26.
        let regular = Rect::new(0.0, 0.0, 200.0, 56.0);
        assert_eq!(cell.content_padding_for_bounds(regular), 12.0);
        assert_eq!(
            cell.image_rect_for_bounds_flipped(regular, true),
            Rect::new(12.0, 15.0, 26.0, 26.0)
        );

        // Narrow width ([130, 160)): padding = 8, preferred icon = 20.
        let narrow = Rect::new(0.0, 0.0, 140.0, 56.0);
        assert_eq!(cell.content_padding_for_bounds(narrow), 8.0);
        assert_eq!(
            cell.image_rect_for_bounds_flipped(narrow, true),
            Rect::new(8.0, 18.0, 20.0, 20.0)
        );

        // RTL regular places icon on the trailing (right) edge.
        cell.layout_direction = LayoutDirection::RightToLeft;
        assert_eq!(
            cell.image_rect_for_bounds_flipped(regular, true),
            Rect::new(200.0 - 12.0 - 26.0, 15.0, 26.0, 26.0)
        );

        // Compact width (< 130): icon centered horizontally, top in flipped vs bottom in unflipped.
        let compact = Rect::new(10.0, 20.0, 100.0, 56.0);
        assert_eq!(
            cell.image_rect_for_bounds_flipped(compact, true),
            Rect::new(60.0 - 8.0, 24.0, 16.0, 16.0)
        );
        assert_eq!(
            cell.image_rect_for_bounds_flipped(compact, false),
            Rect::new(60.0 - 8.0, 76.0 - 4.0 - 16.0, 16.0, 16.0)
        );
    }

    #[test]
    fn title_rect_layout_and_zero_clamping() {
        let mut cell = VlcLibraryHomeViewActionButtonCell::new("Open Media", None);

        // Regular LTR: x = 12 + 26 + 8 = 46, width = 200 - 24 - 26 - 8 = 142.
        let regular = Rect::new(0.0, 0.0, 200.0, 56.0);
        assert_eq!(
            cell.title_rect_for_bounds_flipped(regular, true),
            Rect::new(46.0, 8.0, 142.0, 40.0)
        );

        // Regular RTL: x = 12, width = 142.
        cell.layout_direction = LayoutDirection::RightToLeft;
        assert_eq!(
            cell.title_rect_for_bounds_flipped(regular, true),
            Rect::new(12.0, 8.0, 142.0, 40.0)
        );

        // Compact flipped: image at y = 4..20, title starts at y = 22.
        let compact = Rect::new(0.0, 0.0, 100.0, 56.0);
        assert_eq!(
            cell.title_rect_for_bounds_flipped(compact, true),
            Rect::new(6.0, 22.0, 88.0, 30.0)
        );

        // Tiny bounds clamp dimensions to 0 instead of going negative.
        let tiny = Rect::new(0.0, 0.0, 4.0, 4.0);
        let tiny_title = cell.title_rect_for_bounds_flipped(tiny, true);
        assert_eq!(tiny_title.width(), 0.0);
        assert_eq!(tiny_title.height(), 0.0);
    }

    #[test]
    fn draw_image_aspect_fit_and_tint_states() {
        let mut cell = VlcLibraryHomeViewActionButtonCell::new(
            "Stream",
            Some(ActionButtonImage::new("play", Size::new(40.0, 20.0))),
        );
        let frame = Rect::new(10.0, 10.0, 20.0, 20.0);

        let enabled_cmd = cell
            .draw_image(cell.image.as_ref().unwrap(), frame)
            .expect("valid image and non-empty frame must emit draw command");
        assert_eq!(
            enabled_cmd.tint_color,
            ActionButtonColorToken::VlcSubtlerAccentColor
        );
        assert_eq!(enabled_cmd.tint_operation, CompositingOperation::SourceIn);
        assert_eq!(enabled_cmd.draw_operation, CompositingOperation::SourceOver);
        // Scale = min(20/40, 20/20) = 0.5 -> scaled size 20x10 centered vertically in (10,10,20,20).
        assert_eq!(enabled_cmd.draw_rect, Rect::new(10.0, 15.0, 20.0, 10.0));

        cell.enabled = false;
        let disabled_cmd = cell
            .draw_image(cell.image.as_ref().unwrap(), frame)
            .unwrap();
        assert_eq!(
            disabled_cmd.tint_color,
            ActionButtonColorToken::DisabledControlTextColor
        );

        // Empty frame or zero-sized image produces None.
        assert!(cell
            .draw_image(cell.image.as_ref().unwrap(), Rect::ZERO)
            .is_none());
        let zero_img = ActionButtonImage::new("empty", Size::new(0.0, 16.0));
        assert!(cell.draw_image(&zero_img, frame).is_none());
    }

    #[test]
    fn draw_interior_selects_fonts_alignment_and_clamps_two_lines() {
        let measurer = DefaultTextMeasurer;

        // Regular width (>= 160): SubsectionSubheaderFont, Left alignment in LTR.
        let regular_cell = VlcLibraryHomeViewActionButtonCell::new(
            "Open Disc or Network Stream",
            Some(ActionButtonImage::new("disc", Size::new(26.0, 26.0))),
        );
        let regular_cmd = regular_cell.draw_interior_with_frame(
            Rect::new(0.0, 0.0, 220.0, 56.0),
            true,
            &measurer,
        );
        let title_cmd = regular_cmd.title.expect("title command expected");
        assert_eq!(
            title_cmd.attributes.font,
            ActionButtonFontToken::VlcLibrarySubsectionSubheaderFont
        );
        assert_eq!(
            title_cmd.attributes.paragraph_style.alignment,
            TextAlignment::Left
        );
        assert_eq!(
            title_cmd.attributes.foreground_color,
            ActionButtonColorToken::ControlTextColor
        );
        let max_two_lines =
            ActionButtonFontToken::VlcLibrarySubsectionSubheaderFont.default_line_height() * 2.0;
        assert!(title_cmd.rect.height() <= max_two_lines);

        // Narrow width ([130, 160)) with RTL: CompactSubsectionSubheaderFont, Right alignment.
        let mut narrow_rtl = regular_cell.clone();
        narrow_rtl.layout_direction = LayoutDirection::RightToLeft;
        let narrow_cmd = narrow_rtl
            .draw_interior_with_frame(Rect::new(0.0, 0.0, 145.0, 56.0), true, &measurer)
            .title
            .unwrap();
        assert_eq!(
            narrow_cmd.attributes.font,
            ActionButtonFontToken::VlcLibraryCompactSubsectionSubheaderFont
        );
        assert_eq!(
            narrow_cmd.attributes.paragraph_style.alignment,
            TextAlignment::Right
        );
        assert_eq!(
            narrow_cmd.attributes.paragraph_style.base_writing_direction,
            WritingDirection::RightToLeft
        );

        // Compact width (< 130): SmallSubsectionSubheaderFont, Center alignment.
        let compact_cmd = narrow_rtl
            .draw_interior_with_frame(Rect::new(0.0, 0.0, 100.0, 56.0), true, &measurer)
            .title
            .unwrap();
        assert_eq!(
            compact_cmd.attributes.font,
            ActionButtonFontToken::VlcLibrarySmallSubsectionSubheaderFont
        );
        assert_eq!(
            compact_cmd.attributes.paragraph_style.alignment,
            TextAlignment::Center
        );
    }

    #[test]
    fn draw_bezel_pressed_and_normal_states() {
        let mut cell = VlcLibraryHomeViewActionButtonCell::new("Play", None);
        let frame = Rect::new(0.0, 0.0, 200.0, 56.0);

        let normal = cell.draw_bezel_with_frame(frame);
        assert!(!normal.pressed);
        assert_eq!(normal.rounded_rect, Rect::new(0.5, 0.5, 199.0, 55.0));
        assert_eq!(normal.x_radius, MEDIUM_SPACING);
        assert_eq!(normal.y_radius, MEDIUM_SPACING);
        assert_eq!(normal.line_width, BORDER_THICKNESS);
        assert_eq!(
            normal.base_fill_color,
            ActionButtonColorToken::ControlBackgroundColor
        );
        assert_eq!(
            normal.overlay_fill_color,
            ActionButtonColorToken::VlcActionButtonBackgroundColor
        );
        assert_eq!(
            normal.stroke_color,
            ActionButtonColorToken::VlcSubtleBorderColor
        );

        // Highlighted while enabled -> pressed.
        cell.highlighted = true;
        let pressed = cell.draw_bezel_with_frame(frame);
        assert!(pressed.pressed);
        assert_eq!(
            pressed.overlay_fill_color,
            ActionButtonColorToken::VlcActionButtonPressedBackgroundColor
        );
        assert_eq!(
            pressed.stroke_color,
            ActionButtonColorToken::VlcActionButtonPressedBorderColor
        );

        // Highlighted while disabled -> NOT pressed (`self.isEnabled && self.isHighlighted`).
        cell.enabled = false;
        let disabled_hl = cell.draw_bezel_with_frame(frame);
        assert!(!disabled_hl.pressed);
        assert_eq!(
            disabled_hl.overlay_fill_color,
            ActionButtonColorToken::VlcActionButtonBackgroundColor
        );
    }
}
