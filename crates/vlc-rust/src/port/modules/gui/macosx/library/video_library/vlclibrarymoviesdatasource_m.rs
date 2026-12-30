//! Pure-Rust port of `videolan/vlc` macOS GUI library movies data source:
//! `modules/gui/macosx/library/video-library/VLCLibraryMoviesDataSource.m`
//! (and its companion interface `VLCLibraryMoviesDataSource.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as distributed with `videolan/vlc`)

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Notification posted whenever the movies data source reloads its displayed collection.
///
/// Upstream symbol: `VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification`.
pub const VLC_LIBRARY_MOVIES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification";

/// Exact upstream Objective-C constant name alias for
/// [`VLC_LIBRARY_MOVIES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification: &str =
    VLC_LIBRARY_MOVIES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION;

/// Notification name posted by `VLCLibraryModel` when the movies list is reset.
///
/// Upstream symbol: `VLCLibraryModelListOfMoviesReset`.
pub const VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET: &str = "VLCLibraryModelListOfMoviesReset";

/// Reuse identifier for `VLCLibraryCollectionViewItem`.
///
/// Upstream symbol: `VLCLibraryCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Supplementary element kind & identifier for `VLCLibraryCollectionViewMediaItemSupplementaryDetailView`.
///
/// Upstream symbol: `VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind`.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// Parent group category matching `VLCMediaLibraryParentGroupType` in `VLCLibraryDataTypes.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Collection view item address (`NSIndexPath` for section/item).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Mirrors `[NSIndexPath indexPathForItem:item inSection:section]`.
    pub const fn for_item(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Pure-Rust representation of a movie entry (`VLCMediaLibraryMovie` / `id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub release_year: Option<u32>,
    pub summary: String,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMovie {
    /// Creates a new movie item with default invalid tick duration and empty metadata.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            release_year: None,
            summary: String::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Creates a movie item with duration specified in seconds via `vlc_tick_from_sec`.
    pub fn with_duration_sec(
        library_id: i64,
        title: impl Into<String>,
        duration_sec: i64,
    ) -> Self {
        let mut item = Self::new(library_id, title);
        item.duration = vlc_tick_from_sec(duration_sec);
        item
    }
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryMovie,
    pub parent_type: VlcMediaLibraryParentGroupType,
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(item: VlcMediaLibraryMovie, parent_type: VlcMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Pure-Rust representation of `VLCLibraryCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionViewItem {
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Pure-Rust representation of `VLCLibraryCollectionViewMediaItemSupplementaryDetailView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
    pub kind: String,
    pub identifier: String,
    pub index_path: IndexPath,
    pub represented_item: Option<VlcLibraryRepresentedItem>,
    pub selected_item: Option<VlcLibraryCollectionViewItem>,
}

/// Pure-Rust model backing the movies library (`VLCLibraryModel` subset used by this data source).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryModel {
    movies: Vec<VlcMediaLibraryMovie>,
}

impl VlcLibraryModel {
    pub fn new(movies: Vec<VlcMediaLibraryMovie>) -> Self {
        Self { movies }
    }

    /// Mirrors `VLCLibraryModel.numberOfMovies`.
    pub fn number_of_movies(&self) -> usize {
        self.movies.len()
    }

    /// Mirrors `VLCLibraryModel.listOfMovies`.
    pub fn list_of_movies(&self) -> &[VlcMediaLibraryMovie] {
        &self.movies
    }

    /// Replaces the current movie list and returns the updated count.
    pub fn set_movies(&mut self, movies: Vec<VlcMediaLibraryMovie>) -> usize {
        self.movies = movies;
        self.movies.len()
    }
}

/// Minimal `NSCollectionView` state host required by `VLCLibraryMoviesDataSource`.
#[derive(Debug, Clone, Default)]
pub struct VlcCollectionView {
    pub reload_count: usize,
    items: HashMap<IndexPath, VlcLibraryCollectionViewItem>,
    supplementary_views:
        HashMap<(String, IndexPath), VlcLibraryCollectionViewMediaItemSupplementaryDetailView>,
}

impl VlcCollectionView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[NSCollectionView makeItemWithIdentifier:forIndexPath:]`.
    pub fn make_item_with_identifier(
        &mut self,
        identifier: &str,
        index_path: IndexPath,
    ) -> VlcLibraryCollectionViewItem {
        let item = VlcLibraryCollectionViewItem {
            identifier: identifier.to_string(),
            index_path,
            represented_item: None,
        };
        self.items.insert(index_path, item.clone());
        item
    }

    /// Updates the stored item for `index_path` so `item_at_index_path` reflects mutations.
    pub fn store_item(&mut self, index_path: IndexPath, item: VlcLibraryCollectionViewItem) {
        self.items.insert(index_path, item);
    }

    /// Mirrors `-[NSCollectionView itemAtIndexPath:]`.
    pub fn item_at_index_path(&self, index_path: IndexPath) -> Option<VlcLibraryCollectionViewItem> {
        self.items.get(&index_path).cloned()
    }

    /// Mirrors `-[NSCollectionView makeSupplementaryViewOfKind:withIdentifier:forIndexPath:]`.
    pub fn make_supplementary_view_of_kind(
        &mut self,
        kind: &str,
        identifier: &str,
        index_path: IndexPath,
    ) -> VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
        let view = VlcLibraryCollectionViewMediaItemSupplementaryDetailView {
            kind: kind.to_string(),
            identifier: identifier.to_string(),
            index_path,
            represented_item: None,
            selected_item: None,
        };
        self.supplementary_views
            .insert((kind.to_string(), index_path), view.clone());
        view
    }

    /// Mirrors `-[NSCollectionView reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Minimal `NSTableView` state host required by `VLCLibraryMoviesDataSource`.
#[derive(Debug, Clone, Default)]
pub struct VlcTableView {
    pub reload_count: usize,
}

impl VlcTableView {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `-[NSTableView reloadData]`.
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }
}

/// Notification payload modeled after `NSNotification`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub name: String,
    pub object_id: Option<u64>,
    pub user_info: Option<HashMap<String, String>>,
}

