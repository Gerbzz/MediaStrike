//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCThumbnailRequest.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCThumbnailRequest.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later

use std::fmt;
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Minimal image representation corresponding to `NSImage` passed to
/// `VLCThumbnailCompletion`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcThumbnailImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Raw pixel or encoded frame payload.
    pub data: Vec<u8>,
}

impl VlcThumbnailImage {
    /// Creates a new thumbnail image with dimensions and pixel/image bytes.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            data,
        }
    }

    /// Returns `true` when both dimensions are non-zero and `data` is non-empty.
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0 && !self.data.is_empty()
    }
}

/// Forward-declared opaque handle corresponding to `@class VLCLibraryImageCache`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryImageCache {
    /// Optional identifier for the owning library image cache instance.
    pub identifier: String,
}

impl VlcLibraryImageCache {
    /// Creates a cache handle with the given identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
        }
    }
}

/// Completion callback corresponding to:
/// `typedef void (^VLCThumbnailCompletion)(NSImage * _Nullable image);`
pub type VlcThumbnailCompletion = Box<dyn FnOnce(Option<&VlcThumbnailImage>)>;

/// Request object tracking pending thumbnail generation/loading and coalesced
/// completion handlers.
///
/// Mirrors `@interface VLCThumbnailRequest : NSObject` from
/// `modules/gui/macosx/library/VLCThumbnailRequest.h`.
#[derive(Default)]
pub struct VlcThumbnailRequest {
    /// `@property (nonatomic, weak, nullable) VLCLibraryImageCache *imageCache;`
    pub image_cache: Option<Weak<VlcLibraryImageCache>>,
    /// `@property (nonatomic, copy) NSString *cacheKey;`
    pub cache_key: String,
    /// `@property (nonatomic, copy, nullable) NSString *thumbnailPath;`
    pub thumbnail_path: Option<String>,
    /// `@property (nonatomic, strong) NSMutableArray<VLCThumbnailCompletion> *completionHandlers;`
    pub completion_handlers: Vec<VlcThumbnailCompletion>,
}

impl fmt::Debug for VlcThumbnailRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cache_alive = self
            .image_cache
            .as_ref()
            .is_some_and(|weak| weak.strong_count() > 0);
        f.debug_struct("VlcThumbnailRequest")
            .field("image_cache_alive", &cache_alive)
            .field("cache_key", &self.cache_key)
            .field("thumbnail_path", &self.thumbnail_path)
            .field("completion_handlers_len", &self.completion_handlers.len())
            .finish()
    }
}

impl VlcThumbnailRequest {
    /// Creates a new `VlcThumbnailRequest` for the given cache key.
    pub fn new(cache_key: impl Into<String>) -> Self {
        Self {
            image_cache: None,
            cache_key: cache_key.into(),
            thumbnail_path: None,
            completion_handlers: Vec::new(),
        }
    }

    /// Attaches a weak reference to the owning `VlcLibraryImageCache`.
    pub fn with_image_cache(mut self, cache: &Arc<VlcLibraryImageCache>) -> Self {
        self.image_cache = Some(Arc::downgrade(cache));
        self
    }

    /// Sets or clears the weak `image_cache` reference.
    pub fn set_image_cache(&mut self, cache: Option<&Arc<VlcLibraryImageCache>>) {
        self.image_cache = cache.map(Arc::downgrade);
    }

    /// Attempts to upgrade the weak `image_cache` reference.
    pub fn upgrade_image_cache(&self) -> Option<Arc<VlcLibraryImageCache>> {
        self.image_cache.as_ref().and_then(Weak::upgrade)
    }

    /// Sets the optional `thumbnail_path` on the builder.
    pub fn with_thumbnail_path(mut self, path: impl Into<String>) -> Self {
        self.thumbnail_path = Some(path.into());
        self
    }

    /// Sets or clears `thumbnail_path`.
    pub fn set_thumbnail_path(&mut self, path: Option<String>) {
        self.thumbnail_path = path;
    }

    /// Appends a completion handler to `completion_handlers`.
    pub fn add_completion_handler<F>(&mut self, handler: F)
    where
        F: FnOnce(Option<&VlcThumbnailImage>) + 'static,
    {
        self.completion_handlers.push(Box::new(handler));
    }

