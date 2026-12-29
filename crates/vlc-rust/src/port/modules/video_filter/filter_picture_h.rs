//! Pure-Rust port of `videolan/vlc` `modules/video_filter/filter_picture.h`.
//!
//! Common picture helper predicates, packed YUV/RGB offset lookups, YUV<->RGB
//! fixed-point pixel conversions, and picture property transfer helpers for
//! VLC video filters.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/filter_picture.h` (videolan/vlc)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Antoine Cellerier <dionoea at videolan dot org>
//! - License: LGPL-2.1-or-later

use crate::prelude::{VLC_TICK_INVALID, VlcError, VlcFourcc, VlcResult, VlcTick};

// ---------------------------------------------------------------------------
// Upstream VLC chroma FourCC constants referenced by `filter_picture.h`
// (values verified against `include/vlc_fourcc.h`).
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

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

pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

// ---------------------------------------------------------------------------
// Chroma case-group tables & predicates (port of `CASE_*` macros)
// ---------------------------------------------------------------------------

/// `CASE_PLANAR_YUV_SQUARE`
pub const PLANAR_YUV_SQUARE_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_I420,
    VLC_CODEC_YV12,
    VLC_CODEC_I411,
    VLC_CODEC_I410,
    VLC_CODEC_I444,
    VLC_CODEC_YUVA,
];

/// `CASE_PLANAR_YUV_NONSQUARE`
pub const PLANAR_YUV_NONSQUARE_CHROMAS: &[VlcFourcc] = &[VLC_CODEC_I422];

/// `CASE_PLANAR_YUV10`
pub const PLANAR_YUV10_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_I420_10L,
    VLC_CODEC_I420_10B,
    VLC_CODEC_I444_10L,
    VLC_CODEC_I444_10B,
];

/// `CASE_PLANAR_YUV9`
pub const PLANAR_YUV9_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_I420_9L,
    VLC_CODEC_I420_9B,
    VLC_CODEC_I444_9L,
    VLC_CODEC_I444_9B,
];

/// `CASE_PLANAR_YUV`
pub const PLANAR_YUV_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_I420,
    VLC_CODEC_YV12,
    VLC_CODEC_I411,
    VLC_CODEC_I410,
    VLC_CODEC_I444,
    VLC_CODEC_YUVA,
    VLC_CODEC_I422,
];

/// `CASE_PACKED_YUV_422`
pub const PACKED_YUV_422_CHROMAS: &[VlcFourcc] =
    &[VLC_CODEC_UYVY, VLC_CODEC_YUYV, VLC_CODEC_YVYU];

/// `CASE_PACKED_RGBX`
pub const PACKED_RGBX_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGBX,
    VLC_CODEC_XRGB,
    VLC_CODEC_BGRX,
    VLC_CODEC_XBGR,
];

/// `CASE_PACKED_RGBA`
pub const PACKED_RGBA_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGBA,
    VLC_CODEC_ARGB,
    VLC_CODEC_BGRA,
    VLC_CODEC_ABGR,
];

/// `CASE_PACKED_RGB32`
pub const PACKED_RGB32_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGBX,
    VLC_CODEC_XRGB,
    VLC_CODEC_BGRX,
    VLC_CODEC_XBGR,
    VLC_CODEC_RGBA,
    VLC_CODEC_ARGB,
    VLC_CODEC_BGRA,
    VLC_CODEC_ABGR,
];

/// `CASE_PACKED_RGB16`
pub const PACKED_RGB16_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGB565BE,
    VLC_CODEC_RGB565LE,
    VLC_CODEC_BGR565BE,
    VLC_CODEC_BGR565LE,
];

/// `CASE_PACKED_RGB15`
pub const PACKED_RGB15_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGB555BE,
    VLC_CODEC_RGB555LE,
    VLC_CODEC_BGR555BE,
    VLC_CODEC_BGR555LE,
];

/// `CASE_PACKED_RGB1615`
pub const PACKED_RGB1615_CHROMAS: &[VlcFourcc] = &[
    VLC_CODEC_RGB565BE,
    VLC_CODEC_RGB565LE,
    VLC_CODEC_BGR565BE,
    VLC_CODEC_BGR565LE,
    VLC_CODEC_RGB555BE,
    VLC_CODEC_RGB555LE,
    VLC_CODEC_BGR555BE,
    VLC_CODEC_BGR555LE,
];

