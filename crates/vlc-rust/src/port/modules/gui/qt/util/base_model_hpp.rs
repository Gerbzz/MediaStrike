//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/base_model.hpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! Provides the `BaseModel` list-model abstraction, QML property metadata,
//! signal dispatch interface, and cache-lifecycle state contracts declared in
//! `modules/gui/qt/util/base_model.hpp`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// QML element name registered by `QML_ELEMENT`.
pub const QML_ELEMENT: &str = "BaseModel";

/// QML uncreatable diagnostic registered by `QML_UNCREATABLE("Base Model is uncreatable.")`.
pub const QML_UNCREATABLE_REASON: &str = "Base Model is uncreatable.";

/// QML property name for the filter search pattern (`searchPattern`).
pub const PROP_SEARCH_PATTERN: &str = "searchPattern";

/// QML property name for the sort order (`sortOrder`).
pub const PROP_SORT_ORDER: &str = "sortOrder";

/// QML property name for the sort criteria (`sortCriteria`).
pub const PROP_SORT_CRITERIA: &str = "sortCriteria";

/// QML property name for the maximum element limit (`limit`, `0` = all elements).
pub const PROP_LIMIT: &str = "limit";

/// QML property name for the element offset (`offset`).
pub const PROP_OFFSET: &str = "offset";

/// QML property name for the cache chunk size (`chunkSize`).
pub const PROP_CHUNK_SIZE: &str = "chunkSize";

/// QML property name for the limited element count (`count`).
pub const PROP_COUNT: &str = "count";

/// QML property name for the total element count ignoring limit (`maximumCount`).
pub const PROP_MAXIMUM_COUNT: &str = "maximumCount";

/// QML property name for the loading indicator (`loading`).
pub const PROP_LOADING: &str = "loading";

/// Default number of items fetched per cache chunk (`m_chunkSize = 100`).
pub const DEFAULT_CHUNK_SIZE: u32 = 100;

/// Default maximum element limit (`0` = unlimited).
pub const DEFAULT_LIMIT: u32 = 0;

/// Default starting element offset (`0`).
pub const DEFAULT_OFFSET: u32 = 0;

/// Sort direction corresponding to `Qt::SortOrder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    /// Ascending sort order (`Qt::AscendingOrder`).
    #[default]
    AscendingOrder,
    /// Descending sort order (`Qt::DescendingOrder`).
    DescendingOrder,
}

/// Model index corresponding to `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ModelIndex {
    row: i32,
    column: i32,
    valid: bool,
}

impl Default for ModelIndex {
    fn default() -> Self {
        Self::invalid()
    }
}

impl ModelIndex {
    /// Creates an invalid `QModelIndex` (`row = -1, column = -1`).
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }

    /// Creates a valid `ModelIndex` when `row >= 0 && column >= 0`; otherwise invalid.
    pub const fn new(row: i32, column: i32) -> Self {
        if row >= 0 && column >= 0 {
            Self {
                row,
                column,
                valid: true,
            }
        } else {
            Self::invalid()
        }
    }

    /// Creates a single-column row index (`column = 0`) matching `index(row)`.
    pub const fn from_row(row: i32) -> Self {
        Self::new(row, 0)
    }

    /// Returns `true` if this index refers to a valid position in a model.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the zero-based row number, or `-1` if invalid.
    pub const fn row(&self) -> i32 {
        self.row
    }

    /// Returns the zero-based column number, or `-1` if invalid.
    pub const fn column(&self) -> i32 {
        self.column
    }
}

/// Signal payload emitted by [`BaseModel`] property, lifecycle, and cache-model hooks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum BaseModelSignal {
    /// Emitted by `resetRequested()`.
    ResetRequested,
    /// Emitted by `sortOrderChanged()`.
    SortOrderChanged,
    /// Emitted by `sortCriteriaChanged()`.
    SortCriteriaChanged,
    /// Emitted by `searchPatternChanged()`.
    SearchPatternChanged,
    /// Emitted by `limitChanged()`.
    LimitChanged,
    /// Emitted by `offsetChanged()`.
    OffsetChanged,
    /// Emitted by `chunkSizeChanged()`.
    ChunkSizeChanged,
    /// Emitted by `countChanged(unsigned int)`.
    CountChanged(u32),
    /// Emitted by `maximumCountChanged(unsigned int)`.
    MaximumCountChanged(u32),
    /// Emitted by `loadingChanged()`.
    LoadingChanged,
    /// Emitted by `onCacheDataChanged(int first, int last)`.
    DataChanged { first: i32, last: i32 },
    /// Emitted by `onCacheBeginInsertRows(int first, int last)`.
    BeginInsertRows { first: i32, last: i32 },
    /// Emitted by `onCacheBeginRemoveRows(int first, int last)`.
    BeginRemoveRows { first: i32, last: i32 },
    /// Emitted by `onCacheBeginMoveRows(int first, int last, int destination)`.
    BeginMoveRows {
        first: i32,
        last: i32,
        destination: i32,
    },
}

