//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDetailTracksTableView.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryDetailTracksTableView.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use crate::prelude::*;

/// Floating-point coordinate/dimension scalar matching AppKit `CGFloat`.
pub type CgFloat = f64;

/// 2D rectangle matching AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub x: CgFloat,
    pub y: CgFloat,
    pub width: CgFloat,
    pub height: CgFloat,
}

impl NsRect {
    /// Creates a new `NsRect` from origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: CgFloat, y: CgFloat, width: CgFloat, height: CgFloat) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the smallest x-coordinate of the rectangle (`NSMinX`).
    pub fn min_x(self) -> CgFloat {
        if self.width >= 0.0 {
            self.x
        } else {
            self.x + self.width
        }
    }

    /// Returns the width of the rectangle (`NSWidth`).
    pub fn ns_width(self) -> CgFloat {
        self.width.abs()
    }
}

/// Table column descriptor matching AppKit `NSTableColumn` layout fields.
#[derive(Debug, Clone, PartialEq)]
pub struct NsTableColumn {
    pub identifier: String,
    pub width: CgFloat,
    pub min_width: CgFloat,
}

impl NsTableColumn {
    /// Creates a table column with an identifier, initial width, and minimum width.
    pub fn new(identifier: impl Into<String>, width: CgFloat, min_width: CgFloat) -> Self {
        Self {
            identifier: identifier.into(),
            width,
            min_width,
        }
    }
}

/// Base `VLCLibraryTableView` / `NSTableView` state required by
/// `VLCLibraryDetailTracksTableView::layout`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryTableViewBase {
    pub bounds: NsRect,
    pub table_columns: Vec<NsTableColumn>,
    pub number_of_rows: usize,
    /// Leading horizontal inset applied to column 0 (`NSMinX([self frameOfCellAtColumn:0 row:0])`).
    pub cell_origin_x: CgFloat,
    pub row_height: CgFloat,
    /// Number of times `[super layout]` has been executed.
    pub super_layout_passes: usize,
}

impl Default for VlcLibraryTableViewBase {
    fn default() -> Self {
        Self {
            bounds: NsRect::default(),
            table_columns: Vec::new(),
            number_of_rows: 0,
            cell_origin_x: 0.0,
            row_height: 24.0,
            super_layout_passes: 0,
        }
    }
}

impl VlcLibraryTableViewBase {
    /// Creates a base table view state with the given bounds, columns, row count, and leading cell inset.
    pub fn new(
        bounds: NsRect,
        table_columns: Vec<NsTableColumn>,
        number_of_rows: usize,
        cell_origin_x: CgFloat,
    ) -> Self {
        Self {
            bounds,
            table_columns,
            number_of_rows,
            cell_origin_x,
            row_height: 24.0,
            super_layout_passes: 0,
        }
    }

    /// Executes the superclass layout pass (`[super layout]`).
    pub fn super_layout(&mut self) {
        self.super_layout_passes = self.super_layout_passes.saturating_add(1);
    }

    /// Computes the cell rectangle for `(column, row)` (`[self frameOfCellAtColumn:row:]`).
    pub fn frame_of_cell_at_column_row(&self, column: usize, row: usize) -> VlcResult<NsRect> {
        let col = self.table_columns.get(column).ok_or_else(|| {
            VlcError::InvalidArg(format!("table column index {column} out of bounds"))
        })?;
        if row >= self.number_of_rows {
            return Err(VlcError::InvalidArg(format!(
                "table row index {row} out of bounds (rows={})",
                self.number_of_rows
            )));
        }

        let preceding_width: CgFloat = self.table_columns[..column].iter().map(|c| c.width).sum();
        Ok(NsRect::new(
            self.cell_origin_x + preceding_width,
            row as CgFloat * self.row_height,
            col.width,
            self.row_height,
        ))
    }
}

/// Pure-Rust port of `VLCLibraryDetailTracksTableView`.
///
/// Mirrors `modules/gui/macosx/library/VLCLibraryDetailTracksTableView.m`:
/// sizes the first table column to fill the enclosing scroll view width minus
/// symmetric horizontal cell insets, while respecting `column.min_width`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryDetailTracksTableView {
    pub base: VlcLibraryTableViewBase,
}

/// Upstream Objective-C class name alias for `VlcLibraryDetailTracksTableView`.
pub type VLCLibraryDetailTracksTableView = VlcLibraryDetailTracksTableView;

impl VlcLibraryDetailTracksTableView {
    /// Wraps a `VlcLibraryTableViewBase` in a `VlcLibraryDetailTracksTableView`.
    pub fn new(base: VlcLibraryTableViewBase) -> Self {
        Self { base }
    }

    /// Computes `MAX(column.minWidth, NSWidth(self.bounds) - 2 * columnInset)`.
    pub fn compute_fitted_first_column_width(
        min_width: CgFloat,
        bounds_width: CgFloat,
        column_inset: CgFloat,
    ) -> CgFloat {
        min_width.max(bounds_width - 2.0 * column_inset)
    }

