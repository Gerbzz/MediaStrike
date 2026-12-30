//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarOutlineView.h`
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarOutlineView.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Pure-Rust declaration and backing state model for
//! `VLCLibraryWindowNavigationSidebarOutlineView` (an `NSOutlineView` subclass
//! exposing `- (void)refreshDisclosureCaret` and managing disclosure-caret
//! visibility, row selection updates, and bookmark context menus).

use std::collections::BTreeSet;

use crate::prelude::*;

/// Minimal 2D rectangle mirroring Cocoa's `NSRect` (`NSZeroRect` when zeroed).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct OutlineRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl OutlineRect {
    /// Equivalent to AppKit's `NSZeroRect`.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Constructs a new `OutlineRect`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when this rectangle equals `OutlineRect::ZERO`.
    pub fn is_zero(self) -> bool {
        self == Self::ZERO
    }
}

/// Metadata describing a bookmarked location in the navigation sidebar
/// (`VLCLibrarySegmentBookmarkedLocation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SidebarBookmarkedLocation {
    pub name: String,
    pub mrl: String,
    pub meta: VlcMeta,
}

impl SidebarBookmarkedLocation {
    /// Creates a new bookmarked location descriptor.
    pub fn new(name: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mrl: mrl.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Payload carried by a sidebar segment (`VLCLibrarySegment.representedObject`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum SidebarSegmentPayload {
    #[default]
    None,
    Numeric(i64),
    BookmarkedLocation(SidebarBookmarkedLocation),
}

/// Node in the navigation sidebar outline tree (`NSTreeNode` wrapping `VLCLibrarySegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarOutlineNode {
    /// Stable node identifier used when reloading individual outline items.
    pub item_id: u64,
    /// Segment discriminant (`VLCLibrarySegmentType`).
    pub segment_type: i32,
    /// Optional represented object (numeric segment ID or bookmarked location).
    pub payload: SidebarSegmentPayload,
    /// Child segment nodes under this node.
    pub child_nodes: Vec<SidebarOutlineNode>,
    /// Default disclosure cell frame returned when the caret is visible.
    pub default_outline_cell_x: i32,
    pub default_outline_cell_y: i32,
    pub default_outline_cell_w: i32,
    pub default_outline_cell_h: i32,
}

impl SidebarOutlineNode {
    /// Creates a leaf or expandable sidebar outline node.
    pub fn new(item_id: u64, segment_type: i32) -> Self {
        Self {
            item_id,
            segment_type,
            payload: SidebarSegmentPayload::None,
            child_nodes: Vec::new(),
            default_outline_cell_x: 4,
            default_outline_cell_y: 2,
            default_outline_cell_w: 12,
            default_outline_cell_h: 12,
        }
    }

    /// Attaches a payload to this node.
    pub fn with_payload(mut self, payload: SidebarSegmentPayload) -> Self {
        self.payload = payload;
        self
    }

    /// Attaches child nodes, making this node expandable.
    pub fn with_children(mut self, children: Vec<SidebarOutlineNode>) -> Self {
        self.child_nodes = children;
        self
    }

    /// Returns `true` if the node has children and can be expanded.
    pub fn is_expandable(&self) -> bool {
        !self.child_nodes.is_empty()
    }

    /// Returns the default disclosure cell frame as an `OutlineRect`.
    pub fn default_outline_cell_frame(&self) -> OutlineRect {
        OutlineRect::new(
            f64::from(self.default_outline_cell_x),
            f64::from(self.default_outline_cell_y),
            f64::from(self.default_outline_cell_w),
            f64::from(self.default_outline_cell_h),
        )
    }
}

/// Context menu item descriptor produced for bookmark rows (`NSMenuItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarContextMenuItem {
    pub title: String,
    pub action: String,
    pub bookmark: SidebarBookmarkedLocation,
}

/// Context menu descriptor produced by `menuForEvent:` (`NSMenu`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarContextMenu {
    pub title: String,
    pub items: Vec<SidebarContextMenuItem>,
}

/// Interface contract declared by `VLCLibraryWindowNavigationSidebarOutlineView.h`.
pub trait VlcLibraryWindowNavigationSidebarOutlineViewApi {
    /// Refreshes disclosure carets on expandable rows and schedules redraw (`- (void)refreshDisclosureCaret`).
    fn refresh_disclosure_caret(&mut self);
}

/// Pure-Rust port of `VLCLibraryWindowNavigationSidebarOutlineView` (`NSOutlineView` subclass).
///
/// Mirrors the header declaration (`- (void)refreshDisclosureCaret`) and models
/// the outline view state required to compute disclosure-caret visibility,
/// reload expandable items, update selection, and manage bookmark context menus.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryWindowNavigationSidebarOutlineView {
    rows: Vec<SidebarOutlineNode>,
    selected_row: Option<usize>,
    reloaded_item_ids: Vec<u64>,
    needs_display: bool,
    display_pass_count: u64,
    bookmarked_locations: Vec<String>,
    removed_bookmark_notifications: Vec<SidebarBookmarkedLocation>,
}