type ObserverCallback = Arc<dyn Fn(&Notification) + Send + Sync>;

#[derive(Clone)]
struct ObserverEntry {
    id: u64,
    name: String,
    object_id: Option<u64>,
    callback: ObserverCallback,
}

/// Thread-safe pure-Rust equivalent of `NSNotificationCenter`.
#[derive(Default)]
pub struct NotificationCenter {
    next_id: AtomicU64,
    observers: Mutex<Vec<ObserverEntry>>,
    posted: Mutex<Vec<Notification>>,
}

impl std::fmt::Debug for NotificationCenter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let obs_len = self.observers.lock().map(|g| g.len()).unwrap_or(0);
        let posted_len = self.posted.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("NotificationCenter")
            .field("observer_count", &obs_len)
            .field("posted_count", &posted_len)
            .finish()
    }
}

impl NotificationCenter {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Registers an observer callback for `name` (and optional `object_id` filter).
    pub fn add_observer(
        &self,
        name: impl Into<String>,
        object_id: Option<u64>,
        callback: ObserverCallback,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let entry = ObserverEntry {
            id,
            name: name.into(),
            object_id,
            callback,
        };
        if let Ok(mut guard) = self.observers.lock() {
            guard.push(entry);
        }
        id
    }

    /// Removes a specific observer registration by its handle id.
    pub fn remove_observer(&self, observer_id: u64) {
        if let Ok(mut guard) = self.observers.lock() {
            guard.retain(|entry| entry.id != observer_id);
        }
    }

