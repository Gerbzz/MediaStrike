//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/chroma.c`
//! (with companion interface definitions from `modules/codec/avcodec/chroma.h`).
//!
//! Copyright (C) 1999-2008 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!          Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).
//!
//! Provides bidirectional mapping tables and lookup routines between VLC
//! `VlcFourcc` video chromas / `VideoColorRange` and FFmpeg/libavutil
//! `AvPixelFormat` (`enum AVPixelFormat`).

use crate::prelude::*;

/// VLC video color range (`video_color_range_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

pub const COLOR_RANGE_UNDEF: VideoColorRange = VideoColorRange::Undef;
pub const COLOR_RANGE_FULL: VideoColorRange = VideoColorRange::Full;
pub const COLOR_RANGE_LIMITED: VideoColorRange = VideoColorRange::Limited;
pub const COLOR_RANGE_STUDIO: VideoColorRange = VideoColorRange::Limited;
pub const COLOR_RANGE_MAX: VideoColorRange = VideoColorRange::Limited;

/// Minimal VLC video format surface touched by `GetVlcChroma` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub color_range: VideoColorRange,
}

impl VideoFormat {
    pub const fn new(i_chroma: VlcFourcc) -> Self {
        Self {
            i_chroma,
            color_range: VideoColorRange::Undef,
        }
    }
}

/// FFmpeg / libavutil pixel format identifiers (`enum AVPixelFormat`) referenced
/// by `modules/codec/avcodec/chroma.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AvPixelFormat {
    #[default]
    None = -1,

    // Planar YUV
    Yuv444p = 0,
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
    Yuv422p16le,
    Yuv422p16be,
    Yuv422p12le,
    Yuv422p12be,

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

    // Packed YUV
    Yuyv422,
    Uyvy422,
    Yvyu422,
    Vuyx,
    Y210le,
    Y212le,
    Xv30le,
    Xv36le,

    // Packed RGB & Grey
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

    // Palettized & Planar GBR/GBRA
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

    // XYZ
    Xyz12le,
    Xyz12be,
}

