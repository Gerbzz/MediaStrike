//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryImageCache.m`
//! (and its companion header `modules/gui/macosx/library/VLCLibraryImageCache.h`).
//!
//! Copyright (C) 2020-2026 VLC authors and VideoLAN
//!
//! Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Remote artwork per-request timeout in seconds (`kVLCRemoteArtworkRequestTimeout`).
pub const K_VLC_REMOTE_ARTWORK_REQUEST_TIMEOUT: f64 = 15.0;
/// Remote artwork overall resource timeout in seconds (`kVLCRemoteArtworkResourceTimeout`).
pub const K_VLC_REMOTE_ARTWORK_RESOURCE_TIMEOUT: f64 = 30.0;
/// Maximum concurrent HTTP connections per host (`kVLCRemoteArtworkMaximumConnectionsPerHost`).
pub const K_VLC_REMOTE_ARTWORK_MAXIMUM_CONNECTIONS_PER_HOST: usize = 4;

/// Maximum number of images stored in the in-memory `NSCache` equivalent (`kVLCMaximumLibraryImageCacheSize`).
pub const K_VLC_MAXIMUM_LIBRARY_IMAGE_CACHE_SIZE: usize = 500;
/// 256 MiB cost limit based on estimated pixel data size per image (`kVLCLibraryImageCacheCostLimit`).
pub const K_VLC_LIBRARY_IMAGE_CACHE_COST_LIMIT: usize = 256 * 1024 * 1024;
/// Maximum age of on-disk JPEG thumbnails in seconds: 30 days (`kVLCThumbnailCacheMaximumAge`).
pub const K_VLC_THUMBNAIL_CACHE_MAXIMUM_AGE: f64 = 30.0 * 24.0 * 60.0 * 60.0;

/// Desired thumbnail width in pixels (`kVLCDesiredThumbnailWidth`).
pub const K_VLC_DESIRED_THUMBNAIL_WIDTH: u32 = 512;
/// Desired thumbnail height in pixels (`kVLCDesiredThumbnailHeight`).
pub const K_VLC_DESIRED_THUMBNAIL_HEIGHT: u32 = 512;
/// Default fractional seek position for video thumbnail extraction (`kVLCDefaultThumbnailPosition`).
pub const K_VLC_DEFAULT_THUMBNAIL_POSITION: f32 = 0.15;
/// Default number of distinct items composed into a grid artwork (`kVLCCompositeImageDefaultCompositedGridItemCount`).
pub const K_VLC_COMPOSITE_IMAGE_DEFAULT_COMPOSITED_GRID_ITEM_COUNT: usize = 4;

/// Notification name emitted when a media library item thumbnail is generated.
pub const VLC_LIBRARY_MODEL_MEDIA_ITEM_THUMBNAIL_GENERATED: &str =
    "VLCLibraryModelMediaItemThumbnailGenerated";
/// Notification name emitted when an audio media item in the library is updated.
pub const VLC_LIBRARY_MODEL_AUDIO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelAudioMediaItemUpdated";
/// Notification name emitted when a video media item in the library is updated.
pub const VLC_LIBRARY_MODEL_VIDEO_MEDIA_ITEM_UPDATED: &str =
    "VLCLibraryModelVideoMediaItemUpdated";

/// Standard VLC C status codes used by preparser thumbnail callbacks.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
/// Cancelled thumbnail request status (`-EINTR`).
pub const VLC_STATUS_EINTR: i32 = -4;

/// Image dimensions in pixels/points (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ImageSize {
    pub width: f64,
    pub height: f64,
}

impl ImageSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle used for composite grid tile placement (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ImageRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Bitmap representation metadata mirroring `NSBitmapImageRep`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BitmapImageRep {
    pub pixels_wide: usize,
    pub pixels_high: usize,
    pub bits_per_pixel: usize,
}

/// In-memory image representation mirroring `NSImage` for cache accounting and rendering.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImage {
    pub size: ImageSize,
    pub bitmap_rep: Option<BitmapImageRep>,
    pub data: Vec<u8>,
    pub is_no_art: bool,
    pub source_tag: Option<String>,
}

impl VlcImage {
    /// Creates the placeholder "no artwork" image (`NSImage.VLCNoArtImage`).
    pub fn no_art() -> Self {
        Self {
            size: ImageSize::new(
                f64::from(K_VLC_DESIRED_THUMBNAIL_WIDTH),
                f64::from(K_VLC_DESIRED_THUMBNAIL_HEIGHT),
            ),
            bitmap_rep: None,
            data: Vec::new(),
            is_no_art: true,
            source_tag: Some("vlc-no-art".to_string()),
        }
    }

    /// Creates a decoded image with explicit pixel dimensions and raw data.
    pub fn from_bitmap(
        pixels_wide: usize,
        pixels_high: usize,
        bits_per_pixel: usize,
        data: Vec<u8>,
    ) -> Self {
        Self {
            size: ImageSize::new(pixels_wide as f64, pixels_high as f64),
            bitmap_rep: Some(BitmapImageRep {
                pixels_wide,
                pixels_high,
                bits_per_pixel,
            }),
            data,
            is_no_art: false,
            source_tag: None,
        }
    }

    /// Creates an image from raw encoded bytes (JPEG/PNG/etc.) if non-empty.
    pub fn from_encoded_bytes(bytes: Vec<u8>, max_pixel_size: u32) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        let side = usize::try_from(max_pixel_size).unwrap_or(512).max(1);
        Some(Self {
            size: ImageSize::new(side as f64, side as f64),
            bitmap_rep: Some(BitmapImageRep {
                pixels_wide: side,
                pixels_high: side,
                bits_per_pixel: 32,
            }),
            data: bytes,
            is_no_art: false,
            source_tag: None,
        })
    }
}

/// Completion callback receiving an image reference (`void (^)(const NSImage *)`).
pub type ImageCompletion = Box<dyn FnOnce(&VlcImage) + Send>;
/// Completion callback receiving an optional image (`void (^)(const NSImage * _Nullable)`).
pub type OptionalImageCompletion = Box<dyn FnOnce(Option<&VlcImage>) + Send>;
/// Thumbnail completion callback (`VLCThumbnailCompletion`).
pub type ThumbnailCompletion = Box<dyn FnOnce(Option<&VlcImage>) + Send>;

/// Input item classification matching `ITEM_TYPE_*` in VLC core.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Input item metadata snapshot mirroring `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub path: String,
    pub artwork_url: Option<String>,
    pub input_type: InputItemType,
    pub is_stream: bool,
    pub radio_country_code_for_flag_artwork: Option<String>,
}

