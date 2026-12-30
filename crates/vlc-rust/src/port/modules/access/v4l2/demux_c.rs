//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/demux.c` (V4L2 raw video demux module).
//!
//! Upstream provenance:
//! - Source file: `modules/access/v4l2/demux.c` (~374 LOC)
//! - Copyright (C) 2002-2011 VLC authors and VideoLAN
//! - Authors: Benjamin Pracht, Richard Hosking, Antoine Cellerier, Dennis Lou
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module ports the V4L2 video capture demuxer lifecycle (`DemuxOpen`, `DemuxClose`),
//! video initialization (`InitVideo`), demux control queries (`DemuxControl`), and both
//! memory-mapped (`MmapThread`) and read/write (`ReadThread`) polling loops into
//! self-contained safe pure Rust using `std` and `crate::prelude::*`.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Configuration option prefix from `modules/access/v4l2/v4l2.h` (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "v4l2-";

/// V4L2 video device option name (`CFG_PREFIX "dev"`).
pub const CFG_DEV: &str = "v4l2-dev";

/// V4L2 VBI device option name (`CFG_PREFIX "vbidev"`).
pub const CFG_VBIDEV: &str = "v4l2-vbidev";

/// Live caching option name (`"live-caching"`).
pub const OPT_LIVE_CACHING: &str = "live-caching";

/// Default live caching delay in milliseconds (`300` ms).
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// V4L2 capability flag for `read()`/`write()` I/O (`V4L2_CAP_READWRITE`).
pub const V4L2_CAP_READWRITE: u32 = 0x0100_0000;

/// V4L2 capability flag for streaming `mmap()` I/O (`V4L2_CAP_STREAMING`).
pub const V4L2_CAP_STREAMING: u32 = 0x0400_0000;

/// Poll flag: data available to read (`POLLIN`).
pub const POLLIN: i16 = 0x0001;

/// Poll flag: error condition (`POLLERR`).
pub const POLLERR: i16 = 0x0008;

/// Poll flag: hung up (`POLLHUP`).
pub const POLLHUP: i16 = 0x0010;

/// Poll flag: invalid polling request (`POLLNVAL`).
pub const POLLNVAL: i16 = 0x0020;

/// Combined poll error mask (`POLLERR | POLLHUP | POLLNVAL`).
pub const POLL_ERROR_MASK: i16 = POLLERR | POLLHUP | POLLNVAL;

/// Thread name used by `MmapThread` (`vlc_thread_set_name("vlc-axs-v4lmmap")`).
pub const THREAD_NAME_MMAP: &str = "vlc-axs-v4lmmap";

/// Thread name used by `ReadThread` (`vlc_thread_set_name("vlc-axs-v4l")`).
pub const THREAD_NAME_READ: &str = "vlc-axs-v4l";

/// Standard POSIX `EINTR` errno value for interrupted `poll()` calls.
pub const ERRNO_EINTR: i32 = 4;

/// Converts a sample count and sample rate to VLC ticks (`vlc_tick_from_samples`).
///
/// Mirrors `CLOCK_FREQ * samples / samp_rate` from `include/vlc_tick.h`, returning
/// [`VLC_TICK_INVALID`] when `samp_rate == 0`.
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return VLC_TICK_INVALID;
    }
    let num = (CLOCK_FREQ as i128).saturating_mul(samples as i128);
    let val = num / (samp_rate as i128);
    if val > i64::MAX as i128 {
        i64::MAX
    } else if val < i64::MIN as i128 {
        i64::MIN
    } else {
        val as i64
    }
}

/// Diagnostic log level emitted by the V4L2 demuxer (`msg_Dbg` / `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2LogLevel {
    Debug,
    Error,
}

/// Structured diagnostic log entry corresponding to `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2LogEntry {
    pub level: V4l2LogLevel,
    pub message: String,
}

impl V4l2LogEntry {
    pub fn debug(message: impl Into<String>) -> Self {
        Self {
            level: V4l2LogLevel::Debug,
            message: message.into(),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            level: V4l2LogLevel::Error,
            message: message.into(),
        }
    }
}

/// Capture I/O method selected by `InitVideo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2CaptureMethod {
    /// Streaming memory-mapped buffers (`V4L2_CAP_STREAMING`, `MmapThread`).
    Mmap,
    /// `v4l2_read()` loop (`V4L2_CAP_READWRITE`, `ReadThread`).
    ReadWrite,
}

impl V4l2CaptureMethod {
    /// Returns the upstream VLC worker thread name for this capture method.
    pub const fn thread_name(self) -> &'static str {
        match self {
            Self::Mmap => THREAD_NAME_MMAP,
            Self::ReadWrite => THREAD_NAME_READ,
        }
    }
}

/// Opaque elementary stream identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub u64);

/// Opaque V4L2 controls handle (`vlc_v4l2_ctrl_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct V4l2ControlsHandle(pub u64);

