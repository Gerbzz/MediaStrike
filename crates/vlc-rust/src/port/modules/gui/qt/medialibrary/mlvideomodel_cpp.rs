//! Pure-Rust port of `modules/gui/qt/medialibrary/mlvideomodel.cpp` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlvideomodel.cpp` (and companion declarations in `mlvideomodel.hpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later & GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::UserRole` base offset (`0x0100`).
pub const QT_USER_ROLE: u32 = 256;

/// Sentinel invalid media library item ID (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Default thumbnail dimensions and relative seek position passed to `vlc_ml_media_generate_thumbnail`.
pub const THUMBNAIL_SMALL_WIDTH: u32 = 512;
pub const THUMBNAIL_SMALL_HEIGHT: u32 = 320;
pub const THUMBNAIL_DEFAULT_POSITION: f64 = 0.15;

/// Roles inherited from `MLMediaModel::Roles` (`mlmediamodel.hpp`).
#[repr(u32)]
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
    MediaRolesCount,
}

/// Roles defined by `MLVideoModel::Roles` (`mlvideomodel.hpp`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VideoRole {
    VideoThumbnail = MediaRole::MediaRolesCount as u32,
    VideoIsNew,
    VideoResolution,
    VideoChannel,
    VideoDisplayMrl,
    VideoFileSize,
    VideoVideoTrack,
    VideoAudioTrack,
    VideoSubtitleTrack,
    VideoRolesCount,
}

/// Parent container type (`vlc_ml_parent_type`).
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

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    External,
    Stream,
}

/// Sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    NbVideo,
    NbAudio,
    NbMedia,
    NbAlbum,
}

/// Thumbnail size (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small,
    Banner,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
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
    pub search_pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub desc: bool,
    pub sort: VlcMlSortingCriteria,
    pub favorite_only: bool,
}

/// Identifier of a media library item (`MLItemId` in `mlqmltypes.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(&self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(&self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// Video elementary stream description (`VideoDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoDescription {
    pub codec: String,
    pub language: String,
    pub fps: u32,
}

impl VideoDescription {
    pub fn new(codec: impl Into<String>, language: impl Into<String>, fps: u32) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            fps,
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub const fn get_fps(&self) -> u32 {
        self.fps
    }
}

/// Audio elementary stream description (`AudioDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioDescription {
    pub codec: String,
    pub language: String,
    pub nb_channels: u32,
    pub sample_rate: u32,
}

impl AudioDescription {
    pub fn new(
        codec: impl Into<String>,
        language: impl Into<String>,
        nb_channels: u32,
        sample_rate: u32,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            nb_channels,
            sample_rate,
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub const fn get_nb_channels(&self) -> u32 {
        self.nb_channels
    }

    pub const fn get_sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

/// Subtitle elementary stream description (`SubtitleDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubtitleDescription {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub encoding: String,
}

impl SubtitleDescription {
    pub fn new(
        codec: impl Into<String>,
        language: impl Into<String>,
        description: impl Into<String>,
        encoding: impl Into<String>,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            description: description.into(),
            encoding: encoding.into(),
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    pub fn get_encoding(&self) -> &str {
        &self.encoding
    }
}

/// Raw media record mirroring `vlc_ml_media_t` fields consumed by `MLVideo` / `MLMedia`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub file_name: String,
    pub mrl: String,
    pub display_mrl: String,
    pub small_cover_mrl: String,
    pub thumbnail_status: VlcMlThumbnailStatus,
    pub duration: VlcTick,
    pub is_favorite: bool,
    pub is_new: bool,
    pub progress: f64,
    pub play_count: u32,
    pub last_played_date: String,
    pub is_deletable_file: bool,
    pub resolution_name: String,
    pub channel: String,
    pub file_size: i64,
    pub video_desc: Vec<VideoDescription>,
    pub audio_desc: Vec<AudioDescription>,
    pub subtitle_desc: Vec<SubtitleDescription>,
    pub parent_id: Option<MLItemId>,
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            media_type: VlcMlMediaType::Video,
            title: String::new(),
            file_name: String::new(),
            mrl: String::new(),
            display_mrl: String::new(),
            small_cover_mrl: String::new(),
            thumbnail_status: VlcMlThumbnailStatus::Missing,
            duration: VLC_TICK_INVALID,
            is_favorite: false,
            is_new: false,
            progress: 0.0,
            play_count: 0,
            last_played_date: String::new(),
            is_deletable_file: false,
            resolution_name: String::new(),
            channel: String::new(),
            file_size: 0,
            video_desc: Vec::new(),
            audio_desc: Vec::new(),
            subtitle_desc: Vec::new(),
            parent_id: None,
        }
    }
}

