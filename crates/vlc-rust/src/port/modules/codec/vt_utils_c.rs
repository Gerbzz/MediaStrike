//! Pure-Rust port of `videolan/vlc` `modules/codec/vt_utils.c` (and `modules/codec/vt_utils.h`
//! / `modules/packetizer/iso_color_tables.h` dependencies): VideoToolbox / CoreVideo pixel buffer
//! (`CVPixelBuffer`) and video context utilities.
//!
//! Upstream file: `modules/codec/vt_utils.c`
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// CoreVideo / MacTypes 32-bit pixel format identifier (`OSType` / `FourCharCode`).
pub type OsType = u32;

const fn os_type(bytes: [u8; 4]) -> OsType {
    u32::from_be_bytes(bytes)
}

// ============================================================================
// VLC Software & CVPX Chroma FourCC Constants (`include/vlc_fourcc.h`)
// ============================================================================

pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVPP");
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"CV16");
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"CV24");
pub const VLC_CODEC_CVPX_P210: VlcFourcc = VlcFourcc::from_bytes(*b"CV2P");
pub const VLC_CODEC_CVPX_P410: VlcFourcc = VlcFourcc::from_bytes(*b"CV4P");

// ============================================================================
// CoreVideo Pixel Format Types (`CVPixelBuffer.h`)
// ============================================================================

pub const K_CV_PIXEL_FORMAT_TYPE_32_BGRA: OsType = os_type(*b"BGRA");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8: OsType = os_type(*b"2vuy");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR: OsType = os_type(*b"y420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR_FULL_RANGE: OsType = os_type(*b"f420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"420v");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"420f");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"422v");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"422f");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"444v");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"444f");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"x420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"xf20");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"x422");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"xf22");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType = os_type(*b"x444");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType = os_type(*b"xf44");

// ============================================================================
// CoreVideo Dictionary / ImageBuffer Keys & String Constants
// ============================================================================

pub const K_CV_PIXEL_BUFFER_IO_SURFACE_PROPERTIES_KEY: &str = "IOSurfaceProperties";
pub const K_CV_PIXEL_BUFFER_PIXEL_FORMAT_TYPE_KEY: &str = "PixelFormatType";
pub const K_CV_PIXEL_BUFFER_WIDTH_KEY: &str = "Width";
pub const K_CV_PIXEL_BUFFER_HEIGHT_KEY: &str = "Height";
pub const K_CV_PIXEL_BUFFER_BYTES_PER_ROW_ALIGNMENT_KEY: &str = "BytesPerRowAlignment";
pub const K_CV_PIXEL_BUFFER_POOL_MINIMUM_BUFFER_COUNT_KEY: &str = "MinimumBufferCount";
pub const K_CV_PIXEL_BUFFER_POOL_MAXIMUM_BUFFER_AGE_KEY: &str = "MaximumBufferAge";

pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY: &str = "CVImageBufferYCbCrMatrix";
pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_601_4: &str = "ITU_R_601_4";
pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_2020: &str = "ITU_R_2020";
pub const K_CV_IMAGE_BUFFER_YCBCR_MATRIX_SMPTE_240M_1995: &str = "SMPTE_240M_1995";

pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY: &str = "CVImageBufferColorPrimaries";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_2020: &str = "ITU_R_2020";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_SMPTE_C: &str = "SMPTE_C";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213: &str = "EBU_3213";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_P3_D65: &str = "P3_D65";
pub const K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_P22: &str = "P22";

pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY: &str = "CVImageBufferTransferFunction";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_709_2: &str = "ITU_R_709_2";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_240M_1995: &str = "SMPTE_240M_1995";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_USE_GAMMA: &str = "UseGamma";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2020: &str = "ITU_R_2020";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_ST_2084_PQ: &str = "SMPTE_ST_2084_PQ";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2100_HLG: &str = "ITU_R_2100_HLG";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_LINEAR: &str = "Linear";
pub const K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_IEC_SRGB: &str = "IEC_sRGB";

pub const K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY: &str = "CVImageBufferGammaLevel";
pub const K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY: &str = "CVImageBufferCGColorSpace";

