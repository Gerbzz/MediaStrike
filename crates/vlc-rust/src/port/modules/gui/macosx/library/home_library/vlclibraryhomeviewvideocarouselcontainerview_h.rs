//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoCarouselContainerView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoCarouselContainerView.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryHomeViewVideoCarouselContainerView`] mirroring the Objective-C
//! `@interface VLCLibraryHomeViewVideoCarouselContainerView :
//! VLCLibraryHomeViewBaseCarouselContainerView<VLCLibraryHomeViewVideoContainerView>`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, along with the inherited
//! carousel container contract and adopted `VLCLibraryHomeViewVideoContainerView` protocol.

use std::fmt;

use crate::prelude::*;

/// Objective-C runtime class name declared in
/// `VLCLibraryHomeViewVideoCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_VIEW_CLASS: &str =
    "VLCLibraryHomeViewVideoCarouselContainerView";

/// Direct Objective-C superclass imported from
/// `library/home-library/VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_VIEW_SUPERCLASS: &str =
    "VLCLibraryHomeViewBaseCarouselContainerView";

/// Adopted Objective-C protocol imported from
/// `library/home-library/VLCLibraryHomeViewVideoContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_VIDEO_CONTAINER_PROTOCOL: &str =
    "VLCLibraryHomeViewVideoContainerView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_NONNULL_ASSUMED: bool = true;

/// Notification name returned by `displayedCollectionChangedNotification` for video carousels
/// (`VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Collection view item identifier configured on the video carousel data source
/// (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default carousel video item width baseline (`VLCUIUnits.carouselViewVideoItemViewWidth`).
pub const DEFAULT_CAROUSEL_VIEW_VIDEO_ITEM_WIDTH: f64 = 240.0;

/// Default carousel item height baseline (`VLCUIUnits.carouselViewItemViewHeight`).
pub const DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT: f64 = 180.0;

/// Video item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioVideoItem`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    /// Default square / standard aspect ratio.
    #[default]
    Default,
    /// 16:9 / widescreen video item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioVideoItem`).
    VideoItem,
}

/// Target navigation sidebar segment type routed by `-openLibrary:` (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i64)]
pub enum VlcLibrarySegmentType {
    /// Video library segment (`VLCLibraryVideoSegmentType = 3`).
    Video = 3,
}

/// Media library parent group type (`VLCMediaLibraryParentGroupType` from
/// `VLCLibraryDataTypes.h` and `vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u64)]
pub enum VlcMediaLibraryParentGroupType {
    /// Unknown parent group (`VLC_ML_PARENT_UNKNOWN = 0`).
    #[default]
    Unknown = 0,
    /// Album group (`VLC_ML_PARENT_ALBUM = 1`).
    Album = 1,
    /// Artist group (`VLC_ML_PARENT_ARTIST = 2`).
    Artist = 2,
    /// Show group (`VLC_ML_PARENT_SHOW = 3`).
    Show = 3,
    /// Genre group (`VLC_ML_PARENT_GENRE = 4`).
    Genre = 4,
    /// Group (`VLC_ML_PARENT_GROUP = 5`).
    Group = 5,
    /// Folder group (`VLC_ML_PARENT_FOLDER = 6`).
    Folder = 6,
    /// Playlist group (`VLC_ML_PARENT_PLAYLIST = 7`).
    Playlist = 7,
    /// Audio library (`VLCMediaLibraryParentGroupTypeAudioLibrary = 8`).
    AudioLibrary = 8,
    /// Recent audios (`VLCMediaLibraryParentGroupTypeRecentAudios = 9`).
    RecentAudios = 9,
    /// Recent videos (`VLCMediaLibraryParentGroupTypeRecentVideos = 10`).
    RecentVideos = 10,
    /// Full video library (`VLCMediaLibraryParentGroupTypeVideoLibrary = 11`).
    VideoLibrary = 11,
    /// Recently added videos (`VLCMediaLibraryParentGroupTypeRecentlyAddedVideos = 12`).
    RecentlyAddedVideos = 12,
    /// Recently added audios (`VLCMediaLibraryParentGroupTypeRecentlyAddedAudios = 13`).
    RecentlyAddedAudios = 13,
    /// Favorite audios (`VLCMediaLibraryParentGroupTypeFavoriteAudios = 14`).
    FavoriteAudios = 14,
    /// Most played audios (`VLCMediaLibraryParentGroupTypeMostPlayedAudios = 15`).
    MostPlayedAudios = 15,
    /// All favorites (`VLCMediaLibraryParentGroupTypeAllFavorites = 16`).
    AllFavorites = 16,
}

