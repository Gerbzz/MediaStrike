//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryModelIntegrationTest.m`.
//!
//! Upstream file: `modules/gui/macosx/tests/VLCLibraryModelIntegrationTest.m`
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).
//! Copyright (C) 2026 VLC authors and VideoLAN.
//!
//! Ports the medialibrary-backed `VLCLibraryModel` integration test suites:
//! - `VLCLibraryModelPersistedTestCase`
//! - `VLCLibraryModelIntegrationTest`
//! - `VLCLibraryModelEventsTest`
//! - `VLCLibraryModelSelectionTest`
//! - `VLCLibraryModelHistoryIntegrationTest`
//! - `VLCLibraryModelShowsTest`
//! - `VLCLibraryModelTitlesIntegrationTest`
//!
//! Includes a self-contained deterministic in-memory `PersistedMediaLibrary`,
//! `LibraryModel` / `LibraryModelQueryGate` cache + event dispatcher, and the
//! factory/sorting/show integration fixtures so all test suites execute cleanly
//! in pure safe Rust.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream VLC success return code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

// Notification names matching `VLCLibraryModel` notifications.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_ARTIST_LIST_RESET: &str = "VLCLibraryModelArtistListReset";
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str = "VLCLibraryModelGenreListReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET: &str = "VLCLibraryModelListOfShowsReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET: &str = "VLCLibraryModelListOfMoviesReset";
pub const VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED: &str =
    "VLCLibraryModelListOfMonitoredFoldersUpdated";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentsMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelHistoryMediaListReset";
pub const VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED: &str = "VLCLibraryModelAllCachesDropped";

pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";

pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str = "VLCLibraryModelPlaylistAdded";
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str = "VLCLibraryModelPlaylistUpdated";
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str = "VLCLibraryModelPlaylistDeleted";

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

pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Audio,
    Video,
    Stream,
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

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
    PlayCount,
    TrackNumber,
    Rating,
}

/// Parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlParentType {
    Unknown,
    Artist,
    Album,
    Genre,
    Show,
    Playlist,
    Group,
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

/// History type (`enum vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlHistoryType {
    Global,
    Local,
    Network,
}

/// Parent group type (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryParentGroupType {
    Unknown,
    AudioLibrary,
    VideoLibrary,
    Artist,
    Album,
    Genre,
    RecentVideos,
    RecentAudios,
    MostPlayedAudios,
    FavoriteAudios,
    AllFavorites,
}

/// Cache slot identifiers matching Objective-C `@selector(...)` getters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CacheGetter {
    CachedAudioMedia,
    CachedVideoMedia,
    CachedArtists,
    CachedAlbums,
    CachedGenres,
    CachedRecentAudioMedia,
    CachedRecentMedia,
    CachedHistoryMedia,
    CachedListOfMovies,
    CachedListOfShows,
    CachedListOfMonitoredFolders,
}

impl CacheGetter {
    pub const fn reset_notification(self) -> &'static str {
        match self {
            Self::CachedAudioMedia => VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
            Self::CachedVideoMedia => VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
            Self::CachedArtists => VLC_LIBRARY_MODEL_ARTIST_LIST_RESET,
            Self::CachedAlbums => VLC_LIBRARY_MODEL_ALBUM_LIST_RESET,
            Self::CachedGenres => VLC_LIBRARY_MODEL_GENRE_LIST_RESET,
            Self::CachedRecentAudioMedia => VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
            Self::CachedRecentMedia => VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET,
            Self::CachedHistoryMedia => VLC_LIBRARY_MODEL_HISTORY_MEDIA_LIST_RESET,
            Self::CachedListOfMovies => VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET,
            Self::CachedListOfShows => VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
            Self::CachedListOfMonitoredFolders => {
                VLC_LIBRARY_MODEL_LIST_OF_MONITORED_FOLDERS_UPDATED
            }
        }
    }
}

/// Cache kind for selective refresh fixtures (`VLCLibraryModelTestCacheKind`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryModelTestCacheKind {
    ArtistCache,
    AlbumCache,
    GenreCache,
    MovieCache,
}

/// Native medialibrary event (`vlc_ml_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEvent {
    MediaAdded { media_id: i64 },
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    PlaylistAdded { playlist_id: i64 },
    PlaylistUpdated { entity_id: i64 },
    PlaylistDeleted { entity_id: i64 },
    HistoryChanged { history_type: VlcMlHistoryType },
    FavoritesChanged,
    ArtistUpdated { entity_id: i64 },
    AlbumUpdated { entity_id: i64 },
    GenreUpdated { entity_id: i64 },
    ShowUpdated { entity_id: i64 },
    MovieUpdated { entity_id: i64 },
}

/// Common protocol for medialibrary snapshot objects (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
}

/// Media item snapshot (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
    pub media_type: VlcMlMediaType,
    pub media_sub_type: VlcMlMediaSubType,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub show_id: i64,
    pub duration: VlcTick,
    pub last_played_date: i64,
    pub play_count: u32,
    pub progress: f32,
    pub rating: Option<u32>,
    pub favorited: bool,
    pub present: bool,
    pub movie_summary: Option<String>,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

impl VlcMediaLibraryMediaItem {
    pub fn update_playback_state_from(&mut self, other: &Self) {
        self.last_played_date = other.last_played_date;
        self.play_count = other.play_count;
        self.progress = other.progress;
    }
}

/// Artist snapshot (`VLCMediaLibraryArtist`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub favorited: bool,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }
}

/// Album snapshot (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_id: i64,
    pub favorited: bool,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Genre snapshot (`VLCMediaLibraryGenre`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub favorited: bool,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }
}

/// Show snapshot (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub episode_count: usize,
    pub episodes: Vec<VlcMediaLibraryMediaItem>,
    pub primary_detail_string: String,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }
}

/// Movie snapshot (`VLCMediaLibraryMovie`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryMovie {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }
}

/// Playlist snapshot (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub playlist_type: VlcMlPlaylistType,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub duration: VlcTick,
    pub snapshot_revision: u64,
}

impl VlcMediaLibraryItem for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }
}

/// Monitored entry point (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

/// Folder observer token (`VLCMediaLibraryFolderObserver`), identified by unique `observer_id` and `url`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryFolderObserver {
    pub observer_id: u64,
    pub url: String,
}

/// Polymorphic library item wrapper returned by `list_of_library_items_of_parent_type`.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryItemValue {
    Media(VlcMediaLibraryMediaItem),
    Artist(VlcMediaLibraryArtist),
    Album(VlcMediaLibraryAlbum),
    Genre(VlcMediaLibraryGenre),
    Show(VlcMediaLibraryShow),
    Movie(VlcMediaLibraryMovie),
    Playlist(VlcMediaLibraryPlaylist),
}

impl VlcMediaLibraryItem for LibraryItemValue {
    fn library_id(&self) -> i64 {
        match self {
            Self::Media(v) => v.library_id,
            Self::Artist(v) => v.library_id,
            Self::Album(v) => v.library_id,
            Self::Genre(v) => v.library_id,
            Self::Show(v) => v.library_id,
            Self::Movie(v) => v.library_id,
            Self::Playlist(v) => v.library_id,
        }
    }

    fn display_string(&self) -> &str {
        match self {
            Self::Media(v) => &v.title,
            Self::Artist(v) => &v.name,
            Self::Album(v) => &v.title,
            Self::Genre(v) => &v.name,
            Self::Show(v) => &v.name,
            Self::Movie(v) => &v.title,
            Self::Playlist(v) => &v.name,
        }
    }
}

/// Payload delivered with a model notification.
#[derive(Debug, Clone, PartialEq)]
pub enum NotificationObject {
    Model,
    Id(i64),
    Media(VlcMediaLibraryMediaItem),
    Playlist(VlcMediaLibraryPlaylist),
    Artist(VlcMediaLibraryArtist),
    Album(VlcMediaLibraryAlbum),
    Genre(VlcMediaLibraryGenre),
    Show(VlcMediaLibraryShow),
}

/// Recorded main-thread notification (`NSNotification`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryNotification {
    pub name: &'static str,
    pub object: NotificationObject,
    pub on_main_thread: bool,
}

/// Deterministic fixture IDs matching `VLCLibraryDataTypesIntegrationTestSupport`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct IntegrationFixtureIds {
    pub factory_audio_media_id: i64,
    pub sorting_audio_alpha_media_id: i64,
    pub sorting_audio_zulu_media_id: i64,
    pub factory_video_media_id: i64,
    pub sorting_video_alpha_media_id: i64,
    pub sorting_video_zulu_media_id: i64,
    pub factory_movie_media_id: i64,
    pub factory_show_id: i64,
    pub factory_artist_id: i64,
    pub sorting_audio_alpha_artist_id: i64,
    pub factory_album_id: i64,
    pub sorting_audio_alpha_album_id: i64,
    pub factory_genre_id: i64,
    pub sorting_audio_alpha_genre_id: i64,
}

impl Default for IntegrationFixtureIds {
    fn default() -> Self {
        Self {
            factory_audio_media_id: 1,
            sorting_audio_alpha_media_id: 2,
            sorting_audio_zulu_media_id: 3,
            factory_video_media_id: 4,
            sorting_video_alpha_media_id: 5,
            sorting_video_zulu_media_id: 6,
            factory_movie_media_id: 7,
            factory_show_id: 100,
            factory_artist_id: 200,
            sorting_audio_alpha_artist_id: 201,
            factory_album_id: 300,
            sorting_audio_alpha_album_id: 301,
            factory_genre_id: 400,
            sorting_audio_alpha_genre_id: 401,
        }
    }
}

/// Persisted in-memory medialibrary store backing all tests.
#[derive(Debug)]
pub struct PersistedMediaLibrary {
    pub ids: IntegrationFixtureIds,
    next_id: i64,
    revision_seq: u64,
    play_clock_seq: i64,
    media: BTreeMap<i64, VlcMediaLibraryMediaItem>,
    artists: BTreeMap<i64, String>,
    artist_favorites: HashMap<i64, bool>,
    albums: BTreeMap<i64, (String, i64)>,
    album_favorites: HashMap<i64, bool>,
    genres: BTreeMap<i64, String>,
    genre_favorites: HashMap<i64, bool>,
    shows: BTreeMap<i64, String>,
    playlists: BTreeMap<i64, (String, VlcMlPlaylistType, Vec<i64>)>,
    entry_points: Vec<VlcMediaLibraryEntryPoint>,
    event_listeners: Vec<Arc<Mutex<LibraryModelCore>>>,
}

impl PersistedMediaLibrary {
    pub fn new() -> Self {
        Self {
            ids: IntegrationFixtureIds::default(),
            next_id: 1000,
            revision_seq: 1,
            play_clock_seq: 1_700_000_000,
            media: BTreeMap::new(),
            artists: BTreeMap::new(),
            artist_favorites: HashMap::new(),
            albums: BTreeMap::new(),
            album_favorites: HashMap::new(),
            genres: BTreeMap::new(),
            genre_favorites: HashMap::new(),
            shows: BTreeMap::new(),
            playlists: BTreeMap::new(),
            entry_points: Vec::new(),
            event_listeners: Vec::new(),
        }
    }

    fn bump_revision(&mut self) -> u64 {
        self.revision_seq += 1;
        self.revision_seq
    }

