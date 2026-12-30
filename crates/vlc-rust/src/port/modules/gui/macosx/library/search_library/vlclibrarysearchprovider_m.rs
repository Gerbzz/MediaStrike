//! Pure-Rust port of `modules/gui/macosx/library/search-library/VLCLibrarySearchProvider.m`
//! (and its paired interface `VLCLibrarySearchProvider.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Path: `modules/gui/macosx/library/search-library/VLCLibrarySearchProvider.m`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later)

use std::fmt;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Notification name posted whenever a search provider updates or clears its results.
///
/// Mirrors `VLCLibrarySearchProviderResultsUpdated`.
pub const VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED: &str =
    "VLCLibrarySearchProviderResultsUpdated";

/// Fallback image identifier used for audio category providers (`NSImage.VLCSidebarMusicImage`).
pub const VLC_SIDEBAR_MUSIC_IMAGE: &str = "VLCSidebarMusicImage";

/// Fallback image identifier used for video category providers (`NSImage.VLCSidebarMovieImage`).
pub const VLC_SIDEBAR_MOVIE_IMAGE: &str = "VLCSidebarMovieImage";

/// Fallback image identifier used for playlist providers (`NSImageNameListViewTemplate`).
pub const NS_IMAGE_NAME_LIST_VIEW_TEMPLATE: &str = "NSListViewTemplate";

/// Display icon metadata representing `NSImage` in `VLCLibrarySearchProvider`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryDisplayImage {
    pub name: String,
    pub accessibility_description: Option<String>,
    pub is_system_symbol: bool,
    pub is_template: bool,
}

impl VlcLibraryDisplayImage {
    /// Creates a named fallback image (non-symbol, template off by default).
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            accessibility_description: None,
            is_system_symbol: false,
            is_template: false,
        }
    }

    /// Creates a system SF Symbol image with an accessibility description.
    pub fn system_symbol(symbol_name: impl Into<String>) -> Self {
        let symbol = symbol_name.into();
        Self {
            accessibility_description: Some(symbol.clone()),
            name: symbol,
            is_system_symbol: true,
            is_template: false,
        }
    }
}

/// Playlist filter type matching `vlc_ml_playlist_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    #[default]
    All,
    AudioOnly,
    VideoOnly,
}

/// Query parameters passed to VLC media library list functions (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub desc: bool,
}

impl VlcMlQueryParams {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_pattern(pattern: impl Into<String>) -> Self {
        Self {
            pattern: Some(pattern.into()),
            ..Self::default()
        }
    }
}

/// Category of media library item returned by search providers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaLibraryItemKind {
    Media,
    Album,
    Artist,
    Genre,
    Playlist,
}

/// Trait mirroring `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol: Send + Sync {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn item_kind(&self) -> VlcMediaLibraryItemKind;
}

