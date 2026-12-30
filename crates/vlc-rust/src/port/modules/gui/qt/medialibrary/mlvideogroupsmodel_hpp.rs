//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideogroupsmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlvideogroupsmodel.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GPL-2.0-or-later

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::UserRole` constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Total role offset exported by `MLMediaModel::Roles` (`MEDIA_ROLES_COUNT`).
pub const MEDIA_ROLES_COUNT: i32 = QT_USER_ROLE + 14;

/// Total role offset exported by `MLVideoModel::Roles` (`VIDEO_ROLES_COUNT`).
pub const VIDEO_ROLES_COUNT: i32 = MEDIA_ROLES_COUNT + 9;

/// Default cover width (`260 * 3`, 16:10 aspect ratio for high-DPI displays).
pub const MLVIDEOGROUPSMODEL_COVER_WIDTH: i32 = 260 * 3;

/// Default cover height (`162 * 3`, 16:10 aspect ratio for high-DPI displays).
pub const MLVIDEOGROUPSMODEL_COVER_HEIGHT: i32 = 162 * 3;

/// Fallback placeholder resource URL for missing video group covers.
pub const NOART_VIDEO_COVER_PLACEHOLDER: &str = ":/placeholder/noart_videoCover.svg";

/// Numeric role IDs inherited from `MLMediaModel::Roles` and `MLVideoModel::Roles`.
pub mod roles {
    use super::{MEDIA_ROLES_COUNT, QT_USER_ROLE, VIDEO_ROLES_COUNT};

    pub const MEDIA_ID: i32 = QT_USER_ROLE;
    pub const MEDIA_TITLE: i32 = QT_USER_ROLE + 1;
    pub const MEDIA_TITLE_FIRST_SYMBOL: i32 = QT_USER_ROLE + 2;
    pub const MEDIA_FILENAME: i32 = QT_USER_ROLE + 3;
    pub const MEDIA_SMALL_COVER: i32 = QT_USER_ROLE + 4;
    pub const MEDIA_DURATION: i32 = QT_USER_ROLE + 5;
    pub const MEDIA_MRL: i32 = QT_USER_ROLE + 6;
    pub const MEDIA_IS_VIDEO: i32 = QT_USER_ROLE + 7;
    pub const MEDIA_IS_FAVORITE: i32 = QT_USER_ROLE + 8;
    pub const MEDIA_IS_LOCAL: i32 = QT_USER_ROLE + 9;
    pub const MEDIA_PROGRESS: i32 = QT_USER_ROLE + 10;
    pub const MEDIA_PLAYCOUNT: i32 = QT_USER_ROLE + 11;
    pub const MEDIA_LAST_PLAYED_DATE: i32 = QT_USER_ROLE + 12;
    pub const MEDIA_IS_DELETABLE_FILE: i32 = QT_USER_ROLE + 13;

    pub const VIDEO_THUMBNAIL: i32 = MEDIA_ROLES_COUNT;
    pub const VIDEO_IS_NEW: i32 = MEDIA_ROLES_COUNT + 1;
    pub const VIDEO_RESOLUTION: i32 = MEDIA_ROLES_COUNT + 2;
    pub const VIDEO_CHANNEL: i32 = MEDIA_ROLES_COUNT + 3;
    pub const VIDEO_DISPLAY_MRL: i32 = MEDIA_ROLES_COUNT + 4;
    pub const VIDEO_FILE_SIZE: i32 = MEDIA_ROLES_COUNT + 5;
    pub const VIDEO_VIDEO_TRACK: i32 = MEDIA_ROLES_COUNT + 6;
    pub const VIDEO_AUDIO_TRACK: i32 = MEDIA_ROLES_COUNT + 7;
    pub const VIDEO_SUBTITLE_TRACK: i32 = MEDIA_ROLES_COUNT + 8;

    pub const GROUP_IS_VIDEO: i32 = VIDEO_ROLES_COUNT;
    pub const GROUP_TITLE_FIRST_SYMBOL: i32 = VIDEO_ROLES_COUNT + 1;
    pub const GROUP_DATE: i32 = VIDEO_ROLES_COUNT + 2;
    pub const GROUP_COUNT: i32 = VIDEO_ROLES_COUNT + 3;
    pub const GROUP_NB_VIDEOS: i32 = VIDEO_ROLES_COUNT + 4;
}

/// Group-specific roles defined by `MLVideoGroupsModel::Roles`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Role {
    GroupIsVideo = roles::GROUP_IS_VIDEO,
    GroupTitleFirstSymbol = roles::GROUP_TITLE_FIRST_SYMBOL,
    GroupDate = roles::GROUP_DATE,
    GroupCount = roles::GROUP_COUNT,
    GroupNbVideos = roles::GROUP_NB_VIDEOS,
}

impl Role {
    /// Returns the QML role name associated with this group role.
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::GroupIsVideo => "isVideo",
            Self::GroupTitleFirstSymbol => "group_title_first_symbol",
            Self::GroupDate => "date",
            Self::GroupCount => "count",
            Self::GroupNbVideos => "nb_videos",
        }
    }

    /// Converts a raw Qt role integer into a `Role` if it is a group role.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            roles::GROUP_IS_VIDEO => Some(Self::GroupIsVideo),
            roles::GROUP_TITLE_FIRST_SYMBOL => Some(Self::GroupTitleFirstSymbol),
            roles::GROUP_DATE => Some(Self::GroupDate),
            roles::GROUP_COUNT => Some(Self::GroupCount),
            roles::GROUP_NB_VIDEOS => Some(Self::GroupNbVideos),
            _ => None,
        }
    }
}

/// MediaLibrary parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Group,
}

/// Composite MediaLibrary item identifier (`MLItemId`).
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

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.parent_type {
            MlParentType::Unknown => write!(f, "media:{}", self.id),
            MlParentType::Group => write!(f, "group:{}", self.id),
        }
    }
}

/// MediaLibrary sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    PlayCount,
}

/// MediaLibrary query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub nb_results: u32,
    pub offset: u32,
    pub desc: bool,
    pub sort: SortingCriteria,
    pub search_pattern: Option<String>,
    pub favorite_only: bool,
}

/// MediaLibrary media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    SubType,
}

/// MediaLibrary video group item (`MLGroup` / `vlc_ml_group_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlGroup {
    pub id: MlItemId,
    pub title: String,
    pub duration: VlcTick,
    pub date: i64,
    pub count: u32,
    pub nb_total_media: u32,
}

