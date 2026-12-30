//! Pure-Rust port of `modules/codec/omxil/OMX_IVCommon.h` from `videolan/vlc`.
//!
//! Upstream file: `modules/codec/omxil/OMX_IVCommon.h` (OpenMAX IL version 1.1.2,
//! Khronos Group MIT-style header redistributed in VideoLAN VLC under
//! LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! This module provides self-contained pure-Rust definitions for OpenMAX IL
//! Imaging and Video domain enumerations, parameter/configuration structures,
//! Q16 fixed-point helpers, and validation utilities.

#![allow(non_camel_case_types, non_upper_case_globals)]

use std::fmt;
use std::mem::size_of;

use crate::prelude::*;

/// Unsigned 8-bit quantity (`OMX_U8`).
pub type OmxU8 = u8;
/// Unsigned 32-bit quantity (`OMX_U32`).
pub type OmxU32 = u32;
/// Signed 32-bit quantity (`OMX_S32`).
pub type OmxS32 = i32;

pub type OMX_U8 = OmxU8;
pub type OMX_U32 = OmxU32;
pub type OMX_S32 = OmxS32;

/// Wildcard port index denoting that a config/parameter applies to all ports (`OMX_ALL`).
pub const OMX_ALL: OmxU32 = 0xFFFF_FFFF;

/// Fixed-point Q16 unit (`1.0` represented as `1 << 16`).
pub const OMX_Q16_ONE: OmxS32 = 1 << 16;

/// Khronos standard extension enum base (`0x6F000000`).
pub const OMX_KHRONOS_EXTENSIONS_BASE: u32 = 0x6F00_0000;
/// Vendor extension enum base (`0x7F000000`).
pub const OMX_VENDOR_START_UNUSED_BASE: u32 = 0x7F00_0000;
/// Maximum 32-bit signed enum sentinel (`0x7FFFFFFF`).
pub const OMX_ENUM_MAX: u32 = 0x7FFF_FFFF;

/// OpenMAX IL boolean type (`OMX_BOOL`), represented as a 32-bit enum.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxBool {
    #[default]
    False = 0,
    True = 1,
    Max = 0x7FFF_FFFF,
}

pub type OMX_BOOL = OmxBool;
pub const OMX_FALSE: OmxBool = OmxBool::False;
pub const OMX_TRUE: OmxBool = OmxBool::True;

impl OmxBool {
    #[inline]
    pub const fn from_bool(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }

    #[inline]
    pub const fn as_bool(self) -> bool {
        !matches!(self, Self::False)
    }

    #[inline]
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::False,
            0x7FFF_FFFF => Self::Max,
            _ => Self::True,
        }
    }
}

impl From<bool> for OmxBool {
    #[inline]
    fn from(value: bool) -> Self {
        Self::from_bool(value)
    }
}

impl From<OmxBool> for bool {
    #[inline]
    fn from(value: OmxBool) -> Self {
        value.as_bool()
    }
}

/// OpenMAX IL structure/component version (`OMX_VERSIONTYPE`).
///
/// In OpenMAX IL 1.1.x, structure versions are set to `1.1.0.0` (or `1.1.2.0`
/// for header revision 1.1.2).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OmxVersionType {
    pub n_version_major: OmxU8,
    pub n_version_minor: OmxU8,
    pub n_revision: OmxU8,
    pub n_step: OmxU8,
}

pub type OMX_VERSIONTYPE = OmxVersionType;

impl OmxVersionType {
    /// Standard OpenMAX IL 1.1.0.0 structure version (`1.1.0.0`).
    pub const SPEC_1_1_0_0: Self = Self::new(1, 1, 0, 0);
    /// OpenMAX IL 1.1.2.0 version (`1.1.2.0`).
    pub const SPEC_1_1_2_0: Self = Self::new(1, 1, 2, 0);

    #[inline]
    pub const fn new(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            n_version_major: major,
            n_version_minor: minor,
            n_revision: revision,
            n_step: step,
        }
    }

    /// Packs the version bytes into a 32-bit little-endian integer matching `nVersion`.
    #[inline]
    pub const fn to_u32(self) -> OmxU32 {
        u32::from_le_bytes([
            self.n_version_major,
            self.n_version_minor,
            self.n_revision,
            self.n_step,
        ])
    }

    /// Unpacks a 32-bit little-endian `nVersion` integer into version fields.
    #[inline]
    pub const fn from_u32(version: OmxU32) -> Self {
        let [n_version_major, n_version_minor, n_revision, n_step] = version.to_le_bytes();
        Self {
            n_version_major,
            n_version_minor,
            n_revision,
            n_step,
        }
    }
}

impl Default for OmxVersionType {
    #[inline]
    fn default() -> Self {
        Self::SPEC_1_1_0_0
    }
}

impl fmt::Display for OmxVersionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.n_version_major, self.n_version_minor, self.n_revision, self.n_step
        )
    }
}

/// Converts a floating-point value to signed Q16 fixed point (saturated).
#[inline]
pub fn q16_from_f64(value: f64) -> OmxS32 {
    if value.is_nan() {
        return 0;
    }
    let scaled = (value * (OMX_Q16_ONE as f64)).round();
    if scaled >= i32::MAX as f64 {
        i32::MAX
    } else if scaled <= i32::MIN as f64 {
        i32::MIN
    } else {
        scaled as i32
    }
}

/// Converts a signed Q16 fixed-point value to `f64`.
#[inline]
pub fn f64_from_q16(value: OmxS32) -> f64 {
    value as f64 / (OMX_Q16_ONE as f64)
}

/// Converts a non-negative floating-point value to unsigned Q16 fixed point (saturated).
#[inline]
pub fn uq16_from_f64(value: f64) -> OmxU32 {
    if value.is_nan() || value <= 0.0 {
        return 0;
    }
    let scaled = (value * (OMX_Q16_ONE as f64)).round();
    if scaled >= u32::MAX as f64 {
        u32::MAX
    } else {
        scaled as u32
    }
}

/// Converts an unsigned Q16 fixed-point value to `f64`.
#[inline]
pub fn f64_from_uq16(value: OmxU32) -> f64 {
    value as f64 / (OMX_Q16_ONE as f64)
}

/// Checks whether a raw enum discriminant falls in the Khronos standard extension range.
#[inline]
pub const fn is_khronos_extension_value(raw: u32) -> bool {
    raw >= OMX_KHRONOS_EXTENSIONS_BASE && raw < OMX_VENDOR_START_UNUSED_BASE
}

/// Checks whether a raw enum discriminant falls in the Vendor extension range.
#[inline]
pub const fn is_vendor_extension_value(raw: u32) -> bool {
    raw >= OMX_VENDOR_START_UNUSED_BASE && raw < OMX_ENUM_MAX
}

fn validate_struct_size(actual_n_size: OmxU32, expected_size: usize, name: &str) -> VlcResult<()> {
    let expected = expected_size as u32;
    if actual_n_size < expected {
        return Err(VlcError::InvalidArg(format!(
            "{name} nSize ({actual_n_size}) is smaller than expected ({expected})"
        )));
    }
    Ok(())
}