/// Media library media type mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaLibraryMediaType {
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Media library item kind mirroring Objective-C runtime class checks in `thumbnailForLibraryItem:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryItemKind {
    MediaItem,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Other,
}

/// Media library item descriptor mirroring `id<VLCMediaLibraryItemProtocol>` and subclasses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLibraryItem {
    pub library_id: i64,
    pub kind: LibraryItemKind,
    pub media_type: MediaLibraryMediaType,
    pub small_artwork_mrl: Option<String>,
    pub small_artwork_generated: bool,
    pub child_media_items: Vec<MediaLibraryItem>,
}

impl MediaLibraryItem {
    /// Iterates contained media items until `visitor` returns `false` (stop = YES).
    pub fn enumerate_media_items<F>(&self, mut visitor: F)
    where
        F: FnMut(&MediaLibraryItem) -> bool,
    {
        for item in &self.child_media_items {
            if !visitor(item) {
                break;
            }
        }
    }
}

/// Play queue item descriptor mirroring `VLCPlayQueueItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayQueueItem {
    pub input_item: VlcInputItem,
    pub media_library_item: Option<MediaLibraryItem>,
}

/// HTTP response metadata used by `remoteArtworkResponseCanContainImage:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteArtworkResponse {
    pub status_code: Option<u16>,
    pub mime_type: Option<String>,
}

/// Ephemeral session configuration mirroring `NSURLSessionConfiguration` setup.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteArtworkSessionConfig {
    pub timeout_interval_for_request: f64,
    pub timeout_interval_for_resource: f64,
    pub ignore_local_cache_data: bool,
    pub http_maximum_connections_per_host: usize,
}

impl Default for RemoteArtworkSessionConfig {
    fn default() -> Self {
        Self {
            timeout_interval_for_request: K_VLC_REMOTE_ARTWORK_REQUEST_TIMEOUT,
            timeout_interval_for_resource: K_VLC_REMOTE_ARTWORK_RESOURCE_TIMEOUT,
            ignore_local_cache_data: true,
            http_maximum_connections_per_host: K_VLC_REMOTE_ARTWORK_MAXIMUM_CONNECTIONS_PER_HOST,
        }
    }
}

/// Seek mode matching `vlc_thumbnailer_seek_arg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ThumbnailerSeekType {
    None,
    Time,
    Pos,
}

/// Seek speed matching `vlc_thumbnailer_seek_speed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ThumbnailerSeekSpeed {
    Precise,
    Fast,
}

/// Output image format matching `vlc_thumbnailer_format`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
}

/// Arguments passed to `vlc_preparser_req_NewThumbnailToFiles` (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ThumbnailerArg {
    pub seek_type: ThumbnailerSeekType,
    pub seek_pos: f32,
    pub seek_speed: ThumbnailerSeekSpeed,
    pub hw_dec: bool,
}

impl Default for ThumbnailerArg {
    fn default() -> Self {
        Self {
            seek_type: ThumbnailerSeekType::Pos,
            seek_pos: K_VLC_DEFAULT_THUMBNAIL_POSITION,
            seek_speed: ThumbnailerSeekSpeed::Fast,
            hw_dec: false,
        }
    }
}

/// Output specification passed to `vlc_preparser_req_NewThumbnailToFiles` (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailerOutput {
    pub format: ThumbnailerFormat,
    pub width: u32,
    pub height: u32,
    pub crop: bool,
    pub file_path: String,
    pub creat_mode: u32,
}

/// Tracks an in-flight thumbnailer request (`VLCThumbnailRequest`).
pub struct ThumbnailRequest {
    pub cache_key: String,
    pub thumbnail_path: Option<String>,
    pub completion_handlers: Vec<ThumbnailCompletion>,
}

/// In-memory bounded cost+count image cache mirroring `NSCache`.
#[derive(Debug)]
pub struct BoundedImageCache {
    count_limit: usize,
    total_cost_limit: usize,
    total_cost: usize,
    entries: HashMap<String, (VlcImage, usize)>,
    order: VecDeque<String>,
}

