//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/thumbnailcollector.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/thumbnailcollector.hpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Collects generated media-library thumbnails for a batch of media IDs and
//! notifies listeners once all pending items have either completed or been deleted.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Media-library entity identifier (`int64_t`).
pub type MediaId = i64;

/// Default thumbnail width requested for small medialibrary previews.
pub const DEFAULT_THUMBNAIL_WIDTH: u32 = 512;

/// Default thumbnail height requested for small medialibrary previews.
pub const DEFAULT_THUMBNAIL_HEIGHT: u32 = 320;

/// Default normalized seek position (`0.15`) for thumbnail generation.
pub const DEFAULT_THUMBNAIL_POSITION: f64 = 0.15;

/// Thumbnail slot types (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small,
    Banner,
}

/// Media-library thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
}

/// Minimal media descriptor carried by medialibrary events (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlMedia {
    pub id: MediaId,
    pub thumbnails: HashMap<VlcMlThumbnailSize, VlcMlThumbnail>,
}

impl VlcMlMedia {
    pub fn new(id: MediaId) -> Self {
        Self {
            id,
            thumbnails: HashMap::new(),
        }
    }
}

/// Medialibrary event payload (`vlc_ml_event_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEvent {
    MediaDeleted {
        entity_id: MediaId,
    },
    MediaThumbnailGenerated {
        media_id: MediaId,
        size: VlcMlThumbnailSize,
        success: bool,
        mrl: Option<String>,
    },
    Other,
}

impl VlcMlEvent {
    /// Extracts the associated media ID if this event is relevant to thumbnail collection.
    pub fn media_id(&self) -> Option<MediaId> {
        match *self {
            Self::MediaDeleted { entity_id } => Some(entity_id),
            Self::MediaThumbnailGenerated { media_id, .. } => Some(media_id),
            Self::Other => None,
        }
    }
}

/// Opaque callback registration token (`vlc_ml_event_callback_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMlEventCallback {
    pub id: u64,
}

/// Type-erased medialibrary event listener callback.
pub type MlEventListener = Arc<dyn Fn(&VlcMlEvent) + Send + Sync>;

/// RAII handle mirroring `std::unique_ptr<vlc_ml_event_callback_t, deleter>`.
///
/// Automatically unregisters the event listener when dropped or reset.
pub struct MlEventHandle {
    callback: Option<VlcMlEventCallback>,
    unregister: Option<Box<dyn FnOnce(VlcMlEventCallback) + Send + Sync>>,
}

impl MlEventHandle {
    pub fn new(
        callback: VlcMlEventCallback,
        unregister: impl FnOnce(VlcMlEventCallback) + Send + Sync + 'static,
    ) -> Self {
        Self {
            callback: Some(callback),
            unregister: Some(Box::new(unregister)),
        }
    }

    pub fn callback(&self) -> Option<VlcMlEventCallback> {
        self.callback
    }

    /// Unregisters the currently held callback (if any) and releases the handle.
    pub fn reset(&mut self) {
        if let (Some(cb), Some(unreg)) = (self.callback.take(), self.unregister.take()) {
            unreg(cb);
        }
    }
}

impl Drop for MlEventHandle {
    fn drop(&mut self) {
        self.reset();
    }
}

/// Interface mirroring Qt's `MediaLib` wrapper over `vlc_medialibrary_t`.
pub trait MediaLib: Send + Sync {
    fn register_event_listener(&self, listener: MlEventListener) -> VlcResult<MlEventHandle>;

    fn generate_thumbnail(
        &self,
        media_id: MediaId,
        size: VlcMlThumbnailSize,
        width: u32,
        height: u32,
        position: f64,
    ) -> VlcResult<()>;
}

