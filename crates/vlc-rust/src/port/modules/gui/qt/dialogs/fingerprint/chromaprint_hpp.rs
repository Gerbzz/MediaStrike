//! Pure-Rust port of `modules/gui/qt/dialogs/fingerprint/chromaprint.hpp` from `videolan/vlc`.
//!
//! Upstream file: `modules/gui/qt/dialogs/fingerprint/chromaprint.hpp` (59 LOC),
//! together with its `chromaprint.cpp` / `vlc_fingerprinter.h` behavioral contract.
//! Copyright (C) 2012 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / `GPL-2.0-or-later`.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// VLC variable name observed by `Chromaprint::results_available`.
pub const CHROMAPRINT_RESULTS_AVAILABLE_VAR: &str = "results-available";

/// VLC module name required for Chromaprint stream output fingerprinting.
pub const CHROMAPRINT_MODULE_NAME: &str = "stream_out_chromaprint";

/// Standard VLC callback return code indicating success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error return code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Pure-Rust representation of `qt_intf_t` passed to `Chromaprint`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntf {
    pub object_name: String,
    pub chromaprint_module_available: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            object_name: "qt".to_string(),
            chromaprint_module_available: true,
        }
    }
}

impl QtIntf {
    /// Creates a new Qt interface descriptor with the Chromaprint module enabled.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            chromaprint_module_available: true,
        }
    }

    /// Configures whether `stream_out_chromaprint` is available in this interface.
    pub fn with_chromaprint_module(mut self, available: bool) -> Self {
        self.chromaprint_module_available = available;
        self
    }
}

/// Pure-Rust representation of `input_item_t` for fingerprint requests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates an input item with unknown duration (`VLC_TICK_INVALID`) and empty metadata.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Creates an input item with an explicit duration in VLC ticks.
    pub fn with_duration(uri: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            duration,
            meta: VlcMeta::new(),
        }
    }

    /// Returns the item's URI.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns the item's duration in VLC ticks.
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns an immutable reference to the item's metadata.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }

    /// Returns a mutable reference to the item's metadata.
    pub fn meta_mut(&mut self) -> &mut VlcMeta {
        &mut self.meta
    }
}

/// Results payload inside `fingerprint_request_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    /// Encoded AcoustID / Chromaprint fingerprint (`psz_fingerprint`).
    pub fingerprint: Option<String>,
    /// Candidate metadata records returned by lookup (`metas_array`).
    pub metas: Vec<VlcMeta>,
}

/// Pure-Rust port of `fingerprint_request_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintRequest {
    /// Target media item (`p_item`).
    pub item: InputItem,
    /// Track length hint in seconds (`i_duration`), `0` if unknown.
    pub duration: u32,
    /// Computed fingerprint and candidate metadata results (`results`).
    pub results: FingerprintResults,
    /// Index of the candidate metadata applied via `Chromaprint::apply`, if any.
    pub applied_result_id: Option<usize>,
}

impl FingerprintRequest {
    /// Allocates and initializes a new fingerprint request for `item`
    /// (mirrors `fingerprint_request_New` and duration extraction).
    pub fn new(item: InputItem) -> Self {
        let duration = if item.duration != VLC_TICK_INVALID && item.duration > 0 {
            let secs = sec_from_vlc_tick(item.duration);
            if secs > 0 {
                secs.min(u32::MAX as i64) as u32
            } else {
                0
            }
        } else {
            0
        };

        Self {
            item,
            duration,
            results: FingerprintResults::default(),
            applied_result_id: None,
        }
    }
}

/// Pure-Rust port of `fingerprinter_thread_t`.
#[derive(Debug, Default)]
pub struct FingerprinterThread {
    pending: VecDeque<FingerprintRequest>,
    completed: VecDeque<FingerprintRequest>,
    active: bool,
    callbacks: Vec<String>,
}

