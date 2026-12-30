//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/interop_sw.c`.
//!
//! Software OpenGL video format interop / texture converter supporting
//! common upload (with optional `GL_EXT_unpack_subimage` or 4-byte aligned
//! staging buffer), OpenGL 3.0+ double-buffered Pixel Buffer Objects (PBO),
//! YUV/RGB/XYZ12 texture format negotiation, and chroma fallback selection.
//!
//! Upstream provenance: `modules/video_output/opengl/interop_sw.c`
//! Copyright (C) 2016, 2017 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of picture planes supported by VLC (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Number of double-buffered PBO display pictures (`PBO_DISPLAY_COUNT`).
pub const PBO_DISPLAY_COUNT: usize = 2;

/// Upstream VLC module metadata constants.
pub const MODULE_DESCRIPTION: &str = "Software OpenGL interop";
pub const MODULE_CAPABILITY: &str = "opengl sw interop";
pub const MODULE_PRIORITY_SW: i32 = 1;
pub const MODULE_PRIORITY_PBO: i32 = 2;
pub const MODULE_SHORTCUT_SW: &str = "sw";
pub const MODULE_SHORTCUT_PBO: &str = "pbo";

/// OpenGL constants used by `interop_sw`.
pub mod gl {
    pub const NO_ERROR: u32 = 0x0000;
    pub const INVALID_ENUM: u32 = 0x0500;
    pub const INVALID_VALUE: u32 = 0x0501;
    pub const INVALID_OPERATION: u32 = 0x0502;
    pub const OUT_OF_MEMORY: u32 = 0x0505;
    pub const INVALID_FRAMEBUFFER_OPERATION: u32 = 0x0506;

    pub const TEXTURE_2D: u32 = 0x0DE1;
    pub const UNPACK_ROW_LENGTH: u32 = 0x0CF2;
    pub const UNPACK_ALIGNMENT: u32 = 0x0CF5;

    pub const UNSIGNED_BYTE: u32 = 0x1401;
    pub const UNSIGNED_SHORT: u32 = 0x1403;
    pub const HALF_FLOAT: u32 = 0x140B;

    pub const RED: u32 = 0x1903;
    pub const RGB: u32 = 0x1907;
    pub const RGBA: u32 = 0x1908;
    pub const LUMINANCE: u32 = 0x1909;
    pub const LUMINANCE_ALPHA: u32 = 0x190A;

    pub const VERSION: u32 = 0x1F02;
    pub const EXTENSIONS: u32 = 0x1F03;

    pub const NEAREST: i32 = 0x2600;
    pub const LINEAR: i32 = 0x2601;
    pub const TEXTURE_MAG_FILTER: u32 = 0x2800;
    pub const TEXTURE_MIN_FILTER: u32 = 0x2801;

    pub const LUMINANCE16: i32 = 0x8042;
    pub const LUMINANCE16_ALPHA16: i32 = 0x8048;
    pub const BGR: u32 = 0x80E0;
    pub const BGRA: u32 = 0x80E1;

    pub const MAJOR_VERSION: u32 = 0x821B;
    pub const NUM_EXTENSIONS: u32 = 0x821D;

    pub const RG: u32 = 0x8227;
    pub const RG_INTEGER: u32 = 0x8228;
    pub const R8: i32 = 0x8229;
    pub const R16: i32 = 0x822A;
    pub const RG8: i32 = 0x822B;
    pub const RG16: i32 = 0x822C;
    pub const R16F: i32 = 0x822D;
    pub const R16UI: i32 = 0x8234;
    pub const RG16UI: i32 = 0x823A;

    pub const TEXTURE0: u32 = 0x84C0;
    pub const TEXTURE1: u32 = 0x84C1;
    pub const MAX_TEXTURE_IMAGE_UNITS: u32 = 0x8872;
    pub const DYNAMIC_DRAW: u32 = 0x88E8;
    pub const PIXEL_UNPACK_BUFFER: u32 = 0x88EC;
    pub const RED_INTEGER: u32 = 0x8D94;
}

/// Canonical VLC codec FourCC constants referenced by `interop_sw`.
pub mod fourcc {
    use crate::prelude::VlcFourcc;

    pub const I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
    pub const I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
    pub const YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
    pub const I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
    pub const I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
    pub const I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
    pub const I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
    pub const I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
    pub const I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
    pub const I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
    pub const I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
    pub const I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");

    pub const I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
    pub const I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
    pub const I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
    pub const I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
    pub const I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
    pub const I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
    pub const I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
    pub const I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
    pub const I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

    pub const I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
    pub const I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
    pub const I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
    pub const I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
    pub const I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
    pub const I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
    pub const I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
    pub const I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
    pub const I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
    pub const I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

    pub const YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
    pub const YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
    pub const YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
    pub const YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
    pub const YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
    pub const YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
    pub const YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");

    pub const NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
    pub const NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
    pub const NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
    pub const NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
    pub const NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
    pub const NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
    pub const P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
    pub const P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
    pub const P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
    pub const P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
    pub const P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

    pub const UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
    pub const VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
    pub const YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
    pub const YUV2: VlcFourcc = VlcFourcc::from_bytes(*b"yuv2");
    pub const YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
    pub const Y211: VlcFourcc = VlcFourcc::from_bytes(*b"Y211");
    pub const V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
    pub const Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
    pub const Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
    pub const Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
    pub const Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
    pub const VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
    pub const VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

    pub const XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
    pub const RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
    pub const BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
    pub const XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
    pub const RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
    pub const BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
    pub const RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
    pub const RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
    pub const BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
    pub const BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
    pub const RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
    pub const RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
    pub const BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
    pub const BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
    pub const RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
    pub const RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
    pub const BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
    pub const RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
    pub const ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
    pub const BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
    pub const ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
    pub const RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
    pub const RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");

    pub const GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
    pub const GBRA_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GB08");

    pub const GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
    pub const GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
    pub const GREY_10B: VlcFourcc = VlcFourcc::from_bytes(*b"G0FB");
    pub const GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
    pub const GREY_12B: VlcFourcc = VlcFourcc::from_bytes(*b"G2FB");
    pub const GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
    pub const GREY_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GRFB");

    pub const XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
    pub const XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");
}

/// OpenGL API flavor (`enum vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Applies a vertical flip (`ORIENT_VFLIP(orient) = orient ^ 2`), matching
    /// `video_format_TransformBy(..., TRANSFORM_VFLIP)`.
    pub const fn transform_vflip(self) -> Self {
        match (self as u8) ^ 2 {
            0 => Self::TopLeft,
            1 => Self::TopRight,
            2 => Self::BottomLeft,
            3 => Self::BottomRight,
            4 => Self::LeftTop,
            5 => Self::LeftBottom,
            6 => Self::RightTop,
            _ => Self::RightBottom,
        }
    }
}

/// Minimal `video_format_t` representation required by OpenGL software interop.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub has_palette: bool,
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            has_palette: false,
            orientation: VideoOrientation::TopLeft,
            space: VideoColorSpace::Undef,
        }
    }
}

/// Description of a single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: i32,
    pub pitch: i32,
    pub pixel_pitch: i32,
    pub visible_lines: i32,
    pub visible_pitch: i32,
}

/// Software picture buffer passed into `update_textures` (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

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

/// Per-plane rational scaling (`w`, `h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaneRatio {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma metadata (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: ChromaSubtype,
    pub plane_count: usize,
    pub planes: [PlaneRatio; 4],
    pub pixel_size: usize,
    pub pixel_bits: u32,
}

impl ChromaDescription {
    pub const fn is_yuv(&self) -> bool {
        matches!(
            self.subtype,
            ChromaSubtype::Yuv444
                | ChromaSubtype::Yuv440
                | ChromaSubtype::Yuv422
                | ChromaSubtype::Yuv420
                | ChromaSubtype::Yuv410
                | ChromaSubtype::Yuv411
                | ChromaSubtype::Yuv211
        )
    }
}

const fn ratio(num: u32, den: u32) -> VlcRational {
    VlcRational::new(num, den)
}

const fn pr(wn: u32, wd: u32, hn: u32, hd: u32) -> PlaneRatio {
    PlaneRatio {
        w: ratio(wn, wd),
        h: ratio(hn, hd),
    }
}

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
        planes: [
            pr(1, 1, 1, 1),
            pr(1, w_den, 1, h_den),
            pr(1, w_den, 1, h_den),
            pr(1, 1, 1, 1),
        ],
        pixel_size: ((bits + 7) / 8) as usize,
        pixel_bits: bits,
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
        planes: [
            pr(1, 1, 1, 1),
            pr(2, w_den, 1, h_den),
            pr(0, 1, 0, 1),
            pr(0, 1, 0, 1),
        ],
        pixel_size: ((bits + 7) / 8) as usize,
        pixel_bits: bits,
    }
}

