//! Pure-Rust port of `videolan/vlc` `src/misc/medialibrary.c` (with public types
//! from `include/vlc_media_library.h`).
//!
//! Upstream provenance:
//! - Source: `src/misc/medialibrary.c`
//! - Copyright © 2015-2016 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::ThreadId;

use crate::prelude::*;

/// Number of thumbnail size variants (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Media classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// File role within a media item (`vlc_ml_file_type_t`).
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

/// Track kind within a media item (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

/// Thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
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

/// Playback history scope (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlHistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

/// Playlist track-content filter (`vlc_ml_playlist_type_t`).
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

/// Query sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    FileName = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// Parent entity category (`enum vlc_ml_parent_type`).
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

/// Per-media user playback state keys (`enum vlc_ml_playback_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    AppSpecific = 16,
}

/// Single-entity lookup query identifiers (`enum vlc_ml_get_queries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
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

/// Collection list/count query identifiers (`enum vlc_ml_list_queries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcMlListQuery {
    ListMedia = 0,
    CountMedia = 1,
    ListVideos = 2,
    CountVideos = 3,
    ListMovies = 4,
    CountMovies = 5,
    ListAudios = 6,
    CountAudios = 7,
    ListAlbums = 8,
    CountAlbums = 9,
    ListGenres = 10,
    CountGenres = 11,
    ListArtists = 12,
    CountArtists = 13,
    ListShows = 14,
    CountShows = 15,
    ListGroups = 16,
    CountGroups = 17,
    ListPlaylists = 18,
    CountPlaylists = 19,
    ListHistory = 20,
    CountHistory = 21,
    ListVideoHistory = 22,
    CountVideoHistory = 23,
    ListAudioHistory = 24,
    CountAudioHistory = 25,
    ListEntryPoints = 26,
    CountEntryPoints = 27,
    ListFolders = 28,
    CountFolders = 29,
    ListFoldersByType = 30,
    CountFoldersByType = 31,
    ListAlbumTracks = 32,
    CountAlbumTracks = 33,
    ListAlbumArtists = 34,
    CountAlbumArtists = 35,
    ListArtistAlbums = 36,
    CountArtistAlbums = 37,
    ListArtistTracks = 38,
    CountArtistTracks = 39,
    ListGenreArtists = 40,
    CountGenreArtists = 41,
    ListGenreTracks = 42,
    CountGenreTracks = 43,
    ListGenreAlbums = 44,
    CountGenreAlbums = 45,
    ListShowEpisodes = 46,
    CountShowEpisodes = 47,
    ListMediaLabels = 48,
    CountMediaLabels = 49,
    ListMediaBookmarks = 50,
    ListGroupMedia = 51,
    CountGroupMedia = 52,
    ListPlaylistMedia = 53,
    CountPlaylistMedia = 54,
    ListSubfolders = 55,
    CountSubfolders = 56,
    ListFolderMedia = 57,
    CountFolderMedia = 58,
    ListFavoriteMedia = 59,
    CountFavoriteMedia = 60,
    ListFavoriteVideos = 61,
    CountFavoriteVideos = 62,
    ListFavoriteAudios = 63,
    CountFavoriteAudios = 64,
    ListFavoriteAlbums = 65,
    CountFavoriteAlbums = 66,
    ListFavoriteArtists = 67,
    CountFavoriteArtists = 68,
    ListFavoriteGenres = 69,
    CountFavoriteGenres = 70,
    ListFavoritePlaylists = 71,
    CountFavoritePlaylists = 72,
    ListFavoriteFolders = 73,
    CountFavoriteFolders = 74,
    ListMediaOf = 75,
    CountMediaOf = 76,
    ListVideoOf = 77,
    CountVideoOf = 78,
    ListAudioOf = 79,
    CountAudioOf = 80,
    ListArtistsOf = 81,
    CountArtistsOf = 82,
    ListAlbumsOf = 83,
    CountAlbumsOf = 84,
}

/// Control operation identifiers (`enum vlc_ml_control`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcMlControl {
    AddFolder = 0,
    RemoveFolder = 1,
    BanFolder = 2,
    UnbanFolder = 3,
    IsIndexed = 4,
    ReloadFolder = 5,
    SetFolderPublic = 6,
    SetFolderPrivate = 7,
    PauseBackground = 8,
    ResumeBackground = 9,
    ClearHistory = 10,
    NewExternalMedia = 11,
    NewStream = 12,
    RemoveStream = 13,
    MediaUpdateProgress = 14,
    MediaGetMediaPlaybackState = 15,
    MediaSetMediaPlaybackState = 16,
    MediaGetAllMediaPlaybackStates = 17,
    MediaSetAllMediaPlaybackStates = 18,
    MediaSetThumbnail = 19,
    MediaSetGenreThumbnail = 20,
    MediaGenerateThumbnail = 21,
    MediaAddExternalMrl = 22,
    MediaSetType = 23,
    MediaSetPlayed = 24,
    MediaSetFavorite = 25,
    MediaAddLabel = 26,
    MediaRemoveLabel = 27,
    MediaAddBookmark = 28,
    MediaRemoveBookmark = 29,
    MediaRemoveAllBookmarks = 30,
    MediaUpdateBookmark = 31,
    PlaylistCreate = 32,
    PlaylistDelete = 33,
    PlaylistAppend = 34,
    PlaylistInsert = 35,
    PlaylistMove = 36,
    PlaylistRemove = 37,
    PlaylistRename = 38,
    FolderSetFavorite = 39,
    ArtistSetFavorite = 40,
    AlbumSetFavorite = 41,
    GenreSetFavorite = 42,
    PlaylistSetFavorite = 43,
    ClearHistoryByMediaType = 44,
}

/// Medialibrary event kind (`enum vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcMlEventType {
    MediaAdded = 0,
    MediaUpdated = 1,
    MediaDeleted = 2,
    ArtistAdded = 3,
    ArtistUpdated = 4,
    ArtistDeleted = 5,
    AlbumAdded = 6,
    AlbumUpdated = 7,
    AlbumDeleted = 8,
    GroupAdded = 9,
    GroupUpdated = 10,
    GroupDeleted = 11,
    PlaylistAdded = 12,
    PlaylistUpdated = 13,
    PlaylistDeleted = 14,
    GenreAdded = 15,
    GenreUpdated = 16,
    GenreDeleted = 17,
    BookmarksAdded = 18,
    BookmarksUpdated = 19,
    BookmarksDeleted = 20,
    FolderAdded = 21,
    FolderUpdated = 22,
    FolderDeleted = 23,
    DiscoveryStarted = 24,
    DiscoveryProgress = 25,
    DiscoveryCompleted = 26,
    DiscoveryFailed = 27,
    EntryPointAdded = 28,
    EntryPointRemoved = 29,
    EntryPointBanned = 30,
    EntryPointUnbanned = 31,
    BackgroundIdleChanged = 32,
    ParsingProgressUpdated = 33,
    MediaThumbnailGenerated = 34,
    HistoryChanged = 35,
    RescanStarted = 36,
    FavoritesChanged = 37,
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlThumbnail {
    pub psz_mrl: Option<String>,
    pub i_status: VlcMlThumbnailStatus,
}

