//! Pure-Rust port of `modules/gui/macosx/windows/extensions/VLCUIWidgets.m`
//! (and its companion interface `VLCUIWidgets.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2009-2015 the VideoLAN team and authors
//! Authors: Pierre d'Herbemont, Brendon Justin
//!
//! Upstream provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Provides pure-Rust representations of VLC's macOS extension dialog widgets
//! (`VLCDialogButton`, `VLCDialogPopUpButton`, `VLCDialogTextField`,
//! `VLCDialogSecureTextField`, `VLCDialogLabel`, `VLCDialogWindow`,
//! `VLCDialogList`) and the grid layout engine (`VLCDialogGridView`).

use std::collections::HashMap;

use crate::prelude::*;

/// Horizontal margin between grid columns and outer edges (`-[VLCDialogGridView marginX]`).
pub const GRID_MARGIN_X: f64 = 16.0;

/// Vertical margin between grid rows and outer edges (`-[VLCDialogGridView marginY]`).
pub const GRID_MARGIN_Y: f64 = 8.0;

/// Default minimum flexible size per unconstrained row or column in `flexSize:`.
pub const DEFAULT_FLEX_EXTENT: f64 = 128.0;

/// Debounce delay (100 ms) before `recomputeWindowSize` fires after `addSubview:...`.
pub const WINDOW_RECOMPUTE_DELAY_TICK: VlcTick = vlc_tick_from_ms(100);

/// AppKit autoresizing flag matching `NSViewWidthSizable`.
pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;

/// AppKit autoresizing flag matching `NSViewHeightSizable`.
pub const NS_VIEW_HEIGHT_SIZABLE: u32 = 1 << 4;

/// 2D point (`NSPoint` / `CGPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Cursor style registered via `resetCursorRects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorKind {
    #[default]
    Arrow,
}

/// Cursor tracking rectangle attached to a view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CursorRect {
    pub rect: NsRect,
    pub cursor: CursorKind,
}

/// Opaque handle referencing an upstream `extension_widget_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtensionWidgetHandle(pub u64);

/// Opaque handle referencing an upstream `extension_dialog_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtensionDialogHandle(pub u64);

/// Base view state backing all `VLCDialog*` widgets and `NSView` / `NSControl` instances.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogView {
    pub id: u64,
    pub frame: NsRect,
    pub bounds: NsRect,
    pub autoresizing_mask: u32,
    /// Present when the view is an `NSControl` subclass whose intrinsic size comes
    /// from `[[control cell] cellSize]`.
    pub cell_size: Option<NsSize>,
    pub needs_display: bool,
    pub cursor_rects: Vec<CursorRect>,
    pub in_superview: bool,
}

impl DialogView {
    pub fn new(id: u64, frame: NsRect) -> Self {
        Self {
            id,
            frame,
            bounds: NsRect::new(0.0, 0.0, frame.size.width, frame.size.height),
            autoresizing_mask: 0,
            cell_size: None,
            needs_display: false,
            cursor_rects: Vec::new(),
            in_superview: false,
        }
    }

    pub fn new_control(id: u64, frame: NsRect, cell_size: NsSize) -> Self {
        let mut view = Self::new(id, frame);
        view.cell_size = Some(cell_size);
        view
    }

    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
        self.bounds.size = frame.size;
    }

    pub fn add_cursor_rect(&mut self, rect: NsRect, cursor: CursorKind) {
        self.cursor_rects.push(CursorRect { rect, cursor });
    }

    pub fn remove_from_superview(&mut self) {
        self.in_superview = false;
    }
}

/// Port of `VLCDialogButton` (`NSButton` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogButton {
    pub view: DialogView,
    pub widget: Option<ExtensionWidgetHandle>,
    pub title: String,
}

impl VlcDialogButton {
    pub fn new(id: u64, title: impl Into<String>, cell_size: NsSize) -> Self {
        Self {
            view: DialogView::new_control(
                id,
                NsRect::new(0.0, 0.0, cell_size.width, cell_size.height),
                cell_size,
            ),
            widget: None,
            title: title.into(),
        }
    }
}

