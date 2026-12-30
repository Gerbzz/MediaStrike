//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/converter.c`.
//!
//! MMAL-based hardware video resizer, chroma converter, and subpicture blender
//! supporting Broadcom VideoCore HVS (`vc.ril.hvs`), ISP (`vc.ril.isp`), and
//! sliced resizer (`vc.ril.resize`) components.
//!
//! Upstream provenance:
//! - Source: `modules/hw/mmal/converter.c` (1005 LOC)
//! - Copyright © 2014 jusst technologies GmbH
//! - Authors: Dennis Hamester, Julian Scheel, John Cox
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module option name for selecting the MMAL hardware converter backend.
pub const MMAL_CONVERTER_TYPE_NAME: &str = "mmal-hw-converter";
/// Short human-readable option description.
pub const MMAL_CONVERTER_TYPE_TEXT: &str = "Hardware used for MMAL conversions";
/// Detailed option help text.
pub const MMAL_CONVERTER_TYPE_LONGTEXT: &str =
    "Hardware component used for MMAL conversions. Hardware Video Scaler (default) gives the best result and allows blending, Resizer is slower but uses less memory.";

/// Slice height in scanlines used by `FILTER_RESIZER_RESIZER`.
pub const MMAL_SLICE_HEIGHT: u32 = 16;

/// Maximum converter pipeline latency in frames.
pub const CONV_MAX_LATENCY: usize = 1;

/// Maximum number of concurrent subpicture planes supported by HVS blending / stashing.
pub const SUBS_MAX: usize = 3;

/// Number of slots in the frame timestamp/subpicture stash ring buffer.
pub const STASH_SIZE: usize = 16;

/// Default number of input buffer headers allocated for decoder/converter input ports.
pub const NUM_DECODER_BUFFER_HEADERS: u32 = 64;

/// Sentinel timestamp representing unknown MMAL PTS/DTS (`(int64_t)(1ULL << 63)`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// MMAL buffer header flag marking end-of-frame (`MMAL_BUFFER_HEADER_FLAG_FRAME_END`).
pub const MMAL_BUFFER_HEADER_FLAG_FRAME_END: u32 = 1 << 2;

/// MMAL control event command code indicating a stream error (`MMAL_EVENT_ERROR`).
pub const MMAL_EVENT_ERROR: u32 = u32::from_le_bytes(*b"ERRO");

/// MMAL component names matching `interface/mmal/util/mmal_default_components.h`.
pub const MMAL_COMPONENT_DEFAULT_RESIZER: &str = "vc.ril.resize";
pub const MMAL_COMPONENT_ISP_RESIZER: &str = "vc.ril.isp";
pub const MMAL_COMPONENT_HVS: &str = "vc.ril.hvs";

/// VLC codec FourCC constants referenced by `converter.c`.
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"XRGB");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"R56B");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGR32: VlcFourcc = VlcFourcc::from_bytes(*b"BGR4");
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");
pub const VLC_CODEC_MMAL_ZC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"MZ42");
pub const VLC_CODEC_MMAL_ZC_SAND30: VlcFourcc = VlcFourcc::from_bytes(*b"MS30");
pub const VLC_CODEC_MMAL_ZC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"MZ32");

/// Output chromas advertised by `ProbeChroma`.
pub const OUT_CHROMAS: [VlcFourcc; 9] = [
    VLC_CODEC_BGRX,
    VLC_CODEC_RGBX,
    VLC_CODEC_XBGR,
    VLC_CODEC_XRGB,
    VLC_CODEC_RGB565BE,
    VLC_CODEC_RGBA,
    VLC_CODEC_BGRA,
    VLC_CODEC_ARGB,
    VLC_CODEC_ABGR,
];

/// MMAL FourCC type (`MMAL_FOURCC_T`).
pub type MmalFourcc = u32;

/// MMAL video encodings (`interface/mmal/mmal_encodings.h`).
pub const MMAL_ENCODING_I420: MmalFourcc = u32::from_le_bytes(*b"I420");
pub const MMAL_ENCODING_I422: MmalFourcc = u32::from_le_bytes(*b"I422");
pub const MMAL_ENCODING_ARGB: MmalFourcc = u32::from_le_bytes(*b"ARGB");
pub const MMAL_ENCODING_RGBA: MmalFourcc = u32::from_le_bytes(*b"RGBA");
pub const MMAL_ENCODING_ABGR: MmalFourcc = u32::from_le_bytes(*b"ABGR");
pub const MMAL_ENCODING_BGRA: MmalFourcc = u32::from_le_bytes(*b"BGRA");
pub const MMAL_ENCODING_RGB16: MmalFourcc = u32::from_le_bytes(*b"RGB2");
pub const MMAL_ENCODING_RGB24: MmalFourcc = u32::from_le_bytes(*b"RGB3");
pub const MMAL_ENCODING_RGB32: MmalFourcc = u32::from_le_bytes(*b"RGB4");
pub const MMAL_ENCODING_BGR16: MmalFourcc = u32::from_le_bytes(*b"BGR2");
pub const MMAL_ENCODING_BGR24: MmalFourcc = u32::from_le_bytes(*b"BGR3");
pub const MMAL_ENCODING_BGR32: MmalFourcc = u32::from_le_bytes(*b"BGR4");

pub const MMAL_ENCODING_I420_SLICE: MmalFourcc = u32::from_le_bytes(*b"S420");
pub const MMAL_ENCODING_I422_SLICE: MmalFourcc = u32::from_le_bytes(*b"S422");
pub const MMAL_ENCODING_ARGB_SLICE: MmalFourcc = u32::from_le_bytes(*b"ARGS");
pub const MMAL_ENCODING_RGBA_SLICE: MmalFourcc = u32::from_le_bytes(*b"RGBS");
pub const MMAL_ENCODING_ABGR_SLICE: MmalFourcc = u32::from_le_bytes(*b"ABGS");
pub const MMAL_ENCODING_BGRA_SLICE: MmalFourcc = u32::from_le_bytes(*b"BGRS");
pub const MMAL_ENCODING_RGB16_SLICE: MmalFourcc = u32::from_le_bytes(*b"R16S");
pub const MMAL_ENCODING_RGB24_SLICE: MmalFourcc = u32::from_le_bytes(*b"R24S");
pub const MMAL_ENCODING_RGB32_SLICE: MmalFourcc = u32::from_le_bytes(*b"R32S");
pub const MMAL_ENCODING_BGR16_SLICE: MmalFourcc = u32::from_le_bytes(*b"B16S");
pub const MMAL_ENCODING_BGR24_SLICE: MmalFourcc = u32::from_le_bytes(*b"B24S");
pub const MMAL_ENCODING_BGR32_SLICE: MmalFourcc = u32::from_le_bytes(*b"B32S");

pub const MMAL_ENCODING_OPAQUE: MmalFourcc = u32::from_le_bytes(*b"OPQV");
pub const MMAL_ENCODING_YUVUV64_10: MmalFourcc = u32::from_le_bytes(*b"YUVL");
pub const MMAL_ENCODING_YUV10_COL: MmalFourcc = u32::from_le_bytes(*b"Y10C");

/// Hardware resizer backend selection (`filter_resizer_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum FilterResizer {
    #[default]
    Hvs = 0,
    Isp = 1,
    Resizer = 2,
}

impl FilterResizer {
    /// Converts a VLC integer configuration value into `FilterResizer`.
    pub fn from_int(val: i64) -> Option<Self> {
        match val {
            0 => Some(Self::Hvs),
            1 => Some(Self::Isp),
            2 => Some(Self::Resizer),
            _ => None,
        }
    }
}

/// Ordered converter modes (`pi_converter_modes`).
pub const CONVERTER_MODES: [FilterResizer; 3] = [
    FilterResizer::Hvs,
    FilterResizer::Isp,
    FilterResizer::Resizer,
];

/// Display names for converter modes (`ppsz_converter_text`).
pub const CONVERTER_TEXT: [&str; 3] = ["Hardware Video Scaler", "ISP", "Resizer"];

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
    Espipe,
    Ecorrupt,
    Enotready,
    Econfig,
    Eisconn,
    Enotconn,
    Eagain,
    Efault,
}

