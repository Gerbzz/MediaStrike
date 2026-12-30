//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryImageCacheTest.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibraryImageCacheTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC headers and crate license)
//!
//! Provides self-contained artist thumbnail selection test doubles, PNG fixture generation,
//! composite image test composition stubs, and the `VlcLibraryImageCacheTest` harness.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Pixel dimension (width and height) for stored artist profile fixture PNGs (`VLCArtistProfilePixels`).
pub const VLC_ARTIST_PROFILE_PIXELS: usize = 32;

/// Pixel dimension (width and height) for track artwork fixture PNGs (`VLCTrackArtworkPixels`).
pub const VLC_TRACK_ARTWORK_PIXELS: usize = 48;

/// Maximum thumbnail pixel dimension used when downsampling (`kVLCDesiredThumbnailWidth`).
pub const VLC_DESIRED_THUMBNAIL_WIDTH: u32 = 512;

/// Default grid item count for composite artist thumbnails (`kVLCCompositeImageDefaultCompositedGridItemCount`).
pub const VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT: usize = 4;

/// Small thumbnail slot index (`VLC_ML_THUMBNAIL_SMALL`).
pub const VLC_ML_THUMBNAIL_SMALL: usize = 0;

/// Total thumbnail slots per media library record (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
static FIXTURE_SEQ: AtomicU64 = AtomicU64::new(1);

/// 2D point matching AppKit `NSPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };
}

/// 2D size matching AppKit `NSSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn equals(self, other: Self) -> bool {
        (self.width - other.width).abs() < f64::EPSILON
            && (self.height - other.height).abs() < f64::EPSILON
    }
}

/// Rectangle matching AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

/// Media type enum matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Thumbnail descriptor matching `vlc_ml_thumbnail_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status_available: bool,
}

/// Artist record matching `vlc_ml_artist_t` fields exercised by the test.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlArtistData {
    pub name: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

impl Default for VlcMlArtistData {
    fn default() -> Self {
        Self {
            name: String::new(),
            thumbnails: [VlcMlThumbnail::default(), VlcMlThumbnail::default()],
        }
    }
}

/// Decoded image representation mirroring `NSImage` in `VLCLibraryImageCacheTest`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcImage {
    pub size: NsSize,
    pub is_no_art: bool,
    pub raw_bytes: Vec<u8>,
}

impl VlcImage {
    pub fn no_art() -> Self {
        Self {
            size: NsSize::ZERO,
            is_no_art: true,
            raw_bytes: Vec::new(),
        }
    }

    pub fn from_png_bytes(bytes: &[u8], max_pixel_size: u32) -> Option<Self> {
        let size = decode_png_dimensions(bytes)?;
        let capped = downsample_size(size, max_pixel_size);
        Some(Self {
            size: capped,
            is_no_art: false,
            raw_bytes: bytes.to_vec(),
        })
    }
}

fn downsample_size(size: NsSize, max_pixel_size: u32) -> NsSize {
    if max_pixel_size == 0 {
        return size;
    }
    let max_dim = size.width.max(size.height);
    let limit = max_pixel_size as f64;
    if max_dim <= limit || max_dim <= 0.0 {
        size
    } else {
        let scale = limit / max_dim;
        NsSize::new((size.width * scale).round(), (size.height * scale).round())
    }
}

/// Port of `NSImage (VLCImageCacheTestComposition)`:
/// returns the first decoded source image so tests can identify it by size.
pub struct VlcCompositeImageComposition;

impl VlcCompositeImageComposition {
    pub fn frames_for_composite_image_square_grid_with_images(
        _images: &[VlcImage],
        size: NsSize,
        _grid_item_count: usize,
    ) -> Vec<NsRect> {
        vec![NsRect {
            origin: NsPoint::ZERO,
            size,
        }]
    }

    pub fn composite_image_with_images(
        images: &[VlcImage],
        _frames: &[NsRect],
        _size: NsSize,
    ) -> Option<VlcImage> {
        images.first().cloned()
    }
}

/// Media library item classification matching the Objective-C runtime class checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcLibraryItemKind {
    MediaItem,
    Album,
    Artist,
}

