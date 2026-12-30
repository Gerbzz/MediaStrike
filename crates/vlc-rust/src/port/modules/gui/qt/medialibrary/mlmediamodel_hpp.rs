//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlmediamodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlmediamodel.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Ash <ashutoshv191@gmail.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the `MLMediaModel` data model, QML role definitions (`Roles`),
//! media item metadata containers, sorting criteria mapping, medialibrary
//! event handling, and the `Loader` (`MLListCacheLoader::MLOp`) abstraction
//! in 100% safe, self-contained Rust.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Base Qt user role (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// QML model roles exposed by `MLMediaModel` (`MLMediaModel::Roles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum MediaRole {
    MediaId = QT_USER_ROLE,
    MediaTitle = QT_USER_ROLE + 1,
    MediaTitleFirstSymbol = QT_USER_ROLE + 2,
    MediaFilename = QT_USER_ROLE + 3,
    MediaSmallCover = QT_USER_ROLE + 4,
    MediaDuration = QT_USER_ROLE + 5,
    MediaMrl = QT_USER_ROLE + 6,
    MediaIsVideo = QT_USER_ROLE + 7,
    MediaIsFavorite = QT_USER_ROLE + 8,
    MediaIsLocal = QT_USER_ROLE + 9,
    MediaProgress = QT_USER_ROLE + 10,
    MediaPlaycount = QT_USER_ROLE + 11,
    MediaLastPlayedDate = QT_USER_ROLE + 12,
    MediaIsDeletableFile = QT_USER_ROLE + 13,
    MediaRolesCount = QT_USER_ROLE + 14,
}

impl MediaRole {
    /// All active data roles (excluding `MediaRolesCount`).
    pub const ALL: [MediaRole; 14] = [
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

    /// Converts a raw integer role identifier to `MediaRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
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

    /// Returns the QML role name string for this role (`MLMediaModel::roleNames`).
    pub const fn role_name(self) -> Option<&'static str> {
        match self {
            Self::MediaId => Some("id"),
            Self::MediaTitle => Some("title"),
            Self::MediaTitleFirstSymbol => Some("title_first_symbol"),
            Self::MediaFilename => Some("fileName"),
            Self::MediaSmallCover => Some("small_cover"),
            Self::MediaDuration => Some("duration"),
            Self::MediaMrl => Some("mrl"),
            Self::MediaIsVideo => Some("isVideo"),
            Self::MediaIsFavorite => Some("isFavorite"),
            Self::MediaIsLocal => Some("isLocal"),
            Self::MediaProgress => Some("progress"),
            Self::MediaPlaycount => Some("playcount"),
            Self::MediaLastPlayedDate => Some("last_played_date"),
            Self::MediaIsDeletableFile => Some("isDeletableFile"),
            Self::MediaRolesCount => None,
        }
    }
}

/// Parent container category in the VLC medialibrary (`vlc_ml_parent_type`).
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

/// Identifier pairing an entity ID with its parent type (`MLItemId`).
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

/// Media type classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    External,
    Stream,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    Crash,
    PersistentFailure,
}

/// Medialibrary query sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    NbVideo,
    NbAudio,
    NbMedia,
    NbAlbum,
    LastPlayedDate,
}

/// Query parameters passed to medialibrary list/count operations (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
}

/// Medialibrary event kind (`vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    AlbumUpdated,
    AlbumDeleted,
    GenreDeleted,
    Other(u32),
}

/// Medialibrary notification event (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MlEvent {
    pub event_type: MlEventType,
    pub entity_id: i64,
}

/// Action requested by `on_vlc_ml_event` on the model cache.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlModelAction {
    None,
    ResetRequested,
    UpdateItem(MlItemId),
    DeleteItem(MlItemId),
    DelegateToBase,
}

/// Media item record mirroring `MLMedia`, `MLVideo`, and `MLAudio` attributes.
#[derive(Debug, Clone, PartialEq)]
pub struct MlMedia {
    pub id: MlItemId,
    pub title: String,
    pub file_name: String,
    pub small_cover: String,
    pub thumbnail_status: MlThumbnailStatus,
    pub duration: VlcTick,
    pub mrl: String,
    pub media_type: MlMediaType,
    pub is_favorite: bool,
    pub progress: f32,
    pub play_count: u32,
    pub last_played_date: String,
}

impl Default for MlMedia {
    fn default() -> Self {
        Self {
            id: MlItemId::default(),
            title: String::new(),
            file_name: String::new(),
            small_cover: String::new(),
            thumbnail_status: MlThumbnailStatus::Missing,
            duration: VLC_TICK_INVALID,
            mrl: String::new(),
            media_type: MlMediaType::Unknown,
            is_favorite: false,
            progress: 0.0,
            play_count: 0,
            last_played_date: String::new(),
        }
    }
}

