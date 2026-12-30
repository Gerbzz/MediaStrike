//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoGridContainerView.m`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoGridContainerView.m`)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module implements the state, layout geometry, constraint definitions,
//! data-source wiring, intrinsic content-size calculation, and item presentation
//! logic of `VLCLibraryHomeViewVideoGridContainerView` in self-contained safe Rust.

use crate::prelude::*;

/// `VLCUIUnits.smallSpacing` (4 pt).
pub const VLC_UI_SMALL_SPACING: f64 = 4.0;
/// `VLCUIUnits.mediumSpacing` (8 pt).
pub const VLC_UI_MEDIUM_SPACING: f64 = 8.0;
/// `VLCUIUnits.largeSpacing` (16 pt).
pub const VLC_UI_LARGE_SPACING: f64 = 16.0;

/// `VLCUIUnits.defaultMediaItemCollectionViewItemWidth` (214 pt).
pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: f64 = 214.0;
/// `VLCUIUnits.videoItemCollectionViewImageViewAspectRatioMultiplier` (10 / 16).
pub const VIDEO_ITEM_IMAGE_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;
/// `VLCUIUnits.mediaItemCollectionViewItemFooterTextHeight`.
pub const MEDIA_ITEM_FOOTER_TEXT_HEIGHT: f64 =
    VLC_UI_SMALL_SPACING + 16.0 + VLC_UI_SMALL_SPACING + 16.0 + VLC_UI_SMALL_SPACING;

/// `VLCUIUnits.defaultVideoItemCollectionViewItemSize`.
pub const DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE: Size = Size {
    width: DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH,
    height: DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH
        * VIDEO_ITEM_IMAGE_ASPECT_RATIO_MULTIPLIER
        + MEDIA_ITEM_FOOTER_TEXT_HEIGHT,
};

/// Delay before re-evaluating intrinsic content size after a frame change (100 ms).
pub const FRAME_CHANGE_INTRINSIC_RECHECK_DELAY: VlcTick = vlc_tick_from_ms(100);

/// Height reduction applied to non-horizontal full-height vertical grid containers
/// to avoid the macOS `NSCollectionView` top-row clipping bug.
pub const VERTICAL_CONTAINER_HEIGHT_WORKAROUND_OFFSET: f64 = 15.0;

/// Notification name for `NSViewFrameDidChangeNotification`.
pub const NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION: &str = "NSViewFrameDidChangeNotification";
/// Notification name for `VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`.
pub const DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Two-dimensional size (`NSSize` / `CGSize`).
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

/// Rectangle (`NSRect` / `CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub size: Size,
}

impl Rect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        size: Size::ZERO,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            size: Size::new(width, height),
        }
    }
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const ZERO: Self = Self {
        top: 0.0,
        bottom: 0.0,
        left: 0.0,
        right: 0.0,
    };

    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
        }
    }

    pub const fn vertical_total(self) -> f64 {
        self.top + self.bottom
    }

    pub const fn horizontal_total(self) -> f64 {
        self.left + self.right
    }
}

/// Auto Layout priority (`NSLayoutPriority`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum LayoutPriority {
    DefaultLow,
    DefaultHigh,
}

/// Auto Layout axis (`NSLayoutConstraintOrientation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Logical view anchor identifier for Auto Layout constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ViewAnchorTarget {
    Container,
    HeaderView,
    ScrollView,
}

/// Edge anchor kind (`NSLayoutAnchor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AnchorEdge {
    Top,
    Bottom,
    Leading,
    Trailing,
}

/// Activated Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_target: ViewAnchorTarget,
    pub first_edge: AnchorEdge,
    pub second_target: ViewAnchorTarget,
    pub second_edge: AnchorEdge,
    pub constant: f64,
}

impl LayoutConstraint {
    pub const fn equal(
        first_target: ViewAnchorTarget,
        first_edge: AnchorEdge,
        second_target: ViewAnchorTarget,
        second_edge: AnchorEdge,
        constant: f64,
    ) -> Self {
        Self {
            first_target,
            first_edge,
            second_target,
            second_edge,
            constant,
        }
    }
}

