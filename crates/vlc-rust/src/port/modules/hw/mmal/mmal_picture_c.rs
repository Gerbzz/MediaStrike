//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/mmal_picture.c`
//! (and coupled declarations from `modules/hw/mmal/mmal_picture.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2014 jusst technologies GmbH
//! - Authors: Julian Scheel <julian@jusst.de>, John Cox <jc@kynesim.co.uk>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module is self-contained safe pure Rust (`std` + `crate::prelude::*`)
//! modeling MMAL picture format conversion, port/pool reference management,
//! 8-bit and 10-to-8-bit planar YUV 2D buffer copies, CMA/buffer replication,
//! GPU memory query parsing, and the VZC subpicture buffer pool.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::Duration;

use crate::prelude::*;

/// Recommended number of opaque buffers on MMAL output ports.
/// Think twice before changing this; incorrect values cause havoc upstream.
pub const NUM_ACTUAL_OPAQUE_BUFFERS: u32 = 30;

/// Number of decoder buffer headers.
pub const NUM_DECODER_BUFFER_HEADERS: u32 = 30;

/// Maximum number of MMAL buffer headers held per picture context.
pub const CTX_BUFS_MAX: usize = 4;

/// Allocation granularity (64 KiB) for VZC subpicture pool entries.
pub const POOL_ENT_ALLOC_BLOCK: usize = 0x10000;

/// Default maximum cached entries in a VZC subpicture pool.
pub const VZC_POOL_DEFAULT_MAX_N: usize = 8;

/// Default number of buffer headers created in a VZC subpicture pool.
pub const VZC_POOL_BUF_COUNT: usize = 64;

/// MMAL sentinel timestamp representing an unknown PTS/DTS (`INT64_C(1) << 63`).
pub const MMAL_TIME_UNKNOWN: VlcTick = i64::MIN;

// ---------------------------------------------------------------------------
// Component names
// ---------------------------------------------------------------------------

pub const MMAL_COMPONENT_DEFAULT_RESIZER: &str = "vc.ril.resize";
pub const MMAL_COMPONENT_ISP_RESIZER: &str = "vc.ril.isp";
pub const MMAL_COMPONENT_HVS: &str = "vc.ril.hvs";

// ---------------------------------------------------------------------------
// VLC & MMAL FourCC / Encoding Constants
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

pub const MMAL_ENCODING_NONE: VlcFourcc = VlcFourcc(0);
pub const MMAL_ENCODING_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const MMAL_ENCODING_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const MMAL_ENCODING_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const MMAL_ENCODING_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const MMAL_ENCODING_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const MMAL_ENCODING_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RGB2");
pub const MMAL_ENCODING_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"OPQV");

pub const MMAL_COLOR_SPACE_UNKNOWN: VlcFourcc = VlcFourcc(0);
pub const MMAL_COLOR_SPACE_ITUR_BT601: VlcFourcc = VlcFourcc::from_bytes(*b"Y601");
pub const MMAL_COLOR_SPACE_ITUR_BT709: VlcFourcc = VlcFourcc::from_bytes(*b"Y709");

// ---------------------------------------------------------------------------
// MMAL Parameter IDs & Buffer / Display Flags
// ---------------------------------------------------------------------------

pub const MMAL_PARAMETER_ZERO_COPY: u32 = 0x0001_0008;
pub const MMAL_PARAMETER_EXTRA_BUFFERS: u32 = 0x0001_000b;
pub const MMAL_PARAMETER_DISPLAYREGION: u32 = 0x0002_0000;

pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED: u32 = 1 << 16;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST: u32 = 1 << 17;

pub const MMAL_DISPLAY_SET_FULLSCREEN: u32 = 1 << 2;
pub const MMAL_DISPLAY_SET_DEST_RECT: u32 = 1 << 4;
pub const MMAL_DISPLAY_SET_SRC_RECT: u32 = 1 << 5;
pub const MMAL_DISPLAY_SET_ALPHA: u32 = 1 << 7;
pub const MMAL_DISPLAY_ALPHA_FLAGS_MIX: u32 = 1 << 8;

// ---------------------------------------------------------------------------
// MMAL Status & Core Types
// ---------------------------------------------------------------------------

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalStatus {
    #[default]
    Success,
    Enomem,
    Enospc,
    Einval,
    Enosys,
    Enoent,
    Eio,
    Econn,
    Ecorrupt,
    Enotready,
    Econfig,
    Eisconn,
    Enotconn,
    Eagain,
    Efault,
}

impl MmalStatus {
    /// Mirrors `mmal_status_to_string`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::Enomem => "ENOMEM",
            Self::Enospc => "ENOSPC",
            Self::Einval => "EINVAL",
            Self::Enosys => "ENOSYS",
            Self::Enoent => "ENOENT",
            Self::Eio => "EIO",
            Self::Econn => "ECONN",
            Self::Ecorrupt => "ECORRUPT",
            Self::Enotready => "ENOTREADY",
            Self::Econfig => "ECONFIG",
            Self::Eisconn => "EISCONN",
            Self::Enotconn => "ENOTCONN",
            Self::Eagain => "EAGAIN",
            Self::Efault => "EFAULT",
        }
    }
}

impl fmt::Display for MmalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<MmalStatus> for VlcError {
    fn from(status: MmalStatus) -> Self {
        match status {
            MmalStatus::Enomem => VlcError::NoMem,
            MmalStatus::Einval => VlcError::InvalidArg("MMAL EINVAL".to_string()),
            MmalStatus::Enoent => VlcError::NotFound("MMAL ENOENT".to_string()),
            MmalStatus::Enosys => VlcError::Unsupported("MMAL ENOSYS".to_string()),
            MmalStatus::Eio => VlcError::Io("MMAL EIO".to_string()),
            other => VlcError::Generic(format!("MMAL status {other}")),
        }
    }
}

/// VLC video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
    Srgb,
}

/// MMAL elementary stream type (`MMAL_ES_TYPE_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalEsType {
    #[default]
    Unknown,
    Control,
    Audio,
    Video,
    Subpicture,
}

/// MMAL rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// MMAL video format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub frame_rate: VlcRational,
    pub par: VlcRational,
    pub color_space: VlcFourcc,
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub es_type: MmalEsType,
    pub encoding: VlcFourcc,
    pub encoding_variant: VlcFourcc,
    pub bitrate: u32,
    pub flags: u32,
    pub video: MmalVideoFormat,
}

/// MMAL display region parameter (`MMAL_DISPLAYREGION_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalDisplayRegion {
    pub hdr_id: u32,
    pub hdr_size: u32,
    pub set: u32,
    pub display_num: u32,
    pub fullscreen: i32,
    pub transform: u32,
    pub dest_rect: MmalRect,
    pub src_rect: MmalRect,
    pub noaspect: i32,
    pub mode: u32,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub layer: i32,
    pub copyprotect_required: i32,
    pub alpha: u32,
}

/// Video-specific metadata carried in `MMAL_BUFFER_HEADER_T`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalBufferHeaderVideoSpecific {
    pub planes: u32,
    pub offset: [u32; 4],
    pub pitch: [u32; 4],
    pub flags: u32,
}

/// VLC video frame format (`video_frame_format_t` / `video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFrameFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub space: VideoColorSpace,
}

/// Video picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFrameFormat,
    pub p: Vec<Plane>,
    pub date: VlcTick,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub context: Option<Arc<PicCtxMmal>>,
}

/// Decoder device mode (`mmal_decoder_device_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalDecoderDevice {
    pub is_cma: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecoderDeviceType {
    None,
    Mmal,
    Other,
}

#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub dev_type: DecoderDeviceType,
    pub opaque: Option<MmalDecoderDevice>,
}

/// Mirrors `GetMMALDeviceOpaque` from `mmal_picture.h`.
pub fn get_mmal_device_opaque(dec_dev: Option<&VlcDecoderDevice>) -> Option<MmalDecoderDevice> {
    let dev = dec_dev?;
    if dev.dev_type != DecoderDeviceType::Mmal {
        return None;
    }
    dev.opaque
}

/// Mirrors `hw_mmal_chroma_is_mmal` from `mmal_picture.h`.
pub const fn hw_mmal_chroma_is_mmal(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_MMAL_OPAQUE.0
}

// ---------------------------------------------------------------------------
// CMA Buffer & Pool Abstractions
// ---------------------------------------------------------------------------

/// Contiguous Memory Allocator buffer (`cma_buf_t`).
#[derive(Debug)]
pub struct CmaBuf {
    vc_handle: u32,
    data: Mutex<Vec<u8>>,
}

impl CmaBuf {
    pub fn new(vc_handle: u32, size: usize) -> Self {
        Self {
            vc_handle,
            data: Mutex::new(vec![0u8; size]),
        }
    }

    pub fn size(&self) -> usize {
        self.data.lock().map(|d| d.len()).unwrap_or(0)
    }

    pub fn vc_handle(&self) -> u32 {
        self.vc_handle
    }

    pub fn with_data_mut<R>(&self, f: impl FnOnce(&mut [u8]) -> R) -> VlcResult<R> {
        let mut guard = self
            .data
            .lock()
            .map_err(|_| VlcError::Generic("CMA buffer lock poisoned".to_string()))?;
        Ok(f(&mut guard))
    }

    pub fn with_data<R>(&self, f: impl FnOnce(&[u8]) -> R) -> VlcResult<R> {
        let guard = self
            .data
            .lock()
            .map_err(|_| VlcError::Generic("CMA buffer lock poisoned".to_string()))?;
        Ok(f(&guard))
    }
}

