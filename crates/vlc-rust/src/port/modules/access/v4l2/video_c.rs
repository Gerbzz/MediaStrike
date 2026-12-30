//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/video.c` (~999 LOC).
//!
//! Upstream provenance:
//! - Original file: `modules/access/v4l2/video.c` (Video4Linux2 input module for VLC)
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Copyright (C) 2011-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements V4L2 video capture negotiation and configuration:
//! - Input selection (`SetupInput`), TV standard (`SetupStandard`), tuner (`SetupTuner`),
//!   audio input (`SetupAudio`), and crop reset (`ResetCrop`).
//! - Frame interval (`FindMaxRate`) and resolution (`SetupFormat`) negotiation across
//!   discrete, continuous, and stepwise V4L2 enumerations.
//! - V4L2-to-VLC pixel format / codec mapping table (`V4L2_FMTS`), preference ranking,
//!   interlacing block flags, sample aspect ratio (`GetAR`), and colorimetry mapping
//!   (`SetupVideo`).

use crate::prelude::*;
use std::collections::HashMap;

/// Configuration prefix for V4L2 module variables (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "v4l2-";

// ---------------------------------------------------------------------------
// V4L2 UAPI Constants (`<linux/videodev2.h>`)
// ---------------------------------------------------------------------------

/// Build a little-endian V4L2 pixel format FOURCC (`v4l2_fourcc`).
pub const fn v4l2_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

/// Build a big-endian V4L2 pixel format FOURCC (`v4l2_fourcc_be`).
pub const fn v4l2_fourcc_be(a: u8, b: u8, c: u8, d: u8) -> u32 {
    v4l2_fourcc(a, b, c, d) | (1u32 << 31)
}

pub type V4l2StdId = u64;
pub const V4L2_STD_UNKNOWN: V4l2StdId = 0;

// Device capability flags
pub const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
pub const V4L2_CAP_TIMEPERFRAME: u32 = 0x0000_1000;

// Buffer types
pub const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;

// Input types & capabilities
pub const V4L2_INPUT_TYPE_TUNER: u32 = 1;
pub const V4L2_INPUT_TYPE_CAMERA: u32 = 2;
pub const V4L2_IN_CAP_STD: u32 = 0x0000_0004;

// Audio capabilities
pub const V4L2_AUDCAP_STEREO: u32 = 0x0000_0001;
pub const V4L2_AUDCAP_AVL: u32 = 0x0000_0002;

// Tuner types, capabilities, and audio modes
pub const V4L2_TUNER_RADIO: u32 = 1;
pub const V4L2_TUNER_ANALOG_TV: u32 = 2;

pub const V4L2_TUNER_CAP_LOW: u32 = 0x0001;
pub const V4L2_TUNER_CAP_STEREO: u32 = 0x0010;
pub const V4L2_TUNER_CAP_LANG2: u32 = 0x0020;
pub const V4L2_TUNER_CAP_LANG1: u32 = 0x0080;

pub const V4L2_TUNER_MODE_MONO: u32 = 0x0000;
pub const V4L2_TUNER_MODE_STEREO: u32 = 0x0001;
pub const V4L2_TUNER_MODE_LANG2: u32 = 0x0002;
pub const V4L2_TUNER_MODE_LANG1: u32 = 0x0003;
pub const V4L2_TUNER_MODE_LANG1_LANG2: u32 = 0x0004;

// Frame size / interval enumeration types
pub const V4L2_FRMSIZE_TYPE_DISCRETE: u32 = 1;
pub const V4L2_FRMSIZE_TYPE_CONTINUOUS: u32 = 2;
pub const V4L2_FRMSIZE_TYPE_STEPWISE: u32 = 3;

pub const V4L2_FRMIVAL_TYPE_DISCRETE: u32 = 1;
pub const V4L2_FRMIVAL_TYPE_CONTINUOUS: u32 = 2;
pub const V4L2_FRMIVAL_TYPE_STEPWISE: u32 = 3;

// Format descriptor flags
pub const V4L2_FMT_FLAG_COMPRESSED: u32 = 0x0001;
pub const V4L2_FMT_FLAG_EMULATED: u32 = 0x0002;

// Field / interlacing types
pub const V4L2_FIELD_ANY: u32 = 0;
pub const V4L2_FIELD_NONE: u32 = 1;
pub const V4L2_FIELD_TOP: u32 = 2;
pub const V4L2_FIELD_BOTTOM: u32 = 3;
pub const V4L2_FIELD_INTERLACED: u32 = 4;
pub const V4L2_FIELD_SEQ_TB: u32 = 5;
pub const V4L2_FIELD_SEQ_BT: u32 = 6;
pub const V4L2_FIELD_ALTERNATE: u32 = 7;
pub const V4L2_FIELD_INTERLACED_TB: u32 = 8;
pub const V4L2_FIELD_INTERLACED_BT: u32 = 9;

// Colorspace values
pub const V4L2_COLORSPACE_DEFAULT: u32 = 0;
pub const V4L2_COLORSPACE_SMPTE170M: u32 = 1;
pub const V4L2_COLORSPACE_SMPTE240M: u32 = 2;
pub const V4L2_COLORSPACE_REC709: u32 = 3;
pub const V4L2_COLORSPACE_470_SYSTEM_M: u32 = 5;
pub const V4L2_COLORSPACE_470_SYSTEM_BG: u32 = 6;
pub const V4L2_COLORSPACE_JPEG: u32 = 7;
pub const V4L2_COLORSPACE_SRGB: u32 = 8;
pub const V4L2_COLORSPACE_ADOBERGB: u32 = 9;
pub const V4L2_COLORSPACE_BT2020: u32 = 10;
pub const V4L2_COLORSPACE_RAW: u32 = 11;
pub const V4L2_COLORSPACE_DCI_P3: u32 = 12;

// Transfer function values
pub const V4L2_XFER_FUNC_DEFAULT: u32 = 0;
pub const V4L2_XFER_FUNC_709: u32 = 1;
pub const V4L2_XFER_FUNC_SRGB: u32 = 2;
pub const V4L2_XFER_FUNC_ADOBERGB: u32 = 3;
pub const V4L2_XFER_FUNC_SMPTE240M: u32 = 4;
pub const V4L2_XFER_FUNC_NONE: u32 = 5;
pub const V4L2_XFER_FUNC_DCI_P3: u32 = 6;
pub const V4L2_XFER_FUNC_SMPTE2084: u32 = 7;

// YCbCr encoding values
pub const V4L2_YCBCR_ENC_DEFAULT: u32 = 0;
pub const V4L2_YCBCR_ENC_601: u32 = 1;
pub const V4L2_YCBCR_ENC_709: u32 = 2;
pub const V4L2_YCBCR_ENC_XV601: u32 = 3;
pub const V4L2_YCBCR_ENC_XV709: u32 = 4;
pub const V4L2_YCBCR_ENC_SYCC: u32 = 5;
pub const V4L2_YCBCR_ENC_BT2020: u32 = 6;
pub const V4L2_YCBCR_ENC_BT2020_CONST_LUM: u32 = 7;
pub const V4L2_YCBCR_ENC_SMPTE240M: u32 = 8;

// Quantization values
pub const V4L2_QUANTIZATION_DEFAULT: u32 = 0;
pub const V4L2_QUANTIZATION_FULL_RANGE: u32 = 1;
pub const V4L2_QUANTIZATION_LIM_RANGE: u32 = 2;

