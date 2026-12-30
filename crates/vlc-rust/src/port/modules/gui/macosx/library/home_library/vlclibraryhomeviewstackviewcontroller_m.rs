//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewStackViewController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! LGPL-2.1-or-later as distributed with MediaStrike.

#![allow(dead_code, unused_imports)]

use crate::prelude::*;

/// Notification emitted when the library's recent audio media list is reset.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";

/// Notification emitted when a recent audio media item is deleted.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";

/// `VLCUIUnits.largeSpacing` from `modules/gui/macosx/views/VLCUIUnits.m`.
pub const VLC_UI_UNITS_LARGE_SPACING: f64 = 16.0;

/// AppKit `NSLayoutPriorityDefaultHigh`.
pub const NS_LAYOUT_PRIORITY_DEFAULT_HIGH: f32 = 750.0;

/// Mirrors `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Mirrors `NSEdgeInsets`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl VlcEdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Mirrors `VLCMediaLibraryParentGroupType` from `VLCLibraryDataTypes.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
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
    pub const fn from_usize(value: usize) -> Option<Self> {
        match value {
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

    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

/// Mirrors `VLCAudioLibrarySegment` from `VLCLibraryAudioDataSource.h`.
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

/// Represents a media library item conforming to `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub group_type: VlcMediaLibraryParentGroupType,
}

impl VlcMediaLibraryItem {
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        group_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            group_type,
        }
    }
}

/// Layout orientation mirroring `NSUserInterfaceLayoutOrientation` /
/// `NSLayoutConstraintOrientation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VlcLayoutOrientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Layout attribute mirroring `NSLayoutAttribute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcLayoutAttribute {
    Left,
    Right,
    Leading,
    Trailing,
}

/// Layout relation mirroring `NSLayoutRelation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VlcLayoutRelation {
    #[default]
    Equal,
}

/// Stack view distribution mirroring `NSStackViewDistribution`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VlcStackViewDistribution {
    #[default]
    GravityAreas,
    Fill,
}

/// Auto Layout constraint descriptor mirroring `NSLayoutConstraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLayoutConstraint {
    pub id: u64,
    pub view_id: u64,
    pub first_attribute: VlcLayoutAttribute,
    pub relation: VlcLayoutRelation,
    pub second_attribute: VlcLayoutAttribute,
    pub target_is_safe_area: bool,
    pub multiplier: f64,
    pub constant: f64,
    pub active: bool,
}

/// Stack view state mirroring AppKit `NSStackView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStackView {
    pub spacing: f64,
    pub orientation: VlcLayoutOrientation,
    pub alignment: VlcLayoutAttribute,
    pub distribution: VlcStackViewDistribution,
    pub vertical_hugging_priority: f32,
    pub arranged_subviews: Vec<u64>,
    pub constraints: Vec<VlcLayoutConstraint>,
    pub supports_macos_26_safe_area: bool,
}

impl Default for VlcStackView {
    fn default() -> Self {
        Self {
            spacing: 0.0,
            orientation: VlcLayoutOrientation::Horizontal,
            alignment: VlcLayoutAttribute::Leading,
            distribution: VlcStackViewDistribution::GravityAreas,
            vertical_hugging_priority: 250.0,
            arranged_subviews: Vec::new(),
            constraints: Vec::new(),
            supports_macos_26_safe_area: false,
        }
    }
}

impl VlcStackView {
    pub fn new(supports_macos_26_safe_area: bool) -> Self {
        Self {
            supports_macos_26_safe_area,
            ..Self::default()
        }
    }

    pub fn add_arranged_subview(&mut self, view_id: u64) {
        if !self.arranged_subviews.contains(&view_id) {
            self.arranged_subviews.push(view_id);
        }
    }

    pub fn insert_arranged_subview(&mut self, view_id: u64, index: usize) {
        self.arranged_subviews.retain(|&id| id != view_id);
        let bounded = index.min(self.arranged_subviews.len());
        self.arranged_subviews.insert(bounded, view_id);
    }

    pub fn remove_arranged_subview(&mut self, view_id: u64) {
        self.arranged_subviews.retain(|&id| id != view_id);
    }

