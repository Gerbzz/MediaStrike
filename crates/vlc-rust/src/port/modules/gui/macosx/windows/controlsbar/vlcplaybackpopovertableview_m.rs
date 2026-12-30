//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.m`
//! (and its interface declaration in `VLCPlaybackPopoverTableView.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Spacing constants mirrored from `VLCUIUnits` (`modules/gui/macosx/views/VLCUIUnits.m`).
pub const SMALL_SPACING: f64 = 4.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const LARGE_SPACING: f64 = 16.0;
pub const EXTRA_LARGE_SPACING: f64 = LARGE_SPACING + MEDIUM_SPACING;

/// Row height used by playback popover tables (`VLCUIUnits.playbackPopoverRowHeight`).
pub const PLAYBACK_POPOVER_ROW_HEIGHT: f64 = EXTRA_LARGE_SPACING;
/// Width of the name column (`VLCUIUnits.playbackPopoverNameColumnWidth`).
pub const PLAYBACK_POPOVER_NAME_COLUMN_WIDTH: f64 = SMALL_SPACING * 55.0;
/// Width of the time column (`VLCUIUnits.playbackPopoverTimeColumnWidth`).
pub const PLAYBACK_POPOVER_TIME_COLUMN_WIDTH: f64 = SMALL_SPACING * 19.0;

/// Maximum number of visible rows before the popover table scrolls (`maximumVisibleRows = 12`).
pub const MAXIMUM_VISIBLE_ROWS: usize = 12;

/// AppKit key codes handled in `keyDown:`.
pub const NS_CARRIAGE_RETURN_CHARACTER: char = '\r';
pub const NS_ENTER_CHARACTER: char = '\u{0003}';

/// Localized default column titles (`_NS("Name")`, `_NS("Time")`).
pub const DEFAULT_NAME_COLUMN_TITLE: &str = "Name";
pub const DEFAULT_TIME_COLUMN_TITLE: &str = "Time";

/// 2D size in points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PopoverSize {
    pub width: f64,
    pub height: f64,
}

impl PopoverSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

impl Default for PopoverSize {
    fn default() -> Self {
        Self::ZERO
    }
}

/// View background color representation (`NSColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PopoverColor {
    #[default]
    Clear,
    Named(&'static str),
}

/// View autoresizing bitmask (`NSAutoresizingMaskOptions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ViewAutoresizingMask(pub u32);

impl ViewAutoresizingMask {
    pub const NONE: Self = Self(0);
    pub const WIDTH_SIZABLE: Self = Self(1 << 1);
    pub const HEIGHT_SIZABLE: Self = Self(1 << 4);
}

/// Column autoresizing style (`NSTableViewColumnAutoresizingStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColumnAutoresizingStyle {
    #[default]
    Uniform,
    Sequential,
    ReverseSequential,
    LastColumnOnly,
    FirstColumnOnly,
    NoColumnAutoresizing,
}

/// Table column resizing bitmask (`NSTableColumnResizingOptions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ColumnResizingMask(pub u32);

impl ColumnResizingMask {
    pub const NO_RESIZING: Self = Self(0);
    pub const AUTORESIZING: Self = Self(1 << 0);
    pub const USER_RESIZING: Self = Self(1 << 1);
}

/// Text line break mode (`NSLineBreakMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LineBreakMode {
    #[default]
    ByWordWrapping,
    ByCharWrapping,
    ByClipping,
    ByTruncatingHead,
    ByTruncatingTail,
    ByTruncatingMiddle,
}

/// Text alignment (`NSTextAlignment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Left,
    Right,
    Center,
    Justified,
    Natural,
}

/// Cell formatting model (`NSCell`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PopoverTableCell {
    pub line_break_mode: LineBreakMode,
    pub alignment: TextAlignment,
}

/// Column definition (`NSTableColumn`).
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverTableColumn {
    pub identifier: String,
    pub title: String,
    pub editable: bool,
    pub width: f64,
    pub resizing_mask: ColumnResizingMask,
    pub data_cell: PopoverTableCell,
}

impl PopoverTableColumn {
    /// Creates a new column with the given `NSUserInterfaceItemIdentifier`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            title: String::new(),
            editable: true,
            width: 0.0,
            resizing_mask: ColumnResizingMask::AUTORESIZING,
            data_cell: PopoverTableCell::default(),
        }
    }
}

/// Key press input model (`NSEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopoverKeyEvent {
    pub characters_ignoring_modifiers: String,
}

impl PopoverKeyEvent {
    pub fn new(characters_ignoring_modifiers: impl Into<String>) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
        }
    }
}

/// Outcome of handling a key-down event in [`VLCPlaybackPopoverTableView::key_down`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyDownOutcome {
    /// Enter/Return was pressed with a valid selected row and the table action was sent.
    ActionSent {
        selected_row: usize,
        action: Option<String>,
        target: Option<String>,
    },
    /// Event was not handled as a row activation and was forwarded to `[super keyDown:event]`.
    ForwardedToSuper,
}

