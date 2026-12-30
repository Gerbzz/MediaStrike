//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideomodel.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlvideomodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later crate boundary)
//!
//! This module provides a 100% self-contained safe pure-Rust representation of
//! `MLVideoModel`, its QML item role enumeration (`Roles`), medialibrary loader
//! (`MLVideoModel::Loader`), sorting criteria mapping, thumbnail lifecycle, and
//! medialibrary event handling.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Base Qt `Qt::UserRole` offset (`0x0100` = 256).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Base media model roles inherited from `MLMediaModel::Roles` (`mlmediamodel.hpp`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MediaRole {
    MediaId = QT_USER_ROLE,
    MediaTitle,
    MediaTitleFirstSymbol,
    MediaFilename,
    MediaSmallCover,
    MediaDuration,
    MediaMrl,
    MediaIsVideo,
    MediaIsFavorite,
    MediaIsLocal,
    MediaProgress,
    MediaPlaycount,
    MediaLastPlayedDate,
    MediaIsDeletableFile,
}

/// Sentinel role count exported by `MLMediaModel::MEDIA_ROLES_COUNT` (`270`).
pub const MEDIA_ROLES_COUNT: i32 = MediaRole::MediaIsDeletableFile as i32 + 1;

impl MediaRole {
    /// Convert a raw integer role identifier to a `MediaRole`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::MediaId as i32 => Some(Self::MediaId),
            x if x == Self::MediaTitle as i32 => Some(Self::MediaTitle),
            x if x == Self::MediaTitleFirstSymbol as i32 => Some(Self::MediaTitleFirstSymbol),
            x if x == Self::MediaFilename as i32 => Some(Self::MediaFilename),
            x if x == Self::MediaSmallCover as i32 => Some(Self::MediaSmallCover),
            x if x == Self::MediaDuration as i32 => Some(Self::MediaDuration),
            x if x == Self::MediaMrl as i32 => Some(Self::MediaMrl),
            x if x == Self::MediaIsVideo as i32 => Some(Self::MediaIsVideo),
            x if x == Self::MediaIsFavorite as i32 => Some(Self::MediaIsFavorite),
            x if x == Self::MediaIsLocal as i32 => Some(Self::MediaIsLocal),
            x if x == Self::MediaProgress as i32 => Some(Self::MediaProgress),
            x if x == Self::MediaPlaycount as i32 => Some(Self::MediaPlaycount),
            x if x == Self::MediaLastPlayedDate as i32 => Some(Self::MediaLastPlayedDate),
            x if x == Self::MediaIsDeletableFile as i32 => Some(Self::MediaIsDeletableFile),
            _ => None,
        }
    }

    /// Canonical QML role name corresponding to each base `MLMediaModel` role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::MediaId => "id",
            Self::MediaTitle => "title",
            Self::MediaTitleFirstSymbol => "title_first_symbol",
            Self::MediaFilename => "fileName",
            Self::MediaSmallCover => "small_cover",
            Self::MediaDuration => "duration",
            Self::MediaMrl => "mrl",
            Self::MediaIsVideo => "isVideo",
            Self::MediaIsFavorite => "isFavorite",
            Self::MediaIsLocal => "isLocal",
            Self::MediaProgress => "progress",
            Self::MediaPlaycount => "playcount",
            Self::MediaLastPlayedDate => "last_played_date",
            Self::MediaIsDeletableFile => "isDeletableFile",
        }
    }
}

/// Video-specific item roles matching `MLVideoModel::Roles`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VideoRole {
    /// Legacy alias for `MEDIA_SMALL_COVER` (`VIDEO_THUMBNAIL = MLMediaModel::MEDIA_ROLES_COUNT`).
    Thumbnail = MEDIA_ROLES_COUNT,
    IsNew,
    Resolution,
    Channel,
    DisplayMrl,
    FileSize,
    VideoTrack,
    AudioTrack,
    SubtitleTrack,
}

/// Alias preserving upstream `MLVideoModel::Roles` naming.
pub type Roles = VideoRole;

/// Sentinel role count matching `MLVideoModel::VIDEO_ROLES_COUNT`.
pub const VIDEO_ROLES_COUNT: i32 = VideoRole::SubtitleTrack as i32 + 1;

impl VideoRole {
    /// All video roles in declaration order.
    pub const ALL: [Self; 9] = [
        Self::Thumbnail,
        Self::IsNew,
        Self::Resolution,
        Self::Channel,
        Self::DisplayMrl,
        Self::FileSize,
        Self::VideoTrack,
        Self::AudioTrack,
        Self::SubtitleTrack,
    ];

