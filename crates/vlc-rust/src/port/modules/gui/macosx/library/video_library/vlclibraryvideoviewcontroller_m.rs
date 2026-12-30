//! Pure-Rust port of `modules/gui/macosx/library/video-library/VLCLibraryVideoViewController.m`
//! from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!   / LGPL-2.1-or-later compatible MediaStrike pure-Rust port.

use std::collections::HashMap;

use crate::prelude::*;

/// Nib name for video library table cells (`VLCLibraryVideoTableCellView`).
pub const VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB: &str = "VLCLibraryVideoTableCellView";

/// Nib name for generic library table cells (`VLCLibraryTableCellView`).
pub const VLC_LIBRARY_TABLE_CELL_VIEW_NIB: &str = "VLCLibraryTableCellView";

/// Cell reuse identifier for video and movie table rows.
pub const VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCVideoLibraryTableViewCellIdentifier";

/// Cell reuse identifier for shows master table rows.
pub const VLC_SHOWS_MASTER_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCShowsMasterTableViewCellIdentifier";

/// Cell reuse identifier for show episode detail table rows.
pub const VLC_SHOW_EPISODE_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCShowEpisodeTableViewCellIdentifier";

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Supplementary section header identifier (`VLCLibrarySupplementaryElementViewIdentifier`).
pub const VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str =
    "VLCLibrarySupplementaryElementViewIdentifier";

/// Nib/class name for supplementary media item detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_CLASS: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailView";

/// Supplementary view kind for media item detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Supplementary view identifier for media item detail view.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Notification name emitted when the video media list is reset.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";

/// Notification name emitted when all library model caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Notification name emitted when a video media item is deleted.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelVideoMediaItemDeleted";

/// Notification name emitted when the video data source displayed collection changes.
pub const VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryVideoDataSourceDisplayedCollectionChangedNotification";

/// Suffix appended to model notifications for long-load start events (`VLCLongNotificationNameStartSuffix`).
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "LongLoadStart";

/// Suffix appended to model notifications for long-load finish events (`VLCLongNotificationNameFinishSuffix`).
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "LongLoadFinish";

/// Placeholder image width constraint constant (`182.f`).
pub const PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;

/// Placeholder image height constraint constant (`114.f`).
pub const PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;

/// Row height for video library table views (`VLCUIUnits.videoLibraryTableViewRowHeight`).
pub const VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 42.0;

/// Collection view item spacing (`VLCUIUnits.collectionViewItemSpacing == largeSpacing`).
pub const COLLECTION_VIEW_ITEM_SPACING: f64 = 16.0;

/// Default media item collection view item width (`VLCUIUnits.defaultMediaItemCollectionViewItemWidth`).
pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH: f64 = 214.0;

/// Video item image aspect ratio multiplier (`10.0 / 16.0`).
pub const VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER: f64 = 10.0 / 16.0;

/// Footer text height in collection view items (`smallSpacing * 3 + 16 * 2`).
pub const MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT: f64 = 44.0;

/// Default collection view section header reference size.
pub const DEFAULT_COLLECTION_VIEW_HEADER_SIZE: Size = Size {
    width: 240.0,
    height: 36.0,
};

/// Default window controls bar height (`VLCUIUnits.libraryWindowControlsBarHeight`).
pub const LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT: f64 = 48.0;

/// Default safe top inset when full-size content view is active.
pub const DEFAULT_LIBRARY_WINDOW_CONTENT_SAFE_TOP_INSET: f64 = 38.0;

/// Placeholder message shown when no videos exist in the library.
pub const PLACEHOLDER_VIDEO_MESSAGE: &str =
    "Your videos will appear here.\nGo to the Browse section to add videos you love.";

/// Builds the long-load start notification name for a base notification.
pub fn long_load_start_notification_name(base: &str) -> String {
    format!("{base}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}")
}

/// Builds the long-load finish notification name for a base notification.
pub fn long_load_finish_notification_name(base: &str) -> String {
    format!("{base}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}")
}

/// 2D size (`NSSize` / `CGSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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

/// Default video item collection view item size (`VLCUIUnits.defaultVideoItemCollectionViewItemSize`).
pub const fn default_video_item_collection_view_item_size() -> Size {
    let width = DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_WIDTH;
    let image_height = width * VIDEO_ITEM_COLLECTION_VIEW_IMAGE_VIEW_ASPECT_RATIO_MULTIPLIER;
    Size::new(
        width,
        image_height + MEDIA_ITEM_COLLECTION_VIEW_ITEM_FOOTER_TEXT_HEIGHT,
    )
}

/// Edge insets (`NSEdgeInsets`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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

/// Default collection view section insets (`VLCUIUnits.collectionViewSectionInsets`).
pub const fn default_collection_view_section_insets() -> EdgeInsets {
    EdgeInsets::new(
        COLLECTION_VIEW_ITEM_SPACING,
        COLLECTION_VIEW_ITEM_SPACING,
        COLLECTION_VIEW_ITEM_SPACING,
        COLLECTION_VIEW_ITEM_SPACING,
    )
}

/// Default library scroll view content insets (`VLCUIUnits.libraryViewScrollViewContentInsets`).
pub const fn default_library_view_scroll_view_content_insets(safe_top_inset: f64) -> EdgeInsets {
    let medium_spacing = 8.0;
    let large_spacing = 16.0;
    let controls_bar_padding = large_spacing * 2.0;
    EdgeInsets::new(
        medium_spacing + safe_top_inset,
        medium_spacing,
        LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + controls_bar_padding,
        medium_spacing,
    )
}

