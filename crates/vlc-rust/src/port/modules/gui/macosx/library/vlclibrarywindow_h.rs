//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryWindow.h`.
//!
//! Upstream source: `modules/gui/macosx/library/VLCLibraryWindow.h`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!          compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::fmt;

use crate::prelude::*;

/// Minimum width of `VLCLibraryWindow` in points (`VLCLibraryWindowMinimalWidth`).
pub const VLC_LIBRARY_WINDOW_MINIMAL_WIDTH: f64 = 604.0;

/// Minimum height of `VLCLibraryWindow` in points (`VLCLibraryWindowMinimalHeight`).
pub const VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT: f64 = 307.0;

/// Cocoa interface restoration identifier (`VLCLibraryWindowIdentifier`).
pub const VLC_LIBRARY_WINDOW_IDENTIFIER: &str = "VLCLibraryWindow";

/// Default browse segment identifier (`VLCLibraryBrowseSegmentType`).
pub const VLC_LIBRARY_BROWSE_SEGMENT_TYPE: isize = 16;

/// Toolbar display flag indicating the back button is visible.
pub const VLC_LIBRARY_WINDOW_TOOLBAR_DISPLAY_FLAG_BACK_BUTTON: u64 = 1 << 0;

/// View mode segments selectable in `VLCLibraryWindow` (`VLCLibraryViewModeSegment`).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum VlcLibraryViewModeSegment {
    /// Lower sentinel (`VLCLibrarySmallestSentinelViewModeSegment = -1`).
    SmallestSentinel = -1,
    /// Grid collection view (`VLCLibraryGridViewModeSegment = 0`).
    #[default]
    Grid = 0,
    /// List table view (`VLCLibraryListViewModeSegment = 1`).
    List = 1,
    /// Upper sentinel (`VLCLibraryLargestSentinelViewModeSegment = 2`).
    LargestSentinel = 2,
}

impl VlcLibraryViewModeSegment {
    /// Converts a raw `NSInteger` segment index into `VlcLibraryViewModeSegment`.
    pub const fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::SmallestSentinel),
            0 => Some(Self::Grid),
            1 => Some(Self::List),
            2 => Some(Self::LargestSentinel),
            _ => None,
        }
    }

    /// Returns the underlying `NSInteger` value.
    pub const fn to_raw(self) -> isize {
        self as isize
    }

    /// Returns `true` if the segment is a selectable presentation mode (`Grid` or `List`).
    pub const fn is_valid_mode(self) -> bool {
        matches!(self, Self::Grid | Self::List)
    }

    /// Toggles between `Grid` and `List`, defaulting sentinels to `Grid`.
    pub const fn toggled(self) -> Self {
        match self {
            Self::Grid => Self::List,
            Self::List => Self::Grid,
            Self::SmallestSentinel | Self::LargestSentinel => Self::Grid,
        }
    }
}

impl TryFrom<isize> for VlcLibraryViewModeSegment {
    type Error = VlcError;

    fn try_from(value: isize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid VLCLibraryViewModeSegment value: {value}"))
        })
    }
}

impl From<VlcLibraryViewModeSegment> for isize {
    fn from(segment: VlcLibraryViewModeSegment) -> Self {
        segment.to_raw()
    }
}

/// 2D size in Cocoa points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcWindowSize {
    pub width: f64,
    pub height: f64,
}

impl VlcWindowSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Clamps this size to at least `min_size` component-wise.
    pub fn clamp_min(self, min_size: Self) -> Self {
        Self {
            width: if self.width.is_finite() {
                self.width.max(min_size.width)
            } else {
                min_size.width
            },
            height: if self.height.is_finite() {
                self.height.max(min_size.height)
            } else {
                min_size.height
            },
        }
    }
}

impl Default for VlcWindowSize {
    fn default() -> Self {
        Self::new(
            VLC_LIBRARY_WINDOW_MINIMAL_WIDTH,
            VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT,
        )
    }
}

/// 2D rectangle in Cocoa points (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcWindowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl VlcWindowRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Pure-Rust handle/descriptor for an AppKit `NSView` or control outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcViewRef {
    pub id: u64,
    pub identifier: String,
    pub hidden: bool,
    pub enabled: bool,
    pub frame: VlcWindowRect,
}

impl VlcViewRef {
    pub fn new(id: u64, identifier: impl Into<String>) -> Self {
        Self {
            id,
            identifier: identifier.into(),
            hidden: false,
            enabled: true,
            frame: VlcWindowRect::default(),
        }
    }
}

impl Default for VlcViewRef {
    fn default() -> Self {
        Self::new(0, "")
    }
}

