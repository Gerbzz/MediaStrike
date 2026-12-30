//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/subpic.c` (and `subpic.h`).
//!
//! Upstream provenance:
//! - Source: `modules/hw/mmal/subpic.c` (~229 LOC) and `modules/hw/mmal/subpic.h`
//! - Copyright © 2018-2020 John Cox <jc@kynesim.co.uk>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! Manages an MMAL subpicture overlay port (`subpic_reg_stash_t`), its zero-copy
//! replicated buffer pool, display region updates (alpha, destination rectangle,
//! display ID, layer), and end-of-frame/flush signalling.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Number of buffer headers allocated in the subpicture replication pool
/// (`mmal_pool_create(30, 0)` / `buffer_num = 30`).
pub const MMAL_SUBPIC_POOL_SIZE: usize = 30;

/// Sentinel timestamp indicating an unknown MMAL timestamp (`MMAL_TIME_UNKNOWN`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// MMAL buffer header flag marking end-of-frame (`MMAL_BUFFER_HEADER_FLAG_FRAME_END`).
pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;

/// MMAL display region mask flag for `display_num` (`MMAL_DISPLAY_SET_NUM`).
pub const MMAL_DISPLAY_SET_NUM: u32 = 1 << 1;

/// MMAL display region mask flag for `layer` (`MMAL_DISPLAY_SET_LAYER`).
pub const MMAL_DISPLAY_SET_LAYER: u32 = 1 << 2;

/// MMAL parameter ID for enabling zero-copy port buffers (`MMAL_PARAMETER_ZERO_COPY`).
pub const MMAL_PARAMETER_ZERO_COPY: u32 = 0x1000_000d;

/// MMAL parameter ID for display region configuration (`MMAL_PARAMETER_DISPLAYREGION`).
pub const MMAL_PARAMETER_DISPLAYREGION: u32 = 0x0000_0010;

/// Unknown MMAL color space (`MMAL_COLOR_SPACE_UNKNOWN`).
pub const MMAL_COLOR_SPACE_UNKNOWN: u32 = 0;

/// MMAL operation status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalStatus {
    #[default]
    Success,
    Enomem,
    Enospc,
    Einval,
    Eio,
    NotReady,
}

impl fmt::Display for MmalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Success => write!(f, "MMAL_SUCCESS"),
            Self::Enomem => write!(f, "MMAL_ENOMEM"),
            Self::Enospc => write!(f, "MMAL_ENOSPC"),
            Self::Einval => write!(f, "MMAL_EINVAL"),
            Self::Eio => write!(f, "MMAL_EIO"),
            Self::NotReady => write!(f, "MMAL_ENOTREADY"),
        }
    }
}

impl From<MmalStatus> for VlcError {
    fn from(status: MmalStatus) -> Self {
        match status {
            MmalStatus::Success => VlcError::Generic("unexpected success status".to_owned()),
            MmalStatus::Enomem => VlcError::NoMem,
            MmalStatus::Enospc => VlcError::Generic("MMAL buffer pool exhausted (ENOSPC)".to_owned()),
            MmalStatus::Einval => VlcError::InvalidArg("MMAL invalid argument (EINVAL)".to_owned()),
            MmalStatus::Eio => VlcError::Io("MMAL I/O failure (EIO)".to_owned()),
            MmalStatus::NotReady => VlcError::Generic("MMAL port not ready".to_owned()),
        }
    }
}

/// 2D integer rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Compare two MMAL rectangles for exact equality (`cmp_rect`).
pub const fn cmp_rect(a: &MmalRect, b: &MmalRect) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
}

/// MMAL display region parameters (`MMAL_DISPLAYREGION_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalDisplayRegion {
    pub hdr_id: u32,
    pub set: u32,
    pub display_num: i32,
    pub layer: u32,
    pub alpha: u32,
    pub dest_rect: MmalRect,
}

