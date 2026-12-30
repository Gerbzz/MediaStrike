//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryHomeViewStackViewControllerTest.m`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/tests/VLCLibraryHomeViewStackViewControllerTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Models and verifies the `VLCLibraryHomeViewStackViewController` home section stack
//! ordering, independent visibility and item-count updates for the typed recently-added
//! video and audio carousel rows, and `disconnectContainers` / `connectContainers`
//! resynchronization semantics.

#[allow(unused_imports)]
use crate::prelude::*;

/// Notification emitted when a home media data source updates its displayed collection.
pub const VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION:
    &str = "VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification";

/// Notification emitted when the recents media list resets.
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";

/// Notification emitted when the recent audio media list resets.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";

/// Notification emitted when a recent audio media item is deleted.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";

/// Notification emitted when the recently added video media list resets.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";

/// Notification emitted when the recently added audio media list resets.
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";

/// Notification emitted when the video library media list resets.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelVideoMediaListReset";

/// Notification emitted when all library model caches are dropped.
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

/// Collection view item identifier for home carousel containers.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Default actions bar height (`[actions.heightAnchor constraintEqualToConstant:44.]`).
pub const ACTIONS_VIEW_HEIGHT: f64 = 44.0;

/// Default test window width (`NSMakeRect(0., 0., 900., 700.)`).
pub const TEST_WINDOW_WIDTH: f64 = 900.0;

/// Default test window height (`NSMakeRect(0., 0., 900., 700.)`).
pub const TEST_WINDOW_HEIGHT: f64 = 700.0;

/// Expectation timeout (`timeout: 5.`) expressed in VLC ticks.
pub const SNAPSHOT_EXPECTATION_TIMEOUT: VlcTick = vlc_tick_from_sec(5);

/// Inverted expectation timeout (`timeout: .2`) expressed in VLC ticks.
pub const DISCONNECTED_EXPECTATION_TIMEOUT: VlcTick = vlc_tick_from_ms(200);

/// Media item category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

impl From<VlcMlMediaType> for EsCategory {
    fn from(media_type: VlcMlMediaType) -> Self {
        match media_type {
            VlcMlMediaType::Unknown => EsCategory::Unknown,
            VlcMlMediaType::Video => EsCategory::Video,
            VlcMlMediaType::Audio => EsCategory::Audio,
        }
    }
}

/// Parent group categories managed by `VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    Unknown,
    RecentVideos,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    VideoLibrary,
}

impl VlcMediaLibraryParentGroupType {
    /// Returns the group descriptor display title matching `VLCLibraryMediaGroupDescriptor.m`.
    pub const fn descriptor_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::RecentVideos => "Recents",
            Self::RecentlyAddedVideos => "Recently added videos",
            Self::RecentlyAddedAudios => "Recently added music",
            Self::VideoLibrary => "Library",
        }
    }

    /// Returns the header title displayed by the container view.
    pub const fn header_title(self) -> &'static str {
        match self {
            Self::RecentVideos => "Recently watched",
            _ => self.descriptor_name(),
        }
    }
}

/// Audio library segment (`VLCAudioLibrarySegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAudioLibrarySegment {
    #[default]
    Unknown,
    Recents,
    Artists,
    Albums,
    Songs,
    Genres,
}

/// Collection view index path (`NSIndexPath` section + item).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct VlcIndexPath {
    pub section: usize,
    pub item: usize,
}

impl VlcIndexPath {
    /// Equivalent to `[NSIndexPath indexPathForItem:item inSection:section]`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Lightweight mock media item (`VLCHomeStackTestMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcHomeStackTestMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub display_string: String,
}

/// Constructs a mock media item matching `VLCHomeStackMediaItem(libraryID, type, title)`.
pub fn vlc_home_stack_media_item(
    library_id: i64,
    media_type: VlcMlMediaType,
    title: impl Into<String>,
) -> VlcHomeStackTestMediaItem {
    VlcHomeStackTestMediaItem {
        library_id,
        media_type,
        display_string: title.into(),
    }
}

/// Represented item pairing a media item with its parent group (`VLCLibraryRepresentedItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcHomeStackTestMediaItem,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

/// Lightweight card stub (`VLCHomeStackTestCard`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeStackTestCard {
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub view_loaded: bool,
}

impl VlcHomeStackTestCard {
    /// Equivalent to `- (void)loadView`.
    pub fn load_view(&mut self) {
        self.view_loaded = true;
    }
}

/// Drag-recognizing view stub (`VLCFileDragRecognisingView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcFileDragRecognisingView;

impl VlcFileDragRecognisingView {
    pub fn handle_pasteboard_from_drag_session_as_play_queue_items() -> bool {
        false
    }

    pub fn setup_drag_recognition(&mut self) {}
}

/// Actions row stub (`VLCLibraryHomeViewActionsView`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewActionsView {
    pub height_constant: f64,
}