/// Enumeration defining possible uncompressed image/video formats (`OMX_COLOR_FORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxColorFormatType {
    /// Placeholder value when format is N/A.
    #[default]
    Unused = 0,
    /// Black and white.
    Monochrome = 1,
    /// Red 7:5, Green 4:2, Blue 1:0.
    Rgb332_8bit = 2,
    /// Red 11:8, Green 7:4, Blue 3:0.
    Rgb444_12bit = 3,
    /// Alpha 15:12, Red 11:8, Green 7:4, Blue 3:0.
    Argb4444_16bit = 4,
    /// Alpha 15, Red 14:10, Green 9:5, Blue 4:0.
    Argb1555_16bit = 5,
    /// Red 15:11, Green 10:5, Blue 4:0.
    Rgb565_16bit = 6,
    /// Blue 15:11, Green 10:5, Red 4:0.
    Bgr565_16bit = 7,
    /// Red 17:12, Green 11:6, Blue 5:0.
    Rgb666_18bit = 8,
    /// Alpha 17, Red 16:11, Green 10:5, Blue 4:0.
    Argb1665_18bit = 9,
    /// Alpha 18, Red 17:12, Green 11:6, Blue 5:0.
    Argb1666_19bit = 10,
    /// Red 23:16, Green 15:8, Blue 7:0.
    Rgb888_24bit = 11,
    /// Blue 23:16, Green 15:8, Red 7:0.
    Bgr888_24bit = 12,
    /// Alpha 23, Red 22:15, Green 14:7, Blue 6:0.
    Argb1887_24bit = 13,
    /// Alpha 24, Red 23:16, Green 15:8, Blue 7:0.
    Argb1888_25bit = 14,
    /// Blue 31:24, Green 23:16, Red 15:8, Alpha 7:0.
    Bgra8888_32bit = 15,
    /// Alpha 31:24, Red 23:16, Green 15:8, Blue 7:0.
    Argb8888_32bit = 16,
    /// U, Y are subsampled by a factor of 4 horizontally.
    Yuv411Planar = 17,
    /// Packed per payload in planar slices.
    Yuv411PackedPlanar = 18,
    /// Three arrays Y, U, V.
    Yuv420Planar = 19,
    /// Packed per payload in planar slices.
    Yuv420PackedPlanar = 20,
    /// Two arrays, one is all Y, the other is U and V.
    Yuv420SemiPlanar = 21,
    /// Three arrays Y, U, V.
    Yuv422Planar = 22,
    /// Packed per payload in planar slices.
    Yuv422PackedPlanar = 23,
    /// Two arrays, one is all Y, the other is U and V.
    Yuv422SemiPlanar = 24,
    /// Organized as 16bit YUYV (i.e. YCbYCr).
    YCbYCr = 25,
    /// Organized as 16bit YVYU (i.e. YCrYCb).
    YCrYCb = 26,
    /// Organized as 16bit UYVY (i.e. CbYCrY).
    CbYCrY = 27,
    /// Organized as 16bit VYUY (i.e. CrYCbY).
    CrYCbY = 28,
    /// Each pixel contains equal parts YUV.
    Yuv444Interleaved = 29,
    /// SMIA camera output format (8-bit raw Bayer).
    RawBayer8bit = 30,
    /// SMIA camera output format (10-bit raw Bayer).
    RawBayer10bit = 31,
    /// SMIA camera output format (8-bit compressed raw Bayer).
    RawBayer8bitCompressed = 32,
    L2 = 33,
    L4 = 34,
    L8 = 35,
    L16 = 36,
    L24 = 37,
    L32 = 38,
    Yuv420PackedSemiPlanar = 39,
    Yuv422PackedSemiPlanar = 40,
    Bgr666_18bit = 41,
    Argb6666_24bit = 42,
    Abgr6666_24bit = 43,
    /// Reserved region for introducing Khronos Standard Extensions.
    KhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_COLOR_FORMATTYPE = OmxColorFormatType;
pub const OMX_COLOR_FormatUnused: OmxColorFormatType = OmxColorFormatType::Unused;
pub const OMX_COLOR_FormatMonochrome: OmxColorFormatType = OmxColorFormatType::Monochrome;
pub const OMX_COLOR_Format8bitRGB332: OmxColorFormatType = OmxColorFormatType::Rgb332_8bit;
pub const OMX_COLOR_Format12bitRGB444: OmxColorFormatType = OmxColorFormatType::Rgb444_12bit;
pub const OMX_COLOR_Format16bitARGB4444: OmxColorFormatType = OmxColorFormatType::Argb4444_16bit;
pub const OMX_COLOR_Format16bitARGB1555: OmxColorFormatType = OmxColorFormatType::Argb1555_16bit;
pub const OMX_COLOR_Format16bitRGB565: OmxColorFormatType = OmxColorFormatType::Rgb565_16bit;
pub const OMX_COLOR_Format16bitBGR565: OmxColorFormatType = OmxColorFormatType::Bgr565_16bit;
pub const OMX_COLOR_Format18bitRGB666: OmxColorFormatType = OmxColorFormatType::Rgb666_18bit;
pub const OMX_COLOR_Format18bitARGB1665: OmxColorFormatType = OmxColorFormatType::Argb1665_18bit;
pub const OMX_COLOR_Format19bitARGB1666: OmxColorFormatType = OmxColorFormatType::Argb1666_19bit;
pub const OMX_COLOR_Format24bitRGB888: OmxColorFormatType = OmxColorFormatType::Rgb888_24bit;
pub const OMX_COLOR_Format24bitBGR888: OmxColorFormatType = OmxColorFormatType::Bgr888_24bit;
pub const OMX_COLOR_Format24bitARGB1887: OmxColorFormatType = OmxColorFormatType::Argb1887_24bit;
pub const OMX_COLOR_Format25bitARGB1888: OmxColorFormatType = OmxColorFormatType::Argb1888_25bit;
pub const OMX_COLOR_Format32bitBGRA8888: OmxColorFormatType = OmxColorFormatType::Bgra8888_32bit;
pub const OMX_COLOR_Format32bitARGB8888: OmxColorFormatType = OmxColorFormatType::Argb8888_32bit;
pub const OMX_COLOR_FormatYUV411Planar: OmxColorFormatType = OmxColorFormatType::Yuv411Planar;
pub const OMX_COLOR_FormatYUV411PackedPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv411PackedPlanar;
pub const OMX_COLOR_FormatYUV420Planar: OmxColorFormatType = OmxColorFormatType::Yuv420Planar;
pub const OMX_COLOR_FormatYUV420PackedPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv420PackedPlanar;
pub const OMX_COLOR_FormatYUV420SemiPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv420SemiPlanar;
pub const OMX_COLOR_FormatYUV422Planar: OmxColorFormatType = OmxColorFormatType::Yuv422Planar;
pub const OMX_COLOR_FormatYUV422PackedPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv422PackedPlanar;
pub const OMX_COLOR_FormatYUV422SemiPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv422SemiPlanar;
pub const OMX_COLOR_FormatYCbYCr: OmxColorFormatType = OmxColorFormatType::YCbYCr;
pub const OMX_COLOR_FormatYCrYCb: OmxColorFormatType = OmxColorFormatType::YCrYCb;
pub const OMX_COLOR_FormatCbYCrY: OmxColorFormatType = OmxColorFormatType::CbYCrY;
pub const OMX_COLOR_FormatCrYCbY: OmxColorFormatType = OmxColorFormatType::CrYCbY;
pub const OMX_COLOR_FormatYUV444Interleaved: OmxColorFormatType =
    OmxColorFormatType::Yuv444Interleaved;
pub const OMX_COLOR_FormatRawBayer8bit: OmxColorFormatType = OmxColorFormatType::RawBayer8bit;
pub const OMX_COLOR_FormatRawBayer10bit: OmxColorFormatType = OmxColorFormatType::RawBayer10bit;
pub const OMX_COLOR_FormatRawBayer8bitcompressed: OmxColorFormatType =
    OmxColorFormatType::RawBayer8bitCompressed;
pub const OMX_COLOR_FormatL2: OmxColorFormatType = OmxColorFormatType::L2;
pub const OMX_COLOR_FormatL4: OmxColorFormatType = OmxColorFormatType::L4;
pub const OMX_COLOR_FormatL8: OmxColorFormatType = OmxColorFormatType::L8;
pub const OMX_COLOR_FormatL16: OmxColorFormatType = OmxColorFormatType::L16;
pub const OMX_COLOR_FormatL24: OmxColorFormatType = OmxColorFormatType::L24;
pub const OMX_COLOR_FormatL32: OmxColorFormatType = OmxColorFormatType::L32;
pub const OMX_COLOR_FormatYUV420PackedSemiPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv420PackedSemiPlanar;
pub const OMX_COLOR_FormatYUV422PackedSemiPlanar: OmxColorFormatType =
    OmxColorFormatType::Yuv422PackedSemiPlanar;
pub const OMX_COLOR_Format18BitBGR666: OmxColorFormatType = OmxColorFormatType::Bgr666_18bit;
pub const OMX_COLOR_Format24BitARGB6666: OmxColorFormatType = OmxColorFormatType::Argb6666_24bit;
pub const OMX_COLOR_Format24BitABGR6666: OmxColorFormatType = OmxColorFormatType::Abgr6666_24bit;
pub const OMX_COLOR_FormatKhronosExtensions: OmxColorFormatType =
    OmxColorFormatType::KhronosExtensions;
pub const OMX_COLOR_FormatVendorStartUnused: OmxColorFormatType =
    OmxColorFormatType::VendorStartUnused;
pub const OMX_COLOR_FormatMax: OmxColorFormatType = OmxColorFormatType::Max;

