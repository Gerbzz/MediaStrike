//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/subpic.h`.
//!
//! Hardware-accelerated Broadcom MMAL subpicture (OSD / subtitle overlay)
//! region state and lifecycle interface for Raspberry Pi video output and
//! hardware converter modules.
//!
//! Upstream provenance:
//! - File: `modules/hw/mmal/subpic.h`
//! - License: `LGPL-2.1-or-later` / `GPL-2.0-or-later`
//! - Copyright © 2018-2020 John Cox
//! - Author: John Cox <jc@kynesim.co.uk>

use std::collections::VecDeque;

use crate::prelude::*;

/// Upstream C symbol name for `hw_mmal_subpic_update`.
pub const SYMBOL_HW_MMAL_SUBPIC_UPDATE: &str = "hw_mmal_subpic_update";
/// Upstream C symbol name for `hw_mmal_subpic_flush`.
pub const SYMBOL_HW_MMAL_SUBPIC_FLUSH: &str = "hw_mmal_subpic_flush";
/// Upstream C symbol name for `hw_mmal_subpic_close`.
pub const SYMBOL_HW_MMAL_SUBPIC_CLOSE: &str = "hw_mmal_subpic_close";
/// Upstream C symbol name for `hw_mmal_subpic_open`.
pub const SYMBOL_HW_MMAL_SUBPIC_OPEN: &str = "hw_mmal_subpic_open";

/// Sentinel `display_id` value indicating that `display_num` must not be set.
pub const DISPLAY_ID_UNSET: i32 = -1;

/// Default number of buffer headers allocated in the subpicture replication pool.
pub const SUBPIC_POOL_BUFFER_COUNT: usize = 30;

/// MMAL sentinel timestamp (`MMAL_TIME_UNKNOWN`, `(int64_t)1 << 63`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// MMAL buffer header flag marking end-of-frame / clear-subpicture submission (`MMAL_BUFFER_HEADER_FLAG_FRAME_END`).
pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;

/// MMAL unspecified color space (`MMAL_COLOR_SPACE_UNKNOWN`).
pub const MMAL_COLOR_SPACE_UNKNOWN: u32 = 0;

/// Display region bitmask flag selecting `display_num` (`MMAL_DISPLAY_SET_NUM`).
pub const MMAL_DISPLAY_SET_NUM: u32 = 1 << 0;

/// Display region bitmask flag selecting `layer` (`MMAL_DISPLAY_SET_LAYER`).
pub const MMAL_DISPLAY_SET_LAYER: u32 = 1 << 2;

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalStatus {
    /// Operation succeeded (`MMAL_SUCCESS`).
    #[default]
    Success,
    /// Out of memory (`MMAL_ENOMEM`).
    Enomem,
    /// Out of resources / queue space (`MMAL_ENOSPC`).
    Enospc,
    /// Invalid argument (`MMAL_EINVAL`).
    Einval,
    /// Device or transport I/O error (`MMAL_EIO`).
    Eio,
    /// Unsupported operation (`MMAL_ENOSYS`).
    Enosys,
}

impl MmalStatus {
    /// Returns `true` when this status represents `MMAL_SUCCESS`.
    #[must_use]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    /// Converts an [`MmalStatus`] into a [`VlcError`] when non-success.
    #[must_use]
    pub fn into_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::Success => Ok(()),
            Self::Enomem => Err(VlcError::NoMem),
            Self::Enospc => Err(VlcError::Generic("MMAL buffer pool exhausted".to_owned())),
            Self::Einval => Err(VlcError::InvalidArg("invalid MMAL parameter".to_owned())),
            Self::Eio => Err(VlcError::Io("MMAL port I/O failure".to_owned())),
            Self::Enosys => Err(VlcError::Unsupported("MMAL operation unsupported".to_owned())),
        }
    }
}

/// Alias preserving the upstream C type name `MMAL_STATUS_T`.
pub type MmalStatusT = MmalStatus;

