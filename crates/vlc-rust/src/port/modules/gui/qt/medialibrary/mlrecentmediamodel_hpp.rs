//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlrecentmediamodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlrecentmediamodel.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides `MlRecentMediaModel`, extending `MLMediaModel` with the
//! `RECENT_MEDIA_URL` role, recent playback history clearing (`clearHistory`),
//! `VLC_ML_EVENT_HISTORY_CHANGED` handling (`onVlcMlEvent`), URL formatting
//! (`PreferLocalFile | RemovePassword`), and the `Loader` (`MLListCacheLoader::MLOp`)
//! abstraction in 100% safe, self-contained Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt display role (`Qt::DisplayRole == 0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Base Qt user role (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Sentinel role count inherited from `MLMediaModel::MEDIA_ROLES_COUNT`.
pub const MEDIA_ROLES_COUNT: i32 = QT_USER_ROLE + 14;

/// Base QML model roles inherited from `MLMediaModel::Roles`.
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
    MediaRolesCount = MEDIA_ROLES_COUNT,
}

impl MediaRole {
    /// All active base media roles (excluding `MediaRolesCount`).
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

    /// Returns the QML role name string for this base media role.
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

/// QML model roles added by `MLRecentMediaModel` (`MLRecentMediaModel::Roles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum RecentMediaRole {
    /// Formatted URL role (`RECENT_MEDIA_URL = MLMediaModel::MEDIA_ROLES_COUNT`).
    RecentMediaUrl = MEDIA_ROLES_COUNT,
}

impl RecentMediaRole {
    /// All roles introduced by `MLRecentMediaModel`.
    pub const ALL: [RecentMediaRole; 1] = [Self::RecentMediaUrl];

    /// Converts a raw integer role identifier to `RecentMediaRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::RecentMediaUrl as i32 => Some(Self::RecentMediaUrl),
            _ => None,
        }
    }

    /// Returns the QML role name string (`"url"`).
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::RecentMediaUrl => "url",
        }
    }
}

/// History scope in the VLC medialibrary (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlHistoryType {
    #[default]
    Global,
    Local,
    Network,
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

/// Query parameters passed to medialibrary history operations (`vlc_ml_query_params_t`).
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
    HistoryChanged,
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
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
    DelegateToBase,
}

/// Media item record representing an `MLVideo` or `MLAudio` item loaded from history.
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
    pub is_local_override: Option<bool>,
    pub is_deletable_file: bool,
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
            is_local_override: None,
            is_deletable_file: false,
            progress: 0.0,
            play_count: 0,
            last_played_date: String::new(),
        }
    }
}

impl MlMedia {
    /// Returns whether this item is non-audio (`media.i_type != VLC_ML_MEDIA_TYPE_AUDIO`).
    pub fn is_video(&self) -> bool {
        self.media_type != MlMediaType::Audio
    }

    /// Returns whether the media's MRL points to a local file.
    pub fn is_local(&self) -> bool {
        self.is_local_override
            .unwrap_or_else(|| self.mrl.starts_with("file://"))
    }

    /// Returns the URL formatted with `PreferLocalFile | RemovePassword`.
    pub fn formatted_recent_url(&self) -> String {
        format_recent_media_url(&self.mrl)
    }
}

/// Typed value returned by `MlRecentMediaModel::item_role_data` (mirrors `QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum MlRoleValue {
    Id(MlItemId),
    Text(String),
    Duration(VlcTick),
    Bool(bool),
    Float(f32),
    UInt(u32),
}

/// Trait abstracting medialibrary history queries and mutations
/// (`vlc_ml_count_history`, `vlc_ml_list_history`, `vlc_ml_get_media`, `vlc_ml_clear_history`).
pub trait MlRecentMediaBackend {
    fn count_history(&self, history_type: MlHistoryType, params: &MlQueryParams) -> usize;
    fn load_history(&self, history_type: MlHistoryType, params: &MlQueryParams) -> Vec<MlMedia>;
    fn load_media_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlMedia>>;
    fn clear_history(&mut self, history_type: MlHistoryType) -> VlcResult<()>;
}

/// Entry stored inside `InMemoryRecentMediaBackend`.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub history_type: MlHistoryType,
    pub media: MlMedia,
}

/// In-memory medialibrary history backend for deterministic pure-Rust operation and testing.
#[derive(Debug, Default, Clone)]
pub struct InMemoryRecentMediaBackend {
    pub entries: Vec<HistoryEntry>,
    pub catalog: Vec<MlMedia>,
}

