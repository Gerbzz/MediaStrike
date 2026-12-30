//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/buffers.c`.
//!
//! Video4Linux2 memory-mapped (`MMAP`) capture buffer pool management,
//! timestamp extraction, frame grabbing with low-buffer copy fallback,
//! and stream start/stop lifecycle.
//!
//! Upstream copyright & license:
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Copyright (C) 2011-2012 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// `V4L2_BUF_TYPE_VIDEO_CAPTURE` from `<linux/videodev2.h>`.
pub const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;

/// `V4L2_MEMORY_MMAP` from `<linux/videodev2.h>`.
pub const V4L2_MEMORY_MMAP: u32 = 1;

/// `V4L2_BUF_FLAG_TIMESTAMP_MASK` from `<linux/videodev2.h>`.
pub const V4L2_BUF_FLAG_TIMESTAMP_MASK: u32 = 0x0000_e000;

/// `V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN` from `<linux/videodev2.h>`.
pub const V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN: u32 = 0x0000_0000;

/// `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC` from `<linux/videodev2.h>`.
pub const V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC: u32 = 0x0000_2000;

/// `V4L2_BUF_FLAG_TIMESTAMP_COPY` from `<linux/videodev2.h>`.
pub const V4L2_BUF_FLAG_TIMESTAMP_COPY: u32 = 0x0000_4000;

/// Default number of MMAP buffers requested in `StartMmap` (`req.count = 16`).
pub const V4L2_DEFAULT_MMAP_BUFFERS: u32 = 16;

/// Minimum acceptable MMAP buffer count in `StartMmap` (`req.count < 2`).
pub const V4L2_MIN_MMAP_BUFFERS: u32 = 2;

/// Threshold of `pool->unused` (before decrement) at or below which `GrabVideo`
/// forces a memory copy and immediately returns the kernel buffer to the pool.
pub const V4L2_UNUSED_COPY_THRESHOLD: usize = 2;

/// POSIX-equivalent `struct timeval` used by `struct v4l2_buffer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Timeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

impl V4l2Timeval {
    pub const fn new(tv_sec: i64, tv_usec: i64) -> Self {
        Self { tv_sec, tv_usec }
    }
}

/// Safe pure-Rust representation of `struct v4l2_buffer` fields used by `buffers.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2Buffer {
    pub index: u32,
    pub buf_type: u32,
    pub bytesused: u32,
    pub flags: u32,
    pub timestamp: V4l2Timeval,
    pub offset: u32,
    pub length: u32,
}

impl Default for V4l2Buffer {
    fn default() -> Self {
        Self {
            index: 0,
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            bytesused: 0,
            flags: 0,
            timestamp: V4l2Timeval::default(),
            offset: 0,
            length: 0,
        }
    }
}

/// Safe pure-Rust representation of `struct v4l2_requestbuffers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2RequestBuffers {
    pub count: u32,
    pub buf_type: u32,
    pub memory: u32,
}

impl Default for V4l2RequestBuffers {
    fn default() -> Self {
        Self {
            count: V4L2_DEFAULT_MMAP_BUFFERS,
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            memory: V4L2_MEMORY_MMAP,
        }
    }
}

/// Error returned by V4L2 ioctl / mmap operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum V4l2DeviceError {
    /// Non-blocking dequeue had no buffer ready (`EAGAIN`).
    Again,
    /// Underlying device / driver I/O error (`EIO`, `EBADF`, etc.).
    Io(String),
    /// Invalid argument or unsupported buffer configuration (`EINVAL`).
    InvalidArg(String),
}

impl fmt::Display for V4l2DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Again => write!(f, "resource temporarily unavailable (EAGAIN)"),
            Self::Io(msg) => write!(f, "V4L2 I/O error: {msg}"),
            Self::InvalidArg(msg) => write!(f, "V4L2 invalid argument: {msg}"),
        }
    }
}

impl std::error::Error for V4l2DeviceError {}

impl From<V4l2DeviceError> for VlcError {
    fn from(err: V4l2DeviceError) -> Self {
        match err {
            V4l2DeviceError::Again => Self::Timeout,
            V4l2DeviceError::Io(msg) => Self::Io(msg),
            V4l2DeviceError::InvalidArg(msg) => Self::InvalidArg(msg),
        }
    }
}

/// Backend abstraction replacing `v4l2_ioctl`, `v4l2_mmap`, and `v4l2_munmap`.
pub trait V4l2Device: Send + Sync {
    /// `v4l2_ioctl(fd, VIDIOC_REQBUFS, &req)`
    fn reqbufs(&self, fd: i32, req: &mut V4l2RequestBuffers) -> Result<(), V4l2DeviceError>;

