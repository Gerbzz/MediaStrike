//! Pure-Rust port of `videolan/vlc` `lib/downloader.c` (LibVLC Downloader API).
//!
//! Upstream source: `videolan/vlc/lib/downloader.c` (and `include/vlc/libvlc_downloader.h`)
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GPL-2.0-or-later.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN (upstream C implementation).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Internal chunk read buffer size (`#define BUFFER_SIZE 65536`).
pub const BUFFER_SIZE: usize = 65_536;

/// Sentinel return value from `on_buffer` callback to signal a download error
/// (`LIBVLC_DOWNLOADER_CB_ERROR`).
pub const LIBVLC_DOWNLOADER_CB_ERROR: isize = -1;

/// Sentinel return value from `on_buffer` callback to cancel the download
/// (`LIBVLC_DOWNLOADER_CB_CANCEL`).
pub const LIBVLC_DOWNLOADER_CB_CANCEL: isize = -2;

/// Downloader status (`libvlc_downloader_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDownloaderStatus {
    /// Download pending (`libvlc_downloader_status_pending`).
    #[default]
    Pending,
    /// Active download in progress, not paused (`libvlc_downloader_status_running`).
    Running,
    /// Download paused (`libvlc_downloader_status_paused`).
    Paused,
    /// Download finished (`libvlc_downloader_status_finished`).
    Finished,
    /// Download cancelled (`libvlc_downloader_status_cancelled`).
    Cancelled,
    /// Download error occurred (`libvlc_downloader_status_error`).
    Error,
}

impl LibvlcDownloaderStatus {
    /// Returns `true` if the status is terminal (`Finished`, `Cancelled`, or `Error`).
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Finished | Self::Cancelled | Self::Error)
    }
}

/// Parser completion outcome (`libvlc_parser_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcParserStatus {
    /// The parsing failed (`libvlc_parser_status_failed`).
    Failed,
    /// The parsing timed out (`libvlc_parser_status_timeout`).
    Timeout,
    /// The parsing was cancelled (`libvlc_parser_status_cancelled`).
    Cancelled,
    /// The parsing completed successfully (`libvlc_parser_status_done`).
    Done,
}

/// Media type classification (`libvlc_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcMediaType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Stream,
    Playlist,
}

/// Media slave type (`libvlc_media_slave_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcMediaSlaveType {
    Subtitle,
    Audio,
}

/// Attached media slave descriptor (`libvlc_media_slave_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaSlave {
    pub uri: String,
    pub slave_type: LibvlcMediaSlaveType,
    pub priority: u32,
}

/// Pure-Rust representation of `libvlc_media_t` for the downloader/parser subsystem.
#[derive(Debug, Clone, Default)]
pub struct LibvlcMedia {
    pub mrl: String,
    pub media_type: LibvlcMediaType,
    pub subitems: Vec<Arc<LibvlcMedia>>,
    pub slaves: Vec<LibvlcMediaSlave>,
}

impl LibvlcMedia {
    pub fn new(mrl: impl Into<String>, media_type: LibvlcMediaType) -> Self {
        Self {
            mrl: mrl.into(),
            media_type,
            subitems: Vec::new(),
            slaves: Vec::new(),
        }
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub fn media_type(&self) -> LibvlcMediaType {
        self.media_type
    }

    pub fn subitems(&self) -> &[Arc<LibvlcMedia>] {
        &self.subitems
    }

    pub fn slaves(&self) -> &[LibvlcMediaSlave] {
        &self.slaves
    }
}

/// Result of a partial stream read (`vlc_stream_ReadPartial`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamRead {
    /// Read `n` bytes (`n > 0`).
    Bytes(usize),
    /// End of stream (`0` bytes in C).
    Eof,
    /// Interrupted or transient retry (`< 0` in C, triggers `continue`).
    Retry,
}

/// Cooperative interrupt token (`vlc_interrupt_t`).
#[derive(Debug, Default)]
pub struct VlcInterrupt {
    killed: AtomicBool,
}

impl VlcInterrupt {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            killed: AtomicBool::new(false),
        })
    }

    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Abstraction over a VLC downloadable `stream_t` access.
pub trait DownloadStream: Send {
    /// Equivalent to `vlc_stream_CanDownload`.
    fn can_download(&self) -> bool;

    /// Equivalent to `vlc_stream_GetSize`. Only streams with valid finite size are allowed.
    fn get_size(&mut self) -> VlcResult<u64>;

    /// Equivalent to `vlc_stream_ReadPartial`.
    fn read_partial(&mut self, buf: &mut [u8], interrupt: &VlcInterrupt) -> StreamRead;
}

/// Backend hook for opening MRLs (`vlc_access_NewMRL`) and optionally parsing media.
pub trait DownloaderBackend: Send + Sync {
    /// Open a stream for `mrl` (`vlc_access_NewMRL`).
    fn open_stream(&self, mrl: &str, interrupt: &VlcInterrupt) -> Option<Box<dyn DownloadStream>>;

    /// Parse `media` during the preparse stage (`libvlc_parser_t`).
    /// Default implementation returns `LibvlcParserStatus::Done` unless interrupted.
    fn parse_media(&self, _media: &Arc<LibvlcMedia>, interrupt: &VlcInterrupt) -> LibvlcParserStatus {
        if interrupt.is_killed() {
            LibvlcParserStatus::Cancelled
        } else {
            LibvlcParserStatus::Done
        }
    }
}

/// Default no-op backend returning `None` for unknown network streams.
#[derive(Debug, Default)]
pub struct NullDownloaderBackend;

impl DownloaderBackend for NullDownloaderBackend {
    fn open_stream(&self, _mrl: &str, _interrupt: &VlcInterrupt) -> Option<Box<dyn DownloadStream>> {
        None
    }
}

