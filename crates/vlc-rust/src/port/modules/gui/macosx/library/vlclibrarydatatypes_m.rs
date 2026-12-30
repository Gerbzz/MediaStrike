//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDataTypes.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/VLCLibraryDataTypes.m` (and `VLCLibraryDataTypes.h`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides pure-Rust equivalents of the macOS media library data model types:
//! `VlcMediaLibraryFile`, `VlcMediaLibraryTrack`, `VlcMediaLibraryShowEpisode`,
//! `VlcMediaLibraryArtist`, `VlcMediaLibraryAlbum`, `VlcMediaLibraryGenre`,
//! `VlcMediaLibraryGroup`, `VlcMediaLibraryPlaylist`, `VlcMediaLibraryMediaItem`,
//! `VlcMediaLibraryShow`, `VlcMediaLibraryMovie`, `VlcMediaLibraryEntryPoint`,
//! and `VlcMediaLibraryDummyItem`, along with the shared `VlcMediaLibraryItem` /
//! `VlcMediaLibraryContainerItem` / `VlcMediaLibraryAudioGroup` traits and an
//! in-memory `MediaLibraryStore` mirroring `vlc_medialibrary_t`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// UTI string used for drag-and-drop pasteboard serialization of media items.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_UTI: &str = "org.videolan.vlc.VLCMediaLibraryMediaItem";

/// Archive key for media item library IDs in pasteboard payloads.
pub const VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID: &str = "VLCMediaLibraryMediaItemLibraryID";

pub const VLC_MEDIA_LIBRARY_8K_WIDTH: f64 = 7680.0;
pub const VLC_MEDIA_LIBRARY_8K_HEIGHT: f64 = 4320.0;
pub const VLC_MEDIA_LIBRARY_4K_WIDTH: f64 = 3840.0;
pub const VLC_MEDIA_LIBRARY_4K_HEIGHT: f64 = 2160.0;
pub const VLC_MEDIA_LIBRARY_1080P_WIDTH: f64 = 1920.0;
pub const VLC_MEDIA_LIBRARY_1080P_HEIGHT: f64 = 1080.0;
pub const VLC_MEDIA_LIBRARY_540P_WIDTH: f64 = 960.0;
pub const VLC_MEDIA_LIBRARY_540P_HEIGHT: f64 = 540.0;

pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";
pub const VLC_LIBRARY_MODEL_ARTIST_DELETED: &str = "VLCLibraryModelArtistDeleted";
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
pub const VLC_LIBRARY_MODEL_ALBUM_DELETED: &str = "VLCLibraryModelAlbumDeleted";
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";
pub const VLC_LIBRARY_MODEL_GENRE_DELETED: &str = "VLCLibraryModelGenreDeleted";
pub const VLC_LIBRARY_MODEL_PLAYLIST_UPDATED: &str = "VLCLibraryModelPlaylistUpdated";
pub const VLC_LIBRARY_MODEL_PLAYLIST_DELETED: &str = "VLCLibraryModelPlaylistDeleted";
pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";

/// `vlc_ml_media_type_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// `vlc_ml_media_subtype_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlMediaSubType {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// `vlc_ml_file_type_t`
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

/// `vlc_ml_track_type_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

/// `vlc_ml_thumbnail_size_t`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// `vlc_ml_thumbnail_status_t`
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

/// `enum vlc_ml_parent_type`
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

/// `VLCMediaLibraryParentGroupType`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMediaLibraryParentGroupType {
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

/// `enum vlc_ml_playback_state`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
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

/// `vlc_ml_thumbnail_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// `vlc_ml_file_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Track-type-specific union payload from `vlc_ml_media_track_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcMlMediaTrackDetails {
    #[default]
    None,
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
        encoding: String,
    },
}

/// `vlc_ml_media_track_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub details: VlcMlMediaTrackDetails,
}

/// `vlc_ml_show_episode_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_nb: u32,
    pub season_number: u32,
}

/// `vlc_ml_movie_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMovie {
    pub summary: String,
    pub imdb_id: String,
}

/// Album-track union branch inside `vlc_ml_media_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VlcMlAlbumTrackInfo {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

/// `vlc_ml_media_t`
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubType,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    pub duration: i64,
    pub playcount: u32,
    pub progress: f32,
    pub last_played_date: i64,
    pub title: String,
    pub filename: String,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub is_favorite: bool,
    pub is_public: bool,
    pub show_episode: Option<VlcMlShowEpisode>,
    pub movie: Option<VlcMlMovie>,
    pub album_track: Option<VlcMlAlbumTrackInfo>,
}

/// `vlc_ml_artist_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
    pub shortbio: String,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub mb_id: String,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// `vlc_ml_album_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub artist: String,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// `vlc_ml_genre_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: String,
    pub nb_tracks: u32,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub is_favorite: bool,
}

/// `vlc_ml_group_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: String,
    pub nb_total_media: usize,
    pub nb_video: usize,
    pub nb_audio: usize,
    pub nb_unknown: usize,
    pub nb_present_media: usize,
    pub nb_present_video: usize,
    pub nb_present_audio: usize,
    pub nb_present_unknown: usize,
    pub nb_seen: usize,
    pub nb_present_seen: usize,
    pub duration: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

/// `vlc_ml_playlist_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub artwork_mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub creation_date: i64,
    pub duration: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

/// `vlc_ml_show_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: String,
    pub summary: String,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: String,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

/// `vlc_ml_folder_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub duration: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// Lightweight input-item metadata snapshot returned by `vlc_ml_get_input_item`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryInputItem {
    pub library_id: i64,
    pub mrl: String,
    pub title: String,
    pub show_name: Option<String>,
    pub director: Option<String>,
    pub date: Option<String>,
}

/// In-memory `vlc_medialibrary_t` store supporting all queries and mutations used by
/// `VLCLibraryDataTypes.m`.
#[derive(Debug, Default)]
pub struct MediaLibraryStore {
    next_id: i64,
    media: HashMap<i64, VlcMlMedia>,
    artists: HashMap<i64, VlcMlArtist>,
    albums: HashMap<i64, VlcMlAlbum>,
    genres: HashMap<i64, VlcMlGenre>,
    groups: HashMap<i64, VlcMlGroup>,
    playlists: HashMap<i64, VlcMlPlaylist>,
    shows: HashMap<i64, VlcMlShow>,
    input_items: HashMap<i64, VlcLibraryInputItem>,
    media_labels: HashMap<i64, Vec<String>>,
    playback_states: HashMap<(i64, VlcMlPlaybackState), String>,
    artist_albums: HashMap<i64, Vec<i64>>,
    artist_tracks: HashMap<i64, Vec<i64>>,
    album_tracks: HashMap<i64, Vec<i64>>,
    genre_albums: HashMap<i64, Vec<i64>>,
    genre_artists: HashMap<i64, Vec<i64>>,
    genre_tracks: HashMap<i64, Vec<i64>>,
    group_media: HashMap<i64, Vec<i64>>,
    playlist_media: HashMap<i64, Vec<i64>>,
    show_episodes: HashMap<i64, Vec<i64>>,
    existing_local_files: HashSet<String>,
    pub trashed_urls: Vec<String>,
    pub revealed_urls: Vec<String>,
    pub reloaded_mrls: Vec<String>,
}

