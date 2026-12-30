//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewRecentlyAddedCarouselContainerView.m`
//! (and its paired interface `VLCLibraryHomeViewRecentlyAddedCarouselContainerView.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later; compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later
//! dual-provenance crate policy).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Notification posted when the displayed collection in a home-view media data source changes
/// (`VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`).
pub const DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Reuse identifier for carousel collection view items
/// (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default height of a carousel item view in points (`VLCUIUnits.carouselViewItemViewHeight`).
pub const CAROUSEL_VIEW_ITEM_VIEW_HEIGHT: f64 = 180.0;

/// Width of a video carousel item view in points (`VLCUIUnits.carouselViewVideoItemViewWidth`),
/// derived from the 16:9 aspect ratio `carouselViewItemViewHeight / 9.0 * 16.0`.
pub const CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH: f64 = CAROUSEL_VIEW_ITEM_VIEW_HEIGHT / 9.0 * 16.0;

/// Default inter-item spacing (`VLCUIUnits.mediumSpacing`).
pub const MEDIUM_SPACING: f64 = 8.0;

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

impl VlcMediaLibraryParentGroupType {
    /// Returns `true` when the group is valid for
    /// `VLCLibraryHomeViewRecentlyAddedCarouselContainerView`.
    pub const fn is_recently_added(self) -> bool {
        matches!(
            self,
            Self::RecentlyAddedVideos | Self::RecentlyAddedAudios
        )
    }
}

/// Collection view item aspect ratio (`VLCLibraryCollectionViewItemAspectRatio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// 2D size in Cocoa points (`NSSize` / `CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Descriptor mapping a `VlcMediaLibraryParentGroupType` to its library selector,
/// display title, and layout mode (`VLCLibraryMediaCollectionViewGroupDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
    pub library_model_data_selector: &'static str,
    pub name: &'static str,
    pub is_horizontal_bar_collection_view: bool,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Creates a descriptor matching `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn with_library_group(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => Ok(Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedVideoMedia",
                name: "Recently added videos",
                is_horizontal_bar_collection_view: true,
            }),
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => Ok(Self {
                group,
                library_model_data_selector: "listOfRecentlyAddedAudioMedia",
                name: "Recently added music",
                is_horizontal_bar_collection_view: true,
            }),
            VlcMediaLibraryParentGroupType::RecentVideos => Ok(Self {
                group,
                library_model_data_selector: "listOfRecentMedia",
                name: "Recents",
                is_horizontal_bar_collection_view: true,
            }),
            VlcMediaLibraryParentGroupType::VideoLibrary => Ok(Self {
                group,
                library_model_data_selector: "listOfVideoMedia",
                name: "Library",
                is_horizontal_bar_collection_view: false,
            }),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid VLCMediaLibraryParentGroupType for group descriptor: {group:?}"
            ))),
        }
    }
}

/// Section header state (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
    pub navigable: bool,
    pub library_button_action_bound: bool,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self {
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button_action_bound: false,
        }
    }
}

/// Collection view delegate sizing state (`VLCLibraryCollectionViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewDelegate {
    pub dynamic_item_sizing: bool,
    pub static_item_size: VlcSize,
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
}

impl Default for VlcLibraryCollectionViewDelegate {
    fn default() -> Self {
        Self {
            dynamic_item_sizing: false,
            static_item_size: VlcSize::new(
                CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
                CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
            ),
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
        }
    }
}

/// Data source state for home-view media container views
/// (`VLCLibraryHomeViewMediaContainerViewDataSource`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view_item_identifier: String,
    pub collection_view_attached: bool,
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub is_setup: bool,
    pub connected: bool,
    pub item_count: usize,
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource setup]`.
    pub fn setup(&mut self) {
        self.is_setup = true;
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource connect]`.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource setGroupDescriptor:]`.
    pub fn set_group_descriptor(&mut self, descriptor: VlcLibraryMediaCollectionViewGroupDescriptor) {
        self.group_descriptor = Some(descriptor);
    }

    /// Mirrors `-[VLCLibraryHomeViewMediaContainerViewDataSource collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items(&self) -> usize {
        self.item_count
    }
}

/// Carousel scroll navigation button visibility derived from the collection scroll state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcCarouselButtonVisibility {
    pub left_button_hidden: bool,
    pub right_button_hidden: bool,
}

