//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideofoldersmodel.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlvideofoldersmodel.cpp` (and companion
//!   declarations in `mlvideofoldersmodel.hpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later
//!   project licensing).

use std::collections::HashMap;

use crate::prelude::*;

/// Cover image width in physical pixels (multiplied by 3 to cover most DPI settings; 16:10 ratio).
pub const MLVIDEOFOLDERSMODEL_COVER_WIDTH: i32 = 260 * 3;

/// Cover image height in physical pixels (multiplied by 3 to cover most DPI settings; 16:10 ratio).
pub const MLVIDEOFOLDERSMODEL_COVER_HEIGHT: i32 = 162 * 3;

/// Default placeholder artwork resource used when generating folder cover URLs.
pub const DEFAULT_VIDEO_FOLDER_COVER: &str = ":/placeholder/noart_videoCover.svg";

/// Image provider host identifier matching `MLCustomCover::providerId`.
pub const ML_CUSTOM_COVER_PROVIDER_ID: &str = "mlcustomcover";

/// Qt `DisplayRole` constant (`Qt::DisplayRole = 0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `UserRole` base constant (`Qt::UserRole = 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Role identifiers exposed by `MLVideoFoldersModel` to QML / item views.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum FolderRole {
    /// `FOLDER_ID = Qt::UserRole + 1`
    FolderId = QT_USER_ROLE + 1,
    /// `FOLDER_TITLE`
    FolderTitle = QT_USER_ROLE + 2,
    /// `FOLDER_TITLE_FIRST_SYMBOL`
    FolderTitleFirstSymbol = QT_USER_ROLE + 3,
    /// `FOLDER_THUMBNAIL`
    FolderThumbnail = QT_USER_ROLE + 4,
    /// `FOLDER_DURATION`
    FolderDuration = QT_USER_ROLE + 5,
    /// `FOLDER_COUNT`
    FolderCount = QT_USER_ROLE + 6,
    /// `FOLDER_NB_VIDEOS`
    FolderNbVideos = QT_USER_ROLE + 7,
}

impl FolderRole {
    /// Returns the numeric Qt item-data role value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Converts a raw role integer into a `FolderRole` if it matches one of the model roles.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            257 => Some(Self::FolderId),
            258 => Some(Self::FolderTitle),
            259 => Some(Self::FolderTitleFirstSymbol),
            260 => Some(Self::FolderThumbnail),
            261 => Some(Self::FolderDuration),
            262 => Some(Self::FolderCount),
            263 => Some(Self::FolderNbVideos),
            _ => None,
        }
    }

    /// Returns the QML role name string for this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::FolderId => "id",
            Self::FolderTitle => "title",
            Self::FolderTitleFirstSymbol => "title_first_symbol",
            Self::FolderThumbnail => "thumbnail",
            Self::FolderDuration => "duration",
            Self::FolderCount => "count",
            Self::FolderNbVideos => "nb_videos",
        }
    }
}

/// Parent entity type matching `enum vlc_ml_parent_type` in `vlc_media_library.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Media type matching `enum vlc_ml_media_type_t` in `vlc_media_library.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Sorting criteria matching `enum vlc_ml_sorting_criteria_t` in `vlc_media_library.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// MediaLibrary event type constants for folder events (`enum vlc_ml_event_type`).
pub const VLC_ML_EVENT_FOLDER_ADDED: i32 = 21;
pub const VLC_ML_EVENT_FOLDER_UPDATED: i32 = 22;
pub const VLC_ML_EVENT_FOLDER_DELETED: i32 = 23;

/// Invalid item identifier constant (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Strongly-typed media library item identifier (`MLItemId`).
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

impl MlItemId {
    /// Creates a new `MlItemId` with the given numeric ID and parent entity type.
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    /// Returns `true` if `id != INVALID_MLITEMID_ID`.
    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    /// Returns `true` if `parent_type != VlcMlParentType::Unknown`.
    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// Pure-Rust representation of `vlc_ml_folder_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    /// Sum of all member durations of the folder in milliseconds.
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// Pure-Rust representation of `MLFolder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlFolder {
    id: MlItemId,
    present: bool,
    banned: bool,
    title: String,
    mrl: String,
    /// Folder duration in milliseconds (matches `MLFolder::m_duration`).
    duration_ms: i64,
    count: u32,
    audio_count: u32,
    video_count: u32,
}

