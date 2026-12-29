//! Pure-Rust port of `videolan/vlc` `src/preparser/internal.c` (~1072 LOC).
//!
//! Upstream source: `src/preparser/internal.c` (and companion headers
//! `src/preparser/preparser.h`, `include/vlc_preparser.h`).
//! Copyright © 2017-2025 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Implements the internal preparser and thumbnailer request lifecycle:
//! - Asynchronous executor pools for metadata parsing, thumbnail capture, and
//!   multi-target thumbnail image export (`PreparserSys` / `VlcPreparser`)
//! - Request reference counting, cancellation, interruption contexts, and
//!   deadline/timeout waiting (`VlcPreparserReq`)
//! - Thumbnail format resolution and encoder availability probing
//!   (`vlc_preparser_get_best_thumbnailer_format`, `vlc_preparser_check_thumbnailer_format`)
//! - Interruptible chunked file output (`write_to_file`)

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// Constants & Flags (`include/vlc_preparser.h`, `vlc_fourcc.h`)
// ============================================================================

/// Preparser type flag: parse item metadata/subitems.
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Preparser type flag: fetch artwork/metadata locally.
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Preparser type flag: fetch artwork/metadata over the network.
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Preparser type flag: generate an in-memory thumbnail `Picture`.
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Preparser type flag: generate thumbnails and export them to files.
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Preparser type flag mask: local and network metadata fetching.
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Preparser option flag: allow user interaction during parsing.
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Preparser option flag: expand subitems during parsing.
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// FourCC constants matching `vlc_fourcc.h` image codecs used by the thumbnailer.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// Standard VLC / POSIX status codes surfaced by preparser callbacks.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -2;
pub const VLC_ETIMEOUT: i32 = -3;
pub const VLC_ENOENT: i32 = -6;
pub const VLC_EINTR: i32 = -4;

// ============================================================================
// Status & Error Mapping
// ============================================================================

/// Outcome status passed to `on_ended` callbacks (`VLC_SUCCESS`, `VLC_ETIMEOUT`, `-EINTR`, etc.).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PreparserStatus {
    Success,
    Generic,
    Timeout,
    Interrupted,
    NoEnt,
    IoError(i32),
}

impl PreparserStatus {
    pub const fn to_code(self) -> i32 {
        match self {
            Self::Success => VLC_SUCCESS,
            Self::Generic => VLC_EGENERIC,
            Self::Timeout => VLC_ETIMEOUT,
            Self::Interrupted => VLC_EINTR,
            Self::NoEnt => VLC_ENOENT,
            Self::IoError(err) => err,
        }
    }

    pub const fn from_code(code: i32) -> Self {
        match code {
            VLC_SUCCESS => Self::Success,
            VLC_EGENERIC => Self::Generic,
            VLC_ETIMEOUT => Self::Timeout,
            VLC_EINTR => Self::Interrupted,
            VLC_ENOENT => Self::NoEnt,
            other => Self::IoError(other),
        }
    }

    pub fn to_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::Success => Ok(()),
            Self::Generic => Err(VlcError::Generic("preparse failed".to_string())),
            Self::Timeout => Err(VlcError::Timeout),
            Self::Interrupted => Err(VlcError::Generic("preparse interrupted".to_string())),
            Self::NoEnt => Err(VlcError::NotFound("entry not found".to_string())),
            Self::IoError(e) => Err(VlcError::Io(format!("I/O error code {e}"))),
        }
    }
}

impl Default for PreparserStatus {
    fn default() -> Self {
        Self::Generic
    }
}

// ============================================================================
// Core Media / Input / Picture Models (Self-Contained Pure-Rust Equivalents)
// ============================================================================

/// Minimal pure-Rust representation of `input_attachment_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Minimal pure-Rust representation of `input_item_node_t` subtree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItemSnapshot,
    pub children: Vec<InputItemNode>,
}

/// Immutable snapshot of an `input_item_t` for tree/subtree notifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemSnapshot {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub preparsed: bool,
    pub meta: VlcMeta,
}

/// Thread-safe `input_item_t` equivalent with preparsed state and metadata.
#[derive(Debug)]
pub struct InputItem {
    inner: Mutex<InputItemSnapshot>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(InputItemSnapshot {
                uri: uri.into(),
                name: name.into(),
                duration: VLC_TICK_INVALID,
                preparsed: false,
                meta: VlcMeta::new(),
            }),
        })
    }

    pub fn uri(&self) -> String {
        self.inner.lock().map(|g| g.uri.clone()).unwrap_or_default()
    }

    pub fn name(&self) -> String {
        self.inner.lock().map(|g| g.name.clone()).unwrap_or_default()
    }

    pub fn is_preparsed(&self) -> bool {
        self.inner.lock().map(|g| g.preparsed).unwrap_or(false)
    }

    pub fn set_preparsed(&self, preparsed: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.preparsed = preparsed;
        }
    }

    pub fn set_meta(&self, key: impl Into<String>, val: impl Into<String>) {
        if let Ok(mut g) = self.inner.lock() {
            g.meta.set(key, val);
        }
    }

    pub fn get_meta(&self, key: &str) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.meta.get(key).map(str::to_string))
    }

    pub fn set_duration(&self, duration: VlcTick) {
        if let Ok(mut g) = self.inner.lock() {
            g.duration = duration;
        }
    }

    pub fn snapshot(&self) -> InputItemSnapshot {
        self.inner
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| InputItemSnapshot {
                uri: String::new(),
                name: String::new(),
                duration: VLC_TICK_INVALID,
                preparsed: false,
                meta: VlcMeta::new(),
            })
    }
}

/// Pure-Rust representation of `picture_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame: VlcFrame,
}

impl Picture {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32, data: Vec<u8>) -> Self {
        Self {
            chroma,
            width,
            height,
            frame: VlcFrame::new(data),
        }
    }
}

// ============================================================================
// Thumbnailer Arguments & Output Format Resolution
// ============================================================================

/// Seek mode for thumbnail extraction (`vlc_thumbnailer_arg::seek::type`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ThumbnailerSeek {
    /// Don't seek (default).
    None,
    /// Seek by timestamp.
    Time(VlcTick),
    /// Seek by normalized position in `(0.0, 1.0]`.
    Pos(f64),
}

impl Default for ThumbnailerSeek {
    fn default() -> Self {
        Self::None
    }
}

/// Seek precision (`vlc_thumbnailer_arg::seek::speed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ThumbnailerSeekSpeed {
    /// Precise, but potentially slow.
    #[default]
    Precise,
    /// Fast, but potentially imprecise.
    Fast,
}

/// Thumbnailer request parameters (`struct vlc_thumbnailer_arg`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcThumbnailerArg {
    pub seek: ThumbnailerSeek,
    pub speed: ThumbnailerSeekSpeed,
    pub hw_dec: bool,
}

/// Supported thumbnail image output formats (`enum vlc_thumbnailer_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcThumbnailerFormat {
    Png,
    Webp,
    Jpeg,
    Rgba,
    Argb,
}

/// Format descriptor entry matching the `formats[]` table in `CheckThumbnailerFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ThumbnailerFormatInfo {
    pub format: VlcThumbnailerFormat,
    pub module: &'static str,
    pub fourcc: VlcFourcc,
    pub ext: &'static str,
}

/// Ordered thumbnailer output format table from `CheckThumbnailerFormat` (`internal.c` L726-747).
pub const THUMBNAILER_FORMATS: [ThumbnailerFormatInfo; 5] = [
    ThumbnailerFormatInfo {
        format: VlcThumbnailerFormat::Png,
        module: "png",
        fourcc: VLC_CODEC_PNG,
        ext: "png",
    },
    ThumbnailerFormatInfo {
        format: VlcThumbnailerFormat::Webp,
        module: "vpx",
        fourcc: VLC_CODEC_WEBP,
        ext: "webp",
    },
    ThumbnailerFormatInfo {
        format: VlcThumbnailerFormat::Jpeg,
        module: "jpeg",
        fourcc: VLC_CODEC_JPEG,
        ext: "jpg",
    },
    ThumbnailerFormatInfo {
        format: VlcThumbnailerFormat::Rgba,
        module: "avcodec",
        fourcc: VLC_CODEC_RGBA,
        ext: "rgba",
    },
    ThumbnailerFormatInfo {
        format: VlcThumbnailerFormat::Argb,
        module: "avcodec",
        fourcc: VLC_CODEC_ARGB,
        ext: "argb",
    },
];

