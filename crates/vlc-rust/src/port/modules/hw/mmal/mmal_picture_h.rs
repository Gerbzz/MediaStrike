//! Pure-Rust port of `videolan/vlc` header `modules/hw/mmal/mmal_picture.h`
//! (Shared header for Broadcom MMAL pictures, opaque buffer pools, and VZC helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/hw/mmal/mmal_picture.h`
//! - Copyright (C) 2014 jusst technologies GmbH
//! - Authors: Julian Scheel <julian@jusst.de>, John Cox <jc@kynesim.co.uk>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Think twice before changing this. Incorrect values cause havoc.
pub const NUM_ACTUAL_OPAQUE_BUFFERS: usize = 30;

/// Number of decoder buffer headers requested from MMAL decoder ports.
pub const NUM_DECODER_BUFFER_HEADERS: usize = 30;

/// MMAL component name for the default VideoCore resizer.
pub const MMAL_COMPONENT_DEFAULT_RESIZER: &str = "vc.ril.resize";
/// MMAL component name for the VideoCore ISP resizer.
pub const MMAL_COMPONENT_ISP_RESIZER: &str = "vc.ril.isp";
/// MMAL component name for the VideoCore Hardware Video Scaler (HVS).
pub const MMAL_COMPONENT_HVS: &str = "vc.ril.hvs";

/// VLC fourcc for Broadcom MMAL opaque buffers (`VLC_FOURCC('M','M','A','L')`).
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");

/// Standard VLC fourccs mapped by MMAL video conversion helpers.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"XRGB");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"R56B");

/// Four-character MMAL encoding/colorspace identifier (`MMAL_FOURCC_T`).
pub type MmalFourcc = u32;

/// Helper to construct an `MmalFourcc` from 4 ASCII bytes (little-endian).
pub const fn mmal_fourcc(bytes: [u8; 4]) -> MmalFourcc {
    u32::from_le_bytes(bytes)
}

/// Sentinel timestamp indicating unknown PTS/DTS (`MMAL_TIME_UNKNOWN = INT64_C(1) << 63`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// MMAL buffer header flags and video-specific flags.
pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED: u32 = 1 << 1;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST: u32 = 1 << 2;

/// MMAL encodings (`MMAL_ENCODING_*`).
pub const MMAL_ENCODING_UNKNOWN: MmalFourcc = 0;
pub const MMAL_ENCODING_I420: MmalFourcc = mmal_fourcc(*b"I420");
pub const MMAL_ENCODING_RGBA: MmalFourcc = mmal_fourcc(*b"RGBA");
pub const MMAL_ENCODING_BGRA: MmalFourcc = mmal_fourcc(*b"BGRA");
pub const MMAL_ENCODING_ARGB: MmalFourcc = mmal_fourcc(*b"ARGB");
pub const MMAL_ENCODING_ABGR: MmalFourcc = mmal_fourcc(*b"ABGR");
pub const MMAL_ENCODING_RGB16: MmalFourcc = mmal_fourcc(*b"RGB2");
pub const MMAL_ENCODING_OPAQUE: MmalFourcc = mmal_fourcc(*b"OPQV");

/// MMAL color spaces (`MMAL_COLOR_SPACE_*`).
pub const MMAL_COLOR_SPACE_UNKNOWN: MmalFourcc = 0;
pub const MMAL_COLOR_SPACE_ITUR_BT601: MmalFourcc = mmal_fourcc(*b"Y601");
pub const MMAL_COLOR_SPACE_ITUR_BT709: MmalFourcc = mmal_fourcc(*b"Y709");

/// Common MMAL port parameter IDs used by `mmal_picture.h` helpers.
pub const MMAL_PARAMETER_EXTRA_BUFFERS: u32 = 0x10002;
pub const MMAL_PARAMETER_ZERO_COPY: u32 = 0x1000b;
pub const MMAL_PARAMETER_DISPLAYREGION: u32 = 0x1000d;

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum MmalStatus {
    #[default]
    Success = 0,
    Enomem = 1,
    Enospc = 2,
    Einval = 3,
    Enosys = 4,
    Enoent = 5,
    Eio = 6,
    Eagain = 7,
    Efault = 8,
    Ecorrupt = 9,
    Enotready = 10,
    Enotconn = 11,
    Eother = 12,
}

impl MmalStatus {
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Success)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::Enomem => "ENOMEM",
            Self::Enospc => "ENOSPC",
            Self::Einval => "EINVAL",
            Self::Enosys => "ENOSYS",
            Self::Enoent => "ENOENT",
            Self::Eio => "EIO",
            Self::Eagain => "EAGAIN",
            Self::Efault => "EFAULT",
            Self::Ecorrupt => "ECORRUPT",
            Self::Enotready => "ENOTREADY",
            Self::Enotconn => "ENOTCONN",
            Self::Eother => "EOTHER",
        }
    }
}

/// 2D integer rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Signed rational number (`MMAL_RATIONAL_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MmalRational {
    pub num: i32,
    pub den: i32,
}

impl Default for MmalRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

/// MMAL video elementary stream format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub frame_rate: MmalRational,
    pub par: MmalRational,
    pub color_space: MmalFourcc,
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

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmalEsFormat {
    pub es_type: MmalEsType,
    pub encoding: MmalFourcc,
    pub encoding_variant: MmalFourcc,
    pub video: MmalVideoFormat,
    pub bitrate: u32,
    pub flags: u32,
    pub extradata: Vec<u8>,
}

/// MMAL display region configuration (`MMAL_DISPLAYREGION_T`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MmalDisplayRegion {
    pub set: u32,
    pub display_num: i32,
    pub fullscreen: bool,
    pub transform: u32,
    pub dest_rect: MmalRect,
    pub src_rect: MmalRect,
    pub noaspect: bool,
    pub mode: u32,
    pub pixel_x: u32,
    pub pixel_y: u32,
    pub layer: i32,
    pub copyprotect_required: bool,
    pub alpha: u32,
}

