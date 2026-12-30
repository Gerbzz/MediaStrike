//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/base_model_p.hpp`.
//!
//! Preserves upstream VLC provenance (GPL-2.0-or-later / LGPL-2.1-or-later;
//! upstream header copyright (C) 2023 VLC authors and VideoLAN).
//!
//! Provides the private model-cache state (`BaseModelPrivateState`), the
//! polymorphic model-private interface (`BaseModelPrivate`), signal observer
//! abstractions (`BaseModelObserver`, `ModelSignal`, `SignalRecorder`), and the
//! generic typed cache-backed implementation (`BaseModelPrivateT`).

#![allow(dead_code)]

use std::marker::PhantomData;
use std::sync::{Arc, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel count returned by `ListCacheOps` before asynchronous count
/// initialization completes (matches `ListCache<T>::COUNT_UNINITIALIZED`).
pub const COUNT_UNINITIALIZED: isize = -1;

/// Default chunk size used when initializing a `ListCache` (`m_chunkSize = 100`).
pub const DEFAULT_CHUNK_SIZE: u32 = 100;

/// Sort direction corresponding to `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Signals emitted between `ListCache` / `BaseModelPrivate` and `BaseModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    LocalSizeChanged {
        query_count: usize,
        maximum_count: usize,
    },
    LocalDataChanged {
        first: i32,
        last: i32,
    },
    BeginInsertRows {
        first: i32,
        last: i32,
    },
    EndInsertRows,
    BeginRemoveRows {
        first: i32,
        last: i32,
    },
    EndRemoveRows,
    BeginMoveRows {
        first: i32,
        last: i32,
        destination: i32,
    },
    EndMoveRows,
    BeginResetModel,
    EndResetModel,
    LoadingChanged,
}

/// Observer interface representing the `BaseModel` (`q_ptr`) slots and signals
/// connected in `BaseModelPrivate::validateCacheImpl`, `resetCacheImpl`, and
/// `invalidateCacheImpl`.
pub trait BaseModelObserver {
    fn on_local_size_changed(&mut self, _query_count: usize, _maximum_count: usize) {}
    fn on_cache_data_changed(&mut self, _first: i32, _last: i32) {}
    fn on_cache_begin_insert_rows(&mut self, _first: i32, _last: i32) {}
    fn end_insert_rows(&mut self) {}
    fn on_cache_begin_remove_rows(&mut self, _first: i32, _last: i32) {}
    fn end_remove_rows(&mut self) {}
    fn on_cache_begin_move_rows(&mut self, _first: i32, _last: i32, _destination: i32) {}
    fn end_move_rows(&mut self) {}
    fn begin_reset_model(&mut self) {}
    fn end_reset_model(&mut self) {}
    fn loading_changed(&mut self) {}
}

/// Simple `BaseModelObserver` implementation that records every emitted signal
/// in chronological order.
#[derive(Debug, Default, Clone)]
pub struct SignalRecorder {
    pub signals: Vec<ModelSignal>,
}

impl SignalRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.signals.clear();
    }
}

impl BaseModelObserver for SignalRecorder {
    fn on_local_size_changed(&mut self, query_count: usize, maximum_count: usize) {
        self.signals.push(ModelSignal::LocalSizeChanged {
            query_count,
            maximum_count,
        });
    }

    fn on_cache_data_changed(&mut self, first: i32, last: i32) {
        self.signals
            .push(ModelSignal::LocalDataChanged { first, last });
    }

    fn on_cache_begin_insert_rows(&mut self, first: i32, last: i32) {
        self.signals
            .push(ModelSignal::BeginInsertRows { first, last });
    }

    fn end_insert_rows(&mut self) {
        self.signals.push(ModelSignal::EndInsertRows);
    }

    fn on_cache_begin_remove_rows(&mut self, first: i32, last: i32) {
        self.signals
            .push(ModelSignal::BeginRemoveRows { first, last });
    }

    fn end_remove_rows(&mut self) {
        self.signals.push(ModelSignal::EndRemoveRows);
    }

    fn on_cache_begin_move_rows(&mut self, first: i32, last: i32, destination: i32) {
        self.signals.push(ModelSignal::BeginMoveRows {
            first,
            last,
            destination,
        });
    }

    fn end_move_rows(&mut self) {
        self.signals.push(ModelSignal::EndMoveRows);
    }

    fn begin_reset_model(&mut self) {
        self.signals.push(ModelSignal::BeginResetModel);
    }

    fn end_reset_model(&mut self) {
        self.signals.push(ModelSignal::EndResetModel);
    }

