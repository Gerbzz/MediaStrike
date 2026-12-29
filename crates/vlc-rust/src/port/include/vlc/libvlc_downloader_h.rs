//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_downloader.h` (LibVLC Downloader API).
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_downloader.h` (VideoLAN / VLC 4.0)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module provides a 100% safe, self-contained Rust implementation of the LibVLC
//! downloader state machine, request/configuration structures, callback contracts,
//! backpressure auto-pause semantics, pending-pause parsing behavior, and task lifecycle.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Sentinel return value to signal an error in the download (returned by `on_buffer`).
///
/// Mirrors `LIBVLC_DOWNLOADER_CB_ERROR ((ptrdiff_t)-1)`.
pub const LIBVLC_DOWNLOADER_CB_ERROR: isize = -1;

/// Sentinel return value to cancel the download (returned by `on_buffer`).
///
/// Mirrors `LIBVLC_DOWNLOADER_CB_CANCEL ((ptrdiff_t)-2)`.
pub const LIBVLC_DOWNLOADER_CB_CANCEL: isize = -2;

/// Maximum buffer chunk size delivered per `on_buffer` callback (~64 KB).
pub const LIBVLC_DOWNLOADER_MAX_BUFFER_SIZE: usize = 64 * 1024;

/// Current ABI version for `LibvlcDownloaderCfg`, `LibvlcDownloaderRequest`, and `LibvlcDownloaderCbs`.
pub const LIBVLC_DOWNLOADER_ABI_VERSION: u32 = 0;

/// Protocols supported by the LibVLC downloader (`http(s), ftp, file, nfs, smb, sftp`).
pub const LIBVLC_DOWNLOADER_SUPPORTED_PROTOCOLS: &[&str] =
    &["http", "https", "ftp", "file", "nfs", "smb", "sftp"];

static NEXT_DOWNLOADER_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(1);

/// Downloader status (`libvlc_downloader_status_t`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDownloaderStatus {
    /// Download pending.
    #[default]
    Pending = 0,
    /// Active download in progress (not paused).
    Running = 1,
    /// Download paused.
    Paused = 2,
    /// Download finished.
    Finished = 3,
    /// Download cancelled.
    Cancelled = 4,
    /// Download error occurred.
    Error = 5,
}

impl LibvlcDownloaderStatus {
    /// Returns `true` if the status is terminal (`Finished`, `Cancelled`, or `Error`).
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Finished | Self::Cancelled | Self::Error)
    }

    /// Returns `true` if the status is active/non-terminal (`Pending`, `Running`, or `Paused`).
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Running | Self::Paused)
    }

    /// Human-readable status name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Finished => "finished",
            Self::Cancelled => "cancelled",
            Self::Error => "error",
        }
    }
}

impl fmt::Display for LibvlcDownloaderStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Self-contained LibVLC instance descriptor (`libvlc_instance_t` analogue).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibvlcInstance {
    pub app_name: String,
    pub user_agent: String,
    pub meta: VlcMeta,
}

impl LibvlcInstance {
    pub fn new(app_name: impl Into<String>) -> Self {
        Self {
            app_name: app_name.into(),
            user_agent: String::new(),
            meta: VlcMeta::new(),
        }
    }
}

/// Media type classification (`libvlc_media_type_t` analogue).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDownloaderMediaType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Stream = 4,
    Playlist = 5,
}

/// Media slave track type (`libvlc_media_slave_type_t` analogue).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcDownloaderSlaveType {
    #[default]
    Subtitle = 0,
    Audio = 1,
}

/// Parsed media slave item (`libvlc_media_slave_t` analogue).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcDownloaderMediaSlave {
    pub uri: String,
    pub slave_type: LibvlcDownloaderSlaveType,
    pub priority: u32,
}

/// Self-contained media descriptor (`libvlc_media_t` / `libvlc_media_list_t` analogue).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcDownloaderMedia {
    pub mrl: String,
    pub media_type: LibvlcDownloaderMediaType,
    /// Total finite media size in bytes (`None` indicates unknown/livestream size).
    pub total_size: Option<u64>,
    pub subitems: Vec<LibvlcDownloaderMedia>,
    pub slaves: Vec<LibvlcDownloaderMediaSlave>,
    /// Payload bytes backing the media stream for pure-Rust downloader execution.
    pub data: Vec<u8>,
    pub meta: VlcMeta,
}

impl LibvlcDownloaderMedia {
    /// Creates a finite-size downloadable file media backed by `data`.
    pub fn new_file(mrl: impl Into<String>, data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self {
            mrl: mrl.into(),
            media_type: LibvlcDownloaderMediaType::File,
            total_size: Some(len),
            subitems: Vec::new(),
            slaves: Vec::new(),
            data,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a media descriptor with explicit type and optional finite size.
    pub fn with_type(
        mrl: impl Into<String>,
        media_type: LibvlcDownloaderMediaType,
        total_size: Option<u64>,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            media_type,
            total_size,
            subitems: Vec::new(),
            slaves: Vec::new(),
            data: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Extracts the URI scheme (e.g., `"https"`, `"file"`), if present.
    pub fn scheme(&self) -> Option<&str> {
        let (scheme, _) = self.mrl.split_once("://")?;
        if scheme.is_empty() {
            None
        } else {
            Some(scheme)
        }
    }

    /// Returns `true` if the MRL uses one of `LIBVLC_DOWNLOADER_SUPPORTED_PROTOCOLS`.
    pub fn is_supported_protocol(&self) -> bool {
        let Some(scheme) = self.scheme() else {
            return false;
        };
        LIBVLC_DOWNLOADER_SUPPORTED_PROTOCOLS
            .iter()
            .any(|p| p.eq_ignore_ascii_case(scheme))
    }

    /// Returns `true` if the media satisfies all downloader preconditions:
    /// `File` media type, finite `total_size`, and a supported protocol.
    pub fn is_downloadable(&self) -> bool {
        self.media_type == LibvlcDownloaderMediaType::File
            && self.total_size.is_some()
            && self.is_supported_protocol()
    }
}

/// Downloader request definition (`struct libvlc_downloader_request_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcDownloaderRequest {
    /// Struct version (must be `0`).
    pub version: u32,
    /// Mandatory media to download (`None` is rejected by `libvlc_downloader_task_new`).
    pub media: Option<LibvlcDownloaderMedia>,
}

