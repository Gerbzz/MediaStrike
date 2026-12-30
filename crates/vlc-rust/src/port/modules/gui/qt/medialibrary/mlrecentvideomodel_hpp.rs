//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlrecentvideomodel.hpp`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Upstream license: GPL-2.0-or-later (crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Declares [`MLRecentVideoModel`] and its nested [`Loader`] operation for
//! querying and observing recently played videos in the Qt medialibrary model.

use std::any::Any;
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel identifier representing an invalid `MLItemId`.
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Medialibrary parent container category (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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

/// Strongly typed medialibrary item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl MLItemId {
    /// Creates a new [`MLItemId`] from raw numeric ID and parent type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` when the item belongs to a non-unknown parent container.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// Sorting criteria for medialibrary queries (`vlc_ml_sorting_criteria_t`).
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
    Filename,
    TrackNumber,
    TrackId,
}

/// Medialibrary query pagination and filtering parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub search_pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
}

/// Event kinds emitted by the VLC medialibrary (`vlc_ml_event_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    HistoryChanged,
    MediaThumbnailGenerated,
    BackgroundIdleChanged,
    Other(i32),
}

/// Owned medialibrary event passed to `on_vlc_ml_event` (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLEvent {
    pub i_type: VlcMlEventType,
    pub entity_id: i64,
}

impl MLEvent {
    /// Constructs a new [`MLEvent`].
    pub const fn new(i_type: VlcMlEventType, entity_id: i64) -> Self {
        Self { i_type, entity_id }
    }
}

/// Abstract item stored in medialibrary list cache models (`MLItem`).
pub trait MLItem: Send + Sync {
    fn id(&self) -> MLItemId;
    fn title(&self) -> &str;
    fn as_any(&self) -> &dyn Any;
}

/// Video item materialized from `vlc_ml_media_t` (`MLVideo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MLVideo {
    pub id: MLItemId,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub is_favorite: bool,
    pub last_played_date: i64,
    pub meta: VlcMeta,
}

impl MLVideo {
    /// Creates a new [`MLVideo`] with default metadata and zero duration.
    pub fn new(id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            id: MLItemId::new(id, VlcMlParentType::Unknown),
            title: title.into(),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            play_count: 0,
            is_favorite: false,
            last_played_date: 0,
            meta: VlcMeta::new(),
        }
    }
}

impl MLItem for MLVideo {
    fn id(&self) -> MLItemId {
        self.id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Abstract backend interface representing `vlc_medialibrary_t`.
pub trait VlcMediaLibrary {
    fn count_video_history(&self, query_params: &VlcMlQueryParams) -> usize;
    fn list_video_history(&self, query_params: &VlcMlQueryParams) -> Vec<MLVideo>;
    fn get_media(&self, media_id: i64) -> Option<MLVideo>;
}

/// Medialibrary cache loader operation trait (`MLListCacheLoader::MLOp`).
pub trait MLOp: Send + Sync {
    fn query_params(&self, index: usize, count: usize) -> VlcMlQueryParams;
    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize;
    fn load(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> Vec<Box<dyn MLItem>>;
    fn load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MLItemId,
    ) -> VlcResult<Option<Box<dyn MLItem>>>;
}

/// Cache loader binding an [`MLOp`] implementation (`MLListCacheLoader`).
pub struct MLListCacheLoader {
    op: Arc<dyn MLOp>,
}

impl MLListCacheLoader {
    /// Creates a new [`MLListCacheLoader`] wrapping `op`.
    pub fn new(op: Arc<dyn MLOp>) -> Self {
        Self { op }
    }

    /// Returns the underlying operation trait object.
    pub fn op(&self) -> &dyn MLOp {
        self.op.as_ref()
    }

    /// Counts items matching the loader's query parameters.
    pub fn count(&self, ml: &dyn VlcMediaLibrary) -> usize {
        let params = self.op.query_params(0, 0);
        self.op.count(ml, &params)
    }

    /// Loads a page of items at `offset` with up to `limit` items.
    pub fn load(&self, ml: &dyn VlcMediaLibrary, offset: usize, limit: usize) -> Vec<Box<dyn MLItem>> {
        let params = self.op.query_params(offset, limit);
        self.op.load(ml, &params)
    }

    /// Loads a single item by its [`MLItemId`].
    pub fn load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MLItemId,
    ) -> VlcResult<Option<Box<dyn MLItem>>> {
        self.op.load_item_by_id(ml, item_id)
    }
}

/// Loader implementation for [`MLRecentVideoModel`] (`MLRecentVideoModel::Loader`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Loader {
    pub parent: MLItemId,
    pub search_pattern: String,
    pub sort: VlcMlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
}

