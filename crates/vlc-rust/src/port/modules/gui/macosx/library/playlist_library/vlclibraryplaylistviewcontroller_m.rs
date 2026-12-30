//! Pure-Rust port of `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistViewController.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/playlist-library/VLCLibraryPlaylistViewController.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VideoLAN LGPL-2.1-or-later core primitives.

use std::collections::HashMap;

use crate::prelude::*;

/// Notification name posted when playlists are added or reset (`VLCLibraryModelPlaylistAdded`).
pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str = "VLCLibraryModelPlaylistAdded";
/// Notification name posted when all library caches are dropped (`VLCLibraryModelAllCachesDropped`).
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
/// Notification name posted when a playlist is deleted (`VLCLibraryModelPlaylistDeleted`).
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str = "VLCLibraryModelPlaylistDeleted";

/// Suffix appended to notification names for long-load start notifications (`VLCLongNotificationNameStartSuffix`).
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";
/// Suffix appended to notification names for long-load finish notifications (`VLCLongNotificationNameFinishSuffix`).
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";

/// Master table column identifier (`@"playlists"`).
pub const MASTER_TABLE_COLUMN_IDENTIFIER: &str = "playlists";
/// Detail table column identifier (`@"selectedPlaylist"`).
pub const DETAIL_TABLE_COLUMN_IDENTIFIER: &str = "selectedPlaylist";
/// Table view cell reuse identifier (`@"VLCLibraryTableViewCellIdentifier"`).
pub const LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str = "VLCLibraryTableViewCellIdentifier";
/// Table cell view nib class name (`NSStringFromClass(VLCLibraryTableCellView.class)`).
pub const LIBRARY_TABLE_CELL_VIEW_NIB_NAME: &str = "VLCLibraryTableCellView";
/// Drag-and-drop UTI for media library items (`VLCMediaLibraryMediaItemUTI`).
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";
/// Placeholder image identifier (`NSImage.VLCPlaceholderGroupImage`).
pub const VLC_PLACEHOLDER_GROUP_IMAGE_NAME: &str = "VLCPlaceholderGroupImage";

/// View identifier for the playlist library container (`libraryView`).
pub const PLAYLIST_LIBRARY_VIEW_ID: &str = "playlistLibraryView";
/// View identifier for the playlist collection view (`collectionView`).
pub const PLAYLIST_COLLECTION_VIEW_ID: &str = "playlistCollectionView";
/// View identifier for the collection scroll view (`collectionViewScrollView`).
pub const PLAYLIST_COLLECTION_SCROLL_VIEW_ID: &str = "playlistCollectionViewScrollView";
/// View identifier for the master playlists table (`masterTableView`).
pub const PLAYLIST_MASTER_TABLE_VIEW_ID: &str = "playlistMasterTableView";
/// View identifier for the detail tracks table (`detailTableView`).
pub const PLAYLIST_DETAIL_TABLE_VIEW_ID: &str = "playlistDetailTableView";
/// View identifier for the master table scroll view (`masterTableViewScrollView`).
pub const PLAYLIST_MASTER_SCROLL_VIEW_ID: &str = "playlistMasterTableViewScrollView";
/// View identifier for the detail table scroll view (`detailTableViewScrollView`).
pub const PLAYLIST_DETAIL_SCROLL_VIEW_ID: &str = "playlistDetailTableViewScrollView";
/// View identifier for the placeholder image view (`libraryWindow.placeholderImageView`).
pub const PLACEHOLDER_IMAGE_VIEW_ID: &str = "placeholderImageView";

/// Placeholder image width constraint constant (`149.f`).
pub const PLACEHOLDER_IMAGE_VIEW_WIDTH: f64 = 149.0;
/// Placeholder image height constraint constant (`149.f`).
pub const PLACEHOLDER_IMAGE_VIEW_HEIGHT: f64 = 149.0;
/// Standard medium table view row height (`VLCUIUnits.mediumTableViewRowHeight`).
pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;

/// Playlist type filter (`enum vlc_ml_playlist_type_t` from `vlc_media_library.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlPlaylistType {
    /// Playlist containing any kind of tracks (`VLC_ML_PLAYLIST_TYPE_ALL`).
    #[default]
    All = 0,
    /// Playlist containing at least one audio track (`VLC_ML_PLAYLIST_TYPE_AUDIO`).
    Audio = 1,
    /// Playlist containing at least one video track (`VLC_ML_PLAYLIST_TYPE_VIDEO`).
    Video = 2,
    /// Playlist containing audio tracks only (`VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY`).
    AudioOnly = 3,
    /// Playlist containing video tracks only (`VLC_ML_PLAYLIST_TYPE_VIDEO_ONLY`).
    VideoOnly = 4,
}