/// MMAL video elementary stream format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub frame_rate: VlcRational,
    pub par: VlcRational,
    pub color_space: u32,
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub category: EsCategory,
    pub encoding: VlcFourcc,
    pub video: MmalVideoFormat,
}

/// Minimal VLC `video_format_t` subset consumed by `hw_mmal_subpic_update`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcVideoFormat {
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

impl Default for VlcVideoFormat {
    fn default() -> Self {
        Self {
            i_frame_rate: 0,
            i_frame_rate_base: 1,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub alloc_size: u32,
    pub offset: u32,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub user_data: Option<u64>,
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
            user_data: None,
        }
    }
}

/// Replicates `src` metadata/payload into `dst` (`mmal_buffer_header_replicate`).
pub fn mmal_buffer_header_replicate(
    dst: &mut MmalBufferHeader,
    src: &MmalBufferHeader,
) -> MmalStatus {
    dst.cmd = src.cmd;
    dst.data = src.data.clone();
    dst.alloc_size = src.alloc_size;
    dst.offset = src.offset;
    dst.flags = src.flags;
    dst.pts = src.pts;
    dst.dts = src.dts;
    dst.user_data = src.user_data;
    MmalStatus::Success
}

/// MMAL buffer pool (`MMAL_POOL_T`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalPool {
    pub queue: VecDeque<MmalBufferHeader>,
    pub capacity: usize,
    pub payload_size: u32,
}

impl MmalPool {
    /// Creates a new MMAL buffer pool (`mmal_pool_create`).
    pub fn create(headers: usize, payload_size: u32) -> Self {
        let mut queue = VecDeque::with_capacity(headers);
        for _ in 0..headers {
            queue.push_back(MmalBufferHeader {
                data: if payload_size > 0 {
                    vec![0; payload_size as usize]
                } else {
                    Vec::new()
                },
                alloc_size: payload_size,
                ..MmalBufferHeader::default()
            });
        }
        Self {
            queue,
            capacity: headers,
            payload_size,
        }
    }

    /// Pops the next available buffer header from the pool queue (`mmal_queue_wait`).
    pub fn queue_wait(&mut self) -> Option<MmalBufferHeader> {
        self.queue.pop_front()
    }

    /// Releases a buffer header back to the pool (`mmal_buffer_header_release`).
    pub fn release(&mut self, mut buf: MmalBufferHeader) {
        buf.cmd = 0;
        buf.flags = 0;
        buf.offset = 0;
        buf.pts = MMAL_TIME_UNKNOWN;
        buf.dts = MMAL_TIME_UNKNOWN;
        buf.user_data = None;
        if self.queue.len() < self.capacity {
            self.queue.push_back(buf);
        }
    }
}

/// Failure injection / status overrides for deterministic testing of MMAL port operations.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalPortFaults {
    pub fail_zero_copy: Option<MmalStatus>,
    pub fail_parameter_set: Option<MmalStatus>,
    pub fail_format_commit: Option<MmalStatus>,
    pub fail_enable: Option<MmalStatus>,
    pub fail_send_buffer: Option<MmalStatus>,
}

/// MMAL port state (`MMAL_PORT_T`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalPort {
    pub is_enabled: bool,
    pub buffer_num: u32,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub format: MmalEsFormat,
    pub userdata: Option<String>,
    pub zero_copy: bool,
    pub display_region: Option<MmalDisplayRegion>,
    pub format_committed: bool,
    pub sent_buffers: Vec<MmalBufferHeader>,
    pub faults: MmalPortFaults,
}

impl Default for MmalPort {
    fn default() -> Self {
        Self {
            is_enabled: false,
            buffer_num: 0,
            buffer_size: 0,
            buffer_size_recommended: 64,
            format: MmalEsFormat {
                category: EsCategory::Video,
                ..MmalEsFormat::default()
            },
            userdata: None,
            zero_copy: false,
            display_region: None,
            format_committed: false,
            sent_buffers: Vec::new(),
            faults: MmalPortFaults::default(),
        }
    }
}