impl MediaLibraryStore {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            ..Self::default()
        }
    }

    pub fn shared() -> SharedMediaLibrary {
        Arc::new(RwLock::new(Self::new()))
    }

    fn alloc_id(&mut self, requested: i64) -> i64 {
        if requested > 0 {
            if requested >= self.next_id {
                self.next_id = requested + 1;
            }
            requested
        } else {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    pub fn insert_media(&mut self, mut media: VlcMlMedia) -> i64 {
        let id = self.alloc_id(media.id);
        media.id = id;
        self.media.insert(id, media);
        id
    }

    pub fn insert_artist(&mut self, mut artist: VlcMlArtist) -> i64 {
        let id = self.alloc_id(artist.id);
        artist.id = id;
        self.artists.insert(id, artist);
        id
    }

    pub fn insert_album(&mut self, mut album: VlcMlAlbum) -> i64 {
        let id = self.alloc_id(album.id);
        album.id = id;
        self.albums.insert(id, album);
        id
    }

    pub fn insert_genre(&mut self, mut genre: VlcMlGenre) -> i64 {
        let id = self.alloc_id(genre.id);
        genre.id = id;
        self.genres.insert(id, genre);
        id
    }

    pub fn insert_group(&mut self, mut group: VlcMlGroup, media_ids: Vec<i64>) -> i64 {
        let id = self.alloc_id(group.id);
        group.id = id;
        self.groups.insert(id, group);
        self.group_media.insert(id, media_ids);
        id
    }

    pub fn insert_playlist(&mut self, mut playlist: VlcMlPlaylist, media_ids: Vec<i64>) -> i64 {
        let id = self.alloc_id(playlist.id);
        playlist.id = id;
        self.playlists.insert(id, playlist);
        self.playlist_media.insert(id, media_ids);
        id
    }

    pub fn insert_show(&mut self, mut show: VlcMlShow, episode_ids: Vec<i64>) -> i64 {
        let id = self.alloc_id(show.id);
        show.id = id;
        self.shows.insert(id, show);
        self.show_episodes.insert(id, episode_ids);
        id
    }

    pub fn set_artist_albums(&mut self, artist_id: i64, album_ids: Vec<i64>) {
        self.artist_albums.insert(artist_id, album_ids);
    }

    pub fn set_artist_tracks(&mut self, artist_id: i64, media_ids: Vec<i64>) {
        self.artist_tracks.insert(artist_id, media_ids);
    }

    pub fn set_album_tracks(&mut self, album_id: i64, media_ids: Vec<i64>) {
        self.album_tracks.insert(album_id, media_ids);
    }

    pub fn set_genre_relations(
        &mut self,
        genre_id: i64,
        artist_ids: Vec<i64>,
        album_ids: Vec<i64>,
        track_ids: Vec<i64>,
    ) {
        self.genre_artists.insert(genre_id, artist_ids);
        self.genre_albums.insert(genre_id, album_ids);
        self.genre_tracks.insert(genre_id, track_ids);
    }

    pub fn set_media_labels(&mut self, media_id: i64, labels: Vec<String>) {
        self.media_labels.insert(media_id, labels);
    }

    pub fn set_input_item(&mut self, media_id: i64, input_item: VlcLibraryInputItem) {
        self.input_items.insert(media_id, input_item);
    }

    pub fn register_local_file(&mut self, path: impl Into<String>) {
        self.existing_local_files.insert(path.into());
    }

    pub fn remove_local_file(&mut self, path: &str) -> bool {
        self.existing_local_files.remove(path)
    }

    pub fn local_file_exists(&self, path: &str) -> bool {
        self.existing_local_files.contains(path)
    }

    pub fn get_artist(&self, id: i64) -> Option<VlcMlArtist> {
        self.artists.get(&id).cloned()
    }

    pub fn get_album(&self, id: i64) -> Option<VlcMlAlbum> {
        self.albums.get(&id).cloned()
    }

    pub fn get_genre(&self, id: i64) -> Option<VlcMlGenre> {
        self.genres.get(&id).cloned()
    }

    pub fn get_group(&self, id: i64) -> Option<VlcMlGroup> {
        self.groups.get(&id).cloned()
    }

    pub fn get_playlist(&self, id: i64) -> Option<VlcMlPlaylist> {
        self.playlists.get(&id).cloned()
    }

    pub fn get_show(&self, id: i64) -> Option<VlcMlShow> {
        self.shows.get(&id).cloned()
    }

    pub fn get_media(&self, id: i64) -> Option<VlcMlMedia> {
        self.media.get(&id).cloned()
    }

    pub fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia> {
        self.media
            .values()
            .find(|m| m.files.iter().any(|f| f.mrl == mrl))
            .cloned()
    }

    pub fn new_external_media(&mut self, url: &str) -> VlcMlMedia {
        if let Some(existing) = self.get_media_by_mrl(url) {
            return existing;
        }
        let media = VlcMlMedia {
            id: 0,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubType::Unknown,
            files: vec![VlcMlFile {
                mrl: url.to_string(),
                file_type: VlcMlFileType::Main,
                external: true,
                present: true,
                ..VlcMlFile::default()
            }],
            title: url.to_string(),
            ..VlcMlMedia::default()
        };
        let id = self.insert_media(media.clone());
        let mut inserted = media;
        inserted.id = id;
        inserted
    }

    pub fn new_stream(&mut self, url: &str) -> VlcMlMedia {
        self.new_external_media(url)
    }

    pub fn get_input_item(&self, media_id: i64) -> Option<VlcLibraryInputItem> {
        if let Some(item) = self.input_items.get(&media_id) {
            return Some(item.clone());
        }
        self.media.get(&media_id).map(|m| VlcLibraryInputItem {
            library_id: m.id,
            mrl: m.files.first().map(|f| f.mrl.clone()).unwrap_or_default(),
            title: m.title.clone(),
            show_name: None,
            director: None,
            date: if m.year > 0 {
                Some(m.year.to_string())
            } else {
                None
            },
        })
    }

    pub fn list_media_labels(&self, library_id: i64) -> Vec<String> {
        self.media_labels
            .get(&library_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn artist_name_for_id(&self, artist_id: i64) -> Option<String> {
        self.artists.get(&artist_id).map(|a| a.name.clone())
    }

    fn resolve_media_list(&self, ids: Option<&Vec<i64>>) -> Vec<VlcMlMedia> {
        ids.map(|v| {
            v.iter()
                .filter_map(|id| self.media.get(id).cloned())
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn list_artist_albums(&self, artist_id: i64) -> Vec<VlcMlAlbum> {
        self.artist_albums
            .get(&artist_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.albums.get(id).cloned())
                    .collect()
            })
            .unwrap_or_else(|| {
                self.albums
                    .values()
                    .filter(|a| a.artist_id == artist_id)
                    .cloned()
                    .collect()
            })
    }

    pub fn list_artist_tracks(&self, artist_id: i64) -> Vec<VlcMlMedia> {
        if let Some(ids) = self.artist_tracks.get(&artist_id) {
            return self.resolve_media_list(Some(ids));
        }
        self.media
            .values()
            .filter(|m| {
                m.album_track
                    .map(|at| at.artist_id == artist_id)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn list_album_tracks(&self, album_id: i64) -> Vec<VlcMlMedia> {
        if let Some(ids) = self.album_tracks.get(&album_id) {
            return self.resolve_media_list(Some(ids));
        }
        self.media
            .values()
            .filter(|m| {
                m.album_track
                    .map(|at| at.album_id == album_id)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn list_genre_albums(&self, genre_id: i64) -> Vec<VlcMlAlbum> {
        self.genre_albums
            .get(&genre_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.albums.get(id).cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn list_genre_artists(&self, genre_id: i64) -> Vec<VlcMlArtist> {
        self.genre_artists
            .get(&genre_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.artists.get(id).cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn list_genre_tracks(&self, genre_id: i64) -> Vec<VlcMlMedia> {
        if let Some(ids) = self.genre_tracks.get(&genre_id) {
            return self.resolve_media_list(Some(ids));
        }
        self.media
            .values()
            .filter(|m| {
                m.album_track
                    .map(|at| at.genre_id == genre_id)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    pub fn list_group_media(&self, group_id: i64) -> Vec<VlcMlMedia> {
        self.resolve_media_list(self.group_media.get(&group_id))
    }

    pub fn list_playlist_media(&self, playlist_id: i64) -> Vec<VlcMlMedia> {
        self.resolve_media_list(self.playlist_media.get(&playlist_id))
    }

    pub fn list_show_episodes(&self, show_id: i64) -> Vec<VlcMlMedia> {
        self.resolve_media_list(self.show_episodes.get(&show_id))
    }

    pub fn artist_set_favorite(&mut self, artist_id: i64, favorite: bool) -> VlcResult<()> {
        let artist = self
            .artists
            .get_mut(&artist_id)
            .ok_or_else(|| VlcError::NotFound(format!("artist {artist_id}")))?;
        artist.is_favorite = favorite;
        Ok(())
    }

    pub fn album_set_favorite(&mut self, album_id: i64, favorite: bool) -> VlcResult<()> {
        let album = self
            .albums
            .get_mut(&album_id)
            .ok_or_else(|| VlcError::NotFound(format!("album {album_id}")))?;
        album.is_favorite = favorite;
        Ok(())
    }

    pub fn genre_set_favorite(&mut self, genre_id: i64, favorite: bool) -> VlcResult<()> {
        let genre = self
            .genres
            .get_mut(&genre_id)
            .ok_or_else(|| VlcError::NotFound(format!("genre {genre_id}")))?;
        genre.is_favorite = favorite;
        Ok(())
    }

    pub fn playlist_set_favorite(&mut self, playlist_id: i64, favorite: bool) -> VlcResult<()> {
        let playlist = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        playlist.is_favorite = favorite;
        Ok(())
    }

    pub fn media_set_favorite(&mut self, media_id: i64, favorite: bool) -> VlcResult<()> {
        let media = self
            .media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        media.is_favorite = favorite;
        Ok(())
    }

    pub fn media_set_played(&mut self, media_id: i64, played: bool) -> VlcResult<()> {
        let media = self
            .media
            .get_mut(&media_id)
            .ok_or_else(|| VlcError::NotFound(format!("media {media_id}")))?;
        if !played {
            media.last_played_date = 0;
            media.playcount = 0;
            media.progress = -1.0;
        } else {
            media.playcount = media.playcount.saturating_add(1);
        }
        Ok(())
    }

    pub fn media_set_playback_state(
        &mut self,
        media_id: i64,
        key: VlcMlPlaybackState,
        value: Option<&str>,
    ) -> VlcResult<()> {
        if !self.media.contains_key(&media_id) {
            return Err(VlcError::NotFound(format!("media {media_id}")));
        }
        match value {
            Some(v) => {
                self.playback_states
                    .insert((media_id, key), v.to_string());
            }
            None => {
                self.playback_states.remove(&(media_id, key));
            }
        }
        Ok(())
    }

    pub fn media_get_playback_state(
        &self,
        media_id: i64,
        key: VlcMlPlaybackState,
    ) -> Option<String> {
        self.playback_states.get(&(media_id, key)).cloned()
    }

    pub fn playlist_delete(&mut self, playlist_id: i64) -> VlcResult<()> {
        self.playlist_media.remove(&playlist_id);
        self.playlists
            .remove(&playlist_id)
            .map(|_| ())
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))
    }

    pub fn playlist_remove(
        &mut self,
        playlist_id: i64,
        position: u32,
        count: u32,
    ) -> VlcResult<()> {
        let items = self
            .playlist_media
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        let start = position as usize;
        if start > items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist remove start {start} > len {}",
                items.len()
            )));
        }
        let end = start.saturating_add(count as usize).min(items.len());
        items.drain(start..end);
        if let Some(pl) = self.playlists.get_mut(&playlist_id) {
            pl.nb_media = items.len() as u32;
        }
        Ok(())
    }

    pub fn playlist_rename(&mut self, playlist_id: i64, name: &str) -> VlcResult<()> {
        let pl = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        if pl.is_read_only {
            return Err(VlcError::Unsupported(
                "playlist is read-only".to_string(),
            ));
        }
        pl.name = name.to_string();
        Ok(())
    }

    pub fn playlist_append(&mut self, playlist_id: i64, media_ids: &[i64]) -> VlcResult<()> {
        let pl = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        if pl.is_read_only {
            return Err(VlcError::Unsupported(
                "playlist is read-only".to_string(),
            ));
        }
        let items = self.playlist_media.entry(playlist_id).or_default();
        items.extend_from_slice(media_ids);
        pl.nb_media = items.len() as u32;
        Ok(())
    }

    pub fn trash_file_url(&mut self, url: &str) -> VlcResult<()> {
        if let Some(path) = file_url_path(url) {
            self.existing_local_files.remove(path);
        }
        self.trashed_urls.push(url.to_string());
        Ok(())
    }

    pub fn reveal_file_url(&mut self, url: &str) {
        self.revealed_urls.push(url.to_string());
    }

    pub fn reload_folders_for_mrl(&mut self, mrl: &str) {
        self.reloaded_mrls.push(mrl.to_string());
    }
}

pub type SharedMediaLibrary = Arc<RwLock<MediaLibraryStore>>;

// ---------------------------------------------------------------------------
// Utility helpers mirroring C / Foundation helpers used in VLCLibraryDataTypes.m
// ---------------------------------------------------------------------------

/// Checks whether an MRL/URL is a `file://` URL and returns its path portion.
pub fn file_url_path(mrl: &str) -> Option<&str> {
    mrl.strip_prefix("file://")
}

/// Decodes percent-encoded sequences (`%XX`) in a URI/MRL (`vlc_uri_decode`).
pub fn vlc_uri_decode(input: &str) -> String {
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

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Ports `[NSString stringWithTimeFromMilliseconds:]`.
pub fn string_with_time_from_milliseconds(ms: i64) -> String {
    if ms <= 0 {
        return "--:--".to_string();
    }
    let ticks = vlc_tick_from_ms(ms);
    let total_seconds = sec_from_vlc_tick(ticks);
    let hours = total_seconds / 3600;
    let minutes = (total_seconds / 60) % 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Ports `genreArrayDisplayString` (lines 151–172).
pub fn genre_array_display_string(genres: &[VlcMediaLibraryGenre]) -> String {
    match genres.len() {
        0 => String::new(),
        1 => genres[0].name.clone(),
        2 => format!("{} and {}", genres[0].name, genres[1].name),
        count => format!(
            "{}, {}, and {} other genres",
            genres[0].name,
            genres[1].name,
            count - 2
        ),
    }
}

fn plural_count(singular: &str, plural: &str, count: usize) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

/// Folds raw item indices into merged `(start, length)` ranges sorted in
/// **descending** order, matching `VLCMediaLibraryPlaylist::removeMediaItemsAtPositions:`.
pub fn fold_positions_to_descending_ranges(positions: &[usize]) -> Vec<(usize, usize)> {
    if positions.is_empty() {
        return Vec::new();
    }
    let mut sorted = positions.to_vec();
    sorted.sort_unstable();

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut range_start = sorted[0];
    let mut range_len = 1usize;

    for &pos in &sorted[1..] {
        if pos == range_start + range_len - 1 {
            continue;
        }
        if pos == range_start + range_len {
            range_len += 1;
            continue;
        }
        ranges.push((range_start, range_len));
        range_start = pos;
        range_len = 1;
    }
    ranges.push((range_start, range_len));
    ranges.reverse();
    ranges
}

/// Computes the resolution label (`8K`, `4K`, `HD`, `SD`) from video dimensions
/// using the exact orientation-independent threshold logic in `VLCMediaLibraryTrack::initWithTrack:`.
pub fn resolution_label_for_dimensions(width: u32, height: u32) -> Option<&'static str> {
    let real_height = width.min(height) as f64;
    let real_width = width.max(height) as f64;
    let ratio = 16.0 / 9.0;

    if real_height >= VLC_MEDIA_LIBRARY_8K_HEIGHT
        || real_width >= VLC_MEDIA_LIBRARY_8K_HEIGHT * ratio
    {
        Some("8K")
    } else if real_height >= VLC_MEDIA_LIBRARY_4K_HEIGHT
        || real_width >= VLC_MEDIA_LIBRARY_4K_HEIGHT * ratio
    {
        Some("4K")
    } else if real_height >= VLC_MEDIA_LIBRARY_1080P_HEIGHT
        || real_width >= VLC_MEDIA_LIBRARY_1080P_HEIGHT * ratio
    {
        Some("HD")
    } else if real_height >= VLC_MEDIA_LIBRARY_540P_HEIGHT
        || real_width >= VLC_MEDIA_LIBRARY_540P_HEIGHT * ratio
    {
        Some("SD")
    } else {
        None
    }
}

/// Converts a codec name/string to a `VlcFourcc` (`vlc_fourcc_GetCodecFromString`).
pub fn vlc_fourcc_from_codec_string(codec: &str) -> VlcFourcc {
    let normalized = codec.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "h264" | "avc" | "avc1" => VlcFourcc::from_bytes(*b"h264"),
        "hevc" | "h265" | "hvc1" | "hev1" => VlcFourcc::from_bytes(*b"hevc"),
        "av01" | "av1" => VlcFourcc::from_bytes(*b"av01"),
        "vp80" | "vp8" => VlcFourcc::from_bytes(*b"VP80"),
        "vp90" | "vp9" => VlcFourcc::from_bytes(*b"VP90"),
        "mp4v" | "mpeg4" => VlcFourcc::from_bytes(*b"mp4v"),
        "mpgv" | "mpeg2" | "mp2v" => VlcFourcc::from_bytes(*b"mpgv"),
        "mp4a" | "aac" => VlcFourcc::from_bytes(*b"mp4a"),
        "mpga" | "mp3" => VlcFourcc::from_bytes(*b"mpga"),
        "opus" => VlcFourcc::from_bytes(*b"Opus"),
        "vorb" | "vorbis" => VlcFourcc::from_bytes(*b"vorb"),
        "flac" => VlcFourcc::from_bytes(*b"flac"),
        "a52" | "ac3" | "ac-3" => VlcFourcc::from_bytes(*b"a52 "),
        "eac3" | "ec-3" => VlcFourcc::from_bytes(*b"eac3"),
        "dts" => VlcFourcc::from_bytes(*b"dts "),
        "alac" => VlcFourcc::from_bytes(*b"alac"),
        "subt" | "srt" => VlcFourcc::from_bytes(*b"subt"),
        _ => {
            let bytes = codec.as_bytes();
            let mut buf = [b' '; 4];
            let len = bytes.len().min(4);
            buf[..len].copy_from_slice(&bytes[..len]);
            VlcFourcc::from_bytes(buf)
        }
    }
}

/// Returns a human-readable codec description (`vlc_fourcc_GetDescription`).
pub fn vlc_fourcc_get_description(_category: EsCategory, fourcc: VlcFourcc) -> &'static str {
    match &fourcc.to_bytes() {
        b"h264" | b"avc1" => "H264 - MPEG-4 AVC (part 10)",
        b"hevc" | b"hvc1" | b"hev1" => "MPEG-H Part2/HEVC (H.265)",
        b"av01" => "AOMedia's AV1 Video",
        b"VP80" => "Google VP8 Video",
        b"VP90" => "Google VP9 Video",
        b"mp4v" => "MPEG-4 Video",
        b"mpgv" => "MPEG-1/2 Video",
        b"mp4a" => "MPEG AAC Audio",
        b"mpga" => "MPEG Audio layer 1/2/3",
        b"Opus" => "Opus Audio",
        b"vorb" => "Vorbis Audio",
        b"flac" => "FLAC (Free Lossless Audio Codec)",
        b"a52 " => "A52 Audio (aka AC3)",
        b"eac3" => "A/52 B Audio (aka E-AC3)",
        b"dts " => "DTS Audio",
        b"alac" => "Apple Lossless Audio Codec",
        b"subt" => "Text subtitles with various tags",
        _ => "Unknown",
    }
}

// ---------------------------------------------------------------------------
// Protocols (Traits)
// ---------------------------------------------------------------------------

/// `VLCLocallyManipulableItemProtocol`
pub trait VlcLocallyManipulableItem {
    fn reveal_in_finder(&self);
    fn move_to_trash(&self);
}

/// Enum wrapper corresponding to `id<VLCMediaLibraryItemProtocol>` for actionable detail
/// references and heterogeneous genre enumeration.
#[derive(Debug, Clone)]
pub enum VlcMediaLibraryAnyItem {
    MediaItem(VlcMediaLibraryMediaItem),
    Artist(VlcMediaLibraryArtist),
    Album(VlcMediaLibraryAlbum),
    Genre(VlcMediaLibraryGenre),
    Group(VlcMediaLibraryGroup),
    Playlist(VlcMediaLibraryPlaylist),
    Show(VlcMediaLibraryShow),
    Movie(VlcMediaLibraryMovie),
    Dummy(VlcMediaLibraryDummyItem),
}

impl VlcMediaLibraryAnyItem {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::MediaItem(v) => v.library_id(),
            Self::Artist(v) => v.library_id(),
            Self::Album(v) => v.library_id(),
            Self::Genre(v) => v.library_id(),
            Self::Group(v) => v.library_id(),
            Self::Playlist(v) => v.library_id(),
            Self::Show(v) => v.library_id(),
            Self::Movie(v) => v.library_id(),
            Self::Dummy(v) => v.library_id(),
        }
    }

    pub fn display_string(&self) -> String {
        match self {
            Self::MediaItem(v) => v.display_string(),
            Self::Artist(v) => v.display_string(),
            Self::Album(v) => v.display_string(),
            Self::Genre(v) => v.display_string(),
            Self::Group(v) => v.display_string(),
            Self::Playlist(v) => v.display_string(),
            Self::Show(v) => v.display_string(),
            Self::Movie(v) => v.display_string(),
            Self::Dummy(v) => v.display_string(),
        }
    }

    pub fn enumerate_media_items<F>(&self, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        match self {
            Self::MediaItem(v) => v.enumerate_media_items(f),
            Self::Artist(v) => v.enumerate_media_items(f),
            Self::Album(v) => v.enumerate_media_items(f),
            Self::Genre(v) => v.enumerate_media_items(f),
            Self::Group(v) => v.enumerate_media_items(f),
            Self::Playlist(v) => v.enumerate_media_items(f),
            Self::Show(v) => v.enumerate_media_items(f),
            Self::Movie(v) => v.enumerate_media_items(f),
            Self::Dummy(v) => v.enumerate_media_items(f),
        }
    }
}

/// `VLCMediaLibraryItemProtocol`
pub trait VlcMediaLibraryItem: VlcLocallyManipulableItem {
    fn library_id(&self) -> i64;
    fn small_artwork_generated(&self) -> bool;
    fn small_artwork_mrl(&self) -> Option<String>;
    fn display_string(&self) -> String;
    fn is_file_backed(&self) -> bool {
        true
    }
    fn primary_detail_string(&self) -> String;
    fn secondary_detail_string(&self) -> String;
    fn duration_string(&self) -> String;
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.media_items().into_iter().next()
    }
    fn primary_actionable_detail(&self) -> bool;
    fn primary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        None
    }
    fn secondary_actionable_detail(&self) -> bool;
    fn secondary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        None
    }
    fn labels(&self) -> Vec<String>;
    fn favorited(&self) -> bool {
        let items = self.media_items();
        !items.is_empty() && items.iter().all(|item| item.favorited())
    }
    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()>;
    fn toggle_favorite(&mut self) -> VlcResult<()> {
        let next = !self.favorited();
        self.set_favorite(next)
    }
    fn enumerate_media_items<F>(&self, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        for item in &self.media_items() {
            let mut stop = false;
            f(item, &mut stop);
            if stop {
                break;
            }
        }
    }
    fn iterate_media_items<F>(&self, mut f: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        self.enumerate_media_items(&mut |item, _stop| f(item));
    }
}

/// `VLCMediaLibraryContainerItem`
pub trait VlcMediaLibraryContainerItem: VlcMediaLibraryItem {
    fn container_updated_notification(&self) -> &'static str;
    fn container_deleted_notification(&self) -> &'static str;
}

/// `VLCMediaLibraryAudioGroupProtocol`
pub trait VlcMediaLibraryAudioGroup: VlcMediaLibraryItem {
    fn number_of_tracks(&self) -> u32;
    fn artists(&self) -> Vec<VlcMediaLibraryArtist>;
    fn albums(&self) -> Vec<VlcMediaLibraryAlbum>;
    fn genres(&self) -> Vec<VlcMediaLibraryGenre>;
    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType;
}

// ---------------------------------------------------------------------------
// Data Model Types
// ---------------------------------------------------------------------------

/// `VLCMediaLibraryFile`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
    pub last_modification_date: i64,
}

impl VlcMediaLibraryFile {
    pub fn from_raw(file: &VlcMlFile) -> Self {
        Self {
            mrl: file.mrl.clone(),
            file_type: file.file_type,
            external: file.external,
            removable: file.removable,
            present: file.present,
            last_modification_date: file.last_modification_date,
        }
    }

    pub fn file_url(&self) -> Option<&str> {
        if self.mrl.is_empty() {
            None
        } else {
            Some(&self.mrl)
        }
    }

    pub fn readable_file_type(&self) -> &'static str {
        match self.file_type {
            VlcMlFileType::Main => "Main",
            VlcMlFileType::Part => "Part",
            VlcMlFileType::Playlist => "Playlist",
            VlcMlFileType::Subtitle => "Subtitle",
            VlcMlFileType::Soundtrack => "Soundtrack",
            VlcMlFileType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for VlcMediaLibraryFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCMediaLibraryFile — type: {}, MRL: {}",
            self.file_type as i32, self.mrl
        )
    }
}

/// `VLCMediaLibraryTrack`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryTrack {
    pub codec: String,
    pub language: String,
    pub track_description: String,
    pub resolution_label: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub number_of_audio_channels: u32,
    pub audio_sample_rate: u32,
    pub video_height: u32,
    pub video_width: u32,
    pub source_aspect_ratio: u32,
    pub source_aspect_ratio_denominator: u32,
    pub frame_rate: u32,
    pub frame_rate_denominator: u32,
}

impl VlcMediaLibraryTrack {
    pub fn from_raw(track: &VlcMlMediaTrack) -> Self {
        let (number_of_audio_channels, audio_sample_rate) = match track.details {
            VlcMlMediaTrackDetails::Audio {
                nb_channels,
                sample_rate,
            } => (nb_channels, sample_rate),
            _ => (0, 0),
        };
        let (
            video_height,
            video_width,
            source_aspect_ratio,
            source_aspect_ratio_denominator,
            frame_rate,
            frame_rate_denominator,
        ) = match track.details {
            VlcMlMediaTrackDetails::Video {
                height,
                width,
                sar_num,
                sar_den,
                fps_num,
                fps_den,
            } => (height, width, sar_num, sar_den, fps_num, fps_den),
            _ => (0, 0, 0, 0, 0, 0),
        };

        let resolution_label = if track.track_type == VlcMlTrackType::Video {
            resolution_label_for_dimensions(video_width, video_height).map(str::to_string)
        } else {
            None
        };

        Self {
            codec: track.codec.clone(),
            language: track.language.clone(),
            track_description: track.description.clone(),
            resolution_label,
            track_type: track.track_type,
            bitrate: track.bitrate,
            number_of_audio_channels,
            audio_sample_rate,
            video_height,
            video_width,
            source_aspect_ratio,
            source_aspect_ratio_denominator,
            frame_rate,
            frame_rate_denominator,
        }
    }

    pub fn readable_codec_name(&self) -> &'static str {
        let fourcc = vlc_fourcc_from_codec_string(&self.codec);
        vlc_fourcc_get_description(EsCategory::Unknown, fourcc)
    }

    pub fn readable_track_type(&self) -> &'static str {
        match self.track_type {
            VlcMlTrackType::Audio => "Audio",
            VlcMlTrackType::Video => "Video",
            VlcMlTrackType::Unknown | VlcMlTrackType::Subtitle => "Unknown",
        }
    }
}