// V4L2 pixel formats referenced by `v4l2_fmts[]`
pub const V4L2_PIX_FMT_YUV420: u32 = v4l2_fourcc(b'Y', b'U', b'1', b'2');
pub const V4L2_PIX_FMT_YVU420: u32 = v4l2_fourcc(b'Y', b'V', b'1', b'2');
pub const V4L2_PIX_FMT_YUV422P: u32 = v4l2_fourcc(b'4', b'2', b'2', b'P');
pub const V4L2_PIX_FMT_YUYV: u32 = v4l2_fourcc(b'Y', b'U', b'Y', b'V');
pub const V4L2_PIX_FMT_UYVY: u32 = v4l2_fourcc(b'U', b'Y', b'V', b'Y');
pub const V4L2_PIX_FMT_YVYU: u32 = v4l2_fourcc(b'Y', b'V', b'Y', b'U');
pub const V4L2_PIX_FMT_VYUY: u32 = v4l2_fourcc(b'V', b'Y', b'U', b'Y');
pub const V4L2_PIX_FMT_YUV411P: u32 = v4l2_fourcc(b'4', b'1', b'1', b'P');
pub const V4L2_PIX_FMT_YUV410: u32 = v4l2_fourcc(b'Y', b'U', b'V', b'9');
pub const V4L2_PIX_FMT_NV24: u32 = v4l2_fourcc(b'N', b'V', b'2', b'4');
pub const V4L2_PIX_FMT_NV42: u32 = v4l2_fourcc(b'N', b'V', b'4', b'2');
pub const V4L2_PIX_FMT_NV16: u32 = v4l2_fourcc(b'N', b'V', b'1', b'6');
pub const V4L2_PIX_FMT_NV61: u32 = v4l2_fourcc(b'N', b'V', b'6', b'1');
pub const V4L2_PIX_FMT_NV12: u32 = v4l2_fourcc(b'N', b'V', b'1', b'2');
pub const V4L2_PIX_FMT_NV21: u32 = v4l2_fourcc(b'N', b'V', b'2', b'1');
pub const V4L2_PIX_FMT_ABGR32: u32 = v4l2_fourcc(b'A', b'R', b'2', b'4');
pub const V4L2_PIX_FMT_ARGB32: u32 = v4l2_fourcc(b'B', b'A', b'2', b'4');
pub const V4L2_PIX_FMT_XBGR32: u32 = v4l2_fourcc(b'X', b'R', b'2', b'4');
pub const V4L2_PIX_FMT_XRGB32: u32 = v4l2_fourcc(b'B', b'X', b'2', b'4');
pub const V4L2_PIX_FMT_BGR32: u32 = v4l2_fourcc(b'B', b'G', b'R', b'4');
pub const V4L2_PIX_FMT_RGB32: u32 = v4l2_fourcc(b'R', b'G', b'B', b'4');
pub const V4L2_PIX_FMT_RGB24: u32 = v4l2_fourcc(b'R', b'G', b'B', b'3');
pub const V4L2_PIX_FMT_BGR24: u32 = v4l2_fourcc(b'B', b'G', b'R', b'3');
pub const V4L2_PIX_FMT_RGB565: u32 = v4l2_fourcc(b'R', b'G', b'B', b'P');
pub const V4L2_PIX_FMT_RGB565X: u32 = v4l2_fourcc(b'R', b'G', b'B', b'R');
pub const V4L2_PIX_FMT_XRGB555: u32 = v4l2_fourcc(b'X', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_XRGB555X: u32 = v4l2_fourcc_be(b'X', b'R', b'1', b'5');
pub const V4L2_PIX_FMT_RGB332: u32 = v4l2_fourcc(b'R', b'G', b'B', b'1');
pub const V4L2_PIX_FMT_JPEG: u32 = v4l2_fourcc(b'J', b'P', b'E', b'G');
pub const V4L2_PIX_FMT_H264: u32 = v4l2_fourcc(b'H', b'2', b'6', b'4');
pub const V4L2_PIX_FMT_MPEG4: u32 = v4l2_fourcc(b'M', b'P', b'G', b'4');
pub const V4L2_PIX_FMT_XVID: u32 = v4l2_fourcc(b'X', b'V', b'I', b'D');
pub const V4L2_PIX_FMT_H263: u32 = v4l2_fourcc(b'H', b'2', b'6', b'3');
pub const V4L2_PIX_FMT_MPEG2: u32 = v4l2_fourcc(b'M', b'P', b'G', b'2');
pub const V4L2_PIX_FMT_MPEG1: u32 = v4l2_fourcc(b'M', b'P', b'G', b'1');
pub const V4L2_PIX_FMT_VC1_ANNEX_G: u32 = v4l2_fourcc(b'V', b'C', b'1', b'G');
pub const V4L2_PIX_FMT_VC1_ANNEX_L: u32 = v4l2_fourcc(b'V', b'C', b'1', b'L');
pub const V4L2_PIX_FMT_MPEG: u32 = v4l2_fourcc(b'M', b'P', b'E', b'G');
pub const V4L2_PIX_FMT_MJPEG: u32 = v4l2_fourcc(b'M', b'J', b'P', b'G');
pub const V4L2_PIX_FMT_DV: u32 = v4l2_fourcc(b'd', b'v', b's', b'd');
pub const V4L2_PIX_FMT_Y16: u32 = v4l2_fourcc(b'Y', b'1', b'6', b' ');
pub const V4L2_PIX_FMT_Y12: u32 = v4l2_fourcc(b'Y', b'1', b'2', b' ');
pub const V4L2_PIX_FMT_Y10: u32 = v4l2_fourcc(b'Y', b'1', b'0', b' ');
pub const V4L2_PIX_FMT_GREY: u32 = v4l2_fourcc(b'G', b'R', b'E', b'Y');

// ---------------------------------------------------------------------------
// VLC Codec / Block / Colorimetry Constants (`vlc_fourcc.h`, `vlc_frame.h`, `vlc_es.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Block/frame interlacing flags (`VLC_FRAME_FLAG_*` / `BLOCK_FLAG_*`).
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Elementary stream video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Mirrors `es_format_Init(fmt, cat, codec)`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut video = VideoFormat::default();
        if cat == EsCategory::Video {
            video.i_chroma = codec;
        }
        Self {
            i_cat: cat,
            i_codec: codec,
            video,
        }
    }
}

// ---------------------------------------------------------------------------
// V4L2 Data Structures
// ---------------------------------------------------------------------------

/// `struct v4l2_fract`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Fract {
    pub numerator: u32,
    pub denominator: u32,
}

pub const V4L2_FRACT_INFINITY: V4l2Fract = V4l2Fract {
    numerator: 1,
    denominator: 0,
};

pub const V4L2_FRACT_ZERO: V4l2Fract = V4l2Fract {
    numerator: 0,
    denominator: 1,
};

/// `struct v4l2_rect`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Rect {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// `struct v4l2_input`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Input {
    pub index: u32,
    pub name: String,
    pub input_type: u32,
    pub audioset: u32,
    pub tuner: u32,
    pub std: V4l2StdId,
    pub status: u32,
    pub capabilities: u32,
}

/// `struct v4l2_audio`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Audio {
    pub index: u32,
    pub name: String,
    pub capability: u32,
    pub mode: u32,
}

/// `struct v4l2_tuner`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2Tuner {
    pub index: u32,
    pub name: String,
    pub tuner_type: u32,
    pub capability: u32,
    pub rangelow: u32,
    pub rangehigh: u32,
    pub rxsubchans: u32,
    pub audmode: u32,
    pub signal: i32,
    pub afc: i32,
}

/// `struct v4l2_frequency`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Frequency {
    pub tuner: u32,
    pub freq_type: u32,
    pub frequency: u32,
}

/// `struct v4l2_cropcap`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2CropCap {
    pub buf_type: u32,
    pub bounds: V4l2Rect,
    pub defrect: V4l2Rect,
    pub pixelaspect: V4l2Fract,
}

/// `struct v4l2_crop`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2Crop {
    pub buf_type: u32,
    pub c: V4l2Rect,
}

/// `struct v4l2_pix_format`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2PixFormat {
    pub width: u32,
    pub height: u32,
    pub pixelformat: u32,
    pub field: u32,
    pub bytesperline: u32,
    pub sizeimage: u32,
    pub colorspace: u32,
    pub xfer_func: u32,
    pub ycbcr_enc: u32,
    pub quantization: u32,
}

/// `struct v4l2_format` (video capture view)
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2Format {
    pub buf_type: u32,
    pub pix: V4l2PixFormat,
}

impl Default for V4l2Format {
    fn default() -> Self {
        Self {
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            pix: V4l2PixFormat::default(),
        }
    }
}

/// `struct v4l2_captureparm`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2CaptureParm {
    pub capability: u32,
    pub capturemode: u32,
    pub timeperframe: V4l2Fract,
    pub extendedmode: u32,
    pub readbuffers: u32,
}

/// `struct v4l2_streamparm` (capture view)
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2StreamParm {
    pub buf_type: u32,
    pub capture: V4l2CaptureParm,
}

impl Default for V4l2StreamParm {
    fn default() -> Self {
        Self {
            buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            capture: V4l2CaptureParm::default(),
        }
    }
}

/// `struct v4l2_frmsize_discrete`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmSizeDiscrete {
    pub width: u32,
    pub height: u32,
}

/// `struct v4l2_frmsize_stepwise`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmSizeStepwise {
    pub min_width: u32,
    pub max_width: u32,
    pub step_width: u32,
    pub min_height: u32,
    pub max_height: u32,
    pub step_height: u32,
}

/// Frame size enumeration data (`v4l2_frmsizeenum`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2FrmSizeKind {
    Discrete(V4l2FrmSizeDiscrete),
    Continuous(V4l2FrmSizeStepwise),
    Stepwise(V4l2FrmSizeStepwise),
}

impl V4l2FrmSizeKind {
    pub fn size_type(&self) -> u32 {
        match self {
            Self::Discrete(_) => V4L2_FRMSIZE_TYPE_DISCRETE,
            Self::Continuous(_) => V4L2_FRMSIZE_TYPE_CONTINUOUS,
            Self::Stepwise(_) => V4L2_FRMSIZE_TYPE_STEPWISE,
        }
    }
}

/// `struct v4l2_frmsizeenum`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2FrmSizeEnum {
    pub index: u32,
    pub pixel_format: u32,
    pub kind: V4l2FrmSizeKind,
}

/// `struct v4l2_frmival_stepwise`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct V4l2FrmIvalStepwise {
    pub min: V4l2Fract,
    pub max: V4l2Fract,
    pub step: V4l2Fract,
}

/// Frame interval enumeration data (`v4l2_frmivalenum`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum V4l2FrmIvalKind {
    Discrete(V4l2Fract),
    Continuous(V4l2FrmIvalStepwise),
    Stepwise(V4l2FrmIvalStepwise),
}

impl V4l2FrmIvalKind {
    pub fn ival_type(&self) -> u32 {
        match self {
            Self::Discrete(_) => V4L2_FRMIVAL_TYPE_DISCRETE,
            Self::Continuous(_) => V4L2_FRMIVAL_TYPE_CONTINUOUS,
            Self::Stepwise(_) => V4L2_FRMIVAL_TYPE_STEPWISE,
        }
    }
}

/// `struct v4l2_frmivalenum`
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct V4l2FrmIvalEnum {
    pub index: u32,
    pub pixel_format: u32,
    pub width: u32,
    pub height: u32,
    pub kind: V4l2FrmIvalKind,
}

