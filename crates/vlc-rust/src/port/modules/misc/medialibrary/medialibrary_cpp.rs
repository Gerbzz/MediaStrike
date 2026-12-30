//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/medialibrary.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/medialibrary/medialibrary.cpp` (and associated declarations from
//!   `modules/misc/medialibrary/medialibrary.h` and `include/vlc_media_library.h`)
//! - Copyright © 2008-2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use crate::prelude::{VLC_TICK_INVALID, VlcError, VlcMeta, VlcResult, VlcTick};

/// Upstream module metadata (`vlc_module_begin` ... `vlc_module_end`).
pub const ML_MODULE_SHORTNAME: &str = "media library";
pub const ML_MODULE_DESCRIPTION: &str = "Organize your media";
pub const ML_MODULE_CAPABILITY: &str = "medialibrary";
pub const ML_MODULE_SCORE: i32 = 100;

pub const ML_FOLDER_TEXT: &str = "Folders discovered by the media library";
pub const ML_FOLDER_LONGTEXT: &str = "Semicolon separated list of folders to discover media from";
pub const ML_VERBOSE_TEXT: &str = "Extra verbose media library logs";
pub const ML_NETWORK_DISCOVERY_TEXT: &str = "Discover network shares";

pub const ML_OPT_VERBOSE: &str = "ml-verbose";
pub const ML_OPT_NETWORK_DISCOVERY: &str = "ml-network-discovery";

pub const ML_DIR_NAME: &str = "ml";
pub const ML_DB_FILE: &str = "ml.db";
pub const ML_STORAGE_DIR: &str = "mlstorage";

/// Module configuration matching the VLC options registered in `medialibrary.cpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlModuleConfig {
    pub verbose: bool,
    pub network_discovery: bool,
    pub user_data_dir: String,
    pub discovery_folders: Vec<String>,
}

impl Default for MlModuleConfig {
    fn default() -> Self {
        Self {
            verbose: false,
            network_discovery: true,
            user_data_dir: String::new(),
            discovery_folders: Vec::new(),
        }
    }
}

/// Resolved filesystem layout built in `MediaLibrary::create`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlSetupPaths {
    pub ml_dir: String,
    pub db_path: String,
    pub ml_folder_path: String,
}

impl MlSetupPaths {
    /// Mirrors `MediaLibrary::create` path construction:
    /// `<user_data_dir>/ml/`, `<user_data_dir>/ml/ml.db`, `<user_data_dir>/ml/mlstorage/`.
    pub fn from_user_data_dir(user_data_dir: &str) -> VlcResult<Self> {
        if user_data_dir.is_empty() {
            return Err(VlcError::InvalidArg("user_data_dir cannot be empty".to_string()));
        }
        let base = user_data_dir.trim_end_matches(['/', '\\']);
        let ml_dir = format!("{base}/{ML_DIR_NAME}/");
        let db_path = format!("{ml_dir}{ML_DB_FILE}");
        let ml_folder_path = format!("{ml_dir}{ML_STORAGE_DIR}/");
        Ok(Self {
            ml_dir,
            db_path,
            ml_folder_path,
        })
    }
}

/// Log severity matching `medialibrary::LogLevel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MlLogLevel {
    Debug,
    Info,
    Warning,
    Error,
    Verbose,
}

/// Logger interface matching `Logger : public medialibrary::ILogger`.
pub trait MlLogger: Send + Sync {
    fn error(&self, msg: &str);
    fn warning(&self, msg: &str);
    fn info(&self, msg: &str);
    fn debug(&self, msg: &str);
    fn verbose(&self, msg: &str);
}

/// Default in-memory VLC logger capturing messages filtered by `MlLogLevel`.
#[derive(Debug, Default)]
pub struct VlcLogger {
    min_level: MlLogLevel,
    entries: Mutex<Vec<(MlLogLevel, String)>>,
}

impl Default for MlLogLevel {
    fn default() -> Self {
        Self::Warning
    }
}

impl VlcLogger {
    pub fn new(min_level: MlLogLevel) -> Self {
        Self {
            min_level,
            entries: Mutex::new(Vec::new()),
        }
    }

    pub fn from_verbose(verbose: bool) -> Self {
        let level = if verbose {
            MlLogLevel::Debug
        } else {
            MlLogLevel::Warning
        };
        Self::new(level)
    }

    pub fn min_level(&self) -> MlLogLevel {
        self.min_level
    }

    pub fn entries(&self) -> Vec<(MlLogLevel, String)> {
        self.entries.lock().map(|g| g.clone()).unwrap_or_default()
    }

    fn record(&self, level: MlLogLevel, msg: &str) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.push((level, msg.to_string()));
        }
    }
}

impl MlLogger for VlcLogger {
    fn error(&self, msg: &str) {
        self.record(MlLogLevel::Error, msg);
    }

    fn warning(&self, msg: &str) {
        self.record(MlLogLevel::Warning, msg);
    }

    fn info(&self, msg: &str) {
        self.record(MlLogLevel::Info, msg);
    }

    fn debug(&self, msg: &str) {
        self.record(MlLogLevel::Debug, msg);
    }

    fn verbose(&self, msg: &str) {
        self.record(MlLogLevel::Verbose, msg);
    }
}

/// `vlc_ml_media_type_t` / `medialibrary::IMedia::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

impl TryFrom<i32> for VlcMlMediaType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Unknown),
            1 => Ok(Self::Video),
            2 => Ok(Self::Audio),
            _ => Err(VlcError::InvalidArg(format!("unknown media type: {value}"))),
        }
    }
}

/// `vlc_ml_media_subtype_t` / `medialibrary::IMedia::SubType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// `vlc_ml_file_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

/// `medialibrary::IFile::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlFileType {
    Main,
    Part,
    Soundtrack,
    Subtitles,
    Playlist,
}

/// `vlc_ml_thumbnail_size_t` / `medialibrary::ThumbnailSizeType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// `vlc_ml_thumbnail_status_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// `vlc_ml_history_type_t` / `medialibrary::HistoryType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlHistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

impl TryFrom<i32> for VlcMlHistoryType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Global),
            1 => Ok(Self::Local),
            2 => Ok(Self::Network),
            _ => Err(VlcError::InvalidArg(format!("unknown history type: {value}"))),
        }
    }
}

/// `vlc_ml_playlist_type_t` / `medialibrary::PlaylistType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlPlaylistType {
    #[default]
    All = 0,
    Audio = 1,
    Video = 2,
    AudioOnly = 3,
    VideoOnly = 4,
}

impl TryFrom<i32> for VlcMlPlaylistType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::All),
            1 => Ok(Self::Audio),
            2 => Ok(Self::Video),
            3 => Ok(Self::AudioOnly),
            4 => Ok(Self::VideoOnly),
            _ => Err(VlcError::InvalidArg(format!("unknown playlist type: {value}"))),
        }
    }
}

/// `vlc_ml_parent_type`.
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

/// `vlc_ml_sorting_criteria_t` / `medialibrary::SortingCriteria`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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
    Filename = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

impl TryFrom<i32> for VlcMlSortingCriteria {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::Alpha),
            2 => Ok(Self::Duration),
            3 => Ok(Self::InsertionDate),
            4 => Ok(Self::LastModificationDate),
            5 => Ok(Self::ReleaseDate),
            6 => Ok(Self::FileSize),
            7 => Ok(Self::Artist),
            8 => Ok(Self::PlayCount),
            9 => Ok(Self::Album),
            10 => Ok(Self::Filename),
            11 => Ok(Self::TrackNumber),
            12 => Ok(Self::Rating),
            13 => Ok(Self::TrackNumberAlbumReleaseYear),
            _ => Err(VlcError::InvalidArg(format!("unknown sorting criteria: {value}"))),
        }
    }
}

/// `medialibrary::ArtistIncluded`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlArtistIncluded {
    All,
    AlbumArtistOnly,
}

/// `enum vlc_ml_playback_state` / `medialibrary::IMedia::MetadataType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(i32)]
pub enum VlcMlPlaybackState {
    Rating = 0,
    Speed = 1,
    Title = 2,
    Chapter = 3,
    Program = 4,
    VideoTrack = 5,
    AspectRatio = 6,
    Zoom = 7,
    Crop = 8,
    Deinterlace = 9,
    VideoFilter = 10,
    AudioTrack = 11,
    Gain = 12,
    AudioDelay = 13,
    SubtitleTrack = 14,
    SubtitleDelay = 15,
    ApplicationSpecific = 16,
}

impl TryFrom<i32> for VlcMlPlaybackState {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Rating),
            1 => Ok(Self::Speed),
            2 => Ok(Self::Title),
            3 => Ok(Self::Chapter),
            4 => Ok(Self::Program),
            5 => Ok(Self::VideoTrack),
            6 => Ok(Self::AspectRatio),
            7 => Ok(Self::Zoom),
            8 => Ok(Self::Crop),
            9 => Ok(Self::Deinterlace),
            10 => Ok(Self::VideoFilter),
            11 => Ok(Self::AudioTrack),
            12 => Ok(Self::Gain),
            13 => Ok(Self::AudioDelay),
            14 => Ok(Self::SubtitleTrack),
            15 => Ok(Self::SubtitleDelay),
            16 => Ok(Self::ApplicationSpecific),
            _ => Err(VlcError::InvalidArg(format!("unknown playback state: {value}"))),
        }
    }
}

/// `medialibrary::InitializeResult`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlInitializeResult {
    Success,
    AlreadyInitialized,
    Failed,
    DbBusy,
    DbReset,
    DbCorrupted,
    DbMigrationFailed,
    DbSchemaMismatch,
    DbForeignKeyViolation,
}

/// User choice when `MediaLibrary::Init` encounters database corruption.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlCorruptionDecision {
    Ignore,
    Recover,
    Recreate,
}

/// `vlc_ml_thumbnail_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// `vlc_ml_movie_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

/// `vlc_ml_show_episode_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

/// Album-track union arm in `vlc_ml_media_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// Tagged representation of the `vlc_ml_media_t` subtype union.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcMlMediaSubtypeData {
    #[default]
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack(VlcMlAlbumTrack),
}

/// `vlc_ml_file_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// `vlc_ml_track_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Specific track parameters matching `vlc_ml_media_track_t` union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcMlTrackDetails {
    Audio {
        nb_channels: u32,
        sample_rate: u32,
    },
    Video {
        height: u32,
        width: u32,
        sar_num: u32,
        sar_den: u32,
        fps_num: u32,
        fps_den: u32,
    },
    Subtitle {
        encoding: Option<String>,
    },
    Unknown,
}

/// `vlc_ml_media_track_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlMediaTrack {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub details: VlcMlTrackDetails,
}

/// `vlc_ml_label_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlLabel {
    pub id: i64,
    pub name: String,
}

/// `vlc_ml_media_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubType,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: String,
    pub filename: String,
    pub thumbnails: [VlcMlThumbnail; 2],
    pub is_favorite: bool,
    pub is_public: bool,
    pub subtype_data: VlcMlMediaSubtypeData,
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: 0,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubType::Unknown,
            files: Vec::new(),
            tracks: Vec::new(),
            year: 0,
            duration_ms: 0,
            playcount: 0,
            progress: 0.0,
            last_played_date: 0,
            title: String::new(),
            filename: String::new(),
            thumbnails: [VlcMlThumbnail::default(), VlcMlThumbnail::default()],
            is_favorite: false,
            is_public: true,
            subtype_data: VlcMlMediaSubtypeData::None,
        }
    }
}

/// `vlc_ml_artist_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
    pub shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; 2],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// `vlc_ml_album_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; 2],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// `vlc_ml_genre_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: String,
    pub nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; 2],
    pub is_favorite: bool,
}

/// `vlc_ml_show_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: String,
    pub summary: Option<String>,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: Option<String>,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

/// `vlc_ml_group_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
    pub duration_ms: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

/// `vlc_ml_playlist_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: String,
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
    pub duration_ms: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

/// `vlc_ml_folder_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: String,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// `vlc_ml_bookmark_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Pure-Rust representation of an `input_item_t` returned by `VLC_ML_GET_INPUT_ITEM*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlInputItem {
    pub media_id: i64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMlInputItem {
    pub fn from_media(media: &VlcMlMedia) -> Self {
        let uri = media
            .files
            .iter()
            .find(|f| f.file_type == VlcMlFileType::Main)
            .or_else(|| media.files.first())
            .map(|f| f.mrl.clone())
            .unwrap_or_default();
        let mut meta = VlcMeta::new();
        if !media.title.is_empty() {
            meta.set("title", media.title.clone());
        }
        let duration = if media.duration_ms > 0 {
            media.duration_ms.saturating_mul(1_000)
        } else {
            VLC_TICK_INVALID
        };
        Self {
            media_id: media.id,
            uri,
            name: media.title.clone(),
            duration,
            meta,
        }
    }
}

/// `vlc_ml_playback_states_all`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlPlaybackStatesAll {
    pub rate: f32,
    pub zoom: f32,
    pub current_title: i32,
    pub current_video_track: Option<String>,
    pub current_audio_track: Option<String>,
    pub current_subtitle_track: Option<String>,
    pub aspect_ratio: Option<String>,
    pub crop: Option<String>,
    pub deinterlace: Option<String>,
    pub video_filter: Option<String>,
}

impl Default for VlcMlPlaybackStatesAll {
    fn default() -> Self {
        Self {
            rate: 0.0,
            zoom: -1.0,
            current_title: -1,
            current_video_track: None,
            current_audio_track: None,
            current_subtitle_track: None,
            aspect_ratio: None,
            crop: None,
            deinterlace: None,
            video_filter: None,
        }
    }
}

/// `vlc_ml_query_params_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Events emitted by `MediaLibrary` (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded(VlcMlMedia),
    MediaUpdated(i64),
    MediaDeleted(i64),
    ArtistAdded(VlcMlArtist),
    ArtistUpdated(i64),
    ArtistDeleted(i64),
    AlbumAdded(VlcMlAlbum),
    AlbumUpdated(i64),
    AlbumDeleted(i64),
    GroupAdded(VlcMlGroup),
    GroupUpdated(i64),
    GroupDeleted(i64),
    PlaylistAdded(VlcMlPlaylist),
    PlaylistUpdated(i64),
    PlaylistDeleted(i64),
    GenreAdded(VlcMlGenre),
    GenreUpdated(i64),
    GenreDeleted(i64),
    BookmarksAdded(VlcMlBookmark),
    BookmarksUpdated(i64),
    BookmarksDeleted(i64),
    FolderAdded(VlcMlFolder),
    FolderUpdated(i64),
    FolderDeleted(i64),
    DiscoveryStarted,
    DiscoveryProgress {
        entry_point: String,
    },
    DiscoveryCompleted,
    DiscoveryFailed {
        entry_point: String,
    },
    EntryPointAdded {
        entry_point: String,
        success: bool,
    },
    EntryPointRemoved {
        entry_point: String,
        success: bool,
    },
    EntryPointBanned {
        entry_point: String,
        success: bool,
    },
    EntryPointUnbanned {
        entry_point: String,
        success: bool,
    },
    ParsingProgressUpdated {
        percent: u8,
    },
    BackgroundIdleChanged {
        idle: bool,
    },
    MediaThumbnailGenerated {
        media: VlcMlMedia,
        size: VlcMlThumbnailSize,
        success: bool,
    },
    HistoryChanged {
        history_type: VlcMlHistoryType,
    },
    RescanStarted,
    FavoritesChanged {
        entity_id: i64,
        entity_type: VlcMlParentType,
        favorite: bool,
    },
}