/// Protocol equivalent of `VLCMediaLibraryItemProtocol` for image cache resolution.
pub trait VlcMediaLibraryItem {
    fn item_kind(&self) -> VlcLibraryItemKind;
    fn small_artwork_mrl(&self) -> Option<&str>;
    fn small_artwork_generated(&self) -> bool;
    fn media_type(&self) -> VlcMlMediaType {
        VlcMlMediaType::Unknown
    }
    fn enumerate_media_items(&mut self, _visitor: &mut dyn FnMut(&VlcArtworkTestTrack, &mut bool)) {}
}

/// Port of `VLCArtworkTestTrack : VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Default)]
pub struct VlcArtworkTestTrack {
    pub artwork_mrl: Option<String>,
}

impl VlcArtworkTestTrack {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn small_artwork_mrl(&self) -> Option<&str> {
        self.artwork_mrl.as_deref()
    }

    pub fn small_artwork_generated(&self) -> bool {
        true
    }

    pub fn media_type(&self) -> VlcMlMediaType {
        VlcMlMediaType::Audio
    }
}

impl VlcMediaLibraryItem for VlcArtworkTestTrack {
    fn item_kind(&self) -> VlcLibraryItemKind {
        VlcLibraryItemKind::MediaItem
    }

    fn small_artwork_mrl(&self) -> Option<&str> {
        self.small_artwork_mrl()
    }

    fn small_artwork_generated(&self) -> bool {
        self.small_artwork_generated()
    }

    fn media_type(&self) -> VlcMlMediaType {
        self.media_type()
    }
}

/// Port of `VLCArtworkTestArtist : VLCMediaLibraryArtist`.
#[derive(Debug, Clone)]
pub struct VlcArtworkTestArtist {
    pub artist_data: VlcMlArtistData,
    pub track: Option<VlcArtworkTestTrack>,
    pub media_enumeration_count: usize,
}

impl VlcArtworkTestArtist {
    pub fn init_with_artist(artist_data: VlcMlArtistData) -> Self {
        Self {
            artist_data,
            track: None,
            media_enumeration_count: 0,
        }
    }

    pub fn enumerate_media_items_with_block<F>(&mut self, mut block: F)
    where
        F: FnMut(&VlcArtworkTestTrack, &mut bool),
    {
        self.media_enumeration_count += 1;
        let mut stop = false;
        if let Some(ref track) = self.track {
            block(track, &mut stop);
        }
    }
}

impl VlcMediaLibraryItem for VlcArtworkTestArtist {
    fn item_kind(&self) -> VlcLibraryItemKind {
        VlcLibraryItemKind::Artist
    }

    fn small_artwork_mrl(&self) -> Option<&str> {
        self.artist_data.thumbnails[VLC_ML_THUMBNAIL_SMALL]
            .mrl
            .as_deref()
            .filter(|s| !s.is_empty())
    }

    fn small_artwork_generated(&self) -> bool {
        self.artist_data.thumbnails[VLC_ML_THUMBNAIL_SMALL].status_available
    }

    fn enumerate_media_items(&mut self, visitor: &mut dyn FnMut(&VlcArtworkTestTrack, &mut bool)) {
        self.enumerate_media_items_with_block(visitor);
    }
}

/// Completion context passed to thumbnail handlers, recording main-thread dispatch.
#[derive(Debug, Clone)]
pub struct VlcThumbnailCompletionContext {
    pub is_main_thread: bool,
}

/// Self-contained port of `VLCLibraryImageCache` covering the artist/track thumbnail
/// selection and composite fallback pipeline exercised by `VLCLibraryImageCacheTest.m`.
#[derive(Debug, Clone)]
pub struct VlcLibraryImageCache {
    image_cache: HashMap<String, VlcImage>,
    no_art_image: VlcImage,
    thumbnail_cache_directory: Option<PathBuf>,
}

impl Default for VlcLibraryImageCache {
    fn default() -> Self {
        Self::init_with_thumbnail_cache_directory(None)
    }
}

impl VlcLibraryImageCache {
    pub fn init_with_thumbnail_cache_directory(thumbnail_cache_directory: Option<PathBuf>) -> Self {
        Self {
            image_cache: HashMap::new(),
            no_art_image: VlcImage::no_art(),
            thumbnail_cache_directory,
        }
    }

    pub fn thumbnail_cache_directory(&self) -> Option<&Path> {
        self.thumbnail_cache_directory.as_deref()
    }

    pub fn downsampled_image_from_mrl(mrl: &str, max_pixel_size: u32) -> Option<VlcImage> {
        let path = file_url_to_path(mrl)?;
        let bytes = fs::read(path).ok()?;
        VlcImage::from_png_bytes(&bytes, max_pixel_size)
    }