impl fmt::Display for VlcMediaLibraryTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCMediaLibraryTrack — type: {}, codec {}",
            self.track_type as i32, self.codec
        )
    }
}

/// `VLCMediaLibraryShowEpisode`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_number: u32,
    pub season_number: u32,
}

impl VlcMediaLibraryShowEpisode {
    pub fn from_raw(ep: &VlcMlShowEpisode) -> Self {
        Self {
            summary: ep.summary.clone(),
            tvdb_id: ep.tvdb_id.clone(),
            episode_number: ep.episode_nb,
            season_number: ep.season_number,
        }
    }
}

fn fetch_labels(library: &Option<SharedMediaLibrary>, library_id: i64) -> Vec<String> {
    let Some(ml) = library else {
        return Vec::new();
    };
    ml.read()
        .map(|g| g.list_media_labels(library_id))
        .unwrap_or_default()
}

fn unique_genres_for_items(
    library: &Option<SharedMediaLibrary>,
    items: &[VlcMediaLibraryMediaItem],
) -> Vec<VlcMediaLibraryGenre> {
    let Some(ml) = library else {
        return Vec::new();
    };
    let mut seen_ids = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let genre_id = item.genre_id;
        if !seen_ids.insert(genre_id) {
            continue;
        }
        if let Some(genre) = VlcMediaLibraryGenre::with_id(ml, genre_id) {
            out.push(genre);
        }
    }
    out
}

