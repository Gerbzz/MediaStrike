//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchProvider.h`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/gui/macosx/library/search-library/VLCLibrarySearchProvider.h`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (matching upstream header provenance; project crate also accommodates LGPL-2.1-or-later core bindings)
//!
//! Defines the macOS library search provider abstraction (`VLCLibrarySearchProvider`),
//! its results-updated notification identifier, query parameter bindings (`vlc_ml_query_params_t`),
//! media-library item protocol trait (`VLCMediaLibraryItemProtocol`), and the fetch callback
//! type (`VLCLibrarySearchProviderFetchBlock`).

use crate::prelude::*;
use std::fmt;
use std::sync::Arc;

/// Notification name posted when a search provider updates or clears its results
/// (`VLCLibrarySearchProviderResultsUpdated`).
pub const VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED: &str =
    "VLCLibrarySearchProviderResultsUpdated";

/// Sorting criteria mirroring upstream `vlc_ml_sorting_criteria_t` in `vlc_media_library.h`.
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
    FileName,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// Generic parameter set for media library queries mirroring `vlc_ml_query_params_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    /// Search pattern (`psz_pattern`).
    pub pattern: Option<String>,
    /// Maximum number of results (`i_nbResults`, 0 = unlimited).
    pub nb_results: u32,
    /// Pagination offset (`i_offset`).
    pub offset: u32,
    /// Sort criterion (`i_sort`).
    pub sort: VlcMlSortingCriteria,
    /// Descending sort order (`b_desc`).
    pub desc: bool,
    /// Restrict results to favorites (`b_favorite_only`).
    pub favorite_only: bool,
    /// Restrict results to public items (`b_public_only`).
    pub public_only: bool,
}

impl VlcMlQueryParams {
    /// Creates default query parameters equivalent to `vlc_ml_query_params_create()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates query parameters initialized with a search pattern (`psz_pattern`).
    pub fn with_pattern(pattern: impl Into<String>) -> Self {
        Self {
            pattern: Some(pattern.into()),
            ..Self::default()
        }
    }
}

/// Protocol/trait mirroring Objective-C `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol: Send + Sync + fmt::Debug {
    /// Unique identifier of the media library entity.
    fn library_id(&self) -> i64;

    /// Primary display title / label of the media library entity.
    fn display_string(&self) -> &str;

    /// Optional duration of the media item, when applicable.
    fn duration(&self) -> VlcTick {
        VLC_TICK_INVALID
    }
}

/// Concrete media-library item value implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub id: i64,
    pub display_title: String,
    pub duration: VlcTick,
}

impl VlcMediaLibraryItem {
    /// Creates a new media library item record.
    pub fn new(id: i64, display_title: impl Into<String>) -> Self {
        Self {
            id,
            display_title: display_title.into(),
            duration: VLC_TICK_INVALID,
        }
    }

    /// Attaches a media duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.id
    }

    fn display_string(&self) -> &str {
        &self.display_title
    }

    fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Platform-independent descriptor for the `NSImage *` display icon on a search provider.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySearchImage {
    /// SF Symbol name used on macOS 11+ (e.g., `"film.stack"`, `"music.note"`).
    pub symbol_name: Option<String>,
    /// Fallback template/sidebar image asset name for older macOS releases.
    pub fallback_name: String,
    /// Whether the fallback image is treated as a template image.
    pub is_template: bool,
}

impl VlcLibrarySearchImage {
    /// Mirrors `+[VLCLibrarySearchProvider imageWithSymbolName:fallbackImage:]`.
    pub fn with_symbol(
        symbol_name: impl Into<String>,
        fallback_name: impl Into<String>,
    ) -> Self {
        Self {
            symbol_name: Some(symbol_name.into()),
            fallback_name: fallback_name.into(),
            is_template: true,
        }
    }

    /// Creates a search image descriptor from an explicit asset name only.
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            symbol_name: None,
            fallback_name: name.into(),
            is_template: true,
        }
    }
}