    pub fn image_for_library_item(&mut self, library_item: &dyn VlcMediaLibraryItem) -> VlcImage {
        let artwork_mrl = library_item.small_artwork_mrl().map(str::to_owned);
        if let Some(ref mrl) = artwork_mrl {
            if let Some(cached) = self.image_cache.get(mrl) {
                return cached.clone();
            }
        }

        if library_item.small_artwork_generated() {
            if let Some(ref mrl) = artwork_mrl {
                if let Some(image) = Self::downsampled_image_from_mrl(mrl, VLC_DESIRED_THUMBNAIL_WIDTH) {
                    self.image_cache.insert(mrl.clone(), image.clone());
                    return image;
                }
            }
        }

        self.no_art_image.clone()
    }

    pub fn composite_thumbnail_for_library_item(
        &mut self,
        library_item: &mut dyn VlcMediaLibraryItem,
    ) -> VlcImage {
        let mut seen_mrls: HashSet<String> = HashSet::new();
        let mut unique_items: Vec<VlcArtworkTestTrack> =
            Vec::with_capacity(VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT);

        library_item.enumerate_media_items(&mut |item, stop| {
            if unique_items.len() == VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT {
                *stop = true;
                return;
            }
            let Some(mrl) = item.small_artwork_mrl() else {
                return;
            };
            if seen_mrls.contains(mrl) {
                return;
            }
            seen_mrls.insert(mrl.to_owned());
            unique_items.push(item.clone());
        });

        if unique_items.is_empty() {
            return self.no_art_image.clone();
        }

        let mut item_images: Vec<VlcImage> = Vec::with_capacity(unique_items.len());
        for item in &unique_items {
            let thumbnail = self.image_for_library_item(item);
            if !thumbnail.is_no_art {
                item_images.push(thumbnail);
            }
        }

        if item_images.is_empty() {
            return self.no_art_image.clone();
        }

        let size = NsSize::new(
            VLC_DESIRED_THUMBNAIL_WIDTH as f64,
            VLC_DESIRED_THUMBNAIL_WIDTH as f64,
        );
        let frames =
            VlcCompositeImageComposition::frames_for_composite_image_square_grid_with_images(
                &item_images,
                size,
                VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT,
            );
        VlcCompositeImageComposition::composite_image_with_images(&item_images, &frames, size)
            .unwrap_or_else(|| self.no_art_image.clone())
    }

    pub fn thumbnail_for_library_item<F>(
        &mut self,
        library_item: &mut dyn VlcMediaLibraryItem,
        mut completion_handler: F,
    ) where
        F: FnMut(&VlcImage, VlcThumbnailCompletionContext),
    {
        let ctx = VlcThumbnailCompletionContext {
            is_main_thread: true,
        };

        match library_item.item_kind() {
            VlcLibraryItemKind::Album | VlcLibraryItemKind::MediaItem => {
                let img = self.image_for_library_item(library_item);
                completion_handler(&img, ctx);
            }
            VlcLibraryItemKind::Artist => {
                let has_mrl = library_item
                    .small_artwork_mrl()
                    .is_some_and(|m| !m.is_empty());
                if library_item.small_artwork_generated() && has_mrl {
                    let thumbnail = self.image_for_library_item(library_item);
                    if !thumbnail.is_no_art {
                        completion_handler(&thumbnail, ctx);
                        return;
                    }
                }
                let composite = self.composite_thumbnail_for_library_item(library_item);
                completion_handler(&composite, ctx);
            }
        }
    }
}

