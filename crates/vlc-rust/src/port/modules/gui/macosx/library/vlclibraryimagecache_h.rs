//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryImageCache.h`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCLibraryImageCache.h`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)
//!
//! This module provides pure-Rust representations of `VLCLibraryImageCache`
//! and the forward-declared Cocoa/macOS library types (`NSImage`,
//! `VLCMediaLibraryItemProtocol`, `VLCInputItem`, `VLCPlayQueueItem`) along
//! with bounded LRU image caching, play-queue/library/input routing, and
//! composite grid metadata resolution.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Default maximum number of cached thumbnail images (`kVLCMaximumLibraryImageCacheSize`).
pub const VLC_MAXIMUM_LIBRARY_IMAGE_CACHE_SIZE: usize = 500;

/// Default maximum estimated pixel-byte cost for the in-memory image cache (`256 MiB`).
pub const VLC_LIBRARY_IMAGE_CACHE_COST_LIMIT: usize = 256 * 1024 * 1024;

/// Default desired thumbnail width in pixels (`kVLCDesiredThumbnailWidth`).
pub const VLC_DESIRED_THUMBNAIL_WIDTH: u32 = 512;

/// Default desired thumbnail height in pixels (`kVLCDesiredThumbnailHeight`).
pub const VLC_DESIRED_THUMBNAIL_HEIGHT: u32 = 512;

/// Default normalized seek position for video thumbnail extraction (`kVLCDefaultThumbnailPosition`).
pub const VLC_DEFAULT_THUMBNAIL_POSITION: f32 = 0.15;

/// Default maximum number of unique item artworks combined into a composite thumbnail.
pub const VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT: usize = 4;

/// Maximum on-disk thumbnail retention age (`30 days`) expressed in `VlcTick`.
pub const VLC_THUMBNAIL_CACHE_MAX_AGE: VlcTick = vlc_tick_from_sec(30 * 24 * 60 * 60);

/// Pure-Rust representation of an immutable Cocoa `NSImage` thumbnail/artwork buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcImage {
    pub width: u32,
    pub height: u32,
    pub bits_per_pixel: u16,
    pub pixels: Vec<u8>,
    pub source_mrl: Option<String>,
    pub is_placeholder: bool,
}

impl Default for VlcImage {
    fn default() -> Self {
        Self::placeholder_no_art()
    }
}

impl VlcImage {
    /// Creates a new image buffer with explicit dimensions and pixel format.
    pub fn new(width: u32, height: u32, bits_per_pixel: u16, pixels: Vec<u8>) -> Self {
        Self {
            width,
            height,
            bits_per_pixel,
            pixels,
            source_mrl: None,
            is_placeholder: false,
        }
    }

    /// Creates the fallback "no artwork" placeholder image (`NSImage.VLCNoArtImage`).
    pub fn placeholder_no_art() -> Self {
        Self {
            width: VLC_DESIRED_THUMBNAIL_WIDTH,
            height: VLC_DESIRED_THUMBNAIL_HEIGHT,
            bits_per_pixel: 32,
            pixels: Vec::new(),
            source_mrl: None,
            is_placeholder: true,
        }
    }

    /// Attaches the originating MRL or cache source identifier to this image.
    pub fn with_source_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.source_mrl = Some(mrl.into());
        self
    }

    /// Estimates memory cost in bytes matching `+[VLCLibraryImageCache costForImage:]`.
    pub fn cost_bytes(&self) -> usize {
        let pixel_count = (self.width as usize).saturating_mul(self.height as usize);
        if self.bits_per_pixel > 0 {
            let bpp = self.bits_per_pixel as usize;
            pixel_count.saturating_mul(bpp) / 8
        } else {
            pixel_count.saturating_mul(4)
        }
    }
}

/// Classification of media library entities implementing `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryItemKind {
    #[default]
    MediaItem,
    Album,
    Artist,
    Genre,
    Show,
    Playlist,
    Other,
}

