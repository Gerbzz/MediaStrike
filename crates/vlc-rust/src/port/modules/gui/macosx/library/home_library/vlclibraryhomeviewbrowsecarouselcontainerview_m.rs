//! Pure-Rust port of `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselContainerView.m`.
//!
//! Upstream file: `videolan/vlc` `modules/gui/macosx/library/home-library/VLCLibraryHomeViewBrowseCarouselContainerView.m`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (upstream macOS interface module).
//!
//! Provides the home-library "Browse" carousel container state, notification
//! observation lifecycle, defaults-backed bookmarked location synchronization,
//! collection view data source / flow-layout sizing, and folder-browse action
//! dispatch.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::{BTreeSet, HashMap, VecDeque};

/// Reuse identifier for browse carousel collection view items
/// (`VLCLibraryHomeBrowseItemIdentifier`).
pub const VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER: &str = "VLCLibraryHomeBrowseItem";

/// Registered item class name (`VLCLibraryHomeBrowseCollectionViewItem`).
pub const VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_CLASS: &str =
    "VLCLibraryHomeBrowseCollectionViewItem";

/// Carousel view class name (`VLCLibraryHomeBrowseCarouselView`).
pub const VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_CLASS: &str =
    "VLCLibraryHomeBrowseCarouselView";

/// Defaults key storing the ordered list of bookmarked folder MRLs
/// (`VLCLibraryBookmarkedLocationsKey`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY: &str = "VLCLibraryBookmarkedLocations";

/// Notification posted when bookmarked library locations change
/// (`VLCLibraryBookmarkedLocationsChanged`).
pub const VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED: &str =
    "VLCLibraryBookmarkedLocationsChanged";

/// Standard defaults-changed notification name (`NSUserDefaultsDidChangeNotification`).
pub const NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION: &str =
    "NSUserDefaultsDidChangeNotification";

/// Localized section header title (`_NS("Browse")`).
pub const BROWSE_SECTION_HEADER_TITLE: &str = "Browse";

/// Selector name bound on browse carousel item cards (`browseBookmarkedLocation:`).
pub const BROWSE_BOOKMARKED_LOCATION_ACTION: &str = "browseBookmarkedLocation:";

/// Compact card width from `VLCUIUnits.libraryCompactCardSize` (`200.0`).
pub const LIBRARY_COMPACT_CARD_WIDTH: f64 = 200.0;

/// Compact card height from `VLCUIUnits.libraryCompactCardSize` (`72.0`).
pub const LIBRARY_COMPACT_CARD_HEIGHT: f64 = 72.0;

/// 2D size matching `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BrowseSize {
    pub width: f64,
    pub height: f64,
}

impl BrowseSize {
    /// Returns `VLCUIUnits.libraryCompactCardSize` (`200 x 72`).
    pub const fn library_compact_card_size() -> Self {
        Self {
            width: LIBRARY_COMPACT_CARD_WIDTH,
            height: LIBRARY_COMPACT_CARD_HEIGHT,
        }
    }
}

/// 2D rectangle matching `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct BrowseRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl BrowseRect {
    /// Zero rectangle (`NSZeroRect`).
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
}

/// Index path identifying an item inside a section (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct BrowseIndexPath {
    pub section: usize,
    pub item: usize,
}

impl BrowseIndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }

    pub const fn for_item(item: usize) -> Self {
        Self { section: 0, item }
    }
}

/// Section header view state (`VLCLibraryHomeViewSectionHeaderView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrowseSectionHeaderView {
    pub title: String,
    pub item_count: usize,
}

/// Card view configured for a single bookmarked location
/// (`VLCLibraryHomeViewBrowseCarouselItemView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BrowseCarouselItemView {
    pub mrl: String,
    pub carousel_bound: bool,
    pub target_bound: bool,
    pub action: String,
}

/// Collection view item produced by `itemForRepresentedObjectAtIndexPath:`
/// (`NSCollectionViewItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowseCarouselCollectionViewItem {
    pub identifier: String,
    pub index_path: BrowseIndexPath,
    pub represented_object: String,
    pub view: BrowseCarouselItemView,
}

/// Carousel collection view state (`VLCLibraryHomeBrowseCarouselView`).
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseCarouselView {
    pub view_class: String,
    pub frame: BrowseRect,
    pub registered_items: HashMap<String, String>,
    pub data_source_bound: bool,
    pub delegate_bound: bool,
    pub selection_index_paths: BTreeSet<BrowseIndexPath>,
    pub reload_count: u64,
}

impl BrowseCarouselView {
    /// Mirrors `[[VLCLibraryHomeBrowseCarouselView alloc] initWithFrame:NSZeroRect]`.
    pub fn new_zero_rect() -> Self {
        Self {
            view_class: VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_CLASS.to_owned(),
            frame: BrowseRect::ZERO,
            registered_items: HashMap::new(),
            data_source_bound: false,
            delegate_bound: false,
            selection_index_paths: BTreeSet::new(),
            reload_count: 0,
        }
    }