    fn loading_changed(&mut self) {
        self.signals.push(ModelSignal::LoadingChanged);
    }
}

/// Asynchronous loader contract mirrored from `ListCacheLoader<T>`.
pub trait ListCacheLoader<T> {
    fn cancel_task(&mut self, task_id: usize);
    fn count_task(&mut self) -> usize;
    fn load_task(&mut self, offset: usize, limit: usize) -> usize;
    fn count_and_load_task(&mut self, offset: usize, limit: usize) -> usize;
}

/// Cache operations required by `BaseModelPrivate` and `BaseModelPrivateT<T>`
/// (mirrored from `ListCache<T>`).
pub trait ListCacheOps<T> {
    fn connect_observer(&mut self, observer: Arc<Mutex<dyn BaseModelObserver + Send>>);
    fn disconnect_observer(&mut self);
    fn init_count(&mut self);
    fn invalidate(&mut self);
    fn query_count(&self) -> isize;
    fn loaded_count(&self) -> isize;
    fn maximum_count(&self) -> isize;
    fn refer(&mut self, index: usize);
    fn get(&self, index: usize) -> Option<&T>;
    fn set_limit(&mut self, limit: usize);
    fn set_offset(&mut self, offset: usize);
}

/// Factory creating loaders, caches, and initializing model-specific state for
/// `BaseModelPrivateT<T, F>`.
pub trait CacheFactory<T> {
    type Loader: ListCacheLoader<T>;
    type Cache: ListCacheOps<T>;

    fn create_loader(&self, state: &BaseModelPrivateState) -> Self::Loader;
    fn create_cache(
        &self,
        loader: Self::Loader,
        use_move: bool,
        limit: usize,
        offset: usize,
        chunk_size: usize,
    ) -> Self::Cache;

    fn initialize_model(&mut self, _state: &mut BaseModelPrivateState) -> bool {
        true
    }
}

/// Shared non-generic private state corresponding to `BaseModelPrivate` fields
/// and protected cache-lifecycle helpers.
pub struct BaseModelPrivateState {
    pub observer: Option<Arc<Mutex<dyn BaseModelObserver + Send>>>,
    pub search_pattern: String,
    pub sort_order: SortOrder,
    pub sort_criteria: String,
    pub limit: u32,
    pub offset: u32,
    pub chunk_size: u32,
    pub qml_initializing: bool,
}

impl Default for BaseModelPrivateState {
    fn default() -> Self {
        Self {
            observer: None,
            search_pattern: String::new(),
            sort_order: SortOrder::AscendingOrder,
            sort_criteria: String::new(),
            limit: 0,
            offset: 0,
            chunk_size: DEFAULT_CHUNK_SIZE,
            qml_initializing: false,
        }
    }
}

impl BaseModelPrivateState {
    pub fn new(observer: Option<Arc<Mutex<dyn BaseModelObserver + Send>>>) -> Self {
        Self {
            observer,
            ..Self::default()
        }
    }

    /// Returns `true` when the model is allowed to instantiate its cache
    /// (`!m_qmlInitializing`).
    pub fn cachable(&self) -> bool {
        !self.qml_initializing
    }

    /// Connects cache notifications to the model observer and triggers
    /// `cache.init_count()`, matching `BaseModelPrivate::validateCacheImpl`.
    pub fn validate_cache_impl<T, C: ListCacheOps<T>>(&self, cache: &mut C) {
        if let Some(observer) = &self.observer {
            cache.connect_observer(Arc::clone(observer));
        }
        cache.init_count();
    }

    /// Emits `beginResetModel`, disconnects and releases any existing cache,
    /// emits `endResetModel`, and invokes `validate_fn` to recreate the cache,
    /// matching `BaseModelPrivate::resetCacheImpl`.
    pub fn reset_cache_impl<T, C: ListCacheOps<T>, F>(
        &self,
        cache: &mut Option<C>,
        validate_fn: F,
    ) where
        F: FnOnce(&Self, &mut Option<C>),
    {
        self.emit_begin_reset_model();
        if let Some(mut old_cache) = cache.take() {
            old_cache.disconnect_observer();
        }
        self.emit_end_reset_model();
        validate_fn(self, cache);
    }