impl MlGroup {
    pub fn new(id: i64, title: impl Into<String>, duration: VlcTick, date: i64, count: u32) -> Self {
        Self {
            id: MlItemId::new(id, MlParentType::Group),
            title: title.into(),
            duration,
            date,
            count,
            nb_total_media: count,
        }
    }

    pub const fn id(&self) -> MlItemId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    pub const fn date(&self) -> i64 {
        self.date
    }

    pub const fn count(&self) -> u32 {
        self.count
    }
}

/// MediaLibrary video item (`MLVideo` / `vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlVideo {
    pub id: MlItemId,
    pub title: String,
    pub file_name: String,
    pub small_cover: String,
    pub duration: VlcTick,
    pub mrl: String,
    pub display_mrl: String,
    pub is_favorite: bool,
    pub is_local: bool,
    pub is_new: bool,
    pub progress: f32,
    pub playcount: u32,
    pub last_played_date: i64,
    pub is_deletable_file: bool,
    pub resolution_name: String,
    pub channel: String,
    pub file_size: i64,
}

impl MlVideo {
    pub fn new(id: i64, title: impl Into<String>, mrl: impl Into<String>, duration: VlcTick) -> Self {
        let title_str = title.into();
        let mrl_str = mrl.into();
        Self {
            id: MlItemId::new(id, MlParentType::Unknown),
            title: title_str,
            file_name: String::new(),
            small_cover: String::new(),
            duration,
            display_mrl: mrl_str.clone(),
            mrl: mrl_str,
            is_favorite: false,
            is_local: true,
            is_new: true,
            progress: 0.0,
            playcount: 0,
            last_played_date: 0,
            is_deletable_file: false,
            resolution_name: String::new(),
            channel: String::new(),
            file_size: 0,
        }
    }

