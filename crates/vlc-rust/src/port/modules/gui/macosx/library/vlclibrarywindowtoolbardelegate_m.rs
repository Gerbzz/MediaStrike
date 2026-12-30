//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowToolbarDelegate.m`
//! (and its paired interface `VLCLibraryWindowToolbarDelegate.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryWindowToolbarDelegate.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   preserving upstream `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance.

use std::collections::HashMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

use crate::prelude::*;

/// Public toolbar item identifier for the macOS 11+ tracking separator placed
/// after the navigation sidebar toggle button.
pub const VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowTrackingSeparatorToolbarItemIdentifier";

/// Internal toolbar item identifier for the clear-playback-history button.
pub const VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowClearHistoryToolbarItemIdentifier";

/// Internal toolbar item identifier for the dynamic section title item.
pub const VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER: &str =
    "VLCLibraryWindowSectionTitleToolbarItemIdentifier";

/// Standard AppKit flexible space toolbar item identifier.
pub const NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER: &str =
    "NSToolbarFlexibleSpaceItemIdentifier";

/// Divider index in `mainSplitView` tracked by the navigation sidebar separator.
pub const VLC_NAVIGATION_SIDEBAR_DIVIDER_INDEX: usize = 0;

/// Standard size (width and height in points) for the VLC icon toolbar item.
pub const VLC_ICON_TOOLBAR_ITEM_SIZE: f64 = 18.0;

/// Maximum width (in points) for the section title toolbar label (`VLCUIUnits.libraryToolbarSectionTitleMaximumWidth`).
pub const LIBRARY_TOOLBAR_SECTION_TITLE_MAXIMUM_WIDTH: f64 = 240.0;

/// Leading spacing (in points) before the section title label (`VLCUIUnits.largeSpacing`).
pub const LARGE_SPACING: f64 = 16.0;

/// Controls fade animation duration in seconds (`VLCUIUnits.controlsFadeAnimationDuration`).
pub const CONTROLS_FADE_ANIMATION_DURATION: f64 = 0.4;

/// Notification name emitted when a renderer is added.
pub const VLC_RENDERER_ADDED_NOTIFICATION: &str = "VLCRendererAddedNotification";

/// Notification name emitted when a renderer is removed.
pub const VLC_RENDERER_REMOVED_NOTIFICATION: &str = "VLCRendererRemovedNotification";

/// Notification name emitted when a view's bounds change (`NSViewBoundsDidChangeNotification`).
pub const NS_VIEW_BOUNDS_DID_CHANGE_NOTIFICATION: &str = "NSViewBoundsDidChangeNotification";

/// Bitflags controlling which toolbar items are visible for a given library segment
/// (`VLCLibraryWindowToolbarDisplayFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcLibraryWindowToolbarDisplayFlags(pub u32);

impl VlcLibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    pub const fn from_bits_truncate(bits: u32) -> Self {
        let mask = Self::NAVIGATION_BUTTONS.0
            | Self::TOGGLE_VIEW_MODE_SEGMENT_BUTTON.0
            | Self::SORT_ORDER_BUTTON.0
            | Self::LIBRARY_SEARCH_BAR.0
            | Self::CLEAR_HISTORY_BUTTON.0
            | Self::BACK_BUTTON.0;
        Self(bits & mask)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }
}

impl BitOr for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VlcLibraryWindowToolbarDisplayFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for VlcLibraryWindowToolbarDisplayFlags {
    type Output = Self;
    fn not(self) -> Self::Output {
        Self::from_bits_truncate(!self.0)
    }
}

/// Library segment types mirroring `VLCLibrarySegmentType` from `VLCLibrarySegment.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinel = -1,
    #[default]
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

/// 2D point in AppKit coordinate space.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size in points.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle in AppKit coordinate space (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn min_x(self) -> f64 {
        self.x
    }

    pub const fn min_y(self) -> f64 {
        self.y
    }

    pub const fn max_y(self) -> f64 {
        self.y + self.height
    }
}

/// Edge insets (`NSEdgeInsets`).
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

/// Specialized kind of `NSView` node modeled for scroll and clip detection.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewKind {
    Generic,
    ClipView {
        content_insets: EdgeInsets,
    },
    ScrollView {
        content_view: Box<ViewNode>,
        document_view: Option<Box<ViewNode>>,
    },
    TextLabel {
        text: String,
        intrinsic_size: Size,
        semibold: bool,
        truncates_tail: bool,
        max_lines: usize,
    },
    ImageView {
        has_application_icon: bool,
    },
}

impl Default for ViewKind {
    fn default() -> Self {
        Self::Generic
    }
}

/// Pure-Rust representation of an `NSView` hierarchy node.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewNode {
    pub id: u64,
    pub window_id: Option<u64>,
    pub frame: Rect,
    pub bounds: Rect,
    pub is_flipped: bool,
    pub hidden: bool,
    pub alpha_value: f64,
    pub wants_layer: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub kind: ViewKind,
    pub subviews: Vec<ViewNode>,
}

impl ViewNode {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            alpha_value: 1.0,
            ..Self::default()
        }
    }

    pub fn contains_descendant(&self, target_id: u64) -> bool {
        if self.id == target_id {
            return true;
        }
        match &self.kind {
            ViewKind::ScrollView {
                content_view,
                document_view,
            } => {
                if content_view.contains_descendant(target_id) {
                    return true;
                }
                if let Some(doc) = document_view {
                    if doc.contains_descendant(target_id) {
                        return true;
                    }
                }
            }
            ViewKind::Generic
            | ViewKind::ClipView { .. }
            | ViewKind::TextLabel { .. }
            | ViewKind::ImageView { .. } => {}
        }
        self.subviews
            .iter()
            .any(|child| child.contains_descendant(target_id))
    }

    pub fn find_view(&self, target_id: u64) -> Option<&ViewNode> {
        if self.id == target_id {
            return Some(self);
        }
        match &self.kind {
            ViewKind::ScrollView {
                content_view,
                document_view,
            } => {
                if let Some(found) = content_view.find_view(target_id) {
                    return Some(found);
                }
                if let Some(doc) = document_view {
                    if let Some(found) = doc.find_view(target_id) {
                        return Some(found);
                    }
                }
            }
            ViewKind::Generic
            | ViewKind::ClipView { .. }
            | ViewKind::TextLabel { .. }
            | ViewKind::ImageView { .. } => {}
        }
        for child in &self.subviews {
            if let Some(found) = child.find_view(target_id) {
                return Some(found);
            }
        }
        None
    }
}