/// `struct v4l2_fmtdesc`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct V4l2FmtDesc {
    pub index: u32,
    pub buf_type: u32,
    pub flags: u32,
    pub description: String,
    pub pixelformat: u32,
}

// ---------------------------------------------------------------------------
// Format Mapping Table (`vlc_v4l2_fmt_t` / `v4l2_fmts[]`)
// ---------------------------------------------------------------------------

/// Entry mapping a V4L2 pixel format to a VLC FOURCC and bytes-per-pixel (`vlc_v4l2_fmt_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcV4l2Fmt {
    pub v4l2: u32,
    /// VLC FOURCC, or `VlcFourcc(0)` if muxed bitstream (e.g., MPEG-PS / DV).
    pub vlc: VlcFourcc,
    /// Bytes per pixel (first plane), 0 for compressed or muxed streams.
    pub bpp: u8,
}

const VLC_FOURCC_ZERO: VlcFourcc = VlcFourcc(0);

/// Formats sorted in order of decreasing preference, matching upstream `v4l2_fmts[]`.
pub const V4L2_FMTS: &[VlcV4l2Fmt] = &[
    // Planar YUV 4:2:0
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YUV420, vlc: VLC_CODEC_I420, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YVU420, vlc: VLC_CODEC_YV12, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YUV422P, vlc: VLC_CODEC_I422, bpp: 1 },
    // Packed YUV 4:2:2
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YUYV, vlc: VLC_CODEC_YUYV, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_UYVY, vlc: VLC_CODEC_UYVY, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YVYU, vlc: VLC_CODEC_YVYU, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_VYUY, vlc: VLC_CODEC_VYUY, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YUV411P, vlc: VLC_CODEC_I411, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_YUV410, vlc: VLC_CODEC_I410, bpp: 1 },
    // Semi-planar Y/UV
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV24, vlc: VLC_CODEC_NV24, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV42, vlc: VLC_CODEC_NV42, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV16, vlc: VLC_CODEC_NV16, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV61, vlc: VLC_CODEC_NV61, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV12, vlc: VLC_CODEC_NV12, bpp: 1 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_NV21, vlc: VLC_CODEC_NV21, bpp: 1 },
    // Packed RGB
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_ABGR32, vlc: VLC_CODEC_BGRA, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_ARGB32, vlc: VLC_CODEC_ARGB, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_XBGR32, vlc: VLC_CODEC_BGRX, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_XRGB32, vlc: VLC_CODEC_XRGB, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_BGR32, vlc: VLC_CODEC_BGRA, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_RGB32, vlc: VLC_CODEC_ARGB, bpp: 4 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_RGB24, vlc: VLC_CODEC_RGB24, bpp: 3 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_BGR24, vlc: VLC_CODEC_BGR24, bpp: 3 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_RGB565, vlc: VLC_CODEC_RGB565LE, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_RGB565X, vlc: VLC_CODEC_RGB565BE, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_XRGB555, vlc: VLC_CODEC_RGB555LE, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_XRGB555X, vlc: VLC_CODEC_RGB555BE, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_RGB332, vlc: VLC_CODEC_RGB332, bpp: 1 },
    // Compressed data types
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_JPEG, vlc: VLC_CODEC_MJPG, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_H264, vlc: VLC_CODEC_H264, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_MPEG4, vlc: VLC_CODEC_MP4V, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_XVID, vlc: VLC_CODEC_MP4V, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_H263, vlc: VLC_CODEC_H263, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_MPEG2, vlc: VLC_CODEC_MPGV, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_MPEG1, vlc: VLC_CODEC_MPGV, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_VC1_ANNEX_G, vlc: VLC_CODEC_VC1, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_VC1_ANNEX_L, vlc: VLC_CODEC_VC1, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_MPEG, vlc: VLC_FOURCC_ZERO, bpp: 0 },
    // Reserved formats
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_MJPEG, vlc: VLC_CODEC_MJPG, bpp: 0 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_DV, vlc: VLC_FOURCC_ZERO, bpp: 0 },
    // Grey scale
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_Y16, vlc: VLC_CODEC_GREY_16L, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_Y12, vlc: VLC_CODEC_GREY_12L, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_Y10, vlc: VLC_CODEC_GREY_10L, bpp: 2 },
    VlcV4l2Fmt { v4l2: V4L2_PIX_FMT_GREY, vlc: VLC_CODEC_GREY, bpp: 1 },
];

/// Looks up a VLC V4L2 format entry by V4L2 pixel format (`vlc_from_v4l2_fourcc`).
pub fn vlc_from_v4l2_fourcc(fourcc: u32) -> Option<(usize, &'static VlcV4l2Fmt)> {
    V4L2_FMTS.iter().enumerate().find(|(_, fmt)| fmt.v4l2 == fourcc)
}

/// Returns the preference rank of an optional format index (`vlc_v4l2_fmt_rank`).
/// Lower index = higher preference; `None` maps to `usize::MAX`.
pub const fn vlc_v4l2_fmt_rank(idx: Option<usize>) -> usize {
    match idx {
        Some(i) => i,
        None => usize::MAX,
    }
}

/// Formats a 32-bit FOURCC into a printable 4-char ASCII string (matching `%4.4s`).
pub fn fourcc_to_string(fourcc: u32) -> String {
    VlcFourcc(fourcc).to_string()
}

/// Resolves a codec FOURCC from a user-supplied string (`vlc_fourcc_GetCodecFromString`).
pub fn vlc_fourcc_get_codec_from_string(cat: EsCategory, name: &str) -> VlcFourcc {
    if name.len() != 4 {
        return match (cat, name.to_ascii_lowercase().as_str()) {
            (EsCategory::Video | EsCategory::Unknown, "yuyv") => VLC_CODEC_YUYV,
            (EsCategory::Video | EsCategory::Unknown, "mjpeg") => VLC_CODEC_MJPG,
            (EsCategory::Video | EsCategory::Unknown, "mpeg4") => VLC_CODEC_MP4V,
            (EsCategory::Video | EsCategory::Unknown, "rgb24") => VLC_CODEC_RGB24,
            (EsCategory::Video | EsCategory::Unknown, "rgb32") => VLC_CODEC_XRGB,
            _ => VLC_FOURCC_ZERO,
        };
    }

    let bytes = name.as_bytes();
    let raw = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if cat != EsCategory::Video && cat != EsCategory::Unknown {
        return raw;
    }

    // Normalize common FourCC aliases
    match name.to_ascii_lowercase().as_str() {
        "i420" | "iyuv" => VLC_CODEC_I420,
        "yv12" => VLC_CODEC_YV12,
        "i422" => VLC_CODEC_I422,
        "yuy2" | "yuyv" => VLC_CODEC_YUYV,
        "uyvy" => VLC_CODEC_UYVY,
        "yvyu" => VLC_CODEC_YVYU,
        "vyuy" => VLC_CODEC_VYUY,
        "i411" => VLC_CODEC_I411,
        "i410" => VLC_CODEC_I410,
        "nv12" => VLC_CODEC_NV12,
        "nv21" => VLC_CODEC_NV21,
        "nv16" => VLC_CODEC_NV16,
        "nv61" => VLC_CODEC_NV61,
        "nv24" => VLC_CODEC_NV24,
        "nv42" => VLC_CODEC_NV42,
        "bgra" => VLC_CODEC_BGRA,
        "argb" => VLC_CODEC_ARGB,
        "bgrx" => VLC_CODEC_BGRX,
        "rv32" => VLC_CODEC_XRGB,
        "rv24" => VLC_CODEC_RGB24,
        "bgr3" => VLC_CODEC_BGR24,
        "rv16" => VLC_CODEC_RGB565LE,
        "rb16" => VLC_CODEC_RGB565BE,
        "rv15" => VLC_CODEC_RGB555LE,
        "rb15" => VLC_CODEC_RGB555BE,
        "r332" => VLC_CODEC_RGB332,
        "mjpg" | "jpeg" => VLC_CODEC_MJPG,
        "h264" | "avc1" => VLC_CODEC_H264,
        "mp4v" | "xvid" => VLC_CODEC_MP4V,
        "h263" => VLC_CODEC_H263,
        "mpgv" | "mpg2" | "mpg1" => VLC_CODEC_MPGV,
        "vc-1" => VLC_CODEC_VC1,
        "grey" => VLC_CODEC_GREY,
        "grfl" => VLC_CODEC_GREY_16L,
        "g2fl" => VLC_CODEC_GREY_12L,
        "g0fl" => VLC_CODEC_GREY_10L,
        _ => raw,
    }
}

// ---------------------------------------------------------------------------
// Object / Logging / Variable Inheritance Context & Device Abstraction
// ---------------------------------------------------------------------------

/// Log severity level matching `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message from V4L2 video setup.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Variable store & logger modeling `vlc_object_t` variable inheritance (`var_Inherit*`).
#[derive(Debug, Clone, Default)]
pub struct V4l2ObjectContext {
    pub vars: HashMap<String, VlcValue>,
    pub standards: HashMap<String, V4l2StdId>,
    pub rationals: HashMap<String, VlcRational>,
    pub logs: Vec<V4l2LogEntry>,
}