impl Default for VlcLibraryHomeViewActionsView {
    fn default() -> Self {
        Self::from_nib_with_owner()
    }
}

impl VlcLibraryHomeViewActionsView {
    /// Equivalent to `+ (instancetype)fromNibWithOwner:(id)owner`.
    pub fn from_nib_with_owner() -> Self {
        Self {
            height_constant: ACTIONS_VIEW_HEIGHT,
        }
    }

    pub fn handle_pasteboard_from_drag_session(&self) -> bool {
        false
    }

    pub fn open_file_action(&self) {}
    pub fn open_disc_action(&self) {}
    pub fn open_url_action(&self) {}
    pub fn open_capture_device_action(&self) {}
}

/// Section header navigation button (`VLCLibraryHomeViewSectionHeaderView.libraryButton`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderButton {
    pub title: String,
    pub hidden: bool,
    pub enabled: bool,
}

impl Default for VlcLibraryHomeViewSectionHeaderButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            hidden: false,
            enabled: true,
        }
    }
}

/// Section header view (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewSectionHeaderView {
    pub title: String,
    pub item_count: usize,
    pub navigable: bool,
    pub library_button: VlcLibraryHomeViewSectionHeaderButton,
}

impl Default for VlcLibraryHomeViewSectionHeaderView {
    fn default() -> Self {
        Self {
            title: String::new(),
            item_count: 0,
            navigable: true,
            library_button: VlcLibraryHomeViewSectionHeaderButton::default(),
        }
    }
}

impl VlcLibraryHomeViewSectionHeaderView {
    /// Sets `navigable` and updates `libraryButton.hidden` / `libraryButton.enabled`.
    pub fn set_navigable(&mut self, navigable: bool) {
        self.navigable = navigable;
        self.library_button.hidden = !navigable;
        self.library_button.enabled = navigable;
    }

    /// Sets the header title on both the text label and navigation button.
    pub fn set_title(&mut self, title: impl Into<String>) {
        let title = title.into();
        self.library_button.title = title.clone();
        self.title = title;
    }
}

/// Audio carousel stub (`VLCLibraryHomeViewAudioCarouselContainerView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryHomeViewAudioCarouselContainerView {
    pub audio_library_segment: VlcAudioLibrarySegment,
    pub connected: bool,
}

