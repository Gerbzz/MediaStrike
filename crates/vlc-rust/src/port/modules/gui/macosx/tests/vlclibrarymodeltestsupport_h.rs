//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryModelTestSupport.h`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2026 VLC authors and VideoLAN.
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later / LGPL-2.1-or-later upstream VLC module test support).
//!
//! Controlled library model queries, cache/query synchronization gates, and
//! deterministic overlap test fixtures for `VLCLibraryModel`.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::{VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcResult, VlcTick};

/// Media type classification mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Media library query pagination and sorting parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcMlQueryParams {
    pub desc: bool,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: u32,
}

/// Event kind delivered by the media library backend (`vlc_ml_event_type_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// Media library change event (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlEvent {
    pub event_type: VlcMlEventType,
    pub entity_id: i64,
    pub media_type: VlcMlMediaType,
}

impl VlcMlEvent {
    pub const fn new(event_type: VlcMlEventType, entity_id: i64) -> Self {
        Self {
            event_type,
            entity_id,
            media_type: VlcMlMediaType::Unknown,
        }
    }

    pub const fn with_media_type(mut self, media_type: VlcMlMediaType) -> Self {
        self.media_type = media_type;
        self
    }
}

/// Common protocol implemented by media library model entities (`VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    fn library_id(&self) -> i64;
    fn title(&self) -> &str;
    fn set_title(&mut self, title: String);
    fn is_favorite(&self) -> bool;
    fn set_favorite(&mut self, favorite: bool);
    fn is_present(&self) -> bool;
    fn set_present(&mut self, present: bool);
}

/// Media item model (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub favorite: bool,
    pub present: bool,
    pub thumbnail_generated: bool,
    pub last_played_at: VlcTick,
    pub added_at: VlcTick,
}