impl InMemoryRecentMediaBackend {
    fn matches_history_type(entry_type: MlHistoryType, query_type: MlHistoryType) -> bool {
        query_type == MlHistoryType::Global || entry_type == query_type
    }

    fn filter_entries(&self, history_type: MlHistoryType, params: &MlQueryParams) -> Vec<MlMedia> {
        self.entries
            .iter()
            .filter(|e| Self::matches_history_type(e.history_type, history_type))
            .map(|e| &e.media)
            .filter(|m| !params.favorite_only || m.is_favorite)
            .filter(|m| {
                params.pattern.as_ref().is_none_or(|pat| {
                    let needle = pat.to_lowercase();
                    m.title.to_lowercase().contains(&needle)
                        || m.file_name.to_lowercase().contains(&needle)
                        || m.mrl.to_lowercase().contains(&needle)
                })
            })
            .cloned()
            .collect()
    }
}

impl MlRecentMediaBackend for InMemoryRecentMediaBackend {
    fn count_history(&self, history_type: MlHistoryType, params: &MlQueryParams) -> usize {
        self.filter_entries(history_type, params).len()
    }

    fn load_history(&self, history_type: MlHistoryType, params: &MlQueryParams) -> Vec<MlMedia> {
        let mut filtered = self.filter_entries(history_type, params);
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
            start
                .saturating_add(params.nb_results as usize)
                .min(filtered.len())
        };
        filtered[start..end].to_vec()
    }

    fn load_media_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlMedia>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(
                "recent media load_item_by_id requires MlParentType::Unknown".to_string(),
            ));
        }
        if let Some(found) = self.entries.iter().find(|e| e.media.id.id == item_id.id) {
            return Ok(Some(found.media.clone()));
        }
        Ok(self.catalog.iter().find(|m| m.id.id == item_id.id).cloned())
    }

    fn clear_history(&mut self, history_type: MlHistoryType) -> VlcResult<()> {
        if history_type == MlHistoryType::Global {
            self.entries.clear();
        } else {
            self.entries
                .retain(|entry| entry.history_type != history_type);
        }
        Ok(())
    }
}

/// Loader corresponding to `MLRecentMediaModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct MlRecentMediaLoader;

impl MlRecentMediaLoader {
    pub const fn new() -> Self {
        Self
    }

    /// Counts global recent history entries (`MLRecentMediaModel::Loader::count`).
    pub fn count<B: MlRecentMediaBackend>(
        &self,
        backend: &B,
        query_params: &MlQueryParams,
    ) -> usize {
        backend.count_history(MlHistoryType::Global, query_params)
    }

    /// Loads global recent history entries (`MLRecentMediaModel::Loader::load`).
    pub fn load<B: MlRecentMediaBackend>(
        &self,
        backend: &B,
        query_params: &MlQueryParams,
    ) -> Vec<MlMedia> {
        backend.load_history(MlHistoryType::Global, query_params)
    }

    /// Loads a single media item by ID (`MLRecentMediaModel::Loader::loadItemById`).
    pub fn load_item_by_id<B: MlRecentMediaBackend>(
        &self,
        backend: &B,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlMedia>> {
        backend.load_media_by_id(item_id)
    }
}

/// Pure-Rust representation of `MLRecentMediaModel`
/// (`modules/gui/qt/medialibrary/mlrecentmediamodel.hpp`).
#[derive(Debug, Clone)]
pub struct MlRecentMediaModel<B: MlRecentMediaBackend = InMemoryRecentMediaBackend> {
    pub items: Vec<MlMedia>,
    pub backend: B,
    pub reset_requested_count: usize,
}

impl<B: MlRecentMediaBackend + Default> Default for MlRecentMediaModel<B> {
    fn default() -> Self {
        Self::new(B::default())
    }
}

impl<B: MlRecentMediaBackend> MlRecentMediaModel<B> {
    /// Constructs a new `MlRecentMediaModel` (`MLRecentMediaModel::MLRecentMediaModel`).
    pub fn new(backend: B) -> Self {
        Self {
            items: Vec::new(),
            backend,
            reset_requested_count: 0,
        }
    }

    /// Clears global playback history on the backend (`MLRecentMediaModel::clearHistory`).
    pub fn clear_history(&mut self) -> VlcResult<()> {
        self.backend.clear_history(MlHistoryType::Global)?;
        self.items.clear();
        Ok(())
    }

    /// Refreshes the cached items list using the model's loader.
    pub fn reload(&mut self, query_params: &MlQueryParams) {
        let loader = self.create_ml_loader();
        self.items = loader.load(&self.backend, query_params);
    }