impl VlcLibraryHomeViewAudioCarouselContainerView {
    pub fn setup(&mut self) {}

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Browse carousel stub (`VLCLibraryHomeViewBrowseCarouselContainerView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewBrowseCarouselContainerView {
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub hidden: bool,
    pub connected: bool,
}

impl Default for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn default() -> Self {
        let mut header_view = VlcLibraryHomeViewSectionHeaderView::default();
        header_view.set_title("Browse");
        Self {
            header_view,
            hidden: true,
            connected: false,
        }
    }
}

impl VlcLibraryHomeViewBrowseCarouselContainerView {
    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Video grid container stub (`VLCLibraryHomeViewVideoGridContainerView`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoGridContainerView {
    pub group_descriptor: Option<VlcMediaLibraryParentGroupType>,
    pub video_group: VlcMediaLibraryParentGroupType,
    pub hidden: bool,
    pub height_constant: f64,
    pub connected: bool,
}

impl Default for VlcLibraryHomeViewVideoGridContainerView {
    fn default() -> Self {
        Self {
            group_descriptor: None,
            video_group: VlcMediaLibraryParentGroupType::Unknown,
            hidden: true,
            height_constant: 0.0,
            connected: false,
        }
    }
}

impl VlcLibraryHomeViewVideoGridContainerView {
    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    pub fn present_library_item(&self, _item: &VlcHomeStackTestMediaItem) {}
}

/// Mock library model providing the arrays and counters queried by the home stack.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeStackMockLibraryModel {
    pub list_of_recently_added_video_media: Vec<VlcHomeStackTestMediaItem>,
    pub list_of_recently_added_audio_media: Vec<VlcHomeStackTestMediaItem>,
    pub list_of_recent_media: Vec<VlcHomeStackTestMediaItem>,
    pub list_of_video_media: Vec<VlcHomeStackTestMediaItem>,
    pub recent_audio_count: usize,
}

impl VlcHomeStackMockLibraryModel {
    /// Returns `numberOfRecentAudioMedia`.
    pub fn number_of_recent_audio_media(&self) -> usize {
        self.recent_audio_count
    }

    fn media_for_group(&self, group: VlcMediaLibraryParentGroupType) -> &[VlcHomeStackTestMediaItem] {
        match group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                &self.list_of_recently_added_video_media
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                &self.list_of_recently_added_audio_media
            }
            VlcMediaLibraryParentGroupType::RecentVideos => &self.list_of_recent_media,
            VlcMediaLibraryParentGroupType::VideoLibrary => &self.list_of_video_media,
            VlcMediaLibraryParentGroupType::Unknown => &[],
        }
    }
}

/// Data source driving a home carousel container (`VLCLibraryHomeViewMediaContainerViewDataSource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub group_descriptor: Option<VlcMediaLibraryParentGroupType>,
    pub collection_view_item_identifier: String,
    pub registered_item_identifier: Option<String>,
    pub collection_array: Vec<VlcHomeStackTestMediaItem>,
    pub connected: bool,
    pub data_source_bound: bool,
    pub reload_count: usize,
    pub displayed_collection_changed_count: usize,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self {
            group_descriptor: None,
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            registered_item_identifier: None,
            collection_array: Vec::new(),
            connected: true,
            data_source_bound: false,
            reload_count: 0,
            displayed_collection_changed_count: 0,
        }
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Registers `VLCHomeStackTestCard` and binds the collection view's `dataSource`.
    pub fn setup(&mut self) {
        self.registered_item_identifier = Some(self.collection_view_item_identifier.clone());
        self.data_source_bound = true;
    }

    /// Re-subscribes to model notifications and reloads from `model`.
    pub fn connect(&mut self, model: &VlcHomeStackMockLibraryModel) -> bool {
        self.connected = true;
        self.reload_data(model)
    }

    /// Unsubscribes from model notifications.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Reloads `collection_array` for the configured group and emits
    /// `VLCLibraryMediaCollectionViewDataSourceDisplayedCollectionChangedNotification`.
    pub fn reload_data(&mut self, model: &VlcHomeStackMockLibraryModel) -> bool {
        let Some(group) = self.group_descriptor else {
            return false;
        };
        if !self.data_source_bound {
            return false;
        }
        self.collection_array = model.media_for_group(group).to_vec();
        self.reload_count = self.reload_count.saturating_add(1);
        self.displayed_collection_changed_count =
            self.displayed_collection_changed_count.saturating_add(1);
        true
    }

    /// Handles a model notification if connected and relevant to `group_descriptor`.
    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        model: &VlcHomeStackMockLibraryModel,
    ) -> bool {
        if !self.connected {
            return false;
        }
        let Some(group) = self.group_descriptor else {
            return false;
        };
        let matches = match group {
            VlcMediaLibraryParentGroupType::RecentVideos => {
                notification_name == VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                notification_name == VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET
                    || notification_name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                notification_name == VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET
                    || notification_name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED
            }
            VlcMediaLibraryParentGroupType::VideoLibrary => {
                notification_name == VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET
                    || notification_name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED
            }
            VlcMediaLibraryParentGroupType::Unknown => false,
        };
        if matches {
            self.reload_data(model)
        } else {
            false
        }
    }

    /// Equivalent to `collectionView:numberOfItemsInSection:`.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.collection_array.len()
        } else {
            0
        }
    }

    /// Equivalent to `libraryItemAtIndexPath:forCollectionView:`.
    pub fn library_item_at_index_path(
        &self,
        index_path: VlcIndexPath,
    ) -> Option<&VlcHomeStackTestMediaItem> {
        if index_path.section != 0 {
            return None;
        }
        self.collection_array.get(index_path.item)
    }
}

/// Identifies each home section row managed by `VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcHomeStackSectionId {
    Actions,
    Recents,
    AudioRecents,
    RecentlyAddedVideos,
    RecentlyAddedAudio,
    Browse,
    VideoLibraryGrid,
}

/// Snapshot notification record emitted when a carousel row updates its collection.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSnapshotNotification {
    pub notification_name: &'static str,
    pub section: VlcHomeStackSectionId,
    pub items: Vec<VlcHomeStackTestMediaItem>,
}

/// Production-modeled video carousel container (`VLCLibraryHomeViewVideoCarouselContainerView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewVideoCarouselContainerView {
    pub video_group: VlcMediaLibraryParentGroupType,
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub hidden: bool,
    pub connected: bool,
}

impl VlcLibraryHomeViewVideoCarouselContainerView {
    /// Creates and connects the `RecentVideos` carousel container.
    pub fn new(
        video_group: VlcMediaLibraryParentGroupType,
        model: &VlcHomeStackMockLibraryModel,
    ) -> Self {
        let mut header_view = VlcLibraryHomeViewSectionHeaderView::default();
        header_view.set_title(video_group.header_title());

        let mut data_source = VlcLibraryHomeViewMediaContainerViewDataSource::default();
        data_source.setup();
        data_source.group_descriptor = Some(video_group);
        data_source.reload_data(model);

        let item_count = data_source.number_of_items_in_section(0);
        header_view.item_count = item_count;
        let hidden =
            video_group == VlcMediaLibraryParentGroupType::RecentVideos && item_count == 0;

        Self {
            video_group,
            header_view,
            data_source,
            hidden,
            connected: true,
        }
    }