/// Library view mode segment (`VLCLibraryViewModeSegment` from `VLCLibraryWindow.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Library sidebar/toolbar segment type (`VLCLibrarySegmentType` from `VLCLibrarySegment.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
    #[default]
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
    /// Returns whether this segment corresponds to one of the playlist library views
    /// (`VLCLibraryPlaylistsSegmentType`, `VLCLibraryPlaylistsMusicOnlyPlaylistsSubSegmentType`,
    /// or `VLCLibraryPlaylistsVideoOnlyPlaylistsSubSegmentType`).
    pub const fn is_playlist_segment(self) -> bool {
        matches!(
            self,
            Self::Playlists | Self::PlaylistsMusicOnlySub | Self::PlaylistsVideoOnlySub
        )
    }
}

/// Auto Layout attribute mirrored from `NSLayoutAttribute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutAttribute {
    Width,
    Height,
    NotAnAttribute,
}

/// Auto Layout relation mirrored from `NSLayoutRelation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutRelation {
    Equal,
}

/// Declarative Auto Layout constraint (`NSLayoutConstraint`).
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintSpec {
    pub item: String,
    pub attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub to_item: Option<String>,
    pub second_attribute: LayoutAttribute,
    pub multiplier: f64,
    pub constant: f64,
}

/// Split view divider style (`NSSplitViewDividerStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SplitViewDividerStyle {
    #[default]
    Thin,
}

/// Observed notification registration record matching `NSNotificationCenter` observers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    pub name: String,
    pub handler: NotificationHandlerKind,
}

/// Selector target kind registered by `initWithLibraryWindow:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NotificationHandlerKind {
    LibraryModelUpdated,
    LibraryModelPlaylistDeleted,
    LibraryModelLongLoadStarted,
    LibraryModelLongLoadFinished,
}

/// Representation of `VLCLibraryCollectionView` configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionViewState {
    pub id: String,
    pub delegate_attached: bool,
    pub standard_flow_layout: bool,
    pub selectable: bool,
    pub allows_multiple_selection: bool,
    pub allows_empty_selection: bool,
}

/// Representation of an `NSScrollView` wrapper around a document view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrollViewState {
    pub id: String,
    pub document_view_id: String,
    pub is_detail_scroll_view: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constraints_fill_superview: bool,
    pub hidden: bool,
}

/// Representation of an `NSTableColumn` attached to a table view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumnSpec {
    pub identifier: String,
    pub has_custom_header_cell: bool,
}

/// Representation of `VLCLibraryTableView` configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewState {
    pub id: String,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub columns: Vec<TableColumnSpec>,
    pub registered_nib_name: Option<String>,
    pub registered_cell_identifier: Option<String>,
    pub has_header_view: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub dragged_types: Vec<String>,
    pub row_height: f64,
    pub delegate_attached: bool,
    pub data_source_attached: bool,
}

/// Representation of `VLCLibraryHeaderView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryHeaderViewState {
    pub padded: bool,
    pub hides_title: bool,
    pub represented_item_title: Option<String>,
    pub fallback_title: Option<String>,
    pub fallback_detail: Option<String>,
}

impl LibraryHeaderViewState {
    /// Creates a padded header view (`[VLCLibraryHeaderView paddedHeaderView]`).
    pub fn padded_header_view() -> Self {
        Self {
            padded: true,
            ..Self::default()
        }
    }

    /// Updates header metadata (`updateWithRepresentedItem:fallbackTitle:fallbackDetail:`).
    pub fn update(
        &mut self,
        represented_item_title: Option<&str>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        self.represented_item_title = represented_item_title.map(str::to_owned);
        self.fallback_title = fallback_title.map(str::to_owned);
        self.fallback_detail = fallback_detail.map(str::to_owned);
    }
}

/// Representation of `NSSplitView` and `VLCLibraryTwoPaneSplitViewDelegate` state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitViewState {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constraints_fill_superview: bool,
    pub vertical: bool,
    pub divider_style: SplitViewDividerStyle,
    pub delegate_attached: bool,
    pub arranged_subviews: Vec<String>,
    pub hidden: bool,
    pub split_reset_count: u64,
}

/// Representation of `NSView` container holding collection and split views.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryContainerViewState {
    pub id: String,
    pub subviews: Vec<String>,
}

/// Representation of `VLCLibraryPlaylistDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaylistDataSourceState {
    pub playlist_type: VlcMlPlaylistType,
    pub collection_views: Vec<String>,
    pub header_delegate_attached: bool,
    pub master_table_attached: bool,
    pub detail_table_attached: bool,
    pub connected: bool,
    pub reload_count: u64,
    pub header_update_count: u64,
    pub parent_item_display_string: Option<String>,
}

impl PlaylistDataSourceState {
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    pub fn update_header_for_master_selection(&mut self) {
        self.header_update_count = self.header_update_count.saturating_add(1);
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Placeholder view configuration sent to `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderPresentation {
    pub image_name: String,
    pub constraints: Vec<LayoutConstraintSpec>,
    pub message: String,
}

/// Page configuration sent to `displayLibraryPage:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPageSpec {
    pub view_id: String,
    pub shows_page_title: bool,
}

/// Snapshot of `VLCLibraryModel` state queried by `VLCLibraryPlaylistViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryModelSnapshot {
    pub playlist_counts: HashMap<VlcMlPlaylistType, usize>,
    pub filter_string: String,
}

impl LibraryModelSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_number_of_playlists(&mut self, playlist_type: VlcMlPlaylistType, count: usize) {
        self.playlist_counts.insert(playlist_type, count);
    }

