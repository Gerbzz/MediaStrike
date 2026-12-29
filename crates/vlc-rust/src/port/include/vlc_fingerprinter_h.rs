//! Pure-Rust port of `videolan/vlc` `include/vlc_fingerprinter.h` — Fingerprinter abstraction layer.
//!
//! Upstream provenance:
//! - File: `include/vlc_fingerprinter.h` (~91 LOC)
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Reference-counted input item descriptor (`input_item_t`) associated with a
/// [`FingerprintRequest`].
///
/// Mirrors the `input_item_Hold` / `input_item_Release` lifetime semantics of
/// `fingerprint_request_New` and `fingerprint_request_Delete` using `Arc`.
#[derive(Debug)]
pub struct FingerprintInputItem {
    /// Source media URI / MRL.
    pub uri: String,
    /// Human-readable item title or name.
    pub name: String,
    /// Known item duration (`VLC_TICK_INVALID` if unknown).
    pub duration: VlcTick,
    /// Thread-safe metadata store updated when a fingerprint result is applied.
    meta: Mutex<VlcMeta>,
}

impl FingerprintInputItem {
    /// Creates a new reference-counted input item with empty metadata.
    pub fn new(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
    ) -> Arc<Self> {
        Self::with_meta(uri, name, duration, VlcMeta::new())
    }

    /// Creates a new reference-counted input item initialized with `meta`.
    pub fn with_meta(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        meta: VlcMeta,
    ) -> Arc<Self> {
        Arc::new(Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            meta: Mutex::new(meta),
        })
    }

    /// Returns a cloned snapshot of the item's current metadata.
    pub fn meta_snapshot(&self) -> VlcResult<VlcMeta> {
        let guard = self
            .meta
            .lock()
            .map_err(|_| VlcError::Generic("input item metadata lock poisoned".into()))?;
        Ok(guard.clone())
    }

    /// Merges all fields from `meta` into this item's metadata map.
    pub fn apply_meta(&self, meta: &VlcMeta) -> VlcResult<()> {
        let mut guard = self
            .meta
            .lock()
            .map_err(|_| VlcError::Generic("input item metadata lock poisoned".into()))?;
        for (k, v) in &meta.fields {
            guard.set(k.clone(), v.clone());
        }
        Ok(())
    }

    /// Returns the item's duration rounded down to whole seconds (`0` if invalid/non-positive).
    pub fn duration_seconds(&self) -> u32 {
        if self.duration <= VLC_TICK_INVALID {
            return 0;
        }
        let secs = sec_from_vlc_tick(self.duration);
        u32::try_from(secs).unwrap_or(u32::MAX)
    }
}

/// Output payload attached to a [`FingerprintRequest`] (`results` member of
/// `fingerprint_request_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    /// Encoded audio fingerprint string (`psz_fingerprint`), if generated.
    pub fingerprint: Option<String>,
    /// Candidate metadata matches (`metas_array` of `vlc_meta_t`).
    pub metas: Vec<VlcMeta>,
}

impl FingerprintResults {
    /// Creates an empty [`FingerprintResults`] container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the fingerprint string and all candidate metadata entries.
    pub fn clear(&mut self) {
        self.fingerprint = None;
        self.metas.clear();
    }

    /// Appends a candidate metadata record to `metas`.
    pub fn push_meta(&mut self, meta: VlcMeta) {
        self.metas.push(meta);
    }

    /// Returns the number of candidate metadata records.
    pub fn meta_count(&self) -> usize {
        self.metas.len()
    }

    /// Returns a reference to the metadata record at `index`, if present.
    pub fn meta_at(&self, index: usize) -> Option<&VlcMeta> {
        self.metas.get(index)
    }
}

/// Audio/media fingerprinting request (`struct fingerprint_request_t`).
#[derive(Debug, Clone)]
pub struct FingerprintRequest {
    /// Held reference to the target input item (`p_item`).
    pub item: Arc<FingerprintInputItem>,
    /// Track length hint in seconds (`i_duration`), `0` if unknown.
    pub duration: u32,
    /// Fingerprint string and matched metadata candidates (`results`).
    pub results: FingerprintResults,
}

/// C-style alias matching `fingerprint_request_t`.
#[allow(non_camel_case_types)]
pub type fingerprint_request_t = FingerprintRequest;

impl FingerprintRequest {
    /// Allocates and initializes a request for `item` (`fingerprint_request_New`).
    ///
    /// Sets `duration` to `0` (unknown) and leaves `results` empty while holding an
    /// `Arc` reference to `item`.
    pub fn new(item: Arc<FingerprintInputItem>) -> Self {
        Self {
            item,
            duration: 0,
            results: FingerprintResults::new(),
        }
    }

    /// Creates a request with an explicit duration hint in seconds.
    pub fn with_duration(item: Arc<FingerprintInputItem>, duration_secs: u32) -> Self {
        Self {
            item,
            duration: duration_secs,
            results: FingerprintResults::new(),
        }
    }

