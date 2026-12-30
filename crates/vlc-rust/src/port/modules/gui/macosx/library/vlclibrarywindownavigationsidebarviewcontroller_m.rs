//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarViewController.m`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/gui/macosx/library/VLCLibraryWindowNavigationSidebarViewController.m`
//!   (and companion header `VLCLibraryWindowNavigationSidebarViewController.h`)
//! - Original author: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (VLC authors and VideoLAN)
//!
//! This module provides a self-contained pure-Rust model of the macOS library
//! window navigation sidebar view controller: segment hierarchy construction,
//! `NSTreeController`/`NSOutlineView` row projection and expansion state,
//! segment selection with media-library fallback, status notifier scroll-inset
//! adjustment, outline-view delegate policy, and bookmarked-location vnode
//! observation/rename reconciliation.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

use crate::prelude::*;

/// Cell identifier for regular navigation sidebar segment rows (matches XIB).
pub const VLC_LIBRARY_SEGMENT_CELL_IDENTIFIER: &str = "VLCLibrarySegmentCellIdentifier";

/// Cell identifier for group header rows in the navigation sidebar (matches XIB).
pub const VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER: &str = "VLCLibrarySegmentHeaderCellIdentifier";

/// Nib name loaded by `initWithLibraryWindow:`.
pub const VLC_LIBRARY_WINDOW_NAVIGATION_SIDEBAR_VIEW_NIB: &str =
    "VLCLibraryWindowNavigationSidebarView";

/// UserDefaults key storing bookmarked folder MRL strings.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification name posted when bookmarked locations change.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Notification name posted when the status notifier view becomes active.
pub const VLC_STATUS_NOTIFIER_VIEW_ACTIVATED: &str = "VLCStatusNotifierViewActivated";

/// Notification name posted when the status notifier view becomes inactive.
pub const VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED: &str = "VLCStatusNotifierViewDeactivated";

/// Notification name posted when an AppKit view's frame changes.
pub const NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION: &str = "NSViewFrameDidChangeNotification";

/// Numeric segment identifiers matching `VLCLibrarySegmentType` in `VLCLibrarySegment.h`.
/// Window restoration persists these exact numeric values.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum LibrarySegmentType {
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
    // Persisted segment IDs 14 and 15 belonged to Groups.
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

impl LibrarySegmentType {
    /// Converts a raw `NSInteger` (`isize`) into a `LibrarySegmentType` if known.
    pub const fn from_isize(value: isize) -> Option<Self> {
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

    /// Returns `true` if `raw` lies strictly between `LowSentinel` and `HighSentinel`
    /// and corresponds to a defined segment variant.
    pub const fn is_valid_segment_value(raw: isize) -> bool {
        raw > (Self::LowSentinel as isize)
            && raw < (Self::HighSentinel as isize)
            && Self::from_isize(raw).is_some()
    }

    /// Returns `true` when this segment requires an active media library model.
    pub const fn media_library_required(self) -> bool {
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

    /// Returns the human-readable display string for a built-in segment type.
    pub const fn default_display_string(self) -> &'static str {
        match self {
            Self::LowSentinel | Self::HighSentinel => "",
            Self::Home => "Home",
            Self::Favorites => "Favorites",
            Self::Header => "Library",
            Self::Video => "Video",
            Self::ShowsVideoSub => "Shows",
            Self::MoviesVideoSub => "Movies",
            Self::Music => "Music",
            Self::ArtistsMusicSub => "Artists",
            Self::AlbumsMusicSub => "Albums",
            Self::SongsMusicSub => "Songs",
            Self::GenresMusicSub => "Genres",
            Self::Playlists => "Playlists",
            Self::PlaylistsMusicOnlySub => "Music Playlists",
            Self::PlaylistsVideoOnlySub => "Video Playlists",
            Self::Browse => "Browse",
            Self::BrowseBookmarkedLocationSub => "Bookmarked Location",
            Self::Streams => "Streams",
            Self::History => "History",
            Self::Search => "Search",
        }
    }

    /// Returns the icon identifier for a built-in segment type.
    pub const fn default_display_image(self) -> &'static str {
        match self {
            Self::LowSentinel | Self::HighSentinel | Self::Header => "",
            Self::Home => "house",
            Self::Favorites => "heart",
            Self::Video => "film",
            Self::ShowsVideoSub => "tv",
            Self::MoviesVideoSub => "film.stack",
            Self::Music => "music.note",
            Self::ArtistsMusicSub => "music.mic",
            Self::AlbumsMusicSub => "square.stack",
            Self::SongsMusicSub => "music.quarternote.3",
            Self::GenresMusicSub => "guitars",
            Self::Playlists | Self::PlaylistsMusicOnlySub | Self::PlaylistsVideoOnlySub => {
                "music.note.list"
            }
            Self::Browse => "folder",
            Self::BrowseBookmarkedLocationSub => "bookmark",
            Self::Streams => "antenna.radiowaves.left.and.right",
            Self::History => "clock",
            Self::Search => "magnifyingglass",
        }
    }
}

