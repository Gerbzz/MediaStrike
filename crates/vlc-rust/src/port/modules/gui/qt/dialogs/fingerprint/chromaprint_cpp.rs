//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/fingerprint/chromaprint.cpp`
//! (and its companion header `modules/gui/qt/dialogs/fingerprint/chromaprint.hpp`).
//!
//! Copyright (C) 2012 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// VLC module name required for Chromaprint acoustic fingerprinting.
pub const STREAM_OUT_CHROMAPRINT_MODULE: &str = "stream_out_chromaprint";

/// VLC variable name observed on the fingerprinter thread for result readiness.
pub const RESULTS_AVAILABLE_VAR: &str = "results-available";

/// Lightweight representation of `input_item_t` passed to the fingerprinter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item with the given URI and duration in VLC ticks.
    pub fn new(uri: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            duration,
            meta: VlcMeta::new(),
        }
    }

    /// Returns the item duration in VLC ticks (`input_item_GetDuration`).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Results populated by a completed `FingerprintRequest` (`fingerprint_request_t::results`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FingerprintResults {
    pub fingerprint: Option<String>,
    pub metas: Vec<VlcMeta>,
}

/// Acoustic fingerprint request (`fingerprint_request_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintRequest {
    pub item: InputItem,
    /// Track length hint in seconds (`0` if unknown).
    pub duration_sec: u32,
    pub results: FingerprintResults,
}

impl FingerprintRequest {
    /// Allocates and initializes a request for `item` (`fingerprint_request_New`).
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            duration_sec: 0,
            results: FingerprintResults::default(),
        }
    }
}

/// Trait abstracting VLC's `fingerprinter_thread_t` (`pf_enqueue`, `pf_getresults`, `pf_apply`).
pub trait FingerprinterBackend {
    /// Enqueues a fingerprint request (`pf_enqueue`).
    fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()>;

    /// Fetches the next completed fingerprint request, if available (`pf_getresults`).
    fn get_results(&mut self) -> Option<FingerprintRequest>;

    /// Applies metadata from result `result_id` back onto the request's input item (`pf_apply`).
    fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()>;
}

/// Fingerprinter helper class (`Chromaprint`).
///
/// Wraps an optional `FingerprinterBackend`, tracks `"results-available"`
/// completion notifications, and formats enqueue/apply/URI-support checks.
pub struct Chromaprint<B: FingerprinterBackend> {
    fingerprinter: Option<B>,
    has_results_callback: bool,
    finished_count: usize,
    on_finished: Option<Box<dyn FnMut()>>,
}

impl<B: FingerprinterBackend> Chromaprint<B> {
    /// Constructs a new `Chromaprint` helper (`Chromaprint::Chromaprint`).
    ///
    /// When `fingerprinter` is `Some(_)`, registers the `"results-available"`
    /// completion callback state; when `None`, enqueueing fails safely.
    pub fn new(fingerprinter: Option<B>) -> Self {
        let has_results_callback = fingerprinter.is_some();
        Self {
            fingerprinter,
            has_results_callback,
            finished_count: 0,
            on_finished: None,
        }
    }

    /// Attaches a handler invoked when `finish()` is triggered (Qt `finished()` signal).
    pub fn set_on_finished(&mut self, handler: impl FnMut() + 'static) {
        self.on_finished = Some(Box::new(handler));
    }

    /// Returns `true` if a fingerprinter backend is attached.
    pub const fn has_fingerprinter(&self) -> bool {
        self.fingerprinter.is_some()
    }

    /// Returns `true` if the `"results-available"` callback was registered at construction.
    pub const fn has_results_callback(&self) -> bool {
        self.has_results_callback
    }

    /// Returns how many times `finish()` has been signaled.
    pub const fn finished_count(&self) -> usize {
        self.finished_count
    }

    /// Variable callback invoked when `"results-available"` fires (`Chromaprint::results_available`).
    ///
    /// Triggers `finish()` and returns `0` (`VLC_SUCCESS`).
    pub fn results_available(
        &mut self,
        _var_name: &str,
        _old_val: &VlcValue,
        _new_val: &VlcValue,
    ) -> i32 {
        self.finish();
        0
    }

    /// Emits the completion notification (`Chromaprint::finish`).
    fn finish(&mut self) {
        self.finished_count = self.finished_count.saturating_add(1);
        if let Some(cb) = self.on_finished.as_mut() {
            cb();
        }
    }

    /// Retrieves completed fingerprint results (`Chromaprint::fetchResults`).
    pub fn fetch_results(&mut self) -> Option<FingerprintRequest> {
        self.fingerprinter.as_mut()?.get_results()
    }

    /// Applies the selected metadata result entry to the request (`Chromaprint::apply`).
    pub fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
        let Some(fp) = self.fingerprinter.as_mut() else {
            return Err(VlcError::NoObj);
        };
        fp.apply(request, result_id)
    }

    /// Enqueues `item` for fingerprinting (`Chromaprint::enqueue`).
    ///
    /// Converts non-zero `input_item_GetDuration` ticks to seconds via `sec_from_vlc_tick`.
    /// Returns `false` if no fingerprinter backend is present or if `pf_enqueue` fails.
    pub fn enqueue(&mut self, item: &InputItem) -> bool {
        let Some(fp) = self.fingerprinter.as_mut() else {
            return false;
        };

        let mut request = FingerprintRequest::new(item.clone());
        let t = item.duration();
        if t != VLC_TICK_INVALID {
            let secs = sec_from_vlc_tick(t);
            request.duration_sec = if secs <= 0 {
                0
            } else {
                u32::try_from(secs).unwrap_or(u32::MAX)
            };
        }

        fp.enqueue(request).is_ok()
    }

    /// Checks whether `uri` is supported for fingerprinting (`Chromaprint::isSupported`).
    ///
    /// Requires the `stream_out_chromaprint` module to exist and `uri` to be a
    /// local `file://` URL or absolute `/` path.
    pub fn is_supported(uri: &str, module_exists: impl FnOnce(&str) -> bool) -> bool {
        if !module_exists(STREAM_OUT_CHROMAPRINT_MODULE) {
            return false;
        }
        uri.starts_with("file://") || uri.starts_with('/')
    }
}