/// LibVLC instance context (`libvlc_instance_t`) supplying the stream/parser backend.
#[derive(Clone)]
pub struct LibvlcInstance {
    backend: Arc<dyn DownloaderBackend>,
}

impl LibvlcInstance {
    pub fn new(backend: Arc<dyn DownloaderBackend>) -> Arc<Self> {
        Arc::new(Self { backend })
    }

    pub fn null() -> Arc<Self> {
        Self::new(Arc::new(NullDownloaderBackend))
    }

    pub fn backend(&self) -> &Arc<dyn DownloaderBackend> {
        &self.backend
    }
}

/// Downloader configuration (`struct libvlc_downloader_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcDownloaderCfg {
    /// Version of `libvlc_downloader_cfg` (must be `0`).
    pub version: u32,
    /// Maximum number of threads used by the parser internally (`0` for default = 1 thread).
    pub max_parser_threads: u32,
}

/// Downloader request (`libvlc_downloader_request_t`).
#[derive(Debug, Clone)]
pub struct LibvlcDownloaderRequest {
    /// Version of `libvlc_downloader_request_t` (must be `0`).
    pub version: u32,
    /// Media to download.
    pub media: Arc<LibvlcMedia>,
}

impl LibvlcDownloaderRequest {
    pub fn new(media: Arc<LibvlcMedia>) -> Self {
        Self { version: 0, media }
    }
}

/// Callback type for `on_buffer`.
pub type OnBufferCb =
    Arc<dyn Fn(&LibvlcDownloaderTask, &[u8], u64, u64) -> isize + Send + Sync>;

/// Callback type for `on_state_update`.
pub type OnStateUpdateCb =
    Arc<dyn Fn(&LibvlcDownloaderTask, LibvlcDownloaderStatus) + Send + Sync>;

/// Callback type for `on_subitems`.
pub type OnSubitemsCb =
    Arc<dyn Fn(&LibvlcDownloaderTask, &[Arc<LibvlcMedia>]) + Send + Sync>;

/// Callback type for `on_slaves`.
pub type OnSlavesCb =
    Arc<dyn Fn(&LibvlcDownloaderTask, &[LibvlcMediaSlave]) + Send + Sync>;

/// Downloader callbacks (`struct libvlc_downloader_cbs`).
#[derive(Clone)]
pub struct LibvlcDownloaderCbs {
    /// Version of `libvlc_downloader_cbs` (must be `0`).
    pub version: u32,
    /// Mandatory buffer delivery callback.
    pub on_buffer: OnBufferCb,
    /// Mandatory state update callback.
    pub on_state_update: OnStateUpdateCb,
    /// Optional subitems callback.
    pub on_subitems: Option<OnSubitemsCb>,
    /// Optional slaves callback.
    pub on_slaves: Option<OnSlavesCb>,
}

/// Internal parser task (`libvlc_parser_task`).
struct ParserTaskInner {
    id: usize,
    media: Arc<LibvlcMedia>,
    interrupt: Arc<VlcInterrupt>,
    on_parsed: Mutex<Option<Box<dyn FnOnce(LibvlcParserStatus) + Send>>>,
    cancelled: AtomicBool,
    finished: AtomicBool,
}

struct ParserQueueState {
    queue: VecDeque<Arc<ParserTaskInner>>,
    active: Vec<Arc<ParserTaskInner>>,
    shutting_down: bool,
}

/// Internal thread-pooled parser (`libvlc_parser_t`).
struct LibvlcParser {
    state: Arc<(Mutex<ParserQueueState>, Condvar)>,
    workers: Mutex<Vec<JoinHandle<()>>>,
    next_id: AtomicUsize,
}

impl LibvlcParser {
    fn new(inst: Arc<LibvlcInstance>, max_parser_threads: u32) -> Arc<Self> {
        let thread_count = if max_parser_threads == 0 {
            1
        } else {
            max_parser_threads as usize
        };
        let state = Arc::new((
            Mutex::new(ParserQueueState {
                queue: VecDeque::new(),
                active: Vec::new(),
                shutting_down: false,
            }),
            Condvar::new(),
        ));
        let mut workers = Vec::with_capacity(thread_count);
        for idx in 0..thread_count {
            let shared = Arc::clone(&state);
            let inst_ref = Arc::clone(&inst);
            if let Ok(handle) = thread::Builder::new()
                .name(format!("vlc-parser-{idx}"))
                .spawn(move || Self::worker_loop(shared, inst_ref))
            {
                workers.push(handle);
            }
        }
        Arc::new(Self {
            state,
            workers: Mutex::new(workers),
            next_id: AtomicUsize::new(1),
        })
    }

