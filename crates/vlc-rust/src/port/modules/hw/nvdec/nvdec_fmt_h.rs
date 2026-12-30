//! Pure-Rust port of `videolan/vlc` `modules/hw/nvdec/nvdec_fmt.h` — NVDEC common shared code.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2019-2023 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// NVDEC opaque 4:2:0 8-bit chroma (`VLC_CODEC_NVDEC_OPAQUE`, `'NVD8'`).
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");

/// NVDEC opaque 4:2:0 10-bit chroma (`VLC_CODEC_NVDEC_OPAQUE_10B`, `'NVD0'`).
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");

/// NVDEC opaque 4:2:0 16-bit chroma (`VLC_CODEC_NVDEC_OPAQUE_16B`, `'NVD6'`).
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");

/// NVDEC opaque 4:4:4 8-bit chroma (`VLC_CODEC_NVDEC_OPAQUE_444`, `'NV48'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");

/// NVDEC opaque 4:4:4 16-bit chroma (`VLC_CODEC_NVDEC_OPAQUE_444_16B`, `'NV46'`).
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

/// Planar 4:2:0 8-bit Y + interleaved UV (`VLC_CODEC_NV12`, `'NV12'`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// Planar 4:2:0 10-bit Y + interleaved UV (`VLC_CODEC_P010`, `'P010'`).
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");

/// Planar 4:2:0 16-bit Y + interleaved UV (`VLC_CODEC_P016`, `'P016'`).
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");

/// Planar 4:4:4 8-bit YUV (`VLC_CODEC_I444`, `'I444'`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");

/// Planar 4:4:4 16-bit little-endian YUV (`VLC_CODEC_I444_16L`, `'I4FL'`).
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");

/// Maps an NVDEC opaque `VlcFourcc` to the corresponding software VLC chroma `VlcFourcc`.
///
/// Returns `VlcFourcc(0)` if `chroma` is not a recognized NVDEC opaque chroma,
/// matching upstream `NVDECToVlcChroma()`.
pub const fn nvdec_to_vlc_chroma(chroma: VlcFourcc) -> VlcFourcc {
    match chroma {
        VLC_CODEC_NVDEC_OPAQUE => VLC_CODEC_NV12,
        VLC_CODEC_NVDEC_OPAQUE_10B => VLC_CODEC_P010,
        VLC_CODEC_NVDEC_OPAQUE_16B => VLC_CODEC_P016,
        VLC_CODEC_NVDEC_OPAQUE_444 => VLC_CODEC_I444,
        VLC_CODEC_NVDEC_OPAQUE_444_16B => VLC_CODEC_I444_16L,
        _ => VlcFourcc(0),
    }
}

/// Upstream C-named alias for [`nvdec_to_vlc_chroma`].
#[allow(non_snake_case)]
pub const fn NVDECToVlcChroma(chroma: VlcFourcc) -> VlcFourcc {
    nvdec_to_vlc_chroma(chroma)
}

/// Returns `true` if `fourcc` is one of the NVDEC opaque chromas.
///
/// Matches upstream `is_nvdec_opaque()`.
pub const fn is_nvdec_opaque(fourcc: VlcFourcc) -> bool {
    nvdec_to_vlc_chroma(fourcc).0 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_nvdec_opaque_chromas() {
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE), VLC_CODEC_NV12);
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_10B), VLC_CODEC_P010);
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_16B), VLC_CODEC_P016);
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_444), VLC_CODEC_I444);
        assert_eq!(
            nvdec_to_vlc_chroma(VLC_CODEC_NVDEC_OPAQUE_444_16B),
            VLC_CODEC_I444_16L
        );
        assert_eq!(NVDECToVlcChroma(VLC_CODEC_NVDEC_OPAQUE), VLC_CODEC_NV12);
    }

    #[test]
    fn unknown_and_software_chromas_return_zero() {
        assert_eq!(nvdec_to_vlc_chroma(VlcFourcc(0)), VlcFourcc(0));
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_NV12), VlcFourcc(0));
        assert_eq!(nvdec_to_vlc_chroma(VLC_CODEC_I444), VlcFourcc(0));
        assert_eq!(
            nvdec_to_vlc_chroma(VlcFourcc::from_bytes(*b"ABCD")),
            VlcFourcc(0)
        );
    }

    #[test]
    fn detects_nvdec_opaque_fourccs() {
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_10B));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_16B));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_444));
        assert!(is_nvdec_opaque(VLC_CODEC_NVDEC_OPAQUE_444_16B));

        assert!(!is_nvdec_opaque(VlcFourcc(0)));
        assert!(!is_nvdec_opaque(VLC_CODEC_NV12));
        assert!(!is_nvdec_opaque(VLC_CODEC_P010));
        assert!(!is_nvdec_opaque(VLC_CODEC_I444_16L));
    }
}