    /// Returns the number of currently registered observers.
    pub fn observer_count(&self) -> usize {
        self.observers.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Posts a notification, recording it and invoking matching observers outside the lock.
    pub fn post_notification(
        &self,
        name: impl Into<String>,
        object_id: Option<u64>,
        user_info: Option<HashMap<String, String>>,
    ) {
        let notification = Notification {
            name: name.into(),
            object_id,
            user_info,
        };
        if let Ok(mut posted) = self.posted.lock() {
            posted.push(notification.clone());
        }
        let callbacks: Vec<ObserverCallback> = match self.observers.lock() {
            Ok(guard) => guard
                .iter()
                .filter(|entry| {
                    entry.name == notification.name
                        && (entry.object_id.is_none() || entry.object_id == notification.object_id)
                })
                .map(|entry| Arc::clone(&entry.callback))
                .collect(),
            Err(_) => Vec::new(),
        };
        for cb in callbacks {
            cb(&notification);
        }
    }

    /// Returns a snapshot of all posted notifications (useful for verification).
    pub fn posted_notifications(&self) -> Vec<Notification> {
        self.posted
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }
}

/// Marker trait mirroring `VLCLibraryDataSource`.
pub trait VlcLibraryDataSource {}

/// Trait mirroring `VLCLibraryConnectableDataSource`.
pub trait VlcLibraryConnectableDataSource: VlcLibraryDataSource {
    fn connect(&self);
    fn disconnect(&self);
}

/// Trait mirroring `VLCLibraryCollectionViewDataSource` + `NSCollectionViewDataSource`.
pub trait VlcLibraryCollectionViewDataSource: VlcLibraryDataSource {
    fn number_of_sections_in_collection_view(&self, collection_view: &VlcCollectionView) -> usize;
    fn number_of_items_in_section(
        &self,
        collection_view: &VlcCollectionView,
        section: usize,
    ) -> usize;
    fn item_for_represented_object_at_index_path(
        &self,
        collection_view: &mut VlcCollectionView,
        index_path: IndexPath,
    ) -> VlcResult<VlcLibraryCollectionViewItem>;
    fn view_for_supplementary_element_of_kind(
        &self,
        collection_view: &mut VlcCollectionView,
        kind: &str,
        index_path: IndexPath,
    ) -> VlcResult<Option<VlcLibraryCollectionViewMediaItemSupplementaryDetailView>>;
    fn library_item_at_index_path(
        &self,
        index_path: IndexPath,
        collection_view: &VlcCollectionView,
    ) -> Option<VlcMediaLibraryMovie>;
    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryMovie,
    ) -> Option<IndexPath>;
    fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<IndexPath>,
        collection_view: &VlcCollectionView,
    ) -> Vec<VlcLibraryRepresentedItem>;
    fn supplementary_detail_view_kind(&self) -> &'static str;
    fn reload_data(&self);
}

/// Trait mirroring `VLCLibraryTableViewDataSource` + `NSTableViewDataSource`.
pub trait VlcLibraryTableViewDataSource: VlcLibraryDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;
    fn number_of_rows_in_table_view(&self, table_view: &VlcTableView) -> usize;
    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableView>,
    ) -> Option<VlcMediaLibraryMovie>;
    fn row_for_library_item(&self, library_item: &VlcMediaLibraryMovie) -> Option<usize>;
}

static NEXT_DATA_SOURCE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
struct DataSourceInner {
    library_model: Option<Weak<Mutex<VlcLibraryModel>>>,
    collection_view: Option<Weak<Mutex<VlcCollectionView>>>,
    table_view: Option<Weak<Mutex<VlcTableView>>>,
    observer_id: Option<u64>,
}

struct DataSourceState {
    id: u64,
    notification_center: Arc<NotificationCenter>,
    inner: Mutex<DataSourceInner>,
}

/// Pure-Rust port of `VLCLibraryMoviesDataSource`.
///
/// Connects to `VLCLibraryModelListOfMoviesReset` notifications, serves movies for both
/// `VlcCollectionView` and `VlcTableView`, and emits
/// `VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification` on reload.
#[derive(Clone)]
pub struct VlcLibraryMoviesDataSource {
    state: Arc<DataSourceState>,
}

impl std::fmt::Debug for VlcLibraryMoviesDataSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcLibraryMoviesDataSource")
            .field("id", &self.state.id)
            .field("current_parent_type", &self.current_parent_type())
            .finish()
    }
}

impl Default for VlcLibraryMoviesDataSource {
    fn default() -> Self {
        Self::new(NotificationCenter::new())
    }
}

impl VlcLibraryMoviesDataSource {
    /// Mirrors `-[VLCLibraryMoviesDataSource init]`, calling `connect` immediately.
    pub fn new(notification_center: Arc<NotificationCenter>) -> Self {
        let id = NEXT_DATA_SOURCE_ID.fetch_add(1, Ordering::Relaxed);
        let ds = Self {
            state: Arc::new(DataSourceState {
                id,
                notification_center,
                inner: Mutex::new(DataSourceInner::default()),
            }),
        };
        ds.connect();
        ds
    }

