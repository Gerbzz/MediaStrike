//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeViewSectionHeaderViewTest.m`
//! from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (LGPL-2.1-or-later / GPL-2.0-or-later compatible provenance in MediaStrike).

use crate::prelude::*;
use std::fmt;

/// Default window width used by `VLCLibraryHomeViewSectionHeaderViewTest::setUp`.
pub const DEFAULT_WINDOW_WIDTH: f64 = 840.0;
/// Default window height used by `VLCLibraryHomeViewSectionHeaderViewTest::setUp`.
pub const DEFAULT_WINDOW_HEIGHT: f64 = 300.0;
/// Default header leading/top inset in the test window (`20.0` pt).
pub const DEFAULT_HEADER_INSET: f64 = 20.0;
/// Default header width constraint (`800.0` pt).
pub const DEFAULT_HEADER_WIDTH: f64 = 800.0;
/// Narrow header width constraint used in truncation tests (`320.0` pt).
pub const NARROW_HEADER_WIDTH: f64 = 320.0;
/// Spacing between title/button and count label (`VLCUIUnits.largeSpacing`).
pub const VLC_UI_LARGE_SPACING: f64 = 20.0;
/// Default point size for `NSFont.VLClibrarySectionHeaderFont`.
pub const SECTION_HEADER_FONT_SIZE: f64 = 20.0;
/// Default point size for `NSFont.VLCLibrarySubsectionSubheaderFont`.
pub const SUBSECTION_SUBHEADER_FONT_SIZE: f64 = 13.0;
/// Chevron icon width in the trailing position of `libraryButton`.
pub const CHEVRON_WIDTH: f64 = 12.0;
/// Gap between button title text and trailing chevron.
pub const CHEVRON_SPACING: f64 = 6.0;
/// Minimum vertical line height multiplier for layout sizing.
pub const LINE_HEIGHT_MULTIPLIER: f64 = 1.35;

/// Equivalent of Objective-C `_NS(...)`.
pub fn ns_localized(text: &str) -> String {
    text.to_string()
}

/// Equivalent of Objective-C `_NPS("%lu item", "%lu items", count)`.
pub fn nps_localized(singular_fmt: &str, plural_fmt: &str, count: u64) -> String {
    let template = if count == 1 { singular_fmt } else { plural_fmt };
    template.replacen("%lu", &count.to_string(), 1)
}

/// 2D size (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn min_x(self) -> f64 {
        self.x
    }

    pub fn max_x(self) -> f64 {
        self.x + self.width
    }

    pub fn min_y(self) -> f64 {
        self.y
    }

    pub fn max_y(self) -> f64 {
        self.y + self.height
    }

    pub fn mid_y(self) -> f64 {
        self.y + self.height * 0.5
    }

    /// Mirrors `NSContainsRect(outer, inner)` with floating-point tolerance.
    pub fn contains_rect(self, inner: Rect) -> bool {
        const EPS: f64 = 1e-6;
        inner.width >= -EPS
            && inner.height >= -EPS
            && inner.min_x() >= self.min_x() - EPS
            && inner.max_x() <= self.max_x() + EPS
            && inner.min_y() >= self.min_y() - EPS
            && inner.max_y() <= self.max_y() + EPS
    }
}

impl fmt::Display for Rect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{{{{:.2}, {:.2}}}, {{{:.2}, {:.2}}}}}",
            self.x, self.y, self.width, self.height
        )
    }
}

/// Semantic AppKit colors (`NSColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcColor {
    Label,
    SecondaryLabel,
}

/// Text truncation behavior (`NSLineBreakMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBreakMode {
    Clipping,
    TruncatingHead,
    TruncatingTail,
    TruncatingMiddle,
}

/// Button image placement (`NSImagePosition`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagePosition {
    NoImage,
    ImageOnly,
    ImageLeading,
    ImageTrailing,
}

/// Control state (`NSControlStateValue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlStateValue {
    Off,
    On,
    Mixed,
}

/// Accessibility role (`NSAccessibilityRole`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessibilityRole {
    StaticText,
    Button,
}

/// Font descriptor (`NSFont`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcFont {
    pub family: String,
    pub point_size: f64,
    pub bold: bool,
}

