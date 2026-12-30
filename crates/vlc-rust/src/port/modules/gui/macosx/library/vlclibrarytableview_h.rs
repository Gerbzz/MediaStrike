//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryTableView.h`
//! from `videolan/vlc`.
//!
//! Upstream header provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`), compatible with VLC's
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later` licensing.
//!
//! Declares [`VLCLibraryTableView`] (`@interface VLCLibraryTableView : NSTableView<NSMenuDelegate>`),
//! the Cocoa `NSTableView` subclass used across the macOS media library UI with
//! `NSMenuDelegate` conformance for context-menu lifecycle handling.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Two-dimensional point mirroring Cocoa `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TablePoint {
    pub x: f64,
    pub y: f64,
}

impl TablePoint {
    /// Creates a new `TablePoint` at `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Two-dimensional layout rectangle mirroring Cocoa `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct TableRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl TableRect {
    /// Creates a new `TableRect` from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the minimum X coordinate (`NSMinX`).
    pub const fn min_x(self) -> f64 {
        self.x
    }

    /// Returns `true` if `point` lies inside this rectangle (`NSPointInRect`).
    pub fn contains_point(self, point: TablePoint) -> bool {
        point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }
}

/// Table column descriptor mirroring Cocoa `NSTableColumn`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableColumn {
    pub identifier: String,
    pub width: f64,
    pub min_width: f64,
}

impl VlcLibraryTableColumn {
    /// Creates a new column with an identifier, initial width, and minimum width.
    pub fn new(identifier: impl Into<String>, width: f64, min_width: f64) -> VlcResult<Self> {
        let min_width = if min_width.is_finite() && min_width >= 0.0 {
            min_width
        } else {
            return Err(VlcError::InvalidArg(
                "column min_width must be finite and non-negative".to_string(),
            ));
        };
        let width = if width.is_finite() && width >= 0.0 {
            width.max(min_width)
        } else {
            return Err(VlcError::InvalidArg(
                "column width must be finite and non-negative".to_string(),
            ));
        };
        Ok(Self {
            identifier: identifier.into(),
            width,
            min_width,
        })
    }
}

/// Lightweight menu descriptor mirroring Cocoa `NSMenu`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryContextMenu {
    pub title: String,
    pub items: Vec<String>,
}

impl LibraryContextMenu {
    /// Creates a new menu with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }
}

/// Cocoa `NSMenuDelegate` contract adopted by `VLCLibraryTableView`.
pub trait NsMenuDelegate {
    /// Invoked before a menu is displayed so its items can be refreshed (`menuNeedsUpdate:`).
    fn menu_needs_update(&mut self, menu: &mut LibraryContextMenu);

    /// Invoked when the context menu is about to open (`menuWillOpen:`).
    fn menu_will_open(&mut self);

    /// Invoked when the context menu has closed (`menuDidClose:`).
    fn menu_did_close(&mut self);
}

/// Core AppKit `NSTableView` interface inherited by `VLCLibraryTableView`.
pub trait NsTableViewInterface: NsMenuDelegate {
    /// Returns the view bounds (`self.bounds`).
    fn bounds(&self) -> TableRect;

    /// Returns the total number of rows (`self.numberOfRows`).
    fn number_of_rows(&self) -> usize;

    /// Returns an immutable slice of table columns (`self.tableColumns`).
    fn table_columns(&self) -> &[VlcLibraryTableColumn];

    /// Returns a mutable slice of table columns.
    fn table_columns_mut(&mut self) -> &mut [VlcLibraryTableColumn];

    /// Returns the row index at `point`, or `None` if outside any row (`rowAtPoint:`).
    fn row_at_point(&self, point: TablePoint) -> Option<usize>;

    /// Returns the index of the last clicked row (`clickedRow`), or `-1` if none.
    fn clicked_row(&self) -> isize;

    /// Returns the currently selected row indices (`selectedRowIndexes`).
    fn selected_row_indexes(&self) -> &BTreeSet<usize>;

    /// Returns the frame of the cell at `(column, row)` (`frameOfCellAtColumn:row:`).
    fn frame_of_cell_at(&self, column: usize, row: usize) -> VlcResult<TableRect>;

    /// Returns the currently attached context menu (`self.menu`), if any.
    fn menu(&self) -> Option<&LibraryContextMenu>;