/// Pure-Rust representation of `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLayoutConstraint {
    pub attribute: String,
    pub constant: f64,
    pub multiplier: f64,
    pub active: bool,
}

impl VlcLayoutConstraint {
    pub fn new(attribute: impl Into<String>, constant: f64, multiplier: f64) -> Self {
        Self {
            attribute: attribute.into(),
            constant,
            multiplier,
            active: true,
        }
    }
}

/// Pure-Rust descriptor for an `NSImage`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcImageRef {
    pub name: String,
    pub width: f64,
    pub height: f64,
}

impl VlcImageRef {
    pub fn new(name: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            name: name.into(),
            width,
            height,
        }
    }
}

/// Pure-Rust descriptor for `NSSegmentedControl`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSegmentedControlState {
    pub selected_segment: isize,
    pub segment_count: usize,
    pub enabled: bool,
}

/// Pure-Rust descriptor for `NSSearchField`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSearchFieldState {
    pub string_value: String,
    pub placeholder_string: String,
    pub enabled: bool,
}

/// Pure-Rust descriptor for `NSTextField` / `VLCNoResultsLabel`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcTextLabelState {
    pub string_value: String,
    pub hidden: bool,
}

/// Pure-Rust descriptor for `VLCLibraryWindowToolbarDelegate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryToolbarState {
    pub section_title: String,
    pub display_flags: u64,
}

/// Pure-Rust representation of `VLCLibraryPage`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPage {
    pub view: VlcViewRef,
    pub shows_page_title: bool,
}

impl VlcLibraryPage {
    pub fn new(view: VlcViewRef, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item_id: i64,
    pub display_string: String,
    pub mrl: Option<String>,
}

impl VlcLibraryRepresentedItem {
    pub fn new(item_id: i64, display_string: impl Into<String>, mrl: Option<String>) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            mrl,
        }
    }
}

/// Active container entry pushed onto the library navigation stack.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryContainerEntry {
    pub represented_item: VlcLibraryRepresentedItem,
    pub source_view_id: u64,
}

/// Rust trait mirroring `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn primary_mrl(&self) -> Option<&str>;
}

/// Rust trait mirroring `NSUserInterfaceItemIdentification`.
pub trait UserInterfaceItemIdentification {
    fn identifier(&self) -> &str;
    fn set_identifier(&mut self, identifier: impl Into<String>);
}

/// Rust trait mirroring `VLCDragDropTarget`.
pub trait VlcDragDropTarget {
    fn handle_file_drop(&mut self, paths: &[String]) -> bool;
}

/// Rust trait mirroring `@protocol VLCLibraryItemPresentingCapable`.
pub trait VlcLibraryItemPresentingCapable {
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItem) -> VlcResult<()>;
}

/// Rust trait mirroring `NSSearchFieldDelegate`.
pub trait SearchFieldDelegate {
    fn search_field_did_change(&mut self, query: &str);
    fn search_field_did_clear(&mut self);
}

/// Concrete media library item value implementing `VlcMediaLibraryItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMediaItem {
    pub id: i64,
    pub title: String,
    pub mrl: Option<String>,
}

impl VlcLibraryMediaItem {
    pub fn new(id: i64, title: impl Into<String>, mrl: Option<String>) -> Self {
        Self {
            id,
            title: title.into(),
            mrl,
        }
    }
}

impl VlcMediaLibraryItem for VlcLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn primary_mrl(&self) -> Option<&str> {
        self.mrl.as_deref()
    }
}