/// Edge insets matching `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Model object for a bookmarked folder location (`VLCLibrarySegmentBookmarkedLocation`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibrarySegmentBookmarkedLocation {
    pub segment_type: LibrarySegmentType,
    pub name: String,
    pub mrl: String,
}

impl LibrarySegmentBookmarkedLocation {
    pub fn new(segment_type: LibrarySegmentType, name: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            segment_type,
            name: name.into(),
            mrl: mrl.into(),
        }
    }
}

/// Value stored in `VLCLibrarySegment.representedObject`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SegmentRepresentedObject {
    /// Mirrors `NSNumber` wrapping `VLCLibrarySegmentType`.
    SegmentTypeId(LibrarySegmentType),
    /// Mirrors `VLCLibrarySegmentBookmarkedLocation`.
    BookmarkedLocation(LibrarySegmentBookmarkedLocation),
}

/// Navigation sidebar segment descriptor mirroring `VLCLibrarySegment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibrarySegment {
    pub segment_type: LibrarySegmentType,
    pub display_string: String,
    pub display_image: String,
    pub media_library_required: bool,
    pub represented_object: SegmentRepresentedObject,
    pub child_nodes: Vec<LibrarySegment>,
}

impl LibrarySegment {
    /// Constructs a standard segment node for `segment_type` with no children.
    pub fn with_segment_type(segment_type: LibrarySegmentType) -> Self {
        Self {
            segment_type,
            display_string: segment_type.default_display_string().to_owned(),
            display_image: segment_type.default_display_image().to_owned(),
            media_library_required: segment_type.media_library_required(),
            represented_object: SegmentRepresentedObject::SegmentTypeId(segment_type),
            child_nodes: Vec::new(),
        }
    }

    /// Constructs a bookmarked-location child segment under `Browse`.
    pub fn bookmarked_location(name: impl Into<String>, mrl: impl Into<String>) -> Self {
        let name = name.into();
        let mrl = mrl.into();
        Self {
            segment_type: LibrarySegmentType::BrowseBookmarkedLocationSub,
            display_string: name.clone(),
            display_image: LibrarySegmentType::BrowseBookmarkedLocationSub
                .default_display_image()
                .to_owned(),
            media_library_required: false,
            represented_object: SegmentRepresentedObject::BookmarkedLocation(
                LibrarySegmentBookmarkedLocation::new(
                    LibrarySegmentType::BrowseBookmarkedLocationSub,
                    name,
                    mrl,
                ),
            ),
            child_nodes: Vec::new(),
        }
    }

    /// Number of direct child nodes (`childCount` key path).
    pub fn child_count(&self) -> usize {
        self.child_nodes.len()
    }

    /// Whether this segment is a leaf node (`leaf` key path).
    pub fn is_leaf(&self) -> bool {
        self.child_nodes.is_empty()
    }

    /// Builds the default VLC library sidebar segments hierarchy, optionally attaching
    /// bookmarked locations beneath `Browse`.
    pub fn library_segments_with_bookmarks(bookmarked_mrls: &[String]) -> Vec<Self> {
        let mut video = Self::with_segment_type(LibrarySegmentType::Video);
        video.child_nodes = vec![
            Self::with_segment_type(LibrarySegmentType::ShowsVideoSub),
            Self::with_segment_type(LibrarySegmentType::MoviesVideoSub),
        ];

        let mut music = Self::with_segment_type(LibrarySegmentType::Music);
        music.child_nodes = vec![
            Self::with_segment_type(LibrarySegmentType::ArtistsMusicSub),
            Self::with_segment_type(LibrarySegmentType::AlbumsMusicSub),
            Self::with_segment_type(LibrarySegmentType::SongsMusicSub),
            Self::with_segment_type(LibrarySegmentType::GenresMusicSub),
        ];

        let mut playlists = Self::with_segment_type(LibrarySegmentType::Playlists);
        playlists.child_nodes = vec![
            Self::with_segment_type(LibrarySegmentType::PlaylistsMusicOnlySub),
            Self::with_segment_type(LibrarySegmentType::PlaylistsVideoOnlySub),
        ];

        let mut browse = Self::with_segment_type(LibrarySegmentType::Browse);
        for mrl in bookmarked_mrls {
            let name = bookmark_display_name(mrl);
            browse.child_nodes.push(Self::bookmarked_location(name, mrl.clone()));
        }

        let mut header = Self::with_segment_type(LibrarySegmentType::Header);
        header.display_string = "Media Library".to_owned();

        let mut sources_header = Self::with_segment_type(LibrarySegmentType::Header);
        sources_header.display_string = "Sources".to_owned();

        vec![
            Self::with_segment_type(LibrarySegmentType::Home),
            Self::with_segment_type(LibrarySegmentType::Favorites),
            header,
            video,
            music,
            playlists,
            Self::with_segment_type(LibrarySegmentType::History),
            sources_header,
            browse,
            Self::with_segment_type(LibrarySegmentType::Streams),
        ]
    }
}

/// Tree node projection mirroring `NSTreeNode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TreeNode {
    pub id: usize,
    pub parent_id: Option<usize>,
    pub segment: LibrarySegment,
    pub child_nodes: Vec<TreeNode>,
}

