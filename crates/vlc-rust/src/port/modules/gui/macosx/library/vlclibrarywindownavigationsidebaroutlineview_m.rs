//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarOutlineView.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarOutlineView.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Models the macOS library navigation sidebar outline view behavior:
//! - Hiding the disclosure triangle (`frameOfOutlineCellAtRow:` / `shouldHideDisclosureCaretAtRow:`)
//!   whenever a child segment of an expandable node is currently selected (so collapsing would be disabled).
//! - Refreshing disclosure carets across expandable rows upon selection changes (`selectRowIndexes:byExtendingSelection:`
//!   and `refreshDisclosureCaret`).
//! - Building the context menu (`menuForEvent:`) for bookmarked locations (`VLCLibrarySegmentBookmarkedLocation`)
//!   while suppressing menus for numeric or non-bookmark items.
//! - Removing bookmarked locations (`removeBookmark:`) from user defaults (`VLCLibraryBookmarkedLocationsKey`)
//!   and posting the `VLCLibraryBookmarkedLocationsChanged` notification.

use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

/// User-defaults key storing the ordered array of bookmarked location MRLs.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification name posted after a bookmarked location is removed or modified.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Localized menu item title for removing a bookmarked folder from the sidebar.
pub const REMOVE_BOOKMARK_MENU_TITLE: &str = "Remove Bookmark";

/// Upstream `VLCLibrarySegmentType` enum values (persisted by window restoration).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinelSegment = -1,
    HomeSegmentType = 0,
    FavoritesSegmentType = 1,
    HeaderSegmentType = 2,
    VideoSegmentType = 3,
    ShowsVideoSubSegmentType = 4,
    MoviesVideoSubSegmentType = 5,
    MusicSegmentType = 6,
    ArtistsMusicSubSegmentType = 7,
    AlbumsMusicSubSegmentType = 8,
    SongsMusicSubSegmentType = 9,
    GenresMusicSubSegmentType = 10,
    PlaylistsSegmentType = 11,
    PlaylistsMusicOnlyPlaylistsSubSegmentType = 12,
    PlaylistsVideoOnlyPlaylistsSubSegmentType = 13,
    // Persisted segment IDs 14 and 15 belonged to Groups.
    BrowseSegmentType = 16,
    BrowseBookmarkedLocationSubSegmentType = 17,
    StreamsSegmentType = 18,
    HistorySegmentType = 19,
    SearchSegmentType = 20,
    HighSentinelSegment = 21,
}

/// A bookmarked location descriptor (`VLCLibrarySegmentBookmarkedLocation`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcLibrarySegmentBookmarkedLocation {
    pub segment_type: VlcLibrarySegmentType,
    pub name: String,
    pub mrl: String,
}

impl VlcLibrarySegmentBookmarkedLocation {
    /// Creates a new bookmarked location descriptor.
    pub fn new(
        segment_type: VlcLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self {
            segment_type,
            name: name.into(),
            mrl: mrl.into(),
        }
    }
}

/// Represented payload attached to a `VlcLibrarySegment` node.
#[derive(Debug, Clone, PartialEq)]
pub enum SegmentRepresentedObject {
    None,
    Number(i64),
    BookmarkedLocation(VlcLibrarySegmentBookmarkedLocation),
}

/// Navigation sidebar tree node (`VLCLibrarySegment`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibrarySegment {
    pub segment_type: VlcLibrarySegmentType,
    pub represented_object: SegmentRepresentedObject,
    pub child_nodes: Vec<VlcLibrarySegment>,
}

impl VlcLibrarySegment {
    /// Creates a library segment with no represented object and no children.
    pub fn new(segment_type: VlcLibrarySegmentType) -> Self {
        Self {
            segment_type,
            represented_object: SegmentRepresentedObject::None,
            child_nodes: Vec::new(),
        }
    }

    /// Attaches a represented object payload to this segment.
    pub fn with_represented_object(mut self, represented_object: SegmentRepresentedObject) -> Self {
        self.represented_object = represented_object;
        self
    }

    /// Attaches child segment nodes to this segment.
    pub fn with_child_nodes(mut self, child_nodes: Vec<VlcLibrarySegment>) -> Self {
        self.child_nodes = child_nodes;
        self
    }
}

