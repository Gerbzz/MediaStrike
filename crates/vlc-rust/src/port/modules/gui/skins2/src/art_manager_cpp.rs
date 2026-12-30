//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/art_manager.cpp`
//! (and its paired declaration `modules/gui/skins2/src/art_manager.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/art_manager.cpp`
//! - Copyright (C) 2010 the VideoLAN team
//! - Author: Erwan Tulou
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later workspace provenance)
//!
//! Manages loading and FIFO caching (up to [`MAX_ART_CACHED`] entries) of album
//! art bitmaps for the VLC skins2 interface.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of decoded art bitmaps retained in the FIFO cache
/// (`#define MAX_ART_CACHED 2` in `art_manager.cpp`).
pub const MAX_ART_CACHED: usize = 2;

/// Sentinel transparency color passed by `ArtBitmap` to `FileBitmap`
/// (`static_cast<uint32_t>(-1)` in `art_manager.hpp`), disabling color-keying.
pub const ART_NO_ALPHA_COLOR: u32 = u32::MAX;

/// Upstream log message emitted when image handler initialization fails.
pub const ART_MANAGER_INIT_FAILED_MSG: &str = "initialization of art manager failed";

/// Decoded raw image payload returned by an [`ImageHandler`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedArtImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Linear pixel buffer in premultiplied `B, G, R, A` byte order (4 bytes/pixel).
    pub bgra_data: Vec<u8>,
}

impl DecodedArtImage {
    /// Constructs a validated premultiplied-BGRA image from raw RGBA pixels.
    ///
    /// Mirrors `FileBitmap` alpha-premultiplication and optional `aColor`
    /// (`0x00RRGGBB`) color-key transparency.
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: &[u8],
        alpha_color: u32,
    ) -> VlcResult<Self> {
        let pixel_count = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        let expected_len = pixel_count.checked_mul(4).ok_or(VlcError::NoMem)?;
        if rgba.len() < expected_len {
            return Err(VlcError::InvalidArg(format!(
                "RGBA buffer too small: expected at least {expected_len} bytes, got {}",
                rgba.len()
            )));
        }

        let mut bgra_data = Vec::with_capacity(expected_len);
        for px in rgba[..expected_len].chunks_exact(4) {
            let r = px[0] as u32;
            let g = px[1] as u32;
            let b = px[2] as u32;
            let a = px[3];
            let a_u32 = a as u32;

            bgra_data.push(((b * a_u32) / 255) as u8);
            bgra_data.push(((g * a_u32) / 255) as u8);
            bgra_data.push(((r * a_u32) / 255) as u8);

            if alpha_color == ((r << 16) | (g << 8) | b) {
                bgra_data.push(0);
            } else {
                bgra_data.push(a);
            }
        }

        Ok(Self {
            width,
            height,
            bgra_data,
        })
    }
}

/// Abstraction over VLC's `image_handler_t` (`image_HandlerCreate`,
/// `image_ReadUrl`, `image_HandlerDelete`).
pub trait ImageHandler {
    /// Reads and decodes an art image from `uri_name`.
    fn read_url(&mut self, uri_name: &str) -> VlcResult<DecodedArtImage>;

    /// Releases any underlying handler resources (`image_HandlerDelete`).
    fn delete(&mut self) {}
}

/// Factory function matching `image_HandlerCreate(pIntf)` semantics:
/// returns `None` if image handler initialization fails.
pub type ImageHandlerFactory = Box<dyn FnMut() -> Option<Box<dyn ImageHandler>>>;