/// Concrete media library item returned from `fetchList` / `fetchMediaList` / `FETCH_TYPED_LIST`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    pub id: i64,
    pub kind: VlcMediaLibraryItemKind,
    pub display_string: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryItem {
    pub fn new(id: i64, kind: VlcMediaLibraryItemKind, display_string: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            display_string: display_string.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    pub fn with_meta(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.meta.set(key, value);
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        self.kind
    }
}

/// Abstract media library backend corresponding to `vlc_medialibrary_t`.
pub trait VlcMediaLibrary: Send + Sync {
    fn list_audio_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem>;
    fn list_video_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem>;
    fn list_albums(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem>;
    fn list_artists(&self, params: &VlcMlQueryParams, include_all: bool)
        -> Vec<VlcMediaLibraryItem>;
    fn list_genres(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem>;
    fn list_playlists(
        &self,
        params: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<VlcMediaLibraryItem>;
}

/// In-memory media library implementation supporting case-insensitive pattern filtering.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    pub audio_media: Vec<VlcMediaLibraryItem>,
    pub video_media: Vec<VlcMediaLibraryItem>,
    pub albums: Vec<VlcMediaLibraryItem>,
    pub artists: Vec<VlcMediaLibraryItem>,
    pub primary_artists: Vec<VlcMediaLibraryItem>,
    pub genres: Vec<VlcMediaLibraryItem>,
    pub playlists: Vec<VlcMediaLibraryItem>,
    pub audio_playlists: Vec<VlcMediaLibraryItem>,
    pub video_playlists: Vec<VlcMediaLibraryItem>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }

    fn filter_items(
        items: &[VlcMediaLibraryItem],
        params: &VlcMlQueryParams,
    ) -> Vec<VlcMediaLibraryItem> {
        let pattern = params
            .pattern
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);

        let mut filtered: Vec<VlcMediaLibraryItem> = items
            .iter()
            .filter(|item| match &pattern {
                None => true,
                Some(needle) => item.display_string.to_lowercase().contains(needle),
            })
            .skip(params.offset as usize)
            .cloned()
            .collect();

        if params.desc {
            filtered.reverse();
        }
        if params.nb_results > 0 {
            filtered.truncate(params.nb_results as usize);
        }
        filtered
    }
}

impl VlcMediaLibrary for InMemoryMediaLibrary {
    fn list_audio_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem> {
        Self::filter_items(&self.audio_media, params)
    }

    fn list_video_media(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem> {
        Self::filter_items(&self.video_media, params)
    }

    fn list_albums(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem> {
        Self::filter_items(&self.albums, params)
    }

    fn list_artists(
        &self,
        params: &VlcMlQueryParams,
        include_all: bool,
    ) -> Vec<VlcMediaLibraryItem> {
        let source = if include_all || self.primary_artists.is_empty() {
            &self.artists
        } else {
            &self.primary_artists
        };
        Self::filter_items(source, params)
    }

    fn list_genres(&self, params: &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem> {
        Self::filter_items(&self.genres, params)
    }

    fn list_playlists(
        &self,
        params: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<VlcMediaLibraryItem> {
        let source = match playlist_type {
            VlcMlPlaylistType::All => &self.playlists,
            VlcMlPlaylistType::AudioOnly => &self.audio_playlists,
            VlcMlPlaylistType::VideoOnly => &self.video_playlists,
        };
        Self::filter_items(source, params)
    }
}

/// Builds an immutable `Vec` of media library items by querying `item_at_index` for `0..count`.
///
/// Mirrors static `fetchList` in `VLCLibrarySearchProvider.m`.
pub fn fetch_list<F>(count: usize, mut item_at_index: F) -> Vec<VlcMediaLibraryItem>
where
    F: FnMut(usize) -> Option<VlcMediaLibraryItem>,
{
    let mut items = Vec::with_capacity(count);
    for i in 0..count {
        if let Some(item) = item_at_index(i) {
            items.push(item);
        }
    }
    items
}

/// Fetches a media list from `media_library` using `fetch_func`, returning empty if unavailable.
///
/// Mirrors static `fetchMediaList` in `VLCLibrarySearchProvider.m`.
pub fn fetch_media_list<F>(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
    fetch_func: F,
) -> Vec<VlcMediaLibraryItem>
where
    F: FnOnce(&dyn VlcMediaLibrary, &VlcMlQueryParams) -> Vec<VlcMediaLibraryItem>,
{
    match media_library {
        Some(ml) => fetch_func(ml, params),
        None => Vec::new(),
    }
}

/// Mirrors `FETCH_TYPED_LIST(fetchAlbums, album, Album, vlc_ml_list_albums(p_ml, params))`.
pub fn fetch_albums(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
) -> Vec<VlcMediaLibraryItem> {
    let Some(ml) = media_library else {
        return Vec::new();
    };
    let items = ml.list_albums(params);
    fetch_list(items.len(), |i| items.get(i).cloned())
}

/// Mirrors `FETCH_TYPED_LIST(fetchArtists, artist, Artist, vlc_ml_list_artists(p_ml, params, false))`.
pub fn fetch_artists(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
) -> Vec<VlcMediaLibraryItem> {
    let Some(ml) = media_library else {
        return Vec::new();
    };
    let items = ml.list_artists(params, false);
    fetch_list(items.len(), |i| items.get(i).cloned())
}

/// Mirrors `FETCH_TYPED_LIST(fetchGenres, genre, Genre, vlc_ml_list_genres(p_ml, params))`.
pub fn fetch_genres(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
) -> Vec<VlcMediaLibraryItem> {
    let Some(ml) = media_library else {
        return Vec::new();
    };
    let items = ml.list_genres(params);
    fetch_list(items.len(), |i| items.get(i).cloned())
}

/// Mirrors `FETCH_TYPED_LIST(fetchPlaylists, playlist, Playlist, vlc_ml_list_playlists(p_ml, params, VLC_ML_PLAYLIST_TYPE_ALL))`.
pub fn fetch_playlists(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
) -> Vec<VlcMediaLibraryItem> {
    let Some(ml) = media_library else {
        return Vec::new();
    };
    let items = ml.list_playlists(params, VlcMlPlaylistType::All);
    fetch_list(items.len(), |i| items.get(i).cloned())
}

/// Mirrors `FETCH_TYPED_LIST(fetchAudioPlaylists, playlist, Playlist, vlc_ml_list_playlists(p_ml, params, VLC_ML_PLAYLIST_TYPE_AUDIO_ONLY))`.
pub fn fetch_audio_playlists(
    media_library: Option<&dyn VlcMediaLibrary>,
    params: &VlcMlQueryParams,
) -> Vec<VlcMediaLibraryItem> {
    let Some(ml) = media_library else {
        return Vec::new();
    };
    let items = ml.list_playlists(params, VlcMlPlaylistType::AudioOnly);
    fetch_list(items.len(), |i| items.get(i).cloned())
}

/// Fetch callback type mirroring `VLCLibrarySearchProviderFetchBlock`.
pub type VlcLibrarySearchProviderFetchBlock =
    Arc<dyn Fn(&VlcMlQueryParams) -> Vec<VlcMediaLibraryItem> + Send + Sync>;

/// Observer callback invoked when `VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED` is posted.
pub type SearchResultsNotificationObserver =
    Arc<dyn Fn(&str, &str, &[VlcMediaLibraryItem]) + Send + Sync>;

/// Captured background search job with generation token for stale-result cancellation.
#[derive(Clone)]
pub struct PendingLibrarySearch {
    pub generation: u64,
    pub params: VlcMlQueryParams,
    fetch_block: VlcLibrarySearchProviderFetchBlock,
}

impl PendingLibrarySearch {
    /// Executes the captured fetch block off the main thread.
    pub fn execute(&self) -> Vec<VlcMediaLibraryItem> {
        (self.fetch_block)(&self.params)
    }
}

impl fmt::Debug for PendingLibrarySearch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingLibrarySearch")
            .field("generation", &self.generation)
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

/// Search provider for a specific VLC media library section (`VLCLibrarySearchProvider`).
pub struct VlcLibrarySearchProvider {
    display_title: String,
    display_image: VlcLibraryDisplayImage,
    results: Vec<VlcMediaLibraryItem>,
    fetch_block: VlcLibrarySearchProviderFetchBlock,
    search_generation: u64,
    observers: Vec<SearchResultsNotificationObserver>,
    notification_count: u64,
}

impl fmt::Debug for VlcLibrarySearchProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibrarySearchProvider")
            .field("display_title", &self.display_title)
            .field("display_image", &self.display_image)
            .field("results_len", &self.results.len())
            .field("search_generation", &self.search_generation)
            .field("notification_count", &self.notification_count)
            .finish_non_exhaustive()
    }
}

impl VlcLibrarySearchProvider {
    /// Initializes a search provider with a display title, icon, and fetch block.
    ///
    /// Mirrors `initWithDisplayTitle:displayImage:fetchBlock:`.
    pub fn new(
        display_title: impl Into<String>,
        display_image: VlcLibraryDisplayImage,
        fetch_block: VlcLibrarySearchProviderFetchBlock,
    ) -> Self {
        Self {
            display_title: display_title.into(),
            display_image,
            results: Vec::new(),
            fetch_block,
            search_generation: 0,
            observers: Vec::new(),
            notification_count: 0,
        }
    }

    pub fn display_title(&self) -> &str {
        &self.display_title
    }

    pub fn display_image(&self) -> &VlcLibraryDisplayImage {
        &self.display_image
    }

    pub fn results(&self) -> &[VlcMediaLibraryItem] {
        &self.results
    }

    pub fn search_generation(&self) -> u64 {
        self.search_generation
    }

    pub fn notification_count(&self) -> u64 {
        self.notification_count
    }

    /// Registers an observer invoked when `VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED` fires.
    pub fn add_results_observer(&mut self, observer: SearchResultsNotificationObserver) {
        self.observers.push(observer);
    }

    /// Resolves a system symbol image on macOS 11+ or marks `fallback_image` as a template image.
    ///
    /// Mirrors `+imageWithSymbolName:fallbackImage:`.
    pub fn image_with_symbol_name(
        symbol_name: &str,
        fallback_image: VlcLibraryDisplayImage,
    ) -> VlcLibraryDisplayImage {
        Self::image_with_symbol_name_with_availability(symbol_name, fallback_image, true)
    }

    /// Explicit availability variant of [`Self::image_with_symbol_name`] for testing pre-macOS 11 fallback.
    pub fn image_with_symbol_name_with_availability(
        symbol_name: &str,
        mut fallback_image: VlcLibraryDisplayImage,
        macos_11_or_later: bool,
    ) -> VlcLibraryDisplayImage {
        if macos_11_or_later {
            VlcLibraryDisplayImage::system_symbol(symbol_name)
        } else {
            fallback_image.is_template = true;
            fallback_image
        }
    }

    /// Creates the standard audio category search providers (`Audio`, `Albums`, `Artists`, `Genres`).
    ///
    /// Mirrors `+audioItemProviders`.
    pub fn audio_item_providers(media_library: Option<Arc<dyn VlcMediaLibrary>>) -> Vec<Self> {
        let ml_audio = media_library.clone();
        let ml_albums = media_library.clone();
        let ml_artists = media_library.clone();
        let ml_genres = media_library;

        vec![
            Self::new(
                "Audio",
                Self::image_with_symbol_name(
                    "music.note",
                    VlcLibraryDisplayImage::named(VLC_SIDEBAR_MUSIC_IMAGE),
                ),
                Arc::new(move |params| {
                    fetch_media_list(ml_audio.as_deref(), params, |ml, p| ml.list_audio_media(p))
                }),
            ),
            Self::new(
                "Albums",
                Self::image_with_symbol_name(
                    "square.stack",
                    VlcLibraryDisplayImage::named(VLC_SIDEBAR_MUSIC_IMAGE),
                ),
                Arc::new(move |params| fetch_albums(ml_albums.as_deref(), params)),
            ),
            Self::new(
                "Artists",
                Self::image_with_symbol_name(
                    "music.mic",
                    VlcLibraryDisplayImage::named(VLC_SIDEBAR_MUSIC_IMAGE),
                ),
                Arc::new(move |params| fetch_artists(ml_artists.as_deref(), params)),
            ),
            Self::new(
                "Genres",
                Self::image_with_symbol_name(
                    "guitars",
                    VlcLibraryDisplayImage::named(VLC_SIDEBAR_MUSIC_IMAGE),
                ),
                Arc::new(move |params| fetch_genres(ml_genres.as_deref(), params)),
            ),
        ]
    }

    /// Creates a playlist search provider backed by `fetch_block`.
    ///
    /// Mirrors `+playlistProviderWithFetchBlock:`.
    pub fn playlist_provider_with_fetch_block(
        fetch_block: VlcLibrarySearchProviderFetchBlock,
    ) -> Self {
        Self::new(
            "Playlists",
            Self::image_with_symbol_name(
                "list.triangle",
                VlcLibraryDisplayImage::named(NS_IMAGE_NAME_LIST_VIEW_TEMPLATE),
            ),
            fetch_block,
        )
    }

    /// Creates the default provider list (`Videos`, `Audio`, `Albums`, `Artists`, `Genres`, `Playlists`).
    ///
    /// Mirrors `+defaultProviders`.
    pub fn default_providers(media_library: Option<Arc<dyn VlcMediaLibrary>>) -> Vec<Self> {
        let ml_video = media_library.clone();
        let ml_playlists = media_library.clone();

        let video_provider = Self::new(
            "Videos",
            Self::image_with_symbol_name(
                "film.stack",
                VlcLibraryDisplayImage::named(VLC_SIDEBAR_MOVIE_IMAGE),
            ),
            Arc::new(move |params| {
                fetch_media_list(ml_video.as_deref(), params, |ml, p| ml.list_video_media(p))
            }),
        );

        let playlist_provider = Self::playlist_provider_with_fetch_block(Arc::new(move |params| {
            fetch_playlists(ml_playlists.as_deref(), params)
        }));

        let mut providers = vec![video_provider];
        providers.extend(Self::audio_item_providers(media_library));
        providers.push(playlist_provider);
        providers
    }

    /// Creates the audio-scoped provider list (`Audio`, `Albums`, `Artists`, `Genres`, `Playlists`).
    ///
    /// Mirrors `+audioProviders`.
    pub fn audio_providers(media_library: Option<Arc<dyn VlcMediaLibrary>>) -> Vec<Self> {
        let ml_audio_playlists = media_library.clone();
        let playlist_provider = Self::playlist_provider_with_fetch_block(Arc::new(move |params| {
            fetch_audio_playlists(ml_audio_playlists.as_deref(), params)
        }));

        let mut providers = Self::audio_item_providers(media_library);
        providers.push(playlist_provider);
        providers
    }

    /// Starts a search and returns a `PendingLibrarySearch` holding the generation token.
    ///
    /// If `string` is empty, calls [`Self::clear_search`] and returns `None`.
    pub fn begin_search(&mut self, string: &str) -> Option<PendingLibrarySearch> {
        if string.is_empty() {
            self.clear_search();
            return None;
        }

        self.search_generation = self.search_generation.wrapping_add(1);
        Some(PendingLibrarySearch {
            generation: self.search_generation,
            params: VlcMlQueryParams::with_pattern(string),
            fetch_block: Arc::clone(&self.fetch_block),
        })
    }

    /// Commits fetched results only if `generation` matches the current `search_generation`.
    ///
    /// Returns `true` if committed and notification posted, or `false` if superseded.
    pub fn commit_search(&mut self, generation: u64, results: Vec<VlcMediaLibraryItem>) -> bool {
        if generation != self.search_generation {
            return false;
        }

        self.results = results;
        self.post_results_updated();
        true
    }

    /// Executes a synchronous search for `string` and posts results if not empty.
    ///
    /// Mirrors the semantics of `-searchForString:`.
    pub fn search_for_string(&mut self, string: &str) {
        if let Some(pending) = self.begin_search(string) {
            let results = pending.execute();
            let _ = self.commit_search(pending.generation, results);
        }
    }

    /// Dispatches the search fetch onto a background thread and commits if generation is still current.
    ///
    /// Mirrors the two-stage `dispatch_async` pattern in `-searchForString:`.
    pub fn search_for_string_async(
        provider: &Arc<Mutex<Self>>,
        string: &str,
    ) -> VlcResult<Option<JoinHandle<bool>>> {
        let pending = {
            let mut guard = provider
                .lock()
                .map_err(|_| VlcError::Generic("search provider mutex poisoned".to_owned()))?;
            guard.begin_search(string)
        };

        let Some(pending) = pending else {
            return Ok(None);
        };

        let provider_ref = Arc::clone(provider);
        let handle = thread::spawn(move || {
            let results = pending.execute();
            if let Ok(mut guard) = provider_ref.lock() {
                guard.commit_search(pending.generation, results)
            } else {
                false
            }
        });

        Ok(Some(handle))
    }

    /// Invalidates any in-flight search generation, clears `results`, and posts an update notification.
    ///
    /// Mirrors `-clearSearch`.
    pub fn clear_search(&mut self) {
        self.search_generation = self.search_generation.wrapping_add(1);
        self.results.clear();
        self.post_results_updated();
    }

    fn post_results_updated(&mut self) {
        self.notification_count = self.notification_count.wrapping_add(1);
        for observer in &self.observers {
            observer(
                VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED,
                &self.display_title,
                &self.results,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn sample_library() -> Arc<InMemoryMediaLibrary> {
        let mut ml = InMemoryMediaLibrary::new();
        ml.video_media.push(
            VlcMediaLibraryItem::new(1, VlcMediaLibraryItemKind::Media, "Solaris Trailer")
                .with_duration(vlc_tick_from_sec(120)),
        );
        ml.audio_media.push(
            VlcMediaLibraryItem::new(2, VlcMediaLibraryItemKind::Media, "Moonlight Sonata")
                .with_duration(vlc_tick_from_sec(360)),
        );
        ml.albums.push(VlcMediaLibraryItem::new(
            3,
            VlcMediaLibraryItemKind::Album,
            "Moonlit Classics",
        ));
        ml.artists.push(VlcMediaLibraryItem::new(
            4,
            VlcMediaLibraryItemKind::Artist,
            "All Artist Only",
        ));
        ml.primary_artists.push(VlcMediaLibraryItem::new(
            5,
            VlcMediaLibraryItemKind::Artist,
            "Beethoven",
        ));
        ml.genres.push(VlcMediaLibraryItem::new(
            6,
            VlcMediaLibraryItemKind::Genre,
            "Classical",
        ));
        ml.playlists.push(VlcMediaLibraryItem::new(
            7,
            VlcMediaLibraryItemKind::Playlist,
            "All Favorites",
        ));
        ml.audio_playlists.push(VlcMediaLibraryItem::new(
            8,
            VlcMediaLibraryItemKind::Playlist,
            "Audio Favorites",
        ));
        Arc::new(ml)
    }

    #[test]
    fn provider_factory_sets_match_upstream_order_and_icons() {
        let ml = sample_library();

        let defaults = VlcLibrarySearchProvider::default_providers(Some(ml.clone()));
        let default_titles: Vec<&str> = defaults.iter().map(|p| p.display_title()).collect();
        assert_eq!(
            default_titles,
            vec![
                "Videos",
                "Audio",
                "Albums",
                "Artists",
                "Genres",
                "Playlists"
            ]
        );
        assert_eq!(defaults[0].display_image().name, "film.stack");
        assert!(defaults[0].display_image().is_system_symbol);

        let audio = VlcLibrarySearchProvider::audio_providers(Some(ml));
        let audio_titles: Vec<&str> = audio.iter().map(|p| p.display_title()).collect();
        assert_eq!(
            audio_titles,
            vec!["Audio", "Albums", "Artists", "Genres", "Playlists"]
        );

        let fallback = VlcLibrarySearchProvider::image_with_symbol_name_with_availability(
            "music.note",
            VlcLibraryDisplayImage::named(VLC_SIDEBAR_MUSIC_IMAGE),
            false,
        );
        assert_eq!(fallback.name, VLC_SIDEBAR_MUSIC_IMAGE);
        assert!(fallback.is_template);
        assert!(!fallback.is_system_symbol);
    }

    #[test]
    fn stale_generation_is_rejected_and_empty_search_clears() {
        let ml = sample_library();
        let mut provider = VlcLibrarySearchProvider::default_providers(Some(ml))
            .into_iter()
            .find(|p| p.display_title() == "Audio")
            .expect("Audio provider must exist");

        let observed_notifications = Arc::new(AtomicUsize::new(0));
        let observed_ref = Arc::clone(&observed_notifications);
        provider.add_results_observer(Arc::new(move |name, _title, _results| {
            assert_eq!(name, VLC_LIBRARY_SEARCH_PROVIDER_RESULTS_UPDATED);
            observed_ref.fetch_add(1, Ordering::SeqCst);
        }));

        let first = provider
            .begin_search("moon")
            .expect("non-empty query begins search");
        let second = provider
            .begin_search("sonata")
            .expect("second non-empty query supersedes first");

        let first_results = first.execute();
        assert!(!provider.commit_search(first.generation, first_results));
        assert!(provider.results().is_empty());
        assert_eq!(observed_notifications.load(Ordering::SeqCst), 0);

        let second_results = second.execute();
        assert!(provider.commit_search(second.generation, second_results));
        assert_eq!(provider.results().len(), 1);
        assert_eq!(provider.results()[0].display_string(), "Moonlight Sonata");
        assert_eq!(observed_notifications.load(Ordering::SeqCst), 1);

        // Empty query delegates to clear_search, clearing results and notifying observers.
        provider.search_for_string("");
        assert!(provider.results().is_empty());
        assert_eq!(observed_notifications.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn fetch_helpers_handle_missing_library_and_playlist_scopes() {
        let params = VlcMlQueryParams::with_pattern("favorites");
        assert!(fetch_albums(None, &params).is_empty());
        assert!(fetch_artists(None, &params).is_empty());
        assert!(fetch_genres(None, &params).is_empty());
        assert!(fetch_playlists(None, &params).is_empty());
        assert!(fetch_audio_playlists(None, &params).is_empty());

        let ml = sample_library();
        let all_pl = fetch_playlists(Some(ml.as_ref()), &params);
        let audio_pl = fetch_audio_playlists(Some(ml.as_ref()), &params);
        assert_eq!(all_pl.len(), 1);
        assert_eq!(all_pl[0].display_string(), "All Favorites");
        assert_eq!(audio_pl.len(), 1);
        assert_eq!(audio_pl[0].display_string(), "Audio Favorites");

        // Artists helper queries with include_all = false, matching upstream.
        let artist_params = VlcMlQueryParams::with_pattern("beethoven");
        let artists = fetch_artists(Some(ml.as_ref()), &artist_params);
        assert_eq!(artists.len(), 1);
        assert_eq!(artists[0].display_string(), "Beethoven");
    }

    #[test]
    fn async_search_executes_and_populates_results() {
        let ml = sample_library();
        let provider = Arc::new(Mutex::new(
            VlcLibrarySearchProvider::default_providers(Some(ml))
                .into_iter()
                .next()
                .expect("Videos provider must exist"),
        ));

        let handle = VlcLibrarySearchProvider::search_for_string_async(&provider, "solaris")
            .expect("mutex should not be poisoned")
            .expect("non-empty query should spawn search");
        assert!(handle.join().expect("search thread should succeed"));

        let guard = provider.lock().expect("mutex should lock");
        assert_eq!(guard.results().len(), 1);
        assert_eq!(guard.results()[0].display_string(), "Solaris Trailer");
        assert_eq!(guard.notification_count(), 1);
    }
}