/// 2D point mirroring AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct OutlinePoint {
    pub x: f64,
    pub y: f64,
}

impl OutlinePoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size mirroring AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct OutlineSize {
    pub width: f64,
    pub height: f64,
}

impl OutlineSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle mirroring AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct OutlineRect {
    pub origin: OutlinePoint,
    pub size: OutlineSize,
}

impl OutlineRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: OutlinePoint::new(x, y),
            size: OutlineSize::new(width, height),
        }
    }

    /// Returns `true` if `point` falls inside this rectangle (`[min, max)` on each axis).
    pub fn contains(&self, point: OutlinePoint) -> bool {
        point.x >= self.origin.x
            && point.x < self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y < self.origin.y + self.size.height
    }
}

/// Zero rectangle matching `NSZeroRect`.
pub const OUTLINE_ZERO_RECT: OutlineRect = OutlineRect::new(0.0, 0.0, 0.0, 0.0);

/// Pointer event passed to `menu_for_event` (mirroring `NSEvent`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SidebarPointerEvent {
    pub location_in_window: OutlinePoint,
}

/// Menu item action identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MenuAction {
    RemoveBookmark,
}

/// Context menu item mirroring `NSMenuItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarMenuItem {
    pub title: String,
    pub action: MenuAction,
    pub key_equivalent: String,
    pub represented_object: VlcLibrarySegmentBookmarkedLocation,
}

/// Context menu mirroring `NSMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarMenu {
    pub title: String,
    pub items: Vec<SidebarMenuItem>,
}

/// Lightweight in-memory mirror of `NSUserDefaults` string-array storage.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SidebarUserDefaults {
    string_arrays: HashMap<String, Vec<String>>,
}

impl SidebarUserDefaults {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn string_array_for_key(&self, key: &str) -> Option<&[String]> {
        self.string_arrays.get(key).map(Vec::as_slice)
    }

    pub fn set_string_array(&mut self, key: impl Into<String>, value: Vec<String>) {
        self.string_arrays.insert(key.into(), value);
    }
}

/// Notification posted to `SidebarNotificationCenter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SidebarNotification {
    pub name: String,
    pub object: VlcLibrarySegmentBookmarkedLocation,
}

/// Lightweight in-memory mirror of `NSNotificationCenter`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SidebarNotificationCenter {
    posted: Vec<SidebarNotification>,
}

impl SidebarNotificationCenter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn post_notification(
        &mut self,
        name: impl Into<String>,
        object: VlcLibrarySegmentBookmarkedLocation,
    ) {
        self.posted.push(SidebarNotification {
            name: name.into(),
            object,
        });
    }

    pub fn posted_notifications(&self) -> &[SidebarNotification] {
        &self.posted
    }
}

/// A flattened visible row inside the navigation sidebar outline view.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineRowItem {
    pub segment: Option<VlcLibrarySegment>,
    pub expandable: bool,
    pub row_frame: OutlineRect,
    pub outline_cell_frame: OutlineRect,
}

impl OutlineRowItem {
    /// Creates a row entry with explicit geometry and expandability.
    pub fn new(
        segment: Option<VlcLibrarySegment>,
        expandable: bool,
        row_frame: OutlineRect,
        outline_cell_frame: OutlineRect,
    ) -> Self {
        Self {
            segment,
            expandable,
            row_frame,
            outline_cell_frame,
        }
    }
}

/// Record of an `NSOutlineView reloadItem:reloadChildren:` call triggered by `refresh_disclosure_caret`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ReloadRecord {
    pub row: usize,
    pub reload_children: bool,
}

/// Pure-Rust model of `VLCLibraryWindowNavigationSidebarOutlineView` (`NSOutlineView` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowNavigationSidebarOutlineView {
    rows: Vec<OutlineRowItem>,
    selected_rows: BTreeSet<usize>,
    view_origin_in_window: OutlinePoint,
    needs_display: bool,
    display_count: u64,
    reload_history: Vec<ReloadRecord>,
}

