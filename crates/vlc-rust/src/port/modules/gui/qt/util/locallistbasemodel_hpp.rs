//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/locallistbasemodel.hpp`.
//!
//! Preserves upstream VLC provenance (GPL-2.0-or-later / LGPL-2.1-or-later;
//! upstream header copyright (C) 2024 VLC authors and VideoLAN).
//!
//! `LocalListBaseModelPrivate` ensures that the list cache is not created before
//! model data is available. Models with static or synchronous data must still
//! increment their revision to a non-zero value so that `cachable()` becomes
//! `true`.

#![allow(dead_code)]

use std::cmp::Ordering;
use std::sync::Arc;

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel count returned before cache count initialization completes
/// (mirrors `ListCache<T>::COUNT_UNINITIALIZED`).
pub const COUNT_UNINITIALIZED: isize = -1;

/// Default chunk size used by `BaseModelPrivate` (`m_chunkSize = 100`).
pub const DEFAULT_CHUNK_SIZE: u32 = 100;

/// Sort direction corresponding to `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Strict-weak-ordering item comparator mirroring
/// `LocalListCacheLoader<T>::ItemCompare` (`std::function<bool(const T&, const T&)>`).
pub type ItemCompare<T> = Arc<dyn Fn(&T, &T) -> bool + Send + Sync>;

/// Helper to construct an [`ItemCompare<T>`] from any strict-weak-ordering closure.
pub fn item_compare<T, F>(cmp: F) -> ItemCompare<T>
where
    F: Fn(&T, &T) -> bool + Send + Sync + 'static,
{
    Arc::new(cmp)
}

/// Data source interface mirroring `LocalListCacheLoader<T>::ModelSource`.
pub trait ModelSource<T> {
    /// Returns the current model revision. Must be incremented whenever the
    /// underlying model data changes.
    fn get_model_revision(&self) -> usize;

    /// Returns the items matching `pattern`.
    fn get_model_data(&self, pattern: &str) -> Vec<T>;

    /// Returns `true` if the source is shutting down / being destroyed.
    fn is_dying(&self) -> bool {
        false
    }
}

/// Delegate interface implemented by concrete `LocalListBaseModelPrivate`
/// subclasses (supplying the pure virtual `getSortFunction` and `getModelData`
/// methods).
pub trait LocalListBaseModelDelegate<T> {
    /// Pure virtual `LocalListBaseModelPrivate<T>::getSortFunction() const`.
    fn get_sort_function(&self) -> ItemCompare<T>;

    /// Pure virtual `LocalListCacheLoader<T>::ModelSource::getModelData(const QString&) const`.
    fn get_model_data(&self, pattern: &str) -> Vec<T>;

    /// Optional `BaseModelPrivate::initializeModel()` hook.
    fn initialize_model(&mut self) -> bool {
        true
    }
}

/// Abstract list cache loader interface mirroring `ListCacheLoader<T>`.
pub trait ListCacheLoader<T> {
    fn cancel_task(&mut self, task_id: usize);
    fn count(&mut self) -> Option<usize>;
    fn load(&mut self, offset: usize, limit: usize) -> Option<Vec<T>>;
    fn count_and_load(&mut self, offset: usize, limit: usize) -> Option<(usize, Vec<T>)>;
}

/// In-memory sorting and filtering cache loader mirroring
/// `LocalListCacheLoader<T>`.
pub struct LocalListCacheLoader<'a, T> {
    source: &'a dyn ModelSource<T>,
    compare: ItemCompare<T>,
    pattern: String,
    items: Vec<T>,
    revision: usize,
    task_counter: usize,
    cancelled_tasks: Vec<usize>,
}

impl<'a, T: Clone> LocalListCacheLoader<'a, T> {
    /// Creates a new `LocalListCacheLoader` bound to `source`, `pattern`, and
    /// `compare`.
    pub fn new(
        source: &'a dyn ModelSource<T>,
        pattern: impl Into<String>,
        compare: ItemCompare<T>,
    ) -> Self {
        Self {
            source,
            compare,
            pattern: pattern.into(),
            items: Vec::new(),
            revision: 0,
            task_counter: 0,
            cancelled_tasks: Vec::new(),
        }
    }

    /// Returns the search pattern configured for this loader.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Returns the last loaded model revision.
    pub fn revision(&self) -> usize {
        self.revision
    }