/// All `IBOutlet` and readonly view/controller properties declared on `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowOutlets {
    pub library_target_view: VlcViewRef,
    pub controls_bar: VlcViewRef,
    pub grid_vs_list_segmented_control: VlcSegmentedControlState,
    pub main_split_view: VlcViewRef,
    pub home_library_view: VlcViewRef,
    pub home_library_stack_view_scroll_view: VlcViewRef,
    pub home_library_stack_view: VlcViewRef,
    pub video_library_view: VlcViewRef,
    pub video_library_split_view: VlcViewRef,
    pub video_library_collection_view_scroll_view: VlcViewRef,
    pub video_library_collection_view: VlcViewRef,
    pub video_library_group_selection_table_view_scroll_view: VlcViewRef,
    pub video_library_group_selection_table_view: VlcViewRef,
    pub video_library_groups_table_view_scroll_view: VlcViewRef,
    pub video_library_groups_table_view: VlcViewRef,
    pub media_source_collection_view: VlcViewRef,
    pub audio_library_view: VlcViewRef,
    pub audio_library_split_view: VlcViewRef,
    pub audio_collection_selection_table_view_scroll_view: VlcViewRef,
    pub audio_collection_selection_table_view: VlcViewRef,
    pub audio_group_selection_table_view_scroll_view: VlcViewRef,
    pub audio_group_selection_table_view: VlcViewRef,
    pub audio_library_songs_table_view_scroll_view: VlcViewRef,
    pub audio_library_songs_table_view: VlcViewRef,
    pub audio_collection_view_scroll_view: VlcViewRef,
    pub audio_library_collection_view: VlcViewRef,
    pub media_source_view: VlcViewRef,
    /// Strongly retained in upstream macOS 26.0+ glass container handling.
    pub media_source_home_button: VlcViewRef,
    /// Strongly retained in upstream macOS 26.0+ glass container handling.
    pub media_source_path_control: VlcViewRef,
    pub media_source_path_control_visual_effect_view: VlcViewRef,
    pub media_source_table_view_scroll_view: VlcViewRef,
    pub media_source_table_view: VlcViewRef,
    pub media_source_collection_view_scroll_view: VlcViewRef,
    pub media_tool_bar: VlcViewRef,
    pub library_sort_button: VlcViewRef,
    pub library_search_field: VlcSearchFieldState,
    pub play_queue_toggle: VlcViewRef,
    pub backwards_navigation_button: VlcViewRef,
    pub forwards_navigation_button: VlcViewRef,
    pub artwork_button: VlcViewRef,
    pub toolbar_delegate: VlcLibraryToolbarState,
    pub empty_library_view: VlcViewRef,
    pub placeholder_image_view: VlcImageRef,
    pub placeholder_label: VlcTextLabelState,
    pub placeholder_go_to_browse_button: VlcViewRef,
    pub loading_overlay_view: VlcViewRef,
    pub placeholder_image_view_constraints: Vec<VlcLayoutConstraint>,
    pub no_results_label: VlcTextLabelState,
    pub split_view_controller: VlcViewRef,
    pub library_segment_view_controller: VlcViewRef,
    pub library_sorting_menu_controller: VlcViewRef,
    pub play_queue_controller: VlcViewRef,
}

