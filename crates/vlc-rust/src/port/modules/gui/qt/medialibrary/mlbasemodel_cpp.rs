//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlbasemodel.cpp`
//! (with its supporting declarations from `mlbasemodel.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlbasemodel.cpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::prelude::*;

/// Sentinel value indicating an uninitialized list-cache count (`MLListCache::COUNT_UNINITIALIZED`).
pub const COUNT_UNINITIALIZED: isize = -1;

/// Invalid media library item identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Maximum index gap coalesced into a single media-library batch range query
/// (`MAX_DIFFERENCE` in `MLListCacheLoader::loadItemsTask`).
pub const LOAD_ITEMS_MAX_DIFFERENCE: i32 = 4;

/// Default page chunk size for `MLListCache` / `BaseModelPrivate`.
pub const DEFAULT_CHUNK_SIZE: usize = 100;

/// Maximum fetch iterations allowed when resolving an item index synchronously
/// to guard against misbehaving loaders.
const MAX_FETCH_INDEX_STEPS: usize = 10_000;

/// Parent container type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

impl MlParentType {
    /// Returns the upstream string token used in `MLItemId::toString()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        }
    }

    /// Parses a parent type token matching `ml_parent_map` in `mlqmltypes.hpp`.
    pub fn from_token(token: &str) -> Self {
        match token.trim() {
            "VLC_ML_PARENT_ALBUM" => Self::Album,
            "VLC_ML_PARENT_ARTIST" => Self::Artist,
            "VLC_ML_PARENT_SHOW" => Self::Show,
            "VLC_ML_PARENT_GENRE" => Self::Genre,
            "VLC_ML_PARENT_GROUP" => Self::Group,
            "VLC_ML_PARENT_FOLDER" => Self::Folder,
            "VLC_ML_PARENT_PLAYLIST" => Self::Playlist,
            _ => Self::Unknown,
        }
    }
}

/// Media library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn invalid() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: MlParentType::Unknown,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }

    /// Formats the ID as `"<TYPE> - <id>"` matching `MLItemId::toString()`.
    pub fn to_formatted_string(self) -> String {
        format!("{} - {}", self.parent_type.as_str(), self.id)
    }

    /// Parses `"<TYPE> - <id>"` matching `MLItemId::fromString()`.
    pub fn from_formatted_string(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(raw_type) = parts.next() else {
            return Self::invalid();
        };
        let Some(raw_id) = parts.next() else {
            return Self::invalid();
        };
        if parts.next().is_some() {
            return Self::invalid();
        }
        let Ok(item_id) = raw_id.trim().parse::<i64>() else {
            return Self::invalid();
        };
        Self {
            id: item_id,
            parent_type: MlParentType::from_token(raw_type),
        }
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_str(), self.id)
    }
}

impl Ord for MlItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id
            .cmp(&other.id)
            .then_with(|| self.parent_type.cmp(&other.parent_type))
    }
}

impl PartialOrd for MlItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Sort direction (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Media library sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    FileCount,
    NbVideo,
    NbAudio,
    NbMedia,
    TrackNumber,
    Artist,
    Album,
    PlayCount,
    LastPlayedDate,
    Custom(i32),
}

/// Media library query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub psz_pattern: Option<String>,
    pub i_nb_results: usize,
    pub i_offset: usize,
    pub i_sort: MlSortingCriteria,
    pub b_desc: bool,
    pub b_favorite_only: bool,
}

impl MlQueryParams {
    /// Creates default query parameters (`vlc_ml_query_params_create()`).
    pub fn create() -> Self {
        Self::default()
    }
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailSize {
    #[default]
    Thumbnail,
    Banner,
}

/// Media library event (`MLEvent` / `vlc_ml_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    BackgroundIdleChanged {
        b_idle: bool,
    },
    MediaThumbnailGenerated {
        i_media_id: i64,
        i_size: MlThumbnailSize,
        b_success: bool,
        i_status: MlThumbnailStatus,
        psz_mrl: Option<String>,
    },
    MediaAdded {
        i_entity_id: i64,
    },
    MediaUpdated {
        i_entity_id: i64,
    },
    MediaDeleted {
        i_entity_id: i64,
    },
    Other {
        i_type: i32,
    },
}

/// Polymorphic item stored in `MLBaseModel` (`MLItem`).
pub trait MlItem: fmt::Debug + Send + Sync {
    /// Returns the item's unique media-library identifier (`MLItem::getId()`).
    fn id(&self) -> MlItemId;

    /// Returns a role value when accessed directly on the item.
    fn role_value(&self, _role: i32) -> Option<VlcValue> {
        None
    }

    /// Downcasting hook for concrete model implementations.
    fn as_any(&self) -> &dyn Any;
}

/// Concrete `MlItem` implementation carrying an ID and role properties.
#[derive(Debug, Clone, PartialEq)]
pub struct BasicMlItem {
    pub item_id: MlItemId,
    pub roles: HashMap<i32, VlcValue>,
}

impl BasicMlItem {
    pub fn new(item_id: MlItemId) -> Self {
        Self {
            item_id,
            roles: HashMap::new(),
        }
    }

    pub fn with_role(mut self, role: i32, value: VlcValue) -> Self {
        self.roles.insert(role, value);
        self
    }
}

impl MlItem for BasicMlItem {
    fn id(&self) -> MlItemId {
        self.item_id
    }

    fn role_value(&self, role: i32) -> Option<VlcValue> {
        self.roles.get(&role).cloned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Item comparison specialization matching `MLListCache::compareItems`.
pub fn compare_ml_items(a: &dyn MlItem, b: &dyn MlItem) -> bool {
    a.id() == b.id()
}

/// Shared parameters for `MLListCacheLoader::MLOp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlOpParams {
    pub parent: MlItemId,
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
}

impl MlOpParams {
    pub fn new(
        parent_id: MlItemId,
        search_pattern: Option<String>,
        sort: MlSortingCriteria,
        sort_desc: bool,
        fav_only: bool,
    ) -> Self {
        Self {
            parent: parent_id,
            search_pattern,
            sort,
            sort_desc,
            favorite_only: fav_only,
        }
    }

    /// Builds `MlQueryParams` matching `MLListCacheLoader::MLOp::getQueryParams`.
    pub fn get_query_params(&self, offset: usize, limit: usize) -> MlQueryParams {
        let mut params = MlQueryParams::create();
        if let Some(pattern) = &self.search_pattern {
            params.psz_pattern = Some(pattern.clone());
        }
        params.i_nb_results = limit;
        params.i_offset = offset;
        params.i_sort = self.sort;
        params.b_desc = self.sort_desc;
        params.b_favorite_only = self.favorite_only;
        params
    }
}

/// Backend operation contract (`MLListCacheLoader::MLOp`).
pub trait MlOp: Send + Sync {
    fn op_params(&self) -> &MlOpParams;

