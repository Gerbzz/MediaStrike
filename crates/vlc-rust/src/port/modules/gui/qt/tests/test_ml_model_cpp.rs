//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/tests/test_ml_model.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/tests/test_ml_model.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Ports `MLTestModel`, `MLTestModel::Loader`, and `TestVLCMLModel` (`!6537`
//! recursive callback cache-invalidation test and `MR6926` `getIndexFromId2`
//! beyond-initial-chunk lookup test) into self-contained safe pure Rust.

use std::cmp;
use std::fmt;

use crate::prelude::*;

/// Sentinel invalid media library item ID (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Initial cache chunk size mirrored from VLC Qt `ListCache` (`100` items).
pub const DEFAULT_ML_CHUNK_SIZE: usize = 100;

/// Default display role identifier (`Qt::DisplayRole = 0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Media library parent entity kind (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

impl fmt::Display for MlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        };
        f.write_str(label)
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

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type, self.id)
    }
}

/// Base media library item wrapper (`MLItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlItem {
    id: MlItemId,
}

impl MlItem {
    pub const fn new(id: MlItemId) -> Self {
        Self { id }
    }

    pub const fn get_id(&self) -> MlItemId {
        self.id
    }
}

/// Query pagination parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub offset: u32,
    pub nb_results: u32,
}

impl VlcMlQueryParams {
    pub const fn new(offset: u32, nb_results: u32) -> Self {
        Self { offset, nb_results }
    }
}

/// Stubbed VLC testing environment (`VLCTestingEnv` in `vlc_stub_modules.hpp`).
#[derive(Debug, Default)]
pub struct VlcTestingEnv {
    pub initialized: bool,
    pub render_discovery_probe_enabled: bool,
}

impl VlcTestingEnv {
    pub fn new() -> Self {
        Self {
            initialized: false,
            render_discovery_probe_enabled: true,
        }
    }

    pub fn init(&mut self) -> bool {
        self.initialized = true;
        true
    }
}

/// Stubbed media library handle (`MediaLib`).
#[derive(Debug, Default)]
pub struct MediaLib {
    idle: bool,
    active: bool,
}

impl MediaLib {
    pub fn create_instance(env: &VlcTestingEnv) -> VlcResult<Self> {
        if !env.initialized {
            return Err(VlcError::NoObj);
        }
        Ok(Self {
            idle: true,
            active: true,
        })
    }

    pub fn kill_instance(&mut self) {
        self.active = false;
        self.idle = true;
    }

    pub const fn is_idle(&self) -> bool {
        self.idle
    }

    pub const fn is_active(&self) -> bool {
        self.active
    }
}

/// Loader operation contract mirroring `MLListCacheLoader::MLOp`.
pub trait MlOp {
    fn count(&self, ml: Option<&MediaLib>, query_params: &VlcMlQueryParams) -> usize;
    fn load(&self, ml: Option<&MediaLib>, query_params: &VlcMlQueryParams) -> Vec<MlItem>;
    fn load_item_by_id(&self, ml: Option<&MediaLib>, item_id: MlItemId) -> MlItem;
}

/// Cache loader wrapping an `MlOp` implementation (`MLListCacheLoader`).
pub struct MlListCacheLoader<O: MlOp> {
    pub op: O,
}

impl<O: MlOp> MlListCacheLoader<O> {
    pub const fn new(op: O) -> Self {
        Self { op }
    }

    pub fn count(&self, ml: Option<&MediaLib>, query_params: &VlcMlQueryParams) -> usize {
        self.op.count(ml, query_params)
    }

    pub fn load(&self, ml: Option<&MediaLib>, query_params: &VlcMlQueryParams) -> Vec<MlItem> {
        self.op.load(ml, query_params)
    }

    pub fn load_item_by_id(&self, ml: Option<&MediaLib>, item_id: MlItemId) -> MlItem {
        self.op.load_item_by_id(ml, item_id)
    }
}

