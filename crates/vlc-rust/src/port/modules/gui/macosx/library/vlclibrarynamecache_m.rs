//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryNameCache.m`
//! (and its interface `modules/gui/macosx/library/VLCLibraryNameCache.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (GNU General Public License, version 2 or later)
//!
//! Provides a thread-safe, cost-bounded cache mapping VLC media library entity IDs
//! (albums, album artists, artists, and genres) to their localized display names,
//! with targeted and bulk invalidation driven by media library update events.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum per-cache byte budget matching `kVLCMaximumLibraryNameCacheSize` (1 MiB).
pub const VLC_MAXIMUM_LIBRARY_NAME_CACHE_SIZE: usize = 1024 * 1024;

/// Notification name emitted when a media library album is updated (`VLCLibraryModelAlbumUpdated`).
pub const VLC_LIBRARY_MODEL_ALBUM_UPDATED: &str = "VLCLibraryModelAlbumUpdated";
/// Notification name emitted when a media library genre is updated (`VLCLibraryModelGenreUpdated`).
pub const VLC_LIBRARY_MODEL_GENRE_UPDATED: &str = "VLCLibraryModelGenreUpdated";
/// Notification name emitted when a media library artist is updated (`VLCLibraryModelArtistUpdated`).
pub const VLC_LIBRARY_MODEL_ARTIST_UPDATED: &str = "VLCLibraryModelArtistUpdated";

/// Album record analogous to `vlc_ml_album_t` / `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub artist: String,
}

/// Genre record analogous to `vlc_ml_genre_t` / `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: String,
}

/// Artist record analogous to `vlc_ml_artist_t` / `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
}

/// Media library update notifications observed by `VlcLibraryNameCache`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LibraryModelNotification {
    AlbumUpdated(i64),
    GenreUpdated(i64),
    ArtistUpdated(i64),
}

/// Abstraction over `vlc_medialibrary_t` lookups (`vlc_ml_get_album`, `vlc_ml_get_genre`,
/// `vlc_ml_get_artist`).
pub trait MediaLibraryProvider: Send + Sync {
    fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum>;
    fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre>;
    fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist>;
}

/// Simple in-memory [`MediaLibraryProvider`] backed by ID maps.
#[derive(Debug, Default, Clone)]
pub struct InMemoryMediaLibrary {
    albums: HashMap<i64, VlcMlAlbum>,
    genres: HashMap<i64, VlcMlGenre>,
    artists: HashMap<i64, VlcMlArtist>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_album(&mut self, album: VlcMlAlbum) -> Option<VlcMlAlbum> {
        self.albums.insert(album.id, album)
    }

    pub fn insert_genre(&mut self, genre: VlcMlGenre) -> Option<VlcMlGenre> {
        self.genres.insert(genre.id, genre)
    }

    pub fn insert_artist(&mut self, artist: VlcMlArtist) -> Option<VlcMlArtist> {
        self.artists.insert(artist.id, artist)
    }

    pub fn remove_album(&mut self, album_id: i64) -> Option<VlcMlAlbum> {
        self.albums.remove(&album_id)
    }

    pub fn remove_genre(&mut self, genre_id: i64) -> Option<VlcMlGenre> {
        self.genres.remove(&genre_id)
    }

    pub fn remove_artist(&mut self, artist_id: i64) -> Option<VlcMlArtist> {
        self.artists.remove(&artist_id)
    }
}

impl MediaLibraryProvider for InMemoryMediaLibrary {
    fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum> {
        self.albums.get(&album_id).cloned()
    }

    fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre> {
        self.genres.get(&genre_id).cloned()
    }

    fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist> {
        self.artists.get(&artist_id).cloned()
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    value: String,
    cost: usize,
    seq: u64,
}

/// Cost-bounded LRU cache mirroring `NSCache<NSNumber *, NSString *>`.
///
/// A `total_cost_limit` of `0` disables cost-based eviction (matching `NSCache` semantics).
/// Entry cost is measured as the UTF-8 byte length of the cached string.
#[derive(Debug, Clone)]
pub struct BoundedNameCache {
    total_cost_limit: usize,
    current_cost: usize,
    next_seq: u64,
    entries: HashMap<i64, CacheEntry>,
    lru_order: BTreeMap<u64, i64>,
}

impl BoundedNameCache {
    pub fn new(total_cost_limit: usize) -> Self {
        Self {
            total_cost_limit,
            current_cost: 0,
            next_seq: 0,
            entries: HashMap::new(),
            lru_order: BTreeMap::new(),
        }
    }

    pub fn total_cost_limit(&self) -> usize {
        self.total_cost_limit
    }

    pub fn current_cost(&self) -> usize {
        self.current_cost
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains_key(&self, key: i64) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn get(&mut self, key: i64) -> Option<String> {
        let entry = self.entries.get_mut(&key)?;
        self.lru_order.remove(&entry.seq);
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        entry.seq = seq;
        self.lru_order.insert(seq, key);
        Some(entry.value.clone())
    }

    pub fn insert(&mut self, key: i64, value: String) {
        let cost = value.len();

        if let Some(old) = self.entries.remove(&key) {
            self.lru_order.remove(&old.seq);
            self.current_cost = self.current_cost.saturating_sub(old.cost);
        }

        if self.total_cost_limit > 0 && cost > self.total_cost_limit {
            return;
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.current_cost = self.current_cost.saturating_add(cost);
        self.lru_order.insert(seq, key);
        self.entries.insert(
            key,
            CacheEntry {
                value,
                cost,
                seq,
            },
        );

        if self.total_cost_limit > 0 {
            while self.current_cost > self.total_cost_limit {
                let Some((_, oldest_key)) = self.lru_order.pop_first() else {
                    break;
                };
                if let Some(removed) = self.entries.remove(&oldest_key) {
                    self.current_cost = self.current_cost.saturating_sub(removed.cost);
                }
            }
        }
    }

    pub fn remove(&mut self, key: i64) -> Option<String> {
        let removed = self.entries.remove(&key)?;
        self.lru_order.remove(&removed.seq);
        self.current_cost = self.current_cost.saturating_sub(removed.cost);
        Some(removed.value)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.lru_order.clear();
        self.current_cost = 0;
    }
}

/// Snapshot of item counts and byte costs across the four internal caches.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct LibraryNameCacheStats {
    pub album_titles: usize,
    pub album_titles_cost: usize,
    pub album_artists: usize,
    pub album_artists_cost: usize,
    pub artist_names: usize,
    pub artist_names_cost: usize,
    pub genre_names: usize,
    pub genre_names_cost: usize,
}

struct CacheState {
    album_title_cache: BoundedNameCache,
    album_artist_cache: BoundedNameCache,
    artist_name_cache: BoundedNameCache,
    genre_name_cache: BoundedNameCache,
}

impl CacheState {
    fn new(total_cost_limit: usize) -> Self {
        Self {
            album_title_cache: BoundedNameCache::new(total_cost_limit),
            album_artist_cache: BoundedNameCache::new(total_cost_limit),
            artist_name_cache: BoundedNameCache::new(total_cost_limit),
            genre_name_cache: BoundedNameCache::new(total_cost_limit),
        }
    }
}

/// Pure-Rust equivalent of `VLCLibraryNameCache`.
pub struct VlcLibraryNameCache {
    caches: Mutex<CacheState>,
    media_library: Mutex<Option<Arc<dyn MediaLibraryProvider>>>,
}

impl Default for VlcLibraryNameCache {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryNameCache {
    /// Returns the process-wide singleton cache (`+[VLCLibraryNameCache sharedInstance]`).
    pub fn shared_instance() -> &'static Self {
        static INSTANCE: OnceLock<VlcLibraryNameCache> = OnceLock::new();
        INSTANCE.get_or_init(Self::new)
    }