/// Tree controller state mirroring `NSTreeController`.
#[derive(Debug, Clone, Default)]
pub struct TreeController {
    pub object_class: &'static str,
    pub count_key_path: &'static str,
    pub children_key_path: &'static str,
    pub leaf_key_path: &'static str,
    pub content: Vec<LibrarySegment>,
    pub arranged_roots: Vec<TreeNode>,
    next_node_id: usize,
}

impl TreeController {
    pub fn new() -> Self {
        Self {
            object_class: "VLCLibrarySegment",
            count_key_path: "childCount",
            children_key_path: "childNodes",
            leaf_key_path: "leaf",
            content: Vec::new(),
            arranged_roots: Vec::new(),
            next_node_id: 1,
        }
    }

    /// Rebuilds `arranged_roots` from `segments` (models `bind:@"contentArray"`).
    pub fn bind_content_array(&mut self, segments: Vec<LibrarySegment>) {
        self.content = segments;
        self.next_node_id = 1;
        let mut roots = Vec::with_capacity(self.content.len());
        let snapshot = self.content.clone();
        for seg in snapshot {
            roots.push(self.build_node(seg, None));
        }
        self.arranged_roots = roots;
    }

    fn build_node(&mut self, segment: LibrarySegment, parent_id: Option<usize>) -> TreeNode {
        let id = self.next_node_id;
        self.next_node_id += 1;
        let mut children = Vec::with_capacity(segment.child_nodes.len());
        for child_seg in &segment.child_nodes {
            children.push(self.build_node(child_seg.clone(), Some(id)));
        }
        TreeNode {
            id,
            parent_id,
            segment,
            child_nodes: children,
        }
    }

    /// Looks up a node by its unique ID.
    pub fn node_by_id(&self, id: usize) -> Option<&TreeNode> {
        fn find_in(nodes: &[TreeNode], target: usize) -> Option<&TreeNode> {
            for node in nodes {
                if node.id == target {
                    return Some(node);
                }
                if let Some(found) = find_in(&node.child_nodes, target) {
                    return Some(found);
                }
            }
            None
        }
        find_in(&self.arranged_roots, id)
    }
}

/// Row size style mirroring `NSTableViewRowSizeStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TableViewRowSizeStyle {
    #[default]
    Medium,
}

/// Semantic cell color used in `outlineView:viewForTableColumn:item:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum OutlineCellColor {
    Accent,
    TertiaryLabel,
    DefaultText,
}

/// Cell view configuration produced by `outlineView:viewForTableColumn:item:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OutlineCellView {
    pub identifier: &'static str,
    pub display_string: String,
    pub display_image: String,
    pub text_color: OutlineCellColor,
    pub image_tint_color: OutlineCellColor,
    pub is_header: bool,
    pub media_library_unavailable: bool,
}

/// Outline view state mirroring `VLCLibraryWindowNavigationSidebarOutlineView`.
#[derive(Debug, Clone)]
pub struct NavigationSidebarOutlineView {
    pub row_size_style: TableViewRowSizeStyle,
    pub allows_multiple_selection: bool,
    pub allows_empty_selection: bool,
    pub allows_column_selection: bool,
    pub allows_column_reordering: bool,
    expanded_node_ids: HashSet<usize>,
    visible_node_ids: Vec<usize>,
    selected_rows: Vec<usize>,
    pub disclosure_caret_refresh_count: u64,
    pub reload_count: u64,
}

impl Default for NavigationSidebarOutlineView {
    fn default() -> Self {
        Self {
            row_size_style: TableViewRowSizeStyle::Medium,
            allows_multiple_selection: false,
            allows_empty_selection: false,
            allows_column_selection: false,
            allows_column_reordering: false,
            expanded_node_ids: HashSet::new(),
            visible_node_ids: Vec::new(),
            selected_rows: Vec::new(),
            disclosure_caret_refresh_count: 0,
            reload_count: 0,
        }
    }
}

impl NavigationSidebarOutlineView {
    /// Recomputes visible rows from the tree controller's `arranged_roots` and expansion state.
    pub fn reload_data(&mut self, tree_controller: &TreeController) {
        self.visible_node_ids.clear();
        self.collect_visible(&tree_controller.arranged_roots);
        self.reload_count += 1;
        // Clamp any out-of-range selected rows.
        let count = self.visible_node_ids.len();
        self.selected_rows.retain(|&idx| idx < count);
    }

    fn collect_visible(&mut self, nodes: &[TreeNode]) {
        for node in nodes {
            self.visible_node_ids.push(node.id);
            if self.expanded_node_ids.contains(&node.id) {
                self.collect_visible(&node.child_nodes);
            }
        }
    }

    pub fn is_item_expanded(&self, node_id: usize) -> bool {
        self.expanded_node_ids.contains(&node_id)
    }

    pub fn expand_item(&mut self, node_id: usize, tree_controller: &TreeController) {
        if self.expanded_node_ids.insert(node_id) {
            self.visible_node_ids.clear();
            self.collect_visible(&tree_controller.arranged_roots);
        }
    }

