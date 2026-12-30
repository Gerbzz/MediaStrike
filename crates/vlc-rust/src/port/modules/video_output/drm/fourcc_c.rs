//! DRM FourCC conversion tables and lookup helpers.
//!
//! Pure-Rust port of `videolan/vlc` `modules/video_output/drm/fourcc.c`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/drm/fourcc.c` (Copyright © 2022 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Invalid DRM pixel format sentinel (`DRM_FORMAT_INVALID`).
pub const DRM_FORMAT_INVALID: u32 = 0;

/// Big-endian modifier bit for DRM FourCC values (`DRM_FORMAT_BIG_ENDIAN`).
pub const DRM_FORMAT_BIG_ENDIAN: u32 = 1 << 31;

/// Constructs a 32-bit little-endian DRM FourCC code (`fourcc_code(a, b, c, d)`).
pub const fn drm_fourcc_code(a: u8, b: u8, c: u8, d: u8) -> u32 {
    u32::from_le_bytes([a, b, c, d])
}

// DRM pixel format constants from `<drm/drm_fourcc.h>`.
pub const DRM_FORMAT_ARGB8888: u32 = drm_fourcc_code(b'A', b'R', b'2', b'4');
pub const DRM_FORMAT_ABGR8888: u32 = drm_fourcc_code(b'A', b'B', b'2', b'4');
pub const DRM_FORMAT_BGRA8888: u32 = drm_fourcc_code(b'B', b'A', b'2', b'4');
pub const DRM_FORMAT_RGBA8888: u32 = drm_fourcc_code(b'R', b'A', b'2', b'4');
pub const DRM_FORMAT_ABGR2101010: u32 = drm_fourcc_code(b'A', b'B', b'3', b'0');

pub const DRM_FORMAT_XRGB8888: u32 = drm_fourcc_code(b'X', b'R', b'2', b'4');
pub const DRM_FORMAT_XBGR8888: u32 = drm_fourcc_code(b'X', b'B', b'2', b'4');
pub const DRM_FORMAT_RGBX8888: u32 = drm_fourcc_code(b'R', b'X', b'2', b'4');
pub const DRM_FORMAT_BGRX8888: u32 = drm_fourcc_code(b'B', b'X', b'2', b'4');

pub const DRM_FORMAT_RGB888: u32 = drm_fourcc_code(b'R', b'G', b'2', b'4');
pub const DRM_FORMAT_BGR888: u32 = drm_fourcc_code(b'B', b'G', b'2', b'4');

pub const DRM_FORMAT_RGB565: u32 = drm_fourcc_code(b'R', b'G', b'1', b'6');
pub const DRM_FORMAT_BGR565: u32 = drm_fourcc_code(b'B', b'G', b'1', b'6');

pub const DRM_FORMAT_XRGB1555: u32 = drm_fourcc_code(b'X', b'R', b'1', b'5');
pub const DRM_FORMAT_XBGR1555: u32 = drm_fourcc_code(b'X', b'B', b'1', b'5');

pub const DRM_FORMAT_RGB332: u32 = drm_fourcc_code(b'R', b'G', b'B', b'8');
pub const DRM_FORMAT_BGR233: u32 = drm_fourcc_code(b'B', b'G', b'R', b'8');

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

// VLC chroma FourCC constants from `<vlc_fourcc.h>`.
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");

pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");

pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");

pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");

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

/// Mapping entry between a DRM pixel format FourCC and a VLC chroma FourCC.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DrmFourccEntry {
    pub drm_fourcc: u32,
    pub vlc_fourcc: VlcFourcc,
}

impl DrmFourccEntry {
    const fn new(drm_fourcc: u32, vlc_fourcc: VlcFourcc) -> Self {
        Self { drm_fourcc, vlc_fourcc }
    }
}