/// Generic MMAL parameter header (`MMAL_PARAMETER_HEADER_T`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MmalParameterHeader {
    pub id: u32,
    pub size: u32,
}

/// MMAL `uint32_t` parameter (`MMAL_PARAMETER_UINT32_T`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MmalParameterUint32 {
    pub hdr: MmalParameterHeader,
    pub value: u32,
}

/// MMAL boolean parameter (`MMAL_PARAMETER_BOOLEAN_T`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MmalParameterBoolean {
    pub hdr: MmalParameterHeader,
    pub enable: bool,
}

/// Typed parameter value passed to [`mmal_port_parameter_set`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MmalParameterValue {
    Uint32(u32),
    Bool(bool),
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
    Srgb,
}

/// VLC video frame format (`video_frame_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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
    pub b_color_range_full: bool,
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

/// Opaque hardware picture context (`picture_context_t`) carrying MMAL buffer references.
#[derive(Debug, Clone)]
pub struct PictureContext {
    pub sub_bufs: Vec<MmalBufferHeader>,
    pub port_pool_ref: Option<Arc<HwMmalPortPoolRef>>,
    pub cma_buf: Option<Arc<CmaBuf>>,
}

/// VLC picture (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFrameFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub context: Option<PictureContext>,
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone)]
pub struct MmalBufferHeader {
    pub data: Vec<u8>,
    pub alloc_size: u32,
    pub length: u32,
    pub offset: u32,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub video_flags: u32,
    pub seq: u32,
    pub format: Option<MmalEsFormat>,
    pub display_region: Option<MmalDisplayRegion>,
    pub cma_buf: Option<Arc<CmaBuf>>,
    pub user_data_tag: Option<String>,
}

impl Default for MmalBufferHeader {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            alloc_size: 0,
            length: 0,
            offset: 0,
            flags: 0,
            pts: MMAL_TIME_UNKNOWN,
            dts: MMAL_TIME_UNKNOWN,
            video_flags: 0,
            seq: 0,
            format: None,
            display_region: None,
            cma_buf: None,
            user_data_tag: None,
        }
    }
}

impl MmalBufferHeader {
    /// Resets transient header metadata while preserving backing storage.
    pub fn reset(&mut self) {
        self.length = 0;
        self.offset = 0;
        self.flags = 0;
        self.pts = MMAL_TIME_UNKNOWN;
        self.dts = MMAL_TIME_UNKNOWN;
        self.video_flags = 0;
        self.user_data_tag = None;
    }
}

/// Callback type invoked by MMAL port buffer handling (`MMAL_PORT_BH_CB_T`).
pub type MmalPortBhCb = Arc<dyn Fn(&MmalPort, MmalBufferHeader) + Send + Sync>;

/// MMAL port (`MMAL_PORT_T`).
pub struct MmalPort {
    pub name: String,
    pub index: u16,
    pub is_enabled: bool,
    pub format: MmalEsFormat,
    pub buffer_num: u32,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub params_u32: HashMap<u32, u32>,
    pub params_bool: HashMap<u32, bool>,
    pub sent_buffers: VecDeque<MmalBufferHeader>,
    pub callback: Option<MmalPortBhCb>,
    pub userdata_tag: Option<String>,
}

impl Default for MmalPort {
    fn default() -> Self {
        Self {
            name: String::new(),
            index: 0,
            is_enabled: false,
            format: MmalEsFormat::default(),
            buffer_num: 0,
            buffer_size: 0,
            buffer_size_recommended: 0,
            params_u32: HashMap::new(),
            params_bool: HashMap::new(),
            sent_buffers: VecDeque::new(),
            callback: None,
            userdata_tag: None,
        }
    }
}

impl std::fmt::Debug for MmalPort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MmalPort")
            .field("name", &self.name)
            .field("index", &self.index)
            .field("is_enabled", &self.is_enabled)
            .field("buffer_num", &self.buffer_num)
            .field("buffer_size", &self.buffer_size)
            .finish()
    }
}

/// MMAL buffer pool (`MMAL_POOL_T`).
#[derive(Debug, Default)]
pub struct MmalPool {
    pub queue: VecDeque<MmalBufferHeader>,
}

impl MmalPool {
    pub fn new(headers: usize, payload_size: u32) -> Self {
        let mut queue = VecDeque::with_capacity(headers);
        for _ in 0..headers {
            queue.push_back(MmalBufferHeader {
                data: vec![0u8; payload_size as usize],
                alloc_size: payload_size,
                ..MmalBufferHeader::default()
            });
        }
        Self { queue }
    }

    pub fn get(&mut self) -> Option<MmalBufferHeader> {
        self.queue.pop_front()
    }

    pub fn put_back(&mut self, buf: MmalBufferHeader) {
        self.queue.push_front(buf);
    }

    pub fn release(&mut self, mut buf: MmalBufferHeader) {
        buf.reset();
        self.queue.push_back(buf);
    }
}

/// Contiguous Memory Allocator (CMA) buffer (`cma_buf_t` from `mmal_cma.h`).
#[derive(Debug, Clone)]
pub struct CmaBuf {
    pub vc_handle: u32,
    pub data: Vec<u8>,
}

impl CmaBuf {
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// CMA buffer pool (`cma_buf_pool_t` from `mmal_cma.h`).
#[derive(Debug, Default)]
pub struct CmaBufPool {
    pub is_cma: bool,
    pub name: String,
    pub next_handle: u32,
    pub pool_size: usize,
    pub flight_size: usize,
}

impl CmaBufPool {
    pub fn new(pool_size: usize, flight_size: usize, is_cma: bool, name: impl Into<String>) -> Self {
        Self {
            is_cma,
            name: name.into(),
            next_handle: 1,
            pool_size,
            flight_size,
        }
    }

    pub fn alloc_buf(&mut self, size: usize) -> Option<Arc<CmaBuf>> {
        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        Some(Arc::new(CmaBuf {
            vc_handle: handle,
            data: vec![0u8; size],
        }))
    }
}

/// Minimal VLC object descriptor (`vlc_object_t`) for MMAL setup diagnostics.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
}