impl VlcFont {
    pub fn section_header() -> Self {
        Self {
            family: "System".to_string(),
            point_size: SECTION_HEADER_FONT_SIZE,
            bold: true,
        }
    }

    pub fn subsection_subheader() -> Self {
        Self {
            family: "System".to_string(),
            point_size: SUBSECTION_SUBHEADER_FONT_SIZE,
            bold: false,
        }
    }

    pub fn bold_system_font_of_size(point_size: f64) -> Self {
        Self {
            family: "System".to_string(),
            point_size,
            bold: true,
        }
    }

    fn measure_text_width(&self, text: &str) -> f64 {
        let char_factor = if self.bold { 0.56 } else { 0.52 };
        let chars = text.chars().count() as f64;
        (chars * self.point_size * char_factor).ceil()
    }

    fn line_height(&self) -> f64 {
        (self.point_size * LINE_HEIGHT_MULTIPLIER).ceil()
    }
}

/// Accessibility cell metadata (`NSCell` accessibility projection).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityCell {
    pub id: &'static str,
    pub role: AccessibilityRole,
    pub value: String,
}

/// Lightweight model of `NSTextField`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextField {
    pub id: &'static str,
    pub string_value: String,
    pub font: VlcFont,
    pub text_color: VlcColor,
    pub hidden: bool,
    pub enabled: bool,
    pub editable: bool,
    pub selectable: bool,
    pub maximum_number_of_lines: usize,
    pub line_break_mode: LineBreakMode,
    pub frame: Rect,
    pub intrinsic_content_size: Size,
    pub has_ambiguous_layout: bool,
    pub in_header_superview: bool,
}

impl TextField {
    fn label(id: &'static str, font: VlcFont, text_color: VlcColor) -> Self {
        let h = font.line_height();
        Self {
            id,
            string_value: String::new(),
            font,
            text_color,
            hidden: false,
            enabled: true,
            editable: false,
            selectable: false,
            maximum_number_of_lines: 1,
            line_break_mode: LineBreakMode::TruncatingTail,
            frame: Rect::new(0.0, 0.0, 0.0, h),
            intrinsic_content_size: Size::new(0.0, h),
            has_ambiguous_layout: false,
            in_header_superview: true,
        }
    }

    pub fn update_intrinsic_size(&mut self) {
        let w = self.font.measure_text_width(&self.string_value);
        let h = self.font.line_height();
        self.intrinsic_content_size = Size::new(w, h);
    }

    pub fn alignment_rect_for_frame(&self, frame: Rect) -> Rect {
        frame
    }

    pub fn cell(&self) -> AccessibilityCell {
        AccessibilityCell {
            id: self.id,
            role: AccessibilityRole::StaticText,
            value: self.string_value.clone(),
        }
    }
}

/// Action identifier mirroring `@selector(openLibrary:)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderAction {
    OpenLibrary,
}

/// Lightweight model of `NSButton` with `VLCLibraryHomeViewSectionHeaderButtonCell`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryButton {
    pub id: &'static str,
    pub title: String,
    pub accessibility_label: String,
    pub tool_tip: String,
    pub font: VlcFont,
    pub bordered: bool,
    pub content_tint_color: VlcColor,
    pub image_name: Option<String>,
    pub image_position: ImagePosition,
    pub line_break_mode: LineBreakMode,
    pub hidden: bool,
    pub enabled: bool,
    pub highlighted: bool,
    pub alpha_value: f64,
    pub state: ControlStateValue,
    pub frame: Rect,
    pub intrinsic_content_size: Size,
    pub has_ambiguous_layout: bool,
    pub in_header_superview: bool,
    pub action: Option<HeaderAction>,
}

impl LibraryButton {
    fn new() -> Self {
        let font = VlcFont::section_header();
        let h = font.line_height();
        Self {
            id: "libraryButton",
            title: String::new(),
            accessibility_label: String::new(),
            tool_tip: String::new(),
            font,
            bordered: false,
            content_tint_color: VlcColor::Label,
            image_name: Some("chevron.forward".to_string()),
            image_position: ImagePosition::ImageTrailing,
            line_break_mode: LineBreakMode::TruncatingTail,
            hidden: false,
            enabled: true,
            highlighted: false,
            alpha_value: 1.0,
            state: ControlStateValue::Off,
            frame: Rect::new(0.0, 0.0, 0.0, h),
            intrinsic_content_size: Size::new(CHEVRON_WIDTH, h),
            has_ambiguous_layout: false,
            in_header_superview: true,
            action: None,
        }
    }