/// Sink receiving `VlcMlEvent` notifications (`ml->cbs->pf_send_event`).
pub trait MlEventSink: Send + Sync {
    fn send_event(&self, event: VlcMlEvent);
}

/// Thread-safe event recorder useful for tests and host integrations.
#[derive(Debug, Default)]
pub struct CollectingEventSink {
    events: Mutex<Vec<VlcMlEvent>>,
}

impl CollectingEventSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn drain(&self) -> Vec<VlcMlEvent> {
        self.events
            .lock()
            .map(|mut guard| std::mem::take(&mut *guard))
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> Vec<VlcMlEvent> {
        self.events.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl MlEventSink for CollectingEventSink {
    fn send_event(&self, event: VlcMlEvent) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(event);
        }
    }
}

/// Dialog prompt handler matching `vlc_dialog_wait_question` in `MediaLibrary::Init`.
pub trait MlDialogHandler: Send + Sync {
    fn ask_corrupted_db(&self, title: &str, text: &str) -> MlCorruptionDecision;
}

/// Default non-interactive dialog handler (ignores corruption unless overridden).
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultMlDialogHandler {
    pub decision: MlCorruptionDecision,
}

impl Default for MlCorruptionDecision {
    fn default() -> Self {
        Self::Ignore
    }
}

impl MlDialogHandler for DefaultMlDialogHandler {
    fn ask_corrupted_db(&self, _title: &str, _text: &str) -> MlCorruptionDecision {
        self.decision
    }
}

/// Control commands (`enum vlc_ml_control`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControl {
    AddFolder { mrl: String },
    RemoveFolder { mrl: String },
    BanFolder { mrl: String },
    UnbanFolder { mrl: String },
    IsIndexed { mrl: String },
    ReloadFolder { mrl: Option<String> },
    SetFolderPublic { mrl: String },
    SetFolderPrivate { mrl: String },
    PauseBackground,
    ResumeBackground,
    ClearHistory { history_type: VlcMlHistoryType },
    ClearHistoryByMediaType { media_type: VlcMlMediaType },
    NewExternalMedia { mrl: String },
    NewStream { mrl: String },
    RemoveStream { media_id: i64 },
    MediaGenerateThumbnail {
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    },
    MediaUpdateProgress { media_id: i64, position: f64 },
    MediaGetPlaybackState {
        media_id: i64,
        state: VlcMlPlaybackState,
    },
    MediaSetPlaybackState {
        media_id: i64,
        state: VlcMlPlaybackState,
        value: Option<String>,
    },
    MediaGetAllPlaybackStates { media_id: i64 },
    MediaSetAllPlaybackStates {
        media_id: i64,
        states: VlcMlPlaybackStatesAll,
    },
    MediaSetThumbnail {
        media_id: i64,
        mrl: String,
        size: VlcMlThumbnailSize,
    },
    MediaSetGenreThumbnail {
        genre_id: i64,
        mrl: String,
        size: VlcMlThumbnailSize,
    },
    MediaAddExternalMrl {
        media_id: i64,
        mrl: String,
        file_type: VlcMlFileType,
    },
    MediaSetType {
        media_id: i64,
        media_type: VlcMlMediaType,
    },
    MediaSetPlayed { media_id: i64, played: bool },
    MediaSetFavorite { media_id: i64, favorite: bool },
    MediaAddLabel { media_id: i64, label: String },
    MediaRemoveLabel { media_id: i64, label: String },
    MediaAddBookmark { media_id: i64, time: i64 },
    MediaRemoveBookmark { media_id: i64, time: i64 },
    MediaRemoveAllBookmarks { media_id: i64 },
    MediaUpdateBookmark {
        media_id: i64,
        time: i64,
        name: Option<String>,
        description: Option<String>,
    },
    PlaylistCreate { name: String },
    PlaylistDelete { playlist_id: i64 },
    PlaylistAppend {
        playlist_id: i64,
        media_ids: Vec<i64>,
    },
    PlaylistInsert {
        playlist_id: i64,
        media_ids: Vec<i64>,
        position: u32,
    },
    PlaylistMove {
        playlist_id: i64,
        from: u32,
        to: u32,
        count: u32,
    },
    PlaylistRemove {
        playlist_id: i64,
        position: u32,
        count: u32,
    },
    PlaylistRename { playlist_id: i64, name: String },
    FolderSetFavorite { mrl: String, favorite: bool },
    ArtistSetFavorite { artist_id: i64, favorite: bool },
    AlbumSetFavorite { album_id: i64, favorite: bool },
    GenreSetFavorite { genre_id: i64, favorite: bool },
    PlaylistSetFavorite { playlist_id: i64, favorite: bool },
}

/// Output produced by `MediaLibrary::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControlResult {
    Unit,
    Bool(bool),
    Media(VlcMlMedia),
    Playlist(VlcMlPlaylist),
    PlaybackState(Option<String>),
    AllPlaybackStates(VlcMlPlaybackStatesAll),
}

/// List / count queries (`enum vlc_ml_list_queries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcMlListQuery {
    ListMedia,
    CountMedia,
    ListVideos,
    CountVideos,
    ListMovies,
    CountMovies,
    ListAudios,
    CountAudios,
    ListAlbums,
    CountAlbums,
    ListGenres,
    CountGenres,
    ListArtists { include_all: bool },
    CountArtists { include_all: bool },
    ListShows,
    CountShows,
    ListShowEpisodes { show_id: i64 },
    CountShowEpisodes { show_id: i64 },
    ListGroups,
    CountGroups,
    ListGroupMedia { group_id: i64 },
    CountGroupMedia { group_id: i64 },
    ListFolders,
    CountFolders,
    ListFoldersByType { media_type: VlcMlMediaType },
    CountFoldersByType { media_type: VlcMlMediaType },
    ListFolderMedia { folder_id: i64 },
    CountFolderMedia { folder_id: i64 },
    ListSubfolders { folder_id: i64 },
    CountSubfolders { folder_id: i64 },
    ListPlaylists { playlist_type: VlcMlPlaylistType },
    CountPlaylists { playlist_type: VlcMlPlaylistType },
    ListPlaylistMedia { playlist_id: i64 },
    CountPlaylistMedia { playlist_id: i64 },
    ListHistory { history_type: VlcMlHistoryType },
    CountHistory { history_type: VlcMlHistoryType },
    ListVideoHistory,
    CountVideoHistory,
    ListAudioHistory,
    CountAudioHistory,
    ListEntryPoints { banned: bool },
    CountEntryPoints { banned: bool },
    ListAlbumTracks { album_id: i64 },
    CountAlbumTracks { album_id: i64 },
    ListAlbumArtists { album_id: i64 },
    CountAlbumArtists { album_id: i64 },
    ListArtistAlbums { artist_id: i64 },
    CountArtistAlbums { artist_id: i64 },
    ListArtistTracks { artist_id: i64 },
    CountArtistTracks { artist_id: i64 },
    ListGenreArtists { genre_id: i64 },
    CountGenreArtists { genre_id: i64 },
    ListGenreTracks { genre_id: i64 },
    CountGenreTracks { genre_id: i64 },
    ListGenreAlbums { genre_id: i64 },
    CountGenreAlbums { genre_id: i64 },
    ListMediaLabels { media_id: i64 },
    CountMediaLabels { media_id: i64 },
    ListMediaBookmarks { media_id: i64 },
    ListFavoriteMedia,
    CountFavoriteMedia,
    ListFavoriteVideos,
    CountFavoriteVideos,
    ListFavoriteAudios,
    CountFavoriteAudios,
    ListFavoriteAlbums,
    CountFavoriteAlbums,
    ListFavoriteArtists,
    CountFavoriteArtists,
    ListFavoriteGenres,
    CountFavoriteGenres,
    ListFavoritePlaylists,
    CountFavoritePlaylists,
    ListFavoriteFolders,
    CountFavoriteFolders,
    ListMediaOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    CountMediaOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    ListVideoOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    CountVideoOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    ListAudioOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    CountAudioOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    ListArtistsOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    CountArtistsOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    ListAlbumsOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
    CountAlbumsOf {
        parent_type: VlcMlParentType,
        parent_id: i64,
    },
}

/// Child-query abstraction passed to `filter_list_children_query`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlChildListKind {
    ListMediaOf,
    CountMediaOf,
    ListVideoOf,
    CountVideoOf,
    ListAudioOf,
    CountAudioOf,
    ListArtistsOf,
    CountArtistsOf,
    ListAlbumsOf,
    CountAlbumsOf,
}

/// Resolved target produced by `MediaLibrary::filter_list_children_query`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlResolvedChildQuery {
    ListAlbumTracks,
    CountAlbumTracks,
    ListArtistTracks,
    CountArtistTracks,
    ListShowEpisodes,
    CountShowEpisodes,
    ListGenreTracks,
    CountGenreTracks,
    ListGroupMedia,
    CountGroupMedia,
    ListFolderMedia,
    CountFolderMedia,
    ListPlaylistMedia,
    CountPlaylistMedia,
    ListArtistAlbums,
    CountArtistAlbums,
    ListGenreAlbums,
    CountGenreAlbums,
    ListAlbumArtists,
    CountAlbumArtists,
    ListGenreArtists,
    CountGenreArtists,
}

/// Result returned by `MediaLibrary::list`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlListResult {
    Count(usize),
    Media(Vec<VlcMlMedia>),
    Albums(Vec<VlcMlAlbum>),
    Artists(Vec<VlcMlArtist>),
    Genres(Vec<VlcMlGenre>),
    Shows(Vec<VlcMlShow>),
    Groups(Vec<VlcMlGroup>),
    Folders(Vec<VlcMlFolder>),
    Playlists(Vec<VlcMlPlaylist>),
    Labels(Vec<VlcMlLabel>),
    Bookmarks(Vec<VlcMlBookmark>),
}

/// Get queries (`enum vlc_ml_get_queries`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcMlGetQuery {
    Media(i64),
    MediaByMrl(String),
    InputItem(i64),
    InputItemByMrl(String),
    Album(i64),
    Artist(i64),
    Genre(i64),
    Show(i64),
    Group(i64),
    Playlist(i64),
    Folder(i64),
}

/// Result returned by `MediaLibrary::get`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlGetResult {
    Media(Option<VlcMlMedia>),
    InputItem(Option<VlcMlInputItem>),
    Album(Option<VlcMlAlbum>),
    Artist(Option<VlcMlArtist>),
    Genre(Option<VlcMlGenre>),
    Show(Option<VlcMlShow>),
    Group(Option<VlcMlGroup>),
    Playlist(Option<VlcMlPlaylist>),
    Folder(Option<VlcMlFolder>),
}

/// Pagination helper matching `query->items( nbItems, offset )`.
pub fn paginate_items<T: Clone>(items: &[T], nb_items: u32, offset: u32) -> Vec<T> {
    let start = (offset as usize).min(items.len());
    let slice = &items[start..];
    if nb_items == 0 {
        slice.to_vec()
    } else {
        slice.iter().take(nb_items as usize).cloned().collect()
    }
}

/// Trait representing the underlying `medialibrary::IMediaLibrary` engine.
pub trait MlBackend: Send + Sync {
    fn initialize(&self) -> MlInitializeResult;
    fn clear_database(&self, restore_playlists: bool) -> VlcResult<()>;
    fn register_thumbnailer(&self) -> VlcResult<()>;
    fn set_discover_network_enabled(&self, enabled: bool);

    fn discover(&self, mrl: &str) -> VlcResult<()>;
    fn remove_root(&self, mrl: &str) -> VlcResult<()>;
    fn ban_folder(&self, mrl: &str) -> VlcResult<()>;
    fn unban_folder(&self, mrl: &str) -> VlcResult<()>;
    fn is_indexed(&self, mrl: &str) -> bool;
    fn reload(&self, mrl: Option<&str>) -> VlcResult<()>;
    fn set_folder_public(&self, mrl: &str, is_public: bool) -> VlcResult<()>;
    fn folder_by_mrl(&self, mrl: &str) -> Option<VlcMlFolder>;
    fn folder_set_favorite(&self, mrl: &str, favorite: bool) -> Option<i64>;

    fn pause_background_operations(&self);
    fn resume_background_operations(&self);
    fn clear_history(&self, history_type: VlcMlHistoryType) -> VlcResult<()>;
    fn clear_history_by_media_type(&self, media_type: VlcMlMediaType) -> bool;

    fn add_external_media(&self, mrl: &str, duration_ms: i64) -> Option<VlcMlMedia>;
    fn add_stream(&self, mrl: &str) -> Option<VlcMlMedia>;
    fn remove_external_media(&self, media_id: i64) -> bool;
    fn request_thumbnail(
        &self,
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    ) -> bool;

    fn media(&self, id: i64) -> Option<VlcMlMedia>;
    fn media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia>;
    fn set_media_last_position(&self, media_id: i64, position: f64) -> bool;
    fn media_metadata_map(&self, media_id: i64) -> Option<BTreeMap<VlcMlPlaybackState, String>>;
    fn media_metadata_get(&self, media_id: i64, key: VlcMlPlaybackState) -> Option<Option<String>>;
    fn media_metadata_set(
        &self,
        media_id: i64,
        key: VlcMlPlaybackState,
        value: Option<&str>,
    ) -> bool;
    fn media_metadata_set_many(
        &self,
        media_id: i64,
        values: BTreeMap<VlcMlPlaybackState, String>,
    ) -> bool;
    fn media_set_thumbnail(
        &self,
        media_id: i64,
        mrl: &str,
        size: VlcMlThumbnailSize,
        generate_persisted: bool,
    ) -> bool;
    fn genre_set_thumbnail(
        &self,
        genre_id: i64,
        mrl: &str,
        size: VlcMlThumbnailSize,
    ) -> bool;
    fn media_add_external_mrl(&self, media_id: i64, mrl: &str, file_type: MlFileType) -> bool;
    fn media_set_type(&self, media_id: i64, media_type: VlcMlMediaType) -> bool;
    fn media_set_played(&self, media_id: i64, played: bool) -> bool;
    fn media_set_favorite(&self, media_id: i64, favorite: bool) -> bool;
    fn media_add_label(&self, media_id: i64, label: &str) -> bool;
    fn media_remove_label(&self, media_id: i64, label: &str) -> bool;
    fn media_add_bookmark(&self, media_id: i64, time: i64) -> bool;
    fn media_remove_bookmark(&self, media_id: i64, time: i64) -> bool;
    fn media_remove_all_bookmarks(&self, media_id: i64) -> bool;
    fn media_update_bookmark(
        &self,
        media_id: i64,
        time: i64,
        name: Option<&str>,
        description: Option<&str>,
    ) -> bool;

    fn create_playlist(&self, name: &str) -> Option<VlcMlPlaylist>;
    fn delete_playlist(&self, playlist_id: i64) -> bool;
    fn playlist_append(&self, playlist_id: i64, media_ids: &[i64]) -> bool;
    fn playlist_insert(&self, playlist_id: i64, media_ids: &[i64], position: u32) -> bool;
    fn playlist_move(&self, playlist_id: i64, from: u32, to: u32, count: u32) -> bool;
    fn playlist_remove(&self, playlist_id: i64, position: u32, count: u32) -> bool;
    fn playlist_rename(&self, playlist_id: i64, name: &str) -> bool;

    fn artist_set_favorite(&self, artist_id: i64, favorite: bool) -> bool;
    fn album_set_favorite(&self, album_id: i64, favorite: bool) -> bool;
    fn genre_set_favorite(&self, genre_id: i64, favorite: bool) -> bool;
    fn playlist_set_favorite(&self, playlist_id: i64, favorite: bool) -> bool;

