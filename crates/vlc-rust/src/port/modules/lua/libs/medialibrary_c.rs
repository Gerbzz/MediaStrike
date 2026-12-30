//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/medialibrary.c`.
//!
//! Upstream provenance:
//! - `modules/lua/libs/medialibrary.c` (GPL-2.0-or-later, Copyright (C) 2020 VideoLAN team)
//! - `include/vlc_media_library.h` (LGPL-2.1-or-later, Copyright (C) 2008-2010 VideoLAN team)
//!
//! Exposes the VLC media library (`vlc.ml`) to Lua scripts: querying media,
//! folders, shows, albums, artists, genres, playlists, thumbnails, playback
//! history, bookmarks, and triggering folder reloads.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Number of thumbnail sizes tracked per entity (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Media category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

impl TryFrom<i64> for MlMediaType {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Video),
            2 => Ok(Self::Audio),
            _ => Err(VlcError::InvalidArg(format!("invalid MlMediaType: {value}"))),
        }
    }
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// File role within a media item (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

/// Elementary track category (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

/// Thumbnail slot index (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum MlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation/availability state (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Playback history scope (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlHistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

impl TryFrom<i64> for MlHistoryType {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Global),
            1 => Ok(Self::Local),
            2 => Ok(Self::Network),
            _ => Err(VlcError::InvalidArg(format!("invalid MlHistoryType: {value}"))),
        }
    }
}

/// Sorting criteria for media library queries (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum MlSortingCriteria {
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

impl MlSortingCriteria {
    pub fn from_i64_or_default(value: i64) -> Self {
        match value {
            1 => Self::Alpha,
            2 => Self::Duration,
            3 => Self::InsertionDate,
            4 => Self::LastModificationDate,
            5 => Self::ReleaseDate,
            6 => Self::FileSize,
            7 => Self::Artist,
            8 => Self::PlayCount,
            9 => Self::Album,
            10 => Self::FileName,
            11 => Self::TrackNumber,
            12 => Self::Rating,
            13 => Self::TrackNumberAlbumReleaseYear,
            _ => Self::Default,
        }
    }
}

/// Generic parameter set for media library queries (`vlc_ml_query_params_t`).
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

impl MlQueryParams {
    /// Mirrors `vlc_ml_query_params_create()`.
    pub fn create() -> Self {
        Self {
            pattern: None,
            nb_results: 0,
            offset: 0,
            sort: MlSortingCriteria::Default,
            desc: false,
            favorite_only: false,
            public_only: false,
        }
    }
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: Option<String>,
    pub status: MlThumbnailStatus,
}

/// Movie-specific metadata (`vlc_ml_movie_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

/// Show-episode metadata (`vlc_ml_show_episode_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

/// Album-track metadata (`vlc_ml_media_t::album_track`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlAlbumTrackInfo {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// Subtype payload of `vlc_ml_media_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum MlMediaSubtypeData {
    #[default]
    Unknown,
    AlbumTrack(MlAlbumTrackInfo),
    Movie(MlMovie),
    ShowEpisode(MlShowEpisode),
}

impl MlMediaSubtypeData {
    pub fn subtype(&self) -> MlMediaSubtype {
        match self {
            Self::Unknown => MlMediaSubtype::Unknown,
            Self::AlbumTrack(_) => MlMediaSubtype::AlbumTrack,
            Self::Movie(_) => MlMediaSubtype::Movie,
            Self::ShowEpisode(_) => MlMediaSubtype::ShowEpisode,
        }
    }
}

/// Media file descriptor (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFile {
    pub mrl: Option<String>,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: MlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Video track properties (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlVideoTrack {
    pub height: u32,
    pub width: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

/// Audio track properties (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlAudioTrack {
    pub nb_channels: u32,
    pub sample_rate: u32,
}

/// Subtitle track properties (`vlc_ml_media_track_t::s`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlSubtitleTrack {
    pub encoding: Option<String>,
}

/// Track type-specific payload in `vlc_ml_media_track_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum MlTrackKind {
    #[default]
    Unknown,
    Video(MlVideoTrack),
    Audio(MlAudioTrack),
    Subtitle(MlSubtitleTrack),
}

/// Media elementary track (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaTrack {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
    pub kind: MlTrackKind,
}

impl MlMediaTrack {
    pub fn track_type(&self) -> MlTrackType {
        match self.kind {
            MlTrackKind::Unknown => MlTrackType::Unknown,
            MlTrackKind::Video(_) => MlTrackType::Video,
            MlTrackKind::Audio(_) => MlTrackType::Audio,
            MlTrackKind::Subtitle(_) => MlTrackType::Subtitle,
        }
    }
}

/// Media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMedia {
    pub id: i64,
    pub media_type: MlMediaType,
    pub subtype: MlMediaSubtypeData,
    pub files: Vec<MlFile>,
    pub tracks: Vec<MlMediaTrack>,
    pub year: i32,
    /// Duration in milliseconds.
    pub duration: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [MlThumbnail; ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
}

/// Indexed folder (`vlc_ml_folder_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFolder {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration: i64,
    pub is_favorite: bool,
    pub is_present: bool,
    pub is_banned: bool,
}

/// TV show (`vlc_ml_show_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlShow {
    pub id: i64,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: Option<String>,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