impl MmalPort {
    /// Sets a boolean parameter on the port (`port_parameter_set_bool`).
    pub fn parameter_set_bool(&mut self, id: u32, val: bool) -> MmalStatus {
        if id == MMAL_PARAMETER_ZERO_COPY {
            if let Some(err) = self.faults.fail_zero_copy {
                return err;
            }
            self.zero_copy = val;
            MmalStatus::Success
        } else {
            MmalStatus::Einval
        }
    }

    /// Sets the display region parameter on the port (`mmal_port_parameter_set`).
    pub fn parameter_set_display_region(&mut self, region: &MmalDisplayRegion) -> MmalStatus {
        if let Some(err) = self.faults.fail_parameter_set {
            return err;
        }
        self.display_region = Some(*region);
        MmalStatus::Success
    }

    /// Commits the port's ES format (`mmal_port_format_commit`).
    pub fn format_commit(&mut self) -> MmalStatus {
        if let Some(err) = self.faults.fail_format_commit {
            return err;
        }
        self.format_committed = true;
        MmalStatus::Success
    }

    /// Enables the port (`mmal_port_enable`).
    pub fn enable(&mut self) -> MmalStatus {
        if let Some(err) = self.faults.fail_enable {
            return err;
        }
        self.is_enabled = true;
        MmalStatus::Success
    }

    /// Disables the port (`mmal_port_disable`).
    pub fn disable(&mut self) -> MmalStatus {
        self.is_enabled = false;
        MmalStatus::Success
    }

    /// Sends a buffer header to the port (`mmal_port_send_buffer`).
    pub fn send_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus {
        if !self.is_enabled {
            return MmalStatus::NotReady;
        }
        if let Some(err) = self.faults.fail_send_buffer {
            return err;
        }
        self.sent_buffers.push(buf);
        MmalStatus::Success
    }

    /// Drains sent buffers through `conv_subpic_cb` back into `pool`.
    pub fn drain_sent_through_cb(&mut self, pool: &mut MmalPool) -> usize {
        let count = self.sent_buffers.len();
        let drained: Vec<MmalBufferHeader> = self.sent_buffers.drain(..).collect();
        for buf in drained {
            conv_subpic_cb(self, pool, buf);
        }
        count
    }
}

/// VZC subpicture buffer wrapper providing the `hw_mmal_vzc_buf_*` operations
/// referenced by `subpic.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpicVzcBuffer {
    pub header: MmalBufferHeader,
    pub seq: u32,
    pub format: MmalEsFormat,
    pub base_dest_rect: MmalRect,
    pub region: MmalDisplayRegion,
    pub format_dirty: bool,
}

impl Default for SubpicVzcBuffer {
    fn default() -> Self {
        Self {
            header: MmalBufferHeader::default(),
            seq: 1,
            format: MmalEsFormat {
                category: EsCategory::Video,
                ..MmalEsFormat::default()
            },
            base_dest_rect: MmalRect::default(),
            region: MmalDisplayRegion {
                hdr_id: MMAL_PARAMETER_DISPLAYREGION,
                ..MmalDisplayRegion::default()
            },
            format_dirty: true,
        }
    }
}

impl SubpicVzcBuffer {
    /// Returns the sequence number (`hw_mmal_vzc_buf_seq`).
    pub const fn vzc_seq(&self) -> u32 {
        self.seq
    }

    /// Scales `region.dest_rect` according to `scale_rect` (`hw_mmal_vzc_buf_scale_dest_rect`).
    pub fn scale_dest_rect(&mut self, scale_rect: Option<&MmalRect>) {
        if let Some(scale) = scale_rect
            && scale.width > 0
            && scale.height > 0
        {
            self.region.dest_rect = MmalRect {
                x: scale.x + self.base_dest_rect.x,
                y: scale.y + self.base_dest_rect.y,
                width: if self.base_dest_rect.width > 0 {
                    self.base_dest_rect.width.min(scale.width)
                } else {
                    scale.width
                },
                height: if self.base_dest_rect.height > 0 {
                    self.base_dest_rect.height.min(scale.height)
                } else {
                    scale.height
                },
            };
        } else {
            self.region.dest_rect = self.base_dest_rect;
        }
    }