fn set_favorite_for_media_items(items: &mut [VlcMediaLibraryMediaItem], favorite: bool) -> VlcResult<()> {
    if items.is_empty() {
        return Err(VlcError::Generic("no child media items".to_string()));
    }
    let mut last_err: Option<VlcError> = None;
    for item in items {
        if let Err(err) = item.set_favorite(favorite) {
            last_err = Some(err);
        }
    }
    match last_err {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

/// `VLCMediaLibraryArtist`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub name: String,
    pub short_biography: String,
    pub music_brainz_id: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub favorited: bool,
    library: Option<SharedMediaLibrary>,
    cached_genres: Option<Vec<VlcMediaLibraryGenre>>,
    cached_genre_string: Option<String>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryArtist {
    pub fn with_id(library: &SharedMediaLibrary, artist_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_artist(artist_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(artist: &VlcMlArtist, library: Option<SharedMediaLibrary>) -> Self {
        let small_artwork_mrl = artist.small_thumbnail.mrl.clone();
        let small_artwork_generated = small_artwork_mrl.is_some();
        Self {
            library_id: artist.id,
            small_artwork_generated,
            small_artwork_mrl,
            primary_actionable_detail: false,
            secondary_actionable_detail: true,
            name: artist.name.clone(),
            short_biography: artist.shortbio.clone(),
            music_brainz_id: artist.mb_id.clone(),
            number_of_albums: artist.nb_album,
            number_of_tracks: artist.nb_tracks,
            number_of_present_tracks: artist.nb_present_tracks,
            favorited: artist.is_favorite,
            library,
            cached_genres: None,
            cached_genre_string: None,
            cached_labels: None,
        }
    }

    pub fn genre_string(&mut self) -> String {
        if self
            .cached_genre_string
            .as_deref()
            .unwrap_or_default()
            .is_empty()
        {
            let genres = self.genres_cached();
            let s = genre_array_display_string(&genres);
            self.cached_genre_string = Some(s);
        }
        self.cached_genre_string.clone().unwrap_or_default()
    }

    fn genres_cached(&mut self) -> Vec<VlcMediaLibraryGenre> {
        if let Some(ref g) = self.cached_genres {
            return g.clone();
        }
        let g = unique_genres_for_items(&self.library, &self.media_items());
        self.cached_genres = Some(g.clone());
        g
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryArtist {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Artist".to_string()
        } else {
            self.name.clone()
        }
    }

    fn primary_detail_string(&self) -> String {
        self.duration_string()
    }

    fn secondary_detail_string(&self) -> String {
        if let Some(ref cached) = self.cached_genre_string {
            if !cached.is_empty() {
                return cached.clone();
            }
        }
        genre_array_display_string(&self.genres())
    }

    fn duration_string(&self) -> String {
        let album_str = plural_count("album", "albums", self.number_of_albums as usize);
        let song_str = plural_count("song", "songs", self.number_of_tracks as usize);
        format!("{album_str}, {song_str}")
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_artist_tracks(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        self.primary_actionable_detail
    }

    fn secondary_actionable_detail(&self) -> bool {
        self.secondary_actionable_detail
    }

    fn secondary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        self.genres()
            .into_iter()
            .next()
            .map(VlcMediaLibraryAnyItem::Genre)
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.artist_set_favorite(self.library_id, favorite)?;
        self.favorited = favorite;
        Ok(())
    }

    fn enumerate_media_items<F>(&self, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut should_stop = false;
        for album in self.albums() {
            if should_stop {
                break;
            }
            album.enumerate_media_items(&mut |item, stop| {
                if should_stop {
                    *stop = true;
                    return;
                }
                f(item, stop);
                if *stop {
                    should_stop = true;
                }
            });
        }
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryArtist {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn artists(&self) -> Vec<VlcMediaLibraryArtist> {
        vec![self.clone()]
    }

    fn albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_artist_albums(self.library_id)
            .iter()
            .map(|a| VlcMediaLibraryAlbum::from_raw(a, Some(Arc::clone(ml))))
            .collect()
    }

    fn genres(&self) -> Vec<VlcMediaLibraryGenre> {
        if let Some(ref g) = self.cached_genres {
            return g.clone();
        }
        unique_genres_for_items(&self.library, &self.media_items())
    }

    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Artist
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryArtist {
    fn container_updated_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_ARTIST_UPDATED
    }

    fn container_deleted_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_ARTIST_DELETED
    }
}

/// `VLCMediaLibraryAlbum`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub duration: i64,
    pub year: u32,
    pub favorited: bool,
    library: Option<SharedMediaLibrary>,
    cached_genres: Option<Vec<VlcMediaLibraryGenre>>,
    cached_genre_string: Option<String>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryAlbum {
    pub fn with_id(library: &SharedMediaLibrary, album_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_album(album_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(album: &VlcMlAlbum, library: Option<SharedMediaLibrary>) -> Self {
        let small_artwork_mrl = album.small_thumbnail.mrl.clone();
        let small_artwork_generated = small_artwork_mrl.is_some();
        Self {
            library_id: album.id,
            small_artwork_generated,
            small_artwork_mrl,
            primary_actionable_detail: true,
            secondary_actionable_detail: true,
            title: album.title.clone(),
            summary: album.summary.clone(),
            artist_name: album.artist.clone(),
            artist_id: album.artist_id,
            number_of_tracks: album.nb_tracks,
            number_of_present_tracks: album.nb_present_tracks,
            duration: album.duration,
            year: album.year,
            favorited: album.is_favorite,
            library,
            cached_genres: None,
            cached_genre_string: None,
            cached_labels: None,
        }
    }

    pub fn genre_string(&mut self) -> String {
        if self
            .cached_genre_string
            .as_deref()
            .unwrap_or_default()
            .is_empty()
        {
            let genres = self.genres();
            self.cached_genres = Some(genres.clone());
            self.cached_genre_string = Some(genre_array_display_string(&genres));
        }
        self.cached_genre_string.clone().unwrap_or_default()
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryAlbum {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        if self.title.is_empty() {
            "Unknown Album".to_string()
        } else {
            self.title.clone()
        }
    }

    fn primary_detail_string(&self) -> String {
        self.artist_name.clone()
    }

    fn secondary_detail_string(&self) -> String {
        if let Some(ref cached) = self.cached_genre_string {
            if !cached.is_empty() {
                return cached.clone();
            }
        }
        genre_array_display_string(&self.genres())
    }

    fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_album_tracks(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        self.primary_actionable_detail
    }

    fn primary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        let ml = self.library.as_ref()?;
        VlcMediaLibraryArtist::with_id(ml, self.artist_id).map(VlcMediaLibraryAnyItem::Artist)
    }

    fn secondary_actionable_detail(&self) -> bool {
        self.secondary_actionable_detail
    }

    fn secondary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        self.genres()
            .into_iter()
            .next()
            .map(VlcMediaLibraryAnyItem::Genre)
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.album_set_favorite(self.library_id, favorite)?;
        self.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryAlbum {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn artists(&self) -> Vec<VlcMediaLibraryArtist> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        VlcMediaLibraryArtist::with_id(ml, self.artist_id)
            .into_iter()
            .collect()
    }

    fn albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        vec![self.clone()]
    }

    fn genres(&self) -> Vec<VlcMediaLibraryGenre> {
        if let Some(ref g) = self.cached_genres {
            return g.clone();
        }
        unique_genres_for_items(&self.library, &self.media_items())
    }

    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryAlbum {
    fn container_updated_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_ALBUM_UPDATED
    }

    fn container_deleted_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_ALBUM_DELETED
    }
}

/// `VLCMediaLibraryGenre`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub name: String,
    pub number_of_tracks: u32,
    pub favorited: bool,
    library: Option<SharedMediaLibrary>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryGenre {
    pub fn with_id(library: &SharedMediaLibrary, genre_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_genre(genre_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(genre: &VlcMlGenre, library: Option<SharedMediaLibrary>) -> Self {
        let small_artwork_mrl = genre.small_thumbnail.mrl.clone();
        let small_artwork_generated = small_artwork_mrl.is_some();
        Self {
            library_id: genre.id,
            small_artwork_generated,
            small_artwork_mrl,
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            name: genre.name.clone(),
            number_of_tracks: genre.nb_tracks,
            favorited: genre.is_favorite,
            library,
            cached_labels: None,
        }
    }

    pub fn iterate_media_items_ordered_by<F>(&self, parent_type: VlcMlParentType, mut f: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        self.enumerate_media_items_ordered_by(parent_type, &mut |item, _stop| f(item));
    }

    pub fn enumerate_media_items_ordered_by<F>(&self, parent_type: VlcMlParentType, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let child_items: Vec<VlcMediaLibraryAnyItem> = match parent_type {
            VlcMlParentType::Artist => self
                .artists()
                .into_iter()
                .map(VlcMediaLibraryAnyItem::Artist)
                .collect(),
            VlcMlParentType::Album => self
                .albums()
                .into_iter()
                .map(VlcMediaLibraryAnyItem::Album)
                .collect(),
            _ => self
                .media_items()
                .into_iter()
                .map(VlcMediaLibraryAnyItem::MediaItem)
                .collect(),
        };

        let mut should_stop = false;
        for child in child_items {
            if should_stop {
                break;
            }
            child.enumerate_media_items(&mut |item, stop| {
                if should_stop {
                    *stop = true;
                    return;
                }
                f(item, stop);
                if *stop {
                    should_stop = true;
                }
            });
        }
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGenre {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Genre".to_string()
        } else {
            self.name.clone()
        }
    }

    fn primary_detail_string(&self) -> String {
        self.duration_string()
    }

    fn secondary_detail_string(&self) -> String {
        String::new()
    }

    fn duration_string(&self) -> String {
        plural_count("song", "songs", self.number_of_tracks as usize)
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_genre_tracks(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        self.primary_actionable_detail
    }

    fn secondary_actionable_detail(&self) -> bool {
        self.secondary_actionable_detail
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.genre_set_favorite(self.library_id, favorite)?;
        self.favorited = favorite;
        Ok(())
    }

    fn enumerate_media_items<F>(&self, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        self.enumerate_media_items_ordered_by(VlcMlParentType::Album, f);
    }
}

impl VlcMediaLibraryAudioGroup for VlcMediaLibraryGenre {
    fn number_of_tracks(&self) -> u32 {
        self.number_of_tracks
    }

    fn artists(&self) -> Vec<VlcMediaLibraryArtist> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_genre_artists(self.library_id)
            .iter()
            .map(|a| VlcMediaLibraryArtist::from_raw(a, Some(Arc::clone(ml))))
            .collect()
    }

    fn albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_genre_albums(self.library_id)
            .iter()
            .map(|a| VlcMediaLibraryAlbum::from_raw(a, Some(Arc::clone(ml))))
            .collect()
    }

    fn genres(&self) -> Vec<VlcMediaLibraryGenre> {
        vec![self.clone()]
    }

    fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Genre
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryGenre {
    fn container_updated_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_GENRE_UPDATED
    }

    fn container_deleted_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_GENRE_DELETED
    }
}

/// `VLCMediaLibraryGroup`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryGroup {
    pub library_id: i64,
    pub name: String,
    pub number_of_total_items: usize,
    pub number_of_video_items: usize,
    pub number_of_audio_items: usize,
    pub number_of_unknown_items: usize,
    pub number_of_present_total_items: usize,
    pub number_of_present_video_items: usize,
    pub number_of_present_audio_items: usize,
    pub number_of_present_unknown_items: usize,
    pub number_of_seen_items: usize,
    pub number_of_present_seen_items: usize,
    pub duration: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
    library: Option<SharedMediaLibrary>,
    group_media_items: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryGroup {
    pub fn with_id(library: &SharedMediaLibrary, library_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_group(library_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(group: &VlcMlGroup, library: Option<SharedMediaLibrary>) -> Self {
        Self {
            library_id: group.id,
            name: group.name.clone(),
            number_of_total_items: group.nb_total_media,
            number_of_video_items: group.nb_video,
            number_of_audio_items: group.nb_audio,
            number_of_unknown_items: group.nb_unknown,
            number_of_present_total_items: group.nb_present_media,
            number_of_present_video_items: group.nb_present_video,
            number_of_present_audio_items: group.nb_present_audio,
            number_of_present_unknown_items: group.nb_present_unknown,
            number_of_seen_items: group.nb_seen,
            number_of_present_seen_items: group.nb_present_seen,
            duration: group.duration,
            creation_date: group.creation_date,
            last_modification_date: group.last_modification_date,
            library,
            group_media_items: None,
            cached_labels: None,
        }
    }

    /// Mutable accessor that populates the lazy `group_media_items` cache when empty
    /// or mismatched with `number_of_total_items`.
    pub fn media_items_cached(&mut self) -> Vec<VlcMediaLibraryMediaItem> {
        if self.number_of_total_items == 0 {
            return Vec::new();
        }
        let needs_refresh = match self.group_media_items {
            None => true,
            Some(ref items) => items.len() != self.number_of_total_items,
        };
        if needs_refresh {
            self.group_media_items = Some(self.media_items());
        }
        self.group_media_items.clone().unwrap_or_default()
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGroup {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGroup {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        false
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        None
    }

    fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Group".to_string()
        } else {
            self.name.clone()
        }
    }

    fn primary_detail_string(&self) -> String {
        plural_count("item", "items", self.number_of_total_items)
    }

    fn secondary_detail_string(&self) -> String {
        self.duration_string()
    }

    fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        if self.number_of_total_items == 0 {
            return Vec::new();
        }
        if let Some(ref cached) = self.group_media_items {
            if cached.len() == self.number_of_total_items {
                return cached.clone();
            }
        }
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_group_media(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        false
    }

    fn secondary_actionable_detail(&self) -> bool {
        false
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let mut items = self.media_items_cached();
        set_favorite_for_media_items(&mut items, favorite)
    }
}

/// `VLCMediaLibraryPlaylist`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration_string: String,
    pub mrl: String,
    pub number_of_media: u32,
    pub number_of_audios: u32,
    pub number_of_videos: u32,
    pub number_of_unknowns: u32,
    pub number_of_present_media: u32,
    pub number_of_present_audios: u32,
    pub number_of_present_videos: u32,
    pub number_of_present_unknowns: u32,
    pub creation_date: i64,
    pub duration: i64,
    pub number_duration_unknown: u32,
    pub read_only: bool,
    pub favorited: bool,
    library: Option<SharedMediaLibrary>,
    cached_media_items: Option<Vec<VlcMediaLibraryMediaItem>>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryPlaylist {
    pub fn for_library_id(library: &SharedMediaLibrary, library_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_playlist(library_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(playlist: &VlcMlPlaylist, library: Option<SharedMediaLibrary>) -> Self {
        let number_of_media = playlist.nb_media;
        let primary_detail_string = if number_of_media == 0 {
            "No item".to_string()
        } else {
            plural_count("item", "items", number_of_media as usize)
        };
        Self {
            library_id: playlist.id,
            small_artwork_generated: playlist.artwork_mrl.is_some(),
            small_artwork_mrl: playlist.artwork_mrl.clone(),
            display_string: playlist.name.clone(),
            primary_detail_string,
            duration_string: string_with_time_from_milliseconds(playlist.duration),
            mrl: playlist.mrl.clone(),
            number_of_media,
            number_of_audios: playlist.nb_audio,
            number_of_videos: playlist.nb_video,
            number_of_unknowns: playlist.nb_unknown,
            number_of_present_media: playlist.nb_present_media,
            number_of_present_audios: playlist.nb_present_audio,
            number_of_present_videos: playlist.nb_present_video,
            number_of_present_unknowns: playlist.nb_present_unknown,
            creation_date: playlist.creation_date,
            duration: playlist.duration,
            number_duration_unknown: playlist.nb_duration_unknown,
            read_only: playlist.is_read_only,
            favorited: playlist.is_favorite,
            library,
            cached_media_items: None,
            cached_labels: None,
        }
    }

    pub fn media_items_cached(&mut self) -> Vec<VlcMediaLibraryMediaItem> {
        if self.cached_media_items.is_none() {
            self.cached_media_items = Some(self.media_items());
        }
        self.cached_media_items.clone().unwrap_or_default()
    }

    pub fn update_playback_state_for_cached_media_item(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
    ) {
        if let Some(ref mut items) = self.cached_media_items {
            for item in items.iter_mut() {
                if item.library_id == media_item.library_id {
                    item.update_playback_state_from_media_item(media_item);
                }
            }
        }
    }

    pub fn remove_media_items_at_positions(&mut self, positions: &[usize]) -> VlcResult<()> {
        if positions.is_empty() {
            return Ok(());
        }
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let ranges = fold_positions_to_descending_ranges(positions);
        {
            let mut guard = ml
                .write()
                .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
            for (start, len) in ranges {
                guard.playlist_remove(self.library_id, start as u32, len as u32)?;
            }
        }
        self.cached_media_items = None;
        Ok(())
    }

    pub fn rename_to(&mut self, name: &str) -> bool {
        if self.read_only || name.is_empty() {
            return false;
        }
        let Some(ref ml) = self.library else {
            return false;
        };
        let Ok(mut guard) = ml.write() else {
            return false;
        };
        if guard.playlist_rename(self.library_id, name).is_err() {
            return false;
        }
        self.display_string = name.to_string();
        true
    }

    pub fn append_media_items(&mut self, media_items: &[VlcMediaLibraryMediaItem]) -> bool {
        if self.read_only || media_items.is_empty() {
            return false;
        }
        let Some(ref ml) = self.library else {
            return false;
        };
        let media_ids: Vec<i64> = media_items.iter().map(|m| m.library_id).collect();
        let Ok(mut guard) = ml.write() else {
            return false;
        };
        if guard.playlist_append(self.library_id, &media_ids).is_err() {
            return false;
        }
        self.cached_media_items = None;
        true
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryPlaylist {
    fn reveal_in_finder(&self) {
        if self.mrl.is_empty() || file_url_path(&self.mrl).is_none() {
            return;
        }
        if let Some(ref ml) = self.library {
            if let Ok(mut guard) = ml.write() {
                guard.reveal_file_url(&self.mrl);
            }
        }
    }

    fn move_to_trash(&self) {
        if !self.mrl.is_empty() {
            if let Some(path) = file_url_path(&self.mrl) {
                if let Some(ref ml) = self.library {
                    if let Ok(mut guard) = ml.write() {
                        if guard.local_file_exists(path)
                            && guard.trash_file_url(&self.mrl).is_ok()
                        {
                            return;
                        }
                    }
                }
            }
        }

        if let Some(ref ml) = self.library {
            if let Ok(mut guard) = ml.write() {
                let _ = guard.playlist_delete(self.library_id);
            }
        }
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn is_file_backed(&self) -> bool {
        if self.mrl.is_empty() {
            return false;
        }
        let Some(path) = file_url_path(&self.mrl) else {
            return false;
        };
        let Some(ref ml) = self.library else {
            return false;
        };
        ml.read()
            .map(|g| g.local_file_exists(path))
            .unwrap_or(false)
    }

    fn primary_detail_string(&self) -> String {
        self.primary_detail_string.clone()
    }

    fn secondary_detail_string(&self) -> String {
        String::new()
    }

    fn duration_string(&self) -> String {
        self.duration_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        if let Some(ref cached) = self.cached_media_items {
            return cached.clone();
        }
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_playlist_media(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        false
    }

    fn secondary_actionable_detail(&self) -> bool {
        false
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.playlist_set_favorite(self.library_id, favorite)?;
        self.favorited = favorite;
        Ok(())
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryPlaylist {
    fn container_updated_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_PLAYLIST_UPDATED
    }

    fn container_deleted_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_PLAYLIST_DELETED
    }
}

/// `VLCMediaLibraryMediaItem`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub favorited: bool,
    pub is_file_backed: bool,

    pub media_type: VlcMlMediaType,
    pub media_sub_type: VlcMlMediaSubType,
    pub files: Vec<VlcMediaLibraryFile>,
    pub tracks: Vec<VlcMediaLibraryTrack>,
    pub first_video_track: Option<VlcMediaLibraryTrack>,

    pub year: i32,
    pub duration: i64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub progress: f32,
    pub title: String,

    pub show_episode: Option<VlcMediaLibraryShowEpisode>,
    pub movie: Option<Box<VlcMediaLibraryMovie>>,

    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,

    library: Option<SharedMediaLibrary>,
    cached_primary_detail_string: Option<String>,
    cached_secondary_detail_string: Option<String>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryMediaItem {
    pub fn for_library_id(library: &SharedMediaLibrary, library_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_media(library_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Arc::clone(library)))
    }

    pub fn for_url(library: &SharedMediaLibrary, url: &str) -> Option<Self> {
        if url.is_empty() {
            return None;
        }
        let guard = library.read().ok()?;
        let raw = guard.get_media_by_mrl(url)?;
        drop(guard);
        Some(Self::from_raw(&raw, Arc::clone(library)))
    }

    pub fn with_external_url(library: &SharedMediaLibrary, url: &str) -> Option<Self> {
        if url.is_empty() {
            return None;
        }
        let mut guard = library.write().ok()?;
        let raw = guard.new_external_media(url);
        drop(guard);
        Some(Self::from_raw(&raw, Arc::clone(library)))
    }

    pub fn with_stream_url(library: &SharedMediaLibrary, url: &str) -> Option<Self> {
        if url.is_empty() {
            return None;
        }
        let mut guard = library.write().ok()?;
        let raw = guard.new_stream(url);
        drop(guard);
        Some(Self::from_raw(&raw, Arc::clone(library)))
    }

    /// Serializes a slice of media items into a pasteboard payload (`encodeWithCoder:`).
    pub fn encode_pasteboard_data(items: &[Self]) -> Vec<u8> {
        let mut payload = String::new();
        for (idx, item) in items.iter().enumerate() {
            if idx > 0 {
                payload.push('\n');
            }
            payload.push_str(&format!(
                "{}={}",
                VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID, item.library_id
            ));
        }
        payload.into_bytes()
    }

    /// Deserializes media items from pasteboard payload (`mediaItemsFromPasteboardData:`).
    pub fn from_pasteboard_data(
        library: &SharedMediaLibrary,
        data: &[u8],
    ) -> Option<Vec<Self>> {
        let text = std::str::from_utf8(data).ok()?;
        let prefix = format!("{VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID}=");
        let mut items = Vec::new();
        for line in text.lines() {
            if line.is_empty() {
                continue;
            }
            let id_str = line.strip_prefix(&prefix)?;
            let id = id_str.parse::<i64>().ok()?;
            if let Some(item) = Self::for_library_id(library, id) {
                items.push(item);
            }
        }
        Some(items)
    }

    pub fn from_raw(media: &VlcMlMedia, library: SharedMediaLibrary) -> Self {
        let small_artwork_mrl = media.small_thumbnail.mrl.clone();
        let small_artwork_generated = small_artwork_mrl.is_some();
        let is_album_track = media.subtype == VlcMlMediaSubType::AlbumTrack;

        let files: Vec<VlcMediaLibraryFile> = media
            .files
            .iter()
            .map(VlcMediaLibraryFile::from_raw)
            .collect();

        let mut first_video_track = None;
        let tracks: Vec<VlcMediaLibraryTrack> = media
            .tracks
            .iter()
            .map(|t| {
                let track = VlcMediaLibraryTrack::from_raw(t);
                if track.track_type == VlcMlTrackType::Video && first_video_track.is_none() {
                    first_video_track = Some(track.clone());
                }
                track
            })
            .collect();

        let mut movie = None;
        let mut show_episode = None;
        let mut artist_id = 0;
        let mut album_id = 0;
        let mut genre_id = 0;
        let mut track_number = 0;
        let mut disc_number = 0;

        match media.subtype {
            VlcMlMediaSubType::Movie => {
                movie = Some(Box::new(VlcMediaLibraryMovie::from_raw(
                    media,
                    Some(Arc::clone(&library)),
                )));
            }
            VlcMlMediaSubType::ShowEpisode => {
                show_episode = media
                    .show_episode
                    .as_ref()
                    .map(VlcMediaLibraryShowEpisode::from_raw);
            }
            VlcMlMediaSubType::AlbumTrack => {
                if let Some(info) = media.album_track {
                    artist_id = info.artist_id;
                    album_id = info.album_id;
                    genre_id = info.genre_id;
                    track_number = info.track_nb;
                    disc_number = info.disc_nb;
                }
            }
            VlcMlMediaSubType::Unknown => {}
        }

        Self {
            library_id: media.id,
            small_artwork_generated,
            small_artwork_mrl,
            primary_actionable_detail: is_album_track,
            secondary_actionable_detail: is_album_track,
            favorited: media.is_favorite,
            is_file_backed: true,
            media_type: media.media_type,
            media_sub_type: media.subtype,
            files,
            tracks,
            first_video_track,
            year: media.year,
            duration: media.duration,
            play_count: media.playcount,
            last_played_date: media.last_played_date,
            progress: media.progress,
            title: media.title.clone(),
            show_episode,
            movie,
            artist_id,
            album_id,
            genre_id,
            track_number,
            disc_number,
            library: Some(library),
            cached_primary_detail_string: None,
            cached_secondary_detail_string: None,
            cached_labels: None,
        }
    }

    pub fn update_playback_state_from_media_item(&mut self, other: &Self) {
        debug_assert_eq!(self.library_id, other.library_id);
        self.play_count = other.play_count;
        self.last_played_date = other.last_played_date;
        self.progress = other.progress;
    }

    pub fn readable_media_type(&self) -> &'static str {
        match self.media_type {
            VlcMlMediaType::Audio => "Audio",
            VlcMlMediaType::Video => "Video",
            VlcMlMediaType::Unknown => "Unknown Media Type",
        }
    }

    pub fn readable_media_sub_type(&self) -> &'static str {
        match self.media_sub_type {
            VlcMlMediaSubType::Movie => "Movie",
            VlcMlMediaSubType::ShowEpisode => "Show Episode",
            VlcMlMediaSubType::AlbumTrack => "Album Track",
            VlcMlMediaSubType::Unknown => "Unknown Media Type",
        }
    }

    pub fn input_item(&self) -> Option<VlcLibraryInputItem> {
        let ml = self.library.as_ref()?;
        let guard = ml.read().ok()?;
        guard.get_input_item(self.library_id)
    }

    pub fn contextual_primary_detail_string(&self) -> Option<String> {
        match self.media_sub_type {
            VlcMlMediaSubType::ShowEpisode => self.input_item().and_then(|i| i.show_name),
            VlcMlMediaSubType::Movie => self.input_item().and_then(|i| i.director),
            VlcMlMediaSubType::AlbumTrack => self
                .library
                .as_ref()
                .and_then(|ml| ml.read().ok())
                .and_then(|g| g.artist_name_for_id(self.artist_id)),
            VlcMlMediaSubType::Unknown => None,
        }
    }

    pub fn contextual_secondary_detail_string(&self) -> Option<String> {
        match self.media_sub_type {
            VlcMlMediaSubType::ShowEpisode => {
                let info = self.show_episode.as_ref();
                let season = info.map(|e| e.season_number).unwrap_or(0);
                let episode = info.map(|e| e.episode_number).unwrap_or(0);
                Some(format!("Season {season}, Episode {episode}"))
            }
            VlcMlMediaSubType::AlbumTrack => {
                if let Some(ref ml) = self.library {
                    if let Some(genre) = VlcMediaLibraryGenre::with_id(ml, self.genre_id) {
                        return Some(genre_array_display_string(&[genre]));
                    }
                }
                self.input_item().and_then(|i| i.date)
            }
            VlcMlMediaSubType::Movie | VlcMlMediaSubType::Unknown => {
                self.input_item().and_then(|i| i.date)
            }
        }
    }

    pub fn mark_as_unplayed(&mut self) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.media_set_played(self.library_id, false)?;
        self.last_played_date = 0;
        self.play_count = 0;
        self.progress = -1.0;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Preference getters / setters
    // -----------------------------------------------------------------------

    pub fn set_integer_preference(&self, value: i32, key: VlcMlPlaybackState) -> VlcResult<()> {
        self.set_string_preference(&value.to_string(), key)
    }

    pub fn integer_preference_for_key(&self, key: VlcMlPlaybackState) -> i32 {
        self.string_preference_for_key(key)
            .trim()
            .parse::<i32>()
            .unwrap_or(0)
    }

    pub fn set_float_preference(&self, value: f32, key: VlcMlPlaybackState) -> VlcResult<()> {
        self.set_string_preference(&value.to_string(), key)
    }

    pub fn float_preference_for_key(&self, key: VlcMlPlaybackState) -> f32 {
        self.string_preference_for_key(key)
            .trim()
            .parse::<f32>()
            .unwrap_or(0.0)
    }

    pub fn set_string_preference(&self, value: &str, key: VlcMlPlaybackState) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.media_set_playback_state(self.library_id, key, Some(value))
    }

    pub fn string_preference_for_key(&self, key: VlcMlPlaybackState) -> String {
        let Some(ref ml) = self.library else {
            return String::new();
        };
        ml.read()
            .ok()
            .and_then(|g| g.media_get_playback_state(self.library_id, key))
            .unwrap_or_default()
    }

    pub fn rating(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::Rating)
    }
    pub fn set_rating(&self, rating: i32) -> VlcResult<()> {
        self.set_integer_preference(rating, VlcMlPlaybackState::Rating)
    }

    pub fn last_playback_rate(&self) -> f32 {
        self.float_preference_for_key(VlcMlPlaybackState::Speed)
    }
    pub fn set_last_playback_rate(&self, rate: f32) -> VlcResult<()> {
        self.set_float_preference(rate, VlcMlPlaybackState::Speed)
    }

    pub fn last_title(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::Title)
    }
    pub fn set_last_title(&self, title: i32) -> VlcResult<()> {
        self.set_integer_preference(title, VlcMlPlaybackState::Title)
    }

    pub fn last_chapter(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::Chapter)
    }
    pub fn set_last_chapter(&self, chapter: i32) -> VlcResult<()> {
        self.set_integer_preference(chapter, VlcMlPlaybackState::Chapter)
    }

    pub fn last_program(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::Program)
    }
    pub fn set_last_program(&self, program: i32) -> VlcResult<()> {
        self.set_integer_preference(program, VlcMlPlaybackState::Program)
    }

    pub fn last_video_track(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::VideoTrack)
    }
    pub fn set_last_video_track(&self, track: i32) -> VlcResult<()> {
        self.set_integer_preference(track, VlcMlPlaybackState::VideoTrack)
    }

    pub fn last_aspect_ratio(&self) -> String {
        self.string_preference_for_key(VlcMlPlaybackState::AspectRatio)
    }
    pub fn set_last_aspect_ratio(&self, ratio: &str) -> VlcResult<()> {
        self.set_string_preference(ratio, VlcMlPlaybackState::AspectRatio)
    }

    pub fn last_zoom(&self) -> String {
        self.string_preference_for_key(VlcMlPlaybackState::Zoom)
    }
    pub fn set_last_zoom(&self, zoom: &str) -> VlcResult<()> {
        self.set_string_preference(zoom, VlcMlPlaybackState::Zoom)
    }

    pub fn last_crop(&self) -> String {
        self.string_preference_for_key(VlcMlPlaybackState::Crop)
    }
    pub fn set_last_crop(&self, crop: &str) -> VlcResult<()> {
        self.set_string_preference(crop, VlcMlPlaybackState::Crop)
    }

    pub fn last_deinterlace_filter(&self) -> String {
        self.string_preference_for_key(VlcMlPlaybackState::Deinterlace)
    }
    pub fn set_last_deinterlace_filter(&self, filter: &str) -> VlcResult<()> {
        self.set_string_preference(filter, VlcMlPlaybackState::Deinterlace)
    }

    pub fn last_video_filters(&self) -> String {
        self.string_preference_for_key(VlcMlPlaybackState::VideoFilter)
    }
    pub fn set_last_video_filters(&self, filters: &str) -> VlcResult<()> {
        self.set_string_preference(filters, VlcMlPlaybackState::VideoFilter)
    }

    pub fn last_audio_track(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::AudioTrack)
    }
    pub fn set_last_audio_track(&self, track: i32) -> VlcResult<()> {
        self.set_integer_preference(track, VlcMlPlaybackState::AudioTrack)
    }

    pub fn last_gain(&self) -> f32 {
        self.float_preference_for_key(VlcMlPlaybackState::Gain)
    }
    pub fn set_last_gain(&self, gain: f32) -> VlcResult<()> {
        self.set_float_preference(gain, VlcMlPlaybackState::Gain)
    }

    pub fn last_audio_delay(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::AudioDelay)
    }
    pub fn set_last_audio_delay(&self, delay: i32) -> VlcResult<()> {
        self.set_integer_preference(delay, VlcMlPlaybackState::AudioDelay)
    }

    pub fn last_subtitle_track(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::SubtitleTrack)
    }
    pub fn set_last_subtitle_track(&self, track: i32) -> VlcResult<()> {
        self.set_integer_preference(track, VlcMlPlaybackState::SubtitleTrack)
    }

    pub fn last_subtitle_delay(&self) -> i32 {
        self.integer_preference_for_key(VlcMlPlaybackState::SubtitleDelay)
    }
    pub fn set_last_subtitle_delay(&self, delay: i32) -> VlcResult<()> {
        self.set_integer_preference(delay, VlcMlPlaybackState::SubtitleDelay)
    }
}