    /// Returns the currently cached and sorted items.
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Synchronizes `items` from `source` when `source.get_model_revision()`
    /// differs from the loader's cached `revision`.
    ///
    /// Returns `false` if `source.is_dying()` is `true`.
    pub fn update_data(&mut self) -> bool {
        if self.source.is_dying() {
            return false;
        }

        let source_revision = self.source.get_model_revision();
        if self.revision == source_revision {
            return true;
        }

        let mut data = self.source.get_model_data(&self.pattern);
        let cmp = &self.compare;
        data.sort_by(|a, b| {
            if cmp(a, b) {
                Ordering::Less
            } else if cmp(b, a) {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });

        self.items = data;
        self.revision = source_revision;
        true
    }

    fn slice_range(&self, offset: usize, limit: usize) -> Vec<T> {
        if offset >= self.items.len() {
            return Vec::new();
        }
        if limit == 0 || offset.saturating_add(limit) > self.items.len() {
            self.items[offset..].to_vec()
        } else {
            self.items[offset..offset + limit].to_vec()
        }
    }

    /// Records a task id and returns it (mirrors `runTaskAsync` bookkeeping).
    pub fn next_task_id(&mut self) -> usize {
        self.task_counter = self.task_counter.saturating_add(1);
        self.task_counter
    }

    /// Returns `true` if `task_id` was cancelled via `cancel_task`.
    pub fn is_task_cancelled(&self, task_id: usize) -> bool {
        self.cancelled_tasks.contains(&task_id)
    }
}

impl<'a, T: Clone> ListCacheLoader<T> for LocalListCacheLoader<'a, T> {
    fn cancel_task(&mut self, task_id: usize) {
        if !self.cancelled_tasks.contains(&task_id) {
            self.cancelled_tasks.push(task_id);
        }
    }

    fn count(&mut self) -> Option<usize> {
        if !self.update_data() {
            return None;
        }
        Some(self.items.len())
    }

    fn load(&mut self, offset: usize, limit: usize) -> Option<Vec<T>> {
        if !self.update_data() {
            return None;
        }
        Some(self.slice_range(offset, limit))
    }

    fn count_and_load(&mut self, offset: usize, limit: usize) -> Option<(usize, Vec<T>)> {
        if !self.update_data() {
            return None;
        }
        Some((self.items.len(), self.slice_range(offset, limit)))
    }
}

/// Snapshot of the `ListCache<T>` state owned by `BaseModelPrivateT<T>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListCacheState<T> {
    pub items: Vec<T>,
    pub query_count: isize,
    pub maximum_count: isize,
    pub limit: u32,
    pub offset: u32,
    pub chunk_size: u32,
    pub revision: usize,
}

impl<T> ListCacheState<T> {
    fn new_uninitialized(limit: u32, offset: u32, chunk_size: u32) -> Self {
        Self {
            items: Vec::new(),
            query_count: COUNT_UNINITIALIZED,
            maximum_count: COUNT_UNINITIALIZED,
            limit,
            offset,
            chunk_size,
            revision: 0,
        }
    }
}

/// Polymorphic base-model private interface mirroring `BaseModelPrivate` /
/// `BaseModelPrivateT<T>`.
pub trait BaseModelPrivate {
    fn validate_cache(&mut self) -> bool;
    fn reset_cache(&mut self);
    fn invalidate_cache(&mut self);
    fn update_cache(&mut self);
    fn loading(&self) -> bool;
    fn cachable(&self) -> bool;
    fn get_loaded_count(&self) -> u32;
    fn get_count(&self) -> u32;
    fn get_maximum_count(&self) -> u32;
    fn initialize_model(&mut self) -> bool;
}

/// Pure-Rust port of `LocalListBaseModelPrivate<T>`.
///
/// Combines `BaseModelPrivateT<T>` cache management with
/// `LocalListCacheLoader<T>::ModelSource` revision tracking so that cache
/// creation is deferred until data is ready (`m_revision > 0`) and `loading()`
/// remains `true` until both `m_loading == false` and the cache count is
/// initialized.
pub struct LocalListBaseModelPrivate<T, D> {
    delegate: D,
    search_pattern: String,
    sort_order: SortOrder,
    sort_criteria: String,
    limit: u32,
    offset: u32,
    chunk_size: u32,
    qml_initializing: bool,
    cache: Option<ListCacheState<T>>,
    revision: usize,
    loading: bool,
    dying: bool,
}