impl Loader {
    /// Creates a [`Loader`] with explicit query parameters.
    pub fn new(
        parent: MLItemId,
        search_pattern: impl Into<String>,
        sort: VlcMlSortingCriteria,
        sort_desc: bool,
        favorite_only: bool,
    ) -> Self {
        Self {
            parent,
            search_pattern: search_pattern.into(),
            sort,
            sort_desc,
            favorite_only,
        }
    }

    /// Constructs a [`Loader`] capturing query state from [`MLRecentVideoModel`].
    pub fn from_model(model: &MLRecentVideoModel) -> Self {
        Self {
            parent: model.parent_id,
            search_pattern: model.search_pattern.clone(),
            sort: model.sort_criteria,
            sort_desc: model.sort_desc,
            favorite_only: model.favorite_only,
        }
    }
}

impl MLOp for Loader {
    fn query_params(&self, index: usize, count: usize) -> VlcMlQueryParams {
        let search_pattern = if self.search_pattern.is_empty() {
            None
        } else {
            Some(self.search_pattern.clone())
        };
        VlcMlQueryParams {
            search_pattern,
            nb_results: u32::try_from(count).unwrap_or(u32::MAX),
            offset: u32::try_from(index).unwrap_or(u32::MAX),
            sort: self.sort,
            desc: self.sort_desc,
            favorite_only: self.favorite_only,
        }
    }

    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize {
        ml.count_video_history(query_params)
    }

    fn load(
        &self,
        ml: &dyn VlcMediaLibrary,
        query_params: &VlcMlQueryParams,
    ) -> Vec<Box<dyn MLItem>> {
        ml.list_video_history(query_params)
            .into_iter()
            .map(|video| Box::new(video) as Box<dyn MLItem>)
            .collect()
    }

    fn load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MLItemId,
    ) -> VlcResult<Option<Box<dyn MLItem>>> {
        if item_id.parent_type != VlcMlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLRecentVideoModel::Loader requires VLC_ML_PARENT_UNKNOWN".to_string(),
            ));
        }
        Ok(ml
            .get_media(item_id.id)
            .map(|video| Box::new(video) as Box<dyn MLItem>))
    }
}

/// Qt medialibrary model for recently played videos (`MLRecentVideoModel : public MLVideoModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLRecentVideoModel {
    pub parent_id: MLItemId,
    pub search_pattern: String,
    pub sort_criteria: VlcMlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
    pub reset_requested: bool,
    pub need_reset: bool,
    pub updated_item_ids: Vec<i64>,
    pub deleted_item_ids: Vec<i64>,
}

impl MLRecentVideoModel {
    /// Constructs a new [`MLRecentVideoModel`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the [`MLListCacheLoader`] bound to this model's [`Loader`].
    pub fn create_ml_loader(&self) -> MLListCacheLoader {
        MLListCacheLoader::new(Arc::new(Loader::from_model(self)))
    }

    /// Handles medialibrary events, requesting a model reset on history changes
    /// and otherwise delegating to [`MLVideoModel`](Self::on_video_model_event) semantics.
    pub fn on_vlc_ml_event(&mut self, event: &MLEvent) {
        if event.i_type == VlcMlEventType::HistoryChanged {
            self.reset_requested = true;
            return;
        }
        self.on_video_model_event(event);
    }

    /// Consumes and returns whether a model reset was requested.
    pub fn take_reset_requested(&mut self) -> bool {
        let was_requested = self.reset_requested;
        self.reset_requested = false;
        was_requested
    }