impl fmt::Display for VlcMediaLibraryMediaItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCMediaLibraryMediaItem — title: {}, ID: {}, type: {}, artwork: {}",
            self.title,
            self.library_id,
            self.media_type as i32,
            self.small_artwork_mrl.as_deref().unwrap_or("(null)")
        )
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.files.first() {
            if !first.mrl.is_empty() {
                if let Some(ref ml) = self.library {
                    if let Ok(mut guard) = ml.write() {
                        guard.reveal_file_url(&first.mrl);
                    }
                }
            }
        }
    }

    fn move_to_trash(&self) {
        let Some(ref ml) = self.library else {
            return;
        };
        let input_mrl = self.input_item().map(|i| i.mrl);
        if let Ok(mut guard) = ml.write() {
            for file in &self.files {
                if let Some(url) = file.file_url() {
                    let _ = guard.trash_file_url(url);
                }
            }
            if let Some(mrl) = input_mrl {
                if !mrl.is_empty() {
                    guard.reload_folders_for_mrl(&mrl);
                }
            }
        }
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        if self.title.is_empty() {
            "Unknown item".to_string()
        } else {
            self.title.clone()
        }
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn primary_detail_string(&self) -> String {
        if let Some(ref cached) = self.cached_primary_detail_string {
            if !cached.is_empty() {
                return cached.clone();
            }
        }
        match self.contextual_primary_detail_string() {
            Some(s) if !s.is_empty() => s,
            _ => self.duration_string(),
        }
    }

    fn secondary_detail_string(&self) -> String {
        if let Some(ref cached) = self.cached_secondary_detail_string {
            if !cached.is_empty() {
                return cached.clone();
            }
        }
        self.contextual_secondary_detail_string()
            .unwrap_or_default()
    }

    fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        vec![self.clone()]
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        Some(self.clone())
    }

    fn primary_actionable_detail(&self) -> bool {
        self.primary_actionable_detail
    }

    fn primary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        if self.media_sub_type == VlcMlMediaSubType::AlbumTrack {
            let ml = self.library.as_ref()?;
            return VlcMediaLibraryArtist::with_id(ml, self.artist_id)
                .map(VlcMediaLibraryAnyItem::Artist);
        }
        None
    }

    fn secondary_actionable_detail(&self) -> bool {
        self.secondary_actionable_detail
    }

    fn secondary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        if self.media_sub_type == VlcMlMediaSubType::AlbumTrack {
            let ml = self.library.as_ref()?;
            return VlcMediaLibraryGenre::with_id(ml, self.genre_id)
                .map(VlcMediaLibraryAnyItem::Genre);
        }
        None
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let Some(ref ml) = self.library else {
            return Err(VlcError::NoObj);
        };
        let mut guard = ml
            .write()
            .map_err(|_| VlcError::Generic("library lock poisoned".to_string()))?;
        guard.media_set_favorite(self.library_id, favorite)?;
        self.favorited = favorite;
        Ok(())
    }

    fn enumerate_media_items<F>(&self, f: &mut F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut stop = false;
        f(self, &mut stop);
    }
}