impl Default for VlcLibraryWindowOutlets {
    fn default() -> Self {
        let mut loading_overlay_view = VlcViewRef::new(40, "VLCLoadingOverlayView");
        loading_overlay_view.hidden = true;

        let mut empty_library_view = VlcViewRef::new(36, "VLCEmptyLibraryView");
        empty_library_view.hidden = true;

        let mut backwards_navigation_button = VlcViewRef::new(32, "backwardsNavigationButton");
        backwards_navigation_button.enabled = false;

        let mut forwards_navigation_button = VlcViewRef::new(33, "forwardsNavigationButton");
        forwards_navigation_button.enabled = false;

        Self {
            library_target_view: VlcViewRef::new(1, "libraryTargetView"),
            controls_bar: VlcViewRef::new(2, "controlsBar"),
            grid_vs_list_segmented_control: VlcSegmentedControlState {
                selected_segment: VlcLibraryViewModeSegment::Grid.to_raw(),
                segment_count: 2,
                enabled: true,
            },
            main_split_view: VlcViewRef::new(3, "mainSplitView"),
            home_library_view: VlcViewRef::new(4, "homeLibraryView"),
            home_library_stack_view_scroll_view: VlcViewRef::new(
                5,
                "homeLibraryStackViewScrollView",
            ),
            home_library_stack_view: VlcViewRef::new(6, "homeLibraryStackView"),
            video_library_view: VlcViewRef::new(7, "videoLibraryView"),
            video_library_split_view: VlcViewRef::new(8, "videoLibrarySplitView"),
            video_library_collection_view_scroll_view: VlcViewRef::new(
                9,
                "videoLibraryCollectionViewScrollView",
            ),
            video_library_collection_view: VlcViewRef::new(10, "videoLibraryCollectionView"),
            video_library_group_selection_table_view_scroll_view: VlcViewRef::new(
                11,
                "videoLibraryGroupSelectionTableViewScrollView",
            ),
            video_library_group_selection_table_view: VlcViewRef::new(
                12,
                "videoLibraryGroupSelectionTableView",
            ),
            video_library_groups_table_view_scroll_view: VlcViewRef::new(
                13,
                "videoLibraryGroupsTableViewScrollView",
            ),
            video_library_groups_table_view: VlcViewRef::new(14, "videoLibraryGroupsTableView"),
            media_source_collection_view: VlcViewRef::new(15, "mediaSourceCollectionView"),
            audio_library_view: VlcViewRef::new(16, "audioLibraryView"),
            audio_library_split_view: VlcViewRef::new(17, "audioLibrarySplitView"),
            audio_collection_selection_table_view_scroll_view: VlcViewRef::new(
                18,
                "audioCollectionSelectionTableViewScrollView",
            ),
            audio_collection_selection_table_view: VlcViewRef::new(
                19,
                "audioCollectionSelectionTableView",
            ),
            audio_group_selection_table_view_scroll_view: VlcViewRef::new(
                20,
                "audioGroupSelectionTableViewScrollView",
            ),
            audio_group_selection_table_view: VlcViewRef::new(21, "audioGroupSelectionTableView"),
            audio_library_songs_table_view_scroll_view: VlcViewRef::new(
                22,
                "audioLibrarySongsTableViewScrollView",
            ),
            audio_library_songs_table_view: VlcViewRef::new(23, "audioLibrarySongsTableView"),
            audio_collection_view_scroll_view: VlcViewRef::new(
                24,
                "audioCollectionViewScrollView",
            ),
            audio_library_collection_view: VlcViewRef::new(25, "audioLibraryCollectionView"),
            media_source_view: VlcViewRef::new(26, "mediaSourceView"),
            media_source_home_button: VlcViewRef::new(27, "mediaSourceHomeButton"),
            media_source_path_control: VlcViewRef::new(28, "mediaSourcePathControl"),
            media_source_path_control_visual_effect_view: VlcViewRef::new(
                29,
                "mediaSourcePathControlVisualEffectView",
            ),
            media_source_table_view_scroll_view: VlcViewRef::new(
                30,
                "mediaSourceTableViewScrollView",
            ),
            media_source_table_view: VlcViewRef::new(31, "mediaSourceTableView"),
            media_source_collection_view_scroll_view: VlcViewRef::new(
                34,
                "mediaSourceCollectionViewScrollView",
            ),
            media_tool_bar: VlcViewRef::new(35, "mediaToolBar"),
            library_sort_button: VlcViewRef::new(37, "librarySortButton"),
            library_search_field: VlcSearchFieldState {
                string_value: String::new(),
                placeholder_string: String::from("Search"),
                enabled: true,
            },
            play_queue_toggle: VlcViewRef::new(38, "playQueueToggle"),
            backwards_navigation_button,
            forwards_navigation_button,
            artwork_button: VlcViewRef::new(39, "artworkButton"),
            toolbar_delegate: VlcLibraryToolbarState::default(),
            empty_library_view,
            placeholder_image_view: VlcImageRef::default(),
            placeholder_label: VlcTextLabelState {
                string_value: String::new(),
                hidden: true,
            },
            placeholder_go_to_browse_button: VlcViewRef::new(41, "placeholderGoToBrowseButton"),
            loading_overlay_view,
            placeholder_image_view_constraints: Vec::new(),
            no_results_label: VlcTextLabelState {
                string_value: String::new(),
                hidden: true,
            },
            split_view_controller: VlcViewRef::new(42, "splitViewController"),
            library_segment_view_controller: VlcViewRef::new(43, "librarySegmentViewController"),
            library_sorting_menu_controller: VlcViewRef::new(44, "librarySortingMenuController"),
            play_queue_controller: VlcViewRef::new(45, "playQueueController"),
        }
    }
}

/// Public method contract declared by `@interface VLCLibraryWindow` in `VLCLibraryWindow.h`.
pub trait VlcLibraryWindowProtocol:
    UserInterfaceItemIdentification
    + VlcDragDropTarget
    + VlcLibraryItemPresentingCapable
    + SearchFieldDelegate
{
    fn enable_video_playback_appearance(&mut self);
    fn disable_video_playback_appearance(&mut self);
    fn hide_controls_bar(&mut self);
    fn show_controls_bar(&mut self);
    fn update_grid_vs_list_view_mode_segmented_control(&mut self);
    fn update_filter_string(&mut self);
    fn clear_filter_string(&mut self);
    fn update_toolbar_display_flags(&mut self);
    fn update_library_toolbar_section_title(&mut self);
    fn show_loading_overlay(&mut self);
    fn hide_loading_overlay(&mut self);

    fn display_library_page(&mut self, page: VlcLibraryPage);
    fn present_library_overlay_with_view(&mut self, view: VlcViewRef);
    fn dismiss_library_overlay_with_view(&mut self, view_id: u64) -> bool;
    fn open_library_container(
        &mut self,
        represented_item: VlcLibraryRepresentedItem,
        source_view: &VlcViewRef,
    ) -> bool;
    fn dismiss_library_containers_from_view(&mut self, source_view_id: u64);
    fn dismiss_library_containers(&mut self);
    fn display_library_placeholder_view(
        &mut self,
        image: VlcImageRef,
        constraints: Vec<VlcLayoutConstraint>,
        message: String,
    );
    fn display_no_results_message(&mut self);
    fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()>;

    fn go_to_browse_section(&mut self);
    fn sort_library(&mut self);
    fn filter_library(&mut self, query: &str);
    fn backwards_navigation_action(&mut self);
    fn forwards_navigation_action(&mut self);
    fn grid_vs_list_segmented_control_action(
        &mut self,
        selected_segment: isize,
    ) -> VlcResult<VlcLibraryViewModeSegment>;
}