const fn packed_desc(
    fcc: VlcFourcc,
    subtype: ChromaSubtype,
    pixel_size: usize,
    pixel_bits: u32,
) -> ChromaDescription {
    ChromaDescription {
        fcc,
        subtype,
        plane_count: 1,
        planes: [
            pr(1, 1, 1, 1),
            pr(0, 1, 0, 1),
            pr(0, 1, 0, 1),
            pr(0, 1, 0, 1),
        ],
        pixel_size,
        pixel_bits,
    }
}

/// Looks up the chroma description for a software pixel format (`vlc_fourcc_GetChromaDescription`).
pub fn get_chroma_description(fcc: VlcFourcc) -> Option<ChromaDescription> {
    use ChromaSubtype::*;
    let d = match fcc {
        fourcc::I411 => planar_desc(fcc, Yuv411, 3, 4, 1, 8),
        fourcc::I410 => planar_desc(fcc, Yuv410, 3, 4, 4, 8),
        fourcc::I420 | fourcc::YV12 => planar_desc(fcc, Yuv420, 3, 2, 2, 8),
        fourcc::NV12 | fourcc::NV21 => semiplanar_desc(fcc, Yuv420, 2, 2, 8),
        fourcc::I422 => planar_desc(fcc, Yuv422, 3, 2, 1, 8),
        fourcc::NV16 | fourcc::NV61 => semiplanar_desc(fcc, Yuv422, 2, 1, 8),
        fourcc::I440 => planar_desc(fcc, Yuv440, 3, 1, 2, 8),
        fourcc::I444 => planar_desc(fcc, Yuv444, 3, 1, 1, 8),
        fourcc::NV24 | fourcc::NV42 => semiplanar_desc(fcc, Yuv444, 1, 1, 8),
        fourcc::YUVA => planar_desc(fcc, Yuv444, 4, 1, 1, 8),
        fourcc::YUV420A => planar_desc(fcc, Yuv420, 4, 2, 2, 8),
        fourcc::YUV422A => planar_desc(fcc, Yuv422, 4, 2, 1, 8),

        fourcc::I420_9L | fourcc::I420_9B => planar_desc(fcc, Yuv420, 3, 2, 2, 9),
        fourcc::I420_10L | fourcc::I420_10B => planar_desc(fcc, Yuv420, 3, 2, 2, 10),
        fourcc::I420_12L | fourcc::I420_12B => planar_desc(fcc, Yuv420, 3, 2, 2, 12),
        fourcc::I420_16L | fourcc::I420_16B => planar_desc(fcc, Yuv420, 3, 2, 2, 16),

        fourcc::I422_9L | fourcc::I422_9B => planar_desc(fcc, Yuv422, 3, 2, 1, 9),
        fourcc::I422_10L | fourcc::I422_10B => planar_desc(fcc, Yuv422, 3, 2, 1, 10),
        fourcc::I422_12L | fourcc::I422_12B => planar_desc(fcc, Yuv422, 3, 2, 1, 12),
        fourcc::I422_16L | fourcc::I422_16B => planar_desc(fcc, Yuv422, 3, 2, 1, 16),

        fourcc::I444_9L | fourcc::I444_9B => planar_desc(fcc, Yuv444, 3, 1, 1, 9),
        fourcc::I444_10L | fourcc::I444_10B => planar_desc(fcc, Yuv444, 3, 1, 1, 10),
        fourcc::I444_12L | fourcc::I444_12B => planar_desc(fcc, Yuv444, 3, 1, 1, 12),
        fourcc::I444_16L | fourcc::I444_16B => planar_desc(fcc, Yuv444, 3, 1, 1, 16),

        fourcc::YUVA_444_10L | fourcc::YUVA_444_10B => planar_desc(fcc, Yuv444, 4, 1, 1, 10),
        fourcc::YUVA_444_12L | fourcc::YUVA_444_12B => planar_desc(fcc, Yuv444, 4, 1, 1, 12),

        fourcc::P010 => semiplanar_desc(fcc, Yuv420, 2, 2, 10),
        fourcc::P012 => semiplanar_desc(fcc, Yuv420, 2, 2, 12),
        fourcc::P016 => semiplanar_desc(fcc, Yuv420, 2, 2, 16),
        fourcc::P210 => semiplanar_desc(fcc, Yuv422, 2, 1, 10),
        fourcc::P410 => semiplanar_desc(fcc, Yuv444, 1, 1, 10),

        fourcc::V308 => packed_desc(fcc, Yuv444, 1, 24),
        fourcc::YUYV | fourcc::YVYU | fourcc::UYVY | fourcc::VYUY | fourcc::YUV2 => {
            packed_desc(fcc, Yuv422, 2, 16)
        }
        fourcc::VUYA | fourcc::VUYX => packed_desc(fcc, Yuv444, 4, 32),
        fourcc::Y210 => packed_desc(fcc, Yuv422, 4, 32),
        fourcc::Y212 => packed_desc(fcc, Yuv422, 4, 32),
        fourcc::Y410 => packed_desc(fcc, Yuv444, 4, 32),
        fourcc::Y412 => packed_desc(fcc, Yuv444, 8, 64),
        fourcc::Y211 => ChromaDescription {
            fcc,
            subtype: Yuv211,
            plane_count: 1,
            planes: [
                pr(1, 4, 1, 1),
                pr(0, 1, 0, 1),
                pr(0, 1, 0, 1),
                pr(0, 1, 0, 1),
            ],
            pixel_size: 4,
            pixel_bits: 32,
        },

        fourcc::GBR_PLANAR => planar_desc(fcc, Rgb, 3, 1, 1, 8),
        fourcc::GBRA_PLANAR => planar_desc(fcc, Rgb, 4, 1, 1, 8),

        fourcc::RGB233 | fourcc::BGR233 | fourcc::RGB332 => packed_desc(fcc, Rgb, 1, 8),
        fourcc::RGB555BE | fourcc::RGB555LE | fourcc::BGR555LE | fourcc::BGR555BE => {
            packed_desc(fcc, Rgb, 2, 15)
        }
        fourcc::RGB565LE | fourcc::RGB565BE | fourcc::BGR565LE | fourcc::BGR565BE => {
            packed_desc(fcc, Rgb, 2, 16)
        }
        fourcc::RGB24 | fourcc::BGR24 => packed_desc(fcc, Rgb, 3, 24),
        fourcc::RGBX
        | fourcc::XRGB
        | fourcc::BGRX
        | fourcc::XBGR
        | fourcc::RGBA
        | fourcc::ARGB
        | fourcc::BGRA
        | fourcc::ABGR
        | fourcc::RGBA10LE => packed_desc(fcc, Rgb, 4, 32),
        fourcc::RGBA64 => packed_desc(fcc, Rgb, 8, 64),

        fourcc::GREY => packed_desc(fcc, Grey, 1, 8),
        fourcc::GREY_10L | fourcc::GREY_10B => packed_desc(fcc, Grey, 2, 10),
        fourcc::GREY_12L | fourcc::GREY_12B => packed_desc(fcc, Grey, 2, 12),
        fourcc::GREY_16L | fourcc::GREY_16B => packed_desc(fcc, Grey, 2, 16),

        fourcc::XYZ_12L | fourcc::XYZ_12B => packed_desc(fcc, Other, 6, 48),
        _ => return None,
    };
    Some(d)
}

/// Returns `true` if `fcc` represents a YUV chroma (`vlc_fourcc_IsYUV`).
pub fn is_yuv_chroma(fcc: VlcFourcc) -> bool {
    get_chroma_description(fcc).is_some_and(|d| d.is_yuv())
}

/// Returns ordered YUV fallback chromas (`vlc_fourcc_GetYUVFallback`).
pub fn get_yuv_fallback(fcc: VlcFourcc) -> Vec<VlcFourcc> {
    if !is_yuv_chroma(fcc) {
        return Vec::new();
    }
    let mut fallbacks = vec![
        fourcc::I420,
        fourcc::YV12,
        fourcc::NV12,
        fourcc::I422,
        fourcc::I444,
        fourcc::YUYV,
        fourcc::UYVY,
    ];
    fallbacks.retain(|&c| c != fcc);
    fallbacks
}

/// Returns ordered RGB fallback chromas (`vlc_fourcc_GetRGBFallback`).
pub fn get_rgb_fallback(fcc: VlcFourcc) -> Vec<VlcFourcc> {
    if is_yuv_chroma(fcc) {
        return Vec::new();
    }
    let mut fallbacks = vec![fourcc::RGBA, fourcc::BGRA, fourcc::RGB24, fourcc::BGR24];
    fallbacks.retain(|&c| c != fcc);
    fallbacks
}

/// OpenGL texture plane configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcGlTexCfg {
    pub w: VlcRational,
    pub h: VlcRational,
    pub internal: i32,
    pub format: u32,
    pub ty: u32,
}

/// Texture update strategy selected during interop initialization.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InteropMode {
    Common,
    Pbo,
}