/// Pure-Rust representation of `VLCLibraryHomeViewRecentlyAddedCarouselContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    data_source: Option<VlcLibraryHomeViewMediaContainerViewDataSource>,
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub collection_view_delegate: VlcLibraryCollectionViewDelegate,
    pub item_height: f64,
    pub number_of_rows: usize,
    pub hidden: bool,
    pub observing_collection_notification: Option<&'static str>,
    pub button_visibility: VlcCarouselButtonVisibility,
}

impl VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    /// Constructs a recently-added carousel container view (`initWithGroup:`).
    ///
    /// Returns `Err(VlcError::InvalidArg(_))` unless `group` is
    /// `RecentlyAddedVideos` or `RecentlyAddedAudios`, matching the upstream
    /// `NSParameterAssert`.
    pub fn init_with_group(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        if !group.is_recently_added() {
            return Err(VlcError::InvalidArg(format!(
                "group must be RecentlyAddedVideos or RecentlyAddedAudios, got {group:?}"
            )));
        }

        // Mirrors `[super init]` -> `[self setup]`.
        let mut view = Self {
            group_descriptor: None,
            data_source: None,
            header_view: VlcLibraryHomeViewSectionHeaderView::default(),
            collection_view_delegate: VlcLibraryCollectionViewDelegate::default(),
            item_height: CAROUSEL_VIEW_ITEM_VIEW_HEIGHT,
            number_of_rows: 1,
            hidden: false,
            observing_collection_notification: None,
            button_visibility: VlcCarouselButtonVisibility {
                left_button_hidden: true,
                right_button_hidden: true,
            },
        };
        view.base_setup();

        if group == VlcMediaLibraryParentGroupType::RecentlyAddedVideos {
            view.collection_view_delegate.items_aspect_ratio =
                VlcLibraryCollectionViewItemAspectRatio::VideoItem;
            view.collection_view_delegate.static_item_size =
                VlcSize::new(CAROUSEL_VIEW_VIDEO_ITEM_VIEW_WIDTH, view.item_height);
        }

        let descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::with_library_group(group)?;
        view.group_descriptor = Some(descriptor.clone());
        if let Some(source) = view.data_source.as_mut() {
            source.set_group_descriptor(descriptor);
        }
        view.setup_header();

        Ok(view)
    }

    fn base_setup(&mut self) {
        if self.data_source.is_none() {
            self.setup_data_source();
        }
        self.setup_header();
        self.connect();
    }

    /// Returns the notification name observed for collection updates
    /// (`displayedCollectionChangedNotification`).
    pub fn displayed_collection_changed_notification(&self) -> &'static str {
        DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
    }

    /// Initializes and binds the `VLCLibraryHomeViewMediaContainerViewDataSource`
    /// (`setupDataSource`).
    pub fn setup_data_source(&mut self) {
        let mut source = VlcLibraryHomeViewMediaContainerViewDataSource {
            collection_view_item_identifier: CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            collection_view_attached: true,
            group_descriptor: self.group_descriptor.clone(),
            is_setup: false,
            connected: false,
            item_count: 0,
        };
        source.setup();
        self.data_source = Some(source);
    }

    /// Configures the section header title from the group descriptor and disables
    /// navigation (`setupHeader`).
    pub fn setup_header(&mut self) {
        self.header_view.library_button_action_bound = true;
        if let Some(descriptor) = &self.group_descriptor {
            self.header_view.title = descriptor.name.to_string();
        }
        self.header_view.navigable = false;
    }

    /// Connects the container to its data source notification stream (`connect`).
    pub fn connect(&mut self) {
        if self.data_source.is_none() {
            return;
        }
        self.disconnect();
        let notification_name = self.displayed_collection_changed_notification();
        self.observing_collection_notification = Some(notification_name);
        if let Some(source) = self.data_source.as_mut() {
            source.connect();
        }
        self.displayed_collection_changed(false, false);
    }

    /// Disconnects notification observers and the data source (`disconnect`).
    pub fn disconnect(&mut self) {
        self.observing_collection_notification = None;
        if let Some(source) = self.data_source.as_mut() {
            source.disconnect();
        }
    }

    /// Updates the displayed item count in the data source and applies
    /// `displayedCollectionChanged:`.
    pub fn set_displayed_item_count(
        &mut self,
        item_count: usize,
        can_scroll_backward: bool,
        can_scroll_forward: bool,
    ) {
        if let Some(source) = self.data_source.as_mut() {
            source.item_count = item_count;
        }
        self.displayed_collection_changed(can_scroll_backward, can_scroll_forward);
    }

    /// Synchronizes header item count, scroll button visibility, and container visibility
    /// (`displayedCollectionChanged:`).
    pub fn displayed_collection_changed(
        &mut self,
        can_scroll_backward: bool,
        can_scroll_forward: bool,
    ) {
        let count = self
            .data_source
            .as_ref()
            .map_or(0, VlcLibraryHomeViewMediaContainerViewDataSource::number_of_items);
        self.header_view.item_count = count;
        self.button_visibility = VlcCarouselButtonVisibility {
            left_button_hidden: !can_scroll_backward,
            right_button_hidden: !can_scroll_forward,
        };
        self.hidden = self.header_view.item_count == 0;
    }

    /// Computes total carousel scroll view height matching `updateCarouselViewHeight`.
    pub fn carousel_view_height(&self) -> f64 {
        let rows = self.number_of_rows.max(1) as f64;
        rows * self.item_height + (rows - 1.0) * MEDIUM_SPACING
    }

    /// Returns a reference to the underlying data source (`dataSource`).
    pub fn data_source(&self) -> Option<&VlcLibraryHomeViewMediaContainerViewDataSource> {
        self.data_source.as_ref()
    }

    /// Returns a reference to the active group descriptor (`_groupDescriptor`).
    pub fn group_descriptor(&self) -> Option<&VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor.as_ref()
    }
}