/// Listener callback invoked whenever [`BaseModel`] emits a signal.
pub type BaseModelSignalListener = Arc<dyn Fn(&BaseModelSignal) + Send + Sync>;

/// Private-implementation contract corresponding to forward-declared `BaseModelPrivate`.
pub trait BaseModelPrivate: Send {
    /// Returns the active search filter string (`searchPattern()`).
    fn search_pattern(&self) -> &str;

    /// Updates the active search filter string.
    fn set_search_pattern(&mut self, pattern: String);

    /// Returns the active sort direction (`getSortOrder()`).
    fn sort_order(&self) -> SortOrder;

    /// Updates the active sort direction.
    fn set_sort_order(&mut self, order: SortOrder);

    /// Returns the active sort criteria string (`getSortCriteria()`).
    fn sort_criteria(&self) -> &str;

    /// Updates the active sort criteria string.
    fn set_sort_criteria(&mut self, criteria: String);

    /// Returns the configured item limit (`getLimit()`).
    fn limit(&self) -> u32;

    /// Updates the configured item limit.
    fn set_limit(&mut self, limit: u32);

    /// Returns the configured item offset (`getOffset()`).
    fn offset(&self) -> u32;

    /// Updates the configured item offset.
    fn set_offset(&mut self, offset: u32);

    /// Returns the configured cache chunk size (`getChunkSize()`).
    fn chunk_size(&self) -> u32;

    /// Updates the configured cache chunk size.
    fn set_chunk_size(&mut self, chunk_size: u32);

    /// Returns the number of elements in the model accounting for `limit` (`getCount()`).
    fn get_count(&self) -> u32;

    /// Returns the number of currently loaded elements (`getLoadedCount()`).
    fn get_loaded_count(&self) -> u32;

    /// Returns the total number of elements ignoring `limit` (`getMaximumCount()`).
    fn get_maximum_count(&self) -> u32;

    /// Returns `true` until initial model data is available (`loading()`).
    fn loading(&self) -> bool;

    /// Records whether QML parser initialization is currently active (`classBegin` / `componentComplete`).
    fn set_qml_initializing(&mut self, initializing: bool);

    /// Returns `true` while QML component construction is in progress.
    fn is_qml_initializing(&self) -> bool;

    /// Performs deferred model initialization on `componentComplete()`.
    /// Returns `true` if the cache should be validated immediately.
    fn initialize_model(&mut self) -> bool;

    /// Ensures the backing cache exists and begins loading if cachable (`validateCache()`).
    fn validate_cache(&mut self);

    /// Drops and recreates the backing cache (`resetCache()`).
    fn reset_cache(&mut self);

    /// Marks the backing cache invalid; returns `true` if an active cache was invalidated.
    fn invalidate_cache(&mut self) -> bool;

    /// Propagates updated `limit` / `offset` parameters to the backing cache (`updateCache()`).
    fn update_cache(&mut self);

    /// Returns the role ID to role name mapping (`roleNames()`).
    fn role_names(&self) -> BTreeMap<i32, String>;

    /// Reads the value at `index` for `role` (`data(const QModelIndex&, int)`).
    fn data(&self, index: &ModelIndex, role: i32) -> VlcValue;
}

/// Concrete in-memory [`BaseModelPrivate`] implementation mirroring `BaseModelPrivate`
/// defaults and cache-state transitions for standalone models and tests.
#[derive(Debug, Clone)]
pub struct BaseModelPrivateState {
    search_pattern: String,
    sort_order: SortOrder,
    sort_criteria: String,
    limit: u32,
    offset: u32,
    chunk_size: u32,
    qml_initializing: bool,
    cache_initialized: bool,
    cache_valid: bool,
    query_count: u32,
    loaded_count: u32,
    maximum_count: u32,
    roles: BTreeMap<i32, String>,
    rows: Vec<HashMap<i32, VlcValue>>,
}