impl MmalStatus {
    /// Returns the MMAL status name matching `mmal_status_to_string()`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "MMAL_SUCCESS",
            Self::Enomem => "MMAL_ENOMEM",
            Self::Enospc => "MMAL_ENOSPC",
            Self::Einval => "MMAL_EINVAL",
            Self::Enosys => "MMAL_ENOSYS",
            Self::Enoent => "MMAL_ENOENT",
            Self::Eio => "MMAL_EIO",
            Self::Espipe => "MMAL_ESPIPE",
            Self::Ecorrupt => "MMAL_ECORRUPT",
            Self::Enotready => "MMAL_ENOTREADY",
            Self::Econfig => "MMAL_ECONFIG",
            Self::Eisconn => "MMAL_EISCONN",
            Self::Enotconn => "MMAL_ENOTCONN",
            Self::Eagain => "MMAL_EAGAIN",
            Self::Efault => "MMAL_EFAULT",
        }
    }

    /// Converts an `MmalStatus` error into `VlcError`.
    pub fn into_vlc_error(self, context: &str) -> VlcError {
        match self {
            Self::Enomem => VlcError::NoMem,
            Self::Einval => VlcError::InvalidArg(format!("{context}: {}", self.as_str())),
            Self::Enosys => VlcError::Unsupported(format!("{context}: {}", self.as_str())),
            Self::Enoent => VlcError::NotFound(format!("{context}: {}", self.as_str())),
            Self::Eio => VlcError::Io(format!("{context}: {}", self.as_str())),
            _ => VlcError::Generic(format!("{context}: {}", self.as_str())),
        }
    }
}

/// Returns a human-readable string for an MMAL status (`mmal_status_to_string`).
pub fn mmal_status_to_string(status: MmalStatus) -> &'static str {
    status.as_str()
}

/// Entry produced by `ProbeChroma` (`vlc_chroma_conv_vec`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Registers supported input-to-output chroma conversions (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    let add_outlist = |v: &mut Vec<ChromaConvEntry>, cost: f32, in_c: VlcFourcc| {
        for &out_c in &OUT_CHROMAS {
            v.push(ChromaConvEntry {
                cost,
                in_chroma: in_c,
                out_chroma: out_c,
            });
        }
    };

    add_outlist(vec, 1.0, VLC_CODEC_I420_10L);
    add_outlist(vec, 1.0, VLC_CODEC_I420);
    add_outlist(vec, 1.1, VLC_CODEC_MMAL_OPAQUE);
    vec.push(ChromaConvEntry {
        cost: 1.1,
        in_chroma: VLC_CODEC_I420_10L,
        out_chroma: VLC_CODEC_MMAL_OPAQUE,
    });
    vec.push(ChromaConvEntry {
        cost: 1.1,
        in_chroma: VLC_CODEC_I420,
        out_chroma: VLC_CODEC_MMAL_OPAQUE,
    });
}

/// Maps a standard MMAL encoding to its sliced encoding equivalent (`pic_to_slice_mmal_fourcc`).
///
/// Returns `0` when the encoding does not have a slice variant.
pub const fn pic_to_slice_mmal_fourcc(fcc: MmalFourcc) -> MmalFourcc {
    match fcc {
        MMAL_ENCODING_I420 => MMAL_ENCODING_I420_SLICE,
        MMAL_ENCODING_I422 => MMAL_ENCODING_I422_SLICE,
        MMAL_ENCODING_ARGB => MMAL_ENCODING_ARGB_SLICE,
        MMAL_ENCODING_RGBA => MMAL_ENCODING_RGBA_SLICE,
        MMAL_ENCODING_ABGR => MMAL_ENCODING_ABGR_SLICE,
        MMAL_ENCODING_BGRA => MMAL_ENCODING_BGRA_SLICE,
        MMAL_ENCODING_RGB16 => MMAL_ENCODING_RGB16_SLICE,
        MMAL_ENCODING_RGB24 => MMAL_ENCODING_RGB24_SLICE,
        MMAL_ENCODING_RGB32 => MMAL_ENCODING_RGB32_SLICE,
        MMAL_ENCODING_BGR16 => MMAL_ENCODING_BGR16_SLICE,
        MMAL_ENCODING_BGR24 => MMAL_ENCODING_BGR24_SLICE,
        MMAL_ENCODING_BGR32 => MMAL_ENCODING_BGR32_SLICE,
        _ => 0,
    }
}

/// Returns `true` if `chroma` is an MMAL opaque / zero-copy chroma (`hw_mmal_chroma_is_mmal`).
pub const fn hw_mmal_chroma_is_mmal(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_MMAL_OPAQUE.0
        || chroma.0 == VLC_CODEC_MMAL_ZC_I420.0
        || chroma.0 == VLC_CODEC_MMAL_ZC_SAND30.0
        || chroma.0 == VLC_CODEC_MMAL_ZC_RGB32.0
}

/// Returns bits per pixel for a VLC chroma (`vlc_fourcc_GetChromaBPP`).
pub const fn vlc_fourcc_get_chroma_bpp(chroma: VlcFourcc) -> u32 {
    match chroma.0 {
        x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_I420_10L.0 => 12,
        x if x == VLC_CODEC_I422.0 || x == VLC_CODEC_RGB565BE.0 => 16,
        x if x == VLC_CODEC_RGB24.0 || x == VLC_CODEC_BGR24.0 => 24,
        x if x == VLC_CODEC_BGRX.0
            || x == VLC_CODEC_RGBX.0
            || x == VLC_CODEC_XBGR.0
            || x == VLC_CODEC_XRGB.0
            || x == VLC_CODEC_RGBA.0
            || x == VLC_CODEC_BGRA.0
            || x == VLC_CODEC_ARGB.0
            || x == VLC_CODEC_ABGR.0
            || x == VLC_CODEC_RGB32.0
            || x == VLC_CODEC_BGR32.0 =>
        {
            32
        }
        _ => 0,
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

/// Maps a VLC `VideoFormat` to an MMAL video encoding (`vlc_to_mmal_video_fourcc`).
pub const fn vlc_to_mmal_video_fourcc(fmt: &VideoFormat) -> MmalFourcc {
    match fmt.chroma.0 {
        x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_MMAL_ZC_I420.0 => MMAL_ENCODING_I420,
        x if x == VLC_CODEC_I420_10L.0 => MMAL_ENCODING_YUVUV64_10,
        x if x == VLC_CODEC_MMAL_ZC_SAND30.0 => MMAL_ENCODING_YUV10_COL,
        x if x == VLC_CODEC_I422.0 => MMAL_ENCODING_I422,
        x if x == VLC_CODEC_MMAL_OPAQUE.0 => MMAL_ENCODING_OPAQUE,
        x if x == VLC_CODEC_ARGB.0 || x == VLC_CODEC_XRGB.0 => MMAL_ENCODING_ARGB,
        x if x == VLC_CODEC_RGBA.0 || x == VLC_CODEC_RGBX.0 || x == VLC_CODEC_RGB32.0 || x == VLC_CODEC_MMAL_ZC_RGB32.0 => {
            MMAL_ENCODING_RGBA
        }
        x if x == VLC_CODEC_ABGR.0 || x == VLC_CODEC_XBGR.0 => MMAL_ENCODING_ABGR,
        x if x == VLC_CODEC_BGRA.0 || x == VLC_CODEC_BGRX.0 || x == VLC_CODEC_BGR32.0 => {
            MMAL_ENCODING_BGRA
        }
        x if x == VLC_CODEC_RGB565BE.0 => MMAL_ENCODING_RGB16,
        x if x == VLC_CODEC_RGB24.0 => MMAL_ENCODING_RGB24,
        x if x == VLC_CODEC_BGR24.0 => MMAL_ENCODING_BGR24,
        _ => 0,
    }
}

/// Resolves input MMAL encoding for converter initialization (`filter_enc_in`).
pub const fn filter_enc_in(fmt: &VideoFormat) -> MmalFourcc {
    if hw_mmal_chroma_is_mmal(fmt.chroma) || fmt.chroma.0 == VLC_CODEC_I420.0 {
        return vlc_to_mmal_video_fourcc(fmt);
    }
    if fmt.chroma.0 == VLC_CODEC_I420_10L.0 {
        return MMAL_ENCODING_I420;
    }
    0
}

/// Video plane buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: u32,
    pub pitch: u32,
    pub visible_lines: u32,
    pub visible_pitch: u32,
}

impl Plane {
    pub fn new(lines: u32, pitch: u32) -> Self {
        let len = (lines as usize).saturating_mul(pitch as usize);
        Self {
            pixels: vec![0u8; len],
            lines,
            pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }
}

/// Optional MMAL picture context carrying attached subpicture buffers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PictureContext {
    pub sub_bufs: [Option<MmalBufferHeader>; SUBS_MAX],
    pub opaque_handle: Option<u64>,
}

/// Picture frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub context: Option<PictureContext>,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Allocates a new picture matching `format`.
    pub fn from_format(format: &VideoFormat) -> Self {
        let bpp = (vlc_fourcc_get_chroma_bpp(format.chroma) + 7) >> 3;
        let planes = if bpp > 0 && format.height > 0 && format.width > 0 {
            vec![Plane::new(format.height, format.width.saturating_mul(bpp))]
        } else {
            vec![Plane::new(format.height.max(1), format.width.max(1).saturating_mul(4))]
        };
        Self {
            format: format.clone(),
            planes,
            date: VLC_TICK_INVALID,
            context: None,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        }
    }
}