/// Callback type mirroring `VLCLibrarySearchProviderFetchBlock`:
/// ```objc
/// typedef NSArray<id<VLCMediaLibraryItemProtocol>> * _Nonnull
///     (^VLCLibrarySearchProviderFetchBlock)(const vlc_ml_query_params_t * _Nonnull params);
/// ```
pub type VlcLibrarySearchProviderFetchBlock =
    Arc<dyn Fn(&VlcMlQueryParams) -> Vec<Arc<dyn VlcMediaLibraryItemProtocol>> + Send + Sync>;

/// Notification observer callback invoked when [`VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED`] fires.
pub type VlcLibrarySearchResultsObserver = Arc<dyn Fn(&str, &str, usize) + Send + Sync>;

/// Pure-Rust representation of `VLCLibrarySearchProvider`.
pub struct VlcLibrarySearchProvider {
    display_title: String,
    display_image: VlcLibrarySearchImage,
    results: Vec<Arc<dyn VlcMediaLibraryItemProtocol>>,
    fetch_block: VlcLibrarySearchProviderFetchBlock,
    search_generation: u64,
    notification_count: u64,
    observer: Option<VlcLibrarySearchResultsObserver>,
}

impl fmt::Debug for VlcLibrarySearchProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibrarySearchProvider")
            .field("display_title", &self.display_title)
            .field("display_image", &self.display_image)
            .field("results_len", &self.results.len())
            .field("search_generation", &self.search_generation)
            .field("notification_count", &self.notification_count)
            .finish()
    }
}

impl VlcLibrarySearchProvider {
    /// Mirrors `-[VLCLibrarySearchProvider initWithDisplayTitle:displayImage:fetchBlock:]`.
    pub fn new(
        display_title: impl Into<String>,
        display_image: VlcLibrarySearchImage,
        fetch_block: VlcLibrarySearchProviderFetchBlock,
    ) -> Self {
        Self {
            display_title: display_title.into(),
            display_image,
            results: Vec::new(),
            fetch_block,
            search_generation: 0,
            notification_count: 0,
            observer: None,
        }
    }

    /// Convenience constructor accepting any thread-safe closure directly.
    pub fn from_fn<F>(
        display_title: impl Into<String>,
        display_image: VlcLibrarySearchImage,
        fetch_fn: F,
    ) -> Self
    where
        F: Fn(&VlcMlQueryParams) -> Vec<Arc<dyn VlcMediaLibraryItemProtocol>>
            + Send
            + Sync
            + 'static,
    {
        Self::new(display_title, display_image, Arc::new(fetch_fn))
    }

    /// `@property (readonly) NSString *displayTitle;`
    pub fn display_title(&self) -> &str {
        &self.display_title
    }

    /// `@property (readonly) NSImage *displayImage;`
    pub fn display_image(&self) -> &VlcLibrarySearchImage {
        &self.display_image
    }

    /// `@property (readonly) NSArray<id<VLCMediaLibraryItemProtocol>> *results;`
    pub fn results(&self) -> &[Arc<dyn VlcMediaLibraryItemProtocol>] {
        &self.results
    }

    /// Returns the monotonically increasing search generation used to discard stale queries.
    pub fn search_generation(&self) -> u64 {
        self.search_generation
    }

    /// Returns how many times [`VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED`] has been posted.
    pub fn notification_count(&self) -> u64 {
        self.notification_count
    }

    /// Registers an observer notified with `(notification_name, display_title, result_count)`
    /// whenever results are updated or cleared.
    pub fn set_results_observer(&mut self, observer: Option<VlcLibrarySearchResultsObserver>) {
        self.observer = observer;
    }

    fn post_results_updated(&mut self) {
        self.notification_count = self.notification_count.saturating_add(1);
        if let Some(observer) = &self.observer {
            observer(
                VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED,
                &self.display_title,
                self.results.len(),
            );
        }
    }

    fn empty_fetch_block() -> VlcLibrarySearchProviderFetchBlock {
        Arc::new(|_| Vec::new())
    }

