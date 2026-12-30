//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlbasemodel.hpp`
//! (with referenced primitives from `mlqmltypes.hpp`, `mlevent.hpp`, `mlqueryparams.hpp`,
//! `util/listcacheloader.hpp`, `util/base_model.hpp`, and `include/vlc_media_library.h`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/medialibrary/mlbasemodel.hpp`: GPL-2.0-or-later (Copyright (C) 2019 VLC authors and VideoLAN)
//! - `include/vlc_media_library.h`: LGPL-2.1-or-later (Copyright (C) 2008-2010 the VideoLAN Team and AUTHORS)

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Sentinel invalid item ID (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Sentinel uninitialized cache count (`ListCache::COUNT_UNINITIALIZED`).
pub const COUNT_UNINITIALIZED: isize = -1;

/// Maximum index gap for coalescing sparse item loads (`MAX_DIFFERENCE` in `mlbasemodel.cpp`).
pub const MAX_RANGE_DIFFERENCE: i32 = 4;

/// Parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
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

impl VlcMlParentType {
    pub const fn as_vlc_name(self) -> &'static str {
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

    pub fn from_vlc_name(name: &str) -> Self {
        match name {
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
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl Ord for MlItemId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id.cmp(&other.id)
    }
}

impl PartialOrd for MlItemId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_vlc_name(), self.id)
    }
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    pub fn from_serialized(serialized_id: &str) -> Self {
        let mut parts = serialized_id.split('-');
        let Some(raw_type) = parts.next() else {
            return Self::default();
        };
        let Some(raw_id) = parts.next() else {
            return Self::default();
        };
        if parts.next().is_some() {
            return Self::default();
        }
        let Ok(item_id) = raw_id.trim().parse::<i64>() else {
            return Self::default();
        };
        Self::new(item_id, VlcMlParentType::from_vlc_name(raw_type.trim()))
    }
}

/// Abstract media library item (`MLItem`).
pub trait MlItem: Send + Sync {
    fn id(&self) -> MlItemId;
}

/// Concrete basic `MlItem` implementation for generic storage and testing.
#[derive(Debug, Clone, PartialEq)]
pub struct BasicMlItem {
    pub item_id: MlItemId,
    pub label: String,
    pub fields: HashMap<i32, VlcValue>,
}

impl BasicMlItem {
    pub fn new(item_id: MlItemId, label: impl Into<String>) -> Self {
        Self {
            item_id,
            label: label.into(),
            fields: HashMap::new(),
        }
    }
}

impl MlItem for BasicMlItem {
    fn id(&self) -> MlItemId {
        self.item_id
    }
}

/// Sorting criteria (`enum vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    PlayCount,
    Album,
    FileName,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// Sort direction (`Qt::SortOrder`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Media library thumbnail generation size (`enum vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small,
    Banner,
}

/// Media library thumbnail status (`enum vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Media library query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl VlcMlQueryParams {
    pub fn create() -> Self {
        Self {
            pattern: None,
            nb_results: 0,
            offset: 0,
            sort: VlcMlSortingCriteria::Default,
            desc: false,
            favorite_only: false,
            public_only: false,
        }
    }
}

/// Owned media library event (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    EntityAdded {
        event_type: i32,
        entity_id: i64,
    },
    EntityUpdated {
        event_type: i32,
        entity_id: i64,
    },
    EntityDeleted {
        event_type: i32,
        entity_id: i64,
    },
    BackgroundIdleChanged {
        idle: bool,
    },
    MediaThumbnailGenerated {
        media_id: i64,
        size: VlcMlThumbnailSize,
        success: bool,
        status: VlcMlThumbnailStatus,
        mrl: Option<String>,
    },
    Other {
        event_type: i32,
    },
}

/// Backend abstraction replacing raw `MediaLib*` and `vlc_medialibrary_t*` pointers.
pub trait MediaLibraryBackend: Send + Sync {
    fn is_idle(&self) -> bool;
    fn add_and_play(&self, ids: &[MlItemId], options: &[String]) -> VlcResult<()>;
    fn next_task_id(&self) -> usize;
    fn cancel_ml_task(&self, task_id: usize);
}

/// Boxed item type matching `std::unique_ptr<MLItem>`.
pub type MlItemBox = Box<dyn MlItem>;

/// Callback invoked when sparse items finish loading (`MLBaseModel::ItemCallback`).
pub type ItemCallback<'a> = Box<dyn FnOnce(u64, &mut Vec<Option<MlItemBox>>) + 'a>;

/// In-memory list cache mirroring `ListCache<std::unique_ptr<MLItem>>` (`MLListCache`).
pub struct MlListCache {
    items: Vec<MlItemBox>,
    count: isize,
    maximum_count: usize,
    refer_count: usize,
}

