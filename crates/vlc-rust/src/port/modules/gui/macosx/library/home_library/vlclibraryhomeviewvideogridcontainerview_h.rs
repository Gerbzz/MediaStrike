//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoGridContainerView.h`
//! (macOS interface module — video grid container view interface and protocols).
//!
//! Provenance: Upstream `VLCLibraryHomeViewVideoGridContainerView.h`
//! Copyright (C) 2022 VLC authors and VideoLAN (Claudio Cambra).
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.

use std::collections::BTreeSet;

use crate::prelude::{VlcError, VlcResult};

/// Default medium UI spacing unit (`VLCUIUnits.mediumSpacing`).
pub const VLC_UI_MEDIUM_SPACING: f64 = 10.0;
/// Default small UI spacing unit (`VLCUIUnits.smallSpacing`).
pub const VLC_UI_SMALL_SPACING: f64 = 5.0;
/// Default video collection view item width (`VLCUIUnits.defaultVideoItemCollectionViewItemSize`).
pub const VLC_UI_DEFAULT_VIDEO_ITEM_WIDTH: f64 = 240.0;
/// Default video collection view item height (`VLCUIUnits.defaultVideoItemCollectionViewItemSize`).
pub const VLC_UI_DEFAULT_VIDEO_ITEM_HEIGHT: f64 = 190.0;
/// Height adjustment applied to vertical full-height containers to avoid top-row clipping.
pub const VLC_VERTICAL_GRID_HEIGHT_ADJUSTMENT: f64 = 15.0;

/// 2D size mirroring AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Edge insets mirroring AppKit `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl NsEdgeInsets {
    pub const ZERO: Self = Self {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    };

    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    pub fn vertical_total(self) -> f64 {
        self.top + self.bottom
    }

    pub fn horizontal_total(self) -> f64 {
        self.left + self.right
    }
}

/// Section/item index path mirroring Foundation `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct NsIndexPath {
    pub section: usize,
    pub item: usize,
}

impl NsIndexPath {
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Auto Layout constraint descriptor mirroring AppKit `NSLayoutConstraint`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct NsLayoutConstraint {
    pub identifier: String,
    pub constant_milli: i64,
    pub active: bool,
}

impl NsLayoutConstraint {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            constant_milli: 0,
            active: true,
        }
    }
}

/// Collection view scroll direction mirroring `NSCollectionViewScrollDirection`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsCollectionViewScrollDirection {
    #[default]
    Vertical,
    Horizontal,
}

/// Collection view scroll position mirroring `NSCollectionViewScrollPosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsCollectionViewScrollPosition {
    #[default]
    None,
    CenteredVertically,
    CenteredHorizontally,
}

/// Aspect ratio mode mirroring `VLCLibraryCollectionViewItemAspectRatio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem,
    VideoItem,
    AudioItem,
}

/// Media library parent group type mirroring `VLCMediaLibraryParentGroupType`
/// from `library/VLCLibraryDataTypes.h`.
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
    /// Returns `true` for video groups displayed on the home view.
    pub const fn is_home_video_group(self) -> bool {
        matches!(
            self,
            Self::RecentVideos | Self::VideoLibrary | Self::RecentlyAddedVideos
        )
    }

    /// Default human-readable group title.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Album => "Albums",
            Self::Artist => "Artists",
            Self::Show => "Shows",
            Self::Genre => "Genres",
            Self::Group => "Groups",
            Self::Folder => "Folders",
            Self::Playlist => "Playlists",
            Self::AudioLibrary => "Audio Library",
            Self::RecentAudios => "Recent Audios",
            Self::RecentVideos => "Recent Videos",
            Self::VideoLibrary => "Video Library",
            Self::RecentlyAddedVideos => "Recently Added Videos",
            Self::RecentlyAddedAudios => "Recently Added Audios",
            Self::FavoriteAudios => "Favorite Audios",
            Self::MostPlayedAudios => "Most Played Audios",
            Self::AllFavorites => "All Favorites",
        }
    }
}