/// Scroll view wrapper returned by [`VLCPlaybackPopoverTableView::wrap_in_scroll_view`] (`NSScrollView`).
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverScrollView {
    pub draws_background: bool,
    pub has_vertical_scroller: bool,
    pub autohides_scrollers: bool,
    pub document_view: VLCPlaybackPopoverTableView,
}

/// Pure-Rust model of `VLCPlaybackPopoverTableView` (`NSTableView` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCPlaybackPopoverTableView {
    pub has_header_view: bool,
    pub background_color: PopoverColor,
    pub autoresizing_mask: ViewAutoresizingMask,
    pub column_autoresizing_style: ColumnAutoresizingStyle,
    pub row_height: f64,
    pub intercell_spacing: PopoverSize,
    pub columns: Vec<PopoverTableColumn>,
    pub number_of_rows: usize,
    pub selected_row: Option<usize>,
    pub vertical_padding: f64,
    pub fitting_size_override: Option<PopoverSize>,
    pub action: Option<String>,
    pub target: Option<String>,
    pub action_send_count: usize,
}

impl VLCPlaybackPopoverTableView {
    /// Mirrors `-[VLCPlaybackPopoverTableView initWithNameColumn:timeColumn:]`.
    pub fn with_name_and_time_columns(
        name_identifier: impl Into<String>,
        time_identifier: impl Into<String>,
    ) -> Self {
        let mut table = Self {
            has_header_view: false,
            background_color: PopoverColor::Clear,
            autoresizing_mask: ViewAutoresizingMask::WIDTH_SIZABLE,
            column_autoresizing_style: ColumnAutoresizingStyle::FirstColumnOnly,
            row_height: PLAYBACK_POPOVER_ROW_HEIGHT,
            intercell_spacing: PopoverSize::new(3.0, 2.0),
            columns: Vec::with_capacity(2),
            number_of_rows: 0,
            selected_row: None,
            vertical_padding: 0.0,
            fitting_size_override: None,
            action: None,
            target: None,
            action_send_count: 0,
        };

        let mut name_column = PopoverTableColumn::new(name_identifier);
        name_column.title = DEFAULT_NAME_COLUMN_TITLE.to_string();
        name_column.editable = false;
        name_column.width = PLAYBACK_POPOVER_NAME_COLUMN_WIDTH;
        name_column.resizing_mask = ColumnResizingMask::AUTORESIZING;
        name_column.data_cell.line_break_mode = LineBreakMode::ByTruncatingTail;
        table.add_table_column(name_column);

        let mut time_column = PopoverTableColumn::new(time_identifier);
        time_column.title = DEFAULT_TIME_COLUMN_TITLE.to_string();
        time_column.editable = false;
        time_column.width = PLAYBACK_POPOVER_TIME_COLUMN_WIDTH;
        time_column.resizing_mask = ColumnResizingMask::NO_RESIZING;
        time_column.data_cell.alignment = TextAlignment::Right;
        table.add_table_column(time_column);

        table
    }