    fn get_query_params(&self, offset: usize, limit: usize) -> MlQueryParams {
        self.op_params().get_query_params(offset, limit)
    }

    fn load_item_by_id(&self, item_id: MlItemId) -> Option<Box<dyn MlItem>>;
    fn count(&self, query_params: &MlQueryParams) -> usize;
    fn load(&self, query_params: &MlQueryParams) -> Vec<Option<Box<dyn MlItem>>>;
}

/// Abstract media-library backend bridge (`MediaLib*` surface used by `MLBaseModel`).
pub trait MediaLibBackend: Send + Sync {
    fn backend_id(&self) -> usize;
    fn idle(&self) -> bool;
    fn register_event_listener(&mut self) -> u64;
    fn unregister_event_listener(&mut self, handle: u64);
    fn add_and_play(&mut self, ids: &[MlItemId], options: &[String]) -> VlcResult<()>;
    fn next_task_id(&mut self) -> u64;
    fn cancel_ml_task(&mut self, task_id: u64);
}

/// In-memory `MediaLibBackend` implementation for standalone usage and verification.
#[derive(Debug, Default)]
pub struct InMemoryMediaLib {
    pub is_idle: bool,
    pub next_handle: u64,
    pub active_handles: Vec<u64>,
    pub next_task: u64,
    pub cancelled_tasks: Vec<u64>,
    pub played_batches: Vec<(Vec<MlItemId>, Vec<String>)>,
}

impl InMemoryMediaLib {
    pub fn new(idle: bool) -> Self {
        Self {
            is_idle: idle,
            next_handle: 1,
            active_handles: Vec::new(),
            next_task: 1,
            cancelled_tasks: Vec::new(),
            played_batches: Vec::new(),
        }
    }
}

impl MediaLibBackend for InMemoryMediaLib {
    fn backend_id(&self) -> usize {
        self as *const Self as usize
    }

    fn idle(&self) -> bool {
        self.is_idle
    }

    fn register_event_listener(&mut self) -> u64 {
        let h = self.next_handle;
        self.next_handle = self.next_handle.saturating_add(1);
        self.active_handles.push(h);
        h
    }

    fn unregister_event_listener(&mut self, handle: u64) {
        self.active_handles.retain(|&h| h != handle);
    }

    fn add_and_play(&mut self, ids: &[MlItemId], options: &[String]) -> VlcResult<()> {
        self.played_batches
            .push((ids.to_vec(), options.to_vec()));
        Ok(())
    }

    fn next_task_id(&mut self) -> u64 {
        let id = self.next_task;
        self.next_task = self.next_task.saturating_add(1);
        id
    }

    fn cancel_ml_task(&mut self, task_id: u64) {
        self.cancelled_tasks.push(task_id);
    }
}

/// Inclusive index range used when coalescing sparse item loads in `loadItemsTask`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct IndexRange {
    low: i32,
    high: i32,
}

/// Media-library list cache loader (`MLListCacheLoader`).
pub struct MlListCacheLoader {
    op: Box<dyn MlOp>,
    cancelled_tasks: Vec<u64>,
}

impl fmt::Debug for MlListCacheLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MlListCacheLoader")
            .field("op_params", self.op.op_params())
            .field("cancelled_tasks", &self.cancelled_tasks)
            .finish()
    }
}

impl MlListCacheLoader {
    pub fn new(op: Box<dyn MlOp>) -> Self {
        Self {
            op,
            cancelled_tasks: Vec::new(),
        }
    }

    pub fn op(&self) -> &dyn MlOp {
        self.op.as_ref()
    }

    /// Cancels a queued task (`MLListCacheLoader::cancelTask`).
    pub fn cancel_task<'a>(
        &mut self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
        task_id: u64,
    ) {
        self.cancelled_tasks.push(task_id);
        if let Some(ml) = media_lib {
            ml.cancel_ml_task(task_id);
        }
    }

    /// Counts items matching the configured operation (`MLListCacheLoader::countTask`).
    pub fn count_task<'a>(
        &self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
    ) -> (u64, usize) {
        let task_id = media_lib.map_or(0, MediaLibBackend::next_task_id);
        let query = self.op.get_query_params(0, 0);
        let count = self.op.count(&query);
        (task_id, count)
    }

    /// Loads a slice of items (`MLListCacheLoader::loadTask`).
    pub fn load_task<'a>(
        &self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
        offset: usize,
        limit: usize,
    ) -> (u64, Vec<Option<Box<dyn MlItem>>>) {
        let task_id = media_lib.map_or(0, MediaLibBackend::next_task_id);
        let query = self.op.get_query_params(offset, limit);
        let list = self.op.load(&query);
        (task_id, list)
    }

    /// Counts total items and loads a slice (`MLListCacheLoader::countAndLoadTask`).
    pub fn count_and_load_task<'a>(
        &self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
        offset: usize,
        limit: usize,
    ) -> (u64, usize, Vec<Option<Box<dyn MlItem>>>) {
        let task_id = media_lib.map_or(0, MediaLibBackend::next_task_id);
        let query = self.op.get_query_params(offset, limit);
        let list = self.op.load(&query);
        let maximum_count = self.op.count(&query);
        (task_id, maximum_count, list)
    }

    /// Loads arbitrary row `indexes` by sorting and coalescing nearby indices within
    /// `LOAD_ITEMS_MAX_DIFFERENCE` (4), preserving the caller's original `indexes` order
    /// (`MLListCacheLoader::loadItemsTask`).
    pub fn load_items_task<'a>(
        &self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
        offset: usize,
        indexes: &[i32],
    ) -> (u64, Vec<Option<Box<dyn MlItem>>>) {
        let task_id = media_lib.map_or(0, MediaLibBackend::next_task_id);
        if indexes.is_empty() {
            return (task_id, Vec::new());
        }

        let mut sorted_indexes: Vec<i32> = indexes.iter().copied().filter(|&i| i >= 0).collect();
        if sorted_indexes.is_empty() {
            let mut items = Vec::with_capacity(indexes.len());
            items.resize_with(indexes.len(), || None);
            return (task_id, items);
        }
        sorted_indexes.sort_unstable();

        let mut ranges: Vec<IndexRange> = Vec::new();
        ranges.push(IndexRange {
            low: sorted_indexes[0],
            high: sorted_indexes[0],
        });

        for &index in &sorted_indexes {
            if let Some(last) = ranges.last_mut() {
                if index.saturating_sub(last.high) < LOAD_ITEMS_MAX_DIFFERENCE {
                    last.high = index;
                } else {
                    ranges.push(IndexRange {
                        low: index,
                        high: index,
                    });
                }
            }
        }

        let mut result_items: Vec<Option<Box<dyn MlItem>>> = Vec::with_capacity(indexes.len());
        result_items.resize_with(indexes.len(), || None);

        let mut query_param = self.op.get_query_params(0, 0);
        for range in ranges {
            let low_usize = range.low as usize;
            let range_len = (range.high - range.low + 1) as usize;
            query_param.i_offset = offset.saturating_add(low_usize);
            query_param.i_nb_results = range_len;

            let mut data = self.op.load(&query_param);
            for (i, &target_index) in indexes.iter().enumerate() {
                if target_index >= range.low && target_index <= range.high {
                    let rel = (target_index - range.low) as usize;
                    if let Some(slot) = data.get_mut(rel) {
                        if let Some(item) = slot.take() {
                            result_items[i] = Some(item);
                        }
                    }
                }
            }
        }

        (task_id, result_items)
    }

    /// Loads a single item by its `MlItemId` (`MLListCacheLoader::loadItemByIdTask`).
    pub fn load_item_by_id_task<'a>(
        &self,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
        item_id: MlItemId,
    ) -> (u64, Option<Box<dyn MlItem>>) {
        let task_id = media_lib.map_or(0, MediaLibBackend::next_task_id);
        let item = self.op.load_item_by_id(item_id);
        (task_id, item)
    }
}