/// Bidirectional lookup table of DRM pixel formats and their equivalent VLC chromas.
///
/// Note from upstream:
/// - DRM uses little endian while VLC uses big endian for packed byte-ordered formats.
/// - DRM uses big-endian for YUY2, otherwise little endian.
pub const FOURCC_LIST: &[DrmFourccEntry] = &[
    // RGBA formats
    DrmFourccEntry::new(DRM_FORMAT_ARGB8888, VLC_CODEC_BGRA),
    DrmFourccEntry::new(DRM_FORMAT_ABGR8888, VLC_CODEC_RGBA),
    DrmFourccEntry::new(DRM_FORMAT_BGRA8888, VLC_CODEC_ARGB),
    DrmFourccEntry::new(DRM_FORMAT_RGBA8888, VLC_CODEC_ABGR),
    #[cfg(target_endian = "little")]
    DrmFourccEntry::new(DRM_FORMAT_ABGR2101010, VLC_CODEC_RGBA10LE),
    // Packed RGB+x formats
    DrmFourccEntry::new(DRM_FORMAT_XRGB8888, VLC_CODEC_BGRX),
    DrmFourccEntry::new(DRM_FORMAT_XBGR8888, VLC_CODEC_RGBX),
    DrmFourccEntry::new(DRM_FORMAT_RGBX8888, VLC_CODEC_XBGR),
    DrmFourccEntry::new(DRM_FORMAT_BGRX8888, VLC_CODEC_XRGB),
    // Packed RGB24 formats
    DrmFourccEntry::new(DRM_FORMAT_RGB888, VLC_CODEC_BGR24),
    DrmFourccEntry::new(DRM_FORMAT_BGR888, VLC_CODEC_RGB24),
    // Packed RGB16 formats
    DrmFourccEntry::new(DRM_FORMAT_RGB565, VLC_CODEC_RGB565LE),
    DrmFourccEntry::new(DRM_FORMAT_BGR565, VLC_CODEC_BGR565LE),
    DrmFourccEntry::new(DRM_FORMAT_RGB565 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_RGB565BE),
    DrmFourccEntry::new(DRM_FORMAT_BGR565 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_BGR565BE),
    // 16-bit-padded 15-bit RGB
    DrmFourccEntry::new(DRM_FORMAT_XRGB1555, VLC_CODEC_RGB555LE),
    DrmFourccEntry::new(DRM_FORMAT_XBGR1555, VLC_CODEC_BGR555LE),
    DrmFourccEntry::new(DRM_FORMAT_XRGB1555 | DRM_FORMAT_BIG_ENDIAN, VLC_CODEC_RGB555BE),
    // 8-bit RGB
    DrmFourccEntry::new(DRM_FORMAT_RGB332, VLC_CODEC_RGB332),
    DrmFourccEntry::new(DRM_FORMAT_BGR233, VLC_CODEC_BGR233),
    // Packed YUV formats
    DrmFourccEntry::new(DRM_FORMAT_YUYV, VLC_CODEC_YUYV),
    DrmFourccEntry::new(DRM_FORMAT_YVYU, VLC_CODEC_YVYU),
    DrmFourccEntry::new(DRM_FORMAT_UYVY, VLC_CODEC_UYVY),
    DrmFourccEntry::new(DRM_FORMAT_VYUY, VLC_CODEC_VYUY),
    // Packed YUVA
    DrmFourccEntry::new(DRM_FORMAT_AYUV, VLC_CODEC_VUYA),
    // Semiplanar YUV
    DrmFourccEntry::new(DRM_FORMAT_NV12, VLC_CODEC_NV12),
    DrmFourccEntry::new(DRM_FORMAT_NV21, VLC_CODEC_NV21),
    DrmFourccEntry::new(DRM_FORMAT_NV16, VLC_CODEC_NV16),
    DrmFourccEntry::new(DRM_FORMAT_NV61, VLC_CODEC_NV61),
    DrmFourccEntry::new(DRM_FORMAT_NV24, VLC_CODEC_NV24),
    DrmFourccEntry::new(DRM_FORMAT_NV42, VLC_CODEC_NV42),
    DrmFourccEntry::new(DRM_FORMAT_P010, VLC_CODEC_P010),
    DrmFourccEntry::new(DRM_FORMAT_P016, VLC_CODEC_P016),
    // Planar YUV
    DrmFourccEntry::new(DRM_FORMAT_YUV410, VLC_CODEC_I410),
    DrmFourccEntry::new(DRM_FORMAT_YUV411, VLC_CODEC_I411),
    DrmFourccEntry::new(DRM_FORMAT_YUV420, VLC_CODEC_I420),
    DrmFourccEntry::new(DRM_FORMAT_YVU420, VLC_CODEC_YV12),
    DrmFourccEntry::new(DRM_FORMAT_YUV422, VLC_CODEC_I422),
    DrmFourccEntry::new(DRM_FORMAT_YUV444, VLC_CODEC_I444),
];