impl OmxColorFormatType {
    /// Converts a raw `u32` value into a standard `OmxColorFormatType` if known.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unused),
            1 => Some(Self::Monochrome),
            2 => Some(Self::Rgb332_8bit),
            3 => Some(Self::Rgb444_12bit),
            4 => Some(Self::Argb4444_16bit),
            5 => Some(Self::Argb1555_16bit),
            6 => Some(Self::Rgb565_16bit),
            7 => Some(Self::Bgr565_16bit),
            8 => Some(Self::Rgb666_18bit),
            9 => Some(Self::Argb1665_18bit),
            10 => Some(Self::Argb1666_19bit),
            11 => Some(Self::Rgb888_24bit),
            12 => Some(Self::Bgr888_24bit),
            13 => Some(Self::Argb1887_24bit),
            14 => Some(Self::Argb1888_25bit),
            15 => Some(Self::Bgra8888_32bit),
            16 => Some(Self::Argb8888_32bit),
            17 => Some(Self::Yuv411Planar),
            18 => Some(Self::Yuv411PackedPlanar),
            19 => Some(Self::Yuv420Planar),
            20 => Some(Self::Yuv420PackedPlanar),
            21 => Some(Self::Yuv420SemiPlanar),
            22 => Some(Self::Yuv422Planar),
            23 => Some(Self::Yuv422PackedPlanar),
            24 => Some(Self::Yuv422SemiPlanar),
            25 => Some(Self::YCbYCr),
            26 => Some(Self::YCrYCb),
            27 => Some(Self::CbYCrY),
            28 => Some(Self::CrYCbY),
            29 => Some(Self::Yuv444Interleaved),
            30 => Some(Self::RawBayer8bit),
            31 => Some(Self::RawBayer10bit),
            32 => Some(Self::RawBayer8bitCompressed),
            33 => Some(Self::L2),
            34 => Some(Self::L4),
            35 => Some(Self::L8),
            36 => Some(Self::L16),
            37 => Some(Self::L24),
            38 => Some(Self::L32),
            39 => Some(Self::Yuv420PackedSemiPlanar),
            40 => Some(Self::Yuv422PackedSemiPlanar),
            41 => Some(Self::Bgr666_18bit),
            42 => Some(Self::Argb6666_24bit),
            43 => Some(Self::Abgr6666_24bit),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns `true` if this format represents a YUV / YCbCr color layout.
    pub const fn is_yuv(self) -> bool {
        matches!(
            self,
            Self::Yuv411Planar
                | Self::Yuv411PackedPlanar
                | Self::Yuv420Planar
                | Self::Yuv420PackedPlanar
                | Self::Yuv420SemiPlanar
                | Self::Yuv422Planar
                | Self::Yuv422PackedPlanar
                | Self::Yuv422SemiPlanar
                | Self::YCbYCr
                | Self::YCrYCb
                | Self::CbYCrY
                | Self::CrYCbY
                | Self::Yuv444Interleaved
                | Self::Yuv420PackedSemiPlanar
                | Self::Yuv422PackedSemiPlanar
        )
    }

    /// Returns `true` if this format represents an RGB / BGR / ARGB / BGRA layout.
    pub const fn is_rgb(self) -> bool {
        matches!(
            self,
            Self::Rgb332_8bit
                | Self::Rgb444_12bit
                | Self::Argb4444_16bit
                | Self::Argb1555_16bit
                | Self::Rgb565_16bit
                | Self::Bgr565_16bit
                | Self::Rgb666_18bit
                | Self::Argb1665_18bit
                | Self::Argb1666_19bit
                | Self::Rgb888_24bit
                | Self::Bgr888_24bit
                | Self::Argb1887_24bit
                | Self::Argb1888_25bit
                | Self::Bgra8888_32bit
                | Self::Argb8888_32bit
                | Self::Bgr666_18bit
                | Self::Argb6666_24bit
                | Self::Abgr6666_24bit
        )
    }

    /// Returns nominal bits per pixel for standard formats where unambiguously defined.
    pub const fn bits_per_pixel(self) -> Option<u8> {
        match self {
            Self::L2 => Some(2),
            Self::L4 => Some(4),
            Self::Rgb332_8bit | Self::RawBayer8bit | Self::L8 => Some(8),
            Self::RawBayer10bit => Some(10),
            Self::Rgb444_12bit
            | Self::Yuv411Planar
            | Self::Yuv411PackedPlanar
            | Self::Yuv420Planar
            | Self::Yuv420PackedPlanar
            | Self::Yuv420SemiPlanar
            | Self::Yuv420PackedSemiPlanar => Some(12),
            Self::Argb4444_16bit
            | Self::Argb1555_16bit
            | Self::Rgb565_16bit
            | Self::Bgr565_16bit
            | Self::Yuv422Planar
            | Self::Yuv422PackedPlanar
            | Self::Yuv422SemiPlanar
            | Self::Yuv422PackedSemiPlanar
            | Self::YCbYCr
            | Self::YCrYCb
            | Self::CbYCrY
            | Self::CrYCbY
            | Self::L16 => Some(16),
            Self::Rgb666_18bit | Self::Argb1665_18bit | Self::Bgr666_18bit => Some(18),
            Self::Argb1666_19bit => Some(19),
            Self::Rgb888_24bit
            | Self::Bgr888_24bit
            | Self::Argb1887_24bit
            | Self::Yuv444Interleaved
            | Self::L24
            | Self::Argb6666_24bit
            | Self::Abgr6666_24bit => Some(24),
            Self::Argb1888_25bit => Some(25),
            Self::Bgra8888_32bit | Self::Argb8888_32bit | Self::L32 => Some(32),
            Self::Unused
            | Self::Monochrome
            | Self::RawBayer8bitCompressed
            | Self::KhronosExtensions
            | Self::VendorStartUnused
            | Self::Max => None,
        }
    }
}

impl TryFrom<u32> for OmxColorFormatType {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown OMX_COLOR_FORMATTYPE value: 0x{value:08X}"))
        })
    }
}

/// Defines the matrix for conversion from RGB to YUV or vice versa (`OMX_CONFIG_COLORCONVERSIONTYPE`).
///
/// `x_color_matrix` and `x_color_offset` are stored in signed Q16 format.
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigColorConversionType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub x_color_matrix: [[OmxS32; 3]; 3],
    pub x_color_offset: [OmxS32; 4],
}

pub type OMX_CONFIG_COLORCONVERSIONTYPE = OmxConfigColorConversionType;

impl Default for OmxConfigColorConversionType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            x_color_matrix: [
                [OMX_Q16_ONE, 0, 0],
                [0, OMX_Q16_ONE, 0],
                [0, 0, OMX_Q16_ONE],
            ],
            x_color_offset: [0; 4],
        }
    }
}

impl OmxConfigColorConversionType {
    pub fn new(port_index: OmxU32) -> Self {
        Self {
            n_port_index: port_index,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_COLORCONVERSIONTYPE")
    }

    /// Applies the 3x3 Q16 matrix and Q16 offset (`x_color_offset[0..3]`) to a 3-channel pixel.
    pub fn transform_u8(&self, input: [u8; 3]) -> [u8; 3] {
        let mut out = [0u8; 3];
        for row in 0..3 {
            let mut acc: i64 = self.x_color_offset[row] as i64;
            for col in 0..3 {
                acc += (self.x_color_matrix[row][col] as i64) * (input[col] as i64);
            }
            // Round Q16 to integer and clamp to [0, 255].
            let rounded = (acc + (1 << 15)) >> 16;
            out[row] = rounded.clamp(0, 255) as u8;
        }
        out
    }
}

/// Structure defining percent to scale each frame dimension (`OMX_CONFIG_SCALEFACTORTYPE`).
///
/// `x_width` and `x_height` are stored in signed Q16 fixed-point format.
/// For example, `1.5` (`0x0001_8000`) makes a dimension 50% larger.
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigScaleFactorType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub x_width: OmxS32,
    pub x_height: OmxS32,
}

pub type OMX_CONFIG_SCALEFACTORTYPE = OmxConfigScaleFactorType;

impl Default for OmxConfigScaleFactorType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            x_width: OMX_Q16_ONE,
            x_height: OMX_Q16_ONE,
        }
    }
}