/// Pure-Rust representation of `VLCLibraryWindow` state and interface contract.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindow {
    identifier: String,
    min_size: VlcWindowSize,
    size: VlcWindowSize,
    pub outlets: VlcLibraryWindowOutlets,
    pub library_segment_type: isize,
    pub nonembedded: bool,
    embedded_video_playback_active: bool,
    controls_bar_visible: bool,
    view_mode: VlcLibraryViewModeSegment,
    filter_string: String,
    current_page: Option<VlcLibraryPage>,
    overlay_stack: Vec<VlcViewRef>,
    container_stack: Vec<VlcLibraryContainerEntry>,
    back_history: Vec<isize>,
    forward_history: Vec<isize>,
    sort_invocations: u64,
    last_browsed_mrl: Option<String>,
    dropped_paths: Vec<String>,
    presented_item_ids: Vec<i64>,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindow {
    /// Creates a new `VLCLibraryWindow` initialized with upstream defaults.
    pub fn new() -> Self {
        let min_size = VlcWindowSize::default();
        Self {
            identifier: VLC_LIBRARY_WINDOW_IDENTIFIER.to_string(),
            min_size,
            size: min_size,
            outlets: VlcLibraryWindowOutlets::default(),
            library_segment_type: 0,
            nonembedded: false,
            embedded_video_playback_active: false,
            controls_bar_visible: false,
            view_mode: VlcLibraryViewModeSegment::Grid,
            filter_string: String::new(),
            current_page: None,
            overlay_stack: Vec::new(),
            container_stack: Vec::new(),
            back_history: Vec::new(),
            forward_history: Vec::new(),
            sort_invocations: 0,
            last_browsed_mrl: None,
            dropped_paths: Vec::new(),
            presented_item_ids: Vec::new(),
        }
    }

    /// Minimum allowed window size (`604 x 307`).
    pub const fn min_size(&self) -> VlcWindowSize {
        self.min_size
    }

    /// Current window size.
    pub const fn size(&self) -> VlcWindowSize {
        self.size
    }

    /// Resizes the window while enforcing `(VLCLibraryWindowMinimalWidth, VLCLibraryWindowMinimalHeight)`.
    pub fn set_size(&mut self, requested: VlcWindowSize) {
        self.size = requested.clamp_min(self.min_size);
    }

    /// Whether embedded video playback appearance is currently active (`@property (readonly) BOOL embeddedVideoPlaybackActive`).
    pub const fn embedded_video_playback_active(&self) -> bool {
        self.embedded_video_playback_active
    }

    /// Whether the bottom playback controls bar is visible.
    pub const fn controls_bar_visible(&self) -> bool {
        self.controls_bar_visible
    }

    /// Active view mode segment (`Grid` or `List`).
    pub const fn view_mode(&self) -> VlcLibraryViewModeSegment {
        self.view_mode
    }

    /// Active filter query string.
    pub fn filter_string(&self) -> &str {
        &self.filter_string
    }

    /// Currently displayed library page, if any.
    pub fn current_page(&self) -> Option<&VlcLibraryPage> {
        self.current_page.as_ref()
    }

    /// Currently presented overlay views.
    pub fn overlay_stack(&self) -> &[VlcViewRef] {
        &self.overlay_stack
    }

    /// Currently open container stack.
    pub fn container_stack(&self) -> &[VlcLibraryContainerEntry] {
        &self.container_stack
    }

    /// Most recently browsed folder MRL, if any.
    pub fn last_browsed_mrl(&self) -> Option<&str> {
        self.last_browsed_mrl.as_deref()
    }

    /// Paths accepted through `VLCDragDropTarget`.
    pub fn dropped_paths(&self) -> &[String] {
        &self.dropped_paths
    }

    /// Item IDs presented through `VLCLibraryItemPresentingCapable`.
    pub fn presented_item_ids(&self) -> &[i64] {
        &self.presented_item_ids
    }

    /// Number of times `sortLibrary:` was triggered.
    pub const fn sort_invocations(&self) -> u64 {
        self.sort_invocations
    }

    /// Selects a new library segment and records navigation history.
    pub fn set_library_segment_type(&mut self, segment_type: isize) {
        if segment_type == self.library_segment_type {
            return;
        }
        self.back_history.push(self.library_segment_type);
        self.forward_history.clear();
        self.dismiss_library_containers();
        self.library_segment_type = segment_type;
        self.sync_navigation_buttons();
        self.update_toolbar_display_flags();
    }

    fn sync_navigation_buttons(&mut self) {
        self.outlets.backwards_navigation_button.enabled =
            !self.back_history.is_empty() || !self.container_stack.is_empty();
        self.outlets.forwards_navigation_button.enabled = !self.forward_history.is_empty();
    }

    fn segment_default_title(segment_type: isize) -> &'static str {
        match segment_type {
            0 => "Home",
            1 => "Favorites",
            3 => "Video",
            6 => "Music",
            11 => "Playlists",
            16 => "Browse",
            18 => "Streams",
            19 => "History",
            20 => "Search",
            _ => "Library",
        }
    }
}