/// Default library scroll view scroller insets (`VLCUIUnits.libraryViewScrollViewScrollerInsets`).
pub const fn default_library_view_scroll_view_scroller_insets(safe_top_inset: f64) -> EdgeInsets {
    let content = default_library_view_scroll_view_content_insets(safe_top_inset);
    EdgeInsets::new(
        -content.top + safe_top_inset,
        -content.left,
        -content.bottom,
        -content.right,
    )
}

/// Library segment identifier (`VLCLibrarySegmentType` from `VLCLibrarySegment.h`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
#[repr(isize)]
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

/// Library view mode segment (`VLCLibraryViewModeSegment` from `VLCLibraryWindow.h`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum LibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum CollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Layout constraint attribute (`NSLayoutAttribute`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum LayoutConstraintAttribute {
    Width,
    Height,
    NotAnAttribute,
}

/// Layout constraint relation (`NSLayoutRelation`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum LayoutConstraintRelation {
    Equal,
}

/// Auto-layout constraint descriptor (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_item: String,
    pub first_attribute: LayoutConstraintAttribute,
    pub relation: LayoutConstraintRelation,
    pub second_item: Option<String>,
    pub second_attribute: LayoutConstraintAttribute,
    pub multiplier: f64,
    pub constant: f64,
}

/// Two-level collection view index path (`NSIndexPath`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Active data source kind managed by `VLCLibraryVideoViewController`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum DataSourceKind {
    Video,
    Shows,
    Movies,
}

/// Table view delegate role owned by `VLCLibraryVideoViewController`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum TableViewDelegateRole {
    VideoLibrary,
    ShowsMaster,
    ShowEpisode,
}

impl TableViewDelegateRole {
    pub const fn cell_view_identifier(self) -> &'static str {
        match self {
            Self::VideoLibrary => VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER,
            Self::ShowsMaster => VLC_SHOWS_MASTER_TABLE_VIEW_CELL_IDENTIFIER,
            Self::ShowEpisode => VLC_SHOW_EPISODE_TABLE_VIEW_CELL_IDENTIFIER,
        }
    }
}

/// Flow layout state (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewFlowLayoutState {
    pub header_reference_size: Size,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub section_inset: EdgeInsets,
}

impl Default for CollectionViewFlowLayoutState {
    fn default() -> Self {
        Self {
            header_reference_size: DEFAULT_COLLECTION_VIEW_HEADER_SIZE,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset: default_collection_view_section_insets(),
        }
    }
}

/// Collection view delegate state (`VLCLibraryContainerCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionViewDelegateState {
    pub items_aspect_ratio: CollectionViewItemAspectRatio,
    pub static_item_size: Size,
}

impl Default for CollectionViewDelegateState {
    fn default() -> Self {
        Self {
            items_aspect_ratio: CollectionViewItemAspectRatio::VideoItem,
            static_item_size: default_video_item_collection_view_item_size(),
        }
    }
}

/// Scroll view configuration (`NSScrollView`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewState {
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
    pub hidden: bool,
}

impl Default for ScrollViewState {
    fn default() -> Self {
        Self {
            automatically_adjusts_content_insets: true,
            content_insets: EdgeInsets::default(),
            scroller_insets: EdgeInsets::default(),
            hidden: false,
        }
    }
}

/// Table view configuration & selection state (`NSTableView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableViewState {
    pub row_height: f64,
    pub floats_group_rows: bool,
    pub registered_nibs: Vec<(String, String)>,
    pub data_source: Option<DataSourceKind>,
    pub target: Option<DataSourceKind>,
    pub delegate: Option<TableViewDelegateRole>,
    pub selected_rows: Vec<usize>,
    pub last_scrolled_row: Option<usize>,
}

/// Collection view configuration & selection state (`VLCLibraryCollectionView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CollectionViewState {
    pub layout_attached: bool,
    pub delegate_attached: bool,
    pub registered_item_classes: Vec<(String, String)>,
    pub registered_supplementary_classes: Vec<(String, String, String)>,
    pub registered_supplementary_nibs: Vec<(String, String, String)>,
    pub data_source: Option<DataSourceKind>,
    pub selected_items: Vec<IndexPath>,
    pub last_scrolled_items: Vec<IndexPath>,
}

/// State for `VLCLibraryVideoDataSource`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryVideoDataSourceState {
    pub connected: bool,
    pub table_view_bound: bool,
    pub collection_view_bound: bool,
    pub reload_count: usize,
    pub item_index_paths: HashMap<u64, IndexPath>,
    pub item_rows: HashMap<u64, usize>,
}

impl LibraryVideoDataSourceState {
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn index_path_for_library_item(&self, item_id: u64) -> Option<IndexPath> {
        self.item_index_paths.get(&item_id).copied()
    }

    pub fn row_for_library_item(&self, item_id: u64) -> Option<usize> {
        self.item_rows.get(&item_id).copied()
    }
}

/// State for `VLCLibraryShowsDataSource`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryShowsDataSourceState {
    pub connected: bool,
    pub collection_view_bound: bool,
    pub master_table_view_bound: bool,
    pub detail_table_view_bound: bool,
    pub reload_count: usize,
}

impl LibraryShowsDataSourceState {
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// State for `VLCLibraryMoviesDataSource`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryMoviesDataSourceState {
    pub connected: bool,
    pub table_view_bound: bool,
    pub collection_view_bound: bool,
    pub reload_count: usize,
}

