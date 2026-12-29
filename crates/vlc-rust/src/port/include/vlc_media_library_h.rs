//! Pure-Rust port of `videolan/vlc` `include/vlc_media_library.h` (SQL-based media library).
//!
//! Upstream provenance: `include/vlc_media_library.h` from `videolan/vlc`
//! Copyright (C) 2008-2010 the VideoLAN Team and AUTHORS.
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Number of thumbnail size slots per entity (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Primary media category (`vlc_ml_media_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

impl VlcMlMediaType {
    /// Convert from raw discriminant integer.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            _ => None,
        }
    }
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

impl VlcMlMediaSubtype {
    /// Convert from raw discriminant integer.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::ShowEpisode),
            2 => Some(Self::Movie),
            3 => Some(Self::AlbumTrack),
            _ => None,
        }
    }
}

/// Associated file role (`vlc_ml_file_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

impl VlcMlFileType {
    /// Convert from raw discriminant integer.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Main),
            2 => Some(Self::Part),
            3 => Some(Self::Soundtrack),
            4 => Some(Self::Subtitle),
            5 => Some(Self::Playlist),
            _ => None,
        }
    }
}

/// Track category within a media item (`vlc_ml_track_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

impl VlcMlTrackType {
    /// Map to core [`EsCategory`].
    pub const fn to_es_category(self) -> EsCategory {
        match self {
            Self::Unknown => EsCategory::Unknown,
            Self::Video => EsCategory::Video,
            Self::Audio => EsCategory::Audio,
            Self::Subtitle => EsCategory::Spu,
        }
    }

    /// Convert from raw discriminant integer.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Video),
            2 => Some(Self::Audio),
            3 => Some(Self::Subtitle),
            _ => None,
        }
    }
}

/// Thumbnail slot index (`vlc_ml_thumbnail_size_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

impl VlcMlThumbnailSize {
    /// Convert to array index into `thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT]`.
    pub const fn as_index(self) -> usize {
        self as usize
    }
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Playback history scope (`vlc_ml_history_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlHistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

/// Playlist content filter (`vlc_ml_playlist_type_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    /// Playlist containing any kind of tracks.
    #[default]
    All = 0,
    /// Playlist containing at least one audio track.
    Audio = 1,
    /// Playlist containing at least one video track.
    Video = 2,
    /// Playlist containing audio tracks only.
    AudioOnly = 3,
    /// Playlist containing video tracks only.
    VideoOnly = 4,
}

/// Sorting criterion for list/count queries (`vlc_ml_sorting_criteria_t`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    /// Default order (track/disc number for album tracks; alphabetical otherwise).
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

/// Parent entity discriminator (`enum vlc_ml_parent_type`).
#[repr(u32)]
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

impl VlcMlParentType {
    /// Convert from raw integer discriminator.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            _ => None,
        }
    }
}

/// Per-media persisted playback state key (`enum vlc_ml_playback_state`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    AppSpecific = 16,
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    /// Availability or failure state for thumbnail generation.
    pub status: VlcMlThumbnailStatus,
}

impl VlcMlThumbnail {
    /// Returns `true` when the thumbnail is available for display.
    pub const fn is_available(&self) -> bool {
        matches!(self.status, VlcMlThumbnailStatus::Available)
    }
}

/// Movie subtype metadata (`vlc_ml_movie_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

/// Show episode subtype metadata (`vlc_ml_show_episode_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

/// Album track subtype metadata (`vlc_ml_media_t::album_track`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// Safe discriminated representation of `vlc_ml_media_t`'s subtype union.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcMlMediaSubtypeData {
    #[default]
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack(VlcMlAlbumTrack),
}

/// TV/series show record (`vlc_ml_show_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: Option<String>,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

/// Media label (`vlc_ml_label_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlLabel {
    pub id: i64,
    pub name: Option<String>,
}

/// Media file descriptor (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: Option<String>,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Audio track properties (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMlAudioTrack {
    pub nb_channels: u32,
    pub sample_rate: u32,
}

/// Video track properties (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMlVideoTrack {
    pub height: u32,
    pub width: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

impl VlcMlVideoTrack {
    /// Sample aspect ratio as [`VlcRational`].
    pub const fn sar(&self) -> VlcRational {
        VlcRational::new(self.sar_num, self.sar_den)
    }

    /// Frame rate as [`VlcRational`].
    pub const fn fps(&self) -> VlcRational {
        VlcRational::new(self.fps_num, self.fps_den)
    }
}

/// Subtitle track properties (`vlc_ml_media_track_t::s`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlSubtitleTrack {
    pub encoding: Option<String>,
}

/// Safe discriminated representation of `vlc_ml_media_track_t`'s union.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcMlTrackDetails {
    #[default]
    Unknown,
    Audio(VlcMlAudioTrack),
    Video(VlcMlVideoTrack),
    Subtitle(VlcMlSubtitleTrack),
}

/// Media elementary track record (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub details: VlcMlTrackDetails,
}

/// Media entity record (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub subtype_data: VlcMlMediaSubtypeData,
}

impl VlcMlMedia {
    /// Convert millisecond duration (`duration_ms`) into [`VlcTick`].
    pub const fn duration_ticks(&self) -> VlcTick {
        if self.duration_ms < 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_ms(self.duration_ms)
        }
    }

    /// Borrow thumbnail slot for the requested [`VlcMlThumbnailSize`].
    pub const fn thumbnail(&self, size: VlcMlThumbnailSize) -> &VlcMlThumbnail {
        &self.thumbnails[size.as_index()]
    }
}

/// Media group entity (`vlc_ml_group_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: Option<String>,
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

/// Playlist entity (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlPlaylist {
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
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

/// Artist entity (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Album entity (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Genre entity (`vlc_ml_genre_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: Option<String>,
    pub nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

/// Folder entity (`vlc_ml_folder_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: Option<String>,
    /// Folder MRL (`None` if `present` is `false`).
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    /// Sum of all member durations in milliseconds.
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// Bookmark entity (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: Option<String>,
    pub description: Option<String>,
}

/// Lightweight input item projection returned by `VLC_ML_GET_INPUT_ITEM*`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlInputItemRef {
    pub media_id: Option<i64>,
    pub mrl: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

/// List type aliases corresponding to `vlc_ml_*_list_t`.
pub type VlcMlLabelList = Vec<VlcMlLabel>;
pub type VlcMlFileList = Vec<VlcMlFile>;
pub type VlcMlMediaTrackList = Vec<VlcMlMediaTrack>;
pub type VlcMlArtistList = Vec<VlcMlArtist>;
pub type VlcMlMediaList = Vec<VlcMlMedia>;
pub type VlcMlAlbumList = Vec<VlcMlAlbum>;
pub type VlcMlShowList = Vec<VlcMlShow>;
pub type VlcMlGenreList = Vec<VlcMlGenre>;
pub type VlcMlGroupList = Vec<VlcMlGroup>;
pub type VlcMlPlaylistList = Vec<VlcMlPlaylist>;
pub type VlcMlFolderList = Vec<VlcMlFolder>;
pub type VlcMlBookmarkList = Vec<VlcMlBookmark>;

/// Generic parameter set for media library queries (`vlc_ml_query_params_t`).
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
        Self::create()
    }
}

impl VlcMlQueryParams {
    /// Default constructor matching `vlc_ml_query_params_create()`.
    pub const fn create() -> Self {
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

    /// Builder-style helper to set a search pattern.
    pub fn with_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.pattern = Some(pattern.into());
        self
    }

    /// Builder-style helper to configure pagination (`nb_results`, `offset`).
    pub const fn with_pagination(mut self, nb_results: u32, offset: u32) -> Self {
        self.nb_results = nb_results;
        self.offset = offset;
        self
    }
}

/// Snapshot of all standard playback states (`vlc_ml_playback_states_all`).
#[derive(Debug, Clone, PartialEq, Default)]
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

/// Single-entity lookup codes (`enum vlc_ml_get_queries`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlGetQuery {
    Media = 0,
    MediaByMrl = 1,
    InputItem = 2,
    InputItemByMrl = 3,
    Album = 4,
    Artist = 5,
    Genre = 6,
    Show = 7,
    Playlist = 8,
    Group = 9,
    Folder = 10,
}

/// Typed single-entity lookup request.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlGetRequest {
    Media(i64),
    MediaByMrl(String),
    InputItem(i64),
    InputItemByMrl(String),
    Album(i64),
    Artist(i64),
    Genre(i64),
    Show(i64),
    Playlist(i64),
    Group(i64),
    Folder(i64),
}

impl VlcMlGetRequest {
    /// Corresponding C query code.
    pub const fn query_code(&self) -> VlcMlGetQuery {
        match self {
            Self::Media(_) => VlcMlGetQuery::Media,
            Self::MediaByMrl(_) => VlcMlGetQuery::MediaByMrl,
            Self::InputItem(_) => VlcMlGetQuery::InputItem,
            Self::InputItemByMrl(_) => VlcMlGetQuery::InputItemByMrl,
            Self::Album(_) => VlcMlGetQuery::Album,
            Self::Artist(_) => VlcMlGetQuery::Artist,
            Self::Genre(_) => VlcMlGetQuery::Genre,
            Self::Show(_) => VlcMlGetQuery::Show,
            Self::Playlist(_) => VlcMlGetQuery::Playlist,
            Self::Group(_) => VlcMlGetQuery::Group,
            Self::Folder(_) => VlcMlGetQuery::Folder,
        }
    }
}

