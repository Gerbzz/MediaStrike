//! Pure-Rust port of `videolan/vlc` `modules/video_output/drm/buffers.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/drm/buffers.c` ("DRM dumb buffers")
//! - Copyright © 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides safe, self-contained pure-Rust types and functions
//! implementing VLC's DRM dumb buffer and DRM framebuffer allocation logic
//! (`vlc_drm_dumb_alloc`, `vlc_drm_dumb_alloc_fb`, `vlc_drm_dumb_get_fb_id`,
//! and RAII teardown mirroring `vlc_drm_dumb_destroy` / `vlc_drm_dumb_buf_destroy`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Invalid DRM pixel format sentinel (`DRM_FORMAT_INVALID`).
pub const DRM_FORMAT_INVALID: u32 = 0;

/// Big-endian modifier bit in DRM FourCC definitions (`DRM_FORMAT_BIG_ENDIAN`).
pub const DRM_FORMAT_BIG_ENDIAN: u32 = 1 << 31;

/// Maximum number of picture planes in VLC (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Constructs a DRM FourCC code from four ASCII bytes (`fourcc_code`).
pub const fn drm_fourcc_code(a: u8, b: u8, c: u8, d: u8) -> u32 {
    (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
}

// --- DRM pixel format constants (`drm_fourcc.h`) ---
pub const DRM_FORMAT_RGB332: u32 = drm_fourcc_code(b'R', b'G', b'B', b'8');
pub const DRM_FORMAT_BGR233: u32 = drm_fourcc_code(b'B', b'G', b'R', b'8');
pub const DRM_FORMAT_XRGB1555: u32 = drm_fourcc_code(b'X', b'R', b'1', b'5');
pub const DRM_FORMAT_XBGR1555: u32 = drm_fourcc_code(b'X', b'B', b'1', b'5');
pub const DRM_FORMAT_RGB565: u32 = drm_fourcc_code(b'R', b'G', b'1', b'6');
pub const DRM_FORMAT_BGR565: u32 = drm_fourcc_code(b'B', b'G', b'1', b'6');
pub const DRM_FORMAT_RGB888: u32 = drm_fourcc_code(b'R', b'G', b'2', b'4');
pub const DRM_FORMAT_BGR888: u32 = drm_fourcc_code(b'B', b'G', b'2', b'4');
pub const DRM_FORMAT_XRGB8888: u32 = drm_fourcc_code(b'X', b'R', b'2', b'4');
pub const DRM_FORMAT_XBGR8888: u32 = drm_fourcc_code(b'X', b'B', b'2', b'4');
pub const DRM_FORMAT_RGBX8888: u32 = drm_fourcc_code(b'R', b'X', b'2', b'4');
pub const DRM_FORMAT_BGRX8888: u32 = drm_fourcc_code(b'B', b'X', b'2', b'4');
pub const DRM_FORMAT_ARGB8888: u32 = drm_fourcc_code(b'A', b'R', b'2', b'4');
pub const DRM_FORMAT_ABGR8888: u32 = drm_fourcc_code(b'A', b'B', b'2', b'4');
pub const DRM_FORMAT_RGBA8888: u32 = drm_fourcc_code(b'R', b'A', b'2', b'4');
pub const DRM_FORMAT_BGRA8888: u32 = drm_fourcc_code(b'B', b'A', b'2', b'4');
pub const DRM_FORMAT_ABGR2101010: u32 = drm_fourcc_code(b'A', b'B', b'3', b'0');
pub const DRM_FORMAT_YUYV: u32 = drm_fourcc_code(b'Y', b'U', b'Y', b'V');
pub const DRM_FORMAT_YVYU: u32 = drm_fourcc_code(b'Y', b'V', b'Y', b'U');
pub const DRM_FORMAT_UYVY: u32 = drm_fourcc_code(b'U', b'Y', b'V', b'Y');
pub const DRM_FORMAT_VYUY: u32 = drm_fourcc_code(b'V', b'Y', b'U', b'Y');
pub const DRM_FORMAT_AYUV: u32 = drm_fourcc_code(b'A', b'Y', b'U', b'V');
pub const DRM_FORMAT_NV12: u32 = drm_fourcc_code(b'N', b'V', b'1', b'2');
pub const DRM_FORMAT_NV21: u32 = drm_fourcc_code(b'N', b'V', b'2', b'1');
pub const DRM_FORMAT_NV16: u32 = drm_fourcc_code(b'N', b'V', b'1', b'6');
pub const DRM_FORMAT_NV61: u32 = drm_fourcc_code(b'N', b'V', b'6', b'1');
pub const DRM_FORMAT_NV24: u32 = drm_fourcc_code(b'N', b'V', b'2', b'4');
pub const DRM_FORMAT_NV42: u32 = drm_fourcc_code(b'N', b'V', b'4', b'2');
pub const DRM_FORMAT_P010: u32 = drm_fourcc_code(b'P', b'0', b'1', b'0');
pub const DRM_FORMAT_P016: u32 = drm_fourcc_code(b'P', b'0', b'1', b'6');
pub const DRM_FORMAT_YUV410: u32 = drm_fourcc_code(b'Y', b'U', b'V', b'9');
pub const DRM_FORMAT_YUV411: u32 = drm_fourcc_code(b'Y', b'U', b'1', b'1');
pub const DRM_FORMAT_YUV420: u32 = drm_fourcc_code(b'Y', b'U', b'1', b'2');
pub const DRM_FORMAT_YVU420: u32 = drm_fourcc_code(b'Y', b'V', b'1', b'2');
pub const DRM_FORMAT_YUV422: u32 = drm_fourcc_code(b'Y', b'U', b'1', b'6');
pub const DRM_FORMAT_YUV444: u32 = drm_fourcc_code(b'Y', b'U', b'2', b'4');

// --- VLC codec / chroma FourCC constants (`vlc_fourcc.h`) ---
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"R01L");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"XRGB");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RGB3");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BGR1");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"R16B");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"B16B");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BGR5");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"R15B");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"RV8 ");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"BGR8");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