/// Converts a point in `chain[0]`'s `bounds` coordinate space through each
/// ancestor in `chain` up to window coordinates (where Y increases upwards,
/// i.e. `is_flipped == false`).
///
/// Mirrors `[view convertPoint:point toView:nil]`.
pub fn convert_point_to_window(chain: &[&ViewNode], point: Point) -> Point {
    let mut current = point;
    for (idx, view) in chain.iter().enumerate() {
        let parent_flipped = chain.get(idx + 1).is_some_and(|parent| parent.is_flipped);
        let scale_x = if view.bounds.width.abs() > f64::EPSILON {
            view.frame.width / view.bounds.width
        } else {
            1.0
        };
        let scale_y = if view.bounds.height.abs() > f64::EPSILON {
            view.frame.height / view.bounds.height
        } else {
            1.0
        };

        let dx = (current.x - view.bounds.x) * scale_x;
        let dy = (current.y - view.bounds.y) * scale_y;
        let next_x = view.frame.x + dx;
        let next_y = if view.is_flipped == parent_flipped {
            view.frame.y + dy
        } else {
            view.frame.y + (view.frame.height - dy)
        };
        current = Point::new(next_x, next_y);
    }
    current
}

/// Computes the top Y coordinate of `chain[0]` in window coordinates (`ViewTopInWindow`).
///
/// When `view.is_flipped` is true, the visual top in bounds is `NSMinY(bounds)`;
/// otherwise it is `NSMaxY(bounds)`.
pub fn view_top_in_window(chain: &[&ViewNode]) -> f64 {
    let Some(view) = chain.first() else {
        return 0.0;
    };
    let bounds = view.bounds;
    let top = if view.is_flipped {
        bounds.min_y()
    } else {
        bounds.max_y()
    };
    convert_point_to_window(chain, Point::new(bounds.min_x(), top)).y
}

fn is_content_scrolled_with_ancestors<'a>(
    view: &'a ViewNode,
    ancestors: &mut Vec<&'a ViewNode>,
) -> bool {
    if view.hidden {
        return false;
    }

    if let ViewKind::ScrollView {
        content_view,
        document_view,
    } = &view.kind
    {
        let Some(doc) = document_view else {
            return false;
        };
        if doc.hidden {
            return false;
        }

        let content_insets = match content_view.kind {
            ViewKind::ClipView { content_insets } => content_insets,
            _ => EdgeInsets::default(),
        };

        let mut doc_chain = Vec::with_capacity(3 + ancestors.len());
        doc_chain.push(doc.as_ref());
        doc_chain.push(content_view.as_ref());
        doc_chain.push(view);
        doc_chain.extend(ancestors.iter().rev().copied());

        let mut clip_chain = Vec::with_capacity(2 + ancestors.len());
        clip_chain.push(content_view.as_ref());
        clip_chain.push(view);
        clip_chain.extend(ancestors.iter().rev().copied());

        let document_top = view_top_in_window(&doc_chain);
        let resting_top = view_top_in_window(&clip_chain) - content_insets.top;
        return document_top > resting_top;
    }

    ancestors.push(view);
    for subview in &view.subviews {
        if is_content_scrolled_with_ancestors(subview, ancestors) {
            ancestors.pop();
            return true;
        }
    }
    ancestors.pop();
    false
}

/// Recursively determines whether any visible `NSScrollView` in `view`'s subtree
/// is scrolled past its resting top (`IsContentScrolled`).
pub fn is_content_scrolled(view: &ViewNode) -> bool {
    let mut ancestors = Vec::new();
    is_content_scrolled_with_ancestors(view, &mut ancestors)
}

/// Toolbar item visibility priority (`NSToolbarItemVisibilityPriority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ToolbarItemVisibilityPriority {
    Low,
    #[default]
    Standard,
    High,
    User,
}

/// Tracking separator configuration when an item is an `NSTrackingSeparatorToolbarItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackingSeparatorConfig {
    pub split_view_id: u64,
    pub divider_index: usize,
}

/// Pure-Rust representation of `NSToolbarItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarItem {
    pub identifier: String,
    pub label: String,
    pub palette_label: String,
    pub tool_tip: Option<String>,
    pub image_name: Option<String>,
    pub image_accessibility_description: Option<String>,
    pub bordered: bool,
    pub min_size: Option<Size>,
    pub max_size: Option<Size>,
    pub visibility_priority: ToolbarItemVisibilityPriority,
    pub target_action: Option<String>,
    pub view: Option<ViewNode>,
    pub tracking_separator: Option<TrackingSeparatorConfig>,
}

impl ToolbarItem {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            label: String::new(),
            palette_label: String::new(),
            tool_tip: None,
            image_name: None,
            image_accessibility_description: None,
            bordered: false,
            min_size: None,
            max_size: None,
            visibility_priority: ToolbarItemVisibilityPriority::Standard,
            target_action: None,
            view: None,
            tracking_separator: None,
        }
    }
}

/// Pure-Rust representation of `NSToolbar`.
#[derive(Debug, Clone, PartialEq)]
pub struct Toolbar {
    pub allows_user_customization: bool,
    pub items: Vec<ToolbarItem>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            allows_user_customization: true,
            items: Vec::new(),
        }
    }
}

impl Toolbar {
    pub fn index_of_identifier(&self, identifier: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.identifier == identifier)
    }

    pub fn contains_identifier(&self, identifier: &str) -> bool {
        self.index_of_identifier(identifier).is_some()
    }

    pub fn remove_item_at_index(&mut self, index: usize) -> Option<ToolbarItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }
}

/// Pure-Rust representation of `VLCLibraryPage`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPage {
    pub view: ViewNode,
    pub shows_page_title: bool,
}

impl VlcLibraryPage {
    pub fn new(view: ViewNode, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }
}

/// Alert style mirroring `NSAlertStyle`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AlertStyle {
    #[default]
    Warning,
    Informational,
    Critical,
}

/// Modal response mirroring `NSModalResponse`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModalResponse {
    FirstButtonReturn,
    SecondButtonReturn,
}

/// Button descriptor in a modal alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertButton {
    pub title: String,
    pub has_destructive_action: bool,
}

/// Recorded alert sheet request (`NSAlert`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertDialog {
    pub message_text: String,
    pub informative_text: String,
    pub alert_style: AlertStyle,
    pub buttons: Vec<AlertButton>,
}

/// Recorded fade animation for the section title view.
#[derive(Debug, Clone, PartialEq)]
pub struct SectionTitleAnimation {
    pub generation: usize,
    pub duration_sec: f64,
    pub target_alpha: f64,
    pub visible: bool,
    pub completed: bool,
}

