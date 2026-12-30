//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarViewController.h`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::collections::HashSet;

use crate::prelude::*;

/// Cell identifier used by the navigation sidebar outline view XIB.
pub const VLC_LIBRARY_SEGMENT_CELL_IDENTIFIER: &str = "VLCLibrarySegmentCellIdentifier";

/// Header cell identifier used by group rows in the navigation sidebar outline view.
pub const VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER: &str = "VLCLibrarySegmentHeaderCellIdentifier";

/// Numeric segment identifiers matching `VLCLibrarySegmentType` in `VLCLibrarySegment.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinel = -1,
    Home = 0,
    Favorites = 1,
    Header = 2,
    Video = 3,
    ShowsVideoSub = 4,
    MoviesVideoSub = 5,
    Music = 6,
    ArtistsMusicSub = 7,
    AlbumsMusicSub = 8,
    SongsMusicSub = 9,
    GenresMusicSub = 10,
    Playlists = 11,
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

impl VlcLibrarySegmentType {
    /// Converts a raw `NSInteger` (`isize`) segment value into a typed segment if valid.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::LowSentinel),
            0 => Some(Self::Home),
            1 => Some(Self::Favorites),
            2 => Some(Self::Header),
            3 => Some(Self::Video),
            4 => Some(Self::ShowsVideoSub),
            5 => Some(Self::MoviesVideoSub),
            6 => Some(Self::Music),
            7 => Some(Self::ArtistsMusicSub),
            8 => Some(Self::AlbumsMusicSub),
            9 => Some(Self::SongsMusicSub),
            10 => Some(Self::GenresMusicSub),
            11 => Some(Self::Playlists),
            12 => Some(Self::PlaylistsMusicOnlySub),
            13 => Some(Self::PlaylistsVideoOnlySub),
            16 => Some(Self::Browse),
            17 => Some(Self::BrowseBookmarkedLocationSub),
            18 => Some(Self::Streams),
            19 => Some(Self::History),
            20 => Some(Self::Search),
            21 => Some(Self::HighSentinel),
            _ => None,
        }
    }

    /// Returns the underlying `NSInteger` numeric identifier.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns `true` when `raw` lies strictly between `LowSentinel` and `HighSentinel`.
    pub const fn is_valid_raw(raw: isize) -> bool {
        raw > Self::LowSentinel.as_raw() && raw < Self::HighSentinel.as_raw()
    }

    /// Returns `true` if this segment requires an active media library model.
    pub const fn requires_media_library(self) -> bool {
        matches!(
            self,
            Self::Home
                | Self::Favorites
                | Self::Video
                | Self::ShowsVideoSub
                | Self::MoviesVideoSub
                | Self::Music
                | Self::ArtistsMusicSub
                | Self::AlbumsMusicSub
                | Self::SongsMusicSub
                | Self::GenresMusicSub
                | Self::Playlists
                | Self::PlaylistsMusicOnlySub
                | Self::PlaylistsVideoOnlySub
                | Self::History
                | Self::Search
        )
    }
}

/// Edge insets mirroring AppKit `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Creates edge insets with explicit top, left, bottom, and right values.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self { top, left, bottom, right }
    }
}

/// Outline row size style mirroring `NSTableViewRowSizeStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TableViewRowSizeStyle {
    Default,
    Custom,
    Small,
    #[default]
    Medium,
    Large,
}

/// Forward-declared `VLCLibrarySegment` node representation in the navigation tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibrarySegment {
    pub segment_type: isize,
    pub display_string: String,
    pub media_library_required: bool,
    pub bookmarked_mrl: Option<String>,
    pub child_nodes: Vec<VlcLibrarySegment>,
}

impl VlcLibrarySegment {
    /// Constructs a navigation segment node.
    pub fn new(
        segment_type: VlcLibrarySegmentType,
        display_string: impl Into<String>,
        media_library_required: bool,
    ) -> Self {
        Self {
            segment_type: segment_type.as_raw(),
            display_string: display_string.into(),
            media_library_required,
            bookmarked_mrl: None,
            child_nodes: Vec::new(),
        }
    }