/// Port of `VLCDialogPopUpButton` (`NSPopUpButton` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogPopUpButton {
    pub view: DialogView,
    pub widget: Option<ExtensionWidgetHandle>,
    pub items: Vec<String>,
    pub selected_index: Option<usize>,
}

impl VlcDialogPopUpButton {
    pub fn new(id: u64, cell_size: NsSize) -> Self {
        Self {
            view: DialogView::new_control(
                id,
                NsRect::new(0.0, 0.0, cell_size.width, cell_size.height),
                cell_size,
            ),
            widget: None,
            items: Vec::new(),
            selected_index: None,
        }
    }
}

/// Port of `VLCDialogTextField` (`NSTextField` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogTextField {
    pub view: DialogView,
    pub widget: Option<ExtensionWidgetHandle>,
    pub text: String,
}

impl VlcDialogTextField {
    pub fn new(id: u64, text: impl Into<String>, cell_size: NsSize) -> Self {
        Self {
            view: DialogView::new_control(
                id,
                NsRect::new(0.0, 0.0, cell_size.width, cell_size.height),
                cell_size,
            ),
            widget: None,
            text: text.into(),
        }
    }
}

/// Port of `VLCDialogSecureTextField` (`NSSecureTextField` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogSecureTextField {
    pub view: DialogView,
    pub widget: Option<ExtensionWidgetHandle>,
    pub text: String,
}

impl VlcDialogSecureTextField {
    pub fn new(id: u64, text: impl Into<String>, cell_size: NsSize) -> Self {
        Self {
            view: DialogView::new_control(
                id,
                NsRect::new(0.0, 0.0, cell_size.width, cell_size.height),
                cell_size,
            ),
            widget: None,
            text: text.into(),
        }
    }
}

/// Port of `VLCDialogLabel` (`NSTextField` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogLabel {
    pub view: DialogView,
    pub text: String,
}

impl VlcDialogLabel {
    pub fn new(id: u64, text: impl Into<String>, cell_size: NsSize) -> Self {
        Self {
            view: DialogView::new_control(
                id,
                NsRect::new(0.0, 0.0, cell_size.width, cell_size.height),
                cell_size,
            ),
            text: text.into(),
        }
    }

    /// Mirrors `-[VLCDialogLabel resetCursorRects]`.
    pub fn reset_cursor_rects(&mut self) {
        self.view.cursor_rects.clear();
        let bounds = self.view.bounds;
        self.view.add_cursor_rect(bounds, CursorKind::Arrow);
    }
}

/// Port of `VLCDialogWindow` (`NSWindow` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogWindow {
    pub frame: NsRect,
    pub titlebar_height: f64,
    pub border_width: f64,
    pub dialog: Option<ExtensionDialogHandle>,
    pub has_lock: bool,
    pub display_pending: bool,
    pub animate_pending: bool,
}

impl Default for VlcDialogWindow {
    fn default() -> Self {
        Self {
            frame: NsRect::new(0.0, 0.0, 320.0, 200.0),
            titlebar_height: 22.0,
            border_width: 0.0,
            dialog: None,
            has_lock: false,
            display_pending: false,
            animate_pending: false,
        }
    }
}

impl VlcDialogWindow {
    pub fn new(frame: NsRect, titlebar_height: f64) -> Self {
        Self {
            frame,
            titlebar_height,
            ..Self::default()
        }
    }

    /// Mirrors `-[NSWindow contentRectForFrameRect:]`.
    pub fn content_rect_for_frame_rect(&self, frame_rect: NsRect) -> NsRect {
        NsRect {
            origin: NsPoint::new(
                frame_rect.origin.x + self.border_width,
                frame_rect.origin.y + self.border_width,
            ),
            size: NsSize::new(
                (frame_rect.size.width - 2.0 * self.border_width).max(0.0),
                (frame_rect.size.height - self.titlebar_height - self.border_width).max(0.0),
            ),
        }
    }

    /// Mirrors `-[NSWindow frameRectForContentRect:]`.
    pub fn frame_rect_for_content_rect(&self, content_rect: NsRect) -> NsRect {
        NsRect {
            origin: NsPoint::new(
                content_rect.origin.x - self.border_width,
                content_rect.origin.y - self.border_width,
            ),
            size: NsSize::new(
                content_rect.size.width + 2.0 * self.border_width,
                content_rect.size.height + self.titlebar_height + self.border_width,
            ),
        }
    }