impl LibraryMoviesDataSourceState {
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Snapshot of `VLCLibraryModel` counts and search filter used by view updates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryModelSnapshot {
    pub number_of_video_media: usize,
    pub number_of_shows: usize,
    pub number_of_movies: usize,
    pub filter_string: String,
}

/// Persistent view-mode preferences (`VLCLibraryWindowPersistentPreferences`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LibraryWindowPreferences {
    pub video_library_view_mode: LibraryViewModeSegment,
    pub shows_library_view_mode: LibraryViewModeSegment,
    pub movies_library_view_mode: LibraryViewModeSegment,
}

/// Current presented view state inside `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq)]
pub enum PresentedViewState {
    Unset,
    VideoLibraryPage {
        shows_page_title: bool,
        view_mode: LibraryViewModeSegment,
    },
    NoResultsMessage,
    Placeholder {
        image_name: String,
        constraints: Vec<LayoutConstraint>,
        message: String,
    },
}

/// State of the owning `VLCLibraryWindow` relevant to `VLCLibraryVideoViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub library_segment_type: LibrarySegmentType,
    pub embedded_video_playback_active: bool,
    pub target_view_showing_empty: bool,
    pub target_view_showing_video_library: bool,
    pub loading_overlay_visible: bool,
    pub safe_top_inset: f64,
    pub preferences: LibraryWindowPreferences,
    pub presented_view: PresentedViewState,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            library_segment_type: LibrarySegmentType::Video,
            embedded_video_playback_active: false,
            target_view_showing_empty: false,
            target_view_showing_video_library: false,
            loading_overlay_visible: false,
            safe_top_inset: DEFAULT_LIBRARY_WINDOW_CONTENT_SAFE_TOP_INSET,
            preferences: LibraryWindowPreferences::default(),
            presented_view: PresentedViewState::Unset,
        }
    }
}

/// Registered notification center observer entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationObserver {
    pub selector: String,
    pub name: String,
    pub object: Option<DataSourceKind>,
}

/// Pure-Rust representation of `VLCLibraryVideoViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryVideoViewController {
    pub connected: bool,
    pub video_library_view_bound: bool,
    pub video_library_collection_view_scroll_view: ScrollViewState,
    pub video_library_collection_view: CollectionViewState,
    pub video_library_split_view_hidden: bool,
    pub video_library_groups_table_view_scroll_view: ScrollViewState,
    pub video_library_groups_table_view: TableViewState,
    pub video_library_group_selection_table_view_scroll_view: ScrollViewState,
    pub video_library_group_selection_table_view: TableViewState,
    pub library_video_data_source: Option<LibraryVideoDataSourceState>,
    pub library_shows_data_source: Option<LibraryShowsDataSourceState>,
    pub library_movies_data_source: Option<LibraryMoviesDataSourceState>,
    pub video_library_table_view_delegate: TableViewDelegateRole,
    pub shows_master_table_view_delegate: TableViewDelegateRole,
    pub show_episode_table_view_delegate: TableViewDelegateRole,
    pub collection_view_delegate: CollectionViewDelegateState,
    pub collection_view_layout: CollectionViewFlowLayoutState,
    pub awaiting_presenting_library_item: Option<u64>,
    pub internal_placeholder_image_view_size_constraints: Vec<LayoutConstraint>,
    pub notification_observers: Vec<NotificationObserver>,
}

impl VlcLibraryVideoViewController {
    /// Initializes a new `VLCLibraryVideoViewController` bound to `library_window`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController initWithLibraryWindow:]`.
    pub fn new(library_window: &LibraryWindowState) -> Self {
        let mut controller = Self {
            connected: false,
            video_library_view_bound: false,
            video_library_collection_view_scroll_view: ScrollViewState::default(),
            video_library_collection_view: CollectionViewState::default(),
            video_library_split_view_hidden: false,
            video_library_groups_table_view_scroll_view: ScrollViewState::default(),
            video_library_groups_table_view: TableViewState::default(),
            video_library_group_selection_table_view_scroll_view: ScrollViewState::default(),
            video_library_group_selection_table_view: TableViewState::default(),
            library_video_data_source: None,
            library_shows_data_source: None,
            library_movies_data_source: None,
            video_library_table_view_delegate: TableViewDelegateRole::VideoLibrary,
            shows_master_table_view_delegate: TableViewDelegateRole::ShowsMaster,
            show_episode_table_view_delegate: TableViewDelegateRole::ShowEpisode,
            collection_view_delegate: CollectionViewDelegateState::default(),
            collection_view_layout: CollectionViewFlowLayoutState::default(),
            awaiting_presenting_library_item: None,
            internal_placeholder_image_view_size_constraints: Vec::new(),
            notification_observers: Vec::new(),
        };

        controller.setup_properties_from_library_window(library_window);
        controller.setup_table_view();
        controller.setup_collection_view();
        controller.setup_video_placeholder_view();
        controller.setup_video_library_views(library_window.safe_top_inset);
        controller.register_default_notifications();

        controller
    }

    fn register_default_notifications(&mut self) {
        self.add_observer("libraryModelUpdated:", VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET, None);
        self.add_observer("libraryModelUpdated:", VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, None);
        self.add_observer(
            "libraryModelUpdated:",
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            None,
        );

        let reset_start =
            long_load_start_notification_name(VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET);
        let reset_finish =
            long_load_finish_notification_name(VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET);
        let deleted_start =
            long_load_start_notification_name(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED);
        let deleted_finish =
            long_load_finish_notification_name(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED);

        self.add_observer("libraryModelLongLoadStarted:", reset_start, None);
        self.add_observer("libraryModelLongLoadFinished:", reset_finish, None);
        self.add_observer("libraryModelLongLoadStarted:", deleted_start, None);
        self.add_observer("libraryModelLongLoadFinished:", deleted_finish, None);
    }