    /// Convert a raw integer role identifier to a `VideoRole`, if valid.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::Thumbnail as i32 => Some(Self::Thumbnail),
            x if x == Self::IsNew as i32 => Some(Self::IsNew),
            x if x == Self::Resolution as i32 => Some(Self::Resolution),
            x if x == Self::Channel as i32 => Some(Self::Channel),
            x if x == Self::DisplayMrl as i32 => Some(Self::DisplayMrl),
            x if x == Self::FileSize as i32 => Some(Self::FileSize),
            x if x == Self::VideoTrack as i32 => Some(Self::VideoTrack),
            x if x == Self::AudioTrack as i32 => Some(Self::AudioTrack),
            x if x == Self::SubtitleTrack as i32 => Some(Self::SubtitleTrack),
            _ => None,
        }
    }

    /// Canonical QML role name matching `MLVideoModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::Thumbnail => "thumbnail",
            Self::IsNew => "isNew",
            Self::Resolution => "resolution_name",
            Self::Channel => "channel",
            Self::DisplayMrl => "display_mrl",
            Self::FileSize => "fileSize",
            Self::VideoTrack => "videoDesc",
            Self::AudioTrack => "audioDesc",
            Self::SubtitleTrack => "subtitleDesc",
        }
    }
}

/// Parent container type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    Folder,
    Group,
}

/// Unique medialibrary item / parent identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }
}

/// Thumbnail generation state (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    Crash,
    PersistentFailure,
}

/// Thumbnail size category (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailSizeType {
    #[default]
    Small,
    Banner,
}

/// Medialibrary sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    Artist,
    PlayCount,
    Album,
    Filename,
    TrackNumber,
    TrackId,
}

/// Query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub nb_results: u32,
    pub offset: u32,
}

/// Media type classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Medialibrary event payload (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    MediaAdded { media_type: MlMediaType },
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    Other,
}

/// Action resulting from `MLVideoModel::onVlcMlEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEventAction {
    None,
    ResetRequested,
    UpdateItem(MlItemId),
    DeleteItem(MlItemId),
    ForwardToBase,
}

/// Lightweight model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MlModelIndex {
    pub row: usize,
    pub column: usize,
    pub valid: bool,
}

impl MlModelIndex {
    pub const fn new(row: usize, column: usize) -> Self {
        Self {
            row,
            column,
            valid: true,
        }
    }

    pub const fn invalid() -> Self {
        Self {
            row: 0,
            column: 0,
            valid: false,
        }
    }
}

/// Video elementary track descriptor (`VideoDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoTrackDesc {
    pub codec: VlcFourcc,
    pub language: String,
    pub fps: VlcRational,
    pub width: u32,
    pub height: u32,
}

/// Audio elementary track descriptor (`AudioDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioTrackDesc {
    pub codec: VlcFourcc,
    pub language: String,
    pub nb_channels: u32,
    pub sample_rate: u32,
}

/// Subtitle elementary track descriptor (`SubtitleDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubtitleTrackDesc {
    pub codec: VlcFourcc,
    pub language: String,
    pub encoding: String,
}

/// Pure-Rust representation of `MLVideo` (derived from `MLMedia` / `MLItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlVideoItem {
    pub id: MlItemId,
    pub parent_id: Option<MlItemId>,
    pub title: String,
    pub title_first_symbol: String,
    pub filename: String,
    pub small_cover: String,
    pub small_cover_status: MlThumbnailStatus,
    pub duration: VlcTick,
    pub mrl: String,
    pub is_favorite: bool,
    pub is_local: bool,
    pub progress: f32,
    pub play_count: u32,
    pub last_played_date: i64,
    pub insertion_date: i64,
    pub is_deletable_file: bool,
    pub is_new: bool,
    pub resolution_name: String,
    pub channel: String,
    pub display_mrl: String,
    pub file_size: i64,
    pub video_tracks: Vec<VideoTrackDesc>,
    pub audio_tracks: Vec<AudioTrackDesc>,
    pub subtitle_tracks: Vec<SubtitleTrackDesc>,
}

impl MlVideoItem {
    /// Construct a new video item with sensible defaults for optional metadata.
    pub fn new(id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        let title_str = title.into();
        let mrl_str = mrl.into();
        let first_symbol = title_str
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "#".to_string());
        let filename = mrl_str
            .rsplit('/')
            .next()
            .unwrap_or(&mrl_str)
            .to_string();