    /// Mirrors `-[NSCollectionView registerClass:forItemWithIdentifier:]`.
    pub fn register_class(&mut self, item_class: impl Into<String>, identifier: impl Into<String>) {
        self.registered_items
            .insert(identifier.into(), item_class.into());
    }

    /// Mirrors `-[NSCollectionView reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Notification center & defaults store abstraction for deterministic testing
/// and platform integration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BrowsePreferencesStore {
    pub string_arrays: HashMap<String, Vec<String>>,
    pub observed_notifications: Vec<String>,
}

impl BrowsePreferencesStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a string array under `key` (`NSUserDefaults`).
    pub fn set_string_array(&mut self, key: impl Into<String>, values: Vec<String>) {
        self.string_arrays.insert(key.into(), values);
    }

    /// Mirrors `[NSUserDefaults.standardUserDefaults stringArrayForKey:] ?: @[]`.
    pub fn string_array_for_key(&self, key: &str) -> Vec<String> {
        self.string_arrays.get(key).cloned().unwrap_or_default()
    }

    /// Registers a notification observer once (`NSNotificationCenter addObserver:`).
    pub fn add_observer(&mut self, name: &str) {
        if !self.observed_notifications.iter().any(|n| n == name) {
            self.observed_notifications.push(name.to_owned());
        }
    }

    /// Removes a notification observer (`NSNotificationCenter removeObserver:`).
    pub fn remove_observer(&mut self, name: &str) {
        self.observed_notifications.retain(|n| n != name);
    }

    /// Returns whether `name` is currently observed.
    pub fn is_observing(&self, name: &str) -> bool {
        self.observed_notifications.iter().any(|n| n == name)
    }
}

/// Navigation actions dispatched to `VLCMain.sharedInstance.libraryWindow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrowseLibraryWindowCommand {
    /// `[VLCMain.sharedInstance.libraryWindow goToBrowseSection:sender]`
    GoToBrowseSection { sender: Option<String> },
    /// `[VLCMain.sharedInstance.libraryWindow browseFolderByMrl:sender.mrl]`
    BrowseFolderByMrl { mrl: String },
}

/// Host bridge receiving navigation commands from the browse carousel container.
pub trait BrowseLibraryWindowSink {
    fn go_to_browse_section(&mut self, sender: Option<&str>) -> VlcResult<()>;
    fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()>;
}

/// In-memory command recorder implementing [`BrowseLibraryWindowSink`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingBrowseLibraryWindow {
    pub commands: Vec<BrowseLibraryWindowCommand>,
}

impl BrowseLibraryWindowSink for RecordingBrowseLibraryWindow {
    fn go_to_browse_section(&mut self, sender: Option<&str>) -> VlcResult<()> {
        self.commands.push(BrowseLibraryWindowCommand::GoToBrowseSection {
            sender: sender.map(str::to_owned),
        });
        Ok(())
    }

    fn browse_folder_by_mrl(&mut self, mrl: &str) -> VlcResult<()> {
        self.commands.push(BrowseLibraryWindowCommand::BrowseFolderByMrl {
            mrl: mrl.to_owned(),
        });
        Ok(())
    }
}

/// Port of `VLCLibraryHomeViewBrowseCarouselContainerView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewBrowseCarouselContainerView {
    pub base_setup_completed: bool,
    pub header_view: BrowseSectionHeaderView,
    pub item_height: f64,
    pub hidden: bool,
    pub collection_view: BrowseCarouselView,
    pub bookmarked_locations: Vec<String>,
    pub observing_bookmarks: bool,
    pub pending_main_thread_notifications: VecDeque<Option<String>>,
}