/// Movie metadata (`vlc_ml_movie_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlMovie {
    pub psz_summary: Option<String>,
    pub psz_imdb_id: Option<String>,
}

/// Show episode metadata (`vlc_ml_show_episode_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlShowEpisode {
    pub psz_summary: Option<String>,
    pub psz_tvdb_id: Option<String>,
    pub i_episode_nb: u32,
    pub i_season_number: u32,
}

/// Album track metadata (anonymous struct inside `vlc_ml_media_t` union).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlAlbumTrack {
    pub i_artist_id: i64,
    pub i_album_id: i64,
    pub i_genre_id: i64,
    pub i_track_nb: i32,
    pub i_disc_nb: i32,
}

/// Subtype-specific payload for [`VlcMlMedia`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcMlMediaSubtypeData {
    #[default]
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack(VlcMlAlbumTrack),
}

/// Show entity (`vlc_ml_show_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlShow {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_summary: Option<String>,
    pub psz_artwork_mrl: Option<String>,
    pub psz_tvdb_id: Option<String>,
    pub i_release_year: u32,
    pub i_nb_episodes: u32,
    pub i_nb_seasons: u32,
}

/// Label entity (`vlc_ml_label_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlLabel {
    pub i_id: i64,
    pub psz_name: Option<String>,
}

/// List of labels (`vlc_ml_label_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlLabelList {
    pub p_items: Vec<VlcMlLabel>,
}

impl VlcMlLabelList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// File entity (`vlc_ml_file_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlFile {
    pub psz_mrl: Option<String>,
    pub i_size: i64,
    pub i_last_modification_date: i64,
    pub i_type: VlcMlFileType,
    pub b_external: bool,
    pub b_removable: bool,
    pub b_present: bool,
}

/// List of files (`vlc_ml_file_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlFileList {
    pub p_items: Vec<VlcMlFile>,
}

impl VlcMlFileList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Audio track properties (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcMlAudioTrackInfo {
    pub i_nb_channels: u32,
    pub i_sample_rate: u32,
}

/// Video track properties (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcMlVideoTrackInfo {
    pub i_height: u32,
    pub i_width: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_fps_num: u32,
    pub i_fps_den: u32,
}

/// Subtitle track properties (`vlc_ml_media_track_t::s`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlSubtitleTrackInfo {
    pub psz_encoding: Option<String>,
}

/// Type-specific track payload (`vlc_ml_media_track_t` union).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum VlcMlMediaTrackDetails {
    #[default]
    None,
    Audio(VlcMlAudioTrackInfo),
    Video(VlcMlVideoTrackInfo),
    Subtitle(VlcMlSubtitleTrackInfo),
}

/// Media track descriptor (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlMediaTrack {
    pub psz_codec: Option<String>,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub i_type: VlcMlTrackType,
    pub i_bitrate: u32,
    pub details: VlcMlMediaTrackDetails,
}

/// List of media tracks (`vlc_ml_media_track_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlMediaTrackList {
    pub p_items: Vec<VlcMlMediaTrack>,
}

impl VlcMlMediaTrackList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Media entity (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub i_id: i64,
    pub i_type: VlcMlMediaType,
    pub i_subtype: VlcMlMediaSubtype,
    pub p_files: Option<Box<VlcMlFileList>>,
    pub p_tracks: Option<Box<VlcMlMediaTrackList>>,
    pub i_year: i32,
    /// Duration in milliseconds.
    pub i_duration: i64,
    pub i_playcount: u32,
    pub f_progress: f64,
    pub i_last_played_date: i64,
    pub psz_title: Option<String>,
    pub psz_filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub b_is_favorite: bool,
    pub b_is_public: bool,
    pub subtype_data: VlcMlMediaSubtypeData,
}

/// Media group entity (`vlc_ml_group_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlGroup {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_total_media: u32,
    pub i_nb_video: u32,
    pub i_nb_audio: u32,
    pub i_nb_unknown: u32,
    pub i_nb_present_media: u32,
    pub i_nb_present_video: u32,
    pub i_nb_present_audio: u32,
    pub i_nb_present_unknown: u32,
    pub i_nb_seen: u32,
    pub i_nb_present_seen: u32,
    pub i_duration: i64,
    pub i_creation_date: i64,
    pub i_last_modification_date: i64,
}

/// Playlist entity (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlPlaylist {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_mrl: Option<String>,
    pub psz_artwork_mrl: Option<String>,
    pub i_nb_media: u32,
    pub i_nb_video: u32,
    pub i_nb_audio: u32,
    pub i_nb_unknown: u32,
    pub i_nb_present_media: u32,
    pub i_nb_present_video: u32,
    pub i_nb_present_audio: u32,
    pub i_nb_present_unknown: u32,
    pub i_creation_date: u32,
    /// Duration in milliseconds.
    pub i_duration: i64,
    pub i_nb_duration_unknown: u32,
    pub b_is_read_only: bool,
    pub b_is_favorite: bool,
}

/// Artist entity (`vlc_ml_artist_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlArtist {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub psz_mb_id: Option<String>,
    pub i_nb_album: u32,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub b_is_favorite: bool,
}

/// List of artists (`vlc_ml_artist_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlArtistList {
    pub p_items: Vec<VlcMlArtist>,
}

impl VlcMlArtistList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Album entity (`vlc_ml_album_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlAlbum {
    pub i_id: i64,
    pub psz_title: Option<String>,
    pub psz_summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub psz_artist: Option<String>,
    pub i_artist_id: i64,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub i_nb_discs: u32,
    /// Duration in milliseconds.
    pub i_duration: i64,
    pub i_year: u32,
    pub b_is_favorite: bool,
}

/// Genre entity (`vlc_ml_genre_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlGenre {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub b_is_favorite: bool,
}

/// List of media (`vlc_ml_media_list_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMediaList {
    pub p_items: Vec<VlcMlMedia>,
}

impl VlcMlMediaList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// List of albums (`vlc_ml_album_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlAlbumList {
    pub p_items: Vec<VlcMlAlbum>,
}

impl VlcMlAlbumList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// List of shows (`vlc_ml_show_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlShowList {
    pub p_items: Vec<VlcMlShow>,
}

impl VlcMlShowList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// List of genres (`vlc_ml_genre_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlGenreList {
    pub p_items: Vec<VlcMlGenre>,
}

impl VlcMlGenreList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// List of groups (`vlc_ml_group_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlGroupList {
    pub p_items: Vec<VlcMlGroup>,
}

impl VlcMlGroupList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// List of playlists (`vlc_ml_playlist_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlPlaylistList {
    pub p_items: Vec<VlcMlPlaylist>,
}

