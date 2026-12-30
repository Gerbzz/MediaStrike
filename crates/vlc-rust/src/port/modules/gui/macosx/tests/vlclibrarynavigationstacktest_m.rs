//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryNavigationStackTest.m`.
//!
//! Upstream source: `modules/gui/macosx/tests/VLCLibraryNavigationStackTest.m`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (and compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Self-contained pure-Rust model of the AppKit view/responder/scroll/table
//! fixture (`VLCAppKitMockingTestCase`), `VLCLibraryPage`, and
//! `VLCLibraryNavigationStack`, together with the library navigation stack tests.

use std::collections::BTreeSet;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of rows exposed by the mocked table data source (`VLCNavigationTestRowCount`).
pub const VLC_NAVIGATION_TEST_ROW_COUNT: usize = 30;

/// Selected row index exercised by navigation restoration tests (`VLCNavigationTestSelectedRow`).
pub const VLC_NAVIGATION_TEST_SELECTED_ROW: usize = 15;

/// Default test window width in points.
pub const VLC_NAVIGATION_TEST_WINDOW_WIDTH: f64 = 480.0;

/// Default test window height in points.
pub const VLC_NAVIGATION_TEST_WINDOW_HEIGHT: f64 = 320.0;

/// Default mocked table row height in points so row 15 requires vertical scrolling
/// inside a 320pt tall scroll viewport.
pub const VLC_NAVIGATION_TEST_ROW_HEIGHT: f64 = 24.0;

/// Identifier for a mocked AppKit `NSView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ViewId(pub usize);

/// Identifier for a mocked AppKit `NSWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WindowId(pub usize);

/// Identifier for a mocked AppKit `NSViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ControllerId(pub usize);

/// Identifier for a mocked `NSTableColumn`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TableColumnId(pub usize);

/// 2D point (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Mirrors `NSEqualPoints`.
    pub fn equal(self, other: Self) -> bool {
        (self.x - other.x).abs() <= f64::EPSILON && (self.y - other.y).abs() <= f64::EPSILON
    }
}

/// 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        origin: Point::ZERO,
        size: Size::ZERO,
    };

    /// Mirrors `NSMakeRect(x, y, w, h)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }

    /// Local bounds rectangle `(0, 0, width, height)` (`NSView.bounds`).
    pub const fn bounds(self) -> Self {
        Self {
            origin: Point::ZERO,
            size: self.size,
        }
    }
}

/// Window ordering mode (`NSWindowOrderingMode`) for subview insertion.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowOrderingMode {
    Below,
    Above,
}

/// Window style flags (`NSWindowStyleMask`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WindowStyleMask {
    pub titled: bool,
}

impl WindowStyleMask {
    pub const TITLED: Self = Self { titled: true };
}

/// Window backing store mode (`NSBackingStoreType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BackingStoreType {
    Buffered,
}

/// Mocked table data source (`NSTableViewDataSource`).
pub trait TableViewDataSource {
    fn number_of_rows_in_table_view(&self, table_view: ViewId) -> usize;
}

/// Static row-count data source matching `VLCLibraryNavigationStackTest`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FixedRowTableDataSource {
    pub row_count: usize,
}

impl Default for FixedRowTableDataSource {
    fn default() -> Self {
        Self {
            row_count: VLC_NAVIGATION_TEST_ROW_COUNT,
        }
    }
}

impl TableViewDataSource for FixedRowTableDataSource {
    fn number_of_rows_in_table_view(&self, _table_view: ViewId) -> usize {
        self.row_count
    }
}

/// Kind-specific state attached to a mocked `NSView`.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewKind {
    Plain,
    Scroll {
        has_vertical_scroller: bool,
        content_origin: Point,
        document_view: Option<ViewId>,
    },
    Table {
        columns: Vec<String>,
        has_header_view: bool,
        row_count: usize,
        row_height: f64,
        selected_rows: BTreeSet<usize>,
    },
}

/// Mocked AppKit `NSView`.
#[derive(Debug, Clone, PartialEq)]
pub struct MockView {
    pub id: ViewId,
    pub frame: Rect,
    pub superview: Option<ViewId>,
    pub subviews: Vec<ViewId>,
    pub root_window: Option<WindowId>,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constraints_filled_superview: bool,
    pub kind: ViewKind,
}

impl MockView {
    pub fn bounds(&self) -> Rect {
        match &self.kind {
            ViewKind::Scroll { content_origin, .. } => Rect {
                origin: *content_origin,
                size: self.frame.size,
            },
            _ => self.frame.bounds(),
        }
    }
}

/// Mocked AppKit `NSWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct MockWindow {
    pub id: WindowId,
    pub content_view: ViewId,
    pub style_mask: WindowStyleMask,
    pub backing: BackingStoreType,
    pub released_when_closed: bool,
    pub is_closed: bool,
    pub first_responder: Option<ViewId>,
}

/// Mocked AppKit `NSViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct MockViewController {
    pub id: ControllerId,
    pub view: ViewId,
}