// ============================================================================
// Video Format & Color Metadata Types (`include/vlc_es.h`)
// ============================================================================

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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const SMTPE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer functions (`video_transfer_func_t`).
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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video YCbCr color space matrix (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video quantization range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Dolby Vision configuration descriptor (`video_format_t::dovi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DoviConfig {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

/// Video format description (`video_format_t`).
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
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub dovi: DoviConfig,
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
            frame_rate: 0,
            frame_rate_base: 1,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            dovi: DoviConfig::default(),
        }
    }
}

impl VideoFormat {
    pub fn with_chroma(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            ..Self::default()
        }
    }
}

// ============================================================================
// ISO/IEC 23001-8:2016 CICP Color Tables (`modules/packetizer/iso_color_tables.h`)
// ============================================================================

#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Cp {
    Bt709 = 1,
    Unspecified = 2,
    Reserved0 = 3,
    Bt470M = 4,
    Bt470BG = 5,
    Bt601 = 6,
    Smpte240 = 7,
    GenericFilm = 8,
    Bt2020 = 9,
    Xyz = 10,
    Smpte431 = 11,
    Smpte432 = 12,
    Ebu3213 = 22,
}

#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Tc {
    Reserved0 = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Bt470M = 4,
    Bt470BG = 5,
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

#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Iso23001_8Mc {
    Identity = 0,
    Bt709 = 1,
    Unspecified = 2,
    Reserved3 = 3,
    Fcc = 4,
    Bt470BG = 5,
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

const ISO_CP_TABLE: [(Iso23001_8Cp, VideoColorPrimaries); 12] = [
    (Iso23001_8Cp::Bt709, VideoColorPrimaries::Bt709),
    (Iso23001_8Cp::Unspecified, VideoColorPrimaries::Undef),
    (Iso23001_8Cp::Reserved0, VideoColorPrimaries::Undef),
    (Iso23001_8Cp::Bt470M, VideoColorPrimaries::BT470_M),
    (Iso23001_8Cp::Bt470BG, VideoColorPrimaries::BT470_BG),
    (Iso23001_8Cp::Bt601, VideoColorPrimaries::SMTPE_170),
    (Iso23001_8Cp::Smpte240, VideoColorPrimaries::SMTPE_240),
    (Iso23001_8Cp::GenericFilm, VideoColorPrimaries::Undef),
    (Iso23001_8Cp::Bt2020, VideoColorPrimaries::Bt2020),
    (Iso23001_8Cp::Xyz, VideoColorPrimaries::Undef),
    (Iso23001_8Cp::Smpte431, VideoColorPrimaries::Undef),
    (Iso23001_8Cp::Smpte432, VideoColorPrimaries::DciP3),
];

const ISO_TC_TABLE: [(Iso23001_8Tc, VideoTransferFunc); 18] = [
    (Iso23001_8Tc::Bt709, VideoTransferFunc::Bt709),
    (Iso23001_8Tc::Unspecified, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Reserved3, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Bt470M, VideoTransferFunc::Bt470M),
    (Iso23001_8Tc::Bt470BG, VideoTransferFunc::Bt470Bg),
    (Iso23001_8Tc::Bt601, VideoTransferFunc::Bt709),
    (Iso23001_8Tc::Smpte240, VideoTransferFunc::Smpte240),
    (Iso23001_8Tc::Linear, VideoTransferFunc::Linear),
    (Iso23001_8Tc::Log100, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Log100Sqrt10, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Iec61966, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Bt1361, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Srgb, VideoTransferFunc::Srgb),
    (Iso23001_8Tc::Bt2020_10Bit, VideoTransferFunc::BT2020),
    (Iso23001_8Tc::Bt2020_12Bit, VideoTransferFunc::BT2020),
    (Iso23001_8Tc::Smpte2084, VideoTransferFunc::SmpteSt2084),
    (Iso23001_8Tc::Smpte428, VideoTransferFunc::Undef),
    (Iso23001_8Tc::Hlg, VideoTransferFunc::Hlg),
];

const ISO_MC_TABLE: [(Iso23001_8Mc, VideoColorSpace); 14] = [
    (Iso23001_8Mc::Bt709, VideoColorSpace::Bt709),
    (Iso23001_8Mc::Unspecified, VideoColorSpace::Undef),
    (Iso23001_8Mc::Reserved3, VideoColorSpace::Undef),
    (Iso23001_8Mc::Fcc, VideoColorSpace::Undef),
    (Iso23001_8Mc::Bt470BG, VideoColorSpace::Bt601),
    (Iso23001_8Mc::Bt601, VideoColorSpace::Bt601),
    (Iso23001_8Mc::Smpte240, VideoColorSpace::Undef),
    (Iso23001_8Mc::SmpteYcgco, VideoColorSpace::Undef),
    (Iso23001_8Mc::Bt2020Ncl, VideoColorSpace::Bt2020),
    (Iso23001_8Mc::Bt2020Cl, VideoColorSpace::Bt2020),
    (Iso23001_8Mc::Smpte2085, VideoColorSpace::Undef),
    (Iso23001_8Mc::ChromatNcl, VideoColorSpace::Undef),
    (Iso23001_8Mc::ChromatCl, VideoColorSpace::Undef),
    (Iso23001_8Mc::Ictcp, VideoColorSpace::Undef),
];

pub fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> Iso23001_8Cp {
    for &(cp, prim) in &ISO_CP_TABLE {
        if prim == v {
            return cp;
        }
    }
    Iso23001_8Cp::Unspecified
}

pub fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> Iso23001_8Tc {
    for &(tc, xfer) in &ISO_TC_TABLE {
        if xfer == v {
            return tc;
        }
    }
    Iso23001_8Tc::Unspecified
}

pub fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> Iso23001_8Mc {
    for &(mc, space) in &ISO_MC_TABLE {
        if space == v {
            return mc;
        }
    }
    Iso23001_8Mc::Unspecified
}

pub fn cv_ycbcr_matrix_get_string_for_integer_code_point(mc: Iso23001_8Mc) -> Option<&'static str> {
    match mc {
        Iso23001_8Mc::Bt709 => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_709_2),
        Iso23001_8Mc::Bt470BG | Iso23001_8Mc::Bt601 => {
            Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_601_4)
        }
        Iso23001_8Mc::Smpte240 => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_SMPTE_240M_1995),
        Iso23001_8Mc::Bt2020Ncl => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_2020),
        _ => None,
    }
}

pub fn cv_color_primaries_get_string_for_integer_code_point(
    cp: Iso23001_8Cp,
) -> Option<&'static str> {
    match cp {
        Iso23001_8Cp::Bt709 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_709_2),
        Iso23001_8Cp::Bt470M => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_P22),
        Iso23001_8Cp::Bt470BG => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213),
        Iso23001_8Cp::Bt601 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_SMPTE_C),
        Iso23001_8Cp::Bt2020 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_2020),
        Iso23001_8Cp::Smpte432 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_P3_D65),
        Iso23001_8Cp::Ebu3213 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213),
        _ => None,
    }
}

pub fn cv_transfer_function_get_string_for_integer_code_point(
    tc: Iso23001_8Tc,
) -> Option<&'static str> {
    match tc {
        Iso23001_8Tc::Bt709 | Iso23001_8Tc::Bt601 => {
            Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_709_2)
        }
        Iso23001_8Tc::Smpte240 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_240M_1995),
        Iso23001_8Tc::Linear => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_LINEAR),
        Iso23001_8Tc::Srgb => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_IEC_SRGB),
        Iso23001_8Tc::Bt2020_10Bit | Iso23001_8Tc::Bt2020_12Bit => {
            Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2020)
        }
        Iso23001_8Tc::Smpte2084 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_ST_2084_PQ),
        Iso23001_8Tc::Hlg => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2100_HLG),
        _ => None,
    }
}

// ============================================================================
// CoreFoundation Dictionary & ColorSpace Abstractions
// ============================================================================

/// Color space derived from `CVBuffer` image attachments (`CGColorSpaceRef`).
#[derive(Debug, Clone, PartialEq)]
pub struct CgColorSpace {
    pub primaries: Option<String>,
    pub transfer: Option<String>,
    pub ycbcr_matrix: Option<String>,
    pub gamma: Option<f32>,
}

/// CoreFoundation-compatible value stored in `CfMutableDict` or `CVBuffer` attachments.
#[derive(Debug, Clone, PartialEq)]
pub enum CfValue {
    Int32(i32),
    Float32(f32),
    String(String),
    Data(Vec<u8>),
    Dict(CfMutableDict),
    ColorSpace(CgColorSpace),
}

/// Mutable dictionary mirroring `CFMutableDictionaryRef`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CfMutableDict {
    entries: HashMap<String, CfValue>,
}

impl CfMutableDict {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(capacity),
        }
    }

    pub fn set(&mut self, key: impl Into<String>, value: CfValue) {
        self.entries.insert(key.into(), value);
    }

    pub fn get(&self, key: &str) -> Option<&CfValue> {
        self.entries.get(key)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `cfdict_create`: Create a mutable CoreFoundation-style dictionary with `capacity`.
pub fn cfdict_create(capacity: usize) -> CfMutableDict {
    CfMutableDict::with_capacity(capacity)
}

/// `cfdict_set_int32`: Store a 32-bit signed integer under `key`.
pub fn cfdict_set_int32(dict: &mut CfMutableDict, key: &str, value: i32) {
    dict.set(key, CfValue::Int32(value));
}

/// `cfdict_set_dovi_config`: Serialize the 24-byte Dolby Vision configuration record
/// (`dvcC` for profiles <= 7, `dvvC` for profiles > 7) into `dict`.
pub fn cfdict_set_dovi_config(dict: &mut CfMutableDict, fmt: &VideoFormat) -> bool {
    let mut record = [0u8; 24];
    record[0] = fmt.dovi.version_major;
    record[1] = fmt.dovi.version_minor;
    record[2] = ((fmt.dovi.profile & 0x7f) << 1) | ((fmt.dovi.level >> 5) & 0x01);
    record[3] = ((fmt.dovi.level & 0x1f) << 3)
        | (u8::from(fmt.dovi.rpu_present) << 2)
        | (u8::from(fmt.dovi.el_present) << 1)
        | u8::from(fmt.dovi.bl_present);
    record[4] = ((fmt.dovi.bl_signal_compatibility_id & 0x0f) << 4)
        | ((fmt.dovi.md_compression & 0x03) << 2);

    let key = if fmt.dovi.profile > 7 { "dvvC" } else { "dvcC" };
    dict.set(key, CfValue::Data(record.to_vec()));
    true
}

// ============================================================================
// CVPixelBuffer, Attachments, Locking & Pooling
// ============================================================================

/// Attachment propagation mode (`CVAttachmentMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CvAttachmentMode {
    ShouldNotPropagate,
    ShouldPropagate,
}

/// Lock flags for `CVPixelBufferLockBaseAddress` / `CVPixelBufferUnlockBaseAddress`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CvPixelBufferLockFlags {
    None,
    ReadOnly,
}

/// Backing storage for one plane of a `CvPixelBuffer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvPlane {
    pub width: usize,
    pub height: usize,
    pub bytes_per_row: usize,
    pub data: Vec<u8>,
}

