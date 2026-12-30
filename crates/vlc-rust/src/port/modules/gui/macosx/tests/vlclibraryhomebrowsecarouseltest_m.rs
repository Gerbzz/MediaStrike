//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryHomeBrowseCarouselTest.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryHomeBrowseCarouselTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (and compatible with LGPL-2.1-or-later MediaStrike port terms)
//!
//! Models the AppKit mocking fixture, bookmarked-location defaults store, main-thread
//! notification dispatch, and Home Browse carousel container/view state machine tested
//! in `VLCLibraryHomeBrowseCarouselTest.m`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// User defaults key storing ordered bookmarked folder MRLs.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification posted when bookmarked library locations change.
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str = "VLCLibraryBookmarkedLocationsChanged";

/// Standard user-defaults change notification name.
pub const NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION: &str = "NSUserDefaultsDidChangeNotification";

/// Reuse identifier for Home Browse carousel collection-view items.
pub const VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER: &str = "VLCLibraryHomeBrowseItem";

/// Default container layout bounds matching `NSMakeRect(0., 0., 900., 200.)`.
pub const VLC_LIBRARY_CAROUSEL_WINDOW_WIDTH: f64 = 900.0;
pub const VLC_LIBRARY_CAROUSEL_WINDOW_HEIGHT: f64 = 200.0;

/// Maximum latency budget (in ticks) expected for main-queue reload expectations.
pub const RELOAD_EXPECTATION_TIMEOUT_TICKS: VlcTick = vlc_tick_from_sec(2);

/// Zero-based section/item coordinate mirroring `NSIndexPath`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an index path for `item` in `section`.
    pub const fn new(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Concrete collection-view class identity checked by factory tests.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CarouselViewKind {
    BaseLibraryCarouselView,
    HomeBrowseCarouselView,
}

/// Representation of a single Home Browse carousel card (`VLCLibraryHomeViewBrowseCarouselItemView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HomeBrowseCarouselItem {
    pub identifier: String,
    pub represented_object: String,
    pub mrl: String,
}

impl HomeBrowseCarouselItem {
    /// Builds a carousel item bound to the given `mrl`.
    pub fn new(mrl: impl Into<String>) -> Self {
        let mrl_str = mrl.into();
        Self {
            identifier: VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER.to_string(),
            represented_object: mrl_str.clone(),
            mrl: mrl_str,
        }
    }
}

/// Header view state for a home carousel section (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SectionHeaderView {
    pub title: String,
    pub item_count: usize,
    pub library_button_id: String,
}

impl Default for SectionHeaderView {
    fn default() -> Self {
        Self {
            title: "Browse".to_string(),
            item_count: 0,
            library_button_id: "libraryButton".to_string(),
        }
    }
}

/// In-memory isolated user defaults store mirroring `VLCAppKitMockingTestCase.defaults`.
#[derive(Debug, Clone, Default)]
pub struct MockUserDefaults {
    string_arrays: HashMap<String, Vec<String>>,
    flags: HashMap<String, VlcValue>,
}

impl MockUserDefaults {
    /// Creates an empty isolated defaults store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a string-array preference under `key`.
    pub fn set_string_array(&mut self, key: impl Into<String>, values: Vec<String>) {
        self.string_arrays.insert(key.into(), values);
    }

    /// Reads a string-array preference under `key`, returning an empty slice if absent.
    pub fn string_array_for_key(&self, key: &str) -> Vec<String> {
        self.string_arrays.get(key).cloned().unwrap_or_default()
    }

    /// Sets a scalar preference value under `key`.
    pub fn set_value(&mut self, key: impl Into<String>, value: VlcValue) {
        self.flags.insert(key.into(), value);
    }

    /// Removes any value stored for `key`.
    pub fn remove_object_for_key(&mut self, key: &str) {
        self.string_arrays.remove(key);
        self.flags.remove(key);
    }
}

