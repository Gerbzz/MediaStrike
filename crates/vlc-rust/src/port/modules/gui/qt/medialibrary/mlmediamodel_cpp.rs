//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlmediamodel.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlmediamodel.cpp` (with declarations from `mlmediamodel.hpp`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Ash <ashutoshv191@gmail.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC Qt medialibrary module)
//!
//! Implements the Qt-facing medialibrary media item model (`MLMediaModel`) and its
//! asynchronous cache loader (`MLMediaModel::Loader`), including role mapping,
//! sorting criteria translation, thumbnail generation triggering, file deletion
//! and permission checks, and medialibrary event handling.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Invalid `MLItemId` sentinel (`INVALID_MLITEMID_ID` in `mlqmltypes.hpp`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Small thumbnail width passed to `vlc_ml_media_generate_thumbnail`.
pub const THUMBNAIL_SMALL_WIDTH: u32 = 512;

/// Small thumbnail height passed to `vlc_ml_media_generate_thumbnail`.
pub const THUMBNAIL_SMALL_HEIGHT: u32 = 320;

/// Relative seek position `[0.0, 1.0]` for thumbnail generation (`0.15`).
pub const THUMBNAIL_GENERATION_POSITION: f64 = 0.15;

/// Qt `UserRole` base offset (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Roles exposed by `MLMediaModel::Roles` and `MLMediaModel::roleNames()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum MlMediaRole {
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

impl MlMediaRole {
    /// All role variants in declaration order.
    pub const ALL: [Self; 14] = [
        Self::MediaId,
        Self::MediaTitle,
        Self::MediaTitleFirstSymbol,
        Self::MediaFilename,
        Self::MediaSmallCover,
        Self::MediaDuration,
        Self::MediaMrl,
        Self::MediaIsVideo,
        Self::MediaIsFavorite,
        Self::MediaIsLocal,
        Self::MediaProgress,
        Self::MediaPlaycount,
        Self::MediaLastPlayedDate,
        Self::MediaIsDeletableFile,
    ];

    /// Returns the QML role name string matching `MLMediaModel::roleNames()`.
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

    /// Converts a raw Qt role integer into `MlMediaRole`.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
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
}

/// Sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    FileName,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// Medialibrary parent entity type (`vlc_ml_parent_type`).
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

/// Medialibrary media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Thumbnail availability status (`vlc_ml_thumbnail_status_t`).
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
    Small,
    Banner,
}

/// Composite medialibrary item identifier (`MLItemId`).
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
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, MlParentType::Unknown)
    }
}

/// Query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

/// Media classification created by `MLMediaModel::Loader` (`MLVideo` vs `MLAudio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlMediaKind {
    Video,
    Audio,
}

/// Pure-Rust representation of `MLMedia` (covering `MLVideo` and `MLAudio` roles).
#[derive(Debug, Clone, PartialEq)]
pub struct MlMedia {
    pub id: MlItemId,
    pub title: String,
    pub file_name: String,
    pub small_cover: String,
    pub small_cover_status: MlThumbnailStatus,
    pub duration: VlcTick,
    pub mrl: String,
    pub media_type: MlMediaType,
    pub kind: MlMediaKind,
    pub is_favorite: bool,
    pub progress: f64,
    pub play_count: u32,
    /// Last played timestamp as Unix epoch seconds.
    pub last_played_date: i64,
}

impl MlMedia {
    /// Constructs a new `MlMedia`, deriving `kind` (`Video` vs `Audio`) using
    /// the exact rule from `MLMediaModel::Loader::load` and `loadItemById`:
    /// `i_type != VLC_ML_MEDIA_TYPE_AUDIO` -> `MLVideo`, otherwise `MLAudio`.
    pub fn new(id: i64, title: impl Into<String>, mrl: impl Into<String>, media_type: MlMediaType) -> Self {
        let kind = match media_type {
            MlMediaType::Audio => MlMediaKind::Audio,
            MlMediaType::Video | MlMediaType::Unknown => MlMediaKind::Video,
        };
        Self {
            id: MlItemId::new(id, MlParentType::Unknown),
            title: title.into(),
            file_name: String::new(),
            small_cover: String::new(),
            small_cover_status: MlThumbnailStatus::Missing,
            duration: VLC_TICK_INVALID,
            mrl: mrl.into(),
            media_type,
            kind,
            is_favorite: false,
            progress: 0.0,
            play_count: 0,
            last_played_date: 0,
        }
    }

