//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTestSupport.h`.
//!
//! Upstream source: `modules/gui/macosx/tests/VLCLibraryDataTypesIntegrationTestSupport.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! matching upstream `VLCLibraryDataTypesIntegrationTestSupport.h` (dual-provenance
//! compatible with `LGPL-2.1-or-later` / `GPL-2.0-or-later` in MediaStrike).
//!
//! Provides Cocoa/SQLite-independent pure-Rust types, thread-safe integration
//! fixture lifecycle management, and entity-mutation helpers matching all
//! declarations in `VLCLibraryDataTypesIntegrationTestSupport.h`.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::prelude::*;

/// Pure-Rust representation of VLC's `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Pure-Rust representation of VLC's `vlc_ml_media_subtype_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Pure-Rust representation of VLC's `enum vlc_ml_event_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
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
}

/// Pure-Rust representation of Foundation `NSDate` storing Unix epoch seconds.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct NsDate {
    pub time_interval_since_1970: i64,
}

impl NsDate {
    /// Creates an `NsDate` from whole seconds since 1970-01-01T00:00:00Z.
    pub const fn from_unix_secs(seconds: i64) -> Self {
        Self {
            time_interval_since_1970: seconds,
        }
    }

    /// Creates an `NsDate` from a `VlcTick` timestamp relative to Unix epoch.
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        Self {
            time_interval_since_1970: sec_from_vlc_tick(tick),
        }
    }

    /// Returns whole seconds since 1970-01-01T00:00:00Z.
    pub const fn unix_secs(self) -> i64 {
        self.time_interval_since_1970
    }

    /// Converts this timestamp into `VlcTick` microseconds.
    pub const fn to_vlc_tick(self) -> VlcTick {
        vlc_tick_from_sec(self.time_interval_since_1970)
    }
}

/// Media item record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlMedia {
    pub id: i64,
    pub mrl: String,
    pub title: String,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub duration_ms: i64,
    pub insertion_date: i64,
    pub last_played_date: i64,
    pub is_present: bool,
    pub is_external: bool,
    pub album_id: Option<i64>,
    pub artist_id: Option<i64>,
    pub genre_id: Option<i64>,
    pub show_id: Option<i64>,
    pub group_id: Option<i64>,
    pub movie_summary: Option<String>,
    pub movie_imdb_id: Option<String>,
}

/// Album record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlAlbum {
    pub id: i64,
    pub title: String,
    pub artist_id: Option<i64>,
    pub duration_ms: i64,
    pub release_year: u32,
}

/// Artist record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlArtist {
    pub id: i64,
    pub name: String,
}

/// Genre record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlGenre {
    pub id: i64,
    pub name: String,
}

/// Show record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlShow {
    pub id: i64,
    pub name: String,
    pub short_summary: String,
}

/// Group record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlGroup {
    pub id: i64,
    pub name: String,
}

/// Playlist record stored inside [`VlcMediaLibrary`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlPlaylist {
    pub id: i64,
    pub name: String,
    pub media_ids: Vec<i64>,
}

/// Pure-Rust in-memory counterpart of `vlc_medialibrary_t` used by integration tests.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibrary {
    next_id: i64,
    pub media: BTreeMap<i64, MlMedia>,
    pub albums: BTreeMap<i64, MlAlbum>,
    pub artists: BTreeMap<i64, MlArtist>,
    pub genres: BTreeMap<i64, MlGenre>,
    pub shows: BTreeMap<i64, MlShow>,
    pub groups: BTreeMap<i64, MlGroup>,
    pub playlists: BTreeMap<i64, MlPlaylist>,
}