/// 2D signed integer rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MmalRect {
    /// Creates a new rectangle.
    #[must_use]
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Exact equality check mirroring `cmp_rect` in `subpic.c`.
    #[must_use]
    pub const fn matches(self, other: Self) -> bool {
        self.x == other.x
            && self.y == other.y
            && self.width == other.width
            && self.height == other.height
    }

    /// Scales this rectangle proportionally into `scale_out` when `scale_out` has positive dimensions.
    #[must_use]
    pub fn scaled_to(self, scale_out: Option<Self>) -> Self {
        let Some(target) = scale_out else {
            return self;
        };
        if target.width <= 0 || target.height <= 0 || self.width <= 0 || self.height <= 0 {
            return self;
        }
        Self {
            x: self.x.saturating_add(target.x),
            y: self.y.saturating_add(target.y),
            width: self.width.min(target.width),
            height: self.height.min(target.height),
        }
    }
}

/// Alias preserving the upstream C type name `MMAL_RECT_T`.
pub type MmalRectT = MmalRect;

/// Rational fraction (`MMAL_RATIONAL_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MmalRational {
    pub num: u32,
    pub den: u32,
}

/// MMAL video elementary-stream format fields (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: MmalRational,
    pub par: MmalRational,
    pub color_space: u32,
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub encoding: VlcFourcc,
    pub video: MmalVideoFormat,
}

/// MMAL display region configuration (`MMAL_DISPLAYREGION_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalDisplayRegion {
    pub set: u32,
    pub display_num: i32,
    pub layer: i32,
    pub alpha: u32,
    pub dest_rect: MmalRect,
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, PartialEq)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub alloc_size: u32,
    pub offset: u32,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub seq: u32,
    pub region: MmalDisplayRegion,
    pub format_changed: bool,
    pub encoding: VlcFourcc,
}

impl Default for MmalBufferHeader {
    fn default() -> Self {
        Self {
            cmd: 0,
            data: Vec::new(),
            alloc_size: 0,
            offset: 0,
            flags: 0,
            pts: MMAL_TIME_UNKNOWN,
            dts: MMAL_TIME_UNKNOWN,
            seq: 0,
            region: MmalDisplayRegion::default(),
            format_changed: false,
            encoding: VlcFourcc::default(),
        }
    }
}

/// MMAL buffer pool (`MMAL_POOL_T`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MmalPool {
    pub capacity: usize,
    pub queue: VecDeque<MmalBufferHeader>,
}

impl MmalPool {
    /// Creates a pool pre-populated with `buffer_count` empty buffer headers.
    #[must_use]
    pub fn new(buffer_count: usize) -> Self {
        let mut queue = VecDeque::with_capacity(buffer_count);
        for _ in 0..buffer_count {
            queue.push_back(MmalBufferHeader::default());
        }
        Self {
            capacity: buffer_count,
            queue,
        }
    }

    /// Acquires a buffer header from the pool queue, returning `None` if exhausted.
    pub fn acquire(&mut self) -> Option<MmalBufferHeader> {
        self.queue.pop_front()
    }

    /// Returns a buffer header back to the pool queue.
    pub fn release(&mut self, buf: MmalBufferHeader) {
        if self.queue.len() < self.capacity {
            self.queue.push_back(buf);
        }
    }
}

/// MMAL port state (`MMAL_PORT_T`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MmalPort {
    pub name: String,
    pub is_enabled: bool,
    pub zero_copy: bool,
    pub allow_zero_copy: bool,
    pub buffer_num: u32,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub format: MmalEsFormat,
    pub last_display_region: Option<MmalDisplayRegion>,
    pub sent_buffers: Vec<MmalBufferHeader>,
    pub userdata_name: Option<String>,
    pub fail_next_send: bool,
}