/// Descriptor for a collection view library group mirroring
/// `VLCLibraryMediaCollectionViewGroupDescriptor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
    pub library_model_data_selector: String,
    pub name: String,
    pub is_horizontal_bar_collection_view: bool,
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Mirrors `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn new(group: VlcMediaLibraryParentGroupType) -> Self {
        let is_horizontal_bar_collection_view = matches!(
            group,
            VlcMediaLibraryParentGroupType::RecentVideos
                | VlcMediaLibraryParentGroupType::RecentlyAddedVideos
                | VlcMediaLibraryParentGroupType::RecentAudios
                | VlcMediaLibraryParentGroupType::RecentlyAddedAudios
                | VlcMediaLibraryParentGroupType::FavoriteAudios
                | VlcMediaLibraryParentGroupType::MostPlayedAudios
        );
        let library_model_data_selector = match group {
            VlcMediaLibraryParentGroupType::RecentVideos => "listOfRecentMedia",
            VlcMediaLibraryParentGroupType::VideoLibrary => "listOfVideoMedia",
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => "listOfRecentlyAddedVideoMedia",
            VlcMediaLibraryParentGroupType::RecentAudios => "listOfRecentAudioMedia",
            VlcMediaLibraryParentGroupType::AudioLibrary => "listOfAudioMedia",
            _ => "listOfMedia",
        };
        Self {
            group,
            library_model_data_selector: library_model_data_selector.to_string(),
            name: group.display_name().to_string(),
            is_horizontal_bar_collection_view,
        }
    }
}

/// Protocol mirroring `VLCMediaLibraryItemProtocol` for item presentation.
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn is_file_backed(&self) -> bool;
    fn favorited(&self) -> bool;
}

/// Concrete media library item for home video grid presentation and testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub library_id: i64,
    pub display_string: String,
    pub is_file_backed: bool,
    pub favorited: bool,
}

impl VlcMediaLibraryItem {
    pub fn new(library_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            is_file_backed: true,
            favorited: false,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Forward-declared collection view flow layout mirroring `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub scroll_direction: NsCollectionViewScrollDirection,
    pub header_reference_size: NsSize,
    pub section_inset: NsEdgeInsets,
    pub collection_view_content_size: NsSize,
    pub expanded_detail_index: Option<NsIndexPath>,
}

impl VlcLibraryCollectionViewFlowLayout {
    pub fn standard_layout() -> Self {
        Self {
            scroll_direction: NsCollectionViewScrollDirection::Vertical,
            header_reference_size: NsSize::ZERO,
            section_inset: NsEdgeInsets::ZERO,
            collection_view_content_size: NsSize::ZERO,
            expanded_detail_index: None,
        }
    }

    pub fn expand_detail_section_at_index(&mut self, index_path: NsIndexPath) {
        self.expanded_detail_index = Some(index_path);
    }

    pub fn collapse_detail_section(&mut self) {
        self.expanded_detail_index = None;
    }
}

impl Default for VlcLibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self::standard_layout()
    }
}

/// Forward-declared collection view delegate mirroring `VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewDelegate {
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
    pub static_item_size: NsSize,
    pub dynamic_item_sizing: bool,
}

impl Default for VlcLibraryCollectionViewDelegate {
    fn default() -> Self {
        Self {
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::VideoItem,
            static_item_size: NsSize::new(
                VLC_UI_DEFAULT_VIDEO_ITEM_WIDTH,
                VLC_UI_DEFAULT_VIDEO_ITEM_HEIGHT,
            ),
            dynamic_item_sizing: true,
        }
    }
}

/// Forward-declared collection view mirroring `VLCLibraryCollectionView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionView {
    pub posts_frame_changed_notifications: bool,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub selected_index_paths: BTreeSet<NsIndexPath>,
    pub last_scroll_position: NsCollectionViewScrollPosition,
    pub enclosing_scroll_view_content_insets: NsEdgeInsets,
}