impl LibvlcDownloaderRequest {
    pub fn new(media: LibvlcDownloaderMedia) -> Self {
        Self {
            version: LIBVLC_DOWNLOADER_ABI_VERSION,
            media: Some(media),
        }
    }
}

/// Downloader configuration (`struct libvlc_downloader_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcDownloaderCfg {
    /// Struct version (must be `0`).
    pub version: u32,
    /// Maximum parser threads (`0` selects default of `1` thread).
    pub max_parser_threads: u32,
}

impl LibvlcDownloaderCfg {
    /// Returns the effective parser thread count (`1` when `max_parser_threads == 0`).
    pub const fn effective_parser_threads(&self) -> u32 {
        if self.max_parser_threads == 0 {
            1
        } else {
            self.max_parser_threads
        }
    }
}

/// Non-owning task reference passed to callbacks (`libvlc_downloader_task *` inside callbacks).
///
/// Only `libvlc_downloader_task_*` inspection APIs may be used on this handle from within callbacks.
#[derive(Clone)]
pub struct LibvlcDownloaderTaskRef {
    inner: Arc<TaskInner>,
}

impl LibvlcDownloaderTaskRef {
    /// Returns the unique task identifier.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns a reference to the media associated with this task.
    pub fn media(&self) -> &LibvlcDownloaderMedia {
        &self.inner.media
    }
}

/// Callback type invoked when a data buffer is read (`on_buffer`).
pub type LibvlcOnBufferFn =
    Box<dyn FnMut(&LibvlcDownloaderTaskRef, &[u8], u64, u64) -> isize + Send + 'static>;

/// Callback type invoked when task status changes (`on_state_update`).
pub type LibvlcOnStateUpdateFn =
    Box<dyn FnMut(&LibvlcDownloaderTaskRef, LibvlcDownloaderStatus) + Send + 'static>;

/// Callback type invoked when parsed subitems are available (`on_subitems`).
pub type LibvlcOnSubitemsFn =
    Box<dyn FnMut(&LibvlcDownloaderTaskRef, &[LibvlcDownloaderMedia]) + Send + 'static>;

/// Callback type invoked when parsed slaves are available (`on_slaves`).
pub type LibvlcOnSlavesFn =
    Box<dyn FnMut(&LibvlcDownloaderTaskRef, &[LibvlcDownloaderMediaSlave]) + Send + 'static>;

/// Downloader callbacks (`struct libvlc_downloader_cbs`).
pub struct LibvlcDownloaderCbs {
    /// Struct version (must be `0`).
    pub version: u32,
    /// Mandatory callback invoked when a buffer of data is read.
    pub on_buffer: Option<LibvlcOnBufferFn>,
    /// Mandatory callback invoked when the downloader state changes.
    pub on_state_update: Option<LibvlcOnStateUpdateFn>,
    /// Optional callback invoked when media subitems are discovered during parsing.
    pub on_subitems: Option<LibvlcOnSubitemsFn>,
    /// Optional callback invoked when media slaves are discovered during parsing.
    pub on_slaves: Option<LibvlcOnSlavesFn>,
}

impl LibvlcDownloaderCbs {
    /// Constructs a callback table with mandatory `on_buffer` and `on_state_update`.
    pub fn new(on_buffer: LibvlcOnBufferFn, on_state_update: LibvlcOnStateUpdateFn) -> Self {
        Self {
            version: LIBVLC_DOWNLOADER_ABI_VERSION,
            on_buffer: Some(on_buffer),
            on_state_update: Some(on_state_update),
            on_subitems: None,
            on_slaves: None,
        }
    }
}

struct TaskCallbacks {
    on_buffer: LibvlcOnBufferFn,
    on_state_update: LibvlcOnStateUpdateFn,
    on_subitems: Option<LibvlcOnSubitemsFn>,
    on_slaves: Option<LibvlcOnSlavesFn>,
}

#[derive(Debug, Clone, Copy)]
struct TaskState {
    status: LibvlcDownloaderStatus,
    submitted: bool,
    pause_requested: bool,
}

struct TaskInner {
    id: u64,
    downloader_id: u64,
    media: LibvlcDownloaderMedia,
    state: Mutex<TaskState>,
    cond: Condvar,
    /// Serializes all callback invocations. Lock order: `callbacks` -> `state`.
    callbacks: Mutex<TaskCallbacks>,
}