/// Reference-counted port + pool wrapper (`struct mmal_port_pool_ref_s` / `hw_mmal_port_pool_ref_t`).
#[derive(Debug)]
pub struct HwMmalPortPoolRef {
    refs: AtomicU32,
    pub pool: Mutex<MmalPool>,
    pub port: Mutex<MmalPort>,
}

impl HwMmalPortPoolRef {
    pub fn new(port: MmalPort, headers: usize, payload_size: u32) -> Arc<Self> {
        Arc::new(Self {
            refs: AtomicU32::new(1),
            pool: Mutex::new(MmalPool::new(headers, payload_size)),
            port: Mutex::new(port),
        })
    }

    pub fn ref_count(&self) -> u32 {
        self.refs.load(Ordering::Acquire)
    }

    pub fn add_ref(&self) -> u32 {
        self.refs.fetch_add(1, Ordering::AcqRel) + 1
    }
}

/// Applies an MMAL parameter header + typed payload to a port (`mmal_port_parameter_set`).
pub fn mmal_port_parameter_set(
    port: &mut MmalPort,
    hdr: &MmalParameterHeader,
    value: MmalParameterValue,
) -> MmalStatus {
    match value {
        MmalParameterValue::Uint32(v) => {
            if (hdr.size as usize) < std::mem::size_of::<MmalParameterUint32>() {
                return MmalStatus::Einval;
            }
            port.params_u32.insert(hdr.id, v);
            MmalStatus::Success
        }
        MmalParameterValue::Bool(v) => {
            if (hdr.size as usize) < std::mem::size_of::<MmalParameterBoolean>() {
                return MmalStatus::Einval;
            }
            port.params_bool.insert(hdr.id, v);
            MmalStatus::Success
        }
    }
}

/// Maps a VLC video frame format chroma to the corresponding MMAL fourcc (`vlc_to_mmal_video_fourcc`).
pub fn vlc_to_mmal_video_fourcc(vf_vlc: &VideoFrameFormat) -> MmalFourcc {
    if vf_vlc.i_chroma == VLC_CODEC_BGRX || vf_vlc.i_chroma == VLC_CODEC_BGRA {
        MMAL_ENCODING_BGRA
    } else if vf_vlc.i_chroma == VLC_CODEC_RGBX || vf_vlc.i_chroma == VLC_CODEC_RGBA {
        MMAL_ENCODING_RGBA
    } else if vf_vlc.i_chroma == VLC_CODEC_XBGR || vf_vlc.i_chroma == VLC_CODEC_ABGR {
        MMAL_ENCODING_ABGR
    } else if vf_vlc.i_chroma == VLC_CODEC_XRGB || vf_vlc.i_chroma == VLC_CODEC_ARGB {
        MMAL_ENCODING_ARGB
    } else if vf_vlc.i_chroma == VLC_CODEC_RGB565BE {
        MMAL_ENCODING_RGB16
    } else if vf_vlc.i_chroma == VLC_CODEC_I420 {
        MMAL_ENCODING_I420
    } else if vf_vlc.i_chroma == VLC_CODEC_MMAL_OPAQUE {
        MMAL_ENCODING_OPAQUE
    } else {
        MMAL_ENCODING_UNKNOWN
    }
}

/// Maps a VLC color space enum to the corresponding MMAL color space fourcc (`vlc_to_mmal_color_space`).
pub const fn vlc_to_mmal_color_space(vlc_cs: VideoColorSpace) -> MmalFourcc {
    match vlc_cs {
        VideoColorSpace::Bt601 => MMAL_COLOR_SPACE_ITUR_BT601,
        VideoColorSpace::Bt709 => MMAL_COLOR_SPACE_ITUR_BT709,
        VideoColorSpace::Undef | VideoColorSpace::Bt2020 | VideoColorSpace::Srgb => {
            MMAL_COLOR_SPACE_UNKNOWN
        }
    }
}

fn vlc_fmt_to_video_format(vf_mmal: &mut MmalVideoFormat, vf_vlc: &VideoFrameFormat) {
    let wmask: u32 = if vf_vlc.i_chroma == VLC_CODEC_I420 {
        31
    } else {
        15
    };

    vf_mmal.width = (vf_vlc.i_width.saturating_add(wmask)) & !wmask;
    vf_mmal.height = (vf_vlc.i_height.saturating_add(15)) & !15;
    vf_mmal.crop.x = vf_vlc.i_x_offset as i32;
    vf_mmal.crop.y = vf_vlc.i_y_offset as i32;
    vf_mmal.crop.width = vf_vlc.i_visible_width as i32;
    vf_mmal.crop.height = vf_vlc.i_visible_height as i32;
    if vf_vlc.i_sar_num == 0 || vf_vlc.i_sar_den == 0 {
        vf_mmal.par.num = 1;
        vf_mmal.par.den = 1;
    } else {
        vf_mmal.par.num = vf_vlc.i_sar_num as i32;
        vf_mmal.par.den = vf_vlc.i_sar_den as i32;
    }
    vf_mmal.frame_rate.num = vf_vlc.i_frame_rate as i32;
    vf_mmal.frame_rate.den = vf_vlc.i_frame_rate_base as i32;
    vf_mmal.color_space = vlc_to_mmal_color_space(vf_vlc.space);
}

/// Converts a VLC `video_frame_format_t` into an `MMAL_ES_FORMAT_T` (`hw_mmal_vlc_fmt_to_mmal_fmt`).
pub fn hw_mmal_vlc_fmt_to_mmal_fmt(es_fmt: &mut MmalEsFormat, vf_vlc: &VideoFrameFormat) {
    vlc_fmt_to_video_format(&mut es_fmt.video, vf_vlc);
}

/// Updates `es_fmt` from `pic->format` when any non-framerate geometry/aspect/colorspace field changes.
/// Returns `true` if `es_fmt` was updated (`hw_mmal_vlc_pic_to_mmal_fmt_update`).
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
        || vf_new.color_space != vf_old.color_space
    {
        *vf_old = vf_new;
        true
    } else {
        false
    }
}