/// PBO buffer bookkeeping (`picture_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PboPictureSys {
    pub buffers: [u32; PICTURE_PLANE_MAX],
    pub bytes: [usize; PICTURE_PLANE_MAX],
    pub plane_count: usize,
}

/// PBO-backed display picture metadata (`picture_t` in `priv->pbo.display_pics`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PboDisplayPic {
    pub sys: PboPictureSys,
    pub planes: Vec<Plane>,
}

/// Safe OpenGL backend abstraction corresponding to `OPENGL_VTABLE_F`,
/// `vlc_gl_extension_vt`, and `vlc_gl_interop_GetTexFormatSize`.
pub trait GlBackend {
    fn api_type(&self) -> GlApiType;
    fn get_error(&mut self) -> u32;
    fn get_integer(&mut self, pname: u32) -> i32;
    fn get_string(&mut self, name: u32) -> Option<String>;
    fn get_stringi(&mut self, name: u32, index: u32) -> Option<String>;
    fn active_texture(&mut self, texture: u32);
    fn bind_texture(&mut self, target: u32, texture: u32);
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
        pixels: Option<&[u8]>,
    );
    #[allow(clippy::too_many_arguments)]
    fn tex_sub_image_2d(
        &mut self,
        target: u32,
        level: i32,
        xoffset: i32,
        yoffset: i32,
        width: i32,
        height: i32,
        format: u32,
        ty: u32,
        pixels: Option<&[u8]>,
    );
    fn bind_buffer(&mut self, target: u32, buffer: u32);
    fn buffer_data(&mut self, target: u32, size: usize, data: Option<&[u8]>, usage: u32);
    fn buffer_sub_data(&mut self, target: u32, offset: usize, data: &[u8]);
    fn delete_buffers(&mut self, buffers: &[u32]);
    fn generate_buffers(&mut self, count: usize) -> Vec<u32>;
    fn pixel_storei(&mut self, pname: u32, param: i32);
    fn tex_parameteri(&mut self, target: u32, pname: u32, param: i32);

    /// Whether `glBufferData` and `glBufferSubData` pointers are available.
    fn supports_pbo_functions(&self) -> bool {
        true
    }

    /// Queries effective bits-per-texel (`vlc_gl_interop_GetTexFormatSize`).
    fn get_tex_format_size(&mut self, target: u32, format: u32, internal: i32, ty: u32) -> i32;

    fn log_debug(&mut self, _msg: &str) {}
    fn log_warn(&mut self, _msg: &str) {}
    fn log_error(&mut self, _msg: &str) {}
}

/// Internal state of the software OpenGL interop (`struct priv`).
#[derive(Debug, Clone, Default)]
pub struct InteropSwPriv {
    pub has_gl_3: bool,
    pub has_texture_rg: bool,
    pub has_texture_integer: bool,
    pub has_unpack_subimage: bool,
    pub unsigned_sampler: bool,
    pub texture_temp_buf: Vec<u8>,
    pub pbo_display_pics: Vec<PboDisplayPic>,
    pub pbo_display_idx: usize,
}

/// Software OpenGL interop instance (`struct vlc_gl_interop` + `priv`).
#[derive(Debug, Clone)]
pub struct VlcGlInteropSw {
    pub tex_target: u32,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub mode: InteropMode,
    pub priv_data: InteropSwPriv,
}

/// Checks if space-separated `tokens` contains exact token `target` (`vlc_gl_StrHasToken`).
pub fn gl_str_has_token(tokens: &str, target: &str) -> bool {
    if target.is_empty() {
        return false;
    }
    tokens.split(' ').any(|tok| tok == target)
}

/// Queries OpenGL major version, draining any GL errors (`vlc_gl_GetVersionMajor`).
pub fn gl_get_version_major(backend: &mut dyn GlBackend) -> u32 {
    let mut version = backend.get_integer(gl::MAJOR_VERSION);
    let mut error = backend.get_error();
    if error != gl::NO_ERROR {
        version = 2;
    }
    while error != gl::NO_ERROR {
        error = backend.get_error();
    }
    if version < 0 { 0 } else { version as u32 }
}

/// Checks whether the GL context advertises `name` (`vlc_gl_HasExtension`).
pub fn gl_has_extension(backend: &mut dyn GlBackend, version_major: u32, name: &str) -> bool {
    if version_major >= 3 {
        let count = backend.get_integer(gl::NUM_EXTENSIONS);
        if count > 0 {
            for i in 0..(count as u32) {
                if backend.get_stringi(gl::EXTENSIONS, i).as_deref() == Some(name) {
                    return true;
                }
            }
            return false;
        }
    }
    backend
        .get_string(gl::EXTENSIONS)
        .is_some_and(|exts| gl_str_has_token(&exts, name))
}

/// Asserts `glGetError() == GL_NO_ERROR` and returns an error on GL failure (`GL_ASSERT_NOERROR`).
fn gl_check_no_error(backend: &mut dyn GlBackend) -> VlcResult<()> {
    match backend.get_error() {
        gl::NO_ERROR => Ok(()),
        gl::INVALID_ENUM => Err(VlcError::Generic("GL_INVALID_ENUM".to_string())),
        gl::INVALID_VALUE => Err(VlcError::Generic("GL_INVALID_VALUE".to_string())),
        gl::INVALID_OPERATION => Err(VlcError::Generic("GL_INVALID_OPERATION".to_string())),
        gl::INVALID_FRAMEBUFFER_OPERATION => {
            Err(VlcError::Generic("GL_INVALID_FRAMEBUFFER_OPERATION".to_string()))
        }
        gl::OUT_OF_MEMORY => Err(VlcError::NoMem),
        other => Err(VlcError::Generic(format!("GL_UNKNOWN_ERROR(0x{other:x})"))),
    }
}

/// Aligns `x` up to the next multiple of `align` (power of two), matching `vlc_align`.
#[inline]
pub const fn vlc_align(x: usize, align: usize) -> usize {
    (x + align - 1) & !(align - 1)
}

/// Divides a rational scaling factor by 2 (`DivideRationalByTwo`).
#[inline]
pub fn divide_rational_by_two(r: &mut VlcRational) {
    if r.num % 2 == 0 {
        r.num /= 2;
    } else {
        r.den *= 2;
    }
}

/// GNU `strverscmp` comparison for OpenGL version strings (e.g. `"3.0"`).
pub fn strverscmp(s1: &str, s2: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;

    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    let min_len = b1.len().min(b2.len());
    let mut i = 0usize;
    while i < min_len && b1[i] == b2[i] {
        i += 1;
    }
    if i == b1.len() && i == b2.len() {
        return Ordering::Equal;
    }

    let c1 = b1.get(i).copied().unwrap_or(0);
    let c2 = b2.get(i).copied().unwrap_or(0);

    let mut start = i;
    while start > 0 && b1[start - 1].is_ascii_digit() {
        start -= 1;
    }

    let in_digits = start < i || (c1.is_ascii_digit() && c2.is_ascii_digit());
    if !in_digits {
        return c1.cmp(&c2);
    }

    let leading_zero = if start < i {
        b1[start] == b'0'
    } else {
        c1 == b'0' || c2 == b'0'
    };
    if leading_zero {
        return c1.cmp(&c2);
    }

    let len1 = b1[start..].iter().take_while(|b| b.is_ascii_digit()).count();
    let len2 = b2[start..].iter().take_while(|b| b.is_ascii_digit()).count();
    match len1.cmp(&len2) {
        Ordering::Equal => c1.cmp(&c2),
        ord => ord,
    }
}

/// Computes `plane_t` layouts for `fmt` (mirroring `picture_Setup`).
fn setup_planes_for_format(fmt: &VideoFormat) -> VlcResult<Vec<Plane>> {
    let desc = get_chroma_description(fmt.chroma)
        .ok_or_else(|| VlcError::Unsupported(format!("unknown chroma {}", fmt.chroma)))?;
    if desc.plane_count == 0 {
        return Err(VlcError::Unsupported("opaque chroma has no software planes".to_string()));
    }
    let width = i32::try_from(fmt.width).map_err(|_| VlcError::InvalidArg("width overflow".into()))?;
    let height = i32::try_from(fmt.height).map_err(|_| VlcError::InvalidArg("height overflow".into()))?;
    if width <= 0 || height <= 0 {
        return Err(VlcError::InvalidArg("picture dimensions must be positive".to_string()));
    }

    let mut planes = Vec::with_capacity(desc.plane_count);
    for idx in 0..desc.plane_count {
        let ratio = desc.planes[idx];
        let p_w = ((width as u64) * (ratio.w.num as u64)).div_ceil(ratio.w.den as u64);
        let p_h = ((height as u64) * (ratio.h.num as u64)).div_ceil(ratio.h.den as u64);
        let pixel_pitch = desc.pixel_size as i32;
        let pitch = p_w
            .checked_mul(pixel_pitch as u64)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| VlcError::InvalidArg("plane pitch overflow".into()))?;
        let lines = i32::try_from(p_h).map_err(|_| VlcError::InvalidArg("plane lines overflow".into()))?;
        planes.push(Plane {
            pixels: Vec::new(),
            lines,
            pitch,
            pixel_pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        });
    }
    Ok(planes)
}

