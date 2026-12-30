//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryDetailTracksTableView.h`
//! from `videolan/vlc`.
//!
//! Upstream header provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`).
//!
//! Declares [`VLCLibraryDetailTracksTableView`], a subclass specialization of
//! [`VlcLibraryTableView`] (`VLCLibraryTableView`) used in the macOS library
//! detail view to display track rows and size its primary column to the
//! enclosing table bounds.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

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

/// Base table view interface contract mirroring `VLCLibraryTableView`
/// (`NSTableView<NSMenuDelegate>`).
pub trait VlcLibraryTableViewProtocol {
    /// Returns the view bounds (`self.bounds`).
    fn bounds(&self) -> TableRect;

    /// Returns the total number of rows (`self.numberOfRows`).
    fn number_of_rows(&self) -> usize;

    /// Returns an immutable slice of table columns (`self.tableColumns`).
    fn table_columns(&self) -> &[VlcLibraryTableColumn];

    /// Returns a mutable slice of table columns.
    fn table_columns_mut(&mut self) -> &mut [VlcLibraryTableColumn];

    /// Returns the frame of the cell at `(column, row)` (`frameOfCellAtColumn:row:`).
    fn frame_of_cell_at(&self, column: usize, row: usize) -> VlcResult<TableRect>;

    /// Notifies the table view that its context menu is about to open (`NSMenuDelegate`).
    fn menu_will_open(&mut self);

    /// Notifies the table view that its context menu closed (`NSMenuDelegate`).
    fn menu_did_close(&mut self);

    /// Performs layout pass (`-[NSTableView layout]`).
    fn layout(&mut self);
}

/// Base `VLCLibraryTableView` state (`NSTableView<NSMenuDelegate>`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableView {
    pub bounds: TableRect,
    pub table_columns: Vec<VlcLibraryTableColumn>,
    pub number_of_rows: usize,
    pub row_height: f64,
    pub column_inset: f64,
    pub menu_open: bool,
    pub layout_pass_count: u64,
}

impl Default for VlcLibraryTableView {
    fn default() -> Self {
        Self {
            bounds: TableRect::default(),
            table_columns: Vec::new(),
            number_of_rows: 0,
            row_height: 24.0,
            column_inset: 0.0,
            menu_open: false,
            layout_pass_count: 0,
        }
    }
}

impl VlcLibraryTableView {
    /// Creates a new `VlcLibraryTableView` with the given bounds.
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
}

impl VlcLibraryTableViewProtocol for VlcLibraryTableView {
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

    fn menu_will_open(&mut self) {
        self.menu_open = true;
    }

    fn menu_did_close(&mut self) {
        self.menu_open = false;
    }

    fn layout(&mut self) {
        self.layout_pass_count = self.layout_pass_count.saturating_add(1);
    }
}

/// Pure-Rust port of `@interface VLCLibraryDetailTracksTableView : VLCLibraryTableView`.
///
/// Declared in `modules/gui/macosx/library/VLCLibraryDetailTracksTableView.h`
/// as a direct subclass of `VLCLibraryTableView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryDetailTracksTableView {
    base: VlcLibraryTableView,
}

/// Exact Objective-C symbol alias for [`VlcLibraryDetailTracksTableView`].
#[allow(non_camel_case_types)]
pub type VLCLibraryDetailTracksTableView = VlcLibraryDetailTracksTableView;

impl VlcLibraryDetailTracksTableView {
    /// Creates a new `VlcLibraryDetailTracksTableView` with default bounds and no columns.
    pub fn new(bounds: TableRect) -> Self {
        Self {
            base: VlcLibraryTableView::new(bounds),
        }
    }

    /// Wraps an existing [`VlcLibraryTableView`] base instance.
    pub fn from_base(base: VlcLibraryTableView) -> Self {
        Self { base }
    }

    /// Returns an immutable reference to the superclass [`VlcLibraryTableView`].
    pub fn as_base(&self) -> &VlcLibraryTableView {
        &self.base
    }