/// `VLCMediaLibraryShow`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration_string: String,
    pub name: String,
    pub summary: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
    library: Option<SharedMediaLibrary>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryShow {
    pub fn with_library_id(library: &SharedMediaLibrary, library_id: i64) -> Option<Self> {
        let guard = library.read().ok()?;
        let raw = guard.get_show(library_id)?;
        drop(guard);
        Some(Self::from_raw(&raw, Some(Arc::clone(library))))
    }

    pub fn from_raw(show: &VlcMlShow, library: Option<SharedMediaLibrary>) -> Self {
        let small_artwork_mrl = show.artwork_mrl.clone().unwrap_or_default();
        let small_artwork_generated = !small_artwork_mrl.is_empty();
        let season_str = plural_count("season", "seasons", show.nb_seasons as usize);
        let episode_str = plural_count("episode", "episodes", show.nb_episodes as usize);
        let primary_detail_string = format!("{season_str}, {episode_str}");
        let secondary_detail_string = format!("Released in {}", show.release_year);

        Self {
            library_id: show.id,
            small_artwork_generated,
            small_artwork_mrl,
            display_string: show.name.clone(),
            primary_detail_string,
            secondary_detail_string: secondary_detail_string.clone(),
            duration_string: secondary_detail_string,
            name: show.name.clone(),
            summary: show.summary.clone(),
            tvdb_id: show.tvdb_id.clone(),
            release_year: show.release_year,
            episode_count: show.nb_episodes,
            season_count: show.nb_seasons,
            library,
            cached_labels: None,
        }
    }

    pub fn episodes(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        let Ok(guard) = ml.read() else {
            return Vec::new();
        };
        guard
            .list_show_episodes(self.library_id)
            .iter()
            .map(|m| VlcMediaLibraryMediaItem::from_raw(m, Arc::clone(ml)))
            .collect()
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryShow {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        Some(self.small_artwork_mrl.clone())
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn primary_detail_string(&self) -> String {
        self.primary_detail_string.clone()
    }

    fn secondary_detail_string(&self) -> String {
        self.secondary_detail_string.clone()
    }

    fn duration_string(&self) -> String {
        self.duration_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.episodes()
    }

    fn primary_actionable_detail(&self) -> bool {
        false
    }

    fn secondary_actionable_detail(&self) -> bool {
        false
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let mut items = self.media_items();
        set_favorite_for_media_items(&mut items, favorite)
    }
}

impl VlcMediaLibraryContainerItem for VlcMediaLibraryShow {
    fn container_updated_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_SHOW_UPDATED
    }

    fn container_deleted_notification(&self) -> &'static str {
        VLC_LIBRARY_MODEL_SHOW_DELETED
    }
}