/// Typed response returned from [`MediaLibraryBackend::get`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlGetResponse {
    Media(VlcMlMedia),
    InputItem(VlcMlInputItemRef),
    Album(VlcMlAlbum),
    Artist(VlcMlArtist),
    Genre(VlcMlGenre),
    Show(VlcMlShow),
    Playlist(VlcMlPlaylist),
    Group(VlcMlGroup),
    Folder(VlcMlFolder),
}

/// List and count query codes (`enum vlc_ml_list_queries`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlListQuery {
    ListMedia = 0,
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
    ListArtists,
    CountArtists,
    ListShows,
    CountShows,
    ListGroups,
    CountGroups,
    ListPlaylists,
    CountPlaylists,
    ListHistory,
    CountHistory,
    ListVideoHistory,
    CountVideoHistory,
    ListAudioHistory,
    CountAudioHistory,
    ListEntryPoints,
    CountEntryPoints,
    ListFolders,
    CountFolders,
    ListFoldersByType,
    CountFoldersByType,
    ListAlbumTracks,
    CountAlbumTracks,
    ListAlbumArtists,
    CountAlbumArtists,
    ListArtistAlbums,
    CountArtistAlbums,
    ListArtistTracks,
    CountArtistTracks,
    ListGenreArtists,
    CountGenreArtists,
    ListGenreTracks,
    CountGenreTracks,
    ListGenreAlbums,
    CountGenreAlbums,
    ListShowEpisodes,
    CountShowEpisodes,
    ListMediaLabels,
    CountMediaLabels,
    ListMediaBookmarks,
    ListGroupMedia,
    CountGroupMedia,
    ListPlaylistMedia,
    CountPlaylistMedia,
    ListSubfolders,
    CountSubfolders,
    ListFolderMedia,
    CountFolderMedia,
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

/// Typed list/count request covering all `vlc_ml_list_queries` variants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlListRequest {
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
    ListGroups,
    CountGroups,
    ListPlaylists { playlist_type: VlcMlPlaylistType },
    CountPlaylists { playlist_type: VlcMlPlaylistType },
    ListHistory { history_type: VlcMlHistoryType },
    CountHistory { history_type: VlcMlHistoryType },
    ListVideoHistory,
    CountVideoHistory,
    ListAudioHistory,
    CountAudioHistory,
    ListEntryPoints { list_banned: bool },
    CountEntryPoints { list_banned: bool },
    ListFolders,
    CountFolders,
    ListFoldersByType { media_type: VlcMlMediaType },
    CountFoldersByType { media_type: VlcMlMediaType },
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
    ListShowEpisodes { show_id: i64 },
    CountShowEpisodes { show_id: i64 },
    ListMediaLabels { media_id: i64 },
    CountMediaLabels { media_id: i64 },
    ListMediaBookmarks { media_id: i64 },
    ListGroupMedia { group_id: i64 },
    CountGroupMedia { group_id: i64 },
    ListPlaylistMedia { playlist_id: i64 },
    CountPlaylistMedia { playlist_id: i64 },
    ListSubfolders { parent_id: i64 },
    CountSubfolders { parent_id: i64 },
    ListFolderMedia { folder_id: i64 },
    CountFolderMedia { folder_id: i64 },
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
    ListMediaOf { parent_type: VlcMlParentType, parent_id: i64 },
    CountMediaOf { parent_type: VlcMlParentType, parent_id: i64 },
    ListVideoOf { parent_type: VlcMlParentType, parent_id: i64 },
    CountVideoOf { parent_type: VlcMlParentType, parent_id: i64 },
    ListAudioOf { parent_type: VlcMlParentType, parent_id: i64 },
    CountAudioOf { parent_type: VlcMlParentType, parent_id: i64 },
    ListArtistsOf { parent_type: VlcMlParentType, parent_id: i64 },
    CountArtistsOf { parent_type: VlcMlParentType, parent_id: i64 },
    ListAlbumsOf { parent_type: VlcMlParentType, parent_id: i64 },
    CountAlbumsOf { parent_type: VlcMlParentType, parent_id: i64 },
}

impl VlcMlListRequest {
    /// Corresponding C `enum vlc_ml_list_queries` code.
    pub const fn query_code(&self) -> VlcMlListQuery {
        match self {
            Self::ListMedia => VlcMlListQuery::ListMedia,
            Self::CountMedia => VlcMlListQuery::CountMedia,
            Self::ListVideos => VlcMlListQuery::ListVideos,
            Self::CountVideos => VlcMlListQuery::CountVideos,
            Self::ListMovies => VlcMlListQuery::ListMovies,
            Self::CountMovies => VlcMlListQuery::CountMovies,
            Self::ListAudios => VlcMlListQuery::ListAudios,
            Self::CountAudios => VlcMlListQuery::CountAudios,
            Self::ListAlbums => VlcMlListQuery::ListAlbums,
            Self::CountAlbums => VlcMlListQuery::CountAlbums,
            Self::ListGenres => VlcMlListQuery::ListGenres,
            Self::CountGenres => VlcMlListQuery::CountGenres,
            Self::ListArtists { .. } => VlcMlListQuery::ListArtists,
            Self::CountArtists { .. } => VlcMlListQuery::CountArtists,
            Self::ListShows => VlcMlListQuery::ListShows,
            Self::CountShows => VlcMlListQuery::CountShows,
            Self::ListGroups => VlcMlListQuery::ListGroups,
            Self::CountGroups => VlcMlListQuery::CountGroups,
            Self::ListPlaylists { .. } => VlcMlListQuery::ListPlaylists,
            Self::CountPlaylists { .. } => VlcMlListQuery::CountPlaylists,
            Self::ListHistory { .. } => VlcMlListQuery::ListHistory,
            Self::CountHistory { .. } => VlcMlListQuery::CountHistory,
            Self::ListVideoHistory => VlcMlListQuery::ListVideoHistory,
            Self::CountVideoHistory => VlcMlListQuery::CountVideoHistory,
            Self::ListAudioHistory => VlcMlListQuery::ListAudioHistory,
            Self::CountAudioHistory => VlcMlListQuery::CountAudioHistory,
            Self::ListEntryPoints { .. } => VlcMlListQuery::ListEntryPoints,
            Self::CountEntryPoints { .. } => VlcMlListQuery::CountEntryPoints,
            Self::ListFolders => VlcMlListQuery::ListFolders,
            Self::CountFolders => VlcMlListQuery::CountFolders,
            Self::ListFoldersByType { .. } => VlcMlListQuery::ListFoldersByType,
            Self::CountFoldersByType { .. } => VlcMlListQuery::CountFoldersByType,
            Self::ListAlbumTracks { .. } => VlcMlListQuery::ListAlbumTracks,
            Self::CountAlbumTracks { .. } => VlcMlListQuery::CountAlbumTracks,
            Self::ListAlbumArtists { .. } => VlcMlListQuery::ListAlbumArtists,
            Self::CountAlbumArtists { .. } => VlcMlListQuery::CountAlbumArtists,
            Self::ListArtistAlbums { .. } => VlcMlListQuery::ListArtistAlbums,
            Self::CountArtistAlbums { .. } => VlcMlListQuery::CountArtistAlbums,
            Self::ListArtistTracks { .. } => VlcMlListQuery::ListArtistTracks,
            Self::CountArtistTracks { .. } => VlcMlListQuery::CountArtistTracks,
            Self::ListGenreArtists { .. } => VlcMlListQuery::ListGenreArtists,
            Self::CountGenreArtists { .. } => VlcMlListQuery::CountGenreArtists,
            Self::ListGenreTracks { .. } => VlcMlListQuery::ListGenreTracks,
            Self::CountGenreTracks { .. } => VlcMlListQuery::CountGenreTracks,
            Self::ListGenreAlbums { .. } => VlcMlListQuery::ListGenreAlbums,
            Self::CountGenreAlbums { .. } => VlcMlListQuery::CountGenreAlbums,
            Self::ListShowEpisodes { .. } => VlcMlListQuery::ListShowEpisodes,
            Self::CountShowEpisodes { .. } => VlcMlListQuery::CountShowEpisodes,
            Self::ListMediaLabels { .. } => VlcMlListQuery::ListMediaLabels,
            Self::CountMediaLabels { .. } => VlcMlListQuery::CountMediaLabels,
            Self::ListMediaBookmarks { .. } => VlcMlListQuery::ListMediaBookmarks,
            Self::ListGroupMedia { .. } => VlcMlListQuery::ListGroupMedia,
            Self::CountGroupMedia { .. } => VlcMlListQuery::CountGroupMedia,
            Self::ListPlaylistMedia { .. } => VlcMlListQuery::ListPlaylistMedia,
            Self::CountPlaylistMedia { .. } => VlcMlListQuery::CountPlaylistMedia,
            Self::ListSubfolders { .. } => VlcMlListQuery::ListSubfolders,
            Self::CountSubfolders { .. } => VlcMlListQuery::CountSubfolders,
            Self::ListFolderMedia { .. } => VlcMlListQuery::ListFolderMedia,
            Self::CountFolderMedia { .. } => VlcMlListQuery::CountFolderMedia,
            Self::ListFavoriteMedia => VlcMlListQuery::ListFavoriteMedia,
            Self::CountFavoriteMedia => VlcMlListQuery::CountFavoriteMedia,
            Self::ListFavoriteVideos => VlcMlListQuery::ListFavoriteVideos,
            Self::CountFavoriteVideos => VlcMlListQuery::CountFavoriteVideos,
            Self::ListFavoriteAudios => VlcMlListQuery::ListFavoriteAudios,
            Self::CountFavoriteAudios => VlcMlListQuery::CountFavoriteAudios,
            Self::ListFavoriteAlbums => VlcMlListQuery::ListFavoriteAlbums,
            Self::CountFavoriteAlbums => VlcMlListQuery::CountFavoriteAlbums,
            Self::ListFavoriteArtists => VlcMlListQuery::ListFavoriteArtists,
            Self::CountFavoriteArtists => VlcMlListQuery::CountFavoriteArtists,
            Self::ListFavoriteGenres => VlcMlListQuery::ListFavoriteGenres,
            Self::CountFavoriteGenres => VlcMlListQuery::CountFavoriteGenres,
            Self::ListFavoritePlaylists => VlcMlListQuery::ListFavoritePlaylists,
            Self::CountFavoritePlaylists => VlcMlListQuery::CountFavoritePlaylists,
            Self::ListFavoriteFolders => VlcMlListQuery::ListFavoriteFolders,
            Self::CountFavoriteFolders => VlcMlListQuery::CountFavoriteFolders,
            Self::ListMediaOf { .. } => VlcMlListQuery::ListMediaOf,
            Self::CountMediaOf { .. } => VlcMlListQuery::CountMediaOf,
            Self::ListVideoOf { .. } => VlcMlListQuery::ListVideoOf,
            Self::CountVideoOf { .. } => VlcMlListQuery::CountVideoOf,
            Self::ListAudioOf { .. } => VlcMlListQuery::ListAudioOf,
            Self::CountAudioOf { .. } => VlcMlListQuery::CountAudioOf,
            Self::ListArtistsOf { .. } => VlcMlListQuery::ListArtistsOf,
            Self::CountArtistsOf { .. } => VlcMlListQuery::CountArtistsOf,
            Self::ListAlbumsOf { .. } => VlcMlListQuery::ListAlbumsOf,
            Self::CountAlbumsOf { .. } => VlcMlListQuery::CountAlbumsOf,
        }
    }
}