    pub fn collapse_item(&mut self, node_id: usize, tree_controller: &TreeController) {
        if self.expanded_node_ids.remove(&node_id) {
            self.visible_node_ids.clear();
            self.collect_visible(&tree_controller.arranged_roots);
            let count = self.visible_node_ids.len();
            self.selected_rows.retain(|&idx| idx < count);
        }
    }

    pub fn row_for_item(&self, node_id: usize) -> Option<usize> {
        self.visible_node_ids.iter().position(|&id| id == node_id)
    }

    pub fn item_at_row(&self, row: usize) -> Option<usize> {
        self.visible_node_ids.get(row).copied()
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.selected_rows.first().copied()
    }

    pub fn selected_row_indexes(&self) -> &[usize] {
        &self.selected_rows
    }

    pub fn select_row_indexes(&mut self, rows: &[usize], by_extending_selection: bool) {
        if !by_extending_selection {
            self.selected_rows.clear();
        }
        for &row in rows {
            if row < self.visible_node_ids.len() && !self.selected_rows.contains(&row) {
                self.selected_rows.push(row);
                if !self.allows_multiple_selection {
                    break;
                }
            }
        }
    }

    pub fn visible_row_count(&self) -> usize {
        self.visible_node_ids.len()
    }

    pub fn refresh_disclosure_caret(&mut self) {
        self.disclosure_caret_refresh_count += 1;
    }
}

/// Scroll view state for `outlineViewScrollView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollViewState {
    pub content_insets: EdgeInsets,
}

/// Status notifier view state mirroring `VLCStatusNotifierView`.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusNotifierViewState {
    pub height: f64,
    pub hidden: bool,
    pub alpha_value: f64,
    pub posts_frame_changed_notifications: bool,
}

impl Default for StatusNotifierViewState {
    fn default() -> Self {
        Self {
            height: 28.0,
            hidden: true,
            alpha_value: 0.0,
            posts_frame_changed_notifications: false,
        }
    }
}

/// Window state mirroring `VLCLibraryWindow` interactions used by the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub library_segment_type: LibrarySegmentType,
    pub library_model_available: bool,
    pub safe_top_inset: f64,
    pub browsed_mrls: Vec<String>,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            library_segment_type: LibrarySegmentType::Home,
            library_model_available: true,
            safe_top_inset: 0.0,
            browsed_mrls: Vec::new(),
        }
    }
}

impl LibraryWindowState {
    /// Records `browseFolderByMrl:`.
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) {
        self.browsed_mrls.push(mrl.to_owned());
    }
}

/// Bitflags matching `DISPATCH_VNODE_DELETE | DISPATCH_VNODE_RENAME`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VnodeWatchFlags(pub u32);

impl VnodeWatchFlags {
    pub const DELETE: Self = Self(1 << 0);
    pub const RENAME: Self = Self(1 << 1);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Active vnode observation entry stored in `observedPathDispatchSources`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObservedBookmarkSource {
    pub mrl: String,
    pub filesystem_path: String,
    pub flags: VnodeWatchFlags,
    pub inode_hint: Option<u64>,
}

/// Pure-Rust port of `VLCLibraryWindowNavigationSidebarViewController`.
#[derive(Debug, Clone)]
pub struct VLCLibraryWindowNavigationSidebarViewController {
    pub nib_name: &'static str,
    pub library_window: LibraryWindowState,
    pub segments: Vec<LibrarySegment>,
    pub tree_controller: TreeController,
    pub outline_view: NavigationSidebarOutlineView,
    pub outline_view_scroll_view: ScrollViewState,
    pub status_notifier_view: StatusNotifierViewState,
    pub ignore_segment_selection_changes: bool,
    pub scroll_view_insets: EdgeInsets,
    pub observed_path_dispatch_sources: BTreeMap<String, ObservedBookmarkSource>,
    pub bookmarked_locations: Vec<String>,
    pub registered_notifications: BTreeSet<&'static str>,
    pub view_loaded: bool,
}

impl VLCLibraryWindowNavigationSidebarViewController {
    /// Port of `initWithLibraryWindow:`.
    pub fn init_with_library_window(library_window: LibraryWindowState) -> Self {
        Self {
            nib_name: VLC_LIBRARY_WINDOW_NAVIGATION_SIDEBAR_VIEW_NIB,
            library_window,
            segments: LibrarySegment::library_segments_with_bookmarks(&[]),
            tree_controller: TreeController::new(),
            outline_view: NavigationSidebarOutlineView::default(),
            outline_view_scroll_view: ScrollViewState::default(),
            status_notifier_view: StatusNotifierViewState::default(),
            ignore_segment_selection_changes: false,
            scroll_view_insets: EdgeInsets::default(),
            observed_path_dispatch_sources: BTreeMap::new(),
            bookmarked_locations: Vec::new(),
            registered_notifications: BTreeSet::new(),
            view_loaded: false,
        }
    }