impl VlcMlPlaylistList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Folder entity (`vlc_ml_folder_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlFolder {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_mrl: Option<String>,
    pub i_nb_media: u32,
    pub i_nb_video: u32,
    pub i_nb_audio: u32,
    pub i_duration: i64,
    pub b_is_favorite: bool,
    pub b_present: bool,
    pub b_banned: bool,
}

/// List of folders (`vlc_ml_folder_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlFolderList {
    pub p_items: Vec<VlcMlFolder>,
}

impl VlcMlFolderList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Bookmark entity (`vlc_ml_bookmark_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlBookmark {
    pub i_media_id: i64,
    pub i_time: i64,
    pub psz_name: Option<String>,
    pub psz_description: Option<String>,
}

/// List of bookmarks (`vlc_ml_bookmark_list_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlBookmarkList {
    pub p_items: Vec<VlcMlBookmark>,
}

impl VlcMlBookmarkList {
    pub fn i_nb_items(&self) -> usize {
        self.p_items.len()
    }
}

/// Combined playback preferences (`vlc_ml_playback_states_all`).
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

/// Generic query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlQueryParams {
    pub psz_pattern: Option<String>,
    pub i_nb_results: u32,
    pub i_offset: u32,
    pub i_sort: VlcMlSortingCriteria,
    pub b_desc: bool,
    pub b_favorite_only: bool,
    pub b_public_only: bool,
}

/// Creates default medialibrary query parameters (`vlc_ml_query_params_create`).
pub fn vlc_ml_query_params_create() -> VlcMlQueryParams {
    VlcMlQueryParams {
        i_sort: VlcMlSortingCriteria::Default,
        ..Default::default()
    }
}

/// Entity reference carried by `creation` events (`vlc_ml_event_t::creation`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEventEntity {
    Media(VlcMlMedia),
    Artist(VlcMlArtist),
    Album(VlcMlAlbum),
    Group(VlcMlGroup),
    Playlist(VlcMlPlaylist),
    Genre(VlcMlGenre),
    Bookmark(VlcMlBookmark),
    Folder(VlcMlFolder),
}

/// Event payload union (`vlc_ml_event_t` anonymous union).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEventPayload {
    None,
    DiscoveryProgress {
        psz_entry_point: String,
    },
    DiscoveryFailed {
        psz_entry_point: String,
    },
    EntryPointResult {
        psz_entry_point: String,
        b_success: bool,
    },
    ParsingProgress {
        i_percent: u8,
    },
    Creation(VlcMlEventEntity),
    Modification {
        i_entity_id: i64,
    },
    Deletion {
        i_entity_id: i64,
    },
    BackgroundIdleChanged {
        b_idle: bool,
    },
    MediaThumbnailGenerated {
        p_media: Box<VlcMlMedia>,
        i_size: VlcMlThumbnailSize,
        b_success: bool,
    },
    HistoryChanged {
        history_type: VlcMlHistoryType,
    },
    FavoritesChanged {
        i_entity_id: i64,
        i_entity_type: VlcMlParentType,
        b_favorite: bool,
    },
}

/// Medialibrary notification event (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlEvent {
    pub i_type: VlcMlEventType,
    pub payload: VlcMlEventPayload,
}

/// Typed `vlc_ml_get` request mirroring `enum vlc_ml_get_queries`.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub fn query_kind(&self) -> VlcMlGetQuery {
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

/// Placeholder representation of an input item returned by `InputItem*` queries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlInputItem {
    pub i_media_id: i64,
    pub psz_mrl: Option<String>,
    pub meta: VlcMeta,
}

/// Typed `vlc_ml_get` result.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlGetResult {
    Media(Box<VlcMlMedia>),
    InputItem(Box<VlcMlInputItem>),
    Album(Box<VlcMlAlbum>),
    Artist(Box<VlcMlArtist>),
    Genre(Box<VlcMlGenre>),
    Show(Box<VlcMlShow>),
    Playlist(Box<VlcMlPlaylist>),
    Group(Box<VlcMlGroup>),
    Folder(Box<VlcMlFolder>),
}

/// Typed `vlc_ml_control` request mirroring `enum vlc_ml_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlControlRequest {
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
    NewExternalMedia { mrl: String },
    NewStream { mrl: String },
    RemoveStream { media_id: i64 },
    MediaUpdateProgress { media_id: i64, position: f64 },
    MediaGetPlaybackState { media_id: i64, state: VlcMlPlaybackState },
    MediaSetPlaybackState { media_id: i64, state: VlcMlPlaybackState, value: Option<String> },
    MediaGetAllPlaybackStates { media_id: i64 },
    MediaSetAllPlaybackStates { media_id: i64, states: VlcMlPlaybackStatesAll },
    MediaSetThumbnail { media_id: i64, mrl: String, size: VlcMlThumbnailSize },
    MediaSetGenreThumbnail { genre_id: i64, mrl: String, size: VlcMlThumbnailSize },
    MediaGenerateThumbnail {
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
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
    pub fn control_kind(&self) -> VlcMlControl {
        match self {
            Self::AddFolder { .. } => VlcMlControl::AddFolder,
            Self::RemoveFolder { .. } => VlcMlControl::RemoveFolder,
            Self::BanFolder { .. } => VlcMlControl::BanFolder,
            Self::UnbanFolder { .. } => VlcMlControl::UnbanFolder,
            Self::IsIndexed { .. } => VlcMlControl::IsIndexed,
            Self::ReloadFolder { .. } => VlcMlControl::ReloadFolder,
            Self::SetFolderPublic { .. } => VlcMlControl::SetFolderPublic,
            Self::SetFolderPrivate { .. } => VlcMlControl::SetFolderPrivate,
            Self::PauseBackground => VlcMlControl::PauseBackground,
            Self::ResumeBackground => VlcMlControl::ResumeBackground,
            Self::ClearHistory { .. } => VlcMlControl::ClearHistory,
            Self::NewExternalMedia { .. } => VlcMlControl::NewExternalMedia,
            Self::NewStream { .. } => VlcMlControl::NewStream,
            Self::RemoveStream { .. } => VlcMlControl::RemoveStream,
            Self::MediaUpdateProgress { .. } => VlcMlControl::MediaUpdateProgress,
            Self::MediaGetPlaybackState { .. } => VlcMlControl::MediaGetMediaPlaybackState,
            Self::MediaSetPlaybackState { .. } => VlcMlControl::MediaSetMediaPlaybackState,
            Self::MediaGetAllPlaybackStates { .. } => VlcMlControl::MediaGetAllMediaPlaybackStates,
            Self::MediaSetAllPlaybackStates { .. } => VlcMlControl::MediaSetAllMediaPlaybackStates,
            Self::MediaSetThumbnail { .. } => VlcMlControl::MediaSetThumbnail,
            Self::MediaSetGenreThumbnail { .. } => VlcMlControl::MediaSetGenreThumbnail,
            Self::MediaGenerateThumbnail { .. } => VlcMlControl::MediaGenerateThumbnail,
            Self::MediaAddExternalMrl { .. } => VlcMlControl::MediaAddExternalMrl,
            Self::MediaSetType { .. } => VlcMlControl::MediaSetType,
            Self::MediaSetPlayed { .. } => VlcMlControl::MediaSetPlayed,
            Self::MediaSetFavorite { .. } => VlcMlControl::MediaSetFavorite,
            Self::MediaAddLabel { .. } => VlcMlControl::MediaAddLabel,
            Self::MediaRemoveLabel { .. } => VlcMlControl::MediaRemoveLabel,
            Self::MediaAddBookmark { .. } => VlcMlControl::MediaAddBookmark,
            Self::MediaRemoveBookmark { .. } => VlcMlControl::MediaRemoveBookmark,
            Self::MediaRemoveAllBookmarks { .. } => VlcMlControl::MediaRemoveAllBookmarks,
            Self::MediaUpdateBookmark { .. } => VlcMlControl::MediaUpdateBookmark,
            Self::PlaylistCreate { .. } => VlcMlControl::PlaylistCreate,
            Self::PlaylistDelete { .. } => VlcMlControl::PlaylistDelete,
            Self::PlaylistAppend { .. } => VlcMlControl::PlaylistAppend,
            Self::PlaylistInsert { .. } => VlcMlControl::PlaylistInsert,
            Self::PlaylistMove { .. } => VlcMlControl::PlaylistMove,
            Self::PlaylistRemove { .. } => VlcMlControl::PlaylistRemove,
            Self::PlaylistRename { .. } => VlcMlControl::PlaylistRename,
            Self::FolderSetFavorite { .. } => VlcMlControl::FolderSetFavorite,
            Self::ArtistSetFavorite { .. } => VlcMlControl::ArtistSetFavorite,
            Self::AlbumSetFavorite { .. } => VlcMlControl::AlbumSetFavorite,
            Self::GenreSetFavorite { .. } => VlcMlControl::GenreSetFavorite,
            Self::PlaylistSetFavorite { .. } => VlcMlControl::PlaylistSetFavorite,
            Self::ClearHistoryByMediaType { .. } => VlcMlControl::ClearHistoryByMediaType,
        }
    }
}

