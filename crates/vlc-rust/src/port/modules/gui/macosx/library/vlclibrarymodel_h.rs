//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryModel.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryModel.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module provides the pure-Rust data model, notification constants,
//! parent/sorting/playlist enums, change delegate, and cached query surface
//! corresponding to `VLCLibraryModel`.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use crate::prelude::*;

// ============================================================================
// Notification name constants (VLCLibraryModel.h lines 30-78)
// ============================================================================

pub const VLC_LIBRARY_MODEL_ARTIST_LIST_RESET: &str = "VLCLibraryModelArtistListReset";
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str = "VLCLibraryModelGenreListReset";
pub const VLC_LIBRARY_MODEL_PLAYLIST_ADDED: &str = "VLCLibraryModelPlaylistAdded";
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

/// The notification payload carries the library ID (`"id"`) or index (`"index"`).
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

/// Default maximum number of recent/recently-added/most-played items exposed by `VLCLibraryModel`.
pub const DEFAULT_RECENT_MEDIA_LIMIT: u32 = 20;
pub const RECENTLY_ADDED_LIMIT: usize = 20;
pub const MOST_PLAYED_AUDIO_LIMIT: usize = 20;

// ============================================================================
// Upstream C & Objective-C Enumerations
// ============================================================================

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

/// Playlist filter type (`enum vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Core medialibrary parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// macOS library parent group type (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VLCMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

impl From<VlcMlParentType> for VLCMediaLibraryParentGroupType {
    fn from(parent: VlcMlParentType) -> Self {
        match parent {
            VlcMlParentType::Unknown => Self::Unknown,
            VlcMlParentType::Album => Self::Album,
            VlcMlParentType::Artist => Self::Artist,
            VlcMlParentType::Show => Self::Show,
            VlcMlParentType::Genre => Self::Genre,
            VlcMlParentType::Group => Self::Group,
            VlcMlParentType::Folder => Self::Folder,
            VlcMlParentType::Playlist => Self::Playlist,
        }
    }
}

/// Sorting criteria (`enum vlc_ml_sorting_criteria_t`).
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

// ============================================================================
// Notification & Change Delegate Types
// ============================================================================

/// Notification emitted by `VLCLibraryModel` / `VLCLibraryModelChangeDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryModelNotification {
    pub name: String,
    pub object_id: Option<i64>,
    pub user_info: HashMap<String, VlcValue>,
}

impl VLCLibraryModelNotification {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            object_id: None,
            user_info: HashMap::new(),
        }
    }

    pub fn with_object_id(mut self, object_id: i64) -> Self {
        self.object_id = Some(object_id);
        self
    }

    pub fn with_index(mut self, index: usize) -> Self {
        self.user_info
            .insert("index".to_string(), VlcValue::Int(index as i64));
        self
    }

    pub fn with_entry(mut self, key: impl Into<String>, value: VlcValue) -> Self {
        self.user_info.insert(key.into(), value);
        self
    }
}

/// Change delegate (`VLCLibraryModelChangeDelegate`) that records and throttles notifications.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryModelChangeDelegate {
    pub throttle_interval_secs: f64,
    notifications: Vec<VLCLibraryModelNotification>,
}

impl Default for VLCLibraryModelChangeDelegate {
    fn default() -> Self {
        Self {
            throttle_interval_secs: 0.25,
            notifications: Vec::new(),
        }
    }
}

impl VLCLibraryModelChangeDelegate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_throttle_interval(throttle_interval_secs: f64) -> Self {
        Self {
            throttle_interval_secs: if throttle_interval_secs.is_finite()
                && throttle_interval_secs >= 0.0
            {
                throttle_interval_secs
            } else {
                0.0
            },
            notifications: Vec::new(),
        }
    }

    pub fn notify_change(&mut self, notification_name: impl Into<String>, object_id: Option<i64>) {
        let mut notification = VLCLibraryModelNotification::new(notification_name);
        notification.object_id = object_id;
        self.notifications.push(notification);
    }

    pub fn notify_with_info(&mut self, notification: VLCLibraryModelNotification) {
        self.notifications.push(notification);
    }

    pub fn notifications(&self) -> &[VLCLibraryModelNotification] {
        &self.notifications
    }

    pub fn take_notifications(&mut self) -> Vec<VLCLibraryModelNotification> {
        std::mem::take(&mut self.notifications)
    }

    pub fn clear_notifications(&mut self) {
        self.notifications.clear();
    }
}

// ============================================================================
// Library Data Types Referenced by VLCLibraryModel.h
// ============================================================================

/// Common trait mirroring `VLCMediaLibraryItemProtocol`.
pub trait VLCMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn favorited(&self) -> bool;
}

/// Media item (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub filename: String,
    pub media_type: VlcMlMediaType,
    pub media_subtype: VlcMlMediaSubtype,
    pub artist_id: Option<i64>,
    pub artist_name: String,
    pub album_id: Option<i64>,
    pub album_title: String,
    pub genre_id: Option<i64>,
    pub show_id: Option<i64>,
    pub folder_id: Option<i64>,
    pub duration_ms: i64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub insertion_date: i64,
    pub last_modification_date: i64,
    pub release_year: i32,
    pub file_size: i64,
    pub track_number: u32,
    pub rating: u32,
    pub favorited: bool,
    pub small_artwork_mrl: Option<String>,
}