const FOURCC_LIST: &[(u32, VlcFourcc)] = &[
    (DRM_FORMAT_ARGB8888, VLC_CODEC_BGRA),
    (DRM_FORMAT_ABGR8888, VLC_CODEC_RGBA),
    (DRM_FORMAT_BGRA8888, VLC_CODEC_ARGB),
    (DRM_FORMAT_RGBA8888, VLC_CODEC_ABGR),
    #[cfg(target_endian = "little")]
    (DRM_FORMAT_ABGR2101010, VLC_CODEC_RGBA10LE),
    (DRM_FORMAT_XRGB8888, VLC_CODEC_BGRX),
    (DRM_FORMAT_XBGR8888, VLC_CODEC_RGBX),
    (DRM_FORMAT_RGBX8888, VLC_CODEC_XBGR),
    (DRM_FORMAT_BGRX8888, VLC_CODEC_XRGB),
    (DRM_FORMAT_RGB888, VLC_CODEC_BGR24),
    (DRM_FORMAT_BGR888, VLC_CODEC_RGB24),
    (DRM_FORMAT_RGB565, VLC_CODEC_RGB565LE),
    (DRM_FORMAT_BGR565, VLC_CODEC_BGR565LE),
    (DRM_FORMAT_RGB565 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_RGB565BE),
    (DRM_FORMAT_BGR565 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_BGR565BE),
    (DRM_FORMAT_XRGB1555, VLC_CODEC_RGB555LE),
    (DRM_FORMAT_XBGR1555, VLC_CODEC_BGR555LE),
    (DRM_FORMAT_XRGB1555 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_RGB555BE),
    (DRM_FORMAT_RGB332, VLC_CODEC_RGB332),
    (DRM_FORMAT_BGR233, VLC_CODEC_BGR233),
    (DRM_FORMAT_YUYV, VLC_CODEC_YUYV),
    (DRM_FORMAT_YVYU, VLC_CODEC_YVYU),
    (DRM_FORMAT_UYVY, VLC_CODEC_UYVY),
    (DRM_FORMAT_VYUY, VLC_CODEC_VYUY),
    (DRM_FORMAT_AYUV, VLC_CODEC_VUYA),
    (DRM_FORMAT_NV12, VLC_CODEC_NV12),
    (DRM_FORMAT_NV21, VLC_CODEC_NV21),
    (DRM_FORMAT_NV16, VLC_CODEC_NV16),
    (DRM_FORMAT_NV61, VLC_CODEC_NV61),
    (DRM_FORMAT_NV24, VLC_CODEC_NV24),
    (DRM_FORMAT_NV42, VLC_CODEC_NV42),
    (DRM_FORMAT_P010, VLC_CODEC_P010),
    (DRM_FORMAT_P016, VLC_CODEC_P016),
    (DRM_FORMAT_YUV410, VLC_CODEC_I410),
    (DRM_FORMAT_YUV411, VLC_CODEC_I411),
    (DRM_FORMAT_YUV420, VLC_CODEC_I420),
    (DRM_FORMAT_YVU420, VLC_CODEC_YV12),
    (DRM_FORMAT_YUV422, VLC_CODEC_I422),
    (DRM_FORMAT_YUV444, VLC_CODEC_I444),
];

/// Converts a VLC pixel format FourCC to a DRM pixel format (`vlc_drm_fourcc`).
///
/// Returns [`DRM_FORMAT_INVALID`] (`0`) if no mapping exists.
pub fn vlc_drm_fourcc(vlc_fourcc: VlcFourcc) -> u32 {
    for &(drm, vlc) in FOURCC_LIST {
        if vlc == vlc_fourcc {
            return drm;
        }
    }
    DRM_FORMAT_INVALID
}

/// Converts a DRM pixel format identifier to a VLC FourCC (`vlc_fourcc_drm`).
///
/// Returns `VlcFourcc(0)` if no mapping exists.
pub fn vlc_fourcc_drm(drm_fourcc: u32) -> VlcFourcc {
    for &(drm, vlc) in FOURCC_LIST {
        if drm == drm_fourcc {
            return vlc;
        }
    }
    VlcFourcc(0)
}

#[derive(Copy, Clone, Debug)]
struct PlaneDesc {
    w_num: u32,
    w_den: u32,
    h_num: u32,
    h_den: u32,
    pixel_size: u32,
}

#[derive(Copy, Clone, Debug)]
struct ChromaDesc {
    bpp: u32,
    planes: &'static [PlaneDesc],
}

