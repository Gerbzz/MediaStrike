//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/sampler.c`.
//!
//! Built-in OpenGL sampler module generating GLSL fragment shader code for
//! sampling input video textures and handling YUV-to-RGB color conversion,
//! XYZ12 correction, packed/planar swizzling, and per-plane exposure.
//!
//! Upstream provenance: `modules/video_output/opengl/sampler.c` (and `sampler.h`),
//! Copyright (C) 2020 VLC authors and VideoLAN, licensed under LGPL-2.1-or-later.

use std::fmt::Write as _;

use crate::prelude::*;

/// Maximum number of picture/texture planes (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL texture target: `GL_TEXTURE_2D`.
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
/// OpenGL texture target: `GL_TEXTURE_RECTANGLE`.
pub const GL_TEXTURE_RECTANGLE: u32 = 0x84F5;
/// OpenGL texture target: `GL_TEXTURE_EXTERNAL_OES`.
pub const GL_TEXTURE_EXTERNAL_OES: u32 = 0x8D65;
/// OpenGL texture unit base: `GL_TEXTURE0`.
pub const GL_TEXTURE0: u32 = 0x84C0;

/// OpenGL pixel format: `GL_RED`.
pub const GL_RED: u32 = 0x1903;
/// OpenGL pixel format: `GL_RG`.
pub const GL_RG: u32 = 0x8227;
/// OpenGL pixel format: `GL_RG_INTEGER`.
pub const GL_RG_INTEGER: u32 = 0x8228;
/// OpenGL pixel format: `GL_RED_INTEGER`.
pub const GL_RED_INTEGER: u32 = 0x8D94;
/// OpenGL pixel format: `GL_RGBA`.
pub const GL_RGBA: u32 = 0x1908;
/// OpenGL pixel format: `GL_BGRA`.
pub const GL_BGRA: u32 = 0x80E1;

/// 4x4 identity matrix in column-major order.
pub const MATRIX4_IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// 2x3 identity matrix in column-major order (`[a, d, b, e, c, f]`).
pub const MATRIX2X3_IDENTITY: [f32; 6] = [
    1.0, 0.0,
    0.0, 1.0,
    0.0, 0.0,
];

/// Limited-range YUV normalization matrix (row-major 3x4).
pub const MATRIX_COLOR_RANGE_LIMITED: [f32; 12] = [
    255.0 / 219.0, 0.0,           0.0,           -255.0 / 219.0 * 16.0 / 255.0,
    0.0,           255.0 / 224.0, 0.0,           -255.0 / 224.0 * 128.0 / 255.0,
    0.0,           0.0,           255.0 / 224.0, -255.0 / 224.0 * 128.0 / 255.0,
];

/// Full-range YUV normalization matrix (row-major 3x4).
pub const MATRIX_COLOR_RANGE_FULL: [f32; 12] = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, -128.0 / 255.0,
    0.0, 0.0, 1.0, -128.0 / 255.0,
];

/// Construct a 3x3 YUV-to-RGB transformation matrix from luma weights `(KR, KB)`.
///
/// Matches `MATRIX_YUV_TO_RGB(KR, KB)` in `sampler.c` (`KG = 1 - KR - KB`).
pub const fn matrix_yuv_to_rgb(kr: f64, kb: f64) -> [f32; 9] {
    let kg = 1.0 - kr - kb;
    [
        1.0,
        0.0,
        (2.0 * (1.0 - kr)) as f32,
        1.0,
        (-2.0 * (1.0 - kb) * (kb / kg)) as f32,
        (-2.0 * (1.0 - kr) * (kr / kg)) as f32,
        1.0,
        (2.0 * (1.0 - kb)) as f32,
        0.0,
    ]
}

/// ITU-R BT.601 YUV-to-RGB 3x3 matrix.
pub const MATRIX_BT601: [f32; 9] = matrix_yuv_to_rgb(0.299, 0.114);
/// ITU-R BT.709 YUV-to-RGB 3x3 matrix.
pub const MATRIX_BT709: [f32; 9] = matrix_yuv_to_rgb(0.2126, 0.0722);
/// ITU-R BT.2020 YUV-to-RGB 3x3 matrix.
pub const MATRIX_BT2020: [f32; 9] = matrix_yuv_to_rgb(0.2627, 0.0593);

/// VLC fourcc codec constants referenced by `sampler.c`.
pub mod fourcc {
    use crate::prelude::VlcFourcc;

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
    pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
    pub const VLC_CODEC_V308: VlcFourcc = VlcFourcc::from_bytes(*b"v308");
    pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
    pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
    pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
    pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
    pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
    pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

    pub const VLC_CODEC_XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
    pub const VLC_CODEC_XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");

    pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
    pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
    pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
    pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
    pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
    pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
    pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
    pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
    pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
    pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
    pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
}

use fourcc::*;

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

/// Chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcChromaSubtype {
    #[default]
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

