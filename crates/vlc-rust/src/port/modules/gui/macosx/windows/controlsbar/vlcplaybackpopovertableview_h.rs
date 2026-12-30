//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.h`
//! from `videolan/vlc`.
//!
//! Upstream header:
//! - Path: `modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later, within VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Upstream Objective-C declaration (`NS_ASSUME_NONNULL_BEGIN` .. `NS_ASSUME_NONNULL_END`):
//! ```objc
//! @interface VLCPlaybackPopoverTableView : NSTableView
//!
//! - (instancetype)initWithNameColumn:(NSUserInterfaceItemIdentifier)nameIdentifier
//!                         timeColumn:(NSUserInterfaceItemIdentifier)timeIdentifier;
//! - (NSScrollView *)wrapInScrollView;
//! - (CGFloat)visibleContentHeight;
//!
//! @end
//! ```

use crate::prelude::*;

/// Upstream VLC source path for this header.
pub const UPSTREAM_HEADER_PATH: &str =
    "modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.h";

/// Maximum number of table rows shown without vertical scrolling (`visibleContentHeight`).
pub const MAXIMUM_VISIBLE_ROWS: usize = 12;

/// Default row height in points matching `VLCUIUnits.playbackPopoverRowHeight`.
pub const DEFAULT_ROW_HEIGHT: f64 = 24.0;

/// Default intercell vertical spacing in points (`NSTableView.intercellSpacing.height`).
pub const DEFAULT_INTERCELL_SPACING_HEIGHT: f64 = 2.0;

/// Default width in points for the name column (`VLCUIUnits.playbackPopoverNameColumnWidth`).
pub const DEFAULT_NAME_COLUMN_WIDTH: f64 = 200.0;

/// Default width in points for the time column (`VLCUIUnits.playbackPopoverTimeColumnWidth`).
pub const DEFAULT_TIME_COLUMN_WIDTH: f64 = 64.0;

/// Default localized/display title for the name column (`_NS("Name")`).
pub const NAME_COLUMN_TITLE: &str = "Name";

/// Default localized/display title for the time column (`_NS("Time")`).
pub const TIME_COLUMN_TITLE: &str = "Time";

/// Column resizing behavior corresponding to `NSTableColumnResizingOptions`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ColumnResizingMask {
    /// Column resizes automatically with the table (`NSTableColumnAutoresizingMask`).
    Autoresizing,
    /// Column maintains a fixed width (`NSTableColumnNoResizing`).
    NoResizing,
}

/// Table column autoresizing policy corresponding to `NSTableViewColumnAutoresizingStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColumnAutoresizingStyle {
    /// Only the first column grows or shrinks (`NSTableViewFirstColumnOnlyAutoresizingStyle`).
    #[default]
    FirstColumnOnly,
}

/// Text truncation / wrapping policy corresponding to `NSLineBreakMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LineBreakMode {
    /// Truncates overflow with an ellipsis at the end (`NSLineBreakByTruncatingTail`).
    #[default]
    ByTruncatingTail,
    /// Wraps at word boundaries.
    ByWordWrapping,
    /// Clips text at the cell bounds.
    ByClipping,
}

/// Text alignment corresponding to `NSTextAlignment`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TextAlignment {
    #[default]
    Natural,
    Left,
    Right,
    Center,
}

/// Configuration for a single `NSTableColumn` inside [`VlcPlaybackPopoverTableView`].
#[derive(Debug, Clone, PartialEq)]
pub struct TableColumnConfig {
    /// Non-null `NSUserInterfaceItemIdentifier`.
    pub identifier: String,
    /// Column header title.
    pub title: String,
    /// Whether cells in this column are inline-editable.
    pub editable: bool,
    /// Column width in points.
    pub width: f64,
    /// Column resizing mask.
    pub resizing_mask: ColumnResizingMask,
    /// Cell line-break behavior.
    pub line_break_mode: LineBreakMode,
    /// Cell text alignment.
    pub alignment: TextAlignment,
}

/// Row model displayed by a playback popover table (chapter, bookmark, or item + timestamp).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackPopoverRow {
    pub name: String,
    pub time: VlcTick,
}

impl PlaybackPopoverRow {
    /// Creates a new popover table row with a display name and timestamp tick.
    pub fn new(name: impl Into<String>, time: VlcTick) -> Self {
        Self {
            name: name.into(),
            time,
        }
    }
}