/// VBI capture device descriptor (`vlc_v4l2_vbi_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct V4l2VbiHandle {
    pub id: u64,
    pub fd: i32,
}

/// Memory-mapped buffer pool metadata (`struct vlc_v4l2_buffers *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2MmapPool {
    pub fd: i32,
    pub count: usize,
}

/// Video elementary stream format returned by `SetupVideo` (`es_format_t` video subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2VideoFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for V4l2VideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc(0),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

/// Output of `SetupVideo` (`es_fmt`, `blocksize`, `block_flags`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2SetupVideoResult {
    pub es_fmt: V4l2VideoFormat,
    pub blocksize: u32,
    pub block_flags: u32,
}

/// Poll file descriptor entry (`struct pollfd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

impl V4l2PollFd {
    pub const fn new(fd: i32, events: i16) -> Self {
        Self {
            fd,
            events,
            revents: 0,
        }
    }
}

/// Outcome of polling file descriptors (`poll(ufd, numfds, -1)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2PollOutcome {
    /// One or more descriptors have events populated in `revents`.
    Ready,
    /// Poll was interrupted (`errno == EINTR`).
    Interrupted,
    /// Poll failed with a non-`EINTR` errno code.
    Error(i32),
}

/// Action returned by a single iteration of `MmapThread` or `ReadThread`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PollLoopAction {
    /// Continue polling in the capture loop.
    Continue,
    /// Retry immediately because `poll` returned `EINTR`.
    RetryOnEintr,
    /// Terminate the capture loop (device error or unrecoverable poll error).
    Break,
}

/// Demuxer control queries handled by `DemuxControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DemuxControlQuery {
    /// `DEMUX_CAN_PAUSE`
    CanPause,
    /// `DEMUX_CAN_SEEK`
    CanSeek,
    /// `DEMUX_CAN_CONTROL_PACE`
    CanControlPace,
    /// `DEMUX_GET_PTS_DELAY`
    GetPtsDelay,
    /// `DEMUX_GET_TIME`
    GetTime,
    /// Any other unhandled query code.
    Other(i32),
}

/// Demuxer control query response produced by `DemuxControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2DemuxControlReply {
    Bool(bool),
    Tick(VlcTick),
}

/// Abstract platform/V4L2 driver boundary used by `demux.c`.
///
/// Mirrors the external functions declared in `v4l2.h` and `vlc_demux.h` without
/// coupling this pure-Rust port to OS-specific syscalls or sibling unported files.
pub trait V4l2DemuxBackend {
    /// `ParseMRL(obj, demux->psz_location)`
    fn parse_mrl(&mut self, location: &str);

    /// `var_InheritString(obj, name)`
    fn inherit_string(&self, name: &str) -> Option<String>;

    /// `var_InheritInteger(demux, name)`
    fn inherit_integer(&self, name: &str) -> i64;

    /// `OpenDevice(obj, path, &caps)` returning `(fd, caps)`.
    fn open_device(&mut self, path: &str) -> VlcResult<(i32, u32)>;

    /// `v4l2_close(fd)`
    fn close_device(&mut self, fd: i32);

    /// `SetupVideo(VLC_OBJECT(demux), fd, caps, &es_fmt, &sys->blocksize, &sys->block_flags)`
    fn setup_video(&mut self, fd: i32, caps: u32) -> VlcResult<V4l2SetupVideoResult>;

    /// `StartMmap(VLC_OBJECT(demux), fd)` returning the mapped buffer pool.
    fn start_mmap(&mut self, fd: i32) -> VlcResult<V4l2MmapPool>;

    /// `StopMmap(sys->pool)`
    fn stop_mmap(&mut self, pool: V4l2MmapPool);

    /// `GrabVideo(VLC_OBJECT(demux), sys->pool)`
    fn grab_video(&mut self, pool: V4l2MmapPool) -> Option<VlcFrame>;

    /// `v4l2_read(fd, buf, buf.len())`.
    ///
    /// When `buf` is empty, corresponds to `v4l2_read(fd, NULL, 0)` (discard frame).
    fn read_video(&mut self, fd: i32, buf: &mut [u8]) -> Result<usize, i32>;

    /// `OpenVBI(demux, vbi_path)`
    fn open_vbi(&mut self, path: &str) -> Option<V4l2VbiHandle>;

    /// `GrabVBI(demux, sys->vbi)`
    fn grab_vbi(&mut self, vbi: V4l2VbiHandle);

    /// `CloseVBI(sys->vbi)`
    fn close_vbi(&mut self, vbi: V4l2VbiHandle);

    /// `ControlsInit(vlc_object_parent(obj), fd)`
    fn controls_init(&mut self, fd: i32) -> Option<V4l2ControlsHandle>;

    /// `ControlsDeinit(vlc_object_parent(obj), sys->controls)`
    fn controls_deinit(&mut self, controls: V4l2ControlsHandle);