    /// Returns `duration` converted to [`VlcTick`], or `VLC_TICK_INVALID` when `0`.
    pub fn duration_tick(&self) -> VlcTick {
        if self.duration == 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_sec(i64::from(self.duration))
        }
    }

    /// Updates `duration` (in seconds) from a [`VlcTick`] value (`0` if invalid/non-positive).
    pub fn set_duration_from_tick(&mut self, tick: VlcTick) {
        if tick <= VLC_TICK_INVALID {
            self.duration = 0;
        } else {
            let secs = sec_from_vlc_tick(tick);
            self.duration = u32::try_from(secs).unwrap_or(u32::MAX);
        }
    }

    /// Applies the candidate metadata at `result_id` onto `self.item`.
    pub fn apply_result(&self, result_id: usize) -> VlcResult<()> {
        let meta = self.results.metas.get(result_id).ok_or_else(|| {
            VlcError::NotFound(format!(
                "fingerprint result index {result_id} out of range (len={})",
                self.results.metas.len()
            ))
        })?;
        self.item.apply_meta(meta)
    }
}

/// Pure-Rust equivalent of `static inline fingerprint_request_New`.
pub fn fingerprint_request_new(item: Arc<FingerprintInputItem>) -> FingerprintRequest {
    FingerprintRequest::new(item)
}

/// Pure-Rust equivalent of `static inline fingerprint_request_Delete`.
///
/// Consumes and drops the request, releasing its held `Arc` to `item`, the
/// fingerprint string, and all result metadata entries.
pub fn fingerprint_request_delete(request: FingerprintRequest) {
    drop(request);
}

/// Backend interface implemented by concrete fingerprinter modules
/// (`fingerprinter_sys_t` + `pf_enqueue` / `pf_getresults` / `pf_apply`).
pub trait FingerprinterBackend: Send {
    /// Human-readable module name for diagnostics (`module_t *p_module`).
    fn module_name(&self) -> &str;

    /// Queues `request` for fingerprint computation and lookup (`pf_enqueue`).
    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()>;

    /// Pops the next completed [`FingerprintRequest`], if any (`pf_getresults`).
    fn get_results(&mut self) -> Option<FingerprintRequest>;

    /// Applies result `result_id` from `request` to its input item (`pf_apply`).
    fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
        request.apply_result(result_id)
    }
}

/// Fingerprinter service thread handle (`struct fingerprinter_thread_t`).
pub struct FingerprinterThread {
    /// Parent/object identifier mirroring `struct vlc_object_t obj`.
    pub object_name: String,
    /// Loaded fingerprinter module name (`module_t *p_module`).
    pub module_name: Option<String>,
    /// Opaque module implementation (`fingerprinter_sys_t *p_sys` + callbacks).
    sys: Option<Box<dyn FingerprinterBackend>>,
}

/// C-style alias matching `fingerprinter_thread_t`.
#[allow(non_camel_case_types)]
pub type fingerprinter_thread_t = FingerprinterThread;

impl FingerprinterThread {
    /// Creates a [`FingerprinterThread`] backed by the given [`FingerprinterBackend`].
    pub fn create(
        parent_name: impl Into<String>,
        backend: Box<dyn FingerprinterBackend>,
    ) -> Self {
        let module_name = Some(backend.module_name().to_owned());
        Self {
            object_name: parent_name.into(),
            module_name,
            sys: Some(backend),
        }
    }

    /// Creates a [`FingerprinterThread`] with no loaded backend module.
    pub fn create_unloaded(parent_name: impl Into<String>) -> Self {
        Self {
            object_name: parent_name.into(),
            module_name: None,
            sys: None,
        }
    }

    /// Returns `true` if a fingerprinter module backend is currently attached.
    pub fn is_loaded(&self) -> bool {
        self.sys.is_some()
    }

    /// Enqueues a [`FingerprintRequest`] on the underlying module (`pf_enqueue`).
    pub fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
        let backend = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        backend.enqueue(request)
    }

    /// Retrieves the next completed [`FingerprintRequest`], if ready (`pf_getresults`).
    pub fn get_results(&mut self) -> Option<FingerprintRequest> {
        self.sys.as_mut()?.get_results()
    }

    /// Applies the candidate metadata at `result_id` to `request.item` (`pf_apply`).
    pub fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
        let backend = self.sys.as_mut().ok_or(VlcError::NoObj)?;
        backend.apply(request, result_id)
    }

    /// Releases the fingerprinter thread and its backend (`fingerprinter_Destroy`).
    pub fn destroy(mut self) {
        self.sys.take();
        self.module_name = None;
    }
}

/// Creates a fingerprinter thread instance (`VLC_API fingerprinter_Create`).
pub fn fingerprinter_create(
    parent_name: impl Into<String>,
    backend: Box<dyn FingerprinterBackend>,
) -> VlcResult<FingerprinterThread> {
    let parent = parent_name.into();
    if parent.is_empty() {
        return Err(VlcError::InvalidArg("parent object name cannot be empty".into()));
    }
    Ok(FingerprinterThread::create(parent, backend))
}