    /// Constructs a bookmarked folder sub-segment bound to an MRL.
    pub fn bookmarked(display_string: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            segment_type: VlcLibrarySegmentType::BrowseBookmarkedLocationSub.as_raw(),
            display_string: display_string.into(),
            media_library_required: false,
            bookmarked_mrl: Some(mrl.into()),
            child_nodes: Vec::new(),
        }
    }

    /// Appends a child segment node and returns `self` for builder chaining.
    pub fn with_child(mut self, child: VlcLibrarySegment) -> Self {
        self.child_nodes.push(child);
        self
    }

    /// Returns the number of direct child nodes (`childCount`).
    pub fn child_count(&self) -> usize {
        self.child_nodes.len()
    }

    /// Returns `true` when this segment has no child nodes (`leaf`).
    pub fn is_leaf(&self) -> bool {
        self.child_nodes.is_empty()
    }

    /// Default top-level navigation segments matching VLC's library sidebar hierarchy.
    pub fn default_library_segments() -> Vec<VlcLibrarySegment> {
        vec![
            Self::new(VlcLibrarySegmentType::Home, "Home", true),
            Self::new(VlcLibrarySegmentType::Favorites, "Favorites", true),
            Self::new(VlcLibrarySegmentType::Header, "Media Library", false),
            Self::new(VlcLibrarySegmentType::Video, "Video", true)
                .with_child(Self::new(VlcLibrarySegmentType::ShowsVideoSub, "Shows", true))
                .with_child(Self::new(VlcLibrarySegmentType::MoviesVideoSub, "Movies", true)),
            Self::new(VlcLibrarySegmentType::Music, "Music", true)
                .with_child(Self::new(VlcLibrarySegmentType::ArtistsMusicSub, "Artists", true))
                .with_child(Self::new(VlcLibrarySegmentType::AlbumsMusicSub, "Albums", true))
                .with_child(Self::new(VlcLibrarySegmentType::SongsMusicSub, "Songs", true))
                .with_child(Self::new(VlcLibrarySegmentType::GenresMusicSub, "Genres", true)),
            Self::new(VlcLibrarySegmentType::Playlists, "Playlists", true)
                .with_child(Self::new(
                    VlcLibrarySegmentType::PlaylistsMusicOnlySub,
                    "Music Playlists",
                    true,
                ))
                .with_child(Self::new(
                    VlcLibrarySegmentType::PlaylistsVideoOnlySub,
                    "Video Playlists",
                    true,
                )),
            Self::new(VlcLibrarySegmentType::Header, "Sources", false),
            Self::new(VlcLibrarySegmentType::Browse, "Browse", false),
            Self::new(VlcLibrarySegmentType::Streams, "Streams", false),
            Self::new(VlcLibrarySegmentType::History, "History", true),
        ]
    }
}

/// Forward-declared `VLCLibraryWindow` state referenced by the sidebar controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindow {
    pub library_segment_type: isize,
    pub media_library_available: bool,
    pub browsed_mrls: Vec<String>,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self {
            library_segment_type: VlcLibrarySegmentType::Home.as_raw(),
            media_library_available: true,
            browsed_mrls: Vec::new(),
        }
    }
}

impl VlcLibraryWindow {
    /// Navigates the library window to a bookmarked folder MRL.
    pub fn browse_folder_by_mrl(&mut self, mrl: impl Into<String>) {
        self.library_segment_type = VlcLibrarySegmentType::BrowseBookmarkedLocationSub.as_raw();
        self.browsed_mrls.push(mrl.into());
    }
}

/// Forward-declared `NSTreeController` metadata and arranged-node state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcTreeController {
    pub object_class_name: &'static str,
    pub count_key_path: &'static str,
    pub children_key_path: &'static str,
    pub leaf_key_path: &'static str,
    pub arranged_objects: Vec<VlcLibrarySegment>,
}

impl Default for VlcTreeController {
    fn default() -> Self {
        Self {
            object_class_name: "VLCLibrarySegment",
            count_key_path: "childCount",
            children_key_path: "childNodes",
            leaf_key_path: "leaf",
            arranged_objects: Vec::new(),
        }
    }
}

/// Flattened visible node entry produced by outline traversal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineVisibleItem<'a> {
    pub path: Vec<usize>,
    pub segment: &'a VlcLibrarySegment,
}