    /// `es_out_Add(demux->out, &es_fmt)`
    fn es_out_add(&mut self, fmt: &V4l2VideoFormat) -> EsOutId;

    /// `es_out_SetPCR(demux->out, pcr)`
    fn es_out_set_pcr(&mut self, pcr: VlcTick);

    /// `es_out_Send(demux->out, sys->es, block)`
    fn es_out_send(&mut self, es: EsOutId, frame: VlcFrame);

    /// `poll(ufd, numfds, timeout_ms)`
    fn poll_fds(&mut self, fds: &mut [V4l2PollFd], timeout_ms: i32) -> V4l2PollOutcome;

    /// `vlc_tick_now()`
    fn tick_now(&self) -> VlcTick;

    /// Maximum single read buffer size allowed before simulating `block_Alloc` failure.
    /// Defaults to `usize::MAX` (only constrained by allocator `try_reserve_exact`).
    fn max_alloc_bytes(&self) -> usize {
        usize::MAX
    }
}

/// Internal state mirroring `demux_sys_t` in `modules/access/v4l2/demux.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2DemuxSys {
    pub fd: i32,
    pub method: V4l2CaptureMethod,
    pub pool: Option<V4l2MmapPool>,
    pub blocksize: u32,
    pub block_flags: u32,
    pub es: EsOutId,
    pub controls: Option<V4l2ControlsHandle>,
    pub start: VlcTick,
    pub interval: VlcTick,
    pub vbi: Option<V4l2VbiHandle>,
}

/// Error formatted similarly to `vlc_strerror_c(errno)`.
fn format_poll_error(errno: i32) -> String {
    match errno {
        ERRNO_EINTR => "Interrupted system call".to_string(),
        other => format!("errno {other}"),
    }
}

/// Allocates a `Vec<u8>` of `size` zeroed bytes without panicking on OOM or cap overflow.
fn try_alloc_block(size: u32, max_bytes: usize) -> Option<Vec<u8>> {
    let len = usize::try_from(size).ok()?;
    if len > max_bytes {
        return None;
    }
    let mut buf = Vec::new();
    buf.try_reserve_exact(len).ok()?;
    buf.resize(len, 0);
    Some(buf)
}

/// Builds the `pollfd` slice for `MmapThread` / `ReadThread` (`ufd[0]` video, optional `ufd[1]` VBI).
pub fn build_poll_fds(sys: &V4l2DemuxSys) -> Vec<V4l2PollFd> {
    let mut ufd = Vec::with_capacity(if sys.vbi.is_some() { 2 } else { 1 });
    ufd.push(V4l2PollFd::new(sys.fd, POLLIN));
    if let Some(vbi) = sys.vbi {
        ufd.push(V4l2PollFd::new(vbi.fd, POLLIN));
    }
    ufd
}

/// Executes a single iteration of `MmapThread` against `backend`.
pub fn step_mmap<B: V4l2DemuxBackend>(
    sys: &V4l2DemuxSys,
    backend: &mut B,
    logs: &mut Vec<V4l2LogEntry>,
) -> PollLoopAction {
    let mut ufd = build_poll_fds(sys);
    match backend.poll_fds(&mut ufd, -1) {
        V4l2PollOutcome::Interrupted => return PollLoopAction::RetryOnEintr,
        V4l2PollOutcome::Error(err) => {
            if err == ERRNO_EINTR {
                return PollLoopAction::RetryOnEintr;
            }
            logs.push(V4l2LogEntry::error(format!(
                "poll error: {}",
                format_poll_error(err)
            )));
            return PollLoopAction::Break;
        }
        V4l2PollOutcome::Ready => {}
    }

    if (ufd[0].revents & POLL_ERROR_MASK) != 0 {
        logs.push(V4l2LogEntry::error("device unavailable"));
        return PollLoopAction::Break;
    }

    if (ufd[0].revents & POLLIN) != 0 {
        if let Some(pool) = sys.pool {
            if let Some(mut block) = backend.grab_video(pool) {
                block.flags |= sys.block_flags;
                backend.es_out_set_pcr(block.pts);
                backend.es_out_send(sys.es, block);
            }
        }
    }

    if let (Some(vbi), Some(vbi_fd)) = (sys.vbi, ufd.get(1)) {
        if (vbi_fd.revents & POLL_ERROR_MASK) != 0 {
            logs.push(V4l2LogEntry::error("VBI device unavailable"));
            return PollLoopAction::Break;
        }
        if (vbi_fd.revents & POLLIN) != 0 {
            backend.grab_vbi(vbi);
        }
    }

    PollLoopAction::Continue
}