impl MmalPort {
    /// Creates a new subpicture input port configured to accept zero-copy.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_enabled: false,
            zero_copy: false,
            allow_zero_copy: true,
            buffer_num: 0,
            buffer_size: 0,
            buffer_size_recommended: 0,
            format: MmalEsFormat::default(),
            last_display_region: None,
            sent_buffers: Vec::new(),
            userdata_name: None,
            fail_next_send: false,
        }
    }

    /// Enables or disables zero-copy on this port (`port_parameter_set_bool(..., MMAL_PARAMETER_ZERO_COPY, ...)`).
    pub fn set_zero_copy(&mut self, enable: bool) -> MmalStatus {
        if !self.allow_zero_copy && enable {
            return MmalStatus::Enosys;
        }
        self.zero_copy = enable;
        MmalStatus::Success
    }

    /// Disables the port (`mmal_port_disable`).
    pub fn disable(&mut self) {
        self.is_enabled = false;
    }

    /// Enables the port (`mmal_port_enable`).
    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    /// Applies a display region parameter (`mmal_port_parameter_set`).
    pub fn set_display_region(&mut self, region: MmalDisplayRegion) -> MmalStatus {
        self.last_display_region = Some(region);
        MmalStatus::Success
    }

    /// Commits the current elementary-stream format (`mmal_port_format_commit`).
    pub fn commit_format(&mut self) -> MmalStatus {
        MmalStatus::Success
    }

    /// Sends a buffer header to this port (`mmal_port_send_buffer`).
    pub fn send_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus {
        if self.fail_next_send {
            self.fail_next_send = false;
            return MmalStatus::Eio;
        }
        self.sent_buffers.push(buf);
        MmalStatus::Success
    }
}

/// Lightweight VLC object context (`vlc_object_t`) capturing diagnostic log lines.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObject {
    pub name: String,
    pub logs: Vec<String>,
}

impl VlcObject {
    /// Creates a named VLC object context.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            logs: Vec::new(),
        }
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("error: {}", msg.into()));
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("debug: {}", msg.into()));
    }
}

/// Minimal VLC video format slice (`video_format_t`) consumed by `hw_mmal_subpic_update`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            i_frame_rate: 0,
            i_frame_rate_base: 1,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }
}

/// Subpicture registration and shadow-state stash (`subpic_reg_stash_t` / `struct subpic_reg_stash_s`).
///
/// Tracks the MMAL subpicture input port, replication buffer pool, target
/// display/layer routing, and shadow copies of `dest_rect`, `alpha`, and `seq`
/// so redundant MMAL parameter commits and buffer submissions are avoided.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubpicRegStash {
    /// Bound MMAL input port for subpicture overlays (`port`).
    pub port: Option<MmalPort>,
    /// Replication buffer pool (`pool`).
    pub pool: Option<MmalPool>,
    /// Target MMAL display index; `DISPLAY_ID_UNSET` (`-1`) leaves display number unset (`display_id`).
    pub display_id: i32,
    /// Target compositor layer (`layer`).
    pub layer: u32,
    /// Shadow copy of the last committed destination rectangle (`dest_rect`).
    pub dest_rect: MmalRect,
    /// Shadow copy of the last committed alpha value (`alpha`).
    pub alpha: u32,
    /// Shadow copy of the last transmitted subpicture sequence number (`seq`).
    pub seq: u32,
}

/// Alias preserving the upstream C type name `subpic_reg_stash_t`.
pub type SubpicRegStashT = SubpicRegStash;

/// Opens and initializes a [`SubpicRegStash`] bound to `port` (`hw_mmal_subpic_open`).
///
/// If `display_id` is `DISPLAY_ID_UNSET` (`-1`), `display_num` will remain unset
/// when submitting display-region parameters.
pub fn hw_mmal_subpic_open(
    obj: &mut VlcObject,
    spe: &mut SubpicRegStash,
    mut port: MmalPort,
    display_id: i32,
    layer: u32,
) -> MmalStatus {
    // Start by zapping all to zero (mirrors `*spe = (subpic_reg_stash_t){NULL};`).
    *spe = SubpicRegStash::default();

    let err = port.set_zero_copy(true);
    if !err.is_success() {
        obj.log_err("Failed to set sub port zero copy");
        return err;
    }

    let pool = MmalPool::new(SUBPIC_POOL_BUFFER_COUNT);
    port.userdata_name = Some(obj.name.clone());

    spe.pool = Some(pool);
    spe.port = Some(port);
    spe.display_id = display_id;
    spe.layer = layer;

    MmalStatus::Success
}