/// FIFO queue of pictures mirroring `vlc_picture_chain_t`.
#[derive(Debug, Clone, Default)]
pub struct PictureFifo {
    queue: VecDeque<Picture>,
}

impl PictureFifo {
    pub fn init(&mut self) {
        self.queue.clear();
    }

    pub fn put(&mut self, pic: Picture) {
        self.queue.push_back(pic);
    }

    pub fn get(&mut self) -> Option<Picture> {
        self.queue.pop_front()
    }

    pub fn peek_front_mut(&mut self) -> Option<&mut Picture> {
        self.queue.front_mut()
    }

    pub fn release_all(&mut self) {
        self.queue.clear();
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

/// MMAL rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// MMAL elementary stream type (`MMAL_ES_TYPE_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MmalEsType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subpicture,
    Control,
}

/// MMAL video format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub frame_rate: VlcRational,
    pub par: VlcRational,
    pub color_space: u32,
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmalEsFormat {
    pub es_type: MmalEsType,
    pub encoding: MmalFourcc,
    pub encoding_variant: MmalFourcc,
    pub video: MmalVideoFormat,
    pub bitrate: u32,
    pub flags: u32,
}

/// Plane layout metadata inside `MMAL_BUFFER_HEADER_VIDEO_SPECIFIC_T`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmalPlaneInfo {
    pub offset: [u32; 4],
    pub pitch: [u32; 4],
    pub flags: u32,
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub alloc_size: usize,
    pub length: usize,
    pub offset: usize,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub video_info: MmalPlaneInfo,
    pub attached_pic: Option<Box<Picture>>,
    pub release_cb_attached: bool,
}

impl MmalBufferHeader {
    /// Resets transient fields (`mmal_buffer_header_reset`).
    pub fn reset(&mut self) {
        self.cmd = 0;
        self.length = 0;
        self.offset = 0;
        self.flags = 0;
        self.pts = MMAL_TIME_UNKNOWN;
        self.dts = MMAL_TIME_UNKNOWN;
        self.video_info = MmalPlaneInfo::default();
    }

    /// Releases buffer ownership (`mmal_buffer_header_release` + `out_buffer_pre_release_cb`).
    pub fn release(&mut self) {
        if self.release_cb_attached {
            self.attached_pic.take();
            self.release_cb_attached = false;
        }
        self.reset();
    }
}

/// Copies VLC `VideoFormat` crop/PAR/dimensions into `MmalEsFormat` (`hw_mmal_vlc_fmt_to_mmal_fmt`).
pub fn hw_mmal_vlc_fmt_to_mmal_fmt(es_fmt: &mut MmalEsFormat, v_fmt: &VideoFormat) {
    es_fmt.video.width = v_fmt.width;
    es_fmt.video.height = v_fmt.height;
    es_fmt.video.crop = MmalRect {
        x: v_fmt.x_offset as i32,
        y: v_fmt.y_offset as i32,
        width: if v_fmt.visible_width > 0 {
            v_fmt.visible_width
        } else {
            v_fmt.width
        },
        height: if v_fmt.visible_height > 0 {
            v_fmt.visible_height
        } else {
            v_fmt.height
        },
    };
    es_fmt.video.par = VlcRational::new(v_fmt.sar_num, v_fmt.sar_den.max(1));
    es_fmt.video.frame_rate = VlcRational::new(v_fmt.frame_rate, v_fmt.frame_rate_base.max(1));
}

/// Updates `MmalEsFormat` if `pic.format` differs (`hw_mmal_vlc_pic_to_mmal_fmt_update`).
pub fn hw_mmal_vlc_pic_to_mmal_fmt_update(es_fmt: &mut MmalEsFormat, pic: &Picture) -> bool {
    let new_w = pic.format.width;
    let new_h = pic.format.height;
    let new_crop = MmalRect {
        x: pic.format.x_offset as i32,
        y: pic.format.y_offset as i32,
        width: if pic.format.visible_width > 0 {
            pic.format.visible_width
        } else {
            pic.format.width
        },
        height: if pic.format.visible_height > 0 {
            pic.format.visible_height
        } else {
            pic.format.height
        },
    };

    if es_fmt.video.width != new_w
        || es_fmt.video.height != new_h
        || es_fmt.video.crop != new_crop
    {
        hw_mmal_vlc_fmt_to_mmal_fmt(es_fmt, &pic.format);
        true
    } else {
        false
    }
}

/// Copies buffer properties (`pts`, frame metadata) into `pic` (`buf_to_pic_copy_props`).
pub fn buf_to_pic_copy_props(pic: &mut Picture, buf: &MmalBufferHeader) {
    pic.date = buf.pts;
}

/// Populates `es_fmt` from `pic` (`pic_to_format`).
pub fn pic_to_format(es_fmt: &mut MmalEsFormat, pic: &Picture) -> MmalStatus {
    let bpp = (vlc_fourcc_get_chroma_bpp(pic.format.chroma) + 7) >> 3;

    es_fmt.es_type = MmalEsType::Video;
    es_fmt.encoding = vlc_to_mmal_video_fourcc(&pic.format);
    es_fmt.encoding_variant = 0;

    hw_mmal_vlc_fmt_to_mmal_fmt(es_fmt, &pic.format);
    if bpp != 0 && !pic.planes.is_empty() {
        es_fmt.video.width = pic.planes[0].pitch / bpp;
        es_fmt.video.height = pic.planes[0].lines;
    }
    MmalStatus::Success
}

/// MMAL pool (`MMAL_POOL_T`).
#[derive(Debug, Clone, Default)]
pub struct MmalPool {
    pub queue: VecDeque<MmalBufferHeader>,
    pub buffer_num: u32,
    pub buffer_size: u32,
}

impl MmalPool {
    pub fn create(buffer_num: u32, buffer_size: u32) -> Self {
        let mut queue = VecDeque::with_capacity(buffer_num as usize);
        for _ in 0..buffer_num {
            queue.push_back(MmalBufferHeader {
                alloc_size: buffer_size as usize,
                data: if buffer_size > 0 {
                    vec![0u8; buffer_size as usize]
                } else {
                    Vec::new()
                },
                ..MmalBufferHeader::default()
            });
        }
        Self {
            queue,
            buffer_num,
            buffer_size,
        }
    }

    pub fn get(&mut self) -> Option<MmalBufferHeader> {
        self.queue.pop_front()
    }

    pub fn put(&mut self, mut buf: MmalBufferHeader) {
        buf.release();
        self.queue.push_back(buf);
    }
}

/// CMA buffer pool (`cma_buf_pool_t`).
#[derive(Debug, Clone)]
pub struct CmaBufPool {
    pub name: String,
    pub is_cma: bool,
    pub min_bufs: usize,
    pub max_bufs: usize,
}

impl CmaBufPool {
    pub fn new(min_bufs: usize, max_bufs: usize, is_cma: bool, name: &str) -> Self {
        Self {
            name: name.to_string(),
            is_cma,
            min_bufs,
            max_bufs,
        }
    }
}

/// Subpicture registration stash (`subpic_reg_stash_t`).
#[derive(Debug, Clone, Default)]
pub struct SubpicRegStash {
    pub is_open: bool,
    pub port_index: usize,
    pub last_seq: u64,
    pub active_buf: Option<MmalBufferHeader>,
}

