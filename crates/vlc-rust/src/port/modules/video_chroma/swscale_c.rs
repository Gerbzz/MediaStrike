//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/swscale.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/swscale.c` (VideoLAN / VLC media player)
//! - Authors: Laurent Aimar, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides software video scaling, chroma conversion, palette handling,
//! alpha-plane extraction/rescaling/injection, UV plane swapping, small-width
//! padding extension, colorspace/range coefficient management, and chroma
//! probe enumeration in 100% self-contained safe Rust.

#![allow(dead_code)]

use crate::prelude::*;

/// Cost factor advertised by the swscale chroma probe (`COST_FACTOR`).
pub const COST_FACTOR: u32 = 1;

/// Whether palettized YUV (`YUVP`) point scaling is handled by swscale (`ALLOW_YUVP`).
pub const ALLOW_YUVP: bool = false;

/// Minimum width required by swscale before horizontal extension padding kicks in (`MINIMUM_WIDTH`).
pub const MINIMUM_WIDTH: u32 = 32;

/// Byte offset of the alpha channel within `RGBA` / `BGRA` pixels (`OFFSET_A`).
pub const OFFSET_A: usize = 3;

/// Index of the alpha plane in planar YUVA formats (`A_PLANE`).
pub const A_PLANE: usize = 3;

/// Number of entries in an 8-bit palette (`256`).
pub const AVPALETTE_COUNT: usize = 256;

/// Byte size of an `AV_PIX_FMT_PAL8` palette (`256 * 4 = 1024`).
pub const AVPALETTE_SIZE: usize = AVPALETTE_COUNT * 4;

/// Integer values for `"swscale-mode"` (`pi_mode_values`).
pub const SCALE_MODE_VALUES: [i32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// Human-readable descriptions for `"swscale-mode"` (`ppsz_mode_descriptions`).
pub const SCALE_MODE_DESCRIPTIONS: [&str; 11] = [
    "Fast bilinear",
    "Bilinear",
    "Bicubic (good quality)",
    "Experimental",
    "Nearest neighbor (bad quality)",
    "Area",
    "Luma bicubic / chroma bilinear",
    "Gauss",
    "SincR",
    "Lanczos",
    "Bicubic spline",
];

// --- Common VLC FourCC chroma constants (from `include/vlc_fourcc.h`) ---

pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// libswscale scaling algorithm flags (`SWS_*`).
pub mod sws_flags {
    pub const SWS_FAST_BILINEAR: u32 = 1;
    pub const SWS_BILINEAR: u32 = 2;
    pub const SWS_BICUBIC: u32 = 4;
    pub const SWS_X: u32 = 8;
    pub const SWS_POINT: u32 = 0x10;
    pub const SWS_AREA: u32 = 0x20;
    pub const SWS_BICUBLIN: u32 = 0x40;
    pub const SWS_GAUSS: u32 = 0x80;
    pub const SWS_SINC: u32 = 0x100;
    pub const SWS_LANCZOS: u32 = 0x200;
    pub const SWS_SPLINE: u32 = 0x400;
    pub const SWS_ACCURATE_RND: u32 = 0x40000;
}

/// libswscale colorspace constants (`SWS_CS_*`).
pub const SWS_CS_ITU709: i32 = 1;
pub const SWS_CS_FCC: i32 = 4;
pub const SWS_CS_ITU601: i32 = 5;
pub const SWS_CS_SMPTE240M: i32 = 7;
pub const SWS_CS_DEFAULT: i32 = 5;
pub const SWS_CS_BT2020: i32 = 9;

/// Scaling mode enumeration matching `swscale-mode` option values `0..=10`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ScaleMode {
    FastBilinear = 0,
    Bilinear = 1,
    Bicubic = 2,
    Experimental = 3,
    Point = 4,
    Area = 5,
    Bicublin = 6,
    Gauss = 7,
    Sinc = 8,
    Lanczos = 9,
    Spline = 10,
}

impl ScaleMode {
    /// Converts a `"swscale-mode"` integer into `(mode, sws_flags, description_index)`.
    /// Out-of-range values fall back to Bicubic (index `2`), matching `OpenScaler`.
    pub const fn from_mode_int(mode: i32) -> (Self, u32, usize) {
        match mode {
            0 => (Self::FastBilinear, sws_flags::SWS_FAST_BILINEAR, 0),
            1 => (Self::Bilinear, sws_flags::SWS_BILINEAR, 1),
            2 => (Self::Bicubic, sws_flags::SWS_BICUBIC, 2),
            3 => (Self::Experimental, sws_flags::SWS_X, 3),
            4 => (Self::Point, sws_flags::SWS_POINT, 4),
            5 => (Self::Area, sws_flags::SWS_AREA, 5),
            6 => (Self::Bicublin, sws_flags::SWS_BICUBLIN, 6),
            7 => (Self::Gauss, sws_flags::SWS_GAUSS, 7),
            8 => (Self::Sinc, sws_flags::SWS_SINC, 8),
            9 => (Self::Lanczos, sws_flags::SWS_LANCZOS, 9),
            10 => (Self::Spline, sws_flags::SWS_SPLINE, 10),
            _ => (Self::Bicubic, sws_flags::SWS_BICUBIC, 2),
        }
    }

    pub const fn description(self) -> &'static str {
        SCALE_MODE_DESCRIPTIONS[self as usize]
    }
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    R90,
    R180,
    R270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
}

/// 8-bit RGBA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: Vec<[u8; 4]>,
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: vec![[0; 4]; AVPALETTE_COUNT],
        }
    }
}

/// Video elementary format (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub palette: Option<VideoPalette>,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::Normal,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            palette: None,
        }
    }
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }

    /// Mirrors `video_format_IsSimilar`.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.x_offset == other.x_offset
            && self.y_offset == other.y_offset
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
            && self.sar_num == other.sar_num
            && self.sar_den == other.sar_den
            && self.orientation == other.orientation
            && self.space == other.space
            && self.color_range == other.color_range
    }
}

/// Rational plane subsampling descriptor (`vlc_chroma_description_t::p`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneSubsampling {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: usize,
    pub planes: [PlaneSubsampling; 4],
}

/// Looks up the chroma description for supported VLC FourCCs (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    const R1: VlcRational = VlcRational::new(1, 1);
    const R2: VlcRational = VlcRational::new(1, 2);
    const R4: VlcRational = VlcRational::new(1, 4);
    const P1: PlaneSubsampling = PlaneSubsampling { w: R1, h: R1 };
    const P2_2: PlaneSubsampling = PlaneSubsampling { w: R2, h: R2 };
    const P2_1: PlaneSubsampling = PlaneSubsampling { w: R2, h: R1 };
    const P1_2: PlaneSubsampling = PlaneSubsampling { w: R1, h: R2 };
    const P4_4: PlaneSubsampling = PlaneSubsampling { w: R4, h: R4 };
    const P4_1: PlaneSubsampling = PlaneSubsampling { w: R4, h: R1 };
    const PZ: PlaneSubsampling = PlaneSubsampling {
        w: VlcRational::new(0, 1),
        h: VlcRational::new(0, 1),
    };

    if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P2_2, P2_2, PZ],
        })
    } else if chroma == VLC_CODEC_I422 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P2_1, P2_1, PZ],
        })
    } else if chroma == VLC_CODEC_I444 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P1, P1, PZ],
        })
    } else if chroma == VLC_CODEC_I440 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P1_2, P1_2, PZ],
        })
    } else if chroma == VLC_CODEC_I411 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P4_1, P4_1, PZ],
        })
    } else if chroma == VLC_CODEC_I410 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [P1, P4_4, P4_4, PZ],
        })
    } else if chroma == VLC_CODEC_YUV420A {
        Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            planes: [P1, P2_2, P2_2, P1],
        })
    } else if chroma == VLC_CODEC_YUV422A {
        Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            planes: [P1, P2_1, P2_1, P1],
        })
    } else if chroma == VLC_CODEC_YUVA {
        Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            planes: [P1, P1, P1, P1],
        })
    } else if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV21 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [P1, P2_2, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_NV16 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [P1, P2_1, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_NV24 || chroma == VLC_CODEC_NV42 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [P1, P1, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_YUYV || chroma == VLC_CODEC_UYVY || chroma == VLC_CODEC_YVYU {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [P1, PZ, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_RGB24 || chroma == VLC_CODEC_BGR24 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            planes: [P1, PZ, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_RGBA
        || chroma == VLC_CODEC_ARGB
        || chroma == VLC_CODEC_BGRA
        || chroma == VLC_CODEC_ABGR
        || chroma == VLC_CODEC_RGBX
        || chroma == VLC_CODEC_XRGB
        || chroma == VLC_CODEC_BGRX
        || chroma == VLC_CODEC_XBGR
    {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            planes: [P1, PZ, PZ, PZ],
        })
    } else if chroma == VLC_CODEC_GREY
        || chroma == VLC_CODEC_RGBP
        || chroma == VLC_CODEC_YUVP
        || chroma == VLC_CODEC_RGB332
        || chroma == VLC_CODEC_BGR233
    {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            planes: [P1, PZ, PZ, PZ],
        })
    } else {
        None
    }
}

/// FFmpeg / libavutil pixel format identifiers used by `swscale.c` and `chroma.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvPixelFormat {
    Yuv420p,
    Yuvj420p,
    Yuv422p,
    Yuvj422p,
    Yuv444p,
    Yuvj444p,
    Yuv410p,
    Yuv411p,
    Yuvj411p,
    Yuv440p,
    Yuvj440p,
    Nv12,
    Nv21,
    Nv16,
    Nv24,
    Nv42,
    Yuva420p,
    Yuva422p,
    Yuva444p,
    Yuyv422,
    Uyvy422,
    Yvyu422,
    Rgb8,
    Bgr8,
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
    Gray8,
    Pal8,
}

impl AvPixelFormat {
    /// Mirrors `sws_isSupportedInput`.
    pub const fn is_supported_input(self) -> bool {
        true
    }

    /// Mirrors `sws_isSupportedOutput` (PAL8 is input-only in libswscale).
    pub const fn is_supported_output(self) -> bool {
        !matches!(self, Self::Pal8)
    }
}

