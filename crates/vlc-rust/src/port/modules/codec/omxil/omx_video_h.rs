//! Safe pure-Rust port of `videolan/vlc` header `modules/codec/omxil/OMX_Video.h`
//! (OpenMAX IL version 1.1.2 — Video Domain parameters and configuration types).
//!
//! Upstream provenance:
//! - File: `modules/codec/omxil/OMX_Video.h` in `videolan/vlc`
//! - Upstream VLC license: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Original OpenMAX IL 1.1.2 header copyright: Copyright (c) 2008 The Khronos Group Inc. (MIT-style permission notice)

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::fmt;

use crate::prelude::{VlcError, VlcFourcc, VlcRational, VlcResult};

// ---------------------------------------------------------------------------
// Self-contained OpenMAX IL primitive & IVCommon definitions required by OMX_Video.h
// ---------------------------------------------------------------------------

/// 8-bit unsigned integer (`OMX_U8`).
pub type OMX_U8 = u8;
/// 8-bit signed integer (`OMX_S8`).
pub type OMX_S8 = i8;
/// 16-bit unsigned integer (`OMX_U16`).
pub type OMX_U16 = u16;
/// 16-bit signed integer (`OMX_S16`).
pub type OMX_S16 = i16;
/// 32-bit unsigned integer (`OMX_U32`).
pub type OMX_U32 = u32;
/// 32-bit signed integer (`OMX_S32`).
pub type OMX_S32 = i32;

/// Platform-specific native display device handle (`OMX_NATIVE_DEVICETYPE`).
pub type OMX_NATIVE_DEVICETYPE = usize;
/// Platform-specific native window handle (`OMX_NATIVE_WINDOWTYPE`).
pub type OMX_NATIVE_WINDOWTYPE = usize;
/// Safe string representation for `OMX_STRING`.
pub type OMX_STRING = Option<String>;

/// Wildcard index selecting all entities / ports (`OMX_ALL`).
pub const OMX_ALL: OMX_U32 = 0xFFFF_FFFF;

/// Standard OpenMAX IL 1.1 structure version (`1.1.0.0`).
pub const OMX_VERSION_1_1_0_0: OMX_VERSIONTYPE = OMX_VERSIONTYPE::new(1, 1, 0, 0);

/// OpenMAX IL boolean enumeration (`OMX_BOOL`), 32-bit aligned.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_BOOL {
    #[default]
    OMX_FALSE = 0,
    OMX_TRUE = 1,
    OMX_BOOL_MAX = 0x7FFF_FFFF,
}

impl OMX_BOOL {
    #[inline]
    pub const fn as_bool(self) -> bool {
        matches!(self, Self::OMX_TRUE)
    }

    #[inline]
    pub const fn from_bool(v: bool) -> Self {
        if v { Self::OMX_TRUE } else { Self::OMX_FALSE }
    }
}

impl From<bool> for OMX_BOOL {
    #[inline]
    fn from(v: bool) -> Self {
        Self::from_bool(v)
    }
}

impl From<OMX_BOOL> for bool {
    #[inline]
    fn from(v: OMX_BOOL) -> Self {
        v.as_bool()
    }
}

/// OpenMAX IL component/structure version (`OMX_VERSIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OMX_VERSIONTYPE {
    pub nVersionMajor: OMX_U8,
    pub nVersionMinor: OMX_U8,
    pub nRevision: OMX_U8,
    pub nStep: OMX_U8,
}

impl Default for OMX_VERSIONTYPE {
    fn default() -> Self {
        OMX_VERSION_1_1_0_0
    }
}

impl OMX_VERSIONTYPE {
    pub const fn new(major: u8, minor: u8, revision: u8, step: u8) -> Self {
        Self {
            nVersionMajor: major,
            nVersionMinor: minor,
            nRevision: revision,
            nStep: step,
        }
    }

    pub const fn from_u32(raw: u32) -> Self {
        let [maj, min, rev, step] = raw.to_le_bytes();
        Self::new(maj, min, rev, step)
    }

    pub const fn to_u32(self) -> u32 {
        u32::from_le_bytes([
            self.nVersionMajor,
            self.nVersionMinor,
            self.nRevision,
            self.nStep,
        ])
    }
}

impl fmt::Display for OMX_VERSIONTYPE {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}.{}",
            self.nVersionMajor, self.nVersionMinor, self.nRevision, self.nStep
        )
    }
}

/// Uncompressed image/video color format enumeration (`OMX_COLOR_FORMATTYPE` from `OMX_IVCommon.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_COLOR_FORMATTYPE {
    #[default]
    OMX_COLOR_FormatUnused = 0,
    OMX_COLOR_FormatMonochrome = 1,
    OMX_COLOR_Format8bitRGB332 = 2,
    OMX_COLOR_Format12bitRGB444 = 3,
    OMX_COLOR_Format16bitARGB4444 = 4,
    OMX_COLOR_Format16bitARGB1555 = 5,
    OMX_COLOR_Format16bitRGB565 = 6,
    OMX_COLOR_Format16bitBGR565 = 7,
    OMX_COLOR_Format18bitRGB666 = 8,
    OMX_COLOR_Format18bitARGB1665 = 9,
    OMX_COLOR_Format19bitARGB1666 = 10,
    OMX_COLOR_Format24bitRGB888 = 11,
    OMX_COLOR_Format24bitBGR888 = 12,
    OMX_COLOR_Format24bitARGB1887 = 13,
    OMX_COLOR_Format25bitARGB1888 = 14,
    OMX_COLOR_Format32bitBGRA8888 = 15,
    OMX_COLOR_Format32bitARGB8888 = 16,
    OMX_COLOR_FormatYUV411Planar = 17,
    OMX_COLOR_FormatYUV411PackedPlanar = 18,
    OMX_COLOR_FormatYUV420Planar = 19,
    OMX_COLOR_FormatYUV420PackedPlanar = 20,
    OMX_COLOR_FormatYUV420SemiPlanar = 21,
    OMX_COLOR_FormatYUV422Planar = 22,
    OMX_COLOR_FormatYUV422PackedPlanar = 23,
    OMX_COLOR_FormatYUV422SemiPlanar = 24,
    OMX_COLOR_FormatYCbYCr = 25,
    OMX_COLOR_FormatYCrYCb = 26,
    OMX_COLOR_FormatCbYCrY = 27,
    OMX_COLOR_FormatCrYCbY = 28,
    OMX_COLOR_FormatYUV444Interleaved = 29,
    OMX_COLOR_FormatRawBayer8bit = 30,
    OMX_COLOR_FormatRawBayer10bit = 31,
    OMX_COLOR_FormatRawBayer8bitcompressed = 32,
    OMX_COLOR_FormatL2 = 33,
    OMX_COLOR_FormatL4 = 34,
    OMX_COLOR_FormatL8 = 35,
    OMX_COLOR_FormatL16 = 36,
    OMX_COLOR_FormatL24 = 37,
    OMX_COLOR_FormatL32 = 38,
    OMX_COLOR_FormatYUV420PackedSemiPlanar = 39,
    OMX_COLOR_FormatYUV422PackedSemiPlanar = 40,
    OMX_COLOR_Format18BitBGR666 = 41,
    OMX_COLOR_Format24BitARGB6666 = 42,
    OMX_COLOR_Format24BitABGR6666 = 43,
    OMX_COLOR_FormatKhronosExtensions = 0x6F00_0000,
    OMX_COLOR_FormatVendorStartUnused = 0x7F00_0000,
    OMX_COLOR_FormatMax = 0x7FFF_FFFF,
}