impl Default for BaseModelPrivateState {
    fn default() -> Self {
        Self::new()
    }
}

impl BaseModelPrivateState {
    /// Creates a new `BaseModelPrivateState` with upstream default values
    /// (`limit = 0`, `offset = 0`, `chunkSize = 100`, `AscendingOrder`).
    pub fn new() -> Self {
        Self {
            search_pattern: String::new(),
            sort_order: SortOrder::AscendingOrder,
            sort_criteria: String::new(),
            limit: DEFAULT_LIMIT,
            offset: DEFAULT_OFFSET,
            chunk_size: DEFAULT_CHUNK_SIZE,
            qml_initializing: false,
            cache_initialized: false,
            cache_valid: false,
            query_count: 0,
            loaded_count: 0,
            maximum_count: 0,
            roles: BTreeMap::new(),
            rows: Vec::new(),
        }
    }

    /// Registers a named role ID (e.g. `Qt::UserRole + 1 -> "title"`).
    pub fn register_role(&mut self, role: i32, name: impl Into<String>) {
        self.roles.insert(role, name.into());
    }

    /// Populates in-memory rows and updates cache counts according to `offset` and `limit`.
    pub fn set_rows(&mut self, rows: Vec<HashMap<i32, VlcValue>>) {
        self.rows = rows;
        self.cache_initialized = true;
        self.cache_valid = true;
        self.recompute_counts();
    }

    /// Returns whether the cache is currently considered valid.
    pub const fn is_cache_valid(&self) -> bool {
        self.cache_valid
    }

    /// Returns whether the cache has been initialized.
    pub const fn is_cache_initialized(&self) -> bool {
        self.cache_initialized
    }

    fn recompute_counts(&mut self) {
        let total = self.rows.len() as u32;
        self.maximum_count = total;
        let remaining = total.saturating_sub(self.offset);
        self.query_count = if self.limit == 0 {
            remaining
        } else {
            remaining.min(self.limit)
        };
        self.loaded_count = self.query_count;
    }
}

impl BaseModelPrivate for BaseModelPrivateState {
    fn search_pattern(&self) -> &str {
        &self.search_pattern
    }

    fn set_search_pattern(&mut self, pattern: String) {
        self.search_pattern = pattern;
    }

    fn sort_order(&self) -> SortOrder {
        self.sort_order
    }

    fn set_sort_order(&mut self, order: SortOrder) {
        self.sort_order = order;
    }

    fn sort_criteria(&self) -> &str {
        &self.sort_criteria
    }

    fn set_sort_criteria(&mut self, criteria: String) {
        self.sort_criteria = criteria;
    }

    fn limit(&self) -> u32 {
        self.limit
    }

    fn set_limit(&mut self, limit: u32) {
        self.limit = limit;
    }

    fn offset(&self) -> u32 {
        self.offset
    }

    fn set_offset(&mut self, offset: u32) {
        self.offset = offset;
    }

    fn chunk_size(&self) -> u32 {
        self.chunk_size
    }

    fn set_chunk_size(&mut self, chunk_size: u32) {
        self.chunk_size = chunk_size;
    }

    fn get_count(&self) -> u32 {
        if !self.cache_initialized {
            0
        } else {
            self.query_count
        }
    }

    fn get_loaded_count(&self) -> u32 {
        if !self.cache_initialized {
            0
        } else {
            self.loaded_count
        }
    }

    fn get_maximum_count(&self) -> u32 {
        if !self.cache_initialized {
            0
        } else {
            self.maximum_count
        }
    }

    fn loading(&self) -> bool {
        !self.cache_initialized || !self.cache_valid
    }

    fn set_qml_initializing(&mut self, initializing: bool) {
        self.qml_initializing = initializing;
    }

    fn is_qml_initializing(&self) -> bool {
        self.qml_initializing
    }

    fn initialize_model(&mut self) -> bool {
        true
    }

    fn validate_cache(&mut self) {
        if self.cache_initialized || self.qml_initializing {
            return;
        }
        self.cache_initialized = true;
        self.cache_valid = true;
        self.recompute_counts();
    }

