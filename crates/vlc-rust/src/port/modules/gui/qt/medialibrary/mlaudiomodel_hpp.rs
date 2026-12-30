//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlaudiomodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlaudiomodel.hpp` (paired with `mlaudiomodel.cpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Defines the Qt/QML audio track list model contract (`MLAudioModel`),
//! extending `MLMediaModel` with audio-specific item roles (`MLAudioModel::Roles`),
//! sorting criteria mapping, media-library event handling, and the
//! `MLAudioModel::Loader` cache-loader operation interface.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Base numeric offset for custom Qt item data roles (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Sentinel count marking the end of `MLMediaModel::Roles` (`MEDIA_ROLES_COUNT`).
pub const MEDIA_ROLES_COUNT: i32 = QT_USER_ROLE + 14;

/// Base media roles inherited from `MLMediaModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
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
}

impl MediaRole {
    /// All base media roles in upstream declaration order.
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

    /// Converts a raw integer role identifier to a [`MediaRole`].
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

    /// Returns the QML role name string corresponding to `MLMediaModel::roleNames()`.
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

/// Audio-specific data roles exposed by `MLAudioModel` (`MLAudioModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum AudioRole {
    /// Legacy alias for `MediaRole::MediaSmallCover`.
    AudioCover = MEDIA_ROLES_COUNT,
    AudioTrackNumber = MEDIA_ROLES_COUNT + 1,
    AudioDiscNumber = MEDIA_ROLES_COUNT + 2,
    AudioArtist = MEDIA_ROLES_COUNT + 3,
    AudioArtistFirstSymbol = MEDIA_ROLES_COUNT + 4,
    AudioAlbum = MEDIA_ROLES_COUNT + 5,
    AudioAlbumFirstSymbol = MEDIA_ROLES_COUNT + 6,
    AudioAlbumId = MEDIA_ROLES_COUNT + 7,
    AudioAlbumIdSerialized = MEDIA_ROLES_COUNT + 8,
}

impl AudioRole {
    /// All audio roles in upstream declaration order.
    pub const ALL: [Self; 9] = [
        Self::AudioCover,
        Self::AudioTrackNumber,
        Self::AudioDiscNumber,
        Self::AudioArtist,
        Self::AudioArtistFirstSymbol,
        Self::AudioAlbum,
        Self::AudioAlbumFirstSymbol,
        Self::AudioAlbumId,
        Self::AudioAlbumIdSerialized,
    ];

    /// Converts a raw integer role identifier to an [`AudioRole`].
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::AudioCover as i32 => Some(Self::AudioCover),
            x if x == Self::AudioTrackNumber as i32 => Some(Self::AudioTrackNumber),
            x if x == Self::AudioDiscNumber as i32 => Some(Self::AudioDiscNumber),
            x if x == Self::AudioArtist as i32 => Some(Self::AudioArtist),
            x if x == Self::AudioArtistFirstSymbol as i32 => Some(Self::AudioArtistFirstSymbol),
            x if x == Self::AudioAlbum as i32 => Some(Self::AudioAlbum),
            x if x == Self::AudioAlbumFirstSymbol as i32 => Some(Self::AudioAlbumFirstSymbol),
            x if x == Self::AudioAlbumId as i32 => Some(Self::AudioAlbumId),
            x if x == Self::AudioAlbumIdSerialized as i32 => Some(Self::AudioAlbumIdSerialized),
            _ => None,
        }
    }

    /// Returns the QML role name string corresponding to `MLAudioModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::AudioCover => "cover",
            Self::AudioTrackNumber => "track_number",
            Self::AudioDiscNumber => "disc_number",
            Self::AudioArtist => "main_artist",
            Self::AudioArtistFirstSymbol => "main_artist_first_symbol",
            Self::AudioAlbum => "album_title",
            Self::AudioAlbumFirstSymbol => "album_title_first_symbol",
            Self::AudioAlbumId => "album_id",
            Self::AudioAlbumIdSerialized => "album_id_serialized",
        }
    }
}

