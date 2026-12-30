//! Pure-Rust port of `videolan/vlc` header `modules/codec/omxil/OMX_Audio.h`
//! (OpenMAX IL version 1.1.2 — Audio Domain structures, enumerations, and constants).
//!
//! Upstream provenance:
//! - Source path: `modules/codec/omxil/OMX_Audio.h` in `videolan/vlc`
//! - OpenMAX IL Audio header copyright (c) 2008 The Khronos Group Inc. (MIT-style permission notice)
//! - VLC module integration licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! This module is 100% self-contained safe pure Rust using only `std` and `crate::prelude::*`.

use std::fmt;

use crate::prelude::{CLOCK_FREQ, VlcError, VlcFourcc, VlcResult, VlcTick};

// ---------------------------------------------------------------------------
// Foundational OpenMAX IL primitives (from OMX_Types.h needed by OMX_Audio.h)
// ---------------------------------------------------------------------------

/// 8-bit unsigned quantity (`OMX_U8`).
pub type OMX_U8 = u8;
/// 16-bit unsigned quantity (`OMX_U16`).
pub type OMX_U16 = u16;
/// 32-bit unsigned quantity (`OMX_U32`).
pub type OMX_U32 = u32;
/// 32-bit signed quantity (`OMX_S32`).
pub type OMX_S32 = i32;
/// Platform-specific native audio render device handle (`OMX_NATIVE_DEVICETYPE`, 0 if unset).
pub type OMX_NATIVE_DEVICETYPE = usize;

/// Wildcard index selecting all channels or ports (`OMX_ALL`).
pub const OMX_ALL: OMX_U32 = 0xFFFF_FFFF;

/// Maximum number of distinct audio channels a buffer may contain (`OMX_AUDIO_MAXCHANNELS`).
pub const OMX_AUDIO_MAXCHANNELS: usize = 16;

/// Minimum audio buffer payload size in milliseconds for uncompressed PCM (`OMX_MIN_PCMPAYLOAD_MSEC`).
pub const OMX_MIN_PCMPAYLOAD_MSEC: OMX_U32 = 5;

/// OpenMAX IL 32-bit boolean (`OMX_BOOL`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_BOOL {
    #[default]
    OMX_FALSE = 0,
    OMX_TRUE = 1,
    OMX_BOOL_MAX = 0x7FFF_FFFF,
}

impl OMX_BOOL {
    /// Converts to a Rust `bool` (`OMX_FALSE` is false; any non-zero value is true).
    pub const fn as_bool(self) -> bool {
        !matches!(self, Self::OMX_FALSE)
    }

    /// Converts from a Rust `bool`.
    pub const fn from_bool(value: bool) -> Self {
        if value {
            Self::OMX_TRUE
        } else {
            Self::OMX_FALSE
        }
    }
}

impl From<bool> for OMX_BOOL {
    fn from(value: bool) -> Self {
        Self::from_bool(value)
    }
}

impl From<OMX_BOOL> for bool {
    fn from(value: OMX_BOOL) -> Self {
        value.as_bool()
    }
}

impl TryFrom<u32> for OMX_BOOL {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_FALSE),
            1 => Ok(Self::OMX_TRUE),
            0x7FFF_FFFF => Ok(Self::OMX_BOOL_MAX),
            _ => Err(VlcError::InvalidArg(format!("invalid OMX_BOOL: 0x{value:08x}"))),
        }
    }
}

/// Bit ordering for numerical data (`OMX_ENDIANTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_ENDIANTYPE {
    /// Big endian (`OMX_EndianBig`).
    OMX_EndianBig = 0,
    /// Little endian (`OMX_EndianLittle`).
    #[default]
    OMX_EndianLittle = 1,
    OMX_EndianMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_ENDIANTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_EndianBig),
            1 => Ok(Self::OMX_EndianLittle),
            0x7FFF_FFFF => Ok(Self::OMX_EndianMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_ENDIANTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Indicates whether PCM data is signed or unsigned (`OMX_NUMERICALDATATYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_NUMERICALDATATYPE {
    /// Signed data (`OMX_NumericalDataSigned`).
    #[default]
    OMX_NumericalDataSigned = 0,
    /// Unsigned data (`OMX_NumericalDataUnsigned`).
    OMX_NumericalDataUnsigned = 1,
    OMX_NumercialDataMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_NUMERICALDATATYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_NumericalDataSigned),
            1 => Ok(Self::OMX_NumericalDataUnsigned),
            0x7FFF_FFFF => Ok(Self::OMX_NumercialDataMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_NUMERICALDATATYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Unsigned bounded value type (`OMX_BU32`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct OMX_BU32 {
    /// Actual value.
    pub nValue: OMX_U32,
    /// Minimum for value (`nValue >= nMin`).
    pub nMin: OMX_U32,
    /// Maximum for value (`nValue <= nMax`).
    pub nMax: OMX_U32,
}

impl OMX_BU32 {
    /// Creates a new bounded unsigned value.
    pub const fn new(value: OMX_U32, min: OMX_U32, max: OMX_U32) -> Self {
        Self {
            nValue: value,
            nMin: min,
            nMax: max,
        }
    }

    /// Returns `true` if `nMin <= nValue <= nMax`.
    pub const fn is_valid(self) -> bool {
        self.nMin <= self.nValue && self.nValue <= self.nMax
    }

    /// Clamps `nValue` into `[nMin, nMax]` (if `nMin <= nMax`).
    pub const fn clamped(self) -> Self {
        if self.nMin > self.nMax {
            return self;
        }
        let v = if self.nValue < self.nMin {
            self.nMin
        } else if self.nValue > self.nMax {
            self.nMax
        } else {
            self.nValue
        };
        Self {
            nValue: v,
            nMin: self.nMin,
            nMax: self.nMax,
        }
    }
}

/// Signed bounded value type (`OMX_BS32`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub struct OMX_BS32 {
    /// Actual value.
    pub nValue: OMX_S32,
    /// Minimum for value (`nValue >= nMin`).
    pub nMin: OMX_S32,
    /// Maximum for value (`nValue <= nMax`).
    pub nMax: OMX_S32,
}

impl OMX_BS32 {
    /// Creates a new bounded signed value.
    pub const fn new(value: OMX_S32, min: OMX_S32, max: OMX_S32) -> Self {
        Self {
            nValue: value,
            nMin: min,
            nMax: max,
        }
    }

    /// Returns `true` if `nMin <= nValue <= nMax`.
    pub const fn is_valid(self) -> bool {
        self.nMin <= self.nValue && self.nValue <= self.nMax
    }

    /// Clamps `nValue` into `[nMin, nMax]` (if `nMin <= nMax`).
    pub const fn clamped(self) -> Self {
        if self.nMin > self.nMax {
            return self;
        }
        let v = if self.nValue < self.nMin {
            self.nMin
        } else if self.nValue > self.nMax {
            self.nMax
        } else {
            self.nValue
        };
        Self {
            nValue: v,
            nMin: self.nMin,
            nMax: self.nMax,
        }
    }
}

/// OpenMAX IL specification version (`OMX_VERSIONTYPE`).
///
/// For structures specified in OMX 1.1, the version is `1.1.0.0`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct OMX_VERSIONTYPE {
    /// Major version accessor element.
    pub nVersionMajor: OMX_U8,
    /// Minor version accessor element.
    pub nVersionMinor: OMX_U8,
    /// Revision version accessor element.
    pub nRevision: OMX_U8,
    /// Step version accessor element.
    pub nStep: OMX_U8,
}

impl OMX_VERSIONTYPE {
    /// Standard OpenMAX IL 1.1.0.0 structure version.
    pub const OMX_1_1_0: Self = Self::new(1, 1, 0, 0);
    /// OpenMAX IL 1.1.2.0 header version.
    pub const OMX_1_1_2: Self = Self::new(1, 1, 2, 0);

    /// Constructs a version from `(major, minor, revision, step)`.
    pub const fn new(major: OMX_U8, minor: OMX_U8, revision: OMX_U8, step: OMX_U8) -> Self {
        Self {
            nVersionMajor: major,
            nVersionMinor: minor,
            nRevision: revision,
            nStep: step,
        }
    }

    /// Packs the four version bytes into a 32-bit little-endian integer.
    pub const fn to_u32(self) -> OMX_U32 {
        u32::from_le_bytes([
            self.nVersionMajor,
            self.nVersionMinor,
            self.nRevision,
            self.nStep,
        ])
    }

    /// Unpacks a 32-bit little-endian integer into an `OMX_VERSIONTYPE`.
    pub const fn from_u32(raw: OMX_U32) -> Self {
        let b = raw.to_le_bytes();
        Self {
            nVersionMajor: b[0],
            nVersionMinor: b[1],
            nRevision: b[2],
            nStep: b[3],
        }
    }
}

impl Default for OMX_VERSIONTYPE {
    fn default() -> Self {
        Self::OMX_1_1_0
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

// ---------------------------------------------------------------------------
// OpenMAX IL Audio Domain (OMX_Audio.h)
// ---------------------------------------------------------------------------

/// Enumeration used to define the possible audio codings (`OMX_AUDIO_CODINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_CODINGTYPE {
    /// Placeholder value when coding is N/A.
    #[default]
    OMX_AUDIO_CodingUnused = 0,
    /// Auto detection of audio format.
    OMX_AUDIO_CodingAutoDetect = 1,
    /// Any variant of PCM coding.
    OMX_AUDIO_CodingPCM = 2,
    /// Any variant of ADPCM encoded data.
    OMX_AUDIO_CodingADPCM = 3,
    /// Any variant of AMR encoded data.
    OMX_AUDIO_CodingAMR = 4,
    /// Any variant of GSM fullrate (i.e. GSM610).
    OMX_AUDIO_CodingGSMFR = 5,
    /// Any variant of GSM Enhanced Fullrate encoded data.
    OMX_AUDIO_CodingGSMEFR = 6,
    /// Any variant of GSM Halfrate encoded data.
    OMX_AUDIO_CodingGSMHR = 7,
    /// Any variant of PDC Fullrate encoded data.
    OMX_AUDIO_CodingPDCFR = 8,
    /// Any variant of PDC Enhanced Fullrate encoded data.
    OMX_AUDIO_CodingPDCEFR = 9,
    /// Any variant of PDC Halfrate encoded data.
    OMX_AUDIO_CodingPDCHR = 10,
    /// Any variant of TDMA Fullrate encoded data (TIA/EIA-136-420).
    OMX_AUDIO_CodingTDMAFR = 11,
    /// Any variant of TDMA Enhanced Fullrate encoded data (TIA/EIA-136-410).
    OMX_AUDIO_CodingTDMAEFR = 12,
    /// Any variant of QCELP 8kbps encoded data.
    OMX_AUDIO_CodingQCELP8 = 13,
    /// Any variant of QCELP 13kbps encoded data.
    OMX_AUDIO_CodingQCELP13 = 14,
    /// Any variant of EVRC encoded data.
    OMX_AUDIO_CodingEVRC = 15,
    /// Any variant of SMV encoded data.
    OMX_AUDIO_CodingSMV = 16,
    /// Any variant of G.711 encoded data.
    OMX_AUDIO_CodingG711 = 17,
    /// Any variant of G.723.1 encoded data.
    OMX_AUDIO_CodingG723 = 18,
    /// Any variant of G.726 encoded data.
    OMX_AUDIO_CodingG726 = 19,
    /// Any variant of G.729 encoded data.
    OMX_AUDIO_CodingG729 = 20,
    /// Any variant of AAC encoded data.
    OMX_AUDIO_CodingAAC = 21,
    /// Any variant of MP3 encoded data.
    OMX_AUDIO_CodingMP3 = 22,
    /// Any variant of SBC encoded data.
    OMX_AUDIO_CodingSBC = 23,
    /// Any variant of VORBIS encoded data.
    OMX_AUDIO_CodingVORBIS = 24,
    /// Any variant of WMA encoded data.
    OMX_AUDIO_CodingWMA = 25,
    /// Any variant of RA encoded data.
    OMX_AUDIO_CodingRA = 26,
    /// Any variant of MIDI encoded data.
    OMX_AUDIO_CodingMIDI = 27,
    /// Reserved region for introducing Khronos Standard Extensions.
    OMX_AUDIO_CodingKhronosExtensions = 0x6F00_0000,
    /// Reserved region for introducing Vendor Extensions.
    OMX_AUDIO_CodingVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_CodingMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_CODINGTYPE {
    /// Maps common OpenMAX audio codings to a canonical VLC `VlcFourcc`.
    pub const fn to_vlc_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::OMX_AUDIO_CodingPCM => Some(VlcFourcc::from_bytes(*b"s16l")),
            Self::OMX_AUDIO_CodingADPCM => Some(VlcFourcc::from_bytes(*b"ms\x00\x02")),
            Self::OMX_AUDIO_CodingAMR => Some(VlcFourcc::from_bytes(*b"samr")),
            Self::OMX_AUDIO_CodingGSMFR => Some(VlcFourcc::from_bytes(*b"agsm")),
            Self::OMX_AUDIO_CodingG711 => Some(VlcFourcc::from_bytes(*b"ulaw")),
            Self::OMX_AUDIO_CodingG723 => Some(VlcFourcc::from_bytes(*b"g723")),
            Self::OMX_AUDIO_CodingG726 => Some(VlcFourcc::from_bytes(*b"g726")),
            Self::OMX_AUDIO_CodingAAC => Some(VlcFourcc::from_bytes(*b"mp4a")),
            Self::OMX_AUDIO_CodingMP3 => Some(VlcFourcc::from_bytes(*b"mp3 ")),
            Self::OMX_AUDIO_CodingVORBIS => Some(VlcFourcc::from_bytes(*b"vorb")),
            Self::OMX_AUDIO_CodingWMA => Some(VlcFourcc::from_bytes(*b"WMA2")),
            Self::OMX_AUDIO_CodingRA => Some(VlcFourcc::from_bytes(*b"cook")),
            Self::OMX_AUDIO_CodingMIDI => Some(VlcFourcc::from_bytes(*b"MIDI")),
            _ => None,
        }
    }

    /// Maps a VLC `VlcFourcc` to the corresponding `OMX_AUDIO_CODINGTYPE`.
    pub const fn from_vlc_fourcc(fourcc: VlcFourcc) -> Self {
        match &fourcc.to_bytes() {
            b"s16l" | b"s16b" | b"s24l" | b"s32l" | b"f32l" | b"u8  " | b"araw" => {
                Self::OMX_AUDIO_CodingPCM
            }
            b"samr" | b"sawb" => Self::OMX_AUDIO_CodingAMR,
            b"agsm" => Self::OMX_AUDIO_CodingGSMFR,
            b"ulaw" | b"alaw" => Self::OMX_AUDIO_CodingG711,
            b"g723" => Self::OMX_AUDIO_CodingG723,
            b"g726" => Self::OMX_AUDIO_CodingG726,
            b"mp4a" | b"aac " => Self::OMX_AUDIO_CodingAAC,
            b"mp3 " | b"mpga" => Self::OMX_AUDIO_CodingMP3,
            b"vorb" => Self::OMX_AUDIO_CodingVORBIS,
            b"WMA1" | b"WMA2" | b"WMAP" | b"WMAL" => Self::OMX_AUDIO_CodingWMA,
            b"cook" | b"ralf" | b"14_4" | b"28_8" => Self::OMX_AUDIO_CodingRA,
            b"MIDI" => Self::OMX_AUDIO_CodingMIDI,
            _ => Self::OMX_AUDIO_CodingUnused,
        }
    }
}

impl TryFrom<u32> for OMX_AUDIO_CODINGTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_CodingUnused),
            1 => Ok(Self::OMX_AUDIO_CodingAutoDetect),
            2 => Ok(Self::OMX_AUDIO_CodingPCM),
            3 => Ok(Self::OMX_AUDIO_CodingADPCM),
            4 => Ok(Self::OMX_AUDIO_CodingAMR),
            5 => Ok(Self::OMX_AUDIO_CodingGSMFR),
            6 => Ok(Self::OMX_AUDIO_CodingGSMEFR),
            7 => Ok(Self::OMX_AUDIO_CodingGSMHR),
            8 => Ok(Self::OMX_AUDIO_CodingPDCFR),
            9 => Ok(Self::OMX_AUDIO_CodingPDCEFR),
            10 => Ok(Self::OMX_AUDIO_CodingPDCHR),
            11 => Ok(Self::OMX_AUDIO_CodingTDMAFR),
            12 => Ok(Self::OMX_AUDIO_CodingTDMAEFR),
            13 => Ok(Self::OMX_AUDIO_CodingQCELP8),
            14 => Ok(Self::OMX_AUDIO_CodingQCELP13),
            15 => Ok(Self::OMX_AUDIO_CodingEVRC),
            16 => Ok(Self::OMX_AUDIO_CodingSMV),
            17 => Ok(Self::OMX_AUDIO_CodingG711),
            18 => Ok(Self::OMX_AUDIO_CodingG723),
            19 => Ok(Self::OMX_AUDIO_CodingG726),
            20 => Ok(Self::OMX_AUDIO_CodingG729),
            21 => Ok(Self::OMX_AUDIO_CodingAAC),
            22 => Ok(Self::OMX_AUDIO_CodingMP3),
            23 => Ok(Self::OMX_AUDIO_CodingSBC),
            24 => Ok(Self::OMX_AUDIO_CodingVORBIS),
            25 => Ok(Self::OMX_AUDIO_CodingWMA),
            26 => Ok(Self::OMX_AUDIO_CodingRA),
            27 => Ok(Self::OMX_AUDIO_CodingMIDI),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_CodingKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_CodingVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_CodingMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_CODINGTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Defines parameters necessary for the component to set up an input or output audio path