/// Loader implementation for `MLTestModel` (`MLTestModel::Loader`).
pub struct MlTestModelLoader<'a> {
    model: &'a MLTestModel,
}

impl<'a> MlOp for MlTestModelLoader<'a> {
    fn count(&self, _ml: Option<&MediaLib>, _query_params: &VlcMlQueryParams) -> usize {
        self.model.items.len()
    }

    fn load(&self, _ml: Option<&MediaLib>, query_params: &VlcMlQueryParams) -> Vec<MlItem> {
        if self.model.items.is_empty() {
            return Vec::new();
        }

        let offset = query_params.offset as usize;
        if offset >= self.model.items.len() {
            return Vec::new();
        }

        let count = query_params.nb_results as usize;
        let max_index = cmp::min(
            offset.saturating_add(count),
            self.model.items.len() - 1,
        );

        let mut ret = Vec::with_capacity(max_index - offset + 1);
        for i in offset..=max_index {
            ret.push(MlItem::new(self.model.items[i]));
        }
        ret
    }

    fn load_item_by_id(&self, _ml: Option<&MediaLib>, item_id: MlItemId) -> MlItem {
        MlItem::new(item_id)
    }
}

type CountChangedHook = Box<dyn FnOnce(&mut MLTestModel)>;

/// Test media library model (`MLTestModel` subclassing `MLBaseModel`).
pub struct MLTestModel {
    items: Vec<MlItemId>,
    cache: Option<Vec<MlItem>>,
    old_cache: Option<Vec<MlItem>>,
    total_count: Option<usize>,
    chunk_size: usize,
    qml_initializing: bool,
    has_ml: bool,
    loading: bool,
    need_reload: bool,
    reset_requested: bool,
    pending_fetch_range: Option<VlcMlQueryParams>,
    count_changed_hooks: Vec<CountChangedHook>,
}