    /// Mirrors `-[NSWindow setFrame:display:animate:]`.
    pub fn set_frame(&mut self, frame: NsRect, display: bool, animate: bool) {
        self.frame = frame;
        self.display_pending = display;
        self.animate_pending = animate;
    }
}

/// Row dictionary entry inside `VLCDialogList.contentArray`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DialogListItem {
    pub text: String,
    pub properties: HashMap<String, VlcValue>,
}

impl DialogListItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            properties: HashMap::new(),
        }
    }
}

/// Port of `VLCDialogList` (`NSTableView <NSTableViewDataSource>`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcDialogList {
    pub view: Option<DialogView>,
    pub widget: Option<ExtensionWidgetHandle>,
    pub content_array: Vec<DialogListItem>,
}

impl VlcDialogList {
    pub fn new(id: u64, frame: NsRect) -> Self {
        Self {
            view: Some(DialogView::new(id, frame)),
            widget: None,
            content_array: Vec::new(),
        }
    }

    /// Mirrors `-[VLCDialogList numberOfRowsInTableView:]`.
    pub fn number_of_rows(&self) -> usize {
        self.content_array.len()
    }

    /// Mirrors `-[VLCDialogList tableView:objectValueForTableColumn:row:]`.
    /// Returns the `"text"` entry for `row_index`, or `None` if out of range.
    pub fn object_value_for_row(&self, row_index: usize) -> Option<&str> {
        self.content_array
            .get(row_index)
            .map(|item| item.text.as_str())
    }
}

/// Entry in `VLCDialogGridView._griddedViews`.
#[derive(Debug, Clone, PartialEq)]
pub struct GriddedViewEntry {
    pub view: DialogView,
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
}

/// Port of `VLCDialogGridView` (`NSView` subclass).
///
/// Arranges child views in a grid with fixed outer/inter-cell margins
/// (`marginX = 16`, `marginY = 8`) and flexible sizing for views carrying
/// `NS_VIEW_WIDTH_SIZABLE` / `NS_VIEW_HEIGHT_SIZABLE`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDialogGridView {
    row_count: usize,
    col_count: usize,
    gridded_views: Vec<GriddedViewEntry>,
    pub frame: NsRect,
    pub bounds: NsRect,
    pub needs_display: bool,
    /// Pending `recomputeWindowSize` timer delay (mirrors `performSelector:afterDelay:0.1`).
    pub pending_window_recompute_delay: Option<VlcTick>,
}

impl Default for VlcDialogGridView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDialogGridView {
    /// Mirrors `-[VLCDialogGridView init]`.
    pub fn new() -> Self {
        Self {
            row_count: 0,
            col_count: 0,
            gridded_views: Vec::new(),
            frame: NsRect::default(),
            bounds: NsRect::default(),
            needs_display: false,
            pending_window_recompute_delay: None,
        }
    }

    /// Mirrors `-[VLCDialogGridView numViews]`.
    pub fn num_views(&self) -> usize {
        self.gridded_views.len()
    }

    pub fn row_count(&self) -> usize {
        self.row_count
    }

    pub fn col_count(&self) -> usize {
        self.col_count
    }

    pub fn entries(&self) -> &[GriddedViewEntry] {
        &self.gridded_views
    }

    pub fn entry_for_view(&self, view_id: u64) -> Option<&GriddedViewEntry> {
        self.gridded_views.iter().find(|e| e.view.id == view_id)
    }

    pub fn entry_for_view_mut(&mut self, view_id: u64) -> Option<&mut GriddedViewEntry> {
        self.gridded_views.iter_mut().find(|e| e.view.id == view_id)
    }

    /// Mirrors `-[VLCDialogGridView marginX]`.
    pub fn margin_x(&self) -> f64 {
        GRID_MARGIN_X
    }

    /// Mirrors `-[VLCDialogGridView marginY]`.
    pub fn margin_y(&self) -> f64 {
        GRID_MARGIN_Y
    }