    fn get_album(&self, id: i64) -> Option<VlcMlAlbum>;
    fn get_artist(&self, id: i64) -> Option<VlcMlArtist>;
    fn get_genre(&self, id: i64) -> Option<VlcMlGenre>;
    fn get_show(&self, id: i64) -> Option<VlcMlShow>;
    fn get_group(&self, id: i64) -> Option<VlcMlGroup>;
    fn get_playlist(&self, id: i64) -> Option<VlcMlPlaylist>;
    fn get_folder(&self, id: i64) -> Option<VlcMlFolder>;

    fn list_media(
        &self,
        media_type: Option<VlcMlMediaType>,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia>;
    fn list_albums(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlAlbum>;
    fn list_genres(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlGenre>;
    fn list_artists(
        &self,
        included: MlArtistIncluded,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlArtist>;
    fn list_shows(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlShow>;
    fn list_show_episodes(
        &self,
        show_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_groups(
        &self,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlGroup>;
    fn list_group_media(
        &self,
        group_id: i64,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_folders(
        &self,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlFolder>;
    fn list_folder_media(
        &self,
        folder_id: i64,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_subfolders(&self, folder_id: i64) -> Option<Vec<VlcMlFolder>>;
    fn list_entry_points(&self, banned: bool, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlFolder>;
    fn list_playlists(
        &self,
        playlist_type: VlcMlPlaylistType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlPlaylist>;
    fn list_playlist_media(
        &self,
        playlist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_history(
        &self,
        history_type: VlcMlHistoryType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia>;
    fn list_media_history(
        &self,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia>;
    fn list_album_tracks(
        &self,
        album_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_album_artists(
        &self,
        album_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlArtist>>;
    fn list_artist_albums(
        &self,
        artist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlAlbum>>;
    fn list_artist_tracks(
        &self,
        artist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_genre_artists(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlArtist>>;
    fn list_genre_tracks(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>>;
    fn list_genre_albums(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlAlbum>>;
    fn list_media_labels(&self, media_id: i64) -> Option<Vec<VlcMlLabel>>;
    fn list_media_bookmarks(
        &self,
        media_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlBookmark>>;
}

#[derive(Debug)]
struct InMemoryState {
    init_result: MlInitializeResult,
    initialized: bool,
    discover_network_enabled: bool,
    background_paused: bool,
    next_id: i64,
    media: BTreeMap<i64, VlcMlMedia>,
    media_metadata: HashMap<i64, BTreeMap<VlcMlPlaybackState, String>>,
    media_labels: HashMap<i64, Vec<VlcMlLabel>>,
    media_bookmarks: HashMap<i64, Vec<VlcMlBookmark>>,
    albums: BTreeMap<i64, VlcMlAlbum>,
    artists: BTreeMap<i64, VlcMlArtist>,
    genres: BTreeMap<i64, VlcMlGenre>,
    shows: BTreeMap<i64, VlcMlShow>,
    groups: BTreeMap<i64, VlcMlGroup>,
    folders: BTreeMap<i64, VlcMlFolder>,
    subfolders: HashMap<i64, Vec<i64>>,
    playlists: BTreeMap<i64, VlcMlPlaylist>,
    playlist_items: HashMap<i64, Vec<i64>>,
    history: Vec<i64>,
    roots: BTreeSet<String>,
    banned_roots: BTreeSet<String>,
}

impl Default for InMemoryState {
    fn default() -> Self {
        Self {
            init_result: MlInitializeResult::Success,
            initialized: false,
            discover_network_enabled: true,
            background_paused: false,
            next_id: 1,
            media: BTreeMap::new(),
            media_metadata: HashMap::new(),
            media_labels: HashMap::new(),
            media_bookmarks: HashMap::new(),
            albums: BTreeMap::new(),
            artists: BTreeMap::new(),
            genres: BTreeMap::new(),
            shows: BTreeMap::new(),
            groups: BTreeMap::new(),
            folders: BTreeMap::new(),
            subfolders: HashMap::new(),
            playlists: BTreeMap::new(),
            playlist_items: HashMap::new(),
            history: Vec::new(),
            roots: BTreeSet::new(),
            banned_roots: BTreeSet::new(),
        }
    }
}

/// Self-contained in-memory `MlBackend` useful for unit testing and offline embedding.
#[derive(Debug, Default)]
pub struct InMemoryMlBackend {
    state: Mutex<InMemoryState>,
}

impl InMemoryMlBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_init_result(init_result: MlInitializeResult) -> Self {
        let state = InMemoryState {
            init_result,
            ..InMemoryState::default()
        };
        Self {
            state: Mutex::new(state),
        }
    }

    pub fn insert_media(&self, mut media: VlcMlMedia) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if media.id == 0 {
            media.id = s.next_id;
            s.next_id += 1;
        } else if media.id >= s.next_id {
            s.next_id = media.id + 1;
        }
        let id = media.id;
        s.media.insert(id, media);
        id
    }

    pub fn insert_album(&self, mut album: VlcMlAlbum) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if album.id == 0 {
            album.id = s.next_id;
            s.next_id += 1;
        }
        let id = album.id;
        s.albums.insert(id, album);
        id
    }

    pub fn insert_artist(&self, mut artist: VlcMlArtist) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if artist.id == 0 {
            artist.id = s.next_id;
            s.next_id += 1;
        }
        let id = artist.id;
        s.artists.insert(id, artist);
        id
    }

    pub fn insert_genre(&self, mut genre: VlcMlGenre) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if genre.id == 0 {
            genre.id = s.next_id;
            s.next_id += 1;
        }
        let id = genre.id;
        s.genres.insert(id, genre);
        id
    }

    pub fn insert_show(&self, mut show: VlcMlShow) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if show.id == 0 {
            show.id = s.next_id;
            s.next_id += 1;
        }
        let id = show.id;
        s.shows.insert(id, show);
        id
    }

    pub fn insert_folder(&self, mut folder: VlcMlFolder) -> i64 {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if folder.id == 0 {
            folder.id = s.next_id;
            s.next_id += 1;
        }
        let id = folder.id;
        s.folders.insert(id, folder);
        id
    }

    pub fn set_init_result(&self, result: MlInitializeResult) {
        if let Ok(mut s) = self.state.lock() {
            s.init_result = result;
        }
    }

    pub fn discover_network_enabled(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.discover_network_enabled)
            .unwrap_or(false)
    }

    pub fn is_background_paused(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.background_paused)
            .unwrap_or(false)
    }

    fn matches_pattern(haystack: &str, params: Option<&VlcMlQueryParams>) -> bool {
        match params.and_then(|p| p.pattern.as_deref()) {
            Some(pat) if !pat.is_empty() => {
                haystack.to_ascii_lowercase().contains(&pat.to_ascii_lowercase())
            }
            _ => true,
        }
    }

    fn filter_media_slice(
        items: impl Iterator<Item = VlcMlMedia>,
        media_type: Option<VlcMlMediaType>,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia> {
        let fav_only = params.is_some_and(|p| p.favorite_only);
        let pub_only = params.is_some_and(|p| p.public_only);
        let mut out: Vec<VlcMlMedia> = items
            .filter(|m| media_type.is_none_or(|t| t == VlcMlMediaType::Unknown || m.media_type == t))
            .filter(|m| !fav_only || m.is_favorite)
            .filter(|m| !pub_only || m.is_public)
            .filter(|m| Self::matches_pattern(&m.title, params))
            .collect();
        if params.is_some_and(|p| p.sort == VlcMlSortingCriteria::Alpha) {
            out.sort_by(|a, b| a.title.cmp(&b.title));
        } else if params.is_some_and(|p| p.sort == VlcMlSortingCriteria::Duration) {
            out.sort_by_key(|m| m.duration_ms);
        }
        if params.is_some_and(|p| p.desc) {
            out.reverse();
        }
        out
    }
}

impl MlBackend for InMemoryMlBackend {
    fn initialize(&self) -> MlInitializeResult {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if s.initialized {
            return MlInitializeResult::AlreadyInitialized;
        }
        let res = s.init_result;
        if matches!(res, MlInitializeResult::Success | MlInitializeResult::DbReset) {
            s.initialized = true;
        }
        res
    }

    fn clear_database(&self, restore_playlists: bool) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.media.clear();
        s.media_metadata.clear();
        s.media_labels.clear();
        s.media_bookmarks.clear();
        s.history.clear();
        if !restore_playlists {
            s.playlists.clear();
            s.playlist_items.clear();
        }
        s.init_result = MlInitializeResult::Success;
        s.initialized = true;
        Ok(())
    }

    fn register_thumbnailer(&self) -> VlcResult<()> {
        Ok(())
    }

    fn set_discover_network_enabled(&self, enabled: bool) {
        if let Ok(mut s) = self.state.lock() {
            s.discover_network_enabled = enabled;
        }
    }

    fn discover(&self, mrl: &str) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.banned_roots.remove(mrl);
        s.roots.insert(mrl.to_string());
        if !s.folders.values().any(|f| f.mrl.as_deref() == Some(mrl)) {
            let id = s.next_id;
            s.next_id += 1;
            s.folders.insert(
                id,
                VlcMlFolder {
                    id,
                    name: mrl.rsplit('/').next().unwrap_or(mrl).to_string(),
                    mrl: Some(mrl.to_string()),
                    present: true,
                    banned: false,
                    ..VlcMlFolder::default()
                },
            );
        }
        Ok(())
    }

    fn remove_root(&self, mrl: &str) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.roots.remove(mrl);
        s.banned_roots.remove(mrl);
        Ok(())
    }

    fn ban_folder(&self, mrl: &str) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.roots.remove(mrl);
        s.banned_roots.insert(mrl.to_string());
        for f in s.folders.values_mut() {
            if f.mrl.as_deref() == Some(mrl) {
                f.banned = true;
            }
        }
        Ok(())
    }

    fn unban_folder(&self, mrl: &str) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.banned_roots.remove(mrl);
        s.roots.insert(mrl.to_string());
        for f in s.folders.values_mut() {
            if f.mrl.as_deref() == Some(mrl) {
                f.banned = false;
            }
        }
        Ok(())
    }

    fn is_indexed(&self, mrl: &str) -> bool {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.roots.iter().any(|r| mrl.starts_with(r))
            || s.media
                .values()
                .any(|m| m.files.iter().any(|f| f.mrl == mrl))
    }

    fn reload(&self, _mrl: Option<&str>) -> VlcResult<()> {
        Ok(())
    }

    fn set_folder_public(&self, _mrl: &str, _is_public: bool) -> VlcResult<()> {
        Ok(())
    }

    fn folder_by_mrl(&self, mrl: &str) -> Option<VlcMlFolder> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.folders
            .values()
            .find(|f| f.mrl.as_deref() == Some(mrl))
            .cloned()
    }

    fn folder_set_favorite(&self, mrl: &str, favorite: bool) -> Option<i64> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let folder = s
            .folders
            .values_mut()
            .find(|f| f.mrl.as_deref() == Some(mrl))?;
        folder.is_favorite = favorite;
        Some(folder.id)
    }

    fn pause_background_operations(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.background_paused = true;
        }
    }

    fn resume_background_operations(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.background_paused = false;
        }
    }

    fn clear_history(&self, history_type: VlcMlHistoryType) -> VlcResult<()> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        match history_type {
            VlcMlHistoryType::Global => s.history.clear(),
            VlcMlHistoryType::Local => {
                let ids: BTreeSet<i64> = s
                    .media
                    .values()
                    .filter(|m| m.files.iter().any(|f| !f.external))
                    .map(|m| m.id)
                    .collect();
                s.history.retain(|id| !ids.contains(id));
            }
            VlcMlHistoryType::Network => {
                let ids: BTreeSet<i64> = s
                    .media
                    .values()
                    .filter(|m| m.files.iter().any(|f| f.external))
                    .map(|m| m.id)
                    .collect();
                s.history.retain(|id| !ids.contains(id));
            }
        }
        Ok(())
    }

    fn clear_history_by_media_type(&self, media_type: VlcMlMediaType) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let matching: BTreeSet<i64> = s
            .media
            .values()
            .filter(|m| m.media_type == media_type)
            .map(|m| m.id)
            .collect();
        s.history.retain(|id| !matching.contains(id));
        true
    }

    fn add_external_media(&self, mrl: &str, duration_ms: i64) -> Option<VlcMlMedia> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let id = s.next_id;
        s.next_id += 1;
        let filename = mrl.rsplit('/').next().unwrap_or(mrl).to_string();
        let media = VlcMlMedia {
            id,
            title: filename.clone(),
            filename,
            duration_ms,
            files: vec![VlcMlFile {
                mrl: mrl.to_string(),
                size: 0,
                last_modification_date: 0,
                file_type: VlcMlFileType::Main,
                external: true,
                removable: false,
                present: true,
            }],
            ..VlcMlMedia::default()
        };
        s.media.insert(id, media.clone());
        Some(media)
    }

    fn add_stream(&self, mrl: &str) -> Option<VlcMlMedia> {
        self.add_external_media(mrl, -1)
    }

    fn remove_external_media(&self, media_id: i64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.history.retain(|&id| id != media_id);
        s.media.remove(&media_id).is_some()
    }

    fn request_thumbnail(
        &self,
        media_id: i64,
        size: VlcMlThumbnailSize,
        _width: u32,
        _height: u32,
        _position: f64,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        let idx = match size {
            VlcMlThumbnailSize::Small => 0,
            VlcMlThumbnailSize::Banner => 1,
        };
        media.thumbnails[idx].status = VlcMlThumbnailStatus::Available;
        true
    }

    fn media(&self, id: i64) -> Option<VlcMlMedia> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.media.get(&id).cloned()
    }

    fn media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.media
            .values()
            .find(|m| m.files.iter().any(|f| f.mrl == mrl))
            .cloned()
    }

    fn set_media_last_position(&self, media_id: i64, position: f64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        if !(0.0..=1.0).contains(&position) {
            return false;
        }
        media.progress = position;
        true
    }

    fn media_metadata_map(&self, media_id: i64) -> Option<BTreeMap<VlcMlPlaybackState, String>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return None;
        }
        Some(s.media_metadata.get(&media_id).cloned().unwrap_or_default())
    }