/// Media-library parent entity category (`vlc_ml_parent_type`).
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

impl MlParentType {
    /// Returns the canonical string tag used when serializing an [`MlItemId`].
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Genre => "genre",
            Self::Playlist => "playlist",
            Self::Folder => "folder",
            Self::Group => "group",
        }
    }
}

/// Strongly typed media-library item identifier (`MLItemId`).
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
        self.id > 0
    }

    /// Formats the identifier for QML serialization (`MLItemId::toString()`).
    pub fn to_serialized_string(self) -> String {
        format!("{}:{}", self.parent_type.as_str(), self.id)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.parent_type.as_str(), self.id)
    }
}

/// Media-library sorting criteria (`vlc_ml_sorting_criteria_t`).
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
}

/// Media subtype classification (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Query parameters passed to media-library list/count calls (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub offset: u32,
    pub limit: u32,
}

/// Audio track item snapshot (`MLAudio` / `MLMedia` projection).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlAudioItem {
    pub id: MlItemId,
    pub title: String,
    pub filename: String,
    pub small_cover: String,
    /// Track duration in VLC ticks (microseconds).
    pub duration: VlcTick,
    pub mrl: String,
    pub is_favorite: bool,
    pub is_local: bool,
    pub progress: f32,
    pub playcount: u32,
    pub last_played_date: i64,
    pub is_deletable_file: bool,
    pub track_number: u32,
    pub disc_number: u32,
    pub artist: String,
    pub album_title: String,
    pub album_id: MlItemId,
}

impl MlAudioItem {
    /// Extracts the uppercase leading grouping symbol (matching VLC's `getFirstSymbol`).
    pub fn first_symbol(text: &str) -> String {
        let trimmed = text.trim_start();
        match trimmed.chars().next() {
            Some(ch) if ch.is_ascii_alphabetic() => ch.to_ascii_uppercase().to_string(),
            Some(ch) if ch.is_alphabetic() => ch.to_uppercase().to_string(),
            Some(_) => "#".to_string(),
            None => String::new(),
        }
    }
}

/// Media-library event payload (`MLEvent` / `vlc_ml_event_t` subset handled by `MLAudioModel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEvent {
    MediaAdded {
        entity_id: i64,
        subtype: MlMediaSubtype,
    },
    MediaUpdated {
        entity_id: i64,
    },
    MediaDeleted {
        entity_id: i64,
    },
    AlbumUpdated {
        entity_id: i64,
    },
    AlbumDeleted {
        entity_id: i64,
    },
    GenreDeleted {
        entity_id: i64,
    },
    Other,
}

/// Action requested/performed in response to an [`MlEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventOutcome {
    ResetRequested,
    UpdateInCache(MlItemId),
    DeleteFromCache(MlItemId),
    Ignored,
    DelegateToBase,
}