/// Exact-case upstream type alias for `VLCMediaLibraryParentGroupType`.
#[allow(non_camel_case_types)]
pub type VLCMediaLibraryParentGroupType = VlcMediaLibraryParentGroupType;

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `NSUInteger` (`u64`) discriminant to [`VlcMediaLibraryParentGroupType`].
    ///
    /// Returns `None` if `raw` does not match a known upstream enum value.
    pub const fn from_raw(raw: u64) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            8 => Some(Self::AudioLibrary),
            9 => Some(Self::RecentAudios),
            10 => Some(Self::RecentVideos),
            11 => Some(Self::VideoLibrary),
            12 => Some(Self::RecentlyAddedVideos),
            13 => Some(Self::RecentlyAddedAudios),
            14 => Some(Self::FavoriteAudios),
            15 => Some(Self::MostPlayedAudios),
            16 => Some(Self::AllFavorites),
            _ => None,
        }
    }

    /// Returns the raw `NSUInteger` (`u64`) discriminant.
    pub const fn as_raw(self) -> u64 {
        self as u64
    }

    /// Returns `true` when this group is one of the contiguous home-library video groups
    /// (`RecentVideos` through `VideoLibrary`, plus `RecentlyAddedVideos`).
    pub const fn is_video_home_group(self) -> bool {
        matches!(
            self,
            Self::RecentVideos | Self::VideoLibrary | Self::RecentlyAddedVideos
        )
    }

    /// Returns the default descriptor name from `VLCLibraryMediaCollectionViewGroupDescriptor`.
    pub const fn descriptor_name(self) -> &'static str {
        match self {
            Self::RecentlyAddedVideos => "Recently added videos",
            Self::RecentlyAddedAudios => "Recently added music",
            Self::RecentVideos => "Recents",
            Self::VideoLibrary => "Library",
            _ => "Unknown",
        }
    }

    /// Returns the section header title used by `VLCLibraryHomeViewVideoCarouselContainerView`.
    ///
    /// Upstream overrides `VLCMediaLibraryParentGroupTypeRecentVideos` to `"Recently watched"`
    /// and otherwise falls back to `groupDescriptor.name`.
    pub const fn carousel_header_title(self) -> &'static str {
        match self {
            Self::RecentVideos => "Recently watched",
            _ => self.descriptor_name(),
        }
    }
}

impl fmt::Display for VlcMediaLibraryParentGroupType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.carousel_header_title())
    }
}

/// Pure-Rust representation of `VLCLibraryMediaCollectionViewGroupDescriptor` from
/// `VLCLibraryMediaGroupDescriptor.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Target media library parent group (`group`).
    pub group: VlcMediaLibraryParentGroupType,
    /// Library model selector name (`libraryModelDataSelector`).
    pub library_model_data_selector: String,
    /// Display name (`name`).
    pub name: String,
    /// Whether this group uses a horizontal bar collection view (`isHorizontalBarCollectionView`).
    pub is_horizontal_bar_collection_view: bool,
}

/// Exact-case upstream type alias for `VLCLibraryMediaCollectionViewGroupDescriptor`.
#[allow(non_camel_case_types)]
pub type VLCLibraryMediaCollectionViewGroupDescriptor = VlcLibraryMediaCollectionViewGroupDescriptor;

