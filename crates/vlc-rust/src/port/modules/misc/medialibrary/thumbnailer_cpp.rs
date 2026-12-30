//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/Thumbnailer.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/misc/medialibrary/Thumbnailer.cpp` (and `Thumbnailer` /
//!   `LazyPreparser` declarations in `modules/misc/medialibrary/medialibrary.h`
//!   and `LazyPreparser.h`).
//! - Copyright © 2018 VLC authors, VideoLAN and VideoLabs.
//! - License: LGPL-2.1-or-later.
//!
//! Provides the medialibrary thumbnailer implementation backed by a lazily
//! instantiated `vlc_preparser` service (`VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES`),
//! synchronous `generate()` waiting on completion via mutex + condition variable,
//! and cooperative cancellation in `stop()`.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Preparser flag for file-output thumbnail generation (`VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;

/// Default thumbnailer request timeout (`VLC_TICK_FROM_SEC(3)`).
pub const THUMBNAILER_DEFAULT_TIMEOUT: VlcTick = vlc_tick_from_sec(3);

/// Default POSIX file creation mode passed to `vlc_thumbnailer_output` (`0600`).
pub const THUMBNAILER_CREAT_MODE: u32 = 0o600;

/// Seek mode for thumbnail generation (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThumbnailerSeek {
    /// Do not seek (`VLC_THUMBNAILER_SEEK_NONE`).
    None,
    /// Seek by media timestamp (`VLC_THUMBNAILER_SEEK_TIME`).
    Time(VlcTick),
    /// Seek by normalized position in `[0.0, 1.0]` (`VLC_THUMBNAILER_SEEK_POS`).
    Pos(f64),
}

impl Default for ThumbnailerSeek {
    fn default() -> Self {
        Self::None
    }
}

/// Seek precision mode (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailerSeekSpeed {
    /// Precise, potentially slower seek (`VLC_THUMBNAILER_SEEK_PRECISE`).
    #[default]
    Precise,
    /// Fast, potentially imprecise seek (`VLC_THUMBNAILER_SEEK_FAST`).
    Fast,
}

/// Output image encoding format (`enum vlc_thumbnailer_format`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum ThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

/// Arguments controlling how a thumbnail frame is located and decoded (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThumbnailerArg {
    pub seek: ThumbnailerSeek,
    pub speed: ThumbnailerSeekSpeed,
    pub hw_dec: bool,
}

impl Default for ThumbnailerArg {
    fn default() -> Self {
        Self {
            seek: ThumbnailerSeek::None,
            speed: ThumbnailerSeekSpeed::Precise,
            hw_dec: false,
        }
    }
}

/// Output target parameters for file-based thumbnailing (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailerOutput {
    pub format: ThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: String,
    pub creat_mode: u32,
}

/// Preparser configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreparserConfig {
    pub types: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl PreparserConfig {
    /// Returns the exact configuration used by `Thumbnailer::Thumbnailer`.
    pub const fn thumbnailer_default(external_process: bool) -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            max_parser_threads: 0,
            max_thumbnailer_threads: 1,
            timeout: THUMBNAILER_DEFAULT_TIMEOUT,
            external_process,
        }
    }
}

/// Lightweight stand-in for `medialibrary::IMedia` passed to `Thumbnailer::generate`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaRef {
    pub id: i64,
    pub title: String,
}

/// Thumbnail generation request submitted to a [`PreparserBackend`].
#[derive(Debug, Clone, PartialEq)]
pub struct ThumbnailerRequest {
    pub req_id: u64,
    pub mrl: String,
    pub arg: ThumbnailerArg,
    pub output: ThumbnailerOutput,
}

/// Callback invoked when a thumbnail-to-files request finishes or is cancelled.
pub type ThumbnailToFilesCallback = Box<dyn FnOnce(u64, i32, &[bool]) + Send>;

/// Trait abstracting `vlc_preparser_t` operations required by `Thumbnailer`.
pub trait PreparserBackend: Send + Sync {
    /// Submits a thumbnail-to-files request (`vlc_preparser_req_NewThumbnailToFiles` + `vlc_preparser_Submit`).
    fn submit_thumbnail_to_files(
        &self,
        request: ThumbnailerRequest,
        on_ended: ThumbnailToFilesCallback,
    ) -> VlcResult<()>;

