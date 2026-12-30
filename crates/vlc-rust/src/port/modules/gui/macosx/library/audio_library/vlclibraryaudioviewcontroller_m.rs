//! Pure-Rust port of `modules/gui/macosx/library/audio-library/VLCLibraryAudioViewController.m`.
//!
//! Upstream VLC source: `videolan/vlc` (`modules/gui/macosx/library/audio-library/VLCLibraryAudioViewController.m`)
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <claudio.cambra@gmail.com>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// Identifier for the empty-library audio placeholder view.
pub const VLC_LIBRARY_PLACEHOLDER_AUDIO_VIEW_IDENTIFIER: &str =
    "VLCLibraryPlaceholderAudioViewIdentifier";

/// Notification posted when the audio media list in the library model is reset.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelAudioMediaListReset";
/// Notification posted when an audio media item is deleted from the library model.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelAudioMediaItemDeleted";
/// Suffix appended to library model notifications when a long load begins.
pub const VLC_LONG_NOTIFICATION_NAME_START_SUFFIX: &str = "Loading";
/// Suffix appended to library model notifications when a long load finishes.
pub const VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX: &str = "Finished";
/// Notification posted when the audio data source finishes updating its displayed collection.
pub const VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification";

/// Default width/height constraint constant for the placeholder image view (`149.0` pt).
pub const PLACEHOLDER_IMAGE_VIEW_SIZE_PT: f64 = 149.0;

/// UI layout unit constants mirrored from `VLCUIUnits`.
pub mod ui_units {
    pub const LARGE_SPACING: f64 = 16.0;
    pub const MEDIUM_SPACING: f64 = 8.0;
    pub const MEDIUM_TABLE_VIEW_ROW_HEIGHT: f64 = 50.0;
    pub const LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT: f64 = 48.0;
    pub const DEFAULT_ALBUM_CELL_HEIGHT: f64 = 180.0;
}

/// Edge insets mirrored from `NSEdgeInsets`.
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

    pub fn library_view_scroll_view_content_insets(safe_top_inset: f64) -> Self {
        let controls_bar_padding = ui_units::LARGE_SPACING * 2.0;
        Self::new(
            ui_units::MEDIUM_SPACING + safe_top_inset,
            ui_units::MEDIUM_SPACING,
            ui_units::LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + controls_bar_padding,
            ui_units::MEDIUM_SPACING,
        )
    }

    pub fn library_view_scroll_view_detail_list_content_insets(safe_top_inset: f64) -> Self {
        let mut insets = Self::library_view_scroll_view_content_insets(safe_top_inset);
        insets.top -= ui_units::LARGE_SPACING;
        insets
    }

    pub fn library_view_scroll_view_scroller_insets(safe_top_inset: f64) -> Self {
        let content_insets = Self::library_view_scroll_view_content_insets(safe_top_inset);
        Self::new(
            -content_insets.top + safe_top_inset,
            -content_insets.left,
            -content_insets.bottom,
            -content_insets.right,
        )
    }

    pub fn songs_table_view_clip_insets(safe_top_inset: f64, header_height: f64) -> Self {
        let controls_bar_padding = ui_units::LARGE_SPACING * 2.0;
        let top_inset = safe_top_inset + header_height;
        Self::new(
            top_inset,
            0.0,
            ui_units::LIBRARY_WINDOW_CONTROLS_BAR_HEIGHT + controls_bar_padding,
            0.0,
        )
    }
}

/// Layout constraint attribute mirrored from `NSLayoutAttribute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutAttribute {
    Width,
    Height,
}

/// Fixed-dimension layout constraint mirrored from `NSLayoutConstraint`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutConstraint {
    pub attribute: LayoutAttribute,
    pub multiplier: f64,
    pub constant: f64,
}

/// Library segment types mirrored from `VLCLibrarySegmentType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    #[default]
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

/// Audio library subsegments mirrored from `VLCAudioLibrarySegment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum VlcAudioLibrarySegment {
    #[default]
    Unknown = -1,
    Artists = 0,
    Albums = 1,
    Songs = 2,
    Genres = 3,
    Recents = 4,
}

impl VlcAudioLibrarySegment {
    /// Returns the placeholder array index (0..=3) for valid audio segments.
    pub fn placeholder_index(self) -> VlcResult<usize> {
        match self {
            Self::Artists => Ok(0),
            Self::Albums => Ok(1),
            Self::Songs => Ok(2),
            Self::Genres => Ok(3),
            Self::Recents | Self::Unknown => Err(VlcError::InvalidArg(
                "Received invalid audio library segment from audio data source!".to_string(),
            )),
        }
    }
}

/// View display mode mirrored from `VLCLibraryViewModeSegment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

/// Discriminant for `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcMediaLibraryItemKind {
    Album,
    Artist,
    Genre,
    MediaItem,
}

/// Representation of a media library item (`VLCMediaLibraryItemProtocol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub id: i64,
    pub kind: VlcMediaLibraryItemKind,
    pub title: String,
}

impl VlcMediaLibraryItem {
    pub fn new(id: i64, kind: VlcMediaLibraryItemKind, title: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            title: title.into(),
        }
    }
}

/// Representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryItem,
    pub parent_type: VlcLibrarySegmentType,
}

