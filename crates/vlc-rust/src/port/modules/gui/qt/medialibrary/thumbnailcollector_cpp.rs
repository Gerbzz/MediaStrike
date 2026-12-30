//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/thumbnailcollector.cpp`
//! (and its interface in `modules/gui/qt/medialibrary/thumbnailcollector.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Licensed under GPL-2.0-or-later (upstream Qt module) / LGPL-2.1-or-later (MediaStrike crate).
//!
//! `ThumbnailCollector` schedules asynchronous thumbnail generation for a set of media
//! library IDs, listens for `VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED` and
//! `VLC_ML_EVENT_MEDIA_DELETED` events, collects valid local thumbnail paths, and signals
//! completion once all pending media IDs have resolved.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Upstream thumbnail width passed to `vlc_ml_media_generate_thumbnail`.
pub const THUMBNAIL_WIDTH: u32 = 512;

/// Upstream thumbnail height passed to `vlc_ml_media_generate_thumbnail`.
pub const THUMBNAIL_HEIGHT: u32 = 320;

/// Upstream seek position fraction passed to `vlc_ml_media_generate_thumbnail` (`.15`).
pub const THUMBNAIL_POSITION: f32 = 0.15;

/// Mirror of `vlc_ml_thumbnail_size_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

impl VlcMlThumbnailSize {
    /// Total number of thumbnail size slots (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
    pub const COUNT: usize = 2;
}

/// Mirror of `vlc_ml_thumbnail_status_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Mirror of `vlc_ml_thumbnail_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

/// Mirror of the thumbnail-relevant fields of `vlc_ml_media_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub thumbnails: [VlcMlThumbnail; VlcMlThumbnailSize::COUNT],
}

/// Mirror of `vlc_ml_event_t` variants handled by `ThumbnailCollector::onVlcMLEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEvent {
    /// `VLC_ML_EVENT_MEDIA_DELETED`
    MediaDeleted { entity_id: i64 },
    /// `VLC_ML_EVENT_MEDIA_THUMBNAIL_GENERATED`
    MediaThumbnailGenerated {
        media: VlcMlMedia,
        size: VlcMlThumbnailSize,
        success: bool,
    },
    /// Any other `vlc_ml_event_type` ignored by `ThumbnailCollector`.
    Other,
}

/// Opaque handle returned by [`MediaLibraryBackend::register_event_listener`].
pub type MlCallbackToken = u64;

/// Thread-safe event callback registered with the media library backend.
pub type MlEventListener = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// Operations exposed inside a media library worker thread callback (`vlc_medialibrary_t*`).
pub trait VlcMediaLibraryOps: Send + Sync {
    /// Mirror of `vlc_ml_media_generate_thumbnail`.
    fn generate_thumbnail(
        &self,
        media_id: i64,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f32,
    ) -> VlcResult<()>;
}

/// Abstraction over `MediaLib` (`modules/gui/qt/medialibrary/medialib.hpp`).
pub trait MediaLibraryBackend: Send + Sync {
    /// Registers an event listener and returns a token for unregistration.
    fn register_event_listener(&self, listener: MlEventListener) -> MlCallbackToken;

    /// Unregisters a previously registered event listener.
    fn unregister_event_listener(&self, token: MlCallbackToken);

    /// Schedules work on the media library background thread.
    fn run_on_ml_thread(&self, task: Box<dyn FnOnce(&dyn VlcMediaLibraryOps) + Send>);
}

/// Pure-Rust port of `toValidLocalFile(const char *mrl)` from `mlhelper.cpp`.
///
/// Mirrors `QUrl url(mrl); return url.isLocalFile() ? url.toLocalFile() : QString {};`.
/// Returns an empty string if `mrl` is `None`, empty, or not a `file:` URI.
pub fn to_valid_local_file(mrl: Option<&str>) -> String {
    let Some(raw) = mrl.map(str::trim).filter(|s| !s.is_empty()) else {
        return String::new();
    };

    // QUrl::isLocalFile() is true only for the "file" scheme (case-insensitive per RFC 3986).
    let Some((scheme, rest)) = raw.split_once(':') else {
        return String::new();
    };
    if !scheme.eq_ignore_ascii_case("file") {
        return String::new();
    }

    // Strip optional query and fragment components before decoding the path.
    let without_frag = rest.split('#').next().unwrap_or(rest);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);

    let path_part = if let Some(after_slashes) = without_query.strip_prefix("//") {
        // Authority + path: `file:///path`, `file://localhost/path`, or `file://host/share`.
        match after_slashes.find('/') {
            Some(slash_idx) => {
                let host = &after_slashes[..slash_idx];
                let path = &after_slashes[slash_idx..];
                if host.is_empty() || host.eq_ignore_ascii_case("localhost") {
                    normalize_file_path(path)
                } else {
                    // UNC / remote host file URL: `//host/path`
                    format!("//{host}{}", percent_decode(path))
                }
            }
            None => return String::new(),
        }
    } else if without_query.starts_with('/') {
        normalize_file_path(without_query)
    } else {
        return String::new();
    };

    path_part
}