/// `VLCMediaLibraryMovie`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub display_string: String,
    pub primary_detail_string: String,
    pub secondary_detail_string: String,
    pub duration_string: String,
    pub summary: String,
    pub imdb_id: String,
    library: Option<SharedMediaLibrary>,
    cached_labels: Option<Vec<String>>,
}

impl VlcMediaLibraryMovie {
    pub fn from_raw(media: &VlcMlMedia, library: Option<SharedMediaLibrary>) -> Self {
        let small_artwork_mrl = media.small_thumbnail.mrl.clone();
        let small_artwork_generated = small_artwork_mrl.is_some();
        let (summary, imdb_id) = media
            .movie
            .as_ref()
            .map(|m| (m.summary.clone(), m.imdb_id.clone()))
            .unwrap_or_default();

        Self {
            library_id: media.id,
            small_artwork_generated,
            small_artwork_mrl,
            display_string: media.title.clone(),
            primary_detail_string: media.title.clone(),
            secondary_detail_string: String::new(),
            duration_string: string_with_time_from_milliseconds(media.duration),
            summary,
            imdb_id,
            library,
            cached_labels: None,
        }
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMovie {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMovie {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        self.small_artwork_mrl.clone()
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn primary_detail_string(&self) -> String {
        self.primary_detail_string.clone()
    }

    fn secondary_detail_string(&self) -> String {
        self.secondary_detail_string.clone()
    }

    fn duration_string(&self) -> String {
        self.duration_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        let Some(ref ml) = self.library else {
            return Vec::new();
        };
        VlcMediaLibraryMediaItem::for_library_id(ml, self.library_id)
            .into_iter()
            .collect()
    }

    fn primary_actionable_detail(&self) -> bool {
        false
    }

    fn secondary_actionable_detail(&self) -> bool {
        false
    }

    fn labels(&self) -> Vec<String> {
        if let Some(ref cached) = self.cached_labels {
            return cached.clone();
        }
        fetch_labels(&self.library, self.library_id)
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let mut items = self.media_items();
        set_favorite_for_media_items(&mut items, favorite)
    }
}

/// `VLCMediaLibraryEntryPoint`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub decoded_mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

impl VlcMediaLibraryEntryPoint {
    pub fn from_raw(folder: &VlcMlFolder) -> Self {
        Self {
            mrl: folder.mrl.clone(),
            decoded_mrl: vlc_uri_decode(&folder.mrl),
            is_present: folder.present,
            is_banned: folder.banned,
        }
    }
}

impl fmt::Display for VlcMediaLibraryEntryPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCMediaLibraryEntryPoint — MRL: {}, present: {}, banned: {}",
            self.mrl, self.is_present as i32, self.is_banned as i32
        )
    }
}