/// Video item stored in `MLVideoModel` (`MLVideo` in `mlvideo.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MLVideo {
    id: MLItemId,
    media_type: VlcMlMediaType,
    title: String,
    file_name: String,
    small_cover: String,
    thumbnail_status: VlcMlThumbnailStatus,
    duration: VlcTick,
    mrl: String,
    display_mrl: String,
    is_favorite: bool,
    progress: f64,
    play_count: u32,
    last_played_date: String,
    is_deletable_file: bool,
    is_new: bool,
    resolution: String,
    channel: String,
    file_size: i64,
    video_desc: Vec<VideoDescription>,
    audio_desc: Vec<AudioDescription>,
    subtitle_desc: Vec<SubtitleDescription>,
}

impl MLVideo {
    pub fn from_ml_media(data: &VlcMlMedia) -> Self {
        Self {
            id: MLItemId::new(data.id, VlcMlParentType::Unknown),
            media_type: data.media_type,
            title: data.title.clone(),
            file_name: data.file_name.clone(),
            small_cover: data.small_cover_mrl.clone(),
            thumbnail_status: data.thumbnail_status,
            duration: data.duration,
            mrl: data.mrl.clone(),
            display_mrl: if data.display_mrl.is_empty() {
                data.mrl.clone()
            } else {
                data.display_mrl.clone()
            },
            is_favorite: data.is_favorite,
            progress: data.progress,
            play_count: data.play_count,
            last_played_date: data.last_played_date.clone(),
            is_deletable_file: data.is_deletable_file,
            is_new: data.is_new,
            resolution: data.resolution_name.clone(),
            channel: data.channel.clone(),
            file_size: data.file_size,
            video_desc: data.video_desc.clone(),
            audio_desc: data.audio_desc.clone(),
            subtitle_desc: data.subtitle_desc.clone(),
        }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn small_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.small_cover, self.thumbnail_status)
    }

    pub fn set_small_cover(&mut self, status: VlcMlThumbnailStatus, mrl: impl Into<String>) {
        self.thumbnail_status = status;
        self.small_cover = mrl.into();
    }

    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub const fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    pub const fn progress(&self) -> f64 {
        self.progress
    }

    pub const fn play_count(&self) -> u32 {
        self.play_count
    }

    pub fn last_played_date(&self) -> &str {
        &self.last_played_date
    }

    pub const fn is_deletable_file(&self) -> bool {
        self.is_deletable_file
    }

    pub const fn is_new(&self) -> bool {
        self.is_new
    }

    pub fn set_is_new(&mut self, is_new: bool) {
        self.is_new = is_new;
    }

    pub fn get_resolution_name(&self) -> &str {
        &self.resolution
    }

    pub fn get_channel(&self) -> &str {
        &self.channel
    }

    pub fn get_display_mrl(&self) -> &str {
        &self.display_mrl
    }

    pub const fn get_file_size(&self) -> i64 {
        self.file_size
    }

    pub fn get_video_desc(&self) -> &[VideoDescription] {
        &self.video_desc
    }

    pub fn get_audio_desc(&self) -> &[AudioDescription] {
        &self.audio_desc
    }

    pub fn get_subtitle_desc(&self) -> &[SubtitleDescription] {
        &self.subtitle_desc
    }
}