/// Spy capturing `VLCMain.sharedInstance.libraryWindow` and external data-source callbacks.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LibraryWindowSpy {
    pub opened_mrls: Vec<String>,
    pub browse_section_open_count: usize,
    pub browse_section_sender: Option<String>,
    pub data_source_reload_count: usize,
}

impl LibraryWindowSpy {
    /// Records `-[VLCLibraryWindow browseFolderByMrl:]`.
    pub fn browse_folder_by_mrl(&mut self, mrl: &str) {
        self.opened_mrls.push(mrl.to_string());
    }

    /// Records `-[VLCLibraryWindow goToBrowseSection:]`.
    pub fn go_to_browse_section(&mut self, sender: impl Into<String>) {
        self.browse_section_open_count += 1;
        self.browse_section_sender = Some(sender.into());
    }

    /// Records `-[dataSource reloadData]`.
    pub fn reload_data(&mut self) {
        self.data_source_reload_count += 1;
    }
}

/// Base carousel container (`VLCLibraryHomeViewBaseCarouselContainerView`) state.
#[derive(Debug, Clone, Default)]
pub struct BaseCarouselContainerView {
    pub has_custom_data_source: bool,
    pub collection_view_kind: Option<CarouselViewKind>,
}

impl BaseCarouselContainerView {
    /// Instantiates the base container with its default `VLCLibraryCarouselView` kind.
    pub fn new() -> Self {
        Self {
            has_custom_data_source: false,
            collection_view_kind: Some(CarouselViewKind::BaseLibraryCarouselView),
        }
    }

    /// Returns the collection-view kind created by `newCollectionView`.
    pub fn new_collection_view_kind(&self) -> CarouselViewKind {
        self.collection_view_kind
            .unwrap_or(CarouselViewKind::BaseLibraryCarouselView)
    }

    /// Delegates `reloadData` to the attached data source when present.
    pub fn reload_data(&self, spy: &mut LibraryWindowSpy) {
        if self.has_custom_data_source {
            spy.reload_data();
        }
    }
}

/// Queued notification event awaiting main-queue drainage.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QueuedNotification {
    pub name: String,
    pub posted_from_thread: ThreadId,
}

/// Stateful model of `VLCLibraryHomeViewBrowseCarouselContainerView` and its `VLCLibraryHomeBrowseCarouselView`.
#[derive(Debug, Clone)]
pub struct HomeBrowseCarouselContainerView {
    pub header_view: SectionHeaderView,
    pub collection_view_kind: CarouselViewKind,
    pub hidden: bool,
    pub observing_bookmarks: bool,
    pub registered_observers: HashSet<String>,
    pub bookmarked_locations: Vec<String>,
    pub items: Vec<HomeBrowseCarouselItem>,
    pub selection_index_paths: Vec<IndexPath>,
    pub reload_count: usize,
    pub bookmark_notification_count: usize,
    pub all_reloads_on_main_thread: bool,
    pub observing_reloads: bool,
    pub observing_bookmark_hook: bool,
    pub main_thread_id: ThreadId,
}