/// Flushes an active subpicture port and clears the sequence shadow (`hw_mmal_subpic_flush`).
pub fn hw_mmal_subpic_flush(spe: &mut SubpicRegStash) {
    if let Some(port) = spe.port.as_mut() {
        if port.is_enabled {
            port.disable();
        }
    }
    spe.seq = 0;
}

/// Flushes, destroys the buffer pool, and zeroes `spe` to prevent reuse (`hw_mmal_subpic_close`).
pub fn hw_mmal_subpic_close(spe: &mut SubpicRegStash) {
    hw_mmal_subpic_flush(spe);
    spe.pool = None;
    *spe = SubpicRegStash::default();
}

/// Updates or clears the MMAL subpicture overlay for the current video frame (`hw_mmal_subpic_update`).
///
/// Returns `1` on success and `-1` on error, matching the upstream `int` contract.
/// When `sub_buf` is `None` and a subpicture was previously displayed (`seq != 0`),
/// sends an empty `MMAL_BUFFER_HEADER_FLAG_FRAME_END` buffer to clear the overlay.
pub fn hw_mmal_subpic_update(
    obj: &mut VlcObject,
    sub_buf: Option<&mut MmalBufferHeader>,
    spe: &mut SubpicRegStash,
    fmt: &VideoFormat,
    scale_out: Option<&MmalRect>,
    pts: u64,
) -> i32 {
    let Some(port) = spe.port.as_mut() else {
        obj.log_err("Subpic port is not initialized");
        return -1;
    };
    let Some(pool) = spe.pool.as_mut() else {
        obj.log_err("Subpic pool is not initialized");
        return -1;
    };

    match sub_buf {
        None => {
            if port.is_enabled && spe.seq != 0 {
                let Some(mut buf) = pool.acquire() else {
                    obj.log_err("Buffer get for subpic failed");
                    return -1;
                };
                buf.cmd = 0;
                buf.data.clear();
                buf.alloc_size = 0;
                buf.offset = 0;
                buf.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
                buf.pts = pts as i64;
                buf.dts = MMAL_TIME_UNKNOWN;

                let err = port.send_buffer(buf.clone());
                if !err.is_success() {
                    obj.log_err("Send buffer to subput failed");
                    pool.release(buf);
                    return -1;
                }

                spe.seq = 0;
            }
        }
        Some(sub) => {
            let seq = sub.seq;
            let mut needs_update = spe.seq != seq;

            sub.region.dest_rect = sub.region.dest_rect.scaled_to(scale_out.copied());

            if sub.format_changed {
                port.format.encoding = sub.encoding;
                port.format.video.frame_rate.den = fmt.i_frame_rate_base;
                port.format.video.frame_rate.num = fmt.i_frame_rate;
                port.format.video.par.den = fmt.i_sar_den;
                port.format.video.par.num = fmt.i_sar_num;
                port.format.video.color_space = MMAL_COLOR_SPACE_UNKNOWN;

                if needs_update
                    || sub.region.alpha != spe.alpha
                    || !sub.region.dest_rect.matches(spe.dest_rect)
                {
                    spe.alpha = sub.region.alpha;
                    spe.dest_rect = sub.region.dest_rect;
                    needs_update = true;

                    if spe.display_id >= 0 {
                        sub.region.display_num = spe.display_id;
                        sub.region.set |= MMAL_DISPLAY_SET_NUM;
                    }
                    sub.region.layer = spe.layer as i32;
                    sub.region.set |= MMAL_DISPLAY_SET_LAYER;

                    let err = port.set_display_region(sub.region);
                    if !err.is_success() {
                        obj.log_err("Set display region on subput failed");
                        return -1;
                    }

                    let err = port.commit_format();
                    if !err.is_success() {
                        obj.log_dbg(format!("Subpic commit fail: {err:?}"));
                        return -1;
                    }
                }
            }

            if !port.is_enabled {
                port.buffer_num = SUBPIC_POOL_BUFFER_COUNT as u32;
                port.buffer_size = port.buffer_size_recommended;

                let err = port.enable();
                if !err.is_success() {
                    obj.log_dbg(format!("Subpic enable fail: {err:?}"));
                    return -1;
                }
            }

            if needs_update {
                let Some(mut rep_buf) = pool.acquire() else {
                    obj.log_err("Send buffer to subput failed");
                    return -1;
                };
                rep_buf.cmd = sub.cmd;
                rep_buf.data = sub.data.clone();
                rep_buf.alloc_size = sub.alloc_size;
                rep_buf.offset = sub.offset;
                rep_buf.flags = sub.flags;
                rep_buf.pts = pts as i64;
                rep_buf.dts = sub.dts;
                rep_buf.seq = sub.seq;
                rep_buf.region = sub.region;
                rep_buf.encoding = sub.encoding;

                let err = port.send_buffer(rep_buf.clone());
                if !err.is_success() {
                    obj.log_err("Send buffer to subput failed");
                    pool.release(rep_buf);
                    return -1;
                }

                spe.seq = seq;
            }
        }
    }

    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_flush_close_lifecycle() {
        let mut obj = VlcObject::new("mmal-vout");
        let mut spe = SubpicRegStash::default();
        let port = MmalPort::new("vc.ril.video_render:in:1");

        let status = hw_mmal_subpic_open(&mut obj, &mut spe, port, 2, 10);
        assert_eq!(status, MmalStatus::Success);
        assert_eq!(spe.display_id, 2);
        assert_eq!(spe.layer, 10);
        assert_eq!(
            spe.pool.as_ref().map(|p| p.queue.len()),
            Some(SUBPIC_POOL_BUFFER_COUNT)
        );
        assert!(spe.port.as_ref().is_some_and(|p| p.zero_copy));

        spe.seq = 42;
        if let Some(p) = spe.port.as_mut() {
            p.is_enabled = true;
        }
        hw_mmal_subpic_flush(&mut spe);
        assert_eq!(spe.seq, 0);
        assert!(spe.port.as_ref().is_some_and(|p| !p.is_enabled));

        hw_mmal_subpic_close(&mut spe);
        assert!(spe.port.is_none());
        assert!(spe.pool.is_none());
        assert_eq!(spe.display_id, 0);
        assert_eq!(spe.layer, 0);
    }

    #[test]
    fn open_fails_when_zero_copy_unsupported() {
        let mut obj = VlcObject::new("mmal-vout");
        let mut spe = SubpicRegStash::default();
        let mut port = MmalPort::new("vc.ril.video_render:in:1");
        port.allow_zero_copy = false;

        let status = hw_mmal_subpic_open(&mut obj, &mut spe, port, DISPLAY_ID_UNSET, 3);
        assert_eq!(status, MmalStatus::Enosys);
        assert!(spe.port.is_none());
        assert!(spe.pool.is_none());
        assert_eq!(obj.logs.len(), 1);
    }

    #[test]
    fn update_commits_display_region_and_clears_on_none() {
        let mut obj = VlcObject::new("mmal-vout");
        let mut spe = SubpicRegStash::default();
        let port = MmalPort::new("vc.ril.video_render:in:1");
        assert_eq!(
            hw_mmal_subpic_open(&mut obj, &mut spe, port, DISPLAY_ID_UNSET, 5),
            MmalStatus::Success
        );

        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            i_frame_rate: 60_000,
            i_frame_rate_base: 1001,
            i_sar_num: 1,
            i_sar_den: 1,
        };
        let mut sub_buf = MmalBufferHeader {
            data: vec![1, 2, 3, 4],
            alloc_size: 4,
            seq: 7,
            format_changed: true,
            encoding: VlcFourcc::from_bytes(*b"RGBA"),
            region: MmalDisplayRegion {
                alpha: 200,
                dest_rect: MmalRect::new(10, 20, 320, 64),
                ..MmalDisplayRegion::default()
            },
            ..MmalBufferHeader::default()
        };

        assert_eq!(
            hw_mmal_subpic_update(&mut obj, Some(&mut sub_buf), &mut spe, &fmt, None, 90_000),
            1
        );
        assert_eq!(spe.seq, 7);
        assert_eq!(spe.alpha, 200);
        assert_eq!(spe.dest_rect, MmalRect::new(10, 20, 320, 64));

        let p = spe.port.as_ref().expect("port must stay bound");
        assert!(p.is_enabled);
        assert_eq!(p.format.video.frame_rate, MmalRational { num: 60_000, den: 1001 });
        let region = p.last_display_region.expect("display region committed");
        assert_eq!(region.set & MMAL_DISPLAY_SET_NUM, 0);
        assert_ne!(region.set & MMAL_DISPLAY_SET_LAYER, 0);
        assert_eq!(region.layer, 5);
        assert_eq!(p.sent_buffers.len(), 1);
        assert_eq!(p.sent_buffers[0].pts, 90_000);

        // Unchanged seq + region should not re-send.
        sub_buf.format_changed = false;
        assert_eq!(
            hw_mmal_subpic_update(&mut obj, Some(&mut sub_buf), &mut spe, &fmt, None, 91_000),
            1
        );
        assert_eq!(spe.port.as_ref().expect("port").sent_buffers.len(), 1);

        // Passing None clears the active subpicture with FRAME_END.
        assert_eq!(
            hw_mmal_subpic_update(&mut obj, None, &mut spe, &fmt, None, 92_000),
            1
        );
        assert_eq!(spe.seq, 0);
        let sent = &spe.port.as_ref().expect("port").sent_buffers;
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1].flags, MMAL_BUFFER_HEADER_FLAG_FRAME_END);
        assert_eq!(sent[1].pts, 92_000);
        assert_eq!(sent[1].dts, MMAL_TIME_UNKNOWN);
        assert!(sent[1].data.is_empty());
    }

    #[test]
    fn update_sets_display_num_when_configured_and_scales_dest_rect() {
        let mut obj = VlcObject::new("mmal-vout");
        let mut spe = SubpicRegStash::default();
        let port = MmalPort::new("vc.ril.video_render:in:1");
        assert_eq!(
            hw_mmal_subpic_open(&mut obj, &mut spe, port, 7, 12),
            MmalStatus::Success
        );

        let fmt = VideoFormat::default();
        let scale_out = MmalRect::new(100, 50, 1280, 720);
        let mut sub_buf = MmalBufferHeader {
            seq: 1,
            format_changed: true,
            region: MmalDisplayRegion {
                alpha: 255,
                dest_rect: MmalRect::new(10, 20, 400, 80),
                ..MmalDisplayRegion::default()
            },
            ..MmalBufferHeader::default()
        };

        assert_eq!(
            hw_mmal_subpic_update(
                &mut obj,
                Some(&mut sub_buf),
                &mut spe,
                &fmt,
                Some(&scale_out),
                12_345,
            ),
            1
        );

        let expected_rect = MmalRect::new(110, 70, 400, 80);
        assert_eq!(spe.dest_rect, expected_rect);
        let region = spe
            .port
            .as_ref()
            .and_then(|p| p.last_display_region)
            .expect("display region set");
        assert_ne!(region.set & MMAL_DISPLAY_SET_NUM, 0);
        assert_eq!(region.display_num, 7);
        assert_eq!(region.layer, 12);
        assert_eq!(region.dest_rect, expected_rect);
    }
}