/// Pure-Rust representation of `QVariant` returned by `MLVideoModel::itemRoleData`.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelRoleData {
    Null,
    ItemId(MLItemId),
    Bool(bool),
    Int(i64),
    UInt(u32),
    Float(f64),
    String(String),
    VlcValue(VlcValue),
    VideoTracks(Vec<VideoDescription>),
    AudioTracks(Vec<AudioDescription>),
    SubtitleTracks(Vec<SubtitleDescription>),
}

/// Owned media-library event (`MLEvent` in `mlevent.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MLEvent {
    MediaAdded {
        entity_id: i64,
        media_type: VlcMlMediaType,
    },
    MediaUpdated {
        entity_id: i64,
    },
    MediaDeleted {
        entity_id: i64,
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

/// Model signals and cache operations triggered by `MLVideoModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    DataChanged { row: usize, roles: Vec<u32> },
    ResetRequested,
    UpdateItemInCache(MLItemId),
    DeleteItemInCache(MLItemId),
    ForwardedToBaseModel(MLEvent),
}

/// Pure-Rust abstraction of the `vlc_medialibrary_t` C API functions used by `MLVideoModel`.
pub trait MediaLibraryBackend {
    fn media_set_played(&mut self, id: i64, played: bool) -> VlcResult<()>;
    fn media_generate_thumbnail(
        &mut self,
        id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    ) -> VlcResult<()>;
    fn count_video_media(&self, query_params: &VlcMlQueryParams) -> usize;
    fn count_video_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize;
    fn list_video_media(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlMedia>>;
    fn list_video_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<Vec<VlcMlMedia>>;
    fn get_media(&self, id: i64) -> Option<VlcMlMedia>;
}

/// In-memory `MediaLibraryBackend` implementation for deterministic operation and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    pub media: Vec<VlcMlMedia>,
    pub thumbnail_requests: Vec<(i64, VlcMlThumbnailSize, u32, u32, f64)>,
}

impl InMemoryMediaLibrary {
    pub fn new(media: Vec<VlcMlMedia>) -> Self {
        Self {
            media,
            thumbnail_requests: Vec::new(),
        }
    }

    fn matches_query(item: &VlcMlMedia, params: &VlcMlQueryParams) -> bool {
        if item.media_type != VlcMlMediaType::Video {
            return false;
        }
        if params.favorite_only && !item.is_favorite {
            return false;
        }
        if let Some(pat) = &params.search_pattern {
            if !pat.is_empty() && !item.title.to_lowercase().contains(&pat.to_lowercase()) {
                return false;
            }
        }
        true
    }

    fn apply_sort_and_window(
        mut items: Vec<VlcMlMedia>,
        params: &VlcMlQueryParams,
    ) -> Vec<VlcMlMedia> {
        match params.sort {
            VlcMlSortingCriteria::Alpha => items.sort_by(|a, b| a.title.cmp(&b.title)),
            VlcMlSortingCriteria::Duration => items.sort_by_key(|m| m.duration),
            VlcMlSortingCriteria::PlayCount => items.sort_by_key(|m| m.play_count),
            VlcMlSortingCriteria::FileSize => items.sort_by_key(|m| m.file_size),
            _ => {}
        }
        if params.desc {
            items.reverse();
        }
        let start = (params.offset as usize).min(items.len());
        let sliced = items.split_off(start);
        if params.nb_results > 0 {
            sliced.into_iter().take(params.nb_results as usize).collect()
        } else {
            sliced
        }
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn media_set_played(&mut self, id: i64, played: bool) -> VlcResult<()> {
        let entry = self
            .media
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        entry.is_new = !played;
        if played {
            entry.play_count = entry.play_count.saturating_add(1);
        }
        Ok(())
    }

    fn media_generate_thumbnail(
        &mut self,
        id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    ) -> VlcResult<()> {
        if !self.media.iter().any(|m| m.id == id) {
            return Err(VlcError::NotFound(format!("media id {id}")));
        }
        self.thumbnail_requests
            .push((id, size, width, height, position));
        Ok(())
    }

    fn count_video_media(&self, query_params: &VlcMlQueryParams) -> usize {
        self.media
            .iter()
            .filter(|m| Self::matches_query(m, query_params))
            .count()
    }

    fn count_video_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.media
            .iter()
            .filter(|m| {
                Self::matches_query(m, query_params)
                    && m.parent_id == Some(MLItemId::new(parent_id, parent_type))
            })
            .count()
    }