impl Default for MLTestModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MLTestModel {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            cache: None,
            old_cache: None,
            total_count: None,
            chunk_size: DEFAULT_ML_CHUNK_SIZE,
            qml_initializing: false,
            has_ml: false,
            loading: false,
            need_reload: false,
            reset_requested: false,
            pending_fetch_range: None,
            count_changed_hooks: Vec::new(),
        }
    }

    /// Mirrors `MLTestModel::itemRoleData`.
    pub fn item_role_data(&self, item: Option<&MlItem>, _role: i32) -> Option<MlItemId> {
        item.map(MlItem::get_id)
    }

    /// Mirrors `MLTestModel::appendRange(int64_t min, int64_t max)`.
    pub fn append_range(&mut self, min: i64, max: i64) {
        for i in min..=max {
            self.items.push(MlItemId::new(i, MlParentType::Unknown));
        }
        self.request_reset();
    }

    /// Mirrors `MLTestModel::updateItem(size_t position, int64_t id)`.
    pub fn update_item(&mut self, position: usize, id: i64) -> VlcResult<()> {
        if position >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "position {position} out of bounds (len={})",
                self.items.len()
            )));
        }
        let item_id = MlItemId::new(id, MlParentType::Unknown);
        self.items[position] = item_id;
        self.update_item_in_cache(item_id);
        Ok(())
    }

    /// Mirrors `MLTestModel::createMLLoader()`.
    pub fn create_ml_loader(&self) -> MlListCacheLoader<MlTestModelLoader<'_>> {
        MlListCacheLoader::new(MlTestModelLoader { model: self })
    }

    /// Mirrors `QQmlParserStatus::classBegin()`.
    pub fn class_begin(&mut self) {
        self.qml_initializing = true;
    }

    /// Mirrors `MLBaseModel::setMl(MediaLib *)`.
    pub fn set_ml(&mut self, ml: Option<&MediaLib>) {
        self.has_ml = ml.is_some_and(MediaLib::is_active);
        if !self.qml_initializing && self.has_ml {
            self.invalidate_cache();
        }
    }

    /// Mirrors `QQmlParserStatus::componentComplete()`.
    pub fn component_complete(&mut self) {
        self.qml_initializing = false;
        if self.has_ml {
            self.invalidate_cache();
            self.process_pending_tasks();
        }
    }

    /// Registers a single-shot hook for `countChanged` (e.g. `Qt::SingleShotConnection`).
    pub fn on_count_changed<F>(&mut self, cb: F)
    where
        F: FnOnce(&mut MLTestModel) + 'static,
    {
        self.count_changed_hooks.push(Box::new(cb));
    }

    /// Returns total known count (`MLBaseModel::getCount()`).
    pub fn get_count(&self) -> usize {
        self.total_count.unwrap_or(0)
    }

    /// Returns currently cached item count (`MLBaseModel::getLoadedCount()`).
    pub fn get_loaded_count(&self) -> usize {
        self.cache.as_ref().map_or(0, Vec::len)
    }

    /// Returns whether the model is currently loading (`MLBaseModel::loading()`).
    pub fn is_loading(&self) -> bool {
        !self.has_ml || self.loading || self.total_count.is_none()
    }

    /// Accesses row data (`MLBaseModel::data`), triggering `fetchMore` when
    /// `row` lies beyond the loaded cache chunk (`!6537` scenario).
    pub fn data(&mut self, row: usize, role: i32) -> Option<MlItemId> {
        let total = self.total_count?;
        if row >= total {
            return None;
        }

        if let Some(cache) = self.cache.as_ref()
            && let Some(item) = cache.get(row)
        {
            return self.item_role_data(Some(item), role);
        }

        // Referencing an index beyond the loaded chunk schedules a fetch-more task.
        self.schedule_fetch_more();
        None
    }

    /// Updates an item in cache if present, or flags reload when cache is deferred (`!6537`).
    pub fn update_item_in_cache(&mut self, item_id: MlItemId) {
        if let Some(cache) = self.cache.as_mut() {
            for (idx, item) in cache.iter_mut().enumerate() {
                if idx < self.items.len() && self.items[idx] == item_id {
                    *item = MlItem::new(item_id);
                    return;
                }
            }
        } else {
            self.need_reload = true;
        }
    }

    /// Resolves the row index of `id`, progressively loading chunks beyond the
    /// initial chunk size if needed (`MLBaseModel::getIndexFromId2`, `MR6926`).
    pub fn get_index_from_id2<F>(&mut self, id: MlItemId, cb: F)
    where
        F: FnOnce(Option<usize>),
    {
        loop {
            if let Some(cache) = self.cache.as_ref()
                && let Some(pos) = cache.iter().position(|item| item.get_id() == id)
            {
                cb(Some(pos));
                return;
            }

            let loaded = self.get_loaded_count();
            let total = self.get_count();
            if loaded >= total {
                cb(None);
                return;
            }

            self.schedule_fetch_more();
            self.resolve_pending_fetch();
        }
    }

    /// Returns a slice of cached items for inspection.
    pub fn cached_items(&self) -> &[MlItem] {
        self.cache.as_deref().unwrap_or(&[])
    }

    /// Returns the underlying source items.
    pub fn source_items(&self) -> &[MlItemId] {
        &self.items
    }

    fn request_reset(&mut self) {
        self.reset_requested = true;
        if self.cache.is_some() || self.loading {
            self.need_reload = true;
        }
    }

    fn invalidate_cache(&mut self) {
        if self.cache.is_some() {
            self.old_cache = self.cache.take();
        }
        self.need_reload = true;
        self.loading = true;
    }

    fn schedule_fetch_more(&mut self) {
        let loaded = self.get_loaded_count();
        let total = self.get_count();
        if loaded >= total || self.pending_fetch_range.is_some() {
            return;
        }
        let nb = cmp::min(self.chunk_size, total - loaded);
        if nb == 0 {
            return;
        }
        self.pending_fetch_range = Some(VlcMlQueryParams::new(
            loaded as u32,
            (nb - 1) as u32,
        ));
        if self.need_reload && self.cache.is_some() {
            // Mirrors `!6537`: moving active cache to `oldCache` before reload.
            self.old_cache = self.cache.take();
        }
    }

    fn resolve_pending_fetch(&mut self) {
        let Some(params) = self.pending_fetch_range.take() else {
            return;
        };

        let fetched = {
            let loader = self.create_ml_loader();
            loader.load(None, &params)
        };

        // Guard against null `m_cache` after `needReload` moved `cache` into `oldCache` (`!6537`).
        if let Some(cache) = self.cache.as_mut() {
            cache.extend(fetched);
        }
    }

    fn process_pending_tasks(&mut self) {
        // Phase 1: Count & initial chunk load (task n°1).
        let (total, initial_chunk) = {
            let loader = self.create_ml_loader();
            let params_count = VlcMlQueryParams::default();
            let total = loader.count(None, &params_count);
            let initial_len = cmp::min(self.chunk_size, total);
            let chunk = if initial_len == 0 {
                Vec::new()
            } else {
                let load_params = VlcMlQueryParams::new(0, (initial_len - 1) as u32);
                loader.load(None, &load_params)
            };
            (total, chunk)
        };

        self.total_count = Some(total);
        self.cache = Some(initial_chunk);
        self.need_reload = false;
        self.reset_requested = false;

        // Fire single-shot countChanged hooks (which may mutate the model & call `data(500)`).
        let hooks = std::mem::take(&mut self.count_changed_hooks);
        for hook in hooks {
            hook(self);
        }

        // Resolve any `fetch_more` queued by callbacks (task n°2, safe even if `cache` is None).
        self.resolve_pending_fetch();

        // If a callback triggered reload (`need_reload`), execute the follow-up count&load (task n°3).
        if self.need_reload || self.cache.is_none() {
            let (new_total, new_chunk) = {
                let loader = self.create_ml_loader();
                let total = loader.count(None, &VlcMlQueryParams::default());
                let initial_len = cmp::min(self.chunk_size, total);
                let chunk = if initial_len == 0 {
                    Vec::new()
                } else {
                    loader.load(None, &VlcMlQueryParams::new(0, (initial_len - 1) as u32))
                };
                (total, chunk)
            };
            self.total_count = Some(new_total);
            self.cache = Some(new_chunk);
            self.old_cache = None;
            self.need_reload = false;
        }

        self.loading = false;
    }
}