        Self {
            id: MlItemId::new(id, MlParentType::Unknown),
            parent_id: None,
            title: title_str,
            title_first_symbol: first_symbol,
            filename,
            small_cover: String::new(),
            small_cover_status: MlThumbnailStatus::Missing,
            duration: 0,
            mrl: mrl_str.clone(),
            is_favorite: false,
            is_local: mrl_str.starts_with("file://") || !mrl_str.contains("://"),
            progress: 0.0,
            play_count: 0,
            last_played_date: 0,
            insertion_date: 0,
            is_deletable_file: false,
            is_new: true,
            resolution_name: String::new(),
            channel: String::new(),
            display_mrl: mrl_str,
            file_size: 0,
            video_tracks: Vec::new(),
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
        }
    }

    /// Update small cover state (`MLVideo::setSmallCover`).
    pub fn set_small_cover(&mut self, status: MlThumbnailStatus, mrl: impl Into<String>) {
        self.small_cover_status = status;
        self.small_cover = mrl.into();
    }

    /// Update new/unplayed status (`MLVideo::setIsNew`).
    pub fn set_is_new(&mut self, is_new: bool) {
        self.is_new = is_new;
    }
}

/// Typed role data returned by `MLVideoModel::itemRoleData`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelRoleData {
    Null,
    Bool(bool),
    Int(i64),
    Float(f32),
    String(String),
    Tick(VlcTick),
    ItemId(MlItemId),
    VideoTracks(Vec<VideoTrackDesc>),
    AudioTracks(Vec<AudioTrackDesc>),
    SubtitleTracks(Vec<SubtitleTrackDesc>),
}

impl ModelRoleData {
    /// Convert scalar variants into `crate::prelude::VlcValue`.
    pub fn to_vlc_value(&self) -> Option<VlcValue> {
        match self {
            Self::Null => Some(VlcValue::Void),
            Self::Bool(b) => Some(VlcValue::Bool(*b)),
            Self::Int(i) => Some(VlcValue::Int(*i)),
            Self::Float(f) => Some(VlcValue::Float(*f)),
            Self::String(s) => Some(VlcValue::String(s.clone())),
            Self::Tick(t) => Some(VlcValue::Int(*t)),
            Self::ItemId(id) => Some(VlcValue::Int(id.id)),
            Self::VideoTracks(_) | Self::AudioTracks(_) | Self::SubtitleTracks(_) => None,
        }
    }
}

/// Abstract medialibrary backend corresponding to `vlc_medialibrary_t`.
pub trait MlMediaLibrary {
    fn count_video_media(&self, query_params: &MlQueryParams) -> usize;
    fn count_video_of(&self, query_params: &MlQueryParams, parent: MlItemId) -> usize;
    fn list_video_media(&self, query_params: &MlQueryParams) -> Vec<MlVideoItem>;
    fn list_video_of(&self, query_params: &MlQueryParams, parent: MlItemId) -> Vec<MlVideoItem>;
    fn get_video_by_id(&self, item_id: MlItemId) -> Option<MlVideoItem>;
    fn set_media_played(&mut self, id: i64, played: bool) -> VlcResult<()>;
    fn generate_thumbnail(
        &mut self,
        id: u64,
        size_type: MlThumbnailSizeType,
        desired_width: u32,
        desired_height: u32,
        position: f32,
    ) -> VlcResult<()>;
}

/// Recorded thumbnail generation request in `InMemoryMediaLibrary`.
#[derive(Debug, Clone, PartialEq)]
pub struct ThumbnailRequest {
    pub media_id: u64,
    pub size_type: MlThumbnailSizeType,
    pub desired_width: u32,
    pub desired_height: u32,
    pub position: f32,
}

/// Deterministic in-memory `MlMediaLibrary` implementation for standalone/test usage.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    videos: Vec<MlVideoItem>,
    pub thumbnail_requests: Vec<ThumbnailRequest>,
}

impl InMemoryMediaLibrary {
    pub fn new(videos: Vec<MlVideoItem>) -> Self {
        Self {
            videos,
            thumbnail_requests: Vec::new(),
        }
    }

    pub fn push(&mut self, item: MlVideoItem) {
        self.videos.push(item);
    }