#[derive(Debug, Default)]
struct CvPixelBufferLockState {
    read_only_locks: usize,
    read_write_locked: bool,
}

#[derive(Debug)]
struct CvPixelBufferInner {
    pixel_format: OsType,
    width: usize,
    height: usize,
    bytes_per_row_alignment: usize,
    planes: Vec<CvPlane>,
    attachments: HashMap<String, (CfValue, CvAttachmentMode)>,
    lock_state: CvPixelBufferLockState,
}

/// Safe pure-Rust representation of CoreVideo's `CVPixelBufferRef`.
#[derive(Debug)]
pub struct CvPixelBuffer {
    inner: Mutex<CvPixelBufferInner>,
}

fn align_up(value: usize, alignment: usize) -> usize {
    if alignment <= 1 {
        return value;
    }
    let rem = value % alignment;
    if rem == 0 {
        value
    } else {
        value.saturating_add(alignment - rem)
    }
}

fn build_planes_for_format(
    pixel_format: OsType,
    width: usize,
    height: usize,
    alignment: usize,
) -> Vec<CvPlane> {
    let aligned = |row_bytes: usize| align_up(row_bytes.max(1), alignment.max(1));
    match pixel_format {
        K_CV_PIXEL_FORMAT_TYPE_32_BGRA => {
            let bpr = aligned(width.saturating_mul(4));
            vec![CvPlane {
                width,
                height,
                bytes_per_row: bpr,
                data: vec![0u8; bpr.saturating_mul(height)],
            }]
        }
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8 => {
            let bpr = aligned(width.saturating_mul(2));
            vec![CvPlane {
                width,
                height,
                bytes_per_row: bpr,
                data: vec![0u8; bpr.saturating_mul(height)],
            }]
        }
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width);
            let uv_w = width.div_ceil(2);
            let uv_h = height.div_ceil(2);
            let uv_bpr = aligned(uv_w);
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width: uv_w,
                    height: uv_h,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(uv_h)],
                },
                CvPlane {
                    width: uv_w,
                    height: uv_h,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(uv_h)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width);
            let uv_w = width.div_ceil(2);
            let uv_h = height.div_ceil(2);
            let uv_bpr = aligned(uv_w.saturating_mul(2));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width: uv_w,
                    height: uv_h,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(uv_h)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width.saturating_mul(2));
            let uv_w = width.div_ceil(2);
            let uv_h = height.div_ceil(2);
            let uv_bpr = aligned(uv_w.saturating_mul(4));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width: uv_w,
                    height: uv_h,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(uv_h)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width);
            let uv_w = width.div_ceil(2);
            let uv_bpr = aligned(uv_w.saturating_mul(2));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width: uv_w,
                    height,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(height)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width.saturating_mul(2));
            let uv_w = width.div_ceil(2);
            let uv_bpr = aligned(uv_w.saturating_mul(4));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width: uv_w,
                    height,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(height)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width);
            let uv_bpr = aligned(width.saturating_mul(2));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width,
                    height,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(height)],
                },
            ]
        }
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
        | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
            let y_bpr = aligned(width.saturating_mul(2));
            let uv_bpr = aligned(width.saturating_mul(4));
            vec![
                CvPlane {
                    width,
                    height,
                    bytes_per_row: y_bpr,
                    data: vec![0u8; y_bpr.saturating_mul(height)],
                },
                CvPlane {
                    width,
                    height,
                    bytes_per_row: uv_bpr,
                    data: vec![0u8; uv_bpr.saturating_mul(height)],
                },
            ]
        }
        _ => vec![],
    }
}

impl CvPixelBuffer {
    pub fn new(
        pixel_format: OsType,
        width: usize,
        height: usize,
        bytes_per_row_alignment: usize,
    ) -> VlcResult<Arc<Self>> {
        let planes = build_planes_for_format(pixel_format, width, height, bytes_per_row_alignment);
        if planes.is_empty() {
            return Err(VlcError::Unsupported(format!(
                "unsupported CVPixelBuffer format: 0x{pixel_format:08x}"
            )));
        }
        Ok(Arc::new(Self {
            inner: Mutex::new(CvPixelBufferInner {
                pixel_format,
                width,
                height,
                bytes_per_row_alignment,
                planes,
                attachments: HashMap::new(),
                lock_state: CvPixelBufferLockState::default(),
            }),
        }))
    }

    pub fn pixel_format(&self) -> OsType {
        self.inner.lock().expect("cvpx mutex poisoned").pixel_format
    }

    pub fn width(&self) -> usize {
        self.inner.lock().expect("cvpx mutex poisoned").width
    }

    pub fn height(&self) -> usize {
        self.inner.lock().expect("cvpx mutex poisoned").height
    }