/// Executes a single iteration of `ReadThread` against `backend`.
pub fn step_read<B: V4l2DemuxBackend>(
    sys: &V4l2DemuxSys,
    backend: &mut B,
    logs: &mut Vec<V4l2LogEntry>,
) -> PollLoopAction {
    let mut ufd = build_poll_fds(sys);
    match backend.poll_fds(&mut ufd, -1) {
        V4l2PollOutcome::Interrupted => return PollLoopAction::RetryOnEintr,
        V4l2PollOutcome::Error(err) => {
            if err == ERRNO_EINTR {
                return PollLoopAction::RetryOnEintr;
            }
            logs.push(V4l2LogEntry::error(format!(
                "poll error: {}",
                format_poll_error(err)
            )));
            return PollLoopAction::Break;
        }
        V4l2PollOutcome::Ready => {}
    }

    if (ufd[0].revents & POLL_ERROR_MASK) != 0 {
        logs.push(V4l2LogEntry::error("device unavailable"));
        return PollLoopAction::Break;
    }

    if (ufd[0].revents & POLLIN) != 0 {
        let Some(mut buf) = try_alloc_block(sys.blocksize, backend.max_alloc_bytes()) else {
            logs.push(V4l2LogEntry::error(format!(
                "read error: cannot allocate a {} byte block",
                sys.blocksize
            )));
            let _ = backend.read_video(sys.fd, &mut []);
            return PollLoopAction::Continue;
        };

        let pts = backend.tick_now();
        let flags = sys.block_flags;

        if let Ok(read_bytes) = backend.read_video(sys.fd, &mut buf) {
            buf.truncate(read_bytes);
            let mut frame = VlcFrame::new(buf);
            frame.pts = pts;
            frame.dts = pts;
            frame.flags = flags;
            backend.es_out_set_pcr(frame.pts);
            backend.es_out_send(sys.es, frame);
        }
    }

    if let (Some(vbi), Some(vbi_fd)) = (sys.vbi, ufd.get(1)) {
        if (vbi_fd.revents & POLL_ERROR_MASK) != 0 {
            logs.push(V4l2LogEntry::error("VBI device error"));
            return PollLoopAction::Break;
        }
        if (vbi_fd.revents & POLLIN) != 0 {
            backend.grab_vbi(vbi);
        }
    }

    PollLoopAction::Continue
}

/// Pure-Rust port of `DemuxControl` in `modules/access/v4l2/demux.c`.
pub fn demux_control<B: V4l2DemuxBackend>(
    sys: &V4l2DemuxSys,
    backend: &B,
    query: V4l2DemuxControlQuery,
) -> VlcResult<V4l2DemuxControlReply> {
    match query {
        V4l2DemuxControlQuery::CanPause
        | V4l2DemuxControlQuery::CanSeek
        | V4l2DemuxControlQuery::CanControlPace => Ok(V4l2DemuxControlReply::Bool(false)),
        V4l2DemuxControlQuery::GetPtsDelay => {
            let mut pd = vlc_tick_from_ms(backend.inherit_integer(OPT_LIVE_CACHING));
            if pd > sys.interval {
                pd = sys.interval;
            }
            Ok(V4l2DemuxControlReply::Tick(pd))
        }
        V4l2DemuxControlQuery::GetTime => {
            let elapsed = backend.tick_now().saturating_sub(sys.start);
            Ok(V4l2DemuxControlReply::Tick(elapsed))
        }
        V4l2DemuxControlQuery::Other(code) => Err(VlcError::Generic(format!(
            "unsupported demux control query {code}"
        ))),
    }
}

/// Pure-Rust representation of an active V4L2 demux instance (`demux_t` + `demux_sys_t`).
pub struct V4l2Demuxer<B: V4l2DemuxBackend> {
    pub sys: V4l2DemuxSys,
    pub backend: Arc<Mutex<B>>,
    pub logs: Arc<Mutex<Vec<V4l2LogEntry>>>,
    pub has_demux_cb: bool,
    cancelled: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    closed: bool,
}