/// Entry in VLC's `chroma_table` (`struct vlc_chroma_ffmpeg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcChromaFfmpeg {
    pub chroma: VlcFourcc,
    pub chroma_id: AvPixelFormat,
    pub range: VideoColorRange,
}

/// Static VLC <-> avutil chroma table (mirrors `modules/codec/avcodec/chroma.c`).
pub const CHROMA_TABLE: &[VlcChromaFfmpeg] = &[
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I444,
        chroma_id: AvPixelFormat::Yuv444p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I444,
        chroma_id: AvPixelFormat::Yuvj444p,
        range: VideoColorRange::Full,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I440,
        chroma_id: AvPixelFormat::Yuv440p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I440,
        chroma_id: AvPixelFormat::Yuvj440p,
        range: VideoColorRange::Full,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I422,
        chroma_id: AvPixelFormat::Yuv422p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I422,
        chroma_id: AvPixelFormat::Yuvj422p,
        range: VideoColorRange::Full,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I420,
        chroma_id: AvPixelFormat::Yuv420p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YV12,
        chroma_id: AvPixelFormat::Yuv420p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I420,
        chroma_id: AvPixelFormat::Yuvj420p,
        range: VideoColorRange::Full,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I411,
        chroma_id: AvPixelFormat::Yuv411p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I411,
        chroma_id: AvPixelFormat::Yuvj411p,
        range: VideoColorRange::Full,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_I410,
        chroma_id: AvPixelFormat::Yuv410p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_NV12,
        chroma_id: AvPixelFormat::Nv12,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_NV21,
        chroma_id: AvPixelFormat::Nv21,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_NV16,
        chroma_id: AvPixelFormat::Nv16,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_NV24,
        chroma_id: AvPixelFormat::Nv24,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_NV42,
        chroma_id: AvPixelFormat::Nv42,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YUV420A,
        chroma_id: AvPixelFormat::Yuva420p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YUV422A,
        chroma_id: AvPixelFormat::Yuva422p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YUVA,
        chroma_id: AvPixelFormat::Yuva444p,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YUYV,
        chroma_id: AvPixelFormat::Yuyv422,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_UYVY,
        chroma_id: AvPixelFormat::Uyvy422,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_YVYU,
        chroma_id: AvPixelFormat::Yvyu422,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_RGB332,
        chroma_id: AvPixelFormat::Rgb8,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_BGR233,
        chroma_id: AvPixelFormat::Bgr8,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_RGB24,
        chroma_id: AvPixelFormat::Rgb24,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_BGR24,
        chroma_id: AvPixelFormat::Bgr24,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_RGBX,
        chroma_id: AvPixelFormat::Rgb0,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_XRGB,
        chroma_id: AvPixelFormat::ZeroRgb,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_BGRX,
        chroma_id: AvPixelFormat::Bgr0,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_XBGR,
        chroma_id: AvPixelFormat::ZeroBgr,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_RGBA,
        chroma_id: AvPixelFormat::Rgba,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_ARGB,
        chroma_id: AvPixelFormat::Argb,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_BGRA,
        chroma_id: AvPixelFormat::Bgra,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_ABGR,
        chroma_id: AvPixelFormat::Abgr,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_GREY,
        chroma_id: AvPixelFormat::Gray8,
        range: VideoColorRange::Undef,
    },
    VlcChromaFfmpeg {
        chroma: VLC_CODEC_RGBP,
        chroma_id: AvPixelFormat::Pal8,
        range: VideoColorRange::Undef,
    },
];

/// Mirrors `FindFfmpegChroma`.
pub fn find_ffmpeg_chroma(fourcc: VlcFourcc) -> (Option<AvPixelFormat>, bool) {
    for entry in CHROMA_TABLE {
        if entry.chroma == fourcc {
            return (Some(entry.chroma_id), fourcc == VLC_CODEC_YV12);
        }
    }
    (None, false)
}

/// Chroma conversion probe entry emitted by `probe_chroma` (`vlc_chroma_conv_vec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaConvEntry {
    pub cost_factor: u32,
    pub from: VlcFourcc,
    pub to: VlcFourcc,
    pub two_way: bool,
}

/// Ports `ProbeChroma`: enumerates supported chroma conversion pairs from `CHROMA_TABLE`.
pub fn probe_chroma() -> Vec<ChromaConvEntry> {
    let mut vec = Vec::new();
    let count = CHROMA_TABLE.len();

    for i in 0..count {
        let cur_chroma = CHROMA_TABLE[i].chroma;
        let cur_avpf = CHROMA_TABLE[i].chroma_id;
        let cur_supported_input = cur_avpf.is_supported_input();
        let cur_supported_output = cur_avpf.is_supported_output();

        if !cur_supported_input && !cur_supported_output {
            continue;
        }

        for j in (i + 1)..count {
            let next_chroma = CHROMA_TABLE[j].chroma;
            if next_chroma == cur_chroma {
                continue;
            }

            let next_avpf = CHROMA_TABLE[j].chroma_id;
            let next_supported_input = next_avpf.is_supported_input();
            let next_supported_output = next_avpf.is_supported_output();

            if !next_supported_input && !next_supported_output {
                continue;
            }

            if cur_supported_input
                && cur_supported_output
                && next_supported_input
                && next_supported_output
            {
                vec.push(ChromaConvEntry {
                    cost_factor: COST_FACTOR,
                    from: cur_chroma,
                    to: next_chroma,
                    two_way: true,
                });
            } else if cur_supported_input && next_supported_output {
                vec.push(ChromaConvEntry {
                    cost_factor: COST_FACTOR,
                    from: cur_chroma,
                    to: next_chroma,
                    two_way: false,
                });
            } else if cur_supported_output && next_supported_input {
                vec.push(ChromaConvEntry {
                    cost_factor: COST_FACTOR,
                    from: next_chroma,
                    to: cur_chroma,
                    two_way: false,
                });
            }
        }
    }

    vec
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub pixel_pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize, visible_pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0; lines * pitch],
            pitch,
            lines,
            pixel_pitch,
            visible_pitch,
            visible_lines,
        }
    }

    /// Ports `plane_CopyPixels`.
    pub fn copy_pixels_from(&mut self, src: &Plane, src_offset: usize) {
        let rows = self.visible_lines.min(src.visible_lines);
        let cols = self.visible_pitch.min(src.visible_pitch);
        for y in 0..rows {
            let dst_start = y * self.pitch;
            let src_start = src_offset + y * src.pitch;
            if dst_start + cols <= self.pixels.len() && src_start + cols <= src.pixels.len() {
                self.pixels[dst_start..dst_start + cols]
                    .copy_from_slice(&src.pixels[src_start..src_start + cols]);
            }
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Allocates a new picture (`picture_New`), sizing planes from `vlc_fourcc_get_chroma_description`.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported chroma {chroma}")))?;
        let mut planes = Vec::with_capacity(desc.plane_count);

        for i in 0..desc.plane_count {
            let p_desc = &desc.planes[i];
            let plane_w = (width as usize * p_desc.w.num as usize).div_ceil(p_desc.w.den as usize);
            let plane_h = (height as usize * p_desc.h.num as usize).div_ceil(p_desc.h.den as usize);
            let pixel_pitch = if (chroma == VLC_CODEC_NV12
                || chroma == VLC_CODEC_NV21
                || chroma == VLC_CODEC_NV16
                || chroma == VLC_CODEC_NV24
                || chroma == VLC_CODEC_NV42)
                && i == 1
            {
                2
            } else {
                desc.pixel_size
            };
            let visible_pitch = plane_w * pixel_pitch;
            planes.push(Plane::new(
                plane_h,
                visible_pitch,
                pixel_pitch,
                visible_pitch,
                plane_h,
            ));
        }

        Ok(Self {
            format: VideoFormat::new(chroma, width, height),
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
            top_field_first: true,
            nb_fields: 2,
        })
    }

    /// Ports `picture_CopyPixels`.
    pub fn copy_pixels_from(&mut self, src: &Self) {
        let n_planes = self.planes.len().min(src.planes.len());
        for i in 0..n_planes {
            self.planes[i].copy_pixels_from(&src.planes[i], 0);
        }
    }

    /// Ports `picture_CopyProperties`.
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }

    /// Ports `picture_Copy`.
    pub fn copy_from(&mut self, src: &Self) {
        self.copy_pixels_from(src);
        self.copy_properties_from(src);
    }
}

/// Ports `vlc_ureduce`: reduces `num / den` by GCD while keeping both <= `max`.
pub fn vlc_ureduce(num: u32, den: u32, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let mut a = num as u64;
    let mut b = den as u64;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let mut r_num = (num as u64) / a;
    let mut r_den = (den as u64) / a;
    if max > 0 && (r_num > max || r_den > max) {
        if r_num > r_den {
            r_den = (r_den * max) / r_num;
            r_num = max;
        } else {
            r_num = (r_num * max) / r_den;
            r_den = max;
        }
    }
    (r_num as u32, r_den as u32)
}

/// Ports `GetSwsColorspace`.
pub const fn get_sws_colorspace(format: &VideoFormat) -> i32 {
    match format.space {
        VideoColorSpace::Bt709 => SWS_CS_ITU709,
        VideoColorSpace::Bt601 => SWS_CS_ITU601,
        VideoColorSpace::Bt2020 => SWS_CS_BT2020,
        VideoColorSpace::Undef => SWS_CS_DEFAULT,
    }
}

/// Ports `GetColorspaceName`.
pub const fn get_colorspace_name(space: VideoColorSpace) -> &'static str {
    match space {
        VideoColorSpace::Bt601 => "BT601",
        VideoColorSpace::Bt709 => "BT709",
        VideoColorSpace::Bt2020 => "BT2020",
        VideoColorSpace::Undef => "Undefined",
    }
}