/// Test suite fixture mirroring `TestVLCMLModel`.
#[derive(Default)]
pub struct TestVlcMlModel {
    pub env: Option<VlcTestingEnv>,
    pub medialib: Option<MediaLib>,
    pub model: Option<MLTestModel>,
}

impl TestVlcMlModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn init_test_case(&mut self) -> bool {
        let mut env = VlcTestingEnv::new();
        let ok = env.init();
        self.env = Some(env);
        ok
    }

    pub fn cleanup_test_case(&mut self) {
        self.env = None;
    }

    pub fn init(&mut self) -> VlcResult<()> {
        let env = self.env.as_ref().ok_or(VlcError::NoObj)?;
        let medialib = MediaLib::create_instance(env)?;
        let mut model = MLTestModel::new();
        model.class_begin();
        model.set_ml(Some(&medialib));
        self.medialib = Some(medialib);
        self.model = Some(model);
        Ok(())
    }

    pub fn cleanup(&mut self) {
        self.model = None;
        if let Some(mut ml) = self.medialib.take() {
            ml.kill_instance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn test_model_recurse_update_from_slot() {
        let mut fixture = TestVlcMlModel::new();
        assert!(fixture.init_test_case());
        fixture.init().expect("fixture init should succeed");

        let model = fixture.model.as_mut().expect("model initialized");
        model.on_count_changed(|m| {
            m.update_item(13, 37)
                .expect("index 13 must be valid within 1..=1000");
            // Initial chunk loads 100 items; requesting row 500 triggers fetch-more.
            let _ = m.data(500, QT_DISPLAY_ROLE);
        });

        model.append_range(1, 1000);
        model.component_complete();

        assert_eq!(model.get_count(), 1000);
        assert!(!model.is_loading());
        assert_eq!(
            model.data(13, QT_DISPLAY_ROLE),
            Some(MlItemId::new(37, MlParentType::Unknown))
        );

        fixture.cleanup();
        fixture.cleanup_test_case();
    }

    #[test]
    fn test_get_index_from_id() {
        let mut fixture = TestVlcMlModel::new();
        assert!(fixture.init_test_case());
        fixture.init().expect("fixture init should succeed");

        let low: i64 = 1;
        let high: i64 = 300;
        let model = fixture.model.as_mut().expect("model initialized");
        model.append_range(low, high);
        model.component_complete();

        assert!(!model.is_loading());

        let row: Rc<Cell<Option<Option<usize>>>> = Rc::new(Cell::new(None));
        let make_cb = |slot: &Rc<Cell<Option<Option<usize>>>>| {
            let slot = Rc::clone(slot);
            move |idx: Option<usize>| slot.set(Some(idx))
        };

        // MR6926: look up an item beyond the initial 100-item chunk size.
        model.get_index_from_id2(MlItemId::new(high, MlParentType::Unknown), make_cb(&row));
        assert_eq!(row.get(), Some(Some((high - 1) as usize)));

        model.get_index_from_id2(MlItemId::new(low - 1, MlParentType::Unknown), make_cb(&row));
        assert_eq!(row.get(), Some(None));

        model.get_index_from_id2(MlItemId::new(low, MlParentType::Unknown), make_cb(&row));
        assert_eq!(row.get(), Some(Some((low - 1) as usize)));

        model.get_index_from_id2(MlItemId::new(high + 1, MlParentType::Unknown), make_cb(&row));
        assert_eq!(row.get(), Some(None));

        let mid = (low + high) / 2;
        model.get_index_from_id2(MlItemId::new(mid, MlParentType::Unknown), make_cb(&row));
        assert_eq!(row.get(), Some(Some((mid - 1) as usize)));

        fixture.cleanup();
        fixture.cleanup_test_case();
    }

    #[test]
    fn test_loader_bounds_and_item_role_data() {
        let mut model = MLTestModel::new();
        assert_eq!(model.item_role_data(None, QT_DISPLAY_ROLE), None);

        {
            let loader = model.create_ml_loader();
            assert_eq!(loader.count(None, &VlcMlQueryParams::default()), 0);
            assert!(loader.load(None, &VlcMlQueryParams::new(0, 10)).is_empty());
        }

        model.append_range(10, 14);
        let loader = model.create_ml_loader();
        assert_eq!(loader.count(None, &VlcMlQueryParams::default()), 5);

        let slice = loader.load(None, &VlcMlQueryParams::new(1, 2));
        assert_eq!(slice.len(), 3);
        assert_eq!(
            model.item_role_data(Some(&slice[0]), QT_DISPLAY_ROLE),
            Some(MlItemId::new(11, MlParentType::Unknown))
        );
        assert_eq!(
            loader.load_item_by_id(None, MlItemId::new(99, MlParentType::Album)).get_id(),
            MlItemId::new(99, MlParentType::Album)
        );
        assert!(loader.load(None, &VlcMlQueryParams::new(10, 5)).is_empty());
    }

    #[test]
    fn test_update_item_out_of_bounds_returns_error() {
        let mut model = MLTestModel::new();
        model.append_range(1, 5);
        let err = model.update_item(5, 42).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