/// CMA buffer pool (`cma_buf_pool_t`).
#[derive(Debug)]
pub struct CmaBufPool {
    pub pool_size: usize,
    pub flight_size: usize,
    pub is_cma: bool,
    pub name: String,
    next_handle: AtomicU32,
}

impl CmaBufPool {
    pub fn new(pool_size: usize, flight_size: usize, is_cma: bool, name: impl Into<String>) -> Self {
        Self {
            pool_size,
            flight_size,
            is_cma,
            name: name.into(),
            next_handle: AtomicU32::new(1),
        }
    }

    pub fn alloc_buf(&self, size: usize) -> Option<Arc<CmaBuf>> {
        if size == 0 {
            return None;
        }
        let hdl = self.next_handle.fetch_add(1, Ordering::Relaxed);
        let hdl = if hdl == 0 {
            self.next_handle.fetch_add(1, Ordering::Relaxed)
        } else {
            hdl
        };
        Some(Arc::new(CmaBuf::new(hdl, size)))
    }
}

// ---------------------------------------------------------------------------
// Format & Color Space Conversion
// ---------------------------------------------------------------------------

/// Mirrors `vlc_to_mmal_color_space`.
pub const fn vlc_to_mmal_color_space(vlc_cs: VideoColorSpace) -> VlcFourcc {
    match vlc_cs {
        VideoColorSpace::Bt601 => MMAL_COLOR_SPACE_ITUR_BT601,
        VideoColorSpace::Bt709 => MMAL_COLOR_SPACE_ITUR_BT709,
        _ => MMAL_COLOR_SPACE_UNKNOWN,
    }
}

/// Mirrors `vlc_to_mmal_video_fourcc`.
/// Returns `MMAL_ENCODING_NONE` (`VlcFourcc(0)`) if unsupported.
pub const fn vlc_to_mmal_video_fourcc(vf_vlc: &VideoFrameFormat) -> VlcFourcc {
    match vf_vlc.i_chroma {
        c if c.0 == VLC_CODEC_BGRX.0 => MMAL_ENCODING_BGRA,
        c if c.0 == VLC_CODEC_RGBX.0 => MMAL_ENCODING_RGBA,
        c if c.0 == VLC_CODEC_XBGR.0 => MMAL_ENCODING_ABGR,
        c if c.0 == VLC_CODEC_XRGB.0 => MMAL_ENCODING_ARGB,
        c if c.0 == VLC_CODEC_RGB565BE.0 => MMAL_ENCODING_RGB16,
        c if c.0 == VLC_CODEC_I420.0 => MMAL_ENCODING_I420,
        c if c.0 == VLC_CODEC_RGBA.0 => MMAL_ENCODING_RGBA,
        c if c.0 == VLC_CODEC_BGRA.0 => MMAL_ENCODING_BGRA,
        c if c.0 == VLC_CODEC_ARGB.0 => MMAL_ENCODING_ARGB,
        c if c.0 == VLC_CODEC_ABGR.0 => MMAL_ENCODING_ABGR,
        c if c.0 == VLC_CODEC_MMAL_OPAQUE.0 => MMAL_ENCODING_OPAQUE,
        _ => MMAL_ENCODING_NONE,
    }
}

/// Returns bits-per-pixel for common VLC chroma codes (`vlc_fourcc_GetChromaBPP`).
pub const fn vlc_fourcc_get_chroma_bpp(chroma: VlcFourcc) -> u32 {
    match chroma {
        c if c.0 == VLC_CODEC_BGRX.0
            || c.0 == VLC_CODEC_RGBX.0
            || c.0 == VLC_CODEC_XBGR.0
            || c.0 == VLC_CODEC_XRGB.0
            || c.0 == VLC_CODEC_RGBA.0
            || c.0 == VLC_CODEC_BGRA.0
            || c.0 == VLC_CODEC_ARGB.0
            || c.0 == VLC_CODEC_ABGR.0 =>
        {
            32
        }
        c if c.0 == VLC_CODEC_RGB24.0 || c.0 == VLC_CODEC_BGR24.0 => 24,
        c if c.0 == VLC_CODEC_RGB565BE.0 || c.0 == VLC_CODEC_RGB565LE.0 => 16,
        c if c.0 == VLC_CODEC_I420.0 || c.0 == VLC_CODEC_NV12.0 => 12,
        c if c.0 == VLC_CODEC_GREY.0 => 8,
        _ => 0,
    }
}

fn vlc_fmt_to_video_format(vf_mmal: &mut MmalVideoFormat, vf_vlc: &VideoFrameFormat) {
    let wmask = if vf_vlc.i_chroma == VLC_CODEC_I420 {
        31
    } else {
        15
    };

    vf_mmal.width = (vf_vlc.i_width + wmask) & !wmask;
    vf_mmal.height = (vf_vlc.i_height + 15) & !15;
    vf_mmal.crop.x = vf_vlc.i_x_offset as i32;
    vf_mmal.crop.y = vf_vlc.i_y_offset as i32;
    vf_mmal.crop.width = vf_vlc.i_visible_width as i32;
    vf_mmal.crop.height = vf_vlc.i_visible_height as i32;
    if vf_vlc.i_sar_num == 0 || vf_vlc.i_sar_den == 0 {
        vf_mmal.par.num = 1;
        vf_mmal.par.den = 1;
    } else {
        vf_mmal.par.num = vf_vlc.i_sar_num;
        vf_mmal.par.den = vf_vlc.i_sar_den;
    }
    vf_mmal.frame_rate.num = vf_vlc.i_frame_rate;
    vf_mmal.frame_rate.den = vf_vlc.i_frame_rate_base;
    vf_mmal.color_space = vlc_to_mmal_color_space(vf_vlc.space);
}

/// Mirrors `hw_mmal_vlc_fmt_to_mmal_fmt`.
pub fn hw_mmal_vlc_fmt_to_mmal_fmt(es_fmt: &mut MmalEsFormat, vf_vlc: &VideoFrameFormat) {
    vlc_fmt_to_video_format(&mut es_fmt.video, vf_vlc);
}

/// Mirrors `hw_mmal_vlc_pic_to_mmal_fmt_update`.
///
/// Compares all fields except `frame_rate`; if any differ, updates `es_fmt.video`
/// (including `frame_rate`) and returns `true`.
pub fn hw_mmal_vlc_pic_to_mmal_fmt_update(es_fmt: &mut MmalEsFormat, pic: &Picture) -> bool {
    let mut vf_new = MmalVideoFormat::default();
    vlc_fmt_to_video_format(&mut vf_new, &pic.format);

    let vf_old = &mut es_fmt.video;
    if vf_new.width != vf_old.width
        || vf_new.height != vf_old.height
        || vf_new.crop.x != vf_old.crop.x
        || vf_new.crop.y != vf_old.crop.y
        || vf_new.crop.width != vf_old.crop.width
        || vf_new.crop.height != vf_old.crop.height
        || vf_new.par.num != vf_old.par.num
        || vf_new.par.den != vf_old.par.den
        // Frame rate ignored in comparison
        || vf_new.color_space != vf_old.color_space
    {
        *vf_old = vf_new;
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// MMAL Buffer Header, Queue, Pool, and Port
// ---------------------------------------------------------------------------

pub type PreReleaseCb = Box<dyn FnOnce(&Arc<MmalBufferHeader>) -> bool + Send + Sync>;
pub type PoolReleaseCb =
    Arc<dyn Fn(&Arc<MmalPool>, &Arc<MmalBufferHeader>) -> bool + Send + Sync>;
pub type MmalPortBhCb = Arc<dyn Fn(&Arc<MmalPort>, Arc<MmalBufferHeader>) + Send + Sync>;

/// Typed attachment stored on `MmalBufferHeader` in place of raw `void *user_data`.
#[derive(Clone)]
pub enum BufferUserData {
    Vzc(Arc<Mutex<VzcSubbufEnt>>),
    Tag(u64),
}

/// Mutable state of an `MmalBufferHeader`.
pub struct MmalBufferHeaderState {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub vc_handle: u32,
    pub alloc_size: u32,
    pub length: u32,
    pub offset: u32,
    pub flags: u32,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub video_specific: MmalBufferHeaderVideoSpecific,
    pub user_data: Option<BufferUserData>,
    pub pre_release_cb: Option<PreReleaseCb>,
    pub replicated_from: Option<Arc<MmalBufferHeader>>,
}

impl fmt::Debug for MmalBufferHeaderState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MmalBufferHeaderState")
            .field("cmd", &self.cmd)
            .field("vc_handle", &self.vc_handle)
            .field("alloc_size", &self.alloc_size)
            .field("length", &self.length)
            .field("offset", &self.offset)
            .field("flags", &self.flags)
            .field("pts", &self.pts)
            .field("dts", &self.dts)
            .finish()
    }
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
pub struct MmalBufferHeader {
    pub state: Mutex<MmalBufferHeaderState>,
    ref_count: AtomicUsize,
    owner_pool: Mutex<Weak<MmalPool>>,
}

impl fmt::Debug for MmalBufferHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MmalBufferHeader")
            .field("ref_count", &self.ref_count.load(Ordering::Relaxed))
            .finish()
    }
}