/// Typed response returned from [`MediaLibraryBackend::list`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlListResponse {
    Count(usize),
    Media(VlcMlMediaList),
    Albums(VlcMlAlbumList),
    Artists(VlcMlArtistList),
    Genres(VlcMlGenreList),
    Shows(VlcMlShowList),
    Groups(VlcMlGroupList),
    Playlists(VlcMlPlaylistList),
    Folders(VlcMlFolderList),
    Labels(VlcMlLabelList),
    Bookmarks(VlcMlBookmarkList),
}

/// Control operation codes (`enum vlc_ml_control`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlControlQuery {
    AddFolder = 0,
    RemoveFolder,
    BanFolder,
    UnbanFolder,
    IsIndexed,
    ReloadFolder,
    SetFolderPublic,
    SetFolderPrivate,
    PauseBackground,
    ResumeBackground,
    ClearHistory,
    NewExternalMedia,
    NewStream,
    RemoveStream,
    MediaUpdateProgress,
    MediaGetMediaPlaybackState,
    MediaSetMediaPlaybackState,
    MediaGetAllMediaPlaybackStates,
    MediaSetAllMediaPlaybackStates,
    MediaSetThumbnail,
    MediaSetGenreThumbnail,
    MediaGenerateThumbnail,
    MediaAddExternalMrl,
    MediaSetType,
    MediaSetPlayed,
    MediaSetFavorite,
    MediaAddLabel,
    MediaRemoveLabel,
    MediaAddBookmark,
    MediaRemoveBookmark,
    MediaRemoveAllBookmarks,
    MediaUpdateBookmark,
    PlaylistCreate,
    PlaylistDelete,
    PlaylistAppend,
    PlaylistInsert,
    PlaylistMove,
    PlaylistRemove,
    PlaylistRename,
    FolderSetFavorite,
    ArtistSetFavorite,
    AlbumSetFavorite,
    GenreSetFavorite,
    PlaylistSetFavorite,
    ClearHistoryByMediaType,
}

/// Typed control command for [`MediaLibraryBackend::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControlRequest {
    AddFolder { mrl: String },
    RemoveFolder { mrl: String },
    BanFolder { mrl: String },
    UnbanFolder { mrl: String },
    IsIndexed { mrl: String },
    /// `mrl == None` reloads all folders.
    ReloadFolder { mrl: Option<String> },
    SetFolderPublic { mrl: String },
    SetFolderPrivate { mrl: String },
    PauseBackground,
    ResumeBackground,
    ClearHistory { history_type: VlcMlHistoryType },
    NewExternalMedia { mrl: String },
    NewStream { mrl: String },
    RemoveStream { media_id: i64 },
    MediaUpdateProgress { media_id: i64, progress: f64 },
    MediaGetPlaybackState { media_id: i64, state: VlcMlPlaybackState },
    MediaSetPlaybackState { media_id: i64, state: VlcMlPlaybackState, value: Option<String> },
    MediaGetAllPlaybackStates { media_id: i64 },
    MediaSetAllPlaybackStates { media_id: i64, states: VlcMlPlaybackStatesAll },
    MediaSetThumbnail { media_id: i64, mrl: String, size_type: VlcMlThumbnailSize },
    MediaSetGenreThumbnail { genre_id: i64, mrl: String, size_type: VlcMlThumbnailSize },
    MediaGenerateThumbnail {
        media_id: i64,
        size_type: VlcMlThumbnailSize,
        desired_width: u32,
        desired_height: u32,
        position: f64,
    },
    MediaAddExternalMrl { media_id: i64, mrl: String, file_type: VlcMlFileType },
    MediaSetType { media_id: i64, media_type: VlcMlMediaType },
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
    PlaylistAppend { playlist_id: i64, media_ids: Vec<i64> },
    PlaylistInsert { playlist_id: i64, media_ids: Vec<i64>, position: u32 },
    PlaylistMove { playlist_id: i64, from: u32, to: u32, count: u32 },
    PlaylistRemove { playlist_id: i64, position: u32, count: u32 },
    PlaylistRename { playlist_id: i64, name: String },
    FolderSetFavorite { mrl: String, favorite: bool },
    ArtistSetFavorite { artist_id: i64, favorite: bool },
    AlbumSetFavorite { album_id: i64, favorite: bool },
    GenreSetFavorite { genre_id: i64, favorite: bool },
    PlaylistSetFavorite { playlist_id: i64, favorite: bool },
    ClearHistoryByMediaType { media_type: VlcMlMediaType },
}

impl VlcMlControlRequest {
    /// Corresponding C `enum vlc_ml_control` code.
    pub const fn control_code(&self) -> VlcMlControlQuery {
        match self {
            Self::AddFolder { .. } => VlcMlControlQuery::AddFolder,
            Self::RemoveFolder { .. } => VlcMlControlQuery::RemoveFolder,
            Self::BanFolder { .. } => VlcMlControlQuery::BanFolder,
            Self::UnbanFolder { .. } => VlcMlControlQuery::UnbanFolder,
            Self::IsIndexed { .. } => VlcMlControlQuery::IsIndexed,
            Self::ReloadFolder { .. } => VlcMlControlQuery::ReloadFolder,
            Self::SetFolderPublic { .. } => VlcMlControlQuery::SetFolderPublic,
            Self::SetFolderPrivate { .. } => VlcMlControlQuery::SetFolderPrivate,
            Self::PauseBackground => VlcMlControlQuery::PauseBackground,
            Self::ResumeBackground => VlcMlControlQuery::ResumeBackground,
            Self::ClearHistory { .. } => VlcMlControlQuery::ClearHistory,
            Self::NewExternalMedia { .. } => VlcMlControlQuery::NewExternalMedia,
            Self::NewStream { .. } => VlcMlControlQuery::NewStream,
            Self::RemoveStream { .. } => VlcMlControlQuery::RemoveStream,
            Self::MediaUpdateProgress { .. } => VlcMlControlQuery::MediaUpdateProgress,
            Self::MediaGetPlaybackState { .. } => VlcMlControlQuery::MediaGetMediaPlaybackState,
            Self::MediaSetPlaybackState { .. } => VlcMlControlQuery::MediaSetMediaPlaybackState,
            Self::MediaGetAllPlaybackStates { .. } => VlcMlControlQuery::MediaGetAllMediaPlaybackStates,
            Self::MediaSetAllPlaybackStates { .. } => VlcMlControlQuery::MediaSetAllMediaPlaybackStates,
            Self::MediaSetThumbnail { .. } => VlcMlControlQuery::MediaSetThumbnail,
            Self::MediaSetGenreThumbnail { .. } => VlcMlControlQuery::MediaSetGenreThumbnail,
            Self::MediaGenerateThumbnail { .. } => VlcMlControlQuery::MediaGenerateThumbnail,
            Self::MediaAddExternalMrl { .. } => VlcMlControlQuery::MediaAddExternalMrl,
            Self::MediaSetType { .. } => VlcMlControlQuery::MediaSetType,
            Self::MediaSetPlayed { .. } => VlcMlControlQuery::MediaSetPlayed,
            Self::MediaSetFavorite { .. } => VlcMlControlQuery::MediaSetFavorite,
            Self::MediaAddLabel { .. } => VlcMlControlQuery::MediaAddLabel,
            Self::MediaRemoveLabel { .. } => VlcMlControlQuery::MediaRemoveLabel,
            Self::MediaAddBookmark { .. } => VlcMlControlQuery::MediaAddBookmark,
            Self::MediaRemoveBookmark { .. } => VlcMlControlQuery::MediaRemoveBookmark,
            Self::MediaRemoveAllBookmarks { .. } => VlcMlControlQuery::MediaRemoveAllBookmarks,
            Self::MediaUpdateBookmark { .. } => VlcMlControlQuery::MediaUpdateBookmark,
            Self::PlaylistCreate { .. } => VlcMlControlQuery::PlaylistCreate,
            Self::PlaylistDelete { .. } => VlcMlControlQuery::PlaylistDelete,
            Self::PlaylistAppend { .. } => VlcMlControlQuery::PlaylistAppend,
            Self::PlaylistInsert { .. } => VlcMlControlQuery::PlaylistInsert,
            Self::PlaylistMove { .. } => VlcMlControlQuery::PlaylistMove,
            Self::PlaylistRemove { .. } => VlcMlControlQuery::PlaylistRemove,
            Self::PlaylistRename { .. } => VlcMlControlQuery::PlaylistRename,
            Self::FolderSetFavorite { .. } => VlcMlControlQuery::FolderSetFavorite,
            Self::ArtistSetFavorite { .. } => VlcMlControlQuery::ArtistSetFavorite,
            Self::AlbumSetFavorite { .. } => VlcMlControlQuery::AlbumSetFavorite,
            Self::GenreSetFavorite { .. } => VlcMlControlQuery::GenreSetFavorite,
            Self::PlaylistSetFavorite { .. } => VlcMlControlQuery::PlaylistSetFavorite,
            Self::ClearHistoryByMediaType { .. } => VlcMlControlQuery::ClearHistoryByMediaType,
        }
    }
}