/// Default built-in encoder module check (PNG, JPEG, RGBA, ARGB, VPX/WEBP).
pub fn default_module_exists(module: &str) -> bool {
    matches!(module, "png" | "vpx" | "jpeg" | "avcodec")
}

/// Port of `CheckThumbnailerFormat` (`internal.c` L715-770).
///
/// When `target_format` is `None`, selects the first available format in priority order.
/// When `target_format` is `Some(fmt)`, verifies that `fmt`'s encoder module exists.
pub fn check_thumbnailer_format_with<F>(
    target_format: Option<VlcThumbnailerFormat>,
    module_exists: F,
) -> VlcResult<ThumbnailerFormatInfo>
where
    F: Fn(&str) -> bool,
{
    for entry in THUMBNAILER_FORMATS {
        if let Some(requested) = target_format {
            if requested != entry.format {
                continue;
            }
        }
        if !module_exists(entry.module) {
            continue;
        }
        return Ok(entry);
    }
    Err(VlcError::NotFound(
        "no matching thumbnail image encoder module found".to_string(),
    ))
}

/// Port of `vlc_preparser_GetBestThumbnailerFormat` (`internal.c` L772-777).
pub fn vlc_preparser_get_best_thumbnailer_format_with<F>(
    module_exists: F,
) -> VlcResult<(VlcThumbnailerFormat, &'static str)>
where
    F: Fn(&str) -> bool,
{
    let info = check_thumbnailer_format_with(None, module_exists)?;
    Ok((info.format, info.ext))
}

/// Port of `vlc_preparser_GetBestThumbnailerFormat` using default module availability.
pub fn vlc_preparser_get_best_thumbnailer_format() -> VlcResult<(VlcThumbnailerFormat, &'static str)>
{
    vlc_preparser_get_best_thumbnailer_format_with(default_module_exists)
}

/// Port of `vlc_preparser_CheckThumbnailerFormat` (`internal.c` L779-783).
pub fn vlc_preparser_check_thumbnailer_format_with<F>(
    format: VlcThumbnailerFormat,
    module_exists: F,
) -> VlcResult<()>
where
    F: Fn(&str) -> bool,
{
    check_thumbnailer_format_with(Some(format), module_exists).map(|_| ())
}

/// Port of `vlc_preparser_CheckThumbnailerFormat` using default module availability.
pub fn vlc_preparser_check_thumbnailer_format(format: VlcThumbnailerFormat) -> VlcResult<()> {
    vlc_preparser_check_thumbnailer_format_with(format, default_module_exists)
}

/// Thumbnailer output destination descriptor (`struct vlc_thumbnailer_output`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcThumbnailerOutput {
    pub format: VlcThumbnailerFormat,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: PathBuf,
    pub creat_mode: u32,
}

/// Internal resolved thumbnail output target (`struct task_thumbnail_output`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TaskThumbnailOutput {
    pub fourcc: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub crop: bool,
    pub file_path: PathBuf,
    pub creat_mode: u32,
}

// ============================================================================
// Configuration & Callbacks
// ============================================================================

/// Preparser creation configuration (`struct vlc_preparser_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPreparserCfg {
    pub types: u32,
    pub max_parser_threads: u32,
    pub max_thumbnailer_threads: u32,
    pub timeout: VlcTick,
    pub external_process: bool,
}

impl Default for VlcPreparserCfg {
    fn default() -> Self {
        Self {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 1,
            timeout: VLC_TICK_INVALID,
            external_process: false,
        }
    }
}

/// Parser callbacks (`struct vlc_preparser_cbs`).
pub trait VlcPreparserCallbacks: Send + Sync {
    fn on_ended(&self, req: &VlcPreparserReq, status: PreparserStatus);
    fn on_subtree_added(&self, _req: &VlcPreparserReq, _subtree: InputItemNode) {}
    fn on_attachments_added(&self, _req: &VlcPreparserReq, _attachments: &[InputAttachment]) {}
}

/// Thumbnailer callbacks (`struct vlc_thumbnailer_cbs`).
pub trait VlcThumbnailerCallbacks: Send + Sync {
    fn on_ended(&self, req: &VlcPreparserReq, status: PreparserStatus, thumbnail: Option<&Picture>);
}

/// Thumbnailer-to-files callbacks (`struct vlc_thumbnailer_to_files_cbs`).
pub trait VlcThumbnailerToFilesCallbacks: Send + Sync {
    fn on_ended(
        &self,
        req: &VlcPreparserReq,
        status: PreparserStatus,
        result_array: Option<&[bool]>,
    );
}

#[derive(Clone)]
enum PreparserCbsInternal {
    Parser(Arc<dyn VlcPreparserCallbacks>),
    Thumbnailer(Arc<dyn VlcThumbnailerCallbacks>),
    ThumbnailerToFiles(Arc<dyn VlcThumbnailerToFilesCallbacks>),
}

// ============================================================================
// Interrupt Context, Signals & Bounded Multi-Threaded Executor
// ============================================================================

/// Cooperative interruption context (`vlc_interrupt_t`).
#[derive(Debug, Default)]
pub struct VlcInterruptCtx {
    killed: AtomicBool,
}

impl VlcInterruptCtx {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            killed: AtomicBool::new(false),
        })
    }

    pub fn kill(&self) {
        self.killed.store(true, Ordering::Release);
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }
}

/// Thread-safe binary/counting completion signal (`vlc_sem_t` equivalent).
#[derive(Debug)]
struct PreparseSignal {
    state: Mutex<bool>,
    cv: Condvar,
}