impl MlMedia {
    /// Returns whether this item represents a video/non-audio entry (`MEDIA_IS_VIDEO`).
    pub fn is_video(&self) -> bool {
        self.media_type != MlMediaType::Audio
    }

    /// Returns whether the media's MRL points to a local file (`MEDIA_IS_LOCAL`).
    pub fn is_local(&self) -> bool {
        mrl_to_local_path(&self.mrl).is_some()
    }
}

/// Typed value returned by `MLMediaModel::item_role_data` (mirrors `QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum MlRoleValue {
    Id(MlItemId),
    Text(String),
    Duration(VlcTick),
    Bool(bool),
    Float(f32),
    UInt(u32),
}

/// Trait abstracting medialibrary backend persistence & thumbnail operations
/// (`vlc_medialibrary_t` / `MediaLib`).
pub trait MlMediaBackend {
    fn count_media(&self, parent: MlItemId, params: &MlQueryParams) -> usize;
    fn load_media(&self, parent: MlItemId, params: &MlQueryParams) -> Vec<MlMedia>;
    fn load_media_by_id(&self, item_id: MlItemId) -> Option<MlMedia>;
    fn set_favorite(&mut self, media_id: i64, is_favorite: bool) -> VlcResult<()>;
    fn generate_thumbnail(&self, media_id: i64, width: u32, height: u32, position: f32) -> VlcResult<()>;
    fn reload_folder(&mut self, parent_url: &str) -> VlcResult<()>;
}

/// In-memory medialibrary backend useful for deterministic pure-Rust operation and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaBackend {
    pub items: Vec<MlMedia>,
    pub thumbnail_requests: std::cell::RefCell<Vec<(i64, u32, u32, f32)>>,
    pub reloaded_folders: Vec<String>,
}

impl MlMediaBackend for InMemoryMediaBackend {
    fn count_media(&self, _parent: MlItemId, params: &MlQueryParams) -> usize {
        self.filter_items(params).len()
    }

    fn load_media(&self, _parent: MlItemId, params: &MlQueryParams) -> Vec<MlMedia> {
        let mut filtered = self.filter_items(params);
        match params.sort {
            MlSortingCriteria::Alpha => filtered.sort_by(|a, b| a.title.cmp(&b.title)),
            MlSortingCriteria::Duration => filtered.sort_by_key(|m| m.duration),
            MlSortingCriteria::PlayCount => filtered.sort_by_key(|m| m.play_count),
            MlSortingCriteria::Filename => filtered.sort_by(|a, b| a.file_name.cmp(&b.file_name)),
            _ => {}
        }
        if params.desc {
            filtered.reverse();
        }
        let start = (params.offset as usize).min(filtered.len());
        let end = if params.nb_results == 0 {
            filtered.len()
        } else {
            start.saturating_add(params.nb_results as usize).min(filtered.len())
        };
        filtered[start..end].to_vec()
    }

    fn load_media_by_id(&self, item_id: MlItemId) -> Option<MlMedia> {
        self.items.iter().find(|m| m.id.id == item_id.id).cloned()
    }

    fn set_favorite(&mut self, media_id: i64, is_favorite: bool) -> VlcResult<()> {
        let media = self
            .items
            .iter_mut()
            .find(|m| m.id.id == media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {media_id}")))?;
        media.is_favorite = is_favorite;
        Ok(())
    }

    fn generate_thumbnail(&self, media_id: i64, width: u32, height: u32, position: f32) -> VlcResult<()> {
        self.thumbnail_requests
            .borrow_mut()
            .push((media_id, width, height, position));
        Ok(())
    }

    fn reload_folder(&mut self, parent_url: &str) -> VlcResult<()> {
        self.reloaded_folders.push(parent_url.to_string());
        Ok(())
    }
}

impl InMemoryMediaBackend {
    fn filter_items(&self, params: &MlQueryParams) -> Vec<MlMedia> {
        self.items
            .iter()
            .filter(|m| !params.favorite_only || m.is_favorite)
            .filter(|m| {
                params.pattern.as_ref().is_none_or(|pat| {
                    let needle = pat.to_lowercase();
                    m.title.to_lowercase().contains(&needle)
                        || m.file_name.to_lowercase().contains(&needle)
                })
            })
            .cloned()
            .collect()
    }
}

/// Loader implementation corresponding to `MLMediaModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Clone)]
pub struct MlMediaModelLoader {
    pub parent: MlItemId,
}

impl MlMediaModelLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    pub fn count<B: MlMediaBackend>(&self, backend: &B, query_params: &MlQueryParams) -> usize {
        backend.count_media(self.parent, query_params)
    }