impl V4l2ObjectContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_int(&mut self, key: &str, val: i64) {
        self.vars.insert(key.to_string(), VlcValue::Int(val));
    }

    pub fn set_str(&mut self, key: &str, val: impl Into<String>) {
        self.vars.insert(key.to_string(), VlcValue::String(val.into()));
    }

    pub fn set_standard(&mut self, key: &str, std_id: V4l2StdId) {
        self.standards.insert(key.to_string(), std_id);
    }

    pub fn set_rational(&mut self, key: &str, num: u32, den: u32) {
        self.rationals.insert(key.to_string(), VlcRational::new(num, den));
    }

    pub fn msg_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(V4l2LogEntry {
            level: LogLevel::Debug,
            message: message.into(),
        });
    }

    pub fn msg_warn(&mut self, message: impl Into<String>) {
        self.logs.push(V4l2LogEntry {
            level: LogLevel::Warn,
            message: message.into(),
        });
    }

    pub fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(V4l2LogEntry {
            level: LogLevel::Error,
            message: message.into(),
        });
    }

    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => match name {
                "v4l2-audio-input" | "v4l2-tuner-frequency" => -1,
                _ => 0,
            },
        }
    }

    pub fn var_inherit_u32(&self, name: &str) -> u32 {
        self.var_inherit_integer(name) as u32
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn var_inherit_standard(&self, name: &str) -> V4l2StdId {
        self.standards.get(name).copied().unwrap_or(V4L2_STD_UNKNOWN)
    }

    pub fn var_inherit_urational(&self, name: &str) -> VlcResult<VlcRational> {
        if let Some(&r) = self.rationals.get(name) {
            if r.den != 0 {
                return Ok(r);
            }
        }
        if let Some(s) = self.var_inherit_string(name) {
            if let Some((n_str, d_str)) = s.split_once('/') {
                let num: u32 = n_str
                    .trim()
                    .parse()
                    .map_err(|_| VlcError::BadVar)?;
                let den: u32 = d_str
                    .trim()
                    .parse()
                    .map_err(|_| VlcError::BadVar)?;
                if den == 0 {
                    return Err(VlcError::BadVar);
                }
                return Ok(VlcRational::new(num, den));
            }
            if let Ok(fps) = s.trim().parse::<u32>() {
                if fps > 0 {
                    return Ok(VlcRational::new(fps, 1));
                }
            }
        }
        Err(VlcError::NoVar)
    }

    /// Mirrors `var_InheritFourCC(obj, varname)`.
    pub fn var_inherit_fourcc(&mut self, varname: &str) -> VlcFourcc {
        let Some(s) = self.var_inherit_string(varname).map(str::to_owned) else {
            return VLC_FOURCC_ZERO;
        };
        let fourcc = vlc_fourcc_get_codec_from_string(EsCategory::Video, &s);
        if fourcc == VLC_FOURCC_ZERO {
            self.msg_err(format!("invalid codec {s}"));
        }
        fourcc
    }
}

/// Safe Rust abstraction over the V4L2 `v4l2_ioctl(fd, ...)` calls used in `video.c`.
pub trait V4l2Device {
    fn g_std(&mut self) -> VlcResult<V4l2StdId>;
    fn s_std(&mut self, std_id: V4l2StdId) -> VlcResult<()>;

    fn enum_audio(&mut self, index: u32) -> VlcResult<V4l2Audio>;
    fn s_audio(&mut self, index: u32) -> VlcResult<()>;

    fn g_tuner(&mut self, index: u32) -> VlcResult<V4l2Tuner>;
    fn s_tuner(&mut self, tuner: &V4l2Tuner) -> VlcResult<()>;
    fn s_frequency(&mut self, freq: &V4l2Frequency) -> VlcResult<()>;

    fn cropcap(&mut self, buf_type: u32) -> VlcResult<V4l2CropCap>;
    fn s_crop(&mut self, crop: &V4l2Crop) -> VlcResult<()>;

    fn enum_input(&mut self, index: u32) -> VlcResult<V4l2Input>;
    fn s_input(&mut self, index: u32) -> VlcResult<()>;

    fn enum_frameintervals(
        &mut self,
        index: u32,
        pixel_format: u32,
        width: u32,
        height: u32,
    ) -> VlcResult<V4l2FrmIvalEnum>;

    fn enum_framesizes(
        &mut self,
        index: u32,
        pixel_format: u32,
    ) -> VlcResult<V4l2FrmSizeEnum>;

    fn enum_fmt(&mut self, index: u32, buf_type: u32) -> VlcResult<V4l2FmtDesc>;

    fn g_fmt(&mut self, buf_type: u32) -> VlcResult<V4l2Format>;
    fn s_fmt(&mut self, fmt: &mut V4l2Format) -> VlcResult<()>;

    fn g_parm(&mut self, buf_type: u32) -> VlcResult<V4l2StreamParm>;
    fn s_parm(&mut self, parm: &mut V4l2StreamParm) -> VlcResult<()>;
}

// ---------------------------------------------------------------------------
// Core Functions Ported from `modules/access/v4l2/video.c`
// ---------------------------------------------------------------------------

/// Configures the analog TV standard on the selected input (`SetupStandard`).
pub fn setup_standard<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    input: &V4l2Input,
) -> VlcResult<V4l2StdId> {
    if (input.capabilities & V4L2_IN_CAP_STD) == 0 {
        obj.msg_dbg("no video standard selection");
        return Ok(V4L2_STD_UNKNOWN);
    }

    let mut std_id = obj.var_inherit_standard("v4l2-standard");
    if std_id == V4L2_STD_UNKNOWN {
        obj.msg_warn("video standard not set");
        match dev.g_std() {
            Ok(cur) => std_id = cur,
            Err(_) => obj.msg_err("cannot get video standard"),
        }
        return Ok(std_id);
    }

    if let Err(err) = dev.s_std(std_id) {
        obj.msg_err(format!("cannot set video standard 0x{std_id:x}: {err}"));
        return Err(err);
    }
    obj.msg_dbg(format!("video standard set to 0x{std_id:x}:"));
    Ok(std_id)
}

/// Selects the requested V4L2 audio input if supported (`SetupAudio`).
pub fn setup_audio<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    input: &V4l2Input,
) -> VlcResult<()> {
    if input.audioset == 0 {
        obj.msg_dbg("no audio input available");
        return Ok(());
    }
    obj.msg_dbg(format!("available audio inputs: 0x{:08X}", input.audioset));

    let idx = obj.var_inherit_u32("v4l2-audio-input");
    if idx == u32::MAX {
        obj.msg_dbg("no audio input selected");
        return Ok(());
    }

    if idx >= 32 || ((1u32 << idx) & input.audioset) == 0 {
        obj.msg_warn(format!("skipped unavailable audio input {idx}"));
        return Err(VlcError::InvalidArg(format!(
            "unavailable audio input {idx}"
        )));
    }

    let enumaudio = match dev.enum_audio(idx) {
        Ok(a) => a,
        Err(err) => {
            obj.msg_err(format!("cannot get audio input {idx} properties: {err}"));
            return Err(err);
        }
    };

    let channels = if (enumaudio.capability & V4L2_AUDCAP_STEREO) != 0 {
        "Stereo"
    } else {
        "Mono"
    };
    obj.msg_dbg(format!(
        "audio input {} ({}) is {} (capabilities: 0x{:08X})",
        enumaudio.name, enumaudio.index, channels, enumaudio.capability
    ));
    if (enumaudio.capability & V4L2_AUDCAP_AVL) != 0 {
        obj.msg_dbg(" supports Automatic Volume Level");
    }

    if let Err(err) = dev.s_audio(idx) {
        obj.msg_err(format!("cannot select audio input {idx}: {err}"));
        return Err(err);
    }
    obj.msg_dbg(format!("selected audio input {idx}"));
    Ok(())
}

/// Configures tuner audio mode and frequency (`SetupTuner`).
pub fn setup_tuner<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    idx: u32,
) -> VlcResult<()> {
    let mut tuner = match dev.g_tuner(idx) {
        Ok(t) => t,
        Err(err) => {
            obj.msg_err(format!("cannot get tuner {idx} properties: {err}"));
            return Err(err);
        }
    };

    let typename = match tuner.tuner_type {
        V4L2_TUNER_RADIO => "Radio",
        V4L2_TUNER_ANALOG_TV => "Analog TV",
        _ => "unknown",
    };
    let mult = if (tuner.capability & V4L2_TUNER_CAP_LOW) != 0 {
        ""
    } else {
        "k"
    };

    obj.msg_dbg(format!("tuner {} ({}) is {}", tuner.name, tuner.index, typename));
    obj.msg_dbg(format!(
        " ranges from {}.{} {}Hz to {}.{} {}Hz",
        (tuner.rangelow as u64 * 125) >> 1,
        (tuner.rangelow & 1) * 5,
        mult,
        (tuner.rangehigh as u64 * 125) >> 1,
        (tuner.rangehigh & 1) * 5,
        mult
    ));

    tuner.audmode = obj.var_inherit_u32("v4l2-tuner-audio-mode");

    if (tuner.capability & V4L2_TUNER_CAP_LANG1) != 0 {
        obj.msg_dbg(" supports primary audio language");
    } else if tuner.audmode == V4L2_TUNER_MODE_LANG1 {
        obj.msg_warn(" falling back to stereo mode");
        tuner.audmode = V4L2_TUNER_MODE_STEREO;
    }

    if (tuner.capability & V4L2_TUNER_CAP_LANG2) != 0 {
        obj.msg_dbg(" supports secondary audio language or program");
    }

    if (tuner.capability & V4L2_TUNER_CAP_STEREO) != 0 {
        obj.msg_dbg(" supports stereo audio");
    } else if tuner.audmode == V4L2_TUNER_MODE_STEREO {
        obj.msg_warn(" falling back to mono mode");
        tuner.audmode = V4L2_TUNER_MODE_MONO;
    }

    if let Err(err) = dev.s_tuner(&tuner) {
        obj.msg_err(format!("cannot set tuner {idx} audio mode: {err}"));
        return Err(err);
    }
    obj.msg_dbg(format!("tuner {} audio mode {} set", idx, tuner.audmode));

    let freq = obj.var_inherit_u32("v4l2-tuner-frequency");
    if freq != u32::MAX {
        let frequency = V4l2Frequency {
            tuner: idx,
            freq_type: tuner.tuner_type,
            frequency: ((freq as u64 * 2) / 125) as u32,
        };
        if let Err(err) = dev.s_frequency(&frequency) {
            obj.msg_err(format!(
                "cannot tune tuner {idx} to frequency {freq} {mult}Hz: {err}"
            ));
            return Err(err);
        }
        obj.msg_dbg(format!(
            "tuner {idx} tuned to frequency {freq} {mult}Hz"
        ));
    } else {
        obj.msg_dbg("tuner not tuned");
    }
    Ok(())
}

