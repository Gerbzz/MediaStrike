//! Pure-Rust port of VLC `modules/codec/aom.c` (libaom AV1 video decoder and encoder).
//!
//! Upstream source: `videolan/vlc` `modules/codec/aom.c`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Authors: Tristan Matthews <tmatth@videolan.org>, based on `vpx.c` by Rafaël Carré
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Sout configuration prefix matching `#define SOUT_CFG_PREFIX "sout-aom-"`.
pub const SOUT_CFG_PREFIX: &str = "sout-aom-";

/// Maximum number of in-flight frame private PTS slots (`AOM_MAX_FRAMES_DEPTH`).
pub const AOM_MAX_FRAMES_DEPTH: usize = 64;

/// Usage mode constants matching `aom/aomcx.h` and `aom.c` fallbacks.
pub const AOM_USAGE_GOOD_QUALITY: i64 = 0;
pub const AOM_USAGE_REALTIME: i64 = 1;
pub const AOM_USAGE_ALL_INTRA: i64 = 2;

/// VLC AV1 and raw planar chroma FourCCs (`vlc_fourcc.h`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR ");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBCL");

/// Block/frame flags matching `vlc_block.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Module descriptor option lists and help strings.
pub const PROFILE_VALUES: [i64; 3] = [0, 1, 2];
pub const PROFILE_TEXT: [&str; 3] = ["Main", "High", "Professional"];

pub const ENC_BITDEPTH_VALUES: [i64; 3] = [8, 10, 12];
pub const ENC_BITDEPTH_TEXT: [&str; 3] = ["8 bpp", "10 bpp", "12 bpp"];

pub const USAGE_VALUES: [i64; 3] = [
    AOM_USAGE_GOOD_QUALITY,
    AOM_USAGE_REALTIME,
    AOM_USAGE_ALL_INTRA,
];
pub const USAGE_TEXT: [&str; 3] = ["Good quality", "Realtime", "All intra"];

pub const RC_END_USAGE_VALUES: [i64; 4] = [0, 1, 2, 3];
pub const RC_END_USAGE_TEXT: [&str; 4] = ["VBR", "CBR", "CQ", "Q"];

pub const PROFILE_LONGTEXT: &str = "Main Profile: 8 and 10-bit 4:2:0. \
High Profile: 8 and 10-bit 4:4:4. \
Professional Profile: 8, 10 and 12-bit for 4:2:2, otherwise 12-bit.";

pub const CPU_USED_LONGTEXT: &str = "CPU speed setting. Ranges differ depending upon usage mode \
(good quality: 0-5, realtime: 6-10, all-intra: 7-9).";

/// Convert VLC ticks to microseconds (`US_FROM_VLC_TICK`).
/// `CLOCK_FREQ` is 1_000_000, so 1 tick == 1 microsecond.
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / (CLOCK_FREQ / 1_000_000)
}

/// Convert microseconds to VLC ticks (`VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// libaom error codes (`aom_codec_err_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AomCodecErr {
    Ok = 0,
    Error = 1,
    MemError = 2,
    AbiMismatch = 3,
    Incapable = 4,
    UnsupBitstream = 5,
    UnsupFeature = 6,
    CorruptFrame = 7,
    InvalidParam = 8,
    ListEnd = 9,
}

impl fmt::Display for AomCodecErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Ok => "Success",
            Self::Error => "Unspecified internal error",
            Self::MemError => "Memory allocation error",
            Self::AbiMismatch => "ABI version mismatch",
            Self::Incapable => "Codec does not implement requested capability",
            Self::UnsupBitstream => "Bitstream not supported by this decoder",
            Self::UnsupFeature => "Bitstream required feature not supported by this decoder",
            Self::CorruptFrame => "Corrupt frame detected",
            Self::InvalidParam => "Invalid parameter",
            Self::ListEnd => "End of iterated list",
        };
        f.write_str(s)
    }
}

/// VLC decoder status (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// libaom image pixel formats (`enum aom_img_fmt`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AomImgFmt {
    I420,
    Yv12,
    I422,
    I444,
    I42016,
    I42216,
    I44416,
    Other(u32),
}

impl fmt::Display for AomImgFmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I420 => f.write_str("I420"),
            Self::Yv12 => f.write_str("YV12"),
            Self::I422 => f.write_str("I422"),
            Self::I444 => f.write_str("I444"),
            Self::I42016 => f.write_str("I42016"),
            Self::I42216 => f.write_str("I42216"),
            Self::I44416 => f.write_str("I44416"),
            Self::Other(id) => write!(f, "Other({id})"),
        }
    }
}

/// CICP transfer characteristics (`enum aom_transfer_characteristics`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AomTransferCharacteristics {
    Reserved0 = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Bt470M = 4,
    Bt470Bg = 5,
    Bt601 = 6,
    Smpte240 = 7,
    Linear = 8,
    Log100 = 9,
    Log100Sqrt10 = 10,
    Iec61966 = 11,
    Bt1361 = 12,
    Srgb = 13,
    Bt2020_10Bit = 14,
    Bt2020_12Bit = 15,
    Smpte2084 = 16,
    Smpte428 = 17,
    Hlg = 18,
}

/// CICP color primaries (`enum aom_color_primaries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AomColorPrimaries {
    Reserved0 = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Bt470M = 4,
    Bt470Bg = 5,
    Bt601 = 6,
    Smpte240 = 7,
    GenericFilm = 8,
    Bt2020 = 9,
    Xyz = 10,
    Smpte431 = 11,
    Smpte432 = 12,
    Ebu3213 = 22,
}

/// CICP matrix coefficients (`enum aom_matrix_coefficients`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum AomMatrixCoefficients {
    Identity = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Fcc = 4,
    Bt470Bg = 5,
    Bt601 = 6,
    Smpte240 = 7,
    SmpteYcgco = 8,
    Bt2020Ncl = 9,
    Bt2020Cl = 10,
    Smpte2085 = 11,
    ChromatNcl = 12,
    ChromatCl = 13,
    Ictcp = 14,
}

/// Color range (`enum aom_color_range`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AomColorRange {
    #[default]
    StudioRange,
    FullRange,
}

/// VLC video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smpte170,
    Smpte240,
    Bt2020,
    DciP3,
    Ebu3213,
}

/// VLC video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Bt709,
    Bt470M,
    Bt470Bg,
    Smpte240,
    Linear,
    Srgb,
    Bt2020,
    SmpteSt2084,
    Hlg,
}

/// VLC video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt709,
    Bt601,
    Bt2020,
}