// ---------------------------------------------------------------------------
// OMX_Video.h Enums and Structures
// ---------------------------------------------------------------------------

/// Enumeration used to define the possible video compression codings (`OMX_VIDEO_CODINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_CODINGTYPE {
    /// Value when coding is N/A.
    #[default]
    OMX_VIDEO_CodingUnused = 0,
    /// Autodetection of coding type.
    OMX_VIDEO_CodingAutoDetect = 1,
    /// MPEG-2 (AKA: H.262).
    OMX_VIDEO_CodingMPEG2 = 2,
    /// H.263.
    OMX_VIDEO_CodingH263 = 3,
    /// MPEG-4.
    OMX_VIDEO_CodingMPEG4 = 4,
    /// All versions of Windows Media Video.
    OMX_VIDEO_CodingWMV = 5,
    /// All versions of Real Video.
    OMX_VIDEO_CodingRV = 6,
    /// H.264/AVC.
    OMX_VIDEO_CodingAVC = 7,
    /// Motion JPEG.
    OMX_VIDEO_CodingMJPEG = 8,
    /// Reserved region for introducing Khronos Standard Extensions.
    OMX_VIDEO_CodingKhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    OMX_VIDEO_CodingVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_CodingMax = 0x7FFF_FFFF,
}

impl OMX_VIDEO_CODINGTYPE {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::OMX_VIDEO_CodingUnused),
            1 => Some(Self::OMX_VIDEO_CodingAutoDetect),
            2 => Some(Self::OMX_VIDEO_CodingMPEG2),
            3 => Some(Self::OMX_VIDEO_CodingH263),
            4 => Some(Self::OMX_VIDEO_CodingMPEG4),
            5 => Some(Self::OMX_VIDEO_CodingWMV),
            6 => Some(Self::OMX_VIDEO_CodingRV),
            7 => Some(Self::OMX_VIDEO_CodingAVC),
            8 => Some(Self::OMX_VIDEO_CodingMJPEG),
            0x6F00_0000 => Some(Self::OMX_VIDEO_CodingKhronosExtensions),
            0x7F00_0000 => Some(Self::OMX_VIDEO_CodingVendorStartUnused),
            0x7FFF_FFFF => Some(Self::OMX_VIDEO_CodingMax),
            _ => None,
        }
    }

    /// Maps standard OpenMAX IL video coding formats to representative VLC `VlcFourcc` codes.
    pub const fn to_vlc_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::OMX_VIDEO_CodingMPEG2 => Some(VlcFourcc::from_bytes(*b"mpgv")),
            Self::OMX_VIDEO_CodingH263 => Some(VlcFourcc::from_bytes(*b"h263")),
            Self::OMX_VIDEO_CodingMPEG4 => Some(VlcFourcc::from_bytes(*b"mp4v")),
            Self::OMX_VIDEO_CodingWMV => Some(VlcFourcc::from_bytes(*b"WMV3")),
            Self::OMX_VIDEO_CodingRV => Some(VlcFourcc::from_bytes(*b"RV40")),
            Self::OMX_VIDEO_CodingAVC => Some(VlcFourcc::from_bytes(*b"h264")),
            Self::OMX_VIDEO_CodingMJPEG => Some(VlcFourcc::from_bytes(*b"MJPG")),
            _ => None,
        }
    }

    /// Maps common VLC video codec `VlcFourcc` values to `OMX_VIDEO_CODINGTYPE`.
    pub fn from_vlc_fourcc(fcc: VlcFourcc) -> Option<Self> {
        match &fcc.to_bytes() {
            b"mpgv" | b"mp2v" => Some(Self::OMX_VIDEO_CodingMPEG2),
            b"h263" | b"H263" => Some(Self::OMX_VIDEO_CodingH263),
            b"mp4v" | b"MP4V" | b"XVID" | b"DIVX" => Some(Self::OMX_VIDEO_CodingMPEG4),
            b"WMV1" | b"WMV2" | b"WMV3" | b"WVC1" => Some(Self::OMX_VIDEO_CodingWMV),
            b"RV10" | b"RV20" | b"RV30" | b"RV40" => Some(Self::OMX_VIDEO_CodingRV),
            b"h264" | b"H264" | b"avc1" | b"AVC1" => Some(Self::OMX_VIDEO_CodingAVC),
            b"MJPG" | b"mjpg" | b"JPEG" => Some(Self::OMX_VIDEO_CodingMJPEG),
            _ => None,
        }
    }
}

/// Converts a Q16 fixed-point OpenMAX framerate (`xFramerate`) to `VlcRational`.
///
/// In OpenMAX IL, `xFramerate` is stored as Q16.16 frames per second (`fps * 65536`).
pub const fn omx_q16_to_rational(x_framerate: OMX_U32) -> VlcRational {
    VlcRational::new(x_framerate, 1 << 16)
}

/// Converts a `VlcRational` framerate to OpenMAX Q16 fixed-point (`xFramerate`).
pub fn rational_to_omx_q16(fps: VlcRational) -> VlcResult<OMX_U32> {
    if fps.den == 0 {
        return Err(VlcError::InvalidArg(
            "framerate denominator cannot be zero".to_string(),
        ));
    }
    let scaled = ((fps.num as u64) << 16) / (fps.den as u64);
    OMX_U32::try_from(scaled)
        .map_err(|_| VlcError::InvalidArg("Q16 framerate overflows OMX_U32".to_string()))
}