impl VlcMediaLibraryMediaItem {
    pub fn new(media_type: VlcMlMediaType, library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            media_type,
            title: title.into(),
            favorite: false,
            present: true,
            thumbnail_generated: false,
            last_played_at: VLC_TICK_INVALID,
            added_at: VLC_TICK_0,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Artist model (`VLCMediaLibraryArtist`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub favorite: bool,
    pub present: bool,
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.name
    }

    fn set_title(&mut self, title: String) {
        self.name = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Album model (`VLCMediaLibraryAlbum`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub favorite: bool,
    pub present: bool,
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Genre model (`VLCMediaLibraryGenre`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub favorite: bool,
    pub present: bool,
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.name
    }

    fn set_title(&mut self, title: String) {
        self.name = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Show model (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub episode_count: u32,
    pub favorite: bool,
    pub present: bool,
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.name
    }

    fn set_title(&mut self, title: String) {
        self.name = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Movie model (`VLCMediaLibraryMovie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub title: String,
    pub favorite: bool,
    pub present: bool,
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMovie {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Monitored entry point model (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub is_present: bool,
    pub is_banned: bool,
}

/// Folder observer handle (`VLCMediaLibraryFolderObserver`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryFolderObserver {
    pub folder_mrl: String,
    pub active: bool,
}

/// Constructs a test media item (`VLCLibraryModelTestMediaItem`).
pub fn vlc_library_model_test_media_item(
    media_type: VlcMlMediaType,
    library_id: i64,
    title: impl Into<String>,
) -> VlcMediaLibraryMediaItem {
    VlcMediaLibraryMediaItem::new(media_type, library_id, title)
}

/// Identifies a cached property getter on `VlcLibraryModel` (mirrors Objective-C `SEL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CacheGetter {
    CachedAudioMedia,
    CachedVideoMedia,
    CachedArtists,
    CachedAlbums,
    CachedGenres,
    CachedListOfShows,
    CachedListOfMovies,
    CachedRecentMedia,
    CachedRecentAudioMedia,
    CachedRecentlyAddedVideoMedia,
    CachedRecentlyAddedAudioMedia,
    CachedHistoryMedia,
    CachedListOfMonitoredFolders,
    CachedMediaTitles,
}

/// Logical dispatch queue identifier for cache read/write operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CacheQueue {
    #[default]
    Main,
    Audio,
    Video,
    Metadata,
    Titles,
}

/// Opaque token identifying an in-flight asynchronous cache update (`NSObject *token`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheUpdateToken {
    pub getter: CacheGetter,
    pub generation: usize,
    pub token_id: u64,
}

/// Core library model interface exposed to test suites (`VLCLibraryModel` test category).
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryModel {
    pub observe_events: bool,
    pub terminated: bool,
    pub query_params: VlcMlQueryParams,
    pub cached_audio_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_video_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_artists: Vec<VlcMediaLibraryArtist>,
    pub cached_albums: Vec<VlcMediaLibraryAlbum>,
    pub cached_genres: Vec<VlcMediaLibraryGenre>,
    pub cached_list_of_shows: Vec<VlcMediaLibraryShow>,
    pub cached_list_of_movies: Vec<VlcMediaLibraryMovie>,
    pub cached_recent_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_recent_audio_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_recently_added_video_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_recently_added_audio_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_history_media: Vec<VlcMediaLibraryMediaItem>,
    pub cached_list_of_monitored_folders: Vec<VlcMediaLibraryEntryPoint>,
    pub cached_media_titles: Vec<String>,
    pub folder_observers: Vec<VlcMediaLibraryFolderObserver>,
    generations: HashMap<CacheGetter, usize>,
    active_tokens: HashMap<CacheGetter, CacheUpdateToken>,
    next_token_id: u64,
    pub notifications: Vec<String>,
}

impl VlcLibraryModel {
    /// Initializes a model without attaching a backing media library (`initWithoutMediaLibrary`).
    pub fn init_without_media_library() -> Self {
        Self {
            observe_events: false,
            terminated: false,
            next_token_id: 1,
            ..Self::default()
        }
    }

    /// Initializes a model configured to observe media library events.
    pub fn with_observe_events(observe_events: bool) -> Self {
        Self {
            observe_events,
            terminated: !observe_events,
            next_token_id: 1,
            ..Self::default()
        }
    }

    pub fn query_params(&self) -> VlcMlQueryParams {
        self.query_params
    }

    /// Simulates application termination by detaching event observation and clearing tokens.
    pub fn application_will_terminate(&mut self) {
        self.observe_events = false;
        self.terminated = true;
        self.active_tokens.clear();
    }

    /// Drops all cached lists and advances every cache generation (`dropCaches`).
    pub fn drop_caches(&mut self) {
        self.reset_cached_list_of_audio_media();
        self.reset_cached_list_of_video_media();
        self.reset_cached_list_of_artists();
        self.reset_cached_list_of_albums();
        self.reset_cached_list_of_genres();
        self.reset_cached_list_of_shows();
        self.reset_cached_list_of_movies();
        self.reset_cached_list_of_recent_media();
        self.reset_cached_list_of_recent_audio_media();
        self.reset_cached_list_of_recently_added_video_media();
        self.reset_cached_list_of_recently_added_audio_media();
        self.reset_cached_list_of_history_media();
        self.reset_cached_list_of_monitored_folders();
        self.cached_media_titles.clear();
        self.bump_generation(CacheGetter::CachedMediaTitles);
    }

    fn bump_generation(&mut self, getter: CacheGetter) {
        let entry = self.generations.entry(getter).or_insert(0);
        *entry = entry.wrapping_add(1);
        self.active_tokens.remove(&getter);
    }

    pub fn reset_cached_list_of_audio_media(&mut self) {
        self.cached_audio_media.clear();
        self.bump_generation(CacheGetter::CachedAudioMedia);
    }

    pub fn reset_cached_list_of_video_media(&mut self) {
        self.cached_video_media.clear();
        self.bump_generation(CacheGetter::CachedVideoMedia);
    }

    pub fn reset_cached_list_of_artists(&mut self) {
        self.cached_artists.clear();
        self.bump_generation(CacheGetter::CachedArtists);
    }

    pub fn reset_cached_list_of_albums(&mut self) {
        self.cached_albums.clear();
        self.bump_generation(CacheGetter::CachedAlbums);
    }

    pub fn reset_cached_list_of_genres(&mut self) {
        self.cached_genres.clear();
        self.bump_generation(CacheGetter::CachedGenres);
    }

    pub fn reset_cached_list_of_shows(&mut self) {
        self.cached_list_of_shows.clear();
        self.bump_generation(CacheGetter::CachedListOfShows);
    }

    pub fn reset_cached_list_of_movies(&mut self) {
        self.cached_list_of_movies.clear();
        self.bump_generation(CacheGetter::CachedListOfMovies);
    }

    pub fn reset_cached_list_of_recent_media(&mut self) {
        self.cached_recent_media.clear();
        self.bump_generation(CacheGetter::CachedRecentMedia);
    }

    pub fn reset_cached_list_of_recent_audio_media(&mut self) {
        self.cached_recent_audio_media.clear();
        self.bump_generation(CacheGetter::CachedRecentAudioMedia);
    }

    pub fn reset_cached_list_of_recently_added_video_media(&mut self) {
        self.cached_recently_added_video_media.clear();
        self.bump_generation(CacheGetter::CachedRecentlyAddedVideoMedia);
    }

    pub fn reset_cached_list_of_recently_added_audio_media(&mut self) {
        self.cached_recently_added_audio_media.clear();
        self.bump_generation(CacheGetter::CachedRecentlyAddedAudioMedia);
    }

    pub fn reset_cached_list_of_history_media(&mut self) {
        self.cached_history_media.clear();
        self.bump_generation(CacheGetter::CachedHistoryMedia);
    }

    pub fn reset_cached_list_of_monitored_folders(&mut self) {
        self.cached_list_of_monitored_folders.clear();
        self.bump_generation(CacheGetter::CachedListOfMonitoredFolders);
    }

    /// Marks the matching cached media item as having a generated thumbnail.
    pub fn media_item_thumbnail_generated(&mut self, item: &VlcMediaLibraryMediaItem) {
        for list in [
            &mut self.cached_audio_media,
            &mut self.cached_video_media,
            &mut self.cached_recent_media,
            &mut self.cached_recent_audio_media,
            &mut self.cached_recently_added_video_media,
            &mut self.cached_recently_added_audio_media,
            &mut self.cached_history_media,
        ] {
            for cached in list.iter_mut() {
                if cached.library_id == item.library_id {
                    cached.thumbnail_generated = true;
                }
            }
        }
    }

    pub fn handle_media_item_added_event(&mut self, event: &VlcMlEvent) {
        match event.media_type {
            VlcMlMediaType::Audio => {
                self.reset_cached_list_of_audio_media();
                self.reset_cached_list_of_recently_added_audio_media();
            }
            VlcMlMediaType::Video => {
                self.reset_cached_list_of_video_media();
                self.reset_cached_list_of_recently_added_video_media();
                self.reset_cached_list_of_movies();
                self.reset_cached_list_of_shows();
            }
            _ => {
                self.reset_cached_list_of_audio_media();
                self.reset_cached_list_of_video_media();
            }
        }
        self.notifications.push(format!("MediaAdded:{}", event.entity_id));
    }

    pub fn handle_media_item_update_event(&mut self, event: &VlcMlEvent) {
        match event.media_type {
            VlcMlMediaType::Audio => {
                self.reset_cached_list_of_audio_media();
                self.reset_cached_list_of_recent_audio_media();
                self.reset_cached_list_of_recently_added_audio_media();
            }
            VlcMlMediaType::Video => {
                self.reset_cached_list_of_video_media();
                self.reset_cached_list_of_recent_media();
                self.reset_cached_list_of_recently_added_video_media();
                self.reset_cached_list_of_movies();
            }
            _ => {
                self.reset_cached_list_of_audio_media();
                self.reset_cached_list_of_video_media();
            }
        }
        self.notifications.push(format!("MediaUpdated:{}", event.entity_id));
    }

    pub fn handle_media_item_deletion_event(&mut self, event: &VlcMlEvent) {
        let id = event.entity_id;
        for list in [
            &mut self.cached_audio_media,
            &mut self.cached_video_media,
            &mut self.cached_recent_media,
            &mut self.cached_recent_audio_media,
            &mut self.cached_recently_added_video_media,
            &mut self.cached_recently_added_audio_media,
            &mut self.cached_history_media,
        ] {
            list.retain(|item| item.library_id != id);
        }
        self.notifications.push(format!("MediaDeleted:{id}"));
    }

    pub fn handle_artist_update_event(&mut self, event: &VlcMlEvent) {
        self.reset_cached_list_of_artists();
        self.notifications.push(format!("ArtistUpdated:{}", event.entity_id));
    }

    pub fn handle_artist_deletion_event(&mut self, event: &VlcMlEvent) {
        self.cached_artists.retain(|a| a.library_id != event.entity_id);
        self.notifications.push(format!("ArtistDeleted:{}", event.entity_id));
    }

    pub fn handle_album_update_event(&mut self, event: &VlcMlEvent) {
        self.reset_cached_list_of_albums();
        self.notifications.push(format!("AlbumUpdated:{}", event.entity_id));
    }

    pub fn handle_album_deletion_event(&mut self, event: &VlcMlEvent) {
        self.cached_albums.retain(|a| a.library_id != event.entity_id);
        self.notifications.push(format!("AlbumDeleted:{}", event.entity_id));
    }

    pub fn handle_genre_update_event(&mut self, event: &VlcMlEvent) {
        self.reset_cached_list_of_genres();
        self.notifications.push(format!("GenreUpdated:{}", event.entity_id));
    }

    pub fn handle_genre_deletion_event(&mut self, event: &VlcMlEvent) {
        self.cached_genres.retain(|g| g.library_id != event.entity_id);
        self.notifications.push(format!("GenreDeleted:{}", event.entity_id));
    }

    /// Targeted refresh for a single show entry (`refreshCachedShowForLibraryID:`).
    pub fn refresh_cached_show_for_library_id(&mut self, library_id: i64) {
        let token = self.begin_cache_update_for_getter(CacheGetter::CachedListOfShows);
        let generation = token.generation;
        if let Some(existing) = self
            .cached_list_of_shows
            .iter()
            .find(|s| s.library_id == library_id)
            .cloned()
        {
            self.update_cached_show(existing, library_id, generation, token);
        } else {
            self.cancel_cache_update_for_token(token, CacheGetter::CachedListOfShows);
        }
    }

    /// Applies a targeted show update if the generation and token are still active (`updateCachedShow:...`).
    pub fn update_cached_show(
        &mut self,
        show: VlcMediaLibraryShow,
        library_id: i64,
        generation: usize,
        token: CacheUpdateToken,
    ) -> bool {
        if !self.is_token_valid(CacheGetter::CachedListOfShows, generation, token) {
            return false;
        }
        if let Some(slot) = self
            .cached_list_of_shows
            .iter_mut()
            .find(|s| s.library_id == library_id)
        {
            *slot = show;
        } else {
            self.cached_list_of_shows.push(show);
        }
        self.active_tokens.remove(&CacheGetter::CachedListOfShows);
        true
    }

    /// Reads cache state on the specified logical queue (`readCacheOnQueue:withBlock:`).
    pub fn read_cache_on_queue<T, F>(&self, _queue: CacheQueue, block: F) -> T
    where
        F: FnOnce(&Self) -> T,
    {
        block(self)
    }

    /// Begins an asynchronous cache update, issuing a fresh generation and token (`beginCacheUpdateForGetter:generation:`).
    pub fn begin_cache_update_for_getter(&mut self, getter: CacheGetter) -> CacheUpdateToken {
        let generation = self.generations.entry(getter).or_insert(0);
        *generation = generation.wrapping_add(1);
        let gen_val = *generation;
        let id = self.next_token_id;
        self.next_token_id = self.next_token_id.saturating_add(1);
        let token = CacheUpdateToken {
            getter,
            generation: gen_val,
            token_id: id,
        };
        self.active_tokens.insert(getter, token);
        token
    }

    /// Cancels an in-flight cache update if its token is still the active one (`cancelCacheUpdateForToken:getter:`).
    pub fn cancel_cache_update_for_token(&mut self, token: CacheUpdateToken, getter: CacheGetter) {
        if self.active_tokens.get(&getter) == Some(&token) {
            self.active_tokens.remove(&getter);
        }
    }

    /// Performs a cache write only if `generation` and `token` have not been superseded (`performCacheWriteForGeneration:...`).
    pub fn perform_cache_write_for_generation<F>(
        &mut self,
        generation: usize,
        token: CacheUpdateToken,
        getter: CacheGetter,
        _queue: CacheQueue,
        block: F,
    ) -> bool
    where
        F: FnOnce(&mut Self),
    {
        if !self.is_token_valid(getter, generation, token) {
            return false;
        }
        block(self);
        self.active_tokens.remove(&getter);
        true
    }

    pub fn current_generation(&self, getter: CacheGetter) -> usize {
        self.generations.get(&getter).copied().unwrap_or(0)
    }

    pub fn is_token_valid(
        &self,
        getter: CacheGetter,
        generation: usize,
        token: CacheUpdateToken,
    ) -> bool {
        self.current_generation(getter) == generation
            && self.active_tokens.get(&getter) == Some(&token)
    }
}

/// Callback type for test synchronization gates (`dispatch_block_t`).
pub type GateCallback = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct ReadGateState {
    armed: bool,
    released: bool,
    captured: Option<GateCallback>,
    deferred_writes: Vec<Box<dyn FnOnce(&mut VlcLibraryModel) + Send>>,
}

/// Installs a blocking barrier after a read, so the test can enqueue a pending write.
/// Subsequent reads and writes on that queue wait until the gate is released (`VLCLibraryModelTestCacheReadGate`).
pub struct VlcLibraryModelTestCacheReadGate {
    pub model: VlcLibraryModel,
    gate: Mutex<ReadGateState>,
}

impl Default for VlcLibraryModelTestCacheReadGate {
    fn default() -> Self {
        Self::new(VlcLibraryModel::init_without_media_library())
    }
}

impl VlcLibraryModelTestCacheReadGate {
    pub fn new(model: VlcLibraryModel) -> Self {
        Self {
            model,
            gate: Mutex::new(ReadGateState::default()),
        }
    }

    /// Arms the barrier to hold writes following the next cache read (`holdWritesFollowingNextCacheReadWithHandler:`).
    pub fn hold_writes_following_next_cache_read_with_handler<F>(&self, handler: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let mut guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        guard.armed = true;
        guard.released = false;
        guard.captured = Some(Box::new(handler));
    }

    /// Releases held cache writes and executes any deferred write closures (`releaseCacheReads`).
    pub fn release_cache_reads(&mut self) {
        let deferred = {
            let mut guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            guard.armed = false;
            guard.released = true;
            guard.captured = None;
            std::mem::take(&mut guard.deferred_writes)
        };
        for write in deferred {
            write(&mut self.model);
        }
    }

    /// Returns whether the read barrier is currently holding subsequent writes.
    pub fn is_holding_writes(&self) -> bool {
        let guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        guard.armed && !guard.released
    }

    /// Reads from the cache and triggers any armed barrier handler.
    pub fn read_cache_on_queue<T, F>(&self, queue: CacheQueue, block: F) -> T
    where
        F: FnOnce(&VlcLibraryModel) -> T,
    {
        let result = self.model.read_cache_on_queue(queue, block);
        let captured = {
            let mut guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            guard.captured.take()
        };
        if let Some(cb) = captured {
            cb();
        }
        result
    }

    /// Submits a write on the gated queue; if the read barrier is active, defers it until `release_cache_reads`.
    pub fn enqueue_write<F>(&mut self, write: F)
    where
        F: FnOnce(&mut VlcLibraryModel) + Send + 'static,
    {
        let should_defer = {
            let guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            guard.armed && !guard.released
        };
        if should_defer {
            let mut guard = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            guard.deferred_writes.push(Box::new(write));
        } else {
            write(&mut self.model);
        }
    }
}

struct GateHook {
    getter: CacheGetter,
    held: bool,
    captured: Option<GateCallback>,
    completion: Option<GateCallback>,
}

#[derive(Default)]
struct QueryGateState {
    update_hook: Option<GateHook>,
    query_hook: Option<GateHook>,
    write_hook: Option<GateHook>,
    did_execute_held_cache_write: bool,
    query_counts: HashMap<CacheGetter, usize>,
    pending_tokens: Vec<CacheUpdateToken>,
    deferred_write_actions: Vec<Box<dyn FnOnce(&mut VlcLibraryModel) + Send>>,
}

/// Holds the requested cache's next result before the real model queues its write (`VLCLibraryModelTestQueryGate`).
pub struct VlcLibraryModelTestQueryGate {
    pub read_gate: VlcLibraryModelTestCacheReadGate,
    state: Mutex<QueryGateState>,
}

impl Default for VlcLibraryModelTestQueryGate {
    fn default() -> Self {
        Self::with_observe_events(true)
    }
}

impl VlcLibraryModelTestQueryGate {
    /// Initializes the query gate (`initWithLibrary:observeEvents:`).
    pub fn with_observe_events(observe_events: bool) -> Self {
        Self {
            read_gate: VlcLibraryModelTestCacheReadGate::new(
                VlcLibraryModel::with_observe_events(observe_events),
            ),
            state: Mutex::new(QueryGateState::default()),
        }
    }

    pub fn model(&self) -> &VlcLibraryModel {
        &self.read_gate.model
    }

    pub fn model_mut(&mut self) -> &mut VlcLibraryModel {
        &mut self.read_gate.model
    }

    /// Pauses the next refresh before its token is registered (`holdNextCacheUpdateForGetter:handler:completionHandler:`).
    pub fn hold_next_cache_update_for_getter<H, C>(
        &self,
        getter: CacheGetter,
        handler: H,
        completion_handler: Option<C>,
    ) where
        H: FnOnce() + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.update_hook = Some(GateHook {
            getter,
            held: true,
            captured: Some(Box::new(handler)),
            completion: completion_handler.map(|c| Box::new(c) as GateCallback),
        });
    }

    /// Releases a held cache update (`releaseCacheUpdate`).
    pub fn release_cache_update(&self) {
        let completion = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(hook) = guard.update_hook.as_mut() {
                hook.held = false;
                hook.completion.take()
            } else {
                None
            }
        };
        if let Some(cb) = completion {
            cb();
        }
    }

    /// Holds the next query result before cache write submission (`holdNextQueryResultForGetter:handler:completionHandler:`).
    pub fn hold_next_query_result_for_getter<H, C>(
        &self,
        getter: CacheGetter,
        handler: H,
        completion_handler: Option<C>,
    ) where
        H: FnOnce() + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.query_hook = Some(GateHook {
            getter,
            held: true,
            captured: Some(Box::new(handler)),
            completion: completion_handler.map(|c| Box::new(c) as GateCallback),
        });
    }

    /// Releases a held query result (`releaseQuery`).
    pub fn release_query(&self) {
        let completion = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(hook) = guard.query_hook.as_mut() {
                hook.held = false;
                hook.completion.take()
            } else {
                None
            }
        };
        if let Some(cb) = completion {
            cb();
        }
    }

    /// Holds the next cache refresh for the given getter (`holdNextCacheRefreshForGetter:handler:completionHandler:`).
    pub fn hold_next_cache_refresh_for_getter<H, C>(
        &self,
        getter: CacheGetter,
        handler: H,
        completion_handler: Option<C>,
    ) where
        H: FnOnce() + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        self.hold_next_query_result_for_getter(getter, handler, completion_handler);
    }