impl MmalBufferHeader {
    pub fn new(payload_size: u32) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(MmalBufferHeaderState {
                cmd: 0,
                data: vec![0u8; payload_size as usize],
                vc_handle: 0,
                alloc_size: payload_size,
                length: 0,
                offset: 0,
                flags: 0,
                pts: MMAL_TIME_UNKNOWN,
                dts: MMAL_TIME_UNKNOWN,
                video_specific: MmalBufferHeaderVideoSpecific::default(),
                user_data: None,
                pre_release_cb: None,
                replicated_from: None,
            }),
            ref_count: AtomicUsize::new(0),
            owner_pool: Mutex::new(Weak::new()),
        })
    }

    pub fn set_owner_pool(&self, pool: &Arc<MmalPool>) {
        if let Ok(mut owner) = self.owner_pool.lock() {
            *owner = Arc::downgrade(pool);
        }
    }

    /// Mirrors `mmal_buffer_header_reset`.
    pub fn reset(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.cmd = 0;
            st.length = 0;
            st.offset = 0;
            st.flags = 0;
            st.pts = MMAL_TIME_UNKNOWN;
            st.dts = MMAL_TIME_UNKNOWN;
            st.video_specific = MmalBufferHeaderVideoSpecific::default();
            st.replicated_from = None;
        }
    }

    /// Mirrors `mmal_buffer_header_pre_release_cb_set`.
    pub fn pre_release_cb_set(&self, cb: Option<PreReleaseCb>) {
        if let Ok(mut st) = self.state.lock() {
            st.pre_release_cb = cb;
        }
    }

    /// Mirrors `mmal_buffer_header_acquire`.
    pub fn acquire(&self) {
        self.ref_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }

    /// Mirrors `mmal_buffer_header_replicate`.
    pub fn replicate(self: &Arc<Self>, src: &Arc<Self>) -> MmalStatus {
        if Arc::ptr_eq(self, src) {
            return MmalStatus::Einval;
        }
        let (vc_handle, alloc_size, length, offset, flags, pts, dts, video_specific) = {
            let Ok(src_st) = src.state.lock() else {
                return MmalStatus::Efault;
            };
            (
                src_st.vc_handle,
                src_st.alloc_size,
                src_st.length,
                src_st.offset,
                src_st.flags,
                src_st.pts,
                src_st.dts,
                src_st.video_specific,
            )
        };
        let Ok(mut dst_st) = self.state.lock() else {
            return MmalStatus::Efault;
        };
        src.acquire();
        dst_st.vc_handle = vc_handle;
        dst_st.alloc_size = alloc_size;
        dst_st.length = length;
        dst_st.offset = offset;
        dst_st.flags = flags;
        dst_st.pts = pts;
        dst_st.dts = dts;
        dst_st.video_specific = video_specific;
        dst_st.replicated_from = Some(Arc::clone(src));
        MmalStatus::Success
    }
}

/// Mirrors `mmal_buffer_header_release`.
pub fn mmal_buffer_header_release(buf: Arc<MmalBufferHeader>) {
    let prev = buf.ref_count.fetch_sub(1, Ordering::AcqRel);
    if prev != 1 {
        return;
    }

    let (pre_cb, replicated_from) = {
        match buf.state.lock() {
            Ok(mut st) => (st.pre_release_cb.take(), st.replicated_from.take()),
            Err(_) => (None, None),
        }
    };

    if let Some(src) = replicated_from {
        mmal_buffer_header_release(src);
    }

    if let Some(cb) = pre_cb {
        if cb(&buf) {
            return;
        }
    }

    let owner = buf
        .owner_pool
        .lock()
        .ok()
        .and_then(|w| w.upgrade());
    if let Some(pool) = owner {
        let keep_in_pool = if let Ok(cb_guard) = pool.release_cb.lock() {
            if let Some(cb) = cb_guard.as_ref() {
                cb(&pool, &buf)
            } else {
                true
            }
        } else {
            true
        };
        if keep_in_pool {
            pool.queue.put(buf);
        }
    }
}

/// Thread-safe FIFO buffer queue (`MMAL_QUEUE_T`).
pub struct MmalQueue {
    inner: Mutex<VecDeque<Arc<MmalBufferHeader>>>,
    cv: Condvar,
}

impl fmt::Debug for MmalQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let len = self.inner.lock().map(|q| q.len()).unwrap_or(0);
        f.debug_struct("MmalQueue").field("len", &len).finish()
    }
}

impl MmalQueue {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map(|q| q.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn put(&self, buf: Arc<MmalBufferHeader>) {
        if let Ok(mut q) = self.inner.lock() {
            q.push_back(buf);
            self.cv.notify_one();
        }
    }

    /// Mirrors `mmal_queue_put_back`.
    pub fn put_back(&self, buf: Arc<MmalBufferHeader>) {
        if let Ok(mut q) = self.inner.lock() {
            q.push_front(buf);
            self.cv.notify_one();
        }
    }

    /// Mirrors `mmal_queue_get`.
    pub fn get(&self) -> Option<Arc<MmalBufferHeader>> {
        let mut q = self.inner.lock().ok()?;
        let buf = q.pop_front()?;
        buf.ref_count.store(1, Ordering::Release);
        Some(buf)
    }

    /// Bounded wait helper mimicking `mmal_queue_wait` with a safe timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> Option<Arc<MmalBufferHeader>> {
        let mut q = self.inner.lock().ok()?;
        if q.is_empty() {
            let (guard, _) = self.cv.wait_timeout(q, timeout).ok()?;
            q = guard;
        }
        let buf = q.pop_front()?;
        buf.ref_count.store(1, Ordering::Release);
        Some(buf)
    }
}

/// MMAL buffer pool (`MMAL_POOL_T`).
pub struct MmalPool {
    pub queue: Arc<MmalQueue>,
    headers_num: u32,
    payload_size: u32,
    release_cb: Mutex<Option<PoolReleaseCb>>,
}

impl fmt::Debug for MmalPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MmalPool")
            .field("headers_num", &self.headers_num)
            .field("payload_size", &self.payload_size)
            .field("queue_len", &self.queue.len())
            .finish()
    }
}

impl MmalPool {
    /// Mirrors `mmal_pool_create`.
    pub fn create(headers: u32, payload_size: u32) -> Arc<Self> {
        let pool = Arc::new(Self {
            queue: MmalQueue::new(),
            headers_num: headers,
            payload_size,
            release_cb: Mutex::new(None),
        });
        for _ in 0..headers {
            let hdr = MmalBufferHeader::new(payload_size);
            hdr.set_owner_pool(&pool);
            pool.queue.put(hdr);
        }
        pool
    }

    /// Mirrors `mmal_pool_callback_set`.
    pub fn callback_set(&self, cb: Option<PoolReleaseCb>) {
        if let Ok(mut guard) = self.release_cb.lock() {
            *guard = cb;
        }
    }

    /// Mirrors `mmal_pool_destroy`.
    pub fn destroy(&self) {
        if let Ok(mut guard) = self.release_cb.lock() {
            *guard = None;
        }
        while let Some(buf) = self.queue.get() {
            if let Ok(mut owner) = buf.owner_pool.lock() {
                *owner = Weak::new();
            }
            if let Ok(mut st) = buf.state.lock() {
                st.pre_release_cb = None;
                st.user_data = None;
            }
        }
    }
}

/// MMAL port (`MMAL_PORT_T`).
pub struct MmalPort {
    pub name: String,
    pub format: Mutex<MmalEsFormat>,
    pub is_enabled: AtomicBool,
    pub buffer_num: AtomicU32,
    pub buffer_size: AtomicU32,
    pub buffer_size_recommended: u32,
    pub extra_buffers: AtomicU32,
    pub zero_copy: AtomicBool,
    pub sent_buffers: Mutex<VecDeque<Arc<MmalBufferHeader>>>,
    pub callback: Mutex<Option<MmalPortBhCb>>,
    pub fail_send: AtomicBool,
    pub fail_enable: AtomicBool,
}

impl fmt::Debug for MmalPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MmalPort")
            .field("name", &self.name)
            .field("is_enabled", &self.is_enabled.load(Ordering::Relaxed))
            .field("buffer_num", &self.buffer_num.load(Ordering::Relaxed))
            .field("buffer_size", &self.buffer_size.load(Ordering::Relaxed))
            .finish()
    }
}

impl MmalPort {
    pub fn new(name: impl Into<String>, buffer_size_recommended: u32) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            format: Mutex::new(MmalEsFormat::default()),
            is_enabled: AtomicBool::new(false),
            buffer_num: AtomicU32::new(0),
            buffer_size: AtomicU32::new(0),
            buffer_size_recommended,
            extra_buffers: AtomicU32::new(0),
            zero_copy: AtomicBool::new(false),
            sent_buffers: Mutex::new(VecDeque::new()),
            callback: Mutex::new(None),
            fail_send: AtomicBool::new(false),
            fail_enable: AtomicBool::new(false),
        })
    }

    pub fn parameter_set_uint32(&self, id: u32, val: u32) -> MmalStatus {
        match id {
            MMAL_PARAMETER_EXTRA_BUFFERS => {
                self.extra_buffers.store(val, Ordering::Release);
                MmalStatus::Success
            }
            _ => MmalStatus::Enosys,
        }
    }

    pub fn parameter_set_bool(&self, id: u32, val: bool) -> MmalStatus {
        match id {
            MMAL_PARAMETER_ZERO_COPY => {
                self.zero_copy.store(val, Ordering::Release);
                MmalStatus::Success
            }
            _ => MmalStatus::Enosys,
        }
    }

    pub fn format_commit(&self) -> MmalStatus {
        MmalStatus::Success
    }

    pub fn enable(&self, cb: Option<MmalPortBhCb>) -> MmalStatus {
        if self.fail_enable.load(Ordering::Acquire) {
            return MmalStatus::Einval;
        }
        if let Ok(mut guard) = self.callback.lock() {
            *guard = cb;
        }
        self.is_enabled.store(true, Ordering::Release);
        MmalStatus::Success
    }

    pub fn disable(&self) -> MmalStatus {
        self.is_enabled.store(false, Ordering::Release);
        if let Ok(mut guard) = self.callback.lock() {
            *guard = None;
        }
        if let Ok(mut sent) = self.sent_buffers.lock() {
            while let Some(buf) = sent.pop_front() {
                mmal_buffer_header_release(buf);
            }
        }
        MmalStatus::Success
    }

    pub fn send_buffer(&self, buf: Arc<MmalBufferHeader>) -> MmalStatus {
        if self.fail_send.load(Ordering::Acquire) || !self.is_enabled.load(Ordering::Acquire) {
            return MmalStatus::Enotready;
        }
        match self.sent_buffers.lock() {
            Ok(mut sent) => {
                sent.push_back(buf);
                MmalStatus::Success
            }
            Err(_) => MmalStatus::Efault,
        }
    }
}