    /// Sets duration from milliseconds (`VLCDuration::fromMS(media->i_duration)`).
    pub fn set_duration_ms(&mut self, duration_ms: i64) {
        self.duration = vlc_tick_from_ms(duration_ms);
    }

    /// Returns the small cover MRL and its status (for `MLVideo::smallCover(&status)`).
    pub fn small_cover_with_status(&self) -> (&str, MlThumbnailStatus) {
        (&self.small_cover, self.small_cover_status)
    }
}

/// Variant value returned by `MLMediaModel::itemRoleData`.
#[derive(Debug, Clone, PartialEq)]
pub enum MlRoleValue {
    ItemId(MlItemId),
    String(String),
    Duration(VlcTick),
    Bool(bool),
    Float(f64),
    UInt(u32),
    None,
}

/// Medialibrary event variants handled by `MLMediaModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEvent {
    MediaAdded,
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    AlbumUpdated { entity_id: i64 },
    AlbumDeleted { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    Other(i32),
}

/// Action taken by `MLMediaModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventAction {
    ResetRequested,
    UpdateItemInCache(MlItemId),
    DeleteItemInCache(MlItemId),
    DelegatedToBase(i32),
    Ignored,
}

/// Pending asynchronous medialibrary tasks queued onto the ML thread.
#[derive(Debug, Clone, PartialEq)]
pub enum MlPendingTask {
    SetFavorite {
        media_id: i64,
        is_favorite: bool,
    },
    ReloadFolder {
        parent_url: String,
    },
    GenerateThumbnail {
        media_id: i64,
        size: MlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    },
}