/// Pure-Rust port of `VLCLibraryPage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryPage {
    pub view: ViewId,
    pub shows_page_title: bool,
}

impl VlcLibraryPage {
    pub const fn new(view: ViewId, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }
}

/// Pure-Rust port of `VLCLibraryNavigationEntry`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryNavigationEntry {
    pub page: VlcLibraryPage,
    pub controller: Option<ControllerId>,
    pub focus_view: Option<ViewId>,
    pub overlay: bool,
}

/// Deterministic AppKit-mocking arena used to run `VLCLibraryNavigationStack` tests
/// in pure safe Rust without Objective-C runtime or GUI dependencies.
#[derive(Debug, Default)]
pub struct AppKitMockEnvironment {
    views: Vec<MockView>,
    windows: Vec<MockWindow>,
    controllers: Vec<MockViewController>,
}

impl AppKitMockEnvironment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create_view(&mut self, frame: Rect) -> ViewId {
        self.insert_view(frame, ViewKind::Plain)
    }

    pub fn create_scroll_view(&mut self, frame: Rect, has_vertical_scroller: bool) -> ViewId {
        self.insert_view(
            frame,
            ViewKind::Scroll {
                has_vertical_scroller,
                content_origin: Point::ZERO,
                document_view: None,
            },
        )
    }

    pub fn create_table_view(&mut self, frame: Rect) -> ViewId {
        self.insert_view(
            frame,
            ViewKind::Table {
                columns: Vec::new(),
                has_header_view: true,
                row_count: 0,
                row_height: VLC_NAVIGATION_TEST_ROW_HEIGHT,
                selected_rows: BTreeSet::new(),
            },
        )
    }

    fn insert_view(&mut self, frame: Rect, kind: ViewKind) -> ViewId {
        let id = ViewId(self.views.len());
        self.views.push(MockView {
            id,
            frame,
            superview: None,
            subviews: Vec::new(),
            root_window: None,
            hidden: false,
            translates_autoresizing_mask_into_constraints: true,
            constraints_filled_superview: false,
            kind,
        });
        id
    }

    /// Mirrors `VLCNavigationTestController(void)`.
    pub fn create_navigation_test_controller(&mut self) -> ControllerId {
        let view = self.create_view(Rect::ZERO);
        let id = ControllerId(self.controllers.len());
        self.controllers.push(MockViewController { id, view });
        id
    }

    pub fn controller_view(&self, controller: ControllerId) -> Option<ViewId> {
        self.controllers.get(controller.0).map(|c| c.view)
    }

    /// Mirrors `[[NSWindow alloc] initWithContentRect:styleMask:backing:defer:]`.
    pub fn create_window(
        &mut self,
        content_rect: Rect,
        style_mask: WindowStyleMask,
        backing: BackingStoreType,
        _defer: bool,
    ) -> WindowId {
        let id = WindowId(self.windows.len());
        let content_view = self.create_view(content_rect.bounds());
        self.views[content_view.0].root_window = Some(id);
        self.windows.push(MockWindow {
            id,
            content_view,
            style_mask,
            backing,
            released_when_closed: true,
            is_closed: false,
            first_responder: None,
        });
        id
    }

    pub fn window(&self, id: WindowId) -> Option<&MockWindow> {
        self.windows.get(id.0)
    }

    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut MockWindow> {
        self.windows.get_mut(id.0)
    }

    pub fn close_window(&mut self, id: WindowId) {
        if let Some(win) = self.windows.get_mut(id.0) {
            win.is_closed = true;
            win.first_responder = None;
        }
    }

    pub fn view(&self, id: ViewId) -> Option<&MockView> {
        self.views.get(id.0)
    }

    pub fn view_mut(&mut self, id: ViewId) -> Option<&mut MockView> {
        self.views.get_mut(id.0)
    }

    pub fn superview(&self, view: ViewId) -> Option<ViewId> {
        self.views.get(view.0).and_then(|v| v.superview)
    }

    pub fn subviews(&self, view: ViewId) -> &[ViewId] {
        self.views
            .get(view.0)
            .map(|v| v.subviews.as_slice())
            .unwrap_or(&[])
    }

    pub fn is_hidden(&self, view: ViewId) -> bool {
        self.views.get(view.0).is_some_and(|v| v.hidden)
    }

    pub fn set_hidden(&mut self, view: ViewId, hidden: bool) {
        if let Some(v) = self.views.get_mut(view.0) {
            v.hidden = hidden;
        }
    }

    pub fn remove_from_superview(&mut self, view: ViewId) {
        let Some(old_parent) = self.views.get(view.0).and_then(|v| v.superview) else {
            return;
        };
        if let Some(parent) = self.views.get_mut(old_parent.0) {
            parent.subviews.retain(|&child| child != view);
        }
        if let Some(child) = self.views.get_mut(view.0) {
            child.superview = None;
            child.constraints_filled_superview = false;
        }
    }

    pub fn add_subview(&mut self, parent: ViewId, child: ViewId) {
        if parent == child || parent.0 >= self.views.len() || child.0 >= self.views.len() {
            return;
        }
        if self.is_descendant_of(parent, child) {
            return;
        }
        self.remove_from_superview(child);
        self.views[child.0].superview = Some(parent);
        self.views[parent.0].subviews.push(child);
    }

    pub fn add_subview_positioned(
        &mut self,
        parent: ViewId,
        child: ViewId,
        place: WindowOrderingMode,
        relative_to: ViewId,
    ) {
        if parent == child || parent.0 >= self.views.len() || child.0 >= self.views.len() {
            return;
        }
        if self.is_descendant_of(parent, child) {
            return;
        }
        self.remove_from_superview(child);
        self.views[child.0].superview = Some(parent);
        let subviews = &mut self.views[parent.0].subviews;
        if let Some(pos) = subviews.iter().position(|&v| v == relative_to) {
            let insert_idx = match place {
                WindowOrderingMode::Below => pos,
                WindowOrderingMode::Above => pos + 1,
            };
            subviews.insert(insert_idx, child);
        } else {
            subviews.push(child);
        }
    }

    /// Mirrors `-[NSView isDescendantOf:]`.
    pub fn is_descendant_of(&self, view: ViewId, ancestor: ViewId) -> bool {
        let mut cursor = Some(view);
        let mut steps = 0usize;
        while let Some(curr) = cursor {
            if curr == ancestor {
                return true;
            }
            if steps > self.views.len() {
                break;
            }
            steps += 1;
            cursor = self.views.get(curr.0).and_then(|v| v.superview);
        }
        false
    }

    /// Mirrors `NSView.window`.
    pub fn view_window(&self, view: ViewId) -> Option<WindowId> {
        let mut cursor = Some(view);
        let mut steps = 0usize;
        while let Some(curr) = cursor {
            let node = self.views.get(curr.0)?;
            if let Some(win_id) = node.root_window {
                let win = self.windows.get(win_id.0)?;
                return if win.is_closed { None } else { Some(win_id) };
            }
            if steps > self.views.len() {
                break;
            }
            steps += 1;
            cursor = node.superview;
        }
        None
    }

    pub fn make_first_responder(&mut self, window: WindowId, view: ViewId) -> bool {
        if self.view_window(view) != Some(window) {
            return false;
        }
        if let Some(win) = self.windows.get_mut(window.0) {
            win.first_responder = Some(view);
            true
        } else {
            false
        }
    }

    pub fn first_responder(&self, window: WindowId) -> Option<ViewId> {
        self.windows.get(window.0).and_then(|w| w.first_responder)
    }

    pub fn add_table_column(&mut self, table_view: ViewId, identifier: impl Into<String>) {
        if let Some(MockView {
            kind: ViewKind::Table { columns, .. },
            ..
        }) = self.views.get_mut(table_view.0)
        {
            columns.push(identifier.into());
        }
    }

    pub fn set_table_header_visible(&mut self, table_view: ViewId, visible: bool) {
        if let Some(MockView {
            kind: ViewKind::Table {
                has_header_view, ..
            },
            ..
        }) = self.views.get_mut(table_view.0)
        {
            *has_header_view = visible;
        }
    }

    pub fn set_scroll_document_view(&mut self, scroll_view: ViewId, document_view: ViewId) {
        if let Some(MockView {
            kind:
                ViewKind::Scroll {
                    document_view: slot,
                    ..
                },
            ..
        }) = self.views.get_mut(scroll_view.0)
        {
            *slot = Some(document_view);
        }
        self.add_subview(scroll_view, document_view);
    }

    pub fn reload_table_data(&mut self, table_view: ViewId, data_source: &dyn TableViewDataSource) {
        let count = data_source.number_of_rows_in_table_view(table_view);
        if let Some(MockView {
            kind:
                ViewKind::Table {
                    row_count,
                    selected_rows,
                    ..
                },
            ..
        }) = self.views.get_mut(table_view.0)
        {
            *row_count = count;
            selected_rows.retain(|&r| r < count);
        }
    }

    pub fn select_table_row(
        &mut self,
        table_view: ViewId,
        row: usize,
        by_extending_selection: bool,
    ) {
        if let Some(MockView {
            kind:
                ViewKind::Table {
                    row_count,
                    selected_rows,
                    ..
                },
            ..
        }) = self.views.get_mut(table_view.0)
        {
            if !by_extending_selection {
                selected_rows.clear();
            }
            if row < *row_count {
                selected_rows.insert(row);
            }
        }
    }

    pub fn selected_table_row(&self, table_view: ViewId) -> Option<usize> {
        match self.views.get(table_view.0) {
            Some(MockView {
                kind: ViewKind::Table { selected_rows, .. },
                ..
            }) => selected_rows.iter().next().copied(),
            _ => None,
        }
    }

    /// Mirrors `-[NSTableView scrollRowToVisible:]` by adjusting the enclosing
    /// `NSScrollView`'s content origin so the target row rectangle is visible.
    pub fn scroll_row_to_visible(&mut self, table_view: ViewId, row: usize) {
        let (row_count, row_height, table_parent) = match self.views.get(table_view.0) {
            Some(MockView {
                superview,
                kind:
                    ViewKind::Table {
                        row_count,
                        row_height,
                        ..
                    },
                ..
            }) => (*row_count, *row_height, *superview),
            _ => return,
        };
        if row >= row_count {
            return;
        }
        let Some(scroll_id) = table_parent else {
            return;
        };
        let Some(scroll_view) = self.views.get_mut(scroll_id.0) else {
            return;
        };
        let viewport_height = scroll_view.frame.size.height;
        let ViewKind::Scroll { content_origin, .. } = &mut scroll_view.kind else {
            return;
        };

        let row_top = (row as f64) * row_height;
        let row_bottom = row_top + row_height;
        if row_top < content_origin.y {
            content_origin.y = row_top;
        } else if row_bottom > content_origin.y + viewport_height {
            content_origin.y = (row_bottom - viewport_height).max(0.0);
        }
    }

    pub fn scroll_content_origin(&self, scroll_view: ViewId) -> Option<Point> {
        match self.views.get(scroll_view.0) {
            Some(MockView {
                kind: ViewKind::Scroll { content_origin, .. },
                ..
            }) => Some(*content_origin),
            _ => None,
        }
    }
}