impl<B: V4l2DemuxBackend> fmt::Debug for V4l2Demuxer<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("V4l2Demuxer")
            .field("sys", &self.sys)
            .field("has_demux_cb", &self.has_demux_cb)
            .field("has_worker", &self.worker.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

/// Initializes video capture and constructs `V4l2DemuxSys` (`InitVideo`).
fn init_video_sys<B: V4l2DemuxBackend>(
    backend: &mut B,
    fd: i32,
    caps: u32,
    logs: &mut Vec<V4l2LogEntry>,
) -> VlcResult<V4l2DemuxSys> {
    let setup = backend.setup_video(fd, caps)?;
    if setup.es_fmt.codec.0 == 0 {
        return Err(VlcError::Generic(
            "deferred format to access module (codec == 0)".to_string(),
        ));
    }

    // Matches upstream `vlc_tick_from_samples(es_fmt.video.i_frame_rate, es_fmt.video.i_frame_rate_base)`.
    let interval = vlc_tick_from_samples(
        setup.es_fmt.frame_rate as i64,
        setup.es_fmt.frame_rate_base,
    );
    let es = backend.es_out_add(&setup.es_fmt);

    let (method, pool) = if (caps & V4L2_CAP_STREAMING) != 0 {
        let pool = backend.start_mmap(fd)?;
        logs.push(V4l2LogEntry::debug(format!(
            "streaming with {} memory-mapped buffers",
            pool.count
        )));
        (V4l2CaptureMethod::Mmap, Some(pool))
    } else if (caps & V4L2_CAP_READWRITE) != 0 {
        logs.push(V4l2LogEntry::debug(format!(
            "reading {} bytes at a time",
            setup.blocksize
        )));
        (V4l2CaptureMethod::ReadWrite, None)
    } else {
        logs.push(V4l2LogEntry::error("no supported capture method"));
        return Err(VlcError::Unsupported(
            "no supported capture method".to_string(),
        ));
    };

    let vbi = backend
        .inherit_string(CFG_VBIDEV)
        .and_then(|vbi_path| backend.open_vbi(&vbi_path));

    Ok(V4l2DemuxSys {
        fd,
        method,
        pool,
        blocksize: setup.blocksize,
        block_flags: setup.block_flags,
        es,
        controls: None,
        start: VLC_TICK_INVALID,
        interval,
        vbi,
    })
}

/// Opens a V4L2 demuxer without spawning a background thread (`DemuxOpen` setup phase).
///
/// Useful for deterministic single-threaded execution via [`V4l2Demuxer::step_once`].
pub fn demux_open_no_thread<B: V4l2DemuxBackend>(
    mut backend: B,
    has_es_out: bool,
    location: &str,
) -> VlcResult<V4l2Demuxer<B>> {
    if !has_es_out {
        return Err(VlcError::Generic("demux->out is null".to_string()));
    }

    backend.parse_mrl(location);

    let path = backend
        .inherit_string(CFG_DEV)
        .ok_or_else(|| VlcError::Generic("missing v4l2-dev path".to_string()))?;

    let (fd, caps) = backend.open_device(&path)?;
    if fd == -1 {
        return Err(VlcError::Generic("failed to open V4L2 device".to_string()));
    }

    let mut logs = Vec::new();
    let mut sys = match init_video_sys(&mut backend, fd, caps, &mut logs) {
        Ok(sys) => sys,
        Err(err) => {
            backend.close_device(fd);
            return Err(err);
        }
    };

    sys.controls = backend.controls_init(fd);
    sys.start = backend.tick_now();

    Ok(V4l2Demuxer {
        sys,
        backend: Arc::new(Mutex::new(backend)),
        logs: Arc::new(Mutex::new(logs)),
        has_demux_cb: false,
        cancelled: Arc::new(AtomicBool::new(false)),
        worker: None,
        closed: false,
    })
}

/// Opens a V4L2 demuxer and spawns the named capture worker thread (`DemuxOpen`).
pub fn demux_open<B: V4l2DemuxBackend + Send + 'static>(
    backend: B,
    has_es_out: bool,
    location: &str,
) -> VlcResult<V4l2Demuxer<B>> {
    let mut demuxer = demux_open_no_thread(backend, has_es_out, location)?;

    let sys_snapshot = demuxer.sys.clone();
    let backend_arc = Arc::clone(&demuxer.backend);
    let logs_arc = Arc::clone(&demuxer.logs);
    let cancelled = Arc::clone(&demuxer.cancelled);
    let thread_name = sys_snapshot.method.thread_name().to_string();

    let spawn_res = thread::Builder::new().name(thread_name).spawn(move || {
        while !cancelled.load(Ordering::Acquire) {
            let action = {
                let Ok(mut b) = backend_arc.lock() else {
                    break;
                };
                let Ok(mut l) = logs_arc.lock() else {
                    break;
                };
                match sys_snapshot.method {
                    V4l2CaptureMethod::Mmap => step_mmap(&sys_snapshot, &mut *b, &mut *l),
                    V4l2CaptureMethod::ReadWrite => step_read(&sys_snapshot, &mut *b, &mut *l),
                }
            };
            if action == PollLoopAction::Break {
                break;
            }
        }
    });

    match spawn_res {
        Ok(handle) => {
            demuxer.worker = Some(handle);
            Ok(demuxer)
        }
        Err(err) => {
            // Mirrors InitVideo error rollback + DemuxOpen close_device rollback.
            if let Ok(mut b) = demuxer.backend.lock() {
                if let Some(vbi) = demuxer.sys.vbi.take() {
                    b.close_vbi(vbi);
                }
                if let Some(pool) = demuxer.sys.pool.take() {
                    b.stop_mmap(pool);
                }
                if let Some(controls) = demuxer.sys.controls.take() {
                    b.controls_deinit(controls);
                }
                b.close_device(demuxer.sys.fd);
            }
            demuxer.closed = true;
            Err(VlcError::Io(format!("failed to spawn capture thread: {err}")))
        }
    }
}

