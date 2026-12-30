//! Pure-Rust port of `videolan/vlc` `modules/codec/rawvideo.c`
//! ("Pseudo raw video decoder" and "Pseudo raw video packetizer").
//!
//! Upstream provenance:
//! - Source: `modules/codec/rawvideo.c` from `videolan/vlc`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module Descriptor Metadata (`vlc_module_begin` / `add_submodule`)
// ---------------------------------------------------------------------------

pub const DECODER_DESCRIPTION: &str = "Pseudo raw video decoder";
pub const DECODER_CAPABILITY: &str = "video decoder";
pub const DECODER_SCORE: i32 = 50;

pub const PACKETIZER_DESCRIPTION: &str = "Pseudo raw video packetizer";
pub const PACKETIZER_CAPABILITY: &str = "video packetizer";
pub const PACKETIZER_SCORE: i32 = 100;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Default fallback frame rate numerator when input frame rate is invalid (25 fps).
pub const DEFAULT_FRAME_RATE_NUM: u32 = 25;
/// Default fallback frame rate denominator when input frame rate is invalid.
pub const DEFAULT_FRAME_RATE_DEN: u32 = 1;

// ---------------------------------------------------------------------------
// Frame / Block Flags (`include/vlc_frame.h`) & Ancillary IDs (`include/vlc_ancillary.h`)
// ---------------------------------------------------------------------------

pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

/// Embedded ICC profile ancillary identifier (`VLC_ANCILLARY_ID('i','C','C','P')`).
pub const VLC_ANCILLARY_ID_ICC: VlcFourcc = VlcFourcc::from_bytes(*b"iCCP");

// ---------------------------------------------------------------------------
// Raw Video Chroma FourCC Constants (`include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YUV2: VlcFourcc = VlcFourcc::from_bytes(*b"yuv2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_Y211: VlcFourcc = VlcFourcc::from_bytes(*b"Y211");
pub const VLC_CODEC_V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RG64");

pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY_10B: VlcFourcc = VlcFourcc::from_bytes(*b"G0FB");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_GREY_12B: VlcFourcc = VlcFourcc::from_bytes(*b"G2FB");
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
pub const VLC_CODEC_GREY_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GRFB");

// ---------------------------------------------------------------------------
// Chroma Description Table (`vlc_chroma_description_t` from `src/misc/fourcc.c`)
// ---------------------------------------------------------------------------

/// Chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromaSubtype {
    Other,
    Yuv444,
    Yuv440,
    Yuv422,
    Yuv420,
    Yuv411,
    Yuv410,
    Yuv211,
    Rgb,
    Grey,
}

/// Horizontal/vertical plane subsampling ratios (`p[i]` in `vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneSubsampling {
    pub w: VlcRational,
    pub h: VlcRational,
}