/// (`OMX_AUDIO_PORTDEFINITIONTYPE`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PORTDEFINITIONTYPE {
    /// MIME type of data for the port.
    pub cMIMEType: String,
    /// Platform-specific reference for an output device, otherwise 0.
    pub pNativeRender: OMX_NATIVE_DEVICETYPE,
    /// Turns on error concealment if supported by the OMX component.
    pub bFlagErrorConcealment: OMX_BOOL,
    /// Type of data expected for this port (e.g. PCM, AMR, MP3, etc.).
    pub eEncoding: OMX_AUDIO_CODINGTYPE,
}

/// Port format parameter used to enumerate supported input/output formats
/// (`OMX_AUDIO_PARAM_PORTFORMATTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_PORTFORMATTYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Indicates which port to set.
    pub nPortIndex: OMX_U32,
    /// Enumeration index for the format from `0` to `N - 1`.
    pub nIndex: OMX_U32,
    /// Type of data expected for this port.
    pub eEncoding: OMX_AUDIO_CODINGTYPE,
}

/// PCM mode type (`OMX_AUDIO_PCMMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_PCMMODETYPE {
    /// Linear PCM encoded data.
    #[default]
    OMX_AUDIO_PCMModeLinear = 0,
    /// A-law PCM encoded data (G.711).
    OMX_AUDIO_PCMModeALaw = 1,
    /// Mu-law PCM encoded data (G.711).
    OMX_AUDIO_PCMModeMULaw = 2,
    OMX_AUDIO_PCMModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_PCMModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_PCMModeMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_PCMMODETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_PCMModeLinear),
            1 => Ok(Self::OMX_AUDIO_PCMModeALaw),
            2 => Ok(Self::OMX_AUDIO_PCMModeMULaw),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_PCMModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_PCMModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_PCMModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_PCMMODETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Audio channel position identifier (`OMX_AUDIO_CHANNELTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_CHANNELTYPE {
    /// Unused or empty.
    #[default]
    OMX_AUDIO_ChannelNone = 0x0,
    /// Left front.
    OMX_AUDIO_ChannelLF = 0x1,
    /// Right front.
    OMX_AUDIO_ChannelRF = 0x2,
    /// Center front.
    OMX_AUDIO_ChannelCF = 0x3,
    /// Left surround.
    OMX_AUDIO_ChannelLS = 0x4,
    /// Right surround.
    OMX_AUDIO_ChannelRS = 0x5,
    /// Low frequency effects.
    OMX_AUDIO_ChannelLFE = 0x6,
    /// Back surround.
    OMX_AUDIO_ChannelCS = 0x7,
    /// Left rear.
    OMX_AUDIO_ChannelLR = 0x8,
    /// Right rear.
    OMX_AUDIO_ChannelRR = 0x9,
    OMX_AUDIO_ChannelKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_ChannelVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_ChannelMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_CHANNELTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0x0 => Ok(Self::OMX_AUDIO_ChannelNone),
            0x1 => Ok(Self::OMX_AUDIO_ChannelLF),
            0x2 => Ok(Self::OMX_AUDIO_ChannelRF),
            0x3 => Ok(Self::OMX_AUDIO_ChannelCF),
            0x4 => Ok(Self::OMX_AUDIO_ChannelLS),
            0x5 => Ok(Self::OMX_AUDIO_ChannelRS),
            0x6 => Ok(Self::OMX_AUDIO_ChannelLFE),
            0x7 => Ok(Self::OMX_AUDIO_ChannelCS),
            0x8 => Ok(Self::OMX_AUDIO_ChannelLR),
            0x9 => Ok(Self::OMX_AUDIO_ChannelRR),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_ChannelKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_ChannelVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_ChannelMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_CHANNELTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// PCM format description (`OMX_AUDIO_PARAM_PCMMODETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_PCMMODETYPE {
    /// Size of this structure, in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels (e.g. 2 for stereo).
    pub nChannels: OMX_U32,
    /// Indicates PCM data as signed or unsigned.
    pub eNumData: OMX_NUMERICALDATATYPE,
    /// Indicates PCM data as little or big endian.
    pub eEndian: OMX_ENDIANTYPE,
    /// True for normal interleaved data; false for non-interleaved block data.
    pub bInterleaved: OMX_BOOL,
    /// Bits per sample.
    pub nBitPerSample: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSamplingRate: OMX_U32,
    /// PCM mode enumeration.
    pub ePCMMode: OMX_AUDIO_PCMMODETYPE,
    /// Slot `i` contains the channel defined by `eChannelMapping[i]`.
    pub eChannelMapping: [OMX_AUDIO_CHANNELTYPE; OMX_AUDIO_MAXCHANNELS],
}

impl OMX_AUDIO_PARAM_PCMMODETYPE {
    /// Computes the minimum PCM payload size in bytes for `OMX_MIN_PCMPAYLOAD_MSEC` (5 ms).
    /// Returns `None` if parameters are zero, invalid, or overflow.
    pub fn min_payload_bytes(&self) -> Option<usize> {
        if self.nChannels == 0 || self.nBitPerSample == 0 || self.nSamplingRate == 0 {
            return None;
        }
        let bits_per_frame = (self.nChannels as u64).checked_mul(self.nBitPerSample as u64)?;
        let bytes_per_sec = bits_per_frame.checked_mul(self.nSamplingRate as u64)? / 8;
        let bytes = bytes_per_sec.checked_mul(OMX_MIN_PCMPAYLOAD_MSEC as u64)? / 1000;
        usize::try_from(bytes).ok()
    }

    /// Computes the duration as a `VlcTick` for `nb_samples` per channel at `nSamplingRate`.
    pub fn samples_duration_ticks(&self, nb_samples: u64) -> Option<VlcTick> {
        if self.nSamplingRate == 0 {
            return None;
        }
        let num = nb_samples.checked_mul(CLOCK_FREQ as u64)?;
        i64::try_from(num / self.nSamplingRate as u64).ok()
    }

    /// Validates channel count against `OMX_AUDIO_MAXCHANNELS` and non-zero sample bit depth.
    pub fn validate(&self) -> VlcResult<()> {
        if self.nChannels == 0 || self.nChannels as usize > OMX_AUDIO_MAXCHANNELS {
            return Err(VlcError::InvalidArg(format!(
                "PCM channel count {} out of range 1..={}",
                self.nChannels, OMX_AUDIO_MAXCHANNELS
            )));
        }
        if self.nBitPerSample == 0 || self.nBitPerSample % 8 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "PCM nBitPerSample {} must be a positive multiple of 8",
                self.nBitPerSample
            )));
        }
        Ok(())
    }
}

