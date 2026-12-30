//! Pure-Rust port of `modules/gui/macosx/windows/extensions/VLCUIWidgets.h` from `videolan/vlc`.
//!
//! Original upstream file:
//! `modules/gui/macosx/windows/extensions/VLCUIWidgets.h`
//! Copyright (C) 2009-2015 the VideoLAN team and authors
//! Authors: Pierre d'Herbemont, Brendon Justin
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later), matching upstream VLC.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default horizontal margin between columns in `VlcDialogGridView` (points).
pub const GRID_MARGIN_X: f64 = 16.0;

/// Default vertical margin between rows in `VlcDialogGridView` (points).
pub const GRID_MARGIN_Y: f64 = 8.0;

/// Default flexible dimension used when a row or column is unconstrained.
pub const GRID_DEFAULT_FLEX_DIM: f64 = 128.0;

/// 2D point matching AppKit `NSPoint` / `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct UiPoint {
    pub x: f64,
    pub y: f64,
}

impl UiPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size matching AppKit `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct UiSize {
    pub width: f64,
    pub height: f64,
}

impl UiSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle matching AppKit `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct UiRect {
    pub origin: UiPoint,
    pub size: UiSize,
}

impl UiRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: UiPoint::new(x, y),
            size: UiSize::new(width, height),
        }
    }
}

/// View autoresizing flags mirroring `NSAutoresizingMaskOptions` used by `VLCDialogGridView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AutoresizingMask {
    /// Mirrors `NSViewWidthSizable`.
    pub width_sizable: bool,
    /// Mirrors `NSViewHeightSizable`.
    pub height_sizable: bool,
}

impl AutoresizingMask {
    pub const fn fixed() -> Self {
        Self {
            width_sizable: false,
            height_sizable: false,
        }
    }

    pub const fn flexible() -> Self {
        Self {
            width_sizable: true,
            height_sizable: true,
        }
    }
}

/// Extension dialog UI event types (`extension_dialog_event_e` from `vlc_extensions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionDialogEvent {
    Click,
    Close,
}

/// Extension widget types (`extension_widget_type_e` from `vlc_extensions.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ExtensionWidgetType {
    Label,
    Button,
    Image,
    Html,
    TextField,
    Password,
    Dropdown,
    List,
    CheckBox,
    SpinIcon,
}

/// Item entry in a dropdown or list widget (`struct extension_widget_value_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtensionWidgetValue {
    pub id: i32,
    pub text: String,
    pub selected: bool,
}

impl ExtensionWidgetValue {
    pub fn new(id: i32, text: impl Into<String>, selected: bool) -> Self {
        Self {
            id,
            text: text.into(),
            selected,
        }
    }
}

/// Extension widget descriptor (`extension_widget_t` from `vlc_extensions.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionWidget {
    pub widget_type: ExtensionWidgetType,
    pub text: Option<String>,
    pub values: Vec<ExtensionWidgetValue>,
    pub checked: bool,
    pub row: i32,
    pub column: i32,
    pub horiz_span: i32,
    pub vert_span: i32,
    pub width: i32,
    pub height: i32,
    pub hide: bool,
    pub spin_loops: i32,
    pub kill: bool,
    pub update: bool,
}

impl ExtensionWidget {
    pub fn new(widget_type: ExtensionWidgetType) -> Self {
        Self {
            widget_type,
            text: None,
            values: Vec::new(),
            checked: false,
            row: 0,
            column: 0,
            horiz_span: 1,
            vert_span: 1,
            width: 0,
            height: 0,
            hide: false,
            spin_loops: 0,
            kill: false,
            update: false,
        }
    }
}

/// Shared handle mirroring `extension_widget_t *`.
pub type ExtensionWidgetRef = Arc<Mutex<ExtensionWidget>>;

/// Extension dialog descriptor (`extension_dialog_t` from `vlc_extensions.h`).
#[derive(Debug, Clone, Default)]
pub struct ExtensionDialog {
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub widgets: Vec<ExtensionWidgetRef>,
    pub hide: bool,
    pub kill: bool,
}