    fn on_video_model_event(&mut self, event: &MLEvent) {
        match event.i_type {
            VlcMlEventType::MediaAdded => {
                self.need_reset = true;
            }
            VlcMlEventType::MediaUpdated => {
                if !self.updated_item_ids.contains(&event.entity_id) {
                    self.updated_item_ids.push(event.entity_id);
                }
            }
            VlcMlEventType::MediaDeleted => {
                if !self.deleted_item_ids.contains(&event.entity_id) {
                    self.deleted_item_ids.push(event.entity_id);
                }
            }
            VlcMlEventType::HistoryChanged => {
                self.reset_requested = true;
            }
            VlcMlEventType::MediaThumbnailGenerated
            | VlcMlEventType::BackgroundIdleChanged
            | VlcMlEventType::Other(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLibrary {
        videos: Vec<MLVideo>,
    }

    impl MockMediaLibrary {
        fn filter_videos(&self, params: &VlcMlQueryParams) -> Vec<MLVideo> {
            let mut items: Vec<MLVideo> = self
                .videos
                .iter()
                .filter(|v| !params.favorite_only || v.is_favorite)
                .filter(|v| match &params.search_pattern {
                    Some(pat) if !pat.is_empty() => {
                        v.title.to_lowercase().contains(&pat.to_lowercase())
                    }
                    _ => true,
                })
                .cloned()
                .collect();

            if params.desc {
                items.sort_by(|a, b| b.last_played_date.cmp(&a.last_played_date));
            } else {
                items.sort_by(|a, b| a.last_played_date.cmp(&b.last_played_date));
            }

            let offset = params.offset as usize;
            let iter = items.into_iter().skip(offset);
            if params.nb_results > 0 {
                iter.take(params.nb_results as usize).collect()
            } else {
                iter.collect()
            }
        }
    }

    impl VlcMediaLibrary for MockMediaLibrary {
        fn count_video_history(&self, query_params: &VlcMlQueryParams) -> usize {
            let mut count_params = query_params.clone();
            count_params.offset = 0;
            count_params.nb_results = 0;
            self.filter_videos(&count_params).len()
        }

        fn list_video_history(&self, query_params: &VlcMlQueryParams) -> Vec<MLVideo> {
            self.filter_videos(query_params)
        }

        fn get_media(&self, media_id: i64) -> Option<MLVideo> {
            self.videos.iter().find(|v| v.id.id == media_id).cloned()
        }
    }

    fn sample_ml() -> MockMediaLibrary {
        let mut v1 = MLVideo::new(10, "Big Buck Bunny", "file:///bunny.mp4");
        v1.duration = vlc_tick_from_sec(596);
        v1.last_played_date = 100;
        v1.is_favorite = true;

        let mut v2 = MLVideo::new(20, "Sintel", "file:///sintel.mkv");
        v2.duration = vlc_tick_from_sec(888);
        v2.last_played_date = 200;

        MockMediaLibrary {
            videos: vec![v1, v2],
        }
    }

    #[test]
    fn loader_counts_and_loads_recent_videos() {
        let ml = sample_ml();
        let mut model = MLRecentVideoModel::new();
        model.sort_desc = true;
        let loader = model.create_ml_loader();

        assert_eq!(loader.count(&ml), 2);

        let items = loader.load(&ml, 0, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id(), MLItemId::new(20, VlcMlParentType::Unknown));
        assert_eq!(items[0].title(), "Sintel");
    }

    #[test]
    fn loader_item_by_id_enforces_unknown_parent() {
        let ml = sample_ml();
        let model = MLRecentVideoModel::new();
        let loader = model.create_ml_loader();

        let found = loader
            .load_item_by_id(&ml, MLItemId::new(10, VlcMlParentType::Unknown))
            .expect("valid parent type should succeed")
            .expect("item 10 should exist");
        assert_eq!(found.title(), "Big Buck Bunny");

        let missing = loader
            .load_item_by_id(&ml, MLItemId::new(999, VlcMlParentType::Unknown))
            .expect("missing item is Ok(None)");
        assert!(missing.is_none());

        let bad_parent = loader.load_item_by_id(&ml, MLItemId::new(10, VlcMlParentType::Album));
        assert!(matches!(bad_parent, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn history_changed_event_triggers_reset_and_delegates_others() {
        let mut model = MLRecentVideoModel::new();

        model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::MediaUpdated, 42));
        assert!(!model.reset_requested);
        assert_eq!(model.updated_item_ids, vec![42]);

        model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::HistoryChanged, 0));
        assert!(model.reset_requested);
        assert!(model.take_reset_requested());
        assert!(!model.take_reset_requested());
    }

    #[test]
    fn loader_respects_search_and_favorite_filters() {
        let ml = sample_ml();
        let mut model = MLRecentVideoModel::new();
        model.favorite_only = true;
        model.search_pattern = "bunny".to_string();
        let loader = model.create_ml_loader();

        assert_eq!(loader.count(&ml), 1);
        let items = loader.load(&ml, 0, 10);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id().id, 10);
    }
}