    fn add_observer(
        &mut self,
        selector: impl Into<String>,
        name: impl Into<String>,
        object: Option<DataSourceKind>,
    ) {
        self.notification_observers.push(NotificationObserver {
            selector: selector.into(),
            name: name.into(),
            object,
        });
    }

    fn remove_observer(&mut self, name: &str, object: Option<DataSourceKind>) {
        self.notification_observers
            .retain(|obs| !(obs.name == name && obs.object == object));
    }

    /// Binds view references from `library_window`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupPropertiesFromLibraryWindow:]`.
    pub fn setup_properties_from_library_window(&mut self, _library_window: &LibraryWindowState) {
        self.video_library_view_bound = true;
    }

    /// Registers table cell nibs and disables floating group rows.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupTableView]`.
    pub fn setup_table_view(&mut self) {
        self.video_library_group_selection_table_view
            .registered_nibs
            .push((
                VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB.to_string(),
                VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
            ));
        self.video_library_groups_table_view.registered_nibs.push((
            VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB.to_string(),
            VLC_VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
        ));
        self.video_library_groups_table_view.registered_nibs.push((
            VLC_LIBRARY_TABLE_CELL_VIEW_NIB.to_string(),
            self.shows_master_table_view_delegate
                .cell_view_identifier()
                .to_string(),
        ));
        self.video_library_group_selection_table_view
            .registered_nibs
            .push((
                VLC_LIBRARY_VIDEO_TABLE_CELL_VIEW_NIB.to_string(),
                self.show_episode_table_view_delegate
                    .cell_view_identifier()
                    .to_string(),
            ));

        self.video_library_group_selection_table_view
            .floats_group_rows = false;
    }

    /// Allocates and wires `libraryVideoDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupVideoDataSource]`.
    pub fn setup_video_data_source(&mut self) {
        let state = LibraryVideoDataSourceState {
            connected: self.connected,
            table_view_bound: true,
            collection_view_bound: true,
            ..LibraryVideoDataSourceState::default()
        };
        self.library_video_data_source = Some(state);
    }

    /// Allocates and wires `libraryShowsDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupShowsDataSource]`.
    pub fn setup_shows_data_source(&mut self) {
        let state = LibraryShowsDataSourceState {
            connected: self.connected,
            collection_view_bound: true,
            master_table_view_bound: true,
            detail_table_view_bound: true,
            ..LibraryShowsDataSourceState::default()
        };
        self.library_shows_data_source = Some(state);
    }

    /// Allocates and wires `libraryMoviesDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupMoviesDataSource]`.
    pub fn setup_movies_data_source(&mut self) {
        let state = LibraryMoviesDataSourceState {
            connected: self.connected,
            table_view_bound: true,
            collection_view_bound: true,
            ..LibraryMoviesDataSourceState::default()
        };
        self.library_movies_data_source = Some(state);
    }

    /// Configures the collection view layout, delegate, item class, and supplementary views.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupCollectionView]`.
    pub fn setup_collection_view(&mut self) {
        self.collection_view_layout = CollectionViewFlowLayoutState {
            header_reference_size: DEFAULT_COLLECTION_VIEW_HEADER_SIZE,
            minimum_line_spacing: COLLECTION_VIEW_ITEM_SPACING,
            minimum_interitem_spacing: COLLECTION_VIEW_ITEM_SPACING,
            section_inset: default_collection_view_section_insets(),
        };
        self.video_library_collection_view.layout_attached = true;

        self.collection_view_delegate = CollectionViewDelegateState {
            items_aspect_ratio: CollectionViewItemAspectRatio::VideoItem,
            static_item_size: default_video_item_collection_view_item_size(),
        };
        self.video_library_collection_view.delegate_attached = true;

        self.video_library_collection_view
            .registered_item_classes
            .push((
                "VLCLibraryCollectionViewItem".to_string(),
                VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            ));

        self.video_library_collection_view
            .registered_supplementary_classes
            .push((
                "VLCLibraryCollectionViewSupplementaryElementView".to_string(),
                "NSCollectionElementKindSectionHeader".to_string(),
                VLC_LIBRARY_SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER.to_string(),
            ));

        self.video_library_collection_view
            .registered_supplementary_nibs
            .push((
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_CLASS.to_string(),
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND.to_string(),
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER
                    .to_string(),
            ));
    }

    /// Builds the fixed width (182pt) and height (114pt) placeholder image view constraints.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupVideoPlaceholderView]`.
    pub fn setup_video_placeholder_view(&mut self) {
        self.internal_placeholder_image_view_size_constraints = vec![
            LayoutConstraint {
                first_item: "placeholderImageView".to_string(),
                first_attribute: LayoutConstraintAttribute::Width,
                relation: LayoutConstraintRelation::Equal,
                second_item: None,
                second_attribute: LayoutConstraintAttribute::NotAnAttribute,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_WIDTH,
            },
            LayoutConstraint {
                first_item: "placeholderImageView".to_string(),
                first_attribute: LayoutConstraintAttribute::Height,
                relation: LayoutConstraintRelation::Equal,
                second_item: None,
                second_attribute: LayoutConstraintAttribute::NotAnAttribute,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_HEIGHT,
            },
        ];
    }