const PLANE_1X1_B4: &[PlaneDesc] = &[PlaneDesc {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
    pixel_size: 4,
}];
const PLANE_1X1_B3: &[PlaneDesc] = &[PlaneDesc {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
    pixel_size: 3,
}];
const PLANE_1X1_B2: &[PlaneDesc] = &[PlaneDesc {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
    pixel_size: 2,
}];
const PLANE_1X1_B1: &[PlaneDesc] = &[PlaneDesc {
    w_num: 1,
    w_den: 1,
    h_num: 1,
    h_den: 1,
    pixel_size: 1,
}];
const PLANES_SEMIPLANAR_420_B1: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 2, pixel_size: 2 },
];
const PLANES_SEMIPLANAR_420_B2: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 2 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 2, pixel_size: 4 },
];
const PLANES_SEMIPLANAR_422_B1: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 1, pixel_size: 2 },
];
const PLANES_SEMIPLANAR_444_B1: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 2 },
];
const PLANES_PLANAR_410: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 4, h_num: 1, h_den: 4, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 4, h_num: 1, h_den: 4, pixel_size: 1 },
];
const PLANES_PLANAR_411: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 4, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 4, h_num: 1, h_den: 1, pixel_size: 1 },
];
const PLANES_PLANAR_420: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 2, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 2, pixel_size: 1 },
];
const PLANES_PLANAR_422: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 2, h_num: 1, h_den: 1, pixel_size: 1 },
];
const PLANES_PLANAR_444: &[PlaneDesc] = &[
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
    PlaneDesc { w_num: 1, w_den: 1, h_num: 1, h_den: 1, pixel_size: 1 },
];

fn lookup_chroma_desc(chroma: VlcFourcc) -> Option<ChromaDesc> {
    if chroma == VLC_CODEC_BGRA
        || chroma == VLC_CODEC_RGBA
        || chroma == VLC_CODEC_ARGB
        || chroma == VLC_CODEC_ABGR
        || chroma == VLC_CODEC_BGRX
        || chroma == VLC_CODEC_RGBX
        || chroma == VLC_CODEC_XBGR
        || chroma == VLC_CODEC_XRGB
        || chroma == VLC_CODEC_RGBA10LE
        || chroma == VLC_CODEC_VUYA
    {
        return Some(ChromaDesc { bpp: 32, planes: PLANE_1X1_B4 });
    }
    if chroma == VLC_CODEC_BGR24 || chroma == VLC_CODEC_RGB24 {
        return Some(ChromaDesc { bpp: 24, planes: PLANE_1X1_B3 });
    }
    if chroma == VLC_CODEC_RGB565LE
        || chroma == VLC_CODEC_BGR565LE
        || chroma == VLC_CODEC_RGB565BE
        || chroma == VLC_CODEC_BGR565BE
        || chroma == VLC_CODEC_YUYV
        || chroma == VLC_CODEC_YVYU
        || chroma == VLC_CODEC_UYVY
        || chroma == VLC_CODEC_VYUY
    {
        return Some(ChromaDesc { bpp: 16, planes: PLANE_1X1_B2 });
    }
    if chroma == VLC_CODEC_RGB555LE
        || chroma == VLC_CODEC_BGR555LE
        || chroma == VLC_CODEC_RGB555BE
    {
        return Some(ChromaDesc { bpp: 15, planes: PLANE_1X1_B2 });
    }
    if chroma == VLC_CODEC_RGB332 || chroma == VLC_CODEC_BGR233 {
        return Some(ChromaDesc { bpp: 8, planes: PLANE_1X1_B1 });
    }
    if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV21 {
        return Some(ChromaDesc { bpp: 12, planes: PLANES_SEMIPLANAR_420_B1 });
    }
    if chroma == VLC_CODEC_NV16 || chroma == VLC_CODEC_NV61 {
        return Some(ChromaDesc { bpp: 16, planes: PLANES_SEMIPLANAR_422_B1 });
    }
    if chroma == VLC_CODEC_NV24 || chroma == VLC_CODEC_NV42 {
        return Some(ChromaDesc { bpp: 24, planes: PLANES_SEMIPLANAR_444_B1 });
    }
    if chroma == VLC_CODEC_P010 || chroma == VLC_CODEC_P016 {
        return Some(ChromaDesc { bpp: 24, planes: PLANES_SEMIPLANAR_420_B2 });
    }
    if chroma == VLC_CODEC_I410 {
        return Some(ChromaDesc { bpp: 9, planes: PLANES_PLANAR_410 });
    }
    if chroma == VLC_CODEC_I411 {
        return Some(ChromaDesc { bpp: 12, planes: PLANES_PLANAR_411 });
    }
    if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        return Some(ChromaDesc { bpp: 12, planes: PLANES_PLANAR_420 });
    }
    if chroma == VLC_CODEC_I422 {
        return Some(ChromaDesc { bpp: 16, planes: PLANES_PLANAR_422 });
    }
    if chroma == VLC_CODEC_I444 {
        return Some(ChromaDesc { bpp: 24, planes: PLANES_PLANAR_444 });
    }
    None
}