    pub fn load<B: MlMediaBackend>(
        &self,
        backend: &B,
        query_params: &MlQueryParams,
    ) -> Vec<MlMedia> {
        backend.load_media(self.parent, query_params)
    }

    pub fn load_item_by_id<B: MlMediaBackend>(
        &self,
        backend: &B,
        item_id: MlItemId,
    ) -> Option<MlMedia> {
        backend.load_media_by_id(item_id)
    }
}

/// Pure-Rust representation of `MLMediaModel` (`modules/gui/qt/medialibrary/mlmediamodel.hpp`).
#[derive(Debug, Clone)]
pub struct MlMediaModel<B: MlMediaBackend = InMemoryMediaBackend> {
    pub parent: MlItemId,
    pub items: Vec<MlMedia>,
    pub backend: B,
}

impl<B: MlMediaBackend + Default> Default for MlMediaModel<B> {
    fn default() -> Self {
        Self::new(B::default())
    }
}

impl<B: MlMediaBackend> MlMediaModel<B> {
    /// Constructs a new `MlMediaModel` with the given medialibrary backend.
    pub fn new(backend: B) -> Self {
        Self {
            parent: MlItemId::default(),
            items: Vec::new(),
            backend,
        }
    }

    /// Updates the favorite flag on the item at `index` and persists it to the backend
    /// (`MLMediaModel::setMediaIsFavorite`).
    pub fn set_media_is_favorite(&mut self, index: usize, is_favorite: bool) -> VlcResult<()> {
        let item = self
            .items
            .get_mut(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("row index {index} out of bounds")))?;
        let media_id = item.id.id;
        self.backend.set_favorite(media_id, is_favorite)?;
        item.is_favorite = is_favorite;
        Ok(())
    }

    /// Returns the parent directory URL for the item at `index` (`MLMediaModel::getParentURL`).
    pub fn get_parent_url_at(&self, index: usize) -> Option<String> {
        self.items.get(index).and_then(|m| self.get_parent_url(m))
    }

    /// Returns the parent directory URL for `media` (`MLMediaModel::getParentURL(const MLMedia *)`).
    pub fn get_parent_url(&self, media: &MlMedia) -> Option<String> {
        parent_url_from_mrl(&media.mrl)
    }

    /// Checks whether the local media file and its parent directory are writable/deletable
    /// (`MLMediaModel::getPermissions`).
    pub fn get_permissions(&self, media: &MlMedia) -> bool {
        let Some(local_path) = mrl_to_local_path(&media.mrl) else {
            return false;
        };
        let Ok(file_meta) = fs::metadata(&local_path) else {
            return false;
        };
        if file_meta.permissions().readonly() {
            return false;
        }
        let Some(parent_path) = local_path.parent() else {
            return false;
        };
        let Ok(parent_meta) = fs::metadata(parent_path) else {
            return false;
        };
        !parent_meta.permissions().readonly()
    }

    /// Deletes the underlying local file for `index` and triggers folder reload on the backend
    /// (`MLMediaModel::deleteFileFromSource`).
    pub fn delete_file_from_source(&mut self, index: usize) -> VlcResult<()> {
        let media = self
            .items
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("row index {index} out of bounds")))?;
        let local_path = mrl_to_local_path(&media.mrl)
            .ok_or_else(|| VlcError::Unsupported(format!("non-local MRL: {}", media.mrl)))?;
        let parent_url = self.get_parent_url(media);
        fs::remove_file(&local_path)
            .map_err(|e| VlcError::Io(format!("failed to remove {}: {e}", local_path.display())))?;
        if let Some(url) = parent_url {
            self.backend.reload_folder(&url)?;
        }
        Ok(())
    }

    /// Returns the QML role-ID-to-name map (`MLMediaModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        MediaRole::ALL
            .iter()
            .filter_map(|&r| r.role_name().map(|name| (r as i32, name)))
            .collect()
    }

    /// Resolves role data for a media item (`MLMediaModel::itemRoleData`).
    pub fn item_role_data(&self, media: &MlMedia, role: i32) -> Option<MlRoleValue> {
        let role = MediaRole::from_i32(role)?;
        match role {
            MediaRole::MediaId => Some(MlRoleValue::Id(media.id)),
            MediaRole::MediaTitle => Some(MlRoleValue::Text(media.title.clone())),
            MediaRole::MediaTitleFirstSymbol => {
                Some(MlRoleValue::Text(first_symbol(&media.title)))
            }
            MediaRole::MediaFilename => Some(MlRoleValue::Text(media.file_name.clone())),
            MediaRole::MediaSmallCover => {
                if media.is_video()
                    && matches!(
                        media.thumbnail_status,
                        MlThumbnailStatus::Missing | MlThumbnailStatus::Failure
                    )
                {
                    let _ = self.generate_thumbnail(media);
                }
                Some(MlRoleValue::Text(media.small_cover.clone()))
            }
            MediaRole::MediaDuration => Some(MlRoleValue::Duration(media.duration)),
            MediaRole::MediaMrl => Some(MlRoleValue::Text(media.mrl.clone())),
            MediaRole::MediaIsVideo => Some(MlRoleValue::Bool(media.is_video())),
            MediaRole::MediaIsFavorite => Some(MlRoleValue::Bool(media.is_favorite)),
            MediaRole::MediaIsLocal => Some(MlRoleValue::Bool(media.is_local())),
            MediaRole::MediaProgress => Some(MlRoleValue::Float(media.progress)),
            MediaRole::MediaPlaycount => Some(MlRoleValue::UInt(media.play_count)),
            MediaRole::MediaLastPlayedDate => {
                Some(MlRoleValue::Text(media.last_played_date.clone()))
            }
            MediaRole::MediaIsDeletableFile => Some(MlRoleValue::Bool(self.get_permissions(media))),
            MediaRole::MediaRolesCount => None,
        }
    }

    /// Handles a medialibrary event and indicates the required model cache action
    /// (`MLMediaModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlModelAction {
        match event.event_type {
            MlEventType::MediaAdded => MlModelAction::ResetRequested,
            MlEventType::MediaUpdated => {
                MlModelAction::UpdateItem(MlItemId::new(event.entity_id, MlParentType::Unknown))
            }
            MlEventType::MediaDeleted => {
                MlModelAction::DeleteItem(MlItemId::new(event.entity_id, MlParentType::Unknown))
            }
            MlEventType::AlbumUpdated | MlEventType::AlbumDeleted => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Album
                    && self.parent.id == event.entity_id
                {
                    MlModelAction::ResetRequested
                } else {
                    MlModelAction::None
                }
            }
            MlEventType::GenreDeleted => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Genre
                    && self.parent.id == event.entity_id
                {
                    MlModelAction::ResetRequested
                } else {
                    MlModelAction::None
                }
            }
            MlEventType::Other(_) => MlModelAction::DelegateToBase,
        }
    }

    /// Creates a cache loader bound to this model's parent (`MLMediaModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> MlMediaModelLoader {
        MlMediaModelLoader::new(self.parent)
    }

    /// Maps a QML sort key name to its `MlSortingCriteria` (`MLMediaModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
        match name {
            "title" => MlSortingCriteria::Alpha,
            "duration" => MlSortingCriteria::Duration,
            "insertion" => MlSortingCriteria::InsertionDate,
            _ => MlSortingCriteria::Default,
        }
    }

    /// Requests generation of a small 512x320 thumbnail at 15% duration
    /// (`MLMediaModel::generateThumbnail`).
    pub fn generate_thumbnail(&self, video: &MlMedia) -> VlcResult<()> {
        self.backend
            .generate_thumbnail(video.id.id, 512, 320, 0.15)
    }
}