/// Audio channel mode used by both AAC and MP3 (`OMX_AUDIO_CHANNELMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_CHANNELMODETYPE {
    /// 2 channels; bitrate allocation changes per channel information.
    #[default]
    OMX_AUDIO_ChannelModeStereo = 0,
    /// Joint stereo / coupling channels for higher compression gain.
    OMX_AUDIO_ChannelModeJointStereo = 1,
    /// 2 mono channels, each encoded with half the overall bitrate.
    OMX_AUDIO_ChannelModeDual = 2,
    /// Mono channel mode.
    OMX_AUDIO_ChannelModeMono = 3,
    OMX_AUDIO_ChannelModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_ChannelModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_ChannelModeMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_CHANNELMODETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_ChannelModeStereo),
            1 => Ok(Self::OMX_AUDIO_ChannelModeJointStereo),
            2 => Ok(Self::OMX_AUDIO_ChannelModeDual),
            3 => Ok(Self::OMX_AUDIO_ChannelModeMono),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_ChannelModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_ChannelModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_ChannelModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_CHANNELMODETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// MP3 stream format (`OMX_AUDIO_MP3STREAMFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_MP3STREAMFORMATTYPE {
    /// MPEG-1 Layer 3 stream format.
    #[default]
    OMX_AUDIO_MP3StreamFormatMP1Layer3 = 0,
    /// MPEG-2 Layer 3 stream format.
    OMX_AUDIO_MP3StreamFormatMP2Layer3 = 1,
    /// MPEG-2.5 Layer 3 stream format.
    OMX_AUDIO_MP3StreamFormatMP2_5Layer3 = 2,
    OMX_AUDIO_MP3StreamFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_MP3StreamFormatVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_MP3StreamFormatMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_MP3STREAMFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_MP3StreamFormatMP1Layer3),
            1 => Ok(Self::OMX_AUDIO_MP3StreamFormatMP2Layer3),
            2 => Ok(Self::OMX_AUDIO_MP3StreamFormatMP2_5Layer3),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_MP3StreamFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_MP3StreamFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_MP3StreamFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_MP3STREAMFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// MP3 parameters (`OMX_AUDIO_PARAM_MP3TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_MP3TYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Bit rate of the input data (0 for variable or unknown).
    pub nBitRate: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSampleRate: OMX_U32,
    /// Audio bandwidth in Hz to limit the encoder (0 to let encoder decide).
    pub nAudioBandWidth: OMX_U32,
    /// Channel mode enumeration.
    pub eChannelMode: OMX_AUDIO_CHANNELMODETYPE,
    /// MP3 stream format.
    pub eFormat: OMX_AUDIO_MP3STREAMFORMATTYPE,
}

/// AAC stream encapsulation format (`OMX_AUDIO_AACSTREAMFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_AACSTREAMFORMATTYPE {
    /// AAC Audio Data Transport Stream 2 format.
    #[default]
    OMX_AUDIO_AACStreamFormatMP2ADTS = 0,
    /// AAC Audio Data Transport Stream 4 format.
    OMX_AUDIO_AACStreamFormatMP4ADTS = 1,
    /// AAC Low Overhead Audio Stream format.
    OMX_AUDIO_AACStreamFormatMP4LOAS = 2,
    /// AAC Low Overhead Audio Transport Multiplex.
    OMX_AUDIO_AACStreamFormatMP4LATM = 3,
    /// AAC Audio Data Interchange Format.
    OMX_AUDIO_AACStreamFormatADIF = 4,
    /// AAC inside MPEG-4/ISO File Format.
    OMX_AUDIO_AACStreamFormatMP4FF = 5,
    /// AAC Raw Format.
    OMX_AUDIO_AACStreamFormatRAW = 6,
    OMX_AUDIO_AACStreamFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_AACStreamFormatVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_AACStreamFormatMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_AACSTREAMFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_AACStreamFormatMP2ADTS),
            1 => Ok(Self::OMX_AUDIO_AACStreamFormatMP4ADTS),
            2 => Ok(Self::OMX_AUDIO_AACStreamFormatMP4LOAS),
            3 => Ok(Self::OMX_AUDIO_AACStreamFormatMP4LATM),
            4 => Ok(Self::OMX_AUDIO_AACStreamFormatADIF),
            5 => Ok(Self::OMX_AUDIO_AACStreamFormatMP4FF),
            6 => Ok(Self::OMX_AUDIO_AACStreamFormatRAW),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_AACStreamFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_AACStreamFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_AACStreamFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_AACSTREAMFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// AAC profile / MPEG-4 Audio Object Type (`OMX_AUDIO_AACPROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_AACPROFILETYPE {
    /// Null, not used.
    #[default]
    OMX_AUDIO_AACObjectNull = 0,
    /// AAC Main object.
    OMX_AUDIO_AACObjectMain = 1,
    /// AAC Low Complexity object (AAC profile).
    OMX_AUDIO_AACObjectLC = 2,
    /// AAC Scalable Sample Rate object.
    OMX_AUDIO_AACObjectSSR = 3,
    /// AAC Long Term Prediction object.
    OMX_AUDIO_AACObjectLTP = 4,
    /// AAC High Efficiency (object type SBR, HE-AAC profile).
    OMX_AUDIO_AACObjectHE = 5,
    /// AAC Scalable object.
    OMX_AUDIO_AACObjectScalable = 6,
    /// ER AAC Low Complexity object (Error Resilient AAC-LC).
    OMX_AUDIO_AACObjectERLC = 17,
    /// AAC Low Delay object (Error Resilient).
    OMX_AUDIO_AACObjectLD = 23,
    /// AAC High Efficiency with Parametric Stereo coding (HE-AAC v2).
    OMX_AUDIO_AACObjectHE_PS = 29,
    OMX_AUDIO_AACObjectKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_AACObjectVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_AACObjectMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_AACPROFILETYPE {
    /// Returns the default frame length in samples per channel documented for this profile.
    pub const fn default_frame_length(self) -> Option<OMX_U32> {
        match self {
            Self::OMX_AUDIO_AACObjectLC | Self::OMX_AUDIO_AACObjectERLC => Some(1024),
            Self::OMX_AUDIO_AACObjectHE | Self::OMX_AUDIO_AACObjectHE_PS => Some(2048),
            Self::OMX_AUDIO_AACObjectLD => Some(512),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OMX_AUDIO_AACPROFILETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_AACObjectNull),
            1 => Ok(Self::OMX_AUDIO_AACObjectMain),
            2 => Ok(Self::OMX_AUDIO_AACObjectLC),
            3 => Ok(Self::OMX_AUDIO_AACObjectSSR),
            4 => Ok(Self::OMX_AUDIO_AACObjectLTP),
            5 => Ok(Self::OMX_AUDIO_AACObjectHE),
            6 => Ok(Self::OMX_AUDIO_AACObjectScalable),
            17 => Ok(Self::OMX_AUDIO_AACObjectERLC),
            23 => Ok(Self::OMX_AUDIO_AACObjectLD),
            29 => Ok(Self::OMX_AUDIO_AACObjectHE_PS),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_AACObjectKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_AACObjectVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_AACObjectMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_AACPROFILETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// No AAC tools allowed or active.
pub const OMX_AUDIO_AACToolNone: OMX_U32 = 0x0000_0000;
/// Mid/side joint coding tool allowed or active.
pub const OMX_AUDIO_AACToolMS: OMX_U32 = 0x0000_0001;
/// Intensity stereo tool allowed or active.
pub const OMX_AUDIO_AACToolIS: OMX_U32 = 0x0000_0002;
/// Temporal Noise Shaping tool allowed or active.
pub const OMX_AUDIO_AACToolTNS: OMX_U32 = 0x0000_0004;
/// MPEG-4 Perceptual Noise Substitution tool allowed or active.
pub const OMX_AUDIO_AACToolPNS: OMX_U32 = 0x0000_0008;
/// MPEG-4 Long Term Prediction tool allowed or active.
pub const OMX_AUDIO_AACToolLTP: OMX_U32 = 0x0000_0010;
/// All AAC tools allowed or active.
pub const OMX_AUDIO_AACToolAll: OMX_U32 = 0x7FFF_FFFF;

/// No AAC Error Resilience (ER) tools allowed/used.
pub const OMX_AUDIO_AACERNone: OMX_U32 = 0x0000_0000;
/// VCB11: Virtual Code Books for AAC section data.
pub const OMX_AUDIO_AACERVCB11: OMX_U32 = 0x0000_0001;
/// RVLC: Reversible Variable Length Coding.
pub const OMX_AUDIO_AACERRVLC: OMX_U32 = 0x0000_0002;
/// HCR: Huffman Codeword Reordering.
pub const OMX_AUDIO_AACERHCR: OMX_U32 = 0x0000_0004;
/// All AAC ER tools allowed/used.
pub const OMX_AUDIO_AACERAll: OMX_U32 = 0x7FFF_FFFF;

/// AAC parameters (`OMX_AUDIO_PARAM_AACPROFILETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_AACPROFILETYPE {
    /// Size of this structure, in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSampleRate: OMX_U32,
    /// Bit rate of the input data (0 for variable or unknown).
    pub nBitRate: OMX_U32,
    /// Audio bandwidth in Hz to limit the encoder (0 to let encoder decide).
    pub nAudioBandWidth: OMX_U32,
    /// Frame length in audio samples per channel (1024/960 LC, 2048 HE-AAC, 480/512 LD, 0 auto).
    pub nFrameLength: OMX_U32,
    /// AAC tool usage bitmask (`OMX_AUDIO_AACTool*`).
    pub nAACtools: OMX_U32,
    /// MPEG-4 AAC error resilience tool usage bitmask (`OMX_AUDIO_AACER*`).
    pub nAACERtools: OMX_U32,
    /// AAC profile enumeration.
    pub eAACProfile: OMX_AUDIO_AACPROFILETYPE,
    /// AAC stream format enumeration.
    pub eAACStreamFormat: OMX_AUDIO_AACSTREAMFORMATTYPE,
    /// Channel mode enumeration.
    pub eChannelMode: OMX_AUDIO_CHANNELMODETYPE,
}

/// Vorbis parameters (`OMX_AUDIO_PARAM_VORBISTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_PARAM_VORBISTYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Target bitrate in bps (0 for variable rate or unknown).
    pub nBitRate: OMX_U32,
    /// Minimum bitrate in bps.
    pub nMinBitRate: OMX_U32,
    /// Maximum bitrate in bps.
    pub nMaxBitRate: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSampleRate: OMX_U32,
    /// Audio bandwidth in Hz to limit the encoder (0 to let encoder decide).
    pub nAudioBandWidth: OMX_U32,
    /// Encoding quality between -1 (low) and 10 (high); default 3.
    pub nQuality: OMX_S32,
    /// Enable bitrate management mode instead of normal VBR.
    pub bManaged: OMX_BOOL,
    /// Downmix input from stereo to mono.
    pub bDownmix: OMX_BOOL,
}

impl Default for OMX_AUDIO_PARAM_VORBISTYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannels: 0,
            nBitRate: 0,
            nMinBitRate: 0,
            nMaxBitRate: 0,
            nSampleRate: 0,
            nAudioBandWidth: 0,
            nQuality: 3,
            bManaged: OMX_BOOL::OMX_FALSE,
            bDownmix: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// WMA version (`OMX_AUDIO_WMAFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_WMAFORMATTYPE {
    /// Format unused or unknown.
    #[default]
    OMX_AUDIO_WMAFormatUnused = 0,
    /// Windows Media Audio format 7.
    OMX_AUDIO_WMAFormat7 = 1,
    /// Windows Media Audio format 8.
    OMX_AUDIO_WMAFormat8 = 2,
    /// Windows Media Audio format 9.
    OMX_AUDIO_WMAFormat9 = 3,
    OMX_AUDIO_WMAFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_WMAFormatVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_WMAFormatMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_WMAFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_WMAFormatUnused),
            1 => Ok(Self::OMX_AUDIO_WMAFormat7),
            2 => Ok(Self::OMX_AUDIO_WMAFormat8),
            3 => Ok(Self::OMX_AUDIO_WMAFormat9),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_WMAFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_WMAFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_WMAFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_WMAFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// WMA profile (`OMX_AUDIO_WMAPROFILETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_WMAPROFILETYPE {
    /// Profile unused or unknown.
    #[default]
    OMX_AUDIO_WMAProfileUnused = 0,
    /// Windows Media Audio version 9 profile L1.
    OMX_AUDIO_WMAProfileL1 = 1,
    /// Windows Media Audio version 9 profile L2.
    OMX_AUDIO_WMAProfileL2 = 2,
    /// Windows Media Audio version 9 profile L3.
    OMX_AUDIO_WMAProfileL3 = 3,
    OMX_AUDIO_WMAProfileKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_WMAProfileVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_WMAProfileMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_WMAPROFILETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_WMAProfileUnused),
            1 => Ok(Self::OMX_AUDIO_WMAProfileL1),
            2 => Ok(Self::OMX_AUDIO_WMAProfileL2),
            3 => Ok(Self::OMX_AUDIO_WMAProfileL3),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_WMAProfileKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_WMAProfileVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_WMAProfileMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_WMAPROFILETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// WMA parameters (`OMX_AUDIO_PARAM_WMATYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_WMATYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U16,
    /// Bit rate of the input data (0 for variable or unknown).
    pub nBitRate: OMX_U32,
    /// Version of WMA stream / data.
    pub eFormat: OMX_AUDIO_WMAFORMATTYPE,
    /// Profile of WMA stream / data.
    pub eProfile: OMX_AUDIO_WMAPROFILETYPE,
    /// Sampling rate of the source data.
    pub nSamplingRate: OMX_U32,
    /// Block alignment / block size in bytes.
    pub nBlockAlign: OMX_U16,
    /// WMA type-specific encode options.
    pub nEncodeOptions: OMX_U16,
    /// WMA type-specific super block alignment.
    pub nSuperBlockAlign: OMX_U32,
}

