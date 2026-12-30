//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/searchlineedit.cpp`
//! (with declarations from `modules/gui/qt/widgets/native/searchlineedit.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2006 the VideoLAN team (Clément Stenac <zorglub@videolan.org>)
//! - Licensed under GPL-2.0-or-later (VLC Qt interface module; compatible with
//!   LGPL-2.1-or-later / GPL-2.0-or-later upstream VLC provenance).
//!
//! Implements the `SearchLineEdit` custom Qt line-edit widget state machine:
//! - Embedded frameless clear button (`:/menu/search_clear.svg`, 16x16, Arrow cursor,
//!   tooltip `"Clear"`), hidden when empty and shown when text is non-empty.
//! - Dynamic stylesheet computation using font height, frame width, and clear-button hint.
//! - Placeholder `"Search"` (`I_PL_SEARCH`) visibility tracking across `clear()`,
//!   `update_text()`, `focus_in_event()`, and `focus_out_event()`.
//! - Geometry layout on `resize_event()` and placeholder paint-rect calculation on
//!   `paint_event()`.
//! - Delayed search signal (`search_delayed_changed`) emission on `search_editing_finished()`.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Clear-button icon resource path used by `SearchLineEdit`.
pub const SEARCH_CLEAR_ICON_PATH: &str = ":/menu/search_clear.svg";

/// Default clear-button icon dimensions in logical pixels (`QSize(16, 16)`).
pub const SEARCH_CLEAR_ICON_SIZE: Size = Size::new(16, 16);

/// Upstream `vlc_pgettext("Tooltip|Clear", "Clear")` string.
pub const TOOLTIP_CLEAR: &str = "Clear";

/// Upstream `I_PL_SEARCH` string from `include/vlc_intf_strings.h`.
pub const I_PL_SEARCH: &str = "Search";

/// Horizontal inset applied to the clear button from the right frame edge.
pub const CLEAR_BUTTON_RIGHT_MARGIN: i32 = 3;

/// Extra right padding added beyond `clearButton->sizeHint().width()` in the stylesheet.
pub const CLEAR_BUTTON_PADDING_EXTRA: i32 = 6;

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle mirroring `QRect` (`x, y, width, height`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::adjusted(dx1, dy1, dx2, dy2)`.
    pub const fn adjusted(self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) -> Self {
        Self {
            x: self.x + dx1,
            y: self.y + dy1,
            width: self.width - dx1 + dx2,
            height: self.height - dy1 + dy2,
        }
    }
}

/// Cursor shape subset used by `SearchLineEdit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CursorShape {
    #[default]
    IBeam,
    Arrow,
}

/// Text alignment flags mirroring `Qt::Alignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Alignment(pub u32);

impl Alignment {
    pub const ALIGN_LEFT: u32 = 0x0001;
    pub const ALIGN_VCENTER: u32 = 0x0080;
    pub const LEFT_VCENTER: Self = Self(Self::ALIGN_LEFT | Self::ALIGN_VCENTER);
}

/// Palette color role used when drawing the placeholder message.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaletteRole {
    DisabledText,
}

/// State of the embedded `QFramelessButton` clear button.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FramelessButtonState {
    pub icon_path: String,
    pub icon_size: Size,
    pub cursor: CursorShape,
    pub tool_tip: String,
    pub visible: bool,
    pub geometry: Rect,
}

impl FramelessButtonState {
    /// Constructs the clear button configured in `SearchLineEdit::SearchLineEdit`.
    pub fn new_clear_button() -> Self {
        Self {
            icon_path: SEARCH_CLEAR_ICON_PATH.to_owned(),
            icon_size: SEARCH_CLEAR_ICON_SIZE,
            cursor: CursorShape::Arrow,
            tool_tip: TOOLTIP_CLEAR.to_owned(),
            visible: false,
            geometry: Rect::default(),
        }
    }

    /// Mirrors `QFramelessButton::sizeHint()` (`return iconSize();`).
    pub const fn size_hint(&self) -> Size {
        self.icon_size
    }

    /// Mirrors `QWidget::resize(w, h)`.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.geometry.width = width;
        self.geometry.height = height;
    }

    /// Mirrors `QWidget::move(x, y)`.
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.geometry.x = x;
        self.geometry.y = y;
    }

    /// Mirrors `QWidget::setVisible(bool)`.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Mirrors `QWidget::hide()`.
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// Draw command emitted by `SearchLineEdit::paint_event` when the placeholder
/// message (`I_PL_SEARCH`) is active.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaceholderPaintCommand {
    pub rect: Rect,
    pub alignment: Alignment,
    pub color_role: PaletteRole,
    pub text: String,
}

/// Style metrics needed to compute `SearchLineEdit` stylesheet and layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SearchStyleMetrics {
    pub frame_width: i32,
    pub font_height: i32,
}