    pub fn connect(&mut self, model: &VlcHomeStackMockLibraryModel) -> Option<VlcSnapshotNotification> {
        self.connected = true;
        let emitted = self.data_source.connect(model);
        self.sync_from_data_source();
        if emitted {
            Some(VlcSnapshotNotification {
                notification_name:
                    VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                section: VlcHomeStackSectionId::Recents,
                items: self.data_source.collection_array.clone(),
            })
        } else {
            None
        }
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self.data_source.disconnect();
    }

    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        model: &VlcHomeStackMockLibraryModel,
    ) -> Option<VlcSnapshotNotification> {
        if !self.connected {
            return None;
        }
        if self.data_source.handle_notification(notification_name, model) {
            self.sync_from_data_source();
            Some(VlcSnapshotNotification {
                notification_name:
                    VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                section: VlcHomeStackSectionId::Recents,
                items: self.data_source.collection_array.clone(),
            })
        } else {
            None
        }
    }

    fn sync_from_data_source(&mut self) {
        let count = self.data_source.number_of_items_in_section(0);
        self.header_view.item_count = count;
        self.hidden = self.video_group == VlcMediaLibraryParentGroupType::RecentVideos && count == 0;
    }
}

/// Production-modeled typed recently-added carousel container
/// (`VLCLibraryHomeViewRecentlyAddedCarouselContainerView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    pub group: VlcMediaLibraryParentGroupType,
    pub header_view: VlcLibraryHomeViewSectionHeaderView,
    pub data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
    pub hidden: bool,
    pub connected: bool,
}

impl VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    /// Initializes a recently-added container for `RecentlyAddedVideos` or `RecentlyAddedAudios`.
    pub fn with_group(
        group: VlcMediaLibraryParentGroupType,
        model: &VlcHomeStackMockLibraryModel,
    ) -> VlcResult<Self> {
        if group != VlcMediaLibraryParentGroupType::RecentlyAddedVideos
            && group != VlcMediaLibraryParentGroupType::RecentlyAddedAudios
        {
            return Err(VlcError::InvalidArg(format!(
                "unsupported recently added group: {group:?}"
            )));
        }

        let mut header_view = VlcLibraryHomeViewSectionHeaderView::default();
        header_view.set_title(group.descriptor_name());
        header_view.set_navigable(false);

        let mut data_source = VlcLibraryHomeViewMediaContainerViewDataSource::default();
        data_source.setup();
        data_source.group_descriptor = Some(group);
        data_source.reload_data(model);

        let count = data_source.number_of_items_in_section(0);
        header_view.item_count = count;

        Ok(Self {
            group,
            header_view,
            data_source,
            hidden: count == 0,
            connected: true,
        })
    }

    pub fn section_id(&self) -> VlcHomeStackSectionId {
        match self.group {
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => {
                VlcHomeStackSectionId::RecentlyAddedVideos
            }
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => {
                VlcHomeStackSectionId::RecentlyAddedAudio
            }
            _ => VlcHomeStackSectionId::Recents,
        }
    }

    pub fn connect(&mut self, model: &VlcHomeStackMockLibraryModel) -> Option<VlcSnapshotNotification> {
        self.connected = true;
        let emitted = self.data_source.connect(model);
        self.sync_from_data_source();
        if emitted {
            Some(VlcSnapshotNotification {
                notification_name:
                    VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                section: self.section_id(),
                items: self.data_source.collection_array.clone(),
            })
        } else {
            None
        }
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self.data_source.disconnect();
    }

    pub fn handle_notification(
        &mut self,
        notification_name: &str,
        model: &VlcHomeStackMockLibraryModel,
    ) -> Option<VlcSnapshotNotification> {
        if !self.connected {
            return None;
        }
        if self.data_source.handle_notification(notification_name, model) {
            self.sync_from_data_source();
            Some(VlcSnapshotNotification {
                notification_name:
                    VLC_LIBRARY_MEDIA_COLLECTION_VIEW_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
                section: self.section_id(),
                items: self.data_source.collection_array.clone(),
            })
        } else {
            None
        }
    }

    fn sync_from_data_source(&mut self) {
        let count = self.data_source.number_of_items_in_section(0);
        self.header_view.item_count = count;
        self.hidden = count == 0;
    }
}

/// Ordered stack view stub (`NSStackView`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHomeStackView {
    pub arranged_subviews: Vec<VlcHomeStackSectionId>,
    pub layout_passes: usize,
}

impl VlcHomeStackView {
    pub fn add_arranged_subview(&mut self, section: VlcHomeStackSectionId) {
        self.arranged_subviews.push(section);
    }

    pub fn insert_arranged_subview(&mut self, section: VlcHomeStackSectionId, index: usize) {
        let clamped = index.min(self.arranged_subviews.len());
        self.arranged_subviews.insert(clamped, section);
    }