impl Default for VlcLibraryMediaCollectionViewGroupDescriptor {
    fn default() -> Self {
        Self::new(VlcMediaLibraryParentGroupType::Unknown)
    }
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Mirrors `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn new(group: VlcMediaLibraryParentGroupType) -> Self {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => Self {
                group,
                library_model_data_selector: String::from("listOfRecentlyAddedVideoMedia"),
                name: String::from("Recently added videos"),
                is_horizontal_bar_collection_view: true,
            },
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => Self {
                group,
                library_model_data_selector: String::from("listOfRecentlyAddedAudioMedia"),
                name: String::from("Recently added music"),
                is_horizontal_bar_collection_view: true,
            },
            VlcMediaLibraryParentGroupType::RecentVideos => Self {
                group,
                library_model_data_selector: String::from("listOfRecentMedia"),
                name: String::from("Recents"),
                is_horizontal_bar_collection_view: true,
            },
            VlcMediaLibraryParentGroupType::VideoLibrary => Self {
                group,
                library_model_data_selector: String::from("listOfVideoMedia"),
                name: String::from("Library"),
                is_horizontal_bar_collection_view: false,
            },
            _ => Self {
                group: VlcMediaLibraryParentGroupType::Unknown,
                library_model_data_selector: String::new(),
                name: String::from("Unknown"),
                is_horizontal_bar_collection_view: false,
            },
        }
    }
}

/// Section header state corresponding to `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoCarouselSectionHeaderState {
    /// Section heading text (`headerView.title`).
    pub title: String,
    /// Number of items displayed in the section (`headerView.itemCount`).
    pub item_count: usize,
    /// Whether the header's library button action is wired (`openLibrary:`).
    pub library_button_bound: bool,
}

/// Collection view delegate configuration mirrored from `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoCarouselDelegateState {
    /// Aspect ratio mode (`itemsAspectRatio`).
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
    /// Static item width (`staticItemSize.width`).
    pub static_item_width: f64,
    /// Static item height (`staticItemSize.height`).
    pub static_item_height: f64,
}

impl Default for VideoCarouselDelegateState {
    fn default() -> Self {
        Self {
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::VideoItem,
            static_item_width: DEFAULT_CAROUSEL_VIEW_VIDEO_ITEM_WIDTH,
            static_item_height: DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT,
        }
    }
}

/// Data source state corresponding to `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoCarouselDataSourceState {
    /// Active group descriptor (`groupDescriptor`).
    pub group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    /// Item identifier (`collectionViewItemIdentifier`).
    pub collection_view_item_identifier: String,
    /// Whether the data source is bound to the collection view (`collectionView`).
    pub collection_view_bound: bool,
    /// Whether `-setup` has been executed on the data source.
    pub is_setup: bool,
    /// Number of `reloadData` invocations on the data source.
    pub reload_count: u64,
    /// Current item count reported by the data source.
    pub item_count: usize,
}

impl Default for VideoCarouselDataSourceState {
    fn default() -> Self {
        Self {
            group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor::default(),
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            collection_view_bound: false,
            is_setup: false,
            reload_count: 0,
            item_count: 0,
        }
    }
}

/// Shared contract inherited from `VLCLibraryHomeViewBaseCarouselContainerView`.
pub trait VlcLibraryHomeViewBaseCarouselContainer {
    /// Returns the item height (`itemHeight`).
    fn item_height(&self) -> f64;

    /// Sets the item height (`setItemHeight:`).
    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()>;

    /// Returns the configured row count (`numberOfRows`).
    fn number_of_rows(&self) -> usize;

    /// Sets the configured row count (`setNumberOfRows:`).
    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()>;

    /// Returns the notification name observed for displayed collection changes.
    fn displayed_collection_changed_notification(&self) -> Option<&'static str>;

    /// Performs full container setup (`-setup`).
    fn setup(&mut self);

