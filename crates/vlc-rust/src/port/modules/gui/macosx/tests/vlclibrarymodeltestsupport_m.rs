//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryModelTestSupport.m`
//! (and its paired header declarations from `VLCLibraryModelTestSupport.h`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryModelTestSupport.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides deterministic, lock-safe cache read/write gates, query gating,
//! targeted show-query tracking, and overlap test fixtures backed by an
//! in-memory media library store.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle, ThreadId};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default semaphore wait timeout matching `10 * NSEC_PER_SEC` in upstream.
pub const DEFAULT_GATE_TIMEOUT: Duration = Duration::from_secs(10);

/// Limit used for recently-added media queries (`params.i_nbResults = 20`).
pub const RECENTLY_ADDED_LIMIT: u32 = 20;

/// Maximum polling attempts in `wait_for_initial_counts`.
pub const INITIAL_COUNT_MAX_ATTEMPTS: usize = 1000;

/// Default limits for recent audio and recent video media caches.
pub const DEFAULT_RECENT_MEDIA_LIMIT: u32 = 20;
pub const DEFAULT_RECENT_AUDIO_MEDIA_LIMIT: u32 = 20;

// Notification names from `VLCLibraryModel.h` referenced by `changeNotifications`.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET: &str = "VLCLibraryModelAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET: &str = "VLCLibraryModelVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str = "VLCLibraryModelVideoMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED: &str = "VLCLibraryModelVideoMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_ARTIST_LIST_RESET: &str = "VLCLibraryModelArtistListReset";
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";
pub const VLC_LIBRARY_MODEL_ARTIST_DELETED: &str = "VLCLibraryModelArtistDeleted";
pub const VLC_LIBRARY_MODEL_ALBUM_LIST_RESET: &str = "VLCLibraryModelAlbumListReset";
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
pub const VLC_LIBRARY_MODEL_ALBUM_DELETED: &str = "VLCLibraryModelAlbumDeleted";
pub const VLC_LIBRARY_MODEL_GENRE_LIST_RESET: &str = "VLCLibraryModelGenreListReset";
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";
pub const VLC_LIBRARY_MODEL_GENRE_DELETED: &str = "VLCLibraryModelGenreDeleted";
pub const VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET: &str = "VLCLibraryModelListOfShowsReset";
pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";
pub const VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET: &str = "VLCLibraryModelListOfMoviesReset";
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedVideoMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentlyAddedAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET: &str =
    "VLCLibraryModelRecentAudioMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentAudioMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentAudioMediaItemDeleted";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET: &str = "VLCLibraryModelRecentsMediaListReset";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelRecentsMediaItemUpdated";
pub const VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED: &str =
    "VLCLibraryModelRecentsMediaItemDeleted";

// Deterministic factory fixture IDs mirroring `VLCLibraryDataTypesIntegrationTestSupport.h`.
pub const FACTORY_AUDIO_MEDIA_ID: i64 = 1;
pub const SORTING_AUDIO_ALPHA_MEDIA_ID: i64 = 2;
pub const FACTORY_VIDEO_MEDIA_ID: i64 = 3;
pub const SORTING_VIDEO_ALPHA_MEDIA_ID: i64 = 4;
pub const FACTORY_MOVIE_MEDIA_ID: i64 = 5;
pub const DEFAULT_ARTIST_ID: i64 = 10;
pub const OTHER_ARTIST_ID: i64 = 11;
pub const DEFAULT_ALBUM_ID: i64 = 20;
pub const OTHER_ALBUM_ID: i64 = 21;
pub const DEFAULT_GENRE_ID: i64 = 30;
pub const OTHER_GENRE_ID: i64 = 31;
pub const DEFAULT_SHOW_ID: i64 = 40;

fn lock_unpoisoned<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Media item type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    External,
    Stream,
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
    Artist,
    PlayCount,
    Album,
    Filename,
    TrackNumber,
}

/// History type (`enum vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlHistoryType {
    #[default]
    Global,
    Local,
    Network,
}

/// Media library event type (`enum vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    ArtistUpdated,
    ArtistDeleted,
    AlbumUpdated,
    AlbumDeleted,
    GenreUpdated,
    GenreDeleted,
}

/// Query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub nb_results: u32,
    pub offset: u32,
    pub favorite_only: bool,
}

/// Media library event (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlEvent {
    pub event_type: VlcMlEventType,
    pub entity_id: i64,
    pub media: Option<VlcMediaLibraryMediaItem>,
}

/// Mirror of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub is_favorite: bool,
    pub is_present: bool,
    pub play_count: u32,
    pub last_played_date: VlcTick,
    pub insertion_date: VlcTick,
    pub is_movie: bool,
    pub movie_summary: Option<String>,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a minimal media item matching `VLCLibraryModelTestMediaItem`.
    pub fn new(media_type: VlcMlMediaType, library_id: i64, title: impl Into<String>) -> Self {
        let title_str = title.into();
        let mut meta = VlcMeta::new();
        meta.set("title", title_str.clone());
        Self {
            library_id,
            media_type,
            title: title_str,
            artist_id: 0,
            album_id: 0,
            genre_id: 0,
            is_favorite: false,
            is_present: true,
            play_count: 0,
            last_played_date: VLC_TICK_INVALID,
            insertion_date: VLC_TICK_0,
            is_movie: false,
            movie_summary: None,
            meta,
        }
    }

    pub fn into_movie(&self) -> Option<VlcMediaLibraryMovie> {
        if self.is_movie {
            Some(VlcMediaLibraryMovie {
                library_id: self.library_id,
                title: self.title.clone(),
                summary: self.movie_summary.clone(),
                is_favorite: self.is_favorite,
            })
        } else {
            None
        }
    }
}

/// Free function port of `VLCLibraryModelTestMediaItem`.
pub fn vlc_library_model_test_media_item(
    media_type: VlcMlMediaType,
    library_id: i64,
    title: impl Into<String>,
) -> VlcMediaLibraryMediaItem {
    VlcMediaLibraryMediaItem::new(media_type, library_id, title)
}

/// Mirror of `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub is_favorite: bool,
    pub media_ids: Vec<i64>,
}

/// Mirror of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub is_favorite: bool,
    pub media_ids: Vec<i64>,
}

/// Mirror of `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub is_favorite: bool,
    pub media_ids: Vec<i64>,
}

/// Mirror of `VLCMediaLibraryShow`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub is_favorite: bool,
    pub episode_media_ids: Vec<i64>,
}

impl VlcMediaLibraryShow {
    pub fn first_media_id(&self) -> Option<i64> {
        self.episode_media_ids.first().copied()
    }
}

/// Mirror of `VLCMediaLibraryMovie`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub summary: Option<String>,
    pub is_favorite: bool,
}

/// Unified polymorphic item mirroring `id<VLCMediaLibraryItemProtocol>`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcLibraryItem {
    Media(VlcMediaLibraryMediaItem),
    Artist(VlcMediaLibraryArtist),
    Album(VlcMediaLibraryAlbum),
    Genre(VlcMediaLibraryGenre),
    Show(VlcMediaLibraryShow),
    Movie(VlcMediaLibraryMovie),
}

impl VlcLibraryItem {
    pub fn library_id(&self) -> i64 {
        match self {
            Self::Media(m) => m.library_id,
            Self::Artist(a) => a.library_id,
            Self::Album(a) => a.library_id,
            Self::Genre(g) => g.library_id,
            Self::Show(s) => s.library_id,
            Self::Movie(m) => m.library_id,
        }
    }

    pub fn display_title(&self) -> &str {
        match self {
            Self::Media(m) => &m.title,
            Self::Artist(a) => &a.name,
            Self::Album(a) => &a.title,
            Self::Genre(g) => &g.name,
            Self::Show(s) => &s.title,
            Self::Movie(m) => &m.title,
        }
    }

    pub fn is_favorite(&self) -> bool {
        match self {
            Self::Media(m) => m.is_favorite,
            Self::Artist(a) => a.is_favorite,
            Self::Album(a) => a.is_favorite,
            Self::Genre(g) => g.is_favorite,
            Self::Show(s) => s.is_favorite,
            Self::Movie(m) => m.is_favorite,
        }
    }

    pub fn first_media_id(&self) -> Option<i64> {
        match self {
            Self::Media(m) => Some(m.library_id),
            Self::Artist(a) => a.media_ids.first().copied(),
            Self::Album(a) => a.media_ids.first().copied(),
            Self::Genre(g) => g.media_ids.first().copied(),
            Self::Show(s) => s.first_media_id(),
            Self::Movie(m) => Some(m.library_id),
        }
    }

    pub fn media_item_ids(&self) -> Vec<i64> {
        match self {
            Self::Media(m) => vec![m.library_id],
            Self::Artist(a) => a.media_ids.clone(),
            Self::Album(a) => a.media_ids.clone(),
            Self::Genre(g) => g.media_ids.clone(),
            Self::Show(s) => s.episode_media_ids.clone(),
            Self::Movie(m) => vec![m.library_id],
        }
    }
}

#[derive(Debug, Default)]
struct MediaLibraryStore {
    next_id: i64,
    tick_seq: i64,
    media: HashMap<i64, VlcMediaLibraryMediaItem>,
    artists: HashMap<i64, VlcMediaLibraryArtist>,
    albums: HashMap<i64, VlcMediaLibraryAlbum>,
    genres: HashMap<i64, VlcMediaLibraryGenre>,
    shows: HashMap<i64, VlcMediaLibraryShow>,
    audio_history: Vec<i64>,
    video_history: Vec<i64>,
    movie_fixture_prepared: bool,
}

/// Self-contained pure-Rust backing media library supporting all queries and
/// mutations performed by `VLCLibraryModelTestQueryGate` and
/// `VLCLibraryModelTestOverlapFixture`.
#[derive(Debug)]
pub struct VlcTestMediaLibrary {
    store: Mutex<MediaLibraryStore>,
}

impl Default for VlcTestMediaLibrary {
    fn default() -> Self {
        Self::with_factory_fixtures()
    }
}

impl VlcTestMediaLibrary {
    /// Creates an empty media library.
    pub fn empty() -> Self {
        Self {
            store: Mutex::new(MediaLibraryStore {
                next_id: 1000,
                tick_seq: 1,
                ..MediaLibraryStore::default()
            }),
        }
    }

    /// Creates a media library populated with deterministic factory fixtures
    /// matching `VLCLibraryDataTypesIntegrationTestSupport`.
    pub fn with_factory_fixtures() -> Self {
        let mut s = MediaLibraryStore {
            next_id: 1000,
            tick_seq: 10,
            ..MediaLibraryStore::default()
        };

        s.artists.insert(
            DEFAULT_ARTIST_ID,
            VlcMediaLibraryArtist {
                library_id: DEFAULT_ARTIST_ID,
                name: "Factory Artist".to_owned(),
                is_favorite: false,
                media_ids: vec![FACTORY_AUDIO_MEDIA_ID],
            },
        );
        s.artists.insert(
            OTHER_ARTIST_ID,
            VlcMediaLibraryArtist {
                library_id: OTHER_ARTIST_ID,
                name: "Alpha Artist".to_owned(),
                is_favorite: false,
                media_ids: vec![SORTING_AUDIO_ALPHA_MEDIA_ID],
            },
        );

        s.albums.insert(
            DEFAULT_ALBUM_ID,
            VlcMediaLibraryAlbum {
                library_id: DEFAULT_ALBUM_ID,
                title: "Factory Album".to_owned(),
                is_favorite: false,
                media_ids: vec![FACTORY_AUDIO_MEDIA_ID],
            },
        );
        s.albums.insert(
            OTHER_ALBUM_ID,
            VlcMediaLibraryAlbum {
                library_id: OTHER_ALBUM_ID,
                title: "Alpha Album".to_owned(),
                is_favorite: false,
                media_ids: vec![SORTING_AUDIO_ALPHA_MEDIA_ID],
            },
        );

        s.genres.insert(
            DEFAULT_GENRE_ID,
            VlcMediaLibraryGenre {
                library_id: DEFAULT_GENRE_ID,
                name: "Factory Genre".to_owned(),
                is_favorite: false,
                media_ids: vec![FACTORY_AUDIO_MEDIA_ID],
            },
        );
        s.genres.insert(
            OTHER_GENRE_ID,
            VlcMediaLibraryGenre {
                library_id: OTHER_GENRE_ID,
                name: "Alpha Genre".to_owned(),
                is_favorite: false,
                media_ids: vec![SORTING_AUDIO_ALPHA_MEDIA_ID],
            },
        );

        let mut audio_a = VlcMediaLibraryMediaItem::new(
            VlcMlMediaType::Audio,
            FACTORY_AUDIO_MEDIA_ID,
            "Factory Audio",
        );
        audio_a.artist_id = DEFAULT_ARTIST_ID;
        audio_a.album_id = DEFAULT_ALBUM_ID;
        audio_a.genre_id = DEFAULT_GENRE_ID;
        audio_a.insertion_date = vlc_tick_from_sec(1);

        let mut audio_b = VlcMediaLibraryMediaItem::new(
            VlcMlMediaType::Audio,
            SORTING_AUDIO_ALPHA_MEDIA_ID,
            "Alpha Audio",
        );
        audio_b.artist_id = OTHER_ARTIST_ID;
        audio_b.album_id = OTHER_ALBUM_ID;
        audio_b.genre_id = OTHER_GENRE_ID;
        audio_b.insertion_date = vlc_tick_from_sec(2);

        let mut video_a = VlcMediaLibraryMediaItem::new(
            VlcMlMediaType::Video,
            FACTORY_VIDEO_MEDIA_ID,
            "Factory Video",
        );
        video_a.insertion_date = vlc_tick_from_sec(3);

        let mut video_b = VlcMediaLibraryMediaItem::new(
            VlcMlMediaType::Video,
            SORTING_VIDEO_ALPHA_MEDIA_ID,
            "Alpha Video",
        );
        video_b.insertion_date = vlc_tick_from_sec(4);

        s.media.insert(FACTORY_AUDIO_MEDIA_ID, audio_a);
        s.media.insert(SORTING_AUDIO_ALPHA_MEDIA_ID, audio_b);
        s.media.insert(FACTORY_VIDEO_MEDIA_ID, video_a);
        s.media.insert(SORTING_VIDEO_ALPHA_MEDIA_ID, video_b);

        s.shows.insert(
            DEFAULT_SHOW_ID,
            VlcMediaLibraryShow {
                library_id: DEFAULT_SHOW_ID,
                title: "Default Show".to_owned(),
                summary: None,
                is_favorite: false,
                episode_media_ids: vec![FACTORY_VIDEO_MEDIA_ID],
            },
        );

        Self {
            store: Mutex::new(s),
        }
    }