/// Abstract backend replacing `vlc_medialibrary_t*` / `MediaLib`.
pub trait MediaLibraryBackend {
    fn set_favorite(&mut self, media_id: i64, is_favorite: bool) -> VlcResult<()>;
    fn reload_folder(&mut self, parent_url: &str) -> VlcResult<()>;
    fn generate_thumbnail(
        &mut self,
        media_id: i64,
        size: MlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    ) -> VlcResult<()>;
    fn count_media(&self, query_params: &MlQueryParams) -> usize;
    fn count_media_of(
        &self,
        query_params: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> usize;
    fn list_media(&self, query_params: &MlQueryParams) -> Vec<MlMedia>;
    fn list_media_of(
        &self,
        query_params: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> Vec<MlMedia>;
    fn get_media(&self, media_id: i64) -> Option<MlMedia>;
}

/// Pure-Rust implementation of `MLMediaModel` (`modules/gui/qt/medialibrary/mlmediamodel.cpp`).
#[derive(Debug, Default)]
pub struct MlMediaModel {
    parent: MlItemId,
    items: Vec<MlMedia>,
    pending_tasks: RefCell<Vec<MlPendingTask>>,
    changed_rows: Vec<(usize, Vec<MlMediaRole>)>,
    reset_count: usize,
    updated_cache_ids: Vec<MlItemId>,
    deleted_cache_ids: Vec<MlItemId>,
    delegated_events: Vec<i32>,
}

impl MlMediaModel {
    /// Creates a new `MlMediaModel` with an optional parent `MlItemId`.
    pub fn new(parent: MlItemId) -> Self {
        Self {
            parent,
            items: Vec::new(),
            pending_tasks: RefCell::new(Vec::new()),
            changed_rows: Vec::new(),
            reset_count: 0,
            updated_cache_ids: Vec::new(),
            deleted_cache_ids: Vec::new(),
            delegated_events: Vec::new(),
        }
    }

    pub fn parent_id(&self) -> MlItemId {
        self.parent
    }

    pub fn set_parent_id(&mut self, parent: MlItemId) {
        self.parent = parent;
    }

    pub fn items(&self) -> &[MlMedia] {
        &self.items
    }

    pub fn set_items(&mut self, items: Vec<MlMedia>) {
        self.items = items;
    }

    pub fn reset_count(&self) -> usize {
        self.reset_count
    }

    pub fn changed_rows(&self) -> &[(usize, Vec<MlMediaRole>)] {
        &self.changed_rows
    }

    pub fn updated_cache_ids(&self) -> &[MlItemId] {
        &self.updated_cache_ids
    }

    pub fn deleted_cache_ids(&self) -> &[MlItemId] {
        &self.deleted_cache_ids
    }

    pub fn delegated_events(&self) -> &[i32] {
        &self.delegated_events
    }

    /// Drains any pending ML-thread tasks queued by `item_role_data` (`generateThumbnail`).
    pub fn take_pending_tasks(&self) -> Vec<MlPendingTask> {
        self.pending_tasks.borrow_mut().drain(..).collect()
    }

    /// Flushes all pending ML-thread tasks into the given `MediaLibraryBackend`.
    pub fn flush_pending_tasks(&self, ml: &mut dyn MediaLibraryBackend) -> VlcResult<()> {
        let tasks = self.take_pending_tasks();
        for task in tasks {
            match task {
                MlPendingTask::SetFavorite {
                    media_id,
                    is_favorite,
                } => ml.set_favorite(media_id, is_favorite)?,
                MlPendingTask::ReloadFolder { parent_url } => ml.reload_folder(&parent_url)?,
                MlPendingTask::GenerateThumbnail {
                    media_id,
                    size,
                    width,
                    height,
                    position,
                } => ml.generate_thumbnail(media_id, size, width, height, position)?,
            }
        }
        Ok(())
    }

    /// Port of `MLMediaModel::setMediaIsFavorite(const QModelIndex &index, bool isFavorite)`.
    pub fn set_media_is_favorite(
        &mut self,
        row: usize,
        is_favorite: bool,
        ml: &mut dyn MediaLibraryBackend,
    ) -> VlcResult<()> {
        let media = self
            .items
            .get_mut(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of bounds")))?;

        let id = media.id.id;
        ml.set_favorite(id, is_favorite)?;
        media.is_favorite = is_favorite;
        self.changed_rows
            .push((row, vec![MlMediaRole::MediaIsFavorite]));
        Ok(())
    }

    /// Port of `MLMediaModel::getParentURL(const QModelIndex &index)`.
    pub fn get_parent_url_at(&self, row: usize) -> VlcResult<String> {
        let media = self
            .items
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of bounds")))?;
        Ok(Self::get_parent_url(media))
    }

    /// Port of `MLMediaModel::getParentURL(const MLMedia *media) const`.
    pub fn get_parent_url(media: &MlMedia) -> String {
        get_parent_url_from_url(&media.mrl)
    }

    /// Port of `MLMediaModel::getPermissions(const MLMedia *media) const`.
    ///
    /// Returns `true` iff `media.mrl` resolves to a local file that exists and
    /// is writable by the user, and its parent directory also exists and is
    /// writable by the user.
    pub fn get_permissions(&self, media: &MlMedia) -> bool {
        let Some(local_path) = url_to_local_file(&media.mrl) else {
            return false;
        };

        if !is_path_user_writable(&local_path) {
            return false;
        }

        let parent_url = Self::get_parent_url(media);
        let Some(parent_path) = url_to_local_file(&parent_url) else {
            return false;
        };

        is_path_user_writable(&parent_path)
    }

    /// Port of `MLMediaModel::deleteFileFromSource(const QModelIndex &index)`.
    ///
    /// Removes the local file referenced by `media.mrl`; if removal succeeds,
    /// triggers `vlc_ml_reload_folder` on its parent URL. Returns `Ok(true)` if
    /// the file was deleted and reload was requested, or `Ok(false)` if deletion
    /// did not happen (non-local MRL or `remove_file` failed, matching upstream
    /// early return).
    pub fn delete_file_from_source(
        &self,
        row: usize,
        ml: &mut dyn MediaLibraryBackend,
    ) -> VlcResult<bool> {
        let media = self
            .items
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("row {row} out of bounds")))?;

        let Some(local_path) = url_to_local_file(&media.mrl) else {
            return Ok(false);
        };

        if fs::remove_file(&local_path).is_err() {
            return Ok(false);
        }

        let parent_url = self.get_parent_url_at(row)?;
        ml.reload_folder(&parent_url)?;
        Ok(true)
    }

    /// Port of `MLMediaModel::nameToCriteria(QByteArray name) const`.
    pub fn name_to_criteria(name: &str) -> MlSortingCriteria {
        match name {
            "title" => MlSortingCriteria::Alpha,
            "duration" => MlSortingCriteria::Duration,
            "insertion" => MlSortingCriteria::InsertionDate,
            _ => MlSortingCriteria::Default,
        }
    }

    /// Port of `MLMediaModel::roleNames() const`.
    pub fn role_names() -> HashMap<MlMediaRole, &'static str> {
        MlMediaRole::ALL
            .iter()
            .copied()
            .map(|role| (role, role.role_name()))
            .collect()
    }