/// Typed output returned by [`vlc_ml_control`].
#[derive(Debug, Clone, PartialEq, Default)]
pub enum VlcMlControlResult {
    #[default]
    Unit,
    Bool(bool),
    Media(Box<VlcMlMedia>),
    Playlist(Box<VlcMlPlaylist>),
    PlaybackState(Option<String>),
    AllPlaybackStates(Box<VlcMlPlaybackStatesAll>),
}

/// Typed list/count request mirroring `enum vlc_ml_list_queries`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcMlListRequest {
    Simple(VlcMlListQuery),
    Artists { include_all: bool, count_only: bool },
    History { history_type: VlcMlHistoryType, count_only: bool },
    EntryPoints { list_banned: bool, count_only: bool },
    FoldersByType { media_type: VlcMlMediaType, count_only: bool },
    ByEntityId { query: VlcMlListQuery, entity_id: i64 },
    ChildrenOf { query: VlcMlListQuery, parent_type: VlcMlParentType, parent_id: i64 },
}

impl VlcMlListRequest {
    pub fn query_kind(&self) -> VlcMlListQuery {
        match *self {
            Self::Simple(q) => q,
            Self::Artists { count_only: false, .. } => VlcMlListQuery::ListArtists,
            Self::Artists { count_only: true, .. } => VlcMlListQuery::CountArtists,
            Self::History { count_only: false, .. } => VlcMlListQuery::ListHistory,
            Self::History { count_only: true, .. } => VlcMlListQuery::CountHistory,
            Self::EntryPoints { count_only: false, .. } => VlcMlListQuery::ListEntryPoints,
            Self::EntryPoints { count_only: true, .. } => VlcMlListQuery::CountEntryPoints,
            Self::FoldersByType { count_only: false, .. } => VlcMlListQuery::ListFoldersByType,
            Self::FoldersByType { count_only: true, .. } => VlcMlListQuery::CountFoldersByType,
            Self::ByEntityId { query, .. } => query,
            Self::ChildrenOf { query, .. } => query,
        }
    }
}

/// Typed output returned by [`vlc_ml_list`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlListResult {
    Count(usize),
    Media(Box<VlcMlMediaList>),
    Albums(Box<VlcMlAlbumList>),
    Artists(Box<VlcMlArtistList>),
    Genres(Box<VlcMlGenreList>),
    Shows(Box<VlcMlShowList>),
    Groups(Box<VlcMlGroupList>),
    Playlists(Box<VlcMlPlaylistList>),
    Folders(Box<VlcMlFolderList>),
    Labels(Box<VlcMlLabelList>),
    Bookmarks(Box<VlcMlBookmarkList>),
}

/// Callback type invoked for medialibrary events (`vlc_ml_callback_t`).
pub type VlcMlCallback = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// Opaque handle returned by [`vlc_ml_event_register_callback`] (`vlc_ml_event_callback_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcMlEventCallback {
    pub id: u64,
}

/// Callbacks supplied by core to the medialibrary module (`vlc_medialibrary_callbacks_t`).
pub trait VlcMedialibraryCallbacks: Send + Sync {
    fn send_event(&self, event: &VlcMlEvent);
}

/// Module backend trait implemented by medialibrary plugins (`vlc_medialibrary_module_t`).
pub trait VlcMedialibraryModuleBackend: Send + Sync {
    fn on_attach(&mut self, _callbacks: Arc<dyn VlcMedialibraryCallbacks>) -> VlcResult<()> {
        Ok(())
    }

    fn on_detach(&mut self) {}

    fn get(&self, query: &VlcMlGetRequest) -> Option<VlcMlGetResult>;

    fn control(&self, request: &VlcMlControlRequest) -> VlcResult<VlcMlControlResult>;

    fn list(
        &self,
        request: &VlcMlListRequest,
        params: Option<&VlcMlQueryParams>,
    ) -> VlcResult<VlcMlListResult>;
}

/// Core-side callback bridge bound to a `VlcMedialibrary` (`callbacks` in `medialibrary.c`).
struct CoreCallbacks {
    ml: std::sync::Weak<VlcMedialibrary>,
}

impl VlcMedialibraryCallbacks for CoreCallbacks {
    fn send_event(&self, event: &VlcMlEvent) {
        if let Some(ml) = self.ml.upgrade() {
            ml.event_send(event);
        }
    }
}

struct CallbackSlot {
    id: u64,
    cb: VlcMlCallback,
}

#[derive(Default)]
struct CallbackState {
    entries: Vec<CallbackSlot>,
    dispatch_thread: Option<ThreadId>,
    dispatch_depth: usize,
}