/// `VLCMediaLibraryDummyItem`
#[derive(Debug, Clone)]
pub struct VlcMediaLibraryDummyItem {
    pub display_string: String,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub duration_string: String,
    pub first_media_item: Option<VlcMediaLibraryMediaItem>,
    pub media_items: Vec<VlcMediaLibraryMediaItem>,
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub primary_actionable_detail: bool,
    pub primary_actionable_detail_library_item: Option<Box<VlcMediaLibraryAnyItem>>,
    pub secondary_actionable_detail: bool,
    pub secondary_actionable_detail_library_item: Option<Box<VlcMediaLibraryAnyItem>>,
    pub labels: Vec<String>,
    pub favorited: bool,
    pub is_file_backed: bool,
}

impl VlcMediaLibraryDummyItem {
    pub fn with_details(
        display_string: impl Into<String>,
        primary_detail_string: Option<String>,
        secondary_detail_string: Option<String>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            primary_detail_string,
            secondary_detail_string,
            duration_string: String::new(),
            first_media_item: None,
            media_items: Vec::new(),
            library_id: -1,
            small_artwork_generated: false,
            small_artwork_mrl: String::new(),
            primary_actionable_detail: false,
            primary_actionable_detail_library_item: None,
            secondary_actionable_detail: false,
            secondary_actionable_detail_library_item: None,
            labels: Vec::new(),
            favorited: false,
            is_file_backed: false,
        }
    }

    pub fn with_media_items(
        display_string: impl Into<String>,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        let detail_string = plural_count("item", "items", media_items.len());
        let mut item = Self::with_details(
            display_string,
            Some(detail_string),
            Some(String::new()),
        );
        item.first_media_item = media_items.first().cloned();
        item.media_items = media_items;
        item
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryDummyItem {
    fn reveal_in_finder(&self) {
        if let Some(first) = self.media_items.first() {
            first.reveal_in_finder();
        }
    }

    fn move_to_trash(&self) {
        self.iterate_media_items(|item| item.move_to_trash());
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryDummyItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<String> {
        Some(self.small_artwork_mrl.clone())
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn primary_detail_string(&self) -> String {
        self.primary_detail_string.clone().unwrap_or_default()
    }

    fn secondary_detail_string(&self) -> String {
        self.secondary_detail_string.clone().unwrap_or_default()
    }

    fn duration_string(&self) -> String {
        self.duration_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.media_items.clone()
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.first_media_item.clone()
    }

    fn primary_actionable_detail(&self) -> bool {
        self.primary_actionable_detail
    }

    fn primary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        self.primary_actionable_detail_library_item
            .as_deref()
            .cloned()
    }

    fn secondary_actionable_detail(&self) -> bool {
        self.secondary_actionable_detail
    }

    fn secondary_actionable_detail_library_item(&self) -> Option<VlcMediaLibraryAnyItem> {
        self.secondary_actionable_detail_library_item
            .as_deref()
            .cloned()
    }

    fn labels(&self) -> Vec<String> {
        self.labels.clone()
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn set_favorite(&mut self, favorite: bool) -> VlcResult<()> {
        let mut items = std::mem::take(&mut self.media_items);
        let res = set_favorite_for_media_items(&mut items, favorite);
        self.first_media_item = items.first().cloned();
        self.media_items = items;
        if res.is_ok() {
            self.favorited = favorite;
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_store() -> SharedMediaLibrary {
        let ml = MediaLibraryStore::shared();
        {
            let mut g = ml.write().unwrap();
            let artist_id = g.insert_artist(VlcMlArtist {
                id: 10,
                name: "Boards of Canada".to_string(),
                nb_album: 1,
                nb_tracks: 2,
                nb_present_tracks: 2,
                ..VlcMlArtist::default()
            });
            let genre_id = g.insert_genre(VlcMlGenre {
                id: 20,
                name: "Electronic".to_string(),
                nb_tracks: 2,
                ..VlcMlGenre::default()
            });
            let album_id = g.insert_album(VlcMlAlbum {
                id: 30,
                title: "Music Has the Right to Children".to_string(),
                artist: "Boards of Canada".to_string(),
                artist_id,
                nb_tracks: 2,
                nb_present_tracks: 2,
                duration: 425_000,
                year: 1998,
                ..VlcMlAlbum::default()
            });
            let m1 = g.insert_media(VlcMlMedia {
                id: 101,
                media_type: VlcMlMediaType::Audio,
                subtype: VlcMlMediaSubType::AlbumTrack,
                title: "Wildlife Analysis".to_string(),
                duration: 75_000,
                album_track: Some(VlcMlAlbumTrackInfo {
                    artist_id,
                    album_id,
                    genre_id,
                    track_nb: 1,
                    disc_nb: 1,
                }),
                files: vec![VlcMlFile {
                    mrl: "file:///music/01.flac".to_string(),
                    file_type: VlcMlFileType::Main,
                    present: true,
                    ..VlcMlFile::default()
                }],
                ..VlcMlMedia::default()
            });
            let m2 = g.insert_media(VlcMlMedia {
                id: 102,
                media_type: VlcMlMediaType::Audio,
                subtype: VlcMlMediaSubType::AlbumTrack,
                title: "An Eagle in Your Mind".to_string(),
                duration: 350_000,
                album_track: Some(VlcMlAlbumTrackInfo {
                    artist_id,
                    album_id,
                    genre_id,
                    track_nb: 2,
                    disc_nb: 1,
                }),
                ..VlcMlMedia::default()
            });
            g.set_artist_albums(artist_id, vec![album_id]);
            g.set_artist_tracks(artist_id, vec![m1, m2]);
            g.set_album_tracks(album_id, vec![m1, m2]);
            g.set_genre_relations(genre_id, vec![artist_id], vec![album_id], vec![m1, m2]);
            g.set_media_labels(m1, vec!["ambient".to_string(), "idm".to_string()]);
        }
        ml
    }

    #[test]
    fn resolution_labels_and_track_codecs() {
        assert_eq!(resolution_label_for_dimensions(7680, 4320), Some("8K"));
        assert_eq!(resolution_label_for_dimensions(2160, 3840), Some("4K"));
        assert_eq!(resolution_label_for_dimensions(1920, 800), Some("HD"));
        assert_eq!(resolution_label_for_dimensions(960, 540), Some("SD"));
        assert_eq!(resolution_label_for_dimensions(640, 480), None);

        let track = VlcMediaLibraryTrack::from_raw(&VlcMlMediaTrack {
            codec: "h264".to_string(),
            track_type: VlcMlTrackType::Video,
            details: VlcMlMediaTrackDetails::Video {
                height: 2160,
                width: 3840,
                sar_num: 1,
                sar_den: 1,
                fps_num: 24,
                fps_den: 1,
            },
            ..VlcMlMediaTrack::default()
        });
        assert_eq!(track.resolution_label.as_deref(), Some("4K"));
        assert_eq!(track.readable_track_type(), "Video");
        assert_eq!(track.readable_codec_name(), "H264 - MPEG-4 AVC (part 10)");
    }

    #[test]
    fn genre_display_and_duration_formatting() {
        let ml = sample_store();
        let make_genre = |id, name: &str| {
            VlcMediaLibraryGenre::from_raw(
                &VlcMlGenre {
                    id,
                    name: name.to_string(),
                    ..VlcMlGenre::default()
                },
                Some(Arc::clone(&ml)),
            )
        };
        assert_eq!(genre_array_display_string(&[]), "");
        assert_eq!(genre_array_display_string(&[make_genre(1, "Jazz")]), "Jazz");
        assert_eq!(
            genre_array_display_string(&[make_genre(1, "Jazz"), make_genre(2, "Ambient")]),
            "Jazz and Ambient"
        );
        assert_eq!(
            genre_array_display_string(&[
                make_genre(1, "Jazz"),
                make_genre(2, "Ambient"),
                make_genre(3, "Rock"),
                make_genre(4, "Folk"),
            ]),
            "Jazz, Ambient, and 2 other genres"
        );

        assert_eq!(string_with_time_from_milliseconds(0), "--:--");
        assert_eq!(string_with_time_from_milliseconds(75_000), "01:15");
        assert_eq!(string_with_time_from_milliseconds(3_665_000), "01:01:05");
    }

    #[test]
    fn playlist_range_folding_and_mutations() {
        assert_eq!(
            fold_positions_to_descending_ranges(&[5, 1, 2, 2, 7, 8, 9]),
            vec![(7, 3), (5, 1), (1, 2)]
        );

        let ml = sample_store();
        let pl_id = {
            let mut g = ml.write().unwrap();
            g.insert_playlist(
                VlcMlPlaylist {
                    id: 50,
                    name: "Mix".to_string(),
                    mrl: "file:///tmp/mix.m3u".to_string(),
                    nb_media: 2,
                    duration: 425_000,
                    ..VlcMlPlaylist::default()
                },
                vec![101, 102],
            )
        };

        let mut playlist = VlcMediaLibraryPlaylist::for_library_id(&ml, pl_id).unwrap();
        assert_eq!(playlist.media_items_cached().len(), 2);
        assert!(playlist.rename_to("Chill Mix"));
        assert_eq!(playlist.display_string(), "Chill Mix");

        playlist.remove_media_items_at_positions(&[0]).unwrap();
        let remaining = playlist.media_items_cached();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].library_id, 102);
    }

    #[test]
    fn media_item_preferences_favorites_and_pasteboard_roundtrip() {
        let ml = sample_store();
        let mut item = VlcMediaLibraryMediaItem::for_library_id(&ml, 101).unwrap();
        assert_eq!(item.primary_detail_string(), "Boards of Canada");
        assert_eq!(item.secondary_detail_string(), "Electronic");
        assert_eq!(item.labels(), vec!["ambient", "idm"]);

        item.set_rating(5).unwrap();
        item.set_last_playback_rate(1.25).unwrap();
        item.set_last_aspect_ratio("16:9").unwrap();
        assert_eq!(item.rating(), 5);
        assert!((item.last_playback_rate() - 1.25).abs() < 1e-4);
        assert_eq!(item.last_aspect_ratio(), "16:9");

        item.toggle_favorite().unwrap();
        assert!(item.favorited());
        item.mark_as_unplayed().unwrap();
        assert_eq!(item.play_count, 0);
        assert_eq!(item.progress, -1.0);

        let data = VlcMediaLibraryMediaItem::encode_pasteboard_data(&[item]);
        let decoded = VlcMediaLibraryMediaItem::from_pasteboard_data(&ml, &data).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].library_id, 101);
        assert!(decoded[0].favorited());
    }

    #[test]
    fn entry_point_uri_decode_and_dummy_item() {
        let ep = VlcMediaLibraryEntryPoint::from_raw(&VlcMlFolder {
            mrl: "file:///Users/test/My%20Music%21".to_string(),
            present: true,
            banned: false,
            ..VlcMlFolder::default()
        });
        assert_eq!(ep.decoded_mrl, "file:///Users/test/My Music!");

        let ml = sample_store();
        let m1 = VlcMediaLibraryMediaItem::for_library_id(&ml, 101).unwrap();
        let mut dummy = VlcMediaLibraryDummyItem::with_media_items("Selection", vec![m1]);
        assert_eq!(dummy.primary_detail_string(), "1 item");
        assert_eq!(dummy.library_id(), -1);
        dummy.toggle_favorite().unwrap();
        assert!(dummy.favorited());
    }
}