    pub fn bytes_per_row_alignment(&self) -> usize {
        self.inner
            .lock()
            .expect("cvpx mutex poisoned")
            .bytes_per_row_alignment
    }

    /// CoreVideo `CVPixelBufferGetPlaneCount`: returns `0` for chunky/non-planar buffers,
    /// or the number of planes (`2` or `3`) for planar/bi-planar buffers.
    pub fn plane_count(&self) -> usize {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        if guard.planes.len() <= 1 {
            0
        } else {
            guard.planes.len()
        }
    }

    pub fn bytes_per_row(&self) -> usize {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.planes.first().map_or(0, |p| p.bytes_per_row)
    }

    pub fn height_of_plane(&self, plane: usize) -> usize {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.planes.get(plane).map_or(0, |p| p.height)
    }

    pub fn bytes_per_row_of_plane(&self, plane: usize) -> usize {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.planes.get(plane).map_or(0, |p| p.bytes_per_row)
    }

    pub fn lock_base_address(&self, flags: CvPixelBufferLockFlags) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("cvpx mutex poisoned");
        match flags {
            CvPixelBufferLockFlags::ReadOnly => {
                if guard.lock_state.read_write_locked {
                    return Err(VlcError::InvalidArg(
                        "CVPixelBuffer already read-write locked".to_string(),
                    ));
                }
                guard.lock_state.read_only_locks += 1;
            }
            CvPixelBufferLockFlags::None => {
                if guard.lock_state.read_write_locked || guard.lock_state.read_only_locks > 0 {
                    return Err(VlcError::InvalidArg(
                        "CVPixelBuffer already locked".to_string(),
                    ));
                }
                guard.lock_state.read_write_locked = true;
            }
        }
        Ok(())
    }

    pub fn unlock_base_address(&self, flags: CvPixelBufferLockFlags) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("cvpx mutex poisoned");
        match flags {
            CvPixelBufferLockFlags::ReadOnly => {
                if guard.lock_state.read_only_locks == 0 {
                    return Err(VlcError::InvalidArg(
                        "CVPixelBuffer is not read-only locked".to_string(),
                    ));
                }
                guard.lock_state.read_only_locks -= 1;
            }
            CvPixelBufferLockFlags::None => {
                if !guard.lock_state.read_write_locked {
                    return Err(VlcError::InvalidArg(
                        "CVPixelBuffer is not read-write locked".to_string(),
                    ));
                }
                guard.lock_state.read_write_locked = false;
            }
        }
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.lock_state.read_write_locked || guard.lock_state.read_only_locks > 0
    }

    pub fn snapshot_planes(&self) -> Vec<CvPlane> {
        self.inner.lock().expect("cvpx mutex poisoned").planes.clone()
    }

    pub fn write_plane_bytes(&self, plane: usize, offset: usize, src: &[u8]) -> VlcResult<()> {
        let mut guard = self.inner.lock().expect("cvpx mutex poisoned");
        let p = guard
            .planes
            .get_mut(plane)
            .ok_or_else(|| VlcError::InvalidArg(format!("plane index {plane} out of range")))?;
        let end = offset
            .checked_add(src.len())
            .ok_or_else(|| VlcError::InvalidArg("plane write overflow".to_string()))?;
        if end > p.data.len() {
            return Err(VlcError::InvalidArg(
                "plane write exceeds buffer length".to_string(),
            ));
        }
        p.data[offset..end].copy_from_slice(src);
        Ok(())
    }

    pub fn set_attachment(&self, key: &str, value: CfValue, mode: CvAttachmentMode) {
        let mut guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard
            .attachments
            .insert(key.to_string(), (value, mode));
    }

    pub fn get_attachment(&self, key: &str) -> Option<(CfValue, CvAttachmentMode)> {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.attachments.get(key).cloned()
    }

    pub fn has_attachment(&self, key: &str) -> bool {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        guard.attachments.contains_key(key)
    }

    pub fn copy_attachments(&self, mode: CvAttachmentMode) -> CfMutableDict {
        let guard = self.inner.lock().expect("cvpx mutex poisoned");
        let mut dict = cfdict_create(guard.attachments.len());
        for (k, (v, m)) in &guard.attachments {
            if *m == mode {
                dict.set(k.clone(), v.clone());
            }
        }
        dict
    }
}

/// CoreVideo pixel buffer pool (`CVPixelBufferPoolRef`).
#[derive(Debug)]
pub struct CvPixelBufferPool {
    pub pool_attributes: CfMutableDict,
    pub pixel_buffer_attributes: CfMutableDict,
    pixel_format: OsType,
    width: usize,
    height: usize,
    alignment: usize,
    preallocated: Mutex<Vec<Arc<CvPixelBuffer>>>,
}

impl CvPixelBufferPool {
    pub fn pixel_format(&self) -> OsType {
        self.pixel_format
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn available_count(&self) -> usize {
        self.preallocated.lock().expect("pool mutex poisoned").len()
    }
}

// ============================================================================
// Video Context & Picture Context (`vlc_video_context` / `picture_t`)
// ============================================================================

/// Decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Default)]
pub struct VlcDecoderDevice {
    pub name: String,
}

/// CVPX video context subtype (`enum cvpx_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CvpxVideoContextType {
    Default,
    VideoToolbox,
    CiFilters,
}

/// Video context backend category (`VLC_VIDEO_CONTEXT_CVPX`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextKind {
    Cvpx,
}

type DestroyPrivateFn = Box<dyn FnOnce(&mut Box<dyn Any + Send + Sync>) + Send + Sync>;

struct CvpxVideoContextInner {
    ctx_type: CvpxVideoContextType,
    private: Box<dyn Any + Send + Sync>,
    destroy_fn: Option<DestroyPrivateFn>,
}

impl Drop for CvpxVideoContextInner {
    fn drop(&mut self) {
        if let Some(destroy) = self.destroy_fn.take() {
            destroy(&mut self.private);
        }
    }
}

/// VLC video context (`vlc_video_context`) carrying typed CVPX private state.
pub struct VlcVideoContext {
    pub device: Option<Arc<VlcDecoderDevice>>,
    pub kind: VlcVideoContextKind,
    inner: CvpxVideoContextInner,
}

