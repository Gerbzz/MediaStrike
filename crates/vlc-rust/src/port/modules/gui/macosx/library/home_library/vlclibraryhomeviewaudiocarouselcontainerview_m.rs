//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewAudioCarouselContainerView.m`.
//!
//! Copyright (C) 2024-2026 VLC authors and VideoLAN (upstream original).
//! Authors (upstream): Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! / LGPL-2.1-or-later, matching upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Notification posted when `VLCLibraryAudioDataSource`'s displayed collection changes.
pub const VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification";

/// Collection view item identifier (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Notification posted when the recent audio media list is reset.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";

/// Notification posted when a recent audio media item is deleted.
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";

/// Notification posted when an audio media item is deleted.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelAudioMediaItemDeleted";

/// Notifications observed by [`LibraryHomeViewAudioCarouselContainerView::connect`] and
/// removed by [`LibraryHomeViewAudioCarouselContainerView::disconnect`].
pub const RECENT_MUSIC_NOTIFICATION_NAMES: [&str; 3] = [
    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
    VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
    VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
];

/// Selector tag for `displayedCollectionChanged:`.
pub const SELECTOR_DISPLAYED_COLLECTION_CHANGED: &str = "displayedCollectionChanged:";

/// Selector tag for `reloadRecentMusic:`.
pub const SELECTOR_RELOAD_RECENT_MUSIC: &str = "reloadRecentMusic:";

/// Audio library segments mirrored from `VLCAudioLibrarySegment` in `VLCLibraryAudioDataSource.h`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAudioLibrarySegment {
    /// `VLCAudioLibraryUnknownSegment = -1`
    #[default]
    Unknown = -1,
    /// `VLCAudioLibraryArtistsSegment`
    Artists = 0,
    /// `VLCAudioLibraryAlbumsSegment`
    Albums = 1,
    /// `VLCAudioLibrarySongsSegment`
    Songs = 2,
    /// `VLCAudioLibraryGenresSegment`
    Genres = 3,
    /// `VLCAudioLibraryRecentsSegment`
    Recents = 4,
}

impl VlcAudioLibrarySegment {
    /// Converts a raw integer discriminant to [`VlcAudioLibrarySegment`],
    /// returning [`VlcAudioLibrarySegment::Unknown`] for unrecognized values.
    pub const fn from_raw(value: isize) -> Self {
        match value {
            0 => Self::Artists,
            1 => Self::Albums,
            2 => Self::Songs,
            3 => Self::Genres,
            4 => Self::Recents,
            _ => Self::Unknown,
        }
    }

    /// Returns the underlying integer discriminant matching `VLCAudioLibrarySegment`.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns the localized header title string assigned in `setAudioLibrarySegment:`.
    pub const fn header_title(self) -> &'static str {
        match self {
            Self::Recents => "Recently listened to",
            Self::Artists => "Artists",
            Self::Albums => "Albums",
            Self::Songs => "Songs",
            Self::Genres => "Genres",
            Self::Unknown => "Unknown",
        }
    }

    /// Returns whether the header library navigation button should be enabled for this segment.
    pub const fn library_button_enabled(self) -> bool {
        !matches!(self, Self::Unknown)
    }

    /// Maps an audio carousel segment to the navigation sidebar's [`VlcLibrarySegmentType`],
    /// mirroring `openLibrary:`. Returns `None` for [`VlcAudioLibrarySegment::Unknown`].
    pub const fn to_library_segment_type(self) -> Option<VlcLibrarySegmentType> {
        match self {
            Self::Recents => Some(VlcLibrarySegmentType::Music),
            Self::Artists => Some(VlcLibrarySegmentType::ArtistsMusicSub),
            Self::Albums => Some(VlcLibrarySegmentType::AlbumsMusicSub),
            Self::Songs => Some(VlcLibrarySegmentType::SongsMusicSub),
            Self::Genres => Some(VlcLibrarySegmentType::GenresMusicSub),
            Self::Unknown => None,
        }
    }
}

/// Top-level library navigation segments mirrored from `VLCLibrarySegmentType` in `VLCLibrarySegment.h`.
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    Playlists = 11,
    PlaylistsMusicOnlyPlaylistsSub = 12,
    PlaylistsVideoOnlyPlaylistsSub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