/// Cached art bitmap (`ArtBitmap` in `art_manager.hpp`, subclassing `FileBitmap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtBitmap {
    uri_name: String,
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl ArtBitmap {
    /// Creates an [`ArtBitmap`] by loading `uri_name` through `image_handler`.
    ///
    /// Returns `None` if decoding fails or if either dimension is zero, matching
    /// `pArt->getWidth() && pArt->getHeight()` in `art_manager.cpp`.
    pub fn load(image_handler: &mut dyn ImageHandler, uri_name: &str) -> Option<Self> {
        if uri_name.is_empty() {
            return None;
        }
        let decoded = image_handler.read_url(uri_name).ok()?;
        if decoded.width == 0 || decoded.height == 0 {
            return None;
        }
        let expected_len = (decoded.width as usize)
            .checked_mul(decoded.height as usize)
            .and_then(|n| n.checked_mul(4))?;
        if decoded.bgra_data.len() != expected_len {
            return None;
        }
        Some(Self {
            uri_name: uri_name.to_owned(),
            width: decoded.width,
            height: decoded.height,
            data: decoded.bgra_data,
        })
    }

    /// Returns the URI associated with this bitmap (`ArtBitmap::getUriName`).
    pub fn uri_name(&self) -> &str {
        &self.uri_name
    }

    /// Returns the bitmap width in pixels (`FileBitmap::getWidth`).
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the bitmap height in pixels (`FileBitmap::getHeight`).
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the premultiplied `B,G,R,A` pixel buffer (`FileBitmap::getData`).
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Interface subsystem state (`intf_sys_t`) owning the per-interface
/// [`ArtManager`] singleton and recorded error diagnostics.
pub struct IntfSys {
    /// Singleton `ArtManager` instance (`pIntf->p_sys->p_artManager`).
    pub art_manager: Option<ArtManager>,
    /// Factory used by [`ArtManager::instance`] to create `image_handler_t`.
    pub handler_factory: Option<ImageHandlerFactory>,
    /// Messages emitted via `msg_Err(getIntf(), ...)`.
    pub error_messages: Vec<String>,
}

impl Default for IntfSys {
    fn default() -> Self {
        Self {
            art_manager: None,
            handler_factory: None,
            error_messages: Vec::new(),
        }
    }
}

/// Minimal `intf_thread_t` host context passed to [`ArtManager::instance`]
/// and [`ArtManager::destroy`].
#[derive(Default)]
pub struct SkinIntf {
    /// Subsystem state (`p_sys`).
    pub sys: IntfSys,
}

impl SkinIntf {
    /// Creates an interface context with a custom `image_HandlerCreate` factory.
    pub fn with_handler_factory<F>(factory: F) -> Self
    where
        F: FnMut() -> Option<Box<dyn ImageHandler>> + 'static,
    {
        Self {
            sys: IntfSys {
                art_manager: None,
                handler_factory: Some(Box::new(factory)),
                error_messages: Vec::new(),
            },
        }
    }

    /// Records an error message (`msg_Err`).
    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.sys.error_messages.push(msg.into());
    }

    /// Returns all recorded error messages.
    pub fn error_messages(&self) -> &[String] {
        &self.sys.error_messages
    }
}

/// Singleton manager for loading and caching album art bitmaps (`ArtManager`).
pub struct ArtManager {
    image_handler: Option<Box<dyn ImageHandler>>,
    list_bitmap: VecDeque<Arc<ArtBitmap>>,
}

impl ArtManager {
    /// Returns the per-interface [`ArtManager`] singleton, creating it on first
    /// access (`ArtManager::instance`).
    pub fn instance(intf: &mut SkinIntf) -> &mut ArtManager {
        if intf.sys.art_manager.is_none() {
            let handler = intf
                .sys
                .handler_factory
                .as_mut()
                .and_then(|factory| factory());
            if handler.is_none() {
                intf.msg_err(ART_MANAGER_INIT_FAILED_MSG);
            }
            intf.sys.art_manager = Some(ArtManager::new(handler));
        }
        intf.sys
            .art_manager
            .as_mut()
            .expect("art_manager initialized above")
    }

    /// Destroys the per-interface [`ArtManager`] singleton (`ArtManager::destroy`).
    pub fn destroy(intf: &mut SkinIntf) {
        intf.sys.art_manager = None;
    }

    /// Constructs an [`ArtManager`] from an optional image handler
    /// (`ArtManager::ArtManager`).
    pub fn new(image_handler: Option<Box<dyn ImageHandler>>) -> Self {
        Self {
            image_handler,
            list_bitmap: VecDeque::with_capacity(MAX_ART_CACHED),
        }
    }