impl Default for MlListCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MlListCache {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            count: COUNT_UNINITIALIZED,
            maximum_count: 0,
            refer_count: 0,
        }
    }

    pub fn from_items(items: Vec<MlItemBox>) -> Self {
        let len = items.len();
        Self {
            items,
            count: len as isize,
            maximum_count: len,
            refer_count: 0,
        }
    }

    pub fn query_count(&self) -> isize {
        self.count
    }

    pub fn loaded_count(&self) -> usize {
        self.items.len()
    }

    pub fn maximum_count(&self) -> usize {
        self.maximum_count
    }

    pub fn set_counts(&mut self, count: usize, maximum_count: usize) {
        self.count = count as isize;
        self.maximum_count = maximum_count;
    }

    pub fn refer(&mut self, _idx: usize) {
        self.refer_count = self.refer_count.saturating_add(1);
    }

    pub fn refer_count(&self) -> usize {
        self.refer_count
    }

    pub fn get(&self, idx: usize) -> Option<&dyn MlItem> {
        self.items.get(idx).map(|b| b.as_ref())
    }

    pub fn find<P>(&self, predicate: P) -> Option<(usize, &dyn MlItem)>
    where
        P: Fn(&dyn MlItem) -> bool,
    {
        self.items
            .iter()
            .enumerate()
            .find(|(_, item)| predicate(item.as_ref()))
            .map(|(idx, item)| (idx, item.as_ref()))
    }

    pub fn insert_item(&mut self, item: MlItemBox, position: i32) -> bool {
        if position < 0 {
            return false;
        }
        let pos = (position as usize).min(self.items.len());
        self.items.insert(pos, item);
        self.count = self.items.len() as isize;
        self.maximum_count = self.maximum_count.max(self.items.len());
        true
    }

    pub fn insert_item_list(&mut self, new_items: Vec<MlItemBox>, position: i32) -> bool {
        if position < 0 {
            return false;
        }
        let pos = (position as usize).min(self.items.len());
        self.items.splice(pos..pos, new_items);
        self.count = self.items.len() as isize;
        self.maximum_count = self.maximum_count.max(self.items.len());
        true
    }

    pub fn delete_item(&mut self, id: MlItemId) -> Option<usize> {
        let pos = self.items.iter().position(|item| item.id() == id)?;
        self.items.remove(pos);
        self.count = self.items.len() as isize;
        if self.maximum_count > 0 {
            self.maximum_count -= 1;
        }
        Some(pos)
    }

    pub fn move_range(&mut self, first: i32, last: i32, to: i32) -> bool {
        if first < 0 || last < first || to < 0 {
            return false;
        }
        let first_idx = first as usize;
        let last_idx = last as usize;
        let to_idx = to as usize;
        if last_idx >= self.items.len() || to_idx > self.items.len() {
            return false;
        }
        let range_len = last_idx - first_idx + 1;
        if to_idx >= first_idx && to_idx <= last_idx + 1 {
            return true;
        }
        let drained: Vec<MlItemBox> = self.items.drain(first_idx..=last_idx).collect();
        let insert_pos = if to_idx > last_idx + 1 {
            (to_idx - range_len).min(self.items.len())
        } else {
            to_idx.min(self.items.len())
        };
        self.items.splice(insert_pos..insert_pos, drained);
        true
    }

    pub fn delete_range(&mut self, first: i32, last: i32) -> bool {
        if first < 0 || last < first {
            return false;
        }
        let first_idx = first as usize;
        let last_idx = last as usize;
        if last_idx >= self.items.len() {
            return false;
        }
        let removed = last_idx - first_idx + 1;
        self.items.drain(first_idx..=last_idx);
        self.count = self.items.len() as isize;
        self.maximum_count = self.maximum_count.saturating_sub(removed);
        true
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.count = COUNT_UNINITIALIZED;
        self.maximum_count = 0;
    }
}

/// Generic cache loader contract (`ListCacheLoader<T>`).
pub trait ListCacheLoader<T> {
    fn cancel_task(&mut self, task_id: usize);
    fn count_task(&mut self, cb: Box<dyn FnOnce(usize, usize) + '_>) -> usize;
    fn load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<T>) + '_>,
    ) -> usize;
    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<T>) + '_>,
    ) -> usize;
}

/// Common query parameter state held by `MLListCacheLoader::MLOp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlOpParams {
    pub parent: MlItemId,
    pub search_pattern: Vec<u8>,
    pub sort: VlcMlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
}