/// Returns the average bits per pixel for a VLC chroma (`vlc_fourcc_GetChromaBPP`).
pub fn vlc_fourcc_get_chroma_bpp(chroma: VlcFourcc) -> u32 {
    lookup_chroma_desc(chroma).map_or(0, |d| d.bpp)
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    /// Creates a video format where visible dimensions match coded dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Plane layout metadata (`plane_t`) within a mapped DRM buffer.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    /// Byte offset from the start of the mapped dumb buffer.
    pub offset: usize,
    /// Total number of allocated scanlines.
    pub lines: usize,
    /// Byte stride between consecutive scanlines.
    pub pitch: usize,
    /// Bytes per pixel (or macro-pixel) in this plane.
    pub pixel_pitch: usize,
    /// Visible scanlines in this plane.
    pub visible_lines: usize,
    /// Visible bytes per scanline in this plane.
    pub visible_pitch: usize,
}

/// Computes template plane geometry for `fmt` (`picture_Setup`).
pub fn picture_setup(fmt: &VideoFormat) -> VlcResult<(VideoFormat, Vec<Plane>)> {
    if fmt.width == 0 || fmt.height == 0 {
        return Err(VlcError::InvalidArg(
            "video format width and height must be non-zero".to_owned(),
        ));
    }
    let desc = lookup_chroma_desc(fmt.chroma).ok_or_else(|| {
        VlcError::Unsupported(format!("unsupported VLC chroma {}", fmt.chroma))
    })?;
    if desc.planes.len() > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg("too many picture planes".to_owned()));
    }

    let mut planes = Vec::with_capacity(desc.planes.len());
    let mut offset = 0usize;
    for p in desc.planes {
        let lines_u32 = fmt
            .height
            .div_ceil(p.h_den)
            .checked_mul(p.h_num)
            .ok_or(VlcError::NoMem)?;
        let width_samples = fmt
            .width
            .div_ceil(p.w_den)
            .checked_mul(p.w_num)
            .ok_or(VlcError::NoMem)?;
        let pitch_u32 = width_samples
            .checked_mul(p.pixel_size)
            .ok_or(VlcError::NoMem)?;

        let vis_lines_u32 = fmt
            .visible_height
            .min(fmt.height)
            .div_ceil(p.h_den)
            .checked_mul(p.h_num)
            .ok_or(VlcError::NoMem)?;
        let vis_pitch_u32 = fmt
            .visible_width
            .min(fmt.width)
            .div_ceil(p.w_den)
            .checked_mul(p.w_num)
            .and_then(|v| v.checked_mul(p.pixel_size))
            .ok_or(VlcError::NoMem)?;

        let lines = lines_u32 as usize;
        let pitch = pitch_u32 as usize;
        let plane_bytes = lines.checked_mul(pitch).ok_or(VlcError::NoMem)?;

        planes.push(Plane {
            offset,
            lines,
            pitch,
            pixel_pitch: p.pixel_size as usize,
            visible_lines: vis_lines_u32 as usize,
            visible_pitch: vis_pitch_u32 as usize,
        });
        offset = offset.checked_add(plane_bytes).ok_or(VlcError::NoMem)?;
    }

    Ok((fmt.clone(), planes))
}

/// Common picture buffer properties (`struct picture_buffer_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct PictureBuffer {
    pub fd: i32,
    pub size: usize,
    pub offset: u64,
}

/// DRM buffer metadata (`struct vlc_drm_buf`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcDrmBuf {
    pub buf: PictureBuffer,
    pub handle: u32,
    pub fb_id: u32,
}

/// Request payload for `DRM_IOCTL_MODE_CREATE_DUMB` (`struct drm_mode_create_dumb`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DrmModeCreateDumb {
    pub height: u32,
    pub width: u32,
    pub bpp: u32,
    pub flags: u32,
    pub handle: u32,
    pub pitch: u32,
    pub size: u64,
}

/// Request payload for `DRM_IOCTL_MODE_MAP_DUMB` (`struct drm_mode_map_dumb`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DrmModeMapDumb {
    pub handle: u32,
    pub pad: u32,
    pub offset: u64,
}

/// Request payload for `DRM_IOCTL_MODE_DESTROY_DUMB` (`struct drm_mode_destroy_dumb`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DrmModeDestroyDumb {
    pub handle: u32,
}

/// Request payload for `DRM_IOCTL_MODE_ADDFB2` (`struct drm_mode_fb_cmd2`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DrmModeFbCmd2 {
    pub fb_id: u32,
    pub width: u32,
    pub height: u32,
    pub pixel_format: u32,
    pub flags: u32,
    pub handles: [u32; 4],
    pub pitches: [u32; 4],
    pub offsets: [u32; 4],
    pub modifier: [u64; 4],
}

/// Logging sink mirroring `struct vlc_logger`.
pub trait VlcLogger {
    fn error(&self, msg: &str);
}

impl VlcLogger for () {
    fn error(&self, _msg: &str) {}
}

/// Thread-safe in-memory logger useful for diagnostics and unit tests.
#[derive(Debug, Default)]
pub struct VecLogger {
    messages: Mutex<Vec<String>>,
}