impl Default for VlcLibraryCollectionView {
    fn default() -> Self {
        Self {
            posts_frame_changed_notifications: true,
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            selected_index_paths: BTreeSet::new(),
            last_scroll_position: NsCollectionViewScrollPosition::None,
            enclosing_scroll_view_content_insets: NsEdgeInsets::ZERO,
        }
    }
}

impl VlcLibraryCollectionView {
    pub fn select_items_at_index_paths(
        &mut self,
        index_paths: &[NsIndexPath],
        scroll_position: NsCollectionViewScrollPosition,
    ) {
        if !self.selectable {
            return;
        }
        self.selected_index_paths.clear();
        if self.allows_multiple_selection {
            for &path in index_paths {
                self.selected_index_paths.insert(path);
            }
        } else if let Some(&first) = index_paths.first() {
            self.selected_index_paths.insert(first);
        }
        self.last_scroll_position = scroll_position;
    }
}

/// Forward-declared scroll view mirroring `VLCSubScrollView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcSubScrollView {
    pub scroll_parent_y: bool,
    pub scroll_self: bool,
    pub force_hide_vertical_scroller: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
}

impl VlcSubScrollView {
    pub fn new() -> Self {
        Self {
            scroll_parent_y: true,
            scroll_self: false,
            force_hide_vertical_scroller: true,
            translates_autoresizing_mask_into_constraints: false,
        }
    }
}

/// Forward-declared section header view mirroring `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
    pub fitting_size: NsSize,
    pub translates_autoresizing_mask_into_constraints: bool,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self {
            title: String::new(),
            item_count: 0,
            fitting_size: NsSize::new(200.0, 28.0),
            translates_autoresizing_mask_into_constraints: false,
        }
    }
}

/// Data source mirroring `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub connected: bool,
    pub setup_completed: bool,
    pub items: Vec<VlcMediaLibraryItem>,
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn setup(&mut self) {
        self.setup_completed = true;
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.items.len()
        } else {
            0
        }
    }

    pub fn index_path_for_library_item(&self, library_id: i64) -> Option<NsIndexPath> {
        self.items
            .iter()
            .position(|item| item.library_id == library_id)
            .map(|idx| NsIndexPath::for_item_in_section(idx, 0))
    }
}

/// Protocol mirroring `VLCLibraryHomeViewContainerView`.
pub trait VlcLibraryHomeViewContainerView {
    fn constraints_with_superview(&self) -> &[NsLayoutConstraint];
    fn set_constraints_with_superview(&mut self, constraints: Vec<NsLayoutConstraint>);
    fn connect(&mut self);
    fn disconnect(&mut self);
}

/// Protocol mirroring `VLCLibraryHomeViewVideoContainerView`.
pub trait VlcLibraryHomeViewVideoContainerView: VlcLibraryHomeViewContainerView {
    fn group_descriptor(&self) -> Option<&VlcLibraryMediaCollectionViewGroupDescriptor>;
    fn video_group(&self) -> VlcMediaLibraryParentGroupType;
    fn data_source(&self) -> &VlcLibraryHomeViewMediaContainerViewDataSource;
    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType);
}

/// Protocol mirroring `VLCLibraryItemPresentingCapable`.
pub trait VlcLibraryItemPresentingCapable {
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol);
}

/// Pure-Rust representation of `@interface VLCLibraryHomeViewVideoGridContainerView : NSView`
/// conforming to `<VLCLibraryHomeViewVideoContainerView, VLCLibraryItemPresentingCapable>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoGridContainerView {
    collection_view: VlcLibraryCollectionView,
    collection_view_delegate: VlcLibraryCollectionViewDelegate,
    collection_view_layout: VlcLibraryCollectionViewFlowLayout,
    scroll_view: VlcSubScrollView,
    header_view: VlcLibraryHomeViewSectionHeaderView,
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    video_group: VlcMediaLibraryParentGroupType,
    data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    constraints_with_superview: Vec<NsLayoutConstraint>,
    frame_size: NsSize,
    intrinsic_content_size_valid: bool,
}

