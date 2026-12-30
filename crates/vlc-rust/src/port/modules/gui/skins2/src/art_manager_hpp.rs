//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/art_manager.hpp`.
//!
//! Copyright (C) 2010 the VideoLAN team
//! Author: Erwan Tulou <erwan10@vidoelan.org>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! crate provenance LGPL-2.1-or-later.
//!
//! Provides `ArtBitmap` (a `FileBitmap` tagged with its source URI) and
//! `ArtManager` (a per-interface singleton caching recently loaded art bitmaps).

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of art bitmaps kept in `ArtManager`'s FIFO cache (`MAX_ART_CACHED`).
pub const MAX_ART_CACHED: usize = 2;

/// Sentinel transparency color (`(uint32_t)-1`) disabling color-key masking.
pub const NO_TRANSPARENCY_COLOR: u32 = u32::MAX;

/// Decoded raw BGRA image payload returned by `ImageHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecodedImage {
    pub width: i32,
    pub height: i32,
    /// Linear pixel buffer in 4-byte `B, G, R, A` order (`width * height * 4` bytes).
    pub data: Vec<u8>,
}

impl DecodedImage {
    /// Creates a validated BGRA image buffer if dimensions are positive and
    /// `data.len()` matches `width * height * 4`.
    pub fn new(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid image dimensions: {width}x{height}"
            )));
        }
        let expected_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_string()))?;
        if data.len() != expected_len {
            return Err(VlcError::InvalidArg(format!(
                "BGRA buffer length {} does not match expected {expected_len}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }
}

/// Loader callback signature used by `ImageHandler` to decode an art URI.
pub type ImageLoaderFn = Arc<dyn Fn(&str) -> VlcResult<DecodedImage> + Send + Sync>;

/// Pure-Rust representation of `SkinObject` (base class for skins2 managers).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinObject {
    intf_id: u64,
}

impl SkinObject {
    pub const fn new(intf_id: u64) -> Self {
        Self { intf_id }
    }

    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }
}

impl Default for SkinObject {
    fn default() -> Self {
        Self::new(1)
    }
}

/// Pure-Rust representation of VLC's `image_handler_t` used to load art files.
#[derive(Clone, Default)]
pub struct ImageHandler {
    images: HashMap<String, DecodedImage>,
    loader: Option<ImageLoaderFn>,
}

impl fmt::Debug for ImageHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageHandler")
            .field("registered_uris", &self.images.len())
            .field("has_loader", &self.loader.is_some())
            .finish()
    }
}

impl ImageHandler {
    /// Mirrors `image_HandlerCreate(pIntf)`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an in-memory decoded BGRA image for `uri`.
    pub fn register_image(&mut self, uri: impl Into<String>, image: DecodedImage) {
        self.images.insert(uri.into(), image);
    }

    /// Attaches a custom image loader callback for dynamic URI decoding.
    pub fn set_loader(&mut self, loader: ImageLoaderFn) {
        self.loader = Some(loader);
    }

    /// Loads an image by URI from registered images or the attached loader.
    pub fn read_url(&self, uri: &str) -> VlcResult<DecodedImage> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("empty art URI".to_string()));
        }
        if let Some(img) = self.images.get(uri) {
            return Ok(img.clone());
        }
        if let Some(loader) = &self.loader {
            return loader(uri);
        }
        Err(VlcError::NotFound(format!("art image not found: {uri}")))
    }
}

/// Pure-Rust representation of `intf_thread_t` hosting skins2 interface state
/// (`p_sys->p_artManager`).
#[derive(Debug, Clone)]
pub struct IntfThread {
    pub id: u64,
    pub allow_image_handler: bool,
    pub errors: Vec<String>,
    art_manager: Option<ArtManager>,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::new(1)
    }
}

impl IntfThread {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            allow_image_handler: true,
            errors: Vec::new(),
            art_manager: None,
        }
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }

    pub fn has_art_manager(&self) -> bool {
        self.art_manager.is_some()
    }
}