/// State of the owning `VLCLibraryWindow` needed by the toolbar delegate.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub window_id: u64,
    pub main_split_view_id: u64,
    pub library_segment_type: VlcLibrarySegmentType,
    pub has_attached_sheet: bool,
    pub filter_string: String,
    pub active_alerts: Vec<AlertDialog>,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            window_id: 1,
            main_split_view_id: 100,
            library_segment_type: VlcLibrarySegmentType::Home,
            has_attached_sheet: false,
            filter_string: String::new(),
            active_alerts: Vec::new(),
        }
    }
}

impl LibraryWindowState {
    pub fn clear_filter_string(&mut self) {
        self.filter_string.clear();
    }
}

/// State of `VLCRendererMenuController` and `VLCMainMenu` renderer menu interaction.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RendererControllerState {
    pub discoveries_started: bool,
    pub renderer_items: Vec<String>,
    pub context_menu_popup_count: usize,
    pub last_popup_sender_id: Option<u64>,
}

/// Port of `VLCLibraryWindowToolbarDelegate` (`modules/gui/macosx/library/VLCLibraryWindowToolbarDelegate.m`).
#[derive(Debug, Clone)]
pub struct VlcLibraryWindowToolbarDelegate {
    pub library_window: LibraryWindowState,
    pub toolbar: Toolbar,

    pub tracking_separator_toolbar_item: Option<ToolbarItem>,

    pub vlc_icon_toolbar_item: ToolbarItem,
    pub toggle_nav_sidebar_toolbar_item: ToolbarItem,
    pub backwards_toolbar_item: ToolbarItem,
    pub forwards_toolbar_item: ToolbarItem,
    pub library_view_mode_toolbar_item: ToolbarItem,
    pub sort_order_toolbar_item: ToolbarItem,
    pub flexible_space_toolbar_item: ToolbarItem,
    pub library_search_toolbar_item: ToolbarItem,
    pub toggle_play_queue_toolbar_item: ToolbarItem,
    pub renderers_toolbar_item: ToolbarItem,

    pub renderer_controller: RendererControllerState,
    pub registered_notifications: Vec<String>,
    pub pending_section_title_visibility_dispatch: bool,
    pub last_animation: Option<SectionTitleAnimation>,

    clear_history_toolbar_item: Option<ToolbarItem>,
    section_title_toolbar_item: Option<ToolbarItem>,
    section_page: Option<VlcLibraryPage>,
    section_title: String,
    section_title_animation_generation: usize,
    section_title_visible: bool,
    next_view_id: u64,
}

impl Default for VlcLibraryWindowToolbarDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindowToolbarDelegate {
    /// Creates a delegate pre-populated with default nib toolbar items matching
    /// the XIB layout order (`vlcIcon | toggleNavSidebar | backwards | forwards |
    /// libraryViewMode | sortOrder | flexibleSpace | librarySearch | renderers | togglePlayQueue`).
    pub fn new() -> Self {
        let vlc_icon_toolbar_item = ToolbarItem::new("VLCLibraryWindowVlcIconToolbarItem");
        let toggle_nav_sidebar_toolbar_item =
            ToolbarItem::new("VLCLibraryWindowToggleNavSidebarToolbarItem");
        let backwards_toolbar_item = ToolbarItem::new("VLCLibraryWindowBackwardsToolbarItem");
        let forwards_toolbar_item = ToolbarItem::new("VLCLibraryWindowForwardsToolbarItem");
        let library_view_mode_toolbar_item =
            ToolbarItem::new("VLCLibraryWindowViewModeToolbarItem");
        let sort_order_toolbar_item = ToolbarItem::new("VLCLibraryWindowSortOrderToolbarItem");
        let flexible_space_toolbar_item =
            ToolbarItem::new(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER);
        let library_search_toolbar_item =
            ToolbarItem::new("VLCLibraryWindowSearchToolbarItem");
        let renderers_toolbar_item = ToolbarItem::new("VLCLibraryWindowRenderersToolbarItem");
        let toggle_play_queue_toolbar_item =
            ToolbarItem::new("VLCLibraryWindowTogglePlayQueueToolbarItem");

        let toolbar = Toolbar {
            allows_user_customization: true,
            items: vec![
                vlc_icon_toolbar_item.clone(),
                toggle_nav_sidebar_toolbar_item.clone(),
                backwards_toolbar_item.clone(),
                forwards_toolbar_item.clone(),
                library_view_mode_toolbar_item.clone(),
                sort_order_toolbar_item.clone(),
                flexible_space_toolbar_item.clone(),
                library_search_toolbar_item.clone(),
                renderers_toolbar_item.clone(),
                toggle_play_queue_toolbar_item.clone(),
            ],
        };

        Self {
            library_window: LibraryWindowState::default(),
            toolbar,
            tracking_separator_toolbar_item: None,
            vlc_icon_toolbar_item,
            toggle_nav_sidebar_toolbar_item,
            backwards_toolbar_item,
            forwards_toolbar_item,
            library_view_mode_toolbar_item,
            sort_order_toolbar_item,
            flexible_space_toolbar_item,
            library_search_toolbar_item,
            toggle_play_queue_toolbar_item,
            renderers_toolbar_item,
            renderer_controller: RendererControllerState::default(),
            registered_notifications: Vec::new(),
            pending_section_title_visibility_dispatch: false,
            last_animation: None,
            clear_history_toolbar_item: None,
            section_title_toolbar_item: None,
            section_page: None,
            section_title: String::new(),
            section_title_animation_generation: 0,
            section_title_visible: false,
            next_view_id: 1000,
        }
    }

    fn alloc_view_id(&mut self) -> u64 {
        let id = self.next_view_id;
        self.next_view_id = self.next_view_id.saturating_add(1);
        id
    }