/// Media type classification matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Pure-Rust mirror of `@protocol VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol {
    /// Returns the persistent media library identifier.
    fn library_id(&self) -> i64;

    /// Returns the concrete media library entity kind.
    fn item_kind(&self) -> VlcMediaLibraryItemKind;

    /// Returns the media type (audio/video/unknown) when applicable.
    fn media_type(&self) -> VlcMediaLibraryMediaType;

    /// Returns `true` if a small artwork/thumbnail has already been generated.
    fn small_artwork_generated(&self) -> bool;

    /// Returns the MRL/URL of the generated small artwork, if any.
    fn small_artwork_mrl(&self) -> Option<&str>;

    /// Returns child item artwork MRLs used when synthesizing composite grid thumbnails.
    fn child_artwork_mrls(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Concrete data descriptor implementing [`VlcMediaLibraryItemProtocol`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryItemDescriptor {
    pub library_id: i64,
    pub kind: VlcMediaLibraryItemKind,
    pub media_type: VlcMediaLibraryMediaType,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub child_artwork_mrls: Vec<String>,
}

impl VlcLibraryItemDescriptor {
    /// Creates a new media library item descriptor.
    pub fn new(library_id: i64, kind: VlcMediaLibraryItemKind) -> Self {
        Self {
            library_id,
            kind,
            media_type: VlcMediaLibraryMediaType::Unknown,
            small_artwork_generated: false,
            small_artwork_mrl: None,
            child_artwork_mrls: Vec::new(),
        }
    }

    /// Marks small artwork as generated with the given MRL.
    pub fn with_small_artwork(mut self, mrl: impl Into<String>) -> Self {
        self.small_artwork_generated = true;
        self.small_artwork_mrl = Some(mrl.into());
        self
    }

    /// Sets the media type of this library item.
    pub fn with_media_type(mut self, media_type: VlcMediaLibraryMediaType) -> Self {
        self.media_type = media_type;
        self
    }

    /// Sets child artwork MRLs for composite thumbnail generation.
    pub fn with_child_artwork_mrls(mut self, mrls: Vec<String>) -> Self {
        self.child_artwork_mrls = mrls;
        self
    }
}

impl VlcMediaLibraryItemProtocol for VlcLibraryItemDescriptor {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn item_kind(&self) -> VlcMediaLibraryItemKind {
        self.kind
    }

    fn media_type(&self) -> VlcMediaLibraryMediaType {
        self.media_type
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated
    }

    fn small_artwork_mrl(&self) -> Option<&str> {
        self.small_artwork_mrl.as_deref()
    }

    fn child_artwork_mrls(&self) -> Vec<String> {
        self.child_artwork_mrls.clone()
    }
}

/// Mirror of `enum input_item_type_e` used by `VLCInputItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcInputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Pure-Rust mirror of `@class VLCInputItem` referenced by `VLCLibraryImageCache.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    pub mrl: String,
    pub path: Option<String>,
    pub artwork_url: Option<String>,
    pub radio_country_code: Option<String>,
    pub input_type: VlcInputItemType,
    pub is_stream: bool,
    pub is_playable: bool,
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with the given MRL.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            path: None,
            artwork_url: None,
            radio_country_code: None,
            input_type: VlcInputItemType::Unknown,
            is_stream: false,
            is_playable: true,
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` when `artwork_url` uses an HTTP or HTTPS scheme requiring remote fetch.
    pub fn artwork_url_requires_remote_fetch(&self) -> bool {
        match self.artwork_url.as_deref() {
            Some(url) => url.starts_with("http://") || url.starts_with("https://"),
            None => false,
        }
    }

    /// Computes the in-memory cache key matching `-[VLCLibraryImageCache imageForInputItem:withCompletion:]`.
    pub fn cache_key(&self) -> &str {
        if self.artwork_url_requires_remote_fetch() {
            if let Some(url) = self.artwork_url.as_deref() {
                return url;
            }
        }
        &self.mrl
    }

    /// Returns the flag cache key (`flag://<CODE>`) when a radio country code is present.
    pub fn flag_cache_key(&self) -> Option<String> {
        self.radio_country_code
            .as_deref()
            .filter(|code| !code.is_empty())
            .map(|code| format!("flag://{}", code.to_ascii_uppercase()))
    }
}

/// Pure-Rust mirror of `@class VLCPlayQueueItem` referenced by `VLCLibraryImageCache.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayQueueItem {
    pub input_item: VlcInputItem,
    pub media_library_item: Option<VlcLibraryItemDescriptor>,
}