impl MlFolder {
    /// Constructs an `MlFolder` from a `VlcMlFolder` descriptor (`MLFolder::MLFolder`).
    pub fn from_vlc_folder(data: &VlcMlFolder) -> Self {
        Self {
            id: MlItemId::new(data.id, VlcMlParentType::Folder),
            present: data.present,
            banned: data.banned,
            title: data.name.clone(),
            mrl: data.mrl.clone(),
            duration_ms: data.duration_ms,
            count: data.nb_media,
            audio_count: data.nb_audio,
            video_count: data.nb_video,
        }
    }

    /// Returns the `MlItemId` (`MLItem::getId`).
    pub const fn id(&self) -> MlItemId {
        self.id
    }

    /// Returns whether the folder is currently present (`MLFolder::isPresent`).
    pub const fn is_present(&self) -> bool {
        self.present
    }

    /// Returns whether the folder is banned (`MLFolder::isBanned`).
    pub const fn is_banned(&self) -> bool {
        self.banned
    }

    /// Returns the folder title (`MLFolder::getTitle`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the folder MRL (`MLFolder::getMRL`).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the folder duration in milliseconds.
    pub const fn duration_ms(&self) -> i64 {
        self.duration_ms
    }

    /// Returns the folder duration as a `VlcTick` (microseconds).
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration_ms)
    }

    /// Returns the total media count in the folder (`MLFolder::getCount`).
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// Returns the audio count in the folder (`MLFolder::getAudioCount`).
    pub const fn audio_count(&self) -> u32 {
        self.audio_count
    }

    /// Returns the video count in the folder (`MLFolder::getVideoCount`).
    pub const fn video_count(&self) -> u32 {
        self.video_count
    }
}

/// Generic parameter set for medialibrary queries (`vlc_ml_query_params_t`).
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

/// Value returned by `MLVideoFoldersModel::itemRoleData` (mirrors `QVariant`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlRoleValue {
    /// Empty / invalid `QVariant()`.
    Invalid,
    /// `MLItemId` value (`FOLDER_ID`).
    ItemId(MlItemId),
    /// String value (`Qt::DisplayRole`, `FOLDER_TITLE`, `FOLDER_TITLE_FIRST_SYMBOL`, `FOLDER_THUMBNAIL`).
    Text(String),
    /// Duration value (`FOLDER_DURATION`) stored in milliseconds.
    DurationMs(i64),
    /// Unsigned item/video count (`FOLDER_COUNT`, `FOLDER_NB_VIDEOS`).
    Count(u32),
}

/// Event payload forwarded to `MLVideoFoldersModel::onVlcMlEvent` (mirrors `MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub i_type: i32,
    pub entity_id: i64,
}

impl MlEvent {
    /// Creates an `MlEvent` with the given event type and entity identifier.
    pub const fn new(i_type: i32, entity_id: i64) -> Self {
        Self { i_type, entity_id }
    }
}

/// Action resulting from `MLVideoFoldersModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventAction {
    /// `emit resetRequested();`
    ResetRequested,
    /// `updateItemInCache(MlItemId(entity_id, VLC_ML_PARENT_FOLDER));`
    UpdateItemInCache(MlItemId),
    /// `deleteItemInCache(MlItemId(entity_id, VLC_ML_PARENT_FOLDER));`
    DeleteItemInCache(MlItemId),
    /// Delegated to `MLBaseModel::onVlcMlEvent(event)`.
    DelegatedToBase(i32),
}

/// Port of `getFirstSymbol` from `mlhelper.cpp`.
///
/// Returns the upper-case first character when the string begins with a Unicode
/// alphabetic letter, or `"#"` otherwise.
pub fn get_first_symbol(s: &str) -> String {
    match s.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => String::from("#"),
    }
}

/// Port of `MLCustomCover::url` from `mlcustomcover.cpp` for folder thumbnails.
///
/// Constructs the `image://mlcustomcover?...` URL with query parameters matching Qt's
/// `QUrl` + `QUrlQuery` serialization order.
pub fn ml_custom_cover_url(
    parent_id: MlItemId,
    width: i32,
    height: i32,
    default_cover: &str,
    count_x: i32,
    count_y: i32,
    blur: i32,
    split_duplicate: bool,
) -> String {
    let split = if split_duplicate { 1 } else { 0 };
    format!(
        "image://{provider}?id={id}&type={ptype}&width={w}&height={h}&countX={cx}&countY={cy}&blur={blur}&split={split}&default_cover={default_cover}",
        provider = ML_CUSTOM_COVER_PROVIDER_ID,
        id = parent_id.id,
        ptype = parent_id.parent_type as i32,
        w = width,
        h = height,
        cx = count_x,
        cy = count_y,
        blur = blur,
        split = split,
        default_cover = default_cover,
    )
}

