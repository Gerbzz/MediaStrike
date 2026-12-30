//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/chroma.h`.
//!
//! Copyright (C) 2001-2008 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!          Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Declares the VLC chroma <-> libavutil `AVPixelFormat` mapping contract
//! (`VlcChromaFfmpeg`, `AvPixelFormat`, `VideoColorRange`, `VideoFormat`),
//! together with the table lookup and conversion helpers
//! (`get_vlc_chroma_ffmpeg_table`, `find_ffmpeg_chroma`, `get_vlc_chroma`).

use crate::prelude::*;

/// Video color range (`video_color_range_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

/// Subset of `libavutil` pixel formats (`enum AVPixelFormat`) mapped by VLC's
/// `avcodec` chroma bridge.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Yuv444p,
    Yuvj444p,
    Yuv440p,
    Yuvj440p,
    Yuv422p,
    Yuvj422p,
    Yuv420p,
    Yuvj420p,
    Yuv411p,
    Yuvj411p,
    Yuv410p,
    Nv12,
    Nv21,
    Nv16,
    Nv24,
    Nv42,
    Yuv420p9le,
    Yuv420p9be,
    Yuv420p10le,
    Yuv420p10be,
    Yuv420p12le,
    Yuv420p12be,
    Yuv420p16le,
    Yuv420p16be,
    P010le,
    P016le,
    Yuv422p9le,
    Yuv422p9be,
    Yuv422p10le,
    Yuv422p10be,
    Yuv422p12le,
    Yuv422p12be,
    Yuv422p16le,
    Yuv422p16be,
    Yuva420p,
    Yuva422p,
    Yuva444p,
    Yuva444p10le,
    Yuva444p10be,
    Yuva444p12le,
    Yuva444p12be,
    Yuv444p9le,
    Yuv444p9be,
    Yuv444p10le,
    Yuv444p10be,
    Yuv444p12le,
    Yuv444p12be,
    Yuv444p16le,
    Yuv444p16be,
    Yuyv422,
    Uyvy422,
    Yvyu422,
    Vuyx,
    Y210le,
    Y212le,
    Xv30le,
    Xv36le,
    Rgb8,
    Bgr8,
    Rgb565be,
    Rgb565le,
    Bgr565be,
    Bgr565le,
    Rgb555be,
    Rgb555le,
    Bgr555be,
    Bgr555le,
    Rgb24,
    Bgr24,
    Rgb0,
    ZeroRgb,
    Bgr0,
    ZeroBgr,
    Rgba,
    Argb,
    Bgra,
    Abgr,
    Rgba64be,
    Rgba64le,
    X2bgr10,
    Gray8,
    Gray10le,
    Gray10be,
    Gray12le,
    Gray12be,
    Gray16le,
    Gray16be,
    Pal8,
    Gbrp,
    Gbrp9le,
    Gbrp9be,
    Gbrp10le,
    Gbrp10be,
    Gbrp12le,
    Gbrp12be,
    Gbrp14le,
    Gbrp14be,
    Gbrp16le,
    Gbrp16be,
    Gbrap,
    Gbrap10le,
    Gbrap10be,
    Gbrap12le,
    Gbrap12be,
    Gbrap16le,
    Gbrap16be,
    Xyz12le,
    Xyz12be,
}

/// Mapping entry pairing a VLC chroma fourcc with a `libavutil` pixel format
/// and optional implied color range (`struct vlc_chroma_ffmpeg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcChromaFfmpeg {
    pub i_chroma: VlcFourcc,
    pub i_chroma_id: AvPixelFormat,
    pub range: VideoColorRange,
}

impl VlcChromaFfmpeg {
    pub const fn new(
        i_chroma: VlcFourcc,
        i_chroma_id: AvPixelFormat,
        range: VideoColorRange,
    ) -> Self {
        Self {
            i_chroma,
            i_chroma_id,
            range,
        }
    }
}

/// Video format fields updated by `get_vlc_chroma` (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub color_range: VideoColorRange,
}

impl VideoFormat {
    pub const fn new(i_chroma: VlcFourcc, color_range: VideoColorRange) -> Self {
        Self {
            i_chroma,
            color_range,
        }
    }
}

// Planar YUV fourccs (`include/vlc_fourcc.h`)
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");

pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");

pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");

pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

// Packed YUV fourccs
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");

// Packed RGB / Grey / Palettized / Planar GBR / XYZ fourccs
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");

pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY_10B: VlcFourcc = VlcFourcc::from_bytes(*b"G0FB");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_GREY_12B: VlcFourcc = VlcFourcc::from_bytes(*b"G2FB");
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
pub const VLC_CODEC_GREY_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GRFB");

pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");

pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_9L: VlcFourcc = VlcFourcc::from_bytes(*b"GB9L");
pub const VLC_CODEC_GBR_PLANAR_9B: VlcFourcc = VlcFourcc::from_bytes(*b"GB9B");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GBAB");
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBBL");
pub const VLC_CODEC_GBR_PLANAR_12B: VlcFourcc = VlcFourcc::from_bytes(*b"GBBB");
pub const VLC_CODEC_GBR_PLANAR_14L: VlcFourcc = VlcFourcc::from_bytes(*b"GBDL");
pub const VLC_CODEC_GBR_PLANAR_14B: VlcFourcc = VlcFourcc::from_bytes(*b"GBDB");
pub const VLC_CODEC_GBR_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBFL");
pub const VLC_CODEC_GBR_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBFB");
pub const VLC_CODEC_GBRA_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GB08");
pub const VLC_CODEC_GBRA_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GB0L");
pub const VLC_CODEC_GBRA_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GB0B");
pub const VLC_CODEC_GBRA_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBCL");
pub const VLC_CODEC_GBRA_PLANAR_12B: VlcFourcc = VlcFourcc::from_bytes(*b"GBCB");
pub const VLC_CODEC_GBRA_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBEL");
pub const VLC_CODEC_GBRA_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBEB");

pub const VLC_CODEC_XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
pub const VLC_CODEC_XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");

#[cfg(target_endian = "big")]
const RGBA64_AV_FMT: AvPixelFormat = AvPixelFormat::Rgba64be;
#[cfg(not(target_endian = "big"))]
const RGBA64_AV_FMT: AvPixelFormat = AvPixelFormat::Rgba64le;