    /// Returns a mutable reference to the superclass [`VlcLibraryTableView`].
    pub fn as_base_mut(&mut self) -> &mut VlcLibraryTableView {
        &mut self.base
    }

    /// Unwraps into the underlying [`VlcLibraryTableView`].
    pub fn into_base(self) -> VlcLibraryTableView {
        self.base
    }
}

impl Deref for VlcLibraryDetailTracksTableView {
    type Target = VlcLibraryTableView;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for VlcLibraryDetailTracksTableView {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

impl VlcLibraryTableViewProtocol for VlcLibraryDetailTracksTableView {
    fn bounds(&self) -> TableRect {
        self.base.bounds()
    }

    fn number_of_rows(&self) -> usize {
        self.base.number_of_rows()
    }

    fn table_columns(&self) -> &[VlcLibraryTableColumn] {
        self.base.table_columns()
    }

    fn table_columns_mut(&mut self) -> &mut [VlcLibraryTableColumn] {
        self.base.table_columns_mut()
    }

    fn frame_of_cell_at(&self, column: usize, row: usize) -> VlcResult<TableRect> {
        self.base.frame_of_cell_at(column, row)
    }

    fn menu_will_open(&mut self) {
        self.base.menu_will_open();
    }

    fn menu_did_close(&mut self) {
        self.base.menu_did_close();
    }

    fn layout(&mut self) {
        self.base.layout();
        if self.base.number_of_rows > 0 {
            if let Ok(cell_frame) = self.base.frame_of_cell_at(0, 0) {
                let column_inset = cell_frame.min_x();
                if let Some(first_col) = self.base.table_columns.first_mut() {
                    let target_width =
                        first_col.min_width.max(self.base.bounds.width - 2.0 * column_inset);
                    if (first_col.width - target_width).abs() > f64::EPSILON {
                        first_col.width = target_width;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_tracks_table_view_inherits_base_table_contract() {
        let mut view = VLCLibraryDetailTracksTableView::new(TableRect::new(0.0, 0.0, 480.0, 320.0));
        let col = VlcLibraryTableColumn::new("tracks", 120.0, 80.0).expect("valid column");
        view.add_table_column(col);
        view.number_of_rows = 3;

        assert_eq!(view.number_of_rows(), 3);
        assert_eq!(view.table_columns().len(), 1);
        assert!(!view.menu_open);

        view.menu_will_open();
        assert!(view.menu_open);
        view.menu_did_close();
        assert!(!view.menu_open);
    }

    #[test]
    fn layout_adjusts_first_column_width_to_bounds_minus_inset() {
        let mut base = VlcLibraryTableView::new(TableRect::new(0.0, 0.0, 500.0, 200.0));
        base.column_inset = 12.0;
        base.number_of_rows = 2;
        base.add_table_column(
            VlcLibraryTableColumn::new("tracks", 100.0, 150.0).expect("valid column"),
        );

        let mut view = VlcLibraryDetailTracksTableView::from_base(base);
        view.layout();

        assert_eq!(view.layout_pass_count, 1);
        assert_eq!(view.table_columns()[0].width, 476.0);

        // Respects column min_width when bounds shrink below minimum.
        view.bounds.width = 100.0;
        view.layout();
        assert_eq!(view.table_columns()[0].width, 150.0);
    }

    #[test]
    fn frame_of_cell_at_rejects_out_of_bounds_indices() {
        let mut view = VlcLibraryDetailTracksTableView::new(TableRect::new(0.0, 0.0, 300.0, 100.0));
        view.add_table_column(
            VlcLibraryTableColumn::new("tracks", 200.0, 50.0).expect("valid column"),
        );
        view.number_of_rows = 1;

        assert!(view.frame_of_cell_at(0, 0).is_ok());
        assert!(matches!(
            view.frame_of_cell_at(1, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            view.frame_of_cell_at(0, 1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn column_rejects_negative_or_non_finite_dimensions() {
        assert!(matches!(
            VlcLibraryTableColumn::new("bad", -1.0, 10.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcLibraryTableColumn::new("bad", 10.0, f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
