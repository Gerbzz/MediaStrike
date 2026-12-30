//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewRecentlyAddedCarouselContainerView.h`.
//!
//! Upstream copyright & license provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewRecentlyAddedCarouselContainerView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`, compatible with upstream `LGPL-2.1-or-later` /
//!   `GPL-2.0-or-later` provenance).
//!
//! Upstream Objective-C header declares:
//! `@interface VLCLibraryHomeViewRecentlyAddedCarouselContainerView : VLCLibraryHomeViewBaseCarouselContainerView`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, importing
//! `VLCLibraryHomeViewBaseCarouselContainerView.h` and
//! `library/VLCLibraryDataTypes.h`, with:
//! - `- (instancetype)initWithGroup:(VLCMediaLibraryParentGroupType)group;`
//! - `- (instancetype)init NS_UNAVAILABLE;`

use std::fmt;

use crate::prelude::*;

/// Objective-C runtime class name declared in
/// `VLCLibraryHomeViewRecentlyAddedCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_CONTAINER_VIEW_CLASS: &str =
    "VLCLibraryHomeViewRecentlyAddedCarouselContainerView";

/// Direct Objective-C superclass imported from `VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_CONTAINER_VIEW_SUPERCLASS: &str =
    "VLCLibraryHomeViewBaseCarouselContainerView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_NONNULL_ASSUMED: bool = true;

/// Notification name observed for displayed collection changes
/// (`VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Collection view item identifier configured on the media container data source
/// (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default carousel item height (`VLCUIUnits.carouselViewItemViewHeight`).
pub const DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT: f64 = 180.0;

/// Default carousel video item width (`VLCUIUnits.carouselViewVideoItemViewWidth`).
pub const DEFAULT_CAROUSEL_VIEW_VIDEO_ITEM_WIDTH: f64 = DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT / 9.0 * 16.0;

/// Media library parent group selector (`VLCMediaLibraryParentGroupType` from
/// `library/VLCLibraryDataTypes.h` extending `enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    /// `VLC_ML_PARENT_UNKNOWN`
    #[default]
    Unknown = 0,
    /// `VLC_ML_PARENT_ALBUM`
    Album = 1,
    /// `VLC_ML_PARENT_ARTIST`
    Artist = 2,
    /// `VLC_ML_PARENT_SHOW`
    Show = 3,
    /// `VLC_ML_PARENT_GENRE`
    Genre = 4,
    /// `VLC_ML_PARENT_GROUP`
    Group = 5,
    /// `VLC_ML_PARENT_FOLDER`
    Folder = 6,
    /// `VLC_ML_PARENT_PLAYLIST`
    Playlist = 7,
    /// Audio library section.
    AudioLibrary = 8,
    /// Recent audios section.
    RecentAudios = 9,
    /// Recent videos section (first home video group).
    RecentVideos = 10,
    /// Video library section.
    VideoLibrary = 11,
    /// Recently added videos carousel group.
    RecentlyAddedVideos = 12,
    /// Recently added audios carousel group.
    RecentlyAddedAudios = 13,
    /// Favorite audios carousel group.
    FavoriteAudios = 14,
    /// Most played audios carousel group.
    MostPlayedAudios = 15,
    /// All favorites group (last enum entry in upstream header).
    AllFavorites = 16,
}

/// Exact-case upstream type alias for `VLCMediaLibraryParentGroupType`.
#[allow(non_camel_case_types)]
pub type VLCMediaLibraryParentGroupType = VlcMediaLibraryParentGroupType;

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `NSUInteger` (`usize`) discriminant to [`VlcMediaLibraryParentGroupType`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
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

    /// Returns the raw `NSUInteger` (`usize`) discriminant for this group.
    pub const fn as_raw(self) -> usize {
        self as usize
    }

    /// Returns `true` if this group is accepted by
    /// `-[VLCLibraryHomeViewRecentlyAddedCarouselContainerView initWithGroup:]`.
    pub const fn is_recently_added_carousel_group(self) -> bool {
        matches!(self, Self::RecentlyAddedVideos | Self::RecentlyAddedAudios)
    }

    /// Returns the localized section title key associated with the group descriptor.
    pub const fn section_title(self) -> &'static str {
        match self {
            Self::RecentlyAddedVideos => "Recently added videos",
            Self::RecentlyAddedAudios => "Recently added music",
            Self::RecentVideos => "Recents",
            Self::VideoLibrary => "Library",
            Self::AudioLibrary => "Audio Library",
            Self::RecentAudios => "Recent Audios",
            Self::FavoriteAudios => "Favorite Audios",
            Self::MostPlayedAudios => "Most Played Audios",
            Self::AllFavorites => "All Favorites",
            Self::Album => "Album",
            Self::Artist => "Artist",
            Self::Show => "Show",
            Self::Genre => "Genre",
            Self::Group => "Group",
            Self::Folder => "Folder",
            Self::Playlist => "Playlist",
            Self::Unknown => "Unknown",
        }
    }

    /// Returns the `VLCLibraryModel` data selector name for recently-added carousel groups.
    pub const fn library_model_data_selector(self) -> Option<&'static str> {
        match self {
            Self::RecentlyAddedVideos => Some("listOfRecentlyAddedVideoMedia"),
            Self::RecentlyAddedAudios => Some("listOfRecentlyAddedAudioMedia"),
            Self::RecentVideos => Some("listOfRecentMedia"),
            Self::VideoLibrary => Some("listOfVideoMedia"),
            _ => None,
        }
    }
}

