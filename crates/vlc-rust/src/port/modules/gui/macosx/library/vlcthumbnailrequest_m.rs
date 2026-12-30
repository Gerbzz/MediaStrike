//! Pure-Rust port of `videolan/vlc` source file:
//! `modules/gui/macosx/library/VLCThumbnailRequest.m`
//! (with its Objective-C interface from `modules/gui/macosx/library/VLCThumbnailRequest.h`).
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCThumbnailRequest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)
//!
//! In upstream macOS Cocoa code, `VLCThumbnailRequest.m` supplies the
//! `@implementation VLCThumbnailRequest` backing the properties declared in
//! `VLCThumbnailRequest.h` (`imageCache`, `cacheKey`, `thumbnailPath`, and
//! `completionHandlers`) used to coalesce concurrent thumbnailer jobs by cache
//! key and fan out the resulting image (or cancellation/`nil`) to all callers.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Pure-Rust representation of an `NSImage` delivered to a
/// [`VlcThumbnailCompletion`] callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcThumbnailImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub pts: VlcTick,
    pub source_path: Option<String>,
}

impl Default for VlcThumbnailImage {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            data: Vec::new(),
            pts: VLC_TICK_INVALID,
            source_path: None,
        }
    }
}

impl VlcThumbnailImage {
    /// Creates a decoded thumbnail image buffer with explicit dimensions.
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            data,
            pts: VLC_TICK_INVALID,
            source_path: None,
        }
    }

    /// Constructs a thumbnail image from a [`VlcFrame`] payload and dimensions.
    pub fn from_frame(frame: &VlcFrame, width: u32, height: u32) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "thumbnail dimensions must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            width,
            height,
            data: frame.data.clone(),
            pts: frame.pts,
            source_path: None,
        })
    }

    /// Associates the on-disk thumbnail path from which this image was loaded.
    pub fn with_source_path(mut self, path: impl Into<String>) -> Self {
        self.source_path = Some(path.into());
        self
    }
}

/// Completion callback invoked when a [`VlcThumbnailRequest`] finishes or is
/// cancelled (`typedef void (^VLCThumbnailCompletion)(NSImage * _Nullable image)`).
pub type VlcThumbnailCompletion = Arc<dyn Fn(Option<&VlcThumbnailImage>) + Send + Sync>;

/// Coalesced thumbnail generation request tracking an owning weak image cache
/// reference, cache key, target output path, and pending completion callbacks.
///
/// Mirrors `@implementation VLCThumbnailRequest` from
/// `modules/gui/macosx/library/VLCThumbnailRequest.m` and its interface in
/// `VLCThumbnailRequest.h`.
#[derive(Clone, Default)]
pub struct VlcThumbnailRequest {
    /// Weak reference to the owning image cache (`@property (nonatomic, weak, nullable) VLCLibraryImageCache *imageCache`).
    pub image_cache: Option<Weak<dyn Any + Send + Sync>>,
    /// Cache key identifying this thumbnail request (`@property (nonatomic, copy) NSString *cacheKey`).
    pub cache_key: String,
    /// Destination path for the generated thumbnail file (`@property (nonatomic, copy, nullable) NSString *thumbnailPath`).
    pub thumbnail_path: Option<String>,
    /// Coalesced completion handlers waiting on this request (`@property (nonatomic, strong) NSMutableArray<VLCThumbnailCompletion> *completionHandlers`).
    pub completion_handlers: Vec<VlcThumbnailCompletion>,
}

impl fmt::Debug for VlcThumbnailRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcThumbnailRequest")
            .field("has_image_cache", &self.image_cache.as_ref().is_some_and(|w| w.strong_count() > 0))
            .field("cache_key", &self.cache_key)
            .field("thumbnail_path", &self.thumbnail_path)
            .field("completion_handler_count", &self.completion_handlers.len())
            .finish()
    }
}

impl VlcThumbnailRequest {
    /// Creates a new `VlcThumbnailRequest` for the given `cache_key`.
    pub fn new(cache_key: impl Into<String>) -> Self {
        Self {
            image_cache: None,
            cache_key: cache_key.into(),
            thumbnail_path: None,
            completion_handlers: Vec::new(),
        }
    }

    /// Attaches a weak reference to an owning image cache instance.
    pub fn with_image_cache<T: Any + Send + Sync>(mut self, cache: &Arc<T>) -> Self {
        self.set_image_cache(Some(cache));
        self
    }

    /// Sets or clears the weak `image_cache` reference.
    pub fn set_image_cache<T: Any + Send + Sync>(&mut self, cache: Option<&Arc<T>>) {
        self.image_cache = cache.map(|c| Arc::downgrade(c) as Weak<dyn Any + Send + Sync>);
    }