    pub const fn id(&self) -> MlItemId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Polymorphic item stored in `MLVideoGroupsModel` (`MLItem`).
#[derive(Debug, Clone, PartialEq)]
pub enum MlItem {
    Group(MlGroup),
    Video(MlVideo),
}

impl MlItem {
    pub const fn id(&self) -> MlItemId {
        match self {
            Self::Group(group) => group.id,
            Self::Video(video) => video.id,
        }
    }
}

/// MediaLibrary event delivered to `on_vlc_ml_event` (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    GroupAdded { entity_id: i64 },
    GroupUpdated { entity_id: i64 },
    GroupDeleted { entity_id: i64 },
    MediaAdded { entity_id: i64, media_type: MlMediaType },
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    Other { event_type: i32 },
}

/// Cache/model action resulting from handling a `MlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventAction {
    ResetRequested,
    UpdateItemInCache(MlItemId),
    DeleteItemInCache(MlItemId),
    ForwardToBase,
}

/// Abstract MediaLibrary C-API surface used by `MLVideoGroupsModel::Loader`.
pub trait MediaLibraryBackend {
    fn count_groups(&self, query_params: &MlQueryParams) -> VlcResult<usize>;
    fn list_groups(&self, query_params: &MlQueryParams) -> VlcResult<Vec<MlGroup>>;
    fn list_group_media(&self, query_params: &MlQueryParams, group_id: i64) -> VlcResult<Vec<MlVideo>>;
    fn get_media(&self, media_id: i64) -> VlcResult<Option<MlVideo>>;
    fn get_group(&self, group_id: i64) -> VlcResult<Option<MlGroup>>;
}

/// Loader operation interface (`MLListCacheLoader::MLOp`).
pub trait MlListCacheOp {
    fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> VlcResult<usize>;
    fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> VlcResult<Vec<MlItem>>;
    fn load_item_by_id(&self, ml: &dyn MediaLibraryBackend, item_id: MlItemId) -> VlcResult<Option<MlItem>>;
}

/// Cache loader container (`MLListCacheLoader`).
#[derive(Debug, Clone, Default)]
pub struct MlListCacheLoader<Op> {
    pub op: Op,
}

impl<Op> MlListCacheLoader<Op> {
    pub const fn new(op: Op) -> Self {
        Self { op }
    }
}

/// Loader implementation for `MLVideoGroupsModel` (`MLVideoGroupsModel::Loader`).
#[derive(Debug, Copy, Clone, Default)]
pub struct MlVideoGroupsModelLoader;

impl MlListCacheOp for MlVideoGroupsModelLoader {
    fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> VlcResult<usize> {
        ml.count_groups(query_params)
    }

    fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &MlQueryParams) -> VlcResult<Vec<MlItem>> {
        let groups = ml.list_groups(query_params)?;
        let mut result = Vec::with_capacity(groups.len());

        for group in groups {
            // When a group contains only a single media item, expose it directly as `MlVideo`.
            if group.nb_total_media == 1 {
                let single_query = MlQueryParams::default();
                let items = ml.list_group_media(&single_query, group.id.id)?;
                if items.len() == 1 {
                    if let Some(video) = items.into_iter().next() {
                        result.push(MlItem::Video(video));
                        continue;
                    }
                }
            }

            result.push(MlItem::Group(group));
        }

        Ok(result)
    }

    fn load_item_by_id(&self, ml: &dyn MediaLibraryBackend, item_id: MlItemId) -> VlcResult<Option<MlItem>> {
        match item_id.parent_type {
            MlParentType::Unknown => Ok(ml.get_media(item_id.id)?.map(MlItem::Video)),
            MlParentType::Group => Ok(ml.get_group(item_id.id)?.map(MlItem::Group)),
        }
    }
}

/// Pure-Rust representation of `MLVideoGroupsModel` (`MLVideoModel` subclass).
#[derive(Debug, Clone, Default)]
pub struct MlVideoGroupsModel;

impl MlVideoGroupsModel {
    /// Constructs a new `MlVideoGroupsModel`.
    pub const fn new() -> Self {
        Self
    }