impl OmxConfigScaleFactorType {
    pub fn from_factors(port_index: OmxU32, width_scale: f64, height_scale: f64) -> Self {
        Self {
            n_port_index: port_index,
            x_width: q16_from_f64(width_scale),
            x_height: q16_from_f64(height_scale),
            ..Self::default()
        }
    }

    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_SCALEFACTORTYPE")?;
        if self.x_width <= 0 || self.x_height <= 0 {
            return Err(VlcError::InvalidArg(
                "scale factor width and height must be positive".to_string(),
            ));
        }
        Ok(())
    }

    /// Computes scaled `(width, height)` in pixels using rounded Q16 multiplication.
    pub fn scale_dimensions(&self, width: u32, height: u32) -> (u32, u32) {
        let w = if self.x_width <= 0 {
            0
        } else {
            (((width as i64) * (self.x_width as i64) + (1 << 15)) >> 16).clamp(0, u32::MAX as i64)
                as u32
        };
        let h = if self.x_height <= 0 {
            0
        } else {
            (((height as i64) * (self.x_height as i64) + (1 << 15)) >> 16).clamp(0, u32::MAX as i64)
                as u32
        };
        (w, h)
    }
}

/// Enumeration of possible image filter types (`OMX_IMAGEFILTERTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxImageFilterType {
    #[default]
    None = 0,
    Noise = 1,
    Emboss = 2,
    Negative = 3,
    Sketch = 4,
    OilPaint = 5,
    Hatch = 6,
    Gpen = 7,
    Antialias = 8,
    DeRing = 9,
    Solarize = 10,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_IMAGEFILTERTYPE = OmxImageFilterType;
pub const OMX_ImageFilterNone: OmxImageFilterType = OmxImageFilterType::None;
pub const OMX_ImageFilterNoise: OmxImageFilterType = OmxImageFilterType::Noise;
pub const OMX_ImageFilterEmboss: OmxImageFilterType = OmxImageFilterType::Emboss;
pub const OMX_ImageFilterNegative: OmxImageFilterType = OmxImageFilterType::Negative;
pub const OMX_ImageFilterSketch: OmxImageFilterType = OmxImageFilterType::Sketch;
pub const OMX_ImageFilterOilPaint: OmxImageFilterType = OmxImageFilterType::OilPaint;
pub const OMX_ImageFilterHatch: OmxImageFilterType = OmxImageFilterType::Hatch;
pub const OMX_ImageFilterGpen: OmxImageFilterType = OmxImageFilterType::Gpen;
pub const OMX_ImageFilterAntialias: OmxImageFilterType = OmxImageFilterType::Antialias;
pub const OMX_ImageFilterDeRing: OmxImageFilterType = OmxImageFilterType::DeRing;
pub const OMX_ImageFilterSolarize: OmxImageFilterType = OmxImageFilterType::Solarize;
pub const OMX_ImageFilterKhronosExtensions: OmxImageFilterType =
    OmxImageFilterType::KhronosExtensions;
pub const OMX_ImageFilterVendorStartUnused: OmxImageFilterType =
    OmxImageFilterType::VendorStartUnused;
pub const OMX_ImageFilterMax: OmxImageFilterType = OmxImageFilterType::Max;

impl OmxImageFilterType {
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::None),
            1 => Some(Self::Noise),
            2 => Some(Self::Emboss),
            3 => Some(Self::Negative),
            4 => Some(Self::Sketch),
            5 => Some(Self::OilPaint),
            6 => Some(Self::Hatch),
            7 => Some(Self::Gpen),
            8 => Some(Self::Antialias),
            9 => Some(Self::DeRing),
            10 => Some(Self::Solarize),
            0x6F00_0000 => Some(Self::KhronosExtensions),
            0x7F00_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

/// Image filter configuration (`OMX_CONFIG_IMAGEFILTERTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigImageFilterType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_image_filter: OmxImageFilterType,
}

pub type OMX_CONFIG_IMAGEFILTERTYPE = OmxConfigImageFilterType;

impl Default for OmxConfigImageFilterType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_image_filter: OmxImageFilterType::None,
        }
    }
}

/// Customized U and V for color enhancement (`OMX_CONFIG_COLORENHANCEMENTTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigColorEnhancementType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_color_enhancement: OmxBool,
    pub n_customized_u: OmxU8,
    pub n_customized_v: OmxU8,
}

pub type OMX_CONFIG_COLORENHANCEMENTTYPE = OmxConfigColorEnhancementType;

impl Default for OmxConfigColorEnhancementType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_color_enhancement: OmxBool::False,
            n_customized_u: 128,
            n_customized_v: 128,
        }
    }
}

impl OmxConfigColorEnhancementType {
    /// Practical U/V range per specification is `16..=240` (full field range `0..=255`).
    #[inline]
    pub const fn is_practical_range(&self) -> bool {
        self.n_customized_u >= 16
            && self.n_customized_u <= 240
            && self.n_customized_v >= 16
            && self.n_customized_v <= 240
    }
}

/// Define color key and color key mask (`OMX_CONFIG_COLORKEYTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigColorKeyType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_argb_color: OmxU32,
    pub n_argb_mask: OmxU32,
}

pub type OMX_CONFIG_COLORKEYTYPE = OmxConfigColorKeyType;

impl Default for OmxConfigColorKeyType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_argb_color: 0,
            n_argb_mask: 0xFFFF_FFFF,
        }
    }
}

impl OmxConfigColorKeyType {
    #[inline]
    pub const fn matches_argb(&self, pixel_argb: OmxU32) -> bool {
        (pixel_argb & self.n_argb_mask) == (self.n_argb_color & self.n_argb_mask)
    }
}

/// List of color blend types for pre/post processing (`OMX_COLORBLENDTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxColorBlendType {
    #[default]
    None = 0,
    AlphaConstant = 1,
    AlphaPerPixel = 2,
    Alternate = 3,
    And = 4,
    Or = 5,
    Invert = 6,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_COLORBLENDTYPE = OmxColorBlendType;
pub const OMX_ColorBlendNone: OmxColorBlendType = OmxColorBlendType::None;
pub const OMX_ColorBlendAlphaConstant: OmxColorBlendType = OmxColorBlendType::AlphaConstant;
pub const OMX_ColorBlendAlphaPerPixel: OmxColorBlendType = OmxColorBlendType::AlphaPerPixel;
pub const OMX_ColorBlendAlternate: OmxColorBlendType = OmxColorBlendType::Alternate;
pub const OMX_ColorBlendAnd: OmxColorBlendType = OmxColorBlendType::And;
pub const OMX_ColorBlendOr: OmxColorBlendType = OmxColorBlendType::Or;
pub const OMX_ColorBlendInvert: OmxColorBlendType = OmxColorBlendType::Invert;
pub const OMX_ColorBlendKhronosExtensions: OmxColorBlendType =
    OmxColorBlendType::KhronosExtensions;
pub const OMX_ColorBlendVendorStartUnused: OmxColorBlendType =
    OmxColorBlendType::VendorStartUnused;
pub const OMX_ColorBlendMax: OmxColorBlendType = OmxColorBlendType::Max;

/// Color blend configuration (`OMX_CONFIG_COLORBLENDTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigColorBlendType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_rgb_alpha_constant: OmxU32,
    pub e_color_blend: OmxColorBlendType,
}

pub type OMX_CONFIG_COLORBLENDTYPE = OmxConfigColorBlendType;

impl Default for OmxConfigColorBlendType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_rgb_alpha_constant: 0,
            e_color_blend: OmxColorBlendType::None,
        }
    }
}

impl OmxConfigColorBlendType {
    /// Blends an 8-bit color channel according to `e_color_blend`.
    pub fn blend_channel(&self, src: u8, dst: u8, pixel_alpha: u8, odd_pixel: bool) -> u8 {
        match self.e_color_blend {
            OmxColorBlendType::None => src,
            OmxColorBlendType::AlphaConstant => {
                let a = (self.n_rgb_alpha_constant & 0xFF) as u16;
                (((a * src as u16) + ((255 - a) * dst as u16) + 127) / 255) as u8
            }
            OmxColorBlendType::AlphaPerPixel => {
                let a = pixel_alpha as u16;
                (((a * src as u16) + ((255 - a) * dst as u16) + 127) / 255) as u8
            }
            OmxColorBlendType::Alternate => {
                if odd_pixel {
                    dst
                } else {
                    src
                }
            }
            OmxColorBlendType::And => src & dst,
            OmxColorBlendType::Or => src | dst,
            OmxColorBlendType::Invert => !src,
            OmxColorBlendType::KhronosExtensions
            | OmxColorBlendType::VendorStartUnused
            | OmxColorBlendType::Max => src,
        }
    }
}

/// Hold frame dimension (`OMX_FRAMESIZETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxFrameSizeType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_width: OmxU32,
    pub n_height: OmxU32,
}

pub type OMX_FRAMESIZETYPE = OmxFrameSizeType;