/// Typed response returned from [`MediaLibraryBackend::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControlResponse {
    Unit,
    Bool(bool),
    Media(VlcMlMedia),
    Playlist(VlcMlPlaylist),
    PlaybackState(Option<String>),
    AllPlaybackStates(VlcMlPlaybackStatesAll),
}

/// Event kind (`enum vlc_ml_event_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded = 0,
    MediaUpdated,
    MediaDeleted,
    ArtistAdded,
    ArtistUpdated,
    ArtistDeleted,
    AlbumAdded,
    AlbumUpdated,
    AlbumDeleted,
    GroupAdded,
    GroupUpdated,
    GroupDeleted,
    PlaylistAdded,
    PlaylistUpdated,
    PlaylistDeleted,
    GenreAdded,
    GenreUpdated,
    GenreDeleted,
    BookmarksAdded,
    BookmarksUpdated,
    BookmarksDeleted,
    FolderAdded,
    FolderUpdated,
    FolderDeleted,
    DiscoveryStarted,
    DiscoveryProgress,
    DiscoveryCompleted,
    DiscoveryFailed,
    EntryPointAdded,
    EntryPointRemoved,
    EntryPointBanned,
    EntryPointUnbanned,
    BackgroundIdleChanged,
    ParsingProgressUpdated,
    MediaThumbnailGenerated,
    HistoryChanged,
    RescanStarted,
    FavoritesChanged,
}

/// Entity payload for `*_ADDED` creation events (`vlc_ml_event_t::creation`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlCreatedEntity {
    Media(Box<VlcMlMedia>),
    Artist(Box<VlcMlArtist>),
    Album(Box<VlcMlAlbum>),
    Group(Box<VlcMlGroup>),
    Playlist(Box<VlcMlPlaylist>),
    Genre(Box<VlcMlGenre>),
    Bookmark(Box<VlcMlBookmark>),
    Folder(Box<VlcMlFolder>),
}

/// Entity type tag for `*_UPDATED` and `*_DELETED` events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEntityKind {
    Media,
    Artist,
    Album,
    Group,
    Playlist,
    Genre,
    Bookmarks,
    Folder,
}

/// Typed event payload corresponding to `vlc_ml_event_t`'s union.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEventPayload {
    None,
    Creation(VlcMlCreatedEntity),
    Modification { entity_id: i64 },
    Deletion { entity_id: i64 },
    DiscoveryProgress { entry_point: String },
    DiscoveryFailed { entry_point: String },
    EntryPointAdded { entry_point: String, success: bool },
    EntryPointRemoved { entry_point: String, success: bool },
    EntryPointBanned { entry_point: String, success: bool },
    EntryPointUnbanned { entry_point: String, success: bool },
    BackgroundIdleChanged { idle: bool },
    ParsingProgressUpdated { percent: u8 },
    MediaThumbnailGenerated {
        media: Box<VlcMlMedia>,
        size: VlcMlThumbnailSize,
        success: bool,
    },
    HistoryChanged { history_type: VlcMlHistoryType },
    FavoritesChanged {
        entity_id: i64,
        entity_type: VlcMlParentType,
        favorite: bool,
    },
}

/// Media library event (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlEvent {
    pub event_type: VlcMlEventType,
    pub payload: VlcMlEventPayload,
}

impl VlcMlEvent {
    /// Construct an entity creation event (`*_ADDED`).
    pub fn created(entity: VlcMlCreatedEntity) -> Self {
        let event_type = match &entity {
            VlcMlCreatedEntity::Media(_) => VlcMlEventType::MediaAdded,
            VlcMlCreatedEntity::Artist(_) => VlcMlEventType::ArtistAdded,
            VlcMlCreatedEntity::Album(_) => VlcMlEventType::AlbumAdded,
            VlcMlCreatedEntity::Group(_) => VlcMlEventType::GroupAdded,
            VlcMlCreatedEntity::Playlist(_) => VlcMlEventType::PlaylistAdded,
            VlcMlCreatedEntity::Genre(_) => VlcMlEventType::GenreAdded,
            VlcMlCreatedEntity::Bookmark(_) => VlcMlEventType::BookmarksAdded,
            VlcMlCreatedEntity::Folder(_) => VlcMlEventType::FolderAdded,
        };
        Self {
            event_type,
            payload: VlcMlEventPayload::Creation(entity),
        }
    }

    /// Construct an entity modification event (`*_UPDATED`).
    pub const fn updated(kind: VlcMlEntityKind, entity_id: i64) -> Self {
        let event_type = match kind {
            VlcMlEntityKind::Media => VlcMlEventType::MediaUpdated,
            VlcMlEntityKind::Artist => VlcMlEventType::ArtistUpdated,
            VlcMlEntityKind::Album => VlcMlEventType::AlbumUpdated,
            VlcMlEntityKind::Group => VlcMlEventType::GroupUpdated,
            VlcMlEntityKind::Playlist => VlcMlEventType::PlaylistUpdated,
            VlcMlEntityKind::Genre => VlcMlEventType::GenreUpdated,
            VlcMlEntityKind::Bookmarks => VlcMlEventType::BookmarksUpdated,
            VlcMlEntityKind::Folder => VlcMlEventType::FolderUpdated,
        };
        Self {
            event_type,
            payload: VlcMlEventPayload::Modification { entity_id },
        }
    }

    /// Construct an entity deletion event (`*_DELETED`).
    pub const fn deleted(kind: VlcMlEntityKind, entity_id: i64) -> Self {
        let event_type = match kind {
            VlcMlEntityKind::Media => VlcMlEventType::MediaDeleted,
            VlcMlEntityKind::Artist => VlcMlEventType::ArtistDeleted,
            VlcMlEntityKind::Album => VlcMlEventType::AlbumDeleted,
            VlcMlEntityKind::Group => VlcMlEventType::GroupDeleted,
            VlcMlEntityKind::Playlist => VlcMlEventType::PlaylistDeleted,
            VlcMlEntityKind::Genre => VlcMlEventType::GenreDeleted,
            VlcMlEntityKind::Bookmarks => VlcMlEventType::BookmarksDeleted,
            VlcMlEntityKind::Folder => VlcMlEventType::FolderDeleted,
        };
        Self {
            event_type,
            payload: VlcMlEventPayload::Deletion { entity_id },
        }
    }
}

/// Opaque callback registration handle (`vlc_ml_event_callback_t*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMlEventCallbackToken(pub u64);

/// Event callback closure type (`vlc_ml_callback_t`).
pub type VlcMlCallback = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// Thread-safe callback dispatcher supporting both external unregistration and
/// synchronous unregistration from within an active callback invocation
/// (`vlc_ml_event_register_callback`, `vlc_ml_event_unregister_callback`,
/// `vlc_ml_event_unregister_from_callback`).
#[derive(Default)]
pub struct VlcMlEventBus {
    inner: Mutex<EventBusState>,
}

#[derive(Default)]
struct EventBusState {
    next_id: u64,
    callbacks: HashMap<u64, VlcMlCallback>,
    dispatching: bool,
    pending_removals: Vec<u64>,
}