/// Scroll direction (`NSCollectionViewScrollDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum CollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Collection view scroll position (`NSCollectionViewScrollPosition`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CollectionViewScrollPosition {
    None,
    Top,
    CenteredVertically,
    Bottom,
}

/// Collection view index path (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Item aspect ratio mode (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem,
    VideoItem,
}

/// Library navigation segment (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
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
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

/// Parent group type (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Group descriptor (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryMediaCollectionViewGroupDescriptor {
    pub group: MediaLibraryParentGroupType,
    pub library_model_data_selector: &'static str,
    pub name: String,
    pub is_horizontal_bar_collection_view: bool,
}

impl LibraryMediaCollectionViewGroupDescriptor {
    /// Mirrors `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn from_library_group(group: MediaLibraryParentGroupType) -> Self {
        match group {
            MediaLibraryParentGroupType::RecentlyAddedVideos => Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedVideoMedia",
                name: "Recently added videos".to_string(),
                is_horizontal_bar_collection_view: true,
            },
            MediaLibraryParentGroupType::RecentlyAddedAudios => Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedAudioMedia",
                name: "Recently added music".to_string(),
                is_horizontal_bar_collection_view: true,
            },
            MediaLibraryParentGroupType::RecentVideos => Self {
                group,
                library_model_data_selector: "listOfRecentMedia",
                name: "Recents".to_string(),
                is_horizontal_bar_collection_view: true,
            },
            MediaLibraryParentGroupType::VideoLibrary => Self {
                group,
                library_model_data_selector: "listOfVideoMedia",
                name: "Library".to_string(),
                is_horizontal_bar_collection_view: false,
            },
            _ => Self {
                group: MediaLibraryParentGroupType::Unknown,
                library_model_data_selector: "",
                name: String::new(),
                is_horizontal_bar_collection_view: false,
            },
        }
    }
}

/// Flow layout (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewFlowLayout {
    pub header_reference_size: Size,
    pub collection_view_content_size: Size,
    pub section_inset: EdgeInsets,
    pub scroll_direction: CollectionViewScrollDirection,
    pub expanded_detail_index_path: Option<IndexPath>,
}

impl LibraryCollectionViewFlowLayout {
    /// Mirrors `VLCLibraryCollectionViewFlowLayout.standardLayout`.
    pub fn standard_layout() -> Self {
        Self {
            header_reference_size: Size::ZERO,
            collection_view_content_size: Size::ZERO,
            section_inset: EdgeInsets::ZERO,
            scroll_direction: CollectionViewScrollDirection::Vertical,
            expanded_detail_index_path: None,
        }
    }

    /// Mirrors `-[VLCLibraryCollectionViewFlowLayout expandDetailSectionAtIndex:]`.
    pub fn expand_detail_section_at_index(&mut self, index_path: IndexPath) {
        self.expanded_detail_index_path = Some(index_path);
    }
}

/// Collection view delegate (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionViewDelegate {
    pub items_aspect_ratio: LibraryCollectionViewItemAspectRatio,
    pub static_item_size: Size,
    pub dynamic_item_sizing: bool,
}

impl Default for LibraryCollectionViewDelegate {
    fn default() -> Self {
        Self {
            items_aspect_ratio: LibraryCollectionViewItemAspectRatio::DefaultItem,
            static_item_size: Size::ZERO,
            dynamic_item_sizing: false,
        }
    }
}

/// Collection view (`VLCLibraryCollectionView`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionView {
    pub frame: Rect,
    pub posts_frame_changed_notifications: bool,
    pub collection_view_layout: LibraryCollectionViewFlowLayout,
    pub delegate: LibraryCollectionViewDelegate,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub selected_index_paths: Vec<IndexPath>,
    pub last_scroll_position: Option<CollectionViewScrollPosition>,
}

impl Default for LibraryCollectionView {
    fn default() -> Self {
        Self {
            frame: Rect::ZERO,
            posts_frame_changed_notifications: false,
            collection_view_layout: LibraryCollectionViewFlowLayout::standard_layout(),
            delegate: LibraryCollectionViewDelegate::default(),
            selectable: false,
            allows_empty_selection: false,
            allows_multiple_selection: false,
            selected_index_paths: Vec::new(),
            last_scroll_position: None,
        }
    }
}

