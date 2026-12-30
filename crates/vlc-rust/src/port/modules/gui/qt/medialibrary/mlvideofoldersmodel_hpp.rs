//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideofoldersmodel.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/medialibrary/mlvideofoldersmodel.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Authors: Benjamin Arnaud <bunjee@omega.gg>
//! - Upstream license: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::UserRole` base constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Cover width requested by `MLVideoFoldersModel` thumbnails (`260 * 3`, 16:10 aspect ratio).
pub const MLVIDEOFOLDERSMODEL_COVER_WIDTH: u32 = 260 * 3;

/// Cover height requested by `MLVideoFoldersModel` thumbnails (`162 * 3`, 16:10 aspect ratio).
pub const MLVIDEOFOLDERSMODEL_COVER_HEIGHT: u32 = 162 * 3;

/// Placeholder artwork resource path for video folder covers.
pub const MLVIDEOFOLDERSMODEL_NOART_PLACEHOLDER: &str = ":/placeholder/noart_videoCover.svg";

/// Item roles exposed by [`MLVideoFoldersModel`] (`MLVideoFoldersModel::Roles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Roles {
    FolderId = QT_USER_ROLE + 1,
    FolderTitle = QT_USER_ROLE + 2,
    FolderTitleFirstSymbol = QT_USER_ROLE + 3,
    FolderThumbnail = QT_USER_ROLE + 4,
    FolderDuration = QT_USER_ROLE + 5,
    FolderCount = QT_USER_ROLE + 6,
    FolderNbVideos = QT_USER_ROLE + 7,
}

impl Roles {
    pub const FOLDER_ID: i32 = Self::FolderId as i32;
    pub const FOLDER_TITLE: i32 = Self::FolderTitle as i32;
    pub const FOLDER_TITLE_FIRST_SYMBOL: i32 = Self::FolderTitleFirstSymbol as i32;
    pub const FOLDER_THUMBNAIL: i32 = Self::FolderThumbnail as i32;
    pub const FOLDER_DURATION: i32 = Self::FolderDuration as i32;
    pub const FOLDER_COUNT: i32 = Self::FolderCount as i32;
    pub const FOLDER_NB_VIDEOS: i32 = Self::FolderNbVideos as i32;

    /// Converts a raw Qt role integer into [`Roles`], if recognized.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            Self::FOLDER_ID => Some(Self::FolderId),
            Self::FOLDER_TITLE => Some(Self::FolderTitle),
            Self::FOLDER_TITLE_FIRST_SYMBOL => Some(Self::FolderTitleFirstSymbol),
            Self::FOLDER_THUMBNAIL => Some(Self::FolderThumbnail),
            Self::FOLDER_DURATION => Some(Self::FolderDuration),
            Self::FOLDER_COUNT => Some(Self::FolderCount),
            Self::FOLDER_NB_VIDEOS => Some(Self::FolderNbVideos),
            _ => None,
        }
    }

    /// Returns the QML role name associated with this role.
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

/// Parent entity type identifier for medialibrary items (`vlc_ml_parent_type`).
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

/// Media type filter (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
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
}

/// Query parameters passed to medialibrary count/list operations (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub search_pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub desc: bool,
    pub sort: VlcMlSortingCriteria,
    pub favorite_only: bool,
    pub public_only: bool,
}

/// Typed identifier for a medialibrary item (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub item_type: VlcMlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, item_type: VlcMlParentType) -> Self {
        Self { id, item_type }
    }
}

/// Pure-Rust representation of a medialibrary folder item (`MLFolder` / `vlc_ml_folder_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MLFolder {
    pub id: MLItemId,
    pub present: bool,
    pub banned: bool,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
    pub count: u32,
    pub audio_count: u32,
    pub video_count: u32,
}

impl MLFolder {
    pub fn new(id: i64, title: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            id: MLItemId::new(id, VlcMlParentType::Folder),
            present: true,
            banned: false,
            title: title.into(),
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            count: 0,
            audio_count: 0,
            video_count: 0,
        }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    pub const fn is_present(&self) -> bool {
        self.present
    }