impl VlcMlEventBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a callback (`vlc_ml_event_register_callback`).
    pub fn register(&self, callback: VlcMlCallback) -> VlcResult<VlcMlEventCallbackToken> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
        guard.next_id = guard.next_id.saturating_add(1);
        let id = guard.next_id;
        guard.callbacks.insert(id, callback);
        Ok(VlcMlEventCallbackToken(id))
    }

    /// Unregister a callback outside of a callback invocation (`vlc_ml_event_unregister_callback`).
    pub fn unregister(&self, token: VlcMlEventCallbackToken) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
        if guard.dispatching {
            guard.pending_removals.push(token.0);
            return Ok(());
        }
        if guard.callbacks.remove(&token.0).is_some() {
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("callback token {} not registered", token.0)))
        }
    }

    /// Unregister a callback synchronously from inside the callback itself
    /// (`vlc_ml_event_unregister_from_callback`).
    pub fn unregister_from_callback(&self, token: VlcMlEventCallbackToken) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
        if guard.dispatching {
            guard.pending_removals.push(token.0);
            Ok(())
        } else {
            guard.callbacks.remove(&token.0);
            Ok(())
        }
    }

    /// Emit an event (`vlc_medialibrary_callbacks_t::pf_send_event`).
    pub fn send_event(&self, event: &VlcMlEvent) -> VlcResult<()> {
        let snapshot: Vec<(u64, VlcMlCallback)> = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
            guard.dispatching = true;
            guard.callbacks.iter().map(|(&id, cb)| (id, Arc::clone(cb))).collect()
        };

        for (id, cb) in snapshot {
            let still_active = {
                let guard = self
                    .inner
                    .lock()
                    .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
                !guard.pending_removals.contains(&id)
            };
            if still_active {
                cb(event);
            }
        }

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("event bus mutex poisoned".into()))?;
        guard.dispatching = false;
        let removals = std::mem::take(&mut guard.pending_removals);
        for id in removals {
            guard.callbacks.remove(&id);
        }
        Ok(())
    }

    /// Number of currently registered callbacks.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.callbacks.len()).unwrap_or(0)
    }

    /// Returns `true` if no callbacks are registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Safe backend interface corresponding to `struct vlc_medialibrary_module_t`
/// (`pf_control`, `pf_list`, `pf_get`, and callback registration).
pub trait MediaLibraryBackend {
    fn control(&mut self, request: VlcMlControlRequest) -> VlcResult<VlcMlControlResponse>;

    fn list(
        &self,
        request: VlcMlListRequest,
        params: Option<&VlcMlQueryParams>,
    ) -> VlcResult<VlcMlListResponse>;

    fn get(&self, request: VlcMlGetRequest) -> VlcResult<VlcMlGetResponse>;

    fn register_callback(&mut self, callback: VlcMlCallback) -> VlcResult<VlcMlEventCallbackToken>;

    fn unregister_callback(&mut self, token: VlcMlEventCallbackToken) -> VlcResult<()>;

    fn unregister_from_callback(&mut self, token: VlcMlEventCallbackToken) -> VlcResult<()>;
}

/// Explicit release helper matching C's `vlc_ml_release` `_Generic` dispatch.
/// In Rust, ownership drops values automatically; this helper makes C ports explicit.
pub fn vlc_ml_release<T>(value: T) {
    drop(value);
}

/// High-level media library client (`vlc_medialibrary_t`) providing safe Rust methods
/// for every `static inline` helper in `include/vlc_media_library.h`.
#[derive(Debug)]
pub struct VlcMediaLibrary<B: MediaLibraryBackend> {
    backend: B,
}

impl<B: MediaLibraryBackend> VlcMediaLibrary<B> {
    /// Wrap a media library backend (`libvlc_MlCreate` / `vlc_ml_instance_get`).
    pub const fn new(backend: B) -> Self {
        Self { backend }
    }

    /// Access the underlying backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably access the underlying backend.
    pub const fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Consume the wrapper and release the backend (`libvlc_MlRelease`).
    pub fn release(self) -> B {
        self.backend
    }

    /// Generic control dispatch (`vlc_ml_control`).
    pub fn control(&mut self, request: VlcMlControlRequest) -> VlcResult<VlcMlControlResponse> {
        self.backend.control(request)
    }

    /// Generic list/count dispatch (`vlc_ml_list`).
    pub fn list(
        &self,
        request: VlcMlListRequest,
        params: Option<&VlcMlQueryParams>,
    ) -> VlcResult<VlcMlListResponse> {
        self.backend.list(request, params)
    }

    /// Generic single-entity lookup (`vlc_ml_get`).
    pub fn get(&self, request: VlcMlGetRequest) -> VlcResult<VlcMlGetResponse> {
        self.backend.get(request)
    }

    /// Register an event callback (`vlc_ml_event_register_callback`).
    pub fn event_register_callback(
        &mut self,
        callback: VlcMlCallback,
    ) -> VlcResult<VlcMlEventCallbackToken> {
        self.backend.register_callback(callback)
    }

    /// Unregister an event callback (`vlc_ml_event_unregister_callback`).
    pub fn event_unregister_callback(&mut self, token: VlcMlEventCallbackToken) -> VlcResult<()> {
        self.backend.unregister_callback(token)
    }

    /// Unregister an event callback from inside the callback (`vlc_ml_event_unregister_from_callback`).
    pub fn event_unregister_from_callback(
        &mut self,
        token: VlcMlEventCallbackToken,
    ) -> VlcResult<()> {
        self.backend.unregister_from_callback(token)
    }

    fn expect_unit(resp: VlcMlControlResponse) -> VlcResult<()> {
        match resp {
            VlcMlControlResponse::Unit => Ok(()),
            other => Err(VlcError::Generic(format!("unexpected control response: {other:?}"))),
        }
    }

    fn expect_count(resp: VlcMlListResponse) -> usize {
        match resp {
            VlcMlListResponse::Count(n) => n,
            _ => 0,
        }
    }

    fn expect_media_list(resp: VlcMlListResponse) -> Option<VlcMlMediaList> {
        match resp {
            VlcMlListResponse::Media(v) => Some(v),
            _ => None,
        }
    }

    fn expect_album_list(resp: VlcMlListResponse) -> Option<VlcMlAlbumList> {
        match resp {
            VlcMlListResponse::Albums(v) => Some(v),
            _ => None,
        }
    }

    fn expect_artist_list(resp: VlcMlListResponse) -> Option<VlcMlArtistList> {
        match resp {
            VlcMlListResponse::Artists(v) => Some(v),
            _ => None,
        }
    }

    fn expect_genre_list(resp: VlcMlListResponse) -> Option<VlcMlGenreList> {
        match resp {
            VlcMlListResponse::Genres(v) => Some(v),
            _ => None,
        }
    }

    fn expect_show_list(resp: VlcMlListResponse) -> Option<VlcMlShowList> {
        match resp {
            VlcMlListResponse::Shows(v) => Some(v),
            _ => None,
        }
    }

    fn expect_group_list(resp: VlcMlListResponse) -> Option<VlcMlGroupList> {
        match resp {
            VlcMlListResponse::Groups(v) => Some(v),
            _ => None,
        }
    }

    fn expect_playlist_list(resp: VlcMlListResponse) -> Option<VlcMlPlaylistList> {
        match resp {
            VlcMlListResponse::Playlists(v) => Some(v),
            _ => None,
        }
    }

    fn expect_folder_list(resp: VlcMlListResponse) -> Option<VlcMlFolderList> {
        match resp {
            VlcMlListResponse::Folders(v) => Some(v),
            _ => None,
        }
    }

    // -------------------------------------------------------------------------
    // Folder / Entry-point / Background / History controls
    // -------------------------------------------------------------------------

