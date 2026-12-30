//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlaudiomodel.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlaudiomodel.cpp` (with companion declarations
//!   from `mlaudiomodel.hpp`, `mlmediamodel.hpp`, `mlmediamodel.cpp`, `mlaudio.hpp`,
//!   `mlaudio.cpp`, `mlqmltypes.hpp`, `mlhelper.cpp`, `mlevent.hpp`, and
//!   `include/vlc_media_library.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Base numeric offset matching `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Invalid `MLItemId` sentinel (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Number of thumbnail slots (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Sorting criteria for media library queries (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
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

impl VlcMlParentType {
    /// Upstream prefix used by `MLItemId::toString()`.
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        }
    }
}

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Thumbnail slot indices (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

/// Thumbnail availability status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Thumbnail metadata (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Minimal album summary record (`vlc_ml_album_t`) needed when hydrating `MlAudio`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbumInfo {
    pub id: i64,
    pub title: String,
}

/// Minimal artist summary record (`vlc_ml_artist_t`) needed when hydrating `MlAudio`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtistInfo {
    pub id: i64,
    pub name: String,
}

/// Media record returned by the media library (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub year: i32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f64,
    pub last_played_date: String,
    pub title: String,
    pub file_name: String,
    pub mrl: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_local: bool,
    pub is_deletable_file: bool,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: u32,
    pub disc_nb: u32,
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
            year: 0,
            duration_ms: 0,
            play_count: 0,
            progress: 0.0,
            last_played_date: String::new(),
            title: String::new(),
            file_name: String::new(),
            mrl: String::new(),
            thumbnails: [VlcMlThumbnail::default(), VlcMlThumbnail::default()],
            is_favorite: false,
            is_local: false,
            is_deletable_file: false,
            artist_id: INVALID_ML_ITEM_ID,
            album_id: INVALID_ML_ITEM_ID,
            genre_id: INVALID_ML_ITEM_ID,
            track_nb: 0,
            disc_nb: 0,
        }
    }
}

/// Generic query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl Default for VlcMlQueryParams {
    fn default() -> Self {
        Self {
            pattern: None,
            nb_results: 0,
            offset: 0,
            sort: VlcMlSortingCriteria::Default,
            desc: false,
            favorite_only: false,
            public_only: false,
        }
    }
}

/// Typed item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Port of `MLItemId::toString()`.
    pub fn to_serialized_string(self) -> String {
        format!("{} - {}", self.parent_type.as_label(), self.id)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_label(), self.id)
    }
}

/// Media library events relevant to `MlAudioModel` (`MLEvent` / `vlc_ml_event_type`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    MediaAdded {
        entity_id: i64,
        media_type: VlcMlMediaType,
        subtype: VlcMlMediaSubtype,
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
    Other {
        event_type: i32,
    },
}

/// Model item roles combining `MLMediaModel::Roles` and `MLAudioModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AudioRole {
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
    // `MLMediaModel::MEDIA_ROLES_COUNT == QT_USER_ROLE + 14`
    AudioCover = QT_USER_ROLE + 14,
    AudioTrackNumber = QT_USER_ROLE + 15,
    AudioDiscNumber = QT_USER_ROLE + 16,
    AudioArtist = QT_USER_ROLE + 17,
    AudioArtistFirstSymbol = QT_USER_ROLE + 18,
    AudioAlbum = QT_USER_ROLE + 19,
    AudioAlbumFirstSymbol = QT_USER_ROLE + 20,
    AudioAlbumId = QT_USER_ROLE + 21,
    AudioAlbumIdSerialized = QT_USER_ROLE + 22,
}

impl AudioRole {
    /// Convert a raw Qt-style integer role into `AudioRole`.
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

    /// Return the QML role name string for this role.
    pub const fn as_name(self) -> &'static str {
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

    /// All role variants registered by `MLAudioModel::roleNames()`.
    pub const ALL: [Self; 23] = [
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
}

/// Duration wrapper matching `VLCDuration::fromMS(i_duration)` with tick conversion.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct AudioDuration {
    pub ticks: VlcTick,
    pub valid: bool,
}