    pub fn number_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> usize {
        self.playlist_counts.get(&playlist_type).copied().unwrap_or(0)
    }
}

/// Window state representing `VLCLibraryWindow` interactions and persistent view preferences.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub library_segment_type: VlcLibrarySegmentType,
    pub playlist_library_view_mode: VlcLibraryViewModeSegment,
    pub embedded_video_playback_active: bool,
    pub loading_overlay_visible: bool,
    pub empty_library_view_visible: bool,
    pub collection_scroll_view_in_target: bool,
    pub no_results_message_displayed: bool,
    pub displayed_placeholder: Option<PlaceholderPresentation>,
    pub displayed_page: Option<LibraryPageSpec>,
    pub toolbar_section_title_updates: u64,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            library_segment_type: VlcLibrarySegmentType::Playlists,
            playlist_library_view_mode: VlcLibraryViewModeSegment::Grid,
            embedded_video_playback_active: false,
            loading_overlay_visible: false,
            empty_library_view_visible: false,
            collection_scroll_view_in_target: false,
            no_results_message_displayed: false,
            displayed_placeholder: None,
            displayed_page: None,
            toolbar_section_title_updates: 0,
        }
    }
}

impl LibraryWindowState {
    pub fn display_library_placeholder_view(
        &mut self,
        image_name: &str,
        constraints: Vec<LayoutConstraintSpec>,
        message: &str,
    ) -> PlaceholderPresentation {
        let presentation = PlaceholderPresentation {
            image_name: image_name.to_owned(),
            constraints,
            message: message.to_owned(),
        };
        self.displayed_placeholder = Some(presentation.clone());
        self.empty_library_view_visible = true;
        self.collection_scroll_view_in_target = false;
        self.no_results_message_displayed = false;
        presentation
    }

    pub fn display_library_page(&mut self, page: LibraryPageSpec, list_view_hidden: bool) {
        self.displayed_page = Some(page);
        self.displayed_placeholder = None;
        self.empty_library_view_visible = false;
        self.no_results_message_displayed = false;
        self.collection_scroll_view_in_target = list_view_hidden;
    }

    pub fn display_no_results_message(&mut self) {
        self.no_results_message_displayed = true;
        self.displayed_placeholder = None;
        self.empty_library_view_visible = false;
    }

    pub fn update_library_toolbar_section_title(&mut self) {
        self.toolbar_section_title_updates = self.toolbar_section_title_updates.saturating_add(1);
    }

    pub fn show_loading_overlay(&mut self) {
        self.loading_overlay_visible = true;
    }

    pub fn hide_loading_overlay(&mut self) {
        self.loading_overlay_visible = false;
    }
}

/// Outcome of presenting or refreshing the playlist library view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PresentedViewAction {
    PresentedPlaylistLibraryView,
    DisplayedNoResultsMessage,
    PresentedPlaceholderView,
}

/// Returns the derived long-load start notification name for playlist additions/resets.
pub fn playlist_list_reset_long_load_start_notification() -> String {
    format!("{VLC_LIBRARY_MODEL_PLAYLIST_ADDED}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}")
}

/// Returns the derived long-load finish notification name for playlist additions/resets.
pub fn playlist_list_reset_long_load_finish_notification() -> String {
    format!("{VLC_LIBRARY_MODEL_PLAYLIST_ADDED}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}")
}

/// Returns the derived long-load start notification name for playlist deletions.
pub fn playlist_deleted_long_load_start_notification() -> String {
    format!("{VLC_LIBRARY_MODEL_PLAYLIST_DELETED}{VLC_LONG_NOTIFICATION_NAME_START_SUFFIX}")
}

/// Returns the derived long-load finish notification name for playlist deletions.
pub fn playlist_deleted_long_load_finish_notification() -> String {
    format!("{VLC_LIBRARY_MODEL_PLAYLIST_DELETED}{VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX}")
}

/// Returns the localized placeholder string for a given `vlc_ml_playlist_type_t`.
pub const fn placeholder_message_for_playlist_type(playlist_type: VlcMlPlaylistType) -> &'static str {
    match playlist_type {
        VlcMlPlaylistType::All => {
            "Your playlists will appear here.\nGo to the Browse section to add playlists you love."
        }
        VlcMlPlaylistType::Audio | VlcMlPlaylistType::AudioOnly => {
            "Your music playlists will appear here.\nGo to the Browse section to add playlists you love."
        }
        VlcMlPlaylistType::Video | VlcMlPlaylistType::VideoOnly => {
            "Your video playlists will appear here.\nGo to the Browse section to add playlists you love."
        }
    }
}