/// VLC video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// VLC video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    FlippedHoriz,
    FlippedVert,
    Rotated180,
    Rotated90,
    Rotated270,
    Transpose,
    AntiTranspose,
}

/// VLC video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// VLC multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mono,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// VLC viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VideoViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// ISO/IEC 23001-8 color primaries mapping (`iso_23001_8_cp_to_vlc_primaries`).
pub const fn iso_23001_8_cp_to_vlc_primaries(cp: AomColorPrimaries) -> VideoColorPrimaries {
    match cp {
        AomColorPrimaries::Bt709 => VideoColorPrimaries::Bt709,
        AomColorPrimaries::Bt470M => VideoColorPrimaries::Bt470M,
        AomColorPrimaries::Bt470Bg => VideoColorPrimaries::Bt470Bg,
        AomColorPrimaries::Bt601 => VideoColorPrimaries::Smpte170,
        AomColorPrimaries::Smpte240 => VideoColorPrimaries::Smpte240,
        AomColorPrimaries::Bt2020 => VideoColorPrimaries::Bt2020,
        AomColorPrimaries::Smpte432 => VideoColorPrimaries::DciP3,
        AomColorPrimaries::Ebu3213 => VideoColorPrimaries::Ebu3213,
        AomColorPrimaries::Reserved0
        | AomColorPrimaries::Unspecified
        | AomColorPrimaries::Reserved3
        | AomColorPrimaries::GenericFilm
        | AomColorPrimaries::Xyz
        | AomColorPrimaries::Smpte431 => VideoColorPrimaries::Undef,
    }
}

/// ISO/IEC 23001-8 transfer characteristics mapping (`iso_23001_8_tc_to_vlc_xfer`).
pub const fn iso_23001_8_tc_to_vlc_xfer(tc: AomTransferCharacteristics) -> VideoTransferFunc {
    match tc {
        AomTransferCharacteristics::Bt709 | AomTransferCharacteristics::Bt601 => {
            VideoTransferFunc::Bt709
        }
        AomTransferCharacteristics::Bt470M => VideoTransferFunc::Bt470M,
        AomTransferCharacteristics::Bt470Bg => VideoTransferFunc::Bt470Bg,
        AomTransferCharacteristics::Smpte240 => VideoTransferFunc::Smpte240,
        AomTransferCharacteristics::Linear => VideoTransferFunc::Linear,
        AomTransferCharacteristics::Srgb => VideoTransferFunc::Srgb,
        AomTransferCharacteristics::Bt2020_10Bit | AomTransferCharacteristics::Bt2020_12Bit => {
            VideoTransferFunc::Bt2020
        }
        AomTransferCharacteristics::Smpte2084 => VideoTransferFunc::SmpteSt2084,
        AomTransferCharacteristics::Hlg => VideoTransferFunc::Hlg,
        AomTransferCharacteristics::Reserved0
        | AomTransferCharacteristics::Unspecified
        | AomTransferCharacteristics::Reserved3
        | AomTransferCharacteristics::Log100
        | AomTransferCharacteristics::Log100Sqrt10
        | AomTransferCharacteristics::Iec61966
        | AomTransferCharacteristics::Bt1361
        | AomTransferCharacteristics::Smpte428 => VideoTransferFunc::Undef,
    }
}

/// ISO/IEC 23001-8 matrix coefficients mapping (`iso_23001_8_mc_to_vlc_coeffs`).
pub const fn iso_23001_8_mc_to_vlc_coeffs(mc: AomMatrixCoefficients) -> VideoColorSpace {
    match mc {
        AomMatrixCoefficients::Bt709 => VideoColorSpace::Bt709,
        AomMatrixCoefficients::Bt470Bg | AomMatrixCoefficients::Bt601 => VideoColorSpace::Bt601,
        AomMatrixCoefficients::Bt2020Ncl | AomMatrixCoefficients::Bt2020Cl => {
            VideoColorSpace::Bt2020
        }
        AomMatrixCoefficients::Identity
        | AomMatrixCoefficients::Unspecified
        | AomMatrixCoefficients::Reserved3
        | AomMatrixCoefficients::Fcc
        | AomMatrixCoefficients::Smpte240
        | AomMatrixCoefficients::SmpteYcgco
        | AomMatrixCoefficients::Smpte2085
        | AomMatrixCoefficients::ChromatNcl
        | AomMatrixCoefficients::ChromatCl
        | AomMatrixCoefficients::Ictcp => VideoColorSpace::Undef,
    }
}

/// Entry in `chroma_table` mapping libaom image formats and CICP tags to VLC FourCCs.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaEntry {
    pub chroma: VlcFourcc,
    pub chroma_id: AomImgFmt,
    pub bitdepth: u8,
    pub transfer_characteristics: AomTransferCharacteristics,
    pub color_primaries: AomColorPrimaries,
    pub matrix_coefficients: AomMatrixCoefficients,
}

/// Exact chroma mapping table from `modules/codec/aom.c`.
/// Transfer characteristic-dependent mappings come first.
pub const CHROMA_TABLE: [ChromaEntry; 14] = [
    ChromaEntry {
        chroma: VLC_CODEC_GBR_PLANAR,
        chroma_id: AomImgFmt::I444,
        bitdepth: 8,
        transfer_characteristics: AomTransferCharacteristics::Srgb,
        color_primaries: AomColorPrimaries::Bt709,
        matrix_coefficients: AomMatrixCoefficients::Identity,
    },
    ChromaEntry {
        chroma: VLC_CODEC_GBR_PLANAR_10L,
        chroma_id: AomImgFmt::I44416,
        bitdepth: 10,
        transfer_characteristics: AomTransferCharacteristics::Srgb,
        color_primaries: AomColorPrimaries::Bt709,
        matrix_coefficients: AomMatrixCoefficients::Identity,
    },
    ChromaEntry {
        chroma: VLC_CODEC_GBR_PLANAR_12L,
        chroma_id: AomImgFmt::I44416,
        bitdepth: 12,
        transfer_characteristics: AomTransferCharacteristics::Srgb,
        color_primaries: AomColorPrimaries::Bt709,
        matrix_coefficients: AomMatrixCoefficients::Identity,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I420,
        chroma_id: AomImgFmt::I420,
        bitdepth: 8,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I422,
        chroma_id: AomImgFmt::I422,
        bitdepth: 8,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I444,
        chroma_id: AomImgFmt::I444,
        bitdepth: 8,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_YV12,
        chroma_id: AomImgFmt::Yv12,
        bitdepth: 8,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I420_10L,
        chroma_id: AomImgFmt::I42016,
        bitdepth: 10,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I422_10L,
        chroma_id: AomImgFmt::I42216,
        bitdepth: 10,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I444_10L,
        chroma_id: AomImgFmt::I44416,
        bitdepth: 10,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I420_12L,
        chroma_id: AomImgFmt::I42016,
        bitdepth: 12,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I422_12L,
        chroma_id: AomImgFmt::I42216,
        bitdepth: 12,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I444_12L,
        chroma_id: AomImgFmt::I44416,
        bitdepth: 12,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
    ChromaEntry {
        chroma: VLC_CODEC_I444_16L,
        chroma_id: AomImgFmt::I44416,
        bitdepth: 16,
        transfer_characteristics: AomTransferCharacteristics::Unspecified,
        color_primaries: AomColorPrimaries::Unspecified,
        matrix_coefficients: AomMatrixCoefficients::Unspecified,
    },
];

/// Port of `struct aom_image`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AomImage {
    pub fmt: AomImgFmt,
    pub bit_depth: u8,
    pub d_w: u32,
    pub d_h: u32,
    pub tc: AomTransferCharacteristics,
    pub cp: AomColorPrimaries,
    pub mc: AomMatrixCoefficients,
    pub range: AomColorRange,
    pub planes: Vec<Vec<u8>>,
    pub stride: Vec<usize>,
    pub user_priv: usize,
}