    /// Updates `es_fmt` if changed and reports whether format metadata needs committing
    /// (`hw_mmal_vzc_buf_set_format`).
    pub fn set_format(&mut self, es_fmt: &mut MmalEsFormat) -> bool {
        let changed = self.format_dirty || *es_fmt != self.format;
        if changed {
            *es_fmt = self.format.clone();
            self.format_dirty = false;
        }
        changed
    }

    /// Returns a mutable reference to the display region (`hw_mmal_vzc_buf_region`).
    pub fn region_mut(&mut self) -> &mut MmalDisplayRegion {
        &mut self.region
    }
}

/// Subpicture registration state (`subpic_reg_stash_t` in `subpic.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpicRegStash {
    pub port: Option<MmalPort>,
    pub pool: Option<MmalPool>,
    /// Display ID (`-1 => do not set`).
    pub display_id: i32,
    pub layer: u32,
    pub dest_rect: MmalRect,
    pub alpha: u32,
    pub seq: u32,
}

impl Default for SubpicRegStash {
    fn default() -> Self {
        Self {
            port: None,
            pool: None,
            display_id: -1,
            layer: 0,
            dest_rect: MmalRect::default(),
            alpha: 0,
            seq: 0,
        }
    }
}

/// Disables the subpicture port if enabled and resets `seq` (`hw_mmal_subpic_flush`).
pub fn hw_mmal_subpic_flush(sub: &mut SubpicRegStash) {
    if let Some(port) = sub.port.as_mut()
        && port.is_enabled
    {
        let _ = port.disable();
    }
    sub.seq = 0;
}

/// Flushes the port, destroys the pool, and zeroes `spe` (`hw_mmal_subpic_close`).
pub fn hw_mmal_subpic_close(spe: &mut SubpicRegStash) {
    hw_mmal_subpic_flush(spe);
    spe.pool = None;
    *spe = SubpicRegStash::default();
}

/// Initializes a `SubpicRegStash` on the given MMAL port (`hw_mmal_subpic_open`).
///
/// If `display_id < 0`, `display_num` will not be overridden in display region updates.
pub fn hw_mmal_subpic_open(
    obj_name: Option<&str>,
    spe: &mut SubpicRegStash,
    mut port: MmalPort,
    display_id: i32,
    layer: u32,
) -> MmalStatus {
    // Start by zapping all to zero
    *spe = SubpicRegStash::default();

    let err = port.parameter_set_bool(MMAL_PARAMETER_ZERO_COPY, true);
    if err != MmalStatus::Success {
        return err;
    }

    let pool = MmalPool::create(MMAL_SUBPIC_POOL_SIZE, 0);
    if pool.queue.len() < MMAL_SUBPIC_POOL_SIZE {
        return MmalStatus::Enomem;
    }

    port.userdata = obj_name.map(str::to_owned);
    spe.port = Some(port);
    spe.pool = Some(pool);
    spe.display_id = display_id;
    spe.layer = layer;

    MmalStatus::Success
}

/// Port buffer completion callback (`conv_subpic_cb`).
pub fn conv_subpic_cb(_port: &mut MmalPort, pool: &mut MmalPool, buf: MmalBufferHeader) {
    pool.release(buf);
}

/// Allocates a replicated buffer header from `rep_pool`, copies `src_buf`, tags `pts = seq`,
/// and sends it to `port` (`port_send_replicated`).
pub fn port_send_replicated(
    port: &mut MmalPort,
    rep_pool: &mut MmalPool,
    src_buf: &MmalBufferHeader,
    seq: u64,
) -> MmalStatus {
    let Some(mut rep_buf) = rep_pool.queue_wait() else {
        return MmalStatus::Enospc;
    };

    let err = mmal_buffer_header_replicate(&mut rep_buf, src_buf);
    if err != MmalStatus::Success {
        rep_pool.release(rep_buf);
        return err;
    }

    rep_buf.pts = seq as i64;

    let err = port.send_buffer(rep_buf.clone());
    if err != MmalStatus::Success {
        rep_pool.release(rep_buf);
        return err;
    }

    MmalStatus::Success
}