/// Registered observer entry in [`NotificationCenter`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NotificationObserver {
    /// Unique identifier for the observing object (`self`).
    pub observer_id: u64,
    /// Selector / callback identifier (e.g., `"reloadRecentMusic:"`).
    pub selector: String,
    /// Notification name string.
    pub name: String,
    /// Optional sender object identifier (`object:`).
    pub object_id: Option<u64>,
}

/// Pure-Rust model of Cocoa `NSNotificationCenter.defaultCenter` observer registration.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NotificationCenter {
    observers: Vec<NotificationObserver>,
    last_posted_tick: VlcTick,
}

impl NotificationCenter {
    /// Creates an empty notification center.
    pub fn new() -> Self {
        Self {
            observers: Vec::new(),
            last_posted_tick: VLC_TICK_INVALID,
        }
    }

    /// Registers an observer for `(observer_id, selector, name, object_id)`.
    pub fn add_observer(
        &mut self,
        observer_id: u64,
        selector: impl Into<String>,
        name: impl Into<String>,
        object_id: Option<u64>,
    ) {
        let entry = NotificationObserver {
            observer_id,
            selector: selector.into(),
            name: name.into(),
            object_id,
        };
        if !self.observers.contains(&entry) {
            self.observers.push(entry);
        }
    }

    /// Removes matching observer entries for `(observer_id, name, object_id)`.
    ///
    /// When `object_id` is `None`, removes all observers matching `observer_id` and `name`,
    /// mirroring `removeObserver:name:object:nil`.
    pub fn remove_observer(&mut self, observer_id: u64, name: &str, object_id: Option<u64>) {
        self.observers.retain(|entry| {
            let matches_observer = entry.observer_id == observer_id;
            let matches_name = entry.name == name;
            let matches_object = object_id.is_none() || entry.object_id == object_id;
            !(matches_observer && matches_name && matches_object)
        });
    }

    /// Returns `true` if `observer_id` is currently observing `name`.
    pub fn has_observer(&self, observer_id: u64, name: &str) -> bool {
        self.observers
            .iter()
            .any(|entry| entry.observer_id == observer_id && entry.name == name)
    }

    /// Returns all registered entries for `observer_id`.
    pub fn observers_for(&self, observer_id: u64) -> Vec<&NotificationObserver> {
        self.observers
            .iter()
            .filter(|entry| entry.observer_id == observer_id)
            .collect()
    }

    /// Records the timestamp of a dispatched notification.
    pub fn mark_posted(&mut self, tick: VlcTick) {
        self.last_posted_tick = tick;
    }

    /// Returns the most recent notification dispatch timestamp.
    pub fn last_posted_tick(&self) -> VlcTick {
        self.last_posted_tick
    }
}

/// Pure-Rust representation of `VLCLibraryAudioDataSource` as used by the home carousel container.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioDataSource {
    /// Unique identifier for this data source instance (used for notification `object:` matching).
    pub id: u64,
    /// Collection view item reuse identifier (`collectionViewItemIdentifier`).
    pub collection_view_item_identifier: String,
    /// Bound `VLCLibraryModel` instance identifier, if resolved from `VLCMain`.
    pub library_model_id: Option<u64>,
    /// Bound collection view identifier (`collectionView`).
    pub collection_view_id: Option<u64>,
    /// Currently displayed audio library segment (`audioLibrarySegment`).
    pub audio_library_segment: VlcAudioLibrarySegment,
    /// Whether `setup` has been executed on this data source.
    pub is_setup: bool,
    /// Whether `connect` is currently active on this data source.
    pub is_connected: bool,
    /// Number of times `reloadData` has been invoked on this data source.
    pub reload_count: usize,
    /// Number of items in section `0` reported by the data source.
    pub displayed_item_count: usize,
}

impl Default for AudioDataSource {
    fn default() -> Self {
        Self::new(1)
    }
}

impl AudioDataSource {
    /// Allocates and initializes a new [`AudioDataSource`] (`[[VLCLibraryAudioDataSource alloc] init]`).
    pub fn new(id: u64) -> Self {
        Self {
            id,
            collection_view_item_identifier: String::new(),
            library_model_id: None,
            collection_view_id: None,
            audio_library_segment: VlcAudioLibrarySegment::Unknown,
            is_setup: false,
            is_connected: false,
            reload_count: 0,
            displayed_item_count: 0,
        }
    }

