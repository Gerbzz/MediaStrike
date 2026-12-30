//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/searchlineedit.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/searchlineedit.hpp`
//! - Copyright (C) 2006 the VideoLAN team
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Provides a pure-Rust representation and state machine for `SearchLineEdit`,
//! a `QLineEdit` specialization featuring an embedded frameless clear button,
//! focus-aware placeholder message visibility, layout geometry tracking, and
//! delayed search-change signal emission.

#[allow(unused_imports)]
use crate::prelude::*;

/// Resource path for the embedded clear-button icon (`:/menu/search_clear.svg`).
pub const SEARCH_CLEAR_ICON: &str = ":/menu/search_clear.svg";

/// Square icon dimension (pixels) for `SearchLineEdit::clearButton`.
pub const SEARCH_CLEAR_ICON_SIZE: i32 = 16;

/// Default tooltip text for the clear button (`vlc_pgettext("Tooltip|Clear", "Clear")`).
pub const SEARCH_CLEAR_TOOLTIP: &str = "Clear";

/// Default placeholder string displayed when `message` is visible (`I_PL_SEARCH`).
pub const SEARCH_PLACEHOLDER_DEFAULT: &str = "Search";

/// Extra right padding (pixels) added to the clear button's `sizeHint().width()` in the stylesheet.
pub const CLEAR_BUTTON_RIGHT_PADDING_EXTRA: i32 = 6;

/// Right inset margin (pixels) applied when positioning `clearButton` in `resizeEvent`.
pub const CLEAR_BUTTON_RIGHT_MARGIN: i32 = 3;

/// Left adjustment (pixels) applied to `SE_LineEditContents` rect when painting the placeholder.
pub const PAINT_RECT_LEFT_ADJUST: i32 = 3;

/// Right adjustment delta (pixels) added to `clearButton->width()` when painting the placeholder.
pub const PAINT_RECT_RIGHT_EXTRA: i32 = 1;

/// 2D integer size (`QSize` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SearchSize {
    pub width: i32,
    pub height: i32,
}

impl SearchSize {
    /// Constructs a new `SearchSize`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D integer rectangle (`QRect` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SearchRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SearchRect {
    /// Constructs a new `SearchRect`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Mirrors `QRect::adjusted(dx1, dy1, dx2, dy2)`.
    ///
    /// Adds `dx1`/`dy1` to the top-left corner and `dx2`/`dy2` to the bottom-right corner.
    pub const fn adjusted(self, dx1: i32, dy1: i32, dx2: i32, dy2: i32) -> Self {
        Self {
            x: self.x + dx1,
            y: self.y + dy1,
            width: self.width + (dx2 - dx1),
            height: self.height + (dy2 - dy1),
        }
    }
}

/// State of the embedded `QFramelessButton *clearButton` owned by `SearchLineEdit`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ClearButtonState {
    pub icon_path: String,
    pub icon_size: SearchSize,
    pub tooltip: String,
    pub visible: bool,
    pub geometry: SearchRect,
}

impl Default for ClearButtonState {
    fn default() -> Self {
        Self::new()
    }
}

impl ClearButtonState {
    /// Creates a new `ClearButtonState` matching `SearchLineEdit::SearchLineEdit`.
    pub fn new() -> Self {
        Self {
            icon_path: SEARCH_CLEAR_ICON.to_string(),
            icon_size: SearchSize::new(SEARCH_CLEAR_ICON_SIZE, SEARCH_CLEAR_ICON_SIZE),
            tooltip: SEARCH_CLEAR_TOOLTIP.to_string(),
            visible: false,
            geometry: SearchRect::new(0, 0, SEARCH_CLEAR_ICON_SIZE, SEARCH_CLEAR_ICON_SIZE),
        }
    }

    /// Returns the preferred size hint (`QFramelessButton::sizeHint()` returns `iconSize()`).
    pub const fn size_hint(&self) -> SearchSize {
        self.icon_size
    }

    /// Resizes the clear button.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.geometry.width = width;
        self.geometry.height = height;
    }

    /// Moves the clear button to `(x, y)`.
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.geometry.x = x;
        self.geometry.y = y;
    }

    /// Updates button visibility (`setVisible`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Hides the clear button (`hide()`).
    pub fn hide(&mut self) {
        self.visible = false;
    }
}

/// Paint command emitted by `SearchLineEdit::paint_event` when the placeholder message is visible.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaceholderPaintCmd {
    pub rect: SearchRect,
    pub text: String,
}

/// Signals emitted by `SearchLineEdit` (`signals:` in `searchlineedit.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SearchLineEditSignal {
    /// Mirrors `void searchDelayedChanged( const QString& )`.
    SearchDelayedChanged(String),
    /// Emitted when `setMessageVisible` calls `repaint()`.
    RepaintRequested,
}