/// Resets cropping rectangle to the device default (`ResetCrop`).
pub fn reset_crop<D: V4l2Device>(obj: &mut V4l2ObjectContext, dev: &mut D) -> VlcResult<()> {
    let cropcap = match dev.cropcap(V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        Ok(c) => c,
        Err(err) => {
            obj.msg_dbg(format!("cannot get cropping properties: {err}"));
            return Ok(());
        }
    };

    let crop = V4l2Crop {
        buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
        c: cropcap.defrect,
    };
    if let Err(err) = dev.s_crop(&crop) {
        obj.msg_warn(format!("cannot reset cropping limits: {err}"));
        return Err(err);
    }
    Ok(())
}

/// Selects and configures the V4L2 video input, standard, tuner, and audio (`SetupInput`).
pub fn setup_input<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
) -> VlcResult<V4l2StdId> {
    let index = obj.var_inherit_u32("v4l2-input");
    let input = match dev.enum_input(index) {
        Ok(inp) => inp,
        Err(err) => {
            obj.msg_err(format!("invalid video input {index}: {err}"));
            return Err(err);
        }
    };

    let typename = match input.input_type {
        V4L2_INPUT_TYPE_TUNER => "tuner",
        V4L2_INPUT_TYPE_CAMERA => "camera",
        _ => "unknown",
    };

    obj.msg_dbg(format!(
        "video input {} ({}) is {}",
        input.name, input.index, typename
    ));

    if let Err(err) = dev.s_input(input.index) {
        obj.msg_err(format!("cannot select input {}: {err}", input.index));
        return Err(err);
    }
    obj.msg_dbg(format!("selected input {}", input.index));

    let std_id = setup_standard(obj, dev, &input).unwrap_or(V4L2_STD_UNKNOWN);

    match input.input_type {
        V4L2_INPUT_TYPE_TUNER => {
            obj.msg_dbg(format!("tuning required: tuner {}", input.tuner));
            let _ = setup_tuner(obj, dev, input.tuner);
        }
        V4L2_INPUT_TYPE_CAMERA => {
            obj.msg_dbg("no tuning required (analog baseband input)");
        }
        other => {
            obj.msg_err(format!("unknown input tuning type {other}"));
        }
    }

    let _ = setup_audio(obj, dev, &input);
    Ok(std_id)
}

/// Compares two V4L2 fractions (`fcmp`).
///
/// Computes `a->numerator * b->denominator - b->numerator * a->denominator`
/// without wrapping overflow, clamping to `i64` range.
pub fn fcmp(a: &V4l2Fract, b: &V4l2Fract) -> i64 {
    let diff = (a.numerator as i128) * (b.denominator as i128)
        - (b.numerator as i128) * (a.denominator as i128);
    diff.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Finds the highest frame rate (minimum frame interval >= `min_it`) for a format (`FindMaxRate`).
pub fn find_max_rate<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    fmt: &V4l2Format,
    min_it: &V4l2Fract,
) -> VlcResult<V4l2Fract> {
    let fie = match dev.enum_frameintervals(
        0,
        fmt.pix.pixelformat,
        fmt.pix.width,
        fmt.pix.height,
    ) {
        Ok(f) => f,
        Err(err) => {
            obj.msg_dbg(format!("  unknown frame intervals: {err}"));
            let mut dummy_fmt = *fmt;
            if let Err(e) = dev.s_fmt(&mut dummy_fmt) {
                return Err(e);
            }
            let parm = dev.g_parm(V4L2_BUF_TYPE_VIDEO_CAPTURE)?;
            let it = parm.capture.timeperframe;
            let mode = if (parm.capture.capability & V4L2_CAP_TIMEPERFRAME) != 0 {
                "default"
            } else {
                "constant"
            };
            obj.msg_dbg(format!(
                "  {mode} frame interval: {}/{}",
                it.numerator, it.denominator
            ));
            return Ok(it);
        }
    };

    match fie.kind {
        V4l2FrmIvalKind::Discrete(first) => {
            let mut best = V4L2_FRACT_INFINITY;
            let mut cur = first;
            let mut idx = 0u32;
            loop {
                if fcmp(&cur, min_it) >= 0 && fcmp(&cur, &best) < 0 {
                    best = cur;
                }
                idx += 1;
                match dev.enum_frameintervals(
                    idx,
                    fmt.pix.pixelformat,
                    fmt.pix.width,
                    fmt.pix.height,
                ) {
                    Ok(next) => match next.kind {
                        V4l2FrmIvalKind::Discrete(d) => cur = d,
                        _ => break,
                    },
                    Err(_) => break,
                }
            }
            obj.msg_dbg(format!(
                "  discrete frame interval: {}/{}",
                best.numerator, best.denominator
            ));
            Ok(best)
        }
        V4l2FrmIvalKind::Continuous(sw) | V4l2FrmIvalKind::Stepwise(sw) => {
            let is_stepwise = matches!(fie.kind, V4l2FrmIvalKind::Stepwise(_));
            obj.msg_dbg(format!(
                "  frame intervals from {}/{} to {}/{} supported",
                sw.min.numerator, sw.min.denominator, sw.max.numerator, sw.max.denominator
            ));
            if is_stepwise {
                obj.msg_dbg(format!(
                    "  with {}/{} step",
                    sw.step.numerator, sw.step.denominator
                ));
            }

            if fcmp(&sw.max, min_it) < 0 {
                return Err(VlcError::Unsupported(
                    "requested frame interval exceeds maximum".to_string(),
                ));
            }

            if fcmp(&sw.min, min_it) >= 0 {
                return Ok(sw.min);
            }

            if !is_stepwise {
                return Ok(*min_it);
            }

            // Step from `sw.min` upward by `sw.step` until reaching `min_it`.
            let mut it = sw.min;
            if sw.min.denominator == 0 || sw.step.numerator == 0 || sw.step.denominator == 0 {
                return Ok(*min_it);
            }
            it.numerator = it.numerator.saturating_mul(sw.step.denominator);
            it.denominator = it.denominator.saturating_mul(sw.step.denominator);
            let step_num = sw.step.numerator.saturating_mul(sw.min.denominator).max(1);
            while fcmp(&it, min_it) < 0 {
                let next_num = it.numerator.saturating_add(step_num);
                if next_num == it.numerator {
                    break;
                }
                it.numerator = next_num;
            }
            Ok(it)
        }
    }
}