    /// Mirrors `-[VLCDialogGridView objectSizeToFit:]`.
    pub fn object_size_to_fit(view: &DialogView) -> NsSize {
        if let Some(cell_size) = view.cell_size {
            cell_size
        } else {
            view.frame.size
        }
    }

    /// Mirrors `-[VLCDialogGridView recomputeCount]`.
    pub fn recompute_count(&mut self) {
        self.col_count = 0;
        self.row_count = 0;
        for entry in &self.gridded_views {
            if entry.col + 1 > self.col_count {
                self.col_count = entry.col + 1;
            }
            if entry.row + 1 > self.row_count {
                self.row_count = entry.row + 1;
            }
        }
    }

    /// Mirrors `-[VLCDialogGridView recomputeWindowSize]`.
    ///
    /// Adjusts `window.frame` to fit `flexSize:` while keeping the top edge
    /// anchored and centering horizontally.
    pub fn recompute_window_size(&mut self, window: &mut VlcDialogWindow) {
        self.pending_window_recompute_delay = None;

        let frame = window.frame;
        let mut content_rect = window.content_rect_for_frame_rect(frame);
        content_rect.size = self.flex_size(frame.size);
        let mut new_frame = window.frame_rect_for_content_rect(content_rect);
        new_frame.origin.y -= new_frame.size.height - frame.size.height;
        new_frame.origin.x -= (new_frame.size.width - frame.size.width) / 2.0;
        window.set_frame(new_frame, true, true);
    }

    /// Mirrors `-[VLCDialogGridView constrainedHeightOfRow:]`.
    pub fn constrained_height_of_row(&self, target_row: usize) -> f64 {
        let mut height = 0.0;
        for entry in &self.gridded_views {
            if entry.row != target_row {
                continue;
            }
            if entry.row_span != 1 {
                continue;
            }
            if (entry.view.autoresizing_mask & NS_VIEW_HEIGHT_SIZABLE) != 0 {
                continue;
            }
            let size_to_fit = Self::object_size_to_fit(&entry.view);
            if height < size_to_fit.height {
                height = size_to_fit.height;
            }
        }
        height
    }

    /// Mirrors `-[VLCDialogGridView remainingRowsHeight]`.
    pub fn remaining_rows_height(&self) -> f64 {
        let mut height = self.margin_y();
        if self.row_count == 0 {
            return 0.0;
        }
        let mut autosized_rows: usize = 0;
        for i in 0..self.row_count {
            let constrained_height = self.constrained_height_of_row(i);
            if constrained_height == 0.0 {
                autosized_rows += 1;
            }
            height += constrained_height + self.margin_y();
        }
        let mut remaining = 0.0;
        if height < self.bounds.size.height && autosized_rows > 0 {
            remaining = (self.bounds.size.height - height) / (autosized_rows as f64);
        }
        if remaining < 0.0 {
            remaining = 0.0;
        }
        remaining
    }

    /// Checked version of `-[VLCDialogGridView heightOfRow:]`.
    pub fn try_height_of_row(&self, target_row: usize) -> VlcResult<f64> {
        if target_row >= self.row_count {
            return Err(VlcError::InvalidArg(format!(
                "accessing a non existing row {target_row} (row_count={})",
                self.row_count
            )));
        }
        let mut height = self.constrained_height_of_row(target_row);
        if height == 0.0 {
            height = self.remaining_rows_height();
        }
        Ok(height)
    }

    /// Mirrors `-[VLCDialogGridView heightOfRow:]`.
    pub fn height_of_row(&self, target_row: usize) -> f64 {
        assert!(
            target_row < self.row_count,
            "accessing a non existing row {target_row}"
        );
        let mut height = self.constrained_height_of_row(target_row);
        if height == 0.0 {
            height = self.remaining_rows_height();
        }
        height
    }

    /// Mirrors `-[VLCDialogGridView topOfRow:]`.
    pub fn top_of_row(&self, target_row: usize) -> f64 {
        let mut top = self.margin_y();
        if target_row < self.row_count {
            for i in 1..(self.row_count - target_row) {
                top += self.height_of_row(self.row_count - i) + self.margin_y();
            }
        }
        top
    }