impl SubpicRegStash {
    pub fn open(&mut self, port_index: usize) -> MmalStatus {
        self.is_open = true;
        self.port_index = port_index;
        self.last_seq = 0;
        self.active_buf = None;
        MmalStatus::Success
    }

    pub fn update(
        &mut self,
        sub_buf: Option<MmalBufferHeader>,
        _fmt: &VideoFormat,
        _crop: &MmalRect,
        frame_seq: u64,
    ) -> i32 {
        self.last_seq = frame_seq;
        match sub_buf {
            Some(buf) => {
                self.active_buf = Some(buf);
                1
            }
            None => {
                self.active_buf = None;
                0
            }
        }
    }

    pub fn flush(&mut self) {
        self.active_buf = None;
    }

    pub fn close(&mut self) {
        self.flush();
        self.is_open = false;
    }
}

/// MMAL decoder device descriptor (`mmal_decoder_device_t` / `vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmalDecoderDevice {
    pub is_cma: bool,
    pub device_name: String,
}

impl Default for MmalDecoderDevice {
    fn default() -> Self {
        Self {
            is_cma: true,
            device_name: "mmal-cma".to_string(),
        }
    }
}

/// Video context descriptor (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmalVideoContext {
    pub dec_dev: MmalDecoderDevice,
}

/// MMAL port callback kind.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PortCallbackKind {
    None,
    Control,
    Input,
    OutputFrame,
    OutputSlice,
}

/// MMAL component port (`MMAL_PORT_T`).
#[derive(Debug, Clone)]
pub struct MmalPort {
    pub name: String,
    pub is_enabled: bool,
    pub format: MmalEsFormat,
    pub buffer_num: u32,
    pub buffer_num_recommended: u32,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub zero_copy: bool,
    pub callback: PortCallbackKind,
    pub pending_buffers: VecDeque<MmalBufferHeader>,
}

impl MmalPort {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_enabled: false,
            format: MmalEsFormat::default(),
            buffer_num: 2,
            buffer_num_recommended: 4,
            buffer_size: 0,
            buffer_size_recommended: 64 * 1024,
            zero_copy: false,
            callback: PortCallbackKind::None,
            pending_buffers: VecDeque::new(),
        }
    }

    pub fn enable(&mut self, cb: PortCallbackKind) -> MmalStatus {
        self.is_enabled = true;
        self.callback = cb;
        MmalStatus::Success
    }

    pub fn disable(&mut self) {
        self.is_enabled = false;
        while let Some(mut buf) = self.pending_buffers.pop_front() {
            buf.release();
        }
    }

    pub fn format_commit(&mut self) -> MmalStatus {
        if self.format.encoding == 0 {
            return MmalStatus::Einval;
        }
        let bpp = match self.format.encoding {
            MMAL_ENCODING_I420 | MMAL_ENCODING_I420_SLICE => 2,
            MMAL_ENCODING_I422 | MMAL_ENCODING_I422_SLICE | MMAL_ENCODING_RGB16 | MMAL_ENCODING_RGB16_SLICE
            | MMAL_ENCODING_BGR16 | MMAL_ENCODING_BGR16_SLICE => 2,
            MMAL_ENCODING_RGB24 | MMAL_ENCODING_RGB24_SLICE | MMAL_ENCODING_BGR24 | MMAL_ENCODING_BGR24_SLICE => 3,
            _ => 4,
        };
        let w = self.format.video.width.max(1);
        let h = self.format.video.height.max(1);
        self.buffer_size_recommended = w.saturating_mul(h).saturating_mul(bpp);
        if self.name.ends_with(":out:0") && self.zero_copy && self.format.video.crop.height > 0 {
            self.format.video.height = self.format.video.crop.height;
        }
        MmalStatus::Success
    }
}

/// MMAL hardware component (`MMAL_COMPONENT_T`).
#[derive(Debug, Clone)]
pub struct MmalComponent {
    pub name: String,
    pub is_enabled: bool,
    pub control: MmalPort,
    pub inputs: Vec<MmalPort>,
    pub outputs: Vec<MmalPort>,
}

impl MmalComponent {
    pub fn create(name: &str) -> Result<Self, MmalStatus> {
        let input_count = if name == MMAL_COMPONENT_HVS {
            1 + SUBS_MAX
        } else {
            1
        };
        let mut inputs = Vec::with_capacity(input_count);
        for i in 0..input_count {
            inputs.push(MmalPort::new(format!("{name}:in:{i}")));
        }
        let outputs = vec![MmalPort::new(format!("{name}:out:0"))];
        Ok(Self {
            name: name.to_string(),
            is_enabled: false,
            control: MmalPort::new(format!("{name}:ctrl")),
            inputs,
            outputs,
        })
    }

    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    pub fn disable(&mut self) {
        self.is_enabled = false;
    }
}

/// Stashed per-frame PTS and non-HVS subpicture buffers (`conv_frame_stash_t`).
#[derive(Debug, Clone)]
pub struct ConvFrameStash {
    pub pts: VlcTick,
    pub sub_bufs: [Option<MmalBufferHeader>; SUBS_MAX],
}

impl Default for ConvFrameStash {
    fn default() -> Self {
        Self {
            pts: MMAL_TIME_UNKNOWN,
            sub_bufs: [None, None, None],
        }
    }
}

/// Slice tracking state inside `converter_sys_t`.
#[derive(Debug, Default)]
pub struct SliceState {
    pub pics: PictureFifo,
    pub line: u32,
}

/// Filter configuration supplied when opening `MmalConverter`.
#[derive(Debug, Clone)]
pub struct ConverterConfig {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub resizer_type: FilterResizer,
    pub dec_dev: Option<MmalDecoderDevice>,
    pub vctx_in: Option<MmalVideoContext>,
    pub simulate_hvs_unavailable: bool,
    pub simulate_enomem_until_resizer: bool,
}

impl ConverterConfig {
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            resizer_type: FilterResizer::Hvs,
            dec_dev: Some(MmalDecoderDevice::default()),
            vctx_in: None,
            simulate_hvs_unavailable: false,
            simulate_enomem_until_resizer: false,
        }
    }
}

/// Core converter state (`converter_sys_t`).
#[derive(Debug)]
pub struct ConverterSys {
    pub resizer_type: FilterResizer,
    pub component: MmalComponent,
    pub out_pool: Option<MmalPool>,
    pub in_pool: Option<MmalPool>,
    pub cma_in_pool: Option<CmaBufPool>,
    pub cma_out_pool: Option<CmaBufPool>,
    pub subs: [SubpicRegStash; SUBS_MAX],
    pub ret_pics: Mutex<PictureFifo>,
    pub pic_n: u32,
    pub sem_count: Mutex<usize>,
    pub err_stream: MmalStatus,
    pub needs_copy_in: bool,
    pub is_sliced: bool,
    pub out_fmt_set: bool,
    pub in_port_cb: PortCallbackKind,
    pub out_port_cb: PortCallbackKind,
    pub frame_seq: u64,
    pub stash: [ConvFrameStash; STASH_SIZE],
    pub slice: SliceState,
    pub dec_dev: MmalDecoderDevice,
    pub vctx_out: Option<MmalVideoContext>,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub log_messages: Vec<String>,
}

/// MMAL hardware video converter (`filter_t` + `converter_sys_t`).
#[derive(Debug)]
pub struct MmalConverter {
    pub sys: Arc<Mutex<ConverterSys>>,
}