impl PreparseSignal {
    fn new() -> Self {
        Self {
            state: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    fn post(&self) {
        if let Ok(mut signaled) = self.state.lock() {
            *signaled = true;
            self.cv.notify_all();
        }
    }

    /// Waits until signaled or `interrupted` becomes `true`, polling with a bounded
    /// timeout so waiting never stalls indefinitely if woken cleanly.
    fn wait_untimed(&self, interrupted: &AtomicBool) {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        while !*guard && !interrupted.load(Ordering::Acquire) {
            let (next_guard, _) = match self.cv.wait_timeout(guard, Duration::from_millis(25)) {
                Ok(pair) => pair,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
        }
    }

    /// Waits until signaled or until `deadline` expires. Returns `true` on timeout.
    fn timed_wait(&self, deadline: Instant) -> bool {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        while !*guard {
            let now = Instant::now();
            if now >= deadline {
                return true;
            }
            let remaining = (deadline - now).min(Duration::from_millis(25));
            let (next_guard, _) = match self.cv.wait_timeout(guard, remaining) {
                Ok(pair) => pair,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;
        }
        false
    }
}

struct ExecutorTask {
    id: u64,
    run: Box<dyn FnOnce() + Send + 'static>,
}

struct ExecutorState {
    queue: VecDeque<ExecutorTask>,
    shutdown: bool,
}

/// Pure-Rust worker pool modeling `vlc_executor_t` (`New`, `Submit`, `Cancel`, `Delete`).
struct VlcExecutor {
    next_id: AtomicU64,
    state: Mutex<ExecutorState>,
    cv: Condvar,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl VlcExecutor {
    fn new(max_threads: u32) -> Arc<Self> {
        let thread_count = max_threads.max(1);
        let exec = Arc::new(Self {
            next_id: AtomicU64::new(1),
            state: Mutex::new(ExecutorState {
                queue: VecDeque::new(),
                shutdown: false,
            }),
            cv: Condvar::new(),
            workers: Mutex::new(Vec::with_capacity(thread_count as usize)),
        });

        let mut handles = Vec::with_capacity(thread_count as usize);
        for idx in 0..thread_count {
            let exec_clone = Arc::clone(&exec);
            let handle = thread::Builder::new()
                .name(format!("vlc-preparser-{idx}"))
                .spawn(move || exec_clone.worker_loop())
                .unwrap_or_else(|_| {
                    let exec_fallback = Arc::clone(&exec);
                    thread::spawn(move || exec_fallback.worker_loop())
                });
            handles.push(handle);
        }
        if let Ok(mut w) = exec.workers.lock() {
            *w = handles;
        }
        exec
    }

    fn worker_loop(&self) {
        loop {
            let maybe_task = {
                let mut guard = match self.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                loop {
                    if let Some(task) = guard.queue.pop_front() {
                        break Some(task);
                    }
                    if guard.shutdown {
                        break None;
                    }
                    let (next_guard, _) =
                        match self.cv.wait_timeout(guard, Duration::from_millis(25)) {
                            Ok(pair) => pair,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                    guard = next_guard;
                }
            };

            match maybe_task {
                Some(task) => (task.run)(),
                None => return,
            }
        }
    }

    fn submit<F>(&self, f: F) -> u64
    where
        F: FnOnce() + Send + 'static,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.state.lock() {
            if !guard.shutdown {
                guard.queue.push_back(ExecutorTask {
                    id,
                    run: Box::new(f),
                });
                self.cv.notify_one();
            }
        }
        id
    }

    /// Cancels a pending task before it has started running. Returns `true` if removed.
    fn cancel(&self, task_id: u64) -> bool {
        if let Ok(mut guard) = self.state.lock() {
            if let Some(pos) = guard.queue.iter().position(|t| t.id == task_id) {
                guard.queue.remove(pos);
                return true;
            }
        }
        false
    }

    fn delete(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.shutdown = true;
            self.cv.notify_all();
        }
        let handles = if let Ok(mut w) = self.workers.lock() {
            std::mem::take(&mut *w)
        } else {
            Vec::new()
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcExecutor {
    fn drop(&mut self) {
        self.delete();
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ExecutorKind {
    Parser,
    Thumbnailer,
    ThumbnailerToFiles,
}

// ============================================================================
// Backend Abstractions (Parser, Fetcher, Thumbnail Input Thread, Picture Export)
// ============================================================================

/// Parser listener passed to `PreparserBackend::start_parse` (`input_item_parser_cbs_t`).
pub trait ItemParserListener: Send + Sync {
    fn on_ended(&self, status: PreparserStatus);
    fn on_subtree_added(&self, subtree: InputItemNode);
    fn on_attachments_added(&self, attachments: &[InputAttachment]);
}

/// Active item parser handle (`input_item_parser_id_t`).
pub trait ItemParserHandle: Send + Sync {
    fn release(&self);
}

/// Fetcher completion callback (`input_fetcher_callbacks_t`).
pub trait ArtFetchListener: Send + Sync {
    fn on_art_fetch_ended(&self, item: &Arc<InputItem>, fetched: bool);
}

/// Input thread event for thumbnailer (`vlc_input_event`).
#[derive(Debug, Clone)]
pub enum ThumbnailerInputEvent {
    ThumbnailReady(Picture),
    StateError,
    StateEnd,
    Other,
}

/// Listener for thumbnailer input events (`on_thumbnailer_input_event`).
pub trait ThumbnailerInputListener: Send + Sync {
    fn on_event(&self, event: ThumbnailerInputEvent) -> bool;
}

/// Active thumbnailer input thread handle (`input_thread_t`).
pub trait ThumbnailerInputHandle: Send + Sync {
    fn set_time(&self, time: VlcTick, fast_seek: bool);
    fn set_position(&self, pos: f64, fast_seek: bool);
    fn start(&self) -> VlcResult<()>;
    fn stop(&self);
    fn close(&self);
}

/// Backend operations invoked by `internal.c` (`input_item_Parse`, `input_fetcher_Push`,
/// `input_Create`, `picture_Export`, and `module_exists`).
pub trait PreparserBackend: Send + Sync {
    fn module_exists(&self, module: &str) -> bool {
        default_module_exists(module)
    }

    fn start_parse(
        &self,
        item: &Arc<InputItem>,
        subitems: bool,
        interact: bool,
        listener: Arc<dyn ItemParserListener>,
    ) -> Option<Box<dyn ItemParserHandle>>;

    fn fetcher_push(
        &self,
        item: &Arc<InputItem>,
        fetch_options: u32,
        listener: Arc<dyn ArtFetchListener>,
    ) -> PreparserStatus;

    fn create_thumbnail_input(
        &self,
        item: &Arc<InputItem>,
        hw_dec: bool,
        listener: Arc<dyn ThumbnailerInputListener>,
    ) -> Option<Box<dyn ThumbnailerInputHandle>>;

    fn picture_export(
        &self,
        pic: &Picture,
        fourcc: VlcFourcc,
        width: i32,
        height: i32,
        crop: bool,
    ) -> VlcResult<VlcFrame>;
}

/// Default self-contained pure-Rust backend for standalone preparser/thumbnailer execution.
#[derive(Debug, Default)]
pub struct DefaultPreparserBackend;

struct NoopParserHandle;
impl ItemParserHandle for NoopParserHandle {
    fn release(&self) {}
}

struct DefaultThumbnailInput {
    item: Arc<InputItem>,
    listener: Arc<dyn ThumbnailerInputListener>,
    stopped: AtomicBool,
}

impl ThumbnailerInputHandle for DefaultThumbnailInput {
    fn set_time(&self, _time: VlcTick, _fast_seek: bool) {}
    fn set_position(&self, _pos: f64, _fast_seek: bool) {}
    fn start(&self) -> VlcResult<()> {
        if !self.stopped.load(Ordering::Acquire) {
            let mut meta_pic = Picture::new(
                VLC_CODEC_RGBA,
                16,
                16,
                vec![0xFFu8; 16 * 16 * 4],
            );
            meta_pic.frame.pts = VLC_TICK_0;
            if self.item.uri().is_empty() {
                self.listener.on_event(ThumbnailerInputEvent::StateError);
            } else {
                self.listener
                    .on_event(ThumbnailerInputEvent::ThumbnailReady(meta_pic));
            }
        }
        Ok(())
    }
    fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
    }
    fn close(&self) {}
}

impl PreparserBackend for DefaultPreparserBackend {
    fn start_parse(
        &self,
        item: &Arc<InputItem>,
        _subitems: bool,
        _interact: bool,
        listener: Arc<dyn ItemParserListener>,
    ) -> Option<Box<dyn ItemParserHandle>> {
        if item.uri().is_empty() {
            listener.on_ended(PreparserStatus::Generic);
        } else {
            listener.on_ended(PreparserStatus::Success);
        }
        Some(Box::new(NoopParserHandle))
    }

    fn fetcher_push(
        &self,
        item: &Arc<InputItem>,
        _fetch_options: u32,
        listener: Arc<dyn ArtFetchListener>,
    ) -> PreparserStatus {
        listener.on_art_fetch_ended(item, false);
        PreparserStatus::Success
    }

    fn create_thumbnail_input(
        &self,
        item: &Arc<InputItem>,
        _hw_dec: bool,
        listener: Arc<dyn ThumbnailerInputListener>,
    ) -> Option<Box<dyn ThumbnailerInputHandle>> {
        Some(Box::new(DefaultThumbnailInput {
            item: Arc::clone(item),
            listener,
            stopped: AtomicBool::new(false),
        }))
    }

    fn picture_export(
        &self,
        pic: &Picture,
        fourcc: VlcFourcc,
        width: i32,
        height: i32,
        _crop: bool,
    ) -> VlcResult<VlcFrame> {
        if fourcc == VLC_CODEC_UNKNOWN {
            return Err(VlcError::Unsupported("unknown thumbnail codec".to_string()));
        }
        let target_w = if width > 0 { width as u32 } else { pic.width };
        let target_h = if height > 0 { height as u32 } else { pic.height };
        let mut out = Vec::new();
        out.extend_from_slice(&fourcc.to_bytes());
        out.extend_from_slice(&target_w.to_le_bytes());
        out.extend_from_slice(&target_h.to_le_bytes());
        out.extend_from_slice(&pic.frame.data);
        Ok(VlcFrame::new(out))
    }
}

// ============================================================================
// File Export Helper (`WriteToFile` in `internal.c` L405-438)
// ============================================================================

/// Port of `WriteToFile` (`internal.c` L405-438).
///
/// Writes `data` to `path`, truncating/creating the file and checking for cooperative
/// interruption between chunks.
pub fn write_to_file(
    data: &[u8],
    path: &Path,
    _creat_mode: u32,
    interrupt: Option<&VlcInterruptCtx>,
) -> Result<(), PreparserStatus> {
    if let Some(ctx) = interrupt {
        if ctx.is_killed() {
            return Err(PreparserStatus::Interrupted);
        }
    }

    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .map_err(|e| PreparserStatus::IoError(e.raw_os_error().unwrap_or(VLC_EGENERIC)))?;

    const CHUNK_SIZE: usize = 64 * 1024;
    let mut offset = 0usize;
    while offset < data.len() {
        if let Some(ctx) = interrupt {
            if ctx.is_killed() {
                return Err(PreparserStatus::Interrupted);
            }
        }
        let end = (offset + CHUNK_SIZE).min(data.len());
        match file.write(&data[offset..end]) {
            Ok(0) => return Err(PreparserStatus::IoError(VLC_EGENERIC)),
            Ok(n) => offset += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
                if interrupt.is_some_and(VlcInterruptCtx::is_killed) {
                    return Err(PreparserStatus::Interrupted);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => {
                return Err(PreparserStatus::IoError(
                    e.raw_os_error().unwrap_or(VLC_EGENERIC),
                ))
            }
        }
    }

    Ok(())
}

// ============================================================================
// Preparser Request (`vlc_preparser_req` + `vlc_preparser_req_owner`)
// ============================================================================

struct ReqExecutionState {
    executor: Option<ExecutorKind>,
    task_id: Option<u64>,
}

struct VlcPreparserReqInner {
    id: u64,
    preparser_id: u64,
    item: Arc<InputItem>,
    options: u32,
    thumb_arg: VlcThumbnailerArg,
    cbs: PreparserCbsInternal,
    i11e_ctx: Option<Arc<VlcInterruptCtx>>,
    pic: Mutex<Option<Picture>>,
    outputs: Vec<TaskThumbnailOutput>,
    preparse_ended: PreparseSignal,
    preparse_status: Mutex<PreparserStatus>,
    interrupted: AtomicBool,
    submitted: AtomicBool,
    exec_state: Mutex<ReqExecutionState>,
    rc: AtomicUsize,
}

/// Public preparser/thumbnailer request handle (`struct vlc_preparser_req`).
///
/// Mirrors VLC's refcounted request handle (`vlc_preparser_req_GetItem`,
/// `vlc_preparser_req_Release`).
#[derive(Clone)]
pub struct VlcPreparserReq {
    inner: Arc<VlcPreparserReqInner>,
}

impl std::fmt::Debug for VlcPreparserReq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcPreparserReq")
            .field("id", &self.inner.id)
            .field("options", &self.inner.options)
            .field("submitted", &self.inner.submitted.load(Ordering::Relaxed))
            .field("interrupted", &self.inner.interrupted.load(Ordering::Relaxed))
            .finish()
    }
}

impl VlcPreparserReq {
    /// Port of `preparser_req_GetItem`.
    pub fn item(&self) -> &Arc<InputItem> {
        &self.inner.item
    }

    /// Unique internal request ID.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Options bitmask (`VLC_PREPARSER_TYPE_* | VLC_PREPARSER_OPTION_*`).
    pub fn options(&self) -> u32 {
        self.inner.options
    }

    /// Current explicit reference counter (`vlc_atomic_rc_t`).
    pub fn ref_count(&self) -> usize {
        self.inner.rc.load(Ordering::Acquire)
    }

    /// Resolved thumbnail outputs (non-empty for `THUMBNAIL_TO_FILES` requests).
    pub fn outputs(&self) -> &[TaskThumbnailOutput] {
        &self.inner.outputs
    }

    /// Retains an additional logical reference (`PreparserRequestRetain`).
    fn retain(&self) -> Self {
        self.inner.rc.fetch_add(1, Ordering::Relaxed);
        self.clone()
    }

    /// Releases a logical reference (`preparser_req_Release`).
    /// Returns `true` when the last tracked reference was dropped.
    pub fn release(&self) -> bool {
        let prev = self.inner.rc.fetch_sub(1, Ordering::AcqRel);
        if prev == 1 {
            if let Ok(mut pic) = self.inner.pic.lock() {
                *pic = None;
            }
            true
        } else {
            false
        }
    }

    fn is_interrupted(&self) -> bool {
        self.inner.interrupted.load(Ordering::Acquire)
    }

    fn set_status(&self, status: PreparserStatus) {
        if let Ok(mut g) = self.inner.preparse_status.lock() {
            *g = status;
        }
    }

    fn status(&self) -> PreparserStatus {
        self.inner
            .preparse_status
            .lock()
            .map(|g| *g)
            .unwrap_or(PreparserStatus::Generic)
    }

    fn interrupt(&self) {
        self.inner.interrupted.store(true, Ordering::Release);
        if let Some(ctx) = &self.inner.i11e_ctx {
            ctx.kill();
        }
        self.inner.preparse_ended.post();
    }

    fn notify_preparse_ended(&self) {
        let status = if self.is_interrupted() {
            self.set_status(PreparserStatus::Interrupted);
            PreparserStatus::Interrupted
        } else {
            let cur = self.status();
            if cur == PreparserStatus::Success {
                self.inner.item.set_preparsed(true);
            }
            cur
        };

        if let PreparserCbsInternal::Parser(cbs) = &self.inner.cbs {
            cbs.on_ended(self, status);
        }
    }

    fn notify_canceled_ended(&self) {
        self.set_status(PreparserStatus::Interrupted);
        match &self.inner.cbs {
            PreparserCbsInternal::Parser(cbs) => {
                cbs.on_ended(self, PreparserStatus::Interrupted);
            }
            PreparserCbsInternal::Thumbnailer(cbs) => {
                cbs.on_ended(self, PreparserStatus::Interrupted, None);
            }
            PreparserCbsInternal::ThumbnailerToFiles(cbs) => {
                cbs.on_ended(self, PreparserStatus::Interrupted, None);
            }
        }
    }
}

// ============================================================================
// Listener Bridges (`OnParserEnded`, `OnArtFetchEnded`, `on_thumbnailer_input_event`)
// ============================================================================

struct ParserListenerBridge {
    req: VlcPreparserReq,
}

impl ItemParserListener for ParserListenerBridge {
    fn on_ended(&self, status: PreparserStatus) {
        self.req.set_status(status);
        self.req.inner.preparse_ended.post();
    }

    fn on_subtree_added(&self, subtree: InputItemNode) {
        if self.req.is_interrupted() {
            return;
        }
        if let PreparserCbsInternal::Parser(cbs) = &self.req.inner.cbs {
            cbs.on_subtree_added(&self.req, subtree);
        }
    }

    fn on_attachments_added(&self, attachments: &[InputAttachment]) {
        if self.req.is_interrupted() {
            return;
        }
        if let PreparserCbsInternal::Parser(cbs) = &self.req.inner.cbs {
            cbs.on_attachments_added(&self.req, attachments);
        }
    }
}

struct ArtFetchListenerBridge {
    req: VlcPreparserReq,
}

impl ArtFetchListener for ArtFetchListenerBridge {
    fn on_art_fetch_ended(&self, _item: &Arc<InputItem>, _fetched: bool) {
        self.req.notify_preparse_ended();
        self.req.release();
    }
}

struct ThumbnailerInputListenerBridge {
    req: VlcPreparserReq,
}

impl ThumbnailerInputListener for ThumbnailerInputListenerBridge {
    fn on_event(&self, event: ThumbnailerInputEvent) -> bool {
        match event {
            ThumbnailerInputEvent::ThumbnailReady(pic) => {
                if let Ok(mut guard) = self.req.inner.pic.lock() {
                    *guard = Some(pic);
                }
                self.req.set_status(PreparserStatus::Success);
                self.req.inner.preparse_ended.post();
                true
            }
            ThumbnailerInputEvent::StateError | ThumbnailerInputEvent::StateEnd => {
                self.req.inner.preparse_ended.post();
                true
            }
            ThumbnailerInputEvent::Other => false,
        }
    }
}

// ============================================================================
// Preparser Core (`struct preparser_sys` / `vlc_preparser_t`)
// ============================================================================

struct PreparserSys {
    id: u64,
    timeout: VlcTick,
    parser: Option<Arc<VlcExecutor>>,
    fetcher_enabled: bool,
    thumbnailer: Option<Arc<VlcExecutor>>,
    thumbnailer_to_files: Option<Arc<VlcExecutor>>,
    backend: Arc<dyn PreparserBackend>,
    lock: Mutex<()>,
    submitted_tasks: Mutex<Vec<VlcPreparserReq>>,
    next_req_id: AtomicU64,
}

static NEXT_PREPARSER_ID: AtomicU64 = AtomicU64::new(1);

impl PreparserSys {
    fn executor_for(&self, kind: ExecutorKind) -> Option<&Arc<VlcExecutor>> {
        match kind {
            ExecutorKind::Parser => self.parser.as_ref(),
            ExecutorKind::Thumbnailer => self.thumbnailer.as_ref(),
            ExecutorKind::ThumbnailerToFiles => self.thumbnailer_to_files.as_ref(),
        }
    }

    fn queue_task_locked<F>(&self, req: &VlcPreparserReq, kind: ExecutorKind, run: F)
    where
        F: FnOnce() + Send + 'static,
    {
        if let Some(exec) = self.executor_for(kind) {
            let task_id = exec.submit(run);
            if let Ok(mut st) = req.inner.exec_state.lock() {
                st.executor = Some(kind);
                st.task_id = Some(task_id);
            }
        }
    }

    fn submit_task<F>(&self, req: &VlcPreparserReq, kind: ExecutorKind, run: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let _guard = self.lock.lock();
        if let Ok(mut list) = self.submitted_tasks.lock() {
            list.push(req.clone());
        }
        self.queue_task_locked(req, kind, run);
    }

    fn remove_task(&self, req: &VlcPreparserReq) {
        let _guard = self.lock.lock();
        if let Ok(mut list) = self.submitted_tasks.lock() {
            if let Some(pos) = list.iter().position(|r| r.id() == req.id()) {
                list.remove(pos);
            }
        }
    }
}

/// Pure-Rust port of `vlc_preparser_t` initialized via `vlc_preparser_internal_New`.
pub struct VlcPreparser {
    sys: Arc<PreparserSys>,
}

impl std::fmt::Debug for VlcPreparser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcPreparser")
            .field("id", &self.sys.id)
            .field("timeout", &self.sys.timeout)
            .field("has_parser", &self.sys.parser.is_some())
            .field("has_fetcher", &self.sys.fetcher_enabled)
            .field("has_thumbnailer", &self.sys.thumbnailer.is_some())
            .field(
                "has_thumbnailer_to_files",
                &self.sys.thumbnailer_to_files.is_some(),
            )
            .finish()
    }
}

impl VlcPreparser {
    /// Port of `vlc_preparser_internal_New` (`internal.c` L983-1072) using the default backend.
    pub fn new(cfg: VlcPreparserCfg) -> VlcResult<Self> {
        Self::with_backend(cfg, Arc::new(DefaultPreparserBackend))
    }

    /// Port of `vlc_preparser_internal_New` (`internal.c` L983-1072) with a custom backend.
    pub fn with_backend(
        cfg: VlcPreparserCfg,
        backend: Arc<dyn PreparserBackend>,
    ) -> VlcResult<Self> {
        if cfg.timeout < 0 {
            return Err(VlcError::InvalidArg(
                "preparser timeout must be non-negative".to_string(),
            ));
        }

        let valid_types = VLC_PREPARSER_TYPE_FETCHMETA_ALL
            | VLC_PREPARSER_TYPE_PARSE
            | VLC_PREPARSER_TYPE_THUMBNAIL
            | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES;
        if (cfg.types & valid_types) == 0 {
            return Err(VlcError::InvalidArg(
                "at least one VLC_PREPARSER_TYPE_* flag must be set".to_string(),
            ));
        }

        let parser_threads = if cfg.max_parser_threads == 0 {
            1
        } else {
            cfg.max_parser_threads
        };
        let thumbnailer_threads = if cfg.max_thumbnailer_threads == 0 {
            1
        } else {
            cfg.max_thumbnailer_threads
        };

        let parser = if (cfg.types & VLC_PREPARSER_TYPE_PARSE) != 0 {
            Some(VlcExecutor::new(parser_threads))
        } else {
            None
        };

        let fetcher_enabled = (cfg.types & VLC_PREPARSER_TYPE_FETCHMETA_ALL) != 0;

        let thumbnailer = if (cfg.types
            & (VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES))
            != 0
        {
            Some(VlcExecutor::new(thumbnailer_threads))
        } else {
            None
        };

        let thumbnailer_to_files = if (cfg.types & VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES) != 0 {
            Some(VlcExecutor::new(1))
        } else {
            None
        };

        let sys = Arc::new(PreparserSys {
            id: NEXT_PREPARSER_ID.fetch_add(1, Ordering::Relaxed),
            timeout: cfg.timeout,
            parser,
            fetcher_enabled,
            thumbnailer,
            thumbnailer_to_files,
            backend,
            lock: Mutex::new(()),
            submitted_tasks: Mutex::new(Vec::new()),
            next_req_id: AtomicU64::new(1),
        });

        Ok(Self { sys })
    }

    fn create_request(
        &self,
        item: Arc<InputItem>,
        options: u32,
        thumb_arg: Option<VlcThumbnailerArg>,
        cbs: PreparserCbsInternal,
        outputs: Vec<TaskThumbnailOutput>,
    ) -> VlcPreparserReq {
        let i11e_ctx = if (options & VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES) != 0 {
            Some(VlcInterruptCtx::new())
        } else {
            None
        };

        let id = self.sys.next_req_id.fetch_add(1, Ordering::Relaxed);
        let inner = Arc::new(VlcPreparserReqInner {
            id,
            preparser_id: self.sys.id,
            item,
            options,
            thumb_arg: thumb_arg.unwrap_or_default(),
            cbs,
            i11e_ctx,
            pic: Mutex::new(None),
            outputs,
            preparse_ended: PreparseSignal::new(),
            preparse_status: Mutex::new(PreparserStatus::Generic),
            interrupted: AtomicBool::new(false),
            submitted: AtomicBool::new(false),
            exec_state: Mutex::new(ReqExecutionState {
                executor: None,
                task_id: None,
            }),
            rc: AtomicUsize::new(1),
        });

        VlcPreparserReq { inner }
    }

    /// Port of `preparser_req_NewParse` (`internal.c` L665-693).
    pub fn req_new_parse(
        &self,
        item: Arc<InputItem>,
        type_options: u32,
        cbs: Arc<dyn VlcPreparserCallbacks>,
    ) -> VlcResult<VlcPreparserReq> {
        if (type_options & (VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES))
            != 0
        {
            return Err(VlcError::InvalidArg(
                "req_new_parse cannot be called with thumbnail flags".to_string(),
            ));
        }
        if (type_options & (VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_ALL)) == 0 {
            return Err(VlcError::InvalidArg(
                "req_new_parse requires PARSE or FETCHMETA flags".to_string(),
            ));
        }
        if (type_options & VLC_PREPARSER_TYPE_PARSE) != 0 && self.sys.parser.is_none() {
            return Err(VlcError::InvalidArg(
                "parser executor is not enabled in preparser config".to_string(),
            ));
        }
        if (type_options & VLC_PREPARSER_TYPE_FETCHMETA_ALL) != 0 && !self.sys.fetcher_enabled {
            return Err(VlcError::InvalidArg(
                "fetcher is not enabled in preparser config".to_string(),
            ));
        }

        Ok(self.create_request(
            item,
            type_options,
            None,
            PreparserCbsInternal::Parser(cbs),
            Vec::new(),
        ))
    }

    /// Port of `preparser_req_NewThumbnail` (`internal.c` L695-713).
    pub fn req_new_thumbnail(
        &self,
        item: Arc<InputItem>,
        thumb_arg: Option<VlcThumbnailerArg>,
        cbs: Arc<dyn VlcThumbnailerCallbacks>,
    ) -> VlcResult<VlcPreparserReq> {
        if self.sys.thumbnailer.is_none() {
            return Err(VlcError::InvalidArg(
                "thumbnailer executor is not enabled in preparser config".to_string(),
            ));
        }

        Ok(self.create_request(
            item,
            VLC_PREPARSER_TYPE_THUMBNAIL,
            thumb_arg,
            PreparserCbsInternal::Thumbnailer(cbs),
            Vec::new(),
        ))
    }

    /// Port of `preparser_req_NewThumbnailToFiles` (`internal.c` L785-857).
    pub fn req_new_thumbnail_to_files(
        &self,
        item: Arc<InputItem>,
        thumb_arg: Option<VlcThumbnailerArg>,
        outputs: &[VlcThumbnailerOutput],
        cbs: Arc<dyn VlcThumbnailerToFilesCallbacks>,
    ) -> VlcResult<VlcPreparserReq> {
        if self.sys.thumbnailer.is_none() || self.sys.thumbnailer_to_files.is_none() {
            return Err(VlcError::InvalidArg(
                "thumbnailer_to_files executors are not enabled".to_string(),
            ));
        }
        if outputs.is_empty() {
            return Err(VlcError::InvalidArg(
                "thumbnail outputs slice must not be empty".to_string(),
            ));
        }

        let mut resolved = Vec::with_capacity(outputs.len());
        let mut valid_output_count = 0usize;

        for src in outputs {
            let fourcc = match check_thumbnailer_format_with(Some(src.format), |m| {
                self.sys.backend.module_exists(m)
            }) {
                Ok(info) => {
                    valid_output_count += 1;
                    info.fourcc
                }
                Err(_) => VLC_CODEC_UNKNOWN,
            };

            resolved.push(TaskThumbnailOutput {
                fourcc,
                width: src.width,
                height: src.height,
                crop: src.crop,
                file_path: src.file_path.clone(),
                creat_mode: src.creat_mode,
            });
        }

        if valid_output_count == 0 {
            return Err(VlcError::NotFound(
                "thumbnailer: no valid \"image encoder\" found".to_string(),
            ));
        }

        Ok(self.create_request(
            item,
            VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            thumb_arg,
            PreparserCbsInternal::ThumbnailerToFiles(cbs),
            resolved,
        ))
    }

    /// Port of `preparser_Submit` (`internal.c` L859-892).
    pub fn submit(&self, req: &VlcPreparserReq) -> VlcResult<()> {
        if req.inner.preparser_id != self.sys.id {
            return Err(VlcError::InvalidArg(
                "request does not belong to this preparser".to_string(),
            ));
        }
        if req.inner.submitted.swap(true, Ordering::AcqRel) {
            return Err(VlcError::InvalidArg(
                "request has already been submitted".to_string(),
            ));
        }

        // The task's reference (`PreparserRequestRetain`).
        let task_req = req.retain();

        if (task_req.options()
            & (VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES))
            != 0
        {
            if self.sys.thumbnailer.is_none() {
                task_req.release();
                return Err(VlcError::InvalidArg("thumbnailer missing".to_string()));
            }
            let sys_clone = Arc::clone(&self.sys);
            let run_req = task_req.clone();
            self.sys.submit_task(&task_req, ExecutorKind::Thumbnailer, move || {
                thumbnailer_run(&sys_clone, run_req);
            });
            return Ok(());
        }

        if self.sys.parser.is_some() {
            let sys_clone = Arc::clone(&self.sys);
            let run_req = task_req.clone();
            self.sys.submit_task(&task_req, ExecutorKind::Parser, move || {
                parser_run(&sys_clone, run_req);
            });
            return Ok(());
        }

        let ret = fetch(&self.sys, &task_req);
        if ret != PreparserStatus::Success {
            task_req.release();
            return Err(VlcError::Generic("fetch submission failed".to_string()));
        }

        Ok(())
    }

    /// Port of `preparser_Cancel` (`internal.c` L894-958).
    ///
    /// Pass `Some(req)` to cancel a single request, or `None` to cancel all pending/active tasks.
    /// Returns the number of matching requests affected.
    pub fn cancel(&self, req: Option<&VlcPreparserReq>) -> usize {
        let target_id = req.map(VlcPreparserReq::id);
        let mut visited: Vec<u64> = Vec::new();
        let mut count = 0usize;

        loop {
            let mut to_interrupt: Vec<VlcPreparserReq> = Vec::new();
            let mut canceled_req: Option<VlcPreparserReq> = None;

            {
                let _guard = self.sys.lock.lock();
                let mut list = match self.sys.submitted_tasks.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };

                let mut idx = 0usize;
                while idx < list.len() {
                    let entry_id = list[idx].id();
                    if target_id.is_some_and(|tid| tid != entry_id) || visited.contains(&entry_id) {
                        idx += 1;
                        continue;
                    }

                    visited.push(entry_id);
                    count += 1;

                    let exec_info = list[idx]
                        .inner
                        .exec_state
                        .lock()
                        .ok()
                        .and_then(|s| Some((s.executor?, s.task_id?)));

                    let canceled = match exec_info {
                        Some((kind, tid)) => self
                            .sys
                            .executor_for(kind)
                            .is_some_and(|exec| exec.cancel(tid)),
                        None => false,
                    };

                    if canceled {
                        canceled_req = Some(list.remove(idx));
                        break;
                    } else {
                        to_interrupt.push(list[idx].clone());
                        idx += 1;
                    }
                }
            }

            for running in to_interrupt {
                running.interrupt();
            }

            match canceled_req {
                Some(removed) => {
                    removed.notify_canceled_ended();
                    removed.release();
                    if target_id.is_some() {
                        return count;
                    }
                }
                None => break,
            }
        }

        count
    }

    /// Port of `preparser_Delete` (`internal.c` L960-981).
    pub fn delete(self) {
        drop(self);
    }
}

impl Drop for VlcPreparser {
    fn drop(&mut self) {
        self.cancel(None);
        if let Some(parser) = &self.sys.parser {
            parser.delete();
        }
        if let Some(thumbnailer) = &self.sys.thumbnailer {
            thumbnailer.delete();
        }
        if let Some(t2f) = &self.sys.thumbnailer_to_files {
            t2f.delete();
        }
    }
}

// ============================================================================
// Task Execution Functions (`Parse`, `Fetch`, `ParserRun`, `ThumbnailerRun`, `ThumbnailerToFilesRun`)
// ============================================================================

fn compute_deadline(timeout_ticks: VlcTick) -> Option<Instant> {
    if timeout_ticks != VLC_TICK_INVALID && timeout_ticks > 0 {
        let us = timeout_ticks as u64;
        Some(Instant::now() + Duration::from_micros(us))
    } else {
        None
    }
}

/// Port of `Parse` (`internal.c` L290-329).
fn parse(sys: &PreparserSys, req: &VlcPreparserReq, deadline: Option<Instant>) {
    let subitems = (req.options() & VLC_PREPARSER_OPTION_SUBITEMS) != 0;
    let interact = (req.options() & VLC_PREPARSER_OPTION_INTERACT) != 0;
    let listener = Arc::new(ParserListenerBridge { req: req.clone() });

    let Some(parser) = sys
        .backend
        .start_parse(req.item(), subitems, interact, listener)
    else {
        req.set_status(PreparserStatus::Generic);
        return;
    };

    match deadline {
        None => req.inner.preparse_ended.wait_untimed(&req.inner.interrupted),
        Some(dl) => {
            if req.inner.preparse_ended.timed_wait(dl) {
                parser.release();
                req.set_status(PreparserStatus::Timeout);
                return;
            }
        }
    }

    parser.release();
}

/// Port of `Fetch` (`internal.c` L331-343).
fn fetch(sys: &PreparserSys, req: &VlcPreparserReq) -> PreparserStatus {
    let fetch_opts = req.options() & VLC_PREPARSER_TYPE_FETCHMETA_ALL;
    if !sys.fetcher_enabled || fetch_opts == 0 {
        return PreparserStatus::NoEnt;
    }

    let listener = Arc::new(ArtFetchListenerBridge { req: req.clone() });
    sys.backend.fetcher_push(req.item(), fetch_opts, listener)
}

/// Port of `ParserRun` (`internal.c` L345-381).
fn parser_run(sys: &PreparserSys, req: VlcPreparserReq) {
    let deadline = compute_deadline(sys.timeout);

    if (req.options() & VLC_PREPARSER_TYPE_PARSE) != 0 {
        if req.is_interrupted() {
            sys.remove_task(&req);
            req.notify_preparse_ended();
            req.release();
            return;
        }
        parse(sys, &req, deadline);
    }

    sys.remove_task(&req);

    if req.status() == PreparserStatus::Timeout || req.is_interrupted() {
        req.notify_preparse_ended();
        req.release();
        return;
    }

    let ret = fetch(sys, &req);
    if ret == PreparserStatus::Success {
        // Task ref and notification will be handled by `ArtFetchListenerBridge`.
        return;
    }

    req.notify_preparse_ended();
    req.release();
}

/// Port of `ThumbnailerToFilesRun` (`internal.c` L440-503).
fn thumbnailer_to_files_run(sys: &PreparserSys, req: VlcPreparserReq) {
    let pic = req
        .inner
        .pic
        .lock()
        .ok()
        .and_then(|g| g.clone());

    let mut result_array = vec![false; req.inner.outputs.len()];
    let mut succeeded = false;

    if let Some(ref pic_ref) = pic {
        let mut interrupted_io = false;
        for (idx, output) in req.inner.outputs.iter().enumerate() {
            if output.fourcc == VLC_CODEC_UNKNOWN {
                result_array[idx] = false;
                continue;
            }

            let exported = match sys.backend.picture_export(
                pic_ref,
                output.fourcc,
                output.width,
                output.height,
                output.crop,
            ) {
                Ok(frame) => frame,
                Err(_) => {
                    result_array[idx] = false;
                    continue;
                }
            };

            match write_to_file(
                &exported.data,
                &output.file_path,
                output.creat_mode,
                req.inner.i11e_ctx.as_deref(),
            ) {
                Ok(()) => result_array[idx] = true,
                Err(PreparserStatus::Interrupted) => {
                    req.set_status(PreparserStatus::Interrupted);
                    interrupted_io = true;
                    break;
                }
                Err(_) => result_array[idx] = false,
            }
        }

        if !interrupted_io {
            req.set_status(PreparserStatus::Success);
            succeeded = true;
        }
    }

    sys.remove_task(&req);

    let status = req.status();
    if let PreparserCbsInternal::ThumbnailerToFiles(cbs) = &req.inner.cbs {
        if succeeded && status == PreparserStatus::Success {
            cbs.on_ended(&req, status, Some(&result_array));
        } else {
            cbs.on_ended(&req, status, None);
        }
    }

    if let Ok(mut g) = req.inner.pic.lock() {
        *g = None;
    }
    req.release();
}

/// Port of `ThumbnailerRun` (`internal.c` L505-644).
fn thumbnailer_run(sys: &Arc<PreparserSys>, req: VlcPreparserReq) {
    let deadline = compute_deadline(sys.timeout);
    let listener = Arc::new(ThumbnailerInputListenerBridge { req: req.clone() });

    let Some(input) =
        sys.backend
            .create_thumbnail_input(req.item(), req.inner.thumb_arg.hw_dec, listener)
    else {
        sys.remove_task(&req);
        req.release();
        return;
    };

    let fast_seek = req.inner.thumb_arg.speed == ThumbnailerSeekSpeed::Fast;
    match req.inner.thumb_arg.seek {
        ThumbnailerSeek::None => {}
        ThumbnailerSeek::Time(t) => {
            if t >= VLC_TICK_0 {
                input.set_time(t, fast_seek);
            }
        }
        ThumbnailerSeek::Pos(p) => {
            if p > 0.0 {
                let pos = if p > 1.0 { 1.0 } else { p };
                input.set_position(pos, fast_seek);
            }
        }
    }

    if input.start().is_err() {
        input.close();
        sys.remove_task(&req);
        req.release();
        return;
    }

    let timeout = match deadline {
        None => {
            req.inner.preparse_ended.wait_untimed(&req.inner.interrupted);
            false
        }
        Some(dl) => req.inner.preparse_ended.timed_wait(dl),
    };

    // Tear the input thread down before reading what it produced to avoid races.
    input.stop();
    input.close();

    if timeout {
        req.set_status(PreparserStatus::Timeout);
    }
    if req.is_interrupted() {
        req.set_status(PreparserStatus::Interrupted);
    }

    let mut handed_off = false;
    let pic = req.inner.pic.lock().ok().and_then(|g| g.clone());

    if (req.options() & VLC_PREPARSER_TYPE_THUMBNAIL) != 0 {
        sys.remove_task(&req);
        let status = req.status();
        if let PreparserCbsInternal::Thumbnailer(cbs) = &req.inner.cbs {
            let out_pic = if status == PreparserStatus::Success {
                pic.as_ref()
            } else {
                None
            };
            cbs.on_ended(&req, status, out_pic);
        }
    } else {
        // VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES
        if req.status() == PreparserStatus::Success && pic.is_some() {
            let _guard = sys.lock.lock();
            if req.is_interrupted() {
                req.set_status(PreparserStatus::Interrupted);
            } else {
                let sys_clone = Arc::clone(sys);
                let run_req = req.clone();
                sys.queue_task_locked(&req, ExecutorKind::ThumbnailerToFiles, move || {
                    thumbnailer_to_files_run(&sys_clone, run_req);
                });
                handed_off = true;
            }
        }

        if !handed_off {
            sys.remove_task(&req);
            let status = req.status();
            if let PreparserCbsInternal::ThumbnailerToFiles(cbs) = &req.inner.cbs {
                cbs.on_ended(&req, status, None);
            }
        }
    }

    if !handed_off {
        if let Ok(mut g) = req.inner.pic.lock() {
            *g = None;
        }
        req.release();
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct TestParserCbs {
        tx: Mutex<mpsc::Sender<(u64, PreparserStatus, bool)>>,
    }

    impl VlcPreparserCallbacks for TestParserCbs {
        fn on_ended(&self, req: &VlcPreparserReq, status: PreparserStatus) {
            if let Ok(tx) = self.tx.lock() {
                let _ = tx.send((req.id(), status, req.item().is_preparsed()));
            }
        }
    }

    struct TestThumbCbs {
        tx: Mutex<mpsc::Sender<(PreparserStatus, Option<(VlcFourcc, u32, u32)>)>>,
    }

    impl VlcThumbnailerCallbacks for TestThumbCbs {
        fn on_ended(
            &self,
            _req: &VlcPreparserReq,
            status: PreparserStatus,
            thumbnail: Option<&Picture>,
        ) {
            let info = thumbnail.map(|p| (p.chroma, p.width, p.height));
            if let Ok(tx) = self.tx.lock() {
                let _ = tx.send((status, info));
            }
        }
    }

    struct TestThumbFilesCbs {
        tx: Mutex<mpsc::Sender<(PreparserStatus, Option<Vec<bool>>)>>,
    }

    impl VlcThumbnailerToFilesCallbacks for TestThumbFilesCbs {
        fn on_ended(
            &self,
            _req: &VlcPreparserReq,
            status: PreparserStatus,
            result_array: Option<&[bool]>,
        ) {
            if let Ok(tx) = self.tx.lock() {
                let _ = tx.send((status, result_array.map(|s| s.to_vec())));
            }
        }
    }

    #[test]
    fn thumbnailer_format_priority_and_check() {
        let best = vlc_preparser_get_best_thumbnailer_format_with(|m| m == "jpeg" || m == "avcodec")
            .expect("jpeg should be picked when png and vpx are absent");
        assert_eq!(best, (VlcThumbnailerFormat::Jpeg, "jpg"));

        assert!(vlc_preparser_check_thumbnailer_format_with(
            VlcThumbnailerFormat::Png,
            |m| m == "jpeg"
        )
        .is_err());

        assert!(vlc_preparser_check_thumbnailer_format_with(
            VlcThumbnailerFormat::Webp,
            |m| m == "vpx"
        )
        .is_ok());

        assert!(check_thumbnailer_format_with(None, |_| false).is_err());
    }

    #[test]
    fn parse_request_marks_item_preparsed_and_releases_ref() {
        let preparser = VlcPreparser::new(VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_PARSE,
            max_parser_threads: 1,
            max_thumbnailer_threads: 0,
            timeout: vlc_tick_from_ms(500),
            external_process: false,
        })
        .expect("preparser init");

        let item = InputItem::new("file:///media/sample.mkv", "sample.mkv");
        let (tx, rx) = mpsc::channel();
        let req = preparser
            .req_new_parse(
                Arc::clone(&item),
                VLC_PREPARSER_TYPE_PARSE,
                Arc::new(TestParserCbs { tx: Mutex::new(tx) }),
            )
            .expect("req_new_parse");

        assert_eq!(req.ref_count(), 1);
        preparser.submit(&req).expect("submit");
        // Duplicate submit must be rejected cleanly.
        assert!(preparser.submit(&req).is_err());

        let (id, status, preparsed) = rx
            .recv_timeout(Duration::from_millis(500))
            .expect("callback fired");
        assert_eq!(id, req.id());
        assert_eq!(status, PreparserStatus::Success);
        assert!(preparsed);
        preparser.delete();
        assert_eq!(req.ref_count(), 1);
        assert!(req.release());
    }

    #[test]
    fn thumbnail_in_memory_and_to_files_pipeline() {
        let preparser = VlcPreparser::new(VlcPreparserCfg {
            types: VLC_PREPARSER_TYPE_THUMBNAIL | VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES,
            max_parser_threads: 0,
            max_thumbnailer_threads: 1,
            timeout: vlc_tick_from_ms(500),
            external_process: false,
        })
        .expect("preparser init");

        let item = InputItem::new("file:///media/clip.mp4", "clip.mp4");
        let (tx_mem, rx_mem) = mpsc::channel();
        let req_mem = preparser
            .req_new_thumbnail(
                Arc::clone(&item),
                Some(VlcThumbnailerArg {
                    seek: ThumbnailerSeek::Pos(0.5),
                    speed: ThumbnailerSeekSpeed::Fast,
                    hw_dec: false,
                }),
                Arc::new(TestThumbCbs {
                    tx: Mutex::new(tx_mem),
                }),
            )
            .expect("req_new_thumbnail");

        preparser.submit(&req_mem).expect("submit thumb");
        let (status, pic_info) = rx_mem
            .recv_timeout(Duration::from_millis(500))
            .expect("thumb callback");
        assert_eq!(status, PreparserStatus::Success);
        assert_eq!(pic_info, Some((VLC_CODEC_RGBA, 16, 16)));
        req_mem.release();

        let out_path = std::env::temp_dir().join(format!(
            "vlc_preparser_test_{}_{}.png",
            std::process::id(),
            req_mem.id()
        ));
        let outputs = [VlcThumbnailerOutput {
            format: VlcThumbnailerFormat::Png,
            width: 32,
            height: 32,
            crop: false,
            file_path: out_path.clone(),
            creat_mode: 0o644,
        }];
        let (tx_file, rx_file) = mpsc::channel();
        let req_file = preparser
            .req_new_thumbnail_to_files(
                item,
                None,
                &outputs,
                Arc::new(TestThumbFilesCbs {
                    tx: Mutex::new(tx_file),
                }),
            )
            .expect("req_new_thumbnail_to_files");

        preparser.submit(&req_file).expect("submit thumb to files");
        let (file_status, results) = rx_file
            .recv_timeout(Duration::from_millis(500))
            .expect("thumb to files callback");
        assert_eq!(file_status, PreparserStatus::Success);
        assert_eq!(results, Some(vec![true]));
        let bytes = std::fs::read(&out_path).expect("exported thumbnail file exists");
        assert!(bytes.starts_with(&VLC_CODEC_PNG.to_bytes()));
        let _ = std::fs::remove_file(&out_path);
        req_file.release();
    }

    #[test]
    fn write_to_file_respects_interrupt_context() {
        let ctx = VlcInterruptCtx::new();
        ctx.kill();
        let path = std::env::temp_dir().join("vlc_preparser_interrupted_unused.bin");
        let res = write_to_file(b"hello", &path, 0o600, Some(&ctx));
        assert_eq!(res, Err(PreparserStatus::Interrupted));
        assert!(!path.exists());
    }

    struct BlockingParseBackend {
        started_tx: Mutex<mpsc::Sender<()>>,
    }

    impl PreparserBackend for BlockingParseBackend {
        fn start_parse(
            &self,
            _item: &Arc<InputItem>,
            _subitems: bool,
            _interact: bool,
            _listener: Arc<dyn ItemParserListener>,
        ) -> Option<Box<dyn ItemParserHandle>> {
            if let Ok(tx) = self.started_tx.lock() {
                let _ = tx.send(());
            }
            Some(Box::new(NoopParserHandle))
        }

        fn fetcher_push(
            &self,
            _item: &Arc<InputItem>,
            _fetch_options: u32,
            _listener: Arc<dyn ArtFetchListener>,
        ) -> PreparserStatus {
            PreparserStatus::NoEnt
        }

        fn create_thumbnail_input(
            &self,
            _item: &Arc<InputItem>,
            _hw_dec: bool,
            _listener: Arc<dyn ThumbnailerInputListener>,
        ) -> Option<Box<dyn ThumbnailerInputHandle>> {
            None
        }

        fn picture_export(
            &self,
            _pic: &Picture,
            _fourcc: VlcFourcc,
            _width: i32,
            _height: i32,
            _crop: bool,
        ) -> VlcResult<VlcFrame> {
            Err(VlcError::Unsupported("not used".to_string()))
        }
    }

    #[test]
    fn cancel_interrupts_running_parse_and_validates_cfg() {
        assert!(VlcPreparser::new(VlcPreparserCfg {
            types: 0,
            ..Default::default()
        })
        .is_err());
        assert!(VlcPreparser::new(VlcPreparserCfg {
            timeout: -1,
            ..Default::default()
        })
        .is_err());

        let (started_tx, started_rx) = mpsc::channel();
        let preparser = VlcPreparser::with_backend(
            VlcPreparserCfg {
                types: VLC_PREPARSER_TYPE_PARSE,
                max_parser_threads: 1,
                max_thumbnailer_threads: 0,
                timeout: VLC_TICK_INVALID,
                external_process: false,
            },
            Arc::new(BlockingParseBackend {
                started_tx: Mutex::new(started_tx),
            }),
        )
        .expect("preparser init");

        let item = InputItem::new("file:///media/live.ts", "live.ts");
        let (ended_tx, ended_rx) = mpsc::channel();
        let req = preparser
            .req_new_parse(
                Arc::clone(&item),
                VLC_PREPARSER_TYPE_PARSE,
                Arc::new(TestParserCbs {
                    tx: Mutex::new(ended_tx),
                }),
            )
            .expect("req_new_parse");

        preparser.submit(&req).expect("submit");
        started_rx
            .recv_timeout(Duration::from_millis(500))
            .expect("parse started");

        let affected = preparser.cancel(Some(&req));
        assert_eq!(affected, 1);

        let (_id, status, preparsed) = ended_rx
            .recv_timeout(Duration::from_millis(500))
            .expect("ended callback");
        assert_eq!(status, PreparserStatus::Interrupted);
        assert!(!preparsed);
        preparser.delete();
        assert!(req.release());
    }
}