/// Reference-counted port + pool pair (`hw_mmal_port_pool_ref_t`).
#[derive(Debug)]
pub struct HwMmalPortPoolRef {
    refs: AtomicUsize,
    pub pool: Arc<MmalPool>,
    pub port: Arc<MmalPort>,
}

impl HwMmalPortPoolRef {
    pub fn create(port: Arc<MmalPort>, headers: u32, payload_size: u32) -> Arc<Self> {
        let pool = MmalPool::create(headers, payload_size);
        Arc::new(Self {
            refs: AtomicUsize::new(1),
            pool,
            port,
        })
    }

    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }

    pub fn acquire(&self) {
        self.refs.fetch_add(1, Ordering::AcqRel);
    }
}

fn kill_ppr(ppr: &Arc<HwMmalPortPoolRef>) {
    if ppr.port.is_enabled.load(Ordering::Acquire) {
        // Avoid annoyed messages from MMAL when we kill the pool.
        let _ = ppr.port.disable();
    }
    ppr.pool.destroy();
}

/// Mirrors `hw_mmal_port_pool_ref_release`.
pub fn hw_mmal_port_pool_ref_release(ppr: Option<Arc<HwMmalPortPoolRef>>, in_cb: bool) {
    let Some(ppr) = ppr else {
        return;
    };
    if ppr.refs.fetch_sub(1, Ordering::AcqRel) != 1 {
        return;
    }
    if in_cb {
        std::thread::spawn(move || {
            kill_ppr(&ppr);
        });
    } else {
        kill_ppr(&ppr);
    }
}

/// Put buffer in port if possible; if not, release to pool.
/// Returns `true` if sent to port, `false` if recycled.
///
/// Mirrors `hw_mmal_port_pool_ref_recycle`.
pub fn hw_mmal_port_pool_ref_recycle(
    ppr: &HwMmalPortPoolRef,
    buf: Arc<MmalBufferHeader>,
) -> bool {
    buf.reset();
    if let Ok(mut st) = buf.state.lock() {
        st.user_data = None;
    }

    if ppr.port.send_buffer(Arc::clone(&buf)) == MmalStatus::Success {
        return true;
    }
    mmal_buffer_header_release(buf);
    false
}

/// Mirrors `hw_mmal_port_pool_ref_fill`.
pub fn hw_mmal_port_pool_ref_fill(ppr: &HwMmalPortPoolRef) -> MmalStatus {
    let mut err = MmalStatus::Success;
    while let Some(buf) = ppr.pool.queue.get() {
        err = ppr.port.send_buffer(Arc::clone(&buf));
        if err != MmalStatus::Success {
            ppr.pool.queue.put_back(buf);
            break;
        }
    }
    err
}

/// Configures an MMAL output port for opaque zero-copy buffers and enables it.
///
/// Mirrors `hw_mmal_opaque_output`.
pub fn hw_mmal_opaque_output(
    port: Arc<MmalPort>,
    extra_buffers: u32,
    callback: Option<MmalPortBhCb>,
) -> Result<Arc<HwMmalPortPoolRef>, MmalStatus> {
    let status = port.parameter_set_uint32(MMAL_PARAMETER_EXTRA_BUFFERS, extra_buffers);
    if status != MmalStatus::Success {
        return Err(status);
    }

    let status = port.parameter_set_bool(MMAL_PARAMETER_ZERO_COPY, true);
    if status != MmalStatus::Success {
        return Err(status);
    }

    {
        let Ok(mut fmt) = port.format.lock() else {
            return Err(MmalStatus::Efault);
        };
        fmt.encoding = MMAL_ENCODING_OPAQUE;
        fmt.encoding_variant = MMAL_ENCODING_NONE;
    }

    let status = port.format_commit();
    if status != MmalStatus::Success {
        return Err(status);
    }

    port.buffer_num
        .store(NUM_ACTUAL_OPAQUE_BUFFERS, Ordering::Release);
    port.buffer_size
        .store(port.buffer_size_recommended, Ordering::Release);

    let ppr = HwMmalPortPoolRef::create(
        Arc::clone(&port),
        NUM_ACTUAL_OPAQUE_BUFFERS,
        port.buffer_size_recommended,
    );

    let status = port.enable(callback);
    if status != MmalStatus::Success {
        hw_mmal_port_pool_ref_release(Some(ppr), false);
        return Err(status);
    }

    Ok(ppr)
}

// ---------------------------------------------------------------------------
// Picture Context (`pic_ctx_mmal_t`)
// ---------------------------------------------------------------------------

/// MMAL picture context (`pic_ctx_mmal_t`).
#[derive(Debug)]
pub struct PicCtxMmal {
    pub cb: Option<Arc<CmaBuf>>,
    pub buf_count: usize,
    pub bufs: [Option<Arc<MmalBufferHeader>>; CTX_BUFS_MAX],
}

impl PicCtxMmal {
    /// Mirrors `hw_mmal_pic_ctx_copy`.
    pub fn copy(&self) -> Self {
        let mut bufs: [Option<Arc<MmalBufferHeader>>; CTX_BUFS_MAX] = Default::default();
        let count = self.buf_count.min(CTX_BUFS_MAX);
        for i in 0..count {
            if let Some(buf) = &self.bufs[i] {
                buf.acquire();
                bufs[i] = Some(Arc::clone(buf));
            }
        }
        Self {
            cb: self.cb.clone(),
            buf_count: count,
            bufs,
        }
    }
}

impl Drop for PicCtxMmal {
    /// Mirrors `hw_mmal_pic_ctx_destroy`.
    fn drop(&mut self) {
        let count = self.buf_count.min(CTX_BUFS_MAX);
        for i in 0..count {
            if let Some(buf) = self.bufs[i].take() {
                mmal_buffer_header_release(buf);
            }
        }
        self.cb = None;
    }
}

/// Mirrors `hw_mmal_pic_sub_buf_get`.
pub fn hw_mmal_pic_sub_buf_get(pic: &Picture, sub_no: usize) -> Option<Arc<MmalBufferHeader>> {
    let ctx = pic.context.as_ref()?;
    let idx = sub_no.checked_add(1)?;
    if idx >= ctx.buf_count || idx >= CTX_BUFS_MAX {
        return None;
    }
    ctx.bufs[idx].clone()
}

/// Mirrors `hw_mmal_gen_context`.
pub fn hw_mmal_gen_context(
    buf: Arc<MmalBufferHeader>,
    ppr: Option<Arc<HwMmalPortPoolRef>>,
) -> Arc<PicCtxMmal> {
    if let Some(ppr) = ppr {
        ppr.acquire();
        let ppr_cb = Arc::clone(&ppr);
        buf.pre_release_cb_set(Some(Box::new(move |b: &Arc<MmalBufferHeader>| -> bool {
            // Kill callback to avoid cycles, re-acquire, recycle, then release ppr.
            b.pre_release_cb_set(None);
            b.acquire();
            hw_mmal_port_pool_ref_recycle(&ppr_cb, Arc::clone(b));
            hw_mmal_port_pool_ref_release(Some(ppr_cb), true);
            true
        })));
        if let Ok(mut st) = buf.state.lock() {
            st.user_data = None;
        }
    }

    let mut bufs: [Option<Arc<MmalBufferHeader>>; CTX_BUFS_MAX] = Default::default();
    bufs[0] = Some(buf);

    Arc::new(PicCtxMmal {
        cb: None,
        buf_count: 1,
        bufs,
    })
}

// ---------------------------------------------------------------------------
// 2D Pixel Copy & 10-to-8-bit Conversion
// ---------------------------------------------------------------------------

/// Cache clean + invalidate hook matching `flush_range` (`vcsm_clean_invalid2`).
/// In pure-Rust host memory no hardware VCSM ioctl is issued.
#[inline]
pub fn flush_range(_buf: &[u8]) {}

/// Converts `n` 16-bit little-endian 10-bit samples into 8-bit samples (`>> 2`).
///
/// Mirrors `piccpy_10_to_8_c`.
pub fn piccpy_10_to_8(dest: &mut [u8], src: &[u8], n: usize) {
    let max_n = n.min(dest.len()).min(src.len() / 2);
    for i in 0..max_n {
        let s = u16::from_le_bytes([src[i * 2], src[i * 2 + 1]]);
        dest[i] = (s >> 2) as u8;
    }
}