/// Notifications emitted by `MlListCache` / `MlBaseModel` state transitions.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    ParentIdChanged,
    MlChanged,
    FavoriteOnlyChanged,
    LoadingChanged,
    SortOrderChanged,
    SortCriteriaChanged,
    CountChanged(usize),
    MaximumCountChanged(usize),
    ResetRequested,
    ModelReset,
    LocalDataChanged { first: usize, last: usize },
    RowsInserted { first: usize, last: usize },
    RowsRemoved { first: usize, last: usize },
    RowsMoved { first: usize, last: usize, to: usize },
    ThumbnailUpdated {
        row: usize,
        item_id: MlItemId,
        mrl: String,
        status: MlThumbnailStatus,
    },
}

/// Chunked item cache matching `MLListCache = ListCache<std::unique_ptr<MLItem>>`.
#[derive(Debug)]
pub struct MlListCache {
    limit: usize,
    offset: usize,
    chunk_size: usize,
    query_count: isize,
    maximum_count: isize,
    items: Vec<Option<Box<dyn MlItem>>>,
    pending_signals: Vec<ModelSignal>,
}

impl MlListCache {
    pub fn new(limit: usize, offset: usize, chunk_size: usize) -> Self {
        Self {
            limit,
            offset,
            chunk_size: chunk_size.max(1),
            query_count: COUNT_UNINITIALIZED,
            maximum_count: COUNT_UNINITIALIZED,
            items: Vec::new(),
            pending_signals: Vec::new(),
        }
    }

    pub fn query_count(&self) -> isize {
        self.query_count
    }

    pub fn maximum_count(&self) -> isize {
        self.maximum_count
    }

    pub fn loaded_count(&self) -> isize {
        if self.query_count == COUNT_UNINITIALIZED {
            COUNT_UNINITIALIZED
        } else {
            self.items.len() as isize
        }
    }

