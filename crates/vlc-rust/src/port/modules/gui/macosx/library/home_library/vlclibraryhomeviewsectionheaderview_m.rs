//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewSectionHeaderView.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

#[allow(unused_imports)]
use crate::prelude::*;

/// Highlighted alpha opacity applied to `VLCLibraryHomeViewSectionHeaderButtonCell`'s control view.
pub const HIGHLIGHTED_ALPHA_VALUE: f64 = 0.5;
/// Default (unhighlighted) alpha opacity applied to `VLCLibraryHomeViewSectionHeaderButtonCell`'s control view.
pub const NORMAL_ALPHA_VALUE: f64 = 1.0;

/// Spacing constant matching `VLCUIUnits.largeSpacing` (16 pt).
pub const LARGE_SPACING: f64 = 16.0;

/// Section header font size matching `NSFont.VLClibrarySectionHeaderFont` (20 pt bold).
pub const SECTION_HEADER_FONT_SIZE: f64 = 20.0;
/// Subsection subheader font size matching `NSFont.VLCLibrarySubsectionSubheaderFont` (15 pt medium).
pub const SUBSECTION_SUBHEADER_FONT_SIZE: f64 = 15.0;

/// Accessibility / tooltip format string template (`_NS("Open %@ in the library")`).
pub const OPEN_IN_LIBRARY_LABEL_PREFIX: &str = "Open ";
pub const OPEN_IN_LIBRARY_LABEL_SUFFIX: &str = " in the library";

/// System SF Symbol name used on macOS 11.0+ for the navigable chevron.
pub const CHEVRON_SYSTEM_SYMBOL_NAME: &str = "chevron.forward";
/// Fallback AppKit template image name for LTR layouts.
pub const IMAGE_NAME_GO_RIGHT_TEMPLATE: &str = "NSGoRightTemplate";
/// Fallback AppKit template image name for RTL layouts.
pub const IMAGE_NAME_GO_LEFT_TEMPLATE: &str = "NSGoLeftTemplate";

/// Rectangular frame (`NSRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Font weight classification (`NSFontWeight`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontWeight {
    Medium,
    Bold,
}

/// Font descriptor mirroring `NSFont (VLCAdditions)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSpec {
    pub size: f64,
    pub weight: FontWeight,
}

impl FontSpec {
    /// `NSFont.VLClibrarySectionHeaderFont`
    pub const fn library_section_header() -> Self {
        Self {
            size: SECTION_HEADER_FONT_SIZE,
            weight: FontWeight::Bold,
        }
    }

    /// `NSFont.VLCLibrarySubsectionSubheaderFont`
    pub const fn library_subsection_subheader() -> Self {
        Self {
            size: SUBSECTION_SUBHEADER_FONT_SIZE,
            weight: FontWeight::Medium,
        }
    }
}

/// Semantic AppKit label colors (`NSColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorToken {
    LabelColor,
    SecondaryLabelColor,
}

/// Text alignment (`NSTextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Natural,
}

/// Line break truncation mode (`NSLineBreakMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineBreakMode {
    #[default]
    ByWordWrapping,
    ByTruncatingTail,
}

/// Button push behavior (`NSButtonType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonType {
    #[default]
    MomentaryLight,
    MomentaryPushIn,
}

/// Image placement relative to title (`NSCellImagePosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImagePosition {
    #[default]
    NoImage,
    ImageTrailing,
}

/// Image scaling mode (`NSImageScaling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImageScaling {
    #[default]
    ProportionallyDown,
}

/// Layout direction (`NSUserInterfaceLayoutDirection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Auto Layout axis (`NSLayoutConstraintOrientation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Auto Layout priority (`NSLayoutPriority`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct LayoutPriority(pub f32);

impl LayoutPriority {
    pub const DEFAULT_LOW: Self = Self(250.0);
    pub const DEFAULT_HIGH: Self = Self(750.0);
    pub const REQUIRED: Self = Self(1000.0);
}

/// Chevron image resolution (`NSImage`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SectionChevronImage {
    SystemSymbol(String),
    NamedTemplate(String),
}