    /// Returns the QML role-ID-to-name map (`MLRecentMediaModel::roleNames`).
    ///
    /// Includes all base `MLMediaModel::roleNames()` entries plus `RECENT_MEDIA_URL -> "url"`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut names: HashMap<i32, &'static str> = MediaRole::ALL
            .iter()
            .filter_map(|&r| r.role_name().map(|name| (r as i32, name)))
            .collect();
        for role in RecentMediaRole::ALL {
            names.insert(role as i32, role.role_name());
        }
        names
    }

    /// Resolves role data for a media item (`MLRecentMediaModel::itemRoleData`).
    ///
    /// For `Qt::DisplayRole` (`0`) and `RECENT_MEDIA_URL`, returns the formatted URL
    /// (`PreferLocalFile | RemovePassword`). Otherwise delegates to `MLMediaModel::itemRoleData`.
    pub fn item_role_data(&self, media: &MlMedia, role: i32) -> Option<MlRoleValue> {
        if role == QT_DISPLAY_ROLE || role == RecentMediaRole::RecentMediaUrl as i32 {
            return Some(MlRoleValue::Text(format_recent_media_url(&media.mrl)));
        }

        let base_role = MediaRole::from_i32(role)?;
        match base_role {
            MediaRole::MediaId => Some(MlRoleValue::Id(media.id)),
            MediaRole::MediaTitle => Some(MlRoleValue::Text(media.title.clone())),
            MediaRole::MediaTitleFirstSymbol => {
                Some(MlRoleValue::Text(first_symbol(&media.title)))
            }
            MediaRole::MediaFilename => Some(MlRoleValue::Text(media.file_name.clone())),
            MediaRole::MediaSmallCover => Some(MlRoleValue::Text(media.small_cover.clone())),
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
            MediaRole::MediaIsDeletableFile => Some(MlRoleValue::Bool(media.is_deletable_file)),
            MediaRole::MediaRolesCount => None,
        }
    }