    /// Ports `- (void)awakeFromNib`.
    ///
    /// Disables user customization, inserts the macOS 11+ tracking separator
    /// immediately after `toggleNavSidebarToolbarItem`, registers observers,
    /// configures default tooltips and icon sizing, hides `renderersToolbarItem`,
    /// and starts renderer discoveries.
    pub fn awake_from_nib(&mut self) -> VlcResult<()> {
        self.toolbar.allows_user_customization = false;

        let nav_sidebar_toggle_index = self
            .toolbar
            .index_of_identifier(&self.toggle_nav_sidebar_toolbar_item.identifier)
            .ok_or_else(|| {
                VlcError::NotFound(
                    "Could not find navigation sidebar toggle toolbar item!".to_owned(),
                )
            })?;

        let tracking_separator_index = nav_sidebar_toggle_index + 1;
        let tracking_item = self
            .toolbar_item_for_identifier(
                VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER,
                true,
            )
            .ok_or_else(|| {
                VlcError::Generic("Failed to create tracking separator toolbar item".to_owned())
            })?;

        self.toolbar
            .items
            .insert(tracking_separator_index, tracking_item.clone());
        self.tracking_separator_toolbar_item = Some(tracking_item);

        for notification in [
            VLC_RENDERER_ADDED_NOTIFICATION,
            VLC_RENDERER_REMOVED_NOTIFICATION,
            NS_VIEW_BOUNDS_DID_CHANGE_NOTIFICATION,
        ] {
            if !self
                .registered_notifications
                .iter()
                .any(|existing| existing == notification)
            {
                self.registered_notifications
                    .push(notification.to_owned());
            }
        }

        self.set_item_tool_tip(
            &self.library_view_mode_toolbar_item.identifier.clone(),
            "Grid View or List View",
        );
        self.set_item_tool_tip(
            &self.sort_order_toolbar_item.identifier.clone(),
            "Select Sorting Mode",
        );
        self.set_item_tool_tip(
            &self.toggle_play_queue_toolbar_item.identifier.clone(),
            "Toggle Play Queue",
        );

        let icon_size = Size::new(VLC_ICON_TOOLBAR_ITEM_SIZE, VLC_ICON_TOOLBAR_ITEM_SIZE);
        self.vlc_icon_toolbar_item.min_size = Some(icon_size);
        self.vlc_icon_toolbar_item.max_size = Some(icon_size);
        let mut icon_view = ViewNode::new(self.alloc_view_id());
        icon_view.kind = ViewKind::ImageView {
            has_application_icon: true,
        };
        self.vlc_icon_toolbar_item.view = Some(icon_view);
        self.sync_toolbar_item_snapshot(&self.vlc_icon_toolbar_item.clone());

        let renderers_id = self.renderers_toolbar_item.identifier.clone();
        self.hide_toolbar_item_by_identifier(&renderers_id);
        self.renderer_controller.discoveries_started = true;

        Ok(())
    }

    fn set_item_tool_tip(&mut self, identifier: &str, tool_tip: &str) {
        let tip = Some(tool_tip.to_owned());
        if self.library_view_mode_toolbar_item.identifier == identifier {
            self.library_view_mode_toolbar_item.tool_tip = tip.clone();
        } else if self.sort_order_toolbar_item.identifier == identifier {
            self.sort_order_toolbar_item.tool_tip = tip.clone();
        } else if self.toggle_play_queue_toolbar_item.identifier == identifier {
            self.toggle_play_queue_toolbar_item.tool_tip = tip.clone();
        }
        if let Some(item) = self
            .toolbar
            .items
            .iter_mut()
            .find(|item| item.identifier == identifier)
        {
            item.tool_tip = tip;
        }
    }

    fn sync_toolbar_item_snapshot(&mut self, updated: &ToolbarItem) {
        if let Some(slot) = self
            .toolbar
            .items
            .iter_mut()
            .find(|item| item.identifier == updated.identifier)
        {
            *slot = updated.clone();
        }
    }

    /// Ports `- (NSToolbarItem *)toolbar:itemForItemIdentifier:willBeInsertedIntoToolbar:`.
    pub fn toolbar_item_for_identifier(
        &mut self,
        item_identifier: &str,
        _will_be_inserted_into_toolbar: bool,
    ) -> Option<ToolbarItem> {
        if item_identifier == VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER {
            return Some(self.clear_history_toolbar_item());
        }
        if item_identifier == VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER {
            return self.section_title_toolbar_item.clone();
        }
        if item_identifier == VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER {
            let mut item = ToolbarItem::new(item_identifier);
            item.tracking_separator = Some(TrackingSeparatorConfig {
                split_view_id: self.library_window.main_split_view_id,
                divider_index: VLC_NAVIGATION_SIDEBAR_DIVIDER_INDEX,
            });
            return Some(item);
        }
        None
    }

    fn resolve_toolbar_item(&mut self, item_identifier: &str) -> Option<ToolbarItem> {
        if let Some(item) = self.toolbar_item_for_identifier(item_identifier, true) {
            return Some(item);
        }
        let known = [
            &self.vlc_icon_toolbar_item,
            &self.toggle_nav_sidebar_toolbar_item,
            &self.backwards_toolbar_item,
            &self.forwards_toolbar_item,
            &self.library_view_mode_toolbar_item,
            &self.sort_order_toolbar_item,
            &self.flexible_space_toolbar_item,
            &self.library_search_toolbar_item,
            &self.toggle_play_queue_toolbar_item,
            &self.renderers_toolbar_item,
        ];
        known
            .into_iter()
            .find(|item| item.identifier == item_identifier)
            .cloned()
    }

    /// Ports `- (void)updateSectionTitle:(NSString *)title page:(nullable VLCLibraryPage *)page`.
    pub fn update_section_title(&mut self, title: &str, page: Option<VlcLibraryPage>) {
        let same_view = match (&page, &self.section_page) {
            (Some(new_page), Some(old_page)) => new_page.view.id == old_page.view.id,
            (None, None) => true,
            _ => false,
        };
        if !same_view {
            self.hide_section_title_immediately();
        }

        self.section_title = title.to_owned();
        let has_page = page.is_some();
        self.section_page = page;
        self.update_section_title_visibility();

        if has_page {
            // Some sections select their visible scroll view after installing the page.
            self.pending_section_title_visibility_dispatch = true;
        }
    }

    /// Executes the deferred main-queue visibility refresh scheduled by `update_section_title`.
    pub fn flush_pending_section_title_dispatch(&mut self) {
        if self.pending_section_title_visibility_dispatch {
            self.pending_section_title_visibility_dispatch = false;
            self.update_section_title_visibility();
        }
    }

    /// Ports `- (void)scrollBoundsChanged:(NSNotification *)notification`.
    pub fn scroll_bounds_changed(&mut self, view: &ViewNode) {
        let is_clip_view = matches!(view.kind, ViewKind::ClipView { .. });
        if !is_clip_view {
            return;
        }
        let is_descendant = self
            .section_page
            .as_ref()
            .is_some_and(|page| page.view.contains_descendant(view.id));
        if is_descendant {
            self.update_section_title_visibility();
        }
    }