    /// Port of `MLMediaModel::generateThumbnail(const MLVideo *video) const`.
    ///
    /// Enqueues a `vlc_ml_media_generate_thumbnail` request with
    /// `(VLC_ML_THUMBNAIL_SMALL, 512, 320, 0.15)`.
    pub fn generate_thumbnail(&self, media: &MlMedia) {
        self.pending_tasks
            .borrow_mut()
            .push(MlPendingTask::GenerateThumbnail {
                media_id: media.id.id,
                size: MlThumbnailSize::Small,
                width: THUMBNAIL_SMALL_WIDTH,
                height: THUMBNAIL_SMALL_HEIGHT,
                position: THUMBNAIL_GENERATION_POSITION,
            });
    }

    /// Port of `MLMediaModel::itemRoleData(const MLItem *item, int role) const`.
    pub fn item_role_data(&self, media: &MlMedia, role: MlMediaRole) -> MlRoleValue {
        match role {
            MlMediaRole::MediaId => MlRoleValue::ItemId(media.id),
            MlMediaRole::MediaTitle => MlRoleValue::String(media.title.clone()),
            MlMediaRole::MediaTitleFirstSymbol => {
                MlRoleValue::String(get_first_symbol(&media.title))
            }
            MlMediaRole::MediaFilename => MlRoleValue::String(media.file_name.clone()),
            MlMediaRole::MediaSmallCover => match media.kind {
                MlMediaKind::Video => {
                    let (thumbnail, status) = media.small_cover_with_status();
                    if matches!(
                        status,
                        MlThumbnailStatus::Missing | MlThumbnailStatus::Failure
                    ) {
                        self.generate_thumbnail(media);
                    }
                    MlRoleValue::String(thumbnail.to_owned())
                }
                MlMediaKind::Audio => MlRoleValue::String(media.small_cover.clone()),
            },
            MlMediaRole::MediaDuration => MlRoleValue::Duration(media.duration),
            MlMediaRole::MediaMrl => MlRoleValue::String(media.mrl.clone()),
            MlMediaRole::MediaIsVideo => {
                MlRoleValue::Bool(media.media_type != MlMediaType::Audio)
            }
            MlMediaRole::MediaIsFavorite => MlRoleValue::Bool(media.is_favorite),
            MlMediaRole::MediaIsLocal => MlRoleValue::Bool(is_local_file_url(&media.mrl)),
            MlMediaRole::MediaProgress => MlRoleValue::Float(media.progress),
            MlMediaRole::MediaPlaycount => MlRoleValue::UInt(media.play_count),
            MlMediaRole::MediaLastPlayedDate => {
                MlRoleValue::String(format_short_date(media.last_played_date))
            }
            MlMediaRole::MediaIsDeletableFile => MlRoleValue::Bool(self.get_permissions(media)),
        }
    }