/// Read-only media-library backend interface used by [`MlAudioLoader`].
pub trait MlAudioDataSource {
    fn count_audio_media(&self, query: &MlQueryParams) -> VlcResult<usize>;
    fn count_media_of(
        &self,
        query: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> VlcResult<usize>;
    fn list_audio_media(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAudioItem>>;
    fn list_media_of(
        &self,
        query: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> VlcResult<Vec<MlAudioItem>>;
    fn get_media(&self, media_id: i64) -> VlcResult<Option<MlAudioItem>>;
}

/// Cache-loader operations contract (`MLListCacheLoader::MLOp`).
pub trait MlAudioLoaderOp {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize>;
    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAudioItem>>;
    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlAudioItem>>;
}

/// Concrete audio track cache-loader operation (`MLAudioModel::Loader`).
#[derive(Debug, Clone)]
pub struct MlAudioLoader<S> {
    pub parent: MlItemId,
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
    source: S,
}

impl<S> MlAudioLoader<S> {
    pub fn new(
        parent: MlItemId,
        search_pattern: Option<String>,
        sort: MlSortingCriteria,
        sort_desc: bool,
        favorite_only: bool,
        source: S,
    ) -> Self {
        Self {
            parent,
            search_pattern,
            sort,
            sort_desc,
            favorite_only,
            source,
        }
    }

    /// Builds [`MlQueryParams`] for a paginated slice (`MLOp::getQueryParams`).
    pub fn query_params(&self, offset: u32, limit: u32) -> MlQueryParams {
        MlQueryParams {
            search_pattern: self.search_pattern.clone(),
            sort: self.sort,
            desc: self.sort_desc,
            favorite_only: self.favorite_only,
            offset,
            limit,
        }
    }

    pub fn source(&self) -> &S {
        &self.source
    }
}

impl<S: MlAudioDataSource> MlAudioLoaderOp for MlAudioLoader<S> {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize> {
        if self.parent.id <= 0 {
            self.source.count_audio_media(query)
        } else {
            self.source
                .count_media_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAudioItem>> {
        if self.parent.id <= 0 {
            self.source.list_audio_media(query)
        } else {
            self.source
                .list_media_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlAudioItem>> {
        if item_id.parent_type != MlParentType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "expected MlParentType::Unknown, got {:?}",
                item_id.parent_type
            )));
        }
        self.source.get_media(item_id.id)
    }
}

/// Pure-Rust representation of `MLAudioModel` (`modules/gui/qt/medialibrary/mlaudiomodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct MlAudioModel {
    pub parent: MlItemId,
    pub favorite_only: bool,
    pub sorting_criteria: MlSortingCriteria,
    pub sort_desc: bool,
    pub search_pattern: Option<String>,
    pub needs_reset: bool,
    cache: Vec<MlAudioItem>,
}

impl MlAudioModel {
    /// Creates an empty [`MlAudioModel`] with default sorting and no parent filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an [`MlAudioModel`] scoped to a parent entity (e.g., Album, Artist, or Genre).
    pub fn with_parent(parent: MlItemId) -> Self {
        Self {
            parent,
            ..Self::default()
        }
    }

    /// Returns the role-id to role-name mapping (`MLAudioModel::roleNames()`),
    /// merging `MLMediaModel` base roles with `MLAudioModel` audio roles.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::with_capacity(MediaRole::ALL.len() + AudioRole::ALL.len());
        for &role in &MediaRole::ALL {
            map.insert(role as i32, role.role_name());
        }
        for &role in &AudioRole::ALL {
            map.insert(role as i32, role.role_name());
        }
        map
    }

    /// Maps a QML sort column name to a media-library sorting criterion
    /// (`MLAudioModel::nameToCriteria()`).
    pub fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
        match name {
            "id" => MlSortingCriteria::Default,
            "title" => MlSortingCriteria::Alpha,
            "album_title" => MlSortingCriteria::Album,
            "track_number" => MlSortingCriteria::TrackNumber,
            "release_year" => MlSortingCriteria::ReleaseDate,
            "main_artist" => MlSortingCriteria::Artist,
            "duration" => MlSortingCriteria::Duration,
            "insertion" => MlSortingCriteria::InsertionDate,
            _ => MlSortingCriteria::Default,
        }
    }