    pub fn take_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.pending_signals)
    }

    /// Initializes the cache counts and loads the initial chunk (`initCount()`).
    pub fn init_count<'a>(
        &mut self,
        loader: &MlListCacheLoader,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
    ) {
        let (_task_id, max_count, first_chunk) =
            loader.count_and_load_task(media_lib, self.offset, self.chunk_size);
        let available = max_count.saturating_sub(self.offset);
        let effective_query_count = if self.limit == 0 {
            available
        } else {
            available.min(self.limit)
        };

        self.maximum_count = max_count as isize;
        self.query_count = effective_query_count as isize;
        self.items = first_chunk;
        if self.items.len() > effective_query_count {
            self.items.truncate(effective_query_count);
        }
        self.pending_signals.push(ModelSignal::CountChanged(effective_query_count));
        self.pending_signals.push(ModelSignal::MaximumCountChanged(max_count));
        self.pending_signals.push(ModelSignal::LoadingChanged);
    }

    /// Ensures items up to `index` are requested/loaded (`refer()`).
    pub fn refer<'a>(
        &mut self,
        index: usize,
        loader: &MlListCacheLoader,
        mut media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
    ) {
        if self.query_count <= 0 {
            return;
        }
        let query_total = self.query_count as usize;
        if index >= query_total {
            return;
        }
        while self.items.len() <= index && self.items.len() < query_total {
            let loaded = self.items.len();
            let remaining = query_total - loaded;
            let to_load = remaining.min(self.chunk_size);
            let ml_ref = media_lib.as_deref_mut();
            let (_task_id, mut chunk) = loader.load_task(ml_ref, self.offset + loaded, to_load);
            if chunk.is_empty() {
                break;
            }
            let prev_len = self.items.len();
            self.items.append(&mut chunk);
            if self.items.len() > query_total {
                self.items.truncate(query_total);
            }
            if self.items.len() > prev_len {
                self.pending_signals.push(ModelSignal::LocalDataChanged {
                    first: prev_len,
                    last: self.items.len() - 1,
                });
            }
        }
    }

    /// Fetches the next chunk of items (`fetchMore()`). Returns `true` if new items were loaded.
    pub fn fetch_more<'a>(
        &mut self,
        loader: &MlListCacheLoader,
        media_lib: Option<&mut (dyn MediaLibBackend + 'a)>,
    ) -> bool {
        if self.query_count <= 0 {
            return false;
        }
        let query_total = self.query_count as usize;
        let loaded = self.items.len();
        if loaded >= query_total {
            return false;
        }
        let remaining = query_total - loaded;
        let to_load = remaining.min(self.chunk_size);
        let (_task_id, mut chunk) = loader.load_task(media_lib, self.offset + loaded, to_load);
        if chunk.is_empty() {
            return false;
        }
        let prev_len = self.items.len();
        self.items.append(&mut chunk);
        if self.items.len() > query_total {
            self.items.truncate(query_total);
        }
        if self.items.len() > prev_len {
            self.pending_signals.push(ModelSignal::LocalDataChanged {
                first: prev_len,
                last: self.items.len() - 1,
            });
            true
        } else {
            false
        }
    }

    /// Returns the cached item at `index` (`ListCache::get`).
    pub fn get(&self, index: usize) -> Option<&dyn MlItem> {
        self.items.get(index).and_then(|opt| opt.as_deref())
    }

    /// Finds the first cached item satisfying `predicate` (`ListCache::find`).
    pub fn find<F>(&self, mut predicate: F) -> Option<(usize, &dyn MlItem)>
    where
        F: FnMut(&dyn MlItem) -> bool,
    {
        for (idx, entry) in self.items.iter().enumerate() {
            if let Some(item) = entry.as_deref() {
                if predicate(item) {
                    return Some((idx, item));
                }
            }
        }
        None
    }

    /// Deletes the first item matching `predicate` and adjusts counts (`ListCache::deleteItem`).
    pub fn delete_item<F>(&mut self, mut predicate: F) -> isize
    where
        F: FnMut(&dyn MlItem) -> bool,
    {
        let pos = self
            .items
            .iter()
            .position(|entry| entry.as_deref().is_some_and(|item| predicate(item)));
        let Some(idx) = pos else {
            return -1;
        };

        self.items.remove(idx);
        if self.query_count > 0 {
            self.query_count -= 1;
        }
        if self.maximum_count > 0 {
            self.maximum_count -= 1;
        }
        self.pending_signals.push(ModelSignal::RowsRemoved {
            first: idx,
            last: idx,
        });
        idx as isize
    }

    /// Inserts an item at `position` (`ListCache::insertItem`).
    pub fn insert_item(&mut self, item: Box<dyn MlItem>, position: i32) {
        let pos = if position < 0 {
            0
        } else {
            (position as usize).min(self.items.len())
        };
        self.items.insert(pos, Some(item));
        if self.query_count == COUNT_UNINITIALIZED {
            self.query_count = 1;
        } else {
            self.query_count += 1;
        }
        if self.maximum_count == COUNT_UNINITIALIZED {
            self.maximum_count = 1;
        } else {
            self.maximum_count += 1;
        }
        self.pending_signals.push(ModelSignal::RowsInserted {
            first: pos,
            last: pos,
        });
    }

    /// Inserts a batch of items starting at `position` (`ListCache::insertItemList`).
    pub fn insert_item_list(&mut self, items: Vec<Box<dyn MlItem>>, position: i32) {
        if items.is_empty() {
            return;
        }
        let pos = if position < 0 {
            0
        } else {
            (position as usize).min(self.items.len())
        };
        let count = items.len();
        let wrapped: Vec<Option<Box<dyn MlItem>>> = items.into_iter().map(Some).collect();
        self.items.splice(pos..pos, wrapped);

        if self.query_count == COUNT_UNINITIALIZED {
            self.query_count = count as isize;
        } else {
            self.query_count += count as isize;
        }
        if self.maximum_count == COUNT_UNINITIALIZED {
            self.maximum_count = count as isize;
        } else {
            self.maximum_count += count as isize;
        }
        self.pending_signals.push(ModelSignal::RowsInserted {
            first: pos,
            last: pos + count - 1,
        });
    }

    /// Moves inclusive range `[first, last]` to destination index `to` (`ListCache::moveRange`).
    pub fn move_range(&mut self, first: i32, last: i32, to: i32) {
        if first < 0 || last < first || to < 0 {
            return;
        }
        let first_u = first as usize;
        let last_u = last as usize;
        let to_u = to as usize;
        if last_u >= self.items.len() || to_u > self.items.len() {
            return;
        }
        if to_u >= first_u && to_u <= last_u + 1 {
            return;
        }

        let moved: Vec<Option<Box<dyn MlItem>>> = self.items.drain(first_u..=last_u).collect();
        let count = moved.len();
        let insert_at = if to_u > last_u {
            to_u.saturating_sub(count)
        } else {
            to_u
        };
        let insert_at = insert_at.min(self.items.len());
        self.items.splice(insert_at..insert_at, moved);
        self.pending_signals.push(ModelSignal::RowsMoved {
            first: first_u,
            last: last_u,
            to: to_u,
        });
    }

    /// Deletes inclusive range `[first, last]` (`ListCache::deleteRange`).
    pub fn delete_range(&mut self, first: i32, last: i32) {
        if first < 0 || last < first {
            return;
        }
        let first_u = first as usize;
        let last_u = last as usize;
        if last_u >= self.items.len() {
            return;
        }
        let removed = last_u - first_u + 1;
        self.items.drain(first_u..=last_u);
        if self.query_count >= removed as isize {
            self.query_count -= removed as isize;
        } else if self.query_count > 0 {
            self.query_count = 0;
        }
        if self.maximum_count >= removed as isize {
            self.maximum_count -= removed as isize;
        } else if self.maximum_count > 0 {
            self.maximum_count = 0;
        }
        self.pending_signals.push(ModelSignal::RowsRemoved {
            first: first_u,
            last: last_u,
        });
    }
}

/// Specialization / delegate hooks implemented by concrete subclasses of `MLBaseModel`.
pub trait MlBaseModelDelegate: Send + Sync {
    /// Returns the role name mapping (`QAbstractItemModel::roleNames()`).
    fn role_names(&self) -> HashMap<i32, String>;

    /// Extracts role data for a specific item (`MLBaseModel::itemRoleData`).
    fn item_role_data(&self, item: &dyn MlItem, role: i32) -> Option<VlcValue>;

    /// Creates a new `MlListCacheLoader` (`MLBaseModel::createMLLoader`).
    fn create_ml_loader(&self, snapshot: &MlModelSnapshot) -> MlListCacheLoader;

    /// Maps a column/criteria name to a `MlSortingCriteria` (`MLBaseModel::nameToCriteria`).
    fn name_to_criteria(&self, _name: &str) -> MlSortingCriteria {
        MlSortingCriteria::Default
    }

    /// Invoked when a cached item's thumbnail is updated (`MLBaseModel::thumbnailUpdated`).
    fn on_thumbnail_updated(
        &mut self,
        _row: usize,
        _item: &dyn MlItem,
        _mrl: &str,
        _status: MlThumbnailStatus,
    ) {
    }
}

/// Immutable snapshot of `MLBaseModel` state passed to `create_ml_loader`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlModelSnapshot {
    pub parent: MlItemId,
    pub search_pattern: Option<String>,
    pub sort_criteria_name: String,
    pub sort_criteria: MlSortingCriteria,
    pub sort_order: SortOrder,
    pub favorite_only: bool,
    pub limit: usize,
    pub offset: usize,
    pub chunk_size: usize,
}

/// Private state mirroring `MLBaseModelPrivate` + `BaseModelPrivateT`.
#[derive(Debug)]
pub struct MlBaseModelPrivate {
    pub search_pattern: String,
    pub sort_order: SortOrder,
    pub sort_criteria: String,
    pub limit: usize,
    pub offset: usize,
    pub chunk_size: usize,
    pub qml_initializing: bool,
    pub cache: Option<MlListCache>,
}

impl Default for MlBaseModelPrivate {
    fn default() -> Self {
        Self {
            search_pattern: String::new(),
            sort_order: SortOrder::Ascending,
            sort_criteria: String::new(),
            limit: 0,
            offset: 0,
            chunk_size: DEFAULT_CHUNK_SIZE,
            qml_initializing: false,
            cache: None,
        }
    }
}