/// Port of `VLCArtworkTestPNG(NSInteger size)`:
/// builds a valid 8-bit RGB PNG of `size x size` zero-filled pixels.
pub fn vlc_artwork_test_png(size: usize) -> VlcResult<Vec<u8>> {
    if size == 0 || size > u32::MAX as usize {
        return Err(VlcError::InvalidArg(format!(
            "invalid PNG dimension: {size}"
        )));
    }

    let dim = size as u32;
    let row_len = 1usize
        .checked_add(size.checked_mul(3).ok_or(VlcError::NoMem)?)
        .ok_or(VlcError::NoMem)?;
    let raw_len = size.checked_mul(row_len).ok_or(VlcError::NoMem)?;
    let raw = vec![0u8; raw_len];

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&dim.to_be_bytes());
    ihdr.extend_from_slice(&dim.to_be_bytes());
    ihdr.push(8); // bitsPerSample = 8
    ihdr.push(2); // colorType = 2 (RGB, samplesPerPixel = 3, hasAlpha = NO)
    ihdr.push(0); // compression method = deflate
    ihdr.push(0); // filter method = adaptive
    ihdr.push(0); // interlace method = none

    let idat = zlib_stored(&raw);

    let mut png = Vec::with_capacity(8 + 25 + 12 + idat.len() + 12);
    png.extend_from_slice(&PNG_SIGNATURE);
    write_png_chunk(&mut png, *b"IHDR", &ihdr);
    write_png_chunk(&mut png, *b"IDAT", &idat);
    write_png_chunk(&mut png, *b"IEND", &[]);
    Ok(png)
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    let len = data.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + raw.len() + (raw.len() / 65535 + 1) * 5 + 4);
    // CMF = 0x78 (Deflate, 32K window), FLG = 0x01 (FCHECK valid: 0x7801 % 31 == 0)
    out.push(0x78);
    out.push(0x01);

    if raw.is_empty() {
        out.push(0x01);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < raw.len() {
            let remaining = raw.len() - offset;
            let block_len = remaining.min(65535);
            let is_final = offset + block_len == raw.len();
            out.push(if is_final { 0x01 } else { 0x00 });
            let len_u16 = block_len as u16;
            out.extend_from_slice(&len_u16.to_le_bytes());
            out.extend_from_slice(&(!len_u16).to_le_bytes());
            out.extend_from_slice(&raw[offset..offset + block_len]);
            offset += block_len;
        }
    }

    let adler = adler32(raw);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + u32::from(b)) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Decodes and validates a PNG header + chunk CRCs, returning `NsSize` on valid PNGs.
pub fn decode_png_dimensions(bytes: &[u8]) -> Option<NsSize> {
    if bytes.len() < PNG_SIGNATURE.len() || !bytes.starts_with(&PNG_SIGNATURE) {
        return None;
    }

    let mut cursor = PNG_SIGNATURE.len();
    let mut dimensions: Option<(u32, u32)> = None;
    let mut saw_idat = false;
    let mut saw_iend = false;

    while cursor + 12 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[cursor..cursor + 4].try_into().ok()?) as usize;
        let type_start = cursor + 4;
        let data_start = cursor + 8;
        let data_end = data_start.checked_add(len)?;
        let crc_end = data_end.checked_add(4)?;
        if crc_end > bytes.len() {
            return None;
        }

        let chunk_type: [u8; 4] = bytes[type_start..data_start].try_into().ok()?;
        let expected_crc = u32::from_be_bytes(bytes[data_end..crc_end].try_into().ok()?);
        let actual_crc = crc32(&bytes[type_start..data_end]);
        if expected_crc != actual_crc {
            return None;
        }

        let chunk_data = &bytes[data_start..data_end];
        if &chunk_type == b"IHDR" {
            if dimensions.is_some() || chunk_data.len() != 13 {
                return None;
            }
            let width = u32::from_be_bytes(chunk_data[0..4].try_into().ok()?);
            let height = u32::from_be_bytes(chunk_data[4..8].try_into().ok()?);
            let bit_depth = chunk_data[8];
            let color_type = chunk_data[9];
            let compression = chunk_data[10];
            let filter = chunk_data[11];
            let interlace = chunk_data[12];
            if width == 0
                || height == 0
                || !matches!(bit_depth, 1 | 2 | 4 | 8 | 16)
                || !matches!(color_type, 0 | 2 | 3 | 4 | 6)
                || compression != 0
                || filter != 0
                || interlace > 1
            {
                return None;
            }
            dimensions = Some((width, height));
        } else if &chunk_type == b"IDAT" {
            dimensions?;
            saw_idat = true;
        } else if &chunk_type == b"IEND" {
            if len != 0 {
                return None;
            }
            saw_iend = true;
            cursor = crc_end;
            break;
        }

        cursor = crc_end;
    }

    if saw_idat && saw_iend && cursor == bytes.len() {
        let (w, h) = dimensions?;
        Some(NsSize::new(f64::from(w), f64::from(h)))
    } else {
        None
    }
}

