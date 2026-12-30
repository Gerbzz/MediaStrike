//! Pure-Rust port of VideoLAN VLC `modules/misc/fingerprinter.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/misc/fingerprinter.c`
//!   (alongside companion interface definitions in `include/vlc_fingerprinter.h`,
//!   `modules/misc/webservices/acoustid.h`, and `modules/stream_out/chromaprint_data.h`)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Original copyright: Copyright (C) 2012 VLC authors and VideoLAN
//!
//! This module implements the asynchronous AcoustID audio fingerprinter service:
//! - Module descriptor constants (`acoustid`, capability `"fingerprinter"`, score `10`)
//! - Thread-safe incoming, processing, and results request queues
//! - Transcode + `chromaprint` stream-output option assembly (`s16l` / `s16b`)
//! - Player state-change synchronization (`VLC_PLAYER_STATE_STOPPED`)
//! - AcoustID lookup integration and `VlcMeta` population (`Title`, `Artist`, `musicbrainz-id`)
//! - Application of selected result metadata back onto an `InputItem`

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Module shortname (`set_shortname(N_("acoustid"))`).
pub const MODULE_SHORTNAME: &str = "acoustid";
/// Module description (`set_description(N_("Track fingerprinter (based on Acoustid)"))`).
pub const MODULE_DESCRIPTION: &str = "Track fingerprinter (based on Acoustid)";
/// Module capability (`set_capability("fingerprinter", 10)`).
pub const MODULE_CAPABILITY: &str = "fingerprinter";
/// Module priority score (`10`).
pub const MODULE_SCORE: i32 = 10;

/// Worker thread name (`vlc_thread_set_name("vlc-fingerprint")`).
pub const THREAD_NAME: &str = "vlc-fingerprint";

/// Default AcoustID anonymous server host (`ACOUSTID_ANON_SERVER`).
pub const ACOUSTID_ANON_SERVER: &str = "fingerprint.videolan.org";
/// Default AcoustID anonymous server endpoint path (`ACOUSTID_ANON_SERVER_PATH`).
pub const ACOUSTID_ANON_SERVER_PATH: &str = "/acoustid.php";
/// MusicBrainz recording UUID length (`MB_ID_SIZE`).
pub const MB_ID_SIZE: usize = 36;

/// VLC object variable names created/managed by the fingerprinter module.
pub const VAR_VOUT: &str = "vout";
pub const VAR_AOUT: &str = "aout";
pub const VAR_DUMMY: &str = "dummy";
pub const VAR_RESULTS_AVAILABLE: &str = "results-available";
pub const VAR_FINGERPRINT_DATA: &str = "fingerprint-data";

/// Metadata keys written by `fill_metas_with_results`.
pub const META_KEY_TITLE: &str = "Title";
pub const META_KEY_ARTIST: &str = "Artist";
pub const META_EXTRA_MUSICBRAINZ_ID: &str = "musicbrainz-id";

/// Native 16-bit signed PCM sample codec name for Chromaprint transcode (`s16l` or `s16b`).
pub const fn native_s16_acodec_name() -> &'static str {
    if cfg!(target_endian = "little") {
        "s16l"
    } else {
        "s16b"
    }
}

/// Builds the stream-output transcode option for Chromaprint extraction.
///
/// Mirrors:
/// `sout=#transcode{acodec=%s,channels=2}:chromaprint`
/// where `%s` is `"s16l"` when `little_endian` is `true` and `"s16b"` otherwise.
pub fn build_sout_option(little_endian: bool) -> String {
    let acodec = if little_endian { "s16l" } else { "s16b" };
    format!("sout=#transcode{{acodec={acodec},channels=2}}:chromaprint")
}

/// Builds the `stop-time=<seconds>` input option when a non-zero duration hint is present.
pub fn build_stop_time_option(duration_sec: u32) -> Option<String> {
    if duration_sec > 0 {
        Some(format!("stop-time={duration_sec}"))
    } else {
        None
    }
}