impl fmt::Display for VlcMediaLibraryParentGroupType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.section_title())
    }
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio` in `VLCUIUnits.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    /// Default square/compact item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioDefaultItem`).
    #[default]
    DefaultItem = 0,
    /// Video item aspect ratio (`VLCLibraryCollectionViewItemAspectRatioVideoItem`).
    VideoItem = 1,
}

/// Exact-case upstream type alias for `VLCLibraryCollectionViewItemAspectRatio`.
#[allow(non_camel_case_types)]
pub type VLCLibraryCollectionViewItemAspectRatio = VlcLibraryCollectionViewItemAspectRatio;

/// Pure-Rust representation of `NSSize` for carousel item sizing.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RecentlyAddedItemSize {
    pub width: f64,
    pub height: f64,
}

impl RecentlyAddedItemSize {
    /// Creates a new item size `(width, height)`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Section header state corresponding to `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RecentlyAddedSectionHeaderState {
    /// Section heading text (`headerView.title`).
    pub title: String,
    /// Number of items displayed in the section (`headerView.itemCount`).
    pub item_count: usize,
    /// Whether the section header can navigate to a full library view (`headerView.navigable`).
    pub navigable: bool,
}

/// Delegate configuration corresponding to `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RecentlyAddedCollectionViewDelegateState {
    /// Configured item aspect ratio (`itemsAspectRatio`).
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
    /// Explicit static item size (`staticItemSize`), if overridden for video carousels.
    pub static_item_size: Option<RecentlyAddedItemSize>,
}

/// Group descriptor corresponding to `VLCLibraryMediaCollectionViewGroupDescriptor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecentlyAddedGroupDescriptor {
    /// Media library group represented by this descriptor.
    pub group: VlcMediaLibraryParentGroupType,
    /// Display title (`name`).
    pub name: String,
    /// Data source selector on `VLCLibraryModel` (`libraryModelDataSelector`).
    pub library_model_data_selector: &'static str,
    /// Whether the collection uses a horizontal bar layout (`isHorizontalBarCollectionView`).
    pub is_horizontal_bar_collection_view: bool,
}

impl RecentlyAddedGroupDescriptor {
    /// Constructs a descriptor for a recently-added carousel group.
    pub fn try_new(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        if !group.is_recently_added_carousel_group() {
            return Err(VlcError::InvalidArg(format!(
                "expected RecentlyAddedVideos or RecentlyAddedAudios group, got {group:?}"
            )));
        }

        let selector = group.library_model_data_selector().ok_or_else(|| {
            VlcError::InvalidArg(format!("missing model selector for group {group:?}"))
        })?;

        Ok(Self {
            group,
            name: group.section_title().to_string(),
            library_model_data_selector: selector,
            is_horizontal_bar_collection_view: true,
        })
    }
}

/// Data source state corresponding to `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecentlyAddedMediaDataSourceState {
    /// Collection view item reuse identifier (`collectionViewItemIdentifier`).
    pub collection_view_item_identifier: String,
    /// Attached group descriptor (`groupDescriptor`).
    pub group_descriptor: Option<RecentlyAddedGroupDescriptor>,
    /// Whether `-setup` has been executed on the data source.
    pub is_setup: bool,
    /// Number of `reloadData` invocations on the data source.
    pub reload_count: u64,
}

impl Default for RecentlyAddedMediaDataSourceState {
    fn default() -> Self {
        Self {
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            group_descriptor: None,
            is_setup: false,
            reload_count: 0,
        }
    }
}

/// Shared interface contract inherited from `VLCLibraryHomeViewBaseCarouselContainerView.h`.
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

    /// Routes the header's "Open Library" action (`-openLibrary:`).
    fn open_library(&mut self);

    /// Triggers a reload of the carousel data (`-reloadData`).
    fn reload_data(&mut self);

    /// Handles `displayedCollectionChanged:` notifications.
    fn displayed_collection_changed(&mut self, item_count: usize);
}