fn mem_copy_2d(
    dst: &mut [u8],
    dst_stride: usize,
    src: &[u8],
    src_stride: usize,
    rows: usize,
    row_bytes: usize,
) -> VlcResult<()> {
    for r in 0..rows {
        let d_off = r.saturating_mul(dst_stride);
        let s_off = r.saturating_mul(src_stride);
        if d_off.saturating_add(row_bytes) > dst.len() || s_off.saturating_add(row_bytes) > src.len()
        {
            return Err(VlcError::InvalidArg(
                "picture or destination buffer smaller than copy region".to_owned(),
            ));
        }
        dst[d_off..d_off + row_bytes].copy_from_slice(&src[s_off..s_off + row_bytes]);
    }
    Ok(())
}

fn mem_copy_2d_10_to_8(
    dst: &mut [u8],
    dst_stride: usize,
    src: &[u8],
    src_stride: usize,
    rows: usize,
    cols: usize,
) -> VlcResult<()> {
    for r in 0..rows {
        let d_off = r.saturating_mul(dst_stride);
        let s_off = r.saturating_mul(src_stride);
        let s_row_bytes = cols.saturating_mul(2);
        if d_off.saturating_add(cols) > dst.len() || s_off.saturating_add(s_row_bytes) > src.len() {
            return Err(VlcError::InvalidArg(
                "10-bit picture or destination buffer smaller than copy region".to_owned(),
            ));
        }
        for c in 0..cols {
            let lo = src[s_off + c * 2] as u16;
            let hi = src[s_off + c * 2 + 1] as u16;
            let sample_10 = (lo | (hi << 8)) & 0x03ff;
            dst[d_off + c] = (sample_10 >> 2) as u8;
        }
    }
    Ok(())
}

/// Copies a VLC picture's planar YUV data into an existing MMAL I420 buffer (`hw_mmal_copy_pic_to_buf`).
///
/// Returns the written byte length on success.
pub fn hw_mmal_copy_pic_to_buf(
    buf_data: &mut [u8],
    fmt: &MmalEsFormat,
    pic: &Picture,
    _is_cma: bool,
) -> VlcResult<u32> {
    if fmt.encoding != MMAL_ENCODING_I420 {
        return Err(VlcError::InvalidArg(
            "hw_mmal_copy_pic_to_buf requires MMAL_ENCODING_I420".to_owned(),
        ));
    }
    if pic.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "I420 picture requires at least 3 planes".to_owned(),
        ));
    }

    let video = &fmt.video;
    let width = video.width as usize;
    let height = video.height as usize;
    let crop_w = video.crop.width.max(0) as usize;
    let crop_h = video.crop.height.max(0) as usize;
    let y_size = width.saturating_mul(height);
    let uv_size = y_size / 4;
    let total_len = y_size.saturating_add(y_size / 2);

    if buf_data.len() < total_len {
        return Err(VlcError::InvalidArg(
            "destination MMAL buffer too small for I420 frame".to_owned(),
        ));
    }

    let (y_dst, uv_dst) = buf_data.split_at_mut(y_size);
    let (u_dst, v_dst) = uv_dst.split_at_mut(uv_size);

    if pic.format.i_chroma == VLC_CODEC_I420 {
        mem_copy_2d(y_dst, width, &pic.planes[0].pixels, pic.planes[0].i_pitch, crop_h, crop_w)?;
        mem_copy_2d(
            u_dst,
            width / 2,
            &pic.planes[1].pixels,
            pic.planes[1].i_pitch,
            crop_h / 2,
            crop_w / 2,
        )?;
        mem_copy_2d(
            v_dst,
            width / 2,
            &pic.planes[2].pixels,
            pic.planes[2].i_pitch,
            crop_h / 2,
            crop_w / 2,
        )?;
    } else if pic.format.i_chroma == VLC_CODEC_I420_10L {
        mem_copy_2d_10_to_8(y_dst, width, &pic.planes[0].pixels, pic.planes[0].i_pitch, crop_h, crop_w)?;
        mem_copy_2d_10_to_8(
            u_dst,
            width / 2,
            &pic.planes[1].pixels,
            pic.planes[1].i_pitch,
            crop_h / 2,
            crop_w / 2,
        )?;
        mem_copy_2d_10_to_8(
            v_dst,
            width / 2,
            &pic.planes[2].pixels,
            pic.planes[2].i_pitch,
            crop_h / 2,
            crop_w / 2,
        )?;
    } else {
        return Err(VlcError::InvalidArg(format!(
            "unsupported source chroma {}",
            pic.format.i_chroma
        )));
    }

    Ok(total_len as u32)
}

/// Decrements the reference count of an [`HwMmalPortPoolRef`] and disables the port when reaching zero
/// (`hw_mmal_port_pool_ref_release`). Returns `true` if this release dropped the last reference.
pub fn hw_mmal_port_pool_ref_release(ppr: &HwMmalPortPoolRef, _in_cb: bool) -> bool {
    let prev = ppr
        .refs
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| c.checked_sub(1));
    match prev {
        Ok(1) => {
            if let Ok(mut port) = ppr.port.lock() {
                port.is_enabled = false;
                port.sent_buffers.clear();
            }
            if let Ok(mut pool) = ppr.pool.lock() {
                pool.queue.clear();
            }
            true
        }
        _ => false,
    }
}

/// Recycles a buffer back to the port if enabled, or returns it to the pool (`hw_mmal_port_pool_ref_recycle`).
/// Returns `true` if sent to the port, `false` if returned to the pool.
pub fn hw_mmal_port_pool_ref_recycle(
    ppr: &HwMmalPortPoolRef,
    mut buf: MmalBufferHeader,
) -> bool {
    buf.reset();
    if let Ok(mut port) = ppr.port.lock() {
        if port.is_enabled {
            port.sent_buffers.push_back(buf);
            return true;
        }
    }
    if let Ok(mut pool) = ppr.pool.lock() {
        pool.release(buf);
    }
    false
}