impl VlcLibraryWindowNavigationSidebarOutlineView {
    /// Creates an empty `VlcLibraryWindowNavigationSidebarOutlineView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an outline view populated with flattened visible rows.
    pub fn with_rows(rows: Vec<SidebarOutlineNode>) -> Self {
        Self {
            rows,
            ..Self::default()
        }
    }

    /// Replaces the visible outline rows.
    pub fn set_rows(&mut self, rows: Vec<SidebarOutlineNode>) {
        self.rows = rows;
        if let Some(sel) = self.selected_row
            && sel >= self.rows.len()
        {
            self.selected_row = None;
        }
    }

    /// Returns the visible rows (`numberOfRows` = `rows().len()`).
    pub fn rows(&self) -> &[SidebarOutlineNode] {
        &self.rows
    }

    /// Returns the number of rows currently visible (`NSOutlineView.numberOfRows`).
    pub fn number_of_rows(&self) -> usize {
        self.rows.len()
    }

    /// Returns the item at `row`, if within bounds (`itemAtRow:`).
    pub fn item_at_row(&self, row: usize) -> Option<&SidebarOutlineNode> {
        self.rows.get(row)
    }

    /// Returns the currently selected row index, if any (`selectedRow`).
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_row
    }

    /// Returns `true` when the item at `row` is expandable (`isExpandable:`).
    pub fn is_expandable_at_row(&self, row: usize) -> bool {
        self.rows.get(row).is_some_and(SidebarOutlineNode::is_expandable)
    }

    /// Sets the tracked bookmarked MRL list (mirrors `NSUserDefaults` storage).
    pub fn set_bookmarked_locations(&mut self, mrls: Vec<String>) {
        self.bookmarked_locations = mrls;
    }

    /// Returns the currently tracked bookmarked MRLs.
    pub fn bookmarked_locations(&self) -> &[String] {
        &self.bookmarked_locations
    }

    /// Returns the item IDs passed to `reloadItem:reloadChildren:NO` during the
    /// most recent `refresh_disclosure_caret` call.
    pub fn reloaded_item_ids(&self) -> &[u64] {
        &self.reloaded_item_ids
    }

    /// Returns whether the view currently needs display (`needsDisplay`).
    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Returns how many times `displayIfNeeded` flushed a pending redraw.
    pub fn display_pass_count(&self) -> u64 {
        self.display_pass_count
    }

    /// Returns the notifications emitted for removed bookmarks.
    pub fn removed_bookmark_notifications(&self) -> &[SidebarBookmarkedLocation] {
        &self.removed_bookmark_notifications
    }

    /// Returns `true` if the disclosure caret at `row` should be hidden because
    /// collapsing the expandable node would be disabled while one of its child
    /// segment types is selected.
    pub fn should_hide_disclosure_caret_at_row(&self, row: usize) -> bool {
        let Some(node) = self.item_at_row(row) else {
            return false;
        };
        if !node.is_expandable() {
            return false;
        }
        let Some(selected_idx) = self.selected_row else {
            return false;
        };
        let Some(selected_node) = self.item_at_row(selected_idx) else {
            return false;
        };

        node.child_nodes
            .iter()
            .any(|child| child.segment_type == selected_node.segment_type)
    }

    /// Returns the disclosure cell frame for `row` (`frameOfOutlineCellAtRow:`),
    /// returning `OutlineRect::ZERO` when the caret should be hidden.
    pub fn frame_of_outline_cell_at_row(&self, row: usize) -> OutlineRect {
        if self.should_hide_disclosure_caret_at_row(row) {
            return OutlineRect::ZERO;
        }
        self.item_at_row(row)
            .map_or(OutlineRect::ZERO, SidebarOutlineNode::default_outline_cell_frame)
    }

    /// Selects row indexes and refreshes disclosure carets (`selectRowIndexes:byExtendingSelection:`).
    pub fn select_row_indexes(&mut self, indexes: &BTreeSet<usize>, extending: bool) {
        let valid_first = indexes.iter().copied().find(|&idx| idx < self.rows.len());
        if extending {
            if let Some(idx) = valid_first {
                self.selected_row = Some(idx);
            }
        } else {
            self.selected_row = valid_first;
        }
        self.refresh_disclosure_caret();
    }

    /// Reloads all expandable items without reloading their children and triggers
    /// a display pass (`- (void)refreshDisclosureCaret`).
    pub fn refresh_disclosure_caret(&mut self) {
        self.reloaded_item_ids.clear();
        for row in 0..self.rows.len() {
            if self.rows[row].is_expandable() {
                self.reloaded_item_ids.push(self.rows[row].item_id);
            }
        }
        self.needs_display = true;
        self.display_if_needed();
    }

    /// Flushes a pending display pass when `needs_display` is set (`displayIfNeeded`).
    pub fn display_if_needed(&mut self) {
        if self.needs_display {
            self.needs_display = false;
            self.display_pass_count = self.display_pass_count.saturating_add(1);
        }
    }

    /// Builds a context menu for `row` when it represents a bookmarked location (`menuForEvent:`).
    pub fn menu_for_row(&self, row: usize) -> Option<SidebarContextMenu> {
        let node = self.item_at_row(row)?;
        match &node.payload {
            SidebarSegmentPayload::Numeric(_) | SidebarSegmentPayload::None => None,
            SidebarSegmentPayload::BookmarkedLocation(descriptor) => Some(SidebarContextMenu {
                title: descriptor.name.clone(),
                items: vec![SidebarContextMenuItem {
                    title: "Remove Bookmark".to_string(),
                    action: "removeBookmark:".to_string(),
                    bookmark: descriptor.clone(),
                }],
            }),
        }
    }

    /// Removes the bookmark referenced by `descriptor` and records the notification (`removeBookmark:`).
    pub fn remove_bookmark(&mut self, descriptor: &SidebarBookmarkedLocation) -> VlcResult<()> {
        if descriptor.mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "bookmark descriptor MRL cannot be empty".to_string(),
            ));
        }

        let before = self.bookmarked_locations.len();
        self.bookmarked_locations
            .retain(|mrl| mrl != &descriptor.mrl);
        if self.bookmarked_locations.len() == before {
            return Err(VlcError::NotFound(format!(
                "bookmark MRL not found: {}",
                descriptor.mrl
            )));
        }

        self.removed_bookmark_notifications.push(descriptor.clone());
        Ok(())
    }
}