    fn worker_loop(
        shared: Arc<(Mutex<ParserQueueState>, Condvar)>,
        inst: Arc<LibvlcInstance>,
    ) {
        let (lock, cond) = &*shared;
        loop {
            let task = {
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                loop {
                    if let Some(t) = guard.queue.pop_front() {
                        guard.active.push(Arc::clone(&t));
                        break Some(t);
                    }
                    if guard.shutting_down {
                        break None;
                    }
                    guard = match cond.wait(guard) {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                }
            };

            let Some(task) = task else {
                return;
            };

            let status = if task.cancelled.load(Ordering::SeqCst) || task.interrupt.is_killed() {
                LibvlcParserStatus::Cancelled
            } else {
                inst.backend().parse_media(&task.media, &task.interrupt)
            };

            let final_status = if task.cancelled.load(Ordering::SeqCst) {
                LibvlcParserStatus::Cancelled
            } else {
                status
            };

            let cb = {
                let mut cb_guard = match task.on_parsed.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                cb_guard.take()
            };
            if let Some(on_parsed) = cb {
                on_parsed(final_status);
            }

            task.finished.store(true, Ordering::SeqCst);
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.active.retain(|t| t.id != task.id);
        }
    }

    fn new_parse_task<F>(&self, media: Arc<LibvlcMedia>, on_parsed: F) -> Arc<ParserTaskInner>
    where
        F: FnOnce(LibvlcParserStatus) + Send + 'static,
    {
        Arc::new(ParserTaskInner {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            media,
            interrupt: VlcInterrupt::new(),
            on_parsed: Mutex::new(Some(Box::new(on_parsed))),
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        })
    }

    fn submit(&self, task: Arc<ParserTaskInner>) -> Result<(), ()> {
        let (lock, cond) = &*self.state;
        let mut guard = match lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.shutting_down {
            return Err(());
        }
        guard.queue.push_back(task);
        cond.notify_one();
        Ok(())
    }

    fn cancel_request(&self, target: Option<&Arc<ParserTaskInner>>) -> usize {
        let (lock, cond) = &*self.state;
        let mut to_notify = Vec::new();
        let mut cancelled_count = 0;

        {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };

            if let Some(t) = target {
                if let Some(pos) = guard.queue.iter().position(|q| q.id == t.id) {
                    if let Some(removed) = guard.queue.remove(pos) {
                        removed.cancelled.store(true, Ordering::SeqCst);
                        removed.interrupt.kill();
                        cancelled_count += 1;
                        to_notify.push(removed);
                    }
                } else if let Some(active) = guard.active.iter().find(|a| a.id == t.id) {
                    if !active.finished.load(Ordering::SeqCst)
                        && !active.cancelled.swap(true, Ordering::SeqCst)
                    {
                        active.interrupt.kill();
                        cancelled_count += 1;
                    }
                }
            } else {
                while let Some(removed) = guard.queue.pop_front() {
                    removed.cancelled.store(true, Ordering::SeqCst);
                    removed.interrupt.kill();
                    cancelled_count += 1;
                    to_notify.push(removed);
                }
                for active in &guard.active {
                    if !active.finished.load(Ordering::SeqCst)
                        && !active.cancelled.swap(true, Ordering::SeqCst)
                    {
                        active.interrupt.kill();
                        cancelled_count += 1;
                    }
                }
            }
            cond.notify_all();
        }

        for task in to_notify {
            let cb = {
                let mut cb_guard = match task.on_parsed.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                cb_guard.take()
            };
            if let Some(on_parsed) = cb {
                on_parsed(LibvlcParserStatus::Cancelled);
            }
            task.finished.store(true, Ordering::SeqCst);
        }

        cancelled_count
    }