/// Forward-declared `VLCLibraryWindowNavigationSidebarOutlineView` state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindowNavigationSidebarOutlineView {
    pub row_size_style: TableViewRowSizeStyle,
    pub allows_multiple_selection: bool,
    pub allows_empty_selection: bool,
    pub allows_column_selection: bool,
    pub allows_column_reordering: bool,
    pub expanded_paths: HashSet<Vec<usize>>,
    pub selected_rows: Vec<usize>,
    pub reload_count: usize,
    pub disclosure_caret_refresh_count: usize,
}

impl Default for VlcLibraryWindowNavigationSidebarOutlineView {
    fn default() -> Self {
        Self {
            row_size_style: TableViewRowSizeStyle::Medium,
            allows_multiple_selection: false,
            allows_empty_selection: false,
            allows_column_selection: false,
            allows_column_reordering: false,
            expanded_paths: HashSet::new(),
            selected_rows: Vec::new(),
            reload_count: 0,
            disclosure_caret_refresh_count: 0,
        }
    }
}

impl VlcLibraryWindowNavigationSidebarOutlineView {
    /// Returns `true` if the node at `path` is currently expanded.
    pub fn is_item_expanded(&self, path: &[usize]) -> bool {
        self.expanded_paths.contains(path)
    }

    /// Marks the node at `path` as expanded.
    pub fn expand_item(&mut self, path: Vec<usize>) {
        self.expanded_paths.insert(path);
    }

    /// Marks the node at `path` as collapsed.
    pub fn collapse_item(&mut self, path: &[usize]) {
        self.expanded_paths.remove(path);
    }

    /// Selects a single row index (replacing prior selection when `extending` is `false`).
    pub fn select_row_indexes(&mut self, rows: Vec<usize>, extending: bool) {
        if extending {
            for row in rows {
                if !self.selected_rows.contains(&row) {
                    self.selected_rows.push(row);
                }
            }
        } else {
            self.selected_rows = rows;
        }
    }

    /// Returns the primary selected row index, if any.
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_rows.first().copied()
    }

    /// Increments the reload counter when bound content refreshes.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    /// Refreshes disclosure carets after selection changes.
    pub fn refresh_disclosure_caret(&mut self) {
        self.disclosure_caret_refresh_count += 1;
    }
}

/// Forward-declared `NSScrollView` state for `outlineViewScrollView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcScrollView {
    pub content_insets: EdgeInsets,
}

/// Forward-declared `VLCStatusNotifierView` state for `statusNotifierView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStatusNotifierView {
    pub hidden: bool,
    pub alpha_value: f64,
    pub height: f64,
    pub posts_frame_changed_notifications: bool,
}

impl Default for VlcStatusNotifierView {
    fn default() -> Self {
        Self {
            hidden: true,
            alpha_value: 0.0,
            height: 0.0,
            posts_frame_changed_notifications: false,
        }
    }
}

/// Rust counterpart of AppKit's `NSOutlineViewDelegate` contract for the navigation sidebar.
pub trait OutlineViewDelegate {
    /// Returns the cell identifier (`VLCLibrarySegmentHeaderCellIdentifier` or
    /// `VLCLibrarySegmentCellIdentifier`) for the item at `row`.
    fn cell_identifier_for_row(&self, row: usize) -> VlcResult<&'static str>;

    /// Filters proposed selection row indexes, preventing header rows or unavailable
    /// media-library rows from being selected.
    fn selection_indexes_for_proposed_selection(&self, proposed_rows: &[usize]) -> Vec<usize>;

    /// Notifies the delegate that selection changed in the outline view.
    fn outline_view_selection_did_change(&mut self);

    /// Returns `true` if the item at `row` is a group/header item.
    fn is_group_item(&self, row: usize) -> bool;

    /// Returns `false` when collapsing the item at `path` would hide the currently selected child.
    fn should_collapse_item(&self, path: &[usize]) -> bool;
}

/// Navigation sidebar view controller managing library segment selection and outline state.
///
/// Mirrors `@interface VLCLibraryWindowNavigationSidebarViewController : NSViewController<NSOutlineViewDelegate>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowNavigationSidebarViewController {
    library_window: VlcLibraryWindow,
    segments: Vec<VlcLibrarySegment>,
    tree_controller: VlcTreeController,
    pub outline_view: VlcLibraryWindowNavigationSidebarOutlineView,
    pub outline_view_scroll_view: VlcScrollView,
    pub status_notifier_view: VlcStatusNotifierView,
    ignore_segment_selection_changes: bool,
    scroll_view_insets: EdgeInsets,
    loaded: bool,
}