/// Trait abstracting the `vlc_medialibrary_t` C API calls required by `MLVideoFoldersModel::Loader`.
pub trait MediaLibraryBackend {
    /// Mirrors `vlc_ml_count_folders_by_type(ml, queryParams, mediaType)`.
    fn count_folders_by_type(
        &self,
        query_params: &VlcMlQueryParams,
        media_type: VlcMlMediaType,
    ) -> usize;

    /// Mirrors `vlc_ml_list_folders_by_type(ml, queryParams, mediaType)`.
    fn list_folders_by_type(
        &self,
        query_params: &VlcMlQueryParams,
        media_type: VlcMlMediaType,
    ) -> Option<Vec<VlcMlFolder>>;

    /// Mirrors `vlc_ml_get_folder(ml, itemId.id)`.
    fn get_folder(&self, id: i64) -> Option<VlcMlFolder>;
}

/// Port of `MLVideoFoldersModel::Loader` (`MLListCacheLoader::MLOp` implementation).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct MlVideoFoldersLoader;

impl MlVideoFoldersLoader {
    /// Creates a new `MlVideoFoldersLoader`.
    pub const fn new() -> Self {
        Self
    }

    /// Counts video folders matching `query_params`.
    pub fn count(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> usize {
        ml.count_folders_by_type(query_params, VlcMlMediaType::Video)
    }

    /// Loads video folders matching `query_params`.
    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MlFolder> {
        let Some(list) = ml.list_folders_by_type(query_params, VlcMlMediaType::Video) else {
            return Vec::new();
        };

        list.iter().map(MlFolder::from_vlc_folder).collect()
    }

    /// Loads a single folder by its `MlItemId`, asserting `parent_type == VlcMlParentType::Folder`.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MlItemId,
    ) -> Option<MlFolder> {
        assert_eq!(item_id.parent_type, VlcMlParentType::Folder);
        ml.get_folder(item_id.id)
            .map(|folder| MlFolder::from_vlc_folder(&folder))
    }

    /// Non-panicking checked variant of [`Self::load_item_by_id`] returning `VlcResult`.
    pub fn try_load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlFolder>> {
        if item_id.parent_type != VlcMlParentType::Folder {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_FOLDER, got {:?}",
                item_id.parent_type
            )));
        }
        Ok(ml
            .get_folder(item_id.id)
            .map(|folder| MlFolder::from_vlc_folder(&folder)))
    }
}

/// Port of `MLVideoFoldersModel` (`MLBaseModel` subclass for video folders).
#[derive(Debug, Default, Clone)]
pub struct MlVideoFoldersModel {
    /// Cached folder items tracked for cache update/delete/reset event handling.
    cache: Vec<MlFolder>,
    /// Count of reset requests emitted via `onVlcMlEvent`.
    reset_count: u64,
}