/// Returns integer YUV->RGB matrix coefficients matching `sws_getCoefficients`.
/// `[crv, cbu, cgu, cgv]` in 16-bit fixed point (scale 65536), matching FFmpeg `ff_yuv2rgb_coeffs`.
pub const fn sws_get_coefficients(colorspace: i32) -> [i32; 4] {
    match colorspace {
        SWS_CS_ITU709 => [117_504, 138_453, 13_954, 34_903],
        SWS_CS_FCC => [114_478, 132_251, 15_074, 39_908],
        SWS_CS_SMPTE240M => [117_579, 136_230, 16_907, 35_559],
        SWS_CS_BT2020 => [110_013, 140_363, 12_277, 42_626],
        _ => [104_597, 132_201, 25_675, 53_279], // SWS_CS_ITU601 / SWS_CS_DEFAULT
    }
}

/// Resolved scaler parameters (`ScalerConfiguration`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScalerConfiguration {
    pub fmti: AvPixelFormat,
    pub fmto: AvPixelFormat,
    pub has_a: bool,
    pub add_a: bool,
    pub sws_flags: u32,
    pub copy: bool,
    pub swap_uvi: bool,
    pub swap_uvo: bool,
}

/// Ports `FixParameters`: handles alpha-bearing formats whose alpha plane is managed separately.
pub fn fix_parameters(fmt: &mut Option<AvPixelFormat>, has_a: &mut bool, chroma: VlcFourcc) {
    if chroma == VLC_CODEC_YUV422A {
        *fmt = Some(AvPixelFormat::Yuva422p);
        *has_a = true;
    } else if chroma == VLC_CODEC_YUV420A {
        *fmt = Some(AvPixelFormat::Yuva420p);
        *has_a = true;
    } else if chroma == VLC_CODEC_YUVA {
        *fmt = Some(AvPixelFormat::Yuv444p);
        *has_a = true;
    } else if chroma == VLC_CODEC_RGBA {
        *fmt = Some(AvPixelFormat::Rgba);
        *has_a = true;
    } else if chroma == VLC_CODEC_ARGB {
        *fmt = Some(AvPixelFormat::Argb);
        *has_a = true;
    } else if chroma == VLC_CODEC_BGRA {
        *fmt = Some(AvPixelFormat::Bgra);
        *has_a = true;
    } else if chroma == VLC_CODEC_ABGR {
        *fmt = Some(AvPixelFormat::Abgr);
        *has_a = true;
    }
}

/// Ports `GetParameters`.
pub fn get_parameters(
    fmti: &VideoFormat,
    fmto: &VideoFormat,
    sws_flags_default: u32,
) -> VlcResult<ScalerConfiguration> {
    let (mut opt_fmti, swap_uvi) = find_ffmpeg_chroma(fmti.chroma);
    let (mut opt_fmto, swap_uvo) = find_ffmpeg_chroma(fmto.chroma);

    let mut has_ai = false;
    let mut has_ao = false;
    let mut flags = sws_flags_default;

    if fmti.chroma == fmto.chroma && fmti.chroma == VLC_CODEC_YUVP && ALLOW_YUVP {
        opt_fmti = Some(AvPixelFormat::Gray8);
        opt_fmto = Some(AvPixelFormat::Gray8);
        flags = sws_flags::SWS_POINT;
    }

    fix_parameters(&mut opt_fmti, &mut has_ai, fmti.chroma);
    fix_parameters(&mut opt_fmto, &mut has_ao, fmto.chroma);

    let i_fmti = opt_fmti
        .ok_or_else(|| VlcError::Unsupported(format!("unsupported input chroma {}", fmti.chroma)))?;
    let i_fmto = opt_fmto
        .ok_or_else(|| VlcError::Unsupported(format!("unsupported output chroma {}", fmto.chroma)))?;

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        if matches!(
            i_fmto,
            AvPixelFormat::Argb | AvPixelFormat::Rgba | AvPixelFormat::Abgr
        ) {
            flags |= sws_flags::SWS_ACCURATE_RND;
        }
    }

    let copy = i_fmti == i_fmto
        && fmti.visible_width == fmto.visible_width
        && fmti.visible_height == fmto.visible_height;

    Ok(ScalerConfiguration {
        fmti: i_fmti,
        fmto: i_fmto,
        has_a: has_ai && has_ao,
        add_a: !has_ai && has_ao,
        sws_flags: flags,
        copy,
        swap_uvi,
        swap_uvo,
    })
}

/// Pure-Rust software scaling & pixel conversion context (`struct SwsContext`).
#[derive(Debug, Clone)]
pub struct SwsContext {
    pub src_w: u32,
    pub src_h: u32,
    pub src_fmt: AvPixelFormat,
    pub dst_w: u32,
    pub dst_h: u32,
    pub dst_fmt: AvPixelFormat,
    pub flags: u32,
    pub input_table: [i32; 4],
    pub input_range_full: bool,
    pub output_table: [i32; 4],
    pub output_range_full: bool,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
}

impl SwsContext {
    /// Mirrors `sws_getContext`.
    pub fn new(
        src_w: u32,
        src_h: u32,
        src_fmt: AvPixelFormat,
        dst_w: u32,
        dst_h: u32,
        dst_fmt: AvPixelFormat,
        flags: u32,
    ) -> VlcResult<Self> {
        if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
            return Err(VlcError::InvalidArg("zero dimension in SwsContext".into()));
        }
        if !src_fmt.is_supported_input() || !dst_fmt.is_supported_output() {
            return Err(VlcError::Unsupported(
                "pixel format not supported by swscale".into(),
            ));
        }
        let default_coeffs = sws_get_coefficients(SWS_CS_DEFAULT);
        Ok(Self {
            src_w,
            src_h,
            src_fmt,
            dst_w,
            dst_h,
            dst_fmt,
            flags,
            input_table: default_coeffs,
            input_range_full: false,
            output_table: default_coeffs,
            output_range_full: false,
            brightness: 0,
            contrast: 1 << 16,
            saturation: 1 << 16,
        })
    }

    /// Mirrors `sws_setColorspaceDetails`.
    pub fn set_colorspace_details(
        &mut self,
        input_table: [i32; 4],
        input_range_full: bool,
        output_table: [i32; 4],
        output_range_full: bool,
        brightness: i32,
        contrast: i32,
        saturation: i32,
    ) {
        self.input_table = input_table;
        self.input_range_full = input_range_full;
        self.output_table = output_table;
        self.output_range_full = output_range_full;
        self.brightness = brightness;
        self.contrast = contrast;
        self.saturation = saturation;
    }

    /// Performs pixel-accurate pure-Rust color conversion and spatial resampling (`sws_scale`).
    pub fn scale(
        &self,
        src: &[&[u8]; 4],
        src_stride: &[usize; 4],
        src_slice_y: u32,
        src_slice_h: u32,
        dst: &mut [&mut [u8]; 4],
        dst_stride: &[usize; 4],
    ) {
        let slice_h = src_slice_h.min(self.src_h.saturating_sub(src_slice_y));
        if slice_h == 0 || self.dst_w == 0 || self.dst_h == 0 {
            return;
        }

        // Decode source slice into intermediate RGBA8888 buffer `(src_w x slice_h)`.
        let sw = self.src_w as usize;
        let sh = slice_h as usize;
        let mut rgba_src = vec![0u8; sw * sh * 4];
        for y in 0..sh {
            let sy = src_slice_y as usize + y;
            for x in 0..sw {
                let px = read_pixel_rgba(
                    self.src_fmt,
                    src,
                    src_stride,
                    x,
                    sy,
                    self.input_table,
                    self.input_range_full,
                );
                let idx = (y * sw + x) * 4;
                rgba_src[idx..idx + 4].copy_from_slice(&px);
            }
        }

        // Resample `(sw x sh)` -> `(dw x dh)` according to `self.flags`.
        let dw = self.dst_w as usize;
        let dh = self.dst_h as usize;
        let mut rgba_dst = vec![0u8; dw * dh * 4];
        let use_point = (self.flags & sws_flags::SWS_POINT) != 0;
        let use_bicubic = (self.flags
            & (sws_flags::SWS_BICUBIC
                | sws_flags::SWS_BICUBLIN
                | sws_flags::SWS_LANCZOS
                | sws_flags::SWS_SINC
                | sws_flags::SWS_SPLINE))
            != 0;

        for dy in 0..dh {
            let fy = if dh == 1 {
                0.0
            } else {
                (dy as f64 + 0.5) * (sh as f64 / dh as f64) - 0.5
            };
            for dx in 0..dw {
                let fx = if dw == 1 {
                    0.0
                } else {
                    (dx as f64 + 0.5) * (sw as f64 / dw as f64) - 0.5
                };
                let sampled = if sw == dw && sh == dh {
                    let idx = (dy * sw + dx) * 4;
                    [
                        rgba_src[idx],
                        rgba_src[idx + 1],
                        rgba_src[idx + 2],
                        rgba_src[idx + 3],
                    ]
                } else if use_point {
                    let ix = (fx.round() as isize).clamp(0, sw as isize - 1) as usize;
                    let iy = (fy.round() as isize).clamp(0, sh as isize - 1) as usize;
                    let idx = (iy * sw + ix) * 4;
                    [
                        rgba_src[idx],
                        rgba_src[idx + 1],
                        rgba_src[idx + 2],
                        rgba_src[idx + 3],
                    ]
                } else if use_bicubic {
                    sample_bicubic(&rgba_src, sw, sh, fx, fy)
                } else {
                    sample_bilinear(&rgba_src, sw, sh, fx, fy)
                };
                let oidx = (dy * dw + dx) * 4;
                rgba_dst[oidx..oidx + 4].copy_from_slice(&sampled);
            }
        }

        // Encode into destination format.
        write_frame_from_rgba(
            self.dst_fmt,
            &rgba_dst,
            dw,
            dh,
            dst,
            dst_stride,
            self.output_table,
            self.output_range_full,
        );
    }
}