impl MmalConverter {
    /// Opens and initializes an MMAL converter (`OpenConverter`).
    pub fn open(config: ConverterConfig) -> VlcResult<Self> {
        if config.fmt_out.chroma == VLC_CODEC_I420 {
            return Err(VlcError::Unsupported(
                "MMAL converter does not output raw VLC_CODEC_I420".into(),
            ));
        }

        let enc_out = vlc_to_mmal_video_fourcc(&config.fmt_out);
        let enc_in = filter_enc_in(&config.fmt_in);

        if enc_in == 0 || enc_out == 0 {
            return Err(VlcError::Unsupported(format!(
                "unsupported MMAL converter chromas: in={} out={}",
                config.fmt_in.chroma, config.fmt_out.chroma
            )));
        }

        let mut resizer_type = config.resizer_type;

        loop {
            if enc_in == MMAL_ENCODING_YUVUV64_10 {
                if resizer_type == FilterResizer::Resizer {
                    return Err(VlcError::Unsupported(
                        "Resizer cannot process MMAL_ENCODING_YUVUV64_10".into(),
                    ));
                }
                resizer_type = FilterResizer::Isp;
            }

            if enc_out == MMAL_ENCODING_I420 && resizer_type == FilterResizer::Hvs {
                resizer_type = FilterResizer::Isp;
            }

            if enc_in == MMAL_ENCODING_YUV10_COL && resizer_type != FilterResizer::Hvs {
                return Err(VlcError::Unsupported(
                    "Only HVS supports MMAL_ENCODING_YUV10_COL".into(),
                ));
            }

            if resizer_type == FilterResizer::Resizer && pic_to_slice_mmal_fourcc(enc_out) == 0 {
                return Err(VlcError::Unsupported(
                    "Output encoding has no sliced MMAL fourcc for Resizer".into(),
                ));
            }

            let needs_copy_in = !hw_mmal_chroma_is_mmal(config.fmt_in.chroma);

            let dec_dev = if hw_mmal_chroma_is_mmal(config.fmt_in.chroma) {
                config
                    .vctx_in
                    .as_ref()
                    .map(|v| v.dec_dev.clone())
                    .or_else(|| config.dec_dev.clone())
            } else {
                config.dec_dev.clone()
            }
            .ok_or_else(|| VlcError::NoObj)?;

            let vctx_out = if hw_mmal_chroma_is_mmal(config.fmt_out.chroma) {
                if hw_mmal_chroma_is_mmal(config.fmt_in.chroma) {
                    config.vctx_in.clone()
                } else {
                    Some(MmalVideoContext {
                        dec_dev: dec_dev.clone(),
                    })
                }
            } else {
                None
            };

            let (is_sliced, out_port_cb, component_name) = match resizer_type {
                FilterResizer::Resizer => (
                    true,
                    PortCallbackKind::OutputSlice,
                    MMAL_COMPONENT_DEFAULT_RESIZER,
                ),
                FilterResizer::Isp => (
                    false,
                    PortCallbackKind::OutputFrame,
                    MMAL_COMPONENT_ISP_RESIZER,
                ),
                FilterResizer::Hvs => (false, PortCallbackKind::OutputFrame, MMAL_COMPONENT_HVS),
            };

            if resizer_type == FilterResizer::Hvs && config.simulate_hvs_unavailable {
                resizer_type = FilterResizer::Isp;
                continue;
            }

            if resizer_type != FilterResizer::Resizer && config.simulate_enomem_until_resizer {
                resizer_type = FilterResizer::Resizer;
                continue;
            }

            let mut component = match MmalComponent::create(component_name) {
                Ok(c) => c,
                Err(status) => {
                    if resizer_type == FilterResizer::Hvs {
                        resizer_type = FilterResizer::Isp;
                        continue;
                    }
                    return Err(status.into_vlc_error("create component"));
                }
            };

            let status = component.control.enable(PortCallbackKind::Control);
            if status != MmalStatus::Success {
                return Err(status.into_vlc_error("enable control port"));
            }

            let cma_in_pool = if needs_copy_in {
                Some(CmaBufPool::new(2, 2, dec_dev.is_cma, "conv-copy-in"))
            } else {
                None
            };

            {
                let input = &mut component.inputs[0];
                input.format.es_type = MmalEsType::Video;
                input.format.encoding = enc_in;
                input.format.encoding_variant = MMAL_ENCODING_I420;
                hw_mmal_vlc_fmt_to_mmal_fmt(&mut input.format, &config.fmt_in);
                input.zero_copy = true;
                let st = input.format_commit();
                if st != MmalStatus::Success {
                    return Err(st.into_vlc_error("commit input format"));
                }
                input.buffer_size = input.buffer_size_recommended;
                input.buffer_num = NUM_DECODER_BUFFER_HEADERS;
                let en = input.enable(PortCallbackKind::Input);
                if en != MmalStatus::Success {
                    return Err(en.into_vlc_error("enable input port"));
                }
            }

            component.outputs[0].zero_copy = is_sliced;

            let comp_en = component.enable();
            if comp_en != MmalStatus::Success {
                if resizer_type != FilterResizer::Resizer && comp_en == MmalStatus::Enomem {
                    resizer_type = FilterResizer::Resizer;
                    continue;
                }
                return Err(comp_en.into_vlc_error("enable component"));
            }

            let in_pool = Some(MmalPool::create(component.inputs[0].buffer_num, 0));

            let mut subs = [
                SubpicRegStash::default(),
                SubpicRegStash::default(),
                SubpicRegStash::default(),
            ];
            if resizer_type == FilterResizer::Hvs {
                for (i, sub) in subs.iter_mut().enumerate() {
                    let st = sub.open(i + 1);
                    if st != MmalStatus::Success {
                        return Err(st.into_vlc_error("open subpic"));
                    }
                }
            }

            let sys = ConverterSys {
                resizer_type,
                component,
                out_pool: None,
                in_pool,
                cma_in_pool,
                cma_out_pool: None,
                subs,
                ret_pics: Mutex::new(PictureFifo::default()),
                pic_n: 0,
                sem_count: Mutex::new(0),
                err_stream: MmalStatus::Success,
                needs_copy_in,
                is_sliced,
                out_fmt_set: false,
                in_port_cb: PortCallbackKind::Input,
                out_port_cb,
                frame_seq: 0,
                stash: std::array::from_fn(|_| ConvFrameStash::default()),
                slice: SliceState::default(),
                dec_dev,
                vctx_out,
                fmt_in: config.fmt_in,
                fmt_out: config.fmt_out,
                log_messages: Vec::new(),
            };

            return Ok(Self {
                sys: Arc::new(Mutex::new(sys)),
            });
        }
    }

    /// Returns the selected hardware resizer backend.
    pub fn resizer_type(&self) -> FilterResizer {
        self.sys.lock().map(|s| s.resizer_type).unwrap_or_default()
    }

    /// Returns whether the converter operates in sliced output mode.
    pub fn is_sliced(&self) -> bool {
        self.sys.lock().map(|s| s.is_sliced).unwrap_or(false)
    }

    /// Handles MMAL control port events (`conv_control_port_cb`).
    pub fn control_port_cb(&self, mut buf: MmalBufferHeader) {
        if let Ok(mut sys) = self.sys.lock() {
            if buf.cmd == MMAL_EVENT_ERROR && buf.data.len() >= 4 {
                let code = u32::from_le_bytes([buf.data[0], buf.data[1], buf.data[2], buf.data[3]]);
                let status = match code {
                    1 => MmalStatus::Enomem,
                    2 => MmalStatus::Enospc,
                    3 => MmalStatus::Einval,
                    4 => MmalStatus::Enosys,
                    5 => MmalStatus::Enoent,
                    6 => MmalStatus::Eio,
                    _ => MmalStatus::Eio,
                };
                sys.err_stream = status;
                sys.log_messages
                    .push(format!("MMAL error {}", mmal_status_to_string(status)));
            }
        }
        buf.release();
    }

    /// Handles MMAL input port buffer completion (`conv_input_port_cb`).
    pub fn input_port_cb(&self, mut buf: MmalBufferHeader) {
        buf.release();
        if let Ok(mut sys) = self.sys.lock() {
            if let Some(pool) = sys.in_pool.as_mut() {
                pool.put(buf);
            }
        }
    }

    /// Enqueues a completed output picture and posts the semaphore (`conv_out_q_pic`).
    fn out_q_pic(sys: &mut ConverterSys, pic: Picture) {
        if let Ok(mut fifo) = sys.ret_pics.lock() {
            fifo.put(pic);
        }
        if let Ok(mut sem) = sys.sem_count.lock() {
            *sem += 1;
        }
    }