    pub fn prepare_factory_fixtures(&mut self) -> VlcResult<()> {
        let ids = self.ids;
        self.artists.insert(ids.factory_artist_id, "Factory Artist".into());
        self.artists
            .insert(ids.sorting_audio_alpha_artist_id, "Sort Alpha Artist".into());
        self.albums.insert(
            ids.factory_album_id,
            ("Factory Album".into(), ids.factory_artist_id),
        );
        self.albums.insert(
            ids.sorting_audio_alpha_album_id,
            ("Sort Alpha Album".into(), ids.sorting_audio_alpha_artist_id),
        );
        self.genres.insert(ids.factory_genre_id, "Rock".into());
        self.genres
            .insert(ids.sorting_audio_alpha_genre_id, "Ambient Sort".into());
        self.shows.insert(ids.factory_show_id, "Factory Show".into());

        let rev = self.bump_revision();
        self.media.insert(
            ids.factory_audio_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.factory_audio_media_id,
                title: "Factory Track".into(),
                mrl: "file:///fixtures/factory-track.mp3".into(),
                media_type: VlcMlMediaType::Audio,
                media_sub_type: VlcMlMediaSubType::AlbumTrack,
                artist_id: ids.factory_artist_id,
                album_id: ids.factory_album_id,
                genre_id: ids.factory_genre_id,
                show_id: 0,
                duration: vlc_tick_from_sec(180),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        self.media.insert(
            ids.sorting_audio_alpha_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.sorting_audio_alpha_media_id,
                title: "sort Alpha Track".into(),
                mrl: "file:///fixtures/sort-alpha-track.mp3".into(),
                media_type: VlcMlMediaType::Audio,
                media_sub_type: VlcMlMediaSubType::AlbumTrack,
                artist_id: ids.sorting_audio_alpha_artist_id,
                album_id: ids.sorting_audio_alpha_album_id,
                genre_id: ids.sorting_audio_alpha_genre_id,
                show_id: 0,
                duration: vlc_tick_from_sec(120),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        self.media.insert(
            ids.sorting_audio_zulu_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.sorting_audio_zulu_media_id,
                title: "sort Zulu Track".into(),
                mrl: "file:///fixtures/sort-zulu-track.mp3".into(),
                media_type: VlcMlMediaType::Audio,
                media_sub_type: VlcMlMediaSubType::AlbumTrack,
                artist_id: ids.sorting_audio_alpha_artist_id,
                album_id: ids.sorting_audio_alpha_album_id,
                genre_id: ids.sorting_audio_alpha_genre_id,
                show_id: 0,
                duration: vlc_tick_from_sec(240),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );

        self.media.insert(
            ids.factory_video_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.factory_video_media_id,
                title: "Factory Show".into(),
                mrl: "file:///fixtures/factory-show-ep1.mp4".into(),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::ShowEpisode,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: ids.factory_show_id,
                duration: vlc_tick_from_sec(1800),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        self.media.insert(
            ids.sorting_video_alpha_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.sorting_video_alpha_media_id,
                title: "sort Alpha Video".into(),
                mrl: "file:///fixtures/sort-alpha-video.mp4".into(),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::Unknown,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: 0,
                duration: vlc_tick_from_sec(300),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        self.media.insert(
            ids.sorting_video_zulu_media_id,
            VlcMediaLibraryMediaItem {
                library_id: ids.sorting_video_zulu_media_id,
                title: "sort Zulu Video".into(),
                mrl: "file:///fixtures/sort-zulu-video.mp4".into(),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::Unknown,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: 0,
                duration: vlc_tick_from_sec(420),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );

        self.entry_points = vec![VlcMediaLibraryEntryPoint {
            mrl: "file:///fixtures/monitored-factory".into(),
            is_present: true,
            is_banned: false,
        }];
        Ok(())
    }

    pub fn prepare_movie_fixture(&mut self) -> VlcResult<()> {
        let rev = self.bump_revision();
        let movie_id = self.ids.factory_movie_media_id;
        self.media.insert(
            movie_id,
            VlcMediaLibraryMediaItem {
                library_id: movie_id,
                title: "Factory Movie".into(),
                mrl: "file:///fixtures/factory-movie.mp4".into(),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::Movie,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: 0,
                duration: vlc_tick_from_sec(5400),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: Some("Initial factory movie summary".into()),
                snapshot_revision: rev,
            },
        );
        Ok(())
    }

    pub fn register_listener(&mut self, listener: Arc<Mutex<LibraryModelCore>>) {
        self.event_listeners.push(listener);
    }

    pub fn unregister_listener(&mut self, model_id: u64) {
        self.event_listeners.retain(|l| {
            l.lock()
                .map(|guard| guard.model_id != model_id)
                .unwrap_or(false)
        });
    }

    fn emit_event(&self, store_arc: &Arc<Mutex<PersistedMediaLibrary>>, event: VlcMlEvent) {
        let listeners: Vec<Arc<Mutex<LibraryModelCore>>> = self.event_listeners.clone();
        // Callers release the store lock before dispatching or pass an event queue;
        // here we record pending events on listeners that are observing.
        let _ = store_arc;
        for listener in listeners {
            if let Ok(mut guard) = listener.lock() {
                if guard.observing_events {
                    guard.pending_events.push(event.clone());
                }
            }
        }
    }

    pub fn create_playlist(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.playlists
            .insert(id, ("Integration Playlist".into(), VlcMlPlaylistType::All, Vec::new()));
        id
    }

    pub fn create_named_playlist(&mut self, name: &str) -> (i64, VlcMlEvent) {
        let id = self.next_id;
        self.next_id += 1;
        self.playlists
            .insert(id, (name.to_string(), VlcMlPlaylistType::All, Vec::new()));
        (id, VlcMlEvent::PlaylistAdded { playlist_id: id })
    }

    pub fn rename_playlist(&mut self, playlist_id: i64, name: &str) -> VlcResult<VlcMlEvent> {
        let entry = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        entry.0 = name.to_string();
        Ok(VlcMlEvent::PlaylistUpdated {
            entity_id: playlist_id,
        })
    }

    pub fn delete_playlist(&mut self, playlist_id: i64) -> VlcResult<VlcMlEvent> {
        self.playlists
            .remove(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        Ok(VlcMlEvent::PlaylistDeleted {
            entity_id: playlist_id,
        })
    }

    pub fn append_media_to_playlist(&mut self, playlist_id: i64, media_ids: &[i64]) -> bool {
        let Some(entry) = self.playlists.get_mut(&playlist_id) else {
            return false;
        };
        entry.2.extend_from_slice(media_ids);
        true
    }

    pub fn playlist_by_id(&self, playlist_id: i64) -> Option<VlcMediaLibraryPlaylist> {
        let (name, playlist_type, item_ids) = self.playlists.get(&playlist_id)?;
        let mut media_items = Vec::with_capacity(item_ids.len());
        let mut duration: VlcTick = 0;
        for id in item_ids {
            if let Some(m) = self.media.get(id) {
                duration += m.duration;
                media_items.push(m.clone());
            }
        }
        Some(VlcMediaLibraryPlaylist {
            library_id: playlist_id,
            name: name.clone(),
            playlist_type: *playlist_type,
            media_items,
            duration,
            snapshot_revision: self.revision_seq,
        })
    }

    pub fn create_external_media(&mut self, mrl: &str, media_type: VlcMlMediaType) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        let rev = self.bump_revision();
        self.media.insert(
            id,
            VlcMediaLibraryMediaItem {
                library_id: id,
                title: mrl.to_string(),
                mrl: mrl.to_string(),
                media_type,
                media_sub_type: VlcMlMediaSubType::Unknown,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: 0,
                duration: vlc_tick_from_sec(60),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        id
    }

    pub fn create_artist(&mut self, name: &str) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.artists.insert(id, name.to_string());
        id
    }

    pub fn create_album(&mut self, title: &str, artist_id: i64) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.albums.insert(id, (title.to_string(), artist_id));
        id
    }

    pub fn create_genre(&mut self, name: &str) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.genres.insert(id, name.to_string());
        id
    }

    pub fn create_audio_track(
        &mut self,
        title: &str,
        artist_id: i64,
        album_id: i64,
        genre_id: i64,
    ) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        let rev = self.bump_revision();
        self.media.insert(
            id,
            VlcMediaLibraryMediaItem {
                library_id: id,
                title: title.to_string(),
                mrl: format!("file:///fixtures/track-{id}.mp3"),
                media_type: VlcMlMediaType::Audio,
                media_sub_type: VlcMlMediaSubType::AlbumTrack,
                artist_id,
                album_id,
                genre_id,
                show_id: 0,
                duration: vlc_tick_from_sec(200),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        id
    }

    pub fn create_scanned_show_episode(&mut self, show_name: &str) -> i64 {
        let show_id = self
            .shows
            .iter()
            .find(|(_, name)| name.as_str() == show_name)
            .map(|(id, _)| *id)
            .unwrap_or_else(|| {
                let id = self.next_id;
                self.next_id += 1;
                self.shows.insert(id, show_name.to_string());
                id
            });
        let ep_id = self.next_id;
        self.next_id += 1;
        let rev = self.bump_revision();
        self.media.insert(
            ep_id,
            VlcMediaLibraryMediaItem {
                library_id: ep_id,
                title: format!("{show_name} Episode {ep_id}"),
                mrl: format!("file:///fixtures/show-{show_id}-ep-{ep_id}.mp4"),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::ShowEpisode,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id,
                duration: vlc_tick_from_sec(1500),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: None,
                snapshot_revision: rev,
            },
        );
        show_id
    }

    pub fn create_movie(&mut self, title: &str, summary: &str) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        let rev = self.bump_revision();
        self.media.insert(
            id,
            VlcMediaLibraryMediaItem {
                library_id: id,
                title: title.to_string(),
                mrl: format!("file:///fixtures/movie-{id}.mp4"),
                media_type: VlcMlMediaType::Video,
                media_sub_type: VlcMlMediaSubType::Movie,
                artist_id: 0,
                album_id: 0,
                genre_id: 0,
                show_id: 0,
                duration: vlc_tick_from_sec(6000),
                last_played_date: 0,
                play_count: 0,
                progress: -1.0,
                rating: None,
                favorited: false,
                present: true,
                movie_summary: Some(summary.to_string()),
                snapshot_revision: rev,
            },
        );
        id
    }

    pub fn media_item(&self, media_id: i64) -> Option<VlcMediaLibraryMediaItem> {
        self.media.get(&media_id).cloned()
    }

    pub fn set_media_favorite(&mut self, media_id: i64, favorite: bool) -> VlcResult<Vec<VlcMlEvent>> {
        let rev = self.bump_revision();
        let item = self
            .media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        item.favorited = favorite;
        item.snapshot_revision = rev;
        Ok(vec![
            VlcMlEvent::MediaUpdated { entity_id: media_id },
            VlcMlEvent::FavoritesChanged,
        ])
    }

    pub fn set_artist_favorite(&mut self, artist_id: i64, favorite: bool) -> VlcResult<VlcMlEvent> {
        if !self.artists.contains_key(&artist_id) {
            return Err(VlcError::NotFound(format!("artist {artist_id}")));
        }
        self.artist_favorites.insert(artist_id, favorite);
        self.bump_revision();
        Ok(VlcMlEvent::FavoritesChanged)
    }

    pub fn set_album_favorite(&mut self, album_id: i64, favorite: bool) -> VlcResult<VlcMlEvent> {
        if !self.albums.contains_key(&album_id) {
            return Err(VlcError::NotFound(format!("album {album_id}")));
        }
        self.album_favorites.insert(album_id, favorite);
        self.bump_revision();
        Ok(VlcMlEvent::FavoritesChanged)
    }

    pub fn set_genre_favorite(&mut self, genre_id: i64, favorite: bool) -> VlcResult<VlcMlEvent> {
        if !self.genres.contains_key(&genre_id) {
            return Err(VlcError::NotFound(format!("genre {genre_id}")));
        }
        self.genre_favorites.insert(genre_id, favorite);
        self.bump_revision();
        Ok(VlcMlEvent::FavoritesChanged)
    }

    pub fn set_media_rating(&mut self, media_id: i64, rating: Option<u32>) -> VlcResult<()> {
        let rev = self.bump_revision();
        let item = self
            .media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        item.rating = rating;
        item.snapshot_revision = rev;
        Ok(())
    }

    pub fn set_media_played(&mut self, media_id: i64, played: bool) -> VlcResult<Vec<VlcMlEvent>> {
        let rev = self.bump_revision();
        self.play_clock_seq += 1;
        let now = self.play_clock_seq;
        let item = self
            .media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        if played {
            item.play_count = item.play_count.saturating_add(1);
            item.last_played_date = now;
            item.progress = 0.0;
        } else {
            item.play_count = 0;
            item.last_played_date = 0;
            item.progress = -1.0;
        }
        item.snapshot_revision = rev;
        Ok(vec![
            VlcMlEvent::MediaUpdated { entity_id: media_id },
            VlcMlEvent::HistoryChanged {
                history_type: VlcMlHistoryType::Global,
            },
        ])
    }

    pub fn set_media_last_played_date(&mut self, media_id: i64, epoch_secs: i64) -> bool {
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.last_played_date = epoch_secs;
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn clear_history(&mut self, history_type: VlcMlHistoryType) -> VlcMlEvent {
        let rev = self.bump_revision();
        for item in self.media.values_mut() {
            let matches = match history_type {
                VlcMlHistoryType::Global => true,
                VlcMlHistoryType::Local => item.media_type != VlcMlMediaType::Stream,
                VlcMlHistoryType::Network => item.media_type == VlcMlMediaType::Stream,
            };
            if matches {
                item.last_played_date = 0;
                item.play_count = 0;
                item.progress = -1.0;
                item.snapshot_revision = rev;
            }
        }
        VlcMlEvent::HistoryChanged { history_type }
    }

    pub fn clear_history_by_media_type(&mut self, media_type: VlcMlMediaType) -> VlcMlEvent {
        let rev = self.bump_revision();
        for item in self.media.values_mut() {
            if item.media_type == media_type {
                item.last_played_date = 0;
                item.play_count = 0;
                item.progress = -1.0;
                item.snapshot_revision = rev;
            }
        }
        VlcMlEvent::HistoryChanged {
            history_type: VlcMlHistoryType::Global,
        }
    }

    pub fn remove_media(&mut self, media_id: i64) -> VlcResult<VlcMlEvent> {
        self.media
            .remove(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        self.bump_revision();
        Ok(VlcMlEvent::MediaDeleted {
            entity_id: media_id,
        })
    }

    pub fn rename_media(&mut self, media_id: i64, title: &str) -> bool {
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.title = title.to_string();
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn set_media_present(&mut self, media_id: i64, present: bool) -> bool {
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.present = present;
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn move_media_to_artist(&mut self, media_id: i64, artist_id: i64) -> bool {
        if !self.artists.contains_key(&artist_id) {
            return false;
        }
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.artist_id = artist_id;
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn move_media_to_album(&mut self, media_id: i64, album_id: i64) -> bool {
        if !self.albums.contains_key(&album_id) {
            return false;
        }
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.album_id = album_id;
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn clear_episode_subtype(&mut self, media_id: i64) -> bool {
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&media_id) {
            item.media_sub_type = VlcMlMediaSubType::Unknown;
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn set_movie_summary(&mut self, movie_id: i64, summary: &str) -> bool {
        let rev = self.bump_revision();
        if let Some(item) = self.media.get_mut(&movie_id) {
            item.movie_summary = Some(summary.to_string());
            item.snapshot_revision = rev;
            true
        } else {
            false
        }
    }

    pub fn artist_by_id(&self, artist_id: i64) -> Option<VlcMediaLibraryArtist> {
        let name = self.artists.get(&artist_id)?;
        let all_tracks: Vec<VlcMediaLibraryMediaItem> = self
            .media
            .values()
            .filter(|m| m.media_type == VlcMlMediaType::Audio && m.artist_id == artist_id)
            .cloned()
            .collect();
        let present_tracks: Vec<VlcMediaLibraryMediaItem> =
            all_tracks.iter().filter(|m| m.present).cloned().collect();
        Some(VlcMediaLibraryArtist {
            library_id: artist_id,
            name: name.clone(),
            favorited: *self.artist_favorites.get(&artist_id).unwrap_or(&false),
            number_of_tracks: all_tracks.len() as u32,
            number_of_present_tracks: present_tracks.len() as u32,
            media_items: present_tracks,
            snapshot_revision: self.revision_seq,
        })
    }

    pub fn album_by_id(&self, album_id: i64) -> Option<VlcMediaLibraryAlbum> {
        let (title, artist_id) = self.albums.get(&album_id)?;
        let all_tracks: Vec<VlcMediaLibraryMediaItem> = self
            .media
            .values()
            .filter(|m| m.media_type == VlcMlMediaType::Audio && m.album_id == album_id)
            .cloned()
            .collect();
        let present_tracks: Vec<VlcMediaLibraryMediaItem> =
            all_tracks.iter().filter(|m| m.present).cloned().collect();
        Some(VlcMediaLibraryAlbum {
            library_id: album_id,
            title: title.clone(),
            artist_id: *artist_id,
            favorited: *self.album_favorites.get(&album_id).unwrap_or(&false),
            number_of_tracks: all_tracks.len() as u32,
            number_of_present_tracks: present_tracks.len() as u32,
            media_items: present_tracks,
            snapshot_revision: self.revision_seq,
        })
    }

    pub fn genre_by_id(&self, genre_id: i64) -> Option<VlcMediaLibraryGenre> {
        let name = self.genres.get(&genre_id)?;
        let present_tracks: Vec<VlcMediaLibraryMediaItem> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio && m.genre_id == genre_id && m.present
            })
            .cloned()
            .collect();
        Some(VlcMediaLibraryGenre {
            library_id: genre_id,
            name: name.clone(),
            favorited: *self.genre_favorites.get(&genre_id).unwrap_or(&false),
            media_items: present_tracks,
            snapshot_revision: self.revision_seq,
        })
    }

    pub fn show_by_id(&self, show_id: i64) -> Option<VlcMediaLibraryShow> {
        let name = self.shows.get(&show_id)?;
        let episodes: Vec<VlcMediaLibraryMediaItem> = self
            .media
            .values()
            .filter(|m| m.show_id == show_id && m.present)
            .cloned()
            .collect();
        let episode_count = episodes.len();
        Some(VlcMediaLibraryShow {
            library_id: show_id,
            name: name.clone(),
            episode_count,
            episodes,
            primary_detail_string: format!("{episode_count} episodes"),
            snapshot_revision: self.revision_seq,
        })
    }

    pub fn movie_by_id(&self, movie_id: i64) -> Option<VlcMediaLibraryMovie> {
        let media = self.media.get(&movie_id)?;
        if media.media_sub_type != VlcMlMediaSubType::Movie {
            return None;
        }
        Some(VlcMediaLibraryMovie {
            library_id: movie_id,
            title: media.title.clone(),
            summary: media.movie_summary.clone().unwrap_or_default(),
            snapshot_revision: self.revision_seq,
        })
    }

    // --- Query methods matching vlc_ml_list_* ---

    fn matches_filter(text: &str, filter: &str) -> bool {
        let trimmed = filter.trim();
        if trimmed.is_empty() {
            return true;
        }
        text.to_lowercase().contains(&trimmed.to_lowercase())
    }

    fn sort_media(
        items: &mut [VlcMediaLibraryMediaItem],
        criteria: VlcMlSortingCriteria,
        descending: bool,
    ) {
        match criteria {
            VlcMlSortingCriteria::Rating => {
                items.sort_by(|a, b| {
                    match (a.rating, b.rating) {
                        (Some(ra), Some(rb)) => {
                            let ord = ra.cmp(&rb);
                            if descending { ord.reverse() } else { ord }
                        }
                        // Unrated items always appear last regardless of sort direction.
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => a.library_id.cmp(&b.library_id),
                    }
                });
            }
            VlcMlSortingCriteria::Alpha | VlcMlSortingCriteria::Default => {
                items.sort_by(|a, b| {
                    let ord = a
                        .title
                        .to_lowercase()
                        .cmp(&b.title.to_lowercase())
                        .then_with(|| a.library_id.cmp(&b.library_id));
                    if descending { ord.reverse() } else { ord }
                });
            }
            VlcMlSortingCriteria::Duration => {
                items.sort_by(|a, b| {
                    let ord = a
                        .duration
                        .cmp(&b.duration)
                        .then_with(|| a.library_id.cmp(&b.library_id));
                    if descending { ord.reverse() } else { ord }
                });
            }
            _ => {
                items.sort_by(|a, b| {
                    let ord = a.library_id.cmp(&b.library_id);
                    if descending { ord.reverse() } else { ord }
                });
            }
        }
    }

    pub fn list_audio_media(
        &self,
        filter: &str,
        criteria: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        Self::sort_media(&mut items, criteria, descending);
        items
    }

    pub fn list_video_media(
        &self,
        filter: &str,
        criteria: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Video
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        Self::sort_media(&mut items, criteria, descending);
        items
    }

    pub fn list_artists(
        &self,
        filter: &str,
        criteria: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryArtist> {
        let mut items: Vec<_> = self
            .artists
            .keys()
            .filter_map(|&id| self.artist_by_id(id))
            .filter(|a| a.number_of_present_tracks > 0 && Self::matches_filter(&a.name, filter))
            .collect();
        items.sort_by(|a, b| {
            let ord = match criteria {
                VlcMlSortingCriteria::TrackNumber => a
                    .number_of_tracks
                    .cmp(&b.number_of_tracks)
                    .then_with(|| a.library_id.cmp(&b.library_id)),
                _ => a
                    .name
                    .to_lowercase()
                    .cmp(&b.name.to_lowercase())
                    .then_with(|| a.library_id.cmp(&b.library_id)),
            };
            if descending { ord.reverse() } else { ord }
        });
        items
    }

    pub fn list_albums(
        &self,
        filter: &str,
        criteria: VlcMlSortingCriteria,
        descending: bool,
        parent_artist_id: Option<i64>,
    ) -> Vec<VlcMediaLibraryAlbum> {
        let mut items: Vec<_> = self
            .albums
            .keys()
            .filter_map(|&id| self.album_by_id(id))
            .filter(|a| {
                a.number_of_present_tracks > 0
                    && parent_artist_id.is_none_or(|pid| a.artist_id == pid)
                    && Self::matches_filter(&a.title, filter)
            })
            .collect();
        items.sort_by(|a, b| {
            let ord = match criteria {
                // Native album track-count order decreases by default (`!descending`).
                VlcMlSortingCriteria::TrackNumber => b
                    .number_of_tracks
                    .cmp(&a.number_of_tracks)
                    .then_with(|| a.library_id.cmp(&b.library_id)),
                _ => a
                    .title
                    .to_lowercase()
                    .cmp(&b.title.to_lowercase())
                    .then_with(|| a.library_id.cmp(&b.library_id)),
            };
            if descending { ord.reverse() } else { ord }
        });
        items
    }

    pub fn list_genres(
        &self,
        filter: &str,
        _criteria: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryGenre> {
        // Native genre lists intentionally retain genres even when children are unavailable.
        let mut items: Vec<_> = self
            .genres
            .keys()
            .filter_map(|&id| self.genre_by_id(id))
            .filter(|g| Self::matches_filter(&g.name, filter))
            .collect();
        items.sort_by(|a, b| {
            let ord = a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.library_id.cmp(&b.library_id));
            if descending { ord.reverse() } else { ord }
        });
        items
    }

    pub fn list_shows(&self, filter: &str) -> Vec<VlcMediaLibraryShow> {
        let mut items: Vec<_> = self
            .shows
            .keys()
            .filter_map(|&id| self.show_by_id(id))
            .filter(|s| s.episode_count > 0 && Self::matches_filter(&s.name, filter))
            .collect();
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        items
    }

    pub fn list_movies(&self, filter: &str) -> Vec<VlcMediaLibraryMovie> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_sub_type == VlcMlMediaSubType::Movie
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .filter_map(|m| self.movie_by_id(m.library_id))
            .collect();
        items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        items
    }

    pub fn list_monitored_folders(&self) -> Vec<VlcMediaLibraryEntryPoint> {
        self.entry_points.clone()
    }

    pub fn list_playlists(
        &self,
        playlist_type: VlcMlPlaylistType,
        filter: &str,
        criteria: VlcMlSortingCriteria,
        descending: bool,
    ) -> Vec<VlcMediaLibraryPlaylist> {
        let mut items: Vec<_> = self
            .playlists
            .keys()
            .filter_map(|&id| self.playlist_by_id(id))
            .filter(|p| {
                (playlist_type == VlcMlPlaylistType::All || p.playlist_type == playlist_type)
                    && Self::matches_filter(&p.name, filter)
            })
            .collect();
        // Playlist queries fall back to alphabetical order for unsupported duration sorting.
        let _effective_criteria = match criteria {
            VlcMlSortingCriteria::Duration => VlcMlSortingCriteria::Alpha,
            other => other,
        };
        items.sort_by(|a, b| {
            let ord = a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.library_id.cmp(&b.library_id));
            if descending { ord.reverse() } else { ord }
        });
        items
    }

    pub fn list_recent_media(&self, filter: &str, limit: usize) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Video
                    && m.last_played_date > 0
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.last_played_date
                .cmp(&a.last_played_date)
                .then_with(|| b.library_id.cmp(&a.library_id))
        });
        items.truncate(limit);
        items
    }

    pub fn list_recent_audio_media(
        &self,
        filter: &str,
        limit: usize,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio
                    && m.last_played_date > 0
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.last_played_date
                .cmp(&a.last_played_date)
                .then_with(|| b.library_id.cmp(&a.library_id))
        });
        items.truncate(limit);
        items
    }

    pub fn list_most_played_audio(&self, filter: &str) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio
                    && m.play_count > 0
                    && m.present
                    && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| b.last_played_date.cmp(&a.last_played_date))
                .then_with(|| a.library_id.cmp(&b.library_id))
        });
        items
    }

    pub fn list_global_history(&self, filter: &str) -> Vec<VlcMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .media
            .values()
            .filter(|m| {
                m.last_played_date > 0 && m.present && Self::matches_filter(&m.title, filter)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.last_played_date
                .cmp(&a.last_played_date)
                .then_with(|| b.library_id.cmp(&a.library_id))
        });
        items
    }
}

