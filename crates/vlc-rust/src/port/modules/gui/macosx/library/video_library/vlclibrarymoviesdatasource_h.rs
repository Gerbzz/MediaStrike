//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/video-library/VLCLibraryMoviesDataSource.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - Upstream license: GPL-2.0-or-later (MediaStrike crate: LGPL-2.1-or-later)
//!
//! Declares the pure-Rust interface contract for `VLCLibraryMoviesDataSource`,
//! its weak associations (`libraryModel`, `collectionView`, `tableView`), and
//! conformance to `VLCLibraryConnectableDataSource`,
//! `VLCLibraryCollectionViewDataSource`, and `VLCLibraryTableViewDataSource`.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Notification name posted when the displayed movies collection changes.
pub const VLC_LIBRARY_MOVIES_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryMoviesDataSourceDisplayedCollectionChangedNotification";

/// Default supplementary detail view kind identifier for media item collection views.
pub const VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Pure-Rust representation of an AppKit `NSIndexPath` (`section`, `item`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NSIndexPath {
    pub section: usize,
    pub item: usize,
}

impl NSIndexPath {
    /// Creates an index path for `item` within `section`.
    pub const fn for_item_in_section(item: usize, section: usize) -> Self {
        Self { section, item }
    }
}

/// Parent group classification mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VLCMediaLibraryParentGroupType {
    #[default]
    Unknown,
    VideoLibrary,
    AudioLibrary,
    Artist,
    Album,
    Genre,
    Playlist,
}

/// Aspect ratio hint mirroring `VLCLibraryCollectionViewItemAspectRatio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VLCLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultAspectRatio,
    VideoAspectRatio,
}

/// Pure-Rust contract mirroring `VLCMediaLibraryItemProtocol`.
pub trait VLCMediaLibraryItemProtocol: Send + Sync {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn duration(&self) -> VlcTick;
    fn metadata(&self) -> &VlcMeta;
}

/// Concrete movie media library item descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryMovieItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VLCLibraryMovieItem {
    /// Creates a new movie item with title and microsecond `VlcTick` duration.
    pub fn new(library_id: i64, title: impl Into<String>, duration: VlcTick) -> Self {
        let title = title.into();
        let mut meta = VlcMeta::new();
        meta.set("title", title.clone());
        Self {
            library_id,
            title,
            duration,
            meta,
        }
    }
}

impl Default for VLCLibraryMovieItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VLCMediaLibraryItemProtocol for VLCLibraryMovieItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }

    fn metadata(&self) -> &VlcMeta {
        &self.meta
    }
}

/// Represented library item pairing an item with its parent group type,
/// mirroring `VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryRepresentedItem {
    pub item: VLCLibraryMovieItem,
    pub parent_type: VLCMediaLibraryParentGroupType,
}

impl VLCLibraryRepresentedItem {
    /// Creates a new represented item for `item` under `parent_type`.
    pub fn new(item: VLCLibraryMovieItem, parent_type: VLCMediaLibraryParentGroupType) -> Self {
        Self { item, parent_type }
    }
}

/// Backing library model interface (`@class VLCLibraryModel` forward declaration).
#[derive(Debug, Default)]
pub struct VLCLibraryModel {
    movies: Mutex<Vec<VLCLibraryMovieItem>>,
}

impl VLCLibraryModel {
    /// Creates an empty library model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a library model pre-populated with `movies`.
    pub fn with_movies(movies: Vec<VLCLibraryMovieItem>) -> Self {
        Self {
            movies: Mutex::new(movies),
        }
    }

    /// Replaces the stored list of movies.
    pub fn set_movies(&self, movies: Vec<VLCLibraryMovieItem>) {
        let mut guard = self.movies.lock().unwrap_or_else(|e| e.into_inner());
        *guard = movies;
    }