impl VlcMediaLibrary {
    /// Creates an empty media library instance with ID allocation starting at `1`.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            media: BTreeMap::new(),
            albums: BTreeMap::new(),
            artists: BTreeMap::new(),
            genres: BTreeMap::new(),
            shows: BTreeMap::new(),
            groups: BTreeMap::new(),
            playlists: BTreeMap::new(),
        }
    }

    fn alloc_id(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn insert_media(
        &mut self,
        mrl: impl Into<String>,
        title: impl Into<String>,
        media_type: VlcMlMediaType,
        subtype: VlcMlMediaSubtype,
        is_external: bool,
    ) -> i64 {
        let id = self.alloc_id();
        self.media.insert(
            id,
            MlMedia {
                id,
                mrl: mrl.into(),
                title: title.into(),
                media_type,
                subtype,
                duration_ms: 0,
                insertion_date: 0,
                last_played_date: 0,
                is_present: true,
                is_external,
                album_id: None,
                artist_id: None,
                genre_id: None,
                show_id: None,
                group_id: None,
                movie_summary: None,
                movie_imdb_id: None,
            },
        );
        id
    }

    fn insert_artist(&mut self, name: impl Into<String>) -> i64 {
        let id = self.alloc_id();
        self.artists.insert(
            id,
            MlArtist {
                id,
                name: name.into(),
            },
        );
        id
    }

    fn insert_album(&mut self, title: impl Into<String>, artist_id: Option<i64>) -> i64 {
        let id = self.alloc_id();
        self.albums.insert(
            id,
            MlAlbum {
                id,
                title: title.into(),
                artist_id,
                duration_ms: 0,
                release_year: 0,
            },
        );
        id
    }

    fn insert_genre(&mut self, name: impl Into<String>) -> i64 {
        let id = self.alloc_id();
        self.genres.insert(
            id,
            MlGenre {
                id,
                name: name.into(),
            },
        );
        id
    }

    fn insert_show(&mut self, name: impl Into<String>) -> i64 {
        let id = self.alloc_id();
        self.shows.insert(
            id,
            MlShow {
                id,
                name: name.into(),
                short_summary: String::new(),
            },
        );
        id
    }

    fn insert_group(&mut self, name: impl Into<String>) -> i64 {
        let id = self.alloc_id();
        self.groups.insert(
            id,
            MlGroup {
                id,
                name: name.into(),
            },
        );
        id
    }

    fn insert_playlist(&mut self, name: impl Into<String>) -> i64 {
        let id = self.alloc_id();
        self.playlists.insert(
            id,
            MlPlaylist {
                id,
                name: name.into(),
                media_ids: Vec::new(),
            },
        );
        id
    }

    /// Returns a media record by ID.
    pub fn media_by_id(&self, media_id: i64) -> Option<&MlMedia> {
        self.media.get(&media_id)
    }

    /// Returns an album record by ID.
    pub fn album_by_id(&self, album_id: i64) -> Option<&MlAlbum> {
        self.albums.get(&album_id)
    }

    /// Returns an artist record by ID.
    pub fn artist_by_id(&self, artist_id: i64) -> Option<&MlArtist> {
        self.artists.get(&artist_id)
    }

    /// Returns a genre record by ID.
    pub fn genre_by_id(&self, genre_id: i64) -> Option<&MlGenre> {
        self.genres.get(&genre_id)
    }

    /// Returns a show record by ID.
    pub fn show_by_id(&self, show_id: i64) -> Option<&MlShow> {
        self.shows.get(&show_id)
    }
}

/// Encapsulated state for `VLCLibraryDataTypesIntegrationTestSupport`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryIntegrationState {
    media_library: Option<VlcMediaLibrary>,
    media_id: i64,
    factory_audio_media_id: i64,
    factory_video_media_id: i64,
    factory_movie_media_id: i64,
    sorting_audio_alpha_media_id: i64,
    sorting_audio_zulu_media_id: i64,
    sorting_video_alpha_media_id: i64,
    sorting_video_zulu_media_id: i64,
    album_id: i64,
    genre_id: i64,
    show_id: i64,
    group_id: i64,
    factory_fixtures_prepared: bool,
}

impl VlcLibraryIntegrationState {
    /// Creates an unstarted integration test support state.
    pub const fn new() -> Self {
        Self {
            media_library: None,
            media_id: 0,
            factory_audio_media_id: 0,
            factory_video_media_id: 0,
            factory_movie_media_id: 0,
            sorting_audio_alpha_media_id: 0,
            sorting_audio_zulu_media_id: 0,
            sorting_video_alpha_media_id: 0,
            sorting_video_zulu_media_id: 0,
            album_id: 0,
            genre_id: 0,
            show_id: 0,
            group_id: 0,
            factory_fixtures_prepared: false,
        }
    }

    /// Starts the integration media library instance if not already running.
    pub fn start(&mut self) -> bool {
        if self.media_library.is_some() {
            return true;
        }
        let mut ml = VlcMediaLibrary::new();
        let default_media_id = ml.insert_media(
            "mock://macosx-datatypes-integration",
            "macosx-datatypes-integration",
            VlcMlMediaType::Unknown,
            VlcMlMediaSubtype::Unknown,
            true,
        );
        self.media_id = default_media_id;
        self.media_library = Some(ml);
        true
    }

    /// Stops the integration media library and resets all fixture IDs.
    pub fn stop(&mut self) {
        self.media_library = None;
        self.media_id = 0;
        self.factory_audio_media_id = 0;
        self.factory_video_media_id = 0;
        self.factory_movie_media_id = 0;
        self.sorting_audio_alpha_media_id = 0;
        self.sorting_audio_zulu_media_id = 0;
        self.sorting_video_alpha_media_id = 0;
        self.sorting_video_zulu_media_id = 0;
        self.album_id = 0;
        self.genre_id = 0;
        self.show_id = 0;
        self.group_id = 0;
        self.factory_fixtures_prepared = false;
    }

    /// Returns a cloned snapshot of the active media library, if started.
    pub fn media_library(&self) -> Option<VlcMediaLibrary> {
        self.media_library.clone()
    }

    /// Returns a shared reference to the active media library, if started.
    pub fn media_library_ref(&self) -> Option<&VlcMediaLibrary> {
        self.media_library.as_ref()
    }

    /// Returns the default integration media ID.
    pub fn media_id(&self) -> i64 {
        self.media_id
    }