    fn reset_cache(&mut self) {
        self.cache_initialized = false;
        self.cache_valid = false;
        self.validate_cache();
    }

    fn invalidate_cache(&mut self) -> bool {
        if self.cache_initialized {
            self.cache_valid = false;
            true
        } else {
            self.validate_cache();
            false
        }
    }

    fn update_cache(&mut self) {
        if !self.cache_initialized {
            return;
        }
        self.recompute_counts();
    }

    fn role_names(&self) -> BTreeMap<i32, String> {
        self.roles.clone()
    }

    fn data(&self, index: &ModelIndex, role: i32) -> VlcValue {
        if !index.is_valid() || index.column() != 0 {
            return VlcValue::Void;
        }
        let visible_row = index.row() as usize;
        if visible_row >= self.get_count() as usize {
            return VlcValue::Void;
        }
        let actual_row = (self.offset as usize).saturating_add(visible_row);
        self.rows
            .get(actual_row)
            .and_then(|row_map| row_map.get(&role))
            .cloned()
            .unwrap_or(VlcValue::Void)
    }
}

/// Pure-Rust representation of `BaseModel` (`QAbstractListModel` + `QQmlParserStatus`).
pub struct BaseModel {
    d_ptr: Box<dyn BaseModelPrivate>,
    emitted_signals: Vec<BaseModelSignal>,
    listeners: Vec<BaseModelSignalListener>,
}

impl fmt::Debug for BaseModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BaseModel")
            .field("search_pattern", &self.d_ptr.search_pattern())
            .field("sort_order", &self.d_ptr.sort_order())
            .field("sort_criteria", &self.d_ptr.sort_criteria())
            .field("limit", &self.d_ptr.limit())
            .field("offset", &self.d_ptr.offset())
            .field("chunk_size", &self.d_ptr.chunk_size())
            .field("count", &self.d_ptr.get_count())
            .field("maximum_count", &self.d_ptr.get_maximum_count())
            .field("loading", &self.d_ptr.loading())
            .field("emitted_count", &self.emitted_signals.len())
            .finish()
    }
}

impl BaseModel {
    /// Constructs a `BaseModel` owning the given `BaseModelPrivate` implementation
    /// (mirrors `BaseModel::BaseModel(BaseModelPrivate* priv, QObject* parent = nullptr)`).
    pub fn new(priv_impl: Box<dyn BaseModelPrivate>) -> Self {
        Self {
            d_ptr: priv_impl,
            emitted_signals: Vec::new(),
            listeners: Vec::new(),
        }
    }

    /// Enforces `QML_UNCREATABLE("Base Model is uncreatable.")` when direct QML
    /// instantiation is attempted.
    pub fn try_create_qml_element() -> VlcResult<Self> {
        Err(VlcError::Unsupported(QML_UNCREATABLE_REASON.to_string()))
    }

    /// Connects a listener to observe emitted [`BaseModelSignal`] events.
    pub fn connect_signal(&mut self, listener: BaseModelSignalListener) {
        self.listeners.push(listener);
    }

    /// Returns the recorded history of emitted signals.
    pub fn emitted_signals(&self) -> &[BaseModelSignal] {
        &self.emitted_signals
    }

    /// Clears the recorded signal history.
    pub fn clear_emitted_signals(&mut self) {
        self.emitted_signals.clear();
    }

    /// Returns a shared reference to the underlying `BaseModelPrivate` (`d_ptr`).
    pub fn private(&self) -> &dyn BaseModelPrivate {
        self.d_ptr.as_ref()
    }

    /// Returns a mutable reference to the underlying `BaseModelPrivate` (`d_ptr`).
    pub fn private_mut(&mut self) -> &mut dyn BaseModelPrivate {
        self.d_ptr.as_mut()
    }

    /// Returns the current search filter string (`searchPattern()`).
    pub fn search_pattern(&self) -> &str {
        self.d_ptr.search_pattern()
    }

    /// Sets the search filter string (`setSearchPattern`), emitting `searchPatternChanged()`
    /// and resetting the cache if the effective value changed.
    pub fn set_search_pattern(&mut self, pattern: &str) {
        if pattern == self.d_ptr.search_pattern() {
            return;
        }
        self.d_ptr.set_search_pattern(pattern.to_string());
        self.emit(BaseModelSignal::SearchPatternChanged);
        self.reset_cache();
    }