    /// Returns `true` if the underlying `image_handler_t` was initialized.
    pub fn has_image_handler(&self) -> bool {
        self.image_handler.is_some()
    }

    /// Returns the number of cached [`ArtBitmap`] entries currently retained.
    pub fn cache_len(&self) -> usize {
        self.list_bitmap.len()
    }

    /// Returns the cached URIs in FIFO order (oldest first).
    pub fn cached_uris(&self) -> Vec<&str> {
        self.list_bitmap.iter().map(|b| b.uri_name()).collect()
    }

    /// Retrieves an [`ArtBitmap`] for `uri_name`, returning a cached entry if
    /// present or loading and caching a new one (`ArtManager::getArtBitmap`).
    ///
    /// Cache eviction is strict FIFO with capacity [`MAX_ART_CACHED`]: when the
    /// cache is full on a miss that loads a valid non-zero-sized bitmap, the
    /// oldest entry is evicted before appending the new entry.
    pub fn get_art_bitmap(&mut self, uri_name: &str) -> Option<Arc<ArtBitmap>> {
        if uri_name.is_empty() {
            return None;
        }

        let handler = self.image_handler.as_deref_mut()?;

        // Check whether art is already loaded.
        if let Some(existing) = self
            .list_bitmap
            .iter()
            .find(|bitmap| bitmap.uri_name() == uri_name)
        {
            return Some(Arc::clone(existing));
        }

        // Create and retain a new ArtBitmap since URI is not yet known.
        let art = ArtBitmap::load(handler, uri_name)?;
        let art = Arc::new(art);

        while self.list_bitmap.len() >= MAX_ART_CACHED {
            self.list_bitmap.pop_front();
        }
        self.list_bitmap.push_back(Arc::clone(&art));

        Some(art)
    }
}