    /// Extracts role data for an [`MlAudioItem`] (`MLAudioModel::itemRoleData()`),
    /// delegating base media roles to the `MLMediaModel` projection.
    pub fn item_role_data(&self, item: &MlAudioItem, role: i32) -> Option<VlcValue> {
        if let Some(audio_role) = AudioRole::from_i32(role) {
            return match audio_role {
                AudioRole::AudioCover => {
                    self.item_role_data(item, MediaRole::MediaSmallCover as i32)
                }
                AudioRole::AudioTrackNumber => Some(VlcValue::Int(i64::from(item.track_number))),
                AudioRole::AudioDiscNumber => Some(VlcValue::Int(i64::from(item.disc_number))),
                AudioRole::AudioArtist => Some(VlcValue::String(item.artist.clone())),
                AudioRole::AudioArtistFirstSymbol => {
                    Some(VlcValue::String(MlAudioItem::first_symbol(&item.artist)))
                }
                AudioRole::AudioAlbum => Some(VlcValue::String(item.album_title.clone())),
                AudioRole::AudioAlbumFirstSymbol => Some(VlcValue::String(
                    MlAudioItem::first_symbol(&item.album_title),
                )),
                AudioRole::AudioAlbumId => Some(VlcValue::Int(item.album_id.id)),
                AudioRole::AudioAlbumIdSerialized => {
                    Some(VlcValue::String(item.album_id.to_serialized_string()))
                }
            };
        }

        match MediaRole::from_i32(role)? {
            MediaRole::MediaId => Some(VlcValue::Int(item.id.id)),
            MediaRole::MediaTitle => Some(VlcValue::String(item.title.clone())),
            MediaRole::MediaTitleFirstSymbol => {
                Some(VlcValue::String(MlAudioItem::first_symbol(&item.title)))
            }
            MediaRole::MediaFilename => Some(VlcValue::String(item.filename.clone())),
            MediaRole::MediaSmallCover => Some(VlcValue::String(item.small_cover.clone())),
            MediaRole::MediaDuration => Some(VlcValue::Int(item.duration)),
            MediaRole::MediaMrl => Some(VlcValue::String(item.mrl.clone())),
            MediaRole::MediaIsVideo => Some(VlcValue::Bool(false)),
            MediaRole::MediaIsFavorite => Some(VlcValue::Bool(item.is_favorite)),
            MediaRole::MediaIsLocal => Some(VlcValue::Bool(item.is_local)),
            MediaRole::MediaProgress => Some(VlcValue::Float(item.progress)),
            MediaRole::MediaPlaycount => Some(VlcValue::Int(i64::from(item.playcount))),
            MediaRole::MediaLastPlayedDate => Some(VlcValue::Int(item.last_played_date)),
            MediaRole::MediaIsDeletableFile => Some(VlcValue::Bool(item.is_deletable_file)),
        }
    }