impl SectionChevronImage {
    /// Resolves the trailing chevron icon matching `setupView` macOS 11+ / RTL fallback logic.
    pub fn resolve(supports_system_symbols: bool, layout_direction: LayoutDirection) -> Self {
        if supports_system_symbols {
            Self::SystemSymbol(CHEVRON_SYSTEM_SYMBOL_NAME.to_string())
        } else {
            let name = match layout_direction {
                LayoutDirection::RightToLeft => IMAGE_NAME_GO_LEFT_TEMPLATE,
                LayoutDirection::LeftToRight => IMAGE_NAME_GO_RIGHT_TEMPLATE,
            };
            Self::NamedTemplate(name.to_string())
        }
    }
}

/// Layout anchors on the header view and its child views.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViewId {
    SelfView,
    LibraryButton,
    TitleField,
    CountField,
}

/// Anchor kinds used in `NSLayoutConstraint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnchorKind {
    Leading,
    Trailing,
    Top,
    Bottom,
    FirstBaseline,
    CenterY,
}

/// Constraint relation (`NSLayoutRelation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConstraintRelation {
    Equal,
    LessThanOrEqual,
    GreaterThanOrEqual,
}

/// Representation of an activated Auto Layout constraint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutConstraint {
    pub first_view: ViewId,
    pub first_anchor: AnchorKind,
    pub relation: ConstraintRelation,
    pub second_view: ViewId,
    pub second_anchor: AnchorKind,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraint {
    const fn new(
        first_view: ViewId,
        first_anchor: AnchorKind,
        relation: ConstraintRelation,
        second_view: ViewId,
        second_anchor: AnchorKind,
        constant: f64,
    ) -> Self {
        Self {
            first_view,
            first_anchor,
            relation,
            second_view,
            second_anchor,
            constant,
            active: true,
        }
    }
}

/// Port of `VLCLibraryHomeViewSectionHeaderButtonCell` (`NSButtonCell` subclass).
///
/// Updates the owning control view's alpha value when highlighted.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderButtonCell {
    pub title: String,
    pub highlighted: bool,
    pub control_alpha_value: f64,
}

impl Default for VlcLibraryHomeViewSectionHeaderButtonCell {
    fn default() -> Self {
        Self::init_text_cell("")
    }
}

impl VlcLibraryHomeViewSectionHeaderButtonCell {
    /// Port of `-[VLCLibraryHomeViewSectionHeaderButtonCell initTextCell:]`.
    pub fn init_text_cell(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            highlighted: false,
            control_alpha_value: NORMAL_ALPHA_VALUE,
        }
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderButtonCell setHighlighted:]`.
    pub fn set_highlighted(&mut self, highlighted: bool) {
        self.highlighted = highlighted;
        self.control_alpha_value = if highlighted {
            HIGHLIGHTED_ALPHA_VALUE
        } else {
            NORMAL_ALPHA_VALUE
        };
    }
}

/// State model of an `NSTextField` label configured by `labelWithFont:textColor:`.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelField {
    pub string_value: String,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub font: FontSpec,
    pub text_color: ColorToken,
    pub maximum_number_of_lines: usize,
    pub line_break_mode: LineBreakMode,
    pub horizontal_compression_resistance: LayoutPriority,
    pub hidden: bool,
}

impl LabelField {
    /// Port of `-[VLCLibraryHomeViewSectionHeaderView labelWithFont:textColor:]`.
    pub fn with_font_and_color(font: FontSpec, text_color: ColorToken) -> Self {
        Self {
            string_value: String::new(),
            translates_autoresizing_mask_into_constraints: false,
            font,
            text_color,
            maximum_number_of_lines: 1,
            line_break_mode: LineBreakMode::ByTruncatingTail,
            horizontal_compression_resistance: LayoutPriority::DEFAULT_LOW,
            hidden: false,
        }
    }
}

/// State model of `libraryButton` (`NSButton`) inside `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionHeaderButton {
    pub title: String,
    pub cell: VlcLibraryHomeViewSectionHeaderButtonCell,
    pub button_type: ButtonType,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub bordered: bool,
    pub content_tint_color: Option<ColorToken>,
    pub font: FontSpec,
    pub alignment: TextAlignment,
    pub line_break_mode: LineBreakMode,
    pub image_position: ImagePosition,
    pub image_scaling: ImageScaling,
    pub image: Option<SectionChevronImage>,
    pub horizontal_content_hugging: LayoutPriority,
    pub horizontal_compression_resistance: LayoutPriority,
    pub hidden: bool,
    pub enabled: bool,
    pub accessibility_label: String,
    pub tool_tip: String,
}