/// Pure-Rust representation of `VLCLibraryPlaylistViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryPlaylistViewController {
    pub connected: bool,
    pub library_view: LibraryContainerViewState,
    pub list_view_split_view: SplitViewState,
    pub master_table_view_scroll_view: ScrollViewState,
    pub master_table_view: TableViewState,
    pub detail_table_view_scroll_view: ScrollViewState,
    pub detail_table_view: TableViewState,
    pub collection_view_scroll_view: ScrollViewState,
    pub collection_view: CollectionViewState,
    pub data_source: PlaylistDataSourceState,
    pub detail_table_header_view: LibraryHeaderViewState,
    internal_placeholder_image_view_size_constraints: Vec<LayoutConstraintSpec>,
    observers: Vec<NotificationObserver>,
}

impl VlcLibraryPlaylistViewController {
    /// Mirrors `-[VLCLibraryPlaylistViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window() -> Self {
        let mut controller = Self {
            connected: false,
            library_view: LibraryContainerViewState {
                id: PLAYLIST_LIBRARY_VIEW_ID.to_owned(),
                subviews: Vec::new(),
            },
            list_view_split_view: SplitViewState {
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
                vertical: false,
                divider_style: SplitViewDividerStyle::Thin,
                delegate_attached: true,
                arranged_subviews: Vec::new(),
                hidden: false,
                split_reset_count: 0,
            },
            master_table_view_scroll_view: ScrollViewState {
                id: PLAYLIST_MASTER_SCROLL_VIEW_ID.to_owned(),
                document_view_id: PLAYLIST_MASTER_TABLE_VIEW_ID.to_owned(),
                is_detail_scroll_view: false,
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
                hidden: false,
            },
            master_table_view: TableViewState {
                id: PLAYLIST_MASTER_TABLE_VIEW_ID.to_owned(),
                translates_autoresizing_mask_into_constraints: true,
                columns: Vec::new(),
                registered_nib_name: None,
                registered_cell_identifier: None,
                has_header_view: true,
                allows_empty_selection: true,
                allows_multiple_selection: false,
                dragged_types: Vec::new(),
                row_height: 0.0,
                delegate_attached: false,
                data_source_attached: false,
            },
            detail_table_view_scroll_view: ScrollViewState {
                id: PLAYLIST_DETAIL_SCROLL_VIEW_ID.to_owned(),
                document_view_id: PLAYLIST_DETAIL_TABLE_VIEW_ID.to_owned(),
                is_detail_scroll_view: true,
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
                hidden: false,
            },
            detail_table_view: TableViewState {
                id: PLAYLIST_DETAIL_TABLE_VIEW_ID.to_owned(),
                translates_autoresizing_mask_into_constraints: true,
                columns: Vec::new(),
                registered_nib_name: None,
                registered_cell_identifier: None,
                has_header_view: false,
                allows_empty_selection: true,
                allows_multiple_selection: false,
                dragged_types: Vec::new(),
                row_height: 0.0,
                delegate_attached: false,
                data_source_attached: false,
            },
            collection_view_scroll_view: ScrollViewState {
                id: PLAYLIST_COLLECTION_SCROLL_VIEW_ID.to_owned(),
                document_view_id: PLAYLIST_COLLECTION_VIEW_ID.to_owned(),
                is_detail_scroll_view: false,
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
                hidden: false,
            },
            collection_view: CollectionViewState {
                id: PLAYLIST_COLLECTION_VIEW_ID.to_owned(),
                delegate_attached: false,
                standard_flow_layout: false,
                selectable: false,
                allows_multiple_selection: false,
                allows_empty_selection: false,
            },
            data_source: PlaylistDataSourceState::default(),
            detail_table_header_view: LibraryHeaderViewState::default(),
            internal_placeholder_image_view_size_constraints: Vec::new(),
            observers: Vec::new(),
        };

        controller.setup_playlist_collection_view();
        controller.setup_playlist_table_view();
        controller.setup_playlist_library_container_view();
        controller.setup_playlist_placeholder_view();
        controller.register_notification_observers();

