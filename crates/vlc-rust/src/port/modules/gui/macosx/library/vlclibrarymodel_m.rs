//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryModel.m`.
//!
//! Original work:
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// Notification Name Constants
// ============================================================================

pub const VLC_LIBRARY_MODEL_ARTIST_LIST_RESET: &str = "VLCLibraryModelArtistListReset";
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str = "VLCLibraryModelGenreListReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED: &str =
    "VLCLibraryModelListOfMonitoredFoldersUpdated";
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED: &str =
    "VLCLibraryModelMediaItemThumbnailGenerated";

pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str = "VLCLibraryModelAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelFavoriteVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteAlbumsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET: &str =
    "VLCLibraryModelFavoriteArtistsListReset";
pub const VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET: &str =
    "VLCLibraryModelFavoriteGenresListReset";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelHistoryMediaListReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET: &str = "VLCLibraryModelListOfShowsReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET: &str = "VLCLibraryModelListOfMoviesReset";

pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str = "VLCLibraryModelPlaylistAdded";

pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelVideoMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_ALBUM_DELETED: &str = "VLCLibraryModelAlbumDeleted";
pub const VLC_LIBRARY_MODEL_ARTIST_DELETED: &str = "VLCLibraryModelArtistDeleted";
pub const VLC_LIBRARY_MODEL_GENRE_DELETED: &str = "VLCLibraryModelGenreDeleted";
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str = "VLCLibraryModelPlaylistDeleted";
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";

pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentsMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str = "VLCLibraryModelPlaylistUpdated";
pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";

pub const VLC_LIBRARY_MODEL_DISCOVERY_STARTED: &str = "VLCLibraryModelDiscoveryStarted";
pub const VLC_LIBRARY_MODEL_DISCOVERY_PROGRESS: &str = "VLCLibraryModelDiscoveryProgress";
pub const VLC_LIBRARY_MODEL_DISCOVERY_COMPLETED: &str = "VLCLibraryModelDiscoveryCompleted";
pub const VLC_LIBRARY_MODEL_DISCOVERY_FAILED: &str = "VLCLibraryModelDiscoveryFailed";

pub const DEFAULT_RECENT_MEDIA_LIMIT: u32 = 20;
pub const RECENTLY_ADDED_MEDIA_LIMIT: u32 = 20;
pub const MOST_PLAYED_AUDIO_MEDIA_LIMIT: u32 = 20;

// ============================================================================
// Media Library Enums & Query Params
// ============================================================================

/// Sorting criteria (`enum vlc_ml_sorting_criteria_t`).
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

/// Media type (`enum vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media subtype (`enum vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// History scope (`enum vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlHistoryType {
    #[default]
    Global,
    Local,
    Network,
}

/// Playlist type filter (`enum vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    #[default]
    All,
    Audio,
    Video,
    AudioOnly,
    VideoOnly,
}

/// Parent entity type (`enum vlc_ml_parent_type`).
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

/// Parent group type used by macOS library views (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Query parameters (`vlc_ml_query_params_t`).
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
    pub fn new() -> Self {
        Self::default()
    }
}

// ============================================================================
// Library Data Models
// ============================================================================

/// Media item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub media_subtype: VlcMlMediaSubtype,
    pub title: String,
    pub display_string: String,
    pub duration_ms: i64,
    pub year: i32,
    pub play_count: u32,
    pub last_played_date: i64,
    pub progress: f32,
    pub favorited: bool,
    pub small_artwork_mrl: String,
}

impl VlcMediaLibraryMediaItem {
    pub fn duration_tick(&self) -> VlcTick {
        if self.duration_ms <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_ms(self.duration_ms)
        }
    }
}

/// Artist (`VLCMediaLibraryArtist`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub short_biography: String,
    pub music_brainz_id: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub favorited: bool,
    pub media_items: Vec<i64>,
}

/// Album (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub duration_ms: i64,
    pub year: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub favorited: bool,
    pub media_items: Vec<i64>,
}

/// Genre (`VLCMediaLibraryGenre`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub number_of_tracks: u32,
    pub favorited: bool,
    pub media_items: Vec<i64>,
}

/// Show (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub summary: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
}

/// Movie (`VLCMediaLibraryMovie`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub imdb_id: String,
}

/// Playlist (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub mrl: String,
    pub number_of_media: u32,
    pub duration_ms: i64,
    pub read_only: bool,
    pub favorited: bool,
}

/// Monitored folder entry point (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryEntryPoint {
    pub folder_id: i64,
    pub name: String,
    pub mrl: String,
    pub present: bool,
    pub banned: bool,
}

/// Folder observer handle (`VLCMediaLibraryFolderObserver`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryFolderObserver {
    pub url: String,
}

/// Polymorphic library item wrapper (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryItem {
    MediaItem(VlcMediaLibraryMediaItem),
    Artist(VlcMediaLibraryArtist),
    Album(VlcMediaLibraryAlbum),
    Genre(VlcMediaLibraryGenre),
    Show(VlcMediaLibraryShow),
    Movie(VlcMediaLibraryMovie),
    Playlist(VlcMediaLibraryPlaylist),
}

impl VlcLibraryItem {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem(v) => v.library_id,
            Self::Artist(v) => v.library_id,
            Self::Album(v) => v.library_id,
            Self::Genre(v) => v.library_id,
            Self::Show(v) => v.library_id,
            Self::Movie(v) => v.library_id,
            Self::Playlist(v) => v.library_id,
        }
    }

    pub fn display_string(&self) -> &str {
        match self {
            Self::MediaItem(v) => &v.display_string,
            Self::Artist(v) => &v.name,
            Self::Album(v) => &v.title,
            Self::Genre(v) => &v.name,
            Self::Show(v) => &v.name,
            Self::Movie(v) => &v.title,
            Self::Playlist(v) => &v.name,
        }
    }

    pub fn same_variant_as(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::MediaItem(_), Self::MediaItem(_))
                | (Self::Artist(_), Self::Artist(_))
                | (Self::Album(_), Self::Album(_))
                | (Self::Genre(_), Self::Genre(_))
                | (Self::Show(_), Self::Show(_))
                | (Self::Movie(_), Self::Movie(_))
                | (Self::Playlist(_), Self::Playlist(_))
        )
    }
}

// ============================================================================
// Notifications & Events
// ============================================================================

/// Notification object payload emitted by `VLCLibraryModel` / `VLCLibraryModelChangeDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryNotificationObject {
    None,
    Model,
    MediaItem(VlcMediaLibraryMediaItem),
    Album(VlcMediaLibraryAlbum),
    Artist(VlcMediaLibraryArtist),
    Genre(VlcMediaLibraryGenre),
    Show(VlcMediaLibraryShow),
    Playlist(VlcMediaLibraryPlaylist),
    LibraryId(i64),
}

/// Notification record corresponding to an `NSNotification`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryNotification {
    pub name: &'static str,
    pub object: VlcLibraryNotificationObject,
    pub user_info: HashMap<String, VlcValue>,
}

impl VlcLibraryNotification {
    pub fn new(name: &'static str, object: VlcLibraryNotificationObject) -> Self {
        Self {
            name,
            object,
            user_info: HashMap::new(),
        }
    }

    pub fn with_user_info(
        name: &'static str,
        object: VlcLibraryNotificationObject,
        user_info: HashMap<String, VlcValue>,
    ) -> Self {
        Self {
            name,
            object,
            user_info,
        }
    }
}

/// Media library events processed by `libraryCallback` (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded(VlcMediaLibraryMediaItem),
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    MediaThumbnailGenerated {
        success: bool,
        media: Option<VlcMediaLibraryMediaItem>,
    },
    ArtistAdded,
    ArtistUpdated { entity_id: i64 },
    ArtistDeleted { entity_id: i64 },
    AlbumAdded,
    AlbumUpdated { entity_id: i64 },
    AlbumDeleted { entity_id: i64 },
    GenreAdded,
    GenreUpdated { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    PlaylistAdded(Option<VlcMediaLibraryPlaylist>),
    PlaylistUpdated { entity_id: i64 },
    PlaylistDeleted { entity_id: i64 },
    FolderAdded,
    FolderUpdated,
    FolderDeleted,
    HistoryChanged(VlcMlHistoryType),
    FavoritesChanged,
    DiscoveryStarted,
    DiscoveryProgress { entry_point: Option<String> },
    DiscoveryCompleted,
    DiscoveryFailed,
}

// ============================================================================
// Media Library Backend Trait
// ============================================================================