    /// Returns the number of movies currently in the model.
    pub fn number_of_movies(&self) -> usize {
        let guard = self.movies.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    /// Returns a snapshot of the list of movies.
    pub fn list_of_movies(&self) -> Vec<VLCLibraryMovieItem> {
        let guard = self.movies.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }

    /// Returns the movie at `index`, or `VlcError::NotFound` if out of bounds.
    pub fn movie_at(&self, index: usize) -> VlcResult<VLCLibraryMovieItem> {
        let guard = self.movies.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .get(index)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("movie index {index} out of bounds")))
    }

    /// Returns the index of the movie with `library_id`, if present.
    pub fn index_of_movie_id(&self, library_id: i64) -> Option<usize> {
        let guard = self.movies.lock().unwrap_or_else(|e| e.into_inner());
        guard.iter().position(|m| m.library_id == library_id)
    }
}

/// Pure-Rust stand-in for AppKit's `NSCollectionView` reload target.
#[derive(Debug, Default)]
pub struct NSCollectionView {
    reload_count: Mutex<usize>,
}

impl NSCollectionView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reload_data(&self) {
        let mut guard = self.reload_count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_add(1);
    }

    pub fn reload_count(&self) -> usize {
        *self.reload_count.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Pure-Rust stand-in for AppKit's `NSTableView` reload target.
#[derive(Debug, Default)]
pub struct NSTableView {
    reload_count: Mutex<usize>,
}

impl NSTableView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reload_data(&self) {
        let mut guard = self.reload_count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_add(1);
    }

    pub fn reload_count(&self) -> usize {
        *self.reload_count.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Base data source protocol mirroring `VLCLibraryDataSource`.
pub trait VLCLibraryDataSource {
    fn connect(&mut self) {}
    fn disconnect(&mut self) {}
}

/// Connectable data source protocol mirroring `VLCLibraryConnectableDataSource`.
pub trait VLCLibraryConnectableDataSource: VLCLibraryDataSource {
    fn connect_data_source(&mut self);
    fn disconnect_data_source(&mut self);
}

/// Collection view data source protocol mirroring `VLCLibraryCollectionViewDataSource`.
pub trait VLCLibraryCollectionViewDataSource: VLCLibraryDataSource {
    fn supplementary_detail_view_kind(&self) -> &'static str;
    fn number_of_sections(&self) -> usize {
        1
    }
    fn number_of_items_in_section(&self, section: usize) -> VlcResult<usize>;
    fn library_item_at_index_path(&self, index_path: NSIndexPath)
        -> VlcResult<VLCLibraryMovieItem>;
    fn index_path_for_library_id(&self, library_id: i64) -> Option<NSIndexPath>;
    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<NSIndexPath>,
    ) -> VlcResult<Vec<VLCLibraryRepresentedItem>>;
    fn reload_data(&mut self);

    fn aspect_ratio_for_section(&self, _section: usize) -> VLCLibraryCollectionViewItemAspectRatio {
        VLCLibraryCollectionViewItemAspectRatio::DefaultAspectRatio
    }
}

/// Table view data source protocol mirroring `VLCLibraryTableViewDataSource`.
pub trait VLCLibraryTableViewDataSource: VLCLibraryDataSource {
    fn current_parent_type(&self) -> VLCMediaLibraryParentGroupType;
    fn number_of_rows(&self) -> VlcResult<usize>;
    fn row_for_library_id(&self, library_id: i64) -> Option<usize>;
    fn library_item_at_row(&self, row: usize) -> VlcResult<VLCLibraryMovieItem>;
    fn represented_item_at_row(&self, row: usize) -> VlcResult<VLCLibraryRepresentedItem>;
}

/// Pure-Rust port of `@interface VLCLibraryMoviesDataSource`.
///
/// Holds weak references to `libraryModel`, `collectionView`, and `tableView`
/// (`@property (readwrite, weak)` in upstream `VLCLibraryMoviesDataSource.h`).
#[derive(Debug, Clone, Default)]
pub struct VLCLibraryMoviesDataSource {
    library_model: Option<Weak<VLCLibraryModel>>,
    collection_view: Option<Weak<NSCollectionView>>,
    table_view: Option<Weak<NSTableView>>,
    connected: bool,
    reload_notifications_posted: usize,
}

impl VLCLibraryMoviesDataSource {
    /// Creates a new disconnected `VLCLibraryMoviesDataSource`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a strong reference to `libraryModel` if set and still alive.
    pub fn library_model(&self) -> Option<Arc<VLCLibraryModel>> {
        self.library_model.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the weak `libraryModel` property.
    pub fn set_library_model(&mut self, model: Option<&Arc<VLCLibraryModel>>) {
        self.library_model = model.map(Arc::downgrade);
    }

    /// Returns a strong reference to `collectionView` if set and still alive.
    pub fn collection_view(&self) -> Option<Arc<NSCollectionView>> {
        self.collection_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the weak `collectionView` property.
    pub fn set_collection_view(&mut self, view: Option<&Arc<NSCollectionView>>) {
        self.collection_view = view.map(Arc::downgrade);
    }

    /// Returns a strong reference to `tableView` if set and still alive.
    pub fn table_view(&self) -> Option<Arc<NSTableView>> {
        self.table_view.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the weak `tableView` property.
    pub fn set_table_view(&mut self, view: Option<&Arc<NSTableView>>) {
        self.table_view = view.map(Arc::downgrade);
    }

    /// Returns whether this data source is currently connected to model notifications.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns how many times `DisplayedCollectionChangedNotification` has been posted.
    pub fn reload_notifications_posted(&self) -> usize {
        self.reload_notifications_posted
    }

    fn require_model(&self) -> VlcResult<Arc<VLCLibraryModel>> {
        self.library_model().ok_or(VlcError::NoObj)
    }
}

impl VLCLibraryDataSource for VLCLibraryMoviesDataSource {
    fn connect(&mut self) {
        self.connected = true;
        self.reload_data();
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }
}

impl VLCLibraryConnectableDataSource for VLCLibraryMoviesDataSource {
    fn connect_data_source(&mut self) {
        self.connect();
    }

    fn disconnect_data_source(&mut self) {
        self.disconnect();
    }
}

impl VLCLibraryCollectionViewDataSource for VLCLibraryMoviesDataSource {
    fn supplementary_detail_view_kind(&self) -> &'static str {
        VLC_LIBRARY_COLLECTION_VIEW_MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND
    }

    fn number_of_items_in_section(&self, section: usize) -> VlcResult<usize> {
        if section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid collection view section {section}; expected 0"
            )));
        }
        Ok(self.require_model()?.number_of_movies())
    }

    fn library_item_at_index_path(
        &self,
        index_path: NSIndexPath,
    ) -> VlcResult<VLCLibraryMovieItem> {
        if index_path.section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid collection view section {}; expected 0",
                index_path.section
            )));
        }
        self.require_model()?.movie_at(index_path.item)
    }

    fn index_path_for_library_id(&self, library_id: i64) -> Option<NSIndexPath> {
        let model = self.library_model()?;
        model
            .index_of_movie_id(library_id)
            .map(|idx| NSIndexPath::for_item_in_section(idx, 0))
    }

    fn represented_items_at_index_paths(
        &self,
        index_paths: &BTreeSet<NSIndexPath>,
    ) -> VlcResult<Vec<VLCLibraryRepresentedItem>> {
        let model = self.require_model()?;
        let parent_type = self.current_parent_type();
        let mut items = Vec::with_capacity(index_paths.len());
        for &index_path in index_paths {
            if index_path.section != 0 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid collection view section {}; expected 0",
                    index_path.section
                )));
            }
            let item = model.movie_at(index_path.item)?;
            items.push(VLCLibraryRepresentedItem::new(item, parent_type));
        }
        Ok(items)
    }

    fn reload_data(&mut self) {
        if let Some(collection_view) = self.collection_view() {
            collection_view.reload_data();
        }
        if let Some(table_view) = self.table_view() {
            table_view.reload_data();
        }
        self.reload_notifications_posted = self.reload_notifications_posted.saturating_add(1);
    }

    fn aspect_ratio_for_section(&self, _section: usize) -> VLCLibraryCollectionViewItemAspectRatio {
        VLCLibraryCollectionViewItemAspectRatio::VideoAspectRatio
    }
}