    /// Returns the QML role name map (`MLVideoGroupsModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::from([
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
            (roles::VIDEO_THUMBNAIL, "thumbnail"),
            (roles::VIDEO_IS_NEW, "isNew"),
            (roles::VIDEO_RESOLUTION, "resolution_name"),
            (roles::VIDEO_CHANNEL, "channel"),
            (roles::VIDEO_DISPLAY_MRL, "display_mrl"),
            (roles::VIDEO_FILE_SIZE, "fileSize"),
            (roles::VIDEO_VIDEO_TRACK, "videoDesc"),
            (roles::VIDEO_AUDIO_TRACK, "audioDesc"),
            (roles::VIDEO_SUBTITLE_TRACK, "subtitleDesc"),
        ]);

        for role in [
            Role::GroupIsVideo,
            Role::GroupTitleFirstSymbol,
            Role::GroupDate,
            Role::GroupCount,
            Role::GroupNbVideos,
        ] {
            map.insert(role as i32, role.as_name());
        }

        map
    }

    /// Extracts role data for a group or ungrouped video (`MLVideoGroupsModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MlItem>, role: i32) -> VlcValue {
        let Some(item) = item else {
            return VlcValue::Void;
        };

        match item {
            MlItem::Group(group) => match role {
                QT_DISPLAY_ROLE | roles::MEDIA_TITLE => VlcValue::String(group.title.clone()),
                roles::MEDIA_ID => VlcValue::String(group.id.to_string()),
                roles::VIDEO_THUMBNAIL => VlcValue::String(custom_cover_url(
                    group.id,
                    MLVIDEOGROUPSMODEL_COVER_WIDTH,
                    MLVIDEOGROUPSMODEL_COVER_HEIGHT,
                    NOART_VIDEO_COVER_PLACEHOLDER,
                )),
                roles::MEDIA_DURATION => VlcValue::Int(group.duration),
                roles::GROUP_IS_VIDEO => VlcValue::Bool(false),
                roles::GROUP_TITLE_FIRST_SYMBOL => VlcValue::String(get_first_symbol(&group.title)),
                roles::GROUP_DATE => VlcValue::Int(group.date),
                roles::GROUP_COUNT | roles::GROUP_NB_VIDEOS => VlcValue::Int(i64::from(group.count)),
                _ => VlcValue::Void,
            },
            MlItem::Video(video) => match role {
                QT_DISPLAY_ROLE => VlcValue::String(video.title.clone()),
                roles::GROUP_TITLE_FIRST_SYMBOL => VlcValue::String(get_first_symbol(&video.title)),
                roles::GROUP_IS_VIDEO => VlcValue::Bool(true),
                roles::GROUP_DATE => VlcValue::Void,
                roles::GROUP_COUNT | roles::GROUP_NB_VIDEOS => VlcValue::Int(1),
                _ => video_item_role_data(video, role),
            },
        }
    }

    /// Maps a column/field name to a MediaLibrary sorting criterion (`nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> SortingCriteria {
        match name {
            "title" => SortingCriteria::Alpha,
            "duration" => SortingCriteria::Duration,
            "date" => SortingCriteria::InsertionDate,
            _ => SortingCriteria::Default,
        }
    }

    /// Creates the `MLListCacheLoader` backed by `MlVideoGroupsModelLoader` (`createMLLoader`).
    pub fn create_ml_loader(&self) -> MlListCacheLoader<MlVideoGroupsModelLoader> {
        MlListCacheLoader::new(MlVideoGroupsModelLoader)
    }

    /// Translates a MediaLibrary event into a cache/model action (`onVlcMlEvent`).
    pub fn on_vlc_ml_event(&self, event: &MlEvent) -> MlEventAction {
        match event {
            MlEvent::GroupAdded { .. } => MlEventAction::ResetRequested,
            MlEvent::MediaAdded {
                media_type: MlMediaType::Video,
                ..
            } => MlEventAction::ResetRequested,
            MlEvent::GroupUpdated { entity_id } => {
                MlEventAction::UpdateItemInCache(MlItemId::new(*entity_id, MlParentType::Group))
            }
            MlEvent::MediaUpdated { entity_id } => {
                MlEventAction::UpdateItemInCache(MlItemId::new(*entity_id, MlParentType::Unknown))
            }
            MlEvent::GroupDeleted { entity_id } => {
                MlEventAction::DeleteItemInCache(MlItemId::new(*entity_id, MlParentType::Group))
            }
            MlEvent::MediaDeleted { entity_id } => {
                MlEventAction::DeleteItemInCache(MlItemId::new(*entity_id, MlParentType::Unknown))
            }
            MlEvent::MediaAdded { .. } | MlEvent::Other { .. } => MlEventAction::ForwardToBase,
        }
    }
}

