//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCErrorWindowController.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/VLCErrorWindowController.m`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GPL-2.0-or-later (and compatible LGPL-2.1-or-later project provenance)

#[allow(unused_imports)]
use crate::prelude::*;
use std::ops::Range;

/// Nib resource name passed to `initWithWindowNibName:` upstream.
pub const ERROR_PANEL_NIB_NAME: &str = "ErrorPanel";

/// Default window title set in `windowDidLoad`.
pub const WINDOW_TITLE: &str = "Errors and Warnings";

/// Default cleanup button title set in `windowDidLoad`.
pub const CLEANUP_BUTTON_TITLE: &str = "Clean up";

/// Table column identifier for the formatted error message column.
pub const COLUMN_ID_ERROR_MSG: &str = "error_msg";

/// Table column identifier for the alert icon column.
pub const COLUMN_ID_ICON: &str = "icon";

/// System font size used for error entries (`[NSFont systemFontOfSize:11]`).
pub const ERROR_FONT_SIZE: f32 = 11.0;

/// Four-character HFS type code for `kAlertStopIcon` (`'stop'`).
pub const ALERT_STOP_ICON_HFS_CODE: u32 = u32::from_be_bytes(*b"stop");

/// User interface layout direction mirroring `NSUserInterfaceLayoutDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Font specification mirroring `NSFont` attributes applied to error messages.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FontSpec {
    pub size: f32,
    pub bold: bool,
}

impl FontSpec {
    /// Regular system font (`[NSFont systemFontOfSize:size]`).
    pub const fn system(size: f32) -> Self {
        Self { size, bold: false }
    }

    /// Bold system font (`[NSFont boldSystemFontOfSize:size]`).
    pub const fn bold_system(size: f32) -> Self {
        Self { size, bold: true }
    }
}

/// A styled font range within an [`AttributedString`].
#[derive(Debug, Clone, PartialEq)]
pub struct FontAttributeRun {
    pub range: Range<usize>,
    pub font: FontSpec,
}

/// Pure-Rust representation of `NSMutableAttributedString` for error entries.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributedString {
    text: String,
    base_font: FontSpec,
    runs: Vec<FontAttributeRun>,
}

impl AttributedString {
    /// Creates a new attributed string with a base font applied across the entire text.
    pub fn new(text: impl Into<String>, base_font: FontSpec) -> Self {
        Self {
            text: text.into(),
            base_font,
            runs: Vec::new(),
        }
    }

    /// Returns the underlying plain text (`title\nmessage`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the base font applied to un-overridden ranges.
    pub fn base_font(&self) -> FontSpec {
        self.base_font
    }

    /// Returns the explicit font attribute overrides in insertion order.
    pub fn attribute_runs(&self) -> &[FontAttributeRun] {
        &self.runs
    }

    /// Applies a font attribute over `range`, matching `addAttribute:NSFontAttributeName value:range:`.
    pub fn add_font_attribute(&mut self, range: Range<usize>, font: FontSpec) -> VlcResult<()> {
        if range.start > range.end
            || range.end > self.text.len()
            || !self.text.is_char_boundary(range.start)
            || !self.text.is_char_boundary(range.end)
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid attribute range {}..{} for text length {}",
                range.start,
                range.end,
                self.text.len()
            )));
        }
        self.runs.push(FontAttributeRun { range, font });
        Ok(())
    }

    /// Resolves the effective font at byte offset `index`, or `None` if out of bounds.
    pub fn font_at(&self, index: usize) -> Option<FontSpec> {
        if index >= self.text.len() {
            return None;
        }
        for run in self.runs.iter().rev() {
            if run.range.contains(&index) {
                return Some(run.font);
            }
        }
        Some(self.base_font)
    }
}

/// Icon representation mirroring `[NSWorkspace iconForFileType:NSFileTypeForHFSTypeCode(kAlertStopIcon)]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ErrorIcon {
    AlertStop,
}

impl ErrorIcon {
    /// Returns the classic HFS type code associated with this icon.
    pub const fn hfs_type_code(self) -> u32 {
        match self {
            Self::AlertStop => ALERT_STOP_ICON_HFS_CODE,
        }
    }
}

/// Value returned by `tableView:objectValueForTableColumn:row:`.
#[derive(Debug, Clone, PartialEq)]
pub enum TableCellValue {
    ErrorMessage(AttributedString),
    Icon(ErrorIcon),
    EmptyString,
}

/// Descriptor for a column in the error table (`NSTableColumn`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ErrorTableColumn {
    pub identifier: String,
}