impl AudioDuration {
    /// Construct from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        if ms < 0 {
            Self {
                ticks: VLC_TICK_INVALID,
                valid: false,
            }
        } else {
            Self {
                ticks: vlc_tick_from_ms(ms),
                valid: true,
            }
        }
    }

    pub const fn as_milliseconds(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }
}

/// Audio media item view model (`MLAudio`, subclass of `MLMedia`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlAudio {
    pub item_id: MlItemId,
    pub title: String,
    pub file_name: String,
    pub small_cover: String,
    pub duration_ms: i64,
    pub mrl: String,
    pub media_type: VlcMlMediaType,
    pub is_favorite: bool,
    pub is_local: bool,
    pub progress: f64,
    pub play_count: u32,
    pub last_played_date: String,
    pub is_deletable_file: bool,
    pub track_number: u32,
    pub disc_number: u32,
    pub artist: String,
    pub album_title: String,
    pub album_id: i64,
}

impl MlAudio {
    /// Construct an `MlAudio` from a raw media record and resolved album/artist metadata,
    /// mirroring `MLAudio::MLAudio(vlc_medialibrary_t*, const vlc_ml_media_t*)`.
    pub fn from_vlc_ml_media(
        media: &VlcMlMedia,
        album: Option<&VlcMlAlbumInfo>,
        artist: Option<&VlcMlArtistInfo>,
    ) -> Self {
        let small_thumb = &media.thumbnails[VlcMlThumbnailSize::Small as usize];
        let small_cover = if small_thumb.status == VlcMlThumbnailStatus::Available {
            small_thumb.mrl.clone()
        } else {
            String::new()
        };

        let (album_id, album_title) = match album {
            Some(a) => (a.id, a.title.clone()),
            None => (INVALID_ML_ITEM_ID, String::new()),
        };

        let artist_name = match artist {
            Some(ar) => ar.name.clone(),
            None => String::new(),
        };

        Self {
            item_id: MlItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone(),
            file_name: media.file_name.clone(),
            small_cover,
            duration_ms: media.duration_ms,
            mrl: media.mrl.clone(),
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            is_local: media.is_local,
            progress: media.progress,
            play_count: media.play_count,
            last_played_date: media.last_played_date.clone(),
            is_deletable_file: media.is_deletable_file,
            track_number: media.track_nb,
            disc_number: media.disc_nb,
            artist: artist_name,
            album_title,
            album_id,
        }
    }

    pub const fn id(&self) -> MlItemId {
        self.item_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn small_cover(&self) -> &str {
        &self.small_cover
    }

    pub const fn duration(&self) -> AudioDuration {
        AudioDuration::from_ms(self.duration_ms)
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub const fn is_video(&self) -> bool {
        !matches!(self.media_type, VlcMlMediaType::Audio)
    }

    pub const fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    pub const fn is_local(&self) -> bool {
        self.is_local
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

    /// Port of `MLAudio::getTrackNumber()`.
    pub const fn track_number(&self) -> u32 {
        self.track_number
    }

    /// Port of `MLAudio::getDiscNumber()`.
    pub const fn disc_number(&self) -> u32 {
        self.disc_number
    }

    /// Port of `MLAudio::getArtist()`.
    pub fn artist(&self) -> &str {
        &self.artist
    }

    /// Port of `MLAudio::getAlbumTitle()`.
    pub fn album_title(&self) -> &str {
        &self.album_title
    }

    /// Port of `MLAudio::getAlbumId()`.
    pub const fn album_id(&self) -> MlItemId {
        MlItemId::new(self.album_id, VlcMlParentType::Album)
    }
}

/// Value returned by `MlAudioModel::item_role_data` (`QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum AudioRoleValue {
    Id(MlItemId),
    Text(String),
    UInt(u32),
    Bool(bool),
    Float(f64),
    Duration(AudioDuration),
    Empty,
}

impl AudioRoleValue {
    /// Project into `crate::prelude::VlcValue` when a generic VLC value is needed.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Id(item_id) => VlcValue::Int(item_id.id),
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::UInt(v) => VlcValue::Int(i64::from(*v)),
            Self::Bool(b) => VlcValue::Bool(*b),
            Self::Float(v) => VlcValue::Float(*v as f32),
            Self::Duration(d) => VlcValue::Int(d.ticks),
            Self::Empty => VlcValue::Void,
        }
    }
}