pub const AV_PIX_FMT_NONE: AvPixelFormat = AvPixelFormat::None;
pub const AV_PIX_FMT_YUV444P: AvPixelFormat = AvPixelFormat::Yuv444p;
pub const AV_PIX_FMT_YUVJ444P: AvPixelFormat = AvPixelFormat::Yuvj444p;
pub const AV_PIX_FMT_YUV440P: AvPixelFormat = AvPixelFormat::Yuv440p;
pub const AV_PIX_FMT_YUVJ440P: AvPixelFormat = AvPixelFormat::Yuvj440p;
pub const AV_PIX_FMT_YUV422P: AvPixelFormat = AvPixelFormat::Yuv422p;
pub const AV_PIX_FMT_YUVJ422P: AvPixelFormat = AvPixelFormat::Yuvj422p;
pub const AV_PIX_FMT_YUV420P: AvPixelFormat = AvPixelFormat::Yuv420p;
pub const AV_PIX_FMT_YUVJ420P: AvPixelFormat = AvPixelFormat::Yuvj420p;
pub const AV_PIX_FMT_YUV411P: AvPixelFormat = AvPixelFormat::Yuv411p;
pub const AV_PIX_FMT_YUVJ411P: AvPixelFormat = AvPixelFormat::Yuvj411p;
pub const AV_PIX_FMT_YUV410P: AvPixelFormat = AvPixelFormat::Yuv410p;
pub const AV_PIX_FMT_NV12: AvPixelFormat = AvPixelFormat::Nv12;
pub const AV_PIX_FMT_NV21: AvPixelFormat = AvPixelFormat::Nv21;
pub const AV_PIX_FMT_NV16: AvPixelFormat = AvPixelFormat::Nv16;
pub const AV_PIX_FMT_NV24: AvPixelFormat = AvPixelFormat::Nv24;
pub const AV_PIX_FMT_NV42: AvPixelFormat = AvPixelFormat::Nv42;
pub const AV_PIX_FMT_YUV420P9LE: AvPixelFormat = AvPixelFormat::Yuv420p9le;
pub const AV_PIX_FMT_YUV420P9BE: AvPixelFormat = AvPixelFormat::Yuv420p9be;
pub const AV_PIX_FMT_YUV420P10LE: AvPixelFormat = AvPixelFormat::Yuv420p10le;
pub const AV_PIX_FMT_YUV420P10BE: AvPixelFormat = AvPixelFormat::Yuv420p10be;
pub const AV_PIX_FMT_YUV420P12LE: AvPixelFormat = AvPixelFormat::Yuv420p12le;
pub const AV_PIX_FMT_YUV420P12BE: AvPixelFormat = AvPixelFormat::Yuv420p12be;
pub const AV_PIX_FMT_YUV420P16LE: AvPixelFormat = AvPixelFormat::Yuv420p16le;
pub const AV_PIX_FMT_YUV420P16BE: AvPixelFormat = AvPixelFormat::Yuv420p16be;
pub const AV_PIX_FMT_P010LE: AvPixelFormat = AvPixelFormat::P010le;
pub const AV_PIX_FMT_P016LE: AvPixelFormat = AvPixelFormat::P016le;
pub const AV_PIX_FMT_YUV422P9LE: AvPixelFormat = AvPixelFormat::Yuv422p9le;
pub const AV_PIX_FMT_YUV422P9BE: AvPixelFormat = AvPixelFormat::Yuv422p9be;
pub const AV_PIX_FMT_YUV422P10LE: AvPixelFormat = AvPixelFormat::Yuv422p10le;
pub const AV_PIX_FMT_YUV422P10BE: AvPixelFormat = AvPixelFormat::Yuv422p10be;
pub const AV_PIX_FMT_YUV422P16LE: AvPixelFormat = AvPixelFormat::Yuv422p16le;
pub const AV_PIX_FMT_YUV422P16BE: AvPixelFormat = AvPixelFormat::Yuv422p16be;
pub const AV_PIX_FMT_YUV422P12LE: AvPixelFormat = AvPixelFormat::Yuv422p12le;
pub const AV_PIX_FMT_YUV422P12BE: AvPixelFormat = AvPixelFormat::Yuv422p12be;
pub const AV_PIX_FMT_YUVA420P: AvPixelFormat = AvPixelFormat::Yuva420p;
pub const AV_PIX_FMT_YUVA422P: AvPixelFormat = AvPixelFormat::Yuva422p;
pub const AV_PIX_FMT_YUVA444P: AvPixelFormat = AvPixelFormat::Yuva444p;
pub const AV_PIX_FMT_YUVA444P10LE: AvPixelFormat = AvPixelFormat::Yuva444p10le;
pub const AV_PIX_FMT_YUVA444P10BE: AvPixelFormat = AvPixelFormat::Yuva444p10be;
pub const AV_PIX_FMT_YUVA444P12LE: AvPixelFormat = AvPixelFormat::Yuva444p12le;
pub const AV_PIX_FMT_YUVA444P12BE: AvPixelFormat = AvPixelFormat::Yuva444p12be;
pub const AV_PIX_FMT_YUV444P9LE: AvPixelFormat = AvPixelFormat::Yuv444p9le;
pub const AV_PIX_FMT_YUV444P9BE: AvPixelFormat = AvPixelFormat::Yuv444p9be;
pub const AV_PIX_FMT_YUV444P10LE: AvPixelFormat = AvPixelFormat::Yuv444p10le;
pub const AV_PIX_FMT_YUV444P10BE: AvPixelFormat = AvPixelFormat::Yuv444p10be;
pub const AV_PIX_FMT_YUV444P12LE: AvPixelFormat = AvPixelFormat::Yuv444p12le;
pub const AV_PIX_FMT_YUV444P12BE: AvPixelFormat = AvPixelFormat::Yuv444p12be;
pub const AV_PIX_FMT_YUV444P16LE: AvPixelFormat = AvPixelFormat::Yuv444p16le;
pub const AV_PIX_FMT_YUV444P16BE: AvPixelFormat = AvPixelFormat::Yuv444p16be;
pub const AV_PIX_FMT_YUYV422: AvPixelFormat = AvPixelFormat::Yuyv422;
pub const AV_PIX_FMT_UYVY422: AvPixelFormat = AvPixelFormat::Uyvy422;
pub const AV_PIX_FMT_YVYU422: AvPixelFormat = AvPixelFormat::Yvyu422;
pub const AV_PIX_FMT_VUYX: AvPixelFormat = AvPixelFormat::Vuyx;
pub const AV_PIX_FMT_Y210LE: AvPixelFormat = AvPixelFormat::Y210le;
pub const AV_PIX_FMT_Y212LE: AvPixelFormat = AvPixelFormat::Y212le;
pub const AV_PIX_FMT_XV30LE: AvPixelFormat = AvPixelFormat::Xv30le;
pub const AV_PIX_FMT_XV36LE: AvPixelFormat = AvPixelFormat::Xv36le;
pub const AV_PIX_FMT_RGB8: AvPixelFormat = AvPixelFormat::Rgb8;
pub const AV_PIX_FMT_BGR8: AvPixelFormat = AvPixelFormat::Bgr8;
pub const AV_PIX_FMT_RGB565BE: AvPixelFormat = AvPixelFormat::Rgb565be;
pub const AV_PIX_FMT_RGB565LE: AvPixelFormat = AvPixelFormat::Rgb565le;
pub const AV_PIX_FMT_BGR565BE: AvPixelFormat = AvPixelFormat::Bgr565be;
pub const AV_PIX_FMT_BGR565LE: AvPixelFormat = AvPixelFormat::Bgr565le;
pub const AV_PIX_FMT_RGB555BE: AvPixelFormat = AvPixelFormat::Rgb555be;
pub const AV_PIX_FMT_RGB555LE: AvPixelFormat = AvPixelFormat::Rgb555le;
pub const AV_PIX_FMT_BGR555BE: AvPixelFormat = AvPixelFormat::Bgr555be;
pub const AV_PIX_FMT_BGR555LE: AvPixelFormat = AvPixelFormat::Bgr555le;
pub const AV_PIX_FMT_RGB24: AvPixelFormat = AvPixelFormat::Rgb24;
pub const AV_PIX_FMT_BGR24: AvPixelFormat = AvPixelFormat::Bgr24;
pub const AV_PIX_FMT_RGB0: AvPixelFormat = AvPixelFormat::Rgb0;
pub const AV_PIX_FMT_0RGB: AvPixelFormat = AvPixelFormat::ZeroRgb;
pub const AV_PIX_FMT_BGR0: AvPixelFormat = AvPixelFormat::Bgr0;
pub const AV_PIX_FMT_0BGR: AvPixelFormat = AvPixelFormat::ZeroBgr;
pub const AV_PIX_FMT_RGBA: AvPixelFormat = AvPixelFormat::Rgba;
pub const AV_PIX_FMT_ARGB: AvPixelFormat = AvPixelFormat::Argb;
pub const AV_PIX_FMT_BGRA: AvPixelFormat = AvPixelFormat::Bgra;
pub const AV_PIX_FMT_ABGR: AvPixelFormat = AvPixelFormat::Abgr;
pub const AV_PIX_FMT_RGBA64BE: AvPixelFormat = AvPixelFormat::Rgba64be;
pub const AV_PIX_FMT_RGBA64LE: AvPixelFormat = AvPixelFormat::Rgba64le;
pub const AV_PIX_FMT_X2BGR10: AvPixelFormat = AvPixelFormat::X2bgr10;
pub const AV_PIX_FMT_GRAY8: AvPixelFormat = AvPixelFormat::Gray8;
pub const AV_PIX_FMT_GRAY10LE: AvPixelFormat = AvPixelFormat::Gray10le;
pub const AV_PIX_FMT_GRAY10BE: AvPixelFormat = AvPixelFormat::Gray10be;
pub const AV_PIX_FMT_GRAY12LE: AvPixelFormat = AvPixelFormat::Gray12le;
pub const AV_PIX_FMT_GRAY12BE: AvPixelFormat = AvPixelFormat::Gray12be;
pub const AV_PIX_FMT_GRAY16LE: AvPixelFormat = AvPixelFormat::Gray16le;
pub const AV_PIX_FMT_GRAY16BE: AvPixelFormat = AvPixelFormat::Gray16be;
pub const AV_PIX_FMT_PAL8: AvPixelFormat = AvPixelFormat::Pal8;
pub const AV_PIX_FMT_GBRP: AvPixelFormat = AvPixelFormat::Gbrp;
pub const AV_PIX_FMT_GBRP9LE: AvPixelFormat = AvPixelFormat::Gbrp9le;
pub const AV_PIX_FMT_GBRP9BE: AvPixelFormat = AvPixelFormat::Gbrp9be;
pub const AV_PIX_FMT_GBRP10LE: AvPixelFormat = AvPixelFormat::Gbrp10le;
pub const AV_PIX_FMT_GBRP10BE: AvPixelFormat = AvPixelFormat::Gbrp10be;
pub const AV_PIX_FMT_GBRP12LE: AvPixelFormat = AvPixelFormat::Gbrp12le;
pub const AV_PIX_FMT_GBRP12BE: AvPixelFormat = AvPixelFormat::Gbrp12be;
pub const AV_PIX_FMT_GBRP14LE: AvPixelFormat = AvPixelFormat::Gbrp14le;
pub const AV_PIX_FMT_GBRP14BE: AvPixelFormat = AvPixelFormat::Gbrp14be;
pub const AV_PIX_FMT_GBRP16LE: AvPixelFormat = AvPixelFormat::Gbrp16le;
pub const AV_PIX_FMT_GBRP16BE: AvPixelFormat = AvPixelFormat::Gbrp16be;
pub const AV_PIX_FMT_GBRAP: AvPixelFormat = AvPixelFormat::Gbrap;
pub const AV_PIX_FMT_GBRAP10LE: AvPixelFormat = AvPixelFormat::Gbrap10le;
pub const AV_PIX_FMT_GBRAP10BE: AvPixelFormat = AvPixelFormat::Gbrap10be;
pub const AV_PIX_FMT_GBRAP12LE: AvPixelFormat = AvPixelFormat::Gbrap12le;
pub const AV_PIX_FMT_GBRAP12BE: AvPixelFormat = AvPixelFormat::Gbrap12be;
pub const AV_PIX_FMT_GBRAP16LE: AvPixelFormat = AvPixelFormat::Gbrap16le;
pub const AV_PIX_FMT_GBRAP16BE: AvPixelFormat = AvPixelFormat::Gbrap16be;
pub const AV_PIX_FMT_XYZ12LE: AvPixelFormat = AvPixelFormat::Xyz12le;
pub const AV_PIX_FMT_XYZ12BE: AvPixelFormat = AvPixelFormat::Xyz12be;

