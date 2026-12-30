//! Port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryHomeVideoCarouselTest.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryHomeVideoCarouselTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Models and verifies the home video carousel lifecycle: layout sizing for single-row
//! horizontal recents, automatic hiding when the recent-videos section becomes empty,
//! switching between `RecentVideos` and `VideoLibrary`, and `disconnect`/`connect`
//! collection synchronization.

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification name emitted when the data source updates its displayed collection.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Notification name emitted when a media item is deleted from the recents list.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";

/// Notification name emitted when the recents list is reset.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";

/// Notification name emitted when a media item is updated in the recents list.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentsMediaItemUpdated";

/// Notification name emitted when a media item is deleted from the video library.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelVideoMediaItemDeleted";

/// Notification name emitted when the video library list is reset.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelVideoMediaListReset";

/// Notification name emitted when a media item is updated in the video library.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";

/// Notification name emitted when all media library caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Collection view item identifier used by the carousel container.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default row height of a carousel item view (`VLCUIUnits.carouselViewItemViewHeight`).
pub const DEFAULT_CAROUSEL_ITEM_HEIGHT: f64 = 220.0;

/// Default medium spacing (`VLCUIUnits.mediumSpacing`).
pub const DEFAULT_CAROUSEL_INTERITEM_SPACING: f64 = 10.0;

/// Default test window width used by `layoutContainer` (`NSMakeRect(0., 0., 900., 450.)`).
pub const TEST_WINDOW_WIDTH: f64 = 900.0;

/// Default test window height used by `layoutContainer` (`NSMakeRect(0., 0., 900., 450.)`).
pub const TEST_WINDOW_HEIGHT: f64 = 450.0;

/// Media library parent group categories supported by the home view media container.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
}

impl VlcMediaLibraryParentGroupType {
    /// Returns the display title associated with the group descriptor.
    pub const fn default_title(self) -> &'static str {
        match self {
            Self::RecentVideos => "Recently watched",
            Self::VideoLibrary => "Video library",
            Self::RecentlyAddedVideos => "Recently added videos",
            Self::RecentlyAddedAudios => "Recently added audio",
        }
    }
}

/// 2D size equivalent to `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcLibrarySize {
    pub width: f64,
    pub height: f64,
}

impl VlcLibrarySize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_zero(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }
}

/// 2D rectangle equivalent to `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcLibraryRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl VlcLibraryRect {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Equivalent to `NSHeight(rect)`.
    pub const fn height(self) -> f64 {
        self.height
    }
}

/// Lightweight media item mock (`VLCHomeLifecycleTestMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcHomeLifecycleTestMediaItem {
    pub library_id: i64,
}

impl VlcHomeLifecycleTestMediaItem {
    pub const fn new(library_id: i64) -> Self {
        Self { library_id }
    }
}

/// Helper matching `VLCHomeLifecycleMediaItem(int64_t libraryID)`.
pub const fn vlc_home_lifecycle_media_item(library_id: i64) -> VlcHomeLifecycleTestMediaItem {
    VlcHomeLifecycleTestMediaItem::new(library_id)
}

/// Lightweight represented collection view item (`VLCHomeLifecycleTestItem`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeLifecycleTestItem {
    pub represented_item_id: Option<i64>,
    pub view_loaded: bool,
}

impl VlcHomeLifecycleTestItem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_view(&mut self) {
        self.view_loaded = true;
    }
}

/// Mock library model (`VLCHomeLifecycleTestModel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeLifecycleTestModel {
    pub list_of_recent_media: Vec<VlcHomeLifecycleTestMediaItem>,
    pub list_of_video_media: Vec<VlcHomeLifecycleTestMediaItem>,
}

impl VlcHomeLifecycleTestModel {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Flow layout state (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub header_reference_size: VlcLibrarySize,
    pub minimum_interitem_spacing: f64,
    pub minimum_line_spacing: f64,
    pub horizontal: bool,
    pub invalidated_count: usize,
}

impl Default for VlcLibraryCollectionViewFlowLayout {
    fn default() -> Self {
        Self {
            header_reference_size: VlcLibrarySize::ZERO,
            minimum_interitem_spacing: DEFAULT_CAROUSEL_INTERITEM_SPACING,
            minimum_line_spacing: DEFAULT_CAROUSEL_INTERITEM_SPACING,
            horizontal: true,
            invalidated_count: 0,
        }
    }
}

impl VlcLibraryCollectionViewFlowLayout {
    pub fn invalidate_layout(&mut self) {
        self.invalidated_count += 1;
    }
}

/// Section header view state (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
}