fn first_symbol(title: &str) -> String {
    title
        .trim_start()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

fn mrl_to_local_path(mrl: &str) -> Option<PathBuf> {
    let rest = mrl.strip_prefix("file://")?;
    #[cfg(windows)]
    let normalized = rest.strip_prefix('/').unwrap_or(rest);
    #[cfg(not(windows))]
    let normalized = rest;
    if normalized.is_empty() {
        return None;
    }
    Some(PathBuf::from(normalized))
}

fn parent_url_from_mrl(mrl: &str) -> Option<String> {
    if let Some((scheme, rest)) = mrl.split_once("://") {
        let trimmed = rest.trim_end_matches('/');
        let (parent, _) = trimmed.rsplit_once('/')?;
        if parent.is_empty() {
            return Some(format!("{scheme}:///"));
        }
        return Some(format!("{scheme}://{parent}"));
    }
    let parent = Path::new(mrl).parent()?;
    Some(parent.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_match_qt_user_role_layout_and_names() {
        assert_eq!(MediaRole::MediaId as i32, 0x0100);
        assert_eq!(MediaRole::MediaIsDeletableFile as i32, 0x0100 + 13);
        assert_eq!(MediaRole::MediaRolesCount as i32, 0x0100 + 14);
        assert_eq!(MediaRole::from_i32(0x0100 + 14), None);

        let model = MlMediaModel::<InMemoryMediaBackend>::default();
        let names = model.role_names();
        assert_eq!(names.len(), 14);
        assert_eq!(names.get(&(MediaRole::MediaId as i32)), Some(&"id"));
        assert_eq!(
            names.get(&(MediaRole::MediaTitleFirstSymbol as i32)),
            Some(&"title_first_symbol")
        );
        assert_eq!(
            names.get(&(MediaRole::MediaIsDeletableFile as i32)),
            Some(&"isDeletableFile")
        );
    }

    #[test]
    fn sorting_criteria_and_ml_events_behave_as_upstream() {
        let mut model = MlMediaModel::<InMemoryMediaBackend>::default();
        assert_eq!(model.name_to_criteria("title"), MlSortingCriteria::Alpha);
        assert_eq!(model.name_to_criteria("duration"), MlSortingCriteria::Duration);
        assert_eq!(
            model.name_to_criteria("insertion"),
            MlSortingCriteria::InsertionDate
        );
        assert_eq!(model.name_to_criteria("unknown"), MlSortingCriteria::Default);

        model.parent = MlItemId::new(42, MlParentType::Album);
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent {
                event_type: MlEventType::AlbumUpdated,
                entity_id: 42,
            }),
            MlModelAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent {
                event_type: MlEventType::AlbumUpdated,
                entity_id: 99,
            }),
            MlModelAction::None
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent {
                event_type: MlEventType::MediaUpdated,
                entity_id: 7,
            }),
            MlModelAction::UpdateItem(MlItemId::new(7, MlParentType::Unknown))
        );
    }

    #[test]
    fn item_role_data_favorite_and_thumbnail_trigger() {
        let media = MlMedia {
            id: MlItemId::new(11, MlParentType::Unknown),
            title: "alpha clip".to_string(),
            file_name: "alpha.mp4".to_string(),
            small_cover: String::new(),
            thumbnail_status: MlThumbnailStatus::Missing,
            duration: vlc_tick_from_sec(90),
            mrl: "https://example.org/videos/alpha.mp4".to_string(),
            media_type: MlMediaType::Video,
            is_favorite: false,
            progress: 0.5,
            play_count: 3,
            last_played_date: "2026-01-01".to_string(),
        };
        let backend = InMemoryMediaBackend {
            items: vec![media.clone()],
            ..Default::default()
        };
        let mut model = MlMediaModel::new(backend);
        model.items = vec![media];

        assert_eq!(
            model.item_role_data(&model.items[0], MediaRole::MediaTitleFirstSymbol as i32),
            Some(MlRoleValue::Text("A".to_string()))
        );
        assert_eq!(
            model.item_role_data(&model.items[0], MediaRole::MediaSmallCover as i32),
            Some(MlRoleValue::Text(String::new()))
        );
        assert_eq!(
            model.backend.thumbnail_requests.borrow().as_slice(),
            &[(11, 512, 320, 0.15)]
        );
        assert_eq!(
            model.get_parent_url_at(0),
            Some("https://example.org/videos".to_string())
        );

        model.set_media_is_favorite(0, true).unwrap();
        assert!(model.items[0].is_favorite);
        assert!(model.backend.items[0].is_favorite);
    }

    #[test]
    fn loader_counts_and_loads_matching_media() {
        let mut model = MlMediaModel::<InMemoryMediaBackend>::default();
        model.backend.items = vec![
            MlMedia {
                id: MlItemId::new(1, MlParentType::Unknown),
                title: "Beta".to_string(),
                duration: vlc_tick_from_sec(20),
                ..Default::default()
            },
            MlMedia {
                id: MlItemId::new(2, MlParentType::Unknown),
                title: "Alpha".to_string(),
                duration: vlc_tick_from_sec(10),
                ..Default::default()
            },
        ];

        let loader = model.create_ml_loader();
        let params = MlQueryParams {
            sort: MlSortingCriteria::Alpha,
            ..Default::default()
        };
        assert_eq!(loader.count(&model.backend, &params), 2);
        let loaded = loader.load(&model.backend, &params);
        assert_eq!(loaded[0].title, "Alpha");
        assert_eq!(loaded[1].title, "Beta");
        assert_eq!(
            loader
                .load_item_by_id(&model.backend, MlItemId::new(2, MlParentType::Unknown))
                .map(|m| m.title),
            Some("Alpha".to_string())
        );
    }
}