/// Side-effect/cache action emitted when processing media-library events.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ModelCacheAction {
    None,
    ResetRequested,
    DeleteItemInCache(MlItemId),
    UpdateItemInCache(MlItemId),
    ForwardToBaseModel,
}

/// Trait representing the media library backend queries used by `MlAudioLoader`.
pub trait MediaLibraryAudioBackend {
    fn count_audio_media(&self, query: &VlcMlQueryParams) -> VlcResult<usize>;
    fn count_media_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> VlcResult<usize>;
    fn list_audio_media(&self, query: &VlcMlQueryParams) -> VlcResult<Vec<VlcMlMedia>>;
    fn list_media_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> VlcResult<Vec<VlcMlMedia>>;
    fn get_media(&self, media_id: i64) -> VlcResult<Option<VlcMlMedia>>;
    fn get_album(&self, album_id: i64) -> VlcResult<Option<VlcMlAlbumInfo>>;
    fn get_artist(&self, artist_id: i64) -> VlcResult<Option<VlcMlArtistInfo>>;
}

/// Helper matching `getFirstSymbol` in `mlhelper.cpp`.
pub fn get_first_symbol(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => String::from("#"),
    }
}

/// Loader corresponding to `MLAudioModel::Loader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlAudioLoader {
    pub parent: MlItemId,
}

impl MlAudioLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    fn hydrate_audio<B: MediaLibraryAudioBackend>(
        ml: &B,
        media: &VlcMlMedia,
    ) -> VlcResult<MlAudio> {
        let album = if media.album_id != 0 {
            ml.get_album(media.album_id)?
        } else {
            None
        };
        let artist = if media.artist_id != 0 {
            ml.get_artist(media.artist_id)?
        } else {
            None
        };
        Ok(MlAudio::from_vlc_ml_media(
            media,
            album.as_ref(),
            artist.as_ref(),
        ))
    }

    /// Port of `MLAudioModel::Loader::count`.
    pub fn count<B: MediaLibraryAudioBackend>(
        &self,
        ml: &B,
        query: &VlcMlQueryParams,
    ) -> VlcResult<usize> {
        if self.parent.id <= 0 {
            ml.count_audio_media(query)
        } else {
            ml.count_media_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    /// Port of `MLAudioModel::Loader::load`.
    pub fn load<B: MediaLibraryAudioBackend>(
        &self,
        ml: &B,
        query: &VlcMlQueryParams,
    ) -> VlcResult<Vec<MlAudio>> {
        let media_list = if self.parent.id <= 0 {
            ml.list_audio_media(query)?
        } else {
            ml.list_media_of(query, self.parent.parent_type, self.parent.id)?
        };
        let mut res = Vec::with_capacity(media_list.len());
        for media in &media_list {
            res.push(Self::hydrate_audio(ml, media)?);
        }
        Ok(res)
    }

    /// Port of `MLAudioModel::Loader::loadItemById`.
    pub fn load_item_by_id<B: MediaLibraryAudioBackend>(
        &self,
        ml: &B,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlAudio>> {
        if item_id.parent_type != VlcMlParentType::Unknown {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_UNKNOWN, got {:?}",
                item_id.parent_type
            )));
        }
        let media = ml.get_media(item_id.id)?;
        match media {
            Some(ref m) => Ok(Some(Self::hydrate_audio(ml, m)?)),
            None => Ok(None),
        }
    }
}