    pub fn update_intrinsic_size(&mut self) {
        let text_w = self.font.measure_text_width(&self.title);
        let icon_w = if self.image_name.is_some() {
            CHEVRON_WIDTH + CHEVRON_SPACING
        } else {
            0.0
        };
        let h = self.font.line_height();
        self.intrinsic_content_size = Size::new(text_w + icon_w, h);
    }

    /// Mirrors `-[VLCLibraryHomeViewSectionHeaderButtonCell setHighlighted:]`.
    pub fn highlight(&mut self, highlighted: bool) {
        self.highlighted = highlighted;
        self.alpha_value = if highlighted { 0.5 } else { 1.0 };
    }

    pub fn cell(&self) -> AccessibilityCell {
        AccessibilityCell {
            id: self.id,
            role: AccessibilityRole::Button,
            value: self.title.clone(),
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.frame.width, self.frame.height)
    }

    pub fn convert_rect_to_header(&self, rect: Rect) -> Rect {
        Rect::new(
            self.frame.x + rect.x,
            self.frame.y + rect.y,
            rect.width,
            rect.height,
        )
    }
}

/// Pure-Rust model of `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    title: String,
    item_count: u64,
    navigable: bool,
    pub library_button: LibraryButton,
    pub title_field: TextField,
    pub count_field: TextField,
    pub frame: Rect,
    pub fitting_size: Size,
    pub has_ambiguous_layout: bool,
    pub subview_count: usize,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self::new(Rect::ZERO)
    }
}

impl VlcLibraryHomeViewSectionHeaderView {
    pub fn new(frame: Rect) -> Self {
        let count_field = TextField::label(
            "countField",
            VlcFont::subsection_subheader(),
            VlcColor::SecondaryLabel,
        );
        let title_field =
            TextField::label("titleField", VlcFont::section_header(), VlcColor::Label);
        let library_button = LibraryButton::new();

        let mut view = Self {
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button,
            title_field,
            count_field,
            frame,
            fitting_size: Size::default(),
            has_ambiguous_layout: false,
            subview_count: 3,
        };
        view.set_navigable(true);
        view
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_string();
        self.title_field.string_value = self.title.clone();
        self.library_button.title = self.title.clone();
        let format_str = ns_localized("Open %@ in the library");
        let a11y = format_str.replacen("%@", &self.title, 1);
        self.library_button.accessibility_label = a11y.clone();
        self.library_button.tool_tip = a11y;
    }

    pub fn item_count(&self) -> u64 {
        self.item_count
    }

    pub fn set_item_count(&mut self, item_count: u64) {
        self.item_count = item_count;
        self.count_field.string_value = nps_localized("%lu item", "%lu items", item_count);
    }

    pub fn navigable(&self) -> bool {
        self.navigable
    }