    /// Invalidates an existing cache and emits `loadingChanged`, or validates
    /// (creates) the cache if none exists yet, matching
    /// `BaseModelPrivate::invalidateCacheImpl`.
    pub fn invalidate_cache_impl<T, C: ListCacheOps<T>, F>(
        &self,
        cache: &mut Option<C>,
        validate_fn: F,
    ) where
        F: FnOnce(&Self, &mut Option<C>),
    {
        if let Some(existing) = cache.as_mut() {
            existing.invalidate();
            self.emit_loading_changed();
        } else {
            validate_fn(self, cache);
        }
    }

    pub fn emit_begin_reset_model(&self) {
        if let Some(observer) = &self.observer {
            if let Ok(mut guard) = observer.lock() {
                guard.begin_reset_model();
            }
        }
    }

    pub fn emit_end_reset_model(&self) {
        if let Some(observer) = &self.observer {
            if let Ok(mut guard) = observer.lock() {
                guard.end_reset_model();
            }
        }
    }

    pub fn emit_loading_changed(&self) {
        if let Some(observer) = &self.observer {
            if let Ok(mut guard) = observer.lock() {
                guard.loading_changed();
            }
        }
    }
}

/// Abstract model-private interface matching `BaseModelPrivate`.
pub trait BaseModelPrivate {
    fn validate_cache(&mut self);
    fn reset_cache(&mut self);
    fn invalidate_cache(&mut self);
    fn update_cache(&mut self);
    fn loading(&self) -> bool;

    fn get_loaded_count(&self) -> u32;
    fn get_count(&self) -> u32;
    fn get_maximum_count(&self) -> u32;

    fn initialize_model(&mut self) -> bool;

    fn cachable(&self) -> bool {
        true
    }
}

/// Generic cache-backed `BaseModelPrivate` implementation corresponding to
/// `BaseModelPrivateT<T>`.
pub struct BaseModelPrivateT<T, F: CacheFactory<T>> {
    pub state: BaseModelPrivateState,
    pub factory: F,
    pub cache: Option<F::Cache>,
    _marker: PhantomData<T>,
}

impl<T, F: CacheFactory<T>> BaseModelPrivateT<T, F> {
    pub fn new(observer: Option<Arc<Mutex<dyn BaseModelObserver + Send>>>, factory: F) -> Self {
        Self {
            state: BaseModelPrivateState::new(observer),
            factory,
            cache: None,
            _marker: PhantomData,
        }
    }

    /// Returns a reference to the item at `signed_idx`, calling `cache.refer`
    /// first if the index is within `[0, query_count)`.
    pub fn item(&mut self, signed_idx: i32) -> Option<&T> {
        let cache = self.cache.as_mut()?;
        let count = cache.query_count();
        if count <= 0 || signed_idx < 0 || (signed_idx as isize) >= count {
            return None;
        }
        let idx = signed_idx as usize;
        cache.refer(idx);
        cache.get(idx)
    }

    fn validate_cache_parts(
        state: &BaseModelPrivateState,
        cache: &mut Option<F::Cache>,
        factory: &F,
    ) {
        if cache.is_some() {
            return;
        }
        if !state.cachable() {
            return;
        }
        let loader = factory.create_loader(state);
        let mut new_cache = factory.create_cache(
            loader,
            false,
            state.limit as usize,
            state.offset as usize,
            state.chunk_size as usize,
        );
        state.validate_cache_impl(&mut new_cache);
        *cache = Some(new_cache);
    }

    fn sanitize_count(raw: isize) -> u32 {
        if raw == COUNT_UNINITIALIZED || raw < 0 {
            0
        } else {
            u32::try_from(raw).unwrap_or(u32::MAX)
        }
    }
}

impl<T, F: CacheFactory<T>> BaseModelPrivate for BaseModelPrivateT<T, F> {
    fn validate_cache(&mut self) {
        Self::validate_cache_parts(&self.state, &mut self.cache, &self.factory);
    }

    fn reset_cache(&mut self) {
        let factory = &self.factory;
        self.state
            .reset_cache_impl(&mut self.cache, |state, cache| {
                Self::validate_cache_parts(state, cache, factory);
            });
    }

    fn invalidate_cache(&mut self) {
        let factory = &self.factory;
        self.state
            .invalidate_cache_impl(&mut self.cache, |state, cache| {
                Self::validate_cache_parts(state, cache, factory);
            });
    }

    fn update_cache(&mut self) {
        if let Some(cache) = self.cache.as_mut() {
            cache.set_limit(self.state.limit as usize);
            cache.set_offset(self.state.offset as usize);
        }
    }

    fn loading(&self) -> bool {
        match &self.cache {
            None => true,
            Some(cache) => cache.query_count() == COUNT_UNINITIALIZED,
        }
    }