impl Default for PersistedMediaLibrary {
    fn default() -> Self {
        Self::new()
    }
}

/// Held gate descriptors for deterministic concurrency-order testing without sleeps.
#[derive(Debug, Clone)]
pub enum HeldWork {
    QueryResult {
        getter: CacheGetter,
        token: u64,
        cache_version: u64,
        snapshot: CacheSnapshot,
    },
    CacheWrite {
        getter: CacheGetter,
        token: u64,
        cache_version: u64,
        snapshot: CacheSnapshot,
    },
    CacheUpdateBeforeToken {
        getter: CacheGetter,
    },
    ShowQuery {
        show_id: i64,
        token: u64,
        cache_version: u64,
        show: Option<VlcMediaLibraryShow>,
    },
    TitleCacheRead,
}

#[derive(Debug, Clone)]
pub enum CacheSnapshot {
    Media(Vec<VlcMediaLibraryMediaItem>),
    Artists(Vec<VlcMediaLibraryArtist>),
    Albums(Vec<VlcMediaLibraryAlbum>),
    Genres(Vec<VlcMediaLibraryGenre>),
    Shows(Vec<VlcMediaLibraryShow>),
    Movies(Vec<VlcMediaLibraryMovie>),
    MonitoredFolders(Vec<VlcMediaLibraryEntryPoint>),
}

/// Internal state of `VLCLibraryModel` + `VLCLibraryModelTestQueryGate`.
#[derive(Debug)]
pub struct LibraryModelCore {
    pub model_id: u64,
    pub library: Arc<Mutex<PersistedMediaLibrary>>,
    pub filter_string: String,
    pub sort_criteria: VlcMlSortingCriteria,
    pub sort_descending: bool,
    pub recent_media_limit: usize,
    pub recent_audio_media_limit: usize,
    pub observing_events: bool,
    pub throttle_interval: f64,