impl Default for AomImage {
    fn default() -> Self {
        Self {
            fmt: AomImgFmt::I420,
            bit_depth: 8,
            d_w: 0,
            d_h: 0,
            tc: AomTransferCharacteristics::Unspecified,
            cp: AomColorPrimaries::Unspecified,
            mc: AomMatrixCoefficients::Unspecified,
            range: AomColorRange::StudioRange,
            planes: Vec::new(),
            stride: Vec::new(),
            user_priv: 0,
        }
    }
}

/// Port of `FindVlcChroma`: resolves the VLC output FourCC for an `AomImage`.
pub fn find_vlc_chroma(img: &AomImage) -> Option<VlcFourcc> {
    for entry in &CHROMA_TABLE {
        if entry.chroma_id == img.fmt
            && entry.bitdepth == img.bit_depth
            && (entry.transfer_characteristics == AomTransferCharacteristics::Unspecified
                || entry.transfer_characteristics == img.tc)
            && (entry.color_primaries == AomColorPrimaries::Unspecified
                || entry.color_primaries == img.cp)
            && (entry.matrix_coefficients == AomMatrixCoefficients::Unspecified
                || entry.matrix_coefficients == img.mc)
        {
            return Some(entry.chroma);
        }
    }
    None
}

/// Video format description matching the fields used by `aom.c` in `es_format_t.video`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormatVideo {
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VideoMultiviewMode,
    pub pose: VideoViewpoint,
    pub extra: Vec<u8>,
}

impl Default for EsFormatVideo {
    fn default() -> Self {
        Self {
            codec: VlcFourcc(0),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            frame_rate: 25,
            frame_rate_base: 1,
            orientation: VideoOrientation::Normal,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            projection_mode: VideoProjectionMode::Rectangular,
            multiview_mode: VideoMultiviewMode::Mono,
            pose: VideoViewpoint::default(),
            extra: Vec::new(),
        }
    }
}

/// Single video plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub lines: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            pitch,
            visible_pitch,
            visible_lines,
            lines,
        }
    }
}

/// Decoded/raw video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: EsFormatVideo,
    pub planes: Vec<Plane>,
    pub progressive: bool,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a planar picture buffer matching the given VLC chroma and dimensions.
    pub fn from_format(format: &EsFormatVideo) -> Self {
        let w = format.visible_width.max(format.width) as usize;
        let h = format.visible_height.max(format.height) as usize;
        let c = format.codec;

        let (bps, sub_x, sub_y): (usize, usize, usize) =
            if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 {
                (1, 2, 2)
            } else if c == VLC_CODEC_I422 {
                (1, 2, 1)
            } else if c == VLC_CODEC_I444 || c == VLC_CODEC_GBR_PLANAR {
                (1, 1, 1)
            } else if c == VLC_CODEC_I420_10L || c == VLC_CODEC_I420_12L {
                (2, 2, 2)
            } else if c == VLC_CODEC_I422_10L || c == VLC_CODEC_I422_12L {
                (2, 2, 1)
            } else if c == VLC_CODEC_I444_10L
                || c == VLC_CODEC_I444_12L
                || c == VLC_CODEC_I444_16L
                || c == VLC_CODEC_GBR_PLANAR_10L
                || c == VLC_CODEC_GBR_PLANAR_12L
            {
                (2, 1, 1)
            } else {
                (1, 2, 2)
            };

        let y_pitch = w * bps;
        let uv_w = w.div_ceil(sub_x);
        let uv_h = h.div_ceil(sub_y);
        let uv_pitch = uv_w * bps;

        let planes = vec![
            Plane::new(h, y_pitch, h, y_pitch),
            Plane::new(uv_h, uv_pitch, uv_h, uv_pitch),
            Plane::new(uv_h, uv_pitch, uv_h, uv_pitch),
        ];

        Self {
            format: format.clone(),
            planes,
            progressive: false,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Port of `CopyPicture`: copies pixel planes from an `AomImage` into a `Picture`.
pub fn copy_picture(img: &AomImage, pic: &mut Picture) {
    let plane_count = pic.planes.len().min(img.planes.len()).min(img.stride.len());
    for plane_idx in 0..plane_count {
        let dst = &mut pic.planes[plane_idx];
        let src_pixels = &img.planes[plane_idx];
        let src_pitch = img.stride[plane_idx];
        if src_pitch == 0 || dst.pitch == 0 {
            continue;
        }
        let copy_bytes = dst.visible_pitch.min(dst.pitch).min(src_pitch);
        let src_lines = src_pixels.len() / src_pitch;
        let copy_lines = dst.visible_lines.min(dst.lines).min(src_lines);

        for line in 0..copy_lines {
            let src_start = line * src_pitch;
            let dst_start = line * dst.pitch;
            let src_end = src_start + copy_bytes;
            let dst_end = dst_start + copy_bytes;
            if src_end <= src_pixels.len() && dst_end <= dst.pixels.len() {
                dst.pixels[dst_start..dst_end].copy_from_slice(&src_pixels[src_start..src_end]);
            }
        }
    }
}

/// Port of `aom_err_msg` / `AOM_ERR`: formats a libaom error message with detail fallback.
pub fn format_aom_error(msg: &str, err_str: &str, detail: Option<&str>) -> String {
    let detail = match detail {
        Some(d) if !d.is_empty() => d,
        _ => "no specific information",
    };
    format!("{msg}: {err_str} ({detail})")
}

/// Decoder configuration (`struct aom_codec_dec_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AomDecCfg {
    pub threads: u32,
    pub allow_lowbitdepth: bool,
}

/// Abstraction over `aom_decoder` (`aom_codec_dec_init`, `aom_codec_decode`, `aom_codec_get_frame`).
pub trait AomDecoderBackend {
    fn version_str(&self) -> &str;
    fn build_config(&self) -> &str;
    fn init(&mut self, cfg: &AomDecCfg) -> Result<(), AomCodecErr>;
    fn decode(&mut self, data: Option<&[u8]>, user_priv: usize) -> Result<(), AomCodecErr>;
    fn get_frame(&mut self) -> Option<AomImage>;
    fn error_detail(&self) -> Option<&str>;
    fn destroy(&mut self) -> Result<(), AomCodecErr>;
}

/// Per-frame private data (`struct frame_priv_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct FramePriv {
    pts: VlcTick,
}