/// Data structure used to define a video path (`OMX_VIDEO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OMX_VIDEO_PORTDEFINITIONTYPE {
    /// MIME type of data for the port.
    pub cMIMEType: OMX_STRING,
    /// Platform specific reference for a display if a sink, otherwise 0.
    pub pNativeRender: OMX_NATIVE_DEVICETYPE,
    /// Width of frame to be used on channel if uncompressed format is used (0 = unknown/variable).
    pub nFrameWidth: OMX_U32,
    /// Height of frame to be used on channel if uncompressed format is used (0 = unknown/variable).
    pub nFrameHeight: OMX_U32,
    /// Bytes per span of an image; negative stride indicates bottom-up image.
    pub nStride: OMX_S32,
    /// Height used when encoding in slices.
    pub nSliceHeight: OMX_U32,
    /// Bit rate of frame to be used on channel if compressed format is used.
    pub nBitrate: OMX_U32,
    /// Frame rate in Q16 frames per second.
    pub xFramerate: OMX_U32,
    /// Turns on error concealment if supported by the OMX component.
    pub bFlagErrorConcealment: OMX_BOOL,
    /// Compression format; when `OMX_VIDEO_CodingUnused`, `eColorFormat` is used.
    pub eCompressionFormat: OMX_VIDEO_CODINGTYPE,
    /// Decompressed color format used by this component.
    pub eColorFormat: OMX_COLOR_FORMATTYPE,
    /// Platform specific reference for a window object if a display sink, otherwise 0.
    pub pNativeWindow: OMX_NATIVE_WINDOWTYPE,
}

impl OMX_VIDEO_PORTDEFINITIONTYPE {
    /// Returns whether the port definition carries compressed video rather than raw frames.
    pub const fn is_compressed(&self) -> bool {
        !matches!(self.eCompressionFormat, OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingUnused)
    }

    /// Returns the Q16 framerate as a `VlcRational`.
    pub const fn framerate_rational(&self) -> VlcRational {
        omx_q16_to_rational(self.xFramerate)
    }
}

/// Port format parameter (`OMX_VIDEO_PARAM_PORTFORMATTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_PORTFORMATTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nIndex: OMX_U32,
    pub eCompressionFormat: OMX_VIDEO_CODINGTYPE,
    pub eColorFormat: OMX_COLOR_FORMATTYPE,
    pub xFramerate: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_PORTFORMATTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nIndex: 0,
            eCompressionFormat: OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingUnused,
            eColorFormat: OMX_COLOR_FORMATTYPE::OMX_COLOR_FormatUnused,
            xFramerate: 0,
        }
    }
}

/// Structure for configuring video compression quantization parameter values (`OMX_VIDEO_PARAM_QUANTIZATIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_QUANTIZATIONTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// QP value to use for I (index) frames.
    pub nQpI: OMX_U32,
    /// QP value to use for P frames.
    pub nQpP: OMX_U32,
    /// QP value to use for bidirectional (B) frames.
    pub nQpB: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_QUANTIZATIONTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nQpI: 0,
            nQpP: 0,
            nQpB: 0,
        }
    }
}

/// Structure for configuration of video fast update parameters (`OMX_VIDEO_PARAM_VIDEOFASTUPDATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_VIDEOFASTUPDATETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnableVFU: OMX_BOOL,
    pub nFirstGOB: OMX_U32,
    pub nFirstMB: OMX_U32,
    pub nNumMBs: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_VIDEOFASTUPDATETYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            bEnableVFU: OMX_BOOL::OMX_FALSE,
            nFirstGOB: 0,
            nFirstMB: 0,
            nNumMBs: 0,
        }
    }
}

/// Enumeration of possible bitrate control types (`OMX_VIDEO_CONTROLRATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_CONTROLRATETYPE {
    #[default]
    OMX_Video_ControlRateDisable = 0,
    OMX_Video_ControlRateVariable = 1,
    OMX_Video_ControlRateConstant = 2,
    OMX_Video_ControlRateVariableSkipFrames = 3,
    OMX_Video_ControlRateConstantSkipFrames = 4,
    OMX_Video_ControlRateKhronosExtensions = 0x6F00_0000,
    OMX_Video_ControlRateVendorStartUnused = 0x7F00_0000,
    OMX_Video_ControlRateMax = 0x7FFF_FFFF,
}

/// Structure for configuring bitrate mode of a codec (`OMX_VIDEO_PARAM_BITRATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_BITRATETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub eControlRate: OMX_VIDEO_CONTROLRATETYPE,
    pub nTargetBitrate: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_BITRATETYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eControlRate: OMX_VIDEO_CONTROLRATETYPE::OMX_Video_ControlRateDisable,
            nTargetBitrate: 0,
        }
    }
}

/// Enumeration of possible motion vector (MV) accuracy types (`OMX_VIDEO_MOTIONVECTORTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_MOTIONVECTORTYPE {
    #[default]
    OMX_Video_MotionVectorPixel = 0,
    OMX_Video_MotionVectorHalfPel = 1,
    OMX_Video_MotionVectorQuarterPel = 2,
    OMX_Video_MotionVectorEighthPel = 3,
    OMX_Video_MotionVectorKhronosExtensions = 0x6F00_0000,
    OMX_Video_MotionVectorVendorStartUnused = 0x7F00_0000,
    OMX_Video_MotionVectorMax = 0x7FFF_FFFF,
}

/// Structure for configuring motion vector count and accuracy (`OMX_VIDEO_PARAM_MOTIONVECTORTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_MOTIONVECTORTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub eAccuracy: OMX_VIDEO_MOTIONVECTORTYPE,
    pub bUnrestrictedMVs: OMX_BOOL,
    pub bFourMV: OMX_BOOL,
    pub sXSearchRange: OMX_S32,
    pub sYSearchRange: OMX_S32,
}

impl Default for OMX_VIDEO_PARAM_MOTIONVECTORTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eAccuracy: OMX_VIDEO_MOTIONVECTORTYPE::OMX_Video_MotionVectorPixel,
            bUnrestrictedMVs: OMX_BOOL::OMX_FALSE,
            bFourMV: OMX_BOOL::OMX_FALSE,
            sXSearchRange: 0,
            sYSearchRange: 0,
        }
    }
}

/// Enumeration of possible methods to use for Intra Refresh (`OMX_VIDEO_INTRAREFRESHTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_INTRAREFRESHTYPE {
    #[default]
    OMX_VIDEO_IntraRefreshCyclic = 0,
    OMX_VIDEO_IntraRefreshAdaptive = 1,
    OMX_VIDEO_IntraRefreshBoth = 2,
    OMX_VIDEO_IntraRefreshKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_IntraRefreshVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_IntraRefreshMax = 0x7FFF_FFFF,
}