impl Default for SearchStyleMetrics {
    fn default() -> Self {
        Self {
            frame_width: 1,
            font_height: 14,
        }
    }
}

/// Pure-Rust representation of VLC's `SearchLineEdit` (`QLineEdit` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct SearchLineEdit {
    text: String,
    style_sheet: String,
    clear_button: FramelessButtonState,
    message: bool,
    focused: bool,
    size: Size,
    metrics: SearchStyleMetrics,
    repaint_count: u64,
    emitted_searches: Vec<String>,
}

impl Default for SearchLineEdit {
    fn default() -> Self {
        Self::new(SearchStyleMetrics::default())
    }
}

impl fmt::Display for SearchLineEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SearchLineEdit(text={:?}, message={}, clear_visible={})",
            self.text, self.message, self.clear_button.visible
        )
    }
}

impl SearchLineEdit {
    /// Mirrors `SearchLineEdit::SearchLineEdit(QWidget *parent)`.
    pub fn new(metrics: SearchStyleMetrics) -> Self {
        let clear_button = FramelessButtonState::new_clear_button();
        let min_height = metrics.font_height + (2 * metrics.frame_width);
        let padding_right = clear_button.size_hint().width + CLEAR_BUTTON_PADDING_EXTRA;
        let style_sheet = format!(
            "min-height: {}px; padding-top: 1px; padding-bottom: 1px; padding-right: {}px;",
            min_height, padding_right
        );

        let mut widget = Self {
            text: String::new(),
            style_sheet,
            clear_button,
            message: false,
            focused: false,
            size: Size::default(),
            metrics,
            repaint_count: 0,
            emitted_searches: Vec::new(),
        };
        widget.set_message_visible(true);
        widget
    }

    /// Returns the current text (`QLineEdit::text()`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the computed stylesheet string.
    pub fn style_sheet(&self) -> &str {
        &self.style_sheet
    }

    /// Returns whether the placeholder message is currently visible.
    pub fn is_message_visible(&self) -> bool {
        self.message
    }

    /// Returns whether the widget currently holds keyboard focus.
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Returns a read-only view of the embedded clear button state.
    pub fn clear_button(&self) -> &FramelessButtonState {
        &self.clear_button
    }

    /// Returns the current widget size.
    pub fn size(&self) -> Size {
        self.size
    }

    /// Returns the total number of `repaint()` requests triggered.
    pub fn repaint_count(&self) -> u64 {
        self.repaint_count
    }

    /// Returns all payloads emitted via `searchDelayedChanged(const QString&)`.
    pub fn emitted_searches(&self) -> &[String] {
        &self.emitted_searches
    }

    /// Mirrors `SearchLineEdit::clear()` (connected to `clearButton::clicked`).
    pub fn clear(&mut self) {
        self.text.clear();
        self.clear_button.hide();
        self.set_message_visible(true);
    }