/// Destroys a fingerprinter thread instance (`VLC_API fingerprinter_Destroy`).
pub fn fingerprinter_destroy(fingerprinter: FingerprinterThread) {
    fingerprinter.destroy();
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct MockFingerprinter {
        completed: VecDeque<FingerprintRequest>,
        applied_count: Arc<AtomicUsize>,
    }

    impl MockFingerprinter {
        fn new(applied_count: Arc<AtomicUsize>) -> Self {
            Self {
                completed: VecDeque::new(),
                applied_count,
            }
        }
    }

    impl FingerprinterBackend for MockFingerprinter {
        fn module_name(&self) -> &str {
            "mock_chromaprint"
        }

        fn enqueue(&mut self, mut request: FingerprintRequest) -> VlcResult<()> {
            request.results.fingerprint = Some("AQADtNKSJJES".to_owned());

            let mut first = VlcMeta::new();
            first.set("title", "Track One");
            first.set("artist", "Example Artist");
            request.results.push_meta(first);

            let mut second = VlcMeta::new();
            second.set("title", "Track One (Live)");
            request.results.push_meta(second);

            self.completed.push_back(request);
            Ok(())
        }

        fn get_results(&mut self) -> Option<FingerprintRequest> {
            self.completed.pop_front()
        }

        fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
            request.apply_result(result_id)?;
            self.applied_count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    #[test]
    fn request_new_holds_item_and_defaults_duration_to_zero() {
        let item = FingerprintInputItem::new("file:///music/song.flac", "song.flac", vlc_tick_from_sec(215));
        assert_eq!(Arc::strong_count(&item), 1);
        assert_eq!(item.duration_seconds(), 215);

        let mut req = fingerprint_request_new(Arc::clone(&item));
        assert_eq!(Arc::strong_count(&item), 2);
        assert_eq!(req.duration, 0);
        assert_eq!(req.duration_tick(), VLC_TICK_INVALID);
        assert!(req.results.fingerprint.is_none());
        assert_eq!(req.results.meta_count(), 0);

        req.set_duration_from_tick(vlc_tick_from_sec(215));
        assert_eq!(req.duration, 215);
        assert_eq!(req.duration_tick(), vlc_tick_from_sec(215));

        fingerprint_request_delete(req);
        assert_eq!(Arc::strong_count(&item), 1);
    }

    #[test]
    fn fingerprinter_enqueue_get_results_and_apply_updates_item_meta() {
        let item = FingerprintInputItem::new("file:///music/unknown.mp3", "unknown.mp3", VLC_TICK_INVALID);
        let req = FingerprintRequest::with_duration(Arc::clone(&item), 180);
        let applied_count = Arc::new(AtomicUsize::new(0));

        let mut fp = fingerprinter_create(
            "playlist",
            Box::new(MockFingerprinter::new(Arc::clone(&applied_count))),
        )
        .expect("fingerprinter_create should succeed");
        assert!(fp.is_loaded());
        assert_eq!(fp.module_name.as_deref(), Some("mock_chromaprint"));

        fp.enqueue(req).expect("enqueue should succeed");
        let mut done = fp.get_results().expect("result should be queued");
        assert!(fp.get_results().is_none());

        assert_eq!(done.results.fingerprint.as_deref(), Some("AQADtNKSJJES"));
        assert_eq!(done.results.meta_count(), 2);
        assert_eq!(
            done.results.meta_at(1).and_then(|m| m.get("title")),
            Some("Track One (Live)")
        );

        fp.apply(&mut done, 0).expect("apply index 0 should succeed");
        assert_eq!(applied_count.load(Ordering::Relaxed), 1);
        let snapshot = item.meta_snapshot().expect("meta lock should succeed");
        assert_eq!(snapshot.get("title"), Some("Track One"));
        assert_eq!(snapshot.get("artist"), Some("Example Artist"));

        let err = fp.apply(&mut done, 99).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));

        done.results.clear();
        assert!(done.results.fingerprint.is_none());
        assert_eq!(done.results.meta_count(), 0);

        fingerprinter_destroy(fp);
    }

    #[test]
    fn unloaded_thread_and_empty_parent_return_expected_errors() {
        let applied_count = Arc::new(AtomicUsize::new(0));
        let err = fingerprinter_create("", Box::new(MockFingerprinter::new(applied_count)))
            .err()
            .expect("empty parent should fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let item = FingerprintInputItem::new("file:///a.ogg", "a.ogg", VLC_TICK_INVALID);
        let mut req = FingerprintRequest::new(item);
        let mut unloaded = FingerprinterThread::create_unloaded("root");
        assert!(!unloaded.is_loaded());
        assert!(unloaded.get_results().is_none());
        assert_eq!(unloaded.enqueue(req.clone()), Err(VlcError::NoObj));
        assert_eq!(unloaded.apply(&mut req, 0), Err(VlcError::NoObj));
    }
}