    /// Creates a new `VlcLibraryNameCache` with the default 1 MiB limit per sub-cache.
    pub fn new() -> Self {
        Self::with_cost_limit(VLC_MAXIMUM_LIBRARY_NAME_CACHE_SIZE)
    }

    /// Creates a new `VlcLibraryNameCache` with a custom per-cache byte limit.
    pub fn with_cost_limit(total_cost_limit: usize) -> Self {
        Self {
            caches: Mutex::new(CacheState::new(total_cost_limit)),
            media_library: Mutex::new(None),
        }
    }

    /// Creates a new `VlcLibraryNameCache` bound to a [`MediaLibraryProvider`].
    pub fn with_media_library(media_library: Arc<dyn MediaLibraryProvider>) -> Self {
        Self {
            caches: Mutex::new(CacheState::new(VLC_MAXIMUM_LIBRARY_NAME_CACHE_SIZE)),
            media_library: Mutex::new(Some(media_library)),
        }
    }

    /// Attaches or clears the backing [`MediaLibraryProvider`].
    pub fn set_media_library(&self, media_library: Option<Arc<dyn MediaLibraryProvider>>) {
        let mut guard = self.media_library.lock().unwrap_or_else(|e| e.into_inner());
        *guard = media_library;
    }

    fn current_provider(&self) -> Option<Arc<dyn MediaLibraryProvider>> {
        self.media_library
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the cached or fetched title for `album_id` (`-albumTitleForID:`).
    pub fn album_title_for_id(&self, album_id: i64) -> Option<String> {
        let provider = self.current_provider();
        self.album_title_for_id_with(album_id, provider.as_deref())
    }

    /// Returns the cached or fetched title for `album_id` using an explicit provider.
    ///
    /// Populates both the album title cache and the album artist cache on a miss,
    /// mirroring `VLCLibraryNameCache.m`.
    pub fn album_title_for_id_with(
        &self,
        album_id: i64,
        media_library: Option<&dyn MediaLibraryProvider>,
    ) -> Option<String> {
        if album_id <= 0 {
            return None;
        }

        {
            let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = caches.album_title_cache.get(album_id) {
                return Some(cached);
            }
        }

        let ml = media_library?;
        let album = ml.get_album(album_id)?;

        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.album_title_cache.insert(album_id, album.title.clone());
        caches.album_artist_cache.insert(album_id, album.artist);
        Some(album.title)
    }

    /// Returns the cached or fetched album artist for `album_id` (`-albumArtistForID:`).
    pub fn album_artist_for_id(&self, album_id: i64) -> Option<String> {
        let provider = self.current_provider();
        self.album_artist_for_id_with(album_id, provider.as_deref())
    }

    /// Returns the cached or fetched album artist for `album_id` using an explicit provider.
    pub fn album_artist_for_id_with(
        &self,
        album_id: i64,
        media_library: Option<&dyn MediaLibraryProvider>,
    ) -> Option<String> {
        if album_id <= 0 {
            return None;
        }

        {
            let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = caches.album_artist_cache.get(album_id) {
                return Some(cached);
            }
        }

        let _ = self.album_title_for_id_with(album_id, media_library);

        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.album_artist_cache.get(album_id)
    }

    /// Returns the cached or fetched genre name for `genre_id` (`-genreNameForID:`).
    pub fn genre_name_for_id(&self, genre_id: i64) -> Option<String> {
        let provider = self.current_provider();
        self.genre_name_for_id_with(genre_id, provider.as_deref())
    }

    /// Returns the cached or fetched genre name for `genre_id` using an explicit provider.
    pub fn genre_name_for_id_with(
        &self,
        genre_id: i64,
        media_library: Option<&dyn MediaLibraryProvider>,
    ) -> Option<String> {
        if genre_id <= 0 {
            return None;
        }

        {
            let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = caches.genre_name_cache.get(genre_id) {
                return Some(cached);
            }
        }

        let ml = media_library?;
        let genre = ml.get_genre(genre_id)?;

        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.genre_name_cache.insert(genre_id, genre.name.clone());
        Some(genre.name)
    }

    /// Returns the cached or fetched artist name for `artist_id` (`-artistNameForID:`).
    pub fn artist_name_for_id(&self, artist_id: i64) -> Option<String> {
        let provider = self.current_provider();
        self.artist_name_for_id_with(artist_id, provider.as_deref())
    }

    /// Returns the cached or fetched artist name for `artist_id` using an explicit provider.
    pub fn artist_name_for_id_with(
        &self,
        artist_id: i64,
        media_library: Option<&dyn MediaLibraryProvider>,
    ) -> Option<String> {
        if artist_id <= 0 {
            return None;
        }

        {
            let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(cached) = caches.artist_name_cache.get(artist_id) {
                return Some(cached);
            }
        }

        let ml = media_library?;
        let artist = ml.get_artist(artist_id)?;

        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.artist_name_cache.insert(artist_id, artist.name.clone());
        Some(artist.name)
    }

    /// Handles `VLCLibraryModelAlbumUpdated` (`-handleAlbumUpdate:`).
    pub fn handle_album_update(&self, album: &VlcMlAlbum) {
        self.invalidate_album_with_id(album.id);
    }

    /// Handles `VLCLibraryModelGenreUpdated` (`-handleGenreUpdate:`).
    pub fn handle_genre_update(&self, genre: &VlcMlGenre) {
        self.invalidate_genre_with_id(genre.id);
    }

    /// Handles `VLCLibraryModelArtistUpdated` (`-handleArtistUpdate:`).
    pub fn handle_artist_update(&self, artist: &VlcMlArtist) {
        self.invalidate_artist_with_id(artist.id);
    }

    /// Dispatches a [`LibraryModelNotification`] to the matching invalidation handler.
    pub fn handle_notification(&self, notification: LibraryModelNotification) {
        match notification {
            LibraryModelNotification::AlbumUpdated(id) => self.invalidate_album_with_id(id),
            LibraryModelNotification::GenreUpdated(id) => self.invalidate_genre_with_id(id),
            LibraryModelNotification::ArtistUpdated(id) => self.invalidate_artist_with_id(id),
        }
    }

    /// Invalidates cached title and artist entries for `album_id` (`-invalidateAlbumWithID:`).
    pub fn invalidate_album_with_id(&self, album_id: i64) {
        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.album_title_cache.remove(album_id);
        caches.album_artist_cache.remove(album_id);
    }

    /// Invalidates the cached name for `genre_id` (`-invalidateGenreWithID:`).
    pub fn invalidate_genre_with_id(&self, genre_id: i64) {
        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.genre_name_cache.remove(genre_id);
    }

    /// Invalidates the cached name for `artist_id` (`-invalidateArtistWithID:`).
    pub fn invalidate_artist_with_id(&self, artist_id: i64) {
        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.artist_name_cache.remove(artist_id);
    }

    /// Clears all four name caches (`-invalidateAll`).
    pub fn invalidate_all(&self) {
        let mut caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        caches.album_title_cache.clear();
        caches.album_artist_cache.clear();
        caches.artist_name_cache.clear();
        caches.genre_name_cache.clear();
    }

    /// Returns a snapshot of entry counts and byte costs across all internal caches.
    pub fn stats(&self) -> LibraryNameCacheStats {
        let caches = self.caches.lock().unwrap_or_else(|e| e.into_inner());
        LibraryNameCacheStats {
            album_titles: caches.album_title_cache.len(),
            album_titles_cost: caches.album_title_cache.current_cost(),
            album_artists: caches.album_artist_cache.len(),
            album_artists_cost: caches.album_artist_cache.current_cost(),
            artist_names: caches.artist_name_cache.len(),
            artist_names_cost: caches.artist_name_cache.current_cost(),
            genre_names: caches.genre_name_cache.len(),
            genre_names_cost: caches.genre_name_cache.current_cost(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingMediaLibrary {
        inner: Mutex<InMemoryMediaLibrary>,
        album_fetches: AtomicUsize,
        genre_fetches: AtomicUsize,
        artist_fetches: AtomicUsize,
    }

    impl CountingMediaLibrary {
        fn new(inner: InMemoryMediaLibrary) -> Self {
            Self {
                inner: Mutex::new(inner),
                album_fetches: AtomicUsize::new(0),
                genre_fetches: AtomicUsize::new(0),
                artist_fetches: AtomicUsize::new(0),
            }
        }
    }

    impl MediaLibraryProvider for CountingMediaLibrary {
        fn get_album(&self, album_id: i64) -> Option<VlcMlAlbum> {
            self.album_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.lock().unwrap().get_album(album_id)
        }

        fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre> {
            self.genre_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.lock().unwrap().get_genre(genre_id)
        }

        fn get_artist(&self, artist_id: i64) -> Option<VlcMlArtist> {
            self.artist_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.lock().unwrap().get_artist(artist_id)
        }
    }

    #[test]
    fn rejects_non_positive_ids() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_album(VlcMlAlbum {
            id: 0,
            title: "Zero".to_string(),
            artist: "None".to_string(),
        });
        let provider = Arc::new(CountingMediaLibrary::new(ml));
        let cache = VlcLibraryNameCache::with_media_library(provider.clone());

        for bad_id in [0, -1, i64::MIN] {
            assert_eq!(cache.album_title_for_id(bad_id), None);
            assert_eq!(cache.album_artist_for_id(bad_id), None);
            assert_eq!(cache.genre_name_for_id(bad_id), None);
            assert_eq!(cache.artist_name_for_id(bad_id), None);
        }

        assert_eq!(provider.album_fetches.load(Ordering::Relaxed), 0);
        assert_eq!(provider.genre_fetches.load(Ordering::Relaxed), 0);
        assert_eq!(provider.artist_fetches.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn album_lookup_caches_both_title_and_artist() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_album(VlcMlAlbum {
            id: 10,
            title: "Discovery".to_string(),
            artist: "Daft Punk".to_string(),
        });
        ml.insert_album(VlcMlAlbum {
            id: 11,
            title: "Homework".to_string(),
            artist: "Daft Punk".to_string(),
        });
        let provider = Arc::new(CountingMediaLibrary::new(ml));
        let cache = VlcLibraryNameCache::with_media_library(provider.clone());

        // Title lookup primes both album title and album artist caches.
        assert_eq!(cache.album_title_for_id(10).as_deref(), Some("Discovery"));
        assert_eq!(cache.album_artist_for_id(10).as_deref(), Some("Daft Punk"));
        assert_eq!(cache.album_title_for_id(10).as_deref(), Some("Discovery"));
        assert_eq!(provider.album_fetches.load(Ordering::Relaxed), 1);

        // Cold artist lookup delegates to album_title_for_id_with once.
        assert_eq!(cache.album_artist_for_id(11).as_deref(), Some("Daft Punk"));
        assert_eq!(cache.album_title_for_id(11).as_deref(), Some("Homework"));
        assert_eq!(provider.album_fetches.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn invalidation_and_notifications_refresh_entries() {
        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_album(VlcMlAlbum {
            id: 1,
            title: "Old Title".to_string(),
            artist: "Old Artist".to_string(),
        });
        ml.insert_genre(VlcMlGenre {
            id: 2,
            name: "Electronic".to_string(),
        });
        ml.insert_artist(VlcMlArtist {
            id: 3,
            name: "Artist One".to_string(),
        });

        let provider = Arc::new(CountingMediaLibrary::new(ml));
        let cache = VlcLibraryNameCache::with_media_library(provider.clone());

        assert_eq!(cache.album_title_for_id(1).as_deref(), Some("Old Title"));
        assert_eq!(cache.genre_name_for_id(2).as_deref(), Some("Electronic"));
        assert_eq!(cache.artist_name_for_id(3).as_deref(), Some("Artist One"));

        {
            let mut inner = provider.inner.lock().unwrap();
            inner.insert_album(VlcMlAlbum {
                id: 1,
                title: "New Title".to_string(),
                artist: "New Artist".to_string(),
            });
            inner.insert_genre(VlcMlGenre {
                id: 2,
                name: "Synthwave".to_string(),
            });
            inner.insert_artist(VlcMlArtist {
                id: 3,
                name: "Artist Updated".to_string(),
            });
        }

        cache.handle_notification(LibraryModelNotification::AlbumUpdated(1));
        assert_eq!(cache.album_title_for_id(1).as_deref(), Some("New Title"));
        assert_eq!(cache.album_artist_for_id(1).as_deref(), Some("New Artist"));
        // Genre and artist remain cached until invalidated.
        assert_eq!(cache.genre_name_for_id(2).as_deref(), Some("Electronic"));
        assert_eq!(cache.artist_name_for_id(3).as_deref(), Some("Artist One"));

        cache.handle_genre_update(&VlcMlGenre {
            id: 2,
            name: "Synthwave".to_string(),
        });
        cache.handle_artist_update(&VlcMlArtist {
            id: 3,
            name: "Artist Updated".to_string(),
        });
        assert_eq!(cache.genre_name_for_id(2).as_deref(), Some("Synthwave"));
        assert_eq!(cache.artist_name_for_id(3).as_deref(), Some("Artist Updated"));

        cache.invalidate_all();
        let stats = cache.stats();
        assert_eq!(stats, LibraryNameCacheStats::default());
    }

    #[test]
    fn enforces_cost_limit_with_lru_eviction() {
        assert_eq!(VLC_MAXIMUM_LIBRARY_NAME_CACHE_SIZE, 1_048_576);

        let mut ml = InMemoryMediaLibrary::new();
        ml.insert_artist(VlcMlArtist {
            id: 1,
            name: "aaaaaa".to_string(), // 6 bytes
        });
        ml.insert_artist(VlcMlArtist {
            id: 2,
            name: "bbbb".to_string(), // 4 bytes
        });
        ml.insert_artist(VlcMlArtist {
            id: 3,
            name: "ccccc".to_string(), // 5 bytes
        });
        ml.insert_artist(VlcMlArtist {
            id: 4,
            name: "toolongstring".to_string(), // 13 bytes > limit 10
        });

        let provider = Arc::new(CountingMediaLibrary::new(ml));
        let cache = VlcLibraryNameCache::with_cost_limit(10);
        cache.set_media_library(Some(provider.clone()));

        assert_eq!(cache.artist_name_for_id(1).as_deref(), Some("aaaaaa"));
        assert_eq!(cache.artist_name_for_id(2).as_deref(), Some("bbbb"));
        assert_eq!(cache.stats().artist_names_cost, 10);

        // Touch key 1 so key 2 becomes least recently used.
        assert_eq!(cache.artist_name_for_id(1).as_deref(), Some("aaaaaa"));

        // Inserting key 3 (5 bytes) exceeds 10 bytes (10 + 5 = 15), evicts LRU key 2 (4 bytes)
        // -> 11 > 10, so also evicts key 1 (6 bytes) -> 5 <= 10.
        assert_eq!(cache.artist_name_for_id(3).as_deref(), Some("ccccc"));
        let stats = cache.stats();
        assert!(stats.artist_names_cost <= 10);
        assert_eq!(stats.artist_names, 1);

        // Oversized entry still returns its value without exceeding the cache budget.
        assert_eq!(cache.artist_name_for_id(4).as_deref(), Some("toolongstring"));
        assert!(cache.stats().artist_names_cost <= 10);
    }

    #[test]
    fn shared_instance_is_singleton() {
        let a = VlcLibraryNameCache::shared_instance() as *const VlcLibraryNameCache;
        let b = VlcLibraryNameCache::shared_instance() as *const VlcLibraryNameCache;
        assert_eq!(a, b);
    }
}