impl fmt::Display for VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryHomeViewRecentlyAddedCarouselContainerView(title={:?}, items={}, hidden={})",
            self.header_view.title, self.header_view.item_count, self.hidden
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_recently_added_videos_sets_video_aspect_and_header() {
        let view = VlcLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
        )
        .expect("RecentlyAddedVideos must initialize cleanly");

        assert_eq!(
            view.collection_view_delegate.items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert_eq!(
            view.collection_view_delegate.static_item_size,
            VlcSize::new(320.0, 180.0)
        );
        assert_eq!(view.header_view.title, "Recently added videos");
        assert!(!view.header_view.navigable);
        assert!(view.header_view.library_button_action_bound);
        assert!(view.hidden);
        assert_eq!(
            view.displayed_collection_changed_notification(),
            DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
        );

        let ds = view.data_source().expect("data source must be configured");
        assert_eq!(
            ds.collection_view_item_identifier,
            CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert!(ds.collection_view_attached);
        assert!(ds.is_setup);
        assert!(ds.connected);
        assert_eq!(
            ds.group_descriptor
                .as_ref()
                .map(|g| g.library_model_data_selector),
            Some("listOfRecentlyAddedVideoMedia")
        );
    }

    #[test]
    fn init_recently_added_audios_keeps_default_square_item_size() {
        let view = VlcLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios,
        )
        .expect("RecentlyAddedAudios must initialize cleanly");

        assert_eq!(
            view.collection_view_delegate.items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        );
        assert_eq!(
            view.collection_view_delegate.static_item_size,
            VlcSize::new(180.0, 180.0)
        );
        assert_eq!(view.header_view.title, "Recently added music");
        assert!(!view.header_view.navigable);
        assert_eq!(
            view.group_descriptor()
                .map(|g| g.library_model_data_selector),
            Some("listOfRecentlyAddedAudioMedia")
        );
    }

    #[test]
    fn init_rejects_non_recently_added_groups() {
        for invalid in [
            VlcMediaLibraryParentGroupType::Unknown,
            VlcMediaLibraryParentGroupType::RecentVideos,
            VlcMediaLibraryParentGroupType::VideoLibrary,
            VlcMediaLibraryParentGroupType::AudioLibrary,
            VlcMediaLibraryParentGroupType::AllFavorites,
        ] {
            let err = VlcLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(invalid)
                .expect_err("non-recently-added group must be rejected");
            assert!(matches!(err, VlcError::InvalidArg(_)));
        }
    }

    #[test]
    fn displayed_collection_changed_toggles_visibility_and_scroll_buttons() {
        let mut view = VlcLibraryHomeViewRecentlyAddedCarouselContainerView::init_with_group(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
        )
        .unwrap();

        assert!(view.hidden);
        assert_eq!(view.header_view.item_count, 0);

        view.set_displayed_item_count(5, false, true);
        assert!(!view.hidden);
        assert_eq!(view.header_view.item_count, 5);
        assert!(view.button_visibility.left_button_hidden);
        assert!(!view.button_visibility.right_button_hidden);

        view.set_displayed_item_count(0, false, false);
        assert!(view.hidden);
        assert_eq!(view.header_view.item_count, 0);
        assert!(view.button_visibility.left_button_hidden);
        assert!(view.button_visibility.right_button_hidden);
    }
}