impl ExtensionDialog {
    pub fn new(title: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            widgets: Vec::new(),
            hide: false,
            kill: false,
        }
    }
}

/// Shared handle mirroring `extension_dialog_t *`.
pub type ExtensionDialogRef = Arc<Mutex<ExtensionDialog>>;

/// Button widget (`VLCDialogButton : NSButton`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogButton {
    pub widget: Option<ExtensionWidgetRef>,
    pub title: String,
    pub enabled: bool,
}

impl VlcDialogButton {
    pub fn new(widget: Option<ExtensionWidgetRef>) -> Self {
        Self {
            widget,
            title: String::new(),
            enabled: true,
        }
    }
}

/// Pop-up button widget (`VLCDialogPopUpButton : NSPopUpButton`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogPopUpButton {
    pub widget: Option<ExtensionWidgetRef>,
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
}

impl VlcDialogPopUpButton {
    pub fn new(widget: Option<ExtensionWidgetRef>) -> Self {
        Self {
            widget,
            items: Vec::new(),
            selected_index: None,
        }
    }
}

/// Non-editable label widget (`VLCDialogLabel : NSTextField`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcDialogLabel {
    pub text: String,
}

impl VlcDialogLabel {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Editable text field widget (`VLCDialogTextField : NSTextField`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogTextField {
    pub widget: Option<ExtensionWidgetRef>,
    pub string_value: String,
}

impl VlcDialogTextField {
    pub fn new(widget: Option<ExtensionWidgetRef>) -> Self {
        Self {
            widget,
            string_value: String::new(),
        }
    }
}

/// Editable password text field widget (`VLCDialogSecureTextField : NSSecureTextField`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogSecureTextField {
    pub widget: Option<ExtensionWidgetRef>,
    pub string_value: String,
}

impl VlcDialogSecureTextField {
    pub fn new(widget: Option<ExtensionWidgetRef>) -> Self {
        Self {
            widget,
            string_value: String::new(),
        }
    }
}

/// Extension dialog window (`VLCDialogWindow : NSWindow`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogWindow {
    pub dialog: Option<ExtensionDialogRef>,
    pub has_lock: bool,
    pub frame: UiRect,
    pub visible: bool,
}

impl VlcDialogWindow {
    pub fn new(dialog: Option<ExtensionDialogRef>) -> Self {
        Self {
            dialog,
            has_lock: false,
            frame: UiRect::default(),
            visible: false,
        }
    }
}

/// Key-value row representation mirroring `NSDictionary<NSString *, id> *` entries in `VLCDialogList`.
pub type VlcDialogListEntry = BTreeMap<String, VlcValue>;

/// List / table view widget (`VLCDialogList : NSTableView <NSTableViewDataSource>`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogList {
    pub widget: Option<ExtensionWidgetRef>,
    pub content_array: Vec<VlcDialogListEntry>,
}

impl VlcDialogList {
    pub fn new(widget: Option<ExtensionWidgetRef>) -> Self {
        Self {
            widget,
            content_array: Vec::new(),
        }
    }

    /// Mirrors `-[VLCDialogList numberOfRowsInTableView:]`.
    pub fn number_of_rows(&self) -> usize {
        self.content_array.len()
    }

    /// Mirrors `-[VLCDialogList tableView:objectValueForTableColumn:row:]`, returning the `"text"` entry.
    pub fn object_value_for_row(&self, row_index: usize) -> Option<&VlcValue> {
        self.content_array.get(row_index)?.get("text")
    }