/// Scroll view state (`VLCSubScrollView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibrarySubScrollView {
    pub content_view_bounds: VlcLibraryRect,
    pub height_constraint: f64,
}

/// Pure-Rust model of `VLCLibraryHomeViewMediaContainerViewDataSource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view_item_identifier: String,
    pub group: Option<VlcMediaLibraryParentGroupType>,
    pub collection_array: Vec<VlcHomeLifecycleTestMediaItem>,
    pub connected: bool,
    pub reload_generation: u64,
    pub displayed_collection_changed_count: u64,
    pub registered_test_item_class: bool,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self {
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            group: None,
            collection_array: Vec::new(),
            connected: false,
            reload_generation: 0,
            displayed_collection_changed_count: 0,
            registered_test_item_class: false,
        }
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    pub fn setup(&mut self) {
        self.registered_test_item_class = true;
    }

    pub fn connect(&mut self, model: &VlcHomeLifecycleTestModel) {
        self.connected = true;
        self.reload_data(model);
    }

    pub fn disconnect(&mut self) {
        self.reload_generation += 1;
        self.connected = false;
    }

    pub fn reload_data(&mut self, model: &VlcHomeLifecycleTestModel) {
        self.reload_generation += 1;
        let Some(group) = self.group else {
            return;
        };

        self.collection_array = match group {
            VlcMediaLibraryParentGroupType::RecentVideos => model.list_of_recent_media.clone(),
            VlcMediaLibraryParentGroupType::VideoLibrary => model.list_of_video_media.clone(),
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos
            | VlcMediaLibraryParentGroupType::RecentlyAddedAudios => Vec::new(),
        };
        self.displayed_collection_changed_count += 1;
    }

    /// Processes a model notification when connected; returns `true` if the displayed
    /// collection changed.
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        item: Option<&VlcHomeLifecycleTestMediaItem>,
        model: &VlcHomeLifecycleTestModel,
    ) -> VlcResult<bool> {
        if !self.connected {
            return Ok(false);
        }
        let Some(group) = self.group else {
            return Ok(false);
        };

        match notification_name {
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    self.reload_data(model);
                    return Ok(true);
                }
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    let media_item = item.ok_or_else(|| {
                        VlcError::InvalidArg("missing media item for update notification".into())
                    })?;
                    return Ok(self.update_media_item(media_item));
                }
            }
            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED => {
                if group == VlcMediaLibraryParentGroupType::RecentVideos {
                    let media_item = item.ok_or_else(|| {
                        VlcError::InvalidArg("missing media item for delete notification".into())
                    })?;
                    return Ok(self.delete_media_item(media_item));
                }
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    self.reload_data(model);
                    return Ok(true);
                }
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    let media_item = item.ok_or_else(|| {
                        VlcError::InvalidArg("missing media item for update notification".into())
                    })?;
                    return Ok(self.update_media_item(media_item));
                }
            }
            VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED => {
                if group == VlcMediaLibraryParentGroupType::VideoLibrary {
                    let media_item = item.ok_or_else(|| {
                        VlcError::InvalidArg("missing media item for delete notification".into())
                    })?;
                    return Ok(self.delete_media_item(media_item));
                }
            }
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED => {
                self.reload_data(model);
                return Ok(true);
            }
            _ => {}
        }

        Ok(false)
    }

    fn update_media_item(&mut self, media_item: &VlcHomeLifecycleTestMediaItem) -> bool {
        if let Some(slot) = self
            .collection_array
            .iter_mut()
            .find(|existing| existing.library_id == media_item.library_id)
        {
            *slot = media_item.clone();
            self.displayed_collection_changed_count += 1;
            true
        } else {
            false
        }
    }

    fn delete_media_item(&mut self, media_item: &VlcHomeLifecycleTestMediaItem) -> bool {
        if let Some(pos) = self
            .collection_array
            .iter()
            .position(|existing| existing.library_id == media_item.library_id)
        {
            self.collection_array.remove(pos);
            self.displayed_collection_changed_count += 1;
            true
        } else {
            false
        }
    }

    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.collection_array.len()
        } else {
            0
        }
    }

    pub fn library_item_at_index(
        &self,
        section: usize,
        index: usize,
    ) -> Option<&VlcHomeLifecycleTestMediaItem> {
        if section != 0 {
            return None;
        }
        self.collection_array.get(index)
    }
}