#[derive(Copy, Clone)]
struct InteropFormatEntry {
    intfmt: i32,
    fmt: u32,
    plane2_intfmt: i32,
    plane2_fmt: u32,
    ty: u32,
    plane2_ty: u32,
}

const YUV_FORMATS: [InteropFormatEntry; 4] = [
    // 3 and 4 planes, 8-bit pixels
    InteropFormatEntry {
        intfmt: gl::R8,
        fmt: gl::RED,
        plane2_intfmt: 0,
        plane2_fmt: 0,
        ty: gl::UNSIGNED_BYTE,
        plane2_ty: 0,
    },
    // 3 and 4 planes, 16-bit pixels
    InteropFormatEntry {
        intfmt: gl::R16,
        fmt: gl::RED,
        plane2_intfmt: 0,
        plane2_fmt: 0,
        ty: gl::UNSIGNED_SHORT,
        plane2_ty: 0,
    },
    // 2 planes, 8-bit pixels
    InteropFormatEntry {
        intfmt: gl::R8,
        fmt: gl::RED,
        plane2_intfmt: gl::RG8,
        plane2_fmt: gl::RG,
        ty: gl::UNSIGNED_BYTE,
        plane2_ty: gl::UNSIGNED_BYTE,
    },
    // 2 planes, 16-bit pixels
    InteropFormatEntry {
        intfmt: gl::R16,
        fmt: gl::RED,
        plane2_intfmt: gl::RG16,
        plane2_fmt: gl::RG,
        ty: gl::UNSIGNED_SHORT,
        plane2_ty: gl::UNSIGNED_SHORT,
    },
];

/// Adapts requested OpenGL internalformat / format / type to the active GL/GLES
/// profile and extension set (`fixGLFormat`).
pub fn fix_gl_format(
    priv_data: &InteropSwPriv,
    backend: &mut dyn GlBackend,
    pixel_size: usize,
    intfmt: &mut i32,
    fmt: &mut u32,
    ty: &mut u32,
) -> bool {
    if *intfmt == 0 {
        return true;
    }

    let api = backend.api_type();
    let (gl3, gl2, gles3, gles2) = if priv_data.has_gl_3 {
        (api == GlApiType::OpenGl, false, api == GlApiType::OpenGlEs2, false)
    } else {
        (false, api == GlApiType::OpenGl, false, api == GlApiType::OpenGlEs2)
    };

    if gles3 {
        match *intfmt {
            gl::R8 | gl::RG8 => {}
            gl::R16 => {
                if priv_data.has_texture_integer {
                    backend.log_debug("fallback to GL_R16UI");
                    *intfmt = gl::R16UI;
                    *fmt = gl::RED_INTEGER;
                }
                if backend.get_tex_format_size(gl::TEXTURE_2D, *fmt, *intfmt, *ty) != 16 {
                    backend.log_debug("fallback to GL_R16F");
                    *intfmt = gl::R16F;
                    *fmt = gl::RED;
                    *ty = gl::HALF_FLOAT;
                }
            }
            gl::RG16 => {
                if priv_data.has_texture_integer {
                    backend.log_debug("fallback to GL_RG16UI");
                    *intfmt = gl::RG16UI;
                    *fmt = gl::RED_INTEGER;
                }
            }
            _ => return false,
        }
    } else if gles2 && priv_data.has_texture_rg {
        match *intfmt {
            gl::R8 => {
                backend.log_debug("fallback to GL_RED");
                *intfmt = gl::RED as i32;
                *fmt = gl::RED;
            }
            gl::RG8 => {
                backend.log_debug("fallback to GL_RG");
                *intfmt = gl::RG as i32;
                *fmt = gl::RG;
            }
            gl::R16 | gl::RG16 => return false,
            _ => return false,
        }
    } else if gles2 || (gl2 && !priv_data.has_texture_rg) {
        match *intfmt {
            gl::R8 => {
                backend.log_debug("fallback to GL_LUMINANCE");
                *intfmt = gl::LUMINANCE as i32;
                *fmt = gl::LUMINANCE;
            }
            gl::R16 => {
                if gles2 {
                    return false;
                }
                backend.log_debug("fallback to GL_LUMINANCE16");
                *intfmt = gl::LUMINANCE16;
                *fmt = gl::LUMINANCE;
            }
            gl::RG8 => {
                backend.log_debug("fallback to GL_LUMINANCE_ALPHA");
                *intfmt = gl::LUMINANCE_ALPHA as i32;
                *fmt = gl::LUMINANCE_ALPHA;
            }
            gl::RG16 => {
                if gles2 {
                    return false;
                }
                backend.log_debug("fallback to GL_LUMINANCE16_ALPHA16");
                *intfmt = gl::LUMINANCE16_ALPHA16;
                *fmt = gl::LUMINANCE_ALPHA;
            }
            _ => return false,
        }
    } else {
        let _ = gl3;
        debug_assert!(gl3 || (gl2 && priv_data.has_texture_rg));
    }

    if pixel_size == 2 && backend.get_tex_format_size(gl::TEXTURE_2D, *fmt, *intfmt, *ty) != 16 {
        return false;
    }
    true
}

impl VlcGlInteropSw {
    /// Opens software OpenGL interop without direct PBO rendering (`OpenInteropSW`).
    pub fn open_sw(fmt_in: VideoFormat, backend: &mut dyn GlBackend) -> VlcResult<Self> {
        Self::generic_init(fmt_in, backend, false)
    }

    /// Opens software OpenGL interop with direct PBO rendering enabled if supported (`OpenInteropDirectRendering`).
    pub fn open_direct_rendering(
        fmt_in: VideoFormat,
        backend: &mut dyn GlBackend,
    ) -> VlcResult<Self> {
        Self::generic_init(fmt_in, backend, true)
    }

    /// Initializes software OpenGL interop (`opengl_interop_generic_init`).
    pub fn generic_init(
        fmt_in: VideoFormat,
        backend: &mut dyn GlBackend,
        allow_dr: bool,
    ) -> VlcResult<Self> {
        let version_major = gl_get_version_major(backend);
        let api = backend.api_type();

        let has_unpack_subimage = api == GlApiType::OpenGl
            || gl_has_extension(backend, version_major, "GL_EXT_unpack_subimage");
        let has_gl_3 = version_major >= 3;
        let has_texture_rg = (api == GlApiType::OpenGl
            && gl_has_extension(backend, version_major, "GL_ARB_texture_rg"))
            || (api == GlApiType::OpenGlEs2
                && gl_has_extension(backend, version_major, "GL_EXT_texture_rg"));
        let has_texture_integer = has_gl_3
            && (api == GlApiType::OpenGl
                || gl_has_extension(backend, version_major, "GL_EXT_texture_integer"));

        let is_yuv = is_yuv_chroma(fmt_in.chroma);
        let space = if is_yuv {
            let max_texture_units = backend.get_integer(gl::MAX_TEXTURE_IMAGE_UNITS);
            if max_texture_units < 3 {
                return Err(VlcError::Unsupported(
                    "insufficient GL_MAX_TEXTURE_IMAGE_UNITS for YUV".to_string(),
                ));
            }
            fmt_in.space
        } else {
            VideoColorSpace::Undef
        };

        let mut fmt_out = fmt_in.clone();
        fmt_out.has_palette = false;
        fmt_out.orientation = fmt_out.orientation.transform_vflip();

        let mut interop = Self {
            tex_target: gl::TEXTURE_2D,
            fmt_in: fmt_in.clone(),
            fmt_out,
            texs: [VlcGlTexCfg::default(); PICTURE_PLANE_MAX],
            tex_count: 0,
            mode: InteropMode::Common,
            priv_data: InteropSwPriv {
                has_gl_3,
                has_texture_rg,
                has_texture_integer,
                has_unpack_subimage,
                unsigned_sampler: false,
                texture_temp_buf: Vec::new(),
                pbo_display_pics: Vec::new(),
                pbo_display_idx: 0,
            },
        };

        let mut chosen_chroma = fmt_in.chroma;
        let mut initialized = interop.init_for_chroma(chosen_chroma, space, backend).is_ok();

        if !initialized && !is_yuv {
            chosen_chroma = fourcc::RGBA;
            initialized = interop.init_for_chroma(chosen_chroma, space, backend).is_ok();
        }

        if !initialized {
            let fallback_list = if is_yuv {
                get_yuv_fallback(fmt_in.chroma)
            } else if fmt_in.chroma != fourcc::XYZ_12B {
                get_rgb_fallback(fmt_in.chroma)
            } else {
                Vec::new()
            };

            for fcc in fallback_list {
                if interop.init_for_chroma(fcc, space, backend).is_ok() {
                    let orig = fmt_in.chroma;
                    chosen_chroma = fcc;
                    backend.log_warn(&format!(
                        "direct rendering failed for {orig}, fallback to {chosen_chroma}"
                    ));
                    initialized = true;
                    break;
                }
            }
        }

        if !initialized {
            return Err(VlcError::Unsupported(format!(
                "no OpenGL interop format found for {}",
                fmt_in.chroma
            )));
        }

        interop.fmt_in.chroma = chosen_chroma;
        interop.priv_data.unsigned_sampler = matches!(
            interop.texs[0].format,
            gl::RED_INTEGER | gl::RG_INTEGER
        );

        if allow_dr && interop.priv_data.has_unpack_subimage {
            let ogl_version = backend.get_string(gl::VERSION).unwrap_or_default();
            let glver_ok = strverscmp(&ogl_version, "3.0") != std::cmp::Ordering::Less;
            let has_pbo = glver_ok
                && (gl_has_extension(backend, version_major, "GL_ARB_pixel_buffer_object")
                    || gl_has_extension(backend, version_major, "GL_EXT_pixel_buffer_object"));
            let supports_pbo = has_pbo && backend.supports_pbo_functions();
            if supports_pbo && interop.pbo_pics_alloc(backend).is_ok() {
                interop.mode = InteropMode::Pbo;
                backend.log_debug("PBO support enabled");
            }
        }

        Ok(interop)
    }