impl SectionHeaderButton {
    /// Mirrors button initialization in `setupView`.
    pub fn new(chevron: SectionChevronImage) -> Self {
        Self {
            title: String::new(),
            cell: VlcLibraryHomeViewSectionHeaderButtonCell::init_text_cell(""),
            button_type: ButtonType::MomentaryPushIn,
            translates_autoresizing_mask_into_constraints: false,
            bordered: false,
            content_tint_color: Some(ColorToken::LabelColor),
            font: FontSpec::library_section_header(),
            alignment: TextAlignment::Natural,
            line_break_mode: LineBreakMode::ByTruncatingTail,
            image_position: ImagePosition::ImageTrailing,
            image_scaling: ImageScaling::ProportionallyDown,
            image: Some(chevron),
            horizontal_content_hugging: LayoutPriority::DEFAULT_HIGH,
            horizontal_compression_resistance: LayoutPriority::DEFAULT_LOW,
            hidden: false,
            enabled: true,
            accessibility_label: String::new(),
            tool_tip: String::new(),
        }
    }

    /// Forwards highlight state to the button cell and updates control alpha.
    pub fn set_highlighted(&mut self, highlighted: bool) {
        self.cell.set_highlighted(highlighted);
    }

    /// Current control view alpha driven by the button cell's highlight state.
    pub fn alpha_value(&self) -> f64 {
        self.cell.control_alpha_value
    }
}

/// Port of `VLCLibraryHomeViewSectionHeaderView` (`NSView` subclass).
///
/// Displays a section heading (either a clickable navigable button with trailing
/// chevron or a plain text label when `navigable` is `false`) alongside a
/// right-aligned item count label.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub frame: Rect,
    pub layout_direction: LayoutDirection,
    title: String,
    item_count: usize,
    navigable: bool,
    library_button: SectionHeaderButton,
    count_field: LabelField,
    title_field: LabelField,
    subviews: Vec<ViewId>,
    constraints: Vec<LayoutConstraint>,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self::init_with_coder()
    }
}

