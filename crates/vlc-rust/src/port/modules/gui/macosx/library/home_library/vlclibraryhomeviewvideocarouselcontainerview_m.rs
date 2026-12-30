//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoCarouselContainerView.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoCarouselContainerView.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later dual-licensed codebase.

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification posted when the media container data source updates its displayed collection.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Reuse identifier for `VLCLibraryCarouselCollectionViewItem`.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default height (in points) of a carousel item view (`VLCUIUnits.carouselViewItemViewHeight`).
pub const VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT: f64 = 180.0;

/// Default width (in points) of a 16:9 video carousel item view (`VLCUIUnits.carouselViewVideoItemViewWidth`).
pub const VLC_UI_UNITS_CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH: f64 =
    VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT / 9.0 * 16.0;

/// Localized header title used when displaying the `RecentVideos` group in the carousel.
pub const RECENTLY_WATCHED_HEADER_TITLE: &str = "Recently watched";

/// 2D size in UI points (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    /// Creates a new `VlcSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Collection view item aspect ratio modes (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Media library parent group categories (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Sidebar library segment identifiers (`VLCLibrarySegmentType`).
///
/// Numeric values are persisted by window restoration and match upstream definitions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinelSegment = -1,
    #[default]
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
    BrowseSegmentType = 16,
    BrowseBookmarkedLocationSubSegmentType = 17,
    StreamsSegmentType = 18,
    HistorySegmentType = 19,
    SearchSegmentType = 20,
    HighSentinelSegment = 21,
}

/// Descriptor binding a media library parent group to its model selector and display metadata
/// (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
    pub library_model_data_selector: String,
    pub name: String,
    pub is_horizontal_bar_collection_view: bool,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Constructs a descriptor for `group`, matching `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn with_library_group(group: VlcMediaLibraryParentGroupType) -> Self {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedVideoMedia".to_string(),
                is_horizontal_bar_collection_view: true,
                name: "Recently added videos".to_string(),
            },
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedAudioMedia".to_string(),
                is_horizontal_bar_collection_view: true,
                name: "Recently added music".to_string(),
            },
            VlcMediaLibraryParentGroupType::RecentVideos => Self {
                group,
                library_model_data_selector: "listOfRecentMedia".to_string(),
                is_horizontal_bar_collection_view: true,
                name: "Recents".to_string(),
            },
            VlcMediaLibraryParentGroupType::VideoLibrary => Self {
                group,
                library_model_data_selector: "listOfVideoMedia".to_string(),
                is_horizontal_bar_collection_view: false,
                name: "Library".to_string(),
            },
            _ => Self {
                group: VlcMediaLibraryParentGroupType::Unknown,
                library_model_data_selector: String::new(),
                is_horizontal_bar_collection_view: false,
                name: String::new(),
            },
        }
    }

    /// Validated constructor returning `Err(VlcError::InvalidArg)` for unsupported groups.
    pub fn try_with_library_group(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        let descriptor = Self::with_library_group(group);
        if descriptor.group == VlcMediaLibraryParentGroupType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "unsupported library group descriptor: {group:?}"
            )));
        }
        Ok(descriptor)
    }
}

/// Collection view delegate configuration (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewDelegate {
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
    pub static_item_size: VlcSize,
    pub dynamic_item_sizing: bool,
}

impl Default for VlcLibraryCollectionViewDelegate {
    fn default() -> Self {
        Self {
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
            static_item_size: VlcSize::new(
                VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
                VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
            ),
            dynamic_item_sizing: false,
        }
    }
}

/// Section header state (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
}

/// Data source backing the home view video carousel (`VLCLibraryHomeViewMediaContainerViewDataSource`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view_bound: bool,
    pub collection_view_item_identifier: String,
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub item_count: usize,
    pub is_setup: bool,
    pub is_connected: bool,
    pub reload_count: usize,
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Creates an unconfigured data source instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes internal data source observers and layout hooks (`-[... setup]`).
    pub fn setup(&mut self) {
        self.is_setup = true;
    }

    /// Connects the data source to the media library model (`-[... connect]`).
    pub fn connect(&mut self) {
        self.is_connected = true;
    }

    /// Disconnects the data source from the media library model (`-[... disconnect]`).
    pub fn disconnect(&mut self) {
        self.is_connected = false;
    }

    /// Reloads items from the configured descriptor (`-[... reloadData]`).
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Navigation sidebar controller target used by `openLibrary:`
/// (`VLCLibraryWindowNavigationSidebarViewController`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryWindowNavigationSidebarViewController {
    pub selected_segment: Option<VlcLibrarySegmentType>,
}

impl VlcLibraryWindowNavigationSidebarViewController {
    /// Selects the given navigation segment (`-[... selectSegment:]`).
    pub fn select_segment(&mut self, segment: VlcLibrarySegmentType) {
        self.selected_segment = Some(segment);
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewVideoCarouselContainerView`.
///
/// Mirrors the properties, setup sequence, group descriptor binding, empty-collection
/// hiding rule for `RecentVideos`, and `openLibrary:` navigation of the macOS UI class.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoCarouselContainerView {
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub video_group: VlcMediaLibraryParentGroupType,
    pub data_source: Option<VlcLibraryHomeViewMediaContainerViewDataSource>,
    pub collection_view_delegate: VlcLibraryCollectionViewDelegate,
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub item_height: f64,
    pub number_of_rows: usize,
    pub hidden: bool,
    pub left_button_hidden: bool,
    pub right_button_hidden: bool,
    pub can_scroll_backward: bool,
    pub can_scroll_forward: bool,
}

impl Default for VlcLibraryHomeViewVideoCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewVideoCarouselContainerView {
    /// Creates a new video carousel container view with base carousel defaults.
    pub fn new() -> Self {
        let item_height = VLC_UI_UNITS_CAROUSEL_VIEW_ITEM_VIEW_HEIGHT;
        Self {
            group_descriptor: None,
            video_group: VlcMediaLibraryParentGroupType::Unknown,
            data_source: None,
            collection_view_delegate: VlcLibraryCollectionViewDelegate {
                items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
                static_item_size: VlcSize::new(item_height, item_height),
                dynamic_item_sizing: false,
            },
            header_view: VlcLibraryHomeViewSectionHeaderView::default(),
            item_height,
            number_of_rows: 1,
            hidden: false,
            left_button_hidden: true,
            right_button_hidden: true,
            can_scroll_backward: false,
            can_scroll_forward: false,
        }
    }

    /// Runs the base carousel `setup` pipeline (`setupView` -> `setupDataSource` -> `connect`).
    pub fn setup(&mut self) {
        if self.data_source.is_none() {
            self.setup_data_source();
        }
        self.connect();
    }

    /// Returns the notification name listened to for collection updates
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView displayedCollectionChangedNotification]`).
    pub const fn displayed_collection_changed_notification(&self) -> &'static str {
        VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
    }

    /// Configures the delegate aspect ratio, 16:9 video item size, and carousel data source
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView setupDataSource]`).
    pub fn setup_data_source(&mut self) {
        self.collection_view_delegate.items_aspect_ratio =
            VlcLibraryCollectionViewItemAspectRatio::VideoItem;
        self.collection_view_delegate.static_item_size = VlcSize::new(
            VLC_UI_UNITS_CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH,
            self.item_height,
        );

        let mut data_source = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        data_source.collection_view_item_identifier =
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string();
        data_source.collection_view_bound = true;
        data_source.setup();
        self.data_source = Some(data_source);
    }

    /// Connects the data source and triggers an initial collection-changed update.
    pub fn connect(&mut self) {
        if let Some(data_source) = self.data_source.as_mut() {
            data_source.connect();
        }
        self.displayed_collection_changed();
    }

    /// Disconnects the data source.
    pub fn disconnect(&mut self) {
        if let Some(data_source) = self.data_source.as_mut() {
            data_source.disconnect();
        }
    }

    /// Assigns the group descriptor, synchronizes `video_group` and data source descriptor,
    /// updates the header title, and refreshes visibility
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView setGroupDescriptor:]`).
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    ) {
        self.video_group = group_descriptor.group;
        if let Some(data_source) = self.data_source.as_mut() {
            data_source.group_descriptor = Some(group_descriptor.clone());
        }
        self.header_view.title =
            if self.video_group == VlcMediaLibraryParentGroupType::RecentVideos {
                RECENTLY_WATCHED_HEADER_TITLE.to_string()
            } else {
                group_descriptor.name.clone()
            };
        self.group_descriptor = Some(group_descriptor);
        self.displayed_collection_changed();
    }

    /// Updates item count, carousel scroll buttons, and auto-hides the view when
    /// `video_group == RecentVideos` and `item_count == 0`
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView displayedCollectionChanged:]`).
    pub fn displayed_collection_changed(&mut self) {
        let count = self
            .data_source
            .as_ref()
            .map(|ds| ds.item_count)
            .unwrap_or(0);
        self.header_view.item_count = count;
        self.update_carousel_button_visibility();
        self.hidden = self.video_group == VlcMediaLibraryParentGroupType::RecentVideos
            && self.header_view.item_count == 0;
    }

    /// Convenience helper to update the underlying data source item count and invoke
    /// `displayed_collection_changed`.
    pub fn notify_collection_count_changed(&mut self, item_count: usize) {
        if let Some(data_source) = self.data_source.as_mut() {
            data_source.item_count = item_count;
        }
        self.displayed_collection_changed();
    }

    /// Navigates the library window's navigation sidebar to the Video segment
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView openLibrary:]`).
    pub fn open_library(&self, nav_sidebar: &mut VlcLibraryWindowNavigationSidebarViewController) {
        nav_sidebar.select_segment(VlcLibrarySegmentType::VideoSegmentType);
    }

    /// Updates the displayed video group if it differs from the current descriptor's group
    /// (`-[VLCLibraryHomeViewVideoCarouselContainerView setVideoGroup:]`).
    pub fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType) {
        if self
            .group_descriptor
            .as_ref()
            .is_some_and(|descriptor| descriptor.group == group)
        {
            return;
        }

        let descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::with_library_group(group);
        self.set_group_descriptor(descriptor);
    }

    /// Updates the item height while preserving the configured item width.
    pub fn set_item_height(&mut self, item_height: f64) {
        if (item_height - self.item_height).abs() <= f64::EPSILON {
            return;
        }
        self.item_height = item_height;
        self.collection_view_delegate.static_item_size.height = item_height;
    }

    /// Updates scroll button visibility from carousel scroll capabilities.
    pub fn update_carousel_button_visibility(&mut self) {
        self.left_button_hidden = !self.can_scroll_backward;
        self.right_button_hidden = !self.can_scroll_forward;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_data_source_configures_video_aspect_ratio_and_16_by_9_size() {
        let mut view = VlcLibraryHomeViewVideoCarouselContainerView::new();
        assert_eq!(
            view.displayed_collection_changed_notification(),
            VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
        );

        view.setup();

        assert_eq!(
            view.collection_view_delegate.items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert!(
            (view.collection_view_delegate.static_item_size.width - 320.0).abs() < 1e-9
        );
        assert!(
            (view.collection_view_delegate.static_item_size.height - 180.0).abs() < 1e-9
        );

        let ds = view.data_source.as_ref().expect("data source must be created");
        assert!(ds.is_setup);
        assert!(ds.is_connected);
        assert!(ds.collection_view_bound);
        assert_eq!(
            ds.collection_view_item_identifier,
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
    }

    #[test]
    fn set_group_descriptor_maps_recent_videos_title_and_other_group_names() {
        let mut view = VlcLibraryHomeViewVideoCarouselContainerView::new();
        view.setup();

        view.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);
        assert_eq!(view.video_group, VlcMediaLibraryParentGroupType::RecentVideos);
        assert_eq!(view.header_view.title, RECENTLY_WATCHED_HEADER_TITLE);
        assert_eq!(
            view.data_source
                .as_ref()
                .and_then(|ds| ds.group_descriptor.as_ref())
                .map(|d| d.group),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );

        view.set_video_group(VlcMediaLibraryParentGroupType::RecentlyAddedVideos);
        assert_eq!(
            view.video_group,
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos
        );
        assert_eq!(view.header_view.title, "Recently added videos");

        view.set_video_group(VlcMediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(view.header_view.title, "Library");
    }

    #[test]
    fn recent_videos_hides_only_when_empty() {
        let mut view = VlcLibraryHomeViewVideoCarouselContainerView::new();
        view.setup();
        view.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);

        assert_eq!(view.header_view.item_count, 0);
        assert!(view.hidden);

        view.notify_collection_count_changed(3);
        assert_eq!(view.header_view.item_count, 3);
        assert!(!view.hidden);

        view.notify_collection_count_changed(0);
        assert!(view.hidden);

        // Non-RecentVideos group remains visible even when empty.
        view.set_video_group(VlcMediaLibraryParentGroupType::RecentlyAddedVideos);
        assert_eq!(view.header_view.item_count, 0);
        assert!(!view.hidden);
    }

    #[test]
    fn set_video_group_noop_on_same_group_and_open_library_selects_video_segment() {
        let mut view = VlcLibraryHomeViewVideoCarouselContainerView::new();
        view.setup();
        view.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);

        // Mutate header title manually to verify set_video_group returns early if unchanged.
        view.header_view.title = "Custom Marker".to_string();
        view.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);
        assert_eq!(view.header_view.title, "Custom Marker");

        let mut nav_sidebar = VlcLibraryWindowNavigationSidebarViewController::default();
        view.open_library(&mut nav_sidebar);
        assert_eq!(
            nav_sidebar.selected_segment,
            Some(VlcLibrarySegmentType::VideoSegmentType)
        );
    }
}
