//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideogroupsmodel.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlvideogroupsmodel.cpp` (and companion declarations in
//!   `mlvideogroupsmodel.hpp`, `mlvideomodel.hpp`, `mlmediamodel.hpp`, `mlgroup.hpp`, `mlqmltypes.hpp`,
//!   and `include/vlc_media_library.h`).
//! - Upstream copyright: (C) 2021 VLC authors and VideoLAN (Benjamin Arnaud).
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing).

use std::collections::HashMap;

use crate::prelude::*;

/// Static cover width (16:10 ratio, multiplied by 3 to cover high-DPI settings).
pub const MLVIDEOGROUPSMODEL_COVER_WIDTH: i32 = 260 * 3;

/// Static cover height (16:10 ratio, multiplied by 3 to cover high-DPI settings).
pub const MLVIDEOGROUPSMODEL_COVER_HEIGHT: i32 = 162 * 3;

/// Default placeholder cover resource used for video groups.
pub const DEFAULT_GROUP_COVER: &str = ":/placeholder/noart_videoCover.svg";

/// Custom image provider identifier matching `MLCustomCover::providerId`.
pub const ML_CUSTOM_COVER_PROVIDER_ID: &str = "mlcustomcover";

/// Sentinel ID for an invalid `MlItemId` (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Qt `DisplayRole` constant.
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `UserRole` base constant.
pub const QT_USER_ROLE: i32 = 0x0100;

/// Role identifiers matching `MLMediaModel::Roles`, `MLVideoModel::Roles`, and
/// `MLVideoGroupsModel::Roles`.
pub mod roles {
    use super::QT_USER_ROLE;

    // MLMediaModel::Roles
    pub const MEDIA_ID: i32 = QT_USER_ROLE;
    pub const MEDIA_TITLE: i32 = MEDIA_ID + 1;
    pub const MEDIA_TITLE_FIRST_SYMBOL: i32 = MEDIA_ID + 2;
    pub const MEDIA_FILENAME: i32 = MEDIA_ID + 3;
    pub const MEDIA_SMALL_COVER: i32 = MEDIA_ID + 4;
    pub const MEDIA_DURATION: i32 = MEDIA_ID + 5;
    pub const MEDIA_MRL: i32 = MEDIA_ID + 6;
    pub const MEDIA_IS_VIDEO: i32 = MEDIA_ID + 7;
    pub const MEDIA_IS_FAVORITE: i32 = MEDIA_ID + 8;
    pub const MEDIA_IS_LOCAL: i32 = MEDIA_ID + 9;
    pub const MEDIA_PROGRESS: i32 = MEDIA_ID + 10;
    pub const MEDIA_PLAYCOUNT: i32 = MEDIA_ID + 11;
    pub const MEDIA_LAST_PLAYED_DATE: i32 = MEDIA_ID + 12;
    pub const MEDIA_IS_DELETABLE_FILE: i32 = MEDIA_ID + 13;
    pub const MEDIA_ROLES_COUNT: i32 = MEDIA_ID + 14;

    // MLVideoModel::Roles
    pub const VIDEO_THUMBNAIL: i32 = MEDIA_ROLES_COUNT;
    pub const VIDEO_IS_NEW: i32 = VIDEO_THUMBNAIL + 1;
    pub const VIDEO_RESOLUTION: i32 = VIDEO_THUMBNAIL + 2;
    pub const VIDEO_CHANNEL: i32 = VIDEO_THUMBNAIL + 3;
    pub const VIDEO_DISPLAY_MRL: i32 = VIDEO_THUMBNAIL + 4;
    pub const VIDEO_FILE_SIZE: i32 = VIDEO_THUMBNAIL + 5;
    pub const VIDEO_VIDEO_TRACK: i32 = VIDEO_THUMBNAIL + 6;
    pub const VIDEO_AUDIO_TRACK: i32 = VIDEO_THUMBNAIL + 7;
    pub const VIDEO_SUBTITLE_TRACK: i32 = VIDEO_THUMBNAIL + 8;
    pub const VIDEO_ROLES_COUNT: i32 = VIDEO_THUMBNAIL + 9;

    // MLVideoGroupsModel::Roles
    pub const GROUP_IS_VIDEO: i32 = VIDEO_ROLES_COUNT;
    pub const GROUP_TITLE_FIRST_SYMBOL: i32 = GROUP_IS_VIDEO + 1;
    pub const GROUP_DATE: i32 = GROUP_IS_VIDEO + 2;
    pub const GROUP_COUNT: i32 = GROUP_IS_VIDEO + 3;
    pub const GROUP_NB_VIDEOS: i32 = GROUP_IS_VIDEO + 4;
}

/// Parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media library sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    Rating,
    TrackNumberAlbumReleaseYear,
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

/// Generic medialibrary query parameters (`vlc_ml_query_params_t`).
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
    /// Mirrors `vlc_ml_query_params_create()`.
    pub fn create() -> Self {
        Self::default()
    }
}

/// Typed medialibrary item identifier (`MLItemId`).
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
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// Raw C-equivalent group descriptor (`vlc_ml_group_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: String,
    pub nb_total_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub nb_seen: u32,
    pub nb_present_seen: u32,
    /// Group duration in milliseconds.
    pub duration_ms: i64,
    /// Creation timestamp (seconds since Unix epoch).
    pub creation_date: i64,
    /// Last modification timestamp (seconds since Unix epoch).
    pub last_modification_date: i64,
}

/// Raw C-equivalent media descriptor (`vlc_ml_media_t`) for video items.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub filename: String,
    pub mrl: String,
    pub display_mrl: String,
    pub small_cover: String,
    pub thumbnail_status: VlcMlThumbnailStatus,
    /// Media duration in milliseconds.
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub is_favorite: bool,
    pub is_local: bool,
    pub is_deletable_file: bool,
    pub is_new: bool,
    pub resolution_name: String,
    pub channel: String,
    pub file_size: i64,
    pub video_desc: Vec<String>,
    pub audio_desc: Vec<String>,
    pub subtitle_desc: Vec<String>,
}

/// Model item representing a medialibrary video group (`MLGroup`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlGroup {
    id: MlItemId,
    title: String,
    duration: VlcTick,
    date_secs: i64,
    count: u32,
}

impl MlGroup {
    /// Constructs an `MlGroup` from a `VlcMlGroup` record.
    pub fn from_vlc_group(data: &VlcMlGroup) -> Self {
        Self {
            id: MlItemId::new(data.id, VlcMlParentType::Group),
            title: data.name.clone(),
            duration: vlc_tick_from_ms(data.duration_ms),
            date_secs: data.creation_date,
            count: data.nb_total_media,
        }
    }

    pub fn get_id(&self) -> MlItemId {
        self.id
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    pub fn get_duration_ms(&self) -> i64 {
        ms_from_vlc_tick(self.duration)
    }

    pub fn get_duration(&self) -> VlcTick {
        self.duration
    }

    pub fn get_date_secs(&self) -> i64 {
        self.date_secs
    }

    pub fn get_count(&self) -> u32 {
        self.count
    }
}

/// Model item representing an individual video (`MLVideo`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlVideo {
    id: MlItemId,
    title: String,
    filename: String,
    small_cover: String,
    duration: VlcTick,
    mrl: String,
    display_mrl: String,
    is_video: bool,
    is_favorite: bool,
    is_local: bool,
    progress: f64,
    playcount: u32,
    last_played_date: i64,
    is_deletable_file: bool,
    is_new: bool,
    resolution_name: String,
    channel: String,
    file_size: i64,
    video_desc: Vec<String>,
    audio_desc: Vec<String>,
    subtitle_desc: Vec<String>,
}

impl MlVideo {
    /// Constructs an `MlVideo` from a `VlcMlMedia` record.
    pub fn from_vlc_media(data: &VlcMlMedia) -> Self {
        Self {
            id: MlItemId::new(data.id, VlcMlParentType::Unknown),
            title: data.title.clone(),
            filename: data.filename.clone(),
            small_cover: data.small_cover.clone(),
            duration: vlc_tick_from_ms(data.duration_ms),
            mrl: data.mrl.clone(),
            display_mrl: data.display_mrl.clone(),
            is_video: matches!(data.media_type, VlcMlMediaType::Video),
            is_favorite: data.is_favorite,
            is_local: data.is_local,
            progress: data.progress,
            playcount: data.playcount,
            last_played_date: data.last_played_date,
            is_deletable_file: data.is_deletable_file,
            is_new: data.is_new,
            resolution_name: data.resolution_name.clone(),
            channel: data.channel.clone(),
            file_size: data.file_size,
            video_desc: data.video_desc.clone(),
            audio_desc: data.audio_desc.clone(),
            subtitle_desc: data.subtitle_desc.clone(),
        }
    }

