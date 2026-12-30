//! Video4Linux2 input module interface definitions (`modules/access/v4l2/v4l2.h`).
//!
//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/v4l2.h`.
//!
//! Copyright (C) 2002-2011 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::sync::atomic::{AtomicUsize, Ordering, fence};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Configuration option prefix for the V4L2 module (`#define CFG_PREFIX "v4l2-"`).
pub const CFG_PREFIX: &str = "v4l2-";

/// Video4Linux2 analog video standard bitmask (`v4l2_std_id`).
pub type V4l2StdId = u64;

/// Safe Rust representation of a memory-mapped V4L2 buffer region (`v4l2_mmap` / `v4l2_munmap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V4l2MmapRegion {
    pub fd: i32,
    pub offset: i64,
    pub length: usize,
    pub prot: i32,
    pub flags: i32,
    pub data: Vec<u8>,
}

impl V4l2MmapRegion {
    /// Creates a zero-initialized mapped buffer descriptor.
    pub fn new(fd: i32, offset: i64, length: usize, prot: i32, flags: i32) -> Self {
        Self {
            fd,
            offset,
            length,
            prot,
            flags,
            data: vec![0u8; length],
        }
    }
}

/// Safe payload wrapper for `v4l2_ioctl` dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V4l2IoctlArg {
    None,
    Int(i32),
    U32(u32),
    U64(u64),
    Bytes(Vec<u8>),
}

/// Abstraction over `libv4l2` system/library entry points (`v4l2_fd_open`, `v4l2_close`,
/// `v4l2_ioctl`, `v4l2_read`, `v4l2_mmap`, `v4l2_munmap`).
pub trait V4l2LibOps {
    fn v4l2_fd_open(&self, fd: i32, v4l2_flags: i32) -> VlcResult<i32>;
    fn v4l2_close(&self, fd: i32) -> VlcResult<()>;
    fn v4l2_ioctl(&self, fd: i32, request: u64, arg: &mut V4l2IoctlArg) -> VlcResult<i32>;
    fn v4l2_read(&self, fd: i32, buf: &mut [u8]) -> VlcResult<usize>;
    fn v4l2_mmap(
        &self,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> VlcResult<V4l2MmapRegion>;
    fn v4l2_munmap(&self, region: V4l2MmapRegion) -> VlcResult<()>;
}

/// Atomic reference counter mirroring `vlc_atomic_rc_t` from `<vlc_atomic.h>`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl VlcAtomicRc {
    /// Initializes the reference counter to `1` (`vlc_atomic_rc_init`).
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        debug_assert!(prev > 0, "incrementing zeroed VlcAtomicRc");
    }

    /// Decrements the reference count and returns `true` when it reaches `0` (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        if prev == 1 {
            fence(Ordering::Acquire);
            true
        } else {
            debug_assert!(prev > 1, "underflowing VlcAtomicRc");
            false
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

/// Single V4L2 buffer entry (`struct vlc_v4l2_buffer`).
#[derive(Debug, Clone)]
pub struct VlcV4l2Buffer {
    pub block: VlcFrame,
    pub pool: Option<Weak<VlcV4l2Buffers>>,
    pub index: u32,
}

/// Pool of memory-mapped V4L2 buffers (`struct vlc_v4l2_buffers`).
#[derive(Debug)]
pub struct VlcV4l2Buffers {
    pub count: usize,
    pub bufs: Mutex<Vec<Option<VlcV4l2Buffer>>>,
    pub fd: i32,
    pub refs: VlcAtomicRc,
    pub unused: AtomicUsize,
    pub lock: Mutex<()>,
}

impl VlcV4l2Buffers {
    /// Allocates a buffer pool descriptor of `count` indexed slots bound to `fd`.
    pub fn new(fd: i32, count: usize) -> VlcResult<Arc<Self>> {
        if count > u32::MAX as usize {
            return Err(VlcError::InvalidArg(
                "v4l2 buffer count exceeds u32::MAX".to_owned(),
            ));
        }
        Ok(Arc::new_cyclic(|weak| {
            let mut entries = Vec::with_capacity(count);
            for idx in 0..count {
                entries.push(Some(VlcV4l2Buffer {
                    block: VlcFrame::new(Vec::new()),
                    pool: Some(weak.clone()),
                    index: idx as u32,
                }));
            }
            Self {
                count,
                bufs: Mutex::new(entries),
                fd,
                refs: VlcAtomicRc::new(),
                unused: AtomicUsize::new(count),
                lock: Mutex::new(()),
            }
        }))
    }

    /// Acquires buffer slot `index` from the pool for dequeuing/capture.
    pub fn acquire_buffer(&self, index: u32) -> VlcResult<VlcV4l2Buffer> {
        let mut guard = self
            .bufs
            .lock()
            .map_err(|_| VlcError::Generic("v4l2 buffer pool lock poisoned".to_owned()))?;
        let idx = index as usize;
        let slot = guard.get_mut(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("v4l2 buffer index {index} out of bounds"))
        })?;
        let buf = slot.take().ok_or_else(|| {
            VlcError::Generic(format!("v4l2 buffer index {index} is already acquired"))
        })?;
        self.unused.fetch_sub(1, Ordering::AcqRel);
        Ok(buf)
    }

    /// Returns a buffer back into its pool slot (`index`) and increments `unused`.
    pub fn recycle_buffer(&self, buf: VlcV4l2Buffer) -> VlcResult<()> {
        let mut guard = self
            .bufs
            .lock()
            .map_err(|_| VlcError::Generic("v4l2 buffer pool lock poisoned".to_owned()))?;
        let idx = buf.index as usize;
        let slot = guard.get_mut(idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("v4l2 buffer index {} out of bounds", buf.index))
        })?;
        if slot.is_some() {
            return Err(VlcError::InvalidArg(format!(
                "v4l2 buffer index {} is already in pool",
                buf.index
            )));
        }
        *slot = Some(buf);
        self.unused.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// Returns the number of currently unused buffers in the pool.
    pub fn unused_count(&self) -> usize {
        self.unused.load(Ordering::Acquire)
    }
}