impl Default for FramePriv {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Port of `decoder_sys_t` and the VLC AV1 decoder lifecycle (`OpenDecoder`, `Decode`, `FlushDecoder`, `CloseDecoder`).
pub struct AomDecoder<B: AomDecoderBackend> {
    backend: B,
    frame_priv: [FramePriv; AOM_MAX_FRAMES_DEPTH],
    next_frame_priv: usize,
    pub fmt_in: EsFormatVideo,
    pub fmt_out: EsFormatVideo,
    pub errors: Vec<String>,
}

impl<B: AomDecoderBackend> AomDecoder<B> {
    /// Port of `OpenDecoder`.
    pub fn open(fmt_in: EsFormatVideo, mut backend: B, cpu_count: u32) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Unsupported(format!(
                "expected AV1 codec, got {}",
                fmt_in.codec
            )));
        }

        let deccfg = AomDecCfg {
            threads: cpu_count.clamp(1, 16),
            allow_lowbitdepth: true,
        };

        if let Err(err) = backend.init(&deccfg) {
            let msg = format_aom_error(
                "Failed to initialize decoder",
                &err.to_string(),
                backend.error_detail(),
            );
            return Err(VlcError::Generic(msg));
        }

        let mut fmt_out = EsFormatVideo {
            codec: VLC_CODEC_I420,
            width: fmt_in.width,
            height: fmt_in.height,
            orientation: fmt_in.orientation,
            primaries: fmt_in.primaries,
            transfer: fmt_in.transfer,
            space: fmt_in.space,
            color_range: fmt_in.color_range,
            ..EsFormatVideo::default()
        };

        if fmt_in.sar_num > 0 && fmt_in.sar_den > 0 {
            fmt_out.sar_num = fmt_in.sar_num;
            fmt_out.sar_den = fmt_in.sar_den;
        }

        Ok(Self {
            backend,
            frame_priv: [FramePriv::default(); AOM_MAX_FRAMES_DEPTH],
            next_frame_priv: 0,
            fmt_in,
            fmt_out,
            errors: Vec::new(),
        })
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    fn record_aom_err(&mut self, msg: &str, err: AomCodecErr) {
        let formatted = format_aom_error(msg, &err.to_string(), self.backend.error_detail());
        self.errors.push(formatted);
    }

    /// Port of `PushFrame`.
    fn push_frame(&mut self, block: Option<&VlcFrame>) -> DecodeStatus {
        let priv_index = self.next_frame_priv % AOM_MAX_FRAMES_DEPTH;
        self.next_frame_priv = self.next_frame_priv.wrapping_add(1);

        let payload = if let Some(b) = block {
            self.frame_priv[priv_index].pts = if b.pts != VLC_TICK_INVALID {
                b.pts
            } else {
                b.dts
            };
            Some(b.data.as_slice())
        } else {
            None
        };

        if let Err(err) = self.backend.decode(payload, priv_index) {
            self.record_aom_err("Failed to decode frame", err);
            if err == AomCodecErr::UnsupBitstream {
                return DecodeStatus::Critical;
            }
        }
        DecodeStatus::Success
    }

    /// Port of `OutputFrame`.
    fn output_frame(&mut self, img: &AomImage) -> Picture {
        if img.d_w != self.fmt_out.visible_width || img.d_h != self.fmt_out.visible_height {
            self.fmt_out.visible_width = img.d_w;
            self.fmt_out.width = img.d_w;
            self.fmt_out.visible_height = img.d_h;
            self.fmt_out.height = img.d_h;
        }

        if self.fmt_out.sar_num == 0 || self.fmt_out.sar_den == 0 {
            self.fmt_out.sar_num = 1;
            self.fmt_out.sar_den = 1;
        }

        if self.fmt_in.primaries == VideoColorPrimaries::Undef {
            self.fmt_out.primaries = iso_23001_8_cp_to_vlc_primaries(img.cp);
            self.fmt_out.transfer = iso_23001_8_tc_to_vlc_xfer(img.tc);
            self.fmt_out.space = iso_23001_8_mc_to_vlc_coeffs(img.mc);
            self.fmt_out.color_range = if img.range == AomColorRange::FullRange {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            };
        }

        self.fmt_out.projection_mode = self.fmt_in.projection_mode;
        self.fmt_out.multiview_mode = self.fmt_in.multiview_mode;
        self.fmt_out.pose = self.fmt_in.pose;

        let mut pic = Picture::from_format(&self.fmt_out);
        copy_picture(img, &mut pic);
        pic.progressive = true;
        pic.date = self.frame_priv[img.user_priv % AOM_MAX_FRAMES_DEPTH].pts;
        pic
    }

    /// Port of `PopFrames`.
    fn pop_frames(&mut self, drop_frames: bool) -> Vec<Picture> {
        let mut out = Vec::new();
        while let Some(img) = self.backend.get_frame() {
            match find_vlc_chroma(&img) {
                Some(codec) => self.fmt_out.codec = codec,
                None => {
                    self.errors
                        .push(format!("Unsupported output colorspace {}", img.fmt));
                    continue;
                }
            }
            if !drop_frames {
                out.push(self.output_frame(&img));
            }
        }
        out
    }

    /// Port of `FlushDecoder`.
    pub fn flush(&mut self) {
        if self.push_frame(None) != DecodeStatus::Success {
            self.errors
                .push("Failed to flush decoder: unsupported bitstream".to_string());
        } else {
            let _ = self.pop_frames(true);
        }
    }

    /// Port of `Decode`.
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> (DecodeStatus, Vec<Picture>) {
        if let Some(b) = block
            && (b.flags & BLOCK_FLAG_CORRUPTED) != 0
        {
            return (DecodeStatus::Success, Vec::new());
        }

        let ret = self.push_frame(block);
        let pics = self.pop_frames(false);
        (ret, pics)
    }

    /// Port of `CloseDecoder`.
    pub fn close(mut self) -> VlcResult<()> {
        self.flush();
        self.backend.destroy().map_err(|err| {
            VlcError::Generic(format_aom_error(
                "Failed to destroy codec context",
                &err.to_string(),
                self.backend.error_detail(),
            ))
        })
    }
}