    fn filter_and_sort(&self, query_params: &MlQueryParams, parent: Option<MlItemId>) -> Vec<MlVideoItem> {
        let mut filtered: Vec<MlVideoItem> = self
            .videos
            .iter()
            .filter(|v| match parent {
                Some(p) if p.id > 0 => v.parent_id == Some(p),
                _ => true,
            })
            .filter(|v| match &query_params.search_pattern {
                Some(pat) if !pat.is_empty() => {
                    let needle = pat.to_lowercase();
                    v.title.to_lowercase().contains(&needle)
                        || v.filename.to_lowercase().contains(&needle)
                }
                _ => true,
            })
            .cloned()
            .collect();

        match query_params.sort {
            MlSortingCriteria::Alpha => filtered.sort_by(|a, b| a.title.cmp(&b.title)),
            MlSortingCriteria::Duration => filtered.sort_by_key(|v| v.duration),
            MlSortingCriteria::PlayCount => filtered.sort_by_key(|v| v.play_count),
            MlSortingCriteria::InsertionDate => filtered.sort_by_key(|v| v.insertion_date),
            MlSortingCriteria::FileSize => filtered.sort_by_key(|v| v.file_size),
            MlSortingCriteria::Filename => filtered.sort_by(|a, b| a.filename.cmp(&b.filename)),
            _ => filtered.sort_by_key(|v| v.id.id),
        }

        if query_params.desc {
            filtered.reverse();
        }

        let offset = query_params.offset as usize;
        let iter = filtered.into_iter().skip(offset);
        if query_params.nb_results > 0 {
            iter.take(query_params.nb_results as usize).collect()
        } else {
            iter.collect()
        }
    }
}

impl MlMediaLibrary for InMemoryMediaLibrary {
    fn count_video_media(&self, query_params: &MlQueryParams) -> usize {
        self.filter_and_sort(query_params, None).len()
    }

    fn count_video_of(&self, query_params: &MlQueryParams, parent: MlItemId) -> usize {
        self.filter_and_sort(query_params, Some(parent)).len()
    }

    fn list_video_media(&self, query_params: &MlQueryParams) -> Vec<MlVideoItem> {
        self.filter_and_sort(query_params, None)
    }

    fn list_video_of(&self, query_params: &MlQueryParams, parent: MlItemId) -> Vec<MlVideoItem> {
        self.filter_and_sort(query_params, Some(parent))
    }

    fn get_video_by_id(&self, item_id: MlItemId) -> Option<MlVideoItem> {
        self.videos.iter().find(|v| v.id.id == item_id.id).cloned()
    }

    fn set_media_played(&mut self, id: i64, played: bool) -> VlcResult<()> {
        let item = self
            .videos
            .iter_mut()
            .find(|v| v.id.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("video id {id}")))?;
        item.set_is_new(!played);
        if played {
            item.play_count = item.play_count.saturating_add(1);
        }
        Ok(())
    }

    fn generate_thumbnail(
        &mut self,
        id: u64,
        size_type: MlThumbnailSizeType,
        desired_width: u32,
        desired_height: u32,
        position: f32,
    ) -> VlcResult<()> {
        let exists = self.videos.iter().any(|v| v.id.id == id as i64);
        if !exists {
            return Err(VlcError::NotFound(format!("video id {id}")));
        }
        self.thumbnail_requests.push(ThumbnailRequest {
            media_id: id,
            size_type,
            desired_width,
            desired_height,
            position,
        });
        Ok(())
    }
}

/// Loader operation interface matching `MLListCacheLoader::MLOp`.
pub trait MlLoaderOp {
    fn count(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> usize;
    fn load(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> Vec<MlVideoItem>;
    fn load_item_by_id(
        &self,
        ml: &dyn MlMediaLibrary,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlVideoItem>>;
}

/// Cache loader implementation matching `MLVideoModel::Loader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlVideoLoader {
    pub parent: MlItemId,
}

impl MlVideoLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }
}

impl MlLoaderOp for MlVideoLoader {
    fn count(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> usize {
        if self.parent.id <= 0 {
            ml.count_video_media(query_params)
        } else {
            ml.count_video_of(query_params, self.parent)
        }
    }

    fn load(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> Vec<MlVideoItem> {
        if self.parent.id <= 0 {
            ml.list_video_media(query_params)
        } else {
            ml.list_video_of(query_params, self.parent)
        }
    }

    fn load_item_by_id(
        &self,
        ml: &dyn MlMediaLibrary,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlVideoItem>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLVideoModel::Loader::loadItemById expects VLC_ML_PARENT_UNKNOWN".to_string(),
            ));
        }
        Ok(ml.get_video_by_id(item_id))
    }
}