/// Converts a local filesystem path into a `file://` MRL string.
pub fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'%' => encoded.push_str("%25"),
            b' ' => encoded.push_str("%20"),
            b if !b.is_ascii() || b.is_ascii_control() => {
                use std::fmt::Write as _;
                let _ = write!(encoded, "%{b:02X}");
            }
            _ => encoded.push(byte as char),
        }
    }
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Converts a `file://` MRL (or plain filesystem path) back into a `PathBuf`.
pub fn file_url_to_path(mrl: &str) -> Option<PathBuf> {
    let stripped = if let Some(rest) = mrl.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let bytes = rest.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            &rest[1..]
        } else {
            rest
        }
    } else if mrl.contains("://") {
        return None;
    } else {
        mrl
    };

    let decoded = percent_decode(stripped)?;
    Some(PathBuf::from(decoded))
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = (bytes[i + 1] as char).to_digit(16)? as u8;
            let lo = (bytes[i + 2] as char).to_digit(16)? as u8;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Port of `VLCLibraryImageCacheTest : VLCAppKitMockingTestCase`.
#[derive(Debug)]
pub struct VlcLibraryImageCacheTest {
    cache: VlcLibraryImageCache,
    fixture_directory: Option<PathBuf>,
    track: Option<VlcArtworkTestTrack>,
}

impl Default for VlcLibraryImageCacheTest {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryImageCacheTest {
    pub fn new() -> Self {
        Self {
            cache: VlcLibraryImageCache::init_with_thumbnail_cache_directory(None),
            fixture_directory: None,
            track: None,
        }
    }

    pub fn set_up(&mut self) -> VlcResult<()> {
        self.cache = VlcLibraryImageCache::init_with_thumbnail_cache_directory(None);

        let seq = FIXTURE_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "vlc-library-image-cache-test-{}-{}",
            std::process::id(),
            seq
        ));
        fs::create_dir(&dir).map_err(|e| VlcError::Io(e.to_string()))?;

        let track_path = dir.join("track.png");
        let track_png = vlc_artwork_test_png(VLC_TRACK_ARTWORK_PIXELS)?;
        fs::write(&track_path, &track_png).map_err(|e| VlcError::Io(e.to_string()))?;

        let mut track = VlcArtworkTestTrack::new();
        track.artwork_mrl = Some(path_to_file_url(&track_path));

        self.fixture_directory = Some(dir);
        self.track = Some(track);
        Ok(())
    }

    pub fn tear_down(&mut self) {
        if let Some(dir) = self.fixture_directory.take() {
            let _ = fs::remove_dir_all(dir);
        }
        self.track = None;
    }

    pub fn fixture_directory(&self) -> Option<&Path> {
        self.fixture_directory.as_deref()
    }

    pub fn artist_with_artwork_url(&self, artwork_url: Option<&Path>) -> VlcArtworkTestArtist {
        let mut artist_data = VlcMlArtistData {
            name: "Test artist".to_owned(),
            ..VlcMlArtistData::default()
        };
        if let Some(path) = artwork_url {
            artist_data.thumbnails[VLC_ML_THUMBNAIL_SMALL] = VlcMlThumbnail {
                mrl: Some(path_to_file_url(path)),
                status_available: true,
            };
        }
        let mut artist = VlcArtworkTestArtist::init_with_artist(artist_data);
        artist.track = self.track.clone();
        artist
    }

    pub fn thumbnail_size_for_artist(&mut self, artist: &mut VlcArtworkTestArtist) -> NsSize {
        let mut completed = false;
        let mut result_size = NsSize::ZERO;

        self.cache.thumbnail_for_library_item(artist, |image, ctx| {
            assert!(ctx.is_main_thread);
            assert!(!image.is_no_art);
            result_size = image.size;
            completed = true;
        });

        assert!(completed, "Artist thumbnail completion did not fire");
        result_size
    }

    /// Port of `testStoredArtistProfileTakesPrecedenceOverTrackArtwork`.
    pub fn test_stored_artist_profile_takes_precedence_over_track_artwork(
        &mut self,
    ) -> VlcResult<()> {
        let profile_path = self
            .fixture_directory
            .as_ref()
            .ok_or_else(|| VlcError::Generic("fixture directory not initialized".to_owned()))?
            .join("profile.png");
        let profile_png = vlc_artwork_test_png(VLC_ARTIST_PROFILE_PIXELS)?;
        fs::write(&profile_path, &profile_png).map_err(|e| VlcError::Io(e.to_string()))?;

        let mut artist = self.artist_with_artwork_url(Some(&profile_path));
        let size = self.thumbnail_size_for_artist(&mut artist);
        assert!(size.equals(NsSize::new(
            VLC_ARTIST_PROFILE_PIXELS as f64,
            VLC_ARTIST_PROFILE_PIXELS as f64
        )));
        assert_eq!(artist.media_enumeration_count, 0);
        Ok(())
    }

    /// Port of `testUnreadableArtistProfileFallsBackToTrackArtwork`.
    pub fn test_unreadable_artist_profile_falls_back_to_track_artwork(
        &mut self,
    ) -> VlcResult<()> {
        let corrupt_profile_path = self
            .fixture_directory
            .as_ref()
            .ok_or_else(|| VlcError::Generic("fixture directory not initialized".to_owned()))?
            .join("corrupt.png");
        fs::write(&corrupt_profile_path, b"invalid PNG")
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let mut artist = self.artist_with_artwork_url(Some(&corrupt_profile_path));
        let size = self.thumbnail_size_for_artist(&mut artist);
        assert!(size.equals(NsSize::new(
            VLC_TRACK_ARTWORK_PIXELS as f64,
            VLC_TRACK_ARTWORK_PIXELS as f64
        )));
        assert_eq!(artist.media_enumeration_count, 1);
        Ok(())
    }

    /// Port of `testArtistWithoutProfileFallsBackToTrackArtwork`.
    pub fn test_artist_without_profile_falls_back_to_track_artwork(&mut self) -> VlcResult<()> {
        let mut artist = self.artist_with_artwork_url(None);
        let size = self.thumbnail_size_for_artist(&mut artist);
        assert!(size.equals(NsSize::new(
            VLC_TRACK_ARTWORK_PIXELS as f64,
            VLC_TRACK_ARTWORK_PIXELS as f64
        )));
        assert_eq!(artist.media_enumeration_count, 1);
        Ok(())
    }
}