impl Default for VlcLibraryWindowNavigationSidebarOutlineView {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl VlcLibraryWindowNavigationSidebarOutlineView {
    /// Creates a new sidebar outline view populated with `rows`.
    pub fn new(rows: Vec<OutlineRowItem>) -> Self {
        Self {
            rows,
            selected_rows: BTreeSet::new(),
            view_origin_in_window: OutlinePoint::default(),
            needs_display: false,
            display_count: 0,
            reload_history: Vec::new(),
        }
    }

    /// Sets the view origin in window coordinates for `convertPoint:fromView:nil`.
    pub fn set_view_origin_in_window(&mut self, origin: OutlinePoint) {
        self.view_origin_in_window = origin;
    }

    /// Returns the total number of visible rows (`numberOfRows`).
    pub fn number_of_rows(&self) -> isize {
        self.rows.len() as isize
    }

    /// Returns the currently selected row index, or `-1` when no row is selected (`selectedRow`).
    pub fn selected_row(&self) -> isize {
        self.selected_rows
            .iter()
            .next_back()
            .map(|&idx| idx as isize)
            .unwrap_or(-1)
    }

    /// Returns all currently selected row indexes.
    pub fn selected_row_indexes(&self) -> &BTreeSet<usize> {
        &self.selected_rows
    }

    /// Returns the row item at `row`, or `None` if `row` is out of bounds (`itemAtRow:`).
    pub fn item_at_row(&self, row: isize) -> Option<&OutlineRowItem> {
        if row < 0 {
            return None;
        }
        self.rows.get(row as usize)
    }

    /// Returns whether the item at `row` is expandable (`isExpandable:`).
    pub fn is_expandable(&self, row: isize) -> bool {
        self.item_at_row(row).is_some_and(|item| item.expandable)
    }

    /// Converts a window coordinate into local view coordinates (`convertPoint:fromView:nil`).
    pub fn convert_point_from_window(&self, window_point: OutlinePoint) -> OutlinePoint {
        OutlinePoint::new(
            window_point.x - self.view_origin_in_window.x,
            window_point.y - self.view_origin_in_window.y,
        )
    }

    /// Returns the row index containing `point` in local view coordinates, or `-1` (`rowAtPoint:`).
    pub fn row_at_point(&self, point: OutlinePoint) -> isize {
        self.rows
            .iter()
            .position(|row| row.row_frame.contains(point))
            .map(|idx| idx as isize)
            .unwrap_or(-1)
    }

    /// Returns whether `setNeedsDisplay:YES` is currently pending.
    pub fn needs_display(&self) -> bool {
        self.needs_display
    }

    /// Returns how many times `displayIfNeeded` actually flushed a pending display pass.
    pub fn display_count(&self) -> u64 {
        self.display_count
    }

    /// Returns the log of `reloadItem:reloadChildren:` calls performed during `refresh_disclosure_caret`.
    pub fn reload_history(&self) -> &[ReloadRecord] {
        &self.reload_history
    }

    /// Clears recorded reload history (useful between test phases).
    pub fn clear_reload_history(&mut self) {
        self.reload_history.clear();
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView frameOfOutlineCellAtRow:]`.
    ///
    /// Returns `OUTLINE_ZERO_RECT` when `should_hide_disclosure_caret_at_row(row)` is `true`,
    /// otherwise returns the base outline cell rectangle for `row`.
    pub fn frame_of_outline_cell_at_row(&self, row: isize) -> OutlineRect {
        if self.should_hide_disclosure_caret_at_row(row) {
            return OUTLINE_ZERO_RECT;
        }
        self.item_at_row(row)
            .map(|item| item.outline_cell_frame)
            .unwrap_or(OUTLINE_ZERO_RECT)
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView shouldHideDisclosureCaretAtRow:]`.
    ///
    /// Hides the disclosure triangle for an expandable row when the currently selected row's
    /// segment type matches one of the expandable row's child nodes (because collapsing would be disabled).
    pub fn should_hide_disclosure_caret_at_row(&self, row: isize) -> bool {
        let Some(item) = self.item_at_row(row) else {
            return false;
        };
        if !item.expandable {
            return false;
        }

        let Some(segment) = item.segment.as_ref() else {
            return false;
        };

        let selected_row = self.selected_row();
        if selected_row < 0 || selected_row >= self.number_of_rows() {
            return false;
        }

        let Some(selected_segment_item) = self.item_at_row(selected_row) else {
            return false;
        };
        let Some(selected_segment) = selected_segment_item.segment.as_ref() else {
            return false;
        };

        segment
            .child_nodes
            .iter()
            .any(|child| child.segment_type == selected_segment.segment_type)
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView selectRowIndexes:byExtendingSelection:]`.
    ///
    /// Updates row selection (ignoring out-of-bounds indices) and refreshes disclosure carets.
    pub fn select_row_indexes(&mut self, indexes: &[usize], by_extending_selection: bool) {
        if !by_extending_selection {
            self.selected_rows.clear();
        }
        let len = self.rows.len();
        for &idx in indexes {
            if idx < len {
                self.selected_rows.insert(idx);
            }
        }
        self.refresh_disclosure_caret();
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView refreshDisclosureCaret]`.
    ///
    /// Iterates all rows, calls `reloadItem:item reloadChildren:NO` for expandable rows,
    /// marks `needs_display`, and flushes via `display_if_needed`.
    pub fn refresh_disclosure_caret(&mut self) {
        let row_count = self.number_of_rows();
        for row in 0..row_count {
            if self.is_expandable(row) {
                self.reload_history.push(ReloadRecord {
                    row: row as usize,
                    reload_children: false,
                });
            }
        }
        self.needs_display = true;
        self.display_if_needed();
    }