impl Default for VlcLibraryHomeViewVideoGridContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewVideoGridContainerView {
    /// Initializes the video grid container view with its subviews, delegate,
    /// layout, scroll view, header view, and connected data source.
    pub fn new() -> Self {
        let collection_view_layout = VlcLibraryCollectionViewFlowLayout::standard_layout();
        let collection_view = VlcLibraryCollectionView::default();
        let collection_view_delegate = VlcLibraryCollectionViewDelegate::default();
        let scroll_view = VlcSubScrollView::new();
        let header_view = VlcLibraryHomeViewSectionHeaderView::default();
        let mut data_source = VlcLibraryHomeViewMediaContainerViewDataSource::new();
        data_source.setup();

        let mut view = Self {
            collection_view,
            collection_view_delegate,
            collection_view_layout,
            scroll_view,
            header_view,
            group_descriptor: None,
            video_group: VlcMediaLibraryParentGroupType::Unknown,
            data_source,
            constraints_with_superview: Vec::new(),
            frame_size: NsSize::ZERO,
            intrinsic_content_size_valid: true,
        };
        view.connect();
        view
    }

    /// `@property (readonly) VLCLibraryCollectionView *collectionView;`
    pub fn collection_view(&self) -> &VlcLibraryCollectionView {
        &self.collection_view
    }

    /// Mutable access to `collectionView` for layout/data-source updates.
    pub fn collection_view_mut(&mut self) -> &mut VlcLibraryCollectionView {
        &mut self.collection_view
    }

    /// `@property (readonly) VLCLibraryCollectionViewDelegate *collectionViewDelegate;`
    pub fn collection_view_delegate(&self) -> &VlcLibraryCollectionViewDelegate {
        &self.collection_view_delegate
    }

    /// `@property (readonly) VLCLibraryCollectionViewFlowLayout *collectionViewLayout;`
    pub fn collection_view_layout(&self) -> &VlcLibraryCollectionViewFlowLayout {
        &self.collection_view_layout
    }

    /// Mutable access to `collectionViewLayout`.
    pub fn collection_view_layout_mut(&mut self) -> &mut VlcLibraryCollectionViewFlowLayout {
        &mut self.collection_view_layout
    }

    /// `@property (readonly) VLCSubScrollView *scrollView;`
    pub fn scroll_view(&self) -> &VlcSubScrollView {
        &self.scroll_view
    }

    /// `@property (readonly) VLCLibraryHomeViewSectionHeaderView *headerView;`
    pub fn header_view(&self) -> &VlcLibraryHomeViewSectionHeaderView {
        &self.header_view
    }

    /// Mutable access to the backing data source.
    pub fn data_source_mut(&mut self) -> &mut VlcLibraryHomeViewMediaContainerViewDataSource {
        &mut self.data_source
    }

    /// Sets the view's frame size.
    pub fn set_frame_size(&mut self, size: NsSize) {
        self.frame_size = size;
        self.intrinsic_content_size_valid = false;
    }

    /// Returns whether the cached intrinsic content size is currently valid.
    pub fn is_intrinsic_content_size_valid(&self) -> bool {
        self.intrinsic_content_size_valid
    }

    /// Updates the section header title and item count from the descriptor and data source.
    pub fn update_header(&mut self) {
        self.header_view.title = self
            .group_descriptor
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default();
        self.header_view.item_count = self.data_source.number_of_items_in_section(0);
    }