/// Pure-Rust representation of
/// `@interface VLCLibraryHomeViewRecentlyAddedCarouselContainerView : VLCLibraryHomeViewBaseCarouselContainerView`.
///
/// Mirrors the header's designated initializer `initWithGroup:` while omitting a parameterless
/// `Default` / `new` constructor to preserve `- (instancetype)init NS_UNAVAILABLE;`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    group_descriptor: RecentlyAddedGroupDescriptor,
    header_view: RecentlyAddedSectionHeaderState,
    data_source: RecentlyAddedMediaDataSourceState,
    collection_view_delegate: RecentlyAddedCollectionViewDelegateState,
    item_height: f64,
    number_of_rows: usize,
    hidden: bool,
    is_setup: bool,
    collection_view_reload_count: u64,
    library_open_count: u64,
}

/// Exact-case upstream type alias for `VLCLibraryHomeViewRecentlyAddedCarouselContainerView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeViewRecentlyAddedCarouselContainerView =
    VlcLibraryHomeViewRecentlyAddedCarouselContainerView;

impl fmt::Display for VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}(group={}, title={:?}, items={}, hidden={})",
            VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_CONTAINER_VIEW_CLASS,
            self.group_descriptor.group,
            self.header_view.title,
            self.header_view.item_count,
            self.hidden
        )
    }
}