impl LibraryCollectionView {
    /// Mirrors `-[NSCollectionView selectItemsAtIndexPaths:scrollPosition:]`.
    pub fn select_items_at_index_paths(
        &mut self,
        index_paths: Vec<IndexPath>,
        scroll_position: CollectionViewScrollPosition,
    ) {
        self.selected_index_paths = index_paths;
        self.last_scroll_position = Some(scroll_position);
    }
}

/// Scroll view (`VLCSubScrollView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubScrollView {
    pub scroll_parent_y: bool,
    pub force_hide_vertical_scroller: bool,
    pub scroll_self: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub content_insets: EdgeInsets,
    pub has_document_collection_view: bool,
}

/// Section header view (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryHomeViewSectionHeaderView {
    pub frame: Rect,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub library_button_action: Option<&'static str>,
    pub title: String,
    pub item_count: usize,
    pub fitting_size: Size,
}

/// Lightweight model item representing `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
}

impl MediaLibraryItem {
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
        }
    }
}

/// Data source (`VLCLibraryHomeViewMediaContainerViewDataSource`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryHomeViewMediaContainerViewDataSource {
    pub is_setup: bool,
    pub is_connected: bool,
    pub has_collection_view: bool,
    pub group_descriptor: Option<LibraryMediaCollectionViewGroupDescriptor>,
    pub items: Vec<MediaLibraryItem>,
}

impl LibraryHomeViewMediaContainerViewDataSource {
    pub fn setup(&mut self) {
        self.is_setup = true;
    }

    pub fn connect(&mut self) {
        self.is_connected = true;
    }