/// Structure for configuring intra refresh mode (`OMX_VIDEO_PARAM_INTRAREFRESHTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_INTRAREFRESHTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub eRefreshMode: OMX_VIDEO_INTRAREFRESHTYPE,
    pub nAirMBs: OMX_U32,
    pub nAirRef: OMX_U32,
    pub nCirMBs: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_INTRAREFRESHTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eRefreshMode: OMX_VIDEO_INTRAREFRESHTYPE::OMX_VIDEO_IntraRefreshCyclic,
            nAirMBs: 0,
            nAirRef: 0,
            nCirMBs: 0,
        }
    }
}

/// Structure for enabling various error correction methods for video compression (`OMX_VIDEO_PARAM_ERRORCORRECTIONTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_ERRORCORRECTIONTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnableHEC: OMX_BOOL,
    pub bEnableResync: OMX_BOOL,
    pub nResynchMarkerSpacing: OMX_U32,
    pub bEnableDataPartitioning: OMX_BOOL,
    pub bEnableRVLC: OMX_BOOL,
}

impl Default for OMX_VIDEO_PARAM_ERRORCORRECTIONTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            bEnableHEC: OMX_BOOL::OMX_FALSE,
            bEnableResync: OMX_BOOL::OMX_FALSE,
            nResynchMarkerSpacing: 0,
            bEnableDataPartitioning: OMX_BOOL::OMX_FALSE,
            bEnableRVLC: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// Configuration of variable block-size motion compensation (VBSMC) (`OMX_VIDEO_PARAM_VBSMCTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_VBSMCTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub b16x16: OMX_BOOL,
    pub b16x8: OMX_BOOL,
    pub b8x16: OMX_BOOL,
    pub b8x8: OMX_BOOL,
    pub b8x4: OMX_BOOL,
    pub b4x8: OMX_BOOL,
    pub b4x4: OMX_BOOL,
}

impl Default for OMX_VIDEO_PARAM_VBSMCTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            b16x16: OMX_BOOL::OMX_FALSE,
            b16x8: OMX_BOOL::OMX_FALSE,
            b8x16: OMX_BOOL::OMX_FALSE,
            b8x8: OMX_BOOL::OMX_FALSE,
            b8x4: OMX_BOOL::OMX_FALSE,
            b4x8: OMX_BOOL::OMX_FALSE,
            b4x4: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// H.263 profile types (`OMX_VIDEO_H263PROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_H263PROFILETYPE {
    #[default]
    OMX_VIDEO_H263ProfileBaseline = 0x01,
    OMX_VIDEO_H263ProfileH320Coding = 0x02,
    OMX_VIDEO_H263ProfileBackwardCompatible = 0x04,
    OMX_VIDEO_H263ProfileISWV2 = 0x08,
    OMX_VIDEO_H263ProfileISWV3 = 0x10,
    OMX_VIDEO_H263ProfileHighCompression = 0x20,
    OMX_VIDEO_H263ProfileInternet = 0x40,
    OMX_VIDEO_H263ProfileInterlace = 0x80,
    OMX_VIDEO_H263ProfileHighLatency = 0x100,
    OMX_VIDEO_H263ProfileKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_H263ProfileVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_H263ProfileMax = 0x7FFF_FFFF,
}

/// H.263 level types (`OMX_VIDEO_H263LEVELTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_H263LEVELTYPE {
    #[default]
    OMX_VIDEO_H263Level10 = 0x01,
    OMX_VIDEO_H263Level20 = 0x02,
    OMX_VIDEO_H263Level30 = 0x04,
    OMX_VIDEO_H263Level40 = 0x08,
    OMX_VIDEO_H263Level45 = 0x10,
    OMX_VIDEO_H263Level50 = 0x20,
    OMX_VIDEO_H263Level60 = 0x40,
    OMX_VIDEO_H263Level70 = 0x80,
    OMX_VIDEO_H263LevelKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_H263LevelVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_H263LevelMax = 0x7FFF_FFFF,
}

/// Specifies the picture type (`OMX_VIDEO_PICTURETYPE`).
///
/// Values may be OR'd into bitmasks such as `nAllowedPictureTypes`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_PICTURETYPE {
    #[default]
    OMX_VIDEO_PictureTypeI = 0x01,
    OMX_VIDEO_PictureTypeP = 0x02,
    OMX_VIDEO_PictureTypeB = 0x04,
    OMX_VIDEO_PictureTypeSI = 0x08,
    OMX_VIDEO_PictureTypeSP = 0x10,
    OMX_VIDEO_PictureTypeEI = 0x11,
    OMX_VIDEO_PictureTypeEP = 0x12,
    OMX_VIDEO_PictureTypeS = 0x14,
    OMX_VIDEO_PictureTypeKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_PictureTypeVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_PictureTypeMax = 0x7FFF_FFFF,
}

/// H.263 params (`OMX_VIDEO_PARAM_H263TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_H263TYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nPFrames: OMX_U32,
    pub nBFrames: OMX_U32,
    pub eProfile: OMX_VIDEO_H263PROFILETYPE,
    pub eLevel: OMX_VIDEO_H263LEVELTYPE,
    pub bPLUSPTYPEAllowed: OMX_BOOL,
    pub nAllowedPictureTypes: OMX_U32,
    pub bForceRoundingTypeToZero: OMX_BOOL,
    pub nPictureHeaderRepetition: OMX_U32,
    pub nGOBHeaderInterval: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_H263TYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nPFrames: 0,
            nBFrames: 0,
            eProfile: OMX_VIDEO_H263PROFILETYPE::OMX_VIDEO_H263ProfileBaseline,
            eLevel: OMX_VIDEO_H263LEVELTYPE::OMX_VIDEO_H263Level10,
            bPLUSPTYPEAllowed: OMX_BOOL::OMX_FALSE,
            nAllowedPictureTypes: 0,
            bForceRoundingTypeToZero: OMX_BOOL::OMX_FALSE,
            nPictureHeaderRepetition: 0,
            nGOBHeaderInterval: 0,
        }
    }
}

/// MPEG-2 profile types (`OMX_VIDEO_MPEG2PROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_MPEG2PROFILETYPE {
    #[default]
    OMX_VIDEO_MPEG2ProfileSimple = 0,
    OMX_VIDEO_MPEG2ProfileMain = 1,
    OMX_VIDEO_MPEG2Profile422 = 2,
    OMX_VIDEO_MPEG2ProfileSNR = 3,
    OMX_VIDEO_MPEG2ProfileSpatial = 4,
    OMX_VIDEO_MPEG2ProfileHigh = 5,
    OMX_VIDEO_MPEG2ProfileKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_MPEG2ProfileVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_MPEG2ProfileMax = 0x7FFF_FFFF,
}