impl VecLogger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn messages(&self) -> Vec<String> {
        self.messages
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

impl VlcLogger for VecLogger {
    fn error(&self, msg: &str) {
        if let Ok(mut guard) = self.messages.lock() {
            guard.push(msg.to_owned());
        }
    }
}

/// Safe abstraction over DRM mode-setting ioctls and dumb-buffer memory mapping.
pub trait DrmDevice {
    fn create_dumb(&self, fd: i32, req: &mut DrmModeCreateDumb) -> VlcResult<()>;
    fn map_dumb(&self, fd: i32, req: &mut DrmModeMapDumb) -> VlcResult<()>;
    fn destroy_dumb(&self, fd: i32, req: &DrmModeDestroyDumb) -> VlcResult<()>;
    fn add_fb2(&self, fd: i32, cmd: &mut DrmModeFbCmd2) -> VlcResult<()>;
    fn rm_fb(&self, fd: i32, fb_id: u32) -> VlcResult<()>;
    fn mmap_dumb(&self, fd: i32, offset: u64, size: usize) -> VlcResult<Vec<u8>>;
    fn munmap_dumb(&self, fd: i32, offset: u64, data: Vec<u8>) -> VlcResult<()>;
}

#[derive(Debug, Clone)]
struct SimDumbEntry {
    fd: i32,
    size: usize,
    offset: u64,
    data: Vec<u8>,
}

#[derive(Debug, Clone)]
struct SimFbEntry {
    fd: i32,
    cmd: DrmModeFbCmd2,
}

#[derive(Debug, Default)]
struct SimDrmState {
    next_handle: u32,
    next_fb_id: u32,
    next_offset: u64,
    dumb_buffers: HashMap<u32, SimDumbEntry>,
    framebuffers: HashMap<u32, SimFbEntry>,
}

/// Pure-Rust in-memory DRM device implementation for deterministic verification.
#[derive(Debug, Default)]
pub struct InMemoryDrmDevice {
    state: Mutex<SimDrmState>,
    pub fail_create_dumb: bool,
    pub fail_map_dumb: bool,
    pub fail_mmap: bool,
    pub fail_add_fb2: bool,
}

impl InMemoryDrmDevice {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_dumb_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.dumb_buffers.len())
            .unwrap_or(0)
    }

    pub fn active_fb_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.framebuffers.len())
            .unwrap_or(0)
    }

    pub fn framebuffer_cmd(&self, fb_id: u32) -> Option<DrmModeFbCmd2> {
        self.state
            .lock()
            .ok()
            .and_then(|s| s.framebuffers.get(&fb_id).map(|e| e.cmd))
    }
}

impl DrmDevice for InMemoryDrmDevice {
    fn create_dumb(&self, fd: i32, req: &mut DrmModeCreateDumb) -> VlcResult<()> {
        if self.fail_create_dumb {
            return Err(VlcError::Io("simulated DRM_IOCTL_MODE_CREATE_DUMB failure".to_owned()));
        }
        if fd < 0 {
            return Err(VlcError::InvalidArg("negative DRM file descriptor".to_owned()));
        }
        if req.width == 0 || req.height == 0 || req.bpp == 0 {
            return Err(VlcError::InvalidArg("invalid dumb buffer dimensions".to_owned()));
        }

        let bytes_per_pixel = (req.bpp as u64).div_ceil(8);
        let pitch = (req.width as u64)
            .checked_mul(bytes_per_pixel)
            .ok_or(VlcError::NoMem)?;
        let size = pitch
            .checked_mul(req.height as u64)
            .ok_or(VlcError::NoMem)?;
        let size_usize = usize::try_from(size).map_err(|_| VlcError::NoMem)?;

        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        guard.next_handle = guard.next_handle.wrapping_add(1).max(1);
        let handle = guard.next_handle;
        let offset = guard.next_offset;
        let page_aligned = (size.max(4096) + 4095) & !4095;
        guard.next_offset = guard.next_offset.saturating_add(page_aligned);

        guard.dumb_buffers.insert(
            handle,
            SimDumbEntry {
                fd,
                size: size_usize,
                offset,
                data: vec![0u8; size_usize],
            },
        );

        req.handle = handle;
        req.pitch = u32::try_from(pitch).map_err(|_| VlcError::NoMem)?;
        req.size = size;
        Ok(())
    }

    fn map_dumb(&self, fd: i32, req: &mut DrmModeMapDumb) -> VlcResult<()> {
        if self.fail_map_dumb {
            return Err(VlcError::Io("simulated DRM_IOCTL_MODE_MAP_DUMB failure".to_owned()));
        }
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        let entry = guard
            .dumb_buffers
            .get(&req.handle)
            .ok_or_else(|| VlcError::NotFound(format!("dumb handle {}", req.handle)))?;
        if entry.fd != fd {
            return Err(VlcError::InvalidArg("fd mismatch on map_dumb".to_owned()));
        }
        req.offset = entry.offset;
        Ok(())
    }