/// Pure-Rust model of `VLCLibraryHomeViewVideoCarouselContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoCarouselContainerView {
    pub video_group: Option<VlcMediaLibraryParentGroupType>,
    pub hidden: bool,
    pub item_height: f64,
    pub number_of_rows: usize,
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub collection_view_layout: VlcLibraryCollectionViewFlowLayout,
    pub scroll_view: VlcLibrarySubScrollView,
    pub data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub connected: bool,
}

impl Default for VlcLibraryHomeViewVideoCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewVideoCarouselContainerView {
    pub fn new() -> Self {
        let mut container = Self {
            video_group: None,
            hidden: false,
            item_height: DEFAULT_CAROUSEL_ITEM_HEIGHT,
            number_of_rows: 1,
            header_view: VlcLibraryHomeViewSectionHeaderView::default(),
            collection_view_layout: VlcLibraryCollectionViewFlowLayout::default(),
            scroll_view: VlcLibrarySubScrollView::default(),
            data_source: VlcLibraryHomeViewMediaContainerViewDataSource::default(),
            connected: false,
        };
        container.data_source.setup();
        container.update_carousel_view_height();
        container.connected = true;
        container.data_source.connected = true;
        container
    }

    pub fn set_video_group(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
        model: &VlcHomeLifecycleTestModel,
    ) {
        if self.video_group == Some(group) {
            return;
        }

        self.video_group = Some(group);
        self.header_view.title = group.default_title().to_string();
        self.data_source.group = Some(group);
        if self.connected {
            self.data_source.reload_data(model);
        }
        self.displayed_collection_changed();
    }

    pub fn reload_data(&mut self, model: &VlcHomeLifecycleTestModel) {
        self.data_source.reload_data(model);
        self.displayed_collection_changed();
    }

    pub fn connect(&mut self, model: &VlcHomeLifecycleTestModel) {
        self.disconnect();
        self.connected = true;
        self.data_source.connect(model);
        self.displayed_collection_changed();
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self.data_source.disconnect();
    }

    pub fn post_notification(
        &mut self,
        notification_name: &str,
        item: Option<&VlcHomeLifecycleTestMediaItem>,
        model: &VlcHomeLifecycleTestModel,
    ) -> VlcResult<()> {
        if !self.connected {
            return Ok(());
        }
        if self
            .data_source
            .handle_notification(notification_name, item, model)?
        {
            self.displayed_collection_changed();
        }
        Ok(())
    }

    pub fn displayed_collection_changed(&mut self) {
        self.header_view.item_count = self.data_source.number_of_items_in_section(0);
        self.hidden = self.video_group == Some(VlcMediaLibraryParentGroupType::RecentVideos)
            && self.header_view.item_count == 0;
    }

    pub fn update_carousel_view_height(&mut self) {
        let rows = self.number_of_rows.max(1);
        let height = rows as f64 * self.item_height
            + (rows - 1) as f64 * self.collection_view_layout.minimum_interitem_spacing;
        self.scroll_view.height_constraint = height;
        self.collection_view_layout.invalidate_layout();
    }

    pub fn layout_in_window(&mut self, window_width: f64, _window_height: f64) {
        self.update_carousel_view_height();
        let height = self.scroll_view.height_constraint;
        self.scroll_view.content_view_bounds = VlcLibraryRect::new(0.0, 0.0, window_width, height);
    }
}

/// Test harness mirroring `VLCLibraryHomeVideoCarouselTest`.
#[derive(Debug, Clone)]
pub struct VlcLibraryHomeVideoCarouselTestHarness {
    pub container: VlcLibraryHomeViewVideoCarouselContainerView,
    pub model: VlcHomeLifecycleTestModel,
    pub window_bounds: Option<VlcLibraryRect>,
}

impl VlcLibraryHomeVideoCarouselTestHarness {
    /// Mirrors `-[VLCLibraryHomeVideoCarouselTest setUp]`.
    pub fn set_up() -> Self {
        let mut model = VlcHomeLifecycleTestModel::new();
        model.list_of_recent_media = Vec::new();
        model.list_of_video_media = vec![vlc_home_lifecycle_media_item(1000)];

        let mut container = VlcLibraryHomeViewVideoCarouselContainerView::new();
        container.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos, &model);