    /// Updates the stored `VLCLibraryPage` (e.g. when scroll position changes) and triggers
    /// `scroll_bounds_changed` for the matching clip view id.
    pub fn update_page_and_notify_scroll(&mut self, page: VlcLibraryPage, clip_view_id: u64) {
        self.section_page = Some(page);
        if let Some(clip) = self
            .section_page
            .as_ref()
            .and_then(|p| p.view.find_view(clip_view_id))
            .cloned()
        {
            self.scroll_bounds_changed(&clip);
        }
    }

    /// Ports `- (void)hideSectionTitleImmediately`.
    pub fn hide_section_title_immediately(&mut self) {
        self.section_title_visible = false;
        self.section_title_animation_generation += 1;
        if let Some(item) = &self.section_title_toolbar_item {
            let id = item.identifier.clone();
            self.hide_toolbar_item_by_identifier(&id);
        }
    }

    /// Ports `- (void)setSectionTitleVisible:(BOOL)visible`.
    pub fn set_section_title_visible(&mut self, visible: bool) {
        if self.section_title_visible == visible {
            return;
        }

        self.section_title_visible = visible;
        self.section_title_animation_generation += 1;
        let generation = self.section_title_animation_generation;
        let target_alpha = if visible { 1.0 } else { 0.0 };

        if let Some(item) = self.section_title_toolbar_item.as_mut() {
            if let Some(view) = item.view.as_mut() {
                view.alpha_value = target_alpha;
            }
            let updated = item.clone();
            self.sync_toolbar_item_snapshot(&updated);
        }

        self.last_animation = Some(SectionTitleAnimation {
            generation,
            duration_sec: CONTROLS_FADE_ANIMATION_DURATION,
            target_alpha,
            visible,
            completed: false,
        });
    }

    /// Runs the completion handler for a section-title fade animation of `generation`.
    /// Mirrors AppKit's `completionHandler` guarding against stale generations:
    /// `if (!visible && generation == self->_sectionTitleAnimationGeneration) { [self hideToolbarItem:item]; }`
    pub fn complete_section_title_animation(&mut self, generation: usize) {
        if let Some(anim) = self.last_animation.as_mut() {
            if anim.generation == generation {
                anim.completed = true;
                if !anim.visible && generation == self.section_title_animation_generation {
                    if let Some(item) = &self.section_title_toolbar_item {
                        let id = item.identifier.clone();
                        self.hide_toolbar_item_by_identifier(&id);
                    }
                }
            }
        }
    }

    /// Returns whether the section title is currently marked visible.
    pub fn is_section_title_visible(&self) -> bool {
        self.section_title_visible
    }

    /// Returns the current section title animation generation counter.
    pub fn section_title_animation_generation(&self) -> usize {
        self.section_title_animation_generation
    }

    /// Returns the current section title toolbar item, if built.
    pub fn section_title_toolbar_item(&self) -> Option<&ToolbarItem> {
        self.section_title_toolbar_item.as_ref()
    }

    /// Ports `- (void)updateSectionTitleVisibility`.
    pub fn update_section_title_visibility(&mut self) {
        let Some(page) = self.section_page.as_ref() else {
            self.hide_section_title_immediately();
            return;
        };

        let content_view = &page.view;
        if content_view.window_id != Some(self.library_window.window_id)
            || self.section_title.is_empty()
        {
            self.hide_section_title_immediately();
            return;
        }

        if page.shows_page_title && !is_content_scrolled(content_view) {
            self.set_section_title_visible(false);
            return;
        }

        let needs_rebuild = self
            .section_title_toolbar_item
            .as_ref()
            .is_none_or(|item| item.label != self.section_title);

        if needs_rebuild {
            // AppKit caches the custom view's width when it inserts a toolbar item.
            self.hide_section_title_immediately();

            let title = self.section_title.clone();
            // Approximate intrinsic width deterministically (~8pt per char, clamped to max width)
            // when no platform font metrics engine is active.
            let intrinsic_width = (title.chars().count() as f64) * 8.0;
            let intrinsic_height = 17.0;
            let clamped_width = intrinsic_width.min(LIBRARY_TOOLBAR_SECTION_TITLE_MAXIMUM_WIDTH);

            let mut label = ViewNode::new(self.alloc_view_id());
            label.translates_autoresizing_mask_into_constraints = false;
            label.kind = ViewKind::TextLabel {
                text: title.clone(),
                intrinsic_size: Size::new(intrinsic_width, intrinsic_height),
                semibold: true,
                truncates_tail: true,
                max_lines: 1,
            };

            let mut title_view = ViewNode::new(self.alloc_view_id());
            title_view.frame = Rect::new(0.0, 0.0, clamped_width + LARGE_SPACING, intrinsic_height);
            title_view.translates_autoresizing_mask_into_constraints = false;
            title_view.wants_layer = true;
            title_view.subviews.push(label);

            let mut item =
                ToolbarItem::new(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER);
            item.visibility_priority = ToolbarItemVisibilityPriority::Low;
            item.label = title.clone();
            item.view = Some(title_view);
            item.bordered = false;
            item.tool_tip = Some(title);

            self.section_title_toolbar_item = Some(item);
        }

        if !self
            .toolbar
            .contains_identifier(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER)
        {
            let Some(flex_index) = self
                .toolbar
                .index_of_identifier(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER)
            else {
                return;
            };

            if let Some(item) = self.section_title_toolbar_item.as_mut() {
                if let Some(view) = item.view.as_mut() {
                    view.alpha_value = 0.0;
                }
                self.toolbar.items.insert(flex_index, item.clone());
            }
        }

        self.set_section_title_visible(true);
    }

    /// Ports `- (NSToolbarItem *)clearHistoryToolbarItem`.
    pub fn clear_history_toolbar_item(&mut self) -> ToolbarItem {
        if let Some(existing) = &self.clear_history_toolbar_item {
            return existing.clone();
        }

        let label = "Clear History";
        let mut item = ToolbarItem::new(VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER);
        item.label = label.to_owned();
        item.palette_label = label.to_owned();
        item.image_name = Some("trash".to_owned());
        item.image_accessibility_description = Some(label.to_owned());
        item.bordered = true;
        item.target_action = Some("clearHistory:".to_owned());
        item.tool_tip = Some("Clear playback history".to_owned());

        self.clear_history_toolbar_item = Some(item.clone());
        item
    }