/// Rate control mode (`enum aom_rc_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AomRcEndUsage {
    Vbr = 0,
    Cbr = 1,
    Cq = 2,
    Q = 3,
}

impl AomRcEndUsage {
    pub fn from_i64(val: i64) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::Vbr),
            1 => Ok(Self::Cbr),
            2 => Ok(Self::Cq),
            3 => Ok(Self::Q),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid rate-control mode: {val}"
            ))),
        }
    }
}

/// Usage mode (`AOM_USAGE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AomUsage {
    GoodQuality = 0,
    Realtime = 1,
    AllIntra = 2,
}

impl AomUsage {
    pub fn from_i64(val: i64) -> VlcResult<Self> {
        match val {
            0 => Ok(Self::GoodQuality),
            1 => Ok(Self::Realtime),
            2 => Ok(Self::AllIntra),
            _ => Err(VlcError::InvalidArg(format!("invalid usage mode: {val}"))),
        }
    }
}

/// Encoding pass (`enum aom_enc_pass`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AomEncPass {
    OnePass = 0,
    FirstPass = 1,
    LastPass = 2,
}

/// Encoder configuration (`struct aom_codec_enc_cfg`).
#[derive(Debug, Clone, PartialEq)]
pub struct AomEncCfg {
    pub g_pass: AomEncPass,
    pub g_timebase: VlcRational,
    pub g_threads: u32,
    pub g_w: u32,
    pub g_h: u32,
    pub rc_end_usage: AomRcEndUsage,
    pub g_usage: AomUsage,
    pub g_lag_in_frames: u32,
    pub g_profile: u32,
    pub g_bit_depth: u8,
}

impl Default for AomEncCfg {
    fn default() -> Self {
        Self {
            g_pass: AomEncPass::OnePass,
            g_timebase: VlcRational::new(1, 25),
            g_threads: 1,
            g_w: 0,
            g_h: 0,
            rc_end_usage: AomRcEndUsage::Cbr,
            g_usage: AomUsage::GoodQuality,
            g_lag_in_frames: 19,
            g_profile: 0,
            g_bit_depth: 8,
        }
    }
}

/// Encoder initialization flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AomEncFlags {
    pub use_highbitdepth: bool,
}

/// Encoder control IDs used by `aom.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AomEncoderCtrl {
    SetTileRows(i32),
    SetTileColumns(i32),
    SetRowMt(bool),
    SetCpuUsed(i32),
}

/// Encoded output packet (`AOM_CODEC_CX_FRAME_PKT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AomCxFramePkt {
    pub data: Vec<u8>,
    pub pts_us: i64,
    pub is_key: bool,
}

/// Encoder module options matching `aom.c` `vlc_module_begin` declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AomEncoderOptions {
    pub profile: i64,
    pub bitdepth: i64,
    pub tile_rows: i64,
    pub tile_columns: i64,
    pub cpu_used: i64,
    pub lag_in_frames: i64,
    pub usage: i64,
    pub rate_control: i64,
    pub row_mt: bool,
}

impl Default for AomEncoderOptions {
    fn default() -> Self {
        Self {
            profile: 0,
            bitdepth: 8,
            tile_rows: 0,
            tile_columns: 0,
            cpu_used: 1,
            lag_in_frames: 19,
            usage: AOM_USAGE_GOOD_QUALITY,
            rate_control: 1, // AOM_CBR
            row_mt: false,
        }
    }
}

impl AomEncoderOptions {
    /// Clamps ranged integer options to the ranges declared in `aom.c`.
    pub fn clamped(&self) -> Self {
        Self {
            profile: self.profile.clamp(0, 2),
            bitdepth: self.bitdepth,
            tile_rows: self.tile_rows.clamp(0, 6),
            tile_columns: self.tile_columns.clamp(0, 6),
            cpu_used: self.cpu_used.clamp(0, 10),
            lag_in_frames: self.lag_in_frames.clamp(0, 70),
            usage: self.usage.clamp(0, 2),
            rate_control: self.rate_control.clamp(0, 3),
            row_mt: self.row_mt,
        }
    }
}

/// Abstraction over `aom_encoder` (`aom_codec_enc_init`, `aom_codec_control`, `aom_codec_encode`).
pub trait AomEncoderBackend {
    fn version_str(&self) -> &str;
    fn build_config(&self) -> &str;
    fn default_config(&self) -> AomEncCfg;
    fn init(&mut self, cfg: &AomEncCfg, flags: AomEncFlags) -> Result<(), AomCodecErr>;
    fn control(&mut self, ctrl: AomEncoderCtrl) -> Result<(), AomCodecErr>;
    fn get_global_headers(&mut self) -> Option<Vec<u8>>;
    fn encode(&mut self, img: &AomImage, pts_us: i64, duration: u64) -> Result<(), AomCodecErr>;
    fn get_cx_data(&mut self) -> Option<AomCxFramePkt>;
    fn error_detail(&self) -> Option<&str>;
    fn destroy(&mut self) -> Result<(), AomCodecErr>;
}

/// Parses LEB128 unsigned integer from an OBU byte slice.
fn read_leb128(buf: &[u8]) -> Option<(u64, usize)> {
    let mut val = 0u64;
    for (i, &byte) in buf.iter().take(8).enumerate() {
        val |= u64::from(byte & 0x7F) << (i * 7);
        if (byte & 0x80) == 0 {
            return Some((val, i + 1));
        }
    }
    None
}