/// Music album (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [MlThumbnail; ML_THUMBNAIL_SIZE_COUNT],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Music artist (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub thumbnails: [MlThumbnail; ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Music genre (`vlc_ml_genre_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlGenre {
    pub id: i64,
    pub name: Option<String>,
    pub nb_tracks: usize,
    pub thumbnails: [MlThumbnail; ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

/// Media library playlist (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlPlaylist {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub artwork_mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub creation_date: u32,
    pub duration: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

/// Media bookmark (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Lua table representation for pure-Rust `vlc.ml` marshaling.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LuaTable {
    pub fields: BTreeMap<String, LuaValue>,
    pub array: Vec<LuaValue>,
}

impl LuaTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_field(&mut self, key: impl Into<String>, value: LuaValue) {
        let key = key.into();
        if matches!(value, LuaValue::Nil) {
            self.fields.remove(&key);
        } else {
            self.fields.insert(key, value);
        }
    }

    pub fn get_field(&self, key: &str) -> &LuaValue {
        self.fields.get(key).unwrap_or(&LuaValue::Nil)
    }

    pub fn set_opt_str(&mut self, key: &str, value: Option<&str>) {
        match value {
            Some(s) => self.set_field(key, LuaValue::String(s.to_owned())),
            None => self.set_field(key, LuaValue::Nil),
        }
    }

    pub fn set_int(&mut self, key: &str, value: i64) {
        self.set_field(key, LuaValue::Integer(value));
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.set_field(key, LuaValue::Bool(value));
    }

    pub fn set_number(&mut self, key: &str, value: f64) {
        self.set_field(key, LuaValue::Number(value));
    }

    /// Sets a 1-based array slot (`lua_rawseti(L, -2, idx)`).
    pub fn raw_set_i(&mut self, idx_1based: usize, value: LuaValue) {
        if idx_1based == 0 {
            return;
        }
        let zero = idx_1based - 1;
        if zero >= self.array.len() {
            self.array.resize(zero + 1, LuaValue::Nil);
        }
        self.array[zero] = value;
    }

    /// Gets a 1-based array slot (`lua_rawgeti(L, -2, idx)`).
    pub fn raw_get_i(&self, idx_1based: usize) -> &LuaValue {
        if idx_1based == 0 {
            return &LuaValue::Nil;
        }
        self.array.get(idx_1based - 1).unwrap_or(&LuaValue::Nil)
    }
}

/// Dynamic Lua stack/table value for pure-Rust `vlclua_ml_*` bindings.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LuaValue {
    #[default]
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    String(String),
    Table(LuaTable),
    Function(&'static str),
}

impl LuaValue {
    /// Mirrors `lua_toboolean`: only `nil` and `false` evaluate to `false`.
    pub fn to_boolean(&self) -> bool {
        !matches!(self, Self::Nil | Self::Bool(false))
    }

    /// Mirrors `lua_tointeger` (returns `0` when non-numeric).
    pub fn to_integer(&self) -> i64 {
        match self {
            Self::Integer(i) => *i,
            Self::Number(n) => *n as i64,
            Self::String(s) => s.trim().parse::<i64>().unwrap_or(0),
            _ => 0,
        }
    }

    /// Mirrors `lua_tostring` (returns `None` for non-string/non-numeric values).
    pub fn to_lua_string(&self) -> Option<String> {
        match self {
            Self::String(s) => Some(s.clone()),
            Self::Integer(i) => Some(i.to_string()),
            Self::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&LuaTable> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }

    /// Converts scalar Lua values to `VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Nil | Self::Table(_) | Self::Function(_) => VlcValue::Void,
            Self::Bool(b) => VlcValue::Bool(*b),
            Self::Integer(i) => VlcValue::Int(*i),
            Self::Number(n) => VlcValue::Float(*n as f32),
            Self::String(s) => VlcValue::String(s.clone()),
        }
    }
}

fn check_integer(args: &[LuaValue], idx_1based: usize) -> VlcResult<i64> {
    let val = args.get(idx_1based.saturating_sub(1)).ok_or_else(|| {
        VlcError::InvalidArg(format!("bad argument #{idx_1based} (number expected, got no value)"))
    })?;
    match val {
        LuaValue::Integer(i) => Ok(*i),
        LuaValue::Number(n) => Ok(*n as i64),
        LuaValue::String(s) => s.trim().parse::<i64>().map_err(|_| {
            VlcError::InvalidArg(format!("bad argument #{idx_1based} (number expected, got string)"))
        }),
        _ => Err(VlcError::InvalidArg(format!("bad argument #{idx_1based} (number expected)"))),
    }
}

fn check_string(args: &[LuaValue], idx_1based: usize) -> VlcResult<String> {
    let val = args.get(idx_1based.saturating_sub(1)).ok_or_else(|| {
        VlcError::InvalidArg(format!("bad argument #{idx_1based} (string expected, got no value)"))
    })?;
    val.to_lua_string().ok_or_else(|| {
        VlcError::InvalidArg(format!("bad argument #{idx_1based} (string expected)"))
    })
}

/// Abstract media library backend invoked by `vlclua_ml_*`.
pub trait MediaLibraryBackend {
    fn get_media(&self, media_id: i64) -> Option<MlMedia>;
    fn get_media_by_mrl(&self, mrl: &str) -> Option<MlMedia>;
    fn get_folder(&self, folder_id: i64) -> Option<MlFolder>;
    fn get_album(&self, album_id: i64) -> Option<MlAlbum>;
    fn get_artist(&self, artist_id: i64) -> Option<MlArtist>;
    fn get_genre(&self, genre_id: i64) -> Option<MlGenre>;
    fn get_playlist(&self, playlist_id: i64) -> Option<MlPlaylist>;