    /// Handles a media-library event (`MLAudioModel::onVlcMlEvent()`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventOutcome {
        match *event {
            MlEvent::MediaAdded { subtype, .. } => {
                if subtype == MlMediaSubtype::AlbumTrack {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::Ignored
                }
            }
            MlEvent::MediaUpdated { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                MlEventOutcome::UpdateInCache(item_id)
            }
            MlEvent::MediaDeleted { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                self.cache.retain(|item| item.id.id != entity_id);
                MlEventOutcome::DeleteFromCache(item_id)
            }
            MlEvent::AlbumUpdated { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::Ignored
                }
            }
            MlEvent::AlbumDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::Ignored
                }
            }
            MlEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Genre
                    && self.parent.id == entity_id
                {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::Ignored
                }
            }
            MlEvent::Other => MlEventOutcome::DelegateToBase,
        }
    }

    /// Creates a cache loader bound to this model's current filter/sort state
    /// (`MLAudioModel::createMLLoader()`).
    pub fn create_ml_loader<S>(&self, source: S) -> MlAudioLoader<S> {
        MlAudioLoader::new(
            self.parent,
            self.search_pattern.clone(),
            self.sorting_criteria,
            self.sort_desc,
            self.favorite_only,
            source,
        )
    }

    /// Replaces the cached audio items and clears `needs_reset`.
    pub fn set_cache(&mut self, items: Vec<MlAudioItem>) {
        self.cache = items;
        self.needs_reset = false;
    }

    /// Returns cached audio items.
    pub fn items(&self) -> &[MlAudioItem] {
        &self.cache
    }

    /// Returns a cached item by row index.
    pub fn get(&self, index: usize) -> Option<&MlAudioItem> {
        self.cache.get(index)
    }

    /// Returns the number of currently cached audio items.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Returns `true` if no audio items are cached.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioSource {
        tracks: Vec<MlAudioItem>,
    }

    impl MlAudioDataSource for MockAudioSource {
        fn count_audio_media(&self, _query: &MlQueryParams) -> VlcResult<usize> {
            Ok(self.tracks.len())
        }

        fn count_media_of(
            &self,
            _query: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> VlcResult<usize> {
            Ok(self
                .tracks
                .iter()
                .filter(|t| t.album_id.parent_type == parent_type && t.album_id.id == parent_id)
                .count())
        }

        fn list_audio_media(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAudioItem>> {
            let start = usize::min(query.offset as usize, self.tracks.len());
            let end = if query.limit == 0 {
                self.tracks.len()
            } else {
                usize::min(start.saturating_add(query.limit as usize), self.tracks.len())
            };
            Ok(self.tracks[start..end].to_vec())
        }

        fn list_media_of(
            &self,
            _query: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> VlcResult<Vec<MlAudioItem>> {
            Ok(self
                .tracks
                .iter()
                .filter(|t| t.album_id.parent_type == parent_type && t.album_id.id == parent_id)
                .cloned()
                .collect())
        }

        fn get_media(&self, media_id: i64) -> VlcResult<Option<MlAudioItem>> {
            Ok(self.tracks.iter().find(|t| t.id.id == media_id).cloned())
        }
    }

    fn sample_track(id: i64, title: &str, artist: &str, album_id: i64) -> MlAudioItem {
        MlAudioItem {
            id: MlItemId::new(id, MlParentType::Unknown),
            title: title.to_string(),
            filename: format!("{title}.flac"),
            small_cover: "file:///thumb.jpg".to_string(),
            duration: vlc_tick_from_sec(215),
            mrl: format!("file:///music/{id}.flac"),
            is_favorite: true,
            is_local: true,
            progress: 0.5,
            playcount: 3,
            last_played_date: 1_700_000_000,
            is_deletable_file: true,
            track_number: 4,
            disc_number: 1,
            artist: artist.to_string(),
            album_title: "blue train".to_string(),
            album_id: MlItemId::new(album_id, MlParentType::Album),
        }
    }

    #[test]
    fn roles_and_criteria_mapping() {
        assert_eq!(AudioRole::AudioCover as i32, MEDIA_ROLES_COUNT);
        assert_eq!(
            AudioRole::AudioAlbumIdSerialized as i32,
            MEDIA_ROLES_COUNT + 8
        );

        let model = MlAudioModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), MediaRole::ALL.len() + AudioRole::ALL.len());
        assert_eq!(names.get(&(AudioRole::AudioCover as i32)), Some(&"cover"));
        assert_eq!(
            names.get(&(AudioRole::AudioTrackNumber as i32)),
            Some(&"track_number")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioArtist as i32)),
            Some(&"main_artist")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioAlbumIdSerialized as i32)),
            Some(&"album_id_serialized")
        );

        assert_eq!(model.name_to_criteria("id"), MlSortingCriteria::Default);
        assert_eq!(model.name_to_criteria("title"), MlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("album_title"),
            MlSortingCriteria::Album
        );
        assert_eq!(
            model.name_to_criteria("track_number"),
            MlSortingCriteria::TrackNumber
        );
        assert_eq!(
            model.name_to_criteria("release_year"),
            MlSortingCriteria::ReleaseDate
        );
        assert_eq!(
            model.name_to_criteria("main_artist"),
            MlSortingCriteria::Artist
        );
        assert_eq!(
            model.name_to_criteria("duration"),
            MlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("insertion"),
            MlSortingCriteria::InsertionDate
        );
        assert_eq!(
            model.name_to_criteria("other"),
            MlSortingCriteria::Default
        );
    }

    #[test]
    fn item_role_data_covers_audio_and_base_media_roles() {
        let model = MlAudioModel::new();
        let track = sample_track(11, "moment's notice", "john coltrane", 77);

        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioCover as i32),
            Some(VlcValue::String("file:///thumb.jpg".to_string()))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioTrackNumber as i32),
            Some(VlcValue::Int(4))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioDiscNumber as i32),
            Some(VlcValue::Int(1))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioArtistFirstSymbol as i32),
            Some(VlcValue::String("J".to_string()))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioAlbumFirstSymbol as i32),
            Some(VlcValue::String("B".to_string()))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioAlbumId as i32),
            Some(VlcValue::Int(77))
        );
        assert_eq!(
            model.item_role_data(&track, AudioRole::AudioAlbumIdSerialized as i32),
            Some(VlcValue::String("album:77".to_string()))
        );
        assert_eq!(
            model.item_role_data(&track, MediaRole::MediaDuration as i32),
            Some(VlcValue::Int(vlc_tick_from_sec(215)))
        );
        assert_eq!(
            model.item_role_data(&track, MediaRole::MediaIsVideo as i32),
            Some(VlcValue::Bool(false))
        );
        assert_eq!(model.item_role_data(&track, -1), None);
    }

    #[test]
    fn event_handling_filters_subtypes_and_parents() {
        let mut model = MlAudioModel::with_parent(MlItemId::new(77, MlParentType::Album));
        model.set_cache(vec![
            sample_track(1, "Track 1", "Artist", 77),
            sample_track(2, "Track 2", "Artist", 77),
        ]);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 3,
                subtype: MlMediaSubtype::Movie
            }),
            MlEventOutcome::Ignored
        );
        assert!(!model.needs_reset);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 4,
                subtype: MlMediaSubtype::AlbumTrack
            }),
            MlEventOutcome::ResetRequested
        );
        assert!(model.needs_reset);
        model.needs_reset = false;

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 2 }),
            MlEventOutcome::UpdateInCache(MlItemId::new(2, MlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 1 }),
            MlEventOutcome::DeleteFromCache(MlItemId::new(1, MlParentType::Unknown))
        );
        assert_eq!(model.len(), 1);
        assert_eq!(model.get(0).map(|t| t.id.id), Some(2));

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumUpdated { entity_id: 99 }),
            MlEventOutcome::Ignored
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumDeleted { entity_id: 77 }),
            MlEventOutcome::ResetRequested
        );
        assert!(model.needs_reset);
    }

    #[test]
    fn loader_dispatches_root_and_parent_queries() {
        let source = MockAudioSource {
            tracks: vec![
                sample_track(10, "A", "Artist", 5),
                sample_track(20, "B", "Artist", 6),
                sample_track(30, "C", "Artist", 5),
            ],
        };

        let root_model = MlAudioModel::new();
        let root_loader = root_model.create_ml_loader(MockAudioSource {
            tracks: source.tracks.clone(),
        });
        let qp = root_loader.query_params(0, 10);
        assert_eq!(root_loader.count(&qp).unwrap(), 3);
        assert_eq!(root_loader.load(&qp).unwrap().len(), 3);
        assert_eq!(
            root_loader
                .load_item_by_id(MlItemId::new(20, MlParentType::Unknown))
                .unwrap()
                .map(|t| t.title),
            Some("B".to_string())
        );
        assert!(
            root_loader
                .load_item_by_id(MlItemId::new(20, MlParentType::Album))
                .is_err()
        );

        let scoped_model = MlAudioModel::with_parent(MlItemId::new(5, MlParentType::Album));
        let scoped_loader = scoped_model.create_ml_loader(source);
        assert_eq!(scoped_loader.count(&qp).unwrap(), 2);
        assert_eq!(scoped_loader.load(&qp).unwrap().len(), 2);
    }
}