fn normalize_file_path(raw_path: &str) -> String {
    let decoded = percent_decode(raw_path);
    let bytes = decoded.as_bytes();
    // Convert `/C:/...` into `C:/...` matching `QUrl::toLocalFile()` on Windows drive URIs.
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes.len() == 3 || bytes[3] == b'/')
    {
        decoded[1..].to_string()
    } else {
        decoded
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

struct CollectorInner {
    ml: Option<Arc<dyn MediaLibraryBackend>>,
    event_token: Option<MlCallbackToken>,
    pending: HashSet<i64>,
    thumbnails: HashMap<i64, String>,
    finished: bool,
    on_finished: Option<Arc<dyn Fn() + Send + Sync>>,
    debug_logs: Vec<String>,
}

/// One-time collector that triggers small thumbnail generation for a batch of media IDs
/// and accumulates the resulting local file paths keyed by media ID.
pub struct ThumbnailCollector {
    inner: Arc<Mutex<CollectorInner>>,
}

impl Default for ThumbnailCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl ThumbnailCollector {
    /// Creates an idle `ThumbnailCollector`.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CollectorInner {
                ml: None,
                event_token: None,
                pending: HashSet::new(),
                thumbnails: HashMap::new(),
                finished: false,
                on_finished: None,
                debug_logs: Vec::new(),
            })),
        }
    }

    /// Connects a callback invoked when all pending media IDs have finished or been deleted.
    pub fn on_finished<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.inner.lock() {
            guard.on_finished = Some(Arc::new(callback));
        }
    }

    /// Starts thumbnail generation for `ml_ids` on the media library thread.
    ///
    /// Upstream `ThumbnailCollector` is single-use (`assert(!m_ml)`): calling `start`
    /// more than once returns `Err(VlcError::InvalidArg(_))`.
    pub fn start(&self, ml: Arc<dyn MediaLibraryBackend>, ml_ids: &HashSet<i64>) -> VlcResult<()> {
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("collector mutex poisoned".to_string()))?;
            if guard.ml.is_some() {
                return Err(VlcError::InvalidArg(
                    "ThumbnailCollector is only one-time usable".to_string(),
                ));
            }
            guard.ml = Some(Arc::clone(&ml));
            guard.pending = ml_ids.clone();
            guard.finished = false;
        }

        let weak_inner: Weak<Mutex<CollectorInner>> = Arc::downgrade(&self.inner);
        let token = ml.register_event_listener(Arc::new(move |event| {
            if let Some(strong) = weak_inner.upgrade() {
                Self::handle_event(&strong, event);
            }
        }));

        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("collector mutex poisoned".to_string()))?;
            guard.event_token = Some(token);
        }

        let ids: Vec<i64> = ml_ids.iter().copied().collect();
        ml.run_on_ml_thread(Box::new(move |ops| {
            for id in ids {
                let _ = ops.generate_thumbnail(
                    id,
                    VlcMlThumbnailSize::Small,
                    THUMBNAIL_WIDTH,
                    THUMBNAIL_HEIGHT,
                    THUMBNAIL_POSITION,
                );
            }
        }));

        Ok(())
    }

    /// Processes a media library event (`ThumbnailCollector::onVlcMLEvent`).
    pub fn on_vlc_ml_event(&self, event: &VlcMlEvent) {
        Self::handle_event(&self.inner, event);
    }

    fn handle_event(inner: &Arc<Mutex<CollectorInner>>, event: &VlcMlEvent) {
        let id = match event {
            VlcMlEvent::MediaDeleted { entity_id } => *entity_id,
            VlcMlEvent::MediaThumbnailGenerated { media, .. } => media.id,
            VlcMlEvent::Other => return,
        };

        let finished_cb = {
            let Ok(mut guard) = inner.lock() else {
                return;
            };

            if !guard.pending.remove(&id) {
                return;
            }

            if let VlcMlEvent::MediaThumbnailGenerated { media, success, .. } = event {
                let thumb_mrl = media.thumbnails[VlcMlThumbnailSize::Small as usize]
                    .mrl
                    .as_deref();
                let url = to_valid_local_file(thumb_mrl);

                if *success && !url.is_empty() {
                    guard.thumbnails.insert(id, url);
                } else {
                    guard.debug_logs.push(format!(
                        "thumbnail generation failed, id: {id}, url: '{url}'"
                    ));
                }
            }

            if guard.pending.is_empty() {
                guard.finished = true;
                guard.on_finished.clone()
            } else {
                None
            }
        };

        if let Some(cb) = finished_cb {
            cb();
        }
    }

    /// Returns a snapshot of all successfully generated thumbnails (`allGenerated()`).
    pub fn all_generated(&self) -> HashMap<i64, String> {
        self.inner
            .lock()
            .map(|g| g.thumbnails.clone())
            .unwrap_or_default()
    }

    /// Returns a snapshot of the remaining pending media IDs.
    pub fn pending_ids(&self) -> HashSet<i64> {
        self.inner
            .lock()
            .map(|g| g.pending.clone())
            .unwrap_or_default()
    }

    /// Returns whether all pending items have completed.
    pub fn is_finished(&self) -> bool {
        self.inner.lock().map(|g| g.finished).unwrap_or(false)
    }

    /// Returns whether `start` has already been called on this collector.
    pub fn is_started(&self) -> bool {
        self.inner.lock().map(|g| g.ml.is_some()).unwrap_or(false)
    }

    /// Returns diagnostic log messages recorded on failed thumbnail generations.
    pub fn debug_logs(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.debug_logs.clone())
            .unwrap_or_default()
    }
}