impl fmt::Display for VlcLibraryWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryWindow(id={}, segment={}, size={}x{}, video_active={})",
            self.identifier,
            self.library_segment_type,
            self.size.width,
            self.size.height,
            self.embedded_video_playback_active
        )
    }
}

impl UserInterfaceItemIdentification for VlcLibraryWindow {
    fn identifier(&self) -> &str {
        &self.identifier
    }

    fn set_identifier(&mut self, identifier: impl Into<String>) {
        self.identifier = identifier.into();
    }
}

impl VlcDragDropTarget for VlcLibraryWindow {
    fn handle_file_drop(&mut self, paths: &[String]) -> bool {
        let accepted: Vec<String> = paths
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if accepted.is_empty() {
            return false;
        }
        self.dropped_paths.extend(accepted);
        true
    }
}

impl VlcLibraryItemPresentingCapable for VlcLibraryWindow {
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItem) -> VlcResult<()> {
        let id = library_item.library_id();
        if id <= 0 && library_item.display_string().trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot present empty library item".to_string(),
            ));
        }
        self.presented_item_ids.push(id);
        self.outlets.toolbar_delegate.section_title = library_item.display_string().to_string();
        Ok(())
    }
}

impl SearchFieldDelegate for VlcLibraryWindow {
    fn search_field_did_change(&mut self, query: &str) {
        self.outlets.library_search_field.string_value = query.to_string();
        self.update_filter_string();
    }

    fn search_field_did_clear(&mut self) {
        self.clear_filter_string();
    }
}

impl VlcLibraryWindowProtocol for VlcLibraryWindow {
    fn enable_video_playback_appearance(&mut self) {
        self.embedded_video_playback_active = true;
        self.outlets.library_target_view.hidden = true;
        self.update_library_toolbar_section_title();
    }

    fn disable_video_playback_appearance(&mut self) {
        self.embedded_video_playback_active = false;
        self.outlets.library_target_view.hidden = false;
        self.update_library_toolbar_section_title();
    }

    fn hide_controls_bar(&mut self) {
        self.controls_bar_visible = false;
        self.outlets.controls_bar.hidden = true;
    }

    fn show_controls_bar(&mut self) {
        self.controls_bar_visible = true;
        self.outlets.controls_bar.hidden = false;
    }

    fn update_grid_vs_list_view_mode_segmented_control(&mut self) {
        self.outlets.grid_vs_list_segmented_control.selected_segment = self.view_mode.to_raw();
    }

    fn update_filter_string(&mut self) {
        self.filter_string = self.outlets.library_search_field.string_value.clone();
        if self.filter_string.is_empty() {
            self.outlets.no_results_label.hidden = true;
        }
    }

    fn clear_filter_string(&mut self) {
        self.outlets.library_search_field.string_value.clear();
        self.filter_string.clear();
        self.outlets.no_results_label.hidden = true;
    }

    fn update_toolbar_display_flags(&mut self) {
        let mut flags = 0u64;
        if !self.container_stack.is_empty() {
            flags |= VLC_LIBRARY_WINDOW_TOOLBAR_DISPLAY_FLAG_BACK_BUTTON;
        }
        self.outlets.toolbar_delegate.display_flags = flags;
        self.sync_navigation_buttons();
        self.update_library_toolbar_section_title();
    }