    /// `v4l2_ioctl(fd, VIDIOC_QUERYBUF, &buf)`
    fn querybuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError>;

    /// `v4l2_ioctl(fd, VIDIOC_QBUF, &buf)`
    fn qbuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError>;

    /// `v4l2_ioctl(fd, VIDIOC_DQBUF, &buf)`
    fn dqbuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError>;

    /// `v4l2_ioctl(fd, VIDIOC_STREAMON, &type)`
    fn streamon(&self, fd: i32, buf_type: u32) -> Result<(), V4l2DeviceError>;

    /// `v4l2_ioctl(fd, VIDIOC_STREAMOFF, &type)`
    fn streamoff(&self, fd: i32, buf_type: u32) -> Result<(), V4l2DeviceError>;

    /// `v4l2_mmap(NULL, length, PROT_READ | PROT_WRITE, MAP_SHARED, fd, offset)`
    ///
    /// Returns an opaque mapping identifier.
    fn mmap(&self, fd: i32, length: usize, offset: u32) -> Result<u64, V4l2DeviceError>;

    /// `v4l2_munmap(base, length)`
    fn munmap(&self, mapping_id: u64, length: usize) -> Result<(), V4l2DeviceError>;

    /// Reads `len` bytes from the mapped buffer identified by `mapping_id`.
    fn read_mapped(&self, mapping_id: u64, len: usize) -> Result<Vec<u8>, V4l2DeviceError>;
}

/// Monotonic VLC clock helper (`vlc_tick_now`), anchored at process start.
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    let elapsed = start.elapsed();
    VLC_TICK_0.saturating_add(
        (elapsed.as_secs() as i64)
            .saturating_mul(CLOCK_FREQ)
            .saturating_add(elapsed.subsec_micros() as i64),
    )
}

/// Converts a `timeval` into a `VlcTick` (`vlc_tick_from_timeval`).
pub const fn vlc_tick_from_timeval(tv: &V4l2Timeval) -> VlcTick {
    let us_per_tick_div = CLOCK_FREQ / 1_000_000;
    vlc_tick_from_sec(tv.tv_sec).saturating_add(tv.tv_usec.saturating_mul(us_per_tick_div))
}

/// Extracts the presentation timestamp from a dequeued `V4l2Buffer` (`GetBufferPTS`).
///
/// Uses `V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC` when present, falling back to
/// `vlc_tick_now()` for `V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN` or any other flag.
pub fn get_buffer_pts(buf: &V4l2Buffer) -> VlcTick {
    get_buffer_pts_with_clock(buf, vlc_tick_now)
}

/// Deterministic variant of [`get_buffer_pts`] accepting a custom clock source.
pub fn get_buffer_pts_with_clock<F>(buf: &V4l2Buffer, now_fn: F) -> VlcTick
where
    F: FnOnce() -> VlcTick,
{
    match buf.flags & V4L2_BUF_FLAG_TIMESTAMP_MASK {
        V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC => vlc_tick_from_timeval(&buf.timestamp),
        V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN => now_fn(),
        _ => now_fn(),
    }
}

#[derive(Debug)]
struct MappedBufferSlot {
    index: u32,
    mapping_id: u64,
    length: usize,
}

#[derive(Debug)]
struct PoolState {
    fd: Option<i32>,
    bufs: Vec<Option<MappedBufferSlot>>,
}

/// Shared inner state of `struct vlc_v4l2_buffers`.
///
/// Reference counting (`vlc_atomic_rc_t`) is handled safely via [`Arc`].
#[derive(Debug)]
pub struct V4l2BufferPoolInner<D: V4l2Device> {
    device: Arc<D>,
    count: usize,
    unused: AtomicUsize,
    state: Mutex<PoolState>,
}

impl<D: V4l2Device> V4l2BufferPoolInner<D> {
    fn destroy_buffer(&self, slot: MappedBufferSlot) {
        let _ = self.device.munmap(slot.mapping_id, slot.length);
    }

    /// Ports `ReleaseBuffer`: re-queues the buffer if the pool is still open
    /// (`fd >= 0`), or unmaps/destroys it outside the lock if the pool stopped.
    fn release_buffer(&self, slot: MappedBufferSlot) {
        let mut buf_req = V4l2Buffer {
            index: slot.index,
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            ..V4l2Buffer::default()
        };

        let destroy_slot = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let idx = slot.index as usize;
            debug_assert!(idx < self.count);
            debug_assert!(guard.bufs[idx].is_none());

            if let Some(fd) = guard.fd {
                guard.bufs[idx] = Some(slot);
                let _ = self.device.qbuf(fd, &mut buf_req);
                self.unused.fetch_add(1, Ordering::SeqCst);
                None
            } else {
                Some(slot)
            }
        };