impl<B: FingerprinterBackend> Drop for Chromaprint<B> {
    fn drop(&mut self) {
        self.fingerprinter = None;
        self.has_results_callback = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockFingerprinter {
        queued: VecDeque<FingerprintRequest>,
        completed: VecDeque<FingerprintRequest>,
        fail_enqueue: bool,
        applied: Vec<(String, usize)>,
    }

    impl FingerprinterBackend for MockFingerprinter {
        fn enqueue(&mut self, request: FingerprintRequest) -> VlcResult<()> {
            if self.fail_enqueue {
                return Err(VlcError::Generic("enqueue failed".into()));
            }
            self.queued.push_back(request);
            Ok(())
        }

        fn get_results(&mut self) -> Option<FingerprintRequest> {
            self.completed.pop_front()
        }

        fn apply(&mut self, request: &mut FingerprintRequest, result_id: usize) -> VlcResult<()> {
            let meta = request
                .results
                .metas
                .get(result_id)
                .ok_or_else(|| VlcError::InvalidArg("result_id out of range".into()))?
                .clone();
            for (k, v) in meta.fields {
                request.item.meta.set(k, v);
            }
            self.applied.push((request.item.uri.clone(), result_id));
            Ok(())
        }
    }

    #[test]
    fn enqueue_sets_duration_and_handles_missing_or_failing_backend() {
        let item = InputItem::new("file:///music/track.flac", vlc_tick_from_sec(185));

        let mut empty: Chromaprint<MockFingerprinter> = Chromaprint::new(None);
        assert!(!empty.has_fingerprinter());
        assert!(!empty.has_results_callback());
        assert!(!empty.enqueue(&item));

        let mut failing = Chromaprint::new(Some(MockFingerprinter {
            fail_enqueue: true,
            ..Default::default()
        }));
        assert!(!failing.enqueue(&item));

        let mut ok_cp = Chromaprint::new(Some(MockFingerprinter::default()));
        assert!(ok_cp.has_results_callback());
        assert!(ok_cp.enqueue(&item));

        let zero_item = InputItem::new("/music/unknown.mp3", VLC_TICK_INVALID);
        assert!(ok_cp.enqueue(&zero_item));

        let backend = ok_cp.fingerprinter.as_ref().expect("backend attached");
        assert_eq!(backend.queued.len(), 2);
        assert_eq!(backend.queued[0].duration_sec, 185);
        assert_eq!(backend.queued[1].duration_sec, 0);
    }

    #[test]
    fn results_available_triggers_finish_and_fetch_apply_updates_item() {
        let mut meta = VlcMeta::new();
        meta.set("title", "Test Song");
        meta.set("artist", "VLC Band");

        let mut completed_req =
            FingerprintRequest::new(InputItem::new("file:///song.ogg", vlc_tick_from_sec(42)));
        completed_req.results.fingerprint = Some("AQADtE...".into());
        completed_req.results.metas.push(meta);

        let mut backend = MockFingerprinter::default();
        backend.completed.push_back(completed_req);

        let signal_count = Rc::new(Cell::new(0usize));
        let signal_count_clone = Rc::clone(&signal_count);

        let mut cp = Chromaprint::new(Some(backend));
        cp.set_on_finished(move || {
            signal_count_clone.set(signal_count_clone.get() + 1);
        });

        let rc = cp.results_available(
            RESULTS_AVAILABLE_VAR,
            &VlcValue::Bool(false),
            &VlcValue::Bool(true),
        );
        assert_eq!(rc, 0);
        assert_eq!(cp.finished_count(), 1);
        assert_eq!(signal_count.get(), 1);

        let mut fetched = cp.fetch_results().expect("expected completed request");
        assert_eq!(fetched.results.fingerprint.as_deref(), Some("AQADtE..."));
        cp.apply(&mut fetched, 0).expect("apply result 0");
        assert_eq!(fetched.item.meta.get("title"), Some("Test Song"));
        assert_eq!(fetched.item.meta.get("artist"), Some("VLC Band"));
        assert!(cp.fetch_results().is_none());
    }

    #[test]
    fn is_supported_checks_module_and_uri_scheme() {
        let has_module = |name: &str| name == STREAM_OUT_CHROMAPRINT_MODULE;
        let missing_module = |_: &str| false;

        assert!(Chromaprint::<MockFingerprinter>::is_supported(
            "file:///tmp/audio.mp3",
            has_module
        ));
        assert!(Chromaprint::<MockFingerprinter>::is_supported(
            "/tmp/audio.mp3",
            has_module
        ));
        assert!(!Chromaprint::<MockFingerprinter>::is_supported(
            "https://example.com/audio.mp3",
            has_module
        ));
        assert!(!Chromaprint::<MockFingerprinter>::is_supported(
            "file:///tmp/audio.mp3",
            missing_module
        ));
    }
}