        controller
    }

    fn register_notification_observers(&mut self) {
        self.observers = vec![
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_PLAYLIST_ADDED.to_owned(),
                handler: NotificationHandlerKind::LibraryModelUpdated,
            },
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED.to_owned(),
                handler: NotificationHandlerKind::LibraryModelUpdated,
            },
            NotificationObserver {
                name: VLC_LIBRARY_MODEL_PLAYLIST_DELETED.to_owned(),
                handler: NotificationHandlerKind::LibraryModelPlaylistDeleted,
            },
            NotificationObserver {
                name: playlist_list_reset_long_load_start_notification(),
                handler: NotificationHandlerKind::LibraryModelLongLoadStarted,
            },
            NotificationObserver {
                name: playlist_list_reset_long_load_finish_notification(),
                handler: NotificationHandlerKind::LibraryModelLongLoadFinished,
            },
            NotificationObserver {
                name: playlist_deleted_long_load_start_notification(),
                handler: NotificationHandlerKind::LibraryModelLongLoadStarted,
            },
            NotificationObserver {
                name: playlist_deleted_long_load_finish_notification(),
                handler: NotificationHandlerKind::LibraryModelLongLoadFinished,
            },
        ];
    }

    /// Returns the registered `NSNotificationCenter` observer descriptors.
    pub fn notification_observers(&self) -> &[NotificationObserver] {
        &self.observers
    }

    /// Connects the controller and underlying data source to model notifications.
    pub fn connect(&mut self) {
        self.connected = true;
        self.data_source.connect();
    }

    /// Disconnects the controller and underlying data source from model notifications.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.data_source.disconnect();
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController setupPlaylistCollectionView]`.
    pub fn setup_playlist_collection_view(&mut self) {
        self.library_view = LibraryContainerViewState {
            id: PLAYLIST_LIBRARY_VIEW_ID.to_owned(),
            subviews: Vec::new(),
        };
        self.collection_view = CollectionViewState {
            id: PLAYLIST_COLLECTION_VIEW_ID.to_owned(),
            delegate_attached: true,
            standard_flow_layout: true,
            selectable: true,
            allows_multiple_selection: true,
            allows_empty_selection: true,
        };
        self.collection_view_scroll_view = ScrollViewState {
            id: PLAYLIST_COLLECTION_SCROLL_VIEW_ID.to_owned(),
            document_view_id: PLAYLIST_COLLECTION_VIEW_ID.to_owned(),
            is_detail_scroll_view: false,
            translates_autoresizing_mask_into_constraints: true,
            constraints_fill_superview: false,
            hidden: false,
        };
        self.data_source.collection_views = vec![self.collection_view.id.clone()];
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController setupPlaylistTableView]`.
    pub fn setup_playlist_table_view(&mut self) {
        self.data_source.header_delegate_attached = true;

        self.list_view_split_view.translates_autoresizing_mask_into_constraints = false;
        self.master_table_view.translates_autoresizing_mask_into_constraints = false;
        self.detail_table_view.translates_autoresizing_mask_into_constraints = false;

        self.master_table_view_scroll_view = ScrollViewState {
            id: PLAYLIST_MASTER_SCROLL_VIEW_ID.to_owned(),
            document_view_id: self.master_table_view.id.clone(),
            is_detail_scroll_view: false,
            translates_autoresizing_mask_into_constraints: true,
            constraints_fill_superview: false,
            hidden: false,
        };
        self.detail_table_view_scroll_view = ScrollViewState {
            id: PLAYLIST_DETAIL_SCROLL_VIEW_ID.to_owned(),
            document_view_id: self.detail_table_view.id.clone(),
            is_detail_scroll_view: true,
            translates_autoresizing_mask_into_constraints: true,
            constraints_fill_superview: false,
            hidden: false,
        };

        self.list_view_split_view.vertical = true;
        self.list_view_split_view.divider_style = SplitViewDividerStyle::Thin;
        self.list_view_split_view.delegate_attached = true;
        self.list_view_split_view.arranged_subviews = vec![
            self.master_table_view_scroll_view.id.clone(),
            self.detail_table_view_scroll_view.id.clone(),
        ];

        self.master_table_view.columns = vec![TableColumnSpec {
            identifier: MASTER_TABLE_COLUMN_IDENTIFIER.to_owned(),
            has_custom_header_cell: false,
        }];
        self.detail_table_view.columns = vec![TableColumnSpec {
            identifier: DETAIL_TABLE_COLUMN_IDENTIFIER.to_owned(),
            has_custom_header_cell: true,
        }];

        self.master_table_view.registered_nib_name = Some(LIBRARY_TABLE_CELL_VIEW_NIB_NAME.to_owned());
        self.master_table_view.registered_cell_identifier =
            Some(LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_owned());
        self.detail_table_view.registered_nib_name = Some(LIBRARY_TABLE_CELL_VIEW_NIB_NAME.to_owned());
        self.detail_table_view.registered_cell_identifier =
            Some(LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_owned());

        self.detail_table_header_view = LibraryHeaderViewState::padded_header_view();
        self.detail_table_header_view.hides_title = true;

        self.master_table_view.has_header_view = false;
        self.master_table_view.allows_empty_selection = false;
        self.detail_table_view.has_header_view = true;
        self.detail_table_view.allows_multiple_selection = true;
        self.detail_table_view.dragged_types = vec![VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_owned()];

        self.master_table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;
        self.detail_table_view.row_height = MEDIUM_TABLE_VIEW_ROW_HEIGHT;

        self.master_table_view.delegate_attached = true;
        self.detail_table_view.delegate_attached = true;

        self.data_source.master_table_attached = true;
        self.data_source.detail_table_attached = true;

        self.master_table_view.data_source_attached = true;
        self.detail_table_view.data_source_attached = true;
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController setupPlaylistPlaceholderView]`.
    pub fn setup_playlist_placeholder_view(&mut self) {
        self.internal_placeholder_image_view_size_constraints = vec![
            LayoutConstraintSpec {
                item: PLACEHOLDER_IMAGE_VIEW_ID.to_owned(),
                attribute: LayoutAttribute::Width,
                relation: LayoutRelation::Equal,
                to_item: None,
                second_attribute: LayoutAttribute::NotAnAttribute,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_VIEW_WIDTH,
            },
            LayoutConstraintSpec {
                item: PLACEHOLDER_IMAGE_VIEW_ID.to_owned(),
                attribute: LayoutAttribute::Height,
                relation: LayoutRelation::Equal,
                to_item: None,
                second_attribute: LayoutAttribute::NotAnAttribute,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_VIEW_HEIGHT,
            },
        ];
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController setupPlaylistLibraryContainerView]`.
    pub fn setup_playlist_library_container_view(&mut self) {
        self.collection_view_scroll_view.translates_autoresizing_mask_into_constraints = false;
        self.list_view_split_view.translates_autoresizing_mask_into_constraints = false;

        self.library_view.subviews = vec![
            self.collection_view_scroll_view.id.clone(),
            self.list_view_split_view.id_for_subview(),
        ];

        self.collection_view_scroll_view.constraints_fill_superview = true;
        self.list_view_split_view.constraints_fill_superview = true;
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController placeholderImageViewSizeConstraints]`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraintSpec] {
        &self.internal_placeholder_image_view_size_constraints
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController currentDataSource]`.
    pub fn current_data_source(&self) -> &PlaylistDataSourceState {
        &self.data_source
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController presentPlaceholderPlaylistLibraryView]`.
    pub fn present_placeholder_playlist_library_view(
        &self,
        window: &mut LibraryWindowState,
    ) -> PlaceholderPresentation {
        let message = placeholder_message_for_playlist_type(self.data_source.playlist_type);
        window.display_library_placeholder_view(
            VLC_PLACEHOLDER_GROUP_IMAGE_NAME,
            self.internal_placeholder_image_view_size_constraints.clone(),
            message,
        )
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController presentPlaylistLibraryView]`.
    pub fn present_playlist_library_view(&mut self, window: &mut LibraryWindowState) {
        let grid_mode = window.playlist_library_view_mode == VlcLibraryViewModeSegment::Grid;
        self.list_view_split_view.hidden = grid_mode;
        self.collection_view_scroll_view.hidden = !grid_mode;

        let page = LibraryPageSpec {
            view_id: self.library_view.id.clone(),
            shows_page_title: false,
        };
        window.display_library_page(page, self.list_view_split_view.hidden);

        if !grid_mode {
            self.list_view_split_view.split_reset_count =
                self.list_view_split_view.split_reset_count.saturating_add(1);
            self.data_source.update_header_for_master_selection();
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController toolbarSectionTitleForView:]`.
    pub fn toolbar_section_title_for_view(&self, view_id: &str) -> Option<&str> {
        if view_id != self.library_view.id || self.list_view_split_view.hidden {
            return None;
        }
        self.data_source.parent_item_display_string.as_deref()
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_header_for_table_view(
        &mut self,
        window: &mut LibraryWindowState,
        table_view_id: &str,
        represented_item_title: Option<&str>,
        fallback_title: Option<&str>,
        fallback_detail: Option<&str>,
    ) {
        if table_view_id == self.detail_table_view.id {
            self.detail_table_header_view.update(
                represented_item_title,
                fallback_title,
                fallback_detail,
            );
            window.update_library_toolbar_section_title();
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController updatePresentedView]`.
    pub fn update_presented_view(
        &mut self,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> PresentedViewAction {
        let playlist_type = self.data_source.playlist_type;
        self.data_source.reload_data();

        if model.number_of_playlists_of_type(playlist_type) > 0 {
            self.present_playlist_library_view(window);
            PresentedViewAction::PresentedPlaylistLibraryView
        } else if !model.filter_string.is_empty() {
            window.display_no_results_message();
            PresentedViewAction::DisplayedNoResultsMessage
        } else {
            self.present_placeholder_playlist_library_view(window);
            PresentedViewAction::PresentedPlaceholderView
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController presentPlaylistsView]`.
    pub fn present_playlists_view(
        &mut self,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> PresentedViewAction {
        self.update_presented_view(window, model)
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController presentPlaylistsViewForPlaylistType:]`.
    pub fn present_playlists_view_for_playlist_type(
        &mut self,
        playlist_type: VlcMlPlaylistType,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> PresentedViewAction {
        self.data_source.playlist_type = playlist_type;
        self.present_playlists_view(window, model)
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController libraryModelUpdated:]`.
    /// Returns `Some(action)` when `updatePresentedView` ran, or `None` if skipped.
    pub fn library_model_updated(
        &mut self,
        notification_name: &str,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> Option<PresentedViewAction> {
        let playlist_type = self.data_source.playlist_type;
        let number_of_playlists = model.number_of_playlists_of_type(playlist_type);
        let is_playlist_segment_active = window.library_segment_type.is_playlist_segment();
        let should_refresh_for_filter_change =
            notification_name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED;

        if is_playlist_segment_active
            && (should_refresh_for_filter_change
                || (number_of_playlists == 0 && !window.empty_library_view_visible)
                || (number_of_playlists > 0 && !window.collection_scroll_view_in_target))
            && !window.embedded_video_playback_active
        {
            Some(self.update_presented_view(window, model))
        } else {
            None
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController libraryModelPlaylistDeleted:]`.
    pub fn library_model_playlist_deleted(
        &self,
        notification_name: Option<&str>,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<Option<PresentedViewAction>> {
        if notification_name.is_none() {
            return Err(VlcError::InvalidArg(
                "notification must not be nil in libraryModelPlaylistDeleted".to_owned(),
            ));
        }

        if window.library_segment_type != VlcLibrarySegmentType::Playlists
            || window.embedded_video_playback_active
            || model.number_of_playlists_of_type(self.data_source.playlist_type) > 0
        {
            return Ok(None);
        }

        if !model.filter_string.is_empty() {
            window.display_no_results_message();
            Ok(Some(PresentedViewAction::DisplayedNoResultsMessage))
        } else {
            self.present_placeholder_playlist_library_view(window);
            Ok(Some(PresentedViewAction::PresentedPlaceholderView))
        }
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController libraryModelLongLoadStarted:]`.
    pub fn library_model_long_load_started(&mut self, window: &mut LibraryWindowState) {
        if self.connected {
            self.data_source.disconnect();
        }
        window.show_loading_overlay();
    }

    /// Mirrors `-[VLCLibraryPlaylistViewController libraryModelLongLoadFinished:]`.
    pub fn library_model_long_load_finished(&mut self, window: &mut LibraryWindowState) {
        if self.connected {
            self.data_source.connect();
        }
        window.hide_loading_overlay();
    }

    /// Dispatches a named notification to the matching observer handler.
    pub fn dispatch_notification(
        &mut self,
        notification_name: &str,
        window: &mut LibraryWindowState,
        model: &LibraryModelSnapshot,
    ) -> VlcResult<Option<PresentedViewAction>> {
        let Some(observer) = self
            .observers
            .iter()
            .find(|obs| obs.name == notification_name)
            .cloned()
        else {
            return Err(VlcError::NotFound(format!(
                "unobserved notification: {notification_name}"
            )));
        };

        match observer.handler {
            NotificationHandlerKind::LibraryModelUpdated => {
                Ok(self.library_model_updated(notification_name, window, model))
            }
            NotificationHandlerKind::LibraryModelPlaylistDeleted => {
                self.library_model_playlist_deleted(Some(notification_name), window, model)
            }
            NotificationHandlerKind::LibraryModelLongLoadStarted => {
                self.library_model_long_load_started(window);
                Ok(None)
            }
            NotificationHandlerKind::LibraryModelLongLoadFinished => {
                self.library_model_long_load_finished(window);
                Ok(None)
            }
        }
    }
}

impl SplitViewState {
    fn id_for_subview(&self) -> String {
        let _ = self.vertical;
        "playlistListViewSplitView".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_sets_up_views_constraints_and_observers() {
        let controller = VlcLibraryPlaylistViewController::init_with_library_window();

        assert!(controller.collection_view.selectable);
        assert!(controller.collection_view.allows_multiple_selection);
        assert!(controller.collection_view.allows_empty_selection);
        assert!(controller.collection_view.standard_flow_layout);
        assert_eq!(
            controller.current_data_source().collection_views,
            vec![PLAYLIST_COLLECTION_VIEW_ID.to_owned()]
        );

        assert!(controller.list_view_split_view.vertical);
        assert_eq!(
            controller.list_view_split_view.divider_style,
            SplitViewDividerStyle::Thin
        );
        assert!(!controller.master_table_view.has_header_view);
        assert!(!controller.master_table_view.allows_empty_selection);
        assert!(controller.detail_table_view.has_header_view);
        assert!(controller.detail_table_view.allows_multiple_selection);
        assert!(controller.detail_table_header_view.hides_title);
        assert_eq!(
            controller.detail_table_view.dragged_types,
            vec![VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI.to_owned()]
        );
        assert_eq!(controller.master_table_view.row_height, MEDIUM_TABLE_VIEW_ROW_HEIGHT);
        assert_eq!(controller.detail_table_view.row_height, MEDIUM_TABLE_VIEW_ROW_HEIGHT);

        let constraints = controller.placeholder_image_view_size_constraints();
        assert_eq!(constraints.len(), 2);
        assert_eq!(constraints[0].attribute, LayoutAttribute::Width);
        assert_eq!(constraints[0].constant, PLACEHOLDER_IMAGE_VIEW_WIDTH);
        assert_eq!(constraints[1].attribute, LayoutAttribute::Height);
        assert_eq!(constraints[1].constant, PLACEHOLDER_IMAGE_VIEW_HEIGHT);

        assert_eq!(controller.notification_observers().len(), 7);
        assert_eq!(
            playlist_list_reset_long_load_start_notification(),
            "VLCLibraryModelPlaylistAddedLoading"
        );
        assert_eq!(
            playlist_deleted_long_load_finish_notification(),
            "VLCLibraryModelPlaylistDeletedFinished"
        );
    }

    #[test]
    fn test_present_placeholder_messages_for_playlist_types() {
        let mut controller = VlcLibraryPlaylistViewController::init_with_library_window();
        let mut window = LibraryWindowState::default();
        let model = LibraryModelSnapshot::new();

        let action = controller.present_playlists_view_for_playlist_type(
            VlcMlPlaylistType::AudioOnly,
            &mut window,
            &model,
        );
        assert_eq!(action, PresentedViewAction::PresentedPlaceholderView);
        let placeholder = window.displayed_placeholder.as_ref().expect("placeholder set");
        assert_eq!(placeholder.image_name, VLC_PLACEHOLDER_GROUP_IMAGE_NAME);
        assert!(placeholder.message.contains("music playlists"));
        assert_eq!(placeholder.constraints.len(), 2);

        controller.present_playlists_view_for_playlist_type(
            VlcMlPlaylistType::Video,
            &mut window,
            &model,
        );
        let placeholder = window.displayed_placeholder.as_ref().expect("placeholder set");
        assert!(placeholder.message.contains("video playlists"));

        controller.present_playlists_view_for_playlist_type(
            VlcMlPlaylistType::All,
            &mut window,
            &model,
        );
        let placeholder = window.displayed_placeholder.as_ref().expect("placeholder set");
        assert!(placeholder.message.contains("Your playlists will appear here."));
    }

    #[test]
    fn test_present_playlists_view_grid_vs_list_and_toolbar_title() {
        let mut controller = VlcLibraryPlaylistViewController::init_with_library_window();
        controller.data_source.parent_item_display_string = Some("Favorites".to_owned());

        let mut window = LibraryWindowState {
            playlist_library_view_mode: VlcLibraryViewModeSegment::Grid,
            ..LibraryWindowState::default()
        };
        let mut model = LibraryModelSnapshot::new();
        model.set_number_of_playlists(VlcMlPlaylistType::All, 3);

        let action = controller.present_playlists_view(&mut window, &model);
        assert_eq!(action, PresentedViewAction::PresentedPlaylistLibraryView);
        assert!(controller.list_view_split_view.hidden);
        assert!(!controller.collection_view_scroll_view.hidden);
        assert_eq!(
            controller.toolbar_section_title_for_view(PLAYLIST_LIBRARY_VIEW_ID),
            None
        );

        window.playlist_library_view_mode = VlcLibraryViewModeSegment::List;
        controller.present_playlists_view(&mut window, &model);
        assert!(!controller.list_view_split_view.hidden);
        assert!(controller.collection_view_scroll_view.hidden);
        assert_eq!(controller.list_view_split_view.split_reset_count, 1);
        assert_eq!(controller.data_source.header_update_count, 1);
        assert_eq!(
            controller.toolbar_section_title_for_view(PLAYLIST_LIBRARY_VIEW_ID),
            Some("Favorites")
        );

        controller.update_header_for_table_view(
            &mut window,
            PLAYLIST_DETAIL_TABLE_VIEW_ID,
            Some("Favorites"),
            Some("Playlist"),
            Some("3 items"),
        );
        assert_eq!(window.toolbar_section_title_updates, 1);
        assert_eq!(
            controller.detail_table_header_view.fallback_detail.as_deref(),
            Some("3 items")
        );
    }

    #[test]
    fn test_model_notifications_deletion_and_long_load_lifecycle() {
        let mut controller = VlcLibraryPlaylistViewController::init_with_library_window();
        controller.connect();

        let mut window = LibraryWindowState::default();
        let mut model = LibraryModelSnapshot::new();

        // Missing notification fails assertion check.
        let err = controller
            .library_model_playlist_deleted(None, &mut window, &model)
            .expect_err("nil notification must error");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // When filter string is active and 0 playlists remain, shows no-results message.
        model.filter_string = "nonexistent".to_owned();
        let deleted_action = controller
            .dispatch_notification(VLC_LIBRARY_MODEL_PLAYLIST_DELETED, &mut window, &model)
            .expect("valid notification");
        assert_eq!(
            deleted_action,
            Some(PresentedViewAction::DisplayedNoResultsMessage)
        );
        assert!(window.no_results_message_displayed);

        // Cache drop in playlist segment refreshes even when embedded playback is false.
        model.filter_string.clear();
        model.set_number_of_playlists(VlcMlPlaylistType::All, 2);
        let updated_action = controller
            .dispatch_notification(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, &mut window, &model)
            .expect("valid notification");
        assert_eq!(
            updated_action,
            Some(PresentedViewAction::PresentedPlaylistLibraryView)
        );

        // Long load start disconnects data source and shows loading overlay; finish reconnects.
        controller
            .dispatch_notification(
                &playlist_list_reset_long_load_start_notification(),
                &mut window,
                &model,
            )
            .expect("long load start");
        assert!(!controller.data_source.connected);
        assert!(window.loading_overlay_visible);

        controller
            .dispatch_notification(
                &playlist_list_reset_long_load_finish_notification(),
                &mut window,
                &model,
            )
            .expect("long load finish");
        assert!(controller.data_source.connected);
        assert!(!window.loading_overlay_visible);
    }
}