fn video_item_role_data(video: &MlVideo, role: i32) -> VlcValue {
    match role {
        roles::MEDIA_ID => VlcValue::String(video.id.to_string()),
        roles::MEDIA_TITLE => VlcValue::String(video.title.clone()),
        roles::MEDIA_TITLE_FIRST_SYMBOL => VlcValue::String(get_first_symbol(&video.title)),
        roles::MEDIA_FILENAME => VlcValue::String(video.file_name.clone()),
        roles::MEDIA_SMALL_COVER | roles::VIDEO_THUMBNAIL => {
            VlcValue::String(video.small_cover.clone())
        }
        roles::MEDIA_DURATION => VlcValue::Int(video.duration),
        roles::MEDIA_MRL => VlcValue::String(video.mrl.clone()),
        roles::MEDIA_IS_VIDEO => VlcValue::Bool(true),
        roles::MEDIA_IS_FAVORITE => VlcValue::Bool(video.is_favorite),
        roles::MEDIA_IS_LOCAL => VlcValue::Bool(video.is_local),
        roles::MEDIA_PROGRESS => VlcValue::Float(video.progress),
        roles::MEDIA_PLAYCOUNT => VlcValue::Int(i64::from(video.playcount)),
        roles::MEDIA_LAST_PLAYED_DATE => VlcValue::Int(video.last_played_date),
        roles::MEDIA_IS_DELETABLE_FILE => VlcValue::Bool(video.is_deletable_file),
        roles::VIDEO_IS_NEW => VlcValue::Bool(video.is_new),
        roles::VIDEO_RESOLUTION => VlcValue::String(video.resolution_name.clone()),
        roles::VIDEO_CHANNEL => VlcValue::String(video.channel.clone()),
        roles::VIDEO_DISPLAY_MRL => VlcValue::String(video.display_mrl.clone()),
        roles::VIDEO_FILE_SIZE => VlcValue::Int(video.file_size),
        _ => VlcValue::Void,
    }
}

/// Returns the section header symbol for an item title (`getFirstSymbol`).
pub fn get_first_symbol(title: &str) -> String {
    let Some(first) = title.trim_start().chars().next() else {
        return "#".to_string();
    };
    if first.is_alphabetic() {
        first.to_uppercase().collect()
    } else {
        "#".to_string()
    }
}