/// MPEG-2 level types (`OMX_VIDEO_MPEG2LEVELTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_MPEG2LEVELTYPE {
    #[default]
    OMX_VIDEO_MPEG2LevelLL = 0,
    OMX_VIDEO_MPEG2LevelML = 1,
    OMX_VIDEO_MPEG2LevelH14 = 2,
    OMX_VIDEO_MPEG2LevelHL = 3,
    OMX_VIDEO_MPEG2LevelKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_MPEG2LevelVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_MPEG2LevelMax = 0x7FFF_FFFF,
}

/// MPEG-2 params (`OMX_VIDEO_PARAM_MPEG2TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_MPEG2TYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nPFrames: OMX_U32,
    pub nBFrames: OMX_U32,
    pub eProfile: OMX_VIDEO_MPEG2PROFILETYPE,
    pub eLevel: OMX_VIDEO_MPEG2LEVELTYPE,
}

impl Default for OMX_VIDEO_PARAM_MPEG2TYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nPFrames: 0,
            nBFrames: 0,
            eProfile: OMX_VIDEO_MPEG2PROFILETYPE::OMX_VIDEO_MPEG2ProfileSimple,
            eLevel: OMX_VIDEO_MPEG2LEVELTYPE::OMX_VIDEO_MPEG2LevelLL,
        }
    }
}

/// MPEG-4 profile types (`OMX_VIDEO_MPEG4PROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_MPEG4PROFILETYPE {
    #[default]
    OMX_VIDEO_MPEG4ProfileSimple = 0x01,
    OMX_VIDEO_MPEG4ProfileSimpleScalable = 0x02,
    OMX_VIDEO_MPEG4ProfileCore = 0x04,
    OMX_VIDEO_MPEG4ProfileMain = 0x08,
    OMX_VIDEO_MPEG4ProfileNbit = 0x10,
    OMX_VIDEO_MPEG4ProfileScalableTexture = 0x20,
    OMX_VIDEO_MPEG4ProfileSimpleFace = 0x40,
    OMX_VIDEO_MPEG4ProfileSimpleFBA = 0x80,
    OMX_VIDEO_MPEG4ProfileBasicAnimated = 0x100,
    OMX_VIDEO_MPEG4ProfileHybrid = 0x200,
    OMX_VIDEO_MPEG4ProfileAdvancedRealTime = 0x400,
    OMX_VIDEO_MPEG4ProfileCoreScalable = 0x800,
    OMX_VIDEO_MPEG4ProfileAdvancedCoding = 0x1000,
    OMX_VIDEO_MPEG4ProfileAdvancedCore = 0x2000,
    OMX_VIDEO_MPEG4ProfileAdvancedScalable = 0x4000,
    OMX_VIDEO_MPEG4ProfileAdvancedSimple = 0x8000,
    OMX_VIDEO_MPEG4ProfileKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_MPEG4ProfileVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_MPEG4ProfileMax = 0x7FFF_FFFF,
}

/// MPEG-4 level types (`OMX_VIDEO_MPEG4LEVELTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_MPEG4LEVELTYPE {
    #[default]
    OMX_VIDEO_MPEG4Level0 = 0x01,
    OMX_VIDEO_MPEG4Level0b = 0x02,
    OMX_VIDEO_MPEG4Level1 = 0x04,
    OMX_VIDEO_MPEG4Level2 = 0x08,
    OMX_VIDEO_MPEG4Level3 = 0x10,
    OMX_VIDEO_MPEG4Level4 = 0x20,
    OMX_VIDEO_MPEG4Level4a = 0x40,
    OMX_VIDEO_MPEG4Level5 = 0x80,
    OMX_VIDEO_MPEG4LevelKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_MPEG4LevelVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_MPEG4LevelMax = 0x7FFF_FFFF,
}

/// MPEG-4 configuration (`OMX_VIDEO_PARAM_MPEG4TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_MPEG4TYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nSliceHeaderSpacing: OMX_U32,
    pub bSVH: OMX_BOOL,
    pub bGov: OMX_BOOL,
    pub nPFrames: OMX_U32,
    pub nBFrames: OMX_U32,
    pub nIDCVLCThreshold: OMX_U32,
    pub bACPred: OMX_BOOL,
    pub nMaxPacketSize: OMX_U32,
    pub nTimeIncRes: OMX_U32,
    pub eProfile: OMX_VIDEO_MPEG4PROFILETYPE,
    pub eLevel: OMX_VIDEO_MPEG4LEVELTYPE,
    pub nAllowedPictureTypes: OMX_U32,
    pub nHeaderExtension: OMX_U32,
    pub bReversibleVLC: OMX_BOOL,
}

impl Default for OMX_VIDEO_PARAM_MPEG4TYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nSliceHeaderSpacing: 0,
            bSVH: OMX_BOOL::OMX_FALSE,
            bGov: OMX_BOOL::OMX_FALSE,
            nPFrames: 0,
            nBFrames: 0,
            nIDCVLCThreshold: 0,
            bACPred: OMX_BOOL::OMX_FALSE,
            nMaxPacketSize: 0,
            nTimeIncRes: 0,
            eProfile: OMX_VIDEO_MPEG4PROFILETYPE::OMX_VIDEO_MPEG4ProfileSimple,
            eLevel: OMX_VIDEO_MPEG4LEVELTYPE::OMX_VIDEO_MPEG4Level0,
            nAllowedPictureTypes: 0,
            nHeaderExtension: 0,
            bReversibleVLC: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// WMV versions (`OMX_VIDEO_WMVFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_WMVFORMATTYPE {
    #[default]
    OMX_VIDEO_WMVFormatUnused = 0x01,
    OMX_VIDEO_WMVFormat7 = 0x02,
    OMX_VIDEO_WMVFormat8 = 0x04,
    OMX_VIDEO_WMVFormat9 = 0x08,
    OMX_VIDEO_WMFFormatKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_WMFFormatVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_WMVFormatMax = 0x7FFF_FFFF,
}

/// WMV params (`OMX_VIDEO_PARAM_WMVTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_WMVTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub eFormat: OMX_VIDEO_WMVFORMATTYPE,
}

impl Default for OMX_VIDEO_PARAM_WMVTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eFormat: OMX_VIDEO_WMVFORMATTYPE::OMX_VIDEO_WMVFormatUnused,
        }
    }
}