// VLC chroma FourCC constants (`include/vlc_fourcc.h`).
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
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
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
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");

pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_9B: VlcFourcc = VlcFourcc::from_bytes(*b"GB9B");
pub const VLC_CODEC_GBR_PLANAR_9L: VlcFourcc = VlcFourcc::from_bytes(*b"GB9L");
pub const VLC_CODEC_GBR_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GBAB");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_12B: VlcFourcc = VlcFourcc::from_bytes(*b"GBBB");
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBBL");
pub const VLC_CODEC_GBR_PLANAR_14B: VlcFourcc = VlcFourcc::from_bytes(*b"GBDB");
pub const VLC_CODEC_GBR_PLANAR_14L: VlcFourcc = VlcFourcc::from_bytes(*b"GBDL");
pub const VLC_CODEC_GBR_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBFL");
pub const VLC_CODEC_GBR_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBFB");
pub const VLC_CODEC_GBRA_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GB08");
pub const VLC_CODEC_GBRA_PLANAR_10B: VlcFourcc = VlcFourcc::from_bytes(*b"GB0B");
pub const VLC_CODEC_GBRA_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GB0L");
pub const VLC_CODEC_GBRA_PLANAR_12B: VlcFourcc = VlcFourcc::from_bytes(*b"GBCB");
pub const VLC_CODEC_GBRA_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBCL");
pub const VLC_CODEC_GBRA_PLANAR_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GBEL");
pub const VLC_CODEC_GBRA_PLANAR_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GBEB");

pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY_10B: VlcFourcc = VlcFourcc::from_bytes(*b"G0FB");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_GREY_12B: VlcFourcc = VlcFourcc::from_bytes(*b"G2FB");
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
pub const VLC_CODEC_GREY_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GRFB");

pub const VLC_CODEC_XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
pub const VLC_CODEC_XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");

/// Mapping entry between VLC chroma FourCC and libavutil `AVPixelFormat`
/// (`struct vlc_chroma_ffmpeg` in `modules/codec/avcodec/chroma.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcChromaFfmpeg {
    pub i_chroma: VlcFourcc,
    pub i_chroma_id: AvPixelFormat,
    pub range: VideoColorRange,
}

impl VlcChromaFfmpeg {
    const fn new(i_chroma: VlcFourcc, i_chroma_id: AvPixelFormat, range: VideoColorRange) -> Self {
        Self {
            i_chroma,
            i_chroma_id,
            range,
        }
    }
}

#[cfg(target_endian = "big")]
const RGBA64_AV_PIX_FMT: AvPixelFormat = AV_PIX_FMT_RGBA64BE;
#[cfg(not(target_endian = "big"))]
const RGBA64_AV_PIX_FMT: AvPixelFormat = AV_PIX_FMT_RGBA64LE;

/// Chroma fourcc <-> libavutil pixfmt mapping table (`chroma_table`).
pub const CHROMA_TABLE: &[VlcChromaFfmpeg] = &[
    // Planar YUV formats
    VlcChromaFfmpeg::new(VLC_CODEC_I444, AV_PIX_FMT_YUV444P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444, AV_PIX_FMT_YUVJ444P, COLOR_RANGE_FULL),
    VlcChromaFfmpeg::new(VLC_CODEC_I440, AV_PIX_FMT_YUV440P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I440, AV_PIX_FMT_YUVJ440P, COLOR_RANGE_FULL),
    VlcChromaFfmpeg::new(VLC_CODEC_I422, AV_PIX_FMT_YUV422P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422, AV_PIX_FMT_YUVJ422P, COLOR_RANGE_FULL),
    VlcChromaFfmpeg::new(VLC_CODEC_I420, AV_PIX_FMT_YUV420P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YV12, AV_PIX_FMT_YUV420P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420, AV_PIX_FMT_YUVJ420P, COLOR_RANGE_FULL),
    VlcChromaFfmpeg::new(VLC_CODEC_I411, AV_PIX_FMT_YUV411P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I411, AV_PIX_FMT_YUVJ411P, COLOR_RANGE_FULL),
    VlcChromaFfmpeg::new(VLC_CODEC_I410, AV_PIX_FMT_YUV410P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_NV12, AV_PIX_FMT_NV12, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_NV21, AV_PIX_FMT_NV21, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_NV16, AV_PIX_FMT_NV16, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_NV24, AV_PIX_FMT_NV24, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_NV42, AV_PIX_FMT_NV42, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_9L, AV_PIX_FMT_YUV420P9LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_9B, AV_PIX_FMT_YUV420P9BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_10L, AV_PIX_FMT_YUV420P10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_10B, AV_PIX_FMT_YUV420P10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_12L, AV_PIX_FMT_YUV420P12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_12B, AV_PIX_FMT_YUV420P12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_16L, AV_PIX_FMT_YUV420P16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I420_16B, AV_PIX_FMT_YUV420P16BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_P010, AV_PIX_FMT_P010LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_P016, AV_PIX_FMT_P016LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_9L, AV_PIX_FMT_YUV422P9LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_9B, AV_PIX_FMT_YUV422P9BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_10L, AV_PIX_FMT_YUV422P10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_10B, AV_PIX_FMT_YUV422P10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_16L, AV_PIX_FMT_YUV422P16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_16B, AV_PIX_FMT_YUV422P16BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_12L, AV_PIX_FMT_YUV422P12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I422_12B, AV_PIX_FMT_YUV422P12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUV420A, AV_PIX_FMT_YUVA420P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUV422A, AV_PIX_FMT_YUVA422P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA, AV_PIX_FMT_YUVA444P, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA_444_10L, AV_PIX_FMT_YUVA444P10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA_444_10B, AV_PIX_FMT_YUVA444P10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA_444_12L, AV_PIX_FMT_YUVA444P12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YUVA_444_12B, AV_PIX_FMT_YUVA444P12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_9L, AV_PIX_FMT_YUV444P9LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_9B, AV_PIX_FMT_YUV444P9BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_10L, AV_PIX_FMT_YUV444P10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_10B, AV_PIX_FMT_YUV444P10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_12L, AV_PIX_FMT_YUV444P12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_12B, AV_PIX_FMT_YUV444P12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_16L, AV_PIX_FMT_YUV444P16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_I444_16B, AV_PIX_FMT_YUV444P16BE, COLOR_RANGE_UNDEF),

    // Packed YUV formats
    VlcChromaFfmpeg::new(VLC_CODEC_YUYV, AV_PIX_FMT_YUYV422, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_UYVY, AV_PIX_FMT_UYVY422, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_YVYU, AV_PIX_FMT_YVYU422, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_VUYA, AV_PIX_FMT_VUYX, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_VUYX, AV_PIX_FMT_VUYX, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_Y210, AV_PIX_FMT_Y210LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_Y212, AV_PIX_FMT_Y212LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_Y410, AV_PIX_FMT_XV30LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_Y412, AV_PIX_FMT_XV36LE, COLOR_RANGE_UNDEF),

    // Packed RGB formats
    VlcChromaFfmpeg::new(VLC_CODEC_RGB332, AV_PIX_FMT_RGB8, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR233, AV_PIX_FMT_BGR8, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB565BE, AV_PIX_FMT_RGB565BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB565LE, AV_PIX_FMT_RGB565LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR565BE, AV_PIX_FMT_BGR565BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR565LE, AV_PIX_FMT_BGR565LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB555BE, AV_PIX_FMT_RGB555BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB555LE, AV_PIX_FMT_RGB555LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR555BE, AV_PIX_FMT_BGR555BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR555LE, AV_PIX_FMT_BGR555LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGB24, AV_PIX_FMT_RGB24, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGR24, AV_PIX_FMT_BGR24, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBX, AV_PIX_FMT_RGB0, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_XRGB, AV_PIX_FMT_0RGB, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGRX, AV_PIX_FMT_BGR0, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_XBGR, AV_PIX_FMT_0BGR, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA, AV_PIX_FMT_RGBA, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_ARGB, AV_PIX_FMT_ARGB, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_BGRA, AV_PIX_FMT_BGRA, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_ABGR, AV_PIX_FMT_ABGR, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA64, RGBA64_AV_PIX_FMT, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_RGBA10LE, AV_PIX_FMT_X2BGR10, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY, AV_PIX_FMT_GRAY8, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_10L, AV_PIX_FMT_GRAY10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_10B, AV_PIX_FMT_GRAY10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_12L, AV_PIX_FMT_GRAY12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_12B, AV_PIX_FMT_GRAY12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_16L, AV_PIX_FMT_GRAY16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GREY_16B, AV_PIX_FMT_GRAY16BE, COLOR_RANGE_UNDEF),

    // Paletized RGB & Planar GBR/GBRA
    VlcChromaFfmpeg::new(VLC_CODEC_RGBP, AV_PIX_FMT_PAL8, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR, AV_PIX_FMT_GBRP, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_9L, AV_PIX_FMT_GBRP9LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_9B, AV_PIX_FMT_GBRP9BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_10L, AV_PIX_FMT_GBRP10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_10B, AV_PIX_FMT_GBRP10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_12L, AV_PIX_FMT_GBRP12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_12B, AV_PIX_FMT_GBRP12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_14L, AV_PIX_FMT_GBRP14LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_14B, AV_PIX_FMT_GBRP14BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_16L, AV_PIX_FMT_GBRP16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBR_PLANAR_16B, AV_PIX_FMT_GBRP16BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR, AV_PIX_FMT_GBRAP, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_10L, AV_PIX_FMT_GBRAP10LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_10B, AV_PIX_FMT_GBRAP10BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_12L, AV_PIX_FMT_GBRAP12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_12B, AV_PIX_FMT_GBRAP12BE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_16L, AV_PIX_FMT_GBRAP16LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_GBRA_PLANAR_16B, AV_PIX_FMT_GBRAP16BE, COLOR_RANGE_UNDEF),

    // XYZ
    VlcChromaFfmpeg::new(VLC_CODEC_XYZ_12L, AV_PIX_FMT_XYZ12LE, COLOR_RANGE_UNDEF),
    VlcChromaFfmpeg::new(VLC_CODEC_XYZ_12B, AV_PIX_FMT_XYZ12BE, COLOR_RANGE_UNDEF),
];