fn clamp_u8(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

fn yuv_to_rgb(y: i32, u: i32, v: i32, coeffs: [i32; 4], full_range: bool) -> [u8; 3] {
    let (y_adj, scale) = if full_range {
        (y, 65536.0)
    } else {
        ((y - 16).max(0), 65536.0 * (255.0 / 219.0))
    };
    let u_adj = u - 128;
    let v_adj = v - 128;
    let crv = coeffs[0] as f64;
    let cbu = coeffs[1] as f64;
    let cgu = coeffs[2] as f64;
    let cgv = coeffs[3] as f64;
    let yf = y_adj as f64 * (scale / 65536.0);
    let chroma_scale = if full_range { 1.0 } else { 255.0 / 224.0 };
    let r = yf + (crv / 65536.0) * (v_adj as f64) * chroma_scale;
    let g = yf
        - (cgu / 65536.0) * (u_adj as f64) * chroma_scale
        - (cgv / 65536.0) * (v_adj as f64) * chroma_scale;
    let b = yf + (cbu / 65536.0) * (u_adj as f64) * chroma_scale;
    [
        clamp_u8(r.round() as i32),
        clamp_u8(g.round() as i32),
        clamp_u8(b.round() as i32),
    ]
}

fn rgb_to_yuv(r: u8, g: u8, b: u8, coeffs: [i32; 4], full_range: bool) -> [u8; 3] {
    let rf = r as f64;
    let gf = g as f64;
    let bf = b as f64;
    // Derive Kr, Kb from `ff_yuv2rgb_coeffs`: crv ≈ 2*(1-Kr)*65536, cbu ≈ 2*(1-Kb)*65536.
    let kr = (1.0 - (coeffs[0] as f64 / 131_072.0)).clamp(0.05, 0.4);
    let kb = (1.0 - (coeffs[1] as f64 / 131_072.0)).clamp(0.05, 0.4);
    let kg = 1.0 - kr - kb;

    let yf = kr * rf + kg * gf + kb * bf;
    let uf = (bf - yf) / (2.0 * (1.0 - kb));
    let vf = (rf - yf) / (2.0 * (1.0 - kr));

    if full_range {
        [
            clamp_u8(yf.round() as i32),
            clamp_u8((uf + 128.0).round() as i32),
            clamp_u8((vf + 128.0).round() as i32),
        ]
    } else {
        [
            clamp_u8((16.0 + (219.0 / 255.0) * yf).round() as i32),
            clamp_u8((128.0 + (224.0 / 255.0) * uf).round() as i32),
            clamp_u8((128.0 + (224.0 / 255.0) * vf).round() as i32),
        ]
    }
}

fn read_plane_byte(plane: &[u8], stride: usize, x: usize, y: usize) -> u8 {
    plane.get(y * stride + x).copied().unwrap_or(0)
}

fn read_pixel_rgba(
    fmt: AvPixelFormat,
    src: &[&[u8]; 4],
    stride: &[usize; 4],
    x: usize,
    y: usize,
    coeffs: [i32; 4],
    full_range: bool,
) -> [u8; 4] {
    match fmt {
        AvPixelFormat::Gray8 => {
            let g = read_plane_byte(src[0], stride[0], x, y);
            [g, g, g, 255]
        }
        AvPixelFormat::Rgb24 => {
            let base = y * stride[0] + x * 3;
            [
                src[0].get(base).copied().unwrap_or(0),
                src[0].get(base + 1).copied().unwrap_or(0),
                src[0].get(base + 2).copied().unwrap_or(0),
                255,
            ]
        }
        AvPixelFormat::Bgr24 => {
            let base = y * stride[0] + x * 3;
            [
                src[0].get(base + 2).copied().unwrap_or(0),
                src[0].get(base + 1).copied().unwrap_or(0),
                src[0].get(base).copied().unwrap_or(0),
                255,
            ]
        }
        AvPixelFormat::Rgba | AvPixelFormat::Rgb0 => {
            let base = y * stride[0] + x * 4;
            let a = if fmt == AvPixelFormat::Rgb0 {
                255
            } else {
                src[0].get(base + 3).copied().unwrap_or(255)
            };
            [
                src[0].get(base).copied().unwrap_or(0),
                src[0].get(base + 1).copied().unwrap_or(0),
                src[0].get(base + 2).copied().unwrap_or(0),
                a,
            ]
        }
        AvPixelFormat::Argb | AvPixelFormat::ZeroRgb => {
            let base = y * stride[0] + x * 4;
            let a = if fmt == AvPixelFormat::ZeroRgb {
                255
            } else {
                src[0].get(base).copied().unwrap_or(255)
            };
            [
                src[0].get(base + 1).copied().unwrap_or(0),
                src[0].get(base + 2).copied().unwrap_or(0),
                src[0].get(base + 3).copied().unwrap_or(0),
                a,
            ]
        }
        AvPixelFormat::Bgra | AvPixelFormat::Bgr0 => {
            let base = y * stride[0] + x * 4;
            let a = if fmt == AvPixelFormat::Bgr0 {
                255
            } else {
                src[0].get(base + 3).copied().unwrap_or(255)
            };
            [
                src[0].get(base + 2).copied().unwrap_or(0),
                src[0].get(base + 1).copied().unwrap_or(0),
                src[0].get(base).copied().unwrap_or(0),
                a,
            ]
        }
        AvPixelFormat::Abgr | AvPixelFormat::ZeroBgr => {
            let base = y * stride[0] + x * 4;
            let a = if fmt == AvPixelFormat::ZeroBgr {
                255
            } else {
                src[0].get(base).copied().unwrap_or(255)
            };
            [
                src[0].get(base + 3).copied().unwrap_or(0),
                src[0].get(base + 2).copied().unwrap_or(0),
                src[0].get(base + 1).copied().unwrap_or(0),
                a,
            ]
        }
        AvPixelFormat::Pal8 => {
            let idx = read_plane_byte(src[0], stride[0], x, y) as usize;
            let pal = src[1];
            let pbase = idx * 4;
            if pbase + 3 < pal.len() {
                if cfg!(target_endian = "big") {
                    [pal[pbase + 1], pal[pbase + 2], pal[pbase + 3], pal[pbase]]
                } else {
                    [pal[pbase + 2], pal[pbase + 1], pal[pbase], pal[pbase + 3]]
                }
            } else {
                [0, 0, 0, 255]
            }
        }
        AvPixelFormat::Rgb8 => {
            let b = read_plane_byte(src[0], stride[0], x, y);
            let r = ((b >> 5) & 0x07) * 255 / 7;
            let g = ((b >> 2) & 0x07) * 255 / 7;
            let bl = (b & 0x03) * 255 / 3;
            [r, g, bl, 255]
        }
        AvPixelFormat::Bgr8 => {
            let b = read_plane_byte(src[0], stride[0], x, y);
            let bl = ((b >> 6) & 0x03) * 255 / 3;
            let g = ((b >> 3) & 0x07) * 255 / 7;
            let r = (b & 0x07) * 255 / 7;
            [r, g, bl, 255]
        }
        AvPixelFormat::Yuyv422 => {
            let pair = (x & !1) * 2;
            let row = y * stride[0];
            let yv = src[0].get(row + x * 2).copied().unwrap_or(16) as i32;
            let u = src[0].get(row + pair + 1).copied().unwrap_or(128) as i32;
            let v = src[0].get(row + pair + 3).copied().unwrap_or(128) as i32;
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        AvPixelFormat::Uyvy422 => {
            let pair = (x & !1) * 2;
            let row = y * stride[0];
            let u = src[0].get(row + pair).copied().unwrap_or(128) as i32;
            let yv = src[0].get(row + x * 2 + 1).copied().unwrap_or(16) as i32;
            let v = src[0].get(row + pair + 2).copied().unwrap_or(128) as i32;
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        AvPixelFormat::Yvyu422 => {
            let pair = (x & !1) * 2;
            let row = y * stride[0];
            let yv = src[0].get(row + x * 2).copied().unwrap_or(16) as i32;
            let v = src[0].get(row + pair + 1).copied().unwrap_or(128) as i32;
            let u = src[0].get(row + pair + 3).copied().unwrap_or(128) as i32;
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        AvPixelFormat::Nv12 | AvPixelFormat::Nv21 => {
            let yv = read_plane_byte(src[0], stride[0], x, y) as i32;
            let uv_idx = (y / 2) * stride[1] + (x / 2) * 2;
            let c0 = src[1].get(uv_idx).copied().unwrap_or(128) as i32;
            let c1 = src[1].get(uv_idx + 1).copied().unwrap_or(128) as i32;
            let (u, v) = if fmt == AvPixelFormat::Nv12 { (c0, c1) } else { (c1, c0) };
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        AvPixelFormat::Nv16 => {
            let yv = read_plane_byte(src[0], stride[0], x, y) as i32;
            let uv_idx = y * stride[1] + (x / 2) * 2;
            let u = src[1].get(uv_idx).copied().unwrap_or(128) as i32;
            let v = src[1].get(uv_idx + 1).copied().unwrap_or(128) as i32;
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        AvPixelFormat::Nv24 | AvPixelFormat::Nv42 => {
            let yv = read_plane_byte(src[0], stride[0], x, y) as i32;
            let uv_idx = y * stride[1] + x * 2;
            let c0 = src[1].get(uv_idx).copied().unwrap_or(128) as i32;
            let c1 = src[1].get(uv_idx + 1).copied().unwrap_or(128) as i32;
            let (u, v) = if fmt == AvPixelFormat::Nv24 { (c0, c1) } else { (c1, c0) };
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range);
            [r, g, b, 255]
        }
        _ => {
            let (sx_shift, sy_shift, has_alpha, is_jpeg) = match fmt {
                AvPixelFormat::Yuv420p => (1, 1, false, false),
                AvPixelFormat::Yuvj420p => (1, 1, false, true),
                AvPixelFormat::Yuva420p => (1, 1, true, false),
                AvPixelFormat::Yuv422p => (1, 0, false, false),
                AvPixelFormat::Yuvj422p => (1, 0, false, true),
                AvPixelFormat::Yuva422p => (1, 0, true, false),
                AvPixelFormat::Yuv444p => (0, 0, false, false),
                AvPixelFormat::Yuvj444p => (0, 0, false, true),
                AvPixelFormat::Yuva444p => (0, 0, true, false),
                AvPixelFormat::Yuv440p => (0, 1, false, false),
                AvPixelFormat::Yuvj440p => (0, 1, false, true),
                AvPixelFormat::Yuv411p => (2, 0, false, false),
                AvPixelFormat::Yuvj411p => (2, 0, false, true),
                AvPixelFormat::Yuv410p => (2, 2, false, false),
                _ => (0, 0, false, false),
            };
            let yv = read_plane_byte(src[0], stride[0], x, y) as i32;
            let u = read_plane_byte(src[1], stride[1], x >> sx_shift, y >> sy_shift) as i32;
            let v = read_plane_byte(src[2], stride[2], x >> sx_shift, y >> sy_shift) as i32;
            let a = if has_alpha && !src[3].is_empty() {
                read_plane_byte(src[3], stride[3], x, y)
            } else {
                255
            };
            let [r, g, b] = yuv_to_rgb(yv, u, v, coeffs, full_range || is_jpeg);
            [r, g, b, a]
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn write_frame_from_rgba(
    fmt: AvPixelFormat,
    rgba: &[u8],
    w: usize,
    h: usize,
    dst: &mut [&mut [u8]; 4],
    stride: &[usize; 4],
    coeffs: [i32; 4],
    full_range: bool,
) {
    match fmt {
        AvPixelFormat::Gray8 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let luma = ((77 * rgba[i] as u32 + 150 * rgba[i + 1] as u32 + 29 * rgba[i + 2] as u32) >> 8) as u8;
                    if let Some(slot) = dst[0].get_mut(y * stride[0] + x) {
                        *slot = luma;
                    }
                }
            }
        }
        AvPixelFormat::Rgb24 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 3;
                    if o + 2 < dst[0].len() {
                        dst[0][o] = rgba[i];
                        dst[0][o + 1] = rgba[i + 1];
                        dst[0][o + 2] = rgba[i + 2];
                    }
                }
            }
        }
        AvPixelFormat::Bgr24 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 3;
                    if o + 2 < dst[0].len() {
                        dst[0][o] = rgba[i + 2];
                        dst[0][o + 1] = rgba[i + 1];
                        dst[0][o + 2] = rgba[i];
                    }
                }
            }
        }
        AvPixelFormat::Rgba | AvPixelFormat::Rgb0 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 4;
                    if o + 3 < dst[0].len() {
                        dst[0][o] = rgba[i];
                        dst[0][o + 1] = rgba[i + 1];
                        dst[0][o + 2] = rgba[i + 2];
                        dst[0][o + 3] = if fmt == AvPixelFormat::Rgb0 { 255 } else { rgba[i + 3] };
                    }
                }
            }
        }
        AvPixelFormat::Argb | AvPixelFormat::ZeroRgb => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 4;
                    if o + 3 < dst[0].len() {
                        dst[0][o] = if fmt == AvPixelFormat::ZeroRgb { 255 } else { rgba[i + 3] };
                        dst[0][o + 1] = rgba[i];
                        dst[0][o + 2] = rgba[i + 1];
                        dst[0][o + 3] = rgba[i + 2];
                    }
                }
            }
        }
        AvPixelFormat::Bgra | AvPixelFormat::Bgr0 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 4;
                    if o + 3 < dst[0].len() {
                        dst[0][o] = rgba[i + 2];
                        dst[0][o + 1] = rgba[i + 1];
                        dst[0][o + 2] = rgba[i];
                        dst[0][o + 3] = if fmt == AvPixelFormat::Bgr0 { 255 } else { rgba[i + 3] };
                    }
                }
            }
        }
        AvPixelFormat::Abgr | AvPixelFormat::ZeroBgr => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let o = y * stride[0] + x * 4;
                    if o + 3 < dst[0].len() {
                        dst[0][o] = if fmt == AvPixelFormat::ZeroBgr { 255 } else { rgba[i + 3] };
                        dst[0][o + 1] = rgba[i + 2];
                        dst[0][o + 2] = rgba[i + 1];
                        dst[0][o + 3] = rgba[i];
                    }
                }
            }
        }
        AvPixelFormat::Rgb8 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let val = ((rgba[i] >> 5) << 5) | ((rgba[i + 1] >> 5) << 2) | (rgba[i + 2] >> 6);
                    if let Some(slot) = dst[0].get_mut(y * stride[0] + x) {
                        *slot = val;
                    }
                }
            }
        }
        AvPixelFormat::Bgr8 => {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let val = ((rgba[i + 2] >> 6) << 6) | ((rgba[i + 1] >> 5) << 3) | (rgba[i] >> 5);
                    if let Some(slot) = dst[0].get_mut(y * stride[0] + x) {
                        *slot = val;
                    }
                }
            }
        }
        AvPixelFormat::Yuyv422 | AvPixelFormat::Uyvy422 | AvPixelFormat::Yvyu422 => {
            for y in 0..h {
                for x in (0..w).step_by(2) {
                    let i0 = (y * w + x) * 4;
                    let i1 = (y * w + (x + 1).min(w - 1)) * 4;
                    let [y0, u0, v0] = rgb_to_yuv(rgba[i0], rgba[i0 + 1], rgba[i0 + 2], coeffs, full_range);
                    let [y1, u1, v1] = rgb_to_yuv(rgba[i1], rgba[i1 + 1], rgba[i1 + 2], coeffs, full_range);
                    let u = ((u0 as u16 + u1 as u16) / 2) as u8;
                    let v = ((v0 as u16 + v1 as u16) / 2) as u8;
                    let o = y * stride[0] + x * 2;
                    if o + 3 < dst[0].len() {
                        match fmt {
                            AvPixelFormat::Yuyv422 => {
                                dst[0][o] = y0;
                                dst[0][o + 1] = u;
                                dst[0][o + 2] = y1;
                                dst[0][o + 3] = v;
                            }
                            AvPixelFormat::Uyvy422 => {
                                dst[0][o] = u;
                                dst[0][o + 1] = y0;
                                dst[0][o + 2] = v;
                                dst[0][o + 3] = y1;
                            }
                            _ => {
                                dst[0][o] = y0;
                                dst[0][o + 1] = v;
                                dst[0][o + 2] = y1;
                                dst[0][o + 3] = u;
                            }
                        }
                    }
                }
            }
        }
        AvPixelFormat::Nv12 | AvPixelFormat::Nv21 | AvPixelFormat::Nv16 | AvPixelFormat::Nv24 | AvPixelFormat::Nv42 => {
            let (sx_shift, sy_shift, swap_uv) = match fmt {
                AvPixelFormat::Nv12 => (1, 1, false),
                AvPixelFormat::Nv21 => (1, 1, true),
                AvPixelFormat::Nv16 => (1, 0, false),
                AvPixelFormat::Nv24 => (0, 0, false),
                _ => (0, 0, true),
            };
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let [yv, u, v] = rgb_to_yuv(rgba[i], rgba[i + 1], rgba[i + 2], coeffs, full_range);
                    if let Some(slot) = dst[0].get_mut(y * stride[0] + x) {
                        *slot = yv;
                    }
                    if (x & ((1 << sx_shift) - 1)) == 0 && (y & ((1 << sy_shift) - 1)) == 0 {
                        let o = (y >> sy_shift) * stride[1] + (x >> sx_shift) * 2;
                        if o + 1 < dst[1].len() {
                            dst[1][o] = if swap_uv { v } else { u };
                            dst[1][o + 1] = if swap_uv { u } else { v };
                        }
                    }
                }
            }
        }
        _ => {
            let (sx_shift, sy_shift, has_alpha, is_jpeg) = match fmt {
                AvPixelFormat::Yuv420p => (1, 1, false, false),
                AvPixelFormat::Yuvj420p => (1, 1, false, true),
                AvPixelFormat::Yuva420p => (1, 1, true, false),
                AvPixelFormat::Yuv422p => (1, 0, false, false),
                AvPixelFormat::Yuvj422p => (1, 0, false, true),
                AvPixelFormat::Yuva422p => (1, 0, true, false),
                AvPixelFormat::Yuv444p => (0, 0, false, false),
                AvPixelFormat::Yuvj444p => (0, 0, false, true),
                AvPixelFormat::Yuva444p => (0, 0, true, false),
                AvPixelFormat::Yuv440p => (0, 1, false, false),
                AvPixelFormat::Yuvj440p => (0, 1, false, true),
                AvPixelFormat::Yuv411p => (2, 0, false, false),
                AvPixelFormat::Yuvj411p => (2, 0, false, true),
                AvPixelFormat::Yuv410p => (2, 2, false, false),
                _ => (0, 0, false, false),
            };
            let full = full_range || is_jpeg;
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let [yv, u, v] = rgb_to_yuv(rgba[i], rgba[i + 1], rgba[i + 2], coeffs, full);
                    if let Some(slot) = dst[0].get_mut(y * stride[0] + x) {
                        *slot = yv;
                    }
                    if (x & ((1 << sx_shift) - 1)) == 0 && (y & ((1 << sy_shift) - 1)) == 0 {
                        let cx = x >> sx_shift;
                        let cy = y >> sy_shift;
                        if let Some(slot) = dst[1].get_mut(cy * stride[1] + cx) {
                            *slot = u;
                        }
                        if let Some(slot) = dst[2].get_mut(cy * stride[2] + cx) {
                            *slot = v;
                        }
                    }
                    if has_alpha && !dst[3].is_empty() {
                        if let Some(slot) = dst[3].get_mut(y * stride[3] + x) {
                            *slot = rgba[i + 3];
                        }
                    }
                }
            }
        }
    }
}