/// Pure-Rust port of `VLCLibraryNavigationStack` (`modules/gui/macosx/library/VLCLibraryNavigationStack.m`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryNavigationStack {
    target_view: Option<ViewId>,
    loading_overlay_view: Option<ViewId>,
    entries: Vec<VlcLibraryNavigationEntry>,
}

impl VlcLibraryNavigationStack {
    pub fn new(target_view: Option<ViewId>, loading_overlay_view: Option<ViewId>) -> Self {
        Self {
            target_view,
            loading_overlay_view,
            entries: Vec::new(),
        }
    }

    pub fn current_page(&self) -> Option<&VlcLibraryPage> {
        self.entries.last().map(|e| &e.page)
    }

    fn origin_entry(&self) -> Option<&VlcLibraryNavigationEntry> {
        self.entries.iter().rev().find(|e| e.controller.is_none())
    }

    pub fn original_view(&self) -> Option<ViewId> {
        if self.current_controller().is_some() {
            self.origin_entry().map(|e| e.page.view)
        } else {
            None
        }
    }

    pub fn current_controller(&self) -> Option<ControllerId> {
        self.entries.last().and_then(|e| e.controller)
    }

    pub fn replace_root_page(
        &mut self,
        env: &mut AppKitMockEnvironment,
        page: Option<VlcLibraryPage>,
    ) {
        self.dismiss(env);
        self.entries.clear();
        if let Some(root_page) = page {
            self.entries.push(VlcLibraryNavigationEntry {
                page: root_page,
                controller: None,
                focus_view: None,
                overlay: false,
            });
        }
    }