/// `vlc_video_context_CreateCVPX`: create a CVPX video context for a specific subtype
/// (`Default`, `VideoToolbox`, `CiFilters`) with typed private state and optional destroy hook.
pub fn vlc_video_context_create_cvpx<T: Any + Send + Sync>(
    device: Option<Arc<VlcDecoderDevice>>,
    ctx_type: CvpxVideoContextType,
    private_data: T,
    on_destroy: Option<Box<dyn FnOnce(&mut T) + Send + Sync>>,
) -> Arc<VlcVideoContext> {
    let boxed_priv: Box<dyn Any + Send + Sync> = Box::new(private_data);
    let destroy_fn: Option<DestroyPrivateFn> = on_destroy.map(|cb| {
        let wrapper: DestroyPrivateFn = Box::new(move |any_box: &mut Box<dyn Any + Send + Sync>| {
            if let Some(typed) = any_box.downcast_mut::<T>() {
                cb(typed);
            }
        });
        wrapper
    });

    Arc::new(VlcVideoContext {
        device,
        kind: VlcVideoContextKind::Cvpx,
        inner: CvpxVideoContextInner {
            ctx_type,
            private: boxed_priv,
            destroy_fn,
        },
    })
}

/// `vlc_video_context_GetCVPXPrivate`: retrieve typed private state if `vctx` matches `ctx_type`.
pub fn vlc_video_context_get_cvpx_private<T: 'static>(
    vctx: &VlcVideoContext,
    ctx_type: CvpxVideoContextType,
) -> Option<&T> {
    if vctx.kind == VlcVideoContextKind::Cvpx && vctx.inner.ctx_type == ctx_type {
        vctx.inner.private.downcast_ref::<T>()
    } else {
        None
    }
}

/// Picture plane view (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
}

type OnReleasedCallback = Arc<dyn Fn(Option<&VlcVideoContext>, u32) + Send + Sync>;

struct CvpxPicCtxInner {
    cvpx: Arc<CvPixelBuffer>,
    nb_fields: u32,
    rc: AtomicUsize,
    vctx: Option<Arc<VlcVideoContext>>,
    on_released_cb: Option<OnReleasedCallback>,
    mapped_lock: Option<CvPixelBufferLockFlags>,
}

impl Drop for CvpxPicCtxInner {
    fn drop(&mut self) {
        if let Some(lock_flags) = self.mapped_lock.take() {
            let _ = self.cvpx.unlock_base_address(lock_flags);
        }
        if let Some(cb) = self.on_released_cb.take() {
            cb(self.vctx.as_deref(), self.nb_fields);
        }
    }
}

/// Picture context (`struct cvpxpic_ctx` / `picture_context_t`) attached to a `Picture`.
#[derive(Clone)]
pub struct CvpxPictureContext {
    inner: Arc<CvpxPicCtxInner>,
}

impl CvpxPictureContext {
    /// Mirrors `cvpxpic_copy_cb`: increments internal reference count and holds `vctx`.
    pub fn copy_context(&self) -> Self {
        self.inner.rc.fetch_add(1, Ordering::Relaxed);
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    pub fn ref_count(&self) -> usize {
        self.inner.rc.load(Ordering::Relaxed)
    }

    pub fn video_context(&self) -> Option<&Arc<VlcVideoContext>> {
        self.inner.vctx.as_ref()
    }
}

/// VLC video picture (`picture_t`).
#[derive(Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub nb_fields: u32,
    pub force: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub context: Option<CvpxPictureContext>,
}

impl Picture {
    pub fn new_from_format(format: VideoFormat) -> Self {
        Self {
            format,
            planes: Vec::new(),
            date: VLC_TICK_INVALID,
            nb_fields: 2,
            force: false,
            progressive: false,
            top_field_first: false,
            context: None,
        }
    }

    /// Mirrors `picture_CopyProperties`.
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.nb_fields = src.nb_fields;
        self.force = src.force;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
    }
}

fn cvpxpic_attach_common(
    pic: &mut Picture,
    cvpx: Arc<CvPixelBuffer>,
    vctx: Option<Arc<VlcVideoContext>>,
    on_released_cb: Option<OnReleasedCallback>,
    mapped_lock: Option<CvPixelBufferLockFlags>,
) {
    let ctx = CvpxPictureContext {
        inner: Arc::new(CvpxPicCtxInner {
            cvpx,
            nb_fields: pic.nb_fields,
            rc: AtomicUsize::new(1),
            vctx,
            on_released_cb,
            mapped_lock,
        }),
    };
    pic.context = Some(ctx);
}

/// `cvpxpic_attach`: attach a `CvPixelBuffer` to `pic`.
///
/// The `CvPixelBuffer` reference is released when `pic` (and any copied contexts) are dropped.
pub fn cvpxpic_attach(
    pic: &mut Picture,
    cvpx: Arc<CvPixelBuffer>,
    vctx: Option<Arc<VlcVideoContext>>,
    on_released_cb: Option<OnReleasedCallback>,
) -> VlcResult<()> {
    cvpxpic_attach_common(pic, cvpx, vctx, on_released_cb, None);
    Ok(())
}

/// `cvpxpic_get_ref`: retrieve the `CvPixelBuffer` attached to `pic`.
pub fn cvpxpic_get_ref(pic: &Picture) -> VlcResult<Arc<CvPixelBuffer>> {
    pic.context
        .as_ref()
        .map(|ctx| Arc::clone(&ctx.inner.cvpx))
        .ok_or_else(|| VlcError::InvalidArg("picture has no CVPX context".to_string()))
}

/// `cvpxpic_create_mapped`: lock `cvpx` and create a software-mapped `Picture` matching `fmt`.
///
/// Supported chromas: `BGRA`, `UYVY` (0 planes in CoreVideo, 1 plane in `Picture`),
/// `NV12`, `P010`, `NV16`, `NV24`, `P210`, `P410` (2 planes), `I420` (3 planes).
pub fn cvpxpic_create_mapped(
    fmt: &VideoFormat,
    cvpx: Arc<CvPixelBuffer>,
    vctx: Option<Arc<VlcVideoContext>>,
    readonly: bool,
) -> VlcResult<Picture> {
    let planes_count: usize = if fmt.chroma == VLC_CODEC_BGRA || fmt.chroma == VLC_CODEC_UYVY {
        0
    } else if fmt.chroma == VLC_CODEC_NV12
        || fmt.chroma == VLC_CODEC_P010
        || fmt.chroma == VLC_CODEC_NV16
        || fmt.chroma == VLC_CODEC_NV24
        || fmt.chroma == VLC_CODEC_P210
        || fmt.chroma == VLC_CODEC_P410
    {
        2
    } else if fmt.chroma == VLC_CODEC_I420 {
        3
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported mapped chroma {}",
            fmt.chroma
        )));
    };

    if cvpx.plane_count() != planes_count {
        return Err(VlcError::InvalidArg(format!(
            "CVPixelBuffer plane count {} does not match expected {}",
            cvpx.plane_count(),
            planes_count
        )));
    }

    let lock = if readonly {
        CvPixelBufferLockFlags::ReadOnly
    } else {
        CvPixelBufferLockFlags::None
    };
    cvpx.lock_base_address(lock)?;

    let mut pic = Picture::new_from_format(fmt.clone());
    let cv_planes = cvpx.snapshot_planes();
    if planes_count == 0 {
        let p0 = cv_planes
            .first()
            .ok_or_else(|| VlcError::Generic("missing base plane".to_string()))?;
        pic.planes.push(PicturePlane {
            pixels: p0.data.clone(),
            lines: p0.height,
            pitch: p0.bytes_per_row,
        });
    } else {
        for p in cv_planes.iter().take(planes_count) {
            pic.planes.push(PicturePlane {
                pixels: p.data.clone(),
                lines: p.height,
                pitch: p.bytes_per_row,
            });
        }
    }

    cvpxpic_attach_common(&mut pic, cvpx, vctx, None, Some(lock));
    Ok(pic)
}