/// Returns the static VLC <-> libavutil chroma mapping table.
pub const fn get_vlc_chroma_ffmpeg_table() -> &'static [VlcChromaFfmpeg] {
    CHROMA_TABLE
}

/// C-named alias of [`get_vlc_chroma_ffmpeg_table`].
#[allow(non_snake_case)]
pub const fn GetVlcChromaFfmpegTable() -> &'static [VlcChromaFfmpeg] {
    CHROMA_TABLE
}

/// Resolves an FFmpeg `AvPixelFormat` into a VLC chroma and (when specified)
/// color range on `fmt`, returning `Err(VlcError::Generic(_))` if unmapped.
pub fn get_vlc_chroma(fmt: &mut VideoFormat, i_ffmpeg_chroma: AvPixelFormat) -> VlcResult<()> {
    for entry in CHROMA_TABLE {
        if entry.i_chroma_id == i_ffmpeg_chroma {
            fmt.i_chroma = entry.i_chroma;
            if entry.range != VideoColorRange::Undef {
                fmt.color_range = entry.range;
            }
            return Ok(());
        }
    }
    Err(VlcError::Generic(format!(
        "unsupported FFmpeg pixel format: {i_ffmpeg_chroma:?}"
    )))
}

/// C-named alias of [`get_vlc_chroma`].
#[allow(non_snake_case)]
pub fn GetVlcChroma(fmt: &mut VideoFormat, i_ffmpeg_chroma: AvPixelFormat) -> VlcResult<()> {
    get_vlc_chroma(fmt, i_ffmpeg_chroma)
}

