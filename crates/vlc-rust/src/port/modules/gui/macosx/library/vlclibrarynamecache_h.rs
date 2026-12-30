//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryNameCache.h`.
//!
//! Upstream copyright & license provenance:
//! - Source path: `modules/gui/macosx/library/VLCLibraryNameCache.h`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryNameCache`], a thread-safe, cost-bounded pure-Rust cache
//! mirroring the macOS `@interface VLCLibraryNameCache` contract for caching
//! media library album titles, album artists, artist names, and genre names by ID.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Default maximum byte budget per internal name cache (`1 MiB`), mirroring
/// `kVLCMaximumLibraryNameCacheSize = 1024 * 1024 * 1`.
pub const MAXIMUM_LIBRARY_NAME_CACHE_SIZE: usize = 1024 * 1024;

/// Album metadata tuple resolved from the media library on a cache miss.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryAlbumInfo {
    /// Album title (`vlc_ml_album_t::psz_title`).
    pub title: String,
    /// Album artist name (`vlc_ml_album_t::psz_artist`).
    pub artist: String,
}

impl VlcLibraryAlbumInfo {
    /// Creates a new [`VlcLibraryAlbumInfo`] record.
    pub fn new(title: impl Into<String>, artist: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            artist: artist.into(),
        }
    }
}

/// Backing lookup interface used by [`VlcLibraryNameCache`] on cache misses.
///
/// Mirrors the `vlc_medialibrary_t` queries (`vlc_ml_get_album`,
/// `vlc_ml_get_artist`, `vlc_ml_get_genre`) without requiring C FFI bindings.
pub trait VlcLibraryNameSource: Send + Sync {
    /// Fetches album title and artist for a positive `album_id`.
    fn fetch_album(&self, album_id: i64) -> Option<VlcLibraryAlbumInfo>;

    /// Fetches an artist's display name for a positive `artist_id`.
    fn fetch_artist_name(&self, artist_id: i64) -> Option<String>;

    /// Fetches a genre's display name for a positive `genre_id`.
    fn fetch_genre_name(&self, genre_id: i64) -> Option<String>;
}

/// Empty no-op source returning `None` for all lookups.
#[derive(Debug, Default, Copy, Clone)]
pub struct EmptyLibraryNameSource;

impl VlcLibraryNameSource for EmptyLibraryNameSource {
    fn fetch_album(&self, _album_id: i64) -> Option<VlcLibraryAlbumInfo> {
        None
    }

    fn fetch_artist_name(&self, _artist_id: i64) -> Option<String> {
        None
    }

    fn fetch_genre_name(&self, _genre_id: i64) -> Option<String> {
        None
    }
}

/// Deterministic in-memory [`VlcLibraryNameSource`] useful for standalone library
/// backing stores and unit testing.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct InMemoryLibraryNameSource {
    albums: HashMap<i64, VlcLibraryAlbumInfo>,
    artists: HashMap<i64, String>,
    genres: HashMap<i64, String>,
}

impl InMemoryLibraryNameSource {
    /// Creates an empty in-memory name source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an album record for `album_id`.
    pub fn insert_album(&mut self, album_id: i64, album: VlcLibraryAlbumInfo) {
        self.albums.insert(album_id, album);
    }

    /// Inserts or replaces an artist name for `artist_id`.
    pub fn insert_artist(&mut self, artist_id: i64, name: impl Into<String>) {
        self.artists.insert(artist_id, name.into());
    }

    /// Inserts or replaces a genre name for `genre_id`.
    pub fn insert_genre(&mut self, genre_id: i64, name: impl Into<String>) {
        self.genres.insert(genre_id, name.into());
    }
}

impl VlcLibraryNameSource for InMemoryLibraryNameSource {
    fn fetch_album(&self, album_id: i64) -> Option<VlcLibraryAlbumInfo> {
        self.albums.get(&album_id).cloned()
    }