    fn list_video_media(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlMedia>> {
        let filtered: Vec<VlcMlMedia> = self
            .media
            .iter()
            .filter(|m| Self::matches_query(m, query_params))
            .cloned()
            .collect();
        Some(Self::apply_sort_and_window(filtered, query_params))
    }

    fn list_video_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<Vec<VlcMlMedia>> {
        let filtered: Vec<VlcMlMedia> = self
            .media
            .iter()
            .filter(|m| {
                Self::matches_query(m, query_params)
                    && m.parent_id == Some(MLItemId::new(parent_id, parent_type))
            })
            .cloned()
            .collect();
        Some(Self::apply_sort_and_window(filtered, query_params))
    }

    fn get_media(&self, id: i64) -> Option<VlcMlMedia> {
        self.media.iter().find(|m| m.id == id).cloned()
    }
}

/// Loader corresponding to `MLVideoModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MLVideoModelLoader {
    pub parent: MLItemId,
}

impl MLVideoModelLoader {
    pub const fn new(parent: MLItemId) -> Self {
        Self { parent }
    }

    /// Port of `MLVideoModel::Loader::count`.
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        let id = self.parent.id;
        if id <= 0 {
            ml.count_video_media(query_params)
        } else {
            ml.count_video_of(query_params, self.parent.parent_type, id)
        }
    }

    /// Port of `MLVideoModel::Loader::load`.
    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MLVideo> {
        let id = self.parent.id;
        let list = if id <= 0 {
            ml.list_video_media(query_params)
        } else {
            ml.list_video_of(query_params, self.parent.parent_type, id)
        };

        match list {
            Some(media_list) => media_list.iter().map(MLVideo::from_ml_media).collect(),
            None => Vec::new(),
        }
    }

    /// Port of `MLVideoModel::Loader::loadItemById`.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLVideo>> {
        if item_id.parent_type != VlcMlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "MLVideoModel::Loader::loadItemById expects VLC_ML_PARENT_UNKNOWN".to_string(),
            ));
        }

        Ok(ml.get_media(item_id.id).as_ref().map(MLVideo::from_ml_media))
    }
}

/// Pure-Rust port of `MLVideoModel` (`modules/gui/qt/medialibrary/mlvideomodel.cpp`).
#[derive(Debug, Clone, Default)]
pub struct MLVideoModel {
    pub parent: MLItemId,
    pub items: Vec<MLVideo>,
    pub signals: Vec<ModelSignal>,
}

impl MLVideoModel {
    /// Port of `MLVideoModel::MLVideoModel`.
    pub fn new(parent: MLItemId) -> Self {
        Self {
            parent,
            items: Vec::new(),
            signals: Vec::new(),
        }
    }

    /// Drain emitted signals/events accumulated since the last drain.
    pub fn drain_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Lookup an item by row index (`item(index.row())`).
    pub fn item(&self, row: usize) -> Option<&MLVideo> {
        self.items.get(row)
    }

    /// Mutable lookup of an item by row index.
    pub fn item_mut(&mut self, row: usize) -> Option<&mut MLVideo> {
        self.items.get_mut(row)
    }

    /// Port of `MLVideoModel::setItemPlayed`.
    pub fn set_item_played(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        row: usize,
        played: bool,
    ) -> VlcResult<()> {
        let Some(video) = self.items.get_mut(row) else {
            return Ok(());
        };

        let id = video.get_id().id;
        ml.media_set_played(id, played)?;

        // Update immediately so the view reflects the change before the ML event arrives.
        video.set_is_new(!played);
        self.signals.push(ModelSignal::DataChanged {
            row,
            roles: vec![VideoRole::VideoIsNew as u32],
        });
        Ok(())
    }