/// Stride-converting 2D memory copy. Uses a single block copy when strides
/// match and padding is `< 32` bytes; otherwise copies line-by-line.
///
/// Mirrors `mem_copy_2d`.
pub fn mem_copy_2d(
    d_ptr: &mut [u8],
    d_stride: usize,
    s_ptr: &[u8],
    s_stride: usize,
    lines: usize,
    line_len: usize,
) {
    if lines == 0 || line_len == 0 {
        return;
    }
    let total = d_stride.saturating_mul(lines);
    if s_stride == d_stride
        && d_stride < line_len.saturating_add(32)
        && d_ptr.len() >= total
        && s_ptr.len() >= total
    {
        d_ptr[..total].copy_from_slice(&s_ptr[..total]);
    } else {
        for line in 0..lines {
            let d_off = line.saturating_mul(d_stride);
            let s_off = line.saturating_mul(s_stride);
            if d_off >= d_ptr.len() || s_off >= s_ptr.len() {
                break;
            }
            let copy_len = line_len
                .min(d_ptr.len() - d_off)
                .min(s_ptr.len() - s_off);
            d_ptr[d_off..d_off + copy_len].copy_from_slice(&s_ptr[s_off..s_off + copy_len]);
        }
    }
}

/// Stride-converting 2D 10-bit-to-8-bit copy (`line_len` in destination bytes).
///
/// Mirrors `mem_copy_2d_10_to_8`.
pub fn mem_copy_2d_10_to_8(
    d_ptr: &mut [u8],
    d_stride: usize,
    s_ptr: &[u8],
    s_stride: usize,
    lines: usize,
    line_len: usize,
) {
    if lines == 0 || line_len == 0 {
        return;
    }
    let total_d = d_stride.saturating_mul(lines);
    let total_s = s_stride.saturating_mul(lines);
    if s_stride == d_stride.saturating_mul(2)
        && d_stride < line_len.saturating_add(32)
        && d_ptr.len() >= total_d
        && s_ptr.len() >= total_s
    {
        piccpy_10_to_8(&mut d_ptr[..total_d], &s_ptr[..total_s], total_d);
    } else {
        for line in 0..lines {
            let d_off = line.saturating_mul(d_stride);
            let s_off = line.saturating_mul(s_stride);
            if d_off >= d_ptr.len() || s_off >= s_ptr.len() {
                break;
            }
            piccpy_10_to_8(&mut d_ptr[d_off..], &s_ptr[s_off..], line_len);
        }
    }
}

/// Copies a VLC picture's planar YUV data (`I420` or `I420_10L`) into an MMAL
/// `I420` buffer and returns the written byte length.
///
/// Mirrors `hw_mmal_copy_pic_to_buf`.
pub fn hw_mmal_copy_pic_to_buf(
    buf_data: &mut [u8],
    fmt: &MmalEsFormat,
    pic: &Picture,
    is_cma: bool,
) -> VlcResult<u32> {
    if fmt.encoding != MMAL_ENCODING_I420 {
        return Err(VlcError::InvalidArg(format!(
            "expected MMAL I420 encoding, got {}",
            fmt.encoding
        )));
    }
    if pic.p.len() < 3 {
        return Err(VlcError::InvalidArg(
            "picture requires at least 3 planes for I420 copy".to_string(),
        ));
    }

    let video = &fmt.video;
    let width = video.width as usize;
    let height = video.height as usize;
    let crop_w = video.crop.width.max(0) as usize;
    let crop_h = video.crop.height.max(0) as usize;
    let y_size = width.saturating_mul(height);
    let length = y_size.saturating_add(y_size / 2);

    if buf_data.len() < length {
        return Err(VlcError::InvalidArg(format!(
            "destination buffer too small: {} < {length}",
            buf_data.len()
        )));
    }

    match pic.format.i_chroma {
        c if c.0 == VLC_CODEC_I420.0 => {
            let (y_dst, uv_dst) = buf_data.split_at_mut(y_size);
            let (u_dst, v_dst) = uv_dst.split_at_mut(y_size / 4);

            mem_copy_2d(
                y_dst,
                width,
                &pic.p[0].p_pixels,
                pic.p[0].i_pitch,
                crop_h,
                crop_w,
            );
            mem_copy_2d(
                u_dst,
                width / 2,
                &pic.p[1].p_pixels,
                pic.p[1].i_pitch,
                crop_h / 2,
                crop_w / 2,
            );
            mem_copy_2d(
                v_dst,
                width / 2,
                &pic.p[2].p_pixels,
                pic.p[2].i_pitch,
                crop_h / 2,
                crop_w / 2,
            );
        }
        c if c.0 == VLC_CODEC_I420_10L.0 => {
            let (y_dst, uv_dst) = buf_data.split_at_mut(y_size);
            let (u_dst, v_dst) = uv_dst.split_at_mut(y_size / 4);

            mem_copy_2d_10_to_8(
                y_dst,
                width,
                &pic.p[0].p_pixels,
                pic.p[0].i_pitch,
                crop_h,
                crop_w,
            );
            mem_copy_2d_10_to_8(
                u_dst,
                width / 2,
                &pic.p[1].p_pixels,
                pic.p[1].i_pitch,
                crop_h / 2,
                crop_w / 2,
            );
            mem_copy_2d_10_to_8(
                v_dst,
                width / 2,
                &pic.p[2].p_pixels,
                pic.p[2].i_pitch,
                crop_h / 2,
                crop_w / 2,
            );
        }
        other => {
            return Err(VlcError::InvalidArg(format!(
                "unsupported chroma for MMAL copy: {other}"
            )));
        }
    }

    if !is_cma {
        flush_range(&buf_data[..length]);
    }

    Ok(length as u32)
}

// ---------------------------------------------------------------------------
// Picture <-> Buffer Properties, CMA Attach, Copy & Replicate
// ---------------------------------------------------------------------------

/// Mirrors `pic_to_buf_copy_props`.
pub fn pic_to_buf_copy_props(buf: &MmalBufferHeader, pic: &Picture) {
    if let Ok(mut st) = buf.state.lock() {
        if !pic.b_progressive {
            st.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
            st.video_specific.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
        } else {
            st.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
            st.video_specific.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
        }
        if pic.b_top_field_first {
            st.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
            st.video_specific.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
        } else {
            st.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
            st.video_specific.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
        }
        st.pts = if pic.date != VLC_TICK_INVALID {
            pic.date
        } else {
            MMAL_TIME_UNKNOWN
        };
        st.dts = st.pts;
    }
}

/// Mirrors `buf_to_pic_copy_props` from `mmal_picture.h`.
pub fn buf_to_pic_copy_props(pic: &mut Picture, buf: &MmalBufferHeader) {
    if let Ok(st) = buf.state.lock() {
        pic.b_progressive = (st.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED) == 0;
        pic.b_top_field_first = (st.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST) != 0;
        pic.date = if st.pts != MMAL_TIME_UNKNOWN {
            st.pts
        } else if st.dts != MMAL_TIME_UNKNOWN {
            st.dts
        } else {
            VLC_TICK_INVALID
        };
    }
}

/// Mirrors `cma_buf_buf_attach` + `rep_buf_free_cb`.
pub fn cma_buf_buf_attach(buf: &MmalBufferHeader, cb: &Arc<CmaBuf>) -> VlcResult<()> {
    let vc_h = cb.vc_handle();
    if vc_h == 0 {
        return Err(VlcError::Generic("invalid CMA VC handle 0".to_string()));
    }

    buf.reset();
    let cb_size = cb.size() as u32;
    {
        let mut st = buf
            .state
            .lock()
            .map_err(|_| VlcError::Generic("buffer header lock poisoned".to_string()))?;
        st.vc_handle = vc_h;
        st.alloc_size = cb_size;
        st.length = cb_size;
    }

    let cb_ref = Arc::clone(cb);
    buf.pre_release_cb_set(Some(Box::new(move |_hdr: &Arc<MmalBufferHeader>| -> bool {
        drop(cb_ref);
        false
    })));
    Ok(())
}

/// Mirrors `hw_mmal_pic_buf_copied`.
pub fn hw_mmal_pic_buf_copied(
    pic: &Picture,
    rep_pool: &MmalPool,
    port: &MmalPort,
    cbp: &CmaBufPool,
    is_cma: bool,
) -> Option<Arc<MmalBufferHeader>> {
    let buf = rep_pool.queue.wait_timeout(Duration::from_millis(5))?;
    let port_buf_size = port.buffer_size.load(Ordering::Acquire) as usize;
    let Some(cb) = cbp.alloc_buf(port_buf_size) else {
        mmal_buffer_header_release(buf);
        return None;
    };

    if cma_buf_buf_attach(&buf, &cb).is_err() {
        mmal_buffer_header_release(buf);
        return None;
    }

    pic_to_buf_copy_props(&buf, pic);

    let fmt = port.format.lock().ok()?.clone();
    let copied_len = cb
        .with_data_mut(|dst| hw_mmal_copy_pic_to_buf(dst, &fmt, pic, is_cma))
        .ok()?
        .ok();
    let Some(length) = copied_len else {
        mmal_buffer_header_release(buf);
        return None;
    };

    if let Ok(mut st) = buf.state.lock() {
        st.length = length;
        st.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
    }

    Some(buf)
}

/// Mirrors `hw_mmal_pic_buf_replicated`.
pub fn hw_mmal_pic_buf_replicated(
    pic: &Picture,
    rep_pool: &MmalPool,
) -> Option<Arc<MmalBufferHeader>> {
    let ctx = pic.context.as_ref()?;
    let rep_buf = rep_pool.queue.wait_timeout(Duration::from_millis(5))?;

    if let Some(src_buf) = &ctx.bufs[0] {
        if rep_buf.replicate(src_buf) != MmalStatus::Success {
            mmal_buffer_header_release(rep_buf);
            return None;
        }
    } else if let Some(cb) = &ctx.cb {
        if cma_buf_buf_attach(&rep_buf, cb).is_err() {
            mmal_buffer_header_release(rep_buf);
            return None;
        }
    } else {
        mmal_buffer_header_release(rep_buf);
        return None;
    }

    pic_to_buf_copy_props(&rep_buf, pic);
    Some(rep_buf)
}