/// Chroma plane scaling ratio.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ChromaPlaneScale {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: u32,
    pub p: [ChromaPlaneScale; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

impl VlcChromaDescription {
    /// Returns `true` if this chroma represents a YUV format (`vlc_chroma_description_IsYUV`).
    pub const fn is_yuv(&self) -> bool {
        matches!(
            self.subtype,
            VlcChromaSubtype::Yuv444
                | VlcChromaSubtype::Yuv440
                | VlcChromaSubtype::Yuv422
                | VlcChromaSubtype::Yuv420
                | VlcChromaSubtype::Yuv410
                | VlcChromaSubtype::Yuv411
                | VlcChromaSubtype::Yuv211
        )
    }

    /// Looks up a built-in chroma description (`vlc_fourcc_GetChromaDescription`).
    pub fn from_fourcc(fcc: VlcFourcc) -> Option<Self> {
        let full = ChromaPlaneScale {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
        };
        let half_w = ChromaPlaneScale {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 1),
        };
        let half_wh = ChromaPlaneScale {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
        };
        let half_h = ChromaPlaneScale {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 2),
        };
        let qtr_w = ChromaPlaneScale {
            w: VlcRational::new(1, 4),
            h: VlcRational::new(1, 1),
        };
        let qtr_wh = ChromaPlaneScale {
            w: VlcRational::new(1, 4),
            h: VlcRational::new(1, 4),
        };
        let zero = ChromaPlaneScale::default();

        let make = |subtype, plane_count, p, pixel_size, pixel_bits, color_bits| Self {
            fcc,
            subtype,
            plane_count,
            p,
            pixel_size,
            pixel_bits,
            color_bits,
        };

        if fcc == VLC_CODEC_I420 || fcc == VLC_CODEC_YV12 {
            Some(make(VlcChromaSubtype::Yuv420, 3, [full, half_wh, half_wh, zero], 1, 8, 12.0))
        } else if fcc == VLC_CODEC_I420_9L || fcc == VLC_CODEC_I420_9B {
            Some(make(VlcChromaSubtype::Yuv420, 3, [full, half_wh, half_wh, zero], 2, 9, 13.5))
        } else if fcc == VLC_CODEC_I420_10L || fcc == VLC_CODEC_I420_10B {
            Some(make(VlcChromaSubtype::Yuv420, 3, [full, half_wh, half_wh, zero], 2, 10, 15.0))
        } else if fcc == VLC_CODEC_I420_12L || fcc == VLC_CODEC_I420_12B {
            Some(make(VlcChromaSubtype::Yuv420, 3, [full, half_wh, half_wh, zero], 2, 12, 18.0))
        } else if fcc == VLC_CODEC_I420_16L || fcc == VLC_CODEC_I420_16B {
            Some(make(VlcChromaSubtype::Yuv420, 3, [full, half_wh, half_wh, zero], 2, 16, 24.0))
        } else if fcc == VLC_CODEC_I422 {
            Some(make(VlcChromaSubtype::Yuv422, 3, [full, half_w, half_w, zero], 1, 8, 16.0))
        } else if fcc == VLC_CODEC_I422_9L || fcc == VLC_CODEC_I422_9B {
            Some(make(VlcChromaSubtype::Yuv422, 3, [full, half_w, half_w, zero], 2, 9, 18.0))
        } else if fcc == VLC_CODEC_I422_10L || fcc == VLC_CODEC_I422_10B {
            Some(make(VlcChromaSubtype::Yuv422, 3, [full, half_w, half_w, zero], 2, 10, 20.0))
        } else if fcc == VLC_CODEC_I422_12L || fcc == VLC_CODEC_I422_12B {
            Some(make(VlcChromaSubtype::Yuv422, 3, [full, half_w, half_w, zero], 2, 12, 24.0))
        } else if fcc == VLC_CODEC_I422_16L || fcc == VLC_CODEC_I422_16B {
            Some(make(VlcChromaSubtype::Yuv422, 3, [full, half_w, half_w, zero], 2, 16, 32.0))
        } else if fcc == VLC_CODEC_I444 {
            Some(make(VlcChromaSubtype::Yuv444, 3, [full, full, full, zero], 1, 8, 24.0))
        } else if fcc == VLC_CODEC_I444_9L || fcc == VLC_CODEC_I444_9B {
            Some(make(VlcChromaSubtype::Yuv444, 3, [full, full, full, zero], 2, 9, 27.0))
        } else if fcc == VLC_CODEC_I444_10L || fcc == VLC_CODEC_I444_10B {
            Some(make(VlcChromaSubtype::Yuv444, 3, [full, full, full, zero], 2, 10, 30.0))
        } else if fcc == VLC_CODEC_I444_12L || fcc == VLC_CODEC_I444_12B {
            Some(make(VlcChromaSubtype::Yuv444, 3, [full, full, full, zero], 2, 12, 36.0))
        } else if fcc == VLC_CODEC_I444_16L || fcc == VLC_CODEC_I444_16B {
            Some(make(VlcChromaSubtype::Yuv444, 3, [full, full, full, zero], 2, 16, 48.0))
        } else if fcc == VLC_CODEC_I440 {
            Some(make(VlcChromaSubtype::Yuv440, 3, [full, half_h, half_h, zero], 1, 8, 16.0))
        } else if fcc == VLC_CODEC_I411 {
            Some(make(VlcChromaSubtype::Yuv411, 3, [full, qtr_w, qtr_w, zero], 1, 8, 12.0))
        } else if fcc == VLC_CODEC_I410 {
            Some(make(VlcChromaSubtype::Yuv410, 3, [full, qtr_wh, qtr_wh, zero], 1, 8, 9.0))
        } else if fcc == VLC_CODEC_YUVA {
            Some(make(VlcChromaSubtype::Yuv444, 4, [full, full, full, full], 1, 8, 32.0))
        } else if fcc == VLC_CODEC_YUV422A {
            Some(make(VlcChromaSubtype::Yuv422, 4, [full, half_w, half_w, full], 1, 8, 24.0))
        } else if fcc == VLC_CODEC_YUV420A {
            Some(make(VlcChromaSubtype::Yuv420, 4, [full, half_wh, half_wh, full], 1, 8, 20.0))
        } else if fcc == VLC_CODEC_YUVA_444_10L || fcc == VLC_CODEC_YUVA_444_10B {
            Some(make(VlcChromaSubtype::Yuv444, 4, [full, full, full, full], 2, 10, 40.0))
        } else if fcc == VLC_CODEC_YUVA_444_12L || fcc == VLC_CODEC_YUVA_444_12B {
            Some(make(VlcChromaSubtype::Yuv444, 4, [full, full, full, full], 2, 12, 48.0))
        } else if fcc == VLC_CODEC_NV12 || fcc == VLC_CODEC_NV21 {
            Some(make(VlcChromaSubtype::Yuv420, 2, [full, half_wh, zero, zero], 1, 8, 12.0))
        } else if fcc == VLC_CODEC_NV16 || fcc == VLC_CODEC_NV61 {
            Some(make(VlcChromaSubtype::Yuv422, 2, [full, half_w, zero, zero], 1, 8, 16.0))
        } else if fcc == VLC_CODEC_NV24 || fcc == VLC_CODEC_NV42 {
            Some(make(VlcChromaSubtype::Yuv444, 2, [full, full, zero, zero], 1, 8, 24.0))
        } else if fcc == VLC_CODEC_P010 {
            Some(make(VlcChromaSubtype::Yuv420, 2, [full, half_wh, zero, zero], 2, 10, 15.0))
        } else if fcc == VLC_CODEC_P012 {
            Some(make(VlcChromaSubtype::Yuv420, 2, [full, half_wh, zero, zero], 2, 12, 18.0))
        } else if fcc == VLC_CODEC_P016 {
            Some(make(VlcChromaSubtype::Yuv420, 2, [full, half_wh, zero, zero], 2, 16, 24.0))
        } else if fcc == VLC_CODEC_P210 {
            Some(make(VlcChromaSubtype::Yuv422, 2, [full, half_w, zero, zero], 2, 10, 20.0))
        } else if fcc == VLC_CODEC_P410 {
            Some(make(VlcChromaSubtype::Yuv444, 2, [full, full, zero, zero], 2, 10, 30.0))
        } else if fcc == VLC_CODEC_UYVY
            || fcc == VLC_CODEC_VYUY
            || fcc == VLC_CODEC_YUYV
            || fcc == VLC_CODEC_YVYU
        {
            Some(make(VlcChromaSubtype::Yuv422, 1, [full, zero, zero, zero], 2, 16, 16.0))
        } else if fcc == VLC_CODEC_V308 {
            Some(make(VlcChromaSubtype::Yuv444, 1, [full, zero, zero, zero], 3, 24, 24.0))
        } else if fcc == VLC_CODEC_Y210 {
            Some(make(VlcChromaSubtype::Yuv422, 1, [full, zero, zero, zero], 4, 20, 20.0))
        } else if fcc == VLC_CODEC_Y212 {
            Some(make(VlcChromaSubtype::Yuv422, 1, [full, zero, zero, zero], 4, 24, 24.0))
        } else if fcc == VLC_CODEC_Y410 {
            Some(make(VlcChromaSubtype::Yuv444, 1, [full, zero, zero, zero], 4, 30, 30.0))
        } else if fcc == VLC_CODEC_Y412 {
            Some(make(VlcChromaSubtype::Yuv444, 1, [full, zero, zero, zero], 8, 36, 36.0))
        } else if fcc == VLC_CODEC_VUYA || fcc == VLC_CODEC_VUYX {
            Some(make(VlcChromaSubtype::Yuv444, 1, [full, zero, zero, zero], 4, 32, 32.0))
        } else if fcc == VLC_CODEC_XYZ_12L || fcc == VLC_CODEC_XYZ_12B {
            Some(make(VlcChromaSubtype::Rgb, 1, [full, zero, zero, zero], 6, 36, 36.0))
        } else if fcc == VLC_CODEC_RGBA
            || fcc == VLC_CODEC_ARGB
            || fcc == VLC_CODEC_BGRA
            || fcc == VLC_CODEC_ABGR
            || fcc == VLC_CODEC_XRGB
            || fcc == VLC_CODEC_RGBX
            || fcc == VLC_CODEC_BGRX
            || fcc == VLC_CODEC_XBGR
        {
            Some(make(VlcChromaSubtype::Rgb, 1, [full, zero, zero, zero], 4, 32, 24.0))
        } else if fcc == VLC_CODEC_RGB24 || fcc == VLC_CODEC_BGR24 {
            Some(make(VlcChromaSubtype::Rgb, 1, [full, zero, zero, zero], 3, 24, 24.0))
        } else if fcc == VLC_CODEC_GREY {
            Some(make(VlcChromaSubtype::Grey, 1, [full, zero, zero, zero], 1, 8, 8.0))
        } else {
            None
        }
    }
}

