//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/prefetch.c`.
//!
//! Original C module:
//! - Source: `modules/stream_filter/prefetch.c` (Stream prefetch filter)
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later
//!   (or GNU General Public License v2.0 or later as part of VLC).
//!
//! Provides a background-threaded circular prefetch ring buffer for slow or
//! non-fast-seekable streams, retaining historical data for backward seeks and
//! skipping forward via upstream seek when the downstream offset exceeds the
//! configured seek threshold.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Upstream VLC module identifier (`"prefetch"`).
pub const MODULE_NAME: &str = "prefetch";
/// Upstream VLC module description.
pub const MODULE_DESCRIPTION: &str = "Stream prefetch filter";
/// Upstream VLC module capability (`"stream_filter"`).
pub const MODULE_CAPABILITY: &str = "stream_filter";
/// Upstream VLC module priority (`0` = auto-probed only when requested/matched).
pub const MODULE_PRIORITY: i32 = 0;

/// Config option name for buffer size in KiB (`"prefetch-buffer-size"`).
pub const OPT_PREFETCH_BUFFER_SIZE: &str = "prefetch-buffer-size";
/// Obsolete config option name since VLC 4.0.0 (`"prefetch-read-size"`).
pub const OPT_PREFETCH_READ_SIZE_OBSOLETE: &str = "prefetch-read-size";
/// Config option name for forward seek threshold in bytes (`"prefetch-seek-threshold"`).
pub const OPT_PREFETCH_SEEK_THRESHOLD: &str = "prefetch-seek-threshold";

/// Default prefetch buffer size in KiB (`1 << 14` = 16384 KiB = 16 MiB).
pub const DEFAULT_PREFETCH_BUFFER_SIZE_KIB: u64 = 1 << 14;
/// Minimum prefetch buffer size in KiB (`4` KiB).
pub const MIN_PREFETCH_BUFFER_SIZE_KIB: u64 = 4;
/// Maximum prefetch buffer size in KiB (`1 << 20` = 1048576 KiB = 1 GiB).
pub const MAX_PREFETCH_BUFFER_SIZE_KIB: u64 = 1 << 20;

/// Default forward seek threshold in bytes (`1 << 14` = 16384 bytes = 16 KiB).
pub const DEFAULT_PREFETCH_SEEK_THRESHOLD: u64 = 1 << 14;
/// Minimum forward seek threshold in bytes (`0`).
pub const MIN_PREFETCH_SEEK_THRESHOLD: u64 = 0;
/// Maximum forward seek threshold in bytes (`1 << 60`).
pub const MAX_PREFETCH_SEEK_THRESHOLD: u64 = 1u64 << 60;

/// Upper bound on a single worker `read_partial` chunk so the worker's scratch
/// buffer stays bounded even when `buffer_size` is very large.
const MAX_THREAD_READ_CHUNK: usize = 1024 * 1024;

/// Cooperative interrupt handle mirroring `vlc_interrupt_t`.
#[derive(Clone, Debug, Default)]
pub struct InterruptHandle {
    killed: Arc<AtomicBool>,
}

impl InterruptHandle {
    /// Creates an active, un-killed interrupt handle.
    pub fn new() -> Self {
        Self {
            killed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals interruption/cancellation (`vlc_interrupt_kill`).
    pub fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if `kill` has been called (`vlc_killed`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }
}

/// Stream control query mirroring `enum stream_query_e` cases handled by `prefetch.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetMTime,
    GetPtsDelay,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetTags,
    GetType,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    SetPrivateIdState { id: i32, state: bool },
    SetPrivateIdCa,
    GetPrivateIdState(i32),
    Other(i32),
}

/// Typed reply returned by [`PrefetchStream::control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamControlReply {
    Bool(bool),
    Size(u64),
    MTime(u64),
    PtsDelay(VlcTick),
    ContentType(String),
    Ack,
}

/// Queued control command executed asynchronously by the prefetch worker thread
/// (`struct stream_ctrl`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamCtrl {
    SetPrivateIdState { id: i32, state: bool },
}