    pub fn get_id(&self) -> MlItemId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn duration_ms(&self) -> i64 {
        ms_from_vlc_tick(self.duration)
    }

    /// Mirrors `MLVideoModel::itemRoleData` / `MLMediaModel::itemRoleData`.
    pub fn video_role_data(&self, role: i32) -> RoleValue {
        match role {
            roles::VIDEO_THUMBNAIL | roles::MEDIA_SMALL_COVER => {
                RoleValue::String(self.small_cover.clone())
            }
            roles::VIDEO_IS_NEW => RoleValue::Bool(self.is_new),
            roles::VIDEO_RESOLUTION => RoleValue::String(self.resolution_name.clone()),
            roles::VIDEO_CHANNEL => RoleValue::String(self.channel.clone()),
            roles::VIDEO_DISPLAY_MRL => RoleValue::String(self.display_mrl.clone()),
            roles::VIDEO_FILE_SIZE => RoleValue::Int(self.file_size),
            roles::VIDEO_VIDEO_TRACK => RoleValue::TrackList(self.video_desc.clone()),
            roles::VIDEO_AUDIO_TRACK => RoleValue::TrackList(self.audio_desc.clone()),
            roles::VIDEO_SUBTITLE_TRACK => RoleValue::TrackList(self.subtitle_desc.clone()),
            roles::MEDIA_ID => RoleValue::ItemId(self.id),
            roles::MEDIA_TITLE => RoleValue::String(self.title.clone()),
            roles::MEDIA_TITLE_FIRST_SYMBOL => RoleValue::String(get_first_symbol(&self.title)),
            roles::MEDIA_FILENAME => RoleValue::String(self.filename.clone()),
            roles::MEDIA_DURATION => RoleValue::DurationMs(self.duration_ms()),
            roles::MEDIA_MRL => RoleValue::String(self.mrl.clone()),
            roles::MEDIA_IS_VIDEO => RoleValue::Bool(self.is_video),
            roles::MEDIA_IS_FAVORITE => RoleValue::Bool(self.is_favorite),
            roles::MEDIA_IS_LOCAL => RoleValue::Bool(self.is_local),
            roles::MEDIA_PROGRESS => RoleValue::Float(self.progress),
            roles::MEDIA_PLAYCOUNT => RoleValue::UInt(self.playcount),
            roles::MEDIA_LAST_PLAYED_DATE => RoleValue::DateSecs(self.last_played_date),
            roles::MEDIA_IS_DELETABLE_FILE => RoleValue::Bool(self.is_deletable_file),
            _ => RoleValue::Null,
        }
    }
}

/// Polymorphic item stored in `MLVideoGroupsModel` (`MLItem`).
#[derive(Debug, Clone, PartialEq)]
pub enum MlListItem {
    Group(MlGroup),
    Video(MlVideo),
}

impl MlListItem {
    pub fn get_id(&self) -> MlItemId {
        match self {
            Self::Group(group) => group.get_id(),
            Self::Video(video) => video.get_id(),
        }
    }
}

/// Typed role value mirroring Qt `QVariant`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum RoleValue {
    #[default]
    Null,
    Bool(bool),
    Int(i64),
    UInt(u32),
    Float(f64),
    String(String),
    ItemId(MlItemId),
    DurationMs(i64),
    DateSecs(i64),
    TrackList(Vec<String>),
}

/// Medialibrary change notification event (`MLEvent` / `vlc_ml_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    GroupAdded { entity_id: i64 },
    MediaAdded { entity_id: i64, media_type: VlcMlMediaType },
    GroupUpdated { entity_id: i64 },
    MediaUpdated { entity_id: i64 },
    GroupDeleted { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    Other,
}

/// Resulting model cache action from handling an `MlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlModelAction {
    ResetRequested,
    UpdateItemInCache(MlItemId),
    DeleteItemInCache(MlItemId),
    DelegateToBaseModel,
}

/// Abstract read-only medialibrary backend used by `Loader`.
pub trait MediaLibraryBackend {
    fn count_groups(&self, query_params: &VlcMlQueryParams) -> usize;
    fn list_groups(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlGroup>>;
    fn list_group_media(
        &self,
        query_params: &VlcMlQueryParams,
        group_id: i64,
    ) -> Option<Vec<VlcMlMedia>>;
    fn get_media(&self, media_id: i64) -> Option<VlcMlMedia>;
    fn get_group(&self, group_id: i64) -> Option<VlcMlGroup>;
}

/// Returns the uppercased leading alphabetic character or `"#"` (`getFirstSymbol`).
pub fn get_first_symbol(input: &str) -> String {
    match input.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => "#".to_string(),
    }
}