/// Returns `true` if the given fourcc is a known YUV chroma (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fcc: VlcFourcc) -> bool {
    VlcChromaDescription::from_fourcc(fcc)
        .map(|d| d.is_yuv())
        .unwrap_or(false)
}

/// OpenGL API flavor (`enum vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// OpenGL API capabilities (`struct vlc_gl_api`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlApi {
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
    pub api_type: VlcGlApiType,
}

/// Input video format subset consumed by the OpenGL sampler (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
}

/// OpenGL picture texture handles and transform matrix (`struct vlc_gl_picture`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [u32; PICTURE_PLANE_MAX],
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: true,
        }
    }
}

/// Generated GLSL shader components (`vlc_gl_sampler.shader`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlShader {
    pub version: String,
    pub precision: String,
    pub extensions: Option<String>,
    pub body: String,
}

/// Input configuration passed when opening a `VlcGlSampler` (from `vlc_gl_sampler` pre-populated fields).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSamplerConfig {
    pub api: VlcGlApi,
    pub fmt_in: VideoFormat,
    pub tex_count: u32,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub tex_target: u32,
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
    pub expose_planes: bool,
}

impl Default for VlcGlSamplerConfig {
    fn default() -> Self {
        Self {
            api: VlcGlApi {
                glsl_version: 130,
                is_gles: false,
                supports_multisample: false,
                supports_sampler3d: false,
                api_type: VlcGlApiType::OpenGl,
            },
            fmt_in: VideoFormat::default(),
            tex_count: 1,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            tex_target: GL_TEXTURE_2D,
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
            expose_planes: false,
        }
    }
}