impl<B: V4l2DemuxBackend> V4l2Demuxer<B> {
    /// Executes one poll/capture iteration synchronously using the active capture method.
    pub fn step_once(&mut self) -> VlcResult<PollLoopAction> {
        let mut backend = self
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".to_string()))?;
        let mut logs = self
            .logs
            .lock()
            .map_err(|_| VlcError::Generic("logs mutex poisoned".to_string()))?;

        let action = match self.sys.method {
            V4l2CaptureMethod::Mmap => step_mmap(&self.sys, &mut *backend, &mut *logs),
            V4l2CaptureMethod::ReadWrite => step_read(&self.sys, &mut *backend, &mut *logs),
        };
        Ok(action)
    }

    /// Dispatches a demux control query (`DemuxControl`).
    pub fn control(&self, query: V4l2DemuxControlQuery) -> VlcResult<V4l2DemuxControlReply> {
        let backend = self
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".to_string()))?;
        demux_control(&self.sys, &*backend, query)
    }

    /// Signals cancellation, joins any running capture thread, and releases V4L2 resources (`DemuxClose`).
    pub fn close(mut self) {
        self.close_in_place();
    }

    /// Returns a snapshot of accumulated log entries.
    pub fn logs_snapshot(&self) -> Vec<V4l2LogEntry> {
        self.logs
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default()
    }

    fn close_in_place(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.cancelled.store(true, Ordering::Release);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        if let Ok(mut backend) = self.backend.lock() {
            if let Some(pool) = self.sys.pool.take() {
                backend.stop_mmap(pool);
            }
            if let Some(controls) = self.sys.controls.take() {
                backend.controls_deinit(controls);
            }
            backend.close_device(self.sys.fd);
            if let Some(vbi) = self.sys.vbi.take() {
                backend.close_vbi(vbi);
            }
        }
    }
}