    /// Creates a new external media entry for `mrl`.
    pub fn create_external_media(&mut self, mrl: &str) -> i64 {
        if mrl.is_empty() {
            return 0;
        }
        let Some(ml) = self.media_library.as_mut() else {
            return 0;
        };
        ml.insert_media(
            mrl,
            mrl,
            VlcMlMediaType::Unknown,
            VlcMlMediaSubtype::Unknown,
            true,
        )
    }

    /// Creates a new external media entry with the requested `media_type`.
    pub fn create_external_media_of_type(&mut self, mrl: &str, media_type: VlcMlMediaType) -> i64 {
        let media_id = self.create_external_media(mrl);
        if media_id == 0 {
            return 0;
        }
        if let Some(media) = self
            .media_library
            .as_mut()
            .and_then(|ml| ml.media.get_mut(&media_id))
        {
            media.media_type = media_type;
            media.is_present = true;
        }
        media_id
    }

    /// Creates an integration playlist named `"Integration Playlist"`.
    pub fn create_playlist(&mut self) -> i64 {
        let Some(ml) = self.media_library.as_mut() else {
            return 0;
        };
        ml.insert_playlist("Integration Playlist")
    }

    /// Prepares the standard factory audio, video, sorting, album, genre, show, and group fixtures.
    pub fn prepare_factory_fixtures(&mut self) -> bool {
        if self.factory_fixtures_prepared {
            return true;
        }
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };

        let factory_artist_id = ml.insert_artist("Factory Artist");
        let album_id = ml.insert_album("Factory Album", Some(factory_artist_id));
        let genre_id = ml.insert_genre("Rock");
        let sorting_artist_id = ml.insert_artist("Sorting Artist");
        let sorting_album_id = ml.insert_album("Sorting Album", Some(sorting_artist_id));
        let show_id = ml.insert_show("Factory Show");
        let group_id = ml.insert_group("Factory Show S01E01");

        let factory_audio_id = ml.insert_media(
            "file:///tmp/factory-fixtures/factory-track.mp3",
            "Factory Track",
            VlcMlMediaType::Audio,
            VlcMlMediaSubtype::AlbumTrack,
            false,
        );
        if let Some(m) = ml.media.get_mut(&factory_audio_id) {
            m.album_id = Some(album_id);
            m.artist_id = Some(factory_artist_id);
            m.genre_id = Some(genre_id);
        }

        let factory_video_id = ml.insert_media(
            "file:///tmp/factory-fixtures/Factory%20Show%20S01E01.mp4",
            "Factory Show S01E01",
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::ShowEpisode,
            false,
        );
        if let Some(m) = ml.media.get_mut(&factory_video_id) {
            m.show_id = Some(show_id);
            m.group_id = Some(group_id);
        }

        let sorting_audio_alpha_id = ml.insert_media(
            "file:///tmp/factory-fixtures/vlc-sort-audio-alpha.mp3",
            "vlc-sort-audio-alpha.mp3",
            VlcMlMediaType::Audio,
            VlcMlMediaSubtype::AlbumTrack,
            false,
        );
        if let Some(m) = ml.media.get_mut(&sorting_audio_alpha_id) {
            m.album_id = Some(sorting_album_id);
            m.artist_id = Some(sorting_artist_id);
        }

        let sorting_audio_zulu_id = ml.insert_media(
            "file:///tmp/factory-fixtures/vlc-sort-audio-zulu.mp3",
            "vlc-sort-audio-zulu.mp3",
            VlcMlMediaType::Audio,
            VlcMlMediaSubtype::AlbumTrack,
            false,
        );
        if let Some(m) = ml.media.get_mut(&sorting_audio_zulu_id) {
            m.album_id = Some(sorting_album_id);
            m.artist_id = Some(sorting_artist_id);
        }

        let sorting_video_alpha_id = ml.insert_media(
            "file:///tmp/factory-fixtures/vlc-sort-video-alpha.mp4",
            "vlc-sort-video-alpha.mp4",
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::Unknown,
            false,
        );
        let sorting_video_zulu_id = ml.insert_media(
            "file:///tmp/factory-fixtures/vlc-sort-video-zulu.mp4",
            "vlc-sort-video-zulu.mp4",
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::Unknown,
            false,
        );