impl MlBaseModelPrivate {
    pub fn cachable(&self, has_media_lib: bool) -> bool {
        !self.qml_initializing && has_media_lib
    }

    pub fn loading(&self, has_media_lib: bool) -> bool {
        if !has_media_lib {
            return true;
        }
        match &self.cache {
            Some(c) => c.query_count() == COUNT_UNINITIALIZED,
            None => true,
        }
    }

    pub fn get_count(&self) -> usize {
        match &self.cache {
            Some(c) if c.query_count() != COUNT_UNINITIALIZED => c.query_count().max(0) as usize,
            _ => 0,
        }
    }

    pub fn get_loaded_count(&self) -> usize {
        match &self.cache {
            Some(c) if c.loaded_count() != COUNT_UNINITIALIZED => c.loaded_count().max(0) as usize,
            _ => 0,
        }
    }

    pub fn get_maximum_count(&self) -> usize {
        match &self.cache {
            Some(c) if c.maximum_count() != COUNT_UNINITIALIZED => {
                c.maximum_count().max(0) as usize
            }
            _ => 0,
        }
    }

    /// Converts an `MlItem` to a dictionary of role names -> `VlcValue` (`itemToJSValue`).
    pub fn item_to_js_value(
        &self,
        item: Option<&dyn MlItem>,
        delegate: &dyn MlBaseModelDelegate,
    ) -> Option<BTreeMap<String, VlcValue>> {
        let item = item?;
        let roles = delegate.role_names();
        let mut dict = BTreeMap::new();
        for (role_id, role_name) in roles {
            if let Some(val) = delegate.item_role_data(item, role_id) {
                dict.insert(role_name, val);
            }
        }
        Some(dict)
    }
}

/// Pure-Rust port of `MLBaseModel`.
pub struct MlBaseModel<B: MediaLibBackend, D: MlBaseModelDelegate> {
    pub d: MlBaseModelPrivate,
    pub parent: MlItemId,
    pub media_lib: Option<B>,
    pub favorite_only: bool,
    pub ml_sorting_criteria: MlSortingCriteria,
    pub ml_event_handle: Option<u64>,
    pub need_reset: bool,
    pub item_loader: Option<MlListCacheLoader>,
    pub delegate: D,
    pub signals: Vec<ModelSignal>,
}

impl<B: MediaLibBackend, D: MlBaseModelDelegate> Drop for MlBaseModel<B, D> {
    fn drop(&mut self) {
        if let (Some(ml), Some(handle)) = (self.media_lib.as_mut(), self.ml_event_handle.take()) {
            ml.unregister_event_listener(handle);
        }
    }
}