/// `cvpxpic_unmap`: convert a mapped picture created by `cvpxpic_create_mapped` into an
/// unmapped hardware picture with a `VLC_CODEC_CVPX_*` chroma, copying properties and
/// releasing the mapped lock when `mapped_pic` is consumed.
pub fn cvpxpic_unmap(mapped_pic: Picture) -> VlcResult<Picture> {
    let mut fmt = mapped_pic.format.clone();
    fmt.chroma = if fmt.chroma == VLC_CODEC_UYVY {
        VLC_CODEC_CVPX_UYVY
    } else if fmt.chroma == VLC_CODEC_NV12 {
        VLC_CODEC_CVPX_NV12
    } else if fmt.chroma == VLC_CODEC_P010 {
        VLC_CODEC_CVPX_P010
    } else if fmt.chroma == VLC_CODEC_I420 {
        VLC_CODEC_CVPX_I420
    } else if fmt.chroma == VLC_CODEC_BGRA {
        VLC_CODEC_CVPX_BGRA
    } else {
        return Err(VlcError::Unsupported(format!(
            "invalid mapped_pic chroma {}",
            fmt.chroma
        )));
    };

    let cvpx = cvpxpic_get_ref(&mapped_pic)?;
    let mut hw_pic = Picture::new_from_format(fmt);
    cvpxpic_attach(&mut hw_pic, cvpx, None, None)?;
    hw_pic.copy_properties(&mapped_pic);
    drop(mapped_pic);
    Ok(hw_pic)
}

// ============================================================================
// Chroma & Pool Utilities
// ============================================================================

/// `cvpx_map_vlc_chroma_to_cv_pixel_format`: map a `VLC_CODEC_CVPX_*` chroma to a
/// CoreVideo `OSType` pixel format, or `0` if unsupported.
pub fn cvpx_map_vlc_chroma_to_cv_pixel_format(chroma: VlcFourcc) -> OsType {
    if chroma == VLC_CODEC_CVPX_UYVY {
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8
    } else if chroma == VLC_CODEC_CVPX_NV12 {
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
    } else if chroma == VLC_CODEC_CVPX_I420 {
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR
    } else if chroma == VLC_CODEC_CVPX_BGRA {
        K_CV_PIXEL_FORMAT_TYPE_32_BGRA
    } else if chroma == VLC_CODEC_CVPX_P010 {
        K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
    } else if chroma == VLC_CODEC_CVPX_NV16 {
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
    } else if chroma == VLC_CODEC_CVPX_NV24 {
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
    } else if chroma == VLC_CODEC_CVPX_P210 {
        K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
    } else if chroma == VLC_CODEC_CVPX_P410 {
        K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
    } else {
        0
    }
}

/// `cvpxpool_create`: create a `CvPixelBufferPool` configured for `fmt` and pre-warmed
/// with `count` pixel buffers.
pub fn cvpxpool_create(fmt: &VideoFormat, count: usize) -> VlcResult<Arc<CvPixelBufferPool>> {
    let mut cvpx_format = cvpx_map_vlc_chroma_to_cv_pixel_format(fmt.chroma);
    if cvpx_format == 0 {
        return Err(VlcError::Unsupported(format!(
            "unsupported CVPX chroma {}",
            fmt.chroma
        )));
    }

    if fmt.color_range == VideoColorRange::Full {
        cvpx_format = match cvpx_format {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR => {
                K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_FULL_RANGE
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE => {
                K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_FULL_RANGE
            }
            other => other,
        };
    }

    let mut cvpx_attrs = cfdict_create(5);
    let io_dict = cfdict_create(0);
    cvpx_attrs.set(
        K_CV_PIXEL_BUFFER_IO_SURFACE_PROPERTIES_KEY,
        CfValue::Dict(io_dict),
    );
    cfdict_set_int32(
        &mut cvpx_attrs,
        K_CV_PIXEL_BUFFER_PIXEL_FORMAT_TYPE_KEY,
        cvpx_format as i32,
    );
    cfdict_set_int32(
        &mut cvpx_attrs,
        K_CV_PIXEL_BUFFER_WIDTH_KEY,
        fmt.visible_width as i32,
    );
    cfdict_set_int32(
        &mut cvpx_attrs,
        K_CV_PIXEL_BUFFER_HEIGHT_KEY,
        fmt.visible_height as i32,
    );
    cfdict_set_int32(&mut cvpx_attrs, K_CV_PIXEL_BUFFER_BYTES_PER_ROW_ALIGNMENT_KEY, 16);

    let mut pool_dict = cfdict_create(2);
    cfdict_set_int32(
        &mut pool_dict,
        K_CV_PIXEL_BUFFER_POOL_MINIMUM_BUFFER_COUNT_KEY,
        count as i32,
    );
    cfdict_set_int32(&mut pool_dict, K_CV_PIXEL_BUFFER_POOL_MAXIMUM_BUFFER_AGE_KEY, 0);

    let width = fmt.visible_width as usize;
    let height = fmt.visible_height as usize;
    let mut buffers = Vec::with_capacity(count);
    for _ in 0..count {
        buffers.push(CvPixelBuffer::new(cvpx_format, width, height, 16)?);
    }

    Ok(Arc::new(CvPixelBufferPool {
        pool_attributes: pool_dict,
        pixel_buffer_attributes: cvpx_attrs,
        pixel_format: cvpx_format,
        width,
        height,
        alignment: 16,
        preallocated: Mutex::new(buffers),
    }))
}

/// `cvpxpool_new_cvpx`: obtain a `CvPixelBuffer` from `pool` (reusing a preallocated buffer
/// when available, or allocating a new one matching the pool attributes).
pub fn cvpxpool_new_cvpx(pool: &CvPixelBufferPool) -> VlcResult<Arc<CvPixelBuffer>> {
    if let Some(buf) = pool
        .preallocated
        .lock()
        .expect("pool mutex poisoned")
        .pop()
    {
        return Ok(buf);
    }
    CvPixelBuffer::new(pool.pixel_format, pool.width, pool.height, pool.alignment)
}

// ============================================================================
// Color Space & Attachment Mapping
// ============================================================================

/// `cvpx_map_YCbCrMatrix_from_vcs`: map `VideoColorSpace` to CoreVideo YCbCr matrix key.
pub fn cvpx_map_ycbcr_matrix_from_vcs(color_space: VideoColorSpace) -> Option<&'static str> {
    match color_space {
        VideoColorSpace::Bt601 => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_601_4),
        VideoColorSpace::Bt2020 => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_2020),
        VideoColorSpace::Bt709 => Some(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_ITU_R_709_2),
        VideoColorSpace::Undef => None,
    }
}