impl Drop for VlcLibraryImageCacheTest {
    fn drop(&mut self) {
        self.tear_down();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_artist_profile_takes_precedence_over_track_artwork() {
        let mut fixture = VlcLibraryImageCacheTest::new();
        fixture.set_up().expect("set_up succeeds");
        fixture
            .test_stored_artist_profile_takes_precedence_over_track_artwork()
            .expect("test succeeds");
        fixture.tear_down();
    }

    #[test]
    fn unreadable_artist_profile_falls_back_to_track_artwork() {
        let mut fixture = VlcLibraryImageCacheTest::new();
        fixture.set_up().expect("set_up succeeds");
        fixture
            .test_unreadable_artist_profile_falls_back_to_track_artwork()
            .expect("test succeeds");
        fixture.tear_down();
    }

    #[test]
    fn artist_without_profile_falls_back_to_track_artwork() {
        let mut fixture = VlcLibraryImageCacheTest::new();
        fixture.set_up().expect("set_up succeeds");
        fixture
            .test_artist_without_profile_falls_back_to_track_artwork()
            .expect("test succeeds");
        fixture.tear_down();
    }

    #[test]
    fn png_fixture_validation_and_composite_grid_stub_behavior() {
        let png_32 = vlc_artwork_test_png(VLC_ARTIST_PROFILE_PIXELS).expect("valid 32x32 PNG");
        let decoded = VlcImage::from_png_bytes(&png_32, VLC_DESIRED_THUMBNAIL_WIDTH)
            .expect("decodes generated PNG");
        assert!(decoded.size.equals(NsSize::new(32.0, 32.0)));
        assert!(!decoded.is_no_art);

        assert!(VlcImage::from_png_bytes(b"invalid PNG", VLC_DESIRED_THUMBNAIL_WIDTH).is_none());

        let grid_size = NsSize::new(512.0, 512.0);
        let frames =
            VlcCompositeImageComposition::frames_for_composite_image_square_grid_with_images(
                std::slice::from_ref(&decoded),
                grid_size,
                VLC_COMPOSITE_IMAGE_DEFAULT_GRID_ITEM_COUNT,
            );
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].size, grid_size);

        let composited = VlcCompositeImageComposition::composite_image_with_images(
            std::slice::from_ref(&decoded),
            &frames,
            grid_size,
        )
        .expect("returns first source image");
        assert_eq!(composited.size, decoded.size);
    }
}