    fn media_metadata_get(&self, media_id: i64, key: VlcMlPlaybackState) -> Option<Option<String>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return None;
        }
        Some(s.media_metadata.get(&media_id).and_then(|m| m.get(&key).cloned()))
    }

    fn media_metadata_set(
        &self,
        media_id: i64,
        key: VlcMlPlaybackState,
        value: Option<&str>,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return false;
        }
        let map = s.media_metadata.entry(media_id).or_default();
        match value {
            Some(v) => {
                map.insert(key, v.to_string());
            }
            None => {
                map.remove(&key);
            }
        }
        true
    }

    fn media_metadata_set_many(
        &self,
        media_id: i64,
        values: BTreeMap<VlcMlPlaybackState, String>,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return false;
        }
        let map = s.media_metadata.entry(media_id).or_default();
        for (k, v) in values {
            map.insert(k, v);
        }
        true
    }

    fn media_set_thumbnail(
        &self,
        media_id: i64,
        mrl: &str,
        size: VlcMlThumbnailSize,
        _generate_persisted: bool,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        let idx = match size {
            VlcMlThumbnailSize::Small => 0,
            VlcMlThumbnailSize::Banner => 1,
        };
        media.thumbnails[idx] = VlcMlThumbnail {
            mrl: Some(mrl.to_string()),
            status: VlcMlThumbnailStatus::Available,
        };
        true
    }

    fn genre_set_thumbnail(
        &self,
        genre_id: i64,
        mrl: &str,
        size: VlcMlThumbnailSize,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(genre) = s.genres.get_mut(&genre_id) else {
            return false;
        };
        let idx = match size {
            VlcMlThumbnailSize::Small => 0,
            VlcMlThumbnailSize::Banner => 1,
        };
        genre.thumbnails[idx] = VlcMlThumbnail {
            mrl: Some(mrl.to_string()),
            status: VlcMlThumbnailStatus::Available,
        };
        true
    }

    fn media_add_external_mrl(&self, media_id: i64, mrl: &str, file_type: MlFileType) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        let vlc_type = match file_type {
            MlFileType::Main => VlcMlFileType::Main,
            MlFileType::Part => VlcMlFileType::Part,
            MlFileType::Soundtrack => VlcMlFileType::Soundtrack,
            MlFileType::Subtitles => VlcMlFileType::Subtitle,
            MlFileType::Playlist => VlcMlFileType::Playlist,
        };
        media.files.push(VlcMlFile {
            mrl: mrl.to_string(),
            size: 0,
            last_modification_date: 0,
            file_type: vlc_type,
            external: true,
            removable: false,
            present: true,
        });
        true
    }

    fn media_set_type(&self, media_id: i64, media_type: VlcMlMediaType) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        media.media_type = media_type;
        true
    }

    fn media_set_played(&self, media_id: i64, played: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        if played {
            media.playcount = media.playcount.saturating_add(1);
            if !s.history.contains(&media_id) {
                s.history.push(media_id);
            }
        } else {
            s.history.retain(|&id| id != media_id);
        }
        true
    }

    fn media_set_favorite(&self, media_id: i64, favorite: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        media.is_favorite = favorite;
        true
    }

    fn media_add_label(&self, media_id: i64, label: &str) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return false;
        }
        let next_id = s.next_id;
        s.next_id += 1;
        let labels = s.media_labels.entry(media_id).or_default();
        if !labels.iter().any(|l| l.name == label) {
            labels.push(VlcMlLabel {
                id: next_id,
                name: label.to_string(),
            });
        }
        true
    }

    fn media_remove_label(&self, media_id: i64, label: &str) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(labels) = s.media_labels.get_mut(&media_id) else {
            return false;
        };
        let prev = labels.len();
        labels.retain(|l| l.name != label);
        labels.len() < prev
    }

    fn media_add_bookmark(&self, media_id: i64, time: i64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return false;
        }
        let list = s.media_bookmarks.entry(media_id).or_default();
        if !list.iter().any(|b| b.time == time) {
            list.push(VlcMlBookmark {
                media_id,
                time,
                name: None,
                description: None,
            });
        }
        true
    }

    fn media_remove_bookmark(&self, media_id: i64, time: i64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(list) = s.media_bookmarks.get_mut(&media_id) else {
            return false;
        };
        let prev = list.len();
        list.retain(|b| b.time != time);
        list.len() < prev
    }

    fn media_remove_all_bookmarks(&self, media_id: i64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return false;
        }
        s.media_bookmarks.remove(&media_id);
        true
    }

    fn media_update_bookmark(
        &self,
        media_id: i64,
        time: i64,
        name: Option<&str>,
        description: Option<&str>,
    ) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(list) = s.media_bookmarks.get_mut(&media_id) else {
            return false;
        };
        let Some(bm) = list.iter_mut().find(|b| b.time == time) else {
            return false;
        };
        if let Some(n) = name {
            bm.name = Some(n.to_string());
        }
        if let Some(d) = description {
            bm.description = Some(d.to_string());
        }
        name.is_some() || description.is_some()
    }

    fn create_playlist(&self, name: &str) -> Option<VlcMlPlaylist> {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let id = s.next_id;
        s.next_id += 1;
        let playlist = VlcMlPlaylist {
            id,
            name: name.to_string(),
            ..VlcMlPlaylist::default()
        };
        s.playlists.insert(id, playlist.clone());
        s.playlist_items.insert(id, Vec::new());
        Some(playlist)
    }

    fn delete_playlist(&self, playlist_id: i64) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.playlist_items.remove(&playlist_id);
        s.playlists.remove(&playlist_id).is_some()
    }

    fn playlist_append(&self, playlist_id: i64, media_ids: &[i64]) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.playlists.contains_key(&playlist_id) {
            return false;
        }
        let items = s.playlist_items.entry(playlist_id).or_default();
        items.extend_from_slice(media_ids);
        let len = items.len() as u32;
        if let Some(pl) = s.playlists.get_mut(&playlist_id) {
            pl.nb_media = len;
        }
        true
    }

    fn playlist_insert(&self, playlist_id: i64, media_ids: &[i64], position: u32) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.playlists.contains_key(&playlist_id) {
            return false;
        }
        let items = s.playlist_items.entry(playlist_id).or_default();
        let pos = position as usize;
        if pos > items.len() {
            return false;
        }
        items.splice(pos..pos, media_ids.iter().copied());
        let len = items.len() as u32;
        if let Some(pl) = s.playlists.get_mut(&playlist_id) {
            pl.nb_media = len;
        }
        true
    }

    fn playlist_move(&self, playlist_id: i64, from: u32, to: u32, count: u32) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(items) = s.playlist_items.get_mut(&playlist_id) else {
            return false;
        };
        let from_idx = from as usize;
        let cnt = count as usize;
        if cnt == 0 || from_idx.saturating_add(cnt) > items.len() {
            return false;
        }
        let moved: Vec<i64> = items.drain(from_idx..from_idx + cnt).collect();
        let insert_idx = (to as usize).min(items.len());
        items.splice(insert_idx..insert_idx, moved);
        true
    }

    fn playlist_remove(&self, playlist_id: i64, position: u32, count: u32) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(items) = s.playlist_items.get_mut(&playlist_id) else {
            return false;
        };
        let pos = position as usize;
        let cnt = count as usize;
        if cnt == 0 || pos.saturating_add(cnt) > items.len() {
            return false;
        }
        items.drain(pos..pos + cnt);
        let len = items.len() as u32;
        if let Some(pl) = s.playlists.get_mut(&playlist_id) {
            pl.nb_media = len;
        }
        true
    }

    fn playlist_rename(&self, playlist_id: i64, name: &str) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(pl) = s.playlists.get_mut(&playlist_id) else {
            return false;
        };
        pl.name = name.to_string();
        true
    }

    fn artist_set_favorite(&self, artist_id: i64, favorite: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(a) = s.artists.get_mut(&artist_id) else {
            return false;
        };
        a.is_favorite = favorite;
        true
    }

    fn album_set_favorite(&self, album_id: i64, favorite: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(a) = s.albums.get_mut(&album_id) else {
            return false;
        };
        a.is_favorite = favorite;
        true
    }

    fn genre_set_favorite(&self, genre_id: i64, favorite: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(g) = s.genres.get_mut(&genre_id) else {
            return false;
        };
        g.is_favorite = favorite;
        true
    }

    fn playlist_set_favorite(&self, playlist_id: i64, favorite: bool) -> bool {
        let mut s = self.state.lock().expect("in-memory backend mutex poisoned");
        let Some(p) = s.playlists.get_mut(&playlist_id) else {
            return false;
        };
        p.is_favorite = favorite;
        true
    }

    fn get_album(&self, id: i64) -> Option<VlcMlAlbum> {
        self.state.lock().ok()?.albums.get(&id).cloned()
    }

    fn get_artist(&self, id: i64) -> Option<VlcMlArtist> {
        self.state.lock().ok()?.artists.get(&id).cloned()
    }

    fn get_genre(&self, id: i64) -> Option<VlcMlGenre> {
        self.state.lock().ok()?.genres.get(&id).cloned()
    }

    fn get_show(&self, id: i64) -> Option<VlcMlShow> {
        self.state.lock().ok()?.shows.get(&id).cloned()
    }

    fn get_group(&self, id: i64) -> Option<VlcMlGroup> {
        self.state.lock().ok()?.groups.get(&id).cloned()
    }

    fn get_playlist(&self, id: i64) -> Option<VlcMlPlaylist> {
        self.state.lock().ok()?.playlists.get(&id).cloned()
    }

    fn get_folder(&self, id: i64) -> Option<VlcMlFolder> {
        self.state.lock().ok()?.folders.get(&id).cloned()
    }

    fn list_media(
        &self,
        media_type: Option<VlcMlMediaType>,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        Self::filter_media_slice(s.media.values().cloned(), media_type, params)
    }

    fn list_albums(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlAlbum> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let fav_only = params.is_some_and(|p| p.favorite_only);
        s.albums
            .values()
            .filter(|a| !fav_only || a.is_favorite)
            .filter(|a| Self::matches_pattern(&a.title, params))
            .cloned()
            .collect()
    }

    fn list_genres(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlGenre> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let fav_only = params.is_some_and(|p| p.favorite_only);
        s.genres
            .values()
            .filter(|g| !fav_only || g.is_favorite)
            .filter(|g| Self::matches_pattern(&g.name, params))
            .cloned()
            .collect()
    }

    fn list_artists(
        &self,
        included: MlArtistIncluded,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlArtist> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let fav_only = params.is_some_and(|p| p.favorite_only);
        s.artists
            .values()
            .filter(|a| included == MlArtistIncluded::All || a.nb_album > 0)
            .filter(|a| !fav_only || a.is_favorite)
            .filter(|a| Self::matches_pattern(&a.name, params))
            .cloned()
            .collect()
    }

    fn list_shows(&self, params: Option<&VlcMlQueryParams>) -> Vec<VlcMlShow> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.shows
            .values()
            .filter(|sh| Self::matches_pattern(&sh.name, params))
            .cloned()
            .collect()
    }

    fn list_show_episodes(
        &self,
        show_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.shows.contains_key(&show_id) {
            return None;
        }
        let items = s
            .media
            .values()
            .filter(|m| m.subtype == VlcMlMediaSubType::ShowEpisode)
            .cloned();
        Some(Self::filter_media_slice(items, None, params))
    }

    fn list_groups(
        &self,
        _media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlGroup> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        s.groups
            .values()
            .filter(|g| Self::matches_pattern(&g.name, params))
            .cloned()
            .collect()
    }

    fn list_group_media(
        &self,
        group_id: i64,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.groups.contains_key(&group_id) {
            return None;
        }
        Some(Self::filter_media_slice(
            s.media.values().cloned(),
            Some(media_type),
            params,
        ))
    }

    fn list_folders(
        &self,
        _media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlFolder> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let fav_only = params.is_some_and(|p| p.favorite_only);
        s.folders
            .values()
            .filter(|f| !fav_only || f.is_favorite)
            .filter(|f| Self::matches_pattern(&f.name, params))
            .cloned()
            .collect()
    }

    fn list_folder_media(
        &self,
        folder_id: i64,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let folder = s.folders.get(&folder_id)?;
        let prefix = folder.mrl.as_deref().unwrap_or("");
        let items = s
            .media
            .values()
            .filter(|m| {
                prefix.is_empty()
                    || m.files.iter().any(|f| f.mrl.starts_with(prefix))
            })
            .cloned();
        Some(Self::filter_media_slice(items, Some(media_type), params))
    }

    fn list_subfolders(&self, folder_id: i64) -> Option<Vec<VlcMlFolder>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.folders.contains_key(&folder_id) {
            return None;
        }
        let ids = s.subfolders.get(&folder_id).cloned().unwrap_or_default();
        Some(
            ids.into_iter()
                .filter_map(|id| s.folders.get(&id).cloned())
                .collect(),
        )
    }

    fn list_entry_points(&self, banned: bool, _params: Option<&VlcMlQueryParams>) -> Vec<VlcMlFolder> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let set = if banned { &s.banned_roots } else { &s.roots };
        set.iter()
            .map(|mrl| {
                s.folders
                    .values()
                    .find(|f| f.mrl.as_deref() == Some(mrl.as_str()))
                    .cloned()
                    .unwrap_or_else(|| VlcMlFolder {
                        name: mrl.clone(),
                        mrl: Some(mrl.clone()),
                        banned,
                        present: true,
                        ..VlcMlFolder::default()
                    })
            })
            .collect()
    }

    fn list_playlists(
        &self,
        _playlist_type: VlcMlPlaylistType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlPlaylist> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let fav_only = params.is_some_and(|p| p.favorite_only);
        s.playlists
            .values()
            .filter(|p| !fav_only || p.is_favorite)
            .filter(|p| Self::matches_pattern(&p.name, params))
            .cloned()
            .collect()
    }

    fn list_playlist_media(
        &self,
        playlist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.playlists.contains_key(&playlist_id) {
            return None;
        }
        let ids = s.playlist_items.get(&playlist_id).cloned().unwrap_or_default();
        let items = ids.into_iter().filter_map(|id| s.media.get(&id).cloned());
        Some(Self::filter_media_slice(items, None, params))
    }

    fn list_history(
        &self,
        history_type: VlcMlHistoryType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let items = s.history.iter().filter_map(|id| s.media.get(id)).filter(|m| {
            match history_type {
                VlcMlHistoryType::Global => true,
                VlcMlHistoryType::Local => m.files.iter().any(|f| !f.external),
                VlcMlHistoryType::Network => m.files.iter().any(|f| f.external),
            }
        });
        Self::filter_media_slice(items.cloned(), None, params)
    }

    fn list_media_history(
        &self,
        media_type: VlcMlMediaType,
        params: Option<&VlcMlQueryParams>,
    ) -> Vec<VlcMlMedia> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let items = s
            .history
            .iter()
            .filter_map(|id| s.media.get(id))
            .cloned();
        Self::filter_media_slice(items, Some(media_type), params)
    }

    fn list_album_tracks(
        &self,
        album_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.albums.contains_key(&album_id) {
            return None;
        }
        let items = s
            .media
            .values()
            .filter(|m| {
                matches!(
                    &m.subtype_data,
                    VlcMlMediaSubtypeData::AlbumTrack(tr) if tr.album_id == album_id
                )
            })
            .cloned();
        Some(Self::filter_media_slice(items, None, params))
    }

    fn list_album_artists(
        &self,
        album_id: i64,
        _params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlArtist>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        let album = s.albums.get(&album_id)?;
        let mut out = Vec::new();
        if let Some(artist) = s.artists.get(&album.artist_id) {
            out.push(artist.clone());
        }
        Some(out)
    }

    fn list_artist_albums(
        &self,
        artist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlAlbum>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.artists.contains_key(&artist_id) {
            return None;
        }
        Some(
            s.albums
                .values()
                .filter(|a| a.artist_id == artist_id)
                .filter(|a| Self::matches_pattern(&a.title, params))
                .cloned()
                .collect(),
        )
    }

    fn list_artist_tracks(
        &self,
        artist_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.artists.contains_key(&artist_id) {
            return None;
        }
        let items = s
            .media
            .values()
            .filter(|m| {
                matches!(
                    &m.subtype_data,
                    VlcMlMediaSubtypeData::AlbumTrack(tr) if tr.artist_id == artist_id
                )
            })
            .cloned();
        Some(Self::filter_media_slice(items, None, params))
    }

    fn list_genre_artists(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlArtist>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.genres.contains_key(&genre_id) {
            return None;
        }
        let artist_ids: BTreeSet<i64> = s
            .media
            .values()
            .filter_map(|m| match &m.subtype_data {
                VlcMlMediaSubtypeData::AlbumTrack(tr) if tr.genre_id == genre_id => {
                    Some(tr.artist_id)
                }
                _ => None,
            })
            .collect();
        Some(
            artist_ids
                .into_iter()
                .filter_map(|id| s.artists.get(&id).cloned())
                .filter(|a| Self::matches_pattern(&a.name, params))
                .collect(),
        )
    }

    fn list_genre_tracks(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlMedia>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.genres.contains_key(&genre_id) {
            return None;
        }
        let items = s
            .media
            .values()
            .filter(|m| {
                matches!(
                    &m.subtype_data,
                    VlcMlMediaSubtypeData::AlbumTrack(tr) if tr.genre_id == genre_id
                )
            })
            .cloned();
        Some(Self::filter_media_slice(items, None, params))
    }

    fn list_genre_albums(
        &self,
        genre_id: i64,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlAlbum>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.genres.contains_key(&genre_id) {
            return None;
        }
        let album_ids: BTreeSet<i64> = s
            .media
            .values()
            .filter_map(|m| match &m.subtype_data {
                VlcMlMediaSubtypeData::AlbumTrack(tr) if tr.genre_id == genre_id => {
                    Some(tr.album_id)
                }
                _ => None,
            })
            .collect();
        Some(
            album_ids
                .into_iter()
                .filter_map(|id| s.albums.get(&id).cloned())
                .filter(|a| Self::matches_pattern(&a.title, params))
                .collect(),
        )
    }

    fn list_media_labels(&self, media_id: i64) -> Option<Vec<VlcMlLabel>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return None;
        }
        Some(s.media_labels.get(&media_id).cloned().unwrap_or_default())
    }

    fn list_media_bookmarks(
        &self,
        media_id: i64,
        _params: Option<&VlcMlQueryParams>,
    ) -> Option<Vec<VlcMlBookmark>> {
        let s = self.state.lock().expect("in-memory backend mutex poisoned");
        if !s.media.contains_key(&media_id) {
            return None;
        }
        Some(s.media_bookmarks.get(&media_id).cloned().unwrap_or_default())
    }
}