    pub fn add_constraints(&mut self, constraints: &[VlcLayoutConstraint]) {
        self.constraints.extend_from_slice(constraints);
    }

    pub fn remove_constraints(&mut self, constraints: &[VlcLayoutConstraint]) {
        self.constraints
            .retain(|existing| !constraints.iter().any(|c| c.id == existing.id));
    }
}

/// Concrete container view class corresponding to the views instantiated in
/// `VLCLibraryHomeViewStackViewController.m`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerKind {
    ActionsView,
    VideoCarousel,
    AudioCarousel,
    RecentlyAddedCarousel,
    BrowseCarousel,
    VideoGrid,
}

impl ContainerKind {
    /// Returns `true` for subclasses of `VLCLibraryHomeViewBaseCarouselContainerView`.
    pub const fn is_base_carousel_container_view(self) -> bool {
        matches!(
            self,
            Self::VideoCarousel
                | Self::AudioCarousel
                | Self::RecentlyAddedCarousel
                | Self::BrowseCarousel
        )
    }

    /// Returns `true` for `VLCLibraryHomeViewVideoGridContainerView`.
    pub const fn is_video_grid_container_view(self) -> bool {
        matches!(self, Self::VideoGrid)
    }

    /// Returns `true` for views conforming to `VLCLibraryHomeViewVideoContainerView`.
    pub const fn conforms_to_video_container_view(self) -> bool {
        matches!(self, Self::VideoCarousel | Self::VideoGrid)
    }

    /// Returns `true` for views conforming to `VLCLibraryItemPresentingCapable`.
    pub const fn conforms_to_item_presenting_capable(self) -> bool {
        matches!(self, Self::VideoGrid)
    }
}

/// Represents a managed view / container view in `VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeContainerView {
    pub id: u64,
    pub kind: ContainerKind,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constraints_with_superview: Vec<VlcLayoutConstraint>,
    pub video_group: Option<VlcMediaLibraryParentGroupType>,
    pub audio_library_segment: Option<VlcAudioLibrarySegment>,
    pub connected: bool,
    pub reload_count: u64,
    pub static_item_size: VlcSize,
    pub section_inset: VlcEdgeInsets,
    pub minimum_line_spacing: f64,
    pub minimum_interitem_spacing: f64,
    pub presented_items: Vec<VlcMediaLibraryItem>,
}

impl HomeContainerView {
    fn new(id: u64, kind: ContainerKind) -> Self {
        Self {
            id,
            kind,
            translates_autoresizing_mask_into_constraints: true,
            constraints_with_superview: Vec::new(),
            video_group: None,
            audio_library_segment: None,
            connected: false,
            reload_count: 0,
            static_item_size: VlcSize::default(),
            section_inset: VlcEdgeInsets::default(),
            minimum_line_spacing: 0.0,
            minimum_interitem_spacing: 0.0,
            presented_items: Vec::new(),
        }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn reload_data(&mut self) {
        if self.kind.is_base_carousel_container_view() {
            self.reload_count += 1;
        }
    }

    pub fn present_library_item(&mut self, item: VlcMediaLibraryItem) {
        if self.kind.conforms_to_item_presenting_capable() {
            self.presented_items.push(item);
        }
    }
}

/// Rust port of `VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeViewStackViewController {
    containers: Vec<HomeContainerView>,
    actions_view: Option<HomeContainerView>,
    recents_view_id: Option<u64>,
    audio_recents_view_id: Option<u64>,
    recently_added_videos_view_id: Option<u64>,
    recently_added_audio_view_id: Option<u64>,
    browse_view_id: Option<u64>,
    collections_stack_view: Option<VlcStackView>,
    collection_view_item_size: VlcSize,
    collection_view_minimum_line_spacing: f64,
    collection_view_minimum_interitem_spacing: f64,
    collection_view_section_inset: VlcEdgeInsets,
    registered_notifications: Vec<&'static str>,
    number_of_recent_audio_media: usize,
    next_id: u64,
}