/// RealAudio format (`OMX_AUDIO_RAFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_RAFORMATTYPE {
    /// Format unused or unknown.
    #[default]
    OMX_AUDIO_RAFormatUnused = 0,
    /// RealAudio 8 codec.
    OMX_AUDIO_RA8 = 1,
    /// RealAudio 9 codec.
    OMX_AUDIO_RA9 = 2,
    /// MPEG-4 AAC codec for bitrates above 128 kbps.
    OMX_AUDIO_RA10_AAC = 3,
    /// RealAudio codec for bitrates below 128 kbps.
    OMX_AUDIO_RA10_CODEC = 4,
    /// RealAudio Lossless.
    OMX_AUDIO_RA10_LOSSLESS = 5,
    /// RealAudio Multichannel.
    OMX_AUDIO_RA10_MULTICHANNEL = 6,
    /// RealAudio Voice for bitrates below 15 kbps.
    OMX_AUDIO_RA10_VOICE = 7,
    OMX_AUDIO_RAFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_RAFormatVendorStartUnused = 0x7F00_0000,
    /// Preserves the upstream Khronos header enumerator name `OMX_VIDEO_RAFormatMax`.
    OMX_VIDEO_RAFormatMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_RAFORMATTYPE {
    /// Alias for `OMX_VIDEO_RAFormatMax`.
    pub const OMX_AUDIO_RAFormatMax: Self = Self::OMX_VIDEO_RAFormatMax;
}

impl TryFrom<u32> for OMX_AUDIO_RAFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_RAFormatUnused),
            1 => Ok(Self::OMX_AUDIO_RA8),
            2 => Ok(Self::OMX_AUDIO_RA9),
            3 => Ok(Self::OMX_AUDIO_RA10_AAC),
            4 => Ok(Self::OMX_AUDIO_RA10_CODEC),
            5 => Ok(Self::OMX_AUDIO_RA10_LOSSLESS),
            6 => Ok(Self::OMX_AUDIO_RA10_MULTICHANNEL),
            7 => Ok(Self::OMX_AUDIO_RA10_VOICE),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_RAFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_RAFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_VIDEO_RAFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_RAFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// RealAudio parameters (`OMX_AUDIO_PARAM_RATYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_RATYPE {
    /// Size of this structure, in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Sampling rate of the source data.
    pub nSamplingRate: OMX_U32,
    /// Bits per frame.
    pub nBitsPerFrame: OMX_U32,
    /// Samples per frame.
    pub nSamplePerFrame: OMX_U32,
    /// Number of coupling quantization bits in the stream.
    pub nCouplingQuantBits: OMX_U32,
    /// Coupling start region in the stream.
    pub nCouplingStartRegion: OMX_U32,
    /// Number of regions value.
    pub nNumRegions: OMX_U32,
    /// RealAudio audio format.
    pub eFormat: OMX_AUDIO_RAFORMATTYPE,
}

/// SBC allocation method type (`OMX_AUDIO_SBCALLOCMETHODTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_SBCALLOCMETHODTYPE {
    /// Loudness allocation method.
    #[default]
    OMX_AUDIO_SBCAllocMethodLoudness = 0,
    /// SNR allocation method.
    OMX_AUDIO_SBCAllocMethodSNR = 1,
    OMX_AUDIO_SBCAllocMethodKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_SBCAllocMethodVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_SBCAllocMethodMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_SBCALLOCMETHODTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_SBCAllocMethodLoudness),
            1 => Ok(Self::OMX_AUDIO_SBCAllocMethodSNR),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_SBCAllocMethodKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_SBCAllocMethodVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_SBCAllocMethodMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_SBCALLOCMETHODTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// SBC parameters (`OMX_AUDIO_PARAM_SBCTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_SBCTYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Bit rate of the input data (0 for variable or unknown).
    pub nBitRate: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSampleRate: OMX_U32,
    /// Number of blocks.
    pub nBlocks: OMX_U32,
    /// Number of subbands.
    pub nSubbands: OMX_U32,
    /// Bitpool value.
    pub nBitPool: OMX_U32,
    /// Use bitrate value instead of bitpool.
    pub bEnableBitrate: OMX_BOOL,
    /// Channel mode enumeration.
    pub eChannelMode: OMX_AUDIO_CHANNELMODETYPE,
    /// SBC allocation method type.
    pub eSBCAllocType: OMX_AUDIO_SBCALLOCMETHODTYPE,
}

/// ADPCM stream format parameters (`OMX_AUDIO_PARAM_ADPCMTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_ADPCMTYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels in the data stream.
    pub nChannels: OMX_U32,
    /// Number of bits in each sample.
    pub nBitsPerSample: OMX_U32,
    /// Sampling rate of the source data (0 for variable or unknown).
    pub nSampleRate: OMX_U32,
}

/// G.723.1 rate (`OMX_AUDIO_G723RATE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_G723RATE {
    /// Mode unused / unknown.
    #[default]
    OMX_AUDIO_G723ModeUnused = 0,
    /// 5300 bps.
    OMX_AUDIO_G723ModeLow = 1,
    /// 6300 bps.
    OMX_AUDIO_G723ModeHigh = 2,
    OMX_AUDIO_G723ModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_G723ModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_G723ModeMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_G723RATE {
    /// Returns the nominal bitrate in bps for this G.723.1 mode.
    pub const fn bitrate_bps(self) -> Option<OMX_U32> {
        match self {
            Self::OMX_AUDIO_G723ModeLow => Some(5_300),
            Self::OMX_AUDIO_G723ModeHigh => Some(6_300),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OMX_AUDIO_G723RATE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_G723ModeUnused),
            1 => Ok(Self::OMX_AUDIO_G723ModeLow),
            2 => Ok(Self::OMX_AUDIO_G723ModeHigh),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_G723ModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_G723ModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_G723ModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_G723RATE: 0x{value:08x}"
            ))),
        }
    }
}

/// G.723 stream format parameters — sample rate must be 8 kHz (`OMX_AUDIO_PARAM_G723TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_G723TYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels in the data stream.
    pub nChannels: OMX_U32,
    /// Enable Discontinuous Transmission.
    pub bDTX: OMX_BOOL,
    /// G.723 bit rate mode.
    pub eBitRate: OMX_AUDIO_G723RATE,
    /// Enable High Pass Filter.
    pub bHiPassFilter: OMX_BOOL,
    /// Enable Post Filter.
    pub bPostFilter: OMX_BOOL,
}

/// ITU G.726 (ADPCM) rate (`OMX_AUDIO_G726MODE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_G726MODE {
    /// G.726 mode unused / unknown.
    #[default]
    OMX_AUDIO_G726ModeUnused = 0,
    /// 16 kbps.
    OMX_AUDIO_G726Mode16 = 1,
    /// 24 kbps.
    OMX_AUDIO_G726Mode24 = 2,
    /// 32 kbps (most common rate, also G.721).
    OMX_AUDIO_G726Mode32 = 3,
    /// 40 kbps.
    OMX_AUDIO_G726Mode40 = 4,
    OMX_AUDIO_G726ModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_G726ModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_G726ModeMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_G726MODE {
    /// Returns the nominal bitrate in bps for this G.726 mode.
    pub const fn bitrate_bps(self) -> Option<OMX_U32> {
        match self {
            Self::OMX_AUDIO_G726Mode16 => Some(16_000),
            Self::OMX_AUDIO_G726Mode24 => Some(24_000),
            Self::OMX_AUDIO_G726Mode32 => Some(32_000),
            Self::OMX_AUDIO_G726Mode40 => Some(40_000),
            _ => None,
        }
    }
}

impl TryFrom<u32> for OMX_AUDIO_G726MODE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_G726ModeUnused),
            1 => Ok(Self::OMX_AUDIO_G726Mode16),
            2 => Ok(Self::OMX_AUDIO_G726Mode24),
            3 => Ok(Self::OMX_AUDIO_G726Mode32),
            4 => Ok(Self::OMX_AUDIO_G726Mode40),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_G726ModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_G726ModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_G726ModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_G726MODE: 0x{value:08x}"
            ))),
        }
    }
}

/// G.726 stream format parameters — must be at 8 kHz (`OMX_AUDIO_PARAM_G726TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_G726TYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels in the data stream.
    pub nChannels: OMX_U32,
    /// G.726 mode.
    pub eG726Mode: OMX_AUDIO_G726MODE,
}

/// G.729 coder type (`OMX_AUDIO_G729TYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_G729TYPE {
    /// ITU G.729 encoded data.
    #[default]
    OMX_AUDIO_G729 = 0,
    /// ITU G.729 Annex A encoded data.
    OMX_AUDIO_G729A = 1,
    /// ITU G.729 with Annex B encoded data.
    OMX_AUDIO_G729B = 2,
    /// ITU G.729 Annexes A and B encoded data.
    OMX_AUDIO_G729AB = 3,
    OMX_AUDIO_G729KhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_G729VendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_G729Max = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_G729TYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_G729),
            1 => Ok(Self::OMX_AUDIO_G729A),
            2 => Ok(Self::OMX_AUDIO_G729B),
            3 => Ok(Self::OMX_AUDIO_G729AB),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_G729KhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_G729VendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_G729Max),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_G729TYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// G.729 stream format parameters (`OMX_AUDIO_PARAM_G729TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_G729TYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels in the data stream.
    pub nChannels: OMX_U32,
    /// Enable Discontinuous Transmission.
    pub bDTX: OMX_BOOL,
    /// G.729 coder variant.
    pub eBitType: OMX_AUDIO_G729TYPE,
}