    /// Port of `-[NSView displayIfNeeded]`.
    pub fn display_if_needed(&mut self) {
        if self.needs_display {
            self.display_count += 1;
            self.needs_display = false;
        }
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView menuForEvent:]`.
    ///
    /// Returns a `"Remove Bookmark"` menu when the clicked row represents a
    /// `VLCLibrarySegmentBookmarkedLocation`, and `None` for numeric or non-bookmark rows.
    pub fn menu_for_event(&self, event: &SidebarPointerEvent) -> Option<SidebarMenu> {
        let location = self.convert_point_from_window(event.location_in_window);
        let row = self.row_at_point(location);
        let node = self.item_at_row(row)?;
        let segment = node.segment.as_ref()?;

        match &segment.represented_object {
            SegmentRepresentedObject::Number(_) | SegmentRepresentedObject::None => None,
            SegmentRepresentedObject::BookmarkedLocation(descriptor) => Some(SidebarMenu {
                title: descriptor.name.clone(),
                items: vec![SidebarMenuItem {
                    title: REMOVE_BOOKMARK_MENU_TITLE.to_string(),
                    action: MenuAction::RemoveBookmark,
                    key_equivalent: String::new(),
                    represented_object: descriptor.clone(),
                }],
            }),
        }
    }

    /// Port of `-[VLCLibraryWindowNavigationSidebarOutlineView removeBookmark:]`.
    ///
    /// Removes the bookmark's MRL from `VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY` in `defaults`
    /// and posts `VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED` with the bookmark descriptor.
    pub fn remove_bookmark(
        &self,
        menu_item: &SidebarMenuItem,
        defaults: &mut SidebarUserDefaults,
        notification_center: &mut SidebarNotificationCenter,
    ) -> VlcResult<()> {
        let descriptor = &menu_item.represented_object;
        if descriptor.mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "bookmarked location MRL must not be empty".to_string(),
            ));
        }

        let mut bookmarked_locations = defaults
            .string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY)
            .map(|slice| slice.to_vec())
            .unwrap_or_default();
        bookmarked_locations.retain(|mrl| mrl != &descriptor.mrl);
        defaults.set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, bookmarked_locations);

        notification_center.post_notification(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED,
            descriptor.clone(),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_outline_view() -> VlcLibraryWindowNavigationSidebarOutlineView {
        let music_children = vec![
            VlcLibrarySegment::new(VlcLibrarySegmentType::ArtistsMusicSubSegmentType),
            VlcLibrarySegment::new(VlcLibrarySegmentType::AlbumsMusicSubSegmentType),
        ];
        let video_children = vec![
            VlcLibrarySegment::new(VlcLibrarySegmentType::ShowsVideoSubSegmentType),
        ];
        let bookmark = VlcLibrarySegmentBookmarkedLocation::new(
            VlcLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType,
            "Downloads",
            "file:///Users/vlc/Downloads",
        );

        let rows = vec![
            OutlineRowItem::new(
                Some(VlcLibrarySegment::new(VlcLibrarySegmentType::HomeSegmentType)),
                false,
                OutlineRect::new(0.0, 0.0, 220.0, 24.0),
                OutlineRect::new(4.0, 4.0, 12.0, 12.0),
            ),
            OutlineRowItem::new(
                Some(
                    VlcLibrarySegment::new(VlcLibrarySegmentType::MusicSegmentType)
                        .with_child_nodes(music_children),
                ),
                true,
                OutlineRect::new(0.0, 24.0, 220.0, 24.0),
                OutlineRect::new(4.0, 28.0, 12.0, 12.0),
            ),
            OutlineRowItem::new(
                Some(VlcLibrarySegment::new(
                    VlcLibrarySegmentType::ArtistsMusicSubSegmentType,
                )),
                false,
                OutlineRect::new(0.0, 48.0, 220.0, 24.0),
                OutlineRect::new(16.0, 52.0, 12.0, 12.0),
            ),
            OutlineRowItem::new(
                Some(
                    VlcLibrarySegment::new(VlcLibrarySegmentType::VideoSegmentType)
                        .with_child_nodes(video_children),
                ),
                true,
                OutlineRect::new(0.0, 72.0, 220.0, 24.0),
                OutlineRect::new(4.0, 76.0, 12.0, 12.0),
            ),
            OutlineRowItem::new(
                Some(
                    VlcLibrarySegment::new(
                        VlcLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType,
                    )
                    .with_represented_object(
                        SegmentRepresentedObject::BookmarkedLocation(bookmark),
                    ),
                ),
                false,
                OutlineRect::new(0.0, 96.0, 220.0, 24.0),
                OutlineRect::new(16.0, 100.0, 12.0, 12.0),
            ),
            OutlineRowItem::new(
                Some(
                    VlcLibrarySegment::new(VlcLibrarySegmentType::HistorySegmentType)
                        .with_represented_object(SegmentRepresentedObject::Number(42)),
                ),
                false,
                OutlineRect::new(0.0, 120.0, 220.0, 24.0),
                OutlineRect::new(4.0, 124.0, 12.0, 12.0),
            ),
        ];

        VlcLibraryWindowNavigationSidebarOutlineView::new(rows)
    }

    #[test]
    fn disclosure_caret_hides_only_when_selected_row_is_child_of_expandable_row() {
        let mut view = sample_outline_view();

        // Initially no selection: disclosure carets remain visible.
        assert_eq!(view.selected_row(), -1);
        assert!(!view.should_hide_disclosure_caret_at_row(1));
        assert_eq!(
            view.frame_of_outline_cell_at_row(1),
            OutlineRect::new(4.0, 28.0, 12.0, 12.0)
        );

        // Select row 2 (ArtistsMusicSubSegmentType, child of MusicSegmentType at row 1).
        view.select_row_indexes(&[2], false);
        assert_eq!(view.selected_row(), 2);
        assert!(view.should_hide_disclosure_caret_at_row(1));
        assert_eq!(view.frame_of_outline_cell_at_row(1), OUTLINE_ZERO_RECT);

        // Unrelated expandable row (VideoSegmentType at row 3) keeps its disclosure caret.
        assert!(!view.should_hide_disclosure_caret_at_row(3));
        assert_eq!(
            view.frame_of_outline_cell_at_row(3),
            OutlineRect::new(4.0, 76.0, 12.0, 12.0)
        );

        // Non-expandable row returns false even when selected.
        assert!(!view.should_hide_disclosure_caret_at_row(2));

        // Verify refreshDisclosureCaret reloaded only expandable rows (rows 1 and 3) without children.
        assert_eq!(
            view.reload_history(),
            &[
                ReloadRecord {
                    row: 1,
                    reload_children: false
                },
                ReloadRecord {
                    row: 3,
                    reload_children: false
                },
            ]
        );
        assert_eq!(view.display_count(), 1);
        assert!(!view.needs_display());
    }

    #[test]
    fn menu_for_event_builds_bookmark_menu_and_ignores_number_or_empty() {
        let mut view = sample_outline_view();
        view.set_view_origin_in_window(OutlinePoint::new(10.0, 20.0));

        // Click inside row 4 (bookmarked location): local y = 100 -> window y = 120.
        let bookmark_event = SidebarPointerEvent {
            location_in_window: OutlinePoint::new(30.0, 120.0),
        };
        let menu = view
            .menu_for_event(&bookmark_event)
            .expect("bookmark row should produce a context menu");
        assert_eq!(menu.title, "Downloads");
        assert_eq!(menu.items.len(), 1);
        assert_eq!(menu.items[0].title, REMOVE_BOOKMARK_MENU_TITLE);
        assert_eq!(menu.items[0].action, MenuAction::RemoveBookmark);
        assert_eq!(menu.items[0].key_equivalent, "");
        assert_eq!(
            menu.items[0].represented_object.mrl,
            "file:///Users/vlc/Downloads"
        );

        // Click inside row 5 (NSNumber represented object): local y = 125 -> window y = 145.
        let number_event = SidebarPointerEvent {
            location_in_window: OutlinePoint::new(30.0, 145.0),
        };
        assert!(view.menu_for_event(&number_event).is_none());

        // Click inside row 0 (no represented object): local y = 5 -> window y = 25.
        let plain_event = SidebarPointerEvent {
            location_in_window: OutlinePoint::new(30.0, 25.0),
        };
        assert!(view.menu_for_event(&plain_event).is_none());

        // Click outside view bounds.
        let outside_event = SidebarPointerEvent {
            location_in_window: OutlinePoint::new(0.0, 0.0),
        };
        assert!(view.menu_for_event(&outside_event).is_none());
    }

    #[test]
    fn remove_bookmark_updates_defaults_and_posts_notification() {
        let view = sample_outline_view();
        let event = SidebarPointerEvent {
            location_in_window: OutlinePoint::new(20.0, 100.0),
        };
        let menu = view.menu_for_event(&event).expect("expected bookmark menu");
        let item = &menu.items[0];

        let mut defaults = SidebarUserDefaults::new();
        defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            vec![
                "file:///Users/vlc/Movies".to_string(),
                "file:///Users/vlc/Downloads".to_string(),
                "file:///Users/vlc/Music".to_string(),
            ],
        );
        let mut center = SidebarNotificationCenter::new();

        view.remove_bookmark(item, &mut defaults, &mut center)
            .expect("bookmark removal should succeed");

        assert_eq!(
            defaults.string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY),
            Some(
                [
                    "file:///Users/vlc/Movies".to_string(),
                    "file:///Users/vlc/Music".to_string(),
                ]
                .as_slice()
            )
        );
        assert_eq!(
            center.posted_notifications(),
            &[SidebarNotification {
                name: VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED.to_string(),
                object: item.represented_object.clone(),
            }]
        );

        // Empty MRL fails validation cleanly instead of mutating defaults.
        let invalid_item = SidebarMenuItem {
            title: REMOVE_BOOKMARK_MENU_TITLE.to_string(),
            action: MenuAction::RemoveBookmark,
            key_equivalent: String::new(),
            represented_object: VlcLibrarySegmentBookmarkedLocation::new(
                VlcLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType,
                "Empty",
                "",
            ),
        };
        assert!(matches!(
            view.remove_bookmark(&invalid_item, &mut defaults, &mut center),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn select_row_indexes_handles_extension_and_out_of_bounds() {
        let mut view = sample_outline_view();

        view.select_row_indexes(&[0, 999], false);
        assert_eq!(view.selected_row_indexes().iter().copied().collect::<Vec<_>>(), vec![0]);
        assert_eq!(view.selected_row(), 0);

        view.select_row_indexes(&[2], true);
        assert_eq!(
            view.selected_row_indexes().iter().copied().collect::<Vec<_>>(),
            vec![0, 2]
        );
        assert_eq!(view.selected_row(), 2);
        assert!(view.should_hide_disclosure_caret_at_row(1));

        view.select_row_indexes(&[], false);
        assert!(view.selected_row_indexes().is_empty());
        assert_eq!(view.selected_row(), -1);
        assert!(!view.should_hide_disclosure_caret_at_row(1));
    }
}