    /// Returns the current sort order (`getSortOrder()`).
    pub fn get_sort_order(&self) -> SortOrder {
        self.d_ptr.sort_order()
    }

    /// Sets the sort order (`setSortOrder`), emitting `sortOrderChanged()`
    /// and resetting the cache if changed.
    pub fn set_sort_order(&mut self, order: SortOrder) {
        if self.d_ptr.sort_order() == order {
            return;
        }
        self.d_ptr.set_sort_order(order);
        self.emit(BaseModelSignal::SortOrderChanged);
        self.reset_cache();
    }

    /// Returns the current sort criteria string (`getSortCriteria()`).
    pub fn get_sort_criteria(&self) -> String {
        self.d_ptr.sort_criteria().to_string()
    }

    /// Sets the sort criteria (`setSortCriteria`), emitting `sortCriteriaChanged()`
    /// and resetting the cache if changed.
    pub fn set_sort_criteria(&mut self, criteria: &str) {
        if self.d_ptr.sort_criteria() == criteria {
            return;
        }
        self.d_ptr.set_sort_criteria(criteria.to_string());
        self.emit(BaseModelSignal::SortCriteriaChanged);
        self.reset_cache();
    }

    /// Resets the sort criteria to empty (`unsetSortCriteria()`).
    pub fn unset_sort_criteria(&mut self) {
        self.set_sort_criteria("");
    }

    /// Returns the maximum element limit (`getLimit()`, `0` means unlimited).
    pub fn get_limit(&self) -> u32 {
        self.d_ptr.limit()
    }

    /// Sets the element limit (`setLimit`), updating the cache and emitting `limitChanged()`.
    pub fn set_limit(&mut self, limit: u32) {
        if self.d_ptr.limit() == limit {
            return;
        }
        self.d_ptr.set_limit(limit);
        self.d_ptr.update_cache();
        self.emit(BaseModelSignal::LimitChanged);
    }

    /// Returns the starting element offset (`getOffset()`).
    pub fn get_offset(&self) -> u32 {
        self.d_ptr.offset()
    }

    /// Sets the starting element offset (`setOffset`), updating the cache and emitting `offsetChanged()`.
    pub fn set_offset(&mut self, offset: u32) {
        if self.d_ptr.offset() == offset {
            return;
        }
        self.d_ptr.set_offset(offset);
        self.d_ptr.update_cache();
        self.emit(BaseModelSignal::OffsetChanged);
    }

    /// Returns the cache chunk size (`getChunkSize()`).
    pub fn get_chunk_size(&self) -> u32 {
        self.d_ptr.chunk_size()
    }

    /// Sets the cache chunk size (`setChunkSize`), ignoring `0` or unchanged values.
    pub fn set_chunk_size(&mut self, chunk_size: u32) {
        if chunk_size == 0 || self.d_ptr.chunk_size() == chunk_size {
            return;
        }
        self.d_ptr.set_chunk_size(chunk_size);
        self.emit(BaseModelSignal::ChunkSizeChanged);
    }

    /// Returns the visible element count accounting for `limit` (`getCount()`).
    pub fn get_count(&self) -> u32 {
        self.d_ptr.get_count()
    }

    /// Returns the number of loaded elements (`getLoadedCount()`).
    pub fn get_loaded_count(&self) -> u32 {
        self.d_ptr.get_loaded_count()
    }

    /// Returns the total element count ignoring `limit` (`getMaximumCount()`).
    pub fn get_maximum_count(&self) -> u32 {
        self.d_ptr.get_maximum_count()
    }

    /// Returns `true` while model data is not yet available (`loading()`).
    pub fn loading(&self) -> bool {
        self.d_ptr.loading()
    }

    /// Returns a role-name-to-value map for row `idx` (`getDataAt(int idx)`).
    pub fn get_data_at_row(&self, idx: i32) -> BTreeMap<String, VlcValue> {
        self.get_data_at(&ModelIndex::from_row(idx))
    }

    /// Returns a role-name-to-value map for `index` (`getDataAt(const QModelIndex&)`).
    pub fn get_data_at(&self, index: &ModelIndex) -> BTreeMap<String, VlcValue> {
        let roles = self.d_ptr.role_names();
        let mut data_dict = BTreeMap::new();
        for (role, name) in roles {
            data_dict.insert(name, self.d_ptr.data(index, role));
        }
        data_dict
    }