// ---------------------------------------------------------------------------
// GPU Memory Query Parsing & Model Detection
// ---------------------------------------------------------------------------

static GPU_MEM_CACHE: AtomicI32 = AtomicI32::new(-2);

/// Parses a `vc_gencmd("get_mem gpu")` response string such as `"gpu=76M"`
/// into bytes (`76 << 20`).
pub fn parse_gpu_mem_response(resp: &str) -> Option<i32> {
    let trimmed = resp.trim_end_matches('\0');
    let rest = trimmed.strip_prefix("gpu=")?;
    let num_str = rest.strip_suffix('M')?;
    if num_str.is_empty() || !num_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mb: i32 = num_str.parse().ok()?;
    mb.checked_shl(20)
}

/// Mirrors `hw_mmal_get_gpu_mem`.
/// In pure-Rust host builds without VCHI firmware transport, returns `-1`
/// (cached after first probe).
pub fn hw_mmal_get_gpu_mem() -> i32 {
    let cached = GPU_MEM_CACHE.load(Ordering::Acquire);
    if cached >= -1 {
        return cached;
    }
    GPU_MEM_CACHE.store(-1, Ordering::Release);
    -1
}

/// Mirrors `rpi_is_model_pi4`.
pub fn rpi_is_model_pi4() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(model) = std::fs::read_to_string("/proc/device-tree/model") {
            return model.contains("Raspberry Pi 4");
        }
    }
    false
}

// ---------------------------------------------------------------------------
// VZC Subpicture Pool (`vzc_pool_ctl_t`, `pool_ent_t`, `vzc_subbuf_ent_t`)
// ---------------------------------------------------------------------------

/// Cached VCSM-backed subpicture buffer entry (`pool_ent_t`).
#[derive(Debug)]
pub struct PoolEnt {
    pub ref_count: AtomicI32,
    pub seq: u32,
    pub size: usize,
    pub vcsm_hdl: i32,
    pub vc_hdl: u32,
    pub buf: Mutex<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub enc_type: VlcFourcc,
    pub pic: Option<Arc<Picture>>,
}

impl PoolEnt {
    fn alloc_new(req_size: usize, vc_hdl: u32) -> Self {
        let alloc_size = (req_size + POOL_ENT_ALLOC_BLOCK - 1) & !(POOL_ENT_ALLOC_BLOCK - 1);
        let alloc_size = alloc_size.max(POOL_ENT_ALLOC_BLOCK);
        Self {
            ref_count: AtomicI32::new(0),
            seq: 0,
            size: alloc_size,
            vcsm_hdl: vc_hdl as i32,
            vc_hdl,
            buf: Mutex::new(vec![0u8; alloc_size]),
            width: 0,
            height: 0,
            enc_type: MMAL_ENCODING_NONE,
            pic: None,
        }
    }
}

#[derive(Debug, Default)]
struct EntListHdr {
    ents: VecDeque<Arc<Mutex<PoolEnt>>>,
}

impl EntListHdr {
    fn extract_tail(&mut self) -> Option<Arc<Mutex<PoolEnt>>> {
        self.ents.pop_back()
    }

    fn add_head(&mut self, ent: Arc<Mutex<PoolEnt>>) {
        self.ents.push_front(ent);
    }

    fn move_from(&mut self, src: &mut EntListHdr) {
        self.ents = std::mem::take(&mut src.ents);
    }

    /// Scans backwards from tail so repeated frame order hits fastest.
    fn extract_pic_ent(&mut self, pic: &Arc<Picture>) -> Option<Arc<Mutex<PoolEnt>>> {
        for idx in (0..self.ents.len()).rev() {
            let matches = self.ents[idx]
                .lock()
                .ok()
                .and_then(|e| e.pic.as_ref().map(|p| Arc::ptr_eq(p, pic)))
                .unwrap_or(false);
            if matches {
                return self.ents.remove(idx);
            }
        }
        None
    }

    fn len(&self) -> usize {
        self.ents.len()
    }
}

/// Sub-buffer attachment (`vzc_subbuf_ent_t`).
#[derive(Debug, Clone)]
pub struct VzcSubbufEnt {
    pub ent: Arc<Mutex<PoolEnt>>,
    pub pic_rect: MmalRect,
    pub orig_dest_rect: MmalRect,
    pub dreg: MmalDisplayRegion,
}

#[derive(Debug, Default)]
struct VzcPoolState {
    ent_pool: EntListHdr,
    ents_cur: EntListHdr,
    ents_prev: EntListHdr,
    next_vc_hdl: u32,
}

/// VZC subpicture pool controller (`vzc_pool_ctl_t`).
pub struct VzcPoolCtl {
    ref_count: AtomicI32,
    max_n: usize,
    seq: AtomicU32,
    state: Mutex<VzcPoolState>,
    pub buf_pool: Arc<MmalPool>,
    pub is_cma: bool,
}

impl fmt::Debug for VzcPoolCtl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VzcPoolCtl")
            .field("ref_count", &self.ref_count.load(Ordering::Relaxed))
            .field("max_n", &self.max_n)
            .field("is_cma", &self.is_cma)
            .finish()
    }
}

impl VzcPoolCtl {
    fn next_seq(&self) -> u32 {
        loop {
            let cur = self.seq.load(Ordering::Relaxed);
            let next = if cur == u32::MAX { 1 } else { cur + 1 };
            if self
                .seq
                .compare_exchange_weak(cur, next, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                return next;
            }
        }
    }

    fn pool_recycle_ent(&self, ent: Arc<Mutex<PoolEnt>>) {
        let new_rc = {
            let Ok(guard) = ent.lock() else {
                return;
            };
            guard.ref_count.fetch_sub(1, Ordering::AcqRel) - 1
        };
        if new_rc != 0 {
            return;
        }
        if let Ok(mut guard) = ent.lock() {
            guard.pic = None;
        }

        let mut evicted: Option<Arc<Mutex<PoolEnt>>> = None;
        if let Ok(mut st) = self.state.lock() {
            if st.ent_pool.len() >= self.max_n {
                evicted = st.ent_pool.extract_tail();
            }
            st.ent_pool.add_head(ent);
        }
        drop(evicted);
    }

    fn pool_recycle_list(&self, ents: VecDeque<Arc<Mutex<PoolEnt>>>) {
        for ent in ents.into_iter().rev() {
            self.pool_recycle_ent(ent);
        }
    }

    fn pool_best_fit(&self, req_size: usize) -> Arc<Mutex<PoolEnt>> {
        let (found, vc_hdl) = {
            let mut st = self.state.lock().expect("vzc pool lock poisoned");
            let mut best_idx: Option<usize> = None;
            let mut best_size = usize::MAX;
            let max_acceptable = req_size.saturating_mul(2).saturating_add(POOL_ENT_ALLOC_BLOCK);

            for (idx, ent_arc) in st.ent_pool.ents.iter().enumerate() {
                if let Ok(ent) = ent_arc.lock() {
                    if ent.size >= req_size
                        && ent.size <= max_acceptable
                        && ent.size < best_size
                    {
                        best_size = ent.size;
                        best_idx = Some(idx);
                    }
                }
            }

            let found = best_idx.and_then(|i| st.ent_pool.ents.remove(i));
            st.next_vc_hdl = st.next_vc_hdl.wrapping_add(1);
            if st.next_vc_hdl == 0 {
                st.next_vc_hdl = 1;
            }
            (found, st.next_vc_hdl)
        };

        let ent = found.unwrap_or_else(|| Arc::new(Mutex::new(PoolEnt::alloc_new(req_size, vc_hdl))));
        let seq = self.next_seq();
        if let Ok(mut guard) = ent.lock() {
            guard.seq = seq;
            guard.ref_count.store(1, Ordering::Release);
        }
        ent
    }
}

/// Mirrors `hw_mmal_vzc_pool_new`.
pub fn hw_mmal_vzc_pool_new(is_cma: bool) -> Arc<VzcPoolCtl> {
    let pc = Arc::new(VzcPoolCtl {
        ref_count: AtomicI32::new(1),
        max_n: VZC_POOL_DEFAULT_MAX_N,
        seq: AtomicU32::new(0),
        state: Mutex::new(VzcPoolState::default()),
        buf_pool: MmalPool::create(VZC_POOL_BUF_COUNT as u32, 0),
        is_cma,
    });

    let pc_weak = Arc::downgrade(&pc);
    pc.buf_pool.callback_set(Some(Arc::new(
        move |_pool: &Arc<MmalPool>, buf: &Arc<MmalBufferHeader>| -> bool {
            let sb = buf
                .state
                .lock()
                .ok()
                .and_then(|mut st| st.user_data.take());
            if let Some(BufferUserData::Vzc(sb_arc)) = sb {
                if let Some(pc) = pc_weak.upgrade() {
                    if let Ok(sb_guard) = sb_arc.lock() {
                        pc.pool_recycle_ent(Arc::clone(&sb_guard.ent));
                        hw_mmal_vzc_pool_release(&pc);
                    }
                }
            }
            true
        },
    )));

    pc
}

/// Mirrors `hw_mmal_vzc_pool_ref`.
pub fn hw_mmal_vzc_pool_ref(pc: &VzcPoolCtl) {
    pc.ref_count.fetch_add(1, Ordering::Relaxed);
}