/// `cvpx_map_ColorPrimaries_from_vcp`: map `VideoColorPrimaries` to CoreVideo primaries key.
pub fn cvpx_map_color_primaries_from_vcp(
    color_primaries: VideoColorPrimaries,
) -> Option<&'static str> {
    match color_primaries {
        VideoColorPrimaries::Bt2020 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_2020),
        VideoColorPrimaries::Bt709 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_ITU_R_709_2),
        VideoColorPrimaries::Bt601_525 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_SMPTE_C),
        VideoColorPrimaries::Bt601_625 => Some(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_EBU_3213),
        VideoColorPrimaries::Undef => None,
        other => {
            let cp_cicp = vlc_primaries_to_iso_23001_8_cp(other);
            cv_color_primaries_get_string_for_integer_code_point(cp_cicp)
        }
    }
}

/// `cvpx_map_TransferFunction_from_vtf`: map `VideoTransferFunc` to CoreVideo transfer key.
pub fn cvpx_map_transfer_function_from_vtf(
    transfer_func: VideoTransferFunc,
) -> Option<&'static str> {
    match transfer_func {
        VideoTransferFunc::SmpteSt2084 => {
            Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_ST_2084_PQ)
        }
        VideoTransferFunc::Bt709 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_709_2),
        VideoTransferFunc::Smpte240 => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_SMPTE_240M_1995),
        VideoTransferFunc::Hlg => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_ITU_R_2100_HLG),
        VideoTransferFunc::Linear => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_LINEAR),
        VideoTransferFunc::Srgb => Some(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_USE_GAMMA),
        VideoTransferFunc::Undef => None,
        other => {
            let tc_cicp = vlc_xfer_to_iso_23001_8_tc(other);
            cv_transfer_function_get_string_for_integer_code_point(tc_cicp)
        }
    }
}

/// `cvpx_has_attachment`: check if `pixel_buffer` has an attachment for `key`.
pub fn cvpx_has_attachment(pixel_buffer: &CvPixelBuffer, key: &str) -> bool {
    pixel_buffer.has_attachment(key)
}