/// AMR frame format (`OMX_AUDIO_AMRFRAMEFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_AMRFRAMEFORMATTYPE {
    /// AMR Conformance (Standard) Format.
    #[default]
    OMX_AUDIO_AMRFrameFormatConformance = 0,
    /// AMR Interface Format 1.
    OMX_AUDIO_AMRFrameFormatIF1 = 1,
    /// AMR Interface Format 2.
    OMX_AUDIO_AMRFrameFormatIF2 = 2,
    /// AMR File Storage Format.
    OMX_AUDIO_AMRFrameFormatFSF = 3,
    /// AMR Real-Time Transport Protocol Payload Format.
    OMX_AUDIO_AMRFrameFormatRTPPayload = 4,
    /// ITU Format.
    OMX_AUDIO_AMRFrameFormatITU = 5,
    OMX_AUDIO_AMRFrameFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_AMRFrameFormatVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_AMRFrameFormatMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_AMRFRAMEFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_AMRFrameFormatConformance),
            1 => Ok(Self::OMX_AUDIO_AMRFrameFormatIF1),
            2 => Ok(Self::OMX_AUDIO_AMRFrameFormatIF2),
            3 => Ok(Self::OMX_AUDIO_AMRFrameFormatFSF),
            4 => Ok(Self::OMX_AUDIO_AMRFrameFormatRTPPayload),
            5 => Ok(Self::OMX_AUDIO_AMRFrameFormatITU),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_AMRFrameFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_AMRFrameFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_AMRFrameFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_AMRFRAMEFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// AMR band mode (`OMX_AUDIO_AMRBANDMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_AMRBANDMODETYPE {
    /// AMRNB Mode unused / unknown.
    #[default]
    OMX_AUDIO_AMRBandModeUnused = 0,
    /// AMRNB Mode 0 = 4750 bps.
    OMX_AUDIO_AMRBandModeNB0 = 1,
    /// AMRNB Mode 1 = 5150 bps.
    OMX_AUDIO_AMRBandModeNB1 = 2,
    /// AMRNB Mode 2 = 5900 bps.
    OMX_AUDIO_AMRBandModeNB2 = 3,
    /// AMRNB Mode 3 = 6700 bps.
    OMX_AUDIO_AMRBandModeNB3 = 4,
    /// AMRNB Mode 4 = 7400 bps.
    OMX_AUDIO_AMRBandModeNB4 = 5,
    /// AMRNB Mode 5 = 7950 bps.
    OMX_AUDIO_AMRBandModeNB5 = 6,
    /// AMRNB Mode 6 = 10200 bps.
    OMX_AUDIO_AMRBandModeNB6 = 7,
    /// AMRNB Mode 7 = 12200 bps.
    OMX_AUDIO_AMRBandModeNB7 = 8,
    /// AMRWB Mode 0 = 6600 bps.
    OMX_AUDIO_AMRBandModeWB0 = 9,
    /// AMRWB Mode 1 = 8850 bps.
    OMX_AUDIO_AMRBandModeWB1 = 10,
    /// AMRWB Mode 2 = 12650 bps.
    OMX_AUDIO_AMRBandModeWB2 = 11,
    /// AMRWB Mode 3 = 14250 bps.
    OMX_AUDIO_AMRBandModeWB3 = 12,
    /// AMRWB Mode 4 = 15850 bps.
    OMX_AUDIO_AMRBandModeWB4 = 13,
    /// AMRWB Mode 5 = 18250 bps.
    OMX_AUDIO_AMRBandModeWB5 = 14,
    /// AMRWB Mode 6 = 19850 bps.
    OMX_AUDIO_AMRBandModeWB6 = 15,
    /// AMRWB Mode 7 = 23050 bps.
    OMX_AUDIO_AMRBandModeWB7 = 16,
    /// AMRWB Mode 8 = 23850 bps.
    OMX_AUDIO_AMRBandModeWB8 = 17,
    OMX_AUDIO_AMRBandModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_AMRBandModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_AMRBandModeMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_AMRBANDMODETYPE {
    /// Returns the exact bit rate in bits per second for each defined AMR-NB / AMR-WB mode.
    pub const fn bitrate_bps(self) -> Option<OMX_U32> {
        match self {
            Self::OMX_AUDIO_AMRBandModeNB0 => Some(4_750),
            Self::OMX_AUDIO_AMRBandModeNB1 => Some(5_150),
            Self::OMX_AUDIO_AMRBandModeNB2 => Some(5_900),
            Self::OMX_AUDIO_AMRBandModeNB3 => Some(6_700),
            Self::OMX_AUDIO_AMRBandModeNB4 => Some(7_400),
            Self::OMX_AUDIO_AMRBandModeNB5 => Some(7_950),
            Self::OMX_AUDIO_AMRBandModeNB6 => Some(10_200),
            Self::OMX_AUDIO_AMRBandModeNB7 => Some(12_200),
            Self::OMX_AUDIO_AMRBandModeWB0 => Some(6_600),
            Self::OMX_AUDIO_AMRBandModeWB1 => Some(8_850),
            Self::OMX_AUDIO_AMRBandModeWB2 => Some(12_650),
            Self::OMX_AUDIO_AMRBandModeWB3 => Some(14_250),
            Self::OMX_AUDIO_AMRBandModeWB4 => Some(15_850),
            Self::OMX_AUDIO_AMRBandModeWB5 => Some(18_250),
            Self::OMX_AUDIO_AMRBandModeWB6 => Some(19_850),
            Self::OMX_AUDIO_AMRBandModeWB7 => Some(23_050),
            Self::OMX_AUDIO_AMRBandModeWB8 => Some(23_850),
            _ => None,
        }
    }

    /// Returns `true` if this mode is an AMR-WB (wideband, 16 kHz) mode.
    pub const fn is_wideband(self) -> bool {
        matches!(
            self,
            Self::OMX_AUDIO_AMRBandModeWB0
                | Self::OMX_AUDIO_AMRBandModeWB1
                | Self::OMX_AUDIO_AMRBandModeWB2
                | Self::OMX_AUDIO_AMRBandModeWB3
                | Self::OMX_AUDIO_AMRBandModeWB4
                | Self::OMX_AUDIO_AMRBandModeWB5
                | Self::OMX_AUDIO_AMRBandModeWB6
                | Self::OMX_AUDIO_AMRBandModeWB7
                | Self::OMX_AUDIO_AMRBandModeWB8
        )
    }
}

impl TryFrom<u32> for OMX_AUDIO_AMRBANDMODETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_AMRBandModeUnused),
            1 => Ok(Self::OMX_AUDIO_AMRBandModeNB0),
            2 => Ok(Self::OMX_AUDIO_AMRBandModeNB1),
            3 => Ok(Self::OMX_AUDIO_AMRBandModeNB2),
            4 => Ok(Self::OMX_AUDIO_AMRBandModeNB3),
            5 => Ok(Self::OMX_AUDIO_AMRBandModeNB4),
            6 => Ok(Self::OMX_AUDIO_AMRBandModeNB5),
            7 => Ok(Self::OMX_AUDIO_AMRBandModeNB6),
            8 => Ok(Self::OMX_AUDIO_AMRBandModeNB7),
            9 => Ok(Self::OMX_AUDIO_AMRBandModeWB0),
            10 => Ok(Self::OMX_AUDIO_AMRBandModeWB1),
            11 => Ok(Self::OMX_AUDIO_AMRBandModeWB2),
            12 => Ok(Self::OMX_AUDIO_AMRBandModeWB3),
            13 => Ok(Self::OMX_AUDIO_AMRBandModeWB4),
            14 => Ok(Self::OMX_AUDIO_AMRBandModeWB5),
            15 => Ok(Self::OMX_AUDIO_AMRBandModeWB6),
            16 => Ok(Self::OMX_AUDIO_AMRBandModeWB7),
            17 => Ok(Self::OMX_AUDIO_AMRBandModeWB8),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_AMRBandModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_AMRBandModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_AMRBandModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_AMRBANDMODETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// AMR Discontinuous Transmission mode (`OMX_AUDIO_AMRDTXMODETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_AMRDTXMODETYPE {
    /// AMR Discontinuous Transmission Mode is disabled.
    #[default]
    OMX_AUDIO_AMRDTXModeOff = 0,
    /// AMR DTX using Voice Activity Detector 1 (VAD1).
    OMX_AUDIO_AMRDTXModeOnVAD1 = 1,
    /// AMR DTX using Voice Activity Detector 2 (VAD2).
    OMX_AUDIO_AMRDTXModeOnVAD2 = 2,
    /// Codec automatically selects between Off, VAD1, or VAD2 modes.
    OMX_AUDIO_AMRDTXModeOnAuto = 3,
    /// DTX as EFR instead of AMR standard (3GPP 26.101, frame type = 8, 9, 10).
    OMX_AUDIO_AMRDTXasEFR = 4,
    OMX_AUDIO_AMRDTXModeKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_AMRDTXModeVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_AMRDTXModeMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_AMRDTXMODETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_AMRDTXModeOff),
            1 => Ok(Self::OMX_AUDIO_AMRDTXModeOnVAD1),
            2 => Ok(Self::OMX_AUDIO_AMRDTXModeOnVAD2),
            3 => Ok(Self::OMX_AUDIO_AMRDTXModeOnAuto),
            4 => Ok(Self::OMX_AUDIO_AMRDTXasEFR),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_AMRDTXModeKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_AMRDTXModeVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_AMRDTXModeMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_AMRDTXMODETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// AMR parameters (`OMX_AUDIO_PARAM_AMRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_AMRTYPE {
    /// Size of the structure in bytes.
    pub nSize: OMX_U32,
    /// OMX specification version information.
    pub nVersion: OMX_VERSIONTYPE,
    /// Port that this structure applies to.
    pub nPortIndex: OMX_U32,
    /// Number of channels.
    pub nChannels: OMX_U32,
    /// Bit rate read-only field.
    pub nBitRate: OMX_U32,
    /// AMR Band Mode enumeration.
    pub eAMRBandMode: OMX_AUDIO_AMRBANDMODETYPE,
    /// AMR DTX Mode enumeration.
    pub eAMRDTXMode: OMX_AUDIO_AMRDTXMODETYPE,
    /// AMR frame format enumeration.
    pub eAMRFrameFormat: OMX_AUDIO_AMRFRAMEFORMATTYPE,
}

/// GSM-FR (ETSI 06.10, 3GPP 46.010) stream format parameters (`OMX_AUDIO_PARAM_GSMFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_GSMFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// GSM-HR (ETSI 06.20, 3GPP 46.020) stream format parameters (`OMX_AUDIO_PARAM_GSMHRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_GSMHRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// GSM-EFR (ETSI 06.60, 3GPP 46.060) stream format parameters (`OMX_AUDIO_PARAM_GSMEFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_GSMEFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// TDMA FR (TIA/EIA-136-420, VSELP 7.95 kbps) stream format parameters (`OMX_AUDIO_PARAM_TDMAFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_TDMAFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// TDMA EFR (TIA/EIA-136-410, ACELP 7.4 kbps) stream format parameters (`OMX_AUDIO_PARAM_TDMAEFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_TDMAEFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// PDC FR (RCR-27, VSELP 6.7 kbps) stream format parameters (`OMX_AUDIO_PARAM_PDCFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_PDCFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// PDC EFR (RCR-27, ACELP 6.7 kbps) stream format parameters (`OMX_AUDIO_PARAM_PDCEFRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_PDCEFRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// PDC HR (RCR-27, PSI-CELP 3.45 kbps) stream format parameters (`OMX_AUDIO_PARAM_PDCHRTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_PDCHRTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub bDTX: OMX_BOOL,
    pub bHiPassFilter: OMX_BOOL,
}

/// CDMA rate types (`OMX_AUDIO_CDMARATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_CDMARATETYPE {
    /// CDMA encoded frame is blank.
    #[default]
    OMX_AUDIO_CDMARateBlank = 0,
    /// CDMA encoded frame in full rate.
    OMX_AUDIO_CDMARateFull = 1,
    /// CDMA encoded frame in half rate.
    OMX_AUDIO_CDMARateHalf = 2,
    /// CDMA encoded frame in quarter rate.
    OMX_AUDIO_CDMARateQuarter = 3,
    /// CDMA encoded frame in eighth rate (DTX).
    OMX_AUDIO_CDMARateEighth = 4,
    /// CDMA erasure frame.
    OMX_AUDIO_CDMARateErasure = 5,
    OMX_AUDIO_CDMARateKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_CDMARateVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_CDMARateMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_CDMARATETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_CDMARateBlank),
            1 => Ok(Self::OMX_AUDIO_CDMARateFull),
            2 => Ok(Self::OMX_AUDIO_CDMARateHalf),
            3 => Ok(Self::OMX_AUDIO_CDMARateQuarter),
            4 => Ok(Self::OMX_AUDIO_CDMARateEighth),
            5 => Ok(Self::OMX_AUDIO_CDMARateErasure),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_CDMARateKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_CDMARateVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_CDMARateMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_CDMARATETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// QCELP8 (TIA/EIA-96, up to 8 kbps coder) stream format parameters (`OMX_AUDIO_PARAM_QCELP8TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_PARAM_QCELP8TYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub nBitRate: OMX_U32,
    pub eCDMARate: OMX_AUDIO_CDMARATETYPE,
    /// Minimal rate for the encoder (`1..=4`, default 1).
    pub nMinBitRate: OMX_U32,
    /// Maximal rate for the encoder (`1..=4`, default 4).
    pub nMaxBitRate: OMX_U32,
}

impl Default for OMX_AUDIO_PARAM_QCELP8TYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannels: 0,
            nBitRate: 0,
            eCDMARate: OMX_AUDIO_CDMARATETYPE::default(),
            nMinBitRate: 1,
            nMaxBitRate: 4,
        }
    }
}