        if let Some(slot) = destroy_slot {
            self.destroy_buffer(slot);
        }
    }

    /// Ports `AllocateBuffer`: queries, maps, registers, and queues buffer `index`.
    fn allocate_buffer(&self, fd: i32, index: u32) -> VlcResult<()> {
        let mut buf_req = V4l2Buffer {
            index,
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            ..V4l2Buffer::default()
        };

        self.device.querybuf(fd, &mut buf_req).map_err(VlcError::from)?;

        let length = buf_req.length as usize;
        let mapping_id = self
            .device
            .mmap(fd, length, buf_req.offset)
            .map_err(VlcError::from)?;

        let slot = MappedBufferSlot {
            index,
            mapping_id,
            length,
        };

        {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let idx = index as usize;
            if idx >= self.count || guard.bufs[idx].is_some() {
                drop(guard);
                self.destroy_buffer(slot);
                return Err(VlcError::InvalidArg(format!(
                    "buffer index {index} out of range or already allocated"
                )));
            }
            guard.bufs[idx] = Some(slot);
        }

        if let Err(err) = self.device.qbuf(fd, &mut buf_req) {
            let taken = {
                let mut guard = match self.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.bufs[index as usize].take()
            };
            if let Some(slot) = taken {
                self.destroy_buffer(slot);
            }
            return Err(VlcError::from(err));
        }

        Ok(())
    }

    /// Ports `StopMmap`: marks `fd` closed, issues `VIDIOC_STREAMOFF`, and
    /// destroys all currently-idle buffers. Any in-flight buffers will be
    /// destroyed when their [`V4l2VideoFrame`] handles are dropped.
    fn stop(&self) {
        let (closed_fd, slots_to_destroy) = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let fd = guard.fd.take();
            if fd.is_none() {
                return;
            }
            let mut taken = Vec::with_capacity(guard.bufs.len());
            for entry in &mut guard.bufs {
                if let Some(slot) = entry.take() {
                    taken.push(slot);
                }
            }
            (fd, taken)
        };

        if let Some(fd) = closed_fd {
            let _ = self.device.streamoff(fd, V4L2_BUF_TYPE_VIDEO_CAPTURE);
        }

        for slot in slots_to_destroy {
            self.destroy_buffer(slot);
        }
    }
}

/// Owned handle to a V4L2 MMAP capture buffer pool (`struct vlc_v4l2_buffers`).
#[derive(Debug)]
pub struct V4l2BufferPool<D: V4l2Device> {
    inner: Arc<V4l2BufferPoolInner<D>>,
}

impl<D: V4l2Device> V4l2BufferPool<D> {
    /// Returns the number of allocated buffers in the pool.
    pub fn count(&self) -> usize {
        self.inner.count
    }

    /// Returns the current number of unused buffers tracked by the pool.
    pub fn unused(&self) -> usize {
        self.inner.unused.load(Ordering::SeqCst)
    }

    /// Returns `true` if the pool is still open (`fd >= 0`).
    pub fn is_active(&self) -> bool {
        let guard = match self.inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.fd.is_some()
    }

    /// Dequeues the next captured video frame (`GrabVideo`).
    ///
    /// Returns `Ok(None)` when the driver reports `EAGAIN`.
    pub fn grab_video(&self) -> VlcResult<Option<V4l2VideoFrame<D>>> {
        grab_video(self)
    }

    /// Convenience wrapper around [`Self::grab_video`] returning an owned [`VlcFrame`].
    pub fn grab_video_frame(&self) -> VlcResult<Option<VlcFrame>> {
        grab_video_frame(self)
    }

    /// Stops streaming and releases idle buffers (`StopMmap`).
    pub fn stop(self) {
        stop_mmap(self);
    }
}

impl<D: V4l2Device> Drop for V4l2BufferPool<D> {
    fn drop(&mut self) {
        self.inner.stop();
    }
}

#[derive(Debug)]
enum FrameBacking<D: V4l2Device> {
    ZeroCopy {
        pool: Arc<V4l2BufferPoolInner<D>>,
        slot: Option<MappedBufferSlot>,
        bytesused: usize,
    },
    Copied(VlcFrame),
}