/// Minimal AV1 Sequence Header OBU validator and `av1C` `AV1DecoderConfigurationRecord` builder
/// matching the `AV1_OBU_parse_sequence_header` + `AV1_create_DecoderConfigurationRecord` step in `OpenEncoder`.
pub fn create_av1_decoder_configuration_record(global_headers: &[u8]) -> Option<Vec<u8>> {
    if global_headers.is_empty() {
        return None;
    }
    let header_byte = global_headers[0];
    // Forbidden bit (bit 7) and reserved bit (bit 0) must be 0.
    if (header_byte & 0x81) != 0 {
        return None;
    }
    let obu_type = (header_byte >> 3) & 0x0F;
    // Must begin with OBU_SEQUENCE_HEADER (type 1).
    if obu_type != 1 {
        return None;
    }
    let has_extension = (header_byte & 0x04) != 0;
    let has_size_field = (header_byte & 0x02) != 0;
    let mut payload_offset = 1usize + usize::from(has_extension);
    if global_headers.len() <= payload_offset {
        return None;
    }
    if has_size_field {
        let (obu_size, len_bytes) = read_leb128(&global_headers[payload_offset..])?;
        payload_offset += len_bytes;
        if payload_offset + (obu_size as usize) > global_headers.len() {
            return None;
        }
    }
    if global_headers.len() <= payload_offset {
        return None;
    }

    // Extract seq_profile (3 bits) and seq_level_idx_0 (5 bits) from the sequence header payload:
    // seq_profile: bits [7..5], still_picture: bit 4, reduced_still_picture_header: bit 3.
    let first_payload = global_headers[payload_offset];
    let seq_profile = (first_payload >> 5) & 0x07;
    let reduced_still_picture = (first_payload & 0x08) != 0;
    let seq_level_idx_0 = if reduced_still_picture {
        // After 5 bits in first_payload, next 5 bits span byte 0 (low 3 bits) and byte 1 (high 2 bits).
        let second = *global_headers.get(payload_offset + 1)?;
        ((first_payload & 0x07) << 2) | (second >> 6)
    } else if global_headers.len() > payload_offset + 2 {
        // Simplified default level extraction when timing/decoder_model flags are not present.
        global_headers[payload_offset + 2] & 0x1F
    } else {
        0
    };

    // ISO BMFF AV1CodecConfigurationRecord (`av1C`) 4-byte header + configOBUs.
    let mut record = Vec::with_capacity(4 + global_headers.len());
    record.push(0x81); // marker = 1, version = 1
    record.push((seq_profile << 5) | (seq_level_idx_0 & 0x1F));
    record.push(0x00); // tier=0, high_bitdepth=0, twelve_bit=0, monochrome=0, subsampling=00, chroma=00
    record.push(0x00); // initial_presentation_delay_present=0
    record.extend_from_slice(global_headers);
    Some(record)
}

/// Port of `encoder_sys_t` and the VLC AV1 encoder lifecycle (`OpenEncoder`, `Encode`, `CloseEncoder`).
pub struct AomEncoder<B: AomEncoderBackend> {
    backend: B,
    pub fmt_in: EsFormatVideo,
    pub fmt_out: EsFormatVideo,
    pub warnings: Vec<String>,
}