    /// Applies a `VLCLibraryMediaCollectionViewGroupDescriptor` and updates scroll/sizing policy.
    pub fn set_group_descriptor(
        &mut self,
        group_descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    ) {
        self.video_group = group_descriptor.group;
        let is_horizontal = group_descriptor.is_horizontal_bar_collection_view;
        self.data_source.group_descriptor = Some(group_descriptor.clone());
        self.group_descriptor = Some(group_descriptor);
        self.update_header();

        self.collection_view_layout.scroll_direction = if is_horizontal {
            NsCollectionViewScrollDirection::Horizontal
        } else {
            NsCollectionViewScrollDirection::Vertical
        };
        self.scroll_view.scroll_self = is_horizontal;
        self.collection_view_delegate.dynamic_item_sizing = !is_horizontal;
        self.intrinsic_content_size_valid = false;
    }

    /// Handles a displayed-collection change notification.
    pub fn displayed_collection_changed(&mut self) {
        self.update_header();
        self.intrinsic_content_size_valid = false;
    }

    /// Computes `intrinsicContentSize` following the layout rules in `VLCLibraryHomeViewVideoGridContainerView`.
    pub fn intrinsic_content_size(&self) -> NsSize {
        let collection_content_size = self.collection_view_layout.collection_view_content_size;
        let scroll_insets = self.collection_view.enclosing_scroll_view_content_insets;
        let layout_inset = self.collection_view_layout.section_inset;
        let insets_height = scroll_insets.vertical_total() + layout_inset.vertical_total();
        let item_height = self.collection_view_delegate.static_item_size.height;
        let header_height = self.header_view.fitting_size.height + VLC_UI_MEDIUM_SPACING;
        let width =
            scroll_insets.horizontal_total() + layout_inset.horizontal_total() + self.frame_size.width;

        if collection_content_size.height == 0.0 {
            let rough_value = item_height + insets_height + header_height;
            return NsSize::new(width, rough_value);
        }

        let is_horizontal = self
            .group_descriptor
            .as_ref()
            .is_some_and(|d| d.is_horizontal_bar_collection_view);

        if is_horizontal {
            let view_height = item_height + insets_height + VLC_UI_SMALL_SPACING + header_height;
            return NsSize::new(width, view_height);
        }

        NsSize::new(
            width,
            collection_content_size.height - VLC_VERTICAL_GRID_HEIGHT_ADJUSTMENT + header_height,
        )
    }

    /// Selects and expands the detail section for a library item if present in the data source.
    pub fn try_present_library_item(
        &mut self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> VlcResult<NsIndexPath> {
        let id = library_item.library_id();
        let index_path = self
            .data_source
            .index_path_for_library_item(id)
            .ok_or_else(|| {
                VlcError::NotFound(format!("library item {id} not found in container"))
            })?;

        self.collection_view.select_items_at_index_paths(
            &[index_path],
            NsCollectionViewScrollPosition::CenteredVertically,
        );
        self.collection_view_layout
            .expand_detail_section_at_index(index_path);
        Ok(index_path)
    }
}

impl VlcLibraryHomeViewContainerView for VlcLibraryHomeViewVideoGridContainerView {
    fn constraints_with_superview(&self) -> &[NsLayoutConstraint] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, constraints: Vec<NsLayoutConstraint>) {
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        self.data_source.disconnect();
        self.data_source.connect();
        self.update_header();
    }

    fn disconnect(&mut self) {
        self.data_source.disconnect();
    }
}

impl VlcLibraryHomeViewVideoContainerView for VlcLibraryHomeViewVideoGridContainerView {
    fn group_descriptor(&self) -> Option<&VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor.as_ref()
    }

    fn video_group(&self) -> VlcMediaLibraryParentGroupType {
        self.video_group
    }

    fn data_source(&self) -> &VlcLibraryHomeViewMediaContainerViewDataSource {
        &self.data_source
    }

    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType) {
        if self
            .group_descriptor
            .as_ref()
            .is_some_and(|d| d.group == group)
        {
            return;
        }
        let descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::new(group);
        self.set_group_descriptor(descriptor);
    }
}