impl VlcLibraryWindowNavigationSidebarViewController {
    /// Designated initializer equivalent to `- (instancetype)initWithLibraryWindow:(VLCLibraryWindow *)libraryWindow`.
    pub fn init_with_library_window(library_window: VlcLibraryWindow) -> Self {
        let segments = VlcLibrarySegment::default_library_segments();
        Self {
            library_window,
            segments,
            tree_controller: VlcTreeController::default(),
            outline_view: VlcLibraryWindowNavigationSidebarOutlineView::default(),
            outline_view_scroll_view: VlcScrollView::default(),
            status_notifier_view: VlcStatusNotifierView::default(),
            ignore_segment_selection_changes: false,
            scroll_view_insets: EdgeInsets::default(),
            loaded: false,
        }
    }

    /// Read-only access to the owning `VLCLibraryWindow` state (`@property (readonly, weak) libraryWindow`).
    pub fn library_window(&self) -> &VlcLibraryWindow {
        &self.library_window
    }

    /// Mutable access to the owning `VLCLibraryWindow` state.
    pub fn library_window_mut(&mut self) -> &mut VlcLibraryWindow {
        &mut self.library_window
    }

    /// Read-only access to the configured top-level `VLCLibrarySegment` list (`@property (readonly) segments`).
    pub fn segments(&self) -> &[VlcLibrarySegment] {
        &self.segments
    }

    /// Read-only access to the `NSTreeController` model (`@property (readonly) treeController`).
    pub fn tree_controller(&self) -> &VlcTreeController {
        &self.tree_controller
    }

    /// Returns `true` once `view_did_load` has completed.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Configures the tree controller, outline view flags, safe top insets, and initial selection.
    pub fn view_did_load(&mut self, safe_top_inset: f64) -> VlcResult<()> {
        self.tree_controller = VlcTreeController::default();
        self.outline_view.row_size_style = TableViewRowSizeStyle::Medium;
        self.outline_view.allows_multiple_selection = false;
        self.outline_view.allows_empty_selection = false;
        self.outline_view.allows_column_selection = false;
        self.outline_view.allows_column_reordering = false;

        self.internal_nodes_changed(None)?;

        let current_insets = self.outline_view_scroll_view.content_insets;
        self.scroll_view_insets = EdgeInsets::new(
            current_insets.top + safe_top_inset,
            current_insets.left,
            current_insets.bottom,
            current_insets.right,
        );
        self.outline_view_scroll_view.content_insets = self.scroll_view_insets;
        self.status_notifier_view.posts_frame_changed_notifications = true;
        self.loaded = true;
        Ok(())
    }

    /// Refreshes segment nodes (optionally replacing the segment list) while preserving
    /// expanded groups and re-selecting the active library segment.
    pub fn internal_nodes_changed(
        &mut self,
        updated_segments: Option<Vec<VlcLibrarySegment>>,
    ) -> VlcResult<()> {
        let current_segment_type = self.library_window.library_segment_type;

        let mut expanded_segment_types = HashSet::new();
        for (idx, segment) in self.tree_controller.arranged_objects.iter().enumerate() {
            if self.outline_view.is_item_expanded(&[idx]) {
                expanded_segment_types.insert(segment.segment_type);
            }
        }

        self.ignore_segment_selection_changes = true;
        if let Some(new_segments) = updated_segments {
            self.segments = new_segments;
        }
        self.tree_controller.arranged_objects = self.segments.clone();
        self.outline_view.expanded_paths.clear();
        self.outline_view.reload_data();
        self.ignore_segment_selection_changes = false;

        for (idx, segment) in self.tree_controller.arranged_objects.iter().enumerate() {
            if expanded_segment_types.contains(&segment.segment_type) {
                self.outline_view.expand_item(vec![idx]);
            }
        }

        if VlcLibrarySegmentType::is_valid_raw(current_segment_type) {
            self.select_segment(current_segment_type)?;
        }
        Ok(())
    }