impl VlcLibraryHomeViewSectionHeaderView {
    /// Port of `-[VLCLibraryHomeViewSectionHeaderView initWithFrame:]`.
    pub fn init_with_frame(frame_rect: Rect) -> Self {
        Self::init_with_frame_and_env(frame_rect, true, LayoutDirection::LeftToRight)
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView initWithCoder:]`.
    pub fn init_with_coder() -> Self {
        Self::init_with_frame(Rect::default())
    }

    /// Initializes the header view with explicit environment flags (macOS 11+ symbol
    /// availability and RTL layout direction) for deterministic testing and rendering.
    pub fn init_with_frame_and_env(
        frame_rect: Rect,
        supports_system_symbols: bool,
        layout_direction: LayoutDirection,
    ) -> Self {
        let mut view = Self::construct_unconfigured(frame_rect, layout_direction);
        view.setup_view(supports_system_symbols);
        view
    }

    fn construct_unconfigured(frame_rect: Rect, layout_direction: LayoutDirection) -> Self {
        let count_field = LabelField::with_font_and_color(
            FontSpec::library_subsection_subheader(),
            ColorToken::SecondaryLabelColor,
        );
        let title_field = LabelField::with_font_and_color(
            FontSpec::library_section_header(),
            ColorToken::LabelColor,
        );
        let chevron = SectionChevronImage::resolve(true, layout_direction);
        let library_button = SectionHeaderButton::new(chevron);

        Self {
            frame: frame_rect,
            layout_direction,
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button,
            count_field,
            title_field,
            subviews: Vec::new(),
            constraints: Vec::new(),
        }
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView setupView]`.
    fn setup_view(&mut self, supports_system_symbols: bool) {
        self.count_field = self.label_with_font(
            FontSpec::library_subsection_subheader(),
            ColorToken::SecondaryLabelColor,
        );
        self.title_field = self.label_with_font(
            FontSpec::library_section_header(),
            ColorToken::LabelColor,
        );

        let chevron = SectionChevronImage::resolve(supports_system_symbols, self.layout_direction);
        self.library_button = SectionHeaderButton::new(chevron);
        self.count_field.horizontal_compression_resistance = LayoutPriority::REQUIRED;

        self.subviews = vec![
            ViewId::LibraryButton,
            ViewId::TitleField,
            ViewId::CountField,
        ];

        self.constraints = vec![
            LayoutConstraint::new(
                ViewId::LibraryButton,
                AnchorKind::Leading,
                ConstraintRelation::Equal,
                ViewId::SelfView,
                AnchorKind::Leading,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::LibraryButton,
                AnchorKind::Trailing,
                ConstraintRelation::LessThanOrEqual,
                ViewId::CountField,
                AnchorKind::Leading,
                -LARGE_SPACING,
            ),
            LayoutConstraint::new(
                ViewId::LibraryButton,
                AnchorKind::Top,
                ConstraintRelation::Equal,
                ViewId::SelfView,
                AnchorKind::Top,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::LibraryButton,
                AnchorKind::Bottom,
                ConstraintRelation::Equal,
                ViewId::SelfView,
                AnchorKind::Bottom,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::TitleField,
                AnchorKind::Leading,
                ConstraintRelation::Equal,
                ViewId::SelfView,
                AnchorKind::Leading,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::TitleField,
                AnchorKind::Trailing,
                ConstraintRelation::LessThanOrEqual,
                ViewId::CountField,
                AnchorKind::Leading,
                -LARGE_SPACING,
            ),
            LayoutConstraint::new(
                ViewId::TitleField,
                AnchorKind::FirstBaseline,
                ConstraintRelation::Equal,
                ViewId::LibraryButton,
                AnchorKind::FirstBaseline,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::TitleField,
                AnchorKind::Top,
                ConstraintRelation::GreaterThanOrEqual,
                ViewId::SelfView,
                AnchorKind::Top,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::TitleField,
                AnchorKind::Bottom,
                ConstraintRelation::LessThanOrEqual,
                ViewId::SelfView,
                AnchorKind::Bottom,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::CountField,
                AnchorKind::Trailing,
                ConstraintRelation::Equal,
                ViewId::SelfView,
                AnchorKind::Trailing,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::CountField,
                AnchorKind::CenterY,
                ConstraintRelation::Equal,
                ViewId::LibraryButton,
                AnchorKind::CenterY,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::CountField,
                AnchorKind::Top,
                ConstraintRelation::GreaterThanOrEqual,
                ViewId::SelfView,
                AnchorKind::Top,
                0.0,
            ),
            LayoutConstraint::new(
                ViewId::CountField,
                AnchorKind::Bottom,
                ConstraintRelation::LessThanOrEqual,
                ViewId::SelfView,
                AnchorKind::Bottom,
                0.0,
            ),
        ];

        self.set_navigable(true);
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView labelWithFont:textColor:]`.
    pub fn label_with_font(&self, font: FontSpec, text_color: ColorToken) -> LabelField {
        LabelField::with_font_and_color(font, text_color)
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView setNavigable:]`.
    pub fn set_navigable(&mut self, navigable: bool) {
        self.navigable = navigable;
        self.library_button.hidden = !navigable;
        self.library_button.enabled = navigable;
        self.title_field.hidden = navigable;
    }