/// Mirrors `hw_mmal_vzc_pool_release`.
pub fn hw_mmal_vzc_pool_release(pc: &VzcPoolCtl) {
    if pc.ref_count.fetch_sub(1, Ordering::AcqRel) == 1 {
        hw_mmal_vzc_pool_flush(pc);
        if let Ok(mut st) = pc.state.lock() {
            st.ent_pool.ents.clear();
        }
        pc.buf_pool.destroy();
    }
}

/// Mirrors `hw_mmal_vzc_pool_flush`.
pub fn hw_mmal_vzc_pool_flush(pc: &VzcPoolCtl) {
    let (prev, cur) = match pc.state.lock() {
        Ok(mut st) => (
            std::mem::take(&mut st.ents_prev.ents),
            std::mem::take(&mut st.ents_cur.ents),
        ),
        Err(_) => return,
    };
    pc.pool_recycle_list(prev);
    pc.pool_recycle_list(cur);
}

/// Mirrors `hw_mmal_vzc_buf_set_format`.
pub fn hw_mmal_vzc_buf_set_format(
    buf: &MmalBufferHeader,
    es_fmt: &mut MmalEsFormat,
) -> bool {
    let Ok(st) = buf.state.lock() else {
        return false;
    };
    let Some(BufferUserData::Vzc(sb_arc)) = &st.user_data else {
        return false;
    };
    let Ok(sb) = sb_arc.lock() else {
        return false;
    };
    let Ok(ent) = sb.ent.lock() else {
        return false;
    };

    es_fmt.es_type = MmalEsType::Video;
    es_fmt.encoding = ent.enc_type;
    es_fmt.encoding_variant = MMAL_ENCODING_NONE;
    es_fmt.video.width = ent.width;
    es_fmt.video.height = ent.height;
    es_fmt.video.crop = MmalRect {
        x: 0,
        y: 0,
        width: ent.width as i32,
        height: ent.height as i32,
    };
    true
}

/// Mirrors `hw_mmal_vzc_buf_region` (returns a snapshot copy of `dreg`).
pub fn hw_mmal_vzc_buf_region(buf: &MmalBufferHeader) -> Option<MmalDisplayRegion> {
    let st = buf.state.lock().ok()?;
    let BufferUserData::Vzc(sb_arc) = st.user_data.as_ref()? else {
        return None;
    };
    let sb = sb_arc.lock().ok()?;
    Some(sb.dreg.clone())
}

#[inline]
const fn rescale_x(x: i32, mul: i32, div: i32) -> i32 {
    if div == 0 {
        x * mul
    } else {
        (x * mul + div / 2) / div
    }
}

fn rescale_rect(s: &MmalRect, mul_rect: &MmalRect, div_rect: &MmalRect) -> MmalRect {
    MmalRect {
        x: rescale_x(s.x - div_rect.x, mul_rect.width, div_rect.width) + mul_rect.x,
        y: rescale_x(s.y - div_rect.y, mul_rect.height, div_rect.height) + mul_rect.y,
        width: rescale_x(s.width, mul_rect.width, div_rect.width),
        height: rescale_x(s.height, mul_rect.height, div_rect.height),
    }
}

/// Mirrors `hw_mmal_vzc_buf_scale_dest_rect`.
pub fn hw_mmal_vzc_buf_scale_dest_rect(buf: &MmalBufferHeader, scale_rect: Option<&MmalRect>) {
    let Ok(st) = buf.state.lock() else {
        return;
    };
    let Some(BufferUserData::Vzc(sb_arc)) = &st.user_data else {
        return;
    };
    let Ok(mut sb) = sb_arc.lock() else {
        return;
    };

    sb.dreg.dest_rect = match scale_rect {
        None => sb.orig_dest_rect,
        Some(rect) => rescale_rect(&sb.orig_dest_rect, rect, &sb.pic_rect),
    };
}

/// Mirrors `hw_mmal_vzc_buf_seq`.
pub fn hw_mmal_vzc_buf_seq(buf: &MmalBufferHeader) -> Option<u32> {
    let st = buf.state.lock().ok()?;
    let BufferUserData::Vzc(sb_arc) = st.user_data.as_ref()? else {
        return None;
    };
    let sb = sb_arc.lock().ok()?;
    let ent = sb.ent.lock().ok()?;
    Some(ent.seq)
}