    // Version & request-token synchronization
    cache_version: u64,
    next_token: u64,
    next_observer_id: u64,
    latest_tokens: HashMap<CacheGetter, u64>,
    latest_show_tokens: HashMap<i64, u64>,

    // Caches
    pub cached_audio_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    pub cached_video_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    pub cached_artists: Option<Vec<VlcMediaLibraryArtist>>,
    pub cached_albums: Option<Vec<VlcMediaLibraryAlbum>>,
    pub cached_genres: Option<Vec<VlcMediaLibraryGenre>>,
    pub cached_recent_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    pub cached_recent_audio_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    pub cached_history_media: Option<Vec<VlcMediaLibraryMediaItem>>,
    pub cached_list_of_shows: Option<Vec<VlcMediaLibraryShow>>,
    pub cached_list_of_movies: Option<Vec<VlcMediaLibraryMovie>>,
    pub cached_list_of_monitored_folders: Option<Vec<VlcMediaLibraryEntryPoint>>,
    pub folder_observers: Vec<VlcMediaLibraryFolderObserver>,

    // Title reference counts & sorted cache
    title_refcounts: BTreeMap<String, usize>,
    pub cached_media_titles: Option<Vec<String>>,
    /// Tracks episode-to-show relationships across subtype clears.
    episode_to_show: HashMap<i64, i64>,

    // Query instrumentation & deterministic gates
    pub query_counts: HashMap<CacheGetter, usize>,
    pub show_list_query_count: usize,
    pub show_query_counts: HashMap<i64, usize>,
    pub did_execute_held_cache_write: bool,

    hold_next_query_result_for: Option<CacheGetter>,
    hold_next_cache_write_for: Option<CacheGetter>,
    hold_next_cache_update_for: Option<CacheGetter>,
    hold_next_show_query: bool,
    hold_title_writes_after_read: bool,
    pub held_work: Vec<HeldWork>,
    pub pending_events: Vec<VlcMlEvent>,
    pub notifications: Vec<LibraryNotification>,
}

/// Pure-Rust equivalent of `VLCLibraryModel` / `VLCLibraryModelTestQueryGate`.
#[derive(Debug, Clone)]
pub struct LibraryModel {
    core: Arc<Mutex<LibraryModelCore>>,
}

impl LibraryModel {
    pub fn new(library: Arc<Mutex<PersistedMediaLibrary>>, observe_events: bool) -> Self {
        static NEXT_MODEL_ID: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let model_id = NEXT_MODEL_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let core = Arc::new(Mutex::new(LibraryModelCore {
            model_id,
            library: Arc::clone(&library),
            filter_string: String::new(),
            sort_criteria: VlcMlSortingCriteria::Default,
            sort_descending: false,
            recent_media_limit: 20,
            recent_audio_media_limit: 20,
            observing_events: observe_events,
            throttle_interval: 0.0,
            cache_version: 1,
            next_token: 1,
            next_observer_id: 1,
            latest_tokens: HashMap::new(),
            latest_show_tokens: HashMap::new(),
            cached_audio_media: None,
            cached_video_media: None,
            cached_artists: None,
            cached_albums: None,
            cached_genres: None,
            cached_recent_media: None,
            cached_recent_audio_media: None,
            cached_history_media: None,
            cached_list_of_shows: None,
            cached_list_of_movies: None,
            cached_list_of_monitored_folders: None,
            folder_observers: Vec::new(),
            title_refcounts: BTreeMap::new(),
            cached_media_titles: None,
            episode_to_show: HashMap::new(),
            query_counts: HashMap::new(),
            show_list_query_count: 0,
            show_query_counts: HashMap::new(),
            did_execute_held_cache_write: false,
            hold_next_query_result_for: None,
            hold_next_cache_write_for: None,
            hold_next_cache_update_for: None,
            hold_next_show_query: false,
            hold_title_writes_after_read: false,
            held_work: Vec::new(),
            pending_events: Vec::new(),
            notifications: Vec::new(),
        }));
        if observe_events {
            if let Ok(mut lib) = library.lock() {
                lib.register_listener(Arc::clone(&core));
            }
        }
        Self { core }
    }

    pub fn application_will_terminate(&self) {
        let (model_id, lib) = {
            let mut core = self.core.lock().expect("model lock");
            core.observing_events = false;
            (core.model_id, Arc::clone(&core.library))
        };
        if let Ok(mut lib_guard) = lib.lock() {
            lib_guard.unregister_listener(model_id);
        };
    }

    pub fn notifications(&self) -> Vec<LibraryNotification> {
        self.core.lock().expect("model lock").notifications.clone()
    }

    pub fn clear_notifications(&self) {
        self.core.lock().expect("model lock").notifications.clear();
    }

    pub fn has_notification(&self, name: &str) -> bool {
        self.core
            .lock()
            .expect("model lock")
            .notifications
            .iter()
            .any(|n| n.name == name)
    }

    pub fn set_filter_string(&self, filter: &str) {
        let mut core = self.core.lock().expect("model lock");
        if core.filter_string != filter {
            core.filter_string = filter.to_string();
            Self::drop_caches_locked(&mut core);
        }
    }

    pub fn filter_string(&self) -> String {
        self.core.lock().expect("model lock").filter_string.clone()
    }

    pub fn sort_by_criteria(&self, criteria: VlcMlSortingCriteria, descending: bool) {
        let mut core = self.core.lock().expect("model lock");
        core.sort_criteria = criteria;
        core.sort_descending = descending;
        Self::drop_caches_locked(&mut core);
    }

    pub fn set_recent_media_limit(&self, limit: usize) {
        let mut core = self.core.lock().expect("model lock");
        core.recent_media_limit = limit;
        core.cached_recent_media = None;
    }

    pub fn set_recent_audio_media_limit(&self, limit: usize) {
        let mut core = self.core.lock().expect("model lock");
        core.recent_audio_media_limit = limit;
        core.cached_recent_audio_media = None;
    }

    pub fn drop_caches(&self) {
        let mut core = self.core.lock().expect("model lock");
        Self::drop_caches_locked(&mut core);
    }

    fn drop_caches_locked(core: &mut LibraryModelCore) {
        core.cache_version += 1;
        core.latest_tokens.clear();
        core.latest_show_tokens.clear();
        core.cached_audio_media = None;
        core.cached_video_media = None;
        core.cached_artists = None;
        core.cached_albums = None;
        core.cached_genres = None;
        core.cached_recent_media = None;
        core.cached_recent_audio_media = None;
        core.cached_history_media = None;
        core.cached_list_of_shows = None;
        core.cached_list_of_movies = None;
        core.cached_list_of_monitored_folders = None;
        core.cached_media_titles = None;
        core.title_refcounts.clear();
        core.notifications.push(LibraryNotification {
            name: VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED,
            object: NotificationObject::Model,
            on_main_thread: true,
        });
    }

    // --- Test query gates ---

    pub fn hold_next_query_result_for(&self, getter: CacheGetter) {
        self.core
            .lock()
            .expect("model lock")
            .hold_next_query_result_for = Some(getter);
    }

    pub fn hold_next_cache_write_for(&self, getter: CacheGetter) {
        self.core
            .lock()
            .expect("model lock")
            .hold_next_cache_write_for = Some(getter);
    }

    pub fn hold_next_cache_update_for(&self, getter: CacheGetter) {
        self.core
            .lock()
            .expect("model lock")
            .hold_next_cache_update_for = Some(getter);
    }

    pub fn hold_next_show_query(&self) {
        self.core.lock().expect("model lock").hold_next_show_query = true;
    }

    pub fn hold_writes_following_next_cache_read(&self) {
        self.core
            .lock()
            .expect("model lock")
            .hold_title_writes_after_read = true;
    }

    pub fn release_held_queries(&self) {
        let mut core = self.core.lock().expect("model lock");
        let work: Vec<_> = core.held_work.drain(..).collect();
        for item in work {
            match item {
                HeldWork::QueryResult {
                    getter,
                    token,
                    cache_version,
                    snapshot,
                } => {
                    Self::commit_snapshot_if_valid(&mut core, getter, token, cache_version, snapshot);
                }
                HeldWork::CacheWrite {
                    getter,
                    token,
                    cache_version,
                    snapshot,
                } => {
                    if Self::commit_snapshot_if_valid(
                        &mut core,
                        getter,
                        token,
                        cache_version,
                        snapshot,
                    ) {
                        core.did_execute_held_cache_write = true;
                    }
                }
                HeldWork::CacheUpdateBeforeToken { getter } => {
                    // Late token registration from a pre-drop background refresh:
                    // must NOT cancel or overwrite a newer post-drop token.
                    if !core.latest_tokens.contains_key(&getter) {
                        let tok = core.next_token;
                        core.next_token += 1;
                        core.latest_tokens.insert(getter, tok);
                    }
                }
                HeldWork::ShowQuery {
                    show_id,
                    token,
                    cache_version,
                    show,
                } => {
                    Self::commit_show_snapshot_if_valid(
                        &mut core,
                        show_id,
                        token,
                        cache_version,
                        show,
                    );
                }
                HeldWork::TitleCacheRead => {
                    core.hold_title_writes_after_read = false;
                }
            }
        }
    }

    pub fn release_cache_update_before_token(&self) {
        let mut core = self.core.lock().expect("model lock");
        let mut remaining = Vec::new();
        let held = std::mem::take(&mut core.held_work);
        for item in held {
            match item {
                HeldWork::CacheUpdateBeforeToken { getter } => {
                    // Register only if no newer post-drop request already owns the slot.
                    if !core.latest_tokens.contains_key(&getter) {
                        let tok = core.next_token;
                        core.next_token += 1;
                        core.latest_tokens.insert(getter, tok);
                    }
                }
                other => remaining.push(other),
            }
        }
        core.held_work = remaining;
    }

    pub fn did_execute_held_cache_write(&self) -> bool {
        self.core
            .lock()
            .expect("model lock")
            .did_execute_held_cache_write
    }

    pub fn query_count_for(&self, getter: CacheGetter) -> usize {
        *self
            .core
            .lock()
            .expect("model lock")
            .query_counts
            .get(&getter)
            .unwrap_or(&0)
    }

    pub fn show_list_query_count(&self) -> usize {
        self.core.lock().expect("model lock").show_list_query_count
    }

    pub fn show_query_count(&self, show_id: i64) -> Option<usize> {
        self.core
            .lock()
            .expect("model lock")
            .show_query_counts
            .get(&show_id)
            .copied()
    }

    // --- Cache loading & committing ---

    fn commit_snapshot_if_valid(
        core: &mut LibraryModelCore,
        getter: CacheGetter,
        token: u64,
        cache_version: u64,
        snapshot: CacheSnapshot,
    ) -> bool {
        if core.cache_version != cache_version {
            return false;
        }
        if core.latest_tokens.get(&getter) != Some(&token) {
            return false;
        }
        match (getter, snapshot) {
            (CacheGetter::CachedAudioMedia, CacheSnapshot::Media(v)) => {
                core.cached_audio_media = Some(v);
                Self::rebuild_titles_from_sources(core);
            }
            (CacheGetter::CachedVideoMedia, CacheSnapshot::Media(v)) => {
                core.cached_video_media = Some(v);
                Self::rebuild_titles_from_sources(core);
            }
            (CacheGetter::CachedArtists, CacheSnapshot::Artists(v)) => {
                core.cached_artists = Some(v);
            }
            (CacheGetter::CachedAlbums, CacheSnapshot::Albums(v)) => {
                core.cached_albums = Some(v);
            }
            (CacheGetter::CachedGenres, CacheSnapshot::Genres(v)) => {
                core.cached_genres = Some(v);
            }
            (CacheGetter::CachedRecentAudioMedia, CacheSnapshot::Media(v)) => {
                core.cached_recent_audio_media = Some(v);
            }
            (CacheGetter::CachedRecentMedia, CacheSnapshot::Media(v)) => {
                core.cached_recent_media = Some(v);
            }
            (CacheGetter::CachedHistoryMedia, CacheSnapshot::Media(v)) => {
                core.cached_history_media = Some(v);
            }
            (CacheGetter::CachedListOfMovies, CacheSnapshot::Movies(v)) => {
                core.cached_list_of_movies = Some(v);
            }
            (CacheGetter::CachedListOfShows, CacheSnapshot::Shows(v)) => {
                for show in &v {
                    for ep in &show.episodes {
                        core.episode_to_show.insert(ep.library_id, show.library_id);
                    }
                }
                core.cached_list_of_shows = Some(v);
            }
            (
                CacheGetter::CachedListOfMonitoredFolders,
                CacheSnapshot::MonitoredFolders(folders),
            ) => {
                let mut new_observers = Vec::with_capacity(folders.len());
                for folder in &folders {
                    let oid = core.next_observer_id;
                    core.next_observer_id += 1;
                    new_observers.push(VlcMediaLibraryFolderObserver {
                        observer_id: oid,
                        url: folder.mrl.clone(),
                    });
                }
                core.folder_observers = new_observers;
                core.cached_list_of_monitored_folders = Some(folders);
            }
            _ => return false,
        }
        core.notifications.push(LibraryNotification {
            name: getter.reset_notification(),
            object: NotificationObject::Model,
            on_main_thread: true,
        });
        true
    }