    /// Port of `MLVideoModel::itemRoleData` (delegating `MEDIA_*` and `VIDEO_THUMBNAIL` to `MLMediaModel`).
    pub fn item_role_data(
        &self,
        item: Option<&MLVideo>,
        role: u32,
        ml: Option<&mut dyn MediaLibraryBackend>,
    ) -> ModelRoleData {
        let Some(video) = item else {
            return ModelRoleData::Null;
        };

        match role {
            x if x == VideoRole::VideoThumbnail as u32 => {
                self.media_item_role_data(video, MediaRole::MediaSmallCover as u32, ml)
            }
            x if x == VideoRole::VideoIsNew as u32 => ModelRoleData::Bool(video.is_new()),
            x if x == VideoRole::VideoResolution as u32 => {
                ModelRoleData::String(video.get_resolution_name().to_owned())
            }
            x if x == VideoRole::VideoChannel as u32 => {
                ModelRoleData::String(video.get_channel().to_owned())
            }
            x if x == VideoRole::VideoDisplayMrl as u32 => {
                ModelRoleData::String(video.get_display_mrl().to_owned())
            }
            x if x == VideoRole::VideoFileSize as u32 => ModelRoleData::Int(video.get_file_size()),
            x if x == VideoRole::VideoVideoTrack as u32 => {
                ModelRoleData::VideoTracks(video.get_video_desc().to_vec())
            }
            x if x == VideoRole::VideoAudioTrack as u32 => {
                ModelRoleData::AudioTracks(video.get_audio_desc().to_vec())
            }
            x if x == VideoRole::VideoSubtitleTrack as u32 => {
                ModelRoleData::SubtitleTracks(video.get_subtitle_desc().to_vec())
            }
            _ => self.media_item_role_data(video, role, ml),
        }
    }

    /// Base `MLMediaModel::itemRoleData` dispatch needed for fallback and `VIDEO_THUMBNAIL`.
    fn media_item_role_data(
        &self,
        media: &MLVideo,
        role: u32,
        ml: Option<&mut dyn MediaLibraryBackend>,
    ) -> ModelRoleData {
        match role {
            x if x == MediaRole::MediaId as u32 => ModelRoleData::ItemId(media.get_id()),
            x if x == MediaRole::MediaTitle as u32 => {
                ModelRoleData::String(media.title().to_owned())
            }
            x if x == MediaRole::MediaTitleFirstSymbol as u32 => {
                let first = media
                    .title()
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_default();
                ModelRoleData::String(first)
            }
            x if x == MediaRole::MediaFilename as u32 => {
                ModelRoleData::String(media.file_name().to_owned())
            }
            x if x == MediaRole::MediaSmallCover as u32 => {
                let (thumbnail, status) = media.small_cover();
                if matches!(
                    status,
                    VlcMlThumbnailStatus::Missing | VlcMlThumbnailStatus::Failure
                ) {
                    if let Some(backend) = ml {
                        let _ = self.generate_thumbnail(backend, media.get_id().id as u64);
                    }
                }
                ModelRoleData::String(thumbnail.to_owned())
            }
            x if x == MediaRole::MediaDuration as u32 => ModelRoleData::Int(media.duration()),
            x if x == MediaRole::MediaMrl as u32 => ModelRoleData::String(media.mrl().to_owned()),
            x if x == MediaRole::MediaIsVideo as u32 => {
                ModelRoleData::Bool(media.media_type() != VlcMlMediaType::Audio)
            }
            x if x == MediaRole::MediaIsFavorite as u32 => {
                ModelRoleData::Bool(media.is_favorite())
            }
            x if x == MediaRole::MediaIsLocal as u32 => {
                ModelRoleData::Bool(media.mrl().starts_with("file://"))
            }
            x if x == MediaRole::MediaProgress as u32 => ModelRoleData::Float(media.progress()),
            x if x == MediaRole::MediaPlaycount as u32 => ModelRoleData::UInt(media.play_count()),
            x if x == MediaRole::MediaLastPlayedDate as u32 => {
                ModelRoleData::String(media.last_played_date().to_owned())
            }
            x if x == MediaRole::MediaIsDeletableFile as u32 => {
                ModelRoleData::Bool(media.is_deletable_file())
            }
            _ => ModelRoleData::Null,
        }
    }