/// Captured video frame returned by [`grab_video`].
///
/// When `unused > 2`, holds the mapped V4L2 buffer directly (`ZeroCopy`) and
/// automatically re-queues (or destroys if stopped) on `Drop`. When running low
/// on buffers (`unused <= 2`), holds an owned copy while the underlying V4L2
/// buffer has already been returned to the driver.
#[derive(Debug)]
pub struct V4l2VideoFrame<D: V4l2Device> {
    backing: FrameBacking<D>,
    pub pts: VlcTick,
    pub dts: VlcTick,
}

impl<D: V4l2Device> V4l2VideoFrame<D> {
    /// Returns `true` if the frame was copied due to low buffer availability.
    pub fn is_copied(&self) -> bool {
        matches!(self.backing, FrameBacking::Copied(_))
    }

    /// Returns the number of valid bytes in the frame (`bytesused`).
    pub fn len(&self) -> usize {
        match &self.backing {
            FrameBacking::ZeroCopy { bytesused, .. } => *bytesused,
            FrameBacking::Copied(frame) => frame.data.len(),
        }
    }

    /// Returns `true` if the frame has zero payload bytes.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads the frame payload bytes without consuming the frame handle.
    pub fn read_bytes(&self) -> VlcResult<Vec<u8>> {
        match &self.backing {
            FrameBacking::ZeroCopy {
                pool,
                slot: Some(slot),
                bytesused,
            } => pool
                .device
                .read_mapped(slot.mapping_id, *bytesused)
                .map_err(VlcError::from),
            FrameBacking::ZeroCopy { slot: None, .. } => {
                Err(VlcError::Generic("buffer already released".to_owned()))
            }
            FrameBacking::Copied(frame) => Ok(frame.data.clone()),
        }
    }

    /// Converts this frame into an owned [`VlcFrame`], releasing any zero-copy
    /// MMAP lease back to the pool.
    pub fn into_vlc_frame(mut self) -> VlcResult<VlcFrame> {
        let pts = self.pts;
        let dts = self.dts;
        let placeholder = VlcFrame::new(Vec::new());
        let backing = std::mem::replace(&mut self.backing, FrameBacking::Copied(placeholder));
        match backing {
            FrameBacking::Copied(mut frame) => {
                frame.pts = pts;
                frame.dts = dts;
                Ok(frame)
            }
            FrameBacking::ZeroCopy {
                pool,
                mut slot,
                bytesused,
            } => {
                let Some(taken_slot) = slot.take() else {
                    return Err(VlcError::Generic("buffer already released".to_owned()));
                };
                let data_res = pool
                    .device
                    .read_mapped(taken_slot.mapping_id, bytesused)
                    .map_err(VlcError::from);
                pool.release_buffer(taken_slot);
                let data = data_res?;
                let mut frame = VlcFrame::new(data);
                frame.pts = pts;
                frame.dts = dts;
                Ok(frame)
            }
        }
    }
}

impl<D: V4l2Device> Drop for V4l2VideoFrame<D> {
    fn drop(&mut self) {
        if let FrameBacking::ZeroCopy { pool, slot, .. } = &mut self.backing {
            if let Some(taken) = slot.take() {
                pool.release_buffer(taken);
            }
        }
    }
}

/// Allocates memory-mapped buffers, queues them, and starts streaming (`StartMmap`).
pub fn start_mmap<D: V4l2Device>(device: Arc<D>, fd: i32) -> VlcResult<V4l2BufferPool<D>> {
    if fd < 0 {
        return Err(VlcError::InvalidArg(format!("invalid V4L2 fd: {fd}")));
    }

    let mut req = V4l2RequestBuffers {
        count: V4L2_DEFAULT_MMAP_BUFFERS,
        buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
        memory: V4L2_MEMORY_MMAP,
    };

    device.reqbufs(fd, &mut req).map_err(VlcError::from)?;

    if req.count < V4L2_MIN_MMAP_BUFFERS {
        return Err(VlcError::Generic(
            "cannot allocate enough buffers".to_owned(),
        ));
    }

    let count = req.count as usize;
    let mut bufs = Vec::with_capacity(count);
    bufs.resize_with(count, || None);

    let inner = Arc::new(V4l2BufferPoolInner {
        device,
        count,
        unused: AtomicUsize::new(0),
        state: Mutex::new(PoolState { fd: Some(fd), bufs }),
    });

    for index in 0..req.count {
        if let Err(err) = inner.allocate_buffer(fd, index) {
            inner.stop();
            return Err(err);
        }
    }

    inner.unused.store(count, Ordering::SeqCst);

    if let Err(err) = inner.device.streamon(fd, V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        inner.stop();
        return Err(VlcError::from(err));
    }

    Ok(V4l2BufferPool { inner })
}