/// Trait representing the upstream `stream->s` consumed by the prefetch filter.
pub trait UpstreamStream: Send + 'static {
    /// Reads up to `buf.len()` bytes (`vlc_stream_ReadPartial`).
    ///
    /// Returning `Ok(0)` or `Err(VlcError::Eof)` signals end-of-stream.
    /// Any other `Err(_)` is treated as a transient/interrupted read (`val < 0`),
    /// causing the worker thread to loop and re-check controls/seeks/kill state.
    fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Seeks the upstream stream to `offset` (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Reports whether the upstream stream supports seeking (`vlc_stream_CanSeek`).
    fn can_seek(&self) -> bool;

    /// Reports whether the upstream stream supports fast seeking (`vlc_stream_CanFastSeek`).
    fn can_fast_seek(&self) -> bool;

    /// Reports whether the upstream stream supports pausing (`vlc_stream_CanPause`).
    fn can_pause(&self) -> bool;

    /// Reports whether the upstream stream supports pace control (`vlc_stream_CanPace`).
    fn can_pace(&self) -> bool;

    /// Returns stream size in bytes if known (`vlc_stream_GetSize`).
    fn size(&self) -> Option<u64>;

    /// Returns stream modification timestamp if known (`vlc_stream_GetMTime`).
    fn mtime(&self) -> Option<u64>;

    /// Returns presentation timestamp delay (`vlc_stream_GetPtsDelay`).
    fn pts_delay(&self) -> VlcTick;

    /// Returns MIME content type if known (`vlc_stream_GetContentType`).
    fn content_type(&self) -> Option<String>;

    /// Queries private ID state (`vlc_stream_GetPrivateIdState`).
    ///
    /// Upstream streams that succeed here (e.g., PID-filtered DVB streams)
    /// are rejected by [`PrefetchStream::open`].
    fn get_private_id_state(&self, _id: i32) -> VlcResult<bool> {
        Err(VlcError::Unsupported(
            "private ID state not supported".to_string(),
        ))
    }

    /// Sets upstream pause state (`STREAM_SET_PAUSE_STATE`).
    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Ok(())
    }

    /// Sets upstream private ID state (`STREAM_SET_PRIVATE_ID_STATE`).
    fn set_private_id_state(&mut self, _id: i32, _state: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "private ID state not supported".to_string(),
        ))
    }

    /// Attaches the worker thread's [`InterruptHandle`] (`vlc_interrupt_set`).
    fn attach_interrupt(&mut self, _interrupt: InterruptHandle) {}
}

/// Configuration parameters for [`PrefetchStream`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefetchConfig {
    /// Circular buffer capacity in bytes.
    pub buffer_size: usize,
    /// Forward skip threshold in bytes before seeking upstream.
    pub seek_threshold: usize,
}

impl Default for PrefetchConfig {
    fn default() -> Self {
        Self {
            buffer_size: (DEFAULT_PREFETCH_BUFFER_SIZE_KIB as usize) << 10,
            seek_threshold: DEFAULT_PREFETCH_SEEK_THRESHOLD as usize,
        }
    }
}

impl PrefetchConfig {
    /// Builds a configuration from VLC module integer option values, clamping
    /// to the upstream `change_integer_range` bounds.
    pub fn from_vlc_options(buffer_size_kib: i64, seek_threshold: i64) -> VlcResult<Self> {
        let clamped_kib = (buffer_size_kib.max(0) as u64)
            .clamp(MIN_PREFETCH_BUFFER_SIZE_KIB, MAX_PREFETCH_BUFFER_SIZE_KIB);
        let buffer_bytes = clamped_kib << 10;
        let clamped_threshold = (seek_threshold.max(0) as u64)
            .clamp(MIN_PREFETCH_SEEK_THRESHOLD, MAX_PREFETCH_SEEK_THRESHOLD);

        Ok(Self {
            buffer_size: usize::try_from(buffer_bytes).unwrap_or(usize::MAX),
            seek_threshold: usize::try_from(clamped_threshold).unwrap_or(usize::MAX),
        })
    }

    /// Builds a configuration with explicit byte counts (useful for unit tests
    /// and embedded callers).
    pub fn with_buffer_bytes(buffer_size: usize, seek_threshold: usize) -> VlcResult<Self> {
        if buffer_size == 0 {
            return Err(VlcError::InvalidArg(
                "prefetch buffer size must be greater than zero".to_string(),
            ));
        }
        Ok(Self {
            buffer_size,
            seek_threshold,
        })
    }
}