    /// Mirrors `[VLCLibraryAudioDataSource setup]`.
    pub fn setup(&mut self) {
        self.is_setup = true;
        self.audio_library_segment = VlcAudioLibrarySegment::Unknown;
    }

    /// Mirrors `[VLCLibraryAudioDataSource connect]`.
    pub fn connect(&mut self) {
        self.is_connected = true;
    }

    /// Mirrors `[VLCLibraryAudioDataSource disconnect]`.
    pub fn disconnect(&mut self) {
        self.is_connected = false;
    }

    /// Mirrors `[VLCLibraryAudioDataSource reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Mirrors `[dataSource collectionView:collectionView numberOfItemsInSection:0]`.
    pub fn number_of_items(&self) -> usize {
        self.displayed_item_count
    }
}

/// Pure-Rust representation of `VLCLibraryCarouselView` state touched by the container.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CarouselCollectionView {
    /// Unique identifier for this collection view instance.
    pub id: u64,
    /// Whether `collectionView.dataSource` has been attached.
    pub has_data_source: bool,
    /// Bound data source identifier (`collectionView.dataSource.id`).
    pub data_source_id: Option<u64>,
    /// Number of times `[self.collectionView reloadData]` has been called.
    pub reload_count: usize,
    /// Mirrors `collectionView.canScrollBackward`.
    pub can_scroll_backward: bool,
    /// Mirrors `collectionView.canScrollForward`.
    pub can_scroll_forward: bool,
}

impl Default for CarouselCollectionView {
    fn default() -> Self {
        Self::new(1)
    }
}

impl CarouselCollectionView {
    /// Creates a new carousel collection view.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            has_data_source: false,
            data_source_id: None,
            reload_count: 0,
            can_scroll_backward: false,
            can_scroll_forward: false,
        }
    }

    /// Mirrors `[NSCollectionView reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SectionHeaderView {
    /// Section title (`headerView.title`).
    pub title: String,
    /// Displayed item count (`headerView.itemCount`).
    pub item_count: usize,
    /// Enabled state of `headerView.libraryButton`.
    pub library_button_enabled: bool,
}

/// Pure-Rust representation of `VLCLibraryWindowNavigationSidebarViewController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NavigationSidebarController {
    /// Currently selected sidebar segment, if any.
    pub selected_segment: Option<VlcLibrarySegmentType>,
    /// Chronological list of `selectSegment:` calls for verification.
    pub selection_history: Vec<VlcLibrarySegmentType>,
}

impl NavigationSidebarController {
    /// Creates an empty navigation sidebar controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[navSidebarViewController selectSegment:segmentType]`.
    pub fn select_segment(&mut self, segment_type: VlcLibrarySegmentType) {
        self.selected_segment = Some(segment_type);
        self.selection_history.push(segment_type);
    }
}

/// Pure-Rust port of `VLCLibraryHomeViewAudioCarouselContainerView`.
///
/// Manages an audio carousel section on the macOS home view, wiring up a
/// [`VLCLibraryAudioDataSource`](AudioDataSource), observing recent-audio model
/// notifications to reload when showing recents, routing "Open Library" clicks
/// to the navigation sidebar, and updating the header title and button state
/// when `audio_library_segment` changes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryHomeViewAudioCarouselContainerView {
    observer_id: u64,
    next_data_source_id: u64,
    library_model_id: Option<u64>,
    data_source: Option<AudioDataSource>,
    collection_view: CarouselCollectionView,
    header_view: SectionHeaderView,
    left_button_hidden: bool,
    right_button_hidden: bool,
}

impl Default for LibraryHomeViewAudioCarouselContainerView {
    fn default() -> Self {
        Self::new(1, 100, None)
    }
}

impl LibraryHomeViewAudioCarouselContainerView {
    /// Creates a new [`LibraryHomeViewAudioCarouselContainerView`] with the given
    /// observer ID, collection view ID, and optional library model ID.
    pub fn new(observer_id: u64, collection_view_id: u64, library_model_id: Option<u64>) -> Self {
        let mut view = Self {
            observer_id,
            next_data_source_id: 1,
            library_model_id,
            data_source: None,
            collection_view: CarouselCollectionView::new(collection_view_id),
            header_view: SectionHeaderView::default(),
            left_button_hidden: true,
            right_button_hidden: true,
        };
        view.update_carousel_button_visibility();
        view
    }