/// Metadata extracted from a V4L2 buffer descriptor (`const struct v4l2_buffer *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct V4l2BufferMeta {
    pub index: u32,
    pub bytesused: u32,
    pub flags: u32,
    pub field: u32,
    pub timestamp_sec: i64,
    pub timestamp_usec: i64,
    pub sequence: u32,
    pub memory: u32,
    pub length: u32,
}

/// Converts a `V4l2BufferMeta` capture timestamp into a `VlcTick` PTS (`GetBufferPTS`).
///
/// Returns `VLC_TICK_INVALID` if the timestamp fields are negative, microseconds exceed
/// `CLOCK_FREQ - 1`, or the conversion overflows `i64`. Valid timestamps are offset from
/// `VLC_TICK_0` so a zero-second capture timestamp remains distinct from `VLC_TICK_INVALID`.
pub fn get_buffer_pts(buf: &V4l2BufferMeta) -> VlcTick {
    if buf.timestamp_sec < 0 || buf.timestamp_usec < 0 || buf.timestamp_usec >= CLOCK_FREQ {
        return VLC_TICK_INVALID;
    }
    let Some(sec_ticks) = buf.timestamp_sec.checked_mul(CLOCK_FREQ) else {
        return VLC_TICK_INVALID;
    };
    let Some(total_ticks) = sec_ticks.checked_add(buf.timestamp_usec) else {
        return VLC_TICK_INVALID;
    };
    VLC_TICK_0.saturating_add(total_ticks)
}

/// Elementary stream format descriptor used by `SetupVideo` (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct V4l2VideoFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
    pub meta: VlcMeta,
}