/// Stops streaming and releases all idle buffers (`StopMmap`).
pub fn stop_mmap<D: V4l2Device>(pool: V4l2BufferPool<D>) {
    pool.inner.stop();
}

/// Dequeues the next captured frame from `pool` (`GrabVideo`).
///
/// Returns `Ok(None)` if the driver returns `EAGAIN`.
pub fn grab_video<D: V4l2Device>(pool: &V4l2BufferPool<D>) -> VlcResult<Option<V4l2VideoFrame<D>>> {
    let inner = &pool.inner;
    let fd = {
        let guard = match inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard
            .fd
            .ok_or_else(|| VlcError::Io("V4L2 pool is stopped".to_owned()))?
    };

    let mut buf_req = V4l2Buffer {
        buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
        ..V4l2Buffer::default()
    };

    match inner.device.dqbuf(fd, &mut buf_req) {
        Ok(()) => {}
        Err(V4l2DeviceError::Again) => return Ok(None),
        Err(err) => return Err(VlcError::from(err)),
    }

    let idx = buf_req.index as usize;
    if idx >= inner.count {
        return Err(VlcError::Io(format!(
            "dequeued buffer index {} out of range (count {})",
            buf_req.index, inner.count
        )));
    }

    let slot = {
        let mut guard = match inner.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.bufs[idx].take().ok_or_else(|| {
            VlcError::Io(format!(
                "dequeued buffer index {} was not queued in pool",
                buf_req.index
            ))
        })?
    };

    if slot.index != buf_req.index {
        inner.release_buffer(slot);
        return Err(VlcError::Io("dequeued buffer index mismatch".to_owned()));
    }

    let bytesused = buf_req.bytesused as usize;
    if bytesused > slot.length {
        let slot_length = slot.length;
        inner.release_buffer(slot);
        return Err(VlcError::Io(format!(
            "bytesused ({bytesused}) exceeds mapped buffer length ({slot_length})"
        )));
    }

    let pts = get_buffer_pts(&buf_req);
    let prev_unused = {
        let mut current = inner.unused.load(Ordering::SeqCst);
        loop {
            let next = current.saturating_sub(1);
            match inner.unused.compare_exchange_weak(
                current,
                next,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(prev) => break prev,
                Err(observed) => current = observed,
            }
        }
    };

    if prev_unused <= V4L2_UNUSED_COPY_THRESHOLD {
        // Running out of buffers! Memory copy forced, then buffer immediately released.
        let copy_res = inner
            .device
            .read_mapped(slot.mapping_id, bytesused)
            .map_err(VlcError::from);
        inner.release_buffer(slot);
        let data = copy_res?;
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        return Ok(Some(V4l2VideoFrame {
            backing: FrameBacking::Copied(frame),
            pts,
            dts: pts,
        }));
    }

    Ok(Some(V4l2VideoFrame {
        backing: FrameBacking::ZeroCopy {
            pool: Arc::clone(inner),
            slot: Some(slot),
            bytesused,
        },
        pts,
        dts: pts,
    }))
}

/// Dequeues the next frame and converts it into an owned [`VlcFrame`].
pub fn grab_video_frame<D: V4l2Device>(pool: &V4l2BufferPool<D>) -> VlcResult<Option<VlcFrame>> {
    match grab_video(pool)? {
        Some(frame) => frame.into_vlc_frame().map(Some),
        None => Ok(None),
    }
}

/// In-memory simulated [`V4l2Device`] useful for deterministic testing of the
/// MMAP buffer pool state machine without kernel `/dev/video*` access.
#[derive(Debug)]
pub struct VirtualV4l2Device {
    inner: Mutex<VirtualV4l2State>,
}

#[derive(Debug, Clone)]
struct VirtualSlot {
    offset: u32,
    length: u32,
    queued: bool,
    payload: Vec<u8>,
}

#[derive(Debug, Clone)]
struct VirtualQueuedFrame {
    payload: Vec<u8>,
    flags: u32,
    timestamp: V4l2Timeval,
}

#[derive(Debug)]
struct VirtualV4l2State {
    granted_count: u32,
    buffer_size: u32,
    streaming: bool,
    streamoff_calls: usize,
    qbuf_calls: usize,
    dqbuf_calls: usize,
    next_mapping_id: u64,
    active_mappings: Vec<(u64, usize)>,
    slots: Vec<VirtualSlot>,
    queued_order: VecDeque<u32>,
    incoming_frames: VecDeque<VirtualQueuedFrame>,
    fail_reqbufs: Option<V4l2DeviceError>,
    fail_qbuf_on_index: Option<u32>,
    fail_streamon: Option<V4l2DeviceError>,
    fail_dqbuf: Option<V4l2DeviceError>,
}