impl Default for OmxFrameSizeType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_width: 0,
            n_height: 0,
        }
    }
}

impl OmxFrameSizeType {
    pub fn new(port_index: OmxU32, width: OmxU32, height: OmxU32) -> Self {
        Self {
            n_port_index: port_index,
            n_width: width,
            n_height: height,
            ..Self::default()
        }
    }

    #[inline]
    pub const fn pixel_count(&self) -> u64 {
        (self.n_width as u64) * (self.n_height as u64)
    }
}

/// Rotation configuration (`OMX_CONFIG_ROTATIONTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigRotationType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_rotation: OmxS32,
}

pub type OMX_CONFIG_ROTATIONTYPE = OmxConfigRotationType;

impl Default for OmxConfigRotationType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_rotation: 0,
        }
    }
}

impl OmxConfigRotationType {
    /// Normalizes `n_rotation` degrees into `[0, 360)`.
    #[inline]
    pub const fn normalized_degrees(&self) -> i32 {
        ((self.n_rotation % 360) + 360) % 360
    }
}

/// Possible mirroring directions for pre/post processing (`OMX_MIRRORTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxMirrorType {
    #[default]
    None = 0,
    Vertical = 1,
    Horizontal = 2,
    Both = 3,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_MIRRORTYPE = OmxMirrorType;
pub const OMX_MirrorNone: OmxMirrorType = OmxMirrorType::None;
pub const OMX_MirrorVertical: OmxMirrorType = OmxMirrorType::Vertical;
pub const OMX_MirrorHorizontal: OmxMirrorType = OmxMirrorType::Horizontal;
pub const OMX_MirrorBoth: OmxMirrorType = OmxMirrorType::Both;
pub const OMX_MirrorKhronosExtensions: OmxMirrorType = OmxMirrorType::KhronosExtensions;
pub const OMX_MirrorVendorStartUnused: OmxMirrorType = OmxMirrorType::VendorStartUnused;
pub const OMX_MirrorMax: OmxMirrorType = OmxMirrorType::Max;

/// Mirroring configuration (`OMX_CONFIG_MIRRORTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigMirrorType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_mirror: OmxMirrorType,
}

pub type OMX_CONFIG_MIRRORTYPE = OmxConfigMirrorType;

impl Default for OmxConfigMirrorType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_mirror: OmxMirrorType::None,
        }
    }
}

/// Position information only (`OMX_CONFIG_POINTTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigPointType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_x: OmxS32,
    pub n_y: OmxS32,
}

pub type OMX_CONFIG_POINTTYPE = OmxConfigPointType;

impl Default for OmxConfigPointType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_x: 0,
            n_y: 0,
        }
    }
}

/// Frame size plus position (`OMX_CONFIG_RECTTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigRectType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_left: OmxS32,
    pub n_top: OmxS32,
    pub n_width: OmxU32,
    pub n_height: OmxU32,
}

pub type OMX_CONFIG_RECTTYPE = OmxConfigRectType;

impl Default for OmxConfigRectType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_left: 0,
            n_top: 0,
            n_width: 0,
            n_height: 0,
        }
    }
}

impl OmxConfigRectType {
    pub fn new(
        port_index: OmxU32,
        left: OmxS32,
        top: OmxS32,
        width: OmxU32,
        height: OmxU32,
    ) -> Self {
        Self {
            n_port_index: port_index,
            n_left: left,
            n_top: top,
            n_width: width,
            n_height: height,
            ..Self::default()
        }
    }

    #[inline]
    pub const fn contains_point(&self, x: OmxS32, y: OmxS32) -> bool {
        let right = (self.n_left as i64) + (self.n_width as i64);
        let bottom = (self.n_top as i64) + (self.n_height as i64);
        (x as i64) >= (self.n_left as i64)
            && (x as i64) < right
            && (y as i64) >= (self.n_top as i64)
            && (y as i64) < bottom
    }

    #[inline]
    pub const fn area(&self) -> u64 {
        (self.n_width as u64) * (self.n_height as u64)
    }
}

/// Deblocking state; required to be set up before starting the codec (`OMX_PARAM_DEBLOCKINGTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxParamDeblockingType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_deblocking: OmxBool,
}

pub type OMX_PARAM_DEBLOCKINGTYPE = OmxParamDeblockingType;

impl Default for OmxParamDeblockingType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_deblocking: OmxBool::False,
        }
    }
}

/// Stabilization state (`OMX_CONFIG_FRAMESTABTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigFrameStabType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_stab: OmxBool,
}

pub type OMX_CONFIG_FRAMESTABTYPE = OmxConfigFrameStabType;

impl Default for OmxConfigFrameStabType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_stab: OmxBool::False,
        }
    }
}

/// White Balance control type (`OMX_WHITEBALCONTROLTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxWhiteBalControlType {
    #[default]
    Off = 0,
    Auto = 1,
    SunLight = 2,
    Cloudy = 3,
    Shade = 4,
    Tungsten = 5,
    Fluorescent = 6,
    Incandescent = 7,
    Flash = 8,
    Horizon = 9,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_WHITEBALCONTROLTYPE = OmxWhiteBalControlType;
pub const OMX_WhiteBalControlOff: OmxWhiteBalControlType = OmxWhiteBalControlType::Off;
pub const OMX_WhiteBalControlAuto: OmxWhiteBalControlType = OmxWhiteBalControlType::Auto;
pub const OMX_WhiteBalControlSunLight: OmxWhiteBalControlType = OmxWhiteBalControlType::SunLight;
pub const OMX_WhiteBalControlCloudy: OmxWhiteBalControlType = OmxWhiteBalControlType::Cloudy;
pub const OMX_WhiteBalControlShade: OmxWhiteBalControlType = OmxWhiteBalControlType::Shade;
pub const OMX_WhiteBalControlTungsten: OmxWhiteBalControlType = OmxWhiteBalControlType::Tungsten;
pub const OMX_WhiteBalControlFluorescent: OmxWhiteBalControlType =
    OmxWhiteBalControlType::Fluorescent;
pub const OMX_WhiteBalControlIncandescent: OmxWhiteBalControlType =
    OmxWhiteBalControlType::Incandescent;
pub const OMX_WhiteBalControlFlash: OmxWhiteBalControlType = OmxWhiteBalControlType::Flash;
pub const OMX_WhiteBalControlHorizon: OmxWhiteBalControlType = OmxWhiteBalControlType::Horizon;
pub const OMX_WhiteBalControlKhronosExtensions: OmxWhiteBalControlType =
    OmxWhiteBalControlType::KhronosExtensions;
pub const OMX_WhiteBalControlVendorStartUnused: OmxWhiteBalControlType =
    OmxWhiteBalControlType::VendorStartUnused;
pub const OMX_WhiteBalControlMax: OmxWhiteBalControlType = OmxWhiteBalControlType::Max;

/// White Balance control configuration (`OMX_CONFIG_WHITEBALCONTROLTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigWhiteBalControlType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_white_bal_control: OmxWhiteBalControlType,
}

pub type OMX_CONFIG_WHITEBALCONTROLTYPE = OmxConfigWhiteBalControlType;

impl Default for OmxConfigWhiteBalControlType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_white_bal_control: OmxWhiteBalControlType::Off,
        }
    }
}

/// Exposure control type (`OMX_EXPOSURECONTROLTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxExposureControlType {
    #[default]
    Off = 0,
    Auto = 1,
    Night = 2,
    BackLight = 3,
    SpotLight = 4,
    Sports = 5,
    Snow = 6,
    Beach = 7,
    LargeAperture = 8,
    SmallApperture = 9,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_EXPOSURECONTROLTYPE = OmxExposureControlType;
pub const OMX_ExposureControlOff: OmxExposureControlType = OmxExposureControlType::Off;
pub const OMX_ExposureControlAuto: OmxExposureControlType = OmxExposureControlType::Auto;
pub const OMX_ExposureControlNight: OmxExposureControlType = OmxExposureControlType::Night;
pub const OMX_ExposureControlBackLight: OmxExposureControlType = OmxExposureControlType::BackLight;
pub const OMX_ExposureControlSpotLight: OmxExposureControlType = OmxExposureControlType::SpotLight;
pub const OMX_ExposureControlSports: OmxExposureControlType = OmxExposureControlType::Sports;
pub const OMX_ExposureControlSnow: OmxExposureControlType = OmxExposureControlType::Snow;
pub const OMX_ExposureControlBeach: OmxExposureControlType = OmxExposureControlType::Beach;
pub const OMX_ExposureControlLargeAperture: OmxExposureControlType =
    OmxExposureControlType::LargeAperture;