    fn destroy_dumb(&self, fd: i32, req: &DrmModeDestroyDumb) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        match guard.dumb_buffers.get(&req.handle) {
            Some(entry) if entry.fd == fd => {
                guard.dumb_buffers.remove(&req.handle);
                Ok(())
            }
            Some(_) => Err(VlcError::InvalidArg("fd mismatch on destroy_dumb".to_owned())),
            None => Err(VlcError::NotFound(format!("dumb handle {}", req.handle))),
        }
    }

    fn add_fb2(&self, fd: i32, cmd: &mut DrmModeFbCmd2) -> VlcResult<()> {
        if self.fail_add_fb2 {
            return Err(VlcError::Io("simulated DRM_IOCTL_MODE_ADDFB2 failure".to_owned()));
        }
        if cmd.pixel_format == DRM_FORMAT_INVALID {
            return Err(VlcError::InvalidArg("invalid DRM pixel format".to_owned()));
        }
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        if !guard.dumb_buffers.contains_key(&cmd.handles[0]) {
            return Err(VlcError::NotFound(format!("dumb handle {}", cmd.handles[0])));
        }
        guard.next_fb_id = guard.next_fb_id.wrapping_add(1).max(1);
        let fb_id = guard.next_fb_id;
        cmd.fb_id = fb_id;
        guard
            .framebuffers
            .insert(fb_id, SimFbEntry { fd, cmd: *cmd });
        Ok(())
    }

    fn rm_fb(&self, fd: i32, fb_id: u32) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        match guard.framebuffers.get(&fb_id) {
            Some(entry) if entry.fd == fd => {
                guard.framebuffers.remove(&fb_id);
                Ok(())
            }
            Some(_) => Err(VlcError::InvalidArg("fd mismatch on rm_fb".to_owned())),
            None => Err(VlcError::NotFound(format!("fb_id {}", fb_id))),
        }
    }

    fn mmap_dumb(&self, fd: i32, offset: u64, size: usize) -> VlcResult<Vec<u8>> {
        if self.fail_mmap {
            return Err(VlcError::Io("simulated mmap failure".to_owned()));
        }
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        let entry = guard
            .dumb_buffers
            .values()
            .find(|e| e.fd == fd && e.offset == offset)
            .ok_or_else(|| VlcError::NotFound(format!("mmap offset {offset}")))?;
        if size > entry.size {
            return Err(VlcError::InvalidArg("mmap size exceeds dumb buffer".to_owned()));
        }
        Ok(entry.data[..size].to_vec())
    }

    fn munmap_dumb(&self, fd: i32, offset: u64, data: Vec<u8>) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("DRM state lock poisoned".to_owned()))?;
        if let Some(entry) = guard
            .dumb_buffers
            .values_mut()
            .find(|e| e.fd == fd && e.offset == offset)
        {
            let copy_len = data.len().min(entry.data.len());
            entry.data[..copy_len].copy_from_slice(&data[..copy_len]);
        }
        Ok(())
    }
}

/// Destroys a DRM dumb buffer handle (`drmDestroyDumb`).
pub fn drm_destroy_dumb<D: DrmDevice>(device: &D, fd: i32, handle: u32) -> VlcResult<()> {
    let dreq = DrmModeDestroyDumb { handle };
    device.destroy_dumb(fd, &dreq)
}

/// Picture backed by a DRM dumb buffer (`picture_t` + `struct vlc_drm_buf`).
///
/// Automatically performs `vlc_drm_dumb_destroy` on drop (`DRM_IOCTL_MODE_RMFB`
/// if `fb_id != 0`, `munmap`, and `DRM_IOCTL_MODE_DESTROY_DUMB`).
#[derive(Debug)]
pub struct DrmDumbPicture<D: DrmDevice> {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub buf: VlcDrmBuf,
    data: Vec<u8>,
    device: Arc<D>,
    released: bool,
}

impl<D: DrmDevice> DrmDumbPicture<D> {
    /// Returns the DRM buffer handle.
    pub fn handle(&self) -> u32 {
        self.buf.handle
    }

    /// Returns the DRM framebuffer identifier (`0` if not registered with ADDFB2).
    pub fn fb_id(&self) -> u32 {
        self.buf.fb_id
    }

    /// Returns all plane descriptors.
    pub fn planes(&self) -> &[Plane] {
        &self.planes
    }

    /// Returns an immutable view over the mapped bytes of plane `index`.
    pub fn plane_slice(&self, index: usize) -> Option<&[u8]> {
        let p = self.planes.get(index)?;
        let len = p.lines.checked_mul(p.pitch)?;
        let end = p.offset.checked_add(len)?;
        self.data.get(p.offset..end)
    }

    /// Returns a mutable view over the mapped bytes of plane `index`.
    pub fn plane_slice_mut(&mut self, index: usize) -> Option<&mut [u8]> {
        let p = *self.planes.get(index)?;
        let len = p.lines.checked_mul(p.pitch)?;
        let end = p.offset.checked_add(len)?;
        self.data.get_mut(p.offset..end)
    }

    /// Returns the entire mapped dumb buffer byte slice.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns the entire mapped dumb buffer mutable byte slice.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    fn destroy_inner(&mut self) {
        if self.released {
            return;
        }
        self.released = true;

        if self.buf.fb_id != 0 {
            let _ = self.device.rm_fb(self.buf.buf.fd, self.buf.fb_id);
        }

        let mapped = std::mem::take(&mut self.data);
        let _ = self
            .device
            .munmap_dumb(self.buf.buf.fd, self.buf.buf.offset, mapped);
        let _ = drm_destroy_dumb(&*self.device, self.buf.buf.fd, self.buf.handle);
    }

    /// Releases the picture immediately (`picture_Release` / `vlc_drm_dumb_destroy`).
    pub fn release(mut self) {
        self.destroy_inner();
    }
}