impl<B: MediaLibBackend, D: MlBaseModelDelegate> MlBaseModel<B, D> {
    /// Creates a new `MlBaseModel` (`MLBaseModel::MLBaseModel`).
    pub fn new(delegate: D) -> Self {
        Self {
            d: MlBaseModelPrivate::default(),
            parent: MlItemId::invalid(),
            media_lib: None,
            favorite_only: false,
            ml_sorting_criteria: MlSortingCriteria::Default,
            ml_event_handle: None,
            need_reset: false,
            item_loader: None,
            delegate,
            signals: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> MlModelSnapshot {
        let criteria = self.get_ml_sorting_criteria();
        MlModelSnapshot {
            parent: self.parent,
            search_pattern: if self.d.search_pattern.is_empty() {
                None
            } else {
                Some(self.d.search_pattern.clone())
            },
            sort_criteria_name: self.d.sort_criteria.clone(),
            sort_criteria: criteria,
            sort_order: self.d.sort_order,
            favorite_only: self.favorite_only,
            limit: self.d.limit,
            offset: self.d.offset,
            chunk_size: self.d.chunk_size,
        }
    }

    pub fn create_ml_loader(&self) -> MlListCacheLoader {
        self.delegate.create_ml_loader(&self.snapshot())
    }

    fn drain_cache_signals(&mut self) {
        if let Some(cache) = self.d.cache.as_mut() {
            self.signals.extend(cache.take_signals());
        }
    }

    /// Validates and populates the cache (`MLBaseModelPrivate::validateCache`).
    pub fn validate_cache(&mut self) {
        // Cancel queued ML item-loader operations as in `q->m_itemLoader = nullptr;`
        self.item_loader = None;

        if !self.d.cachable(self.media_lib.is_some()) {
            return;
        }
        let loader = self.create_ml_loader();
        let mut cache = MlListCache::new(self.d.limit, self.d.offset, self.d.chunk_size);
        let media_lib = self.media_lib.as_mut().map(|ml| ml as &mut dyn MediaLibBackend);
        cache.init_count(&loader, media_lib);
        self.item_loader = Some(loader);
        self.d.cache = Some(cache);
        self.drain_cache_signals();
    }

    /// Resets and re-validates the cache (`BaseModel::resetCache`).
    pub fn reset_cache(&mut self) {
        self.d.cache = None;
        self.signals.push(ModelSignal::ModelReset);
        self.validate_cache();
    }

    /// Invalidates the cache (`BaseModel::invalidateCache`).
    pub fn invalidate_cache(&mut self) {
        if self.d.cache.is_some() {
            self.signals.push(ModelSignal::LoadingChanged);
            self.reset_cache();
        } else {
            self.validate_cache();
        }
    }

    /// Handles `resetRequested` (`BaseModel::onResetRequested`).
    pub fn on_reset_requested(&mut self) {
        self.reset_cache();
    }

    /// Initializes the model once QML initialization completes and `media_lib` is set
    /// (`MLBaseModelPrivate::initializeModel`).
    pub fn initialize_model(&mut self) -> bool {
        if self.d.qml_initializing {
            return false;
        }
        let Some(ml) = self.media_lib.as_mut() else {
            return false;
        };
        if self.ml_event_handle.is_none() {
            self.ml_event_handle = Some(ml.register_event_listener());
        }
        self.invalidate_cache();
        true
    }

    /// Updates sort criteria and order (`MLBaseModel::sortByColumn`).
    pub fn sort_by_column(&mut self, criteria: &str, order: SortOrder) {
        if self.d.sort_order == order && self.d.sort_criteria == criteria {
            return;
        }
        self.d.sort_order = order;
        self.d.sort_criteria = criteria.to_owned();
        self.signals.push(ModelSignal::SortOrderChanged);
        self.signals.push(ModelSignal::SortCriteriaChanged);
        self.reset_cache();
    }

    /// Loads items at `indexes` via `m_itemLoader` (`MLBaseModel::loadItems`).
    pub fn load_items(&mut self, indexes: &[i32]) -> (u64, Vec<Option<Box<dyn MlItem>>>) {
        if self.item_loader.is_none() {
            self.item_loader = Some(self.create_ml_loader());
        }
        let offset = self.d.offset;
        let loader = self.item_loader.as_ref().expect("item_loader initialized");
        let ml_ref = self.media_lib.as_mut().map(|ml| ml as &mut dyn MediaLibBackend);
        loader.load_items_task(ml_ref, offset, indexes)
    }

    /// Returns role dictionaries for the requested rows (`MLBaseModel::getData` / `getDataFlat`).
    pub fn get_data_flat(&mut self, indexes: &[i32]) -> Vec<BTreeMap<String, VlcValue>> {
        let (_request_id, items) = self.load_items(indexes);
        items
            .into_iter()
            .map(|opt| {
                self.d
                    .item_to_js_value(opt.as_deref(), &self.delegate)
                    .unwrap_or_default()
            })
            .collect()
    }

    /// Resolves a single item's role dictionary by `MlItemId` (`MLBaseModel::getDataById`).
    pub fn get_data_by_id(&mut self, id: MlItemId) -> VlcResult<BTreeMap<String, VlcValue>> {
        if let Some((_idx, item)) = self.find_in_cache(id) {
            return self
                .d
                .item_to_js_value(Some(item), &self.delegate)
                .ok_or_else(|| VlcError::NotFound(format!("empty role data for {id}")));
        }

        if self.item_loader.is_none() {
            self.item_loader = Some(self.create_ml_loader());
        }
        let loader = self.item_loader.as_ref().expect("item_loader initialized");
        let ml_ref = self.media_lib.as_mut().map(|ml| ml as &mut dyn MediaLibBackend);
        let (_task_id, loaded) = loader.load_item_by_id_task(ml_ref, id);
        let Some(item) = loaded else {
            return Err(VlcError::NotFound(format!("item {id} not found")));
        };
        self.d
            .item_to_js_value(Some(item.as_ref()), &self.delegate)
            .ok_or_else(|| VlcError::NotFound(format!("empty role data for {id}")))
    }

    /// Finds the row index of `id`, incrementally fetching cache chunks until found or
    /// the collection ends (`MLBaseModelPrivate::getIndexFromIdImpl` / `getIndexFromId2`).
    pub fn get_index_from_id(&mut self, id: MlItemId) -> Option<usize> {
        for _ in 0..MAX_FETCH_INDEX_STEPS {
            if let Some((idx, _)) = self.find_in_cache(id) {
                return Some(idx);
            }
            let loaded = self.d.get_loaded_count();
            let count = self.d.get_count();
            let limit = self.d.limit;
            let max_count = self.d.get_maximum_count();
            if (limit != 0 && count >= limit) || loaded == max_count {
                return None;
            }
            if self.item_loader.is_none() {
                self.item_loader = Some(self.create_ml_loader());
            }
            let progressed = match (self.d.cache.as_mut(), self.item_loader.as_ref()) {
                (Some(cache), Some(loader)) => {
                    let ml_ref = self.media_lib.as_mut().map(|ml| ml as &mut dyn MediaLibBackend);
                    let did_load = cache.fetch_more(loader, ml_ref);
                    self.signals.extend(cache.take_signals());
                    did_load
                }
                _ => false,
            };
            if !progressed {
                return None;
            }
        }
        None
    }

    /// Returns role data for `row` (`MLBaseModel::data`).
    pub fn data(&self, row: i32, role: i32) -> Option<VlcValue> {
        let item = self.item_cache(row)?;
        self.delegate.item_role_data(item, role)
    }

    /// Queues the items at `rows` for playback on `MediaLib` (`MLBaseModel::addAndPlay`).
    pub fn add_and_play(&mut self, rows: &[i32], options: &[String]) -> VlcResult<()> {
        if self.media_lib.is_none() {
            return Err(VlcError::NoObj);
        }
        let (_id, items) = self.load_items(rows);
        let ids: Vec<MlItemId> = items
            .into_iter()
            .filter_map(|opt| opt.map(|item| item.id()))
            .collect();
        if let Some(ml) = self.media_lib.as_mut() {
            ml.add_and_play(&ids, options)?;
        }
        Ok(())
    }

    /// Returns the mapped `MlSortingCriteria` (`MLBaseModel::getMLSortingCriteria`).
    pub fn get_ml_sorting_criteria(&self) -> MlSortingCriteria {
        self.delegate.name_to_criteria(&self.d.sort_criteria)
    }

    /// Processes a media-library event (`MLBaseModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::BackgroundIdleChanged { b_idle } => {
                if *b_idle && self.need_reset {
                    self.signals.push(ModelSignal::ResetRequested);
                    self.need_reset = false;
                }
            }
            MlEvent::MediaThumbnailGenerated {
                i_media_id,
                b_success,
                i_status,
                psz_mrl,
                ..
            } => {
                if *b_success {
                    let stotal = self
                        .d
                        .cache
                        .as_ref()
                        .map_or(COUNT_UNINITIALIZED, MlListCache::query_count);
                    if stotal != COUNT_UNINITIALIZED {
                        let item_id = MlItemId::new(*i_media_id, MlParentType::Unknown);
                        let found = self
                            .d
                            .cache
                            .as_ref()
                            .and_then(|c| c.find(|item| item.id() == item_id));
                        if let Some((row, item)) = found {
                            let mrl = psz_mrl.as_deref().unwrap_or("");
                            let status = *i_status;
                            self.delegate.on_thumbnail_updated(row, item, mrl, status);
                            self.signals.push(ModelSignal::ThumbnailUpdated {
                                row,
                                item_id,
                                mrl: mrl.to_owned(),
                                status,
                            });
                        }
                    }
                }
            }
            _ => {}
        }