impl BoundedImageCache {
    pub fn new(count_limit: usize, total_cost_limit: usize) -> Self {
        Self {
            count_limit,
            total_cost_limit,
            total_cost: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_cost(&self) -> usize {
        self.total_cost
    }

    pub fn get(&mut self, key: &str) -> Option<VlcImage> {
        let img = self.entries.get(key).map(|(img, _)| img.clone())?;
        self.touch_key(key);
        Some(img)
    }

    pub fn insert(&mut self, key: String, image: VlcImage, cost: usize) {
        if self.count_limit == 0 {
            return;
        }
        if self.total_cost_limit > 0 && cost > self.total_cost_limit {
            self.remove(&key);
            return;
        }

        if let Some((_, old_cost)) = self.entries.remove(&key) {
            self.total_cost = self.total_cost.saturating_sub(old_cost);
            self.order.retain(|k| k != &key);
        }

        while self.entries.len() >= self.count_limit
            || (self.total_cost_limit > 0
                && self.total_cost.saturating_add(cost) > self.total_cost_limit)
        {
            let Some(evict_key) = self.order.pop_front() else {
                break;
            };
            if let Some((_, evict_cost)) = self.entries.remove(&evict_key) {
                self.total_cost = self.total_cost.saturating_sub(evict_cost);
            }
        }

        self.total_cost = self.total_cost.saturating_add(cost);
        self.entries.insert(key.clone(), (image, cost));
        self.order.push_back(key);
    }

    pub fn remove(&mut self, key: &str) -> Option<VlcImage> {
        let (img, cost) = self.entries.remove(key)?;
        self.total_cost = self.total_cost.saturating_sub(cost);
        self.order.retain(|k| k != key);
        Some(img)
    }

    fn touch_key(&mut self, key: &str) {
        self.order.retain(|k| k != key);
        self.order.push_back(key.to_string());
    }
}

/// Platform/media backend hooks corresponding to ImageIO, QuickLook, NSURLSession,
/// `vlc_preparser`, and `vlc_medialibrary` interactions.
pub trait ImageCacheBackend: Send + Sync {
    /// Returns whether `path` is considered playable (`input_item_Playable`).
    fn input_item_playable(&self, path: &str) -> bool {
        !path.is_empty()
    }

    /// Downsamples an image at `url` (e.g., `file://` or filesystem path) to `max_pixel_size`.
    fn downsample_image_from_url(&self, url: &str, max_pixel_size: u32) -> Option<VlcImage> {
        let path = strip_file_scheme(url)?;
        let bytes = fs::read(path).ok()?;
        VlcImage::from_encoded_bytes(bytes, max_pixel_size)
    }

    /// Downsamples an image from raw encoded bytes (`CGImageSourceCreateWithData`).
    fn downsample_image_from_data(&self, data: &[u8], max_pixel_size: u32) -> Option<VlcImage> {
        VlcImage::from_encoded_bytes(data.to_vec(), max_pixel_size)
    }

    /// Loads an image directly from a local file path (`[[NSImage alloc] initWithContentsOfFile:]`).
    fn load_image_from_file(&self, path: &Path) -> Option<VlcImage> {
        let bytes = fs::read(path).ok()?;
        VlcImage::from_encoded_bytes(bytes, K_VLC_DESIRED_THUMBNAIL_WIDTH)
    }

    /// Generates a flag image for an uppercase ISO country code (`[NSImage flagImageForCountryCode:size:]`).
    fn flag_image_for_country_code(
        &self,
        _normalized_country_code: &str,
        _size: ImageSize,
    ) -> Option<VlcImage> {
        None
    }

    /// Requests a QuickLook-style fallback thumbnail for an input item.
    fn quicklook_thumbnail(&self, _input_item: &VlcInputItem, _size: ImageSize) -> Option<VlcImage> {
        None
    }

    /// Requests media library thumbnail generation (`vlc_ml_media_generate_thumbnail`).
    fn generate_media_library_thumbnail(
        &self,
        _media_id: i64,
        _width: u32,
        _height: u32,
        _position: f32,
    ) {
    }

    /// Performs an HTTP(S) GET for remote artwork.
    fn fetch_remote_data(&self, _url: &str) -> VlcResult<(RemoteArtworkResponse, Vec<u8>)> {
        Err(VlcError::Unsupported(
            "remote HTTP artwork fetch requires a network backend".to_string(),
        ))
    }

    /// Submits a synchronous or async thumbnail-to-file request to VLC's preparser (`vlc_preparser_Submit`).
    /// Returns `Ok(true)` if the file was written synchronously, `Ok(false)` if async completion
    /// will be delivered later via `thumbnail_request_did_finish`, or `Err` on failure.
    fn submit_preparser_thumbnail(
        &self,
        _input_item: &VlcInputItem,
        _arg: &ThumbnailerArg,
        _output: &ThumbnailerOutput,
    ) -> VlcResult<bool> {
        Err(VlcError::Unsupported(
            "preparser thumbnailer backend not attached".to_string(),
        ))
    }

    /// Builds a composite image from individual tile images and their computed frames.
    fn composite_image(
        &self,
        images: &[VlcImage],
        frames: &[ImageRect],
        size: ImageSize,
    ) -> VlcImage {
        let mut combined = Vec::new();
        for img in images {
            combined.extend_from_slice(&img.data);
        }
        VlcImage {
            size,
            bitmap_rep: Some(BitmapImageRep {
                pixels_wide: size.width.max(1.0) as usize,
                pixels_high: size.height.max(1.0) as usize,
                bits_per_pixel: 32,
            }),
            data: combined,
            is_no_art: false,
            source_tag: Some(format!("composite:{}x{}", images.len(), frames.len())),
        }
    }
}

/// Default local filesystem backend with no network or native platform GUI hooks.
#[derive(Debug, Default)]
pub struct DefaultImageCacheBackend;

impl ImageCacheBackend for DefaultImageCacheBackend {}

struct CacheState {
    image_cache: BoundedImageCache,
    pending_thumbnail_requests: HashMap<String, ThumbnailRequest>,
    pending_remote_artwork_requests: HashMap<String, Vec<ImageCompletion>>,
}

/// Pure-Rust port of `VLCLibraryImageCache`.
pub struct VLCLibraryImageCache {
    no_art_image: VlcImage,
    thumbnail_cache_directory: Option<PathBuf>,
    remote_artwork_session_config: RemoteArtworkSessionConfig,
    state: Mutex<CacheState>,
    prune_lock: Mutex<()>,
    backend: Arc<dyn ImageCacheBackend>,
}

impl VLCLibraryImageCache {
    /// Returns the global shared singleton (`+[VLCLibraryImageCache sharedImageCache]`).
    pub fn shared() -> &'static Arc<Self> {
        static SHARED: OnceLock<Arc<VLCLibraryImageCache>> = OnceLock::new();
        SHARED.get_or_init(|| {
            let default_dir = default_user_thumbnail_cache_dir();
            Arc::new(Self::with_thumbnail_cache_directory(
                default_dir.as_deref(),
                Arc::new(DefaultImageCacheBackend),
            ))
        })
    }

    /// Creates a new `VLCLibraryImageCache` with an optional thumbnail directory and backend.
    pub fn with_thumbnail_cache_directory(
        thumbnail_cache_directory: Option<&Path>,
        backend: Arc<dyn ImageCacheBackend>,
    ) -> Self {
        let verified_dir = thumbnail_cache_directory.and_then(|dir| {
            if fs::create_dir_all(dir).is_ok() {
                set_directory_permissions_0700(dir);
                Some(dir.to_path_buf())
            } else {
                None
            }
        });

        let cache = Self {
            no_art_image: VlcImage::no_art(),
            thumbnail_cache_directory: verified_dir,
            remote_artwork_session_config: RemoteArtworkSessionConfig::default(),
            state: Mutex::new(CacheState {
                image_cache: BoundedImageCache::new(
                    K_VLC_MAXIMUM_LIBRARY_IMAGE_CACHE_SIZE,
                    K_VLC_LIBRARY_IMAGE_CACHE_COST_LIMIT,
                ),
                pending_thumbnail_requests: HashMap::new(),
                pending_remote_artwork_requests: HashMap::new(),
            }),
            prune_lock: Mutex::new(()),
            backend,
        };

        cache.prune_stored_thumbnail_cache();
        cache
    }

    /// Returns the configured remote artwork session configuration.
    pub fn remote_artwork_session_config(&self) -> &RemoteArtworkSessionConfig {
        &self.remote_artwork_session_config
    }

    /// Returns the configured thumbnail cache directory, if any.
    pub fn thumbnail_cache_directory(&self) -> Option<&Path> {
        self.thumbnail_cache_directory.as_deref()
    }

    /// Returns a reference to the shared placeholder "no art" image.
    pub fn no_art_image(&self) -> &VlcImage {
        &self.no_art_image
    }

    /// Downsamples an image from `url` to `max_pixel_size` (`+[VLCLibraryImageCache downsampledImageFromURL:maxPixelSize:]`).
    pub fn downsampled_image_from_url(&self, url: &str, max_pixel_size: u32) -> Option<VlcImage> {
        self.backend.downsample_image_from_url(url, max_pixel_size)
    }

    /// Downsamples an image from raw bytes (`+[VLCLibraryImageCache downsampledImageFromSource:maxPixelSize:]`).
    pub fn downsampled_image_from_bytes(
        &self,
        data: &[u8],
        max_pixel_size: u32,
    ) -> Option<VlcImage> {
        self.backend.downsample_image_from_data(data, max_pixel_size)
    }

    /// Returns `true` if the URL scheme is `http` or `https` (`+[VLCLibraryImageCache artworkURLRequiresRemoteFetch:]`).
    pub fn artwork_url_requires_remote_fetch(url: &str) -> bool {
        let Some((scheme, _)) = url.split_once("://") else {
            return false;
        };
        let lower = scheme.to_ascii_lowercase();
        lower == "http" || lower == "https"
    }

    /// Validates HTTP status and MIME type for remote artwork (`+[VLCLibraryImageCache remoteArtworkResponseCanContainImage:]`).
    pub fn remote_artwork_response_can_contain_image(response: &RemoteArtworkResponse) -> bool {
        if let Some(status) = response.status_code {
            if !(200..300).contains(&status) {
                return false;
            }
        }

        if let Some(mime) = response.mime_type.as_deref() {
            let lower = mime.trim().to_ascii_lowercase();
            if !lower.is_empty()
                && !lower.starts_with("image/")
                && lower != "application/octet-stream"
            {
                return false;
            }
        }

        true
    }

    /// Computes estimated memory cost in bytes for caching an image (`+[VLCLibraryImageCache costForImage:]`).
    pub fn cost_for_image(image: &VlcImage) -> usize {
        if let Some(rep) = image.bitmap_rep {
            return rep
                .pixels_wide
                .saturating_mul(rep.pixels_high)
                .saturating_mul(rep.bits_per_pixel)
                / 8;
        }
        let w = image.size.width.max(0.0) as usize;
        let h = image.size.height.max(0.0) as usize;
        w.saturating_mul(h).saturating_mul(4)
    }

    /// Removes stored `.jpg` thumbnails older than `K_VLC_THUMBNAIL_CACHE_MAXIMUM_AGE` (`-pruneStoredThumbnailCache`).
    pub fn prune_stored_thumbnail_cache(&self) {
        self.prune_stored_thumbnail_cache_at(SystemTime::now());
    }

    /// Deterministic testable variant of `prune_stored_thumbnail_cache` using an explicit `now`.
    pub fn prune_stored_thumbnail_cache_at(&self, now: SystemTime) {
        let Some(dir) = &self.thumbnail_cache_directory else {
            return;
        };
        let _guard = lock_unpoisoned(&self.prune_lock);
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let max_age = Duration::from_secs_f64(K_VLC_THUMBNAIL_CACHE_MAXIMUM_AGE);

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("jpg") {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if let Ok(age) = now.duration_since(modified) {
                if age > max_age {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }

    /// Computes the deterministic thumbnail cache path for an input item (`-thumbnailPathForInputItem:cacheKey:`).
    pub fn thumbnail_path_for_input_item(
        &self,
        input_item: &VlcInputItem,
        cache_key: &str,
    ) -> Option<PathBuf> {
        let dir = self.thumbnail_cache_directory.as_ref()?;
        if input_item.path.is_empty() || cache_key.is_empty() {
            return None;
        }

        let source_key = &input_item.path;
        let source_hash = thumbnail_hash_for_string(source_key);

        let (source_size, mod_secs) = match fs::metadata(&input_item.path) {
            Ok(meta) => {
                let len = meta.len();
                let secs = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                (len, secs)
            }
            Err(_) => (0_u64, 0.0_f64),
        };

        let identifier = format!(
            "{source_key}-{cache_key}-{source_size}-{mod_secs:.6}-{}x{}-{:.6}",
            K_VLC_DESIRED_THUMBNAIL_WIDTH,
            K_VLC_DESIRED_THUMBNAIL_HEIGHT,
            K_VLC_DEFAULT_THUMBNAIL_POSITION
        );
        let thumbnail_hash = thumbnail_hash_for_string(&identifier);
        Some(dir.join(format!("{source_hash}-{thumbnail_hash}.jpg")))
    }

    /// Removes stale cached thumbnails matching the input item's source hash except `keeping_path`.
    pub fn remove_stale_thumbnail_files_for_input_item(
        &self,
        input_item: &VlcInputItem,
        cache_key: &str,
        keeping_path: &Path,
    ) {
        let Some(dir) = &self.thumbnail_cache_directory else {
            return;
        };
        if input_item.path.is_empty() || cache_key.is_empty() {
            return;
        }

        let source_prefix = format!("{}-", thumbnail_hash_for_string(&input_item.path));
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !file_name.starts_with(&source_prefix)
                || path.extension().and_then(|s| s.to_str()) != Some("jpg")
            {
                continue;
            }
            if path != keeping_path {
                let _ = fs::remove_file(&path);
            }
        }
    }

    /// Loads a cached thumbnail from disk for `input_item`, pruning stale versions (`-thumbnailFromCacheForInputItem:cacheKey:`).
    pub fn thumbnail_from_cache_for_input_item(
        &self,
        input_item: &VlcInputItem,
        cache_key: &str,
    ) -> Option<VlcImage> {
        let thumbnail_path = self.thumbnail_path_for_input_item(input_item, cache_key)?;
        self.remove_stale_thumbnail_files_for_input_item(input_item, cache_key, &thumbnail_path);

        let image = self.backend.load_image_from_file(&thumbnail_path);
        if image.is_none() && thumbnail_path.exists() {
            let _ = fs::remove_file(&thumbnail_path);
        }
        image
    }

    /// Invalidates cached image when a media library thumbnail is generated (`-mediaItemThumbnailGenerated:`).
    pub fn media_item_thumbnail_generated(&self, media_item: Option<&MediaLibraryItem>) {
        self.invalidate_media_item_cache(media_item);
    }

    /// Invalidates cached image when a media library item is updated (`-mediaItemUpdated:`).
    pub fn media_item_updated(&self, media_item: Option<&MediaLibraryItem>) {
        self.invalidate_media_item_cache(media_item);
    }

    fn invalidate_media_item_cache(&self, media_item: Option<&MediaLibraryItem>) {
        let Some(item) = media_item else {
            return;
        };
        let Some(artwork_mrl) = item.small_artwork_mrl.as_deref() else {
            return;
        };
        let mut state = lock_unpoisoned(&self.state);
        state.image_cache.remove(artwork_mrl);
    }

    /// Resolves thumbnail for a media library item (`+[VLCLibraryImageCache thumbnailForLibraryItem:withCompletion:]`).
    pub fn thumbnail_for_library_item(
        &self,
        library_item: &MediaLibraryItem,
        completion_handler: ImageCompletion,
    ) {
        match library_item.kind {
            LibraryItemKind::Album | LibraryItemKind::MediaItem => {
                self.image_for_library_item(library_item, completion_handler);
            }
            LibraryItemKind::Artist
                if library_item.small_artwork_generated
                    && library_item
                        .small_artwork_mrl
                        .as_deref()
                        .is_some_and(|s| !s.is_empty()) =>
            {
                let img = self.resolve_image_for_library_item(library_item);
                if !img.is_no_art {
                    completion_handler(&img);
                    return;
                }
                self.composite_thumbnail_for_library_item(library_item, completion_handler);
            }
            _ => {
                self.composite_thumbnail_for_library_item(library_item, completion_handler);
            }
        }
    }

    /// Resolves thumbnail for an input item (`+[VLCLibraryImageCache thumbnailForInputItem:withCompletion:]`).
    pub fn thumbnail_for_input_item(
        &self,
        input_item: &VlcInputItem,
        completion_handler: ImageCompletion,
    ) {
        self.image_for_input_item(input_item, completion_handler);
    }

    /// Resolves thumbnail for a play queue item (`+[VLCLibraryImageCache thumbnailForPlayQueueItem:withCompletion:]`).
    pub fn thumbnail_for_play_queue_item(
        &self,
        play_queue_item: &PlayQueueItem,
        completion_handler: ImageCompletion,
    ) {
        if let Some(media_item) = &play_queue_item.media_library_item {
            if media_item.small_artwork_generated
                && media_item
                    .small_artwork_mrl
                    .as_deref()
                    .is_some_and(|s| !s.is_empty())
            {
                self.thumbnail_for_library_item(media_item, completion_handler);
                return;
            }
        }

        self.thumbnail_for_input_item(&play_queue_item.input_item, completion_handler);
    }

    fn resolve_image_for_library_item(&self, library_item: &MediaLibraryItem) -> VlcImage {
        if let Some(artwork_mrl) = library_item.small_artwork_mrl.as_deref() {
            let cached = {
                let mut state = lock_unpoisoned(&self.state);
                state.image_cache.get(artwork_mrl)
            };
            if let Some(cached_image) = cached {
                return cached_image;
            }
        }

        if library_item.small_artwork_generated {
            if let Some(artwork_mrl) = library_item.small_artwork_mrl.as_deref() {
                if let Some(img) = self
                    .backend
                    .downsample_image_from_url(artwork_mrl, K_VLC_DESIRED_THUMBNAIL_WIDTH)
                {
                    let cost = Self::cost_for_image(&img);
                    let mut state = lock_unpoisoned(&self.state);
                    state
                        .image_cache
                        .insert(artwork_mrl.to_string(), img.clone(), cost);
                    return img;
                }
                return self.no_art_image.clone();
            }
        }

        if library_item.kind == LibraryItemKind::MediaItem
            && library_item.media_type != MediaLibraryMediaType::Audio
        {
            self.generate_thumbnail_for_media_item(library_item.library_id);
        }
        self.no_art_image.clone()
    }

    /// Fetches or generates artwork for a media library item (`-imageForLibraryItem:withCompletion:`).
    pub fn image_for_library_item(
        &self,
        library_item: &MediaLibraryItem,
        completion_handler: ImageCompletion,
    ) {
        let image = self.resolve_image_for_library_item(library_item);
        completion_handler(&image);
    }

    /// Triggers thumbnail generation on the VLC media library (`-generateThumbnailForMediaItem:`).
    pub fn generate_thumbnail_for_media_item(&self, media_id: i64) {
        self.backend.generate_media_library_thumbnail(
            media_id,
            K_VLC_DESIRED_THUMBNAIL_WIDTH,
            K_VLC_DESIRED_THUMBNAIL_HEIGHT,
            K_VLC_DEFAULT_THUMBNAIL_POSITION,
        );
    }

    fn resolve_image_for_country_code(&self, country_code: &str) -> Option<VlcImage> {
        let normalized = country_code.to_ascii_uppercase();
        let cache_key = format!("flag://{normalized}");

        if let Some(cached) = {
            let mut state = lock_unpoisoned(&self.state);
            state.image_cache.get(&cache_key)
        } {
            return Some(cached);
        }

        let size = ImageSize::new(
            f64::from(K_VLC_DESIRED_THUMBNAIL_WIDTH),
            f64::from(K_VLC_DESIRED_THUMBNAIL_HEIGHT),
        );
        let image = self.backend.flag_image_for_country_code(&normalized, size);
        if let Some(img) = image {
            let cost = Self::cost_for_image(&img);
            let mut state = lock_unpoisoned(&self.state);
            state.image_cache.insert(cache_key, img.clone(), cost);
            Some(img)
        } else {
            None
        }
    }

    /// Fetches or generates a country flag image for a radio station (`-imageForCountryCode:withCompletion:`).
    pub fn image_for_country_code(
        &self,
        country_code: &str,
        completion_handler: OptionalImageCompletion,
    ) {
        let image = self.resolve_image_for_country_code(country_code);
        completion_handler(image.as_ref());
    }

    /// Fetches or generates an image for an input item (`-imageForInputItem:withCompletion:`).
    pub fn image_for_input_item(
        &self,
        input_item: &VlcInputItem,
        completion_handler: ImageCompletion,
    ) {
        let cache_key = match input_item.artwork_url.as_deref() {
            Some(url) if Self::artwork_url_requires_remote_fetch(url) => url,
            _ => &input_item.mrl,
        };

        if let Some(cached) = {
            let mut state = lock_unpoisoned(&self.state);
            state.image_cache.get(cache_key)
        } {
            completion_handler(&cached);
            return;
        }

        self.generate_image_for_input_item(input_item, completion_handler);
    }

    /// Coalesces and executes a remote HTTP(S) artwork fetch (`-fetchRemoteArtwork:forCacheKey:withCompletion:`).
    pub fn fetch_remote_artwork(
        &self,
        url: &str,
        cache_key: &str,
        completion_handler: ImageCompletion,
    ) {
        {
            let mut state = lock_unpoisoned(&self.state);
            if let Some(pending) = state.pending_remote_artwork_requests.get_mut(cache_key) {
                pending.push(completion_handler);
                return;
            }
            state
                .pending_remote_artwork_requests
                .insert(cache_key.to_string(), vec![completion_handler]);
        }

        let mut image: Option<VlcImage> = None;
        if let Ok((response, data)) = self.backend.fetch_remote_data(url) {
            if Self::remote_artwork_response_can_contain_image(&response) && !data.is_empty() {
                image = self
                    .backend
                    .downsample_image_from_data(&data, K_VLC_DESIRED_THUMBNAIL_WIDTH);
            }
        }

        if let Some(ref img) = image {
            let cost = Self::cost_for_image(img);
            let mut state = lock_unpoisoned(&self.state);
            state
                .image_cache
                .insert(cache_key.to_string(), img.clone(), cost);
        }

        let handlers = {
            let mut state = lock_unpoisoned(&self.state);
            state
                .pending_remote_artwork_requests
                .remove(cache_key)
                .unwrap_or_default()
        };

        let artwork = image.as_ref().unwrap_or(&self.no_art_image);
        for handler in handlers {
            handler(artwork);
        }
    }

    /// Generates artwork for an input item via URL, disk cache, VLC thumbnailer, or QuickLook (`-generateArtworkForInputItem:withCompletion:`).
    pub fn generate_artwork_for_input_item(
        &self,
        input_item: &VlcInputItem,
        completion_handler: ImageCompletion,
    ) {
        let artwork_url = input_item.artwork_url.as_deref();
        let memory_cache_key = &input_item.mrl;

        if let Some(url) = artwork_url {
            if Self::artwork_url_requires_remote_fetch(url) {
                self.fetch_remote_artwork(url, url, completion_handler);
                return;
            }
            if let Some(image) = self
                .backend
                .downsample_image_from_url(url, K_VLC_DESIRED_THUMBNAIL_WIDTH)
            {
                let cost = Self::cost_for_image(&image);
                {
                    let mut state = lock_unpoisoned(&self.state);
                    state
                        .image_cache
                        .insert(memory_cache_key.to_string(), image.clone(), cost);
                }
                completion_handler(&image);
                return;
            }
        }

        let image_size = ImageSize::new(
            f64::from(K_VLC_DESIRED_THUMBNAIL_WIDTH),
            f64::from(K_VLC_DESIRED_THUMBNAIL_HEIGHT),
        );

        if input_item.input_type == InputItemType::File
            && !input_item.is_stream
            && self.backend.input_item_playable(&input_item.path)
        {
            if let Some(cached_thumbnail) =
                self.thumbnail_from_cache_for_input_item(input_item, memory_cache_key)
            {
                let cost = Self::cost_for_image(&cached_thumbnail);
                {
                    let mut state = lock_unpoisoned(&self.state);
                    state.image_cache.insert(
                        memory_cache_key.to_string(),
                        cached_thumbnail.clone(),
                        cost,
                    );
                }
                completion_handler(&cached_thumbnail);
                return;
            }

            let sync_slot: Arc<Mutex<Option<Option<VlcImage>>>> = Arc::new(Mutex::new(None));
            let slot_clone = Arc::clone(&sync_slot);
            self.generate_vlc_thumbnail_for_input_item(
                input_item,
                memory_cache_key,
                Box::new(move |thumb| {
                    *lock_unpoisoned(&slot_clone) = Some(thumb.cloned());
                }),
            );

            let maybe_completed = lock_unpoisoned(&sync_slot).take();
            if let Some(generated) = maybe_completed {
                if let Some(thumbnail) = generated {
                    let cost = Self::cost_for_image(&thumbnail);
                    {
                        let mut state = lock_unpoisoned(&self.state);
                        state.image_cache.insert(
                            memory_cache_key.to_string(),
                            thumbnail.clone(),
                            cost,
                        );
                    }
                    completion_handler(&thumbnail);
                    return;
                }

                self.finish_with_quicklook_or_no_art(
                    input_item,
                    memory_cache_key,
                    image_size,
                    completion_handler,
                );
                return;
            }

            // Async thumbnailer request is still pending; caller will observe completion
            // when `thumbnail_request_did_finish` runs.
            return;
        }

        if input_item.is_stream || input_item.path.is_empty() {
            completion_handler(&self.no_art_image);
            return;
        }

        self.finish_with_quicklook_or_no_art(
            input_item,
            memory_cache_key,
            image_size,
            completion_handler,
        );
    }

    fn finish_with_quicklook_or_no_art(
        &self,
        input_item: &VlcInputItem,
        memory_cache_key: &str,
        image_size: ImageSize,
        completion_handler: ImageCompletion,
    ) {
        if let Some(quicklook_thumbnail) = self.backend.quicklook_thumbnail(input_item, image_size)
        {
            let cost = Self::cost_for_image(&quicklook_thumbnail);
            {
                let mut state = lock_unpoisoned(&self.state);
                state.image_cache.insert(
                    memory_cache_key.to_string(),
                    quicklook_thumbnail.clone(),
                    cost,
                );
            }
            completion_handler(&quicklook_thumbnail);
        } else {
            completion_handler(&self.no_art_image);
        }
    }

    /// Resolves radio flag artwork if applicable, falling back to input artwork (`-generateImageForInputItem:withCompletion:`).
    pub fn generate_image_for_input_item(
        &self,
        input_item: &VlcInputItem,
        completion_handler: ImageCompletion,
    ) {
        let Some(country_code) = input_item.radio_country_code_for_flag_artwork.as_deref() else {
            self.generate_artwork_for_input_item(input_item, completion_handler);
            return;
        };

        if let Some(flag_image) = self.resolve_image_for_country_code(country_code) {
            completion_handler(&flag_image);
            return;
        }

        self.generate_artwork_for_input_item(input_item, completion_handler);
    }

    /// Submits or coalesces a VLC preparser thumbnail-to-file request (`-generateVLCThumbnailForInputItem:cacheKey:completion:`).
    pub fn generate_vlc_thumbnail_for_input_item(
        &self,
        input_item: &VlcInputItem,
        cache_key: &str,
        completion: ThumbnailCompletion,
    ) {
        let thumbnail_path = self.thumbnail_path_for_input_item(input_item, cache_key);

        {
            let mut state = lock_unpoisoned(&self.state);
            if let Some(existing) = state.pending_thumbnail_requests.get_mut(cache_key) {
                existing.completion_handlers.push(completion);
                return;
            }

            let request = ThumbnailRequest {
                cache_key: cache_key.to_string(),
                thumbnail_path: thumbnail_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned()),
                completion_handlers: vec![completion],
            };
            state
                .pending_thumbnail_requests
                .insert(cache_key.to_string(), request);
        }

        let Some(path) = thumbnail_path else {
            self.thumbnail_request_did_finish(cache_key, VLC_EGENERIC, &[]);
            return;
        };

        let arg = ThumbnailerArg::default();
        let output = ThumbnailerOutput {
            format: ThumbnailerFormat::Jpeg,
            width: K_VLC_DESIRED_THUMBNAIL_WIDTH,
            height: K_VLC_DESIRED_THUMBNAIL_HEIGHT,
            crop: true,
            file_path: path.to_string_lossy().into_owned(),
            creat_mode: 0o600,
        };

        match self
            .backend
            .submit_preparser_thumbnail(input_item, &arg, &output)
        {
            Ok(true) => {
                self.thumbnail_request_did_finish(cache_key, VLC_SUCCESS, &[true]);
            }
            Ok(false) => {
                // Async completion will invoke `thumbnail_request_did_finish`.
            }
            Err(_) => {
                self.thumbnail_request_did_finish(cache_key, VLC_EGENERIC, &[]);
            }
        }
    }

    /// Completes a pending thumbnail request and notifies all coalesced handlers (`-thumbnailRequest:didFinishWithStatus:results:resultCount:`).
    pub fn thumbnail_request_did_finish(&self, cache_key: &str, status: i32, results: &[bool]) {
        let Some(request) = ({
            let mut state = lock_unpoisoned(&self.state);
            state.pending_thumbnail_requests.remove(cache_key)
        }) else {
            return;
        };

        if status == VLC_STATUS_EINTR {
            for completion in request.completion_handlers {
                completion(None);
            }
            return;
        }

        let mut image: Option<VlcImage> = None;
        if status == VLC_SUCCESS && results.len() == 1 && results[0] {
            if let Some(path_str) = request.thumbnail_path.as_deref() {
                image = self.backend.load_image_from_file(Path::new(path_str));
            }
        }

        if image.is_none() {
            if let Some(path_str) = request.thumbnail_path.as_deref() {
                let _ = fs::remove_file(path_str);
            }
        }

        for completion in request.completion_handlers {
            completion(image.as_ref());
        }
    }

    /// Builds a composite grid thumbnail from up to 4 unique media items (`-compositeThumbnailForLibraryItem:withCompletion:`).
    pub fn composite_thumbnail_for_library_item(
        &self,
        library_item: &MediaLibraryItem,
        completion_handler: ImageCompletion,
    ) {
        let mut seen_mrls = HashSet::new();
        let mut unique_items =
            Vec::with_capacity(K_VLC_COMPOSITE_IMAGE_DEFAULT_COMPOSITED_GRID_ITEM_COUNT);

        library_item.enumerate_media_items(|item| {
            if unique_items.len() == K_VLC_COMPOSITE_IMAGE_DEFAULT_COMPOSITED_GRID_ITEM_COUNT {
                return false;
            }
            let Some(mrl) = item.small_artwork_mrl.as_deref() else {
                return true;
            };
            if !seen_mrls.insert(mrl.to_string()) {
                return true;
            }
            unique_items.push(item.clone());
            true
        });

        if unique_items.is_empty() {
            completion_handler(&self.no_art_image);
            return;
        }

        let mut item_images = Vec::with_capacity(unique_items.len());
        for item in &unique_items {
            let img = self.resolve_image_for_library_item(item);
            if !img.is_no_art && img != self.no_art_image {
                item_images.push(img);
            }
        }

        if item_images.is_empty() {
            completion_handler(&self.no_art_image);
            return;
        }

        let size = ImageSize::new(
            f64::from(K_VLC_DESIRED_THUMBNAIL_WIDTH),
            f64::from(K_VLC_DESIRED_THUMBNAIL_HEIGHT),
        );
        let frames = frames_for_composite_image_square_grid(
            item_images.len(),
            size,
            K_VLC_COMPOSITE_IMAGE_DEFAULT_COMPOSITED_GRID_ITEM_COUNT,
        );
        let composite = self.backend.composite_image(&item_images, &frames, size);
        completion_handler(&composite);
    }

    /// Returns the current number of cached images in memory.
    pub fn memory_cache_len(&self) -> usize {
        lock_unpoisoned(&self.state).image_cache.len()
    }

    /// Returns the current estimated byte cost of cached images in memory.
    pub fn memory_cache_cost(&self) -> usize {
        lock_unpoisoned(&self.state).image_cache.total_cost()
    }
}

/// Computes tile frames for a square composite artwork grid (`+[NSImage framesForCompositeImageSquareGridWithImages:size:gridItemCount:]`).
pub fn frames_for_composite_image_square_grid(
    image_count: usize,
    size: ImageSize,
    grid_item_count: usize,
) -> Vec<ImageRect> {
    let effective_count = image_count.min(grid_item_count);
    if effective_count == 0 {
        return Vec::new();
    }

    let w = size.width;
    let h = size.height;
    let half_w = w / 2.0;
    let half_h = h / 2.0;

    match effective_count {
        1 => vec![ImageRect {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
        }],
        2 => vec![
            ImageRect {
                x: 0.0,
                y: 0.0,
                width: half_w,
                height: h,
            },
            ImageRect {
                x: half_w,
                y: 0.0,
                width: half_w,
                height: h,
            },
        ],
        3 => vec![
            ImageRect {
                x: 0.0,
                y: 0.0,
                width: half_w,
                height: h,
            },
            ImageRect {
                x: half_w,
                y: half_h,
                width: half_w,
                height: half_h,
            },
            ImageRect {
                x: half_w,
                y: 0.0,
                width: half_w,
                height: half_h,
            },
        ],
        _ => vec![
            ImageRect {
                x: 0.0,
                y: half_h,
                width: half_w,
                height: half_h,
            },
            ImageRect {
                x: half_w,
                y: half_h,
                width: half_w,
                height: half_h,
            },
            ImageRect {
                x: 0.0,
                y: 0.0,
                width: half_w,
                height: half_h,
            },
            ImageRect {
                x: half_w,
                y: 0.0,
                width: half_w,
                height: half_h,
            },
        ],
    }
}

/// Computes lowercase MD5 hex digest matching `thumbnailHashForString` / `vlc_hash_md5`.
pub fn thumbnail_hash_for_string(input: &str) -> String {
    md5_hex(input.as_bytes())
}

/// Pure-Rust RFC 1321 MD5 implementation returning lowercase hexadecimal string.
pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20,
        5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6,
        10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in padded.chunks_exact(64) {
        let mut m = [0_u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let idx = i * 4;
            *word = u32::from_le_bytes([
                chunk[idx],
                chunk[idx + 1],
                chunk[idx + 2],
                chunk[idx + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0_u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());

    let mut out = String::with_capacity(32);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn strip_file_scheme(url: &str) -> Option<&Path> {
    if let Some(rest) = url.strip_prefix("file://") {
        if rest.is_empty() {
            return None;
        }
        return Some(Path::new(rest));
    }
    if url.contains("://") {
        return None;
    }
    Some(Path::new(url))
}

fn default_user_thumbnail_cache_dir() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("HOME") {
        return Some(PathBuf::from(home).join(".cache/vlc/macosx-thumbnails"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(local).join("vlc/cache/macosx-thumbnails"));
    }
    None
}

#[cfg(unix)]
fn set_directory_permissions_0700(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn set_directory_permissions_0700(_dir: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[test]
    fn md5_and_url_response_helpers_match_vlc_rules() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(thumbnail_hash_for_string("vlc"), md5_hex(b"vlc"));

        assert!(VLCLibraryImageCache::artwork_url_requires_remote_fetch(
            "https://example.org/cover.jpg"
        ));
        assert!(VLCLibraryImageCache::artwork_url_requires_remote_fetch(
            "http://example.org/cover.png"
        ));
        assert!(!VLCLibraryImageCache::artwork_url_requires_remote_fetch(
            "file:///tmp/cover.jpg"
        ));

        assert!(
            VLCLibraryImageCache::remote_artwork_response_can_contain_image(
                &RemoteArtworkResponse {
                    status_code: Some(200),
                    mime_type: Some("image/jpeg".to_string()),
                }
            )
        );
        assert!(
            VLCLibraryImageCache::remote_artwork_response_can_contain_image(
                &RemoteArtworkResponse {
                    status_code: Some(204),
                    mime_type: Some("application/octet-stream".to_string()),
                }
            )
        );
        assert!(
            !VLCLibraryImageCache::remote_artwork_response_can_contain_image(
                &RemoteArtworkResponse {
                    status_code: Some(404),
                    mime_type: Some("image/png".to_string()),
                }
            )
        );
        assert!(
            !VLCLibraryImageCache::remote_artwork_response_can_contain_image(
                &RemoteArtworkResponse {
                    status_code: Some(200),
                    mime_type: Some("text/html".to_string()),
                }
            )
        );
    }

    #[test]
    fn bounded_cache_eviction_and_image_cost_accounting() {
        let img = VlcImage::from_bitmap(100, 50, 32, vec![1, 2, 3]);
        assert_eq!(
            VLCLibraryImageCache::cost_for_image(&img),
            100 * 50 * 32 / 8
        );

        let no_bitmap = VlcImage {
            size: ImageSize::new(10.0, 20.0),
            bitmap_rep: None,
            data: Vec::new(),
            is_no_art: false,
            source_tag: None,
        };
        assert_eq!(
            VLCLibraryImageCache::cost_for_image(&no_bitmap),
            10 * 20 * 4
        );

        let mut cache = BoundedImageCache::new(2, 50_000);
        cache.insert("k1".into(), img.clone(), 20_000);
        cache.insert("k2".into(), img.clone(), 20_000);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.total_cost(), 40_000);

        // Touch k1 so k2 is evicted on k3 insert
        assert!(cache.get("k1").is_some());
        cache.insert("k3".into(), img, 20_000);
        assert_eq!(cache.len(), 2);
        assert!(cache.get("k2").is_none());
        assert!(cache.get("k1").is_some());
        assert!(cache.get("k3").is_some());
    }

    #[test]
    fn remote_artwork_coalescing_and_caching() {
        struct MockRemoteBackend {
            fetches: AtomicUsize,
        }
        impl ImageCacheBackend for MockRemoteBackend {
            fn fetch_remote_data(&self, _url: &str) -> VlcResult<(RemoteArtworkResponse, Vec<u8>)> {
                self.fetches.fetch_add(1, Ordering::SeqCst);
                Ok((
                    RemoteArtworkResponse {
                        status_code: Some(200),
                        mime_type: Some("image/png".to_string()),
                    },
                    vec![0x89, 0x50, 0x4E, 0x47],
                ))
            }
        }

        let backend = Arc::new(MockRemoteBackend {
            fetches: AtomicUsize::new(0),
        });
        let cache = VLCLibraryImageCache::with_thumbnail_cache_directory(None, backend.clone());

        let item = VlcInputItem {
            mrl: "file:///music/track.mp3".to_string(),
            path: "/music/track.mp3".to_string(),
            artwork_url: Some("https://cdn.example.org/art.png".to_string()),
            input_type: InputItemType::File,
            is_stream: false,
            radio_country_code_for_flag_artwork: None,
        };

        let first_is_no_art = Arc::new(AtomicBool::new(true));
        let first_flag = Arc::clone(&first_is_no_art);
        cache.thumbnail_for_input_item(
            &item,
            Box::new(move |img| {
                first_flag.store(img.is_no_art, Ordering::SeqCst);
            }),
        );
        assert!(!first_is_no_art.load(Ordering::SeqCst));
        assert_eq!(backend.fetches.load(Ordering::SeqCst), 1);

        // Second lookup must hit memory cache without issuing a second network fetch.
        let second_is_no_art = Arc::new(AtomicBool::new(true));
        let second_flag = Arc::clone(&second_is_no_art);
        cache.thumbnail_for_input_item(
            &item,
            Box::new(move |img| {
                second_flag.store(img.is_no_art, Ordering::SeqCst);
            }),
        );
        assert!(!second_is_no_art.load(Ordering::SeqCst));
        assert_eq!(backend.fetches.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn composite_grid_and_thumbnail_request_lifecycle() {
        let frames_1 = frames_for_composite_image_square_grid(1, ImageSize::new(512.0, 512.0), 4);
        assert_eq!(frames_1.len(), 1);
        assert_eq!(frames_1[0].width, 512.0);

        let frames_4 = frames_for_composite_image_square_grid(4, ImageSize::new(512.0, 512.0), 4);
        assert_eq!(frames_4.len(), 4);
        assert_eq!(frames_4[0].width, 256.0);
        assert_eq!(frames_4[0].height, 256.0);

        struct MockAsyncThumbnailBackend;
        impl ImageCacheBackend for MockAsyncThumbnailBackend {
            fn submit_preparser_thumbnail(
                &self,
                _input_item: &VlcInputItem,
                _arg: &ThumbnailerArg,
                _output: &ThumbnailerOutput,
            ) -> VlcResult<bool> {
                Ok(false)
            }
        }

        let temp_dir = std::env::temp_dir().join("vlc_image_cache_unit_test_dir");
        let cache = VLCLibraryImageCache::with_thumbnail_cache_directory(
            Some(&temp_dir),
            Arc::new(MockAsyncThumbnailBackend),
        );
        let input = VlcInputItem {
            mrl: "file:///videos/sample.mkv".to_string(),
            path: "/videos/sample.mkv".to_string(),
            artwork_url: None,
            input_type: InputItemType::File,
            is_stream: false,
            radio_country_code_for_flag_artwork: None,
        };

        // Coalesce two handlers and complete with -EINTR -> both receive None.
        let calls = Arc::new(AtomicUsize::new(0));
        let got_some = Arc::new(AtomicBool::new(false));
        for _ in 0..2 {
            let calls_c = Arc::clone(&calls);
            let got_some_c = Arc::clone(&got_some);
            cache.generate_vlc_thumbnail_for_input_item(
                &input,
                "sample-key",
                Box::new(move |img| {
                    calls_c.fetch_add(1, Ordering::SeqCst);
                    if img.is_some() {
                        got_some_c.store(true, Ordering::SeqCst);
                    }
                }),
            );
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        cache.thumbnail_request_did_finish("sample-key", VLC_STATUS_EINTR, &[]);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert!(!got_some.load(Ordering::SeqCst));
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