impl MlOpParams {
    pub fn new(
        parent_id: MlItemId,
        search_pattern: &str,
        sort: VlcMlSortingCriteria,
        sort_desc: bool,
        fav_only: bool,
    ) -> Self {
        Self {
            parent: parent_id,
            search_pattern: search_pattern.as_bytes().to_vec(),
            sort,
            sort_desc,
            favorite_only: fav_only,
        }
    }

    pub fn from_model(model: &MlBaseModel) -> Self {
        Self::new(
            model.parent_id(),
            model.search_pattern(),
            model.get_ml_sorting_criteria(),
            model.sort_order() == SortOrder::Descending,
            model.get_favorite_only(),
        )
    }

    pub fn get_query_params(&self, index: usize, count: usize) -> VlcMlQueryParams {
        let mut params = VlcMlQueryParams::create();
        if !self.search_pattern.is_empty() {
            params.pattern = Some(String::from_utf8_lossy(&self.search_pattern).into_owned());
        }
        params.nb_results = u32::try_from(count).unwrap_or(u32::MAX);
        params.offset = u32::try_from(index).unwrap_or(u32::MAX);
        params.sort = self.sort;
        params.desc = self.sort_desc;
        params.favorite_only = self.favorite_only;
        params
    }
}

/// Operation descriptor for `MlListCacheLoader` (`MLListCacheLoader::MLOp`).
pub trait MlOp: Send + Sync {
    fn params(&self) -> &MlOpParams;

    fn get_query_params(&self, index: usize, count: usize) -> VlcMlQueryParams {
        self.params().get_query_params(index, count)
    }

    fn load_item_by_id(&self, item_id: MlItemId) -> Option<MlItemBox>;
    fn count(&self, query_params: &VlcMlQueryParams) -> usize;
    fn load(&self, query_params: &VlcMlQueryParams) -> Vec<MlItemBox>;
}

/// Media library cache loader (`MLListCacheLoader`).
pub struct MlListCacheLoader {
    medialib: Option<Arc<dyn MediaLibraryBackend>>,
    op: Arc<dyn MlOp>,
    fallback_task_seq: AtomicUsize,
}

impl MlListCacheLoader {
    pub fn new(medialib: Option<Arc<dyn MediaLibraryBackend>>, op: Arc<dyn MlOp>) -> Self {
        Self {
            medialib,
            op,
            fallback_task_seq: AtomicUsize::new(1),
        }
    }

    fn next_id(&self) -> usize {
        if let Some(ml) = &self.medialib {
            ml.next_task_id()
        } else {
            self.fallback_task_seq.fetch_add(1, Ordering::Relaxed)
        }
    }

    pub fn op(&self) -> &Arc<dyn MlOp> {
        &self.op
    }

    /// Coalesce sparse `indexes` into contiguous ranges within `MAX_RANGE_DIFFERENCE`
    /// and load them via `MLOp::load`, matching `MLListCacheLoader::loadItemsTask`.
    pub fn load_items_task(
        &self,
        offset: usize,
        indexes: &[i32],
        cb: ItemCallback<'_>,
    ) -> VlcResult<u64> {
        let task_id = self.next_id() as u64;
        if indexes.is_empty() {
            let mut empty = Vec::new();
            cb(task_id, &mut empty);
            return Ok(task_id);
        }

        let valid_indexes: Vec<i32> = indexes.iter().copied().filter(|&i| i >= 0).collect();
        if valid_indexes.is_empty() {
            return Err(VlcError::InvalidArg(
                "all requested item indexes are negative".to_owned(),
            ));
        }

        let mut sorted_indexes = valid_indexes;
        sorted_indexes.sort_unstable();

        #[derive(Copy, Clone)]
        struct Range {
            low: i32,
            high: i32,
        }

        let mut ranges = vec![Range {
            low: sorted_indexes[0],
            high: sorted_indexes[0],
        }];
        for &index in &sorted_indexes {
            let last = ranges.last_mut().expect("ranges is non-empty");
            if (index - last.high) < MAX_RANGE_DIFFERENCE {
                last.high = index;
            } else {
                ranges.push(Range {
                    low: index,
                    high: index,
                });
            }
        }

        let mut items: Vec<Option<MlItemBox>> = (0..indexes.len()).map(|_| None).collect();

        for range in ranges {
            let range_start = offset.saturating_add(range.low as usize);
            let range_len = (range.high - range.low + 1) as usize;
            let query_param = self.op.get_query_params(range_start, range_len);
            let data = self.op.load(&query_param);
            let mut slots: Vec<Option<MlItemBox>> = data.into_iter().map(Some).collect();

            for (i, &target_index) in indexes.iter().enumerate() {
                if target_index >= range.low && target_index <= range.high {
                    let local_pos = (target_index - range.low) as usize;
                    if let Some(slot) = slots.get_mut(local_pos) {
                        items[i] = slot.take();
                    }
                }
            }
        }

        cb(task_id, &mut items);
        Ok(task_id)
    }