impl<B: V4l2DemuxBackend> Drop for V4l2Demuxer<B> {
    fn drop(&mut self) {
        self.close_in_place();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockBackend {
        dev: Option<String>,
        vbi_dev: Option<String>,
        live_caching_ms: i64,
        caps: u32,
        codec: VlcFourcc,
        blocksize: u32,
        block_flags: u32,
        frame_rate: u32,
        frame_rate_base: u32,
        mmap_count: usize,
        now: VlcTick,
        max_alloc: usize,
        poll_script: VecDeque<(V4l2PollOutcome, Vec<i16>)>,
        mmap_frames: VecDeque<VlcFrame>,
        read_chunks: VecDeque<Result<Vec<u8>, i32>>,
        sent_frames: Vec<(EsOutId, VlcFrame)>,
        pcrs: Vec<VlcTick>,
        vbi_grabs: usize,
        closed_fds: Vec<i32>,
        stopped_pools: Vec<V4l2MmapPool>,
        closed_vbi: Vec<V4l2VbiHandle>,
        deinit_controls: Vec<V4l2ControlsHandle>,
        parsed_locations: Vec<String>,
        discard_calls: usize,
        on_hangup: Option<std::sync::mpsc::Sender<()>>,
    }

    impl MockBackend {
        fn new(caps: u32) -> Self {
            Self {
                dev: Some("/dev/video0".to_string()),
                vbi_dev: None,
                live_caching_ms: 300,
                caps,
                codec: VlcFourcc::from_bytes(*b"YUYV"),
                blocksize: 614_400,
                block_flags: 0x1000,
                frame_rate: 1,
                frame_rate_base: 30,
                mmap_count: 4,
                now: vlc_tick_from_sec(10),
                max_alloc: usize::MAX,
                poll_script: VecDeque::new(),
                mmap_frames: VecDeque::new(),
                read_chunks: VecDeque::new(),
                sent_frames: Vec::new(),
                pcrs: Vec::new(),
                vbi_grabs: 0,
                closed_fds: Vec::new(),
                stopped_pools: Vec::new(),
                closed_vbi: Vec::new(),
                deinit_controls: Vec::new(),
                parsed_locations: Vec::new(),
                discard_calls: 0,
                on_hangup: None,
            }
        }
    }

    impl V4l2DemuxBackend for MockBackend {
        fn parse_mrl(&mut self, location: &str) {
            self.parsed_locations.push(location.to_string());
        }

        fn inherit_string(&self, name: &str) -> Option<String> {
            match name {
                CFG_DEV => self.dev.clone(),
                CFG_VBIDEV => self.vbi_dev.clone(),
                _ => None,
            }
        }

        fn inherit_integer(&self, name: &str) -> i64 {
            match name {
                OPT_LIVE_CACHING => self.live_caching_ms,
                _ => 0,
            }
        }

        fn open_device(&mut self, path: &str) -> VlcResult<(i32, u32)> {
            if path.is_empty() {
                Err(VlcError::NotFound("empty path".to_string()))
            } else {
                Ok((42, self.caps))
            }
        }

        fn close_device(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn setup_video(&mut self, _fd: i32, _caps: u32) -> VlcResult<V4l2SetupVideoResult> {
            Ok(V4l2SetupVideoResult {
                es_fmt: V4l2VideoFormat {
                    category: EsCategory::Video,
                    codec: self.codec,
                    width: 640,
                    height: 480,
                    visible_width: 640,
                    visible_height: 480,
                    frame_rate: self.frame_rate,
                    frame_rate_base: self.frame_rate_base,
                    sar_num: 1,
                    sar_den: 1,
                },
                blocksize: self.blocksize,
                block_flags: self.block_flags,
            })
        }

        fn start_mmap(&mut self, fd: i32) -> VlcResult<V4l2MmapPool> {
            Ok(V4l2MmapPool {
                fd,
                count: self.mmap_count,
            })
        }

        fn stop_mmap(&mut self, pool: V4l2MmapPool) {
            self.stopped_pools.push(pool);
        }

        fn grab_video(&mut self, _pool: V4l2MmapPool) -> Option<VlcFrame> {
            self.mmap_frames.pop_front()
        }

        fn read_video(&mut self, _fd: i32, buf: &mut [u8]) -> Result<usize, i32> {
            if buf.is_empty() {
                self.discard_calls += 1;
                return Ok(0);
            }
            match self.read_chunks.pop_front() {
                Some(Ok(data)) => {
                    let n = data.len().min(buf.len());
                    buf[..n].copy_from_slice(&data[..n]);
                    Ok(n)
                }
                Some(Err(e)) => Err(e),
                None => Err(-1),
            }
        }

        fn open_vbi(&mut self, _path: &str) -> Option<V4l2VbiHandle> {
            Some(V4l2VbiHandle { id: 7, fd: 99 })
        }

        fn grab_vbi(&mut self, _vbi: V4l2VbiHandle) {
            self.vbi_grabs += 1;
        }

        fn close_vbi(&mut self, vbi: V4l2VbiHandle) {
            self.closed_vbi.push(vbi);
        }

        fn controls_init(&mut self, _fd: i32) -> Option<V4l2ControlsHandle> {
            Some(V4l2ControlsHandle(11))
        }

        fn controls_deinit(&mut self, controls: V4l2ControlsHandle) {
            self.deinit_controls.push(controls);
        }

        fn es_out_add(&mut self, _fmt: &V4l2VideoFormat) -> EsOutId {
            EsOutId(1)
        }

        fn es_out_set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn es_out_send(&mut self, es: EsOutId, frame: VlcFrame) {
            self.sent_frames.push((es, frame));
        }

        fn poll_fds(&mut self, fds: &mut [V4l2PollFd], _timeout_ms: i32) -> V4l2PollOutcome {
            if let Some((outcome, revents)) = self.poll_script.pop_front() {
                for (fd, rev) in fds.iter_mut().zip(revents.into_iter()) {
                    fd.revents = rev;
                }
                if (fds.first().map(|f| f.revents).unwrap_or(0) & POLLHUP) != 0 {
                    if let Some(tx) = &self.on_hangup {
                        let _ = tx.send(());
                    }
                }
                outcome
            } else {
                if let Some(first) = fds.first_mut() {
                    first.revents = POLLHUP;
                }
                if let Some(tx) = &self.on_hangup {
                    let _ = tx.send(());
                }
                V4l2PollOutcome::Ready
            }
        }

        fn tick_now(&self) -> VlcTick {
            self.now
        }

        fn max_alloc_bytes(&self) -> usize {
            self.max_alloc
        }
    }

    #[test]
    fn open_fails_on_missing_out_or_deferred_codec_and_cleans_up() {
        let backend = MockBackend::new(V4L2_CAP_STREAMING);
        let err = demux_open_no_thread(backend, false, "/dev/video0").unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut backend2 = MockBackend::new(V4L2_CAP_STREAMING);
        backend2.codec = VlcFourcc(0);
        let res = demux_open_no_thread(backend2, true, "/dev/video0");
        assert!(res.is_err());

        let backend3 = MockBackend::new(0);
        let res3 = demux_open_no_thread(backend3, true, "/dev/video0");
        assert!(matches!(res3, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn mmap_step_handles_eintr_pollin_vbi_and_hangup() {
        let mut backend = MockBackend::new(V4L2_CAP_STREAMING);
        backend.vbi_dev = Some("/dev/vbi0".to_string());

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.pts = vlc_tick_from_sec(12);
        backend.mmap_frames.push_back(frame);

        backend
            .poll_script
            .push_back((V4l2PollOutcome::Interrupted, vec![]));
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLIN, POLLIN]));
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLERR, 0]));

        let mut demuxer = demux_open_no_thread(backend, true, "/dev/video0:norm=ntsc").unwrap();
        assert_eq!(demuxer.sys.method, V4l2CaptureMethod::Mmap);
        assert_eq!(demuxer.step_once().unwrap(), PollLoopAction::RetryOnEintr);
        assert_eq!(demuxer.step_once().unwrap(), PollLoopAction::Continue);
        assert_eq!(demuxer.step_once().unwrap(), PollLoopAction::Break);