    /// Mirrors `-[VLCDialogGridView constrainedWidthOfColumn:]`.
    pub fn constrained_width_of_column(&self, target_column: usize) -> f64 {
        let mut width = 0.0;
        for entry in &self.gridded_views {
            if entry.col != target_column {
                continue;
            }
            if entry.col_span != 1 {
                continue;
            }
            if (entry.view.autoresizing_mask & NS_VIEW_WIDTH_SIZABLE) != 0 {
                return 0.0;
            }
            let size_to_fit = Self::object_size_to_fit(&entry.view);
            if width < size_to_fit.width {
                width = size_to_fit.width;
            }
        }
        width
    }

    /// Mirrors `-[VLCDialogGridView remainingColumnWidth]`.
    pub fn remaining_column_width(&self) -> f64 {
        let mut width = self.margin_x();
        if self.col_count == 0 {
            return 0.0;
        }
        let mut autosized_col: usize = 0;
        for i in 0..self.col_count {
            let constrained_width = self.constrained_width_of_column(i);
            if constrained_width == 0.0 {
                autosized_col += 1;
            }
            width += constrained_width + self.margin_x();
        }
        let mut remaining = 0.0;
        if width < self.bounds.size.width && autosized_col > 0 {
            remaining = (self.bounds.size.width - width) / (autosized_col as f64);
        }
        if remaining < 0.0 {
            remaining = 0.0;
        }
        remaining
    }

    /// Mirrors `-[VLCDialogGridView widthOfColumn:]`.
    pub fn width_of_column(&self, target_column: usize) -> f64 {
        let mut width = self.constrained_width_of_column(target_column);
        if width == 0.0 {
            width = self.remaining_column_width();
        }
        width
    }

    /// Mirrors `-[VLCDialogGridView leftOfColumn:]`.
    pub fn left_of_column(&self, target_column: usize) -> f64 {
        let mut left = self.margin_x();
        for i in 0..target_column {
            left += self.width_of_column(i) + self.margin_x();
        }
        left
    }

    /// Mirrors `-[VLCDialogGridView relayout]`.
    pub fn relayout(&mut self) {
        let mut computed_rects = Vec::with_capacity(self.gridded_views.len());

        for entry in &self.gridded_views {
            let row = entry.row;
            let col = entry.col;
            let row_span = entry.row_span;
            let col_span = entry.col_span;
            let mut rect = NsRect::default();

            // Get the height
            if (entry.view.autoresizing_mask & NS_VIEW_HEIGHT_SIZABLE) != 0 || row_span > 1 {
                let mut height = 0.0;
                for r in 0..row_span {
                    if row + r >= self.row_count {
                        break;
                    }
                    height += self.height_of_row(row + r) + self.margin_y();
                }
                rect.size.height = if height > 0.0 {
                    height - self.margin_y()
                } else {
                    0.0
                };
            } else {
                rect.size.height = Self::object_size_to_fit(&entry.view).height;
            }

            // Get the width
            if (entry.view.autoresizing_mask & NS_VIEW_WIDTH_SIZABLE) != 0 {
                let mut width = 0.0;
                for c in 0..col_span {
                    width += self.width_of_column(col + c) + self.margin_x();
                }
                rect.size.width = if col_span > 0 {
                    width - self.margin_x()
                } else {
                    0.0
                };
            } else {
                rect.size.width = Self::object_size_to_fit(&entry.view).width;
            }

            // Top corner
            rect.origin.y =
                self.top_of_row(row) + (self.height_of_row(row) - rect.size.height) / 2.0;
            rect.origin.x = self.left_of_column(col);

            computed_rects.push(rect);
        }

        for (entry, rect) in self.gridded_views.iter_mut().zip(computed_rects) {
            entry.view.set_frame(rect);
            entry.view.needs_display = true;
        }
    }