    pub fn load_item_by_id_task<F>(&self, item_id: MlItemId, cb: F) -> usize
    where
        F: FnOnce(usize, MlItemBox),
    {
        let task_id = self.next_id();
        if let Some(item) = self.op.load_item_by_id(item_id) {
            cb(task_id, item);
        }
        task_id
    }
}

impl ListCacheLoader<MlItemBox> for MlListCacheLoader {
    fn cancel_task(&mut self, task_id: usize) {
        if let Some(ml) = &self.medialib {
            ml.cancel_ml_task(task_id);
        }
    }

    fn count_task(&mut self, cb: Box<dyn FnOnce(usize, usize) + '_>) -> usize {
        let task_id = self.next_id();
        let query = self.op.get_query_params(0, 0);
        let count = self.op.count(&query);
        cb(task_id, count);
        task_id
    }

    fn load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, Vec<MlItemBox>) + '_>,
    ) -> usize {
        let task_id = self.next_id();
        let query = self.op.get_query_params(offset, limit);
        let list = self.op.load(&query);
        cb(task_id, list);
        task_id
    }

    fn count_and_load_task(
        &mut self,
        offset: usize,
        limit: usize,
        cb: Box<dyn FnOnce(usize, usize, Vec<MlItemBox>) + '_>,
    ) -> usize {
        let task_id = self.next_id();
        let query = self.op.get_query_params(offset, limit);
        let list = self.op.load(&query);
        let max_count = self.op.count(&query);
        cb(task_id, max_count, list);
        task_id
    }
}

/// Virtual method interface implemented by concrete `MLBaseModel` subclasses.
pub trait MlBaseModelDelegate {
    fn item_role_data(&self, item: &dyn MlItem, role: i32) -> VlcValue;
    fn create_ml_loader(&self, model: &MlBaseModel) -> MlListCacheLoader;

    fn name_to_criteria(&self, _name: &[u8]) -> VlcMlSortingCriteria {
        VlcMlSortingCriteria::Default
    }

    fn thumbnail_updated(
        &mut self,
        _row: i32,
        _item: &dyn MlItem,
        _mrl: &str,
        _status: VlcMlThumbnailStatus,
    ) {
    }
}

/// Emitted signal counters mirroring Qt `signals:` on `MLBaseModel` / `BaseModel`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlBaseModelSignals {
    pub parent_id_changed: usize,
    pub ml_changed: usize,
    pub favorite_only_changed: usize,
    pub sort_order_changed: usize,
    pub sort_criteria_changed: usize,
    pub search_pattern_changed: usize,
    pub reset_requested: usize,
    pub loading_changed: usize,
}

/// Base model for Qt medialibrary list views (`MLBaseModel` + `MLBaseModelPrivate`).
pub struct MlBaseModel {
    parent: MlItemId,
    media_lib: Option<Arc<dyn MediaLibraryBackend>>,
    favorite_only: bool,
    ml_sorting_criteria: VlcMlSortingCriteria,
    ml_event_registered: bool,
    need_reset: bool,

    search_pattern: String,
    sort_order: SortOrder,
    sort_criteria: String,
    limit: u32,
    offset: u32,
    chunk_size: u32,
    qml_initializing: bool,

    cache: Option<MlListCache>,
    item_loader: Option<MlListCacheLoader>,
    signals: MlBaseModelSignals,
}

impl Default for MlBaseModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MlBaseModel {
    pub fn new() -> Self {
        Self {
            parent: MlItemId::default(),
            media_lib: None,
            favorite_only: false,
            ml_sorting_criteria: VlcMlSortingCriteria::Default,
            ml_event_registered: false,
            need_reset: false,
            search_pattern: String::new(),
            sort_order: SortOrder::Ascending,
            sort_criteria: String::new(),
            limit: 0,
            offset: 0,
            chunk_size: 100,
            qml_initializing: false,
            cache: None,
            item_loader: None,
            signals: MlBaseModelSignals::default(),
        }
    }

    pub fn signals(&self) -> &MlBaseModelSignals {
        &self.signals
    }

    pub fn parent_id(&self) -> MlItemId {
        self.parent
    }

    pub fn set_parent_id(&mut self, parent_id: MlItemId) {
        self.parent = parent_id;
        self.reset_cache();
        self.item_loader = None;
        self.signals.parent_id_changed += 1;
    }

    pub fn unset_parent_id(&mut self) {
        self.set_parent_id(MlItemId::default());
    }

    pub fn ml(&self) -> Option<&Arc<dyn MediaLibraryBackend>> {
        self.media_lib.as_ref()
    }