/// Pure-Rust representation of `FileBitmap` (`modules/gui/skins2/src/file_bitmap.hpp`),
/// base class of `ArtBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileBitmap {
    file_name: String,
    a_color: u32,
    nb_frames: i32,
    fps: i32,
    nb_loops: i32,
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl FileBitmap {
    /// Loads a bitmap from `file_name` using `image_handler`.
    /// `a_color` is the transparency color in `0xRRGGBB` format, or
    /// `NO_TRANSPARENCY_COLOR` (`-1` in C++) to disable color-key transparency.
    pub fn new(
        _skin_object: &SkinObject,
        image_handler: Option<&ImageHandler>,
        file_name: impl Into<String>,
        a_color: u32,
        nb_frames: i32,
        fps: i32,
        nb_loops: i32,
    ) -> Self {
        let file_name = file_name.into();
        let mut width = 0;
        let mut height = 0;
        let mut data = Vec::new();

        if let Some(handler) = image_handler {
            if let Ok(decoded) = handler.read_url(&file_name) {
                width = decoded.width;
                height = decoded.height;
                data = decoded.data;

                if a_color <= 0x00FF_FFFF {
                    let key_r = ((a_color >> 16) & 0xFF) as u8;
                    let key_g = ((a_color >> 8) & 0xFF) as u8;
                    let key_b = (a_color & 0xFF) as u8;
                    for px in data.chunks_exact_mut(4) {
                        // Pixel layout is B, G, R, A.
                        if px[0] == key_b && px[1] == key_g && px[2] == key_r {
                            px[3] = 0;
                        }
                    }
                }
            }
        }

        Self {
            file_name,
            a_color,
            nb_frames: nb_frames.max(1),
            fps,
            nb_loops,
            width,
            height,
            data,
        }
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub const fn a_color(&self) -> u32 {
        self.a_color
    }

    pub const fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    pub const fn fps(&self) -> i32 {
        self.fps
    }

    pub const fn nb_loops(&self) -> i32 {
        self.nb_loops
    }

    /// Get the width of the bitmap (`getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.width
    }

    /// Get the height of the bitmap (`getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Get a linear buffer containing the image data in 4-byte `B, G, R, A` order (`getData`).
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }
}

/// Class for art bitmaps (`ArtBitmap: public FileBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ArtBitmap {
    base: FileBitmap,
    uri_name: String,
}

impl ArtBitmap {
    /// Constructs an `ArtBitmap` by loading `uri_name` via `FileBitmap(..., -1, 1, 0, 0)`.
    pub fn new(
        skin_object: &SkinObject,
        image_handler: Option<&ImageHandler>,
        uri_name: impl Into<String>,
    ) -> Self {
        let uri_name = uri_name.into();
        let base = FileBitmap::new(
            skin_object,
            image_handler,
            uri_name.clone(),
            NO_TRANSPARENCY_COLOR,
            1,
            0,
            0,
        );
        Self { base, uri_name }
    }

    /// Returns the URI name (`getUriName`).
    pub fn get_uri_name(&self) -> &str {
        &self.uri_name
    }

    /// Returns the bitmap width (`FileBitmap::getWidth`).
    pub const fn get_width(&self) -> i32 {
        self.base.get_width()
    }

    /// Returns the bitmap height (`FileBitmap::getHeight`).
    pub const fn get_height(&self) -> i32 {
        self.base.get_height()
    }

    /// Returns the linear BGRA pixel buffer (`FileBitmap::getData`).
    pub fn get_data(&self) -> &[u8] {
        self.base.get_data()
    }

    /// Returns the underlying `FileBitmap`.
    pub const fn as_file_bitmap(&self) -> &FileBitmap {
        &self.base
    }

    /// Returns `true` if the art bitmap decoded with positive dimensions.
    pub const fn is_valid(&self) -> bool {
        self.base.get_width() > 0 && self.base.get_height() > 0
    }
}

/// Singleton object for handling art (`ArtManager: public SkinObject`).
#[derive(Debug, Clone)]
pub struct ArtManager {
    skin_object: SkinObject,
    image_handler: Option<ImageHandler>,
    list_bitmap: VecDeque<ArtBitmap>,
}