    fn list_video_media(&self, params: &MlQueryParams) -> Option<Vec<MlMedia>>;
    fn list_audio_media(&self, params: &MlQueryParams) -> Option<Vec<MlMedia>>;
    fn list_folders(&self, params: &MlQueryParams) -> Option<Vec<MlFolder>>;
    fn list_folders_by_type(
        &self,
        params: &MlQueryParams,
        media_type: MlMediaType,
    ) -> Option<Vec<MlFolder>>;
    fn list_shows(&self, params: &MlQueryParams) -> Option<Vec<MlShow>>;
    fn list_albums(&self, params: &MlQueryParams) -> Option<Vec<MlAlbum>>;
    fn list_artist_albums(&self, params: &MlQueryParams, artist_id: i64) -> Option<Vec<MlAlbum>>;
    fn list_genre_albums(&self, params: &MlQueryParams, genre_id: i64) -> Option<Vec<MlAlbum>>;
    fn list_artists(&self, params: &MlQueryParams, include_all: bool) -> Option<Vec<MlArtist>>;
    fn list_genre_artists(&self, params: &MlQueryParams, genre_id: i64) -> Option<Vec<MlArtist>>;
    fn list_genres(&self, params: &MlQueryParams) -> Option<Vec<MlGenre>>;
    fn list_playlists(&self, params: &MlQueryParams, include_all: bool) -> Option<Vec<MlPlaylist>>;
    fn list_album_tracks(&self, params: &MlQueryParams, album_id: i64) -> Option<Vec<MlMedia>>;
    fn list_artist_tracks(&self, params: &MlQueryParams, artist_id: i64) -> Option<Vec<MlMedia>>;
    fn list_genre_tracks(&self, params: &MlQueryParams, genre_id: i64) -> Option<Vec<MlMedia>>;
    fn list_playlist_media(
        &self,
        params: &MlQueryParams,
        playlist_id: i64,
    ) -> Option<Vec<MlMedia>>;
    fn reload_folder(&mut self, mrl: Option<&str>) -> VlcResult<()>;
    fn list_history(
        &self,
        params: &MlQueryParams,
        history_type: MlHistoryType,
    ) -> Option<Vec<MlMedia>>;
    fn list_video_history(&self, params: &MlQueryParams) -> Option<Vec<MlMedia>>;
    fn list_audio_history(&self, params: &MlQueryParams) -> Option<Vec<MlMedia>>;
    fn list_media_bookmarks(&self, params: &MlQueryParams, media_id: i64)
        -> Option<Vec<MlBookmark>>;
}

/// Serializes `MlMedia` into a Lua table (`vlclua_ml_push_media`).
pub fn ml_push_media(media: &MlMedia) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", media.id);
    t.set_opt_str("title", media.title.as_deref());
    t.set_opt_str("filename", media.filename.as_deref());
    t.set_int("type", media.media_type as i64);
    t.set_int("duration", media.duration);
    t.set_bool(
        "hasThumbnail",
        media.thumbnails[MlThumbnailSize::Small as usize].status == MlThumbnailStatus::Available,
    );
    t.set_int("playcount", i64::from(media.playcount));
    t.set_number("progress", media.progress);
    t.set_bool("isFavorite", media.is_favorite);
    t.set_int("lastPlayedDate", media.last_played_date);

    match &media.subtype {
        MlMediaSubtypeData::AlbumTrack(at) => {
            let mut sub = LuaTable::new();
            sub.set_int("artistId", at.artist_id);
            sub.set_int("albumId", at.album_id);
            sub.set_int("genreId", at.genre_id);
            sub.set_int("trackId", i64::from(at.track_nb));
            sub.set_int("discId", i64::from(at.disc_nb));
            t.set_field("albumTrack", LuaValue::Table(sub));
            t.set_opt_str("subType", Some("albumTrack"));
        }
        MlMediaSubtypeData::Movie(m) => {
            let mut sub = LuaTable::new();
            sub.set_opt_str("summary", m.summary.as_deref());
            t.set_field("movie", LuaValue::Table(sub));
            t.set_opt_str("subType", Some("movie"));
        }
        MlMediaSubtypeData::ShowEpisode(ep) => {
            let mut sub = LuaTable::new();
            sub.set_opt_str("summary", ep.summary.as_deref());
            sub.set_int("episodeId", i64::from(ep.episode_nb));
            sub.set_int("seasonId", i64::from(ep.season_number));
            t.set_field("showEpisode", LuaValue::Table(sub));
            t.set_opt_str("subType", Some("showEpisode"));
        }
        MlMediaSubtypeData::Unknown => {
            t.set_opt_str("subType", Some("unknown"));
        }
    }

    for file in &media.files {
        if file.file_type == MlFileType::Main {
            t.set_opt_str("mrl", file.mrl.as_deref());
            break;
        }
    }

    if media.media_type != MlMediaType::Video {
        return t;
    }

    let mut quality: Option<&'static str> = None;
    let mut max_channels: u32 = 0;
    for track in &media.tracks {
        match &track.kind {
            MlTrackKind::Video(v) if quality.is_none() => {
                let width = v.width.max(v.height);
                if width >= 3840 {
                    quality = Some("4K");
                    break;
                } else if width >= 1920 {
                    quality = Some("1080p");
                    break;
                } else if width >= 1280 {
                    quality = Some("720p");
                    break;
                }
            }
            MlTrackKind::Audio(a) => {
                if a.nb_channels > max_channels {
                    max_channels = a.nb_channels;
                }
            }
            _ => {}
        }
    }
    let quality = quality.unwrap_or("SD");
    t.set_opt_str("quality", Some(quality));
    t.set_int("nbChannels", i64::from(max_channels));
    t
}