/// Trait abstracting the OpenGL uniform/texture calls needed by `sampler.c` (`opengl_vtable_t`).
pub trait GlUniformOps {
    fn get_uniform_location(&mut self, program: u32, name: &str) -> i32;
    fn uniform_matrix4fv(&mut self, location: i32, count: i32, transpose: bool, value: &[f32]);
    fn uniform_1i(&mut self, location: i32, v0: i32);
    fn uniform_2f(&mut self, location: i32, v0: f32, v1: f32);
    fn active_texture(&mut self, texture: u32);
    fn bind_texture(&mut self, target: u32, texture: u32);
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum SamplerMode {
    Base,
    Planes,
    Xyz12,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct SamplerUloc {
    textures: [i32; PICTURE_PLANE_MAX],
    tex_sizes: [i32; PICTURE_PLANE_MAX],
    conv_matrix: i32,
}

impl Default for SamplerUloc {
    fn default() -> Self {
        Self {
            textures: [-1; PICTURE_PLANE_MAX],
            tex_sizes: [-1; PICTURE_PLANE_MAX],
            conv_matrix: -1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct SamplerPriv {
    api: VlcGlApi,
    pic: VlcGlPicture,
    uloc: SamplerUloc,
    yuv_color: bool,
    unsigned_sampler: bool,
    conv_matrix: [f32; 16],
    expose_planes: bool,
    plane: u32,
    glsl_version: i32,
    mode: SamplerMode,
}

/// Pure-Rust OpenGL sampler (`struct vlc_gl_sampler`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSampler {
    pub fmt_in: VideoFormat,
    pub tex_count: u32,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub tex_target: u32,
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
    pub pic_to_tex_matrix: [f32; 6],
    pub shader: VlcGlShader,
    pub warnings: Vec<String>,
    priv_data: SamplerPriv,
}

/// Initialize a 4x4 column-major YUV-to-RGB conversion matrix (`init_conv_matrix`).
pub fn init_conv_matrix(
    color_space: VideoColorSpace,
    color_range: VideoColorRange,
) -> [f32; 16] {
    let space_matrix = match color_space {
        VideoColorSpace::Bt601 => &MATRIX_BT601,
        VideoColorSpace::Bt2020 => &MATRIX_BT2020,
        VideoColorSpace::Bt709 | VideoColorSpace::Undef => &MATRIX_BT709,
    };

    let range_matrix = match color_range {
        VideoColorRange::Full => &MATRIX_COLOR_RANGE_FULL,
        VideoColorRange::Limited | VideoColorRange::Undef => &MATRIX_COLOR_RANGE_LIMITED,
    };

    let mut conv_matrix_out = [0.0f32; 16];

    // Init the conversion matrix in column-major order (OpenGL expects
    // column-major order by default, and OpenGL ES does not support row-major
    // order at all).
    for x in 0..4 {
        for y in 0..3 {
            // Perform intermediate computation in double precision even if the
            // result is in single-precision, to avoid unnecessary errors.
            let mut sum = 0.0f64;
            for k in 0..3 {
                sum += f64::from(space_matrix[y * 3 + k]) * f64::from(range_matrix[k * 4 + x]);
            }
            conv_matrix_out[x * 4 + y] = sum as f32;
        }
    }

    // Add a row to fill a 4x4 matrix (column-major order).
    conv_matrix_out[3] = 0.0;
    conv_matrix_out[7] = 0.0;
    conv_matrix_out[11] = 0.0;
    conv_matrix_out[15] = 1.0;

    conv_matrix_out
}

/// Determine per-texture GLSL swizzle strings (`opengl_init_swizzle`).
pub fn opengl_init_swizzle(
    tex_count: u32,
    formats: &[u32; PICTURE_PLANE_MAX],
    desc: &VlcChromaDescription,
) -> VlcResult<[Option<&'static str>; PICTURE_PLANE_MAX]> {
    let mut swizzle = [None; PICTURE_PLANE_MAX];

    match desc.plane_count {
        4 => {
            swizzle[0] = Some("r");
            swizzle[1] = Some("r");
            swizzle[2] = Some("r");
            swizzle[3] = Some("r");
        }
        3 => {
            swizzle[0] = Some("r");
            swizzle[1] = Some("r");
            swizzle[2] = Some("r");
        }
        2 => {
            swizzle[0] = Some("r");
            swizzle[1] = if formats[1] == GL_RG {
                Some("rg")
            } else {
                Some("ra")
            };
        }
        1 => {
            // One plane, uploaded into two separate textures for Y and UV or one packed texture.
            let fcc = desc.fcc;
            if fcc == VLC_CODEC_UYVY {
                swizzle[0] = Some("g");
                swizzle[1] = Some("rb");
            } else if fcc == VLC_CODEC_YUYV {
                swizzle[0] = Some("r");
                swizzle[1] = Some("ga");
            } else if fcc == VLC_CODEC_VYUY {
                swizzle[0] = Some("g");
                swizzle[1] = Some("br");
            } else if fcc == VLC_CODEC_YVYU {
                swizzle[0] = Some("r");
                swizzle[1] = Some("ag");
            } else if fcc == VLC_CODEC_V308 {
                if tex_count != 1 {
                    return Err(VlcError::InvalidArg(
                        "V308 chroma requires tex_count == 1".to_string(),
                    ));
                }
                swizzle[0] = Some("rgb");
            } else if fcc == VLC_CODEC_VUYX || fcc == VLC_CODEC_VUYA {
                swizzle[0] = Some("bgr");
            } else if fcc == VLC_CODEC_Y410 || fcc == VLC_CODEC_Y412 {
                swizzle[0] = Some("grb");
            } else {
                return Err(VlcError::Generic(format!("missing chroma: {}", desc.fcc)));
            }
        }
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "unsupported plane_count {} for {}",
                desc.plane_count, desc.fcc
            )));
        }
    }

    Ok(swizzle)
}

fn get_names(
    api_type: VlcGlApiType,
    glsl_version: i32,
    unsigned_sampler: bool,
    is_yuv: bool,
    tex_target: u32,
) -> VlcResult<(&'static str, &'static str)> {
    let has_texture_func = (api_type == VlcGlApiType::OpenGl && glsl_version >= 130)
        || (api_type == VlcGlApiType::OpenGlEs2 && glsl_version >= 300);

    // GLES has no texture rectangle
    let has_texture_rect_func = api_type == VlcGlApiType::OpenGl && glsl_version >= 140;

    match tex_target {
        GL_TEXTURE_EXTERNAL_OES => {
            let glsl_sampler = if is_yuv {
                "__samplerExternal2DY2YEXT"
            } else {
                "samplerExternalOES"
            };
            let texture = if has_texture_func {
                "texture"
            } else {
                "texture2D"
            };
            Ok((glsl_sampler, texture))
        }
        GL_TEXTURE_2D => {
            let glsl_sampler = if unsigned_sampler {
                "usampler2D"
            } else {
                "sampler2D"
            };
            let texture = if has_texture_func {
                "texture"
            } else {
                "texture2D"
            };
            Ok((glsl_sampler, texture))
        }
        GL_TEXTURE_RECTANGLE => {
            let texture = if has_texture_rect_func {
                "texture"
            } else {
                "texture2DRect"
            };
            Ok(("sampler2DRect", texture))
        }
        _ => Err(VlcError::InvalidArg(format!(
            "unsupported OpenGL texture target: 0x{tex_target:04x}"
        ))),
    }
}

fn build_shader_extensions(
    glsl_version: i32,
    supports_sampler3d: bool,
    is_yuv: bool,
    tex_target: u32,
) -> String {
    let image_external = if glsl_version >= 300 {
        "#extension GL_OES_EGL_image_external_essl3 : require\n"
    } else {
        "#extension GL_OES_EGL_image_external : require\n"
    };

    let ext_yuv_target = "#extension GL_EXT_YUV_target : require\n";

    let image_ext = if tex_target == GL_TEXTURE_EXTERNAL_OES {
        if is_yuv {
            ext_yuv_target
        } else {
            image_external
        }
    } else {
        ""
    };

    let texture3d_ext = if supports_sampler3d {
        "#extension GL_OES_texture_3D : enable\n"
    } else {
        ""
    };

    format!("{image_ext}{texture3d_ext}\n")
}

const XYZ12_SHADER_TEMPLATE: &str = "\
uniform sampler2D Textures[1];\
uniform vec4 xyz_gamma = vec4(2.6);\
uniform vec4 rgb_gamma = vec4(1.0/2.2);\
uniform mat4 matrix_xyz_rgb = mat4(\
    3.240454 , -0.9692660, 0.0556434, 0.0,\
   -1.5371385,  1.8760108, -0.2040259, 0.0,\
    -0.4985314, 0.0415560, 1.0572252,  0.0,\
    0.0,      0.0,         0.0,        1.0 \
 );\
vec4 vlc_texture(vec2 tex_coords)\n\
{ \
 vec4 v_in, v_out;\
 v_in  = texture2D(Textures[0], tex_coords);\n\
 v_in = pow(v_in, xyz_gamma);\
 v_out = matrix_xyz_rgb * v_in ;\
 v_out = pow(v_out, rgb_gamma) ;\
 v_out = clamp(v_out, 0.0, 1.0) ;\
 return v_out;\
}\n";