        self.album_id = album_id;
        self.genre_id = genre_id;
        self.show_id = show_id;
        self.group_id = group_id;
        self.factory_audio_media_id = factory_audio_id;
        self.factory_video_media_id = factory_video_id;
        self.sorting_audio_alpha_media_id = sorting_audio_alpha_id;
        self.sorting_audio_zulu_media_id = sorting_audio_zulu_id;
        self.sorting_video_alpha_media_id = sorting_video_alpha_id;
        self.sorting_video_zulu_media_id = sorting_video_zulu_id;
        self.factory_fixtures_prepared = true;
        true
    }

    /// Converts an existing media item into a movie fixture with default metadata.
    pub fn convert_media_to_movie(&mut self, media_id: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.media_type = VlcMlMediaType::Video;
        media.subtype = VlcMlMediaSubtype::Movie;
        media.is_present = true;
        media.movie_summary = Some(String::from("Factory movie summary"));
        media.movie_imdb_id = Some(String::from("tt1234567"));
        true
    }

    /// Prepares the standalone factory movie fixture.
    pub fn prepare_movie_fixture(&mut self) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        if self.factory_movie_media_id != 0
            && ml
                .media
                .get(&self.factory_movie_media_id)
                .is_some_and(|m| m.subtype == VlcMlMediaSubtype::Movie)
        {
            return self.convert_media_to_movie(self.factory_movie_media_id);
        }

        let movie_id = ml.insert_media(
            "file:///tmp/movie-fixtures/Factory%20Movie.mp4",
            "Factory Movie.mp4",
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::Movie,
            true,
        );
        self.factory_movie_media_id = movie_id;
        self.convert_media_to_movie(movie_id)
    }

    pub fn factory_audio_media_id(&self) -> i64 {
        self.factory_audio_media_id
    }

    pub fn factory_video_media_id(&self) -> i64 {
        self.factory_video_media_id
    }

    pub fn factory_movie_media_id(&self) -> i64 {
        self.factory_movie_media_id
    }

    pub fn sorting_audio_alpha_media_id(&self) -> i64 {
        self.sorting_audio_alpha_media_id
    }

    pub fn sorting_audio_zulu_media_id(&self) -> i64 {
        self.sorting_audio_zulu_media_id
    }

    pub fn sorting_video_alpha_media_id(&self) -> i64 {
        self.sorting_video_alpha_media_id
    }

    pub fn sorting_video_zulu_media_id(&self) -> i64 {
        self.sorting_video_zulu_media_id
    }

    pub fn album_id(&self) -> i64 {
        self.album_id
    }

    pub fn genre_id(&self) -> i64 {
        self.genre_id
    }

    pub fn show_id(&self) -> i64 {
        self.show_id
    }

    pub fn group_id(&self) -> i64 {
        self.group_id
    }

    /// Creates a scanned show and an associated episode media item, returning the show ID.
    pub fn create_scanned_show(&mut self, name: &str) -> i64 {
        if name.is_empty() {
            return 0;
        }
        let Some(ml) = self.media_library.as_mut() else {
            return 0;
        };
        let show_id = ml.insert_show(name);
        let title = format!("{name} S01E01");
        let mrl = format!("file:///tmp/shows/{title}.mp4");
        let media_id = ml.insert_media(
            mrl,
            title,
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::ShowEpisode,
            false,
        );
        if let Some(m) = ml.media.get_mut(&media_id) {
            m.show_id = Some(show_id);
        }
        show_id
    }

    /// Creates a scanned audio or video media item after ensuring factory fixtures are ready.
    pub fn create_scanned_media(&mut self, name: &str, media_type: VlcMlMediaType) -> i64 {
        if name.is_empty()
            || !matches!(media_type, VlcMlMediaType::Audio | VlcMlMediaType::Video)
            || !self.prepare_factory_fixtures()
        {
            return 0;
        }
        let ext = if media_type == VlcMlMediaType::Audio {
            "mp3"
        } else {
            "mp4"
        };
        let mrl = format!("file:///tmp/scanned/{name}.{ext}");
        let Some(ml) = self.media_library.as_mut() else {
            return 0;
        };
        ml.insert_media(mrl, name, media_type, VlcMlMediaSubtype::Unknown, false)
    }

    /// Deletes a persisted media, artist, album, or genre entity (cascading tracks).
    pub fn delete_entity(&mut self, event_type: VlcMlEventType, library_id: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        match event_type {
            VlcMlEventType::MediaDeleted => {
                let removed = ml.media.remove(&library_id).is_some();
                if removed {
                    for playlist in ml.playlists.values_mut() {
                        playlist.media_ids.retain(|&id| id != library_id);
                    }
                }
                removed
            }
            VlcMlEventType::ArtistDeleted => {
                let track_ids: Vec<i64> = ml
                    .media
                    .values()
                    .filter(|m| m.artist_id == Some(library_id))
                    .map(|m| m.id)
                    .collect();
                if track_ids.is_empty() {
                    return false;
                }
                for id in track_ids {
                    ml.media.remove(&id);
                }
                ml.artists.remove(&library_id).is_some()
            }
            VlcMlEventType::AlbumDeleted => {
                let track_ids: Vec<i64> = ml
                    .media
                    .values()
                    .filter(|m| m.album_id == Some(library_id))
                    .map(|m| m.id)
                    .collect();
                if track_ids.is_empty() {
                    return false;
                }
                for id in track_ids {
                    ml.media.remove(&id);
                }
                ml.albums.remove(&library_id).is_some()
            }
            VlcMlEventType::GenreDeleted => {
                let track_ids: Vec<i64> = ml
                    .media
                    .values()
                    .filter(|m| m.genre_id == Some(library_id))
                    .map(|m| m.id)
                    .collect();
                if track_ids.is_empty() {
                    return false;
                }
                for id in track_ids {
                    ml.media.remove(&id);
                }
                ml.genres.remove(&library_id).is_some()
            }
            _ => false,
        }
    }

    pub fn set_album_duration(&mut self, library_id: i64, duration: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(album) = ml.albums.get_mut(&library_id) else {
            return false;
        };
        album.duration_ms = duration;
        true
    }

    pub fn set_album_year(&mut self, library_id: i64, year: u32) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(album) = ml.albums.get_mut(&library_id) else {
            return false;
        };
        album.release_year = year;
        true
    }

    pub fn rename_album_artist(&mut self, library_id: i64, name: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(artist_id) = ml.albums.get(&library_id).and_then(|a| a.artist_id) else {
            return false;
        };
        let Some(artist) = ml.artists.get_mut(&artist_id) else {
            return false;
        };
        artist.name = name.to_owned();
        true
    }

    pub fn rename_album(&mut self, library_id: i64, title: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(album) = ml.albums.get_mut(&library_id) else {
            return false;
        };
        album.title = title.to_owned();
        true
    }

    pub fn rename_artist(&mut self, library_id: i64, name: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(artist) = ml.artists.get_mut(&library_id) else {
            return false;
        };
        artist.name = name.to_owned();
        true
    }

    pub fn rename_genre(&mut self, library_id: i64, name: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(genre) = ml.genres.get_mut(&library_id) else {
            return false;
        };
        genre.name = name.to_owned();
        true
    }

    pub fn rename_media(&mut self, library_id: i64, title: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&library_id) else {
            return false;
        };
        media.title = title.to_owned();
        true
    }

    pub fn clear_episode_subtype(&mut self, media_id: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.subtype = VlcMlMediaSubtype::Unknown;
        true
    }

    pub fn set_show_summary(&mut self, show_id: i64, summary: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(show) = ml.shows.get_mut(&show_id) else {
            return false;
        };
        show.short_summary = summary.to_owned();
        true
    }

    pub fn set_media_last_played_date(&mut self, media_id: i64, date: NsDate) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.last_played_date = date.unix_secs();
        true
    }

    pub fn move_media_to_album(&mut self, media_id: i64, album_id: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        if !ml.albums.contains_key(&album_id) {
            return false;
        }
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.album_id = Some(album_id);
        true
    }

    pub fn move_media_to_artist(&mut self, media_id: i64, artist_id: i64) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        if !ml.artists.contains_key(&artist_id) {
            return false;
        }
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.artist_id = Some(artist_id);
        true
    }

    pub fn set_movie_summary(&mut self, media_id: i64, summary: &str) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        if media.subtype != VlcMlMediaSubtype::Movie && media.movie_summary.is_none() {
            return false;
        }
        media.movie_summary = Some(summary.to_owned());
        true
    }

    pub fn set_media_present(&mut self, library_id: i64, present: bool) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&library_id) else {
            return false;
        };
        media.is_present = present;
        true
    }

    pub fn set_media_insertion_date(&mut self, media_id: i64, date: NsDate) -> bool {
        let Some(ml) = self.media_library.as_mut() else {
            return false;
        };
        let Some(media) = ml.media.get_mut(&media_id) else {
            return false;
        };
        media.insertion_date = date.unix_secs();
        true
    }
}