    /// Port of `MLVideoModel::roleNames`.
    pub fn role_names(&self) -> HashMap<u32, &'static str> {
        let mut map = HashMap::from([
            (MediaRole::MediaId as u32, "id"),
            (MediaRole::MediaTitle as u32, "title"),
            (MediaRole::MediaTitleFirstSymbol as u32, "title_first_symbol"),
            (MediaRole::MediaFilename as u32, "fileName"),
            (MediaRole::MediaSmallCover as u32, "small_cover"),
            (MediaRole::MediaDuration as u32, "duration"),
            (MediaRole::MediaMrl as u32, "mrl"),
            (MediaRole::MediaIsVideo as u32, "isVideo"),
            (MediaRole::MediaIsFavorite as u32, "isFavorite"),
            (MediaRole::MediaIsLocal as u32, "isLocal"),
            (MediaRole::MediaProgress as u32, "progress"),
            (MediaRole::MediaPlaycount as u32, "playcount"),
            (MediaRole::MediaLastPlayedDate as u32, "last_played_date"),
            (MediaRole::MediaIsDeletableFile as u32, "isDeletableFile"),
        ]);

        map.extend([
            (VideoRole::VideoThumbnail as u32, "thumbnail"),
            (VideoRole::VideoIsNew as u32, "isNew"),
            (VideoRole::VideoResolution as u32, "resolution_name"),
            (VideoRole::VideoChannel as u32, "channel"),
            (VideoRole::VideoDisplayMrl as u32, "display_mrl"),
            (VideoRole::VideoFileSize as u32, "fileSize"),
            (VideoRole::VideoVideoTrack as u32, "videoDesc"),
            (VideoRole::VideoAudioTrack as u32, "audioDesc"),
            (VideoRole::VideoSubtitleTrack as u32, "subtitleDesc"),
        ]);