fn cv_image_buffer_create_color_space_from_attachments(
    attachments: &CfMutableDict,
) -> Option<CgColorSpace> {
    let primaries = match attachments.get(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY) {
        Some(CfValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let transfer = match attachments.get(K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY) {
        Some(CfValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let ycbcr_matrix = match attachments.get(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY) {
        Some(CfValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let gamma = match attachments.get(K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY) {
        Some(CfValue::Float32(g)) => Some(*g),
        _ => None,
    };

    if primaries.is_none() && transfer.is_none() && ycbcr_matrix.is_none() && gamma.is_none() {
        return None;
    }

    Some(CgColorSpace {
        primaries,
        transfer,
        ycbcr_matrix,
        gamma,
    })
}

fn cvpx_attach_color_space(cvpx: &CvPixelBuffer) {
    let attachments = cvpx.copy_attachments(CvAttachmentMode::ShouldPropagate);
    if attachments.is_empty() {
        return;
    }
    if let Some(space) = cv_image_buffer_create_color_space_from_attachments(&attachments) {
        cvpx.set_attachment(
            K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY,
            CfValue::ColorSpace(space),
            CvAttachmentMode::ShouldPropagate,
        );
    }
}

/// `cvpx_attach_mapped_color_properties`: attach YCbCr matrix, color primaries,
/// transfer function, gamma level (2.2 for sRGB), and derived `CGColorSpace` to `cvpx`
/// without overwriting pre-existing attachments.
pub fn cvpx_attach_mapped_color_properties(cvpx: &CvPixelBuffer, fmt: &VideoFormat) {
    if !cvpx_has_attachment(cvpx, K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY) {
        if let Some(color_matrix) = cvpx_map_ycbcr_matrix_from_vcs(fmt.space) {
            cvpx.set_attachment(
                K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY,
                CfValue::String(color_matrix.to_string()),
                CvAttachmentMode::ShouldPropagate,
            );
        }
    }

    if !cvpx_has_attachment(cvpx, K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY) {
        if let Some(color_primaries) = cvpx_map_color_primaries_from_vcp(fmt.primaries) {
            cvpx.set_attachment(
                K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY,
                CfValue::String(color_primaries.to_string()),
                CvAttachmentMode::ShouldPropagate,
            );
        }
    }

    if !cvpx_has_attachment(cvpx, K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY) {
        if let Some(color_transfer_func) = cvpx_map_transfer_function_from_vtf(fmt.transfer) {
            cvpx.set_attachment(
                K_CV_IMAGE_BUFFER_TRANSFER_FUNCTION_KEY,
                CfValue::String(color_transfer_func.to_string()),
                CvAttachmentMode::ShouldPropagate,
            );
        }
    }

    if !cvpx_has_attachment(cvpx, K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY) {
        let gamma: f32 = if fmt.transfer == VideoTransferFunc::Srgb {
            2.2
        } else {
            0.0
        };
        if gamma != 0.0 {
            cvpx.set_attachment(
                K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY,
                CfValue::Float32(gamma),
                CvAttachmentMode::ShouldPropagate,
            );
        }
    }

    if !cvpx_has_attachment(cvpx, K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY) {
        cvpx_attach_color_space(cvpx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn dovi_config_serialization_dvc_and_dvv() {
        let mut dict = cfdict_create(2);
        let mut fmt = VideoFormat::default();
        fmt.dovi = DoviConfig {
            version_major: 1,
            version_minor: 0,
            profile: 8,
            level: 6,
            rpu_present: true,
            el_present: false,
            bl_present: true,
            bl_signal_compatibility_id: 1,
            md_compression: 2,
        };
        assert!(cfdict_set_dovi_config(&mut dict, &fmt));
        match dict.get("dvvC") {
            Some(CfValue::Data(bytes)) => {
                assert_eq!(bytes.len(), 24);
                assert_eq!(bytes[0], 1);
                assert_eq!(bytes[1], 0);
                assert_eq!(bytes[2], (8 << 1) | (6 >> 5));
                assert_eq!(bytes[3], ((6 & 0x1f) << 3) | (1 << 2) | 1);
                assert_eq!(bytes[4], (1 << 4) | (2 << 2));
            }
            other => panic!("unexpected dvvC entry: {other:?}"),
        }

        let mut dict_low = cfdict_create(1);
        fmt.dovi.profile = 5;
        assert!(cfdict_set_dovi_config(&mut dict_low, &fmt));
        assert!(dict_low.contains_key("dvcC"));
        assert!(!dict_low.contains_key("dvvC"));
    }

    #[test]
    fn chroma_mapping_and_full_range_pool_creation() {
        assert_eq!(
            cvpx_map_vlc_chroma_to_cv_pixel_format(VLC_CODEC_CVPX_P010),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
        );
        assert_eq!(cvpx_map_vlc_chroma_to_cv_pixel_format(VLC_CODEC_I420), 0);

        let mut fmt = VideoFormat::with_chroma(VLC_CODEC_CVPX_NV12, 64, 32);
        fmt.color_range = VideoColorRange::Full;

        let pool = cvpxpool_create(&fmt, 2).expect("pool creation");
        assert_eq!(
            pool.pixel_format(),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE
        );
        assert_eq!(pool.available_count(), 2);

        let buf1 = cvpxpool_new_cvpx(&pool).expect("buf1");
        let buf2 = cvpxpool_new_cvpx(&pool).expect("buf2");
        let buf3 = cvpxpool_new_cvpx(&pool).expect("buf3");
        assert_eq!(buf1.plane_count(), 2);
        assert_eq!(buf2.width(), 64);
        assert_eq!(buf3.height(), 32);
        assert_eq!(pool.available_count(), 0);
    }

    #[test]
    fn mapped_picture_lifecycle_and_unmap() {
        let mut fmt = VideoFormat::with_chroma(VLC_CODEC_NV12, 16, 8);
        fmt.primaries = VideoColorPrimaries::Bt709;

        let cvpx = CvPixelBuffer::new(
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE,
            16,
            8,
            16,
        )
        .expect("cvpx");
        cvpx.write_plane_bytes(0, 0, &[0xAA; 16]).expect("write");

        let mut mapped = cvpxpic_create_mapped(&fmt, Arc::clone(&cvpx), None, true).expect("map");
        mapped.date = 42_000;
        mapped.progressive = true;
        assert!(cvpx.is_locked());
        assert_eq!(mapped.planes.len(), 2);
        assert_eq!(mapped.planes[0].pixels[0], 0xAA);

        let hw_pic = cvpxpic_unmap(mapped).expect("unmap");
        assert!(!cvpx.is_locked());
        assert_eq!(hw_pic.format.chroma, VLC_CODEC_CVPX_NV12);
        assert_eq!(hw_pic.date, 42_000);
        assert!(hw_pic.progressive);
        assert!(Arc::ptr_eq(&cvpxpic_get_ref(&hw_pic).unwrap(), &cvpx));
    }

    #[test]
    fn color_properties_attachments_and_cicp_fallback() {
        let cvpx = CvPixelBuffer::new(K_CV_PIXEL_FORMAT_TYPE_32_BGRA, 8, 8, 16).expect("cvpx");
        let mut fmt = VideoFormat::with_chroma(VLC_CODEC_BGRA, 8, 8);
        fmt.space = VideoColorSpace::Bt709;
        fmt.primaries = VideoColorPrimaries::DciP3;
        fmt.transfer = VideoTransferFunc::Srgb;

        cvpx.set_attachment(
            K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY,
            CfValue::String("CustomMatrix".to_string()),
            CvAttachmentMode::ShouldPropagate,
        );

        cvpx_attach_mapped_color_properties(&cvpx, &fmt);

        // Existing attachment must be preserved.
        assert_eq!(
            cvpx.get_attachment(K_CV_IMAGE_BUFFER_YCBCR_MATRIX_KEY),
            Some((
                CfValue::String("CustomMatrix".to_string()),
                CvAttachmentMode::ShouldPropagate
            ))
        );
        // DCI-P3 falls back through ISO 23001-8 CICP lookup.
        assert_eq!(
            cvpx.get_attachment(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_KEY),
            Some((
                CfValue::String(K_CV_IMAGE_BUFFER_COLOR_PRIMARIES_P3_D65.to_string()),
                CvAttachmentMode::ShouldPropagate
            ))
        );
        assert_eq!(
            cvpx.get_attachment(K_CV_IMAGE_BUFFER_GAMMA_LEVEL_KEY),
            Some((CfValue::Float32(2.2), CvAttachmentMode::ShouldPropagate))
        );
        assert!(cvpx_has_attachment(&cvpx, K_CV_IMAGE_BUFFER_CG_COLOR_SPACE_KEY));
    }

    #[test]
    fn cvpx_video_context_private_and_release_cb() {
        let destroyed = Arc::new(AtomicBool::new(false));
        let destroyed_clone = Arc::clone(&destroyed);
        let vctx = vlc_video_context_create_cvpx(
            Some(Arc::new(VlcDecoderDevice {
                name: "videotoolbox".to_string(),
            })),
            CvpxVideoContextType::VideoToolbox,
            1337u32,
            Some(Box::new(move |val: &mut u32| {
                assert_eq!(*val, 1337);
                destroyed_clone.store(true, Ordering::SeqCst);
            })),
        );

        assert_eq!(
            vlc_video_context_get_cvpx_private::<u32>(&vctx, CvpxVideoContextType::VideoToolbox),
            Some(&1337)
        );
        assert_eq!(
            vlc_video_context_get_cvpx_private::<u32>(&vctx, CvpxVideoContextType::CiFilters),
            None
        );

        let released_fields = Arc::new(AtomicUsize::new(0));
        let released_clone = Arc::clone(&released_fields);
        let cvpx = CvPixelBuffer::new(K_CV_PIXEL_FORMAT_TYPE_32_BGRA, 4, 4, 16).expect("cvpx");
        let mut pic = Picture::new_from_format(VideoFormat::with_chroma(VLC_CODEC_CVPX_BGRA, 4, 4));
        pic.nb_fields = 3;
        cvpxpic_attach(
            &mut pic,
            cvpx,
            Some(Arc::clone(&vctx)),
            Some(Arc::new(move |_ctx, fields| {
                released_clone.store(fields as usize, Ordering::SeqCst);
            })),
        )
        .expect("attach");

        drop(pic);
        assert_eq!(released_fields.load(Ordering::SeqCst), 3);

        drop(vctx);
        assert!(destroyed.load(Ordering::SeqCst));
    }
}