        if let Some(ml) = self.media_lib.as_ref() {
            if ml.idle() && self.need_reset {
                self.signals.push(ModelSignal::ResetRequested);
                self.need_reset = false;
            }
        }
    }

    pub fn parent_id(&self) -> MlItemId {
        self.parent
    }

    /// Updates `parentId` and resets the cache (`MLBaseModel::setParentId`).
    pub fn set_parent_id(&mut self, parent_id: MlItemId) {
        self.parent = parent_id;
        self.reset_cache();
        self.item_loader = None;
        self.signals.push(ModelSignal::ParentIdChanged);
    }

    /// Resets `parentId` to invalid (`MLBaseModel::unsetParentId`).
    pub fn unset_parent_id(&mut self) {
        self.set_parent_id(MlItemId::invalid());
    }

    pub fn ml(&self) -> Option<&B> {
        self.media_lib.as_ref()
    }

    /// Binds a `MediaLibBackend` instance (`MLBaseModel::setMl`).
    pub fn set_ml(&mut self, medialib: B) {
        if self
            .media_lib
            .as_ref()
            .is_some_and(|current| current.backend_id() == medialib.backend_id())
        {
            return;
        }
        if let Some(handle) = self.ml_event_handle.take() {
            if let Some(old_ml) = self.media_lib.as_mut() {
                old_ml.unregister_event_listener(handle);
            }
        }
        self.media_lib = Some(medialib);
        self.initialize_model();
        self.signals.push(ModelSignal::MlChanged);
        self.signals.push(ModelSignal::LoadingChanged);
    }

    pub fn favorite_only(&self) -> bool {
        self.favorite_only
    }

    /// Sets `favoriteOnly` and emits `FavoriteOnlyChanged` + `ResetRequested`
    /// (`MLBaseModel::setFavoriteOnly`).
    pub fn set_favorite_only(&mut self, favorite_only: bool) {
        if self.favorite_only == favorite_only {
            return;
        }
        self.favorite_only = favorite_only;
        self.signals.push(ModelSignal::FavoriteOnlyChanged);
        self.signals.push(ModelSignal::ResetRequested);
    }

    /// Returns the item at `signedidx`, triggering chunked loading via `refer` if needed
    /// (`MLBaseModel::item`).
    pub fn item(&mut self, signedidx: i32) -> Option<&dyn MlItem> {
        let count = self.d.cache.as_ref()?.query_count();
        if count == 0 || signedidx < 0 || (signedidx as isize) >= count {
            return None;
        }
        let idx = signedidx as usize;
        if self.item_loader.is_none() {
            self.item_loader = Some(self.create_ml_loader());
        }
        if let (Some(cache), Some(loader)) = (self.d.cache.as_mut(), self.item_loader.as_ref()) {
            let ml_ref = self.media_lib.as_mut().map(|ml| ml as &mut dyn MediaLibBackend);
            cache.refer(idx, loader, ml_ref);
            self.signals.extend(cache.take_signals());
        }
        self.d.cache.as_ref()?.get(idx)
    }

    /// Returns the item at `signedidx` only if already present in cache (`MLBaseModel::itemCache`).
    pub fn item_cache(&self, signedidx: i32) -> Option<&dyn MlItem> {
        if signedidx < 0 {
            return None;
        }
        let cache = self.d.cache.as_ref()?;
        cache.get(signedidx as usize)
    }

    /// Finds an item by `id` in the local cache (`MLBaseModel::findInCache`).
    pub fn find_in_cache(&self, id: MlItemId) -> Option<(usize, &dyn MlItem)> {
        let cache = self.d.cache.as_ref()?;
        cache.find(|item| item.id() == id)
    }

    /// Marks the model for reset because filtering state may have changed
    /// (`MLBaseModel::updateItemInCache`).
    pub fn update_item_in_cache(&mut self, _id: MlItemId) {
        self.signals.push(ModelSignal::ResetRequested);
    }

    /// Removes `mlid` from the local cache (`MLBaseModel::deleteItemInCache`).
    pub fn delete_item_in_cache(&mut self, mlid: MlItemId) {
        let Some(cache) = self.d.cache.as_mut() else {
            self.signals.push(ModelSignal::ResetRequested);
            return;
        };
        cache.delete_item(|item| item.id() == mlid);
        self.drain_cache_signals();
    }

    /// Inserts a single item into the local cache at `position` (`MLBaseModel::insertItemInCache`).
    pub fn insert_item_in_cache(&mut self, ml_item: Box<dyn MlItem>, position: i32) {
        let Some(cache) = self.d.cache.as_mut() else {
            self.signals.push(ModelSignal::ResetRequested);
            return;
        };
        cache.insert_item(ml_item, position);
        self.drain_cache_signals();
    }

    /// Inserts a list of items into the local cache at `position` (`MLBaseModel::insertItemListInCache`).
    pub fn insert_item_list_in_cache(&mut self, items: Vec<Box<dyn MlItem>>, position: i32) {
        let Some(cache) = self.d.cache.as_mut() else {
            self.signals.push(ModelSignal::ResetRequested);
            return;
        };
        cache.insert_item_list(items, position);
        self.drain_cache_signals();
    }

    /// Moves `[first, last]` to `to` in the local cache (`MLBaseModel::moveRangeInCache`).
    pub fn move_range_in_cache(&mut self, first: i32, last: i32, to: i32) {
        let Some(cache) = self.d.cache.as_mut() else {
            self.signals.push(ModelSignal::ResetRequested);
            return;
        };
        cache.move_range(first, last, to);
        self.drain_cache_signals();
    }

    /// Deletes `[first, last]` from the local cache (`MLBaseModel::deleteRangeInCache`).
    pub fn delete_range_in_cache(&mut self, first: i32, last: i32) {
        let Some(cache) = self.d.cache.as_mut() else {
            self.signals.push(ModelSignal::ResetRequested);
            return;
        };
        cache.delete_range(first, last);
        self.drain_cache_signals();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    struct MockOp {
        params: MlOpParams,
        items: Vec<BasicMlItem>,
        load_calls: Arc<AtomicUsize>,
    }

    impl MlOp for MockOp {
        fn op_params(&self) -> &MlOpParams {
            &self.params
        }

        fn load_item_by_id(&self, item_id: MlItemId) -> Option<Box<dyn MlItem>> {
            self.items
                .iter()
                .find(|it| it.id() == item_id)
                .cloned()
                .map(|it| Box::new(it) as Box<dyn MlItem>)
        }

        fn count(&self, _query_params: &MlQueryParams) -> usize {
            self.items.len()
        }

        fn load(&self, query_params: &MlQueryParams) -> Vec<Option<Box<dyn MlItem>>> {
            self.load_calls.fetch_add(1, Ordering::Relaxed);
            let start = query_params.i_offset.min(self.items.len());
            let end = if query_params.i_nb_results == 0 {
                self.items.len()
            } else {
                start.saturating_add(query_params.i_nb_results).min(self.items.len())
            };
            self.items[start..end]
                .iter()
                .cloned()
                .map(|it| Some(Box::new(it) as Box<dyn MlItem>))
                .collect()
        }
    }

    struct MockDelegate {
        items: Vec<BasicMlItem>,
        load_calls: Arc<AtomicUsize>,
        thumbnails: Vec<(usize, String, MlThumbnailStatus)>,
    }

    impl MlBaseModelDelegate for MockDelegate {
        fn role_names(&self) -> HashMap<i32, String> {
            let mut roles = HashMap::new();
            roles.insert(1, "title".to_owned());
            roles
        }

        fn item_role_data(&self, item: &dyn MlItem, role: i32) -> Option<VlcValue> {
            item.role_value(role)
        }

        fn create_ml_loader(&self, snapshot: &MlModelSnapshot) -> MlListCacheLoader {
            let params = MlOpParams::new(
                snapshot.parent,
                snapshot.search_pattern.clone(),
                snapshot.sort_criteria,
                snapshot.sort_order == SortOrder::Descending,
                snapshot.favorite_only,
            );
            MlListCacheLoader::new(Box::new(MockOp {
                params,
                items: self.items.clone(),
                load_calls: Arc::clone(&self.load_calls),
            }))
        }

        fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
            match name {
                "title" => MlSortingCriteria::Alpha,
                "duration" => MlSortingCriteria::Duration,
                _ => MlSortingCriteria::Default,
            }
        }

        fn on_thumbnail_updated(
            &mut self,
            row: usize,
            _item: &dyn MlItem,
            mrl: &str,
            status: MlThumbnailStatus,
        ) {
            self.thumbnails.push((row, mrl.to_owned(), status));
        }
    }

    fn make_test_items(n: usize) -> Vec<BasicMlItem> {
        (0..n)
            .map(|i| {
                BasicMlItem::new(MlItemId::new((i + 1) as i64, MlParentType::Unknown))
                    .with_role(1, VlcValue::String(format!("Track {i}")))
            })
            .collect()
    }

    #[test]
    fn ml_item_id_round_trip_and_comparison() {
        let id = MlItemId::new(42, MlParentType::Album);
        assert!(id.is_valid());
        assert!(id.has_parent());
        let formatted = id.to_formatted_string();
        assert_eq!(formatted, "VLC_ML_PARENT_ALBUM - 42");
        assert_eq!(MlItemId::from_formatted_string(&formatted), id);
        assert!(!MlItemId::from_formatted_string("bad-format-here").is_valid());

        let a = BasicMlItem::new(id);
        let b = BasicMlItem::new(MlItemId::new(42, MlParentType::Album));
        assert!(compare_ml_items(&a, &b));
    }

    #[test]
    fn load_items_task_coalesces_ranges_within_max_difference() {
        let load_calls = Arc::new(AtomicUsize::new(0));
        let loader = MlListCacheLoader::new(Box::new(MockOp {
            params: MlOpParams::default(),
            items: make_test_items(20),
            load_calls: Arc::clone(&load_calls),
        }));

        // Indices [10, 1, 3, 12]: sorted -> [1, 3, 10, 12]
        // (3 - 1 = 2 < 4) => range [1, 3]; (10 - 3 = 7 >= 4) => range [10, 12]
        let (_task_id, items) = loader.load_items_task(None, 0, &[10, 1, 3, 12]);
        assert_eq!(load_calls.load(Ordering::Relaxed), 2);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].as_ref().unwrap().id().id, 11);
        assert_eq!(items[1].as_ref().unwrap().id().id, 2);
        assert_eq!(items[2].as_ref().unwrap().id().id, 4);
        assert_eq!(items[3].as_ref().unwrap().id().id, 13);
    }

    #[test]
    fn model_cache_fetch_get_index_and_play() {
        let load_calls = Arc::new(AtomicUsize::new(0));
        let delegate = MockDelegate {
            items: make_test_items(10),
            load_calls,
            thumbnails: Vec::new(),
        };
        let mut model = MlBaseModel::new(delegate);
        model.d.chunk_size = 3;
        model.set_ml(InMemoryMediaLib::new(true));

        assert_eq!(model.d.get_count(), 10);
        assert_eq!(model.d.get_loaded_count(), 3);

        // Item 7 is not yet loaded; get_index_from_id should fetch chunks until found.
        let target = MlItemId::new(8, MlParentType::Unknown);
        assert_eq!(model.get_index_from_id(target), Some(7));
        assert!(model.d.get_loaded_count() >= 8);

        // Add & play selected rows
        model
            .add_and_play(&[0, 7], &[":no-video".to_owned()])
            .expect("add_and_play succeeds");
        let ml = model.ml().unwrap();
        assert_eq!(ml.played_batches.len(), 1);
        assert_eq!(
            ml.played_batches[0].0,
            vec![
                MlItemId::new(1, MlParentType::Unknown),
                MlItemId::new(8, MlParentType::Unknown),
            ]
        );
    }

    #[test]
    fn cache_mutations_and_ml_events() {
        let load_calls = Arc::new(AtomicUsize::new(0));
        let delegate = MockDelegate {
            items: make_test_items(5),
            load_calls,
            thumbnails: Vec::new(),
        };
        let mut model = MlBaseModel::new(delegate);
        model.set_ml(InMemoryMediaLib::new(false));
        model.signals.clear();

        // Thumbnail event updates matching cached row
        model.on_vlc_ml_event(&MlEvent::MediaThumbnailGenerated {
            i_media_id: 3,
            i_size: MlThumbnailSize::Thumbnail,
            b_success: true,
            i_status: MlThumbnailStatus::Available,
            psz_mrl: Some("file:///thumb3.jpg".to_owned()),
        });
        assert_eq!(
            model.delegate.thumbnails,
            vec![(2, "file:///thumb3.jpg".to_owned(), MlThumbnailStatus::Available)]
        );

        // Background idle triggers deferred reset
        model.need_reset = true;
        model.on_vlc_ml_event(&MlEvent::BackgroundIdleChanged { b_idle: true });
        assert!(!model.need_reset);
        assert!(model.signals.contains(&ModelSignal::ResetRequested));

        // Delete & move items in cache
        model.delete_item_in_cache(MlItemId::new(2, MlParentType::Unknown));
        assert_eq!(model.d.get_count(), 4);
        model.move_range_in_cache(0, 1, 4);
        assert_eq!(model.item_cache(3).unwrap().id().id, 3);
    }

    #[test]
    fn refer_loads_multiple_chunks_with_media_lib() {
        let load_calls = Arc::new(AtomicUsize::new(0));
        let delegate = MockDelegate {
            items: make_test_items(10),
            load_calls: Arc::clone(&load_calls),
            thumbnails: Vec::new(),
        };
        let mut model = MlBaseModel::new(delegate);
        model.d.chunk_size = 2;
        model.set_ml(InMemoryMediaLib::new(true));

        assert_eq!(model.d.get_loaded_count(), 2);
        assert_eq!(load_calls.load(Ordering::Relaxed), 1);

        // Accessing row 7 requires multiple chunk iterations inside `MlListCache::refer`
        // while mutably borrowing `media_lib` on each iteration.
        let item = model.item(7).expect("row 7 loaded via refer");
        assert_eq!(item.id(), MlItemId::new(8, MlParentType::Unknown));
        assert_eq!(model.d.get_loaded_count(), 8);
        assert_eq!(load_calls.load(Ordering::Relaxed), 4);
        // 1 initial count_and_load_task + 3 refer chunk load_task calls -> next_task == 5
        assert_eq!(model.ml().unwrap().next_task, 5);
    }
}