fn sample_bilinear(buf: &[u8], w: usize, h: usize, fx: f64, fy: f64) -> [u8; 4] {
    let x0 = (fx.floor() as isize).clamp(0, w as isize - 1) as usize;
    let y0 = (fy.floor() as isize).clamp(0, h as isize - 1) as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = (fx - fx.floor()).clamp(0.0, 1.0);
    let ty = (fy - fy.floor()).clamp(0.0, 1.0);

    let i00 = (y0 * w + x0) * 4;
    let i10 = (y0 * w + x1) * 4;
    let i01 = (y1 * w + x0) * 4;
    let i11 = (y1 * w + x1) * 4;

    let mut out = [0u8; 4];
    for c in 0..4 {
        let top = buf[i00 + c] as f64 * (1.0 - tx) + buf[i10 + c] as f64 * tx;
        let bot = buf[i01 + c] as f64 * (1.0 - tx) + buf[i11 + c] as f64 * tx;
        out[c] = clamp_u8((top * (1.0 - ty) + bot * ty).round() as i32);
    }
    out
}

fn catmull_rom_weight(x: f64) -> f64 {
    let ax = x.abs();
    if ax < 1.0 {
        1.5 * ax * ax * ax - 2.5 * ax * ax + 1.0
    } else if ax < 2.0 {
        -0.5 * ax * ax * ax + 2.5 * ax * ax - 4.0 * ax + 2.0
    } else {
        0.0
    }
}