    /// Handles non-sliced MMAL output port buffer delivery (`conv_output_port_cb`).
    pub fn output_port_cb(&self, mut buf: MmalBufferHeader) {
        if let Ok(mut sys) = self.sys.lock() {
            if buf.cmd == 0 {
                if let Some(mut pic) = buf.attached_pic.take() {
                    if !buf.data.is_empty() && buf.length != 0 {
                        if let Some(plane) = pic.planes.first_mut() {
                            let len = buf.length.min(buf.data.len()).min(plane.pixels.len());
                            if len > 0 {
                                plane.pixels[..len].copy_from_slice(&buf.data[..len]);
                            }
                        }
                        buf_to_pic_copy_props(&mut pic, &buf);
                        buf.release_cb_attached = false;
                        Self::out_q_pic(&mut sys, *pic);
                    } else {
                        buf.attached_pic = Some(pic);
                    }
                } else {
                    sys.log_messages
                        .push("Buffer has no attached picture".to_string());
                }
            }
            buf.release();
            if let Some(pool) = sys.out_pool.as_mut() {
                pool.put(buf);
            }
        } else {
            buf.release();
        }
    }

    /// Handles sliced MMAL output port buffer delivery (`slice_output_port_cb`).
    pub fn slice_output_port_cb(&self, mut buf: MmalBufferHeader) {
        let mut sys = match self.sys.lock() {
            Ok(s) => s,
            Err(_) => return,
        };

        if buf.cmd != 0 {
            buf.release();
            return;
        }

        if !buf.data.is_empty() && buf.length != 0 {
            let scale_lines = sys.component.outputs[0].format.video.height;
            let current_line = sys.slice.line;

            let copy_result = {
                let pic = sys.slice.pics.peek_front_mut();
                match pic {
                    None => {
                        sys.log_messages.push("No output picture".to_string());
                        Err(MmalStatus::Eio)
                    }
                    Some(pic) => {
                        let scale_n = scale_lines
                            .saturating_sub(current_line)
                            .min(MMAL_SLICE_HEIGHT);
                        let pic_lines = pic.planes.first().map(|p| p.lines).unwrap_or(0);
                        let copy_n = if current_line + scale_n <= pic_lines {
                            scale_n
                        } else if current_line >= pic_lines {
                            0
                        } else {
                            pic_lines - current_line
                        };

                        if let Some(plane) = pic.planes.first_mut() {
                            let src_stride = buf.video_info.pitch[0] as usize;
                            let dst_stride = plane.pitch as usize;
                            let src_offset = buf.video_info.offset[0] as usize;
                            let dst_offset = (current_line as usize).saturating_mul(dst_stride);

                            if src_stride == dst_stride {
                                if copy_n != 0 {
                                    let byte_len = src_stride.saturating_mul(copy_n as usize);
                                    let src_end = src_offset.saturating_add(byte_len).min(buf.data.len());
                                    let avail = src_end.saturating_sub(src_offset);
                                    let dst_end = dst_offset.saturating_add(avail).min(plane.pixels.len());
                                    let copy_len = dst_end.saturating_sub(dst_offset).min(avail);
                                    if copy_len > 0 {
                                        plane.pixels[dst_offset..dst_offset + copy_len]
                                            .copy_from_slice(&buf.data[src_offset..src_offset + copy_len]);
                                    }
                                }
                            } else {
                                let row_bytes = dst_stride.min(src_stride);
                                for i in 0..(copy_n as usize) {
                                    let s_start = src_offset.saturating_add(i * src_stride);
                                    let d_start = dst_offset.saturating_add(i * dst_stride);
                                    let s_end = s_start.saturating_add(row_bytes).min(buf.data.len());
                                    let d_end = d_start.saturating_add(row_bytes).min(plane.pixels.len());
                                    let len = s_end.saturating_sub(s_start).min(d_end.saturating_sub(d_start));
                                    if len > 0 {
                                        plane.pixels[d_start..d_start + len]
                                            .copy_from_slice(&buf.data[s_start..s_start + len]);
                                    }
                                }
                            }
                        }

                        Ok(scale_n)
                    }
                }
            };

            match copy_result {
                Err(err) => {
                    sys.err_stream = err;
                    if let Ok(mut sem) = sys.sem_count.lock() {
                        *sem += 1;
                    }
                    return;
                }
                Ok(scale_n) => {
                    sys.slice.line += scale_n;
                }
            }

            let is_frame_end = (buf.flags & MMAL_BUFFER_HEADER_FLAG_FRAME_END) != 0;
            if is_frame_end || sys.slice.line >= scale_lines {
                if !is_frame_end || sys.slice.line != scale_lines {
                    let line = sys.slice.line;
                    sys.log_messages.push(format!(
                        "Line count ({}/{}) & EOF disagree (flags={:#x})",
                        line, scale_lines, buf.flags
                    ));
                    sys.err_stream = MmalStatus::Eio;
                    if let Ok(mut sem) = sys.sem_count.lock() {
                        *sem += 1;
                    }
                    return;
                }

                sys.slice.line = 0;
                if let Some(mut pic) = sys.slice.pics.get() {
                    buf_to_pic_copy_props(&mut pic, &buf);
                    Self::out_q_pic(&mut sys, pic);
                }
            }
        }

        buf.attached_pic = None;
        buf.release_cb_attached = false;
        buf.reset();
        if let Some(pool) = sys.out_pool.as_mut() {
            pool.put(buf);
        }
    }

    /// Flushes converter ports, pending FIFOs, stash slots, and error state (`conv_flush`).
    pub fn flush(&self) {
        if let Ok(mut sys) = self.sys.lock() {
            Self::flush_locked(&mut sys);
        }
    }

    fn flush_locked(sys: &mut ConverterSys) {
        if sys.resizer_type == FilterResizer::Hvs {
            for sub in &mut sys.subs {
                sub.flush();
            }
        }

        if sys.component.inputs[0].is_enabled {
            sys.component.inputs[0].disable();
        }
        if sys.component.outputs[0].is_enabled {
            sys.component.outputs[0].disable();
        }

        for stash in &mut sys.stash {
            stash.pts = MMAL_TIME_UNKNOWN;
            for sub_buf in &mut stash.sub_bufs {
                if let Some(mut b) = sub_buf.take() {
                    b.release();
                }
            }
        }

        sys.slice.pics.release_all();
        sys.slice.line = 0;
        if let Ok(mut ret) = sys.ret_pics.lock() {
            ret.release_all();
        }

        if let Ok(mut sem) = sys.sem_count.lock() {
            *sem = 0;
        }
        sys.pic_n = 0;
        sys.err_stream = MmalStatus::Success;
    }

    /// Restores stashed PTS and releases stashed subpicture buffers (`conv_stash_fixup`).
    fn stash_fixup(sys: &mut ConverterSys, pic: &mut Picture) {
        let idx = (pic.date as usize) & 0xf;
        let stash = &mut sys.stash[idx];
        pic.date = stash.pts;
        for sub_buf in &mut stash.sub_bufs {
            if let Some(mut b) = sub_buf.take() {
                b.release();
            }
        }
    }

    fn enable_in(sys: &mut ConverterSys) -> MmalStatus {
        let cb = sys.in_port_cb;
        let input = &mut sys.component.inputs[0];
        if !input.is_enabled {
            let err = input.enable(cb);
            if err != MmalStatus::Success {
                sys.log_messages.push(format!(
                    "Failed to enable input port {} (status={})",
                    input.name,
                    mmal_status_to_string(err)
                ));
            }
            err
        } else {
            MmalStatus::Success
        }
    }

    fn enable_out(sys: &mut ConverterSys) -> MmalStatus {
        sys.cma_out_pool = None;
        let cb = sys.out_port_cb;
        let output = &mut sys.component.outputs[0];
        if !output.is_enabled {
            let err = output.enable(cb);
            if err != MmalStatus::Success {
                sys.log_messages.push(format!(
                    "Failed to enable output port {} (status={})",
                    output.name,
                    mmal_status_to_string(err)
                ));
            }
            err
        } else {
            MmalStatus::Success
        }
    }