    fn audio_item_providers() -> Vec<Self> {
        vec![
            Self::new(
                "Audio",
                VlcLibrarySearchImage::with_symbol("music.note", "VLCSidebarMusicImage"),
                Self::empty_fetch_block(),
            ),
            Self::new(
                "Albums",
                VlcLibrarySearchImage::with_symbol("square.stack", "VLCSidebarMusicImage"),
                Self::empty_fetch_block(),
            ),
            Self::new(
                "Artists",
                VlcLibrarySearchImage::with_symbol("music.mic", "VLCSidebarMusicImage"),
                Self::empty_fetch_block(),
            ),
            Self::new(
                "Genres",
                VlcLibrarySearchImage::with_symbol("guitars", "VLCSidebarMusicImage"),
                Self::empty_fetch_block(),
            ),
        ]
    }

    fn playlist_provider() -> Self {
        Self::new(
            "Playlists",
            VlcLibrarySearchImage::with_symbol("list.triangle", "NSImageNameListViewTemplate"),
            Self::empty_fetch_block(),
        )
    }

    /// Mirrors `+ (NSArray<VLCLibrarySearchProvider *> *)defaultProviders;`:
    /// Videos, Audio, Albums, Artists, Genres, Playlists.
    pub fn default_providers() -> Vec<Self> {
        let video_provider = Self::new(
            "Videos",
            VlcLibrarySearchImage::with_symbol("film.stack", "VLCSidebarMovieImage"),
            Self::empty_fetch_block(),
        );
        let mut providers = Vec::with_capacity(6);
        providers.push(video_provider);
        providers.extend(Self::audio_item_providers());
        providers.push(Self::playlist_provider());
        providers
    }

    /// Mirrors `+ (NSArray<VLCLibrarySearchProvider *> *)audioProviders;`:
    /// Audio, Albums, Artists, Genres, Playlists.
    pub fn audio_providers() -> Vec<Self> {
        let mut providers = Self::audio_item_providers();
        providers.push(Self::playlist_provider());
        providers
    }

    /// Begins a search generation for `query` and returns `(generation, params)` without mutating
    /// `results` yet, allowing asynchronous callers to apply results via
    /// [`Self::apply_search_results`].
    ///
    /// Returns `Ok(None)` if `query` is empty (after clearing the current search).
    pub fn prepare_search(&mut self, query: &str) -> VlcResult<Option<(u64, VlcMlQueryParams)>> {
        if query.is_empty() {
            self.clear_search();
            return Ok(None);
        }
        self.search_generation = self.search_generation.saturating_add(1);
        let params = VlcMlQueryParams::with_pattern(query);
        Ok(Some((self.search_generation, params)))
    }

    /// Applies results fetched for `generation`. Returns `Ok(true)` if the generation matched
    /// and results were committed, or `Ok(false)` if superseded by a newer search or `clear_search`.
    pub fn apply_search_results(
        &mut self,
        generation: u64,
        results: Vec<Arc<dyn VlcMediaLibraryItemProtocol>>,
    ) -> VlcResult<bool> {
        if generation != self.search_generation {
            return Ok(false);
        }
        self.results = results;
        self.post_results_updated();
        Ok(true)
    }

    /// Mirrors `-[VLCLibrarySearchProvider searchForString:]`.
    ///
    /// Empty strings clear existing results immediately. Non-empty strings invoke the
    /// configured `fetch_block` with `VlcMlQueryParams::with_pattern(query)`, store the
    /// returned items, and post [`VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED`].
    pub fn search_for_string(&mut self, query: &str) {
        if let Ok(Some((generation, params))) = self.prepare_search(query) {
            let fetched = (self.fetch_block)(&params);
            let _ = self.apply_search_results(generation, fetched);
        }
    }