impl Default for VlcLibraryHomeViewStackViewController {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Drop for VlcLibraryHomeViewStackViewController {
    fn drop(&mut self) {
        self.teardown();
    }
}

impl VlcLibraryHomeViewStackViewController {
    /// Allocates and runs `setup`, mirroring `-[VLCLibraryHomeViewStackViewController init]`.
    pub fn new(number_of_recent_audio_media: usize) -> Self {
        let mut controller = Self {
            containers: Vec::new(),
            actions_view: None,
            recents_view_id: None,
            audio_recents_view_id: None,
            recently_added_videos_view_id: None,
            recently_added_audio_view_id: None,
            browse_view_id: None,
            collections_stack_view: None,
            collection_view_item_size: VlcSize::default(),
            collection_view_minimum_line_spacing: 0.0,
            collection_view_minimum_interitem_spacing: 0.0,
            collection_view_section_inset: VlcEdgeInsets::default(),
            registered_notifications: Vec::new(),
            number_of_recent_audio_media,
            next_id: 1,
        };
        controller.setup();
        controller
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Mirrors `dealloc` notification cleanup.
    pub fn teardown(&mut self) {
        self.registered_notifications.clear();
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setup]`.
    pub fn setup(&mut self) {
        self.registered_notifications.clear();
        self.registered_notifications
            .push(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET);
        self.registered_notifications
            .push(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED);

        self.containers.clear();
        self.generate_custom_containers();
        self.generate_generic_collection_view_containers();
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController generateCustomContainers]`.
    pub fn generate_custom_containers(&mut self) {
        let actions_id = self.alloc_id();
        self.actions_view = Some(HomeContainerView::new(actions_id, ContainerKind::ActionsView));
        self.add_actions_view_to_stack_view();

        let recents_id = self.alloc_id();
        let mut recents_view = HomeContainerView::new(recents_id, ContainerKind::VideoCarousel);
        recents_view.video_group = Some(VlcMediaLibraryParentGroupType::RecentVideos);
        self.recents_view_id = Some(recents_id);
        self.containers.push(recents_view);
        self.add_container_view_by_id_to_stack_view(recents_id);

        self.audio_recents_changed(None);

        let recently_added_videos_id = self.alloc_id();
        let mut recently_added_videos_view = HomeContainerView::new(
            recently_added_videos_id,
            ContainerKind::RecentlyAddedCarousel,
        );
        recently_added_videos_view.video_group =
            Some(VlcMediaLibraryParentGroupType::RecentlyAddedVideos);
        self.recently_added_videos_view_id = Some(recently_added_videos_id);
        self.containers.push(recently_added_videos_view);
        self.add_container_view_by_id_to_stack_view(recently_added_videos_id);

        let recently_added_audio_id = self.alloc_id();
        let mut recently_added_audio_view =
            HomeContainerView::new(recently_added_audio_id, ContainerKind::RecentlyAddedCarousel);
        recently_added_audio_view.video_group =
            Some(VlcMediaLibraryParentGroupType::RecentlyAddedAudios);
        self.recently_added_audio_view_id = Some(recently_added_audio_id);
        self.containers.push(recently_added_audio_view);
        self.add_container_view_by_id_to_stack_view(recently_added_audio_id);

        let browse_id = self.alloc_id();
        let browse_view = HomeContainerView::new(browse_id, ContainerKind::BrowseCarousel);
        self.browse_view_id = Some(browse_id);
        self.containers.push(browse_view);
        self.add_container_view_by_id_to_stack_view(browse_id);
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController recentAudioMediaPresent]`.
    pub fn recent_audio_media_present(&self) -> bool {
        self.number_of_recent_audio_media > 0
    }

    /// Updates the backing model count of recent audio media items.
    pub fn set_number_of_recent_audio_media(&mut self, count: usize) {
        self.number_of_recent_audio_media = count;
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController insertRecentItemsContainer:atIndex:]`.
    pub fn insert_recent_items_container(
        &mut self,
        mut container: HomeContainerView,
        index: usize,
    ) {
        let container_id = container.id;
        let is_base_carousel = container.kind.is_base_carousel_container_view();
        if let Some(stack_view) = self.collections_stack_view.as_mut() {
            // The Actions view precedes the library rows.
            stack_view.insert_arranged_subview(container_id, index + 1);
        }
        let constraints = self.setup_view_constraints_internal(
            container_id,
            is_base_carousel,
            &mut container.translates_autoresizing_mask_into_constraints,
        );
        container.constraints_with_superview = constraints;
        let bounded = index.min(self.containers.len());
        self.containers.insert(bounded, container);
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController removeRecentItemsContainer:]`.
    pub fn remove_recent_items_container(&mut self, container_id: u64) {
        if let Some(pos) = self.containers.iter().position(|c| c.id == container_id) {
            let mut container = self.containers.remove(pos);
            if let Some(stack_view) = self.collections_stack_view.as_mut() {
                stack_view.remove_constraints(&container.constraints_with_superview);
                stack_view.remove_arranged_subview(container.id);
            }
            container.disconnect();
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController audioRecentsChanged:]`.
    pub fn audio_recents_changed(&mut self, _notification: Option<&str>) {
        let should_show_audio_recents = self.recent_audio_media_present();
        let audio_recents_present = self.audio_recents_view_id.is_some();

        if audio_recents_present == should_show_audio_recents {
            return;
        } else if should_show_audio_recents {
            let id = self.alloc_id();
            let mut audio_recents = HomeContainerView::new(id, ContainerKind::AudioCarousel);
            audio_recents.audio_library_segment = Some(VlcAudioLibrarySegment::Recents);
            self.audio_recents_view_id = Some(id);
            self.insert_recent_items_container(audio_recents, 1);
        } else if let Some(existing_id) = self.audio_recents_view_id.take() {
            self.remove_recent_items_container(existing_id);
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController generateGenericCollectionViewContainers]`.
    pub fn generate_generic_collection_view_containers(&mut self) {
        let start = VlcMediaLibraryParentGroupType::RecentVideos.as_usize() + 1;
        let end = VlcMediaLibraryParentGroupType::VideoLibrary.as_usize();

        for i in start..=end {
            if let Some(group) = VlcMediaLibraryParentGroupType::from_usize(i) {
                let id = self.alloc_id();
                let mut container_view = HomeContainerView::new(id, ContainerKind::VideoGrid);
                container_view.video_group = Some(group);
                self.containers.push(container_view);
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController reloadData]`.
    pub fn reload_data(&mut self) {
        for container_view in &mut self.containers {
            if container_view.kind.is_base_carousel_container_view() {
                container_view.reload_data();
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController connectContainers]`.
    pub fn connect_containers(&mut self) {
        for container in &mut self.containers {
            container.connect();
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController disconnectContainers]`.
    pub fn disconnect_containers(&mut self) {
        for container in &mut self.containers {
            container.disconnect();
        }
    }

    fn setup_view_constraints_internal(
        &mut self,
        view_id: u64,
        is_base_carousel: bool,
        translates_mask: &mut bool,
    ) -> Vec<VlcLayoutConstraint> {
        let Some(stack_view) = self.collections_stack_view.as_ref() else {
            return Vec::new();
        };

        *translates_mask = false;

        if stack_view.supports_macos_26_safe_area && !is_base_carousel {
            let leading_id = self.alloc_id();
            let trailing_id = self.alloc_id();
            let constraints = vec![
                VlcLayoutConstraint {
                    id: leading_id,
                    view_id,
                    first_attribute: VlcLayoutAttribute::Leading,
                    relation: VlcLayoutRelation::Equal,
                    second_attribute: VlcLayoutAttribute::Leading,
                    target_is_safe_area: true,
                    multiplier: 1.0,
                    constant: 0.0,
                    active: true,
                },
                VlcLayoutConstraint {
                    id: trailing_id,
                    view_id,
                    first_attribute: VlcLayoutAttribute::Trailing,
                    relation: VlcLayoutRelation::Equal,
                    second_attribute: VlcLayoutAttribute::Trailing,
                    target_is_safe_area: true,
                    multiplier: 1.0,
                    constant: 0.0,
                    active: true,
                },
            ];
            if let Some(stack) = self.collections_stack_view.as_mut() {
                stack.add_constraints(&constraints);
            }
            return constraints;
        }

        let left_id = self.alloc_id();
        let right_id = self.alloc_id();
        let constraints_with_superview = vec![
            VlcLayoutConstraint {
                id: left_id,
                view_id,
                first_attribute: VlcLayoutAttribute::Left,
                relation: VlcLayoutRelation::Equal,
                second_attribute: VlcLayoutAttribute::Left,
                target_is_safe_area: false,
                multiplier: 1.0,
                constant: 0.0,
                active: true,
            },
            VlcLayoutConstraint {
                id: right_id,
                view_id,
                first_attribute: VlcLayoutAttribute::Right,
                relation: VlcLayoutRelation::Equal,
                second_attribute: VlcLayoutAttribute::Right,
                target_is_safe_area: false,
                multiplier: 1.0,
                constant: 0.0,
                active: true,
            },
        ];

        if let Some(stack) = self.collections_stack_view.as_mut() {
            stack.add_constraints(&constraints_with_superview);
        }

        constraints_with_superview
    }

    fn add_actions_view_to_stack_view(&mut self) {
        let Some((view_id, is_base_carousel, mut translates)) = self.actions_view.as_ref().map(|v| {
            (
                v.id,
                v.kind.is_base_carousel_container_view(),
                v.translates_autoresizing_mask_into_constraints,
            )
        }) else {
            return;
        };

        if let Some(stack_view) = self.collections_stack_view.as_mut() {
            stack_view.add_arranged_subview(view_id);
        } else {
            return;
        }

        let constraints =
            self.setup_view_constraints_internal(view_id, is_base_carousel, &mut translates);
        if let Some(actions_view) = self.actions_view.as_mut() {
            actions_view.translates_autoresizing_mask_into_constraints = translates;
            actions_view.constraints_with_superview = constraints;
        }
    }

    fn add_container_view_by_id_to_stack_view(&mut self, container_id: u64) {
        let Some(pos) = self.containers.iter().position(|c| c.id == container_id) else {
            return;
        };

        let is_base_carousel = self.containers[pos].kind.is_base_carousel_container_view();
        let mut translates = self.containers[pos].translates_autoresizing_mask_into_constraints;

        if let Some(stack_view) = self.collections_stack_view.as_mut() {
            stack_view.add_arranged_subview(container_id);
        } else {
            return;
        }

        let constraints =
            self.setup_view_constraints_internal(container_id, is_base_carousel, &mut translates);
        if let Some(container) = self.containers.get_mut(pos) {
            container.translates_autoresizing_mask_into_constraints = translates;
            container.constraints_with_superview = constraints;
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setCollectionsStackView:]`.
    pub fn set_collections_stack_view(&mut self, mut stack_view: VlcStackView) {
        if let Some(old_stack) = self.collections_stack_view.as_mut() {
            for container_view in &self.containers {
                if !container_view.constraints_with_superview.is_empty() {
                    old_stack.remove_constraints(&container_view.constraints_with_superview);
                }
            }
        }

        stack_view.spacing = VLC_UI_UNITS_LARGE_SPACING;
        stack_view.orientation = VlcLayoutOrientation::Vertical;
        stack_view.alignment = VlcLayoutAttribute::Leading;
        stack_view.distribution = VlcStackViewDistribution::Fill;
        stack_view.vertical_hugging_priority = NS_LAYOUT_PRIORITY_DEFAULT_HIGH;
        stack_view.arranged_subviews.clear();

        self.collections_stack_view = Some(stack_view);

        self.add_actions_view_to_stack_view();

        let container_ids: Vec<u64> = self.containers.iter().map(|c| c.id).collect();
        for container_id in container_ids {
            self.add_container_view_by_id_to_stack_view(container_id);
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setCollectionViewItemSize:]`.
    pub fn set_collection_view_item_size(&mut self, item_size: VlcSize) {
        self.collection_view_item_size = item_size;
        for container_view in &mut self.containers {
            if container_view.kind.is_video_grid_container_view() {
                container_view.static_item_size = item_size;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setCollectionViewSectionInset:]`.
    pub fn set_collection_view_section_inset(&mut self, section_inset: VlcEdgeInsets) {
        self.collection_view_section_inset = section_inset;
        for container_view in &mut self.containers {
            if container_view.kind.is_video_grid_container_view() {
                container_view.section_inset = section_inset;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setCollectionViewMinimumLineSpacing:]`.
    pub fn set_collection_view_minimum_line_spacing(&mut self, minimum_line_spacing: f64) {
        self.collection_view_minimum_line_spacing = minimum_line_spacing;
        for container_view in &mut self.containers {
            if container_view.kind.is_video_grid_container_view() {
                container_view.minimum_line_spacing = minimum_line_spacing;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController setCollectionViewMinimumInteritemSpacing:]`.
    pub fn set_collection_view_minimum_interitem_spacing(
        &mut self,
        minimum_interitem_spacing: f64,
    ) {
        self.collection_view_minimum_interitem_spacing = minimum_interitem_spacing;
        for container_view in &mut self.containers {
            if container_view.kind.is_video_grid_container_view() {
                container_view.minimum_interitem_spacing = minimum_interitem_spacing;
            }
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController containerViewForGroup:]`.
    pub fn container_view_for_group(
        &self,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<&HomeContainerView> {
        self.containers.iter().find(|container| {
            container.kind.conforms_to_video_container_view()
                && container.video_group == Some(group)
        })
    }

    /// Mutable counterpart to `container_view_for_group`.
    pub fn container_view_for_group_mut(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
    ) -> Option<&mut HomeContainerView> {
        self.containers.iter_mut().find(|container| {
            container.kind.conforms_to_video_container_view()
                && container.video_group == Some(group)
        })
    }

    /// Mirrors `-[VLCLibraryHomeViewStackViewController presentLibraryItem:]`.
    pub fn present_library_item(&mut self, library_item: Option<VlcMediaLibraryItem>) -> bool {
        let Some(item) = library_item else {
            return false;
        };

        let Some(container_view) =
            self.container_view_for_group_mut(VlcMediaLibraryParentGroupType::VideoLibrary)
        else {
            return false;
        };

        if !container_view.kind.conforms_to_item_presenting_capable() {
            return false;
        }

        container_view.present_library_item(item);
        true
    }

    pub fn containers(&self) -> &[HomeContainerView] {
        &self.containers
    }

    pub fn actions_view(&self) -> Option<&HomeContainerView> {
        self.actions_view.as_ref()
    }

    pub fn recents_view(&self) -> Option<&HomeContainerView> {
        let id = self.recents_view_id?;
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn audio_recents_view(&self) -> Option<&HomeContainerView> {
        let id = self.audio_recents_view_id?;
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn recently_added_videos_view(&self) -> Option<&HomeContainerView> {
        let id = self.recently_added_videos_view_id?;
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn recently_added_audio_view(&self) -> Option<&HomeContainerView> {
        let id = self.recently_added_audio_view_id?;
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn browse_view(&self) -> Option<&HomeContainerView> {
        let id = self.browse_view_id?;
        self.containers.iter().find(|c| c.id == id)
    }

    pub fn collections_stack_view(&self) -> Option<&VlcStackView> {
        self.collections_stack_view.as_ref()
    }

    pub fn collection_view_item_size(&self) -> VlcSize {
        self.collection_view_item_size
    }

    pub fn collection_view_minimum_line_spacing(&self) -> f64 {
        self.collection_view_minimum_line_spacing
    }

    pub fn collection_view_minimum_interitem_spacing(&self) -> f64 {
        self.collection_view_minimum_interitem_spacing
    }

    pub fn collection_view_section_inset(&self) -> VlcEdgeInsets {
        self.collection_view_section_inset
    }

    pub fn registered_notifications(&self) -> &[&'static str] {
        &self.registered_notifications
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_containers_and_notifications_without_recent_audio() {
        let controller = VlcLibraryHomeViewStackViewController::new(0);

        assert_eq!(
            controller.registered_notifications(),
            &[
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
            ]
        );
        assert!(controller.actions_view().is_some());
        assert!(controller.audio_recents_view().is_none());
        // RecentsVideo, RecentlyAddedVideos, RecentlyAddedAudio, Browse, VideoLibrary
        assert_eq!(controller.containers().len(), 5);
        assert_eq!(
            controller.recents_view().and_then(|v| v.video_group),
            Some(VlcMediaLibraryParentGroupType::RecentVideos)
        );
        assert!(
            controller
                .container_view_for_group(VlcMediaLibraryParentGroupType::VideoLibrary)
                .is_some()
        );
    }

    #[test]
    fn toggles_audio_recents_container_on_notification_and_updates_stack_view() {
        let mut controller = VlcLibraryHomeViewStackViewController::new(0);
        controller.set_collections_stack_view(VlcStackView::new(true));

        let stack = controller.collections_stack_view().unwrap();
        assert_eq!(stack.spacing, VLC_UI_UNITS_LARGE_SPACING);
        assert_eq!(stack.orientation, VlcLayoutOrientation::Vertical);
        assert_eq!(stack.alignment, VlcLayoutAttribute::Leading);
        assert_eq!(stack.distribution, VlcStackViewDistribution::Fill);
        assert_eq!(stack.arranged_subviews.len(), 6); // actions + 5 containers

        // Non-carousel views (ActionsView and VideoGrid) use safeAreaLayoutGuide on macOS 26+
        let actions_id = controller.actions_view().unwrap().id;
        let actions_constraints: Vec<_> = stack
            .constraints
            .iter()
            .filter(|c| c.view_id == actions_id)
            .collect();
        assert_eq!(actions_constraints.len(), 2);
        assert!(actions_constraints.iter().all(|c| c.target_is_safe_area));

        // Add recent audio media and trigger notification
        controller.set_number_of_recent_audio_media(3);
        controller.audio_recents_changed(Some(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET));

        assert_eq!(controller.containers().len(), 6);
        let audio_recents = controller.audio_recents_view().unwrap();
        assert_eq!(
            audio_recents.audio_library_segment,
            Some(VlcAudioLibrarySegment::Recents)
        );
        assert_eq!(controller.containers()[1].id, audio_recents.id);
        assert_eq!(
            controller.collections_stack_view().unwrap().arranged_subviews[2],
            audio_recents.id
        );

        // Removing recent audio disconnects and removes the container
        controller.set_number_of_recent_audio_media(0);
        controller.audio_recents_changed(Some(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED));
        assert!(controller.audio_recents_view().is_none());
        assert_eq!(controller.containers().len(), 5);
        assert_eq!(
            controller.collections_stack_view().unwrap().arranged_subviews.len(),
            6
        );
    }

    #[test]
    fn propagates_layout_settings_reloads_carousels_and_presents_items() {
        let mut controller = VlcLibraryHomeViewStackViewController::new(2);

        controller.connect_containers();
        assert!(controller.containers().iter().all(|c| c.connected));

        controller.reload_data();
        for c in controller.containers() {
            if c.kind.is_base_carousel_container_view() {
                assert_eq!(c.reload_count, 1);
            } else {
                assert_eq!(c.reload_count, 0);
            }
        }

        let item_size = VlcSize::new(220.0, 140.0);
        let inset = VlcEdgeInsets::new(10.0, 12.0, 10.0, 12.0);
        controller.set_collection_view_item_size(item_size);
        controller.set_collection_view_section_inset(inset);
        controller.set_collection_view_minimum_line_spacing(12.0);
        controller.set_collection_view_minimum_interitem_spacing(8.0);

        let video_grid = controller
            .container_view_for_group(VlcMediaLibraryParentGroupType::VideoLibrary)
            .unwrap();
        assert_eq!(video_grid.static_item_size, item_size);
        assert_eq!(video_grid.section_inset, inset);
        assert_eq!(video_grid.minimum_line_spacing, 12.0);
        assert_eq!(video_grid.minimum_interitem_spacing, 8.0);

        assert!(!controller.present_library_item(None));
        let item = VlcMediaLibraryItem::new(
            42,
            "Sample Movie",
            VlcMediaLibraryParentGroupType::VideoLibrary,
        );
        assert!(controller.present_library_item(Some(item.clone())));

        let video_grid = controller
            .container_view_for_group(VlcMediaLibraryParentGroupType::VideoLibrary)
            .unwrap();
        assert_eq!(video_grid.presented_items, vec![item]);

        controller.disconnect_containers();
        assert!(controller.containers().iter().all(|c| !c.connected));
    }
}