impl VirtualV4l2Device {
    /// Creates a new virtual V4L2 device granting `granted_count` buffers of `buffer_size` bytes.
    pub fn new(granted_count: u32, buffer_size: u32) -> Self {
        Self {
            inner: Mutex::new(VirtualV4l2State {
                granted_count,
                buffer_size,
                streaming: false,
                streamoff_calls: 0,
                qbuf_calls: 0,
                dqbuf_calls: 0,
                next_mapping_id: 1,
                active_mappings: Vec::new(),
                slots: Vec::new(),
                queued_order: VecDeque::new(),
                incoming_frames: VecDeque::new(),
                fail_reqbufs: None,
                fail_qbuf_on_index: None,
                fail_streamon: None,
                fail_dqbuf: None,
            }),
        }
    }

    /// Pushes a synthetic captured frame payload to be returned by the next `DQBUF`.
    pub fn push_frame(&self, payload: Vec<u8>, flags: u32, timestamp: V4l2Timeval) {
        let mut st = self.inner.lock().unwrap();
        st.incoming_frames.push_back(VirtualQueuedFrame {
            payload,
            flags,
            timestamp,
        });
    }

    /// Configures a `REQBUFS` error.
    pub fn set_fail_reqbufs(&self, err: Option<V4l2DeviceError>) {
        let mut st = self.inner.lock().unwrap();
        st.fail_reqbufs = err;
    }

    /// Configures a `QBUF` failure when queuing `index`.
    pub fn set_fail_qbuf_on_index(&self, index: Option<u32>) {
        let mut st = self.inner.lock().unwrap();
        st.fail_qbuf_on_index = index;
    }

    /// Configures a `STREAMON` error.
    pub fn set_fail_streamon(&self, err: Option<V4l2DeviceError>) {
        let mut st = self.inner.lock().unwrap();
        st.fail_streamon = err;
    }

    /// Configures a `DQBUF` error.
    pub fn set_fail_dqbuf(&self, err: Option<V4l2DeviceError>) {
        let mut st = self.inner.lock().unwrap();
        st.fail_dqbuf = err;
    }

    /// Returns the number of currently active `mmap` regions not yet `munmap`ped.
    pub fn active_mapping_count(&self) -> usize {
        self.inner.lock().unwrap().active_mappings.len()
    }

    /// Returns how many times `VIDIOC_STREAMOFF` was called.
    pub fn streamoff_count(&self) -> usize {
        self.inner.lock().unwrap().streamoff_calls
    }

    /// Returns how many times `VIDIOC_QBUF` succeeded.
    pub fn qbuf_count(&self) -> usize {
        self.inner.lock().unwrap().qbuf_calls
    }

    /// Returns how many times `VIDIOC_DQBUF` was invoked.
    pub fn dqbuf_count(&self) -> usize {
        self.inner.lock().unwrap().dqbuf_calls
    }

    /// Returns how many buffers are currently queued in the driver.
    pub fn queued_buffer_count(&self) -> usize {
        self.inner.lock().unwrap().queued_order.len()
    }
}