    pub fn count_audio_history(&self) -> usize {
        let s = lock_unpoisoned(&self.store);
        s.audio_history.len()
    }

    pub fn set_media_played(&self, media_id: i64, played: bool) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        s.tick_seq += 1;
        let tick = vlc_tick_from_sec(s.tick_seq);
        let Some(media) = s.media.get_mut(&media_id) else {
            return false;
        };
        let mtype = media.media_type;
        if played {
            media.play_count = media.play_count.saturating_add(1);
            media.last_played_date = tick;
            let hist = match mtype {
                VlcMlMediaType::Audio => &mut s.audio_history,
                VlcMlMediaType::Video => &mut s.video_history,
                _ => return true,
            };
            hist.retain(|&id| id != media_id);
            hist.insert(0, media_id);
        } else {
            s.audio_history.retain(|&id| id != media_id);
            s.video_history.retain(|&id| id != media_id);
        }
        true
    }

    pub fn clear_history(&self, _history_type: VlcMlHistoryType) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        s.audio_history.clear();
        s.video_history.clear();
        true
    }

    pub fn media_item(&self, library_id: i64) -> Option<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.store).media.get(&library_id).cloned()
    }

    pub fn artist(&self, library_id: i64) -> Option<VlcMediaLibraryArtist> {
        lock_unpoisoned(&self.store).artists.get(&library_id).cloned()
    }

    pub fn album(&self, library_id: i64) -> Option<VlcMediaLibraryAlbum> {
        lock_unpoisoned(&self.store).albums.get(&library_id).cloned()
    }

    pub fn genre(&self, library_id: i64) -> Option<VlcMediaLibraryGenre> {
        lock_unpoisoned(&self.store).genres.get(&library_id).cloned()
    }

    pub fn show(&self, library_id: i64) -> Option<VlcMediaLibraryShow> {
        lock_unpoisoned(&self.store).shows.get(&library_id).cloned()
    }

    pub fn create_scanned_show(&self, name: &str) -> i64 {
        let mut s = lock_unpoisoned(&self.store);
        s.next_id += 1;
        let ep_id = s.next_id;
        s.next_id += 1;
        let show_id = s.next_id;
        s.tick_seq += 1;
        let mut ep = VlcMediaLibraryMediaItem::new(
            VlcMlMediaType::Video,
            ep_id,
            format!("{name} S01E01"),
        );
        ep.insertion_date = vlc_tick_from_sec(s.tick_seq);
        s.media.insert(ep_id, ep);
        s.shows.insert(
            show_id,
            VlcMediaLibraryShow {
                library_id: show_id,
                title: name.to_owned(),
                summary: None,
                is_favorite: false,
                episode_media_ids: vec![ep_id],
            },
        );
        show_id
    }

    pub fn prepare_movie_fixture(&self) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if !s.movie_fixture_prepared {
            let mut movie = VlcMediaLibraryMediaItem::new(
                VlcMlMediaType::Video,
                FACTORY_MOVIE_MEDIA_ID,
                "Factory Movie",
            );
            movie.is_movie = true;
            s.tick_seq += 1;
            movie.insertion_date = vlc_tick_from_sec(s.tick_seq);
            s.media.insert(FACTORY_MOVIE_MEDIA_ID, movie);
            s.movie_fixture_prepared = true;
        }
        true
    }

    pub fn convert_media_to_movie(&self, media_id: i64) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(m) = s.media.get_mut(&media_id) {
            m.is_movie = true;
            true
        } else {
            false
        }
    }

    pub fn set_favorite(&self, item: &VlcLibraryItem, favorite: bool) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        match item {
            VlcLibraryItem::Media(m) => {
                if let Some(entry) = s.media.get_mut(&m.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
            VlcLibraryItem::Artist(a) => {
                if let Some(entry) = s.artists.get_mut(&a.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
            VlcLibraryItem::Album(a) => {
                if let Some(entry) = s.albums.get_mut(&a.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
            VlcLibraryItem::Genre(g) => {
                if let Some(entry) = s.genres.get_mut(&g.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
            VlcLibraryItem::Show(sh) => {
                if let Some(entry) = s.shows.get_mut(&sh.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
            VlcLibraryItem::Movie(mv) => {
                if let Some(entry) = s.media.get_mut(&mv.library_id) {
                    entry.is_favorite = favorite;
                    return true;
                }
            }
        }
        false
    }

    pub fn set_media_favorite(&self, media_id: i64, favorite: bool) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(m) = s.media.get_mut(&media_id) {
            m.is_favorite = favorite;
            true
        } else {
            false
        }
    }

    pub fn set_media_present(&self, media_id: i64, present: bool) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(m) = s.media.get_mut(&media_id) {
            m.is_present = present;
            true
        } else {
            false
        }
    }

    pub fn set_show_summary(&self, show_id: i64, summary: &str) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(sh) = s.shows.get_mut(&show_id) {
            sh.summary = Some(summary.to_owned());
            true
        } else {
            false
        }
    }

    pub fn rename_artist(&self, artist_id: i64, name: &str) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(a) = s.artists.get_mut(&artist_id) {
            a.name = name.to_owned();
            true
        } else {
            false
        }
    }

    pub fn rename_album(&self, album_id: i64, title: &str) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(a) = s.albums.get_mut(&album_id) {
            a.title = title.to_owned();
            true
        } else {
            false
        }
    }

    pub fn rename_genre(&self, genre_id: i64, name: &str) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(g) = s.genres.get_mut(&genre_id) {
            g.name = name.to_owned();
            true
        } else {
            false
        }
    }

    pub fn rename_media(&self, media_id: i64, title: &str) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        if let Some(m) = s.media.get_mut(&media_id) {
            m.title = title.to_owned();
            m.meta.set("title", title.to_owned());
            true
        } else {
            false
        }
    }

    pub fn delete_entity(&self, event_type: VlcMlEventType, library_id: i64) -> bool {
        let mut s = lock_unpoisoned(&self.store);
        match event_type {
            VlcMlEventType::ArtistDeleted => s.artists.remove(&library_id).is_some(),
            VlcMlEventType::AlbumDeleted => s.albums.remove(&library_id).is_some(),
            VlcMlEventType::GenreDeleted => s.genres.remove(&library_id).is_some(),
            VlcMlEventType::MediaDeleted => {
                let removed = s.media.remove(&library_id).is_some();
                if removed {
                    s.audio_history.retain(|&id| id != library_id);
                    s.video_history.retain(|&id| id != library_id);
                    for artist in s.artists.values_mut() {
                        artist.media_ids.retain(|&id| id != library_id);
                    }
                    for album in s.albums.values_mut() {
                        album.media_ids.retain(|&id| id != library_id);
                    }
                    for genre in s.genres.values_mut() {
                        genre.media_ids.retain(|&id| id != library_id);
                    }
                    for show in s.shows.values_mut() {
                        show.episode_media_ids.retain(|&id| id != library_id);
                    }
                }
                removed
            }
            _ => false,
        }
    }

    fn apply_media_params(
        items: &mut Vec<VlcMediaLibraryMediaItem>,
        params: &VlcMlQueryParams,
    ) {
        if let Some(pat) = params.pattern.as_deref().filter(|p| !p.is_empty()) {
            let pat_lower = pat.to_lowercase();
            items.retain(|m| m.title.to_lowercase().contains(&pat_lower));
        }
        if params.favorite_only {
            items.retain(|m| m.is_favorite);
        }
        match params.sort {
            VlcMlSortingCriteria::Alpha => {
                items.sort_by(|a, b| a.title.cmp(&b.title).then(a.library_id.cmp(&b.library_id)));
            }
            VlcMlSortingCriteria::InsertionDate => {
                items.sort_by(|a, b| {
                    a.insertion_date
                        .cmp(&b.insertion_date)
                        .then(a.library_id.cmp(&b.library_id))
                });
            }
            VlcMlSortingCriteria::PlayCount => {
                items.sort_by(|a, b| {
                    a.play_count
                        .cmp(&b.play_count)
                        .then(a.library_id.cmp(&b.library_id))
                });
            }
            _ => {
                items.sort_by_key(|m| m.library_id);
            }
        }
        if params.desc {
            items.reverse();
        }
        if params.offset > 0 {
            let off = (params.offset as usize).min(items.len());
            items.drain(..off);
        }
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
    }

    pub fn list_audio_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryMediaItem> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s
            .media
            .values()
            .filter(|m| m.media_type == VlcMlMediaType::Audio && m.is_present)
            .cloned()
            .collect();
        Self::apply_media_params(&mut items, params);
        items
    }

    pub fn list_video_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryMediaItem> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s
            .media
            .values()
            .filter(|m| m.media_type == VlcMlMediaType::Video && m.is_present)
            .cloned()
            .collect();
        Self::apply_media_params(&mut items, params);
        items
    }

    pub fn list_audio_history(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryMediaItem> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s
            .audio_history
            .iter()
            .filter_map(|id| s.media.get(id))
            .filter(|m| m.is_present)
            .cloned()
            .collect();
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
        items
    }

    pub fn list_video_history(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryMediaItem> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s
            .video_history
            .iter()
            .filter_map(|id| s.media.get(id))
            .filter(|m| m.is_present)
            .cloned()
            .collect();
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
        items
    }

    pub fn list_artists(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryArtist> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s.artists.values().cloned().collect();
        items.sort_by(|a, b| a.name.cmp(&b.name).then(a.library_id.cmp(&b.library_id)));
        if params.desc {
            items.reverse();
        }
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
        items
    }

    pub fn list_albums(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryAlbum> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s.albums.values().cloned().collect();
        items.sort_by(|a, b| a.title.cmp(&b.title).then(a.library_id.cmp(&b.library_id)));
        if params.desc {
            items.reverse();
        }
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
        items
    }

    pub fn list_genres(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryGenre> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s.genres.values().cloned().collect();
        items.sort_by(|a, b| a.name.cmp(&b.name).then(a.library_id.cmp(&b.library_id)));
        if params.desc {
            items.reverse();
        }
        if params.nb_results > 0 {
            items.truncate(params.nb_results as usize);
        }
        items
    }

    pub fn list_shows(&self) -> Vec<VlcMediaLibraryShow> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s.shows.values().cloned().collect();
        items.sort_by_key(|sh| sh.library_id);
        items
    }

    pub fn list_movies(&self) -> Vec<VlcMediaLibraryMovie> {
        let s = lock_unpoisoned(&self.store);
        let mut items: Vec<_> = s
            .media
            .values()
            .filter_map(|m| m.into_movie())
            .collect();
        items.sort_by_key(|m| m.library_id);
        items
    }

    pub fn list_media_titles(&self) -> Vec<String> {
        let s = lock_unpoisoned(&self.store);
        let mut titles: Vec<_> = s.media.values().map(|m| m.title.clone()).collect();
        titles.sort();
        titles
    }
}

/// Counting semaphore with cancellation support (`dispatch_semaphore_t` equivalent).
#[derive(Clone, Debug)]
pub struct TestSemaphore {
    inner: Arc<(Mutex<SemaphoreState>, Condvar)>,
}

#[derive(Debug)]
struct SemaphoreState {
    count: usize,
    cancelled: bool,
}

impl TestSemaphore {
    pub fn new(initial: usize) -> Self {
        Self {
            inner: Arc::new((
                Mutex::new(SemaphoreState {
                    count: initial,
                    cancelled: false,
                }),
                Condvar::new(),
            )),
        }
    }

    pub fn signal(&self) {
        let (lock, cvar) = &*self.inner;
        let mut state = lock_unpoisoned(lock);
        state.count = state.count.saturating_add(1);
        cvar.notify_one();
    }

    pub fn cancel(&self) {
        let (lock, cvar) = &*self.inner;
        let mut state = lock_unpoisoned(lock);
        state.cancelled = true;
        cvar.notify_all();
    }

    /// Waits up to `timeout` for a signal. Returns `true` if a permit was acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.inner;
        let mut state = lock_unpoisoned(lock);
        let deadline = Instant::now() + timeout;
        while state.count == 0 && !state.cancelled {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (guard, result) = cvar
                .wait_timeout(state, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            state = guard;
            if result.timed_out() && state.count == 0 {
                return false;
            }
        }
        if state.count > 0 {
            state.count -= 1;
            true
        } else {
            false
        }
    }
}