    /// Configures row height and scroll view insets for video library views.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController setupVideoLibraryViews]`.
    pub fn setup_video_library_views(&mut self, safe_top_inset: f64) {
        self.video_library_group_selection_table_view.row_height =
            VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT;

        let default_insets = default_library_view_scroll_view_content_insets(safe_top_inset);
        let scroller_insets = default_library_view_scroll_view_scroller_insets(safe_top_inset);

        self.video_library_collection_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.video_library_collection_view_scroll_view
            .content_insets = default_insets;
        self.video_library_collection_view_scroll_view
            .scroller_insets = scroller_insets;

        self.video_library_group_selection_table_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.video_library_group_selection_table_view_scroll_view
            .content_insets = default_insets;
        self.video_library_group_selection_table_view_scroll_view
            .scroller_insets = scroller_insets;
    }

    /// Disconnects and clears `libraryVideoDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController teardownVideoDataSource]`.
    pub fn teardown_video_data_source(&mut self) {
        if let Some(ds) = self.library_video_data_source.as_mut() {
            ds.disconnect();
            ds.table_view_bound = false;
            ds.collection_view_bound = false;
        }
        self.library_video_data_source = None;
    }

    /// Disconnects and clears `libraryShowsDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController teardownShowsDataSource]`.
    pub fn teardown_shows_data_source(&mut self) {
        if let Some(ds) = self.library_shows_data_source.as_mut() {
            ds.disconnect();
            ds.collection_view_bound = false;
            ds.master_table_view_bound = false;
            ds.detail_table_view_bound = false;
        }
        self.library_shows_data_source = None;
    }

    /// Disconnects and clears `libraryMoviesDataSource`.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController teardownMoviesDataSource]`.
    pub fn teardown_movies_data_source(&mut self) {
        if let Some(ds) = self.library_movies_data_source.as_mut() {
            ds.disconnect();
            ds.table_view_bound = false;
            ds.collection_view_bound = false;
        }
        self.library_movies_data_source = None;
    }