    /// Returns the row count under `parent` (`rowCount`), or `0` when `parent` is valid.
    pub fn row_count(&self, parent: Option<&ModelIndex>) -> i32 {
        if let Some(idx) = parent {
            if idx.is_valid() {
                return 0;
            }
        }
        i32::try_from(self.d_ptr.get_count()).unwrap_or(i32::MAX)
    }

    /// QML parser hook invoked when component instantiation begins (`classBegin()`).
    pub fn class_begin(&mut self) {
        self.d_ptr.set_qml_initializing(true);
    }

    /// QML parser hook invoked when component instantiation finishes (`componentComplete()`).
    pub fn component_complete(&mut self) {
        self.d_ptr.set_qml_initializing(false);
        if self.d_ptr.initialize_model() {
            self.d_ptr.validate_cache();
        }
    }

    /// Forwards cache item updates (`onCacheDataChanged(int first, int last)`).
    pub fn on_cache_data_changed(&mut self, first: i32, last: i32) {
        self.emit(BaseModelSignal::DataChanged { first, last });
    }

    /// Forwards cache row insertion begins (`onCacheBeginInsertRows(int first, int last)`).
    pub fn on_cache_begin_insert_rows(&mut self, first: i32, last: i32) {
        self.emit(BaseModelSignal::BeginInsertRows { first, last });
    }

    /// Forwards cache row removal begins (`onCacheBeginRemoveRows(int first, int last)`).
    pub fn on_cache_begin_remove_rows(&mut self, first: i32, last: i32) {
        self.emit(BaseModelSignal::BeginRemoveRows { first, last });
    }

    /// Forwards cache row move begins (`onCacheBeginMoveRows(int first, int last, int destination)`).
    pub fn on_cache_begin_move_rows(&mut self, first: i32, last: i32, destination: i32) {
        self.emit(BaseModelSignal::BeginMoveRows {
            first,
            last,
            destination,
        });
    }

    /// Requests a model reset (`resetRequested()`).
    pub fn emit_reset_requested(&mut self) {
        self.emit(BaseModelSignal::ResetRequested);
    }

    /// Handles a model reset request by invalidating the cache (`onResetRequested()`).
    pub fn on_reset_requested(&mut self) {
        self.invalidate_cache();
    }

    /// Handles cache size updates (`onLocalSizeChanged(size_t queryCount, size_t maximumCount)`).
    pub fn on_local_size_changed(&mut self, query_count: usize, maximum_count: usize) {
        let qc = u32::try_from(query_count).unwrap_or(u32::MAX);
        let mc = u32::try_from(maximum_count).unwrap_or(u32::MAX);
        self.emit(BaseModelSignal::CountChanged(qc));
        self.emit(BaseModelSignal::MaximumCountChanged(mc));
        self.emit(BaseModelSignal::LoadingChanged);
    }

    /// Ensures the backing cache is initialized (`validateCache()`).
    pub fn validate_cache(&mut self) {
        self.d_ptr.validate_cache();
    }

    /// Resets and re-validates the backing cache (`resetCache()`).
    pub fn reset_cache(&mut self) {
        self.d_ptr.reset_cache();
    }

    /// Invalidates the backing cache and emits `loadingChanged()` if active (`invalidateCache()`).
    pub fn invalidate_cache(&mut self) {
        if self.d_ptr.invalidate_cache() {
            self.emit(BaseModelSignal::LoadingChanged);
        }
    }