    /// Port of `MLMediaModel::onVlcMlEvent(const MLEvent &event)`.
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventAction {
        match *event {
            MlEvent::MediaAdded => {
                self.reset_count += 1;
                MlEventAction::ResetRequested
            }
            MlEvent::MediaUpdated { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                self.updated_cache_ids.push(item_id);
                MlEventAction::UpdateItemInCache(item_id)
            }
            MlEvent::MediaDeleted { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                self.deleted_cache_ids.push(item_id);
                MlEventAction::DeleteItemInCache(item_id)
            }
            MlEvent::AlbumUpdated { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.reset_count += 1;
                    MlEventAction::ResetRequested
                } else {
                    MlEventAction::Ignored
                }
            }
            MlEvent::AlbumDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.reset_count += 1;
                    MlEventAction::ResetRequested
                } else {
                    MlEventAction::Ignored
                }
            }
            MlEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Genre
                    && self.parent.id == entity_id
                {
                    self.reset_count += 1;
                    MlEventAction::ResetRequested
                } else {
                    MlEventAction::Ignored
                }
            }
            MlEvent::Other(event_type) => {
                self.delegated_events.push(event_type);
                MlEventAction::DelegatedToBase(event_type)
            }
        }
    }

    /// Port of `MLMediaModel::createMLLoader() const`.
    pub fn create_ml_loader(&self) -> MlMediaLoader {
        MlMediaLoader::new(self.parent)
    }
}

/// Port of `MLMediaModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlMediaLoader {
    pub parent: MlItemId,
}

impl MlMediaLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    /// Port of `MLMediaModel::Loader::count(vlc_medialibrary_t *ml, const vlc_ml_query_params_t *queryParams) const`.
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> usize {
        if self.parent.id <= 0 {
            ml.count_media(query_params)
        } else {
            ml.count_media_of(query_params, self.parent.parent_type, self.parent.id)
        }
    }

    /// Port of `MLMediaModel::Loader::load(vlc_medialibrary_t *ml, const vlc_ml_query_params_t *queryParams) const`.
    pub fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> Vec<MlMedia> {
        let mut items = if self.parent.id <= 0 {
            ml.list_media(query_params)
        } else {
            ml.list_media_of(query_params, self.parent.parent_type, self.parent.id)
        };

        for media in &mut items {
            media.kind = classify_media_kind(media.media_type);
        }
        items
    }

    /// Port of `MLMediaModel::Loader::loadItemById(vlc_medialibrary_t *ml, MLItemId itemId) const`.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlMedia>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "loadItemById requires MlParentType::Unknown".to_owned(),
            ));
        }

        let Some(mut media) = ml.get_media(item_id.id) else {
            return Ok(None);
        };
        media.kind = classify_media_kind(media.media_type);
        Ok(Some(media))
    }
}

/// Classifies `vlc_ml_media_type_t` into `MLVideo` vs `MLAudio`.
const fn classify_media_kind(media_type: MlMediaType) -> MlMediaKind {
    match media_type {
        MlMediaType::Audio => MlMediaKind::Audio,
        MlMediaType::Video | MlMediaType::Unknown => MlMediaKind::Video,
    }
}

/// Port of `getFirstSymbol` from `mlhelper.cpp`.
pub fn get_first_symbol(title: &str) -> String {
    match title.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => "#".to_owned(),
    }
}