/// Formats a `MLCustomCover::url(...)` image provider URI.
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
        "image://{provider}?id={id}&type={ptype}&width={width}&height={height}&countX={count_x}&countY={count_y}&blur={blur}&split={split}&default_cover={default_cover}",
        provider = ML_CUSTOM_COVER_PROVIDER_ID,
        id = parent_id.id,
        ptype = parent_id.parent_type as i32,
    )
}

/// Video groups list model (`MLVideoGroupsModel`), extending `MLVideoModel`.
#[derive(Debug, Default, Clone)]
pub struct MlVideoGroupsModel;

impl MlVideoGroupsModel {
    pub fn new() -> Self {
        Self
    }

    /// Returns the role ID -> role name mapping (`MLVideoGroupsModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, String> {
        let mut hash = Self::video_model_role_names();

        let group_roles = [
            (roles::GROUP_IS_VIDEO, "isVideo"),
            (roles::GROUP_TITLE_FIRST_SYMBOL, "group_title_first_symbol"),
            (roles::GROUP_DATE, "date"),
            (roles::GROUP_COUNT, "count"),
            (roles::GROUP_NB_VIDEOS, "nb_videos"),
        ];

        for (role, name) in group_roles {
            hash.insert(role, name.to_string());
        }

        hash
    }

    /// Returns role data for a group or flattened video item (`MLVideoGroupsModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MlListItem>, role: i32) -> RoleValue {
        let Some(item) = item else {
            return RoleValue::Null;
        };

        if item.get_id().parent_type == VlcMlParentType::Group {
            let MlListItem::Group(group) = item else {
                return RoleValue::Null;
            };

            match role {
                // NOTE: This is the condition for QWidget view(s).
                QT_DISPLAY_ROLE => RoleValue::String(group.get_title().to_string()),
                // NOTE: These are the conditions for QML view(s).
                roles::MEDIA_ID => RoleValue::ItemId(group.get_id()),
                roles::MEDIA_TITLE => RoleValue::String(group.get_title().to_string()),
                roles::VIDEO_THUMBNAIL => RoleValue::String(ml_custom_cover_url(
                    group.get_id(),
                    MLVIDEOGROUPSMODEL_COVER_WIDTH,
                    MLVIDEOGROUPSMODEL_COVER_HEIGHT,
                    DEFAULT_GROUP_COVER,
                    2,
                    2,
                    0,
                    false,
                )),
                roles::MEDIA_DURATION => RoleValue::DurationMs(group.get_duration_ms()),
                roles::GROUP_IS_VIDEO => RoleValue::Bool(false),
                roles::GROUP_TITLE_FIRST_SYMBOL => {
                    RoleValue::String(get_first_symbol(group.get_title()))
                }
                roles::GROUP_DATE => RoleValue::DateSecs(group.get_date_secs()),
                roles::GROUP_COUNT | roles::GROUP_NB_VIDEOS => {
                    RoleValue::UInt(group.get_count())
                }
                _ => RoleValue::Null,
            }
        } else {
            let MlListItem::Video(video) = item else {
                return RoleValue::Null;
            };

            match role {
                QT_DISPLAY_ROLE => RoleValue::String(video.title().to_string()),
                roles::GROUP_TITLE_FIRST_SYMBOL => {
                    // Videos and groups are shown mixed; force this item into a group.
                    RoleValue::String(get_first_symbol(video.title()))
                }
                roles::GROUP_IS_VIDEO => RoleValue::Bool(true),
                roles::GROUP_DATE => RoleValue::Null,
                roles::GROUP_COUNT | roles::GROUP_NB_VIDEOS => RoleValue::Int(1),
                // NOTE: Media specific.
                _ => video.video_role_data(role),
            }
        }
    }

    /// Maps a QML sort role name to `vlc_ml_sorting_criteria_t` (`MLVideoGroupsModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "title" => VlcMlSortingCriteria::Alpha,
            "duration" => VlcMlSortingCriteria::Duration,
            "date" => VlcMlSortingCriteria::InsertionDate,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Creates the cache loader (`MLVideoGroupsModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> Loader {
        Loader
    }

    /// Processes a medialibrary event and returns the resulting cache/signal action
    /// (`MLVideoGroupsModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&self, event: &MlEvent) -> MlModelAction {
        match *event {
            MlEvent::GroupAdded { .. } => MlModelAction::ResetRequested,
            MlEvent::MediaAdded { media_type, .. } => {
                if media_type == VlcMlMediaType::Video {
                    MlModelAction::ResetRequested
                } else {
                    MlModelAction::DelegateToBaseModel
                }
            }
            MlEvent::GroupUpdated { entity_id } => {
                MlModelAction::UpdateItemInCache(MlItemId::new(entity_id, VlcMlParentType::Group))
            }
            MlEvent::MediaUpdated { entity_id } => {
                MlModelAction::UpdateItemInCache(MlItemId::new(entity_id, VlcMlParentType::Unknown))
            }
            MlEvent::GroupDeleted { entity_id } => {
                MlModelAction::DeleteItemInCache(MlItemId::new(entity_id, VlcMlParentType::Group))
            }
            MlEvent::MediaDeleted { entity_id } => {
                MlModelAction::DeleteItemInCache(MlItemId::new(entity_id, VlcMlParentType::Unknown))
            }
            MlEvent::Other => MlModelAction::DelegateToBaseModel,
        }
    }

    fn video_model_role_names() -> HashMap<i32, String> {
        let pairs = [
            // MLMediaModel::roleNames
            (roles::MEDIA_ID, "id"),
            (roles::MEDIA_TITLE, "title"),
            (roles::MEDIA_TITLE_FIRST_SYMBOL, "title_first_symbol"),
            (roles::MEDIA_FILENAME, "fileName"),
            (roles::MEDIA_SMALL_COVER, "small_cover"),
            (roles::MEDIA_DURATION, "duration"),
            (roles::MEDIA_MRL, "mrl"),
            (roles::MEDIA_IS_VIDEO, "isVideo"),
            (roles::MEDIA_IS_FAVORITE, "isFavorite"),
            (roles::MEDIA_IS_LOCAL, "isLocal"),
            (roles::MEDIA_PROGRESS, "progress"),
            (roles::MEDIA_PLAYCOUNT, "playcount"),
            (roles::MEDIA_LAST_PLAYED_DATE, "last_played_date"),
            (roles::MEDIA_IS_DELETABLE_FILE, "isDeletableFile"),
            // MLVideoModel::roleNames
            (roles::VIDEO_THUMBNAIL, "thumbnail"),
            (roles::VIDEO_IS_NEW, "isNew"),
            (roles::VIDEO_RESOLUTION, "resolution_name"),
            (roles::VIDEO_CHANNEL, "channel"),
            (roles::VIDEO_DISPLAY_MRL, "display_mrl"),
            (roles::VIDEO_FILE_SIZE, "fileSize"),
            (roles::VIDEO_VIDEO_TRACK, "videoDesc"),
            (roles::VIDEO_AUDIO_TRACK, "audioDesc"),
            (roles::VIDEO_SUBTITLE_TRACK, "subtitleDesc"),
        ];

        pairs
            .into_iter()
            .map(|(role, name)| (role, name.to_string()))
            .collect()
    }
}