impl VlcLibraryItemPresentingCapable for VlcLibraryHomeViewVideoGridContainerView {
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol) {
        let _ = self.try_present_library_item(library_item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_readonly_components_and_connects() {
        let container = VlcLibraryHomeViewVideoGridContainerView::new();
        assert!(container.collection_view().selectable);
        assert!(container.collection_view().allows_multiple_selection);
        assert_eq!(
            container.collection_view_delegate().items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert_eq!(
            container.collection_view_layout().scroll_direction,
            NsCollectionViewScrollDirection::Vertical
        );
        assert!(container.scroll_view().scroll_parent_y);
        assert!(container.scroll_view().force_hide_vertical_scroller);
        assert!(container.data_source().connected);
        assert!(container.data_source().setup_completed);
        assert_eq!(container.header_view().title, "");
        assert_eq!(container.header_view().item_count, 0);
    }

    #[test]
    fn set_video_group_configures_horizontal_and_vertical_modes() {
        let mut container = VlcLibraryHomeViewVideoGridContainerView::new();

        container.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);
        assert_eq!(
            container.video_group(),
            VlcMediaLibraryParentGroupType::RecentVideos
        );
        assert_eq!(container.header_view().title, "Recent Videos");
        assert_eq!(
            container.collection_view_layout().scroll_direction,
            NsCollectionViewScrollDirection::Horizontal
        );
        assert!(container.scroll_view().scroll_self);
        assert!(!container.collection_view_delegate().dynamic_item_sizing);

        container.set_video_group(VlcMediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(
            container.video_group(),
            VlcMediaLibraryParentGroupType::VideoLibrary
        );
        assert_eq!(container.header_view().title, "Video Library");
        assert_eq!(
            container.collection_view_layout().scroll_direction,
            NsCollectionViewScrollDirection::Vertical
        );
        assert!(!container.scroll_view().scroll_self);
        assert!(container.collection_view_delegate().dynamic_item_sizing);
    }

    #[test]
    fn intrinsic_content_size_handles_rough_horizontal_and_vertical_layouts() {
        let mut container = VlcLibraryHomeViewVideoGridContainerView::new();
        container.set_frame_size(NsSize::new(800.0, 400.0));

        // Zero content height triggers rough fallback: 190 + 0 + (28 + 10) = 228.
        let rough = container.intrinsic_content_size();
        assert_eq!(rough, NsSize::new(800.0, 228.0));

        // Horizontal bar height ignores collection content height and adds smallSpacing.
        container.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);
        container
            .collection_view_layout_mut()
            .collection_view_content_size = NsSize::new(1200.0, 500.0);
        let horiz = container.intrinsic_content_size();
        assert_eq!(horiz, NsSize::new(800.0, 233.0));

        // Vertical grid subtracts 15pt bug-avoidance offset from content height.
        container.set_video_group(VlcMediaLibraryParentGroupType::VideoLibrary);
        let vert = container.intrinsic_content_size();
        assert_eq!(vert, NsSize::new(800.0, 523.0));
    }

    #[test]
    fn present_library_item_selects_and_expands_or_reports_not_found() {
        let mut container = VlcLibraryHomeViewVideoGridContainerView::new();
        let item_a = VlcMediaLibraryItem::new(101, "Clip A");
        let item_b = VlcMediaLibraryItem::new(202, "Clip B");
        let missing = VlcMediaLibraryItem::new(999, "Missing");
        container.data_source_mut().items = vec![item_a, item_b.clone()];
        container.displayed_collection_changed();
        assert_eq!(container.header_view().item_count, 2);

        let err = container.try_present_library_item(&missing).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));

        container.present_library_item(&item_b);
        let expected = NsIndexPath::for_item_in_section(1, 0);
        assert!(
            container
                .collection_view()
                .selected_index_paths
                .contains(&expected)
        );
        assert_eq!(
            container.collection_view().last_scroll_position,
            NsCollectionViewScrollPosition::CenteredVertically
        );
        assert_eq!(
            container.collection_view_layout().expanded_detail_index,
            Some(expected)
        );
    }
}