    pub fn set_ml(&mut self, medialib: Arc<dyn MediaLibraryBackend>) {
        if let Some(existing) = &self.media_lib {
            if Arc::ptr_eq(existing, &medialib) {
                return;
            }
        }
        self.media_lib = Some(medialib);
        self.initialize_model();
        self.signals.ml_changed += 1;
        self.signals.loading_changed += 1;
    }

    pub fn get_favorite_only(&self) -> bool {
        self.favorite_only
    }

    pub fn set_favorite_only(&mut self, favorite_only: bool) {
        if self.favorite_only == favorite_only {
            return;
        }
        self.favorite_only = favorite_only;
        self.signals.favorite_only_changed += 1;
        self.signals.reset_requested += 1;
    }

    pub fn search_pattern(&self) -> &str {
        &self.search_pattern
    }

    pub fn set_search_pattern(&mut self, pattern: impl Into<String>) {
        let next = pattern.into();
        if self.search_pattern != next {
            self.search_pattern = next;
            self.signals.search_pattern_changed += 1;
            self.reset_cache();
        }
    }

    pub fn sort_order(&self) -> SortOrder {
        self.sort_order
    }

    pub fn sort_criteria(&self) -> &str {
        &self.sort_criteria
    }

    pub fn get_limit(&self) -> u32 {
        self.limit
    }

    pub fn set_limit(&mut self, limit: u32) {
        self.limit = limit;
    }

    pub fn get_offset(&self) -> u32 {
        self.offset
    }

    pub fn set_offset(&mut self, offset: u32) {
        self.offset = offset;
    }

    pub fn get_chunk_size(&self) -> u32 {
        self.chunk_size
    }

    pub fn set_chunk_size(&mut self, chunk_size: u32) {
        self.chunk_size = chunk_size;
    }

    pub fn get_count(&self) -> usize {
        self.cache
            .as_ref()
            .and_then(|c| usize::try_from(c.query_count()).ok())
            .unwrap_or(0)
    }

    pub fn get_loaded_count(&self) -> usize {
        self.cache.as_ref().map_or(0, MlListCache::loaded_count)
    }

    pub fn get_maximum_count(&self) -> usize {
        self.cache.as_ref().map_or(0, MlListCache::maximum_count)
    }

    pub fn get_ml_sorting_criteria(&self) -> VlcMlSortingCriteria {
        self.ml_sorting_criteria
    }

    pub fn cachable(&self) -> bool {
        !self.qml_initializing && self.media_lib.is_some()
    }

    pub fn loading(&self) -> bool {
        self.media_lib.is_none() || self.cache.is_none()
    }

    pub fn initialize_model(&mut self) -> bool {
        if self.qml_initializing || self.media_lib.is_none() {
            return false;
        }
        if !self.ml_event_registered {
            self.ml_event_registered = true;
        }
        self.invalidate_cache();
        true
    }

    pub fn validate_cache(&mut self) {
        self.item_loader = None;
        if self.cache.is_none() && self.cachable() {
            self.cache = Some(MlListCache::new());
        }
    }

    pub fn reset_cache(&mut self) {
        if let Some(cache) = &mut self.cache {
            cache.clear();
        }
        self.item_loader = None;
    }

    pub fn invalidate_cache(&mut self) {
        self.cache = if self.cachable() {
            Some(MlListCache::new())
        } else {
            None
        };
    }

    pub fn sort_by_column(
        &mut self,
        criteria: &[u8],
        order: SortOrder,
        delegate: &dyn MlBaseModelDelegate,
    ) {
        let criteria_str = String::from_utf8_lossy(criteria);
        if self.sort_order == order && self.sort_criteria == criteria_str.as_ref() {
            return;
        }
        self.sort_order = order;
        self.sort_criteria = criteria_str.into_owned();
        self.ml_sorting_criteria = delegate.name_to_criteria(criteria);
        self.signals.sort_order_changed += 1;
        self.signals.sort_criteria_changed += 1;
        self.reset_cache();
    }

    pub fn data(&self, row: i32, role: i32, delegate: &dyn MlBaseModelDelegate) -> Option<VlcValue> {
        let item = self.item_cache(row)?;
        Some(delegate.item_role_data(item, role))
    }

    pub fn get_data_flat(
        &mut self,
        index_list: &[i32],
        delegate: &dyn MlBaseModelDelegate,
    ) -> VlcResult<Vec<Option<MlItemBox>>> {
        let mut collected = Vec::new();
        let mut slot = Some(&mut collected);
        self.load_items(
            index_list,
            delegate,
            Box::new(move |_req_id, items| {
                if let Some(dst) = slot.take() {
                    *dst = std::mem::take(items);
                }
            }),
        )?;
        Ok(collected)
    }