    fn execute_or_hold_cache_load(core: &mut LibraryModelCore, getter: CacheGetter) {
        if core.hold_next_cache_update_for == Some(getter) {
            core.hold_next_cache_update_for = None;
            core.held_work
                .push(HeldWork::CacheUpdateBeforeToken { getter });
            return;
        }
        let token = core.next_token;
        core.next_token += 1;
        core.latest_tokens.insert(getter, token);
        let cache_version = core.cache_version;
        *core.query_counts.entry(getter).or_insert(0) += 1;
        if getter == CacheGetter::CachedListOfShows {
            core.show_list_query_count += 1;
        }

        let snapshot = {
            let lib = core.library.lock().expect("library lock");
            match getter {
                CacheGetter::CachedAudioMedia => CacheSnapshot::Media(lib.list_audio_media(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                )),
                CacheGetter::CachedVideoMedia => CacheSnapshot::Media(lib.list_video_media(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                )),
                CacheGetter::CachedArtists => CacheSnapshot::Artists(lib.list_artists(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                )),
                CacheGetter::CachedAlbums => CacheSnapshot::Albums(lib.list_albums(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                    None,
                )),
                CacheGetter::CachedGenres => CacheSnapshot::Genres(lib.list_genres(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                )),
                CacheGetter::CachedRecentAudioMedia => CacheSnapshot::Media(
                    lib.list_recent_audio_media(&core.filter_string, core.recent_audio_media_limit),
                ),
                CacheGetter::CachedRecentMedia => CacheSnapshot::Media(
                    lib.list_recent_media(&core.filter_string, core.recent_media_limit),
                ),
                CacheGetter::CachedHistoryMedia => {
                    CacheSnapshot::Media(lib.list_global_history(&core.filter_string))
                }
                CacheGetter::CachedListOfMovies => {
                    CacheSnapshot::Movies(lib.list_movies(&core.filter_string))
                }
                CacheGetter::CachedListOfShows => {
                    CacheSnapshot::Shows(lib.list_shows(&core.filter_string))
                }
                CacheGetter::CachedListOfMonitoredFolders => {
                    CacheSnapshot::MonitoredFolders(lib.list_monitored_folders())
                }
            }
        };

        if core.hold_next_query_result_for == Some(getter) {
            core.hold_next_query_result_for = None;
            core.held_work.push(HeldWork::QueryResult {
                getter,
                token,
                cache_version,
                snapshot,
            });
            return;
        }
        if core.hold_next_cache_write_for == Some(getter) {
            core.hold_next_cache_write_for = None;
            core.held_work.push(HeldWork::CacheWrite {
                getter,
                token,
                cache_version,
                snapshot,
            });
            return;
        }

        Self::commit_snapshot_if_valid(core, getter, token, cache_version, snapshot);
    }

    pub fn refresh_cache_for(&self, getter: CacheGetter) {
        let mut core = self.core.lock().expect("model lock");
        Self::execute_or_hold_cache_load(&mut core, getter);
    }

    // --- Public getters & cold counts ---