    fn set_output(sys: &mut ConverterSys, pic: Option<&Picture>) -> MmalStatus {
        let enc_out = vlc_to_mmal_video_fourcc(&sys.fmt_out);
        let fmt_out = sys.fmt_out.clone();
        let is_sliced = sys.is_sliced;

        {
            let output = &mut sys.component.outputs[0];
            output.format.es_type = MmalEsType::Video;
            output.format.encoding = enc_out;
            output.format.encoding_variant = 0;
            hw_mmal_vlc_fmt_to_mmal_fmt(&mut output.format, &fmt_out);

            if let Some(p) = pic {
                let status = pic_to_format(&mut output.format, p);
                if status != MmalStatus::Success {
                    return status;
                }
            }

            if is_sliced {
                output.format.video.height = MMAL_SLICE_HEIGHT;
            }

            let status = output.format_commit();
            if status != MmalStatus::Success {
                sys.log_messages.push(format!(
                    "Failed to commit format for output port {} (status={})",
                    output.name,
                    mmal_status_to_string(status)
                ));
                return status;
            }

            let min_bufs = if is_sliced { 16 } else { 2 };
            output.buffer_num = min_bufs.max(output.buffer_num_recommended);
            output.buffer_size = output.buffer_size_recommended;
        }

        Self::enable_out(sys)
    }

    /// Processes a single video picture through the MMAL converter pipeline (`conv_filter`).
    ///
    /// Executes the MMAL format check, subpicture update/stashing, lazy output pool
    /// allocation, buffer submission, and 1-frame latency pipelining (`pic_n++ == 1`).
    pub fn filter(&self, mut pic: Picture) -> VlcResult<Option<Picture>> {
        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("converter lock poisoned".into()))?;

        if sys.err_stream != MmalStatus::Success {
            sys.log_messages
                .push("MMAL error reported by callback".to_string());
            let err = sys.err_stream;
            Self::flush_locked(&mut sys);
            return Err(err.into_vlc_error("stream error"));
        }

        sys.frame_seq = sys.frame_seq.wrapping_add(1);
        let frame_seq = sys.frame_seq;
        let stash_idx = (frame_seq & 0xf) as usize;

        if hw_mmal_vlc_pic_to_mmal_fmt_update(&mut sys.component.inputs[0].format, &pic) {
            sys.log_messages.push("Reset input port format".to_string());
            let _ = sys.component.inputs[0].format_commit();
        }

        if let Some(ctx) = pic.context.as_ref() {
            if sys.resizer_type == FilterResizer::Hvs {
                let crop = sys.component.outputs[0].format.video.crop;
                for sub_no in 0..SUBS_MAX {
                    let sub_buf = ctx.sub_bufs[sub_no].clone();
                    let rv = sys.subs[sub_no].update(sub_buf, &pic.format, &crop, frame_seq);
                    if rv == 0 {
                        break;
                    } else if rv < 0 {
                        Self::flush_locked(&mut sys);
                        return Err(VlcError::Generic("subpic update failed".into()));
                    }
                }
            } else {
                for sub_no in 0..SUBS_MAX {
                    sys.stash[stash_idx].sub_bufs[sub_no] = ctx.sub_bufs[sub_no].clone();
                }
            }
        } else if !sys.needs_copy_in {
            sys.log_messages.push("No context".to_string());
        }

        if !sys.out_fmt_set {
            sys.out_fmt_set = true;
            if sys.is_sliced {
                let st = Self::set_output(&mut sys, None);
                if st != MmalStatus::Success {
                    Self::flush_locked(&mut sys);
                    return Err(st.into_vlc_error("set sliced output"));
                }
                let bnum = sys.component.outputs[0].buffer_num;
                let bsize = sys.component.outputs[0].buffer_size;
                sys.out_pool = Some(MmalPool::create(bnum, bsize));
            } else {
                let probe_pic = Picture::from_format(&sys.fmt_out);
                let st = Self::set_output(&mut sys, Some(&probe_pic));
                if st != MmalStatus::Success {
                    Self::flush_locked(&mut sys);
                    return Err(st.into_vlc_error("set output"));
                }
                let bnum = sys.component.outputs[0].buffer_num;
                sys.out_pool = Some(MmalPool::create(bnum, 0));
            }
        }

        let out_en = Self::enable_out(&mut sys);
        if out_en != MmalStatus::Success {
            Self::flush_locked(&mut sys);
            return Err(out_en.into_vlc_error("enable output"));
        }
        let in_en = Self::enable_in(&mut sys);
        if in_en != MmalStatus::Success {
            Self::flush_locked(&mut sys);
            return Err(in_en.into_vlc_error("enable input"));
        }

        let mut out_pic = Picture::from_format(&sys.fmt_out);
        out_pic.format.sar_den = sys.fmt_out.sar_den;
        out_pic.format.sar_num = sys.fmt_out.sar_num;

        if sys.is_sliced {
            sys.slice.pics.put(out_pic);
            while let Some(buf) = sys.out_pool.as_mut().and_then(|p| p.get()) {
                sys.component.outputs[0].pending_buffers.push_back(buf);
            }
        } else {
            let mut out_buf = match sys.out_pool.as_mut().and_then(|p| p.get()) {
                Some(b) => b,
                None => {
                    sys.log_messages
                        .push("Failed to get output buffer".to_string());
                    Self::flush_locked(&mut sys);
                    return Err(VlcError::NoMem);
                }
            };
            out_buf.reset();
            let alloc_sz = out_pic
                .planes
                .first()
                .map(|p| (p.pitch as usize).saturating_mul(p.lines as usize))
                .unwrap_or(0);
            out_buf.alloc_size = alloc_sz;
            out_buf.attached_pic = Some(Box::new(out_pic));
            out_buf.release_cb_attached = true;
            sys.component.outputs[0].pending_buffers.push_back(out_buf);
        }

        sys.stash[stash_idx].pts = pic.date;

        let mut in_buf = sys
            .in_pool
            .as_mut()
            .and_then(|p| p.get())
            .unwrap_or_default();
        in_buf.reset();
        in_buf.pts = frame_seq as i64;
        if let Some(plane) = pic.planes.first_mut() {
            in_buf.data = std::mem::take(&mut plane.pixels);
            in_buf.length = in_buf.data.len();
            in_buf.video_info.pitch[0] = plane.pitch;
        }
        sys.component.inputs[0].pending_buffers.push_back(in_buf);

        // Execute MMAL conversion step synchronously through the active component model
        drop(sys);
        self.process_pending_hardware_step();

        let mut sys = self
            .sys
            .lock()
            .map_err(|_| VlcError::Generic("converter lock poisoned".into()))?;

        let prev_pic_n = sys.pic_n;
        sys.pic_n += 1;
        if prev_pic_n == 1 {
            return Ok(None);
        }

        if let Ok(mut sem) = sys.sem_count.lock() {
            if *sem > 0 {
                *sem -= 1;
            }
        }

        if sys.err_stream != MmalStatus::Success {
            let err = sys.err_stream;
            Self::flush_locked(&mut sys);
            return Err(err.into_vlc_error("stream callback error"));
        }