/// Index path (`section`, `item`) mirrored from `NSIndexPath`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Registered notification observer entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationObserver {
    pub name: String,
    pub selector: String,
    pub object_tag: Option<String>,
}

/// Persistent per-segment view mode preferences (`VLCLibraryWindowPersistentPreferences`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcLibraryWindowPersistentPreferences {
    pub artist_library_view_mode: VlcLibraryViewModeSegment,
    pub album_library_view_mode: VlcLibraryViewModeSegment,
    pub songs_library_view_mode: VlcLibraryViewModeSegment,
    pub genre_library_view_mode: VlcLibraryViewModeSegment,
}

impl Default for VlcLibraryWindowPersistentPreferences {
    fn default() -> Self {
        Self {
            artist_library_view_mode: VlcLibraryViewModeSegment::Grid,
            album_library_view_mode: VlcLibraryViewModeSegment::Grid,
            songs_library_view_mode: VlcLibraryViewModeSegment::List,
            genre_library_view_mode: VlcLibraryViewModeSegment::Grid,
        }
    }
}

/// Scroll view and clip view inset/visibility state.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollViewState {
    pub hidden: bool,
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub scroller_insets: EdgeInsets,
    pub clip_automatically_adjusts_content_insets: bool,
    pub clip_content_insets: EdgeInsets,
    pub header_height: f64,
}

/// Table view configuration and selection state (`NSTableView`).
#[derive(Debug, Clone, PartialEq)]
pub struct TableViewState {
    pub id: String,
    pub row_height: f64,
    pub style_full_width: bool,
    pub has_header_view: bool,
    pub has_custom_header_cell: bool,
    pub data_source_tag: Option<String>,
    pub delegate_tag: Option<String>,
    pub selected_rows: Vec<usize>,
}

impl TableViewState {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            row_height: 0.0,
            style_full_width: false,
            has_header_view: false,
            has_custom_header_cell: false,
            data_source_tag: None,
            delegate_tag: None,
            selected_rows: Vec::new(),
        }
    }
}

/// Collection view state (`VLCLibraryCollectionView` + flow layout).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CollectionViewState {
    pub data_source_tag: Option<String>,
    pub delegate_tag: Option<String>,
    pub selectable: bool,
    pub allows_multiple_selection: bool,
    pub allows_empty_selection: bool,
    pub standard_flow_layout: bool,
    pub layout_reset_count: usize,
    pub selected_index_paths: Vec<IndexPath>,
    pub expanded_detail_index_paths: Vec<IndexPath>,
    pub open_container_handled: bool,
}

/// Split view state (`NSSplitView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SplitViewState {
    pub hidden: bool,
    pub delegate_tag: Option<String>,
    pub default_split_reset_count: usize,
}

/// Header view state (`VLCLibraryHeaderView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeaderViewState {
    pub padded: bool,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub fallback_title: String,
    pub fallback_detail: String,
}

impl HeaderViewState {
    pub fn padded_header_view() -> Self {
        Self {
            padded: true,
            ..Self::default()
        }
    }

    pub fn update_with_represented_item(
        &mut self,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: impl Into<String>,
        fallback_detail: impl Into<String>,
    ) {
        self.represented_item = represented_item;
        self.fallback_title = fallback_title.into();
        self.fallback_detail = fallback_detail.into();
    }
}

/// State of `VLCLibraryAudioDataSource` interacted with by `VLCLibraryAudioViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioDataSourceState {
    pub initialized: bool,
    pub connected: bool,
    pub library_model_bound: bool,
    pub header_delegate_bound: bool,
    pub audio_library_segment: VlcAudioLibrarySegment,
    pub collection_to_display_count: usize,
    pub displayed_collection_count: isize,
    pub displayed_collection_updating: bool,
    pub filter_string: String,
    pub reload_count: usize,
    pub collection_view_bound: bool,
    pub collection_selection_table_bound: bool,
    pub songs_table_bound: bool,
    pub applied_selection_table_ids: Vec<String>,
    pub row_by_item_id: HashMap<i64, usize>,
    pub index_path_by_item_id: HashMap<i64, IndexPath>,
}

impl AudioDataSourceState {
    pub fn setup(&mut self) {
        self.initialized = true;
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn apply_selection_for_table_view(&mut self, table_id: &str) {
        self.applied_selection_table_ids.push(table_id.to_string());
    }

    pub fn row_for_library_item(&self, item: &VlcMediaLibraryItem) -> Option<usize> {
        self.row_by_item_id.get(&item.id).copied()
    }

    pub fn index_path_for_library_item(&self, item: &VlcMediaLibraryItem) -> Option<IndexPath> {
        self.index_path_by_item_id.get(&item.id).copied()
    }

    pub fn select_row_indices(table: &mut TableViewState, indices: Vec<usize>) {
        table.selected_rows = indices;
    }
}

/// State of `VLCLibraryAudioGroupDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioGroupDataSourceState {
    pub connected: bool,
    pub table_views: Vec<String>,
}