    pub fn push_overlay_page(&mut self, env: &mut AppKitMockEnvironment, page: VlcLibraryPage) {
        self.dismiss(env);
        self.entries.push(VlcLibraryNavigationEntry {
            page,
            controller: None,
            focus_view: None,
            overlay: true,
        });
    }

    pub fn dismiss_overlay_for_view(
        &mut self,
        env: &mut AppKitMockEnvironment,
        view: ViewId,
    ) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.overlay && entry.page.view == view)
        else {
            return false;
        };

        let is_origin = self
            .entries
            .iter()
            .rposition(|e| e.controller.is_none())
            == Some(index);
        if is_origin {
            self.dismiss(env);
        }
        self.entries.remove(index);
        true
    }

    pub fn push_controller(
        &mut self,
        env: &mut AppKitMockEnvironment,
        controller: ControllerId,
        shows_page_title: bool,
        source_view: ViewId,
    ) -> bool {
        let Some(target_view) = self.target_view else {
            return false;
        };
        let Some(current_view) = self.current_page().map(|p| p.view) else {
            return false;
        };
        let Some(controller_view) = env.controller_view(controller) else {
            return false;
        };
        if env.superview(current_view) != Some(target_view)
            || !env.is_descendant_of(source_view, current_view)
        {
            return false;
        }

        if self.current_controller().is_none() {
            if let Some(last) = self.entries.last_mut() {
                last.focus_view = Some(source_view);
            }
            env.set_hidden(current_view, true);
        } else {
            env.remove_from_superview(current_view);
        }

        self.entries.push(VlcLibraryNavigationEntry {
            page: VlcLibraryPage::new(controller_view, shows_page_title),
            controller: Some(controller),
            focus_view: None,
            overlay: false,
        });
        self.show_current_view(env);
        true
    }

    pub fn go_back(&mut self, env: &mut AppKitMockEnvironment) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(view) = self.current_page().map(|p| p.view) {
            env.remove_from_superview(view);
        }
        self.entries.pop();

        if self.current_controller().is_some() {
            self.show_current_view(env);
            return;
        }

        if let Some(view) = self.current_page().map(|p| p.view) {
            env.set_hidden(view, false);
        }
        let focus_view = self.entries.last_mut().and_then(|e| e.focus_view.take());
        let window = self.target_view.and_then(|tv| env.view_window(tv));
        if let (Some(fv), Some(win)) = (focus_view, window) {
            if env.view_window(fv) == Some(win) {
                env.make_first_responder(win, fv);
            }
        }
    }

    pub fn dismiss_from_view(&mut self, env: &AppKitMockEnvironment, view: ViewId) -> bool {
        if self.current_controller().is_none() {
            return false;
        }
        let Some(focus_view) = self.origin_entry().and_then(|e| e.focus_view) else {
            return false;
        };
        env.is_descendant_of(focus_view, view)
    }

    /// Dismisses active controller entries and restores the underlying root/overlay view.
    pub fn dismiss_and_check_from_view(
        &mut self,
        env: &mut AppKitMockEnvironment,
        view: ViewId,
    ) -> bool {
        if !self.dismiss_from_view(env, view) {
            return false;
        }
        self.dismiss(env);
        true
    }

    pub fn dismiss(&mut self, env: &mut AppKitMockEnvironment) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(view) = self.current_page().map(|p| p.view) {
            env.remove_from_superview(view);
        }
        while self.current_controller().is_some() {
            self.entries.pop();
        }
        if let Some(view) = self.current_page().map(|p| p.view) {
            env.set_hidden(view, false);
        }
        if let Some(last) = self.entries.last_mut() {
            last.focus_view = None;
        }
    }

    fn show_current_view(&self, env: &mut AppKitMockEnvironment) {
        let Some(target_view) = self.target_view else {
            return;
        };
        let Some(view) = self.current_page().map(|p| p.view) else {
            return;
        };
        if let Some(v) = env.view_mut(view) {
            v.translates_autoresizing_mask_into_constraints = false;
        }
        if let Some(overlay) = self.loading_overlay_view {
            if env.superview(overlay) == Some(target_view) {
                env.add_subview_positioned(target_view, view, WindowOrderingMode::Below, overlay);
            } else {
                env.add_subview(target_view, view);
            }
        } else {
            env.add_subview(target_view, view);
        }
        if let Some(v) = env.view_mut(view) {
            v.constraints_filled_superview = true;
        }
    }
}