    /// Returns whether this section header is navigable (displays `libraryButton` vs `titleField`).
    pub fn navigable(&self) -> bool {
        self.navigable
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView setTitle:]`.
    pub fn set_title(&mut self, title: impl AsRef<str>) {
        let title_str = title.as_ref().to_string();
        let accessibility_label = format!(
            "{OPEN_IN_LIBRARY_LABEL_PREFIX}{title_str}{OPEN_IN_LIBRARY_LABEL_SUFFIX}"
        );
        self.title = title_str.clone();
        self.title_field.string_value = title_str.clone();
        self.library_button.title = title_str;
        self.library_button.accessibility_label = accessibility_label.clone();
        self.library_button.tool_tip = accessibility_label;
    }

    /// Current section title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Port of `-[VLCLibraryHomeViewSectionHeaderView setItemCount:]`.
    ///
    /// Mirrors `_NPS("%lu item", "%lu items", (unsigned long)itemCount)`.
    pub fn set_item_count(&mut self, item_count: usize) {
        self.item_count = item_count;
        self.count_field.string_value = format_item_count(item_count);
    }

    /// Current section item count.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Read-only accessor for `libraryButton`.
    pub fn library_button(&self) -> &SectionHeaderButton {
        &self.library_button
    }

    /// Mutable accessor for `libraryButton` (e.g. for highlight/interaction updates).
    pub fn library_button_mut(&mut self) -> &mut SectionHeaderButton {
        &mut self.library_button
    }

    /// Read-only accessor for `titleField`.
    pub fn title_field(&self) -> &LabelField {
        &self.title_field
    }

    /// Read-only accessor for `countField`.
    pub fn count_field(&self) -> &LabelField {
        &self.count_field
    }

    /// Subviews registered during `setupView` in insertion order.
    pub fn subviews(&self) -> &[ViewId] {
        &self.subviews
    }

    /// Auto Layout constraints activated during `setupView`.
    pub fn constraints(&self) -> &[LayoutConstraint] {
        &self.constraints
    }
}

/// Formats pluralized item count string (`_NPS("%lu item", "%lu items", itemCount)`).
pub fn format_item_count(item_count: usize) -> String {
    if item_count == 1 {
        "1 item".to_string()
    } else {
        format!("{item_count} items")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_cell_highlight_updates_alpha() {
        let mut cell = VlcLibraryHomeViewSectionHeaderButtonCell::init_text_cell("Videos");
        assert!(!cell.highlighted);
        assert_eq!(cell.control_alpha_value, NORMAL_ALPHA_VALUE);

        cell.set_highlighted(true);
        assert!(cell.highlighted);
        assert_eq!(cell.control_alpha_value, HIGHLIGHTED_ALPHA_VALUE);

        cell.set_highlighted(false);
        assert!(!cell.highlighted);
        assert_eq!(cell.control_alpha_value, NORMAL_ALPHA_VALUE);
    }

    #[test]
    fn setup_view_defaults_and_constraints() {
        let header = VlcLibraryHomeViewSectionHeaderView::init_with_frame(Rect::new(0.0, 0.0, 400.0, 32.0));
        assert!(header.navigable());
        assert!(!header.library_button().hidden);
        assert!(header.library_button().enabled);
        assert!(header.title_field().hidden);
        assert_eq!(header.subviews(), &[ViewId::LibraryButton, ViewId::TitleField, ViewId::CountField]);
        assert_eq!(header.constraints().len(), 13);
        assert_eq!(
            header.count_field().horizontal_compression_resistance,
            LayoutPriority::REQUIRED
        );
        assert_eq!(
            header.library_button().image,
            Some(SectionChevronImage::SystemSymbol(CHEVRON_SYSTEM_SYMBOL_NAME.to_string()))
        );
    }

    #[test]
    fn navigable_toggles_button_and_plain_title_visibility() {
        let mut header = VlcLibraryHomeViewSectionHeaderView::init_with_coder();
        header.set_navigable(false);

        assert!(!header.navigable());
        assert!(header.library_button().hidden);
        assert!(!header.library_button().enabled);
        assert!(!header.title_field().hidden);

        header.set_navigable(true);
        assert!(header.navigable());
        assert!(!header.library_button().hidden);
        assert!(header.library_button().enabled);
        assert!(header.title_field().hidden);
    }

    #[test]
    fn title_and_item_count_formatting() {
        let mut header = VlcLibraryHomeViewSectionHeaderView::init_with_coder();
        header.set_title("Recent Videos");
        assert_eq!(header.title(), "Recent Videos");
        assert_eq!(header.title_field().string_value, "Recent Videos");
        assert_eq!(header.library_button().title, "Recent Videos");
        assert_eq!(
            header.library_button().accessibility_label,
            "Open Recent Videos in the library"
        );
        assert_eq!(
            header.library_button().tool_tip,
            "Open Recent Videos in the library"
        );

        header.set_item_count(0);
        assert_eq!(header.count_field().string_value, "0 items");
        header.set_item_count(1);
        assert_eq!(header.count_field().string_value, "1 item");
        header.set_item_count(42);
        assert_eq!(header.count_field().string_value, "42 items");
    }

    #[test]
    fn chevron_fallback_respects_layout_direction() {
        let ltr = VlcLibraryHomeViewSectionHeaderView::init_with_frame_and_env(
            Rect::default(),
            false,
            LayoutDirection::LeftToRight,
        );
        assert_eq!(
            ltr.library_button().image,
            Some(SectionChevronImage::NamedTemplate(IMAGE_NAME_GO_RIGHT_TEMPLATE.to_string()))
        );

        let rtl = VlcLibraryHomeViewSectionHeaderView::init_with_frame_and_env(
            Rect::default(),
            false,
            LayoutDirection::RightToLeft,
        );
        assert_eq!(
            rtl.library_button().image,
            Some(SectionChevronImage::NamedTemplate(IMAGE_NAME_GO_LEFT_TEMPLATE.to_string()))
        );
    }
}