impl VlcPlayQueueItem {
    /// Creates a play queue item wrapping an input item without an associated library item.
    pub fn new(input_item: VlcInputItem) -> Self {
        Self {
            input_item,
            media_library_item: None,
        }
    }

    /// Creates a play queue item linked to a media library descriptor.
    pub fn with_library_item(
        input_item: VlcInputItem,
        media_library_item: VlcLibraryItemDescriptor,
    ) -> Self {
        Self {
            input_item,
            media_library_item: Some(media_library_item),
        }
    }
}

/// Configuration parameters for [`VLCLibraryImageCache`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImageCacheConfig {
    pub max_count: usize,
    pub max_cost_bytes: usize,
    pub desired_width: u32,
    pub desired_height: u32,
    pub thumbnail_position: f32,
    pub max_age: VlcTick,
}

impl Default for VlcImageCacheConfig {
    fn default() -> Self {
        Self {
            max_count: VLC_MAXIMUM_LIBRARY_IMAGE_CACHE_SIZE,
            max_cost_bytes: VLC_LIBRARY_IMAGE_CACHE_COST_LIMIT,
            desired_width: VLC_DESIRED_THUMBNAIL_WIDTH,
            desired_height: VLC_DESIRED_THUMBNAIL_HEIGHT,
            thumbnail_position: VLC_DEFAULT_THUMBNAIL_POSITION,
            max_age: VLC_THUMBNAIL_CACHE_MAX_AGE,
        }
    }
}