    /// Creates a cache loader for recent media items (`MLRecentMediaModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> MlRecentMediaLoader {
        MlRecentMediaLoader::new()
    }

    /// Handles medialibrary notifications (`MLRecentMediaModel::onVlcMlEvent`).
    ///
    /// Emits `ResetRequested` on `VLC_ML_EVENT_HISTORY_CHANGED`; otherwise delegates
    /// to `MLBaseModel::onVlcMlEvent`.
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlModelAction {
        match event.event_type {
            MlEventType::HistoryChanged => {
                self.reset_requested_count = self.reset_requested_count.saturating_add(1);
                MlModelAction::ResetRequested
            }
            _ => MlModelAction::DelegateToBase,
        }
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

/// Formats an MRL identically to `QUrl::fromEncoded(mrl).toString(QUrl::PreferLocalFile | QUrl::RemovePassword)`.
pub fn format_recent_media_url(mrl: &str) -> String {
    if let Some(rest) = mrl.strip_prefix("file://") {
        let local = if let Some(after_slash) = rest.strip_prefix('/') {
            let bytes = after_slash.as_bytes();
            if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                after_slash
            } else {
                rest
            }
        } else {
            rest
        };
        return percent_decode(local);
    }

    let Some((scheme, after_scheme)) = mrl.split_once("://") else {
        return percent_decode(mrl);
    };

    let auth_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let (authority, suffix) = after_scheme.split_at(auth_end);

    if let Some((userinfo, hostport)) = authority.rsplit_once('@') {
        let sanitized_userinfo = match userinfo.split_once(':') {
            Some((user, _password)) => user,
            None => userinfo,
        };
        if sanitized_userinfo.is_empty() {
            return format!("{scheme}://{hostport}{suffix}");
        }
        return format!("{scheme}://{sanitized_userinfo}@{hostport}{suffix}");
    }

    mrl.to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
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

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_role_constants_and_role_names_extend_media_model() {
        assert_eq!(MEDIA_ROLES_COUNT, QT_USER_ROLE + 14);
        assert_eq!(RecentMediaRole::RecentMediaUrl as i32, MEDIA_ROLES_COUNT);
        assert_eq!(
            RecentMediaRole::from_i32(MEDIA_ROLES_COUNT),
            Some(RecentMediaRole::RecentMediaUrl)
        );
        assert_eq!(RecentMediaRole::from_i32(MEDIA_ROLES_COUNT + 1), None);

        let model = MlRecentMediaModel::<InMemoryRecentMediaBackend>::default();
        let names = model.role_names();
        assert_eq!(names.len(), 15);
        assert_eq!(names.get(&(MediaRole::MediaId as i32)), Some(&"id"));
        assert_eq!(
            names.get(&(RecentMediaRole::RecentMediaUrl as i32)),
            Some(&"url")
        );
    }

    #[test]
    fn item_role_data_formats_display_and_recent_media_url() {
        let model = MlRecentMediaModel::<InMemoryRecentMediaBackend>::default();
        let local_media = MlMedia {
            id: MlItemId::new(10, MlParentType::Unknown),
            title: "My Clip".to_string(),
            mrl: "file:///home/vlc/My%20Clip.mkv".to_string(),
            media_type: MlMediaType::Video,
            duration: vlc_tick_from_sec(45),
            ..Default::default()
        };
        assert_eq!(
            model.item_role_data(&local_media, QT_DISPLAY_ROLE),
            Some(MlRoleValue::Text("/home/vlc/My Clip.mkv".to_string()))
        );
        assert_eq!(
            model.item_role_data(&local_media, RecentMediaRole::RecentMediaUrl as i32),
            Some(MlRoleValue::Text("/home/vlc/My Clip.mkv".to_string()))
        );
        assert_eq!(
            model.item_role_data(&local_media, MediaRole::MediaTitle as i32),
            Some(MlRoleValue::Text("My Clip".to_string()))
        );

        let net_media = MlMedia {
            mrl: "https://alice:hunter2@media.example.org:8443/live.ts?x=1".to_string(),
            ..Default::default()
        };
        assert_eq!(
            model.item_role_data(&net_media, RecentMediaRole::RecentMediaUrl as i32),
            Some(MlRoleValue::Text(
                "https://alice@media.example.org:8443/live.ts?x=1".to_string()
            ))
        );
    }

    #[test]
    fn history_changed_event_and_clear_history_work_as_upstream() {
        let mut model = MlRecentMediaModel::<InMemoryRecentMediaBackend>::default();
        model.backend.entries.push(HistoryEntry {
            history_type: MlHistoryType::Local,
            media: MlMedia {
                id: MlItemId::new(1, MlParentType::Unknown),
                title: "First".to_string(),
                ..Default::default()
            },
        });
        model.backend.entries.push(HistoryEntry {
            history_type: MlHistoryType::Network,
            media: MlMedia {
                id: MlItemId::new(2, MlParentType::Unknown),
                title: "Second".to_string(),
                media_type: MlMediaType::Audio,
                ..Default::default()
            },
        });

        model.reload(&MlQueryParams::default());
        assert_eq!(model.items.len(), 2);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent {
                event_type: MlEventType::HistoryChanged,
                entity_id: 0,
            }),
            MlModelAction::ResetRequested
        );
        assert_eq!(model.reset_requested_count, 1);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent {
                event_type: MlEventType::MediaUpdated,
                entity_id: 1,
            }),
            MlModelAction::DelegateToBase
        );

        model.clear_history().unwrap();
        assert!(model.items.is_empty());
        assert!(model.backend.entries.is_empty());
    }

    #[test]
    fn loader_counts_loads_and_validates_parent_type_on_item_lookup() {
        let mut model = MlRecentMediaModel::<InMemoryRecentMediaBackend>::default();
        model.backend.entries.push(HistoryEntry {
            history_type: MlHistoryType::Local,
            media: MlMedia {
                id: MlItemId::new(7, MlParentType::Unknown),
                title: "Zeta".to_string(),
                ..Default::default()
            },
        });
        model.backend.entries.push(HistoryEntry {
            history_type: MlHistoryType::Network,
            media: MlMedia {
                id: MlItemId::new(8, MlParentType::Unknown),
                title: "Alpha".to_string(),
                media_type: MlMediaType::Audio,
                ..Default::default()
            },
        });

        let loader = model.create_ml_loader();
        let params = MlQueryParams {
            sort: MlSortingCriteria::Alpha,
            ..Default::default()
        };
        assert_eq!(loader.count(&model.backend, &params), 2);
        let items = loader.load(&model.backend, &params);
        assert_eq!(items[0].title, "Alpha");
        assert_eq!(items[1].title, "Zeta");

        let found = loader
            .load_item_by_id(&model.backend, MlItemId::new(8, MlParentType::Unknown))
            .unwrap();
        assert_eq!(found.map(|m| m.is_video()), Some(false));

        let invalid = loader.load_item_by_id(&model.backend, MlItemId::new(8, MlParentType::Album));
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));
    }
}