/// Pure-Rust representation of the configured `NSScrollView` returned by
/// `-[VLCPlaybackPopoverTableView wrapInScrollView]`.
#[derive(Debug, Clone, PartialEq)]
pub struct PopoverScrollView {
    /// Mirrors `scrollView.drawsBackground = NO`.
    pub draws_background: bool,
    /// Mirrors `scrollView.hasVerticalScroller = YES`.
    pub has_vertical_scroller: bool,
    /// Mirrors `scrollView.autohidesScrollers = YES`.
    pub autohides_scrollers: bool,
    /// Hosted `documentView` table.
    pub document_view: VlcPlaybackPopoverTableView,
}

/// Pure-Rust representation of `@interface VLCPlaybackPopoverTableView : NSTableView`.
///
/// Models the two-column (name + right-aligned time) borderless popover table view,
/// scroll-view wrapping configuration, and capped visible height calculation.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackPopoverTableView {
    has_header_view: bool,
    transparent_background: bool,
    width_sizable: bool,
    column_autoresizing_style: ColumnAutoresizingStyle,
    row_height: f64,
    intercell_spacing_height: f64,
    vertical_padding: f64,
    columns: Vec<TableColumnConfig>,
    rows: Vec<PlaybackPopoverRow>,
    selected_row: Option<usize>,
}