    pub fn disconnect(&mut self) {
        self.is_connected = false;
    }

    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.items.len()
        } else {
            0
        }
    }

    pub fn index_path_for_library_item(&self, item: &MediaLibraryItem) -> Option<IndexPath> {
        self.items
            .iter()
            .position(|candidate| candidate.library_id == item.library_id)
            .map(|idx| IndexPath::new(0, idx))
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewVideoGridContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryHomeViewVideoGridContainerView {
    pub frame: Rect,
    pub collection_view: LibraryCollectionView,
    pub scroll_view: SubScrollView,
    pub header_view: LibraryHomeViewSectionHeaderView,
    pub data_source: LibraryHomeViewMediaContainerViewDataSource,
    pub group_descriptor: Option<LibraryMediaCollectionViewGroupDescriptor>,
    pub video_group: MediaLibraryParentGroupType,
    pub constraints_with_superview: Vec<LayoutConstraint>,
    pub internal_constraints: Vec<LayoutConstraint>,
    pub horizontal_hugging_priority: LayoutPriority,
    pub horizontal_compression_resistance_priority: LayoutPriority,
    pub vertical_hugging_priority: LayoutPriority,
    pub vertical_compression_resistance_priority: LayoutPriority,
    pub intrinsic_content_size_valid: bool,
    pub pending_intrinsic_recheck_at: Option<VlcTick>,
    pub registered_notifications: Vec<&'static str>,
    pub selected_library_segment: Option<LibrarySegmentType>,
    pub last_log_message: Option<String>,
}

impl Default for VLCLibraryHomeViewVideoGridContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryHomeViewVideoGridContainerView {
    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView init]`.
    pub fn new() -> Self {
        let mut view = Self {
            frame: Rect::ZERO,
            collection_view: LibraryCollectionView::default(),
            scroll_view: SubScrollView::default(),
            header_view: LibraryHomeViewSectionHeaderView::default(),
            data_source: LibraryHomeViewMediaContainerViewDataSource::default(),
            group_descriptor: None,
            video_group: MediaLibraryParentGroupType::Unknown,
            constraints_with_superview: Vec::new(),
            internal_constraints: Vec::new(),
            horizontal_hugging_priority: LayoutPriority::DefaultLow,
            horizontal_compression_resistance_priority: LayoutPriority::DefaultLow,
            vertical_hugging_priority: LayoutPriority::DefaultHigh,
            vertical_compression_resistance_priority: LayoutPriority::DefaultHigh,
            intrinsic_content_size_valid: true,
            pending_intrinsic_recheck_at: None,
            registered_notifications: Vec::new(),
            selected_library_segment: None,
            last_log_message: None,
        };

        view.setup_view();
        view.setup_data_source();
        view.setup_collection_view_size_change_listener();
        view.connect();
        view
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setupView]`.
    fn setup_view(&mut self) {
        self.setup_collection_view();
        self.setup_scroll_view();

        self.header_view = LibraryHomeViewSectionHeaderView {
            frame: Rect::ZERO,
            translates_autoresizing_mask_into_constraints: false,
            library_button_action: Some("openLibrary:"),
            title: String::new(),
            item_count: 0,
            fitting_size: Size::ZERO,
        };

        self.internal_constraints = vec![
            LayoutConstraint::equal(
                ViewAnchorTarget::HeaderView,
                AnchorEdge::Top,
                ViewAnchorTarget::Container,
                AnchorEdge::Top,
                0.0,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::HeaderView,
                AnchorEdge::Leading,
                ViewAnchorTarget::Container,
                AnchorEdge::Leading,
                0.0,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::HeaderView,
                AnchorEdge::Trailing,
                ViewAnchorTarget::Container,
                AnchorEdge::Trailing,
                0.0,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::ScrollView,
                AnchorEdge::Top,
                ViewAnchorTarget::HeaderView,
                AnchorEdge::Bottom,
                VLC_UI_MEDIUM_SPACING,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::ScrollView,
                AnchorEdge::Leading,
                ViewAnchorTarget::Container,
                AnchorEdge::Leading,
                0.0,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::ScrollView,
                AnchorEdge::Trailing,
                ViewAnchorTarget::Container,
                AnchorEdge::Trailing,
                0.0,
            ),
            LayoutConstraint::equal(
                ViewAnchorTarget::ScrollView,
                AnchorEdge::Bottom,
                ViewAnchorTarget::Container,
                AnchorEdge::Bottom,
                0.0,
            ),
        ];

        self.set_content_hugging_priority(LayoutPriority::DefaultLow, LayoutOrientation::Horizontal);
        self.set_content_compression_resistance_priority(
            LayoutPriority::DefaultLow,
            LayoutOrientation::Horizontal,
        );
        self.set_content_hugging_priority(LayoutPriority::DefaultHigh, LayoutOrientation::Vertical);
        self.set_content_compression_resistance_priority(
            LayoutPriority::DefaultHigh,
            LayoutOrientation::Vertical,
        );
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setupCollectionView]`.
    fn setup_collection_view(&mut self) {
        let mut collection_view_layout = LibraryCollectionViewFlowLayout::standard_layout();
        collection_view_layout.header_reference_size = Size::ZERO;

        let collection_view_delegate = LibraryCollectionViewDelegate {
            items_aspect_ratio: LibraryCollectionViewItemAspectRatio::VideoItem,
            static_item_size: DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE,
            dynamic_item_sizing: false,
        };

        self.collection_view = LibraryCollectionView {
            frame: Rect::ZERO,
            posts_frame_changed_notifications: true,
            collection_view_layout,
            delegate: collection_view_delegate,
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            selected_index_paths: Vec::new(),
            last_scroll_position: None,
        };
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setupScrollView]`.
    fn setup_scroll_view(&mut self) {
        self.scroll_view = SubScrollView {
            scroll_parent_y: true,
            force_hide_vertical_scroller: true,
            scroll_self: false,
            translates_autoresizing_mask_into_constraints: false,
            content_insets: EdgeInsets::ZERO,
            has_document_collection_view: true,
        };
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setupDataSource]`.
    fn setup_data_source(&mut self) {
        self.data_source = LibraryHomeViewMediaContainerViewDataSource::default();
        self.data_source.has_collection_view = true;
        self.data_source.setup();
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setupCollectionViewSizeChangeListener]`.
    fn setup_collection_view_size_change_listener(&mut self) {
        self.add_observer(NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION);
    }

    fn add_observer(&mut self, name: &'static str) {
        if !self.registered_notifications.contains(&name) {
            self.registered_notifications.push(name);
        }
    }

    fn remove_observer(&mut self, name: &'static str) {
        self.registered_notifications.retain(|&n| n != name);
    }

    pub fn set_content_hugging_priority(
        &mut self,
        priority: LayoutPriority,
        orientation: LayoutOrientation,
    ) {
        match orientation {
            LayoutOrientation::Horizontal => self.horizontal_hugging_priority = priority,
            LayoutOrientation::Vertical => self.vertical_hugging_priority = priority,
        }
    }

    pub fn set_content_compression_resistance_priority(
        &mut self,
        priority: LayoutPriority,
        orientation: LayoutOrientation,
    ) {
        match orientation {
            LayoutOrientation::Horizontal => {
                self.horizontal_compression_resistance_priority = priority;
            }
            LayoutOrientation::Vertical => {
                self.vertical_compression_resistance_priority = priority;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView connect]`.
    pub fn connect(&mut self) {
        self.remove_observer(DISPLAYED_COLLECTION_CHANGED_NOTIFICATION);
        self.add_observer(DISPLAYED_COLLECTION_CHANGED_NOTIFICATION);
        self.data_source.disconnect();
        self.data_source.connect();
        self.update_header();
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView disconnect]`.
    pub fn disconnect(&mut self) {
        self.remove_observer(DISPLAYED_COLLECTION_CHANGED_NOTIFICATION);
        self.data_source.disconnect();
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView displayedCollectionChanged:]`.
    pub fn displayed_collection_changed(&mut self) {
        self.update_header();
        self.invalidate_intrinsic_content_size();
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView updateHeader]`.
    pub fn update_header(&mut self) {
        self.header_view.title = self
            .group_descriptor
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default();
        self.header_view.item_count = self.data_source.number_of_items_in_section(0);
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView openLibrary:]`.
    pub fn open_library(&mut self) {
        self.selected_library_segment = Some(LibrarySegmentType::Video);
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setGroupDescriptor:]`.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: LibraryMediaCollectionViewGroupDescriptor,
    ) {
        let is_horizontal = group_descriptor.is_horizontal_bar_collection_view;
        self.video_group = group_descriptor.group;
        self.data_source.group_descriptor = Some(group_descriptor.clone());
        self.group_descriptor = Some(group_descriptor);

        self.update_header();

        self.collection_view.collection_view_layout.scroll_direction = if is_horizontal {
            CollectionViewScrollDirection::Horizontal
        } else {
            CollectionViewScrollDirection::Vertical
        };
        self.scroll_view.scroll_self = is_horizontal;
        self.collection_view.delegate.dynamic_item_sizing = !is_horizontal;
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView setVideoGroup:]`.
    pub fn set_video_group(&mut self, group: MediaLibraryParentGroupType) {
        if self
            .group_descriptor
            .as_ref()
            .is_some_and(|descriptor| descriptor.group == group)
        {
            return;
        }

        let descriptor = LibraryMediaCollectionViewGroupDescriptor::from_library_group(group);
        self.set_group_descriptor(descriptor);
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView collectionViewFrameChanged:]`.
    ///
    /// Schedules an intrinsic content-size invalidation 100 ms after `now` when the notification
    /// originates from this container's collection view.
    pub fn collection_view_frame_changed(
        &mut self,
        is_own_collection_view: bool,
        now: VlcTick,
    ) {
        if !is_own_collection_view {
            return;
        }

        self.pending_intrinsic_recheck_at =
            Some(now.saturating_add(FRAME_CHANGE_INTRINSIC_RECHECK_DELAY));
    }

    /// Executes the scheduled post-frame-change `invalidateIntrinsicContentSize` when `now`
    /// reaches or passes the scheduled timestamp. Returns `true` if invalidation ran.
    pub fn poll_scheduled_intrinsic_recheck(&mut self, now: VlcTick) -> bool {
        if let Some(target_tick) = self.pending_intrinsic_recheck_at {
            if now >= target_tick {
                self.pending_intrinsic_recheck_at = None;
                self.invalidate_intrinsic_content_size();
                return true;
            }
        }
        false
    }

    /// Marks cached intrinsic content size as invalidated.
    pub fn invalidate_intrinsic_content_size(&mut self) {
        self.intrinsic_content_size_valid = false;
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView intrinsicContentSize]`.
    pub fn intrinsic_content_size(&mut self) -> Size {
        self.intrinsic_content_size_valid = true;

        let collection_view_content_size = self
            .collection_view
            .collection_view_layout
            .collection_view_content_size;
        let scroll_view_insets = self.scroll_view.content_insets;
        let collection_view_layout_inset =
            self.collection_view.collection_view_layout.section_inset;

        let insets_height =
            scroll_view_insets.vertical_total() + collection_view_layout_inset.vertical_total();
        let item_height = self.collection_view.delegate.static_item_size.height;
        let header_height = self.header_view.fitting_size.height + VLC_UI_MEDIUM_SPACING;
        let width = scroll_view_insets.horizontal_total()
            + collection_view_layout_inset.horizontal_total()
            + self.frame.size.width;

        if collection_view_content_size.height == 0.0 {
            self.last_log_message = Some(
                "Unable to provide accurate height for container -- providing rough size"
                    .to_string(),
            );
            let rough_value = item_height + insets_height + header_height;
            return Size::new(width, rough_value);
        }

        self.last_log_message = None;

        if self
            .group_descriptor
            .as_ref()
            .is_some_and(|d| d.is_horizontal_bar_collection_view)
        {
            let view_height = item_height + insets_height + VLC_UI_SMALL_SPACING + header_height;
            return Size::new(width, view_height);
        }

        Size::new(
            width,
            collection_view_content_size.height - VERTICAL_CONTAINER_HEIGHT_WORKAROUND_OFFSET
                + header_height,
        )
    }

    /// Mirrors `-[VLCLibraryHomeViewVideoGridContainerView presentLibraryItem:]`.
    ///
    /// Returns `true` if the item was found and selected/expanded in the collection view.
    pub fn present_library_item(&mut self, library_item: Option<&MediaLibraryItem>) -> bool {
        let Some(item) = library_item else {
            return false;
        };

        let Some(index_path) = self.data_source.index_path_for_library_item(item) else {
            return false;
        };

        self.collection_view.select_items_at_index_paths(
            vec![index_path],
            CollectionViewScrollPosition::CenteredVertically,
        );
        self.collection_view
            .collection_view_layout
            .expand_detail_section_at_index(index_path);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_configures_views_constraints_and_observers() {
        let view = VLCLibraryHomeViewVideoGridContainerView::new();

        assert!(view.collection_view.posts_frame_changed_notifications);
        assert!(view.collection_view.selectable);
        assert!(view.collection_view.allows_empty_selection);
        assert!(view.collection_view.allows_multiple_selection);
        assert_eq!(
            view.collection_view.delegate.items_aspect_ratio,
            LibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert_eq!(
            view.collection_view.delegate.static_item_size,
            DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE
        );
        assert!(view.scroll_view.scroll_parent_y);
        assert!(view.scroll_view.force_hide_vertical_scroller);
        assert_eq!(view.header_view.library_button_action, Some("openLibrary:"));
        assert_eq!(view.internal_constraints.len(), 7);
        assert!(view.data_source.is_setup);
        assert!(view.data_source.is_connected);
        assert!(
            view.registered_notifications
                .contains(&NS_VIEW_FRAME_DID_CHANGE_NOTIFICATION)
        );
        assert!(
            view.registered_notifications
                .contains(&DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
        );
    }

    #[test]
    fn set_video_group_updates_layout_scroll_and_header() {
        let mut view = VLCLibraryHomeViewVideoGridContainerView::new();
        view.data_source.items = vec![
            MediaLibraryItem::new(10, "Clip A"),
            MediaLibraryItem::new(20, "Clip B"),
        ];

        view.set_video_group(MediaLibraryParentGroupType::RecentVideos);
        assert_eq!(view.video_group, MediaLibraryParentGroupType::RecentVideos);
        assert_eq!(view.header_view.title, "Recents");
        assert_eq!(view.header_view.item_count, 2);
        assert_eq!(
            view.collection_view.collection_view_layout.scroll_direction,
            CollectionViewScrollDirection::Horizontal
        );
        assert!(view.scroll_view.scroll_self);
        assert!(!view.collection_view.delegate.dynamic_item_sizing);

        view.set_video_group(MediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(view.video_group, MediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(view.header_view.title, "Library");
        assert_eq!(
            view.collection_view.collection_view_layout.scroll_direction,
            CollectionViewScrollDirection::Vertical
        );
        assert!(!view.scroll_view.scroll_self);
        assert!(view.collection_view.delegate.dynamic_item_sizing);
    }

    #[test]
    fn intrinsic_content_size_handles_zero_horizontal_and_vertical_modes() {
        let mut view = VLCLibraryHomeViewVideoGridContainerView::new();
        view.frame = Rect::new(0.0, 0.0, 800.0, 600.0);
        view.header_view.fitting_size = Size::new(800.0, 24.0);
        view.scroll_view.content_insets = EdgeInsets::new(2.0, 4.0, 6.0, 8.0);
        view.collection_view.collection_view_layout.section_inset =
            EdgeInsets::new(1.0, 3.0, 5.0, 7.0);

        let expected_width = 4.0 + 8.0 + 3.0 + 7.0 + 800.0;
        let insets_height = 2.0 + 6.0 + 1.0 + 5.0;
        let header_height = 24.0 + VLC_UI_MEDIUM_SPACING;
        let item_height = DEFAULT_VIDEO_ITEM_COLLECTION_VIEW_ITEM_SIZE.height;

        // Zero content height fallback
        let rough = view.intrinsic_content_size();
        assert_eq!(rough.width, expected_width);
        assert!((rough.height - (item_height + insets_height + header_height)).abs() < 1e-9);
        assert!(view.last_log_message.is_some());

        // Horizontal bar mode
        view.set_video_group(MediaLibraryParentGroupType::RecentlyAddedVideos);
        view.collection_view
            .collection_view_layout
            .collection_view_content_size = Size::new(1200.0, 200.0);
        let horiz = view.intrinsic_content_size();
        assert_eq!(horiz.width, expected_width);
        assert!(
            (horiz.height - (item_height + insets_height + VLC_UI_SMALL_SPACING + header_height))
                .abs()
                < 1e-9
        );
        assert!(view.last_log_message.is_none());

        // Vertical full-height mode with 15pt workaround offset
        view.set_video_group(MediaLibraryParentGroupType::VideoLibrary);
        view.collection_view
            .collection_view_layout
            .collection_view_content_size = Size::new(800.0, 500.0);
        let vert = view.intrinsic_content_size();
        assert_eq!(vert.width, expected_width);
        assert!(
            (vert.height - (500.0 - VERTICAL_CONTAINER_HEIGHT_WORKAROUND_OFFSET + header_height))
                .abs()
                < 1e-9
        );
    }

    #[test]
    fn present_library_item_and_frame_change_recheck_and_open_library() {
        let mut view = VLCLibraryHomeViewVideoGridContainerView::new();
        let target = MediaLibraryItem::new(42, "Feature Film");
        let missing = MediaLibraryItem::new(99, "Absent");
        view.data_source.items = vec![MediaLibraryItem::new(7, "Intro"), target.clone()];

        assert!(!view.present_library_item(None));
        assert!(!view.present_library_item(Some(&missing)));
        assert!(view.present_library_item(Some(&target)));
        assert_eq!(
            view.collection_view.selected_index_paths,
            vec![IndexPath::new(0, 1)]
        );
        assert_eq!(
            view.collection_view.last_scroll_position,
            Some(CollectionViewScrollPosition::CenteredVertically)
        );
        assert_eq!(
            view.collection_view
                .collection_view_layout
                .expanded_detail_index_path,
            Some(IndexPath::new(0, 1))
        );

        view.open_library();
        assert_eq!(view.selected_library_segment, Some(LibrarySegmentType::Video));

        let t0: VlcTick = VLC_TICK_0 + vlc_tick_from_sec(1);
        view.collection_view_frame_changed(false, t0);
        assert!(view.pending_intrinsic_recheck_at.is_none());

        view.collection_view_frame_changed(true, t0);
        assert!(!view.poll_scheduled_intrinsic_recheck(t0 + vlc_tick_from_ms(99)));
        assert!(view.intrinsic_content_size_valid);
        assert!(view.poll_scheduled_intrinsic_recheck(t0 + vlc_tick_from_ms(100)));
        assert!(!view.intrinsic_content_size_valid);

        view.disconnect();
        assert!(!view.data_source.is_connected);
        assert!(
            !view.registered_notifications
                .contains(&DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
        );
    }
}