    /// Sets or clears the attached context menu (`setMenu:`).
    fn set_menu(&mut self, menu: Option<LibraryContextMenu>);

    /// Performs a layout pass (`-[NSTableView layout]`).
    fn layout(&mut self);
}

/// Pure-Rust representation of `@interface VLCLibraryTableView : NSTableView<NSMenuDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableView {
    pub bounds: TableRect,
    pub table_columns: Vec<VlcLibraryTableColumn>,
    pub number_of_rows: usize,
    pub row_height: f64,
    pub column_inset: f64,
    pub clicked_row: isize,
    pub selected_row_indexes: BTreeSet<usize>,
    pub menu: Option<LibraryContextMenu>,
    pub menu_open: bool,
    pub menu_update_count: u64,
    pub layout_pass_count: u64,
}

/// Exact Objective-C symbol alias for [`VlcLibraryTableView`].
#[allow(non_camel_case_types)]
pub type VLCLibraryTableView = VlcLibraryTableView;

impl Default for VlcLibraryTableView {
    fn default() -> Self {
        Self {
            bounds: TableRect::default(),
            table_columns: Vec::new(),
            number_of_rows: 0,
            row_height: 24.0,
            column_inset: 0.0,
            clicked_row: -1,
            selected_row_indexes: BTreeSet::new(),
            menu: None,
            menu_open: false,
            menu_update_count: 0,
            layout_pass_count: 0,
        }
    }
}

impl VlcLibraryTableView {
    /// Creates a new `VlcLibraryTableView` with the given view bounds.
    pub fn new(bounds: TableRect) -> Self {
        Self {
            bounds,
            ..Self::default()
        }
    }

    /// Appends a column to `table_columns`.
    pub fn add_table_column(&mut self, column: VlcLibraryTableColumn) {
        self.table_columns.push(column);
    }

    /// Updates the row count and clamps `selected_row_indexes` and `clicked_row`
    /// to valid row bounds.
    pub fn set_number_of_rows(&mut self, count: usize) {
        self.number_of_rows = count;
        self.selected_row_indexes.retain(|&idx| idx < count);
        if self.clicked_row >= 0 && (self.clicked_row as usize) >= count {
            self.clicked_row = -1;
        }
    }

    /// Sets `row_height` after validating that it is finite and strictly positive.
    pub fn set_row_height(&mut self, row_height: f64) -> VlcResult<()> {
        if !row_height.is_finite() || row_height <= 0.0 {
            return Err(VlcError::InvalidArg(
                "row_height must be finite and greater than zero".to_string(),
            ));
        }
        self.row_height = row_height;
        Ok(())
    }

    /// Selects a single row if within bounds, replacing previous selection.
    pub fn select_row(&mut self, row: usize) -> VlcResult<()> {
        if row >= self.number_of_rows {
            return Err(VlcError::InvalidArg(format!(
                "row index {row} out of range ({} rows)",
                self.number_of_rows
            )));
        }
        self.selected_row_indexes.clear();
        self.selected_row_indexes.insert(row);
        Ok(())
    }

    /// Records a click on `row` (or `-1` for empty table area).
    pub fn set_clicked_row(&mut self, row: isize) -> VlcResult<()> {
        if row < -1 || (row >= 0 && (row as usize) >= self.number_of_rows) {
            return Err(VlcError::InvalidArg(format!(
                "clicked row {row} out of range (-1..{})",
                self.number_of_rows
            )));
        }
        self.clicked_row = row;
        Ok(())
    }
}

impl NsMenuDelegate for VlcLibraryTableView {
    fn menu_needs_update(&mut self, _menu: &mut LibraryContextMenu) {
        self.menu_update_count = self.menu_update_count.saturating_add(1);
    }

    fn menu_will_open(&mut self) {
        self.menu_open = true;
    }

    fn menu_did_close(&mut self) {
        self.menu_open = false;
    }
}

impl NsTableViewInterface for VlcLibraryTableView {
    fn bounds(&self) -> TableRect {
        self.bounds
    }

    fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    fn table_columns(&self) -> &[VlcLibraryTableColumn] {
        &self.table_columns
    }

    fn table_columns_mut(&mut self) -> &mut [VlcLibraryTableColumn] {
        &mut self.table_columns
    }