impl VlcPlaybackPopoverTableView {
    /// Mirrors `-[VLCPlaybackPopoverTableView initWithNameColumn:timeColumn:]`.
    ///
    /// Both `name_identifier` and `time_identifier` are `NS_ASSUME_NONNULL` identifiers
    /// and must be non-empty, non-whitespace strings.
    pub fn init_with_name_column(
        name_identifier: impl Into<String>,
        time_identifier: impl Into<String>,
    ) -> VlcResult<Self> {
        let name_identifier = name_identifier.into();
        let time_identifier = time_identifier.into();
        if name_identifier.trim().is_empty() || time_identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "nameIdentifier and timeIdentifier must not be empty".to_string(),
            ));
        }
        if name_identifier == time_identifier {
            return Err(VlcError::InvalidArg(
                "nameIdentifier and timeIdentifier must be distinct".to_string(),
            ));
        }

        let name_column = TableColumnConfig {
            identifier: name_identifier,
            title: NAME_COLUMN_TITLE.to_string(),
            editable: false,
            width: DEFAULT_NAME_COLUMN_WIDTH,
            resizing_mask: ColumnResizingMask::Autoresizing,
            line_break_mode: LineBreakMode::ByTruncatingTail,
            alignment: TextAlignment::Natural,
        };

        let time_column = TableColumnConfig {
            identifier: time_identifier,
            title: TIME_COLUMN_TITLE.to_string(),
            editable: false,
            width: DEFAULT_TIME_COLUMN_WIDTH,
            resizing_mask: ColumnResizingMask::NoResizing,
            line_break_mode: LineBreakMode::ByTruncatingTail,
            alignment: TextAlignment::Right,
        };

        Ok(Self {
            has_header_view: false,
            transparent_background: true,
            width_sizable: true,
            column_autoresizing_style: ColumnAutoresizingStyle::FirstColumnOnly,
            row_height: DEFAULT_ROW_HEIGHT,
            intercell_spacing_height: DEFAULT_INTERCELL_SPACING_HEIGHT,
            vertical_padding: 0.0,
            columns: vec![name_column, time_column],
            rows: Vec::new(),
            selected_row: None,
        })
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView wrapInScrollView]`.
    ///
    /// Wraps this table view in a transparent scroll view with auto-hiding vertical scrollers.
    pub fn wrap_in_scroll_view(self) -> PopoverScrollView {
        PopoverScrollView {
            draws_background: false,
            has_vertical_scroller: true,
            autohides_scrollers: true,
            document_view: self,
        }
    }

    /// Mirrors `-[VLCPlaybackPopoverTableView visibleContentHeight]`.
    ///
    /// Caps the visible content height to at most [`MAXIMUM_VISIBLE_ROWS`] (12) rows,
    /// subtracting hidden row heights (`row_height + intercell_spacing_height`) from
    /// the table's total fitting height.
    pub fn visible_content_height(&self) -> f64 {
        let count = self.rows.len();
        let row_spacing = self.row_spacing();
        let hidden_rows = count - count.min(MAXIMUM_VISIBLE_ROWS);
        (self.fitting_height() - (hidden_rows as f64) * row_spacing).max(0.0)
    }

    /// Returns the total fitting height of all rows plus AppKit vertical padding.
    pub fn fitting_height(&self) -> f64 {
        (self.rows.len() as f64) * self.row_spacing() + self.vertical_padding
    }

    /// Returns the effective per-row stride (`row_height + intercell_spacing_height`).
    pub fn row_spacing(&self) -> f64 {
        self.row_height + self.intercell_spacing_height
    }

    /// Returns `false` because `headerView` is explicitly cleared (`nil`).
    pub const fn has_header_view(&self) -> bool {
        self.has_header_view
    }

    /// Returns `true` when the table background is transparent (`NSColor.clearColor`).
    pub const fn is_transparent_background(&self) -> bool {
        self.transparent_background
    }

    /// Returns `true` when horizontal autoresizing (`NSViewWidthSizable`) is enabled.
    pub const fn is_width_sizable(&self) -> bool {
        self.width_sizable
    }

    /// Returns the column autoresizing style.
    pub const fn column_autoresizing_style(&self) -> ColumnAutoresizingStyle {
        self.column_autoresizing_style
    }

    /// Returns the configured row height in points.
    pub const fn row_height(&self) -> f64 {
        self.row_height
    }

    /// Sets a positive, finite row height in points.
    pub fn set_row_height(&mut self, height: f64) -> VlcResult<()> {
        if !height.is_finite() || height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "row_height must be a positive finite value".to_string(),
            ));
        }
        self.row_height = height;
        Ok(())
    }

    /// Returns the intercell vertical spacing in points.
    pub const fn intercell_spacing_height(&self) -> f64 {
        self.intercell_spacing_height
    }

    /// Sets non-negative, finite intercell vertical spacing in points.
    pub fn set_intercell_spacing_height(&mut self, spacing: f64) -> VlcResult<()> {
        if !spacing.is_finite() || spacing < 0.0 {
            return Err(VlcError::InvalidArg(
                "intercell_spacing_height must be a non-negative finite value".to_string(),
            ));
        }
        self.intercell_spacing_height = spacing;
        Ok(())
    }

    /// Sets non-negative, finite vertical padding around rows.
    pub fn set_vertical_padding(&mut self, padding: f64) -> VlcResult<()> {
        if !padding.is_finite() || padding < 0.0 {
            return Err(VlcError::InvalidArg(
                "vertical_padding must be a non-negative finite value".to_string(),
            ));
        }
        self.vertical_padding = padding;
        Ok(())
    }

    /// Returns the configured table columns (`[nameColumn, timeColumn]`).
    pub fn columns(&self) -> &[TableColumnConfig] {
        &self.columns
    }

    /// Returns the name column configuration.
    pub fn name_column(&self) -> &TableColumnConfig {
        &self.columns[0]
    }

    /// Returns the time column configuration.
    pub fn time_column(&self) -> &TableColumnConfig {
        &self.columns[1]
    }

    /// Returns the number of rows currently in the table.
    pub fn number_of_rows(&self) -> usize {
        self.rows.len()
    }

    /// Returns the table rows.
    pub fn rows(&self) -> &[PlaybackPopoverRow] {
        &self.rows
    }

    /// Replaces the table rows and clears any out-of-bounds selection.
    pub fn set_rows(&mut self, rows: Vec<PlaybackPopoverRow>) {
        self.rows = rows;
        if let Some(idx) = self.selected_row
            && idx >= self.rows.len()
        {
            self.selected_row = None;
        }
    }

    /// Appends a single row to the table.
    pub fn push_row(&mut self, row: PlaybackPopoverRow) {
        self.rows.push(row);
    }

    /// Selects a row by index, returning an error if out of bounds.
    pub fn select_row(&mut self, index: Option<usize>) -> VlcResult<()> {
        if let Some(idx) = index
            && idx >= self.rows.len()
        {
            return Err(VlcError::InvalidArg(format!(
                "row index {idx} out of bounds for {} rows",
                self.rows.len()
            )));
        }
        self.selected_row = index;
        Ok(())
    }

    /// Returns the index of the currently selected row, if any.
    pub const fn selected_row(&self) -> Option<usize> {
        self.selected_row
    }

    /// Returns the currently selected row when activated (e.g. Return/Enter key).
    pub fn activated_row(&self) -> Option<&PlaybackPopoverRow> {
        self.selected_row.and_then(|idx| self.rows.get(idx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_columns_and_rejects_invalid_identifiers() {
        let table = VlcPlaybackPopoverTableView::init_with_name_column("name-col", "time-col")
            .expect("valid identifiers");

        assert!(!table.has_header_view());
        assert!(table.is_transparent_background());
        assert!(table.is_width_sizable());
        assert_eq!(
            table.column_autoresizing_style(),
            ColumnAutoresizingStyle::FirstColumnOnly
        );
        assert_eq!(table.columns().len(), 2);

        let name_col = table.name_column();
        assert_eq!(name_col.identifier, "name-col");
        assert_eq!(name_col.title, NAME_COLUMN_TITLE);
        assert!(!name_col.editable);
        assert_eq!(name_col.resizing_mask, ColumnResizingMask::Autoresizing);
        assert_eq!(name_col.line_break_mode, LineBreakMode::ByTruncatingTail);

        let time_col = table.time_column();
        assert_eq!(time_col.identifier, "time-col");
        assert_eq!(time_col.title, TIME_COLUMN_TITLE);
        assert!(!time_col.editable);
        assert_eq!(time_col.resizing_mask, ColumnResizingMask::NoResizing);
        assert_eq!(time_col.alignment, TextAlignment::Right);

        assert!(matches!(
            VlcPlaybackPopoverTableView::init_with_name_column("  ", "time-col"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcPlaybackPopoverTableView::init_with_name_column("name-col", ""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcPlaybackPopoverTableView::init_with_name_column("same", "same"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn wraps_in_transparent_autohiding_scroll_view() {
        let mut table = VlcPlaybackPopoverTableView::init_with_name_column("name", "time")
            .expect("valid identifiers");
        table.push_row(PlaybackPopoverRow::new("Chapter 1", vlc_tick_from_sec(12)));

        let scroll_view = table.wrap_in_scroll_view();
        assert!(!scroll_view.draws_background);
        assert!(scroll_view.has_vertical_scroller);
        assert!(scroll_view.autohides_scrollers);
        assert_eq!(scroll_view.document_view.number_of_rows(), 1);
    }

    #[test]
    fn visible_content_height_caps_at_maximum_visible_rows() {
        let mut table = VlcPlaybackPopoverTableView::init_with_name_column("name", "time")
            .expect("valid identifiers");
        table
            .set_vertical_padding(4.0)
            .expect("valid vertical padding");

        assert_eq!(table.visible_content_height(), 4.0);

        let stride = table.row_spacing();
        let five_rows: Vec<_> = (0..5)
            .map(|i| PlaybackPopoverRow::new(format!("Item {i}"), vlc_tick_from_sec(i)))
            .collect();
        table.set_rows(five_rows);
        assert!((table.visible_content_height() - (5.0 * stride + 4.0)).abs() < 1e-9);

        let twenty_rows: Vec<_> = (0..20)
            .map(|i| PlaybackPopoverRow::new(format!("Item {i}"), vlc_tick_from_sec(i)))
            .collect();
        table.set_rows(twenty_rows);
        let expected_capped = (MAXIMUM_VISIBLE_ROWS as f64) * stride + 4.0;
        assert!((table.visible_content_height() - expected_capped).abs() < 1e-9);
    }

    #[test]
    fn row_selection_and_activation_bounds_checked() {
        let mut table = VlcPlaybackPopoverTableView::init_with_name_column("name", "time")
            .expect("valid identifiers");
        table.set_rows(vec![
            PlaybackPopoverRow::new("Intro", VLC_TICK_0),
            PlaybackPopoverRow::new("Chorus", vlc_tick_from_sec(45)),
        ]);

        assert_eq!(table.activated_row(), None);
        table.select_row(Some(1)).expect("index 1 is valid");
        assert_eq!(table.selected_row(), Some(1));
        assert_eq!(
            table.activated_row().map(|r| r.name.as_str()),
            Some("Chorus")
        );

        assert!(matches!(
            table.select_row(Some(2)),
            Err(VlcError::InvalidArg(_))
        ));

        table.set_rows(vec![PlaybackPopoverRow::new("Only", VLC_TICK_0)]);
        assert_eq!(table.selected_row(), None);
        assert_eq!(
            UPSTREAM_HEADER_PATH,
            "modules/gui/macosx/windows/controlsbar/VLCPlaybackPopoverTableView.h"
        );
    }
}