/// QCELP13 (CDMA, EIA/TIA-733, 13.3 kbps coder) stream format parameters (`OMX_AUDIO_PARAM_QCELP13TYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_PARAM_QCELP13TYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub eCDMARate: OMX_AUDIO_CDMARATETYPE,
    /// Minimal rate for the encoder (`1..=4`, default 1).
    pub nMinBitRate: OMX_U32,
    /// Maximal rate for the encoder (`1..=4`, default 4).
    pub nMaxBitRate: OMX_U32,
}

impl Default for OMX_AUDIO_PARAM_QCELP13TYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannels: 0,
            eCDMARate: OMX_AUDIO_CDMARATETYPE::default(),
            nMinBitRate: 1,
            nMaxBitRate: 4,
        }
    }
}

/// EVRC (CDMA, EIA/TIA-127, RCELP up to 8.55 kbps coder) stream format parameters (`OMX_AUDIO_PARAM_EVRCTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_PARAM_EVRCTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    /// Actual frame rate.
    pub eCDMARate: OMX_AUDIO_CDMARATETYPE,
    /// RATE_REDUCtion is requested for this frame.
    pub bRATE_REDUCon: OMX_BOOL,
    /// Minimal rate for the encoder (`1..=4`, default 1).
    pub nMinBitRate: OMX_U32,
    /// Maximal rate for the encoder (`1..=4`, default 4).
    pub nMaxBitRate: OMX_U32,
    /// Enable encoder's High Pass Filter.
    pub bHiPassFilter: OMX_BOOL,
    /// Enable encoder's noise suppressor pre-processing.
    pub bNoiseSuppressor: OMX_BOOL,
    /// Enable decoder's post filter.
    pub bPostFilter: OMX_BOOL,
}

impl Default for OMX_AUDIO_PARAM_EVRCTYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannels: 0,
            eCDMARate: OMX_AUDIO_CDMARATETYPE::default(),
            bRATE_REDUCon: OMX_BOOL::OMX_FALSE,
            nMinBitRate: 1,
            nMaxBitRate: 4,
            bHiPassFilter: OMX_BOOL::OMX_FALSE,
            bNoiseSuppressor: OMX_BOOL::OMX_FALSE,
            bPostFilter: OMX_BOOL::OMX_FALSE,
        }
    }
}

/// SMV (up to 8.55 kbps coder) stream format parameters (`OMX_AUDIO_PARAM_SMVTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_PARAM_SMVTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub nChannels: OMX_U32,
    pub eCDMARate: OMX_AUDIO_CDMARATETYPE,
    pub bRATE_REDUCon: OMX_BOOL,
    pub nMinBitRate: OMX_U32,
    pub nMaxBitRate: OMX_U32,
    pub bHiPassFilter: OMX_BOOL,
    pub bNoiseSuppressor: OMX_BOOL,
    pub bPostFilter: OMX_BOOL,
}

impl Default for OMX_AUDIO_PARAM_SMVTYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannels: 0,
            eCDMARate: OMX_AUDIO_CDMARATETYPE::default(),
            bRATE_REDUCon: OMX_BOOL::OMX_FALSE,
            nMinBitRate: 1,
            nMaxBitRate: 4,
            bHiPassFilter: OMX_BOOL::OMX_FALSE,
            bNoiseSuppressor: OMX_BOOL::OMX_FALSE,
            bPostFilter: OMX_BOOL::OMX_FALSE,
        }
    }
}

// ---------------------------------------------------------------------------
// MIDI Group
// ---------------------------------------------------------------------------

/// MIDI file format (`OMX_AUDIO_MIDIFORMATTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_MIDIFORMATTYPE {
    /// MIDI format unknown or don't care.
    #[default]
    OMX_AUDIO_MIDIFormatUnknown = 0,
    /// Standard MIDI File Type 0.
    OMX_AUDIO_MIDIFormatSMF0 = 1,
    /// Standard MIDI File Type 1.
    OMX_AUDIO_MIDIFormatSMF1 = 2,
    /// Standard MIDI File Type 2.
    OMX_AUDIO_MIDIFormatSMF2 = 3,
    /// SP-MIDI.
    OMX_AUDIO_MIDIFormatSPMIDI = 4,
    /// eXtensible Music Format type 0.
    OMX_AUDIO_MIDIFormatXMF0 = 5,
    /// eXtensible Music Format type 1.
    OMX_AUDIO_MIDIFormatXMF1 = 6,
    /// Mobile XMF (eXtensible Music Format type 2).
    OMX_AUDIO_MIDIFormatMobileXMF = 7,
    OMX_AUDIO_MIDIFormatKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_MIDIFormatVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_MIDIFormatMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_MIDIFORMATTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_MIDIFormatUnknown),
            1 => Ok(Self::OMX_AUDIO_MIDIFormatSMF0),
            2 => Ok(Self::OMX_AUDIO_MIDIFormatSMF1),
            3 => Ok(Self::OMX_AUDIO_MIDIFormatSMF2),
            4 => Ok(Self::OMX_AUDIO_MIDIFormatSPMIDI),
            5 => Ok(Self::OMX_AUDIO_MIDIFormatXMF0),
            6 => Ok(Self::OMX_AUDIO_MIDIFormatXMF1),
            7 => Ok(Self::OMX_AUDIO_MIDIFormatMobileXMF),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_MIDIFormatKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_MIDIFormatVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_MIDIFormatMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_MIDIFORMATTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// MIDI parameters (`OMX_AUDIO_PARAM_MIDITYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_MIDITYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Size of the MIDI file in bytes when passed whole; 0 if merged and streamed.
    pub nFileSize: OMX_U32,
    /// Maximum simultaneous polyphonic voices (0 = device default).
    pub sMaxPolyphony: OMX_BU32,
    /// Whether to load default sound bank at initialization.
    pub bLoadDefaultSound: OMX_BOOL,
    /// Version / format of the MIDI file.
    pub eMidiFormat: OMX_AUDIO_MIDIFORMATTYPE,
}

/// Type of the MIDI sound bank (`OMX_AUDIO_MIDISOUNDBANKTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_MIDISOUNDBANKTYPE {
    /// Unused/unknown soundbank type.
    #[default]
    OMX_AUDIO_MIDISoundBankUnused = 0,
    /// DLS version 1.
    OMX_AUDIO_MIDISoundBankDLS1 = 1,
    /// DLS version 2.
    OMX_AUDIO_MIDISoundBankDLS2 = 2,
    /// Mobile DLS, using the base functionality.
    OMX_AUDIO_MIDISoundBankMobileDLSBase = 3,
    /// Mobile DLS, using the specification-defined optional feature set.
    OMX_AUDIO_MIDISoundBankMobileDLSPlusOptions = 4,
    OMX_AUDIO_MIDISoundBankKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_MIDISoundBankVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_MIDISoundBankMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_MIDISOUNDBANKTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_MIDISoundBankUnused),
            1 => Ok(Self::OMX_AUDIO_MIDISoundBankDLS1),
            2 => Ok(Self::OMX_AUDIO_MIDISoundBankDLS2),
            3 => Ok(Self::OMX_AUDIO_MIDISoundBankMobileDLSBase),
            4 => Ok(Self::OMX_AUDIO_MIDISoundBankMobileDLSPlusOptions),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_MIDISoundBankKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_MIDISoundBankVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_MIDISoundBankMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_MIDISOUNDBANKTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Bank layout describing how bank MSB & LSB are used in DLS (`OMX_AUDIO_MIDISOUNDBANKLAYOUTTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_MIDISOUNDBANKLAYOUTTYPE {
    /// Unused/unknown soundbank layout.
    #[default]
    OMX_AUDIO_MIDISoundBankLayoutUnused = 0,
    /// GS layout (based on bank MSB `0x00`).
    OMX_AUDIO_MIDISoundBankLayoutGM = 1,
    /// General MIDI 2 layout (using MSB `0x78`/`0x79`, LSB `0x00`).
    OMX_AUDIO_MIDISoundBankLayoutGM2 = 2,
    /// Does not conform to any bank numbering standards.
    OMX_AUDIO_MIDISoundBankLayoutUser = 3,
    OMX_AUDIO_MIDISoundBankLayoutKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_MIDISoundBankLayoutVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_MIDISoundBankLayoutMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_MIDISOUNDBANKLAYOUTTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutUnused),
            1 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutGM),
            2 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutGM2),
            3 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutUser),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_MIDISoundBankLayoutMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_MIDISOUNDBANKLAYOUTTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// MIDI params to load/unload a user soundbank (`OMX_AUDIO_PARAM_MIDILOADUSERSOUNDTYPE`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_PARAM_MIDILOADUSERSOUNDTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// DLS file index to be loaded.
    pub nDLSIndex: OMX_U32,
    /// Size in bytes.
    pub nDLSSize: OMX_U32,
    /// DLS file data buffer (safe Rust replacement for `OMX_PTR pDLSData`).
    pub pDLSData: Vec<OMX_U8>,
    /// MIDI sound bank type enumeration.
    pub eMidiSoundBank: OMX_AUDIO_MIDISOUNDBANKTYPE,
    /// MIDI sound bank layout enumeration.
    pub eMidiSoundBankLayout: OMX_AUDIO_MIDISOUNDBANKLAYOUTTYPE,
}

/// Structure for live MIDI events and MIP messages (`OMX_AUDIO_CONFIG_MIDIIMMEDIATEEVENTTYPE`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MIDIIMMEDIATEEVENTTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Size of immediate MIDI events or MIP message in bytes.
    pub nMidiEventSize: OMX_U32,
    /// MIDI event bytes or MIP message buffer.
    pub nMidiEvents: Vec<OMX_U8>,
}

impl OMX_AUDIO_CONFIG_MIDIIMMEDIATEEVENTTYPE {
    /// Creates an immediate MIDI event config synchronized with `events.len()`.
    pub fn from_bytes(port_index: OMX_U32, events: Vec<OMX_U8>) -> VlcResult<Self> {
        let len = OMX_U32::try_from(events.len())
            .map_err(|_| VlcError::InvalidArg("MIDI event buffer exceeds u32".into()))?;
        Ok(Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: port_index,
            nMidiEventSize: len,
            nMidiEvents: events,
        })
    }
}

/// MIDI sound bank / program pair in a given channel (`OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Valid channel values range from `1..=16`.
    pub nChannel: OMX_U32,
    /// Valid program ID range is `1..=128`.
    pub nIDProgram: OMX_U16,
    /// Sound bank ID.
    pub nIDSoundBank: OMX_U16,
    /// User soundbank index.
    pub nUserSoundBankIndex: OMX_U32,
}

impl Default for OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE {
    fn default() -> Self {
        Self {
            nSize: 0,
            nVersion: OMX_VERSIONTYPE::default(),
            nPortIndex: 0,
            nChannel: 1,
            nIDProgram: 1,
            nIDSoundBank: 0,
            nUserSoundBankIndex: 0,
        }
    }
}

impl OMX_AUDIO_CONFIG_MIDISOUNDBANKPROGRAMTYPE {
    /// Validates MIDI channel (`1..=16`) and program ID (`1..=128`).
    pub fn validate(&self) -> VlcResult<()> {
        if !(1..=16).contains(&self.nChannel) {
            return Err(VlcError::InvalidArg(format!(
                "MIDI channel {} out of range 1..=16",
                self.nChannel
            )));
        }
        if !(1..=128).contains(&self.nIDProgram) {
            return Err(VlcError::InvalidArg(format!(
                "MIDI program ID {} out of range 1..=128",
                self.nIDProgram
            )));
        }
        Ok(())
    }
}

/// MIDI control (`OMX_AUDIO_CONFIG_MIDICONTROLTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MIDICONTROLTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Pitch transposition in semitones, stored as Q22.10 fixed-point (JSR-135).
    pub sPitchTransposition: OMX_BS32,
    /// Relative playback rate, stored as Q14.17 fixed-point (JSR-135).
    pub sPlayBackRate: OMX_BU32,
    /// Tempo in beats per minute (BPM), stored as Q22.10 fixed-point (JSR-135).
    pub sTempo: OMX_BU32,
    /// Maximum simultaneous polyphonic voices (0 = device default).
    pub nMaxPolyphony: OMX_U32,
    /// Number of times to repeat playback.
    pub nNumRepeat: OMX_U32,
    /// Time in milliseconds to stop automatically (0 if unused).
    pub nStopTime: OMX_U32,
    /// 16-bit mask for channel mute status.
    pub nChannelMuteMask: OMX_U16,
    /// 16-bit mask for channel solo status.
    pub nChannelSoloMask: OMX_U16,
    /// 32-bit mask for track mute status (tracks 0..=31).
    pub nTrack0031MuteMask: OMX_U32,
    /// 32-bit mask for track mute status (tracks 32..=63).
    pub nTrack3263MuteMask: OMX_U32,
    /// 32-bit mask for track solo status (tracks 0..=31).
    pub nTrack0031SoloMask: OMX_U32,
    /// 32-bit mask for track solo status (tracks 32..=63).
    pub nTrack3263SoloMask: OMX_U32,
}