    pub const fn is_banned(&self) -> bool {
        self.banned
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    pub fn get_mrl(&self) -> &str {
        &self.mrl
    }

    pub const fn get_duration(&self) -> VlcTick {
        self.duration
    }

    pub const fn get_count(&self) -> u32 {
        self.count
    }

    pub const fn get_audio_count(&self) -> u32 {
        self.audio_count
    }

    pub const fn get_video_count(&self) -> u32 {
        self.video_count
    }
}

/// Medialibrary event kinds handled by `MLVideoFoldersModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    FolderAdded,
    FolderUpdated,
    FolderDeleted,
    Other(i32),
}

/// Medialibrary event payload (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLEvent {
    pub event_type: VlcMlEventType,
    pub entity_id: i64,
}

impl MLEvent {
    pub const fn new(event_type: VlcMlEventType, entity_id: i64) -> Self {
        Self {
            event_type,
            entity_id,
        }
    }
}

/// Action taken by [`MLVideoFoldersModel::on_vlc_ml_event`] in response to an [`MLEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MLModelEventAction {
    ResetRequested,
    UpdateItem(MLItemId),
    DeleteItem(MLItemId),
    ForwardToBaseModel,
}

/// Abstract medialibrary backend interface used by [`MLVideoFoldersLoader`].
pub trait VlcMediaLibrary {
    fn count_folders_by_type(
        &self,
        query_params: &VlcMlQueryParams,
        media_type: VlcMlMediaType,
    ) -> usize;

    fn list_folders_by_type(
        &self,
        query_params: &VlcMlQueryParams,
        media_type: VlcMlMediaType,
    ) -> Vec<MLFolder>;

    fn get_folder(&self, folder_id: i64) -> Option<MLFolder>;
}

/// Cache loader trait mirroring `MLListCacheLoader::MLOp`.
pub trait MLListCacheLoaderOp {
    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize;

    fn load(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> Vec<MLFolder>;

    fn load_item_by_id(&self, ml: &dyn VlcMediaLibrary, item_id: MLItemId) -> Option<MLFolder>;
}

/// Loader implementation mirroring `MLVideoFoldersModel::Loader`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MLVideoFoldersLoader;

impl MLVideoFoldersLoader {
    pub const fn new() -> Self {
        Self
    }
}

impl MLListCacheLoaderOp for MLVideoFoldersLoader {
    fn count(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> usize {
        ml.count_folders_by_type(query_params, VlcMlMediaType::Video)
    }

    fn load(&self, ml: &dyn VlcMediaLibrary, query_params: &VlcMlQueryParams) -> Vec<MLFolder> {
        ml.list_folders_by_type(query_params, VlcMlMediaType::Video)
    }

    fn load_item_by_id(&self, ml: &dyn VlcMediaLibrary, item_id: MLItemId) -> Option<MLFolder> {
        if item_id.item_type != VlcMlParentType::Folder {
            return None;
        }
        ml.get_folder(item_id.id)
    }
}

/// Model for video folders stored in the VLC medialibrary (`MLVideoFoldersModel`).
#[derive(Debug, Clone, Default)]
pub struct MLVideoFoldersModel {
    pub reset_count: u64,
    pub updated_items: Vec<MLItemId>,
    pub deleted_items: Vec<MLItemId>,
}

impl MLVideoFoldersModel {
    /// Constructs a new `MLVideoFoldersModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the QHash-equivalent role ID -> role name mapping (`roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (Roles::FOLDER_ID, Roles::FolderId.role_name()),
            (Roles::FOLDER_TITLE, Roles::FolderTitle.role_name()),
            (
                Roles::FOLDER_TITLE_FIRST_SYMBOL,
                Roles::FolderTitleFirstSymbol.role_name(),
            ),
            (Roles::FOLDER_THUMBNAIL, Roles::FolderThumbnail.role_name()),
            (Roles::FOLDER_DURATION, Roles::FolderDuration.role_name()),
            (Roles::FOLDER_COUNT, Roles::FolderCount.role_name()),
            (Roles::FOLDER_NB_VIDEOS, Roles::FolderNbVideos.role_name()),
        ])
    }

    /// Extracts role data for a folder item (`itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MLFolder>, role: i32) -> Option<VlcValue> {
        let folder = item?;

        if role == QT_DISPLAY_ROLE {
            return Some(VlcValue::String(folder.get_title().to_string()));
        }

        match Roles::from_i32(role)? {
            Roles::FolderId => Some(VlcValue::Int(folder.get_id().id)),
            Roles::FolderTitle => Some(VlcValue::String(folder.get_title().to_string())),
            Roles::FolderTitleFirstSymbol => {
                Some(VlcValue::String(first_symbol(folder.get_title())))
            }
            Roles::FolderThumbnail => Some(VlcValue::String(custom_cover_url(
                folder.get_id(),
                MLVIDEOFOLDERSMODEL_COVER_WIDTH,
                MLVIDEOFOLDERSMODEL_COVER_HEIGHT,
                MLVIDEOFOLDERSMODEL_NOART_PLACEHOLDER,
            ))),
            Roles::FolderDuration => Some(VlcValue::Int(folder.get_duration())),
            Roles::FolderCount | Roles::FolderNbVideos => {
                Some(VlcValue::Int(i64::from(folder.get_video_count())))
            }
        }
    }

    /// Maps a QML sort column name to its `vlc_ml_sorting_criteria_t` (`nameToCriteria`).
    pub fn name_to_criteria(&self, name: &[u8]) -> VlcMlSortingCriteria {
        match name {
            b"title" => VlcMlSortingCriteria::Alpha,
            b"duration" => VlcMlSortingCriteria::Duration,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Creates the medialibrary cache loader for video folders (`createMLLoader`).
    pub fn create_ml_loader(&self) -> MLVideoFoldersLoader {
        MLVideoFoldersLoader::new()
    }

    /// Processes a medialibrary notification (`onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MLEvent) -> MLModelEventAction {
        match event.event_type {
            VlcMlEventType::FolderAdded => {
                self.reset_count += 1;
                MLModelEventAction::ResetRequested
            }
            VlcMlEventType::FolderUpdated => {
                let item_id = MLItemId::new(event.entity_id, VlcMlParentType::Folder);
                self.updated_items.push(item_id);
                MLModelEventAction::UpdateItem(item_id)
            }
            VlcMlEventType::FolderDeleted => {
                let item_id = MLItemId::new(event.entity_id, VlcMlParentType::Folder);
                self.deleted_items.push(item_id);
                MLModelEventAction::DeleteItem(item_id)
            }
            VlcMlEventType::Other(_) => MLModelEventAction::ForwardToBaseModel,
        }
    }
}