    pub fn remove_arranged_subview(&mut self, section: VlcHomeStackSectionId) {
        self.arranged_subviews.retain(|&s| s != section);
    }

    pub fn index_of_object(&self, section: VlcHomeStackSectionId) -> Option<usize> {
        self.arranged_subviews.iter().position(|&s| s == section)
    }

    pub fn layout_subtree_if_needed(&mut self) {
        self.layout_passes = self.layout_passes.saturating_add(1);
    }
}

/// Pure-Rust model of `VLCLibraryHomeViewStackViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewStackViewController {
    pub actions_view: VlcLibraryHomeViewActionsView,
    pub recents_view: VlcLibraryHomeViewVideoCarouselContainerView,
    pub audio_recents_view: Option<VlcLibraryHomeViewAudioCarouselContainerView>,
    pub recently_added_videos_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView,
    pub recently_added_audio_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView,
    pub browse_view: VlcLibraryHomeViewBrowseCarouselContainerView,
    pub video_grid_views: Vec<VlcLibraryHomeViewVideoGridContainerView>,
    pub collections_stack_view: VlcHomeStackView,
    pub containers: Vec<VlcHomeStackSectionId>,
}

impl VlcLibraryHomeViewStackViewController {
    /// Creates the stack view controller and populates all home section rows.
    pub fn new(model: &VlcHomeStackMockLibraryModel) -> VlcResult<Self> {
        let actions_view = VlcLibraryHomeViewActionsView::from_nib_with_owner();
        let recents_view = VlcLibraryHomeViewVideoCarouselContainerView::new(
            VlcMediaLibraryParentGroupType::RecentVideos,
            model,
        );
        let recently_added_videos_view =
            VlcLibraryHomeViewRecentlyAddedCarouselContainerView::with_group(
                VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
                model,
            )?;
        let recently_added_audio_view =
            VlcLibraryHomeViewRecentlyAddedCarouselContainerView::with_group(
                VlcMediaLibraryParentGroupType::RecentlyAddedAudios,
                model,
            )?;
        let browse_view = VlcLibraryHomeViewBrowseCarouselContainerView::default();

        let mut video_grid = VlcLibraryHomeViewVideoGridContainerView::default();
        video_grid.video_group = VlcMediaLibraryParentGroupType::VideoLibrary;

        let mut controller = Self {
            actions_view,
            recents_view,
            audio_recents_view: None,
            recently_added_videos_view,
            recently_added_audio_view,
            browse_view,
            video_grid_views: vec![video_grid],
            collections_stack_view: VlcHomeStackView::default(),
            containers: vec![
                VlcHomeStackSectionId::Recents,
                VlcHomeStackSectionId::RecentlyAddedVideos,
                VlcHomeStackSectionId::RecentlyAddedAudio,
                VlcHomeStackSectionId::Browse,
                VlcHomeStackSectionId::VideoLibraryGrid,
            ],
        };
        controller.rebuild_stack_view();
        controller.audio_recents_changed(model);
        Ok(controller)
    }

    /// Rebuilds `collections_stack_view` matching `setCollectionsStackView:`.
    pub fn rebuild_stack_view(&mut self) {
        self.collections_stack_view.arranged_subviews.clear();
        self.collections_stack_view
            .add_arranged_subview(VlcHomeStackSectionId::Actions);
        for &section in &self.containers {
            self.collections_stack_view.add_arranged_subview(section);
        }
    }

    /// Returns whether recent audio media is present (`numberOfRecentAudioMedia > 0`).
    pub fn recent_audio_media_present(model: &VlcHomeStackMockLibraryModel) -> bool {
        model.number_of_recent_audio_media() > 0
    }

    /// Inserts or removes `audioRecentsView` right after `recentsView` (container index 1,
    /// stack view index 2 because `actionsView` precedes the library rows).
    pub fn audio_recents_changed(&mut self, model: &VlcHomeStackMockLibraryModel) {
        let should_show = Self::recent_audio_media_present(model);
        let is_present = self.audio_recents_view.is_some();
        if is_present == should_show {
            return;
        }
        if should_show {
            let mut audio_recents = VlcLibraryHomeViewAudioCarouselContainerView::default();
            audio_recents.audio_library_segment = VlcAudioLibrarySegment::Recents;
            audio_recents.connect();
            self.audio_recents_view = Some(audio_recents);
            // The Actions view precedes the library rows (`atIndex: index + 1`).
            self.collections_stack_view
                .insert_arranged_subview(VlcHomeStackSectionId::AudioRecents, 2);
            self.containers
                .insert(1, VlcHomeStackSectionId::AudioRecents);
        } else {
            if let Some(mut existing) = self.audio_recents_view.take() {
                existing.disconnect();
            }
            self.collections_stack_view
                .remove_arranged_subview(VlcHomeStackSectionId::AudioRecents);
            self.containers
                .retain(|&s| s != VlcHomeStackSectionId::AudioRecents);
        }
    }