    /// Returns the placeholder image view size constraints.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController placeholderImageViewSizeConstraints]`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &self.internal_placeholder_image_view_size_constraints
    }

    /// Returns the active data source kind corresponding to the window's segment type.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController currentDataSource]` and
    /// `-[VLCLibraryVideoViewController currentConnectableDataSource]`.
    pub fn current_data_source(&self, library_window: &LibraryWindowState) -> Option<DataSourceKind> {
        match library_window.library_segment_type {
            LibrarySegmentType::Video => {
                self.library_video_data_source.as_ref().map(|_| DataSourceKind::Video)
            }
            LibrarySegmentType::ShowsVideoSub => {
                self.library_shows_data_source.as_ref().map(|_| DataSourceKind::Shows)
            }
            LibrarySegmentType::MoviesVideoSub => self
                .library_movies_data_source
                .as_ref()
                .map(|_| DataSourceKind::Movies),
            _ => None,
        }
    }

    /// Updates the presented view for the Videos segment.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController updatePresentedVideoLibraryView]`.
    pub fn update_presented_video_library_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.teardown_shows_data_source();
        self.teardown_movies_data_source();
        if self.library_video_data_source.is_none() {
            self.setup_video_data_source();
        }

        self.collection_view_layout.header_reference_size = DEFAULT_COLLECTION_VIEW_HEADER_SIZE;
        self.video_library_collection_view.data_source = Some(DataSourceKind::Video);

        self.video_library_group_selection_table_view.data_source = Some(DataSourceKind::Video);
        self.video_library_group_selection_table_view.target = Some(DataSourceKind::Video);
        self.video_library_group_selection_table_view.delegate =
            Some(self.video_library_table_view_delegate);

        if let Some(ds) = self.library_video_data_source.as_mut() {
            ds.reload_data();
        }

        if model.number_of_video_media > 0 {
            let mode = library_window.preferences.video_library_view_mode;
            self.present_video_library_view(library_window, mode)?;
        } else if !model.filter_string.is_empty() {
            library_window.presented_view = PresentedViewState::NoResultsMessage;
            library_window.target_view_showing_empty = false;
            library_window.target_view_showing_video_library = false;
        } else {
            self.present_placeholder_video_library_view(library_window);
        }

        Ok(())
    }

    /// Updates the presented view for the Shows sub-segment.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController updatePresentedShowsLibraryView]`.
    pub fn update_presented_shows_library_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.teardown_video_data_source();
        self.teardown_movies_data_source();
        if self.library_shows_data_source.is_none() {
            self.setup_shows_data_source();
        }

        self.collection_view_layout.header_reference_size = Size::ZERO;
        self.video_library_collection_view.data_source = Some(DataSourceKind::Shows);

        self.video_library_groups_table_view.data_source = Some(DataSourceKind::Shows);
        self.video_library_groups_table_view.target = Some(DataSourceKind::Shows);
        self.video_library_groups_table_view.delegate =
            Some(self.shows_master_table_view_delegate);

        self.video_library_group_selection_table_view.data_source = Some(DataSourceKind::Shows);
        self.video_library_group_selection_table_view.target = Some(DataSourceKind::Shows);
        self.video_library_group_selection_table_view.delegate =
            Some(self.show_episode_table_view_delegate);

        if let Some(ds) = self.library_shows_data_source.as_mut() {
            ds.reload_data();
        }

        if model.number_of_shows > 0 {
            let mode = library_window.preferences.shows_library_view_mode;
            self.present_video_library_view(library_window, mode)?;
        } else if !model.filter_string.is_empty() {
            library_window.presented_view = PresentedViewState::NoResultsMessage;
            library_window.target_view_showing_empty = false;
            library_window.target_view_showing_video_library = false;
        } else {
            self.present_placeholder_video_library_view(library_window);
        }

        Ok(())
    }

    /// Presents the video view (`presentVideoView`).
    pub fn present_video_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.update_presented_video_library_view(library_window, model)
    }

    /// Updates the presented view for the Movies sub-segment.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController updatePresentedMoviesLibraryView]`.
    pub fn update_presented_movies_library_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.teardown_video_data_source();
        self.teardown_shows_data_source();
        if self.library_movies_data_source.is_none() {
            self.setup_movies_data_source();
        }

        self.collection_view_layout.header_reference_size = DEFAULT_COLLECTION_VIEW_HEADER_SIZE;
        self.video_library_collection_view.data_source = Some(DataSourceKind::Movies);

        self.video_library_group_selection_table_view.data_source = Some(DataSourceKind::Movies);
        self.video_library_group_selection_table_view.target = Some(DataSourceKind::Movies);
        self.video_library_group_selection_table_view.delegate =
            Some(self.video_library_table_view_delegate);

        if let Some(ds) = self.library_movies_data_source.as_mut() {
            ds.reload_data();
        }

        if model.number_of_movies > 0 {
            let mode = library_window.preferences.movies_library_view_mode;
            self.present_video_library_view(library_window, mode)?;
        } else if !model.filter_string.is_empty() {
            library_window.presented_view = PresentedViewState::NoResultsMessage;
            library_window.target_view_showing_empty = false;
            library_window.target_view_showing_video_library = false;
        } else {
            self.present_placeholder_video_library_view(library_window);
        }

        Ok(())
    }

    /// Presents the movies view (`presentMoviesView`).
    pub fn present_movies_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.update_presented_movies_library_view(library_window, model)
    }

    /// Presents the shows view (`presentShowsView`).
    pub fn present_shows_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<()> {
        self.update_presented_shows_library_view(library_window, model)
    }

    /// Displays the empty placeholder video library view.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController presentPlaceholderVideoLibraryView]`.
    pub fn present_placeholder_video_library_view(&self, library_window: &mut LibraryWindowState) {
        library_window.presented_view = PresentedViewState::Placeholder {
            image_name: "VLCPlaceholderVideoImage".to_string(),
            constraints: self.internal_placeholder_image_view_size_constraints.clone(),
            message: PLACEHOLDER_VIDEO_MESSAGE.to_string(),
        };
        library_window.target_view_showing_empty = true;
        library_window.target_view_showing_video_library = false;
    }

    /// Displays the video library page in either grid or list view mode.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController presentVideoLibraryView:]`.
    pub fn present_video_library_view(
        &mut self,
        library_window: &mut LibraryWindowState,
        view_mode_segment: LibraryViewModeSegment,
    ) -> VlcResult<()> {
        let is_shows_segment =
            library_window.library_segment_type == LibrarySegmentType::ShowsVideoSub;

        match view_mode_segment {
            LibraryViewModeSegment::Grid => {
                self.video_library_split_view_hidden = true;
                self.video_library_collection_view_scroll_view.hidden = false;
            }
            LibraryViewModeSegment::List => {
                self.video_library_collection_view_scroll_view.hidden = true;
                self.video_library_split_view_hidden = false;
                if is_shows_segment {
                    // Shows uses the master/detail split view.
                    self.video_library_groups_table_view_scroll_view.hidden = false;
                } else {
                    // Videos and Movies use the single sectioned table.
                    self.video_library_groups_table_view_scroll_view.hidden = true;
                }
            }
            LibraryViewModeSegment::SmallestSentinel
            | LibraryViewModeSegment::LargestSentinel => {
                return Err(VlcError::InvalidArg(
                    "View mode must be grid or list mode".to_string(),
                ));
            }
        }

        library_window.presented_view = PresentedViewState::VideoLibraryPage {
            shows_page_title: false,
            view_mode: view_mode_segment,
        };
        library_window.target_view_showing_empty = false;
        library_window.target_view_showing_video_library = true;

        Ok(())
    }

    /// Handles `libraryModelUpdated:` notifications and refreshes the active segment if needed.
    ///
    /// Returns `Ok(true)` if an update was triggered, `Ok(false)` otherwise.
    pub fn library_model_updated(
        &mut self,
        library_window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<bool> {
        if library_window.embedded_video_playback_active {
            return Ok(false);
        }

        match library_window.library_segment_type {
            LibrarySegmentType::Video => {
                let video_count = model.number_of_video_media;
                let needs_empty_transition =
                    video_count == 0 && !library_window.target_view_showing_empty;
                let needs_library_transition =
                    video_count > 0 && !library_window.target_view_showing_video_library;
                if needs_empty_transition || needs_library_transition {
                    self.update_presented_video_library_view(library_window, model)?;
                    return Ok(true);
                }
            }
            LibrarySegmentType::ShowsVideoSub => {
                let shows_count = model.number_of_shows;
                let needs_empty_transition =
                    shows_count == 0 && !library_window.target_view_showing_empty;
                let needs_library_transition =
                    shows_count > 0 && !library_window.target_view_showing_video_library;
                if needs_empty_transition || needs_library_transition {
                    self.update_presented_shows_library_view(library_window, model)?;
                    return Ok(true);
                }
            }
            LibrarySegmentType::MoviesVideoSub => {
                let movies_count = model.number_of_movies;
                let needs_empty_transition =
                    movies_count == 0 && !library_window.target_view_showing_empty;
                let needs_library_transition =
                    movies_count > 0 && !library_window.target_view_showing_video_library;
                if needs_empty_transition || needs_library_transition {
                    self.update_presented_movies_library_view(library_window, model)?;
                    return Ok(true);
                }
            }
            _ => {}
        }

        Ok(false)
    }

    /// Completes pending item presentation in the collection view once its data source updates.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController presentLibraryItemWaitForCollectionViewDataSourceFinished:]`.
    pub fn present_library_item_wait_for_collection_view_data_source_finished(&mut self) {
        self.remove_observer(
            VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            Some(DataSourceKind::Video),
        );

        if let Some(item_id) = self.awaiting_presenting_library_item.take() {
            if let Some(ds) = self.library_video_data_source.as_ref() {
                if let Some(index_path) = ds.index_path_for_library_item(item_id) {
                    self.video_library_collection_view.selected_items = vec![index_path];
                    self.video_library_collection_view.last_scrolled_items = vec![index_path];
                }
            }
        }
    }

    /// Completes pending item presentation in the table view once its data source updates.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController presentLibraryItemWaitForTableViewDataSourceFinished:]`.
    pub fn present_library_item_wait_for_table_view_data_source_finished(&mut self) {
        self.remove_observer(
            VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            Some(DataSourceKind::Video),
        );

        if let Some(item_id) = self.awaiting_presenting_library_item.take() {
            if let Some(ds) = self.library_video_data_source.as_ref() {
                if let Some(row) = ds.row_for_library_item(item_id) {
                    self.video_library_group_selection_table_view.selected_rows = vec![row];
                    self.video_library_group_selection_table_view
                        .last_scrolled_row = Some(row);
                }
            }
        }
    }

    /// Queues presentation of a library item once the video data source finishes updating.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController presentLibraryItem:]`.
    pub fn present_library_item(
        &mut self,
        library_item_id: Option<u64>,
        library_window: &LibraryWindowState,
    ) -> VlcResult<()> {
        let Some(item_id) = library_item_id else {
            return Ok(());
        };

        self.awaiting_presenting_library_item = Some(item_id);

        match library_window.preferences.video_library_view_mode {
            LibraryViewModeSegment::Grid => {
                self.add_observer(
                    "presentLibraryItemWaitForCollectionViewDataSourceFinished:",
                    VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                    Some(DataSourceKind::Video),
                );
                Ok(())
            }
            LibraryViewModeSegment::List => {
                self.add_observer(
                    "presentLibraryItemWaitForTableViewDataSourceFinished:",
                    VLC_LIBRARY_VIDEO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                    Some(DataSourceKind::Video),
                );
                Ok(())
            }
            LibraryViewModeSegment::SmallestSentinel
            | LibraryViewModeSegment::LargestSentinel => Err(VlcError::InvalidArg(
                "View mode must be grid or list mode".to_string(),
            )),
        }
    }

    /// Disconnects the current data source and displays the loading overlay during a long load.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController libraryModelLongLoadStarted:]`.
    pub fn library_model_long_load_started(&mut self, library_window: &mut LibraryWindowState) {
        if self.connected {
            match self.current_data_source(library_window) {
                Some(DataSourceKind::Video) => {
                    if let Some(ds) = self.library_video_data_source.as_mut() {
                        ds.disconnect();
                    }
                }
                Some(DataSourceKind::Shows) => {
                    if let Some(ds) = self.library_shows_data_source.as_mut() {
                        ds.disconnect();
                    }
                }
                Some(DataSourceKind::Movies) => {
                    if let Some(ds) = self.library_movies_data_source.as_mut() {
                        ds.disconnect();
                    }
                }
                None => {}
            }
        }
        library_window.loading_overlay_visible = true;
    }

    /// Reconnects the current data source and hides the loading overlay after a long load.
    ///
    /// Mirrors `-[VLCLibraryVideoViewController libraryModelLongLoadFinished:]`.
    pub fn library_model_long_load_finished(&mut self, library_window: &mut LibraryWindowState) {
        if self.connected {
            match self.current_data_source(library_window) {
                Some(DataSourceKind::Video) => {
                    if let Some(ds) = self.library_video_data_source.as_mut() {
                        ds.connect();
                    }
                }
                Some(DataSourceKind::Shows) => {
                    if let Some(ds) = self.library_shows_data_source.as_mut() {
                        ds.connect();
                    }
                }
                Some(DataSourceKind::Movies) => {
                    if let Some(ds) = self.library_movies_data_source.as_mut() {
                        ds.connect();
                    }
                }
                None => {}
            }
        }
        library_window.loading_overlay_visible = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initialization_registers_constraints_views_and_observers() {
        let window = LibraryWindowState::default();
        let ctrl = VlcLibraryVideoViewController::new(&window);

        assert!(ctrl.video_library_view_bound);
        assert!(!ctrl.video_library_group_selection_table_view.floats_group_rows);
        assert_eq!(
            ctrl.video_library_group_selection_table_view.row_height,
            VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT
        );
        assert!(!ctrl
            .video_library_collection_view_scroll_view
            .automatically_adjusts_content_insets);
        assert!(!ctrl
            .video_library_group_selection_table_view_scroll_view
            .automatically_adjusts_content_insets);

        let constraints = ctrl.placeholder_image_view_size_constraints();
        assert_eq!(constraints.len(), 2);
        assert_eq!(constraints[0].first_attribute, LayoutConstraintAttribute::Width);
        assert_eq!(constraints[0].constant, PLACEHOLDER_IMAGE_WIDTH);
        assert_eq!(constraints[1].first_attribute, LayoutConstraintAttribute::Height);
        assert_eq!(constraints[1].constant, PLACEHOLDER_IMAGE_HEIGHT);

        // 3 model update observers + 4 long-load observers
        assert_eq!(ctrl.notification_observers.len(), 7);
        assert_eq!(
            ctrl.collection_view_delegate.static_item_size,
            default_video_item_collection_view_item_size()
        );
    }

    #[test]
    fn test_present_views_and_split_visibility_by_segment_and_mode() {
        let mut window = LibraryWindowState {
            library_segment_type: LibrarySegmentType::ShowsVideoSub,
            preferences: LibraryWindowPreferences {
                shows_library_view_mode: LibraryViewModeSegment::List,
                ..LibraryWindowPreferences::default()
            },
            ..LibraryWindowState::default()
        };
        let mut ctrl = VlcLibraryVideoViewController::new(&window);
        let model = LibraryModelSnapshot {
            number_of_shows: 3,
            ..LibraryModelSnapshot::default()
        };

        ctrl.present_shows_view(&mut window, &model).unwrap();
        assert_eq!(ctrl.current_data_source(&window), Some(DataSourceKind::Shows));
        assert!(ctrl.library_video_data_source.is_none());
        assert!(ctrl.library_movies_data_source.is_none());
        assert_eq!(ctrl.collection_view_layout.header_reference_size, Size::ZERO);
        assert!(ctrl.video_library_collection_view_scroll_view.hidden);
        assert!(!ctrl.video_library_split_view_hidden);
        assert!(!ctrl.video_library_groups_table_view_scroll_view.hidden);

        // Switching to Movies in List mode hides the master groups table.
        window.library_segment_type = LibrarySegmentType::MoviesVideoSub;
        window.preferences.movies_library_view_mode = LibraryViewModeSegment::List;
        let movies_model = LibraryModelSnapshot {
            number_of_movies: 5,
            ..LibraryModelSnapshot::default()
        };
        ctrl.present_movies_view(&mut window, &movies_model).unwrap();
        assert_eq!(ctrl.current_data_source(&window), Some(DataSourceKind::Movies));
        assert!(ctrl.library_shows_data_source.is_none());
        assert!(!ctrl.video_library_split_view_hidden);
        assert!(ctrl.video_library_groups_table_view_scroll_view.hidden);
    }

    #[test]
    fn test_empty_filter_vs_placeholder_and_model_updated_guard() {
        let mut window = LibraryWindowState {
            library_segment_type: LibrarySegmentType::Video,
            ..LibraryWindowState::default()
        };
        let mut ctrl = VlcLibraryVideoViewController::new(&window);

        let filtered_empty = LibraryModelSnapshot {
            number_of_video_media: 0,
            filter_string: "nonexistent".to_string(),
            ..LibraryModelSnapshot::default()
        };
        ctrl.present_video_view(&mut window, &filtered_empty).unwrap();
        assert_eq!(window.presented_view, PresentedViewState::NoResultsMessage);

        let unfiltered_empty = LibraryModelSnapshot::default();
        assert!(ctrl.library_model_updated(&mut window, &unfiltered_empty).unwrap());
        assert!(matches!(
            window.presented_view,
            PresentedViewState::Placeholder { ref message, .. }
                if message == PLACEHOLDER_VIDEO_MESSAGE
        ));

        // Embedded playback blocks model-triggered view transitions.
        window.embedded_video_playback_active = true;
        let populated = LibraryModelSnapshot {
            number_of_video_media: 2,
            ..LibraryModelSnapshot::default()
        };
        assert!(!ctrl.library_model_updated(&mut window, &populated).unwrap());
    }

    #[test]
    fn test_present_library_item_and_long_load_lifecycle() {
        let mut window = LibraryWindowState {
            library_segment_type: LibrarySegmentType::Video,
            preferences: LibraryWindowPreferences {
                video_library_view_mode: LibraryViewModeSegment::Grid,
                ..LibraryWindowPreferences::default()
            },
            ..LibraryWindowState::default()
        };
        let mut ctrl = VlcLibraryVideoViewController::new(&window);
        ctrl.connected = true;
        ctrl.setup_video_data_source();
        if let Some(ds) = ctrl.library_video_data_source.as_mut() {
            ds.item_index_paths.insert(42, IndexPath::new(1, 3));
            ds.item_rows.insert(42, 7);
        }

        ctrl.present_library_item(Some(42), &window).unwrap();
        assert_eq!(ctrl.awaiting_presenting_library_item, Some(42));
        ctrl.present_library_item_wait_for_collection_view_data_source_finished();
        assert_eq!(ctrl.awaiting_presenting_library_item, None);
        assert_eq!(
            ctrl.video_library_collection_view.selected_items,
            vec![IndexPath::new(1, 3)]
        );

        // Long load disconnects while connected and toggles overlay.
        ctrl.library_model_long_load_started(&mut window);
        assert!(window.loading_overlay_visible);
        assert!(!ctrl.library_video_data_source.as_ref().unwrap().connected);

        ctrl.library_model_long_load_finished(&mut window);
        assert!(!window.loading_overlay_visible);
        assert!(ctrl.library_video_data_source.as_ref().unwrap().connected);

        // Sentinel view mode returns InvalidArg instead of panicking.
        let err = ctrl
            .present_video_library_view(&mut window, LibraryViewModeSegment::LargestSentinel)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