    /// Unique instance identifier used as the notification sender `object_id`.
    pub fn id(&self) -> u64 {
        self.state.id
    }

    /// Sets or clears the weak `libraryModel` reference.
    pub fn set_library_model(&self, model: Option<&Arc<Mutex<VlcLibraryModel>>>) {
        if let Ok(mut inner) = self.state.inner.lock() {
            inner.library_model = model.map(Arc::downgrade);
        }
    }

    /// Sets or clears the weak `collectionView` reference.
    pub fn set_collection_view(&self, collection_view: Option<&Arc<Mutex<VlcCollectionView>>>) {
        if let Ok(mut inner) = self.state.inner.lock() {
            inner.collection_view = collection_view.map(Arc::downgrade);
        }
    }

    /// Sets or clears the weak `tableView` reference.
    pub fn set_table_view(&self, table_view: Option<&Arc<Mutex<VlcTableView>>>) {
        if let Ok(mut inner) = self.state.inner.lock() {
            inner.table_view = table_view.map(Arc::downgrade);
        }
    }

    fn upgrade_library_model(&self) -> Option<Arc<Mutex<VlcLibraryModel>>> {
        let weak = self
            .state
            .inner
            .lock()
            .ok()
            .and_then(|inner| inner.library_model.clone());
        weak.and_then(|w| w.upgrade())
    }

    fn movie_count(&self) -> usize {
        self.upgrade_library_model()
            .and_then(|model| model.lock().ok().map(|m| m.number_of_movies()))
            .unwrap_or(0)
    }

    fn movie_at_index(&self, index: usize) -> Option<VlcMediaLibraryMovie> {
        let model = self.upgrade_library_model()?;
        let guard = model.lock().ok()?;
        guard.list_of_movies().get(index).cloned()
    }