    fn row_at_point(&self, point: TablePoint) -> Option<usize> {
        if self.number_of_rows == 0 || self.row_height <= 0.0 || !self.bounds.contains_point(point) {
            return None;
        }
        let rel_y = point.y - self.bounds.y;
        let row = (rel_y / self.row_height).floor() as usize;
        (row < self.number_of_rows).then_some(row)
    }

    fn clicked_row(&self) -> isize {
        self.clicked_row
    }

    fn selected_row_indexes(&self) -> &BTreeSet<usize> {
        &self.selected_row_indexes
    }

    fn frame_of_cell_at(&self, column: usize, row: usize) -> VlcResult<TableRect> {
        let col = self.table_columns.get(column).ok_or_else(|| {
            VlcError::InvalidArg(format!("column index {column} out of range"))
        })?;
        if row >= self.number_of_rows {
            return Err(VlcError::InvalidArg(format!(
                "row index {row} out of range ({} rows)",
                self.number_of_rows
            )));
        }
        let x_offset: f64 = self.table_columns[..column].iter().map(|c| c.width).sum();
        Ok(TableRect::new(
            self.bounds.x + self.column_inset + x_offset,
            self.bounds.y + (row as f64) * self.row_height,
            col.width,
            self.row_height,
        ))
    }

    fn menu(&self) -> Option<&LibraryContextMenu> {
        self.menu.as_ref()
    }

    fn set_menu(&mut self, menu: Option<LibraryContextMenu>) {
        self.menu = menu;
    }

    fn layout(&mut self) {
        self.layout_pass_count = self.layout_pass_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_view_defaults_and_objc_alias_match() {
        let view = VLCLibraryTableView::new(TableRect::new(0.0, 0.0, 640.0, 480.0));
        assert_eq!(view.bounds(), TableRect::new(0.0, 0.0, 640.0, 480.0));
        assert_eq!(view.number_of_rows(), 0);
        assert_eq!(view.clicked_row(), -1);
        assert!(view.selected_row_indexes().is_empty());
        assert!(view.menu().is_none());
        assert!(!view.menu_open);
    }

    #[test]
    fn row_at_point_and_cell_frame_geometry() {
        let mut view = VLCLibraryTableView::new(TableRect::new(10.0, 20.0, 400.0, 200.0));
        view.set_row_height(25.0).expect("valid row height");
        view.column_inset = 8.0;
        view.add_table_column(
            VlcLibraryTableColumn::new("title", 180.0, 60.0).expect("valid column"),
        );
        view.add_table_column(
            VlcLibraryTableColumn::new("duration", 90.0, 40.0).expect("valid column"),
        );
        view.set_number_of_rows(4);

        assert_eq!(view.row_at_point(TablePoint::new(20.0, 45.0)), Some(1));
        assert_eq!(view.row_at_point(TablePoint::new(20.0, 150.0)), None);
        assert_eq!(view.row_at_point(TablePoint::new(5.0, 45.0)), None);

        let cell = view.frame_of_cell_at(1, 2).expect("valid cell");
        assert_eq!(cell, TableRect::new(198.0, 70.0, 90.0, 25.0));
    }

    #[test]
    fn menu_delegate_lifecycle_tracks_updates_and_open_state() {
        let mut view = VLCLibraryTableView::default();
        let mut menu = LibraryContextMenu::new("LibraryContext");
        view.set_menu(Some(menu.clone()));

        view.menu_needs_update(&mut menu);
        view.menu_will_open();
        assert_eq!(view.menu_update_count, 1);
        assert!(view.menu_open);
        assert_eq!(view.menu().map(|m| m.title.as_str()), Some("LibraryContext"));

        view.menu_did_close();
        assert!(!view.menu_open);
    }

    #[test]
    fn selection_and_validation_enforce_bounds() {
        let mut view = VLCLibraryTableView::default();
        view.set_number_of_rows(3);
        view.select_row(2).expect("row 2 in bounds");
        view.set_clicked_row(2).expect("clicked row 2 in bounds");
        assert!(view.selected_row_indexes().contains(&2));

        // Shrinking row count prunes stale selection and clicked_row.
        view.set_number_of_rows(1);
        assert!(view.selected_row_indexes().is_empty());
        assert_eq!(view.clicked_row(), -1);

        assert!(matches!(
            view.select_row(1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.set_row_height(0.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryTableColumn::new("bad", -5.0, 10.0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