impl ArtManager {
    /// Protected-equivalent constructor (`ArtManager(intf_thread_t *pIntf)`).
    fn new(intf: &mut IntfThread) -> Option<Self> {
        let skin_object = SkinObject::new(intf.id);
        let image_handler = if intf.allow_image_handler {
            Some(ImageHandler::new())
        } else {
            intf.msg_err("initialization of art manager failed");
            None
        };

        if image_handler.is_none() {
            return None;
        }

        Some(Self {
            skin_object,
            image_handler,
            list_bitmap: VecDeque::with_capacity(MAX_ART_CACHED),
        })
    }

    /// Creates a standalone `ArtManager` with a supplied `ImageHandler` (useful when
    /// embedding without the `IntfThread` singleton slot).
    pub fn with_image_handler(intf_id: u64, image_handler: Option<ImageHandler>) -> Self {
        Self {
            skin_object: SkinObject::new(intf_id),
            image_handler,
            list_bitmap: VecDeque::with_capacity(MAX_ART_CACHED),
        }
    }

    /// Get the singleton instance of `ArtManager` for `intf`.
    /// Returns `None` if initialization of the object failed.
    pub fn instance(intf: &mut IntfThread) -> Option<&mut ArtManager> {
        if intf.art_manager.is_none() {
            intf.art_manager = Self::new(intf);
        }
        intf.art_manager.as_mut()
    }

    /// Delete the singleton instance of `ArtManager` on `intf`.
    pub fn destroy(intf: &mut IntfThread) {
        intf.art_manager = None;
    }

    /// Returns the `SkinObject` base context.
    pub const fn skin_object(&self) -> &SkinObject {
        &self.skin_object
    }

    /// Returns an immutable reference to `m_pImageHandler`.
    pub const fn image_handler(&self) -> Option<&ImageHandler> {
        self.image_handler.as_ref()
    }

    /// Returns a mutable reference to `m_pImageHandler`.
    pub fn image_handler_mut(&mut self) -> Option<&mut ImageHandler> {
        self.image_handler.as_mut()
    }

    /// Retrieve the art bitmap for `uri_name`, returning a cached entry if present
    /// or loading and caching up to `MAX_ART_CACHED` entries in FIFO order.
    pub fn get_art_bitmap(&mut self, uri_name: &str) -> Option<&ArtBitmap> {
        if uri_name.is_empty() || self.image_handler.is_none() {
            return None;
        }

        let cached_idx = self
            .list_bitmap
            .iter()
            .position(|art| art.get_uri_name() == uri_name);

        match cached_idx {
            Some(idx) => self.list_bitmap.get(idx),
            None => {
                let art = ArtBitmap::new(&self.skin_object, self.image_handler.as_ref(), uri_name);
                if art.get_width() > 0 && art.get_height() > 0 {
                    if self.list_bitmap.len() == MAX_ART_CACHED {
                        self.list_bitmap.pop_front();
                    }
                    self.list_bitmap.push_back(art);
                    self.list_bitmap.back()
                } else {
                    None
                }
            }
        }
    }

    /// Returns the number of cached `ArtBitmap` entries.
    pub fn cached_count(&self) -> usize {
        self.list_bitmap.len()
    }

    /// Returns the cached URI names in FIFO order (oldest first).
    pub fn cached_uris(&self) -> Vec<&str> {
        self.list_bitmap
            .iter()
            .map(ArtBitmap::get_uri_name)
            .collect()
    }