/// Port of `getParentURLFromURL` from `mlhelper.cpp` (`QUrl::adjusted(QUrl::RemoveFilename)`).
pub fn get_parent_url_from_url(mrl: &str) -> String {
    let base = mrl.split(['?', '#']).next().unwrap_or(mrl);
    if let Some(scheme_idx) = base.find("://") {
        let after_scheme = scheme_idx + 3;
        let rest = &base[after_scheme..];
        if let Some(slash_rel) = rest.rfind('/') {
            let cut = after_scheme + slash_rel + 1;
            return base[..cut].to_owned();
        }
        return base.to_owned();
    }
    if let Some(last_slash) = base.rfind(['/', '\\']) {
        return base[..=last_slash].to_owned();
    }
    String::new()
}

/// Checks whether `mrl` represents a local `file://` URL (`QUrl::isLocalFile()`).
pub fn is_local_file_url(mrl: &str) -> bool {
    url_to_local_file(mrl).is_some()
}

/// Converts a `file://` URL to a local `PathBuf`, returning `None` for non-local
/// or empty URLs (`QUrl::toLocalFile()`).
pub fn url_to_local_file(mrl: &str) -> Option<PathBuf> {
    let trimmed = mrl.trim();
    if trimmed.is_empty() {
        return None;
    }

    let without_fragment = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    let lower_prefix = without_fragment.get(..7)?.to_ascii_lowercase();
    if lower_prefix != "file://" {
        return None;
    }

    let rest = &without_fragment[7..];
    let raw_path = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        // UNC / Windows host form `file://server/share/path` or malformed relative path
        if rest.is_empty() {
            return None;
        }
        format!("//{rest}")
    };

    let decoded = percent_decode(&raw_path);
    if decoded.is_empty() {
        return None;
    }

    // Handle Windows drive-letter URLs such as `file:///C:/Users/...` -> `C:/Users/...`
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return Some(PathBuf::from(&decoded[1..]));
    }

    Some(PathBuf::from(decoded))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn is_path_user_writable(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(meta) => !meta.permissions().readonly(),
        Err(_) => false,
    }
}