impl<B: AomEncoderBackend> AomEncoder<B> {
    /// Port of `OpenEncoder`.
    pub fn open(
        mut fmt_in: EsFormatVideo,
        mut fmt_out: EsFormatVideo,
        options: &AomEncoderOptions,
        mut backend: B,
        cpu_count: u32,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Unsupported(format!(
                "expected AV1 output codec, got {}",
                fmt_out.codec
            )));
        }

        let opts = options.clamped();
        let mut warnings = Vec::new();

        let mut enccfg = backend.default_config();
        enccfg.g_pass = AomEncPass::OnePass;
        enccfg.g_timebase = VlcRational::new(fmt_in.frame_rate_base, fmt_in.frame_rate);
        enccfg.g_threads = cpu_count.clamp(1, 4);
        enccfg.g_w = fmt_in.visible_width;
        enccfg.g_h = fmt_in.visible_height;
        enccfg.rc_end_usage = AomRcEndUsage::from_i64(opts.rate_control)?;
        enccfg.g_usage = AomUsage::from_i64(opts.usage)?;
        enccfg.g_lag_in_frames = opts.lag_in_frames as u32;

        if enccfg.g_usage == AomUsage::Realtime && enccfg.g_lag_in_frames != 0 {
            warnings.push(
                "Non-zero lag in frames is not supported for realtime, forcing 0".to_string(),
            );
            enccfg.g_lag_in_frames = 0;
        }

        let enc_flags = match opts.profile {
            0 => {
                enccfg.g_profile = 0;
                let flags = match opts.bitdepth {
                    10 => {
                        fmt_in.codec = VLC_CODEC_I420_10L;
                        AomEncFlags {
                            use_highbitdepth: true,
                        }
                    }
                    8 => {
                        fmt_in.codec = VLC_CODEC_I420;
                        AomEncFlags {
                            use_highbitdepth: false,
                        }
                    }
                    other => {
                        return Err(VlcError::Unsupported(format!(
                            "{other} bit is unsupported for profile {}",
                            opts.profile
                        )));
                    }
                };
                enccfg.g_bit_depth = opts.bitdepth as u8;
                flags
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "Unsupported profile {other}"
                )));
            }
        };

        if let Err(err) = backend.init(&enccfg, enc_flags) {
            return Err(VlcError::Generic(format_aom_error(
                "Failed to initialize encoder",
                &err.to_string(),
                backend.error_detail(),
            )));
        }

        let init_ctrls = [
            (
                "Failed to set tile rows",
                AomEncoderCtrl::SetTileRows(opts.tile_rows as i32),
            ),
            (
                "Failed to set tile columns",
                AomEncoderCtrl::SetTileColumns(opts.tile_columns as i32),
            ),
        ];

        for (err_msg, ctrl) in init_ctrls {
            if let Err(err) = backend.control(ctrl) {
                let detail = backend.error_detail().map(str::to_owned);
                let _ = backend.destroy();
                return Err(VlcError::Generic(format_aom_error(
                    err_msg,
                    &err.to_string(),
                    detail.as_deref(),
                )));
            }
        }

        if opts.row_mt
            && let Err(err) = backend.control(AomEncoderCtrl::SetRowMt(true))
        {
            let detail = backend.error_detail().map(str::to_owned);
            let _ = backend.destroy();
            return Err(VlcError::Generic(format_aom_error(
                "Failed to set row-multithreading",
                &err.to_string(),
                detail.as_deref(),
            )));
        }

        if let Err(err) = backend.control(AomEncoderCtrl::SetCpuUsed(opts.cpu_used as i32)) {
            let detail = backend.error_detail().map(str::to_owned);
            let _ = backend.destroy();
            return Err(VlcError::Generic(format_aom_error(
                "Failed to set cpu-used",
                &err.to_string(),
                detail.as_deref(),
            )));
        }

        let headers = match backend.get_global_headers() {
            Some(h) => h,
            None => {
                let _ = backend.destroy();
                return Err(VlcError::Generic(
                    "Missing global headers from libaom encoder".to_string(),
                ));
            }
        };

        let config_record = match create_av1_decoder_configuration_record(&headers) {
            Some(rec) if !rec.is_empty() => rec,
            _ => {
                let _ = backend.destroy();
                return Err(VlcError::Generic(
                    "Could not create decoder configuration record".to_string(),
                ));
            }
        };
        fmt_out.extra = config_record;

        Ok(Self {
            backend,
            fmt_in,
            fmt_out,
            warnings,
        })
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Port of `Encode`.
    pub fn encode(&mut self, pic: Option<&Picture>) -> VlcResult<Vec<VlcFrame>> {
        let Some(pict) = pic else {
            return Ok(Vec::new());
        };

        let img_fmt = if self.fmt_in.codec == VLC_CODEC_I420_10L {
            AomImgFmt::I42016
        } else {
            AomImgFmt::I420
        };

        let img = AomImage {
            fmt: img_fmt,
            bit_depth: if img_fmt == AomImgFmt::I42016 { 10 } else { 8 },
            d_w: self.fmt_in.visible_width,
            d_h: self.fmt_in.visible_height,
            planes: pict.planes.iter().map(|p| p.pixels.clone()).collect(),
            stride: pict.planes.iter().map(|p| p.pitch).collect(),
            ..AomImage::default()
        };

        if let Err(err) = self
            .backend
            .encode(&img, us_from_vlc_tick(pict.date), 1)
        {
            return Err(VlcError::Generic(format_aom_error(
                "Failed to encode frame",
                &err.to_string(),
                self.backend.error_detail(),
            )));
        }

        let mut out = Vec::new();
        while let Some(pkt) = self.backend.get_cx_data() {
            let mut frame = VlcFrame::new(pkt.data);
            let tick = vlc_tick_from_us(pkt.pts_us);
            frame.dts = tick;
            frame.pts = tick;
            if pkt.is_key {
                frame.flags |= BLOCK_FLAG_TYPE_I;
            }
            out.push(frame);
        }

        Ok(out)
    }

    /// Port of `CloseEncoder`.
    pub fn close(mut self) -> VlcResult<()> {
        self.backend.destroy().map_err(|err| {
            VlcError::Generic(format_aom_error(
                "Failed to destroy codec context",
                &err.to_string(),
                self.backend.error_detail(),
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct MockDecoderBackend {
        queued_images: VecDeque<AomImage>,
        init_cfg: Option<AomDecCfg>,
        fail_bitstream: bool,
        destroyed: Rc<Cell<bool>>,
    }

    impl MockDecoderBackend {
        fn new() -> (Self, Rc<Cell<bool>>) {
            let destroyed = Rc::new(Cell::new(false));
            (
                Self {
                    queued_images: VecDeque::new(),
                    init_cfg: None,
                    fail_bitstream: false,
                    destroyed: Rc::clone(&destroyed),
                },
                destroyed,
            )
        }
    }

    impl AomDecoderBackend for MockDecoderBackend {
        fn version_str(&self) -> &str {
            "mock-3.9.0"
        }

        fn build_config(&self) -> &str {
            "--enable-av1"
        }

        fn init(&mut self, cfg: &AomDecCfg) -> Result<(), AomCodecErr> {
            self.init_cfg = Some(*cfg);
            Ok(())
        }

        fn decode(&mut self, data: Option<&[u8]>, user_priv: usize) -> Result<(), AomCodecErr> {
            if self.fail_bitstream {
                return Err(AomCodecErr::UnsupBitstream);
            }
            if let Some(bytes) = data {
                let fill = bytes.first().copied().unwrap_or(0x42);
                self.queued_images.push_back(AomImage {
                    fmt: AomImgFmt::I420,
                    bit_depth: 8,
                    d_w: 4,
                    d_h: 2,
                    cp: AomColorPrimaries::Bt709,
                    tc: AomTransferCharacteristics::Bt709,
                    mc: AomMatrixCoefficients::Bt709,
                    range: AomColorRange::FullRange,
                    planes: vec![
                        vec![fill; 8],
                        vec![0x80; 2],
                        vec![0x80; 2],
                    ],
                    stride: vec![4, 2, 2],
                    user_priv,
                });
            }
            Ok(())
        }

        fn get_frame(&mut self) -> Option<AomImage> {
            self.queued_images.pop_front()
        }

        fn error_detail(&self) -> Option<&str> {
            None
        }

        fn destroy(&mut self) -> Result<(), AomCodecErr> {
            self.destroyed.set(true);
            Ok(())
        }
    }

    struct MockEncoderBackend {
        cfg: Option<AomEncCfg>,
        flags: Option<AomEncFlags>,
        ctrls: Vec<AomEncoderCtrl>,
        packets: VecDeque<AomCxFramePkt>,
        destroyed: Rc<Cell<bool>>,
    }

    impl MockEncoderBackend {
        fn new() -> (Self, Rc<Cell<bool>>) {
            let destroyed = Rc::new(Cell::new(false));
            (
                Self {
                    cfg: None,
                    flags: None,
                    ctrls: Vec::new(),
                    packets: VecDeque::new(),
                    destroyed: Rc::clone(&destroyed),
                },
                destroyed,
            )
        }
    }

    impl AomEncoderBackend for MockEncoderBackend {
        fn version_str(&self) -> &str {
            "mock-3.9.0"
        }

        fn build_config(&self) -> &str {
            "--enable-av1"
        }

        fn default_config(&self) -> AomEncCfg {
            AomEncCfg::default()
        }

        fn init(&mut self, cfg: &AomEncCfg, flags: AomEncFlags) -> Result<(), AomCodecErr> {
            self.cfg = Some(cfg.clone());
            self.flags = Some(flags);
            Ok(())
        }

        fn control(&mut self, ctrl: AomEncoderCtrl) -> Result<(), AomCodecErr> {
            self.ctrls.push(ctrl);
            Ok(())
        }

        fn get_global_headers(&mut self) -> Option<Vec<u8>> {
            // Valid Sequence Header OBU with size field: type=1 (0x0A), size=3, payload=3 bytes.
            Some(vec![0x0A, 0x03, 0x08, 0x00, 0x00])
        }

        fn encode(
            &mut self,
            _img: &AomImage,
            pts_us: i64,
            _duration: u64,
        ) -> Result<(), AomCodecErr> {
            self.packets.push_back(AomCxFramePkt {
                data: vec![0x12, 0x00],
                pts_us,
                is_key: true,
            });
            Ok(())
        }

        fn get_cx_data(&mut self) -> Option<AomCxFramePkt> {
            self.packets.pop_front()
        }

        fn error_detail(&self) -> Option<&str> {
            None
        }

        fn destroy(&mut self) -> Result<(), AomCodecErr> {
            self.destroyed.set(true);
            Ok(())
        }
    }

    #[test]
    fn chroma_table_matches_gbr_and_yuv_formats() {
        let gbr = AomImage {
            fmt: AomImgFmt::I444,
            bit_depth: 8,
            tc: AomTransferCharacteristics::Srgb,
            cp: AomColorPrimaries::Bt709,
            mc: AomMatrixCoefficients::Identity,
            ..AomImage::default()
        };
        assert_eq!(find_vlc_chroma(&gbr), Some(VLC_CODEC_GBR_PLANAR));

        let i444 = AomImage {
            fmt: AomImgFmt::I444,
            bit_depth: 8,
            tc: AomTransferCharacteristics::Bt709,
            cp: AomColorPrimaries::Bt709,
            mc: AomMatrixCoefficients::Bt709,
            ..AomImage::default()
        };
        assert_eq!(find_vlc_chroma(&i444), Some(VLC_CODEC_I444));

        let i420_10 = AomImage {
            fmt: AomImgFmt::I42016,
            bit_depth: 10,
            ..AomImage::default()
        };
        assert_eq!(find_vlc_chroma(&i420_10), Some(VLC_CODEC_I420_10L));

        let unsupported = AomImage {
            fmt: AomImgFmt::I420,
            bit_depth: 10,
            ..AomImage::default()
        };
        assert_eq!(find_vlc_chroma(&unsupported), None);
    }

    #[test]
    fn decoder_correlates_pts_and_colorimetry() {
        let fmt_in = EsFormatVideo {
            codec: VLC_CODEC_AV1,
            width: 4,
            height: 2,
            ..EsFormatVideo::default()
        };
        let (backend, destroyed) = MockDecoderBackend::new();
        let mut dec = AomDecoder::open(fmt_in, backend, 32).unwrap();
        assert_eq!(dec.backend().init_cfg.unwrap().threads, 16);

        let mut frame = VlcFrame::new(vec![0x77, 0x01]);
        frame.pts = vlc_tick_from_ms(40);
        let (status, pics) = dec.decode(Some(&frame));
        assert_eq!(status, DecodeStatus::Success);
        assert_eq!(pics.len(), 1);
        assert!(pics[0].progressive);
        assert_eq!(pics[0].date, vlc_tick_from_ms(40));
        assert_eq!(pics[0].planes[0].pixels, vec![0x77; 8]);
        assert_eq!(dec.fmt_out.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(dec.fmt_out.transfer, VideoTransferFunc::Bt709);
        assert_eq!(dec.fmt_out.space, VideoColorSpace::Bt709);
        assert_eq!(dec.fmt_out.color_range, VideoColorRange::Full);
        assert_eq!(dec.fmt_out.sar_num, 1);
        assert_eq!(dec.fmt_out.sar_den, 1);

        // Corrupted blocks must be dropped immediately.
        let mut bad = VlcFrame::new(vec![0x00]);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        let (status, pics) = dec.decode(Some(&bad));
        assert_eq!(status, DecodeStatus::Success);
        assert!(pics.is_empty());

        dec.close().unwrap();
        assert!(destroyed.get());
    }

    #[test]
    fn decoder_returns_critical_on_unsupported_bitstream() {
        let fmt_in = EsFormatVideo {
            codec: VLC_CODEC_AV1,
            ..EsFormatVideo::default()
        };
        let (mut backend, _destroyed) = MockDecoderBackend::new();
        backend.fail_bitstream = true;
        let mut dec = AomDecoder::open(fmt_in, backend, 4).unwrap();
        let frame = VlcFrame::new(vec![0x01]);
        let (status, pics) = dec.decode(Some(&frame));
        assert_eq!(status, DecodeStatus::Critical);
        assert!(pics.is_empty());
        assert_eq!(dec.errors.len(), 1);
    }

    #[test]
    fn encoder_enforces_realtime_lag_profile_and_outputs_keyframes() {
        let fmt_in = EsFormatVideo {
            codec: VLC_CODEC_I420,
            width: 16,
            height: 16,
            visible_width: 16,
            visible_height: 16,
            frame_rate: 30,
            frame_rate_base: 1,
            ..EsFormatVideo::default()
        };
        let fmt_out = EsFormatVideo {
            codec: VLC_CODEC_AV1,
            ..EsFormatVideo::default()
        };
        let opts = AomEncoderOptions {
            usage: AOM_USAGE_REALTIME,
            lag_in_frames: 19,
            bitdepth: 10,
            row_mt: true,
            ..AomEncoderOptions::default()
        };

        let (backend, destroyed) = MockEncoderBackend::new();
        let mut enc = AomEncoder::open(fmt_in.clone(), fmt_out.clone(), &opts, backend, 8).unwrap();
        assert_eq!(enc.fmt_in.codec, VLC_CODEC_I420_10L);
        assert_eq!(enc.backend().cfg.as_ref().unwrap().g_lag_in_frames, 0);
        assert_eq!(enc.backend().cfg.as_ref().unwrap().g_threads, 4);
        assert!(enc.backend().flags.unwrap().use_highbitdepth);
        assert!(enc.backend().ctrls.contains(&AomEncoderCtrl::SetRowMt(true)));
        assert_eq!(enc.warnings.len(), 1);
        assert!(!enc.fmt_out.extra.is_empty());

        let mut pic = Picture::from_format(&enc.fmt_in);
        pic.date = vlc_tick_from_ms(33);
        let pkts = enc.encode(Some(&pic)).unwrap();
        assert_eq!(pkts.len(), 1);
        assert_eq!(pkts[0].pts, vlc_tick_from_ms(33));
        assert_ne!(pkts[0].flags & BLOCK_FLAG_TYPE_I, 0);

        // Unsupported profile must fail cleanly.
        let bad_opts = AomEncoderOptions {
            profile: 1,
            ..AomEncoderOptions::default()
        };
        let (bad_backend, _) = MockEncoderBackend::new();
        let err = AomEncoder::open(fmt_in, fmt_out, &bad_opts, bad_backend, 4)
            .err()
            .unwrap();
        assert!(matches!(err, VlcError::Unsupported(_)));

        enc.close().unwrap();
        assert!(destroyed.get());
    }
}
