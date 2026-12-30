//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlrecentvideomodel.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlrecentvideomodel.cpp` (with companion
//!   declarations from `mlrecentvideomodel.hpp`, `mlvideomodel.hpp`, `mlbasemodel.hpp`,
//!   `mlevent.hpp`, `mlqmltypes.hpp`, `mlhelper.hpp`, and `include/vlc_media_library.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing).

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Sentinel ID for an uninitialized [`MlItemId`] (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Number of thumbnail slots per media item (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
pub enum VlcMlParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
}

/// Media classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media sub-classification (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Sorting criteria for media library queries (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    FileName = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// Thumbnail slot indices (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail availability status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Thumbnail metadata (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Typed item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    /// Creates a new [`MlItemId`].
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` when `id` is non-zero (`MLItemId::isValid()`).
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    /// Returns `true` when `parent_type` is not [`VlcMlParentType::Unknown`] (`MLItemId::hasParent()`).
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.parent_type {
            VlcMlParentType::Unknown => "UNKNOWN",
            VlcMlParentType::Album => "VLC_ML_PARENT_ALBUM",
            VlcMlParentType::Artist => "VLC_ML_PARENT_ARTIST",
            VlcMlParentType::Show => "VLC_ML_PARENT_SHOW",
            VlcMlParentType::Genre => "VLC_ML_PARENT_GENRE",
            VlcMlParentType::Group => "VLC_ML_PARENT_GROUP",
            VlcMlParentType::Folder => "VLC_ML_PARENT_FOLDER",
            VlcMlParentType::Playlist => "VLC_ML_PARENT_PLAYLIST",
        };
        write!(f, "{label} - {}", self.id)
    }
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
    /// Equivalent to `vlc_ml_query_params_create()`.
    pub fn create() -> Self {
        Self::default()
    }
}

/// Media record returned by the media library (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub title: String,
    pub filename: String,
    pub mrl: String,
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f32,
    pub is_favorite: bool,
    pub is_present: bool,
    pub file_size: i64,
    pub last_played_date: i64,
    pub insertion_date: i64,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubtype::Unknown,
            title: String::new(),
            filename: String::new(),
            mrl: String::new(),
            duration_ms: 0,
            play_count: 0,
            progress: 0.0,
            is_favorite: false,
            is_present: true,
            file_size: 0,
            last_played_date: 0,
            insertion_date: 0,
            thumbnails: [VlcMlThumbnail::default(), VlcMlThumbnail::default()],
        }
    }
}

/// Base item trait mirroring `MLItem`.
pub trait MlItem: Send + Sync {
    /// Returns the unique item identifier (`MLItem::getId()`).
    fn id(&self) -> MlItemId;

    /// Downcast support for concrete item types such as [`MlVideo`].
    fn as_any(&self) -> &dyn Any;
}

/// Video media item (`MLVideo`, constructed from `const vlc_ml_media_t *`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlVideo {
    pub item_id: MlItemId,
    pub title: String,
    pub filename: String,
    pub mrl: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub progress: f32,
    pub is_new: bool,
    pub is_favorite: bool,
    pub is_present: bool,
    pub file_size: i64,
    pub last_played_date: i64,
    pub insertion_date: i64,
    pub small_thumbnail: VlcMlThumbnail,
}

impl MlVideo {
    /// Constructs an [`MlVideo`] from a [`VlcMlMedia`] snapshot (`MLVideo(const vlc_ml_media_t*)`).
    pub fn from_media(media: &VlcMlMedia) -> Self {
        let is_new = media.play_count == 0 && media.progress <= 0.0;
        let duration = vlc_tick_from_ms(media.duration_ms.max(0));
        Self {
            item_id: MlItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone(),
            filename: media.filename.clone(),
            mrl: media.mrl.clone(),
            duration,
            play_count: media.play_count,
            progress: media.progress,
            is_new,
            is_favorite: media.is_favorite,
            is_present: media.is_present,
            file_size: media.file_size,
            last_played_date: media.last_played_date,
            insertion_date: media.insertion_date,
            small_thumbnail: media.thumbnails[VlcMlThumbnailSize::Small as usize].clone(),
        }
    }

    /// Returns whether this video is considered unwatched (`MLVideo::isNew()`).
    pub const fn is_new(&self) -> bool {
        self.is_new
    }

    /// Updates the local unwatched flag (`MLVideo::setIsNew()`).
    pub fn set_is_new(&mut self, is_new: bool) {
        self.is_new = is_new;
    }

    /// Updates the small cover thumbnail (`MLVideo::setSmallCover()`).
    pub fn set_small_cover(&mut self, status: VlcMlThumbnailStatus, mrl: impl Into<String>) {
        self.small_thumbnail.status = status;
        self.small_thumbnail.mrl = mrl.into();
    }
}

impl MlItem for MlVideo {
    fn id(&self) -> MlItemId {
        self.item_id
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Owned media library event (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    /// `VLC_ML_EVENT_HISTORY_CHANGED`
    HistoryChanged,
    /// `VLC_ML_EVENT_MEDIA_ADDED`
    MediaAdded {
        entity_id: i64,
        media_type: VlcMlMediaType,
        subtype: VlcMlMediaSubtype,
    },
    /// `VLC_ML_EVENT_MEDIA_UPDATED`
    MediaUpdated { entity_id: i64 },
    /// `VLC_ML_EVENT_MEDIA_DELETED`
    MediaDeleted { entity_id: i64 },
    /// `VLC_ML_EVENT_BACKGROUND_IDLE_CHANGED`
    BackgroundIdleChanged { idle: bool },
    /// `VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED`
    MediaThumbnailGenerated {
        media_id: i64,
        size: VlcMlThumbnailSize,
        success: bool,
        status: VlcMlThumbnailStatus,
        mrl: Option<String>,
    },
    /// Any other `vlc_ml_event_t` event code not directly handled here.
    Other(i32),
}

/// Signals / cache notifications emitted by [`MlRecentVideoModel::on_vlc_ml_event`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlModelSignal {
    /// Equivalent to `emit resetRequested()`.
    ResetRequested,
    /// Equivalent to `MLBaseModel::updateItemInCache(itemId)`.
    UpdateItemInCache(MlItemId),
    /// Equivalent to `MLBaseModel::deleteItemInCache(itemId)`.
    DeleteItemInCache(MlItemId),
    /// Equivalent to `MLBaseModel::thumbnailUpdated(...)` for an item present in cache.
    ThumbnailUpdated {
        item_id: MlItemId,
        mrl: String,
        status: VlcMlThumbnailStatus,
    },
}

/// Abstract media library backend required by [`RecentVideoLoader`] (`vlc_medialibrary_t*`).
pub trait VlcMediaLibrary: Send + Sync {
    /// `vlc_ml_count_video_history(ml, queryParams)`
    fn count_video_history(&self, query_params: &VlcMlQueryParams) -> usize;

    /// `vlc_ml_list_video_history(ml, queryParams)`.
    /// Returns `None` when the backend yields a null `vlc_ml_media_list_t*`.
    fn list_video_history(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlMedia>>;

    /// `vlc_ml_get_media(ml, itemId.id)`.
    fn get_media(&self, media_id: i64) -> Option<VlcMlMedia>;
}

/// Operation interface executed by [`MlListCacheLoader`] (`MLListCacheLoader::MLOp`).
pub trait MlOp: Send + Sync {
    /// Builds `vlc_ml_query_params_t` for the given window (`MLOp::getQueryParams()`).
    fn query_params(&self, offset: usize, limit: usize) -> VlcMlQueryParams;

    /// Counts items matching `query_params` (`MLOp::count()`).
    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize;

    /// Loads items matching `query_params` (`MLOp::load()`).
    fn load(
        &self,
        ml: &dyn VlcMediaLibrary,
        query_params: &VlcMlQueryParams,
    ) -> Vec<Box<dyn MlItem>>;

    /// Loads a single item by ID (`MLOp::loadItemById()`).
    fn load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MlItemId,
    ) -> Option<Box<dyn MlItem>>;
}

/// Cache loader pairing a model's [`MlOp`] implementation with query execution (`MLListCacheLoader`).
pub struct MlListCacheLoader {
    op: Arc<dyn MlOp>,
}

impl MlListCacheLoader {
    /// Creates a new [`MlListCacheLoader`] from a shared [`MlOp`].
    pub fn new(op: Arc<dyn MlOp>) -> Self {
        Self { op }
    }

    /// Returns a reference to the underlying [`MlOp`].
    pub fn op(&self) -> &dyn MlOp {
        self.op.as_ref()
    }

    /// Executes a count task synchronously against `ml`.
    pub fn count_task(&self, ml: &dyn VlcMediaLibrary) -> usize {
        let params = self.op.query_params(0, 0);
        self.op.count(ml, &params)
    }

    /// Executes a paged load task synchronously against `ml`.
    pub fn load_task(
        &self,
        ml: &dyn VlcMediaLibrary,
        offset: usize,
        limit: usize,
    ) -> Vec<Box<dyn MlItem>> {
        let params = self.op.query_params(offset, limit);
        self.op.load(ml, &params)
    }

    /// Executes a combined count-and-load task synchronously against `ml`.
    pub fn count_and_load_task(
        &self,
        ml: &dyn VlcMediaLibrary,
        offset: usize,
        limit: usize,
    ) -> (usize, Vec<Box<dyn MlItem>>) {
        let count_params = self.op.query_params(0, 0);
        let total = self.op.count(ml, &count_params);
        let load_params = self.op.query_params(offset, limit);
        let items = self.op.load(ml, &load_params);
        (total, items)
    }

    /// Executes a single-item lookup task synchronously against `ml`.
    pub fn load_item_by_id_task(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MlItemId,
    ) -> Option<Box<dyn MlItem>> {
        self.op.load_item_by_id(ml, item_id)
    }
}

/// Loader implementation for [`MlRecentVideoModel`] (`MLRecentVideoModel::Loader`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecentVideoLoader {
    pub parent: MlItemId,
    pub search_pattern: String,
    pub sort: VlcMlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
}

impl RecentVideoLoader {
    /// Captures the query configuration of an [`MlRecentVideoModel`].
    pub fn from_model(model: &MlRecentVideoModel) -> Self {
        Self {
            parent: model.parent_id,
            search_pattern: model.search_pattern.clone(),
            sort: model.sort,
            sort_desc: model.sort_desc,
            favorite_only: model.favorite_only,
        }
    }

    /// Fallible variant of `MLRecentVideoModel::Loader::loadItemById` returning
    /// [`VlcError::InvalidArg`] when `item_id.parent_type != VlcMlParentType::Unknown`.
    pub fn try_load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MlItemId,
    ) -> VlcResult<Option<Box<dyn MlItem>>> {
        if item_id.parent_type != VlcMlParentType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "MLRecentVideoModel::Loader::loadItemById expects VLC_ML_PARENT_UNKNOWN, got {:?}",
                item_id.parent_type
            )));
        }

        Ok(ml
            .get_media(item_id.id)
            .map(|media| Box::new(MlVideo::from_media(&media)) as Box<dyn MlItem>))
    }
}

impl MlOp for RecentVideoLoader {
    fn query_params(&self, offset: usize, limit: usize) -> VlcMlQueryParams {
        let mut params = VlcMlQueryParams::create();
        if !self.search_pattern.is_empty() {
            params.pattern = Some(self.search_pattern.clone());
        }
        params.nb_results = u32::try_from(limit).unwrap_or(u32::MAX);
        params.offset = u32::try_from(offset).unwrap_or(u32::MAX);
        params.sort = self.sort;
        params.desc = self.sort_desc;
        params.favorite_only = self.favorite_only;
        params
    }

    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize {
        ml.count_video_history(query_params)
    }

    fn load(
        &self,
        ml: &dyn VlcMediaLibrary,
        query_params: &VlcMlQueryParams,
    ) -> Vec<Box<dyn MlItem>> {
        let Some(media_list) = ml.list_video_history(query_params) else {
            return Vec::new();
        };

        let mut res: Vec<Box<dyn MlItem>> = Vec::with_capacity(media_list.len());
        for media in &media_list {
            res.push(Box::new(MlVideo::from_media(media)));
        }
        res
    }

    fn load_item_by_id(
        &self,
        ml: &dyn VlcMediaLibrary,
        item_id: MlItemId,
    ) -> Option<Box<dyn MlItem>> {
        assert_eq!(
            item_id.parent_type,
            VlcMlParentType::Unknown,
            "MLRecentVideoModel::Loader::loadItemById requires VLC_ML_PARENT_UNKNOWN"
        );
        let media = ml.get_media(item_id.id)?;
        Some(Box::new(MlVideo::from_media(&media)))
    }
}

/// Recent video media library list model (`MLRecentVideoModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlRecentVideoModel {
    pub parent_id: MlItemId,
    pub search_pattern: String,
    pub sort: VlcMlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
    pub ml_idle: bool,
    pub need_reset: bool,
    cached_ids: Vec<MlItemId>,
    emitted_signals: Vec<MlModelSignal>,
}

impl MlRecentVideoModel {
    /// Constructs a new [`MlRecentVideoModel`] (`MLRecentVideoModel::MLRecentVideoModel`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the [`MlListCacheLoader`] bound to [`RecentVideoLoader`]
    /// (`MLRecentVideoModel::createMLLoader()`).
    pub fn create_ml_loader(&self) -> MlListCacheLoader {
        MlListCacheLoader::new(Arc::new(RecentVideoLoader::from_model(self)))
    }

    /// Registers cached item IDs (mirrors cache membership consulted by `findInCache`).
    pub fn set_cached_ids(&mut self, ids: Vec<MlItemId>) {
        self.cached_ids = ids;
    }

    /// Drains and returns signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<MlModelSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    /// Returns a slice of signals emitted so far without draining.
    pub fn signals(&self) -> &[MlModelSignal] {
        &self.emitted_signals
    }

    /// Handles a media library event (`MLRecentVideoModel::onVlcMlEvent`).
    ///
    /// - `VLC_ML_EVENT_HISTORY_CHANGED` triggers `resetRequested()` and returns immediately.
    /// - All other events delegate to the `MLVideoModel::onVlcMlEvent` -> `MLBaseModel::onVlcMlEvent` chain.
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) {
        if matches!(event, MlEvent::HistoryChanged) {
            self.emitted_signals.push(MlModelSignal::ResetRequested);
            return;
        }

        self.on_video_model_event(event);
    }

    /// `MLVideoModel::onVlcMlEvent` delegation target.
    fn on_video_model_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::MediaAdded {
                media_type: VlcMlMediaType::Video,
                ..
            } => {
                self.emitted_signals.push(MlModelSignal::ResetRequested);
                return;
            }
            MlEvent::MediaUpdated { entity_id } => {
                let item_id = MlItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.emitted_signals
                    .push(MlModelSignal::UpdateItemInCache(item_id));
                return;
            }
            MlEvent::MediaDeleted { entity_id } => {
                let item_id = MlItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.cached_ids.retain(|id| *id != item_id);
                self.emitted_signals
                    .push(MlModelSignal::DeleteItemInCache(item_id));
                return;
            }
            _ => {}
        }

        self.on_base_model_event(event);
    }

    /// `MLBaseModel::onVlcMlEvent` delegation target.
    fn on_base_model_event(&mut self, event: &MlEvent) {
        match event {
            MlEvent::BackgroundIdleChanged { idle } => {
                self.ml_idle = *idle;
                if *idle && self.need_reset {
                    self.emitted_signals.push(MlModelSignal::ResetRequested);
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
                    let item_id = MlItemId::new(*media_id, VlcMlParentType::Unknown);
                    if self.cached_ids.contains(&item_id) {
                        self.emitted_signals.push(MlModelSignal::ThumbnailUpdated {
                            item_id,
                            mrl: mrl.clone().unwrap_or_default(),
                            status: *status,
                        });
                    }
                }
            }
            _ => {}
        }

        if self.ml_idle && self.need_reset {
            self.emitted_signals.push(MlModelSignal::ResetRequested);
            self.need_reset = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLib {
        history: Option<Vec<VlcMlMedia>>,
        all_media: Vec<VlcMlMedia>,
    }

    impl VlcMediaLibrary for MockMediaLib {
        fn count_video_history(&self, query_params: &VlcMlQueryParams) -> usize {
            let Some(items) = &self.history else {
                return 0;
            };
            items
                .iter()
                .filter(|m| !query_params.favorite_only || m.is_favorite)
                .count()
        }

        fn list_video_history(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlMedia>> {
            let items = self.history.as_ref()?;
            let filtered: Vec<VlcMlMedia> = items
                .iter()
                .filter(|m| !query_params.favorite_only || m.is_favorite)
                .skip(query_params.offset as usize)
                .take(if query_params.nb_results == 0 {
                    usize::MAX
                } else {
                    query_params.nb_results as usize
                })
                .cloned()
                .collect();
            Some(filtered)
        }

        fn get_media(&self, media_id: i64) -> Option<VlcMlMedia> {
            self.all_media.iter().find(|m| m.id == media_id).cloned()
        }
    }

    fn sample_media(id: i64, title: &str, favorite: bool) -> VlcMlMedia {
        VlcMlMedia {
            id,
            media_type: VlcMlMediaType::Video,
            subtype: VlcMlMediaSubtype::Unknown,
            title: title.to_string(),
            filename: format!("{title}.mkv"),
            mrl: format!("file:///videos/{title}.mkv"),
            duration_ms: 90_000,
            play_count: 1,
            progress: 0.5,
            is_favorite: favorite,
            ..VlcMlMedia::default()
        }
    }

    #[test]
    fn history_changed_emits_reset_and_other_events_delegate_to_video_model() {
        let mut model = MlRecentVideoModel::new();
        model.set_cached_ids(vec![MlItemId::new(10, VlcMlParentType::Unknown)]);

        model.on_vlc_ml_event(&MlEvent::HistoryChanged);
        assert_eq!(model.take_signals(), vec![MlModelSignal::ResetRequested]);

        // Video MediaAdded resets; Audio MediaAdded is ignored.
        model.on_vlc_ml_event(&MlEvent::MediaAdded {
            entity_id: 42,
            media_type: VlcMlMediaType::Video,
            subtype: VlcMlMediaSubtype::Movie,
        });
        model.on_vlc_ml_event(&MlEvent::MediaAdded {
            entity_id: 43,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
        });
        assert_eq!(model.take_signals(), vec![MlModelSignal::ResetRequested]);

        // MediaUpdated & MediaDeleted forward Unknown parent type IDs.
        model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 10 });
        model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 10 });
        assert_eq!(
            model.take_signals(),
            vec![
                MlModelSignal::UpdateItemInCache(MlItemId::new(10, VlcMlParentType::Unknown)),
                MlModelSignal::DeleteItemInCache(MlItemId::new(10, VlcMlParentType::Unknown)),
            ]
        );
    }

    #[test]
    fn loader_counts_and_loads_video_history_into_ml_videos() {
        let mut model = MlRecentVideoModel::new();
        model.search_pattern = "clip".to_string();
        model.sort = VlcMlSortingCriteria::LastModificationDate;
        model.sort_desc = true;
        model.favorite_only = true;

        let loader = model.create_ml_loader();
        let ml = MockMediaLib {
            history: Some(vec![
                sample_media(1, "clip_one", true),
                sample_media(2, "clip_two", false),
                sample_media(3, "clip_three", true),
            ]),
            all_media: Vec::new(),
        };

        let (total, items) = loader.count_and_load_task(&ml, 1, 1);
        assert_eq!(total, 2);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id(), MlItemId::new(3, VlcMlParentType::Unknown));

        let video = items[0].as_any().downcast_ref::<MlVideo>().expect("MlVideo");
        assert_eq!(video.title, "clip_three");
        assert_eq!(video.duration, vlc_tick_from_ms(90_000));
        assert!(!video.is_new());
    }

    #[test]
    fn loader_returns_empty_vec_when_media_list_is_null() {
        let model = MlRecentVideoModel::new();
        let loader = model.create_ml_loader();
        let ml = MockMediaLib {
            history: None,
            all_media: Vec::new(),
        };

        assert_eq!(loader.count_task(&ml), 0);
        assert!(loader.load_task(&ml, 0, 20).is_empty());
    }

    #[test]
    fn loader_load_item_by_id_validates_parent_type_and_fetches_media() {
        let model = MlRecentVideoModel::new();
        let loader = RecentVideoLoader::from_model(&model);
        let ml = MockMediaLib {
            history: None,
            all_media: vec![sample_media(77, "recent_movie", false)],
        };

        let invalid = MlItemId::new(77, VlcMlParentType::Album);
        assert!(matches!(
            loader.try_load_item_by_id(&ml, invalid),
            Err(VlcError::InvalidArg(_))
        ));

        let missing = MlItemId::new(999, VlcMlParentType::Unknown);
        assert!(loader.load_item_by_id(&ml, missing).is_none());

        let valid = MlItemId::new(77, VlcMlParentType::Unknown);
        let loaded = loader.load_item_by_id(&ml, valid).expect("media present");
        assert_eq!(loaded.id(), valid);
        let video = loaded.as_any().downcast_ref::<MlVideo>().expect("MlVideo");
        assert_eq!(video.filename, "recent_movie.mkv");
    }
}