impl VlcGlSampler {
    /// Open and initialize a new OpenGL sampler using built-in chroma lookup (`Open`).
    pub fn open(config: VlcGlSamplerConfig) -> VlcResult<Self> {
        let desc = VlcChromaDescription::from_fourcc(config.fmt_in.i_chroma).ok_or_else(|| {
            VlcError::Generic(format!(
                "opengl sampler: unknown chroma description {}",
                config.fmt_in.i_chroma
            ))
        })?;
        Self::open_with_chroma_desc(config, &desc)
    }

    /// Open and initialize a new OpenGL sampler with an explicit chroma description.
    pub fn open_with_chroma_desc(
        config: VlcGlSamplerConfig,
        desc: &VlcChromaDescription,
    ) -> VlcResult<Self> {
        let unsigned_sampler = matches!(config.formats[0], GL_RED_INTEGER | GL_RG_INTEGER);

        let api = config.api;
        let (precision, version, glsl_version) = if api.is_gles {
            let precision = format!(
                "precision highp float;\n\
                 precision highp sampler2D;\n\
                 {}{}",
                if api.supports_sampler3d {
                    "precision highp sampler3D;\n"
                } else {
                    ""
                },
                if unsigned_sampler {
                    "precision highp usampler2D;\n"
                } else {
                    ""
                }
            );
            let (version, glsl_ver) = if api.glsl_version >= 300 {
                ("#version 300 es\n".to_string(), 300)
            } else {
                ("#version 100\n".to_string(), 100)
            };
            (precision, version, glsl_ver)
        } else {
            // GLSL version 420+ breaks backwards compatibility with pre-GLSL 130
            // syntax, which we use in our vertex/fragment shaders.
            let glsl_ver = api.glsl_version.min(410);
            (
                "// no precision\n".to_string(),
                format!("#version {glsl_ver}\n"),
                glsl_ver,
            )
        };

        let mut sampler = Self {
            fmt_in: config.fmt_in,
            tex_count: config.tex_count,
            tex_widths: config.tex_widths,
            tex_heights: config.tex_heights,
            tex_target: config.tex_target,
            formats: config.formats,
            half_float: config.half_float,
            pic_to_tex_matrix: MATRIX2X3_IDENTITY,
            shader: VlcGlShader {
                version,
                precision,
                extensions: None,
                body: String::new(),
            },
            warnings: Vec::new(),
            priv_data: SamplerPriv {
                api,
                pic: VlcGlPicture::default(),
                uloc: SamplerUloc::default(),
                yuv_color: false,
                unsigned_sampler,
                conv_matrix: [0.0; 16],
                expose_planes: config.expose_planes,
                plane: 0,
                glsl_version,
                mode: SamplerMode::Base,
            },
        };

        sampler.opengl_fragment_shader_init(desc, config.expose_planes)?;
        Ok(sampler)
    }

    /// Returns the computed 4x4 column-major YUV-to-RGB conversion matrix.
    pub fn conv_matrix(&self) -> &[f32; 16] {
        &self.priv_data.conv_matrix
    }

    /// Returns whether the sampler performs YUV-to-RGB color conversion.
    pub fn is_yuv_color(&self) -> bool {
        self.priv_data.yuv_color
    }

    /// Returns whether an unsigned integer sampler (`usampler2D`) is used.
    pub fn is_unsigned_sampler(&self) -> bool {
        self.priv_data.unsigned_sampler
    }

    /// Returns the effective GLSL version selected for the sampler.
    pub fn glsl_version(&self) -> i32 {
        self.priv_data.glsl_version
    }

    /// Returns whether `expose_planes` mode is active.
    pub fn is_expose_planes(&self) -> bool {
        self.priv_data.expose_planes
    }

    /// Returns the currently selected plane index (for `expose_planes = true`).
    pub fn selected_plane(&self) -> u32 {
        self.priv_data.plane
    }

    /// Fetch uniform locations from a linked GL program (`vlc_gl_sampler_FetchLocations`).
    pub fn fetch_locations(&mut self, gl: &mut impl GlUniformOps, program: u32) -> VlcResult<()> {
        match self.priv_data.mode {
            SamplerMode::Base => self.sampler_base_fetch_locations(gl, program),
            SamplerMode::Planes => self.sampler_planes_fetch_locations(gl, program),
            SamplerMode::Xyz12 => self.sampler_xyz12_fetch_locations(gl, program),
        }
    }

    /// Load uniform values and bind textures for the current picture (`vlc_gl_sampler_Load`).
    pub fn load(&self, gl: &mut impl GlUniformOps) -> VlcResult<()> {
        match self.priv_data.mode {
            SamplerMode::Base => self.sampler_base_load(gl),
            SamplerMode::Planes => self.sampler_planes_load(gl),
            SamplerMode::Xyz12 => self.sampler_xyz12_load(gl),
        }
    }

    /// Update the active OpenGL picture (`vlc_gl_sampler_Update`).
    pub fn update(&mut self, picture: &VlcGlPicture) -> VlcResult<()> {
        self.priv_data.pic = *picture;
        self.pic_to_tex_matrix = picture.mtx;
        Ok(())
    }

    /// Select the plane to expose in `expose_planes` mode (`vlc_gl_sampler_SelectPlane`).
    pub fn select_plane(&mut self, plane: u32) {
        self.priv_data.plane = plane;
    }

    /// Release sampler resources (`sampler_close`).
    pub fn close(self) {
        // Pure-Rust RAII drops owned strings and state cleanly.
    }