/// Real Video version (`OMX_VIDEO_RVFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_RVFORMATTYPE {
    #[default]
    OMX_VIDEO_RVFormatUnused = 0,
    OMX_VIDEO_RVFormat8 = 1,
    OMX_VIDEO_RVFormat9 = 2,
    OMX_VIDEO_RVFormatG2 = 3,
    OMX_VIDEO_RVFormatKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_RVFormatVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_RVFormatMax = 0x7FFF_FFFF,
}

/// Real Video params (`OMX_VIDEO_PARAM_RVTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_RVTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub eFormat: OMX_VIDEO_RVFORMATTYPE,
    pub nBitsPerPixel: OMX_U16,
    pub nPaddedWidth: OMX_U16,
    pub nPaddedHeight: OMX_U16,
    pub nFrameRate: OMX_U32,
    pub nBitstreamFlags: OMX_U32,
    pub nBitstreamVersion: OMX_U32,
    pub nMaxEncodeFrameSize: OMX_U32,
    pub bEnablePostFilter: OMX_BOOL,
    pub bEnableTemporalInterpolation: OMX_BOOL,
    pub bEnableLatencyMode: OMX_BOOL,
}

impl Default for OMX_VIDEO_PARAM_RVTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eFormat: OMX_VIDEO_RVFORMATTYPE::OMX_VIDEO_RVFormatUnused,
            nBitsPerPixel: 0,
            nPaddedWidth: 0,
            nPaddedHeight: 0,
            nFrameRate: 0,
            nBitstreamFlags: 0,
            nBitstreamVersion: 0,
            nMaxEncodeFrameSize: 0,
            bEnablePostFilter: OMX_BOOL::OMX_FALSE,
            bEnableTemporalInterpolation: OMX_BOOL::OMX_FALSE,
            bEnableLatencyMode: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// AVC profile types (`OMX_VIDEO_AVCPROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_AVCPROFILETYPE {
    #[default]
    OMX_VIDEO_AVCProfileBaseline = 0x01,
    OMX_VIDEO_AVCProfileMain = 0x02,
    OMX_VIDEO_AVCProfileExtended = 0x04,
    OMX_VIDEO_AVCProfileHigh = 0x08,
    OMX_VIDEO_AVCProfileHigh10 = 0x10,
    OMX_VIDEO_AVCProfileHigh422 = 0x20,
    OMX_VIDEO_AVCProfileHigh444 = 0x40,
    OMX_VIDEO_AVCProfileKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_AVCProfileVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_AVCProfileMax = 0x7FFF_FFFF,
}

impl OMX_VIDEO_AVCPROFILETYPE {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0x01 => Some(Self::OMX_VIDEO_AVCProfileBaseline),
            0x02 => Some(Self::OMX_VIDEO_AVCProfileMain),
            0x04 => Some(Self::OMX_VIDEO_AVCProfileExtended),
            0x08 => Some(Self::OMX_VIDEO_AVCProfileHigh),
            0x10 => Some(Self::OMX_VIDEO_AVCProfileHigh10),
            0x20 => Some(Self::OMX_VIDEO_AVCProfileHigh422),
            0x40 => Some(Self::OMX_VIDEO_AVCProfileHigh444),
            0x6F00_0000 => Some(Self::OMX_VIDEO_AVCProfileKhronosExtensions),
            0x7F00_0000 => Some(Self::OMX_VIDEO_AVCProfileVendorStartUnused),
            0x7FFF_FFFF => Some(Self::OMX_VIDEO_AVCProfileMax),
            _ => None,
        }
    }
}

/// AVC level types (`OMX_VIDEO_AVCLEVELTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_AVCLEVELTYPE {
    #[default]
    OMX_VIDEO_AVCLevel1 = 0x01,
    OMX_VIDEO_AVCLevel1b = 0x02,
    OMX_VIDEO_AVCLevel11 = 0x04,
    OMX_VIDEO_AVCLevel12 = 0x08,
    OMX_VIDEO_AVCLevel13 = 0x10,
    OMX_VIDEO_AVCLevel2 = 0x20,
    OMX_VIDEO_AVCLevel21 = 0x40,
    OMX_VIDEO_AVCLevel22 = 0x80,
    OMX_VIDEO_AVCLevel3 = 0x100,
    OMX_VIDEO_AVCLevel31 = 0x200,
    OMX_VIDEO_AVCLevel32 = 0x400,
    OMX_VIDEO_AVCLevel4 = 0x800,
    OMX_VIDEO_AVCLevel41 = 0x1000,
    OMX_VIDEO_AVCLevel42 = 0x2000,
    OMX_VIDEO_AVCLevel5 = 0x4000,
    OMX_VIDEO_AVCLevel51 = 0x8000,
    OMX_VIDEO_AVCLevelKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_AVCLevelVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_AVCLevelMax = 0x7FFF_FFFF,
}

impl OMX_VIDEO_AVCLEVELTYPE {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0x01 => Some(Self::OMX_VIDEO_AVCLevel1),
            0x02 => Some(Self::OMX_VIDEO_AVCLevel1b),
            0x04 => Some(Self::OMX_VIDEO_AVCLevel11),
            0x08 => Some(Self::OMX_VIDEO_AVCLevel12),
            0x10 => Some(Self::OMX_VIDEO_AVCLevel13),
            0x20 => Some(Self::OMX_VIDEO_AVCLevel2),
            0x40 => Some(Self::OMX_VIDEO_AVCLevel21),
            0x80 => Some(Self::OMX_VIDEO_AVCLevel22),
            0x100 => Some(Self::OMX_VIDEO_AVCLevel3),
            0x200 => Some(Self::OMX_VIDEO_AVCLevel31),
            0x400 => Some(Self::OMX_VIDEO_AVCLevel32),
            0x800 => Some(Self::OMX_VIDEO_AVCLevel4),
            0x1000 => Some(Self::OMX_VIDEO_AVCLevel41),
            0x2000 => Some(Self::OMX_VIDEO_AVCLevel42),
            0x4000 => Some(Self::OMX_VIDEO_AVCLevel5),
            0x8000 => Some(Self::OMX_VIDEO_AVCLevel51),
            0x6F00_0000 => Some(Self::OMX_VIDEO_AVCLevelKhronosExtensions),
            0x7F00_0000 => Some(Self::OMX_VIDEO_AVCLevelVendorStartUnused),
            0x7FFF_FFFF => Some(Self::OMX_VIDEO_AVCLevelMax),
            _ => None,
        }
    }
}