impl Default for V4l2VideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            width: 0,
            height: 0,
            frame_rate: VlcRational::default(),
            sar: VlcRational::new(1, 1),
            meta: VlcMeta::new(),
        }
    }
}

/// Opaque V4L2 control handle (`vlc_v4l2_ctrl_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcV4l2Ctrl {
    pub fd: i32,
    pub active: bool,
    pub control_count: usize,
}

impl VlcV4l2Ctrl {
    /// Creates a new control handle bound to device descriptor `fd`.
    pub const fn new(fd: i32) -> Self {
        Self {
            fd,
            active: true,
            control_count: 0,
        }
    }
}

/// Opaque V4L2 VBI handle (`vlc_v4l2_vbi_t`, guarded by `ZVBI_COMPILED` in C).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcV4l2Vbi {
    pub fd: i32,
    pub device: String,
    pub open: bool,
}

impl VlcV4l2Vbi {
    /// Creates an open VBI capture handle.
    pub fn new(fd: i32, device: impl Into<String>) -> Self {
        Self {
            fd,
            device: device.into(),
            open: true,
        }
    }

    /// Returns the underlying VBI file descriptor (`GetFdVBI`).
    pub fn get_fd(&self) -> i32 {
        self.fd
    }
}

/// Core MRL / device entry points declared for `v4l2.c`.
pub trait V4l2CoreModule {
    fn parse_mrl(&mut self, mrl: &str) -> VlcResult<()>;
    fn open_device(&mut self, path: &str) -> VlcResult<(i32, u32)>;
    fn var_inherit_standard(&self, var_name: &str) -> VlcResult<V4l2StdId>;
}

/// Video capture / mmap pipeline entry points declared for `video.c`.
pub trait V4l2VideoModule {
    fn setup_tuner(&mut self, fd: i32, tuner: u32) -> VlcResult<()>;
    fn setup_video(
        &mut self,
        fd: i32,
        caps: u32,
        fmt: &mut V4l2VideoFormat,
    ) -> VlcResult<(u32, u32)>;
    fn start_mmap(&mut self, fd: i32) -> VlcResult<Arc<VlcV4l2Buffers>>;
    fn stop_mmap(&mut self, buffers: Arc<VlcV4l2Buffers>) -> VlcResult<()>;
    fn get_buffer_pts(&self, buf: &V4l2BufferMeta) -> VlcTick {
        get_buffer_pts(buf)
    }
    fn grab_video(&mut self, buffers: &VlcV4l2Buffers) -> VlcResult<VlcFrame>;
}

/// VBI (Vertical Blanking Interval) entry points declared for `vbi.c`.
pub trait V4l2VbiModule {
    fn open_vbi(&mut self, device: &str) -> VlcResult<VlcV4l2Vbi>;
    fn get_fd_vbi(&self, vbi: &VlcV4l2Vbi) -> i32 {
        vbi.get_fd()
    }
    fn grab_vbi(&mut self, vbi: &mut VlcV4l2Vbi) -> VlcResult<Option<VlcFrame>>;
    fn close_vbi(&mut self, vbi: VlcV4l2Vbi) -> VlcResult<()>;
}

/// Demuxer entry points declared for `demux.c`.
pub trait V4l2DemuxModule {
    fn demux_open(&mut self) -> VlcResult<()>;
    fn demux_close(&mut self) -> VlcResult<()>;
    fn get_absolute_max_frame_rate(&self, fd: i32, fmt: u32) -> VlcResult<f32>;
    fn get_max_dimensions(&self, fd: i32, fmt: u32, fps_min: f32) -> VlcResult<(u32, u32)>;
}

/// Access stream entry points declared for `access.c`.
pub trait V4l2AccessModule {
    fn access_open(&mut self) -> VlcResult<()>;
    fn access_close(&mut self) -> VlcResult<()>;
}