/// Asynchronous serial dispatcher mirroring GCD queues (`dispatch_get_main_queue`
/// and cache read/write barrier queues).
pub struct SerialDispatcher {
    state: Arc<(Mutex<DispatcherState>, Condvar)>,
    worker: Mutex<Option<JoinHandle<()>>>,
    worker_thread_id: Arc<Mutex<Option<ThreadId>>>,
}

struct DispatcherState {
    queue: VecDeque<Box<dyn FnOnce() + Send + 'static>>,
    shutdown: bool,
}

impl SerialDispatcher {
    pub fn new(name: &'static str) -> Self {
        let state = Arc::new((
            Mutex::new(DispatcherState {
                queue: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_thread_id = Arc::new(Mutex::new(None));
        let state_bg = Arc::clone(&state);
        let tid_bg = Arc::clone(&worker_thread_id);
        let handle = thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                *lock_unpoisoned(&tid_bg) = Some(thread::current().id());
                loop {
                    let task = {
                        let (lock, cvar) = &*state_bg;
                        let mut st = lock_unpoisoned(lock);
                        while st.queue.is_empty() && !st.shutdown {
                            st = cvar.wait(st).unwrap_or_else(|e| e.into_inner());
                        }
                        if st.shutdown && st.queue.is_empty() {
                            break;
                        }
                        st.queue.pop_front()
                    };
                    if let Some(job) = task {
                        job();
                    }
                }
            })
            .expect("failed to spawn SerialDispatcher worker thread");

        Self {
            state,
            worker: Mutex::new(Some(handle)),
            worker_thread_id,
        }
    }

    pub fn dispatch_async(&self, task: impl FnOnce() + Send + 'static) {
        let (lock, cvar) = &*self.state;
        let mut st = lock_unpoisoned(lock);
        if st.shutdown {
            return;
        }
        st.queue.push_back(Box::new(task));
        cvar.notify_one();
    }

    pub fn dispatch_sync<R: Send + 'static>(
        &self,
        task: impl FnOnce() -> R + Send + 'static,
    ) -> R {
        let caller_is_worker = {
            let tid = lock_unpoisoned(&self.worker_thread_id);
            *tid == Some(thread::current().id())
        };
        if caller_is_worker {
            return task();
        }
        let result_slot: Arc<(Mutex<Option<R>>, Condvar)> =
            Arc::new((Mutex::new(None), Condvar::new()));
        let slot_clone = Arc::clone(&result_slot);
        self.dispatch_async(move || {
            let val = task();
            let (lock, cvar) = &*slot_clone;
            *lock_unpoisoned(lock) = Some(val);
            cvar.notify_one();
        });
        let (lock, cvar) = &*result_slot;
        let mut guard = lock_unpoisoned(lock);
        while guard.is_none() {
            guard = cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.take().expect("result populated")
    }

    pub fn is_current_thread(&self) -> bool {
        let tid = lock_unpoisoned(&self.worker_thread_id);
        *tid == Some(thread::current().id())
    }
}

impl Drop for SerialDispatcher {
    fn drop(&mut self) {
        {
            let (lock, cvar) = &*self.state;
            let mut st = lock_unpoisoned(lock);
            st.shutdown = true;
            cvar.notify_all();
        }
        let caller_is_worker = self.is_current_thread();
        if !caller_is_worker {
            if let Some(handle) = lock_unpoisoned(&self.worker).take() {
                let _ = handle.join();
            }
        }
    }
}

/// Cache getter identifier corresponding to `@selector(cached...)`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryCacheGetter {
    AudioMedia,
    VideoMedia,
    Artists,
    Albums,
    Genres,
    ListOfShows,
    ListOfMovies,
    RecentAudioMedia,
    RecentMedia,
    RecentlyAddedVideoMedia,
    RecentlyAddedAudioMedia,
    HistoryMedia,
    MediaTitles,
    Unsupported(String),
}

/// Cache queue selector used when reading or writing caches.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CacheQueueKind {
    MediaCache,
    TitleCache,
}

/// Target model cache kind (`VLCLibraryModelTestCacheKind`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLibraryModelTestCacheKind {
    AudioCache,
    VideoCache,
    ArtistCache,
    AlbumCache,
    GenreCache,
    ShowCache,
    MovieCache,
    RecentAudioCache,
    RecentVideoCache,
    RecentlyAddedVideoCache,
    RecentlyAddedAudioCache,
}

#[derive(Debug, Default)]
struct ModelCaches {
    audio_media: Vec<VlcMediaLibraryMediaItem>,
    video_media: Vec<VlcMediaLibraryMediaItem>,
    artists: Vec<VlcMediaLibraryArtist>,
    albums: Vec<VlcMediaLibraryAlbum>,
    genres: Vec<VlcMediaLibraryGenre>,
    shows: Vec<VlcMediaLibraryShow>,
    movies: Vec<VlcMediaLibraryMovie>,
    recent_media: Vec<VlcMediaLibraryMediaItem>,
    recent_audio_media: Vec<VlcMediaLibraryMediaItem>,
    recently_added_video_media: Vec<VlcMediaLibraryMediaItem>,
    recently_added_audio_media: Vec<VlcMediaLibraryMediaItem>,
    history_media: Vec<VlcMediaLibraryMediaItem>,
    media_titles: Vec<String>,
}

#[derive(Debug)]
struct ModelSettings {
    observe_events: bool,
    throttle_interval: f64,
    recent_media_limit: u32,
    recent_audio_media_limit: u32,
    query_params: VlcMlQueryParams,
    generations: HashMap<VlcLibraryCacheGetter, usize>,
}

/// Core pure-Rust model backing the test gates (`VLCLibraryModel`).
pub struct VlcLibraryModelCore {
    pub library: Arc<VlcTestMediaLibrary>,
    caches: Mutex<ModelCaches>,
    settings: Mutex<ModelSettings>,
    media_queue: SerialDispatcher,
    title_queue: SerialDispatcher,
    main_queue: SerialDispatcher,
    main_thread_id: ThreadId,
    next_token: AtomicU64,
}

impl VlcLibraryModelCore {
    pub fn new(library: Arc<VlcTestMediaLibrary>, observe_events: bool) -> Self {
        Self {
            library,
            caches: Mutex::new(ModelCaches::default()),
            settings: Mutex::new(ModelSettings {
                observe_events,
                throttle_interval: 0.25,
                recent_media_limit: DEFAULT_RECENT_MEDIA_LIMIT,
                recent_audio_media_limit: DEFAULT_RECENT_AUDIO_MEDIA_LIMIT,
                query_params: VlcMlQueryParams::default(),
                generations: HashMap::new(),
            }),
            media_queue: SerialDispatcher::new("vlc-lib-media-cache"),
            title_queue: SerialDispatcher::new("vlc-lib-title-cache"),
            main_queue: SerialDispatcher::new("vlc-lib-main"),
            main_thread_id: thread::current().id(),
            next_token: AtomicU64::new(1),
        }
    }

    pub fn query_params(&self) -> VlcMlQueryParams {
        lock_unpoisoned(&self.settings).query_params.clone()
    }

    pub fn set_query_params(&self, params: VlcMlQueryParams) {
        lock_unpoisoned(&self.settings).query_params = params;
    }

    pub fn recent_media_limit(&self) -> u32 {
        lock_unpoisoned(&self.settings).recent_media_limit
    }

    pub fn recent_audio_media_limit(&self) -> u32 {
        lock_unpoisoned(&self.settings).recent_audio_media_limit
    }

    pub fn set_throttle_interval(&self, interval: f64) {
        lock_unpoisoned(&self.settings).throttle_interval = interval;
    }

    pub fn throttle_interval(&self) -> f64 {
        lock_unpoisoned(&self.settings).throttle_interval
    }

    pub fn application_will_terminate(&self) {
        lock_unpoisoned(&self.settings).observe_events = false;
    }

    pub fn is_observing_events(&self) -> bool {
        lock_unpoisoned(&self.settings).observe_events
    }

    pub fn number_of_recent_audio_media(&self) -> usize {
        self.library.count_audio_history()
    }

    pub fn queue_for(&self, kind: CacheQueueKind) -> &SerialDispatcher {
        match kind {
            CacheQueueKind::MediaCache => &self.media_queue,
            CacheQueueKind::TitleCache => &self.title_queue,
        }
    }

    pub fn dispatch_main(&self, cb: impl FnOnce() + Send + 'static) {
        self.main_queue.dispatch_async(cb);
    }

    pub fn is_main_thread(&self) -> bool {
        thread::current().id() == self.main_thread_id || self.main_queue.is_current_thread()
    }

    pub fn read_cache_on_queue<R: Send + 'static>(
        &self,
        queue: CacheQueueKind,
        block: impl FnOnce() -> R + Send + 'static,
    ) -> R {
        self.queue_for(queue).dispatch_sync(block)
    }

    pub fn begin_cache_update_for_getter(&self, getter: &VlcLibraryCacheGetter) -> (u64, usize) {
        let token = self.next_token.fetch_add(1, Ordering::Relaxed);
        let mut s = lock_unpoisoned(&self.settings);
        let entry = s.generations.entry(getter.clone()).or_insert(0);
        *entry += 1;
        (token, *entry)
    }

    pub fn is_current_generation(&self, getter: &VlcLibraryCacheGetter, generation: usize) -> bool {
        let s = lock_unpoisoned(&self.settings);
        s.generations.get(getter).copied().unwrap_or(0) == generation
    }

    pub fn perform_cache_write_for_generation(
        &self,
        generation: usize,
        getter: VlcLibraryCacheGetter,
        queue: CacheQueueKind,
        block: impl FnOnce() + Send + 'static,
    ) {
        let valid = self.is_current_generation(&getter, generation);
        if !valid {
            return;
        }
        self.queue_for(queue).dispatch_async(block);
    }

    pub fn cached_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.read_cache_on_queue(CacheQueueKind::MediaCache, || ());
        lock_unpoisoned(&self.caches).audio_media.clone()
    }

    pub fn set_cached_audio_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).audio_media = items;
    }

    pub fn cached_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches).video_media.clone()
    }

    pub fn set_cached_video_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).video_media = items;
    }

    pub fn cached_artists(&self) -> Vec<VlcMediaLibraryArtist> {
        lock_unpoisoned(&self.caches).artists.clone()
    }

    pub fn set_cached_artists(&self, items: Vec<VlcMediaLibraryArtist>) {
        lock_unpoisoned(&self.caches).artists = items;
    }

    pub fn cached_albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        lock_unpoisoned(&self.caches).albums.clone()
    }

    pub fn set_cached_albums(&self, items: Vec<VlcMediaLibraryAlbum>) {
        lock_unpoisoned(&self.caches).albums = items;
    }

    pub fn cached_genres(&self) -> Vec<VlcMediaLibraryGenre> {
        lock_unpoisoned(&self.caches).genres.clone()
    }

    pub fn set_cached_genres(&self, items: Vec<VlcMediaLibraryGenre>) {
        lock_unpoisoned(&self.caches).genres = items;
    }

    pub fn cached_list_of_shows(&self) -> Vec<VlcMediaLibraryShow> {
        self.read_cache_on_queue(CacheQueueKind::MediaCache, || ());
        lock_unpoisoned(&self.caches).shows.clone()
    }

    pub fn set_cached_list_of_shows(&self, items: Vec<VlcMediaLibraryShow>) {
        lock_unpoisoned(&self.caches).shows = items;
    }

    pub fn cached_list_of_movies(&self) -> Vec<VlcMediaLibraryMovie> {
        lock_unpoisoned(&self.caches).movies.clone()
    }

    pub fn set_cached_list_of_movies(&self, items: Vec<VlcMediaLibraryMovie>) {
        lock_unpoisoned(&self.caches).movies = items;
    }

    pub fn cached_recent_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches).recent_media.clone()
    }

    pub fn set_cached_recent_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).recent_media = items;
    }

    pub fn cached_recent_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches).recent_audio_media.clone()
    }

    pub fn set_cached_recent_audio_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).recent_audio_media = items;
    }

    pub fn cached_recently_added_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches)
            .recently_added_video_media
            .clone()
    }

    pub fn set_cached_recently_added_video_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).recently_added_video_media = items;
    }

    pub fn cached_recently_added_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches)
            .recently_added_audio_media
            .clone()
    }

    pub fn set_cached_recently_added_audio_media(&self, items: Vec<VlcMediaLibraryMediaItem>) {
        lock_unpoisoned(&self.caches).recently_added_audio_media = items;
    }

    pub fn cached_history_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
        lock_unpoisoned(&self.caches).history_media.clone()
    }

    pub fn cached_media_titles(&self) -> Vec<String> {
        lock_unpoisoned(&self.caches).media_titles.clone()
    }

    pub fn set_cached_media_titles(&self, titles: Vec<String>) {
        lock_unpoisoned(&self.caches).media_titles = titles;
    }
}

/// Installs a blocking barrier after a read, so the test can enqueue a pending
/// write. Subsequent reads and writes on that queue wait until the gate is released.
///
/// Port of `VLCLibraryModelTestCacheReadGate`.
pub struct VlcLibraryModelTestCacheReadGate {
    pub core: Arc<VlcLibraryModelCore>,
    state: Mutex<CacheReadGateState>,
    gate_timeout: Duration,
}