    fn destroy(&self) {
        self.cancel_request(None);
        {
            let (lock, cond) = &*self.state;
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.shutting_down = true;
            cond.notify_all();
        }
        let handles = {
            let mut workers = match self.workers.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            std::mem::take(&mut *workers)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

/// Tracking node for a spawned downloader worker thread (`struct libvlc_downloader_thread`).
struct DownloaderThreadEntry {
    terminated: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

struct TaskMutableState {
    status: LibvlcDownloaderStatus,
    pause_requested: bool,
    interrupted: bool,
    submitted: bool,
}

struct DownloaderTaskInner {
    id: usize,
    downloader: Weak<DownloaderInner>,
    media: Arc<LibvlcMedia>,
    cbs: LibvlcDownloaderCbs,
    interrupt: Arc<VlcInterrupt>,
    interrupt_cond: Condvar,
    parser_task: Mutex<Option<Arc<ParserTaskInner>>>,
    state: Mutex<TaskMutableState>,
}

struct DownloaderLists {
    submitted_tasks: Vec<Arc<DownloaderTaskInner>>,
    threads: Vec<DownloaderThreadEntry>,
}

struct DownloaderInner {
    libvlc: Arc<LibvlcInstance>,
    parser: Arc<LibvlcParser>,
    lock: Mutex<DownloaderLists>,
    next_task_id: AtomicUsize,
}

/// Opaque handle of a downloader instance (`libvlc_downloader_t`).
pub struct LibvlcDownloader {
    inner: Arc<DownloaderInner>,
    destroyed: AtomicBool,
}

/// Opaque handle of a downloader task (`libvlc_downloader_task`).
#[derive(Clone)]
pub struct LibvlcDownloaderTask {
    inner: Arc<DownloaderTaskInner>,
}

impl LibvlcDownloaderTask {
    fn from_inner(inner: Arc<DownloaderTaskInner>) -> Self {
        Self { inner }
    }

    /// Get the media associated with this task (`libvlc_downloader_task_get_media`).
    pub fn media(&self) -> &Arc<LibvlcMedia> {
        &self.inner.media
    }

    /// Read the current downloader task status.
    pub fn status(&self) -> LibvlcDownloaderStatus {
        let guard = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.status
    }
}

/// Interrupt a running or pending downloader task (`DownloaderTaskInterruptLocked`).
fn downloader_task_interrupt_locked(task: &DownloaderTaskInner) {
    let mut state = match task.state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    state.interrupted = true;
    task.interrupt.kill();
    task.interrupt_cond.notify_one();
}

/// Report downloader state transitions (`libvlc_downloader_task_ReportStateLocked`).
///
/// Only invokes `on_state_update` when the status actually changes.
fn report_state_locked(
    task_arc: &Arc<DownloaderTaskInner>,
    mut new_status: LibvlcDownloaderStatus,
) {
    let status_changed = {
        let mut state = match task_arc.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if state.interrupted {
            new_status = LibvlcDownloaderStatus::Cancelled;
        }
        if state.status != new_status {
            state.status = new_status;
            true
        } else {
            false
        }
    };

    if status_changed {
        let handle = LibvlcDownloaderTask::from_inner(Arc::clone(task_arc));
        (task_arc.cbs.on_state_update)(&handle, new_status);
    }
}

fn remove_submitted_task(lists: &mut DownloaderLists, task_id: usize) {
    lists.submitted_tasks.retain(|t| t.id != task_id);
}

/// Notify `on_subitems` callback if the media has subitems (`notify_subitems`).
fn notify_subitems(task_arc: &Arc<DownloaderTaskInner>) {
    let Some(cb) = &task_arc.cbs.on_subitems else {
        return;
    };
    let subitems = task_arc.media.subitems();
    if !subitems.is_empty() {
        let handle = LibvlcDownloaderTask::from_inner(Arc::clone(task_arc));
        cb(&handle, subitems);
    }
}

/// Notify `on_slaves` callback if the media has slaves (`notify_slaves`).
fn notify_slaves(task_arc: &Arc<DownloaderTaskInner>) {
    let Some(cb) = &task_arc.cbs.on_slaves else {
        return;
    };
    let slaves = task_arc.media.slaves();
    if !slaves.is_empty() {
        let handle = LibvlcDownloaderTask::from_inner(Arc::clone(task_arc));
        cb(&handle, slaves);
    }
}

/// Main download worker thread (`downloaderThread`).
fn downloader_thread(
    task_arc: Arc<DownloaderTaskInner>,
    downloader: Arc<DownloaderInner>,
    terminated_flag: Arc<AtomicBool>,
) {
    let mut final_status = LibvlcDownloaderStatus::Error;
    let mut stream = downloader
        .libvlc
        .backend()
        .open_stream(task_arc.media.mrl(), &task_arc.interrupt);

    'download: {
        let Some(ref mut s) = stream else {
            break 'download;
        };
        if !s.can_download() {
            break 'download;
        }
        let Ok(mut stream_size) = s.get_size() else {
            break 'download;
        };

        let mut buf = vec![0u8; BUFFER_SIZE];
        let mut total_read: u64 = 0;
        let mut buf_len: usize = 0;
        let mut consumed_offset: usize = 0;
        final_status = LibvlcDownloaderStatus::Cancelled;

        loop {
            let mut lists = match downloader.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };

            let (is_interrupted, is_paused) = {
                let st = match task_arc.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                (st.interrupted, st.pause_requested)
            };

            if is_interrupted {
                report_state_locked(&task_arc, final_status);
                remove_submitted_task(&mut lists, task_arc.id);
                terminated_flag.store(true, Ordering::Release);
                return;
            }

            if is_paused {
                report_state_locked(&task_arc, LibvlcDownloaderStatus::Paused);
                drop(lists);
                // Wait on task's interrupt_cond using task's state mutex for pause/resume or cancel
                let mut st = match task_arc.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                while st.pause_requested && !st.interrupted {
                    st = match task_arc.interrupt_cond.wait(st) {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                }
                continue;
            }

            report_state_locked(&task_arc, LibvlcDownloaderStatus::Running);

            // Fetch next chunk only when the previous one is fully drained
            if consumed_offset == buf_len {
                drop(lists);

                match s.read_partial(&mut buf, &task_arc.interrupt) {
                    StreamRead::Retry => continue,
                    StreamRead::Eof => {
                        let mut lists = match downloader.lock.lock() {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        let interrupted = {
                            let st = match task_arc.state.lock() {
                                Ok(g) => g,
                                Err(poisoned) => poisoned.into_inner(),
                            };
                            st.interrupted
                        };
                        if !interrupted {
                            final_status = LibvlcDownloaderStatus::Finished;
                        }
                        report_state_locked(&task_arc, final_status);
                        remove_submitted_task(&mut lists, task_arc.id);
                        terminated_flag.store(true, Ordering::Release);
                        return;
                    }
                    StreamRead::Bytes(read) => {
                        lists = match downloader.lock.lock() {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };

                        let (interrupted, paused) = {
                            let st = match task_arc.state.lock() {
                                Ok(g) => g,
                                Err(poisoned) => poisoned.into_inner(),
                            };
                            (st.interrupted, st.pause_requested)
                        };

                        if interrupted {
                            report_state_locked(&task_arc, final_status);
                            remove_submitted_task(&mut lists, task_arc.id);
                            terminated_flag.store(true, Ordering::Release);
                            return;
                        }

                        buf_len = read;
                        consumed_offset = 0;
                        total_read += read as u64;

                        // Update size in case it changed; a valid size is required throughout
                        match s.get_size() {
                            Ok(new_size) => stream_size = new_size,
                            Err(_) => {
                                final_status = LibvlcDownloaderStatus::Error;
                                report_state_locked(&task_arc, final_status);
                                remove_submitted_task(&mut lists, task_arc.id);
                                terminated_flag.store(true, Ordering::Release);
                                return;
                            }
                        }

                        // If user requested pause during blocking read, keep buffered data and pause
                        if paused {
                            continue;
                        }
                    }
                }
            }

            // Deliver residual chunk (either newly read or left over after a partial read)
            let chunk = &buf[consumed_offset..buf_len];
            let remaining = buf_len - consumed_offset;
            let handle = LibvlcDownloaderTask::from_inner(Arc::clone(&task_arc));
            let consumed = (task_arc.cbs.on_buffer)(&handle, chunk, total_read, stream_size);

            if consumed == LIBVLC_DOWNLOADER_CB_CANCEL {
                report_state_locked(&task_arc, final_status);
                remove_submitted_task(&mut lists, task_arc.id);
                terminated_flag.store(true, Ordering::Release);
                return;
            }

            if consumed < 0 || (consumed as usize) > remaining {
                final_status = LibvlcDownloaderStatus::Error;
                report_state_locked(&task_arc, final_status);
                remove_submitted_task(&mut lists, task_arc.id);
                terminated_flag.store(true, Ordering::Release);
                return;
            }

            let consumed_usize = consumed as usize;
            consumed_offset += consumed_usize;

            // Partial read: auto-pause as backpressure
            if consumed_usize < remaining {
                let mut st = match task_arc.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                st.pause_requested = true;
            }
        }
    }

    // `cleanup` path before loop entry
    let mut lists = match downloader.lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    report_state_locked(&task_arc, final_status);
    remove_submitted_task(&mut lists, task_arc.id);
    terminated_flag.store(true, Ordering::Release);
}

/// Parser completion callback (`parse_ended`).
fn parse_ended(task_arc: Arc<DownloaderTaskInner>, parser_status: LibvlcParserStatus) {
    let Some(downloader) = task_arc.downloader.upgrade() else {
        return;
    };

    let mut downloader_status = LibvlcDownloaderStatus::Error;

    'spawn: {
        if parser_status == LibvlcParserStatus::Cancelled {
            downloader_status = LibvlcDownloaderStatus::Cancelled;
            break 'spawn;
        }
        if parser_status != LibvlcParserStatus::Done {
            break 'spawn;
        }

        notify_subitems(&task_arc);
        notify_slaves(&task_arc);

        if task_arc.media.media_type() != LibvlcMediaType::File {
            break 'spawn;
        }

        let mut lists = match downloader.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let interrupted = {
            let st = match task_arc.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            st.interrupted
        };
        if interrupted {
            report_state_locked(&task_arc, downloader_status);
            remove_submitted_task(&mut lists, task_arc.id);
            return;
        }

        let terminated_flag = Arc::new(AtomicBool::new(false));
        let task_clone = Arc::clone(&task_arc);
        let dl_clone = Arc::clone(&downloader);
        let term_clone = Arc::clone(&terminated_flag);

        match thread::Builder::new()
            .name("downloader".to_string())
            .spawn(move || downloader_thread(task_clone, dl_clone, term_clone))
        {
            Ok(handle) => {
                lists.threads.push(DownloaderThreadEntry {
                    terminated: terminated_flag,
                    handle: Some(handle),
                });
                return;
            }
            Err(_) => {
                report_state_locked(&task_arc, downloader_status);
                remove_submitted_task(&mut lists, task_arc.id);
                return;
            }
        }
    }

    // `cleanup` path when parsing fails/cancelled or media is not a file
    let mut lists = match downloader.lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    report_state_locked(&task_arc, downloader_status);
    remove_submitted_task(&mut lists, task_arc.id);
}

impl LibvlcDownloader {
    /// Create a downloader instance (`libvlc_downloader_new`).
    pub fn new(inst: Arc<LibvlcInstance>, cfg: &LibvlcDownloaderCfg) -> VlcResult<Self> {
        if cfg.version > 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_downloader_cfg version: {}",
                cfg.version
            )));
        }