/// AVC loop filter modes (`OMX_VIDEO_AVCLOOPFILTERTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_AVCLOOPFILTERTYPE {
    #[default]
    OMX_VIDEO_AVCLoopFilterEnable = 0,
    OMX_VIDEO_AVCLoopFilterDisable = 1,
    OMX_VIDEO_AVCLoopFilterDisableSliceBoundary = 2,
    OMX_VIDEO_AVCLoopFilterKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_AVCLoopFilterVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_AVCLoopFilterMax = 0x7FFF_FFFF,
}

/// AVC params (`OMX_VIDEO_PARAM_AVCTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_AVCTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nSliceHeaderSpacing: OMX_U32,
    pub nPFrames: OMX_U32,
    pub nBFrames: OMX_U32,
    pub bUseHadamard: OMX_BOOL,
    pub nRefFrames: OMX_U32,
    pub nRefIdx10ActiveMinus1: OMX_U32,
    pub nRefIdx11ActiveMinus1: OMX_U32,
    pub bEnableUEP: OMX_BOOL,
    pub bEnableFMO: OMX_BOOL,
    pub bEnableASO: OMX_BOOL,
    pub bEnableRS: OMX_BOOL,
    pub eProfile: OMX_VIDEO_AVCPROFILETYPE,
    pub eLevel: OMX_VIDEO_AVCLEVELTYPE,
    pub nAllowedPictureTypes: OMX_U32,
    pub bFrameMBsOnly: OMX_BOOL,
    pub bMBAFF: OMX_BOOL,
    pub bEntropyCodingCABAC: OMX_BOOL,
    pub bWeightedPPrediction: OMX_BOOL,
    pub nWeightedBipredicitonMode: OMX_U32,
    pub bconstIpred: OMX_BOOL,
    pub bDirect8x8Inference: OMX_BOOL,
    pub bDirectSpatialTemporal: OMX_BOOL,
    pub nCabacInitIdc: OMX_U32,
    pub eLoopFilterMode: OMX_VIDEO_AVCLOOPFILTERTYPE,
}

impl Default for OMX_VIDEO_PARAM_AVCTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nSliceHeaderSpacing: 0,
            nPFrames: 0,
            nBFrames: 0,
            bUseHadamard: OMX_BOOL::OMX_FALSE,
            nRefFrames: 1,
            nRefIdx10ActiveMinus1: 0,
            nRefIdx11ActiveMinus1: 0,
            bEnableUEP: OMX_BOOL::OMX_FALSE,
            bEnableFMO: OMX_BOOL::OMX_FALSE,
            bEnableASO: OMX_BOOL::OMX_FALSE,
            bEnableRS: OMX_BOOL::OMX_FALSE,
            eProfile: OMX_VIDEO_AVCPROFILETYPE::OMX_VIDEO_AVCProfileBaseline,
            eLevel: OMX_VIDEO_AVCLEVELTYPE::OMX_VIDEO_AVCLevel1,
            nAllowedPictureTypes: 0,
            bFrameMBsOnly: OMX_BOOL::OMX_TRUE,
            bMBAFF: OMX_BOOL::OMX_FALSE,
            bEntropyCodingCABAC: OMX_BOOL::OMX_FALSE,
            bWeightedPPrediction: OMX_BOOL::OMX_FALSE,
            nWeightedBipredicitonMode: 0,
            bconstIpred: OMX_BOOL::OMX_FALSE,
            bDirect8x8Inference: OMX_BOOL::OMX_FALSE,
            bDirectSpatialTemporal: OMX_BOOL::OMX_TRUE,
            nCabacInitIdc: 0,
            eLoopFilterMode: OMX_VIDEO_AVCLOOPFILTERTYPE::OMX_VIDEO_AVCLoopFilterEnable,
        }
    }
}

/// Profile and level query/configuration parameters (`OMX_VIDEO_PARAM_PROFILELEVELTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_PROFILELEVELTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// `OMX_VIDEO_AVCPROFILETYPE`, `OMX_VIDEO_H263PROFILETYPE`, or `OMX_VIDEO_MPEG4PROFILETYPE` depending on context.
    pub eProfile: OMX_U32,
    /// `OMX_VIDEO_AVCLEVELTYPE`, `OMX_VIDEO_H263LEVELTYPE`, or `OMX_VIDEO_MPEG4LEVELTYPE` depending on context.
    pub eLevel: OMX_U32,
    /// Used to query for individual profile support information.
    pub nProfileIndex: OMX_U32,
}

impl Default for OMX_VIDEO_PARAM_PROFILELEVELTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            eProfile: 0,
            eLevel: 0,
            nProfileIndex: 0,
        }
    }
}

/// Structure for dynamically configuring bitrate mode of a codec (`OMX_VIDEO_CONFIG_BITRATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_CONFIG_BITRATETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Target average bitrate to be generated in bps.
    pub nEncodeBitrate: OMX_U32,
}

impl Default for OMX_VIDEO_CONFIG_BITRATETYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nEncodeBitrate: 0,
        }
    }
}

/// Defines Encoder Frame Rate setting (`OMX_CONFIG_FRAMERATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_CONFIG_FRAMERATETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Encoding framerate represented in Q16 format.
    pub xEncodeFramerate: OMX_U32,
}

impl Default for OMX_CONFIG_FRAMERATETYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            xEncodeFramerate: 0,
        }
    }
}

/// Intra refresh VOP configuration (`OMX_CONFIG_INTRAREFRESHVOPTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_CONFIG_INTRAREFRESHVOPTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub IntraRefreshVOP: OMX_BOOL,
}

impl Default for OMX_CONFIG_INTRAREFRESHVOPTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            IntraRefreshVOP: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// Macroblock error map configuration (`OMX_CONFIG_MACROBLOCKERRORMAPTYPE`).
///
/// The C struct ends with `OMX_U8 ErrMap[1]` as a variable-length trailing array;
/// in safe Rust this is stored as `Vec<OMX_U8>` alongside `nErrMapSize`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OMX_CONFIG_MACROBLOCKERRORMAPTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Size of the error map in bytes.
    pub nErrMapSize: OMX_U32,
    /// Error map hint payload.
    pub ErrMap: Vec<OMX_U8>,
}

impl Default for OMX_CONFIG_MACROBLOCKERRORMAPTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nErrMapSize: 0,
            ErrMap: Vec::new(),
        }
    }
}

impl OMX_CONFIG_MACROBLOCKERRORMAPTYPE {
    /// Creates an error map configuration whose `nErrMapSize` matches `err_map.len()`.
    pub fn with_map(port_index: OMX_U32, err_map: Vec<OMX_U8>) -> VlcResult<Self> {
        let len = OMX_U32::try_from(err_map.len())
            .map_err(|_| VlcError::InvalidArg("error map exceeds OMX_U32 length".to_string()))?;
        Ok(Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: port_index,
            nErrMapSize: len,
            ErrMap: err_map,
        })
    }
}