/// Finds the best possible resolution and frame rate for `fourcc` (`SetupFormat`).
pub fn setup_format<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    fourcc: u32,
) -> VlcResult<(V4l2Format, V4l2StreamParm)> {
    let mut fmt = match dev.g_fmt(V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        Ok(f) => f,
        Err(err) => {
            obj.msg_err(format!("cannot get default format: {err}"));
            return Err(err);
        }
    };
    fmt.buf_type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    fmt.pix.pixelformat = fourcc;

    let min_it = match obj.var_inherit_urational("v4l2-fps") {
        Ok(fps) => {
            // `fps` is frames per second, so frame interval is `den / num`.
            let interval = V4l2Fract {
                numerator: fps.den,
                denominator: fps.num,
            };
            obj.msg_dbg(format!(
                " requested frame interval: {}/{}",
                interval.numerator, interval.denominator
            ));
            interval
        }
        Err(_) => V4L2_FRACT_ZERO,
    };

    let mut best_it = V4L2_FRACT_INFINITY;
    let mut best_area: u64 = 0;

    let mut width = obj.var_inherit_u32("v4l2-width");
    let mut height = obj.var_inherit_u32("v4l2-height");

    if width > 0 && height > 0 {
        fmt.pix.width = width;
        fmt.pix.height = height;
        obj.msg_dbg(format!(" requested frame size: {width}x{height}"));
        if let Ok(it) = find_max_rate(obj, dev, &fmt, &min_it) {
            best_it = it;
        }
    } else if let Ok(fse) = dev.enum_framesizes(0, fourcc) {
        match fse.kind {
            V4l2FrmSizeKind::Discrete(first) => {
                let mut cur_dim = first;
                let mut idx = 0u32;
                loop {
                    obj.msg_dbg(format!(
                        " frame size {}x{}",
                        cur_dim.width, cur_dim.height
                    ));
                    fmt.pix.width = cur_dim.width;
                    fmt.pix.height = cur_dim.height;
                    let cur_it =
                        find_max_rate(obj, dev, &fmt, &min_it).unwrap_or(V4L2_FRACT_INFINITY);
                    let c = fcmp(&cur_it, &best_it);
                    let area = (cur_dim.width as u64) * (cur_dim.height as u64);
                    if c < 0 || (c == 0 && area > best_area) {
                        best_it = cur_it;
                        best_area = area;
                        width = fmt.pix.width;
                        height = fmt.pix.height;
                    }
                    idx += 1;
                    match dev.enum_framesizes(idx, fourcc) {
                        Ok(next) => match next.kind {
                            V4l2FrmSizeKind::Discrete(d) => cur_dim = d,
                            _ => break,
                        },
                        Err(_) => break,
                    }
                }
                fmt.pix.width = width;
                fmt.pix.height = height;
                obj.msg_dbg(format!(
                    " best discrete frame size: {}x{}",
                    fmt.pix.width, fmt.pix.height
                ));
            }
            V4l2FrmSizeKind::Continuous(sw) | V4l2FrmSizeKind::Stepwise(sw) => {
                let is_stepwise = matches!(fse.kind, V4l2FrmSizeKind::Stepwise(_));
                obj.msg_dbg(format!(
                    " frame sizes from {}x{} to {}x{} supported",
                    sw.min_width, sw.min_height, sw.max_width, sw.max_height
                ));
                if is_stepwise {
                    obj.msg_dbg(format!(
                        "  with {}x{} steps",
                        sw.step_width, sw.step_height
                    ));
                }

                let step_w = sw.step_width.max(1);
                let step_h = sw.step_height.max(1);
                let mut w = sw.min_width;
                while w <= sw.max_width {
                    let mut h = sw.min_height;
                    while h <= sw.max_height {
                        fmt.pix.width = w;
                        fmt.pix.height = h;
                        let cur_it =
                            find_max_rate(obj, dev, &fmt, &min_it).unwrap_or(V4L2_FRACT_INFINITY);
                        let c = fcmp(&cur_it, &best_it);
                        let area = (w as u64) * (h as u64);
                        if c < 0 || (c == 0 && area > best_area) {
                            best_it = cur_it;
                            best_area = area;
                            width = w;
                            height = h;
                        }
                        match h.checked_add(step_h) {
                            Some(next) => h = next,
                            None => break,
                        }
                    }
                    match w.checked_add(step_w) {
                        Some(next) => w = next,
                        None => break,
                    }
                }
                fmt.pix.width = width;
                fmt.pix.height = height;
                obj.msg_dbg(format!(
                    " best frame size: {}x{}",
                    fmt.pix.width, fmt.pix.height
                ));
            }
        }
    } else {
        obj.msg_dbg(" unknown frame sizes");
        obj.msg_dbg(format!(
            " current frame size: {}x{}",
            fmt.pix.width, fmt.pix.height
        ));
        if let Ok(it) = find_max_rate(obj, dev, &fmt, &min_it) {
            best_it = it;
        }
    }

    if let Err(err) = dev.s_fmt(&mut fmt) {
        obj.msg_err(format!("cannot set format: {err}"));
        return Err(err);
    }

    let mut parm = match dev.g_parm(V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        Ok(p) => p,
        Err(err) => {
            obj.msg_err(format!("cannot get streaming parameters: {err}"));
            V4l2StreamParm::default()
        }
    };
    parm.buf_type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    parm.capture.capturemode = 0;
    parm.capture.extendedmode = 0;
    if best_it.denominator != 0 {
        parm.capture.timeperframe = best_it;
    }
    if let Err(err) = dev.s_parm(&mut parm) {
        obj.msg_warn(format!("cannot set streaming parameters: {err}"));
    }

    let _ = reset_crop(obj, dev);
    Ok((fmt, parm))
}

/// Queries the pixel aspect ratio via `VIDIOC_CROPCAP` (`GetAR`).
pub fn get_ar<D: V4l2Device>(dev: &mut D) -> (u32, u32) {
    match dev.cropcap(V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        Ok(cap) => (cap.pixelaspect.numerator, cap.pixelaspect.denominator),
        Err(_) => (1, 1),
    }
}

/// Output of [`setup_video`]: elementary stream format, maximum buffer size, and block flags.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoSetupResult {
    pub es_fmt: EsFormat,
    pub block_size: u32,
    pub block_flags: u32,
}