impl OMX_AUDIO_CONFIG_MIDICONTROLTYPE {
    /// Converts a signed Q22.10 fixed-point value (e.g. pitch semitones) to `f64`.
    pub fn q22_10_signed_to_f64(raw: OMX_S32) -> f64 {
        raw as f64 / 1024.0
    }

    /// Converts an `f64` value into signed Q22.10 fixed-point.
    pub fn f64_to_q22_10_signed(val: f64) -> OMX_S32 {
        (val * 1024.0).round() as OMX_S32
    }

    /// Converts an unsigned Q22.10 fixed-point value (e.g. tempo BPM) to `f64`.
    pub fn q22_10_unsigned_to_f64(raw: OMX_U32) -> f64 {
        raw as f64 / 1024.0
    }

    /// Converts an `f64` value into unsigned Q22.10 fixed-point (clamped at 0).
    pub fn f64_to_q22_10_unsigned(val: f64) -> OMX_U32 {
        if val <= 0.0 {
            0
        } else {
            (val * 1024.0).round() as OMX_U32
        }
    }

    /// Converts an unsigned Q14.17 fixed-point playback rate to `f64`.
    pub fn q14_17_to_f64(raw: OMX_U32) -> f64 {
        raw as f64 / 131_072.0
    }

    /// Converts an `f64` playback rate into unsigned Q14.17 fixed-point.
    pub fn f64_to_q14_17(val: f64) -> OMX_U32 {
        if val <= 0.0 {
            0
        } else {
            (val * 131_072.0).round() as OMX_U32
        }
    }

    /// Returns whether MIDI track `track` (`0..=63`) is muted.
    pub const fn is_track_muted(&self, track: u8) -> bool {
        if track < 32 {
            (self.nTrack0031MuteMask & (1u32 << track)) != 0
        } else if track < 64 {
            (self.nTrack3263MuteMask & (1u32 << (track - 32))) != 0
        } else {
            false
        }
    }

    /// Returns whether MIDI track `track` (`0..=63`) is soloed.
    pub const fn is_track_soloed(&self, track: u8) -> bool {
        if track < 32 {
            (self.nTrack0031SoloMask & (1u32 << track)) != 0
        } else if track < 64 {
            (self.nTrack3263SoloMask & (1u32 << (track - 32))) != 0
        } else {
            false
        }
    }
}

/// MIDI playback states (`OMX_AUDIO_MIDIPLAYBACKSTATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_MIDIPLAYBACKSTATETYPE {
    /// Unknown state or state does not map to other defined states.
    #[default]
    OMX_AUDIO_MIDIPlayBackStateUnknown = 0,
    /// No MIDI resource is currently open; engine is processing MIDI events.
    OMX_AUDIO_MIDIPlayBackStateClosedEngaged = 1,
    /// A MIDI resource is open and is being primed.
    OMX_AUDIO_MIDIPlayBackStateParsing = 2,
    /// A MIDI resource is open and primed but not playing.
    OMX_AUDIO_MIDIPlayBackStateOpenEngaged = 3,
    /// A MIDI resource is open and currently playing.
    OMX_AUDIO_MIDIPlayBackStatePlaying = 4,
    /// Best-effort playback due to SP-MIDI/DLS resource constraints.
    OMX_AUDIO_MIDIPlayBackStatePlayingPartially = 5,
    /// No audible MIDI content currently due to resource / SP-MIDI constraints.
    OMX_AUDIO_MIDIPlayBackStatePlayingSilently = 6,
    OMX_AUDIO_MIDIPlayBackStateKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_MIDIPlayBackStateVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_MIDIPlayBackStateMax = 0x7FFF_FFFF,
}

impl OMX_AUDIO_MIDIPLAYBACKSTATETYPE {
    /// Returns `true` if the MIDI engine is in any active playing state.
    pub const fn is_playing(self) -> bool {
        matches!(
            self,
            Self::OMX_AUDIO_MIDIPlayBackStatePlaying
                | Self::OMX_AUDIO_MIDIPlayBackStatePlayingPartially
                | Self::OMX_AUDIO_MIDIPlayBackStatePlayingSilently
        )
    }

    /// Validates documented OpenMAX IL MIDI state transitions.
    /// Per spec, transitioning to `OpenEngaged` is only valid from a playing state
    /// (when reaching end-of-media or stop time) or from `Parsing`.
    pub const fn can_transition_to(self, next: Self) -> bool {
        if self as u32 == next as u32 {
            return true;
        }
        match next {
            Self::OMX_AUDIO_MIDIPlayBackStateOpenEngaged => {
                self.is_playing() || matches!(self, Self::OMX_AUDIO_MIDIPlayBackStateParsing)
            }
            Self::OMX_AUDIO_MIDIPlayBackStateParsing => matches!(
                self,
                Self::OMX_AUDIO_MIDIPlayBackStateUnknown
                    | Self::OMX_AUDIO_MIDIPlayBackStateClosedEngaged
            ),
            Self::OMX_AUDIO_MIDIPlayBackStatePlaying
            | Self::OMX_AUDIO_MIDIPlayBackStatePlayingPartially
            | Self::OMX_AUDIO_MIDIPlayBackStatePlayingSilently => {
                matches!(
                    self,
                    Self::OMX_AUDIO_MIDIPlayBackStateOpenEngaged
                        | Self::OMX_AUDIO_MIDIPlayBackStateParsing
                ) || self.is_playing()
            }
            Self::OMX_AUDIO_MIDIPlayBackStateClosedEngaged => true,
            _ => false,
        }
    }
}

impl TryFrom<u32> for OMX_AUDIO_MIDIPLAYBACKSTATETYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateUnknown),
            1 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateClosedEngaged),
            2 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateParsing),
            3 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateOpenEngaged),
            4 => Ok(Self::OMX_AUDIO_MIDIPlayBackStatePlaying),
            5 => Ok(Self::OMX_AUDIO_MIDIPlayBackStatePlayingPartially),
            6 => Ok(Self::OMX_AUDIO_MIDIPlayBackStatePlayingSilently),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_MIDIPlayBackStateVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_MIDIPlayBackStateMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_MIDIPLAYBACKSTATETYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// MIDI status (`OMX_AUDIO_CONFIG_MIDISTATUSTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MIDISTATUSTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Number of MIDI tracks in the file (read-only).
    pub nNumTracks: OMX_U16,
    /// Length of the currently open MIDI resource in milliseconds (read-only).
    pub nDuration: OMX_U32,
    /// Current position of the MIDI resource being played in milliseconds.
    pub nPosition: OMX_U32,
    /// Whether a Vibra track exists.
    pub bVibra: OMX_BOOL,
    /// Total number of MIDI Meta Events in the currently open resource.
    pub nNumMetaEvents: OMX_U32,
    /// Number of active voices in the currently playing MIDI resource.
    pub nNumActiveVoices: OMX_U32,
    /// MIDI playback state enumeration (read-only).
    pub eMIDIPlayBackState: OMX_AUDIO_MIDIPLAYBACKSTATETYPE,
}

/// MIDI Meta Event structure, one per Meta Event (`OMX_AUDIO_CONFIG_MIDIMETAEVENTTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MIDIMETAEVENTTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Index of Meta Event.
    pub nIndex: OMX_U32,
    /// Meta Event Type, 7-bit (`0..=127`).
    pub nMetaEventType: OMX_U8,
    /// Size of the Meta Event in bytes.
    pub nMetaEventSize: OMX_U32,
    /// Track number for the meta event.
    pub nTrack: OMX_U32,
    /// Position of the meta-event in milliseconds.
    pub nPosition: OMX_U32,
}

/// MIDI Meta Event Data structure, one per Meta Event (`OMX_AUDIO_CONFIG_MIDIMETAEVENTDATATYPE`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MIDIMETAEVENTDATATYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Index of Meta Event.
    pub nIndex: OMX_U32,
    /// Size of the Meta Event in bytes.
    pub nMetaEventSize: OMX_U32,
    /// Meta event payload bytes.
    pub nData: Vec<OMX_U8>,
}

/// Preserves upstream header typedef spelling `OMX_AUDIO_CONFIG__MIDIMETAEVENTDATATYPE`.
pub type OMX_AUDIO_CONFIG__MIDIMETAEVENTDATATYPE = OMX_AUDIO_CONFIG_MIDIMETAEVENTDATATYPE;

// ---------------------------------------------------------------------------
// Volume, Balance, Mute, and Audio Effects
// ---------------------------------------------------------------------------

/// Converts millibels (`mB = 1/100 dB`, voltage scale where `-600 mB` halves voltage)
/// into a linear amplitude gain factor.
pub fn millibels_to_linear_gain(mb: OMX_S32) -> f64 {
    10.0_f64.powf(mb as f64 / 2000.0)
}

/// Converts a positive linear amplitude gain factor into millibels (`mB = 1/100 dB`).
pub fn linear_gain_to_millibels(gain: f64) -> Option<OMX_S32> {
    if gain <= 0.0 || !gain.is_finite() {
        return None;
    }
    Some((2000.0 * gain.log10()).round() as OMX_S32)
}

/// Audio Volume adjustment for a port (`OMX_AUDIO_CONFIG_VOLUMETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_VOLUMETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// `OMX_TRUE` for linear `0..=100` scale, `OMX_FALSE` for logarithmic millibel (mB) scale.
    pub bLinear: OMX_BOOL,
    /// Volume setting in linear (`0..=100`) or millibels (`mB`).
    pub sVolume: OMX_BS32,
}

impl OMX_AUDIO_CONFIG_VOLUMETYPE {
    /// Validates the volume setting against `sVolume` bounds (and `0..=100` when linear).
    pub fn validate(&self) -> VlcResult<()> {
        if self.bLinear.as_bool() && !(0..=100).contains(&self.sVolume.nValue) {
            return Err(VlcError::InvalidArg(format!(
                "linear volume {} out of 0..=100 range",
                self.sVolume.nValue
            )));
        }
        if !self.sVolume.is_valid() {
            return Err(VlcError::InvalidArg(format!(
                "volume {} outside bounds {}..={}",
                self.sVolume.nValue, self.sVolume.nMin, self.sVolume.nMax
            )));
        }
        Ok(())
    }

    /// Returns the normalized linear amplitude gain (`0.0..=1.0` for linear `0..=100`,
    /// or `10^(mB/2000)` for logarithmic millibel mode).
    pub fn linear_gain(&self) -> f64 {
        if self.bLinear.as_bool() {
            (self.sVolume.nValue.clamp(0, 100) as f64) / 100.0
        } else {
            millibels_to_linear_gain(self.sVolume.nValue)
        }
    }
}

/// Audio Volume adjustment for a channel (`OMX_AUDIO_CONFIG_CHANNELVOLUMETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_CHANNELVOLUMETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Channel to select from `0` to `N - 1`, or `OMX_ALL` for all channels.
    pub nChannel: OMX_U32,
    /// `OMX_TRUE` for linear `0..=100`, `OMX_FALSE` for logarithmic millibels (mB).
    pub bLinear: OMX_BOOL,
    /// Channel volume setting.
    pub sVolume: OMX_BS32,
    /// `OMX_TRUE` if `nChannel` refers to a MIDI channel, `OMX_FALSE` otherwise.
    pub bIsMIDI: OMX_BOOL,
}

/// Audio balance setting (`OMX_AUDIO_CONFIG_BALANCETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_BALANCETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Balance setting (`-100..=100`, where `-100` is all left and `100` is all right).
    pub nBalance: OMX_S32,
}

impl OMX_AUDIO_CONFIG_BALANCETYPE {
    /// Validates that `nBalance` is within `-100..=100`.
    pub fn validate(&self) -> VlcResult<()> {
        if !(-100..=100).contains(&self.nBalance) {
            return Err(VlcError::InvalidArg(format!(
                "balance {} out of -100..=100 range",
                self.nBalance
            )));
        }
        Ok(())
    }
}