/// Updates the MMAL subpicture overlay port with a new VZC subpicture buffer,
/// or sends a frame-end flush buffer when `sub_buf` is `None` (`hw_mmal_subpic_update`).
///
/// Returns `Ok(1)` on success or `Err(VlcError)` on failure (matching C `1` / `-1`).
pub fn hw_mmal_subpic_update(
    _obj_name: Option<&str>,
    sub_buf: Option<&mut SubpicVzcBuffer>,
    spe: &mut SubpicRegStash,
    fmt: &VlcVideoFormat,
    scale_out: Option<&MmalRect>,
    pts: u64,
) -> VlcResult<i32> {
    let Some(port) = spe.port.as_mut() else {
        return Err(VlcError::NoObj);
    };
    let Some(pool) = spe.pool.as_mut() else {
        return Err(VlcError::NoObj);
    };

    match sub_buf {
        None => {
            if port.is_enabled && spe.seq != 0 {
                let Some(mut buf) = pool.queue_wait() else {
                    return Err(VlcError::from(MmalStatus::Enospc));
                };

                buf.cmd = 0;
                buf.data.clear();
                buf.alloc_size = 0;
                buf.offset = 0;
                buf.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
                buf.pts = pts as i64;
                buf.dts = MMAL_TIME_UNKNOWN;
                buf.user_data = None;

                let err = port.send_buffer(buf.clone());
                if err != MmalStatus::Success {
                    pool.release(buf);
                    return Err(VlcError::from(err));
                }

                spe.seq = 0;
            }
        }
        Some(sub_buf) => {
            let seq = sub_buf.vzc_seq();
            let mut needs_update = spe.seq != seq;

            sub_buf.scale_dest_rect(scale_out);

            if sub_buf.set_format(&mut port.format) {
                {
                    let v_fmt = &mut port.format.video;
                    v_fmt.frame_rate.den = fmt.i_frame_rate_base;
                    v_fmt.frame_rate.num = fmt.i_frame_rate;
                    v_fmt.par.den = fmt.i_sar_den;
                    v_fmt.par.num = fmt.i_sar_num;
                    v_fmt.color_space = MMAL_COLOR_SPACE_UNKNOWN;
                }

                let dreg = sub_buf.region_mut();
                if needs_update
                    || dreg.alpha != spe.alpha
                    || !cmp_rect(&dreg.dest_rect, &spe.dest_rect)
                {
                    spe.alpha = dreg.alpha;
                    spe.dest_rect = dreg.dest_rect;
                    needs_update = true;

                    if spe.display_id >= 0 {
                        dreg.display_num = spe.display_id;
                        dreg.set |= MMAL_DISPLAY_SET_NUM;
                    }
                    dreg.layer = spe.layer;
                    dreg.set |= MMAL_DISPLAY_SET_LAYER;

                    let err = port.parameter_set_display_region(dreg);
                    if err != MmalStatus::Success {
                        return Err(VlcError::from(err));
                    }

                    let err = port.format_commit();
                    if err != MmalStatus::Success {
                        return Err(VlcError::from(err));
                    }
                }
            }

            if !port.is_enabled {
                port.buffer_num = MMAL_SUBPIC_POOL_SIZE as u32;
                port.buffer_size = port.buffer_size_recommended;

                let err = port.enable();
                if err != MmalStatus::Success {
                    return Err(VlcError::from(err));
                }
            }

            if needs_update {
                let err = port_send_replicated(port, pool, &sub_buf.header, pts);
                if err != MmalStatus::Success {
                    return Err(VlcError::from(err));
                }

                spe.seq = seq;
            }
        }
    }

    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_flush_close_lifecycle_and_zero_copy_failure() {
        let mut spe = SubpicRegStash::default();
        let mut bad_port = MmalPort::default();
        bad_port.faults.fail_zero_copy = Some(MmalStatus::Einval);
        assert_eq!(
            hw_mmal_subpic_open(Some("subpic-test"), &mut spe, bad_port, 2, 5),
            MmalStatus::Einval
        );
        assert!(spe.port.is_none());
        assert!(spe.pool.is_none());

        let port = MmalPort::default();
        assert_eq!(
            hw_mmal_subpic_open(Some("subpic-test"), &mut spe, port, 2, 5),
            MmalStatus::Success
        );
        assert_eq!(spe.display_id, 2);
        assert_eq!(spe.layer, 5);
        assert_eq!(
            spe.pool.as_ref().map(|p| p.queue.len()),
            Some(MMAL_SUBPIC_POOL_SIZE)
        );
        assert!(spe.port.as_ref().is_some_and(|p| p.zero_copy));

        spe.port.as_mut().unwrap().is_enabled = true;
        spe.seq = 42;
        hw_mmal_subpic_flush(&mut spe);
        assert_eq!(spe.seq, 0);
        assert!(!spe.port.as_ref().unwrap().is_enabled);

        hw_mmal_subpic_close(&mut spe);
        assert!(spe.port.is_none());
        assert!(spe.pool.is_none());
        assert_eq!(spe.display_id, -1);
    }

    #[test]
    fn update_commits_display_region_and_sends_replicated_then_frame_end() {
        let mut spe = SubpicRegStash::default();
        assert_eq!(
            hw_mmal_subpic_open(Some("vout"), &mut spe, MmalPort::default(), 3, 9),
            MmalStatus::Success
        );

        let fmt = VlcVideoFormat {
            i_frame_rate: 60000,
            i_frame_rate_base: 1001,
            i_sar_num: 1,
            i_sar_den: 1,
        };
        let scale = MmalRect {
            x: 10,
            y: 20,
            width: 1920,
            height: 1080,
        };
        let mut sub_buf = SubpicVzcBuffer {
            header: MmalBufferHeader {
                data: vec![1, 2, 3, 4],
                alloc_size: 4,
                ..MmalBufferHeader::default()
            },
            seq: 7,
            base_dest_rect: MmalRect {
                x: 5,
                y: 6,
                width: 320,
                height: 64,
            },
            region: MmalDisplayRegion {
                hdr_id: MMAL_PARAMETER_DISPLAYREGION,
                alpha: 200,
                ..MmalDisplayRegion::default()
            },
            ..SubpicVzcBuffer::default()
        };

        let rc = hw_mmal_subpic_update(
            Some("vout"),
            Some(&mut sub_buf),
            &mut spe,
            &fmt,
            Some(&scale),
            123_456,
        )
        .expect("subpic update succeeds");
        assert_eq!(rc, 1);
        assert_eq!(spe.seq, 7);
        assert_eq!(spe.alpha, 200);
        assert_eq!(
            spe.dest_rect,
            MmalRect {
                x: 15,
                y: 26,
                width: 320,
                height: 64,
            }
        );

        let port = spe.port.as_ref().unwrap();
        assert!(port.is_enabled);
        assert!(port.format_committed);
        assert_eq!(port.buffer_num, MMAL_SUBPIC_POOL_SIZE as u32);
        assert_eq!(port.format.video.frame_rate, VlcRational::new(60000, 1001));
        assert_eq!(port.format.video.color_space, MMAL_COLOR_SPACE_UNKNOWN);
        assert_eq!(port.sent_buffers.len(), 1);
        assert_eq!(port.sent_buffers[0].pts, 123_456);
        assert_eq!(port.sent_buffers[0].data, vec![1, 2, 3, 4]);

        let dreg = port.display_region.unwrap();
        assert_eq!(dreg.display_num, 3);
        assert_eq!(dreg.layer, 9);
        assert_eq!(dreg.set & MMAL_DISPLAY_SET_NUM, MMAL_DISPLAY_SET_NUM);
        assert_eq!(dreg.set & MMAL_DISPLAY_SET_LAYER, MMAL_DISPLAY_SET_LAYER);

        // Sending None when enabled and seq != 0 emits FRAME_END and resets seq to 0
        let rc = hw_mmal_subpic_update(Some("vout"), None, &mut spe, &fmt, None, 200_000)
            .expect("frame-end flush succeeds");
        assert_eq!(rc, 1);
        assert_eq!(spe.seq, 0);
        let port = spe.port.as_ref().unwrap();
        assert_eq!(port.sent_buffers.len(), 2);
        assert_eq!(
            port.sent_buffers[1].flags,
            MMAL_BUFFER_HEADER_FLAG_FRAME_END
        );
        assert_eq!(port.sent_buffers[1].pts, 200_000);
        assert_eq!(port.sent_buffers[1].dts, MMAL_TIME_UNKNOWN);
    }

    #[test]
    fn negative_display_id_leaves_display_num_unset_and_unchanged_seq_skips_send() {
        let mut spe = SubpicRegStash::default();
        assert_eq!(
            hw_mmal_subpic_open(None, &mut spe, MmalPort::default(), -1, 4),
            MmalStatus::Success
        );

        let fmt = VlcVideoFormat::default();
        let mut sub_buf = SubpicVzcBuffer {
            seq: 11,
            region: MmalDisplayRegion {
                hdr_id: MMAL_PARAMETER_DISPLAYREGION,
                display_num: 99,
                alpha: 255,
                ..MmalDisplayRegion::default()
            },
            ..SubpicVzcBuffer::default()
        };

        hw_mmal_subpic_update(None, Some(&mut sub_buf), &mut spe, &fmt, None, 1000).unwrap();
        let dreg = spe.port.as_ref().unwrap().display_region.unwrap();
        assert_eq!(dreg.display_num, 99);
        assert_eq!(dreg.set & MMAL_DISPLAY_SET_NUM, 0);
        assert_eq!(dreg.set & MMAL_DISPLAY_SET_LAYER, MMAL_DISPLAY_SET_LAYER);
        assert_eq!(spe.port.as_ref().unwrap().sent_buffers.len(), 1);

        // Second update with same seq and unchanged format/rect/alpha sends nothing
        hw_mmal_subpic_update(None, Some(&mut sub_buf), &mut spe, &fmt, None, 2000).unwrap();
        assert_eq!(spe.port.as_ref().unwrap().sent_buffers.len(), 1);
    }

    #[test]
    fn send_failure_releases_buffer_back_to_pool_and_cmp_rect_works() {
        let a = MmalRect {
            x: 1,
            y: 2,
            width: 100,
            height: 50,
        };
        let b = MmalRect {
            x: 1,
            y: 2,
            width: 100,
            height: 51,
        };
        assert!(cmp_rect(&a, &a));
        assert!(!cmp_rect(&a, &b));

        let mut spe = SubpicRegStash::default();
        let mut port = MmalPort::default();
        port.faults.fail_send_buffer = Some(MmalStatus::Eio);
        assert_eq!(
            hw_mmal_subpic_open(None, &mut spe, port, 0, 1),
            MmalStatus::Success
        );

        let fmt = VlcVideoFormat::default();
        let mut sub_buf = SubpicVzcBuffer::default();
        let err = hw_mmal_subpic_update(None, Some(&mut sub_buf), &mut spe, &fmt, None, 500)
            .unwrap_err();
        assert_eq!(err, VlcError::Io("MMAL I/O failure (EIO)".to_owned()));
        // Buffer was returned to the pool instead of leaking
        assert_eq!(
            spe.pool.as_ref().unwrap().queue.len(),
            MMAL_SUBPIC_POOL_SIZE
        );
    }
}