    /// Faithful port of `-[VLCLibraryDetailTracksTableView layout]`.
    pub fn layout(&mut self) {
        self.base.super_layout();

        if self.base.table_columns.is_empty() || self.base.number_of_rows == 0 {
            return;
        }

        if let Ok(cell_frame) = self.base.frame_of_cell_at_column_row(0, 0) {
            let column_inset = cell_frame.min_x();
            let bounds_width = self.base.bounds.ns_width();
            if let Some(column) = self.base.table_columns.first_mut() {
                let width = Self::compute_fitted_first_column_width(
                    column.min_width,
                    bounds_width,
                    column_inset,
                );
                if column.width != width {
                    column.width = width;
                }
            }
        }
    }

    /// Validated layout pass returning `Ok(true)` if the first column width was updated,
    /// `Ok(false)` if unchanged or skipped, or `Err(VlcError::InvalidArg)` on non-finite geometry.
    pub fn try_layout(&mut self) -> VlcResult<bool> {
        let bounds_width = self.base.bounds.ns_width();
        if !bounds_width.is_finite() || !self.base.cell_origin_x.is_finite() {
            return Err(VlcError::InvalidArg(
                "table view bounds width and cell inset must be finite".to_string(),
            ));
        }

        self.base.super_layout();

        if self.base.table_columns.is_empty() || self.base.number_of_rows == 0 {
            return Ok(false);
        }

        let cell_frame = self.base.frame_of_cell_at_column_row(0, 0)?;
        let column_inset = cell_frame.min_x();
        let column = self
            .base
            .table_columns
            .first_mut()
            .ok_or_else(|| VlcError::NotFound("first table column missing".to_string()))?;

        if !column.min_width.is_finite() {
            return Err(VlcError::InvalidArg(
                "table column min_width must be finite".to_string(),
            ));
        }

        let width =
            Self::compute_fitted_first_column_width(column.min_width, bounds_width, column_inset);
        if column.width != width {
            column.width = width;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_first_column_with_symmetric_insets_and_is_idempotent() {
        let base = VlcLibraryTableViewBase::new(
            NsRect::new(0.0, 0.0, 640.0, 320.0),
            vec![NsTableColumn::new("tracks", 200.0, 120.0)],
            4,
            16.0,
        );
        let mut view = VLCLibraryDetailTracksTableView::new(base);

        view.layout();
        assert_eq!(view.base.super_layout_passes, 1);
        assert_eq!(view.base.table_columns[0].width, 608.0);

        let changed = view.try_layout().expect("valid layout pass");
        assert!(!changed);
        assert_eq!(view.base.super_layout_passes, 2);
        assert_eq!(view.base.table_columns[0].width, 608.0);
    }

    #[test]
    fn layout_respects_column_min_width_floor() {
        let base = VlcLibraryTableViewBase::new(
            NsRect::new(0.0, 0.0, 100.0, 200.0),
            vec![NsTableColumn::new("tracks", 240.0, 150.0)],
            2,
            20.0,
        );
        let mut view = VlcLibraryDetailTracksTableView::new(base);

        let changed = view.try_layout().expect("valid layout pass");
        assert!(changed);
        assert_eq!(view.base.table_columns[0].width, 150.0);
    }

    #[test]
    fn layout_skips_column_resize_when_rows_or_columns_absent() {
        let no_rows_base = VlcLibraryTableViewBase::new(
            NsRect::new(0.0, 0.0, 500.0, 200.0),
            vec![NsTableColumn::new("tracks", 220.0, 100.0)],
            0,
            12.0,
        );
        let mut no_rows_view = VlcLibraryDetailTracksTableView::new(no_rows_base);
        no_rows_view.layout();
        assert_eq!(no_rows_view.base.super_layout_passes, 1);
        assert_eq!(no_rows_view.base.table_columns[0].width, 220.0);

        let no_cols_base =
            VlcLibraryTableViewBase::new(NsRect::new(0.0, 0.0, 500.0, 200.0), vec![], 5, 12.0);
        let mut no_cols_view = VlcLibraryDetailTracksTableView::new(no_cols_base);
        assert_eq!(no_cols_view.try_layout(), Ok(false));
        assert_eq!(no_cols_view.base.super_layout_passes, 1);
    }

    #[test]
    fn cell_frame_and_validation_handle_edge_cases() {
        let rect = NsRect::new(20.0, 0.0, -8.0, 10.0);
        assert_eq!(rect.min_x(), 12.0);
        assert_eq!(rect.ns_width(), 8.0);

        let bad_base = VlcLibraryTableViewBase::new(
            NsRect::new(0.0, 0.0, f64::NAN, 100.0),
            vec![NsTableColumn::new("tracks", 100.0, 50.0)],
            1,
            8.0,
        );
        let mut bad_view = VlcLibraryDetailTracksTableView::new(bad_base);
        assert!(matches!(bad_view.try_layout(), Err(VlcError::InvalidArg(_))));
    }
}