    /// Connects all home section containers (`- (void)connectContainers`) and returns
    /// any snapshot notifications emitted during reconnection.
    pub fn connect_containers(
        &mut self,
        model: &VlcHomeStackMockLibraryModel,
    ) -> Vec<VlcSnapshotNotification> {
        let mut notifications = Vec::new();
        if let Some(note) = self.recents_view.connect(model) {
            notifications.push(note);
        }
        if let Some(audio) = self.audio_recents_view.as_mut() {
            audio.connect();
        }
        if let Some(note) = self.recently_added_videos_view.connect(model) {
            notifications.push(note);
        }
        if let Some(note) = self.recently_added_audio_view.connect(model) {
            notifications.push(note);
        }
        self.browse_view.connect();
        for grid in &mut self.video_grid_views {
            grid.connect();
        }
        notifications
    }

    /// Disconnects all home section containers (`- (void)disconnectContainers`).
    pub fn disconnect_containers(&mut self) {
        self.recents_view.disconnect();
        if let Some(audio) = self.audio_recents_view.as_mut() {
            audio.disconnect();
        }
        self.recently_added_videos_view.disconnect();
        self.recently_added_audio_view.disconnect();
        self.browse_view.disconnect();
        for grid in &mut self.video_grid_views {
            grid.disconnect();
        }
    }

    /// Dispatches a model notification across the stack controller and active containers.
    pub fn post_notification(
        &mut self,
        notification_name: &str,
        model: &VlcHomeStackMockLibraryModel,
    ) -> Vec<VlcSnapshotNotification> {
        if notification_name == VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET
            || notification_name == VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED
        {
            self.audio_recents_changed(model);
        }

        let mut notifications = Vec::new();
        if let Some(note) = self.recents_view.handle_notification(notification_name, model) {
            notifications.push(note);
        }
        if let Some(note) = self
            .recently_added_videos_view
            .handle_notification(notification_name, model)
        {
            notifications.push(note);
        }
        if let Some(note) = self
            .recently_added_audio_view
            .handle_notification(notification_name, model)
        {
            notifications.push(note);
        }
        notifications
    }
}

/// Test fixture matching `VLCLibraryHomeViewStackViewControllerTest`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewStackViewControllerTestFixture {
    pub model: VlcHomeStackMockLibraryModel,
    pub controller: VlcLibraryHomeViewStackViewController,
    pub emitted_notifications: Vec<VlcSnapshotNotification>,
}

impl VlcLibraryHomeViewStackViewControllerTestFixture {
    /// Equivalent to `- (void)setUp`.
    pub fn set_up() -> VlcResult<Self> {
        let model = VlcHomeStackMockLibraryModel::default();
        let mut controller = VlcLibraryHomeViewStackViewController::new(&model)?;
        controller.collections_stack_view.layout_subtree_if_needed();
        Ok(Self {
            model,
            controller,
            emitted_notifications: Vec::new(),
        })
    }

    /// Equivalent to `- (void)layoutStack`.
    pub fn layout_stack(&mut self) {
        self.controller
            .collections_stack_view
            .layout_subtree_if_needed();
        self.controller
            .collections_stack_view
            .layout_subtree_if_needed();
    }

    /// Verifies whether `emitted` contains a snapshot matching `items` for `section`.
    pub fn snapshot_matches(
        emitted: &[VlcSnapshotNotification],
        section: VlcHomeStackSectionId,
        expected_items: &[VlcHomeStackTestMediaItem],
    ) -> bool {
        emitted
            .iter()
            .any(|note| note.section == section && note.items.as_slice() == expected_items)
    }

    /// Equivalent to `- (void)setRecentlyAddedItems:inView:`.
    pub fn set_recently_added_items(
        &mut self,
        items: Vec<VlcHomeStackTestMediaItem>,
        section: VlcHomeStackSectionId,
    ) -> bool {
        let notification_name = match section {
            VlcHomeStackSectionId::RecentlyAddedVideos => {
                self.model.list_of_recently_added_video_media = items.clone();
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET
            }
            VlcHomeStackSectionId::RecentlyAddedAudio => {
                self.model.list_of_recently_added_audio_media = items.clone();
                VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET
            }
            _ => return false,
        };
        let emitted = self
            .controller
            .post_notification(notification_name, &self.model);
        let matched = Self::snapshot_matches(&emitted, section, &items);
        self.emitted_notifications.extend(emitted);
        matched
    }

    /// Equivalent to `- (void)setRecentItems:`.
    pub fn set_recent_items(&mut self, items: Vec<VlcHomeStackTestMediaItem>) -> bool {
        self.model.list_of_recent_media = items.clone();
        let emitted = self
            .controller
            .post_notification(VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET, &self.model);
        let matched =
            Self::snapshot_matches(&emitted, VlcHomeStackSectionId::Recents, &items);
        self.emitted_notifications.extend(emitted);
        self.layout_stack();
        matched
    }