impl FingerprinterThread {
    /// Creates an active fingerprinter thread queue (`fingerprinter_Create`).
    pub fn new() -> Self {
        Self {
            pending: VecDeque::new(),
            completed: VecDeque::new(),
            active: true,
            callbacks: Vec::new(),
        }
    }

    /// Registers a named variable callback (such as `"results-available"`).
    pub fn add_callback(&mut self, var_name: impl Into<String>) {
        self.callbacks.push(var_name.into());
    }

    /// Returns registered variable callback names.
    pub fn callbacks(&self) -> &[String] {
        &self.callbacks
    }

    /// Enqueues a fingerprint request (`pf_enqueue`).
    pub fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::NoObj);
        }
        self.pending.push_back(request);
        Ok(())
    }

    /// Completes the oldest pending request with a fingerprint and metadata candidates.
    ///
    /// Returns `true` if a pending request was transitioned to completed.
    pub fn complete_next(&mut self, fingerprint: impl Into<String>, metas: Vec<VlcMeta>) -> bool {
        if !self.active {
            return false;
        }
        let Some(mut req) = self.pending.pop_front() else {
            return false;
        };
        req.results.fingerprint = Some(fingerprint.into());
        req.results.metas = metas;
        self.completed.push_back(req);
        true
    }

    /// Pops the next completed request (`pf_getresults`).
    pub fn get_results(&mut self) -> Option<FingerprintRequest> {
        if !self.active {
            return None;
        }
        self.completed.pop_front()
    }

    /// Applies candidate metadata at `id` from `request.results.metas` onto `request.item.meta`
    /// (`pf_apply`).
    pub fn apply(&self, request: &mut FingerprintRequest, id: usize) -> VlcResult<()> {
        if !self.active {
            return Err(VlcError::NoObj);
        }
        let selected = request.results.metas.get(id).ok_or_else(|| {
            VlcError::InvalidArg(format!("fingerprint result index {id} out of bounds"))
        })?;
        for (key, value) in &selected.fields {
            request.item.meta.set(key.clone(), value.clone());
        }
        request.applied_result_id = Some(id);
        Ok(())
    }

    /// Number of queued requests awaiting completion.
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Number of completed requests waiting to be fetched.
    pub fn results_len(&self) -> usize {
        self.completed.len()
    }

    /// Whether the fingerprinter thread is active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Shuts down the fingerprinter thread (`fingerprinter_Destroy`).
    pub fn shutdown(&mut self) {
        self.active = false;
        self.pending.clear();
        self.completed.clear();
        self.callbacks.clear();
    }
}

type FinishedListener = Arc<dyn Fn() + Send + Sync>;

/// Pure-Rust port of `class Chromaprint : public QObject`.
///
/// Coordinates audio fingerprint submission, completion notification (`finished` signal),
/// result retrieval, and metadata application for Qt dialogs.
pub struct Chromaprint {
    intf: Option<QtIntf>,
    fingerprinter: Option<FingerprinterThread>,
    finished_listeners: Arc<Mutex<Vec<FinishedListener>>>,
    finished_count: Arc<AtomicUsize>,
}