    /// Returns the number of queued completion handlers.
    pub fn completion_count(&self) -> usize {
        self.completion_handlers.len()
    }

    /// Validates that the request has a non-empty `cache_key` (and if
    /// `thumbnail_path` is `Some`, that it is non-empty).
    pub fn validate(&self) -> VlcResult<()> {
        if self.cache_key.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "VlcThumbnailRequest cache_key must not be empty".to_string(),
            ));
        }
        if let Some(path) = &self.thumbnail_path {
            if path.trim().is_empty() {
                return Err(VlcError::InvalidArg(
                    "VlcThumbnailRequest thumbnail_path must not be empty when set".to_string(),
                ));
            }
        }
        Ok(())
    }

    /// Drains and invokes all registered completion handlers in FIFO order,
    /// returning how many handlers were executed.
    pub fn complete(&mut self, image: Option<&VlcThumbnailImage>) -> usize {
        let handlers: Vec<VlcThumbnailCompletion> = self.completion_handlers.drain(..).collect();
        let count = handlers.len();
        for handler in handlers {
            handler(image);
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn request_defaults_and_validation() {
        let empty = VlcThumbnailRequest::default();
        assert!(empty.cache_key.is_empty());
        assert!(empty.thumbnail_path.is_none());
        assert!(empty.image_cache.is_none());
        assert_eq!(empty.completion_count(), 0);
        assert!(matches!(empty.validate(), Err(VlcError::InvalidArg(_))));

        let valid = VlcThumbnailRequest::new("media:42")
            .with_thumbnail_path("/tmp/thumb_42.png");
        assert!(valid.validate().is_ok());
        assert_eq!(valid.cache_key, "media:42");
        assert_eq!(valid.thumbnail_path.as_deref(), Some("/tmp/thumb_42.png"));

        let bad_path = VlcThumbnailRequest::new("media:42").with_thumbnail_path("   ");
        assert!(matches!(bad_path.validate(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn weak_image_cache_lifecycle() {
        let cache = Arc::new(VlcLibraryImageCache::new("main-cache"));
        let req = VlcThumbnailRequest::new("key-1").with_image_cache(&cache);

        let upgraded = req.upgrade_image_cache().expect("cache should be alive");
        assert_eq!(upgraded.identifier, "main-cache");
        drop(upgraded);
        drop(cache);

        assert!(req.upgrade_image_cache().is_none());
    }

    #[test]
    fn completion_handlers_run_fifo_and_drain() {
        let log: Rc<RefCell<Vec<(usize, Option<(u32, u32)>)>>> =
            Rc::new(RefCell::new(Vec::new()));

        let mut req = VlcThumbnailRequest::new("thumb-key");
        for idx in 0..3usize {
            let log_ref = Rc::clone(&log);
            req.add_completion_handler(move |img| {
                let dims = img.map(|i| (i.width, i.height));
                log_ref.borrow_mut().push((idx, dims));
            });
        }
        assert_eq!(req.completion_count(), 3);

        let image = VlcThumbnailImage::new(128, 72, vec![255, 0, 128, 255]);
        assert!(image.is_valid());

        let invoked = req.complete(Some(&image));
        assert_eq!(invoked, 3);
        assert_eq!(req.completion_count(), 0);
        assert_eq!(
            *log.borrow(),
            vec![
                (0, Some((128, 72))),
                (1, Some((128, 72))),
                (2, Some((128, 72))),
            ]
        );

        assert_eq!(req.complete(None), 0);
    }

    #[test]
    fn debug_formatting_never_panics() {
        let cache = Arc::new(VlcLibraryImageCache::new("dbg"));
        let mut req = VlcThumbnailRequest::new("k").with_image_cache(&cache);
        req.add_completion_handler(|_| {});
        let dbg = format!("{req:?}");
        assert!(dbg.contains("VlcThumbnailRequest"));
        assert!(dbg.contains("image_cache_alive: true"));
        assert!(dbg.contains("completion_handlers_len: 1"));
    }
}