impl MlVideoFoldersModel {
    /// Constructs a new `MLVideoFoldersModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the role name mapping (`MLVideoFoldersModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (FolderRole::FolderId.as_raw(), FolderRole::FolderId.role_name()),
            (
                FolderRole::FolderTitle.as_raw(),
                FolderRole::FolderTitle.role_name(),
            ),
            (
                FolderRole::FolderTitleFirstSymbol.as_raw(),
                FolderRole::FolderTitleFirstSymbol.role_name(),
            ),
            (
                FolderRole::FolderThumbnail.as_raw(),
                FolderRole::FolderThumbnail.role_name(),
            ),
            (
                FolderRole::FolderDuration.as_raw(),
                FolderRole::FolderDuration.role_name(),
            ),
            (
                FolderRole::FolderCount.as_raw(),
                FolderRole::FolderCount.role_name(),
            ),
            (
                FolderRole::FolderNbVideos.as_raw(),
                FolderRole::FolderNbVideos.role_name(),
            ),
        ])
    }

    /// Returns role data for a folder item (`MLVideoFoldersModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MlFolder>, role: i32) -> MlRoleValue {
        let Some(folder) = item else {
            return MlRoleValue::Invalid;
        };

        if role == QT_DISPLAY_ROLE {
            return MlRoleValue::Text(folder.title().to_string());
        }

        match FolderRole::from_raw(role) {
            Some(FolderRole::FolderId) => MlRoleValue::ItemId(folder.id()),
            Some(FolderRole::FolderTitle) => MlRoleValue::Text(folder.title().to_string()),
            Some(FolderRole::FolderTitleFirstSymbol) => {
                MlRoleValue::Text(get_first_symbol(folder.title()))
            }
            Some(FolderRole::FolderThumbnail) => MlRoleValue::Text(ml_custom_cover_url(
                folder.id(),
                MLVIDEOFOLDERSMODEL_COVER_WIDTH,
                MLVIDEOFOLDERSMODEL_COVER_HEIGHT,
                DEFAULT_VIDEO_FOLDER_COVER,
                2,
                2,
                0,
                false,
            )),
            Some(FolderRole::FolderDuration) => MlRoleValue::DurationMs(folder.duration_ms()),
            Some(FolderRole::FolderCount | FolderRole::FolderNbVideos) => {
                MlRoleValue::Count(folder.video_count())
            }
            None => MlRoleValue::Invalid,
        }
    }

    /// Maps a QML sort column name to `vlc_ml_sorting_criteria_t` (`MLVideoFoldersModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "title" => VlcMlSortingCriteria::Alpha,
            "duration" => VlcMlSortingCriteria::Duration,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Creates the folder loader (`MLVideoFoldersModel::createMLLoader`).
    pub const fn create_ml_loader(&self) -> MlVideoFoldersLoader {
        MlVideoFoldersLoader::new()
    }

    /// Handles a MediaLibrary event (`MLVideoFoldersModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventAction {
        match event.i_type {
            VLC_ML_EVENT_FOLDER_ADDED => {
                self.reset_count = self.reset_count.saturating_add(1);
                MlEventAction::ResetRequested
            }
            VLC_ML_EVENT_FOLDER_UPDATED => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Folder);
                MlEventAction::UpdateItemInCache(item_id)
            }
            VLC_ML_EVENT_FOLDER_DELETED => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Folder);
                self.cache.retain(|f| f.id() != item_id);
                MlEventAction::DeleteItemInCache(item_id)
            }
            other => MlEventAction::DelegatedToBase(other),
        }
    }

    /// Populates the local cache from a backend using [`MlVideoFoldersLoader`].
    pub fn reload_from_backend(
        &mut self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> usize {
        let loader = self.create_ml_loader();
        self.cache = loader.load(ml, query_params);
        self.cache.len()
    }

    /// Returns the currently cached folders.
    pub fn cached_folders(&self) -> &[MlFolder] {
        &self.cache
    }

    /// Returns the number of times a model reset was requested by `VLC_ML_EVENT_FOLDER_ADDED`.
    pub const fn reset_count(&self) -> u64 {
        self.reset_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLibrary {
        folders: Vec<VlcMlFolder>,
        return_none_on_list: bool,
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn count_folders_by_type(
            &self,
            _query_params: &VlcMlQueryParams,
            media_type: VlcMlMediaType,
        ) -> usize {
            if media_type != VlcMlMediaType::Video {
                return 0;
            }
            self.folders.iter().filter(|f| f.nb_video > 0).count()
        }

        fn list_folders_by_type(
            &self,
            _query_params: &VlcMlQueryParams,
            media_type: VlcMlMediaType,
        ) -> Option<Vec<VlcMlFolder>> {
            if self.return_none_on_list || media_type != VlcMlMediaType::Video {
                return None;
            }
            Some(
                self.folders
                    .iter()
                    .filter(|f| f.nb_video > 0)
                    .cloned()
                    .collect(),
            )
        }

        fn get_folder(&self, id: i64) -> Option<VlcMlFolder> {
            self.folders.iter().find(|f| f.id == id).cloned()
        }
    }

    fn sample_vlc_folder(id: i64, name: &str, nb_video: u32, duration_ms: i64) -> VlcMlFolder {
        VlcMlFolder {
            id,
            name: name.to_string(),
            mrl: format!("file:///videos/{id}"),
            nb_media: nb_video + 1,
            nb_video,
            nb_audio: 1,
            duration_ms,
            is_favorite: false,
            present: true,
            banned: false,
        }
    }

    #[test]
    fn role_names_and_constants_match_upstream() {
        assert_eq!(MLVIDEOFOLDERSMODEL_COVER_WIDTH, 780);
        assert_eq!(MLVIDEOFOLDERSMODEL_COVER_HEIGHT, 486);

        let model = MlVideoFoldersModel::new();
        let roles = model.role_names();
        assert_eq!(roles.len(), 7);
        assert_eq!(roles.get(&FolderRole::FolderId.as_raw()), Some(&"id"));
        assert_eq!(roles.get(&FolderRole::FolderTitle.as_raw()), Some(&"title"));
        assert_eq!(
            roles.get(&FolderRole::FolderTitleFirstSymbol.as_raw()),
            Some(&"title_first_symbol")
        );
        assert_eq!(
            roles.get(&FolderRole::FolderThumbnail.as_raw()),
            Some(&"thumbnail")
        );
        assert_eq!(
            roles.get(&FolderRole::FolderDuration.as_raw()),
            Some(&"duration")
        );
        assert_eq!(roles.get(&FolderRole::FolderCount.as_raw()), Some(&"count"));
        assert_eq!(
            roles.get(&FolderRole::FolderNbVideos.as_raw()),
            Some(&"nb_videos")
        );
    }

    #[test]
    fn item_role_data_returns_expected_variants() {
        let model = MlVideoFoldersModel::new();
        assert_eq!(
            model.item_role_data(None, FolderRole::FolderTitle.as_raw()),
            MlRoleValue::Invalid
        );

        let folder = MlFolder::from_vlc_folder(&sample_vlc_folder(42, "movies", 5, 12_500));
        assert_eq!(folder.duration_tick(), vlc_tick_from_ms(12_500));

        assert_eq!(
            model.item_role_data(Some(&folder), QT_DISPLAY_ROLE),
            MlRoleValue::Text("movies".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderId.as_raw()),
            MlRoleValue::ItemId(MlItemId::new(42, VlcMlParentType::Folder))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderTitleFirstSymbol.as_raw()),
            MlRoleValue::Text("M".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderDuration.as_raw()),
            MlRoleValue::DurationMs(12_500)
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderCount.as_raw()),
            MlRoleValue::Count(5)
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderNbVideos.as_raw()),
            MlRoleValue::Count(5)
        );
        assert_eq!(
            model.item_role_data(Some(&folder), FolderRole::FolderThumbnail.as_raw()),
            MlRoleValue::Text(
                "image://mlcustomcover?id=42&type=6&width=780&height=486&countX=2&countY=2&blur=0&split=0&default_cover=:/placeholder/noart_videoCover.svg".to_string()
            )
        );
        assert_eq!(
            model.item_role_data(Some(&folder), 9999),
            MlRoleValue::Invalid
        );
        assert_eq!(get_first_symbol("1234"), "#");
        assert_eq!(get_first_symbol(""), "#");
    }

    #[test]
    fn name_to_criteria_and_events_work() {
        let mut model = MlVideoFoldersModel::new();
        assert_eq!(model.name_to_criteria("title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("unknown"),
            VlcMlSortingCriteria::Default
        );

        let backend = MockMediaLibrary {
            folders: vec![
                sample_vlc_folder(1, "Clips", 3, 1000),
                sample_vlc_folder(2, "Trailers", 2, 2000),
            ],
            return_none_on_list: false,
        };
        assert_eq!(
            model.reload_from_backend(&backend, &VlcMlQueryParams::default()),
            2
        );

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VLC_ML_EVENT_FOLDER_ADDED, 3)),
            MlEventAction::ResetRequested
        );
        assert_eq!(model.reset_count(), 1);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VLC_ML_EVENT_FOLDER_UPDATED, 1)),
            MlEventAction::UpdateItemInCache(MlItemId::new(1, VlcMlParentType::Folder))
        );

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VLC_ML_EVENT_FOLDER_DELETED, 1)),
            MlEventAction::DeleteItemInCache(MlItemId::new(1, VlcMlParentType::Folder))
        );
        assert_eq!(model.cached_folders().len(), 1);
        assert_eq!(model.cached_folders()[0].id().id, 2);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(0, 99)),
            MlEventAction::DelegatedToBase(0)
        );
    }

    #[test]
    fn loader_count_load_and_load_item_by_id() {
        let loader = MlVideoFoldersModel::new().create_ml_loader();
        let params = VlcMlQueryParams::default();

        let empty_backend = MockMediaLibrary {
            folders: vec![sample_vlc_folder(10, "Empty", 0, 0)],
            return_none_on_list: true,
        };
        assert_eq!(loader.count(&empty_backend, &params), 0);
        assert!(loader.load(&empty_backend, &params).is_empty());

        let backend = MockMediaLibrary {
            folders: vec![
                sample_vlc_folder(10, "Docs", 4, 5000),
                sample_vlc_folder(11, "AudioOnly", 0, 3000),
            ],
            return_none_on_list: false,
        };
        assert_eq!(loader.count(&backend, &params), 1);
        let loaded = loader.load(&backend, &params);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title(), "Docs");

        let found = loader.load_item_by_id(&backend, MlItemId::new(10, VlcMlParentType::Folder));
        assert_eq!(found.as_ref().map(|f| f.title()), Some("Docs"));
        assert!(loader
            .load_item_by_id(&backend, MlItemId::new(999, VlcMlParentType::Folder))
            .is_none());

        let err = loader.try_load_item_by_id(&backend, MlItemId::new(10, VlcMlParentType::Album));
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