    /// Initializes and attaches the carousel data source (`-setupDataSource`).
    fn setup_data_source(&mut self);

    /// Configures the section header view (`-setupHeader`).
    fn setup_header(&mut self);

    /// Triggers a reload of the carousel data (`-reloadData`).
    fn reload_data(&mut self);

    /// Handles `displayedCollectionChanged:` notifications and updates visibility.
    fn displayed_collection_changed(&mut self, notification_name: Option<&str>);

    /// Routes the header's "Open Library" action (`-openLibrary:`), returning the
    /// selected navigation sidebar segment.
    fn open_library(&mut self) -> VlcLibrarySegmentType;
}

/// Protocol contract adopted from `@protocol VLCLibraryHomeViewVideoContainerView`.
pub trait VlcLibraryHomeViewVideoContainerView {
    /// Returns the active group descriptor (`@property (readonly) groupDescriptor`).
    fn group_descriptor(&self) -> &VlcLibraryMediaCollectionViewGroupDescriptor;

    /// Returns the active video group (`@property (readwrite) videoGroup`).
    fn video_group(&self) -> VlcMediaLibraryParentGroupType;

    /// Updates the video group (`-setVideoGroup:`).
    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType);

    /// Returns the attached media container data source (`@property (readonly) dataSource`).
    fn data_source(&self) -> &VideoCarouselDataSourceState;
}

/// Pure-Rust representation of `VLCLibraryHomeViewVideoCarouselContainerView :
/// VLCLibraryHomeViewBaseCarouselContainerView<VLCLibraryHomeViewVideoContainerView>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoCarouselContainerView {
    header_view: VideoCarouselSectionHeaderState,
    collection_view_delegate: VideoCarouselDelegateState,
    data_source: VideoCarouselDataSourceState,
    group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    video_group: VlcMediaLibraryParentGroupType,
    item_height: f64,
    number_of_rows: usize,
    hidden: bool,
    is_setup: bool,
    collection_view_reload_count: u64,
    last_opened_segment: Option<VlcLibrarySegmentType>,
}

/// Exact-case upstream type alias for `VLCLibraryHomeViewVideoCarouselContainerView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeViewVideoCarouselContainerView = VlcLibraryHomeViewVideoCarouselContainerView;

impl Default for VlcLibraryHomeViewVideoCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewVideoCarouselContainerView {
    /// Creates a new [`VlcLibraryHomeViewVideoCarouselContainerView`] in its default
    /// `VLCMediaLibraryParentGroupTypeUnknown` state.
    pub fn new() -> Self {
        Self {
            header_view: VideoCarouselSectionHeaderState::default(),
            collection_view_delegate: VideoCarouselDelegateState::default(),
            data_source: VideoCarouselDataSourceState::default(),
            group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor::default(),
            video_group: VlcMediaLibraryParentGroupType::Unknown,
            item_height: DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT,
            number_of_rows: 1,
            hidden: false,
            is_setup: false,
            collection_view_reload_count: 0,
            last_opened_segment: None,
        }
    }

    /// Creates, initializes, and configures a container view for `group`.
    pub fn with_video_group(group: VlcMediaLibraryParentGroupType) -> Self {
        let mut view = Self::new();
        view.setup();
        view.set_video_group(group);
        view
    }