/// Pure-Rust port of `SearchLineEdit` (`modules/gui/qt/widgets/native/searchlineedit.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SearchLineEdit {
    text: String,
    placeholder_text: String,
    clear_button: ClearButtonState,
    message: bool,
    focused: bool,
    rect: SearchRect,
    frame_width: i32,
    font_height: i32,
    style_sheet: String,
    repaint_count: u64,
    last_delayed_search: Option<String>,
    emitted_signals: Vec<SearchLineEditSignal>,
}

impl Default for SearchLineEdit {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchLineEdit {
    /// Constructs a `SearchLineEdit` with default frame width (`1` px) and font height (`14` px).
    pub fn new() -> Self {
        Self::with_metrics(1, 14)
    }

    /// Constructs a `SearchLineEdit` using explicit `PM_DefaultFrameWidth` and font metrics height.
    pub fn with_metrics(frame_width: i32, font_height: i32) -> Self {
        let clear_button = ClearButtonState::new();
        let min_height = font_height + (2 * frame_width);
        let padding_right = clear_button.size_hint().width + CLEAR_BUTTON_RIGHT_PADDING_EXTRA;
        let style_sheet = format!(
            "min-height: {min_height}px; padding-top: 1px; padding-bottom: 1px; padding-right: {padding_right}px;"
        );

        let mut widget = Self {
            text: String::new(),
            placeholder_text: SEARCH_PLACEHOLDER_DEFAULT.to_string(),
            clear_button,
            message: false,
            focused: false,
            rect: SearchRect::new(0, 0, 200, min_height.max(SEARCH_CLEAR_ICON_SIZE)),
            frame_width,
            font_height,
            style_sheet,
            repaint_count: 0,
            last_delayed_search: None,
            emitted_signals: Vec::new(),
        };
        widget.set_message_visible(true);
        widget
    }

    /// Returns the current line-edit text (`text()`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns whether the placeholder message overlay is currently visible (`message`).
    pub const fn is_message_visible(&self) -> bool {
        self.message
    }

    /// Returns whether the widget currently holds keyboard focus.
    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    /// Returns a read-only view of the embedded `clearButton`.
    pub const fn clear_button(&self) -> &ClearButtonState {
        &self.clear_button
    }

    /// Returns the widget bounding rectangle (`rect()`).
    pub const fn rect(&self) -> SearchRect {
        self.rect
    }

    /// Returns the generated Qt style sheet string.
    pub fn style_sheet(&self) -> &str {
        &self.style_sheet
    }

    /// Returns the configured placeholder text (`I_PL_SEARCH`).
    pub fn placeholder_text(&self) -> &str {
        &self.placeholder_text
    }

    /// Overrides the placeholder text (defaults to `"Search"`).
    pub fn set_placeholder_text(&mut self, placeholder: impl Into<String>) {
        self.placeholder_text = placeholder.into();
    }

    /// Returns the cumulative number of `repaint()` calls triggered.
    pub const fn repaint_count(&self) -> u64 {
        self.repaint_count
    }

    /// Returns the most recent value emitted by `searchDelayedChanged`.
    pub fn last_delayed_search(&self) -> Option<&str> {
        self.last_delayed_search.as_deref()
    }

    /// Drains and returns all queued signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<SearchLineEditSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Public slot: `void SearchLineEdit::clear()`.
    ///
    /// Clears the text, hides `clearButton`, and restores placeholder message visibility.
    pub fn clear(&mut self) {
        self.text.clear();
        self.clear_button.hide();
        self.set_message_visible(true);
    }

    /// Private slot: `void SearchLineEdit::updateText( const QString& )`.
    ///
    /// Updates the current text, hides the placeholder message if non-empty, and
    /// toggles `clearButton` visibility accordingly.
    pub fn update_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        if !self.text.is_empty() {
            self.set_message_visible(false);
        }
        self.clear_button.set_visible(!self.text.is_empty());
    }

    /// Private slot: `void SearchLineEdit::searchEditingFinished()`.
    ///
    /// Emits `searchDelayedChanged( text() )`.
    pub fn search_editing_finished(&mut self) {
        let current = self.text.clone();
        self.last_delayed_search = Some(current.clone());
        self.emitted_signals
            .push(SearchLineEditSignal::SearchDelayedChanged(current));
    }

    /// Private method: `void SearchLineEdit::setMessageVisible( bool on )`.
    fn set_message_visible(&mut self, on: bool) {
        self.message = on;
        self.repaint_count = self.repaint_count.saturating_add(1);
        self.emitted_signals
            .push(SearchLineEditSignal::RepaintRequested);
    }