struct DispatchGuard<'a> {
    state: &'a Mutex<CallbackState>,
    _dispatch_lock_guard: Option<MutexGuard<'a, ()>>,
}

impl Drop for DispatchGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.dispatch_depth = guard.dispatch_depth.saturating_sub(1);
            if guard.dispatch_depth == 0 {
                guard.dispatch_thread = None;
            }
        }
    }
}

/// Minimal `libvlc` instance context holding the medialibrary singleton.
pub struct LibVlcInstance {
    media_library: Mutex<Option<Arc<VlcMedialibrary>>>,
}

impl Default for LibVlcInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl LibVlcInstance {
    pub fn new() -> Self {
        Self {
            media_library: Mutex::new(None),
        }
    }

    pub fn set_media_library(&self, ml: Option<Arc<VlcMedialibrary>>) {
        if let Ok(mut guard) = self.media_library.lock() {
            *guard = ml;
        }
    }

    pub fn media_library(&self) -> Option<Arc<VlcMedialibrary>> {
        self.media_library.lock().ok().and_then(|g| g.clone())
    }
}

/// Public medialibrary handle (`vlc_medialibrary_t` + `vlc_medialibrary_module_t`).
pub struct VlcMedialibrary {
    module_name: String,
    module_loaded: AtomicBool,
    next_cb_id: AtomicU64,
    dispatch_lock: Mutex<()>,
    cbs_state: Mutex<CallbackState>,
    backend: Mutex<Option<Box<dyn VlcMedialibraryModuleBackend>>>,
}

impl VlcMedialibrary {
    /// Dispatches an event to all registered listeners (`vlc_ml_event_send`).
    pub fn event_send(&self, event: &VlcMlEvent) {
        let current_tid = std::thread::current().id();
        let is_reentrant = {
            let mut state = match self.cbs_state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if state.dispatch_thread == Some(current_tid) {
                state.dispatch_depth += 1;
                true
            } else {
                false
            }
        };

        let _dispatch_guard = if is_reentrant {
            None
        } else {
            let dl = match self.dispatch_lock.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if let Ok(mut state) = self.cbs_state.lock() {
                state.dispatch_thread = Some(current_tid);
                state.dispatch_depth = 1;
            }
            Some(dl)
        };

        let _guard = DispatchGuard {
            state: &self.cbs_state,
            _dispatch_lock_guard: _dispatch_guard,
        };

        let snapshot: Vec<(u64, VlcMlCallback)> = {
            let state = match self.cbs_state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            state
                .entries
                .iter()
                .map(|slot| (slot.id, Arc::clone(&slot.cb)))
                .collect()
        };

        for (id, cb) in snapshot {
            let still_registered = self
                .cbs_state
                .lock()
                .map(|state| state.entries.iter().any(|slot| slot.id == id))
                .unwrap_or(false);
            if still_registered {
                cb(event);
            }
        }
    }

    /// Returns whether no callbacks are currently registered.
    pub fn has_no_callbacks(&self) -> bool {
        self.cbs_state
            .lock()
            .map(|state| state.entries.is_empty())
            .unwrap_or(true)
    }

    /// Returns the number of registered event callbacks.
    pub fn callback_count(&self) -> usize {
        self.cbs_state
            .lock()
            .map(|state| state.entries.len())
            .unwrap_or(0)
    }

    /// Returns the module name (`"medialibrary"`).
    pub fn module_name(&self) -> &str {
        &self.module_name
    }

    /// Returns whether a backend module is currently attached.
    pub fn is_loaded(&self) -> bool {
        self.module_loaded.load(Ordering::Acquire)
    }
}

/// Registers a medialibrary event callback (`vlc_ml_event_register_callback`).
pub fn vlc_ml_event_register_callback(
    ml: &VlcMedialibrary,
    cb: impl Fn(&VlcMlEvent) + Send + Sync + 'static,
) -> VlcMlEventCallback {
    let id = ml.next_cb_id.fetch_add(1, Ordering::Relaxed);
    let mut state = ml
        .cbs_state
        .lock()
        .expect("medialibrary callback mutex poisoned");
    state.entries.push(CallbackSlot {
        id,
        cb: Arc::new(cb),
    });
    VlcMlEventCallback { id }
}

/// Unregisters a previously registered callback (`vlc_ml_event_unregister_callback`).
pub fn vlc_ml_event_unregister_callback(
    ml: &VlcMedialibrary,
    cb: VlcMlEventCallback,
) -> bool {
    let current_tid = std::thread::current().id();
    let in_current_dispatch = ml
        .cbs_state
        .lock()
        .map(|s| s.dispatch_thread == Some(current_tid))
        .unwrap_or(false);

    let _dispatch_guard = if in_current_dispatch {
        None
    } else {
        ml.dispatch_lock.lock().ok()
    };

    let mut state = match ml.cbs_state.lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    let before = state.entries.len();
    state.entries.retain(|slot| slot.id != cb.id);
    state.entries.len() < before
}

/// Unregisters a callback synchronously from within an executing callback
/// (`vlc_ml_event_unregister_from_callback`).
pub fn vlc_ml_event_unregister_from_callback(
    ml: &VlcMedialibrary,
    cb: VlcMlEventCallback,
) -> VlcResult<()> {
    let current_tid = std::thread::current().id();
    let mut state = ml
        .cbs_state
        .lock()
        .map_err(|_| VlcError::Generic("callback mutex poisoned".into()))?;
    if state.dispatch_thread != Some(current_tid) {
        return Err(VlcError::InvalidArg(
            "vlc_ml_event_unregister_from_callback called without active callback dispatch lock"
                .into(),
        ));
    }
    let before = state.entries.len();
    state.entries.retain(|slot| slot.id != cb.id);
    if state.entries.len() == before {
        return Err(VlcError::NotFound(format!(
            "callback id {} not registered",
            cb.id
        )));
    }
    Ok(())
}

/// Creates and initializes a medialibrary instance with a backend module (`libvlc_MlCreate`).
pub fn libvlc_ml_create<F>(
    libvlc: Option<&LibVlcInstance>,
    module_factory: F,
) -> VlcResult<Arc<VlcMedialibrary>>
where
    F: FnOnce() -> VlcResult<Box<dyn VlcMedialibraryModuleBackend>>,
{
    let mut backend = module_factory()?;
    let ml = Arc::new(VlcMedialibrary {
        module_name: "medialibrary".to_owned(),
        module_loaded: AtomicBool::new(true),
        next_cb_id: AtomicU64::new(1),
        dispatch_lock: Mutex::new(()),
        cbs_state: Mutex::new(CallbackState::default()),
        backend: Mutex::new(None),
    });

    let callbacks: Arc<dyn VlcMedialibraryCallbacks> = Arc::new(CoreCallbacks {
        ml: Arc::downgrade(&ml),
    });
    if let Err(err) = backend.on_attach(callbacks) {
        ml.module_loaded.store(false, Ordering::Release);
        return Err(err);
    }

    {
        let mut slot = ml
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".into()))?;
        *slot = Some(backend);
    }

    if let Some(instance) = libvlc {
        instance.set_media_library(Some(Arc::clone(&ml)));
    }
    Ok(ml)
}