    /// Updates `groupDescriptor`, syncing `video_group`, `data_source.group_descriptor`,
    /// `header_view.title`, and `hidden` state via `displayed_collection_changed`.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    ) {
        self.video_group = group_descriptor.group;
        self.data_source.group_descriptor = group_descriptor.clone();
        self.header_view.title = if self.video_group == VlcMediaLibraryParentGroupType::RecentVideos
        {
            String::from("Recently watched")
        } else {
            group_descriptor.name.clone()
        };
        self.group_descriptor = group_descriptor;
        self.displayed_collection_changed(None);
    }

    /// Updates the backing item count and dispatches `displayed_collection_changed`.
    pub fn set_displayed_item_count(&mut self, item_count: usize) {
        self.data_source.item_count = item_count;
        self.displayed_collection_changed(Some(
            VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
        ));
    }

    /// Returns a read-only view of the section header state (`headerView`).
    pub const fn header_view(&self) -> &VideoCarouselSectionHeaderState {
        &self.header_view
    }

    /// Returns a read-only view of the collection view delegate state.
    pub const fn collection_view_delegate(&self) -> &VideoCarouselDelegateState {
        &self.collection_view_delegate
    }

    /// Returns whether the container view is hidden (`NSView.hidden`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Returns whether `-setup` has run on this container view.
    pub const fn is_setup(&self) -> bool {
        self.is_setup
    }

    /// Returns the number of collection view reloads performed.
    pub const fn collection_view_reload_count(&self) -> u64 {
        self.collection_view_reload_count
    }

    /// Returns the most recent segment routed by `open_library`, if any.
    pub const fn last_opened_segment(&self) -> Option<VlcLibrarySegmentType> {
        self.last_opened_segment
    }
}

impl VlcLibraryHomeViewVideoContainerView for VlcLibraryHomeViewVideoCarouselContainerView {
    fn group_descriptor(&self) -> &VlcLibraryMediaCollectionViewGroupDescriptor {
        &self.group_descriptor
    }

    fn video_group(&self) -> VlcMediaLibraryParentGroupType {
        self.video_group
    }

    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType) {
        if self.group_descriptor.group == group {
            return;
        }
        let descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::new(group);
        self.set_group_descriptor(descriptor);
    }

    fn data_source(&self) -> &VideoCarouselDataSourceState {
        &self.data_source
    }
}