    fn update_library_toolbar_section_title(&mut self) {
        if self.embedded_video_playback_active {
            self.outlets.toolbar_delegate.section_title.clear();
            return;
        }
        if let Some(top) = self.container_stack.last() {
            self.outlets.toolbar_delegate.section_title =
                top.represented_item.display_string.clone();
        } else {
            self.outlets.toolbar_delegate.section_title =
                Self::segment_default_title(self.library_segment_type).to_string();
        }
    }

    fn show_loading_overlay(&mut self) {
        self.outlets.loading_overlay_view.hidden = false;
    }

    fn hide_loading_overlay(&mut self) {
        self.outlets.loading_overlay_view.hidden = true;
    }

    fn display_library_page(&mut self, page: VlcLibraryPage) {
        self.outlets.empty_library_view.hidden = true;
        self.outlets.no_results_label.hidden = true;
        self.current_page = Some(page);
        self.update_library_toolbar_section_title();
    }

    fn present_library_overlay_with_view(&mut self, mut view: VlcViewRef) {
        view.hidden = false;
        if let Some(existing) = self.overlay_stack.iter_mut().find(|v| v.id == view.id) {
            *existing = view;
        } else {
            self.overlay_stack.push(view);
        }
    }

    fn dismiss_library_overlay_with_view(&mut self, view_id: u64) -> bool {
        let before = self.overlay_stack.len();
        self.overlay_stack.retain(|v| v.id != view_id);
        self.overlay_stack.len() != before
    }

    fn open_library_container(
        &mut self,
        represented_item: VlcLibraryRepresentedItem,
        source_view: &VlcViewRef,
    ) -> bool {
        if represented_item.item_id == 0 && represented_item.display_string.trim().is_empty() {
            return false;
        }
        self.container_stack.push(VlcLibraryContainerEntry {
            represented_item,
            source_view_id: source_view.id,
        });
        self.update_toolbar_display_flags();
        true
    }

    fn dismiss_library_containers_from_view(&mut self, source_view_id: u64) {
        if let Some(idx) = self
            .container_stack
            .iter()
            .position(|entry| entry.source_view_id == source_view_id)
        {
            self.container_stack.truncate(idx);
            self.update_toolbar_display_flags();
        }
    }

    fn dismiss_library_containers(&mut self) {
        self.container_stack.clear();
        self.update_toolbar_display_flags();
    }

    fn display_library_placeholder_view(
        &mut self,
        image: VlcImageRef,
        constraints: Vec<VlcLayoutConstraint>,
        message: String,
    ) {
        self.outlets.placeholder_image_view = image;
        self.outlets.placeholder_image_view_constraints = constraints;
        self.outlets.placeholder_label = VlcTextLabelState {
            string_value: message,
            hidden: false,
        };
        self.outlets.empty_library_view.hidden = false;
    }

    fn display_no_results_message(&mut self) {
        self.outlets.no_results_label = VlcTextLabelState {
            string_value: String::from("No results"),
            hidden: false,
        };
    }

    fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        let trimmed = mrl.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty folder MRL".to_string()));
        }
        self.last_browsed_mrl = Some(trimmed.to_string());
        self.set_library_segment_type(VLC_LIBRARY_BROWSE_SEGMENT_TYPE);
        Ok(())
    }

    fn go_to_browse_section(&mut self) {
        self.set_library_segment_type(VLC_LIBRARY_BROWSE_SEGMENT_TYPE);
    }

    fn sort_library(&mut self) {
        self.sort_invocations = self.sort_invocations.saturating_add(1);
    }

    fn filter_library(&mut self, query: &str) {
        self.outlets.library_search_field.string_value = query.to_string();
        self.update_filter_string();
    }

    fn backwards_navigation_action(&mut self) {
        if self.container_stack.pop().is_some() {
            self.update_toolbar_display_flags();
            return;
        }
        if let Some(previous_segment) = self.back_history.pop() {
            self.forward_history.push(self.library_segment_type);
            self.library_segment_type = previous_segment;
            self.update_toolbar_display_flags();
        }
    }

    fn forwards_navigation_action(&mut self) {
        if let Some(next_segment) = self.forward_history.pop() {
            self.back_history.push(self.library_segment_type);
            self.dismiss_library_containers();
            self.library_segment_type = next_segment;
            self.update_toolbar_display_flags();
        }
    }

    fn grid_vs_list_segmented_control_action(
        &mut self,
        selected_segment: isize,
    ) -> VlcResult<VlcLibraryViewModeSegment> {
        let mode = VlcLibraryViewModeSegment::try_from(selected_segment)?;
        if !mode.is_valid_mode() {
            return Err(VlcError::InvalidArg(format!(
                "sentinel segment {selected_segment} cannot be selected as a view mode"
            )));
        }
        self.view_mode = mode;
        self.update_grid_vs_list_view_mode_segmented_control();
        Ok(mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_view_mode_enum_match_upstream() {
        assert_eq!(VLC_LIBRARY_WINDOW_MINIMAL_WIDTH, 604.0);
        assert_eq!(VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT, 307.0);
        assert_eq!(VLC_LIBRARY_WINDOW_IDENTIFIER, "VLCLibraryWindow");

        assert_eq!(VlcLibraryViewModeSegment::SmallestSentinel.to_raw(), -1);
        assert_eq!(VlcLibraryViewModeSegment::Grid.to_raw(), 0);
        assert_eq!(VlcLibraryViewModeSegment::List.to_raw(), 1);
        assert_eq!(VlcLibraryViewModeSegment::LargestSentinel.to_raw(), 2);

        assert!(!VlcLibraryViewModeSegment::SmallestSentinel.is_valid_mode());
        assert!(VlcLibraryViewModeSegment::Grid.is_valid_mode());
        assert!(VlcLibraryViewModeSegment::List.is_valid_mode());
        assert!(!VlcLibraryViewModeSegment::LargestSentinel.is_valid_mode());
        assert_eq!(VlcLibraryViewModeSegment::Grid.toggled(), VlcLibraryViewModeSegment::List);
    }

    #[test]
    fn window_enforces_min_size_and_video_playback_appearance() {
        let mut window = VlcLibraryWindow::new();
        assert_eq!(window.identifier(), "VLCLibraryWindow");

        window.set_size(VlcWindowSize::new(320.0, 200.0));
        assert_eq!(window.size().width, VLC_LIBRARY_WINDOW_MINIMAL_WIDTH);
        assert_eq!(window.size().height, VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT);

        window.update_library_toolbar_section_title();
        assert_eq!(window.outlets.toolbar_delegate.section_title, "Home");

        window.enable_video_playback_appearance();
        assert!(window.embedded_video_playback_active());
        assert!(window.outlets.library_target_view.hidden);
        assert_eq!(window.outlets.toolbar_delegate.section_title, "");

        window.disable_video_playback_appearance();
        assert!(!window.embedded_video_playback_active());
        assert!(!window.outlets.library_target_view.hidden);
        assert_eq!(window.outlets.toolbar_delegate.section_title, "Home");
    }

    #[test]
    fn container_stack_and_navigation_history_work() {
        let mut window = VlcLibraryWindow::new();
        let src = VlcViewRef::new(99, "audioCollectionView");
        let item = VlcLibraryRepresentedItem::new(42, "Abbey Road", None);

        assert!(window.open_library_container(item, &src));
        assert_eq!(window.container_stack().len(), 1);
        assert_eq!(window.outlets.toolbar_delegate.section_title, "Abbey Road");
        assert!(window.outlets.backwards_navigation_button.enabled);

        window.backwards_navigation_action();
        assert!(window.container_stack().is_empty());
        assert_eq!(window.outlets.toolbar_delegate.section_title, "Home");

        window.go_to_browse_section();
        assert_eq!(window.library_segment_type, VLC_LIBRARY_BROWSE_SEGMENT_TYPE);
        assert!(window.outlets.backwards_navigation_button.enabled);

        window.backwards_navigation_action();
        assert_eq!(window.library_segment_type, 0);
        assert!(window.outlets.forwards_navigation_button.enabled);

        window.forwards_navigation_action();
        assert_eq!(window.library_segment_type, VLC_LIBRARY_BROWSE_SEGMENT_TYPE);
    }

    #[test]
    fn search_filter_mrl_validation_and_view_mode_switching() {
        let mut window = VlcLibraryWindow::new();

        window.filter_library("mozart");
        assert_eq!(window.filter_string(), "mozart");
        window.search_field_did_clear();
        assert_eq!(window.filter_string(), "");

        assert!(window.browse_folder_by_mrl("   ").is_err());
        assert!(window.browse_folder_by_mrl("file:///Users/vlc/Music").is_ok());
        assert_eq!(window.last_browsed_mrl(), Some("file:///Users/vlc/Music"));

        assert!(window.grid_vs_list_segmented_control_action(-1).is_err());
        assert_eq!(
            window.grid_vs_list_segmented_control_action(1).unwrap(),
            VlcLibraryViewModeSegment::List
        );
        assert_eq!(
            window.outlets.grid_vs_list_segmented_control.selected_segment,
            1
        );
    }
}