impl ErrorTableColumn {
    /// Creates a new column with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Pure-Rust state and controller logic mirroring `VLCErrorWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcErrorWindowController {
    window_nib_name: String,
    window_title: String,
    cleanup_button_title: String,
    columns: Vec<ErrorTableColumn>,
    errors: Vec<AttributedString>,
    icons: Vec<ErrorIcon>,
    reload_count: u64,
    loaded: bool,
}

impl Default for VlcErrorWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcErrorWindowController {
    /// Initializes a controller configured with `"ErrorPanel"` and empty data sources.
    pub fn new() -> Self {
        Self {
            window_nib_name: ERROR_PANEL_NIB_NAME.to_string(),
            window_title: String::new(),
            cleanup_button_title: String::new(),
            columns: vec![
                ErrorTableColumn::new(COLUMN_ID_ICON),
                ErrorTableColumn::new(COLUMN_ID_ERROR_MSG),
            ],
            errors: Vec::new(),
            icons: Vec::new(),
            reload_count: 0,
            loaded: false,
        }
    }

    /// Returns the window nib name (`"ErrorPanel"`).
    pub fn window_nib_name(&self) -> &str {
        &self.window_nib_name
    }

    /// Returns the current window title.
    pub fn window_title(&self) -> &str {
        &self.window_title
    }

    /// Returns the current cleanup button title.
    pub fn cleanup_button_title(&self) -> &str {
        &self.cleanup_button_title
    }

    /// Returns whether `window_did_load` has been executed.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Returns the ordered table columns.
    pub fn columns(&self) -> &[ErrorTableColumn] {
        &self.columns
    }

    /// Returns the stored error entries.
    pub fn errors(&self) -> &[AttributedString] {
        &self.errors
    }

    /// Returns the stored error icons.
    pub fn icons(&self) -> &[ErrorIcon] {
        &self.icons
    }

    /// Returns the number of times `reloadData` has been invoked on the error table.
    pub fn reload_count(&self) -> u64 {
        self.reload_count
    }

    /// Mirrors `- (void)windowDidLoad`: sets localized titles and reorders columns for RTL layouts.
    pub fn window_did_load(&mut self, layout_direction: LayoutDirection) {
        self.window_title = WINDOW_TITLE.to_string();
        self.cleanup_button_title = CLEANUP_BUTTON_TITLE.to_string();

        if layout_direction == LayoutDirection::RightToLeft {
            let _ = self.move_column(0, 1);
        }

        self.loaded = true;
    }

    /// Moves a column from `from_index` to `to_index`, mirroring `[NSTableView moveColumn:toColumn:]`.
    pub fn move_column(&mut self, from_index: usize, to_index: usize) -> VlcResult<()> {
        if from_index >= self.columns.len() || to_index >= self.columns.len() {
            return Err(VlcError::InvalidArg(format!(
                "column move {from_index} -> {to_index} out of bounds for {} columns",
                self.columns.len()
            )));
        }
        if from_index != to_index {
            let col = self.columns.remove(from_index);
            self.columns.insert(to_index, col);
        }
        Ok(())
    }