impl Default for Chromaprint {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Chromaprint {
    /// Constructs a `Chromaprint` helper for the given Qt interface (`Chromaprint(qt_intf_t *p_intf = NULL)`).
    ///
    /// When `intf` is `Some` and its Chromaprint module is available, creates an active
    /// `FingerprinterThread` and registers the `"results-available"` callback.
    pub fn new(intf: Option<QtIntf>) -> Self {
        let fingerprinter = intf.as_ref().and_then(|qt| {
            if qt.chromaprint_module_available {
                let mut fp = FingerprinterThread::new();
                fp.add_callback(CHROMAPRINT_RESULTS_AVAILABLE_VAR);
                Some(fp)
            } else {
                None
            }
        });

        Self {
            intf,
            fingerprinter,
            finished_listeners: Arc::new(Mutex::new(Vec::new())),
            finished_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Convenience constructor using `QtIntf::default()`.
    pub fn with_default_intf() -> Self {
        Self::new(Some(QtIntf::default()))
    }

    /// Returns the attached Qt interface descriptor, if any.
    pub fn intf(&self) -> Option<&QtIntf> {
        self.intf.as_ref()
    }

    /// Returns an immutable reference to the underlying fingerprinter thread, if initialized.
    pub fn fingerprinter(&self) -> Option<&FingerprinterThread> {
        self.fingerprinter.as_ref()
    }

    /// Returns a mutable reference to the underlying fingerprinter thread, if initialized.
    pub fn fingerprinter_mut(&mut self) -> Option<&mut FingerprinterThread> {
        self.fingerprinter.as_mut()
    }

    /// Enqueues an `InputItem` for acoustic fingerprinting (`bool enqueue(input_item_t *p_item)`).
    pub fn enqueue(&mut self, item: InputItem) -> bool {
        let Some(fp) = self.fingerprinter.as_mut() else {
            return false;
        };
        let req = FingerprintRequest::new(item);
        fp.enqueue(req).is_ok()
    }

    /// VLC variable callback invoked when fingerprinter results become available
    /// (`static int results_available(...)`).
    pub fn results_available(
        chromaprint: &Chromaprint,
        _var_name: &str,
        _old_val: VlcValue,
        _new_val: VlcValue,
    ) -> i32 {
        chromaprint.finish();
        VLC_SUCCESS
    }

    /// Fetches the next completed fingerprint request (`fingerprint_request_t * fetchResults()`).
    pub fn fetch_results(&mut self) -> Option<FingerprintRequest> {
        self.fingerprinter.as_mut()?.get_results()
    }

    /// Applies the candidate metadata entry `id` from `request` onto `request.item`
    /// (`void apply(fingerprint_request_t *, size_t i_id)`).
    pub fn apply(&self, request: &mut FingerprintRequest, id: usize) -> VlcResult<()> {
        let fp = self.fingerprinter.as_ref().ok_or(VlcError::NoObj)?;
        fp.apply(request, id)
    }

    /// Checks whether `uri` uses a scheme/path supported by Chromaprint
    /// (`static bool isSupported(QString uri)`).
    pub fn is_supported(uri: &str) -> bool {
        uri.starts_with("file://") || uri.starts_with('/')
    }

    /// Checks both URI support and whether the configured interface has `stream_out_chromaprint`.
    pub fn is_supported_in_intf(&self, uri: &str) -> bool {
        self.intf
            .as_ref()
            .is_some_and(|qt| qt.chromaprint_module_available)
            && Self::is_supported(uri)
    }

    /// Connects a slot/callback to the `finished()` signal (`signals: void finished()`).
    pub fn connect_finished<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        if let Ok(mut listeners) = self.finished_listeners.lock() {
            listeners.push(Arc::new(callback));
        }
    }

    /// Returns the number of times the `finished()` signal has been emitted.
    pub fn finished_count(&self) -> usize {
        self.finished_count.load(Ordering::SeqCst)
    }

    /// Completes the oldest pending request and emits `results-available` -> `finished()`.
    pub fn complete_next_request(
        &mut self,
        fingerprint: impl Into<String>,
        metas: Vec<VlcMeta>,
    ) -> bool {
        let completed = self
            .fingerprinter
            .as_mut()
            .is_some_and(|fp| fp.complete_next(fingerprint, metas));
        if completed {
            let _ = Self::results_available(
                self,
                CHROMAPRINT_RESULTS_AVAILABLE_VAR,
                VlcValue::Void,
                VlcValue::Bool(true),
            );
        }
        completed
    }

    /// Emits the `finished()` signal (`private: void finish() { emit finished(); }`).
    fn finish(&self) {
        self.finished_count.fetch_add(1, Ordering::SeqCst);
        let snapshot = match self.finished_listeners.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        for listener in snapshot {
            listener();
        }
    }
}

impl Drop for Chromaprint {
    fn drop(&mut self) {
        if let Some(fp) = self.fingerprinter.as_mut() {
            fp.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn test_is_supported_uris() {
        assert!(Chromaprint::is_supported("file:///music/song.mp3"));
        assert!(Chromaprint::is_supported("/home/user/song.flac"));
        assert!(!Chromaprint::is_supported("https://example.com/song.mp3"));
        assert!(!Chromaprint::is_supported("relative/song.mp3"));
        assert!(!Chromaprint::is_supported(""));

        let disabled_intf = QtIntf::default().with_chromaprint_module(false);
        let disabled_cp = Chromaprint::new(Some(disabled_intf));
        assert!(!disabled_cp.is_supported_in_intf("file:///music/song.mp3"));

        let enabled_cp = Chromaprint::with_default_intf();
        assert!(enabled_cp.is_supported_in_intf("file:///music/song.mp3"));
    }

    #[test]
    fn test_enqueue_and_duration_conversion() {
        let mut null_cp = Chromaprint::new(None);
        assert!(!null_cp.enqueue(InputItem::new("file:///a.mp3")));

        let mut cp = Chromaprint::with_default_intf();
        assert!(cp.enqueue(InputItem::with_duration(
            "file:///track.ogg",
            vlc_tick_from_sec(185),
        )));
        assert!(cp.enqueue(InputItem::new("file:///unknown.ogg")));

        let fp = cp.fingerprinter().expect("fingerprinter must exist");
        assert_eq!(fp.pending_len(), 2);
        assert_eq!(fp.callbacks().len(), 1);
        assert_eq!(fp.callbacks()[0], CHROMAPRINT_RESULTS_AVAILABLE_VAR);

        assert!(cp.complete_next_request("AQAA...", vec![]));
        let first = cp.fetch_results().expect("first result should exist");
        assert_eq!(first.duration, 185);
        assert_eq!(first.results.fingerprint.as_deref(), Some("AQAA..."));

        assert!(cp.complete_next_request("AQAB...", vec![]));
        let second = cp.fetch_results().expect("second result should exist");
        assert_eq!(second.duration, 0);
    }

    #[test]
    fn test_results_available_signal_and_apply() {
        let mut cp = Chromaprint::with_default_intf();
        let signaled = Arc::new(AtomicBool::new(false));
        let signaled_clone = Arc::clone(&signaled);
        cp.connect_finished(move || {
            signaled_clone.store(true, Ordering::SeqCst);
        });

        assert!(cp.enqueue(InputItem::with_duration(
            "/tmp/audio.wav",
            vlc_tick_from_sec(120),
        )));

        let mut meta0 = VlcMeta::new();
        meta0.set("title", "Wrong Match");
        let mut meta1 = VlcMeta::new();
        meta1.set("title", "Moonlight Sonata");
        meta1.set("artist", "Ludwig van Beethoven");

        assert!(cp.complete_next_request("FP_DATA_123", vec![meta0, meta1]));
        assert!(signaled.load(Ordering::SeqCst));
        assert_eq!(cp.finished_count(), 1);

        let mut req = cp.fetch_results().expect("completed request expected");
        cp.apply(&mut req, 1).expect("apply index 1 should succeed");
        assert_eq!(req.applied_result_id, Some(1));
        assert_eq!(req.item.meta().get("title"), Some("Moonlight Sonata"));
        assert_eq!(
            req.item.meta().get("artist"),
            Some("Ludwig van Beethoven")
        );
    }

    #[test]
    fn test_apply_error_cases() {
        let mut cp = Chromaprint::with_default_intf();
        assert!(cp.enqueue(InputItem::new("file:///sample.mp3")));
        assert!(cp.complete_next_request("FP", vec![VlcMeta::new()]));

        let mut req = cp.fetch_results().expect("completed request expected");
        let err = cp.apply(&mut req, 5).expect_err("out-of-bounds id must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(req.applied_result_id, None);

        let null_cp = Chromaprint::new(None);
        let no_obj = null_cp
            .apply(&mut req, 0)
            .expect_err("null fingerprinter must return NoObj");
        assert_eq!(no_obj, VlcError::NoObj);
    }
}