/// Sends all queued buffers from the pool to the port (`hw_mmal_port_pool_ref_fill`).
pub fn hw_mmal_port_pool_ref_fill(ppr: &HwMmalPortPoolRef) -> MmalStatus {
    let mut pool = match ppr.pool.lock() {
        Ok(g) => g,
        Err(_) => return MmalStatus::Eio,
    };
    let mut port = match ppr.port.lock() {
        Ok(g) => g,
        Err(_) => return MmalStatus::Eio,
    };

    while let Some(buf) = pool.get() {
        if !port.is_enabled {
            pool.put_back(buf);
            return MmalStatus::Enotready;
        }
        port.sent_buffers.push_back(buf);
    }
    MmalStatus::Success
}

/// Configures an MMAL output port for zero-copy opaque buffer output (`hw_mmal_opaque_output`).
pub fn hw_mmal_opaque_output(
    obj: &VlcObject,
    port: MmalPort,
    extra_buffers: u32,
    callback: Option<MmalPortBhCb>,
) -> Result<Arc<HwMmalPortPoolRef>, MmalStatus> {
    let mut port = port;
    port.userdata_tag = Some(obj.name.clone());

    let st = port_parameter_set_uint32(&mut port, MMAL_PARAMETER_EXTRA_BUFFERS, extra_buffers);
    if !st.is_ok() {
        return Err(st);
    }

    let st = port_parameter_set_bool(&mut port, MMAL_PARAMETER_ZERO_COPY, true);
    if !st.is_ok() {
        return Err(st);
    }

    port.format.encoding = MMAL_ENCODING_OPAQUE;
    port.format.encoding_variant = 0;
    port.buffer_num = NUM_ACTUAL_OPAQUE_BUFFERS as u32;
    port.buffer_size = port.buffer_size_recommended.max(128);
    port.callback = callback;
    port.is_enabled = true;

    let buf_num = port.buffer_num as usize;
    let buf_size = port.buffer_size;
    Ok(HwMmalPortPoolRef::new(port, buf_num, buf_size))
}

/// Retrieves the `n`-th sub-buffer header attached to a VLC picture's MMAL context (`hw_mmal_pic_sub_buf_get`).
pub fn hw_mmal_pic_sub_buf_get(pic: &Picture, n: usize) -> Option<&MmalBufferHeader> {
    pic.context.as_ref().and_then(|ctx| ctx.sub_bufs.get(n))
}

/// Returns `true` when `chroma` is `VLC_CODEC_MMAL_OPAQUE` (`hw_mmal_chroma_is_mmal`).
pub const fn hw_mmal_chroma_is_mmal(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_MMAL_OPAQUE.0
}

/// Builds a [`PictureContext`] wrapping `buf` and an optional pool reference (`hw_mmal_gen_context`).
pub fn hw_mmal_gen_context(
    buf: MmalBufferHeader,
    ppr: Option<Arc<HwMmalPortPoolRef>>,
) -> PictureContext {
    if let Some(ref pool_ref) = ppr {
        pool_ref.add_ref();
    }
    let cma_buf = buf.cma_buf.clone();
    PictureContext {
        sub_bufs: vec![buf],
        port_pool_ref: ppr,
        cma_buf,
    }
}

/// Reports configured VideoCore GPU memory in MiB (`hw_mmal_get_gpu_mem`).
///
/// In pure-Rust host environments without `/dev/vcio` or `vcgencmd`, checks the
/// `VLC_MMAL_GPU_MEM_MB` environment override if present, defaulting to `0` (unavailable)
/// matching upstream failure behavior when VideoCore query fails.
pub fn hw_mmal_get_gpu_mem() -> i32 {
    std::env::var("VLC_MMAL_GPU_MEM_MB")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|&mb| mb > 0)
        .unwrap_or(0)
}

/// Sets a `uint32_t` parameter on an MMAL port (`port_parameter_set_uint32`).
pub fn port_parameter_set_uint32(port: &mut MmalPort, id: u32, val: u32) -> MmalStatus {
    let param = MmalParameterUint32 {
        hdr: MmalParameterHeader {
            id,
            size: std::mem::size_of::<MmalParameterUint32>() as u32,
        },
        value: val,
    };
    mmal_port_parameter_set(port, &param.hdr, MmalParameterValue::Uint32(param.value))
}

/// Sets a boolean parameter on an MMAL port (`port_parameter_set_bool`).
pub fn port_parameter_set_bool(port: &mut MmalPort, id: u32, val: bool) -> MmalStatus {
    let param = MmalParameterBoolean {
        hdr: MmalParameterHeader {
            id,
            size: std::mem::size_of::<MmalParameterBoolean>() as u32,
        },
        enable: val,
    };
    mmal_port_parameter_set(port, &param.hdr, MmalParameterValue::Bool(param.enable))
}

/// Copies interlacing and timestamp properties from an MMAL buffer header into a VLC picture
/// (`buf_to_pic_copy_props`).
pub fn buf_to_pic_copy_props(pic: &mut Picture, buf: &MmalBufferHeader) {
    // Contrary to docn the interlace & tff flags turn up in the header flags rather than the
    // video specific flags (which appear to be currently unused).
    pic.b_progressive = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED) == 0;
    pic.b_top_field_first = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST) != 0;

    pic.date = if buf.pts != MMAL_TIME_UNKNOWN {
        buf.pts
    } else if buf.dts != MMAL_TIME_UNKNOWN {
        buf.dts
    } else {
        VLC_TICK_INVALID
    };
}

fn pic_to_buf_copy_props(buf: &mut MmalBufferHeader, pic: &Picture) {
    if !pic.b_progressive {
        buf.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
        buf.video_flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
    } else {
        buf.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
        buf.video_flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
    }
    if pic.b_top_field_first {
        buf.flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
        buf.video_flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
    } else {
        buf.flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
        buf.video_flags &= !MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
    }
    buf.pts = if pic.date != VLC_TICK_INVALID {
        pic.date
    } else {
        MMAL_TIME_UNKNOWN
    };
    buf.dts = buf.pts;
}