impl TaskInner {
    fn status(&self) -> LibvlcDownloaderStatus {
        match self.state.lock() {
            Ok(g) => g.status,
            Err(poisoned) => poisoned.into_inner().status,
        }
    }
}

fn cancel_task_arc(inner: &Arc<TaskInner>) -> bool {
    let mut cbs = match inner.callbacks.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let should_notify = {
        let mut st = match inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !st.submitted || !st.status.is_active() {
            false
        } else {
            st.status = LibvlcDownloaderStatus::Cancelled;
            st.pause_requested = false;
            inner.cond.notify_all();
            true
        }
    };
    if should_notify {
        let task_ref = LibvlcDownloaderTaskRef {
            inner: Arc::clone(inner),
        };
        (cbs.on_state_update)(&task_ref, LibvlcDownloaderStatus::Cancelled);
    }
    should_notify
}

fn set_pause_task_arc(inner: &Arc<TaskInner>, paused: bool) {
    let mut cbs = match inner.callbacks.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let notify_status = {
        let mut st = match inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        match st.status {
            LibvlcDownloaderStatus::Pending => {
                // Pausing a pending task does not pause parsing; status stays Pending until download starts.
                st.pause_requested = paused;
                None
            }
            LibvlcDownloaderStatus::Running if paused => {
                st.pause_requested = true;
                st.status = LibvlcDownloaderStatus::Paused;
                inner.cond.notify_all();
                Some(LibvlcDownloaderStatus::Paused)
            }
            LibvlcDownloaderStatus::Paused if !paused => {
                st.pause_requested = false;
                st.status = LibvlcDownloaderStatus::Running;
                inner.cond.notify_all();
                Some(LibvlcDownloaderStatus::Running)
            }
            _ => None,
        }
    };
    if let Some(status) = notify_status {
        let task_ref = LibvlcDownloaderTaskRef {
            inner: Arc::clone(inner),
        };
        (cbs.on_state_update)(&task_ref, status);
    }
}

fn transition_and_notify(
    inner: &Arc<TaskInner>,
    from_allowed: &[LibvlcDownloaderStatus],
    to: LibvlcDownloaderStatus,
) -> bool {
    let mut cbs = match inner.callbacks.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let changed = {
        let mut st = match inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if from_allowed.contains(&st.status) {
            st.status = to;
            if to.is_terminal() {
                st.pause_requested = false;
            }
            inner.cond.notify_all();
            true
        } else {
            false
        }
    };
    if changed {
        let task_ref = LibvlcDownloaderTaskRef {
            inner: Arc::clone(inner),
        };
        (cbs.on_state_update)(&task_ref, to);
    }
    changed
}