/// Serializes `MlFolder` into a Lua table (`vlclua_ml_push_folder`).
pub fn ml_push_folder(folder: &MlFolder) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", folder.id);
    t.set_opt_str("title", folder.name.as_deref());
    t.set_opt_str("mrl", folder.mrl.as_deref());
    t.set_int("nbMedia", i64::from(folder.nb_media));
    t.set_int("nbVideos", i64::from(folder.nb_video));
    t.set_int("nbAudios", i64::from(folder.nb_audio));
    t.set_int("duration", folder.duration);
    t.set_bool("isPresent", folder.is_present);
    t.set_bool("isBanned", folder.is_banned);
    t.set_bool("isFavorite", folder.is_favorite);
    t
}

/// Serializes `MlShow` into a Lua table (`vlclua_ml_push_show`).
pub fn ml_push_show(show: &MlShow) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", show.id);
    t.set_opt_str("name", show.name.as_deref());
    t.set_opt_str("summary", show.summary.as_deref());
    t.set_opt_str("artworkMrl", show.artwork_mrl.as_deref());
    t.set_opt_str("tvdbId", show.tvdb_id.as_deref());
    // Upstream `medialibrary.c` calls `lua_pushboolean` on these three counts.
    t.set_bool("releaseYear", show.release_year != 0);
    t.set_bool("nbEpisodes", show.nb_episodes != 0);
    t.set_bool("nbSeason", show.nb_seasons != 0);
    t
}

/// Serializes `MlAlbum` into a Lua table (`vlclua_ml_push_album`).
pub fn ml_push_album(album: &MlAlbum) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", album.id);
    t.set_opt_str("title", album.title.as_deref());
    t.set_bool(
        "hasThumbnail",
        album.thumbnails[MlThumbnailSize::Small as usize].status == MlThumbnailStatus::Available,
    );
    t.set_int("artistId", album.artist_id);
    t.set_opt_str("artist", album.artist.as_deref());
    t.set_int("nbTracks", i64::from(album.nb_tracks));
    t.set_int("duration", album.duration);
    t.set_int("releaseYear", i64::from(album.year));
    t.set_bool("isFavorite", album.is_favorite);
    t
}

/// Serializes `MlArtist` into a Lua table (`vlclua_ml_push_artist`).
pub fn ml_push_artist(artist: &MlArtist) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", artist.id);
    t.set_opt_str("name", artist.name.as_deref());
    t.set_bool(
        "hasThumbnail",
        artist.thumbnails[MlThumbnailSize::Small as usize].status == MlThumbnailStatus::Available,
    );
    t.set_int("nbTracks", i64::from(artist.nb_tracks));
    t.set_int("nbAlbums", i64::from(artist.nb_album));
    t.set_bool("isFavorite", artist.is_favorite);
    t
}

/// Serializes `MlGenre` into a Lua table (`vlclua_ml_push_genre`).
pub fn ml_push_genre(genre: &MlGenre) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", genre.id);
    t.set_opt_str("name", genre.name.as_deref());
    t.set_int("nbTracks", genre.nb_tracks as i64);
    t.set_bool(
        "hasThumbnail",
        genre.thumbnails[MlThumbnailSize::Small as usize].status == MlThumbnailStatus::Available,
    );
    t.set_bool("isFavorite", genre.is_favorite);
    t
}

/// Serializes `MlPlaylist` into a Lua table (`vlclua_ml_push_playlist`).
pub fn ml_push_playlist(playlist: &MlPlaylist) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("id", playlist.id);
    t.set_opt_str("name", playlist.name.as_deref());
    t.set_opt_str("mrl", playlist.mrl.as_deref());
    t.set_opt_str("artworkMrl", playlist.artwork_mrl.as_deref());
    t.set_int("nbMedia", i64::from(playlist.nb_media));
    t.set_int("nbVideo", i64::from(playlist.nb_video));
    t.set_int("nbAudio", i64::from(playlist.nb_audio));
    t.set_int("nbUnknown", i64::from(playlist.nb_unknown));
    t.set_int("nbPresentMedia", i64::from(playlist.nb_present_media));
    t.set_int("nbPresentVideo", i64::from(playlist.nb_present_video));
    t.set_int("nbPresentAudio", i64::from(playlist.nb_present_audio));
    t.set_int("nbPresentUnknown", i64::from(playlist.nb_present_unknown));
    t.set_int("creationDate", i64::from(playlist.creation_date));
    t.set_int("duration", playlist.duration);
    t.set_int("nbDurationUnknown", i64::from(playlist.nb_duration_unknown));
    t.set_bool("isReadOnly", playlist.is_read_only);
    t.set_bool("isFavorite", playlist.is_favorite);
    t
}

/// Serializes `MlBookmark` into a Lua table (`vlclua_ml_push_bookmark`).
pub fn ml_push_bookmark(bookmark: &MlBookmark) -> LuaTable {
    let mut t = LuaTable::new();
    t.set_int("mediaid", bookmark.media_id);
    t.set_int("time", bookmark.time);
    t.set_opt_str("name", bookmark.name.as_deref());
    t.set_opt_str("description", bookmark.description.as_deref());
    t
}