impl VlcImageCacheConfig {
    /// Validates cache limits and thumbnail dimensions.
    pub fn validate(&self) -> VlcResult<()> {
        if self.desired_width == 0 || self.desired_height == 0 {
            return Err(VlcError::InvalidArg(
                "thumbnail dimensions must be non-zero".to_owned(),
            ));
        }
        if !self.thumbnail_position.is_finite()
            || !(0.0..=1.0).contains(&self.thumbnail_position)
        {
            return Err(VlcError::InvalidArg(
                "thumbnail_position must be finite and within [0.0, 1.0]".to_owned(),
            ));
        }
        if self.max_age <= 0 {
            return Err(VlcError::InvalidArg(
                "max_age must be positive".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct CacheEntry {
    image: VlcImage,
    cost: usize,
    last_access_seq: u64,
}

/// Pure-Rust port of `@interface VLCLibraryImageCache : NSObject`
/// declared in `modules/gui/macosx/library/VLCLibraryImageCache.h`.
#[derive(Debug, Clone)]
pub struct VLCLibraryImageCache {
    config: VlcImageCacheConfig,
    entries: HashMap<String, CacheEntry>,
    access_seq: u64,
    total_cost: usize,
    no_art_image: VlcImage,
}

/// Snake-case type alias for [`VLCLibraryImageCache`].
pub type VlcLibraryImageCache = VLCLibraryImageCache;

static SHARED_IMAGE_CACHE: OnceLock<Mutex<VLCLibraryImageCache>> = OnceLock::new();

impl Default for VLCLibraryImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryImageCache {
    /// Creates a new image cache with default VLC macOS library limits (`500` items, `256 MiB`).
    pub fn new() -> Self {
        Self {
            config: VlcImageCacheConfig::default(),
            entries: HashMap::new(),
            access_seq: 0,
            total_cost: 0,
            no_art_image: VlcImage::placeholder_no_art(),
        }
    }

    /// Creates a new image cache with explicit validated configuration.
    pub fn with_config(config: VlcImageCacheConfig) -> VlcResult<Self> {
        config.validate()?;
        let mut no_art = VlcImage::placeholder_no_art();
        no_art.width = config.desired_width;
        no_art.height = config.desired_height;
        Ok(Self {
            config,
            entries: HashMap::new(),
            access_seq: 0,
            total_cost: 0,
            no_art_image: no_art,
        })
    }

    /// Returns the process-wide shared [`VLCLibraryImageCache`] singleton.
    pub fn shared() -> &'static Mutex<VLCLibraryImageCache> {
        SHARED_IMAGE_CACHE.get_or_init(|| Mutex::new(Self::new()))
    }

    /// Returns the active cache configuration.
    pub fn config(&self) -> &VlcImageCacheConfig {
        &self.config
    }

    /// Returns the fallback placeholder image returned when no artwork is available.
    pub fn no_art_image(&self) -> &VlcImage {
        &self.no_art_image
    }

    /// Returns the number of images currently stored in memory.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the cache contains no images.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the total estimated pixel-byte cost of cached images.
    pub fn total_cost(&self) -> usize {
        self.total_cost
    }

    /// Clears all cached images from memory.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.total_cost = 0;
    }

    /// Removes a specific key from the cache, returning its stored image if present.
    pub fn remove_image(&mut self, key: &str) -> Option<VlcImage> {
        let removed = self.entries.remove(key)?;
        self.total_cost = self.total_cost.saturating_sub(removed.cost);
        Some(removed.image)
    }

    /// Inserts or replaces an image under `key`, evicting least-recently-used entries
    /// as needed to satisfy `max_count` and `max_cost_bytes`.
    ///
    /// Returns `Ok(true)` if stored, `Ok(false)` if the single image exceeds
    /// `max_cost_bytes` or `max_count == 0`, or `Err(VlcError::InvalidArg)` if `key` is empty.
    pub fn insert_image(&mut self, key: impl Into<String>, image: VlcImage) -> VlcResult<bool> {
        let key = key.into();
        if key.is_empty() {
            return Err(VlcError::InvalidArg(
                "cache key must not be empty".to_owned(),
            ));
        }

        let cost = image.cost_bytes();
        if self.config.max_count == 0 || cost > self.config.max_cost_bytes {
            return Ok(false);
        }

        if let Some(prev) = self.entries.remove(&key) {
            self.total_cost = self.total_cost.saturating_sub(prev.cost);
        }

        self.access_seq = self.access_seq.saturating_add(1);
        let seq = self.access_seq;
        self.entries.insert(
            key,
            CacheEntry {
                image,
                cost,
                last_access_seq: seq,
            },
        );
        self.total_cost = self.total_cost.saturating_add(cost);
        self.evict_if_needed();
        Ok(true)
    }

    /// Looks up a cached image by key and marks it recently used.
    pub fn cached_image(&mut self, key: &str) -> Option<&VlcImage> {
        if !self.entries.contains_key(key) {
            return None;
        }
        self.access_seq = self.access_seq.saturating_add(1);
        let seq = self.access_seq;
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_access_seq = seq;
        }
        self.entries.get(key).map(|entry| &entry.image)
    }

    fn evict_if_needed(&mut self) {
        while self.entries.len() > self.config.max_count
            || self.total_cost > self.config.max_cost_bytes
        {
            let victim_key = self
                .entries
                .iter()
                .min_by(|(ka, ea), (kb, eb)| {
                    ea.last_access_seq
                        .cmp(&eb.last_access_seq)
                        .then_with(|| ka.cmp(kb))
                })
                .map(|(k, _)| k.clone());

            let Some(key) = victim_key else {
                break;
            };
            if let Some(removed) = self.entries.remove(&key) {
                self.total_cost = self.total_cost.saturating_sub(removed.cost);
            }
        }
    }

    /// Resolves a thumbnail for a media library item and delivers it to `completion_handler`.
    ///
    /// Mirrors `-[VLCLibraryImageCache imageForLibraryItem:withCompletion:]` and
    /// `+[VLCLibraryImageCache thumbnailForLibraryItem:withCompletion:]`:
    /// - Albums and individual media items resolve directly via `small_artwork_mrl`.
    /// - Artists with generated small artwork prefer it, falling back to composite grid
    ///   aggregation across unique child artworks.
    /// - Other container items (genres, shows, playlists) compose up to
    ///   `VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT` cached child artworks or return
    ///   `no_art_image`.
    pub fn image_for_library_item<F>(
        &mut self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
        completion_handler: F,
    ) where
        F: FnOnce(&VlcImage),
    {
        if let Some(mrl) = library_item.small_artwork_mrl().filter(|s| !s.is_empty()) {
            let mrl_owned = mrl.to_owned();
            if self.cached_image(&mrl_owned).is_some() {
                if let Some(entry) = self.entries.get(&mrl_owned) {
                    completion_handler(&entry.image);
                    return;
                }
            }
        }

        let is_direct_item = matches!(
            library_item.item_kind(),
            VlcMediaLibraryItemKind::Album | VlcMediaLibraryItemKind::MediaItem
        );
        if is_direct_item {
            completion_handler(&self.no_art_image);
            return;
        }

        let composite = self.resolve_composite_for_library_item(library_item);
        completion_handler(&composite);
    }

    /// Builds a composite grid thumbnail from up to 4 unique cached child artwork MRLs,
    /// returning `no_art_image` when no cached child artworks are available.
    pub fn resolve_composite_for_library_item(
        &mut self,
        library_item: &dyn VlcMediaLibraryItemProtocol,
    ) -> VlcImage {
        let mut seen = HashSet::new();
        let mut selected_keys = Vec::with_capacity(VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT);

        for mrl in library_item.child_artwork_mrls() {
            if selected_keys.len() == VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT {
                break;
            }
            if mrl.is_empty() || !seen.insert(mrl.clone()) {
                continue;
            }
            if self.cached_image(&mrl).is_some() {
                selected_keys.push(mrl);
            }
        }

        if selected_keys.is_empty() {
            return self.no_art_image.clone();
        }

        let mut composite = VlcImage::new(
            self.config.desired_width,
            self.config.desired_height,
            32,
            Vec::new(),
        );
        composite.source_mrl = Some(format!("composite://{}", selected_keys.join("|")));
        composite
    }

    /// Resolves a thumbnail for a `VlcInputItem` and delivers it to `completion_handler`.
    ///
    /// Checks the radio-flag cache key (when present), then the item's primary cache key
    /// (`artwork_url` for HTTP/HTTPS or `mrl` otherwise), falling back to `no_art_image`.
    pub fn image_for_input_item<F>(&mut self, input_item: &VlcInputItem, completion_handler: F)
    where
        F: FnOnce(&VlcImage),
    {
        if let Some(flag_key) = input_item.flag_cache_key() {
            if self.cached_image(&flag_key).is_some() {
                if let Some(entry) = self.entries.get(&flag_key) {
                    completion_handler(&entry.image);
                    return;
                }
            }
        }

        let key = input_item.cache_key().to_owned();
        if !key.is_empty() && self.cached_image(&key).is_some() {
            if let Some(entry) = self.entries.get(&key) {
                completion_handler(&entry.image);
                return;
            }
        }

        completion_handler(&self.no_art_image);
    }

    /// Resolves a thumbnail for a `VlcPlayQueueItem` and delivers it to `completion_handler`.
    ///
    /// Mirrors `+[VLCLibraryImageCache thumbnailForPlayQueueItem:withCompletion:]`:
    /// delegates to `image_for_library_item` if the linked library item has generated
    /// small artwork with a non-empty MRL; otherwise delegates to `image_for_input_item`.
    pub fn image_for_play_queue_item<F>(
        &mut self,
        playlist_item: &VlcPlayQueueItem,
        completion_handler: F,
    ) where
        F: FnOnce(&VlcImage),
    {
        if let Some(ref media_item) = playlist_item.media_library_item {
            if media_item.small_artwork_generated()
                && media_item
                    .small_artwork_mrl()
                    .is_some_and(|mrl| !mrl.is_empty())
            {
                self.image_for_library_item(media_item, completion_handler);
                return;
            }
        }

        self.image_for_input_item(&playlist_item.input_item, completion_handler);
    }

    /// Class-method port of `+[VLCLibraryImageCache thumbnailForLibraryItem:withCompletion:]`.
    pub fn thumbnail_for_library_item<F>(
        library_item: &dyn VlcMediaLibraryItemProtocol,
        completion_handler: F,
    ) where
        F: FnOnce(&VlcImage),
    {
        if let Ok(mut cache) = Self::shared().lock() {
            cache.image_for_library_item(library_item, completion_handler);
        } else {
            let fallback = VlcImage::placeholder_no_art();
            completion_handler(&fallback);
        }
    }

    /// Class-method port of `+[VLCLibraryImageCache thumbnailForInputItem:withCompletion:]`.
    pub fn thumbnail_for_input_item<F>(input_item: &VlcInputItem, completion_handler: F)
    where
        F: FnOnce(&VlcImage),
    {
        if let Ok(mut cache) = Self::shared().lock() {
            cache.image_for_input_item(input_item, completion_handler);
        } else {
            let fallback = VlcImage::placeholder_no_art();
            completion_handler(&fallback);
        }
    }

    /// Class-method port of `+[VLCLibraryImageCache thumbnailForPlayQueueItem:withCompletion:]`.
    pub fn thumbnail_for_play_queue_item<F>(
        playlist_item: &VlcPlayQueueItem,
        completion_handler: F,
    ) where
        F: FnOnce(&VlcImage),
    {
        if let Ok(mut cache) = Self::shared().lock() {
            cache.image_for_play_queue_item(playlist_item, completion_handler);
        } else {
            let fallback = VlcImage::placeholder_no_art();
            completion_handler(&fallback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_config_validation() {
        assert_eq!(VLC_MAXIMUM_LIBRARY_IMAGE_CACHE_SIZE, 500);
        assert_eq!(VLC_LIBRARY_IMAGE_CACHE_COST_LIMIT, 256 * 1024 * 1024);
        assert_eq!(VLC_DESIRED_THUMBNAIL_WIDTH, 512);
        assert_eq!(VLC_DESIRED_THUMBNAIL_HEIGHT, 512);
        assert_eq!(VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT, 4);
        assert_eq!(VLC_THUMBNAIL_CACHE_MAX_AGE, 30 * 24 * 60 * 60 * CLOCK_FREQ);

        let invalid_dims = VlcImageCacheConfig {
            desired_width: 0,
            ..VlcImageCacheConfig::default()
        };
        assert!(matches!(
            VLCLibraryImageCache::with_config(invalid_dims),
            Err(VlcError::InvalidArg(_))
        ));

        let invalid_pos = VlcImageCacheConfig {
            thumbnail_position: 1.5,
            ..VlcImageCacheConfig::default()
        };
        assert!(matches!(
            VLCLibraryImageCache::with_config(invalid_pos),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn lru_eviction_respects_count_and_cost_limits() {
        let config = VlcImageCacheConfig {
            max_count: 2,
            max_cost_bytes: 800,
            ..VlcImageCacheConfig::default()
        };
        let mut cache = VLCLibraryImageCache::with_config(config).expect("valid config");

        let img_a = VlcImage::new(10, 10, 32, vec![]); // 400 bytes
        let img_b = VlcImage::new(10, 10, 32, vec![]); // 400 bytes
        let img_c = VlcImage::new(10, 10, 32, vec![]); // 400 bytes
        let oversized = VlcImage::new(100, 100, 32, vec![]); // 40_000 bytes

        assert!(!cache.insert_image("huge", oversized).unwrap());
        assert!(cache.insert_image("a", img_a).unwrap());
        assert!(cache.insert_image("b", img_b).unwrap());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.total_cost(), 800);

        // Touch "a" so "b" becomes least recently used.
        assert!(cache.cached_image("a").is_some());
        assert!(cache.insert_image("c", img_c).unwrap());
        assert_eq!(cache.len(), 2);
        assert!(cache.cached_image("a").is_some());
        assert!(cache.cached_image("b").is_none());
        assert!(cache.cached_image("c").is_some());
    }

    #[test]
    fn play_queue_routing_prefers_generated_library_artwork_else_input_item() {
        let mut cache = VLCLibraryImageCache::new();
        let lib_img = VlcImage::new(64, 64, 32, vec![]).with_source_mrl("file:///art/lib.jpg");
        let input_img = VlcImage::new(32, 32, 32, vec![]).with_source_mrl("file:///art/input.jpg");
        cache.insert_image("file:///art/lib.jpg", lib_img).unwrap();
        cache
            .insert_image("https://cdn.example.com/cover.jpg", input_img)
            .unwrap();

        let mut input = VlcInputItem::new("file:///media/song.mp3");
        input.artwork_url = Some("https://cdn.example.com/cover.jpg".to_owned());
        assert!(input.artwork_url_requires_remote_fetch());
        assert_eq!(input.cache_key(), "https://cdn.example.com/cover.jpg");

        // Case 1: library item has generated artwork -> resolves library artwork.
        let lib_ready = VlcLibraryItemDescriptor::new(42, VlcMediaLibraryItemKind::MediaItem)
            .with_small_artwork("file:///art/lib.jpg");
        let pq_with_lib = VlcPlayQueueItem::with_library_item(input.clone(), lib_ready);
        let mut resolved_source = None;
        cache.image_for_play_queue_item(&pq_with_lib, |img| {
            resolved_source = img.source_mrl.clone();
        });
        assert_eq!(resolved_source.as_deref(), Some("file:///art/lib.jpg"));

        // Case 2: library item has no generated artwork -> falls back to input item.
        let lib_unready = VlcLibraryItemDescriptor::new(42, VlcMediaLibraryItemKind::MediaItem);
        let pq_fallback = VlcPlayQueueItem::with_library_item(input, lib_unready);
        let mut fallback_source = None;
        cache.image_for_play_queue_item(&pq_fallback, |img| {
            fallback_source = img.source_mrl.clone();
        });
        assert_eq!(fallback_source.as_deref(), Some("file:///art/input.jpg"));
    }

    #[test]
    fn composite_thumbnail_deduplicates_and_caps_at_four_children() {
        let mut cache = VLCLibraryImageCache::new();
        for idx in 1..=5 {
            let key = format!("file:///art/{idx}.jpg");
            cache
                .insert_image(&key, VlcImage::new(32, 32, 32, vec![]).with_source_mrl(&key))
                .unwrap();
        }

        let artist = VlcLibraryItemDescriptor::new(7, VlcMediaLibraryItemKind::Artist)
            .with_child_artwork_mrls(vec![
                "file:///art/1.jpg".to_owned(),
                "file:///art/1.jpg".to_owned(),
                "file:///art/2.jpg".to_owned(),
                "file:///art/missing.jpg".to_owned(),
                "file:///art/3.jpg".to_owned(),
                "file:///art/4.jpg".to_owned(),
                "file:///art/5.jpg".to_owned(),
            ]);

        let mut result = None;
        cache.image_for_library_item(&artist, |img| {
            result = Some(img.clone());
        });
        let img = result.expect("completion called");
        assert!(!img.is_placeholder);
        assert_eq!(
            img.source_mrl.as_deref(),
            Some("composite://file:///art/1.jpg|file:///art/2.jpg|file:///art/3.jpg|file:///art/4.jpg")
        );
    }

    #[test]
    fn class_level_completion_methods_return_placeholder_on_miss() {
        let input = VlcInputItem::new("file:///nonexistent/track.flac");
        let mut got_placeholder = false;
        VLCLibraryImageCache::thumbnail_for_input_item(&input, |img| {
            got_placeholder = img.is_placeholder;
        });
        assert!(got_placeholder);

        let pq = VlcPlayQueueItem::new(input);
        let mut pq_placeholder = false;
        VLCLibraryImageCache::thumbnail_for_play_queue_item(&pq, |img| {
            pq_placeholder = img.is_placeholder;
        });
        assert!(pq_placeholder);
    }
}