/// Assertion error returned by test verification helpers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NavigationTestAssertionError {
    pub message: String,
}

impl fmt::Display for NavigationTestAssertionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for NavigationTestAssertionError {}

fn ensure(cond: bool, msg: impl Into<String>) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.into()))
    }
}

/// Pure-Rust port of `@interface VLCLibraryNavigationStackTest : VLCAppKitMockingTestCase <NSTableViewDataSource>`.
#[derive(Debug)]
pub struct VlcLibraryNavigationStackTest {
    pub env: AppKitMockEnvironment,
    pub window: WindowId,
    pub target_view: ViewId,
    pub original_view: ViewId,
    pub root_page: VlcLibraryPage,
    pub overlay_view: ViewId,
    pub scroll_view: ViewId,
    pub table_view: ViewId,
    pub stack: VlcLibraryNavigationStack,
}

impl TableViewDataSource for VlcLibraryNavigationStackTest {
    fn number_of_rows_in_table_view(&self, _table_view: ViewId) -> usize {
        VLC_NAVIGATION_TEST_ROW_COUNT
    }
}

impl VlcLibraryNavigationStackTest {
    /// Mirrors `-[VLCLibraryNavigationStackTest setUp]`.
    pub fn set_up() -> Self {
        let mut env = AppKitMockEnvironment::new();
        let frame = Rect::new(
            0.0,
            0.0,
            VLC_NAVIGATION_TEST_WINDOW_WIDTH,
            VLC_NAVIGATION_TEST_WINDOW_HEIGHT,
        );
        let window = env.create_window(
            frame,
            WindowStyleMask::TITLED,
            BackingStoreType::Buffered,
            false,
        );
        if let Some(win) = env.window_mut(window) {
            win.released_when_closed = false;
        }
        let target_view = env.window(window).expect("created window").content_view;
        let target_bounds = env.view(target_view).expect("target view").bounds();

        let original_view = env.create_view(target_bounds);
        env.add_subview(target_view, original_view);

        let original_bounds = env.view(original_view).expect("original view").bounds();
        let scroll_view = env.create_scroll_view(original_bounds, true);
        env.add_subview(original_view, scroll_view);

        let scroll_bounds = env.view(scroll_view).expect("scroll view").bounds();
        let table_view = env.create_table_view(scroll_bounds);
        env.add_table_column(table_view, "tracks");
        env.set_table_header_visible(table_view, false);
        env.set_scroll_document_view(scroll_view, table_view);

        let data_source = FixedRowTableDataSource::default();
        env.reload_table_data(table_view, &data_source);

        let overlay_view = env.create_view(target_bounds);
        env.add_subview(target_view, overlay_view);
        env.set_hidden(overlay_view, true);

        let mut stack = VlcLibraryNavigationStack::new(Some(target_view), Some(overlay_view));
        let root_page = VlcLibraryPage::new(original_view, true);
        stack.replace_root_page(&mut env, Some(root_page.clone()));

        Self {
            env,
            window,
            target_view,
            original_view,
            root_page,
            overlay_view,
            scroll_view,
            table_view,
            stack,
        }
    }