/// Radio tuner entry points declared for `radio.c`.
pub trait V4l2RadioModule {
    fn radio_open(&mut self) -> VlcResult<()>;
    fn radio_close(&mut self) -> VlcResult<()>;
}

/// Device control entry points declared for `controls.c`.
pub trait V4l2ControlsModule {
    fn controls_init(&mut self, fd: i32) -> VlcResult<VlcV4l2Ctrl>;
    fn controls_deinit(&mut self, ctrl: VlcV4l2Ctrl) -> VlcResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cfg_prefix_and_atomic_rc_lifecycle() {
        assert_eq!(CFG_PREFIX, "v4l2-");

        let rc = VlcAtomicRc::new();
        assert_eq!(rc.count(), 1);
        rc.inc();
        assert_eq!(rc.count(), 2);
        assert!(!rc.dec());
        assert_eq!(rc.count(), 1);
        assert!(rc.dec());
        assert_eq!(rc.count(), 0);
    }

    #[test]
    fn buffer_pool_acquire_recycle_and_bounds() {
        let pool = VlcV4l2Buffers::new(7, 3).expect("pool creation should succeed");
        assert_eq!(pool.fd, 7);
        assert_eq!(pool.count, 3);
        assert_eq!(pool.unused_count(), 3);

        let mut buf = pool.acquire_buffer(1).expect("acquire slot 1");
        assert_eq!(buf.index, 1);
        assert_eq!(pool.unused_count(), 2);
        assert!(buf.pool.as_ref().and_then(Weak::upgrade).is_some());

        // Double acquire of same slot must fail cleanly.
        assert!(pool.acquire_buffer(1).is_err());
        // Out-of-bounds index must fail cleanly.
        assert!(pool.acquire_buffer(9).is_err());

        buf.block.data = vec![0xAA, 0xBB];
        pool.recycle_buffer(buf).expect("recycle slot 1");
        assert_eq!(pool.unused_count(), 3);

        let reacquired = pool.acquire_buffer(1).expect("reacquire slot 1");
        assert_eq!(reacquired.block.data, vec![0xAA, 0xBB]);
    }

    #[test]
    fn buffer_pts_conversion_and_validation() {
        let zero = V4l2BufferMeta {
            timestamp_sec: 0,
            timestamp_usec: 0,
            ..Default::default()
        };
        assert_eq!(get_buffer_pts(&zero), VLC_TICK_0);

        let valid = V4l2BufferMeta {
            timestamp_sec: 2,
            timestamp_usec: 500_000,
            ..Default::default()
        };
        assert_eq!(get_buffer_pts(&valid), VLC_TICK_0 + 2_500_000);

        let invalid_neg_sec = V4l2BufferMeta {
            timestamp_sec: -1,
            timestamp_usec: 0,
            ..Default::default()
        };
        assert_eq!(get_buffer_pts(&invalid_neg_sec), VLC_TICK_INVALID);

        let invalid_usec = V4l2BufferMeta {
            timestamp_sec: 1,
            timestamp_usec: CLOCK_FREQ,
            ..Default::default()
        };
        assert_eq!(get_buffer_pts(&invalid_usec), VLC_TICK_INVALID);

        let overflow = V4l2BufferMeta {
            timestamp_sec: i64::MAX,
            timestamp_usec: 0,
            ..Default::default()
        };
        assert_eq!(get_buffer_pts(&overflow), VLC_TICK_INVALID);
    }

    #[test]
    fn vbi_and_video_format_defaults() {
        let vbi = VlcV4l2Vbi::new(12, "/dev/vbi0");
        assert_eq!(vbi.get_fd(), 12);
        assert_eq!(vbi.device, "/dev/vbi0");
        assert!(vbi.open);

        let fmt = V4l2VideoFormat::default();
        assert_eq!(fmt.category, EsCategory::Video);
        assert_eq!(fmt.sar, VlcRational::new(1, 1));
    }
}