pub const OMX_ExposureControlSmallApperture: OmxExposureControlType =
    OmxExposureControlType::SmallApperture;
pub const OMX_ExposureControlKhronosExtensions: OmxExposureControlType =
    OmxExposureControlType::KhronosExtensions;
pub const OMX_ExposureControlVendorStartUnused: OmxExposureControlType =
    OmxExposureControlType::VendorStartUnused;
pub const OMX_ExposureControlMax: OmxExposureControlType = OmxExposureControlType::Max;

/// Exposure control configuration (`OMX_CONFIG_EXPOSURECONTROLTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigExposureControlType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_exposure_control: OmxExposureControlType,
}

pub type OMX_CONFIG_EXPOSURECONTROLTYPE = OmxConfigExposureControlType;

impl Default for OmxConfigExposureControlType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_exposure_control: OmxExposureControlType::Off,
        }
    }
}

/// Defines sensor supported mode (`OMX_PARAM_SENSORMODETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxParamSensorModeType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    /// Single shot mode is indicated by `0`.
    pub n_frame_rate: OmxU32,
    /// Enable for single shot, disable for streaming.
    pub b_one_shot: OmxBool,
    pub s_frame_size: OmxFrameSizeType,
}

pub type OMX_PARAM_SENSORMODETYPE = OmxParamSensorModeType;

impl Default for OmxParamSensorModeType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_frame_rate: 0,
            b_one_shot: OmxBool::False,
            s_frame_size: OmxFrameSizeType::default(),
        }
    }
}

impl OmxParamSensorModeType {
    #[inline]
    pub const fn is_single_shot(&self) -> bool {
        self.b_one_shot.as_bool() || self.n_frame_rate == 0
    }
}

/// Defines contrast level (`OMX_CONFIG_CONTRASTTYPE`, allowed `-100..=100`, `0` = no change).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigContrastType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_contrast: OmxS32,
}

pub type OMX_CONFIG_CONTRASTTYPE = OmxConfigContrastType;

impl Default for OmxConfigContrastType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_contrast: 0,
        }
    }
}

impl OmxConfigContrastType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_CONTRASTTYPE")?;
        if !(-100..=100).contains(&self.n_contrast) {
            return Err(VlcError::InvalidArg(format!(
                "contrast {} out of range -100..=100",
                self.n_contrast
            )));
        }
        Ok(())
    }
}

/// Defines brightness level (`OMX_CONFIG_BRIGHTNESSTYPE`, `0..=100` percent).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigBrightnessType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_brightness: OmxU32,
}

pub type OMX_CONFIG_BRIGHTNESSTYPE = OmxConfigBrightnessType;

impl Default for OmxConfigBrightnessType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_brightness: 50,
        }
    }
}

impl OmxConfigBrightnessType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_BRIGHTNESSTYPE")?;
        if self.n_brightness > 100 {
            return Err(VlcError::InvalidArg(format!(
                "brightness {} out of range 0..=100",
                self.n_brightness
            )));
        }
        Ok(())
    }
}

/// Defines backlight level configuration for a video sink (`OMX_CONFIG_BACKLIGHTTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigBacklightType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    /// Backlight level `0..=100`%.
    pub n_backlight: OmxU32,
    /// Milliseconds before backlight turns off; `0` disables timeout.
    pub n_timeout: OmxU32,
}

pub type OMX_CONFIG_BACKLIGHTTYPE = OmxConfigBacklightType;

impl Default for OmxConfigBacklightType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_backlight: 100,
            n_timeout: 0,
        }
    }
}

impl OmxConfigBacklightType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_BACKLIGHTTYPE")?;
        if self.n_backlight > 100 {
            return Err(VlcError::InvalidArg(format!(
                "backlight {} out of range 0..=100",
                self.n_backlight
            )));
        }
        Ok(())
    }

    /// Returns the backlight timeout as a `VlcTick`, or `None` when timeout is disabled (`0`).
    #[inline]
    pub const fn timeout_tick(&self) -> Option<VlcTick> {
        if self.n_timeout == 0 {
            None
        } else {
            Some(vlc_tick_from_ms(self.n_timeout as i64))
        }
    }
}

/// Defines setting for Gamma (`OMX_CONFIG_GAMMATYPE`, allowed `-100..=100`, `0` = no change).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigGammaType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_gamma: OmxS32,
}

pub type OMX_CONFIG_GAMMATYPE = OmxConfigGammaType;

impl Default for OmxConfigGammaType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_gamma: 0,
        }
    }
}

impl OmxConfigGammaType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_GAMMATYPE")?;
        if !(-100..=100).contains(&self.n_gamma) {
            return Err(VlcError::InvalidArg(format!(
                "gamma {} out of range -100..=100",
                self.n_gamma
            )));
        }
        Ok(())
    }
}

/// Define for setting saturation (`OMX_CONFIG_SATURATIONTYPE`, allowed `-100..=100`, `0` = no change).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigSaturationType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_saturation: OmxS32,
}

pub type OMX_CONFIG_SATURATIONTYPE = OmxConfigSaturationType;

impl Default for OmxConfigSaturationType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_saturation: 0,
        }
    }
}

impl OmxConfigSaturationType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_SATURATIONTYPE")?;
        if !(-100..=100).contains(&self.n_saturation) {
            return Err(VlcError::InvalidArg(format!(
                "saturation {} out of range -100..=100",
                self.n_saturation
            )));
        }
        Ok(())
    }
}

/// Define for setting lightness (`OMX_CONFIG_LIGHTNESSTYPE`, allowed `-100..=100`, `0` = no change).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigLightnessType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_lightness: OmxS32,
}

pub type OMX_CONFIG_LIGHTNESSTYPE = OmxConfigLightnessType;

impl Default for OmxConfigLightnessType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_lightness: 0,
        }
    }
}

impl OmxConfigLightnessType {
    pub fn validate(&self) -> VlcResult<()> {
        validate_struct_size(self.n_size, size_of::<Self>(), "OMX_CONFIG_LIGHTNESSTYPE")?;
        if !(-100..=100).contains(&self.n_lightness) {
            return Err(VlcError::InvalidArg(format!(
                "lightness {} out of range -100..=100",
                self.n_lightness
            )));
        }
        Ok(())
    }
}

/// Plane blend configuration (`OMX_CONFIG_PLANEBLENDTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigPlaneBlendType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub n_depth: OmxU32,
    pub n_alpha: OmxU32,
}

pub type OMX_CONFIG_PLANEBLENDTYPE = OmxConfigPlaneBlendType;

impl Default for OmxConfigPlaneBlendType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            n_depth: 0,
            n_alpha: 0,
        }
    }
}

/// Define interleave type (`OMX_PARAM_INTERLEAVETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxParamInterleaveType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_enable: OmxBool,
    pub n_interleave_port_index: OmxU32,
}

pub type OMX_PARAM_INTERLEAVETYPE = OmxParamInterleaveType;

impl Default for OmxParamInterleaveType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_enable: OmxBool::False,
            n_interleave_port_index: 0,
        }
    }
}

/// Defines the picture effect used for an input picture (`OMX_TRANSITIONEFFECTTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxTransitionEffectType {
    #[default]
    None = 0,
    FadeFromBlack = 1,
    FadeToBlack = 2,
    UnspecifiedThroughConstantColor = 3,
    Dissolve = 4,
    Wipe = 5,
    UnspecifiedMixOfTwoScenes = 6,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_TRANSITIONEFFECTTYPE = OmxTransitionEffectType;
pub const OMX_EffectNone: OmxTransitionEffectType = OmxTransitionEffectType::None;
pub const OMX_EffectFadeFromBlack: OmxTransitionEffectType =
    OmxTransitionEffectType::FadeFromBlack;
pub const OMX_EffectFadeToBlack: OmxTransitionEffectType = OmxTransitionEffectType::FadeToBlack;
pub const OMX_EffectUnspecifiedThroughConstantColor: OmxTransitionEffectType =
    OmxTransitionEffectType::UnspecifiedThroughConstantColor;
pub const OMX_EffectDissolve: OmxTransitionEffectType = OmxTransitionEffectType::Dissolve;
pub const OMX_EffectWipe: OmxTransitionEffectType = OmxTransitionEffectType::Wipe;
pub const OMX_EffectUnspecifiedMixOfTwoScenes: OmxTransitionEffectType =
    OmxTransitionEffectType::UnspecifiedMixOfTwoScenes;