    /// Mirrors `-[VLCLibrarySearchProvider clearSearch]`.
    ///
    /// Advances the search generation (invalidating any in-flight query), empties `results`,
    /// and posts [`VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED`].
    pub fn clear_search(&mut self) {
        self.search_generation = self.search_generation.saturating_add(1);
        self.results.clear();
        self.post_results_updated();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn default_and_audio_providers_match_upstream_sets() {
        let default_providers = VlcLibrarySearchProvider::default_providers();
        let default_titles: Vec<&str> = default_providers
            .iter()
            .map(|p| p.display_title())
            .collect();
        assert_eq!(
            default_titles,
            vec!["Videos", "Audio", "Albums", "Artists", "Genres", "Playlists"]
        );

        let audio_providers = VlcLibrarySearchProvider::audio_providers();
        let audio_titles: Vec<&str> = audio_providers
            .iter()
            .map(|p| p.display_title())
            .collect();
        assert_eq!(
            audio_titles,
            vec!["Audio", "Albums", "Artists", "Genres", "Playlists"]
        );
    }

    #[test]
    fn search_for_string_and_clear_search_update_results_and_notifications() {
        let events: Arc<Mutex<Vec<(String, String, usize)>>> = Arc::new(Mutex::new(Vec::new()));
        let events_clone = Arc::clone(&events);

        let mut provider = VlcLibrarySearchProvider::from_fn(
            "Videos",
            VlcLibrarySearchImage::with_symbol("film.stack", "VLCSidebarMovieImage"),
            |params| {
                let pattern = params.pattern.as_deref().unwrap_or("");
                if pattern.eq_ignore_ascii_case("bbb") {
                    vec![Arc::new(
                        VlcMediaLibraryItem::new(42, "Big Buck Bunny")
                            .with_duration(vlc_tick_from_sec(596)),
                    )]
                } else {
                    Vec::new()
                }
            },
        );
        provider.set_results_observer(Some(Arc::new(move |notif, title, count| {
            if let Ok(mut guard) = events_clone.lock() {
                guard.push((notif.to_string(), title.to_string(), count));
            }
        })));

        provider.search_for_string("bbb");
        assert_eq!(provider.results().len(), 1);
        assert_eq!(provider.results()[0].library_id(), 42);
        assert_eq!(provider.results()[0].display_string(), "Big Buck Bunny");
        assert_eq!(provider.results()[0].duration(), vlc_tick_from_sec(596));
        assert_eq!(provider.notification_count(), 1);

        // Empty query delegates to clear_search.
        provider.search_for_string("");
        assert!(provider.results().is_empty());
        assert_eq!(provider.notification_count(), 2);

        let recorded = events.lock().expect("mutex should not be poisoned");
        assert_eq!(
            *recorded,
            vec![
                (
                    VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED.to_string(),
                    "Videos".to_string(),
                    1
                ),
                (
                    VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED.to_string(),
                    "Videos".to_string(),
                    0
                ),
            ]
        );
    }

    #[test]
    fn stale_generation_results_are_discarded() {
        let mut provider = VlcLibrarySearchProvider::from_fn(
            "Audio",
            VlcLibrarySearchImage::named("VLCSidebarMusicImage"),
            |_| Vec::new(),
        );

        let (gen1, params1) = provider
            .prepare_search("first")
            .expect("prepare_search succeeds")
            .expect("non-empty query yields generation");
        assert_eq!(params1.pattern.as_deref(), Some("first"));

        // Newer search supersedes gen1.
        let (gen2, _) = provider
            .prepare_search("second")
            .expect("prepare_search succeeds")
            .expect("non-empty query yields generation");
        assert!(gen2 > gen1);

        let committed_stale = provider
            .apply_search_results(gen1, vec![Arc::new(VlcMediaLibraryItem::new(1, "Stale"))])
            .expect("apply_search_results succeeds");
        assert!(!committed_stale);
        assert!(provider.results().is_empty());
        assert_eq!(provider.notification_count(), 0);

        let committed_fresh = provider
            .apply_search_results(gen2, vec![Arc::new(VlcMediaLibraryItem::new(2, "Fresh"))])
            .expect("apply_search_results succeeds");
        assert!(committed_fresh);
        assert_eq!(provider.results().len(), 1);
        assert_eq!(provider.results()[0].display_string(), "Fresh");
        assert_eq!(provider.notification_count(), 1);

        // clear_search invalidates any pending generation as well.
        provider.clear_search();
        let committed_after_clear = provider
            .apply_search_results(gen2, vec![Arc::new(VlcMediaLibraryItem::new(3, "Late"))])
            .expect("apply_search_results succeeds");
        assert!(!committed_after_clear);
        assert!(provider.results().is_empty());
    }
}