/// Parses an optional query parameter table at 1-based `param_index` (`vlclua_ml_assign_params`).
pub fn ml_assign_params(args: &[LuaValue], param_index: u8) -> MlQueryParams {
    let mut params = MlQueryParams::create();
    let Some(tbl) = args
        .get(usize::from(param_index).saturating_sub(1))
        .and_then(LuaValue::as_table)
    else {
        return params;
    };

    // Impose `public_only = true` until permission handling is implemented.
    params.public_only = true;
    params.favorite_only = tbl.get_field("favorite_only").to_boolean();
    params.nb_results = tbl.get_field("limit").to_integer().max(0) as u32;
    params.offset = tbl.get_field("offset").to_integer().max(0) as u32;
    params.desc = tbl.get_field("desc").to_boolean();
    params.sort = MlSortingCriteria::from_i64_or_default(tbl.get_field("sort").to_integer());
    params.pattern = tbl.get_field("pattern").to_lua_string();
    params
}

fn ml_list_to_table<T, F>(list: Option<Vec<T>>, err_msg: &str, push: F) -> VlcResult<Vec<LuaValue>>
where
    F: Fn(&T) -> LuaTable,
{
    let items = list.ok_or_else(|| VlcError::Generic(err_msg.to_owned()))?;
    let mut table = LuaTable::new();
    for (i, item) in items.iter().enumerate() {
        table.raw_set_i(i + 1, LuaValue::Table(push(item)));
    }
    Ok(vec![LuaValue::Table(table)])
}

pub fn vlclua_ml_get_media(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let media_id = check_integer(args, 1)?;
    let media = ml
        .get_media(media_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get media".into()))?;
    Ok(vec![LuaValue::Table(ml_push_media(&media))])
}

pub fn vlclua_ml_get_media_by_mrl(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let mrl = check_string(args, 1)?;
    let media = ml
        .get_media_by_mrl(&mrl)
        .ok_or_else(|| VlcError::NotFound("Failed to get media".into()))?;
    Ok(vec![LuaValue::Table(ml_push_media(&media))])
}

pub fn vlclua_ml_video(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_video_media(&params), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_folder(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_folders(&params), "Failed to list folders", ml_push_folder)
}

pub fn vlclua_ml_folders_by_type(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    let media_type = MlMediaType::try_from(check_integer(args, 2)?)?;
    ml_list_to_table(
        ml.list_folders_by_type(&params, media_type),
        "Failed to list folders",
        ml_push_folder,
    )
}

pub fn vlclua_ml_list_shows(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_shows(&params), "Failed to list show", ml_push_show)
}

pub fn vlclua_ml_audio(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_audio_media(&params), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_list_all_albums(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_albums(&params), "Failed to list albums", ml_push_album)
}

pub fn vlclua_ml_list_artist_albums(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let artist_id = check_integer(args, 1)?;
    ml_list_to_table(
        ml.list_artist_albums(&params, artist_id),
        "Failed to list albums",
        ml_push_album,
    )
}

pub fn vlclua_ml_list_genre_albums(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let genre_id = check_integer(args, 1)?;
    ml_list_to_table(
        ml.list_genre_albums(&params, genre_id),
        "Failed to list albums",
        ml_push_album,
    )
}