    /// Clears all cached bitmaps.
    pub fn clear_cache(&mut self) {
        self.list_bitmap.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn solid_bgra(width: i32, height: i32, pixel: [u8; 4]) -> DecodedImage {
        let count = (width as usize) * (height as usize);
        let mut data = Vec::with_capacity(count * 4);
        for _ in 0..count {
            data.extend_from_slice(&pixel);
        }
        DecodedImage::new(width, height, data).expect("valid test image")
    }

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let mut intf = IntfThread::new(42);
        assert!(!intf.has_art_manager());

        {
            let mgr = ArtManager::instance(&mut intf).expect("ArtManager should initialize");
            assert_eq!(mgr.skin_object().intf_id(), 42);
            assert_eq!(mgr.cached_count(), 0);
        }
        assert!(intf.has_art_manager());

        ArtManager::destroy(&mut intf);
        assert!(!intf.has_art_manager());

        let mut failing_intf = IntfThread::new(99);
        failing_intf.allow_image_handler = false;
        assert!(ArtManager::instance(&mut failing_intf).is_none());
        assert_eq!(
            failing_intf.errors,
            vec!["initialization of art manager failed".to_string()]
        );
    }

    #[test]
    fn art_bitmap_preserves_uri_and_disables_color_key() {
        let mut handler = ImageHandler::new();
        // Pixel is pure white BGRA; with a_color = NO_TRANSPARENCY_COLOR (-1), alpha stays 0xFF.
        handler.register_image("file:///cover.png", solid_bgra(2, 2, [0xFF, 0xFF, 0xFF, 0xFF]));

        let art = ArtBitmap::new(&SkinObject::default(), Some(&handler), "file:///cover.png");
        assert!(art.is_valid());
        assert_eq!(art.get_uri_name(), "file:///cover.png");
        assert_eq!(art.get_width(), 2);
        assert_eq!(art.get_height(), 2);
        assert_eq!(art.as_file_bitmap().a_color(), NO_TRANSPARENCY_COLOR);
        assert_eq!(art.get_data().len(), 16);
        assert_eq!(art.get_data()[3], 0xFF);
    }

    #[test]
    fn art_manager_caches_hits_and_evicts_oldest_at_capacity() {
        let load_calls = Arc::new(AtomicUsize::new(0));
        let load_calls_cb = Arc::clone(&load_calls);

        let mut handler = ImageHandler::new();
        handler.set_loader(Arc::new(move |uri| {
            load_calls_cb.fetch_add(1, Ordering::SeqCst);
            match uri {
                "art://one" => Ok(solid_bgra(1, 1, [10, 20, 30, 255])),
                "art://two" => Ok(solid_bgra(2, 2, [40, 50, 60, 255])),
                "art://three" => Ok(solid_bgra(3, 3, [70, 80, 90, 255])),
                _ => Err(VlcError::NotFound(uri.to_string())),
            }
        }));

        let mut mgr = ArtManager::with_image_handler(1, Some(handler));

        assert!(mgr.get_art_bitmap("").is_none());
        assert!(mgr.get_art_bitmap("art://missing").is_none());

        // First load for "art://one"
        let first = mgr.get_art_bitmap("art://one").expect("art://one loads");
        assert_eq!(first.get_width(), 1);
        assert_eq!(load_calls.load(Ordering::SeqCst), 2); // missing + one

        // Cache hit for "art://one" does not invoke loader again
        let hit = mgr.get_art_bitmap("art://one").expect("art://one cached");
        assert_eq!(hit.get_width(), 1);
        assert_eq!(load_calls.load(Ordering::SeqCst), 2);

        // Fill up to MAX_ART_CACHED (2), then insert a 3rd to evict oldest ("art://one")
        assert_eq!(mgr.get_art_bitmap("art://two").unwrap().get_width(), 2);
        assert_eq!(mgr.cached_uris(), vec!["art://one", "art://two"]);

        assert_eq!(mgr.get_art_bitmap("art://three").unwrap().get_width(), 3);
        assert_eq!(mgr.cached_count(), MAX_ART_CACHED);
        assert_eq!(mgr.cached_uris(), vec!["art://two", "art://three"]);
    }

    #[test]
    fn get_art_bitmap_returns_none_without_image_handler() {
        let mut mgr = ArtManager::with_image_handler(1, None);
        assert!(mgr.get_art_bitmap("art://one").is_none());
        assert_eq!(mgr.cached_count(), 0);
    }
}