impl VlcLibraryWindowNavigationSidebarOutlineViewApi
    for VlcLibraryWindowNavigationSidebarOutlineView
{
    fn refresh_disclosure_caret(&mut self) {
        VlcLibraryWindowNavigationSidebarOutlineView::refresh_disclosure_caret(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_disclosure_caret_when_child_segment_is_selected() {
        let child = SidebarOutlineNode::new(2, 42);
        let parent = SidebarOutlineNode::new(1, 10).with_children(vec![child.clone()]);
        let other = SidebarOutlineNode::new(3, 99);

        let mut view = VlcLibraryWindowNavigationSidebarOutlineView::with_rows(vec![
            parent, child, other,
        ]);

        assert!(!view.should_hide_disclosure_caret_at_row(0));
        assert!(!view.frame_of_outline_cell_at_row(0).is_zero());

        let mut selection = BTreeSet::new();
        selection.insert(1);
        view.select_row_indexes(&selection, false);

        assert!(view.should_hide_disclosure_caret_at_row(0));
        assert_eq!(view.frame_of_outline_cell_at_row(0), OutlineRect::ZERO);
        assert!(!view.should_hide_disclosure_caret_at_row(2));
    }

    #[test]
    fn refresh_disclosure_caret_reloads_only_expandable_rows_and_flushes_display() {
        let child = SidebarOutlineNode::new(11, 2);
        let parent = SidebarOutlineNode::new(10, 1).with_children(vec![child.clone()]);
        let leaf = SidebarOutlineNode::new(12, 3);

        let mut view =
            VlcLibraryWindowNavigationSidebarOutlineView::with_rows(vec![parent, child, leaf]);

        VlcLibraryWindowNavigationSidebarOutlineViewApi::refresh_disclosure_caret(&mut view);

        assert_eq!(view.reloaded_item_ids(), &[10]);
        assert!(!view.needs_display());
        assert_eq!(view.display_pass_count(), 1);
    }

    #[test]
    fn menu_for_row_returns_remove_bookmark_menu_only_for_bookmarks() {
        let numeric_node =
            SidebarOutlineNode::new(1, 1).with_payload(SidebarSegmentPayload::Numeric(7));
        let bookmark = SidebarBookmarkedLocation::new("Music", "file:///Users/test/Music");
        let bookmark_node = SidebarOutlineNode::new(2, 2)
            .with_payload(SidebarSegmentPayload::BookmarkedLocation(bookmark.clone()));

        let view = VlcLibraryWindowNavigationSidebarOutlineView::with_rows(vec![
            numeric_node,
            bookmark_node,
        ]);

        assert!(view.menu_for_row(0).is_none());
        let menu = view.menu_for_row(1).expect("bookmark row should build a menu");
        assert_eq!(menu.title, "Music");
        assert_eq!(menu.items.len(), 1);
        assert_eq!(menu.items[0].title, "Remove Bookmark");
        assert_eq!(menu.items[0].action, "removeBookmark:");
        assert_eq!(menu.items[0].bookmark, bookmark);
    }

    #[test]
    fn remove_bookmark_updates_stored_locations_and_validates_inputs() {
        let bookmark = SidebarBookmarkedLocation::new("Clips", "file:///clips");
        let mut view = VlcLibraryWindowNavigationSidebarOutlineView::new();
        view.set_bookmarked_locations(vec![
            "file:///clips".to_string(),
            "file:///movies".to_string(),
        ]);

        view.remove_bookmark(&bookmark)
            .expect("existing bookmark should be removed");
        assert_eq!(view.bookmarked_locations(), &["file:///movies".to_string()]);
        assert_eq!(view.removed_bookmark_notifications(), &[bookmark.clone()]);

        assert!(matches!(
            view.remove_bookmark(&bookmark),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            view.remove_bookmark(&SidebarBookmarkedLocation::new("Empty", "")),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