#[derive(Default)]
struct CacheReadGateState {
    cache_read_release: Option<TestSemaphore>,
    cache_read_captured: Option<Box<dyn FnOnce() + Send + 'static>>,
}

impl VlcLibraryModelTestCacheReadGate {
    pub fn new(core: Arc<VlcLibraryModelCore>) -> Self {
        Self {
            core,
            state: Mutex::new(CacheReadGateState::default()),
            gate_timeout: DEFAULT_GATE_TIMEOUT,
        }
    }

    pub fn set_gate_timeout(&mut self, timeout: Duration) {
        self.gate_timeout = timeout;
    }

    pub fn hold_writes_following_next_cache_read_with_handler(
        &self,
        handler: impl FnOnce() + Send + 'static,
    ) {
        let mut st = lock_unpoisoned(&self.state);
        if let Some(old) = st.cache_read_release.take() {
            old.cancel();
        }
        st.cache_read_release = Some(TestSemaphore::new(0));
        st.cache_read_captured = Some(Box::new(handler));
    }

    pub fn release_cache_reads(&self) {
        let release = {
            let mut st = lock_unpoisoned(&self.state);
            st.cache_read_captured = None;
            st.cache_read_release.take()
        };
        if let Some(sem) = release {
            sem.signal();
        }
    }

    pub fn read_cache_on_queue<R: Send + 'static>(
        &self,
        queue: CacheQueueKind,
        block: impl FnOnce() -> R + Send + 'static,
    ) -> R {
        let cache = self.core.read_cache_on_queue(queue, block);
        let (captured, release) = {
            let mut st = lock_unpoisoned(&self.state);
            (st.cache_read_captured.take(), st.cache_read_release.clone())
        };
        if let (Some(cap), Some(sem)) = (captured, release) {
            let core = Arc::clone(&self.core);
            let timeout = self.gate_timeout;
            self.core.queue_for(queue).dispatch_async(move || {
                core.dispatch_main(cap);
                sem.wait_timeout(timeout);
            });
        }
        cache
    }
}

impl Drop for VlcLibraryModelTestCacheReadGate {
    fn drop(&mut self) {
        let release = lock_unpoisoned(&self.state).cache_read_release.take();
        if let Some(sem) = release {
            sem.cancel();
        }
    }
}

/// Holds the title queue after a read, delaying title writes but not media writes.
///
/// Port of `VLCLibraryModelTestTitleReadGate`.
pub struct VlcLibraryModelTestTitleReadGate {
    pub read_gate: VlcLibraryModelTestCacheReadGate,
    title_read_captured: Mutex<Option<Box<dyn FnOnce() + Send + 'static>>>,
}

impl VlcLibraryModelTestTitleReadGate {
    pub fn new(library: Arc<VlcTestMediaLibrary>) -> Self {
        let core = Arc::new(VlcLibraryModelCore::new(library, true));
        Self {
            read_gate: VlcLibraryModelTestCacheReadGate::new(core),
            title_read_captured: Mutex::new(None),
        }
    }

    pub fn hold_next_title_read_with_handler(&self, handler: impl FnOnce() + Send + 'static) {
        *lock_unpoisoned(&self.title_read_captured) = Some(Box::new(handler));
    }

    pub fn release_title_read(&self) {
        *lock_unpoisoned(&self.title_read_captured) = None;
        self.read_gate.release_cache_reads();
    }

    pub fn cached_media_titles(&self) -> Vec<String> {
        let captured = lock_unpoisoned(&self.title_read_captured).take();
        if let Some(cap) = captured {
            self.read_gate
                .hold_writes_following_next_cache_read_with_handler(cap);
        }
        let core = Arc::clone(&self.read_gate.core);
        self.read_gate
            .read_cache_on_queue(CacheQueueKind::TitleCache, move || {
                let cached = core.cached_media_titles();
                if cached.is_empty() {
                    let titles = core.library.list_media_titles();
                    core.set_cached_media_titles(titles.clone());
                    titles
                } else {
                    cached
                }
            })
    }
}

struct QueryGateState {
    update_release: Option<TestSemaphore>,
    update_getter: Option<VlcLibraryCacheGetter>,
    update_captured: Option<Box<dyn FnOnce() + Send + 'static>>,
    update_processed: Option<Box<dyn FnOnce() + Send + 'static>>,

    query_release: Option<TestSemaphore>,
    getter: Option<VlcLibraryCacheGetter>,
    held_token: Option<u64>,
    result_captured: Option<Box<dyn FnOnce() + Send + 'static>>,
    query_processed: Option<Box<dyn FnOnce() + Send + 'static>>,

    write_release: Option<TestSemaphore>,
    write_getter: Option<VlcLibraryCacheGetter>,
    write_token: Option<u64>,
    write_captured: Option<Box<dyn FnOnce() + Send + 'static>>,
    write_processed: Option<Box<dyn FnOnce() + Send + 'static>>,
    capture_background_query: bool,

    query_counts: HashMap<VlcLibraryCacheGetter, usize>,
    pending_queries: HashSet<u64>,
    queries_finished: Option<Box<dyn FnOnce() + Send + 'static>>,

    loads_initial_counts: bool,
    initial_counts_loaded: bool,
    initial_count_read_thread: Option<ThreadId>,
    next_pending_start_token: u64,
}

impl Default for QueryGateState {
    fn default() -> Self {
        Self {
            update_release: None,
            update_getter: None,
            update_captured: None,
            update_processed: None,
            query_release: None,
            getter: None,
            held_token: None,
            result_captured: None,
            query_processed: None,
            write_release: None,
            write_getter: None,
            write_token: None,
            write_captured: None,
            write_processed: None,
            capture_background_query: false,
            query_counts: HashMap::new(),
            pending_queries: HashSet::new(),
            queries_finished: None,
            loads_initial_counts: false,
            initial_counts_loaded: false,
            initial_count_read_thread: None,
            next_pending_start_token: 1_000_000_000,
        }
    }
}

/// Holds the requested cache's next result before the real model queues its write.
/// Other queries and invalidations can proceed without depending on timing.
///
/// Port of `VLCLibraryModelTestQueryGate`.
pub struct VlcLibraryModelTestQueryGate {
    pub read_gate: VlcLibraryModelTestCacheReadGate,
    state: Mutex<QueryGateState>,
    did_execute_held_cache_write: Arc<AtomicBool>,
    gate_timeout: Duration,
}

impl VlcLibraryModelTestQueryGate {
    pub fn new(library: Arc<VlcTestMediaLibrary>) -> VlcResult<Self> {
        Self::with_observe_events(library, true)
    }

    pub fn with_observe_events(
        library: Arc<VlcTestMediaLibrary>,
        observe_events: bool,
    ) -> VlcResult<Self> {
        // The last startup count is audio history. Ensure it is nonzero so its
        // publication can be observed without guessing how long startup takes.
        if library.count_audio_history() == 0
            && !library.set_media_played(FACTORY_AUDIO_MEDIA_ID, true)
        {
            return Err(VlcError::Generic(
                "failed to seed initial audio history".to_owned(),
            ));
        }

        let core = Arc::new(VlcLibraryModelCore::new(library, observe_events));
        if !observe_events {
            core.application_will_terminate();
        }
        let gate = Self {
            read_gate: VlcLibraryModelTestCacheReadGate::new(core),
            state: Mutex::new(QueryGateState {
                loads_initial_counts: true,
                ..QueryGateState::default()
            }),
            did_execute_held_cache_write: Arc::new(AtomicBool::new(false)),
            gate_timeout: DEFAULT_GATE_TIMEOUT,
        };
        gate.wait_for_initial_counts()?;
        Ok(gate)
    }

    pub fn set_gate_timeout(&mut self, timeout: Duration) {
        self.gate_timeout = timeout;
        self.read_gate.set_gate_timeout(timeout);
    }

    pub fn core(&self) -> &Arc<VlcLibraryModelCore> {
        &self.read_gate.core
    }

    pub fn query_params(&self) -> VlcMlQueryParams {
        self.core().query_params()
    }

    pub fn recent_media_limit(&self) -> u32 {
        self.core().recent_media_limit()
    }

    pub fn recent_audio_media_limit(&self) -> u32 {
        self.core().recent_audio_media_limit()
    }

    pub fn cached_recent_audio_media(&self) -> Option<Vec<VlcMediaLibraryMediaItem>> {
        {
            let st = lock_unpoisoned(&self.state);
            if st.initial_count_read_thread == Some(thread::current().id()) {
                return None;
            }
        }
        Some(self.core().cached_recent_audio_media())
    }