        let parser = LibvlcParser::new(Arc::clone(&inst), cfg.max_parser_threads);
        Ok(Self {
            inner: Arc::new(DownloaderInner {
                libvlc: inst,
                parser,
                lock: Mutex::new(DownloaderLists {
                    submitted_tasks: Vec::new(),
                    threads: Vec::new(),
                }),
                next_task_id: AtomicUsize::new(1),
            }),
            destroyed: AtomicBool::new(false),
        })
    }

    /// Create a media download task (`libvlc_downloader_task_new`).
    pub fn task_new(
        &self,
        req: &LibvlcDownloaderRequest,
        cbs: LibvlcDownloaderCbs,
    ) -> VlcResult<LibvlcDownloaderTask> {
        if req.version > 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_downloader_request_t version: {}",
                req.version
            )));
        }
        if cbs.version > 0 {
            return Err(VlcError::InvalidArg(format!(
                "unsupported libvlc_downloader_cbs version: {}",
                cbs.version
            )));
        }

        let task_arc = Arc::new(DownloaderTaskInner {
            id: self.inner.next_task_id.fetch_add(1, Ordering::Relaxed),
            downloader: Arc::downgrade(&self.inner),
            media: Arc::clone(&req.media),
            cbs,
            interrupt: VlcInterrupt::new(),
            interrupt_cond: Condvar::new(),
            parser_task: Mutex::new(None),
            state: Mutex::new(TaskMutableState {
                status: LibvlcDownloaderStatus::Pending,
                pause_requested: false,
                interrupted: false,
                submitted: false,
            }),
        });

        let weak_task = Arc::downgrade(&task_arc);
        let parser_task = self.inner.parser.new_parse_task(
            Arc::clone(&req.media),
            move |parser_status| {
                if let Some(strong_task) = weak_task.upgrade() {
                    parse_ended(strong_task, parser_status);
                }
            },
        );
        {
            let mut pt_guard = match task_arc.parser_task.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            *pt_guard = Some(parser_task);
        }

        Ok(LibvlcDownloaderTask::from_inner(task_arc))
    }

    /// Submit a task for downloading (`libvlc_downloader_submit`).
    pub fn submit(&self, task: &LibvlcDownloaderTask) -> VlcResult<()> {
        if self.destroyed.load(Ordering::Acquire) {
            return Err(VlcError::Generic("downloader already destroyed".to_string()));
        }

        {
            let mut st = match task.inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if st.submitted {
                return Err(VlcError::InvalidArg("task already submitted".to_string()));
            }
            st.submitted = true;
        }

        // Append task to submitted_tasks and reap terminated threads outside lock
        let finished_handles: Vec<JoinHandle<()>> = {
            let mut lists = match self.inner.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            lists.submitted_tasks.push(Arc::clone(&task.inner));

            let mut reaped = Vec::new();
            let mut remaining = Vec::with_capacity(lists.threads.len());
            for mut entry in lists.threads.drain(..) {
                if entry.terminated.load(Ordering::Acquire) {
                    if let Some(h) = entry.handle.take() {
                        reaped.push(h);
                    }
                } else {
                    remaining.push(entry);
                }
            }
            lists.threads = remaining;
            reaped
        };

        for handle in finished_handles {
            let _ = handle.join();
        }

        let parser_task = {
            let pt_guard = match task.inner.parser_task.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            pt_guard.clone()
        };

        let submit_ok = match parser_task {
            Some(pt) => self.inner.parser.submit(pt).is_ok(),
            None => false,
        };

        if !submit_ok {
            {
                let mut lists = match self.inner.lock.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                remove_submitted_task(&mut lists, task.inner.id);
            }
            let mut st = match task.inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            st.submitted = false;
            return Err(VlcError::Generic("failed to submit parser task".to_string()));
        }

        Ok(())
    }

    /// Cancel an ongoing download or all submitted downloads (`libvlc_downloader_cancel`).
    pub fn cancel(&self, task: Option<&LibvlcDownloaderTask>) -> usize {
        let mut cancelled: usize = 0;

        {
            let lists = match self.inner.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };

            for task_itr in &lists.submitted_tasks {
                if let Some(target) = task {
                    if task_itr.id != target.inner.id {
                        continue;
                    }
                }
                cancelled += 1;
                downloader_task_interrupt_locked(task_itr);

                if task.is_some() {
                    break;
                }
            }
        }

        if let Some(target) = task {
            let pt = {
                let guard = match target.inner.parser_task.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.clone()
            };
            if let Some(ref parser_task) = pt {
                self.inner.parser.cancel_request(Some(parser_task));
            }
        } else {
            self.inner.parser.cancel_request(None);
        }

        cancelled
    }

    /// Pause or resume a download task (`libvlc_downloader_set_pause`).
    pub fn set_pause(&self, task: &LibvlcDownloaderTask, paused: bool) {
        let _lists = match self.inner.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut st = match task.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        st.pause_requested = paused;
        if !paused {
            task.inner.interrupt_cond.notify_one();
        }
    }

    /// Destroy the downloader, cancelling active tasks and joining all threads
    /// (`libvlc_downloader_destroy`).
    pub fn destroy(&self) {
        if self.destroyed.swap(true, Ordering::AcqRel) {
            return;
        }
        self.cancel(None);

        // Drain the parser: waits for all in-flight parse_ended callbacks to complete.
        self.inner.parser.destroy();

        let remaining_handles: Vec<JoinHandle<()>> = {
            let mut lists = match self.inner.lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            lists
                .threads
                .drain(..)
                .filter_map(|mut entry| entry.handle.take())
                .collect()
        };

        for handle in remaining_handles {
            let _ = handle.join();
        }

        let lists = match self.inner.lock.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        debug_assert!(lists.submitted_tasks.is_empty());
        debug_assert!(lists.threads.is_empty());
    }
}