        Self {
            container,
            model,
            window_bounds: None,
        }
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselTest layoutContainer]`.
    pub fn layout_container(&mut self) {
        if self.window_bounds.is_none() {
            self.window_bounds = Some(VlcLibraryRect::new(
                0.0,
                0.0,
                TEST_WINDOW_WIDTH,
                TEST_WINDOW_HEIGHT,
            ));
        }
        let bounds = self.window_bounds.unwrap_or(VlcLibraryRect::ZERO);
        self.container.layout_in_window(bounds.width, bounds.height);
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselTest setRecentItems:]`.
    pub fn set_recent_items(&mut self, items: Vec<VlcHomeLifecycleTestMediaItem>) -> VlcResult<()> {
        let expected_len = items.len();
        self.model.list_of_recent_media = items;
        self.container.reload_data(&self.model);
        if self.container.header_view.item_count != expected_len {
            return Err(VlcError::Generic(format!(
                "expected header count {expected_len}, got {}",
                self.container.header_view.item_count
            )));
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryHomeVideoCarouselTest displayedVideoIDs]`.
    pub fn displayed_video_ids(&self) -> Vec<i64> {
        let count = self.container.data_source.number_of_items_in_section(0);
        let mut identifiers = Vec::with_capacity(count);
        for index in 0..count {
            if let Some(item) = self.container.data_source.library_item_at_index(0, index) {
                identifiers.push(item.library_id);
            }
        }
        identifiers
    }

    /// Mirrors the teardown block registered in `setUp`.
    pub fn tear_down(&mut self) {
        self.container.disconnect();
        self.window_bounds = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recent_videos_use_one_row_with_every_item_and_no_leading_header() {
        let mut fixture = VlcLibraryHomeVideoCarouselTestHarness::set_up();
        fixture
            .set_recent_items(vec![
                vlc_home_lifecycle_media_item(100),
                vlc_home_lifecycle_media_item(101),
                vlc_home_lifecycle_media_item(102),
            ])
            .expect("set_recent_items should sync header count");
        fixture.layout_container();

        assert!(!fixture.container.hidden);
        assert!(fixture
            .container
            .collection_view_layout
            .header_reference_size
            .is_zero());
        assert!(
            (fixture.container.scroll_view.content_view_bounds.height()
                - fixture.container.item_height)
                .abs()
                <= 0.01
        );
        assert_eq!(fixture.displayed_video_ids(), vec![100, 101, 102]);
        fixture.tear_down();
    }

    #[test]
    fn test_deleting_the_only_recent_video_hides_the_section() {
        let mut fixture = VlcLibraryHomeVideoCarouselTestHarness::set_up();
        assert!(fixture.container.hidden);

        let item = vlc_home_lifecycle_media_item(100);
        fixture
            .set_recent_items(vec![item.clone()])
            .expect("set_recent_items should sync header count");
        fixture.layout_container();
        assert!(!fixture.container.hidden);
        assert_eq!(fixture.displayed_video_ids(), vec![100]);

        fixture.model.list_of_recent_media.clear();
        fixture
            .container
            .post_notification(
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
                Some(&item),
                &fixture.model,
            )
            .expect("delete notification should succeed");

        assert_eq!(fixture.container.header_view.item_count, 0);
        assert!(fixture.displayed_video_ids().is_empty());
        assert!(fixture.container.hidden);
        fixture.tear_down();
    }

    #[test]
    fn test_switching_from_empty_recents_to_video_library_restores_the_section() {
        let mut fixture = VlcLibraryHomeVideoCarouselTestHarness::set_up();
        assert!(fixture.container.hidden);

        fixture
            .container
            .set_video_group(VlcMediaLibraryParentGroupType::VideoLibrary, &fixture.model);
        assert!(!fixture.container.hidden);
        assert_eq!(fixture.displayed_video_ids(), vec![1000]);

        fixture
            .container
            .set_video_group(VlcMediaLibraryParentGroupType::RecentVideos, &fixture.model);
        assert!(fixture.container.hidden);
        fixture.tear_down();
    }

    #[test]
    fn test_reconnect_refreshes_the_displayed_item_count() {
        let mut fixture = VlcLibraryHomeVideoCarouselTestHarness::set_up();
        fixture
            .set_recent_items(vec![vlc_home_lifecycle_media_item(100)])
            .expect("set_recent_items should sync header count");
        fixture.container.disconnect();
        fixture.model.list_of_recent_media.clear();
        fixture.container.connect(&fixture.model);

        assert_eq!(fixture.container.header_view.item_count, 0);
        assert!(fixture.container.hidden);
        fixture.tear_down();
    }
}