    /// Equivalent to `- (void)assertRecentlyAddedRowsPrecedeBrowse`.
    pub fn assert_recently_added_rows_precede_browse(&self) -> VlcResult<()> {
        let stack = &self.controller.collections_stack_view;
        let videos_index = stack
            .index_of_object(VlcHomeStackSectionId::RecentlyAddedVideos)
            .ok_or_else(|| VlcError::NotFound("recentlyAddedVideosView".to_string()))?;
        let audio_index = stack
            .index_of_object(VlcHomeStackSectionId::RecentlyAddedAudio)
            .ok_or_else(|| VlcError::NotFound("recentlyAddedAudioView".to_string()))?;
        let browse_index = stack
            .index_of_object(VlcHomeStackSectionId::Browse)
            .ok_or_else(|| VlcError::NotFound("browseView".to_string()))?;
        let actions_index = stack
            .index_of_object(VlcHomeStackSectionId::Actions)
            .ok_or_else(|| VlcError::NotFound("actionsView".to_string()))?;
        let recents_index = stack
            .index_of_object(VlcHomeStackSectionId::Recents)
            .ok_or_else(|| VlcError::NotFound("recentsView".to_string()))?;

        let expected_index = 2 + usize::from(self.controller.audio_recents_view.is_some());
        if videos_index != expected_index
            || audio_index != videos_index + 1
            || browse_index != audio_index + 1
            || actions_index != 0
            || recents_index != 1
        {
            return Err(VlcError::Generic(format!(
                "unexpected stack indices: actions={actions_index}, recents={recents_index}, videos={videos_index}, audio={audio_index}, browse={browse_index}"
            )));
        }

        if self.controller.audio_recents_view.is_some() {
            let audio_recents_index = stack
                .index_of_object(VlcHomeStackSectionId::AudioRecents)
                .ok_or_else(|| VlcError::NotFound("audioRecentsView".to_string()))?;
            if audio_recents_index != 2 {
                return Err(VlcError::Generic(format!(
                    "expected audioRecentsView at index 2, got {audio_recents_index}"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_typed_recently_added_rows_keep_their_order_as_playback_recents_appear_and_disappear() {
        let mut fixture =
            VlcLibraryHomeViewStackViewControllerTestFixture::set_up().expect("setUp failed");

        assert!(fixture.controller.recents_view.hidden);
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("initial order");

        fixture.model.recent_audio_count = 1;
        fixture.controller.post_notification(
            VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
            &fixture.model,
        );
        assert!(fixture.controller.audio_recents_view.is_some());
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("order after audio recents appear");

        let latest_video =
            vlc_home_stack_media_item(100, VlcMlMediaType::Video, "Latest video");
        assert!(fixture.set_recent_items(vec![latest_video]));
        assert!(!fixture.controller.recents_view.hidden);
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("order after video recents appear");

        fixture.model.recent_audio_count = 0;
        fixture.controller.post_notification(
            VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
            &fixture.model,
        );
        assert!(fixture.controller.audio_recents_view.is_none());
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("order after audio recents disappear");

        assert!(fixture.set_recent_items(Vec::new()));
        assert!(fixture.controller.recents_view.hidden);
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("order after all recents clear");
    }

    #[test]
    fn test_typed_recently_added_rows_update_and_hide_independently() {
        let mut fixture =
            VlcLibraryHomeViewStackViewControllerTestFixture::set_up().expect("setUp failed");

        assert!(fixture.controller.recently_added_videos_view.hidden);
        assert!(fixture.controller.recently_added_audio_view.hidden);
        for header in [
            &fixture.controller.recently_added_videos_view.header_view,
            &fixture.controller.recently_added_audio_view.header_view,
        ] {
            assert!(!header.navigable);
            assert!(header.library_button.hidden);
            assert!(!header.library_button.enabled);
        }
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .title,
            "Recently added videos"
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .title,
            "Recently added music"
        );

        let first_video = vlc_home_stack_media_item(300, VlcMlMediaType::Video, "First video");
        let second_video = vlc_home_stack_media_item(400, VlcMlMediaType::Video, "Other video");
        assert!(fixture.set_recently_added_items(
            vec![first_video, second_video],
            VlcHomeStackSectionId::RecentlyAddedVideos,
        ));
        assert!(!fixture.controller.recently_added_videos_view.hidden);
        assert!(fixture.controller.recently_added_audio_view.hidden);
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .item_count,
            2
        );

        let song = vlc_home_stack_media_item(200, VlcMlMediaType::Audio, "First song");
        assert!(fixture.set_recently_added_items(
            vec![song.clone()],
            VlcHomeStackSectionId::RecentlyAddedAudio,
        ));
        assert!(!fixture.controller.recently_added_audio_view.hidden);
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .item_count,
            1
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .item_count,
            2
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&song)
        );

        let updated_video =
            vlc_home_stack_media_item(300, VlcMlMediaType::Video, "First video");
        assert!(fixture.set_recently_added_items(
            vec![updated_video.clone()],
            VlcHomeStackSectionId::RecentlyAddedVideos,
        ));
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .item_count,
            1
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&updated_video)
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .item_count,
            1
        );

        assert!(fixture.set_recently_added_items(
            Vec::new(),
            VlcHomeStackSectionId::RecentlyAddedVideos,
        ));
        assert!(fixture.controller.recently_added_videos_view.hidden);
        assert!(!fixture.controller.recently_added_audio_view.hidden);
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .item_count,
            0
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .item_count,
            1
        );