/// Abstraction over the underlying `vlc_medialibrary_t` C API queries.
pub trait VlcMediaLibraryBackend: Send + Sync {
    fn count_audio_media(&self, params: &VlcMlQueryParams) -> usize;
    fn list_audio_media(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_video_media(&self, params: &VlcMlQueryParams) -> usize;
    fn list_video_media(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_albums(&self, params: &VlcMlQueryParams) -> usize;
    fn list_albums(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryAlbum>>;
    fn list_albums_of(
        &self,
        params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<Vec<VlcMediaLibraryAlbum>>;

    fn count_artists(&self, params: &VlcMlQueryParams, include_all: bool) -> usize;
    fn list_artists(
        &self,
        params: &VlcMlQueryParams,
        include_all: bool,
    ) -> Option<Vec<VlcMediaLibraryArtist>>;

    fn count_genres(&self, params: &VlcMlQueryParams) -> usize;
    fn list_genres(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryGenre>>;

    fn count_shows(&self, params: &VlcMlQueryParams) -> usize;
    fn list_shows(&self, params: Option<&VlcMlQueryParams>) -> Option<Vec<VlcMediaLibraryShow>>;
    fn get_show(&self, library_id: i64) -> Option<VlcMediaLibraryShow>;
    fn list_show_episodes(&self, show_id: i64) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_movies(&self, params: &VlcMlQueryParams) -> usize;
    fn list_movies(&self, params: Option<&VlcMlQueryParams>) -> Option<Vec<VlcMediaLibraryMovie>>;

    fn count_history(&self, params: &VlcMlQueryParams, history_type: VlcMlHistoryType) -> usize;
    fn list_history(
        &self,
        params: &VlcMlQueryParams,
        history_type: VlcMlHistoryType,
    ) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_video_history(&self, params: &VlcMlQueryParams) -> usize;
    fn list_video_history(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_audio_history(&self, params: &VlcMlQueryParams) -> usize;
    fn list_audio_history(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryMediaItem>>;

    fn count_playlists(&self, params: &VlcMlQueryParams, playlist_type: VlcMlPlaylistType) -> usize;
    fn list_playlists(
        &self,
        params: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> Option<Vec<VlcMediaLibraryPlaylist>>;

    fn list_entry_points(&self) -> Option<Vec<VlcMediaLibraryEntryPoint>>;

    fn get_media_item(&self, library_id: i64) -> Option<VlcMediaLibraryMediaItem>;
    fn get_album(&self, library_id: i64) -> Option<VlcMediaLibraryAlbum>;
    fn get_artist(&self, library_id: i64) -> Option<VlcMediaLibraryArtist>;
    fn get_genre(&self, library_id: i64) -> Option<VlcMediaLibraryGenre>;
    fn get_playlist(&self, library_id: i64) -> Option<VlcMediaLibraryPlaylist>;

    fn list_favorite_media(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryMediaItem>>;
    fn list_favorite_audios(&self, params: &VlcMlQueryParams)
        -> Option<Vec<VlcMediaLibraryMediaItem>>;
    fn list_favorite_videos(&self, params: &VlcMlQueryParams)
        -> Option<Vec<VlcMediaLibraryMediaItem>>;
    fn list_favorite_albums(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryAlbum>>;
    fn list_favorite_artists(&self, params: &VlcMlQueryParams)
        -> Option<Vec<VlcMediaLibraryArtist>>;
    fn list_favorite_genres(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryGenre>>;

    fn count_favorite_audios(&self, params: &VlcMlQueryParams) -> usize;
    fn count_favorite_videos(&self, params: &VlcMlQueryParams) -> usize;
    fn count_favorite_albums(&self, params: &VlcMlQueryParams) -> usize;
    fn count_favorite_artists(&self, params: &VlcMlQueryParams) -> usize;
    fn count_favorite_genres(&self, params: &VlcMlQueryParams) -> usize;
}

// ============================================================================
// Cache Versioning & Internal State
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
enum CacheSlot {
    AudioMedia,
    VideoMedia,
    RecentMedia,
    RecentAudioMedia,
    RecentlyAddedVideoMedia,
    RecentlyAddedAudioMedia,
    HistoryMedia,
    Artists,
    Albums,
    Genres,
    ListOfShows,
    ListOfMovies,
    ListOfMonitoredFolders,
    MediaTitles,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum AudioGroupKind {
    Album,
    Artist,
    Genre,
}

struct LibraryModelState {
    sort_criteria: VlcMlSortingCriteria,
    sort_descending: bool,
    filter_string: String,
    recent_media_limit: u32,
    recent_audio_media_limit: u32,

    initial_video_count: usize,
    initial_audio_count: usize,
    initial_album_count: usize,
    initial_artist_count: usize,
    initial_genre_count: usize,
    initial_show_count: usize,
    initial_movie_count: usize,
    initial_recents_count: usize,
    initial_recent_audio_count: usize,
    initial_history_count: usize,

    cache_generation: u64,
    next_token_id: u64,
    cache_update_tokens: HashMap<CacheSlot, u64>,
    pending_cache_updates: HashSet<CacheSlot>,

    media_title_counts: HashMap<String, usize>,
    show_ids_by_episode_id: HashMap<i64, i64>,
    show_refresh_tokens: HashMap<i64, u64>,

    audio_cache_needs_reload: bool,
    video_cache_needs_reload: bool,
    artist_cache_needs_reload: bool,
    album_cache_needs_reload: bool,
    genre_cache_needs_reload: bool,

    cached_audio_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_artists: Option<Vec<VlcMediaLibraryArtist>>,
    cached_albums: Option<Vec<VlcMediaLibraryAlbum>>,
    cached_genres: Option<Vec<VlcMediaLibraryGenre>>,
    cached_video_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_list_of_shows: Option<Vec<VlcMediaLibraryShow>>,
    cached_list_of_movies: Option<Vec<VlcMediaLibraryMovie>>,
    cached_recent_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_recent_audio_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_recently_added_video_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_recently_added_audio_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_history_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_list_of_monitored_folders: Option<Vec<VlcMediaLibraryEntryPoint>>,
    cached_media_titles: Option<Vec<String>>,
    folder_observers: Vec<VlcMediaLibraryFolderObserver>,

    notifications: Vec<VlcLibraryNotification>,
}

impl Default for LibraryModelState {
    fn default() -> Self {
        Self {
            sort_criteria: VlcMlSortingCriteria::Default,
            sort_descending: false,
            filter_string: String::new(),
            recent_media_limit: DEFAULT_RECENT_MEDIA_LIMIT,
            recent_audio_media_limit: 0,
            initial_video_count: 0,
            initial_audio_count: 0,
            initial_album_count: 0,
            initial_artist_count: 0,
            initial_genre_count: 0,
            initial_show_count: 0,
            initial_movie_count: 0,
            initial_recents_count: 0,
            initial_recent_audio_count: 0,
            initial_history_count: 0,
            cache_generation: 0,
            next_token_id: 1,
            cache_update_tokens: HashMap::new(),
            pending_cache_updates: HashSet::new(),
            media_title_counts: HashMap::new(),
            show_ids_by_episode_id: HashMap::new(),
            show_refresh_tokens: HashMap::new(),
            audio_cache_needs_reload: false,
            video_cache_needs_reload: false,
            artist_cache_needs_reload: false,
            album_cache_needs_reload: false,
            genre_cache_needs_reload: false,
            cached_audio_media: None,
            cached_artists: None,
            cached_albums: None,
            cached_genres: None,
            cached_video_media: None,
            cached_list_of_shows: None,
            cached_list_of_movies: None,
            cached_recent_media: None,
            cached_recent_audio_media: None,
            cached_recently_added_video_media: None,
            cached_recently_added_audio_media: None,
            cached_history_media: None,
            cached_list_of_monitored_folders: None,
            cached_media_titles: None,
            folder_observers: Vec::new(),
            notifications: Vec::new(),
        }
    }
}

/// Pure-Rust port of `VLCLibraryModel`.
pub struct VlcLibraryModel {
    backend: Option<Arc<dyn VlcMediaLibraryBackend>>,
    state: Mutex<LibraryModelState>,
}

impl VlcLibraryModel {
    /// Mirrors `+[VLCLibraryModel modelIndexFromModelItemNotification:]`.
    pub fn model_index_from_notification(
        notification: &VlcLibraryNotification,
    ) -> VlcResult<usize> {
        let value = notification
            .user_info
            .get("index")
            .ok_or_else(|| {
                VlcError::NotFound(
                    "Video item notification user info should carry index for updated item".into(),
                )
            })?;
        match value {
            VlcValue::Int(idx) if *idx >= 0 => usize::try_from(*idx)
                .map_err(|_| VlcError::InvalidArg("notification index out of range".into())),
            VlcValue::Int(_) => Err(VlcError::InvalidArg(
                "notification index cannot be negative".into(),
            )),
            _ => Err(VlcError::BadVar),
        }
    }

    /// Mirrors `-[VLCLibraryModel initWithoutMediaLibrary]`.
    pub fn new_without_media_library() -> Self {
        Self {
            backend: None,
            state: Mutex::new(LibraryModelState::default()),
        }
    }

    /// Mirrors `-[VLCLibraryModel initWithLibrary:]`.
    pub fn with_library(backend: Arc<dyn VlcMediaLibraryBackend>) -> Self {
        let mut model = Self {
            backend: Some(Arc::clone(&backend)),
            state: Mutex::new(LibraryModelState::default()),
        };

        let mut query_params = VlcMlQueryParams::new();
        let initial_video_count = backend.count_video_media(&query_params);
        let initial_audio_count = backend.count_audio_media(&query_params);
        let initial_album_count = backend.count_albums(&query_params);
        let initial_artist_count = backend.count_artists(&query_params, true);
        let initial_genre_count = backend.count_genres(&query_params);
        let initial_show_count = backend.count_shows(&query_params);
        let initial_movie_count = backend.count_movies(&query_params);
        let initial_history_count =
            backend.count_history(&query_params, VlcMlHistoryType::Global);

        {
            let mut st = model.lock_state();
            st.initial_video_count = initial_video_count;
            st.initial_audio_count = initial_audio_count;
            st.initial_album_count = initial_album_count;
            st.initial_artist_count = initial_artist_count;
            st.initial_genre_count = initial_genre_count;
            st.initial_show_count = initial_show_count;
            st.initial_movie_count = initial_movie_count;
            st.initial_history_count = initial_history_count;
            query_params.nb_results = st.recent_media_limit;
            drop(st);
        }

        let initial_recents_count = backend.count_video_history(&query_params);
        let initial_recent_audio_count = backend.count_audio_history(&query_params);
        {
            let mut st = model.lock_state();
            st.initial_recents_count = initial_recents_count;
            st.initial_recent_audio_count = initial_recent_audio_count;
        }

        model.reset_cached_list_of_monitored_folders();
        model
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, LibraryModelState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Drains pending notifications emitted by cache updates and events.
    pub fn drain_notifications(&self) -> Vec<VlcLibraryNotification> {
        let mut st = self.lock_state();
        std::mem::take(&mut st.notifications)
    }

    /// Snapshots pending notifications without clearing them.
    pub fn notifications(&self) -> Vec<VlcLibraryNotification> {
        self.lock_state().notifications.clone()
    }

    pub fn recent_media_limit(&self) -> u32 {
        self.lock_state().recent_media_limit
    }

    pub fn set_recent_media_limit(&self, limit: u32) {
        self.lock_state().recent_media_limit = limit;
    }

    pub fn recent_audio_media_limit(&self) -> u32 {
        self.lock_state().recent_audio_media_limit
    }

    pub fn set_recent_audio_media_limit(&self, limit: u32) {
        self.lock_state().recent_audio_media_limit = limit;
    }

    pub fn sort_criteria(&self) -> VlcMlSortingCriteria {
        self.lock_state().sort_criteria
    }

    pub fn sort_descending(&self) -> bool {
        self.lock_state().sort_descending
    }

    pub fn cache_generation(&self) -> u64 {
        self.lock_state().cache_generation
    }

    pub fn folder_observers(&self) -> Vec<VlcMediaLibraryFolderObserver> {
        self.lock_state().folder_observers.clone()
    }

    pub fn filter_string(&self) -> String {
        self.lock_state().filter_string.clone()
    }

    /// Mirrors `-[VLCLibraryModel setFilterString:]`.
    pub fn set_filter_string(&self, filter_string: &str) {
        {
            let mut st = self.lock_state();
            if st.filter_string == filter_string {
                return;
            }
            st.filter_string = filter_string.to_string();
        }
        self.drop_caches();
    }

    /// Mirrors `-[VLCLibraryModel sortByCriteria:andDescending:]`.
    pub fn sort_by_criteria(&self, sort_criteria: VlcMlSortingCriteria, descending: bool) {
        {
            let mut st = self.lock_state();
            if st.sort_criteria == sort_criteria && st.sort_descending == descending {
                return;
            }
            st.sort_criteria = sort_criteria;
            st.sort_descending = descending;
        }
        self.drop_caches();
    }

    fn query_params_from_state(st: &LibraryModelState) -> VlcMlQueryParams {
        VlcMlQueryParams {
            pattern: if st.filter_string.is_empty() {
                None
            } else {
                Some(st.filter_string.clone())
            },
            nb_results: 0,
            offset: 0,
            sort: st.sort_criteria,
            desc: st.sort_descending,
            favorite_only: false,
            public_only: false,
        }
    }

    pub fn query_params(&self) -> VlcMlQueryParams {
        let st = self.lock_state();
        Self::query_params_from_state(&st)
    }

    // ========================================================================
    // Cache Token / Generation Management
    // ========================================================================

    fn alloc_token(st: &mut LibraryModelState) -> u64 {
        let token = st.next_token_id;
        st.next_token_id = st.next_token_id.wrapping_add(1).max(1);
        token
    }

    fn begin_cache_update_locked(st: &mut LibraryModelState, slot: CacheSlot) -> (u64, u64) {
        let token = Self::alloc_token(st);
        let generation = st.cache_generation;
        st.cache_update_tokens.insert(slot, token);
        st.pending_cache_updates.insert(slot);
        (token, generation)
    }

    fn is_current_cache_update_locked(st: &LibraryModelState, token: u64, slot: CacheSlot) -> bool {
        st.cache_update_tokens.get(&slot).copied() == Some(token)
    }

    fn invalidate_cache_update_locked(st: &mut LibraryModelState, slot: CacheSlot) -> bool {
        let pending = st.pending_cache_updates.remove(&slot);
        st.cache_update_tokens.remove(&slot);
        pending
    }

    fn cancel_cache_update_locked(st: &mut LibraryModelState, token: u64, slot: CacheSlot) {
        if Self::is_current_cache_update_locked(st, token, slot) {
            Self::invalidate_cache_update_locked(st, slot);
        }
    }

    fn can_commit_cache_write_locked(
        st: &mut LibraryModelState,
        generation: u64,
        token: u64,
        slot: CacheSlot,
    ) -> bool {
        if generation == st.cache_generation && Self::is_current_cache_update_locked(st, token, slot) {
            st.pending_cache_updates.remove(&slot);
            true
        } else {
            false
        }
    }

    fn notify_locked(
        st: &mut LibraryModelState,
        name: &'static str,
        object: VlcLibraryNotificationObject,
    ) {
        st.notifications
            .push(VlcLibraryNotification::new(name, object));
    }

    // ========================================================================
    // Media Title Counted-Set Maintenance
    // ========================================================================

    fn cmp_localized_case_insensitive(left: &str, right: &str) -> Ordering {
        let left_lower = left.to_lowercase();
        let right_lower = right.to_lowercase();
        left_lower
            .cmp(&right_lower)
            .then_with(|| left.cmp(right))
    }

    fn replace_media_titles_from_media_locked(
        st: &mut LibraryModelState,
        old_media: Option<&[VlcMediaLibraryMediaItem]>,
        new_media: Option<&[VlcMediaLibraryMediaItem]>,
    ) {
        if let Some(old_items) = old_media {
            for item in old_items {
                if let Some(count) = st.media_title_counts.get_mut(&item.display_string) {
                    if *count <= 1 {
                        st.media_title_counts.remove(&item.display_string);
                    } else {
                        *count -= 1;
                    }
                }
            }
        }
        if let Some(new_items) = new_media {
            for item in new_items {
                *st.media_title_counts
                    .entry(item.display_string.clone())
                    .or_insert(0) += 1;
            }
        }

        if new_media.is_none() && st.media_title_counts.is_empty() {
            st.cached_media_titles = None;
        } else if new_media.is_some() || st.cached_media_titles.is_some() {
            let mut titles: Vec<String> = st.media_title_counts.keys().cloned().collect();
            titles.sort_by(|a, b| Self::cmp_localized_case_insensitive(a, b));
            st.cached_media_titles = Some(titles);
        }
    }

    fn replace_media_title_locked(
        st: &mut LibraryModelState,
        old_title: Option<&str>,
        new_title: Option<&str>,
    ) {
        if old_title == new_title {
            return;
        }

        let mut remove_title = false;
        if let Some(old_t) = old_title {
            if let Some(count) = st.media_title_counts.get_mut(old_t) {
                if *count <= 1 {
                    st.media_title_counts.remove(old_t);
                    remove_title = true;
                } else {
                    *count -= 1;
                }
            }
        }

        let mut insert_title = false;
        if let Some(new_t) = new_title {
            let count = st.media_title_counts.entry(new_t.to_string()).or_insert(0);
            if *count == 0 {
                insert_title = true;
            }
            *count += 1;
        }

        let Some(titles) = st.cached_media_titles.as_mut() else {
            return;
        };
        if !remove_title && !insert_title {
            return;
        }

        if remove_title {
            if let Some(old_t) = old_title {
                if let Some(pos) = titles.iter().position(|t| t == old_t) {
                    titles.remove(pos);
                }
            }
        }
        if insert_title {
            if let Some(new_t) = new_title {
                let idx = titles
                    .binary_search_by(|probe| Self::cmp_localized_case_insensitive(probe, new_t))
                    .unwrap_or_else(|e| e);
                titles.insert(idx, new_t.to_string());
            }
        }
    }

    // ========================================================================
    // Cached Getters & Setters
    // ========================================================================

    pub fn cached_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_audio_media.clone()
    }

    pub fn set_cached_audio_media(&self, media: Option<Vec<VlcMediaLibraryMediaItem>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::AudioMedia);
        let old = st.cached_audio_media.take();
        Self::replace_media_titles_from_media_locked(&mut st, old.as_deref(), media.as_deref());
        st.cached_audio_media = media;
        st.audio_cache_needs_reload = false;
    }

    pub fn cached_video_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_video_media.clone()
    }

    pub fn set_cached_video_media(&self, media: Option<Vec<VlcMediaLibraryMediaItem>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::VideoMedia);
        let old = st.cached_video_media.take();
        Self::replace_media_titles_from_media_locked(&mut st, old.as_deref(), media.as_deref());
        st.cached_video_media = media;
        st.video_cache_needs_reload = false;
    }

    pub fn cached_recent_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_recent_media.clone()
    }

    pub fn set_cached_recent_media(&self, media: Option<Vec<VlcMediaLibraryMediaItem>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::RecentMedia);
        st.cached_recent_media = media;
    }

    pub fn cached_recent_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_recent_audio_media.clone()
    }

    pub fn set_cached_recent_audio_media(&self, media: Option<Vec<VlcMediaLibraryMediaItem>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::RecentAudioMedia);
        st.cached_recent_audio_media = media;
    }

    pub fn cached_recently_added_video_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_recently_added_video_media.clone()
    }

    pub fn set_cached_recently_added_video_media(
        &self,
        media: Option<Vec<VlcMediaLibraryMediaItem>>,
    ) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::RecentlyAddedVideoMedia);
        st.cached_recently_added_video_media = media;
    }

    pub fn cached_recently_added_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_recently_added_audio_media.clone()
    }

    pub fn set_cached_recently_added_audio_media(
        &self,
        media: Option<Vec<VlcMediaLibraryMediaItem>>,
    ) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::RecentlyAddedAudioMedia);
        st.cached_recently_added_audio_media = media;
    }

    pub fn cached_history_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        self.lock_state().cached_history_media.clone()
    }

    pub fn set_cached_history_media(&self, media: Option<Vec<VlcMediaLibraryMediaItem>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::HistoryMedia);
        st.cached_history_media = media;
    }

    pub fn cached_list_of_shows(&self) -> Option<Vec<VlcMediaLibraryShow>> {
        self.lock_state().cached_list_of_shows.clone()
    }

    fn show_ids_by_episode_id_for_shows(
        backend: &dyn VlcMediaLibraryBackend,
        shows: &[VlcMediaLibraryShow],
    ) -> Option<HashMap<i64, i64>> {
        let mut show_ids = HashMap::new();
        for show in shows {
            if show.episode_count == 0 {
                continue;
            }
            let episodes = backend.list_show_episodes(show.library_id)?;
            for ep in episodes {
                show_ids.insert(ep.library_id, show.library_id);
            }
        }
        Some(show_ids)
    }

    fn replace_cached_shows_locked(
        st: &mut LibraryModelState,
        shows: Option<Vec<VlcMediaLibraryShow>>,
        show_ids_by_episode_id: HashMap<i64, i64>,
    ) {
        st.cached_list_of_shows = shows;
        st.show_ids_by_episode_id = show_ids_by_episode_id;
        st.show_refresh_tokens.clear();
    }

    pub fn set_cached_list_of_shows(&self, shows: Option<Vec<VlcMediaLibraryShow>>) {
        let Some(shows) = shows else {
            let mut st = self.lock_state();
            Self::invalidate_cache_update_locked(&mut st, CacheSlot::ListOfShows);
            Self::replace_cached_shows_locked(&mut st, None, HashMap::new());
            return;
        };

        let (token, generation) = {
            let mut st = self.lock_state();
            Self::begin_cache_update_locked(&mut st, CacheSlot::ListOfShows)
        };

        let show_ids = match &self.backend {
            Some(backend) => Self::show_ids_by_episode_id_for_shows(backend.as_ref(), &shows),
            None => Some(HashMap::new()),
        };

        let Some(show_ids) = show_ids else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::ListOfShows);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::ListOfShows) {
            Self::replace_cached_shows_locked(&mut st, Some(shows), show_ids);
        }
    }

    pub fn cached_list_of_movies(&self) -> Option<Vec<VlcMediaLibraryMovie>> {
        self.lock_state().cached_list_of_movies.clone()
    }

    pub fn set_cached_list_of_movies(&self, movies: Option<Vec<VlcMediaLibraryMovie>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::ListOfMovies);
        st.cached_list_of_movies = movies;
    }

    pub fn cached_list_of_monitored_folders(&self) -> Option<Vec<VlcMediaLibraryEntryPoint>> {
        self.lock_state().cached_list_of_monitored_folders.clone()
    }

    pub fn set_cached_list_of_monitored_folders(
        &self,
        folders: Option<Vec<VlcMediaLibraryEntryPoint>>,
    ) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::ListOfMonitoredFolders);
        st.cached_list_of_monitored_folders = folders;
    }

    pub fn cached_albums(&self) -> Option<Vec<VlcMediaLibraryAlbum>> {
        self.lock_state().cached_albums.clone()
    }

    pub fn set_cached_albums(&self, albums: Option<Vec<VlcMediaLibraryAlbum>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::Albums);
        st.cached_albums = albums;
        st.album_cache_needs_reload = false;
    }

    pub fn cached_artists(&self) -> Option<Vec<VlcMediaLibraryArtist>> {
        self.lock_state().cached_artists.clone()
    }

    pub fn set_cached_artists(&self, artists: Option<Vec<VlcMediaLibraryArtist>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::Artists);
        st.cached_artists = artists;
        st.artist_cache_needs_reload = false;
    }

    pub fn cached_genres(&self) -> Option<Vec<VlcMediaLibraryGenre>> {
        self.lock_state().cached_genres.clone()
    }

    pub fn set_cached_genres(&self, genres: Option<Vec<VlcMediaLibraryGenre>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::Genres);
        st.cached_genres = genres;
        st.genre_cache_needs_reload = false;
    }

    pub fn cached_media_titles(&self) -> Option<Vec<String>> {
        self.lock_state().cached_media_titles.clone()
    }

    pub fn set_cached_media_titles(&self, titles: Option<Vec<String>>) {
        let mut st = self.lock_state();
        Self::invalidate_cache_update_locked(&mut st, CacheSlot::MediaTitles);
        st.cached_media_titles = titles;
    }

    // ========================================================================
    // Cache Drops & Reset Operations
    // ========================================================================

    /// Mirrors `-[VLCLibraryModel dropCaches]`.
    pub fn drop_caches(&self) {
        {
            let mut st = self.lock_state();
            st.cache_generation = st.cache_generation.wrapping_add(1);
            st.cache_update_tokens.clear();
            st.pending_cache_updates.clear();
        }

        self.set_cached_video_media(None);
        self.set_cached_audio_media(None);
        self.set_cached_recent_media(None);
        self.set_cached_recent_audio_media(None);
        self.set_cached_recently_added_video_media(None);
        self.set_cached_recently_added_audio_media(None);
        self.set_cached_history_media(None);
        self.set_cached_list_of_shows(None);
        self.set_cached_list_of_movies(None);
        self.set_cached_list_of_monitored_folders(None);
        self.set_cached_albums(None);
        self.set_cached_artists(None);
        self.set_cached_genres(None);

        let mut st = self.lock_state();
        Self::notify_locked(
            &mut st,
            VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            VlcLibraryNotificationObject::Model,
        );
    }

    fn reset_slot(&self, slot: CacheSlot) {
        match slot {
            CacheSlot::AudioMedia => self.reset_cached_list_of_audio_media(),
            CacheSlot::VideoMedia => self.reset_cached_list_of_video_media(),
            CacheSlot::RecentAudioMedia => self.reset_cached_list_of_recent_audio_media(),
            CacheSlot::RecentMedia => self.reset_cached_list_of_recent_media(),
            CacheSlot::RecentlyAddedVideoMedia => {
                self.reset_cached_list_of_recently_added_video_media()
            }
            CacheSlot::RecentlyAddedAudioMedia => {
                self.reset_cached_list_of_recently_added_audio_media()
            }
            CacheSlot::HistoryMedia => self.reset_cached_list_of_history_media(),
            CacheSlot::Artists => self.reset_cached_list_of_artists(),
            CacheSlot::Albums => self.reset_cached_list_of_albums(),
            CacheSlot::Genres => self.reset_cached_list_of_genres(),
            CacheSlot::ListOfShows => self.reset_cached_list_of_shows(),
            CacheSlot::ListOfMovies => self.reset_cached_list_of_movies(),
            CacheSlot::ListOfMonitoredFolders => self.reset_cached_list_of_monitored_folders(),
            CacheSlot::MediaTitles => {}
        }
    }

    /// Mirrors `-[VLCLibraryModel performCacheMutationForGetters:count:block:]`.
    fn perform_cache_mutation_for_slots<F>(&self, slots: &[CacheSlot], mutation: F)
    where
        F: FnOnce(&mut LibraryModelState) -> Vec<CacheSlot>,
    {
        let to_reset: Vec<CacheSlot> = {
            let mut st = self.lock_state();
            let pending: Vec<bool> = slots
                .iter()
                .map(|&slot| Self::invalidate_cache_update_locked(&mut st, slot))
                .collect();
            let extra_resets = mutation(&mut st);

            let mut resets = Vec::new();
            for (idx, &slot) in slots.iter().enumerate() {
                if pending[idx] && !st.pending_cache_updates.contains(&slot) {
                    resets.push(slot);
                }
            }
            for slot in extra_resets {
                if !resets.contains(&slot) {
                    resets.push(slot);
                }
            }
            resets
        };

        for slot in to_reset {
            self.reset_slot(slot);
        }
    }

    // ========================================================================
    // Audio / Video / Artist / Album / Genre Listings & Counts
    // ========================================================================

    pub fn reset_cached_list_of_audio_media(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, params) = {
            let mut st = self.lock_state();
            let (token, generation) =
                Self::begin_cache_update_locked(&mut st, CacheSlot::AudioMedia);
            let params = Self::query_params_from_state(&st);
            (token, generation, params)
        };

        let Some(media) = backend.list_audio_media(&params) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::AudioMedia);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::AudioMedia) {
            let old = st.cached_audio_media.take();
            Self::replace_media_titles_from_media_locked(
                &mut st,
                old.as_deref(),
                Some(media.as_slice()),
            );
            st.cached_audio_media = Some(media);
            st.audio_cache_needs_reload = false;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_audio_media(&self) -> usize {
        if let Some(cache) = self.cached_audio_media() {
            return cache.len();
        }
        self.reset_cached_list_of_audio_media();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = Self::query_params_from_state(&st);
                return backend.count_audio_media(&params);
            }
        }
        st.initial_audio_count
    }

    pub fn list_of_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let cache = self.cached_audio_media();
        if cache.is_none() {
            self.reset_cached_list_of_audio_media();
            return self.cached_audio_media();
        }
        cache
    }

    pub fn reset_cached_list_of_artists(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, params) = {
            let mut st = self.lock_state();
            let (token, generation) = Self::begin_cache_update_locked(&mut st, CacheSlot::Artists);
            let params = Self::query_params_from_state(&st);
            (token, generation, params)
        };

        let Some(artists) = backend.list_artists(&params, true) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::Artists);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::Artists) {
            st.cached_artists = Some(artists);
            st.artist_cache_needs_reload = false;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_ARTIST_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_artists(&self) -> usize {
        if let Some(cache) = self.cached_artists() {
            return cache.len();
        }
        self.reset_cached_list_of_artists();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = Self::query_params_from_state(&st);
                return backend.count_artists(&params, true);
            }
        }
        st.initial_artist_count
    }

    pub fn list_of_artists(&self) -> Option<Vec<VlcMediaLibraryArtist>> {
        let cache = self.cached_artists();
        if cache.is_none() {
            self.reset_cached_list_of_artists();
            return self.cached_artists();
        }
        cache
    }

    pub fn reset_cached_list_of_albums(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, params) = {
            let mut st = self.lock_state();
            let (token, generation) = Self::begin_cache_update_locked(&mut st, CacheSlot::Albums);
            let params = Self::query_params_from_state(&st);
            (token, generation, params)
        };

        let Some(albums) = backend.list_albums(&params) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::Albums);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::Albums) {
            st.cached_albums = Some(albums);
            st.album_cache_needs_reload = false;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_ALBUM_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_albums(&self) -> usize {
        if let Some(cache) = self.cached_albums() {
            return cache.len();
        }
        self.reset_cached_list_of_albums();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = Self::query_params_from_state(&st);
                return backend.count_albums(&params);
            }
        }
        st.initial_album_count
    }

    pub fn list_of_albums(&self) -> Option<Vec<VlcMediaLibraryAlbum>> {
        let cache = self.cached_albums();
        if cache.is_none() {
            self.reset_cached_list_of_albums();
            return self.cached_albums();
        }
        cache
    }

    pub fn reset_cached_list_of_genres(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, params) = {
            let mut st = self.lock_state();
            let (token, generation) = Self::begin_cache_update_locked(&mut st, CacheSlot::Genres);
            let params = Self::query_params_from_state(&st);
            (token, generation, params)
        };

        let Some(genres) = backend.list_genres(&params) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::Genres);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::Genres) {
            st.cached_genres = Some(genres);
            st.genre_cache_needs_reload = false;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_GENRE_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_genres(&self) -> usize {
        if let Some(cache) = self.cached_genres() {
            return cache.len();
        }
        self.reset_cached_list_of_genres();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = Self::query_params_from_state(&st);
                return backend.count_genres(&params);
            }
        }
        st.initial_genre_count
    }

    pub fn list_of_genres(&self) -> Option<Vec<VlcMediaLibraryGenre>> {
        let cache = self.cached_genres();
        if cache.is_none() {
            self.reset_cached_list_of_genres();
            return self.cached_genres();
        }
        cache
    }

    pub fn reset_cached_list_of_video_media(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, params) = {
            let mut st = self.lock_state();
            let (token, generation) =
                Self::begin_cache_update_locked(&mut st, CacheSlot::VideoMedia);
            let params = Self::query_params_from_state(&st);
            (token, generation, params)
        };

        let Some(media) = backend.list_video_media(&params) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::VideoMedia);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::VideoMedia) {
            let old = st.cached_video_media.take();
            Self::replace_media_titles_from_media_locked(
                &mut st,
                old.as_deref(),
                Some(media.as_slice()),
            );
            st.cached_video_media = Some(media);
            st.video_cache_needs_reload = false;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_video_media(&self) -> usize {
        if let Some(cache) = self.cached_video_media() {
            return cache.len();
        }
        self.reset_cached_list_of_video_media();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = Self::query_params_from_state(&st);
                return backend.count_video_media(&params);
            }
        }
        st.initial_video_count
    }

    pub fn list_of_video_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let cache = self.cached_video_media();
        if cache.is_none() {
            self.reset_cached_list_of_video_media();
            return self.cached_video_media();
        }
        cache
    }

    pub fn list_of_media_titles(&self) -> Option<Vec<String>> {
        if self.cached_audio_media().is_none() {
            self.reset_cached_list_of_audio_media();
        }
        if self.cached_video_media().is_none() {
            self.reset_cached_list_of_video_media();
        }
        self.cached_media_titles()
    }

    // ========================================================================
    // Recent / Recently Added / History / Most Played
    // ========================================================================

    fn list_recent_media_of_type(
        &self,
        media_type: VlcMlMediaType,
        count_limit: u32,
    ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let backend = self.backend.as_ref()?;
        let filter = self.filter_string();
        let params = VlcMlQueryParams {
            pattern: if filter.is_empty() {
                None
            } else {
                Some(filter)
            },
            nb_results: count_limit,
            offset: 0,
            sort: VlcMlSortingCriteria::Default,
            desc: true,
            favorite_only: false,
            public_only: false,
        };
        match media_type {
            VlcMlMediaType::Video => backend.list_video_history(&params),
            VlcMlMediaType::Audio => backend.list_audio_history(&params),
            VlcMlMediaType::Unknown => None,
        }
    }

    pub fn count_of_recent_video_media_with_count_limit(&self, count_limit: u32) -> usize {
        let Some(backend) = &self.backend else {
            return 0;
        };
        let filter = self.filter_string();
        let params = VlcMlQueryParams {
            pattern: if filter.is_empty() {
                None
            } else {
                Some(filter)
            },
            nb_results: count_limit,
            ..VlcMlQueryParams::new()
        };
        backend.count_video_history(&params)
    }

    pub fn reset_cached_list_of_recent_media(&self) {
        let (token, generation, limit) = {
            let mut st = self.lock_state();
            let (token, generation) =
                Self::begin_cache_update_locked(&mut st, CacheSlot::RecentMedia);
            (token, generation, st.recent_media_limit)
        };

        let Some(media) = self.list_recent_media_of_type(VlcMlMediaType::Video, limit) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::RecentMedia);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::RecentMedia) {
            st.cached_recent_media = Some(media);
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_recent_media(&self) -> usize {
        if let Some(cache) = self.cached_recent_media() {
            return cache.len();
        }
        self.reset_cached_list_of_recent_media();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            let limit = st.recent_media_limit;
            drop(st);
            return self.count_of_recent_video_media_with_count_limit(limit);
        }
        st.initial_recents_count
    }

    pub fn list_of_recent_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let cache = self.cached_recent_media();
        if cache.is_none() {
            self.reset_cached_list_of_recent_media();
            return self.cached_recent_media();
        }
        cache
    }

    pub fn reset_cached_list_of_recent_audio_media(&self) {
        let (token, generation, limit) = {
            let mut st = self.lock_state();
            let (token, generation) =
                Self::begin_cache_update_locked(&mut st, CacheSlot::RecentAudioMedia);
            (token, generation, st.recent_audio_media_limit)
        };

        let Some(media) = self.list_recent_media_of_type(VlcMlMediaType::Audio, limit) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::RecentAudioMedia);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(
            &mut st,
            generation,
            token,
            CacheSlot::RecentAudioMedia,
        ) {
            st.cached_recent_audio_media = Some(media);
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_recent_audio_media(&self) -> usize {
        if let Some(cache) = self.cached_recent_audio_media() {
            return cache.len();
        }
        self.reset_cached_list_of_recent_audio_media();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let mut params = Self::query_params_from_state(&st);
                params.nb_results = st.recent_audio_media_limit;
                return backend.count_audio_history(&params);
            }
        }
        st.initial_recent_audio_count
    }

    pub fn list_of_recent_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let cache = self.cached_recent_audio_media();
        if cache.is_none() {
            self.reset_cached_list_of_recent_audio_media();
            return self.cached_recent_audio_media();
        }
        cache
    }

    pub fn reset_cached_list_of_recently_added_video_media(&self) {
        self.reset_cached_list_of_recently_added_media_of_type(VlcMlMediaType::Video);
    }

    pub fn reset_cached_list_of_recently_added_audio_media(&self) {
        self.reset_cached_list_of_recently_added_media_of_type(VlcMlMediaType::Audio);
    }

    fn reset_cached_list_of_recently_added_media_of_type(&self, media_type: VlcMlMediaType) {
        let Some(backend) = &self.backend else {
            return;
        };
        let audio = media_type == VlcMlMediaType::Audio;
        let slot = if audio {
            CacheSlot::RecentlyAddedAudioMedia
        } else {
            CacheSlot::RecentlyAddedVideoMedia
        };
        let notification = if audio {
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET
        } else {
            VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET
        };

        let (token, generation, filter) = {
            let mut st = self.lock_state();
            let (token, generation) = Self::begin_cache_update_locked(&mut st, slot);
            (token, generation, st.filter_string.clone())
        };

        let params = VlcMlQueryParams {
            pattern: if filter.is_empty() {
                None
            } else {
                Some(filter)
            },
            nb_results: RECENTLY_ADDED_MEDIA_LIMIT,
            offset: 0,
            sort: VlcMlSortingCriteria::InsertionDate,
            desc: true,
            favorite_only: false,
            public_only: false,
        };

        let media = if audio {
            backend.list_audio_media(&params)
        } else {
            backend.list_video_media(&params)
        };
        let Some(media) = media else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, slot);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, slot) {
            if audio {
                st.cached_recently_added_audio_media = Some(media);
            } else {
                st.cached_recently_added_video_media = Some(media);
            }
            Self::notify_locked(&mut st, notification, VlcLibraryNotificationObject::Model);
        }
    }

    pub fn list_of_recently_added_video_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let needs_reset = {
            let st = self.lock_state();
            st.cached_recently_added_video_media.is_none()
                && !st
                    .pending_cache_updates
                    .contains(&CacheSlot::RecentlyAddedVideoMedia)
        };
        if needs_reset {
            self.reset_cached_list_of_recently_added_video_media();
        }
        self.cached_recently_added_video_media()
    }

    pub fn list_of_recently_added_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let needs_reset = {
            let st = self.lock_state();
            st.cached_recently_added_audio_media.is_none()
                && !st
                    .pending_cache_updates
                    .contains(&CacheSlot::RecentlyAddedAudioMedia)
        };
        if needs_reset {
            self.reset_cached_list_of_recently_added_audio_media();
        }
        self.cached_recently_added_audio_media()
    }

    pub fn reset_cached_list_of_history_media(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation, filter) = {
            let mut st = self.lock_state();
            let (token, generation) =
                Self::begin_cache_update_locked(&mut st, CacheSlot::HistoryMedia);
            (token, generation, st.filter_string.clone())
        };

        let params = VlcMlQueryParams {
            pattern: if filter.is_empty() {
                None
            } else {
                Some(filter)
            },
            desc: true,
            ..VlcMlQueryParams::new()
        };

        let Some(media) = backend.list_history(&params, VlcMlHistoryType::Global) else {
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::HistoryMedia) {
            st.cached_history_media = Some(media);
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    fn refresh_cached_history_media_if_needed(&self, media_id: Option<i64>) {
        let should_reset = {
            let st = self.lock_state();
            let pending = st.pending_cache_updates.contains(&CacheSlot::HistoryMedia);
            if pending {
                true
            } else if let Some(history) = &st.cached_history_media {
                match media_id {
                    None => true,
                    Some(id) => history.iter().any(|item| item.library_id == id),
                }
            } else {
                false
            }
        };
        if should_reset {
            self.reset_cached_list_of_history_media();
        }
    }

    pub fn number_of_history_media(&self) -> usize {
        if let Some(cache) = self.cached_history_media() {
            return cache.len();
        }
        self.reset_cached_list_of_history_media();
        let st = self.lock_state();
        if !st.filter_string.is_empty() {
            if let Some(backend) = &self.backend {
                let params = VlcMlQueryParams {
                    pattern: Some(st.filter_string.clone()),
                    ..VlcMlQueryParams::new()
                };
                return backend.count_history(&params, VlcMlHistoryType::Global);
            }
        }
        st.initial_history_count
    }

    pub fn list_of_history_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        let cache = self.cached_history_media();
        if cache.is_none() {
            self.reset_cached_list_of_history_media();
            return self.cached_history_media();
        }
        cache
    }

    pub fn list_of_most_played_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        let filter = self.filter_string();
        let params = VlcMlQueryParams {
            pattern: if filter.is_empty() {
                None
            } else {
                Some(filter)
            },
            nb_results: MOST_PLAYED_AUDIO_MEDIA_LIMIT,
            offset: 0,
            sort: VlcMlSortingCriteria::PlayCount,
            desc: false,
            favorite_only: false,
            public_only: false,
        };
        let items = backend.list_audio_media(&params).unwrap_or_default();
        items.into_iter().filter(|item| item.play_count > 0).collect()
    }

    // ========================================================================
    // Shows & Movies
    // ========================================================================

    pub fn reset_cached_list_of_shows(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation) = {
            let mut st = self.lock_state();
            Self::begin_cache_update_locked(&mut st, CacheSlot::ListOfShows)
        };

        let Some(shows) = backend.list_shows(None) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::ListOfShows);
            return;
        };
        let Some(show_ids) = Self::show_ids_by_episode_id_for_shows(backend.as_ref(), &shows)
        else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::ListOfShows);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::ListOfShows) {
            Self::replace_cached_shows_locked(&mut st, Some(shows), show_ids);
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    fn refresh_cached_show_for_episode_id(&self, episode_id: i64) {
        enum Action {
            ResetShows,
            RefreshShow {
                show_id: i64,
                token: u64,
                generation: u64,
            },
            None,
        }

        let action = {
            let mut st = self.lock_state();
            if Self::invalidate_cache_update_locked(&mut st, CacheSlot::ListOfShows) {
                Action::ResetShows
            } else if let Some(&show_id) = st.show_ids_by_episode_id.get(&episode_id) {
                let refresh_pending = st.show_refresh_tokens.contains_key(&show_id);
                let token = Self::alloc_token(&mut st);
                st.show_refresh_tokens.insert(show_id, token);
                if refresh_pending {
                    Action::None
                } else {
                    Action::RefreshShow {
                        show_id,
                        token,
                        generation: st.cache_generation,
                    }
                }
            } else {
                Action::None
            }
        };

        match action {
            Action::ResetShows => self.reset_cached_list_of_shows(),
            Action::RefreshShow {
                show_id,
                token,
                generation,
            } => self.refresh_cached_show_for_library_id(show_id, token, generation),
            Action::None => {}
        }
    }

    fn refresh_cached_show_for_library_id(
        &self,
        library_id: i64,
        mut token: u64,
        mut generation: u64,
    ) {
        let Some(backend) = &self.backend else {
            return;
        };

        loop {
            let updated_show = backend.get_show(library_id);
            let mut st = self.lock_state();
            let Some(&current_token) = st.show_refresh_tokens.get(&library_id) else {
                return;
            };
            if generation != st.cache_generation {
                return;
            }
            if current_token != token {
                token = current_token;
                generation = st.cache_generation;
                continue;
            }
            st.show_refresh_tokens.remove(&library_id);

            let Some(pos) = st
                .cached_list_of_shows
                .as_ref()
                .and_then(|shows| shows.iter().position(|s| s.library_id == library_id))
            else {
                return;
            };

            let deleted = updated_show
                .as_ref()
                .map_or(true, |show| show.episode_count == 0);
            if deleted {
                if let Some(shows) = st.cached_list_of_shows.as_mut() {
                    shows.remove(pos);
                }
                st.show_ids_by_episode_id
                    .retain(|_, &mut parent_id| parent_id != library_id);
            } else if let Some(ref show) = updated_show {
                if let Some(shows) = st.cached_list_of_shows.as_mut() {
                    shows[pos] = show.clone();
                }
            }

            if deleted {
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_SHOW_DELETED,
                    VlcLibraryNotificationObject::LibraryId(library_id),
                );
            } else if let Some(show) = updated_show {
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_SHOW_UPDATED,
                    VlcLibraryNotificationObject::Show(show),
                );
            }
            return;
        }
    }

    pub fn reset_cached_list_of_movies(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation) = {
            let mut st = self.lock_state();
            Self::begin_cache_update_locked(&mut st, CacheSlot::ListOfMovies)
        };

        let Some(movies) = backend.list_movies(None) else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::ListOfMovies);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(&mut st, generation, token, CacheSlot::ListOfMovies) {
            st.cached_list_of_movies = Some(movies);
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn number_of_shows(&self) -> usize {
        if let Some(cache) = self.cached_list_of_shows() {
            return cache.len();
        }
        self.reset_cached_list_of_shows();
        self.lock_state().initial_show_count
    }

    pub fn number_of_movies(&self) -> usize {
        if let Some(cache) = self.cached_list_of_movies() {
            return cache.len();
        }
        self.reset_cached_list_of_movies();
        self.lock_state().initial_movie_count
    }

    pub fn list_of_shows(&self) -> Option<Vec<VlcMediaLibraryShow>> {
        let cache = self.cached_list_of_shows();
        if cache.is_none() {
            self.reset_cached_list_of_shows();
            return self.cached_list_of_shows();
        }
        cache
    }

    pub fn list_of_movies(&self) -> Option<Vec<VlcMediaLibraryMovie>> {
        let cache = self.cached_list_of_movies();
        if cache.is_none() {
            self.reset_cached_list_of_movies();
            return self.cached_list_of_movies();
        }
        cache
    }

    // ========================================================================
    // Playlists, Monitored Folders, Parent Queries
    // ========================================================================

    pub fn number_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> usize {
        let Some(backend) = &self.backend else {
            return 0;
        };
        let params = self.query_params();
        backend.count_playlists(&params, playlist_type)
    }

    pub fn list_of_playlists_of_type(
        &self,
        playlist_type: VlcMlPlaylistType,
    ) -> Option<Vec<VlcMediaLibraryPlaylist>> {
        let backend = self.backend.as_ref()?;
        let params = self.query_params();
        backend.list_playlists(&params, playlist_type)
    }

    pub fn reset_cached_list_of_monitored_folders(&self) {
        let Some(backend) = &self.backend else {
            return;
        };
        let (token, generation) = {
            let mut st = self.lock_state();
            Self::begin_cache_update_locked(&mut st, CacheSlot::ListOfMonitoredFolders)
        };

        let Some(entry_points) = backend.list_entry_points() else {
            let mut st = self.lock_state();
            Self::cancel_cache_update_locked(&mut st, token, CacheSlot::ListOfMonitoredFolders);
            return;
        };

        let mut st = self.lock_state();
        if Self::can_commit_cache_write_locked(
            &mut st,
            generation,
            token,
            CacheSlot::ListOfMonitoredFolders,
        ) {
            st.folder_observers.clear();
            let observers = entry_points
                .iter()
                .filter(|ep| !ep.mrl.is_empty())
                .map(|ep| VlcMediaLibraryFolderObserver {
                    url: ep.mrl.clone(),
                })
                .collect();
            st.cached_list_of_monitored_folders = Some(entry_points);
            st.folder_observers = observers;
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED,
                VlcLibraryNotificationObject::Model,
            );
        }
    }

    pub fn list_of_monitored_folders(&self) -> Option<Vec<VlcMediaLibraryEntryPoint>> {
        let cache = self.cached_list_of_monitored_folders();
        if cache.is_none() {
            self.reset_cached_list_of_monitored_folders();
            return self.cached_list_of_monitored_folders();
        }
        cache
    }

    pub fn list_albums_of_parent_type(
        &self,
        parent_type: VlcMlParentType,
        id: i64,
    ) -> Option<Vec<VlcMediaLibraryAlbum>> {
        let backend = self.backend.as_ref()?;
        let params = self.query_params();
        backend.list_albums_of(&params, parent_type, id)
    }

    pub fn list_of_library_items_of_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Option<Vec<VlcLibraryItem>> {
        match parent_type {
            VlcMediaLibraryParentGroupType::FavoriteAudios => Some(
                self.list_of_favorite_audio_media()
                    .into_iter()
                    .map(VlcLibraryItem::MediaItem)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::AllFavorites => {
                let items = self
                    .backend
                    .as_ref()
                    .and_then(|b| b.list_favorite_media(&self.query_params()))
                    .unwrap_or_default();
                Some(items.into_iter().map(VlcLibraryItem::MediaItem).collect())
            }
            VlcMediaLibraryParentGroupType::Artist => self
                .list_of_artists()
                .map(|v| v.into_iter().map(VlcLibraryItem::Artist).collect()),
            VlcMediaLibraryParentGroupType::Album => self
                .list_of_albums()
                .map(|v| v.into_iter().map(VlcLibraryItem::Album).collect()),
            VlcMediaLibraryParentGroupType::Genre => self
                .list_of_genres()
                .map(|v| v.into_iter().map(VlcLibraryItem::Genre).collect()),
            VlcMediaLibraryParentGroupType::AudioLibrary => self
                .list_of_audio_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::VideoLibrary => self
                .list_of_video_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::RecentAudios => self
                .list_of_recent_audio_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::RecentVideos => self
                .list_of_recent_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos => self
                .list_of_recently_added_video_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::RecentlyAddedAudios => self
                .list_of_recently_added_audio_media()
                .map(|v| v.into_iter().map(VlcLibraryItem::MediaItem).collect()),
            VlcMediaLibraryParentGroupType::MostPlayedAudios => Some(
                self.list_of_most_played_audio_media()
                    .into_iter()
                    .map(VlcLibraryItem::MediaItem)
                    .collect(),
            ),
            _ => None,
        }
    }

    pub fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(library_items) = self.list_of_library_items_of_parent_type(parent_type) else {
            return Vec::new();
        };
        let mut media_items = Vec::new();
        for item in library_items {
            match item {
                VlcLibraryItem::MediaItem(m) => media_items.push(m),
                VlcLibraryItem::Artist(a) => {
                    if let Some(backend) = &self.backend {
                        for id in a.media_items {
                            if let Some(m) = backend.get_media_item(id) {
                                media_items.push(m);
                            }
                        }
                    }
                }
                VlcLibraryItem::Album(a) => {
                    if let Some(backend) = &self.backend {
                        for id in a.media_items {
                            if let Some(m) = backend.get_media_item(id) {
                                media_items.push(m);
                            }
                        }
                    }
                }
                VlcLibraryItem::Genre(g) => {
                    if let Some(backend) = &self.backend {
                        for id in g.media_items {
                            if let Some(m) = backend.get_media_item(id) {
                                media_items.push(m);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        media_items
    }

    // ========================================================================
    // Cache Reload Heuristic (`shouldReloadCacheForUpdatedItem`)
    // ========================================================================

    pub fn should_reload_cache_for_updated_item(
        &self,
        item: &VlcLibraryItem,
        previous_item: Option<&VlcLibraryItem>,
    ) -> bool {
        let st = self.lock_state();
        Self::should_reload_cache_for_updated_item_with_state(&st, item, previous_item)
    }

    fn should_reload_cache_for_updated_item_with_state(
        st: &LibraryModelState,
        item: &VlcLibraryItem,
        previous_item: Option<&VlcLibraryItem>,
    ) -> bool {
        let Some(prev) = previous_item else {
            return true;
        };
        if !item.same_variant_as(prev) || item.library_id() != prev.library_id() {
            return true;
        }

        match (item, prev) {
            (VlcLibraryItem::Genre(g), VlcLibraryItem::Genre(prev_g)) => g.name != prev_g.name,
            (VlcLibraryItem::Artist(a), VlcLibraryItem::Artist(prev_a)) => {
                if a.name != prev_a.name
                    || (a.number_of_present_tracks > 0) != (prev_a.number_of_present_tracks > 0)
                    || (a.number_of_tracks > 0) != (prev_a.number_of_tracks > 0)
                {
                    return true;
                }
                match st.sort_criteria {
                    VlcMlSortingCriteria::Default | VlcMlSortingCriteria::Alpha => false,
                    VlcMlSortingCriteria::TrackNumber => {
                        a.number_of_tracks != prev_a.number_of_tracks
                    }
                    _ => true,
                }
            }
            (VlcLibraryItem::Album(al), VlcLibraryItem::Album(prev_al)) => {
                let artist_match_changed =
                    !st.filter_string.is_empty() && al.artist_name != prev_al.artist_name;
                if al.title != prev_al.title
                    || (al.number_of_present_tracks > 0) != (prev_al.number_of_present_tracks > 0)
                    || artist_match_changed
                {
                    return true;
                }
                match st.sort_criteria {
                    VlcMlSortingCriteria::Default
                    | VlcMlSortingCriteria::Alpha
                    | VlcMlSortingCriteria::Artist => al.artist_name != prev_al.artist_name,
                    VlcMlSortingCriteria::Duration => al.duration_ms != prev_al.duration_ms,
                    VlcMlSortingCriteria::ReleaseDate => al.year != prev_al.year,
                    VlcMlSortingCriteria::TrackNumber => {
                        al.number_of_tracks != prev_al.number_of_tracks
                    }
                    _ => true,
                }
            }
            _ => {
                let custom_sort = st.sort_criteria != VlcMlSortingCriteria::Default
                    && st.sort_criteria != VlcMlSortingCriteria::Alpha;
                !st.filter_string.is_empty()
                    || custom_sort
                    || prev.display_string() != item.display_string()
            }
        }
    }

    // ========================================================================
    // Event Handling & Cache Mutation
    // ========================================================================

    /// Mirrors `libraryCallback` event routing.
    pub fn handle_event(&self, event: VlcMlEvent) {
        match event {
            VlcMlEvent::MediaAdded(media) => self.handle_media_item_added_event(&media),
            VlcMlEvent::MediaUpdated { entity_id } => {
                self.handle_media_item_update_event(entity_id);
            }
            VlcMlEvent::MediaDeleted { entity_id } => {
                self.handle_media_item_deletion_event(entity_id);
            }
            VlcMlEvent::MediaThumbnailGenerated { success, media } => {
                if success {
                    if let Some(media_item) = media {
                        self.media_item_thumbnail_generated(media_item);
                    }
                }
            }
            VlcMlEvent::ArtistAdded => self.reset_cached_list_of_artists(),
            VlcMlEvent::ArtistUpdated { entity_id } => self.handle_artist_update_event(entity_id),
            VlcMlEvent::ArtistDeleted { entity_id } => {
                self.handle_artist_deletion_event(entity_id);
            }
            VlcMlEvent::AlbumAdded => self.reset_cached_list_of_albums(),
            VlcMlEvent::AlbumUpdated { entity_id } => self.handle_album_update_event(entity_id),
            VlcMlEvent::AlbumDeleted { entity_id } => self.handle_album_deletion_event(entity_id),
            VlcMlEvent::GenreAdded => self.reset_cached_list_of_genres(),
            VlcMlEvent::GenreUpdated { entity_id } => self.handle_genre_update_event(entity_id),
            VlcMlEvent::GenreDeleted { entity_id } => self.handle_genre_deletion_event(entity_id),
            VlcMlEvent::PlaylistAdded(playlist) => self.handle_playlist_added_event(playlist),
            VlcMlEvent::PlaylistUpdated { entity_id } => {
                self.handle_playlist_update_event(entity_id);
            }
            VlcMlEvent::PlaylistDeleted { entity_id } => {
                self.handle_playlist_deletion_event(entity_id);
            }
            VlcMlEvent::FolderAdded | VlcMlEvent::FolderUpdated | VlcMlEvent::FolderDeleted => {
                self.reset_cached_list_of_monitored_folders();
            }
            VlcMlEvent::HistoryChanged(_) => {
                self.reset_cached_list_of_recent_media();
                self.reset_cached_list_of_recent_audio_media();
                self.refresh_cached_history_media_if_needed(None);
            }
            VlcMlEvent::FavoritesChanged => {
                let mut st = self.lock_state();
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET,
                    VlcLibraryNotificationObject::Model,
                );
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET,
                    VlcLibraryNotificationObject::Model,
                );
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET,
                    VlcLibraryNotificationObject::Model,
                );
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET,
                    VlcLibraryNotificationObject::Model,
                );
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET,
                    VlcLibraryNotificationObject::Model,
                );
            }
            VlcMlEvent::DiscoveryStarted => {
                let mut st = self.lock_state();
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_DISCOVERY_STARTED,
                    VlcLibraryNotificationObject::None,
                );
            }
            VlcMlEvent::DiscoveryProgress { entry_point } => {
                let mut st = self.lock_state();
                let mut info = HashMap::new();
                if let Some(ep) = entry_point {
                    info.insert("entryPoint".to_string(), VlcValue::String(ep));
                }
                st.notifications.push(VlcLibraryNotification::with_user_info(
                    VLC_LIBRARY_MODEL_DISCOVERY_PROGRESS,
                    VlcLibraryNotificationObject::None,
                    info,
                ));
            }
            VlcMlEvent::DiscoveryCompleted => {
                let mut st = self.lock_state();
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_DISCOVERY_COMPLETED,
                    VlcLibraryNotificationObject::None,
                );
            }
            VlcMlEvent::DiscoveryFailed => {
                let mut st = self.lock_state();
                Self::notify_locked(
                    &mut st,
                    VLC_LIBRARY_MODEL_DISCOVERY_FAILED,
                    VlcLibraryNotificationObject::None,
                );
            }
        }
    }

    pub fn media_item_thumbnail_generated(&self, media_item: VlcMediaLibraryMediaItem) {
        let mut st = self.lock_state();
        Self::notify_locked(
            &mut st,
            VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED,
            VlcLibraryNotificationObject::MediaItem(media_item),
        );
    }

    fn handle_media_item_added_event(&self, media: &VlcMediaLibraryMediaItem) {
        if media.last_played_date > 0 {
            self.refresh_cached_history_media_if_needed(None);
        }
        if media.media_type == VlcMlMediaType::Audio || media.media_type == VlcMlMediaType::Unknown {
            self.reset_cached_list_of_audio_media();
            self.reset_cached_list_of_recently_added_audio_media();
        }
        if media.media_type == VlcMlMediaType::Video || media.media_type == VlcMlMediaType::Unknown {
            self.reset_cached_list_of_video_media();
            self.reset_cached_list_of_recently_added_video_media();
            if media.media_subtype == VlcMlMediaSubtype::ShowEpisode {
                self.reset_cached_list_of_shows();
            } else if media.media_subtype == VlcMlMediaSubtype::Movie {
                self.reset_cached_list_of_movies();
            }
        }
    }

    fn handle_media_item_update_event(&self, item_id: i64) {
        let Some(backend) = &self.backend else {
            return;
        };
        let Some(media_item) = backend.get_media_item(item_id) else {
            self.refresh_cached_history_media_if_needed(Some(item_id));
            return;
        };

        if media_item.last_played_date > 0 {
            self.refresh_cached_history_media_if_needed(None);
        }

        {
            let mut st = self.lock_state();
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED,
                VlcLibraryNotificationObject::MediaItem(media_item.clone()),
            );
        }

        if media_item.media_subtype == VlcMlMediaSubtype::Movie {
            self.reset_cached_list_of_movies();
        }

        self.refresh_cached_show_for_episode_id(item_id);

        let (slots, audio_branch) = {
            let st = self.lock_state();
            let in_video_or_recent = st
                .cached_video_media
                .as_ref()
                .is_some_and(|v| v.iter().any(|m| m.library_id == item_id))
                || st
                    .cached_recent_media
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|m| m.library_id == item_id));
            if in_video_or_recent {
                (
                    vec![
                        CacheSlot::VideoMedia,
                        CacheSlot::RecentMedia,
                        CacheSlot::RecentlyAddedVideoMedia,
                        CacheSlot::RecentlyAddedAudioMedia,
                    ],
                    Some(false),
                )
            } else {
                let in_audio_or_recent = st
                    .cached_audio_media
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|m| m.library_id == item_id))
                    || st
                        .cached_recent_audio_media
                        .as_ref()
                        .is_some_and(|v| v.iter().any(|m| m.library_id == item_id));
                if in_audio_or_recent {
                    (
                        vec![
                            CacheSlot::AudioMedia,
                            CacheSlot::RecentAudioMedia,
                            CacheSlot::RecentlyAddedVideoMedia,
                            CacheSlot::RecentlyAddedAudioMedia,
                        ],
                        Some(true),
                    )
                } else {
                    (
                        vec![
                            CacheSlot::AudioMedia,
                            CacheSlot::RecentAudioMedia,
                            CacheSlot::VideoMedia,
                            CacheSlot::RecentMedia,
                            CacheSlot::RecentlyAddedVideoMedia,
                            CacheSlot::RecentlyAddedAudioMedia,
                        ],
                        None,
                    )
                }
            }
        };

        self.perform_cache_mutation_for_slots(&slots, |st| {
            let mut extra_resets = Vec::new();
            if st.cached_recently_added_video_media.is_some() {
                extra_resets.push(CacheSlot::RecentlyAddedVideoMedia);
            }
            if st.cached_recently_added_audio_media.is_some() {
                extra_resets.push(CacheSlot::RecentlyAddedAudioMedia);
            }

            let is_audio = media_item.media_type == VlcMlMediaType::Audio;
            let main_idx = match audio_branch {
                Some(false) => st
                    .cached_video_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                Some(true) => st
                    .cached_audio_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                None => None,
            };
            let recent_idx = match audio_branch {
                Some(false) => st
                    .cached_recent_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                Some(true) => st
                    .cached_recent_audio_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                None => None,
            };

            let prev_item = main_idx.and_then(|idx| match audio_branch {
                Some(false) => st
                    .cached_video_media
                    .as_ref()
                    .map(|v| VlcLibraryItem::MediaItem(v[idx].clone())),
                Some(true) => st
                    .cached_audio_media
                    .as_ref()
                    .map(|v| VlcLibraryItem::MediaItem(v[idx].clone())),
                None => None,
            });

            let main_cache_present = if is_audio {
                st.cached_audio_media.is_some()
            } else {
                st.cached_video_media.is_some()
            };
            let recent_cache_present = if is_audio {
                st.cached_recent_audio_media.is_some()
            } else {
                st.cached_recent_media.is_some()
            };

            let reload_main = main_cache_present
                && ((if is_audio {
                    st.audio_cache_needs_reload
                } else {
                    st.video_cache_needs_reload
                }) || Self::should_reload_cache_for_updated_item_with_state(
                    st,
                    &VlcLibraryItem::MediaItem(media_item.clone()),
                    prev_item.as_ref(),
                ));
            let reload_recent = recent_cache_present && !st.filter_string.is_empty();

            if reload_main {
                if is_audio {
                    st.audio_cache_needs_reload = true;
                    extra_resets.push(CacheSlot::AudioMedia);
                } else {
                    st.video_cache_needs_reload = true;
                    extra_resets.push(CacheSlot::VideoMedia);
                }
            }
            if reload_recent {
                if is_audio {
                    extra_resets.push(CacheSlot::RecentAudioMedia);
                } else {
                    extra_resets.push(CacheSlot::RecentMedia);
                }
            }

            if main_idx.is_none() && recent_idx.is_none() {
                return extra_resets;
            }

            if let Some(idx) = main_idx {
                if !reload_main {
                    let old_display = match audio_branch {
                        Some(false) => st
                            .cached_video_media
                            .as_ref()
                            .map(|v| v[idx].display_string.clone()),
                        Some(true) => st
                            .cached_audio_media
                            .as_ref()
                            .map(|v| v[idx].display_string.clone()),
                        None => None,
                    };
                    Self::replace_media_title_locked(
                        st,
                        old_display.as_deref(),
                        Some(&media_item.display_string),
                    );
                    match audio_branch {
                        Some(false) => {
                            if let Some(v) = st.cached_video_media.as_mut() {
                                v[idx] = media_item.clone();
                            }
                        }
                        Some(true) => {
                            if let Some(v) = st.cached_audio_media.as_mut() {
                                v[idx] = media_item.clone();
                            }
                        }
                        None => {}
                    }
                }
            }

            if let Some(idx) = recent_idx {
                if !reload_recent {
                    match audio_branch {
                        Some(false) => {
                            if let Some(v) = st.cached_recent_media.as_mut() {
                                v[idx] = media_item.clone();
                            }
                        }
                        Some(true) => {
                            if let Some(v) = st.cached_recent_audio_media.as_mut() {
                                v[idx] = media_item.clone();
                            }
                        }
                        None => {}
                    }
                    match media_item.media_type {
                        VlcMlMediaType::Video => Self::notify_locked(
                            st,
                            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
                            VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                        ),
                        VlcMlMediaType::Audio => Self::notify_locked(
                            st,
                            VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED,
                            VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                        ),
                        VlcMlMediaType::Unknown => {}
                    }
                }
            }

            if !reload_main {
                match media_item.media_type {
                    VlcMlMediaType::Video => Self::notify_locked(
                        st,
                        VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
                        VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                    ),
                    VlcMlMediaType::Audio => Self::notify_locked(
                        st,
                        VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
                        VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                    ),
                    VlcMlMediaType::Unknown => {}
                }
            }

            extra_resets
        });
    }

    fn handle_media_item_deletion_event(&self, item_id: i64) {
        self.refresh_cached_history_media_if_needed(Some(item_id));
        {
            let mut st = self.lock_state();
            Self::notify_locked(
                &mut st,
                VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED,
                VlcLibraryNotificationObject::LibraryId(item_id),
            );
        }

        self.perform_cache_mutation_for_slots(&[CacheSlot::ListOfMovies], |st| {
            let contains = st
                .cached_list_of_movies
                .as_ref()
                .is_some_and(|movies| movies.iter().any(|m| m.library_id == item_id));
            if contains {
                vec![CacheSlot::ListOfMovies]
            } else {
                Vec::new()
            }
        });

        self.refresh_cached_show_for_episode_id(item_id);

        let (slots, audio_branch) = {
            let st = self.lock_state();
            let in_video_or_recent = st
                .cached_video_media
                .as_ref()
                .is_some_and(|v| v.iter().any(|m| m.library_id == item_id))
                || st
                    .cached_recent_media
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|m| m.library_id == item_id));
            if in_video_or_recent {
                (
                    vec![
                        CacheSlot::VideoMedia,
                        CacheSlot::RecentMedia,
                        CacheSlot::RecentlyAddedVideoMedia,
                        CacheSlot::RecentlyAddedAudioMedia,
                    ],
                    Some(false),
                )
            } else {
                let in_audio_or_recent = st
                    .cached_audio_media
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|m| m.library_id == item_id))
                    || st
                        .cached_recent_audio_media
                        .as_ref()
                        .is_some_and(|v| v.iter().any(|m| m.library_id == item_id));
                if in_audio_or_recent {
                    (
                        vec![
                            CacheSlot::AudioMedia,
                            CacheSlot::RecentAudioMedia,
                            CacheSlot::RecentlyAddedVideoMedia,
                            CacheSlot::RecentlyAddedAudioMedia,
                        ],
                        Some(true),
                    )
                } else {
                    (
                        vec![
                            CacheSlot::AudioMedia,
                            CacheSlot::RecentAudioMedia,
                            CacheSlot::VideoMedia,
                            CacheSlot::RecentMedia,
                            CacheSlot::RecentlyAddedVideoMedia,
                            CacheSlot::RecentlyAddedAudioMedia,
                        ],
                        None,
                    )
                }
            }
        };

        self.perform_cache_mutation_for_slots(&slots, |st| {
            let mut extra_resets = Vec::new();
            st.show_ids_by_episode_id.remove(&item_id);

            if let Some(rav) = st.cached_recently_added_video_media.as_mut() {
                if let Some(pos) = rav.iter().position(|m| m.library_id == item_id) {
                    rav.remove(pos);
                    extra_resets.push(CacheSlot::RecentlyAddedVideoMedia);
                }
            }
            if let Some(raa) = st.cached_recently_added_audio_media.as_mut() {
                if let Some(pos) = raa.iter().position(|m| m.library_id == item_id) {
                    raa.remove(pos);
                    extra_resets.push(CacheSlot::RecentlyAddedAudioMedia);
                }
            }

            if st.audio_cache_needs_reload && st.cached_audio_media.is_some() {
                extra_resets.push(CacheSlot::AudioMedia);
            }
            if st.video_cache_needs_reload && st.cached_video_media.is_some() {
                extra_resets.push(CacheSlot::VideoMedia);
            }

            let main_idx = match audio_branch {
                Some(false) => st
                    .cached_video_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                Some(true) => st
                    .cached_audio_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                None => None,
            };
            let recent_idx = match audio_branch {
                Some(false) => st
                    .cached_recent_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                Some(true) => st
                    .cached_recent_audio_media
                    .as_ref()
                    .and_then(|v| v.iter().position(|m| m.library_id == item_id)),
                None => None,
            };

            if main_idx.is_none() && recent_idx.is_none() {
                return extra_resets;
            }

            let removed_from_main = main_idx.and_then(|idx| match audio_branch {
                Some(false) => st.cached_video_media.as_mut().map(|v| v.remove(idx)),
                Some(true) => st.cached_audio_media.as_mut().map(|v| v.remove(idx)),
                None => None,
            });
            let removed_from_recent = recent_idx.and_then(|idx| match audio_branch {
                Some(false) => st.cached_recent_media.as_mut().map(|v| v.remove(idx)),
                Some(true) => st.cached_recent_audio_media.as_mut().map(|v| v.remove(idx)),
                None => None,
            });

            let media_item = removed_from_main
                .as_ref()
                .or(removed_from_recent.as_ref())
                .cloned();
            if let Some(media_item) = media_item {
                if main_idx.is_some() {
                    Self::replace_media_title_locked(st, Some(&media_item.display_string), None);
                }
                if recent_idx.is_some() {
                    match media_item.media_type {
                        VlcMlMediaType::Video => Self::notify_locked(
                            st,
                            VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
                            VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                        ),
                        VlcMlMediaType::Audio => Self::notify_locked(
                            st,
                            VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
                            VlcLibraryNotificationObject::MediaItem(media_item.clone()),
                        ),
                        VlcMlMediaType::Unknown => {}
                    }
                }
                match media_item.media_type {
                    VlcMlMediaType::Video => Self::notify_locked(
                        st,
                        VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
                        VlcLibraryNotificationObject::MediaItem(media_item),
                    ),
                    VlcMlMediaType::Audio => Self::notify_locked(
                        st,
                        VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
                        VlcLibraryNotificationObject::MediaItem(media_item),
                    ),
                    VlcMlMediaType::Unknown => {}
                }
            }

            extra_resets
        });
    }

    // ========================================================================
    // Audio Group (Album / Artist / Genre) Update & Deletion Helpers
    // ========================================================================

    fn update_audio_group_item(
        &self,
        kind: AudioGroupKind,
        item: VlcLibraryItem,
        notification_name: &'static str,
    ) {
        let item_id = item.library_id();
        let slot = match kind {
            AudioGroupKind::Album => CacheSlot::Albums,
            AudioGroupKind::Artist => CacheSlot::Artists,
            AudioGroupKind::Genre => CacheSlot::Genres,
        };

        self.perform_cache_mutation_for_slots(&[slot], |st| {
            let (reload_pending, prev_item, idx) = match kind {
                AudioGroupKind::Album => {
                    let Some(cache) = st.cached_albums.as_ref() else {
                        return Vec::new();
                    };
                    let idx = cache.iter().position(|a| a.library_id == item_id);
                    let prev = idx.map(|i| VlcLibraryItem::Album(cache[i].clone()));
                    (st.album_cache_needs_reload, prev, idx)
                }
                AudioGroupKind::Artist => {
                    let Some(cache) = st.cached_artists.as_ref() else {
                        return Vec::new();
                    };
                    let idx = cache.iter().position(|a| a.library_id == item_id);
                    let prev = idx.map(|i| VlcLibraryItem::Artist(cache[i].clone()));
                    (st.artist_cache_needs_reload, prev, idx)
                }
                AudioGroupKind::Genre => {
                    let Some(cache) = st.cached_genres.as_ref() else {
                        return Vec::new();
                    };
                    let idx = cache.iter().position(|g| g.library_id == item_id);
                    let prev = idx.map(|i| VlcLibraryItem::Genre(cache[i].clone()));
                    (st.genre_cache_needs_reload, prev, idx)
                }
            };

            if reload_pending
                || Self::should_reload_cache_for_updated_item_with_state(
                    st,
                    &item,
                    prev_item.as_ref(),
                )
            {
                match kind {
                    AudioGroupKind::Album => st.album_cache_needs_reload = true,
                    AudioGroupKind::Artist => st.artist_cache_needs_reload = true,
                    AudioGroupKind::Genre => st.genre_cache_needs_reload = true,
                }
                return vec![slot];
            }

            if let Some(i) = idx {
                match (&item, kind) {
                    (VlcLibraryItem::Album(al), AudioGroupKind::Album) => {
                        if let Some(cache) = st.cached_albums.as_mut() {
                            cache[i] = al.clone();
                        }
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Album(al.clone()),
                        );
                    }
                    (VlcLibraryItem::Artist(ar), AudioGroupKind::Artist) => {
                        if let Some(cache) = st.cached_artists.as_mut() {
                            cache[i] = ar.clone();
                        }
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Artist(ar.clone()),
                        );
                    }
                    (VlcLibraryItem::Genre(gn), AudioGroupKind::Genre) => {
                        if let Some(cache) = st.cached_genres.as_mut() {
                            cache[i] = gn.clone();
                        }
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Genre(gn.clone()),
                        );
                    }
                    _ => {}
                }
            }
            Vec::new()
        });
    }

    fn delete_audio_group_item(
        &self,
        kind: AudioGroupKind,
        item_id: i64,
        notification_name: &'static str,
    ) {
        let slot = match kind {
            AudioGroupKind::Album => CacheSlot::Albums,
            AudioGroupKind::Artist => CacheSlot::Artists,
            AudioGroupKind::Genre => CacheSlot::Genres,
        };

        self.perform_cache_mutation_for_slots(&[slot], |st| match kind {
            AudioGroupKind::Album => {
                if st.cached_albums.is_none() {
                    return Vec::new();
                }
                if st.album_cache_needs_reload {
                    return vec![slot];
                }
                if let Some(cache) = st.cached_albums.as_mut() {
                    if let Some(idx) = cache.iter().position(|a| a.library_id == item_id) {
                        let removed = cache.remove(idx);
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Album(removed),
                        );
                    }
                }
                Vec::new()
            }
            AudioGroupKind::Artist => {
                if st.cached_artists.is_none() {
                    return Vec::new();
                }
                if st.artist_cache_needs_reload {
                    return vec![slot];
                }
                if let Some(cache) = st.cached_artists.as_mut() {
                    if let Some(idx) = cache.iter().position(|a| a.library_id == item_id) {
                        let removed = cache.remove(idx);
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Artist(removed),
                        );
                    }
                }
                Vec::new()
            }
            AudioGroupKind::Genre => {
                if st.cached_genres.is_none() {
                    return Vec::new();
                }
                if st.genre_cache_needs_reload {
                    return vec![slot];
                }
                if let Some(cache) = st.cached_genres.as_mut() {
                    if let Some(idx) = cache.iter().position(|g| g.library_id == item_id) {
                        let removed = cache.remove(idx);
                        Self::notify_locked(
                            st,
                            notification_name,
                            VlcLibraryNotificationObject::Genre(removed),
                        );
                    }
                }
                Vec::new()
            }
        });
    }

    fn handle_album_update_event(&self, item_id: i64) {
        let Some(album) = self.backend.as_ref().and_then(|b| b.get_album(item_id)) else {
            return;
        };
        self.update_audio_group_item(
            AudioGroupKind::Album,
            VlcLibraryItem::Album(album),
            VLC_LIBRARY_MODEL_ALBUM_UPDATED,
        );
    }

    fn handle_album_deletion_event(&self, item_id: i64) {
        self.delete_audio_group_item(
            AudioGroupKind::Album,
            item_id,
            VLC_LIBRARY_MODEL_ALBUM_DELETED,
        );
    }

    fn handle_artist_update_event(&self, item_id: i64) {
        let Some(artist) = self.backend.as_ref().and_then(|b| b.get_artist(item_id)) else {
            return;
        };
        self.update_audio_group_item(
            AudioGroupKind::Artist,
            VlcLibraryItem::Artist(artist),
            VLC_LIBRARY_MODEL_ARTIST_UPDATED,
        );
    }

    fn handle_artist_deletion_event(&self, item_id: i64) {
        self.delete_audio_group_item(
            AudioGroupKind::Artist,
            item_id,
            VLC_LIBRARY_MODEL_ARTIST_DELETED,
        );
    }

    fn handle_genre_update_event(&self, item_id: i64) {
        let Some(genre) = self.backend.as_ref().and_then(|b| b.get_genre(item_id)) else {
            return;
        };
        self.update_audio_group_item(
            AudioGroupKind::Genre,
            VlcLibraryItem::Genre(genre),
            VLC_LIBRARY_MODEL_GENRE_UPDATED,
        );
    }

    fn handle_genre_deletion_event(&self, item_id: i64) {
        self.delete_audio_group_item(
            AudioGroupKind::Genre,
            item_id,
            VLC_LIBRARY_MODEL_GENRE_DELETED,
        );
    }

    fn handle_playlist_added_event(&self, playlist: Option<VlcMediaLibraryPlaylist>) {
        let Some(playlist) = playlist else {
            return;
        };
        let mut st = self.lock_state();
        Self::notify_locked(
            &mut st,
            VLC_LIBRARY_MODEL_PLAYLIST_ADDED,
            VlcLibraryNotificationObject::Playlist(playlist),
        );
    }

    fn handle_playlist_update_event(&self, item_id: i64) {
        let Some(playlist) = self.backend.as_ref().and_then(|b| b.get_playlist(item_id)) else {
            return;
        };
        let mut st = self.lock_state();
        Self::notify_locked(
            &mut st,
            VLC_LIBRARY_MODEL_PLAYLIST_UPDATED,
            VlcLibraryNotificationObject::Playlist(playlist),
        );
    }

    fn handle_playlist_deletion_event(&self, item_id: i64) {
        let mut st = self.lock_state();
        Self::notify_locked(
            &mut st,
            VLC_LIBRARY_MODEL_PLAYLIST_DELETED,
            VlcLibraryNotificationObject::LibraryId(item_id),
        );
    }

    // ========================================================================
    // Favorites Support
    // ========================================================================

    pub fn list_of_favorite_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        backend
            .list_favorite_audios(&self.query_params())
            .unwrap_or_default()
    }

    pub fn list_of_favorite_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        backend
            .list_favorite_videos(&self.query_params())
            .unwrap_or_default()
    }

    pub fn list_of_favorite_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        backend
            .list_favorite_albums(&self.query_params())
            .unwrap_or_default()
    }

    pub fn list_of_favorite_artists(&self) -> Vec<VlcMediaLibraryArtist> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        backend
            .list_favorite_artists(&self.query_params())
            .unwrap_or_default()
    }

    pub fn list_of_favorite_genres(&self) -> Vec<VlcMediaLibraryGenre> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        backend
            .list_favorite_genres(&self.query_params())
            .unwrap_or_default()
    }

    pub fn number_of_favorite_audio_media(&self) -> usize {
        self.backend
            .as_ref()
            .map_or(0, |b| b.count_favorite_audios(&self.query_params()))
    }

    pub fn number_of_favorite_video_media(&self) -> usize {
        self.backend
            .as_ref()
            .map_or(0, |b| b.count_favorite_videos(&self.query_params()))
    }

    pub fn number_of_favorite_albums(&self) -> usize {
        self.backend
            .as_ref()
            .map_or(0, |b| b.count_favorite_albums(&self.query_params()))
    }

    pub fn number_of_favorite_artists(&self) -> usize {
        self.backend
            .as_ref()
            .map_or(0, |b| b.count_favorite_artists(&self.query_params()))
    }

    pub fn number_of_favorite_genres(&self) -> usize {
        self.backend
            .as_ref()
            .map_or(0, |b| b.count_favorite_genres(&self.query_params()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockBackend {
        audio: Mutex<Vec<VlcMediaLibraryMediaItem>>,
        video: Mutex<Vec<VlcMediaLibraryMediaItem>>,
        albums: Mutex<Vec<VlcMediaLibraryAlbum>>,
        artists: Mutex<Vec<VlcMediaLibraryArtist>>,
        genres: Mutex<Vec<VlcMediaLibraryGenre>>,
        shows: Mutex<Vec<VlcMediaLibraryShow>>,
        episodes: Mutex<HashMap<i64, Vec<VlcMediaLibraryMediaItem>>>,
        movies: Mutex<Vec<VlcMediaLibraryMovie>>,
        folders: Mutex<Vec<VlcMediaLibraryEntryPoint>>,
    }

    impl MockBackend {
        fn filter_match(pattern: &Option<String>, text: &str) -> bool {
            match pattern {
                Some(p) if !p.is_empty() => {
                    text.to_lowercase().contains(&p.to_lowercase())
                }
                _ => true,
            }
        }
    }

    impl VlcMediaLibraryBackend for MockBackend {
        fn count_audio_media(&self, params: &VlcMlQueryParams) -> usize {
            self.audio
                .lock()
                .unwrap()
                .iter()
                .filter(|m| Self::filter_match(&params.pattern, &m.display_string))
                .count()
        }

        fn list_audio_media(
            &self,
            params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            let mut items: Vec<_> = self
                .audio
                .lock()
                .unwrap()
                .iter()
                .filter(|m| Self::filter_match(&params.pattern, &m.display_string))
                .cloned()
                .collect();
            if params.sort == VlcMlSortingCriteria::PlayCount {
                items.sort_by(|a, b| b.play_count.cmp(&a.play_count));
            }
            if params.nb_results > 0 {
                items.truncate(params.nb_results as usize);
            }
            Some(items)
        }

        fn count_video_media(&self, params: &VlcMlQueryParams) -> usize {
            self.video
                .lock()
                .unwrap()
                .iter()
                .filter(|m| Self::filter_match(&params.pattern, &m.display_string))
                .count()
        }

        fn list_video_media(
            &self,
            params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            let mut items: Vec<_> = self
                .video
                .lock()
                .unwrap()
                .iter()
                .filter(|m| Self::filter_match(&params.pattern, &m.display_string))
                .cloned()
                .collect();
            if params.nb_results > 0 {
                items.truncate(params.nb_results as usize);
            }
            Some(items)
        }

        fn count_albums(&self, params: &VlcMlQueryParams) -> usize {
            self.albums
                .lock()
                .unwrap()
                .iter()
                .filter(|a| Self::filter_match(&params.pattern, &a.title))
                .count()
        }

        fn list_albums(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryAlbum>> {
            Some(
                self.albums
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|a| Self::filter_match(&params.pattern, &a.title))
                    .cloned()
                    .collect(),
            )
        }

        fn list_albums_of(
            &self,
            _params: &VlcMlQueryParams,
            _parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> Option<Vec<VlcMediaLibraryAlbum>> {
            Some(
                self.albums
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|a| a.artist_id == parent_id)
                    .cloned()
                    .collect(),
            )
        }

        fn count_artists(&self, params: &VlcMlQueryParams, _include_all: bool) -> usize {
            self.artists
                .lock()
                .unwrap()
                .iter()
                .filter(|a| Self::filter_match(&params.pattern, &a.name))
                .count()
        }

        fn list_artists(
            &self,
            params: &VlcMlQueryParams,
            _include_all: bool,
        ) -> Option<Vec<VlcMediaLibraryArtist>> {
            Some(
                self.artists
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|a| Self::filter_match(&params.pattern, &a.name))
                    .cloned()
                    .collect(),
            )
        }

        fn count_genres(&self, params: &VlcMlQueryParams) -> usize {
            self.genres
                .lock()
                .unwrap()
                .iter()
                .filter(|g| Self::filter_match(&params.pattern, &g.name))
                .count()
        }

        fn list_genres(&self, params: &VlcMlQueryParams) -> Option<Vec<VlcMediaLibraryGenre>> {
            Some(
                self.genres
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|g| Self::filter_match(&params.pattern, &g.name))
                    .cloned()
                    .collect(),
            )
        }

        fn count_shows(&self, _params: &VlcMlQueryParams) -> usize {
            self.shows.lock().unwrap().len()
        }

        fn list_shows(
            &self,
            _params: Option<&VlcMlQueryParams>,
        ) -> Option<Vec<VlcMediaLibraryShow>> {
            Some(self.shows.lock().unwrap().clone())
        }

        fn get_show(&self, library_id: i64) -> Option<VlcMediaLibraryShow> {
            self.shows
                .lock()
                .unwrap()
                .iter()
                .find(|s| s.library_id == library_id)
                .cloned()
        }

        fn list_show_episodes(&self, show_id: i64) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(
                self.episodes
                    .lock()
                    .unwrap()
                    .get(&show_id)
                    .cloned()
                    .unwrap_or_default(),
            )
        }

        fn count_movies(&self, _params: &VlcMlQueryParams) -> usize {
            self.movies.lock().unwrap().len()
        }

        fn list_movies(
            &self,
            _params: Option<&VlcMlQueryParams>,
        ) -> Option<Vec<VlcMediaLibraryMovie>> {
            Some(self.movies.lock().unwrap().clone())
        }

        fn count_history(&self, _params: &VlcMlQueryParams, _history_type: VlcMlHistoryType) -> usize {
            0
        }

        fn list_history(
            &self,
            _params: &VlcMlQueryParams,
            _history_type: VlcMlHistoryType,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(Vec::new())
        }

        fn count_video_history(&self, _params: &VlcMlQueryParams) -> usize {
            0
        }

        fn list_video_history(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(Vec::new())
        }

        fn count_audio_history(&self, _params: &VlcMlQueryParams) -> usize {
            0
        }

        fn list_audio_history(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(Vec::new())
        }

        fn count_playlists(
            &self,
            _params: &VlcMlQueryParams,
            _playlist_type: VlcMlPlaylistType,
        ) -> usize {
            0
        }

        fn list_playlists(
            &self,
            _params: &VlcMlQueryParams,
            _playlist_type: VlcMlPlaylistType,
        ) -> Option<Vec<VlcMediaLibraryPlaylist>> {
            Some(Vec::new())
        }

        fn list_entry_points(&self) -> Option<Vec<VlcMediaLibraryEntryPoint>> {
            Some(self.folders.lock().unwrap().clone())
        }

        fn get_media_item(&self, library_id: i64) -> Option<VlcMediaLibraryMediaItem> {
            self.audio
                .lock()
                .unwrap()
                .iter()
                .chain(self.video.lock().unwrap().iter())
                .find(|m| m.library_id == library_id)
                .cloned()
        }

        fn get_album(&self, library_id: i64) -> Option<VlcMediaLibraryAlbum> {
            self.albums
                .lock()
                .unwrap()
                .iter()
                .find(|a| a.library_id == library_id)
                .cloned()
        }

        fn get_artist(&self, library_id: i64) -> Option<VlcMediaLibraryArtist> {
            self.artists
                .lock()
                .unwrap()
                .iter()
                .find(|a| a.library_id == library_id)
                .cloned()
        }

        fn get_genre(&self, library_id: i64) -> Option<VlcMediaLibraryGenre> {
            self.genres
                .lock()
                .unwrap()
                .iter()
                .find(|g| g.library_id == library_id)
                .cloned()
        }

        fn get_playlist(&self, _library_id: i64) -> Option<VlcMediaLibraryPlaylist> {
            None
        }

        fn list_favorite_media(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(Vec::new())
        }

        fn list_favorite_audios(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(
                self.audio
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|m| m.favorited)
                    .cloned()
                    .collect(),
            )
        }

        fn list_favorite_videos(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryMediaItem>> {
            Some(
                self.video
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|m| m.favorited)
                    .cloned()
                    .collect(),
            )
        }

        fn list_favorite_albums(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryAlbum>> {
            Some(
                self.albums
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|a| a.favorited)
                    .cloned()
                    .collect(),
            )
        }

        fn list_favorite_artists(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryArtist>> {
            Some(
                self.artists
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|a| a.favorited)
                    .cloned()
                    .collect(),
            )
        }

        fn list_favorite_genres(
            &self,
            _params: &VlcMlQueryParams,
        ) -> Option<Vec<VlcMediaLibraryGenre>> {
            Some(
                self.genres
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|g| g.favorited)
                    .cloned()
                    .collect(),
            )
        }

        fn count_favorite_audios(&self, params: &VlcMlQueryParams) -> usize {
            self.list_favorite_audios(params).map_or(0, |v| v.len())
        }

        fn count_favorite_videos(&self, params: &VlcMlQueryParams) -> usize {
            self.list_favorite_videos(params).map_or(0, |v| v.len())
        }

        fn count_favorite_albums(&self, params: &VlcMlQueryParams) -> usize {
            self.list_favorite_albums(params).map_or(0, |v| v.len())
        }

        fn count_favorite_artists(&self, params: &VlcMlQueryParams) -> usize {
            self.list_favorite_artists(params).map_or(0, |v| v.len())
        }

        fn count_favorite_genres(&self, params: &VlcMlQueryParams) -> usize {
            self.list_favorite_genres(params).map_or(0, |v| v.len())
        }
    }

    fn make_media(id: i64, media_type: VlcMlMediaType, title: &str, play_count: u32) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem {
            library_id: id,
            media_type,
            media_subtype: VlcMlMediaSubtype::Unknown,
            title: title.to_string(),
            display_string: title.to_string(),
            duration_ms: 120_000,
            year: 2024,
            play_count,
            last_played_date: 0,
            progress: 0.0,
            favorited: false,
            small_artwork_mrl: String::new(),
        }
    }

    #[test]
    fn test_notification_index_and_title_counts() {
        let mut user_info = HashMap::new();
        user_info.insert("index".to_string(), VlcValue::Int(7));
        let notif = VlcLibraryNotification::with_user_info(
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
            VlcLibraryNotificationObject::None,
            user_info,
        );
        assert_eq!(VlcLibraryModel::model_index_from_notification(&notif), Ok(7));

        let empty_notif = VlcLibraryNotification::new(
            VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
            VlcLibraryNotificationObject::None,
        );
        assert!(matches!(
            VlcLibraryModel::model_index_from_notification(&empty_notif),
            Err(VlcError::NotFound(_))
        ));

        let backend = Arc::new(MockBackend::default());
        {
            let mut audio = backend.audio.lock().unwrap();
            audio.push(make_media(1, VlcMlMediaType::Audio, "Zebra", 3));
            audio.push(make_media(2, VlcMlMediaType::Audio, "alpha", 1));
            audio.push(make_media(3, VlcMlMediaType::Audio, "alpha", 0));
        }
        let model = VlcLibraryModel::with_library(backend.clone());
        let titles = model.list_of_media_titles().expect("titles cached");
        assert_eq!(titles, vec!["alpha".to_string(), "Zebra".to_string()]);

        // Updating one duplicate "alpha" to "Beta" must keep "alpha" (count 1) and insert "Beta".
        backend.audio.lock().unwrap()[1].display_string = "Beta".to_string();
        model.handle_event(VlcMlEvent::MediaUpdated { entity_id: 2 });
        let updated_titles = model.cached_media_titles().expect("titles still cached");
        assert_eq!(
            updated_titles,
            vec!["alpha".to_string(), "Beta".to_string(), "Zebra".to_string()]
        );
    }

    #[test]
    fn test_sort_filter_cache_drop_and_most_played() {
        let backend = Arc::new(MockBackend::default());
        {
            let mut audio = backend.audio.lock().unwrap();
            audio.push(make_media(1, VlcMlMediaType::Audio, "Track A", 0));
            audio.push(make_media(2, VlcMlMediaType::Audio, "Track B", 5));
            audio.push(make_media(3, VlcMlMediaType::Audio, "Track C", 2));
        }
        backend.folders.lock().unwrap().push(VlcMediaLibraryEntryPoint {
            folder_id: 10,
            name: "Music".into(),
            mrl: "file:///music".into(),
            present: true,
            banned: false,
        });

        let model = VlcLibraryModel::with_library(backend);
        assert_eq!(model.number_of_audio_media(), 3);
        assert_eq!(model.folder_observers().len(), 1);
        assert_eq!(model.cache_generation(), 0);

        let most_played = model.list_of_most_played_audio_media();
        assert_eq!(most_played.len(), 2);
        assert_eq!(most_played[0].library_id, 2);
        assert_eq!(most_played[1].library_id, 3);

        // No-op sort and filter changes do not bump cache_generation.
        model.sort_by_criteria(VlcMlSortingCriteria::Default, false);
        model.set_filter_string("");
        assert_eq!(model.cache_generation(), 0);

        // Real filter change drops caches and emits AllCachesDropped.
        let _ = model.drain_notifications();
        model.set_filter_string("Track B");
        assert_eq!(model.cache_generation(), 1);
        assert!(model.cached_audio_media().is_none());
        let notes = model.drain_notifications();
        assert!(notes
            .iter()
            .any(|n| n.name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED));
        assert_eq!(model.number_of_audio_media(), 1);
    }

    #[test]
    fn test_show_episode_refresh_and_deletion() {
        let backend = Arc::new(MockBackend::default());
        let ep = make_media(101, VlcMlMediaType::Video, "Pilot", 0);
        backend.shows.lock().unwrap().push(VlcMediaLibraryShow {
            library_id: 50,
            name: "Example Show".into(),
            summary: String::new(),
            tvdb_id: String::new(),
            release_year: 2024,
            episode_count: 1,
            season_count: 1,
        });
        backend.episodes.lock().unwrap().insert(50, vec![ep.clone()]);
        backend.video.lock().unwrap().push(ep);

        let model = VlcLibraryModel::with_library(backend.clone());
        assert_eq!(model.list_of_shows().unwrap().len(), 1);
        assert_eq!(model.list_of_video_media().unwrap().len(), 1);
        let _ = model.drain_notifications();

        // Simulate last episode deleted and show episode count dropping to 0.
        backend.shows.lock().unwrap()[0].episode_count = 0;
        backend.video.lock().unwrap().clear();
        model.handle_event(VlcMlEvent::MediaDeleted { entity_id: 101 });

        assert!(model.cached_list_of_shows().unwrap().is_empty());
        assert!(model.cached_video_media().unwrap().is_empty());
        let notes = model.drain_notifications();
        assert!(notes
            .iter()
            .any(|n| n.name == VLC_LIBRARY_MODEL_SHOW_DELETED));
        assert!(notes
            .iter()
            .any(|n| n.name == VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED));
    }

    #[test]
    fn test_album_update_reload_heuristic() {
        let backend = Arc::new(MockBackend::default());
        backend.albums.lock().unwrap().push(VlcMediaLibraryAlbum {
            library_id: 7,
            title: "First Album".into(),
            summary: String::new(),
            artist_name: "Artist".into(),
            artist_id: 1,
            duration_ms: 300_000,
            year: 2020,
            number_of_tracks: 10,
            number_of_present_tracks: 10,
            favorited: false,
            media_items: vec![],
        });

        let model = VlcLibraryModel::with_library(backend.clone());
        assert_eq!(model.list_of_albums().unwrap().len(), 1);
        let _ = model.drain_notifications();

        // Favoriting only (no title/artist/presence change under Default sort) updates in-place.
        backend.albums.lock().unwrap()[0].favorited = true;
        model.handle_event(VlcMlEvent::AlbumUpdated { entity_id: 7 });
        assert!(model.cached_albums().unwrap()[0].favorited);
        let notes = model.drain_notifications();
        assert!(notes
            .iter()
            .any(|n| n.name == VLC_LIBRARY_MODEL_ALBUM_UPDATED));

        // Changing title forces full cache reload.
        backend.albums.lock().unwrap()[0].title = "Renamed Album".into();
        model.handle_event(VlcMlEvent::AlbumUpdated { entity_id: 7 });
        let notes = model.drain_notifications();
        assert!(notes
            .iter()
            .any(|n| n.name == VLC_LIBRARY_MODEL_ALBUM_LIST_RESET));
    }
}