/// Finds the FFmpeg `AvPixelFormat` matching a VLC `VlcFourcc` and indicates via
/// `uv_flipped` whether U/V planes must be swapped (`VLC_CODEC_YV12`).
///
/// Mirrors upstream `FindFfmpegChroma`: leaves `*uv_flipped` untouched and
/// returns `AvPixelFormat::None` when no entry matches.
pub fn find_ffmpeg_chroma(fourcc: VlcFourcc, uv_flipped: &mut bool) -> AvPixelFormat {
    for entry in CHROMA_TABLE {
        if entry.i_chroma == fourcc {
            *uv_flipped = fourcc == VLC_CODEC_YV12;
            return entry.i_chroma_id;
        }
    }
    AvPixelFormat::None
}

/// C-named alias of [`find_ffmpeg_chroma`].
#[allow(non_snake_case)]
pub fn FindFfmpegChroma(fourcc: VlcFourcc, uv_flipped: &mut bool) -> AvPixelFormat {
    find_ffmpeg_chroma(fourcc, uv_flipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_entries_and_priority_order() {
        let table = GetVlcChromaFfmpegTable();
        assert_eq!(table.len(), 109);

        // YUV420P appears for I420 before YV12, so forward lookup yields I420.
        let mut fmt = VideoFormat::default();
        GetVlcChroma(&mut fmt, AV_PIX_FMT_YUV420P).unwrap();
        assert_eq!(fmt.i_chroma, VLC_CODEC_I420);

        // VUYX appears for VUYA before VUYX, so forward lookup yields VUYA.
        GetVlcChroma(&mut fmt, AV_PIX_FMT_VUYX).unwrap();
        assert_eq!(fmt.i_chroma, VLC_CODEC_VUYA);
    }

    #[test]
    fn jpeg_full_range_and_unmapped_behavior() {
        let mut fmt = VideoFormat {
            i_chroma: VlcFourcc::default(),
            color_range: VideoColorRange::Limited,
        };

        // Non-JPEG format leaves pre-existing color_range untouched.
        get_vlc_chroma(&mut fmt, AV_PIX_FMT_YUV422P).unwrap();
        assert_eq!(fmt.i_chroma, VLC_CODEC_I422);
        assert_eq!(fmt.color_range, VideoColorRange::Limited);

        // JPEG YUVJ* format overrides color_range to Full.
        get_vlc_chroma(&mut fmt, AV_PIX_FMT_YUVJ420P).unwrap();
        assert_eq!(fmt.i_chroma, VLC_CODEC_I420);
        assert_eq!(fmt.color_range, VideoColorRange::Full);

        // AV_PIX_FMT_NONE is not in the table.
        assert!(get_vlc_chroma(&mut fmt, AV_PIX_FMT_NONE).is_err());
    }

    #[test]
    fn find_ffmpeg_chroma_handles_yv12_uv_flip_and_unknown() {
        let mut uv_flipped = false;
        assert_eq!(
            FindFfmpegChroma(VLC_CODEC_YV12, &mut uv_flipped),
            AV_PIX_FMT_YUV420P
        );
        assert!(uv_flipped);

        assert_eq!(
            FindFfmpegChroma(VLC_CODEC_I420, &mut uv_flipped),
            AV_PIX_FMT_YUV420P
        );
        assert!(!uv_flipped);

        // Unknown fourcc returns AV_PIX_FMT_NONE without modifying uv_flipped.
        uv_flipped = true;
        assert_eq!(
            FindFfmpegChroma(VlcFourcc::from_bytes(*b"XXXX"), &mut uv_flipped),
            AV_PIX_FMT_NONE
        );
        assert!(uv_flipped);
    }

    #[test]
    fn endian_and_extended_formats_match_upstream() {
        let mut uv_flipped = true;
        let expected_rgba64 = if cfg!(target_endian = "big") {
            AV_PIX_FMT_RGBA64BE
        } else {
            AV_PIX_FMT_RGBA64LE
        };
        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_RGBA64, &mut uv_flipped),
            expected_rgba64
        );
        assert!(!uv_flipped);

        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_YUYV, &mut uv_flipped),
            AV_PIX_FMT_YUYV422
        );
        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_GBR_PLANAR_10L, &mut uv_flipped),
            AV_PIX_FMT_GBRP10LE
        );
        assert_eq!(
            find_ffmpeg_chroma(VLC_CODEC_XYZ_12B, &mut uv_flipped),
            AV_PIX_FMT_XYZ12BE
        );
    }
}