/// Copies a software picture into an allocated CMA-backed MMAL buffer header (`hw_mmal_pic_buf_copied`).
pub fn hw_mmal_pic_buf_copied(
    pic: &Picture,
    rep_pool: &mut MmalPool,
    port: &MmalPort,
    cbp: &mut CmaBufPool,
    is_cma: bool,
) -> Option<MmalBufferHeader> {
    let mut buf = rep_pool.get()?;
    let cb = match cbp.alloc_buf(port.buffer_size as usize) {
        Some(cb) if cb.vc_handle != 0 => cb,
        _ => {
            rep_pool.release(buf);
            return None;
        }
    };

    buf.reset();
    buf.alloc_size = cb.size() as u32;
    buf.data = cb.data.clone();
    buf.cma_buf = Some(cb);
    pic_to_buf_copy_props(&mut buf, pic);

    match hw_mmal_copy_pic_to_buf(&mut buf.data, &port.format, pic, is_cma) {
        Ok(written) => {
            buf.length = written;
            buf.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;
            Some(buf)
        }
        Err(_) => {
            rep_pool.release(buf);
            None
        }
    }
}

/// Replicates an existing MMAL-backed picture into a header drawn from `rep_pool`
/// (`hw_mmal_pic_buf_replicated`).
pub fn hw_mmal_pic_buf_replicated(
    pic: &Picture,
    rep_pool: &mut MmalPool,
) -> Option<MmalBufferHeader> {
    let ctx = pic.context.as_ref()?;
    let mut rep_buf = rep_pool.get()?;

    if let Some(src_buf) = ctx.sub_bufs.first() {
        rep_buf.data = src_buf.data.clone();
        rep_buf.alloc_size = src_buf.alloc_size;
        rep_buf.length = src_buf.length;
        rep_buf.offset = src_buf.offset;
        rep_buf.flags = src_buf.flags;
        rep_buf.cma_buf = src_buf.cma_buf.clone();
        rep_buf.format = src_buf.format.clone();
        rep_buf.display_region = src_buf.display_region.clone();
    } else if let Some(ref cb) = ctx.cma_buf {
        if cb.vc_handle == 0 {
            rep_pool.release(rep_buf);
            return None;
        }
        rep_buf.reset();
        rep_buf.data = cb.data.clone();
        rep_buf.alloc_size = cb.size() as u32;
        rep_buf.length = rep_buf.alloc_size;
        rep_buf.cma_buf = Some(Arc::clone(cb));
    } else {
        rep_pool.release(rep_buf);
        return None;
    }

    pic_to_buf_copy_props(&mut rep_buf, pic);
    Some(rep_buf)
}

//----------------------------------------------------------------------------
// VZC (VideoCore Zero-Copy subpicture / compositor) buffer helpers

/// Attaches a copy of `es_fmt` to a VZC buffer header (`hw_mmal_vzc_buf_set_format`).
pub fn hw_mmal_vzc_buf_set_format(buf: &mut MmalBufferHeader, es_fmt: &MmalEsFormat) -> bool {
    buf.format = Some(es_fmt.clone());
    true
}

/// Returns a mutable reference to the VZC buffer's display region (`hw_mmal_vzc_buf_region`).
pub fn hw_mmal_vzc_buf_region(buf: &mut MmalBufferHeader) -> Option<&mut MmalDisplayRegion> {
    buf.display_region.as_mut()
}

/// Scales the VZC buffer's destination rectangle relative to `scale_rect` (`hw_mmal_vzc_buf_scale_dest_rect`).
pub fn hw_mmal_vzc_buf_scale_dest_rect(buf: &mut MmalBufferHeader, scale_rect: &MmalRect) {
    let Some(region) = buf.display_region.as_mut() else {
        return;
    };
    let pic_w = region.src_rect.width;
    let pic_h = region.src_rect.height;
    if pic_w <= 0 || pic_h <= 0 {
        region.dest_rect = *scale_rect;
        return;
    }

    let orig = region.dest_rect;
    region.dest_rect = MmalRect {
        x: scale_rect.x + ((orig.x as i64 * scale_rect.width as i64) / pic_w as i64) as i32,
        y: scale_rect.y + ((orig.y as i64 * scale_rect.height as i64) / pic_h as i64) as i32,
        width: ((orig.width as i64 * scale_rect.width as i64) / pic_w as i64) as i32,
        height: ((orig.height as i64 * scale_rect.height as i64) / pic_h as i64) as i32,
    };
}

/// Returns the VZC buffer sequence number (`hw_mmal_vzc_buf_seq`).
pub const fn hw_mmal_vzc_buf_seq(buf: &MmalBufferHeader) -> u32 {
    buf.seq
}

//----------------------------------------------------------------------------
// VZC pool controller (`struct vzc_pool_ctl_s` / `vzc_pool_ctl_t`)

/// Pool controller managing VZC subpicture buffers across frames (`vzc_pool_ctl_t`).
#[derive(Debug)]
pub struct VzcPoolCtl {
    ref_count: AtomicI32,
    seq: AtomicU32,
    pub max_n: u32,
    pub is_cma: bool,
    state: Mutex<VzcPoolState>,
}

#[derive(Debug, Default)]
struct VzcPoolState {
    buf_pool: MmalPool,
    ents_cur: Vec<MmalBufferHeader>,
    ents_prev: Vec<MmalBufferHeader>,
}

/// Allocates a new [`VzcPoolCtl`] (`hw_mmal_vzc_pool_new`).
pub fn hw_mmal_vzc_pool_new(is_cma: bool) -> Arc<VzcPoolCtl> {
    Arc::new(VzcPoolCtl {
        ref_count: AtomicI32::new(1),
        seq: AtomicU32::new(0),
        max_n: 8,
        is_cma,
        state: Mutex::new(VzcPoolState {
            buf_pool: MmalPool::new(16, 0),
            ents_cur: Vec::new(),
            ents_prev: Vec::new(),
        }),
    })
}