    /// Cancels a specific request (`req_id = Some(id)`) or all requests (`req_id = None`),
    /// corresponding to `vlc_preparser_Cancel`.
    ///
    /// Note: implementations may invoke `on_ended` synchronously on the calling thread,
    /// matching upstream `vlc_preparser_Cancel` semantics.
    fn cancel(&self, req_id: Option<u64>);
}

/// Factory function creating a [`PreparserBackend`] from a [`PreparserConfig`].
pub type PreparserFactory =
    Box<dyn Fn(&PreparserConfig) -> Option<Arc<dyn PreparserBackend>> + Send + Sync>;

/// Lazy wrapper mirroring `LazyPreparser` (`modules/misc/medialibrary/LazyPreparser.h`).
pub struct LazyPreparser {
    cfg: PreparserConfig,
    factory: PreparserFactory,
    inner: Mutex<Option<Arc<dyn PreparserBackend>>>,
}

impl LazyPreparser {
    /// Creates a new `LazyPreparser` with the supplied configuration and backend factory.
    pub fn new(cfg: PreparserConfig, factory: PreparserFactory) -> Self {
        Self {
            cfg,
            factory,
            inner: Mutex::new(None),
        }
    }

    /// Returns the configuration passed to `vlc_preparser_New`.
    pub const fn config(&self) -> &PreparserConfig {
        &self.cfg
    }

    /// Returns the preparser instance, instantiating it on first use (`LazyPreparser::instance()`).
    pub fn instance(&self) -> Option<Arc<dyn PreparserBackend>> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = guard.as_ref() {
            return Some(Arc::clone(existing));
        }
        let created = (self.factory)(&self.cfg)?;
        *guard = Some(Arc::clone(&created));
        Some(created)
    }

    /// Returns the already-instantiated preparser without creating one (`LazyPreparser::get()`).
    pub fn get(&self) -> Option<Arc<dyn PreparserBackend>> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map(Arc::clone)
    }
}

/// Per-request state mirroring `Thumbnailer::ThumbnailerCtx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ThumbnailerCtx {
    req_id: u64,
    done: bool,
    error: bool,
}

#[derive(Debug, Default)]
struct ThumbnailerState {
    next_req_id: u64,
    current_context: Option<u64>,
    contexts: HashMap<u64, ThumbnailerCtx>,
}

struct ThumbnailerShared {
    mutex: Mutex<ThumbnailerState>,
    cond: Condvar,
}

impl ThumbnailerShared {
    fn new() -> Self {
        Self {
            mutex: Mutex::new(ThumbnailerState::default()),
            cond: Condvar::new(),
        }
    }

    fn on_thumbnail_to_files_complete(&self, req_id: u64, _status: i32, result_array: &[bool]) {
        let mut state = self.mutex.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ctx) = state.contexts.get_mut(&req_id) {
            ctx.done = true;
            ctx.error = if result_array.len() != 1 {
                true
            } else {
                !result_array[0]
            };
        }
        if state.current_context == Some(req_id) {
            state.current_context = None;
        }
        self.cond.notify_all();
    }
}

/// Medialibrary thumbnailer implementation using a `LazyPreparser` backend.
///
/// Mirrors `class Thumbnailer : public medialibrary::IThumbnailer` from
/// `modules/misc/medialibrary/Thumbnailer.cpp` and `medialibrary.h`.
pub struct Thumbnailer {
    shared: Arc<ThumbnailerShared>,
    thumbnailer: LazyPreparser,
}

impl Thumbnailer {
    /// Creates a new `Thumbnailer` with `external_process = false` (matching the
    /// default non-`HAVE_VLC_EXTERNAL_PREPARSER` build).
    pub fn new(factory: PreparserFactory) -> Self {
        Self::with_external_process(false, factory)
    }

    /// Creates a new `Thumbnailer` with explicit `external_process` configuration.
    pub fn with_external_process(external_process: bool, factory: PreparserFactory) -> Self {
        Self {
            shared: Arc::new(ThumbnailerShared::new()),
            thumbnailer: LazyPreparser::new(
                PreparserConfig::thumbnailer_default(external_process),
                factory,
            ),
        }
    }

    /// Returns the underlying `PreparserConfig`.
    pub const fn config(&self) -> &PreparserConfig {
        self.thumbnailer.config()
    }

    /// Returns whether the underlying `LazyPreparser` has been instantiated yet.
    pub fn is_preparser_initialized(&self) -> bool {
        self.thumbnailer.get().is_some()
    }

    /// Completion callback matching `Thumbnailer::onThumbnailToFilesComplete`.
    pub fn on_thumbnail_to_files_complete(
        &self,
        req_id: u64,
        status: i32,
        result_array: &[bool],
    ) {
        self.shared
            .on_thumbnail_to_files_complete(req_id, status, result_array);
    }