fn run_task(inner: Arc<TaskInner>) {
    let task_ref = LibvlcDownloaderTaskRef {
        inner: Arc::clone(&inner),
    };

    // Phase 1: Parsing (runs even if task was paused while pending).
    {
        let mut cbs = match inner.callbacks.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !inner.media.subitems.is_empty() {
            if let Some(ref mut on_subitems) = cbs.on_subitems {
                on_subitems(&task_ref, &inner.media.subitems);
            }
        }
        if !inner.media.slaves.is_empty() {
            if let Some(ref mut on_slaves) = cbs.on_slaves {
                on_slaves(&task_ref, &inner.media.slaves);
            }
        }
    }

    // Check cancellation after parsing.
    if inner.status() == LibvlcDownloaderStatus::Cancelled {
        return;
    }

    // Validate finite file & supported protocol.
    if !inner.media.is_downloadable() {
        transition_and_notify(
            &inner,
            &[
                LibvlcDownloaderStatus::Pending,
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Paused,
            ],
            LibvlcDownloaderStatus::Error,
        );
        return;
    }

    let total = inner.media.total_size.unwrap_or(0);

    // Phase 2: Initial state transition (Paused immediately if paused while Pending, else Running).
    {
        let mut cbs = match inner.callbacks.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        let initial_emit = {
            let mut st = match inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if st.status == LibvlcDownloaderStatus::Cancelled {
                None
            } else if st.pause_requested {
                st.status = LibvlcDownloaderStatus::Paused;
                Some(LibvlcDownloaderStatus::Paused)
            } else {
                st.status = LibvlcDownloaderStatus::Running;
                Some(LibvlcDownloaderStatus::Running)
            }
        };
        if let Some(status) = initial_emit {
            (cbs.on_state_update)(&task_ref, status);
        } else {
            return;
        }
    }

    // Phase 3: Chunked download loop with backpressure & pause/cancel support.
    let mut bytes_read: u64 = 0;
    let mut pending_tail: Vec<u8> = Vec::new();
    let mut pending_offset: usize = 0;

    loop {
        // Wait while paused; exit immediately if cancelled or errored.
        {
            let mut st = match inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            while st.status == LibvlcDownloaderStatus::Paused {
                st = match inner.cond.wait(st) {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
            if st.status != LibvlcDownloaderStatus::Running {
                return;
            }
        }

        // Prepare next chunk (either unconsumed tail from partial read or fresh read from media).
        let chunk: Vec<u8> = if pending_offset < pending_tail.len() {
            pending_tail[pending_offset..].to_vec()
        } else {
            pending_tail.clear();
            pending_offset = 0;
            if bytes_read >= total {
                break;
            }
            let start = bytes_read as usize;
            let remaining = (total - bytes_read) as usize;
            let want = remaining.min(LIBVLC_DOWNLOADER_MAX_BUFFER_SIZE);
            let end = start.saturating_add(want);
            if end > inner.media.data.len() {
                transition_and_notify(
                    &inner,
                    &[
                        LibvlcDownloaderStatus::Running,
                        LibvlcDownloaderStatus::Paused,
                    ],
                    LibvlcDownloaderStatus::Error,
                );
                return;
            }
            bytes_read += want as u64;
            inner.media.data[start..end].to_vec()
        };

        // Deliver chunk to `on_buffer`.
        let cb_ret = {
            let mut cbs = match inner.callbacks.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if inner.status() != LibvlcDownloaderStatus::Running {
                return;
            }
            (cbs.on_buffer)(&task_ref, &chunk, bytes_read, total)
        };

        if cb_ret == LIBVLC_DOWNLOADER_CB_ERROR {
            transition_and_notify(
                &inner,
                &[
                    LibvlcDownloaderStatus::Running,
                    LibvlcDownloaderStatus::Paused,
                ],
                LibvlcDownloaderStatus::Error,
            );
            return;
        }
        if cb_ret == LIBVLC_DOWNLOADER_CB_CANCEL {
            transition_and_notify(
                &inner,
                &[
                    LibvlcDownloaderStatus::Running,
                    LibvlcDownloaderStatus::Paused,
                ],
                LibvlcDownloaderStatus::Cancelled,
            );
            return;
        }
        if cb_ret < 0 || (cb_ret as usize) > chunk.len() {
            transition_and_notify(
                &inner,
                &[
                    LibvlcDownloaderStatus::Running,
                    LibvlcDownloaderStatus::Paused,
                ],
                LibvlcDownloaderStatus::Error,
            );
            return;
        }

        let consumed = cb_ret as usize;
        if consumed < chunk.len() {
            // Partial read: auto-pause for backpressure and retain unconsumed tail.
            pending_tail = chunk;
            pending_offset = consumed;
            let mut cbs = match inner.callbacks.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let should_pause = {
                let mut st = match inner.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                if st.status == LibvlcDownloaderStatus::Running {
                    st.pause_requested = true;
                    st.status = LibvlcDownloaderStatus::Paused;
                    inner.cond.notify_all();
                    true
                } else {
                    false
                }
            };
            if should_pause {
                (cbs.on_state_update)(&task_ref, LibvlcDownloaderStatus::Paused);
            }
        } else {
            pending_tail.clear();
            pending_offset = 0;
        }
    }

    transition_and_notify(
        &inner,
        &[LibvlcDownloaderStatus::Running],
        LibvlcDownloaderStatus::Finished,
    );
}

/// Owned handle of a downloader task (`libvlc_downloader_task`).
///
/// Must be released with `libvlc_downloader_task_release()` (or dropped), whether
/// or not it was submitted. Releasing an active task does not cancel it.
pub struct LibvlcDownloaderTask {
    inner: Arc<TaskInner>,
}

impl LibvlcDownloaderTask {
    /// Returns the task's unique ID.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns the current downloader status of this task.
    pub fn status(&self) -> LibvlcDownloaderStatus {
        self.inner.status()
    }

    /// Returns the media associated with this task (`libvlc_downloader_task_get_media`).
    pub fn media(&self) -> &LibvlcDownloaderMedia {
        &self.inner.media
    }
}

struct DownloaderInner {
    id: u64,
    cfg: LibvlcDownloaderCfg,
    destroyed: Mutex<bool>,
    tasks: Mutex<Vec<Arc<TaskInner>>>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

/// Abstract downloader instance (`libvlc_downloader_t`).
pub struct LibvlcDownloader {
    inner: Arc<DownloaderInner>,
}

impl LibvlcDownloader {
    /// Returns the effective parser thread count configured on this downloader.
    pub fn parser_threads(&self) -> u32 {
        self.inner.cfg.effective_parser_threads()
    }

    /// Returns `true` if `destroy()` has already been called on this downloader.
    pub fn is_destroyed(&self) -> bool {
        match self.inner.destroyed.lock() {
            Ok(g) => *g,
            Err(poisoned) => *poisoned.into_inner(),
        }
    }

    /// Cancels all active downloads and joins all worker threads.
    pub fn destroy(&self) {
        {
            let mut destroyed = match self.inner.destroyed.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if *destroyed {
                return;
            }
            *destroyed = true;
        }

        let tasks: Vec<Arc<TaskInner>> = {
            let guard = match self.inner.tasks.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.clone()
        };
        for task in tasks {
            cancel_task_arc(&task);
        }

        let handles: Vec<JoinHandle<()>> = {
            let mut guard = match self.inner.workers.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            std::mem::take(&mut *guard)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }
}

impl Drop for LibvlcDownloader {
    fn drop(&mut self) {
        self.destroy();
    }
}

/// Create a downloader instance (`libvlc_downloader_new`).
pub fn libvlc_downloader_new(
    _inst: &LibvlcInstance,
    cfg: &LibvlcDownloaderCfg,
) -> VlcResult<LibvlcDownloader> {
    if cfg.version != LIBVLC_DOWNLOADER_ABI_VERSION {
        return Err(VlcError::InvalidArg(format!(
            "unsupported downloader cfg version: {}",
            cfg.version
        )));
    }
    Ok(LibvlcDownloader {
        inner: Arc::new(DownloaderInner {
            id: NEXT_DOWNLOADER_ID.fetch_add(1, Ordering::Relaxed),
            cfg: *cfg,
            destroyed: Mutex::new(false),
            tasks: Mutex::new(Vec::new()),
            workers: Mutex::new(Vec::new()),
        }),
    })
}

/// Create a media download task (`libvlc_downloader_task_new`).
///
/// Nothing runs and no callback can fire until the task is passed to
/// `libvlc_downloader_submit`.
pub fn libvlc_downloader_task_new(
    downloader: &LibvlcDownloader,
    req: &LibvlcDownloaderRequest,
    mut cbs: LibvlcDownloaderCbs,
) -> VlcResult<LibvlcDownloaderTask> {
    if downloader.is_destroyed() {
        return Err(VlcError::InvalidArg(
            "downloader has already been destroyed".to_string(),
        ));
    }
    if req.version != LIBVLC_DOWNLOADER_ABI_VERSION {
        return Err(VlcError::InvalidArg(format!(
            "unsupported downloader request version: {}",
            req.version
        )));
    }
    if cbs.version != LIBVLC_DOWNLOADER_ABI_VERSION {
        return Err(VlcError::InvalidArg(format!(
            "unsupported downloader callbacks version: {}",
            cbs.version
        )));
    }
    let media = req
        .media
        .clone()
        .ok_or_else(|| VlcError::InvalidArg("request media must not be None".to_string()))?;
    let on_buffer = cbs
        .on_buffer
        .take()
        .ok_or_else(|| VlcError::InvalidArg("on_buffer callback is mandatory".to_string()))?;
    let on_state_update = cbs
        .on_state_update
        .take()
        .ok_or_else(|| VlcError::InvalidArg("on_state_update callback is mandatory".to_string()))?;

    let inner = Arc::new(TaskInner {
        id: NEXT_TASK_ID.fetch_add(1, Ordering::Relaxed),
        downloader_id: downloader.inner.id,
        media,
        state: Mutex::new(TaskState {
            status: LibvlcDownloaderStatus::Pending,
            submitted: false,
            pause_requested: false,
        }),
        cond: Condvar::new(),
        callbacks: Mutex::new(TaskCallbacks {
            on_buffer,
            on_state_update,
            on_subitems: cbs.on_subitems.take(),
            on_slaves: cbs.on_slaves.take(),
        }),
    });

    Ok(LibvlcDownloaderTask { inner })
}

/// Start a task created by `libvlc_downloader_task_new` (`libvlc_downloader_submit`).
///
/// On failure (`Err`), no callback is invoked and the caller may re-submit the task.
pub fn libvlc_downloader_submit(
    downloader: &LibvlcDownloader,
    task: &LibvlcDownloaderTask,
) -> VlcResult<()> {
    if downloader.is_destroyed() {
        return Err(VlcError::InvalidArg(
            "cannot submit task to destroyed downloader".to_string(),
        ));
    }
    if task.inner.downloader_id != downloader.inner.id {
        return Err(VlcError::InvalidArg(
            "task was not created by this downloader".to_string(),
        ));
    }

    {
        let mut st = match task.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if st.submitted {
            return Err(VlcError::InvalidArg(
                "task has already been submitted".to_string(),
            ));
        }
        st.submitted = true;
    }

    {
        let mut tasks = match downloader.inner.tasks.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        tasks.push(Arc::clone(&task.inner));
    }

    let task_arc = Arc::clone(&task.inner);
    let handle = thread::Builder::new()
        .name(format!("libvlc-dl-{}", task_arc.id))
        .spawn(move || run_task(task_arc))
        .map_err(|e| {
            let mut st = match task.inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            st.submitted = false;
            VlcError::Io(format!("failed to spawn downloader thread: {e}"))
        })?;

    {
        let mut workers = match downloader.inner.workers.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        workers.push(handle);
    }

    Ok(())
}

/// Cancel an ongoing download, or all submitted requests when `task` is `None`
/// (`libvlc_downloader_cancel`).
///
/// Returns the number of requests cancelled.
pub fn libvlc_downloader_cancel(
    downloader: &LibvlcDownloader,
    task: Option<&LibvlcDownloaderTask>,
) -> usize {
    match task {
        Some(t) => {
            if t.inner.downloader_id != downloader.inner.id {
                return 0;
            }
            usize::from(cancel_task_arc(&t.inner))
        }
        None => {
            let snapshot: Vec<Arc<TaskInner>> = {
                let guard = match downloader.inner.tasks.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.clone()
            };
            let mut cancelled = 0usize;
            for item in snapshot {
                if cancel_task_arc(&item) {
                    cancelled += 1;
                }
            }
            cancelled
        }
    }
}

/// Toggle pause/resume for the download (`libvlc_downloader_set_pause`).
pub fn libvlc_downloader_set_pause(
    downloader: &LibvlcDownloader,
    task: &LibvlcDownloaderTask,
    paused: bool,
) {
    if task.inner.downloader_id != downloader.inner.id {
        return;
    }
    set_pause_task_arc(&task.inner, paused);
}

/// Destroy a downloader and free resources (`libvlc_downloader_destroy`).
///
/// Cancels all pending, running, and paused downloads and waits for all download
/// threads to join.
pub fn libvlc_downloader_destroy(downloader: LibvlcDownloader) {
    downloader.destroy();
    drop(downloader);
}

/// Get the media associated with the downloader task handle (`libvlc_downloader_task_get_media`).
pub fn libvlc_downloader_task_get_media(task: &LibvlcDownloaderTask) -> &LibvlcDownloaderMedia {
    task.media()
}

/// Release a downloader task handle (`libvlc_downloader_task_release`).
///
/// Dropping a `LibvlcDownloaderTask` does not cancel an active task.
pub fn libvlc_downloader_task_release(task: LibvlcDownloaderTask) {
    drop(task);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn constants_and_protocol_validation() {
        assert_eq!(LIBVLC_DOWNLOADER_CB_ERROR, -1);
        assert_eq!(LIBVLC_DOWNLOADER_CB_CANCEL, -2);
        assert_eq!(LibvlcDownloaderCfg::default().effective_parser_threads(), 1);
        assert_eq!(
            LibvlcDownloaderCfg {
                version: 0,
                max_parser_threads: 4,
            }
            .effective_parser_threads(),
            4
        );

        for proto in LIBVLC_DOWNLOADER_SUPPORTED_PROTOCOLS {
            let m = LibvlcDownloaderMedia::new_file(format!("{proto}://example.com/a.bin"), vec![1]);
            assert!(m.is_supported_protocol(), "expected {proto} to be supported");
            assert!(m.is_downloadable());
        }

        let rtsp = LibvlcDownloaderMedia::new_file("rtsp://example.com/live", vec![1]);
        assert!(!rtsp.is_supported_protocol());
        assert!(!rtsp.is_downloadable());

        let playlist = LibvlcDownloaderMedia::with_type(
            "https://example.com/list.m3u",
            LibvlcDownloaderMediaType::Playlist,
            Some(128),
        );
        assert!(!playlist.is_downloadable());

        let livestream = LibvlcDownloaderMedia::with_type(
            "https://example.com/stream",
            LibvlcDownloaderMediaType::File,
            None,
        );
        assert!(!livestream.is_downloadable());
    }

    #[test]
    fn multi_chunk_download_with_subitems_and_slaves() {
        let inst = LibvlcInstance::new("mediastrike-test");
        let dl = libvlc_downloader_new(&inst, &LibvlcDownloaderCfg::default()).unwrap();

        let payload: Vec<u8> = (0..(LIBVLC_DOWNLOADER_MAX_BUFFER_SIZE + 1234))
            .map(|i| (i % 251) as u8)
            .collect();
        let mut media = LibvlcDownloaderMedia::new_file("https://cdn.example.org/video.mp4", payload.clone());
        media.subitems.push(LibvlcDownloaderMedia::new_file(
            "https://cdn.example.org/part1.mp4",
            vec![],
        ));
        media.slaves.push(LibvlcDownloaderMediaSlave {
            uri: "https://cdn.example.org/sub.srt".to_string(),
            slave_type: LibvlcDownloaderSlaveType::Subtitle,
            priority: 4,
        });

        let received = Arc::new(Mutex::new(Vec::<u8>::new()));
        let positions = Arc::new(Mutex::new(Vec::<(u64, u64)>::new()));
        let states = Arc::new(Mutex::new(Vec::<LibvlcDownloaderStatus>::new()));
        let subitem_count = Arc::new(Mutex::new(0usize));
        let slave_count = Arc::new(Mutex::new(0usize));
        let (done_tx, done_rx) = mpsc::channel();

        let r_buf = Arc::clone(&received);
        let p_buf = Arc::clone(&positions);
        let s_buf = Arc::clone(&states);
        let sub_buf = Arc::clone(&subitem_count);
        let slv_buf = Arc::clone(&slave_count);

        let mut cbs = LibvlcDownloaderCbs::new(
            Box::new(move |task_ref, buf, pos, total| {
                assert_eq!(task_ref.media().mrl, "https://cdn.example.org/video.mp4");
                r_buf.lock().unwrap().extend_from_slice(buf);
                p_buf.lock().unwrap().push((pos, total));
                buf.len() as isize
            }),
            Box::new(move |_task_ref, status| {
                s_buf.lock().unwrap().push(status);
                if status.is_terminal() {
                    let _ = done_tx.send(status);
                }
            }),
        );
        cbs.on_subitems = Some(Box::new(move |_t, items| {
            *sub_buf.lock().unwrap() = items.len();
        }));
        cbs.on_slaves = Some(Box::new(move |_t, slaves| {
            *slv_buf.lock().unwrap() = slaves.len();
        }));

        let task = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        assert_eq!(task.status(), LibvlcDownloaderStatus::Pending);
        assert_eq!(
            libvlc_downloader_task_get_media(&task).total_size,
            Some(payload.len() as u64)
        );

        libvlc_downloader_submit(&dl, &task).unwrap();
        // Resubmitting an already-submitted task must fail.
        assert!(libvlc_downloader_submit(&dl, &task).is_err());

        let final_status = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(final_status, LibvlcDownloaderStatus::Finished);
        assert_eq!(*received.lock().unwrap(), payload);
        assert_eq!(*subitem_count.lock().unwrap(), 1);
        assert_eq!(*slave_count.lock().unwrap(), 1);
        assert_eq!(
            *states.lock().unwrap(),
            vec![
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Finished
            ]
        );
        assert_eq!(
            *positions.lock().unwrap(),
            vec![
                (
                    LIBVLC_DOWNLOADER_MAX_BUFFER_SIZE as u64,
                    payload.len() as u64
                ),
                (payload.len() as u64, payload.len() as u64),
            ]
        );

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn partial_read_triggers_backpressure_pause_and_resume_completes() {
        let inst = LibvlcInstance::new("mediastrike-test");
        let dl = libvlc_downloader_new(&inst, &LibvlcDownloaderCfg::default()).unwrap();

        let payload = b"ABCDEFGHIJ".to_vec();
        let media = LibvlcDownloaderMedia::new_file("file:///tmp/test.bin", payload.clone());

        let received = Arc::new(Mutex::new(Vec::<u8>::new()));
        let states = Arc::new(Mutex::new(Vec::<LibvlcDownloaderStatus>::new()));
        let (pause_tx, pause_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();

        let r_buf = Arc::clone(&received);
        let s_buf = Arc::clone(&states);
        let mut first_call = true;

        let cbs = LibvlcDownloaderCbs::new(
            Box::new(move |_task_ref, buf, _pos, _total| {
                if first_call {
                    first_call = false;
                    // Consume only 4 bytes out of 10 to trigger auto-pause backpressure.
                    r_buf.lock().unwrap().extend_from_slice(&buf[..4]);
                    4
                } else {
                    r_buf.lock().unwrap().extend_from_slice(buf);
                    buf.len() as isize
                }
            }),
            Box::new(move |_task_ref, status| {
                s_buf.lock().unwrap().push(status);
                if status == LibvlcDownloaderStatus::Paused {
                    let _ = pause_tx.send(());
                } else if status.is_terminal() {
                    let _ = done_tx.send(status);
                }
            }),
        );

        let task = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        libvlc_downloader_submit(&dl, &task).unwrap();

        pause_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(*received.lock().unwrap(), b"ABCD");

        libvlc_downloader_set_pause(&dl, &task, false);
        let final_status = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(final_status, LibvlcDownloaderStatus::Finished);
        assert_eq!(*received.lock().unwrap(), payload);
        assert_eq!(
            *states.lock().unwrap(),
            vec![
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Paused,
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Finished,
            ]
        );

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn pause_while_pending_reports_paused_before_running_and_parsing_still_fires() {
        let inst = LibvlcInstance::new("mediastrike-test");
        let dl = libvlc_downloader_new(&inst, &LibvlcDownloaderCfg::default()).unwrap();

        let payload = b"HELLO".to_vec();
        let mut media = LibvlcDownloaderMedia::new_file("ftp://files.example.org/hello.txt", payload.clone());
        media.slaves.push(LibvlcDownloaderMediaSlave {
            uri: "ftp://files.example.org/hello.srt".to_string(),
            slave_type: LibvlcDownloaderSlaveType::Subtitle,
            priority: 1,
        });

        let states = Arc::new(Mutex::new(Vec::<LibvlcDownloaderStatus>::new()));
        let slaves_seen = Arc::new(Mutex::new(false));
        let received = Arc::new(Mutex::new(Vec::<u8>::new()));
        let (paused_tx, paused_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();

        let s_buf = Arc::clone(&states);
        let slv_buf = Arc::clone(&slaves_seen);
        let r_buf = Arc::clone(&received);

        let mut cbs = LibvlcDownloaderCbs::new(
            Box::new(move |_t, buf, _pos, _total| {
                r_buf.lock().unwrap().extend_from_slice(buf);
                buf.len() as isize
            }),
            Box::new(move |_t, status| {
                s_buf.lock().unwrap().push(status);
                if status == LibvlcDownloaderStatus::Paused {
                    let _ = paused_tx.send(());
                } else if status.is_terminal() {
                    let _ = done_tx.send(status);
                }
            }),
        );
        cbs.on_slaves = Some(Box::new(move |_t, slaves| {
            *slv_buf.lock().unwrap() = !slaves.is_empty();
        }));

        let task = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(media), cbs).unwrap();
        // Pause while still Pending (before submit).
        libvlc_downloader_set_pause(&dl, &task, true);
        libvlc_downloader_submit(&dl, &task).unwrap();

        paused_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(*slaves_seen.lock().unwrap());
        assert!(received.lock().unwrap().is_empty());
        assert_eq!(*states.lock().unwrap(), vec![LibvlcDownloaderStatus::Paused]);

        libvlc_downloader_set_pause(&dl, &task, false);
        let final_status = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(final_status, LibvlcDownloaderStatus::Finished);
        assert_eq!(*received.lock().unwrap(), payload);
        assert_eq!(
            *states.lock().unwrap(),
            vec![
                LibvlcDownloaderStatus::Paused,
                LibvlcDownloaderStatus::Running,
                LibvlcDownloaderStatus::Finished,
            ]
        );

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn cancel_sentinel_error_sentinel_and_cancel_all() {
        let inst = LibvlcInstance::new("mediastrike-test");
        let dl = libvlc_downloader_new(&inst, &LibvlcDownloaderCfg::default()).unwrap();

        // 1. Callback returns LIBVLC_DOWNLOADER_CB_CANCEL
        let (tx1, rx1) = mpsc::channel();
        let cbs1 = LibvlcDownloaderCbs::new(
            Box::new(|_t, _b, _p, _tot| LIBVLC_DOWNLOADER_CB_CANCEL),
            Box::new(move |_t, st| {
                if st.is_terminal() {
                    let _ = tx1.send(st);
                }
            }),
        );
        let t1 = libvlc_downloader_task_new(
            &dl,
            &LibvlcDownloaderRequest::new(LibvlcDownloaderMedia::new_file(
                "http://example.com/1",
                vec![1, 2, 3],
            )),
            cbs1,
        )
        .unwrap();
        libvlc_downloader_submit(&dl, &t1).unwrap();
        assert_eq!(
            rx1.recv_timeout(Duration::from_secs(5)).unwrap(),
            LibvlcDownloaderStatus::Cancelled
        );

        // 2. Callback returns LIBVLC_DOWNLOADER_CB_ERROR
        let (tx2, rx2) = mpsc::channel();
        let cbs2 = LibvlcDownloaderCbs::new(
            Box::new(|_t, _b, _p, _tot| LIBVLC_DOWNLOADER_CB_ERROR),
            Box::new(move |_t, st| {
                if st.is_terminal() {
                    let _ = tx2.send(st);
                }
            }),
        );
        let t2 = libvlc_downloader_task_new(
            &dl,
            &LibvlcDownloaderRequest::new(LibvlcDownloaderMedia::new_file(
                "smb://server/share/2",
                vec![1, 2, 3],
            )),
            cbs2,
        )
        .unwrap();
        libvlc_downloader_submit(&dl, &t2).unwrap();
        assert_eq!(
            rx2.recv_timeout(Duration::from_secs(5)).unwrap(),
            LibvlcDownloaderStatus::Error
        );

        // 3. Paused task cancelled via `libvlc_downloader_cancel(&dl, None)`
        let (paused_tx, paused_rx) = mpsc::channel();
        let (tx3, rx3) = mpsc::channel();
        let cbs3 = LibvlcDownloaderCbs::new(
            Box::new(|_t, b, _p, _tot| b.len() as isize),
            Box::new(move |_t, st| {
                if st == LibvlcDownloaderStatus::Paused {
                    let _ = paused_tx.send(());
                } else if st.is_terminal() {
                    let _ = tx3.send(st);
                }
            }),
        );
        let t3 = libvlc_downloader_task_new(
            &dl,
            &LibvlcDownloaderRequest::new(LibvlcDownloaderMedia::new_file(
                "sftp://host/file.bin",
                vec![42; 16],
            )),
            cbs3,
        )
        .unwrap();
        libvlc_downloader_set_pause(&dl, &t3, true);
        libvlc_downloader_submit(&dl, &t3).unwrap();
        paused_rx.recv_timeout(Duration::from_secs(5)).unwrap();

        let cancelled_count = libvlc_downloader_cancel(&dl, None);
        assert_eq!(cancelled_count, 1);
        assert_eq!(
            rx3.recv_timeout(Duration::from_secs(5)).unwrap(),
            LibvlcDownloaderStatus::Cancelled
        );
        // Cancelling again is a no-op.
        assert_eq!(libvlc_downloader_cancel(&dl, Some(&t3)), 0);

        libvlc_downloader_task_release(t1);
        libvlc_downloader_task_release(t2);
        libvlc_downloader_task_release(t3);
        libvlc_downloader_destroy(dl);
    }

    #[test]
    fn directory_media_notifies_subitems_then_errors() {
        let inst = LibvlcInstance::new("mediastrike-test");
        let dl = libvlc_downloader_new(&inst, &LibvlcDownloaderCfg::default()).unwrap();

        let mut dir = LibvlcDownloaderMedia::with_type(
            "file:///tmp/dir",
            LibvlcDownloaderMediaType::Directory,
            Some(0),
        );
        dir.subitems.push(LibvlcDownloaderMedia::new_file(
            "file:///tmp/dir/a.mp4",
            vec![1, 2],
        ));

        let subitems_seen = Arc::new(Mutex::new(0usize));
        let (done_tx, done_rx) = mpsc::channel();
        let sub_buf = Arc::clone(&subitems_seen);

        let mut cbs = LibvlcDownloaderCbs::new(
            Box::new(|_t, b, _p, _tot| b.len() as isize),
            Box::new(move |_t, st| {
                if st.is_terminal() {
                    let _ = done_tx.send(st);
                }
            }),
        );
        cbs.on_subitems = Some(Box::new(move |_t, items| {
            *sub_buf.lock().unwrap() = items.len();
        }));

        let task = libvlc_downloader_task_new(&dl, &LibvlcDownloaderRequest::new(dir), cbs).unwrap();
        libvlc_downloader_submit(&dl, &task).unwrap();

        let final_status = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(final_status, LibvlcDownloaderStatus::Error);
        assert_eq!(*subitems_seen.lock().unwrap(), 1);

        libvlc_downloader_task_release(task);
        libvlc_downloader_destroy(dl);
    }
}