/// Formats a Unix epoch timestamp (seconds) as a short `YYYY-MM-DD` UTC date string.
/// Returns an empty string for `epoch_secs <= 0`.
pub fn format_short_date(epoch_secs: i64) -> String {
    if epoch_secs <= 0 {
        return String::new();
    }
    let days = epoch_secs.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Howard Hinnant's civil-from-days conversion (days since 1970-01-01).
const fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockMediaLib {
        favorites: Vec<(i64, bool)>,
        reloaded_folders: Vec<String>,
        generated_thumbnails: Vec<(i64, MlThumbnailSize, u32, u32, f64)>,
        media_items: Vec<MlMedia>,
        parent_items: HashMap<(MlParentType, i64), Vec<MlMedia>>,
    }

    impl MediaLibraryBackend for MockMediaLib {
        fn set_favorite(&mut self, media_id: i64, is_favorite: bool) -> VlcResult<()> {
            self.favorites.push((media_id, is_favorite));
            Ok(())
        }

        fn reload_folder(&mut self, parent_url: &str) -> VlcResult<()> {
            self.reloaded_folders.push(parent_url.to_owned());
            Ok(())
        }

        fn generate_thumbnail(
            &mut self,
            media_id: i64,
            size: MlThumbnailSize,
            width: u32,
            height: u32,
            position: f64,
        ) -> VlcResult<()> {
            self.generated_thumbnails
                .push((media_id, size, width, height, position));
            Ok(())
        }

        fn count_media(&self, _query_params: &MlQueryParams) -> usize {
            self.media_items.len()
        }

        fn count_media_of(
            &self,
            _query_params: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> usize {
            self.parent_items
                .get(&(parent_type, parent_id))
                .map_or(0, Vec::len)
        }

        fn list_media(&self, _query_params: &MlQueryParams) -> Vec<MlMedia> {
            self.media_items.clone()
        }

        fn list_media_of(
            &self,
            _query_params: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> Vec<MlMedia> {
            self.parent_items
                .get(&(parent_type, parent_id))
                .cloned()
                .unwrap_or_default()
        }

        fn get_media(&self, media_id: i64) -> Option<MlMedia> {
            self.media_items
                .iter()
                .find(|m| m.id.id == media_id)
                .cloned()
        }
    }

    #[test]
    fn sorting_criteria_and_role_names_match_upstream() {
        assert_eq!(
            MlMediaModel::name_to_criteria("title"),
            MlSortingCriteria::Alpha
        );
        assert_eq!(
            MlMediaModel::name_to_criteria("duration"),
            MlSortingCriteria::Duration
        );
        assert_eq!(
            MlMediaModel::name_to_criteria("insertion"),
            MlSortingCriteria::InsertionDate
        );
        assert_eq!(
            MlMediaModel::name_to_criteria("unknown"),
            MlSortingCriteria::Default
        );

        let names = MlMediaModel::role_names();
        assert_eq!(names.len(), 14);
        assert_eq!(names.get(&MlMediaRole::MediaId), Some(&"id"));
        assert_eq!(names.get(&MlMediaRole::MediaTitleFirstSymbol), Some(&"title_first_symbol"));
        assert_eq!(names.get(&MlMediaRole::MediaIsDeletableFile), Some(&"isDeletableFile"));
    }

    #[test]
    fn role_data_and_thumbnail_generation_trigger() {
        let mut model = MlMediaModel::new(MlItemId::default());
        let mut video = MlMedia::new(
            42,
            "aurora.mkv",
            "file:///tmp/aurora.mkv",
            MlMediaType::Video,
        );
        video.set_duration_ms(1_500);
        video.small_cover_status = MlThumbnailStatus::Missing;

        let mut audio = MlMedia::new(
            43,
            "123_track.flac",
            "https://example.com/123_track.flac",
            MlMediaType::Audio,
        );
        audio.small_cover = "file:///tmp/cover.png".to_owned();
        audio.small_cover_status = MlThumbnailStatus::Missing;

        model.set_items(vec![video.clone(), audio.clone()]);

        assert_eq!(
            model.item_role_data(&video, MlMediaRole::MediaTitleFirstSymbol),
            MlRoleValue::String("A".to_owned())
        );
        assert_eq!(
            model.item_role_data(&video, MlMediaRole::MediaDuration),
            MlRoleValue::Duration(vlc_tick_from_ms(1_500))
        );
        assert_eq!(
            model.item_role_data(&video, MlMediaRole::MediaIsVideo),
            MlRoleValue::Bool(true)
        );
        assert_eq!(
            model.item_role_data(&video, MlMediaRole::MediaIsLocal),
            MlRoleValue::Bool(true)
        );
        assert_eq!(
            model.item_role_data(&video, MlMediaRole::MediaSmallCover),
            MlRoleValue::String(String::new())
        );

        let mut ml = MockMediaLib::default();
        model.flush_pending_tasks(&mut ml).unwrap();
        assert_eq!(
            ml.generated_thumbnails,
            vec![(
                42,
                MlThumbnailSize::Small,
                THUMBNAIL_SMALL_WIDTH,
                THUMBNAIL_SMALL_HEIGHT,
                THUMBNAIL_GENERATION_POSITION
            )]
        );

        // Audio items return smallCover directly without triggering video thumbnail generation.
        assert_eq!(
            model.item_role_data(&audio, MlMediaRole::MediaTitleFirstSymbol),
            MlRoleValue::String("#".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, MlMediaRole::MediaIsVideo),
            MlRoleValue::Bool(false)
        );
        assert_eq!(
            model.item_role_data(&audio, MlMediaRole::MediaIsLocal),
            MlRoleValue::Bool(false)
        );
        assert_eq!(
            model.item_role_data(&audio, MlMediaRole::MediaSmallCover),
            MlRoleValue::String("file:///tmp/cover.png".to_owned())
        );
        assert!(model.take_pending_tasks().is_empty());
    }

    #[test]
    fn ml_events_and_favorite_mutation() {
        let mut model = MlMediaModel::new(MlItemId::new(7, MlParentType::Album));
        model.set_items(vec![MlMedia::new(
            10,
            "Sample",
            "file:///tmp/sample.mp4",
            MlMediaType::Video,
        )]);

        let mut ml = MockMediaLib::default();
        model.set_media_is_favorite(0, true, &mut ml).unwrap();
        assert!(model.items()[0].is_favorite);
        assert_eq!(ml.favorites, vec![(10, true)]);
        assert_eq!(
            model.changed_rows(),
            &[(0, vec![MlMediaRole::MediaIsFavorite])]
        );

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded),
            MlEventAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 10 }),
            MlEventAction::UpdateItemInCache(MlItemId::new(10, MlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 10 }),
            MlEventAction::DeleteItemInCache(MlItemId::new(10, MlParentType::Unknown))
        );
        // Matching Album parent resets; non-matching or GenreDeleted is ignored.
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumUpdated { entity_id: 7 }),
            MlEventAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumDeleted { entity_id: 99 }),
            MlEventAction::Ignored
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GenreDeleted { entity_id: 7 }),
            MlEventAction::Ignored
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::Other(42)),
            MlEventAction::DelegatedToBase(42)
        );
    }

    #[test]
    fn loader_count_load_and_delete_file_from_source() {
        let mut ml = MockMediaLib::default();
        ml.media_items.push(MlMedia::new(
            1,
            "Clip",
            "file:///tmp/clip.mp4",
            MlMediaType::Video,
        ));
        ml.parent_items.insert(
            (MlParentType::Album, 5),
            vec![MlMedia::new(
                2,
                "Song",
                "file:///tmp/song.mp3",
                MlMediaType::Audio,
            )],
        );

        let root_loader = MlMediaLoader::new(MlItemId::default());
        let params = MlQueryParams::default();
        assert_eq!(root_loader.count(&ml, &params), 1);
        assert_eq!(root_loader.load(&ml, &params)[0].kind, MlMediaKind::Video);

        let album_loader = MlMediaLoader::new(MlItemId::new(5, MlParentType::Album));
        assert_eq!(album_loader.count(&ml, &params), 1);
        assert_eq!(album_loader.load(&ml, &params)[0].kind, MlMediaKind::Audio);

        assert!(
            root_loader
                .load_item_by_id(&ml, MlItemId::new(1, MlParentType::Album))
                .is_err()
        );
        assert_eq!(
            root_loader
                .load_item_by_id(&ml, MlItemId::new(1, MlParentType::Unknown))
                .unwrap()
                .map(|m| m.id.id),
            Some(1)
        );

        // Exercise real temporary file deletion + folder reload callback.
        let mut temp_path = std::env::temp_dir();
        temp_path.push(format!(
            "vlc_rust_mlmediamodel_delete_test_{}.tmp",
            std::process::id()
        ));
        let _ = fs::remove_file(&temp_path);
        fs::write(&temp_path, b"test").unwrap();

        let normalized = temp_path.to_string_lossy().replace('\\', "/");
        let file_url = if normalized.starts_with('/') {
            format!("file://{normalized}")
        } else {
            format!("file:///{normalized}")
        };

        let mut model = MlMediaModel::new(MlItemId::default());
        model.set_items(vec![MlMedia::new(99, "Temp", &file_url, MlMediaType::Video)]);
        assert!(model.get_permissions(&model.items()[0]));
        assert!(model.delete_file_from_source(0, &mut ml).unwrap());
        assert!(!temp_path.exists());
        assert_eq!(ml.reloaded_folders.len(), 1);
        assert_eq!(
            ml.reloaded_folders[0],
            get_parent_url_from_url(&file_url)
        );
    }
}