/// Static VLC <-> `libavutil` chroma lookup table.
pub const CHROMA_TABLE: &[VlcChromaFfmpeg] = &[
    // Planar YUV formats
    VlcChromaFfmpeg::new(VLC_CODEC_I444, AvPixelFormat::Yuv444p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444, AvPixelFormat::Yuvj444p, VideoColorRange::Full),
    VlcChromaFfmpeg::new(VLC_CODEC_I440, AvPixelFormat::Yuv440p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I440, AvPixelFormat::Yuvj440p, VideoColorRange::Full),
    VlcChromaFfmpeg::new(VLC_CODEC_I422, AvPixelFormat::Yuv422p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422, AvPixelFormat::Yuvj422p, VideoColorRange::Full),
    VlcChromaFfmpeg::new(VLC_CODEC_I420, AvPixelFormat::Yuv420p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_YV12, AvPixelFormat::Yuv420p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420, AvPixelFormat::Yuvj420p, VideoColorRange::Full),
    VlcChromaFfmpeg::new(VLC_CODEC_I411, AvPixelFormat::Yuv411p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I411, AvPixelFormat::Yuvj411p, VideoColorRange::Full),
    VlcChromaFfmpeg::new(VLC_CODEC_I410, AvPixelFormat::Yuv410p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_NV12, AvPixelFormat::Nv12, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_NV21, AvPixelFormat::Nv21, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_NV16, AvPixelFormat::Nv16, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_NV24, AvPixelFormat::Nv24, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_NV42, AvPixelFormat::Nv42, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_9L, AvPixelFormat::Yuv420p9le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_9B, AvPixelFormat::Yuv420p9be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_10L, AvPixelFormat::Yuv420p10le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_10B, AvPixelFormat::Yuv420p10be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_12L, AvPixelFormat::Yuv420p12le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_12B, AvPixelFormat::Yuv420p12be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_16L, AvPixelFormat::Yuv420p16le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_16B, AvPixelFormat::Yuv420p16be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_P010, AvPixelFormat::P010le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_P016, AvPixelFormat::P016le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_9L, AvPixelFormat::Yuv422p9le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_9B, AvPixelFormat::Yuv422p9be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_10L, AvPixelFormat::Yuv422p10le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_10B, AvPixelFormat::Yuv422p10be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_16L, AvPixelFormat::Yuv422p16le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_16B, AvPixelFormat::Yuv422p16be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_12L, AvPixelFormat::Yuv422p12le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_12B, AvPixelFormat::Yuv422p12be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_YUV420A, AvPixelFormat::Yuva420p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_YUV422A, AvPixelFormat::Yuva422p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA, AvPixelFormat::Yuva444p, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(
        VLC_CODEC_YUVA_444_10L,
        AvPixelFormat::Yuva444p10le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_YUVA_444_10B,
        AvPixelFormat::Yuva444p10be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_YUVA_444_12L,
        AvPixelFormat::Yuva444p12le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_YUVA_444_12B,
        AvPixelFormat::Yuva444p12be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_9L, AvPixelFormat::Yuv444p9le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_9B, AvPixelFormat::Yuv444p9be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_10L, AvPixelFormat::Yuv444p10le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_10B, AvPixelFormat::Yuv444p10be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_12L, AvPixelFormat::Yuv444p12le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_12B, AvPixelFormat::Yuv444p12be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_16L, AvPixelFormat::Yuv444p16le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_16B, AvPixelFormat::Yuv444p16be, VideoColorRange::Undef),
    // Packed YUV formats
    VlcChromaFfmpeg::new(VLC_CODEC_YUYV, AvPixelFormat::Yuyv422, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_UYVY, AvPixelFormat::Uyvy422, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_YVYU, AvPixelFormat::Yvyu422, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_VUYA, AvPixelFormat::Vuyx, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_VUYX, AvPixelFormat::Vuyx, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_Y210, AvPixelFormat::Y210le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_Y212, AvPixelFormat::Y212le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_Y410, AvPixelFormat::Xv30le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_Y412, AvPixelFormat::Xv36le, VideoColorRange::Undef),
    // Packed RGB formats
    VlcChromaFfmpeg::new(VLC_CODEC_RGB332, AvPixelFormat::Rgb8, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR233, AvPixelFormat::Bgr8, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB565BE, AvPixelFormat::Rgb565be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB565LE, AvPixelFormat::Rgb565le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR565BE, AvPixelFormat::Bgr565be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR565LE, AvPixelFormat::Bgr565le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB555BE, AvPixelFormat::Rgb555be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB555LE, AvPixelFormat::Rgb555le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR555BE, AvPixelFormat::Bgr555be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR555LE, AvPixelFormat::Bgr555le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB24, AvPixelFormat::Rgb24, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR24, AvPixelFormat::Bgr24, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBX, AvPixelFormat::Rgb0, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_XRGB, AvPixelFormat::ZeroRgb, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGRX, AvPixelFormat::Bgr0, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_XBGR, AvPixelFormat::ZeroBgr, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA, AvPixelFormat::Rgba, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_ARGB, AvPixelFormat::Argb, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_BGRA, AvPixelFormat::Bgra, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_ABGR, AvPixelFormat::Abgr, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA64, RGBA64_AV_FMT, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA10LE, AvPixelFormat::X2bgr10, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY, AvPixelFormat::Gray8, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_10L, AvPixelFormat::Gray10le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_10B, AvPixelFormat::Gray10be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_12L, AvPixelFormat::Gray12le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_12B, AvPixelFormat::Gray12be, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_16L, AvPixelFormat::Gray16le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_16B, AvPixelFormat::Gray16be, VideoColorRange::Undef),
    // Palettized RGB
    VlcChromaFfmpeg::new(VLC_CODEC_RGBP, AvPixelFormat::Pal8, VideoColorRange::Undef),
    // Planar GBR / GBRA
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR, AvPixelFormat::Gbrp, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_9L,
        AvPixelFormat::Gbrp9le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_9B,
        AvPixelFormat::Gbrp9be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_10L,
        AvPixelFormat::Gbrp10le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_10B,
        AvPixelFormat::Gbrp10be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_12L,
        AvPixelFormat::Gbrp12le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_12B,
        AvPixelFormat::Gbrp12be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_14L,
        AvPixelFormat::Gbrp14le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_14B,
        AvPixelFormat::Gbrp14be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_16L,
        AvPixelFormat::Gbrp16le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBR_PLANAR_16B,
        AvPixelFormat::Gbrp16be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR, AvPixelFormat::Gbrap, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_10L,
        AvPixelFormat::Gbrap10le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_10B,
        AvPixelFormat::Gbrap10be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_12L,
        AvPixelFormat::Gbrap12le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_12B,
        AvPixelFormat::Gbrap12be,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_16L,
        AvPixelFormat::Gbrap16le,
        VideoColorRange::Undef,
    ),
    VlcChromaFfmpeg::new(
        VLC_CODEC_GBRA_PLANAR_16B,
        AvPixelFormat::Gbrap16be,
        VideoColorRange::Undef,
    ),
    // XYZ
    VlcChromaFfmpeg::new(VLC_CODEC_XYZ_12L, AvPixelFormat::Xyz12le, VideoColorRange::Undef),
    VlcChromaFfmpeg::new(VLC_CODEC_XYZ_12B, AvPixelFormat::Xyz12be, VideoColorRange::Undef),
];

/// Returns the static VLC <-> `libavutil` chroma mapping table
/// (`GetVlcChromaFfmpegTable`).
pub const fn get_vlc_chroma_ffmpeg_table() -> &'static [VlcChromaFfmpeg] {
    CHROMA_TABLE
}

/// C-signature equivalent of `GetVlcChromaFfmpegTable(size_t *count)`.
pub fn get_vlc_chroma_ffmpeg_table_with_count(count: &mut usize) -> &'static [VlcChromaFfmpeg] {
    *count = CHROMA_TABLE.len();
    CHROMA_TABLE
}