    pub fn list_of_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_audio_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedAudioMedia);
        }
        core.cached_audio_media.clone().unwrap_or_default()
    }

    pub fn number_of_audio_media(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_audio_media {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedAudioMedia) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedAudioMedia);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_audio_media(&core.filter_string, core.sort_criteria, core.sort_descending)
            .len()
    }

    pub fn list_of_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_video_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedVideoMedia);
        }
        core.cached_video_media.clone().unwrap_or_default()
    }

    pub fn number_of_video_media(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_video_media {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedVideoMedia) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedVideoMedia);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_video_media(&core.filter_string, core.sort_criteria, core.sort_descending)
            .len()
    }

    pub fn list_of_artists(&self) -> Vec<VlcMediaLibraryArtist> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_artists.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedArtists);
        }
        core.cached_artists.clone().unwrap_or_default()
    }

    pub fn number_of_artists(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_artists {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedArtists) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedArtists);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_artists(&core.filter_string, core.sort_criteria, core.sort_descending)
            .len()
    }

    pub fn list_of_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_albums.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedAlbums);
        }
        core.cached_albums.clone().unwrap_or_default()
    }

    pub fn number_of_albums(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_albums {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedAlbums) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedAlbums);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_albums(
            &core.filter_string,
            core.sort_criteria,
            core.sort_descending,
            None,
        )
        .len()
    }

    pub fn list_of_genres(&self) -> Vec<VlcMediaLibraryGenre> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_genres.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedGenres);
        }
        core.cached_genres.clone().unwrap_or_default()
    }

    pub fn number_of_genres(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_genres {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedGenres) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedGenres);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_genres(&core.filter_string, core.sort_criteria, core.sort_descending)
            .len()
    }

    pub fn list_of_shows(&self) -> Vec<VlcMediaLibraryShow> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_list_of_shows.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedListOfShows);
        }
        core.cached_list_of_shows.clone().unwrap_or_default()
    }

    pub fn number_of_shows(&self) -> usize {
        self.list_of_shows().len()
    }

    pub fn list_of_movies(&self) -> Vec<VlcMediaLibraryMovie> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_list_of_movies.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedListOfMovies);
        }
        core.cached_list_of_movies.clone().unwrap_or_default()
    }

    pub fn number_of_movies(&self) -> usize {
        self.list_of_movies().len()
    }

    pub fn seed_movies_cache(&self, movies: Vec<VlcMediaLibraryMovie>) {
        let mut core = self.core.lock().expect("model lock");
        core.cached_list_of_movies = Some(movies);
    }

    pub fn seed_audio_and_video_caches(
        &self,
        audio: Vec<VlcMediaLibraryMediaItem>,
        video: Vec<VlcMediaLibraryMediaItem>,
    ) {
        let mut core = self.core.lock().expect("model lock");
        core.cached_audio_media = Some(audio);
        core.cached_video_media = Some(video);
        Self::rebuild_titles_from_sources(&mut core);
    }

    pub fn list_of_monitored_folders(&self) -> Vec<VlcMediaLibraryEntryPoint> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_list_of_monitored_folders.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedListOfMonitoredFolders);
        }
        core.cached_list_of_monitored_folders
            .clone()
            .unwrap_or_default()
    }

    pub fn cached_list_of_monitored_folders(&self) -> Option<Vec<VlcMediaLibraryEntryPoint>> {
        self.core
            .lock()
            .expect("model lock")
            .cached_list_of_monitored_folders
            .clone()
    }

    pub fn folder_observers(&self) -> Vec<VlcMediaLibraryFolderObserver> {
        self.core
            .lock()
            .expect("model lock")
            .folder_observers
            .clone()
    }

    pub fn list_of_recent_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_recent_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedRecentMedia);
        }
        core.cached_recent_media.clone().unwrap_or_default()
    }

    pub fn number_of_recent_media(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_recent_media {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedRecentMedia) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedRecentMedia);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_recent_media(&core.filter_string, core.recent_media_limit)
            .len()
    }

    pub fn list_of_recent_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_recent_audio_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedRecentAudioMedia);
        }
        core.cached_recent_audio_media.clone().unwrap_or_default()
    }

    pub fn number_of_recent_audio_media(&self) -> usize {
        let mut core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_recent_audio_media {
            return cached.len();
        }
        if core.hold_next_query_result_for == Some(CacheGetter::CachedRecentAudioMedia) {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedRecentAudioMedia);
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_recent_audio_media(&core.filter_string, core.recent_audio_media_limit)
            .len()
    }

    pub fn list_of_history_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_history_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedHistoryMedia);
        }
        core.cached_history_media.clone().unwrap_or_default()
    }

    pub fn number_of_history_media(&self) -> usize {
        let core = self.core.lock().expect("model lock");
        if let Some(ref cached) = core.cached_history_media {
            return cached.len();
        }
        let lib = core.library.lock().expect("library lock");
        lib.list_global_history(&core.filter_string).len()
    }

    pub fn list_of_most_played_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let core = self.core.lock().expect("model lock");
        let lib = core.library.lock().expect("library lock");
        lib.list_most_played_audio(&core.filter_string)
    }

    pub fn list_of_playlists_of_type(
        &self,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<VlcMediaLibraryPlaylist> {
        let core = self.core.lock().expect("model lock");
        let lib = core.library.lock().expect("library lock");
        lib.list_playlists(
            playlist_type,
            &core.filter_string,
            core.sort_criteria,
            core.sort_descending,
        )
    }

    pub fn number_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> usize {
        self.list_of_playlists_of_type(playlist_type).len()
    }

    pub fn list_albums_of_parent_type(
        &self,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Vec<VlcMediaLibraryAlbum> {
        let core = self.core.lock().expect("model lock");
        let lib = core.library.lock().expect("library lock");
        match parent_type {
            VlcMlParentType::Artist => lib.list_albums(
                &core.filter_string,
                core.sort_criteria,
                core.sort_descending,
                Some(parent_id),
            ),
            _ => Vec::new(),
        }
    }

    pub fn list_of_favorite_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.list_of_audio_media()
            .into_iter()
            .filter(|m| m.favorited)
            .collect()
    }

    pub fn number_of_favorite_audio_media(&self) -> usize {
        self.list_of_favorite_audio_media().len()
    }

    pub fn list_of_favorite_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.list_of_video_media()
            .into_iter()
            .filter(|m| m.favorited)
            .collect()
    }

    pub fn number_of_favorite_video_media(&self) -> usize {
        self.list_of_favorite_video_media().len()
    }

    pub fn list_of_favorite_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        self.list_of_albums()
            .into_iter()
            .filter(|a| a.favorited)
            .collect()
    }

    pub fn number_of_favorite_albums(&self) -> usize {
        self.list_of_favorite_albums().len()
    }

    pub fn list_of_favorite_artists(&self) -> Vec<VlcMediaLibraryArtist> {
        self.list_of_artists()
            .into_iter()
            .filter(|a| a.favorited)
            .collect()
    }

    pub fn number_of_favorite_artists(&self) -> usize {
        self.list_of_favorite_artists().len()
    }

    pub fn list_of_favorite_genres(&self) -> Vec<VlcMediaLibraryGenre> {
        self.list_of_genres()
            .into_iter()
            .filter(|g| g.favorited)
            .collect()
    }

    pub fn number_of_favorite_genres(&self) -> usize {
        self.list_of_favorite_genres().len()
    }

    pub fn list_of_library_items_of_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Option<Vec<LibraryItemValue>> {
        match parent_type {
            VlcMediaLibraryParentGroupType::Unknown => None,
            VlcMediaLibraryParentGroupType::AudioLibrary => Some(
                self.list_of_audio_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::VideoLibrary => Some(
                self.list_of_video_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::Artist => Some(
                self.list_of_artists()
                    .into_iter()
                    .map(LibraryItemValue::Artist)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::Album => Some(
                self.list_of_albums()
                    .into_iter()
                    .map(LibraryItemValue::Album)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::Genre => Some(
                self.list_of_genres()
                    .into_iter()
                    .map(LibraryItemValue::Genre)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::RecentVideos => Some(
                self.list_of_recent_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::RecentAudios => Some(
                self.list_of_recent_audio_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::MostPlayedAudios => Some(
                self.list_of_most_played_audio_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::FavoriteAudios => Some(
                self.list_of_favorite_audio_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect(),
            ),
            VlcMediaLibraryParentGroupType::AllFavorites => {
                let mut out: Vec<LibraryItemValue> = self
                    .list_of_favorite_audio_media()
                    .into_iter()
                    .map(LibraryItemValue::Media)
                    .collect();
                out.extend(
                    self.list_of_favorite_video_media()
                        .into_iter()
                        .map(LibraryItemValue::Media),
                );
                Some(out)
            }
        }
    }

    pub fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        match parent_type {
            VlcMediaLibraryParentGroupType::AudioLibrary => self.list_of_audio_media(),
            VlcMediaLibraryParentGroupType::VideoLibrary => self.list_of_video_media(),
            VlcMediaLibraryParentGroupType::Artist => self
                .list_of_artists()
                .into_iter()
                .flat_map(|a| a.media_items)
                .collect(),
            VlcMediaLibraryParentGroupType::Album => self
                .list_of_albums()
                .into_iter()
                .flat_map(|a| a.media_items)
                .collect(),
            VlcMediaLibraryParentGroupType::Genre => self
                .list_of_genres()
                .into_iter()
                .flat_map(|g| g.media_items)
                .collect(),
            VlcMediaLibraryParentGroupType::RecentVideos => self.list_of_recent_media(),
            VlcMediaLibraryParentGroupType::RecentAudios => self.list_of_recent_audio_media(),
            VlcMediaLibraryParentGroupType::MostPlayedAudios => {
                self.list_of_most_played_audio_media()
            }
            VlcMediaLibraryParentGroupType::FavoriteAudios => self.list_of_favorite_audio_media(),
            VlcMediaLibraryParentGroupType::AllFavorites => {
                let mut out = self.list_of_favorite_audio_media();
                out.extend(self.list_of_favorite_video_media());
                out
            }
            VlcMediaLibraryParentGroupType::Unknown => Vec::new(),
        }
    }

    // --- Media titles reference counting ---

    fn rebuild_titles_from_sources(core: &mut LibraryModelCore) {
        if core.cached_audio_media.is_none() || core.cached_video_media.is_none() {
            return;
        }
        if core.hold_title_writes_after_read {
            core.held_work.push(HeldWork::TitleCacheRead);
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        if let Some(ref audio) = core.cached_audio_media {
            for item in audio {
                *counts.entry(item.title.clone()).or_insert(0) += 1;
            }
        }
        if let Some(ref video) = core.cached_video_media {
            for item in video {
                *counts.entry(item.title.clone()).or_insert(0) += 1;
            }
        }
        core.title_refcounts = counts;
        Self::refresh_sorted_titles_vec(core);
    }

    fn refresh_sorted_titles_vec(core: &mut LibraryModelCore) {
        let mut titles: Vec<String> = core.title_refcounts.keys().cloned().collect();
        titles.sort_by(|a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        });
        core.cached_media_titles = Some(titles);
    }

    pub fn cached_media_titles(&self) -> Option<Vec<String>> {
        let mut core = self.core.lock().expect("model lock");
        if core.hold_title_writes_after_read {
            core.held_work.push(HeldWork::TitleCacheRead);
        }
        core.cached_media_titles.clone()
    }

    pub fn list_of_media_titles(&self) -> Vec<String> {
        let mut core = self.core.lock().expect("model lock");
        if core.cached_audio_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedAudioMedia);
        }
        if core.cached_video_media.is_none() {
            Self::execute_or_hold_cache_load(&mut core, CacheGetter::CachedVideoMedia);
        }
        if core.cached_media_titles.is_none() {
            Self::rebuild_titles_from_sources(&mut core);
        }
        core.cached_media_titles.clone().unwrap_or_default()
    }

    // --- Event handling ---

    pub fn process_pending_events(&self) {
        let events = {
            let mut core = self.core.lock().expect("model lock");
            std::mem::take(&mut core.pending_events)
        };
        for event in events {
            self.handle_event(&event);
        }
    }

    pub fn handle_event(&self, event: &VlcMlEvent) {
        let mut core = self.core.lock().expect("model lock");
        Self::handle_event_locked(&mut core, event);
    }

    fn handle_event_locked(core: &mut LibraryModelCore, event: &VlcMlEvent) {
        match event {
            VlcMlEvent::PlaylistAdded { playlist_id } => {
                let pl = core
                    .library
                    .lock()
                    .expect("library lock")
                    .playlist_by_id(*playlist_id);
                if let Some(pl) = pl {
                    core.notifications.push(LibraryNotification {
                        name: VLC_LIBRARY_MODEL_PLAYLIST_ADDED,
                        object: NotificationObject::Playlist(pl),
                        on_main_thread: true,
                    });
                }
            }
            VlcMlEvent::PlaylistUpdated { entity_id } => {
                let pl = core
                    .library
                    .lock()
                    .expect("library lock")
                    .playlist_by_id(*entity_id);
                if let Some(pl) = pl {
                    core.notifications.push(LibraryNotification {
                        name: VLC_LIBRARY_MODEL_PLAYLIST_UPDATED,
                        object: NotificationObject::Playlist(pl),
                        on_main_thread: true,
                    });
                }
            }
            VlcMlEvent::PlaylistDeleted { entity_id } => {
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_PLAYLIST_DELETED,
                    object: NotificationObject::Id(*entity_id),
                    on_main_thread: true,
                });
            }
            VlcMlEvent::FavoritesChanged => {
                for name in [
                    VLC_LIBRARY_MODEL_FAVORITE_AUDIO_MEDIA_LIST_RESET,
                    VLC_LIBRARY_MODEL_FAVORITE_VIDEO_MEDIA_LIST_RESET,
                    VLC_LIBRARY_MODEL_FAVORITE_ALBUMS_LIST_RESET,
                    VLC_LIBRARY_MODEL_FAVORITE_ARTISTS_LIST_RESET,
                    VLC_LIBRARY_MODEL_FAVORITE_GENRES_LIST_RESET,
                ] {
                    core.notifications.push(LibraryNotification {
                        name,
                        object: NotificationObject::Model,
                        on_main_thread: true,
                    });
                }
            }
            VlcMlEvent::HistoryChanged { history_type: _ } => {
                if core.cached_history_media.is_some() {
                    Self::execute_or_hold_cache_load(core, CacheGetter::CachedHistoryMedia);
                }
                if core.cached_recent_media.is_some() {
                    Self::execute_or_hold_cache_load(core, CacheGetter::CachedRecentMedia);
                }
                if core.cached_recent_audio_media.is_some() {
                    Self::execute_or_hold_cache_load(core, CacheGetter::CachedRecentAudioMedia);
                }
            }
            VlcMlEvent::MediaAdded { media_id } => {
                let item = core
                    .library
                    .lock()
                    .expect("library lock")
                    .media_item(*media_id);
                if let Some(item) = item {
                    if item.last_played_date > 0 && core.cached_history_media.is_some() {
                        Self::execute_or_hold_cache_load(core, CacheGetter::CachedHistoryMedia);
                    }
                }
            }
            VlcMlEvent::MediaUpdated { entity_id } => {
                let item = core
                    .library
                    .lock()
                    .expect("library lock")
                    .media_item(*entity_id);
                if let Some(item) = item {
                    core.notifications.push(LibraryNotification {
                        name: VLC_LIBRARY_MODEL_MEDIA_ITEM_UPDATED,
                        object: NotificationObject::Media(item.clone()),
                        on_main_thread: true,
                    });
                    match item.media_type {
                        VlcMlMediaType::Audio => {
                            if let Some(ref mut audio) = core.cached_audio_media {
                                if let Some(slot) =
                                    audio.iter_mut().find(|m| m.library_id == item.library_id)
                                {
                                    let title_changed = slot.title != item.title;
                                    *slot = item.clone();
                                    if title_changed {
                                        Self::rebuild_titles_from_sources(core);
                                        core.notifications.push(LibraryNotification {
                                            name: VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
                                            object: NotificationObject::Model,
                                            on_main_thread: true,
                                        });
                                    }
                                }
                            }
                            core.notifications.push(LibraryNotification {
                                name: VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
                                object: NotificationObject::Media(item.clone()),
                                on_main_thread: true,
                            });
                        }
                        VlcMlMediaType::Video => {
                            if let Some(ref mut video) = core.cached_video_media {
                                if let Some(slot) =
                                    video.iter_mut().find(|m| m.library_id == item.library_id)
                                {
                                    let title_changed = slot.title != item.title;
                                    *slot = item.clone();
                                    if title_changed {
                                        Self::rebuild_titles_from_sources(core);
                                        core.notifications.push(LibraryNotification {
                                            name: VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
                                            object: NotificationObject::Model,
                                            on_main_thread: true,
                                        });
                                    }
                                }
                            }
                            core.notifications.push(LibraryNotification {
                                name: VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
                                object: NotificationObject::Media(item.clone()),
                                on_main_thread: true,
                            });
                        }
                        _ => {}
                    }
                    // If this media belongs to a tracked show, perform targeted show refresh.
                    let show_id = if item.show_id > 0 {
                        Some(item.show_id)
                    } else {
                        core.episode_to_show.get(&item.library_id).copied()
                    };
                    if let Some(sid) = show_id {
                        if core.cached_list_of_shows.is_some() {
                            Self::refresh_targeted_show(core, sid);
                        }
                    }
                    // Only reload history if the item is currently played or was in history.
                    if let Some(ref history) = core.cached_history_media {
                        let was_in_history =
                            history.iter().any(|h| h.library_id == item.library_id);
                        if item.last_played_date > 0 || was_in_history {
                            Self::execute_or_hold_cache_load(core, CacheGetter::CachedHistoryMedia);
                        }
                    }
                    if let Some(ref recent_audio) = core.cached_recent_audio_media {
                        let was_in_recent =
                            recent_audio.iter().any(|r| r.library_id == item.library_id);
                        if item.media_type == VlcMlMediaType::Audio
                            && (item.last_played_date > 0 || was_in_recent)
                        {
                            Self::execute_or_hold_cache_load(
                                core,
                                CacheGetter::CachedRecentAudioMedia,
                            );
                        }
                    }
                }
            }
            VlcMlEvent::MediaDeleted { entity_id } => {
                let mut found_cached = false;
                if let Some(ref mut audio) = core.cached_audio_media {
                    if let Some(pos) = audio.iter().position(|m| m.library_id == *entity_id) {
                        let removed = audio.remove(pos);
                        found_cached = true;
                        Self::rebuild_titles_from_sources(core);
                        core.notifications.push(LibraryNotification {
                            name: VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
                            object: NotificationObject::Media(removed),
                            on_main_thread: true,
                        });
                    }
                }
                if let Some(ref mut video) = core.cached_video_media {
                    if let Some(pos) = video.iter().position(|m| m.library_id == *entity_id) {
                        video.remove(pos);
                        found_cached = true;
                        Self::rebuild_titles_from_sources(core);
                    }
                }
                if let Some(ref mut recent_audio) = core.cached_recent_audio_media {
                    if let Some(pos) = recent_audio.iter().position(|m| m.library_id == *entity_id)
                    {
                        let removed = recent_audio.remove(pos);
                        found_cached = true;
                        core.notifications.push(LibraryNotification {
                            name: VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
                            object: NotificationObject::Media(removed),
                            on_main_thread: true,
                        });
                    }
                }
                if let Some(ref mut recent) = core.cached_recent_media {
                    if let Some(pos) = recent.iter().position(|m| m.library_id == *entity_id) {
                        let removed = recent.remove(pos);
                        found_cached = true;
                        core.notifications.push(LibraryNotification {
                            name: VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
                            object: NotificationObject::Media(removed),
                            on_main_thread: true,
                        });
                    }
                }
                if let Some(ref history) = core.cached_history_media {
                    if history.iter().any(|m| m.library_id == *entity_id) {
                        found_cached = true;
                        Self::execute_or_hold_cache_load(core, CacheGetter::CachedHistoryMedia);
                    }
                }
                if let Some(show_id) = core.episode_to_show.remove(entity_id) {
                    if core.cached_list_of_shows.is_some() {
                        Self::refresh_targeted_show(core, show_id);
                        found_cached = true;
                    }
                }
                if !found_cached {
                    core.notifications.push(LibraryNotification {
                        name: VLC_LIBRARY_MODEL_MEDIA_ITEM_DELETED,
                        object: NotificationObject::Id(*entity_id),
                        on_main_thread: true,
                    });
                }
            }
            VlcMlEvent::ArtistUpdated { entity_id } => {
                Self::handle_artist_updated(core, *entity_id);
            }
            VlcMlEvent::AlbumUpdated { entity_id } => {
                Self::handle_album_updated(core, *entity_id);
            }
            VlcMlEvent::GenreUpdated { entity_id } => {
                Self::handle_genre_updated(core, *entity_id);
            }
            VlcMlEvent::ShowUpdated { entity_id } => {
                Self::refresh_targeted_show(core, *entity_id);
            }
            VlcMlEvent::MovieUpdated { entity_id: _ } => {
                if core.cached_list_of_movies.is_some() {
                    Self::execute_or_hold_cache_load(core, CacheGetter::CachedListOfMovies);
                }
            }
        }
    }

    fn handle_artist_updated(core: &mut LibraryModelCore, artist_id: i64) {
        let Some(ref mut cached) = core.cached_artists else {
            return;
        };
        let (persisted, expected_list) = {
            let lib = core.library.lock().expect("library lock");
            (
                lib.artist_by_id(artist_id),
                lib.list_artists(&core.filter_string, core.sort_criteria, core.sort_descending),
            )
        };
        let cached_ids: Vec<i64> = cached.iter().map(|a| a.library_id).collect();
        let expected_ids: Vec<i64> = expected_list.iter().map(|a| a.library_id).collect();
        if cached_ids != expected_ids {
            Self::execute_or_hold_cache_load(core, CacheGetter::CachedArtists);
        } else if let Some(updated) = persisted {
            if let Some(slot) = cached.iter_mut().find(|a| a.library_id == artist_id) {
                *slot = updated.clone();
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_ARTIST_UPDATED,
                    object: NotificationObject::Artist(updated),
                    on_main_thread: true,
                });
            }
        }
    }

    fn handle_album_updated(core: &mut LibraryModelCore, album_id: i64) {
        let Some(ref mut cached) = core.cached_albums else {
            return;
        };
        let (persisted, expected_list) = {
            let lib = core.library.lock().expect("library lock");
            (
                lib.album_by_id(album_id),
                lib.list_albums(
                    &core.filter_string,
                    core.sort_criteria,
                    core.sort_descending,
                    None,
                ),
            )
        };
        let cached_ids: Vec<i64> = cached.iter().map(|a| a.library_id).collect();
        let expected_ids: Vec<i64> = expected_list.iter().map(|a| a.library_id).collect();
        if cached_ids != expected_ids {
            Self::execute_or_hold_cache_load(core, CacheGetter::CachedAlbums);
        } else if let Some(updated) = persisted {
            if let Some(slot) = cached.iter_mut().find(|a| a.library_id == album_id) {
                *slot = updated.clone();
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_ALBUM_UPDATED,
                    object: NotificationObject::Album(updated),
                    on_main_thread: true,
                });
            }
        }
    }

    fn handle_genre_updated(core: &mut LibraryModelCore, genre_id: i64) {
        let Some(ref mut cached) = core.cached_genres else {
            return;
        };
        let persisted = core
            .library
            .lock()
            .expect("library lock")
            .genre_by_id(genre_id);
        if let Some(updated) = persisted {
            if let Some(slot) = cached.iter_mut().find(|g| g.library_id == genre_id) {
                *slot = updated.clone();
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_GENRE_UPDATED,
                    object: NotificationObject::Genre(updated),
                    on_main_thread: true,
                });
            }
        }
    }

    fn commit_show_snapshot_if_valid(
        core: &mut LibraryModelCore,
        show_id: i64,
        token: u64,
        cache_version: u64,
        show_opt: Option<VlcMediaLibraryShow>,
    ) -> bool {
        if core.cache_version != cache_version {
            return false;
        }
        if core.latest_show_tokens.get(&show_id) != Some(&token) {
            return false;
        }
        // Also reject if the full show list was replaced after this targeted query started.
        if let Some(&full_token) = core.latest_tokens.get(&CacheGetter::CachedListOfShows) {
            if full_token > token {
                return false;
            }
        }
        let Some(ref mut shows) = core.cached_list_of_shows else {
            return false;
        };
        match show_opt {
            Some(show) if show.episode_count > 0 => {
                if let Some(slot) = shows.iter_mut().find(|s| s.library_id == show_id) {
                    *slot = show.clone();
                } else {
                    shows.push(show.clone());
                }
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_SHOW_UPDATED,
                    object: NotificationObject::Show(show),
                    on_main_thread: true,
                });
                true
            }
            _ => {
                shows.retain(|s| s.library_id != show_id);
                core.notifications.push(LibraryNotification {
                    name: VLC_LIBRARY_MODEL_SHOW_DELETED,
                    object: NotificationObject::Id(show_id),
                    on_main_thread: true,
                });
                true
            }
        }
    }

    fn refresh_targeted_show(core: &mut LibraryModelCore, show_id: i64) {
        let token = core.next_token;
        core.next_token += 1;
        core.latest_show_tokens.insert(show_id, token);
        let cache_version = core.cache_version;
        *core.show_query_counts.entry(show_id).or_insert(0) += 1;

        let show = core
            .library
            .lock()
            .expect("library lock")
            .show_by_id(show_id);

        if core.hold_next_show_query {
            core.hold_next_show_query = false;
            core.held_work.push(HeldWork::ShowQuery {
                show_id,
                token,
                cache_version,
                show,
            });
            return;
        }
        Self::commit_show_snapshot_if_valid(core, show_id, token, cache_version, show);
    }
}