    /// Selects a navigation segment by numeric `VLCLibrarySegmentType` (`- (void)selectSegment:(NSInteger)segmentType`).
    pub fn select_segment(&mut self, mut segment_type: isize) -> VlcResult<()> {
        if !VlcLibrarySegmentType::is_valid_raw(segment_type) {
            return Err(VlcError::InvalidArg(format!(
                "invalid library segment type: {segment_type}"
            )));
        }

        if segment_type == VlcLibrarySegmentType::Header.as_raw() {
            return Ok(());
        }

        let requires_media_lib = VlcLibrarySegmentType::from_raw(segment_type)
            .is_some_and(VlcLibrarySegmentType::requires_media_library);
        if requires_media_lib && !self.library_window.media_library_available {
            segment_type = VlcLibrarySegmentType::Browse.as_raw();
        }

        let target_path = match self.path_for_segment_type(segment_type) {
            Some(path) => path,
            None => {
                segment_type = VlcLibrarySegmentType::Browse.as_raw();
                self.path_for_segment_type(segment_type).ok_or_else(|| {
                    VlcError::NotFound(format!(
                        "neither requested segment nor Browse segment ({segment_type}) exists"
                    ))
                })?
            }
        };

        self.library_window.library_segment_type = segment_type;
        self.expand_parents_of_path(&target_path);

        let row = self.row_for_path(&target_path).ok_or_else(|| {
            VlcError::NotFound(format!("visible row not found for segment {segment_type}"))
        })?;
        self.outline_view.select_row_indexes(vec![row], false);
        Ok(())
    }

    /// Shows the status notifier view and expands bottom scroll-view insets to accommodate it.
    pub fn status_view_activated(&mut self) {
        let notifier_height = self.status_notifier_view.height;
        self.outline_view_scroll_view.content_insets = EdgeInsets::new(
            self.scroll_view_insets.top,
            self.scroll_view_insets.left,
            self.scroll_view_insets.bottom + notifier_height,
            self.scroll_view_insets.right,
        );
        self.status_notifier_view.hidden = false;
        self.status_notifier_view.alpha_value = 1.0;
    }

    /// Hides the status notifier view and restores baseline scroll-view insets.
    pub fn status_view_deactivated(&mut self) {
        self.status_notifier_view.alpha_value = 0.0;
        self.status_notifier_view.hidden = true;
        self.outline_view_scroll_view.content_insets = self.scroll_view_insets;
    }

    /// Updates bottom scroll-view insets when the visible status notifier view changes size.
    pub fn status_view_size_changed(&mut self, new_height: f64) {
        self.status_notifier_view.height = new_height;
        if self.status_notifier_view.hidden {
            return;
        }
        self.outline_view_scroll_view.content_insets = EdgeInsets::new(
            self.scroll_view_insets.top,
            self.scroll_view_insets.left,
            self.scroll_view_insets.bottom + new_height,
            self.scroll_view_insets.right,
        );
    }

    /// Returns all currently visible outline rows in pre-order traversal.
    pub fn visible_items(&self) -> Vec<OutlineVisibleItem<'_>> {
        let mut out = Vec::new();
        for (idx, seg) in self.tree_controller.arranged_objects.iter().enumerate() {
            self.collect_visible_items(seg, vec![idx], &mut out);
        }
        out
    }

    /// Finds the tree path for the first segment matching `segment_type` (breadth-first, matching VLC).
    pub fn path_for_segment_type(&self, segment_type: isize) -> Option<Vec<usize>> {
        let mut queue: Vec<(Vec<usize>, &VlcLibrarySegment)> = self
            .tree_controller
            .arranged_objects
            .iter()
            .enumerate()
            .map(|(idx, seg)| (vec![idx], seg))
            .collect();

        while !queue.is_empty() {
            let mut next_level = Vec::new();
            for (path, seg) in queue {
                if seg.segment_type == segment_type {
                    return Some(path);
                }
                for (child_idx, child) in seg.child_nodes.iter().enumerate() {
                    let mut child_path = path.clone();
                    child_path.push(child_idx);
                    next_level.push((child_path, child));
                }
            }
            queue = next_level;
        }
        None
    }

    fn collect_visible_items<'a>(
        &self,
        segment: &'a VlcLibrarySegment,
        path: Vec<usize>,
        out: &mut Vec<OutlineVisibleItem<'a>>,
    ) {
        let is_expanded = self.outline_view.is_item_expanded(&path);
        out.push(OutlineVisibleItem {
            path: path.clone(),
            segment,
        });
        if is_expanded {
            for (child_idx, child) in segment.child_nodes.iter().enumerate() {
                let mut child_path = path.clone();
                child_path.push(child_idx);
                self.collect_visible_items(child, child_path, out);
            }
        }
    }

    fn expand_parents_of_path(&mut self, path: &[usize]) {
        for depth in 1..path.len() {
            self.outline_view.expand_item(path[..depth].to_vec());
        }
    }

    fn row_for_path(&self, target_path: &[usize]) -> Option<usize> {
        self.visible_items()
            .iter()
            .position(|item| item.path.as_slice() == target_path)
    }

    fn item_at_row(&self, row: usize) -> Option<OutlineVisibleItem<'_>> {
        self.visible_items().into_iter().nth(row)
    }

    fn segment_at_path(&self, path: &[usize]) -> Option<&VlcLibrarySegment> {
        let (&first, rest) = path.split_first()?;
        let mut current = self.tree_controller.arranged_objects.get(first)?;
        for &idx in rest {
            current = current.child_nodes.get(idx)?;
        }
        Some(current)
    }
}