    fn init_for_chroma(
        &mut self,
        chroma: VlcFourcc,
        yuv_space: VideoColorSpace,
        backend: &mut dyn GlBackend,
    ) -> VlcResult<()> {
        let desc = get_chroma_description(chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported chroma {chroma}")))?;
        if desc.plane_count == 0 {
            return Err(VlcError::Unsupported("opaque chroma unsupported".to_string()));
        }
        if self.fmt_out.has_palette {
            return Err(VlcError::InvalidArg("palettized fmt_out not supported".to_string()));
        }

        self.fmt_out.chroma = chroma;
        self.fmt_out.space = yuv_space;
        self.tex_target = gl::TEXTURE_2D;

        if chroma == fourcc::XYZ_12B || chroma == fourcc::XYZ_12L {
            self.init_xyz12();
            return Ok(());
        }

        if desc.is_yuv() {
            return self.init_yuv_base(&desc, backend);
        }

        self.init_rgb_base(chroma, backend)
    }

    fn init_yuv_base(
        &mut self,
        desc: &ChromaDescription,
        backend: &mut dyn GlBackend,
    ) -> VlcResult<()> {
        if desc.plane_count == 1 {
            if desc.fcc == fourcc::VUYA {
                self.tex_count = 1;
                self.texs[0] = VlcGlTexCfg {
                    w: ratio(1, 1),
                    h: ratio(1, 1),
                    internal: gl::RGBA as i32,
                    format: gl::RGBA,
                    ty: gl::UNSIGNED_BYTE,
                };
                return Ok(());
            } else if desc.pixel_size != 2 {
                backend.log_warn(&format!("unsupported chroma {}", desc.fcc));
                return Err(VlcError::Unsupported(format!("unsupported chroma {}", desc.fcc)));
            }

            let mut intfmt = gl::RG8;
            let mut fmt = gl::RG;
            let mut ty = gl::UNSIGNED_BYTE;
            if !fix_gl_format(&self.priv_data, backend, desc.pixel_size, &mut intfmt, &mut fmt, &mut ty) {
                return Err(VlcError::Unsupported("fixGLFormat failed for packed 4:2:2".to_string()));
            }

            self.tex_count = 2;
            self.texs[0] = VlcGlTexCfg {
                w: ratio(1, 1),
                h: ratio(1, 1),
                internal: intfmt,
                format: fmt,
                ty,
            };
            self.texs[1] = VlcGlTexCfg {
                w: ratio(1, 2),
                h: ratio(1, 1),
                internal: gl::RGBA as i32,
                format: gl::RGBA,
                ty,
            };
            return Ok(());
        }

        let mut format_index = match desc.plane_count {
            3 | 4 => 0usize,
            2 => 2usize,
            _ => return Err(VlcError::InvalidArg("unexpected YUV plane_count".to_string())),
        };

        match desc.pixel_size {
            1 => {}
            2 => format_index += 1,
            _ => return Err(VlcError::Unsupported("unsupported YUV pixel_size".to_string())),
        }

        let format = YUV_FORMATS[format_index];
        let mut plane1_intfmt = format.intfmt;
        let mut plane1_fmt = format.fmt;
        let mut plane1_ty = format.ty;
        if !fix_gl_format(
            &self.priv_data,
            backend,
            desc.pixel_size,
            &mut plane1_intfmt,
            &mut plane1_fmt,
            &mut plane1_ty,
        ) {
            return Err(VlcError::Unsupported("fixGLFormat failed for plane 1".to_string()));
        }

        let mut plane2_intfmt = format.plane2_intfmt;
        let mut plane2_fmt = format.plane2_fmt;
        let mut plane2_ty = format.plane2_ty;
        if !fix_gl_format(
            &self.priv_data,
            backend,
            desc.pixel_size,
            &mut plane2_intfmt,
            &mut plane2_fmt,
            &mut plane2_ty,
        ) {
            return Err(VlcError::Unsupported("fixGLFormat failed for plane 2".to_string()));
        }

        backend.log_debug(&format!("Using format at index {format_index}"));
        backend.log_debug(&format!(
            "Plane1: fmt=0x{plane1_fmt:x} intfmt=0x{plane1_intfmt:x} type=0x{plane1_ty:x}"
        ));
        backend.log_debug(&format!(
            "Plane2: fmt=0x{plane2_fmt:x} intfmt=0x{plane2_intfmt:x} type=0x{plane2_ty:x}"
        ));

        if desc.plane_count >= 3 {
            self.tex_count = desc.plane_count;
            for i in 0..self.tex_count {
                self.texs[i] = VlcGlTexCfg {
                    w: desc.planes[i].w,
                    h: desc.planes[i].h,
                    internal: plane1_intfmt,
                    format: plane1_fmt,
                    ty: plane1_ty,
                };
            }
        } else if desc.plane_count == 2 {
            self.tex_count = 2;
            self.texs[0] = VlcGlTexCfg {
                w: desc.planes[0].w,
                h: desc.planes[0].h,
                internal: plane1_intfmt,
                format: plane1_fmt,
                ty: plane1_ty,
            };
            self.texs[1] = VlcGlTexCfg {
                w: desc.planes[1].w,
                h: desc.planes[1].h,
                internal: plane2_intfmt,
                format: plane2_fmt,
                ty: plane2_ty,
            };
            // Semiplanar UV plane packs 2 components per texel; halve horizontal scale.
            divide_rational_by_two(&mut self.texs[1].w);
        }

        Ok(())
    }

    fn init_rgb_base(&mut self, chroma: VlcFourcc, backend: &mut dyn GlBackend) -> VlcResult<()> {
        match chroma {
            fourcc::RGB24 => {
                self.texs[0] = VlcGlTexCfg {
                    w: ratio(1, 1),
                    h: ratio(1, 1),
                    internal: gl::RGB as i32,
                    format: gl::RGB,
                    ty: gl::UNSIGNED_BYTE,
                };
            }
            fourcc::BGR24 => {
                self.texs[0] = VlcGlTexCfg {
                    w: ratio(1, 1),
                    h: ratio(1, 1),
                    internal: gl::RGB as i32,
                    format: gl::BGR,
                    ty: gl::UNSIGNED_BYTE,
                };
            }
            fourcc::RGBA => {
                self.texs[0] = VlcGlTexCfg {
                    w: ratio(1, 1),
                    h: ratio(1, 1),
                    internal: gl::RGBA as i32,
                    format: gl::RGBA,
                    ty: gl::UNSIGNED_BYTE,
                };
            }
            fourcc::BGRA => {
                if backend.get_tex_format_size(
                    gl::TEXTURE_2D,
                    gl::BGRA,
                    gl::RGBA as i32,
                    gl::UNSIGNED_BYTE,
                ) != 32
                {
                    return Err(VlcError::Unsupported("BGRA 32-bit texture unsupported".to_string()));
                }
                self.texs[0] = VlcGlTexCfg {
                    w: ratio(1, 1),
                    h: ratio(1, 1),
                    internal: gl::RGBA as i32,
                    format: gl::BGRA,
                    ty: gl::UNSIGNED_BYTE,
                };
            }
            _ => {
                return Err(VlcError::Unsupported(format!("unsupported RGB chroma {chroma}")));
            }
        }
        self.tex_count = 1;
        Ok(())
    }

    fn init_xyz12(&mut self) {
        self.tex_count = 1;
        self.tex_target = gl::TEXTURE_2D;
        self.texs[0] = VlcGlTexCfg {
            w: ratio(1, 1),
            h: ratio(1, 1),
            internal: gl::RGB as i32,
            format: gl::RGB,
            ty: gl::UNSIGNED_SHORT,
        };
    }

    fn pbo_picture_create(&self, backend: &mut dyn GlBackend) -> VlcResult<PboDisplayPic> {
        let planes = setup_planes_for_format(&self.fmt_out)?;
        if planes.is_empty() || planes.len() > self.tex_count {
            return Err(VlcError::InvalidArg("invalid PBO plane count".to_string()));
        }

        let buffers_vec = backend.generate_buffers(planes.len());
        if buffers_vec.len() != planes.len() {
            backend.delete_buffers(&buffers_vec);
            return Err(VlcError::NoMem);
        }

        let mut sys = PboPictureSys {
            buffers: [0; PICTURE_PLANE_MAX],
            bytes: [0; PICTURE_PLANE_MAX],
            plane_count: planes.len(),
        };

        for (i, p) in planes.iter().enumerate() {
            sys.buffers[i] = buffers_vec[i];
            if p.pitch < 0 || p.lines <= 0 {
                backend.delete_buffers(&sys.buffers[..planes.len()]);
                return Err(VlcError::InvalidArg("invalid plane geometry for PBO".to_string()));
            }
            let pitch = p.pitch as usize;
            let lines = p.lines as usize;
            let Some(byte_count) = pitch.checked_mul(lines) else {
                backend.delete_buffers(&sys.buffers[..planes.len()]);
                return Err(VlcError::InvalidArg("PBO plane size overflow".to_string()));
            };
            sys.bytes[i] = byte_count;
        }

        Ok(PboDisplayPic { sys, planes })
    }

    fn pbo_data_alloc(
        &self,
        pic: &PboDisplayPic,
        backend: &mut dyn GlBackend,
    ) -> VlcResult<()> {
        let _ = backend.get_error();
        for i in 0..pic.sys.plane_count {
            backend.bind_buffer(gl::PIXEL_UNPACK_BUFFER, pic.sys.buffers[i]);
            backend.buffer_data(
                gl::PIXEL_UNPACK_BUFFER,
                pic.sys.bytes[i],
                None,
                gl::DYNAMIC_DRAW,
            );
            if backend.get_error() != gl::NO_ERROR {
                backend.log_error("could not alloc PBO buffers");
                backend.delete_buffers(&pic.sys.buffers[..i]);
                return Err(VlcError::Generic("could not alloc PBO buffers".to_string()));
            }
        }
        Ok(())
    }

    fn pbo_pics_alloc(&mut self, backend: &mut dyn GlBackend) -> VlcResult<()> {
        let mut pics: Vec<PboDisplayPic> = Vec::with_capacity(PBO_DISPLAY_COUNT);
        for _ in 0..PBO_DISPLAY_COUNT {
            let pic = match self.pbo_picture_create(backend) {
                Ok(p) => p,
                Err(e) => {
                    for prev in &pics {
                        backend.delete_buffers(&prev.sys.buffers[..prev.sys.plane_count]);
                    }
                    return Err(e);
                }
            };
            if let Err(e) = self.pbo_data_alloc(&pic, backend) {
                backend.delete_buffers(&pic.sys.buffers[..pic.sys.plane_count]);
                for prev in &pics {
                    backend.delete_buffers(&prev.sys.buffers[..prev.sys.plane_count]);
                }
                return Err(e);
            }
            pics.push(pic);
        }

        backend.bind_buffer(gl::PIXEL_UNPACK_BUFFER, 0);
        self.priv_data.pbo_display_pics = pics;
        Ok(())
    }

    /// Allocates GPU texture storage (`tc_common_allocate_textures`).
    pub fn allocate_textures(
        &self,
        backend: &mut dyn GlBackend,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
    ) -> VlcResult<()> {
        if textures.len() < self.tex_count
            || tex_width.len() < self.tex_count
            || tex_height.len() < self.tex_count
        {
            return Err(VlcError::InvalidArg("texture array length < tex_count".to_string()));
        }

        for i in 0..self.tex_count {
            backend.bind_texture(self.tex_target, textures[i]);
            backend.tex_image_2d(
                self.tex_target,
                0,
                self.texs[i].internal,
                tex_width[i],
                tex_height[i],
                0,
                self.texs[i].format,
                self.texs[i].ty,
                None,
            );

            if self.priv_data.unsigned_sampler {
                backend.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST);
                backend.tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST);
            }
            gl_check_no_error(backend)?;
        }
        Ok(())
    }

    /// Uploads picture planes using the configured mode (`tc_common_update` or `tc_pbo_update`).
    pub fn update_textures(
        &mut self,
        backend: &mut dyn GlBackend,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &Picture,
        plane_offset: Option<&[usize]>,
    ) -> VlcResult<()> {
        match self.mode {
            InteropMode::Common => {
                self.tc_common_update(backend, textures, tex_width, tex_height, pic, plane_offset)
            }
            InteropMode::Pbo => {
                self.tc_pbo_update(backend, textures, tex_width, tex_height, pic, plane_offset)
            }
        }
    }

    fn upload_plane(
        &mut self,
        backend: &mut dyn GlBackend,
        tex_idx: usize,
        width: i32,
        height: i32,
        pitch: usize,
        pixel_size: usize,
        pixels: &[u8],
        pixel_pack: usize,
    ) -> VlcResult<()> {
        let tex_format = self.texs[tex_idx].format;
        let tex_type = self.texs[tex_idx].ty;

        backend.pixel_storei(gl::UNPACK_ALIGNMENT, 4);

        if height <= 0 || width <= 0 || pixel_size == 0 || pitch % pixel_size != 0 {
            return Err(VlcError::InvalidArg("invalid plane geometry in upload_plane".to_string()));
        }
        let w = width as usize;
        let h = height as usize;
        if w * pixel_size > pitch {
            return Err(VlcError::InvalidArg("plane width exceeds pitch".to_string()));
        }

        let width_bytes = w * pixel_size * pixel_pack;
        let required_src = (h - 1) * pitch + width_bytes;
        if pixels.len() < required_src {
            return Err(VlcError::InvalidArg("plane pixel slice shorter than dimensions".to_string()));
        }

        if !self.priv_data.has_unpack_subimage {
            if pitch != width_bytes {
                let aligned_row_len = vlc_align(width_bytes, 4);
                let buf_size = aligned_row_len * h;
                if self.priv_data.texture_temp_buf.len() < buf_size {
                    self.priv_data.texture_temp_buf.resize(buf_size, 0);
                }

                for row in 0..h {
                    let src_start = row * pitch;
                    let dst_start = row * aligned_row_len;
                    self.priv_data.texture_temp_buf[dst_start..dst_start + width_bytes]
                        .copy_from_slice(&pixels[src_start..src_start + width_bytes]);
                }

                backend.tex_sub_image_2d(
                    self.tex_target,
                    0,
                    0,
                    0,
                    width,
                    height,
                    tex_format,
                    tex_type,
                    Some(&self.priv_data.texture_temp_buf[..buf_size]),
                );
            } else {
                backend.tex_sub_image_2d(
                    self.tex_target,
                    0,
                    0,
                    0,
                    width,
                    height,
                    tex_format,
                    tex_type,
                    Some(&pixels[..required_src]),
                );
            }
        } else {
            let row_length = (pitch / (pixel_size * pixel_pack)) as i32;
            backend.pixel_storei(gl::UNPACK_ROW_LENGTH, row_length);
            backend.tex_sub_image_2d(
                self.tex_target,
                0,
                0,
                0,
                width,
                height,
                tex_format,
                tex_type,
                Some(&pixels[..required_src]),
            );
            backend.pixel_storei(gl::UNPACK_ROW_LENGTH, 0);
        }

        gl_check_no_error(backend)
    }

    fn tc_common_update(
        &mut self,
        backend: &mut dyn GlBackend,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &Picture,
        plane_offset: Option<&[usize]>,
    ) -> VlcResult<()> {
        let num_planes = pic.planes.len();
        if textures.len() < self.tex_count
            || tex_width.len() < self.tex_count
            || tex_height.len() < self.tex_count
        {
            return Err(VlcError::InvalidArg("texture metadata slice too short".to_string()));
        }

        for i in 0..num_planes {
            if textures[i] == 0 {
                return Err(VlcError::InvalidArg("texture handle cannot be 0".to_string()));
            }
            backend.active_texture(gl::TEXTURE0 + i as u32);
            backend.bind_texture(self.tex_target, textures[i]);

            let offset = plane_offset.and_then(|o| o.get(i).copied()).unwrap_or(0);
            let plane = &pic.planes[i];
            if offset > plane.pixels.len() {
                return Err(VlcError::InvalidArg("plane offset out of bounds".to_string()));
            }
            let pixel_pack = if num_planes == 2 && i == 1 { 2 } else { 1 };
            let pitch = usize::try_from(plane.pitch)
                .map_err(|_| VlcError::InvalidArg("negative plane pitch".to_string()))?;
            let pixel_pitch = usize::try_from(plane.pixel_pitch)
                .map_err(|_| VlcError::InvalidArg("negative pixel_pitch".to_string()))?;
            let pixels = plane.pixels[offset..].to_vec();

            self.upload_plane(
                backend,
                i,
                tex_width[i],
                tex_height[i],
                pitch,
                pixel_pitch,
                &pixels,
                pixel_pack,
            )?;
        }

        if num_planes == 1 && self.tex_count == 2 {
            if textures[1] == 0 {
                return Err(VlcError::InvalidArg("texture[1] handle cannot be 0".to_string()));
            }
            backend.active_texture(gl::TEXTURE1);
            backend.bind_texture(self.tex_target, textures[1]);

            let offset = plane_offset.and_then(|o| o.first().copied()).unwrap_or(0);
            let plane = &pic.planes[0];
            if offset > plane.pixels.len() {
                return Err(VlcError::InvalidArg("plane[0] offset out of bounds".to_string()));
            }
            let pitch = usize::try_from(plane.pitch)
                .map_err(|_| VlcError::InvalidArg("negative plane pitch".to_string()))?;
            let pixel_pitch = usize::try_from(plane.pixel_pitch)
                .map_err(|_| VlcError::InvalidArg("negative pixel_pitch".to_string()))?;
            let pixels = plane.pixels[offset..].to_vec();

            self.upload_plane(
                backend,
                1,
                tex_width[1],
                tex_height[1],
                pitch,
                pixel_pitch,
                &pixels,
                2,
            )?;
        }

        Ok(())
    }

    fn tc_pbo_update(
        &mut self,
        backend: &mut dyn GlBackend,
        textures: &[u32],
        tex_width: &[i32],
        tex_height: &[i32],
        pic: &Picture,
        plane_offset: Option<&[usize]>,
    ) -> VlcResult<()> {
        if plane_offset.is_some() {
            return Err(VlcError::InvalidArg("PBO update requires plane_offset == None".to_string()));
        }
        if self.priv_data.pbo_display_pics.is_empty() {
            return Err(VlcError::Generic("PBO display pics not allocated".to_string()));
        }

        let idx = self.priv_data.pbo_display_idx;
        self.priv_data.pbo_display_idx =
            (self.priv_data.pbo_display_idx + 1) % PBO_DISPLAY_COUNT;

        let buffers = self.priv_data.pbo_display_pics[idx].sys.buffers;
        let num_planes = pic.planes.len();

        for i in 0..num_planes {
            let plane = &pic.planes[i];
            let size = (plane.lines as usize) * (plane.pitch as usize);
            if plane.pixels.len() < size {
                return Err(VlcError::InvalidArg("PBO source plane buffer too small".to_string()));
            }
            backend.bind_buffer(gl::PIXEL_UNPACK_BUFFER, buffers[i]);
            backend.buffer_sub_data(gl::PIXEL_UNPACK_BUFFER, 0, &plane.pixels[..size]);

            backend.active_texture(gl::TEXTURE0 + i as u32);
            backend.bind_texture(self.tex_target, textures[i]);

            let row_len = if num_planes == 2 && self.tex_count == 2 && i == 1 {
                plane.pitch / (plane.pixel_pitch * 2)
            } else {
                plane.pitch / plane.pixel_pitch
            };
            backend.pixel_storei(gl::UNPACK_ROW_LENGTH, row_len);
            backend.tex_sub_image_2d(
                self.tex_target,
                0,
                0,
                0,
                tex_width[i],
                tex_height[i],
                self.texs[i].format,
                self.texs[i].ty,
                None,
            );
            backend.pixel_storei(gl::UNPACK_ROW_LENGTH, 0);
        }

        if num_planes == 1 && self.tex_count == 2 {
            let plane = &pic.planes[0];
            backend.active_texture(gl::TEXTURE1);
            backend.bind_texture(self.tex_target, textures[1]);
            backend.pixel_storei(
                gl::UNPACK_ROW_LENGTH,
                (plane.pitch / plane.pixel_pitch) >> 1,
            );
            backend.tex_sub_image_2d(
                self.tex_target,
                0,
                0,
                0,
                tex_width[1],
                tex_height[1],
                self.texs[1].format,
                self.texs[1].ty,
                None,
            );
            backend.pixel_storei(gl::UNPACK_ROW_LENGTH, 0);
        }

        gl_check_no_error(backend)?;
        backend.bind_buffer(gl::PIXEL_UNPACK_BUFFER, 0);
        Ok(())
    }

    /// Releases PBO buffers and temporary staging buffers (`opengl_interop_generic_deinit`).
    pub fn close(&mut self, backend: &mut dyn GlBackend) {
        for pic in self.priv_data.pbo_display_pics.drain(..) {
            backend.delete_buffers(&pic.sys.buffers[..pic.sys.plane_count]);
        }
        self.priv_data.texture_temp_buf.clear();
        self.priv_data.texture_temp_buf.shrink_to_fit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[derive(Default)]
    struct MockGl {
        api: GlApiType,
        major: u32,
        version_str: String,
        extensions: Vec<String>,
        max_tex_units: i32,
        tex_format_bits: i32,
        next_buf_id: u32,
        deleted_buffers: Vec<u32>,
        bound_buffers: Vec<(u32, u32)>,
        buffer_sub_data_sizes: Vec<(u32, usize)>,
        tex_params: Vec<(u32, i32)>,
        pixel_stores: Vec<(u32, i32)>,
        sub_uploads: Vec<(i32, i32, Vec<u8>)>,
        errors: Vec<u32>,
        logs: Vec<String>,
    }

    impl MockGl {
        fn new_gl3() -> Self {
            Self {
                api: GlApiType::OpenGl,
                major: 3,
                version_str: "3.3.0 Core".to_string(),
                extensions: vec!["GL_ARB_pixel_buffer_object".to_string()],
                max_tex_units: 16,
                tex_format_bits: 16,
                next_buf_id: 1,
                ..Self::default()
            }
        }
    }

    impl GlBackend for MockGl {
        fn api_type(&self) -> GlApiType {
            self.api
        }

        fn get_error(&mut self) -> u32 {
            if self.errors.is_empty() {
                gl::NO_ERROR
            } else {
                self.errors.remove(0)
            }
        }

        fn get_integer(&mut self, pname: u32) -> i32 {
            match pname {
                gl::MAJOR_VERSION => self.major as i32,
                gl::NUM_EXTENSIONS => self.extensions.len() as i32,
                gl::MAX_TEXTURE_IMAGE_UNITS => self.max_tex_units,
                _ => 0,
            }
        }

        fn get_string(&mut self, name: u32) -> Option<String> {
            match name {
                gl::VERSION => Some(self.version_str.clone()),
                gl::EXTENSIONS => Some(self.extensions.join(" ")),
                _ => None,
            }
        }

        fn get_stringi(&mut self, name: u32, index: u32) -> Option<String> {
            if name == gl::EXTENSIONS {
                self.extensions.get(index as usize).cloned()
            } else {
                None
            }
        }

        fn active_texture(&mut self, _texture: u32) {}
        fn bind_texture(&mut self, _target: u32, _texture: u32) {}

        fn tex_image_2d(
            &mut self,
            _target: u32,
            _level: i32,
            _internal_format: i32,
            _width: i32,
            _height: i32,
            _border: i32,
            _format: u32,
            _ty: u32,
            _pixels: Option<&[u8]>,
        ) {
        }

        fn tex_sub_image_2d(
            &mut self,
            _target: u32,
            _level: i32,
            _xoffset: i32,
            _yoffset: i32,
            width: i32,
            height: i32,
            _format: u32,
            _ty: u32,
            pixels: Option<&[u8]>,
        ) {
            self.sub_uploads
                .push((width, height, pixels.map(|p| p.to_vec()).unwrap_or_default()));
        }

        fn bind_buffer(&mut self, target: u32, buffer: u32) {
            self.bound_buffers.push((target, buffer));
        }

        fn buffer_data(&mut self, _target: u32, _size: usize, _data: Option<&[u8]>, _usage: u32) {}

        fn buffer_sub_data(&mut self, _target: u32, offset: usize, data: &[u8]) {
            self.buffer_sub_data_sizes.push((offset as u32, data.len()));
        }

        fn delete_buffers(&mut self, buffers: &[u32]) {
            self.deleted_buffers.extend_from_slice(buffers);
        }

        fn generate_buffers(&mut self, count: usize) -> Vec<u32> {
            let mut out = Vec::with_capacity(count);
            for _ in 0..count {
                out.push(self.next_buf_id);
                self.next_buf_id += 1;
            }
            out
        }

        fn pixel_storei(&mut self, pname: u32, param: i32) {
            self.pixel_stores.push((pname, param));
        }

        fn tex_parameteri(&mut self, _target: u32, pname: u32, param: i32) {
            self.tex_params.push((pname, param));
        }

        fn get_tex_format_size(
            &mut self,
            _target: u32,
            _format: u32,
            _internal: i32,
            _ty: u32,
        ) -> i32 {
            self.tex_format_bits
        }

        fn log_debug(&mut self, msg: &str) {
            self.logs.push(msg.to_string());
        }
    }

    #[test]
    fn test_divide_rational_by_two_and_strverscmp() {
        let mut even = VlcRational::new(4, 3);
        divide_rational_by_two(&mut even);
        assert_eq!(even, VlcRational::new(2, 3));

        let mut odd = VlcRational::new(1, 2);
        divide_rational_by_two(&mut odd);
        assert_eq!(odd, VlcRational::new(1, 4));

        assert_eq!(strverscmp("3.0", "3.0"), Ordering::Equal);
        assert_eq!(strverscmp("3.2.0 NVIDIA", "3.0"), Ordering::Greater);
        assert_eq!(strverscmp("10.0", "3.0"), Ordering::Greater);
        assert_eq!(strverscmp("2.1 Mesa", "3.0"), Ordering::Less);
        assert_eq!(strverscmp("4.6", "3.0"), Ordering::Greater);
    }

    #[test]
    fn test_fix_gl_format_fallbacks() {
        // GL2 without ARB_texture_rg -> LUMINANCE / LUMINANCE16_ALPHA16
        let mut backend = MockGl {
            api: GlApiType::OpenGl,
            major: 2,
            tex_format_bits: 16,
            ..MockGl::default()
        };
        let priv_gl2 = InteropSwPriv {
            has_gl_3: false,
            has_texture_rg: false,
            ..InteropSwPriv::default()
        };
        let (mut intfmt, mut fmt, mut ty) = (gl::RG16, gl::RG, gl::UNSIGNED_SHORT);
        assert!(fix_gl_format(&priv_gl2, &mut backend, 2, &mut intfmt, &mut fmt, &mut ty));
        assert_eq!(intfmt, gl::LUMINANCE16_ALPHA16);
        assert_eq!(fmt, gl::LUMINANCE_ALPHA);

        // GLES3 R16 when texture_integer works for R16UI -> R16F fallback if size != 16
        let mut gles3_backend = MockGl {
            api: GlApiType::OpenGlEs2,
            major: 3,
            tex_format_bits: 8,
            ..MockGl::default()
        };
        let priv_gles3 = InteropSwPriv {
            has_gl_3: true,
            has_texture_integer: true,
            ..InteropSwPriv::default()
        };
        let (mut intfmt, mut fmt, mut ty) = (gl::R16, gl::RED, gl::UNSIGNED_SHORT);
        assert!(!fix_gl_format(&priv_gles3, &mut gles3_backend, 2, &mut intfmt, &mut fmt, &mut ty));
        assert_eq!(intfmt, gl::R16F);
        assert_eq!(fmt, gl::RED);
        assert_eq!(ty, gl::HALF_FLOAT);
        assert!(!gles3_backend.logs.is_empty());
    }

    #[test]
    fn test_interop_sw_init_yuv_packed_and_rgb() {
        let mut gl = MockGl::new_gl3();

        // Semiplanar NV12: 2 planes, second plane UV horizontal ratio halved (2/2 -> 1/2)
        let nv12 = VlcGlInteropSw::open_sw(VideoFormat::new(fourcc::NV12, 16, 16), &mut gl)
            .expect("NV12 init");
        assert_eq!(nv12.tex_count, 2);
        assert_eq!(nv12.fmt_out.orientation, VideoOrientation::BottomLeft);
        assert_eq!(nv12.texs[0].w, VlcRational::new(1, 1));
        assert_eq!(nv12.texs[1].w, VlcRational::new(1, 2));
        assert_eq!(nv12.texs[1].h, VlcRational::new(1, 2));

        // Packed 4:2:2 YUYV: 1 plane uploaded as 2 textures (RG8 + RGBA)
        let yuyv = VlcGlInteropSw::open_sw(VideoFormat::new(fourcc::YUYV, 8, 4), &mut gl)
            .expect("YUYV init");
        assert_eq!(yuyv.tex_count, 2);
        assert_eq!(yuyv.texs[0].internal, gl::RG8);
        assert_eq!(yuyv.texs[1].format, gl::RGBA);
        assert_eq!(yuyv.texs[1].w, VlcRational::new(1, 2));

        // Unsupported RGB332 falls back to RGBA
        let rgb_fb = VlcGlInteropSw::open_sw(VideoFormat::new(fourcc::RGB332, 8, 8), &mut gl)
            .expect("RGB fallback");
        assert_eq!(rgb_fb.fmt_in.chroma, fourcc::RGBA);
        assert_eq!(rgb_fb.tex_count, 1);
        assert_eq!(rgb_fb.texs[0].format, gl::RGBA);
    }

    #[test]
    fn test_common_upload_repack_without_unpack_subimage() {
        let mut gl = MockGl {
            api: GlApiType::OpenGlEs2,
            major: 2,
            max_tex_units: 8,
            ..MockGl::default()
        };
        let mut interop =
            VlcGlInteropSw::open_sw(VideoFormat::new(fourcc::RGBA, 3, 2), &mut gl)
                .expect("RGBA ES2 init");
        assert!(!interop.priv_data.has_unpack_subimage);

        // 3 pixels * 4 bytes = 12 bytes visible width, padded to pitch = 16 bytes.
        let mut pixels = vec![0u8; 32];
        pixels[0..12].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        pixels[16..28].copy_from_slice(&[21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32]);

        let pic = Picture {
            format: VideoFormat::new(fourcc::RGBA, 3, 2),
            planes: vec![Plane {
                pixels,
                lines: 2,
                pitch: 16,
                pixel_pitch: 4,
                visible_lines: 2,
                visible_pitch: 12,
            }],
        };

        interop
            .allocate_textures(&mut gl, &[10], &[3], &[2])
            .expect("allocate");
        interop
            .update_textures(&mut gl, &[10], &[3], &[2], &pic, None)
            .expect("update");

        assert_eq!(gl.sub_uploads.len(), 1);
        assert_eq!(gl.sub_uploads[0].2.len(), 24);
        assert_eq!(&gl.sub_uploads[0].2[0..12], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert_eq!(
            &gl.sub_uploads[0].2[12..24],
            &[21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32]
        );
        assert!(gl.pixel_stores.contains(&(gl::UNPACK_ALIGNMENT, 4)));
        assert!(gl.tex_params.is_empty());
    }

    #[test]
    fn test_direct_rendering_pbo_double_buffering_and_close() {
        let mut gl = MockGl::new_gl3();
        let mut interop =
            VlcGlInteropSw::open_direct_rendering(VideoFormat::new(fourcc::I420, 4, 4), &mut gl)
                .expect("I420 PBO init");
        assert_eq!(interop.mode, InteropMode::Pbo);
        assert_eq!(interop.priv_data.pbo_display_pics.len(), PBO_DISPLAY_COUNT);

        let pic = Picture {
            format: VideoFormat::new(fourcc::I420, 4, 4),
            planes: vec![
                Plane {
                    pixels: vec![16; 16],
                    lines: 4,
                    pitch: 4,
                    pixel_pitch: 1,
                    visible_lines: 4,
                    visible_pitch: 4,
                },
                Plane {
                    pixels: vec![128; 4],
                    lines: 2,
                    pitch: 2,
                    pixel_pitch: 1,
                    visible_lines: 2,
                    visible_pitch: 2,
                },
                Plane {
                    pixels: vec![128; 4],
                    lines: 2,
                    pitch: 2,
                    pixel_pitch: 1,
                    visible_lines: 2,
                    visible_pitch: 2,
                },
            ],
        };

        interop
            .update_textures(&mut gl, &[1, 2, 3], &[4, 2, 2], &[4, 2, 2], &pic, None)
            .expect("frame 0 PBO upload");
        assert_eq!(interop.priv_data.pbo_display_idx, 1);

        interop
            .update_textures(&mut gl, &[1, 2, 3], &[4, 2, 2], &[4, 2, 2], &pic, None)
            .expect("frame 1 PBO upload");
        assert_eq!(interop.priv_data.pbo_display_idx, 0);
        assert_eq!(gl.buffer_sub_data_sizes.len(), 6);
        assert!(gl.bound_buffers.contains(&(gl::PIXEL_UNPACK_BUFFER, 0)));

        interop.close(&mut gl);
        assert_eq!(gl.deleted_buffers, vec![1, 2, 3, 4, 5, 6]);
    }
}