impl Default for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewBrowseCarouselContainerView {
    /// Creates an unconfigured container view prior to [`Self::setup`].
    pub fn new() -> Self {
        Self {
            base_setup_completed: false,
            header_view: BrowseSectionHeaderView::default(),
            item_height: 0.0,
            hidden: false,
            collection_view: Self::new_collection_view(),
            bookmarked_locations: Vec::new(),
            observing_bookmarks: false,
            pending_main_thread_notifications: VecDeque::new(),
        }
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView newCollectionView]`.
    pub fn new_collection_view() -> BrowseCarouselView {
        BrowseCarouselView::new_zero_rect()
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView setup]`.
    pub fn setup(&mut self, store: &BrowsePreferencesStore) {
        self.base_setup_completed = true;
        self.header_view.title = BROWSE_SECTION_HEADER_TITLE.to_owned();
        self.item_height = BrowseSize::library_compact_card_size().height;
        self.collection_view.register_class(
            VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_CLASS,
            VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER,
        );
        self.collection_view.data_source_bound = true;
        self.collection_view.delegate_bound = true;
        self.reload_data(store);
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView openLibrary:]`.
    pub fn open_library(
        &self,
        sender: Option<&str>,
        window: &mut dyn BrowseLibraryWindowSink,
    ) -> VlcResult<()> {
        window.go_to_browse_section(sender)
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView connect]`.
    pub fn connect(&mut self, store: &mut BrowsePreferencesStore) {
        if !self.observing_bookmarks {
            store.add_observer(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
            // Sidebar rename observation also updates defaults without posting
            // the bookmark notification; compare the saved array before refreshing.
            store.add_observer(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
            self.observing_bookmarks = true;
        }
        self.reload_data(store);
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView disconnect]`.
    pub fn disconnect(&mut self, store: &mut BrowsePreferencesStore) {
        store.remove_observer(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED);
        store.remove_observer(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION);
        self.observing_bookmarks = false;
        self.pending_main_thread_notifications.clear();
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView reloadData]`.
    pub fn reload_data(&mut self, store: &BrowsePreferencesStore) {
        self.bookmarked_locations =
            store.string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY);
        self.header_view.item_count = self.bookmarked_locations.len();
        self.hidden = self.bookmarked_locations.is_empty();
        self.collection_view.selection_index_paths.clear();
        self.collection_view.reload_data();
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView bookmarksChanged:]`.
    ///
    /// Returns `true` if a reload was performed immediately, or `false` if the
    /// event was queued for the main thread or ignored because bookmarks are
    /// not observed or unchanged.
    pub fn bookmarks_changed(
        &mut self,
        is_main_thread: bool,
        notification_name: Option<&str>,
        store: &BrowsePreferencesStore,
    ) -> bool {
        if !is_main_thread {
            self.pending_main_thread_notifications
                .push_back(notification_name.map(str::to_owned));
            return false;
        }

        let locations = store.string_array_for_key(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY);
        if self.observing_bookmarks && locations != self.bookmarked_locations {
            self.reload_data(store);
            return true;
        }
        false
    }

    /// Drains any background-thread `bookmarksChanged:` dispatches on the main thread.
    /// Returns the number of reloads triggered.
    pub fn drain_pending_main_thread_notifications(
        &mut self,
        store: &BrowsePreferencesStore,
    ) -> usize {
        let mut reloads = 0usize;
        while let Some(notification_name) = self.pending_main_thread_notifications.pop_front() {
            if self.bookmarks_changed(true, notification_name.as_deref(), store) {
                reloads += 1;
            }
        }
        reloads
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(&self, _section: usize) -> usize {
        self.bookmarked_locations.len()
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        index_path: BrowseIndexPath,
    ) -> VlcResult<BrowseCarouselCollectionViewItem> {
        if !self
            .collection_view
            .registered_items
            .contains_key(VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER)
        {
            return Err(VlcError::NotFound(format!(
                "unregistered collection view item identifier: {VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER}"
            )));
        }

        let mrl = self
            .bookmarked_locations
            .get(index_path.item)
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "bookmarked location index {} out of bounds (len {})",
                    index_path.item,
                    self.bookmarked_locations.len()
                ))
            })?
            .clone();

        Ok(BrowseCarouselCollectionViewItem {
            identifier: VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER.to_owned(),
            index_path,
            represented_object: mrl.clone(),
            view: BrowseCarouselItemView {
                mrl,
                carousel_bound: true,
                target_bound: true,
                action: BROWSE_BOOKMARKED_LOCATION_ACTION.to_owned(),
            },
        })
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView collectionView:layout:sizeForItemAtIndexPath:]`.
    pub const fn size_for_item_at_index_path(&self, _index_path: BrowseIndexPath) -> BrowseSize {
        BrowseSize::library_compact_card_size()
    }

    /// Mirrors `-[VLCLibraryHomeViewBrowseCarouselContainerView browseBookmarkedLocation:]`.
    pub fn browse_bookmarked_location(
        &self,
        sender: &BrowseCarouselItemView,
        window: &mut dyn BrowseLibraryWindowSink,
    ) -> VlcResult<()> {
        if sender.mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "browseBookmarkedLocation called with empty MRL".to_owned(),
            ));
        }
        window.browse_folder_by_mrl(&sender.mrl)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_initializes_header_size_registration_and_hidden_state() {
        let mut store = BrowsePreferencesStore::new();
        let mut view = VlcLibraryHomeViewBrowseCarouselContainerView::new();

        view.setup(&store);
        assert!(view.base_setup_completed);
        assert_eq!(view.header_view.title, "Browse");
        assert_eq!(view.header_view.item_count, 0);
        assert!((view.item_height - 72.0).abs() < f64::EPSILON);
        assert!(view.hidden);
        assert!(view.collection_view.data_source_bound);
        assert!(view.collection_view.delegate_bound);
        assert_eq!(
            view.collection_view
                .registered_items
                .get(VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER)
                .map(String::as_str),
            Some(VLC_LIBRARY_HOME_BROWSE_COLLECTION_VIEW_ITEM_CLASS)
        );
        assert_eq!(view.collection_view.reload_count, 1);

        store.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            vec!["file:///Users/vlc/Movies".to_owned()],
        );
        view.collection_view
            .selection_index_paths
            .insert(BrowseIndexPath::for_item(0));
        view.reload_data(&store);

        assert!(!view.hidden);
        assert_eq!(view.header_view.item_count, 1);
        assert!(view.collection_view.selection_index_paths.is_empty());
        assert_eq!(view.collection_view.reload_count, 2);
    }

    #[test]
    fn connect_disconnect_and_bookmarks_changed_deduplicate_and_marshal_main_thread() {
        let mut store = BrowsePreferencesStore::new();
        store.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            vec!["file:///tmp/alpha".to_owned()],
        );

        let mut view = VlcLibraryHomeViewBrowseCarouselContainerView::new();
        view.setup(&store);
        view.connect(&mut store);

        assert!(view.observing_bookmarks);
        assert!(store.is_observing(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED));
        assert!(store.is_observing(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION));
        let initial_reloads = view.collection_view.reload_count;

        // Unchanged defaults should not trigger an extra reload.
        assert!(!view.bookmarks_changed(true, Some(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION), &store));
        assert_eq!(view.collection_view.reload_count, initial_reloads);

        // Background-thread notification queues work without immediate reload.
        store.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            vec![
                "file:///tmp/alpha".to_owned(),
                "file:///tmp/beta".to_owned(),
            ],
        );
        assert!(!view.bookmarks_changed(false, Some(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED), &store));
        assert_eq!(view.collection_view.reload_count, initial_reloads);
        assert_eq!(view.pending_main_thread_notifications.len(), 1);

        // Draining on main thread reloads once because the array changed.
        assert_eq!(view.drain_pending_main_thread_notifications(&store), 1);
        assert_eq!(view.collection_view.reload_count, initial_reloads + 1);
        assert_eq!(view.number_of_items_in_section(0), 2);

        // Disconnecting removes observers and stops subsequent refreshes.
        view.disconnect(&mut store);
        assert!(!view.observing_bookmarks);
        assert!(!store.is_observing(VLC_LIBRARY_BOOKMARKED_LOCATIONS_CHANGED));
        assert!(!store.is_observing(NS_USER_DEFAULTS_DID_CHANGE_NOTIFICATION));

        store.set_string_array(VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY, vec![]);
        assert!(!view.bookmarks_changed(true, None, &store));
    }

    #[test]
    fn data_source_sizing_and_window_navigation_actions_match_upstream() {
        let mut store = BrowsePreferencesStore::new();
        store.set_string_array(
            VLC_LIBRARY_BOOKMARKED_LOCATIONS_KEY,
            vec![
                "file:///Media/Films".to_owned(),
                "smb://nas.local/Audio".to_owned(),
            ],
        );

        let mut view = VlcLibraryHomeViewBrowseCarouselContainerView::new();
        view.setup(&store);

        let size = view.size_for_item_at_index_path(BrowseIndexPath::for_item(1));
        assert_eq!(size, BrowseSize::library_compact_card_size());

        let item = view
            .item_for_represented_object_at_index_path(BrowseIndexPath::for_item(1))
            .expect("valid bookmark index");
        assert_eq!(item.identifier, VLC_LIBRARY_HOME_BROWSE_ITEM_IDENTIFIER);
        assert_eq!(item.represented_object, "smb://nas.local/Audio");
        assert_eq!(item.view.mrl, "smb://nas.local/Audio");
        assert!(item.view.carousel_bound);
        assert!(item.view.target_bound);
        assert_eq!(item.view.action, BROWSE_BOOKMARKED_LOCATION_ACTION);

        assert!(view
            .item_for_represented_object_at_index_path(BrowseIndexPath::for_item(5))
            .is_err());

        let mut window = RecordingBrowseLibraryWindow::default();
        view.open_library(Some("headerButton"), &mut window)
            .expect("open_library succeeds");
        view.browse_bookmarked_location(&item.view, &mut window)
            .expect("browse_bookmarked_location succeeds");

        assert_eq!(
            window.commands,
            vec![
                BrowseLibraryWindowCommand::GoToBrowseSection {
                    sender: Some("headerButton".to_owned()),
                },
                BrowseLibraryWindowCommand::BrowseFolderByMrl {
                    mrl: "smb://nas.local/Audio".to_owned(),
                },
            ]
        );

        let empty_card = BrowseCarouselItemView::default();
        assert!(view
            .browse_bookmarked_location(&empty_card, &mut window)
            .is_err());
    }
}