impl<D: DrmDevice> Drop for DrmDumbPicture<D> {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Allocates a DRM dumb buffer (`vlc_drm_dumb_alloc`).
pub fn vlc_drm_dumb_alloc<D: DrmDevice>(
    device: Arc<D>,
    log: &dyn VlcLogger,
    fd: i32,
    fmt: &VideoFormat,
) -> VlcResult<DrmDumbPicture<D>> {
    let (template_fmt, template_planes) = picture_setup(fmt)?;

    // Create the buffer handle
    let bpp = (vlc_fourcc_get_chroma_bpp(template_fmt.chroma) + 7) & !7;
    let mut creq = DrmModeCreateDumb {
        height: template_fmt.height,
        width: template_fmt.width,
        bpp,
        flags: 0,
        ..Default::default()
    };

    if let Err(err) = device.create_dumb(fd, &mut creq) {
        log.error(&format!("DRM dumb buffer creation error: {err}"));
        return Err(err);
    }

    // Map (really allocate) the buffer on driver side
    let mut mreq = DrmModeMapDumb {
        handle: creq.handle,
        ..Default::default()
    };

    if let Err(err) = device.map_dumb(fd, &mut mreq) {
        log.error(&format!("DRM dumb buffer mapping setup error: {err}"));
        let _ = drm_destroy_dumb(&*device, fd, creq.handle);
        return Err(err);
    }

    // Map the buffer into the application process
    let creq_size = match usize::try_from(creq.size) {
        Ok(sz) => sz,
        Err(_) => {
            let _ = drm_destroy_dumb(&*device, fd, creq.handle);
            return Err(VlcError::NoMem);
        }
    };

    let base_buf = match device.mmap_dumb(fd, mreq.offset, creq_size) {
        Ok(buf) => buf,
        Err(err) => {
            log.error(&format!("DRM dumb buffer memory-mapping error: {err}"));
            let _ = drm_destroy_dumb(&*device, fd, creq.handle);
            return Err(err);
        }
    };

    let mut base_offset = 0usize;
    let mut planes = Vec::with_capacity(template_planes.len());
    for tp in &template_planes {
        let plane_bytes = match tp.lines.checked_mul(tp.pitch) {
            Some(b) => b,
            None => {
                let _ = device.munmap_dumb(fd, mreq.offset, base_buf);
                let _ = drm_destroy_dumb(&*device, fd, creq.handle);
                return Err(VlcError::NoMem);
            }
        };
        let end_offset = match base_offset.checked_add(plane_bytes) {
            Some(end) if end <= base_buf.len() => end,
            _ => {
                let _ = device.munmap_dumb(fd, mreq.offset, base_buf);
                let _ = drm_destroy_dumb(&*device, fd, creq.handle);
                return Err(VlcError::NoMem);
            }
        };

        let mut plane = *tp;
        plane.offset = base_offset;
        planes.push(plane);
        base_offset = end_offset;
    }

    let picbuf = VlcDrmBuf {
        buf: PictureBuffer {
            fd,
            size: creq_size,
            offset: mreq.offset,
        },
        handle: creq.handle,
        fb_id: 0,
    };

    Ok(DrmDumbPicture {
        format: template_fmt,
        planes,
        buf: picbuf,
        data: base_buf,
        device,
        released: false,
    })
}

/// Allocates a DRM dumb frame buffer and registers it with `ADDFB2`
/// (`vlc_drm_dumb_alloc_fb`).
pub fn vlc_drm_dumb_alloc_fb<D: DrmDevice>(
    device: Arc<D>,
    log: &dyn VlcLogger,
    fd: i32,
    fmt: &VideoFormat,
) -> VlcResult<DrmDumbPicture<D>> {
    let pixfmt = vlc_drm_fourcc(fmt.chroma);
    if pixfmt == DRM_FORMAT_INVALID {
        return Err(VlcError::Unsupported(format!(
            "no DRM FourCC mapping for VLC chroma {}",
            fmt.chroma
        )));
    }

    let mut pic = vlc_drm_dumb_alloc(Arc::clone(&device), log, fd, fmt)?;

    let mut cmd = DrmModeFbCmd2 {
        width: fmt.width,
        height: fmt.height,
        pixel_format: pixfmt,
        flags: 0,
        ..Default::default()
    };

    let plane_count = pic.planes.len().min(4);
    for i in 0..plane_count {
        cmd.handles[i] = pic.buf.handle;
    }
    for i in 0..plane_count {
        cmd.pitches[i] = u32::try_from(pic.planes[i].pitch).map_err(|_| VlcError::NoMem)?;
    }
    for i in 1..plane_count {
        let rel = pic.planes[i].offset.saturating_sub(pic.planes[0].offset);
        cmd.offsets[i] = u32::try_from(rel).map_err(|_| VlcError::NoMem)?;
    }

    if let Err(err) = device.add_fb2(fd, &mut cmd) {
        log.error(&format!("DRM framebuffer addition error: {err}"));
        pic.release();
        return Err(err);
    }

    pic.buf.fb_id = cmd.fb_id;
    Ok(pic)
}

/// Returns the DRM framebuffer ID of a picture allocated by [`vlc_drm_dumb_alloc_fb`]
/// (`vlc_drm_dumb_get_fb_id`).
pub fn vlc_drm_dumb_get_fb_id<D: DrmDevice>(pic: &DrmDumbPicture<D>) -> u32 {
    assert!(pic.buf.fb_id != 0, "picture has no DRM framebuffer ID");
    pic.buf.fb_id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dumb_alloc_and_drop_cleanup() {
        let dev = Arc::new(InMemoryDrmDevice::new());
        let log = VecLogger::new();
        let fmt = VideoFormat::new(VLC_CODEC_XRGB, 64, 32);

        {
            let mut pic = vlc_drm_dumb_alloc(Arc::clone(&dev), &log, 3, &fmt)
                .expect("dumb alloc should succeed");
            assert_eq!(pic.fb_id(), 0);
            assert_ne!(pic.handle(), 0);
            assert_eq!(pic.planes().len(), 1);
            assert_eq!(pic.planes()[0].pitch, 64 * 4);
            assert_eq!(pic.planes()[0].lines, 32);
            assert_eq!(dev.active_dumb_count(), 1);
            assert_eq!(dev.active_fb_count(), 0);

            let plane0 = pic.plane_slice_mut(0).expect("plane 0 must exist");
            plane0[0] = 0xAA;
            plane0[plane0.len() - 1] = 0x55;
            assert_eq!(pic.plane_slice(0).unwrap()[0], 0xAA);
        }

        assert_eq!(dev.active_dumb_count(), 0);
        assert_eq!(dev.active_fb_count(), 0);
        assert!(log.messages().is_empty());
    }

    #[test]
    fn test_dumb_alloc_fb_planar_yuv_offsets_and_cleanup() {
        let dev = Arc::new(InMemoryDrmDevice::new());
        let log = VecLogger::new();
        let fmt = VideoFormat::new(VLC_CODEC_I420, 16, 8);

        let fb_id = {
            let pic = vlc_drm_dumb_alloc_fb(Arc::clone(&dev), &log, 4, &fmt)
                .expect("dumb fb alloc should succeed");
            let id = vlc_drm_dumb_get_fb_id(&pic);
            assert_ne!(id, 0);
            assert_eq!(dev.active_dumb_count(), 1);
            assert_eq!(dev.active_fb_count(), 1);
            assert_eq!(pic.planes().len(), 3);

            let cmd = dev.framebuffer_cmd(id).expect("fb cmd recorded");
            assert_eq!(cmd.pixel_format, DRM_FORMAT_YUV420);
            assert_eq!(cmd.width, 16);
            assert_eq!(cmd.height, 8);
            assert_eq!(cmd.handles, [pic.handle(), pic.handle(), pic.handle(), 0]);
            assert_eq!(cmd.pitches, [16, 8, 8, 0]);
            assert_eq!(cmd.offsets, [0, 128, 160, 0]);
            id
        };

        assert!(dev.framebuffer_cmd(fb_id).is_none());
        assert_eq!(dev.active_dumb_count(), 0);
        assert_eq!(dev.active_fb_count(), 0);
    }

    #[test]
    fn test_alloc_fb_error_paths_roll_back_cleanly() {
        let log = VecLogger::new();

        // Unsupported FourCC
        let dev = Arc::new(InMemoryDrmDevice::new());
        let bad_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"XXXX"), 16, 16);
        assert!(vlc_drm_dumb_alloc_fb(Arc::clone(&dev), &log, 5, &bad_fmt).is_err());
        assert_eq!(dev.active_dumb_count(), 0);