/// Core `MediaLibrary` controller ported from `modules/misc/medialibrary/medialibrary.cpp`.
pub struct MediaLibrary<B, E, D, L>
where
    B: MlBackend,
    E: MlEventSink,
    D: MlDialogHandler,
    L: MlLogger,
{
    backend: Arc<B>,
    events: Arc<E>,
    dialog: Arc<D>,
    logger: Arc<L>,
    config: MlModuleConfig,
    paths: MlSetupPaths,
    initialized: Mutex<bool>,
}

impl<B, E, D, L> MediaLibrary<B, E, D, L>
where
    B: MlBackend,
    E: MlEventSink,
    D: MlDialogHandler,
    L: MlLogger,
{
    /// Mirrors `MediaLibrary::create( vlc_medialibrary_module_t* )`.
    pub fn create(
        config: MlModuleConfig,
        backend: Arc<B>,
        events: Arc<E>,
        dialog: Arc<D>,
        logger: Arc<L>,
    ) -> VlcResult<Self> {
        let paths = MlSetupPaths::from_user_data_dir(&config.user_data_dir)?;
        logger.debug(&format!(
            "Opening medialibrary from {}, db at {}",
            paths.db_path, paths.ml_folder_path
        ));
        Ok(Self {
            backend,
            events,
            dialog,
            logger,
            config,
            paths,
            initialized: Mutex::new(false),
        })
    }

    pub fn paths(&self) -> &MlSetupPaths {
        &self.paths
    }

    pub fn config(&self) -> &MlModuleConfig {
        &self.config
    }

    /// Mirrors `MediaLibrary::Init()`.
    pub fn init(&self) -> VlcResult<bool> {
        let mut initialized = self
            .initialized
            .lock()
            .map_err(|_| VlcError::Generic("medialibrary mutex poisoned".to_string()))?;
        if *initialized {
            return Ok(true);
        }

        match self.backend.initialize() {
            MlInitializeResult::AlreadyInitialized => return Ok(true),
            MlInitializeResult::Failed => {
                self.logger.error("Medialibrary failed to initialize");
                return Ok(false);
            }
            MlInitializeResult::DbBusy => {
                self.logger.error("Media database is locked");
                return Ok(false);
            }
            MlInitializeResult::DbReset => {
                self.logger.info("Database was reset");
            }
            MlInitializeResult::Success => {
                self.logger.debug("MediaLibrary successfully initialized");
            }
            MlInitializeResult::DbCorrupted
            | MlInitializeResult::DbMigrationFailed
            | MlInitializeResult::DbSchemaMismatch
            | MlInitializeResult::DbForeignKeyViolation => {
                let decision = self.dialog.ask_corrupted_db(
                    "Media database corrupted",
                    "Your media database appears to be corrupted. You can try to \
                     recover it, recreate it entirely, or ignore this error (the \
                     mediacenter will be disabled).",
                );
                match decision {
                    MlCorruptionDecision::Recover => {
                        self.backend.clear_database(true)?;
                    }
                    MlCorruptionDecision::Recreate => {
                        self.backend.clear_database(false)?;
                    }
                    MlCorruptionDecision::Ignore => return Ok(false),
                }
            }
        }

        if let Err(err) = self.backend.register_thumbnailer() {
            self.logger.error(&format!(
                "Failed to provide a thumbnailer module to the medialib: {err}"
            ));
            return Ok(false);
        }

        self.backend
            .set_discover_network_enabled(self.config.network_discovery);

        *initialized = true;
        Ok(true)
    }

    fn requires_init(cmd: &VlcMlControl) -> bool {
        matches!(
            cmd,
            VlcMlControl::AddFolder { .. }
                | VlcMlControl::RemoveFolder { .. }
                | VlcMlControl::BanFolder { .. }
                | VlcMlControl::UnbanFolder { .. }
                | VlcMlControl::ReloadFolder { .. }
                | VlcMlControl::SetFolderPublic { .. }
                | VlcMlControl::SetFolderPrivate { .. }
                | VlcMlControl::ResumeBackground
                | VlcMlControl::NewExternalMedia { .. }
                | VlcMlControl::NewStream { .. }
                | VlcMlControl::RemoveStream { .. }
                | VlcMlControl::MediaGenerateThumbnail { .. }
        )
    }

    /// Mirrors `MediaLibrary::Control( int query, va_list args )`.
    pub fn control(&self, cmd: VlcMlControl) -> VlcResult<VlcMlControlResult> {
        if Self::requires_init(&cmd) && !self.init()? {
            return Err(VlcError::Generic(
                "medialibrary initialization failed".to_string(),
            ));
        }

        match cmd {
            VlcMlControl::AddFolder { mrl } => {
                self.backend.discover(&mrl)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::RemoveFolder { mrl } => {
                self.backend.remove_root(&mrl)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::BanFolder { mrl } => {
                self.backend.ban_folder(&mrl)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::UnbanFolder { mrl } => {
                self.backend.unban_folder(&mrl)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::SetFolderPublic { mrl } => {
                if self.backend.folder_by_mrl(&mrl).is_some() {
                    self.backend.set_folder_public(&mrl, true)?;
                }
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::SetFolderPrivate { mrl } => {
                if self.backend.folder_by_mrl(&mrl).is_some() {
                    self.backend.set_folder_public(&mrl, false)?;
                }
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::IsIndexed { mrl } => {
                Ok(VlcMlControlResult::Bool(self.backend.is_indexed(&mrl)))
            }
            VlcMlControl::ReloadFolder { mrl } => {
                self.backend.reload(mrl.as_deref())?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::PauseBackground => {
                self.backend.pause_background_operations();
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::ResumeBackground => {
                self.backend.resume_background_operations();
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::ClearHistory { history_type } => {
                self.backend.clear_history(history_type)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::ClearHistoryByMediaType { media_type } => {
                match media_type {
                    VlcMlMediaType::Audio | VlcMlMediaType::Video => {}
                    VlcMlMediaType::Unknown => {
                        return Err(VlcError::Generic(
                            "unsupported media type for history clear".to_string(),
                        ));
                    }
                }
                if self.backend.clear_history_by_media_type(media_type) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to clear history by media type".to_string(),
                    ))
                }
            }
            VlcMlControl::NewExternalMedia { mrl } => {
                let media = self
                    .backend
                    .add_external_media(&mrl, -1)
                    .ok_or_else(|| VlcError::Generic("failed to add external media".to_string()))?;
                Ok(VlcMlControlResult::Media(media))
            }
            VlcMlControl::NewStream { mrl } => {
                let media = self
                    .backend
                    .add_stream(&mrl)
                    .ok_or_else(|| VlcError::Generic("failed to add stream".to_string()))?;
                Ok(VlcMlControlResult::Media(media))
            }
            VlcMlControl::RemoveStream { media_id } => {
                if !self.backend.remove_external_media(media_id) {
                    return Err(VlcError::Generic("stream media not found".to_string()));
                }
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::MediaGenerateThumbnail {
                media_id,
                size,
                width,
                height,
                position,
            } => {
                if self
                    .backend
                    .request_thumbnail(media_id, size, width, height, position)
                {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to schedule thumbnail generation".to_string(),
                    ))
                }
            }
            VlcMlControl::MediaSetGenreThumbnail {
                genre_id,
                mrl,
                size,
            } => {
                if self.backend.genre_set_thumbnail(genre_id, &mrl, size) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to set genre thumbnail".to_string(),
                    ))
                }
            }
            VlcMlControl::PlaylistCreate { name } => {
                let playlist = self
                    .backend
                    .create_playlist(&name)
                    .ok_or_else(|| VlcError::Generic("failed to create playlist".to_string()))?;
                Ok(VlcMlControlResult::Playlist(playlist))
            }
            VlcMlControl::PlaylistDelete { playlist_id } => {
                if self.backend.delete_playlist(playlist_id) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to delete playlist".to_string()))
                }
            }
            VlcMlControl::PlaylistAppend {
                playlist_id,
                media_ids,
            } => {
                if media_ids.is_empty() {
                    return Err(VlcError::InvalidArg(
                        "playlist append requires at least one media id".to_string(),
                    ));
                }
                if self.backend.playlist_append(playlist_id, &media_ids) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to append to playlist".to_string()))
                }
            }
            VlcMlControl::PlaylistInsert {
                playlist_id,
                media_ids,
                position,
            } => {
                if media_ids.is_empty() {
                    return Err(VlcError::InvalidArg(
                        "playlist insert requires at least one media id".to_string(),
                    ));
                }
                if self
                    .backend
                    .playlist_insert(playlist_id, &media_ids, position)
                {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to insert into playlist".to_string()))
                }
            }
            VlcMlControl::PlaylistMove {
                playlist_id,
                from,
                to,
                count,
            } => {
                if self.backend.playlist_move(playlist_id, from, to, count) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to move playlist items".to_string(),
                    ))
                }
            }
            VlcMlControl::PlaylistRemove {
                playlist_id,
                position,
                count,
            } => {
                if self.backend.playlist_remove(playlist_id, position, count) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to remove playlist items".to_string(),
                    ))
                }
            }
            VlcMlControl::PlaylistRename { playlist_id, name } => {
                if self.backend.playlist_rename(playlist_id, &name) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to rename playlist".to_string()))
                }
            }
            VlcMlControl::FolderSetFavorite { mrl, favorite } => {
                let folder_id = self
                    .backend
                    .folder_set_favorite(&mrl, favorite)
                    .ok_or_else(|| VlcError::Generic("folder not found".to_string()))?;
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: folder_id,
                    entity_type: VlcMlParentType::Folder,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::ArtistSetFavorite {
                artist_id,
                favorite,
            } => {
                if !self.backend.artist_set_favorite(artist_id, favorite) {
                    return Err(VlcError::Generic("artist not found".to_string()));
                }
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: artist_id,
                    entity_type: VlcMlParentType::Artist,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::AlbumSetFavorite { album_id, favorite } => {
                if !self.backend.album_set_favorite(album_id, favorite) {
                    return Err(VlcError::Generic("album not found".to_string()));
                }
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: album_id,
                    entity_type: VlcMlParentType::Album,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::GenreSetFavorite { genre_id, favorite } => {
                if !self.backend.genre_set_favorite(genre_id, favorite) {
                    return Err(VlcError::Generic("genre not found".to_string()));
                }
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: genre_id,
                    entity_type: VlcMlParentType::Genre,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::PlaylistSetFavorite {
                playlist_id,
                favorite,
            } => {
                if !self.backend.playlist_set_favorite(playlist_id, favorite) {
                    return Err(VlcError::Generic("playlist not found".to_string()));
                }
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: playlist_id,
                    entity_type: VlcMlParentType::Playlist,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            media_cmd => self.control_media(media_cmd),
        }
    }

    /// Mirrors `MediaLibrary::controlMedia`.
    fn control_media(&self, cmd: VlcMlControl) -> VlcResult<VlcMlControlResult> {
        match cmd {
            VlcMlControl::MediaUpdateProgress { media_id, position } => {
                if self.backend.set_media_last_position(media_id, position) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to update media progress".to_string(),
                    ))
                }
            }
            VlcMlControl::MediaGetPlaybackState { media_id, state } => {
                let val = self.get_meta(media_id, state)?;
                Ok(VlcMlControlResult::PlaybackState(val))
            }
            VlcMlControl::MediaSetPlaybackState {
                media_id,
                state,
                value,
            } => {
                self.set_meta(media_id, state, value.as_deref())?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::MediaGetAllPlaybackStates { media_id } => {
                let all = self.get_all_meta(media_id)?;
                Ok(VlcMlControlResult::AllPlaybackStates(all))
            }
            VlcMlControl::MediaSetAllPlaybackStates { media_id, states } => {
                self.set_all_meta(media_id, &states)?;
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::MediaSetThumbnail {
                media_id,
                mrl,
                size,
            } => {
                if self.backend.media(media_id).is_none() {
                    return Err(VlcError::Generic("media not found".to_string()));
                }
                self.backend
                    .media_set_thumbnail(media_id, &mrl, size, false);
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::MediaAddExternalMrl {
                media_id,
                mrl,
                file_type,
            } => {
                let ml_type = match file_type {
                    VlcMlFileType::Unknown | VlcMlFileType::Main | VlcMlFileType::Playlist => {
                        return Err(VlcError::Generic(
                            "external MRL cannot use Unknown, Main, or Playlist type".to_string(),
                        ));
                    }
                    VlcMlFileType::Part => MlFileType::Part,
                    VlcMlFileType::Soundtrack => MlFileType::Soundtrack,
                    VlcMlFileType::Subtitle => MlFileType::Subtitles,
                };
                if self.backend.media_add_external_mrl(media_id, &mrl, ml_type) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to add external MRL".to_string(),
                    ))
                }
            }
            VlcMlControl::MediaSetType {
                media_id,
                media_type,
            } => {
                if self.backend.media_set_type(media_id, media_type) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to set media type".to_string()))
                }
            }
            VlcMlControl::MediaSetPlayed { media_id, played } => {
                if self.backend.media_set_played(media_id, played) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to update media played state".to_string(),
                    ))
                }
            }
            VlcMlControl::MediaSetFavorite { media_id, favorite } => {
                if !self.backend.media_set_favorite(media_id, favorite) {
                    return Err(VlcError::Generic("media not found".to_string()));
                }
                self.events.send_event(VlcMlEvent::FavoritesChanged {
                    entity_id: media_id,
                    entity_type: VlcMlParentType::Unknown,
                    favorite,
                });
                Ok(VlcMlControlResult::Unit)
            }
            VlcMlControl::MediaAddLabel { media_id, label } => {
                if label.is_empty() {
                    return Err(VlcError::InvalidArg("label cannot be empty".to_string()));
                }
                if self.backend.media_add_label(media_id, &label) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to add label".to_string()))
                }
            }
            VlcMlControl::MediaRemoveLabel { media_id, label } => {
                if label.is_empty() {
                    return Err(VlcError::InvalidArg("label cannot be empty".to_string()));
                }
                if self.backend.media_remove_label(media_id, &label) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to remove label".to_string()))
                }
            }
            VlcMlControl::MediaAddBookmark { media_id, time } => {
                if self.backend.media_add_bookmark(media_id, time) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to add bookmark".to_string()))
                }
            }
            VlcMlControl::MediaRemoveBookmark { media_id, time } => {
                if self.backend.media_remove_bookmark(media_id, time) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to remove bookmark".to_string()))
                }
            }
            VlcMlControl::MediaRemoveAllBookmarks { media_id } => {
                if self.backend.media_remove_all_bookmarks(media_id) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic(
                        "failed to remove all bookmarks".to_string(),
                    ))
                }
            }
            VlcMlControl::MediaUpdateBookmark {
                media_id,
                time,
                name,
                description,
            } => {
                if self.backend.media_update_bookmark(
                    media_id,
                    time,
                    name.as_deref(),
                    description.as_deref(),
                ) {
                    Ok(VlcMlControlResult::Unit)
                } else {
                    Err(VlcError::Generic("failed to update bookmark".to_string()))
                }
            }
            _ => Err(VlcError::InvalidArg("unexpected control query".to_string())),
        }
    }

    /// Mirrors `MediaLibrary::getMeta( const IMedia&, int meta, char** )`.
    pub fn get_meta(&self, media_id: i64, state: VlcMlPlaybackState) -> VlcResult<Option<String>> {
        self.backend
            .media_metadata_get(media_id, state)
            .ok_or_else(|| VlcError::Generic("media not found".to_string()))
    }

    /// Mirrors `MediaLibrary::getMeta( const IMedia&, vlc_ml_playback_states_all* )`.
    pub fn get_all_meta(&self, media_id: i64) -> VlcResult<VlcMlPlaybackStatesAll> {
        let map = self
            .backend
            .media_metadata_map(media_id)
            .ok_or_else(|| VlcError::Generic("media not found".to_string()))?;
        let mut res = VlcMlPlaybackStatesAll::default();
        for (key, value) in map {
            match key {
                VlcMlPlaybackState::Speed => {
                    res.rate = value.parse::<f32>().unwrap_or(0.0);
                }
                VlcMlPlaybackState::Title => {
                    res.current_title = value.parse::<i32>().unwrap_or(0);
                }
                VlcMlPlaybackState::VideoTrack => {
                    res.current_video_track = Some(value);
                }
                VlcMlPlaybackState::AspectRatio => {
                    res.aspect_ratio = Some(value);
                }
                VlcMlPlaybackState::Zoom => {
                    res.zoom = value.parse::<f32>().unwrap_or(0.0);
                }
                VlcMlPlaybackState::Crop => {
                    res.crop = Some(value);
                }
                VlcMlPlaybackState::Deinterlace => {
                    res.deinterlace = Some(value);
                }
                VlcMlPlaybackState::VideoFilter => {
                    res.video_filter = Some(value);
                }
                VlcMlPlaybackState::AudioTrack => {
                    res.current_audio_track = Some(value);
                }
                VlcMlPlaybackState::SubtitleTrack => {
                    res.current_subtitle_track = Some(value);
                }
                _ => {}
            }
        }
        Ok(res)
    }

    /// Mirrors `MediaLibrary::setMeta( IMedia&, int meta, const char* value )`.
    pub fn set_meta(
        &self,
        media_id: i64,
        state: VlcMlPlaybackState,
        value: Option<&str>,
    ) -> VlcResult<()> {
        if self.backend.media_metadata_set(media_id, state, value) {
            Ok(())
        } else {
            Err(VlcError::Generic("failed to set media metadata".to_string()))
        }
    }

    /// Mirrors `MediaLibrary::setMeta( IMedia&, const vlc_ml_playback_states_all* )`.
    pub fn set_all_meta(&self, media_id: i64, values: &VlcMlPlaybackStatesAll) -> VlcResult<()> {
        let mut metas = BTreeMap::new();
        if values.rate != 0.0 {
            metas.insert(VlcMlPlaybackState::Speed, values.rate.to_string());
        }
        if values.zoom != 0.0 {
            metas.insert(VlcMlPlaybackState::Zoom, values.zoom.to_string());
        }
        if values.current_title >= 0 {
            metas.insert(VlcMlPlaybackState::Title, values.current_title.to_string());
        }
        if let Some(ref v) = values.aspect_ratio {
            metas.insert(VlcMlPlaybackState::AspectRatio, v.clone());
        }
        if let Some(ref v) = values.crop {
            metas.insert(VlcMlPlaybackState::Crop, v.clone());
        }
        if let Some(ref v) = values.deinterlace {
            metas.insert(VlcMlPlaybackState::Deinterlace, v.clone());
        }
        if let Some(ref v) = values.video_filter {
            metas.insert(VlcMlPlaybackState::VideoFilter, v.clone());
        }
        if let Some(ref v) = values.current_video_track {
            metas.insert(VlcMlPlaybackState::VideoTrack, v.clone());
        }
        if let Some(ref v) = values.current_audio_track {
            metas.insert(VlcMlPlaybackState::AudioTrack, v.clone());
        }
        if let Some(ref v) = values.current_subtitle_track {
            metas.insert(VlcMlPlaybackState::SubtitleTrack, v.clone());
        }
        if self.backend.media_metadata_set_many(media_id, metas) {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "failed to set all media playback states".to_string(),
            ))
        }
    }

    /// Mirrors `MediaLibrary::filterListChildrenQuery`.
    pub fn filter_list_children_query(
        kind: VlcMlChildListKind,
        parent_type: VlcMlParentType,
    ) -> VlcResult<VlcMlResolvedChildQuery> {
        match kind {
            VlcMlChildListKind::ListMediaOf
            | VlcMlChildListKind::ListVideoOf
            | VlcMlChildListKind::ListAudioOf => match parent_type {
                VlcMlParentType::Album => Ok(VlcMlResolvedChildQuery::ListAlbumTracks),
                VlcMlParentType::Artist => Ok(VlcMlResolvedChildQuery::ListArtistTracks),
                VlcMlParentType::Show => Ok(VlcMlResolvedChildQuery::ListShowEpisodes),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::ListGenreTracks),
                VlcMlParentType::Group => Ok(VlcMlResolvedChildQuery::ListGroupMedia),
                VlcMlParentType::Folder => Ok(VlcMlResolvedChildQuery::ListFolderMedia),
                VlcMlParentType::Playlist => Ok(VlcMlResolvedChildQuery::ListPlaylistMedia),
                VlcMlParentType::Unknown => Err(VlcError::InvalidArg(
                    "invalid parent type for media children query".to_string(),
                )),
            },
            VlcMlChildListKind::CountMediaOf
            | VlcMlChildListKind::CountVideoOf
            | VlcMlChildListKind::CountAudioOf => match parent_type {
                VlcMlParentType::Album => Ok(VlcMlResolvedChildQuery::CountAlbumTracks),
                VlcMlParentType::Artist => Ok(VlcMlResolvedChildQuery::CountArtistTracks),
                VlcMlParentType::Show => Ok(VlcMlResolvedChildQuery::CountShowEpisodes),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::CountGenreTracks),
                VlcMlParentType::Group => Ok(VlcMlResolvedChildQuery::CountGroupMedia),
                VlcMlParentType::Folder => Ok(VlcMlResolvedChildQuery::CountFolderMedia),
                VlcMlParentType::Playlist => Ok(VlcMlResolvedChildQuery::CountPlaylistMedia),
                VlcMlParentType::Unknown => Err(VlcError::InvalidArg(
                    "invalid parent type for media count query".to_string(),
                )),
            },
            VlcMlChildListKind::ListAlbumsOf => match parent_type {
                VlcMlParentType::Artist => Ok(VlcMlResolvedChildQuery::ListArtistAlbums),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::ListGenreAlbums),
                _ => Err(VlcError::InvalidArg(
                    "invalid parent type for ListAlbumsOf".to_string(),
                )),
            },
            VlcMlChildListKind::CountAlbumsOf => match parent_type {
                VlcMlParentType::Artist => Ok(VlcMlResolvedChildQuery::CountArtistAlbums),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::CountGenreAlbums),
                _ => Err(VlcError::InvalidArg(
                    "invalid parent type for CountAlbumsOf".to_string(),
                )),
            },
            VlcMlChildListKind::ListArtistsOf => match parent_type {
                VlcMlParentType::Album => Ok(VlcMlResolvedChildQuery::ListAlbumArtists),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::ListGenreArtists),
                _ => Err(VlcError::InvalidArg(
                    "invalid parent type for ListArtistsOf".to_string(),
                )),
            },
            VlcMlChildListKind::CountArtistsOf => match parent_type {
                VlcMlParentType::Album => Ok(VlcMlResolvedChildQuery::CountAlbumArtists),
                VlcMlParentType::Genre => Ok(VlcMlResolvedChildQuery::CountGenreArtists),
                _ => Err(VlcError::InvalidArg(
                    "invalid parent type for CountArtistsOf".to_string(),
                )),
            },
        }
    }

    fn resolve_child_query(query: &VlcMlListQuery) -> Option<VlcResult<VlcMlListQuery>> {
        let (kind, parent_type, parent_id, media_type) = match *query {
            VlcMlListQuery::ListMediaOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::ListMediaOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            VlcMlListQuery::CountMediaOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::CountMediaOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            VlcMlListQuery::ListVideoOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::ListVideoOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Video,
            ),
            VlcMlListQuery::CountVideoOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::CountVideoOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Video,
            ),
            VlcMlListQuery::ListAudioOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::ListAudioOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Audio,
            ),
            VlcMlListQuery::CountAudioOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::CountAudioOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Audio,
            ),
            VlcMlListQuery::ListArtistsOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::ListArtistsOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            VlcMlListQuery::CountArtistsOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::CountArtistsOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            VlcMlListQuery::ListAlbumsOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::ListAlbumsOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            VlcMlListQuery::CountAlbumsOf {
                parent_type,
                parent_id,
            } => (
                VlcMlChildListKind::CountAlbumsOf,
                parent_type,
                parent_id,
                VlcMlMediaType::Unknown,
            ),
            _ => return None,
        };

        let _ = media_type;
        let mapped = match Self::filter_list_children_query(kind, parent_type) {
            Ok(resolved) => match resolved {
                VlcMlResolvedChildQuery::ListAlbumTracks => {
                    VlcMlListQuery::ListAlbumTracks { album_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountAlbumTracks => VlcMlListQuery::CountAlbumTracks {
                    album_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListArtistTracks => VlcMlListQuery::ListArtistTracks {
                    artist_id: parent_id,
                },
                VlcMlResolvedChildQuery::CountArtistTracks => VlcMlListQuery::CountArtistTracks {
                    artist_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListShowEpisodes => {
                    VlcMlListQuery::ListShowEpisodes { show_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountShowEpisodes => VlcMlListQuery::CountShowEpisodes {
                    show_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListGenreTracks => {
                    VlcMlListQuery::ListGenreTracks { genre_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountGenreTracks => VlcMlListQuery::CountGenreTracks {
                    genre_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListGroupMedia => {
                    VlcMlListQuery::ListGroupMedia { group_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountGroupMedia => VlcMlListQuery::CountGroupMedia {
                    group_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListFolderMedia => VlcMlListQuery::ListFolderMedia {
                    folder_id: parent_id,
                },
                VlcMlResolvedChildQuery::CountFolderMedia => VlcMlListQuery::CountFolderMedia {
                    folder_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListPlaylistMedia => VlcMlListQuery::ListPlaylistMedia {
                    playlist_id: parent_id,
                },
                VlcMlResolvedChildQuery::CountPlaylistMedia => VlcMlListQuery::CountPlaylistMedia {
                    playlist_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListArtistAlbums => VlcMlListQuery::ListArtistAlbums {
                    artist_id: parent_id,
                },
                VlcMlResolvedChildQuery::CountArtistAlbums => VlcMlListQuery::CountArtistAlbums {
                    artist_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListGenreAlbums => {
                    VlcMlListQuery::ListGenreAlbums { genre_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountGenreAlbums => VlcMlListQuery::CountGenreAlbums {
                    genre_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListAlbumArtists => {
                    VlcMlListQuery::ListAlbumArtists { album_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountAlbumArtists => VlcMlListQuery::CountAlbumArtists {
                    album_id: parent_id,
                },
                VlcMlResolvedChildQuery::ListGenreArtists => {
                    VlcMlListQuery::ListGenreArtists { genre_id: parent_id }
                }
                VlcMlResolvedChildQuery::CountGenreArtists => VlcMlListQuery::CountGenreArtists {
                    genre_id: parent_id,
                },
            },
            Err(e) => return Some(Err(e)),
        };
        Some(Ok(mapped))
    }

    /// Mirrors `MediaLibrary::List( int listQuery, const vlc_ml_query_params_t*, va_list )`.
    pub fn list(
        &self,
        query: VlcMlListQuery,
        params: Option<&VlcMlQueryParams>,
    ) -> VlcResult<VlcMlListResult> {
        if !self.init()? {
            return Err(VlcError::Generic(
                "medialibrary initialization failed".to_string(),
            ));
        }

        let (nb_items, offset) = params.map_or((0, 0), |p| (p.nb_results, p.offset));
        let media_type_override = match &query {
            VlcMlListQuery::ListVideoOf { .. } | VlcMlListQuery::CountVideoOf { .. } => {
                VlcMlMediaType::Video
            }
            VlcMlListQuery::ListAudioOf { .. } | VlcMlListQuery::CountAudioOf { .. } => {
                VlcMlMediaType::Audio
            }
            VlcMlListQuery::ListFoldersByType { media_type }
            | VlcMlListQuery::CountFoldersByType { media_type } => *media_type,
            _ => VlcMlMediaType::Unknown,
        };

        let effective_query = match Self::resolve_child_query(&query) {
            Some(res) => res?,
            None => query,
        };

        let mut fav_params = params.cloned().unwrap_or_default();
        fav_params.favorite_only = true;

        match effective_query {
            VlcMlListQuery::ListMedia => Ok(VlcMlListResult::Media(paginate_items(
                &self.backend.list_media(None, params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountMedia => Ok(VlcMlListResult::Count(
                self.backend.list_media(None, params).len(),
            )),
            VlcMlListQuery::ListVideos => Ok(VlcMlListResult::Media(paginate_items(
                &self.backend.list_media(Some(VlcMlMediaType::Video), params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountVideos => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media(Some(VlcMlMediaType::Video), params)
                    .len(),
            )),
            VlcMlListQuery::ListMovies => {
                let mut items = paginate_items(
                    &self.backend.list_media(Some(VlcMlMediaType::Video), params),
                    nb_items,
                    offset,
                );
                items.retain(|m| m.subtype == VlcMlMediaSubType::Movie);
                Ok(VlcMlListResult::Media(items))
            }
            VlcMlListQuery::CountMovies => {
                let count = self
                    .backend
                    .list_media(Some(VlcMlMediaType::Video), params)
                    .into_iter()
                    .filter(|m| m.subtype == VlcMlMediaSubType::Movie)
                    .count();
                Ok(VlcMlListResult::Count(count))
            }
            VlcMlListQuery::ListAudios => Ok(VlcMlListResult::Media(paginate_items(
                &self.backend.list_media(Some(VlcMlMediaType::Audio), params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountAudios => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media(Some(VlcMlMediaType::Audio), params)
                    .len(),
            )),
            VlcMlListQuery::ListAlbums => Ok(VlcMlListResult::Albums(paginate_items(
                &self.backend.list_albums(params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountAlbums => {
                Ok(VlcMlListResult::Count(self.backend.list_albums(params).len()))
            }
            VlcMlListQuery::ListGenres => Ok(VlcMlListResult::Genres(paginate_items(
                &self.backend.list_genres(params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountGenres => {
                Ok(VlcMlListResult::Count(self.backend.list_genres(params).len()))
            }
            VlcMlListQuery::ListArtists { include_all } => {
                let inc = if include_all {
                    MlArtistIncluded::All
                } else {
                    MlArtistIncluded::AlbumArtistOnly
                };
                Ok(VlcMlListResult::Artists(paginate_items(
                    &self.backend.list_artists(inc, params),
                    nb_items,
                    offset,
                )))
            }
            VlcMlListQuery::CountArtists { include_all } => {
                let inc = if include_all {
                    MlArtistIncluded::All
                } else {
                    MlArtistIncluded::AlbumArtistOnly
                };
                Ok(VlcMlListResult::Count(
                    self.backend.list_artists(inc, params).len(),
                ))
            }
            VlcMlListQuery::ListShows => Ok(VlcMlListResult::Shows(paginate_items(
                &self.backend.list_shows(params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountShows => {
                Ok(VlcMlListResult::Count(self.backend.list_shows(params).len()))
            }
            VlcMlListQuery::ListShowEpisodes { show_id } => {
                let items = self
                    .backend
                    .list_show_episodes(show_id, params)
                    .ok_or_else(|| VlcError::Generic("show not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountShowEpisodes { show_id } => {
                let items = self
                    .backend
                    .list_show_episodes(show_id, params)
                    .ok_or_else(|| VlcError::Generic("show not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListGroups => Ok(VlcMlListResult::Groups(paginate_items(
                &self.backend.list_groups(media_type_override, params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountGroups => Ok(VlcMlListResult::Count(
                self.backend.list_groups(media_type_override, params).len(),
            )),
            VlcMlListQuery::ListGroupMedia { group_id } => {
                let items = self
                    .backend
                    .list_group_media(group_id, media_type_override, params)
                    .ok_or_else(|| VlcError::Generic("group not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountGroupMedia { group_id } => {
                let items = self
                    .backend
                    .list_group_media(group_id, media_type_override, params)
                    .ok_or_else(|| VlcError::Generic("group not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListFolders | VlcMlListQuery::ListFoldersByType { .. } => {
                Ok(VlcMlListResult::Folders(paginate_items(
                    &self.backend.list_folders(media_type_override, params),
                    nb_items,
                    offset,
                )))
            }
            VlcMlListQuery::CountFolders | VlcMlListQuery::CountFoldersByType { .. } => {
                Ok(VlcMlListResult::Count(
                    self.backend.list_folders(media_type_override, params).len(),
                ))
            }
            VlcMlListQuery::ListFolderMedia { folder_id } => {
                let items = self
                    .backend
                    .list_folder_media(folder_id, media_type_override, params)
                    .ok_or_else(|| VlcError::Generic("folder not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountFolderMedia { folder_id } => {
                let items = self
                    .backend
                    .list_folder_media(folder_id, media_type_override, params)
                    .ok_or_else(|| VlcError::Generic("folder not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListSubfolders { folder_id } => {
                let items = self
                    .backend
                    .list_subfolders(folder_id)
                    .ok_or_else(|| VlcError::Generic("folder not found".to_string()))?;
                Ok(VlcMlListResult::Folders(items))
            }
            VlcMlListQuery::CountSubfolders { folder_id } => {
                let items = self
                    .backend
                    .list_subfolders(folder_id)
                    .ok_or_else(|| VlcError::Generic("folder not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListPlaylists { playlist_type } => {
                Ok(VlcMlListResult::Playlists(paginate_items(
                    &self.backend.list_playlists(playlist_type, params),
                    nb_items,
                    offset,
                )))
            }
            VlcMlListQuery::CountPlaylists { playlist_type } => Ok(VlcMlListResult::Count(
                self.backend.list_playlists(playlist_type, params).len(),
            )),
            VlcMlListQuery::ListPlaylistMedia { playlist_id } => {
                let items = self
                    .backend
                    .list_playlist_media(playlist_id, params)
                    .ok_or_else(|| VlcError::Generic("playlist not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountPlaylistMedia { playlist_id } => {
                let items = self
                    .backend
                    .list_playlist_media(playlist_id, params)
                    .ok_or_else(|| VlcError::Generic("playlist not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListHistory { history_type } => {
                Ok(VlcMlListResult::Media(paginate_items(
                    &self.backend.list_history(history_type, params),
                    nb_items,
                    offset,
                )))
            }
            VlcMlListQuery::CountHistory { history_type } => Ok(VlcMlListResult::Count(
                self.backend.list_history(history_type, params).len(),
            )),
            VlcMlListQuery::ListVideoHistory => Ok(VlcMlListResult::Media(paginate_items(
                &self
                    .backend
                    .list_media_history(VlcMlMediaType::Video, params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountVideoHistory => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media_history(VlcMlMediaType::Video, params)
                    .len(),
            )),
            VlcMlListQuery::ListAudioHistory => Ok(VlcMlListResult::Media(paginate_items(
                &self
                    .backend
                    .list_media_history(VlcMlMediaType::Audio, params),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountAudioHistory => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media_history(VlcMlMediaType::Audio, params)
                    .len(),
            )),
            VlcMlListQuery::ListEntryPoints { banned } => Ok(VlcMlListResult::Folders(
                self.backend.list_entry_points(banned, params),
            )),
            VlcMlListQuery::CountEntryPoints { banned } => Ok(VlcMlListResult::Count(
                self.backend.list_entry_points(banned, params).len(),
            )),
            VlcMlListQuery::ListAlbumTracks { album_id } => {
                let items = self
                    .backend
                    .list_album_tracks(album_id, params)
                    .ok_or_else(|| VlcError::Generic("album not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountAlbumTracks { album_id } => {
                let items = self
                    .backend
                    .list_album_tracks(album_id, params)
                    .ok_or_else(|| VlcError::Generic("album not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListAlbumArtists { album_id } => {
                let items = self
                    .backend
                    .list_album_artists(album_id, params)
                    .ok_or_else(|| VlcError::Generic("album not found".to_string()))?;
                Ok(VlcMlListResult::Artists(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountAlbumArtists { album_id } => {
                let items = self
                    .backend
                    .list_album_artists(album_id, params)
                    .ok_or_else(|| VlcError::Generic("album not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListArtistAlbums { artist_id } => {
                let items = self
                    .backend
                    .list_artist_albums(artist_id, params)
                    .ok_or_else(|| VlcError::Generic("artist not found".to_string()))?;
                Ok(VlcMlListResult::Albums(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountArtistAlbums { artist_id } => {
                let items = self
                    .backend
                    .list_artist_albums(artist_id, params)
                    .ok_or_else(|| VlcError::Generic("artist not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListArtistTracks { artist_id } => {
                let items = self
                    .backend
                    .list_artist_tracks(artist_id, params)
                    .ok_or_else(|| VlcError::Generic("artist not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountArtistTracks { artist_id } => {
                let items = self
                    .backend
                    .list_artist_tracks(artist_id, params)
                    .ok_or_else(|| VlcError::Generic("artist not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListGenreArtists { genre_id } => {
                let items = self
                    .backend
                    .list_genre_artists(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Artists(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountGenreArtists { genre_id } => {
                let items = self
                    .backend
                    .list_genre_artists(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListGenreTracks { genre_id } => {
                let items = self
                    .backend
                    .list_genre_tracks(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Media(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountGenreTracks { genre_id } => {
                let items = self
                    .backend
                    .list_genre_tracks(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListGenreAlbums { genre_id } => {
                let items = self
                    .backend
                    .list_genre_albums(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Albums(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountGenreAlbums { genre_id } => {
                let items = self
                    .backend
                    .list_genre_albums(genre_id, params)
                    .ok_or_else(|| VlcError::Generic("genre not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListMediaLabels { media_id } => {
                let items = self
                    .backend
                    .list_media_labels(media_id)
                    .ok_or_else(|| VlcError::Generic("media not found".to_string()))?;
                Ok(VlcMlListResult::Labels(paginate_items(
                    &items, nb_items, offset,
                )))
            }
            VlcMlListQuery::CountMediaLabels { media_id } => {
                let items = self
                    .backend
                    .list_media_labels(media_id)
                    .ok_or_else(|| VlcError::Generic("media not found".to_string()))?;
                Ok(VlcMlListResult::Count(items.len()))
            }
            VlcMlListQuery::ListMediaBookmarks { media_id } => {
                let items = self
                    .backend
                    .list_media_bookmarks(media_id, params)
                    .ok_or_else(|| VlcError::Generic("media not found".to_string()))?;
                Ok(VlcMlListResult::Bookmarks(items))
            }
            VlcMlListQuery::ListFavoriteMedia => Ok(VlcMlListResult::Media(paginate_items(
                &self.backend.list_media(None, Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteMedia => Ok(VlcMlListResult::Count(
                self.backend.list_media(None, Some(&fav_params)).len(),
            )),
            VlcMlListQuery::ListFavoriteVideos => Ok(VlcMlListResult::Media(paginate_items(
                &self
                    .backend
                    .list_media(Some(VlcMlMediaType::Video), Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteVideos => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media(Some(VlcMlMediaType::Video), Some(&fav_params))
                    .len(),
            )),
            VlcMlListQuery::ListFavoriteAudios => Ok(VlcMlListResult::Media(paginate_items(
                &self
                    .backend
                    .list_media(Some(VlcMlMediaType::Audio), Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteAudios => Ok(VlcMlListResult::Count(
                self.backend
                    .list_media(Some(VlcMlMediaType::Audio), Some(&fav_params))
                    .len(),
            )),
            VlcMlListQuery::ListFavoriteAlbums => Ok(VlcMlListResult::Albums(paginate_items(
                &self.backend.list_albums(Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteAlbums => Ok(VlcMlListResult::Count(
                self.backend.list_albums(Some(&fav_params)).len(),
            )),
            VlcMlListQuery::ListFavoriteArtists => Ok(VlcMlListResult::Artists(paginate_items(
                &self
                    .backend
                    .list_artists(MlArtistIncluded::All, Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteArtists => Ok(VlcMlListResult::Count(
                self.backend
                    .list_artists(MlArtistIncluded::All, Some(&fav_params))
                    .len(),
            )),
            VlcMlListQuery::ListFavoriteGenres => Ok(VlcMlListResult::Genres(paginate_items(
                &self.backend.list_genres(Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteGenres => Ok(VlcMlListResult::Count(
                self.backend.list_genres(Some(&fav_params)).len(),
            )),
            VlcMlListQuery::ListFavoritePlaylists => {
                Ok(VlcMlListResult::Playlists(paginate_items(
                    &self
                        .backend
                        .list_playlists(VlcMlPlaylistType::All, Some(&fav_params)),
                    nb_items,
                    offset,
                )))
            }
            VlcMlListQuery::CountFavoritePlaylists => Ok(VlcMlListResult::Count(
                self.backend
                    .list_playlists(VlcMlPlaylistType::All, Some(&fav_params))
                    .len(),
            )),
            VlcMlListQuery::ListFavoriteFolders => Ok(VlcMlListResult::Folders(paginate_items(
                &self
                    .backend
                    .list_folders(VlcMlMediaType::Unknown, Some(&fav_params)),
                nb_items,
                offset,
            ))),
            VlcMlListQuery::CountFavoriteFolders => Ok(VlcMlListResult::Count(
                self.backend
                    .list_folders(VlcMlMediaType::Unknown, Some(&fav_params))
                    .len(),
            )),
            VlcMlListQuery::ListMediaOf { .. }
            | VlcMlListQuery::CountMediaOf { .. }
            | VlcMlListQuery::ListVideoOf { .. }
            | VlcMlListQuery::CountVideoOf { .. }
            | VlcMlListQuery::ListAudioOf { .. }
            | VlcMlListQuery::CountAudioOf { .. }
            | VlcMlListQuery::ListArtistsOf { .. }
            | VlcMlListQuery::CountArtistsOf { .. }
            | VlcMlListQuery::ListAlbumsOf { .. }
            | VlcMlListQuery::CountAlbumsOf { .. } => {
                Err(VlcError::InvalidArg("unresolved child query".to_string()))
            }
        }
    }

    /// Mirrors `MediaLibrary::Get( int query, va_list )`.
    pub fn get(&self, query: VlcMlGetQuery) -> VlcResult<VlcMlGetResult> {
        if !self.init()? {
            return Err(VlcError::Generic(
                "medialibrary initialization failed".to_string(),
            ));
        }

        match query {
            VlcMlGetQuery::Media(id) => Ok(VlcMlGetResult::Media(self.backend.media(id))),
            VlcMlGetQuery::MediaByMrl(mrl) => {
                Ok(VlcMlGetResult::Media(self.backend.media_by_mrl(&mrl)))
            }
            VlcMlGetQuery::InputItem(id) => Ok(VlcMlGetResult::InputItem(
                self.backend.media(id).as_ref().map(VlcMlInputItem::from_media),
            )),
            VlcMlGetQuery::InputItemByMrl(mrl) => Ok(VlcMlGetResult::InputItem(
                self.backend
                    .media_by_mrl(&mrl)
                    .as_ref()
                    .map(VlcMlInputItem::from_media),
            )),
            VlcMlGetQuery::Album(id) => Ok(VlcMlGetResult::Album(self.backend.get_album(id))),
            VlcMlGetQuery::Artist(id) => Ok(VlcMlGetResult::Artist(self.backend.get_artist(id))),
            VlcMlGetQuery::Genre(id) => Ok(VlcMlGetResult::Genre(self.backend.get_genre(id))),
            VlcMlGetQuery::Show(id) => Ok(VlcMlGetResult::Show(self.backend.get_show(id))),
            VlcMlGetQuery::Group(id) => Ok(VlcMlGetResult::Group(self.backend.get_group(id))),
            VlcMlGetQuery::Playlist(id) => {
                Ok(VlcMlGetResult::Playlist(self.backend.get_playlist(id)))
            }
            VlcMlGetQuery::Folder(id) => Ok(VlcMlGetResult::Folder(self.backend.get_folder(id))),
        }
    }

    // -------------------------------------------------------------------------
    // IMediaLibraryCb callback handlers
    // -------------------------------------------------------------------------

    pub fn on_media_added(&self, media: Vec<VlcMlMedia>) {
        for m in media {
            self.events.send_event(VlcMlEvent::MediaAdded(m));
        }
    }

    pub fn on_media_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::MediaUpdated(id));
        }
    }

    pub fn on_media_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::MediaDeleted(id));
        }
    }

    pub fn on_artists_added(&self, artists: Vec<VlcMlArtist>) {
        for a in artists {
            self.events.send_event(VlcMlEvent::ArtistAdded(a));
        }
    }

    pub fn on_artists_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::ArtistUpdated(id));
        }
    }

    pub fn on_artists_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::ArtistDeleted(id));
        }
    }

    pub fn on_albums_added(&self, albums: Vec<VlcMlAlbum>) {
        for a in albums {
            self.events.send_event(VlcMlEvent::AlbumAdded(a));
        }
    }

    pub fn on_albums_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::AlbumUpdated(id));
        }
    }

    pub fn on_albums_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::AlbumDeleted(id));
        }
    }

    pub fn on_media_groups_added(&self, groups: Vec<VlcMlGroup>) {
        for g in groups {
            self.events.send_event(VlcMlEvent::GroupAdded(g));
        }
    }

    pub fn on_media_groups_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::GroupUpdated(id));
        }
    }

    pub fn on_media_groups_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::GroupDeleted(id));
        }
    }

    pub fn on_playlists_added(&self, playlists: Vec<VlcMlPlaylist>) {
        for p in playlists {
            self.events.send_event(VlcMlEvent::PlaylistAdded(p));
        }
    }

    pub fn on_playlists_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::PlaylistUpdated(id));
        }
    }

    pub fn on_playlists_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::PlaylistDeleted(id));
        }
    }

    pub fn on_genres_added(&self, genres: Vec<VlcMlGenre>) {
        for g in genres {
            self.events.send_event(VlcMlEvent::GenreAdded(g));
        }
    }

    pub fn on_genres_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::GenreUpdated(id));
        }
    }

    pub fn on_genres_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::GenreDeleted(id));
        }
    }

    pub fn on_bookmarks_added(&self, bookmarks: Vec<VlcMlBookmark>) {
        for b in bookmarks {
            self.events.send_event(VlcMlEvent::BookmarksAdded(b));
        }
    }

    pub fn on_bookmarks_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::BookmarksUpdated(id));
        }
    }

    pub fn on_bookmarks_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::BookmarksDeleted(id));
        }
    }

    pub fn on_folders_added(&self, folders: Vec<VlcMlFolder>) {
        for f in folders {
            self.events.send_event(VlcMlEvent::FolderAdded(f));
        }
    }

    pub fn on_folders_modified(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::FolderUpdated(id));
        }
    }

    pub fn on_folders_deleted(&self, ids: BTreeSet<i64>) {
        for id in ids {
            self.events.send_event(VlcMlEvent::FolderDeleted(id));
        }
    }

    pub fn on_discovery_started(&self) {
        self.events.send_event(VlcMlEvent::DiscoveryStarted);
    }

    pub fn on_discovery_progress(&self, entry_point: &str) {
        self.events.send_event(VlcMlEvent::DiscoveryProgress {
            entry_point: entry_point.to_string(),
        });
    }

    pub fn on_discovery_completed(&self) {
        self.events.send_event(VlcMlEvent::DiscoveryCompleted);
    }

    pub fn on_discovery_failed(&self, entry_point: &str) {
        self.events.send_event(VlcMlEvent::DiscoveryFailed {
            entry_point: entry_point.to_string(),
        });
    }

    pub fn on_root_added(&self, entry_point: &str, success: bool) {
        self.events.send_event(VlcMlEvent::EntryPointAdded {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    pub fn on_root_removed(&self, entry_point: &str, success: bool) {
        self.events.send_event(VlcMlEvent::EntryPointRemoved {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    pub fn on_root_banned(&self, entry_point: &str, success: bool) {
        self.events.send_event(VlcMlEvent::EntryPointBanned {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    pub fn on_root_unbanned(&self, entry_point: &str, success: bool) {
        self.events.send_event(VlcMlEvent::EntryPointUnbanned {
            entry_point: entry_point.to_string(),
            success,
        });
    }

    pub fn on_parsing_stats_updated(&self, done: u32, scheduled: u32) {
        let percent = if scheduled == 0 {
            0
        } else {
            ((done as f32 / scheduled as f32) * 100.0).clamp(0.0, 100.0) as u8
        };
        self.events
            .send_event(VlcMlEvent::ParsingProgressUpdated { percent });
    }

    pub fn on_background_tasks_idle_changed(&self, idle: bool) {
        self.events
            .send_event(VlcMlEvent::BackgroundIdleChanged { idle });
    }

    pub fn on_media_thumbnail_ready(
        &self,
        media: VlcMlMedia,
        size: VlcMlThumbnailSize,
        success: bool,
    ) {
        self.events
            .send_event(VlcMlEvent::MediaThumbnailGenerated {
                media,
                size,
                success,
            });
    }

    pub fn on_history_changed(&self, history_type: VlcMlHistoryType) {
        self.events
            .send_event(VlcMlEvent::HistoryChanged { history_type });
    }

    pub fn on_rescan_started(&self) {
        self.events.send_event(VlcMlEvent::RescanStarted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestMl =
        MediaLibrary<InMemoryMlBackend, CollectingEventSink, DefaultMlDialogHandler, VlcLogger>;

    fn make_ml(
        init_result: MlInitializeResult,
        decision: MlCorruptionDecision,
    ) -> (
        TestMl,
        Arc<InMemoryMlBackend>,
        Arc<CollectingEventSink>,
        Arc<VlcLogger>,
    ) {
        let backend = Arc::new(InMemoryMlBackend::with_init_result(init_result));
        let events = Arc::new(CollectingEventSink::new());
        let dialog = Arc::new(DefaultMlDialogHandler { decision });
        let logger = Arc::new(VlcLogger::from_verbose(true));
        let config = MlModuleConfig {
            verbose: true,
            network_discovery: false,
            user_data_dir: "/home/vlc/.local/share/vlc/".to_string(),
            discovery_folders: Vec::new(),
        };
        let ml = MediaLibrary::create(
            config,
            Arc::clone(&backend),
            Arc::clone(&events),
            dialog,
            Arc::clone(&logger),
        )
        .expect("create should succeed");
        (ml, backend, events, logger)
    }

    #[test]
    fn test_module_config_and_setup_paths() {
        let cfg = MlModuleConfig::default();
        assert!(!cfg.verbose);
        assert!(cfg.network_discovery);
        assert_eq!(ML_MODULE_CAPABILITY, "medialibrary");
        assert_eq!(ML_MODULE_SCORE, 100);

        let paths = MlSetupPaths::from_user_data_dir("/tmp/userdata/").expect("valid path");
        assert_eq!(paths.ml_dir, "/tmp/userdata/ml/");
        assert_eq!(paths.db_path, "/tmp/userdata/ml/ml.db");
        assert_eq!(paths.ml_folder_path, "/tmp/userdata/ml/mlstorage/");
        assert!(MlSetupPaths::from_user_data_dir("").is_err());

        assert_eq!(
            VlcMlPlaybackState::try_from(16),
            Ok(VlcMlPlaybackState::ApplicationSpecific)
        );
        assert!(VlcMlPlaybackState::try_from(99).is_err());
        assert_eq!(
            VlcMlSortingCriteria::try_from(13),
            Ok(VlcMlSortingCriteria::TrackNumberAlbumReleaseYear)
        );
    }

    #[test]
    fn test_filter_list_children_query_mappings() {
        assert_eq!(
            TestMl::filter_list_children_query(
                VlcMlChildListKind::ListMediaOf,
                VlcMlParentType::Album
            ),
            Ok(VlcMlResolvedChildQuery::ListAlbumTracks)
        );
        assert_eq!(
            TestMl::filter_list_children_query(
                VlcMlChildListKind::CountVideoOf,
                VlcMlParentType::Show
            ),
            Ok(VlcMlResolvedChildQuery::CountShowEpisodes)
        );
        assert_eq!(
            TestMl::filter_list_children_query(
                VlcMlChildListKind::ListAlbumsOf,
                VlcMlParentType::Genre
            ),
            Ok(VlcMlResolvedChildQuery::ListGenreAlbums)
        );
        assert_eq!(
            TestMl::filter_list_children_query(
                VlcMlChildListKind::CountArtistsOf,
                VlcMlParentType::Album
            ),
            Ok(VlcMlResolvedChildQuery::CountAlbumArtists)
        );
        assert!(
            TestMl::filter_list_children_query(
                VlcMlChildListKind::ListAlbumsOf,
                VlcMlParentType::Show
            )
            .is_err()
        );
    }

    #[test]
    fn test_init_corruption_recovery_and_states() {
        let (ml_busy, _, _, logger) = make_ml(
            MlInitializeResult::DbBusy,
            MlCorruptionDecision::Ignore,
        );
        assert_eq!(ml_busy.init(), Ok(false));
        assert!(logger
            .entries()
            .iter()
            .any(|(lvl, msg)| *lvl == MlLogLevel::Error && msg.contains("locked")));

        let (ml_ignore, _, _, _) = make_ml(
            MlInitializeResult::DbCorrupted,
            MlCorruptionDecision::Ignore,
        );
        assert_eq!(ml_ignore.init(), Ok(false));

        let (ml_recover, backend, _, _) = make_ml(
            MlInitializeResult::DbMigrationFailed,
            MlCorruptionDecision::Recover,
        );
        let pl = backend.create_playlist("Keep Me").expect("playlist");
        assert_eq!(ml_recover.init(), Ok(true));
        // Second call hits the fast-path mutex guard without re-initializing.
        assert_eq!(ml_recover.init(), Ok(true));
        assert!(!backend.discover_network_enabled());
        assert!(backend.get_playlist(pl.id).is_some());

        ml_recover
            .control(VlcMlControl::PauseBackground)
            .expect("pause");
        assert!(backend.is_background_paused());
        ml_recover
            .control(VlcMlControl::ResumeBackground)
            .expect("resume");
        assert!(!backend.is_background_paused());
    }

    #[test]
    fn test_control_media_playback_states_labels_bookmarks_and_favorites() {
        let (ml, backend, events, _) = make_ml(
            MlInitializeResult::Success,
            MlCorruptionDecision::Ignore,
        );
        let media = match ml
            .control(VlcMlControl::NewExternalMedia {
                mrl: "file:///media/clip.mkv".to_string(),
            })
            .expect("create external media")
        {
            VlcMlControlResult::Media(m) => m,
            other => panic!("unexpected result: {other:?}"),
        };

        // Defaults before any metadata is set
        let defaults = ml.get_all_meta(media.id).expect("get_all_meta");
        assert_eq!(defaults.rate, 0.0);
        assert_eq!(defaults.zoom, -1.0);
        assert_eq!(defaults.current_title, -1);

        let updated_states = VlcMlPlaybackStatesAll {
            rate: 1.5,
            zoom: 0.0, // skipped when 0.0 in setMeta
            current_title: 2,
            current_video_track: Some("0".to_string()),
            aspect_ratio: Some("16:9".to_string()),
            ..VlcMlPlaybackStatesAll::default()
        };
        ml.control(VlcMlControl::MediaSetAllPlaybackStates {
            media_id: media.id,
            states: updated_states,
        })
        .expect("set all playback states");

        let readback = ml.get_all_meta(media.id).expect("readback");
        assert!((readback.rate - 1.5).abs() < 1e-6);
        assert_eq!(readback.zoom, -1.0);
        assert_eq!(readback.current_title, 2);
        assert_eq!(readback.current_video_track.as_deref(), Some("0"));
        assert_eq!(readback.aspect_ratio.as_deref(), Some("16:9"));

        // External MRL rejects Main/Playlist/Unknown and accepts Subtitle
        assert!(
            ml.control(VlcMlControl::MediaAddExternalMrl {
                media_id: media.id,
                mrl: "file:///media/main.mkv".to_string(),
                file_type: VlcMlFileType::Main,
            })
            .is_err()
        );
        ml.control(VlcMlControl::MediaAddExternalMrl {
            media_id: media.id,
            mrl: "file:///media/subs.srt".to_string(),
            file_type: VlcMlFileType::Subtitle,
        })
        .expect("subtitle external mrl");
        assert_eq!(backend.media(media.id).expect("media").files.len(), 2);

        // Labels, bookmarks, and favorite event
        ml.control(VlcMlControl::MediaAddLabel {
            media_id: media.id,
            label: "sci-fi".to_string(),
        })
        .expect("add label");
        ml.control(VlcMlControl::MediaAddBookmark {
            media_id: media.id,
            time: 42_000,
        })
        .expect("add bookmark");
        ml.control(VlcMlControl::MediaUpdateBookmark {
            media_id: media.id,
            time: 42_000,
            name: Some("Opening".to_string()),
            description: Some("Title sequence".to_string()),
        })
        .expect("update bookmark");
        ml.control(VlcMlControl::MediaSetFavorite {
            media_id: media.id,
            favorite: true,
        })
        .expect("set favorite");

        let evs = events.drain();
        assert_eq!(
            evs,
            vec![VlcMlEvent::FavoritesChanged {
                entity_id: media.id,
                entity_type: VlcMlParentType::Unknown,
                favorite: true,
            }]
        );
    }

    #[test]
    fn test_list_movies_playlists_and_callbacks() {
        let (ml, backend, events, _) = make_ml(
            MlInitializeResult::Success,
            MlCorruptionDecision::Ignore,
        );
        let movie_id = backend.insert_media(VlcMlMedia {
            media_type: VlcMlMediaType::Video,
            subtype: VlcMlMediaSubType::Movie,
            title: "Space Odyssey".to_string(),
            is_favorite: true,
            ..VlcMlMedia::default()
        });
        let ep_id = backend.insert_media(VlcMlMedia {
            media_type: VlcMlMediaType::Video,
            subtype: VlcMlMediaSubType::ShowEpisode,
            title: "Pilot".to_string(),
            ..VlcMlMedia::default()
        });

        match ml.list(VlcMlListQuery::ListMovies, None).expect("list movies") {
            VlcMlListResult::Media(list) => {
                assert_eq!(list.len(), 1);
                assert_eq!(list[0].id, movie_id);
            }
            other => panic!("unexpected result: {other:?}"),
        }
        assert_eq!(
            ml.list(VlcMlListQuery::CountFavoriteMedia, None),
            Ok(VlcMlListResult::Count(1))
        );

        let playlist = match ml
            .control(VlcMlControl::PlaylistCreate {
                name: "Watchlist".to_string(),
            })
            .expect("create playlist")
        {
            VlcMlControlResult::Playlist(p) => p,
            other => panic!("unexpected result: {other:?}"),
        };
        assert!(
            ml.control(VlcMlControl::PlaylistAppend {
                playlist_id: playlist.id,
                media_ids: Vec::new(),
            })
            .is_err()
        );
        ml.control(VlcMlControl::PlaylistAppend {
            playlist_id: playlist.id,
            media_ids: vec![movie_id, ep_id],
        })
        .expect("append");
        ml.control(VlcMlControl::PlaylistMove {
            playlist_id: playlist.id,
            from: 0,
            to: 1,
            count: 1,
        })
        .expect("move");

        match ml
            .list(
                VlcMlListQuery::ListPlaylistMedia {
                    playlist_id: playlist.id,
                },
                None,
            )
            .expect("playlist media")
        {
            VlcMlListResult::Media(items) => {
                assert_eq!(items.iter().map(|m| m.id).collect::<Vec<_>>(), vec![ep_id, movie_id]);
            }
            other => panic!("unexpected result: {other:?}"),
        }

        ml.on_parsing_stats_updated(3, 4);
        ml.on_history_changed(VlcMlHistoryType::Local);
        ml.on_rescan_started();
        let emitted = events.drain();
        assert_eq!(
            emitted,
            vec![
                VlcMlEvent::ParsingProgressUpdated { percent: 75 },
                VlcMlEvent::HistoryChanged {
                    history_type: VlcMlHistoryType::Local
                },
                VlcMlEvent::RescanStarted,
            ]
        );
    }
}