    /// Holds the owning queue so a submitted query write cannot execute yet (`holdNextCacheWriteForGetter:handler:completionHandler:`).
    pub fn hold_next_cache_write_for_getter<H, C>(
        &self,
        getter: CacheGetter,
        handler: H,
        completion_handler: Option<C>,
    ) where
        H: FnOnce() + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.did_execute_held_cache_write = false;
        guard.write_hook = Some(GateHook {
            getter,
            held: true,
            captured: Some(Box::new(handler)),
            completion: completion_handler.map(|c| Box::new(c) as GateCallback),
        });
    }

    /// Releases the held cache write and executes deferred writes (`releaseCacheWrite`).
    pub fn release_cache_write(&mut self) {
        let (deferred, completion) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let comp = if let Some(hook) = guard.write_hook.as_mut() {
                hook.held = false;
                hook.completion.take()
            } else {
                None
            };
            let actions = std::mem::take(&mut guard.deferred_write_actions);
            if !actions.is_empty() {
                guard.did_execute_held_cache_write = true;
            }
            (actions, comp)
        };
        for action in deferred {
            action(&mut self.read_gate.model);
        }
        if let Some(cb) = completion {
            cb();
        }
    }

    /// Indicates whether the held cache write has executed (`didExecuteHeldCacheWrite`).
    pub fn did_execute_held_cache_write(&self) -> bool {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.did_execute_held_cache_write
    }

    /// Returns the number of queries recorded for `getter` (`queryCountForGetter:`).
    pub fn query_count_for_getter(&self, getter: CacheGetter) -> usize {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.query_counts.get(&getter).copied().unwrap_or(0)
    }

    /// Triggers a refresh for `getter` and updates query counts / hooks (`refreshCacheForGetter:`).
    pub fn refresh_cache_for_getter(&mut self, getter: CacheGetter) {
        let captured_update = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            let count = guard.query_counts.entry(getter).or_insert(0);
            *count += 1;
            if let Some(hook) = guard.update_hook.as_mut() {
                if hook.getter == getter {
                    hook.captured.take()
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(cb) = captured_update {
            cb();
        }

        let token = self.read_gate.model.begin_cache_update_for_getter(getter);
        let captured_query = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.pending_tokens.push(token);
            if let Some(hook) = guard.query_hook.as_mut() {
                if hook.getter == getter {
                    hook.captured.take()
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(cb) = captured_query {
            cb();
        }
    }

    /// Submits a cache write for `getter`, deferring execution if the write gate is held.
    pub fn submit_cache_write<F>(&mut self, getter: CacheGetter, write: F)
    where
        F: FnOnce(&mut VlcLibraryModel) + Send + 'static,
    {
        let (should_defer, captured_write) = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match guard.write_hook.as_mut() {
                Some(hook) if hook.getter == getter && hook.held => {
                    (true, hook.captured.take())
                }
                _ => (false, None),
            }
        };
        if let Some(cb) = captured_write {
            cb();
        }
        if should_defer {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.deferred_write_actions.push(Box::new(write));
        } else {
            self.read_gate.enqueue_write(write);
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.did_execute_held_cache_write = true;
        }
    }

    /// Flushes any pending queries and invokes `completion` (`finishPendingQueriesWithCompletion:`).
    pub fn finish_pending_queries_with_completion<C>(&mut self, completion: C)
    where
        C: FnOnce() + Send + 'static,
    {
        self.release_cache_update();
        self.release_query();
        self.release_cache_write();
        self.read_gate.release_cache_reads();
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.pending_tokens.clear();
        }
        completion();
    }
}

#[derive(Default)]
struct ShowQueriesState {
    show_list_query_count: usize,
    show_query_counts: HashMap<i64, usize>,
    expected_deletion_ids: Option<HashSet<i64>>,
    deletions_submitted: Option<GateCallback>,
    show_query_held: bool,
    show_query_captured: Option<GateCallback>,
    show_query_processed: Option<GateCallback>,
    pending_show_updates: Vec<(VlcMediaLibraryShow, i64, usize, CacheUpdateToken)>,
}

/// Counts full/targeted show queries and observes removal submissions (`VLCLibraryModelTestShowQueries`).
pub struct VlcLibraryModelTestShowQueries {
    pub query_gate: VlcLibraryModelTestQueryGate,
    show_state: Mutex<ShowQueriesState>,
}

impl Default for VlcLibraryModelTestShowQueries {
    fn default() -> Self {
        Self::new(true)
    }
}

impl VlcLibraryModelTestShowQueries {
    pub fn new(observe_events: bool) -> Self {
        Self {
            query_gate: VlcLibraryModelTestQueryGate::with_observe_events(observe_events),
            show_state: Mutex::new(ShowQueriesState::default()),
        }
    }

    pub fn show_list_query_count(&self) -> usize {
        let guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
        guard.show_list_query_count
    }

    pub fn show_query_counts(&self) -> HashMap<i64, usize> {
        let guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
        guard.show_query_counts.clone()
    }

    /// Resets the cached show list and increments `show_list_query_count` (`resetCachedListOfShows`).
    pub fn reset_cached_list_of_shows(&mut self) {
        {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            guard.show_list_query_count += 1;
        }
        self.query_gate.model_mut().reset_cached_list_of_shows();
    }

    /// Performs a targeted refresh for `library_id` and records per-show query counts (`refreshCachedShowForLibraryID:`).
    pub fn refresh_cached_show_for_library_id(&mut self, library_id: i64) {
        {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            *guard.show_query_counts.entry(library_id).or_insert(0) += 1;
        }
        self.query_gate
            .model_mut()
            .refresh_cached_show_for_library_id(library_id);
    }

    /// Registers media IDs whose deletion events will trigger `handler` (`observeDeletionsForMediaIDs:handler:`).
    pub fn observe_deletions_for_media_ids<F>(&self, media_ids: &[i64], handler: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
        guard.expected_deletion_ids = Some(media_ids.iter().copied().collect());
        guard.deletions_submitted = Some(Box::new(handler));
    }

    /// Handles a media deletion event and notifies the observer once all expected IDs have been deleted.
    pub fn handle_media_item_deletion_event(&mut self, event: &VlcMlEvent) {
        self.query_gate
            .model_mut()
            .handle_media_item_deletion_event(event);
        let callback = {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ids) = guard.expected_deletion_ids.as_mut() {
                ids.remove(&event.entity_id);
                if ids.is_empty() {
                    guard.expected_deletion_ids = None;
                    guard.deletions_submitted.take()
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(cb) = callback {
            cb();
        }
    }

    /// Holds the next targeted show query result (`holdNextShowQueryResultWithHandler:completionHandler:`).
    pub fn hold_next_show_query_result_with_handler<H, C>(
        &self,
        handler: H,
        completion_handler: Option<C>,
    ) where
        H: FnOnce() + Send + 'static,
        C: FnOnce() + Send + 'static,
    {
        let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
        guard.show_query_held = true;
        guard.show_query_captured = Some(Box::new(handler));
        guard.show_query_processed = completion_handler.map(|c| Box::new(c) as GateCallback);
    }

    /// Releases a held targeted show query (`releaseShowQuery`).
    pub fn release_show_query(&mut self) {
        let (pending, processed) = {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            guard.show_query_held = false;
            (
                std::mem::take(&mut guard.pending_show_updates),
                guard.show_query_processed.take(),
            )
        };
        for (show, library_id, generation, token) in pending {
            self.query_gate
                .model_mut()
                .update_cached_show(show, library_id, generation, token);
        }
        if let Some(cb) = processed {
            cb();
        }
    }

    /// Submits a targeted show update, holding it if the show query gate is active.
    pub fn update_cached_show(
        &mut self,
        show: VlcMediaLibraryShow,
        library_id: i64,
        generation: usize,
        token: CacheUpdateToken,
    ) {
        let (held, captured) = {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            (guard.show_query_held, guard.show_query_captured.take())
        };
        if let Some(cb) = captured {
            cb();
        }
        if held {
            let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .pending_show_updates
                .push((show, library_id, generation, token));
        } else {
            self.query_gate
                .model_mut()
                .update_cached_show(show, library_id, generation, token);
            let processed = {
                let mut guard = self.show_state.lock().unwrap_or_else(|e| e.into_inner());
                guard.show_query_processed.take()
            };
            if let Some(cb) = processed {
                cb();
            }
        }
    }
}

/// Holds the title queue after a read, delaying title writes but not media writes (`VLCLibraryModelTestTitleReadGate`).
pub struct VlcLibraryModelTestTitleReadGate {
    pub read_gate: VlcLibraryModelTestCacheReadGate,
    title_read_captured: Mutex<Option<GateCallback>>,
}

impl Default for VlcLibraryModelTestTitleReadGate {
    fn default() -> Self {
        Self::new(VlcLibraryModel::init_without_media_library())
    }
}

impl VlcLibraryModelTestTitleReadGate {
    pub fn new(model: VlcLibraryModel) -> Self {
        Self {
            read_gate: VlcLibraryModelTestCacheReadGate::new(model),
            title_read_captured: Mutex::new(None),
        }
    }

    /// Arms the title read gate (`holdNextTitleReadWithHandler:`).
    pub fn hold_next_title_read_with_handler<F>(&self, handler: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let mut guard = self
            .title_read_captured
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some(Box::new(handler));
    }

    /// Releases the title read gate (`releaseTitleRead`).
    pub fn release_title_read(&mut self) {
        {
            let mut guard = self
                .title_read_captured
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *guard = None;
        }
        self.read_gate.release_cache_reads();
    }

    /// Reads cached media titles and arms the underlying read barrier if a handler was registered.
    pub fn cached_media_titles(&self) -> Vec<String> {
        let handler = {
            let mut guard = self
                .title_read_captured
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            guard.take()
        };
        if let Some(cb) = handler {
            self.read_gate
                .hold_writes_following_next_cache_read_with_handler(cb);
        }
        self.read_gate
            .read_cache_on_queue(CacheQueue::Titles, |m| m.cached_media_titles.clone())
    }
}

/// Cache category under test (`VLCLibraryModelTestCacheKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcLibraryModelTestCacheKind {
    Audio,
    Video,
    Artist,
    Album,
    Genre,
    Show,
    Movie,
    RecentAudio,
    RecentVideo,
    RecentlyAddedVideo,
    RecentlyAddedAudio,
}

impl VlcLibraryModelTestCacheKind {
    /// Maps each cache kind to its `CacheGetter`.
    pub const fn getter(self) -> CacheGetter {
        match self {
            Self::Audio => CacheGetter::CachedAudioMedia,
            Self::Video => CacheGetter::CachedVideoMedia,
            Self::Artist => CacheGetter::CachedArtists,
            Self::Album => CacheGetter::CachedAlbums,
            Self::Genre => CacheGetter::CachedGenres,
            Self::Show => CacheGetter::CachedListOfShows,
            Self::Movie => CacheGetter::CachedListOfMovies,
            Self::RecentAudio => CacheGetter::CachedRecentAudioMedia,
            Self::RecentVideo => CacheGetter::CachedRecentMedia,
            Self::RecentlyAddedVideo => CacheGetter::CachedRecentlyAddedVideoMedia,
            Self::RecentlyAddedAudio => CacheGetter::CachedRecentlyAddedAudioMedia,
        }
    }

    /// Returns notification names emitted when this cache updates.
    pub fn change_notifications(self) -> Vec<&'static str> {
        match self {
            Self::Audio => vec!["VLCLibraryModelAudioMediaListReset"],
            Self::Video => vec!["VLCLibraryModelVideoMediaListReset"],
            Self::Artist => vec!["VLCLibraryModelArtistListReset"],
            Self::Album => vec!["VLCLibraryModelAlbumListReset"],
            Self::Genre => vec!["VLCLibraryModelGenreListReset"],
            Self::Show => vec!["VLCLibraryModelShowListReset"],
            Self::Movie => vec!["VLCLibraryModelMovieListReset"],
            Self::RecentAudio => vec!["VLCLibraryModelRecentAudioMediaListReset"],
            Self::RecentVideo => vec!["VLCLibraryModelRecentMediaListReset"],
            Self::RecentlyAddedVideo => vec!["VLCLibraryModelRecentlyAddedVideoMediaListReset"],
            Self::RecentlyAddedAudio => vec!["VLCLibraryModelRecentlyAddedAudioMediaListReset"],
        }
    }
}

/// Unified persisted/cached item record used by `VlcLibraryModelTestOverlapFixture`
/// (`id<VLCMediaLibraryItemProtocol>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryFixtureItem {
    pub library_id: i64,
    pub title: String,
    pub favorite: bool,
    pub present: bool,
}