pub fn vlclua_ml_get_album(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let album_id = check_integer(args, 1)?;
    let album = ml
        .get_album(album_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get album".into()))?;
    Ok(vec![LuaValue::Table(ml_push_album(&album))])
}

pub fn vlclua_ml_get_folder(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let folder_id = check_integer(args, 1)?;
    let folder = ml
        .get_folder(folder_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get folder".into()))?;
    Ok(vec![LuaValue::Table(ml_push_folder(&folder))])
}

pub fn vlclua_ml_list_all_artists(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_artists(&params, true), "Failed to list artists", ml_push_artist)
}

pub fn vlclua_ml_list_genre_artists(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let genre_id = check_integer(args, 1)?;
    ml_list_to_table(
        ml.list_genre_artists(&params, genre_id),
        "Failed to list artists",
        ml_push_artist,
    )
}

pub fn vlclua_ml_get_artist(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let artist_id = check_integer(args, 1)?;
    let artist = ml
        .get_artist(artist_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get artist".into()))?;
    Ok(vec![LuaValue::Table(ml_push_artist(&artist))])
}

pub fn vlclua_ml_list_genres(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_genres(&params), "Failed to list genres", ml_push_genre)
}

pub fn vlclua_ml_get_genre(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let genre_id = check_integer(args, 1)?;
    let genre = ml
        .get_genre(genre_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get genre".into()))?;
    Ok(vec![LuaValue::Table(ml_push_genre(&genre))])
}

pub fn vlclua_ml_list_all_playlists(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(
        ml.list_playlists(&params, true),
        "Failed to list playlists",
        ml_push_playlist,
    )
}

pub fn vlclua_ml_get_playlist(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let playlist_id = check_integer(args, 1)?;
    let playlist = ml
        .get_playlist(playlist_id)
        .ok_or_else(|| VlcError::NotFound("Failed to get playlist".into()))?;
    Ok(vec![LuaValue::Table(ml_push_playlist(&playlist))])
}

fn thumbnail_mrl_result(thumbnails: Option<&[MlThumbnail; ML_THUMBNAIL_SIZE_COUNT]>) -> Vec<LuaValue> {
    match thumbnails.and_then(|thumbs| thumbs[MlThumbnailSize::Small as usize].mrl.as_deref()) {
        Some(mrl) => vec![LuaValue::String(mrl.to_owned())],
        None => Vec::new(),
    }
}

pub fn vlclua_ml_get_media_thumbnail(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    if args.is_empty() {
        return Err(VlcError::InvalidArg("vlclua_error: missing media id".into()));
    }
    let media_id = check_integer(args, 1)?;
    let media = ml.get_media(media_id);
    Ok(thumbnail_mrl_result(media.as_ref().map(|m| &m.thumbnails)))
}

pub fn vlclua_ml_get_artist_thumbnail(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    if args.is_empty() {
        return Err(VlcError::InvalidArg("vlclua_error: missing artist id".into()));
    }
    let artist_id = check_integer(args, 1)?;
    let artist = ml.get_artist(artist_id);
    Ok(thumbnail_mrl_result(artist.as_ref().map(|a| &a.thumbnails)))
}

pub fn vlclua_ml_get_album_thumbnail(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    if args.is_empty() {
        return Err(VlcError::InvalidArg("vlclua_error: missing album id".into()));
    }
    let album_id = check_integer(args, 1)?;
    let album = ml.get_album(album_id);
    Ok(thumbnail_mrl_result(album.as_ref().map(|a| &a.thumbnails)))
}

pub fn vlclua_ml_get_genre_thumbnail(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    if args.is_empty() {
        return Err(VlcError::InvalidArg("vlclua_error: missing genre id".into()));
    }
    let genre_id = check_integer(args, 1)?;
    let genre = ml.get_genre(genre_id);
    Ok(thumbnail_mrl_result(genre.as_ref().map(|g| &g.thumbnails)))
}

pub fn vlclua_ml_list_album_tracks(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let album_id = check_integer(args, 1)?;
    ml_list_to_table(ml.list_album_tracks(&params, album_id), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_list_artist_tracks(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let artist_id = check_integer(args, 1)?;
    ml_list_to_table(
        ml.list_artist_tracks(&params, artist_id),
        "Failed to list media",
        ml_push_media,
    )
}

pub fn vlclua_ml_list_genre_tracks(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let genre_id = check_integer(args, 1)?;
    ml_list_to_table(ml.list_genre_tracks(&params, genre_id), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_list_playlist_tracks(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 2);
    let playlist_id = check_integer(args, 1)?;
    ml_list_to_table(
        ml.list_playlist_media(&params, playlist_id),
        "Failed to list media",
        ml_push_media,
    )
}

pub fn vlclua_ml_reload(
    ml: &mut dyn MediaLibraryBackend,
    _args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    ml.reload_folder(None)?;
    Ok(Vec::new())
}

pub fn vlclua_ml_history(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    let history_type = MlHistoryType::try_from(check_integer(args, 2)?)?;
    ml_list_to_table(ml.list_history(&params, history_type), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_video_history(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_video_history(&params), "Failed to list media", ml_push_media)
}

pub fn vlclua_ml_audio_history(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    ml_list_to_table(ml.list_audio_history(&params), "Failed to list media", ml_push_media)
}

pub fn vlclua_media_bookmarks(
    ml: &mut dyn MediaLibraryBackend,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let params = ml_assign_params(args, 1);
    let media_id = check_integer(args, 2)?;
    ml_list_to_table(
        ml.list_media_bookmarks(&params, media_id),
        "Failed to list bookmarks",
        ml_push_bookmark,
    )
}

/// Function pointer type for entries in `VLCLUA_ML_REG`.
pub type MlLuaFn = fn(&mut dyn MediaLibraryBackend, &[LuaValue]) -> VlcResult<Vec<LuaValue>>;

/// Registration entry matching `luaL_Reg`.
#[derive(Copy, Clone)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: MlLuaFn,
}

/// Complete `vlclua_ml_reg` binding table exported under `vlc.ml`.
pub const VLCLUA_ML_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "video", func: vlclua_ml_video },
    LuaRegEntry { name: "media", func: vlclua_ml_get_media },
    LuaRegEntry { name: "media_by_mrl", func: vlclua_ml_get_media_by_mrl },
    LuaRegEntry { name: "folder", func: vlclua_ml_folder },
    LuaRegEntry { name: "folders_by_type", func: vlclua_ml_folders_by_type },
    LuaRegEntry { name: "get_folder", func: vlclua_ml_get_folder },
    LuaRegEntry { name: "show_episodes", func: vlclua_ml_list_shows },
    LuaRegEntry { name: "audio", func: vlclua_ml_audio },
    LuaRegEntry { name: "media_thumbnail", func: vlclua_ml_get_media_thumbnail },
    LuaRegEntry { name: "albums", func: vlclua_ml_list_all_albums },
    LuaRegEntry { name: "album", func: vlclua_ml_get_album },
    LuaRegEntry { name: "artists", func: vlclua_ml_list_all_artists },
    LuaRegEntry { name: "artist", func: vlclua_ml_get_artist },
    LuaRegEntry { name: "genres", func: vlclua_ml_list_genres },
    LuaRegEntry { name: "genre", func: vlclua_ml_get_genre },
    LuaRegEntry { name: "playlists", func: vlclua_ml_list_all_playlists },
    LuaRegEntry { name: "playlist", func: vlclua_ml_get_playlist },
    LuaRegEntry { name: "album_tracks", func: vlclua_ml_list_album_tracks },
    LuaRegEntry { name: "artist_tracks", func: vlclua_ml_list_artist_tracks },
    LuaRegEntry { name: "genre_tracks", func: vlclua_ml_list_genre_tracks },
    LuaRegEntry { name: "playlist_tracks", func: vlclua_ml_list_playlist_tracks },
    LuaRegEntry { name: "artist_albums", func: vlclua_ml_list_artist_albums },
    LuaRegEntry { name: "genre_albums", func: vlclua_ml_list_genre_albums },
    LuaRegEntry { name: "genre_artists", func: vlclua_ml_list_genre_artists },
    LuaRegEntry { name: "artist_thumbnail", func: vlclua_ml_get_artist_thumbnail },
    LuaRegEntry { name: "album_thumbnail", func: vlclua_ml_get_album_thumbnail },
    LuaRegEntry { name: "genre_thumbnail", func: vlclua_ml_get_genre_thumbnail },
    LuaRegEntry { name: "reload", func: vlclua_ml_reload },
    LuaRegEntry { name: "history", func: vlclua_ml_history },
    LuaRegEntry { name: "video_history", func: vlclua_ml_video_history },
    LuaRegEntry { name: "audio_history", func: vlclua_ml_audio_history },
    LuaRegEntry { name: "media_bookmarks", func: vlclua_media_bookmarks },
];

/// Registers the `ml` submodule inside the given `vlc` Lua table (`luaopen_ml`).
pub fn luaopen_ml(vlc_table: &mut LuaTable) {
    let mut ml_table = LuaTable::new();
    for entry in VLCLUA_ML_REG {
        ml_table.set_field(entry.name, LuaValue::Function(entry.name));
    }
    vlc_table.set_field("ml", LuaValue::Table(ml_table));
}

/// Dispatches a `vlc.ml.<name>(...)` call against a `MediaLibraryBackend`.
pub fn ml_dispatch(
    ml: &mut dyn MediaLibraryBackend,
    name: &str,
    args: &[LuaValue],
) -> VlcResult<Vec<LuaValue>> {
    let entry = VLCLUA_ML_REG
        .iter()
        .find(|e| e.name == name)
        .ok_or_else(|| VlcError::NotFound(format!("unknown vlc.ml function: {name}")))?;
    (entry.func)(ml, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockMl {
        media: Vec<MlMedia>,
        folders: Vec<MlFolder>,
        albums: Vec<MlAlbum>,
        bookmarks: Vec<MlBookmark>,
        reloaded: bool,
    }

    impl MediaLibraryBackend for MockMl {
        fn get_media(&self, media_id: i64) -> Option<MlMedia> {
            self.media.iter().find(|m| m.id == media_id).cloned()
        }

        fn get_media_by_mrl(&self, mrl: &str) -> Option<MlMedia> {
            self.media
                .iter()
                .find(|m| m.files.iter().any(|f| f.mrl.as_deref() == Some(mrl)))
                .cloned()
        }

        fn get_folder(&self, folder_id: i64) -> Option<MlFolder> {
            self.folders.iter().find(|f| f.id == folder_id).cloned()
        }

        fn get_album(&self, album_id: i64) -> Option<MlAlbum> {
            self.albums.iter().find(|a| a.id == album_id).cloned()
        }

        fn get_artist(&self, _artist_id: i64) -> Option<MlArtist> {
            None
        }

        fn get_genre(&self, _genre_id: i64) -> Option<MlGenre> {
            None
        }

        fn get_playlist(&self, _playlist_id: i64) -> Option<MlPlaylist> {
            None
        }

        fn list_video_media(&self, _params: &MlQueryParams) -> Option<Vec<MlMedia>> {
            Some(self.media.iter().filter(|m| m.media_type == MlMediaType::Video).cloned().collect())
        }

        fn list_audio_media(&self, _params: &MlQueryParams) -> Option<Vec<MlMedia>> {
            Some(self.media.iter().filter(|m| m.media_type == MlMediaType::Audio).cloned().collect())
        }

        fn list_folders(&self, _params: &MlQueryParams) -> Option<Vec<MlFolder>> {
            Some(self.folders.clone())
        }

        fn list_folders_by_type(
            &self,
            _params: &MlQueryParams,
            _media_type: MlMediaType,
        ) -> Option<Vec<MlFolder>> {
            Some(self.folders.clone())
        }

        fn list_shows(&self, _params: &MlQueryParams) -> Option<Vec<MlShow>> {
            Some(Vec::new())
        }

        fn list_albums(&self, _params: &MlQueryParams) -> Option<Vec<MlAlbum>> {
            Some(self.albums.clone())
        }

        fn list_artist_albums(&self, _params: &MlQueryParams, _artist_id: i64) -> Option<Vec<MlAlbum>> {
            Some(Vec::new())
        }

        fn list_genre_albums(&self, _params: &MlQueryParams, _genre_id: i64) -> Option<Vec<MlAlbum>> {
            Some(Vec::new())
        }

        fn list_artists(&self, _params: &MlQueryParams, _include_all: bool) -> Option<Vec<MlArtist>> {
            Some(Vec::new())
        }

        fn list_genre_artists(&self, _params: &MlQueryParams, _genre_id: i64) -> Option<Vec<MlArtist>> {
            Some(Vec::new())
        }

        fn list_genres(&self, _params: &MlQueryParams) -> Option<Vec<MlGenre>> {
            Some(Vec::new())
        }

        fn list_playlists(&self, _params: &MlQueryParams, _include_all: bool) -> Option<Vec<MlPlaylist>> {
            Some(Vec::new())
        }

        fn list_album_tracks(&self, _params: &MlQueryParams, _album_id: i64) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn list_artist_tracks(&self, _params: &MlQueryParams, _artist_id: i64) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn list_genre_tracks(&self, _params: &MlQueryParams, _genre_id: i64) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn list_playlist_media(
            &self,
            _params: &MlQueryParams,
            _playlist_id: i64,
        ) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn reload_folder(&mut self, _mrl: Option<&str>) -> VlcResult<()> {
            self.reloaded = true;
            Ok(())
        }

        fn list_history(
            &self,
            _params: &MlQueryParams,
            _history_type: MlHistoryType,
        ) -> Option<Vec<MlMedia>> {
            Some(self.media.clone())
        }

        fn list_video_history(&self, _params: &MlQueryParams) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn list_audio_history(&self, _params: &MlQueryParams) -> Option<Vec<MlMedia>> {
            Some(Vec::new())
        }

        fn list_media_bookmarks(
            &self,
            _params: &MlQueryParams,
            media_id: i64,
        ) -> Option<Vec<MlBookmark>> {
            Some(self.bookmarks.iter().filter(|b| b.media_id == media_id).cloned().collect())
        }
    }

    #[test]
    fn push_media_computes_quality_channels_and_subtype() {
        let mut media = MlMedia {
            id: 42,
            media_type: MlMediaType::Video,
            subtype: MlMediaSubtypeData::Movie(MlMovie {
                summary: Some("A film".into()),
                imdb_id: None,
            }),
            title: Some("Sample".into()),
            filename: Some("sample.mkv".into()),
            duration: 90_000,
            playcount: 3,
            progress: 0.5,
            is_favorite: true,
            last_played_date: 1_700_000_000,
            files: vec![MlFile {
                mrl: Some("file:///sample.mkv".into()),
                file_type: MlFileType::Main,
                ..MlFile::default()
            }],
            tracks: vec![
                MlMediaTrack {
                    kind: MlTrackKind::Audio(MlAudioTrack { nb_channels: 6, sample_rate: 48000 }),
                    ..MlMediaTrack::default()
                },
                MlMediaTrack {
                    kind: MlTrackKind::Video(MlVideoTrack {
                        width: 1920,
                        height: 1080,
                        ..MlVideoTrack::default()
                    }),
                    ..MlMediaTrack::default()
                },
            ],
            ..MlMedia::default()
        };
        media.thumbnails[MlThumbnailSize::Small as usize] = MlThumbnail {
            mrl: Some("file:///thumb.jpg".into()),
            status: MlThumbnailStatus::Available,
        };

        let tbl = ml_push_media(&media);
        assert_eq!(tbl.get_field("id"), &LuaValue::Integer(42));
        assert_eq!(tbl.get_field("subType"), &LuaValue::String("movie".into()));
        assert_eq!(tbl.get_field("mrl"), &LuaValue::String("file:///sample.mkv".into()));
        assert_eq!(tbl.get_field("quality"), &LuaValue::String("1080p".into()));
        assert_eq!(tbl.get_field("nbChannels"), &LuaValue::Integer(6));
        assert_eq!(tbl.get_field("hasThumbnail"), &LuaValue::Bool(true));
    }

    #[test]
    fn assign_params_reads_table_and_enforces_public_only() {
        let mut p_tbl = LuaTable::new();
        p_tbl.set_bool("favorite_only", true);
        p_tbl.set_int("limit", 25);
        p_tbl.set_int("offset", 5);
        p_tbl.set_bool("desc", true);
        p_tbl.set_int("sort", MlSortingCriteria::Duration as i64);
        p_tbl.set_opt_str("pattern", Some("jazz"));

        let params = ml_assign_params(&[LuaValue::Table(p_tbl)], 1);
        assert!(params.public_only);
        assert!(params.favorite_only);
        assert_eq!(params.nb_results, 25);
        assert_eq!(params.offset, 5);
        assert!(params.desc);
        assert_eq!(params.sort, MlSortingCriteria::Duration);
        assert_eq!(params.pattern.as_deref(), Some("jazz"));

        let defaults = ml_assign_params(&[], 1);
        assert_eq!(defaults, MlQueryParams::create());
    }

    #[test]
    fn luaopen_ml_registers_all_functions_and_dispatches() {
        let mut vlc = LuaTable::new();
        luaopen_ml(&mut vlc);
        let ml_tbl = vlc.get_field("ml").as_table().expect("ml table registered");
        assert_eq!(ml_tbl.fields.len(), VLCLUA_ML_REG.len());
        assert_eq!(ml_tbl.get_field("media_bookmarks"), &LuaValue::Function("media_bookmarks"));

        let mut backend = MockMl {
            bookmarks: vec![MlBookmark {
                media_id: 7,
                time: 12_345,
                name: Some("Intro".into()),
                description: Some("Opening scene".into()),
            }],
            ..MockMl::default()
        };

        let res = ml_dispatch(&mut backend, "media_bookmarks", &[LuaValue::Nil, LuaValue::Integer(7)])
            .expect("bookmarks dispatch");
        let arr = res[0].as_table().expect("list table");
        let bm = arr.raw_get_i(1).as_table().expect("first bookmark");
        assert_eq!(bm.get_field("mediaid"), &LuaValue::Integer(7));
        assert_eq!(bm.get_field("time"), &LuaValue::Integer(12_345));
        assert_eq!(bm.get_field("name"), &LuaValue::String("Intro".into()));

        let reload_res = ml_dispatch(&mut backend, "reload", &[]).expect("reload");
        assert!(reload_res.is_empty());
        assert!(backend.reloaded);
    }

    #[test]
    fn thumbnail_lookup_returns_empty_when_missing() {
        let mut backend = MockMl {
            media: vec![MlMedia { id: 9, ..MlMedia::default() }],
            ..MockMl::default()
        };
        let missing = ml_dispatch(&mut backend, "media_thumbnail", &[LuaValue::Integer(9)])
            .expect("no error on missing thumbnail");
        assert!(missing.is_empty());

        let err = ml_dispatch(&mut backend, "media_thumbnail", &[]);
        assert!(err.is_err());
    }
}