/// Tears down and releases a medialibrary instance (`libvlc_MlRelease`).
pub fn libvlc_ml_release(
    libvlc: Option<&LibVlcInstance>,
    ml: &VlcMedialibrary,
) -> VlcResult<()> {
    if let Ok(mut guard) = ml.backend.lock() {
        if let Some(mut backend) = guard.take() {
            backend.on_detach();
        }
    }
    ml.module_loaded.store(false, Ordering::Release);

    if let Some(instance) = libvlc {
        if let Some(current) = instance.media_library() {
            if std::ptr::eq(Arc::as_ptr(&current), ml as *const VlcMedialibrary) {
                instance.set_media_library(None);
            }
        }
    }

    if !ml.has_no_callbacks() {
        return Err(VlcError::Generic(
            "medialibrary released while event callbacks are still registered".into(),
        ));
    }
    Ok(())
}

/// Retrieves the medialibrary instance associated with a `libvlc` context (`vlc_ml_instance_get`).
pub fn vlc_ml_instance_get(libvlc: &LibVlcInstance) -> Option<Arc<VlcMedialibrary>> {
    libvlc.media_library()
}

// -------------------------------------------------------------------------------------------------
// Release helpers (mirroring `src/misc/medialibrary.c` lines 135-420)

fn vlc_ml_thumbnails_release(thumbnails: &mut [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT]) {
    for thumb in thumbnails.iter_mut() {
        thumb.psz_mrl = None;
    }
}

fn vlc_ml_show_release_inner(show: &mut VlcMlShow) {
    show.psz_artwork_mrl = None;
    show.psz_name = None;
    show.psz_summary = None;
    show.psz_tvdb_id = None;
}

/// Releases a [`VlcMlShow`] (`vlc_ml_show_release`).
pub fn vlc_ml_show_release(show: Option<Box<VlcMlShow>>) {
    if let Some(mut s) = show {
        vlc_ml_show_release_inner(&mut s);
    }
}

fn vlc_ml_media_release_tracks_inner(tracks: Option<Box<VlcMlMediaTrackList>>) {
    if let Some(mut list) = tracks {
        for track in &mut list.p_items {
            track.psz_codec = None;
            track.psz_language = None;
            track.psz_description = None;
            if track.i_type == VlcMlTrackType::Subtitle {
                if let VlcMlMediaTrackDetails::Subtitle(sub) = &mut track.details {
                    sub.psz_encoding = None;
                }
            }
        }
    }
}

fn vlc_ml_media_release_inner(media: &mut VlcMlMedia) {
    vlc_ml_file_list_release(media.p_files.take());
    vlc_ml_media_release_tracks_inner(media.p_tracks.take());
    media.psz_filename = None;
    media.psz_title = None;
    vlc_ml_thumbnails_release(&mut media.thumbnails);
    match media.i_subtype {
        VlcMlMediaSubtype::AlbumTrack => {}
        VlcMlMediaSubtype::ShowEpisode => {
            if let VlcMlMediaSubtypeData::ShowEpisode(ep) = &mut media.subtype_data {
                ep.psz_summary = None;
                ep.psz_tvdb_id = None;
            }
        }
        VlcMlMediaSubtype::Movie => {
            if let VlcMlMediaSubtypeData::Movie(movie) = &mut media.subtype_data {
                movie.psz_summary = None;
                movie.psz_imdb_id = None;
            }
        }
        VlcMlMediaSubtype::Unknown => {}
    }
}

fn vlc_ml_artist_release_inner(artist: &mut VlcMlArtist) {
    vlc_ml_thumbnails_release(&mut artist.thumbnails);
    artist.psz_name = None;
    artist.psz_shortbio = None;
    artist.psz_mb_id = None;
}

/// Releases a [`VlcMlArtist`] (`vlc_ml_artist_release`).
pub fn vlc_ml_artist_release(artist: Option<Box<VlcMlArtist>>) {
    if let Some(mut a) = artist {
        vlc_ml_artist_release_inner(&mut a);
    }
}

fn vlc_ml_album_release_inner(album: &mut VlcMlAlbum) {
    vlc_ml_thumbnails_release(&mut album.thumbnails);
    album.psz_artist = None;
    album.psz_summary = None;
    album.psz_title = None;
}

/// Releases a [`VlcMlAlbum`] (`vlc_ml_album_release`).
pub fn vlc_ml_album_release(album: Option<Box<VlcMlAlbum>>) {
    if let Some(mut a) = album {
        vlc_ml_album_release_inner(&mut a);
    }
}

/// Releases a [`VlcMlGenre`] (`vlc_ml_genre_release`).
pub fn vlc_ml_genre_release(genre: Option<Box<VlcMlGenre>>) {
    if let Some(mut g) = genre {
        vlc_ml_thumbnails_release(&mut g.thumbnails);
        g.psz_name = None;
    }
}

fn vlc_ml_group_release_inner(group: &mut VlcMlGroup) {
    group.psz_name = None;
}

/// Releases a [`VlcMlGroup`] (`vlc_ml_group_release`).
pub fn vlc_ml_group_release(group: Option<Box<VlcMlGroup>>) {
    if let Some(mut g) = group {
        vlc_ml_group_release_inner(&mut g);
    }
}

fn vlc_ml_playlist_release_inner(playlist: &mut VlcMlPlaylist) {
    playlist.psz_name = None;
    playlist.psz_mrl = None;
    playlist.psz_artwork_mrl = None;
}

/// Releases a [`VlcMlPlaylist`] (`vlc_ml_playlist_release`).
pub fn vlc_ml_playlist_release(playlist: Option<Box<VlcMlPlaylist>>) {
    if let Some(mut p) = playlist {
        vlc_ml_playlist_release_inner(&mut p);
    }
}

/// Releases a [`VlcMlMedia`] (`vlc_ml_media_release`).
pub fn vlc_ml_media_release(media: Option<Box<VlcMlMedia>>) {
    if let Some(mut m) = media {
        vlc_ml_media_release_inner(&mut m);
    }
}

fn vlc_folder_release_inner(folder: &mut VlcMlFolder) {
    folder.psz_name = None;
    folder.psz_mrl = None;
}

/// Releases a [`VlcMlFolder`] (`vlc_ml_folder_release`).
pub fn vlc_ml_folder_release(folder: Option<Box<VlcMlFolder>>) {
    if let Some(mut f) = folder {
        vlc_folder_release_inner(&mut f);
    }
}

/// Releases a [`VlcMlLabelList`] (`vlc_ml_label_list_release`).
pub fn vlc_ml_label_list_release(list: Option<Box<VlcMlLabelList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            item.psz_name = None;
        }
    }
}