    pub fn add_folder(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::AddFolder { mrl: mrl.into() })?)
    }

    pub fn remove_folder(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::RemoveFolder { mrl: mrl.into() })?)
    }

    pub fn ban_folder(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::BanFolder { mrl: mrl.into() })?)
    }

    pub fn unban_folder(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::UnbanFolder { mrl: mrl.into() })?)
    }

    pub fn is_indexed(&mut self, mrl: impl Into<String>) -> VlcResult<bool> {
        match self.control(VlcMlControlRequest::IsIndexed { mrl: mrl.into() })? {
            VlcMlControlResponse::Bool(v) => Ok(v),
            other => Err(VlcError::Generic(format!("unexpected is_indexed response: {other:?}"))),
        }
    }

    pub fn reload_folder(&mut self, mrl: Option<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::ReloadFolder { mrl })?)
    }

    pub fn set_folder_public(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::SetFolderPublic { mrl: mrl.into() })?)
    }

    pub fn set_folder_private(&mut self, mrl: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::SetFolderPrivate { mrl: mrl.into() })?)
    }

    pub fn pause_background(&mut self) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PauseBackground)?)
    }

    pub fn resume_background(&mut self) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::ResumeBackground)?)
    }

    pub fn clear_history(&mut self, history_type: VlcMlHistoryType) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::ClearHistory { history_type })?)
    }

    pub fn clear_history_by_media_type(&mut self, media_type: VlcMlMediaType) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::ClearHistoryByMediaType { media_type })?,
        )
    }

    // -------------------------------------------------------------------------
    // Media & Stream controls
    // -------------------------------------------------------------------------

    pub fn new_external_media(&mut self, mrl: impl Into<String>) -> Option<VlcMlMedia> {
        match self.control(VlcMlControlRequest::NewExternalMedia { mrl: mrl.into() }) {
            Ok(VlcMlControlResponse::Media(m)) => Some(m),
            _ => None,
        }
    }

    pub fn new_stream(&mut self, mrl: impl Into<String>) -> Option<VlcMlMedia> {
        match self.control(VlcMlControlRequest::NewStream { mrl: mrl.into() }) {
            Ok(VlcMlControlResponse::Media(m)) => Some(m),
            _ => None,
        }
    }

    pub fn remove_stream(&mut self, media_id: i64) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::RemoveStream { media_id })?)
    }

    pub fn media_add_label(&mut self, media_id: i64, label: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaAddLabel {
                media_id,
                label: label.into(),
            })?,
        )
    }

    pub fn media_remove_label(&mut self, media_id: i64, label: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaRemoveLabel {
                media_id,
                label: label.into(),
            })?,
        )
    }

    pub fn media_update_progress(&mut self, media_id: i64, progress: f64) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaUpdateProgress { media_id, progress })?,
        )
    }

    pub fn media_get_playback_state(
        &mut self,
        media_id: i64,
        state: VlcMlPlaybackState,
    ) -> VlcResult<Option<String>> {
        match self.control(VlcMlControlRequest::MediaGetPlaybackState { media_id, state })? {
            VlcMlControlResponse::PlaybackState(v) => Ok(v),
            other => Err(VlcError::Generic(format!("unexpected playback state response: {other:?}"))),
        }
    }

    pub fn media_set_playback_state(
        &mut self,
        media_id: i64,
        state: VlcMlPlaybackState,
        value: Option<String>,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaSetPlaybackState {
            media_id,
            state,
            value,
        })?)
    }

    pub fn media_get_all_playback_pref(
        &mut self,
        media_id: i64,
    ) -> VlcResult<VlcMlPlaybackStatesAll> {
        match self.control(VlcMlControlRequest::MediaGetAllPlaybackStates { media_id })? {
            VlcMlControlResponse::AllPlaybackStates(v) => Ok(v),
            other => Err(VlcError::Generic(format!("unexpected playback states response: {other:?}"))),
        }
    }

    pub fn media_set_all_playback_states(
        &mut self,
        media_id: i64,
        states: VlcMlPlaybackStatesAll,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaSetAllPlaybackStates {
            media_id,
            states,
        })?)
    }

    pub fn media_set_thumbnail(
        &mut self,
        media_id: i64,
        mrl: impl Into<String>,
        size_type: VlcMlThumbnailSize,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaSetThumbnail {
            media_id,
            mrl: mrl.into(),
            size_type,
        })?)
    }

    pub fn media_set_genre_thumbnail(
        &mut self,
        genre_id: i64,
        mrl: impl Into<String>,
        size_type: VlcMlThumbnailSize,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaSetGenreThumbnail {
            genre_id,
            mrl: mrl.into(),
            size_type,
        })?)
    }

    pub fn media_generate_thumbnail(
        &mut self,
        media_id: i64,
        size_type: VlcMlThumbnailSize,
        desired_width: u32,
        desired_height: u32,
        position: f64,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaGenerateThumbnail {
            media_id,
            size_type,
            desired_width,
            desired_height,
            position,
        })?)
    }

    pub fn media_add_external_mrl(
        &mut self,
        media_id: i64,
        mrl: impl Into<String>,
        file_type: VlcMlFileType,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaAddExternalMrl {
            media_id,
            mrl: mrl.into(),
            file_type,
        })?)
    }

    pub fn media_set_type(&mut self, media_id: i64, media_type: VlcMlMediaType) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaSetType {
                media_id,
                media_type,
            })?,
        )
    }

    pub fn media_set_played(&mut self, media_id: i64, played: bool) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaSetPlayed { media_id, played })?,
        )
    }

    pub fn media_set_favorite(&mut self, media_id: i64, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaSetFavorite { media_id, favorite })?,
        )
    }

    // -------------------------------------------------------------------------
    // Bookmarks
    // -------------------------------------------------------------------------

    pub fn list_media_bookmarks(
        &self,
        params: Option<&VlcMlQueryParams>,
        media_id: i64,
    ) -> Option<VlcMlBookmarkList> {
        match self.list(VlcMlListRequest::ListMediaBookmarks { media_id }, params) {
            Ok(VlcMlListResponse::Bookmarks(v)) => Some(v),
            _ => None,
        }
    }

    pub fn media_add_bookmark(&mut self, media_id: i64, time: i64) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaAddBookmark { media_id, time })?)
    }

    pub fn media_remove_bookmark(&mut self, media_id: i64, time: i64) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaRemoveBookmark { media_id, time })?,
        )
    }

    pub fn media_update_bookmark(
        &mut self,
        media_id: i64,
        time: i64,
        name: Option<String>,
        description: Option<String>,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::MediaUpdateBookmark {
            media_id,
            time,
            name,
            description,
        })?)
    }

    pub fn media_remove_all_bookmarks(&mut self, media_id: i64) -> VlcResult<()> {
        Self::expect_unit(
            self.control(VlcMlControlRequest::MediaRemoveAllBookmarks { media_id })?,
        )
    }

    // -------------------------------------------------------------------------
    // Playlists
    // -------------------------------------------------------------------------

    pub fn playlist_create(&mut self, name: impl Into<String>) -> Option<VlcMlPlaylist> {
        match self.control(VlcMlControlRequest::PlaylistCreate { name: name.into() }) {
            Ok(VlcMlControlResponse::Playlist(p)) => Some(p),
            _ => None,
        }
    }

    pub fn playlist_delete(&mut self, playlist_id: i64) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistDelete { playlist_id })?)
    }

    pub fn playlist_append(&mut self, playlist_id: i64, media_ids: &[i64]) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistAppend {
            playlist_id,
            media_ids: media_ids.to_vec(),
        })?)
    }

    pub fn playlist_insert(
        &mut self,
        playlist_id: i64,
        media_ids: &[i64],
        position: u32,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistInsert {
            playlist_id,
            media_ids: media_ids.to_vec(),
            position,
        })?)
    }

    pub fn playlist_move(
        &mut self,
        playlist_id: i64,
        from: u32,
        to: u32,
        count: u32,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistMove {
            playlist_id,
            from,
            to,
            count,
        })?)
    }

    pub fn playlist_remove(
        &mut self,
        playlist_id: i64,
        position: u32,
        count: u32,
    ) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistRemove {
            playlist_id,
            position,
            count,
        })?)
    }

    pub fn playlist_rename(&mut self, playlist_id: i64, name: impl Into<String>) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistRename {
            playlist_id,
            name: name.into(),
        })?)
    }

    // -------------------------------------------------------------------------
    // Getters (`vlc_ml_get_*`)
    // -------------------------------------------------------------------------

    pub fn get_media(&self, media_id: i64) -> Option<VlcMlMedia> {
        match self.get(VlcMlGetRequest::Media(media_id)) {
            Ok(VlcMlGetResponse::Media(m)) => Some(m),
            _ => None,
        }
    }

    pub fn get_media_by_mrl(&self, mrl: impl Into<String>) -> Option<VlcMlMedia> {
        match self.get(VlcMlGetRequest::MediaByMrl(mrl.into())) {
            Ok(VlcMlGetResponse::Media(m)) => Some(m),
            _ => None,
        }
    }

    pub fn get_input_item(&self, media_id: i64) -> Option<VlcMlInputItemRef> {
        match self.get(VlcMlGetRequest::InputItem(media_id)) {
            Ok(VlcMlGetResponse::InputItem(item)) => Some(item),
            _ => None,
        }
    }

    pub fn get_input_item_by_mrl(&self, mrl: impl Into<String>) -> Option<VlcMlInputItemRef> {
        match self.get(VlcMlGetRequest::InputItemByMrl(mrl.into())) {
            Ok(VlcMlGetResponse::InputItem(item)) => Some(item),
            _ => None,
        }
    }

    pub fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum> {
        match self.get(VlcMlGetRequest::Album(album_id)) {
            Ok(VlcMlGetResponse::Album(a)) => Some(a),
            _ => None,
        }
    }

    pub fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist> {
        match self.get(VlcMlGetRequest::Artist(artist_id)) {
            Ok(VlcMlGetResponse::Artist(a)) => Some(a),
            _ => None,
        }
    }

    pub fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre> {
        match self.get(VlcMlGetRequest::Genre(genre_id)) {
            Ok(VlcMlGetResponse::Genre(g)) => Some(g),
            _ => None,
        }
    }

    pub fn get_show(&self, show_id: i64) -> Option<VlcMlShow> {
        match self.get(VlcMlGetRequest::Show(show_id)) {
            Ok(VlcMlGetResponse::Show(s)) => Some(s),
            _ => None,
        }
    }

    pub fn get_group(&self, group_id: i64) -> Option<VlcMlGroup> {
        match self.get(VlcMlGetRequest::Group(group_id)) {
            Ok(VlcMlGetResponse::Group(g)) => Some(g),
            _ => None,
        }
    }

    pub fn get_folder(&self, folder_id: i64) -> Option<VlcMlFolder> {
        match self.get(VlcMlGetRequest::Folder(folder_id)) {
            Ok(VlcMlGetResponse::Folder(f)) => Some(f),
            _ => None,
        }
    }

    pub fn get_playlist(&self, playlist_id: i64) -> Option<VlcMlPlaylist> {
        match self.get(VlcMlGetRequest::Playlist(playlist_id)) {
            Ok(VlcMlGetResponse::Playlist(p)) => Some(p),
            _ => None,
        }
    }

    // -------------------------------------------------------------------------
    // Children / Parent-scoped listings (`vlc_ml_*_of`)
    // -------------------------------------------------------------------------

    pub fn list_media_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListMediaOf { parent_type, parent_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_media_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountMediaOf { parent_type, parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_video_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListVideoOf { parent_type, parent_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_video_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountVideoOf { parent_type, parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_audio_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListAudioOf { parent_type, parent_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_audio_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountAudioOf { parent_type, parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_artist_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<VlcMlArtistList> {
        self.list(VlcMlListRequest::ListArtistsOf { parent_type, parent_id }, params)
            .ok()
            .and_then(Self::expect_artist_list)
    }

    pub fn count_artists_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountArtistsOf { parent_type, parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_albums_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<VlcMlAlbumList> {
        self.list(VlcMlListRequest::ListAlbumsOf { parent_type, parent_id }, params)
            .ok()
            .and_then(Self::expect_album_list)
    }

    pub fn count_albums_of(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountAlbumsOf { parent_type, parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Album / Artist / Genre / Show / Media listings
    // -------------------------------------------------------------------------

    pub fn list_album_tracks(
        &self,
        params: Option<&VlcMlQueryParams>,
        album_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListAlbumTracks { album_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_album_tracks(&self, params: Option<&VlcMlQueryParams>, album_id: i64) -> usize {
        self.list(VlcMlListRequest::CountAlbumTracks { album_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_album_artists(
        &self,
        params: Option<&VlcMlQueryParams>,
        album_id: i64,
    ) -> Option<VlcMlArtistList> {
        self.list(VlcMlListRequest::ListAlbumArtists { album_id }, params)
            .ok()
            .and_then(Self::expect_artist_list)
    }

    pub fn count_album_artists(&self, params: Option<&VlcMlQueryParams>, album_id: i64) -> usize {
        self.list(VlcMlListRequest::CountAlbumArtists { album_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_artist_albums(
        &self,
        params: Option<&VlcMlQueryParams>,
        artist_id: i64,
    ) -> Option<VlcMlAlbumList> {
        self.list(VlcMlListRequest::ListArtistAlbums { artist_id }, params)
            .ok()
            .and_then(Self::expect_album_list)
    }

    pub fn count_artist_albums(&self, params: Option<&VlcMlQueryParams>, artist_id: i64) -> usize {
        self.list(VlcMlListRequest::CountArtistAlbums { artist_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_artist_tracks(
        &self,
        params: Option<&VlcMlQueryParams>,
        artist_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListArtistTracks { artist_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_artist_tracks(&self, params: Option<&VlcMlQueryParams>, artist_id: i64) -> usize {
        self.list(VlcMlListRequest::CountArtistTracks { artist_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_media(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListMedia, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_media(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountMedia, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_video_media(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListVideos, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_video_media(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountVideos, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_audio_media(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListAudios, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_audio_media(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountAudios, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_albums(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlAlbumList> {
        self.list(VlcMlListRequest::ListAlbums, params)
            .ok()
            .and_then(Self::expect_album_list)
    }

    pub fn count_albums(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountAlbums, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_genres(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlGenreList> {
        self.list(VlcMlListRequest::ListGenres, params)
            .ok()
            .and_then(Self::expect_genre_list)
    }

    pub fn count_genres(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountGenres, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_artists(
        &self,
        params: Option<&VlcMlQueryParams>,
        include_all: bool,
    ) -> Option<VlcMlArtistList> {
        self.list(VlcMlListRequest::ListArtists { include_all }, params)
            .ok()
            .and_then(Self::expect_artist_list)
    }

    pub fn count_artists(&self, params: Option<&VlcMlQueryParams>, include_all: bool) -> usize {
        self.list(VlcMlListRequest::CountArtists { include_all }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_shows(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlShowList> {
        self.list(VlcMlListRequest::ListShows, params)
            .ok()
            .and_then(Self::expect_show_list)
    }

    pub fn count_shows(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountShows, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_movies(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListMovies, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_movies(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountMovies, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_genre_artists(
        &self,
        params: Option<&VlcMlQueryParams>,
        genre_id: i64,
    ) -> Option<VlcMlArtistList> {
        self.list(VlcMlListRequest::ListGenreArtists { genre_id }, params)
            .ok()
            .and_then(Self::expect_artist_list)
    }

    pub fn count_genre_artists(&self, params: Option<&VlcMlQueryParams>, genre_id: i64) -> usize {
        self.list(VlcMlListRequest::CountGenreArtists { genre_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_genre_tracks(
        &self,
        params: Option<&VlcMlQueryParams>,
        genre_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListGenreTracks { genre_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_genre_tracks(&self, params: Option<&VlcMlQueryParams>, genre_id: i64) -> usize {
        self.list(VlcMlListRequest::CountGenreTracks { genre_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_genre_albums(
        &self,
        params: Option<&VlcMlQueryParams>,
        genre_id: i64,
    ) -> Option<VlcMlAlbumList> {
        self.list(VlcMlListRequest::ListGenreAlbums { genre_id }, params)
            .ok()
            .and_then(Self::expect_album_list)
    }

    pub fn count_genre_albums(&self, params: Option<&VlcMlQueryParams>, genre_id: i64) -> usize {
        self.list(VlcMlListRequest::CountGenreAlbums { genre_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_show_episodes(
        &self,
        params: Option<&VlcMlQueryParams>,
        show_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListShowEpisodes { show_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    /// Note: upstream `include/vlc_media_library.h` had a copy-paste bug passing
    /// `VLC_ML_COUNT_GENRE_ALBUMS`; this port dispatches `CountShowEpisodes` as intended.
    pub fn count_show_episodes(&self, params: Option<&VlcMlQueryParams>, show_id: i64) -> usize {
        self.list(VlcMlListRequest::CountShowEpisodes { show_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_media_labels(
        &self,
        params: Option<&VlcMlQueryParams>,
        media_id: i64,
    ) -> Option<VlcMlLabelList> {
        match self.list(VlcMlListRequest::ListMediaLabels { media_id }, params) {
            Ok(VlcMlListResponse::Labels(v)) => Some(v),
            _ => None,
        }
    }

    /// Note: upstream `include/vlc_media_library.h` had a copy-paste bug passing
    /// `VLC_ML_LIST_MEDIA_LABELS`; this port dispatches `CountMediaLabels` as intended.
    pub fn count_media_labels(&self, params: Option<&VlcMlQueryParams>, media_id: i64) -> usize {
        self.list(VlcMlListRequest::CountMediaLabels { media_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // History
    // -------------------------------------------------------------------------

    pub fn list_history(
        &self,
        params: Option<&VlcMlQueryParams>,
        history_type: VlcMlHistoryType,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListHistory { history_type }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_history(
        &self,
        params: Option<&VlcMlQueryParams>,
        history_type: VlcMlHistoryType,
    ) -> usize {
        self.list(VlcMlListRequest::CountHistory { history_type }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_video_history(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListVideoHistory, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_video_history(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountVideoHistory, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_audio_history(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListAudioHistory, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_audio_history(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountAudioHistory, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Groups & Playlists
    // -------------------------------------------------------------------------

    pub fn list_groups(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlGroupList> {
        self.list(VlcMlListRequest::ListGroups, params)
            .ok()
            .and_then(Self::expect_group_list)
    }

    pub fn count_groups(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountGroups, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_group_media(
        &self,
        params: Option<&VlcMlQueryParams>,
        group_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListGroupMedia { group_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_group_media(&self, params: Option<&VlcMlQueryParams>, group_id: i64) -> usize {
        self.list(VlcMlListRequest::CountGroupMedia { group_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_playlists(
        &self,
        params: Option<&VlcMlQueryParams>,
        playlist_type: VlcMlPlaylistType,
    ) -> Option<VlcMlPlaylistList> {
        self.list(VlcMlListRequest::ListPlaylists { playlist_type }, params)
            .ok()
            .and_then(Self::expect_playlist_list)
    }

    pub fn count_playlists(
        &self,
        params: Option<&VlcMlQueryParams>,
        playlist_type: VlcMlPlaylistType,
    ) -> usize {
        self.list(VlcMlListRequest::CountPlaylists { playlist_type }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_playlist_media(
        &self,
        params: Option<&VlcMlQueryParams>,
        playlist_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListPlaylistMedia { playlist_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_playlist_media(
        &self,
        params: Option<&VlcMlQueryParams>,
        playlist_id: i64,
    ) -> usize {
        self.list(VlcMlListRequest::CountPlaylistMedia { playlist_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Entry points & Folders
    // -------------------------------------------------------------------------

    pub fn list_entry_points(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListEntryPoints { list_banned: false }, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_entry_points(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountEntryPoints { list_banned: false }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_banned_entry_points(
        &self,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListEntryPoints { list_banned: true }, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_banned_entry_points(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountEntryPoints { list_banned: true }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_folders(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListFolders, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_folders(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFolders, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_folders_by_type(
        &self,
        params: Option<&VlcMlQueryParams>,
        media_type: VlcMlMediaType,
    ) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListFoldersByType { media_type }, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_folders_by_type(
        &self,
        params: Option<&VlcMlQueryParams>,
        media_type: VlcMlMediaType,
    ) -> usize {
        self.list(VlcMlListRequest::CountFoldersByType { media_type }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_subfolders(
        &self,
        params: Option<&VlcMlQueryParams>,
        parent_id: i64,
    ) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListSubfolders { parent_id }, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_subfolders(&self, params: Option<&VlcMlQueryParams>, parent_id: i64) -> usize {
        self.list(VlcMlListRequest::CountSubfolders { parent_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_folder_media(
        &self,
        params: Option<&VlcMlQueryParams>,
        folder_id: i64,
    ) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListFolderMedia { folder_id }, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_folder_media(&self, params: Option<&VlcMlQueryParams>, folder_id: i64) -> usize {
        self.list(VlcMlListRequest::CountFolderMedia { folder_id }, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Favorites
    // -------------------------------------------------------------------------

    pub fn list_favorite_media(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListFavoriteMedia, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_favorite_media(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteMedia, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_videos(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListFavoriteVideos, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_favorite_videos(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteVideos, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_audios(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlMediaList> {
        self.list(VlcMlListRequest::ListFavoriteAudios, params)
            .ok()
            .and_then(Self::expect_media_list)
    }

    pub fn count_favorite_audios(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteAudios, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_albums(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlAlbumList> {
        self.list(VlcMlListRequest::ListFavoriteAlbums, params)
            .ok()
            .and_then(Self::expect_album_list)
    }

    pub fn count_favorite_albums(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteAlbums, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_artists(
        &self,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<VlcMlArtistList> {
        self.list(VlcMlListRequest::ListFavoriteArtists, params)
            .ok()
            .and_then(Self::expect_artist_list)
    }

    pub fn count_favorite_artists(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteArtists, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_genres(&self, params: Option<&VlcMlQueryParams>) -> Option<VlcMlGenreList> {
        self.list(VlcMlListRequest::ListFavoriteGenres, params)
            .ok()
            .and_then(Self::expect_genre_list)
    }

    pub fn count_favorite_genres(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteGenres, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_playlists(
        &self,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<VlcMlPlaylistList> {
        self.list(VlcMlListRequest::ListFavoritePlaylists, params)
            .ok()
            .and_then(Self::expect_playlist_list)
    }

    pub fn count_favorite_playlists(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoritePlaylists, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    pub fn list_favorite_folders(
        &self,
        params: Option<&VlcMlQueryParams>,
    ) -> Option<VlcMlFolderList> {
        self.list(VlcMlListRequest::ListFavoriteFolders, params)
            .ok()
            .and_then(Self::expect_folder_list)
    }

    pub fn count_favorite_folders(&self, params: Option<&VlcMlQueryParams>) -> usize {
        self.list(VlcMlListRequest::CountFavoriteFolders, params)
            .map(Self::expect_count)
            .unwrap_or(0)
    }

    // -------------------------------------------------------------------------
    // Set Favorites (`vlc_ml_*_set_favorite`)
    // -------------------------------------------------------------------------

    pub fn folder_set_favorite(&mut self, mrl: impl Into<String>, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::FolderSetFavorite {
            mrl: mrl.into(),
            favorite,
        })?)
    }

    pub fn artist_set_favorite(&mut self, artist_id: i64, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::ArtistSetFavorite {
            artist_id,
            favorite,
        })?)
    }

    pub fn album_set_favorite(&mut self, album_id: i64, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::AlbumSetFavorite {
            album_id,
            favorite,
        })?)
    }

    pub fn genre_set_favorite(&mut self, genre_id: i64, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::GenreSetFavorite {
            genre_id,
            favorite,
        })?)
    }

    pub fn playlist_set_favorite(&mut self, playlist_id: i64, favorite: bool) -> VlcResult<()> {
        Self::expect_unit(self.control(VlcMlControlRequest::PlaylistSetFavorite {
            playlist_id,
            favorite,
        })?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct StubBackend {
        bus: Arc<VlcMlEventBus>,
        media: HashMap<i64, VlcMlMedia>,
        folders: Vec<String>,
    }

    impl StubBackend {
        fn new() -> Self {
            let mut media = HashMap::new();
            media.insert(
                42,
                VlcMlMedia {
                    id: 42,
                    media_type: VlcMlMediaType::Video,
                    subtype: VlcMlMediaSubtype::Movie,
                    duration_ms: 12_500,
                    title: Some("Sample Movie".into()),
                    subtype_data: VlcMlMediaSubtypeData::Movie(VlcMlMovie {
                        summary: Some("Demo".into()),
                        imdb_id: Some("tt0000042".into()),
                    }),
                    ..VlcMlMedia::default()
                },
            );
            Self {
                bus: Arc::new(VlcMlEventBus::new()),
                media,
                folders: Vec::new(),
            }
        }
    }

    impl MediaLibraryBackend for StubBackend {
        fn control(&mut self, request: VlcMlControlRequest) -> VlcResult<VlcMlControlResponse> {
            match request {
                VlcMlControlRequest::AddFolder { mrl } => {
                    self.folders.push(mrl);
                    Ok(VlcMlControlResponse::Unit)
                }
                VlcMlControlRequest::IsIndexed { mrl } => {
                    Ok(VlcMlControlResponse::Bool(self.folders.contains(&mrl)))
                }
                VlcMlControlRequest::MediaSetFavorite { media_id, favorite } => {
                    let entry = self
                        .media
                        .get_mut(&media_id)
                        .ok_or_else(|| VlcError::NotFound("media".into()))?;
                    entry.is_favorite = favorite;
                    self.bus.send_event(&VlcMlEvent {
                        event_type: VlcMlEventType::FavoritesChanged,
                        payload: VlcMlEventPayload::FavoritesChanged {
                            entity_id: media_id,
                            entity_type: VlcMlParentType::Unknown,
                            favorite,
                        },
                    })?;
                    Ok(VlcMlControlResponse::Unit)
                }
                _ => Err(VlcError::Unsupported("not implemented in test stub".into())),
            }
        }

        fn list(
            &self,
            request: VlcMlListRequest,
            _params: Option<&VlcMlQueryParams>,
        ) -> VlcResult<VlcMlListResponse> {
            match request {
                VlcMlListRequest::ListMedia => {
                    Ok(VlcMlListResponse::Media(self.media.values().cloned().collect()))
                }
                VlcMlListRequest::CountMedia => Ok(VlcMlListResponse::Count(self.media.len())),
                VlcMlListRequest::CountShowEpisodes { .. } => Ok(VlcMlListResponse::Count(7)),
                VlcMlListRequest::CountMediaLabels { .. } => Ok(VlcMlListResponse::Count(3)),
                _ => Err(VlcError::Unsupported("not implemented in test stub".into())),
            }
        }

        fn get(&self, request: VlcMlGetRequest) -> VlcResult<VlcMlGetResponse> {
            match request {
                VlcMlGetRequest::Media(id) => self
                    .media
                    .get(&id)
                    .cloned()
                    .map(VlcMlGetResponse::Media)
                    .ok_or_else(|| VlcError::NotFound("media".into())),
                _ => Err(VlcError::Unsupported("not implemented in test stub".into())),
            }
        }

        fn register_callback(
            &mut self,
            callback: VlcMlCallback,
        ) -> VlcResult<VlcMlEventCallbackToken> {
            self.bus.register(callback)
        }

        fn unregister_callback(&mut self, token: VlcMlEventCallbackToken) -> VlcResult<()> {
            self.bus.unregister(token)
        }

        fn unregister_from_callback(&mut self, token: VlcMlEventCallbackToken) -> VlcResult<()> {
            self.bus.unregister_from_callback(token)
        }
    }

    #[test]
    fn query_params_and_media_tick_conversion() {
        let params = VlcMlQueryParams::create()
            .with_pattern("bach")
            .with_pagination(25, 50);
        assert_eq!(params.sort, VlcMlSortingCriteria::Default);
        assert_eq!(params.pattern.as_deref(), Some("bach"));
        assert_eq!(params.nb_results, 25);
        assert_eq!(params.offset, 50);
        assert!(!params.desc);

        let media = VlcMlMedia {
            duration_ms: 2_500,
            ..VlcMlMedia::default()
        };
        assert_eq!(media.duration_ticks(), vlc_tick_from_ms(2_500));
        assert_eq!(VLC_ML_THUMBNAIL_SIZE_COUNT, 2);
        assert_eq!(VlcMlTrackType::Subtitle.to_es_category(), EsCategory::Spu);
    }

    #[test]
    fn video_track_rationals_and_discriminant_mappings() {
        let v = VlcMlVideoTrack {
            height: 1080,
            width: 1920,
            sar_num: 1,
            sar_den: 1,
            fps_num: 60_000,
            fps_den: 1001,
        };
        assert_eq!(v.sar(), VlcRational::new(1, 1));
        assert_eq!(v.fps(), VlcRational::new(60_000, 1001));
        assert_eq!(VlcMlParentType::from_raw(7), Some(VlcMlParentType::Playlist));
        assert_eq!(VlcMlParentType::from_raw(99), None);
    }

    #[test]
    fn media_library_wrapper_get_list_count_and_control() {
        let mut ml = VlcMediaLibrary::new(StubBackend::new());
        ml.add_folder("file:///media/movies").unwrap();
        assert!(ml.is_indexed("file:///media/movies").unwrap());
        assert!(!ml.is_indexed("file:///media/other").unwrap());

        let m = ml.get_media(42).unwrap();
        assert_eq!(m.title.as_deref(), Some("Sample Movie"));
        assert_eq!(ml.count_media(None), 1);
        assert_eq!(ml.list_media(None).unwrap().len(), 1);
        assert_eq!(ml.count_show_episodes(None, 1), 7);
        assert_eq!(ml.count_media_labels(None, 42), 3);
    }

    #[test]
    fn event_bus_supports_unregister_from_callback() {
        let mut ml = VlcMediaLibrary::new(StubBackend::new());
        let bus = Arc::clone(&ml.backend().bus);
        let hits = Arc::new(AtomicUsize::new(0));
        let token_holder = Arc::new(Mutex::new(None::<VlcMlEventCallbackToken>));

        let hits_cb = Arc::clone(&hits);
        let bus_cb = Arc::clone(&bus);
        let holder_cb = Arc::clone(&token_holder);
        let token = ml
            .event_register_callback(Arc::new(move |_ev| {
                hits_cb.fetch_add(1, Ordering::SeqCst);
                if let Some(tok) = *holder_cb.lock().unwrap() {
                    let _ = bus_cb.unregister_from_callback(tok);
                }
            }))
            .unwrap();
        *token_holder.lock().unwrap() = Some(token);

        ml.media_set_favorite(42, true).unwrap();
        ml.media_set_favorite(42, false).unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(bus.is_empty());
    }
}