impl Default for VLCMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            filename: String::new(),
            media_type: VlcMlMediaType::Unknown,
            media_subtype: VlcMlMediaSubtype::Unknown,
            artist_id: None,
            artist_name: String::new(),
            album_id: None,
            album_title: String::new(),
            genre_id: None,
            show_id: None,
            folder_id: None,
            duration_ms: 0,
            play_count: 0,
            last_played_date: 0,
            insertion_date: 0,
            last_modification_date: 0,
            release_year: 0,
            file_size: 0,
            track_number: 0,
            rating: 0,
            favorited: false,
            small_artwork_mrl: None,
        }
    }
}

impl VLCMediaLibraryMediaItem {
    pub fn duration_tick(&self) -> VlcTick {
        if self.duration_ms <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_ms(self.duration_ms)
        }
    }
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        if self.title.is_empty() {
            &self.filename
        } else {
            &self.title
        }
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Artist (`VLCMediaLibraryArtist`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub short_biography: String,
    pub music_brainz_id: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub favorited: bool,
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Album (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub genre_id: Option<i64>,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub number_of_discs: u32,
    pub duration_ms: i64,
    pub year: u32,
    pub favorited: bool,
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Genre (`VLCMediaLibraryGenre`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub number_of_tracks: usize,
    pub favorited: bool,
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Show (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub summary: String,
    pub artwork_mrl: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
    pub favorited: bool,
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Movie (`VLCMediaLibraryMovie`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub summary: String,
    pub imdb_id: String,
    pub duration_ms: i64,
    pub favorited: bool,
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryMovie {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Playlist (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub mrl: String,
    pub number_of_media: u32,
    pub number_of_video: u32,
    pub number_of_audio: u32,
    pub duration_ms: i64,
    pub read_only: bool,
    pub favorited: bool,
    pub media_ids: Vec<i64>,
}

impl VLCMediaLibraryPlaylist {
    pub fn matches_type(&self, playlist_type: VlcMlPlaylistType) -> bool {
        match playlist_type {
            VlcMlPlaylistType::All => true,
            VlcMlPlaylistType::Audio => self.number_of_audio > 0,
            VlcMlPlaylistType::Video => self.number_of_video > 0,
            VlcMlPlaylistType::AudioOnly => self.number_of_audio > 0 && self.number_of_video == 0,
            VlcMlPlaylistType::VideoOnly => self.number_of_video > 0 && self.number_of_audio == 0,
        }
    }
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn favorited(&self) -> bool {
        self.favorited
    }
}

/// Monitored entry-point folder (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VLCMediaLibraryEntryPoint {
    pub library_id: i64,
    pub name: String,
    pub mrl: String,
    pub media_count: u32,
    pub video_count: u32,
    pub audio_count: u32,
    pub duration_ms: i64,
    pub present: bool,
    pub banned: bool,
    pub favorited: bool,
}

/// Polymorphic wrapper representing `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub enum VLCMediaLibraryItem {
    Media(VLCMediaLibraryMediaItem),
    Artist(VLCMediaLibraryArtist),
    Album(VLCMediaLibraryAlbum),
    Genre(VLCMediaLibraryGenre),
    Show(VLCMediaLibraryShow),
    Movie(VLCMediaLibraryMovie),
    Playlist(VLCMediaLibraryPlaylist),
}

impl VLCMediaLibraryItemProtocol for VLCMediaLibraryItem {
    fn library_id(&self) -> i64 {
        match self {
            Self::Media(v) => v.library_id(),
            Self::Artist(v) => v.library_id(),
            Self::Album(v) => v.library_id(),
            Self::Genre(v) => v.library_id(),
            Self::Show(v) => v.library_id(),
            Self::Movie(v) => v.library_id(),
            Self::Playlist(v) => v.library_id(),
        }
    }

    fn display_string(&self) -> &str {
        match self {
            Self::Media(v) => v.display_string(),
            Self::Artist(v) => v.display_string(),
            Self::Album(v) => v.display_string(),
            Self::Genre(v) => v.display_string(),
            Self::Show(v) => v.display_string(),
            Self::Movie(v) => v.display_string(),
            Self::Playlist(v) => v.display_string(),
        }
    }

    fn favorited(&self) -> bool {
        match self {
            Self::Media(v) => v.favorited(),
            Self::Artist(v) => v.favorited(),
            Self::Album(v) => v.favorited(),
            Self::Genre(v) => v.favorited(),
            Self::Show(v) => v.favorited(),
            Self::Movie(v) => v.favorited(),
            Self::Playlist(v) => v.favorited(),
        }
    }
}

// ============================================================================
// Backing Media Library Store (vlc_medialibrary_t)
// ============================================================================

/// Pure-Rust representation of `vlc_medialibrary_t` backing `VLCLibraryModel`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcMediaLibrary {
    pub media: Vec<VLCMediaLibraryMediaItem>,
    pub artists: Vec<VLCMediaLibraryArtist>,
    pub albums: Vec<VLCMediaLibraryAlbum>,
    pub genres: Vec<VLCMediaLibraryGenre>,
    pub shows: Vec<VLCMediaLibraryShow>,
    pub movies: Vec<VLCMediaLibraryMovie>,
    pub playlists: Vec<VLCMediaLibraryPlaylist>,
    pub monitored_folders: Vec<VLCMediaLibraryEntryPoint>,
}

// ============================================================================
// VLCLibraryModel
// ============================================================================

/// Pure-Rust model mirroring the `VLCLibraryModel` interface in `VLCLibraryModel.h`.
#[derive(Debug, Clone)]
pub struct VLCLibraryModel {
    library: VlcMediaLibrary,
    change_delegate: VLCLibraryModelChangeDelegate,
    sort_criteria: VlcMlSortingCriteria,
    sort_descending: bool,
    filter_string: String,
    recent_media_limit: u32,
    recent_audio_media_limit: u32,
    cache_generation: usize,
}

impl VLCLibraryModel {
    /// `+ (NSUInteger)modelIndexFromModelItemNotification:(NSNotification * const)aNotification`
    pub fn model_index_from_model_item_notification(
        notification: &VLCLibraryModelNotification,
    ) -> VlcResult<usize> {
        let Some(value) = notification.user_info.get("index") else {
            return Err(VlcError::InvalidArg(
                "notification user_info missing 'index'".to_string(),
            ));
        };
        match value {
            VlcValue::Int(idx) if *idx >= 0 => Ok(*idx as usize),
            VlcValue::Int(idx) => Err(VlcError::InvalidArg(format!(
                "notification index must be non-negative, got {idx}"
            ))),
            other => Err(VlcError::InvalidArg(format!(
                "notification 'index' must be integer, got {other:?}"
            ))),
        }
    }

    /// `- (instancetype)initWithLibrary:(vlc_medialibrary_t *)library`
    pub fn init_with_library(library: VlcMediaLibrary) -> Self {
        Self {
            library,
            change_delegate: VLCLibraryModelChangeDelegate::default(),
            sort_criteria: VlcMlSortingCriteria::Default,
            sort_descending: false,
            filter_string: String::new(),
            recent_media_limit: DEFAULT_RECENT_MEDIA_LIMIT,
            recent_audio_media_limit: DEFAULT_RECENT_MEDIA_LIMIT,
            cache_generation: 0,
        }
    }

    pub fn library(&self) -> &VlcMediaLibrary {
        &self.library
    }

    pub fn library_mut(&mut self) -> &mut VlcMediaLibrary {
        self.cache_generation = self.cache_generation.wrapping_add(1);
        &mut self.library
    }

    pub fn change_delegate(&self) -> &VLCLibraryModelChangeDelegate {
        &self.change_delegate
    }

    pub fn change_delegate_mut(&mut self) -> &mut VLCLibraryModelChangeDelegate {
        &mut self.change_delegate
    }

    pub fn cache_generation(&self) -> usize {
        self.cache_generation
    }

    pub fn sort_criteria(&self) -> VlcMlSortingCriteria {
        self.sort_criteria
    }

    pub fn sort_descending(&self) -> bool {
        self.sort_descending
    }

    pub fn recent_media_limit(&self) -> u32 {
        self.recent_media_limit
    }

    pub fn set_recent_media_limit(&mut self, limit: u32) {
        if self.recent_media_limit != limit {
            self.recent_media_limit = limit;
            self.cache_generation = self.cache_generation.wrapping_add(1);
            self.change_delegate
                .notify_change(VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET, None);
        }
    }

    pub fn recent_audio_media_limit(&self) -> u32 {
        self.recent_audio_media_limit
    }

    pub fn set_recent_audio_media_limit(&mut self, limit: u32) {
        if self.recent_audio_media_limit != limit {
            self.recent_audio_media_limit = limit;
            self.cache_generation = self.cache_generation.wrapping_add(1);
            self.change_delegate
                .notify_change(VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET, None);
        }
    }

    pub fn filter_string(&self) -> &str {
        &self.filter_string
    }

    pub fn set_filter_string(&mut self, filter_string: impl Into<String>) {
        let next = filter_string.into();
        if self.filter_string != next {
            self.filter_string = next;
            self.drop_caches();
        }
    }

    /// `- (void)sortByCriteria:(enum vlc_ml_sorting_criteria_t)sortCriteria andDescending:(bool)descending`
    pub fn sort_by_criteria(&mut self, sort_criteria: VlcMlSortingCriteria, descending: bool) {
        if self.sort_criteria == sort_criteria && self.sort_descending == descending {
            return;
        }
        self.sort_criteria = sort_criteria;
        self.sort_descending = descending;
        self.drop_caches();
    }

    fn drop_caches(&mut self) {
        self.cache_generation = self.cache_generation.wrapping_add(1);
        self.change_delegate
            .notify_change(VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED, None);
    }

    // ---- Audio Media ----

    pub fn number_of_audio_media(&self) -> usize {
        self.list_of_audio_media().len()
    }

    pub fn list_of_audio_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| m.media_type == VlcMlMediaType::Audio && self.matches_media_filter(m))
            .cloned()
            .collect();
        sort_media(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    // ---- Artists ----

    pub fn number_of_artists(&self) -> usize {
        self.list_of_artists().len()
    }

    pub fn list_of_artists(&self) -> Vec<VLCMediaLibraryArtist> {
        let mut items: Vec<_> = self
            .library
            .artists
            .iter()
            .filter(|a| self.matches_text(&a.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            let ord = match self.sort_criteria {
                VlcMlSortingCriteria::TrackNumber => {
                    a.number_of_tracks.cmp(&b.number_of_tracks)
                }
                _ => cmp_ignore_ascii_case(&a.name, &b.name),
            };
            apply_desc(ord, self.sort_descending)
        });
        items
    }

    // ---- Albums ----

    pub fn number_of_albums(&self) -> usize {
        self.list_of_albums().len()
    }

    pub fn list_of_albums(&self) -> Vec<VLCMediaLibraryAlbum> {
        let mut items: Vec<_> = self
            .library
            .albums
            .iter()
            .filter(|a| self.matches_text(&a.title) || self.matches_text(&a.artist_name))
            .cloned()
            .collect();
        sort_albums(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    // ---- Genres ----

    pub fn number_of_genres(&self) -> usize {
        self.list_of_genres().len()
    }

    pub fn list_of_genres(&self) -> Vec<VLCMediaLibraryGenre> {
        let mut items: Vec<_> = self
            .library
            .genres
            .iter()
            .filter(|g| self.matches_text(&g.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(cmp_ignore_ascii_case(&a.name, &b.name), self.sort_descending)
        });
        items
    }

    // ---- Video Media ----

    pub fn number_of_video_media(&self) -> usize {
        self.list_of_video_media().len()
    }

    pub fn list_of_video_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| m.media_type == VlcMlMediaType::Video && self.matches_media_filter(m))
            .cloned()
            .collect();
        sort_media(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    // ---- Recent Video & Audio Media ----

    pub fn number_of_recent_media(&self) -> usize {
        self.list_of_recent_media().len()
    }

    pub fn list_of_recent_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        self.recent_media_of_type(VlcMlMediaType::Video, self.recent_media_limit as usize)
    }

    pub fn number_of_recent_audio_media(&self) -> usize {
        self.list_of_recent_audio_media().len()
    }

    pub fn list_of_recent_audio_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        self.recent_media_of_type(
            VlcMlMediaType::Audio,
            self.recent_audio_media_limit as usize,
        )
    }

    fn recent_media_of_type(
        &self,
        media_type: VlcMlMediaType,
        limit: usize,
    ) -> Vec<VLCMediaLibraryMediaItem> {
        if limit == 0 {
            return Vec::new();
        }
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| {
                m.media_type == media_type
                    && m.last_played_date > 0
                    && self.matches_media_filter(m)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.last_played_date
                .cmp(&a.last_played_date)
                .then_with(|| a.library_id.cmp(&b.library_id))
        });
        items.truncate(limit);
        items
    }

    // ---- Recently Added (Latest 20, newest first, following search filter) ----

    pub fn list_of_recently_added_video_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        self.recently_added_of_type(VlcMlMediaType::Video)
    }

    pub fn list_of_recently_added_audio_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        self.recently_added_of_type(VlcMlMediaType::Audio)
    }

    fn recently_added_of_type(&self, media_type: VlcMlMediaType) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| m.media_type == media_type && self.matches_media_filter(m))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.insertion_date
                .cmp(&a.insertion_date)
                .then_with(|| b.library_id.cmp(&a.library_id))
        });
        items.truncate(RECENTLY_ADDED_LIMIT);
        items
    }

    // ---- History & Most Played ----

    pub fn number_of_history_media(&self) -> usize {
        self.list_of_history_media().len()
    }

    pub fn list_of_history_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| m.last_played_date > 0 && self.matches_media_filter(m))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.last_played_date
                .cmp(&a.last_played_date)
                .then_with(|| a.library_id.cmp(&b.library_id))
        });
        items
    }

    /// Up to 20 played audio tracks, ranked by play count and following the current search filter.
    pub fn list_of_most_played_audio_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio
                    && m.play_count > 0
                    && self.matches_media_filter(m)
            })
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            b.play_count
                .cmp(&a.play_count)
                .then_with(|| cmp_ignore_ascii_case(a.display_string(), b.display_string()))
        });
        items.truncate(MOST_PLAYED_AUDIO_LIMIT);
        items
    }

    // ---- Shows, Movies & Monitored Folders ----

    pub fn number_of_shows(&self) -> usize {
        self.list_of_shows().len()
    }

    pub fn list_of_shows(&self) -> Vec<VLCMediaLibraryShow> {
        let mut items: Vec<_> = self
            .library
            .shows
            .iter()
            .filter(|s| self.matches_text(&s.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(cmp_ignore_ascii_case(&a.name, &b.name), self.sort_descending)
        });
        items
    }

    pub fn number_of_movies(&self) -> usize {
        self.list_of_movies().len()
    }

    pub fn list_of_movies(&self) -> Vec<VLCMediaLibraryMovie> {
        let mut items: Vec<_> = self
            .library
            .movies
            .iter()
            .filter(|m| self.matches_text(&m.title))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(
                cmp_ignore_ascii_case(&a.title, &b.title),
                self.sort_descending,
            )
        });
        items
    }

    pub fn list_of_monitored_folders(&self) -> Vec<VLCMediaLibraryEntryPoint> {
        self.library.monitored_folders.clone()
    }

    // ---- Playlists & Parent-Scoped Queries ----

    pub fn number_of_playlists_of_type(&self, playlist_type: VlcMlPlaylistType) -> usize {
        self.list_of_playlists_of_type(playlist_type)
            .map_or(0, |p| p.len())
    }

    pub fn list_of_playlists_of_type(
        &self,
        playlist_type: VlcMlPlaylistType,
    ) -> Option<Vec<VLCMediaLibraryPlaylist>> {
        let mut items: Vec<_> = self
            .library
            .playlists
            .iter()
            .filter(|p| p.matches_type(playlist_type) && self.matches_text(&p.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(cmp_ignore_ascii_case(&a.name, &b.name), self.sort_descending)
        });
        Some(items)
    }

    pub fn list_albums_of_parent_type(
        &self,
        parent_type: VlcMlParentType,
        id: i64,
    ) -> Option<Vec<VLCMediaLibraryAlbum>> {
        let mut items: Vec<_> = match parent_type {
            VlcMlParentType::Artist => self
                .library
                .albums
                .iter()
                .filter(|a| a.artist_id == id)
                .cloned()
                .collect(),
            VlcMlParentType::Genre => self
                .library
                .albums
                .iter()
                .filter(|a| {
                    a.genre_id == Some(id)
                        || self.library.media.iter().any(|m| {
                            m.album_id == Some(a.library_id) && m.genre_id == Some(id)
                        })
                })
                .cloned()
                .collect(),
            VlcMlParentType::Album => self
                .library
                .albums
                .iter()
                .filter(|a| a.library_id == id)
                .cloned()
                .collect(),
            VlcMlParentType::Unknown => return None,
            _ => Vec::new(),
        };
        items.retain(|a| self.matches_text(&a.title) || self.matches_text(&a.artist_name));
        sort_albums(&mut items, self.sort_criteria, self.sort_descending);
        Some(items)
    }

    pub fn list_of_library_items_of_parent_type(
        &self,
        parent_type: VLCMediaLibraryParentGroupType,
    ) -> Option<Vec<VLCMediaLibraryItem>> {
        match parent_type {
            VLCMediaLibraryParentGroupType::FavoriteAudios => Some(
                self.list_of_favorite_audio_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::AllFavorites => {
                let mut favs: Vec<_> = self
                    .library
                    .media
                    .iter()
                    .filter(|m| m.favorited && self.matches_media_filter(m))
                    .cloned()
                    .collect();
                sort_media(&mut favs, self.sort_criteria, self.sort_descending);
                Some(favs.into_iter().map(VLCMediaLibraryItem::Media).collect())
            }
            VLCMediaLibraryParentGroupType::Artist => Some(
                self.list_of_artists()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Artist)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::Album => Some(
                self.list_of_albums()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Album)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::Genre => Some(
                self.list_of_genres()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Genre)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::AudioLibrary => Some(
                self.list_of_audio_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::VideoLibrary => Some(
                self.list_of_video_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::RecentAudios => Some(
                self.list_of_recent_audio_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::RecentVideos => Some(
                self.list_of_recent_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos => Some(
                self.list_of_recently_added_video_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::RecentlyAddedAudios => Some(
                self.list_of_recently_added_audio_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::MostPlayedAudios => Some(
                self.list_of_most_played_audio_media()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Media)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::Show => Some(
                self.list_of_shows()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Show)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::Playlist => Some(
                self.list_of_playlists_of_type(VlcMlPlaylistType::All)
                    .unwrap_or_default()
                    .into_iter()
                    .map(VLCMediaLibraryItem::Playlist)
                    .collect(),
            ),
            VLCMediaLibraryParentGroupType::Unknown
            | VLCMediaLibraryParentGroupType::Group
            | VLCMediaLibraryParentGroupType::Folder => None,
        }
    }

    pub fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VLCMediaLibraryParentGroupType,
    ) -> Vec<VLCMediaLibraryMediaItem> {
        let Some(items) = self.list_of_library_items_of_parent_type(parent_type) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for item in items {
            match item {
                VLCMediaLibraryItem::Media(m) => out.push(m),
                VLCMediaLibraryItem::Artist(artist) => {
                    out.extend(
                        self.library
                            .media
                            .iter()
                            .filter(|m| m.artist_id == Some(artist.library_id))
                            .cloned(),
                    );
                }
                VLCMediaLibraryItem::Album(album) => {
                    out.extend(
                        self.library
                            .media
                            .iter()
                            .filter(|m| m.album_id == Some(album.library_id))
                            .cloned(),
                    );
                }
                VLCMediaLibraryItem::Genre(genre) => {
                    out.extend(
                        self.library
                            .media
                            .iter()
                            .filter(|m| m.genre_id == Some(genre.library_id))
                            .cloned(),
                    );
                }
                VLCMediaLibraryItem::Show(show) => {
                    out.extend(
                        self.library
                            .media
                            .iter()
                            .filter(|m| m.show_id == Some(show.library_id))
                            .cloned(),
                    );
                }
                VLCMediaLibraryItem::Movie(movie) => {
                    out.extend(
                        self.library
                            .media
                            .iter()
                            .filter(|m| m.library_id == movie.library_id)
                            .cloned(),
                    );
                }
                VLCMediaLibraryItem::Playlist(playlist) => {
                    for media_id in &playlist.media_ids {
                        if let Some(m) = self.library.media.iter().find(|m| m.library_id == *media_id)
                        {
                            out.push(m.clone());
                        }
                    }
                }
            }
        }
        out
    }

    // ---- Favorites Support (VLCLibraryModel.h lines 141-155) ----

    pub fn number_of_favorite_audio_media(&self) -> usize {
        self.list_of_favorite_audio_media().len()
    }

    pub fn list_of_favorite_audio_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Audio
                    && m.favorited
                    && self.matches_media_filter(m)
            })
            .cloned()
            .collect();
        sort_media(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    pub fn number_of_favorite_video_media(&self) -> usize {
        self.list_of_favorite_video_media().len()
    }

    pub fn list_of_favorite_video_media(&self) -> Vec<VLCMediaLibraryMediaItem> {
        let mut items: Vec<_> = self
            .library
            .media
            .iter()
            .filter(|m| {
                m.media_type == VlcMlMediaType::Video
                    && m.favorited
                    && self.matches_media_filter(m)
            })
            .cloned()
            .collect();
        sort_media(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    pub fn number_of_favorite_albums(&self) -> usize {
        self.list_of_favorite_albums().len()
    }

    pub fn list_of_favorite_albums(&self) -> Vec<VLCMediaLibraryAlbum> {
        let mut items: Vec<_> = self
            .library
            .albums
            .iter()
            .filter(|a| {
                a.favorited && (self.matches_text(&a.title) || self.matches_text(&a.artist_name))
            })
            .cloned()
            .collect();
        sort_albums(&mut items, self.sort_criteria, self.sort_descending);
        items
    }

    pub fn number_of_favorite_artists(&self) -> usize {
        self.list_of_favorite_artists().len()
    }

    pub fn list_of_favorite_artists(&self) -> Vec<VLCMediaLibraryArtist> {
        let mut items: Vec<_> = self
            .library
            .artists
            .iter()
            .filter(|a| a.favorited && self.matches_text(&a.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(cmp_ignore_ascii_case(&a.name, &b.name), self.sort_descending)
        });
        items
    }

    pub fn number_of_favorite_genres(&self) -> usize {
        self.list_of_favorite_genres().len()
    }

    pub fn list_of_favorite_genres(&self) -> Vec<VLCMediaLibraryGenre> {
        let mut items: Vec<_> = self
            .library
            .genres
            .iter()
            .filter(|g| g.favorited && self.matches_text(&g.name))
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            apply_desc(cmp_ignore_ascii_case(&a.name, &b.name), self.sort_descending)
        });
        items
    }

    // ---- Media Titles ----

    /// Deduplicated, case-insensitively sorted display titles across audio and video media.
    pub fn list_of_media_titles(&self) -> Vec<String> {
        let mut unique = BTreeSet::new();
        for item in &self.library.media {
            if matches!(
                item.media_type,
                VlcMlMediaType::Audio | VlcMlMediaType::Video
            ) && self.matches_media_filter(item)
            {
                let title = item.display_string();
                if !title.is_empty() {
                    unique.insert(title.to_string());
                }
            }
        }
        let mut titles: Vec<String> = unique.into_iter().collect();
        titles.sort_by(|a, b| cmp_ignore_ascii_case(a, b));
        titles
    }

    // ---- Internal Helpers ----

    fn matches_text(&self, text: &str) -> bool {
        if self.filter_string.is_empty() {
            return true;
        }
        contains_ignore_ascii_case(text, &self.filter_string)
    }

    fn matches_media_filter(&self, item: &VLCMediaLibraryMediaItem) -> bool {
        if self.filter_string.is_empty() {
            return true;
        }
        contains_ignore_ascii_case(item.display_string(), &self.filter_string)
            || contains_ignore_ascii_case(&item.artist_name, &self.filter_string)
            || contains_ignore_ascii_case(&item.album_title, &self.filter_string)
    }
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn cmp_ignore_ascii_case(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

fn apply_desc(ord: Ordering, descending: bool) -> Ordering {
    if descending { ord.reverse() } else { ord }
}

fn sort_media(
    items: &mut [VLCMediaLibraryMediaItem],
    criteria: VlcMlSortingCriteria,
    descending: bool,
) {
    items.sort_by(|a, b| {
        let ord = match criteria {
            VlcMlSortingCriteria::Default | VlcMlSortingCriteria::Alpha => {
                cmp_ignore_ascii_case(a.display_string(), b.display_string())
            }
            VlcMlSortingCriteria::Duration => a.duration_ms.cmp(&b.duration_ms),
            VlcMlSortingCriteria::InsertionDate => a.insertion_date.cmp(&b.insertion_date),
            VlcMlSortingCriteria::LastModificationDate => {
                a.last_modification_date.cmp(&b.last_modification_date)
            }
            VlcMlSortingCriteria::ReleaseDate => a.release_year.cmp(&b.release_year),
            VlcMlSortingCriteria::FileSize => a.file_size.cmp(&b.file_size),
            VlcMlSortingCriteria::Artist => cmp_ignore_ascii_case(&a.artist_name, &b.artist_name),
            VlcMlSortingCriteria::PlayCount => a.play_count.cmp(&b.play_count),
            VlcMlSortingCriteria::Album => cmp_ignore_ascii_case(&a.album_title, &b.album_title),
            VlcMlSortingCriteria::FileName => cmp_ignore_ascii_case(&a.filename, &b.filename),
            VlcMlSortingCriteria::TrackNumber => a.track_number.cmp(&b.track_number),
            VlcMlSortingCriteria::Rating => a.rating.cmp(&b.rating),
            VlcMlSortingCriteria::TrackNumberAlbumReleaseYear => a
                .release_year
                .cmp(&b.release_year)
                .then_with(|| cmp_ignore_ascii_case(&a.album_title, &b.album_title))
                .then_with(|| a.track_number.cmp(&b.track_number)),
        };
        apply_desc(ord, descending).then_with(|| a.library_id.cmp(&b.library_id))
    });
}

fn sort_albums(
    items: &mut [VLCMediaLibraryAlbum],
    criteria: VlcMlSortingCriteria,
    descending: bool,
) {
    items.sort_by(|a, b| {
        let ord = match criteria {
            VlcMlSortingCriteria::Default | VlcMlSortingCriteria::Alpha => {
                cmp_ignore_ascii_case(&a.title, &b.title)
            }
            VlcMlSortingCriteria::Duration => a.duration_ms.cmp(&b.duration_ms),
            VlcMlSortingCriteria::ReleaseDate => a.year.cmp(&b.year),
            VlcMlSortingCriteria::Artist => cmp_ignore_ascii_case(&a.artist_name, &b.artist_name),
            VlcMlSortingCriteria::TrackNumber => a.number_of_tracks.cmp(&b.number_of_tracks),
            _ => cmp_ignore_ascii_case(&a.title, &b.title),
        };
        apply_desc(ord, descending).then_with(|| a.library_id.cmp(&b.library_id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_library() -> VlcMediaLibrary {
        let mut lib = VlcMediaLibrary::default();
        lib.artists.push(VLCMediaLibraryArtist {
            library_id: 10,
            name: "Miles Davis".to_string(),
            number_of_albums: 1,
            number_of_tracks: 2,
            favorited: true,
            ..Default::default()
        });
        lib.albums.push(VLCMediaLibraryAlbum {
            library_id: 20,
            title: "Kind of Blue".to_string(),
            artist_name: "Miles Davis".to_string(),
            artist_id: 10,
            genre_id: Some(30),
            number_of_tracks: 2,
            year: 1959,
            favorited: true,
            ..Default::default()
        });
        lib.genres.push(VLCMediaLibraryGenre {
            library_id: 30,
            name: "Jazz".to_string(),
            number_of_tracks: 2,
            favorited: true,
        });
        lib.media.push(VLCMediaLibraryMediaItem {
            library_id: 1,
            title: "So What".to_string(),
            media_type: VlcMlMediaType::Audio,
            media_subtype: VlcMlMediaSubtype::AlbumTrack,
            artist_id: Some(10),
            artist_name: "Miles Davis".to_string(),
            album_id: Some(20),
            album_title: "Kind of Blue".to_string(),
            genre_id: Some(30),
            duration_ms: 562_000,
            play_count: 12,
            last_played_date: 200,
            insertion_date: 100,
            favorited: true,
            ..Default::default()
        });
        lib.media.push(VLCMediaLibraryMediaItem {
            library_id: 2,
            title: "Blue in Green".to_string(),
            media_type: VlcMlMediaType::Audio,
            media_subtype: VlcMlMediaSubtype::AlbumTrack,
            artist_id: Some(10),
            artist_name: "Miles Davis".to_string(),
            album_id: Some(20),
            album_title: "Kind of Blue".to_string(),
            genre_id: Some(30),
            duration_ms: 327_000,
            play_count: 0,
            last_played_date: 0,
            insertion_date: 150,
            favorited: false,
            ..Default::default()
        });
        lib.media.push(VLCMediaLibraryMediaItem {
            library_id: 3,
            title: "Live Concert".to_string(),
            media_type: VlcMlMediaType::Video,
            media_subtype: VlcMlMediaSubtype::Movie,
            duration_ms: 3_600_000,
            play_count: 2,
            last_played_date: 300,
            insertion_date: 250,
            favorited: true,
            ..Default::default()
        });
        lib.playlists.push(VLCMediaLibraryPlaylist {
            library_id: 40,
            name: "Audio Mix".to_string(),
            number_of_media: 2,
            number_of_audio: 2,
            number_of_video: 0,
            media_ids: vec![1, 2],
            ..Default::default()
        });
        lib.playlists.push(VLCMediaLibraryPlaylist {
            library_id: 41,
            name: "Mixed AV".to_string(),
            number_of_media: 2,
            number_of_audio: 1,
            number_of_video: 1,
            media_ids: vec![1, 3],
            ..Default::default()
        });
        lib
    }

    #[test]
    fn model_index_extraction_handles_valid_and_invalid_notifications() {
        let valid = VLCLibraryModelNotification::new(VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED)
            .with_index(42);
        assert_eq!(
            VLCLibraryModel::model_index_from_model_item_notification(&valid),
            Ok(42)
        );

        let missing = VLCLibraryModelNotification::new(VLC_LIBRARY_MODEL_ALBUM_UPDATED);
        assert!(VLCLibraryModel::model_index_from_model_item_notification(&missing).is_err());

        let negative = VLCLibraryModelNotification::new(VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED)
            .with_entry("index", VlcValue::Int(-1));
        assert!(VLCLibraryModel::model_index_from_model_item_notification(&negative).is_err());
    }

    #[test]
    fn filter_and_sort_emit_cache_drop_and_reorder_results() {
        let mut model = VLCLibraryModel::init_with_library(sample_library());
        assert_eq!(model.recent_media_limit(), DEFAULT_RECENT_MEDIA_LIMIT);
        assert_eq!(model.number_of_audio_media(), 2);
        assert_eq!(model.number_of_video_media(), 1);
        assert_eq!(
            model.list_of_media_titles(),
            vec![
                "Blue in Green".to_string(),
                "Live Concert".to_string(),
                "So What".to_string(),
            ]
        );

        model.sort_by_criteria(VlcMlSortingCriteria::Duration, true);
        let audio = model.list_of_audio_media();
        assert_eq!(audio[0].title, "So What");
        assert_eq!(audio[1].title, "Blue in Green");

        model.set_filter_string("green");
        assert_eq!(model.number_of_audio_media(), 1);
        assert_eq!(model.number_of_video_media(), 0);
        assert!(
            model
                .change_delegate()
                .notifications()
                .iter()
                .any(|n| n.name == VLC_LIBRARY_MODEL_ALL_CACHES_DROPPED)
        );
    }

    #[test]
    fn playlists_favorites_most_played_and_parent_queries_work() {
        let model = VLCLibraryModel::init_with_library(sample_library());
        assert_eq!(model.number_of_playlists_of_type(VlcMlPlaylistType::All), 2);
        assert_eq!(
            model.number_of_playlists_of_type(VlcMlPlaylistType::Audio),
            2
        );
        assert_eq!(
            model.number_of_playlists_of_type(VlcMlPlaylistType::AudioOnly),
            1
        );
        assert_eq!(
            model.number_of_playlists_of_type(VlcMlPlaylistType::VideoOnly),
            0
        );

        assert_eq!(model.number_of_favorite_audio_media(), 1);
        assert_eq!(model.number_of_favorite_video_media(), 1);
        assert_eq!(model.number_of_favorite_albums(), 1);
        assert_eq!(model.number_of_favorite_artists(), 1);
        assert_eq!(model.number_of_favorite_genres(), 1);

        let most_played = model.list_of_most_played_audio_media();
        assert_eq!(most_played.len(), 1);
        assert_eq!(most_played[0].title, "So What");

        let albums = model
            .list_albums_of_parent_type(VlcMlParentType::Artist, 10)
            .expect("artist albums");
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].title, "Kind of Blue");

        let fav_items = model
            .list_of_media_items_for_parent_type(VLCMediaLibraryParentGroupType::AllFavorites);
        assert_eq!(fav_items.len(), 2);
    }

    #[test]
    fn recent_limits_and_duration_ticks_behave_deterministically() {
        let mut model = VLCLibraryModel::init_with_library(sample_library());
        assert_eq!(model.number_of_history_media(), 2);
        let history = model.list_of_history_media();
        assert_eq!(history[0].title, "Live Concert");
        assert_eq!(history[0].duration_tick(), vlc_tick_from_ms(3_600_000));

        model.set_recent_media_limit(0);
        assert_eq!(model.number_of_recent_media(), 0);
        assert_eq!(
            model.change_delegate().notifications().last().map(|n| n.name.as_str()),
            Some(VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET)
        );
    }
}