fn sample_bicubic(buf: &[u8], w: usize, h: usize, fx: f64, fy: f64) -> [u8; 4] {
    let x_base = fx.floor() as isize;
    let y_base = fy.floor() as isize;
    let tx = fx - x_base as f64;
    let ty = fy - y_base as f64;

    let mut acc = [0.0f64; 4];
    let mut wsum = 0.0f64;
    for ky in -1..=2 {
        let wy = catmull_rom_weight(ty - ky as f64);
        let sy = (y_base + ky).clamp(0, h as isize - 1) as usize;
        for kx in -1..=2 {
            let wx = catmull_rom_weight(tx - kx as f64);
            let weight = wx * wy;
            let sx = (x_base + kx).clamp(0, w as isize - 1) as usize;
            let idx = (sy * w + sx) * 4;
            for c in 0..4 {
                acc[c] += buf[idx + c] as f64 * weight;
            }
            wsum += weight;
        }
    }
    let norm = if wsum.abs() > 1e-6 { wsum } else { 1.0 };
    [
        clamp_u8((acc[0] / norm).round() as i32),
        clamp_u8((acc[1] / norm).round() as i32),
        clamp_u8((acc[2] / norm).round() as i32),
        clamp_u8((acc[3] / norm).round() as i32),
    ]
}

/// Internal swscale filter state (`filter_sys_t` + `filter_t` fields).
#[derive(Debug, Clone)]
pub struct SwScaleFilter {
    pub sws_flags: u32,
    pub mode: ScaleMode,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub desc_in: Option<ChromaDescription>,
    pub desc_out: Option<ChromaDescription>,
    pub ctx: Option<SwsContext>,
    pub ctx_a: Option<SwsContext>,
    pub src_a: Option<Picture>,
    pub dst_a: Option<Picture>,
    pub extend_factor: u32,
    pub src_e: Option<Picture>,
    pub dst_e: Option<Picture>,
    pub add_a: bool,
    pub copy: bool,
    pub swap_uvi: bool,
    pub swap_uvo: bool,
    pub allow_fmt_out_change: bool,
}

impl SwScaleFilter {
    /// Ports `OpenScaler`.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        sws_mode: i32,
        allow_fmt_out_change: bool,
    ) -> VlcResult<Self> {
        let _ = get_parameters(&fmt_in, &fmt_out, 0)?;
        let (mode, sws_flags, _desc_idx) = ScaleMode::from_mode_int(sws_mode);

        let mut filter = Self {
            sws_flags,
            mode,
            fmt_in: VideoFormat::default(),
            fmt_out: VideoFormat::default(),
            desc_in: None,
            desc_out: None,
            ctx: None,
            ctx_a: None,
            src_a: None,
            dst_a: None,
            extend_factor: 1,
            src_e: None,
            dst_e: None,
            add_a: false,
            copy: false,
            swap_uvi: false,
            swap_uvo: false,
            allow_fmt_out_change,
        };

        let mut out_fmt = fmt_out;
        filter.init(&fmt_in, &mut out_fmt)?;
        Ok(filter)
    }

    /// Ports `CloseScaler` / `Clean`.
    pub fn clean(&mut self) {
        self.src_e = None;
        self.dst_e = None;
        self.src_a = None;
        self.dst_a = None;
        self.ctx_a = None;
        self.ctx = None;
    }

    /// Ports `SetColorspace`.
    pub fn set_colorspace(&mut self) {
        let Some(ctx) = self.ctx.as_mut() else {
            return;
        };
        let input_range = self.fmt_in.color_range == VideoColorRange::Full;
        let output_range = self.fmt_out.color_range == VideoColorRange::Full;
        let input_table = sws_get_coefficients(get_sws_colorspace(&self.fmt_in));
        let output_table = sws_get_coefficients(get_sws_colorspace(&self.fmt_out));
        let brightness = ctx.brightness;
        let contrast = ctx.contrast;
        let saturation = ctx.saturation;
        ctx.set_colorspace_details(
            input_table,
            input_range,
            output_table,
            output_range,
            brightness,
            contrast,
            saturation,
        );
    }

    /// Ports `Init`.
    pub fn init(&mut self, fmti: &VideoFormat, fmto: &mut VideoFormat) -> VlcResult<()> {
        if fmti.orientation != fmto.orientation {
            return Err(VlcError::Generic("orientation mismatch".into()));
        }

        if fmti.is_similar(&self.fmt_in) && fmto.is_similar(&self.fmt_out) && self.ctx.is_some() {
            return Ok(());
        }

        self.clean();

        let cfg = get_parameters(fmti, fmto, self.sws_flags)?;
        if fmti.visible_width == 0
            || fmti.visible_height == 0
            || fmto.visible_width == 0
            || fmto.visible_height == 0
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid scaling: {}x{} -> {}x{}",
                fmti.visible_width, fmti.visible_height, fmto.visible_width, fmto.visible_height
            )));
        }

        let desc_in = vlc_fourcc_get_chroma_description(fmti.chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("missing input desc {}", fmti.chroma)))?;
        let desc_out = vlc_fourcc_get_chroma_description(fmto.chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("missing output desc {}", fmto.chroma)))?;
        if desc_in.plane_count == 0 || desc_out.plane_count == 0 {
            return Err(VlcError::Generic("zero plane count".into()));
        }
        self.desc_in = Some(desc_in);
        self.desc_out = Some(desc_out);

        self.extend_factor = 1;
        while fmti.visible_width.min(fmto.visible_width) * self.extend_factor < MINIMUM_WIDTH {
            self.extend_factor += 1;
        }

        let fmti_vis_w = fmti.visible_width * self.extend_factor;
        let fmto_vis_w = fmto.visible_width * self.extend_factor;

        let count = if cfg.has_a { 2 } else { 1 };
        for n in 0..count {
            let pf_in = if n == 0 { cfg.fmti } else { AvPixelFormat::Gray8 };
            let pf_out = if n == 0 { cfg.fmto } else { AvPixelFormat::Gray8 };
            let ctx = SwsContext::new(
                fmti_vis_w,
                fmti.visible_height,
                pf_in,
                fmto_vis_w,
                fmto.visible_height,
                pf_out,
                cfg.sws_flags,
            )?;
            if n == 0 {
                self.ctx = Some(ctx);
            } else {
                self.ctx_a = Some(ctx);
            }
        }

        if self.ctx_a.is_some() {
            self.src_a = Some(Picture::new(
                VLC_CODEC_GREY,
                fmti_vis_w,
                fmti.visible_height,
            )?);
            self.dst_a = Some(Picture::new(
                VLC_CODEC_GREY,
                fmto_vis_w,
                fmto.visible_height,
            )?);
        }

        if self.extend_factor != 1 {
            self.src_e = Some(Picture::new(fmti.chroma, fmti_vis_w, fmti.visible_height)?);
            self.dst_e = Some(Picture::new(fmto.chroma, fmto_vis_w, fmto.visible_height)?);
        }

        if self.allow_fmt_out_change {
            let sar_num = fmti.sar_num as u64 * fmti.visible_width as u64;
            let sar_den = fmti.sar_den as u64 * fmto.visible_width as u64;
            let (n1, d1) = vlc_ureduce(sar_num as u32, sar_den as u32, 65536);
            let sar_num2 = n1 as u64 * fmto.visible_height as u64;
            let sar_den2 = d1 as u64 * fmti.visible_height as u64;
            let (n2, d2) = vlc_ureduce(sar_num2 as u32, sar_den2 as u32, 65536);
            fmto.sar_num = n2;
            fmto.sar_den = d2;
        }

        self.add_a = cfg.add_a;
        self.copy = cfg.copy;
        self.fmt_in = fmti.clone();
        self.fmt_out = fmto.clone();
        self.swap_uvi = cfg.swap_uvi;
        self.swap_uvo = cfg.swap_uvo;

        self.set_colorspace();
        Ok(())
    }

    /// Ports `Filter`.
    pub fn filter(&mut self, pic: Picture) -> VlcResult<Picture> {
        let mut fmt_out = self.fmt_out.clone();
        self.init(&pic.format, &mut fmt_out)?;

        let mut pic_dst = Picture::new(
            self.fmt_out.chroma,
            self.fmt_out.width.max(self.fmt_out.visible_width),
            self.fmt_out.height.max(self.fmt_out.visible_height),
        )?;
        pic_dst.format = self.fmt_out.clone();

        let use_extend = self.extend_factor != 1;
        let padded_src = if use_extend {
            let mut se = self
                .src_e
                .take()
                .ok_or_else(|| VlcError::Generic("missing src_e".into()))?;
            copy_pad(&mut se, &pic);
            Some(se)
        } else {
            None
        };

        let mut padded_dst = if use_extend {
            Some(
                self.dst_e
                    .take()
                    .ok_or_else(|| VlcError::Generic("missing dst_e".into()))?,
            )
        } else {
            None
        };

        let res = (|| -> VlcResult<()> {
            let src_ref: &Picture = padded_src.as_ref().unwrap_or(&pic);
            let dst_ref: &mut Picture = padded_dst.as_mut().unwrap_or(&mut pic_dst);

            if self.copy && self.swap_uvi == self.swap_uvo {
                dst_ref.copy_pixels_from(src_ref);
            } else if self.copy {
                swap_uv(dst_ref, src_ref);
            } else {
                let n_planes = if self.ctx_a.is_none()
                    && (src_ref.planes.len() == 4 || dst_ref.planes.len() == 4)
                {
                    4
                } else {
                    3
                };
                convert(
                    self.ctx
                        .as_ref()
                        .ok_or_else(|| VlcError::Generic("missing ctx".into()))?,
                    self.desc_in
                        .as_ref()
                        .ok_or_else(|| VlcError::Generic("missing desc_in".into()))?,
                    self.desc_out
                        .as_ref()
                        .ok_or_else(|| VlcError::Generic("missing desc_out".into()))?,
                    &self.fmt_in,
                    &self.fmt_out,
                    dst_ref,
                    src_ref,
                    self.fmt_in.visible_height,
                    n_planes,
                    self.swap_uvi,
                    self.swap_uvo,
                );
            }

            if let Some(ctx_a) = self.ctx_a.as_ref() {
                let src_a = self
                    .src_a
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing src_a".into()))?;
                let dst_a = self
                    .dst_a
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing dst_a".into()))?;

                if self.fmt_in.chroma == VLC_CODEC_RGBA || self.fmt_in.chroma == VLC_CODEC_BGRA {
                    extract_a(
                        src_a,
                        src_ref,
                        self.fmt_in.x_offset as usize,
                        self.fmt_in.y_offset as usize,
                        OFFSET_A,
                    );
                } else if self.fmt_in.chroma == VLC_CODEC_ARGB
                    || self.fmt_in.chroma == VLC_CODEC_ABGR
                {
                    extract_a(
                        src_a,
                        src_ref,
                        self.fmt_in.x_offset as usize,
                        self.fmt_in.y_offset as usize,
                        0,
                    );
                } else if let Some(a_plane) = src_ref.planes.get(A_PLANE) {
                    let offset = self.fmt_in.y_offset as usize * a_plane.pitch
                        + self.fmt_in.x_offset as usize * a_plane.pixel_pitch;
                    src_a.planes[0].copy_pixels_from(a_plane, offset);
                }

                convert_a(
                    ctx_a,
                    &mut dst_a.planes[0],
                    &src_a.planes[0],
                    self.fmt_in.visible_height,
                );

                if self.fmt_out.chroma == VLC_CODEC_RGBA || self.fmt_out.chroma == VLC_CODEC_BGRA {
                    inject_a(dst_ref, dst_a, OFFSET_A);
                } else if self.fmt_out.chroma == VLC_CODEC_ARGB
                    || self.fmt_out.chroma == VLC_CODEC_ABGR
                {
                    inject_a(dst_ref, dst_a, 0);
                } else if let Some(dst_a_plane) = dst_ref.planes.get_mut(A_PLANE) {
                    dst_a_plane.copy_pixels_from(&dst_a.planes[0], 0);
                }
            } else if self.add_a {
                if self.fmt_out.chroma == VLC_CODEC_RGBA || self.fmt_out.chroma == VLC_CODEC_BGRA {
                    fill_a(&mut dst_ref.planes[0], OFFSET_A);
                } else if self.fmt_out.chroma == VLC_CODEC_ARGB
                    || self.fmt_out.chroma == VLC_CODEC_ABGR
                {
                    fill_a(&mut dst_ref.planes[0], 0);
                } else if let Some(dst_a_plane) = dst_ref.planes.get_mut(A_PLANE) {
                    fill_a(dst_a_plane, 0);
                }
            }

            Ok(())
        })();

        if let Some(se) = padded_src {
            self.src_e = Some(se);
        }
        if let Some(de) = padded_dst {
            if res.is_ok() {
                pic_dst.copy_pixels_from(&de);
            }
            self.dst_e = Some(de);
        }

        res?;
        pic_dst.copy_properties_from(&pic);
        Ok(pic_dst)
    }
}