/// Increments the reference count of a [`VzcPoolCtl`] (`hw_mmal_vzc_pool_ref`).
pub fn hw_mmal_vzc_pool_ref(pc: &VzcPoolCtl) -> i32 {
    pc.ref_count.fetch_add(1, Ordering::AcqRel) + 1
}

/// Decrements the reference count of a [`VzcPoolCtl`] and flushes cached entries when zero
/// (`hw_mmal_vzc_pool_release`).
pub fn hw_mmal_vzc_pool_release(pc: &VzcPoolCtl) -> bool {
    let prev = pc
        .ref_count
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| c.checked_sub(1));
    if matches!(prev, Ok(1)) {
        hw_mmal_vzc_pool_flush(pc);
        true
    } else {
        false
    }
}

/// Flushes cached VZC subpicture entries (`hw_mmal_vzc_pool_flush`).
pub fn hw_mmal_vzc_pool_flush(pc: &VzcPoolCtl) {
    if let Ok(mut guard) = pc.state.lock() {
        let st = &mut *guard;
        for buf in st.ents_cur.drain(..).chain(st.ents_prev.drain(..)) {
            st.buf_pool.release(buf);
        }
    }
}

/// Creates a VZC MMAL buffer header from a VLC subpicture (`hw_mmal_vzc_buf_from_pic`).
#[allow(clippy::too_many_arguments)]
pub fn hw_mmal_vzc_buf_from_pic(
    pc: &VzcPoolCtl,
    pic: &Picture,
    dst_pic_rect: MmalRect,
    x_offset: i32,
    y_offset: i32,
    width: u32,
    height: u32,
    alpha: u32,
    is_first: bool,
) -> Option<MmalBufferHeader> {
    let mut st = pc.state.lock().ok()?;
    if is_first {
        let prev = std::mem::take(&mut st.ents_cur);
        for old in std::mem::replace(&mut st.ents_prev, prev) {
            st.buf_pool.release(old);
        }
    }

    let mut buf = st.buf_pool.get().unwrap_or_default();
    buf.reset();
    let seq = pc.seq.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    buf.seq = seq;

    let mut es_fmt = MmalEsFormat {
        es_type: MmalEsType::Video,
        encoding: vlc_to_mmal_video_fourcc(&pic.format),
        ..MmalEsFormat::default()
    };
    hw_mmal_vlc_fmt_to_mmal_fmt(&mut es_fmt, &pic.format);

    let dest_rect = MmalRect {
        x: x_offset,
        y: y_offset,
        width: width as i32,
        height: height as i32,
    };

    buf.format = Some(es_fmt);
    buf.display_region = Some(MmalDisplayRegion {
        set: MMAL_PARAMETER_DISPLAYREGION,
        dest_rect,
        src_rect: dst_pic_rect,
        alpha,
        ..MmalDisplayRegion::default()
    });

    if let Some(plane) = pic.planes.first() {
        buf.data = plane.pixels.clone();
        buf.alloc_size = buf.data.len() as u32;
        buf.length = buf.alloc_size;
    }

    st.ents_cur.push(buf.clone());
    Some(buf)
}

/// Returns `true` when running on a Raspberry Pi 4 model (`rpi_is_model_pi4`).
///
/// Checks `/proc/device-tree/model` on Linux targets if readable; returns `false` otherwise.
pub fn rpi_is_model_pi4() -> bool {
    std::fs::read_to_string("/proc/device-tree/model")
        .map(|s| s.contains("Raspberry Pi 4"))
        .unwrap_or(false)
}

//----------------------------------------------------------------------------
// MMAL decoder device opaque wrapper

/// VLC decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Vaapi,
    Vdpau,
    Dxva2,
    D3d11va,
    Nvdec,
    Mediacodec,
    Mmal,
    Videotoolbox,
}

/// MMAL-specific decoder device state (`mmal_decoder_device_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MmalDecoderDevice {
    /// `true` when using CMA allocation mode; legacy MMAL mode otherwise.
    pub is_cma: bool,
}

/// VLC decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub dev_type: VlcDecoderDeviceType,
    pub opaque: Option<MmalDecoderDevice>,
}

/// Extracts the [`MmalDecoderDevice`] opaque pointer if `dec_dev` is `VlcDecoderDeviceType::Mmal`
/// (`GetMMALDeviceOpaque`).
pub fn get_mmal_device_opaque(dec_dev: Option<&VlcDecoderDevice>) -> Option<&MmalDecoderDevice> {
    match dec_dev {
        Some(dev) if dev.dev_type == VlcDecoderDeviceType::Mmal => dev.opaque.as_ref(),
        _ => None,
    }
}