        // Failure in map_dumb cleans up created dumb handle
        let mut dev_map_fail = InMemoryDrmDevice::new();
        dev_map_fail.fail_map_dumb = true;
        let dev_map_fail = Arc::new(dev_map_fail);
        let fmt = VideoFormat::new(VLC_CODEC_BGRA, 16, 16);
        assert!(vlc_drm_dumb_alloc(Arc::clone(&dev_map_fail), &log, 5, &fmt).is_err());
        assert_eq!(dev_map_fail.active_dumb_count(), 0);

        // Failure in mmap cleans up created dumb handle
        let mut dev_mmap_fail = InMemoryDrmDevice::new();
        dev_mmap_fail.fail_mmap = true;
        let dev_mmap_fail = Arc::new(dev_mmap_fail);
        assert!(vlc_drm_dumb_alloc(Arc::clone(&dev_mmap_fail), &log, 5, &fmt).is_err());
        assert_eq!(dev_mmap_fail.active_dumb_count(), 0);

        // Failure in add_fb2 releases picture and destroys dumb handle
        let mut dev_fb_fail = InMemoryDrmDevice::new();
        dev_fb_fail.fail_add_fb2 = true;
        let dev_fb_fail = Arc::new(dev_fb_fail);
        assert!(vlc_drm_dumb_alloc_fb(Arc::clone(&dev_fb_fail), &log, 5, &fmt).is_err());
        assert_eq!(dev_fb_fail.active_dumb_count(), 0);
        assert_eq!(dev_fb_fail.active_fb_count(), 0);
        assert_eq!(log.messages().len(), 3);
    }

    #[test]
    fn test_fourcc_and_bpp_rounding() {
        assert_eq!(vlc_drm_fourcc(VLC_CODEC_I420), DRM_FORMAT_YUV420);
        assert_eq!(vlc_fourcc_drm(DRM_FORMAT_YUV420), VLC_CODEC_I420);
        assert_eq!(vlc_drm_fourcc(VlcFourcc(0)), DRM_FORMAT_INVALID);
        assert_eq!(vlc_fourcc_drm(DRM_FORMAT_INVALID), VlcFourcc(0));

        // 15 bpp RGB555 rounds up to 16 bpp via (bpp + 7) & !7
        let bpp_555 = vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGB555LE);
        assert_eq!(bpp_555, 15);
        assert_eq!((bpp_555 + 7) & !7, 16);

        let zero_fmt = VideoFormat::new(VLC_CODEC_XRGB, 0, 16);
        assert!(picture_setup(&zero_fmt).is_err());
    }
}