impl AudioGroupDataSourceState {
    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// State of `VLCLibraryWindow` relevant to `VLCLibraryAudioViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowState {
    pub library_segment_type: VlcLibrarySegmentType,
    pub is_audio_controller_active: bool,
    pub embedded_video_playback_active: bool,
    pub number_of_audio_media: usize,
    pub showing_placeholder: bool,
    pub showing_audio_library: bool,
    pub loading_overlay_visible: bool,
    pub no_results_displayed: bool,
    pub displayed_page_shows_title: Option<bool>,
    pub placeholder_displayed: Option<(String, Vec<LayoutConstraint>, String)>,
    pub segmented_control_updated_count: usize,
    pub selected_sidebar_segment: Option<VlcLibrarySegmentType>,
    pub safe_top_inset: f64,
    pub songs_table_header_height: f64,
    pub album_cell_default_height: f64,
    pub preferences: VlcLibraryWindowPersistentPreferences,
}

impl Default for LibraryWindowState {
    fn default() -> Self {
        Self {
            library_segment_type: VlcLibrarySegmentType::ArtistsMusicSub,
            is_audio_controller_active: true,
            embedded_video_playback_active: false,
            number_of_audio_media: 0,
            showing_placeholder: false,
            showing_audio_library: false,
            loading_overlay_visible: false,
            no_results_displayed: false,
            displayed_page_shows_title: None,
            placeholder_displayed: None,
            segmented_control_updated_count: 0,
            selected_sidebar_segment: None,
            safe_top_inset: 0.0,
            songs_table_header_height: 28.0,
            album_cell_default_height: ui_units::DEFAULT_ALBUM_CELL_HEIGHT,
            preferences: VlcLibraryWindowPersistentPreferences::default(),
        }
    }
}

impl LibraryWindowState {
    pub fn display_library_page(&mut self, shows_page_title: bool) {
        self.displayed_page_shows_title = Some(shows_page_title);
        self.showing_audio_library = true;
        self.showing_placeholder = false;
        self.no_results_displayed = false;
    }

    pub fn display_library_placeholder_view(
        &mut self,
        image_name: String,
        constraints: Vec<LayoutConstraint>,
        message: String,
    ) {
        self.placeholder_displayed = Some((image_name, constraints, message));
        self.showing_placeholder = true;
        self.showing_audio_library = false;
        self.no_results_displayed = false;
    }

    pub fn display_no_results_message(&mut self) {
        self.no_results_displayed = true;
        self.showing_placeholder = false;
        self.showing_audio_library = false;
    }

    pub fn update_grid_vs_list_view_mode_segmented_control(&mut self) {
        self.segmented_control_updated_count += 1;
    }

    pub fn show_loading_overlay(&mut self) {
        self.loading_overlay_visible = true;
    }

    pub fn hide_loading_overlay(&mut self) {
        self.loading_overlay_visible = false;
    }

    pub fn select_sidebar_segment(&mut self, segment_type: VlcLibrarySegmentType) {
        self.selected_sidebar_segment = Some(segment_type);
    }
}

/// Pure-Rust port of `VLCLibraryAudioViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAudioViewController {
    pub connected: bool,
    pub awaiting_presenting_library_item: Option<VlcMediaLibraryItem>,
    pub internal_placeholder_image_view_size_constraints: Vec<LayoutConstraint>,
    pub placeholder_images: [String; 4],
    pub placeholder_label_strings: [String; 4],

    pub audio_library_view_bound: bool,
    pub audio_library_split_view: SplitViewState,
    pub audio_collection_selection_table_view_scroll_view: ScrollViewState,
    pub audio_collection_selection_table_view: TableViewState,
    pub audio_collection_header_view: HeaderViewState,
    pub audio_group_selection_table_view_scroll_view: ScrollViewState,
    pub audio_group_selection_table_view: TableViewState,
    pub audio_song_table_view_scroll_view: ScrollViewState,
    pub audio_song_table_view: TableViewState,
    pub audio_collection_view_scroll_view: ScrollViewState,
    pub audio_library_collection_view: CollectionViewState,

    pub audio_data_source: AudioDataSourceState,
    pub audio_group_data_source: AudioGroupDataSourceState,

    pub audio_library_collection_view_delegate_bound: bool,
    pub audio_library_table_view_delegate_bound: bool,
    pub audio_group_library_table_view_delegate_bound: bool,
    pub split_view_delegate_bound: bool,

    pub observers: Vec<NotificationObserver>,
}