impl HomeBrowseCarouselContainerView {
    /// Constructs and connects a new browse carousel container from `defaults`.
    pub fn new(defaults: &MockUserDefaults, main_thread_id: ThreadId) -> Self {
        let mut view = Self {
            header_view: SectionHeaderView::default(),
            collection_view_kind: CarouselViewKind::HomeBrowseCarouselView,
            hidden: true,
            observing_bookmarks: false,
            registered_observers: HashSet::new(),
            bookmarked_locations: Vec::new(),
            items: Vec::new(),
            selection_index_paths: Vec::new(),
            reload_count: 0,
            bookmark_notification_count: 0,
            all_reloads_on_main_thread: true,
            observing_reloads: false,
            observing_bookmark_hook: false,
            main_thread_id,
        };
        view.connect(defaults);
        view
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView connect]`.
    /// Registers each notification observer at most once and performs an initial reload.
    pub fn connect(&mut self, defaults: &MockUserDefaults) {
        if !self.observing_bookmarks {
            self.registered_observers
                .insert(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED.to_string());
            self.registered_observers
                .insert(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION.to_string());
            self.observing_bookmarks = true;
        }
        self.reload_data(defaults);
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView disconnect]`.
    pub fn disconnect(&mut self) {
        self.registered_observers
            .remove(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        self.registered_observers
            .remove(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        self.observing_bookmarks = false;
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView reloadData]`.
    pub fn reload_data(&mut self, defaults: &MockUserDefaults) {
        let locations = defaults.string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY);
        self.bookmarked_locations = locations.clone();
        self.header_view.item_count = self.bookmarked_locations.len();
        self.hidden = self.bookmarked_locations.is_empty();
        self.selection_index_paths.clear();
        self.items = locations.into_iter().map(HomeBrowseCarouselItem::new).collect();

        if self.observing_reloads {
            self.reload_count += 1;
            let on_main = thread::current().id() == self.main_thread_id;
            self.all_reloads_on_main_thread &= on_main;
        }
    }

    /// Handles a notification delivered on the main thread after queue dispatch.
    pub fn receive_notification_on_main_thread(
        &mut self,
        name: &str,
        defaults: &MockUserDefaults,
    ) {
        if !self.observing_bookmarks || !self.registered_observers.contains(name) {
            return;
        }
        if self.observing_bookmark_hook && name == VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED {
            self.bookmark_notification_count += 1;
        }
        let current = defaults.string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY);
        if current != self.bookmarked_locations {
            self.reload_data(defaults);
        }
    }

    /// Mirrors `-[NSCollectionView numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, section: usize) -> usize {
        if section == 0 {
            self.items.len()
        } else {
            0
        }
    }

    /// Mirrors `-[NSCollectionView itemAtIndexPath:]`.
    pub fn item_at_index_path(&self, path: IndexPath) -> Option<&HomeBrowseCarouselItem> {
        if path.section != 0 {
            return None;
        }
        self.items.get(path.item)
    }

    /// Mirrors `-[VLCLibraryHomeBrowseCarouselView activateItemAtIndexPath:]`.
    pub fn activate_item_at_index_path(
        &self,
        index_path: Option<IndexPath>,
        window: &mut LibraryWindowSpy,
    ) {
        let Some(path) = index_path else {
            return;
        };
        if path.section != 0 || path.item >= self.number_of_items_in_section(0) {
            return;
        }
        if let Some(item) = self.item_at_index_path(path) {
            window.browse_folder_by_mrl(&item.mrl);
        }
    }

    /// Mirrors `-[VLCLibraryHomeBrowseCarouselView requestContextMenuForItemAtIndexPath:event:]`.
    pub const fn request_context_menu_for_item_at_index_path(&self, _path: IndexPath) -> bool {
        false
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView openLibrary:]`.
    pub fn click_header_library_button(&self, window: &mut LibraryWindowSpy) {
        window.go_to_browse_section(self.header_view.library_button_id.clone());
    }
}

/// Pure-Rust test fixture corresponding to `VLCLibraryHomeBrowseCarouselTest`.
pub struct HomeBrowseCarouselTestCase {
    pub defaults: MockUserDefaults,
    pub container: Option<HomeBrowseCarouselContainerView>,
    pub window_spy: LibraryWindowSpy,
    pub main_queue: Arc<Mutex<Vec<QueuedNotification>>>,
    pub main_thread_id: ThreadId,
    pub window_dimensions: Option<(f64, f64)>,
}

impl HomeBrowseCarouselTestCase {
    /// Sets up a fresh isolated test fixture on the calling thread (treated as main thread).
    pub fn new() -> Self {
        Self {
            defaults: MockUserDefaults::new(),
            container: None,
            window_spy: LibraryWindowSpy::default(),
            main_queue: Arc::new(Mutex::new(Vec::new())),
            main_thread_id: thread::current().id(),
            window_dimensions: None,
        }
    }

    /// Creates the carousel container with optional initial bookmarked locations.
    pub fn create_container_with_locations(&mut self, locations: Option<&[&str]>) {
        match locations {
            None => self.defaults.remove_object_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY),
            Some(list) => self.defaults.set_string_array(
                VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
                list.iter().map(|s| (*s).to_string()).collect(),
            ),
        }
        self.container = Some(HomeBrowseCarouselContainerView::new(
            &self.defaults,
            self.main_thread_id,
        ));
    }

    /// Attaches the container to a host layout surface and drains pending main-queue work.
    pub fn layout_container(&mut self) {
        if self.window_dimensions.is_none() {
            self.window_dimensions = Some((
                VLC_LIBRARY_CAROUSEL_WINDOW_WIDTH,
                VLC_LIBRARY_CAROUSEL_WINDOW_HEIGHT,
            ));
        }
        self.drain_main_queue();
    }

    /// Enables reload observation on the active container.
    pub fn observe_reloads(&mut self) -> VlcResult<()> {
        let container = self
            .container
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        container.observing_reloads = true;
        Ok(())
    }

    /// Enables bookmark-notification delivery counting on the active container.
    pub fn observe_bookmark_notifications(&mut self) -> VlcResult<()> {
        let container = self
            .container
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        container.observing_bookmark_hook = true;
        Ok(())
    }

    /// Posts a notification synchronously on the main thread and drains the queue.
    pub fn post_notification(&mut self, name: &str) {
        if let Ok(mut queue) = self.main_queue.lock() {
            queue.push(QueuedNotification {
                name: name.to_string(),
                posted_from_thread: thread::current().id(),
            });
        }
        self.drain_main_queue();
    }

    /// Posts a notification from a background worker thread; delivery is marshaled to the main queue.
    pub fn post_notification_from_background(&mut self, name: &str) -> VlcResult<()> {
        let queue_ref = Arc::clone(&self.main_queue);
        let event_name = name.to_string();
        let handle = thread::spawn(move || {
            if let Ok(mut queue) = queue_ref.lock() {
                queue.push(QueuedNotification {
                    name: event_name,
                    posted_from_thread: thread::current().id(),
                });
            }
        });
        handle
            .join()
            .map_err(|_| VlcError::Generic("background notification thread panicked".to_string()))?;
        self.drain_main_queue();
        Ok(())
    }

    /// Drains all queued notifications on the main thread.
    pub fn drain_main_queue(&mut self) {
        let pending = {
            let Ok(mut guard) = self.main_queue.lock() else {
                return;
            };
            std::mem::take(&mut *guard)
        };
        if let Some(container) = self.container.as_mut() {
            for event in pending {
                container.receive_notification_on_main_thread(&event.name, &self.defaults);
            }
        }
    }

    /// Verifies that container layout, item count, header count, and card MRLs match `expected`.
    pub fn assert_locations(&mut self, expected: &[&str]) -> VlcResult<()> {
        self.layout_container();
        let container = self.container.as_ref().ok_or(VlcError::NoObj)?;
        if container.number_of_items_in_section(0) != expected.len() {
            return Err(VlcError::Generic(format!(
                "expected {} items in section 0, found {}",
                expected.len(),
                container.number_of_items_in_section(0)
            )));
        }
        if container.header_view.item_count != expected.len() {
            return Err(VlcError::Generic(format!(
                "expected header item_count {}, found {}",
                expected.len(),
                container.header_view.item_count
            )));
        }
        for (idx, expected_mrl) in expected.iter().enumerate() {
            let item = container
                .item_at_index_path(IndexPath::new(idx, 0))
                .ok_or_else(|| {
                    VlcError::NotFound(format!("Bookmark {idx} should have a visible item"))
                })?;
            if item.represented_object != *expected_mrl || item.mrl != *expected_mrl {
                return Err(VlcError::Generic(format!(
                    "mismatch at index {idx}: expected {expected_mrl}, got {} / {}",
                    item.represented_object, item.mrl
                )));
            }
        }
        Ok(())
    }
}

impl Default for HomeBrowseCarouselTestCase {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_and_empty_bookmarks_hide_container_and_restore_ordered_cards() {
        let mut tc = HomeBrowseCarouselTestCase::new();
        tc.create_container_with_locations(None);
        assert!(tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&[]).unwrap();

        tc.defaults
            .set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, vec![]);
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        assert!(tc.container.as_ref().unwrap().hidden);

        let locations = [
            "file:///tmp/VLC%20Home%20Browse/",
            "smb://nas.example/Media%20Library/",
            "https://cloud.example/OneDrive/",
        ];
        tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            locations.iter().map(|s| (*s).to_string()).collect(),
        );
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        assert!(!tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&locations).unwrap();

        tc.defaults
            .set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, vec![]);
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        assert!(tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&[]).unwrap();
    }

    #[test]
    fn defaults_notification_refreshes_renamed_and_reordered_bookmarks_only() {
        let mut tc = HomeBrowseCarouselTestCase::new();
        let initial = ["smb://nas.example/first/", "https://cloud.example/second/"];
        tc.create_container_with_locations(Some(&initial));
        tc.observe_reloads().unwrap();

        let renamed = [
            "https://cloud.example/second/",
            "smb://nas.example/Renamed%20Folder/",
        ];
        tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            renamed.iter().map(|s| (*s).to_string()).collect(),
        );
        tc.post_notification(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        assert_eq!(tc.container.as_ref().unwrap().reload_count, 1);
        tc.assert_locations(&renamed).unwrap();

        tc.defaults
            .set_value("VLCBrowseTestUnrelatedPreference", VlcValue::Bool(true));
        tc.post_notification(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        assert_eq!(tc.container.as_ref().unwrap().reload_count, 1);
        tc.assert_locations(&renamed).unwrap();
    }

    #[test]
    fn background_bookmark_notification_reloads_on_main_thread() {
        let mut tc = HomeBrowseCarouselTestCase::new();
        tc.create_container_with_locations(Some(&[]));
        tc.observe_reloads().unwrap();

        let locations = ["smb://nas.example/Background%20Update/"];
        tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            locations.iter().map(|s| (*s).to_string()).collect(),
        );
        tc.post_notification_from_background(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED)
            .unwrap();

        let container = tc.container.as_ref().unwrap();
        assert!(container.all_reloads_on_main_thread);
        assert_eq!(container.reload_count, 1);
        assert!(!container.hidden);
        tc.assert_locations(&locations).unwrap();
        assert_eq!(RELOAD_EXPECTATION_TIMEOUT_TICKS, 2_000_000);
    }

    #[test]
    fn disconnect_ignores_notifications_and_repeated_connect_delivers_once() {
        let mut tc = HomeBrowseCarouselTestCase::new();
        let initial = ["smb://nas.example/original/"];
        tc.create_container_with_locations(Some(&initial));
        tc.observe_reloads().unwrap();

        tc.container.as_mut().unwrap().disconnect();
        tc.defaults
            .set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, vec![]);
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        tc.post_notification(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        assert_eq!(tc.container.as_ref().unwrap().reload_count, 0);
        assert!(!tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&initial).unwrap();

        tc.container.as_mut().unwrap().connect(&tc.defaults);
        assert_eq!(tc.container.as_ref().unwrap().reload_count, 1);
        assert!(tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&[]).unwrap();

        let replacement = ["https://cloud.example/replacement/"];
        tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            replacement.iter().map(|s| (*s).to_string()).collect(),
        );
        tc.post_notification(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        assert_eq!(tc.container.as_ref().unwrap().reload_count, 2);
        assert!(!tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&replacement).unwrap();

        // Repeated connect must keep a single notification subscription.
        let mut dedup_tc = HomeBrowseCarouselTestCase::new();
        dedup_tc.create_container_with_locations(Some(&[]));
        dedup_tc.observe_bookmark_notifications().unwrap();
        for _ in 0..3 {
            let defaults = dedup_tc.defaults.clone();
            dedup_tc.container.as_mut().unwrap().connect(&defaults);
        }
        let one_observer = ["smb://nas.example/one-observer/"];
        dedup_tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            one_observer.iter().map(|s| (*s).to_string()).collect(),
        );
        dedup_tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        assert_eq!(
            dedup_tc
                .container
                .as_ref()
                .unwrap()
                .bookmark_notification_count,
            1
        );
        dedup_tc.assert_locations(&one_observer).unwrap();
    }

    #[test]
    fn card_activation_header_show_all_and_base_factory_delegation() {
        let mut tc = HomeBrowseCarouselTestCase::new();
        let locations = [
            "smb://nas.example/Media%20Library/",
            "https://cloud.example/OneDrive/?path=Film%20Night",
        ];
        tc.create_container_with_locations(Some(&locations));
        tc.assert_locations(&locations).unwrap();

        // Header "Show All" button opens browse section.
        {
            let container = tc.container.as_ref().unwrap();
            container.click_header_library_button(&mut tc.window_spy);
            assert_eq!(tc.window_spy.browse_section_open_count, 1);
            assert_eq!(
                tc.window_spy.browse_section_sender.as_deref(),
                Some("libraryButton")
            );
        }

        // Valid cards preserve exact URL; invalid/out-of-bounds paths and context menu are rejected.
        {
            let container = tc.container.as_ref().unwrap();
            for (index, expected) in locations.iter().enumerate() {
                container.activate_item_at_index_path(
                    Some(IndexPath::new(index, 0)),
                    &mut tc.window_spy,
                );
                assert_eq!(tc.window_spy.opened_mrls.len(), index + 1);
                assert_eq!(tc.window_spy.opened_mrls.last().map(String::as_str), Some(*expected));
            }
            container.activate_item_at_index_path(None, &mut tc.window_spy);
            container.activate_item_at_index_path(Some(IndexPath::new(0, 1)), &mut tc.window_spy);
            container.activate_item_at_index_path(
                Some(IndexPath::new(locations.len(), 0)),
                &mut tc.window_spy,
            );
            assert_eq!(tc.window_spy.opened_mrls.len(), locations.len());
            assert!(!container.request_context_menu_for_item_at_index_path(IndexPath::new(0, 0)));
        }

        tc.defaults
            .set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, vec![]);
        tc.post_notification(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        tc.container
            .as_ref()
            .unwrap()
            .activate_item_at_index_path(Some(IndexPath::new(0, 0)), &mut tc.window_spy);
        assert_eq!(tc.window_spy.opened_mrls.len(), locations.len());
        assert!(tc.container.as_ref().unwrap().hidden);

        // Base factory produces BaseLibraryCarouselView and delegates reloadData to dataSource.
        let mut base = BaseCarouselContainerView::new();
        assert_eq!(
            base.new_collection_view_kind(),
            CarouselViewKind::BaseLibraryCarouselView
        );
        assert_eq!(
            tc.container.as_ref().unwrap().collection_view_kind,
            CarouselViewKind::HomeBrowseCarouselView
        );
        base.has_custom_data_source = true;
        base.reload_data(&mut tc.window_spy);
        assert_eq!(tc.window_spy.data_source_reload_count, 1);

        let subclass_refresh = ["smb://nas.example/subclass-refresh/"];
        tc.defaults.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            subclass_refresh.iter().map(|s| (*s).to_string()).collect(),
        );
        tc.container.as_mut().unwrap().reload_data(&tc.defaults);
        assert_eq!(tc.window_spy.data_source_reload_count, 1);
        assert!(!tc.container.as_ref().unwrap().hidden);
        tc.assert_locations(&subclass_refresh).unwrap();
    }
}