    /// Returns the observer identifier used in [`NotificationCenter`].
    pub const fn observer_id(&self) -> u64 {
        self.observer_id
    }

    /// Sets the `VLCMain.sharedInstance.libraryController.libraryModel` identifier used by `setup_data_source`.
    pub fn set_library_model_id(&mut self, library_model_id: Option<u64>) {
        self.library_model_id = library_model_id;
    }

    /// Returns the notification name observed for displayed collection changes
    /// (`- (NSNotificationName)displayedCollectionChangedNotification`).
    pub const fn displayed_collection_changed_notification(&self) -> &'static str {
        VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
    }

    /// Performs initial setup mirroring `[VLCLibraryHomeViewBaseCarouselContainerView setup]`:
    /// sets up the data source if absent and connects notification observers.
    pub fn setup(&mut self, notification_center: &mut NotificationCenter) {
        if self.data_source.is_none() {
            self.setup_data_source();
        }
        self.connect(notification_center);
    }

    /// Instantiates and configures the [`AudioDataSource`] (`- (void)setupDataSource`).
    pub fn setup_data_source(&mut self) {
        let ds_id = self.next_data_source_id;
        self.next_data_source_id = self.next_data_source_id.saturating_add(1);

        let mut audio_data_source = AudioDataSource::new(ds_id);
        audio_data_source.collection_view_item_identifier =
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_owned();
        self.collection_view.has_data_source = true;
        self.collection_view.data_source_id = Some(ds_id);
        audio_data_source.library_model_id = self.library_model_id;
        audio_data_source.collection_view_id = Some(self.collection_view.id);
        audio_data_source.setup();
        self.data_source = Some(audio_data_source);
    }

    /// Returns the current [`VlcAudioLibrarySegment`] from the underlying data source
    /// (`- (VLCAudioLibrarySegment)audioLibrarySegment`).
    pub fn audio_library_segment(&self) -> VlcAudioLibrarySegment {
        self.data_source
            .as_ref()
            .map_or(VlcAudioLibrarySegment::Unknown, |ds| ds.audio_library_segment)
    }

    /// Connects base carousel notifications and registers recent-music deletion/reset
    /// observers (`- (void)connect`).
    pub fn connect(&mut self, notification_center: &mut NotificationCenter) {
        // [super connect]
        let notification_name = self.displayed_collection_changed_notification();
        if let Some(ds_id) = self.data_source.as_ref().map(|ds| ds.id) {
            self.disconnect(notification_center);
            notification_center.add_observer(
                self.observer_id,
                SELECTOR_DISPLAYED_COLLECTION_CHANGED,
                notification_name,
                Some(ds_id),
            );
            if let Some(ds_mut) = self.data_source.as_mut() {
                ds_mut.connect();
            }
            self.displayed_collection_changed();
        }

        for name in RECENT_MUSIC_NOTIFICATION_NAMES {
            notification_center.add_observer(
                self.observer_id,
                SELECTOR_RELOAD_RECENT_MUSIC,
                name,
                None,
            );
        }
    }

    /// Disconnects base carousel notifications and removes recent-music observers
    /// (`- (void)disconnect`).
    pub fn disconnect(&mut self, notification_center: &mut NotificationCenter) {
        // [super disconnect]
        let notification_name = self.displayed_collection_changed_notification();
        if let Some(ds) = self.data_source.as_mut() {
            let ds_id = ds.id;
            notification_center.remove_observer(self.observer_id, notification_name, Some(ds_id));
            ds.disconnect();
        }

        for name in RECENT_MUSIC_NOTIFICATION_NAMES {
            notification_center.remove_observer(self.observer_id, name, None);
        }
    }

    /// Reloads the data source when the active segment is [`VlcAudioLibrarySegment::Recents`]
    /// (`- (void)reloadRecentMusic:(NSNotification *)notification`).
    ///
    /// Returns `true` if `data_source.reload_data()` was invoked.
    pub fn reload_recent_music(&mut self, _notification_name: Option<&str>) -> bool {
        if self.audio_library_segment() == VlcAudioLibrarySegment::Recents {
            if let Some(ds) = self.data_source.as_mut() {
                ds.reload_data();
                return true;
            }
        }
        false
    }

    /// Navigates the sidebar to the full library section matching the current audio segment
    /// (`- (void)openLibrary:(id)sender`).
    ///
    /// Returns `Some(segment_type)` when navigation was triggered, or `None` for
    /// [`VlcAudioLibrarySegment::Unknown`].
    pub fn open_library(
        &self,
        nav_sidebar: &mut NavigationSidebarController,
    ) -> Option<VlcLibrarySegmentType> {
        let segment_type = self.audio_library_segment().to_library_segment_type()?;
        nav_sidebar.select_segment(segment_type);
        Some(segment_type)
    }

    /// Checked variant of [`Self::open_library`] returning a [`VlcResult`] for callers
    /// requiring explicit error propagation when the segment is unknown.
    pub fn try_open_library(
        &self,
        nav_sidebar: &mut NavigationSidebarController,
    ) -> VlcResult<VlcLibrarySegmentType> {
        self.open_library(nav_sidebar).ok_or_else(|| {
            VlcError::InvalidArg("cannot open library for unknown audio segment".to_owned())
        })
    }

    /// Updates the displayed [`VlcAudioLibrarySegment`] (`- (void)setAudioLibrarySegment:`),
    /// updating the header title, library button enabled state, data source segment, and
    /// triggering `[self.collectionView reloadData]` when the segment changes.
    pub fn set_audio_library_segment(&mut self, audio_library_segment: VlcAudioLibrarySegment) {
        if audio_library_segment == self.audio_library_segment() {
            return;
        }

        self.header_view.title = audio_library_segment.header_title().to_owned();
        if let Some(ds) = self.data_source.as_mut() {
            ds.audio_library_segment = audio_library_segment;
        }
        self.header_view.library_button_enabled = audio_library_segment.library_button_enabled();
        self.collection_view.reload_data();
    }

    /// Updates header item count and scroll button visibility (`- (void)displayedCollectionChanged:`).
    pub fn displayed_collection_changed(&mut self) {
        self.header_view.item_count = self
            .data_source
            .as_ref()
            .map_or(0, AudioDataSource::number_of_items);
        self.update_carousel_button_visibility();
    }

    /// Updates left/right scroll button hidden flags from collection view scroll capabilities.
    pub fn update_carousel_button_visibility(&mut self) {
        self.left_button_hidden = !self.collection_view.can_scroll_backward;
        self.right_button_hidden = !self.collection_view.can_scroll_forward;
    }

    /// Returns a reference to the attached data source, if initialized.
    pub fn data_source(&self) -> Option<&AudioDataSource> {
        self.data_source.as_ref()
    }

    /// Returns a mutable reference to the attached data source, if initialized.
    pub fn data_source_mut(&mut self) -> Option<&mut AudioDataSource> {
        self.data_source.as_mut()
    }

    /// Returns a reference to the section header view.
    pub fn header_view(&self) -> &SectionHeaderView {
        &self.header_view
    }

    /// Returns a reference to the carousel collection view.
    pub fn collection_view(&self) -> &CarouselCollectionView {
        &self.collection_view
    }

    /// Returns a mutable reference to the carousel collection view.
    pub fn collection_view_mut(&mut self) -> &mut CarouselCollectionView {
        &mut self.collection_view
    }

    /// Returns whether the left scroll button is currently hidden.
    pub const fn left_button_hidden(&self) -> bool {
        self.left_button_hidden
    }

    /// Returns whether the right scroll button is currently hidden.
    pub const fn right_button_hidden(&self) -> bool {
        self.right_button_hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_data_source_wires_identifiers_and_model() {
        let mut container = LibraryHomeViewAudioCarouselContainerView::new(42, 7, Some(99));
        let mut nc = NotificationCenter::new();

        assert_eq!(
            container.displayed_collection_changed_notification(),
            VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
        );
        assert_eq!(container.audio_library_segment(), VlcAudioLibrarySegment::Unknown);

        container.setup(&mut nc);

        let ds = container.data_source().expect("data source must be initialized");
        assert!(ds.is_setup);
        assert!(ds.is_connected);
        assert_eq!(
            ds.collection_view_item_identifier,
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
        );
        assert_eq!(ds.library_model_id, Some(99));
        assert_eq!(ds.collection_view_id, Some(7));
        assert!(container.collection_view().has_data_source);
        assert_eq!(container.collection_view().data_source_id, Some(ds.id));
    }

    #[test]
    fn connect_and_disconnect_manage_base_and_recent_music_observers() {
        let mut container = LibraryHomeViewAudioCarouselContainerView::new(11, 22, None);
        let mut nc = NotificationCenter::new();
        container.setup(&mut nc);

        assert!(nc.has_observer(
            11,
            VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION
        ));
        for name in RECENT_MUSIC_NOTIFICATION_NAMES {
            assert!(nc.has_observer(11, name));
        }

        container.disconnect(&mut nc);
        assert!(nc.observers_for(11).is_empty());
        assert!(!container.data_source().unwrap().is_connected);
    }

    #[test]
    fn set_audio_library_segment_updates_header_and_reloads_only_on_change() {
        let mut container = LibraryHomeViewAudioCarouselContainerView::new(1, 2, None);
        container.setup_data_source();

        let cases = [
            (VlcAudioLibrarySegment::Recents, "Recently listened to", true),
            (VlcAudioLibrarySegment::Artists, "Artists", true),
            (VlcAudioLibrarySegment::Albums, "Albums", true),
            (VlcAudioLibrarySegment::Songs, "Songs", true),
            (VlcAudioLibrarySegment::Genres, "Genres", true),
            (VlcAudioLibrarySegment::Unknown, "Unknown", false),
        ];

        for (expected_reloads, (segment, expected_title, expected_enabled)) in
            (1usize..).zip(cases)
        {
            // First set to Recents when Unknown is the final case; note Unknown -> Unknown
            // is a no-op so we ensure every case transitions from a different state.
            if segment == VlcAudioLibrarySegment::Unknown {
                container.set_audio_library_segment(VlcAudioLibrarySegment::Unknown);
                assert_eq!(container.header_view().title, expected_title);
                assert_eq!(
                    container.header_view().library_button_enabled,
                    expected_enabled
                );
                assert_eq!(container.collection_view().reload_count, expected_reloads);
                break;
            }
            container.set_audio_library_segment(segment);
            assert_eq!(container.audio_library_segment(), segment);
            assert_eq!(container.header_view().title, expected_title);
            assert_eq!(
                container.header_view().library_button_enabled,
                expected_enabled
            );
            assert_eq!(container.collection_view().reload_count, expected_reloads);

            // Setting the same segment again must be a no-op.
            container.set_audio_library_segment(segment);
            assert_eq!(container.collection_view().reload_count, expected_reloads);
        }
    }

    #[test]
    fn reload_recent_music_only_reloads_for_recents_segment() {
        let mut container = LibraryHomeViewAudioCarouselContainerView::new(1, 2, None);
        container.setup_data_source();

        container.set_audio_library_segment(VlcAudioLibrarySegment::Albums);
        assert!(!container.reload_recent_music(Some(VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED)));
        assert_eq!(container.data_source().unwrap().reload_count, 0);

        container.set_audio_library_segment(VlcAudioLibrarySegment::Recents);
        assert!(
            container.reload_recent_music(Some(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET))
        );
        assert_eq!(container.data_source().unwrap().reload_count, 1);
    }

    #[test]
    fn open_library_maps_audio_segments_to_sidebar_segments() {
        let mut container = LibraryHomeViewAudioCarouselContainerView::new(1, 2, None);
        container.setup_data_source();
        let mut sidebar = NavigationSidebarController::new();

        // Unknown does not navigate.
        assert_eq!(container.open_library(&mut sidebar), None);
        assert!(container.try_open_library(&mut sidebar).is_err());
        assert!(sidebar.selection_history.is_empty());

        let mappings = [
            (VlcAudioLibrarySegment::Recents, VlcLibrarySegmentType::Music),
            (VlcAudioLibrarySegment::Artists, VlcLibrarySegmentType::ArtistsMusicSub),
            (VlcAudioLibrarySegment::Albums, VlcLibrarySegmentType::AlbumsMusicSub),
            (VlcAudioLibrarySegment::Songs, VlcLibrarySegmentType::SongsMusicSub),
            (VlcAudioLibrarySegment::Genres, VlcLibrarySegmentType::GenresMusicSub),
        ];

        for (audio_seg, expected_sidebar_seg) in mappings {
            container.set_audio_library_segment(audio_seg);
            assert_eq!(
                container.open_library(&mut sidebar),
                Some(expected_sidebar_seg)
            );
            assert_eq!(sidebar.selected_segment, Some(expected_sidebar_seg));
        }
        assert_eq!(sidebar.selection_history.len(), 5);
    }
}