    fn fetch_artist_name(&self, artist_id: i64) -> Option<String> {
        self.artists.get(&artist_id).cloned()
    }

    fn fetch_genre_name(&self, genre_id: i64) -> Option<String> {
        self.genres.get(&genre_id).cloned()
    }
}

/// Snapshot of entry counts and byte sizes across all four internal caches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcLibraryNameCacheStats {
    pub album_title_entries: usize,
    pub album_title_bytes: usize,
    pub album_artist_entries: usize,
    pub album_artist_bytes: usize,
    pub artist_name_entries: usize,
    pub artist_name_bytes: usize,
    pub genre_name_entries: usize,
    pub genre_name_bytes: usize,
    pub cost_limit_per_cache: usize,
}

/// Cost-bounded string cache keyed by `i64` media library ID, modeling
/// `NSCache<NSNumber *, NSString *>` with `totalCostLimit`.
#[derive(Debug, Clone)]
struct BoundedNameCache {
    entries: HashMap<i64, String>,
    order: VecDeque<i64>,
    total_bytes: usize,
    cost_limit: usize,
}

impl BoundedNameCache {
    fn new(cost_limit: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            total_bytes: 0,
            cost_limit,
        }
    }

    fn get(&mut self, id: i64) -> Option<String> {
        let value = self.entries.get(&id)?.clone();
        self.touch(id);
        Some(value)
    }

    fn insert(&mut self, id: i64, value: String) {
        let new_cost = value.len();

        // Remove any prior entry so total_bytes and LRU order stay consistent.
        self.remove(id);

        if self.cost_limit == 0 || new_cost > self.cost_limit {
            return;
        }

        while self.total_bytes.saturating_add(new_cost) > self.cost_limit {
            let Some(oldest_id) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest_id) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.len());
            }
        }

        self.total_bytes = self.total_bytes.saturating_add(new_cost);
        self.entries.insert(id, value);
        self.order.push_back(id);
    }

    fn remove(&mut self, id: i64) {
        if let Some(removed) = self.entries.remove(&id) {
            self.total_bytes = self.total_bytes.saturating_sub(removed.len());
            if let Some(pos) = self.order.iter().position(|&k| k == id) {
                self.order.remove(pos);
            }
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.total_bytes = 0;
    }

    fn touch(&mut self, id: i64) {
        if let Some(pos) = self.order.iter().position(|&k| k == id) {
            self.order.remove(pos);
            self.order.push_back(id);
        }
    }
}

struct CacheInner {
    album_title_cache: BoundedNameCache,
    album_artist_cache: BoundedNameCache,
    artist_name_cache: BoundedNameCache,
    genre_name_cache: BoundedNameCache,
    cost_limit: usize,
    source: Arc<dyn VlcLibraryNameSource>,
}

impl CacheInner {
    fn new(cost_limit: usize, source: Arc<dyn VlcLibraryNameSource>) -> Self {
        Self {
            album_title_cache: BoundedNameCache::new(cost_limit),
            album_artist_cache: BoundedNameCache::new(cost_limit),
            artist_name_cache: BoundedNameCache::new(cost_limit),
            genre_name_cache: BoundedNameCache::new(cost_limit),
            cost_limit,
            source,
        }
    }
}

/// Pure-Rust port of `@interface VLCLibraryNameCache : NSObject`.
///
/// Caches album titles, album artists, artist names, and genre names keyed by
/// positive `i64` media library identifiers, enforcing a per-cache byte limit
/// ([`MAXIMUM_LIBRARY_NAME_CACHE_SIZE`] by default) and exposing granular as well
/// as full invalidation methods.
pub struct VlcLibraryNameCache {
    inner: Mutex<CacheInner>,
}