/// Finds the `AvPixelFormat` matching a VLC fourcc (`FindFfmpegChroma`),
/// setting `uv_flipped` to `true` when `fourcc == VLC_CODEC_YV12`.
/// Returns `AvPixelFormat::None` if no mapping exists (leaving `uv_flipped`
/// unchanged, matching upstream VLC behavior).
pub fn find_ffmpeg_chroma(fourcc: VlcFourcc, uv_flipped: &mut bool) -> AvPixelFormat {
    for entry in CHROMA_TABLE {
        if entry.i_chroma == fourcc {
            *uv_flipped = fourcc == VLC_CODEC_YV12;
            return entry.i_chroma_id;
        }
    }
    AvPixelFormat::None
}

/// Finds the `(AvPixelFormat, uv_flipped)` pair for a VLC fourcc, returning
/// `None` if no mapping exists.
pub fn find_ffmpeg_chroma_pair(fourcc: VlcFourcc) -> Option<(AvPixelFormat, bool)> {
    let mut uv_flipped = false;
    let pix_fmt = find_ffmpeg_chroma(fourcc, &mut uv_flipped);
    if pix_fmt == AvPixelFormat::None {
        None
    } else {
        Some((pix_fmt, uv_flipped))
    }
}

/// Populates `fmt.i_chroma` (and `fmt.color_range` when the table entry defines
/// a non-`Undef` range) from an `AvPixelFormat` (`GetVlcChroma`).
pub fn get_vlc_chroma(fmt: &mut VideoFormat, ffmpeg_chroma: AvPixelFormat) -> VlcResult<()> {
    for entry in CHROMA_TABLE {
        if entry.i_chroma_id == ffmpeg_chroma {
            fmt.i_chroma = entry.i_chroma;
            if entry.range != VideoColorRange::Undef {
                fmt.color_range = entry.range;
            }
            return Ok(());
        }
    }
    Err(VlcError::NotFound(format!(
        "unsupported AVPixelFormat: {ffmpeg_chroma:?}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_has_expected_entries_and_count() {
        let mut count = 0;
        let table = get_vlc_chroma_ffmpeg_table_with_count(&mut count);
        assert_eq!(count, table.len());
        assert_eq!(table, get_vlc_chroma_ffmpeg_table());
        assert!(!table.is_empty());
        assert!(table.iter().any(|e| {
            e.i_chroma == VLC_CODEC_I420
                && e.i_chroma_id == AvPixelFormat::Yuv420p
                && e.range == VideoColorRange::Undef
        }));
        assert!(table.iter().any(|e| {
            e.i_chroma == VLC_CODEC_XYZ_12L
                && e.i_chroma_id == AvPixelFormat::Xyz12le
        }));
    }

    #[test]
    fn find_ffmpeg_chroma_tracks_yv12_uv_flip() {
        let mut flipped = true;
        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_I420, &mut flipped),
            AvPixelFormat::Yuv420p
        );
        assert!(!flipped);

        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_YV12, &mut flipped),
            AvPixelFormat::Yuv420p
        );
        assert!(flipped);

        assert_eq!(
            find_ffmpeg_chroma_pair(VLC_CODEC_NV12),
            Some((AvPixelFormat::Nv12, false))
        );
    }

    #[test]
    fn find_ffmpeg_chroma_unknown_preserves_uv_flipped() {
        let mut flipped = true;
        let unknown = VlcFourcc::from_bytes(*b"ZZZZ");
        assert_eq!(find_ffmpeg_chroma(unknown, &mut flipped), AvPixelFormat::None);
        assert!(flipped);
        assert_eq!(find_ffmpeg_chroma_pair(unknown), None);
    }

    #[test]
    fn get_vlc_chroma_sets_chroma_and_conditional_color_range() {
        let mut fmt = VideoFormat::new(VlcFourcc::default(), VideoColorRange::Limited);

        // Undef entry updates chroma while preserving existing color_range.
        assert_eq!(get_vlc_chroma(&mut fmt, AvPixelFormat::Yuv420p), Ok(()));
        assert_eq!(fmt.i_chroma, VLC_CODEC_I420);
        assert_eq!(fmt.color_range, VideoColorRange::Limited);

        // Full-range J-format updates both chroma and color_range.
        assert_eq!(get_vlc_chroma(&mut fmt, AvPixelFormat::Yuvj420p), Ok(()));
        assert_eq!(fmt.i_chroma, VLC_CODEC_I420);
        assert_eq!(fmt.color_range, VideoColorRange::Full);

        // Unmapped pixel format returns NotFound and leaves fmt unchanged.
        let before = fmt;
        let err = get_vlc_chroma(&mut fmt, AvPixelFormat::None).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(fmt, before);
    }
}