impl OutlineViewDelegate for VlcLibraryWindowNavigationSidebarViewController {
    fn cell_identifier_for_row(&self, row: usize) -> VlcResult<&'static str> {
        if self.item_at_row(row).is_none() {
            return Err(VlcError::NotFound(format!("outline row {row} out of bounds")));
        }
        if self.is_group_item(row) {
            Ok(VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER)
        } else {
            Ok(VLC_LIBRARY_SEGMENT_CELL_IDENTIFIER)
        }
    }

    fn selection_indexes_for_proposed_selection(&self, proposed_rows: &[usize]) -> Vec<usize> {
        let Some(&first_row) = proposed_rows.first() else {
            return proposed_rows.to_vec();
        };

        let Some(item) = self.item_at_row(first_row) else {
            return self.outline_view.selected_rows.clone();
        };

        if item.segment.segment_type == VlcLibrarySegmentType::Header.as_raw() {
            return Vec::new();
        }

        let media_library_unavailable =
            item.segment.media_library_required && !self.library_window.media_library_available;
        if media_library_unavailable {
            return self.outline_view.selected_rows.clone();
        }

        proposed_rows.to_vec()
    }

    fn outline_view_selection_did_change(&mut self) {
        if self.ignore_segment_selection_changes {
            return;
        }

        let Some(selected_row) = self.outline_view.selected_row() else {
            return;
        };

        let selected = self
            .item_at_row(selected_row)
            .map(|item| (item.segment.segment_type, item.segment.bookmarked_mrl.clone()));

        if let Some((segment_type, bookmarked_mrl)) = selected {
            if let Some(mrl) = bookmarked_mrl {
                self.library_window.browse_folder_by_mrl(mrl);
            } else {
                self.library_window.library_segment_type = segment_type;
            }
            self.outline_view.refresh_disclosure_caret();
        }
    }

    fn is_group_item(&self, row: usize) -> bool {
        self.item_at_row(row).is_some_and(|item| {
            item.segment.segment_type == VlcLibrarySegmentType::Header.as_raw()
        })
    }

    fn should_collapse_item(&self, path: &[usize]) -> bool {
        let Some(parent_segment) = self.segment_at_path(path) else {
            return true;
        };
        let Some(selected_row) = self.outline_view.selected_row() else {
            return true;
        };
        let Some(selected_item) = self.item_at_row(selected_row) else {
            return true;
        };

        let selected_type = selected_item.segment.segment_type;
        !parent_segment
            .child_nodes
            .iter()
            .any(|child| child.segment_type == selected_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_view_did_load_populate_tree_and_select_home() {
        let window = VlcLibraryWindow::default();
        let mut controller = VlcLibraryWindowNavigationSidebarViewController::init_with_library_window(window);
        assert_eq!(controller.segments().len(), 10);

        assert!(!controller.is_loaded());
        controller.view_did_load(28.0).expect("view_did_load should succeed");
        assert!(controller.is_loaded());
        assert!(!controller.outline_view.allows_multiple_selection);
        assert!(!controller.outline_view.allows_empty_selection);
        assert_eq!(controller.outline_view_scroll_view.content_insets.top, 28.0);
        assert_eq!(
            controller.library_window().library_segment_type,
            VlcLibrarySegmentType::Home.as_raw()
        );
        assert_eq!(controller.outline_view.selected_row(), Some(0));
    }

    #[test]
    fn select_segment_expands_parents_and_falls_back_without_media_library() {
        let mut controller = VlcLibraryWindowNavigationSidebarViewController::init_with_library_window(
            VlcLibraryWindow::default(),
        );
        controller.view_did_load(0.0).expect("load should succeed");

        // Selecting a nested sub-segment expands its parent and selects the revealed row.
        controller
            .select_segment(VlcLibrarySegmentType::AlbumsMusicSub.as_raw())
            .expect("nested music sub-segment should select");
        assert_eq!(
            controller.library_window().library_segment_type,
            VlcLibrarySegmentType::AlbumsMusicSub.as_raw()
        );
        let music_path = controller
            .path_for_segment_type(VlcLibrarySegmentType::Music.as_raw())
            .expect("music segment must exist");
        assert!(controller.outline_view.is_item_expanded(&music_path));

        // Out-of-range sentinel values are rejected.
        assert!(controller.select_segment(VlcLibrarySegmentType::LowSentinel.as_raw()).is_err());
        assert!(controller.select_segment(VlcLibrarySegmentType::HighSentinel.as_raw()).is_err());

        // When the media library is unavailable, selecting a media-library segment falls back to Browse.
        controller.library_window_mut().media_library_available = false;
        controller
            .select_segment(VlcLibrarySegmentType::Video.as_raw())
            .expect("fallback to Browse should succeed");
        assert_eq!(
            controller.library_window().library_segment_type,
            VlcLibrarySegmentType::Browse.as_raw()
        );
    }

    #[test]
    fn delegate_guards_headers_unavailable_items_and_parent_collapse() {
        let mut controller = VlcLibraryWindowNavigationSidebarViewController::init_with_library_window(
            VlcLibraryWindow::default(),
        );
        controller.view_did_load(0.0).expect("load should succeed");

        // Row 2 is the "Media Library" header item.
        assert!(controller.is_group_item(2));
        assert_eq!(
            controller.cell_identifier_for_row(2).unwrap(),
            VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER
        );
        assert!(controller.selection_indexes_for_proposed_selection(&[2]).is_empty());

        // Selecting a child prevents collapsing its parent.
        controller
            .select_segment(VlcLibrarySegmentType::ShowsVideoSub.as_raw())
            .expect("shows sub-segment should select");
        let video_path = controller
            .path_for_segment_type(VlcLibrarySegmentType::Video.as_raw())
            .expect("video segment must exist");
        assert!(!controller.should_collapse_item(&video_path));

        // Unavailable media-library items preserve existing selection.
        controller.library_window_mut().media_library_available = false;
        let current = controller.outline_view.selected_rows.clone();
        assert_eq!(controller.selection_indexes_for_proposed_selection(&[0]), current);
    }

    #[test]
    fn status_notifier_and_bookmarked_selection_update_state() {
        let mut segments = VlcLibrarySegment::default_library_segments();
        let browse = segments
            .iter_mut()
            .find(|s| s.segment_type == VlcLibrarySegmentType::Browse.as_raw())
            .expect("browse segment present");
        browse.child_nodes.push(VlcLibrarySegment::bookmarked(
            "Downloads",
            "file:///Users/vlc/Downloads",
        ));

        let mut controller = VlcLibraryWindowNavigationSidebarViewController::init_with_library_window(
            VlcLibraryWindow::default(),
        );
        controller.view_did_load(12.0).expect("load should succeed");
        controller
            .internal_nodes_changed(Some(segments))
            .expect("updated segments should reload");

        controller.status_view_size_changed(32.0);
        controller.status_view_activated();
        assert!(!controller.status_notifier_view.hidden);
        assert_eq!(controller.outline_view_scroll_view.content_insets.bottom, 32.0);
        controller.status_view_deactivated();
        assert!(controller.status_notifier_view.hidden);
        assert_eq!(controller.outline_view_scroll_view.content_insets.bottom, 0.0);

        controller
            .select_segment(VlcLibrarySegmentType::BrowseBookmarkedLocationSub.as_raw())
            .expect("bookmarked sub-segment should select");
        controller.outline_view_selection_did_change();
        assert_eq!(
            controller.library_window().browsed_mrls,
            vec!["file:///Users/vlc/Downloads".to_string()]
        );
        assert_eq!(controller.outline_view.disclosure_caret_refresh_count, 1);
    }
}