    /// Upgrades the weak `image_cache` reference to a strong `Arc<T>` if still alive
    /// and matching type `T`.
    pub fn image_cache<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        self.image_cache
            .as_ref()
            .and_then(Weak::upgrade)
            .and_then(|arc| arc.downcast::<T>().ok())
    }

    /// Builder helper setting `thumbnail_path`.
    pub fn with_thumbnail_path(mut self, path: impl Into<String>) -> Self {
        self.thumbnail_path = Some(path.into());
        self
    }

    /// Sets or clears `thumbnail_path`.
    pub fn set_thumbnail_path(&mut self, path: Option<String>) {
        self.thumbnail_path = path;
    }

    /// Returns the destination thumbnail file path, if configured.
    pub fn thumbnail_path(&self) -> Option<&str> {
        self.thumbnail_path.as_deref()
    }

    /// Returns the request cache key.
    pub fn cache_key(&self) -> &str {
        &self.cache_key
    }

    /// Updates the request cache key (copy semantics matching Objective-C `copy`).
    pub fn set_cache_key(&mut self, cache_key: impl Into<String>) {
        self.cache_key = cache_key.into();
    }

    /// Appends a completion handler to `completion_handlers`.
    pub fn add_completion_handler(&mut self, handler: VlcThumbnailCompletion) {
        self.completion_handlers.push(handler);
    }

    /// Returns a slice of currently registered completion handlers.
    pub fn completion_handlers(&self) -> &[VlcThumbnailCompletion] {
        &self.completion_handlers
    }

    /// Validates that required fields (`cache_key` and `thumbnail_path`) are populated
    /// before submitting to a thumbnailer backend.
    pub fn validate(&self) -> VlcResult<()> {
        if self.cache_key.is_empty() {
            return Err(VlcError::InvalidArg(
                "VlcThumbnailRequest cache_key must not be empty".to_string(),
            ));
        }
        if self.thumbnail_path.as_deref().is_none_or(str::is_empty) {
            return Err(VlcError::InvalidArg(
                "VlcThumbnailRequest thumbnail_path must be set".to_string(),
            ));
        }
        Ok(())
    }

    /// Drains and returns all registered completion handlers.
    pub fn take_completion_handlers(&mut self) -> Vec<VlcThumbnailCompletion> {
        std::mem::take(&mut self.completion_handlers)
    }

    /// Drains all registered completion handlers and invokes each one with `image`.
    pub fn complete(&mut self, image: Option<&VlcThumbnailImage>) {
        let handlers = self.take_completion_handlers();
        for handler in handlers {
            handler(image);
        }
    }

    /// Cancels the request by draining and invoking all completion handlers with `None`.
    pub fn cancel(&mut self) {
        self.complete(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct DummyImageCache {
        name: String,
    }

    #[test]
    fn request_properties_and_weak_cache_lifecycle() {
        let cache = Arc::new(DummyImageCache {
            name: "main-cache".to_string(),
        });
        let mut req = VlcThumbnailRequest::new("media://42")
            .with_image_cache(&cache)
            .with_thumbnail_path("/tmp/thumb_42.jpg");

        assert_eq!(req.cache_key(), "media://42");
        assert_eq!(req.thumbnail_path(), Some("/tmp/thumb_42.jpg"));
        assert!(req.validate().is_ok());

        let upgraded = req.image_cache::<DummyImageCache>().expect("cache alive");
        assert_eq!(upgraded.name, "main-cache");
        drop(upgraded);
        drop(cache);

        // Weak reference must not keep the cache alive after strong owners drop.
        assert!(req.image_cache::<DummyImageCache>().is_none());

        req.set_thumbnail_path(None);
        assert!(req.validate().is_err());
    }

    #[test]
    fn completion_handlers_coalesce_and_drain_on_complete() {
        let hits = Arc::new(AtomicUsize::new(0));
        let mut req = VlcThumbnailRequest::new("item-key");

        for _ in 0..3 {
            let hits_ref = Arc::clone(&hits);
            req.add_completion_handler(Arc::new(move |img| {
                if let Some(thumb) = img {
                    assert_eq!(thumb.width, 512);
                    assert_eq!(thumb.height, 512);
                    hits_ref.fetch_add(1, Ordering::SeqCst);
                }
            }));
        }

        assert_eq!(req.completion_handlers().len(), 3);

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = vlc_tick_from_sec(10);
        let image = VlcThumbnailImage::from_frame(&frame, 512, 512)
            .expect("valid frame dimensions")
            .with_source_path("/tmp/item-key.jpg");

        req.complete(Some(&image));
        assert_eq!(hits.load(Ordering::SeqCst), 3);
        assert!(req.completion_handlers().is_empty());
    }

    #[test]
    fn cancel_notifies_all_handlers_with_none_and_clears_list() {
        let none_count = Arc::new(AtomicUsize::new(0));
        let mut req = VlcThumbnailRequest::new("cancelled-key");

        for _ in 0..2 {
            let counter = Arc::clone(&none_count);
            req.add_completion_handler(Arc::new(move |img| {
                assert!(img.is_none());
                counter.fetch_add(1, Ordering::SeqCst);
            }));
        }

        req.cancel();
        assert_eq!(none_count.load(Ordering::SeqCst), 2);
        assert!(req.completion_handlers().is_empty());
    }
}