/// Audio Port mute (`OMX_AUDIO_CONFIG_MUTETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_MUTETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Mute setting for this port.
    pub bMute: OMX_BOOL,
}

/// Audio Channel mute (`OMX_AUDIO_CONFIG_CHANNELMUTETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_CHANNELMUTETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Channel to select from `0` to `N - 1`, or `OMX_ALL` for all channels.
    pub nChannel: OMX_U32,
    /// Mute setting for this channel.
    pub bMute: OMX_BOOL,
    /// `OMX_TRUE` if `nChannel` refers to a MIDI channel, `OMX_FALSE` otherwise.
    pub bIsMIDI: OMX_BOOL,
}

/// Enable / disable loudness control (`OMX_AUDIO_CONFIG_LOUDNESSTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_LOUDNESSTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bLoudness: OMX_BOOL,
}

/// Enable / disable bass control (`OMX_AUDIO_CONFIG_BASSTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_BASSTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Bass setting in `-100..=100` (`0` = no change).
    pub nBass: OMX_S32,
}

/// Enable / disable treble control (`OMX_AUDIO_CONFIG_TREBLETYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_TREBLETYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Treble setting in `-100..=100` (`0` = no change).
    pub nTreble: OMX_S32,
}

/// Equalizer configuration (`OMX_AUDIO_CONFIG_EQUALIZERTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_EQUALIZERTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Band number (`0..=N-1`).
    pub sBandIndex: OMX_BU32,
    /// Center frequency in Hz (read-only).
    pub sCenterFreq: OMX_BU32,
    /// Band level in millibels.
    pub sBandLevel: OMX_BS32,
}

/// Stereo widening mode type (`OMX_AUDIO_STEREOWIDENINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_STEREOWIDENINGTYPE {
    /// Stereo widening for headphones.
    #[default]
    OMX_AUDIO_StereoWideningHeadphones = 0,
    /// Stereo widening for closely spaced loudspeakers.
    OMX_AUDIO_StereoWideningLoudspeakers = 1,
    OMX_AUDIO_StereoWideningKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_StereoWideningVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_StereoWideningMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_STEREOWIDENINGTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_StereoWideningHeadphones),
            1 => Ok(Self::OMX_AUDIO_StereoWideningLoudspeakers),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_StereoWideningKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_StereoWideningVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_StereoWideningMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_STEREOWIDENINGTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Stereo widening configuration (`OMX_AUDIO_CONFIG_STEREOWIDENINGTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_STEREOWIDENINGTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Stereo widening algorithm type.
    pub eWideningType: OMX_AUDIO_STEREOWIDENINGTYPE,
    /// Stereo widening setting (`0..=100`).
    pub nStereoWidening: OMX_U32,
}

/// Chorus effect configuration (`OMX_AUDIO_CONFIG_CHORUSTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_CHORUSTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Average delay in milliseconds.
    pub sDelay: OMX_BU32,
    /// Rate of modulation in millihertz.
    pub sModulationRate: OMX_BU32,
    /// Depth of modulation as a percentage of delay (`0..=100`).
    pub nModulationDepth: OMX_U32,
    /// Feedback from chorus output to input in percentage.
    pub nFeedback: OMX_BU32,
}

/// Reverberation effect configuration (`OMX_AUDIO_CONFIG_REVERBERATIONTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_REVERBERATIONTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    pub bEnable: OMX_BOOL,
    /// Intensity level for the whole room effect in millibels.
    pub sRoomLevel: OMX_BS32,
    /// Attenuation at high frequencies relative to low frequencies in millibels.
    pub sRoomHighFreqLevel: OMX_BS32,
    /// Intensity level of early reflections (relative to room value) in millibels.
    pub sReflectionsLevel: OMX_BS32,
    /// Delay time of the first reflection relative to the direct path, in milliseconds.
    pub sReflectionsDelay: OMX_BU32,
    /// Intensity level of late reverberation relative to room level, in millibels.
    pub sReverbLevel: OMX_BS32,
    /// Time delay from the first early reflection to late reverberation, in milliseconds.
    pub sReverbDelay: OMX_BU32,
    /// Late reverberation decay time at low frequencies, in milliseconds.
    pub sDecayTime: OMX_BU32,
    /// Ratio of high-frequency decay time relative to low-frequency decay time in percent.
    pub nDecayHighFreqRatio: OMX_BU32,
    /// Modal density in the late reverberation decay, in percent (`0..=100`).
    pub nDensity: OMX_U32,
    /// Echo density in the late reverberation decay, in percent (`0..=100`).
    pub nDiffusion: OMX_U32,
    /// Reference high frequency in Hertz.
    pub sReferenceHighFreq: OMX_BU32,
}

/// Possible settings for Echo Cancellation (`OMX_AUDIO_ECHOCANTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum OMX_AUDIO_ECHOCANTYPE {
    /// Echo Cancellation is disabled.
    #[default]
    OMX_AUDIO_EchoCanOff = 0,
    /// Echo Cancellation normal operation (plastics and face).
    OMX_AUDIO_EchoCanNormal = 1,
    /// Echo Cancellation optimized for Hands Free operation.
    OMX_AUDIO_EchoCanHFree = 2,
    /// Echo Cancellation optimized for Car Kit (longer echo).
    OMX_AUDIO_EchoCanCarKit = 3,
    OMX_AUDIO_EchoCanKhronosExtensions = 0x6F00_0000,
    OMX_AUDIO_EchoCanVendorStartUnused = 0x7F00_0000,
    OMX_AUDIO_EchoCanMax = 0x7FFF_FFFF,
}

impl TryFrom<u32> for OMX_AUDIO_ECHOCANTYPE {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::OMX_AUDIO_EchoCanOff),
            1 => Ok(Self::OMX_AUDIO_EchoCanNormal),
            2 => Ok(Self::OMX_AUDIO_EchoCanHFree),
            3 => Ok(Self::OMX_AUDIO_EchoCanCarKit),
            0x6F00_0000 => Ok(Self::OMX_AUDIO_EchoCanKhronosExtensions),
            0x7F00_0000 => Ok(Self::OMX_AUDIO_EchoCanVendorStartUnused),
            0x7FFF_FFFF => Ok(Self::OMX_AUDIO_EchoCanMax),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid OMX_AUDIO_ECHOCANTYPE: 0x{value:08x}"
            ))),
        }
    }
}

/// Enable / disable echo cancellation (`OMX_AUDIO_CONFIG_ECHOCANCELATIONTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_ECHOCANCELATIONTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Echo cancellation settings.
    pub eEchoCancelation: OMX_AUDIO_ECHOCANTYPE,
}

/// Enable / disable noise reduction (`OMX_AUDIO_CONFIG_NOISEREDUCTIONTYPE`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct OMX_AUDIO_CONFIG_NOISEREDUCTIONTYPE {
    pub nSize: OMX_U32,
    pub nVersion: OMX_VERSIONTYPE,
    pub nPortIndex: OMX_U32,
    /// Enable/disable for noise reduction.
    pub bNoiseReduction: OMX_BOOL,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coding_discriminants_and_fourcc_round_trip() {
        assert_eq!(OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingUnused as u32, 0);
        assert_eq!(OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingAAC as u32, 21);
        assert_eq!(OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingMIDI as u32, 27);
        assert_eq!(
            OMX_AUDIO_CODINGTYPE::try_from(22).unwrap(),
            OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingMP3
        );
        assert!(OMX_AUDIO_CODINGTYPE::try_from(999).is_err());

        let aac_fourcc = OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingAAC
            .to_vlc_fourcc()
            .unwrap();
        assert_eq!(
            OMX_AUDIO_CODINGTYPE::from_vlc_fourcc(aac_fourcc),
            OMX_AUDIO_CODINGTYPE::OMX_AUDIO_CodingAAC
        );
    }

    #[test]
    fn pcm_payload_and_duration_calculations() {
        let pcm = OMX_AUDIO_PARAM_PCMMODETYPE {
            nChannels: 2,
            nBitPerSample: 16,
            nSamplingRate: 48_000,
            ..Default::default()
        };
        assert!(pcm.validate().is_ok());
        // 48000 * 2 ch * 2 bytes/sample * 5 ms / 1000 = 960 bytes
        assert_eq!(pcm.min_payload_bytes(), Some(960));
        // 48000 samples at 48 kHz = 1 second = 1_000_000 ticks
        assert_eq!(pcm.samples_duration_ticks(48_000), Some(CLOCK_FREQ));

        let bad = OMX_AUDIO_PARAM_PCMMODETYPE {
            nChannels: 0,
            nBitPerSample: 16,
            nSamplingRate: 48_000,
            ..Default::default()
        };
        assert!(bad.validate().is_err());
        assert_eq!(bad.min_payload_bytes(), None);
    }

    #[test]
    fn amr_g723_g726_bitrates_and_aac_profiles() {
        assert_eq!(
            OMX_AUDIO_AMRBANDMODETYPE::OMX_AUDIO_AMRBandModeNB7.bitrate_bps(),
            Some(12_200)
        );
        assert_eq!(
            OMX_AUDIO_AMRBANDMODETYPE::OMX_AUDIO_AMRBandModeWB8.bitrate_bps(),
            Some(23_850)
        );
        assert!(OMX_AUDIO_AMRBANDMODETYPE::OMX_AUDIO_AMRBandModeWB0.is_wideband());
        assert!(!OMX_AUDIO_AMRBANDMODETYPE::OMX_AUDIO_AMRBandModeNB0.is_wideband());

        assert_eq!(
            OMX_AUDIO_G723RATE::OMX_AUDIO_G723ModeLow.bitrate_bps(),
            Some(5_300)
        );
        assert_eq!(
            OMX_AUDIO_G726MODE::OMX_AUDIO_G726Mode32.bitrate_bps(),
            Some(32_000)
        );
        assert_eq!(
            OMX_AUDIO_AACPROFILETYPE::OMX_AUDIO_AACObjectHE.default_frame_length(),
            Some(2048)
        );
    }

    #[test]
    fn midi_fixed_point_tracks_and_state_machine() {
        let q_pitch = OMX_AUDIO_CONFIG_MIDICONTROLTYPE::f64_to_q22_10_signed(-2.5);
        assert!((OMX_AUDIO_CONFIG_MIDICONTROLTYPE::q22_10_signed_to_f64(q_pitch) - (-2.5)).abs() < 1e-6);

        let q_rate = OMX_AUDIO_CONFIG_MIDICONTROLTYPE::f64_to_q14_17(1.25);
        assert!((OMX_AUDIO_CONFIG_MIDICONTROLTYPE::q14_17_to_f64(q_rate) - 1.25).abs() < 1e-6);

        let ctrl = OMX_AUDIO_CONFIG_MIDICONTROLTYPE {
            nTrack0031MuteMask: 1 << 3,
            nTrack3263SoloMask: 1 << 5,
            ..Default::default()
        };
        assert!(ctrl.is_track_muted(3));
        assert!(!ctrl.is_track_muted(4));
        assert!(ctrl.is_track_soloed(37));

        assert!(
            OMX_AUDIO_MIDIPLAYBACKSTATETYPE::OMX_AUDIO_MIDIPlayBackStatePlaying
                .can_transition_to(OMX_AUDIO_MIDIPLAYBACKSTATETYPE::OMX_AUDIO_MIDIPlayBackStateOpenEngaged)
        );
        assert!(
            !OMX_AUDIO_MIDIPLAYBACKSTATETYPE::OMX_AUDIO_MIDIPlayBackStateClosedEngaged
                .can_transition_to(OMX_AUDIO_MIDIPLAYBACKSTATETYPE::OMX_AUDIO_MIDIPlayBackStateOpenEngaged)
        );
    }

    #[test]
    fn volume_millibels_and_balance_validation() {
        let gain = millibels_to_linear_gain(-600);
        assert!((gain - 0.5011872336).abs() < 1e-6);
        assert_eq!(linear_gain_to_millibels(1.0), Some(0));

        let vol = OMX_AUDIO_CONFIG_VOLUMETYPE {
            bLinear: OMX_BOOL::OMX_TRUE,
            sVolume: OMX_BS32::new(75, 0, 100),
            ..Default::default()
        };
        assert!(vol.validate().is_ok());
        assert!((vol.linear_gain() - 0.75).abs() < 1e-9);

        let bal = OMX_AUDIO_CONFIG_BALANCETYPE {
            nBalance: -150,
            ..Default::default()
        };
        assert!(bal.validate().is_err());
    }
}