    fn index_of_movie(&self, library_item: &VlcMediaLibraryMovie) -> Option<usize> {
        let model = self.upgrade_library_model()?;
        let guard = model.lock().ok()?;
        guard
            .list_of_movies()
            .iter()
            .position(|movie| movie == library_item)
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource connect]`.
    pub fn connect(&self) {
        let already_connected = self
            .state
            .inner
            .lock()
            .map(|inner| inner.observer_id.is_some())
            .unwrap_or(false);
        if !already_connected {
            let weak_state = Arc::downgrade(&self.state);
            let observer_id = self.state.notification_center.add_observer(
                VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET,
                None,
                Arc::new(move |notification| {
                    if let Some(state) = weak_state.upgrade() {
                        let ds = Self { state };
                        ds.library_model_movies_list_reset(notification);
                    }
                }),
            );
            if let Ok(mut inner) = self.state.inner.lock() {
                inner.observer_id = Some(observer_id);
            }
        }
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource disconnect]`.
    pub fn disconnect(&self) {
        let observer_id = self
            .state
            .inner
            .lock()
            .ok()
            .and_then(|mut inner| inner.observer_id.take());
        if let Some(id) = observer_id {
            self.state.notification_center.remove_observer(id);
        }
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource libraryModelMoviesListReset:]`.
    pub fn library_model_movies_list_reset(&self, _notification: &Notification) {
        self.reload_data();
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource numberOfSectionsInCollectionView:]`.
    pub fn number_of_sections_in_collection_view(
        &self,
        _collection_view: &VlcCollectionView,
    ) -> usize {
        1
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource collectionView:numberOfItemsInSection:]`.
    pub fn number_of_items_in_section(
        &self,
        _collection_view: &VlcCollectionView,
        _section: usize,
    ) -> usize {
        self.movie_count()
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource collectionView:itemForRepresentedObjectAtIndexPath:]`.
    pub fn item_for_represented_object_at_index_path(
        &self,
        collection_view: &mut VlcCollectionView,
        index_path: IndexPath,
    ) -> VlcResult<VlcLibraryCollectionViewItem> {
        let mut item = collection_view.make_item_with_identifier(
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER,
            index_path,
        );
        let movie = self
            .library_item_at_index_path(index_path, collection_view)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "movie not found at index path ({}, {})",
                    index_path.section, index_path.item
                ))
            })?;
        let represented_item =
            VlcLibraryRepresentedItem::new(movie, self.current_parent_type());
        item.represented_item = Some(represented_item);
        collection_view.store_item(index_path, item.clone());
        Ok(item)
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource collectionView:viewForSupplementaryElementOfKind:atIndexPath:]`.
    pub fn view_for_supplementary_element_of_kind(
        &self,
        collection_view: &mut VlcCollectionView,
        kind: &str,
        index_path: IndexPath,
    ) -> VlcResult<Option<VlcLibraryCollectionViewMediaItemSupplementaryDetailView>> {
        if kind != VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND {
            return Ok(None);
        }

        let mut detail_view = collection_view.make_supplementary_view_of_kind(
            kind,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
            index_path,
        );
        let movie = self
            .library_item_at_index_path(index_path, collection_view)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "movie not found for supplementary view at index path ({}, {})",
                    index_path.section, index_path.item
                ))
            })?;
        let represented_item =
            VlcLibraryRepresentedItem::new(movie, self.current_parent_type());
        detail_view.represented_item = Some(represented_item);
        detail_view.selected_item = collection_view.item_at_index_path(index_path);
        Ok(Some(detail_view))
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource libraryItemAtIndexPath:forCollectionView:]`.
    pub fn library_item_at_index_path(
        &self,
        index_path: IndexPath,
        _collection_view: &VlcCollectionView,
    ) -> Option<VlcMediaLibraryMovie> {
        self.movie_at_index(index_path.item)
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource indexPathForLibraryItem:]`.
    pub fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryMovie,
    ) -> Option<IndexPath> {
        self.index_of_movie(library_item)
            .map(|idx| IndexPath::for_item(idx, 0))
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource representedItemsAtIndexPaths:forCollectionView:]`.
    pub fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<IndexPath>,
        collection_view: &VlcCollectionView,
    ) -> Vec<VlcLibraryRepresentedItem> {
        let mut items = Vec::with_capacity(index_paths.len());
        let parent_type = self.current_parent_type();
        for &index_path in index_paths {
            if let Some(item) = self.library_item_at_index_path(index_path, collection_view) {
                items.push(VlcLibraryRepresentedItem::new(item, parent_type));
            }
        }
        items
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource supplementaryDetailViewKind]`.
    pub fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource reloadData]`.
    pub fn reload_data(&self) {
        let (collection_view, table_view) = match self.state.inner.lock() {
            Ok(inner) => (
                inner.collection_view.as_ref().and_then(Weak::upgrade),
                inner.table_view.as_ref().and_then(Weak::upgrade),
            ),
            Err(_) => (None, None),
        };

        if let Some(cv) = collection_view {
            if let Ok(mut guard) = cv.lock() {
                guard.reload_data();
            }
        }
        if let Some(tv) = table_view {
            if let Ok(mut guard) = tv.lock() {
                guard.reload_data();
            }
        }

        self.state.notification_center.post_notification(
            VLC_LIBRARY_MOVIES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION,
            Some(self.state.id),
            None,
        );
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource numberOfRowsInTableView:]`.
    pub fn number_of_rows_in_table_view(&self, _table_view: &VlcTableView) -> usize {
        self.movie_count()
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource libraryItemAtRow:forTableView:]`.
    pub fn library_item_at_row(
        &self,
        row: usize,
        _table_view: Option<&VlcTableView>,
    ) -> Option<VlcMediaLibraryMovie> {
        self.movie_at_index(row)
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource rowForLibraryItem:]`.
    pub fn row_for_library_item(&self, library_item: &VlcMediaLibraryMovie) -> Option<usize> {
        self.index_of_movie(library_item)
    }

    /// Mirrors `-[VLCLibraryMoviesDataSource currentParentType]`.
    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::VideoLibrary
    }
}

impl VlcLibraryDataSource for VlcLibraryMoviesDataSource {}

impl VlcLibraryConnectableDataSource for VlcLibraryMoviesDataSource {
    fn connect(&self) {
        self.connect();
    }

    fn disconnect(&self) {
        self.disconnect();
    }
}

impl VlcLibraryCollectionViewDataSource for VlcLibraryMoviesDataSource {
    fn number_of_sections_in_collection_view(&self, collection_view: &VlcCollectionView) -> usize {
        self.number_of_sections_in_collection_view(collection_view)
    }

    fn number_of_items_in_section(
        &self,
        collection_view: &VlcCollectionView,
        section: usize,
    ) -> usize {
        self.number_of_items_in_section(collection_view, section)
    }

    fn item_for_represented_object_at_index_path(
        &self,
        collection_view: &mut VlcCollectionView,
        index_path: IndexPath,
    ) -> VlcResult<VlcLibraryCollectionViewItem> {
        self.item_for_represented_object_at_index_path(collection_view, index_path)
    }

    fn view_for_supplementary_element_of_kind(
        &self,
        collection_view: &mut VlcCollectionView,
        kind: &str,
        index_path: IndexPath,
    ) -> VlcResult<Option<VlcLibraryCollectionViewMediaItemSupplementaryDetailView>> {
        self.view_for_supplementary_element_of_kind(collection_view, kind, index_path)
    }

    fn library_item_at_index_path(
        &self,
        index_path: IndexPath,
        collection_view: &VlcCollectionView,
    ) -> Option<VlcMediaLibraryMovie> {
        self.library_item_at_index_path(index_path, collection_view)
    }

    fn index_path_for_library_item(
        &self,
        library_item: &VlcMediaLibraryMovie,
    ) -> Option<IndexPath> {
        self.index_path_for_library_item(library_item)
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &HashSet<IndexPath>,
        collection_view: &VlcCollectionView,
    ) -> Vec<VlcLibraryRepresentedItem> {
        self.represented_items_at_index_paths(index_paths, collection_view)
    }

    fn supplementary_detail_view_kind(&self) -> &'static str {
        self.supplementary_detail_view_kind()
    }

    fn reload_data(&self) {
        self.reload_data();
    }
}

impl VlcLibraryTableViewDataSource for VlcLibraryMoviesDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.current_parent_type()
    }

    fn number_of_rows_in_table_view(&self, table_view: &VlcTableView) -> usize {
        self.number_of_rows_in_table_view(table_view)
    }

    fn library_item_at_row(
        &self,
        row: usize,
        table_view: Option<&VlcTableView>,
    ) -> Option<VlcMediaLibraryMovie> {
        self.library_item_at_row(row, table_view)
    }

    fn row_for_library_item(&self, library_item: &VlcMediaLibraryMovie) -> Option<usize> {
        self.row_for_library_item(library_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_movies() -> Vec<VlcMediaLibraryMovie> {
        vec![
            VlcMediaLibraryMovie::with_duration_sec(101, "Big Buck Bunny", 596),
            VlcMediaLibraryMovie::with_duration_sec(102, "Sintel", 888),
            VlcMediaLibraryMovie::with_duration_sec(103, "Tears of Steel", 734),
        ]
    }

    #[test]
    fn test_connect_disconnect_and_reset_notification() {
        let nc = NotificationCenter::new();
        let ds = VlcLibraryMoviesDataSource::new(Arc::clone(&nc));
        assert_eq!(nc.observer_count(), 1);

        let cv = Arc::new(Mutex::new(VlcCollectionView::new()));
        let tv = Arc::new(Mutex::new(VlcTableView::new()));
        ds.set_collection_view(Some(&cv));
        ds.set_table_view(Some(&tv));

        // Posting VLCLibraryModelListOfMoviesReset triggers reload_data on both views
        nc.post_notification(VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET, None, None);
        assert_eq!(cv.lock().unwrap().reload_count, 1);
        assert_eq!(tv.lock().unwrap().reload_count, 1);

        let posted = nc.posted_notifications();
        let changed_count = posted
            .iter()
            .filter(|n| {
                n.name == VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification
                    && n.object_id == Some(ds.id())
            })
            .count();
        assert_eq!(changed_count, 2);

        // Disconnecting removes observer so subsequent resets do not trigger reloads
        ds.disconnect();
        assert_eq!(nc.observer_count(), 0);
        nc.post_notification(VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET, None, None);
        assert_eq!(cv.lock().unwrap().reload_count, 1);
        assert_eq!(tv.lock().unwrap().reload_count, 1);
    }

    #[test]
    fn test_collection_view_items_and_supplementary_detail_view() {
        let nc = NotificationCenter::new();
        let ds = VlcLibraryMoviesDataSource::new(nc);
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(sample_movies())));
        ds.set_library_model(Some(&model));

        let mut cv = VlcCollectionView::new();
        assert_eq!(ds.number_of_sections_in_collection_view(&cv), 1);
        assert_eq!(ds.number_of_items_in_section(&cv, 0), 3);
        assert_eq!(
            ds.supplementary_detail_view_kind(),
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );

        let idx = IndexPath::for_item(1, 0);
        let item = ds
            .item_for_represented_object_at_index_path(&mut cv, idx)
            .expect("item should exist");
        assert_eq!(item.identifier, VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER);
        let rep = item.represented_item.as_ref().expect("represented item");
        assert_eq!(rep.item.title, "Sintel");
        assert_eq!(rep.parent_type, VlcMediaLibraryParentGroupType::VideoLibrary);

        let detail = ds
            .view_for_supplementary_element_of_kind(
                &mut cv,
                VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND,
                idx,
            )
            .expect("valid kind should not error")
            .expect("detail view should be created");
        assert_eq!(
            detail.identifier,
            VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
        );
        assert_eq!(
            detail.represented_item.as_ref().map(|r| r.item.library_id),
            Some(102)
        );
        assert_eq!(detail.selected_item, Some(item));

        // Unknown supplementary kind returns Ok(None)
        let unknown = ds
            .view_for_supplementary_element_of_kind(&mut cv, "UnknownSupplementaryKind", idx)
            .expect("unknown kind returns Ok(None)");
        assert!(unknown.is_none());
    }

    #[test]
    fn test_index_path_and_represented_items_lookup() {
        let nc = NotificationCenter::new();
        let ds = VlcLibraryMoviesDataSource::new(nc);
        let movies = sample_movies();
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(movies.clone())));
        ds.set_library_model(Some(&model));

        let cv = VlcCollectionView::new();
        assert_eq!(
            ds.index_path_for_library_item(&movies[2]),
            Some(IndexPath::for_item(2, 0))
        );

        let missing = VlcMediaLibraryMovie::new(999, "Not In Model");
        assert_eq!(ds.index_path_for_library_item(&missing), None);

        let mut paths = HashSet::new();
        paths.insert(IndexPath::for_item(0, 0));
        paths.insert(IndexPath::for_item(2, 0));
        paths.insert(IndexPath::for_item(99, 0)); // out-of-bounds ignored
        let represented = ds.represented_items_at_index_paths(&paths, &cv);
        assert_eq!(represented.len(), 2);
        assert!(represented
            .iter()
            .all(|r| r.parent_type == VlcMediaLibraryParentGroupType::VideoLibrary));
    }

    #[test]
    fn test_table_view_and_missing_model_edge_cases() {
        let nc = NotificationCenter::new();
        let ds = VlcLibraryMoviesDataSource::new(nc);
        let tv = VlcTableView::new();
        let mut cv = VlcCollectionView::new();

        // No library model attached
        assert_eq!(ds.number_of_rows_in_table_view(&tv), 0);
        assert_eq!(ds.library_item_at_row(0, Some(&tv)), None);
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::VideoLibrary);

        let movies = sample_movies();
        let model = Arc::new(Mutex::new(VlcLibraryModel::new(movies.clone())));
        ds.set_library_model(Some(&model));

        assert_eq!(ds.number_of_rows_in_table_view(&tv), 3);
        assert_eq!(
            ds.library_item_at_row(0, None).map(|m| m.library_id),
            Some(101)
        );
        assert_eq!(ds.library_item_at_row(10, Some(&tv)), None);
        assert_eq!(ds.row_for_library_item(&movies[1]), Some(1));

        // Out-of-bounds index path returns VlcError::NotFound
        let err = ds
            .item_for_represented_object_at_index_path(&mut cv, IndexPath::for_item(42, 0))
            .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