impl Drop for ThumbnailCollector {
    fn drop(&mut self) {
        let (ml, token) = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            (guard.ml.take(), guard.event_token.take())
        };

        if let (Some(ml), Some(token)) = (ml, token) {
            ml.unregister_event_listener(token);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    struct MockMediaLib {
        next_token: AtomicU64,
        listeners: Mutex<HashMap<MlCallbackToken, MlEventListener>>,
        requests: Mutex<Vec<(i64, VlcMlThumbnailSize, u32, u32, f32)>>,
        unregistered: Mutex<Vec<MlCallbackToken>>,
    }

    impl MockMediaLib {
        fn new() -> Self {
            Self {
                next_token: AtomicU64::new(1),
                listeners: Mutex::new(HashMap::new()),
                requests: Mutex::new(Vec::new()),
                unregistered: Mutex::new(Vec::new()),
            }
        }

        fn emit(&self, event: &VlcMlEvent) {
            let snapshot: Vec<MlEventListener> = self
                .listeners
                .lock()
                .expect("listeners lock")
                .values()
                .cloned()
                .collect();
            for listener in snapshot {
                listener(event);
            }
        }
    }

    struct MockOps<'a> {
        lib: &'a MockMediaLib,
    }

    impl VlcMediaLibraryOps for MockOps<'_> {
        fn generate_thumbnail(
            &self,
            media_id: i64,
            size: VlcMlThumbnailSize,
            width: u32,
            height: u32,
            position: f32,
        ) -> VlcResult<()> {
            self.lib
                .requests
                .lock()
                .expect("requests lock")
                .push((media_id, size, width, height, position));
            Ok(())
        }
    }

    impl MediaLibraryBackend for MockMediaLib {
        fn register_event_listener(&self, listener: MlEventListener) -> MlCallbackToken {
            let token = self.next_token.fetch_add(1, Ordering::Relaxed);
            self.listeners
                .lock()
                .expect("listeners lock")
                .insert(token, listener);
            token
        }

        fn unregister_event_listener(&self, token: MlCallbackToken) {
            self.listeners
                .lock()
                .expect("listeners lock")
                .remove(&token);
            self.unregistered
                .lock()
                .expect("unregistered lock")
                .push(token);
        }

        fn run_on_ml_thread(&self, task: Box<dyn FnOnce(&dyn VlcMediaLibraryOps) + Send>) {
            let ops = MockOps { lib: self };
            task(&ops);
        }
    }

    #[test]
    fn to_valid_local_file_handles_schemes_and_encoding() {
        assert_eq!(to_valid_local_file(None), "");
        assert_eq!(to_valid_local_file(Some("")), "");
        assert_eq!(
            to_valid_local_file(Some("http://example.com/thumb.png")),
            ""
        );
        assert_eq!(
            to_valid_local_file(Some("file:///tmp/my%20thumb.png")),
            "/tmp/my thumb.png"
        );
        assert_eq!(
            to_valid_local_file(Some("FILE://localhost/var/cache/t1.jpg")),
            "/var/cache/t1.jpg"
        );
        assert_eq!(
            to_valid_local_file(Some("file:///C:/Users/Test/thumb%201.png")),
            "C:/Users/Test/thumb 1.png"
        );
    }

    #[test]
    fn collector_dispatches_and_completes_on_generated_and_deleted_events() {
        let ml = Arc::new(MockMediaLib::new());
        let collector = ThumbnailCollector::new();
        let finished_flag = Arc::new(AtomicBool::new(false));
        let finished_flag_cb = Arc::clone(&finished_flag);
        collector.on_finished(move || {
            finished_flag_cb.store(true, Ordering::SeqCst);
        });

        let ids: HashSet<i64> = [10, 20, 30].into_iter().collect();
        collector
            .start(Arc::clone(&ml) as Arc<dyn MediaLibraryBackend>, &ids)
            .expect("start succeeds");
        assert!(collector.is_started());

        // Second start must fail (one-time usable).
        assert!(matches!(
            collector.start(Arc::clone(&ml) as Arc<dyn MediaLibraryBackend>, &ids),
            Err(VlcError::InvalidArg(_))
        ));

        // Verify thumbnail generation parameters match upstream (Small, 512, 320, 0.15).
        {
            let reqs = ml.requests.lock().expect("requests lock");
            assert_eq!(reqs.len(), 3);
            for &(id, size, w, h, pos) in reqs.iter() {
                assert!(ids.contains(&id));
                assert_eq!(size, VlcMlThumbnailSize::Small);
                assert_eq!(w, THUMBNAIL_WIDTH);
                assert_eq!(h, THUMBNAIL_HEIGHT);
                assert!((pos - THUMBNAIL_POSITION).abs() < f32::EPSILON);
            }
        }

        // Unrelated and unknown-ID events are ignored.
        ml.emit(&VlcMlEvent::Other);
        ml.emit(&VlcMlEvent::MediaDeleted { entity_id: 999 });
        assert!(!finished_flag.load(Ordering::SeqCst));

        // Media 10 succeeds with valid local file MRL.
        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media: VlcMlMedia {
                id: 10,
                thumbnails: [
                    VlcMlThumbnail {
                        mrl: Some("file:///tmp/10.jpg".to_string()),
                        status: VlcMlThumbnailStatus::Available,
                    },
                    VlcMlThumbnail::default(),
                ],
            },
            size: VlcMlThumbnailSize::Small,
            success: true,
        });
        assert!(!finished_flag.load(Ordering::SeqCst));

        // Media 20 fails (b_success = false) even with non-empty MRL.
        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media: VlcMlMedia {
                id: 20,
                thumbnails: [
                    VlcMlThumbnail {
                        mrl: Some("file:///tmp/20.jpg".to_string()),
                        status: VlcMlThumbnailStatus::Failure,
                    },
                    VlcMlThumbnail::default(),
                ],
            },
            size: VlcMlThumbnailSize::Small,
            success: false,
        });
        assert_eq!(collector.debug_logs().len(), 1);
        assert!(!finished_flag.load(Ordering::SeqCst));

        // Media 30 is deleted before thumbnail finishes -> completes batch.
        ml.emit(&VlcMlEvent::MediaDeleted { entity_id: 30 });
        assert!(finished_flag.load(Ordering::SeqCst));
        assert!(collector.is_finished());
        assert!(collector.pending_ids().is_empty());

        let generated = collector.all_generated();
        assert_eq!(generated.len(), 1);
        assert_eq!(generated.get(&10).map(String::as_str), Some("/tmp/10.jpg"));

        // Dropping collector unregisters its listener handle.
        drop(collector);
        assert_eq!(
            ml.unregistered.lock().expect("unregistered lock").as_slice(),
            &[1]
        );
    }

    #[test]
    fn failed_remote_or_empty_mrl_is_not_inserted() {
        let ml = Arc::new(MockMediaLib::new());
        let collector = ThumbnailCollector::new();
        let ids: HashSet<i64> = [42].into_iter().collect();
        collector
            .start(Arc::clone(&ml) as Arc<dyn MediaLibraryBackend>, &ids)
            .expect("start succeeds");

        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media: VlcMlMedia {
                id: 42,
                thumbnails: [
                    VlcMlThumbnail {
                        mrl: Some("https://cdn.example.invalid/thumb.png".to_string()),
                        status: VlcMlThumbnailStatus::Available,
                    },
                    VlcMlThumbnail::default(),
                ],
            },
            size: VlcMlThumbnailSize::Small,
            success: true,
        });

        assert!(collector.is_finished());
        assert!(collector.all_generated().is_empty());
        assert_eq!(collector.debug_logs().len(), 1);
    }
}