    /// Mirrors `-[VLCLibraryNavigationStackTest tearDown]`.
    pub fn tear_down(&mut self) {
        self.env.close_window(self.window);
    }

    /// Mirrors `-[VLCLibraryNavigationStackTest testNestedBackRestoresTheOriginalPageSelectionScrollAndFocus]`.
    pub fn test_nested_back_restores_the_original_page_selection_scroll_and_focus(
        &mut self,
    ) -> VlcResult<()> {
        self.env
            .select_table_row(self.table_view, VLC_NAVIGATION_TEST_SELECTED_ROW, false);
        self.env
            .scroll_row_to_visible(self.table_view, VLC_NAVIGATION_TEST_SELECTED_ROW);
        let original_scroll_position = self
            .env
            .scroll_content_origin(self.scroll_view)
            .ok_or_else(|| VlcError::InvalidArg("missing scroll view origin".into()))?;
        ensure(
            original_scroll_position.y > 0.0,
            "expected scroll position y > 0 after scrolling row 15 into view",
        )?;

        let first_page = self.env.create_navigation_test_controller();
        let first_page_view = self
            .env
            .controller_view(first_page)
            .ok_or_else(|| VlcError::NoObj)?;
        let nested_source = self.env.create_view(Rect::ZERO);
        self.env.add_subview(first_page_view, nested_source);
        let second_page = self.env.create_navigation_test_controller();
        let second_page_view = self
            .env
            .controller_view(second_page)
            .ok_or_else(|| VlcError::NoObj)?;

        ensure(
            self.stack
                .push_controller(&mut self.env, first_page, false, self.table_view),
            "push first_page from table_view should succeed",
        )?;
        ensure(
            self.stack.original_view() == Some(self.original_view),
            "original_view should remain _originalView",
        )?;
        ensure(
            self.stack.current_controller() == Some(first_page),
            "current_controller should be first_page",
        )?;
        ensure(
            self.stack.current_page().map(|p| p.view) == Some(first_page_view),
            "current_page.view should be first_page.view",
        )?;
        ensure(
            self.stack
                .current_page()
                .is_some_and(|p| !p.shows_page_title),
            "first_page should not show page title",
        )?;
        ensure(
            self.env.superview(self.original_view) == Some(self.target_view),
            "original_view superview should remain target_view",
        )?;
        ensure(
            self.env.is_hidden(self.original_view),
            "original_view should be hidden while first_page is active",
        )?;
        ensure(
            self.env.subviews(self.target_view)
                == [self.original_view, first_page_view, self.overlay_view],
            "target_view subviews mismatch after pushing first_page",
        )?;

        ensure(
            self.stack
                .push_controller(&mut self.env, second_page, true, nested_source),
            "push second_page from nested_source should succeed",
        )?;
        ensure(
            self.stack.original_view() == Some(self.original_view),
            "original_view should remain _originalView on nested push",
        )?;
        ensure(
            self.stack.current_controller() == Some(second_page),
            "current_controller should be second_page",
        )?;
        ensure(
            self.stack.current_page().map(|p| p.view) == Some(second_page_view),
            "current_page.view should be second_page.view",
        )?;
        ensure(
            self.stack.current_page().is_some_and(|p| p.shows_page_title),
            "second_page should show page title",
        )?;
        ensure(
            self.env.superview(first_page_view).is_none(),
            "first_page.view should be detached when second_page is pushed",
        )?;
        ensure(
            self.env.subviews(self.target_view)
                == [self.original_view, second_page_view, self.overlay_view],
            "target_view subviews mismatch after pushing second_page",
        )?;

        self.stack.go_back(&mut self.env);
        ensure(
            self.stack.original_view() == Some(self.original_view),
            "original_view should remain _originalView after first goBack",
        )?;
        ensure(
            self.stack.current_controller() == Some(first_page),
            "current_controller should return to first_page",
        )?;
        ensure(
            self.stack.current_page().map(|p| p.view) == Some(first_page_view),
            "current_page.view should return to first_page.view",
        )?;
        ensure(
            self.stack
                .current_page()
                .is_some_and(|p| !p.shows_page_title),
            "restored first_page should keep shows_page_title=false",
        )?;
        ensure(
            self.env.superview(second_page_view).is_none(),
            "second_page.view should be detached after goBack",
        )?;
        ensure(
            self.env.is_hidden(self.original_view),
            "original_view should still be hidden on first_page",
        )?;
        ensure(
            self.env.subviews(self.target_view)
                == [self.original_view, first_page_view, self.overlay_view],
            "target_view subviews mismatch after first goBack",
        )?;

        self.stack.go_back(&mut self.env);
        ensure(
            self.stack.original_view().is_none(),
            "original_view should be None at root",
        )?;
        ensure(
            self.stack.current_controller().is_none(),
            "current_controller should be None at root",
        )?;
        ensure(
            self.stack.current_page() == Some(&self.root_page),
            "current_page should be root_page",
        )?;
        ensure(
            self.env.superview(first_page_view).is_none(),
            "first_page.view should be detached after second goBack",
        )?;
        ensure(
            !self.env.is_hidden(self.original_view),
            "original_view should be unhidden at root",
        )?;
        ensure(
            self.env.subviews(self.target_view) == [self.original_view, self.overlay_view],
            "target_view subviews mismatch at root",
        )?;
        ensure(
            self.env.first_responder(self.window) == Some(self.table_view),
            "window firstResponder should be restored to table_view",
        )?;
        ensure(
            self.env.selected_table_row(self.table_view) == Some(VLC_NAVIGATION_TEST_SELECTED_ROW),
            "table_view selected row should be preserved",
        )?;
        let restored_origin = self
            .env
            .scroll_content_origin(self.scroll_view)
            .ok_or_else(|| VlcError::InvalidArg("missing scroll view origin".into()))?;
        ensure(
            restored_origin.equal(original_scroll_position),
            "scroll view content origin should be preserved",
        )?;

        Ok(())
    }