/// Selective-refresh overlap fixture (`VLCLibraryModelTestOverlapFixture`).
#[derive(Debug)]
pub struct LibraryModelTestOverlapFixture {
    pub kind: VlcLibraryModelTestCacheKind,
    pub library: Arc<Mutex<PersistedMediaLibrary>>,
    pub model: LibraryModel,
    pub cache_getter: CacheGetter,
    pub changed_id: i64,
    pub pending_id: i64,
}

impl LibraryModelTestOverlapFixture {
    pub fn new(
        kind: VlcLibraryModelTestCacheKind,
        library: Arc<Mutex<PersistedMediaLibrary>>,
    ) -> Self {
        let (cache_getter, changed_id, pending_id) = {
            let mut lib = library.lock().expect("library lock");
            match kind {
                VlcLibraryModelTestCacheKind::ArtistCache => {
                    let a1 = lib.create_artist("Overlap Artist 1");
                    let a2 = lib.create_artist("Overlap Artist 2");
                    let alb1 = lib.create_album("Overlap Album 1", a1);
                    let alb2 = lib.create_album("Overlap Album 2", a2);
                    let g = lib.create_genre("Overlap Genre");
                    lib.create_audio_track("Artist1 Track1", a1, alb1, g);
                    lib.create_audio_track("Artist1 Track2", a1, alb1, g);
                    lib.create_audio_track("Artist2 Track1", a2, alb2, g);
                    (CacheGetter::CachedArtists, a1, a2)
                }
                VlcLibraryModelTestCacheKind::AlbumCache => {
                    let a = lib.create_artist("Album Overlap Artist");
                    let alb1 = lib.create_album("Overlap Album A", a);
                    let alb2 = lib.create_album("Overlap Album B", a);
                    let g = lib.create_genre("Overlap Genre");
                    lib.create_audio_track("AlbumA Track1", a, alb1, g);
                    lib.create_audio_track("AlbumA Track2", a, alb1, g);
                    lib.create_audio_track("AlbumB Track1", a, alb2, g);
                    (CacheGetter::CachedAlbums, alb1, alb2)
                }
                VlcLibraryModelTestCacheKind::GenreCache => {
                    let a = lib.create_artist("Genre Overlap Artist");
                    let alb = lib.create_album("Genre Overlap Album", a);
                    let g1 = lib.create_genre("Overlap Genre 1");
                    let g2 = lib.create_genre("Overlap Genre 2");
                    lib.create_audio_track("Genre1 Track1", a, alb, g1);
                    lib.create_audio_track("Genre1 Track2", a, alb, g1);
                    lib.create_audio_track("Genre2 Track1", a, alb, g2);
                    (CacheGetter::CachedGenres, g1, g2)
                }
                VlcLibraryModelTestCacheKind::MovieCache => {
                    let m1 = lib.create_movie("Overlap Movie 1", "Summary 1");
                    let m2 = lib.create_movie("Overlap Movie 2", "Summary 2");
                    (CacheGetter::CachedListOfMovies, m1, m2)
                }
            }
        };
        let model = LibraryModel::new(Arc::clone(&library), false);
        Self {
            kind,
            library,
            model,
            cache_getter,
            changed_id,
            pending_id,
        }
    }

    pub fn changed_media_ids(&self) -> Vec<i64> {
        let lib = self.library.lock().expect("library lock");
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => lib
                .media
                .values()
                .filter(|m| m.artist_id == self.changed_id)
                .map(|m| m.library_id)
                .collect(),
            VlcLibraryModelTestCacheKind::AlbumCache => lib
                .media
                .values()
                .filter(|m| m.album_id == self.changed_id)
                .map(|m| m.library_id)
                .collect(),
            VlcLibraryModelTestCacheKind::GenreCache => lib
                .media
                .values()
                .filter(|m| m.genre_id == self.changed_id)
                .map(|m| m.library_id)
                .collect(),
            VlcLibraryModelTestCacheKind::MovieCache => vec![self.changed_id],
        }
    }

    pub fn deliver_update_event(&self) {
        let event = match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => VlcMlEvent::ArtistUpdated {
                entity_id: self.changed_id,
            },
            VlcLibraryModelTestCacheKind::AlbumCache => VlcMlEvent::AlbumUpdated {
                entity_id: self.changed_id,
            },
            VlcLibraryModelTestCacheKind::GenreCache => VlcMlEvent::GenreUpdated {
                entity_id: self.changed_id,
            },
            VlcLibraryModelTestCacheKind::MovieCache => VlcMlEvent::MovieUpdated {
                entity_id: self.changed_id,
            },
        };
        self.model.handle_event(&event);
    }
}

/// Helper functions matching `VLCLibraryModelPersistedTestCase`.
pub fn library_ids_for_items<T: VlcMediaLibraryItem>(items: &[T]) -> Vec<i64> {
    items.iter().map(|i| i.library_id()).collect()
}