        map
    }

    /// Port of `MLVideoModel::nameToCriteria`.
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "title" => VlcMlSortingCriteria::Alpha,
            "duration" => VlcMlSortingCriteria::Duration,
            "playcount" => VlcMlSortingCriteria::PlayCount,
            "insertion" => VlcMlSortingCriteria::InsertionDate,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Port of `MLVideoModel::onVlcMlEvent`.
    pub fn on_vlc_ml_event(&mut self, event: &MLEvent) {
        match event {
            MLEvent::MediaAdded {
                media_type: VlcMlMediaType::Video,
                ..
            } => {
                self.signals.push(ModelSignal::ResetRequested);
            }
            MLEvent::MediaUpdated { entity_id } => {
                let item_id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.signals.push(ModelSignal::UpdateItemInCache(item_id));
            }
            MLEvent::MediaDeleted { entity_id } => {
                let item_id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.signals.push(ModelSignal::DeleteItemInCache(item_id));
            }
            other => {
                self.signals
                    .push(ModelSignal::ForwardedToBaseModel(other.clone()));
            }
        }
    }

    /// Port of `MLVideoModel::thumbnailUpdated`.
    pub fn thumbnail_updated(
        &mut self,
        row: usize,
        mrl: impl Into<String>,
        status: VlcMlThumbnailStatus,
    ) {
        if let Some(video_item) = self.items.get_mut(row) {
            video_item.set_small_cover(status, mrl);
            self.signals.push(ModelSignal::DataChanged {
                row,
                roles: vec![VideoRole::VideoThumbnail as u32],
            });
        }
    }

    /// Port of `MLVideoModel::generateThumbnail`.
    pub fn generate_thumbnail(
        &self,
        ml: &mut dyn MediaLibraryBackend,
        id: u64,
    ) -> VlcResult<()> {
        ml.media_generate_thumbnail(
            id as i64,
            VlcMlThumbnailSize::Small,
            THUMBNAIL_SMALL_WIDTH,
            THUMBNAIL_SMALL_HEIGHT,
            THUMBNAIL_DEFAULT_POSITION,
        )
    }

    /// Port of `MLVideoModel::createMLLoader`.
    pub const fn create_ml_loader(&self) -> MLVideoModelLoader {
        MLVideoModelLoader::new(self.parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_media(id: i64, title: &str, parent: Option<MLItemId>) -> VlcMlMedia {
        VlcMlMedia {
            id,
            media_type: VlcMlMediaType::Video,
            title: title.to_string(),
            file_name: format!("{title}.mkv"),
            mrl: format!("file:///videos/{title}.mkv"),
            display_mrl: format!("/videos/{title}.mkv"),
            small_cover_mrl: String::new(),
            thumbnail_status: VlcMlThumbnailStatus::Missing,
            duration: vlc_tick_from_sec(120),
            is_favorite: false,
            is_new: true,
            progress: 0.25,
            play_count: 0,
            last_played_date: "2026-01-01".to_string(),
            is_deletable_file: true,
            resolution_name: "1080p".to_string(),
            channel: "Stereo".to_string(),
            file_size: 4_096_000,
            video_desc: vec![VideoDescription::new("H264", "eng", 24)],
            audio_desc: vec![AudioDescription::new("AAC", "eng", 2, 48_000)],
            subtitle_desc: vec![SubtitleDescription::new("SRT", "eng", "CC", "UTF-8")],
            parent_id: parent,
        }
    }

    #[test]
    fn role_names_and_sorting_criteria_match_upstream() {
        let model = MLVideoModel::new(MLItemId::default());
        let roles = model.role_names();
        assert_eq!(roles.get(&(VideoRole::VideoThumbnail as u32)), Some(&"thumbnail"));
        assert_eq!(roles.get(&(VideoRole::VideoIsNew as u32)), Some(&"isNew"));
        assert_eq!(
            roles.get(&(VideoRole::VideoResolution as u32)),
            Some(&"resolution_name")
        );
        assert_eq!(roles.get(&(VideoRole::VideoFileSize as u32)), Some(&"fileSize"));
        assert_eq!(roles.get(&(MediaRole::MediaTitle as u32)), Some(&"title"));
        assert_eq!(roles.len(), 23);

        assert_eq!(model.name_to_criteria("title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("playcount"),
            VlcMlSortingCriteria::PlayCount
        );
        assert_eq!(
            model.name_to_criteria("insertion"),
            VlcMlSortingCriteria::InsertionDate
        );
        assert_eq!(
            model.name_to_criteria("unknown"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn set_item_played_updates_backend_and_emits_data_changed() {
        let mut ml = InMemoryMediaLibrary::new(vec![sample_video_media(42, "Demo", None)]);
        let mut model = MLVideoModel::new(MLItemId::default());
        let loader = model.create_ml_loader();
        model.items = loader.load(&ml, &VlcMlQueryParams::default());
        assert!(model.items[0].is_new());

        model.set_item_played(&mut ml, 0, true).unwrap();
        assert!(!model.items[0].is_new());
        assert!(!ml.get_media(42).unwrap().is_new);
        assert_eq!(
            model.drain_signals(),
            vec![ModelSignal::DataChanged {
                row: 0,
                roles: vec![VideoRole::VideoIsNew as u32],
            }]
        );

        // Out-of-bounds row is a safe no-op, matching `if (video == nullptr) return;`
        model.set_item_played(&mut ml, 99, false).unwrap();
        assert!(model.drain_signals().is_empty());
    }

    #[test]
    fn item_role_data_and_thumbnail_generation() {
        let mut ml = InMemoryMediaLibrary::new(vec![sample_video_media(7, "Clip", None)]);
        let mut model = MLVideoModel::new(MLItemId::default());
        model.items = model.create_ml_loader().load(&ml, &VlcMlQueryParams::default());

        let item = model.item(0).cloned();
        assert_eq!(
            model.item_role_data(item.as_ref(), VideoRole::VideoResolution as u32, None),
            ModelRoleData::String("1080p".to_string())
        );
        assert_eq!(
            model.item_role_data(item.as_ref(), VideoRole::VideoFileSize as u32, None),
            ModelRoleData::Int(4_096_000)
        );

        // Requesting VIDEO_THUMBNAIL with Missing status triggers thumbnail generation (512x320 @ 0.15)
        let _ = model.item_role_data(
            item.as_ref(),
            VideoRole::VideoThumbnail as u32,
            Some(&mut ml),
        );
        assert_eq!(
            ml.thumbnail_requests,
            vec![(7, VlcMlThumbnailSize::Small, 512, 320, 0.15)]
        );

        model.thumbnail_updated(0, "file:///thumb/7.jpg", VlcMlThumbnailStatus::Available);
        assert_eq!(
            model.items[0].small_cover(),
            ("file:///thumb/7.jpg", VlcMlThumbnailStatus::Available)
        );
        assert_eq!(
            model.drain_signals(),
            vec![ModelSignal::DataChanged {
                row: 0,
                roles: vec![VideoRole::VideoThumbnail as u32],
            }]
        );
    }

    #[test]
    fn ml_events_and_loader_parent_filtering() {
        let folder_id = MLItemId::new(10, VlcMlParentType::Folder);
        let mut ml = InMemoryMediaLibrary::new(vec![
            sample_video_media(1, "Alpha", Some(folder_id)),
            sample_video_media(2, "Beta", None),
        ]);
        ml.media.push(VlcMlMedia {
            id: 3,
            media_type: VlcMlMediaType::Audio,
            title: "Song".to_string(),
            parent_id: Some(folder_id),
            ..VlcMlMedia::default()
        });

        let root_loader = MLVideoModelLoader::new(MLItemId::default());
        assert_eq!(root_loader.count(&ml, &VlcMlQueryParams::default()), 2);

        let folder_loader = MLVideoModelLoader::new(folder_id);
        assert_eq!(folder_loader.count(&ml, &VlcMlQueryParams::default()), 1);
        let loaded = folder_loader.load(&ml, &VlcMlQueryParams::default());
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].get_id().id, 1);

        assert!(folder_loader.load_item_by_id(&ml, folder_id).is_err());
        assert_eq!(
            folder_loader
                .load_item_by_id(&ml, MLItemId::new(1, VlcMlParentType::Unknown))
                .unwrap()
                .unwrap()
                .title(),
            "Alpha"
        );

        let mut model = MLVideoModel::new(folder_id);
        model.on_vlc_ml_event(&MLEvent::MediaAdded {
            entity_id: 9,
            media_type: VlcMlMediaType::Video,
        });
        model.on_vlc_ml_event(&MLEvent::MediaAdded {
            entity_id: 10,
            media_type: VlcMlMediaType::Audio,
        });
        model.on_vlc_ml_event(&MLEvent::MediaUpdated { entity_id: 11 });
        model.on_vlc_ml_event(&MLEvent::MediaDeleted { entity_id: 12 });

        let signals = model.drain_signals();
        assert_eq!(signals[0], ModelSignal::ResetRequested);
        assert!(matches!(signals[1], ModelSignal::ForwardedToBaseModel(_)));
        assert_eq!(
            signals[2],
            ModelSignal::UpdateItemInCache(MLItemId::new(11, VlcMlParentType::Unknown))
        );
        assert_eq!(
            signals[3],
            ModelSignal::DeleteItemInCache(MLItemId::new(12, VlcMlParentType::Unknown))
        );
    }
}