pub const OMX_EffectKhronosExtensions: OmxTransitionEffectType =
    OmxTransitionEffectType::KhronosExtensions;
pub const OMX_EffectVendorStartUnused: OmxTransitionEffectType =
    OmxTransitionEffectType::VendorStartUnused;
pub const OMX_EffectMax: OmxTransitionEffectType = OmxTransitionEffectType::Max;

/// Structure used to configure current transition effect (`OMX_CONFIG_TRANSITIONEFFECTTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigTransitionEffectType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_effect: OmxTransitionEffectType,
}

pub type OMX_CONFIG_TRANSITIONEFFECTTYPE = OmxConfigTransitionEffectType;

impl Default for OmxConfigTransitionEffectType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_effect: OmxTransitionEffectType::None,
        }
    }
}

/// Defines possible data unit types for encoded video data (`OMX_DATAUNITTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDataUnitType {
    #[default]
    CodedPicture = 0,
    VideoSegment = 1,
    SeveralSegments = 2,
    ArbitraryStreamSection = 3,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_DATAUNITTYPE = OmxDataUnitType;
pub const OMX_DataUnitCodedPicture: OmxDataUnitType = OmxDataUnitType::CodedPicture;
pub const OMX_DataUnitVideoSegment: OmxDataUnitType = OmxDataUnitType::VideoSegment;
pub const OMX_DataUnitSeveralSegments: OmxDataUnitType = OmxDataUnitType::SeveralSegments;
pub const OMX_DataUnitArbitraryStreamSection: OmxDataUnitType =
    OmxDataUnitType::ArbitraryStreamSection;
pub const OMX_DataUnitKhronosExtensions: OmxDataUnitType = OmxDataUnitType::KhronosExtensions;
pub const OMX_DataUnitVendorStartUnused: OmxDataUnitType = OmxDataUnitType::VendorStartUnused;
pub const OMX_DataUnitMax: OmxDataUnitType = OmxDataUnitType::Max;

/// Defines possible encapsulation types for coded video data unit (`OMX_DATAUNITENCAPSULATIONTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDataUnitEncapsulationType {
    #[default]
    ElementaryStream = 0,
    GenericPayload = 1,
    RtpPayload = 2,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_DATAUNITENCAPSULATIONTYPE = OmxDataUnitEncapsulationType;
pub const OMX_DataEncapsulationElementaryStream: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::ElementaryStream;
pub const OMX_DataEncapsulationGenericPayload: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::GenericPayload;
pub const OMX_DataEncapsulationRtpPayload: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::RtpPayload;
pub const OMX_DataEncapsulationKhronosExtensions: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::KhronosExtensions;
pub const OMX_DataEncapsulationVendorStartUnused: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::VendorStartUnused;
pub const OMX_DataEncapsulationMax: OmxDataUnitEncapsulationType =
    OmxDataUnitEncapsulationType::Max;

/// Structure used to configure the type being decoded/encoded (`OMX_PARAM_DATAUNITTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxParamDataUnitType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_unit_type: OmxDataUnitType,
    pub e_encapsulation_type: OmxDataUnitEncapsulationType,
}

pub type OMX_PARAM_DATAUNITTYPE = OmxParamDataUnitType;

impl Default for OmxParamDataUnitType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_unit_type: OmxDataUnitType::CodedPicture,
            e_encapsulation_type: OmxDataUnitEncapsulationType::ElementaryStream,
        }
    }
}

/// Defines dither types (`OMX_DITHERTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDitherType {
    #[default]
    None = 0,
    Ordered = 1,
    ErrorDiffusion = 2,
    Other = 3,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_DITHERTYPE = OmxDitherType;
pub const OMX_DitherNone: OmxDitherType = OmxDitherType::None;
pub const OMX_DitherOrdered: OmxDitherType = OmxDitherType::Ordered;
pub const OMX_DitherErrorDiffusion: OmxDitherType = OmxDitherType::ErrorDiffusion;
pub const OMX_DitherOther: OmxDitherType = OmxDitherType::Other;
pub const OMX_DitherKhronosExtensions: OmxDitherType = OmxDitherType::KhronosExtensions;
pub const OMX_DitherVendorStartUnused: OmxDitherType = OmxDitherType::VendorStartUnused;
pub const OMX_DitherMax: OmxDitherType = OmxDitherType::Max;

/// Structure used to configure current type of dithering (`OMX_CONFIG_DITHERTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigDitherType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_dither: OmxDitherType,
}

pub type OMX_CONFIG_DITHERTYPE = OmxConfigDitherType;

impl Default for OmxConfigDitherType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_dither: OmxDitherType::None,
        }
    }
}

/// Capture mode configuration (`OMX_CONFIG_CAPTUREMODETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigCaptureModeType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_continuous: OmxBool,
    pub b_frame_limited: OmxBool,
    pub n_frame_limit: OmxU32,
}

pub type OMX_CONFIG_CAPTUREMODETYPE = OmxConfigCaptureModeType;

impl Default for OmxConfigCaptureModeType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_continuous: OmxBool::False,
            b_frame_limited: OmxBool::False,
            n_frame_limit: 0,
        }
    }
}

impl OmxConfigCaptureModeType {
    /// Returns `Some(limit)` when `b_frame_limited` is true, or `None` for unlimited capture.
    #[inline]
    pub const fn effective_frame_limit(&self) -> Option<OmxU32> {
        if self.b_frame_limited.as_bool() {
            Some(self.n_frame_limit)
        } else {
            None
        }
    }
}

/// Metering mode enumeration (`OMX_METERINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxMeteringType {
    /// Center-weighted average metering.
    #[default]
    Average = 0,
    /// Spot (partial) metering.
    Spot = 1,
    /// Matrix or evaluative metering.
    Matrix = 2,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_METERINGTYPE = OmxMeteringType;
pub const OMX_MeteringModeAverage: OmxMeteringType = OmxMeteringType::Average;
pub const OMX_MeteringModeSpot: OmxMeteringType = OmxMeteringType::Spot;
pub const OMX_MeteringModeMatrix: OmxMeteringType = OmxMeteringType::Matrix;
pub const OMX_MeteringKhronosExtensions: OmxMeteringType = OmxMeteringType::KhronosExtensions;
pub const OMX_MeteringVendorStartUnused: OmxMeteringType = OmxMeteringType::VendorStartUnused;
pub const OMX_EVModeMax: OmxMeteringType = OmxMeteringType::Max;

/// Exposure value configuration (`OMX_CONFIG_EXPOSUREVALUETYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigExposureValueType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_metering: OmxMeteringType,
    /// Fixed-point value stored as Q16.
    pub x_ev_compensation: OmxS32,
    /// Q16 format (e.g. `2 << 16` implies "f/2").
    pub n_aperture_f_number: OmxU32,
    pub b_auto_aperture: OmxBool,
    /// Shutter speed in milliseconds.
    pub n_shutter_speed_msec: OmxU32,
    pub b_auto_shutter_speed: OmxBool,
    /// ISO sensitivity (e.g. `100` implies "ISO 100").
    pub n_sensitivity: OmxU32,
    pub b_auto_sensitivity: OmxBool,
}

pub type OMX_CONFIG_EXPOSUREVALUETYPE = OmxConfigExposureValueType;

impl Default for OmxConfigExposureValueType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_metering: OmxMeteringType::Average,
            x_ev_compensation: 0,
            n_aperture_f_number: 0,
            b_auto_aperture: OmxBool::True,
            n_shutter_speed_msec: 0,
            b_auto_shutter_speed: OmxBool::True,
            n_sensitivity: 100,
            b_auto_sensitivity: OmxBool::True,
        }
    }
}

impl OmxConfigExposureValueType {
    #[inline]
    pub fn ev_compensation_f64(&self) -> f64 {
        f64_from_q16(self.x_ev_compensation)
    }

    #[inline]
    pub fn aperture_f_number_f64(&self) -> f64 {
        f64_from_uq16(self.n_aperture_f_number)
    }

    #[inline]
    pub const fn shutter_speed_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.n_shutter_speed_msec as i64)
    }
}

/// Focus region configuration (`OMX_CONFIG_FOCUSREGIONTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxConfigFocusRegionType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub b_center: OmxBool,
    pub b_left: OmxBool,
    pub b_right: OmxBool,
    pub b_top: OmxBool,
    pub b_bottom: OmxBool,
    pub b_top_left: OmxBool,
    pub b_top_right: OmxBool,
    pub b_bottom_left: OmxBool,
    pub b_bottom_right: OmxBool,
}