impl VlcLibraryFixtureItem {
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            favorite: false,
            present: true,
        }
    }
}

impl VlcMediaLibraryItemProtocol for VlcLibraryFixtureItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: String) {
        self.title = title;
    }

    fn is_favorite(&self) -> bool {
        self.favorite
    }

    fn set_favorite(&mut self, favorite: bool) {
        self.favorite = favorite;
    }

    fn is_present(&self) -> bool {
        self.present
    }

    fn set_present(&mut self, present: bool) {
        self.present = present;
    }
}

/// Real persisted records and queries, with model events delivered explicitly so
/// the tests control their order (`VLCLibraryModelTestOverlapFixture`).
pub struct VlcLibraryModelTestOverlapFixture {
    pub kind: VlcLibraryModelTestCacheKind,
    pub model: VlcLibraryModelTestQueryGate,
    persisted_items: Vec<VlcLibraryFixtureItem>,
    pending_item_id: Option<i64>,
    changed_item_id: Option<i64>,
    next_id: i64,
    refresh_delivered: Arc<AtomicBool>,
    update_counter: AtomicUsize,
}

impl VlcLibraryModelTestOverlapFixture {
    /// Initializes a fixture for `kind` (`initWithCacheKind:`).
    pub fn new(kind: VlcLibraryModelTestCacheKind) -> Self {
        let initial_changed = VlcLibraryFixtureItem::new(1, "Initial Item");
        let mut fixture = Self {
            kind,
            model: VlcLibraryModelTestQueryGate::with_observe_events(false),
            persisted_items: vec![initial_changed.clone()],
            pending_item_id: None,
            changed_item_id: Some(initial_changed.library_id),
            next_id: 2,
            refresh_delivered: Arc::new(AtomicBool::new(false)),
            update_counter: AtomicUsize::new(0),
        };
        fixture.seed_cache_with_items(vec![initial_changed]);
        fixture
    }