/// Ports `GetPixels`: computes byte offsets and strides for up to 4 planes, optionally swapping U/V.
pub fn get_plane_slices<'a>(
    desc: &ChromaDescription,
    fmt: &VideoFormat,
    picture: &'a Picture,
    planes: usize,
    swap_uv: bool,
) -> ([&'a [u8]; 4], [usize; 4]) {
    let count = planes.min(picture.planes.len()).min(4);
    let mut slices: [&'a [u8]; 4] = [&[], &[], &[], &[]];
    let mut strides = [0usize; 4];

    for i in 0..count {
        let plane_idx = if swap_uv && (i == 1 || i == 2) && picture.planes.len() >= 3 {
            3 - i
        } else {
            i
        };
        let p = &picture.planes[plane_idx];
        let x_off = (fmt.x_offset as usize * desc.planes[i].w.num as usize)
            / desc.planes[i].w.den.max(1) as usize;
        let y_off = (fmt.y_offset as usize * desc.planes[i].h.num as usize)
            / desc.planes[i].h.den.max(1) as usize;
        let byte_off = (x_off * p.pixel_pitch + y_off * p.pitch).min(p.pixels.len());
        slices[i] = &p.pixels[byte_off..];
        strides[i] = p.pitch;
    }

    (slices, strides)
}

/// Ports `ExtractA`.
pub fn extract_a(
    dst: &mut Picture,
    src: &Picture,
    x_offset: usize,
    y_offset: usize,
    offset: usize,
) {
    let d = &mut dst.planes[0];
    let s = &src.planes[0];
    let base = y_offset * s.pitch + x_offset * s.pixel_pitch + offset;
    let h = dst.format.height as usize;
    let w = dst.format.width as usize;

    for y in 0..h {
        for x in 0..w {
            let si = base + y * s.pitch + x * s.pixel_pitch;
            let di = y * d.pitch + x;
            if si < s.pixels.len() && di < d.pixels.len() {
                d.pixels[di] = s.pixels[si];
            }
        }
    }
}

/// Ports `InjectA`.
pub fn inject_a(dst: &mut Picture, src: &Picture, offset: usize) {
    let d = &mut dst.planes[0];
    let s = &src.planes[0];
    let h = src.format.height as usize;
    let w = src.format.width as usize;

    for y in 0..h {
        for x in 0..w {
            let si = y * s.pitch + x;
            let di = y * d.pitch + 4 * x + offset;
            if si < s.pixels.len() && di < d.pixels.len() {
                d.pixels[di] = s.pixels[si];
            }
        }
    }
}

/// Ports `FillA`.
pub fn fill_a(d: &mut Plane, offset: usize) {
    for y in 0..d.visible_lines {
        let mut x = 0;
        while x < d.visible_pitch {
            let idx = y * d.pitch + x + offset;
            if idx < d.pixels.len() {
                d.pixels[idx] = 0xff;
            }
            x += d.pixel_pitch.max(1);
        }
    }
}

/// Ports `ConvertA`.
pub fn convert_a(ctx: &SwsContext, dst_plane: &mut Plane, src_plane: &Plane, height: u32) {
    let src: [&[u8]; 4] = [&src_plane.pixels, &[], &[], &[]];
    let src_stride = [src_plane.pitch, 0, 0, 0];
    let dst_stride = [dst_plane.pitch, 0, 0, 0];
    let mut dst: [&mut [u8]; 4] = [&mut dst_plane.pixels, &mut [], &mut [], &mut []];
    ctx.scale(&src, &src_stride, 0, height, &mut dst, &dst_stride);
}

/// Ports `CopyPad`.
pub fn copy_pad(dst: &mut Picture, src: &Picture) {
    dst.copy_from(src);
    let n_planes = dst.planes.len().min(src.planes.len());
    for n in 0..n_planes {
        let s = &src.planes[n];
        let d = &mut dst.planes[n];
        let lines = s.lines.min(d.lines);
        let step = s.pixel_pitch.max(1);
        if s.visible_pitch < step {
            continue;
        }
        for y in 0..lines {
            let row = y * d.pitch;
            let last_src = row + s.visible_pitch - step;
            let mut x = s.visible_pitch;
            while x < d.visible_pitch {
                let dst_pos = row + x;
                if last_src + step <= d.pixels.len() && dst_pos + step <= d.pixels.len() {
                    let mut tmp = [0u8; 8];
                    let copy_len = step.min(tmp.len());
                    tmp[..copy_len].copy_from_slice(&d.pixels[last_src..last_src + copy_len]);
                    d.pixels[dst_pos..dst_pos + copy_len].copy_from_slice(&tmp[..copy_len]);
                }
                x += step;
            }
        }
    }
}

/// Ports `SwapUV`.
pub fn swap_uv(dst: &mut Picture, src: &Picture) {
    if src.planes.len() >= 3 && dst.planes.len() >= 3 {
        dst.planes[0].copy_pixels_from(&src.planes[0], 0);
        dst.planes[1].copy_pixels_from(&src.planes[2], 0);
        dst.planes[2].copy_pixels_from(&src.planes[1], 0);
        if dst.planes.len() > 3 && src.planes.len() > 3 {
            dst.planes[3].copy_pixels_from(&src.planes[3], 0);
        }
    } else {
        dst.copy_pixels_from(src);
    }
}

/// Ports `Convert` (including `VLC_CODEC_RGBP` palette conversion).
#[allow(clippy::too_many_arguments)]
pub fn convert(
    ctx: &SwsContext,
    desc_in: &ChromaDescription,
    desc_out: &ChromaDescription,
    fmt_in: &VideoFormat,
    fmt_out: &VideoFormat,
    dst: &mut Picture,
    src: &Picture,
    height: u32,
    plane_count: usize,
    swap_uvi: bool,
    swap_uvo: bool,
) {
    let mut palette = [0u8; AVPALETTE_SIZE];
    let (mut src_slices, mut src_strides) =
        get_plane_slices(desc_in, fmt_in, src, plane_count, swap_uvi);

    if fmt_in.chroma == VLC_CODEC_RGBP {
        if let Some(p_palette) = src.format.palette.as_ref() {
            for (i, entry) in p_palette.entries.iter().take(AVPALETTE_COUNT).enumerate() {
                let dstp = &mut palette[i * 4..i * 4 + 4];
                if cfg!(target_endian = "big") {
                    dstp[0] = entry[3];
                    dstp[1] = entry[0];
                    dstp[2] = entry[1];
                    dstp[3] = entry[2];
                } else {
                    dstp[0] = entry[2];
                    dstp[1] = entry[1];
                    dstp[2] = entry[0];
                    dstp[3] = entry[3];
                }
            }
        }
        src_slices[1] = &palette;
        src_strides[1] = 4;
    }

    let count_out = plane_count.min(dst.planes.len()).min(4);
    let mut dst_strides = [0usize; 4];
    let mut dst_offsets = [0usize; 4];
    let mut plane_map = [0usize; 4];

    for i in 0..count_out {
        let plane_idx = if swap_uvo && (i == 1 || i == 2) && dst.planes.len() >= 3 {
            3 - i
        } else {
            i
        };
        plane_map[i] = plane_idx;
        let p = &dst.planes[plane_idx];
        let x_off = (fmt_out.x_offset as usize * desc_out.planes[i].w.num as usize)
            / desc_out.planes[i].w.den.max(1) as usize;
        let y_off = (fmt_out.y_offset as usize * desc_out.planes[i].h.num as usize)
            / desc_out.planes[i].h.den.max(1) as usize;
        dst_offsets[i] = (x_off * p.pixel_pitch + y_off * p.pitch).min(p.pixels.len());
        dst_strides[i] = p.pitch;
    }

    let mut temp_bufs: [Vec<u8>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for i in 0..count_out {
        let p = &dst.planes[plane_map[i]];
        temp_bufs[i] = p.pixels[dst_offsets[i]..].to_vec();
    }
    let (b0, rest) = temp_bufs.split_at_mut(1);
    let (b1, rest) = rest.split_at_mut(1);
    let (b2, b3) = rest.split_at_mut(1);
    let mut dst_slices: [&mut [u8]; 4] = [
        b0[0].as_mut_slice(),
        b1[0].as_mut_slice(),
        b2[0].as_mut_slice(),
        b3[0].as_mut_slice(),
    ];

    ctx.scale(
        &src_slices,
        &src_strides,
        0,
        height,
        &mut dst_slices,
        &dst_strides,
    );

    for i in 0..count_out {
        let p = &mut dst.planes[plane_map[i]];
        let off = dst_offsets[i];
        let len = p.pixels.len().saturating_sub(off);
        p.pixels[off..off + len].copy_from_slice(&temp_bufs[i][..len]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_mode_mapping_and_descriptions() {
        assert_eq!(SCALE_MODE_VALUES.len(), SCALE_MODE_DESCRIPTIONS.len());
        assert_eq!(
            ScaleMode::from_mode_int(0),
            (ScaleMode::FastBilinear, sws_flags::SWS_FAST_BILINEAR, 0)
        );
        assert_eq!(
            ScaleMode::from_mode_int(9),
            (ScaleMode::Lanczos, sws_flags::SWS_LANCZOS, 9)
        );
        assert_eq!(
            ScaleMode::from_mode_int(999),
            (ScaleMode::Bicubic, sws_flags::SWS_BICUBIC, 2)
        );
        assert_eq!(ScaleMode::Bicubic.description(), "Bicubic (good quality)");
        assert_eq!(get_colorspace_name(VideoColorSpace::Bt709), "BT709");
        assert_eq!(get_colorspace_name(VideoColorSpace::Undef), "Undefined");
    }

    #[test]
    fn get_parameters_and_alpha_handling() {
        let mut fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 64, 48);
        let fmt_yv12 = VideoFormat::new(VLC_CODEC_YV12, 64, 48);
        let cfg = get_parameters(&fmt_i420, &fmt_yv12, sws_flags::SWS_BICUBIC).unwrap();
        assert!(cfg.copy);
        assert!(!cfg.swap_uvi);
        assert!(cfg.swap_uvo);
        assert!(!cfg.has_a);
        assert!(!cfg.add_a);

        let fmt_rgba = VideoFormat::new(VLC_CODEC_RGBA, 64, 48);
        let cfg_add_a = get_parameters(&fmt_i420, &fmt_rgba, sws_flags::SWS_BILINEAR).unwrap();
        assert!(cfg_add_a.add_a);
        assert!(!cfg_add_a.has_a);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert_ne!(cfg_add_a.sws_flags & sws_flags::SWS_ACCURATE_RND, 0);

        fmt_i420.chroma = VlcFourcc::from_bytes(*b"ZZZZ");
        assert!(get_parameters(&fmt_i420, &fmt_rgba, 0).is_err());
    }

    #[test]
    fn probe_chroma_populates_conversions() {
        let entries = probe_chroma();
        assert!(!entries.is_empty());
        assert!(entries.iter().all(|e| e.from != e.to && e.cost_factor == COST_FACTOR));
        assert!(entries.iter().any(|e| {
            ((e.from == VLC_CODEC_I420 && e.to == VLC_CODEC_RGBA)
                || (e.from == VLC_CODEC_RGBA && e.to == VLC_CODEC_I420))
                && e.two_way
        }));
        assert!(entries
            .iter()
            .any(|e| e.from == VLC_CODEC_RGBP && !e.two_way));
    }

    #[test]
    fn filter_uv_swap_alpha_injection_and_small_width_extend() {
        // 1) I420 -> YV12 copy with UV swap
        let fmt_in = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let fmt_out = VideoFormat::new(VLC_CODEC_YV12, 4, 4);
        let mut sws = SwScaleFilter::open(fmt_in.clone(), fmt_out, 1, false).unwrap();
        assert!(sws.extend_factor >= 8);
        let mut pic_in = Picture::new(VLC_CODEC_I420, 4, 4).unwrap();
        pic_in.planes[0].pixels.fill(100);
        pic_in.planes[1].pixels.fill(50);
        pic_in.planes[2].pixels.fill(200);
        pic_in.date = 123_456;
        let out = sws.filter(pic_in).unwrap();
        assert_eq!(out.date, 123_456);
        assert_eq!(out.planes[1].pixels, vec![200; 4]);
        assert_eq!(out.planes[2].pixels, vec![50; 4]);

        // 2) RGBA -> BGRA scaling with separate alpha plane (`ctxA`)
        let fmt_rgba = VideoFormat::new(VLC_CODEC_RGBA, 32, 32);
        let fmt_bgra = VideoFormat::new(VLC_CODEC_BGRA, 16, 16);
        let mut alpha_filter = SwScaleFilter::open(fmt_rgba, fmt_bgra, 1, true).unwrap();
        assert!(alpha_filter.ctx_a.is_some());
        // Non-homothetic SAR adjustment check: 32x32 -> 16x16 is homothetic (1:1).
        assert_eq!((alpha_filter.fmt_out.sar_num, alpha_filter.fmt_out.sar_den), (1, 1));
        let mut rgba_pic = Picture::new(VLC_CODEC_RGBA, 32, 32).unwrap();
        for px in rgba_pic.planes[0].pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&[10, 20, 30, 128]);
        }
        let bgra_out = alpha_filter.filter(rgba_pic).unwrap();
        assert_eq!(bgra_out.planes[0].pixels[0], 30);
        assert_eq!(bgra_out.planes[0].pixels[1], 20);
        assert_eq!(bgra_out.planes[0].pixels[2], 10);
        assert_eq!(bgra_out.planes[0].pixels[3], 128);
    }

    #[test]
    fn yuvj411p_full_range_round_trip() {
        assert!(CHROMA_TABLE.iter().any(|e| {
            e.chroma == VLC_CODEC_I411
                && e.chroma_id == AvPixelFormat::Yuvj411p
                && e.range == VideoColorRange::Full
        }));

        let w = 8u32;
        let h = 4u32;
        let y_src = vec![200u8; (w * h) as usize];
        let u_src = vec![128u8; ((w / 4) * h) as usize];
        let v_src = vec![128u8; ((w / 4) * h) as usize];
        let mut rgb_buf = vec![0u8; (w * h * 3) as usize];

        let to_rgb = SwsContext::new(
            w,
            h,
            AvPixelFormat::Yuvj411p,
            w,
            h,
            AvPixelFormat::Rgb24,
            sws_flags::SWS_POINT,
        )
        .unwrap();
        let src_slices: [&[u8]; 4] = [&y_src, &u_src, &v_src, &[]];
        let src_strides = [w as usize, (w / 4) as usize, (w / 4) as usize, 0];
        let mut dst_slices: [&mut [u8]; 4] = [&mut rgb_buf, &mut [], &mut [], &mut []];
        let dst_strides = [(w * 3) as usize, 0, 0, 0];
        to_rgb.scale(&src_slices, &src_strides, 0, h, &mut dst_slices, &dst_strides);
        assert!(rgb_buf.iter().all(|&b| (b as i32 - 200).abs() <= 1));

        let to_yuv = SwsContext::new(
            w,
            h,
            AvPixelFormat::Rgb24,
            w,
            h,
            AvPixelFormat::Yuvj411p,
            sws_flags::SWS_POINT,
        )
        .unwrap();
        let mut y_dst = vec![0u8; (w * h) as usize];
        let mut u_dst = vec![0u8; ((w / 4) * h) as usize];
        let mut v_dst = vec![0u8; ((w / 4) * h) as usize];
        let rgb_slices: [&[u8]; 4] = [&rgb_buf, &[], &[], &[]];
        let rgb_strides = [(w * 3) as usize, 0, 0, 0];
        let mut yuv_slices: [&mut [u8]; 4] = [&mut y_dst, &mut u_dst, &mut v_dst, &mut []];
        let yuv_strides = [w as usize, (w / 4) as usize, (w / 4) as usize, 0];
        to_yuv.scale(&rgb_slices, &rgb_strides, 0, h, &mut yuv_slices, &yuv_strides);
        assert!(y_dst.iter().all(|&y| (y as i32 - 200).abs() <= 1));
        assert!(u_dst.iter().all(|&u| (u as i32 - 128).abs() <= 1));
        assert!(v_dst.iter().all(|&v| (v as i32 - 128).abs() <= 1));
    }
}