impl VLCLibraryTableViewDataSource for VLCLibraryMoviesDataSource {
    fn current_parent_type(&self) -> VLCMediaLibraryParentGroupType {
        VLCMediaLibraryParentGroupType::VideoLibrary
    }

    fn number_of_rows(&self) -> VlcResult<usize> {
        Ok(self.require_model()?.number_of_movies())
    }

    fn row_for_library_id(&self, library_id: i64) -> Option<usize> {
        self.library_model()?.index_of_movie_id(library_id)
    }

    fn library_item_at_row(&self, row: usize) -> VlcResult<VLCLibraryMovieItem> {
        self.require_model()?.movie_at(row)
    }

    fn represented_item_at_row(&self, row: usize) -> VlcResult<VLCLibraryRepresentedItem> {
        let item = self.library_item_at_row(row)?;
        Ok(VLCLibraryRepresentedItem::new(
            item,
            self.current_parent_type(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weak_properties_release_when_owners_drop() {
        let mut ds = VLCLibraryMoviesDataSource::new();
        let model = Arc::new(VLCLibraryModel::new());
        let cv = Arc::new(NSCollectionView::new());
        let tv = Arc::new(NSTableView::new());

        ds.set_library_model(Some(&model));
        ds.set_collection_view(Some(&cv));
        ds.set_table_view(Some(&tv));

        assert!(ds.library_model().is_some());
        assert!(ds.collection_view().is_some());
        assert!(ds.table_view().is_some());

        drop(model);
        drop(cv);
        drop(tv);

        assert!(ds.library_model().is_none());
        assert!(ds.collection_view().is_none());
        assert!(ds.table_view().is_none());
        assert_eq!(ds.number_of_rows(), Err(VlcError::NoObj));
    }

    #[test]
    fn connect_disconnect_and_reload_notify_attached_views() {
        let mut ds = VLCLibraryMoviesDataSource::new();
        let cv = Arc::new(NSCollectionView::new());
        let tv = Arc::new(NSTableView::new());
        ds.set_collection_view(Some(&cv));
        ds.set_table_view(Some(&tv));

        assert!(!ds.is_connected());
        ds.connect_data_source();
        assert!(ds.is_connected());
        assert_eq!(cv.reload_count(), 1);
        assert_eq!(tv.reload_count(), 1);
        assert_eq!(ds.reload_notifications_posted(), 1);

        ds.disconnect_data_source();
        assert!(!ds.is_connected());
    }

    #[test]
    fn collection_and_table_data_source_queries_movies() {
        let m1 = VLCLibraryMovieItem::new(101, "Big Buck Bunny", vlc_tick_from_sec(596));
        let m2 = VLCLibraryMovieItem::new(202, "Sintel", vlc_tick_from_sec(888));
        let model = Arc::new(VLCLibraryModel::with_movies(vec![m1.clone(), m2.clone()]));

        let mut ds = VLCLibraryMoviesDataSource::new();
        ds.set_library_model(Some(&model));

        assert_eq!(ds.current_parent_type(), VLCMediaLibraryParentGroupType::VideoLibrary);
        assert_eq!(ds.number_of_sections(), 1);
        assert_eq!(ds.number_of_items_in_section(0), Ok(2));
        assert_eq!(ds.number_of_rows(), Ok(2));
        assert_eq!(
            ds.index_path_for_library_id(202),
            Some(NSIndexPath::for_item_in_section(1, 0))
        );
        assert_eq!(ds.row_for_library_id(101), Some(0));
        assert_eq!(ds.row_for_library_id(999), None);

        let mut paths = BTreeSet::new();
        paths.insert(NSIndexPath::for_item_in_section(0, 0));
        paths.insert(NSIndexPath::for_item_in_section(1, 0));
        let represented = ds.represented_items_at_index_paths(&paths).unwrap();
        assert_eq!(represented.len(), 2);
        assert_eq!(represented[0], VLCLibraryRepresentedItem::new(m1, VLCMediaLibraryParentGroupType::VideoLibrary));
        assert_eq!(represented[1], VLCLibraryRepresentedItem::new(m2, VLCMediaLibraryParentGroupType::VideoLibrary));
    }

    #[test]
    fn out_of_bounds_and_invalid_section_return_vlc_errors() {
        let model = Arc::new(VLCLibraryModel::new());
        let mut ds = VLCLibraryMoviesDataSource::new();
        ds.set_library_model(Some(&model));

        assert!(matches!(
            ds.number_of_items_in_section(1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ds.library_item_at_index_path(NSIndexPath::for_item_in_section(0, 0)),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(ds.library_item_at_row(0), Err(VlcError::NotFound(_))));
    }
}