/// Converts a VLC subpicture into a cached/aligned MMAL VZC buffer header.
///
/// Mirrors `hw_mmal_vzc_buf_from_pic`.
#[allow(clippy::too_many_arguments)]
pub fn hw_mmal_vzc_buf_from_pic(
    pc: &Arc<VzcPoolCtl>,
    pic: &Arc<Picture>,
    dst_pic_rect: MmalRect,
    x_offset: i32,
    y_offset: i32,
    width: u32,
    height: u32,
    alpha: u32,
    is_first: bool,
) -> Option<Arc<MmalBufferHeader>> {
    let buf = pc.buf_pool.queue.get()?;

    let recycle_prev = {
        let mut st = pc.state.lock().ok()?;
        if is_first || st.ents_cur.len() >= CTX_BUFS_MAX {
            let prev = std::mem::take(&mut st.ents_prev.ents);
            let cur = std::mem::take(&mut st.ents_cur.ents);
            st.ents_prev.ents = cur;
            Some(prev)
        } else {
            None
        }
    };
    if let Some(prev) = recycle_prev {
        pc.pool_recycle_list(prev);
    }

    let fmt = &pic.format;
    let bpp = ((vlc_fourcc_get_chroma_bpp(fmt.i_chroma) + 7) >> 3) as usize;
    if bpp == 0 {
        mmal_buffer_header_release(buf);
        return None;
    }

    let xl = (fmt.i_x_offset & !15) as usize;
    let xr = ((fmt.i_x_offset + fmt.i_visible_width + 15) & !15) as usize;
    let dst_stride = (xr - xl) * bpp;
    let dst_lines = ((fmt.i_visible_height + 15) & !15) as usize;
    let dst_size = dst_stride * dst_lines;

    let mut existing_ent = {
        let mut st = pc.state.lock().ok()?;
        st.ents_prev
            .extract_pic_ent(pic)
            .or_else(|| st.ents_cur.extract_pic_ent(pic))
    };

    let needs_copy = existing_ent.is_none();
    let ent = match existing_ent.take() {
        Some(e) => e,
        None => {
            let e = pc.pool_best_fit(dst_size);
            let enc = vlc_to_mmal_video_fourcc(fmt);
            if enc == MMAL_ENCODING_NONE {
                pc.pool_recycle_ent(e);
                mmal_buffer_header_release(buf);
                return None;
            }
            if let Ok(mut guard) = e.lock() {
                guard.enc_type = enc;
                guard.pic = Some(Arc::clone(pic));
            }
            e
        }
    };

    if let Ok(mut st) = pc.state.lock() {
        st.ents_cur.add_head(Arc::clone(&ent));
    }

    let (vc_hdl, ent_seq) = {
        let guard = ent.lock().ok()?;
        guard.ref_count.fetch_add(1, Ordering::Relaxed);
        (guard.vc_hdl, guard.seq)
    };
    let _ = ent_seq;

    hw_mmal_vzc_pool_ref(pc);

    let dreg = MmalDisplayRegion {
        hdr_id: MMAL_PARAMETER_DISPLAYREGION,
        hdr_size: std::mem::size_of::<MmalDisplayRegion>() as u32,
        set: MMAL_DISPLAY_SET_SRC_RECT
            | MMAL_DISPLAY_SET_DEST_RECT
            | MMAL_DISPLAY_SET_FULLSCREEN
            | MMAL_DISPLAY_SET_ALPHA,
        fullscreen: 0,
        dest_rect: MmalRect::default(),
        alpha: (alpha & 0xff) | MMAL_DISPLAY_ALPHA_FLAGS_MIX,
        src_rect: MmalRect {
            x: (fmt.i_x_offset as usize - xl) as i32,
            y: 0,
            width: fmt.i_visible_width as i32,
            height: fmt.i_visible_height as i32,
        },
        ..Default::default()
    };

    let sb = Arc::new(Mutex::new(VzcSubbufEnt {
        ent: Arc::clone(&ent),
        pic_rect: dst_pic_rect,
        orig_dest_rect: MmalRect {
            x: x_offset,
            y: y_offset,
            width: width as i32,
            height: height as i32,
        },
        dreg,
    }));

    if let Ok(mut st) = buf.state.lock() {
        st.user_data = Some(BufferUserData::Vzc(sb));
        st.cmd = 0;
        st.vc_handle = vc_hdl;
        st.alloc_size = dst_size as u32;
        st.length = dst_size as u32;
        st.offset = 0;
        st.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
        st.pts = if pic.date != VLC_TICK_INVALID {
            pic.date
        } else {
            MMAL_TIME_UNKNOWN
        };
        st.dts = st.pts;
        st.video_specific = MmalBufferHeaderVideoSpecific {
            planes: 1,
            pitch: [dst_stride as u32, 0, 0, 0],
            ..Default::default()
        };
    }

    if needs_copy {
        if let Ok(mut guard) = ent.lock() {
            guard.width = (dst_stride / bpp) as u32;
            guard.height = dst_lines as u32;
            if !pic.p.is_empty() {
                if let Ok(mut dst_buf) = guard.buf.lock() {
                    let src_plane = &pic.p[0];
                    let src_start = xl * bpp + (fmt.i_y_offset as usize) * src_plane.i_pitch;
                    if src_start <= src_plane.p_pixels.len() {
                        mem_copy_2d(
                            &mut dst_buf,
                            dst_stride,
                            &src_plane.p_pixels[src_start..],
                            src_plane.i_pitch,
                            fmt.i_visible_height as usize,
                            dst_stride,
                        );
                    }
                    if !pc.is_cma {
                        let flush_len =
                            (dst_stride * fmt.i_visible_height as usize).min(dst_buf.len());
                        flush_range(&dst_buf[..flush_len]);
                    }
                }
            }
        }
    }

    Some(buf)
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fourcc_color_space_and_format_update() {
        assert_eq!(
            vlc_to_mmal_color_space(VideoColorSpace::Bt601),
            MMAL_COLOR_SPACE_ITUR_BT601
        );
        assert_eq!(
            vlc_to_mmal_color_space(VideoColorSpace::Bt709),
            MMAL_COLOR_SPACE_ITUR_BT709
        );
        assert_eq!(
            vlc_to_mmal_color_space(VideoColorSpace::Undef),
            MMAL_COLOR_SPACE_UNKNOWN
        );

        let vf_i420 = VideoFrameFormat {
            i_chroma: VLC_CODEC_I420,
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_sar_num: 0,
            i_sar_den: 0,
            i_frame_rate: 24000,
            i_frame_rate_base: 1001,
            space: VideoColorSpace::Bt709,
            ..Default::default()
        };
        assert_eq!(vlc_to_mmal_video_fourcc(&vf_i420), MMAL_ENCODING_I420);

        let mut es_fmt = MmalEsFormat::default();
        hw_mmal_vlc_fmt_to_mmal_fmt(&mut es_fmt, &vf_i420);
        // 1920 is multiple of 32; 1080 rounds up to 1088 (multiple of 16).
        assert_eq!(es_fmt.video.width, 1920);
        assert_eq!(es_fmt.video.height, 1088);
        assert_eq!(es_fmt.video.par, VlcRational::new(1, 1));
        assert_eq!(es_fmt.video.color_space, MMAL_COLOR_SPACE_ITUR_BT709);

        // Changing only frame_rate should return false.
        let mut pic = Picture {
            format: vf_i420.clone(),
            ..Default::default()
        };
        pic.format.i_frame_rate = 60;
        pic.format.i_frame_rate_base = 1;
        assert!(!hw_mmal_vlc_pic_to_mmal_fmt_update(&mut es_fmt, &pic));

        // Changing visible width triggers update and refreshes frame_rate too.
        pic.format.i_visible_width = 1900;
        assert!(hw_mmal_vlc_pic_to_mmal_fmt_update(&mut es_fmt, &pic));
        assert_eq!(es_fmt.video.crop.width, 1900);
        assert_eq!(es_fmt.video.frame_rate, VlcRational::new(60, 1));
    }

    #[test]
    fn test_copy_pic_to_buf_i420_and_10bit() {
        let mut fmt = MmalEsFormat {
            es_type: MmalEsType::Video,
            encoding: MMAL_ENCODING_I420,
            ..Default::default()
        };
        fmt.video.width = 4;
        fmt.video.height = 4;
        fmt.video.crop = MmalRect {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };

        // 10-bit I420_10L -> 8-bit MMAL I420
        let mut y_plane = Vec::new();
        for v in 0u16..16 {
            y_plane.extend_from_slice(&(v * 4).to_le_bytes());
        }
        let mut u_plane = Vec::new();
        let mut v_plane = Vec::new();
        for i in 0u16..4 {
            u_plane.extend_from_slice(&((100 + i) * 4).to_le_bytes());
            v_plane.extend_from_slice(&((200 + i) * 4).to_le_bytes());
        }

        let pic = Picture {
            format: VideoFrameFormat {
                i_chroma: VLC_CODEC_I420_10L,
                i_width: 4,
                i_height: 4,
                i_visible_width: 4,
                i_visible_height: 4,
                ..Default::default()
            },
            p: vec![
                Plane {
                    p_pixels: y_plane,
                    i_lines: 4,
                    i_pitch: 8,
                    ..Default::default()
                },
                Plane {
                    p_pixels: u_plane,
                    i_lines: 2,
                    i_pitch: 4,
                    ..Default::default()
                },
                Plane {
                    p_pixels: v_plane,
                    i_lines: 2,
                    i_pitch: 4,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let mut dst = vec![0u8; 24];
        let written = hw_mmal_copy_pic_to_buf(&mut dst, &fmt, &pic, true).unwrap();
        assert_eq!(written, 24);
        assert_eq!(&dst[0..16], &(0u8..16).collect::<Vec<u8>>()[..]);
        assert_eq!(&dst[16..20], &[100, 101, 102, 103]);
        assert_eq!(&dst[20..24], &[200, 201, 202, 203]);
    }

    #[test]
    fn test_opaque_output_and_context_recycle() {
        let port = MmalPort::new("vc.ril.video_decode:out:0", 64);
        let ppr = hw_mmal_opaque_output(Arc::clone(&port), 2, None).unwrap();
        assert!(port.is_enabled.load(Ordering::Acquire));
        assert_eq!(port.buffer_num.load(Ordering::Acquire), NUM_ACTUAL_OPAQUE_BUFFERS);
        assert_eq!(port.extra_buffers.load(Ordering::Acquire), 2);
        assert!(port.zero_copy.load(Ordering::Acquire));

        let buf = ppr.pool.queue.get().unwrap();
        let ctx = hw_mmal_gen_context(Arc::clone(&buf), Some(Arc::clone(&ppr)));
        assert_eq!(ppr.ref_count(), 2);

        let pic = Picture {
            context: Some(Arc::clone(&ctx)),
            ..Default::default()
        };
        assert!(hw_mmal_pic_sub_buf_get(&pic, 0).is_none());

        drop(pic);
        drop(ctx);
        // Context drop released the buffer, triggering pre_release_cb -> recycle to port!
        assert_eq!(port.sent_buffers.lock().unwrap().len(), 1);
        assert_eq!(ppr.ref_count(), 1);

        hw_mmal_port_pool_ref_release(Some(ppr), false);
        assert!(!port.is_enabled.load(Ordering::Acquire));
    }

    #[test]
    fn test_vzc_pool_reuse_and_rect_scaling() {
        let pc = hw_mmal_vzc_pool_new(false);
        let pic = Arc::new(Picture {
            format: VideoFrameFormat {
                i_chroma: VLC_CODEC_RGBA,
                i_width: 20,
                i_height: 12,
                i_x_offset: 0,
                i_y_offset: 0,
                i_visible_width: 20,
                i_visible_height: 12,
                ..Default::default()
            },
            p: vec![Plane {
                p_pixels: vec![0xABu8; 20 * 4 * 12],
                i_lines: 12,
                i_pitch: 20 * 4,
                ..Default::default()
            }],
            date: vlc_tick_from_ms(42),
            ..Default::default()
        });

        let pic_rect = MmalRect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let buf1 = hw_mmal_vzc_buf_from_pic(
            &pc,
            &pic,
            pic_rect,
            10,
            20,
            50,
            25,
            128,
            true,
        )
        .unwrap();
        let seq1 = hw_mmal_vzc_buf_seq(&buf1).unwrap();
        assert_ne!(seq1, 0);

        let scale = MmalRect {
            x: 100,
            y: 200,
            width: 200,
            height: 200,
        };
        hw_mmal_vzc_buf_scale_dest_rect(&buf1, Some(&scale));
        let reg = hw_mmal_vzc_buf_region(&buf1).unwrap();
        assert_eq!(
            reg.dest_rect,
            MmalRect {
                x: 120,
                y: 240,
                width: 100,
                height: 50,
            }
        );

        let mut es_fmt = MmalEsFormat::default();
        assert!(hw_mmal_vzc_buf_set_format(&buf1, &mut es_fmt));
        assert_eq!(es_fmt.encoding, MMAL_ENCODING_RGBA);
        assert_eq!(es_fmt.video.width, 32);
        assert_eq!(es_fmt.video.height, 16);

        // Next frame with same picture reuses the same pool entry (same seq).
        let buf2 = hw_mmal_vzc_buf_from_pic(
            &pc,
            &pic,
            pic_rect,
            10,
            20,
            50,
            25,
            255,
            true,
        )
        .unwrap();
        assert_eq!(hw_mmal_vzc_buf_seq(&buf2), Some(seq1));

        mmal_buffer_header_release(buf1);
        mmal_buffer_header_release(buf2);
        hw_mmal_vzc_pool_release(&pc);
    }

    #[test]
    fn test_gpu_mem_parser_and_props_roundtrip() {
        assert_eq!(parse_gpu_mem_response("gpu=76M\0"), Some(76 << 20));
        assert_eq!(parse_gpu_mem_response("gpu=256M"), Some(256 << 20));
        assert_eq!(parse_gpu_mem_response("arm=768M"), None);
        assert_eq!(parse_gpu_mem_response("gpu=abcM"), None);
        assert_eq!(parse_gpu_mem_response("gpu=64"), None);

        let buf = MmalBufferHeader::new(0);
        let src_pic = Picture {
            date: vlc_tick_from_sec(3),
            b_progressive: false,
            b_top_field_first: true,
            ..Default::default()
        };
        pic_to_buf_copy_props(&buf, &src_pic);

        let mut dst_pic = Picture::default();
        buf_to_pic_copy_props(&mut dst_pic, &buf);
        assert!(!dst_pic.b_progressive);
        assert!(dst_pic.b_top_field_first);
        assert_eq!(dst_pic.date, vlc_tick_from_sec(3));
    }
}