/// Wrapper returned by `MLVideoModel::createMLLoader()`.
pub struct MlListCacheLoader {
    op: Box<dyn MlLoaderOp + Send + Sync>,
}

impl MlListCacheLoader {
    pub fn new<T: MlLoaderOp + Send + Sync + 'static>(op: T) -> Self {
        Self { op: Box::new(op) }
    }

    pub fn count(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> usize {
        self.op.count(ml, query_params)
    }

    pub fn load(&self, ml: &dyn MlMediaLibrary, query_params: &MlQueryParams) -> Vec<MlVideoItem> {
        self.op.load(ml, query_params)
    }

    pub fn load_item_by_id(
        &self,
        ml: &dyn MlMediaLibrary,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlVideoItem>> {
        self.op.load_item_by_id(ml, item_id)
    }
}

/// Pure-Rust port of `MLVideoModel` (`modules/gui/qt/medialibrary/mlvideomodel.hpp`).
#[derive(Debug, Clone)]
pub struct MlVideoModel {
    parent_id: MlItemId,
    items: Vec<MlVideoItem>,
    media_lib: Option<Arc<Mutex<InMemoryMediaLibrary>>>,
    data_changed_events: Vec<(MlModelIndex, Vec<i32>)>,
    reset_requested_count: usize,
    pending_updates: Vec<MlItemId>,
    pending_deletes: Vec<MlItemId>,
}

impl Default for MlVideoModel {
    fn default() -> Self {
        Self::new(MlItemId::default())
    }
}

impl MlVideoModel {
    pub const VIDEO_THUMBNAIL: i32 = VideoRole::Thumbnail as i32;
    pub const VIDEO_IS_NEW: i32 = VideoRole::IsNew as i32;
    pub const VIDEO_RESOLUTION: i32 = VideoRole::Resolution as i32;
    pub const VIDEO_CHANNEL: i32 = VideoRole::Channel as i32;
    pub const VIDEO_DISPLAY_MRL: i32 = VideoRole::DisplayMrl as i32;
    pub const VIDEO_FILE_SIZE: i32 = VideoRole::FileSize as i32;
    pub const VIDEO_VIDEO_TRACK: i32 = VideoRole::VideoTrack as i32;
    pub const VIDEO_AUDIO_TRACK: i32 = VideoRole::AudioTrack as i32;
    pub const VIDEO_SUBTITLE_TRACK: i32 = VideoRole::SubtitleTrack as i32;
    pub const VIDEO_ROLES_COUNT: i32 = VideoRole::SubtitleTrack as i32 + 1;

    /// Construct a new `MLVideoModel` optionally scoped to a parent container ID.
    pub fn new(parent_id: MlItemId) -> Self {
        Self {
            parent_id,
            items: Vec::new(),
            media_lib: None,
            data_changed_events: Vec::new(),
            reset_requested_count: 0,
            pending_updates: Vec::new(),
            pending_deletes: Vec::new(),
        }
    }

    /// Construct a model populated with an initial item list and optional medialibrary handle.
    pub fn with_media_lib(
        parent_id: MlItemId,
        items: Vec<MlVideoItem>,
        media_lib: Option<Arc<Mutex<InMemoryMediaLibrary>>>,
    ) -> Self {
        Self {
            parent_id,
            items,
            media_lib,
            data_changed_events: Vec::new(),
            reset_requested_count: 0,
            pending_updates: Vec::new(),
            pending_deletes: Vec::new(),
        }
    }

    /// Replace the cached items in the model.
    pub fn set_items(&mut self, items: Vec<MlVideoItem>) {
        self.items = items;
    }

    /// Read-only view of cached video items.
    pub fn items(&self) -> &[MlVideoItem] {
        &self.items
    }

    /// Number of rows currently held in the model cache.
    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    /// Parent identifier used by `create_ml_loader()`.
    pub const fn parent_id(&self) -> MlItemId {
        self.parent_id
    }

    /// Recorded `dataChanged` notifications `(index, changed_roles)`.
    pub fn data_changed_events(&self) -> &[(MlModelIndex, Vec<i32>)] {
        &self.data_changed_events
    }

    /// Count of `resetRequested` signals triggered via `on_vlc_ml_event`.
    pub const fn reset_requested_count(&self) -> usize {
        self.reset_requested_count
    }

    /// Recorded cache update requests triggered by `VLC_ML_EVENT_MEDIA_UPDATED`.
    pub fn pending_updates(&self) -> &[MlItemId] {
        &self.pending_updates
    }

    /// Recorded cache delete requests triggered by `VLC_ML_EVENT_MEDIA_DELETED`.
    pub fn pending_deletes(&self) -> &[MlItemId] {
        &self.pending_deletes
    }

    /// Update the played/new state immediately in the view cache and persist to
    /// the medialibrary (`MLVideoModel::setItemPlayed`).
    pub fn set_item_played(&mut self, index: MlModelIndex, played: bool) -> VlcResult<()> {
        if !index.valid || index.row >= self.items.len() {
            return Ok(());
        }

        let item_id = self.items[index.row].id.id;
        if let Some(ml_arc) = &self.media_lib {
            let mut guard = ml_arc
                .lock()
                .map_err(|_| VlcError::Generic("medialibrary mutex poisoned".to_string()))?;
            let _ = guard.set_media_played(item_id, played);
        }

        // NOTE: We want the change to be visible right away.
        self.items[index.row].set_is_new(!played);
        self.data_changed_events
            .push((index, vec![Self::VIDEO_IS_NEW]));
        Ok(())
    }

    /// Return the mapping of role integer IDs to QML role names (`MLVideoModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut roles = HashMap::new();
        for raw in QT_USER_ROLE..MEDIA_ROLES_COUNT {
            if let Some(base_role) = MediaRole::from_i32(raw) {
                roles.insert(raw, base_role.role_name().to_string());
            }
        }
        for video_role in VideoRole::ALL {
            roles.insert(video_role as i32, video_role.role_name().to_string());
        }
        roles
    }

    /// Query role data for a specific row index.
    pub fn data(&self, index: MlModelIndex, role: i32) -> ModelRoleData {
        if !index.valid || index.row >= self.items.len() {
            return ModelRoleData::Null;
        }
        self.item_role_data(&self.items[index.row], role)
    }

    /// Extract role data for a given `MlVideoItem` (`MLVideoModel::itemRoleData`).
    pub fn item_role_data(&self, item: &MlVideoItem, role: i32) -> ModelRoleData {
        if let Some(video_role) = VideoRole::from_i32(role) {
            return match video_role {
                VideoRole::Thumbnail => {
                    self.item_role_data(item, MediaRole::MediaSmallCover as i32)
                }
                VideoRole::IsNew => ModelRoleData::Bool(item.is_new),
                VideoRole::Resolution => ModelRoleData::String(item.resolution_name.clone()),
                VideoRole::Channel => ModelRoleData::String(item.channel.clone()),
                VideoRole::DisplayMrl => ModelRoleData::String(item.display_mrl.clone()),
                VideoRole::FileSize => ModelRoleData::Int(item.file_size),
                VideoRole::VideoTrack => ModelRoleData::VideoTracks(item.video_tracks.clone()),
                VideoRole::AudioTrack => ModelRoleData::AudioTracks(item.audio_tracks.clone()),
                VideoRole::SubtitleTrack => {
                    ModelRoleData::SubtitleTracks(item.subtitle_tracks.clone())
                }
            };
        }

        match MediaRole::from_i32(role) {
            Some(MediaRole::MediaId) => ModelRoleData::ItemId(item.id),
            Some(MediaRole::MediaTitle) => ModelRoleData::String(item.title.clone()),
            Some(MediaRole::MediaTitleFirstSymbol) => {
                ModelRoleData::String(item.title_first_symbol.clone())
            }
            Some(MediaRole::MediaFilename) => ModelRoleData::String(item.filename.clone()),
            Some(MediaRole::MediaSmallCover) => ModelRoleData::String(item.small_cover.clone()),
            Some(MediaRole::MediaDuration) => ModelRoleData::Tick(item.duration),
            Some(MediaRole::MediaMrl) => ModelRoleData::String(item.mrl.clone()),
            Some(MediaRole::MediaIsVideo) => ModelRoleData::Bool(true),
            Some(MediaRole::MediaIsFavorite) => ModelRoleData::Bool(item.is_favorite),
            Some(MediaRole::MediaIsLocal) => ModelRoleData::Bool(item.is_local),
            Some(MediaRole::MediaProgress) => ModelRoleData::Float(item.progress),
            Some(MediaRole::MediaPlaycount) => ModelRoleData::Int(i64::from(item.play_count)),
            Some(MediaRole::MediaLastPlayedDate) => ModelRoleData::Int(item.last_played_date),
            Some(MediaRole::MediaIsDeletableFile) => ModelRoleData::Bool(item.is_deletable_file),
            None => ModelRoleData::Null,
        }
    }

    /// Handle thumbnail completion notification (`MLVideoModel::thumbnailUpdated`).
    pub fn thumbnail_updated(
        &mut self,
        index: MlModelIndex,
        item: &mut MlVideoItem,
        mrl: &str,
        status: MlThumbnailStatus,
    ) {
        item.set_small_cover(status, mrl);
        if index.valid && index.row < self.items.len() && self.items[index.row].id == item.id {
            self.items[index.row].set_small_cover(status, mrl);
        }
        self.data_changed_events
            .push((index, vec![Self::VIDEO_THUMBNAIL]));
    }

    /// Instantiate the cache loader (`MLVideoModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> MlListCacheLoader {
        MlListCacheLoader::new(MlVideoLoader::new(self.parent_id))
    }

    /// Handle medialibrary events (`MLVideoModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventAction {
        match event {
            MlEvent::MediaAdded {
                media_type: MlMediaType::Video,
            } => {
                self.reset_requested_count += 1;
                MlEventAction::ResetRequested
            }
            MlEvent::MediaAdded { .. } => MlEventAction::ForwardToBase,
            MlEvent::MediaUpdated { entity_id } => {
                let item_id = MlItemId::new(*entity_id, MlParentType::Unknown);
                self.pending_updates.push(item_id);
                MlEventAction::UpdateItem(item_id)
            }
            MlEvent::MediaDeleted { entity_id } => {
                let item_id = MlItemId::new(*entity_id, MlParentType::Unknown);
                self.pending_deletes.push(item_id);
                self.items.retain(|v| v.id.id != *entity_id);
                MlEventAction::DeleteItem(item_id)
            }
            MlEvent::Other => MlEventAction::ForwardToBase,
        }
    }

    /// Schedule thumbnail generation for `id` (`MLVideoModel::generateThumbnail`).
    pub fn generate_thumbnail(&self, id: u64) -> VlcResult<()> {
        let Some(ml_arc) = &self.media_lib else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml_arc
            .lock()
            .map_err(|_| VlcError::Generic("medialibrary mutex poisoned".to_string()))?;
        guard.generate_thumbnail(id, MlThumbnailSizeType::Small, 512, 320, 0.15)
    }

    /// Map a QML sort column name to `vlc_ml_sorting_criteria_t` (`MLVideoModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
        match name {
            "title" => MlSortingCriteria::Alpha,
            "duration" => MlSortingCriteria::Duration,
            "playcount" => MlSortingCriteria::PlayCount,
            "insertion" => MlSortingCriteria::InsertionDate,
            _ => MlSortingCriteria::Default,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_offset_and_names_match_upstream() {
        assert_eq!(QT_USER_ROLE, 0x0100);
        assert_eq!(MEDIA_ROLES_COUNT, 270);
        assert_eq!(MlVideoModel::VIDEO_THUMBNAIL, MEDIA_ROLES_COUNT);
        assert_eq!(MlVideoModel::VIDEO_ROLES_COUNT, MEDIA_ROLES_COUNT + 9);

        let model = MlVideoModel::default();
        let names = model.role_names();
        assert_eq!(names.get(&MlVideoModel::VIDEO_THUMBNAIL).map(String::as_str), Some("thumbnail"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_IS_NEW).map(String::as_str), Some("isNew"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_RESOLUTION).map(String::as_str), Some("resolution_name"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_CHANNEL).map(String::as_str), Some("channel"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_DISPLAY_MRL).map(String::as_str), Some("display_mrl"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_FILE_SIZE).map(String::as_str), Some("fileSize"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_VIDEO_TRACK).map(String::as_str), Some("videoDesc"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_AUDIO_TRACK).map(String::as_str), Some("audioDesc"));
        assert_eq!(names.get(&MlVideoModel::VIDEO_SUBTITLE_TRACK).map(String::as_str), Some("subtitleDesc"));
        assert_eq!(names.get(&(MediaRole::MediaTitle as i32)).map(String::as_str), Some("title"));
    }

    #[test]
    fn set_item_played_and_thumbnail_update_emit_expected_roles() {
        let mut item = MlVideoItem::new(42, "Demo Clip", "file:///movies/demo.mkv");
        item.resolution_name = "1080p".to_string();
        item.file_size = 1_024_000;
        item.duration = vlc_tick_from_sec(90);

        let ml = Arc::new(Mutex::new(InMemoryMediaLibrary::new(vec![item.clone()])));
        let mut model = MlVideoModel::with_media_lib(MlItemId::default(), vec![item.clone()], Some(ml.clone()));

        assert_eq!(
            model.item_role_data(&model.items()[0], MlVideoModel::VIDEO_IS_NEW),
            ModelRoleData::Bool(true)
        );
        assert_eq!(
            model.item_role_data(&model.items()[0], MlVideoModel::VIDEO_RESOLUTION),
            ModelRoleData::String("1080p".to_string())
        );

        let idx = MlModelIndex::new(0, 0);
        model.set_item_played(idx, true).expect("set_item_played should succeed");
        assert!(!model.items()[0].is_new);
        assert_eq!(ml.lock().unwrap().get_video_by_id(MlItemId::new(42, MlParentType::Unknown)).unwrap().play_count, 1);

        model.thumbnail_updated(idx, &mut item, "file:///cache/thumb42.jpg", MlThumbnailStatus::Available);
        assert_eq!(
            model.data(idx, MlVideoModel::VIDEO_THUMBNAIL),
            ModelRoleData::String("file:///cache/thumb42.jpg".to_string())
        );
        assert_eq!(model.data_changed_events().len(), 2);
        assert_eq!(model.data_changed_events()[0].1, vec![MlVideoModel::VIDEO_IS_NEW]);
        assert_eq!(model.data_changed_events()[1].1, vec![MlVideoModel::VIDEO_THUMBNAIL]);
    }

    #[test]
    fn sorting_criteria_events_and_loader_behave_faithfully() {
        let mut v1 = MlVideoItem::new(1, "Alpha", "file:///a.mp4");
        v1.duration = vlc_tick_from_sec(120);
        let mut v2 = MlVideoItem::new(2, "Beta", "file:///b.mp4");
        v2.parent_id = Some(MlItemId::new(99, MlParentType::Folder));
        v2.duration = vlc_tick_from_sec(60);

        let ml = Arc::new(Mutex::new(InMemoryMediaLibrary::new(vec![v1.clone(), v2.clone()])));
        let mut model = MlVideoModel::with_media_lib(MlItemId::default(), vec![v1, v2], Some(ml.clone()));

        assert_eq!(model.name_to_criteria("title"), MlSortingCriteria::Alpha);
        assert_eq!(model.name_to_criteria("duration"), MlSortingCriteria::Duration);
        assert_eq!(model.name_to_criteria("playcount"), MlSortingCriteria::PlayCount);
        assert_eq!(model.name_to_criteria("insertion"), MlSortingCriteria::InsertionDate);
        assert_eq!(model.name_to_criteria("unknown"), MlSortingCriteria::Default);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded { media_type: MlMediaType::Video }),
            MlEventAction::ResetRequested
        );
        assert_eq!(model.reset_requested_count(), 1);
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded { media_type: MlMediaType::Audio }),
            MlEventAction::ForwardToBase
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 1 }),
            MlEventAction::DeleteItem(MlItemId::new(1, MlParentType::Unknown))
        );
        assert_eq!(model.row_count(), 1);

        let loader = model.create_ml_loader();
        let params = MlQueryParams {
            sort: MlSortingCriteria::Duration,
            ..Default::default()
        };
        let ml_guard = ml.lock().unwrap();
        assert_eq!(loader.count(&*ml_guard, &params), 2);
        let loaded = loader.load(&*ml_guard, &params);
        assert_eq!(loaded[0].id.id, 2);
        assert_eq!(loaded[1].id.id, 1);

        let scoped_loader = MlVideoLoader::new(MlItemId::new(99, MlParentType::Folder));
        assert_eq!(scoped_loader.count(&*ml_guard, &params), 1);
        assert!(scoped_loader.load_item_by_id(&*ml_guard, MlItemId::new(1, MlParentType::Folder)).is_err());
        drop(ml_guard);

        model.generate_thumbnail(2).expect("thumbnail generation should succeed");
        let ml_guard = ml.lock().unwrap();
        assert_eq!(ml_guard.thumbnail_requests.len(), 1);
        assert_eq!(ml_guard.thumbnail_requests[0].desired_width, 512);
        assert_eq!(ml_guard.thumbnail_requests[0].desired_height, 320);
    }
}