    /// Mirrors `- (void)addError:(NSString *)title withMsg:(NSString *)message`.
    ///
    /// Formats `"{title}\n{message}"` with 11pt system font, bolds `0..title.len()`,
    /// appends `ErrorIcon::AlertStop`, and reloads the table.
    pub fn add_error(&mut self, title: &str, message: &str) {
        let combined = format!("{title}\n{message}");
        let mut our_error = AttributedString::new(combined, FontSpec::system(ERROR_FONT_SIZE));
        let _ = our_error.add_font_attribute(0..title.len(), FontSpec::bold_system(ERROR_FONT_SIZE));

        self.errors.push(our_error);
        self.icons.push(ErrorIcon::AlertStop);
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Mirrors `-(IBAction)cleanupTable:(id)sender`.
    pub fn cleanup_table(&mut self) {
        self.errors.clear();
        self.icons.clear();
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Mirrors `- (NSInteger)numberOfRowsInTableView:(NSTableView *)theDataTable`.
    pub fn number_of_rows(&self) -> usize {
        self.errors.len()
    }

    /// Mirrors `- (id)tableView:(NSTableView *)theDataTable objectValueForTableColumn:row:`.
    ///
    /// Returns [`TableCellValue::ErrorMessage`] for `"error_msg"`, [`TableCellValue::Icon`]
    /// for `"icon"`, and [`TableCellValue::EmptyString`] for any other column identifier.
    pub fn object_value_for_column(&self, column_id: &str, row: usize) -> VlcResult<TableCellValue> {
        if column_id == COLUMN_ID_ERROR_MSG {
            let err = self.errors.get(row).ok_or_else(|| {
                VlcError::InvalidArg(format!("row {row} out of bounds ({})", self.errors.len()))
            })?;
            return Ok(TableCellValue::ErrorMessage(err.clone()));
        }

        if column_id == COLUMN_ID_ICON {
            let icon = self.icons.get(row).ok_or_else(|| {
                VlcError::InvalidArg(format!("row {row} out of bounds ({})", self.icons.len()))
            })?;
            return Ok(TableCellValue::Icon(*icon));
        }

        Ok(TableCellValue::EmptyString)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_window_did_load_ltr_and_rtl() {
        let mut ltr = VlcErrorWindowController::new();
        assert_eq!(ltr.window_nib_name(), ERROR_PANEL_NIB_NAME);
        assert!(!ltr.is_loaded());
        assert_eq!(ltr.number_of_rows(), 0);

        ltr.window_did_load(LayoutDirection::LeftToRight);
        assert!(ltr.is_loaded());
        assert_eq!(ltr.window_title(), "Errors and Warnings");
        assert_eq!(ltr.cleanup_button_title(), "Clean up");
        assert_eq!(ltr.columns()[0].identifier, COLUMN_ID_ICON);
        assert_eq!(ltr.columns()[1].identifier, COLUMN_ID_ERROR_MSG);

        let mut rtl = VlcErrorWindowController::new();
        rtl.window_did_load(LayoutDirection::RightToLeft);
        assert_eq!(rtl.columns()[0].identifier, COLUMN_ID_ERROR_MSG);
        assert_eq!(rtl.columns()[1].identifier, COLUMN_ID_ICON);
    }

    #[test]
    fn add_error_formats_title_bold_and_body_regular() {
        let mut ctrl = VlcErrorWindowController::new();
        ctrl.add_error("Codec error", "Unsupported pixel format");

        assert_eq!(ctrl.number_of_rows(), 1);
        assert_eq!(ctrl.reload_count(), 1);

        let msg_cell = ctrl
            .object_value_for_column(COLUMN_ID_ERROR_MSG, 0)
            .expect("row 0 exists");
        match msg_cell {
            TableCellValue::ErrorMessage(attr) => {
                assert_eq!(attr.text(), "Codec error\nUnsupported pixel format");
                assert_eq!(attr.base_font(), FontSpec::system(11.0));
                assert_eq!(attr.font_at(0), Some(FontSpec::bold_system(11.0)));
                assert_eq!(
                    attr.font_at("Codec error".len() - 1),
                    Some(FontSpec::bold_system(11.0))
                );
                assert_eq!(
                    attr.font_at("Codec error".len() + 1),
                    Some(FontSpec::system(11.0))
                );
            }
            other => panic!("expected ErrorMessage, got {other:?}"),
        }

        let icon_cell = ctrl
            .object_value_for_column(COLUMN_ID_ICON, 0)
            .expect("row 0 icon exists");
        assert_eq!(icon_cell, TableCellValue::Icon(ErrorIcon::AlertStop));
        assert_eq!(ErrorIcon::AlertStop.hfs_type_code(), u32::from_be_bytes(*b"stop"));
    }

    #[test]
    fn unknown_column_returns_empty_and_cleanup_clears_all() {
        let mut ctrl = VlcErrorWindowController::new();
        ctrl.add_error("Title A", "Detail A");
        ctrl.add_error("Title B", "Detail B");
        assert_eq!(ctrl.number_of_rows(), 2);
        assert_eq!(ctrl.reload_count(), 2);

        let unknown = ctrl
            .object_value_for_column("other_col", 0)
            .expect("unknown column returns empty string");
        assert_eq!(unknown, TableCellValue::EmptyString);

        assert!(ctrl.object_value_for_column(COLUMN_ID_ERROR_MSG, 2).is_err());

        ctrl.cleanup_table();
        assert_eq!(ctrl.number_of_rows(), 0);
        assert!(ctrl.errors().is_empty());
        assert!(ctrl.icons().is_empty());
        assert_eq!(ctrl.reload_count(), 3);
    }

    #[test]
    fn attribute_range_validation_and_utf8_boundaries() {
        let mut attr = AttributedString::new("Héllo\nWorld", FontSpec::system(11.0));
        assert!(attr.add_font_attribute(0..2, FontSpec::bold_system(11.0)).is_err());
        assert!(attr.add_font_attribute(0..6, FontSpec::bold_system(11.0)).is_ok());
        assert_eq!(attr.font_at(0), Some(FontSpec::bold_system(11.0)));
        assert_eq!(attr.font_at(7), Some(FontSpec::system(11.0)));
        assert_eq!(attr.font_at(100), None);
    }
}