/// Builds the custom cover provider URL (`MLCustomCover::url`).
pub fn custom_cover_url(id: MlItemId, width: i32, height: i32, placeholder: &str) -> String {
    format!(
        "image://customcover/{id}?width={width}&height={height}&placeholder={placeholder}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLibrary {
        groups: Vec<MlGroup>,
        group_media: HashMap<i64, Vec<MlVideo>>,
        media: HashMap<i64, MlVideo>,
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn count_groups(&self, _query_params: &MlQueryParams) -> VlcResult<usize> {
            Ok(self.groups.len())
        }

        fn list_groups(&self, _query_params: &MlQueryParams) -> VlcResult<Vec<MlGroup>> {
            Ok(self.groups.clone())
        }

        fn list_group_media(
            &self,
            _query_params: &MlQueryParams,
            group_id: i64,
        ) -> VlcResult<Vec<MlVideo>> {
            Ok(self.group_media.get(&group_id).cloned().unwrap_or_default())
        }

        fn get_media(&self, media_id: i64) -> VlcResult<Option<MlVideo>> {
            Ok(self.media.get(&media_id).cloned())
        }

        fn get_group(&self, group_id: i64) -> VlcResult<Option<MlGroup>> {
            Ok(self.groups.iter().find(|g| g.id.id == group_id).cloned())
        }
    }

    #[test]
    fn roles_and_names_match_upstream_offsets() {
        assert_eq!(VIDEO_ROLES_COUNT, 279);
        assert_eq!(Role::GroupIsVideo as i32, 279);
        assert_eq!(Role::GroupTitleFirstSymbol as i32, 280);
        assert_eq!(Role::GroupDate as i32, 281);
        assert_eq!(Role::GroupCount as i32, 282);
        assert_eq!(Role::GroupNbVideos as i32, 283);

        let model = MlVideoGroupsModel::new();
        let names = model.role_names();
        assert_eq!(names.get(&(Role::GroupIsVideo as i32)), Some(&"isVideo"));
        assert_eq!(
            names.get(&(Role::GroupTitleFirstSymbol as i32)),
            Some(&"group_title_first_symbol")
        );
        assert_eq!(names.get(&(Role::GroupDate as i32)), Some(&"date"));
        assert_eq!(names.get(&(Role::GroupCount as i32)), Some(&"count"));
        assert_eq!(names.get(&(Role::GroupNbVideos as i32)), Some(&"nb_videos"));
    }

    #[test]
    fn name_to_criteria_maps_known_columns() {
        let model = MlVideoGroupsModel::new();
        assert_eq!(model.name_to_criteria("title"), SortingCriteria::Alpha);
        assert_eq!(model.name_to_criteria("duration"), SortingCriteria::Duration);
        assert_eq!(model.name_to_criteria("date"), SortingCriteria::InsertionDate);
        assert_eq!(model.name_to_criteria("unknown"), SortingCriteria::Default);
    }

    #[test]
    fn item_role_data_handles_groups_videos_and_none() {
        let model = MlVideoGroupsModel::new();
        assert_eq!(model.item_role_data(None, roles::GROUP_IS_VIDEO), VlcValue::Void);

        let group = MlItem::Group(MlGroup::new(7, "blender movies", vlc_tick_from_sec(120), 1_700_000_000, 3));
        assert_eq!(
            model.item_role_data(Some(&group), roles::GROUP_IS_VIDEO),
            VlcValue::Bool(false)
        );
        assert_eq!(
            model.item_role_data(Some(&group), roles::GROUP_TITLE_FIRST_SYMBOL),
            VlcValue::String("B".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&group), roles::GROUP_NB_VIDEOS),
            VlcValue::Int(3)
        );
        assert_eq!(
            model.item_role_data(Some(&group), roles::MEDIA_DURATION),
            VlcValue::Int(120 * CLOCK_FREQ)
        );

        let video = MlItem::Video(MlVideo::new(42, "sintel.mkv", "file:///sintel.mkv", vlc_tick_from_sec(888)));
        assert_eq!(
            model.item_role_data(Some(&video), roles::GROUP_IS_VIDEO),
            VlcValue::Bool(true)
        );
        assert_eq!(
            model.item_role_data(Some(&video), roles::GROUP_COUNT),
            VlcValue::Int(1)
        );
        assert_eq!(
            model.item_role_data(Some(&video), roles::GROUP_DATE),
            VlcValue::Void
        );
        assert_eq!(
            model.item_role_data(Some(&video), roles::GROUP_TITLE_FIRST_SYMBOL),
            VlcValue::String("S".to_string())
        );
    }

    #[test]
    fn loader_promotes_singleton_groups_and_events_dispatch_correctly() {
        let model = MlVideoGroupsModel::new();
        let loader = model.create_ml_loader();

        let singleton_group = MlGroup::new(1, "Solo", vlc_tick_from_sec(10), 100, 1);
        let multi_group = MlGroup::new(2, "Series", vlc_tick_from_sec(50), 200, 2);
        let solo_video = MlVideo::new(99, "Solo.mp4", "file:///Solo.mp4", vlc_tick_from_sec(10));

        let backend = MockMediaLibrary {
            groups: vec![singleton_group, multi_group],
            group_media: HashMap::from([(1, vec![solo_video.clone()])]),
            media: HashMap::from([(99, solo_video.clone())]),
        };

        let params = MlQueryParams::default();
        assert_eq!(loader.op.count(&backend, &params).unwrap(), 2);

        let loaded = loader.op.load(&backend, &params).unwrap();
        assert_eq!(loaded.len(), 2);
        assert!(matches!(loaded[0], MlItem::Video(ref v) if v.id.id == 99));
        assert!(matches!(loaded[1], MlItem::Group(ref g) if g.id.id == 2));

        let by_media = loader
            .op
            .load_item_by_id(&backend, MlItemId::new(99, MlParentType::Unknown))
            .unwrap();
        assert!(matches!(by_media, Some(MlItem::Video(ref v)) if v.id.id == 99));

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 99,
                media_type: MlMediaType::Video,
            }),
            MlEventAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 100,
                media_type: MlMediaType::Audio,
            }),
            MlEventAction::ForwardToBase
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GroupDeleted { entity_id: 2 }),
            MlEventAction::DeleteItemInCache(MlItemId::new(2, MlParentType::Group))
        );
    }
}