/// Converts a medialibrary MRL or local path into a validated local file path.
pub fn to_valid_local_file(mrl: &str) -> Option<String> {
    if mrl.is_empty() {
        return None;
    }

    if let Some(rest) = mrl.strip_prefix("file://") {
        let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
            format!("/{after_localhost}")
        } else {
            rest.to_string()
        };

        // Normalize Windows drive-letter URLs such as `file:///C:/thumbs/a.jpg`.
        let bytes = path_part.as_bytes();
        let normalized = if bytes.len() >= 4
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
            && (bytes[3] == b'/' || bytes[3] == b'\\')
        {
            &path_part[1..]
        } else {
            path_part.as_str()
        };

        if normalized.is_empty() {
            None
        } else {
            Some(normalized.to_string())
        }
    } else if mrl.contains("://") {
        None
    } else {
        Some(mrl.to_string())
    }
}

struct CollectorState {
    ml: Option<Arc<dyn MediaLib>>,
    pending: HashSet<MediaId>,
    thumbnails: HashMap<MediaId, String>,
    finished_emitted: bool,
}

type FinishedSlot = Arc<dyn Fn() + Send + Sync>;

/// Pure-Rust counterpart to Qt's `ThumbnailCollector`.
///
/// Tracks a one-shot batch of medialibrary thumbnail requests and collects the
/// resulting local file paths keyed by [`MediaId`].
pub struct ThumbnailCollector {
    state: Arc<Mutex<CollectorState>>,
    event_handle: Mutex<Option<MlEventHandle>>,
    finished_listeners: Arc<Mutex<Vec<FinishedSlot>>>,
    alive: Arc<AtomicBool>,
}

impl Default for ThumbnailCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ThumbnailCollector {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        if let Ok(mut guard) = self.event_handle.lock() {
            *guard = None;
        }
    }
}