    /// Mirrors `-[VLCLibraryNavigationStackTest testItRejectsSourcesOutsideTheCurrentPage]`.
    pub fn test_it_rejects_sources_outside_the_current_page(&mut self) -> VlcResult<()> {
        let rejected_page = self.env.create_navigation_test_controller();
        let rejected_page_view = self
            .env
            .controller_view(rejected_page)
            .ok_or_else(|| VlcError::NoObj)?;
        let detached_source = self.env.create_view(Rect::ZERO);

        ensure(
            !self
                .stack
                .push_controller(&mut self.env, rejected_page, false, detached_source),
            "detached source must be rejected",
        )?;
        ensure(
            !self
                .stack
                .push_controller(&mut self.env, rejected_page, false, self.target_view),
            "target_view outside currentPage must be rejected",
        )?;
        ensure(
            self.stack.original_view().is_none(),
            "original_view must remain None after rejections",
        )?;
        ensure(
            self.stack.current_page() == Some(&self.root_page),
            "current_page must remain root_page after rejections",
        )?;
        ensure(
            !self.env.is_hidden(self.original_view),
            "original_view must stay visible after rejections",
        )?;

        let first_page = self.env.create_navigation_test_controller();
        let first_page_view = self
            .env
            .controller_view(first_page)
            .ok_or_else(|| VlcError::NoObj)?;
        let second_page = self.env.create_navigation_test_controller();
        let second_page_view = self
            .env
            .controller_view(second_page)
            .ok_or_else(|| VlcError::NoObj)?;

        ensure(
            self.stack
                .push_controller(&mut self.env, first_page, false, self.table_view),
            "push first_page from table_view should succeed",
        )?;
        ensure(
            self.stack
                .push_controller(&mut self.env, second_page, false, first_page_view),
            "push second_page from first_page.view should succeed",
        )?;

        ensure(
            !self
                .stack
                .push_controller(&mut self.env, rejected_page, false, first_page_view),
            "source on previous controller page must be rejected",
        )?;
        ensure(
            !self
                .stack
                .push_controller(&mut self.env, rejected_page, false, self.table_view),
            "source on hidden original page must be rejected",
        )?;
        ensure(
            !self
                .stack
                .push_controller(&mut self.env, rejected_page, false, self.overlay_view),
            "overlay_view source must be rejected",
        )?;
        ensure(
            self.env.superview(rejected_page_view).is_none(),
            "rejected_page.view must not be added to any superview",
        )?;
        ensure(
            self.stack.current_controller() == Some(second_page),
            "current_controller must remain second_page",
        )?;
        ensure(
            self.env.subviews(self.target_view)
                == [self.original_view, second_page_view, self.overlay_view],
            "target_view subviews must be unchanged after rejected pushes",
        )?;

        Ok(())
    }