/// Cache loader implementation (`MLVideoGroupsModel::Loader`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Loader;

impl Loader {
    /// Returns the total number of groups matching `query_params`.
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        ml.count_groups(query_params)
    }

    /// Loads video groups, flattening singleton groups (`nb_total_media == 1`) directly into
    /// `MlListItem::Video` items when the single member is returned.
    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MlListItem> {
        let Some(groups) = ml.list_groups(query_params) else {
            return Vec::new();
        };

        let mut result = Vec::with_capacity(groups.len());

        for group in &groups {
            // NOTE: When it's a group of one we convert it to a MLVideo.
            if group.nb_total_media == 1 {
                let query = VlcMlQueryParams::create();
                if let Some(items) = ml.list_group_media(&query, group.id) {
                    if items.len() == 1 {
                        result.push(MlListItem::Video(MlVideo::from_vlc_media(&items[0])));
                        continue;
                    }
                }
            }

            result.push(MlListItem::Group(MlGroup::from_vlc_group(group)));
        }

        result
    }

    /// Loads a single item (`MLVideo` or `MLGroup`) by its `MlItemId`.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlListItem>> {
        match item_id.parent_type {
            VlcMlParentType::Unknown => Ok(ml
                .get_media(item_id.id)
                .map(|media| MlListItem::Video(MlVideo::from_vlc_media(&media)))),
            VlcMlParentType::Group => Ok(ml
                .get_group(item_id.id)
                .map(|group| MlListItem::Group(MlGroup::from_vlc_group(&group)))),
            other => Err(VlcError::InvalidArg(format!(
                "unsupported MLVideoGroupsModel parent type: {other:?}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockMediaLibrary {
        groups: Vec<VlcMlGroup>,
        group_media: HashMap<i64, Vec<VlcMlMedia>>,
        media_by_id: HashMap<i64, VlcMlMedia>,
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn count_groups(&self, _query_params: &VlcMlQueryParams) -> usize {
            self.groups.len()
        }

        fn list_groups(&self, _query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlGroup>> {
            Some(self.groups.clone())
        }

        fn list_group_media(
            &self,
            _query_params: &VlcMlQueryParams,
            group_id: i64,
        ) -> Option<Vec<VlcMlMedia>> {
            self.group_media.get(&group_id).cloned()
        }

        fn get_media(&self, media_id: i64) -> Option<VlcMlMedia> {
            self.media_by_id.get(&media_id).cloned()
        }

        fn get_group(&self, group_id: i64) -> Option<VlcMlGroup> {
            self.groups.iter().find(|g| g.id == group_id).cloned()
        }
    }

    #[test]
    fn constants_and_role_names_match_upstream() {
        assert_eq!(MLVIDEOGROUPSMODEL_COVER_WIDTH, 780);
        assert_eq!(MLVIDEOGROUPSMODEL_COVER_HEIGHT, 486);

        let model = MlVideoGroupsModel::new();
        let role_names = model.role_names();

        assert_eq!(role_names.get(&roles::GROUP_IS_VIDEO).map(String::as_str), Some("isVideo"));
        assert_eq!(
            role_names.get(&roles::GROUP_TITLE_FIRST_SYMBOL).map(String::as_str),
            Some("group_title_first_symbol")
        );
        assert_eq!(role_names.get(&roles::GROUP_DATE).map(String::as_str), Some("date"));
        assert_eq!(role_names.get(&roles::GROUP_COUNT).map(String::as_str), Some("count"));
        assert_eq!(role_names.get(&roles::GROUP_NB_VIDEOS).map(String::as_str), Some("nb_videos"));
        assert_eq!(role_names.get(&roles::VIDEO_THUMBNAIL).map(String::as_str), Some("thumbnail"));
        assert_eq!(role_names.get(&roles::MEDIA_TITLE).map(String::as_str), Some("title"));
    }

    #[test]
    fn item_role_data_handles_none_group_and_video() {
        let model = MlVideoGroupsModel::new();
        assert_eq!(model.item_role_data(None, roles::MEDIA_TITLE), RoleValue::Null);

        let group_item = MlListItem::Group(MlGroup::from_vlc_group(&VlcMlGroup {
            id: 42,
            name: "alpha Group".to_string(),
            nb_total_media: 3,
            duration_ms: 90_000,
            creation_date: 1_700_000_000,
            ..VlcMlGroup::default()
        }));

        assert_eq!(
            model.item_role_data(Some(&group_item), QT_DISPLAY_ROLE),
            RoleValue::String("alpha Group".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::GROUP_IS_VIDEO),
            RoleValue::Bool(false)
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::GROUP_TITLE_FIRST_SYMBOL),
            RoleValue::String("A".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::GROUP_DATE),
            RoleValue::DateSecs(1_700_000_000)
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::GROUP_COUNT),
            RoleValue::UInt(3)
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::GROUP_NB_VIDEOS),
            RoleValue::UInt(3)
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::MEDIA_DURATION),
            RoleValue::DurationMs(90_000)
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::VIDEO_THUMBNAIL),
            RoleValue::String(
                "image://mlcustomcover?id=42&type=5&width=780&height=486&countX=2&countY=2&blur=0&split=0&default_cover=:/placeholder/noart_videoCover.svg".to_string()
            )
        );
        assert_eq!(
            model.item_role_data(Some(&group_item), roles::VIDEO_IS_NEW),
            RoleValue::Null
        );

        let video_item = MlListItem::Video(MlVideo::from_vlc_media(&VlcMlMedia {
            id: 7,
            media_type: VlcMlMediaType::Video,
            title: "99 Bottles".to_string(),
            is_new: true,
            duration_ms: 12_500,
            ..VlcMlMedia::default()
        }));

        assert_eq!(
            model.item_role_data(Some(&video_item), QT_DISPLAY_ROLE),
            RoleValue::String("99 Bottles".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&video_item), roles::GROUP_IS_VIDEO),
            RoleValue::Bool(true)
        );
        assert_eq!(
            model.item_role_data(Some(&video_item), roles::GROUP_TITLE_FIRST_SYMBOL),
            RoleValue::String("#".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&video_item), roles::GROUP_DATE),
            RoleValue::Null
        );
        assert_eq!(
            model.item_role_data(Some(&video_item), roles::GROUP_COUNT),
            RoleValue::Int(1)
        );
        assert_eq!(
            model.item_role_data(Some(&video_item), roles::VIDEO_IS_NEW),
            RoleValue::Bool(true)
        );
    }

    #[test]
    fn sorting_criteria_and_ml_events_match_upstream() {
        let model = MlVideoGroupsModel::new();

        assert_eq!(model.name_to_criteria("title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(model.name_to_criteria("duration"), VlcMlSortingCriteria::Duration);
        assert_eq!(model.name_to_criteria("date"), VlcMlSortingCriteria::InsertionDate);
        assert_eq!(model.name_to_criteria("unknown"), VlcMlSortingCriteria::Default);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GroupAdded { entity_id: 1 }),
            MlModelAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 2,
                media_type: VlcMlMediaType::Video,
            }),
            MlModelAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 3,
                media_type: VlcMlMediaType::Audio,
            }),
            MlModelAction::DelegateToBaseModel
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GroupUpdated { entity_id: 10 }),
            MlModelAction::UpdateItemInCache(MlItemId::new(10, VlcMlParentType::Group))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 11 }),
            MlModelAction::UpdateItemInCache(MlItemId::new(11, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GroupDeleted { entity_id: 12 }),
            MlModelAction::DeleteItemInCache(MlItemId::new(12, VlcMlParentType::Group))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 13 }),
            MlModelAction::DeleteItemInCache(MlItemId::new(13, VlcMlParentType::Unknown))
        );
    }

    #[test]
    fn loader_flattens_single_media_groups_and_loads_by_id() {
        let mut backend = MockMediaLibrary::default();
        let single_media = VlcMlMedia {
            id: 101,
            media_type: VlcMlMediaType::Video,
            title: "Solo Clip".to_string(),
            duration_ms: 4_200,
            ..VlcMlMedia::default()
        };
        let multi_group = VlcMlGroup {
            id: 2,
            name: "Series".to_string(),
            nb_total_media: 3,
            ..VlcMlGroup::default()
        };
        let solo_group = VlcMlGroup {
            id: 1,
            name: "Solo Group".to_string(),
            nb_total_media: 1,
            ..VlcMlGroup::default()
        };

        backend.groups = vec![solo_group, multi_group];
        backend.group_media.insert(1, vec![single_media.clone()]);
        backend.media_by_id.insert(101, single_media);

        let model = MlVideoGroupsModel::new();
        let loader = model.create_ml_loader();
        let params = VlcMlQueryParams::create();

        assert_eq!(loader.count(&backend, &params), 2);

        let loaded = loader.load(&backend, &params);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].get_id(), MlItemId::new(101, VlcMlParentType::Unknown));
        assert_eq!(loaded[1].get_id(), MlItemId::new(2, VlcMlParentType::Group));

        let fetched_video = loader
            .load_item_by_id(&backend, MlItemId::new(101, VlcMlParentType::Unknown))
            .expect("valid unknown parent type");
        assert!(matches!(fetched_video, Some(MlListItem::Video(_))));

        let fetched_group = loader
            .load_item_by_id(&backend, MlItemId::new(2, VlcMlParentType::Group))
            .expect("valid group parent type");
        assert!(matches!(fetched_group, Some(MlListItem::Group(_))));

        let missing = loader
            .load_item_by_id(&backend, MlItemId::new(999, VlcMlParentType::Group))
            .expect("missing group returns Ok(None)");
        assert!(missing.is_none());

        let bad_parent = loader.load_item_by_id(&backend, MlItemId::new(1, VlcMlParentType::Album));
        assert!(matches!(bad_parent, Err(VlcError::InvalidArg(_))));
    }
}