impl V4l2Device for VirtualV4l2Device {
    fn reqbufs(&self, fd: i32, req: &mut V4l2RequestBuffers) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        if let Some(err) = st.fail_reqbufs.clone() {
            return Err(err);
        }
        req.count = st.granted_count.min(req.count);
        st.slots.clear();
        st.queued_order.clear();
        let buffer_size = st.buffer_size;
        for i in 0..req.count {
            st.slots.push(VirtualSlot {
                offset: i * buffer_size,
                length: buffer_size,
                queued: false,
                payload: vec![0u8; buffer_size as usize],
            });
        }
        Ok(())
    }

    fn querybuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let st = self.inner.lock().unwrap();
        let slot = st
            .slots
            .get(buf.index as usize)
            .ok_or_else(|| V4l2DeviceError::InvalidArg("invalid buffer index".to_owned()))?;
        buf.offset = slot.offset;
        buf.length = slot.length;
        Ok(())
    }

    fn qbuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        if st.fail_qbuf_on_index == Some(buf.index) {
            return Err(V4l2DeviceError::Io("injected QBUF failure".to_owned()));
        }
        let idx = buf.index as usize;
        let slot = st
            .slots
            .get_mut(idx)
            .ok_or_else(|| V4l2DeviceError::InvalidArg("invalid buffer index".to_owned()))?;
        if slot.queued {
            return Err(V4l2DeviceError::InvalidArg("buffer already queued".to_owned()));
        }
        slot.queued = true;
        st.queued_order.push_back(buf.index);
        st.qbuf_calls += 1;
        Ok(())
    }

    fn dqbuf(&self, fd: i32, buf: &mut V4l2Buffer) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        st.dqbuf_calls += 1;
        if let Some(err) = st.fail_dqbuf.clone() {
            return Err(err);
        }
        if !st.streaming {
            return Err(V4l2DeviceError::InvalidArg("stream is not active".to_owned()));
        }
        let frame = st.incoming_frames.pop_front().ok_or(V4l2DeviceError::Again)?;
        let idx = st.queued_order.pop_front().ok_or(V4l2DeviceError::Again)?;
        let slot = &mut st.slots[idx as usize];
        if frame.payload.len() > slot.length as usize {
            return Err(V4l2DeviceError::Io("frame exceeds buffer size".to_owned()));
        }
        slot.queued = false;
        slot.payload[..frame.payload.len()].copy_from_slice(&frame.payload);
        buf.index = idx;
        buf.bytesused = frame.payload.len() as u32;
        buf.flags = frame.flags;
        buf.timestamp = frame.timestamp;
        buf.length = slot.length;
        buf.offset = slot.offset;
        Ok(())
    }

    fn streamon(&self, fd: i32, _buf_type: u32) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        if let Some(err) = st.fail_streamon.clone() {
            return Err(err);
        }
        st.streaming = true;
        Ok(())
    }

    fn streamoff(&self, fd: i32, _buf_type: u32) -> Result<(), V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        st.streaming = false;
        st.streamoff_calls += 1;
        st.queued_order.clear();
        for slot in &mut st.slots {
            slot.queued = false;
        }
        Ok(())
    }

    fn mmap(&self, fd: i32, length: usize, offset: u32) -> Result<u64, V4l2DeviceError> {
        if fd < 0 {
            return Err(V4l2DeviceError::Io("bad fd".to_owned()));
        }
        let mut st = self.inner.lock().unwrap();
        let exists = st
            .slots
            .iter()
            .any(|s| s.offset == offset && s.length as usize == length);
        if !exists {
            return Err(V4l2DeviceError::InvalidArg("invalid mmap offset/length".to_owned()));
        }
        let id = st.next_mapping_id;
        st.next_mapping_id += 1;
        st.active_mappings.push((id, offset as usize));
        Ok(id)
    }

    fn munmap(&self, mapping_id: u64, _length: usize) -> Result<(), V4l2DeviceError> {
        let mut st = self.inner.lock().unwrap();
        let pos = st
            .active_mappings
            .iter()
            .position(|(id, _)| *id == mapping_id)
            .ok_or_else(|| V4l2DeviceError::InvalidArg("unknown mapping_id".to_owned()))?;
        st.active_mappings.remove(pos);
        Ok(())
    }

    fn read_mapped(&self, mapping_id: u64, len: usize) -> Result<Vec<u8>, V4l2DeviceError> {
        let st = self.inner.lock().unwrap();
        let (_, offset) = st
            .active_mappings
            .iter()
            .find(|(id, _)| *id == mapping_id)
            .ok_or_else(|| V4l2DeviceError::InvalidArg("unknown mapping_id".to_owned()))?;
        let slot = st
            .slots
            .iter()
            .find(|s| s.offset as usize == *offset)
            .ok_or_else(|| V4l2DeviceError::InvalidArg("slot missing".to_owned()))?;
        if len > slot.payload.len() {
            return Err(V4l2DeviceError::InvalidArg("read beyond mapped length".to_owned()));
        }
        Ok(slot.payload[..len].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_buffer_pts_handles_monotonic_and_unknown_timestamps() {
        let mono_buf = V4l2Buffer {
            flags: V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC,
            timestamp: V4l2Timeval::new(3, 250_000),
            ..V4l2Buffer::default()
        };
        assert_eq!(get_buffer_pts_with_clock(&mono_buf, || 999), 3_250_000);

        let unknown_buf = V4l2Buffer {
            flags: V4L2_BUF_FLAG_TIMESTAMP_UNKNOWN,
            timestamp: V4l2Timeval::new(99, 0),
            ..V4l2Buffer::default()
        };
        assert_eq!(get_buffer_pts_with_clock(&unknown_buf, || 42_000), 42_000);

        let copy_buf = V4l2Buffer {
            flags: V4L2_BUF_FLAG_TIMESTAMP_COPY,
            timestamp: V4l2Timeval::new(10, 0),
            ..V4l2Buffer::default()
        };
        assert_eq!(get_buffer_pts_with_clock(&copy_buf, || 77_777), 77_777);
    }

    #[test]
    fn start_mmap_rejects_too_few_buffers_and_rolls_back_partial_failures() {
        let too_few = Arc::new(VirtualV4l2Device::new(1, 1024));
        let err = start_mmap(Arc::clone(&too_few), 3).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(too_few.active_mapping_count(), 0);

        let fail_mid = Arc::new(VirtualV4l2Device::new(4, 1024));
        fail_mid.set_fail_qbuf_on_index(Some(2));
        let err = start_mmap(Arc::clone(&fail_mid), 3).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(fail_mid.active_mapping_count(), 0);
        assert_eq!(fail_mid.streamoff_count(), 1);

        let fail_on = Arc::new(VirtualV4l2Device::new(4, 1024));
        fail_on.set_fail_streamon(Some(V4l2DeviceError::Io("streamon failed".to_owned())));
        let err = start_mmap(Arc::clone(&fail_on), 3).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(fail_on.active_mapping_count(), 0);
        assert_eq!(fail_on.streamoff_count(), 1);
    }

    #[test]
    fn grab_video_enforces_low_buffer_copy_threshold_and_handles_eagain() {
        let dev = Arc::new(VirtualV4l2Device::new(4, 64));
        let pool = start_mmap(Arc::clone(&dev), 5).expect("start_mmap");
        assert_eq!(pool.count(), 4);
        assert_eq!(pool.unused(), 4);
        assert_eq!(dev.active_mapping_count(), 4);

        // No frame available -> EAGAIN maps to Ok(None).
        assert!(grab_video(&pool).unwrap().is_none());

        // Queue 4 frames: first 2 held -> zero-copy (unused: 4->3->2);
        // 3rd & 4th hit unused <= 2 -> forced copy and immediate QBUF release.
        for i in 0..4u8 {
            dev.push_frame(
                vec![i + 1; 8],
                V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC,
                V4l2Timeval::new(i as i64 + 1, 500),
            );
        }

        let f0 = grab_video(&pool).unwrap().expect("frame 0");
        assert!(!f0.is_copied());
        assert_eq!(pool.unused(), 3);
        assert_eq!(f0.pts, 1_000_500);
        assert_eq!(f0.read_bytes().unwrap(), vec![1; 8]);

        let f1 = grab_video(&pool).unwrap().expect("frame 1");
        assert!(!f1.is_copied());
        assert_eq!(pool.unused(), 2);

        let f2 = grab_video(&pool).unwrap().expect("frame 2");
        assert!(f2.is_copied());
        assert_eq!(pool.unused(), 2);
        assert_eq!(f2.read_bytes().unwrap(), vec![3; 8]);

        let f3 = grab_video(&pool).unwrap().expect("frame 3");
        assert!(f3.is_copied());
        assert_eq!(pool.unused(), 2);
        assert_eq!(f3.read_bytes().unwrap(), vec![4; 8]);

        // Releasing a held zero-copy frame re-queues it so unused rises back to 3.
        drop(f0);
        assert_eq!(pool.unused(), 3);

        dev.push_frame(
            vec![99; 4],
            V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC,
            V4l2Timeval::new(5, 0),
        );
        let f4 = grab_video(&pool).unwrap().expect("frame 4");
        assert!(!f4.is_copied());
        assert_eq!(pool.unused(), 2);

        drop(f1);
        drop(f4);
        stop_mmap(pool);
        assert_eq!(dev.active_mapping_count(), 0);
    }

    #[test]
    fn stop_mmap_defers_unmap_for_held_zero_copy_frames_without_requeue() {
        let dev = Arc::new(VirtualV4l2Device::new(4, 32));
        let pool = start_mmap(Arc::clone(&dev), 7).expect("start_mmap");
        let qbuf_after_start = dev.qbuf_count();

        dev.push_frame(
            vec![0xAB; 12],
            V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC,
            V4l2Timeval::new(2, 100),
        );
        let held = grab_video(&pool).unwrap().expect("held frame");
        assert!(!held.is_copied());

        // Stop pool while `held` is still checked out by the caller.
        stop_mmap(pool);
        assert_eq!(dev.streamoff_count(), 1);
        // 3 idle buffers unmapped immediately; 1 held buffer stays mapped until dropped.
        assert_eq!(dev.active_mapping_count(), 1);
        assert_eq!(held.read_bytes().unwrap(), vec![0xAB; 12]);

        // Dropping `held` after StopMmap destroys it without issuing QBUF on closed fd.
        drop(held);
        assert_eq!(dev.active_mapping_count(), 0);
        assert_eq!(dev.qbuf_count(), qbuf_after_start);
    }
}