/// Macroblock error reporting configuration (`OMX_CONFIG_MBERRORREPORTINGTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_CONFIG_MBERRORREPORTINGTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnabled: OMX_BOOL,
}

impl Default for OMX_CONFIG_MBERRORREPORTINGTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            bEnabled: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// Macroblock count parameter (`OMX_PARAM_MACROBLOCKSTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_PARAM_MACROBLOCKSTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nMacroblocks: OMX_U32,
}

impl Default for OMX_PARAM_MACROBLOCKSTYPE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nMacroblocks: 0,
        }
    }
}

/// AVC slice mode enumeration (`OMX_VIDEO_AVCSLICEMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OMX_VIDEO_AVCSLICEMODETYPE {
    /// Normal frame encoding, one slice per frame.
    #[default]
    OMX_VIDEO_SLICEMODE_AVCDefault = 0,
    /// NAL mode, number of MBs per slice/frame.
    OMX_VIDEO_SLICEMODE_AVCMBSlice = 1,
    /// NAL mode, number of bytes per slice/frame.
    OMX_VIDEO_SLICEMODE_AVCByteSlice = 2,
    OMX_VIDEO_SLICEMODE_AVCKhronosExtensions = 0x6F00_0000,
    OMX_VIDEO_SLICEMODE_AVCVendorStartUnused = 0x7F00_0000,
    OMX_VIDEO_SLICEMODE_AVCLevelMax = 0x7FFF_FFFF,
}

/// AVC FMO slice mode params (`OMX_VIDEO_PARAM_AVCSLICEFMO`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_PARAM_AVCSLICEFMO {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nNumSliceGroups: OMX_U8,
    pub nSliceGroupMapType: OMX_U8,
    pub eSliceMode: OMX_VIDEO_AVCSLICEMODETYPE,
}

impl Default for OMX_VIDEO_PARAM_AVCSLICEFMO {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nNumSliceGroups: 0,
            nSliceGroupMapType: 0,
            eSliceMode: OMX_VIDEO_AVCSLICEMODETYPE::OMX_VIDEO_SLICEMODE_AVCDefault,
        }
    }
}

/// AVC IDR period configs (`OMX_VIDEO_CONFIG_AVCINTRAPERIOD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_CONFIG_AVCINTRAPERIOD {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nIDRPeriod: OMX_U32,
    pub nPFrames: OMX_U32,
}

impl Default for OMX_VIDEO_CONFIG_AVCINTRAPERIOD {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nIDRPeriod: 0,
            nPFrames: 0,
        }
    }
}

/// AVC NAL size configs (`OMX_VIDEO_CONFIG_NALSIZE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OMX_VIDEO_CONFIG_NALSIZE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nNaluBytes: OMX_U32,
}

impl Default for OMX_VIDEO_CONFIG_NALSIZE {
    fn default() -> Self {
        Self {
            nSize: std::mem::size_of::<Self>() as OMX_U32,
            nVersion: OMX_VERSION_1_1_0_0,
            nPortIndex: 0,
            nNaluBytes: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_discriminants_match_khronos_omx_1_1_2() {
        assert_eq!(OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingUnused as u32, 0);
        assert_eq!(OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingAVC as u32, 7);
        assert_eq!(OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingMJPEG as u32, 8);
        assert_eq!(
            OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingKhronosExtensions as u32,
            0x6F00_0000
        );
        assert_eq!(
            OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingVendorStartUnused as u32,
            0x7F00_0000
        );
        assert_eq!(OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingMax as u32, 0x7FFF_FFFF);

        assert_eq!(OMX_VIDEO_AVCPROFILETYPE::OMX_VIDEO_AVCProfileHigh as u32, 0x08);
        assert_eq!(OMX_VIDEO_AVCLEVELTYPE::OMX_VIDEO_AVCLevel41 as u32, 0x1000);
        assert_eq!(OMX_VIDEO_AVCLEVELTYPE::OMX_VIDEO_AVCLevel51 as u32, 0x8000);
        assert_eq!(OMX_VIDEO_PICTURETYPE::OMX_VIDEO_PictureTypeS as u32, 0x14);
    }

    #[test]
    fn q16_framerate_round_trip_and_zero_den_guard() {
        let fps = VlcRational::new(30_000, 1_001);
        let q16 = rational_to_omx_q16(fps).expect("valid 29.97fps");
        let rt = omx_q16_to_rational(q16);
        assert!((rt.as_f64() - fps.as_f64()).abs() < 1e-4);

        let exact_60 = rational_to_omx_q16(VlcRational::new(60, 1)).expect("valid 60fps");
        assert_eq!(exact_60, 60 << 16);

        assert!(rational_to_omx_q16(VlcRational::new(30, 0)).is_err());
    }

    #[test]
    fn fourcc_coding_and_port_definition_defaults() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        assert_eq!(
            OMX_VIDEO_CODINGTYPE::from_vlc_fourcc(h264),
            Some(OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingAVC)
        );
        assert_eq!(
            OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingAVC.to_vlc_fourcc(),
            Some(h264)
        );

        let mut def = OMX_VIDEO_PORTDEFINITIONTYPE::default();
        assert!(!def.is_compressed());
        def.eCompressionFormat = OMX_VIDEO_CODINGTYPE::OMX_VIDEO_CodingAVC;
        assert!(def.is_compressed());
    }

    #[test]
    fn version_and_struct_defaults_initialize_cleanly() {
        let ver = OMX_VERSION_1_1_0_0;
        assert_eq!(ver.to_string(), "1.1.0.0");
        assert_eq!(OMX_VERSIONTYPE::from_u32(ver.to_u32()), ver);

        let avc = OMX_VIDEO_PARAM_AVCTYPE::default();
        assert_eq!(avc.nVersion, OMX_VERSION_1_1_0_0);
        assert_eq!(avc.nSize as usize, std::mem::size_of::<OMX_VIDEO_PARAM_AVCTYPE>());
        assert!(avc.bFrameMBsOnly.as_bool());

        let err_map = OMX_CONFIG_MACROBLOCKERRORMAPTYPE::with_map(1, vec![0xAA, 0x55])
            .expect("valid error map");
        assert_eq!(err_map.nPortIndex, 1);
        assert_eq!(err_map.nErrMapSize, 2);
        assert_eq!(err_map.ErrMap, vec![0xAA, 0x55]);
    }
}