    /// Mirrors `-[NSTableView addTableColumn:]`.
    pub fn add_table_column(&mut self, column: PopoverTableColumn) {
        self.columns.push(column);
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView wrapInScrollView]`.
    pub fn wrap_in_scroll_view(&self) -> PopoverScrollView {
        PopoverScrollView {
            draws_background: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
            document_view: self.clone(),
        }
    }

    /// Computes the table's fitting size (`self.fittingSize`).
    pub fn fitting_size(&self) -> PopoverSize {
        if let Some(size) = self.fitting_size_override {
            return size;
        }
        let width = self.columns.iter().map(|c| c.width).sum();
        let row_spacing = self.row_height + self.intercell_spacing.height;
        let height = (self.number_of_rows as f64) * row_spacing + self.vertical_padding;
        PopoverSize::new(width, height)
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView visibleContentHeight]`.
    pub fn visible_content_height(&self) -> f64 {
        let count = self.number_of_rows;
        let row_spacing = self.row_height + self.intercell_spacing.height;
        let hidden_rows = count.saturating_sub(count.min(MAXIMUM_VISIBLE_ROWS));
        // The table's fitting height includes AppKit's padding around the rows.
        self.fitting_size().height - (hidden_rows as f64) * row_spacing
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView keyDown:]`.
    ///
    /// Activates the current `action` on `target` when `Return` (`\r`) or
    /// `Enter` (`\u{0003}`) is pressed and a valid row is selected.
    pub fn key_down(&mut self, event: &PopoverKeyEvent) -> KeyDownOutcome {
        let mut chars = event.characters_ignoring_modifiers.chars();
        let single_char = match (chars.next(), chars.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        };
        let activate = matches!(
            single_char,
            Some(NS_CARRIAGE_RETURN_CHARACTER) | Some(NS_ENTER_CHARACTER)
        );
        if activate {
            if let Some(selected_row) = self.selected_row {
                self.action_send_count += 1;
                return KeyDownOutcome::ActionSent {
                    selected_row,
                    action: self.action.clone(),
                    target: self.target.clone(),
                };
            }
        }
        KeyDownOutcome::ForwardedToSuper
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_name_and_time_columns_with_expected_layout() {
        let table = VLCPlaybackPopoverTableView::with_name_and_time_columns(
            "ChapterNameColumn",
            "ChapterTimeColumn",
        );

        assert!(!table.has_header_view);
        assert_eq!(table.background_color, PopoverColor::Clear);
        assert_eq!(table.autoresizing_mask, ViewAutoresizingMask::WIDTH_SIZABLE);
        assert_eq!(
            table.column_autoresizing_style,
            ColumnAutoresizingStyle::FirstColumnOnly
        );
        assert_eq!(table.row_height, 24.0);
        assert_eq!(table.columns.len(), 2);

        let name_col = &table.columns[0];
        assert_eq!(name_col.identifier, "ChapterNameColumn");
        assert_eq!(name_col.title, "Name");
        assert!(!name_col.editable);
        assert_eq!(name_col.width, 220.0);
        assert_eq!(name_col.resizing_mask, ColumnResizingMask::AUTORESIZING);
        assert_eq!(
            name_col.data_cell.line_break_mode,
            LineBreakMode::ByTruncatingTail
        );

        let time_col = &table.columns[1];
        assert_eq!(time_col.identifier, "ChapterTimeColumn");
        assert_eq!(time_col.title, "Time");
        assert!(!time_col.editable);
        assert_eq!(time_col.width, 76.0);
        assert_eq!(time_col.resizing_mask, ColumnResizingMask::NO_RESIZING);
        assert_eq!(time_col.data_cell.alignment, TextAlignment::Right);
    }

    #[test]
    fn wrap_in_scroll_view_configures_scrollers_and_document_view() {
        let table = VLCPlaybackPopoverTableView::with_name_and_time_columns("name", "time");
        let scroll = table.wrap_in_scroll_view();

        assert!(!scroll.draws_background);
        assert!(scroll.has_vertical_scroller);
        assert!(scroll.autohides_scrollers);
        assert_eq!(scroll.document_view, table);
    }

    #[test]
    fn visible_content_height_clamps_rows_above_maximum() {
        let mut table = VLCPlaybackPopoverTableView::with_name_and_time_columns("name", "time");
        table.intercell_spacing = PopoverSize::new(3.0, 2.0);
        table.vertical_padding = 4.0;
        let row_spacing = table.row_height + table.intercell_spacing.height; // 26.0

        table.number_of_rows = 5;
        assert_eq!(table.visible_content_height(), 5.0 * row_spacing + 4.0);

        table.number_of_rows = MAXIMUM_VISIBLE_ROWS;
        assert_eq!(
            table.visible_content_height(),
            (MAXIMUM_VISIBLE_ROWS as f64) * row_spacing + 4.0
        );

        table.number_of_rows = 20;
        assert_eq!(
            table.visible_content_height(),
            (MAXIMUM_VISIBLE_ROWS as f64) * row_spacing + 4.0
        );
    }

    #[test]
    fn key_down_triggers_action_only_on_return_or_enter_with_selection() {
        let mut table = VLCPlaybackPopoverTableView::with_name_and_time_columns("name", "time");
        table.action = Some("selectRow:".to_string());
        table.target = Some("PopoverController".to_string());

        // No selection -> forwards to super even on Return.
        let outcome = table.key_down(&PopoverKeyEvent::new("\r"));
        assert_eq!(outcome, KeyDownOutcome::ForwardedToSuper);
        assert_eq!(table.action_send_count, 0);

        table.selected_row = Some(3);

        // Non-activation key -> forwards to super.
        assert_eq!(
            table.key_down(&PopoverKeyEvent::new("a")),
            KeyDownOutcome::ForwardedToSuper
        );
        // Multi-char string -> length != 1, forwards to super.
        assert_eq!(
            table.key_down(&PopoverKeyEvent::new("\r\n")),
            KeyDownOutcome::ForwardedToSuper
        );
        assert_eq!(table.action_send_count, 0);

        // Carriage return activates.
        assert_eq!(
            table.key_down(&PopoverKeyEvent::new("\r")),
            KeyDownOutcome::ActionSent {
                selected_row: 3,
                action: Some("selectRow:".to_string()),
                target: Some("PopoverController".to_string()),
            }
        );
        assert_eq!(table.action_send_count, 1);

        // Enter key (\u{0003}) activates.
        assert_eq!(
            table.key_down(&PopoverKeyEvent::new("\u{0003}")),
            KeyDownOutcome::ActionSent {
                selected_row: 3,
                action: Some("selectRow:".to_string()),
                target: Some("PopoverController".to_string()),
            }
        );
        assert_eq!(table.action_send_count, 2);
    }
}