    /// Mirrors `-[VLCLibraryNavigationStackTest testDismissingNestedPagesAllowsNavigationFromAReplacementOriginalPage]`.
    pub fn test_dismissing_nested_pages_allows_navigation_from_a_replacement_original_page(
        &mut self,
    ) -> VlcResult<()> {
        let first_page = self.env.create_navigation_test_controller();
        let first_page_view = self
            .env
            .controller_view(first_page)
            .ok_or_else(|| VlcError::NoObj)?;
        let second_page = self.env.create_navigation_test_controller();
        let second_page_view = self
            .env
            .controller_view(second_page)
            .ok_or_else(|| VlcError::NoObj)?;

        ensure(
            self.stack
                .push_controller(&mut self.env, first_page, false, self.table_view),
            "push first_page should succeed",
        )?;
        ensure(
            self.stack
                .push_controller(&mut self.env, second_page, false, first_page_view),
            "push second_page should succeed",
        )?;

        self.stack.dismiss(&mut self.env);
        ensure(
            self.stack.original_view().is_none(),
            "original_view should be None after dismiss",
        )?;
        ensure(
            self.stack.current_controller().is_none(),
            "current_controller should be None after dismiss",
        )?;
        ensure(
            !self.env.is_hidden(self.original_view),
            "original_view should be unhidden after dismiss",
        )?;
        ensure(
            self.env.superview(first_page_view).is_none(),
            "first_page.view should have no superview after dismiss",
        )?;
        ensure(
            self.env.superview(second_page_view).is_none(),
            "second_page.view should have no superview after dismiss",
        )?;

        self.env.remove_from_superview(self.original_view);
        let target_bounds = self.env.view(self.target_view).expect("target view").bounds();
        let replacement_view = self.env.create_view(target_bounds);
        self.env.add_subview_positioned(
            self.target_view,
            replacement_view,
            WindowOrderingMode::Below,
            self.overlay_view,
        );
        let replacement_page = VlcLibraryPage::new(replacement_view, false);
        self.stack
            .replace_root_page(&mut self.env, Some(replacement_page.clone()));

        ensure(
            self.stack
                .push_controller(&mut self.env, first_page, false, replacement_view),
            "push first_page from replacement_view should succeed",
        )?;
        ensure(
            self.stack.original_view() == Some(replacement_view),
            "original_view should be replacement_view",
        )?;
        ensure(
            self.env.is_hidden(replacement_view),
            "replacement_view should be hidden while first_page is pushed",
        )?;

        self.stack.go_back(&mut self.env);
        ensure(
            self.stack.original_view().is_none(),
            "original_view should be None after goBack to replacement root",
        )?;
        ensure(
            self.stack.current_controller().is_none(),
            "current_controller should be None after goBack to replacement root",
        )?;
        ensure(
            self.stack.current_page() == Some(&replacement_page),
            "current_page should be replacement_page",
        )?;
        ensure(
            !self.env.is_hidden(replacement_view),
            "replacement_view should be visible after goBack",
        )?;
        ensure(
            self.env.subviews(self.target_view) == [replacement_view, self.overlay_view],
            "target_view subviews should be [replacement_view, overlay_view]",
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nested_back_restores_original_page_selection_scroll_and_focus() {
        let mut fixture = VlcLibraryNavigationStackTest::set_up();
        assert_eq!(
            fixture.number_of_rows_in_table_view(fixture.table_view),
            VLC_NAVIGATION_TEST_ROW_COUNT
        );
        fixture
            .test_nested_back_restores_the_original_page_selection_scroll_and_focus()
            .expect("nested back restoration test should pass");
        fixture.tear_down();
    }

    #[test]
    fn test_rejects_sources_outside_current_page() {
        let mut fixture = VlcLibraryNavigationStackTest::set_up();
        fixture
            .test_it_rejects_sources_outside_the_current_page()
            .expect("rejecting outside sources test should pass");
        fixture.tear_down();
    }

    #[test]
    fn test_dismissing_nested_pages_allows_replacement_original_page() {
        let mut fixture = VlcLibraryNavigationStackTest::set_up();
        fixture
            .test_dismissing_nested_pages_allows_navigation_from_a_replacement_original_page()
            .expect("dismiss and replacement root page test should pass");
        fixture.tear_down();
    }

    #[test]
    fn test_overlay_and_dismiss_from_view_edge_cases() {
        let mut fixture = VlcLibraryNavigationStackTest::set_up();
        let first_page = fixture.env.create_navigation_test_controller();
        assert!(fixture.stack.push_controller(
            &mut fixture.env,
            first_page,
            true,
            fixture.table_view
        ));
        assert!(!fixture
            .stack
            .dismiss_and_check_from_view(&mut fixture.env, fixture.overlay_view));
        assert!(fixture
            .stack
            .dismiss_and_check_from_view(&mut fixture.env, fixture.original_view));
        assert!(fixture.stack.current_controller().is_none());

        let overlay_view = fixture.env.create_view(Rect::ZERO);
        let overlay_page = VlcLibraryPage::new(overlay_view, false);
        fixture
            .stack
            .push_overlay_page(&mut fixture.env, overlay_page.clone());
        assert_eq!(fixture.stack.current_page(), Some(&overlay_page));
        assert!(fixture
            .stack
            .dismiss_overlay_for_view(&mut fixture.env, overlay_view));
        assert!(!fixture
            .stack
            .dismiss_overlay_for_view(&mut fixture.env, overlay_view));
        fixture.tear_down();
    }
}