impl VlcLibraryHomeViewBaseCarouselContainer for VlcLibraryHomeViewVideoCarouselContainerView {
    fn item_height(&self) -> f64 {
        self.item_height
    }

    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()> {
        if !item_height.is_finite() || item_height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid video carousel itemHeight: {item_height}"
            )));
        }
        self.item_height = item_height;
        self.collection_view_delegate.static_item_height = item_height;
        Ok(())
    }

    fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()> {
        if number_of_rows == 0 {
            return Err(VlcError::InvalidArg(String::from(
                "numberOfRows must be at least 1",
            )));
        }
        self.number_of_rows = number_of_rows;
        Ok(())
    }

    fn displayed_collection_changed_notification(&self) -> Option<&'static str> {
        Some(VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
    }

    fn setup(&mut self) {
        self.setup_data_source();
        self.setup_header();
        self.is_setup = true;
    }

    fn setup_data_source(&mut self) {
        self.collection_view_delegate.items_aspect_ratio =
            VlcLibraryCollectionViewItemAspectRatio::VideoItem;
        self.collection_view_delegate.static_item_width = DEFAULT_CAROUSEL_VIEW_VIDEO_ITEM_WIDTH;
        self.collection_view_delegate.static_item_height = self.item_height;

        self.data_source = VideoCarouselDataSourceState {
            group_descriptor: self.group_descriptor.clone(),
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            collection_view_bound: true,
            is_setup: true,
            reload_count: 0,
            item_count: self.data_source.item_count,
        };
    }

    fn setup_header(&mut self) {
        self.header_view.library_button_bound = true;
        self.header_view.title = self.video_group.carousel_header_title().to_string();
    }

    fn reload_data(&mut self) {
        self.data_source.reload_count = self.data_source.reload_count.saturating_add(1);
        self.collection_view_reload_count = self.collection_view_reload_count.saturating_add(1);
        self.displayed_collection_changed(None);
    }

    fn displayed_collection_changed(&mut self, _notification_name: Option<&str>) {
        self.header_view.item_count = self.data_source.item_count;
        self.hidden = self.video_group == VlcMediaLibraryParentGroupType::RecentVideos
            && self.header_view.item_count == 0;
    }

    fn open_library(&mut self) -> VlcLibrarySegmentType {
        let segment = VlcLibrarySegmentType::Video;
        self.last_opened_segment = Some(segment);
        segment
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_metadata_and_parent_group_discriminants_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_VIEW_CLASS,
            "VLCLibraryHomeViewVideoCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_VIEW_SUPERCLASS,
            "VLCLibraryHomeViewBaseCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_VIDEO_CONTAINER_PROTOCOL,
            "VLCLibraryHomeViewVideoContainerView"
        );
        assert!(VLC_LIBRARY_HOME_VIEW_VIDEO_CAROUSEL_CONTAINER_NONNULL_ASSUMED);

        assert_eq!(VlcMediaLibraryParentGroupType::Unknown.as_raw(), 0);
        assert_eq!(VlcMediaLibraryParentGroupType::RecentVideos.as_raw(), 10);
        assert_eq!(VlcMediaLibraryParentGroupType::VideoLibrary.as_raw(), 11);
        assert_eq!(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos.as_raw(),
            12
        );
        assert_eq!(
            VlcMediaLibraryParentGroupType::from_raw(10),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );
        assert_eq!(VlcMediaLibraryParentGroupType::from_raw(999), None);
    }

    #[test]
    fn recent_videos_hides_when_empty_and_uses_recently_watched_title() {
        let mut container = VLCLibraryHomeViewVideoCarouselContainerView::with_video_group(
            VLCMediaLibraryParentGroupType::RecentVideos,
        );
        assert!(container.is_setup());
        assert!(container.data_source().is_setup);
        assert!(container.data_source().collection_view_bound);
        assert_eq!(container.header_view().title, "Recently watched");
        assert!(container.is_hidden());

        container.set_displayed_item_count(4);
        assert_eq!(container.header_view().item_count, 4);
        assert!(!container.is_hidden());

        container.set_displayed_item_count(0);
        assert!(container.is_hidden());
    }

    #[test]
    fn setting_video_group_updates_descriptor_and_skips_redundant_assignments() {
        let mut container = VlcLibraryHomeViewVideoCarouselContainerView::new();
        container.setup();

        container.set_video_group(VlcMediaLibraryParentGroupType::RecentlyAddedVideos);
        assert_eq!(
            container.video_group(),
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos
        );
        assert_eq!(container.header_view().title, "Recently added videos");
        assert!(!container.is_hidden());
        assert_eq!(
            container.group_descriptor().library_model_data_selector,
            "listOfRecentlyAddedVideoMedia"
        );

        let before = container.clone();
        container.set_video_group(VlcMediaLibraryParentGroupType::RecentlyAddedVideos);
        assert_eq!(container, before);

        assert_eq!(container.open_library(), VlcLibrarySegmentType::Video);
        assert_eq!(
            container.last_opened_segment(),
            Some(VlcLibrarySegmentType::Video)
        );
    }

    #[test]
    fn base_carousel_properties_validate_inputs_and_reload() {
        let mut container = VlcLibraryHomeViewVideoCarouselContainerView::new();
        assert_eq!(
            container.displayed_collection_changed_notification(),
            Some(
                VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
            )
        );

        assert!(container.set_item_height(216.0).is_ok());
        assert_eq!(container.item_height(), 216.0);
        assert_eq!(
            container.collection_view_delegate().static_item_height,
            216.0
        );
        assert!(matches!(
            container.set_item_height(-10.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            container.set_item_height(f64::INFINITY),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(container.set_number_of_rows(3).is_ok());
        assert_eq!(container.number_of_rows(), 3);
        assert!(matches!(
            container.set_number_of_rows(0),
            Err(VlcError::InvalidArg(_))
        ));

        container.reload_data();
        assert_eq!(container.data_source().reload_count, 1);
        assert_eq!(container.collection_view_reload_count(), 1);
    }
}