    pub fn reset_cached_list_of_recent_audio_media(&self) {
        {
            let st = lock_unpoisoned(&self.state);
            if st.initial_count_read_thread == Some(thread::current().id()) {
                return;
            }
        }
        let getter = VlcLibraryCacheGetter::RecentAudioMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let mut params = self.core().query_params();
        params.sort = VlcMlSortingCriteria::Default;
        params.desc = true;
        params.nb_results = self.core().recent_audio_media_limit();
        let items = self.core().library.list_audio_history(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_recent_audio_media(items);
            },
        );
    }

    pub fn initial_counts_loaded(&self) -> bool {
        {
            let mut st = lock_unpoisoned(&self.state);
            if !st.loads_initial_counts || st.initial_counts_loaded {
                return true;
            }
            st.initial_count_read_thread = Some(thread::current().id());
        }
        let count = self.core().number_of_recent_audio_media();
        let mut st = lock_unpoisoned(&self.state);
        st.initial_count_read_thread = None;
        st.initial_counts_loaded = count > 0;
        st.initial_counts_loaded
    }

    pub fn wait_for_initial_counts(&self) -> VlcResult<()> {
        for _ in 0..INITIAL_COUNT_MAX_ATTEMPTS {
            if self.initial_counts_loaded() {
                return Ok(());
            }
            thread::yield_now();
        }
        if self.initial_counts_loaded() {
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }

    pub fn hold_next_cache_update_for_getter(
        &self,
        getter: VlcLibraryCacheGetter,
        handler: impl FnOnce() + Send + 'static,
        completion_handler: impl FnOnce() + Send + 'static,
    ) {
        let mut st = lock_unpoisoned(&self.state);
        if let Some(old) = st.update_release.take() {
            old.cancel();
        }
        st.update_release = Some(TestSemaphore::new(0));
        st.update_getter = Some(getter);
        st.update_captured = Some(Box::new(handler));
        st.update_processed = Some(Box::new(completion_handler));
    }

    pub fn release_cache_update(&self) {
        let release = lock_unpoisoned(&self.state).update_release.clone();
        if let Some(sem) = release {
            sem.signal();
        }
    }

    pub fn hold_next_query_result_for_getter(
        &self,
        getter: VlcLibraryCacheGetter,
        handler: impl FnOnce() + Send + 'static,
        completion_handler: impl FnOnce() + Send + 'static,
    ) {
        let mut st = lock_unpoisoned(&self.state);
        if let Some(old) = st.query_release.take() {
            old.cancel();
        }
        st.query_release = Some(TestSemaphore::new(0));
        st.getter = Some(getter);
        st.held_token = None;
        st.result_captured = Some(Box::new(handler));
        st.query_processed = Some(Box::new(completion_handler));
    }

    pub fn release_query(&self) {
        let release = lock_unpoisoned(&self.state).query_release.clone();
        if let Some(sem) = release {
            sem.signal();
        }
    }

    pub fn hold_next_cache_refresh_for_getter(
        &self,
        getter: VlcLibraryCacheGetter,
        handler: impl FnOnce() + Send + 'static,
        completion_handler: impl FnOnce() + Send + 'static,
    ) {
        self.hold_next_query_result_for_getter(getter, handler, completion_handler);
        lock_unpoisoned(&self.state).capture_background_query = true;
    }

    pub fn hold_next_cache_write_for_getter(
        &self,
        getter: VlcLibraryCacheGetter,
        handler: impl FnOnce() + Send + 'static,
        completion_handler: impl FnOnce() + Send + 'static,
    ) {
        self.did_execute_held_cache_write
            .store(false, Ordering::SeqCst);
        let mut st = lock_unpoisoned(&self.state);
        if let Some(old) = st.write_release.take() {
            old.cancel();
        }
        st.write_getter = Some(getter);
        st.write_token = None;
        st.write_release = Some(TestSemaphore::new(0));
        st.write_captured = Some(Box::new(handler));
        st.write_processed = Some(Box::new(completion_handler));
    }

    pub fn release_cache_write(&self) {
        let release = lock_unpoisoned(&self.state).write_release.clone();
        if let Some(sem) = release {
            sem.signal();
        }
    }

    pub fn did_execute_held_cache_write(&self) -> bool {
        self.did_execute_held_cache_write.load(Ordering::SeqCst)
    }

    pub fn begin_cache_update_for_getter(&self, getter: &VlcLibraryCacheGetter) -> (u64, usize) {
        let (captured, processed, release, pending_start) = {
            let mut st = lock_unpoisoned(&self.state);
            if st.update_getter.as_ref() == Some(getter) && st.update_captured.is_some() {
                let cap = st.update_captured.take();
                let proc_cb = st.update_processed.take();
                let rel = st.update_release.clone();
                st.next_pending_start_token += 1;
                let pending = st.next_pending_start_token;
                st.pending_queries.insert(pending);
                (cap, proc_cb, rel, Some(pending))
            } else {
                (None, None, None, None)
            }
        };

        if let Some(cap) = captured {
            self.core().dispatch_main(cap);
            if let Some(sem) = release {
                sem.wait_timeout(self.gate_timeout);
            }
        }

        let (token, generation) = self.core().begin_cache_update_for_getter(getter);

        {
            let mut st = lock_unpoisoned(&self.state);
            st.pending_queries.insert(token);
            if let Some(ps) = pending_start {
                st.pending_queries.remove(&ps);
            }
            let cnt = st.query_counts.entry(getter.clone()).or_insert(0);
            *cnt += 1;

            // Main-thread or explicitly flagged background refresh captures the token.
            let allow_capture = self.core().is_main_thread()
                || st.capture_background_query
                || !self.core().is_observing_events();
            if st.getter.as_ref() == Some(getter) && st.held_token.is_none() && allow_capture {
                st.held_token = Some(token);
                st.capture_background_query = false;
            }
            if st.write_getter.as_ref() == Some(getter)
                && st.write_token.is_none()
                && (self.core().is_main_thread() || !self.core().is_observing_events())
            {
                st.write_token = Some(token);
            }
        }

        if let Some(proc_cb) = processed {
            self.core().dispatch_main(proc_cb);
        }

        (token, generation)
    }

    pub fn cancel_cache_update_for_token(&self, token: u64, _getter: &VlcLibraryCacheGetter) {
        let finished = {
            let mut st = lock_unpoisoned(&self.state);
            st.pending_queries.remove(&token);
            if st.pending_queries.is_empty() {
                st.queries_finished.take()
            } else {
                None
            }
        };
        if let Some(cb) = finished {
            self.core().dispatch_main(cb);
        }
    }

    pub fn query_count_for_getter(&self, getter: &VlcLibraryCacheGetter) -> usize {
        lock_unpoisoned(&self.state)
            .query_counts
            .get(getter)
            .copied()
            .unwrap_or(0)
    }

    pub fn finish_pending_queries_with_completion(
        &self,
        completion: impl FnOnce() + Send + 'static,
    ) -> VlcResult<()> {
        self.wait_for_initial_counts()?;
        let _ = self.core().cached_audio_media();
        let _ = self.core().cached_albums();
        let _ = self.core().cached_artists();
        let _ = self.core().cached_genres();

        let pending_empty = {
            let mut st = lock_unpoisoned(&self.state);
            if st.pending_queries.is_empty() {
                true
            } else {
                st.queries_finished = Some(Box::new(completion));
                return Ok(());
            }
        };
        if pending_empty {
            self.core().dispatch_main(completion);
        }
        Ok(())
    }

    pub fn refresh_cache_for_getter(&self, getter: &VlcLibraryCacheGetter) -> VlcResult<()> {
        match getter {
            VlcLibraryCacheGetter::AudioMedia => self.reset_cached_list_of_audio_media(),
            VlcLibraryCacheGetter::VideoMedia => self.reset_cached_list_of_video_media(),
            VlcLibraryCacheGetter::Artists => self.reset_cached_list_of_artists(),
            VlcLibraryCacheGetter::Albums => self.reset_cached_list_of_albums(),
            VlcLibraryCacheGetter::Genres => self.reset_cached_list_of_genres(),
            VlcLibraryCacheGetter::ListOfShows => self.reset_cached_list_of_shows(),
            VlcLibraryCacheGetter::ListOfMovies => self.reset_cached_list_of_movies(),
            VlcLibraryCacheGetter::RecentAudioMedia => {
                self.reset_cached_list_of_recent_audio_media()
            }
            VlcLibraryCacheGetter::RecentMedia => self.reset_cached_list_of_recent_media(),
            VlcLibraryCacheGetter::RecentlyAddedVideoMedia => {
                self.reset_cached_list_of_recently_added_video_media()
            }
            VlcLibraryCacheGetter::RecentlyAddedAudioMedia => {
                self.reset_cached_list_of_recently_added_audio_media()
            }
            VlcLibraryCacheGetter::HistoryMedia => self.reset_cached_list_of_history_media(),
            other => {
                return Err(VlcError::Unsupported(format!(
                    "Unsupported cache getter: {other:?}"
                )));
            }
        }
        Ok(())
    }

    pub fn reset_cached_list_of_audio_media(&self) {
        let getter = VlcLibraryCacheGetter::AudioMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let items = self.core().library.list_audio_media(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_audio_media(items);
            },
        );
    }

    pub fn reset_cached_list_of_video_media(&self) {
        let getter = VlcLibraryCacheGetter::VideoMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let items = self.core().library.list_video_media(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_video_media(items);
            },
        );
    }

    pub fn reset_cached_list_of_artists(&self) {
        let getter = VlcLibraryCacheGetter::Artists;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let items = self.core().library.list_artists(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_artists(items);
            },
        );
    }

    pub fn reset_cached_list_of_albums(&self) {
        let getter = VlcLibraryCacheGetter::Albums;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let items = self.core().library.list_albums(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_albums(items);
            },
        );
    }

    pub fn reset_cached_list_of_genres(&self) {
        let getter = VlcLibraryCacheGetter::Genres;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let items = self.core().library.list_genres(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_genres(items);
            },
        );
    }

    pub fn reset_cached_list_of_shows(&self) {
        let getter = VlcLibraryCacheGetter::ListOfShows;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let items = self.core().library.list_shows();
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_list_of_shows(items);
            },
        );
    }

    pub fn reset_cached_list_of_movies(&self) {
        let getter = VlcLibraryCacheGetter::ListOfMovies;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let items = self.core().library.list_movies();
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_list_of_movies(items);
            },
        );
    }

    pub fn reset_cached_list_of_recent_media(&self) {
        let getter = VlcLibraryCacheGetter::RecentMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let mut params = self.core().query_params();
        params.sort = VlcMlSortingCriteria::Default;
        params.desc = true;
        params.nb_results = self.core().recent_media_limit();
        let items = self.core().library.list_video_history(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_recent_media(items);
            },
        );
    }

    pub fn reset_cached_list_of_recently_added_video_media(&self) {
        let getter = VlcLibraryCacheGetter::RecentlyAddedVideoMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let mut params = self.core().query_params();
        params.sort = VlcMlSortingCriteria::InsertionDate;
        params.desc = true;
        params.nb_results = RECENTLY_ADDED_LIMIT;
        let items = self.core().library.list_video_media(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_recently_added_video_media(items);
            },
        );
    }

    pub fn reset_cached_list_of_recently_added_audio_media(&self) {
        let getter = VlcLibraryCacheGetter::RecentlyAddedAudioMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let mut params = self.core().query_params();
        params.sort = VlcMlSortingCriteria::InsertionDate;
        params.desc = true;
        params.nb_results = RECENTLY_ADDED_LIMIT;
        let items = self.core().library.list_audio_media(&params);
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                core.set_cached_recently_added_audio_media(items);
            },
        );
    }

    pub fn reset_cached_list_of_history_media(&self) {
        let getter = VlcLibraryCacheGetter::HistoryMedia;
        let (token, generation) = self.begin_cache_update_for_getter(&getter);
        let params = self.core().query_params();
        let mut items = self.core().library.list_video_history(&params);
        items.extend(self.core().library.list_audio_history(&params));
        let core = Arc::clone(self.core());
        self.perform_cache_write_for_generation(
            generation,
            token,
            getter,
            CacheQueueKind::MediaCache,
            move || {
                lock_unpoisoned(&core.caches).history_media = items;
            },
        );
    }

    pub fn perform_cache_write_for_generation(
        &self,
        generation: usize,
        token: u64,
        getter: VlcLibraryCacheGetter,
        queue: CacheQueueKind,
        block: impl FnOnce() + Send + 'static,
    ) {
        let (
            finished,
            result_captured,
            write_captured,
            mut processed,
            query_release,
            write_release,
        ) = {
            let mut st = lock_unpoisoned(&self.state);
            st.pending_queries.remove(&token);
            let fin = if st.pending_queries.is_empty() {
                st.queries_finished.take()
            } else {
                None
            };

            let (res_cap, res_proc, q_rel) = if st.held_token == Some(token) {
                (
                    st.result_captured.take(),
                    st.query_processed.take(),
                    st.query_release.clone(),
                )
            } else {
                (None, None, None)
            };

            let (wr_cap, wr_proc, wr_rel) =
                if st.write_token == Some(token) && st.write_captured.is_some() {
                    (
                        st.write_captured.take(),
                        st.write_processed.take(),
                        st.write_release.clone(),
                    )
                } else {
                    (None, None, None)
                };

            (fin, res_cap, wr_cap, wr_proc.or(res_proc), q_rel, wr_rel)
        };

        if let Some(fin) = finished {
            self.core().dispatch_main(fin);
        }

        if let Some(res_cap) = result_captured {
            self.core().dispatch_main(res_cap);
            if self.core().is_main_thread() {
                let core = Arc::clone(self.core());
                let timeout = self.gate_timeout;
                let proc_cb = processed.take();
                thread::spawn(move || {
                    if let Some(sem) = query_release {
                        sem.wait_timeout(timeout);
                    }
                    core.perform_cache_write_for_generation(generation, getter, queue, block);
                    if let Some(p) = proc_cb {
                        let core_m = Arc::clone(&core);
                        core.queue_for(queue).dispatch_async(move || {
                            core_m.dispatch_main(p);
                        });
                    }
                });
                return;
            }
            if let Some(sem) = query_release {
                sem.wait_timeout(self.gate_timeout);
            }
        }

        let has_write_gate = write_captured.is_some();
        if has_write_gate {
            let timeout = self.gate_timeout;
            self.core().queue_for(queue).dispatch_async(move || {
                if let Some(sem) = write_release {
                    sem.wait_timeout(timeout);
                }
            });
        }

        if let Some(wr_cap) = write_captured {
            let did_exec = Arc::clone(&self.did_execute_held_cache_write);
            self.core()
                .perform_cache_write_for_generation(generation, getter, queue, move || {
                    did_exec.store(true, Ordering::SeqCst);
                    block();
                });
            self.core().dispatch_main(wr_cap);
            if let Some(p) = processed.take() {
                let core_m = Arc::clone(self.core());
                self.core().queue_for(queue).dispatch_async(move || {
                    core_m.dispatch_main(p);
                });
            }
            return;
        }

        self.core()
            .perform_cache_write_for_generation(generation, getter, queue, block);

        if let Some(p) = processed {
            let core_m = Arc::clone(self.core());
            self.core().queue_for(queue).dispatch_async(move || {
                core_m.dispatch_main(p);
            });
        }
    }

    /// Event handler: `handleMediaItemAddedEvent`.
    pub fn handle_media_item_added_event(&self, event: &VlcMlEvent) {
        if let Some(media) = &event.media {
            match media.media_type {
                VlcMlMediaType::Audio => {
                    self.reset_cached_list_of_audio_media();
                    self.reset_cached_list_of_recently_added_audio_media();
                }
                VlcMlMediaType::Video => {
                    self.reset_cached_list_of_video_media();
                    self.reset_cached_list_of_recently_added_video_media();
                    if media.is_movie {
                        self.reset_cached_list_of_movies();
                    }
                    self.reset_cached_list_of_shows();
                }
                _ => {}
            }
        }
    }

    /// Event handler: `handleMediaItemUpdateEvent`.
    pub fn handle_media_item_update_event(&self, event: &VlcMlEvent) {
        if let Some(updated) = self.core().library.media_item(event.entity_id) {
            let mut caches = lock_unpoisoned(&self.core().caches);
            for item in &mut caches.audio_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
            for item in &mut caches.video_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
            for item in &mut caches.recent_audio_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
            for item in &mut caches.recent_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
            for item in &mut caches.recently_added_audio_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
            for item in &mut caches.recently_added_video_media {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
        }
    }

    /// Event handler: `handleMediaItemDeletionEvent`.
    pub fn handle_media_item_deletion_event(&self, event: &VlcMlEvent) {
        let id = event.entity_id;
        let mut caches = lock_unpoisoned(&self.core().caches);
        caches.audio_media.retain(|m| m.library_id != id);
        caches.video_media.retain(|m| m.library_id != id);
        caches.recent_audio_media.retain(|m| m.library_id != id);
        caches.recent_media.retain(|m| m.library_id != id);
        caches
            .recently_added_audio_media
            .retain(|m| m.library_id != id);
        caches
            .recently_added_video_media
            .retain(|m| m.library_id != id);
        caches.movies.retain(|m| m.library_id != id);
        for show in &mut caches.shows {
            show.episode_media_ids.retain(|&ep| ep != id);
        }
    }

    /// Event handler: `handleArtistUpdateEvent`.
    pub fn handle_artist_update_event(&self, event: &VlcMlEvent) {
        if let Some(updated) = self.core().library.artist(event.entity_id) {
            let mut caches = lock_unpoisoned(&self.core().caches);
            for item in &mut caches.artists {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
        }
    }

    /// Event handler: `handleArtistDeletionEvent`.
    pub fn handle_artist_deletion_event(&self, event: &VlcMlEvent) {
        let mut caches = lock_unpoisoned(&self.core().caches);
        caches.artists.retain(|a| a.library_id != event.entity_id);
    }

    /// Event handler: `handleAlbumUpdateEvent`.
    pub fn handle_album_update_event(&self, event: &VlcMlEvent) {
        if let Some(updated) = self.core().library.album(event.entity_id) {
            let mut caches = lock_unpoisoned(&self.core().caches);
            for item in &mut caches.albums {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
        }
    }

    /// Event handler: `handleAlbumDeletionEvent`.
    pub fn handle_album_deletion_event(&self, event: &VlcMlEvent) {
        let mut caches = lock_unpoisoned(&self.core().caches);
        caches.albums.retain(|a| a.library_id != event.entity_id);
    }

    /// Event handler: `handleGenreUpdateEvent`.
    pub fn handle_genre_update_event(&self, event: &VlcMlEvent) {
        if let Some(updated) = self.core().library.genre(event.entity_id) {
            let mut caches = lock_unpoisoned(&self.core().caches);
            for item in &mut caches.genres {
                if item.library_id == updated.library_id {
                    *item = updated.clone();
                }
            }
        }
    }

    /// Event handler: `handleGenreDeletionEvent`.
    pub fn handle_genre_deletion_event(&self, event: &VlcMlEvent) {
        let mut caches = lock_unpoisoned(&self.core().caches);
        caches.genres.retain(|g| g.library_id != event.entity_id);
    }
}

impl Drop for VlcLibraryModelTestQueryGate {
    fn drop(&mut self) {
        let mut st = lock_unpoisoned(&self.state);
        if let Some(sem) = st.update_release.take() {
            sem.cancel();
        }
        if let Some(sem) = st.query_release.take() {
            sem.cancel();
        }
        if let Some(sem) = st.write_release.take() {
            sem.cancel();
        }
    }
}

struct ShowQueriesState {
    show_list_query_count: usize,
    show_query_counts: HashMap<i64, usize>,
    expected_deletion_ids: Option<HashSet<i64>>,
    deletions_submitted: Option<Box<dyn FnOnce() + Send + 'static>>,
    show_query_release: Option<TestSemaphore>,
    show_query_captured: Option<Box<dyn FnOnce() + Send + 'static>>,
    show_query_processed: Option<Box<dyn FnOnce() + Send + 'static>>,
    targeted_show_queries_active: usize,
    targeted_show_queries_waiters: Vec<Box<dyn FnOnce() + Send + 'static>>,
}

impl Default for ShowQueriesState {
    fn default() -> Self {
        Self {
            show_list_query_count: 0,
            show_query_counts: HashMap::new(),
            expected_deletion_ids: None,
            deletions_submitted: None,
            show_query_release: None,
            show_query_captured: None,
            show_query_processed: None,
            targeted_show_queries_active: 0,
            targeted_show_queries_waiters: Vec::new(),
        }
    }
}

/// Counts full/targeted show queries and observes removal submissions, allowing
/// tests to distinguish a targeted refresh from a complete show-list rebuild.
///
/// Port of `VLCLibraryModelTestShowQueries`.
pub struct VlcLibraryModelTestShowQueries {
    pub query_gate: Arc<VlcLibraryModelTestQueryGate>,
    state: Mutex<ShowQueriesState>,
    gate_timeout: Duration,
}

impl VlcLibraryModelTestShowQueries {
    pub fn new(library: Arc<VlcTestMediaLibrary>) -> VlcResult<Self> {
        Ok(Self {
            query_gate: Arc::new(VlcLibraryModelTestQueryGate::new(library)?),
            state: Mutex::new(ShowQueriesState::default()),
            gate_timeout: DEFAULT_GATE_TIMEOUT,
        })
    }

    pub fn with_observe_events(
        library: Arc<VlcTestMediaLibrary>,
        observe_events: bool,
    ) -> VlcResult<Self> {
        Ok(Self {
            query_gate: Arc::new(VlcLibraryModelTestQueryGate::with_observe_events(
                library,
                observe_events,
            )?),
            state: Mutex::new(ShowQueriesState::default()),
            gate_timeout: DEFAULT_GATE_TIMEOUT,
        })
    }

    pub fn set_gate_timeout(&mut self, timeout: Duration) {
        self.gate_timeout = timeout;
    }

    pub fn show_list_query_count(&self) -> usize {
        lock_unpoisoned(&self.state).show_list_query_count
    }

    pub fn show_query_counts(&self) -> HashMap<i64, usize> {
        lock_unpoisoned(&self.state).show_query_counts.clone()
    }

    pub fn reset_cached_list_of_shows(&self) {
        lock_unpoisoned(&self.state).show_list_query_count += 1;
        self.query_gate.reset_cached_list_of_shows();
    }

    pub fn refresh_cached_show_for_library_id(&self, library_id: i64) {
        let (token, generation) = {
            let mut st = lock_unpoisoned(&self.state);
            st.targeted_show_queries_active += 1;
            let entry = st.show_query_counts.entry(library_id).or_insert(0);
            *entry += 1;
            drop(st);
            self.query_gate
                .begin_cache_update_for_getter(&VlcLibraryCacheGetter::ListOfShows)
        };

        let show = self.query_gate.core().library.show(library_id);
        self.update_cached_show(show, library_id, generation, token);
    }

    pub fn observe_deletions_for_media_ids(
        &self,
        media_ids: &[i64],
        handler: impl FnOnce() + Send + 'static,
    ) {
        let mut st = lock_unpoisoned(&self.state);
        st.expected_deletion_ids = Some(media_ids.iter().copied().collect());
        st.deletions_submitted = Some(Box::new(handler));
    }

    pub fn hold_next_show_query_result_with_handler(
        &self,
        handler: impl FnOnce() + Send + 'static,
        completion_handler: impl FnOnce() + Send + 'static,
    ) {
        let mut st = lock_unpoisoned(&self.state);
        if let Some(old) = st.show_query_release.take() {
            old.cancel();
        }
        st.show_query_release = Some(TestSemaphore::new(0));
        st.show_query_captured = Some(Box::new(handler));
        st.show_query_processed = Some(Box::new(completion_handler));
    }

    pub fn release_show_query(&self) {
        let release = lock_unpoisoned(&self.state).show_query_release.clone();
        if let Some(sem) = release {
            sem.signal();
        }
    }

    pub fn update_cached_show(
        &self,
        show: Option<VlcMediaLibraryShow>,
        library_id: i64,
        generation: usize,
        token: u64,
    ) {
        let (captured, processed, release) = {
            let mut st = lock_unpoisoned(&self.state);
            let cap = st.show_query_captured.take();
            let proc_cb = st.show_query_processed.take();
            let rel = st.show_query_release.clone();
            (cap, proc_cb, rel)
        };

        if let Some(cap) = captured {
            self.query_gate.core().dispatch_main(cap);
            if let Some(sem) = release {
                sem.wait_timeout(self.gate_timeout);
            }
        }

        let core = Arc::clone(self.query_gate.core());
        self.query_gate.perform_cache_write_for_generation(
            generation,
            token,
            VlcLibraryCacheGetter::ListOfShows,
            CacheQueueKind::MediaCache,
            move || {
                let mut caches = lock_unpoisoned(&core.caches);
                caches.shows.retain(|s| s.library_id != library_id);
                if let Some(sh) = show {
                    caches.shows.push(sh);
                    caches.shows.sort_by_key(|s| s.library_id);
                }
            },
        );

        // Drain the submitted write without holding the model lock.
        let _ = self.query_gate.core().cached_list_of_shows();

        let waiters = {
            let mut st = lock_unpoisoned(&self.state);
            st.targeted_show_queries_active = st.targeted_show_queries_active.saturating_sub(1);
            if st.targeted_show_queries_active == 0 {
                std::mem::take(&mut st.targeted_show_queries_waiters)
            } else {
                Vec::new()
            }
        };
        for w in waiters {
            self.query_gate.core().dispatch_main(w);
        }

        if let Some(proc_cb) = processed {
            self.query_gate.core().dispatch_main(proc_cb);
        }
    }

    pub fn finish_pending_queries_with_completion(
        &self,
        completion: impl FnOnce() + Send + 'static,
    ) -> VlcResult<()> {
        let mut st = lock_unpoisoned(&self.state);
        if st.targeted_show_queries_active == 0 {
            drop(st);
            self.query_gate
                .finish_pending_queries_with_completion(completion)
        } else {
            let gate = Arc::clone(&self.query_gate);
            st.targeted_show_queries_waiters.push(Box::new(move || {
                let _ = gate.finish_pending_queries_with_completion(completion);
            }));
            Ok(())
        }
    }

    pub fn handle_media_item_deletion_event(&self, event: &VlcMlEvent) {
        self.query_gate.handle_media_item_deletion_event(event);
        let callback = {
            let mut st = lock_unpoisoned(&self.state);
            if let Some(expected) = st.expected_deletion_ids.as_mut() {
                expected.remove(&event.entity_id);
                if expected.is_empty() {
                    st.expected_deletion_ids = None;
                    st.deletions_submitted.take()
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(cb) = callback {
            self.query_gate.core().dispatch_main(cb);
        }
    }
}

impl Drop for VlcLibraryModelTestShowQueries {
    fn drop(&mut self) {
        let release = lock_unpoisoned(&self.state).show_query_release.take();
        if let Some(sem) = release {
            sem.cancel();
        }
    }
}

fn query_library_items(
    library: &VlcTestMediaLibrary,
    kind: VlcLibraryModelTestCacheKind,
    model: Option<&VlcLibraryModelTestQueryGate>,
) -> Option<Vec<VlcLibraryItem>> {
    let mut params = model.map(|m| m.query_params()).unwrap_or_default();

    if matches!(
        kind,
        VlcLibraryModelTestCacheKind::RecentAudioCache
            | VlcLibraryModelTestCacheKind::RecentVideoCache
    ) {
        params.sort = VlcMlSortingCriteria::Default;
        params.desc = true;
        params.nb_results = match (kind, model) {
            (VlcLibraryModelTestCacheKind::RecentAudioCache, Some(m)) => {
                m.recent_audio_media_limit()
            }
            (_, Some(m)) => m.recent_media_limit(),
            _ => DEFAULT_RECENT_MEDIA_LIMIT,
        };
    }

    if matches!(
        kind,
        VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache
            | VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache
    ) {
        params.sort = VlcMlSortingCriteria::InsertionDate;
        params.desc = true;
        params.nb_results = RECENTLY_ADDED_LIMIT;
    }

    match kind {
        VlcLibraryModelTestCacheKind::AudioCache
        | VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => Some(
            library
                .list_audio_media(&params)
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::VideoCache
        | VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => Some(
            library
                .list_video_media(&params)
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::RecentAudioCache => Some(
            library
                .list_audio_history(&params)
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::RecentVideoCache => Some(
            library
                .list_video_history(&params)
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::ArtistCache => Some(
            library
                .list_artists(&params)
                .into_iter()
                .map(VlcLibraryItem::Artist)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::AlbumCache => Some(
            library
                .list_albums(&params)
                .into_iter()
                .map(VlcLibraryItem::Album)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::GenreCache => Some(
            library
                .list_genres(&params)
                .into_iter()
                .map(VlcLibraryItem::Genre)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::ShowCache => Some(
            library
                .list_shows()
                .into_iter()
                .map(VlcLibraryItem::Show)
                .collect(),
        ),
        VlcLibraryModelTestCacheKind::MovieCache => Some(
            library
                .list_movies()
                .into_iter()
                .map(VlcLibraryItem::Movie)
                .collect(),
        ),
    }
}

/// Real persisted records and queries, with model events delivered explicitly so
/// the tests control their order.
///
/// Port of `VLCLibraryModelTestOverlapFixture`.
pub struct VlcLibraryModelTestOverlapFixture {
    kind: VlcLibraryModelTestCacheKind,
    changed_media_id: i64,
    pending_media_id: i64,
    model: Arc<VlcLibraryModelTestQueryGate>,
    pending_item: VlcLibraryItem,
    changed_item: VlcLibraryItem,
}

impl VlcLibraryModelTestOverlapFixture {
    pub fn new(
        library: Arc<VlcTestMediaLibrary>,
        kind: VlcLibraryModelTestCacheKind,
    ) -> VlcResult<Self> {
        let audio = library
            .media_item(FACTORY_AUDIO_MEDIA_ID)
            .ok_or_else(|| VlcError::NotFound("factory audio media missing".to_owned()))?;
        let other_audio = library
            .media_item(SORTING_AUDIO_ALPHA_MEDIA_ID)
            .ok_or_else(|| VlcError::NotFound("sorting audio alpha media missing".to_owned()))?;
        let video = library
            .media_item(FACTORY_VIDEO_MEDIA_ID)
            .ok_or_else(|| VlcError::NotFound("factory video media missing".to_owned()))?;
        let other_video = library
            .media_item(SORTING_VIDEO_ALPHA_MEDIA_ID)
            .ok_or_else(|| VlcError::NotFound("sorting video alpha media missing".to_owned()))?;

        let mut changed_media_id = 0_i64;
        let mut pending_media_id = 0_i64;

        let (pending_item, changed_item) = match kind {
            VlcLibraryModelTestCacheKind::AudioCache
            | VlcLibraryModelTestCacheKind::RecentAudioCache
            | VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => (
                VlcLibraryItem::Media(audio.clone()),
                VlcLibraryItem::Media(other_audio.clone()),
            ),
            VlcLibraryModelTestCacheKind::VideoCache
            | VlcLibraryModelTestCacheKind::RecentVideoCache
            | VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => (
                VlcLibraryItem::Media(video.clone()),
                VlcLibraryItem::Media(other_video.clone()),
            ),
            VlcLibraryModelTestCacheKind::ArtistCache => {
                let pending = library
                    .artist(audio.artist_id)
                    .ok_or_else(|| VlcError::NotFound("pending artist missing".to_owned()))?;
                let changed = library
                    .artist(other_audio.artist_id)
                    .ok_or_else(|| VlcError::NotFound("changed artist missing".to_owned()))?;
                (
                    VlcLibraryItem::Artist(pending),
                    VlcLibraryItem::Artist(changed),
                )
            }
            VlcLibraryModelTestCacheKind::AlbumCache => {
                let pending = library
                    .album(audio.album_id)
                    .ok_or_else(|| VlcError::NotFound("pending album missing".to_owned()))?;
                let changed = library
                    .album(other_audio.album_id)
                    .ok_or_else(|| VlcError::NotFound("changed album missing".to_owned()))?;
                (
                    VlcLibraryItem::Album(pending),
                    VlcLibraryItem::Album(changed),
                )
            }
            VlcLibraryModelTestCacheKind::GenreCache => {
                let pending = library
                    .genre(audio.genre_id)
                    .ok_or_else(|| VlcError::NotFound("pending genre missing".to_owned()))?;
                let changed = library
                    .genre(other_audio.genre_id)
                    .ok_or_else(|| VlcError::NotFound("changed genre missing".to_owned()))?;
                (
                    VlcLibraryItem::Genre(pending),
                    VlcLibraryItem::Genre(changed),
                )
            }
            VlcLibraryModelTestCacheKind::ShowCache => {
                let show_id = library.create_scanned_show("Overlap New Show");
                let pending = library
                    .show(show_id)
                    .ok_or_else(|| VlcError::NotFound("created show missing".to_owned()))?;
                pending_media_id = pending.first_media_id().unwrap_or(0);
                let changed = library
                    .show(DEFAULT_SHOW_ID)
                    .ok_or_else(|| VlcError::NotFound("default show missing".to_owned()))?;
                changed_media_id = video.library_id;
                (
                    VlcLibraryItem::Show(pending),
                    VlcLibraryItem::Show(changed),
                )
            }
            VlcLibraryModelTestCacheKind::MovieCache => {
                if !library.prepare_movie_fixture()
                    || !library.convert_media_to_movie(other_video.library_id)
                {
                    return Err(VlcError::Generic(
                        "failed to prepare movie fixture".to_owned(),
                    ));
                }
                let movies = query_library_items(&library, kind, None).unwrap_or_default();
                let mut pending = None;
                let mut changed = None;
                for mv in movies {
                    if mv.library_id() == FACTORY_MOVIE_MEDIA_ID {
                        pending = Some(mv);
                    } else if mv.library_id() == other_video.library_id {
                        changed = Some(mv);
                    }
                }
                let p = pending
                    .ok_or_else(|| VlcError::NotFound("factory movie missing".to_owned()))?;
                let c = changed
                    .ok_or_else(|| VlcError::NotFound("converted movie missing".to_owned()))?;
                (p, c)
            }
        };

        if pending_item.library_id() == changed_item.library_id() {
            return Err(VlcError::InvalidArg(
                "pending and changed items must have distinct library IDs".to_owned(),
            ));
        }

        if matches!(
            kind,
            VlcLibraryModelTestCacheKind::RecentAudioCache
                | VlcLibraryModelTestCacheKind::RecentVideoCache
        ) && (!library.clear_history(VlcMlHistoryType::Global)
            || !library.set_media_played(changed_item.library_id(), true))
        {
            return Err(VlcError::Generic(
                "failed to prepare recent history fixture".to_owned(),
            ));
        }

        let model = Arc::new(VlcLibraryModelTestQueryGate::with_observe_events(
            library, false,
        )?);
        model.core().set_throttle_interval(0.0);

        Ok(Self {
            kind,
            changed_media_id,
            pending_media_id,
            model,
            pending_item,
            changed_item,
        })
    }

    pub fn model(&self) -> &Arc<VlcLibraryModelTestQueryGate> {
        &self.model
    }

    pub fn pending_item(&self) -> &VlcLibraryItem {
        &self.pending_item
    }

    pub fn changed_item(&self) -> &VlcLibraryItem {
        &self.changed_item
    }

    pub fn cache_getter(&self) -> VlcLibraryCacheGetter {
        match self.kind {
            VlcLibraryModelTestCacheKind::AudioCache => VlcLibraryCacheGetter::AudioMedia,
            VlcLibraryModelTestCacheKind::VideoCache => VlcLibraryCacheGetter::VideoMedia,
            VlcLibraryModelTestCacheKind::ArtistCache => VlcLibraryCacheGetter::Artists,
            VlcLibraryModelTestCacheKind::AlbumCache => VlcLibraryCacheGetter::Albums,
            VlcLibraryModelTestCacheKind::GenreCache => VlcLibraryCacheGetter::Genres,
            VlcLibraryModelTestCacheKind::ShowCache => VlcLibraryCacheGetter::ListOfShows,
            VlcLibraryModelTestCacheKind::MovieCache => VlcLibraryCacheGetter::ListOfMovies,
            VlcLibraryModelTestCacheKind::RecentAudioCache => {
                VlcLibraryCacheGetter::RecentAudioMedia
            }
            VlcLibraryModelTestCacheKind::RecentVideoCache => VlcLibraryCacheGetter::RecentMedia,
            VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => {
                VlcLibraryCacheGetter::RecentlyAddedVideoMedia
            }
            VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => {
                VlcLibraryCacheGetter::RecentlyAddedAudioMedia
            }
        }
    }

    pub fn change_notifications(&self) -> Vec<&'static str> {
        match self.kind {
            VlcLibraryModelTestCacheKind::AudioCache => vec![
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_DELETED,
            ],
            VlcLibraryModelTestCacheKind::VideoCache => vec![
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_DELETED,
            ],
            VlcLibraryModelTestCacheKind::ArtistCache => vec![
                VLC_LIBRARY_MODEL_ARTIST_LIST_RESET,
                VLC_LIBRARY_MODEL_ARTIST_UPDATED,
                VLC_LIBRARY_MODEL_ARTIST_DELETED,
            ],
            VlcLibraryModelTestCacheKind::AlbumCache => vec![
                VLC_LIBRARY_MODEL_ALBUM_LIST_RESET,
                VLC_LIBRARY_MODEL_ALBUM_UPDATED,
                VLC_LIBRARY_MODEL_ALBUM_DELETED,
            ],
            VlcLibraryModelTestCacheKind::GenreCache => vec![
                VLC_LIBRARY_MODEL_GENRE_LIST_RESET,
                VLC_LIBRARY_MODEL_GENRE_UPDATED,
                VLC_LIBRARY_MODEL_GENRE_DELETED,
            ],
            VlcLibraryModelTestCacheKind::ShowCache => vec![
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VLC_LIBRARY_MODEL_SHOW_UPDATED,
                VLC_LIBRARY_MODEL_SHOW_DELETED,
            ],
            VlcLibraryModelTestCacheKind::MovieCache => {
                vec![VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET]
            }
            VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => {
                vec![VLC_LIBRARY_MODEL_RECENTLY_ADDED_VIDEO_MEDIA_LIST_RESET]
            }
            VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => {
                vec![VLC_LIBRARY_MODEL_RECENTLY_ADDED_AUDIO_MEDIA_LIST_RESET]
            }
            VlcLibraryModelTestCacheKind::RecentAudioCache => vec![
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENT_AUDIO_MEDIA_ITEM_DELETED,
            ],
            VlcLibraryModelTestCacheKind::RecentVideoCache => vec![
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_LIST_RESET,
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_UPDATED,
                VLC_LIBRARY_MODEL_RECENTS_MEDIA_ITEM_DELETED,
            ],
        }
    }

    pub fn cached_items(&self) -> Vec<VlcLibraryItem> {
        let core = self.model.core();
        match self.kind {
            VlcLibraryModelTestCacheKind::AudioCache => core
                .cached_audio_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
            VlcLibraryModelTestCacheKind::VideoCache => core
                .cached_video_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
            VlcLibraryModelTestCacheKind::ArtistCache => core
                .cached_artists()
                .into_iter()
                .map(VlcLibraryItem::Artist)
                .collect(),
            VlcLibraryModelTestCacheKind::AlbumCache => core
                .cached_albums()
                .into_iter()
                .map(VlcLibraryItem::Album)
                .collect(),
            VlcLibraryModelTestCacheKind::GenreCache => core
                .cached_genres()
                .into_iter()
                .map(VlcLibraryItem::Genre)
                .collect(),
            VlcLibraryModelTestCacheKind::ShowCache => core
                .cached_list_of_shows()
                .into_iter()
                .map(VlcLibraryItem::Show)
                .collect(),
            VlcLibraryModelTestCacheKind::MovieCache => core
                .cached_list_of_movies()
                .into_iter()
                .map(VlcLibraryItem::Movie)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentAudioCache => core
                .cached_recent_audio_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentVideoCache => core
                .cached_recent_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => core
                .cached_recently_added_video_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => core
                .cached_recently_added_audio_media()
                .into_iter()
                .map(VlcLibraryItem::Media)
                .collect(),
        }
    }

    pub fn seed_cache_with_items(&self, items: Vec<VlcLibraryItem>) {
        let core = self.model.core();
        match self.kind {
            VlcLibraryModelTestCacheKind::AudioCache => core.set_cached_audio_media(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Media(m) => Some(m),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::VideoCache => core.set_cached_video_media(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Media(m) => Some(m),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::ArtistCache => core.set_cached_artists(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Artist(a) => Some(a),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::AlbumCache => core.set_cached_albums(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Album(a) => Some(a),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::GenreCache => core.set_cached_genres(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Genre(g) => Some(g),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::ShowCache => core.set_cached_list_of_shows(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Show(s) => Some(s),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::MovieCache => core.set_cached_list_of_movies(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Movie(m) => Some(m),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::RecentAudioCache => core.set_cached_recent_audio_media(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Media(m) => Some(m),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::RecentVideoCache => core.set_cached_recent_media(
                items
                    .into_iter()
                    .filter_map(|i| match i {
                        VlcLibraryItem::Media(m) => Some(m),
                        _ => None,
                    })
                    .collect(),
            ),
            VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache => core
                .set_cached_recently_added_video_media(
                    items
                        .into_iter()
                        .filter_map(|i| match i {
                            VlcLibraryItem::Media(m) => Some(m),
                            _ => None,
                        })
                        .collect(),
                ),
            VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => core
                .set_cached_recently_added_audio_media(
                    items
                        .into_iter()
                        .filter_map(|i| match i {
                            VlcLibraryItem::Media(m) => Some(m),
                            _ => None,
                        })
                        .collect(),
                ),
        }
    }

    pub fn library_items(&self) -> Option<Vec<VlcLibraryItem>> {
        query_library_items(&self.model.core().library, self.kind, Some(&self.model))
    }

    pub fn prepare_pending_change(&self) -> bool {
        if matches!(
            self.kind,
            VlcLibraryModelTestCacheKind::RecentAudioCache
                | VlcLibraryModelTestCacheKind::RecentVideoCache
        ) {
            return self
                .model
                .core()
                .library
                .set_media_played(self.pending_item.library_id(), true);
        }
        true
    }

    pub fn refresh_cache(&self) -> VlcResult<()> {
        self.model.refresh_cache_for_getter(&self.cache_getter())
    }

    pub fn deliver_refresh_event(&self) {
        match self.kind {
            VlcLibraryModelTestCacheKind::AudioCache
            | VlcLibraryModelTestCacheKind::VideoCache
            | VlcLibraryModelTestCacheKind::MovieCache
            | VlcLibraryModelTestCacheKind::ShowCache
            | VlcLibraryModelTestCacheKind::RecentlyAddedVideoCache
            | VlcLibraryModelTestCacheKind::RecentlyAddedAudioCache => {
                let media_id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
                    self.pending_item.first_media_id().unwrap_or(0)
                } else {
                    self.pending_item.library_id()
                };
                let media = self.model.core().library.media_item(media_id);
                let event = VlcMlEvent {
                    event_type: VlcMlEventType::MediaAdded,
                    entity_id: media_id,
                    media,
                };
                self.model.handle_media_item_added_event(&event);
            }
            VlcLibraryModelTestCacheKind::ArtistCache => {
                self.model.reset_cached_list_of_artists();
            }
            VlcLibraryModelTestCacheKind::AlbumCache => {
                self.model.reset_cached_list_of_albums();
            }
            VlcLibraryModelTestCacheKind::GenreCache => {
                self.model.reset_cached_list_of_genres();
            }
            VlcLibraryModelTestCacheKind::RecentAudioCache => {
                self.model.reset_cached_list_of_recent_audio_media();
            }
            VlcLibraryModelTestCacheKind::RecentVideoCache => {
                self.model.reset_cached_list_of_recent_media();
            }
        }
    }

    pub fn update_changed_item(&self) -> bool {
        let lib = &self.model.core().library;
        if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            return lib.set_show_summary(self.changed_item.library_id(), "Overlap Updated Show")
                && lib.set_media_favorite(self.changed_media_id, true);
        }
        lib.set_favorite(&self.changed_item, true)
    }

    pub fn set_changed_item_favorite(&self, favorite: bool) -> bool {
        self.model
            .core()
            .library
            .set_favorite(&self.changed_item, favorite)
    }

    pub fn set_changed_item_present(&self, present: bool) -> bool {
        let media_ids = self.changed_item.media_item_ids();
        if media_ids.is_empty() {
            return false;
        }
        let lib = &self.model.core().library;
        for id in media_ids {
            if !lib.set_media_present(id, present) {
                return false;
            }
        }
        true
    }

    pub fn refetch_changed_item(&self) -> Option<VlcLibraryItem> {
        let library_id = self.changed_item.library_id();
        let lib = &self.model.core().library;
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => {
                lib.artist(library_id).map(VlcLibraryItem::Artist)
            }
            VlcLibraryModelTestCacheKind::AlbumCache => {
                lib.album(library_id).map(VlcLibraryItem::Album)
            }
            VlcLibraryModelTestCacheKind::GenreCache => {
                lib.genre(library_id).map(VlcLibraryItem::Genre)
            }
            VlcLibraryModelTestCacheKind::ShowCache => {
                lib.show(library_id).map(VlcLibraryItem::Show)
            }
            VlcLibraryModelTestCacheKind::MovieCache => lib
                .media_item(library_id)
                .and_then(|m| m.into_movie())
                .map(VlcLibraryItem::Movie),
            _ => lib.media_item(library_id).map(VlcLibraryItem::Media),
        }
    }

    pub fn deletion_event_type(&self) -> VlcMlEventType {
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => VlcMlEventType::ArtistDeleted,
            VlcLibraryModelTestCacheKind::AlbumCache => VlcMlEventType::AlbumDeleted,
            VlcLibraryModelTestCacheKind::GenreCache => VlcMlEventType::GenreDeleted,
            _ => VlcMlEventType::MediaDeleted,
        }
    }

    pub fn delete_changed_item(&self) -> bool {
        let id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            self.changed_media_id
        } else {
            self.changed_item.library_id()
        };
        self.model
            .core()
            .library
            .delete_entity(self.deletion_event_type(), id)
    }

    pub fn delete_pending_item(&self) -> bool {
        let id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            self.pending_media_id
        } else {
            self.pending_item.library_id()
        };
        self.model
            .core()
            .library
            .delete_entity(self.deletion_event_type(), id)
    }

    pub fn deliver_update_event(&self) {
        let id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            self.changed_media_id
        } else {
            self.changed_item.library_id()
        };
        self.deliver_update_event_for_id(id);
    }

    pub fn deliver_update_event_for_id(&self, library_id: i64) {
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => {
                let event = VlcMlEvent {
                    event_type: VlcMlEventType::ArtistUpdated,
                    entity_id: library_id,
                    media: None,
                };
                self.model.handle_artist_update_event(&event);
            }
            VlcLibraryModelTestCacheKind::AlbumCache => {
                let event = VlcMlEvent {
                    event_type: VlcMlEventType::AlbumUpdated,
                    entity_id: library_id,
                    media: None,
                };
                self.model.handle_album_update_event(&event);
            }
            VlcLibraryModelTestCacheKind::GenreCache => {
                let event = VlcMlEvent {
                    event_type: VlcMlEventType::GenreUpdated,
                    entity_id: library_id,
                    media: None,
                };
                self.model.handle_genre_update_event(&event);
            }
            _ => {
                let event = VlcMlEvent {
                    event_type: VlcMlEventType::MediaUpdated,
                    entity_id: library_id,
                    media: None,
                };
                self.model.handle_media_item_update_event(&event);
            }
        }
    }

    pub fn rename_item_with_id(&self, library_id: i64, name: &str) -> bool {
        let lib = &self.model.core().library;
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => lib.rename_artist(library_id, name),
            VlcLibraryModelTestCacheKind::AlbumCache => lib.rename_album(library_id, name),
            VlcLibraryModelTestCacheKind::GenreCache => lib.rename_genre(library_id, name),
            _ => lib.rename_media(library_id, name),
        }
    }

    pub fn deliver_deletion_event_for_id(&self, library_id: i64) {
        let event = VlcMlEvent {
            event_type: self.deletion_event_type(),
            entity_id: library_id,
            media: None,
        };
        match self.kind {
            VlcLibraryModelTestCacheKind::ArtistCache => {
                self.model.handle_artist_deletion_event(&event);
            }
            VlcLibraryModelTestCacheKind::AlbumCache => {
                self.model.handle_album_deletion_event(&event);
            }
            VlcLibraryModelTestCacheKind::GenreCache => {
                self.model.handle_genre_deletion_event(&event);
            }
            _ => {
                self.model.handle_media_item_deletion_event(&event);
            }
        }
    }

    pub fn deliver_deletion_event(&self) {
        let id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            self.changed_media_id
        } else {
            self.changed_item.library_id()
        };
        self.deliver_deletion_event_for_id(id);
    }

    pub fn deliver_pending_deletion_event(&self) {
        let id = if self.kind == VlcLibraryModelTestCacheKind::ShowCache {
            self.pending_media_id
        } else {
            self.pending_item.library_id()
        };
        self.deliver_deletion_event_for_id(id);
    }
}

/// Thread-safe latch for fast deterministic test synchronization without sleeping.
pub struct CompletionLatch {
    done: Arc<(Mutex<bool>, Condvar)>,
}

impl Default for CompletionLatch {
    fn default() -> Self {
        Self::new()
    }
}

impl CompletionLatch {
    pub fn new() -> Self {
        Self {
            done: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    pub fn signal(&self) {
        let (lock, cvar) = &*self.done;
        *lock_unpoisoned(lock) = true;
        cvar.notify_all();
    }

    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.done;
        let mut done = lock_unpoisoned(lock);
        let deadline = Instant::now() + timeout;
        while !*done {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let (g, res) = cvar
                .wait_timeout(done, deadline - now)
                .unwrap_or_else(|e| e.into_inner());
            done = g;
            if res.timed_out() && !*done {
                return false;
            }
        }
        true
    }
}

/// Counter utility for tracking gate callback sequencing in tests.
#[derive(Default)]
pub struct SequenceTracker {
    steps: AtomicUsize,
}

impl SequenceTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next_step(&self) -> usize {
        self.steps.fetch_add(1, Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_item_helper_and_cache_getter_metadata() {
        let item = vlc_library_model_test_media_item(
            VlcMlMediaType::Audio,
            42,
            "Sample Track",
        );
        assert_eq!(item.library_id, 42);
        assert_eq!(item.media_type, VlcMlMediaType::Audio);
        assert_eq!(item.title, "Sample Track");
        assert_eq!(item.meta.get("title"), Some("Sample Track"));
        assert!(item.is_present);

        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let fixture =
            VlcLibraryModelTestOverlapFixture::new(lib, VlcLibraryModelTestCacheKind::MovieCache)
                .expect("movie overlap fixture");
        assert_eq!(fixture.cache_getter(), VlcLibraryCacheGetter::ListOfMovies);
        assert_eq!(
            fixture.change_notifications(),
            vec![VLC_LIBRARY_MODEL_LIST_OF_MOVIES_RESET]
        );
        assert_eq!(fixture.deletion_event_type(), VlcMlEventType::MediaDeleted);
    }

    #[test]
    fn test_query_gate_holds_and_releases_query_write() {
        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let gate = Arc::new(VlcLibraryModelTestQueryGate::new(lib).expect("query gate"));

        let captured = Arc::new(AtomicBool::new(false));
        let processed = Arc::new(AtomicBool::new(false));
        let latch = Arc::new(CompletionLatch::new());

        let gate_for_cb = Arc::clone(&gate);
        let captured_cb = Arc::clone(&captured);
        let processed_cb = Arc::clone(&processed);
        let latch_cb = Arc::clone(&latch);

        gate.hold_next_query_result_for_getter(
            VlcLibraryCacheGetter::AudioMedia,
            move || {
                captured_cb.store(true, Ordering::SeqCst);
                gate_for_cb.release_query();
            },
            move || {
                processed_cb.store(true, Ordering::SeqCst);
                latch_cb.signal();
            },
        );

        gate.reset_cached_list_of_audio_media();
        assert!(latch.wait_timeout(Duration::from_secs(1)));
        assert!(captured.load(Ordering::SeqCst));
        assert!(processed.load(Ordering::SeqCst));
        assert_eq!(
            gate.query_count_for_getter(&VlcLibraryCacheGetter::AudioMedia),
            1
        );
        assert_eq!(gate.core().cached_audio_media().len(), 2);

        let err = gate
            .refresh_cache_for_getter(&VlcLibraryCacheGetter::Unsupported("bogus".to_owned()))
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_show_queries_targeted_refresh_and_deletion_observer() {
        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let shows = Arc::new(VlcLibraryModelTestShowQueries::new(lib).expect("show queries"));

        let captured = Arc::new(AtomicBool::new(false));
        let processed = Arc::new(AtomicBool::new(false));
        let show_latch = Arc::new(CompletionLatch::new());

        let shows_cb = Arc::clone(&shows);
        let cap_cb = Arc::clone(&captured);
        let proc_cb = Arc::clone(&processed);
        let latch_cb = Arc::clone(&show_latch);

        shows.hold_next_show_query_result_with_handler(
            move || {
                cap_cb.store(true, Ordering::SeqCst);
                shows_cb.release_show_query();
            },
            move || {
                proc_cb.store(true, Ordering::SeqCst);
                latch_cb.signal();
            },
        );

        shows.refresh_cached_show_for_library_id(DEFAULT_SHOW_ID);
        assert!(show_latch.wait_timeout(Duration::from_secs(1)));
        assert!(captured.load(Ordering::SeqCst));
        assert!(processed.load(Ordering::SeqCst));
        assert_eq!(shows.show_list_query_count(), 0);
        assert_eq!(shows.show_query_counts().get(&DEFAULT_SHOW_ID), Some(&1));

        let del_latch = Arc::new(CompletionLatch::new());
        let del_latch_cb = Arc::clone(&del_latch);
        shows.observe_deletions_for_media_ids(&[101, 102], move || {
            del_latch_cb.signal();
        });
        shows.handle_media_item_deletion_event(&VlcMlEvent {
            event_type: VlcMlEventType::MediaDeleted,
            entity_id: 101,
            media: None,
        });
        shows.handle_media_item_deletion_event(&VlcMlEvent {
            event_type: VlcMlEventType::MediaDeleted,
            entity_id: 102,
            media: None,
        });
        assert!(del_latch.wait_timeout(Duration::from_secs(1)));
    }

    #[test]
    fn test_overlap_fixture_update_rename_and_delete_lifecycle() {
        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let fixture =
            VlcLibraryModelTestOverlapFixture::new(lib, VlcLibraryModelTestCacheKind::ShowCache)
                .expect("show overlap fixture");

        let lib_items = fixture.library_items().expect("library shows");
        fixture.seed_cache_with_items(lib_items);
        assert_eq!(fixture.cached_items().len(), 2);

        assert!(fixture.update_changed_item());
        let refetched = fixture.refetch_changed_item().expect("refetched show");
        match refetched {
            VlcLibraryItem::Show(sh) => {
                assert_eq!(sh.summary.as_deref(), Some("Overlap Updated Show"));
            }
            other => panic!("expected show, got {other:?}"),
        }

        assert!(fixture.rename_item_with_id(FACTORY_VIDEO_MEDIA_ID, "Renamed Episode"));
        assert!(fixture.delete_changed_item());
        fixture.deliver_deletion_event();

        let pending_id = fixture.pending_item().library_id();
        assert!(fixture.delete_pending_item());
        fixture.deliver_pending_deletion_event();
        assert!(fixture
            .cached_items()
            .iter()
            .any(|it| it.library_id() == pending_id));
    }

    #[test]
    fn test_title_read_gate_holds_and_releases_titles() {
        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let title_gate = Arc::new(VlcLibraryModelTestTitleReadGate::new(lib));
        let latch = Arc::new(CompletionLatch::new());
        let latch_cb = Arc::clone(&latch);
        let gate_cb = Arc::clone(&title_gate);

        title_gate.hold_next_title_read_with_handler(move || {
            gate_cb.release_title_read();
            latch_cb.signal();
        });

        let titles = title_gate.cached_media_titles();
        assert!(!titles.is_empty());
        assert!(latch.wait_timeout(Duration::from_secs(1)));
    }

    #[test]
    fn test_cache_write_gate_blocks_until_released() {
        let lib = Arc::new(VlcTestMediaLibrary::with_factory_fixtures());
        let gate = Arc::new(VlcLibraryModelTestQueryGate::new(lib).expect("query gate"));

        let captured_saw_unexecuted = Arc::new(AtomicBool::new(false));
        let latch = Arc::new(CompletionLatch::new());

        let gate_cap = Arc::clone(&gate);
        let saw_cb = Arc::clone(&captured_saw_unexecuted);
        let latch_cb = Arc::clone(&latch);

        gate.hold_next_cache_write_for_getter(
            VlcLibraryCacheGetter::VideoMedia,
            move || {
                saw_cb.store(!gate_cap.did_execute_held_cache_write(), Ordering::SeqCst);
                gate_cap.release_cache_write();
            },
            move || {
                latch_cb.signal();
            },
        );

        gate.reset_cached_list_of_video_media();
        assert!(latch.wait_timeout(Duration::from_secs(1)));
        assert!(captured_saw_unexecuted.load(Ordering::SeqCst));
        assert!(gate.did_execute_held_cache_write());
        assert_eq!(gate.core().cached_video_media().len(), 2);
    }
}