    /// Port of `viewDidLoad`.
    pub fn view_did_load(&mut self) -> VlcResult<()> {
        self.tree_controller = TreeController::new();
        self.outline_view.row_size_style = TableViewRowSizeStyle::Medium;
        self.outline_view.allows_multiple_selection = false;
        self.outline_view.allows_empty_selection = false;
        self.outline_view.allows_column_selection = false;
        self.outline_view.allows_column_reordering = false;

        self.internal_nodes_changed()?;

        let current_insets = self.outline_view_scroll_view.content_insets;
        self.scroll_view_insets = EdgeInsets::new(
            current_insets.top + self.library_window.safe_top_inset,
            current_insets.left,
            current_insets.bottom,
            current_insets.right,
        );

        self.status_notifier_view.posts_frame_changed_notifications = true;

        self.registered_notifications
            .insert(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        self.registered_notifications
            .insert(VLC_STATUS_NOTIFIER_VIEW_ACTIVATED);
        self.registered_notifications
            .insert(VLC_STATUS_NOTIFIER_VIEW_DEACTIVATED);
        self.registered_notifications
            .insert(NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION);

        self.view_loaded = true;
        Ok(())
    }

    /// Port of `internalNodesChanged:`.
    pub fn internal_nodes_changed(&mut self) -> VlcResult<()> {
        let current_segment_type = self.library_window.library_segment_type;

        let mut expanded_segment_types = HashSet::new();
        for segment in &self.tree_controller.content {
            if let Some(node) = self.node_for_segment_type(segment.segment_type) {
                if self.outline_view.is_item_expanded(node.id) {
                    expanded_segment_types.insert(segment.segment_type);
                }
            }
        }

        self.ignore_segment_selection_changes = true;

        self.segments = LibrarySegment::library_segments_with_bookmarks(&self.bookmarked_locations);
        self.tree_controller.bind_content_array(self.segments.clone());
        self.outline_view.reload_data(&self.tree_controller);

        self.ignore_segment_selection_changes = false;

        self.update_bookmark_observation();

        let arranged_segments: Vec<LibrarySegmentType> = self
            .tree_controller
            .content
            .iter()
            .map(|s| s.segment_type)
            .collect();
        for seg_type in arranged_segments {
            if expanded_segment_types.contains(&seg_type) {
                if let Some(node_id) = self.node_for_segment_type(seg_type).map(|n| n.id) {
                    self.outline_view.expand_item(node_id, &self.tree_controller);
                }
            }
        }

        self.select_segment(current_segment_type as isize)
    }

    /// Port of `updateBookmarkObservation`.
    pub fn update_bookmark_observation(&mut self) {
        if self.bookmarked_locations.is_empty() {
            return;
        }

        let mut deleted_locations: HashSet<String> =
            self.observed_path_dispatch_sources.keys().cloned().collect();

        for location_mrl in &self.bookmarked_locations {
            deleted_locations.remove(location_mrl);
            if self.observed_path_dispatch_sources.contains_key(location_mrl) {
                continue;
            }
            let Some(path) = file_mrl_to_path(location_mrl) else {
                continue;
            };
            let source = ObservedBookmarkSource {
                mrl: location_mrl.clone(),
                filesystem_path: path,
                flags: VnodeWatchFlags(VnodeWatchFlags::DELETE.0 | VnodeWatchFlags::RENAME.0),
                inode_hint: None,
            };
            self.observed_path_dispatch_sources
                .insert(location_mrl.clone(), source);
        }

        for deleted in deleted_locations {
            self.observed_path_dispatch_sources.remove(&deleted);
        }
    }

    /// Handles a vnode delete/rename event for an observed bookmark MRL, updating
    /// `bookmarked_locations` on rename and refreshing `internal_nodes_changed`.
    pub fn handle_bookmark_vnode_event(
        &mut self,
        location_mrl: &str,
        event_flags: VnodeWatchFlags,
        new_file_name: Option<&str>,
    ) -> VlcResult<()> {
        if event_flags.contains(VnodeWatchFlags::RENAME) {
            if let Some(new_name) = new_file_name {
                if let Some(idx) = self
                    .bookmarked_locations
                    .iter()
                    .position(|mrl| mrl == location_mrl)
                {
                    if let Some(new_mrl) = replace_mrl_last_component(location_mrl, new_name) {
                        self.bookmarked_locations[idx] = new_mrl;
                    }
                }
            }
        }
        self.internal_nodes_changed()
    }

    /// Port of `statusViewActivated:`.
    pub fn status_view_activated(&mut self) {
        let status_notifier_height = self.status_notifier_view.height;
        self.outline_view_scroll_view.content_insets = EdgeInsets::new(
            self.scroll_view_insets.top,
            self.scroll_view_insets.left,
            self.scroll_view_insets.bottom + status_notifier_height,
            self.scroll_view_insets.right,
        );
        self.status_notifier_view.hidden = false;
        self.status_notifier_view.alpha_value = 1.0;
    }

    /// Port of `statusViewDeactivated:`.
    pub fn status_view_deactivated(&mut self) {
        self.status_notifier_view.alpha_value = 0.0;
        self.status_notifier_view.hidden = true;
        self.outline_view_scroll_view.content_insets = self.scroll_view_insets;
    }

    /// Port of `statusViewSizeChanged:`.
    pub fn status_view_size_changed(&mut self) {
        if self.status_notifier_view.hidden {
            return;
        }
        let status_notifier_height = self.status_notifier_view.height;
        self.outline_view_scroll_view.content_insets = EdgeInsets::new(
            self.scroll_view_insets.top,
            self.scroll_view_insets.left,
            self.scroll_view_insets.bottom + status_notifier_height,
            self.scroll_view_insets.right,
        );
    }

    /// Port of `nodeForSegmentType:` (breadth-first search over `treeController.arrangedObjects`).
    pub fn node_for_segment_type(&self, segment_type: LibrarySegmentType) -> Option<&TreeNode> {
        let mut queue: VecDeque<&TreeNode> = self.tree_controller.arranged_roots.iter().collect();
        while !queue.is_empty() {
            let level_len = queue.len();
            for _ in 0..level_len {
                if let Some(node) = queue.pop_front() {
                    if node.segment.segment_type == segment_type {
                        return Some(node);
                    }
                    for child in &node.child_nodes {
                        queue.push_back(child);
                    }
                }
            }
        }
        None
    }

    /// Port of `expandParentsOfNode:`.
    pub fn expand_parents_of_node(&mut self, target_node_id: usize) {
        let mut parent_ids = Vec::new();
        let mut current_parent = self
            .tree_controller
            .node_by_id(target_node_id)
            .and_then(|n| n.parent_id);
        while let Some(pid) = current_parent {
            parent_ids.push(pid);
            current_parent = self
                .tree_controller
                .node_by_id(pid)
                .and_then(|n| n.parent_id);
        }
        parent_ids.reverse();
        for pid in parent_ids {
            self.outline_view.expand_item(pid, &self.tree_controller);
        }
    }

    /// Port of `selectSegment:`.
    pub fn select_segment(&mut self, segment_type_raw: isize) -> VlcResult<()> {
        if !LibrarySegmentType::is_valid_segment_value(segment_type_raw) {
            return Err(VlcError::InvalidArg(format!(
                "Invalid segment type value provided: {segment_type_raw}"
            )));
        }

        let mut segment_type = LibrarySegmentType::from_isize(segment_type_raw)
            .ok_or_else(|| VlcError::InvalidArg("Invalid segment type value".to_owned()))?;

        if segment_type == LibrarySegmentType::Header {
            return Ok(());
        }

        let segment = LibrarySegment::with_segment_type(segment_type);
        if segment.media_library_required && !self.library_window.library_model_available {
            segment_type = LibrarySegmentType::Browse;
        }

        let mut target_node_id = self.node_for_segment_type(segment_type).map(|n| n.id);
        if target_node_id.is_none() {
            // Fallback to Browse if the segment is not available
            segment_type = LibrarySegmentType::Browse;
            target_node_id = self.node_for_segment_type(segment_type).map(|n| n.id);
        }

        self.library_window.library_segment_type = segment_type;

        if let Some(node_id) = target_node_id {
            self.expand_parents_of_node(node_id);
            if let Some(row) = self.outline_view.row_for_item(node_id) {
                self.outline_view.select_row_indexes(&[row], false);
            }
        }
        Ok(())
    }

    /// Port of `outlineView:viewForTableColumn:item:`.
    pub fn outline_view_cell_for_item(&self, item_id: usize) -> VlcResult<OutlineCellView> {
        let tree_node = self
            .tree_controller
            .node_by_id(item_id)
            .ok_or(VlcError::NoObj)?;
        let segment = &tree_node.segment;
        let is_header = self.outline_view_is_group_item(item_id);
        let identifier = if is_header {
            VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER
        } else {
            VLC_LIBRARY_SEGMENT_CELL_IDENTIFIER
        };

        let media_library_unavailable =
            segment.media_library_required && !self.library_window.library_model_available;

        let (text_color, image_tint_color) = if media_library_unavailable {
            (
                OutlineCellColor::TertiaryLabel,
                OutlineCellColor::TertiaryLabel,
            )
        } else {
            (OutlineCellColor::DefaultText, OutlineCellColor::Accent)
        };

        Ok(OutlineCellView {
            identifier,
            display_string: segment.display_string.clone(),
            display_image: segment.display_image.clone(),
            text_color,
            image_tint_color,
            is_header,
            media_library_unavailable,
        })
    }

    /// Port of `outlineView:selectionIndexesForProposedSelection:`.
    pub fn outline_view_selection_indexes_for_proposed_selection(
        &self,
        proposed_selection_indexes: &[usize],
    ) -> Vec<usize> {
        if let Some(&first_index) = proposed_selection_indexes.first() {
            if let Some(node_id) = self.outline_view.item_at_row(first_index) {
                if let Some(node) = self.tree_controller.node_by_id(node_id) {
                    let segment = &node.segment;
                    if segment.segment_type == LibrarySegmentType::Header {
                        return Vec::new();
                    }
                    let media_library_unavailable = segment.media_library_required
                        && !self.library_window.library_model_available;
                    if media_library_unavailable {
                        return self.outline_view.selected_row_indexes().to_vec();
                    }
                }
            }
        }
        proposed_selection_indexes.to_vec()
    }

    /// Port of `outlineViewSelectionDidChange:`.
    pub fn outline_view_selection_did_change(&mut self) -> VlcResult<()> {
        if self.ignore_segment_selection_changes {
            return Ok(());
        }

        let selected_row = self.outline_view.selected_row().ok_or(VlcError::NoObj)?;
        let node_id = self
            .outline_view
            .item_at_row(selected_row)
            .ok_or(VlcError::NoObj)?;
        let segment = self
            .tree_controller
            .node_by_id(node_id)
            .map(|n| n.segment.clone())
            .ok_or(VlcError::NoObj)?;

        match &segment.represented_object {
            SegmentRepresentedObject::SegmentTypeId(_) => {
                self.library_window.library_segment_type = segment.segment_type;
            }
            SegmentRepresentedObject::BookmarkedLocation(bookmarked_location) => {
                self.library_window
                    .browse_folder_by_mrl(&bookmarked_location.mrl);
            }
        }

        self.outline_view.refresh_disclosure_caret();
        Ok(())
    }

    /// Port of `outlineView:isGroupItem:`.
    pub fn outline_view_is_group_item(&self, item_id: usize) -> bool {
        self.tree_controller
            .node_by_id(item_id)
            .is_some_and(|n| n.segment.segment_type == LibrarySegmentType::Header)
    }

    /// Port of `outlineView:shouldCollapseItem:`.
    pub fn outline_view_should_collapse_item(&self, item_id: usize) -> bool {
        let Some(node) = self.tree_controller.node_by_id(item_id) else {
            return true;
        };
        let Some(selected_row) = self.outline_view.selected_row() else {
            return true;
        };
        let Some(selected_item_id) = self.outline_view.item_at_row(selected_row) else {
            return true;
        };
        let Some(selected_node) = self.tree_controller.node_by_id(selected_item_id) else {
            return true;
        };

        let selected_type = selected_node.segment.segment_type;
        !node
            .segment
            .child_nodes
            .iter()
            .any(|child| child.segment_type == selected_type)
    }
}

/// Extracts a filesystem path from a `file://` MRL (or returns `None` for non-file/empty MRLs).
pub fn file_mrl_to_path(mrl: &str) -> Option<String> {
    let trimmed = mrl.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        let path = if rest.starts_with('/') {
            rest
        } else if rest.starts_with("localhost/") {
            &rest[9..] // keep leading '/'
        } else {
            return None;
        };
        if path.is_empty() {
            None
        } else {
            Some(path.to_owned())
        }
    } else if trimmed.starts_with('/') {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

/// Computes a display name from a bookmark MRL's final path component.
pub fn bookmark_display_name(mrl: &str) -> String {
    let trimmed = mrl.trim_end_matches('/');
    trimmed
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(mrl)
        .to_owned()
}

/// Replaces the last path component of an MRL (mirrors `URLByDeletingLastPathComponent` +
/// `URLByAppendingPathComponent`).
pub fn replace_mrl_last_component(mrl: &str, new_name: &str) -> Option<String> {
    if new_name.is_empty() {
        return None;
    }
    let trimmed = mrl.trim_end_matches('/');
    let slash_idx = trimmed.rfind('/')?;
    let parent = &trimmed[..slash_idx];
    if parent == "file:/" || parent == "file:" {
        return Some(format!("file:///{new_name}"));
    }
    Some(format!("{parent}/{new_name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_did_load_configures_controller_insets_and_observers() {
        let mut window = LibraryWindowState::default();
        window.safe_top_inset = 38.0;
        window.library_segment_type = LibrarySegmentType::Home;

        let mut vc = VLCLibraryWindowNavigationSidebarViewController::init_with_library_window(window);
        vc.outline_view_scroll_view.content_insets = EdgeInsets::new(4.0, 2.0, 6.0, 2.0);

        vc.view_did_load().expect("view_did_load should succeed");

        assert!(vc.view_loaded);
        assert_eq!(vc.scroll_view_insets, EdgeInsets::new(42.0, 2.0, 6.0, 2.0));
        assert!(vc.status_notifier_view.posts_frame_changed_notifications);
        assert!(!vc.outline_view.allows_multiple_selection);
        assert!(!vc.outline_view.allows_empty_selection);
        assert!(vc
            .registered_notifications
            .contains(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED));
        assert!(vc
            .registered_notifications
            .contains(VLC_STATUS_NOTIFIER_VIEW_ACTIVATED));
    }

    #[test]
    fn select_segment_expands_parents_and_falls_back_without_media_library() {
        let mut window = LibraryWindowState::default();
        window.library_model_available = true;
        let mut vc = VLCLibraryWindowNavigationSidebarViewController::init_with_library_window(window);
        vc.view_did_load().unwrap();

        // Selecting a nested music child expands Music and selects the child row.
        vc.select_segment(LibrarySegmentType::AlbumsMusicSub as isize)
            .unwrap();
        assert_eq!(
            vc.library_window.library_segment_type,
            LibrarySegmentType::AlbumsMusicSub
        );
        let music_id = vc
            .node_for_segment_type(LibrarySegmentType::Music)
            .unwrap()
            .id;
        assert!(vc.outline_view.is_item_expanded(music_id));
        assert!(!vc.outline_view_should_collapse_item(music_id));

        // Disabling media library forces media-library segments to fall back to Browse.
        vc.library_window.library_model_available = false;
        vc.select_segment(LibrarySegmentType::Home as isize).unwrap();
        assert_eq!(
            vc.library_window.library_segment_type,
            LibrarySegmentType::Browse
        );

        // Sentinel values must return InvalidArg.
        assert!(vc
            .select_segment(LibrarySegmentType::LowSentinel as isize)
            .is_err());
        assert!(vc
            .select_segment(LibrarySegmentType::HighSentinel as isize)
            .is_err());
    }

    #[test]
    fn outline_delegate_rejects_headers_and_unavailable_library_items() {
        let mut window = LibraryWindowState::default();
        window.library_model_available = false;
        let mut vc = VLCLibraryWindowNavigationSidebarViewController::init_with_library_window(window);
        vc.view_did_load().unwrap();

        let browse_id = vc
            .node_for_segment_type(LibrarySegmentType::Browse)
            .unwrap()
            .id;
        let browse_row = vc.outline_view.row_for_item(browse_id).unwrap();
        assert_eq!(vc.outline_view.selected_row(), Some(browse_row));

        // Header row cannot be selected.
        let header_id = vc
            .node_for_segment_type(LibrarySegmentType::Header)
            .unwrap()
            .id;
        let header_row = vc.outline_view.row_for_item(header_id).unwrap();
        assert!(vc
            .outline_view_selection_indexes_for_proposed_selection(&[header_row])
            .is_empty());

        let header_cell = vc.outline_view_cell_for_item(header_id).unwrap();
        assert_eq!(
            header_cell.identifier,
            VLC_LIBRARY_SEGMENT_HEADER_CELL_IDENTIFIER
        );
        assert!(header_cell.is_header);

        // Unavailable media-library row keeps existing selection and uses TertiaryLabel color.
        let home_id = vc
            .node_for_segment_type(LibrarySegmentType::Home)
            .unwrap()
            .id;
        let home_row = vc.outline_view.row_for_item(home_id).unwrap();
        assert_eq!(
            vc.outline_view_selection_indexes_for_proposed_selection(&[home_row]),
            vec![browse_row]
        );
        let home_cell = vc.outline_view_cell_for_item(home_id).unwrap();
        assert_eq!(home_cell.text_color, OutlineCellColor::TertiaryLabel);
        assert_eq!(home_cell.image_tint_color, OutlineCellColor::TertiaryLabel);
    }

    #[test]
    fn bookmark_observation_and_status_notifier_insets_update_cleanly() {
        let mut vc = VLCLibraryWindowNavigationSidebarViewController::init_with_library_window(
            LibraryWindowState::default(),
        );
        vc.bookmarked_locations = vec!["file:///Users/vlc/Movies".to_owned()];
        vc.view_did_load().unwrap();

        assert!(vc
            .observed_path_dispatch_sources
            .contains_key("file:///Users/vlc/Movies"));

        // Simulate a vnode rename event updating the bookmarked MRL and rebuilding nodes.
        vc.handle_bookmark_vnode_event(
            "file:///Users/vlc/Movies",
            VnodeWatchFlags::RENAME,
            Some("Clips"),
        )
        .unwrap();
        assert_eq!(
            vc.bookmarked_locations,
            vec!["file:///Users/vlc/Clips".to_owned()]
        );
        assert!(vc
            .observed_path_dispatch_sources
            .contains_key("file:///Users/vlc/Clips"));
        assert!(!vc
            .observed_path_dispatch_sources
            .contains_key("file:///Users/vlc/Movies"));

        // Selecting the bookmarked child invokes browseFolderByMrl:.
        let bookmark_id = vc
            .node_for_segment_type(LibrarySegmentType::BrowseBookmarkedLocationSub)
            .unwrap()
            .id;
        vc.expand_parents_of_node(bookmark_id);
        let row = vc.outline_view.row_for_item(bookmark_id).unwrap();
        vc.outline_view.select_row_indexes(&[row], false);
        vc.outline_view_selection_did_change().unwrap();
        assert_eq!(
            vc.library_window.browsed_mrls,
            vec!["file:///Users/vlc/Clips".to_owned()]
        );
        assert_eq!(vc.outline_view.disclosure_caret_refresh_count, 1);

        // Status notifier activation / resize / deactivation updates scroll insets.
        vc.status_notifier_view.height = 32.0;
        vc.status_view_activated();
        assert!(!vc.status_notifier_view.hidden);
        assert_eq!(vc.outline_view_scroll_view.content_insets.bottom, 32.0);
        vc.status_notifier_view.height = 44.0;
        vc.status_view_size_changed();
        assert_eq!(vc.outline_view_scroll_view.content_insets.bottom, 44.0);
        vc.status_view_deactivated();
        assert!(vc.status_notifier_view.hidden);
        assert_eq!(
            vc.outline_view_scroll_view.content_insets,
            vc.scroll_view_insets
        );
    }
}