impl Drop for LibvlcDownloader {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// C-style API wrapper for `libvlc_downloader_new`.
pub fn libvlc_downloader_new(
    inst: Arc<LibvlcInstance>,
    cfg: &LibvlcDownloaderCfg,
) -> VlcResult<LibvlcDownloader> {
    LibvlcDownloader::new(inst, cfg)
}

/// C-style API wrapper for `libvlc_downloader_task_new`.
pub fn libvlc_downloader_task_new(
    downloader: &LibvlcDownloader,
    req: &LibvlcDownloaderRequest,
    cbs: LibvlcDownloaderCbs,
) -> VlcResult<LibvlcDownloaderTask> {
    downloader.task_new(req, cbs)
}

/// C-style API wrapper for `libvlc_downloader_submit`.
pub fn libvlc_downloader_submit(
    downloader: &LibvlcDownloader,
    task: &LibvlcDownloaderTask,
) -> VlcResult<()> {
    downloader.submit(task)
}

/// C-style API wrapper for `libvlc_downloader_cancel`.
pub fn libvlc_downloader_cancel(
    downloader: &LibvlcDownloader,
    task: Option<&LibvlcDownloaderTask>,
) -> usize {
    downloader.cancel(task)
}

/// C-style API wrapper for `libvlc_downloader_set_pause`.
pub fn libvlc_downloader_set_pause(
    downloader: &LibvlcDownloader,
    task: &LibvlcDownloaderTask,
    paused: bool,
) {
    downloader.set_pause(task, paused);
}

/// C-style API wrapper for `libvlc_downloader_destroy`.
pub fn libvlc_downloader_destroy(downloader: LibvlcDownloader) {
    downloader.destroy();
}

/// C-style API wrapper for `libvlc_downloader_task_get_media`.
pub fn libvlc_downloader_task_get_media(task: &LibvlcDownloaderTask) -> &Arc<LibvlcMedia> {
    task.media()
}

/// C-style API wrapper for `libvlc_downloader_task_release`.
pub fn libvlc_downloader_task_release(task: LibvlcDownloaderTask) {
    drop(task);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct MemoryStream {
        data: Vec<u8>,
        pos: usize,
        chunk_limit: usize,
        can_download: bool,
        valid_size: bool,
    }

    impl MemoryStream {
        fn new(data: Vec<u8>, chunk_limit: usize) -> Self {
            Self {
                data,
                pos: 0,
                chunk_limit,
                can_download: true,
                valid_size: true,
            }
        }
    }

    impl DownloadStream for MemoryStream {
        fn can_download(&self) -> bool {
            self.can_download
        }

        fn get_size(&mut self) -> VlcResult<u64> {
            if self.valid_size {
                Ok(self.data.len() as u64)
            } else {
                Err(VlcError::Generic("unknown stream size".to_string()))
            }
        }

        fn read_partial(&mut self, buf: &mut [u8], interrupt: &VlcInterrupt) -> StreamRead {
            if interrupt.is_killed() {
                return StreamRead::Retry;
            }
            if self.pos >= self.data.len() {
                return StreamRead::Eof;
            }
            let remaining = self.data.len() - self.pos;
            let to_copy = remaining.min(buf.len()).min(self.chunk_limit);
            buf[..to_copy].copy_from_slice(&self.data[self.pos..self.pos + to_copy]);
            self.pos += to_copy;
            StreamRead::Bytes(to_copy)
        }
    }

    struct MockBackend {
        payload: Vec<u8>,
        chunk_limit: usize,
    }

    impl DownloaderBackend for MockBackend {
        fn open_stream(
            &self,
            mrl: &str,
            _interrupt: &VlcInterrupt,
        ) -> Option<Box<dyn DownloadStream>> {
            if mrl == "https://example.invalid/file.bin" {
                Some(Box::new(MemoryStream::new(
                    self.payload.clone(),
                    self.chunk_limit,
                )))
            } else {
                None
            }
        }
    }

    #[test]
    fn constants_and_version_validation() {
        assert_eq!(BUFFER_SIZE, 65_536);
        assert_eq!(LIBVLC_DOWNLOADER_CB_ERROR, -1);
        assert_eq!(LIBVLC_DOWNLOADER_CB_CANCEL, -2);
        assert!(!LibvlcDownloaderStatus::Pending.is_terminal());
        assert!(!LibvlcDownloaderStatus::Running.is_terminal());
        assert!(!LibvlcDownloaderStatus::Paused.is_terminal());
        assert!(LibvlcDownloaderStatus::Finished.is_terminal());
        assert!(LibvlcDownloaderStatus::Cancelled.is_terminal());
        assert!(LibvlcDownloaderStatus::Error.is_terminal());

        let inst = LibvlcInstance::null();
        let bad_cfg = LibvlcDownloaderCfg {
            version: 1,
            max_parser_threads: 0,
        };
        assert!(libvlc_downloader_new(Arc::clone(&inst), &bad_cfg).is_err());

        let ok_cfg = LibvlcDownloaderCfg::default();
        let dl = libvlc_downloader_new(inst, &ok_cfg).expect("valid cfg should succeed");
        let media = Arc::new(LibvlcMedia::new(
            "https://example.invalid/file.bin",
            LibvlcMediaType::File,
        ));
        let bad_req = LibvlcDownloaderRequest {
            version: 1,
            media,
        };
        let cbs = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(|_, buf, _, _| buf.len() as isize),
            on_state_update: Arc::new(|_, _| {}),
            on_subitems: None,
            on_slaves: None,
        };
        assert!(libvlc_downloader_task_new(&dl, &bad_req, cbs).is_err());
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn full_multichunk_download_with_subitems_and_slaves() {
        let payload: Vec<u8> = (0..(BUFFER_SIZE + 1337)).map(|i| (i % 251) as u8).collect();
        let backend = Arc::new(MockBackend {
            payload: payload.clone(),
            chunk_limit: 20_000,
        });
        let inst = LibvlcInstance::new(backend);
        let dl = libvlc_downloader_new(inst, &LibvlcDownloaderCfg::default()).unwrap();

        let mut media = LibvlcMedia::new(
            "https://example.invalid/file.bin",
            LibvlcMediaType::File,
        );
        media.subitems.push(Arc::new(LibvlcMedia::new(
            "https://example.invalid/sub1",
            LibvlcMediaType::File,
        )));
        media.slaves.push(LibvlcMediaSlave {
            uri: "https://example.invalid/sub.srt".to_string(),
            slave_type: LibvlcMediaSlaveType::Subtitle,
            priority: 2,
        });
        let media = Arc::new(media);

        let received = Arc::new(Mutex::new(Vec::<u8>::new()));
        let statuses = Arc::new(Mutex::new(Vec::<LibvlcDownloaderStatus>::new()));
        let subitem_count = Arc::new(AtomicUsize::new(0));
        let slave_count = Arc::new(AtomicUsize::new(0));
        let (done_tx, done_rx) = mpsc::channel();

        let rec_c = Arc::clone(&received);
        let st_c = Arc::clone(&statuses);
        let sub_c = Arc::clone(&subitem_count);
        let sl_c = Arc::clone(&slave_count);

        let cbs = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(move |task, buf, pos, total| {
                assert_eq!(total as usize, BUFFER_SIZE + 1337);
                assert!(pos <= total);
                assert_eq!(
                    libvlc_downloader_task_get_media(task).mrl(),
                    "https://example.invalid/file.bin"
                );
                rec_c.lock().unwrap().extend_from_slice(buf);
                buf.len() as isize
            }),
            on_state_update: Arc::new(move |_, status| {
                st_c.lock().unwrap().push(status);
                if status.is_terminal() {
                    let _ = done_tx.send(status);
                }
            }),
            on_subitems: Some(Arc::new(move |_, items| {
                sub_c.store(items.len(), Ordering::SeqCst);
            })),
            on_slaves: Some(Arc::new(move |_, slaves| {
                sl_c.store(slaves.len(), Ordering::SeqCst);
            })),
        };

        let task =
            libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        libvlc_downloader_submit(&dl, &task).unwrap();
        // Re-submitting an already-submitted task must fail
        assert!(libvlc_downloader_submit(&dl, &task).is_err());

        let terminal = done_rx.recv().unwrap();
        assert_eq!(terminal, LibvlcDownloaderStatus::Finished);
        assert_eq!(*received.lock().unwrap(), payload);
        assert_eq!(subitem_count.load(Ordering::SeqCst), 1);
        assert_eq!(slave_count.load(Ordering::SeqCst), 1);
        assert_eq!(
            *statuses.lock().unwrap(),
            vec![
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Finished,
            ]
        );

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn partial_read_triggers_backpressure_pause_and_resume() {
        let payload: Vec<u8> = (0..1024).map(|i| (i & 0xff) as u8).collect();
        let backend = Arc::new(MockBackend {
            payload: payload.clone(),
            chunk_limit: 512,
        });
        let inst = LibvlcInstance::new(backend);
        let dl = libvlc_downloader_new(inst, &LibvlcDownloaderCfg::default()).unwrap();
        let media = Arc::new(LibvlcMedia::new(
            "https://example.invalid/file.bin",
            LibvlcMediaType::File,
        ));

        let received = Arc::new(Mutex::new(Vec::<u8>::new()));
        let first_partial = Arc::new(AtomicBool::new(true));
        let (paused_tx, paused_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();

        let rec_c = Arc::clone(&received);
        let fp_c = Arc::clone(&first_partial);

        let cbs = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(move |_, buf, _, _| {
                if fp_c.swap(false, Ordering::SeqCst) {
                    // Consume only half the chunk to trigger auto-pause backpressure
                    let take = buf.len() / 2;
                    rec_c.lock().unwrap().extend_from_slice(&buf[..take]);
                    take as isize
                } else {
                    rec_c.lock().unwrap().extend_from_slice(buf);
                    buf.len() as isize
                }
            }),
            on_state_update: Arc::new(move |_, status| match status {
                LibvlcDownloaderStatus::Paused => {
                    let _ = paused_tx.send(());
                }
                s if s.is_terminal() => {
                    let _ = done_tx.send(s);
                }
                _ => {}
            }),
            on_subitems: None,
            on_slaves: None,
        };

        let task =
            libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        libvlc_downloader_submit(&dl, &task).unwrap();

        paused_rx.recv().unwrap();
        assert_eq!(task.status(), LibvlcDownloaderStatus::Paused);
        libvlc_downloader_set_pause(&dl, &task, false);

        assert_eq!(done_rx.recv().unwrap(), LibvlcDownloaderStatus::Finished);
        assert_eq!(*received.lock().unwrap(), payload);

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn non_file_media_errors_and_cb_cancel_cancels() {
        let backend = Arc::new(MockBackend {
            payload: vec![1, 2, 3, 4],
            chunk_limit: 4,
        });
        let inst = LibvlcInstance::new(backend);
        let dl = libvlc_downloader_new(inst, &LibvlcDownloaderCfg::default()).unwrap();

        // 1. Directory media fails with Error
        let dir_media = Arc::new(LibvlcMedia::new(
            "https://example.invalid/dir",
            LibvlcMediaType::Directory,
        ));
        let (tx1, rx1) = mpsc::channel();
        let cbs1 = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(|_, buf, _, _| buf.len() as isize),
            on_state_update: Arc::new(move |_, s| {
                if s.is_terminal() {
                    let _ = tx1.send(s);
                }
            }),
            on_subitems: None,
            on_slaves: None,
        };
        let t1 = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(dir_media), cbs1)
            .unwrap();
        libvlc_downloader_submit(&dl, &t1).unwrap();
        assert_eq!(rx1.recv().unwrap(), LibvlcDownloaderStatus::Error);

        // 2. Callback returning LIBVLC_DOWNLOADER_CB_CANCEL produces Cancelled
        let file_media = Arc::new(LibvlcMedia::new(
            "https://example.invalid/file.bin",
            LibvlcMediaType::File,
        ));
        let (tx2, rx2) = mpsc::channel();
        let cbs2 = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(|_, _, _, _| LIBVLC_DOWNLOADER_CB_CANCEL),
            on_state_update: Arc::new(move |_, s| {
                if s.is_terminal() {
                    let _ = tx2.send(s);
                }
            }),
            on_subitems: None,
            on_slaves: None,
        };
        let t2 = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(file_media), cbs2)
            .unwrap();
        libvlc_downloader_submit(&dl, &t2).unwrap();
        assert_eq!(rx2.recv().unwrap(), LibvlcDownloaderStatus::Cancelled);

        libvlc_downloader_task_release(t1);
        libvlc_downloader_task_release(t2);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn paused_task_cancelled_by_downloader_cancel() {
        let backend = Arc::new(MockBackend {
            payload: vec![42; 16],
            chunk_limit: 16,
        });
        let inst = LibvlcInstance::new(backend);
        let dl = libvlc_downloader_new(inst, &LibvlcDownloaderCfg::default()).unwrap();
        let media = Arc::new(LibvlcMedia::new(
            "https://example.invalid/file.bin",
            LibvlcMediaType::File,
        ));

        let (paused_tx, paused_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let cbs = LibvlcDownloaderCbs {
            version: 0,
            on_buffer: Arc::new(|_, buf, _, _| buf.len() as isize),
            on_state_update: Arc::new(move |_, s| match s {
                LibvlcDownloaderStatus::Paused => {
                    let _ = paused_tx.send(());
                }
                s if s.is_terminal() => {
                    let _ = done_tx.send(s);
                }
                _ => {}
            }),
            on_subitems: None,
            on_slaves: None,
        };

        let task =
            libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        // Pause before submit: should report Paused without reading any bytes
        libvlc_downloader_set_pause(&dl, &task, true);
        libvlc_downloader_submit(&dl, &task).unwrap();

        paused_rx.recv().unwrap();
        assert_eq!(libvlc_downloader_cancel(&dl, Some(&task)), 1);
        assert_eq!(done_rx.recv().unwrap(), LibvlcDownloaderStatus::Cancelled);

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }
}