/// Snapshot of the prefetch ring buffer state for inspection and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefetchStats {
    pub buffer_offset: u64,
    pub stream_offset: u64,
    pub buffer_length: usize,
    pub buffer_size: usize,
    pub eof: bool,
    pub error: bool,
    pub paused: bool,
}

/// Mutable state synchronized under `PrefetchShared::lock` (`stream_sys_t`).
struct PrefetchState {
    killed: bool,
    eof: bool,
    error: bool,
    paused: bool,
    can_seek: bool,

    buffer_offset: u64,
    stream_offset: u64,
    buffer_length: usize,
    buffer_size: usize,
    buffer: Vec<u8>,
    seek_threshold: usize,

    controls: VecDeque<StreamCtrl>,
}

impl PrefetchState {
    /// Computes `(available_bytes, eof_reached)` from `stream_offset` (`BufferLevel`).
    fn buffer_level(&self) -> (usize, bool) {
        if self.stream_offset < self.buffer_offset {
            return (0, false);
        }
        let delta = self.stream_offset - self.buffer_offset;
        if delta >= self.buffer_length as u64 {
            return (0, self.eof);
        }
        let available = (self.buffer_length as u64 - delta) as usize;
        (available, false)
    }
}

/// Shared synchronization block between reader/control callers and the worker thread.
struct PrefetchShared {
    lock: Mutex<PrefetchState>,
    wait_data: Condvar,
    wait_space: Condvar,
    interrupt: InterruptHandle,
}

impl PrefetchShared {
    fn lock_state(&self) -> std::sync::MutexGuard<'_, PrefetchState> {
        match self.lock.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// Stream prefetch filter (`stream_t` with `stream_sys_t`).
pub struct PrefetchStream {
    shared: Arc<PrefetchShared>,
    thread: Option<JoinHandle<()>>,