    /// Convenience helper returning the `"text"` value when it is a string.
    pub fn text_for_row(&self, row_index: usize) -> Option<&str> {
        match self.object_value_for_row(row_index)? {
            VlcValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Represents a child view managed by `VlcDialogGridView`.
#[derive(Debug, Clone, PartialEq)]
pub struct GridSubview {
    pub id: u64,
    pub frame: UiRect,
    pub intrinsic_size: UiSize,
    pub autoresizing_mask: AutoresizingMask,
    pub needs_display: bool,
}

impl GridSubview {
    pub fn new(id: u64, intrinsic_size: UiSize, autoresizing_mask: AutoresizingMask) -> Self {
        Self {
            id,
            frame: UiRect::new(0.0, 0.0, intrinsic_size.width, intrinsic_size.height),
            intrinsic_size,
            autoresizing_mask,
            needs_display: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct GriddedEntry {
    view: GridSubview,
    row: usize,
    column: usize,
    row_span: usize,
    col_span: usize,
}

/// Grid layout container (`VLCDialogGridView : NSView`).
#[derive(Debug, Clone, Default)]
pub struct VlcDialogGridView {
    bounds: UiRect,
    row_count: usize,
    col_count: usize,
    gridded_views: Vec<GriddedEntry>,
}

impl VlcDialogGridView {
    /// Creates an empty `VlcDialogGridView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of gridded subviews (`@property (readonly) NSUInteger numViews`).
    pub fn num_views(&self) -> usize {
        self.gridded_views.len()
    }

    /// Returns the current computed grid row count.
    pub fn row_count(&self) -> usize {
        self.row_count
    }

    /// Returns the current computed grid column count.
    pub fn col_count(&self) -> usize {
        self.col_count
    }

    /// Returns the current view bounds.
    pub fn bounds(&self) -> UiRect {
        self.bounds
    }

    /// Updates the container frame and triggers a relayout.
    pub fn set_frame(&mut self, frame: UiRect) {
        self.bounds = UiRect::new(0.0, 0.0, frame.size.width, frame.size.height);
        self.relayout();
    }

    /// Looks up a managed subview by ID.
    pub fn view(&self, view_id: u64) -> Option<&GridSubview> {
        self.gridded_views
            .iter()
            .find(|entry| entry.view.id == view_id)
            .map(|entry| &entry.view)
    }

    /// Adds a subview at the specified grid cell and span, then relayouts.
    /// Mirrors `-[VLCDialogGridView addSubview:atRow:column:rowSpan:colSpan:]`.
    pub fn add_subview(
        &mut self,
        view: GridSubview,
        row: usize,
        column: usize,
        row_span: usize,
        col_span: usize,
    ) -> VlcResult<()> {
        if row_span == 0 || col_span == 0 {
            return Err(VlcError::InvalidArg(
                "row_span and col_span must be at least 1".to_owned(),
            ));
        }

        if let Some(existing) = self
            .gridded_views
            .iter_mut()
            .find(|entry| entry.view.id == view.id)
        {
            existing.view = view;
            existing.row = row;
            existing.column = column;
            existing.row_span = row_span;
            existing.col_span = col_span;
        } else {
            self.gridded_views.push(GriddedEntry {
                view,
                row,
                column,
                row_span,
                col_span,
            });
        }

        self.recompute_count();
        self.relayout();
        Ok(())
    }

    /// Updates the placement of an existing subview (or inserts it if missing) and relayouts.
    /// Mirrors `-[VLCDialogGridView updateSubview:atRow:column:rowSpan:colSpan:]`.
    pub fn update_subview(
        &mut self,
        view: GridSubview,
        row: usize,
        column: usize,
        row_span: usize,
        col_span: usize,
    ) -> VlcResult<()> {
        if row_span == 0 || col_span == 0 {
            return Err(VlcError::InvalidArg(
                "row_span and col_span must be at least 1".to_owned(),
            ));
        }

        if let Some(existing) = self
            .gridded_views
            .iter_mut()
            .find(|entry| entry.view.id == view.id)
        {
            existing.view.intrinsic_size = view.intrinsic_size;
            existing.view.autoresizing_mask = view.autoresizing_mask;
            existing.row = row;
            existing.column = column;
            existing.row_span = row_span;
            existing.col_span = col_span;
            self.recompute_count();
            self.relayout();
            Ok(())
        } else {
            self.add_subview(view, row, column, row_span, col_span)
        }
    }

    /// Removes a subview by ID, recomputes grid counts, and relayouts remaining views.
    /// Mirrors `-[VLCDialogGridView removeSubview:]`.
    pub fn remove_subview(&mut self, view_id: u64) -> Option<GridSubview> {
        let idx = self
            .gridded_views
            .iter()
            .position(|entry| entry.view.id == view_id)?;
        let removed = self.gridded_views.remove(idx).view;
        self.recompute_count();
        self.relayout();
        Some(removed)
    }

    /// Computes the flexed minimum/fitted container size for the grid.
    /// Mirrors `-[VLCDialogGridView flexSize:]`.
    pub fn flex_size(&self, mut size: UiSize) -> UiSize {
        if self.row_count == 0 || self.col_count == 0 {
            return size;
        }

        let mut min_height = GRID_MARGIN_Y;
        let mut can_flex_height = false;
        for row in 0..self.row_count {
            let mut constrained = self.constrained_height_of_row(row);
            if constrained == 0.0 {
                can_flex_height = true;
                constrained = GRID_DEFAULT_FLEX_DIM;
            }
            min_height += constrained + GRID_MARGIN_Y;
        }

        let mut min_width = GRID_MARGIN_X;
        let mut can_flex_width = false;
        for col in 0..self.col_count {
            let mut constrained = self.constrained_width_of_column(col);
            if constrained == 0.0 {
                can_flex_width = true;
                constrained = GRID_DEFAULT_FLEX_DIM;
            }
            min_width += constrained + GRID_MARGIN_X;
        }

        if size.width < min_width {
            size.width = min_width;
        }
        if size.height < min_height {
            size.height = min_height;
        }
        if !can_flex_height {
            size.height = min_height;
        }
        if !can_flex_width {
            size.width = min_width;
        }
        size
    }

    fn recompute_count(&mut self) {
        self.row_count = 0;
        self.col_count = 0;
        for entry in &self.gridded_views {
            if entry.row + 1 > self.row_count {
                self.row_count = entry.row + 1;
            }
            if entry.column + 1 > self.col_count {
                self.col_count = entry.column + 1;
            }
        }
    }

    fn constrained_height_of_row(&self, target_row: usize) -> f64 {
        let mut height: f64 = 0.0;
        for entry in &self.gridded_views {
            if entry.row != target_row || entry.row_span != 1 {
                continue;
            }
            if entry.view.autoresizing_mask.height_sizable {
                continue;
            }
            if height < entry.view.intrinsic_size.height {
                height = entry.view.intrinsic_size.height;
            }
        }
        height
    }

    fn remaining_rows_height(&self) -> f64 {
        if self.row_count == 0 {
            return 0.0;
        }
        let mut height = GRID_MARGIN_Y;
        let mut autosized_rows = 0usize;
        for row in 0..self.row_count {
            let constrained = self.constrained_height_of_row(row);
            if constrained == 0.0 {
                autosized_rows += 1;
            }
            height += constrained + GRID_MARGIN_Y;
        }
        let mut remaining = 0.0;
        if height < self.bounds.size.height && autosized_rows > 0 {
            remaining = (self.bounds.size.height - height) / autosized_rows as f64;
        }
        remaining.max(0.0)
    }

    fn height_of_row(&self, target_row: usize) -> f64 {
        let h = self.constrained_height_of_row(target_row);
        if h == 0.0 {
            self.remaining_rows_height()
        } else {
            h
        }
    }

    fn top_of_row(&self, target_row: usize) -> f64 {
        let mut top = GRID_MARGIN_Y;
        let span = self.row_count.saturating_sub(target_row);
        for i in 1..span {
            top += self.height_of_row(self.row_count - i) + GRID_MARGIN_Y;
        }
        top
    }

    fn constrained_width_of_column(&self, target_col: usize) -> f64 {
        let mut width: f64 = 0.0;
        for entry in &self.gridded_views {
            if entry.column != target_col || entry.col_span != 1 {
                continue;
            }
            if entry.view.autoresizing_mask.width_sizable {
                return 0.0;
            }
            if width < entry.view.intrinsic_size.width {
                width = entry.view.intrinsic_size.width;
            }
        }
        width
    }

    fn remaining_column_width(&self) -> f64 {
        if self.col_count == 0 {
            return 0.0;
        }
        let mut width = GRID_MARGIN_X;
        let mut autosized_cols = 0usize;
        for col in 0..self.col_count {
            let constrained = self.constrained_width_of_column(col);
            if constrained == 0.0 {
                autosized_cols += 1;
            }
            width += constrained + GRID_MARGIN_X;
        }
        let mut remaining = 0.0;
        if width < self.bounds.size.width && autosized_cols > 0 {
            remaining = (self.bounds.size.width - width) / autosized_cols as f64;
        }
        remaining.max(0.0)
    }

    fn width_of_column(&self, target_col: usize) -> f64 {
        let w = self.constrained_width_of_column(target_col);
        if w == 0.0 {
            self.remaining_column_width()
        } else {
            w
        }
    }

    fn left_of_column(&self, target_col: usize) -> f64 {
        let mut left = GRID_MARGIN_X;
        for i in 0..target_col {
            left += self.width_of_column(i) + GRID_MARGIN_X;
        }
        left
    }

    /// Recomputes frames for all gridded subviews.
    pub fn relayout(&mut self) {
        let row_heights: Vec<f64> = (0..self.row_count)
            .map(|r| self.height_of_row(r))
            .collect();
        let col_widths: Vec<f64> = (0..self.col_count)
            .map(|c| self.width_of_column(c))
            .collect();
        let row_tops: Vec<f64> = (0..self.row_count).map(|r| self.top_of_row(r)).collect();
        let col_lefts: Vec<f64> = (0..self.col_count)
            .map(|c| self.left_of_column(c))
            .collect();

        for entry in &mut self.gridded_views {
            let mut rect = UiRect::default();

            if entry.view.autoresizing_mask.height_sizable || entry.row_span > 1 {
                let mut h = 0.0;
                for r in 0..entry.row_span {
                    let row_idx = entry.row + r;
                    if row_idx >= row_heights.len() {
                        break;
                    }
                    h += row_heights[row_idx] + GRID_MARGIN_Y;
                }
                rect.size.height = (h - GRID_MARGIN_Y).max(0.0);
            } else {
                rect.size.height = entry.view.intrinsic_size.height;
            }

            if entry.view.autoresizing_mask.width_sizable {
                let mut w = 0.0;
                for c in 0..entry.col_span {
                    let col_idx = entry.column + c;
                    if col_idx >= col_widths.len() {
                        break;
                    }
                    w += col_widths[col_idx] + GRID_MARGIN_X;
                }
                rect.size.width = (w - GRID_MARGIN_X).max(0.0);
            } else {
                rect.size.width = entry.view.intrinsic_size.width;
            }

            let row_top = row_tops.get(entry.row).copied().unwrap_or(GRID_MARGIN_Y);
            let row_height = row_heights.get(entry.row).copied().unwrap_or(0.0);
            rect.origin.y = row_top + (row_height - rect.size.height) / 2.0;
            rect.origin.x = col_lefts.get(entry.column).copied().unwrap_or(GRID_MARGIN_X);

            entry.view.frame = rect;
            entry.view.needs_display = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_and_window_bindings_preserve_state() {
        let w_btn = Arc::new(Mutex::new(ExtensionWidget::new(ExtensionWidgetType::Button)));
        let btn = VlcDialogButton::new(Some(Arc::clone(&w_btn)));
        assert!(btn.widget.is_some());
        assert!(btn.enabled);

        let w_popup = Arc::new(Mutex::new(ExtensionWidget::new(
            ExtensionWidgetType::Dropdown,
        )));
        let popup = VlcDialogPopUpButton::new(Some(w_popup));
        assert!(popup.widget.is_some());

        let label = VlcDialogLabel::new("Status:");
        assert_eq!(label.text, "Status:");

        let tf = VlcDialogTextField::new(None);
        let stf = VlcDialogSecureTextField::new(None);
        assert!(tf.widget.is_none());
        assert!(stf.widget.is_none());

        let dlg = Arc::new(Mutex::new(ExtensionDialog::new("Lua Ext", 320, 240)));
        let mut win = VlcDialogWindow::new(Some(dlg));
        assert!(!win.has_lock);
        win.has_lock = true;
        assert!(win.has_lock);
    }

    #[test]
    fn dialog_list_datasource_returns_rows_and_text() {
        let mut list = VlcDialogList::new(None);
        assert_eq!(list.number_of_rows(), 0);
        assert_eq!(list.object_value_for_row(0), None);

        let mut row0 = VlcDialogListEntry::new();
        row0.insert("text".to_owned(), VlcValue::String("First Item".to_owned()));
        row0.insert("id".to_owned(), VlcValue::Int(1));

        let mut row1 = VlcDialogListEntry::new();
        row1.insert("text".to_owned(), VlcValue::String("Second Item".to_owned()));
        row1.insert("id".to_owned(), VlcValue::Int(2));

        list.content_array.push(row0);
        list.content_array.push(row1);

        assert_eq!(list.number_of_rows(), 2);
        assert_eq!(list.text_for_row(0), Some("First Item"));
        assert_eq!(list.text_for_row(1), Some("Second Item"));
        assert_eq!(list.text_for_row(2), None);
    }

    #[test]
    fn grid_view_add_flex_size_update_and_remove() {
        let mut grid = VlcDialogGridView::new();
        assert_eq!(grid.num_views(), 0);

        let v1 = GridSubview::new(1, UiSize::new(80.0, 20.0), AutoresizingMask::fixed());
        let v2 = GridSubview::new(2, UiSize::new(120.0, 24.0), AutoresizingMask::flexible());

        grid.add_subview(v1, 0, 0, 1, 1).expect("add v1");
        grid.add_subview(v2, 1, 1, 1, 1).expect("add v2");
        assert_eq!(grid.num_views(), 2);
        assert_eq!(grid.row_count(), 2);
        assert_eq!(grid.col_count(), 2);

        // Row 0 fixed (20), Row 1 flex (128); Col 0 fixed (80), Col 1 flex (128).
        let flexed = grid.flex_size(UiSize::new(50.0, 50.0));
        assert_eq!(
            flexed,
            UiSize::new(
                GRID_MARGIN_X + 80.0 + GRID_MARGIN_X + GRID_DEFAULT_FLEX_DIM + GRID_MARGIN_X,
                GRID_MARGIN_Y + 20.0 + GRID_MARGIN_Y + GRID_DEFAULT_FLEX_DIM + GRID_MARGIN_Y,
            )
        );

        grid.set_frame(UiRect::new(0.0, 0.0, flexed.width, flexed.height));
        let laid_v2 = grid.view(2).expect("v2 present");
        assert!(laid_v2.needs_display);
        assert!((laid_v2.frame.origin.x - (GRID_MARGIN_X + 80.0 + GRID_MARGIN_X)).abs() < 1e-6);
        assert!((laid_v2.frame.size.width - GRID_DEFAULT_FLEX_DIM).abs() < 1e-6);

        let v1_moved = GridSubview::new(1, UiSize::new(100.0, 22.0), AutoresizingMask::fixed());
        grid.update_subview(v1_moved, 0, 0, 1, 1)
            .expect("update v1");
        assert_eq!(grid.view(1).expect("v1").frame.size.width, 100.0);

        assert!(grid.remove_subview(2).is_some());
        assert_eq!(grid.num_views(), 1);
        assert_eq!(grid.row_count(), 1);
        assert_eq!(grid.col_count(), 1);
    }

    #[test]
    fn grid_view_rejects_zero_spans() {
        let mut grid = VlcDialogGridView::new();
        let view = GridSubview::new(10, UiSize::new(40.0, 20.0), AutoresizingMask::fixed());
        assert!(matches!(
            grid.add_subview(view.clone(), 0, 0, 0, 1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            grid.update_subview(view, 0, 0, 1, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(grid.num_views(), 0);
    }
}