    /// Event handler: `void SearchLineEdit::resizeEvent( QResizeEvent *event )`.
    ///
    /// Resizes and right-aligns `clearButton` within the widget frame.
    pub fn resize_event(&mut self, width: i32, height: i32) {
        self.rect.width = width;
        self.rect.height = height;

        let hint_w = self.clear_button.size_hint().width;
        self.clear_button.resize(hint_w, height);

        let x = width - self.clear_button.geometry.width - self.frame_width - CLEAR_BUTTON_RIGHT_MARGIN;
        let y = (height - self.clear_button.geometry.height + 2) / 2;
        self.clear_button.move_to(x, y);
    }

    /// Event handler: `void SearchLineEdit::focusInEvent( QFocusEvent *event )`.
    ///
    /// Hides the placeholder message if currently displayed.
    pub fn focus_in_event(&mut self) {
        self.focused = true;
        if self.message {
            self.set_message_visible(false);
        }
    }

    /// Event handler: `void SearchLineEdit::focusOutEvent( QFocusEvent *event )`.
    ///
    /// Restores the placeholder message when leaving focus with empty text.
    pub fn focus_out_event(&mut self) {
        self.focused = false;
        if self.text.is_empty() {
            self.set_message_visible(true);
        }
    }

    /// Event handler: `void SearchLineEdit::paintEvent( QPaintEvent *event )`.
    ///
    /// Computes the placeholder draw rectangle (`SE_LineEditContents` adjusted by
    /// `(3, 0, clearButton->width() + 1, 0)`) and returns the draw command if `message` is active.
    pub fn paint_event(&self, line_edit_contents_rect: SearchRect) -> Option<PlaceholderPaintCmd> {
        if !self.message {
            return None;
        }
        let rect = line_edit_contents_rect.adjusted(
            PAINT_RECT_LEFT_ADJUST,
            0,
            self.clear_button.geometry.width + PAINT_RECT_RIGHT_EXTRA,
            0,
        );
        Some(PlaceholderPaintCmd {
            rect,
            text: self.placeholder_text.clone(),
        })
    }

    /// Returns the configured font height used during initialization.
    pub const fn font_height(&self) -> i32 {
        self.font_height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_stylesheet() {
        let mut edit = SearchLineEdit::with_metrics(2, 16);
        assert!(edit.is_message_visible());
        assert!(!edit.clear_button().visible);
        assert_eq!(edit.clear_button().icon_path, SEARCH_CLEAR_ICON);
        assert_eq!(edit.clear_button().size_hint(), SearchSize::new(16, 16));
        assert_eq!(edit.repaint_count(), 1);
        assert_eq!(
            edit.style_sheet(),
            "min-height: 20px; padding-top: 1px; padding-bottom: 1px; padding-right: 22px;"
        );
        assert_eq!(edit.take_signals(), vec![SearchLineEditSignal::RepaintRequested]);
    }

    #[test]
    fn text_update_clear_and_focus_transitions() {
        let mut edit = SearchLineEdit::new();
        let _ = edit.take_signals();

        edit.focus_in_event();
        assert!(edit.is_focused());
        assert!(!edit.is_message_visible());

        edit.update_text("vlc");
        assert_eq!(edit.text(), "vlc");
        assert!(edit.clear_button().visible);
        assert!(!edit.is_message_visible());

        // Focus out while non-empty keeps message hidden.
        edit.focus_out_event();
        assert!(!edit.is_focused());
        assert!(!edit.is_message_visible());

        // Clear empties text, hides button, and shows message again.
        edit.clear();
        assert_eq!(edit.text(), "");
        assert!(!edit.clear_button().visible);
        assert!(edit.is_message_visible());

        // Focus in hides message; focus out while empty restores it.
        edit.focus_in_event();
        assert!(!edit.is_message_visible());
        edit.focus_out_event();
        assert!(edit.is_message_visible());
    }

    #[test]
    fn resize_and_paint_geometry_and_delayed_signal() {
        let mut edit = SearchLineEdit::with_metrics(2, 14);
        edit.resize_event(240, 28);

        let btn = edit.clear_button().geometry;
        assert_eq!(btn, SearchRect::new(219, 1, 16, 28));

        let contents = SearchRect::new(2, 2, 200, 24);
        let paint_cmd = edit.paint_event(contents).expect("message is visible");
        assert_eq!(paint_cmd.text, SEARCH_PLACEHOLDER_DEFAULT);
        assert_eq!(paint_cmd.rect, SearchRect::new(5, 2, 214, 24));

        edit.update_text("matroska");
        assert!(edit.paint_event(contents).is_none());

        let _ = edit.take_signals();
        edit.search_editing_finished();
        assert_eq!(edit.last_delayed_search(), Some("matroska"));
        assert_eq!(
            edit.take_signals(),
            vec![SearchLineEditSignal::SearchDelayedChanged(
                "matroska".to_string()
            )]
        );
    }
}