pub fn item_with_id<T: VlcMediaLibraryItem>(library_id: i64, items: &[T]) -> Option<&T> {
    items.iter().find(|i| i.library_id() == library_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_library() -> Arc<Mutex<PersistedMediaLibrary>> {
        let mut lib = PersistedMediaLibrary::new();
        lib.prepare_factory_fixtures().expect("factory fixtures");
        lib.prepare_movie_fixture().expect("movie fixture");
        Arc::new(Mutex::new(lib))
    }

    #[test]
    fn test_query_filtering_sorting_and_parent_groups() {
        let library = setup_library();
        let model = LibraryModel::new(Arc::clone(&library), false);
        let ids = library.lock().expect("lock").ids;

        // Audio/video/show/movie/monitored folder filtering
        model.set_filter_string("Factory Track");
        let audio = model.list_of_audio_media();
        assert_eq!(audio.len(), 1);
        assert_eq!(audio[0].display_string(), "Factory Track");
        assert_eq!(model.number_of_audio_media(), 1);

        model.set_filter_string("No Matching Fixture Media");
        assert!(model.list_of_audio_media().is_empty());
        assert!(model.list_of_video_media().is_empty());

        model.set_filter_string("Factory Show");
        let video = model.list_of_video_media();
        assert_eq!(video.len(), 1);
        assert_eq!(model.number_of_video_media(), 1);

        model.set_filter_string("Factory");
        let shows = model.list_of_shows();
        assert_eq!(shows.len(), 1);
        assert_eq!(shows[0].library_id, ids.factory_show_id);
        let movies = model.list_of_movies();
        assert_eq!(movies.len(), 1);
        assert_eq!(movies[0].library_id, ids.factory_movie_media_id);
        assert!(!model.list_of_monitored_folders().is_empty());

        // Rating sorting places unrated items last in both directions.
        {
            let mut lib = library.lock().expect("lock");
            lib.set_media_rating(ids.sorting_audio_alpha_media_id, Some(5))
                .expect("rating");
            lib.set_media_rating(ids.sorting_audio_zulu_media_id, Some(1))
                .expect("rating");
        }
        model.set_filter_string("");
        model.sort_by_criteria(VlcMlSortingCriteria::Rating, false);
        assert_eq!(
            library_ids_for_items(&model.list_of_audio_media()),
            vec![
                ids.sorting_audio_zulu_media_id,
                ids.sorting_audio_alpha_media_id,
                ids.factory_audio_media_id
            ]
        );
        model.sort_by_criteria(VlcMlSortingCriteria::Rating, true);
        assert_eq!(
            library_ids_for_items(&model.list_of_audio_media()),
            vec![
                ids.sorting_audio_alpha_media_id,
                ids.sorting_audio_zulu_media_id,
                ids.factory_audio_media_id
            ]
        );

        // Playlists fall back to alphabetical order for unsupported duration sorting.
        {
            let mut lib = library.lock().expect("lock");
            let short_id = lib.create_playlist();
            let long_id = lib.create_playlist();
            lib.rename_playlist(short_id, "Dur Short").expect("rename");
            lib.rename_playlist(long_id, "Dur Long").expect("rename");
            lib.append_media_to_playlist(short_id, &[ids.factory_audio_media_id]);
            lib.append_media_to_playlist(
                long_id,
                &[ids.factory_audio_media_id, ids.factory_audio_media_id],
            );
        }
        model.set_filter_string("Dur");
        model.sort_by_criteria(VlcMlSortingCriteria::Duration, false);
        let asc_pl = model.list_of_playlists_of_type(VlcMlPlaylistType::All);
        assert_eq!(asc_pl[0].display_string(), "Dur Long");
        assert_eq!(asc_pl[1].display_string(), "Dur Short");
        model.sort_by_criteria(VlcMlSortingCriteria::Duration, true);
        let desc_pl = model.list_of_playlists_of_type(VlcMlPlaylistType::All);
        assert_eq!(desc_pl[0].display_string(), "Dur Short");
        assert_eq!(desc_pl[1].display_string(), "Dur Long");

        // Parent groups
        assert!(model
            .list_of_library_items_of_parent_type(VlcMediaLibraryParentGroupType::Unknown)
            .is_none());
        model.set_filter_string("Factory Track");
        let audio_parent = model
            .list_of_library_items_of_parent_type(VlcMediaLibraryParentGroupType::AudioLibrary)
            .expect("audio parent");
        assert_eq!(audio_parent.len(), 1);
        assert_eq!(audio_parent[0].library_id(), ids.factory_audio_media_id);
        assert_eq!(
            library_ids_for_items(
                &model.list_of_media_items_for_parent_type(VlcMediaLibraryParentGroupType::AudioLibrary)
            ),
            vec![ids.factory_audio_media_id]
        );

        model.set_filter_string("Factory Show");
        let video_parent = model
            .list_of_library_items_of_parent_type(VlcMediaLibraryParentGroupType::VideoLibrary)
            .expect("video parent");
        assert_eq!(video_parent.len(), 1);
        assert_eq!(video_parent[0].library_id(), ids.factory_video_media_id);
        assert_eq!(
            library_ids_for_items(
                &model.list_of_media_items_for_parent_type(VlcMediaLibraryParentGroupType::VideoLibrary)
            ),
            vec![ids.factory_video_media_id]
        );

        // Favorite audio & video media filtering
        model.set_filter_string("");
        let fav_audio_events = library
            .lock()
            .expect("lock")
            .set_media_favorite(ids.factory_audio_media_id, true)
            .expect("favorite audio");
        let fav_video_events = library
            .lock()
            .expect("lock")
            .set_media_favorite(ids.factory_video_media_id, true)
            .expect("favorite video");
        for ev in fav_audio_events.iter().chain(fav_video_events.iter()) {
            model.handle_event(ev);
        }
        assert_eq!(
            library_ids_for_items(&model.list_of_favorite_audio_media()),
            vec![ids.factory_audio_media_id]
        );
        assert_eq!(model.number_of_favorite_audio_media(), 1);
        assert_eq!(
            library_ids_for_items(&model.list_of_favorite_video_media()),
            vec![ids.factory_video_media_id]
        );
        assert_eq!(model.number_of_favorite_video_media(), 1);
        assert_eq!(
            library_ids_for_items(
                &model.list_of_media_items_for_parent_type(VlcMediaLibraryParentGroupType::AllFavorites)
            ),
            vec![ids.factory_audio_media_id, ids.factory_video_media_id]
        );
    }

    #[test]
    fn test_events_cold_counts_recents_and_monitored_folders() {
        let library = setup_library();
        let model = LibraryModel::new(Arc::clone(&library), true);
        let ids = library.lock().expect("lock").ids;

        // Playlist add / rename / delete events
        let (pl_id, added_ev) = library
            .lock()
            .expect("lock")
            .create_named_playlist("Native added playlist");
        model.handle_event(&added_ev);
        assert!(model.has_notification(VLC_LIBRARY_MODEL_PLAYLIST_ADDED));

        let rename_ev = library
            .lock()
            .expect("lock")
            .rename_playlist(pl_id, "Native renamed playlist")
            .expect("rename");
        model.handle_event(&rename_ev);
        assert!(model.has_notification(VLC_LIBRARY_MODEL_PLAYLIST_UPDATED));

        let del_ev = library
            .lock()
            .expect("lock")
            .delete_playlist(pl_id)
            .expect("delete");
        model.handle_event(&del_ev);
        assert!(model.has_notification(VLC_LIBRARY_MODEL_PLAYLIST_DELETED));

        // Cold count uses active filter even when query result write is held.
        model.refresh_cache_for(CacheGetter::CachedAudioMedia);
        assert_eq!(model.list_of_audio_media().len(), 3);
        model.set_filter_string("Factory Track");
        model.hold_next_query_result_for(CacheGetter::CachedAudioMedia);
        assert_eq!(model.number_of_audio_media(), 1);
        model.release_held_queries();
        assert_eq!(model.list_of_audio_media().len(), 1);

        // Monitored folder refresh survives filter change before token registration.
        model.set_filter_string("");
        let initial_folders = model.list_of_monitored_folders();
        let initial_observers = model.folder_observers();
        assert!(!initial_folders.is_empty());
        assert_eq!(initial_observers.len(), initial_folders.len());

        model.hold_next_cache_update_for(CacheGetter::CachedListOfMonitoredFolders);
        model.refresh_cache_for(CacheGetter::CachedListOfMonitoredFolders);
        model.set_filter_string("Folder refresh overlap");
        model.hold_next_query_result_for(CacheGetter::CachedListOfMonitoredFolders);
        let _ = model.list_of_monitored_folders();
        assert!(model.cached_list_of_monitored_folders().is_none());
        model.release_cache_update_before_token();
        model.release_held_queries();
        assert_eq!(
            model
                .cached_list_of_monitored_folders()
                .expect("reloaded folders"),
            initial_folders
        );

        // Dropping caches rejects stale queued monitored-folder write.
        let observers_before = model.folder_observers();
        model.hold_next_cache_write_for(CacheGetter::CachedListOfMonitoredFolders);
        model.refresh_cache_for(CacheGetter::CachedListOfMonitoredFolders);
        model.drop_caches();
        model.release_held_queries();
        assert!(model.cached_list_of_monitored_folders().is_none());
        assert!(!model.did_execute_held_cache_write());
        assert_eq!(model.folder_observers(), observers_before);

        // Most played audio ranks only audio tracks by play count.
        {
            let mut lib = library.lock().expect("lock");
            lib.clear_history(VlcMlHistoryType::Global);
            lib.set_media_played(ids.factory_audio_media_id, true)
                .expect("play");
            lib.set_media_played(ids.factory_audio_media_id, true)
                .expect("play");
            lib.set_media_played(ids.sorting_audio_alpha_media_id, true)
                .expect("play");
            for _ in 0..3 {
                lib.set_media_played(ids.factory_video_media_id, true)
                    .expect("play");
            }
        }
        model.set_filter_string("");
        assert_eq!(
            library_ids_for_items(&model.list_of_most_played_audio_media()),
            vec![
                ids.factory_audio_media_id,
                ids.sorting_audio_alpha_media_id
            ]
        );
        model.application_will_terminate();
    }

    #[test]
    fn test_selective_refresh_and_show_updates() {
        let library = setup_library();

        // Artist availability restores item
        let artist_fix = LibraryModelTestOverlapFixture::new(
            VlcLibraryModelTestCacheKind::ArtistCache,
            Arc::clone(&library),
        );
        artist_fix
            .model
            .sort_by_criteria(VlcMlSortingCriteria::Alpha, false);
        let media_ids = artist_fix.changed_media_ids();
        for &id in &media_ids {
            library.lock().expect("lock").set_media_present(id, false);
        }
        let cached = artist_fix.model.list_of_artists();
        assert!(item_with_id(artist_fix.changed_id, &cached).is_none());
        for &id in &media_ids {
            library.lock().expect("lock").set_media_present(id, true);
        }
        artist_fix.deliver_update_event();
        let restored = artist_fix.model.list_of_artists();
        let restored_item = item_with_id(artist_fix.changed_id, &restored).expect("restored");
        assert_eq!(restored_item.number_of_present_tracks, media_ids.len() as u32);

        // Track transfer reorders album cache
        let album_fix = LibraryModelTestOverlapFixture::new(
            VlcLibraryModelTestCacheKind::AlbumCache,
            Arc::clone(&library),
        );
        album_fix
            .model
            .sort_by_criteria(VlcMlSortingCriteria::TrackNumber, false);
        let before = library_ids_for_items(&album_fix.model.list_of_albums());
        let moved_track = album_fix.changed_media_ids()[0];
        assert!(library
            .lock()
            .expect("lock")
            .move_media_to_album(moved_track, album_fix.pending_id));
        album_fix.deliver_update_event();
        let after = library_ids_for_items(&album_fix.model.list_of_albums());
        assert_ne!(before, after);

        // Show targeted refresh, coalescing, final-episode removal & cleared subtype
        let show_model = LibraryModel::new(Arc::clone(&library), false);
        let show_id = {
            let mut lib = library.lock().expect("lock");
            lib.create_scanned_show_episode("Coalesced Show");
            lib.create_scanned_show_episode("Coalesced Show");
            lib.create_scanned_show_episode("Coalesced Show")
        };
        let shows = show_model.list_of_shows();
        let full_queries_before = show_model.show_list_query_count();
        let show = item_with_id(show_id, &shows).expect("show").clone();
        assert_eq!(show.episode_count, 3);

        // Hold first targeted refresh, delete second episode, release => coalesced to 1 episode
        show_model.hold_next_show_query();
        let ep0 = show.episodes[0].library_id;
        let ep1 = show.episodes[1].library_id;
        let ep2 = show.episodes[2].library_id;

        let ev0 = library.lock().expect("lock").remove_media(ep0).expect("rm");
        show_model.handle_event(&ev0);
        assert_eq!(
            item_with_id(show_id, &show_model.list_of_shows())
                .expect("still 3")
                .episode_count,
            3
        );
        let ev1 = library.lock().expect("lock").remove_media(ep1).expect("rm");
        show_model.handle_event(&ev1);
        show_model.release_held_queries();
        assert_eq!(
            item_with_id(show_id, &show_model.list_of_shows())
                .expect("updated to 1")
                .episode_count,
            1
        );
        assert_eq!(show_model.show_list_query_count(), full_queries_before);
        assert_eq!(show_model.show_query_count(show_id), Some(2));

        // Clear episode subtype, update, then delete final episode => show removed
        assert!(library.lock().expect("lock").clear_episode_subtype(ep2));
        show_model.handle_event(&VlcMlEvent::MediaUpdated { entity_id: ep2 });
        let ev2 = library.lock().expect("lock").remove_media(ep2).expect("rm");
        show_model.handle_event(&ev2);
        assert!(item_with_id(show_id, &show_model.list_of_shows()).is_none());
        assert!(show_model.has_notification(VLC_LIBRARY_MODEL_SHOW_DELETED));
    }

    #[test]
    fn test_history_integration_and_stale_fetch_rejection() {
        let library = setup_library();
        let ids = library.lock().expect("lock").ids;
        let stream_id = {
            let mut lib = library.lock().expect("lock");
            lib.clear_history(VlcMlHistoryType::Global);
            let sid = lib.create_external_media(
                "https://example.invalid/history-stream",
                VlcMlMediaType::Stream,
            );
            for (idx, id) in [
                ids.factory_audio_media_id,
                ids.factory_video_media_id,
                sid,
            ]
            .into_iter()
            .enumerate()
            {
                lib.set_media_played(id, true).expect("played");
                assert!(lib.set_media_last_played_date(id, 1000 + idx as i64 * 1000));
            }
            sid
        };
        let expected_ids = vec![
            stream_id,
            ids.factory_video_media_id,
            ids.factory_audio_media_id,
        ];
        let model = LibraryModel::new(Arc::clone(&library), false);
        model.set_recent_media_limit(1);
        model.set_recent_audio_media_limit(1);
        model.sort_by_criteria(VlcMlSortingCriteria::Alpha, false);

        assert_eq!(library_ids_for_items(&model.list_of_history_media()), expected_ids);
        assert_eq!(model.number_of_history_media(), 3);

        // Unplayed media events do not reload history
        let queries_before = model.query_count_for(CacheGetter::CachedHistoryMedia);
        let unplayed_id = library.lock().expect("lock").create_external_media(
            "https://example.invalid/unplayed-stream",
            VlcMlMediaType::Stream,
        );
        model.handle_event(&VlcMlEvent::MediaAdded {
            media_id: unplayed_id,
        });
        library
            .lock()
            .expect("lock")
            .rename_media(unplayed_id, "Unplayed stream title");
        model.handle_event(&VlcMlEvent::MediaUpdated {
            entity_id: unplayed_id,
        });
        let rm_unplayed = library
            .lock()
            .expect("lock")
            .remove_media(unplayed_id)
            .expect("rm");
        model.handle_event(&rm_unplayed);
        assert_eq!(
            model.query_count_for(CacheGetter::CachedHistoryMedia),
            queries_before
        );

        // Pending history fetch cannot restore deleted stream
        model.hold_next_query_result_for(CacheGetter::CachedHistoryMedia);
        model.refresh_cache_for(CacheGetter::CachedHistoryMedia);
        let del_stream = library
            .lock()
            .expect("lock")
            .remove_media(stream_id)
            .expect("rm stream");
        model.handle_event(&del_stream);
        assert_eq!(
            library_ids_for_items(&model.list_of_history_media()),
            vec![ids.factory_video_media_id, ids.factory_audio_media_id]
        );
        model.release_held_queries();
        assert_eq!(
            library_ids_for_items(&model.list_of_history_media()),
            vec![ids.factory_video_media_id, ids.factory_audio_media_id]
        );
    }

    #[test]
    fn test_titles_reference_counting_and_cache_drop() {
        let library = setup_library();
        let ids = library.lock().expect("lock").ids;
        let model = LibraryModel::new(Arc::clone(&library), false);

        // Title lookup loads missing audio & video sources and sorts case-insensitively
        let titles = model.list_of_media_titles();
        assert!(titles.contains(&"Factory Track".to_string()));
        assert!(titles.contains(&"Factory Show".to_string()));

        // Duplicate titles preserve original until last reference is renamed or deleted
        {
            let mut lib = library.lock().expect("lock");
            assert!(lib.rename_media(ids.factory_audio_media_id, "Shared title"));
            assert!(lib.rename_media(ids.sorting_audio_alpha_media_id, "Shared title"));
        }
        model.drop_caches();
        let seeded = model.list_of_media_titles();
        assert_eq!(
            seeded.iter().filter(|t| t.as_str() == "Shared title").count(),
            1
        );

        // Renaming one duplicate preserves "Shared title" and adds "Renamed title"
        assert!(library
            .lock()
            .expect("lock")
            .rename_media(ids.factory_audio_media_id, "Renamed title"));
        model.handle_event(&VlcMlEvent::MediaUpdated {
            entity_id: ids.factory_audio_media_id,
        });
        let after_rename = model.list_of_media_titles();
        assert!(after_rename.contains(&"Shared title".to_string()));
        assert!(after_rename.contains(&"Renamed title".to_string()));

        // Deleting remaining "Shared title" reference removes it from titles
        let rm_ev = library
            .lock()
            .expect("lock")
            .remove_media(ids.sorting_audio_alpha_media_id)
            .expect("rm");
        model.handle_event(&rm_ev);
        let after_delete = model.list_of_media_titles();
        assert!(!after_delete.contains(&"Shared title".to_string()));
        assert!(after_delete.contains(&"Renamed title".to_string()));
    }
}