        {
            let b = demuxer.backend.lock().unwrap();
            assert_eq!(b.parsed_locations, vec!["/dev/video0:norm=ntsc"]);
            assert_eq!(b.sent_frames.len(), 1);
            assert_eq!(b.sent_frames[0].0, EsOutId(1));
            assert_eq!(b.sent_frames[0].1.flags, 0x1000);
            assert_eq!(b.pcrs, vec![vlc_tick_from_sec(12)]);
            assert_eq!(b.vbi_grabs, 1);
        }

        let b_arc = Arc::clone(&demuxer.backend);
        demuxer.close();
        let b = b_arc.lock().unwrap();
        assert_eq!(b.stopped_pools, vec![V4l2MmapPool { fd: 42, count: 4 }]);
        assert_eq!(b.deinit_controls, vec![V4l2ControlsHandle(11)]);
        assert_eq!(b.closed_fds, vec![42]);
        assert_eq!(b.closed_vbi, vec![V4l2VbiHandle { id: 7, fd: 99 }]);
    }

    #[test]
    fn read_step_sends_truncated_frame_and_discards_on_alloc_failure() {
        let mut backend = MockBackend::new(V4L2_CAP_READWRITE);
        backend.blocksize = 8;
        backend.max_alloc = 8;
        backend.now = vlc_tick_from_sec(25);
        backend.read_chunks.push_back(Ok(vec![10, 20, 30]));
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLIN]));
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLIN]));

        let mut demuxer = demux_open_no_thread(backend, true, "/dev/video0").unwrap();
        assert_eq!(demuxer.sys.method, V4l2CaptureMethod::ReadWrite);
        assert_eq!(demuxer.step_once().unwrap(), PollLoopAction::Continue);

        // Simulate block_Alloc failure on second read iteration.
        demuxer.backend.lock().unwrap().max_alloc = 4;
        assert_eq!(demuxer.step_once().unwrap(), PollLoopAction::Continue);

        let b = demuxer.backend.lock().unwrap();
        assert_eq!(b.sent_frames.len(), 1);
        assert_eq!(b.sent_frames[0].1.data, vec![10, 20, 30]);
        assert_eq!(b.sent_frames[0].1.pts, vlc_tick_from_sec(25));
        assert_eq!(b.sent_frames[0].1.dts, vlc_tick_from_sec(25));
        assert_eq!(b.discard_calls, 1);
    }

    #[test]
    fn demux_control_caps_pts_delay_and_reports_elapsed_time() {
        let mut backend = MockBackend::new(V4L2_CAP_STREAMING);
        backend.frame_rate = 1;
        backend.frame_rate_base = 50; // interval = 20_000 us (20 ms)
        backend.live_caching_ms = 300; // 300_000 us > 20_000 us -> capped at 20 ms
        backend.now = vlc_tick_from_sec(100);

        let demuxer = demux_open_no_thread(backend, true, "/dev/video0").unwrap();
        assert_eq!(
            demuxer.control(V4l2DemuxControlQuery::CanPause).unwrap(),
            V4l2DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demuxer.control(V4l2DemuxControlQuery::CanSeek).unwrap(),
            V4l2DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demuxer
                .control(V4l2DemuxControlQuery::CanControlPace)
                .unwrap(),
            V4l2DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demuxer.control(V4l2DemuxControlQuery::GetPtsDelay).unwrap(),
            V4l2DemuxControlReply::Tick(20_000)
        );

        demuxer.backend.lock().unwrap().now = vlc_tick_from_sec(105);
        assert_eq!(
            demuxer.control(V4l2DemuxControlQuery::GetTime).unwrap(),
            V4l2DemuxControlReply::Tick(vlc_tick_from_sec(5))
        );
        assert!(demuxer
            .control(V4l2DemuxControlQuery::Other(999))
            .is_err());
    }

    #[test]
    fn threaded_demux_open_and_close_joins_cleanly() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut backend = MockBackend::new(V4L2_CAP_STREAMING);
        backend.on_hangup = Some(tx);
        let mut frame = VlcFrame::new(vec![0xAA, 0xBB]);
        frame.pts = vlc_tick_from_sec(1);
        backend.mmap_frames.push_back(frame);
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLIN]));
        backend
            .poll_script
            .push_back((V4l2PollOutcome::Ready, vec![POLLHUP]));

        let demuxer = demux_open(backend, true, "/dev/video0").unwrap();
        rx.recv_timeout(std::time::Duration::from_secs(1)).unwrap();
        let b_arc = Arc::clone(&demuxer.backend);
        demuxer.close();

        let b = b_arc.lock().unwrap();
        assert_eq!(b.sent_frames.len(), 1);
        assert_eq!(b.closed_fds, vec![42]);
    }
}