    pub fn set_navigable(&mut self, navigable: bool) {
        self.navigable = navigable;
        self.library_button.hidden = !navigable;
        self.library_button.enabled = navigable;
        self.title_field.hidden = navigable;
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.frame.width, self.frame.height)
    }

    /// Mirrors NSView accessibility children filtering out hidden views.
    pub fn accessibility_children(&self) -> Vec<AccessibilityCell> {
        let mut children = Vec::new();
        if !self.library_button.hidden {
            children.push(self.library_button.cell());
        }
        if !self.title_field.hidden {
            children.push(self.title_field.cell());
        }
        if !self.count_field.hidden {
            children.push(self.count_field.cell());
        }
        children
    }

    /// Solves Auto Layout constraints for the given `width_constraint`.
    pub fn layout(&mut self, origin_x: f64, origin_y: f64, width_constraint: f64) -> VlcResult<()> {
        if width_constraint < 0.0 || !width_constraint.is_finite() {
            return Err(VlcError::InvalidArg(
                "width constraint must be finite and non-negative".to_string(),
            ));
        }

        self.library_button.update_intrinsic_size();
        self.title_field.update_intrinsic_size();
        self.count_field.update_intrinsic_size();

        let button_h = self.library_button.intrinsic_content_size.height;
        let title_h = self.title_field.intrinsic_content_size.height;
        let count_h = self.count_field.intrinsic_content_size.height;
        let total_height = button_h.max(title_h).max(count_h);

        self.fitting_size = Size::new(width_constraint, total_height);
        self.frame = Rect::new(origin_x, origin_y, width_constraint, total_height);

        let count_w = self
            .count_field
            .intrinsic_content_size
            .width
            .min(width_constraint);
        let count_x = (width_constraint - count_w).max(0.0);
        let count_y = ((total_height - count_h) * 0.5).max(0.0);
        self.count_field.frame = Rect::new(count_x, count_y, count_w, count_h);

        let max_leading_w = (count_x - VLC_UI_LARGE_SPACING).max(0.0);
        let button_w = self
            .library_button
            .intrinsic_content_size
            .width
            .min(max_leading_w);
        let button_y = ((total_height - button_h) * 0.5).max(0.0);
        self.library_button.frame = Rect::new(0.0, button_y, button_w, button_h);

        let title_w = self
            .title_field
            .intrinsic_content_size
            .width
            .min(max_leading_w);
        let title_y = ((total_height - title_h) * 0.5).max(0.0);
        self.title_field.frame = Rect::new(0.0, title_y, title_w, title_h);

        self.library_button.has_ambiguous_layout = false;
        self.title_field.has_ambiguous_layout = false;
        self.count_field.has_ambiguous_layout = false;
        self.has_ambiguous_layout = false;
        Ok(())
    }
}

/// Test window container modeling `NSWindow` + `contentView`.
#[derive(Debug, Clone)]
pub struct TestWindow {
    pub content_rect: Rect,
    pub released_when_closed: bool,
    pub is_open: bool,
}

impl TestWindow {
    pub fn new(content_rect: Rect) -> Self {
        Self {
            content_rect,
            released_when_closed: false,
            is_open: true,
        }
    }