const fn contains_fourcc(list: &[VlcFourcc], chroma: VlcFourcc) -> bool {
    let mut i = 0;
    while i < list.len() {
        if list[i].0 == chroma.0 {
            return true;
        }
        i += 1;
    }
    false
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV_SQUARE`.
pub const fn is_planar_yuv_square(chroma: VlcFourcc) -> bool {
    contains_fourcc(PLANAR_YUV_SQUARE_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV_NONSQUARE`.
pub const fn is_planar_yuv_nonsquare(chroma: VlcFourcc) -> bool {
    contains_fourcc(PLANAR_YUV_NONSQUARE_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV10`.
pub const fn is_planar_yuv10(chroma: VlcFourcc) -> bool {
    contains_fourcc(PLANAR_YUV10_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV9`.
pub const fn is_planar_yuv9(chroma: VlcFourcc) -> bool {
    contains_fourcc(PLANAR_YUV9_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV`.
pub const fn is_planar_yuv(chroma: VlcFourcc) -> bool {
    is_planar_yuv_square(chroma) || is_planar_yuv_nonsquare(chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_YUV_422`.
pub const fn is_packed_yuv_422(chroma: VlcFourcc) -> bool {
    contains_fourcc(PACKED_YUV_422_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGBX`.
pub const fn is_packed_rgbx(chroma: VlcFourcc) -> bool {
    contains_fourcc(PACKED_RGBX_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGBA`.
pub const fn is_packed_rgba(chroma: VlcFourcc) -> bool {
    contains_fourcc(PACKED_RGBA_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGB32`.
pub const fn is_packed_rgb32(chroma: VlcFourcc) -> bool {
    is_packed_rgbx(chroma) || is_packed_rgba(chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGB16`.
pub const fn is_packed_rgb16(chroma: VlcFourcc) -> bool {
    contains_fourcc(PACKED_RGB16_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGB15`.
pub const fn is_packed_rgb15(chroma: VlcFourcc) -> bool {
    contains_fourcc(PACKED_RGB15_CHROMAS, chroma)
}

/// Returns `true` if `chroma` matches `CASE_PACKED_RGB1615`.
pub const fn is_packed_rgb1615(chroma: VlcFourcc) -> bool {
    is_packed_rgb16(chroma) || is_packed_rgb15(chroma)
}

// ---------------------------------------------------------------------------
// Packed YUV / RGB offset lookups
// ---------------------------------------------------------------------------

/// Byte offsets of Y, U, and V components within a packed 4:2:2 macropixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PackedYuvOffsets {
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,
}

/// Const lookup for packed YUV 4:2:2 component offsets (`GetPackedYuvOffsets`).
pub const fn packed_yuv_offsets(chroma: VlcFourcc) -> Option<PackedYuvOffsets> {
    match chroma {
        VLC_CODEC_UYVY => Some(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 0,
            v_offset: 2,
        }),
        VLC_CODEC_VYUY => Some(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 2,
            v_offset: 0,
        }),
        VLC_CODEC_YUYV => Some(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 1,
            v_offset: 3,
        }),
        VLC_CODEC_YVYU => Some(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 3,
            v_offset: 1,
        }),
        _ => None,
    }
}

/// Port of `GetPackedYuvOffsets(vlc_fourcc_t, int*, int*, int*)`.
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    packed_yuv_offsets(chroma)
        .ok_or_else(|| VlcError::Unsupported(format!("unsupported packed YUV chroma: {chroma}")))
}

/// Byte indexes of R, G, B, and optional A channels in packed 24/32-bit RGB.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PackedRgbIndexes {
    pub r_index: usize,
    pub g_index: usize,
    pub b_index: usize,
    pub a_index: Option<usize>,
}

impl PackedRgbIndexes {
    /// Returns the alpha byte index, or `-1` when no alpha channel exists
    /// (matching the upstream C `i_a_index` convention).
    pub const fn a_index_or_neg1(self) -> i32 {
        match self.a_index {
            Some(idx) => idx as i32,
            None => -1,
        }
    }
}

/// Const lookup for packed RGB channel byte indexes (`GetPackedRgbIndexes`).
pub const fn packed_rgb_indexes(fcc: VlcFourcc) -> Option<PackedRgbIndexes> {
    match fcc {
        VLC_CODEC_RGBA => Some(PackedRgbIndexes {
            r_index: 0,
            g_index: 1,
            b_index: 2,
            a_index: Some(3),
        }),
        VLC_CODEC_ARGB => Some(PackedRgbIndexes {
            r_index: 1,
            g_index: 2,
            b_index: 3,
            a_index: Some(0),
        }),
        VLC_CODEC_BGRA => Some(PackedRgbIndexes {
            r_index: 2,
            g_index: 1,
            b_index: 0,
            a_index: Some(3),
        }),
        VLC_CODEC_ABGR => Some(PackedRgbIndexes {
            r_index: 3,
            g_index: 2,
            b_index: 1,
            a_index: Some(0),
        }),
        VLC_CODEC_RGBX => Some(PackedRgbIndexes {
            r_index: 0,
            g_index: 1,
            b_index: 2,
            a_index: None,
        }),
        VLC_CODEC_XRGB => Some(PackedRgbIndexes {
            r_index: 1,
            g_index: 2,
            b_index: 3,
            a_index: None,
        }),
        VLC_CODEC_BGRX => Some(PackedRgbIndexes {
            r_index: 2,
            g_index: 1,
            b_index: 0,
            a_index: None,
        }),
        VLC_CODEC_XBGR => Some(PackedRgbIndexes {
            r_index: 3,
            g_index: 2,
            b_index: 1,
            a_index: None,
        }),
        VLC_CODEC_RGB24 => Some(PackedRgbIndexes {
            r_index: 0,
            g_index: 1,
            b_index: 2,
            a_index: None,
        }),
        VLC_CODEC_BGR24 => Some(PackedRgbIndexes {
            r_index: 2,
            g_index: 1,
            b_index: 0,
            a_index: None,
        }),
        _ => None,
    }
}

/// Port of `GetPackedRgbIndexes(vlc_fourcc_t, int*, int*, int*, int*)`.
pub fn get_packed_rgb_indexes(fcc: VlcFourcc) -> VlcResult<PackedRgbIndexes> {
    packed_rgb_indexes(fcc)
        .ok_or_else(|| VlcError::Unsupported(format!("unsupported packed RGB chroma: {fcc}")))
}

// ---------------------------------------------------------------------------
// Pixel clamping & YUV <-> RGB fixed-point conversions
// ---------------------------------------------------------------------------

/// Clamps an `i32` sample to `[0, 255]` (`vlc_uint8`).
pub const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Converts studio-range BT.601 YUV (`y1`, `u1`, `v1`) to full-range RGB `(r, g, b)`
/// using the exact 10-bit fixed-point arithmetic from `yuv_to_rgb`.
pub const fn yuv_to_rgb(y1: u8, u1: u8, v1: u8) -> (u8, u8, u8) {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);

    // Exact truncations of `(int)((x) * (1 << 10) + 0.5)`:
    // FIX(1.40200 * 255.0 / 224.0) == 1634
    // FIX(0.34414 * 255.0 / 224.0) == 401
    // FIX(0.71414 * 255.0 / 224.0) == 832
    // FIX(1.77200 * 255.0 / 224.0) == 2066
    // FIX(255.0 / 219.0)           == 1192
    const FIX_CR_R: i32 = 1634;
    const FIX_CB_G: i32 = 401;
    const FIX_CR_G: i32 = 832;
    const FIX_CB_B: i32 = 2066;
    const FIX_Y: i32 = 1192;

    let cb = (u1 as i32) - 128;
    let cr = (v1 as i32) - 128;
    let r_add = FIX_CR_R * cr + ONE_HALF;
    let g_add = -FIX_CB_G * cb - FIX_CR_G * cr + ONE_HALF;
    let b_add = FIX_CB_B * cb + ONE_HALF;
    let y = ((y1 as i32) - 16) * FIX_Y;

    let r = vlc_uint8((y + r_add) >> SCALEBITS);
    let g = vlc_uint8((y + g_add) >> SCALEBITS);
    let b = vlc_uint8((y + b_add) >> SCALEBITS);
    (r, g, b)
}

/// Converts full-range RGB `(r, g, b)` to studio-range BT.601 YUV `(y, u, v)`
/// matching `rgb_to_yuv`.
pub const fn rgb_to_yuv(r: i32, g: i32, b: i32) -> (u8, u8, u8) {
    let y = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
    let u = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
    let v = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
    (y, u, v)
}

// ---------------------------------------------------------------------------
// Picture property copy & release helper (`CopyInfoAndRelease`)
// ---------------------------------------------------------------------------

/// Dynamic and management properties carried on a VLC `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureProperties {
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub multiview_left_eye: bool,
    pub nb_fields: u32,
}

impl Default for PictureProperties {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            progressive: false,
            top_field_first: false,
            multiview_left_eye: false,
            nb_fields: 0,
        }
    }
}

/// Minimal self-contained representation of a VLC video filter `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Vec<u8>>,
    pub properties: PictureProperties,
}

impl FilterPicture {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32, planes: Vec<Vec<u8>>) -> Self {
        Self {
            chroma,
            width,
            height,
            planes,
            properties: PictureProperties::default(),
        }
    }

    /// Copies dynamic/management properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.properties = src.properties.clone();
    }
}

/// Copies properties from `inpic` into `outpic`, consumes/releases `inpic`
/// (`picture_Release`), and returns `outpic` (`CopyInfoAndRelease`).
pub fn copy_info_and_release(mut outpic: FilterPicture, inpic: FilterPicture) -> FilterPicture {
    outpic.copy_properties_from(&inpic);
    drop(inpic);
    outpic
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::vlc_tick_from_ms;

    #[test]
    fn test_chroma_group_predicates() {
        assert!(is_planar_yuv_square(VLC_CODEC_I420));
        assert!(is_planar_yuv_square(VLC_CODEC_YUVA));
        assert!(!is_planar_yuv_square(VLC_CODEC_I422));

        assert!(is_planar_yuv_nonsquare(VLC_CODEC_I422));
        assert!(is_planar_yuv(VLC_CODEC_I420));
        assert!(is_planar_yuv(VLC_CODEC_I422));
        assert!(!is_planar_yuv(VLC_CODEC_UYVY));

        assert!(is_planar_yuv10(VLC_CODEC_I420_10L));
        assert!(is_planar_yuv10(VLC_CODEC_I444_10B));
        assert!(is_planar_yuv9(VLC_CODEC_I420_9L));
        assert!(is_planar_yuv9(VLC_CODEC_I444_9B));

        assert!(is_packed_yuv_422(VLC_CODEC_UYVY));
        assert!(is_packed_yuv_422(VLC_CODEC_YUYV));
        assert!(is_packed_yuv_422(VLC_CODEC_YVYU));
        assert!(!is_packed_yuv_422(VLC_CODEC_VYUY));

        assert!(is_packed_rgbx(VLC_CODEC_XRGB));
        assert!(is_packed_rgba(VLC_CODEC_BGRA));
        assert!(is_packed_rgb32(VLC_CODEC_XRGB));
        assert!(is_packed_rgb32(VLC_CODEC_ABGR));
        assert!(!is_packed_rgb32(VLC_CODEC_RGB24));

        assert!(is_packed_rgb16(VLC_CODEC_RGB565LE));
        assert!(is_packed_rgb15(VLC_CODEC_BGR555BE));
        assert!(is_packed_rgb1615(VLC_CODEC_RGB565BE));
        assert!(is_packed_rgb1615(VLC_CODEC_RGB555LE));
    }

    #[test]
    fn test_packed_yuv_offsets() {
        assert_eq!(
            get_packed_yuv_offsets(VLC_CODEC_UYVY),
            Ok(PackedYuvOffsets {
                y_offset: 1,
                u_offset: 0,
                v_offset: 2
            })
        );
        assert_eq!(
            get_packed_yuv_offsets(VLC_CODEC_VYUY),
            Ok(PackedYuvOffsets {
                y_offset: 1,
                u_offset: 2,
                v_offset: 0
            })
        );
        assert_eq!(
            get_packed_yuv_offsets(VLC_CODEC_YUYV),
            Ok(PackedYuvOffsets {
                y_offset: 0,
                u_offset: 1,
                v_offset: 3
            })
        );
        assert_eq!(
            get_packed_yuv_offsets(VLC_CODEC_YVYU),
            Ok(PackedYuvOffsets {
                y_offset: 0,
                u_offset: 3,
                v_offset: 1
            })
        );
        assert!(matches!(
            get_packed_yuv_offsets(VLC_CODEC_I420),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_packed_rgb_indexes() {
        let rgba = get_packed_rgb_indexes(VLC_CODEC_RGBA).unwrap();
        assert_eq!(
            rgba,
            PackedRgbIndexes {
                r_index: 0,
                g_index: 1,
                b_index: 2,
                a_index: Some(3),
            }
        );
        assert_eq!(rgba.a_index_or_neg1(), 3);

        let argb = get_packed_rgb_indexes(VLC_CODEC_ARGB).unwrap();
        assert_eq!((argb.r_index, argb.g_index, argb.b_index, argb.a_index), (1, 2, 3, Some(0)));

        let bgra = get_packed_rgb_indexes(VLC_CODEC_BGRA).unwrap();
        assert_eq!((bgra.r_index, bgra.g_index, bgra.b_index, bgra.a_index), (2, 1, 0, Some(3)));

        let abgr = get_packed_rgb_indexes(VLC_CODEC_ABGR).unwrap();
        assert_eq!((abgr.r_index, abgr.g_index, abgr.b_index, abgr.a_index), (3, 2, 1, Some(0)));

        let xrgb = get_packed_rgb_indexes(VLC_CODEC_XRGB).unwrap();
        assert_eq!((xrgb.r_index, xrgb.g_index, xrgb.b_index, xrgb.a_index), (1, 2, 3, None));
        assert_eq!(xrgb.a_index_or_neg1(), -1);

        let bgr24 = get_packed_rgb_indexes(VLC_CODEC_BGR24).unwrap();
        assert_eq!((bgr24.r_index, bgr24.g_index, bgr24.b_index, bgr24.a_index), (2, 1, 0, None));

        assert!(matches!(
            get_packed_rgb_indexes(VLC_CODEC_I420),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn test_yuv_rgb_conversions_and_clamping() {
        assert_eq!(vlc_uint8(-100), 0);
        assert_eq!(vlc_uint8(0), 0);
        assert_eq!(vlc_uint8(127), 127);
        assert_eq!(vlc_uint8(255), 255);
        assert_eq!(vlc_uint8(500), 255);

        // Studio black and white exact round-trips.
        assert_eq!(rgb_to_yuv(0, 0, 0), (16, 128, 128));
        assert_eq!(yuv_to_rgb(16, 128, 128), (0, 0, 0));

        assert_eq!(rgb_to_yuv(255, 255, 255), (235, 128, 128));
        assert_eq!(yuv_to_rgb(235, 128, 128), (255, 255, 255));

        // Pure primary color round-trip within fixed-point rounding tolerance.
        for (r, g, b) in [(255, 0, 0), (0, 255, 0), (0, 0, 255), (64, 160, 210)] {
            let (y, u, v) = rgb_to_yuv(r, g, b);
            let (r2, g2, b2) = yuv_to_rgb(y, u, v);
            assert!((r - r2 as i32).abs() <= 2);
            assert!((g - g2 as i32).abs() <= 2);
            assert!((b - b2 as i32).abs() <= 2);
        }
    }

    #[test]
    fn test_copy_info_and_release() {
        let mut inpic = FilterPicture::new(VLC_CODEC_I420, 16, 16, vec![vec![1; 256]]);
        inpic.properties = PictureProperties {
            date: vlc_tick_from_ms(42),
            force: true,
            still: false,
            progressive: true,
            top_field_first: true,
            multiview_left_eye: true,
            nb_fields: 2,
        };

        let outpic = FilterPicture::new(VLC_CODEC_RGBA, 16, 16, vec![vec![9; 1024]]);
        let result = copy_info_and_release(outpic, inpic);

        assert_eq!(result.chroma, VLC_CODEC_RGBA);
        assert_eq!(result.planes[0].len(), 1024);
        assert_eq!(result.properties.date, vlc_tick_from_ms(42));
        assert!(result.properties.force);
        assert!(!result.properties.still);
        assert!(result.properties.progressive);
        assert!(result.properties.top_field_first);
        assert!(result.properties.multiview_left_eye);
        assert_eq!(result.properties.nb_fields, 2);
    }
}