    /// Prepares the confirmation alert for `- (void)clearHistory:(id)sender` if the window
    /// is on `VLCLibraryHistorySegmentType` and has no attached sheet.
    pub fn begin_clear_history(&mut self) -> Option<AlertDialog> {
        if self.library_window.library_segment_type != VlcLibrarySegmentType::History
            || self.library_window.has_attached_sheet
        {
            return None;
        }

        let alert = AlertDialog {
            message_text: "Clear playback history?".to_owned(),
            informative_text:
                "This will clear all playback history and reset saved playback positions."
                    .to_owned(),
            alert_style: AlertStyle::Warning,
            buttons: vec![
                AlertButton {
                    title: "Cancel".to_owned(),
                    has_destructive_action: false,
                },
                AlertButton {
                    title: "Clear".to_owned(),
                    has_destructive_action: true,
                },
            ],
        };
        self.library_window.has_attached_sheet = true;
        self.library_window.active_alerts.push(alert.clone());
        Some(alert)
    }

    /// Completes the `- (void)clearHistory:(id)sender` modal sheet with `response` and
    /// invokes the supplied `clear_fn` mirroring `[VLCMain.sharedInstance.libraryController clearHistory]`.
    pub fn finish_clear_history<F>(
        &mut self,
        response: ModalResponse,
        clear_fn: F,
    ) -> Option<AlertDialog>
    where
        F: FnOnce() -> VlcResult<()>,
    {
        self.library_window.has_attached_sheet = false;
        if response != ModalResponse::SecondButtonReturn {
            return None;
        }

        if clear_fn().is_err() {
            let error_alert = AlertDialog {
                message_text: "Could not clear playback history".to_owned(),
                informative_text: String::new(),
                alert_style: AlertStyle::Warning,
                buttons: vec![AlertButton {
                    title: "OK".to_owned(),
                    has_destructive_action: false,
                }],
            };
            self.library_window.has_attached_sheet = true;
            self.library_window.active_alerts.push(error_alert.clone());
            return Some(error_alert);
        }

        None
    }

    /// Ports `- (IBAction)rendererControlAction:(id)sender`.
    pub fn renderer_control_action(&mut self, sender_id: u64) {
        self.renderer_controller.context_menu_popup_count += 1;
        self.renderer_controller.last_popup_sender_id = Some(sender_id);
    }

    /// Ports `- (void)renderersChanged:(NSNotification *)notification`.
    pub fn renderers_changed(&mut self) {
        let renderer_count = self.renderer_controller.renderer_items.len();
        let renderers_id = self.renderers_toolbar_item.identifier.clone();
        let renderer_toolbar_item_visible = self.toolbar.contains_identifier(&renderers_id);

        if renderer_count > 0 && !renderer_toolbar_item_visible {
            let mut anchor_ids = vec![
                self.sort_order_toolbar_item.identifier.clone(),
                self.library_view_mode_toolbar_item.identifier.clone(),
                self.forwards_toolbar_item.identifier.clone(),
                self.backwards_toolbar_item.identifier.clone(),
            ];
            if let Some(tracking) = &self.tracking_separator_toolbar_item {
                anchor_ids.push(tracking.identifier.clone());
            }
            anchor_ids.push(self.toggle_nav_sidebar_toolbar_item.identifier.clone());
            anchor_ids.push(self.vlc_icon_toolbar_item.identifier.clone());

            self.insert_toolbar_item_in_front_of_identifiers(&renderers_id, &anchor_ids);
        } else if renderer_count == 0 && renderer_toolbar_item_visible {
            self.hide_toolbar_item_by_identifier(&renderers_id);
        }
    }

    /// Ports `- (void)hideToolbarItem:(NSToolbarItem *)toolbarItem`.
    pub fn hide_toolbar_item(&mut self, toolbar_item: &ToolbarItem) {
        self.hide_toolbar_item_by_identifier(&toolbar_item.identifier);
    }

    fn hide_toolbar_item_by_identifier(&mut self, identifier: &str) {
        if let Some(index) = self.toolbar.index_of_identifier(identifier) {
            self.toolbar.remove_item_at_index(index);
        }
    }