impl<T, D> LocalListBaseModelPrivate<T, D>
where
    T: Clone,
    D: LocalListBaseModelDelegate<T>,
{
    /// Constructs a new `LocalListBaseModelPrivate` with `m_revision = 0` and
    /// `m_loading = true`, matching the upstream C++ default member initializers.
    pub fn new(delegate: D) -> Self {
        Self {
            delegate,
            search_pattern: String::new(),
            sort_order: SortOrder::AscendingOrder,
            sort_criteria: String::new(),
            limit: 0,
            offset: 0,
            chunk_size: DEFAULT_CHUNK_SIZE,
            qml_initializing: false,
            cache: None,
            revision: 0,
            loading: true,
            dying: false,
        }
    }

    /// Returns a reference to the underlying model delegate.
    pub fn delegate(&self) -> &D {
        &self.delegate
    }

    /// Returns a mutable reference to the underlying model delegate.
    pub fn delegate_mut(&mut self) -> &mut D {
        &mut self.delegate
    }

    /// Returns the current search pattern (`m_searchPattern`).
    pub fn search_pattern(&self) -> &str {
        &self.search_pattern
    }

    /// Updates `m_searchPattern`.
    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        self.search_pattern = pattern.into();
    }

    /// Returns `m_sortOrder`.
    pub fn sort_order(&self) -> SortOrder {
        self.sort_order
    }

    /// Sets `m_sortOrder`.
    pub fn set_sort_order(&mut self, order: SortOrder) {
        self.sort_order = order;
    }

    /// Returns `m_sortCriteria`.
    pub fn sort_criteria(&self) -> &str {
        &self.sort_criteria
    }

    /// Sets `m_sortCriteria`.
    pub fn set_sort_criteria(&mut self, criteria: impl Into<String>) {
        self.sort_criteria = criteria.into();
    }

    /// Returns `m_limit`.
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// Sets `m_limit`.
    pub fn set_limit(&mut self, limit: u32) {
        self.limit = limit;
    }

    /// Returns `m_offset`.
    pub fn offset(&self) -> u32 {
        self.offset
    }

    /// Sets `m_offset`.
    pub fn set_offset(&mut self, offset: u32) {
        self.offset = offset;
    }

    /// Returns `m_chunkSize`.
    pub fn chunk_size(&self) -> u32 {
        self.chunk_size
    }

    /// Sets `m_chunkSize`.
    pub fn set_chunk_size(&mut self, chunk_size: u32) {
        self.chunk_size = chunk_size;
    }

    /// Returns whether QML parser initialization is still in progress
    /// (`m_qmlInitializing`).
    pub fn is_qml_initializing(&self) -> bool {
        self.qml_initializing
    }

    /// Sets `m_qmlInitializing` (`classBegin` sets `true`, `componentComplete`
    /// sets `false`).
    pub fn set_qml_initializing(&mut self, qml_initializing: bool) {
        self.qml_initializing = qml_initializing;
    }

    /// Returns `m_revision`.
    pub fn revision(&self) -> usize {
        self.revision
    }

    /// Sets `m_revision` explicitly.
    pub fn set_revision(&mut self, revision: usize) {
        self.revision = revision;
    }

    /// Increments `m_revision` (saturating at `usize::MAX`) and returns the
    /// new revision value.
    pub fn increment_revision(&mut self) -> usize {
        self.revision = self.revision.saturating_add(1);
        self.revision
    }

    /// Returns the raw `m_loading` flag (without combining with
    /// `BaseModelPrivateT<T>::loading()`).
    pub fn loading_flag(&self) -> bool {
        self.loading
    }

    /// Sets `m_loading`.
    pub fn set_loading(&mut self, loading: bool) {
        self.loading = loading;
    }

    /// Marks the model source as dying (`~ModelSource()`).
    pub fn mark_dying(&mut self) {
        self.dying = true;
    }

    /// Returns `true` if a cache instance currently exists.
    pub fn has_cache(&self) -> bool {
        self.cache.is_some()
    }

    /// Returns a reference to the item at `signed_idx`, mirroring
    /// `BaseModelPrivateT<T>::item(int signedidx) const`.
    pub fn item(&self, signed_idx: isize) -> Option<&T> {
        let cache = self.cache.as_ref()?;
        if cache.query_count <= 0 || signed_idx < 0 || signed_idx >= cache.query_count {
            return None;
        }
        cache.items.get(signed_idx as usize)
    }

    /// Returns the base-class loading state (`BaseModelPrivateT<T>::loading()`):
    /// `!m_cache || (m_cache->queryCount() == COUNT_UNINITIALIZED)`.
    pub fn base_loading(&self) -> bool {
        match &self.cache {
            None => true,
            Some(cache) => cache.query_count == COUNT_UNINITIALIZED,
        }
    }

    /// Returns the base-class cachable state (`BaseModelPrivate::cachable()`):
    /// `!m_qmlInitializing`.
    pub fn base_cachable(&self) -> bool {
        !self.qml_initializing
    }

    /// Pure virtual `getSortFunction() const` forwarded to the delegate.
    pub fn get_sort_function(&self) -> ItemCompare<T> {
        self.delegate.get_sort_function()
    }

    /// Reimplementation of `BaseModelPrivateT<T>::loading() const`:
    /// `(m_loading) || BaseModelPrivateT<T>::loading()`.
    pub fn loading(&self) -> bool {
        self.loading || self.base_loading()
    }

    /// Reimplementation of `BaseModelPrivateT<T>::cachable() const`:
    /// `(m_revision > 0) && BaseModelPrivateT<T>::cachable()`.
    pub fn cachable(&self) -> bool {
        (self.revision > 0) && self.base_cachable()
    }

    /// Reimplementation of `BaseModelPrivateT<T>::createLoader() const`:
    /// constructs a `LocalListCacheLoader<T>` bound to `self`,
    /// `self.search_pattern`, and `self.get_sort_function()`.
    pub fn create_loader(&self) -> LocalListCacheLoader<'_, T> {
        LocalListCacheLoader::new(
            self,
            self.search_pattern.clone(),
            self.get_sort_function(),
        )
    }

    /// Populates or refreshes the internal `ListCacheState` using
    /// `create_loader()`.
    fn load_into_cache(&mut self) {
        let limit = self.limit;
        let offset = self.offset;
        let loaded = {
            let mut loader = self.create_loader();
            loader.count_and_load(offset as usize, limit as usize)
        };
        if let (Some(cache), Some((max_count, items))) = (&mut self.cache, loaded) {
            cache.maximum_count = max_count as isize;
            cache.query_count = items.len() as isize;
            cache.items = items;
            cache.revision = self.revision;
        }
    }
}