    /// Mirrors `-[VLCDialogGridView addSubview:atRow:column:rowSpan:colSpan:]`.
    pub fn add_subview(
        &mut self,
        mut view: DialogView,
        row: usize,
        column: usize,
        row_span: usize,
        col_span: usize,
    ) {
        if row + 1 > self.row_count {
            self.row_count = row + 1;
        }
        if column + 1 > self.col_count {
            self.col_count = column + 1;
        }

        view.in_superview = true;

        if let Some(existing) = self.entry_for_view_mut(view.id) {
            existing.view = view;
            existing.row_span = row_span;
            existing.col_span = col_span;
            existing.row = row;
            existing.col = column;
        } else {
            self.gridded_views.push(GriddedViewEntry {
                view,
                row,
                col: column,
                row_span,
                col_span,
            });
        }

        self.relayout();

        // Mirrors cancelPreviousPerformRequests + performSelector:@selector(recomputeWindowSize) afterDelay:0.1
        self.pending_window_recompute_delay = Some(WINDOW_RECOMPUTE_DELAY_TICK);
    }

    /// Mirrors `-[VLCDialogGridView updateSubview:atRow:column:rowSpan:colSpan:]`.
    pub fn update_subview(
        &mut self,
        view: DialogView,
        row: usize,
        column: usize,
        row_span: usize,
        col_span: usize,
    ) {
        if self.entry_for_view(view.id).is_none() {
            self.add_subview(view, row, column, row_span, col_span);
            return;
        }
        self.relayout();
    }

    /// Mirrors `-[VLCDialogGridView removeSubview:]`.
    pub fn remove_subview(
        &mut self,
        view_id: u64,
        window: Option<&mut VlcDialogWindow>,
    ) -> Option<DialogView> {
        let pos = self
            .gridded_views
            .iter()
            .position(|entry| entry.view.id == view_id);

        let removed = pos.map(|idx| {
            let mut entry = self.gridded_views.remove(idx);
            entry.view.remove_from_superview();
            entry.view
        });

        self.recompute_count();
        if let Some(win) = window {
            self.recompute_window_size(win);
        }

        self.relayout();
        self.needs_display = true;

        removed
    }

    /// Mirrors `-[VLCDialogGridView setFrame:]`.
    pub fn set_frame(&mut self, frame_rect: NsRect) {
        self.frame = frame_rect;
        self.bounds.size = frame_rect.size;
        self.relayout();
    }