impl VlcLibraryAudioViewController {
    /// Port of `-[VLCLibraryAudioViewController initWithLibraryWindow:]`.
    pub fn new(library_window: &LibraryWindowState) -> Self {
        let mut controller = Self {
            connected: false,
            awaiting_presenting_library_item: None,
            internal_placeholder_image_view_size_constraints: Vec::new(),
            placeholder_images: [
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            placeholder_label_strings: [
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            audio_library_view_bound: false,
            audio_library_split_view: SplitViewState::default(),
            audio_collection_selection_table_view_scroll_view: ScrollViewState::default(),
            audio_collection_selection_table_view: TableViewState::new(
                "audioCollectionSelectionTableView",
            ),
            audio_collection_header_view: HeaderViewState::default(),
            audio_group_selection_table_view_scroll_view: ScrollViewState::default(),
            audio_group_selection_table_view: TableViewState::new("audioGroupSelectionTableView"),
            audio_song_table_view_scroll_view: ScrollViewState::default(),
            audio_song_table_view: TableViewState::new("audioSongTableView"),
            audio_collection_view_scroll_view: ScrollViewState::default(),
            audio_library_collection_view: CollectionViewState::default(),
            audio_data_source: AudioDataSourceState::default(),
            audio_group_data_source: AudioGroupDataSourceState::default(),
            audio_library_collection_view_delegate_bound: false,
            audio_library_table_view_delegate_bound: false,
            audio_group_library_table_view_delegate_bound: false,
            split_view_delegate_bound: false,
            observers: Vec::new(),
        };

        controller.setup_properties_from_library_window(library_window);
        controller.setup_audio_data_source();

        controller.audio_library_table_view_delegate_bound = true;
        controller.audio_group_library_table_view_delegate_bound = true;
        controller.split_view_delegate_bound = true;

        controller.setup_audio_placeholder_view();
        controller.setup_audio_collection_view();
        controller.setup_audio_table_views();
        controller.setup_audio_library_views(library_window);

        controller.register_observer(
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
            "libraryModelUpdated:",
            None,
        );
        controller.register_observer(
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
            "libraryModelUpdated:",
            None,
        );

        let audio_media_reset_long_load_start = format!(
            "{}{}",
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET, VLC_LONG_NOTIFICATION_NAME_START_SUFFIX
        );
        let audio_media_reset_long_load_finish = format!(
            "{}{}",
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET, VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX
        );
        let audio_media_deleted_long_load_start = format!(
            "{}{}",
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED, VLC_LONG_NOTIFICATION_NAME_START_SUFFIX
        );
        let audio_media_deleted_long_load_finish = format!(
            "{}{}",
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED, VLC_LONG_NOTIFICATION_NAME_FINISH_SUFFIX
        );

        controller.register_observer(
            audio_media_reset_long_load_start,
            "libraryModelLongLoadStarted:",
            None,
        );
        controller.register_observer(
            audio_media_reset_long_load_finish,
            "libraryModelLongLoadFinished:",
            None,
        );
        controller.register_observer(
            audio_media_deleted_long_load_start,
            "libraryModelLongLoadStarted:",
            None,
        );
        controller.register_observer(
            audio_media_deleted_long_load_finish,
            "libraryModelLongLoadFinished:",
            None,
        );

        controller
    }

    fn register_observer(
        &mut self,
        name: impl Into<String>,
        selector: impl Into<String>,
        object_tag: Option<String>,
    ) {
        self.observers.push(NotificationObserver {
            name: name.into(),
            selector: selector.into(),
            object_tag,
        });
    }

    fn remove_observer(&mut self, name: &str, object_tag: Option<&str>) {
        self.observers
            .retain(|obs| !(obs.name == name && obs.object_tag.as_deref() == object_tag));
    }

    /// Port of `-[VLCLibraryAudioViewController setupPropertiesFromLibraryWindow:]`.
    pub fn setup_properties_from_library_window(&mut self, library_window: &LibraryWindowState) {
        self.audio_library_view_bound = true;
        self.audio_song_table_view_scroll_view.header_height =
            library_window.songs_table_header_height;
    }

    /// Port of `-[VLCLibraryAudioViewController setupAudioDataSource]`.
    pub fn setup_audio_data_source(&mut self) {
        self.audio_data_source.library_model_bound = true;
        self.audio_data_source.header_delegate_bound = true;
        self.audio_data_source.setup();
    }

    /// Port of `-[VLCLibraryAudioViewController setupAudioCollectionView]`.
    pub fn setup_audio_collection_view(&mut self) {
        self.audio_data_source.collection_view_bound = true;
        self.audio_library_collection_view.data_source_tag =
            Some("audioDataSource".to_string());
        self.audio_library_collection_view_delegate_bound = true;
        self.audio_library_collection_view.delegate_tag =
            Some("audioLibraryCollectionViewDelegate".to_string());

        self.audio_library_collection_view.selectable = true;
        self.audio_library_collection_view.allows_multiple_selection = true;
        self.audio_library_collection_view.allows_empty_selection = true;
        self.audio_library_collection_view.standard_flow_layout = true;
    }

    /// Port of `-[VLCLibraryAudioViewController setupAudioTableViews]`.
    pub fn setup_audio_table_views(&mut self) {
        self.audio_library_split_view.delegate_tag = Some("splitViewDelegate".to_string());

        self.audio_data_source.collection_selection_table_bound = true;
        self.audio_collection_selection_table_view.data_source_tag =
            Some("audioDataSource".to_string());
        self.audio_collection_selection_table_view.delegate_tag =
            Some("audioLibraryTableViewDelegate".to_string());

        self.audio_collection_header_view = HeaderViewState::padded_header_view();
        self.audio_group_selection_table_view.has_header_view = true;
        self.audio_group_selection_table_view.has_custom_header_cell = true;

        self.audio_group_selection_table_view.data_source_tag =
            Some("audioGroupDataSource".to_string());
        self.audio_group_data_source.table_views =
            vec![self.audio_group_selection_table_view.id.clone()];
        self.audio_group_selection_table_view.delegate_tag =
            Some("audioGroupLibraryTableViewDelegate".to_string());
        self.audio_group_selection_table_view.style_full_width = true;

        self.audio_data_source.songs_table_bound = true;
        self.audio_song_table_view.data_source_tag = Some("audioDataSource".to_string());
        self.audio_song_table_view.delegate_tag =
            Some("audioLibraryTableViewDelegate".to_string());

        self.audio_data_source
            .apply_selection_for_table_view(&self.audio_collection_selection_table_view.id);
    }

    /// Port of `-[VLCLibraryAudioViewController setupAudioPlaceholderView]`.
    pub fn setup_audio_placeholder_view(&mut self) {
        self.internal_placeholder_image_view_size_constraints = vec![
            LayoutConstraint {
                attribute: LayoutAttribute::Width,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_VIEW_SIZE_PT,
            },
            LayoutConstraint {
                attribute: LayoutAttribute::Height,
                multiplier: 0.0,
                constant: PLACEHOLDER_IMAGE_VIEW_SIZE_PT,
            },
        ];

        self.placeholder_images = [
            "VLCPlaceholderGroupImage".to_string(),
            "VLCPlaceholderMusicImage".to_string(),
            "VLCPlaceholderMusicImage".to_string(),
            "VLCPlaceholderMusicImage".to_string(),
        ];

        self.placeholder_label_strings = [
            "Your music artists will appear here.\nGo to the Browse section to add artists you love."
                .to_string(),
            "Your music albums will appear here.\nGo to the Browse section to add albums you love."
                .to_string(),
            "Your music tracks will appear here.\nGo to the Browse section to add tracks you love."
                .to_string(),
            "Your music genres will appear here.\nGo to the Browse section to add genres you love."
                .to_string(),
        ];
    }

    /// Port of `-[VLCLibraryAudioViewController setupAudioLibraryViews]`.
    pub fn setup_audio_library_views(&mut self, library_window: &LibraryWindowState) {
        self.audio_collection_selection_table_view.row_height =
            ui_units::MEDIUM_TABLE_VIEW_ROW_HEIGHT;
        self.audio_group_selection_table_view.row_height = library_window.album_cell_default_height;

        let content_insets =
            EdgeInsets::library_view_scroll_view_content_insets(library_window.safe_top_inset);
        let scroller_insets =
            EdgeInsets::library_view_scroll_view_scroller_insets(library_window.safe_top_inset);

        self.audio_collection_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.audio_collection_view_scroll_view.content_insets = content_insets;
        self.audio_collection_view_scroll_view.scroller_insets = scroller_insets;

        self.audio_collection_selection_table_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.audio_collection_selection_table_view_scroll_view
            .content_insets = content_insets;
        self.audio_collection_selection_table_view_scroll_view
            .scroller_insets = scroller_insets;

        self.audio_group_selection_table_view_scroll_view
            .automatically_adjusts_content_insets = false;
        self.audio_group_selection_table_view_scroll_view
            .content_insets = EdgeInsets::library_view_scroll_view_detail_list_content_insets(
            library_window.safe_top_inset,
        );
        self.audio_group_selection_table_view_scroll_view
            .scroller_insets = scroller_insets;

        self.audio_song_table_view_scroll_view
            .clip_automatically_adjusts_content_insets = false;
        self.audio_song_table_view_scroll_view.clip_content_insets =
            EdgeInsets::songs_table_view_clip_insets(
                library_window.safe_top_inset,
                library_window.songs_table_header_height,
            );
    }

    /// Port of `-[VLCLibraryAudioViewController placeholderImageViewSizeConstraints]`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &self.internal_placeholder_image_view_size_constraints
    }

    /// Port of `-[VLCLibraryAudioViewController currentDataSource]`.
    pub fn current_data_source(&self) -> &AudioDataSourceState {
        &self.audio_data_source
    }

    /// Port of `-[VLCLibraryAudioViewController presentAudioView]`.
    pub fn present_audio_view(&mut self, library_window: &mut LibraryWindowState) -> VlcResult<()> {
        self.update_presented_view(library_window)
    }

    /// Port of `-[VLCLibraryAudioViewController presentPlaceholderAudioView]`.
    pub fn present_placeholder_audio_view(
        &self,
        library_window: &mut LibraryWindowState,
    ) -> VlcResult<()> {
        let idx = self.audio_data_source.audio_library_segment.placeholder_index()?;
        library_window.display_library_placeholder_view(
            self.placeholder_images[idx].clone(),
            self.internal_placeholder_image_view_size_constraints.clone(),
            self.placeholder_label_strings[idx].clone(),
        );
        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController hideAllViews]`.
    pub fn hide_all_views(&mut self) {
        self.audio_library_split_view.hidden = true;
        self.audio_song_table_view_scroll_view.hidden = true;
        self.audio_collection_view_scroll_view.hidden = true;
    }

    /// Port of `-[VLCLibraryAudioViewController presentAudioGridModeView]`.
    pub fn present_audio_grid_mode_view(&mut self) {
        self.audio_library_collection_view
            .selected_index_paths
            .clear();
        self.audio_library_collection_view.layout_reset_count += 1;
        self.audio_collection_view_scroll_view.hidden = false;
    }

    /// Port of `-[VLCLibraryAudioViewController presentAudioTableView]`.
    pub fn present_audio_table_view(&mut self, library_window: &LibraryWindowState) {
        if library_window.library_segment_type == VlcLibrarySegmentType::SongsMusicSub {
            self.audio_song_table_view_scroll_view.hidden = false;
        } else {
            self.audio_library_split_view.hidden = false;
            self.audio_library_split_view.default_split_reset_count += 1;
        }
    }

    /// Port of `-[VLCLibraryAudioViewController viewModeSegmentForCurrentLibrarySegment]`.
    pub fn view_mode_segment_for_current_library_segment(
        &self,
        library_window: &LibraryWindowState,
    ) -> VlcLibraryViewModeSegment {
        match library_window.library_segment_type {
            VlcLibrarySegmentType::ArtistsMusicSub => {
                library_window.preferences.artist_library_view_mode
            }
            VlcLibrarySegmentType::GenresMusicSub => {
                library_window.preferences.genre_library_view_mode
            }
            VlcLibrarySegmentType::SongsMusicSub => {
                library_window.preferences.songs_library_view_mode
            }
            VlcLibrarySegmentType::AlbumsMusicSub => {
                library_window.preferences.album_library_view_mode
            }
            _ => VlcLibraryViewModeSegment::Grid,
        }
    }

    /// Port of `-[VLCLibraryAudioViewController currentLibrarySegmentToAudioLibrarySegment]`.
    pub fn current_library_segment_to_audio_library_segment(
        &self,
        library_window: &LibraryWindowState,
    ) -> VlcResult<VlcAudioLibrarySegment> {
        match library_window.library_segment_type {
            VlcLibrarySegmentType::ArtistsMusicSub => Ok(VlcAudioLibrarySegment::Artists),
            VlcLibrarySegmentType::AlbumsMusicSub => Ok(VlcAudioLibrarySegment::Albums),
            VlcLibrarySegmentType::SongsMusicSub => Ok(VlcAudioLibrarySegment::Songs),
            VlcLibrarySegmentType::GenresMusicSub => Ok(VlcAudioLibrarySegment::Genres),
            _ => Err(VlcError::InvalidArg(
                "Non-audio or unknown library subsegment received".to_string(),
            )),
        }
    }

    /// Port of `-[VLCLibraryAudioViewController updatePresentedView]`.
    pub fn update_presented_view(
        &mut self,
        library_window: &mut LibraryWindowState,
    ) -> VlcResult<()> {
        let segment = self.current_library_segment_to_audio_library_segment(library_window)?;
        self.audio_data_source.audio_library_segment = segment;
        let has_results_for_current_segment =
            self.audio_data_source.collection_to_display_count > 0;

        if has_results_for_current_segment {
            library_window.display_library_page(false);
            self.hide_all_views();

            let view_mode = self.view_mode_segment_for_current_library_segment(library_window);
            match view_mode {
                VlcLibraryViewModeSegment::List => self.present_audio_table_view(library_window),
                VlcLibraryViewModeSegment::Grid => self.present_audio_grid_mode_view(),
                _ => {
                    return Err(VlcError::InvalidArg(
                        "View mode must be grid or list mode".to_string(),
                    ));
                }
            }

            library_window.update_grid_vs_list_view_mode_segmented_control();
        } else if !self.audio_data_source.filter_string.is_empty() {
            library_window.display_no_results_message();
        } else {
            self.present_placeholder_audio_view(library_window)?;
        }

        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController reloadData]`.
    pub fn reload_data(&mut self) {
        self.audio_data_source.reload_data();
    }

    /// Port of `-[VLCLibraryAudioViewController presentLibraryItemInTableView:]`.
    pub fn present_library_item_in_table_view(
        &mut self,
        library_item: Option<&VlcMediaLibraryItem>,
    ) -> VlcResult<()> {
        let Some(item) = library_item else {
            return Ok(());
        };

        let is_song = item.kind == VlcMediaLibraryItemKind::MediaItem;
        let target_data_source = if is_song {
            self.audio_song_table_view.data_source_tag.as_deref()
        } else {
            self.audio_collection_selection_table_view
                .data_source_tag
                .as_deref()
        };
        if target_data_source != Some("audioDataSource") {
            return Err(VlcError::InvalidArg(
                "Target tableview data source is unexpected".to_string(),
            ));
        }

        if let Some(row) = self.audio_data_source.row_for_library_item(item) {
            let target_table = if is_song {
                &mut self.audio_song_table_view
            } else {
                &mut self.audio_collection_selection_table_view
            };
            AudioDataSourceState::select_row_indices(target_table, vec![row]);
        }

        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController presentLibraryItemInCollectionView:]`.
    pub fn present_library_item_in_collection_view(
        &mut self,
        library_item: Option<&VlcMediaLibraryItem>,
    ) {
        let Some(item) = library_item else {
            return;
        };
        let Some(index_path) = self.audio_data_source.index_path_for_library_item(item) else {
            return;
        };

        self.audio_library_collection_view.selected_index_paths = vec![index_path];

        if self.audio_library_collection_view.open_container_handled {
            return;
        }

        if !self
            .audio_library_collection_view
            .expanded_detail_index_paths
            .contains(&index_path)
        {
            self.audio_library_collection_view
                .expanded_detail_index_paths
                .push(index_path);
        }
    }

    /// Port of `-[VLCLibraryAudioViewController presentLibraryItemWaitForDataSourceFinished:]`.
    pub fn present_library_item_wait_for_data_source_finished(
        &mut self,
        library_window: &LibraryWindowState,
    ) -> VlcResult<()> {
        let displayed = self.audio_data_source.displayed_collection_count;
        if displayed >= 0 && (displayed as usize) < self.audio_data_source.collection_to_display_count
        {
            return Ok(());
        }

        self.remove_observer(
            VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            Some("audioDataSource"),
        );

        let item = self.awaiting_presenting_library_item.clone();
        let view_mode = self.view_mode_segment_for_current_library_segment(library_window);
        match view_mode {
            VlcLibraryViewModeSegment::List => {
                self.present_library_item_in_table_view(item.as_ref())?;
            }
            VlcLibraryViewModeSegment::Grid => {
                self.present_library_item_in_collection_view(item.as_ref());
            }
            _ => {
                return Err(VlcError::InvalidArg(
                    "No valid view mode segment acquired, cannot present item!".to_string(),
                ));
            }
        }

        self.awaiting_presenting_library_item = None;
        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController presentLibraryItem:]`.
    pub fn present_library_item(
        &mut self,
        library_window: &mut LibraryWindowState,
        library_item: Option<VlcMediaLibraryItem>,
    ) -> VlcResult<()> {
        let Some(item) = library_item else {
            return Ok(());
        };

        let segment_type = match item.kind {
            VlcMediaLibraryItemKind::Album => VlcLibrarySegmentType::AlbumsMusicSub,
            VlcMediaLibraryItemKind::Artist => VlcLibrarySegmentType::ArtistsMusicSub,
            VlcMediaLibraryItemKind::Genre => VlcLibrarySegmentType::GenresMusicSub,
            VlcMediaLibraryItemKind::MediaItem => VlcLibrarySegmentType::SongsMusicSub,
        };

        self.awaiting_presenting_library_item = Some(item);

        let segment_already_selected = segment_type == library_window.library_segment_type;
        let displayed = self.audio_data_source.displayed_collection_count;
        let ready = displayed >= 0
            && (displayed as usize) >= self.audio_data_source.collection_to_display_count;

        if segment_already_selected
            && !self.audio_data_source.displayed_collection_updating
            && ready
        {
            return self.present_library_item_wait_for_data_source_finished(library_window);
        }

        self.register_observer(
            VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            "presentLibraryItemWaitForDataSourceFinished:",
            Some("audioDataSource".to_string()),
        );

        if !segment_already_selected {
            library_window.library_segment_type = segment_type;
            library_window.select_sidebar_segment(segment_type);
        }

        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController libraryModelUpdated:]`.
    pub fn library_model_updated(
        &mut self,
        library_window: &mut LibraryWindowState,
    ) -> VlcResult<()> {
        if !library_window.is_audio_controller_active
            || library_window.embedded_video_playback_active
        {
            return Ok(());
        }

        let audio_count = library_window.number_of_audio_media;
        let showing_placeholder = library_window.showing_placeholder;
        let showing_audio_library = library_window.showing_audio_library;

        if (audio_count == 0 && !showing_placeholder)
            || (audio_count > 0 && !showing_audio_library)
        {
            self.update_presented_view(library_window)?;
        }

        Ok(())
    }

    /// Port of `-[VLCLibraryAudioViewController libraryModelLongLoadStarted:]`.
    pub fn library_model_long_load_started(&mut self, library_window: &mut LibraryWindowState) {
        if self.connected {
            self.audio_data_source.disconnect();
            self.audio_group_data_source.disconnect();
        }

        library_window.show_loading_overlay();
    }

    /// Port of `-[VLCLibraryAudioViewController libraryModelLongLoadFinished:]`.
    pub fn library_model_long_load_finished(&mut self, library_window: &mut LibraryWindowState) {
        if self.connected {
            self.audio_data_source.connect();
            self.audio_group_data_source.connect();
        }

        library_window.hide_loading_overlay();
    }

    /// Port of `-[VLCLibraryAudioViewController updateHeaderForTableView:withRepresentedItem:fallbackTitle:fallbackDetail:]`.
    pub fn update_header_for_table_view(
        &mut self,
        table_view_id: &str,
        represented_item: Option<VlcLibraryRepresentedItem>,
        fallback_title: &str,
        fallback_detail: &str,
    ) {
        let is_target_table = table_view_id == self.audio_collection_selection_table_view.id
            || table_view_id == self.audio_group_selection_table_view.id
            || self
                .audio_group_data_source
                .table_views
                .iter()
                .any(|id| id == table_view_id);

        if !is_target_table {
            return;
        }

        if let Some(item) = represented_item {
            self.audio_collection_header_view.represented_item = Some(item);
        } else {
            self.audio_collection_header_view
                .update_with_represented_item(None, fallback_title, fallback_detail);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_sets_constraints_insets_and_observers() {
        let mut window = LibraryWindowState::default();
        window.safe_top_inset = 32.0;
        window.songs_table_header_height = 24.0;

        let ctrl = VlcLibraryAudioViewController::new(&window);
        assert_eq!(ctrl.placeholder_image_view_size_constraints().len(), 2);
        assert_eq!(
            ctrl.placeholder_image_view_size_constraints()[0].constant,
            PLACEHOLDER_IMAGE_VIEW_SIZE_PT
        );
        assert_eq!(ctrl.observers.len(), 6);
        assert!(ctrl.audio_library_collection_view.selectable);
        assert!(ctrl.audio_library_collection_view.allows_multiple_selection);
        assert!(ctrl.audio_group_selection_table_view.style_full_width);
        assert_eq!(
            ctrl.audio_song_table_view_scroll_view.clip_content_insets,
            EdgeInsets::new(56.0, 0.0, 80.0, 0.0)
        );
    }

    #[test]
    fn update_presented_view_switches_between_grid_list_no_results_and_placeholder() {
        let mut window = LibraryWindowState::default();
        window.library_segment_type = VlcLibrarySegmentType::SongsMusicSub;
        let mut ctrl = VlcLibraryAudioViewController::new(&window);

        // Empty with no filter -> placeholder
        ctrl.present_audio_view(&mut window).unwrap();
        assert!(window.showing_placeholder);
        let placeholder = window.placeholder_displayed.as_ref().unwrap();
        assert!(placeholder.2.contains("music tracks"));

        // Empty with active filter -> no results
        ctrl.audio_data_source.filter_string = "miles".to_string();
        ctrl.present_audio_view(&mut window).unwrap();
        assert!(window.no_results_displayed);

        // Populated songs segment in list mode -> songs table shown
        ctrl.audio_data_source.collection_to_display_count = 3;
        ctrl.present_audio_view(&mut window).unwrap();
        assert!(window.showing_audio_library);
        assert!(!ctrl.audio_song_table_view_scroll_view.hidden);
        assert!(ctrl.audio_library_split_view.hidden);
        assert!(ctrl.audio_collection_view_scroll_view.hidden);
        assert_eq!(window.segmented_control_updated_count, 1);
    }

    #[test]
    fn present_library_item_handles_immediate_and_deferred_presentation() {
        let mut window = LibraryWindowState::default();
        window.library_segment_type = VlcLibrarySegmentType::AlbumsMusicSub;
        window.preferences.album_library_view_mode = VlcLibraryViewModeSegment::Grid;

        let mut ctrl = VlcLibraryAudioViewController::new(&window);
        let album = VlcMediaLibraryItem::new(42, VlcMediaLibraryItemKind::Album, "Kind of Blue");
        let idx = IndexPath::new(0, 2);
        ctrl.audio_data_source.index_path_by_item_id.insert(42, idx);
        ctrl.audio_data_source.collection_to_display_count = 5;
        ctrl.audio_data_source.displayed_collection_count = 5;

        // Already on matching segment & data loaded -> selects immediately
        ctrl.present_library_item(&mut window, Some(album.clone()))
            .unwrap();
        assert_eq!(ctrl.audio_library_collection_view.selected_index_paths, vec![idx]);
        assert_eq!(
            ctrl.audio_library_collection_view.expanded_detail_index_paths,
            vec![idx]
        );
        assert!(ctrl.awaiting_presenting_library_item.is_none());

        // Switching to a different segment (Artist) -> registers observer and updates window segment
        let artist = VlcMediaLibraryItem::new(99, VlcMediaLibraryItemKind::Artist, "Miles Davis");
        ctrl.audio_data_source.row_by_item_id.insert(99, 1);
        window.preferences.artist_library_view_mode = VlcLibraryViewModeSegment::List;
        ctrl.present_library_item(&mut window, Some(artist)).unwrap();
        assert_eq!(window.library_segment_type, VlcLibrarySegmentType::ArtistsMusicSub);
        assert_eq!(
            window.selected_sidebar_segment,
            Some(VlcLibrarySegmentType::ArtistsMusicSub)
        );
        assert_eq!(ctrl.observers.len(), 7);

        // Complete data load notification -> selects row and cleans up observer
        ctrl.present_library_item_wait_for_data_source_finished(&window)
            .unwrap();
        assert_eq!(ctrl.observers.len(), 6);
        assert_eq!(ctrl.audio_collection_selection_table_view.selected_rows, vec![1]);
        assert!(ctrl.awaiting_presenting_library_item.is_none());
    }

    #[test]
    fn long_load_and_header_updates_respect_connection_and_table_membership() {
        let mut window = LibraryWindowState::default();
        let mut ctrl = VlcLibraryAudioViewController::new(&window);
        ctrl.connected = true;
        ctrl.audio_data_source.connect();
        ctrl.audio_group_data_source.connect();

        ctrl.library_model_long_load_started(&mut window);
        assert!(window.loading_overlay_visible);
        assert!(!ctrl.audio_data_source.connected);
        assert!(!ctrl.audio_group_data_source.connected);

        ctrl.library_model_long_load_finished(&mut window);
        assert!(!window.loading_overlay_visible);
        assert!(ctrl.audio_data_source.connected);
        assert!(ctrl.audio_group_data_source.connected);

        // Unrelated table should not modify header
        ctrl.update_header_for_table_view("audioSongTableView", None, "Ignored", "Detail");
        assert!(ctrl.audio_collection_header_view.fallback_title.is_empty());

        // Group selection table updates fallback header
        ctrl.update_header_for_table_view(
            "audioGroupSelectionTableView",
            None,
            "All Albums",
            "12 Albums",
        );
        assert_eq!(ctrl.audio_collection_header_view.fallback_title, "All Albums");
        assert_eq!(ctrl.audio_collection_header_view.fallback_detail, "12 Albums");
    }
}