impl VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    /// Designated initializer mirroring
    /// `- (instancetype)initWithGroup:(VLCMediaLibraryParentGroupType)group;`.
    ///
    /// Accepts `VLCMediaLibraryParentGroupTypeRecentlyAddedVideos` or
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedAudios`. Any other group returns
    /// `Err(VlcError::InvalidArg(_))`.
    pub fn init_with_group(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        let descriptor = RecentlyAddedGroupDescriptor::try_new(group)?;
        let item_height = DEFAULT_CAROUSEL_VIEW_ITEM_HEIGHT;

        let mut view = Self {
            group_descriptor: descriptor,
            header_view: RecentlyAddedSectionHeaderState::default(),
            data_source: RecentlyAddedMediaDataSourceState::default(),
            collection_view_delegate: RecentlyAddedCollectionViewDelegateState::default(),
            item_height,
            number_of_rows: 1,
            hidden: true,
            is_setup: false,
            collection_view_reload_count: 0,
            library_open_count: 0,
        };

        view.setup();
        if group == VlcMediaLibraryParentGroupType::RecentlyAddedVideos {
            view.collection_view_delegate.items_aspect_ratio =
                VlcLibraryCollectionViewItemAspectRatio::VideoItem;
            view.collection_view_delegate.static_item_size = Some(RecentlyAddedItemSize::new(
                DEFAULT_CAROUSEL_VIEW_VIDEO_ITEM_WIDTH,
                view.item_height,
            ));
        }
        view.data_source.group_descriptor = Some(view.group_descriptor.clone());
        view.setup_header();

        Ok(view)
    }

    /// Returns the `VLCMediaLibraryParentGroupType` assigned to this container.
    pub const fn group(&self) -> VlcMediaLibraryParentGroupType {
        self.group_descriptor.group
    }

    /// Returns the resolved [`RecentlyAddedGroupDescriptor`] for this container.
    pub const fn group_descriptor(&self) -> &RecentlyAddedGroupDescriptor {
        &self.group_descriptor
    }

    /// Returns a read-only view of the section header state (`headerView`).
    pub const fn header_view(&self) -> &RecentlyAddedSectionHeaderState {
        &self.header_view
    }

    /// Returns a read-only view of the media container data source (`dataSource`).
    pub const fn data_source(&self) -> &RecentlyAddedMediaDataSourceState {
        &self.data_source
    }

    /// Returns a read-only view of the collection view delegate state (`collectionViewDelegate`).
    pub const fn collection_view_delegate(&self) -> &RecentlyAddedCollectionViewDelegateState {
        &self.collection_view_delegate
    }

    /// Returns whether the container view is hidden (`hidden == (headerView.itemCount == 0)`).
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// Returns whether `-setup` has run on this container view.
    pub const fn is_setup(&self) -> bool {
        self.is_setup
    }

    /// Returns the number of times `collectionView.reloadData` has been triggered.
    pub const fn collection_view_reload_count(&self) -> u64 {
        self.collection_view_reload_count
    }

    /// Returns the number of times `open_library()` was invoked.
    pub const fn library_open_count(&self) -> u64 {
        self.library_open_count
    }
}

impl VlcLibraryHomeViewBaseCarouselContainer
    for VlcLibraryHomeViewRecentlyAddedCarouselContainerView
{
    fn item_height(&self) -> f64 {
        self.item_height
    }

    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()> {
        if !item_height.is_finite() || item_height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid carousel itemHeight: {item_height}"
            )));
        }
        self.item_height = item_height;
        if let Some(size) = &mut self.collection_view_delegate.static_item_size {
            size.height = item_height;
        }
        Ok(())
    }

    fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()> {
        if number_of_rows == 0 {
            return Err(VlcError::InvalidArg(
                "numberOfRows must be at least 1".to_string(),
            ));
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
        self.data_source.collection_view_item_identifier =
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string();
        self.data_source.is_setup = true;
    }

    fn setup_header(&mut self) {
        self.header_view.title = self.group_descriptor.name.clone();
        self.header_view.navigable = false;
    }

    fn open_library(&mut self) {
        self.library_open_count = self.library_open_count.saturating_add(1);
    }

    fn reload_data(&mut self) {
        self.data_source.reload_count = self.data_source.reload_count.saturating_add(1);
        self.collection_view_reload_count = self.collection_view_reload_count.saturating_add(1);
    }

    fn displayed_collection_changed(&mut self, item_count: usize) {
        self.header_view.item_count = item_count;
        self.hidden = self.header_view.item_count == 0;
        self.reload_data();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_metadata_and_parent_group_discriminants_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_CONTAINER_VIEW_CLASS,
            "VLCLibraryHomeViewRecentlyAddedCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_CONTAINER_VIEW_SUPERCLASS,
            "VLCLibraryHomeViewBaseCarouselContainerView"
        );
        assert!(VLC_LIBRARY_HOME_VIEW_RECENTLY_ADDED_CAROUSEL_NONNULL_ASSUMED);

        assert_eq!(VlcMediaLibraryParentGroupType::Unknown.as_raw(), 0);
        assert_eq!(VlcMediaLibraryParentGroupType::Playlist.as_raw(), 7);
        assert_eq!(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos.as_raw(),
            12
        );
        assert_eq!(
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios.as_raw(),
            13
        );
        assert_eq!(VlcMediaLibraryParentGroupType::AllFavorites.as_raw(), 16);
        assert_eq!(
            VlcMediaLibraryParentGroupType::from_raw(12),
            Some(VlcMediaLibraryParentGroupType::RecentlyAddedVideos)
        );
        assert_eq!(VlcMediaLibraryParentGroupType::from_raw(99), None);
    }

    #[test]
    fn init_with_group_configures_videos_and_audios_and_rejects_other_groups() {
        let videos = VLCLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos,
        )
        .expect("RecentlyAddedVideos is valid");
        assert!(videos.is_setup());
        assert!(videos.data_source().is_setup);
        assert_eq!(videos.header_view().title, "Recently added videos");
        assert!(!videos.header_view().navigable);
        assert_eq!(
            videos.collection_view_delegate().items_aspect_ratio,
            VLCLibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert_eq!(
            videos.collection_view_delegate().static_item_size,
            Some(RecentlyAddedItemSize::new(320.0, 180.0))
        );
        assert_eq!(
            videos.displayed_collection_changed_notification(),
            Some(
                VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
            )
        );

        let audios = VLCLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
            VLCMediaLibraryParentGroupType::RecentlyAddedAudios,
        )
        .expect("RecentlyAddedAudios is valid");
        assert_eq!(audios.header_view().title, "Recently added music");
        assert!(!audios.header_view().navigable);
        assert_eq!(
            audios.collection_view_delegate().items_aspect_ratio,
            VLCLibraryCollectionViewItemAspectRatio::DefaultItem
        );
        assert_eq!(audios.collection_view_delegate().static_item_size, None);

        assert!(matches!(
            VLCLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
                VLCMediaLibraryParentGroupType::RecentVideos,
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn displayed_collection_changed_updates_visibility_and_validates_dimensions() {
        let mut container =
            VlcLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
                VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
            )
            .expect("valid group");
        assert!(container.is_hidden());

        container.displayed_collection_changed(5);
        assert!(!container.is_hidden());
        assert_eq!(container.header_view().item_count, 5);
        assert_eq!(container.data_source().reload_count, 1);
        assert_eq!(container.collection_view_reload_count(), 1);

        container.displayed_collection_changed(0);
        assert!(container.is_hidden());
        assert_eq!(container.header_view().item_count, 0);

        assert!(container.set_item_height(216.0).is_ok());
        assert_eq!(container.item_height(), 216.0);
        assert_eq!(
            container.collection_view_delegate().static_item_size,
            Some(RecentlyAddedItemSize::new(320.0, 216.0))
        );
        assert!(matches!(
            container.set_item_height(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            container.set_item_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(container.set_number_of_rows(2).is_ok());
        assert_eq!(container.number_of_rows(), 2);
        assert!(matches!(
            container.set_number_of_rows(0),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