impl Default for VlcLibraryNameCache {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcLibraryNameCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stats = self.stats();
        f.debug_struct("VlcLibraryNameCache")
            .field("album_title_entries", &stats.album_title_entries)
            .field("album_artist_entries", &stats.album_artist_entries)
            .field("artist_name_entries", &stats.artist_name_entries)
            .field("genre_name_entries", &stats.genre_name_entries)
            .field("cost_limit_per_cache", &stats.cost_limit_per_cache)
            .finish()
    }
}

impl VlcLibraryNameCache {
    /// Returns the process-wide shared singleton cache, mirroring
    /// `+ (instancetype)sharedInstance`.
    pub fn shared_instance() -> &'static Self {
        static SHARED_INSTANCE: OnceLock<VlcLibraryNameCache> = OnceLock::new();
        SHARED_INSTANCE.get_or_init(Self::new)
    }

    /// Creates a new [`VlcLibraryNameCache`] with [`MAXIMUM_LIBRARY_NAME_CACHE_SIZE`]
    /// per sub-cache and an [`EmptyLibraryNameSource`].
    pub fn new() -> Self {
        Self::with_source_and_limit(
            Arc::new(EmptyLibraryNameSource),
            MAXIMUM_LIBRARY_NAME_CACHE_SIZE,
        )
    }

    /// Creates a new [`VlcLibraryNameCache`] backed by `source` and using the
    /// default [`MAXIMUM_LIBRARY_NAME_CACHE_SIZE`] per sub-cache.
    pub fn with_source(source: Arc<dyn VlcLibraryNameSource>) -> Self {
        Self::with_source_and_limit(source, MAXIMUM_LIBRARY_NAME_CACHE_SIZE)
    }

    /// Creates a new [`VlcLibraryNameCache`] with a custom per-cache byte limit.
    pub fn with_cost_limit(cost_limit: usize) -> Self {
        Self::with_source_and_limit(Arc::new(EmptyLibraryNameSource), cost_limit)
    }

    /// Creates a new [`VlcLibraryNameCache`] with a custom backing source and
    /// per-cache byte limit.
    pub fn with_source_and_limit(
        source: Arc<dyn VlcLibraryNameSource>,
        cost_limit: usize,
    ) -> Self {
        Self {
            inner: Mutex::new(CacheInner::new(cost_limit, source)),
        }
    }

    /// Replaces the backing [`VlcLibraryNameSource`] used on cache misses.
    pub fn set_source(&self, source: Arc<dyn VlcLibraryNameSource>) {
        let mut guard = self.lock_inner();
        guard.source = source;
    }

    /// Returns the cached or freshly resolved title for `album_id`, mirroring
    /// `- (nullable NSString *)albumTitleForID:(int64_t)albumID`.
    ///
    /// Returns `None` when `album_id <= 0` or when the album cannot be resolved.
    /// Resolving an album on a cache miss populates both the album title and
    /// album artist caches.
    pub fn album_title_for_id(&self, album_id: i64) -> Option<String> {
        if album_id <= 0 {
            return None;
        }

        let source = {
            let mut guard = self.lock_inner();
            if let Some(cached) = guard.album_title_cache.get(album_id) {
                return Some(cached);
            }
            Arc::clone(&guard.source)
        };

        let album = source.fetch_album(album_id)?;
        let title = album.title.clone();

        let mut guard = self.lock_inner();
        guard.album_title_cache.insert(album_id, album.title);
        guard.album_artist_cache.insert(album_id, album.artist);
        Some(title)
    }

    /// Returns the cached or freshly resolved artist for `album_id`, mirroring
    /// `- (nullable NSString *)albumArtistForID:(int64_t)albumID`.
    ///
    /// Returns `None` when `album_id <= 0` or when the album cannot be resolved.
    pub fn album_artist_for_id(&self, album_id: i64) -> Option<String> {
        if album_id <= 0 {
            return None;
        }

        {
            let mut guard = self.lock_inner();
            if let Some(cached) = guard.album_artist_cache.get(album_id) {
                return Some(cached);
            }
        }

        // Populates both album_title_cache and album_artist_cache on hit.
        let _ = self.album_title_for_id(album_id)?;

        let mut guard = self.lock_inner();
        guard.album_artist_cache.get(album_id)
    }

    /// Returns the cached or freshly resolved name for `artist_id`, mirroring
    /// `- (nullable NSString *)artistNameForID:(int64_t)artistID`.
    ///
    /// Returns `None` when `artist_id <= 0` or when the artist cannot be resolved.
    pub fn artist_name_for_id(&self, artist_id: i64) -> Option<String> {
        if artist_id <= 0 {
            return None;
        }

        let source = {
            let mut guard = self.lock_inner();
            if let Some(cached) = guard.artist_name_cache.get(artist_id) {
                return Some(cached);
            }
            Arc::clone(&guard.source)
        };

        let name = source.fetch_artist_name(artist_id)?;

        let mut guard = self.lock_inner();
        guard.artist_name_cache.insert(artist_id, name.clone());
        Some(name)
    }

    /// Returns the cached or freshly resolved name for `genre_id`, mirroring
    /// `- (nullable NSString *)genreNameForID:(int64_t)genreID`.
    ///
    /// Returns `None` when `genre_id <= 0` or when the genre cannot be resolved.
    pub fn genre_name_for_id(&self, genre_id: i64) -> Option<String> {
        if genre_id <= 0 {
            return None;
        }

        let source = {
            let mut guard = self.lock_inner();
            if let Some(cached) = guard.genre_name_cache.get(genre_id) {
                return Some(cached);
            }
            Arc::clone(&guard.source)
        };

        let name = source.fetch_genre_name(genre_id)?;

        let mut guard = self.lock_inner();
        guard.genre_name_cache.insert(genre_id, name.clone());
        Some(name)
    }

    /// Removes cached title and artist entries for `album_id`, mirroring
    /// `- (void)invalidateAlbumWithID:(int64_t)albumID`.
    pub fn invalidate_album_with_id(&self, album_id: i64) {
        let mut guard = self.lock_inner();
        guard.album_title_cache.remove(album_id);
        guard.album_artist_cache.remove(album_id);
    }

    /// Removes the cached name for `artist_id`, mirroring
    /// `- (void)invalidateArtistWithID:(int64_t)artistID`.
    pub fn invalidate_artist_with_id(&self, artist_id: i64) {
        let mut guard = self.lock_inner();
        guard.artist_name_cache.remove(artist_id);
    }

    /// Removes the cached name for `genre_id`, mirroring
    /// `- (void)invalidateGenreWithID:(int64_t)genreID`.
    pub fn invalidate_genre_with_id(&self, genre_id: i64) {
        let mut guard = self.lock_inner();
        guard.genre_name_cache.remove(genre_id);
    }

    /// Clears all cached album titles, album artists, artist names, and genre
    /// names, mirroring `- (void)invalidateAll`.
    pub fn invalidate_all(&self) {
        let mut guard = self.lock_inner();
        guard.album_title_cache.clear();
        guard.album_artist_cache.clear();
        guard.artist_name_cache.clear();
        guard.genre_name_cache.clear();
    }

    /// Manually seeds the album title and artist caches for a positive `album_id`.
    pub fn cache_album(
        &self,
        album_id: i64,
        title: impl Into<String>,
        artist: impl Into<String>,
    ) -> VlcResult<()> {
        validate_positive_id(album_id, "album_id")?;
        let mut guard = self.lock_inner();
        guard.album_title_cache.insert(album_id, title.into());
        guard.album_artist_cache.insert(album_id, artist.into());
        Ok(())
    }

    /// Manually seeds the artist name cache for a positive `artist_id`.
    pub fn cache_artist(&self, artist_id: i64, name: impl Into<String>) -> VlcResult<()> {
        validate_positive_id(artist_id, "artist_id")?;
        let mut guard = self.lock_inner();
        guard.artist_name_cache.insert(artist_id, name.into());
        Ok(())
    }

    /// Manually seeds the genre name cache for a positive `genre_id`.
    pub fn cache_genre(&self, genre_id: i64, name: impl Into<String>) -> VlcResult<()> {
        validate_positive_id(genre_id, "genre_id")?;
        let mut guard = self.lock_inner();
        guard.genre_name_cache.insert(genre_id, name.into());
        Ok(())
    }

    /// Returns a snapshot of entry counts and byte usage across all sub-caches.
    pub fn stats(&self) -> VlcLibraryNameCacheStats {
        let guard = self.lock_inner();
        VlcLibraryNameCacheStats {
            album_title_entries: guard.album_title_cache.entries.len(),
            album_title_bytes: guard.album_title_cache.total_bytes,
            album_artist_entries: guard.album_artist_cache.entries.len(),
            album_artist_bytes: guard.album_artist_cache.total_bytes,
            artist_name_entries: guard.artist_name_cache.entries.len(),
            artist_name_bytes: guard.artist_name_cache.total_bytes,
            genre_name_entries: guard.genre_name_cache.entries.len(),
            genre_name_bytes: guard.genre_name_cache.total_bytes,
            cost_limit_per_cache: guard.cost_limit,
        }
    }

    fn lock_inner(&self) -> std::sync::MutexGuard<'_, CacheInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn validate_positive_id(id: i64, label: &str) -> VlcResult<()> {
    if id <= 0 {
        return Err(VlcError::InvalidArg(format!(
            "{label} must be positive (got {id})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingSource {
        inner: InMemoryLibraryNameSource,
        album_fetches: AtomicUsize,
        artist_fetches: AtomicUsize,
        genre_fetches: AtomicUsize,
    }

    impl CountingSource {
        fn new(inner: InMemoryLibraryNameSource) -> Self {
            Self {
                inner,
                album_fetches: AtomicUsize::new(0),
                artist_fetches: AtomicUsize::new(0),
                genre_fetches: AtomicUsize::new(0),
            }
        }
    }

    impl VlcLibraryNameSource for CountingSource {
        fn fetch_album(&self, album_id: i64) -> Option<VlcLibraryAlbumInfo> {
            self.album_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.fetch_album(album_id)
        }

        fn fetch_artist_name(&self, artist_id: i64) -> Option<String> {
            self.artist_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.fetch_artist_name(artist_id)
        }

        fn fetch_genre_name(&self, genre_id: i64) -> Option<String> {
            self.genre_fetches.fetch_add(1, Ordering::Relaxed);
            self.inner.fetch_genre_name(genre_id)
        }
    }

    #[test]
    fn test_shared_instance_and_non_positive_ids() {
        let a = VlcLibraryNameCache::shared_instance();
        let b = VlcLibraryNameCache::shared_instance();
        assert!(std::ptr::eq(a, b));

        let cache = VlcLibraryNameCache::new();
        assert_eq!(cache.album_title_for_id(0), None);
        assert_eq!(cache.album_title_for_id(-42), None);
        assert_eq!(cache.album_artist_for_id(0), None);
        assert_eq!(cache.artist_name_for_id(-1), None);
        assert_eq!(cache.genre_name_for_id(0), None);
        assert!(matches!(
            cache.cache_album(0, "Title", "Artist"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_lookup_populates_caches_and_avoids_redundant_fetches() {
        let mut mem = InMemoryLibraryNameSource::new();
        mem.insert_album(10, VlcLibraryAlbumInfo::new("Kind of Blue", "Miles Davis"));
        mem.insert_artist(20, "Bill Evans");
        mem.insert_genre(30, "Jazz");

        let source = Arc::new(CountingSource::new(mem));
        let cache = VlcLibraryNameCache::with_source(Arc::clone(&source) as Arc<dyn VlcLibraryNameSource>);

        // Album title lookup populates both album title and album artist caches.
        assert_eq!(cache.album_title_for_id(10).as_deref(), Some("Kind of Blue"));
        assert_eq!(cache.album_artist_for_id(10).as_deref(), Some("Miles Davis"));
        assert_eq!(cache.album_title_for_id(10).as_deref(), Some("Kind of Blue"));
        assert_eq!(source.album_fetches.load(Ordering::Relaxed), 1);

        assert_eq!(cache.artist_name_for_id(20).as_deref(), Some("Bill Evans"));
        assert_eq!(cache.artist_name_for_id(20).as_deref(), Some("Bill Evans"));
        assert_eq!(source.artist_fetches.load(Ordering::Relaxed), 1);

        assert_eq!(cache.genre_name_for_id(30).as_deref(), Some("Jazz"));
        assert_eq!(cache.genre_name_for_id(30).as_deref(), Some("Jazz"));
        assert_eq!(source.genre_fetches.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_granular_and_full_invalidation() {
        let mut mem = InMemoryLibraryNameSource::new();
        mem.insert_album(1, VlcLibraryAlbumInfo::new("Album A", "Artist A"));
        mem.insert_artist(2, "Artist B");
        mem.insert_genre(3, "Electronic");

        let source = Arc::new(CountingSource::new(mem));
        let cache = VlcLibraryNameCache::with_source(Arc::clone(&source) as Arc<dyn VlcLibraryNameSource>);

        assert_eq!(cache.album_artist_for_id(1).as_deref(), Some("Artist A"));
        assert_eq!(cache.artist_name_for_id(2).as_deref(), Some("Artist B"));
        assert_eq!(cache.genre_name_for_id(3).as_deref(), Some("Electronic"));

        cache.invalidate_album_with_id(1);
        let stats = cache.stats();
        assert_eq!(stats.album_title_entries, 0);
        assert_eq!(stats.album_artist_entries, 0);
        assert_eq!(stats.artist_name_entries, 1);
        assert_eq!(stats.genre_name_entries, 1);

        // Next album lookup hits the source again.
        assert_eq!(cache.album_title_for_id(1).as_deref(), Some("Album A"));
        assert_eq!(source.album_fetches.load(Ordering::Relaxed), 2);

        cache.invalidate_artist_with_id(2);
        cache.invalidate_genre_with_id(3);
        assert_eq!(cache.stats().artist_name_entries, 0);
        assert_eq!(cache.stats().genre_name_entries, 0);

        cache.invalidate_all();
        let cleared = cache.stats();
        assert_eq!(cleared.album_title_entries, 0);
        assert_eq!(cleared.album_artist_entries, 0);
        assert_eq!(cleared.artist_name_entries, 0);
        assert_eq!(cleared.genre_name_entries, 0);
    }

    #[test]
    fn test_cost_limit_evicts_least_recently_used_entries() {
        let cache = VlcLibraryNameCache::with_cost_limit(10);
        cache.cache_artist(1, "Alpha").expect("valid id"); // 5 bytes
        cache.cache_artist(2, "Bravo").expect("valid id"); // 5 bytes -> total 10
        assert_eq!(cache.stats().artist_name_entries, 2);
        assert_eq!(cache.stats().artist_name_bytes, 10);

        // Touch id 1 so id 2 becomes least recently used.
        assert_eq!(cache.artist_name_for_id(1).as_deref(), Some("Alpha"));

        // Inserting 5 more bytes evicts id 2, retaining id 1 and id 3.
        cache.cache_artist(3, "Delta").expect("valid id");
        assert_eq!(cache.stats().artist_name_entries, 2);
        assert_eq!(cache.stats().artist_name_bytes, 10);
        assert_eq!(cache.artist_name_for_id(1).as_deref(), Some("Alpha"));
        assert_eq!(cache.artist_name_for_id(2), None);
        assert_eq!(cache.artist_name_for_id(3).as_deref(), Some("Delta"));
    }
}