/// Converts a VLC pixel format FourCC to a DRM pixel format FourCC.
///
/// Returns [`DRM_FORMAT_INVALID`] (`0`) if no mapping exists.
pub const fn vlc_drm_fourcc(vlc_fourcc: VlcFourcc) -> u32 {
    let mut i = 0;
    while i < FOURCC_LIST.len() {
        if FOURCC_LIST[i].vlc_fourcc.0 == vlc_fourcc.0 {
            return FOURCC_LIST[i].drm_fourcc;
        }
        i += 1;
    }
    DRM_FORMAT_INVALID
}

/// Converts a DRM pixel format FourCC to a VLC pixel format FourCC.
///
/// Returns `VlcFourcc(0)` if no mapping exists.
pub const fn vlc_fourcc_drm(drm_fourcc: u32) -> VlcFourcc {
    let mut i = 0;
    while i < FOURCC_LIST.len() {
        if FOURCC_LIST[i].drm_fourcc == drm_fourcc {
            return FOURCC_LIST[i].vlc_fourcc;
        }
        i += 1;
    }
    VlcFourcc(0)
}

/// Idiomatic `Option`-returning wrapper for [`vlc_drm_fourcc`].
pub const fn vlc_to_drm_fourcc(vlc_fourcc: VlcFourcc) -> Option<u32> {
    let drm = vlc_drm_fourcc(vlc_fourcc);
    if drm == DRM_FORMAT_INVALID {
        None
    } else {
        Some(drm)
    }
}

/// Idiomatic `Option`-returning wrapper for [`vlc_fourcc_drm`].
pub const fn drm_to_vlc_fourcc(drm_fourcc: u32) -> Option<VlcFourcc> {
    let vlc = vlc_fourcc_drm(drm_fourcc);
    if vlc.0 == 0 {
        None
    } else {
        Some(vlc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_all_table_entries() {
        for entry in FOURCC_LIST {
            assert_ne!(entry.drm_fourcc, DRM_FORMAT_INVALID);
            assert_ne!(entry.vlc_fourcc.0, 0);
            assert_eq!(vlc_drm_fourcc(entry.vlc_fourcc), entry.drm_fourcc);
            assert_eq!(vlc_fourcc_drm(entry.drm_fourcc), entry.vlc_fourcc);
            assert_eq!(vlc_to_drm_fourcc(entry.vlc_fourcc), Some(entry.drm_fourcc));
            assert_eq!(drm_to_vlc_fourcc(entry.drm_fourcc), Some(entry.vlc_fourcc));
        }
    }

    #[test]
    fn endianness_and_big_endian_flag_mappings() {
        assert_eq!(vlc_drm_fourcc(VLC_CODEC_BGRA), DRM_FORMAT_ARGB8888);
        assert_eq!(vlc_drm_fourcc(VLC_CODEC_RGB565LE), DRM_FORMAT_RGB565);
        assert_eq!(
            vlc_drm_fourcc(VLC_CODEC_RGB565BE),
            DRM_FORMAT_RGB565 | DRM_FORMAT_BIG_ENDIAN
        );
        assert_eq!(
            vlc_fourcc_drm(DRM_FORMAT_XRGB1555 | DRM_FORMAT_BIG_ENDIAN),
            VLC_CODEC_RGB555BE
        );
        assert_eq!(vlc_fourcc_drm(DRM_FORMAT_YUV420), VLC_CODEC_I420);
        assert_eq!(vlc_fourcc_drm(DRM_FORMAT_YVU420), VLC_CODEC_YV12);
    }

    #[test]
    fn unknown_fourcc_returns_invalid_or_zero() {
        let unknown_vlc = VlcFourcc::from_bytes(*b"UNDF");
        assert_eq!(vlc_drm_fourcc(unknown_vlc), DRM_FORMAT_INVALID);
        assert_eq!(vlc_to_drm_fourcc(unknown_vlc), None);

        let unknown_drm = drm_fourcc_code(b'X', b'Y', b'Z', b'9');
        assert_eq!(vlc_fourcc_drm(unknown_drm), VlcFourcc(0));
        assert_eq!(drm_to_vlc_fourcc(unknown_drm), None);
        assert_eq!(vlc_fourcc_drm(DRM_FORMAT_INVALID), VlcFourcc(0));
    }

    #[test]
    fn table_has_unique_keys_in_both_directions() {
        for (idx, a) in FOURCC_LIST.iter().enumerate() {
            for b in &FOURCC_LIST[idx + 1..] {
                assert_ne!(a.drm_fourcc, b.drm_fourcc, "duplicate DRM FourCC");
                assert_ne!(a.vlc_fourcc, b.vlc_fourcc, "duplicate VLC FourCC");
            }
        }
    }
}