impl PlaneSubsampling {
    pub const fn new(w_num: u32, w_den: u32, h_num: u32, h_den: u32) -> Self {
        Self {
            w: VlcRational::new(w_num, w_den),
            h: VlcRational::new(h_num, h_den),
        }
    }
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: ChromaSubtype,
    pub plane_count: usize,
    pub p: [PlaneSubsampling; 4],
    pub pixel_size: usize,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

const DEFAULT_PLANE_SUBSAMPLING: PlaneSubsampling = PlaneSubsampling::new(1, 1, 1, 1);

const fn planar_desc(
    fcc: VlcFourcc,
    subtype: ChromaSubtype,
    plane_count: usize,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> ChromaDescription {
    ChromaDescription {
        fcc,
        subtype,
        plane_count,
        p: [
            PlaneSubsampling::new(1, 1, 1, 1),
            PlaneSubsampling::new(1, w_den, 1, h_den),
            PlaneSubsampling::new(1, w_den, 1, h_den),
            PlaneSubsampling::new(1, 1, 1, 1),
        ],
        pixel_size: (bits as usize).div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn semiplanar_desc(
    fcc: VlcFourcc,
    subtype: ChromaSubtype,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> ChromaDescription {
    ChromaDescription {
        fcc,
        subtype,
        plane_count: 2,
        p: [
            PlaneSubsampling::new(1, 1, 1, 1),
            PlaneSubsampling::new(2, w_den, 1, h_den),
            DEFAULT_PLANE_SUBSAMPLING,
            DEFAULT_PLANE_SUBSAMPLING,
        ],
        pixel_size: (bits as usize).div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn packed_desc(
    fcc: VlcFourcc,
    subtype: ChromaSubtype,
    pixel_size: usize,
    pixel_bits: u32,
    color_bits: f32,
) -> ChromaDescription {
    ChromaDescription {
        fcc,
        subtype,
        plane_count: 1,
        p: [
            PlaneSubsampling::new(1, 1, 1, 1),
            DEFAULT_PLANE_SUBSAMPLING,
            DEFAULT_PLANE_SUBSAMPLING,
            DEFAULT_PLANE_SUBSAMPLING,
        ],
        pixel_size,
        pixel_bits,
        color_bits,
    }
}

static CHROMA_DESCRIPTIONS: &[ChromaDescription] = &[
    planar_desc(VLC_CODEC_I411, ChromaSubtype::Yuv411, 3, 4, 1, 8),
    planar_desc(VLC_CODEC_I410, ChromaSubtype::Yuv411, 3, 4, 4, 8),
    planar_desc(VLC_CODEC_I420, ChromaSubtype::Yuv420, 3, 2, 2, 8),
    planar_desc(VLC_CODEC_YV12, ChromaSubtype::Yuv420, 3, 2, 2, 8),
    semiplanar_desc(VLC_CODEC_NV12, ChromaSubtype::Yuv420, 2, 2, 8),
    semiplanar_desc(VLC_CODEC_NV21, ChromaSubtype::Yuv420, 2, 2, 8),
    planar_desc(VLC_CODEC_I422, ChromaSubtype::Yuv422, 3, 2, 1, 8),
    semiplanar_desc(VLC_CODEC_NV16, ChromaSubtype::Yuv422, 2, 1, 8),
    semiplanar_desc(VLC_CODEC_NV61, ChromaSubtype::Yuv422, 2, 1, 8),
    planar_desc(VLC_CODEC_I440, ChromaSubtype::Yuv440, 3, 1, 2, 8),
    planar_desc(VLC_CODEC_I444, ChromaSubtype::Yuv444, 3, 1, 1, 8),
    semiplanar_desc(VLC_CODEC_NV24, ChromaSubtype::Yuv444, 1, 1, 8),
    semiplanar_desc(VLC_CODEC_NV42, ChromaSubtype::Yuv444, 1, 1, 8),
    planar_desc(VLC_CODEC_YUVA, ChromaSubtype::Yuv444, 4, 1, 1, 8),
    planar_desc(VLC_CODEC_YUV420A, ChromaSubtype::Yuv420, 4, 2, 2, 8),
    planar_desc(VLC_CODEC_YUV422A, ChromaSubtype::Yuv422, 4, 2, 1, 8),
    planar_desc(VLC_CODEC_I420_16L, ChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar_desc(VLC_CODEC_I420_16B, ChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar_desc(VLC_CODEC_I420_12L, ChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar_desc(VLC_CODEC_I420_12B, ChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar_desc(VLC_CODEC_I420_10L, ChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar_desc(VLC_CODEC_I420_10B, ChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar_desc(VLC_CODEC_I420_9L, ChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar_desc(VLC_CODEC_I420_9B, ChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar_desc(VLC_CODEC_I422_16L, ChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar_desc(VLC_CODEC_I422_16B, ChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar_desc(VLC_CODEC_I422_12L, ChromaSubtype::Yuv422, 3, 2, 1, 12),
    planar_desc(VLC_CODEC_I422_12B, ChromaSubtype::Yuv422, 3, 2, 1, 12),
    planar_desc(VLC_CODEC_I422_10L, ChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar_desc(VLC_CODEC_I422_10B, ChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar_desc(VLC_CODEC_I422_9L, ChromaSubtype::Yuv422, 3, 2, 1, 9),
    planar_desc(VLC_CODEC_I422_9B, ChromaSubtype::Yuv422, 3, 2, 1, 9),
    planar_desc(VLC_CODEC_I444_16L, ChromaSubtype::Yuv444, 3, 1, 1, 16),
    planar_desc(VLC_CODEC_I444_16B, ChromaSubtype::Yuv444, 3, 1, 1, 16),
    planar_desc(VLC_CODEC_I444_12L, ChromaSubtype::Yuv444, 3, 1, 1, 12),
    planar_desc(VLC_CODEC_I444_12B, ChromaSubtype::Yuv444, 3, 1, 1, 12),
    planar_desc(VLC_CODEC_I444_10L, ChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar_desc(VLC_CODEC_I444_10B, ChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar_desc(VLC_CODEC_I444_9L, ChromaSubtype::Yuv444, 3, 1, 1, 9),
    planar_desc(VLC_CODEC_I444_9B, ChromaSubtype::Yuv444, 3, 1, 1, 9),
    semiplanar_desc(VLC_CODEC_P010, ChromaSubtype::Yuv420, 2, 2, 10),
    semiplanar_desc(VLC_CODEC_P012, ChromaSubtype::Yuv420, 2, 2, 12),
    semiplanar_desc(VLC_CODEC_P016, ChromaSubtype::Yuv420, 2, 2, 16),
    semiplanar_desc(VLC_CODEC_P210, ChromaSubtype::Yuv422, 2, 1, 10),
    semiplanar_desc(VLC_CODEC_P410, ChromaSubtype::Yuv444, 1, 1, 10),
    packed_desc(VLC_CODEC_V308, ChromaSubtype::Yuv444, 1, 24, 8.0),
    packed_desc(VLC_CODEC_YUYV, ChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_desc(VLC_CODEC_YVYU, ChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_desc(VLC_CODEC_UYVY, ChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_desc(VLC_CODEC_VYUY, ChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_desc(VLC_CODEC_YUV2, ChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_desc(VLC_CODEC_RGB233, ChromaSubtype::Rgb, 1, 8, 2.6),
    packed_desc(VLC_CODEC_BGR233, ChromaSubtype::Rgb, 1, 8, 2.6),
    packed_desc(VLC_CODEC_RGB332, ChromaSubtype::Rgb, 1, 8, 2.6),
    packed_desc(VLC_CODEC_YUVP, ChromaSubtype::Other, 1, 8, 0.0),
    packed_desc(VLC_CODEC_RGBP, ChromaSubtype::Other, 1, 8, 0.0),
    packed_desc(VLC_CODEC_GREY, ChromaSubtype::Grey, 1, 8, 8.0),
    packed_desc(VLC_CODEC_GREY_10L, ChromaSubtype::Grey, 2, 10, 10.0),
    packed_desc(VLC_CODEC_GREY_10B, ChromaSubtype::Grey, 2, 10, 10.0),
    packed_desc(VLC_CODEC_GREY_12L, ChromaSubtype::Grey, 2, 12, 12.0),
    packed_desc(VLC_CODEC_GREY_12B, ChromaSubtype::Grey, 2, 12, 12.0),
    packed_desc(VLC_CODEC_GREY_16L, ChromaSubtype::Grey, 2, 16, 16.0),
    packed_desc(VLC_CODEC_GREY_16B, ChromaSubtype::Grey, 2, 16, 16.0),
    packed_desc(VLC_CODEC_RGB555BE, ChromaSubtype::Rgb, 2, 15, 5.0),
    packed_desc(VLC_CODEC_RGB555LE, ChromaSubtype::Rgb, 2, 15, 5.0),
    packed_desc(VLC_CODEC_BGR555LE, ChromaSubtype::Rgb, 2, 15, 5.0),
    packed_desc(VLC_CODEC_BGR555BE, ChromaSubtype::Rgb, 2, 15, 5.0),
    packed_desc(VLC_CODEC_RGB565LE, ChromaSubtype::Rgb, 2, 16, 5.3),
    packed_desc(VLC_CODEC_RGB565BE, ChromaSubtype::Rgb, 2, 16, 5.3),
    packed_desc(VLC_CODEC_BGR565LE, ChromaSubtype::Rgb, 2, 16, 5.3),
    packed_desc(VLC_CODEC_BGR565BE, ChromaSubtype::Rgb, 2, 16, 5.3),
    packed_desc(VLC_CODEC_RGB24, ChromaSubtype::Rgb, 3, 24, 8.0),
    packed_desc(VLC_CODEC_BGR24, ChromaSubtype::Rgb, 3, 24, 8.0),
    packed_desc(VLC_CODEC_RGBX, ChromaSubtype::Rgb, 4, 24, 8.0),
    packed_desc(VLC_CODEC_XRGB, ChromaSubtype::Rgb, 4, 24, 8.0),
    packed_desc(VLC_CODEC_BGRX, ChromaSubtype::Rgb, 4, 24, 8.0),
    packed_desc(VLC_CODEC_XBGR, ChromaSubtype::Rgb, 4, 24, 8.0),
    packed_desc(VLC_CODEC_RGBA, ChromaSubtype::Rgb, 4, 32, 8.0),
    packed_desc(VLC_CODEC_ARGB, ChromaSubtype::Rgb, 4, 32, 8.0),
    packed_desc(VLC_CODEC_BGRA, ChromaSubtype::Rgb, 4, 32, 8.0),
    packed_desc(VLC_CODEC_ABGR, ChromaSubtype::Rgb, 4, 32, 8.0),
    packed_desc(VLC_CODEC_RGBA64, ChromaSubtype::Rgb, 8, 64, 16.0),
    packed_desc(VLC_CODEC_VUYA, ChromaSubtype::Yuv444, 4, 32, 8.0),
    packed_desc(VLC_CODEC_VUYX, ChromaSubtype::Yuv444, 4, 32, 8.0),
    packed_desc(VLC_CODEC_Y210, ChromaSubtype::Yuv422, 4, 32, 10.0),
    packed_desc(VLC_CODEC_Y212, ChromaSubtype::Yuv422, 4, 32, 12.0),
    packed_desc(VLC_CODEC_Y410, ChromaSubtype::Yuv444, 4, 32, 10.0),
    packed_desc(VLC_CODEC_Y412, ChromaSubtype::Yuv444, 8, 64, 12.0),
    ChromaDescription {
        fcc: VLC_CODEC_Y211,
        subtype: ChromaSubtype::Yuv211,
        plane_count: 1,
        p: [
            PlaneSubsampling::new(1, 4, 1, 1),
            DEFAULT_PLANE_SUBSAMPLING,
            DEFAULT_PLANE_SUBSAMPLING,
            DEFAULT_PLANE_SUBSAMPLING,
        ],
        pixel_size: 4,
        pixel_bits: 32,
        color_bits: 8.0,
    },
];

/// Looks up the `ChromaDescription` for a given chroma `VlcFourcc` (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<&'static ChromaDescription> {
    CHROMA_DESCRIPTIONS.iter().find(|d| d.fcc == fourcc)
}

// ---------------------------------------------------------------------------
// Error-Free Timestamp State (`date_t` from `include/vlc_tick.h` & `src/misc/mtime.c`)
// ---------------------------------------------------------------------------

/// Timestamps without long-term rounding errors (`date_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    /// Initializes a `Date` (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Changes the rate of a `Date` while rescaling the remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            let scaled = (self.remainder as u64)
                .saturating_mul(divider_num as u64)
                / (self.divider_num as u64);
            self.remainder = scaled as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the exact timestamp and resets the Bresenham remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `count` samples using Bresenham remainder tracking (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as VlcTick;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        self.remainder = self.remainder.saturating_add(rem);

        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }

        self.date
    }

    /// Moves the timestamp backward by `count` samples (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as VlcTick;
        let rem_adjust = (dividend % div) as u32;

        self.date = self.date.saturating_sub(quot);
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder = self.remainder.saturating_add(self.divider_num) - rem_adjust;
        } else {
            self.remainder -= rem_adjust;
        }

        self.date
    }
}

// ---------------------------------------------------------------------------
// Video Format, Ancillary, Picture & Block Abstractions
// ---------------------------------------------------------------------------

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Creates a new video `EsFormat` (`es_format_Init(&fmt, VIDEO_ES, codec)`).
    pub const fn new_video(codec: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            cat: EsCategory::Video,
            codec,
            video: VideoFormat {
                chroma: codec,
                width,
                height,
                x_offset: 0,
                y_offset: 0,
                visible_width: width,
                visible_height: height,
                frame_rate: 0,
                frame_rate_base: 0,
            },
        }
    }
}

/// Ancillary payload attachable to frames and pictures (`struct vlc_ancillary`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Ancillary {
    pub id: VlcFourcc,
    pub data: Vec<u8>,
}

impl Ancillary {
    pub fn new(id: VlcFourcc, data: Vec<u8>) -> Self {
        Self { id, data }
    }
}

/// Input frame / block paired with optional attached ancillaries (`vlc_frame_t` / `block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct RawBlock {
    pub frame: VlcFrame,
    pub ancillaries: Vec<Ancillary>,
}

impl RawBlock {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            frame: VlcFrame::new(data),
            ancillaries: Vec::new(),
        }
    }

    pub fn from_frame(frame: VlcFrame) -> Self {
        Self {
            frame,
            ancillaries: Vec::new(),
        }
    }

    pub fn attach_ancillary(&mut self, ancillary: Ancillary) {
        self.ancillaries.push(ancillary);
    }

    /// Retrieves an ancillary matching `id` (`vlc_frame_GetAncillary`).
    pub fn get_ancillary(&self, id: VlcFourcc) -> Option<&Ancillary> {
        self.ancillaries.iter().find(|a| a.id == id)
    }
}

/// Planar graphic buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `pitch * lines` bytes.
    pub fn new(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub ancillaries: Vec<Ancillary>,
}

impl Picture {
    /// Allocates a picture matching `format` and its `ChromaDescription`.
    pub fn new_from_chroma(format: VideoFormat, desc: &ChromaDescription) -> VlcResult<Self> {
        let count = desc.plane_count.min(PICTURE_PLANE_MAX);
        let mut planes = Vec::with_capacity(count);
        for p in desc.p.iter().take(count) {
            let w_den = p.w.den as usize;
            let h_den = p.h.den as usize;
            if w_den == 0 || h_den == 0 {
                return Err(VlcError::InvalidArg(
                    "chroma plane subsampling denominator cannot be zero".to_owned(),
                ));
            }
            let pitch = (format.width as usize)
                .div_ceil(w_den)
                .saturating_mul(p.w.num as usize)
                .saturating_mul(desc.pixel_size);
            let lines = (format.height as usize)
                .div_ceil(h_den)
                .saturating_mul(p.h.num as usize);
            let visible_pitch = (format.visible_width as usize)
                .div_ceil(w_den)
                .saturating_mul(p.w.num as usize)
                .saturating_mul(desc.pixel_size);
            let visible_lines = (format.visible_height as usize)
                .div_ceil(h_den)
                .saturating_mul(p.h.num as usize);
            planes.push(Plane::new(
                lines,
                pitch,
                desc.pixel_size,
                visible_lines,
                visible_pitch,
            ));
        }

        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
            ancillaries: Vec::new(),
        })
    }

    /// Attaches an ancillary payload (`picture_AttachAncillary`).
    pub fn attach_ancillary(&mut self, ancillary: Ancillary) {
        self.ancillaries.push(ancillary);
    }

    /// Retrieves an ancillary matching `id`.
    pub fn get_ancillary(&self, id: VlcFourcc) -> Option<&Ancillary> {
        self.ancillaries.iter().find(|a| a.id == id)
    }
}

// ---------------------------------------------------------------------------
// Decoder / Packetizer State (`decoder_sys_t` & `rawvideo.c` callbacks)
// ---------------------------------------------------------------------------

/// Operating role of a `RawVideoCodec` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RawVideoMode {
    Decoder,
    Packetizer,
}

/// Raw video decoder descriptor (`decoder_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderSys {
    /// Expected input frame byte size (`size`).
    pub size: usize,
    /// Input plane strides in bytes (`pitches`).
    pub pitches: [usize; PICTURE_PLANE_MAX],
    /// Input plane line counts (`lines`).
    pub lines: [usize; PICTURE_PLANE_MAX],
    /// Running PTS clock (`pts`).
    pub pts: Date,
}

/// Pure-Rust port of VLC's `rawvideo` decoder and packetizer module.
#[derive(Debug, Clone, PartialEq)]
pub struct RawVideoCodec {
    pub mode: RawVideoMode,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: DecoderSys,
    pub plane_count: usize,
    /// Non-fatal diagnostic recorded when frame rate defaults to 25/1.
    pub warning: Option<String>,
}

impl RawVideoCodec {
    /// Opens the module in decoder mode (`OpenDecoder`).
    pub fn open_decoder(fmt_in: &EsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, RawVideoMode::Decoder)
    }

    /// Opens the module in packetizer mode (`OpenPacketizer`).
    pub fn open_packetizer(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.cat != EsCategory::Video {
            return Err(VlcError::Unsupported(
                "rawvideo packetizer requires VIDEO_ES input".to_owned(),
            ));
        }
        Self::open_common(fmt_in, RawVideoMode::Packetizer)
    }

    /// Common initialization for decoder and packetizer (`OpenCommon`).
    pub fn open_common(fmt_in: &EsFormat, mode: RawVideoMode) -> VlcResult<Self> {
        let dsc = vlc_fourcc_get_chroma_description(fmt_in.codec).ok_or_else(|| {
            VlcError::Generic(format!("unsupported rawvideo chroma {}", fmt_in.codec))
        })?;
        if dsc.plane_count == 0 {
            return Err(VlcError::Generic(format!(
                "opaque/zero-plane chroma {} is not supported",
                fmt_in.codec
            )));
        }

        if fmt_in.video.width == 0 || fmt_in.video.height == 0 {
            return Err(VlcError::Generic(format!(
                "invalid display size {}x{}",
                fmt_in.video.width, fmt_in.video.height
            )));
        }

        let mut fmt_out = *fmt_in;
        if fmt_out.video.visible_width == 0 {
            fmt_out.video.visible_width =
                fmt_out.video.width.saturating_sub(fmt_out.video.x_offset);
        }
        if fmt_out.video.visible_height == 0 {
            fmt_out.video.visible_height =
                fmt_out.video.height.saturating_sub(fmt_out.video.y_offset);
        }

        if fmt_in.codec == VLC_CODEC_YUV2 {
            fmt_out.video.chroma = VLC_CODEC_YUYV;
            fmt_out.codec = VLC_CODEC_YUYV;
        }

        let (pts, warning) =
            if fmt_out.video.frame_rate == 0 || fmt_out.video.frame_rate_base == 0 {
                (
                    Date::init(DEFAULT_FRAME_RATE_NUM, DEFAULT_FRAME_RATE_DEN),
                    Some(format!(
                        "invalid frame rate {}/{}, using 25 fps instead",
                        fmt_out.video.frame_rate, fmt_out.video.frame_rate_base
                    )),
                )
            } else {
                (
                    Date::init(fmt_out.video.frame_rate, fmt_out.video.frame_rate_base),
                    None,
                )
            };

        let mut pitches = [0usize; PICTURE_PLANE_MAX];
        let mut lines = [0usize; PICTURE_PLANE_MAX];
        let mut size = 0usize;

        let plane_count = dsc.plane_count.min(PICTURE_PLANE_MAX);
        for i in 0..plane_count {
            let w_den = dsc.p[i].w.den as usize;
            let h_den = dsc.p[i].h.den as usize;
            if w_den == 0 || h_den == 0 {
                return Err(VlcError::Generic(
                    "invalid chroma plane subsampling denominator".to_owned(),
                ));
            }
            let pitch = (fmt_in.video.width as usize)
                .checked_add(w_den - 1)
                .ok_or(VlcError::NoMem)?
                / w_den;
            let pitch = pitch
                .checked_mul(dsc.p[i].w.num as usize)
                .and_then(|v| v.checked_mul(dsc.pixel_size))
                .ok_or(VlcError::NoMem)?;
            let plane_lines = (fmt_in.video.height as usize)
                .checked_add(h_den - 1)
                .ok_or(VlcError::NoMem)?
                / h_den;
            let plane_lines = plane_lines
                .checked_mul(dsc.p[i].h.num as usize)
                .ok_or(VlcError::NoMem)?;

            pitches[i] = pitch;
            lines[i] = plane_lines;
            let plane_bytes = pitch.checked_mul(plane_lines).ok_or(VlcError::NoMem)?;
            size = size.checked_add(plane_bytes).ok_or(VlcError::NoMem)?;
        }

        Ok(Self {
            mode,
            fmt_in: *fmt_in,
            fmt_out,
            sys: DecoderSys {
                size,
                pitches,
                lines,
                pts,
            },
            plane_count,
            warning,
        })
    }

    /// Resets the internal timestamp clock (`Flush`).
    pub fn flush(&mut self) {
        self.sys.pts.set(VLC_TICK_INVALID);
    }

    /// Validates, timestamps, and advances PTS for a single complete raw video block (`DecodeBlock`).
    pub fn decode_block(&mut self, mut block: RawBlock) -> Option<RawBlock> {
        if (block.frame.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.sys.pts.set(block.frame.dts);
            if (block.frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return None;
            }
        }

        if block.frame.pts == VLC_TICK_INVALID
            && block.frame.dts == VLC_TICK_INVALID
            && self.sys.pts.get() == VLC_TICK_INVALID
        {
            // We've just started the stream, wait for the first PTS.
            return None;
        }

        // Date management: if there is a pts available, use that.
        if block.frame.pts != VLC_TICK_INVALID {
            self.sys.pts.set(block.frame.pts);
        } else {
            if block.frame.dts != VLC_TICK_INVALID {
                self.sys.pts.set(block.frame.dts);
            }
            block.frame.pts = self.sys.pts.get();
        }

        if block.frame.data.len() < self.sys.size {
            return None;
        }

        // Date management: 1 frame per packet.
        self.sys.pts.increment(1);

        Some(block)
    }

    /// Copies plane pixels from `block` into `pic`, handling `YUV2` -> `YUYV` chroma sign conversion (`FillPicture`).
    pub fn fill_picture(&self, block: &RawBlock, pic: &mut Picture) {
        let src = &block.frame.data;
        let mut src_offset = 0usize;
        let is_yuv2 = self.fmt_in.codec == VLC_CODEC_YUV2;

        for (i, plane) in pic.planes.iter_mut().enumerate().take(self.plane_count) {
            let sys_lines = self.sys.lines[i];
            let sys_pitch = self.sys.pitches[i];
            let visible_lines = plane.visible_lines.min(sys_lines).min(plane.lines);
            let visible_pitch = plane.visible_pitch.min(sys_pitch).min(plane.pitch);

            for line in 0..visible_lines {
                let dst_start = line * plane.pitch;
                let src_end = src_offset + visible_pitch;
                if src_end > src.len() || dst_start + visible_pitch > plane.pixels.len() {
                    break;
                }
                let dst_row = &mut plane.pixels[dst_start..dst_start + visible_pitch];
                dst_row.copy_from_slice(&src[src_offset..src_end]);

                // Fix chroma sign for signed `yuv2` -> unsigned `YUY2` (`YUYV`):
                // every odd byte in the packed 4:2:2 macropixel is a chroma sample.
                // Bounded to `visible_pitch` so safe Rust never reads/writes past the line.
                if is_yuv2 {
                    for b in dst_row.iter_mut().skip(1).step_by(2) {
                        *b ^= 0x80;
                    }
                }

                src_offset += sys_pitch;
            }

            let skipped_lines = sys_lines.saturating_sub(visible_lines);
            src_offset = src_offset.saturating_add(sys_pitch.saturating_mul(skipped_lines));
        }
    }

    /// Decodes a video frame into a `Picture` (`DecodeFrame`).
    ///
    /// Passing `None` represents a drain call (no-op, returns `Ok(None)`).
    pub fn decode_frame(&mut self, block: Option<RawBlock>) -> VlcResult<Option<Picture>> {
        let Some(block) = block else {
            return Ok(None);
        };

        let Some(block) = self.decode_block(block) else {
            return Ok(None);
        };

        let dsc = vlc_fourcc_get_chroma_description(self.fmt_out.codec).ok_or_else(|| {
            VlcError::Generic(format!("missing chroma description for {}", self.fmt_out.codec))
        })?;
        let mut pic = Picture::new_from_chroma(self.fmt_out.video, dsc)?;

        if let Some(icc) = block.get_ancillary(VLC_ANCILLARY_ID_ICC) {
            pic.attach_ancillary(icc.clone());
        }

        self.fill_picture(&block, &mut pic);
        pic.date = block.frame.pts;

        if (block.frame.flags & BLOCK_FLAG_INTERLACED_MASK) != 0 {
            pic.progressive = false;
            pic.nb_fields = if (block.frame.flags & BLOCK_FLAG_SINGLE_FIELD) != 0 {
                1
            } else {
                2
            };
            pic.top_field_first = (block.frame.flags & BLOCK_FLAG_TOP_FIELD_FIRST) != 0;
        } else {
            pic.progressive = true;
        }

        Ok(Some(pic))
    }

    /// Packetizes a video frame for stream output (`SendFrame`).
    ///
    /// Passing `None` represents a drain call (no-op, returns `None`).
    pub fn send_frame(&mut self, block: Option<RawBlock>) -> Option<RawBlock> {
        let block = block?;
        let mut out = self.decode_block(block)?;
        out.frame.dts = out.frame.pts;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_common_calculates_i420_planes_and_default_fps() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_I420, 4, 4);
        fmt.video.visible_width = 0;
        fmt.video.visible_height = 0;

        let dec = RawVideoCodec::open_decoder(&fmt).expect("I420 decoder should open");
        assert_eq!(dec.plane_count, 3);
        assert_eq!(dec.sys.pitches[..3], [4, 2, 2]);
        assert_eq!(dec.sys.lines[..3], [4, 2, 2]);
        // 4*4 + 2*2 + 2*2 = 24 bytes
        assert_eq!(dec.sys.size, 24);
        assert_eq!(dec.fmt_out.video.visible_width, 4);
        assert_eq!(dec.fmt_out.video.visible_height, 4);
        assert_eq!(dec.sys.pts.divider_num, DEFAULT_FRAME_RATE_NUM);
        assert_eq!(dec.sys.pts.divider_den, DEFAULT_FRAME_RATE_DEN);
        assert!(dec.warning.is_some());

        let mut non_video = fmt;
        non_video.cat = EsCategory::Audio;
        assert!(matches!(
            RawVideoCodec::open_packetizer(&non_video),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn decode_block_pts_interpolation_discontinuity_and_size_checks() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_GREY, 4, 2);
        fmt.video.frame_rate = 25;
        fmt.video.frame_rate_base = 1;

        let mut pkt = RawVideoCodec::open_packetizer(&fmt).expect("GREY packetizer should open");
        assert_eq!(pkt.sys.size, 8);

        // Initial packet without PTS/DTS must be dropped while waiting for first PTS.
        let no_ts = RawBlock::new(vec![0u8; 8]);
        assert!(pkt.send_frame(Some(no_ts)).is_none());

        // First packet with PTS = 1_000_000 advances internal PTS by 1 frame (40_000 us at 25 fps).
        let mut first = RawBlock::new(vec![1u8; 8]);
        first.frame.pts = 1_000_000;
        let out1 = pkt.send_frame(Some(first)).expect("first frame should pass");
        assert_eq!(out1.frame.pts, 1_000_000);
        assert_eq!(out1.frame.dts, 1_000_000);

        // Second packet without PTS/DTS receives interpolated PTS = 1_040_000.
        let second = RawBlock::new(vec![2u8; 8]);
        let out2 = pkt.send_frame(Some(second)).expect("second frame should interpolate PTS");
        assert_eq!(out2.frame.pts, 1_040_000);
        assert_eq!(out2.frame.dts, 1_040_000);

        // Corrupted frame resets clock to its DTS and is dropped.
        let mut corrupted = RawBlock::new(vec![3u8; 8]);
        corrupted.frame.flags = BLOCK_FLAG_CORRUPTED;
        corrupted.frame.dts = 5_000_000;
        assert!(pkt.send_frame(Some(corrupted)).is_none());
        assert_eq!(pkt.sys.pts.get(), 5_000_000);

        // Undersized frame is rejected.
        let mut short = RawBlock::new(vec![4u8; 7]);
        short.frame.pts = 5_040_000;
        assert!(pkt.send_frame(Some(short)).is_none());
    }

    #[test]
    fn decode_frame_yuv2_chroma_sign_icc_and_interlacing() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_YUV2, 2, 2);
        fmt.video.frame_rate = 30;
        fmt.video.frame_rate_base = 1;

        let mut dec = RawVideoCodec::open_decoder(&fmt).expect("YUV2 decoder should open");
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_YUYV);
        assert_eq!(dec.fmt_out.video.chroma, VLC_CODEC_YUYV);
        assert_eq!(dec.sys.size, 8);

        // 2x2 YUY2/YUV2: 2 lines of 4 bytes [Y0, U, Y1, V]
        let mut block = RawBlock::new(vec![
            0x10, 0x00, 0x20, 0xFF, // line 0
            0x30, 0x80, 0x40, 0x7F, // line 1
        ]);
        block.frame.pts = 2_000_000;
        block.frame.flags = BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;
        block.attach_ancillary(Ancillary::new(VLC_ANCILLARY_ID_ICC, vec![0xAA, 0xBB]));

        let pic = dec
            .decode_frame(Some(block))
            .expect("decode_frame should succeed")
            .expect("picture should be emitted");

        assert_eq!(pic.date, 2_000_000);
        assert!(!pic.progressive);
        assert!(pic.top_field_first);
        assert_eq!(pic.nb_fields, 1);
        assert_eq!(
            pic.get_ancillary(VLC_ANCILLARY_ID_ICC).map(|a| a.data.as_slice()),
            Some(&[0xAA, 0xBB][..])
        );
        // Odd bytes (chroma) are XORed with 0x80; even bytes (luma) are unchanged.
        assert_eq!(
            pic.planes[0].pixels,
            vec![0x10, 0x80, 0x20, 0x7F, 0x30, 0x00, 0x40, 0xFF]
        );
    }

    #[test]
    fn flush_and_drain_behave_like_upstream() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_RGBA, 2, 2);
        fmt.video.frame_rate = 60;
        fmt.video.frame_rate_base = 1;

        let mut dec = RawVideoCodec::open_decoder(&fmt).expect("RGBA decoder should open");
        assert_eq!(dec.sys.size, 16);

        let mut frame = RawBlock::new(vec![0x55u8; 16]);
        frame.frame.pts = 100;
        assert!(dec.decode_frame(Some(frame)).unwrap().is_some());
        assert_ne!(dec.sys.pts.get(), VLC_TICK_INVALID);

        // Drain returns None without error.
        assert!(dec.decode_frame(None).unwrap().is_none());
        assert!(dec.send_frame(None).is_none());

        // Flush invalidates PTS clock.
        dec.flush();
        assert_eq!(dec.sys.pts.get(), VLC_TICK_INVALID);
    }
}
