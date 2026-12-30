//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/base_model.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/base_model.cpp` (and companion declarations in
//!   `base_model.hpp` / `base_model_p.hpp`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides `BaseModel`, the paginated, sortable, filterable list-model facade
//! bridging QML lifecycle hooks, cache state transitions, signal emissions,
//! and role-keyed row data retrieval to an underlying `BaseModelBackend`.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Default pagination chunk size matching `BaseModelPrivate::m_chunkSize = 100`.
pub const DEFAULT_CHUNK_SIZE: u32 = 100;

/// Sort direction matching `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    AscendingOrder,
    DescendingOrder,
}

/// Model index matching `QModelIndex` for list models.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    row: i32,
    column: i32,
    valid: bool,
}

impl ModelIndex {
    /// Returns an invalid `ModelIndex` (equivalent to `QModelIndex()`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Constructs a `ModelIndex` at `(row, column)`. Indices with negative
    /// coordinates are marked invalid.
    pub const fn new(row: i32, column: i32) -> Self {
        let valid = row >= 0 && column >= 0;
        Self { row, column, valid }
    }

    /// Returns `true` if this index refers to a valid cell.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the row index (`-1` when invalid).
    pub const fn row(&self) -> i32 {
        self.row
    }

    /// Returns the column index (`-1` when invalid).
    pub const fn column(&self) -> i32 {
        self.column
    }
}

/// Observable signals emitted by `BaseModel` corresponding to Qt signals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSignal {
    DataChanged {
        first: ModelIndex,
        last: ModelIndex,
    },
    BeginInsertRows {
        first: i32,
        last: i32,
    },
    BeginRemoveRows {
        first: i32,
        last: i32,
    },
    BeginMoveRows {
        first: i32,
        last: i32,
        destination: i32,
    },
    LimitChanged(u32),
    OffsetChanged(u32),
    ChunkSizeChanged(u32),
    SearchPatternChanged(String),
    SortOrderChanged(SortOrder),
    SortCriteriaChanged(String),
    CountChanged(usize),
    MaximumCountChanged(usize),
    LoadingChanged(bool),
    ResetRequested,
}

/// Shared configuration and lifecycle state held by `BaseModelPrivate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseModelState {
    pub search_pattern: String,
    pub sort_order: SortOrder,
    pub sort_criteria: String,
    pub limit: u32,
    pub offset: u32,
    pub chunk_size: u32,
    pub qml_initializing: bool,
}