    /// Simulates user typing (`textEdited` signal -> `updateText`), updating
    /// stored text before invoking `update_text`.
    pub fn set_edited_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        let current = self.text.clone();
        self.update_text(&current);
    }

    /// Mirrors `SearchLineEdit::setMessageVisible(bool on)`.
    fn set_message_visible(&mut self, on: bool) {
        self.message = on;
        self.repaint_count = self.repaint_count.saturating_add(1);
    }

    /// Mirrors `SearchLineEdit::updateText(const QString& text)`.
    pub fn update_text(&mut self, text: &str) {
        if !text.is_empty() {
            self.set_message_visible(false);
        }
        self.clear_button.set_visible(!text.is_empty());
    }

    /// Mirrors `SearchLineEdit::resizeEvent(QResizeEvent *event)`.
    pub fn resize_event(&mut self, width: i32, height: i32) {
        self.size = Size::new(width, height);
        let hint_width = self.clear_button.size_hint().width;
        self.clear_button.resize(hint_width, height);
        let x = width - self.clear_button.geometry.width - self.metrics.frame_width - CLEAR_BUTTON_RIGHT_MARGIN;
        let y = (height - self.clear_button.geometry.height + 2) / 2;
        self.clear_button.move_to(x, y);
    }

    /// Updates frame width (e.g. on style change) and recomputes button placement.
    pub fn set_frame_width(&mut self, frame_width: i32) {
        self.metrics.frame_width = frame_width;
        if self.size.width != 0 || self.size.height != 0 {
            self.resize_event(self.size.width, self.size.height);
        }
    }

    /// Mirrors `SearchLineEdit::focusInEvent(QFocusEvent *event)`.
    pub fn focus_in_event(&mut self) {
        self.focused = true;
        if self.message {
            self.set_message_visible(false);
        }
    }

    /// Mirrors `SearchLineEdit::focusOutEvent(QFocusEvent *event)`.
    pub fn focus_out_event(&mut self) {
        self.focused = false;
        if self.text.is_empty() {
            self.set_message_visible(true);
        }
    }

    /// Mirrors `SearchLineEdit::paintEvent(QPaintEvent *event)` given the
    /// style's `SE_LineEditContents` sub-element rectangle.
    pub fn paint_event(&self, line_edit_contents_rect: Rect) -> Option<PlaceholderPaintCommand> {
        if !self.message {
            return None;
        }
        let rect = line_edit_contents_rect.adjusted(3, 0, self.clear_button.geometry.width + 1, 0);
        Some(PlaceholderPaintCommand {
            rect,
            alignment: Alignment::LEFT_VCENTER,
            color_role: PaletteRole::DisabledText,
            text: I_PL_SEARCH.to_owned(),
        })
    }

    /// Mirrors `SearchLineEdit::searchEditingFinished()`, emitting
    /// `searchDelayedChanged(text())`.
    pub fn search_editing_finished(&mut self) -> &str {
        self.emitted_searches.push(self.text.clone());
        &self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_clear_button_stylesheet_and_message() {
        let edit = SearchLineEdit::new(SearchStyleMetrics {
            frame_width: 2,
            font_height: 16,
        });

        assert!(edit.is_message_visible());
        assert!(!edit.clear_button().visible);
        assert_eq!(edit.clear_button().icon_path, ":/menu/search_clear.svg");
        assert_eq!(edit.clear_button().icon_size, Size::new(16, 16));
        assert_eq!(edit.clear_button().cursor, CursorShape::Arrow);
        assert_eq!(edit.clear_button().tool_tip, "Clear");
        assert_eq!(
            edit.style_sheet(),
            "min-height: 20px; padding-top: 1px; padding-bottom: 1px; padding-right: 22px;"
        );
    }

    #[test]
    fn focus_text_edit_and_clear_state_transitions() {
        let mut edit = SearchLineEdit::default();
        let initial_repaints = edit.repaint_count();

        edit.focus_in_event();
        assert!(edit.is_focused());
        assert!(!edit.is_message_visible());
        assert_eq!(edit.repaint_count(), initial_repaints + 1);

        edit.set_edited_text("concert");
        assert_eq!(edit.text(), "concert");
        assert!(edit.clear_button().visible);
        assert!(!edit.is_message_visible());

        // Focusing out with non-empty text keeps placeholder hidden.
        edit.focus_out_event();
        assert!(!edit.is_focused());
        assert!(!edit.is_message_visible());

        // Clicking clear resets text, hides button, and restores placeholder.
        edit.clear();
        assert_eq!(edit.text(), "");
        assert!(!edit.clear_button().visible);
        assert!(edit.is_message_visible());

        // Focusing out while already empty re-ensures placeholder is visible.
        edit.focus_in_event();
        assert!(!edit.is_message_visible());
        edit.focus_out_event();
        assert!(edit.is_message_visible());
    }

    #[test]
    fn resize_and_paint_event_compute_expected_geometry() {
        let mut edit = SearchLineEdit::new(SearchStyleMetrics {
            frame_width: 2,
            font_height: 14,
        });
        edit.resize_event(200, 24);

        // width = 16, height = 24, x = 200 - 16 - 2 - 3 = 179, y = (24 - 24 + 2) / 2 = 1
        assert_eq!(edit.clear_button().geometry, Rect::new(179, 1, 16, 24));

        let contents = Rect::new(4, 2, 180, 20);
        let cmd = edit
            .paint_event(contents)
            .expect("placeholder should paint when message is visible");
        // adjusted(3, 0, 16 + 1, 0) => x=7, y=2, width=180 - 3 + 17 = 194, height=20
        assert_eq!(cmd.rect, Rect::new(7, 2, 194, 20));
        assert_eq!(cmd.alignment, Alignment::LEFT_VCENTER);
        assert_eq!(cmd.color_role, PaletteRole::DisabledText);
        assert_eq!(cmd.text, "Search");

        edit.focus_in_event();
        assert!(edit.paint_event(contents).is_none());
    }

    #[test]
    fn editing_finished_emits_search_delayed_changed() {
        let mut edit = SearchLineEdit::default();
        edit.set_edited_text("opus");
        let emitted = edit.search_editing_finished().to_owned();
        assert_eq!(emitted, "opus");
        assert_eq!(edit.emitted_searches(), &["opus".to_string()]);

        edit.clear();
        let emitted_after_clear = edit.search_editing_finished().to_owned();
        assert_eq!(emitted_after_clear, "");
        assert_eq!(
            edit.emitted_searches(),
            &["opus".to_string(), "".to_string()]
        );
    }
}