/// C-name alias for [`get_mmal_device_opaque`].
#[allow(non_snake_case)]
pub fn GetMMALDeviceOpaque(dec_dev: Option<&VlcDecoderDevice>) -> Option<&MmalDecoderDevice> {
    get_mmal_device_opaque(dec_dev)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_device_opaque_match_upstream() {
        assert_eq!(NUM_ACTUAL_OPAQUE_BUFFERS, 30);
        assert_eq!(NUM_DECODER_BUFFER_HEADERS, 30);
        assert_eq!(MMAL_COMPONENT_DEFAULT_RESIZER, "vc.ril.resize");
        assert_eq!(MMAL_COMPONENT_ISP_RESIZER, "vc.ril.isp");
        assert_eq!(MMAL_COMPONENT_HVS, "vc.ril.hvs");
        assert!(hw_mmal_chroma_is_mmal(VLC_CODEC_MMAL_OPAQUE));
        assert!(!hw_mmal_chroma_is_mmal(VLC_CODEC_I420));

        let mmal_dev = VlcDecoderDevice {
            dev_type: VlcDecoderDeviceType::Mmal,
            opaque: Some(MmalDecoderDevice { is_cma: true }),
        };
        assert_eq!(
            GetMMALDeviceOpaque(Some(&mmal_dev)),
            Some(&MmalDecoderDevice { is_cma: true })
        );

        let other_dev = VlcDecoderDevice {
            dev_type: VlcDecoderDeviceType::Vaapi,
            opaque: Some(MmalDecoderDevice { is_cma: true }),
        };
        assert_eq!(GetMMALDeviceOpaque(Some(&other_dev)), None);
        assert_eq!(GetMMALDeviceOpaque(None), None);
    }

    #[test]
    fn format_conversion_and_update_ignore_framerate() {
        let mut es_fmt = MmalEsFormat::default();
        let vf = VideoFrameFormat {
            i_chroma: VLC_CODEC_I420,
            i_width: 1920,
            i_height: 1080,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1920,
            i_visible_height: 1080,
            i_sar_num: 0,
            i_sar_den: 0,
            i_frame_rate: 30,
            i_frame_rate_base: 1,
            space: VideoColorSpace::Bt709,
            b_color_range_full: false,
        };

        assert_eq!(vlc_to_mmal_video_fourcc(&vf), MMAL_ENCODING_I420);
        assert_eq!(
            vlc_to_mmal_color_space(vf.space),
            MMAL_COLOR_SPACE_ITUR_BT709
        );

        hw_mmal_vlc_fmt_to_mmal_fmt(&mut es_fmt, &vf);
        assert_eq!(es_fmt.video.width, 1920);
        assert_eq!(es_fmt.video.height, 1088); // aligned to 16
        assert_eq!(es_fmt.video.par, MmalRational { num: 1, den: 1 });

        let mut pic = Picture {
            format: vf.clone(),
            ..Picture::default()
        };
        pic.format.i_frame_rate = 60;
        // Only frame_rate changed -> ignored
        assert!(!hw_mmal_vlc_pic_to_mmal_fmt_update(&mut es_fmt, &pic));

        // Color space change -> updated
        pic.format.space = VideoColorSpace::Bt601;
        assert!(hw_mmal_vlc_pic_to_mmal_fmt_update(&mut es_fmt, &pic));
        assert_eq!(es_fmt.video.color_space, MMAL_COLOR_SPACE_ITUR_BT601);
        assert_eq!(es_fmt.video.frame_rate.num, 60);
    }

    #[test]
    fn buffer_props_and_port_parameters() {
        let mut port = MmalPort::default();
        assert_eq!(
            port_parameter_set_uint32(&mut port, MMAL_PARAMETER_EXTRA_BUFFERS, 4),
            MmalStatus::Success
        );
        assert_eq!(
            port_parameter_set_bool(&mut port, MMAL_PARAMETER_ZERO_COPY, true),
            MmalStatus::Success
        );
        assert_eq!(port.params_u32.get(&MMAL_PARAMETER_EXTRA_BUFFERS), Some(&4));
        assert_eq!(port.params_bool.get(&MMAL_PARAMETER_ZERO_COPY), Some(&true));

        let mut pic = Picture::default();
        let buf = MmalBufferHeader {
            flags: MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED
                | MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST,
            pts: MMAL_TIME_UNKNOWN,
            dts: 42_000,
            ..MmalBufferHeader::default()
        };
        buf_to_pic_copy_props(&mut pic, &buf);
        assert!(!pic.b_progressive);
        assert!(pic.b_top_field_first);
        assert_eq!(pic.date, 42_000);

        let empty_ts_buf = MmalBufferHeader::default();
        buf_to_pic_copy_props(&mut pic, &empty_ts_buf);
        assert!(pic.b_progressive);
        assert!(!pic.b_top_field_first);
        assert_eq!(pic.date, VLC_TICK_INVALID);
    }

    #[test]
    fn copy_i420_and_vzc_pool_lifecycle() {
        let pic = Picture {
            format: VideoFrameFormat {
                i_chroma: VLC_CODEC_I420,
                i_width: 4,
                i_height: 4,
                i_visible_width: 4,
                i_visible_height: 4,
                ..VideoFrameFormat::default()
            },
            planes: vec![
                PicturePlane {
                    pixels: vec![0x11; 16],
                    i_lines: 4,
                    i_pitch: 4,
                    i_visible_lines: 4,
                    i_visible_pitch: 4,
                },
                PicturePlane {
                    pixels: vec![0x22; 4],
                    i_lines: 2,
                    i_pitch: 2,
                    i_visible_lines: 2,
                    i_visible_pitch: 2,
                },
                PicturePlane {
                    pixels: vec![0x33; 4],
                    i_lines: 2,
                    i_pitch: 2,
                    i_visible_lines: 2,
                    i_visible_pitch: 2,
                },
            ],
            ..Picture::default()
        };

        let mut fmt = MmalEsFormat {
            encoding: MMAL_ENCODING_I420,
            ..MmalEsFormat::default()
        };
        fmt.video.width = 4;
        fmt.video.height = 4;
        fmt.video.crop = MmalRect {
            x: 0,
            y: 0,
            width: 4,
            height: 4,
        };

        let mut out = vec![0u8; 24];
        let written = hw_mmal_copy_pic_to_buf(&mut out, &fmt, &pic, true).expect("copy ok");
        assert_eq!(written, 24);
        assert!(out[..16].iter().all(|&b| b == 0x11));
        assert!(out[16..20].iter().all(|&b| b == 0x22));
        assert!(out[20..24].iter().all(|&b| b == 0x33));

        let vzc = hw_mmal_vzc_pool_new(true);
        let dst_rect = MmalRect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let mut sub_buf =
            hw_mmal_vzc_buf_from_pic(&vzc, &pic, dst_rect, 10, 20, 50, 50, 255, true)
                .expect("vzc buf");
        assert_eq!(hw_mmal_vzc_buf_seq(&sub_buf), 1);

        hw_mmal_vzc_buf_scale_dest_rect(
            &mut sub_buf,
            &MmalRect {
                x: 0,
                y: 0,
                width: 200,
                height: 200,
            },
        );
        let region = hw_mmal_vzc_buf_region(&mut sub_buf).expect("region");
        assert_eq!(
            region.dest_rect,
            MmalRect {
                x: 20,
                y: 40,
                width: 100,
                height: 100
            }
        );

        assert!(hw_mmal_vzc_pool_release(&vzc));
    }
}