impl Default for BaseModelState {
    fn default() -> Self {
        Self {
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

impl BaseModelState {
    /// Mirrors `BaseModelPrivate::cachable()`.
    pub const fn cachable(&self) -> bool {
        !self.qml_initializing
    }
}

/// Backend contract corresponding to `BaseModelPrivate` and `QAbstractListModel`
/// virtual methods (`roleNames`, `data`).
pub trait BaseModelBackend {
    /// Initializes the underlying data source when QML component loading finishes.
    /// Returns `true` if cache validation should run immediately.
    fn initialize_model(&mut self, state: &BaseModelState) -> bool;

    /// Ensures the cache is constructed and populated if `state.cachable()`.
    fn validate_cache(&self, state: &BaseModelState);

    /// Resets the cache after sort/filter parameter changes.
    fn reset_cache(&mut self, state: &BaseModelState);

    /// Marks the existing cache invalid so it refreshes on next access.
    fn invalidate_cache(&mut self, state: &BaseModelState);

    /// Propagates updated pagination parameters (`limit`, `offset`) to the cache.
    fn update_cache(&mut self, state: &BaseModelState);

    /// Number of elements visible in the model (accounting for `limit`).
    fn get_count(&self) -> u32;

    /// Number of elements currently loaded in the cache.
    fn get_loaded_count(&self) -> u32;

    /// Total number of elements available before applying `limit`.
    fn get_maximum_count(&self) -> u32;

    /// Returns `true` while no initialized count/data is available yet.
    fn loading(&self) -> bool;

    /// Mapping from numeric role ID to role name (`QHash<int, QByteArray>`).
    fn role_names(&self) -> BTreeMap<i32, String>;

    /// Returns the role value at `index` (`QAbstractItemModel::data`).
    fn data(&self, index: &ModelIndex, role: i32) -> VlcValue;
}

/// Pure-Rust port of `BaseModel` (`modules/gui/qt/util/base_model.cpp`).
#[derive(Debug)]
pub struct BaseModel<B: BaseModelBackend> {
    state: BaseModelState,
    backend: B,
    signals: Vec<ModelSignal>,
}

impl<B: BaseModelBackend> BaseModel<B> {
    /// Constructs a `BaseModel` with the given backend and default state.
    pub fn new(backend: B) -> Self {
        Self {
            state: BaseModelState::default(),
            backend,
            signals: Vec::new(),
        }
    }

    /// Returns an immutable reference to the underlying state.
    pub fn state(&self) -> &BaseModelState {
        &self.state
    }

    /// Returns an immutable reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns the accumulated signals emitted since the last `take_signals` call.
    pub fn signals(&self) -> &[ModelSignal] {
        &self.signals
    }

    /// Drains and returns all emitted signals in emission order.
    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Creates a `ModelIndex` for `row` in column `0` if within `[0, get_count())`.
    pub fn index(&self, row: i32) -> ModelIndex {
        if row < 0 {
            return ModelIndex::invalid();
        }
        let count = self.get_count();
        if (row as u32) < count {
            ModelIndex::new(row, 0)
        } else {
            ModelIndex::invalid()
        }
    }

    /// `BaseModel::classBegin()`
    pub fn class_begin(&mut self) {
        self.state.qml_initializing = true;
    }

    /// `BaseModel::componentComplete()`
    pub fn component_complete(&mut self) {
        self.state.qml_initializing = false;
        if self.backend.initialize_model(&self.state) {
            self.backend.validate_cache(&self.state);
        }
    }

    /// `BaseModel::rowCount(const QModelIndex& parent) const`
    pub fn row_count(&self, parent: &ModelIndex) -> i32 {
        if parent.is_valid() {
            return 0;
        }
        i32::try_from(self.backend.get_count()).unwrap_or(i32::MAX)
    }

    /// `BaseModel::onCacheDataChanged(int first, int last)`
    pub fn on_cache_data_changed(&mut self, first: i32, last: i32) {
        let first_idx = self.index(first);
        let last_idx = self.index(last);
        self.signals.push(ModelSignal::DataChanged {
            first: first_idx,
            last: last_idx,
        });
    }

    /// `BaseModel::onCacheBeginInsertRows(int first, int last)`
    pub fn on_cache_begin_insert_rows(&mut self, first: i32, last: i32) {
        self.signals
            .push(ModelSignal::BeginInsertRows { first, last });
    }

    /// `BaseModel::onCacheBeginRemoveRows(int first, int last)`
    pub fn on_cache_begin_remove_rows(&mut self, first: i32, last: i32) {
        self.signals
            .push(ModelSignal::BeginRemoveRows { first, last });
    }

    /// `BaseModel::onCacheBeginMoveRows(int first, int last, int destination)`
    pub fn on_cache_begin_move_rows(&mut self, first: i32, last: i32, destination: i32) {
        self.signals.push(ModelSignal::BeginMoveRows {
            first,
            last,
            destination,
        });
    }

    /// `BaseModel::getLimit() const`
    pub fn get_limit(&self) -> u32 {
        self.state.limit
    }

    /// `BaseModel::setLimit(unsigned int limit)`
    pub fn set_limit(&mut self, limit: u32) {
        if self.state.limit == limit {
            return;
        }
        self.state.limit = limit;
        self.backend.update_cache(&self.state);
        self.signals.push(ModelSignal::LimitChanged(limit));
    }

    /// `BaseModel::getOffset() const`
    pub fn get_offset(&self) -> u32 {
        self.state.offset
    }

    /// `BaseModel::setOffset(unsigned int offset)`
    pub fn set_offset(&mut self, offset: u32) {
        if self.state.offset == offset {
            return;
        }
        self.state.offset = offset;
        self.backend.update_cache(&self.state);
        self.signals.push(ModelSignal::OffsetChanged(offset));
    }

    /// `BaseModel::getChunkSize() const`
    pub fn get_chunk_size(&self) -> u32 {
        self.state.chunk_size
    }

    /// `BaseModel::setChunkSize(unsigned int chunkSize)`
    pub fn set_chunk_size(&mut self, chunk_size: u32) {
        if chunk_size == 0 || self.state.chunk_size == chunk_size {
            return;
        }
        self.state.chunk_size = chunk_size;
        self.signals.push(ModelSignal::ChunkSizeChanged(chunk_size));
    }

    /// `BaseModel::searchPattern() const`
    pub fn search_pattern(&self) -> &str {
        &self.state.search_pattern
    }

    /// `BaseModel::setSearchPattern(const QString& pattern)`
    ///
    /// Mirrors the signal connection `searchPatternChanged -> resetCache`.
    pub fn set_search_pattern(&mut self, pattern: &str) {
        let pattern_to_apply = if pattern.is_empty() {
            String::new()
        } else {
            pattern.to_owned()
        };
        if pattern_to_apply == self.state.search_pattern {
            return;
        }
        self.state.search_pattern = pattern_to_apply.clone();
        self.signals
            .push(ModelSignal::SearchPatternChanged(pattern_to_apply));
        self.reset_cache();
    }

    /// `BaseModel::getSortOrder() const`
    pub fn get_sort_order(&self) -> SortOrder {
        self.state.sort_order
    }

    /// `BaseModel::setSortOrder(Qt::SortOrder order)`
    ///
    /// Mirrors the signal connection `sortOrderChanged -> resetCache`.
    pub fn set_sort_order(&mut self, order: SortOrder) {
        if self.state.sort_order == order {
            return;
        }
        self.state.sort_order = order;
        self.signals.push(ModelSignal::SortOrderChanged(order));
        self.reset_cache();
    }

    /// `BaseModel::getSortCriteria() const`
    pub fn get_sort_criteria(&self) -> &str {
        &self.state.sort_criteria
    }

    /// `BaseModel::setSortCriteria(const QString& criteria)`
    ///
    /// Mirrors the signal connection `sortCriteriaChanged -> resetCache`.
    pub fn set_sort_criteria(&mut self, criteria: &str) {
        if self.state.sort_criteria == criteria {
            return;
        }
        self.state.sort_criteria = criteria.to_owned();
        self.signals
            .push(ModelSignal::SortCriteriaChanged(self.state.sort_criteria.clone()));
        self.reset_cache();
    }

    /// `BaseModel::unsetSortCriteria()`
    pub fn unset_sort_criteria(&mut self) {
        self.set_sort_criteria("");
    }

    /// `BaseModel::onResetRequested()`
    pub fn on_reset_requested(&mut self) {
        self.signals.push(ModelSignal::ResetRequested);
        self.backend.invalidate_cache(&self.state);
    }

    /// `BaseModel::onLocalSizeChanged(size_t queryCount, size_t maximumCount)`
    pub fn on_local_size_changed(&mut self, query_count: usize, maximum_count: usize) {
        self.signals.push(ModelSignal::CountChanged(query_count));
        self.signals
            .push(ModelSignal::MaximumCountChanged(maximum_count));
        self.signals
            .push(ModelSignal::LoadingChanged(self.backend.loading()));
    }

    /// `BaseModel::validateCache() const`
    pub fn validate_cache(&self) {
        self.backend.validate_cache(&self.state);
    }

    /// `BaseModel::resetCache()`
    pub fn reset_cache(&mut self) {
        self.backend.reset_cache(&self.state);
    }

    /// `BaseModel::invalidateCache()`
    pub fn invalidate_cache(&mut self) {
        self.backend.invalidate_cache(&self.state);
    }

    /// `BaseModel::getCount() const`
    pub fn get_count(&self) -> u32 {
        self.backend.get_count()
    }

    /// `BaseModel::getLoadedCount() const`
    pub fn get_loaded_count(&self) -> u32 {
        self.backend.get_loaded_count()
    }

    /// `BaseModel::getMaximumCount() const`
    pub fn get_maximum_count(&self) -> u32 {
        self.backend.get_maximum_count()
    }

    /// `BaseModel::loading() const`
    pub fn loading(&self) -> bool {
        self.backend.loading()
    }

    /// `BaseModel::getDataAt(const QModelIndex& index) const`
    pub fn get_data_at(&self, index: &ModelIndex) -> BTreeMap<String, VlcValue> {
        let roles = self.backend.role_names();
        let mut data_dict = BTreeMap::new();
        for (role, name) in roles {
            data_dict.insert(name, self.backend.data(index, role));
        }
        data_dict
    }

    /// `BaseModel::getDataAt(int idx) const`
    pub fn get_data_at_row(&self, idx: i32) -> BTreeMap<String, VlcValue> {
        let idx = self.index(idx);
        self.get_data_at(&idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const ROLE_TITLE: i32 = 256;
    const ROLE_DURATION: i32 = 257;

    #[derive(Debug, Default)]
    struct MockBackend {
        items: Vec<(String, i64)>,
        init_result: bool,
        validate_calls: Cell<u32>,
        reset_calls: u32,
        invalidate_calls: u32,
        update_calls: u32,
        is_loading: bool,
    }

    impl BaseModelBackend for MockBackend {
        fn initialize_model(&mut self, _state: &BaseModelState) -> bool {
            self.init_result
        }

        fn validate_cache(&self, state: &BaseModelState) {
            if state.cachable() {
                self.validate_calls.set(self.validate_calls.get() + 1);
            }
        }

        fn reset_cache(&mut self, _state: &BaseModelState) {
            self.reset_calls += 1;
        }

        fn invalidate_cache(&mut self, _state: &BaseModelState) {
            self.invalidate_calls += 1;
        }

        fn update_cache(&mut self, _state: &BaseModelState) {
            self.update_calls += 1;
        }

        fn get_count(&self) -> u32 {
            self.items.len() as u32
        }

        fn get_loaded_count(&self) -> u32 {
            self.items.len() as u32
        }

        fn get_maximum_count(&self) -> u32 {
            self.items.len() as u32
        }

        fn loading(&self) -> bool {
            self.is_loading
        }

        fn role_names(&self) -> BTreeMap<i32, String> {
            let mut roles = BTreeMap::new();
            roles.insert(ROLE_TITLE, "title".to_string());
            roles.insert(ROLE_DURATION, "duration".to_string());
            roles
        }

        fn data(&self, index: &ModelIndex, role: i32) -> VlcValue {
            if !index.is_valid() {
                return VlcValue::Void;
            }
            let Some((title, duration)) = self.items.get(index.row() as usize) else {
                return VlcValue::Void;
            };
            match role {
                ROLE_TITLE => VlcValue::String(title.clone()),
                ROLE_DURATION => VlcValue::Int(*duration),
                _ => VlcValue::Void,
            }
        }
    }

    #[test]
    fn qml_lifecycle_and_cachable_guard() {
        let backend = MockBackend {
            init_result: true,
            ..Default::default()
        };
        let mut model = BaseModel::new(backend);

        model.class_begin();
        assert!(model.state().qml_initializing);
        assert!(!model.state().cachable());
        model.validate_cache();
        assert_eq!(model.backend().validate_calls.get(), 0);

        model.component_complete();
        assert!(!model.state().qml_initializing);
        assert!(model.state().cachable());
        assert_eq!(model.backend().validate_calls.get(), 1);
    }

    #[test]
    fn pagination_and_chunk_size_updates() {
        let mut model = BaseModel::new(MockBackend::default());
        assert_eq!(model.get_chunk_size(), DEFAULT_CHUNK_SIZE);
        assert_eq!(model.get_limit(), 0);
        assert_eq!(model.get_offset(), 0);

        // Zero or unchanged chunk size must be ignored.
        model.set_chunk_size(0);
        model.set_chunk_size(DEFAULT_CHUNK_SIZE);
        assert_eq!(model.get_chunk_size(), DEFAULT_CHUNK_SIZE);
        assert!(model.take_signals().is_empty());

        model.set_chunk_size(50);
        model.set_limit(25);
        model.set_limit(25);
        model.set_offset(10);
        model.set_offset(10);

        assert_eq!(model.get_chunk_size(), 50);
        assert_eq!(model.get_limit(), 25);
        assert_eq!(model.get_offset(), 10);
        assert_eq!(model.backend().update_calls, 2);
        assert_eq!(
            model.take_signals(),
            vec![
                ModelSignal::ChunkSizeChanged(50),
                ModelSignal::LimitChanged(25),
                ModelSignal::OffsetChanged(10),
            ]
        );
    }

    #[test]
    fn sort_and_search_changes_trigger_reset_cache() {
        let mut model = BaseModel::new(MockBackend::default());

        model.set_search_pattern("");
        assert_eq!(model.backend().reset_calls, 0);

        model.set_search_pattern("vlc");
        model.set_search_pattern("vlc");
        model.set_sort_order(SortOrder::DescendingOrder);
        model.set_sort_criteria("title");
        model.unset_sort_criteria();

        assert_eq!(model.search_pattern(), "vlc");
        assert_eq!(model.get_sort_order(), SortOrder::DescendingOrder);
        assert_eq!(model.get_sort_criteria(), "");
        assert_eq!(model.backend().reset_calls, 4);
        assert_eq!(
            model.take_signals(),
            vec![
                ModelSignal::SearchPatternChanged("vlc".to_string()),
                ModelSignal::SortOrderChanged(SortOrder::DescendingOrder),
                ModelSignal::SortCriteriaChanged("title".to_string()),
                ModelSignal::SortCriteriaChanged(String::new()),
            ]
        );
    }

    #[test]
    fn row_count_signals_and_get_data_at() {
        let backend = MockBackend {
            items: vec![
                ("Intro".to_string(), 120),
                ("Main".to_string(), 3600),
            ],
            ..Default::default()
        };
        let mut model = BaseModel::new(backend);

        assert_eq!(model.row_count(&ModelIndex::invalid()), 2);
        assert_eq!(model.row_count(&ModelIndex::new(0, 0)), 0);

        let row0 = model.get_data_at_row(0);
        assert_eq!(row0.get("title"), Some(&VlcValue::String("Intro".into())));
        assert_eq!(row0.get("duration"), Some(&VlcValue::Int(120)));

        let out_of_bounds = model.get_data_at_row(9);
        assert_eq!(out_of_bounds.get("title"), Some(&VlcValue::Void));

        model.on_cache_data_changed(0, 1);
        model.on_cache_begin_insert_rows(2, 3);
        model.on_cache_begin_remove_rows(0, 0);
        model.on_cache_begin_move_rows(0, 0, 1);
        model.on_local_size_changed(2, 10);
        model.on_reset_requested();

        assert_eq!(model.backend().invalidate_calls, 1);
        assert_eq!(model.take_signals().len(), 8);
    }
}