    fn sampler_yuv_base_init(
        &mut self,
        desc: &VlcChromaDescription,
        yuv_space: VideoColorSpace,
    ) -> VlcResult<()> {
        // The current implementation always converts from limited to full range.
        let range = VideoColorRange::Limited;
        let mut matrix = init_conv_matrix(yuv_space, range);

        // If using half_float, multiply the conversion matrix by 255 because
        // half-float YUV planes store values in [0..1].
        if self.half_float {
            for elem in &mut matrix[..12] {
                *elem *= 255.0;
            }
        }

        if desc.pixel_size == 2
            && desc.fcc != VLC_CODEC_P010
            && desc.fcc != VLC_CODEC_P012
            && desc.fcc != VLC_CODEC_P016
            && desc.fcc != VLC_CODEC_P210
            && desc.fcc != VLC_CODEC_P410
        {
            if desc.pixel_bits == 0 || desc.pixel_bits > 16 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid pixel_bits {} for 16-bit chroma {}",
                    desc.pixel_bits, desc.fcc
                )));
            }
            // Do a bit shift if samples are stored on LSB.
            let yuv_range_correction =
                ((1u32 << 16) - 1) as f32 / ((1u32 << desc.pixel_bits) - 1) as f32;
            for elem in &mut matrix[..12] {
                *elem *= yuv_range_correction;
            }
        }

        self.priv_data.yuv_color = true;

        // Some formats require swapping the U and V components (columns 1 and 2).
        let swap_uv = desc.fcc == VLC_CODEC_YV12 || desc.fcc == VLC_CODEC_NV21;
        if swap_uv {
            for row in 0..4 {
                matrix.swap(4 + row, 8 + row);
            }
        }

        self.priv_data.conv_matrix = matrix;
        Ok(())
    }

    fn sampler_base_fetch_locations(
        &mut self,
        gl: &mut impl GlUniformOps,
        program: u32,
    ) -> VlcResult<()> {
        if self.priv_data.yuv_color {
            let loc = gl.get_uniform_location(program, "ConvMatrix");
            if loc == -1 {
                return Err(VlcError::NotFound("uniform ConvMatrix".to_string()));
            }
            self.priv_data.uloc.conv_matrix = loc;
        }

        let tex_count = self.tex_count as usize;
        // tex_count >= PICTURE_PLANE_MAX (5) would overflow uloc.textures.
        if tex_count >= PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {tex_count} >= PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }

        for i in 0..tex_count {
            let tex_name = format!("Textures[{i}]");
            let tex_loc = gl.get_uniform_location(program, &tex_name);
            if tex_loc == -1 {
                return Err(VlcError::NotFound(format!("uniform {tex_name}")));
            }
            self.priv_data.uloc.textures[i] = tex_loc;

            if self.tex_target == GL_TEXTURE_RECTANGLE {
                let size_name = format!("TexSizes[{i}]");
                let size_loc = gl.get_uniform_location(program, &size_name);
                if size_loc == -1 {
                    return Err(VlcError::NotFound(format!("uniform {size_name}")));
                }
                self.priv_data.uloc.tex_sizes[i] = size_loc;
            }
        }

        Ok(())
    }

    fn sampler_base_load(&self, gl: &mut impl GlUniformOps) -> VlcResult<()> {
        let tex_count = self.tex_count as usize;
        if tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {tex_count} > PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }

        if self.priv_data.yuv_color {
            gl.uniform_matrix4fv(
                self.priv_data.uloc.conv_matrix,
                1,
                false,
                &self.priv_data.conv_matrix,
            );
        }

        for i in 0..tex_count {
            gl.uniform_1i(self.priv_data.uloc.textures[i], i as i32);
            let tex_id = self.priv_data.pic.textures[i];
            if tex_id == 0 {
                return Err(VlcError::InvalidArg(format!(
                    "picture texture[{i}] is 0"
                )));
            }
            gl.active_texture(GL_TEXTURE0 + i as u32);
            gl.bind_texture(self.tex_target, tex_id);
        }

        if self.tex_target == GL_TEXTURE_RECTANGLE {
            for i in 0..tex_count {
                gl.uniform_2f(
                    self.priv_data.uloc.tex_sizes[i],
                    self.tex_widths[i] as f32,
                    self.tex_heights[i] as f32,
                );
            }
        }

        Ok(())
    }

    fn sampler_xyz12_fetch_locations(
        &mut self,
        gl: &mut impl GlUniformOps,
        program: u32,
    ) -> VlcResult<()> {
        let loc = gl.get_uniform_location(program, "Textures[0]");
        if loc == -1 {
            return Err(VlcError::NotFound("uniform Textures[0]".to_string()));
        }
        self.priv_data.uloc.textures[0] = loc;
        Ok(())
    }

    fn sampler_xyz12_load(&self, gl: &mut impl GlUniformOps) -> VlcResult<()> {
        gl.uniform_1i(self.priv_data.uloc.textures[0], 0);
        let tex_id = self.priv_data.pic.textures[0];
        if tex_id == 0 {
            return Err(VlcError::InvalidArg("picture texture[0] is 0".to_string()));
        }
        gl.active_texture(GL_TEXTURE0);
        gl.bind_texture(self.tex_target, tex_id);
        Ok(())
    }

    fn xyz12_shader_init(&mut self) -> VlcResult<()> {
        self.priv_data.mode = SamplerMode::Xyz12;
        self.shader.body = XYZ12_SHADER_TEMPLATE.to_string();
        Ok(())
    }

    fn sampler_planes_fetch_locations(
        &mut self,
        gl: &mut impl GlUniformOps,
        program: u32,
    ) -> VlcResult<()> {
        let tex_loc = gl.get_uniform_location(program, "Texture");
        if tex_loc == -1 {
            return Err(VlcError::NotFound("uniform Texture".to_string()));
        }
        self.priv_data.uloc.textures[0] = tex_loc;

        if self.tex_target == GL_TEXTURE_RECTANGLE {
            let size_loc = gl.get_uniform_location(program, "TexSize");
            if size_loc == -1 {
                return Err(VlcError::NotFound("uniform TexSize".to_string()));
            }
            self.priv_data.uloc.tex_sizes[0] = size_loc;
        }

        Ok(())
    }

    fn sampler_planes_load(&self, gl: &mut impl GlUniformOps) -> VlcResult<()> {
        let plane = self.priv_data.plane as usize;
        if plane >= PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "selected plane {plane} >= PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }

        gl.uniform_1i(self.priv_data.uloc.textures[0], 0);
        let tex_id = self.priv_data.pic.textures[plane];
        if tex_id == 0 {
            return Err(VlcError::InvalidArg(format!(
                "picture texture[{plane}] is 0"
            )));
        }
        gl.active_texture(GL_TEXTURE0);
        gl.bind_texture(self.tex_target, tex_id);

        if self.tex_target == GL_TEXTURE_RECTANGLE {
            gl.uniform_2f(
                self.priv_data.uloc.tex_sizes[0],
                self.tex_widths[plane] as f32,
                self.tex_heights[plane] as f32,
            );
        }

        Ok(())
    }

    fn sampler_planes_init(&mut self, is_yuv: bool) -> VlcResult<()> {
        let tex_target = self.tex_target;
        let (sampler_type, texture_fn) = get_names(
            self.priv_data.api.api_type,
            self.priv_data.glsl_version,
            self.priv_data.unsigned_sampler,
            is_yuv,
            tex_target,
        )?;

        let mut body = String::new();
        let _ = writeln!(body, "uniform {sampler_type} Texture;");
        if tex_target == GL_TEXTURE_RECTANGLE {
            body.push_str("uniform vec2 TexSize;\n");
        }
        body.push_str("vec4 vlc_texture(vec2 tex_coords) {\n");
        if tex_target == GL_TEXTURE_RECTANGLE {
            // The coordinates are in texel values, not normalized.
            body.push_str(" tex_coords = TexSize * tex_coords;\n");
        }
        let _ = writeln!(body, "  return {texture_fn}(Texture, tex_coords);");
        body.push_str("}\n");

        self.shader.extensions = Some(build_shader_extensions(
            self.priv_data.glsl_version,
            self.priv_data.api.supports_sampler3d,
            is_yuv,
            tex_target,
        ));
        self.shader.body = body;
        self.priv_data.mode = SamplerMode::Planes;
        Ok(())
    }

    fn opengl_fragment_shader_init(
        &mut self,
        desc: &VlcChromaDescription,
        expose_planes: bool,
    ) -> VlcResult<()> {
        let chroma = self.fmt_in.i_chroma;
        let yuv_space = self.fmt_in.space;
        let tex_target = self.tex_target;
        let is_yuv = desc.is_yuv();

        self.priv_data.expose_planes = expose_planes;
        self.priv_data.plane = 0;

        if expose_planes {
            return self.sampler_planes_init(is_yuv);
        }

        if chroma == VLC_CODEC_XYZ_12L || chroma == VLC_CODEC_XYZ_12B {
            return self.xyz12_shader_init();
        }

        let is_y21x_packed = chroma == VLC_CODEC_Y210 || chroma == VLC_CODEC_Y212;

        let mut swizzle_per_tex = [None; PICTURE_PLANE_MAX];
        if is_yuv {
            self.sampler_yuv_base_init(desc, yuv_space)?;
            if !is_y21x_packed {
                swizzle_per_tex =
                    opengl_init_swizzle(self.tex_count, &self.formats, desc)?;
            }
        }

        let (glsl_sampler, lookup) = get_names(
            self.priv_data.api.api_type,
            self.priv_data.glsl_version,
            self.priv_data.unsigned_sampler,
            is_yuv,
            tex_target,
        )?;

        if self.fmt_in.transfer == VideoTransferFunc::SmpteSt2084
            || self.fmt_in.primaries == VideoColorPrimaries::Bt2020
        {
            self.warnings.push(
                "VLC needs to be built with support for libplacebo \
                 in order to display wide gamut or HDR signals correctly."
                    .to_string(),
            );
        }

        let tex_count = self.tex_count as usize;
        if tex_count >= PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {tex_count} >= PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
            )));
        }

        let mut body = String::new();
        let _ = writeln!(body, "uniform {glsl_sampler} Textures[{tex_count}];");
        if tex_target == GL_TEXTURE_RECTANGLE {
            let _ = writeln!(body, "uniform vec2 TexSizes[{tex_count}];");
        }
        if is_yuv {
            body.push_str("uniform mat4 ConvMatrix;\n");
        }
        body.push_str("vec4 vlc_texture(vec2 tex_coords) {\n");

        let color_count: usize;
        if is_y21x_packed {
            if !is_yuv || tex_count != 1 {
                return Err(VlcError::InvalidArg(
                    "Y210/Y212 packed format requires YUV and tex_count == 1".to_string(),
                ));
            }
            // Y210/Y212: packed 4:2:2, each 8-byte texel holds 2 pixels:
            // [Y0:16][U:16][Y1:16][V:16] -> sampled as (R=Y0, G=U, B=Y1, A=V).
            body.push_str(
                " ivec2 _ts = textureSize(Textures[0], 0);\n\
                 int _px = int(tex_coords.x * float(_ts.x) * 2.0);\n\
                 int _py = int(tex_coords.y * float(_ts.y));\n\
                 vec4 _t = texelFetch(Textures[0], ivec2(_px >> 1, _py), 0);\n\
                 float _Y = ((_px & 1) == 0) ? _t.r : _t.b;\n\
                 vec4 pixel = vec4(_Y, _t.g, _t.a, 1.0);\n\
                 vec4 result = ConvMatrix * pixel;\n",
            );
            color_count = 3;
        } else if is_yuv {
            if self.priv_data.unsigned_sampler {
                for i in 0..tex_count {
                    if tex_target == GL_TEXTURE_RECTANGLE {
                        let _ = writeln!(
                            body,
                            " uvec4 t{i} = {lookup}(Textures[{i}], TexSizes[{i}] * tex_coords);"
                        );
                    } else {
                        let _ = writeln!(
                            body,
                            " uvec4 t{i} = {lookup}(Textures[{i}], tex_coords);"
                        );
                    }
                }
            }

            body.push_str(" vec4 pixel = vec4(\n");
            let mut acc_colors = 0usize;
            for (i, swizzle_opt) in swizzle_per_tex.iter().enumerate().take(tex_count) {
                let swizzle = swizzle_opt.ok_or_else(|| {
                    VlcError::Generic(format!("missing swizzle for texture {i}"))
                })?;
                acc_colors += swizzle.len();
                if acc_colors >= PICTURE_PLANE_MAX {
                    return Err(VlcError::InvalidArg(format!(
                        "color_count {acc_colors} >= PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})"
                    )));
                }
                if i > 0 {
                    body.push_str("  ,");
                }
                if self.priv_data.unsigned_sampler {
                    let _ = writeln!(body, "  float(t{i}.{swizzle}) / 65535.0");
                } else if tex_target == GL_TEXTURE_RECTANGLE {
                    let _ = writeln!(
                        body,
                        "  {lookup}(Textures[{i}], TexSizes[{i}] * tex_coords).{swizzle}"
                    );
                } else {
                    let _ = writeln!(body, "  {lookup}(Textures[{i}], tex_coords).{swizzle}");
                }
            }
            if acc_colors == 3 {
                body.push_str("  ,  1.0);\n");
            } else {
                body.push_str(");\n");
            }
            body.push_str(" vec4 result = ConvMatrix * pixel;\n");
            color_count = acc_colors;
        } else {
            if tex_target == GL_TEXTURE_RECTANGLE {
                body.push_str(" tex_coords *= TexSizes[0];\n");
            }
            let _ = writeln!(body, " vec4 result = {lookup}(Textures[0], tex_coords);");
            color_count = 1;
        }

        if yuv_space != VideoColorSpace::Undef && color_count != 3 && color_count != 4 {
            return Err(VlcError::InvalidArg(format!(
                "unexpected color_count {color_count} for YUV colorspace"
            )));
        }

        body.push_str(" return result;\n}\n");

        self.shader.extensions = Some(build_shader_extensions(
            self.priv_data.glsl_version,
            self.priv_data.api.supports_sampler3d,
            is_yuv,
            tex_target,
        ));
        self.shader.body = body;
        self.priv_data.mode = SamplerMode::Base;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockGl {
        uniforms: HashMap<String, i32>,
        bound_textures: Vec<(u32, u32)>,
        last_active_tex: u32,
        uniform_1i_calls: Vec<(i32, i32)>,
        uniform_2f_calls: Vec<(i32, f32, f32)>,
        matrix_calls: Vec<(i32, [f32; 16])>,
    }

    impl MockGl {
        fn with_names(names: &[&str]) -> Self {
            let mut m = Self::default();
            for (idx, name) in names.iter().enumerate() {
                m.uniforms.insert((*name).to_string(), idx as i32 + 1);
            }
            m
        }
    }

    impl GlUniformOps for MockGl {
        fn get_uniform_location(&mut self, _program: u32, name: &str) -> i32 {
            *self.uniforms.get(name).unwrap_or(&-1)
        }

        fn uniform_matrix4fv(&mut self, location: i32, _count: i32, _transpose: bool, value: &[f32]) {
            let mut arr = [0.0f32; 16];
            arr.copy_from_slice(&value[..16]);
            self.matrix_calls.push((location, arr));
        }

        fn uniform_1i(&mut self, location: i32, v0: i32) {
            self.uniform_1i_calls.push((location, v0));
        }

        fn uniform_2f(&mut self, location: i32, v0: f32, v1: f32) {
            self.uniform_2f_calls.push((location, v0, v1));
        }

        fn active_texture(&mut self, texture: u32) {
            self.last_active_tex = texture;
        }

        fn bind_texture(&mut self, target: u32, texture: u32) {
            self.bound_textures.push((target, texture));
        }
    }

    #[test]
    fn conv_matrix_bt709_and_uv_swap() {
        let m = init_conv_matrix(VideoColorSpace::Bt709, VideoColorRange::Limited);
        // Column-major 4th row must be [0, 0, 0, 1].
        assert_eq!([m[3], m[7], m[11], m[15]], [0.0, 0.0, 0.0, 1.0]);
        // Limited-range luma scale on Y channel = 255/219.
        assert!((m[0] - (255.0 / 219.0)).abs() < 1e-5);
        assert!((m[1] - (255.0 / 219.0)).abs() < 1e-5);
        assert!((m[2] - (255.0 / 219.0)).abs() < 1e-5);

        let mut cfg = VlcGlSamplerConfig::default();
        cfg.fmt_in.i_chroma = VLC_CODEC_YV12;
        cfg.fmt_in.space = VideoColorSpace::Bt709;
        cfg.tex_count = 3;
        let sampler = VlcGlSampler::open(cfg).expect("YV12 sampler should open");
        let yv12_m = sampler.conv_matrix();
        // U and V columns (1 and 2) are swapped relative to I420.
        assert!((yv12_m[4] - m[8]).abs() < 1e-6);
        assert!((yv12_m[8] - m[4]).abs() < 1e-6);
    }

    #[test]
    fn shader_generation_i420_and_y210_and_xyz12() {
        let mut cfg = VlcGlSamplerConfig::default();
        cfg.fmt_in.i_chroma = VLC_CODEC_I420;
        cfg.fmt_in.space = VideoColorSpace::Bt601;
        cfg.tex_count = 3;
        let sampler = VlcGlSampler::open(cfg).expect("I420 sampler should open");
        assert_eq!(sampler.shader.version, "#version 130\n");
        assert_eq!(sampler.shader.precision, "// no precision\n");
        assert!(sampler.shader.body.contains("uniform sampler2D Textures[3];"));
        assert!(sampler.shader.body.contains("uniform mat4 ConvMatrix;"));
        assert!(sampler.shader.body.contains("texture(Textures[2], tex_coords).r"));

        let mut cfg_y210 = VlcGlSamplerConfig::default();
        cfg_y210.fmt_in.i_chroma = VLC_CODEC_Y210;
        cfg_y210.fmt_in.space = VideoColorSpace::Bt2020;
        cfg_y210.tex_count = 1;
        let s_y210 = VlcGlSampler::open(cfg_y210).expect("Y210 sampler should open");
        assert!(s_y210.shader.body.contains("texelFetch(Textures[0]"));

        let mut cfg_xyz = VlcGlSamplerConfig::default();
        cfg_xyz.fmt_in.i_chroma = VLC_CODEC_XYZ_12L;
        cfg_xyz.tex_count = 1;
        let s_xyz = VlcGlSampler::open(cfg_xyz).expect("XYZ12 sampler should open");
        assert!(s_xyz.shader.body.contains("matrix_xyz_rgb"));
    }

    #[test]
    fn gles_unsigned_and_expose_planes_lifecycle() {
        let mut cfg = VlcGlSamplerConfig::default();
        cfg.api = VlcGlApi {
            glsl_version: 310,
            is_gles: true,
            supports_multisample: false,
            supports_sampler3d: true,
            api_type: VlcGlApiType::OpenGlEs2,
        };
        cfg.fmt_in.i_chroma = VLC_CODEC_I420_10L;
        cfg.fmt_in.space = VideoColorSpace::Bt709;
        cfg.formats[0] = GL_RED_INTEGER;
        cfg.tex_count = 3;
        cfg.expose_planes = true;
        cfg.tex_target = GL_TEXTURE_RECTANGLE;
        cfg.tex_widths = [1920, 960, 960, 0, 0];
        cfg.tex_heights = [1080, 540, 540, 0, 0];

        let mut sampler = VlcGlSampler::open(cfg).expect("expose_planes sampler should open");
        assert!(sampler.is_expose_planes());
        assert_eq!(sampler.glsl_version(), 300);
        assert_eq!(sampler.shader.version, "#version 300 es\n");
        assert!(sampler.shader.precision.contains("precision highp usampler2D;"));
        assert!(sampler.shader.body.contains("uniform sampler2DRect Texture;"));
        assert!(sampler.shader.body.contains("uniform vec2 TexSize;"));

        let mut gl = MockGl::with_names(&["Texture", "TexSize"]);
        sampler.fetch_locations(&mut gl, 42).expect("fetch_locations");
        sampler.select_plane(1);
        let pic = VlcGlPicture {
            textures: [11, 22, 33, 0, 0],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: true,
        };
        sampler.update(&pic).expect("update");
        sampler.load(&mut gl).expect("load");
        assert_eq!(gl.bound_textures, vec![(GL_TEXTURE_RECTANGLE, 22)]);
        assert_eq!(gl.uniform_2f_calls, vec![(2, 960.0, 540.0)]);
        sampler.close();
    }
}