static INTEGRATION_STATE: Mutex<VlcLibraryIntegrationState> =
    Mutex::new(VlcLibraryIntegrationState::new());

fn with_state<R>(f: impl FnOnce(&mut VlcLibraryIntegrationState) -> R) -> R {
    let mut guard = INTEGRATION_STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationStart(void)`.
pub fn vlc_library_data_types_integration_start() -> bool {
    with_state(|s| s.start())
}

/// Rust counterpart of `void VLCLibraryDataTypesIntegrationStop(void)`.
pub fn vlc_library_data_types_integration_stop() {
    with_state(|s| s.stop());
}

/// Rust counterpart of `vlc_medialibrary_t *VLCLibraryDataTypesIntegrationMediaLibrary(void)`.
pub fn vlc_library_data_types_integration_media_library() -> Option<VlcMediaLibrary> {
    with_state(|s| s.media_library())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationMediaID(void)`.
pub fn vlc_library_data_types_integration_media_id() -> i64 {
    with_state(|s| s.media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationCreateExternalMedia(const char *mrl)`.
pub fn vlc_library_data_types_integration_create_external_media(mrl: &str) -> i64 {
    with_state(|s| s.create_external_media(mrl))
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationCreateExternalMediaOfType(const char *mrl, vlc_ml_media_type_t type)`.
pub fn vlc_library_data_types_integration_create_external_media_of_type(
    mrl: &str,
    media_type: VlcMlMediaType,
) -> i64 {
    with_state(|s| s.create_external_media_of_type(mrl, media_type))
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationCreatePlaylist(void)`.
pub fn vlc_library_data_types_integration_create_playlist() -> i64 {
    with_state(|s| s.create_playlist())
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationPrepareFactoryFixtures(void)`.
pub fn vlc_library_data_types_integration_prepare_factory_fixtures() -> bool {
    with_state(|s| s.prepare_factory_fixtures())
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationPrepareMovieFixture(void)`.
pub fn vlc_library_data_types_integration_prepare_movie_fixture() -> bool {
    with_state(|s| s.prepare_movie_fixture())
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationConvertMediaToMovie(int64_t mediaID)`.
pub fn vlc_library_data_types_integration_convert_media_to_movie(media_id: i64) -> bool {
    with_state(|s| s.convert_media_to_movie(media_id))
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationFactoryAudioMediaID(void)`.
pub fn vlc_library_data_types_integration_factory_audio_media_id() -> i64 {
    with_state(|s| s.factory_audio_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationFactoryVideoMediaID(void)`.
pub fn vlc_library_data_types_integration_factory_video_media_id() -> i64 {
    with_state(|s| s.factory_video_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationFactoryMovieMediaID(void)`.
pub fn vlc_library_data_types_integration_factory_movie_media_id() -> i64 {
    with_state(|s| s.factory_movie_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationSortingAudioAlphaMediaID(void)`.
pub fn vlc_library_data_types_integration_sorting_audio_alpha_media_id() -> i64 {
    with_state(|s| s.sorting_audio_alpha_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationSortingAudioZuluMediaID(void)`.
pub fn vlc_library_data_types_integration_sorting_audio_zulu_media_id() -> i64 {
    with_state(|s| s.sorting_audio_zulu_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationSortingVideoAlphaMediaID(void)`.
pub fn vlc_library_data_types_integration_sorting_video_alpha_media_id() -> i64 {
    with_state(|s| s.sorting_video_alpha_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationSortingVideoZuluMediaID(void)`.
pub fn vlc_library_data_types_integration_sorting_video_zulu_media_id() -> i64 {
    with_state(|s| s.sorting_video_zulu_media_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationAlbumID(void)`.
pub fn vlc_library_data_types_integration_album_id() -> i64 {
    with_state(|s| s.album_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationGenreID(void)`.
pub fn vlc_library_data_types_integration_genre_id() -> i64 {
    with_state(|s| s.genre_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationShowID(void)`.
pub fn vlc_library_data_types_integration_show_id() -> i64 {
    with_state(|s| s.show_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationGroupID(void)`.
pub fn vlc_library_data_types_integration_group_id() -> i64 {
    with_state(|s| s.group_id())
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationCreateScannedShow(NSString *name)`.
pub fn vlc_library_data_types_integration_create_scanned_show(name: &str) -> i64 {
    with_state(|s| s.create_scanned_show(name))
}

/// Rust counterpart of `int64_t VLCLibraryDataTypesIntegrationCreateScannedMedia(NSString *name, vlc_ml_media_type_t type)`.
pub fn vlc_library_data_types_integration_create_scanned_media(
    name: &str,
    media_type: VlcMlMediaType,
) -> i64 {
    with_state(|s| s.create_scanned_media(name, media_type))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationDeleteEntity(enum vlc_ml_event_type eventType, int64_t libraryID)`.
pub fn vlc_library_data_types_integration_delete_entity(
    event_type: VlcMlEventType,
    library_id: i64,
) -> bool {
    with_state(|s| s.delete_entity(event_type, library_id))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetAlbumDuration(int64_t libraryID, int64_t duration)`.
pub fn vlc_library_data_types_integration_set_album_duration(
    library_id: i64,
    duration: i64,
) -> bool {
    with_state(|s| s.set_album_duration(library_id, duration))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetAlbumYear(int64_t libraryID, unsigned int year)`.
pub fn vlc_library_data_types_integration_set_album_year(library_id: i64, year: u32) -> bool {
    with_state(|s| s.set_album_year(library_id, year))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationRenameAlbumArtist(int64_t libraryID, NSString *name)`.
pub fn vlc_library_data_types_integration_rename_album_artist(
    library_id: i64,
    name: &str,
) -> bool {
    with_state(|s| s.rename_album_artist(library_id, name))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationRenameAlbum(int64_t libraryID, NSString *title)`.
pub fn vlc_library_data_types_integration_rename_album(library_id: i64, title: &str) -> bool {
    with_state(|s| s.rename_album(library_id, title))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationRenameArtist(int64_t libraryID, NSString *name)`.
pub fn vlc_library_data_types_integration_rename_artist(library_id: i64, name: &str) -> bool {
    with_state(|s| s.rename_artist(library_id, name))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationRenameGenre(int64_t libraryID, NSString *name)`.
pub fn vlc_library_data_types_integration_rename_genre(library_id: i64, name: &str) -> bool {
    with_state(|s| s.rename_genre(library_id, name))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationRenameMedia(int64_t libraryID, NSString *title)`.
pub fn vlc_library_data_types_integration_rename_media(library_id: i64, title: &str) -> bool {
    with_state(|s| s.rename_media(library_id, title))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationClearEpisodeSubtype(int64_t mediaID)`.
pub fn vlc_library_data_types_integration_clear_episode_subtype(media_id: i64) -> bool {
    with_state(|s| s.clear_episode_subtype(media_id))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetShowSummary(int64_t showID, NSString *summary)`.
pub fn vlc_library_data_types_integration_set_show_summary(show_id: i64, summary: &str) -> bool {
    with_state(|s| s.set_show_summary(show_id, summary))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetMediaLastPlayedDate(int64_t mediaID, NSDate *date)`.
pub fn vlc_library_data_types_integration_set_media_last_played_date(
    media_id: i64,
    date: NsDate,
) -> bool {
    with_state(|s| s.set_media_last_played_date(media_id, date))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationMoveMediaToAlbum(int64_t mediaID, int64_t albumID)`.
pub fn vlc_library_data_types_integration_move_media_to_album(
    media_id: i64,
    album_id: i64,
) -> bool {
    with_state(|s| s.move_media_to_album(media_id, album_id))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationMoveMediaToArtist(int64_t mediaID, int64_t artistID)`.
pub fn vlc_library_data_types_integration_move_media_to_artist(
    media_id: i64,
    artist_id: i64,
) -> bool {
    with_state(|s| s.move_media_to_artist(media_id, artist_id))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetMovieSummary(int64_t mediaID, NSString *summary)`.
pub fn vlc_library_data_types_integration_set_movie_summary(
    media_id: i64,
    summary: &str,
) -> bool {
    with_state(|s| s.set_movie_summary(media_id, summary))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetMediaPresent(int64_t libraryID, BOOL present)`.
pub fn vlc_library_data_types_integration_set_media_present(
    library_id: i64,
    present: bool,
) -> bool {
    with_state(|s| s.set_media_present(library_id, present))
}

/// Rust counterpart of `BOOL VLCLibraryDataTypesIntegrationSetMediaInsertionDate(int64_t mediaID, NSDate *date)`.
pub fn vlc_library_data_types_integration_set_media_insertion_date(
    media_id: i64,
    date: NsDate,
) -> bool {
    with_state(|s| s.set_media_insertion_date(media_id, date))
}

#[cfg(test)]
mod tests {
    use super::*;

    static GLOBAL_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn lifecycle_and_factory_fixtures_populate_ids_and_reset_cleanly() {
        let mut state = VlcLibraryIntegrationState::new();
        assert_eq!(state.media_id(), 0);
        assert!(state.media_library().is_none());
        assert!(!state.prepare_factory_fixtures());

        assert!(state.start());
        assert!(state.start()); // idempotent
        assert!(state.media_id() > 0);
        assert!(state.prepare_factory_fixtures());
        assert!(state.prepare_movie_fixture());

        assert!(state.factory_audio_media_id() > 0);
        assert!(state.factory_video_media_id() > 0);
        assert!(state.factory_movie_media_id() > 0);
        assert!(state.sorting_audio_alpha_media_id() > 0);
        assert!(state.sorting_audio_zulu_media_id() > 0);
        assert!(state.sorting_video_alpha_media_id() > 0);
        assert!(state.sorting_video_zulu_media_id() > 0);
        assert!(state.album_id() > 0);
        assert!(state.genre_id() > 0);
        assert!(state.show_id() > 0);
        assert!(state.group_id() > 0);

        let ml = state.media_library_ref().expect("library started");
        let movie = ml
            .media_by_id(state.factory_movie_media_id())
            .expect("movie fixture present");
        assert_eq!(movie.subtype, VlcMlMediaSubtype::Movie);
        assert_eq!(movie.movie_summary.as_deref(), Some("Factory movie summary"));
        assert_eq!(movie.movie_imdb_id.as_deref(), Some("tt1234567"));

        state.stop();
        assert_eq!(state, VlcLibraryIntegrationState::new());
    }

    #[test]
    fn entity_mutations_and_cascade_deletes_work_faithfully() {
        let mut state = VlcLibraryIntegrationState::new();
        assert!(state.start());
        assert!(state.prepare_factory_fixtures());

        let album_id = state.album_id();
        let genre_id = state.genre_id();
        let show_id = state.show_id();
        let video_id = state.factory_video_media_id();
        let audio_id = state.factory_audio_media_id();

        assert!(state.set_album_duration(album_id, 42_000));
        assert!(state.set_album_year(album_id, 2026));
        assert!(state.rename_album(album_id, "Renamed Album"));
        assert!(state.rename_album_artist(album_id, "Renamed Album Artist"));
        assert!(state.rename_genre(genre_id, "Jazz"));
        assert!(state.rename_media(audio_id, "Renamed Track"));
        assert!(state.set_show_summary(show_id, "Updated show summary"));
        assert!(state.clear_episode_subtype(video_id));
        assert!(state.set_media_present(audio_id, false));

        let played_date = NsDate::from_vlc_tick(vlc_tick_from_sec(1_700_000_000));
        let inserted_date = NsDate::from_unix_secs(1_700_000_123);
        assert!(state.set_media_last_played_date(audio_id, played_date));
        assert!(state.set_media_insertion_date(audio_id, inserted_date));

        let ml = state.media_library_ref().unwrap();
        let album = ml.album_by_id(album_id).unwrap();
        assert_eq!(album.duration_ms, 42_000);
        assert_eq!(album.release_year, 2026);
        assert_eq!(album.title, "Renamed Album");
        assert_eq!(
            ml.artist_by_id(album.artist_id.unwrap()).unwrap().name,
            "Renamed Album Artist"
        );
        assert_eq!(ml.genre_by_id(genre_id).unwrap().name, "Jazz");
        assert_eq!(ml.show_by_id(show_id).unwrap().short_summary, "Updated show summary");

        let video = ml.media_by_id(video_id).unwrap();
        assert_eq!(video.subtype, VlcMlMediaSubtype::Unknown);
        assert_eq!(video.show_id, Some(show_id));

        let audio = ml.media_by_id(audio_id).unwrap();
        assert_eq!(audio.title, "Renamed Track");
        assert!(!audio.is_present);
        assert_eq!(audio.last_played_date, 1_700_000_000);
        assert_eq!(audio.insertion_date, 1_700_000_123);

        // Deleting an album cascades its tracks and removes the album.
        assert!(state.delete_entity(VlcMlEventType::AlbumDeleted, album_id));
        let ml_after = state.media_library_ref().unwrap();
        assert!(ml_after.album_by_id(album_id).is_none());
        assert!(ml_after.media_by_id(audio_id).is_none());
        // Deleting an already-removed album returns false.
        assert!(!state.delete_entity(VlcMlEventType::AlbumDeleted, album_id));
    }

    #[test]
    fn global_c_api_counterparts_and_movie_conversion() {
        let _guard = GLOBAL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        vlc_library_data_types_integration_stop();

        assert!(vlc_library_data_types_integration_start());
        assert!(vlc_library_data_types_integration_media_library().is_some());
        assert!(vlc_library_data_types_integration_media_id() > 0);

        let ext_id = vlc_library_data_types_integration_create_external_media_of_type(
            "mock://video-stream",
            VlcMlMediaType::Video,
        );
        assert!(ext_id > 0);
        assert!(vlc_library_data_types_integration_convert_media_to_movie(ext_id));
        assert!(vlc_library_data_types_integration_set_movie_summary(
            ext_id,
            "Custom movie summary",
        ));

        let playlist_id = vlc_library_data_types_integration_create_playlist();
        assert!(playlist_id > 0);

        let show_id = vlc_library_data_types_integration_create_scanned_show("Test Show");
        assert!(show_id > 0);

        let scanned_audio_id = vlc_library_data_types_integration_create_scanned_media(
            "Scanned Track",
            VlcMlMediaType::Audio,
        );
        assert!(scanned_audio_id > 0);
        assert_eq!(
            vlc_library_data_types_integration_create_scanned_media(
                "Invalid Unknown",
                VlcMlMediaType::Unknown,
            ),
            0
        );

        let ml = vlc_library_data_types_integration_media_library().unwrap();
        let movie = ml.media_by_id(ext_id).unwrap();
        assert_eq!(movie.subtype, VlcMlMediaSubtype::Movie);
        assert_eq!(movie.movie_summary.as_deref(), Some("Custom movie summary"));

        assert!(vlc_library_data_types_integration_delete_entity(
            VlcMlEventType::MediaDeleted,
            ext_id,
        ));
        assert!(!vlc_library_data_types_integration_delete_entity(
            VlcMlEventType::MediaDeleted,
            ext_id,
        ));

        vlc_library_data_types_integration_stop();
        assert!(vlc_library_data_types_integration_media_library().is_none());
        assert_eq!(vlc_library_data_types_integration_media_id(), 0);
    }

    #[test]
    fn move_media_checks_target_existence_and_nsdate_tick_roundtrip() {
        let mut state = VlcLibraryIntegrationState::new();
        assert!(state.start());
        assert!(state.prepare_factory_fixtures());

        let audio_id = state.factory_audio_media_id();
        let album_id = state.album_id();
        let sorting_audio_id = state.sorting_audio_alpha_media_id();
        let sorting_album_id = state
            .media_library_ref()
            .unwrap()
            .media_by_id(sorting_audio_id)
            .unwrap()
            .album_id
            .unwrap();
        let sorting_artist_id = state
            .media_library_ref()
            .unwrap()
            .media_by_id(sorting_audio_id)
            .unwrap()
            .artist_id
            .unwrap();

        assert_ne!(album_id, sorting_album_id);
        assert!(state.move_media_to_album(audio_id, sorting_album_id));
        assert!(state.move_media_to_artist(audio_id, sorting_artist_id));
        assert!(state.rename_artist(sorting_artist_id, "Updated Sorting Artist"));
        assert!(!state.move_media_to_album(audio_id, 999_999));
        assert!(!state.move_media_to_artist(audio_id, 999_999));

        let moved = state.media_library_ref().unwrap().media_by_id(audio_id).unwrap();
        assert_eq!(moved.album_id, Some(sorting_album_id));
        assert_eq!(moved.artist_id, Some(sorting_artist_id));

        let date = NsDate::from_unix_secs(12_345);
        assert_eq!(date.to_vlc_tick(), 12_345 * CLOCK_FREQ);
        assert_eq!(NsDate::from_vlc_tick(date.to_vlc_tick()), date);
    }
}