    fn get_loaded_count(&self) -> u32 {
        self.cache
            .as_ref()
            .map_or(0, |c| Self::sanitize_count(c.loaded_count()))
    }

    fn get_count(&self) -> u32 {
        self.cache
            .as_ref()
            .map_or(0, |c| Self::sanitize_count(c.query_count()))
    }

    fn get_maximum_count(&self) -> u32 {
        self.cache
            .as_ref()
            .map_or(0, |c| Self::sanitize_count(c.maximum_count()))
    }

    fn initialize_model(&mut self) -> bool {
        self.factory.initialize_model(&mut self.state)
    }

    fn cachable(&self) -> bool {
        self.state.cachable()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockLoader;

    impl ListCacheLoader<String> for MockLoader {
        fn cancel_task(&mut self, _task_id: usize) {}
        fn count_task(&mut self) -> usize {
            1
        }
        fn load_task(&mut self, _offset: usize, _limit: usize) -> usize {
            2
        }
        fn count_and_load_task(&mut self, _offset: usize, _limit: usize) -> usize {
            3
        }
    }

    struct MockCache {
        items: Vec<String>,
        query_count: isize,
        maximum_count: isize,
        limit: usize,
        offset: usize,
        chunk_size: usize,
        referred: Vec<usize>,
        invalidated: u32,
        observer: Option<Arc<Mutex<dyn BaseModelObserver + Send>>>,
        disconnected: Arc<Mutex<bool>>,
    }

    impl ListCacheOps<String> for MockCache {
        fn connect_observer(&mut self, observer: Arc<Mutex<dyn BaseModelObserver + Send>>) {
            self.observer = Some(observer);
        }

        fn disconnect_observer(&mut self) {
            self.observer = None;
            if let Ok(mut d) = self.disconnected.lock() {
                *d = true;
            }
        }

        fn init_count(&mut self) {
            let max_c = self.items.len();
            let after_offset = max_c.saturating_sub(self.offset);
            let q_c = if self.limit == 0 {
                after_offset
            } else {
                after_offset.min(self.limit)
            };
            self.query_count = q_c as isize;
            self.maximum_count = max_c as isize;
            if let Some(obs) = &self.observer {
                if let Ok(mut guard) = obs.lock() {
                    guard.on_local_size_changed(q_c, max_c);
                }
            }
        }

        fn invalidate(&mut self) {
            self.invalidated += 1;
            self.query_count = COUNT_UNINITIALIZED;
        }

        fn query_count(&self) -> isize {
            self.query_count
        }

        fn loaded_count(&self) -> isize {
            if self.query_count == COUNT_UNINITIALIZED {
                COUNT_UNINITIALIZED
            } else {
                self.items.len() as isize
            }
        }

        fn maximum_count(&self) -> isize {
            self.maximum_count
        }

        fn refer(&mut self, index: usize) {
            self.referred.push(index);
        }

        fn get(&self, index: usize) -> Option<&String> {
            self.items.get(index)
        }

        fn set_limit(&mut self, limit: usize) {
            self.limit = limit;
        }

        fn set_offset(&mut self, offset: usize) {
            self.offset = offset;
        }
    }

    struct MockFactory {
        seed_items: Vec<String>,
        disconnected_flags: Arc<Mutex<Vec<Arc<Mutex<bool>>>>>,
    }

    impl MockFactory {
        fn new(items: Vec<&str>) -> Self {
            Self {
                seed_items: items.into_iter().map(String::from).collect(),
                disconnected_flags: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    impl CacheFactory<String> for MockFactory {
        type Loader = MockLoader;
        type Cache = MockCache;

        fn create_loader(&self, _state: &BaseModelPrivateState) -> Self::Loader {
            MockLoader
        }

        fn create_cache(
            &self,
            _loader: Self::Loader,
            _use_move: bool,
            limit: usize,
            offset: usize,
            chunk_size: usize,
        ) -> Self::Cache {
            let flag = Arc::new(Mutex::new(false));
            if let Ok(mut flags) = self.disconnected_flags.lock() {
                flags.push(Arc::clone(&flag));
            }
            MockCache {
                items: self.seed_items.clone(),
                query_count: COUNT_UNINITIALIZED,
                maximum_count: COUNT_UNINITIALIZED,
                limit,
                offset,
                chunk_size,
                referred: Vec::new(),
                invalidated: 0,
                observer: None,
                disconnected: flag,
            }
        }
    }

    #[test]
    fn defaults_and_qml_initializing_gate() {
        let mut model = BaseModelPrivateT::new(None, MockFactory::new(vec!["a", "b"]));
        assert_eq!(model.state.chunk_size, 100);
        assert_eq!(model.state.limit, 0);
        assert_eq!(model.state.offset, 0);
        assert_eq!(model.state.sort_order, SortOrder::AscendingOrder);
        assert!(model.cachable());
        assert!(model.loading());
        assert_eq!(model.get_count(), 0);
        assert_eq!(model.get_loaded_count(), 0);
        assert_eq!(model.get_maximum_count(), 0);

        model.state.qml_initializing = true;
        assert!(!model.cachable());
        model.validate_cache();
        assert!(model.cache.is_none());
        assert!(model.loading());
    }

    #[test]
    fn validate_cache_initializes_counts_and_observer() {
        let recorder = Arc::new(Mutex::new(SignalRecorder::new()));
        let obs: Arc<Mutex<dyn BaseModelObserver + Send>> = recorder.clone();
        let mut model = BaseModelPrivateT::new(Some(obs), MockFactory::new(vec!["x", "y", "z"]));
        model.state.limit = 2;
        model.state.offset = 1;
        model.state.chunk_size = 50;

        model.validate_cache();
        assert!(!model.loading());
        assert_eq!(model.get_count(), 2);
        assert_eq!(model.get_loaded_count(), 3);
        assert_eq!(model.get_maximum_count(), 3);

        let cache = model.cache.as_ref().expect("cache created");
        assert_eq!(cache.limit, 2);
        assert_eq!(cache.offset, 1);
        assert_eq!(cache.chunk_size, 50);

        let signals = &recorder.lock().expect("lock").signals;
        assert_eq!(
            signals,
            &vec![ModelSignal::LocalSizeChanged {
                query_count: 2,
                maximum_count: 3,
            }]
        );
    }

    #[test]
    fn item_bounds_and_refer_behavior() {
        let mut model = BaseModelPrivateT::new(None, MockFactory::new(vec!["alpha", "beta"]));
        assert_eq!(model.item(0), None);

        model.validate_cache();
        assert_eq!(model.item(-1), None);
        assert_eq!(model.item(2), None);
        assert_eq!(model.item(1).map(String::as_str), Some("beta"));
        assert_eq!(model.item(0).map(String::as_str), Some("alpha"));
        assert_eq!(model.cache.as_ref().expect("cache").referred, vec![1, 0]);

        model.cache.as_mut().expect("cache").query_count = COUNT_UNINITIALIZED;
        assert_eq!(model.item(0), None);
    }

    #[test]
    fn invalidate_update_and_reset_cache_lifecycle() {
        let recorder = Arc::new(Mutex::new(SignalRecorder::new()));
        let obs: Arc<Mutex<dyn BaseModelObserver + Send>> = recorder.clone();
        let mut model = BaseModelPrivateT::new(Some(obs), MockFactory::new(vec!["one", "two"]));

        // Invalidating when cache is absent validates (creates) it.
        model.invalidate_cache();
        assert!(model.cache.is_some());
        assert!(!model.loading());

        // Update propagates limit and offset.
        model.state.limit = 1;
        model.state.offset = 1;
        model.update_cache();
        assert_eq!(model.cache.as_ref().expect("cache").limit, 1);
        assert_eq!(model.cache.as_ref().expect("cache").offset, 1);

        // Invalidating when cache exists calls invalidate() and emits LoadingChanged.
        recorder.lock().expect("lock").clear();
        model.invalidate_cache();
        assert_eq!(model.cache.as_ref().expect("cache").invalidated, 1);
        assert!(model.loading());
        assert_eq!(
            recorder.lock().expect("lock").signals,
            vec![ModelSignal::LoadingChanged]
        );

        // Reset disconnects old cache, emits Begin/EndResetModel, and validates new cache.
        recorder.lock().expect("lock").clear();
        model.reset_cache();
        assert!(!model.loading());
        assert_eq!(model.get_count(), 1);

        let flags = model.factory.disconnected_flags.lock().expect("lock");
        assert_eq!(flags.len(), 2);
        assert!(*flags[0].lock().expect("lock"));
        assert!(!*flags[1].lock().expect("lock"));

        assert_eq!(
            recorder.lock().expect("lock").signals,
            vec![
                ModelSignal::BeginResetModel,
                ModelSignal::EndResetModel,
                ModelSignal::LocalSizeChanged {
                    query_count: 1,
                    maximum_count: 2,
                },
            ]
        );
    }
}