    /// Generates a JPEG thumbnail for `mrl` at normalized `position` and writes it to `dest`.
    ///
    /// Mirrors `Thumbnailer::generate(...)` in `modules/misc/medialibrary/Thumbnailer.cpp`.
    pub fn generate(
        &self,
        media: &MediaRef,
        mrl: &str,
        desired_width: u32,
        desired_height: u32,
        position: f32,
        dest: &str,
    ) -> bool {
        self.generate_result(media, mrl, desired_width, desired_height, position, dest)
            .is_ok()
    }

    /// Idiomatic `VlcResult` variant of [`Thumbnailer::generate`].
    pub fn generate_result(
        &self,
        _media: &MediaRef,
        mrl: &str,
        desired_width: u32,
        desired_height: u32,
        position: f32,
        dest: &str,
    ) -> VlcResult<()> {
        if desired_width >= i32::MAX as u32 {
            return Err(VlcError::InvalidArg(format!(
                "desiredWidth ({desired_width}) must be < i32::MAX"
            )));
        }
        if desired_height >= i32::MAX as u32 {
            return Err(VlcError::InvalidArg(format!(
                "desiredHeight ({desired_height}) must be < i32::MAX"
            )));
        }
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg("mrl must not be empty".to_string()));
        }

        let Some(preparser) = self.thumbnailer.instance() else {
            return Err(VlcError::NoObj);
        };

        let req_id = {
            let mut state = self.shared.mutex.lock().unwrap_or_else(|e| e.into_inner());
            state.next_req_id = state.next_req_id.wrapping_add(1);
            let req_id = state.next_req_id;
            state.contexts.insert(
                req_id,
                ThumbnailerCtx {
                    req_id,
                    done: false,
                    error: true,
                },
            );
            state.current_context = Some(req_id);
            req_id
        };

        let request = ThumbnailerRequest {
            req_id,
            mrl: mrl.to_string(),
            arg: ThumbnailerArg {
                seek: ThumbnailerSeek::Pos(position as f64),
                speed: ThumbnailerSeekSpeed::Fast,
                hw_dec: false,
            },
            output: ThumbnailerOutput {
                format: ThumbnailerFormat::Jpeg,
                width: desired_width as i32,
                height: desired_height as i32,
                crop: true,
                file_path: dest.to_string(),
                creat_mode: THUMBNAILER_CREAT_MODE,
            },
        };

        let shared_cb = Arc::clone(&self.shared);
        let on_ended: ThumbnailToFilesCallback = Box::new(move |id, status, results| {
            shared_cb.on_thumbnail_to_files_complete(id, status, results);
        });

        // Submit outside `self.shared.mutex` so backends that invoke `on_ended`
        // synchronously cannot deadlock on `self.shared.mutex`.
        if let Err(err) = preparser.submit_thumbnail_to_files(request, on_ended) {
            let mut state = self.shared.mutex.lock().unwrap_or_else(|e| e.into_inner());
            state.contexts.remove(&req_id);
            if state.current_context == Some(req_id) {
                state.current_context = None;
            }
            self.shared.cond.notify_all();
            return Err(err);
        }

        let mut state = self.shared.mutex.lock().unwrap_or_else(|e| e.into_inner());
        while !state
            .contexts
            .get(&req_id)
            .map(|ctx| ctx.done)
            .unwrap_or(true)
        {
            state = self.shared.cond.wait(state).unwrap_or_else(|e| e.into_inner());
        }

        if state.current_context == Some(req_id) {
            state.current_context = None;
        }
        let error = state
            .contexts
            .remove(&req_id)
            .map(|ctx| ctx.error)
            .unwrap_or(true);

        if error {
            Err(VlcError::Generic("thumbnail generation failed".to_string()))
        } else {
            Ok(())
        }
    }

    /// Cancels any active thumbnail request and waits until it finishes.
    ///
    /// Mirrors `Thumbnailer::stop()` in `modules/misc/medialibrary/Thumbnailer.cpp`.
    pub fn stop(&self) {
        let Some(preparser) = self.thumbnailer.get() else {
            return;
        };

        // `vlc_preparser_Cancel` can invoke the callback on the calling thread,
        // so `self.shared.mutex` must remain unlocked here.
        preparser.cancel(None);

        let mut state = self.shared.mutex.lock().unwrap_or_else(|e| e.into_inner());
        while let Some(active_id) = state.current_context {
            let done = state
                .contexts
                .get(&active_id)
                .map(|ctx| ctx.done)
                .unwrap_or(true);
            if done {
                break;
            }
            state = self.shared.cond.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;

    struct SyncMockBackend {
        results: Vec<bool>,
        last_request: Mutex<Option<ThumbnailerRequest>>,
        submit_count: AtomicUsize,
        fail_submit: bool,
    }

    impl SyncMockBackend {
        fn new(results: Vec<bool>) -> Self {
            Self {
                results,
                last_request: Mutex::new(None),
                submit_count: AtomicUsize::new(0),
                fail_submit: false,
            }
        }
    }

    impl PreparserBackend for SyncMockBackend {
        fn submit_thumbnail_to_files(
            &self,
            request: ThumbnailerRequest,
            on_ended: ThumbnailToFilesCallback,
        ) -> VlcResult<()> {
            self.submit_count.fetch_add(1, Ordering::SeqCst);
            let req_id = request.req_id;
            *self.last_request.lock().unwrap() = Some(request);
            if self.fail_submit {
                return Err(VlcError::Generic("submit failed".to_string()));
            }
            on_ended(req_id, 0, &self.results);
            Ok(())
        }

        fn cancel(&self, _req_id: Option<u64>) {}
    }

    #[test]
    fn default_config_matches_upstream_constants() {
        let thumbnailer = Thumbnailer::new(Box::new(|_| None));
        let cfg = thumbnailer.config();
        assert_eq!(cfg.types, VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES);
        assert_eq!(cfg.types, 0x10);
        assert_eq!(cfg.max_parser_threads, 0);
        assert_eq!(cfg.max_thumbnailer_threads, 1);
        assert_eq!(cfg.timeout, vlc_tick_from_sec(3));
        assert!(!cfg.external_process);
        assert_eq!(THUMBNAILER_CREAT_MODE, 0o600);

        let ext_thumbnailer = Thumbnailer::with_external_process(true, Box::new(|_| None));
        assert!(ext_thumbnailer.config().external_process);
    }

    #[test]
    fn lazy_preparser_instantiates_only_on_first_request() {
        let factory_calls = Arc::new(AtomicUsize::new(0));
        let backend = Arc::new(SyncMockBackend::new(vec![true]));

        let calls_clone = Arc::clone(&factory_calls);
        let backend_clone = Arc::clone(&backend);
        let thumbnailer = Thumbnailer::new(Box::new(move |_| {
            calls_clone.fetch_add(1, Ordering::SeqCst);
            Some(Arc::clone(&backend_clone) as Arc<dyn PreparserBackend>)
        }));

        // `stop()` before any `generate()` must not instantiate the preparser.
        thumbnailer.stop();
        assert_eq!(factory_calls.load(Ordering::SeqCst), 0);
        assert!(!thumbnailer.is_preparser_initialized());

        let media = MediaRef::default();
        assert!(thumbnailer.generate(&media, "file:///movie.mkv", 320, 180, 0.25, "/tmp/thumb.jpg"));
        assert!(thumbnailer.generate(&media, "file:///movie2.mkv", 640, 360, 0.5, "/tmp/thumb2.jpg"));

        assert_eq!(factory_calls.load(Ordering::SeqCst), 1);
        assert!(thumbnailer.is_preparser_initialized());
        assert_eq!(backend.submit_count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn generate_builds_request_and_validates_result_count() {
        let backend_ok = Arc::new(SyncMockBackend::new(vec![true]));
        let b_clone = Arc::clone(&backend_ok);
        let thumb_ok = Thumbnailer::new(Box::new(move |_| {
            Some(Arc::clone(&b_clone) as Arc<dyn PreparserBackend>)
        }));

        let media = MediaRef {
            id: 7,
            title: "Clip".to_string(),
        };
        assert!(thumb_ok.generate(&media, "file:///clip.mp4", 400, 300, 0.5, "/tmp/out.jpg"));

        let req = backend_ok.last_request.lock().unwrap().clone().unwrap();
        assert_eq!(req.mrl, "file:///clip.mp4");
        assert_eq!(req.arg.seek, ThumbnailerSeek::Pos(0.5_f32 as f64));
        assert_eq!(req.arg.speed, ThumbnailerSeekSpeed::Fast);
        assert!(!req.arg.hw_dec);
        assert_eq!(req.output.format, ThumbnailerFormat::Jpeg);
        assert_eq!(req.output.width, 400);
        assert_eq!(req.output.height, 300);
        assert!(req.output.crop);
        assert_eq!(req.output.file_path, "/tmp/out.jpg");
        assert_eq!(req.output.creat_mode, 0o600);

        // `result_count != 1` or `[false]` must fail.
        for bad_results in [vec![], vec![false], vec![true, true]] {
            let b_bad = Arc::new(SyncMockBackend::new(bad_results));
            let b_bad_clone = Arc::clone(&b_bad);
            let thumb_bad = Thumbnailer::new(Box::new(move |_| {
                Some(Arc::clone(&b_bad_clone) as Arc<dyn PreparserBackend>)
            }));
            assert!(!thumb_bad.generate(&media, "file:///clip.mp4", 100, 100, 0.1, "/tmp/x.jpg"));
        }
    }

    #[test]
    fn generate_rejects_invalid_args_and_missing_preparser() {
        let media = MediaRef::default();
        let no_preparser = Thumbnailer::new(Box::new(|_| None));
        assert_eq!(
            no_preparser.generate_result(&media, "file:///a.mkv", 128, 72, 0.1, "/tmp/a.jpg"),
            Err(VlcError::NoObj)
        );
        assert_eq!(
            no_preparser.generate_result(
                &media,
                "file:///a.mkv",
                i32::MAX as u32,
                72,
                0.1,
                "/tmp/a.jpg"
            ),
            Err(VlcError::InvalidArg(format!(
                "desiredWidth ({}) must be < i32::MAX",
                i32::MAX as u32
            )))
        );
        assert!(!no_preparser.generate(&media, "file:///a.mkv", 128, i32::MAX as u32, 0.1, "/tmp/a.jpg"));
        assert!(!no_preparser.generate(&media, "", 128, 72, 0.1, "/tmp/a.jpg"));

        let mut fail_backend = SyncMockBackend::new(vec![true]);
        fail_backend.fail_submit = true;
        let fail_arc = Arc::new(fail_backend);
        let fail_clone = Arc::clone(&fail_arc);
        let thumb_fail = Thumbnailer::new(Box::new(move |_| {
            Some(Arc::clone(&fail_clone) as Arc<dyn PreparserBackend>)
        }));
        assert!(!thumb_fail.generate(&media, "file:///a.mkv", 128, 72, 0.1, "/tmp/a.jpg"));
    }

    #[test]
    fn stop_cancels_inflight_request_and_wakes_waiter() {
        struct AsyncCancelBackend {
            started_tx: Mutex<Option<mpsc::Sender<u64>>>,
            pending: Mutex<Option<(u64, ThumbnailToFilesCallback)>>,
        }

        impl PreparserBackend for AsyncCancelBackend {
            fn submit_thumbnail_to_files(
                &self,
                request: ThumbnailerRequest,
                on_ended: ThumbnailToFilesCallback,
            ) -> VlcResult<()> {
                let req_id = request.req_id;
                *self.pending.lock().unwrap() = Some((req_id, on_ended));
                if let Some(tx) = self.started_tx.lock().unwrap().take() {
                    let _ = tx.send(req_id);
                }
                Ok(())
            }

            fn cancel(&self, req_id: Option<u64>) {
                let pending = self.pending.lock().unwrap().take();
                if let Some((id, cb)) = pending {
                    if req_id.is_none() || req_id == Some(id) {
                        // Simulate synchronous callback invocation inside `vlc_preparser_Cancel`.
                        cb(id, -4, &[]);
                    } else {
                        *self.pending.lock().unwrap() = Some((id, cb));
                    }
                }
            }
        }

        let (tx, rx) = mpsc::channel();
        let backend = Arc::new(AsyncCancelBackend {
            started_tx: Mutex::new(Some(tx)),
            pending: Mutex::new(None),
        });
        let backend_clone = Arc::clone(&backend);

        let thumbnailer = Arc::new(Thumbnailer::new(Box::new(move |_| {
            Some(Arc::clone(&backend_clone) as Arc<dyn PreparserBackend>)
        })));

        let thumb_worker = Arc::clone(&thumbnailer);
        let handle = thread::spawn(move || {
            let media = MediaRef::default();
            thumb_worker.generate(&media, "file:///slow.mkv", 320, 240, 0.5, "/tmp/slow.jpg")
        });

        let submitted_id = rx.recv().unwrap();
        assert_eq!(submitted_id, 1);

        thumbnailer.stop();
        let generated = handle.join().unwrap();
        assert!(!generated);
    }
}