        assert!(fixture.set_recently_added_items(
            Vec::new(),
            VlcHomeStackSectionId::RecentlyAddedAudio,
        ));
        assert!(fixture.controller.recently_added_audio_view.hidden);
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .item_count,
            0
        );
        fixture
            .assert_recently_added_rows_precede_browse()
            .expect("order preserved after hiding both rows");
    }

    #[test]
    fn test_reconnect_refreshes_both_typed_rows_after_home_was_disconnected() {
        let mut fixture =
            VlcLibraryHomeViewStackViewControllerTestFixture::set_up().expect("setUp failed");

        let first_video = vlc_home_stack_media_item(300, VlcMlMediaType::Video, "First video");
        let first_song = vlc_home_stack_media_item(200, VlcMlMediaType::Audio, "First song");
        assert!(fixture.set_recently_added_items(
            vec![first_video.clone()],
            VlcHomeStackSectionId::RecentlyAddedVideos,
        ));
        assert!(fixture.set_recently_added_items(
            vec![first_song.clone()],
            VlcHomeStackSectionId::RecentlyAddedAudio,
        ));

        fixture.controller.disconnect_containers();

        let latest_video = vlc_home_stack_media_item(400, VlcMlMediaType::Video, "Other video");
        let latest_song = vlc_home_stack_media_item(500, VlcMlMediaType::Audio, "Latest song");
        fixture.model.list_of_recently_added_video_media = vec![latest_video.clone()];
        fixture.model.list_of_recently_added_audio_media = vec![latest_song.clone()];

        let emitted_video = fixture.controller.post_notification(
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET,
            &fixture.model,
        );
        let emitted_audio = fixture.controller.post_notification(
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET,
            &fixture.model,
        );
        assert!(emitted_video.is_empty());
        assert!(emitted_audio.is_empty());

        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&first_video)
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&first_song)
        );

        let reconnected = fixture.controller.connect_containers(&fixture.model);
        assert!(VlcLibraryHomeViewStackViewControllerTestFixture::snapshot_matches(
            &reconnected,
            VlcHomeStackSectionId::RecentlyAddedVideos,
            std::slice::from_ref(&latest_video),
        ));
        assert!(VlcLibraryHomeViewStackViewControllerTestFixture::snapshot_matches(
            &reconnected,
            VlcHomeStackSectionId::RecentlyAddedAudio,
            std::slice::from_ref(&latest_song),
        ));

        assert!(!fixture.controller.recently_added_videos_view.hidden);
        assert!(!fixture.controller.recently_added_audio_view.hidden);
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .header_view
                .item_count,
            1
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .header_view
                .item_count,
            1
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_videos_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&latest_video)
        );
        assert_eq!(
            fixture
                .controller
                .recently_added_audio_view
                .data_source
                .library_item_at_index_path(VlcIndexPath::for_item_in_section(0, 0)),
            Some(&latest_song)
        );
    }

    #[test]
    fn test_invalid_recently_added_group_and_media_type_conversions() {
        let model = VlcHomeStackMockLibraryModel::default();
        let err = VlcLibraryHomeViewRecentlyAddedCarouselContainerView::with_group(
            VlcMediaLibraryParentGroupType::VideoLibrary,
            &model,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        assert_eq!(EsCategory::from(VlcMlMediaType::Video), EsCategory::Video);
        assert_eq!(EsCategory::from(VlcMlMediaType::Audio), EsCategory::Audio);
        assert_eq!(EsCategory::from(VlcMlMediaType::Unknown), EsCategory::Unknown);
        assert_eq!(
            VlcFileDragRecognisingView::handle_pasteboard_from_drag_session_as_play_queue_items(),
            false
        );
        assert_eq!(SNAPSHOT_EXPECTATION_TIMEOUT, 5 * CLOCK_FREQ);
        assert_eq!(DISCONNECTED_EXPECTATION_TIMEOUT, 200 * (CLOCK_FREQ / 1_000));
    }
}