pub type OMX_CONFIG_FOCUSREGIONTYPE = OmxConfigFocusRegionType;

impl Default for OmxConfigFocusRegionType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            b_center: OmxBool::True,
            b_left: OmxBool::False,
            b_right: OmxBool::False,
            b_top: OmxBool::False,
            b_bottom: OmxBool::False,
            b_top_left: OmxBool::False,
            b_top_right: OmxBool::False,
            b_bottom_left: OmxBool::False,
            b_bottom_right: OmxBool::False,
        }
    }
}

impl OmxConfigFocusRegionType {
    /// Counts how many focus regions are currently enabled.
    pub const fn active_region_count(&self) -> usize {
        let flags = [
            self.b_center,
            self.b_left,
            self.b_right,
            self.b_top,
            self.b_bottom,
            self.b_top_left,
            self.b_top_right,
            self.b_bottom_left,
            self.b_bottom_right,
        ];
        let mut count = 0;
        let mut i = 0;
        while i < flags.len() {
            if flags[i].as_bool() {
                count += 1;
            }
            i += 1;
        }
        count
    }
}

/// Focus Status type (`OMX_FOCUSSTATUSTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxFocusStatusType {
    #[default]
    Off = 0,
    Request = 1,
    Reached = 2,
    UnableToReach = 3,
    Lost = 4,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

pub type OMX_FOCUSSTATUSTYPE = OmxFocusStatusType;
pub const OMX_FocusStatusOff: OmxFocusStatusType = OmxFocusStatusType::Off;
pub const OMX_FocusStatusRequest: OmxFocusStatusType = OmxFocusStatusType::Request;
pub const OMX_FocusStatusReached: OmxFocusStatusType = OmxFocusStatusType::Reached;
pub const OMX_FocusStatusUnableToReach: OmxFocusStatusType = OmxFocusStatusType::UnableToReach;
pub const OMX_FocusStatusLost: OmxFocusStatusType = OmxFocusStatusType::Lost;
pub const OMX_FocusStatusKhronosExtensions: OmxFocusStatusType =
    OmxFocusStatusType::KhronosExtensions;
pub const OMX_FocusStatusVendorStartUnused: OmxFocusStatusType =
    OmxFocusStatusType::VendorStartUnused;
pub const OMX_FocusStatusMax: OmxFocusStatusType = OmxFocusStatusType::Max;

/// Focus status configuration (`OMX_PARAM_FOCUSSTATUSTYPE`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OmxParamFocusStatusType {
    pub n_size: OmxU32,
    pub n_version: OmxVersionType,
    pub n_port_index: OmxU32,
    pub e_focus_status: OmxFocusStatusType,
    pub b_center_status: OmxBool,
    pub b_left_status: OmxBool,
    pub b_right_status: OmxBool,
    pub b_top_status: OmxBool,
    pub b_bottom_status: OmxBool,
    pub b_top_left_status: OmxBool,
    pub b_top_right_status: OmxBool,
    pub b_bottom_left_status: OmxBool,
    pub b_bottom_right_status: OmxBool,
}

pub type OMX_PARAM_FOCUSSTATUSTYPE = OmxParamFocusStatusType;

impl Default for OmxParamFocusStatusType {
    fn default() -> Self {
        Self {
            n_size: size_of::<Self>() as u32,
            n_version: OmxVersionType::SPEC_1_1_0_0,
            n_port_index: 0,
            e_focus_status: OmxFocusStatusType::Off,
            b_center_status: OmxBool::False,
            b_left_status: OmxBool::False,
            b_right_status: OmxBool::False,
            b_top_status: OmxBool::False,
            b_bottom_status: OmxBool::False,
            b_top_left_status: OmxBool::False,
            b_top_right_status: OmxBool::False,
            b_bottom_left_status: OmxBool::False,
            b_bottom_right_status: OmxBool::False,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_format_discriminants_and_classification() {
        assert_eq!(OMX_COLOR_FormatUnused as u32, 0);
        assert_eq!(OMX_COLOR_FormatYUV420Planar as u32, 19);
        assert_eq!(OMX_COLOR_FormatYUV420SemiPlanar as u32, 21);
        assert_eq!(OMX_COLOR_Format24BitABGR6666 as u32, 43);
        assert_eq!(OMX_COLOR_FormatKhronosExtensions as u32, 0x6F00_0000);
        assert_eq!(OMX_COLOR_FormatVendorStartUnused as u32, 0x7F00_0000);
        assert_eq!(OMX_COLOR_FormatMax as u32, 0x7FFF_FFFF);

        assert_eq!(
            OmxColorFormatType::try_from(19).unwrap(),
            OmxColorFormatType::Yuv420Planar
        );
        assert!(OmxColorFormatType::try_from(0x7F00_0042).is_err());
        assert!(is_vendor_extension_value(0x7F00_0042));
        assert!(is_khronos_extension_value(0x6F00_0010));

        assert!(OmxColorFormatType::Yuv420Planar.is_yuv());
        assert!(!OmxColorFormatType::Yuv420Planar.is_rgb());
        assert!(OmxColorFormatType::Argb8888_32bit.is_rgb());
        assert_eq!(OmxColorFormatType::Yuv420Planar.bits_per_pixel(), Some(12));
        assert_eq!(OmxColorFormatType::Argb8888_32bit.bits_per_pixel(), Some(32));
    }

    #[test]
    fn version_and_q16_scale_and_color_conversion() {
        let v = OmxVersionType::SPEC_1_1_2_0;
        let packed = v.to_u32();
        assert_eq!(OmxVersionType::from_u32(packed), v);
        assert_eq!(v.to_string(), "1.1.2.0");

        let scale = OmxConfigScaleFactorType::from_factors(1, 1.5, 0.5);
        assert!(scale.validate().is_ok());
        assert_eq!(scale.x_width, 0x0001_8000);
        assert_eq!(scale.x_height, 0x0000_8000);
        assert_eq!(scale.scale_dimensions(1920, 1080), (2880, 540));

        let cc = OmxConfigColorConversionType::default();
        assert!(cc.validate().is_ok());
        assert_eq!(cc.transform_u8([10, 128, 240]), [10, 128, 240]);
    }

    #[test]
    fn config_validations_and_helpers() {
        let mut contrast = OmxConfigContrastType::default();
        assert!(contrast.validate().is_ok());
        contrast.n_contrast = -101;
        assert!(contrast.validate().is_err());

        let mut brightness = OmxConfigBrightnessType::default();
        assert!(brightness.validate().is_ok());
        brightness.n_brightness = 101;
        assert!(brightness.validate().is_err());

        let mut backlight = OmxConfigBacklightType::default();
        assert_eq!(backlight.timeout_tick(), None);
        backlight.n_timeout = 2500;
        assert_eq!(backlight.timeout_tick(), Some(vlc_tick_from_ms(2500)));

        let rect = OmxConfigRectType::new(0, 10, 20, 100, 50);
        assert!(rect.contains_point(10, 20));
        assert!(!rect.contains_point(110, 20));
        assert_eq!(rect.area(), 5000);

        let key = OmxConfigColorKeyType {
            n_argb_color: 0x00FF_00FF,
            n_argb_mask: 0x00FF_FFFF,
            ..Default::default()
        };
        assert!(key.matches_argb(0x80FF_00FF));
        assert!(!key.matches_argb(0x80FE_00FF));
    }

    #[test]
    fn camera_exposure_focus_and_blend() {
        let ev = OmxConfigExposureValueType {
            x_ev_compensation: q16_from_f64(-1.5),
            n_aperture_f_number: uq16_from_f64(2.5),
            n_shutter_speed_msec: 20,
            ..Default::default()
        };
        assert!((ev.ev_compensation_f64() + 1.5).abs() < 1e-4);
        assert!((ev.aperture_f_number_f64() - 2.5).abs() < 1e-4);
        assert_eq!(ev.shutter_speed_tick(), vlc_tick_from_ms(20));

        let focus = OmxConfigFocusRegionType {
            b_center: OmxBool::True,
            b_top_left: OmxBool::True,
            ..Default::default()
        };
        assert_eq!(focus.active_region_count(), 2);

        let blend = OmxConfigColorBlendType {
            e_color_blend: OmxColorBlendType::AlphaConstant,
            n_rgb_alpha_constant: 0,
            ..Default::default()
        };
        assert_eq!(blend.blend_channel(200, 50, 255, false), 50);
    }
}