impl<T, D> ModelSource<T> for LocalListBaseModelPrivate<T, D>
where
    T: Clone,
    D: LocalListBaseModelDelegate<T>,
{
    fn get_model_revision(&self) -> usize {
        self.revision
    }

    fn get_model_data(&self, pattern: &str) -> Vec<T> {
        self.delegate.get_model_data(pattern)
    }

    fn is_dying(&self) -> bool {
        self.dying
    }
}

impl<T, D> BaseModelPrivate for LocalListBaseModelPrivate<T, D>
where
    T: Clone,
    D: LocalListBaseModelDelegate<T>,
{
    fn validate_cache(&mut self) -> bool {
        if self.cache.is_some() {
            return false;
        }
        if !self.cachable() {
            return false;
        }
        self.cache = Some(ListCacheState::new_uninitialized(
            self.limit,
            self.offset,
            self.chunk_size,
        ));
        self.load_into_cache();
        true
    }

    fn reset_cache(&mut self) {
        self.cache = None;
        self.validate_cache();
    }

    fn invalidate_cache(&mut self) {
        if self.cache.is_some() {
            self.load_into_cache();
        } else {
            self.validate_cache();
        }
    }

    fn update_cache(&mut self) {
        if let Some(cache) = &mut self.cache {
            cache.limit = self.limit;
            cache.offset = self.offset;
        }
        if self.cache.is_some() {
            self.load_into_cache();
        }
    }

    fn loading(&self) -> bool {
        LocalListBaseModelPrivate::loading(self)
    }

    fn cachable(&self) -> bool {
        LocalListBaseModelPrivate::cachable(self)
    }

    fn get_loaded_count(&self) -> u32 {
        match &self.cache {
            None => 0,
            Some(cache) => cache.items.len() as u32,
        }
    }

    fn get_count(&self) -> u32 {
        match &self.cache {
            None => 0,
            Some(cache) if cache.query_count == COUNT_UNINITIALIZED => 0,
            Some(cache) => cache.query_count.max(0) as u32,
        }
    }

    fn get_maximum_count(&self) -> u32 {
        match &self.cache {
            None => 0,
            Some(cache) if cache.maximum_count == COUNT_UNINITIALIZED => 0,
            Some(cache) => cache.maximum_count.max(0) as u32,
        }
    }

    fn initialize_model(&mut self) -> bool {
        self.delegate.initialize_model()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    struct TestItem {
        id: u32,
        name: String,
    }

    struct TestDelegate {
        items: Vec<TestItem>,
        descending: bool,
    }

    impl LocalListBaseModelDelegate<TestItem> for TestDelegate {
        fn get_sort_function(&self) -> ItemCompare<TestItem> {
            let descending = self.descending;
            item_compare(move |a: &TestItem, b: &TestItem| {
                if descending {
                    a.name > b.name
                } else {
                    a.name < b.name
                }
            })
        }

        fn get_model_data(&self, pattern: &str) -> Vec<TestItem> {
            if pattern.is_empty() {
                self.items.clone()
            } else {
                self.items
                    .iter()
                    .filter(|item| item.name.contains(pattern))
                    .cloned()
                    .collect()
            }
        }
    }

    fn sample_delegate() -> TestDelegate {
        TestDelegate {
            items: vec![
                TestItem { id: 1, name: "charlie".to_string() },
                TestItem { id: 2, name: "alpha".to_string() },
                TestItem { id: 3, name: "bravo".to_string() },
            ],
            descending: false,
        }
    }

    #[test]
    fn initial_state_blocks_caching_until_nonzero_revision() {
        let mut model = LocalListBaseModelPrivate::new(sample_delegate());

        assert_eq!(model.get_model_revision(), 0);
        assert!(model.loading());
        assert!(!model.cachable());
        assert!(!model.validate_cache());
        assert!(!model.has_cache());

        // Even if m_loading is cleared, base_loading() keeps loading() true until cache initializes.
        model.set_loading(false);
        assert!(model.loading());
        assert!(!model.cachable());

        // QML initializing also blocks cachable() even with a non-zero revision.
        model.increment_revision();
        assert_eq!(model.get_model_revision(), 1);
        model.set_qml_initializing(true);
        assert!(!model.cachable());
        assert!(!model.validate_cache());

        // Once QML init completes and revision > 0, cache validates and loading finishes.
        model.set_qml_initializing(false);
        assert!(model.cachable());
        assert!(model.validate_cache());
        assert!(model.has_cache());
        assert!(!model.loading());
        assert_eq!(model.get_count(), 3);
    }

    #[test]
    fn create_loader_applies_search_pattern_and_sort_function() {
        let mut model = LocalListBaseModelPrivate::new(sample_delegate());
        model.increment_revision();
        model.set_search_pattern("l");

        let mut loader = model.create_loader();
        assert_eq!(loader.pattern(), "l");

        let (total, loaded) = loader.count_and_load(0, 0).expect("loader should succeed");
        assert_eq!(total, 2);
        assert_eq!(
            loaded,
            vec![
                TestItem { id: 2, name: "alpha".to_string() },
                TestItem { id: 1, name: "charlie".to_string() },
            ]
        );
        assert_eq!(loader.revision(), 1);
    }

    #[test]
    fn invalidate_and_reset_cache_track_revision_and_pagination() {
        let mut model = LocalListBaseModelPrivate::new(sample_delegate());
        model.increment_revision();
        model.set_loading(false);
        assert!(model.validate_cache());

        assert_eq!(model.item(0).map(|i| i.name.as_str()), Some("alpha"));
        assert_eq!(model.item(1).map(|i| i.name.as_str()), Some("bravo"));
        assert_eq!(model.item(2).map(|i| i.name.as_str()), Some("charlie"));
        assert_eq!(model.item(3), None);
        assert_eq!(model.item(-1), None);

        // Mutate underlying data, bump revision, and invalidate cache.
        model.delegate_mut().items.push(TestItem {
            id: 4,
            name: "aardvark".to_string(),
        });
        model.delegate_mut().descending = true;
        model.increment_revision();
        model.set_offset(1);
        model.set_limit(2);
        model.invalidate_cache();

        assert_eq!(model.get_maximum_count(), 4);
        assert_eq!(model.get_count(), 2);
        assert_eq!(model.get_loaded_count(), 2);
        assert_eq!(model.item(0).map(|i| i.name.as_str()), Some("bravo"));
        assert_eq!(model.item(1).map(|i| i.name.as_str()), Some("alpha"));

        model.reset_cache();
        assert!(model.has_cache());
        assert_eq!(model.get_count(), 2);
    }

    #[test]
    fn loader_respects_dying_source_and_task_cancellation() {
        let mut model = LocalListBaseModelPrivate::new(sample_delegate());
        model.increment_revision();
        model.mark_dying();

        let mut loader = model.create_loader();
        let tid = loader.next_task_id();
        assert!(!loader.is_task_cancelled(tid));
        loader.cancel_task(tid);
        assert!(loader.is_task_cancelled(tid));
        assert_eq!(loader.count(), None);
        assert_eq!(loader.load(0, 10), None);
    }
}