/// Computes the uppercase initial grouping symbol matching VLC's `getFirstSymbol` helper.
pub fn first_symbol(text: &str) -> String {
    let trimmed = text.trim_start();
    match trimmed.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        Some(_) => "#".to_string(),
        None => String::new(),
    }
}

/// Builds the custom cover provider URI matching `MLCustomCover::url`.
pub fn custom_cover_url(
    item_id: MLItemId,
    width: u32,
    height: u32,
    placeholder: &str,
) -> String {
    let parent_tag = match item_id.item_type {
        VlcMlParentType::Unknown => "unknown",
        VlcMlParentType::Album => "album",
        VlcMlParentType::Artist => "artist",
        VlcMlParentType::Show => "show",
        VlcMlParentType::Genre => "genre",
        VlcMlParentType::Group => "group",
        VlcMlParentType::Folder => "folder",
        VlcMlParentType::Playlist => "playlist",
    };
    format!(
        "image://mlcustomcover/?id={}&type={parent_tag}&width={width}&height={height}&default={placeholder}",
        item_id.id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLib {
        folders: Vec<MLFolder>,
    }

    impl VlcMediaLibrary for MockMediaLib {
        fn count_folders_by_type(
            &self,
            _query_params: &VlcMlQueryParams,
            media_type: VlcMlMediaType,
        ) -> usize {
            if media_type == VlcMlMediaType::Video {
                self.folders.iter().filter(|f| f.video_count > 0).count()
            } else {
                0
            }
        }

        fn list_folders_by_type(
            &self,
            _query_params: &VlcMlQueryParams,
            media_type: VlcMlMediaType,
        ) -> Vec<MLFolder> {
            if media_type == VlcMlMediaType::Video {
                self.folders
                    .iter()
                    .filter(|f| f.video_count > 0)
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            }
        }

        fn get_folder(&self, folder_id: i64) -> Option<MLFolder> {
            self.folders.iter().find(|f| f.id.id == folder_id).cloned()
        }
    }

    #[test]
    fn roles_discriminants_and_names_match_upstream() {
        let model = MLVideoFoldersModel::new();
        let names = model.role_names();

        assert_eq!(Roles::FOLDER_ID, QT_USER_ROLE + 1);
        assert_eq!(Roles::FOLDER_NB_VIDEOS, QT_USER_ROLE + 7);
        assert_eq!(names.len(), 7);
        assert_eq!(names.get(&Roles::FOLDER_ID), Some(&"id"));
        assert_eq!(names.get(&Roles::FOLDER_TITLE), Some(&"title"));
        assert_eq!(
            names.get(&Roles::FOLDER_TITLE_FIRST_SYMBOL),
            Some(&"title_first_symbol")
        );
        assert_eq!(names.get(&Roles::FOLDER_THUMBNAIL), Some(&"thumbnail"));
        assert_eq!(names.get(&Roles::FOLDER_DURATION), Some(&"duration"));
        assert_eq!(names.get(&Roles::FOLDER_COUNT), Some(&"count"));
        assert_eq!(names.get(&Roles::FOLDER_NB_VIDEOS), Some(&"nb_videos"));
    }

    #[test]
    fn item_role_data_and_sorting_criteria() {
        let model = MLVideoFoldersModel::new();
        let mut folder = MLFolder::new(42, "documentaries", "file:///videos/documentaries");
        folder.duration = vlc_tick_from_sec(125);
        folder.video_count = 9;

        assert_eq!(
            model.item_role_data(Some(&folder), QT_DISPLAY_ROLE),
            Some(VlcValue::String("documentaries".to_string()))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), Roles::FOLDER_ID),
            Some(VlcValue::Int(42))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), Roles::FOLDER_TITLE_FIRST_SYMBOL),
            Some(VlcValue::String("D".to_string()))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), Roles::FOLDER_DURATION),
            Some(VlcValue::Int(125_000_000))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), Roles::FOLDER_COUNT),
            Some(VlcValue::Int(9))
        );
        assert_eq!(
            model.item_role_data(Some(&folder), Roles::FOLDER_NB_VIDEOS),
            Some(VlcValue::Int(9))
        );
        assert_eq!(model.item_role_data(None, Roles::FOLDER_ID), None);
        assert_eq!(model.item_role_data(Some(&folder), 9999), None);

        assert_eq!(model.name_to_criteria(b"title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria(b"duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria(b"unknown"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn ml_events_and_loader_operations() {
        let mut model = MLVideoFoldersModel::new();

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::FolderAdded, 1)),
            MLModelEventAction::ResetRequested
        );
        assert_eq!(model.reset_count, 1);

        let updated = MLItemId::new(7, VlcMlParentType::Folder);
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::FolderUpdated, 7)),
            MLModelEventAction::UpdateItem(updated)
        );
        assert_eq!(model.updated_items, vec![updated]);

        let deleted = MLItemId::new(8, VlcMlParentType::Folder);
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::FolderDeleted, 8)),
            MLModelEventAction::DeleteItem(deleted)
        );
        assert_eq!(model.deleted_items, vec![deleted]);

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(VlcMlEventType::Other(99), 0)),
            MLModelEventAction::ForwardToBaseModel
        );

        let mut f1 = MLFolder::new(10, "Clips", "file:///clips");
        f1.video_count = 3;
        let f2 = MLFolder::new(11, "AudioOnly", "file:///music");
        let ml = MockMediaLib {
            folders: vec![f1.clone(), f2],
        };

        let loader = model.create_ml_loader();
        let params = VlcMlQueryParams::default();
        assert_eq!(loader.count(&ml, &params), 1);
        assert_eq!(loader.load(&ml, &params), vec![f1.clone()]);
        assert_eq!(
            loader.load_item_by_id(&ml, MLItemId::new(10, VlcMlParentType::Folder)),
            Some(f1)
        );
        assert_eq!(
            loader.load_item_by_id(&ml, MLItemId::new(10, VlcMlParentType::Album)),
            None
        );
    }
}