    /// Ports `- (void)insertToolbarItem:(NSToolbarItem *)toolbarItem inFrontOf:(NSArray<NSToolbarItem *> *)items`.
    ///
    /// Attempts to insert `toolbar_item` ahead of a group of possible toolbar items
    /// ordered from trailing edge to leading edge, placing it as close to the trailing
    /// edge as possible (or at index `0` if none of `items` are present).
    /// Returns `Err` if `toolbar_item.identifier` is empty.
    pub fn insert_toolbar_item(
        &mut self,
        toolbar_item: &ToolbarItem,
        items: &[&ToolbarItem],
    ) -> VlcResult<()> {
        if toolbar_item.identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "toolbarItem.itemIdentifier must be non-empty".to_owned(),
            ));
        }

        let anchor_ids: Vec<String> = items.iter().map(|item| item.identifier.clone()).collect();
        self.insert_toolbar_item_in_front_of_identifiers(&toolbar_item.identifier, &anchor_ids);
        Ok(())
    }

    fn insert_toolbar_item_in_front_of_identifiers(
        &mut self,
        toolbar_item_identifier: &str,
        anchor_identifiers: &[String],
    ) {
        if toolbar_item_identifier.is_empty() {
            return;
        }

        // Match identifiers because AppKit can copy standard items from their nib templates.
        let mut item_index_map: HashMap<String, usize> =
            HashMap::with_capacity(self.toolbar.items.len());
        for (i, item) in self.toolbar.items.iter().enumerate() {
            item_index_map.insert(item.identifier.clone(), i);
        }

        if item_index_map.contains_key(toolbar_item_identifier) {
            return;
        }

        let Some(item_to_insert) = self.resolve_toolbar_item(toolbar_item_identifier) else {
            return;
        };

        for anchor_id in anchor_identifiers {
            if let Some(&item_index) = item_index_map.get(anchor_id) {
                self.toolbar.items.insert(item_index + 1, item_to_insert);
                return;
            }
        }

        self.toolbar.items.insert(0, item_to_insert);
    }

    /// Ports `- (void)setBackwardsToolbarItemVisible:(BOOL)backwardsVisible forwardsVisible:(BOOL)forwardsVisible`.
    pub fn set_backwards_toolbar_item_visible(
        &mut self,
        backwards_visible: bool,
        forwards_visible: bool,
    ) {
        let forwards_id = self.forwards_toolbar_item.identifier.clone();
        let backwards_id = self.backwards_toolbar_item.identifier.clone();

        if !forwards_visible {
            self.hide_toolbar_item_by_identifier(&forwards_id);
        }
        if !backwards_visible {
            self.hide_toolbar_item_by_identifier(&backwards_id);
            return;
        }

        let mut backwards_anchors = Vec::new();
        if let Some(tracking) = &self.tracking_separator_toolbar_item {
            backwards_anchors.push(tracking.identifier.clone());
        }
        backwards_anchors.push(self.toggle_nav_sidebar_toolbar_item.identifier.clone());
        backwards_anchors.push(self.vlc_icon_toolbar_item.identifier.clone());

        self.insert_toolbar_item_in_front_of_identifiers(&backwards_id, &backwards_anchors);

        if !forwards_visible {
            return;
        }

        let mut forwards_anchors = vec![backwards_id];
        forwards_anchors.extend(backwards_anchors);
        self.insert_toolbar_item_in_front_of_identifiers(&forwards_id, &forwards_anchors);
    }

    /// Ports `- (void)setSortOrderToolbarItemVisible:(BOOL)visible`.
    pub fn set_sort_order_toolbar_item_visible(&mut self, visible: bool) {
        let sort_id = self.sort_order_toolbar_item.identifier.clone();
        if !visible {
            self.hide_toolbar_item_by_identifier(&sort_id);
            return;
        }

        let mut anchors = vec![
            self.library_view_mode_toolbar_item.identifier.clone(),
            self.forwards_toolbar_item.identifier.clone(),
            self.backwards_toolbar_item.identifier.clone(),
        ];
        if let Some(tracking) = &self.tracking_separator_toolbar_item {
            anchors.push(tracking.identifier.clone());
        }
        anchors.push(self.toggle_nav_sidebar_toolbar_item.identifier.clone());
        anchors.push(self.vlc_icon_toolbar_item.identifier.clone());

        self.insert_toolbar_item_in_front_of_identifiers(&sort_id, &anchors);
    }

    /// Ports `- (void)setLibrarySearchToolbarItemVisible:(BOOL)visible`.
    pub fn set_library_search_toolbar_item_visible(&mut self, visible: bool) {
        let search_id = self.library_search_toolbar_item.identifier.clone();
        if !visible {
            self.hide_toolbar_item_by_identifier(&search_id);
            self.library_window.clear_filter_string();
            return;
        }

        // Display as far to the right as possible, but not in front of the multifunc bar toggle button.
        let mut current_identifiers: Vec<String> = self
            .toolbar
            .items
            .iter()
            .map(|item| item.identifier.clone())
            .collect();
        if current_identifiers.last() == Some(&self.toggle_play_queue_toolbar_item.identifier) {
            current_identifiers.pop();
        }
        current_identifiers.reverse();

        self.insert_toolbar_item_in_front_of_identifiers(&search_id, &current_identifiers);
    }

    /// Ports `- (void)setViewModeToolbarItemVisible:(BOOL)visible`.
    pub fn set_view_mode_toolbar_item_visible(&mut self, visible: bool) {
        let view_mode_id = self.library_view_mode_toolbar_item.identifier.clone();
        if !visible {
            self.hide_toolbar_item_by_identifier(&view_mode_id);
            return;
        }

        let mut anchors = vec![
            self.forwards_toolbar_item.identifier.clone(),
            self.backwards_toolbar_item.identifier.clone(),
        ];
        if let Some(tracking) = &self.tracking_separator_toolbar_item {
            anchors.push(tracking.identifier.clone());
        }
        anchors.push(self.toggle_nav_sidebar_toolbar_item.identifier.clone());
        anchors.push(self.vlc_icon_toolbar_item.identifier.clone());

        self.insert_toolbar_item_in_front_of_identifiers(&view_mode_id, &anchors);
    }

    /// Ports `- (void)setClearHistoryToolbarItemVisible:(BOOL)visible`.
    pub fn set_clear_history_toolbar_item_visible(&mut self, visible: bool) {
        let item = self.clear_history_toolbar_item();
        if !visible {
            self.hide_toolbar_item(&item);
            return;
        }

        let anchors = vec![self.flexible_space_toolbar_item.identifier.clone()];
        self.insert_toolbar_item_in_front_of_identifiers(&item.identifier, &anchors);
    }

    /// Ports `- (void)applyVisiblityFlags:(VLCLibraryWindowToolbarDisplayFlags)flags`.
    pub fn apply_visibility_flags(&mut self, flags: VlcLibraryWindowToolbarDisplayFlags) {
        let forwards_visible =
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS);
        let backwards_visible =
            forwards_visible || flags.contains(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON);

        self.set_backwards_toolbar_item_visible(backwards_visible, forwards_visible);
        self.set_sort_order_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON),
        );
        self.set_library_search_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
        );
        self.set_view_mode_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON),
        );
        self.set_clear_history_toolbar_item_visible(
            flags.contains(VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_scroll_page(
        window_id: u64,
        shows_page_title: bool,
        scroll_y: f64,
        top_inset: f64,
        doc_hidden: bool,
    ) -> VlcLibraryPage {
        let doc = ViewNode {
            id: 203,
            window_id: Some(window_id),
            frame: Rect::new(0.0, 0.0, 400.0, 1000.0),
            bounds: Rect::new(0.0, 0.0, 400.0, 1000.0),
            is_flipped: true,
            hidden: doc_hidden,
            alpha_value: 1.0,
            ..ViewNode::default()
        };

        let clip = ViewNode {
            id: 202,
            window_id: Some(window_id),
            frame: Rect::new(0.0, 0.0, 400.0, 300.0),
            bounds: Rect::new(0.0, scroll_y, 400.0, 300.0),
            is_flipped: true,
            hidden: false,
            alpha_value: 1.0,
            kind: ViewKind::ClipView {
                content_insets: EdgeInsets::new(top_inset, 0.0, 0.0, 0.0),
            },
            ..ViewNode::default()
        };

        let scroll = ViewNode {
            id: 201,
            window_id: Some(window_id),
            frame: Rect::new(0.0, 0.0, 400.0, 300.0),
            bounds: Rect::new(0.0, 0.0, 400.0, 300.0),
            is_flipped: false,
            hidden: false,
            alpha_value: 1.0,
            kind: ViewKind::ScrollView {
                content_view: Box::new(clip),
                document_view: Some(Box::new(doc)),
            },
            ..ViewNode::default()
        };

        let root = ViewNode {
            id: 200,
            window_id: Some(window_id),
            frame: Rect::new(0.0, 0.0, 400.0, 300.0),
            bounds: Rect::new(0.0, 0.0, 400.0, 300.0),
            is_flipped: false,
            hidden: false,
            alpha_value: 1.0,
            subviews: vec![scroll],
            ..ViewNode::default()
        };

        VlcLibraryPage::new(root, shows_page_title)
    }

    #[test]
    fn awake_from_nib_configures_toolbar_and_tracking_separator() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        delegate.awake_from_nib().expect("awake_from_nib succeeds");

        assert!(!delegate.toolbar.allows_user_customization);
        assert!(delegate.renderer_controller.discoveries_started);
        assert!(!delegate
            .toolbar
            .contains_identifier(&delegate.renderers_toolbar_item.identifier));

        let nav_idx = delegate
            .toolbar
            .index_of_identifier(&delegate.toggle_nav_sidebar_toolbar_item.identifier)
            .unwrap();
        let sep_idx = delegate
            .toolbar
            .index_of_identifier(VLC_LIBRARY_WINDOW_TRACKING_SEPARATOR_TOOLBAR_ITEM_IDENTIFIER)
            .unwrap();
        assert_eq!(sep_idx, nav_idx + 1);
        assert_eq!(
            delegate.vlc_icon_toolbar_item.min_size,
            Some(Size::new(18.0, 18.0))
        );
        assert_eq!(
            delegate.library_view_mode_toolbar_item.tool_tip.as_deref(),
            Some("Grid View or List View")
        );
    }

    #[test]
    fn visibility_flags_and_insert_in_front_of_ordering() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        delegate.awake_from_nib().unwrap();
        delegate.library_window.filter_string = "bach".to_owned();

        // Hide everything first, then selectively enable BackButton + ClearHistory
        delegate.apply_visibility_flags(VlcLibraryWindowToolbarDisplayFlags::NONE);
        assert!(delegate.library_window.filter_string.is_empty());
        assert!(!delegate
            .toolbar
            .contains_identifier(&delegate.backwards_toolbar_item.identifier));
        assert!(!delegate
            .toolbar
            .contains_identifier(&delegate.forwards_toolbar_item.identifier));
        assert!(!delegate
            .toolbar
            .contains_identifier(VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER));

        let flags = VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON
            | VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR;
        delegate.apply_visibility_flags(flags);

        assert!(delegate
            .toolbar
            .contains_identifier(&delegate.backwards_toolbar_item.identifier));
        assert!(!delegate
            .toolbar
            .contains_identifier(&delegate.forwards_toolbar_item.identifier));

        let flex_idx = delegate
            .toolbar
            .index_of_identifier(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER)
            .unwrap();
        let clear_idx = delegate
            .toolbar
            .index_of_identifier(VLC_LIBRARY_WINDOW_CLEAR_HISTORY_TOOLBAR_ITEM_IDENTIFIER)
            .unwrap();
        let search_idx = delegate
            .toolbar
            .index_of_identifier(&delegate.library_search_toolbar_item.identifier)
            .unwrap();
        let queue_idx = delegate
            .toolbar
            .index_of_identifier(&delegate.toggle_play_queue_toolbar_item.identifier)
            .unwrap();

        assert_eq!(clear_idx, flex_idx + 1);
        assert!(search_idx < queue_idx);
    }

    #[test]
    fn is_content_scrolled_respects_content_insets_and_hidden_views() {
        // Resting at top with 52pt top inset => scroll_y = -52.0 is NOT scrolled.
        let resting = make_scroll_page(1, true, -52.0, 52.0, false);
        assert!(!is_content_scrolled(&resting.view));

        // Scrolled down by 10pt past resting top => IS scrolled.
        let scrolled = make_scroll_page(1, true, -42.0, 52.0, false);
        assert!(is_content_scrolled(&scrolled.view));

        // Hidden document view never counts as scrolled.
        let hidden_doc = make_scroll_page(1, true, 0.0, 52.0, true);
        assert!(!is_content_scrolled(&hidden_doc.view));
    }

    #[test]
    fn section_title_visibility_and_stale_animation_generation() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        delegate.awake_from_nib().unwrap();
        let window_id = delegate.library_window.window_id;

        // Resting page with shows_page_title=true keeps section title hidden.
        let resting_page = make_scroll_page(window_id, true, -40.0, 40.0, false);
        delegate.update_section_title("Music", Some(resting_page));
        assert!(!delegate.is_section_title_visible());

        // Scrolled down reveals the section title before the flexible space.
        let scrolled_page = make_scroll_page(window_id, true, 10.0, 40.0, false);
        delegate.update_page_and_notify_scroll(scrolled_page, 202);
        assert!(delegate.is_section_title_visible());
        let title_idx = delegate
            .toolbar
            .index_of_identifier(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER)
            .unwrap();
        let flex_idx = delegate
            .toolbar
            .index_of_identifier(NS_TOOLBAR_FLEXIBLE_SPACE_ITEM_IDENTIFIER)
            .unwrap();
        assert_eq!(title_idx + 1, flex_idx);

        // Start hiding (generation g_hide), then immediately show again (g_show) before completion.
        delegate.set_section_title_visible(false);
        let hide_gen = delegate.section_title_animation_generation();
        delegate.set_section_title_visible(true);
        let show_gen = delegate.section_title_animation_generation();
        assert!(show_gen > hide_gen);

        // Completing the stale hide generation must NOT remove the item.
        delegate.complete_section_title_animation(hide_gen);
        assert!(delegate
            .toolbar
            .contains_identifier(VLC_LIBRARY_WINDOW_SECTION_TITLE_TOOLBAR_ITEM_IDENTIFIER));
    }

    #[test]
    fn clear_history_and_renderers_changed_state_transitions() {
        let mut delegate = VlcLibraryWindowToolbarDelegate::new();
        delegate.awake_from_nib().unwrap();

        // Guard rejects clearHistory when not on History segment.
        assert!(delegate.begin_clear_history().is_none());

        delegate.library_window.library_segment_type = VlcLibrarySegmentType::History;
        let confirm = delegate
            .begin_clear_history()
            .expect("confirmation alert on History segment");
        assert_eq!(confirm.buttons.len(), 2);
        assert!(confirm.buttons[1].has_destructive_action);

        // Confirming Clear with a failing controller produces error alert.
        let err_alert = delegate
            .finish_clear_history(ModalResponse::SecondButtonReturn, || {
                Err(VlcError::Generic("db locked".to_owned()))
            })
            .expect("error alert on failure");
        assert_eq!(err_alert.message_text, "Could not clear playback history");

        // Adding a renderer shows the renderers item; clearing removes it.
        delegate
            .renderer_controller
            .renderer_items
            .push("Living Room TV".to_owned());
        delegate.renderers_changed();
        assert!(delegate
            .toolbar
            .contains_identifier(&delegate.renderers_toolbar_item.identifier));

        delegate.renderer_controller.renderer_items.clear();
        delegate.renderers_changed();
        assert!(!delegate
            .toolbar
            .contains_identifier(&delegate.renderers_toolbar_item.identifier));
    }
}