    /// Mirrors `-[VLCDialogGridView flexSize:]`.
    pub fn flex_size(&self, mut size: NsSize) -> NsSize {
        if self.row_count == 0 || self.col_count == 0 {
            return size;
        }

        let mut min_height = self.margin_y();
        let mut can_flex_height = false;
        for i in 0..self.row_count {
            let mut constrained = self.constrained_height_of_row(i);
            if constrained == 0.0 {
                can_flex_height = true;
                constrained = DEFAULT_FLEX_EXTENT;
            }
            min_height += constrained + self.margin_y();
        }

        let mut min_width = self.margin_x();
        let mut can_flex_width = false;
        for i in 0..self.col_count {
            let mut constrained = self.constrained_width_of_column(i);
            if constrained == 0.0 {
                can_flex_width = true;
                constrained = DEFAULT_FLEX_EXTENT;
            }
            min_width += constrained + self.margin_x();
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_cursor_rects_and_dialog_list_data_source() {
        let mut label = VlcDialogLabel::new(1, "Status", NsSize::new(80.0, 18.0));
        label.reset_cursor_rects();
        assert_eq!(label.view.cursor_rects.len(), 1);
        assert_eq!(label.view.cursor_rects[0].cursor, CursorKind::Arrow);
        assert_eq!(label.view.cursor_rects[0].rect, label.view.bounds);

        let mut list = VlcDialogList::new(2, NsRect::new(0.0, 0.0, 200.0, 120.0));
        list.content_array.push(DialogListItem::new("First track"));
        list.content_array.push(DialogListItem::new("Second track"));
        assert_eq!(list.number_of_rows(), 2);
        assert_eq!(list.object_value_for_row(0), Some("First track"));
        assert_eq!(list.object_value_for_row(1), Some("Second track"));
        assert_eq!(list.object_value_for_row(2), None);
    }

    #[test]
    fn grid_layout_positioning_and_autosizing() {
        let mut grid = VlcDialogGridView::new();
        grid.set_frame(NsRect::new(0.0, 0.0, 300.0, 200.0));

        let lbl = DialogView::new_control(1, NsRect::default(), NsSize::new(60.0, 20.0));
        let mut field = DialogView::new_control(2, NsRect::default(), NsSize::new(100.0, 22.0));
        field.autoresizing_mask = NS_VIEW_WIDTH_SIZABLE;

        let mut list = DialogView::new(3, NsRect::new(0.0, 0.0, 120.0, 80.0));
        list.autoresizing_mask = NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE;

        grid.add_subview(lbl, 0, 0, 1, 1);
        grid.add_subview(field, 0, 1, 1, 1);
        grid.add_subview(list, 1, 0, 1, 2);

        assert_eq!(grid.num_views(), 3);
        assert_eq!(grid.row_count(), 2);
        assert_eq!(grid.col_count(), 2);
        assert_eq!(
            grid.pending_window_recompute_delay,
            Some(WINDOW_RECOMPUTE_DELAY_TICK)
        );

        // Column 0 is constrained to 60.0; column 1 gets remaining width:
        // 300 - (16 + 60 + 16 + 16) = 192.0
        assert_eq!(grid.constrained_width_of_column(0), 60.0);
        assert_eq!(grid.constrained_width_of_column(1), 0.0);
        assert_eq!(grid.width_of_column(1), 192.0);

        // Row 0 is constrained to max(20.0, 22.0) = 22.0; row 1 gets remaining height:
        // 200 - (8 + 22 + 8 + 8) = 154.0
        assert_eq!(grid.constrained_height_of_row(0), 22.0);
        assert_eq!(grid.constrained_height_of_row(1), 0.0);
        assert_eq!(grid.height_of_row(1), 154.0);

        let lbl_entry = grid.entry_for_view(1).unwrap();
        assert_eq!(lbl_entry.view.frame.origin.x, 16.0);
        assert_eq!(lbl_entry.view.frame.origin.y, 8.0 + 154.0 + 8.0 + 1.0);
        assert_eq!(lbl_entry.view.frame.size, NsSize::new(60.0, 20.0));
        assert!(lbl_entry.view.needs_display);

        let list_entry = grid.entry_for_view(3).unwrap();
        assert_eq!(list_entry.view.frame.origin, NsPoint::new(16.0, 8.0));
        // Span 2 columns: 60 + 16 + 192 + 16 - 16 = 268
        assert_eq!(list_entry.view.frame.size, NsSize::new(268.0, 154.0));
    }

    #[test]
    fn flex_size_recompute_window_and_remove_subview() {
        let mut grid = VlcDialogGridView::new();
        let fixed = DialogView::new_control(10, NsRect::default(), NsSize::new(100.0, 30.0));
        grid.add_subview(fixed, 0, 0, 1, 1);

        // Both row and column are constrained: flex_size clamps strictly to min_width/min_height.
        let flex = grid.flex_size(NsSize::new(500.0, 500.0));
        assert_eq!(flex, NsSize::new(132.0, 46.0));

        let mut win = VlcDialogWindow::new(NsRect::new(200.0, 300.0, 400.0, 300.0), 22.0);
        grid.recompute_window_size(&mut win);
        assert!(win.display_pending);
        assert!(win.animate_pending);
        assert_eq!(grid.pending_window_recompute_delay, None);
        // New frame size: width = 132, height = 46 + 22 = 68.
        // Top anchored: 300 + 300 == 532 + 68.
        assert_eq!(win.frame.size, NsSize::new(132.0, 68.0));
        assert_eq!(win.frame.origin.y + win.frame.size.height, 600.0);

        let removed = grid.remove_subview(10, Some(&mut win));
        assert!(removed.is_some());
        assert!(!removed.unwrap().in_superview);
        assert_eq!(grid.num_views(), 0);
        assert_eq!(grid.row_count(), 0);
        assert_eq!(grid.col_count(), 0);
        assert!(grid.needs_display);
    }

    #[test]
    fn checked_row_height_bounds() {
        let grid = VlcDialogGridView::new();
        assert!(matches!(
            grid.try_height_of_row(0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