    can_seek: bool,
    can_pace: bool,
    can_pause: bool,
    size: Option<u64>,
    mtime: Option<u64>,
    pts_delay: VlcTick,
    content_type: Option<String>,
}

impl PrefetchStream {
    /// Opens the prefetch stream filter over `upstream` (`Open` in `prefetch.c`).
    pub fn open<S: UpstreamStream>(mut upstream: S, config: PrefetchConfig) -> VlcResult<Self> {
        if config.buffer_size == 0 {
            return Err(VlcError::InvalidArg(
                "prefetch buffer size must be greater than zero".to_string(),
            ));
        }

        // For local files, the operating system is likely to do a better job
        // at caching/prefetching.
        if upstream.can_fast_seek() {
            return Err(VlcError::Unsupported(
                "fast-seekable streams do not use prefetch filter".to_string(),
            ));
        }

        // PID-filtered streams are not suitable for prefetching.
        if upstream.get_private_id_state(0).is_ok() {
            return Err(VlcError::Unsupported(
                "PID-filtered streams are not suitable for prefetch".to_string(),
            ));
        }

        let can_seek = upstream.can_seek();
        let can_pause = upstream.can_pause();
        let can_pace = upstream.can_pace();
        let size = upstream.size();
        let mtime = upstream.mtime();
        let pts_delay = upstream.pts_delay();
        let content_type = upstream.content_type();

        let mut buffer_size = config.buffer_size;
        if let Some(stream_size) = size {
            if stream_size > 0 && (buffer_size as u64) > stream_size {
                // No point allocating a buffer larger than the source stream.
                buffer_size = stream_size as usize;
            }
        }
        if buffer_size == 0 {
            buffer_size = 1;
        }

        let interrupt = InterruptHandle::new();
        upstream.attach_interrupt(interrupt.clone());

        let state = PrefetchState {
            killed: false,
            eof: false,
            error: false,
            paused: false,
            can_seek,
            buffer_offset: 0,
            stream_offset: 0,
            buffer_length: 0,
            buffer_size,
            buffer: vec![0u8; buffer_size],
            seek_threshold: config.seek_threshold,
            controls: VecDeque::new(),
        };

        let shared = Arc::new(PrefetchShared {
            lock: Mutex::new(state),
            wait_data: Condvar::new(),
            wait_space: Condvar::new(),
            interrupt,
        });

        let worker_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("vlc-prefetch".to_string())
            .spawn(move || prefetch_thread(upstream, worker_shared))
            .map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            shared,
            thread: Some(thread),
            can_seek,
            can_pace,
            can_pause,
            size,
            mtime,
            pts_delay,
            content_type,
        })
    }

    /// Reads up to `buf.len()` bytes from the prefetch buffer (`Read` in `prefetch.c`).
    ///
    /// Returns `Ok(0)` on EOF, when `buf.is_empty()`, or when an upstream error occurred.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }

        let mut state = self.shared.lock_state();
        if state.paused {
            state.paused = false;
            self.shared.wait_space.notify_one();
        }

        let mut copy;
        loop {
            let (level, eof) = state.buffer_level();
            copy = level;
            if copy != 0 || eof {
                break;
            }
            if state.error || state.killed || self.shared.interrupt.is_killed() {
                return Ok(0);
            }
            state = match self.shared.wait_data.wait(state) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
        }

        let offset = (state.stream_offset % state.buffer_size as u64) as usize;
        if copy > buf.len() {
            copy = buf.len();
        }
        // Do not step past the sharp edge of the circular buffer.
        if offset + copy > state.buffer_size {
            copy = state.buffer_size - offset;
        }

        buf[..copy].copy_from_slice(&state.buffer[offset..offset + copy]);
        state.stream_offset += copy as u64;
        self.shared.wait_space.notify_one();
        Ok(copy)
    }

    /// Updates the downstream read cursor (`Seek` in `prefetch.c`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let mut state = self.shared.lock_state();
        state.stream_offset = offset;
        state.error = false;
        self.shared.wait_space.notify_one();
        Ok(())
    }

    /// Dispatches a stream control query (`Control` in `prefetch.c`).
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        match query {
            StreamQuery::CanSeek => Ok(StreamControlReply::Bool(self.can_seek)),
            StreamQuery::CanFastSeek => Ok(StreamControlReply::Bool(false)),
            StreamQuery::CanPause => Ok(StreamControlReply::Bool(self.can_pause)),
            StreamQuery::CanControlPace => Ok(StreamControlReply::Bool(self.can_pace)),
            StreamQuery::GetSize => self
                .size
                .map(StreamControlReply::Size)
                .ok_or_else(|| VlcError::Generic("stream size unknown".to_string())),
            StreamQuery::GetMTime => self
                .mtime
                .map(StreamControlReply::MTime)
                .ok_or_else(|| VlcError::Generic("stream mtime unknown".to_string())),
            StreamQuery::GetPtsDelay => Ok(StreamControlReply::PtsDelay(self.pts_delay)),
            StreamQuery::GetTitleInfo
            | StreamQuery::GetTitle
            | StreamQuery::GetSeekpoint
            | StreamQuery::GetMeta => Err(VlcError::Generic("unsupported query".to_string())),
            StreamQuery::GetContentType => self
                .content_type
                .clone()
                .map(StreamControlReply::ContentType)
                .ok_or_else(|| VlcError::Generic("content type unknown".to_string())),
            StreamQuery::GetSignal | StreamQuery::GetTags | StreamQuery::GetType => {
                Err(VlcError::Generic("unsupported query".to_string()))
            }
            StreamQuery::SetPauseState(paused) => {
                let mut state = self.shared.lock_state();
                state.paused = paused;
                self.shared.wait_space.notify_one();
                Ok(StreamControlReply::Ack)
            }
            StreamQuery::SetTitle(_) | StreamQuery::SetSeekpoint(_) => {
                Err(VlcError::Generic("unsupported query".to_string()))
            }
            StreamQuery::SetPrivateIdState { id, state: enabled } => {
                let mut state = self.shared.lock_state();
                state
                    .controls
                    .push_back(StreamCtrl::SetPrivateIdState { id, state: enabled });
                self.shared.wait_space.notify_one();
                Ok(StreamControlReply::Ack)
            }
            StreamQuery::SetPrivateIdCa | StreamQuery::GetPrivateIdState(_) => {
                Err(VlcError::Generic("unsupported query".to_string()))
            }
            StreamQuery::Other(code) => Err(VlcError::Generic(format!(
                "unimplemented query ({code}) in control"
            ))),
        }
    }

    /// Returns a point-in-time snapshot of the prefetch buffer state.
    pub fn stats(&self) -> PrefetchStats {
        let state = self.shared.lock_state();
        PrefetchStats {
            buffer_offset: state.buffer_offset,
            stream_offset: state.stream_offset,
            buffer_length: state.buffer_length,
            buffer_size: state.buffer_size,
            eof: state.eof,
            error: state.error,
            paused: state.paused,
        }
    }

    /// Signals shutdown and waits for the worker thread to exit (`Close` in `prefetch.c`).
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut state = self.shared.lock_state();
            state.killed = true;
            self.shared.interrupt.kill();
            self.shared.wait_space.notify_all();
            self.shared.wait_data.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PrefetchStream {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Worker loop (`Thread` in `prefetch.c`).
fn prefetch_thread<S: UpstreamStream>(mut upstream: S, shared: Arc<PrefetchShared>) {
    let mut paused = false;
    let mut scratch: Vec<u8> = Vec::new();

    let mut state = shared.lock_state();
    while !state.killed && !shared.interrupt.is_killed() {
        if let Some(ctrl) = state.controls.pop_front() {
            drop(state);
            match ctrl {
                StreamCtrl::SetPrivateIdState {
                    id,
                    state: enabled,
                } => {
                    let _ = upstream.set_private_id_state(id, enabled);
                }
            }
            state = shared.lock_state();
            continue;
        }

        if state.paused != paused {
            paused = state.paused;
            drop(state);
            let _ = upstream.set_pause_state(paused);
            state = shared.lock_state();
            continue;
        }

        if paused || state.error {
            state = match shared.wait_space.wait(state) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            continue;
        }

        let stream_offset = state.stream_offset;

        if stream_offset < state.buffer_offset {
            // Need to seek backward.
            if !state.can_seek {
                state.error = true;
                shared.wait_data.notify_all();
                continue;
            }
            drop(state);
            let seek_res = upstream.seek(stream_offset);
            state = shared.lock_state();
            if seek_res.is_ok() {
                state.buffer_offset = stream_offset;
                state.buffer_length = 0;
                state.eof = false;
            } else {
                state.error = true;
                shared.wait_data.notify_all();
            }
            continue;
        }

        if state.eof {
            // Do not attempt to read at EOF - would busy loop.
            state = match shared.wait_space.wait(state) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            continue;
        }

        // As long as there is space, the buffer will retain already read
        // ("historical") data. Unread data is given precedence if full.
        let history = stream_offset - state.buffer_offset;

        // If upstream supports seeking and downstream offset is far beyond
        // the upstream offset, attempt to skip forward.
        let skip_threshold =
            (state.buffer_length as u64).saturating_add(state.seek_threshold as u64);
        if state.can_seek && history > state.buffer_length as u64 && history >= skip_threshold {
            drop(state);
            let seek_res = upstream.seek(stream_offset);
            state = shared.lock_state();
            if seek_res.is_ok() {
                state.buffer_offset = stream_offset;
                state.buffer_length = 0;
                state.eof = false;
            } else {
                state.error = true;
                shared.wait_data.notify_all();
            }
            continue;
        }

        let free = state.buffer_size.saturating_sub(state.buffer_length);
        let reclaimable = history.min(state.buffer_length as u64) as usize;
        let mut len = free.saturating_add(reclaimable);
        if len == 0 {
            // Buffer is full of unread data; wait for downstream reads.
            state = match shared.wait_space.wait(state) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            continue;
        }

        let offset =
            ((state.buffer_offset + state.buffer_length as u64) % state.buffer_size as u64) as usize;
        // Do not step past the sharp edge of the circular buffer.
        if offset + len > state.buffer_size {
            len = state.buffer_size - offset;
        }
        let read_len = len.min(MAX_THREAD_READ_CHUNK);
        if scratch.len() < read_len {
            scratch.resize(read_len, 0);
        }

        drop(state);
        let read_res = upstream.read_partial(&mut scratch[..read_len]);
        state = shared.lock_state();

        match read_res {
            Ok(0) | Err(VlcError::Eof) => {
                state.eof = true;
                shared.wait_data.notify_all();
            }
            Err(_) => {
                // Transient error or interrupt: loop back to check state.
                continue;
            }
            Ok(n) => {
                let copied = n.min(read_len);
                // Discard only the exact amount of historical data needed to
                // accommodate the newly read bytes, preserving history on EOF
                // or short reads.
                let new_len = state.buffer_length + copied;
                if new_len > state.buffer_size {
                    let discard = new_len - state.buffer_size;
                    state.buffer_offset += discard as u64;
                    state.buffer_length -= discard;
                }
                state.buffer[offset..offset + copied].copy_from_slice(&scratch[..copied]);
                state.buffer_length += copied;
                shared.wait_data.notify_all();
            }
        }
    }

    state.error = true;
    shared.wait_data.notify_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Clone, Default)]
    struct MockEvents {
        inner: Arc<(Mutex<MockLog>, Condvar)>,
    }

    #[derive(Default)]
    struct MockLog {
        seeks: Vec<u64>,
        pause_states: Vec<bool>,
        private_id_states: Vec<(i32, bool)>,
    }

    impl MockEvents {
        fn record_seek(&self, offset: u64) {
            let mut log = self.inner.0.lock().unwrap();
            log.seeks.push(offset);
            self.inner.1.notify_all();
        }

        fn record_pause(&self, paused: bool) {
            let mut log = self.inner.0.lock().unwrap();
            log.pause_states.push(paused);
            self.inner.1.notify_all();
        }

        fn record_private_id(&self, id: i32, state: bool) {
            let mut log = self.inner.0.lock().unwrap();
            log.private_id_states.push((id, state));
            self.inner.1.notify_all();
        }

        fn wait_until<F>(&self, pred: F) -> bool
        where
            F: Fn(&MockLog) -> bool,
        {
            let guard = self.inner.0.lock().unwrap();
            let (guard, result) = self
                .inner
                .1
                .wait_timeout_while(guard, Duration::from_millis(500), |log| !pred(log))
                .unwrap();
            pred(&guard) && !result.timed_out()
        }
    }

    struct MockUpstream {
        data: Vec<u8>,
        pos: usize,
        max_chunk: usize,
        can_seek: bool,
        can_fast_seek: bool,
        can_pause: bool,
        can_pace: bool,
        has_private_id: bool,
        fail_seek: bool,
        report_size: bool,
        mtime: Option<u64>,
        pts_delay: VlcTick,
        content_type: Option<String>,
        events: MockEvents,
    }

    impl MockUpstream {
        fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                pos: 0,
                max_chunk: 7,
                can_seek: true,
                can_fast_seek: false,
                can_pause: true,
                can_pace: true,
                has_private_id: false,
                fail_seek: false,
                report_size: true,
                mtime: Some(1_700_000_000),
                pts_delay: vlc_tick_from_ms(300),
                content_type: Some("application/octet-stream".to_string()),
                events: MockEvents::default(),
            }
        }
    }

    impl UpstreamStream for MockUpstream {
        fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let avail = self.data.len() - self.pos;
            let n = avail.min(buf.len()).min(self.max_chunk);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            self.events.record_seek(offset);
            if self.fail_seek || offset > self.data.len() as u64 {
                return Err(VlcError::Io("seek failed".to_string()));
            }
            self.pos = offset as usize;
            Ok(())
        }

        fn can_seek(&self) -> bool {
            self.can_seek
        }

        fn can_fast_seek(&self) -> bool {
            self.can_fast_seek
        }

        fn can_pause(&self) -> bool {
            self.can_pause
        }

        fn can_pace(&self) -> bool {
            self.can_pace
        }

        fn size(&self) -> Option<u64> {
            if self.report_size {
                Some(self.data.len() as u64)
            } else {
                None
            }
        }

        fn mtime(&self) -> Option<u64> {
            self.mtime
        }

        fn pts_delay(&self) -> VlcTick {
            self.pts_delay
        }

        fn content_type(&self) -> Option<String> {
            self.content_type.clone()
        }

        fn get_private_id_state(&self, _id: i32) -> VlcResult<bool> {
            if self.has_private_id {
                Ok(false)
            } else {
                Err(VlcError::Unsupported("none".to_string()))
            }
        }

        fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
            self.events.record_pause(paused);
            Ok(())
        }

        fn set_private_id_state(&mut self, id: i32, state: bool) -> VlcResult<()> {
            self.events.record_private_id(id, state);
            Ok(())
        }
    }

    fn read_exact_or_eof(stream: &mut PrefetchStream, out: &mut [u8]) -> usize {
        let mut total = 0;
        while total < out.len() {
            let n = stream.read(&mut out[total..]).unwrap();
            if n == 0 {
                break;
            }
            total += n;
        }
        total
    }

    #[test]
    fn open_rejects_fastseek_and_pid_filtered_and_clamps_options() {
        let cfg = PrefetchConfig::from_vlc_options(1, -10).unwrap();
        assert_eq!(cfg.buffer_size, (MIN_PREFETCH_BUFFER_SIZE_KIB as usize) << 10);
        assert_eq!(cfg.seek_threshold, 0);
        assert!(PrefetchConfig::with_buffer_bytes(0, 0).is_err());

        let mut fast = MockUpstream::new(vec![1, 2, 3, 4]);
        fast.can_fast_seek = true;
        assert!(matches!(
            PrefetchStream::open(fast, PrefetchConfig::default()),
            Err(VlcError::Unsupported(_))
        ));

        let mut pid = MockUpstream::new(vec![1, 2, 3, 4]);
        pid.has_private_id = true;
        assert!(matches!(
            PrefetchStream::open(pid, PrefetchConfig::default()),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn circular_buffer_retains_history_for_backward_seek_and_wraps_cleanly() {
        let payload: Vec<u8> = (0..64u8).collect();

        // Part 1: with buffer_size == payload.len(), entire history is retained
        // so backward seek does not trigger any upstream seek.
        let mut upstream = MockUpstream::new(payload.clone());
        upstream.can_seek = false;
        upstream.report_size = false;
        let events = upstream.events.clone();

        let cfg = PrefetchConfig::with_buffer_bytes(64, 8).unwrap();
        let mut stream = PrefetchStream::open(upstream, cfg).unwrap();

        let mut buf = [0u8; 24];
        assert_eq!(read_exact_or_eof(&mut stream, &mut buf), 24);
        assert_eq!(&buf, &payload[0..24]);

        stream.seek(8).unwrap();
        let mut back = [0u8; 56];
        assert_eq!(read_exact_or_eof(&mut stream, &mut back), 56);
        assert_eq!(&back, &payload[8..64]);

        let mut eof_buf = [0u8; 8];
        assert_eq!(stream.read(&mut eof_buf).unwrap(), 0);
        assert!(events.inner.0.lock().unwrap().seeks.is_empty());
        stream.close();

        // Part 2: small ring buffer (16 bytes) wraps multiple times across 64 bytes.
        let mut wrap_upstream = MockUpstream::new(payload.clone());
        wrap_upstream.can_seek = false;
        wrap_upstream.report_size = false;
        let mut wrap_stream =
            PrefetchStream::open(wrap_upstream, PrefetchConfig::with_buffer_bytes(16, 4).unwrap())
                .unwrap();
        let mut all = [0u8; 64];
        assert_eq!(read_exact_or_eof(&mut wrap_stream, &mut all), 64);
        assert_eq!(&all, &payload[..]);
        wrap_stream.close();
    }

    #[test]
    fn forward_seek_threshold_and_backward_seek_beyond_history() {
        let payload: Vec<u8> = (0..=255u8).collect();
        let mut upstream = MockUpstream::new(payload.clone());
        upstream.max_chunk = 5;
        let events = upstream.events.clone();

        let cfg = PrefetchConfig::with_buffer_bytes(16, 8).unwrap();
        let mut stream = PrefetchStream::open(upstream, cfg).unwrap();

        let mut head = [0u8; 8];
        assert_eq!(read_exact_or_eof(&mut stream, &mut head), 8);
        assert_eq!(&head, &payload[0..8]);

        // Jump far forward: history (128) >= buffer_size (16) + seek_threshold (8).
        stream.seek(128).unwrap();
        let mut mid = [0u8; 16];
        assert_eq!(read_exact_or_eof(&mut stream, &mut mid), 16);
        assert_eq!(&mid, &payload[128..144]);

        // Jump backward before current buffer_offset (128).
        stream.seek(4).unwrap();
        let mut back = [0u8; 12];
        assert_eq!(read_exact_or_eof(&mut stream, &mut back), 12);
        assert_eq!(&back, &payload[4..16]);

        let seeks = events.inner.0.lock().unwrap().seeks.clone();
        assert!(seeks.contains(&128));
        assert!(seeks.contains(&4));
        stream.close();
    }

    #[test]
    fn control_queries_pause_and_private_id_forwarding() {
        let upstream = MockUpstream::new((0..64u8).collect());
        let events = upstream.events.clone();
        let mut stream =
            PrefetchStream::open(upstream, PrefetchConfig::with_buffer_bytes(32, 8).unwrap())
                .unwrap();

        assert_eq!(
            stream.control(StreamQuery::CanSeek).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            stream.control(StreamQuery::CanFastSeek).unwrap(),
            StreamControlReply::Bool(false)
        );
        assert_eq!(
            stream.control(StreamQuery::CanPause).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            stream.control(StreamQuery::CanControlPace).unwrap(),
            StreamControlReply::Bool(true)
        );
        assert_eq!(
            stream.control(StreamQuery::GetSize).unwrap(),
            StreamControlReply::Size(64)
        );
        assert_eq!(
            stream.control(StreamQuery::GetMTime).unwrap(),
            StreamControlReply::MTime(1_700_000_000)
        );
        assert_eq!(
            stream.control(StreamQuery::GetPtsDelay).unwrap(),
            StreamControlReply::PtsDelay(vlc_tick_from_ms(300))
        );
        assert_eq!(
            stream.control(StreamQuery::GetContentType).unwrap(),
            StreamControlReply::ContentType("application/octet-stream".to_string())
        );
        assert!(stream.control(StreamQuery::GetMeta).is_err());

        stream
            .control(StreamQuery::SetPrivateIdState {
                id: 42,
                state: true,
            })
            .unwrap();
        assert!(events.wait_until(|log| log.private_id_states == vec![(42, true)]));

        stream.control(StreamQuery::SetPauseState(true)).unwrap();
        assert!(events.wait_until(|log| log.pause_states == vec![true]));

        // Reading while paused clears pause state and resumes upstream.
        let mut buf = [0u8; 4];
        assert_eq!(read_exact_or_eof(&mut stream, &mut buf), 4);
        assert_eq!(&buf, &[0, 1, 2, 3]);
        assert!(events.wait_until(|log| log.pause_states == vec![true, false]));
        stream.close();
    }

    #[test]
    fn failed_seek_sets_error_until_next_seek_clears_it() {
        let payload: Vec<u8> = (0..64u8).collect();
        let mut upstream = MockUpstream::new(payload.clone());
        upstream.fail_seek = true;

        let mut stream =
            PrefetchStream::open(upstream, PrefetchConfig::with_buffer_bytes(16, 4).unwrap())
                .unwrap();

        // Seek far forward triggers upstream seek, which fails.
        stream.seek(48).unwrap();
        let mut buf = [0u8; 8];
        assert_eq!(stream.read(&mut buf).unwrap(), 0);
        assert!(stream.stats().error);

        // Seeking back into offset 0 clears error and lets bytes be read.
        stream.seek(0).unwrap();
        let n = stream.read(&mut buf[..1]).unwrap();
        assert_eq!(n, 1);
        assert_eq!(buf[0], 0);
        assert!(!stream.stats().error);
        stream.close();
    }

    #[test]
    fn zero_seek_threshold_reads_sequentially_and_seeks_forward_without_looping() {
        let payload: Vec<u8> = (0..64u8).collect();
        let upstream = MockUpstream::new(payload.clone());
        let events = upstream.events.clone();

        let cfg = PrefetchConfig::with_buffer_bytes(16, 0).unwrap();
        let mut stream = PrefetchStream::open(upstream, cfg).unwrap();

        let mut head = [0u8; 8];
        assert_eq!(read_exact_or_eof(&mut stream, &mut head), 8);
        assert_eq!(&head, &payload[0..8]);
        assert!(events.inner.0.lock().unwrap().seeks.is_empty());

        stream.seek(40).unwrap();
        let mut tail = [0u8; 16];
        assert_eq!(read_exact_or_eof(&mut stream, &mut tail), 16);
        assert_eq!(&tail, &payload[40..56]);
        assert!(events.inner.0.lock().unwrap().seeks.contains(&40));
        stream.close();
    }
}