/// Negotiates and configures V4L2 video capture format, timing, interlacing, and colorimetry (`SetupVideo`).
pub fn setup_video<D: V4l2Device>(
    obj: &mut V4l2ObjectContext,
    dev: &mut D,
    caps: u32,
) -> VlcResult<VideoSetupResult> {
    if (caps & V4L2_CAP_VIDEO_CAPTURE) == 0 {
        obj.msg_err("not a video capture device");
        return Err(VlcError::Unsupported(
            "not a video capture device".to_string(),
        ));
    }

    let _std_id = setup_input(obj, dev)?;

    // Picture format negotiation
    let mut selected: Option<(usize, &'static VlcV4l2Fmt)> = None;
    let reqfourcc = obj.var_inherit_fourcc("v4l2-chroma");
    let mut native = false;

    let mut idx = 0u32;
    while let Ok(codec) = dev.enum_fmt(idx, V4L2_BUF_TYPE_VIDEO_CAPTURE) {
        idx += 1;
        let dsc = vlc_from_v4l2_fourcc(codec.pixelformat);
        let emulated_str = if (codec.flags & V4L2_FMT_FLAG_EMULATED) != 0 {
            "emulates"
        } else {
            "supports"
        };
        let kind_str = if (codec.flags & V4L2_FMT_FLAG_COMPRESSED) != 0 {
            "compressed"
        } else {
            "raw"
        };
        let vlc_str = match dsc {
            Some((_, d)) => d.vlc.to_string(),
            None => "N.A.".to_string(),
        };
        obj.msg_dbg(format!(
            " {} {} format {} ({}): {}",
            emulated_str,
            kind_str,
            fourcc_to_string(codec.pixelformat),
            vlc_str,
            codec.description
        ));

        let Some((dsc_idx, dsc_fmt)) = dsc else {
            continue;
        };

        if dsc_fmt.vlc == reqfourcc && reqfourcc != VLC_FOURCC_ZERO {
            obj.msg_dbg("  matches the requested format");
            selected = Some((dsc_idx, dsc_fmt));
            break;
        }

        if (codec.flags & V4L2_FMT_FLAG_EMULATED) != 0 {
            if native {
                continue;
            }
        } else {
            native = true;
        }

        let cur_rank = vlc_v4l2_fmt_rank(Some(dsc_idx));
        let sel_rank = vlc_v4l2_fmt_rank(selected.map(|(i, _)| i));
        if cur_rank > sel_rank {
            continue;
        }

        selected = Some((dsc_idx, dsc_fmt));
    }

    let Some((_, selected_fmt)) = selected else {
        obj.msg_err("cannot negotiate supported video format");
        return Err(VlcError::Unsupported(
            "cannot negotiate supported video format".to_string(),
        ));
    };

    obj.msg_dbg(format!(
        "selected format {} ({})",
        fourcc_to_string(selected_fmt.v4l2),
        selected_fmt.vlc
    ));

    let (mut fmt, parm) = setup_format(obj, dev, selected_fmt.v4l2)?;

    obj.msg_dbg(format!(
        "{} bytes maximum for complete image",
        fmt.pix.sizeimage
    ));

    let mut block_flags: u32 = 0;
    match fmt.pix.field {
        V4L2_FIELD_NONE => {
            obj.msg_dbg("Interlacing setting: progressive");
        }
        V4L2_FIELD_TOP => {
            obj.msg_dbg("Interlacing setting: top field only");
            block_flags = BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;
        }
        V4L2_FIELD_BOTTOM => {
            obj.msg_dbg("Interlacing setting: bottom field only");
            block_flags = BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;
        }
        V4L2_FIELD_INTERLACED => {
            obj.msg_dbg("Interlacing setting: interleaved");
            block_flags = BLOCK_FLAG_TOP_FIELD_FIRST;
        }
        V4L2_FIELD_SEQ_TB => {
            obj.msg_dbg("Interlacing setting: sequential top bottom (TODO)");
        }
        V4L2_FIELD_SEQ_BT => {
            obj.msg_dbg("Interlacing setting: sequential bottom top (TODO)");
        }
        V4L2_FIELD_ALTERNATE => {
            obj.msg_dbg("Interlacing setting: alternate fields (TODO)");
            fmt.pix.height = fmt.pix.height.saturating_mul(2);
        }
        V4L2_FIELD_INTERLACED_TB => {
            obj.msg_dbg("Interlacing setting: interleaved top bottom");
            block_flags = BLOCK_FLAG_TOP_FIELD_FIRST;
        }
        V4L2_FIELD_INTERLACED_BT => {
            obj.msg_dbg("Interlacing setting: interleaved bottom top");
            block_flags = BLOCK_FLAG_BOTTOM_FIELD_FIRST;
        }
        other => {
            obj.msg_warn(format!("Interlacing setting: unknown type ({other})"));
        }
    }

    let mut es_fmt = EsFormat::init(EsCategory::Video, selected_fmt.vlc);
    es_fmt.video.i_chroma = selected_fmt.vlc;
    es_fmt.video.i_visible_width = fmt.pix.width;
    if fmt.pix.bytesperline != 0 && selected_fmt.bpp != 0 {
        es_fmt.video.i_width = fmt.pix.bytesperline / (selected_fmt.bpp as u32);
    } else {
        es_fmt.video.i_width = fmt.pix.width;
    }
    es_fmt.video.i_visible_height = fmt.pix.height;
    es_fmt.video.i_height = fmt.pix.height;
    es_fmt.video.i_frame_rate = parm.capture.timeperframe.denominator;
    es_fmt.video.i_frame_rate_base = parm.capture.timeperframe.numerator;
    let (sar_num, sar_den) = get_ar(dev);
    es_fmt.video.i_sar_num = sar_num;
    es_fmt.video.i_sar_den = sar_den;

    obj.msg_dbg(format!("color primaries: {}", fmt.pix.colorspace));
    match fmt.pix.colorspace {
        V4L2_COLORSPACE_DEFAULT => {}
        V4L2_COLORSPACE_SMPTE170M => {
            es_fmt.video.primaries = VideoColorPrimaries::Bt601_525;
            es_fmt.video.transfer = VideoTransferFunc::Bt709;
            es_fmt.video.space = VideoColorSpace::Bt601;
        }
        V4L2_COLORSPACE_SMPTE240M => {}
        V4L2_COLORSPACE_REC709 => {
            es_fmt.video.primaries = VideoColorPrimaries::Bt709;
            es_fmt.video.transfer = VideoTransferFunc::Bt709;
            es_fmt.video.space = VideoColorSpace::Bt709;
        }
        V4L2_COLORSPACE_470_SYSTEM_M => {
            es_fmt.video.transfer = VideoTransferFunc::Bt709;
            es_fmt.video.space = VideoColorSpace::Bt601;
        }
        V4L2_COLORSPACE_470_SYSTEM_BG => {
            es_fmt.video.primaries = VideoColorPrimaries::Bt601_625;
            es_fmt.video.transfer = VideoTransferFunc::Bt709;
            es_fmt.video.space = VideoColorSpace::Bt601;
        }
        V4L2_COLORSPACE_JPEG => {
            es_fmt.video.primaries = VideoColorPrimaries::SRGB;
            es_fmt.video.transfer = VideoTransferFunc::Srgb;
            es_fmt.video.space = VideoColorSpace::Bt601;
            es_fmt.video.color_range = VideoColorRange::Full;
        }
        V4L2_COLORSPACE_SRGB => {
            es_fmt.video.primaries = VideoColorPrimaries::SRGB;
            es_fmt.video.transfer = VideoTransferFunc::Srgb;
            es_fmt.video.space = VideoColorSpace::Undef;
        }
        V4L2_COLORSPACE_ADOBERGB => {
            es_fmt.video.space = VideoColorSpace::Bt601;
        }
        V4L2_COLORSPACE_BT2020 => {
            es_fmt.video.primaries = VideoColorPrimaries::Bt2020;
            es_fmt.video.transfer = VideoTransferFunc::BT2020;
            es_fmt.video.space = VideoColorSpace::Bt2020;
        }
        V4L2_COLORSPACE_RAW => {
            es_fmt.video.transfer = VideoTransferFunc::Linear;
        }
        V4L2_COLORSPACE_DCI_P3 => {
            es_fmt.video.primaries = VideoColorPrimaries::DciP3;
            es_fmt.video.transfer = VideoTransferFunc::Undef;
            es_fmt.video.space = VideoColorSpace::Bt2020;
        }
        other => {
            obj.msg_warn(format!("unknown color space {other}"));
        }
    }

    obj.msg_dbg(format!("transfer function: {}", fmt.pix.xfer_func));
    match fmt.pix.xfer_func {
        V4L2_XFER_FUNC_DEFAULT => {}
        V4L2_XFER_FUNC_709 => {
            es_fmt.video.transfer = VideoTransferFunc::Bt709;
        }
        V4L2_XFER_FUNC_SRGB => {
            es_fmt.video.transfer = VideoTransferFunc::Srgb;
        }
        V4L2_XFER_FUNC_ADOBERGB
        | V4L2_XFER_FUNC_SMPTE240M
        | V4L2_XFER_FUNC_DCI_P3
        | V4L2_XFER_FUNC_SMPTE2084 => {
            es_fmt.video.transfer = VideoTransferFunc::Undef;
        }
        V4L2_XFER_FUNC_NONE => {
            es_fmt.video.transfer = VideoTransferFunc::Linear;
        }
        other => {
            obj.msg_warn(format!("unknown transfer function {other}"));
        }
    }

    obj.msg_dbg(format!("YCbCr encoding: {}", fmt.pix.ycbcr_enc));
    match fmt.pix.ycbcr_enc {
        V4L2_YCBCR_ENC_DEFAULT => {}
        V4L2_YCBCR_ENC_601 => {
            es_fmt.video.space = VideoColorSpace::Bt601;
        }
        V4L2_YCBCR_ENC_709 => {
            es_fmt.video.space = VideoColorSpace::Bt709;
        }
        V4L2_YCBCR_ENC_XV601 | V4L2_YCBCR_ENC_XV709 | V4L2_YCBCR_ENC_SYCC => {}
        V4L2_YCBCR_ENC_BT2020 => {
            es_fmt.video.space = VideoColorSpace::Bt2020;
        }
        V4L2_YCBCR_ENC_BT2020_CONST_LUM | V4L2_YCBCR_ENC_SMPTE240M => {}
        other => {
            obj.msg_err(format!("unknown YCbCr encoding: {other}"));
        }
    }

    obj.msg_dbg(format!("quantization: {}", fmt.pix.quantization));
    match fmt.pix.quantization {
        V4L2_QUANTIZATION_DEFAULT => {}
        V4L2_QUANTIZATION_FULL_RANGE => {
            es_fmt.video.color_range = VideoColorRange::Full;
        }
        V4L2_QUANTIZATION_LIM_RANGE => {
            es_fmt.video.color_range = VideoColorRange::Limited;
        }
        other => {
            obj.msg_err(format!("unknown quantization: {other}"));
        }
    }

    obj.msg_dbg(format!(
        "added new video ES {} {}x{} ({}x{})",
        es_fmt.i_codec,
        es_fmt.video.i_visible_width,
        es_fmt.video.i_visible_height,
        es_fmt.video.i_width,
        es_fmt.video.i_height
    ));
    obj.msg_dbg(format!(
        " frame rate: {}/{}",
        es_fmt.video.i_frame_rate, es_fmt.video.i_frame_rate_base
    ));
    obj.msg_dbg(format!(
        " aspect ratio: {}/{}",
        es_fmt.video.i_sar_num, es_fmt.video.i_sar_den
    ));

    Ok(VideoSetupResult {
        es_fmt,
        block_size: fmt.pix.sizeimage,
        block_flags,
    })
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct MockV4l2Device {
        inputs: Vec<V4l2Input>,
        formats: Vec<V4l2FmtDesc>,
        sizes: Vec<V4l2FrmSizeEnum>,
        intervals: Vec<V4l2FrmIvalEnum>,
        active_fmt: V4l2Format,
        active_parm: V4l2StreamParm,
        cropcap: V4l2CropCap,
        selected_input: Option<u32>,
        tuner: V4l2Tuner,
        last_freq: Option<V4l2Frequency>,
    }

    impl Default for MockV4l2Device {
        fn default() -> Self {
            Self {
                inputs: vec![V4l2Input {
                    index: 0,
                    name: "Camera 1".to_string(),
                    input_type: V4L2_INPUT_TYPE_CAMERA,
                    audioset: 0,
                    tuner: 0,
                    std: V4L2_STD_UNKNOWN,
                    status: 0,
                    capabilities: 0,
                }],
                formats: vec![
                    V4l2FmtDesc {
                        index: 0,
                        buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                        flags: V4L2_FMT_FLAG_COMPRESSED,
                        description: "Motion-JPEG".to_string(),
                        pixelformat: V4L2_PIX_FMT_MJPEG,
                    },
                    V4l2FmtDesc {
                        index: 1,
                        buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                        flags: 0,
                        description: "YUYV 4:2:2".to_string(),
                        pixelformat: V4L2_PIX_FMT_YUYV,
                    },
                ],
                sizes: vec![
                    V4l2FrmSizeEnum {
                        index: 0,
                        pixel_format: V4L2_PIX_FMT_YUYV,
                        kind: V4l2FrmSizeKind::Discrete(V4l2FrmSizeDiscrete {
                            width: 640,
                            height: 480,
                        }),
                    },
                    V4l2FrmSizeEnum {
                        index: 1,
                        pixel_format: V4L2_PIX_FMT_YUYV,
                        kind: V4l2FrmSizeKind::Discrete(V4l2FrmSizeDiscrete {
                            width: 1920,
                            height: 1080,
                        }),
                    },
                ],
                intervals: vec![
                    V4l2FrmIvalEnum {
                        index: 0,
                        pixel_format: V4L2_PIX_FMT_YUYV,
                        width: 640,
                        height: 480,
                        kind: V4l2FrmIvalKind::Discrete(V4l2Fract {
                            numerator: 1,
                            denominator: 30,
                        }),
                    },
                    V4l2FrmIvalEnum {
                        index: 0,
                        pixel_format: V4L2_PIX_FMT_YUYV,
                        width: 1920,
                        height: 1080,
                        kind: V4l2FrmIvalKind::Discrete(V4l2Fract {
                            numerator: 1,
                            denominator: 30,
                        }),
                    },
                ],
                active_fmt: V4l2Format {
                    buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                    pix: V4l2PixFormat {
                        width: 640,
                        height: 480,
                        pixelformat: V4L2_PIX_FMT_YUYV,
                        field: V4L2_FIELD_INTERLACED_TB,
                        bytesperline: 3840,
                        sizeimage: 4_147_200,
                        colorspace: V4L2_COLORSPACE_REC709,
                        xfer_func: V4L2_XFER_FUNC_DEFAULT,
                        ycbcr_enc: V4L2_YCBCR_ENC_DEFAULT,
                        quantization: V4L2_QUANTIZATION_LIM_RANGE,
                    },
                },
                active_parm: V4l2StreamParm {
                    buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                    capture: V4l2CaptureParm {
                        capability: V4L2_CAP_TIMEPERFRAME,
                        capturemode: 0,
                        timeperframe: V4l2Fract {
                            numerator: 1,
                            denominator: 30,
                        },
                        extendedmode: 0,
                        readbuffers: 4,
                    },
                },
                cropcap: V4l2CropCap {
                    buf_type: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                    bounds: V4l2Rect { left: 0, top: 0, width: 1920, height: 1080 },
                    defrect: V4l2Rect { left: 0, top: 0, width: 1920, height: 1080 },
                    pixelaspect: V4l2Fract {
                        numerator: 1,
                        denominator: 1,
                    },
                },
                selected_input: None,
                tuner: V4l2Tuner::default(),
                last_freq: None,
            }
        }
    }

    impl V4l2Device for MockV4l2Device {
        fn g_std(&mut self) -> VlcResult<V4l2StdId> {
            Ok(V4L2_STD_UNKNOWN)
        }
        fn s_std(&mut self, _std_id: V4l2StdId) -> VlcResult<()> {
            Ok(())
        }
        fn enum_audio(&mut self, index: u32) -> VlcResult<V4l2Audio> {
            Ok(V4l2Audio {
                index,
                name: "Line In".to_string(),
                capability: V4L2_AUDCAP_STEREO,
                mode: 0,
            })
        }
        fn s_audio(&mut self, _index: u32) -> VlcResult<()> {
            Ok(())
        }
        fn g_tuner(&mut self, index: u32) -> VlcResult<V4l2Tuner> {
            if self.tuner.index == index {
                Ok(self.tuner.clone())
            } else {
                Err(VlcError::NotFound("no tuner".into()))
            }
        }
        fn s_tuner(&mut self, tuner: &V4l2Tuner) -> VlcResult<()> {
            self.tuner = tuner.clone();
            Ok(())
        }
        fn s_frequency(&mut self, freq: &V4l2Frequency) -> VlcResult<()> {
            self.last_freq = Some(*freq);
            Ok(())
        }
        fn cropcap(&mut self, _buf_type: u32) -> VlcResult<V4l2CropCap> {
            Ok(self.cropcap)
        }
        fn s_crop(&mut self, _crop: &V4l2Crop) -> VlcResult<()> {
            Ok(())
        }
        fn enum_input(&mut self, index: u32) -> VlcResult<V4l2Input> {
            self.inputs
                .iter()
                .find(|i| i.index == index)
                .cloned()
                .ok_or_else(|| VlcError::InvalidArg("bad input".into()))
        }
        fn s_input(&mut self, index: u32) -> VlcResult<()> {
            self.selected_input = Some(index);
            Ok(())
        }
        fn enum_frameintervals(
            &mut self,
            index: u32,
            pixel_format: u32,
            width: u32,
            height: u32,
        ) -> VlcResult<V4l2FrmIvalEnum> {
            self.intervals
                .iter()
                .find(|e| {
                    e.index == index
                        && e.pixel_format == pixel_format
                        && e.width == width
                        && e.height == height
                })
                .copied()
                .ok_or(VlcError::Eof)
        }
        fn enum_framesizes(
            &mut self,
            index: u32,
            pixel_format: u32,
        ) -> VlcResult<V4l2FrmSizeEnum> {
            self.sizes
                .iter()
                .find(|e| e.index == index && e.pixel_format == pixel_format)
                .copied()
                .ok_or(VlcError::Eof)
        }
        fn enum_fmt(&mut self, index: u32, _buf_type: u32) -> VlcResult<V4l2FmtDesc> {
            self.formats.get(index as usize).cloned().ok_or(VlcError::Eof)
        }
        fn g_fmt(&mut self, _buf_type: u32) -> VlcResult<V4l2Format> {
            Ok(self.active_fmt)
        }
        fn s_fmt(&mut self, fmt: &mut V4l2Format) -> VlcResult<()> {
            self.active_fmt.pix.width = fmt.pix.width;
            self.active_fmt.pix.height = fmt.pix.height;
            self.active_fmt.pix.pixelformat = fmt.pix.pixelformat;
            *fmt = self.active_fmt;
            Ok(())
        }
        fn g_parm(&mut self, _buf_type: u32) -> VlcResult<V4l2StreamParm> {
            Ok(self.active_parm)
        }
        fn s_parm(&mut self, parm: &mut V4l2StreamParm) -> VlcResult<()> {
            self.active_parm.capture.timeperframe = parm.capture.timeperframe;
            *parm = self.active_parm;
            Ok(())
        }
    }

    #[test]
    fn format_table_lookup_and_ranking() {
        let (i420_idx, i420) = vlc_from_v4l2_fourcc(V4L2_PIX_FMT_YUV420).unwrap();
        let (yuyv_idx, yuyv) = vlc_from_v4l2_fourcc(V4L2_PIX_FMT_YUYV).unwrap();
        let (mjpg_idx, mjpg) = vlc_from_v4l2_fourcc(V4L2_PIX_FMT_MJPEG).unwrap();

        assert_eq!(i420.vlc, VLC_CODEC_I420);
        assert_eq!(i420.bpp, 1);
        assert_eq!(yuyv.vlc, VLC_CODEC_YUYV);
        assert_eq!(yuyv.bpp, 2);
        assert_eq!(mjpg.vlc, VLC_CODEC_MJPG);
        assert_eq!(mjpg.bpp, 0);

        assert!(vlc_v4l2_fmt_rank(Some(i420_idx)) < vlc_v4l2_fmt_rank(Some(yuyv_idx)));
        assert!(vlc_v4l2_fmt_rank(Some(yuyv_idx)) < vlc_v4l2_fmt_rank(Some(mjpg_idx)));
        assert_eq!(vlc_v4l2_fmt_rank(None), usize::MAX);
        assert!(vlc_from_v4l2_fourcc(0xDEAD_BEEF).is_none());
    }

    #[test]
    fn fraction_comparison_handles_infinity_and_zero() {
        let fps30 = V4l2Fract { numerator: 1, denominator: 30 };
        let fps60 = V4l2Fract { numerator: 1, denominator: 60 };
        assert!(fcmp(&fps60, &fps30) < 0);
        assert!(fcmp(&fps30, &fps60) > 0);
        assert_eq!(fcmp(&fps30, &fps30), 0);
        assert!(fcmp(&fps30, &V4L2_FRACT_INFINITY) < 0);
        assert!(fcmp(&V4L2_FRACT_ZERO, &V4L2_FRACT_INFINITY) < 0);
    }

    #[test]
    fn setup_video_selects_highest_ranked_format_and_best_resolution() {
        let mut obj = V4l2ObjectContext::new();
        let mut dev = MockV4l2Device::default();

        let res = setup_video(&mut obj, &mut dev, V4L2_CAP_VIDEO_CAPTURE).unwrap();
        assert_eq!(dev.selected_input, Some(0));
        // YUYV has higher rank than MJPEG, and 1920x1080 beats 640x480 at equal 30fps.
        assert_eq!(res.es_fmt.i_codec, VLC_CODEC_YUYV);
        assert_eq!(res.es_fmt.video.i_visible_width, 1920);
        assert_eq!(res.es_fmt.video.i_visible_height, 1080);
        // bytesperline=3840 / bpp=2 => i_width=1920
        assert_eq!(res.es_fmt.video.i_width, 1920);
        assert_eq!(res.es_fmt.video.i_frame_rate, 30);
        assert_eq!(res.es_fmt.video.i_frame_rate_base, 1);
        assert_eq!(res.block_flags, BLOCK_FLAG_TOP_FIELD_FIRST);
        assert_eq!(res.es_fmt.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(res.es_fmt.video.transfer, VideoTransferFunc::Bt709);
        assert_eq!(res.es_fmt.video.space, VideoColorSpace::Bt709);
        assert_eq!(res.es_fmt.video.color_range, VideoColorRange::Limited);
        assert_eq!(res.block_size, 4_147_200);
    }

    #[test]
    fn setup_tuner_falls_back_audio_mode_and_sets_frequency() {
        let mut obj = V4l2ObjectContext::new();
        obj.set_int("v4l2-tuner-audio-mode", V4L2_TUNER_MODE_LANG1 as i64);
        obj.set_int("v4l2-tuner-frequency", 62500);

        let mut dev = MockV4l2Device::default();
        dev.tuner = V4l2Tuner {
            index: 0,
            name: "TV Tuner".to_string(),
            tuner_type: V4L2_TUNER_ANALOG_TV,
            capability: 0, // neither LANG1 nor STEREO supported -> falls back to MONO
            rangelow: 100,
            rangehigh: 2000,
            ..Default::default()
        };

        setup_tuner(&mut obj, &mut dev, 0).unwrap();
        assert_eq!(dev.tuner.audmode, V4L2_TUNER_MODE_MONO);
        assert_eq!(
            dev.last_freq,
            Some(V4l2Frequency {
                tuner: 0,
                freq_type: V4L2_TUNER_ANALOG_TV,
                frequency: 1000,
            })
        );
    }
}