/// Releases a [`VlcMlFileList`] (`vlc_ml_file_list_release`).
pub fn vlc_ml_file_list_release(list: Option<Box<VlcMlFileList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            item.psz_mrl = None;
        }
    }
}

/// Releases a [`VlcMlArtistList`] (`vlc_ml_artist_list_release`).
pub fn vlc_ml_artist_list_release(list: Option<Box<VlcMlArtistList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_artist_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlMediaList`] (`vlc_ml_media_list_release`).
pub fn vlc_ml_media_list_release(list: Option<Box<VlcMlMediaList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_media_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlAlbumList`] (`vlc_ml_album_list_release`).
pub fn vlc_ml_album_list_release(list: Option<Box<VlcMlAlbumList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_album_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlShowList`] (`vlc_ml_show_list_release`).
pub fn vlc_ml_show_list_release(list: Option<Box<VlcMlShowList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_show_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlGenreList`] (`vlc_ml_genre_list_release`).
pub fn vlc_ml_genre_list_release(list: Option<Box<VlcMlGenreList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            item.psz_name = None;
        }
    }
}

/// Releases a [`VlcMlGroupList`] (`vlc_ml_group_list_release`).
pub fn vlc_ml_group_list_release(list: Option<Box<VlcMlGroupList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_group_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlPlaylistList`] (`vlc_ml_playlist_list_release`).
pub fn vlc_ml_playlist_list_release(list: Option<Box<VlcMlPlaylistList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_playlist_release_inner(item);
        }
    }
}

/// Releases a [`VlcMlFolderList`] (`vlc_ml_folder_list_release`).
pub fn vlc_ml_folder_list_release(list: Option<Box<VlcMlFolderList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_folder_release_inner(item);
        }
    }
}

/// Releases string fields inside [`VlcMlPlaybackStatesAll`] (`vlc_ml_playback_states_all_release`).
pub fn vlc_ml_playback_states_all_release(prefs: &mut VlcMlPlaybackStatesAll) {
    prefs.current_video_track = None;
    prefs.current_audio_track = None;
    prefs.current_subtitle_track = None;
    prefs.aspect_ratio = None;
    prefs.crop = None;
    prefs.deinterlace = None;
    prefs.video_filter = None;
}

fn vlc_ml_bookmark_release_inner(bookmark: &mut VlcMlBookmark) {
    bookmark.psz_name = None;
    bookmark.psz_description = None;
}

/// Releases a [`VlcMlBookmark`] (`vlc_ml_bookmark_release`).
pub fn vlc_ml_bookmark_release(bookmark: Option<Box<VlcMlBookmark>>) {
    if let Some(mut b) = bookmark {
        vlc_ml_bookmark_release_inner(&mut b);
    }
}

/// Releases a [`VlcMlBookmarkList`] (`vlc_ml_bookmark_list_release`).
pub fn vlc_ml_bookmark_list_release(list: Option<Box<VlcMlBookmarkList>>) {
    if let Some(mut l) = list {
        for item in &mut l.p_items {
            vlc_ml_bookmark_release_inner(item);
        }
    }
}

// -------------------------------------------------------------------------------------------------
// Query/Control/List dispatchers (mirroring `src/misc/medialibrary.c` lines 422-449)

/// Dispatches a single-entity lookup query (`vlc_ml_get`).
pub fn vlc_ml_get(ml: &VlcMedialibrary, query: &VlcMlGetRequest) -> Option<VlcMlGetResult> {
    let guard = ml.backend.lock().ok()?;
    let backend = guard.as_ref()?;
    backend.get(query)
}

/// Dispatches a control operation (`vlc_ml_control`).
pub fn vlc_ml_control(
    ml: &VlcMedialibrary,
    request: &VlcMlControlRequest,
) -> VlcResult<VlcMlControlResult> {
    let guard = ml
        .backend
        .lock()
        .map_err(|_| VlcError::Generic("medialibrary backend mutex poisoned".into()))?;
    let backend = guard
        .as_ref()
        .ok_or_else(|| VlcError::NoObj)?;
    backend.control(request)
}

/// Dispatches a list or count query (`vlc_ml_list`).
pub fn vlc_ml_list(
    ml: &VlcMedialibrary,
    request: &VlcMlListRequest,
    params: Option<&VlcMlQueryParams>,
) -> VlcResult<VlcMlListResult> {
    let guard = ml
        .backend
        .lock()
        .map_err(|_| VlcError::Generic("medialibrary backend mutex poisoned".into()))?;
    let backend = guard
        .as_ref()
        .ok_or_else(|| VlcError::NoObj)?;
    backend.list(request, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        callbacks: Option<Arc<dyn VlcMedialibraryCallbacks>>,
        paused: Mutex<bool>,
        sample_media: VlcMlMedia,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                callbacks: None,
                paused: Mutex::new(false),
                sample_media: VlcMlMedia {
                    i_id: 42,
                    i_type: VlcMlMediaType::Video,
                    i_subtype: VlcMlMediaSubtype::Movie,
                    psz_title: Some("Sample Movie".into()),
                    psz_filename: Some("sample.mkv".into()),
                    i_duration: 120_000,
                    subtype_data: VlcMlMediaSubtypeData::Movie(VlcMlMovie {
                        psz_summary: Some("A test movie".into()),
                        psz_imdb_id: Some("tt0000042".into()),
                    }),
                    ..Default::default()
                },
            }
        }
    }

    impl VlcMedialibraryModuleBackend for MockBackend {
        fn on_attach(&mut self, callbacks: Arc<dyn VlcMedialibraryCallbacks>) -> VlcResult<()> {
            self.callbacks = Some(callbacks);
            Ok(())
        }

        fn on_detach(&mut self) {
            self.callbacks = None;
        }

        fn get(&self, query: &VlcMlGetRequest) -> Option<VlcMlGetResult> {
            match query {
                VlcMlGetRequest::Media(id) if *id == self.sample_media.i_id => {
                    Some(VlcMlGetResult::Media(Box::new(self.sample_media.clone())))
                }
                _ => None,
            }
        }

        fn control(&self, request: &VlcMlControlRequest) -> VlcResult<VlcMlControlResult> {
            match request {
                VlcMlControlRequest::PauseBackground => {
                    *self.paused.lock().unwrap() = true;
                    if let Some(cbs) = &self.callbacks {
                        cbs.send_event(&VlcMlEvent {
                            i_type: VlcMlEventType::BackgroundIdleChanged,
                            payload: VlcMlEventPayload::BackgroundIdleChanged { b_idle: true },
                        });
                    }
                    Ok(VlcMlControlResult::Unit)
                }
                VlcMlControlRequest::ResumeBackground => {
                    *self.paused.lock().unwrap() = false;
                    Ok(VlcMlControlResult::Unit)
                }
                VlcMlControlRequest::IsIndexed { mrl } => {
                    Ok(VlcMlControlResult::Bool(mrl.starts_with("file:///")))
                }
                _ => Err(VlcError::Unsupported("unhandled mock control".into())),
            }
        }

        fn list(
            &self,
            request: &VlcMlListRequest,
            params: Option<&VlcMlQueryParams>,
        ) -> VlcResult<VlcMlListResult> {
            let favorite_only = params.map(|p| p.b_favorite_only).unwrap_or(false);
            match request.query_kind() {
                VlcMlListQuery::ListMedia => {
                    let items = if favorite_only && !self.sample_media.b_is_favorite {
                        Vec::new()
                    } else {
                        vec![self.sample_media.clone()]
                    };
                    Ok(VlcMlListResult::Media(Box::new(VlcMlMediaList {
                        p_items: items,
                    })))
                }
                VlcMlListQuery::CountMedia => {
                    let count = if favorite_only && !self.sample_media.b_is_favorite {
                        0
                    } else {
                        1
                    };
                    Ok(VlcMlListResult::Count(count))
                }
                _ => Err(VlcError::Unsupported("unhandled mock list query".into())),
            }
        }
    }

    #[test]
    fn lifecycle_and_query_dispatch() {
        let libvlc = LibVlcInstance::new();
        let ml = libvlc_ml_create(Some(&libvlc), || Ok(Box::new(MockBackend::new())))
            .expect("medialibrary creation succeeds");

        assert!(ml.is_loaded());
        assert_eq!(ml.module_name(), "medialibrary");
        assert!(vlc_ml_instance_get(&libvlc).is_some());

        let got = vlc_ml_get(&ml, &VlcMlGetRequest::Media(42));
        match got {
            Some(VlcMlGetResult::Media(m)) => {
                assert_eq!(m.psz_title.as_deref(), Some("Sample Movie"));
                vlc_ml_media_release(Some(m));
            }
            other => panic!("unexpected get result: {other:?}"),
        }
        assert!(vlc_ml_get(&ml, &VlcMlGetRequest::Media(999)).is_none());

        let indexed = vlc_ml_control(
            &ml,
            &VlcMlControlRequest::IsIndexed {
                mrl: "file:///media/videos".into(),
            },
        )
        .unwrap();
        assert_eq!(indexed, VlcMlControlResult::Bool(true));

        let params = vlc_ml_query_params_create();
        assert_eq!(params.i_sort, VlcMlSortingCriteria::Default);
        let listed = vlc_ml_list(
            &ml,
            &VlcMlListRequest::Simple(VlcMlListQuery::ListMedia),
            Some(&params),
        )
        .unwrap();
        match listed {
            VlcMlListResult::Media(list) => {
                assert_eq!(list.i_nb_items(), 1);
                vlc_ml_media_list_release(Some(list));
            }
            other => panic!("unexpected list result: {other:?}"),
        }

        libvlc_ml_release(Some(&libvlc), &ml).expect("clean release");
        assert!(!ml.is_loaded());
        assert!(vlc_ml_instance_get(&libvlc).is_none());
    }

    #[test]
    fn callback_registration_and_self_unregister() {
        let ml = libvlc_ml_create(None, || Ok(Box::new(MockBackend::new()))).unwrap();

        let hits = Arc::new(Mutex::new(Vec::<VlcMlEventType>::new()));
        let hits_clone = Arc::clone(&hits);
        let handle_slot = Arc::new(Mutex::new(None::<VlcMlEventCallback>));
        let slot_clone = Arc::clone(&handle_slot);
        let ml_weak = Arc::downgrade(&ml);

        let cb = vlc_ml_event_register_callback(&ml, move |event| {
            hits_clone.lock().unwrap().push(event.i_type);
            if let (Some(ml_arc), Some(handle)) = (
                ml_weak.upgrade(),
                slot_clone.lock().unwrap().take(),
            ) {
                vlc_ml_event_unregister_from_callback(&ml_arc, handle).unwrap();
            }
        });
        *handle_slot.lock().unwrap() = Some(cb);
        assert_eq!(ml.callback_count(), 1);

        // Calling unregister_from_callback outside an active callback must fail.
        assert!(vlc_ml_event_unregister_from_callback(&ml, cb).is_err());

        // Trigger an event via control; callback runs once and removes itself.
        vlc_ml_control(&ml, &VlcMlControlRequest::PauseBackground).unwrap();
        vlc_ml_control(&ml, &VlcMlControlRequest::PauseBackground).unwrap();

        assert_eq!(hits.lock().unwrap().as_slice(), &[VlcMlEventType::BackgroundIdleChanged]);
        assert!(ml.has_no_callbacks());
        libvlc_ml_release(None, &ml).unwrap();
    }

    #[test]
    fn release_with_active_callback_reports_error_until_unregistered() {
        let ml = libvlc_ml_create(None, || Ok(Box::new(MockBackend::new()))).unwrap();
        let cb = vlc_ml_event_register_callback(&ml, |_| {});
        assert!(libvlc_ml_release(None, &ml).is_err());
        assert!(vlc_ml_event_unregister_callback(&ml, cb));
        assert!(!vlc_ml_event_unregister_callback(&ml, cb));
        assert!(libvlc_ml_release(None, &ml).is_ok());
    }

    #[test]
    fn release_helpers_clear_nested_fields_safely() {
        let mut prefs = VlcMlPlaybackStatesAll {
            rate: 1.25,
            zoom: 1.0,
            current_title: 2,
            current_video_track: Some("1".into()),
            current_audio_track: Some("2".into()),
            current_subtitle_track: Some("3".into()),
            aspect_ratio: Some("16:9".into()),
            crop: Some("16:9".into()),
            deinterlace: Some("yadif".into()),
            video_filter: Some("adjust".into()),
        };
        vlc_ml_playback_states_all_release(&mut prefs);
        assert!(prefs.current_video_track.is_none());
        assert!(prefs.video_filter.is_none());

        vlc_ml_show_release(None);
        vlc_ml_artist_release(None);
        vlc_ml_album_release(None);
        vlc_ml_genre_release(None);
        vlc_ml_group_release(None);
        vlc_ml_playlist_release(None);
        vlc_ml_folder_release(None);
        vlc_ml_bookmark_release(None);
        vlc_ml_label_list_release(None);
        vlc_ml_file_list_release(None);
        vlc_ml_artist_list_release(None);
        vlc_ml_media_list_release(None);
        vlc_ml_album_list_release(None);
        vlc_ml_show_list_release(None);
        vlc_ml_genre_list_release(None);
        vlc_ml_group_list_release(None);
        vlc_ml_playlist_list_release(None);
        vlc_ml_folder_list_release(None);
        vlc_ml_bookmark_list_release(None);

        let bookmark_list = Box::new(VlcMlBookmarkList {
            p_items: vec![VlcMlBookmark {
                i_media_id: 1,
                i_time: 5000,
                psz_name: Some("Intro".into()),
                psz_description: Some("Opening scene".into()),
            }],
        });
        vlc_ml_bookmark_list_release(Some(bookmark_list));
    }
}