/// Pure-Rust port of `MLAudioModel`.
#[derive(Debug, Clone, Default)]
pub struct MlAudioModel {
    pub parent: MlItemId,
    pub cache: Vec<MlAudio>,
    pub reset_count: u64,
}

impl MlAudioModel {
    /// Port of `MLAudioModel::MLAudioModel`.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_parent(parent: MlItemId) -> Self {
        Self {
            parent,
            cache: Vec::new(),
            reset_count: 0,
        }
    }

    /// Port of `MLAudioModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        AudioRole::ALL
            .into_iter()
            .map(|r| (r as i32, r.as_name()))
            .collect()
    }

    /// Port of `MLAudioModel::nameToCriteria`.
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "id" => VlcMlSortingCriteria::Default,
            "title" => VlcMlSortingCriteria::Alpha,
            "album_title" => VlcMlSortingCriteria::Album,
            "track_number" => VlcMlSortingCriteria::TrackNumber,
            "release_year" => VlcMlSortingCriteria::ReleaseDate,
            "main_artist" => VlcMlSortingCriteria::Artist,
            "duration" => VlcMlSortingCriteria::Duration,
            "insertion" => VlcMlSortingCriteria::InsertionDate,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Port of `MLAudioModel::onVlcMlEvent`.
    ///
    /// Mutates model cache / reset counter according to upstream event rules and returns
    /// the resulting `ModelCacheAction` (returning `ForwardToBaseModel` when the event
    /// falls through to `MLBaseModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> ModelCacheAction {
        match *event {
            MlEvent::MediaAdded { subtype, .. } => {
                if subtype == VlcMlMediaSubtype::AlbumTrack {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            MlEvent::MediaUpdated { entity_id } => {
                let item_id = MlItemId::new(entity_id, VlcMlParentType::Unknown);
                self.update_item_in_cache(item_id);
                ModelCacheAction::UpdateItemInCache(item_id)
            }
            MlEvent::MediaDeleted { entity_id } => {
                let item_id = MlItemId::new(entity_id, VlcMlParentType::Unknown);
                self.delete_item_in_cache(item_id);
                ModelCacheAction::DeleteItemInCache(item_id)
            }
            MlEvent::AlbumUpdated { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            MlEvent::AlbumDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Album
                    && self.parent.id == entity_id
                {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            MlEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Genre
                    && self.parent.id == entity_id
                {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            MlEvent::Other { .. } => ModelCacheAction::ForwardToBaseModel,
        }
    }

    /// Port of `MLAudioModel::itemRoleData` (including delegation to `MLMediaModel::itemRoleData`).
    pub fn item_role_data(&self, item: &MlAudio, role: i32) -> AudioRoleValue {
        match AudioRole::from_raw(role) {
            Some(AudioRole::AudioCover) | Some(AudioRole::MediaSmallCover) => {
                AudioRoleValue::Text(item.small_cover().to_owned())
            }
            Some(AudioRole::AudioTrackNumber) => AudioRoleValue::UInt(item.track_number()),
            Some(AudioRole::AudioDiscNumber) => AudioRoleValue::UInt(item.disc_number()),
            Some(AudioRole::AudioArtist) => AudioRoleValue::Text(item.artist().to_owned()),
            Some(AudioRole::AudioArtistFirstSymbol) => {
                AudioRoleValue::Text(get_first_symbol(item.artist()))
            }
            Some(AudioRole::AudioAlbum) => AudioRoleValue::Text(item.album_title().to_owned()),
            Some(AudioRole::AudioAlbumFirstSymbol) => {
                AudioRoleValue::Text(get_first_symbol(item.album_title()))
            }
            Some(AudioRole::AudioAlbumId) => AudioRoleValue::Id(item.album_id()),
            Some(AudioRole::AudioAlbumIdSerialized) => {
                AudioRoleValue::Text(item.album_id().to_serialized_string())
            }
            Some(AudioRole::MediaId) => AudioRoleValue::Id(item.id()),
            Some(AudioRole::MediaTitle) => AudioRoleValue::Text(item.title().to_owned()),
            Some(AudioRole::MediaTitleFirstSymbol) => {
                AudioRoleValue::Text(get_first_symbol(item.title()))
            }
            Some(AudioRole::MediaFilename) => AudioRoleValue::Text(item.file_name().to_owned()),
            Some(AudioRole::MediaDuration) => AudioRoleValue::Duration(item.duration()),
            Some(AudioRole::MediaMrl) => AudioRoleValue::Text(item.mrl().to_owned()),
            Some(AudioRole::MediaIsVideo) => AudioRoleValue::Bool(item.is_video()),
            Some(AudioRole::MediaIsFavorite) => AudioRoleValue::Bool(item.is_favorite()),
            Some(AudioRole::MediaIsLocal) => AudioRoleValue::Bool(item.is_local()),
            Some(AudioRole::MediaProgress) => AudioRoleValue::Float(item.progress()),
            Some(AudioRole::MediaPlaycount) => AudioRoleValue::UInt(item.play_count()),
            Some(AudioRole::MediaLastPlayedDate) => {
                AudioRoleValue::Text(item.last_played_date().to_owned())
            }
            Some(AudioRole::MediaIsDeletableFile) => {
                AudioRoleValue::Bool(item.is_deletable_file())
            }
            None => AudioRoleValue::Empty,
        }
    }

    /// Port of `MLAudioModel::createMLLoader`.
    pub const fn create_ml_loader(&self) -> MlAudioLoader {
        MlAudioLoader::new(self.parent)
    }

    /// Helper mirroring `MLBaseModel::deleteItemInCache`.
    fn delete_item_in_cache(&mut self, item_id: MlItemId) {
        self.cache.retain(|entry| entry.id() != item_id);
    }

    /// Helper mirroring `MLBaseModel::updateItemInCache`.
    fn update_item_in_cache(&mut self, _item_id: MlItemId) {
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioBackend {
        media: Vec<VlcMlMedia>,
        albums: Vec<VlcMlAlbumInfo>,
        artists: Vec<VlcMlArtistInfo>,
    }

    impl MediaLibraryAudioBackend for MockAudioBackend {
        fn count_audio_media(&self, _query: &VlcMlQueryParams) -> VlcResult<usize> {
            Ok(self.media.len())
        }

        fn count_media_of(
            &self,
            _query: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> VlcResult<usize> {
            Ok(self
                .media
                .iter()
                .filter(|m| match parent_type {
                    VlcMlParentType::Album => m.album_id == parent_id,
                    VlcMlParentType::Artist => m.artist_id == parent_id,
                    VlcMlParentType::Genre => m.genre_id == parent_id,
                    _ => false,
                })
                .count())
        }

        fn list_audio_media(&self, _query: &VlcMlQueryParams) -> VlcResult<Vec<VlcMlMedia>> {
            Ok(self.media.clone())
        }

        fn list_media_of(
            &self,
            _query: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> VlcResult<Vec<VlcMlMedia>> {
            Ok(self
                .media
                .iter()
                .filter(|m| match parent_type {
                    VlcMlParentType::Album => m.album_id == parent_id,
                    VlcMlParentType::Artist => m.artist_id == parent_id,
                    VlcMlParentType::Genre => m.genre_id == parent_id,
                    _ => false,
                })
                .cloned()
                .collect())
        }

        fn get_media(&self, media_id: i64) -> VlcResult<Option<VlcMlMedia>> {
            Ok(self.media.iter().find(|m| m.id == media_id).cloned())
        }

        fn get_album(&self, album_id: i64) -> VlcResult<Option<VlcMlAlbumInfo>> {
            Ok(self.albums.iter().find(|a| a.id == album_id).cloned())
        }

        fn get_artist(&self, artist_id: i64) -> VlcResult<Option<VlcMlArtistInfo>> {
            Ok(self.artists.iter().find(|a| a.id == artist_id).cloned())
        }
    }

    fn sample_media(id: i64, album_id: i64, artist_id: i64, title: &str) -> VlcMlMedia {
        VlcMlMedia {
            id,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
            year: 2022,
            duration_ms: 195_000,
            play_count: 3,
            progress: 0.5,
            last_played_date: "2024-01-15".to_owned(),
            title: title.to_owned(),
            file_name: format!("{title}.flac"),
            mrl: format!("file:///music/{title}.flac"),
            thumbnails: [
                VlcMlThumbnail {
                    mrl: "file:///music/cover.jpg".to_owned(),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail::default(),
            ],
            is_favorite: true,
            is_local: true,
            is_deletable_file: false,
            artist_id,
            album_id,
            genre_id: 7,
            track_nb: 4,
            disc_nb: 1,
        }
    }

    #[test]
    fn role_names_and_item_role_data_match_upstream() {
        let model = MlAudioModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 23);
        assert_eq!(names.get(&(AudioRole::AudioCover as i32)), Some(&"cover"));
        assert_eq!(
            names.get(&(AudioRole::AudioTrackNumber as i32)),
            Some(&"track_number")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioDiscNumber as i32)),
            Some(&"disc_number")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioArtist as i32)),
            Some(&"main_artist")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioArtistFirstSymbol as i32)),
            Some(&"main_artist_first_symbol")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioAlbum as i32)),
            Some(&"album_title")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioAlbumFirstSymbol as i32)),
            Some(&"album_title_first_symbol")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioAlbumId as i32)),
            Some(&"album_id")
        );
        assert_eq!(
            names.get(&(AudioRole::AudioAlbumIdSerialized as i32)),
            Some(&"album_id_serialized")
        );

        let raw = sample_media(11, 42, 9, "solar_flare");
        let audio = MlAudio::from_vlc_ml_media(
            &raw,
            Some(&VlcMlAlbumInfo {
                id: 42,
                title: "aurora".to_owned(),
            }),
            Some(&VlcMlArtistInfo {
                id: 9,
                name: "zenith".to_owned(),
            }),
        );

        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioCover as i32),
            AudioRoleValue::Text("file:///music/cover.jpg".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioTrackNumber as i32),
            AudioRoleValue::UInt(4)
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioDiscNumber as i32),
            AudioRoleValue::UInt(1)
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioArtist as i32),
            AudioRoleValue::Text("zenith".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioArtistFirstSymbol as i32),
            AudioRoleValue::Text("Z".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioAlbum as i32),
            AudioRoleValue::Text("aurora".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioAlbumFirstSymbol as i32),
            AudioRoleValue::Text("A".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioAlbumId as i32),
            AudioRoleValue::Id(MlItemId::new(42, VlcMlParentType::Album))
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::AudioAlbumIdSerialized as i32),
            AudioRoleValue::Text("VLC_ML_PARENT_ALBUM - 42".to_owned())
        );
        assert_eq!(
            model.item_role_data(&audio, AudioRole::MediaDuration as i32),
            AudioRoleValue::Duration(AudioDuration::from_ms(195_000))
        );
    }

    #[test]
    fn name_to_criteria_maps_all_audio_sort_keys() {
        let model = MlAudioModel::new();
        assert_eq!(model.name_to_criteria("id"), VlcMlSortingCriteria::Default);
        assert_eq!(model.name_to_criteria("title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("album_title"),
            VlcMlSortingCriteria::Album
        );
        assert_eq!(
            model.name_to_criteria("track_number"),
            VlcMlSortingCriteria::TrackNumber
        );
        assert_eq!(
            model.name_to_criteria("release_year"),
            VlcMlSortingCriteria::ReleaseDate
        );
        assert_eq!(
            model.name_to_criteria("main_artist"),
            VlcMlSortingCriteria::Artist
        );
        assert_eq!(
            model.name_to_criteria("duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("insertion"),
            VlcMlSortingCriteria::InsertionDate
        );
        assert_eq!(
            model.name_to_criteria("unknown_column"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn on_vlc_ml_event_handles_media_album_and_genre_events() {
        let mut model = MlAudioModel::with_parent(MlItemId::new(42, VlcMlParentType::Album));
        let raw_a = sample_media(10, 42, 1, "track_one");
        let raw_b = sample_media(20, 42, 1, "track_two");
        model.cache = vec![
            MlAudio::from_vlc_ml_media(&raw_a, None, None),
            MlAudio::from_vlc_ml_media(&raw_b, None, None),
        ];

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 30,
                media_type: VlcMlMediaType::Video,
                subtype: VlcMlMediaSubtype::Movie,
            }),
            ModelCacheAction::None
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded {
                entity_id: 31,
                media_type: VlcMlMediaType::Audio,
                subtype: VlcMlMediaSubtype::AlbumTrack,
            }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(model.reset_count, 1);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaUpdated { entity_id: 10 }),
            ModelCacheAction::UpdateItemInCache(MlItemId::new(10, VlcMlParentType::Unknown))
        );
        assert_eq!(model.reset_count, 2);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaDeleted { entity_id: 10 }),
            ModelCacheAction::DeleteItemInCache(MlItemId::new(10, VlcMlParentType::Unknown))
        );
        assert_eq!(model.cache.len(), 1);
        assert_eq!(model.cache[0].id().id, 20);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumUpdated { entity_id: 99 }),
            ModelCacheAction::None
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumUpdated { entity_id: 42 }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumDeleted { entity_id: 42 }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GenreDeleted { entity_id: 7 }),
            ModelCacheAction::None
        );

        let mut genre_model = MlAudioModel::with_parent(MlItemId::new(7, VlcMlParentType::Genre));
        assert_eq!(
            genre_model.on_vlc_ml_event(&MlEvent::GenreDeleted { entity_id: 7 }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(
            genre_model.on_vlc_ml_event(&MlEvent::Other { event_type: 999 }),
            ModelCacheAction::ForwardToBaseModel
        );
    }

    #[test]
    fn loader_counts_loads_and_loads_item_by_id() {
        let backend = MockAudioBackend {
            media: vec![
                sample_media(1, 100, 10, "intro"),
                sample_media(2, 200, 20, "outro"),
            ],
            albums: vec![
                VlcMlAlbumInfo {
                    id: 100,
                    title: "First Album".to_owned(),
                },
                VlcMlAlbumInfo {
                    id: 200,
                    title: "Second Album".to_owned(),
                },
            ],
            artists: vec![VlcMlArtistInfo {
                id: 10,
                name: "Artist Alpha".to_owned(),
            }],
        };
        let query = VlcMlQueryParams::default();

        let root_loader = MlAudioModel::new().create_ml_loader();
        assert_eq!(root_loader.count(&backend, &query).unwrap(), 2);
        let all = root_loader.load(&backend, &query).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].album_title(), "First Album");
        assert_eq!(all[0].artist(), "Artist Alpha");
        assert_eq!(all[1].artist(), "");

        let album_loader =
            MlAudioModel::with_parent(MlItemId::new(200, VlcMlParentType::Album)).create_ml_loader();
        assert_eq!(album_loader.count(&backend, &query).unwrap(), 1);
        let filtered = album_loader.load(&backend, &query).unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id().id, 2);

        let loaded = root_loader
            .load_item_by_id(&backend, MlItemId::new(1, VlcMlParentType::Unknown))
            .unwrap()
            .expect("item 1 should exist");
        assert_eq!(loaded.album_id(), MlItemId::new(100, VlcMlParentType::Album));

        assert!(root_loader
            .load_item_by_id(&backend, MlItemId::new(999, VlcMlParentType::Unknown))
            .unwrap()
            .is_none());

        let err = root_loader
            .load_item_by_id(&backend, MlItemId::new(1, VlcMlParentType::Album))
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