    fn emit(&mut self, signal: BaseModelSignal) {
        for listener in &self.listeners {
            listener(&signal);
        }
        self.emitted_signals.push(signal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn make_sample_model() -> BaseModel {
        let mut state = BaseModelPrivateState::new();
        state.register_role(257, "title");
        state.register_role(258, "duration");
        let rows = (0_i64..5)
            .map(|i| {
                let mut m = HashMap::new();
                m.insert(257, VlcValue::String(format!("Track {i}")));
                m.insert(258, VlcValue::Int((i + 1) * 10));
                m
            })
            .collect();
        state.set_rows(rows);
        BaseModel::new(Box::new(state))
    }

    #[test]
    fn qml_metadata_and_uncreatable_guard() {
        assert_eq!(QML_ELEMENT, "BaseModel");
        assert_eq!(QML_UNCREATABLE_REASON, "Base Model is uncreatable.");
        assert_eq!(DEFAULT_CHUNK_SIZE, 100);
        assert_eq!(DEFAULT_LIMIT, 0);
        assert_eq!(DEFAULT_OFFSET, 0);

        let err = BaseModel::try_create_qml_element().unwrap_err();
        assert_eq!(
            err,
            VlcError::Unsupported("Base Model is uncreatable.".to_string())
        );
    }

    #[test]
    fn qml_lifecycle_delays_cache_until_component_complete() {
        let mut model = BaseModel::new(Box::new(BaseModelPrivateState::new()));
        assert!(model.loading());

        model.class_begin();
        assert!(model.private().is_qml_initializing());
        model.validate_cache();
        assert!(model.loading());

        model.component_complete();
        assert!(!model.private().is_qml_initializing());
        assert!(!model.loading());
    }

    #[test]
    fn properties_chunk_limit_offset_and_signals() {
        let mut model = make_sample_model();
        let observed = Arc::new(AtomicUsize::new(0));
        let observed_ref = Arc::clone(&observed);
        model.connect_signal(Arc::new(move |_| {
            observed_ref.fetch_add(1, Ordering::SeqCst);
        }));

        assert_eq!(model.get_count(), 5);
        assert_eq!(model.get_maximum_count(), 5);
        assert_eq!(model.row_count(None), 5);
        assert_eq!(model.row_count(Some(&ModelIndex::from_row(0))), 0);

        model.set_offset(1);
        model.set_limit(2);
        assert_eq!(model.get_count(), 2);
        assert_eq!(model.get_maximum_count(), 5);

        let row0 = model.get_data_at_row(0);
        assert_eq!(row0.get("title"), Some(&VlcValue::String("Track 1".to_string())));
        assert_eq!(row0.get("duration"), Some(&VlcValue::Int(20)));
        assert_eq!(model.get_loaded_count(), 2);
        assert_eq!(
            model.get_data_at(&ModelIndex::invalid()).get("title"),
            Some(&VlcValue::Void)
        );
        assert_eq!(
            model.get_data_at_row(99).get("title"),
            Some(&VlcValue::Void)
        );

        // chunkSize == 0 is ignored per base_model.cpp
        model.set_chunk_size(0);
        assert_eq!(model.get_chunk_size(), 100);
        model.set_chunk_size(250);
        assert_eq!(model.get_chunk_size(), 250);

        model.set_search_pattern("Track");
        model.set_sort_order(SortOrder::DescendingOrder);
        model.set_sort_criteria("title");
        model.unset_sort_criteria();

        assert_eq!(observed.load(Ordering::SeqCst), 7);
        assert_eq!(
            model.emitted_signals(),
            &[
                BaseModelSignal::OffsetChanged,
                BaseModelSignal::LimitChanged,
                BaseModelSignal::ChunkSizeChanged,
                BaseModelSignal::SearchPatternChanged,
                BaseModelSignal::SortOrderChanged,
                BaseModelSignal::SortCriteriaChanged,
                BaseModelSignal::SortCriteriaChanged,
            ]
        );
    }

    #[test]
    fn cache_callbacks_and_invalidation() {
        let mut model = make_sample_model();
        model.on_cache_data_changed(0, 2);
        model.on_cache_begin_insert_rows(3, 4);
        model.on_cache_begin_remove_rows(1, 1);
        model.on_cache_begin_move_rows(0, 1, 3);
        model.on_local_size_changed(2, 10);
        model.on_reset_requested();
        assert!(model.loading());

        assert_eq!(
            model.emitted_signals(),
            &[
                BaseModelSignal::DataChanged { first: 0, last: 2 },
                BaseModelSignal::BeginInsertRows { first: 3, last: 4 },
                BaseModelSignal::BeginRemoveRows { first: 1, last: 1 },
                BaseModelSignal::BeginMoveRows {
                    first: 0,
                    last: 1,
                    destination: 3
                },
                BaseModelSignal::CountChanged(2),
                BaseModelSignal::MaximumCountChanged(10),
                BaseModelSignal::LoadingChanged,
                BaseModelSignal::LoadingChanged,
            ]
        );
    }
}