impl Drop for ArtManager {
    /// Releases `m_pImageHandler` and clears `m_listBitmap` (`ArtManager::~ArtManager`).
    fn drop(&mut self) {
        if let Some(mut handler) = self.image_handler.take() {
            handler.delete();
        }
        self.list_bitmap.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::rc::Rc;

    struct MockImageHandler {
        images: HashMap<String, VlcResult<DecodedArtImage>>,
        load_calls: Rc<Cell<usize>>,
        deleted: Rc<Cell<bool>>,
    }

    impl MockImageHandler {
        fn new(load_calls: Rc<Cell<usize>>, deleted: Rc<Cell<bool>>) -> Self {
            Self {
                images: HashMap::new(),
                load_calls,
                deleted,
            }
        }

        fn insert_rgba(&mut self, uri: &str, width: u32, height: u32, rgba: Vec<u8>) {
            let decoded = DecodedArtImage::from_rgba(width, height, &rgba, ART_NO_ALPHA_COLOR)
                .expect("valid test rgba");
            self.images.insert(uri.to_owned(), Ok(decoded));
        }

        fn insert_zero_dim(&mut self, uri: &str) {
            self.images.insert(
                uri.to_owned(),
                Ok(DecodedArtImage {
                    width: 0,
                    height: 10,
                    bgra_data: Vec::new(),
                }),
            );
        }
    }

    impl ImageHandler for MockImageHandler {
        fn read_url(&mut self, uri_name: &str) -> VlcResult<DecodedArtImage> {
            self.load_calls.set(self.load_calls.get() + 1);
            match self.images.get(uri_name) {
                Some(res) => res.clone(),
                None => Err(VlcError::NotFound(uri_name.to_owned())),
            }
        }

        fn delete(&mut self) {
            self.deleted.set(true);
        }
    }

    #[test]
    fn singleton_instance_and_destroy_lifecycle() {
        let deleted = Rc::new(Cell::new(false));
        let deleted_clone = Rc::clone(&deleted);
        let calls = Rc::new(Cell::new(0));
        let calls_clone = Rc::clone(&calls);

        let mut intf = SkinIntf::with_handler_factory(move || {
            let mut h = MockImageHandler::new(Rc::clone(&calls_clone), Rc::clone(&deleted_clone));
            h.insert_rgba("file:///cover.png", 1, 1, vec![255, 128, 0, 255]);
            Some(Box::new(h))
        });

        {
            let mgr = ArtManager::instance(&mut intf);
            assert!(mgr.has_image_handler());
            let bmp = mgr.get_art_bitmap("file:///cover.png").expect("loaded");
            assert_eq!(bmp.width(), 1);
            assert_eq!(bmp.height(), 1);
            assert_eq!(bmp.data(), &[0, 128, 255, 255]);
        }
        assert!(intf.error_messages().is_empty());
        assert!(!deleted.get());

        ArtManager::destroy(&mut intf);
        assert!(intf.sys.art_manager.is_none());
        assert!(deleted.get());
    }

    #[test]
    fn missing_image_handler_logs_error_and_returns_none() {
        let mut intf = SkinIntf::with_handler_factory(|| None);
        let mgr = ArtManager::instance(&mut intf);
        assert!(!mgr.has_image_handler());
        assert!(mgr.get_art_bitmap("file:///cover.png").is_none());
        assert_eq!(intf.error_messages(), &[ART_MANAGER_INIT_FAILED_MSG]);
    }

    #[test]
    fn empty_uri_and_invalid_dimensions_are_rejected() {
        let calls = Rc::new(Cell::new(0));
        let deleted = Rc::new(Cell::new(false));
        let mut handler = MockImageHandler::new(Rc::clone(&calls), deleted);
        handler.insert_zero_dim("file:///zero.png");

        let mut mgr = ArtManager::new(Some(Box::new(handler)));
        assert!(mgr.get_art_bitmap("").is_none());
        assert_eq!(calls.get(), 0);

        assert!(mgr.get_art_bitmap("file:///zero.png").is_none());
        assert_eq!(calls.get(), 1);
        assert_eq!(mgr.cache_len(), 0);

        assert!(mgr.get_art_bitmap("file:///missing.png").is_none());
        assert_eq!(calls.get(), 2);
        assert_eq!(mgr.cache_len(), 0);
    }

    #[test]
    fn fifo_cache_hits_and_evicts_at_max_art_cached() {
        assert_eq!(MAX_ART_CACHED, 2);

        let calls = Rc::new(Cell::new(0));
        let deleted = Rc::new(Cell::new(false));
        let mut handler = MockImageHandler::new(Rc::clone(&calls), deleted);
        handler.insert_rgba("art://1", 1, 1, vec![10, 20, 30, 255]);
        handler.insert_rgba("art://2", 1, 1, vec![40, 50, 60, 255]);
        handler.insert_rgba("art://3", 1, 1, vec![70, 80, 90, 255]);

        let mut mgr = ArtManager::new(Some(Box::new(handler)));

        let b1 = mgr.get_art_bitmap("art://1").expect("art 1");
        let b2 = mgr.get_art_bitmap("art://2").expect("art 2");
        assert_eq!(calls.get(), 2);
        assert_eq!(mgr.cached_uris(), vec!["art://1", "art://2"]);

        // Cache hit does not reload or change FIFO order.
        let b1_hit = mgr.get_art_bitmap("art://1").expect("art 1 hit");
        assert!(Arc::ptr_eq(&b1, &b1_hit));
        assert_eq!(calls.get(), 2);
        assert_eq!(mgr.cached_uris(), vec!["art://1", "art://2"]);

        // Third distinct art evicts oldest ("art://1"), keeping "art://2".
        let b3 = mgr.get_art_bitmap("art://3").expect("art 3");
        assert_eq!(b3.uri_name(), "art://3");
        assert_eq!(calls.get(), 3);
        assert_eq!(mgr.cached_uris(), vec!["art://2", "art://3"]);

        // "art://2" is still cached; "art://1" must be reloaded.
        let b2_hit = mgr.get_art_bitmap("art://2").expect("art 2 hit");
        assert!(Arc::ptr_eq(&b2, &b2_hit));
        assert_eq!(calls.get(), 3);

        let _b1_reloaded = mgr.get_art_bitmap("art://1").expect("art 1 reloaded");
        assert_eq!(calls.get(), 4);
        assert_eq!(mgr.cached_uris(), vec!["art://3", "art://1"]);
    }
}