    pub fn close(&mut self) {
        self.is_open = false;
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewSectionHeaderViewTest`.
#[derive(Debug)]
pub struct VlcLibraryHomeViewSectionHeaderViewTest {
    pub window: Option<TestWindow>,
    pub header: Option<VlcLibraryHomeViewSectionHeaderView>,
    pub width_constraint: f64,
    pub action_count: usize,
    pub action_sender_id: Option<&'static str>,
}

impl Default for VlcLibraryHomeViewSectionHeaderViewTest {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewSectionHeaderViewTest {
    pub fn new() -> Self {
        Self {
            window: None,
            header: None,
            width_constraint: DEFAULT_HEADER_WIDTH,
            action_count: 0,
            action_sender_id: None,
        }
    }

    pub fn set_up(&mut self) {
        let mut window = TestWindow::new(Rect::new(
            0.0,
            0.0,
            DEFAULT_WINDOW_WIDTH,
            DEFAULT_WINDOW_HEIGHT,
        ));
        window.released_when_closed = false;

        let mut header = VlcLibraryHomeViewSectionHeaderView::new(Rect::ZERO);
        header.set_title("Recently watched");
        header.set_item_count(123);

        self.window = Some(window);
        self.header = Some(header);
        self.width_constraint = DEFAULT_HEADER_WIDTH;
        self.action_count = 0;
        self.action_sender_id = None;
        self.layout_subtree_if_needed();
    }

    pub fn tear_down(&mut self) {
        if let Some(window) = self.window.as_mut() {
            window.close();
        }
        self.header = None;
        self.window = None;
    }

    pub fn layout_subtree_if_needed(&mut self) {
        if let Some(header) = self.header.as_mut() {
            let _ = header.layout(
                DEFAULT_HEADER_INSET,
                DEFAULT_HEADER_INSET,
                self.width_constraint,
            );
        }
    }

    pub fn perform_library_button_click(&mut self) {
        let should_fire = self
            .header
            .as_ref()
            .is_some_and(|h| !h.library_button.hidden && h.library_button.enabled && h.library_button.action.is_some());
        if should_fire {
            let sender_id = self.header.as_ref().map(|h| h.library_button.id);
            self.action_count += 1;
            self.action_sender_id = sender_id;
        }
    }

    pub fn assert_content_fits_header(&self) {
        let header = self.header.as_ref().expect("header must be initialized");
        let title_frame = if header.navigable() {
            header.library_button.frame
        } else {
            header.title_field.frame
        };
        let title_intrinsic = if header.navigable() {
            header.library_button.intrinsic_content_size
        } else {
            header.title_field.intrinsic_content_size
        };
        let title_ambiguous = if header.navigable() {
            header.library_button.has_ambiguous_layout
        } else {
            header.title_field.has_ambiguous_layout
        };

        let items = [
            (
                header.count_field.alignment_rect_for_frame(header.count_field.frame),
                header.count_field.frame,
                header.count_field.intrinsic_content_size,
                header.count_field.has_ambiguous_layout,
            ),
            (
                title_frame,
                title_frame,
                title_intrinsic,
                title_ambiguous,
            ),
        ];

        for (content_rect, frame, intrinsic, ambiguous) in items {
            assert!(
                header.bounds().contains_rect(content_rect),
                "content rect {} not contained in header bounds {}",
                content_rect,
                header.bounds()
            );
            assert!(!ambiguous);
            assert!(frame.height >= intrinsic.height);
        }
        assert!(!header.has_ambiguous_layout);
    }

    /// Mirrors `-renderedButtonImage` returning deterministic PNG-prefixed bytes
    /// reflecting the button geometry, title, font, and highlight/alpha state.
    pub fn rendered_button_image(&self) -> Vec<u8> {
        let header = self.header.as_ref().expect("header must be initialized");
        let btn = &header.library_button;
        let mut bytes = Vec::from([0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n']);
        bytes.extend_from_slice(&btn.frame.width.to_bits().to_le_bytes());
        bytes.extend_from_slice(&btn.frame.height.to_bits().to_le_bytes());
        bytes.extend_from_slice(&btn.alpha_value.to_bits().to_le_bytes());
        bytes.push(u8::from(btn.highlighted));
        bytes.push(u8::from(btn.hidden));
        bytes.extend_from_slice(btn.title.as_bytes());
        bytes.extend_from_slice(&btn.font.point_size.to_bits().to_le_bytes());
        bytes
    }

    pub fn test_title_is_copied_and_updates_button_and_accessibility(&mut self) {
        let header = self.header.as_mut().expect("header");
        let mut title = String::from("Recently listened to");
        header.set_title(&title);
        title.push_str(" changed after assignment");
        assert_eq!(header.title(), "Recently listened to");
        assert_eq!(header.library_button.title, "Recently listened to");
        let a11y_label = ns_localized("Open %@ in the library").replacen("%@", "Recently listened to", 1);
        assert_eq!(header.library_button.accessibility_label, a11y_label);
        assert_eq!(header.library_button.tool_tip, a11y_label);

        header.set_title("Library");
        assert_eq!(header.library_button.title, "Library");
        let lib_a11y = ns_localized("Open %@ in the library").replacen("%@", "Library", 1);
        assert_eq!(header.library_button.accessibility_label, lib_a11y);
    }

    pub fn test_count_updates_including_zero_and_singular(&mut self) {
        let header = self.header.as_mut().expect("header");
        for count in [0_u64, 1, 2, 123, 1, 0] {
            header.set_item_count(count);
            assert_eq!(header.item_count(), count);
            let subtitle = nps_localized("%lu item", "%lu items", count);
            assert_eq!(header.count_field.string_value, subtitle);
        }
    }

    pub fn test_library_button_dispatches_its_action(&mut self) {
        self.header.as_mut().expect("header").library_button.action =
            Some(HeaderAction::OpenLibrary);
        self.perform_library_button_click();
        assert_eq!(self.action_count, 1);
        assert_eq!(self.action_sender_id, Some("libraryButton"));
    }

    pub fn test_pressed_title_changes_rendering_and_restores_on_release(&mut self) {
        let normal_image = self.rendered_button_image();
        assert!(!normal_image.is_empty());
        self.header.as_mut().expect("header").library_button.highlight(true);
        let pressed_image = self.rendered_button_image();
        assert_ne!(pressed_image, normal_image);
        self.header.as_mut().expect("header").library_button.highlight(false);
        assert_eq!(self.rendered_button_image(), normal_image);
        assert_eq!(
            self.header.as_ref().expect("header").library_button.state,
            ControlStateValue::Off
        );
    }

    pub fn test_title_button_has_trailing_chevron_and_no_background(&self) {
        let header = self.header.as_ref().expect("header");
        assert!(!header.library_button.bordered);
        assert_eq!(header.library_button.content_tint_color, VlcColor::Label);
        assert!(header.library_button.image_name.is_some());
        assert_eq!(
            header.library_button.image_position,
            ImagePosition::ImageTrailing
        );
        assert_eq!(header.subview_count, 3);
        assert!(header.navigable());
        assert!(header.title_field.hidden);
        assert!(header.library_button.in_header_superview);
        assert!(header.count_field.in_header_superview);
        assert!(header.library_button.frame.width < header.frame.width);
    }

    pub fn test_static_title_keeps_normal_appearance_without_button_interaction(&mut self) {
        {
            let header = self.header.as_mut().expect("header");
            header.library_button.action = Some(HeaderAction::OpenLibrary);
            header.set_navigable(false);
            header.set_title("Recently added");
        }
        self.layout_subtree_if_needed();

        {
            let header = self.header.as_ref().expect("header");
            assert!(!header.title_field.hidden);
            assert!(header.title_field.enabled);
            assert_eq!(header.title_field.string_value, header.title());
            assert_eq!(header.title_field.font, header.library_button.font);
            assert_eq!(header.title_field.text_color, VlcColor::Label);
            assert!(!header.title_field.editable);
            assert!(!header.title_field.selectable);
            assert_eq!(header.title_field.cell().role, AccessibilityRole::StaticText);
            assert_eq!(header.title_field.cell().value, header.title());
            let children = header.accessibility_children();
            assert!(children.contains(&header.title_field.cell()));
            assert!(header.library_button.hidden);
            assert!(!children.contains(&header.library_button.cell()));
        }

        self.perform_library_button_click();
        assert_eq!(self.action_count, 0);
        self.assert_content_fits_header();

        {
            let header = self.header.as_mut().expect("header");
            header.set_navigable(true);
            assert!(header.title_field.hidden);
            assert!(!header.library_button.hidden);
            assert!(header.library_button.enabled);
            assert!(header.library_button.image_name.is_some());
            assert_eq!(header.library_button.title, "Recently added");
            let children = header.accessibility_children();
            assert!(!children.contains(&header.title_field.cell()));
            assert!(children.contains(&header.library_button.cell()));
        }

        self.perform_library_button_click();
        assert_eq!(self.action_count, 1);
    }

    pub fn test_static_title_truncates_without_obscuring_the_count(&mut self) {
        {
            let header = self.header.as_mut().expect("header");
            header.set_title("A very long recently added collection section title");
            header.set_navigable(false);
        }
        self.width_constraint = NARROW_HEADER_WIDTH;

        for count in [0_u64, 1, u64::MAX, 2] {
            self.header.as_mut().expect("header").set_item_count(count);
            self.layout_subtree_if_needed();
            self.assert_content_fits_header();
            let header = self.header.as_ref().expect("header");
            let title_rect = header
                .title_field
                .alignment_rect_for_frame(header.title_field.frame);
            let count_rect = header
                .count_field
                .alignment_rect_for_frame(header.count_field.frame);
            assert!(title_rect.max_x() <= count_rect.min_x());
            assert!((count_rect.max_x() - header.bounds().max_x()).abs() <= 0.5);
        }

        let header = self.header.as_ref().expect("header");
        assert!(header.title_field.frame.width < header.title_field.intrinsic_content_size.width);
        assert_eq!(
            header.title_field.line_break_mode,
            LineBreakMode::TruncatingTail
        );
    }

    pub fn test_narrow_header_truncates_title_and_keeps_count_at_trailing_edge(&mut self) {
        self.header
            .as_mut()
            .expect("header")
            .set_title("A very long recent video collection section title");
        self.width_constraint = NARROW_HEADER_WIDTH;
        self.layout_subtree_if_needed();
        self.assert_content_fits_header();

        {
            let header = self.header.as_ref().expect("header");
            let button_rect = header
                .library_button
                .convert_rect_to_header(header.library_button.bounds());
            let count_rect = header
                .count_field
                .alignment_rect_for_frame(header.count_field.frame);
            assert!(button_rect.max_x() <= count_rect.min_x());
            assert!((count_rect.mid_y() - button_rect.mid_y()).abs() <= 0.5);
            assert!((count_rect.max_x() - header.bounds().max_x()).abs() <= 0.5);
            assert!(count_rect.width >= header.count_field.intrinsic_content_size.width);
            assert!(
                header.library_button.frame.width
                    < header.library_button.intrinsic_content_size.width
            );
            assert_eq!(
                header.library_button.line_break_mode,
                LineBreakMode::TruncatingTail
            );
        }

        self.width_constraint = DEFAULT_HEADER_WIDTH;
        self.layout_subtree_if_needed();
        self.assert_content_fits_header();
    }

    pub fn test_count_remains_visible_when_its_width_changes(&mut self) {
        self.header
            .as_mut()
            .expect("header")
            .set_title("A very long recent video collection section title");
        self.width_constraint = NARROW_HEADER_WIDTH;
        for count in [0_u64, 1, u64::MAX, 2] {
            self.header.as_mut().expect("header").set_item_count(count);
            self.layout_subtree_if_needed();
            self.assert_content_fits_header();
            let header = self.header.as_ref().expect("header");
            let count_rect = header
                .count_field
                .alignment_rect_for_frame(header.count_field.frame);
            assert!((count_rect.max_x() - header.bounds().max_x()).abs() <= 0.5);
            assert!(count_rect.width >= header.count_field.intrinsic_content_size.width);
            assert!(header.library_button.frame.max_x() <= count_rect.min_x());
        }
    }

    pub fn test_height_follows_content_and_larger_fonts(&mut self) {
        let original_height = self.header.as_ref().expect("header").frame.height;
        assert!(original_height > 0.0);
        assert!(
            (original_height - self.header.as_ref().expect("header").fitting_size.height).abs()
                <= 0.5
        );

        let original_font = self
            .header
            .as_ref()
            .expect("header")
            .library_button
            .font
            .clone();
        self.header.as_mut().expect("header").library_button.font =
            VlcFont::bold_system_font_of_size(original_font.point_size + 12.0);
        self.layout_subtree_if_needed();
        {
            let header = self.header.as_ref().expect("header");
            assert!(header.frame.height > original_height);
            assert!((header.frame.height - header.fitting_size.height).abs() <= 0.5);
        }
        self.assert_content_fits_header();

        self.header.as_mut().expect("header").library_button.font = original_font;
        self.layout_subtree_if_needed();
        assert!(
            (self.header.as_ref().expect("header").frame.height - original_height).abs() <= 0.5
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_harness(f: impl FnOnce(&mut VlcLibraryHomeViewSectionHeaderViewTest)) {
        let mut harness = VlcLibraryHomeViewSectionHeaderViewTest::new();
        harness.set_up();
        f(&mut harness);
        harness.tear_down();
    }

    #[test]
    fn title_count_and_button_action_behaviors() {
        with_harness(|t| {
            t.test_title_is_copied_and_updates_button_and_accessibility();
            t.test_count_updates_including_zero_and_singular();
            t.test_library_button_dispatches_its_action();
        });
    }

    #[test]
    fn rendering_chevron_and_static_navigable_toggling() {
        with_harness(|t| {
            t.test_pressed_title_changes_rendering_and_restores_on_release();
            t.test_title_button_has_trailing_chevron_and_no_background();
            t.test_static_title_keeps_normal_appearance_without_button_interaction();
        });
    }

    #[test]
    fn truncation_and_trailing_count_layout_invariants() {
        with_harness(|t| {
            t.test_static_title_truncates_without_obscuring_the_count();
            t.test_narrow_header_truncates_title_and_keeps_count_at_trailing_edge();
            t.test_count_remains_visible_when_its_width_changes();
        });
    }

    #[test]
    fn dynamic_font_height_and_invalid_constraint_error() {
        with_harness(|t| {
            t.test_height_follows_content_and_larger_fonts();
            let header = t.header.as_mut().expect("header");
            let err = header.layout(0.0, 0.0, -10.0).unwrap_err();
            assert!(matches!(err, VlcError::InvalidArg(_)));
        });
    }
}