/// Player lifecycle state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Chromaprint stream-out exchange data (`chromaprint_fingerprint_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ChromaprintFingerprint {
    pub fingerprint: Option<String>,
    pub duration: u32,
}

/// MusicBrainz recording entry returned by AcoustID (`acoustid_mb_result_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AcoustidMbResult {
    pub artist: Option<String>,
    pub title: Option<String>,
    pub musicbrainz_id: String,
}

/// Single AcoustID match result (`acoustid_result_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcoustidResult {
    pub score: f64,
    pub id: Option<String>,
    pub recordings: Vec<AcoustidMbResult>,
}

/// AcoustID fingerprint query and lookup results (`acoustid_fingerprint_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AcoustidFingerprint {
    pub fingerprint: Option<String>,
    pub duration: u32,
    pub results: Vec<AcoustidResult>,
}

/// AcoustID lookup configuration (`acoustid_config_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AcoustidConfig {
    pub server: Option<String>,
    pub apikey: Option<String>,
}

/// Input option entry attached to an `InputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputOption {
    pub option: String,
    pub trusted: bool,
}

/// Thread-safe representation of VLC `input_item_t`.
#[derive(Debug, Clone, Default)]
pub struct InputItem {
    inner: Arc<Mutex<InputItemInner>>,
}

#[derive(Debug, Default)]
struct InputItemInner {
    name: Option<String>,
    uri: Option<String>,
    options: Vec<InputOption>,
    meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` (`input_item_New`).
    pub fn new(uri: Option<&str>, name: Option<&str>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(InputItemInner {
                name: name.map(str::to_owned),
                uri: uri.map(str::to_owned),
                options: Vec::new(),
                meta: VlcMeta::new(),
            })),
        }
    }

    /// Returns a cloned URI if set (`input_item_GetURI`).
    pub fn uri(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.uri.clone())
    }

    /// Sets the item URI (`input_item_SetURI`).
    pub fn set_uri(&self, uri: &str) {
        if let Ok(mut g) = self.inner.lock() {
            g.uri = Some(uri.to_owned());
        }
    }

    /// Returns the item name if set.
    pub fn name(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.name.clone())
    }

    /// Appends an input option (`input_item_AddOption`).
    pub fn add_option(&self, option: &str, trusted: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.options.push(InputOption {
                option: option.to_owned(),
                trusted,
            });
        }
    }

    /// Returns a snapshot of attached options.
    pub fn options(&self) -> Vec<InputOption> {
        self.inner
            .lock()
            .map(|g| g.options.clone())
            .unwrap_or_default()
    }

    /// Merges metadata from `src` into this item's metadata (`vlc_meta_Merge`).
    pub fn merge_meta(&self, src: &VlcMeta) {
        if let Ok(mut g) = self.inner.lock() {
            for (k, v) in &src.fields {
                g.meta.set(k.clone(), v.clone());
            }
        }
    }

    /// Returns a cloned snapshot of the item's metadata.
    pub fn meta_snapshot(&self) -> VlcMeta {
        self.inner
            .lock()
            .map(|g| g.meta.clone())
            .unwrap_or_default()
    }
}

/// Output payload attached to a `FingerprintRequest` (`results` sub-struct).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FingerprintRequestResults {
    pub fingerprint: Option<String>,
    pub metas: Vec<VlcMeta>,
}

/// Fingerprinting work item (`fingerprint_request_t`).
#[derive(Debug, Clone)]
pub struct FingerprintRequest {
    pub item: InputItem,
    /// Track length hint in seconds (`0` if unknown).
    pub duration: u32,
    pub results: FingerprintRequestResults,
}

impl FingerprintRequest {
    /// Creates a new request for `item` (`fingerprint_request_New`).
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            duration: 0,
            results: FingerprintRequestResults::default(),
        }
    }

    /// Creates a new request with an explicit duration hint in seconds.
    pub fn with_duration(item: InputItem, duration: u32) -> Self {
        Self {
            item,
            duration,
            results: FingerprintRequestResults::default(),
        }
    }
}

/// Abstraction over Chromaprint media decoding and AcoustID webservice lookup.
///
/// This isolates `fingerprinter.c`'s orchestration and state machine from external
/// I/O and C plugin bindings so it can run with either a production adapter or
/// deterministic test doubles.
pub trait FingerprintBackend: Send {
    /// Runs the transcode->chromaprint pipeline on `uri`.
    ///
    /// Implementations receive the exact `sout_option` and optional `stop_time_option`
    /// generated by `DoFingerprint`, plus the shared `abort` flag.
    fn extract_chromaprint(
        &mut self,
        item: &InputItem,
        duration_hint: u32,
        abort: &AtomicBool,
    ) -> VlcResult<ChromaprintFingerprint>;

    /// Queries the AcoustID service and populates `fp.results`.
    fn lookup_acoustid(
        &mut self,
        config: &AcoustidConfig,
        fp: &mut AcoustidFingerprint,
    ) -> VlcResult<()>;
}

/// Callback invoked when the `"results-available"` variable is triggered.
pub type ResultsAvailableCallback = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Default)]
struct PlayerAndQueues {
    player_state: PlayerState,
    incoming_queue: VecDeque<FingerprintRequest>,
    processing_queue: VecDeque<FingerprintRequest>,
    processing_working: bool,
    last_prepared_item: Option<InputItem>,
}

struct FingerprinterShared {
    abort: AtomicBool,
    state: Mutex<PlayerAndQueues>,
    incoming_cond: Condvar,
    processing_cond: Condvar,
    results_queue: Mutex<VecDeque<FingerprintRequest>>,
    chroma_fingerprint: Mutex<ChromaprintFingerprint>,
    vars: Mutex<HashMap<String, VlcValue>>,
    results_cb: Mutex<Option<ResultsAvailableCallback>>,
}

impl FingerprinterShared {
    fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert(VAR_VOUT.to_owned(), VlcValue::String(VAR_DUMMY.to_owned()));
        vars.insert(VAR_AOUT.to_owned(), VlcValue::String(VAR_DUMMY.to_owned()));
        vars.insert(VAR_RESULTS_AVAILABLE.to_owned(), VlcValue::Bool(false));

        Self {
            abort: AtomicBool::new(false),
            state: Mutex::new(PlayerAndQueues::default()),
            incoming_cond: Condvar::new(),
            processing_cond: Condvar::new(),
            results_queue: Mutex::new(VecDeque::new()),
            chroma_fingerprint: Mutex::new(ChromaprintFingerprint::default()),
            vars: Mutex::new(vars),
            results_cb: Mutex::new(None),
        }
    }
}

/// Pure-Rust representation of `fingerprinter_thread_t` and `fingerprinter_sys_t`.
pub struct Fingerprinter {
    shared: Arc<FingerprinterShared>,
    thread: Option<JoinHandle<()>>,
}

impl Fingerprinter {
    /// Opens the fingerprinter module and spawns the `"vlc-fingerprint"` background worker (`Open`).
    pub fn open<B: FingerprintBackend + 'static>(backend: B) -> VlcResult<Self> {
        let shared = Arc::new(FingerprinterShared::new());
        let worker_shared = Arc::clone(&shared);
        let mut worker_backend = backend;

        let handle = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                run_loop(&worker_shared, &mut worker_backend);
            })
            .map_err(|e| VlcError::Generic(format!("cannot spawn fingerprinter thread: {e}")))?;

        Ok(Self {
            shared,
            thread: Some(handle),
        })
    }

    /// Creates a non-threaded `Fingerprinter` instance for deterministic synchronous driving
    /// via [`Fingerprinter::step_once`].
    pub fn new_headless() -> Self {
        Self {
            shared: Arc::new(FingerprinterShared::new()),
            thread: None,
        }
    }

    /// Registers a callback invoked when `"results-available"` is triggered (`var_TriggerCallback`).
    pub fn set_results_available_callback(&self, cb: Option<ResultsAvailableCallback>) {
        if let Ok(mut guard) = self.shared.results_cb.lock() {
            *guard = cb;
        }
    }

    /// Reads a VLC module variable (`vout`, `aout`, `results-available`).
    pub fn get_var(&self, name: &str) -> Option<VlcValue> {
        self.shared
            .vars
            .lock()
            .ok()
            .and_then(|vars| vars.get(name).cloned())
    }

    /// Enqueues a fingerprint request (`EnqueueRequest` / `pf_enqueue`).
    pub fn enqueue(&self, req: FingerprintRequest) -> VlcResult<()> {
        let mut guard = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("fingerprinter lock poisoned".to_owned()))?;
        guard.incoming_queue.push_back(req);
        self.shared.incoming_cond.notify_one();
        Ok(())
    }

    /// Dequeues the oldest completed fingerprint request (`GetResult` / `pf_getresults`).
    pub fn get_result(&self) -> Option<FingerprintRequest> {
        self.shared
            .results_queue
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front())
    }

    /// Applies the selected metadata result to the request's `InputItem` (`ApplyResult` / `pf_apply`).
    pub fn apply_result(req: &FingerprintRequest, result_id: usize) {
        let Some(meta) = req.results.metas.get(result_id) else {
            return;
        };
        req.item.merge_meta(meta);
    }

    /// Notifies the fingerprinter of a player state transition (`player_on_state_changed`).
    pub fn on_player_state_changed(&self, new_state: PlayerState) {
        if let Ok(mut guard) = self.shared.state.lock() {
            guard.player_state = new_state;
            if new_state == PlayerState::Stopped {
                guard.processing_working = false;
                self.shared.processing_cond.notify_all();
            }
        }
    }

    /// Returns the last `InputItem` prepared by `DoFingerprint` (useful for inspecting generated options).
    pub fn last_prepared_item(&self) -> Option<InputItem> {
        self.shared
            .state
            .lock()
            .ok()
            .and_then(|g| g.last_prepared_item.clone())
    }

    /// Processes all currently queued incoming requests synchronously in a single pass.
    ///
    /// Returns `true` if at least one result was moved into the results queue.
    pub fn step_once<B: FingerprintBackend>(&self, backend: &mut B) -> VlcResult<bool> {
        {
            let mut guard = self
                .shared
                .state
                .lock()
                .map_err(|_| VlcError::Generic("fingerprinter lock poisoned".to_owned()))?;
            if guard.incoming_queue.is_empty() {
                return Ok(false);
            }
            queue_incoming_requests(&mut guard);
        }

        Ok(process_queued_requests(&self.shared, backend))
    }

    /// Signals abort, joins the worker thread if running, and clears all queues (`Close` + `CleanSys`).
    pub fn close(&mut self) {
        if let Ok(mut guard) = self.shared.state.lock() {
            self.shared.abort.store(true, Ordering::Release);
            guard.processing_working = false;
            self.shared.processing_cond.notify_all();
            self.shared.incoming_cond.notify_all();
        } else {
            self.shared.abort.store(true, Ordering::Release);
            self.shared.processing_cond.notify_all();
            self.shared.incoming_cond.notify_all();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        clean_sys(&self.shared);
    }
}

impl Drop for Fingerprinter {
    fn drop(&mut self) {
        self.close();
    }
}

/// Drains `incoming.queue` into `processing.queue` (`QueueIncomingRequests`).
///
/// Preserves upstream VLC's reverse-index transfer order:
/// `for (size_t i = count; i > 0; i--) append(processing, incoming[i - 1])`.
pub fn queue_incoming_requests_vec(
    incoming: &mut VecDeque<FingerprintRequest>,
    processing: &mut VecDeque<FingerprintRequest>,
) {
    while let Some(req) = incoming.pop_back() {
        processing.push_back(req);
    }
}

fn queue_incoming_requests(state: &mut PlayerAndQueues) {
    queue_incoming_requests_vec(&mut state.incoming_queue, &mut state.processing_queue);
}

/// Populates `req.results.metas` from AcoustID recordings (`fill_metas_with_results`).
pub fn fill_metas_with_results(req: &mut FingerprintRequest, fp: &AcoustidFingerprint) {
    for result in &fp.results {
        for record in &result.recordings {
            let mut meta = VlcMeta::new();
            if let Some(title) = &record.title {
                meta.set(META_KEY_TITLE, title.clone());
            }
            if let Some(artist) = &record.artist {
                meta.set(META_KEY_ARTIST, artist.clone());
            }
            meta.set(META_EXTRA_MUSICBRAINZ_ID, record.musicbrainz_id.clone());
            req.results.metas.push(meta);
        }
    }
}

/// Prepares the transient `InputItem` with `sout`, optional `stop-time`, and `uri` (`DoFingerprint`).
pub fn prepare_fingerprint_input_item(uri: &str, duration_hint: u32) -> InputItem {
    let item = InputItem::new(None, None);
    let sout_option = build_sout_option(cfg!(target_endian = "little"));
    item.add_option(&sout_option, true);
    if let Some(stop_time) = build_stop_time_option(duration_hint) {
        item.add_option(&stop_time, true);
    }
    item.set_uri(uri);
    item
}

fn do_fingerprint<B: FingerprintBackend>(
    shared: &FingerprinterShared,
    backend: &mut B,
    fp: &mut AcoustidFingerprint,
    uri: &str,
) {
    let item = prepare_fingerprint_input_item(uri, fp.duration);

    if let Ok(mut chroma) = shared.chroma_fingerprint.lock() {
        chroma.fingerprint = None;
        chroma.duration = fp.duration;
    }

    {
        let mut guard = match shared.state.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.processing_working = true;
        guard.player_state = PlayerState::Started;
        guard.last_prepared_item = Some(item.clone());
    }

    let extract_res = backend.extract_chromaprint(&item, fp.duration, &shared.abort);

    match extract_res {
        Ok(extracted) => {
            if let Ok(mut chroma) = shared.chroma_fingerprint.lock() {
                *chroma = extracted;
            }
            if let Ok(mut guard) = shared.state.lock() {
                guard.player_state = PlayerState::Stopped;
                guard.processing_working = false;
                shared.processing_cond.notify_all();
            }
        }
        Err(_) => {
            if let Ok(mut guard) = shared.state.lock() {
                guard.player_state = PlayerState::Stopped;
                guard.processing_working = false;
                shared.processing_cond.notify_all();
            }
            return;
        }
    }

    let mut guard = match shared.state.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    while !shared.abort.load(Ordering::Acquire) && guard.processing_working {
        guard = match shared.processing_cond.wait(guard) {
            Ok(g) => g,
            Err(_) => return,
        };
    }

    if !shared.abort.load(Ordering::Acquire) {
        if let Ok(mut chroma) = shared.chroma_fingerprint.lock() {
            fp.fingerprint = chroma.fingerprint.take();
            if fp.duration == 0 {
                fp.duration = chroma.duration;
            }
        }
    }
}

fn process_queued_requests<B: FingerprintBackend>(
    shared: &FingerprinterShared,
    backend: &mut B,
) -> bool {
    let mut results_available = false;

    loop {
        let mut data = {
            let guard = match shared.state.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            match guard.processing_queue.front() {
                Some(req) => req.clone(),
                None => break,
            }
        };

        if let Some(uri) = data.item.uri() {
            let mut acoustid_print = AcoustidFingerprint::default();
            if data.duration != 0 {
                acoustid_print.duration = data.duration;
            }

            do_fingerprint(shared, backend, &mut acoustid_print, &uri);

            let cfg = AcoustidConfig::default();
            let _ = backend.lookup_acoustid(&cfg, &mut acoustid_print);
            fill_metas_with_results(&mut data, &acoustid_print);
        }

        if let Ok(mut results) = shared.results_queue.lock() {
            results.push_back(data);
            results_available = true;
        }

        // Remove from processing queue immediately after moving to results queue so a request
        // never exists in both queues concurrently.
        if let Ok(mut guard) = shared.state.lock() {
            guard.processing_queue.pop_front();
        }

        if shared.abort.load(Ordering::Acquire) {
            return results_available;
        }
    }

    if results_available {
        if let Ok(mut vars) = shared.vars.lock() {
            vars.insert(VAR_RESULTS_AVAILABLE.to_owned(), VlcValue::Bool(true));
        }
        if let Ok(cb_guard) = shared.results_cb.lock() {
            if let Some(cb) = cb_guard.as_ref() {
                cb();
            }
        }
    }

    results_available
}

fn run_loop<B: FingerprintBackend>(shared: &FingerprinterShared, backend: &mut B) {
    loop {
        {
            let mut guard = match shared.state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };

            while guard.incoming_queue.is_empty() {
                if shared.abort.load(Ordering::Acquire) {
                    return;
                }
                guard = match shared.incoming_cond.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }

            queue_incoming_requests(&mut guard);
        }

        let _ = process_queued_requests(shared, backend);
        if shared.abort.load(Ordering::Acquire) {
            return;
        }
    }
}

fn clean_sys(shared: &FingerprinterShared) {
    if let Ok(mut guard) = shared.state.lock() {
        guard.incoming_queue.clear();
        guard.processing_queue.clear();
        guard.processing_working = false;
        guard.player_state = PlayerState::Stopped;
        guard.last_prepared_item = None;
    }
    if let Ok(mut results) = shared.results_queue.lock() {
        results.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockBackend {
        extracted_fp: &'static str,
        extracted_duration: u32,
        recordings: Vec<AcoustidMbResult>,
        seen_uris: Vec<Option<String>>,
        seen_options: Vec<Vec<InputOption>>,
    }

    impl FingerprintBackend for MockBackend {
        fn extract_chromaprint(
            &mut self,
            item: &InputItem,
            duration_hint: u32,
            _abort: &AtomicBool,
        ) -> VlcResult<ChromaprintFingerprint> {
            self.seen_uris.push(item.uri());
            self.seen_options.push(item.options());
            Ok(ChromaprintFingerprint {
                fingerprint: Some(self.extracted_fp.to_owned()),
                duration: if duration_hint > 0 {
                    duration_hint
                } else {
                    self.extracted_duration
                },
            })
        }

        fn lookup_acoustid(
            &mut self,
            _config: &AcoustidConfig,
            fp: &mut AcoustidFingerprint,
        ) -> VlcResult<()> {
            if fp.fingerprint.is_some() {
                fp.results.push(AcoustidResult {
                    score: 0.98,
                    id: Some("acoustid-1".to_owned()),
                    recordings: self.recordings.clone(),
                });
            }
            Ok(())
        }
    }

    #[test]
    fn sout_and_stop_time_option_formatting() {
        assert_eq!(
            build_sout_option(true),
            "sout=#transcode{acodec=s16l,channels=2}:chromaprint"
        );
        assert_eq!(
            build_sout_option(false),
            "sout=#transcode{acodec=s16b,channels=2}:chromaprint"
        );
        assert_eq!(build_stop_time_option(0), None);
        assert_eq!(build_stop_time_option(42), Some("stop-time=42".to_owned()));
        assert_eq!(MODULE_CAPABILITY, "fingerprinter");
        assert_eq!(MODULE_SCORE, 10);
    }

    #[test]
    fn queue_incoming_drains_reverse_order_matching_vlc() {
        let mut incoming = VecDeque::new();
        incoming.push_back(FingerprintRequest::new(InputItem::new(
            Some("file:///first.flac"),
            None,
        )));
        incoming.push_back(FingerprintRequest::new(InputItem::new(
            Some("file:///second.flac"),
            None,
        )));
        incoming.push_back(FingerprintRequest::new(InputItem::new(
            Some("file:///third.flac"),
            None,
        )));

        let mut processing = VecDeque::new();
        queue_incoming_requests_vec(&mut incoming, &mut processing);

        assert!(incoming.is_empty());
        let uris: Vec<Option<String>> = processing.iter().map(|r| r.item.uri()).collect();
        assert_eq!(
            uris,
            vec![
                Some("file:///third.flac".to_owned()),
                Some("file:///second.flac".to_owned()),
                Some("file:///first.flac".to_owned()),
            ]
        );
    }

    #[test]
    fn headless_pipeline_extracts_looks_up_and_applies_metadata() {
        let fp = Fingerprinter::new_headless();
        assert_eq!(fp.get_var(VAR_VOUT), Some(VlcValue::String("dummy".to_owned())));
        assert_eq!(fp.get_var(VAR_AOUT), Some(VlcValue::String("dummy".to_owned())));
        assert_eq!(
            fp.get_var(VAR_RESULTS_AVAILABLE),
            Some(VlcValue::Bool(false))
        );

        let callback_hits = Arc::new(AtomicUsize::new(0));
        let cb_hits_clone = Arc::clone(&callback_hits);
        fp.set_results_available_callback(Some(Arc::new(move || {
            cb_hits_clone.fetch_add(1, Ordering::SeqCst);
        })));

        let item = InputItem::new(Some("file:///track.mp3"), Some("Track"));
        let req = FingerprintRequest::with_duration(item.clone(), 120);
        fp.enqueue(req).unwrap();

        let mut backend = MockBackend {
            extracted_fp: "AQAA-FAKE-FP",
            extracted_duration: 215,
            recordings: vec![
                AcoustidMbResult {
                    artist: Some("Artist A".to_owned()),
                    title: Some("Title A".to_owned()),
                    musicbrainz_id: "11111111-2222-3333-4444-555555555555".to_owned(),
                },
                AcoustidMbResult {
                    artist: Some("Artist B".to_owned()),
                    title: Some("Title B".to_owned()),
                    musicbrainz_id: "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".to_owned(),
                },
            ],
            seen_uris: Vec::new(),
            seen_options: Vec::new(),
        };

        assert!(fp.step_once(&mut backend).unwrap());
        assert_eq!(callback_hits.load(Ordering::SeqCst), 1);
        assert_eq!(
            fp.get_var(VAR_RESULTS_AVAILABLE),
            Some(VlcValue::Bool(true))
        );

        assert_eq!(
            backend.seen_uris,
            vec![Some("file:///track.mp3".to_owned())]
        );
        let opts = &backend.seen_options[0];
        assert_eq!(opts.len(), 2);
        assert!(opts[0].trusted);
        assert!(opts[0].option.ends_with(":chromaprint"));
        assert_eq!(
            opts[1],
            InputOption {
                option: "stop-time=120".to_owned(),
                trusted: true,
            }
        );

        let completed = fp.get_result().expect("expected completed request");
        assert!(fp.get_result().is_none());
        assert_eq!(completed.results.metas.len(), 2);

        // Out-of-bounds ApplyResult is a safe no-op.
        Fingerprinter::apply_result(&completed, 99);
        assert!(item.meta_snapshot().fields.is_empty());

        Fingerprinter::apply_result(&completed, 1);
        let applied = item.meta_snapshot();
        assert_eq!(applied.get(META_KEY_TITLE), Some("Title B"));
        assert_eq!(applied.get(META_KEY_ARTIST), Some("Artist B"));
        assert_eq!(
            applied.get(META_EXTRA_MUSICBRAINZ_ID),
            Some("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
        );
    }

    #[test]
    fn worker_thread_opens_and_closes_cleanly() {
        let backend = MockBackend {
            extracted_fp: "AQAA-THREAD",
            extracted_duration: 180,
            recordings: vec![AcoustidMbResult {
                artist: Some("Test Artist".to_owned()),
                title: Some("Test Song".to_owned()),
                musicbrainz_id: "00000000-0000-0000-0000-000000000000".to_owned(),
            }],
            seen_uris: Vec::new(),
            seen_options: Vec::new(),
        };

        let mut fp = Fingerprinter::open(backend).expect("open fingerprinter");
        let item = InputItem::new(Some("file:///queued.ogg"), None);
        fp.enqueue(FingerprintRequest::new(item)).unwrap();
        fp.close();
    }
}