    pub fn get_data_by_id(
        &mut self,
        id: MlItemId,
        delegate: &dyn MlBaseModelDelegate,
    ) -> VlcResult<MlItemBox> {
        if self.item_loader.is_none() {
            self.item_loader = Some(delegate.create_ml_loader(self));
        }
        let loader = self
            .item_loader
            .as_ref()
            .ok_or(VlcError::NoObj)?;
        loader
            .op()
            .load_item_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("MLItemId {id}")))
    }

    pub fn get_index_from_id(&self, id: MlItemId) -> Option<usize> {
        self.find_in_cache(id).map(|(idx, _)| idx)
    }

    pub fn get_index_from_id2<F>(&self, id: MlItemId, cb: F)
    where
        F: FnOnce(Option<usize>),
    {
        cb(self.get_index_from_id(id));
    }

    pub fn add_and_play(
        &mut self,
        indexes: &[i32],
        options: &[String],
        delegate: &dyn MlBaseModelDelegate,
    ) -> VlcResult<()> {
        let items = self.get_data_flat(indexes, delegate)?;
        let Some(ml) = &self.media_lib else {
            return Err(VlcError::NoObj);
        };
        let ids: Vec<MlItemId> = items
            .into_iter()
            .map(|opt| opt.map_or_else(MlItemId::default, |item| item.id()))
            .collect();
        ml.add_and_play(&ids, options)
    }

    pub fn load_items(
        &mut self,
        indexes: &[i32],
        delegate: &dyn MlBaseModelDelegate,
        cb: ItemCallback<'_>,
    ) -> VlcResult<u64> {
        if self.item_loader.is_none() {
            self.item_loader = Some(delegate.create_ml_loader(self));
        }
        let offset = self.offset as usize;
        let loader = self
            .item_loader
            .as_ref()
            .ok_or(VlcError::NoObj)?;
        loader.load_items_task(offset, indexes, cb)
    }

    pub fn item(&mut self, signed_idx: i32) -> Option<&dyn MlItem> {
        let cache = self.cache.as_mut()?;
        let count = cache.query_count();
        if count <= 0 || signed_idx < 0 || (signed_idx as isize) >= count {
            return None;
        }
        let idx = signed_idx as usize;
        cache.refer(idx);
        cache.get(idx)
    }

    pub fn item_cache(&self, signed_idx: i32) -> Option<&dyn MlItem> {
        if signed_idx < 0 {
            return None;
        }
        let cache = self.cache.as_ref()?;
        cache.get(signed_idx as usize)
    }

    pub fn find_in_cache(&self, id: MlItemId) -> Option<(usize, &dyn MlItem)> {
        let cache = self.cache.as_ref()?;
        cache.find(|item| item.id() == id)
    }

    pub fn update_item_in_cache(&mut self, _id: MlItemId) {
        self.signals.reset_requested += 1;
    }

    pub fn insert_item_in_cache(&mut self, ml_item: MlItemBox, position: i32) {
        let Some(cache) = &mut self.cache else {
            self.signals.reset_requested += 1;
            return;
        };
        if !cache.insert_item(ml_item, position) {
            self.signals.reset_requested += 1;
        }
    }

    pub fn insert_item_list_in_cache(&mut self, items: Vec<MlItemBox>, position: i32) {
        let Some(cache) = &mut self.cache else {
            self.signals.reset_requested += 1;
            return;
        };
        if !cache.insert_item_list(items, position) {
            self.signals.reset_requested += 1;
        }
    }

    pub fn delete_item_in_cache(&mut self, mlid: MlItemId) {
        let Some(cache) = &mut self.cache else {
            self.signals.reset_requested += 1;
            return;
        };
        cache.delete_item(mlid);
    }

    pub fn move_range_in_cache(&mut self, first: i32, last: i32, to: i32) {
        let Some(cache) = &mut self.cache else {
            self.signals.reset_requested += 1;
            return;
        };
        cache.move_range(first, last, to);
    }

    pub fn delete_range_in_cache(&mut self, first: i32, last: i32) {
        let Some(cache) = &mut self.cache else {
            self.signals.reset_requested += 1;
            return;
        };
        cache.delete_range(first, last);
    }

    pub fn set_need_reset(&mut self, need_reset: bool) {
        self.need_reset = need_reset;
    }

    pub fn need_reset(&self) -> bool {
        self.need_reset
    }

    pub fn on_vlc_ml_event(
        &mut self,
        event: &MlEvent,
        delegate: &mut dyn MlBaseModelDelegate,
    ) {
        match event {
            MlEvent::BackgroundIdleChanged { idle } => {
                if *idle && self.need_reset {
                    self.signals.reset_requested += 1;
                    self.need_reset = false;
                }
            }
            MlEvent::MediaThumbnailGenerated {
                media_id,
                success,
                status,
                mrl,
                ..
            } => {
                if *success {
                    if let Some(cache) = &self.cache {
                        if cache.query_count() != COUNT_UNINITIALIZED {
                            let item_id = MlItemId::new(*media_id, VlcMlParentType::Unknown);
                            if let Some((row, item)) =
                                cache.find(|candidate| candidate.id() == item_id)
                            {
                                delegate.thumbnail_updated(
                                    row as i32,
                                    item,
                                    mrl.as_deref().unwrap_or(""),
                                    *status,
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }

        if self.media_lib.as_ref().is_some_and(|ml| ml.is_idle()) && self.need_reset {
            self.signals.reset_requested += 1;
            self.need_reset = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockMediaLib {
        idle: bool,
        next_id: AtomicUsize,
        played: Mutex<Vec<(Vec<MlItemId>, Vec<String>)>>,
    }

    impl MockMediaLib {
        fn new(idle: bool) -> Self {
            Self {
                idle,
                next_id: AtomicUsize::new(10),
                played: Mutex::new(Vec::new()),
            }
        }
    }

    impl MediaLibraryBackend for MockMediaLib {
        fn is_idle(&self) -> bool {
            self.idle
        }

        fn add_and_play(&self, ids: &[MlItemId], options: &[String]) -> VlcResult<()> {
            self.played
                .lock()
                .expect("mutex poisoned")
                .push((ids.to_vec(), options.to_vec()));
            Ok(())
        }

        fn next_task_id(&self) -> usize {
            self.next_id.fetch_add(1, Ordering::Relaxed)
        }

        fn cancel_ml_task(&self, _task_id: usize) {}
    }

    struct MockOp {
        params: MlOpParams,
        total_items: usize,
        recorded_queries: Mutex<Vec<(u32, u32)>>,
    }

    impl MockOp {
        fn new(params: MlOpParams, total_items: usize) -> Self {
            Self {
                params,
                total_items,
                recorded_queries: Mutex::new(Vec::new()),
            }
        }
    }

    impl MlOp for MockOp {
        fn params(&self) -> &MlOpParams {
            &self.params
        }

        fn load_item_by_id(&self, item_id: MlItemId) -> Option<MlItemBox> {
            if item_id.is_valid() {
                Some(Box::new(BasicMlItem::new(item_id, format!("item-{}", item_id.id))))
            } else {
                None
            }
        }

        fn count(&self, _query_params: &VlcMlQueryParams) -> usize {
            self.total_items
        }

        fn load(&self, query_params: &VlcMlQueryParams) -> Vec<MlItemBox> {
            self.recorded_queries
                .lock()
                .expect("mutex poisoned")
                .push((query_params.offset, query_params.nb_results));

            let start = query_params.offset as usize;
            let end = (start + query_params.nb_results as usize).min(self.total_items);
            (start..end)
                .map(|i| -> MlItemBox {
                    Box::new(BasicMlItem::new(
                        MlItemId::new((i + 1) as i64, VlcMlParentType::Album),
                        format!("track-{i}"),
                    ))
                })
                .collect()
        }
    }

    struct MockDelegate {
        op: Arc<MockOp>,
        last_thumb: Option<(i32, i64, String, VlcMlThumbnailStatus)>,
    }

    impl MlBaseModelDelegate for MockDelegate {
        fn item_role_data(&self, item: &dyn MlItem, _role: i32) -> VlcValue {
            VlcValue::Int(item.id().id)
        }

        fn create_ml_loader(&self, model: &MlBaseModel) -> MlListCacheLoader {
            MlListCacheLoader::new(model.ml().cloned(), self.op.clone())
        }

        fn name_to_criteria(&self, name: &[u8]) -> VlcMlSortingCriteria {
            match name {
                b"title" => VlcMlSortingCriteria::Alpha,
                b"duration" => VlcMlSortingCriteria::Duration,
                _ => VlcMlSortingCriteria::Default,
            }
        }

        fn thumbnail_updated(
            &mut self,
            row: i32,
            item: &dyn MlItem,
            mrl: &str,
            status: VlcMlThumbnailStatus,
        ) {
            self.last_thumb = Some((row, item.id().id, mrl.to_owned(), status));
        }
    }

    #[test]
    fn ml_item_id_roundtrip_and_validity() {
        let id = MlItemId::new(42, VlcMlParentType::Album);
        assert!(id.is_valid());
        assert!(id.has_parent());
        let text = id.to_string();
        assert_eq!(text, "VLC_ML_PARENT_ALBUM - 42");
        assert_eq!(MlItemId::from_serialized(&text), id);

        let invalid = MlItemId::from_serialized("bad-format");
        assert!(!invalid.is_valid());
        assert!(!invalid.has_parent());
    }

    #[test]
    fn loader_coalesces_sparse_indexes_into_ranges() {
        let op = Arc::new(MockOp::new(
            MlOpParams::new(
                MlItemId::default(),
                "jazz",
                VlcMlSortingCriteria::Alpha,
                true,
                true,
            ),
            50,
        ));
        let ml = Arc::new(MockMediaLib::new(true));
        let loader = MlListCacheLoader::new(Some(ml), op.clone());

        let mut loaded: Vec<Option<MlItemBox>> = Vec::new();
        let req_id = loader
            .load_items_task(
                5,
                &[10, 2, 4, 11, 3],
                Box::new(|_id, items| {
                    loaded = std::mem::take(items);
                }),
            )
            .expect("load_items_task should succeed");

        assert_eq!(req_id, 10);
        let queries = op.recorded_queries.lock().expect("mutex poisoned").clone();
        // Sorted [2, 3, 4, 10, 11] coalesces into [2..=4] (len 3) and [10..=11] (len 2) with offset 5
        assert_eq!(queries, vec![(7, 3), (15, 2)]);

        let ids: Vec<i64> = loaded.into_iter().map(|i| i.unwrap().id().id).collect();
        // Returned in original requested order [10, 2, 4, 11, 3] + offset 5 + 1-based id
        assert_eq!(ids, vec![16, 8, 10, 17, 9]);
    }

    #[test]
    fn cache_mutations_and_move_range() {
        let mut model = MlBaseModel::new();
        let ml = Arc::new(MockMediaLib::new(false));
        model.set_ml(ml);
        assert!(model.cachable());
        assert!(!model.loading());

        for idx in 1..=5 {
            model.insert_item_in_cache(
                Box::new(BasicMlItem::new(
                    MlItemId::new(idx, VlcMlParentType::Unknown),
                    format!("n{idx}"),
                )),
                (idx - 1) as i32,
            );
        }
        assert_eq!(model.get_count(), 5);

        // Move [0..=1] (items 1, 2) to position 4 -> [3, 4, 1, 2, 5]
        model.move_range_in_cache(0, 1, 4);
        let order: Vec<i64> = (0..5)
            .map(|r| model.item_cache(r).expect("item present").id().id)
            .collect();
        assert_eq!(order, vec![3, 4, 1, 2, 5]);

        model.delete_item_in_cache(MlItemId::new(1, VlcMlParentType::Unknown));
        assert_eq!(model.get_count(), 4);
        assert_eq!(
            model.find_in_cache(MlItemId::new(5, VlcMlParentType::Unknown)).map(|(i, _)| i),
            Some(3)
        );
    }

    #[test]
    fn sorting_and_thumbnail_event_handling() {
        let op = Arc::new(MockOp::new(
            MlOpParams::new(
                MlItemId::default(),
                "",
                VlcMlSortingCriteria::Default,
                false,
                false,
            ),
            10,
        ));
        let mut delegate = MockDelegate {
            op,
            last_thumb: None,
        };
        let ml = Arc::new(MockMediaLib::new(true));
        let mut model = MlBaseModel::new();
        model.set_ml(ml.clone());

        model.sort_by_column(b"duration", SortOrder::Descending, &delegate);
        assert_eq!(model.get_ml_sorting_criteria(), VlcMlSortingCriteria::Duration);
        assert_eq!(model.signals().sort_order_changed, 1);

        model.insert_item_in_cache(
            Box::new(BasicMlItem::new(
                MlItemId::new(77, VlcMlParentType::Unknown),
                "thumb-target",
            )),
            0,
        );
        model.set_need_reset(true);
        model.on_vlc_ml_event(
            &MlEvent::MediaThumbnailGenerated {
                media_id: 77,
                size: VlcMlThumbnailSize::Small,
                success: true,
                status: VlcMlThumbnailStatus::Available,
                mrl: Some("file:///tmp/thumb.jpg".to_owned()),
            },
            &mut delegate,
        );

        assert_eq!(
            delegate.last_thumb,
            Some((
                0,
                77,
                "file:///tmp/thumb.jpg".to_owned(),
                VlcMlThumbnailStatus::Available
            ))
        );
        assert!(!model.need_reset());
        assert_eq!(model.signals().reset_requested, 1);

        model
            .add_and_play(&[0], &["--no-video".to_owned()], &delegate)
            .expect("add_and_play should succeed");
        let played = ml.played.lock().expect("mutex poisoned");
        assert_eq!(played.len(), 1);
        assert_eq!(played[0].0, vec![MlItemId::new(1, VlcMlParentType::Album)]);
    }
}