impl ThumbnailCollector {
    /// Creates a new unstarted `ThumbnailCollector` (mirrors `ThumbnailCollector(QObject *parent = nullptr)`).
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(CollectorState {
                ml: None,
                pending: HashSet::new(),
                thumbnails: HashMap::new(),
                finished_emitted: false,
            })),
            event_handle: Mutex::new(None),
            finished_listeners: Arc::new(Mutex::new(Vec::new())),
            alive: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Registers a listener invoked when the `finished` signal fires.
    pub fn connect_finished(&self, listener: impl Fn() + Send + Sync + 'static) {
        if let Ok(mut listeners) = self.finished_listeners.lock() {
            listeners.push(Arc::new(listener));
        }
    }

    /// Starts thumbnail generation for `ml_ids` on `ml`.
    ///
    /// A `ThumbnailCollector` instance is single-use; calling `start` more than
    /// once returns `VlcError::Generic`.
    pub fn start(&self, ml: Arc<dyn MediaLib>, ml_ids: &HashSet<MediaId>) -> VlcResult<()> {
        let mut emit_immediately = false;
        {
            let mut state = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("collector mutex poisoned".into()))?;
            if state.ml.is_some() {
                return Err(VlcError::Generic(
                    "ThumbnailCollector can only be started once".into(),
                ));
            }
            state.ml = Some(Arc::clone(&ml));
            state.pending = ml_ids.clone();
            if state.pending.is_empty() {
                state.finished_emitted = true;
                emit_immediately = true;
            }
        }

        let state_ref = Arc::clone(&self.state);
        let listeners_ref = Arc::clone(&self.finished_listeners);
        let alive_ref = Arc::clone(&self.alive);

        let handle = ml.register_event_listener(Arc::new(move |event| {
            if alive_ref.load(Ordering::Acquire) {
                Self::handle_ml_event(&state_ref, &listeners_ref, event);
            }
        }))?;

        {
            let mut handle_guard = self
                .event_handle
                .lock()
                .map_err(|_| VlcError::Generic("event handle mutex poisoned".into()))?;
            *handle_guard = Some(handle);
        }

        for &id in ml_ids {
            ml.generate_thumbnail(
                id,
                VlcMlThumbnailSize::Small,
                DEFAULT_THUMBNAIL_WIDTH,
                DEFAULT_THUMBNAIL_HEIGHT,
                DEFAULT_THUMBNAIL_POSITION,
            )?;
        }

        if emit_immediately {
            Self::emit_finished(&self.finished_listeners);
        }

        Ok(())
    }

    /// Returns a snapshot of all successfully generated thumbnail paths (`allGenerated()`).
    pub fn all_generated(&self) -> HashMap<MediaId, String> {
        self.state
            .lock()
            .map(|s| s.thumbnails.clone())
            .unwrap_or_default()
    }

    /// Returns the number of media IDs still awaiting completion or deletion.
    pub fn pending_count(&self) -> usize {
        self.state.lock().map(|s| s.pending.len()).unwrap_or(0)
    }

    /// Returns `true` once `start` has completed all pending items and emitted `finished`.
    pub fn is_finished(&self) -> bool {
        self.state
            .lock()
            .map(|s| s.finished_emitted)
            .unwrap_or(false)
    }

    /// Processes a single medialibrary event (`onVlcMLEvent`).
    pub fn on_vlc_ml_event(&self, event: &VlcMlEvent) {
        Self::handle_ml_event(&self.state, &self.finished_listeners, event);
    }

    fn handle_ml_event(
        state_arc: &Arc<Mutex<CollectorState>>,
        listeners_arc: &Arc<Mutex<Vec<FinishedSlot>>>,
        event: &VlcMlEvent,
    ) {
        let Some(id) = event.media_id() else {
            return;
        };

        let should_emit_finished = {
            let Ok(mut state) = state_arc.lock() else {
                return;
            };

            if !state.pending.remove(&id) {
                return;
            }

            if let VlcMlEvent::MediaThumbnailGenerated {
                size,
                success,
                mrl,
                ..
            } = event
            {
                if *size == VlcMlThumbnailSize::Small && *success {
                    if let Some(path) = mrl.as_deref().and_then(to_valid_local_file) {
                        state.thumbnails.insert(id, path);
                    }
                }
            }

            if state.pending.is_empty() && !state.finished_emitted {
                state.finished_emitted = true;
                true
            } else {
                false
            }
        };

        if should_emit_finished {
            Self::emit_finished(listeners_arc);
        }
    }

    fn emit_finished(listeners_arc: &Arc<Mutex<Vec<FinishedSlot>>>) {
        let snapshot: Vec<FinishedSlot> = match listeners_arc.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        for slot in snapshot {
            slot();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockMediaLib {
        next_cb_id: Mutex<u64>,
        listeners: Arc<Mutex<HashMap<u64, MlEventListener>>>,
        requests: Mutex<Vec<(MediaId, VlcMlThumbnailSize, u32, u32, f64)>>,
        unregistered_count: Arc<AtomicUsize>,
    }

    impl MockMediaLib {
        fn new() -> Self {
            Self {
                next_cb_id: Mutex::new(1),
                listeners: Arc::new(Mutex::new(HashMap::new())),
                requests: Mutex::new(Vec::new()),
                unregistered_count: Arc::new(AtomicUsize::new(0)),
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

    impl MediaLib for MockMediaLib {
        fn register_event_listener(&self, listener: MlEventListener) -> VlcResult<MlEventHandle> {
            let id = {
                let mut guard = self.next_cb_id.lock().expect("id lock");
                let current = *guard;
                *guard += 1;
                current
            };
            self.listeners
                .lock()
                .expect("listeners lock")
                .insert(id, listener);

            let listeners = Arc::clone(&self.listeners);
            let unreg_count = Arc::clone(&self.unregistered_count);
            Ok(MlEventHandle::new(
                VlcMlEventCallback { id },
                move |cb| {
                    if let Ok(mut map) = listeners.lock() {
                        map.remove(&cb.id);
                    }
                    unreg_count.fetch_add(1, Ordering::SeqCst);
                },
            ))
        }

        fn generate_thumbnail(
            &self,
            media_id: MediaId,
            size: VlcMlThumbnailSize,
            width: u32,
            height: u32,
            position: f64,
        ) -> VlcResult<()> {
            self.requests
                .lock()
                .expect("requests lock")
                .push((media_id, size, width, height, position));
            Ok(())
        }
    }

    #[test]
    fn collects_thumbnails_and_handles_deletions_and_failures() {
        let ml = Arc::new(MockMediaLib::new());
        let collector = ThumbnailCollector::new();
        let finished_calls = Arc::new(AtomicUsize::new(0));
        let finished_clone = Arc::clone(&finished_calls);
        collector.connect_finished(move || {
            finished_clone.fetch_add(1, Ordering::SeqCst);
        });

        let ids: HashSet<MediaId> = [10, 20, 30].into_iter().collect();
        collector.start(Arc::clone(&ml) as Arc<dyn MediaLib>, &ids).unwrap();
        assert_eq!(collector.pending_count(), 3);
        assert_eq!(ml.requests.lock().unwrap().len(), 3);

        // Unrelated ID and unrelated event are ignored.
        ml.emit(&VlcMlEvent::Other);
        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media_id: 999,
            size: VlcMlThumbnailSize::Small,
            success: true,
            mrl: Some("file:///tmp/ignored.jpg".into()),
        });
        assert_eq!(collector.pending_count(), 3);

        // Success on ID 10, failure on ID 20, deletion of ID 30.
        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media_id: 10,
            size: VlcMlThumbnailSize::Small,
            success: true,
            mrl: Some("file:///tmp/thumb_10.jpg".into()),
        });
        ml.emit(&VlcMlEvent::MediaThumbnailGenerated {
            media_id: 20,
            size: VlcMlThumbnailSize::Small,
            success: false,
            mrl: Some("file:///tmp/thumb_20.jpg".into()),
        });
        assert_eq!(finished_calls.load(Ordering::SeqCst), 0);

        ml.emit(&VlcMlEvent::MediaDeleted { entity_id: 30 });
        assert_eq!(finished_calls.load(Ordering::SeqCst), 1);
        assert!(collector.is_finished());
        assert_eq!(collector.pending_count(), 0);

        let generated = collector.all_generated();
        assert_eq!(generated.len(), 1);
        assert_eq!(generated.get(&10).map(String::as_str), Some("/tmp/thumb_10.jpg"));
    }

    #[test]
    fn start_is_single_use_and_drop_unregisters_listener() {
        let ml = Arc::new(MockMediaLib::new());
        {
            let collector = ThumbnailCollector::new();
            let ids: HashSet<MediaId> = [42].into_iter().collect();
            collector
                .start(Arc::clone(&ml) as Arc<dyn MediaLib>, &ids)
                .unwrap();

            let second = collector.start(Arc::clone(&ml) as Arc<dyn MediaLib>, &ids);
            assert!(matches!(second, Err(VlcError::Generic(_))));
            assert_eq!(ml.unregistered_count.load(Ordering::SeqCst), 0);
        }
        assert_eq!(ml.unregistered_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn empty_batch_finishes_immediately_and_url_conversion_filters_schemes() {
        let ml = Arc::new(MockMediaLib::new());
        let collector = ThumbnailCollector::new();
        let finished_calls = Arc::new(AtomicUsize::new(0));
        let finished_clone = Arc::clone(&finished_calls);
        collector.connect_finished(move || {
            finished_clone.fetch_add(1, Ordering::SeqCst);
        });

        collector
            .start(Arc::clone(&ml) as Arc<dyn MediaLib>, &HashSet::new())
            .unwrap();
        assert!(collector.is_finished());
        assert_eq!(finished_calls.load(Ordering::SeqCst), 1);

        assert_eq!(
            to_valid_local_file("file:///C:/cache/thumb.png").as_deref(),
            Some("C:/cache/thumb.png")
        );
        assert_eq!(
            to_valid_local_file("file://localhost/var/tmp/thumb.png").as_deref(),
            Some("/var/tmp/thumb.png")
        );
        assert_eq!(to_valid_local_file("https://example.com/thumb.png"), None);
        assert_eq!(to_valid_local_file(""), None);
    }
}