        let mut ret_pic = sys.ret_pics.lock().ok().and_then(|mut fifo| fifo.get());
        if let Some(ref mut p) = ret_pic {
            Self::stash_fixup(&mut sys, p);
        }
        Ok(ret_pic)
    }

    /// Simulates one VideoCore MMAL hardware conversion pass, driving either
    /// `conv_output_port_cb` or `slice_output_port_cb`.
    fn process_pending_hardware_step(&self) {
        let (is_sliced, in_buf_opt, out_buf_opt, out_height, out_width) = {
            let mut sys = match self.sys.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let in_buf = sys.component.inputs[0].pending_buffers.pop_front();
            let out_buf = if sys.is_sliced {
                None
            } else {
                sys.component.outputs[0].pending_buffers.pop_front()
            };
            let h = sys.fmt_out.height;
            let w = sys.fmt_out.width;
            (sys.is_sliced, in_buf, out_buf, h, w)
        };

        let Some(in_buf) = in_buf_opt else {
            return;
        };
        let pts = in_buf.pts;
        let src_data = in_buf.data.clone();
        self.input_port_cb(in_buf);

        if is_sliced {
            let target_height = out_height.max(1);
            let bpp = {
                let sys = self.sys.lock().ok();
                sys.map(|s| (vlc_fourcc_get_chroma_bpp(s.fmt_out.chroma) + 7) >> 3)
                    .unwrap_or(4)
                    .max(1)
            };
            let stride = out_width.max(1).saturating_mul(bpp);
            let mut y = 0u32;
            while y < target_height {
                let slice_lines = (target_height - y).min(MMAL_SLICE_HEIGHT);
                let mut slice_buf = {
                    let mut sys = match self.sys.lock() {
                        Ok(s) => s,
                        Err(_) => return,
                    };
                    sys.component.outputs[0]
                        .pending_buffers
                        .pop_front()
                        .unwrap_or_default()
                };
                slice_buf.reset();
                slice_buf.pts = pts;
                let byte_len = (slice_lines as usize).saturating_mul(stride as usize);
                slice_buf.data = vec![0u8; byte_len];
                let src_start = (y as usize).saturating_mul(stride as usize);
                if src_start < src_data.len() {
                    let avail = (src_data.len() - src_start).min(byte_len);
                    slice_buf.data[..avail].copy_from_slice(&src_data[src_start..src_start + avail]);
                }
                slice_buf.length = byte_len;
                slice_buf.video_info.pitch[0] = stride;
                slice_buf.video_info.offset[0] = 0;

                y += slice_lines;
                if y >= target_height {
                    slice_buf.flags |= MMAL_BUFFER_HEADER_FLAG_FRAME_END;
                }
                self.slice_output_port_cb(slice_buf);
            }
        } else if let Some(mut out_buf) = out_buf_opt {
            out_buf.pts = pts;
            out_buf.data = src_data;
            out_buf.length = out_buf.data.len().max(1);
            self.output_port_cb(out_buf);
        }
    }

    /// Closes the converter and releases all MMAL resources (`CloseConverter`).
    pub fn close(self) {
        if let Ok(mut sys) = self.sys.lock() {
            Self::flush_locked(&mut sys);
            sys.cma_in_pool = None;
            sys.cma_out_pool = None;
            if sys.component.control.is_enabled {
                sys.component.control.disable();
            }
            if sys.component.is_enabled {
                sys.component.disable();
            }
            if sys.resizer_type == FilterResizer::Hvs {
                for sub in &mut sys.subs {
                    sub.close();
                }
            }
            sys.out_pool = None;
            sys.in_pool = None;
            sys.vctx_out = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slice_fourcc_and_probe_chroma() {
        assert_eq!(
            pic_to_slice_mmal_fourcc(MMAL_ENCODING_I420),
            MMAL_ENCODING_I420_SLICE
        );
        assert_eq!(
            pic_to_slice_mmal_fourcc(MMAL_ENCODING_BGRA),
            MMAL_ENCODING_BGRA_SLICE
        );
        assert_eq!(
            pic_to_slice_mmal_fourcc(MMAL_ENCODING_BGR32),
            MMAL_ENCODING_BGR32_SLICE
        );
        assert_eq!(pic_to_slice_mmal_fourcc(MMAL_ENCODING_OPAQUE), 0);

        let mut vec = Vec::new();
        probe_chroma(&mut vec);
        // 3 outlists * 9 OUT_CHROMAS + 2 opaque targets = 29 entries
        assert_eq!(vec.len(), 29);
        assert_eq!(vec[0].cost, 1.0);
        assert_eq!(vec[0].in_chroma, VLC_CODEC_I420_10L);
        assert_eq!(vec[28].in_chroma, VLC_CODEC_I420);
        assert_eq!(vec[28].out_chroma, VLC_CODEC_MMAL_OPAQUE);
    }

    #[test]
    fn test_open_resizer_negotiation_and_downgrade() {
        // Reject raw I420 output
        let err_i420 = MmalConverter::open(ConverterConfig::new(
            VideoFormat::new(VLC_CODEC_I420, 64, 64),
            VideoFormat::new(VLC_CODEC_I420, 64, 64),
        ));
        assert!(err_i420.is_err());

        // YUVUV64_10 (I420_10L -> wait: ZC or I420_10L; ZC_SAND30 requires HVS)
        let sand_cfg = ConverterConfig {
            resizer_type: FilterResizer::Isp,
            ..ConverterConfig::new(
                VideoFormat::new(VLC_CODEC_MMAL_ZC_SAND30, 128, 64),
                VideoFormat::new(VLC_CODEC_RGBA, 128, 64),
            )
        };
        assert!(MmalConverter::open(sand_cfg).is_err());

        // Unavailable HVS automatically falls back to ISP
        let mut cfg = ConverterConfig::new(
            VideoFormat::new(VLC_CODEC_I420, 128, 64),
            VideoFormat::new(VLC_CODEC_BGRA, 128, 64),
        );
        cfg.simulate_hvs_unavailable = true;
        let conv = MmalConverter::open(cfg).expect("ISP fallback should succeed");
        assert_eq!(conv.resizer_type(), FilterResizer::Isp);
        assert!(!conv.is_sliced());
        conv.close();
    }

    #[test]
    fn test_filter_pipeline_latency_and_pts_stash() {
        let cfg = ConverterConfig::new(
            VideoFormat::new(VLC_CODEC_I420, 32, 32),
            VideoFormat::new(VLC_CODEC_RGBA, 32, 32),
        );
        let conv = MmalConverter::open(cfg).expect("open HVS converter");

        let mut p0 = Picture::from_format(&VideoFormat::new(VLC_CODEC_I420, 32, 32));
        p0.date = vlc_tick_from_ms(100);
        let out0 = conv.filter(p0).expect("frame 0 ok");
        assert_eq!(out0.expect("frame 0 immediate").date, vlc_tick_from_ms(100));

        // Second frame returns None to establish 1-frame pipeline latency
        let mut p1 = Picture::from_format(&VideoFormat::new(VLC_CODEC_I420, 32, 32));
        p1.date = vlc_tick_from_ms(200);
        let out1 = conv.filter(p1).expect("frame 1 ok");
        assert!(out1.is_none());

        // Third frame yields stashed frame 1 PTS
        let mut p2 = Picture::from_format(&VideoFormat::new(VLC_CODEC_I420, 32, 32));
        p2.date = vlc_tick_from_ms(300);
        let out2 = conv.filter(p2).expect("frame 2 ok");
        assert_eq!(out2.expect("frame 1 delayed").date, vlc_tick_from_ms(200));

        conv.flush();
        conv.close();
    }

    #[test]
    fn test_sliced_resizer_mode_end_to_end() {
        let mut cfg = ConverterConfig::new(
            VideoFormat::new(VLC_CODEC_I420, 16, 40),
            VideoFormat::new(VLC_CODEC_RGBA, 16, 40),
        );
        cfg.resizer_type = FilterResizer::Resizer;
        let conv = MmalConverter::open(cfg).expect("open sliced resizer");
        assert!(conv.is_sliced());

        let mut pic = Picture::from_format(&VideoFormat::new(VLC_CODEC_I420, 16, 40));
        pic.date = vlc_tick_from_sec(2);
        pic.planes[0].pixels.fill(0x5A);

        let out = conv
            .filter(pic)
            .expect("sliced filter ok")
            .expect("first sliced frame returns");
        assert_eq!(out.date, vlc_tick_from_sec(2));
        assert_eq!(out.planes[0].lines, 40);
        assert_eq!(out.planes[0].pixels[0], 0x5A);
        conv.close();
    }

    #[test]
    fn test_slice_eof_line_count_disagreement_sets_eio() {
        let mut cfg = ConverterConfig::new(
            VideoFormat::new(VLC_CODEC_I420, 16, 40),
            VideoFormat::new(VLC_CODEC_RGBA, 16, 40),
        );
        cfg.resizer_type = FilterResizer::Resizer;
        let conv = MmalConverter::open(cfg).expect("open sliced resizer");

        {
            let mut sys = conv.sys.lock().expect("lock sys");
            sys.component.outputs[0].format.video.height = 40;
            sys.slice
                .pics
                .put(Picture::from_format(&VideoFormat::new(VLC_CODEC_RGBA, 16, 40)));
        }

        let mut early_eof_buf = MmalBufferHeader::default();
        early_eof_buf.data = vec![0xAA; 16 * 64];
        early_eof_buf.length = early_eof_buf.data.len();
        early_eof_buf.video_info.pitch[0] = 64;
        early_eof_buf.flags = MMAL_BUFFER_HEADER_FLAG_FRAME_END;

        conv.slice_output_port_cb(early_eof_buf);

        {
            let sys = conv.sys.lock().expect("lock sys");
            assert_eq!(sys.err_stream, MmalStatus::Eio);
            assert!(
                sys.log_messages
                    .iter()
                    .any(|m| m.contains("Line count (16/40) & EOF disagree")),
                "expected mismatch log, got {:?}",
                sys.log_messages
            );
        }
        conv.close();
    }
}