    pub fn cache_getter(&self) -> CacheGetter {
        self.kind.getter()
    }

    pub fn change_notifications(&self) -> Vec<&'static str> {
        self.kind.change_notifications()
    }

    pub fn pending_item(&self) -> Option<&VlcLibraryFixtureItem> {
        let id = self.pending_item_id?;
        self.persisted_items.iter().find(|i| i.library_id == id)
    }

    pub fn changed_item(&self) -> Option<&VlcLibraryFixtureItem> {
        let id = self.changed_item_id?;
        self.persisted_items.iter().find(|i| i.library_id == id)
    }

    pub fn library_items(&self) -> Vec<VlcLibraryFixtureItem> {
        self.persisted_items
            .iter()
            .filter(|item| item.present)
            .cloned()
            .collect()
    }

    pub fn cached_items(&self) -> Vec<VlcLibraryFixtureItem> {
        let m = self.model.model();
        match self.kind {
            VlcLibraryModelTestCacheKind::Audio => m
                .cached_audio_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::Video => m
                .cached_video_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentAudio => m
                .cached_recent_audio_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentVideo => m
                .cached_recent_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo => m
                .cached_recently_added_video_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::RecentlyAddedAudio => m
                .cached_recently_added_audio_media
                .iter()
                .map(Self::from_media_item)
                .collect(),
            VlcLibraryModelTestCacheKind::Artist => m
                .cached_artists
                .iter()
                .map(|a| VlcLibraryFixtureItem {
                    library_id: a.library_id,
                    title: a.name.clone(),
                    favorite: a.favorite,
                    present: a.present,
                })
                .collect(),
            VlcLibraryModelTestCacheKind::Album => m
                .cached_albums
                .iter()
                .map(|a| VlcLibraryFixtureItem {
                    library_id: a.library_id,
                    title: a.title.clone(),
                    favorite: a.favorite,
                    present: a.present,
                })
                .collect(),
            VlcLibraryModelTestCacheKind::Genre => m
                .cached_genres
                .iter()
                .map(|g| VlcLibraryFixtureItem {
                    library_id: g.library_id,
                    title: g.name.clone(),
                    favorite: g.favorite,
                    present: g.present,
                })
                .collect(),
            VlcLibraryModelTestCacheKind::Show => m
                .cached_list_of_shows
                .iter()
                .map(|s| VlcLibraryFixtureItem {
                    library_id: s.library_id,
                    title: s.name.clone(),
                    favorite: s.favorite,
                    present: s.present,
                })
                .collect(),
            VlcLibraryModelTestCacheKind::Movie => m
                .cached_list_of_movies
                .iter()
                .map(|mv| VlcLibraryFixtureItem {
                    library_id: mv.library_id,
                    title: mv.title.clone(),
                    favorite: mv.favorite,
                    present: mv.present,
                })
                .collect(),
        }
    }

    fn from_media_item(item: &VlcMediaLibraryMediaItem) -> VlcLibraryFixtureItem {
        VlcLibraryFixtureItem {
            library_id: item.library_id,
            title: item.title.clone(),
            favorite: item.favorite,
            present: item.present,
        }
    }

    /// Seeds both the persisted store (if empty for those IDs) and the model's cache (`seedCacheWithItems:`).
    pub fn seed_cache_with_items(&mut self, items: Vec<VlcLibraryFixtureItem>) {
        for item in &items {
            if let Some(existing) = self
                .persisted_items
                .iter_mut()
                .find(|p| p.library_id == item.library_id)
            {
                *existing = item.clone();
            } else {
                self.persisted_items.push(item.clone());
            }
            if item.library_id >= self.next_id {
                self.next_id = item.library_id + 1;
            }
        }
        Self::write_items_to_model(self.kind, self.model.model_mut(), items);
    }

    fn write_items_to_model(
        kind: VlcLibraryModelTestCacheKind,
        model: &mut VlcLibraryModel,
        items: Vec<VlcLibraryFixtureItem>,
    ) {
        let to_media = |media_type: VlcMlMediaType, list: &[VlcLibraryFixtureItem]| {
            list.iter()
                .map(|i| {
                    let mut m = VlcMediaLibraryMediaItem::new(media_type, i.library_id, i.title.clone());
                    m.favorite = i.favorite;
                    m.present = i.present;
                    m
                })
                .collect::<Vec<_>>()
        };

        match kind {
            VlcLibraryModelTestCacheKind::Audio => {
                model.cached_audio_media = to_media(VlcMlMediaType::Audio, &items);
            }
            VlcLibraryModelTestCacheKind::Video => {
                model.cached_video_media = to_media(VlcMlMediaType::Video, &items);
            }
            VlcLibraryModelTestCacheKind::RecentAudio => {
                model.cached_recent_audio_media = to_media(VlcMlMediaType::Audio, &items);
            }
            VlcLibraryModelTestCacheKind::RecentVideo => {
                model.cached_recent_media = to_media(VlcMlMediaType::Video, &items);
            }
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo => {
                model.cached_recently_added_video_media = to_media(VlcMlMediaType::Video, &items);
            }
            VlcLibraryModelTestCacheKind::RecentlyAddedAudio => {
                model.cached_recently_added_audio_media = to_media(VlcMlMediaType::Audio, &items);
            }
            VlcLibraryModelTestCacheKind::Artist => {
                model.cached_artists = items
                    .into_iter()
                    .map(|i| VlcMediaLibraryArtist {
                        library_id: i.library_id,
                        name: i.title,
                        favorite: i.favorite,
                        present: i.present,
                    })
                    .collect();
            }
            VlcLibraryModelTestCacheKind::Album => {
                model.cached_albums = items
                    .into_iter()
                    .map(|i| VlcMediaLibraryAlbum {
                        library_id: i.library_id,
                        title: i.title,
                        favorite: i.favorite,
                        present: i.present,
                    })
                    .collect();
            }
            VlcLibraryModelTestCacheKind::Genre => {
                model.cached_genres = items
                    .into_iter()
                    .map(|i| VlcMediaLibraryGenre {
                        library_id: i.library_id,
                        name: i.title,
                        favorite: i.favorite,
                        present: i.present,
                    })
                    .collect();
            }
            VlcLibraryModelTestCacheKind::Show => {
                model.cached_list_of_shows = items
                    .into_iter()
                    .map(|i| VlcMediaLibraryShow {
                        library_id: i.library_id,
                        name: i.title,
                        episode_count: 1,
                        favorite: i.favorite,
                        present: i.present,
                    })
                    .collect();
            }
            VlcLibraryModelTestCacheKind::Movie => {
                model.cached_list_of_movies = items
                    .into_iter()
                    .map(|i| VlcMediaLibraryMovie {
                        library_id: i.library_id,
                        title: i.title,
                        favorite: i.favorite,
                        present: i.present,
                    })
                    .collect();
            }
        }
    }

    /// Inserts a new persisted item whose presence has not yet been refreshed into the cache (`preparePendingChange`).
    pub fn prepare_pending_change(&mut self) -> bool {
        let id = self.next_id;
        self.next_id += 1;
        let pending = VlcLibraryFixtureItem::new(id, format!("Pending Item {id}"));
        self.persisted_items.push(pending);
        self.pending_item_id = Some(id);
        true
    }

    /// Explicitly delivers a refresh event to the model (`deliverRefreshEvent`).
    pub fn deliver_refresh_event(&mut self) {
        self.refresh_delivered.store(true, Ordering::SeqCst);
        self.refresh_cache();
    }

    /// Queries persisted items and writes them into the model cache through the query gate (`refreshCache`).
    pub fn refresh_cache(&mut self) {
        let getter = self.cache_getter();
        self.model.refresh_cache_for_getter(getter);
        let items = self.library_items();
        let kind = self.kind;
        self.model.submit_cache_write(getter, move |m| {
            Self::write_items_to_model(kind, m, items);
        });
    }

    /// Mutates the tracked changed item in persistence (`updateChangedItem`).
    pub fn update_changed_item(&mut self) -> bool {
        let Some(id) = self.changed_item_id else {
            return false;
        };
        let step = self.update_counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.rename_item_with_id(id, &format!("Updated Item {id} #{step}"))
    }

    /// Sets the favorite flag on the tracked changed item (`setChangedItemFavorite:`).
    pub fn set_changed_item_favorite(&mut self, favorite: bool) -> bool {
        let Some(id) = self.changed_item_id else {
            return false;
        };
        if let Some(item) = self.persisted_items.iter_mut().find(|i| i.library_id == id) {
            item.favorite = favorite;
            true
        } else {
            false
        }
    }

    /// Sets the presence flag on the tracked changed item (`setChangedItemPresent:`).
    pub fn set_changed_item_present(&mut self, present: bool) -> bool {
        let Some(id) = self.changed_item_id else {
            return false;
        };
        if let Some(item) = self.persisted_items.iter_mut().find(|i| i.library_id == id) {
            item.present = present;
            true
        } else {
            false
        }
    }

    /// Refetches the tracked changed item directly from the persisted store (`refetchChangedItem`).
    pub fn refetch_changed_item(&self) -> Option<VlcLibraryFixtureItem> {
        self.changed_item().cloned()
    }

    /// Deletes the tracked changed item from persistence (`deleteChangedItem`).
    pub fn delete_changed_item(&mut self) -> bool {
        let Some(id) = self.changed_item_id else {
            return false;
        };
        let before = self.persisted_items.len();
        self.persisted_items.retain(|i| i.library_id != id);
        self.persisted_items.len() < before
    }

    /// Deletes the pending item from persistence (`deletePendingItem`).
    pub fn delete_pending_item(&mut self) -> bool {
        let Some(id) = self.pending_item_id else {
            return false;
        };
        let before = self.persisted_items.len();
        self.persisted_items.retain(|i| i.library_id != id);
        self.persisted_items.len() < before
    }

    /// Delivers an update event for the tracked changed item (`deliverUpdateEvent`).
    pub fn deliver_update_event(&mut self) {
        if let Some(id) = self.changed_item_id {
            self.deliver_update_event_for_id(id);
        }
    }

    /// Delivers an update event for `library_id` (`deliverUpdateEventForID:`).
    pub fn deliver_update_event_for_id(&mut self, library_id: i64) {
        let event = self.make_event(false, library_id);
        match self.kind {
            VlcLibraryModelTestCacheKind::Artist => {
                self.model.model_mut().handle_artist_update_event(&event);
            }
            VlcLibraryModelTestCacheKind::Album => {
                self.model.model_mut().handle_album_update_event(&event);
            }
            VlcLibraryModelTestCacheKind::Genre => {
                self.model.model_mut().handle_genre_update_event(&event);
            }
            _ => {
                self.model.model_mut().handle_media_item_update_event(&event);
            }
        }
        self.refresh_cache();
    }

    /// Renames a persisted item by ID (`renameItemWithID:to:`).
    pub fn rename_item_with_id(&mut self, library_id: i64, name: &str) -> bool {
        if let Some(item) = self
            .persisted_items
            .iter_mut()
            .find(|i| i.library_id == library_id)
        {
            item.title = name.to_string();
            true
        } else {
            false
        }
    }

    /// Delivers a deletion event for the tracked changed item (`deliverDeletionEvent`).
    pub fn deliver_deletion_event(&mut self) {
        if let Some(id) = self.changed_item_id {
            self.deliver_deletion_event_for_id(id);
        }
    }

    /// Delivers a deletion event for the pending item (`deliverPendingDeletionEvent`).
    pub fn deliver_pending_deletion_event(&mut self) {
        if let Some(id) = self.pending_item_id {
            self.deliver_deletion_event_for_id(id);
        }
    }

    /// Delivers a deletion event for `library_id` (`deliverDeletionEventForID:`).
    pub fn deliver_deletion_event_for_id(&mut self, library_id: i64) {
        let event = self.make_event(true, library_id);
        match self.kind {
            VlcLibraryModelTestCacheKind::Artist => {
                self.model.model_mut().handle_artist_deletion_event(&event);
            }
            VlcLibraryModelTestCacheKind::Album => {
                self.model.model_mut().handle_album_deletion_event(&event);
            }
            VlcLibraryModelTestCacheKind::Genre => {
                self.model.model_mut().handle_genre_deletion_event(&event);
            }
            _ => {
                self.model
                    .model_mut()
                    .handle_media_item_deletion_event(&event);
            }
        }
    }

    /// Validates that a cache kind is consistent with a given `CacheGetter`.
    pub fn validate_getter(&self, getter: CacheGetter) -> VlcResult<()> {
        if self.cache_getter() == getter {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "getter {getter:?} does not match fixture kind {:?}",
                self.kind
            )))
        }
    }

    fn make_event(&self, deletion: bool, entity_id: i64) -> VlcMlEvent {
        let (event_type, media_type) = match (self.kind, deletion) {
            (VlcLibraryModelTestCacheKind::Artist, false) => {
                (VlcMlEventType::ArtistUpdated, VlcMlMediaType::Unknown)
            }
            (VlcLibraryModelTestCacheKind::Artist, true) => {
                (VlcMlEventType::ArtistDeleted, VlcMlMediaType::Unknown)
            }
            (VlcLibraryModelTestCacheKind::Album, false) => {
                (VlcMlEventType::AlbumUpdated, VlcMlMediaType::Unknown)
            }
            (VlcLibraryModelTestCacheKind::Album, true) => {
                (VlcMlEventType::AlbumDeleted, VlcMlMediaType::Unknown)
            }
            (VlcLibraryModelTestCacheKind::Genre, false) => {
                (VlcMlEventType::GenreUpdated, VlcMlMediaType::Unknown)
            }
            (VlcLibraryModelTestCacheKind::Genre, true) => {
                (VlcMlEventType::GenreDeleted, VlcMlMediaType::Unknown)
            }
            (
                VlcLibraryModelTestCacheKind::Audio
                | VlcLibraryModelTestCacheKind::RecentAudio
                | VlcLibraryModelTestCacheKind::RecentlyAddedAudio,
                false,
            ) => (VlcMlEventType::MediaUpdated, VlcMlMediaType::Audio),
            (
                VlcLibraryModelTestCacheKind::Audio
                | VlcLibraryModelTestCacheKind::RecentAudio
                | VlcLibraryModelTestCacheKind::RecentlyAddedAudio,
                true,
            ) => (VlcMlEventType::MediaDeleted, VlcMlMediaType::Audio),
            (_, false) => (VlcMlEventType::MediaUpdated, VlcMlMediaType::Video),
            (_, true) => (VlcMlEventType::MediaDeleted, VlcMlMediaType::Video),
        };
        VlcMlEvent::new(event_type, entity_id).with_media_type(media_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_item_and_generation_tokens() {
        let mut item = vlc_library_model_test_media_item(VlcMlMediaType::Audio, 42, "Track 42");
        assert_eq!(item.library_id(), 42);
        assert_eq!(item.title(), "Track 42");
        assert!(!item.thumbnail_generated);

        let mut model = VlcLibraryModel::init_without_media_library();
        model.cached_audio_media.push(item.clone());
        model.media_item_thumbnail_generated(&item);
        assert!(model.cached_audio_media[0].thumbnail_generated);

        // Begin update, then invalidate via drop_caches before write executes.
        let token = model.begin_cache_update_for_getter(CacheGetter::CachedAudioMedia);
        let generation = model.current_generation(CacheGetter::CachedAudioMedia);
        model.drop_caches();
        let applied = model.perform_cache_write_for_generation(
            generation,
            token,
            CacheGetter::CachedAudioMedia,
            CacheQueue::Audio,
            |m| m.cached_audio_media.push(item.clone()),
        );
        assert!(!applied);
        assert!(model.cached_audio_media.is_empty());

        // Non-invalidated write succeeds.
        item.set_favorite(true);
        let token2 = model.begin_cache_update_for_getter(CacheGetter::CachedAudioMedia);
        let gen2 = model.current_generation(CacheGetter::CachedAudioMedia);
        let applied2 = model.perform_cache_write_for_generation(
            gen2,
            token2,
            CacheGetter::CachedAudioMedia,
            CacheQueue::Audio,
            |m| m.cached_audio_media.push(item),
        );
        assert!(applied2);
        assert_eq!(model.cached_audio_media.len(), 1);
        assert!(model.cached_audio_media[0].is_favorite());
    }

    #[test]
    fn read_gate_and_title_gate_hold_and_release_writes() {
        let mut model = VlcLibraryModel::init_without_media_library();
        model.cached_media_titles = vec!["Alpha".into()];
        let mut title_gate = VlcLibraryModelTestTitleReadGate::new(model);

        let read_hook_fired = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&read_hook_fired);
        title_gate.hold_next_title_read_with_handler(move || {
            flag.store(true, Ordering::SeqCst);
        });

        let titles = title_gate.cached_media_titles();
        assert_eq!(titles, vec!["Alpha".to_string()]);
        assert!(read_hook_fired.load(Ordering::SeqCst));
        assert!(title_gate.read_gate.is_holding_writes());

        // Enqueue a write while the barrier is armed; it must defer until release.
        title_gate.read_gate.enqueue_write(|m| {
            m.cached_media_titles.push("Beta".into());
        });
        assert_eq!(title_gate.read_gate.model.cached_media_titles.len(), 1);

        title_gate.release_title_read();
        assert!(!title_gate.read_gate.is_holding_writes());
        assert_eq!(
            title_gate.read_gate.model.cached_media_titles,
            vec!["Alpha".to_string(), "Beta".to_string()]
        );
    }

    #[test]
    fn query_gate_and_show_queries_track_counts_and_deletions() {
        let mut show_queries = VlcLibraryModelTestShowQueries::new(true);
        show_queries.query_gate.model_mut().cached_list_of_shows = vec![VlcMediaLibraryShow {
            library_id: 7,
            name: "Show Seven".into(),
            episode_count: 3,
            favorite: false,
            present: true,
        }];

        let hold_triggered = Arc::new(AtomicBool::new(false));
        let hold_flag = Arc::clone(&hold_triggered);
        let processed = Arc::new(AtomicBool::new(false));
        let proc_flag = Arc::clone(&processed);

        show_queries.hold_next_show_query_result_with_handler(
            move || hold_flag.store(true, Ordering::SeqCst),
            Some(move || proc_flag.store(true, Ordering::SeqCst)),
        );

        let token = show_queries
            .query_gate
            .model_mut()
            .begin_cache_update_for_getter(CacheGetter::CachedListOfShows);
        let generation = show_queries
            .query_gate
            .model()
            .current_generation(CacheGetter::CachedListOfShows);
        show_queries.update_cached_show(
            VlcMediaLibraryShow {
                library_id: 7,
                name: "Show Seven Updated".into(),
                episode_count: 4,
                favorite: true,
                present: true,
            },
            7,
            generation,
            token,
        );
        assert!(hold_triggered.load(Ordering::SeqCst));
        assert!(!processed.load(Ordering::SeqCst));
        assert_eq!(
            show_queries.query_gate.model().cached_list_of_shows[0].name,
            "Show Seven"
        );

        show_queries.release_show_query();
        assert!(processed.load(Ordering::SeqCst));
        assert_eq!(
            show_queries.query_gate.model().cached_list_of_shows[0].name,
            "Show Seven Updated"
        );

        show_queries.refresh_cached_show_for_library_id(7);
        assert_eq!(show_queries.show_list_query_count(), 0);
        assert_eq!(show_queries.show_query_counts().get(&7).copied(), Some(1));

        let deletions_done = Arc::new(AtomicBool::new(false));
        let del_flag = Arc::clone(&deletions_done);
        show_queries.observe_deletions_for_media_ids(&[101, 102], move || {
            del_flag.store(true, Ordering::SeqCst);
        });
        show_queries.handle_media_item_deletion_event(&VlcMlEvent::new(
            VlcMlEventType::MediaDeleted,
            101,
        ));
        assert!(!deletions_done.load(Ordering::SeqCst));
        show_queries.handle_media_item_deletion_event(&VlcMlEvent::new(
            VlcMlEventType::MediaDeleted,
            102,
        ));
        assert!(deletions_done.load(Ordering::SeqCst));
    }

    #[test]
    fn overlap_fixture_updates_favorites_presence_and_deletions() {
        let mut fixture = VlcLibraryModelTestOverlapFixture::new(
            VlcLibraryModelTestCacheKind::RecentlyAddedVideo,
        );
        assert_eq!(
            fixture.cache_getter(),
            CacheGetter::CachedRecentlyAddedVideoMedia
        );
        assert!(fixture.validate_getter(CacheGetter::CachedRecentlyAddedVideoMedia).is_ok());
        assert!(fixture.validate_getter(CacheGetter::CachedAudioMedia).is_err());

        assert!(fixture.prepare_pending_change());
        assert!(fixture.pending_item().is_some());
        assert_eq!(fixture.library_items().len(), 2);
        assert_eq!(fixture.cached_items().len(), 1);

        assert!(fixture.update_changed_item());
        assert!(fixture.set_changed_item_favorite(true));
        fixture.deliver_update_event();

        let cached = fixture.cached_items();
        assert_eq!(cached.len(), 2);
        assert!(cached.iter().any(|i| i.library_id == 1 && i.favorite));
        assert_eq!(
            fixture.model.query_count_for_getter(fixture.cache_getter()),
            1
        );

        assert!(fixture.set_changed_item_present(false));
        fixture.deliver_refresh_event();
        assert_eq!(fixture.cached_items().len(), 1);

        assert!(fixture.delete_pending_item());
        assert!(fixture.pending_item().is_none());
        fixture.deliver_pending_deletion_event();
        assert!(fixture.cached_items().is_empty());

        // Exercise held cache write gate.
        let write_captured = Arc::new(AtomicBool::new(false));
        let wc = Arc::clone(&write_captured);
        fixture.model.hold_next_cache_write_for_getter(
            CacheGetter::CachedRecentlyAddedVideoMedia,
            move || wc.store(true, Ordering::SeqCst),
            None::<fn()>,
        );
        fixture.refresh_cache();
        assert!(write_captured.load(Ordering::SeqCst));
        assert!(!fixture.model.did_execute_held_cache_write());
        fixture.model.release_cache_write();
        assert!(fixture.model.did_execute_held_cache_write());
    }
}
