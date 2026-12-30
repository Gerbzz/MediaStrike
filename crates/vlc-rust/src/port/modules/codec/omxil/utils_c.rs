//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/utils.c`.
//!
//! Upstream provenance:
//! - Source: `modules/codec/omxil/utils.c` (and paired definitions from
//!   `modules/codec/omxil/omxil_utils.h`, `modules/codec/omxil/qcom.c`,
//!   and OpenMAX IL 1.1.2 headers).
//! - Copyright (C) 2010 VLC authors and VideoLAN (Gildas Bazin <gbazin@videolan.org>).
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Provides OpenMAX IL event queue helpers, YUV/QCOM picture copy utilities,
//! codec/component blacklists and quirk detection, OMX state/command/event/error
//! string formatters, VLC FourCC <-> OMX codec/chroma/role/profile mappings,
//! audio parameter configuration/retrieval, and component port diagnostics.

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// OpenMAX IL Version & Core Constants
// ============================================================================

pub const OMX_VERSION_MAJOR: u8 = 1;
pub const OMX_VERSION_MINOR: u8 = 1;
pub const OMX_VERSION_REV: u8 = 1;
pub const OMX_VERSION_STEP: u8 = 0;

pub const OMX_ALL: u32 = 0xFFFF_FFFF;
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;

pub const OMX_AUDIO_MAXCHANNELS: usize = 16;
pub const OMX_AUDIO_AACTOOL_ALL: u32 = 0x7FFF_FFFF;
pub const OMX_AUDIO_AACER_ALL: u32 = 0x7FFF_FFFF;

// Vendor-specific color formats & indices (`omxil_utils.h`)
pub const OMX_QCOM_COLOR_FORMAT_YVU420_SEMI_PLANAR: u32 = 0x7FA3_0C00;
pub const OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR: u32 = 0x7F00_0100;
pub const QOMX_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_64X32_TILE_2M8KA: u32 = 0x7FA3_0C03;
pub const OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_32M: u32 = 0x7FA3_0C04;
pub const OMX_INDEX_VENDOR_SET_YUV420P_MODE: u32 = 0x7F00_0003;

// Quirk bitflags (`omxil_utils.h`)
pub const OMXCODEC_NO_QUIRKS: i32 = 0;
pub const OMXCODEC_QUIRKS_NEED_CSD: i32 = 0x1;
pub const OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING: i32 = 0x2;
pub const OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED: i32 = 0x4;
pub const OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS: i32 = 0x8;

// Profile constants (`h264_nal.h`, `hevc_nal.h`, `mpegvideo.h`)
pub const PROFILE_H264_BASELINE: i32 = 66;
pub const PROFILE_H264_MAIN: i32 = 77;
pub const PROFILE_H264_EXTENDED: i32 = 88;
pub const PROFILE_H264_HIGH: i32 = 100;
pub const PROFILE_H264_HIGH_10: i32 = 110;
pub const PROFILE_H264_HIGH_422: i32 = 122;
pub const PROFILE_H264_HIGH_444: i32 = 144;

pub const VLC_HEVC_PROFILE_MAIN: i32 = 1;
pub const VLC_HEVC_PROFILE_MAIN_10: i32 = 2;

pub const PROFILE_MPEG2_HIGH: i32 = 1;
pub const PROFILE_MPEG2_SPATIALLY_SCALABLE: i32 = 2;
pub const PROFILE_MPEG2_SNR_SCALABLE: i32 = 3;
pub const PROFILE_MPEG2_MAIN: i32 = 4;
pub const PROFILE_MPEG2_SIMPLE: i32 = 5;
pub const PROFILE_MPEG2_422: i32 = 0x80 + 2;

// ============================================================================
// VLC FourCC Constants (`include/vlc_fourcc.h`)
// ============================================================================

pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_RV10: VlcFourcc = VlcFourcc::from_bytes(*b"RV10");
pub const VLC_CODEC_RV20: VlcFourcc = VlcFourcc::from_bytes(*b"RV20");
pub const VLC_CODEC_RV30: VlcFourcc = VlcFourcc::from_bytes(*b"RV30");
pub const VLC_CODEC_RV40: VlcFourcc = VlcFourcc::from_bytes(*b"RV40");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");

pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");

/// Normalizes common FourCC aliases to canonical VLC codec FourCCs (`vlc_fourcc_GetCodec`).
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    match cat {
        EsCategory::Video => match &fourcc.to_bytes() {
            b"H264" | b"avc1" | b"AVC1" | b"x264" | b"X264" => VLC_CODEC_H264,
            b"HEVC" | b"hvc1" | b"hev1" | b"H265" | b"h265" => VLC_CODEC_HEVC,
            b"MP4V" | b"XVID" | b"xvid" | b"DX50" | b"DIVX" | b"FMP4" => VLC_CODEC_MP4V,
            b"mp1v" | b"mp2v" | b"MPEG" | b"mpg1" | b"mpg2" => VLC_CODEC_MPGV,
            b"H263" | b"s263" => VLC_CODEC_H263,
            b"WVC1" | b"wvc1" | b"vc-1" => VLC_CODEC_VC1,
            b"mjpg" | b"JPEG" | b"jpeg" => VLC_CODEC_MJPG,
            b"IYUV" | b"iyuv" | b"YU12" => VLC_CODEC_I420,
            b"YUNV" | b"V422" => VLC_CODEC_YUYV,
            b"HDYC" | b"UYNV" | b"Y422" => VLC_CODEC_UYVY,
            _ => fourcc,
        },
        EsCategory::Audio => match &fourcc.to_bytes() {
            b"AAC " | b"aac " | b"MP4A" => VLC_CODEC_MP4A,
            b"MP3 " | b".mp3" | b"mpga" => VLC_CODEC_MP3,
            b"SAMR" => VLC_CODEC_AMR_NB,
            b"SAWB" => VLC_CODEC_AMR_WB,
            b"VORB" => VLC_CODEC_VORBIS,
            _ => fourcc,
        },
        _ => fourcc,
    }
}

/// Returns a human-readable description for known VLC FourCC codes (`vlc_fourcc_GetDescription`).
pub fn vlc_fourcc_get_description(cat: EsCategory, fourcc: VlcFourcc) -> &'static str {
    let canonical = vlc_fourcc_get_codec(cat, fourcc);
    if canonical == VLC_CODEC_MPGV {
        "MPEG-1/2 Video"
    } else if canonical == VLC_CODEC_MP4V {
        "MPEG-4 Video"
    } else if canonical == VLC_CODEC_HEVC {
        "MPEG-H Part2/HEVC (H.265)"
    } else if canonical == VLC_CODEC_H264 {
        "H264 - MPEG-4 AVC (part 10)"
    } else if canonical == VLC_CODEC_H263 {
        "H263"
    } else if canonical == VLC_CODEC_WMV1 {
        "Windows Media Video 7"
    } else if canonical == VLC_CODEC_WMV2 {
        "Windows Media Video 8"
    } else if canonical == VLC_CODEC_WMV3 {
        "Windows Media Video 9"
    } else if canonical == VLC_CODEC_VC1 {
        "Windows Media Video VC1"
    } else if canonical == VLC_CODEC_MJPG {
        "Motion JPEG Video"
    } else if canonical == VLC_CODEC_RV10 {
        "RealVideo 1.0"
    } else if canonical == VLC_CODEC_RV20 {
        "RealVideo 2.0"
    } else if canonical == VLC_CODEC_RV30 {
        "RealVideo 3.0"
    } else if canonical == VLC_CODEC_RV40 {
        "RealVideo 4.0"
    } else if canonical == VLC_CODEC_VP8 {
        "Google/On2's VP8 Video"
    } else if canonical == VLC_CODEC_VP9 {
        "Google/On2's VP9 Video"
    } else if canonical == VLC_CODEC_I420 {
        "Planar 4:2:0 YUV"
    } else if canonical == VLC_CODEC_NV12 {
        "Planar 4:2:0 YUV full-plane UV"
    } else if canonical == VLC_CODEC_NV21 {
        "Planar 4:2:0 YUV full-plane VU"
    } else if canonical == VLC_CODEC_YUYV {
        "Packed YUV 4:2:2, Y:U:Y:V"
    } else if canonical == VLC_CODEC_YVYU {
        "Packed YUV 4:2:2, Y:V:Y:U"
    } else if canonical == VLC_CODEC_UYVY {
        "Packed YUV 4:2:2, U:Y:V:Y"
    } else if canonical == VLC_CODEC_VYUY {
        "Packed YUV 4:2:2, V:Y:U:Y"
    } else if canonical == VLC_CODEC_AMR_NB {
        "AMR narrow band"
    } else if canonical == VLC_CODEC_AMR_WB {
        "AMR wide band"
    } else if canonical == VLC_CODEC_MP4A {
        "MPEG AAC Audio"
    } else if canonical == VLC_CODEC_S16L {
        "PCM S16 LE"
    } else if canonical == VLC_CODEC_S16B {
        "PCM S16 BE"
    } else if canonical == VLC_CODEC_MP3 {
        "MPEG Audio layer 1/2/3"
    } else if canonical == VLC_CODEC_VORBIS {
        "Vorbis Audio"
    } else {
        ""
    }
}

// ============================================================================
// OpenMAX IL Core Enums & Structs
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(C)]
pub struct OmxVersion {
    pub version_major: u8,
    pub version_minor: u8,
    pub revision: u8,
    pub step: u8,
}

impl OmxVersion {
    pub const fn current() -> Self {
        Self {
            version_major: OMX_VERSION_MAJOR,
            version_minor: OMX_VERSION_MINOR,
            revision: OMX_VERSION_REV,
            step: OMX_VERSION_STEP,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxState {
    Invalid = 0,
    Loaded = 1,
    Idle = 2,
    Executing = 3,
    Pause = 4,
    WaitForResources = 5,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxCommand {
    StateSet = 0,
    Flush = 1,
    PortDisable = 2,
    PortEnable = 3,
    MarkBuffer = 4,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxEventType {
    CmdComplete = 0,
    Error = 1,
    Mark = 2,
    PortSettingsChanged = 3,
    BufferFlag = 4,
    ResourcesAcquired = 5,
    ComponentResumed = 6,
    DynamicResourcesAvailable = 7,
    PortFormatDetected = 8,
    KhronosExtensions = 0x6F00_0000,
    VendorStartUnused = 0x7F00_0000,
    Max = 0x7FFF_FFFF,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxError {
    None = 0,
    InsufficientResources = 0x8000_1000,
    Undefined = 0x8000_1001,
    InvalidComponentName = 0x8000_1002,
    ComponentNotFound = 0x8000_1003,
    InvalidComponent = 0x8000_1004,
    BadParameter = 0x8000_1005,
    NotImplemented = 0x8000_1006,
    Underflow = 0x8000_1007,
    Overflow = 0x8000_1008,
    Hardware = 0x8000_1009,
    InvalidState = 0x8000_100A,
    StreamCorrupt = 0x8000_100B,
    PortsNotCompatible = 0x8000_100C,
    ResourcesLost = 0x8000_100D,
    NoMore = 0x8000_100E,
    VersionMismatch = 0x8000_100F,
    NotReady = 0x8000_1010,
    Timeout = 0x8000_1011,
    SameState = 0x8000_1012,
    ResourcesPreempted = 0x8000_1013,
    PortUnresponsiveDuringAllocation = 0x8000_1014,
    PortUnresponsiveDuringDeallocation = 0x8000_1015,
    PortUnresponsiveDuringStop = 0x8000_1016,
    IncorrectStateTransition = 0x8000_1017,
    IncorrectStateOperation = 0x8000_1018,
    UnsupportedSetting = 0x8000_1019,
    UnsupportedIndex = 0x8000_101A,
    BadPortIndex = 0x8000_101B,
    PortUnpopulated = 0x8000_101C,
    ComponentSuspended = 0x8000_101D,
    DynamicResourcesUnavailable = 0x8000_101E,
    MbErrorsInFrame = 0x8000_101F,
    FormatNotDetected = 0x8000_1020,
    ContentPipeOpenFailed = 0x8000_1021,
    ContentPipeCreationFailed = 0x8000_1022,
    SeperateTablesUsed = 0x8000_1023,
    TunnelingUnsupported = 0x8000_1024,
    KhronosExtensions = 0x8F00_0000,
    VendorStartUnused = 0x9000_0000,
    Max = 0x7FFF_FFFF,
}

impl OmxError {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::None),
            0x8000_1000 => Some(Self::InsufficientResources),
            0x8000_1001 => Some(Self::Undefined),
            0x8000_1002 => Some(Self::InvalidComponentName),
            0x8000_1003 => Some(Self::ComponentNotFound),
            0x8000_1004 => Some(Self::InvalidComponent),
            0x8000_1005 => Some(Self::BadParameter),
            0x8000_1006 => Some(Self::NotImplemented),
            0x8000_1007 => Some(Self::Underflow),
            0x8000_1008 => Some(Self::Overflow),
            0x8000_1009 => Some(Self::Hardware),
            0x8000_100A => Some(Self::InvalidState),
            0x8000_100B => Some(Self::StreamCorrupt),
            0x8000_100C => Some(Self::PortsNotCompatible),
            0x8000_100D => Some(Self::ResourcesLost),
            0x8000_100E => Some(Self::NoMore),
            0x8000_100F => Some(Self::VersionMismatch),
            0x8000_1010 => Some(Self::NotReady),
            0x8000_1011 => Some(Self::Timeout),
            0x8000_1012 => Some(Self::SameState),
            0x8000_1013 => Some(Self::ResourcesPreempted),
            0x8000_1014 => Some(Self::PortUnresponsiveDuringAllocation),
            0x8000_1015 => Some(Self::PortUnresponsiveDuringDeallocation),
            0x8000_1016 => Some(Self::PortUnresponsiveDuringStop),
            0x8000_1017 => Some(Self::IncorrectStateTransition),
            0x8000_1018 => Some(Self::IncorrectStateOperation),
            0x8000_1019 => Some(Self::UnsupportedSetting),
            0x8000_101A => Some(Self::UnsupportedIndex),
            0x8000_101B => Some(Self::BadPortIndex),
            0x8000_101C => Some(Self::PortUnpopulated),
            0x8000_101D => Some(Self::ComponentSuspended),
            0x8000_101E => Some(Self::DynamicResourcesUnavailable),
            0x8000_101F => Some(Self::MbErrorsInFrame),
            0x8000_1020 => Some(Self::FormatNotDetected),
            0x8000_1021 => Some(Self::ContentPipeOpenFailed),
            0x8000_1022 => Some(Self::ContentPipeCreationFailed),
            0x8000_1023 => Some(Self::SeperateTablesUsed),
            0x8000_1024 => Some(Self::TunnelingUnsupported),
            0x8F00_0000 => Some(Self::KhronosExtensions),
            0x9000_0000 => Some(Self::VendorStartUnused),
            0x7FFF_FFFF => Some(Self::Max),
            _ => None,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum OmxIndex {
    ParamAudioInit = 0x0100_0002,
    ParamImageInit = 0x0100_0003,
    ParamVideoInit = 0x0100_0004,
    ParamOtherInit = 0x0100_0005,
    ParamNumAvailableStreams = 0x0100_0006,
    ParamPortDefinition = 0x0200_0001,
    ParamAudioPortFormat = 0x0400_0001,
    ParamAudioPcm = 0x0400_0002,
    ParamAudioAac = 0x0400_0003,
    ParamAudioRa = 0x0400_0004,
    ParamAudioMp3 = 0x0400_0005,
    ParamAudioAdpcm = 0x0400_0006,
    ParamAudioG723 = 0x0400_0007,
    ParamAudioG729 = 0x0400_0008,
    ParamAudioAmr = 0x0400_0009,
    ParamAudioWma = 0x0400_000A,
    ParamAudioSbc = 0x0400_000B,
    ParamAudioG726 = 0x0400_000F,
    ParamAudioVorbis = 0x0400_001B,
    ConfigCommonOutputCrop = 0x0700_000F,
    VendorSetYUV420pMode = 0x7F00_0003,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxVideoCoding {
    #[default]
    Unused = 0,
    AutoDetect = 1,
    Mpeg2 = 2,
    H263 = 3,
    Mpeg4 = 4,
    Wmv = 5,
    Rv = 6,
    Avc = 7,
    Mjpeg = 8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioCoding {
    #[default]
    Unused = 0,
    AutoDetect = 1,
    Pcm = 2,
    Adpcm = 3,
    Amr = 4,
    G711 = 17,
    G723 = 18,
    G726 = 19,
    G729 = 20,
    Aac = 21,
    Mp3 = 22,
    Sbc = 23,
    Vorbis = 24,
    Wma = 25,
    Ra = 26,
    Midi = 27,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxColorFormat {
    #[default]
    Unused = 0,
    YUV420Planar = 19,
    YUV420PackedPlanar = 20,
    YUV420SemiPlanar = 21,
    YCbYCr = 25,
    YCrYCb = 26,
    CbYCrY = 27,
    CrYCbY = 28,
    YUV420PackedSemiPlanar = 39,
    QcomYvu420SemiPlanar = OMX_QCOM_COLOR_FORMAT_YVU420_SEMI_PLANAR,
    TiYuv420PackedSemiPlanar = OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR,
    QcomYuv420PackedSemiPlanar64x32Tile2m8ka =
        QOMX_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_64X32_TILE_2M8KA,
    QcomYuv420PackedSemiPlanar32m = OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_32M,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxDir {
    #[default]
    Input = 0,
    Output = 1,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxPortDomain {
    #[default]
    Audio = 0,
    Video = 1,
    Image = 2,
    Other = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxEndian {
    Big = 0,
    #[default]
    Little = 1,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxNumericalData {
    #[default]
    Signed = 0,
    Unsigned = 1,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioPcmMode {
    #[default]
    Linear = 0,
    ALaw = 1,
    MuLaw = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioChannel {
    #[default]
    None = 0,
    LF = 1,
    RF = 2,
    CF = 3,
    LS = 4,
    RS = 5,
    LFE = 6,
    CS = 7,
    LR = 8,
    RR = 9,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioChannelMode {
    #[default]
    Stereo = 0,
    JointStereo = 1,
    Dual = 2,
    Mono = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioMp3StreamFormat {
    #[default]
    Mp1Layer3 = 0,
    Mp2Layer3 = 1,
    Mp2_5Layer3 = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioAacStreamFormat {
    Mp2Adts = 0,
    Mp4Adts = 1,
    Mp4Loas = 2,
    Mp4Latm = 3,
    Adif = 4,
    #[default]
    Mp4Ff = 5,
    Raw = 6,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioAacProfile {
    Null = 0,
    Main = 1,
    #[default]
    LC = 2,
    Ssr = 3,
    Ltp = 4,
    He = 5,
    Scalable = 6,
    ErLc = 17,
    Ld = 23,
    HePs = 29,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioAmrBandMode {
    #[default]
    Unused = 0,
    NB0 = 1,
    NB1 = 2,
    NB2 = 3,
    NB3 = 4,
    NB4 = 5,
    NB5 = 6,
    NB6 = 7,
    NB7 = 8,
    WB0 = 9,
    WB1 = 10,
    WB2 = 11,
    WB3 = 12,
    WB4 = 13,
    WB5 = 14,
    WB6 = 15,
    WB7 = 16,
    WB8 = 17,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioAmrDtxMode {
    #[default]
    Off = 0,
    OnVad1 = 1,
    OnVad2 = 2,
    OnAuto = 3,
    AsEfr = 4,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioAmrFrameFormat {
    Conformance = 0,
    If1 = 1,
    If2 = 2,
    #[default]
    Fsf = 3,
    RtpPayload = 4,
    Itu = 5,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioG723Rate {
    #[default]
    Unused = 0,
    Low = 1,
    High = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioG726Mode {
    #[default]
    Unused = 0,
    Mode16 = 1,
    Mode24 = 2,
    Mode32 = 3,
    Mode40 = 4,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioG729Type {
    #[default]
    G729 = 0,
    G729A = 1,
    G729B = 2,
    G729AB = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioWmaFormat {
    #[default]
    Unused = 0,
    Wma7 = 1,
    Wma8 = 2,
    Wma9 = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioWmaProfile {
    #[default]
    Unused = 0,
    L1 = 1,
    L2 = 2,
    L3 = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioRaFormat {
    #[default]
    Unused = 0,
    Ra8 = 1,
    Ra9 = 2,
    Ra10Aac = 3,
    Ra10Codec = 4,
    Ra10Lossless = 5,
    Ra10Multichannel = 6,
    Ra10Voice = 7,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum OmxAudioSbcAllocMethod {
    #[default]
    Loudness = 0,
    Snr = 1,
}

// Video profile constants (`OMX_VIDEO_AVCPROFILETYPE`, HEVC, `OMX_VIDEO_MPEG2PROFILETYPE`)
pub const OMX_VIDEO_AVC_PROFILE_BASELINE: i32 = 0x01;
pub const OMX_VIDEO_AVC_PROFILE_MAIN: i32 = 0x02;
pub const OMX_VIDEO_AVC_PROFILE_EXTENDED: i32 = 0x04;
pub const OMX_VIDEO_AVC_PROFILE_HIGH: i32 = 0x08;
pub const OMX_VIDEO_AVC_PROFILE_HIGH10: i32 = 0x10;
pub const OMX_VIDEO_AVC_PROFILE_HIGH422: i32 = 0x20;
pub const OMX_VIDEO_AVC_PROFILE_HIGH444: i32 = 0x40;

pub const OMX_VIDEO_HEVC_PROFILE_MAIN: i32 = 0x1;
pub const OMX_VIDEO_HEVC_PROFILE_MAIN10: i32 = 0x2;
pub const OMX_VIDEO_HEVC_PROFILE_MAIN10_HDR10: i32 = 0x1000;

pub const OMX_VIDEO_MPEG2_PROFILE_SIMPLE: i32 = 0;
pub const OMX_VIDEO_MPEG2_PROFILE_MAIN: i32 = 1;
pub const OMX_VIDEO_MPEG2_PROFILE_422: i32 = 2;
pub const OMX_VIDEO_MPEG2_PROFILE_SNR: i32 = 3;
pub const OMX_VIDEO_MPEG2_PROFILE_SPATIAL: i32 = 4;
pub const OMX_VIDEO_MPEG2_PROFILE_HIGH: i32 = 5;

// ============================================================================
// Events Utility Functions (`OmxEventQueue`)
// ============================================================================

/// Payload carried by an `OmxEvent`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxEventData {
    None,
    Text(String),
    Opaque(usize),
}

impl Default for OmxEventData {
    fn default() -> Self {
        Self::None
    }
}

/// Queued OpenMAX IL callback event (`OmxEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OmxEvent {
    pub event: OmxEventType,
    pub data_1: u32,
    pub data_2: u32,
    pub event_data: OmxEventData,
}

/// Thread-safe FIFO queue of OpenMAX IL events (`OmxEventQueue`).
#[derive(Debug, Default)]
pub struct OmxEventQueue {
    events: Mutex<VecDeque<OmxEvent>>,
    cond: Condvar,
}

impl OmxEventQueue {
    pub fn new() -> Self {
        Self {
            events: Mutex::new(VecDeque::new()),
            cond: Condvar::new(),
        }
    }

    pub fn push(&self, ev: OmxEvent) -> OmxError {
        let Ok(mut guard) = self.events.lock() else {
            return OmxError::Undefined;
        };
        guard.push_back(ev);
        self.cond.notify_one();
        OmxError::None
    }

    pub fn pop_wait(&self, timeout: Duration) -> Result<OmxEvent, OmxError> {
        let deadline = Instant::now() + timeout;
        let Ok(mut guard) = self.events.lock() else {
            return Err(OmxError::Undefined);
        };
        while guard.is_empty() {
            let now = Instant::now();
            if now >= deadline {
                return Err(OmxError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (next_guard, wait_res) = match self.cond.wait_timeout(guard, remaining) {
                Ok(pair) => pair,
                Err(_) => return Err(OmxError::Undefined),
            };
            guard = next_guard;
            if wait_res.timed_out() && guard.is_empty() {
                return Err(OmxError::Timeout);
            }
        }
        guard.pop_front().ok_or(OmxError::Timeout)
    }

    pub fn len(&self) -> usize {
        self.events.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Initializes an `OmxEventQueue` (`InitOmxEventQueue`).
pub fn init_omx_event_queue() -> OmxEventQueue {
    OmxEventQueue::new()
}

/// Deinitializes an `OmxEventQueue` (`DeinitOmxEventQueue`).
pub fn deinit_omx_event_queue(queue: &OmxEventQueue) {
    if let Ok(mut guard) = queue.events.lock() {
        guard.clear();
    }
}

/// Posts an OMX event to the queue (`PostOmxEvent`).
pub fn post_omx_event(
    queue: &OmxEventQueue,
    event: OmxEventType,
    data_1: u32,
    data_2: u32,
    event_data: OmxEventData,
) -> OmxError {
    queue.push(OmxEvent {
        event,
        data_1,
        data_2,
        event_data,
    })
}

/// Waits up to 1 second for the next OMX event (`WaitForOmxEvent`).
pub fn wait_for_omx_event(queue: &OmxEventQueue) -> Result<OmxEvent, OmxError> {
    wait_for_omx_event_timeout(queue, Duration::from_secs(1))
}

/// Waits up to `timeout` for the next OMX event.
pub fn wait_for_omx_event_timeout(
    queue: &OmxEventQueue,
    timeout: Duration,
) -> Result<OmxEvent, OmxError> {
    queue.pop_wait(timeout)
}

/// Waits up to 1 second for a specific `OmxEventType`, discarding earlier non-matching events
/// (`WaitForSpecificOmxEvent`).
pub fn wait_for_specific_omx_event(
    queue: &OmxEventQueue,
    specific_event: OmxEventType,
) -> Result<OmxEvent, OmxError> {
    wait_for_specific_omx_event_timeout(queue, specific_event, Duration::from_secs(1))
}

/// Waits up to `timeout` for a specific `OmxEventType`.
pub fn wait_for_specific_omx_event_timeout(
    queue: &OmxEventQueue,
    specific_event: OmxEventType,
    timeout: Duration,
) -> Result<OmxEvent, OmxError> {
    let before = Instant::now();
    loop {
        let elapsed = before.elapsed();
        if elapsed > timeout {
            return Err(OmxError::Timeout);
        }
        let ev = wait_for_omx_event_timeout(queue, timeout.saturating_sub(elapsed))?;
        if ev.event == specific_event {
            return Ok(ev);
        }
        if before.elapsed() > timeout {
            return Err(OmxError::Timeout);
        }
    }
}

/// Formats an OMX event log line matching `PrintOmxEvent`.
pub fn format_omx_event(
    event: OmxEventType,
    data_1: u32,
    data_2: u32,
    event_data: &OmxEventData,
) -> String {
    match event {
        OmxEventType::CmdComplete => {
            if data_1 == OmxCommand::StateSet as u32 {
                let state = match data_2 {
                    0 => Some(OmxState::Invalid),
                    1 => Some(OmxState::Loaded),
                    2 => Some(OmxState::Idle),
                    3 => Some(OmxState::Executing),
                    4 => Some(OmxState::Pause),
                    5 => Some(OmxState::WaitForResources),
                    0x6F00_0000 => Some(OmxState::KhronosExtensions),
                    0x7F00_0000 => Some(OmxState::VendorStartUnused),
                    0x7FFF_FFFF => Some(OmxState::Max),
                    _ => None,
                };
                let state_str = state.map(state_to_string).unwrap_or("OMX_State unknown");
                format!(
                    "OmxEventHandler ({}, {}, {})",
                    event_to_string(event),
                    command_to_string_u32(data_1),
                    state_str
                )
            } else {
                format!(
                    "OmxEventHandler ({}, {}, {})",
                    event_to_string(event),
                    command_to_string_u32(data_1),
                    data_2
                )
            }
        }
        OmxEventType::Error => {
            let err_str = OmxError::from_u32(data_1)
                .map(error_to_string)
                .unwrap_or("OMX_Error unknown");
            let text = match event_data {
                OmxEventData::Text(s) => s.as_str(),
                OmxEventData::None => "(null)",
                OmxEventData::Opaque(_) => "(ptr)",
            };
            format!(
                "OmxEventHandler ({}, {}, {}, {})",
                event_to_string(event),
                err_str,
                data_2,
                text
            )
        }
        _ => format!(
            "OmxEventHandler ({}, {}, {})",
            event_to_string(event),
            data_1,
            data_2
        ),
    }
}

fn command_to_string_u32(cmd: u32) -> &'static str {
    match cmd {
        0 => command_to_string(OmxCommand::StateSet),
        1 => command_to_string(OmxCommand::Flush),
        2 => command_to_string(OmxCommand::PortDisable),
        3 => command_to_string(OmxCommand::PortEnable),
        4 => command_to_string(OmxCommand::MarkBuffer),
        0x6F00_0000 => command_to_string(OmxCommand::KhronosExtensions),
        0x7F00_0000 => command_to_string(OmxCommand::VendorStartUnused),
        _ => "OMX_Command unknown",
    }
}

// ============================================================================
// Picture & Buffer Utility Functions
// ============================================================================

/// Video plane buffer (`plane_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

/// Decoded/raw video picture (`picture_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub planes: Vec<PicturePlane>,
}

/// OpenMAX IL buffer header (`OMX_BUFFERHEADERTYPE`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OmxBufferHeader {
    pub buffer: Vec<u8>,
    pub alloc_len: u32,
    pub filled_len: u32,
    pub offset: u32,
    pub time_stamp: VlcTick,
    pub flags: u32,
    pub output_port_index: u32,
    pub input_port_index: u32,
}

/// Copies pixel lines from `src` slice with `src_pitch` into `dst` plane (`plane_CopyPixels`).
pub fn plane_copy_pixels(
    dst: &mut PicturePlane,
    src: &[u8],
    src_offset: usize,
    src_pitch: usize,
) {
    let copy_width = dst.visible_pitch.min(dst.pitch).min(src_pitch);
    for line in 0..dst.visible_lines {
        let s_start = match src_offset.checked_add(line * src_pitch) {
            Some(v) => v,
            None => break,
        };
        let d_start = line * dst.pitch;
        if s_start >= src.len() || d_start >= dst.pixels.len() {
            break;
        }
        let avail_src = src.len() - s_start;
        let avail_dst = dst.pixels.len() - d_start;
        let n = copy_width.min(avail_src).min(avail_dst);
        if n > 0 {
            dst.pixels[d_start..d_start + n].copy_from_slice(&src[s_start..s_start + n]);
        }
    }
}

const QCOM_TILE_WIDTH: usize = 64;
const QCOM_TILE_HEIGHT: usize = 32;
const QCOM_TILE_SIZE: usize = QCOM_TILE_WIDTH * QCOM_TILE_HEIGHT;
const QCOM_TILE_GROUP_SIZE: usize = 4 * QCOM_TILE_SIZE;

fn qcom_tile_pos(x: usize, y: usize, w: usize, h: usize) -> usize {
    let mut flim = x + (y & !1) * w;
    if (y & 1) != 0 {
        flim += (x & !3) + 2;
    } else if (h & 1) == 0 || y != (h - 1) {
        flim += (x + 2) & !3;
    }
    flim
}

/// Converts Qualcomm 64x32 tiled NV12 (`QOMX_COLOR_FormatYUV420PackedSemiPlanar64x32Tile2m8ka`)
/// into planar/semi-planar `Picture` (`qcom_convert` from `qcom.c`).
pub fn qcom_convert(src: &[u8], pic: &mut Picture) {
    if pic.width == 0 || pic.height < 2 || pic.planes.len() < 2 {
        return;
    }
    let width = pic.width;
    let pitch = pic.planes[0].pitch;
    let mut height = pic.height;
    if pitch == 0 {
        return;
    }

    let tile_w = (width - 1) / QCOM_TILE_WIDTH + 1;
    let tile_w_align = (tile_w + 1) & !1;
    let tile_h_luma = (height - 1) / QCOM_TILE_HEIGHT + 1;
    let tile_h_chroma = (height / 2 - 1) / QCOM_TILE_HEIGHT + 1;

    let mut luma_size = tile_w_align * tile_h_luma * QCOM_TILE_SIZE;
    if (luma_size % QCOM_TILE_GROUP_SIZE) != 0 {
        luma_size = (((luma_size - 1) / QCOM_TILE_GROUP_SIZE) + 1) * QCOM_TILE_GROUP_SIZE;
    }

    let (plane_y_slice, plane_uv_slice) = pic.planes.split_at_mut(1);
    let plane_y = &mut plane_y_slice[0];
    let plane_uv = &mut plane_uv_slice[0];

    for y in 0..tile_h_luma {
        let mut row_width = width;
        for x in 0..tile_w {
            let mut src_luma_off = qcom_tile_pos(x, y, tile_w_align, tile_h_luma) * QCOM_TILE_SIZE;
            let mut src_chroma_off =
                luma_size + qcom_tile_pos(x, y / 2, tile_w_align, tile_h_chroma) * QCOM_TILE_SIZE;
            if (y & 1) != 0 {
                src_chroma_off += QCOM_TILE_SIZE / 2;
            }

            let tile_width = row_width.min(QCOM_TILE_WIDTH);
            let tile_height = height.min(QCOM_TILE_HEIGHT);

            let mut luma_idx = y * QCOM_TILE_HEIGHT * pitch + x * QCOM_TILE_WIDTH;
            let mut chroma_idx = (luma_idx / pitch) * (pitch / 2) + (luma_idx % pitch);

            let pairs = tile_height / 2;
            for _ in 0..pairs {
                if src_luma_off + tile_width <= src.len()
                    && luma_idx + tile_width <= plane_y.pixels.len()
                {
                    plane_y.pixels[luma_idx..luma_idx + tile_width]
                        .copy_from_slice(&src[src_luma_off..src_luma_off + tile_width]);
                }
                src_luma_off += QCOM_TILE_WIDTH;
                luma_idx += pitch;

                if src_luma_off + tile_width <= src.len()
                    && luma_idx + tile_width <= plane_y.pixels.len()
                {
                    plane_y.pixels[luma_idx..luma_idx + tile_width]
                        .copy_from_slice(&src[src_luma_off..src_luma_off + tile_width]);
                }
                src_luma_off += QCOM_TILE_WIDTH;
                luma_idx += pitch;

                if src_chroma_off + tile_width <= src.len()
                    && chroma_idx + tile_width <= plane_uv.pixels.len()
                {
                    plane_uv.pixels[chroma_idx..chroma_idx + tile_width]
                        .copy_from_slice(&src[src_chroma_off..src_chroma_off + tile_width]);
                }
                src_chroma_off += QCOM_TILE_WIDTH;
                chroma_idx += pitch;
            }
            row_width = row_width.saturating_sub(QCOM_TILE_WIDTH);
        }
        height = height.saturating_sub(QCOM_TILE_HEIGHT);
    }
}

/// Copies an OMX output buffer into a VLC `Picture` (`CopyOmxPicture`).
pub fn copy_omx_picture(
    color_format: u32,
    pic: &mut Picture,
    slice_height: usize,
    mut src_stride: usize,
    src: &[u8],
    chroma_div: usize,
) {
    if color_format == QOMX_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR_64X32_TILE_2M8KA {
        qcom_convert(src, pic);
        return;
    }

    let mut src_offset = 0usize;
    for (i_plane, plane) in pic.planes.iter_mut().enumerate() {
        if i_plane == 1 && chroma_div > 0 {
            src_stride /= chroma_div;
        }

        plane_copy_pixels(plane, src, src_offset, src_stride);

        src_offset = src_offset.saturating_add(src_stride.saturating_mul(plane.visible_lines));

        if i_plane == 0 && slice_height > plane.visible_lines {
            src_offset = src_offset
                .saturating_add(src_stride.saturating_mul(slice_height - plane.visible_lines));
        } else if i_plane > 0 && (slice_height / 2) > plane.visible_lines {
            src_offset = src_offset
                .saturating_add(src_stride.saturating_mul(slice_height / 2 - plane.visible_lines));
        }
    }
}

/// Copies a VLC `Picture` into an OMX input `OmxBufferHeader` (`CopyVlcPicture`).
pub fn copy_vlc_picture(
    out_frame_stride: usize,
    in_frame_stride_chroma_div: usize,
    header: &mut OmxBufferHeader,
    pic: &Picture,
) {
    let mut dst_stride = out_frame_stride;
    let mut dst_offset = header.offset as usize;

    for (i_plane, plane) in pic.planes.iter().enumerate() {
        if i_plane == 1 && in_frame_stride_chroma_div > 0 {
            dst_stride /= in_frame_stride_chroma_div;
        }

        let copy_width = plane.visible_pitch.min(plane.pitch).min(dst_stride);
        for line in 0..plane.visible_lines {
            let s_start = line * plane.pitch;
            let d_start = dst_offset + line * dst_stride;
            if s_start >= plane.pixels.len() || d_start >= header.buffer.len() {
                break;
            }
            let n = copy_width
                .min(plane.pixels.len() - s_start)
                .min(header.buffer.len() - d_start);
            if n > 0 {
                header.buffer[d_start..d_start + n]
                    .copy_from_slice(&plane.pixels[s_start..s_start + n]);
            }
        }

        dst_offset = dst_offset.saturating_add(dst_stride.saturating_mul(plane.visible_lines));
    }
}

// ============================================================================
// Codec Blacklist & Quirk Detection
// ============================================================================

const BLACKLISTED_PREFIXES: &[&str] = &[
    // ignore OpenCore software codecs
    "OMX.PV.",
    // The same sw codecs, renamed in ICS (perhaps also in honeycomb)
    "OMX.google.",
    // Seen on HTC One V - returns buffers filled with 0 bytes
    "OMX.ARICENT.",
    // Use VC1 decoder for WMV3 for now
    "OMX.SEC.WMV.Decoder",
    // Insane latency on Samsung Galaxy S III
    "OMX.SEC.MP3.Decoder",
    // black screen
    "OMX.MTK.VIDEO.DECODER.VC1",
    // Not working or crashing (Samsung)
    "OMX.SEC.vp8.dec",
];

const BLACKLISTED_SUFFIXES: &[&str] = &[
    // Codecs with DRM that don't output plain YUV data
    ".secure",
    // Samsung sw decoders
    ".sw.dec",
];

/// Returns `true` if the OpenMAX component name is blacklisted (`OMXCodec_IsBlacklisted`).
pub fn omx_codec_is_blacklisted(name: &str) -> bool {
    for &prefix in BLACKLISTED_PREFIXES {
        let cmp_len = prefix.len().min(name.len());
        if name.as_bytes()[..cmp_len] == prefix.as_bytes()[..cmp_len] {
            return true;
        }
    }

    for &suffix in BLACKLISTED_SUFFIXES {
        if name.len() > suffix.len() && name.ends_with(suffix) {
            return true;
        }
    }

    false
}

struct Str2Quirks {
    name: &'static str,
    quirks: i32,
}

const QUIRKS_PREFIX: &[Str2Quirks] = &[
    Str2Quirks {
        name: "OMX.MTK.VIDEO.DECODER.MPEG4",
        quirks: OMXCODEC_QUIRKS_NEED_CSD,
    },
    Str2Quirks {
        name: "OMX.Marvell",
        quirks: OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS,
    },
    Str2Quirks {
        name: "OMX.SEC.avc.dec",
        quirks: OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING,
    },
    Str2Quirks {
        name: "OMX.SEC.avcdec",
        quirks: OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING,
    },
    Str2Quirks {
        name: "OMX.SEC.MPEG4.Decoder",
        quirks: OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING,
    },
    Str2Quirks {
        name: "OMX.SEC.mpeg4.dec",
        quirks: OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING,
    },
    Str2Quirks {
        name: "OMX.SEC.vc1.dec",
        quirks: OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING,
    },
    Str2Quirks {
        name: "OMX.amlogic.avc.decoder.awesome",
        quirks: OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED,
    },
];

const QUIRKS_SUFFIX: &[Str2Quirks] = &[];

/// Computes OMX codec quirk bitmask for the ES category, codec FourCC, and component name
/// (`OMXCodec_GetQuirks`).
pub fn omx_codec_get_quirks(cat: EsCategory, codec: VlcFourcc, name: &str) -> i32 {
    let mut quirks = OMXCODEC_NO_QUIRKS;

    if cat == EsCategory::Video {
        if codec == VLC_CODEC_H264 || codec == VLC_CODEC_VC1 {
            quirks |= OMXCODEC_QUIRKS_NEED_CSD;
        }
    } else if cat == EsCategory::Audio
        && (codec == VLC_CODEC_VORBIS || codec == VLC_CODEC_MP4A)
    {
        quirks |= OMXCODEC_QUIRKS_NEED_CSD;
    }

    for entry in QUIRKS_PREFIX {
        let cmp_len = entry.name.len().min(name.len());
        if name.as_bytes()[..cmp_len] == entry.name.as_bytes()[..cmp_len] {
            quirks |= entry.quirks;
        }
    }

    for entry in QUIRKS_SUFFIX {
        if name.len() > entry.name.len() && name.ends_with(entry.name) {
            quirks |= entry.quirks;
        }
    }

    quirks
}

// ============================================================================
// Logging Utility String Functions
// ============================================================================

/// Returns string name of an `OmxState` (`StateToString`).
pub const fn state_to_string(state: OmxState) -> &'static str {
    match state {
        OmxState::Invalid => "OMX_StateInvalid",
        OmxState::Loaded => "OMX_StateLoaded",
        OmxState::Idle => "OMX_StateIdle",
        OmxState::Executing => "OMX_StateExecuting",
        OmxState::Pause => "OMX_StatePause",
        OmxState::WaitForResources => "OMX_StateWaitForResources",
        OmxState::KhronosExtensions => "OMX_StateKhronosExtensions",
        OmxState::VendorStartUnused => "OMX_StateVendorStartUnused",
        OmxState::Max => "OMX_State unknown",
    }
}

/// Returns string name of an `OmxCommand` (`CommandToString`).
pub const fn command_to_string(command: OmxCommand) -> &'static str {
    match command {
        OmxCommand::StateSet => "OMX_CommandStateSet",
        OmxCommand::Flush => "OMX_CommandFlush",
        OmxCommand::PortDisable => "OMX_CommandPortDisable",
        OmxCommand::PortEnable => "OMX_CommandPortEnable",
        OmxCommand::MarkBuffer => "OMX_CommandMarkBuffer",
        OmxCommand::KhronosExtensions => "OMX_CommandKhronosExtensions",
        OmxCommand::VendorStartUnused => "OMX_CommandVendorStartUnused",
        OmxCommand::Max => "OMX_Command unknown",
    }
}

/// Returns string name of an `OmxEventType` (`EventToString`).
pub const fn event_to_string(event: OmxEventType) -> &'static str {
    match event {
        OmxEventType::CmdComplete => "OMX_EventCmdComplete",
        OmxEventType::Error => "OMX_EventError",
        OmxEventType::Mark => "OMX_EventMark",
        OmxEventType::PortSettingsChanged => "OMX_EventPortSettingsChanged",
        OmxEventType::BufferFlag => "OMX_EventBufferFlag",
        OmxEventType::ResourcesAcquired => "OMX_EventResourcesAcquired",
        OmxEventType::ComponentResumed => "OMX_EventComponentResumed",
        OmxEventType::DynamicResourcesAvailable => "OMX_EventDynamicResourcesAvailable",
        OmxEventType::PortFormatDetected => "OMX_EventPortFormatDetected",
        OmxEventType::KhronosExtensions => "OMX_EventKhronosExtensions",
        OmxEventType::VendorStartUnused => "OMX_EventVendorStartUnused",
        OmxEventType::Max => "OMX_Event unknown",
    }
}

/// Returns string name of an `OmxError` (`ErrorToString`).
pub const fn error_to_string(error: OmxError) -> &'static str {
    match error {
        OmxError::None => "OMX_ErrorNone",
        OmxError::InsufficientResources => "OMX_ErrorInsufficientResources",
        OmxError::Undefined => "OMX_ErrorUndefined",
        OmxError::InvalidComponentName => "OMX_ErrorInvalidComponentName",
        OmxError::ComponentNotFound => "OMX_ErrorComponentNotFound",
        OmxError::InvalidComponent => "OMX_ErrorInvalidComponent",
        OmxError::BadParameter => "OMX_ErrorBadParameter",
        OmxError::NotImplemented => "OMX_ErrorNotImplemented",
        OmxError::Underflow => "OMX_ErrorUnderflow",
        OmxError::Overflow => "OMX_ErrorOverflow",
        OmxError::Hardware => "OMX_ErrorHardware",
        OmxError::InvalidState => "OMX_ErrorInvalidState",
        OmxError::StreamCorrupt => "OMX_ErrorStreamCorrupt",
        OmxError::PortsNotCompatible => "OMX_ErrorPortsNotCompatible",
        OmxError::ResourcesLost => "OMX_ErrorResourcesLost",
        OmxError::NoMore => "OMX_ErrorNoMore",
        OmxError::VersionMismatch => "OMX_ErrorVersionMismatch",
        OmxError::NotReady => "OMX_ErrorNotReady",
        OmxError::Timeout => "OMX_ErrorTimeout",
        OmxError::SameState => "OMX_ErrorSameState",
        OmxError::ResourcesPreempted => "OMX_ErrorResourcesPreempted",
        OmxError::PortUnresponsiveDuringAllocation => "OMX_ErrorPortUnresponsiveDuringAllocation",
        OmxError::PortUnresponsiveDuringDeallocation => {
            "OMX_ErrorPortUnresponsiveDuringDeallocation"
        }
        OmxError::PortUnresponsiveDuringStop => "OMX_ErrorPortUnresponsiveDuringStop",
        OmxError::IncorrectStateTransition => "OMX_ErrorIncorrectStateTransition",
        OmxError::IncorrectStateOperation => "OMX_ErrorIncorrectStateOperation",
        OmxError::UnsupportedSetting => "OMX_ErrorUnsupportedSetting",
        OmxError::UnsupportedIndex => "OMX_ErrorUnsupportedIndex",
        OmxError::BadPortIndex => "OMX_ErrorBadPortIndex",
        OmxError::PortUnpopulated => "OMX_ErrorPortUnpopulated",
        OmxError::ComponentSuspended => "OMX_ErrorComponentSuspended",
        OmxError::DynamicResourcesUnavailable => "OMX_ErrorDynamicResourcesUnavailable",
        OmxError::MbErrorsInFrame => "OMX_ErrorMbErrorsInFrame",
        OmxError::FormatNotDetected => "OMX_ErrorFormatNotDetected",
        OmxError::ContentPipeOpenFailed => "OMX_ErrorContentPipeOpenFailed",
        OmxError::ContentPipeCreationFailed => "OMX_ErrorContentPipeCreationFailed",
        OmxError::SeperateTablesUsed => "OMX_ErrorSeperateTablesUsed",
        OmxError::TunnelingUnsupported => "OMX_ErrorTunnelingUnsupported",
        OmxError::KhronosExtensions => "OMX_ErrorKhronosExtensions",
        OmxError::VendorStartUnused => "OMX_ErrorVendorStartUnused",
        OmxError::Max => "OMX_Error unknown",
    }
}

// ============================================================================
// FourCC -> OMX ID Mapping Tables & Functions
// ============================================================================

/// Minimal elementary stream format descriptor (`es_format_t` fields used by omxil utils).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub level: i32,
}

/// Returns `true` if `es` carries VP8/VP9 alpha extradata (`es_format_HasVpxAlpha`).
pub const fn es_format_has_vpx_alpha(es: &EsFormat) -> bool {
    es.level != -1 && (es.level & 0x1000) == 0x1000
}

struct VideoFormatEntry {
    fourcc: VlcFourcc,
    codec: OmxVideoCoding,
    role: &'static str,
}

const VIDEO_FORMAT_TABLE: &[VideoFormatEntry] = &[
    VideoFormatEntry {
        fourcc: VLC_CODEC_MPGV,
        codec: OmxVideoCoding::Mpeg2,
        role: "video_decoder.mpeg2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MP4V,
        codec: OmxVideoCoding::Mpeg4,
        role: "video_decoder.mpeg4",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_HEVC,
        codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.hevc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H264,
        codec: OmxVideoCoding::Avc,
        role: "video_decoder.avc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H263,
        codec: OmxVideoCoding::H263,
        role: "video_decoder.h263",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV1,
        codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv1",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV2,
        codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV3,
        codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VC1,
        codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        codec: OmxVideoCoding::Mjpeg,
        role: "video_decoder.jpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        codec: OmxVideoCoding::Mjpeg,
        role: "video_decoder.mjpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV10,
        codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV20,
        codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV30,
        codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV40,
        codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VP8,
        codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.vp8",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VP9,
        codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.vp9",
    },
];

struct AudioFormatEntry {
    fourcc: VlcFourcc,
    codec: OmxAudioCoding,
    role: &'static str,
}

const AUDIO_FORMAT_TABLE: &[AudioFormatEntry] = &[
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_NB,
        codec: OmxAudioCoding::Amr,
        role: "audio_decoder.amrnb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_WB,
        codec: OmxAudioCoding::Amr,
        role: "audio_decoder.amrwb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP4A,
        codec: OmxAudioCoding::Aac,
        role: "audio_decoder.aac",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_S16N,
        codec: OmxAudioCoding::Pcm,
        role: "audio_decoder.pcm",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP3,
        codec: OmxAudioCoding::Mp3,
        role: "audio_decoder.mp3",
    },
];

const VIDEO_ENC_FORMAT_TABLE: &[VideoFormatEntry] = &[
    VideoFormatEntry {
        fourcc: VLC_CODEC_MPGV,
        codec: OmxVideoCoding::Mpeg2,
        role: "video_encoder.mpeg2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MP4V,
        codec: OmxVideoCoding::Mpeg4,
        role: "video_encoder.mpeg4",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H264,
        codec: OmxVideoCoding::Avc,
        role: "video_encoder.avc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H263,
        codec: OmxVideoCoding::H263,
        role: "video_encoder.h263",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV1,
        codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV2,
        codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV3,
        codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        codec: OmxVideoCoding::Mjpeg,
        role: "video_encoder.jpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV10,
        codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV20,
        codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV30,
        codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV40,
        codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
];

const AUDIO_ENC_FORMAT_TABLE: &[AudioFormatEntry] = &[
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_NB,
        codec: OmxAudioCoding::Amr,
        role: "audio_encoder.amrnb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_WB,
        codec: OmxAudioCoding::Amr,
        role: "audio_encoder.amrwb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP4A,
        codec: OmxAudioCoding::Aac,
        role: "audio_encoder.aac",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_S16N,
        codec: OmxAudioCoding::Pcm,
        role: "audio_encoder.pcm",
    },
];

struct ChromaFormatEntry {
    fourcc: VlcFourcc,
    codec: OmxColorFormat,
    size_mul: u32,
    line_mul: u32,
    line_chroma_div: u32,
}

const CHROMA_FORMAT_TABLE: &[ChromaFormatEntry] = &[
    ChromaFormatEntry {
        fourcc: VLC_CODEC_I420,
        codec: OmxColorFormat::YUV420Planar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 2,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_I420,
        codec: OmxColorFormat::YUV420PackedPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 2,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        codec: OmxColorFormat::YUV420SemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV21,
        codec: OmxColorFormat::QcomYvu420SemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        codec: OmxColorFormat::TiYuv420PackedSemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        codec: OmxColorFormat::QcomYuv420PackedSemiPlanar64x32Tile2m8ka,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        codec: OmxColorFormat::QcomYuv420PackedSemiPlanar32m,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_YUYV,
        codec: OmxColorFormat::YCbYCr,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_YVYU,
        codec: OmxColorFormat::YCrYCb,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_UYVY,
        codec: OmxColorFormat::CbYCrY,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_VYUY,
        codec: OmxColorFormat::CrYCbY,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
];

/// Maps a VLC video `EsFormat` to `OmxVideoCoding` (`GetOmxVideoFormat`).
pub fn get_omx_video_format(es: &EsFormat) -> OmxVideoCoding {
    if es.cat != EsCategory::Video {
        return OmxVideoCoding::Unused;
    }
    let fourcc = vlc_fourcc_get_codec(EsCategory::Video, es.codec);
    for entry in VIDEO_FORMAT_TABLE {
        if entry.fourcc == fourcc {
            if (es.codec == VLC_CODEC_VP8 || es.codec == VLC_CODEC_VP9)
                && es_format_has_vpx_alpha(es)
            {
                continue;
            }
            return entry.codec;
        }
    }
    OmxVideoCoding::Unused
}

/// Maps an `OmxVideoCoding` back to a VLC video FourCC (`GetVlcVideoFormat`).
pub fn get_vlc_video_format(omx_codec: OmxVideoCoding) -> VlcFourcc {
    for entry in VIDEO_FORMAT_TABLE {
        if entry.codec == omx_codec {
            return entry.fourcc;
        }
    }
    VlcFourcc(0)
}

fn get_omx_video_role(es: &EsFormat) -> Option<&'static str> {
    if es.cat != EsCategory::Video {
        return None;
    }
    let fourcc = vlc_fourcc_get_codec(EsCategory::Video, es.codec);
    for entry in VIDEO_FORMAT_TABLE {
        if entry.fourcc == fourcc {
            if (es.codec == VLC_CODEC_VP8 || es.codec == VLC_CODEC_VP9)
                && es.level != 0
                && es.level != -1
            {
                continue;
            }
            return Some(entry.role);
        }
    }
    None
}

fn get_omx_video_enc_role(fourcc: VlcFourcc) -> Option<&'static str> {
    let canonical = vlc_fourcc_get_codec(EsCategory::Video, fourcc);
    for entry in VIDEO_ENC_FORMAT_TABLE {
        if entry.fourcc == canonical {
            return Some(entry.role);
        }
    }
    None
}

/// Maps a VLC audio FourCC to `OmxAudioCoding` (`GetOmxAudioFormat`).
pub fn get_omx_audio_format(fourcc: VlcFourcc) -> OmxAudioCoding {
    let canonical = vlc_fourcc_get_codec(EsCategory::Audio, fourcc);
    for entry in AUDIO_FORMAT_TABLE {
        if entry.fourcc == canonical {
            return entry.codec;
        }
    }
    OmxAudioCoding::Unused
}

/// Maps an `OmxAudioCoding` back to a VLC audio FourCC (`OmxToVlcAudioFormat`).
pub fn omx_to_vlc_audio_format(omx_codec: OmxAudioCoding) -> VlcFourcc {
    for entry in AUDIO_FORMAT_TABLE {
        if entry.codec == omx_codec {
            return entry.fourcc;
        }
    }
    VlcFourcc(0)
}

fn get_omx_audio_role(fourcc: VlcFourcc) -> Option<&'static str> {
    let canonical = vlc_fourcc_get_codec(EsCategory::Audio, fourcc);
    for entry in AUDIO_FORMAT_TABLE {
        if entry.fourcc == canonical {
            return Some(entry.role);
        }
    }
    None
}

fn get_omx_audio_enc_role(fourcc: VlcFourcc) -> Option<&'static str> {
    let canonical = vlc_fourcc_get_codec(EsCategory::Audio, fourcc);
    for entry in AUDIO_ENC_FORMAT_TABLE {
        if entry.fourcc == canonical {
            return Some(entry.role);
        }
    }
    None
}

/// Returns the OpenMAX IL standard component role string (`GetOmxRole`).
pub fn get_omx_role(es: &EsFormat, enc: bool) -> Option<&'static str> {
    if enc {
        if es.cat == EsCategory::Video {
            get_omx_video_enc_role(es.codec)
        } else {
            get_omx_audio_enc_role(es.codec)
        }
    } else if es.cat == EsCategory::Video {
        get_omx_video_role(es)
    } else {
        get_omx_audio_role(es.codec)
    }
}

/// Maps a VLC chroma FourCC to `OmxColorFormat` (`GetOmxChromaFormat`).
pub fn get_omx_chroma_format(fourcc: VlcFourcc) -> OmxColorFormat {
    let canonical = vlc_fourcc_get_codec(EsCategory::Video, fourcc);
    for entry in CHROMA_FORMAT_TABLE {
        if entry.fourcc == canonical {
            return entry.codec;
        }
    }
    OmxColorFormat::Unused
}

/// Maps an `OmxColorFormat` to a VLC chroma FourCC (`GetVlcChromaFormat`).
pub fn get_vlc_chroma_format(omx_codec: OmxColorFormat) -> VlcFourcc {
    for entry in CHROMA_FORMAT_TABLE {
        if entry.codec == omx_codec {
            return entry.fourcc;
        }
    }
    VlcFourcc(0)
}

/// Macroblock-aligned chroma buffer geometry returned by `get_vlc_chroma_sizes`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaSizes {
    pub size: u32,
    pub pitch: u32,
    pub chroma_pitch_div: u32,
}

/// Computes macroblock-aligned frame buffer size, line pitch, and chroma pitch divisor
/// (`GetVlcChromaSizes`). Returns `None` if unknown chroma or arithmetic overflows.
pub fn get_vlc_chroma_sizes(fourcc: VlcFourcc, width: u32, height: u32) -> Option<ChromaSizes> {
    let canonical = vlc_fourcc_get_codec(EsCategory::Video, fourcc);
    let entry = CHROMA_FORMAT_TABLE.iter().find(|e| e.fourcc == canonical)?;
    if entry.codec == OmxColorFormat::Unused {
        return None;
    }

    let aligned_w = width.checked_add(15)? & !0xF;
    let aligned_h = height.checked_add(15)? & !0xF;

    let size = aligned_w
        .checked_mul(aligned_h)?
        .checked_mul(entry.size_mul)?
        / 2;
    let pitch = aligned_w.checked_mul(entry.line_mul)?;

    Some(ChromaSizes {
        size,
        pitch,
        chroma_pitch_div: entry.line_chroma_div,
    })
}

// ============================================================================
// Audio Format Parameter Structures & Accessors
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxParamU32 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub u32_val: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamPcm {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub num_data: OmxNumericalData,
    pub endian: OmxEndian,
    pub interleaved: bool,
    pub bit_per_sample: u32,
    pub sampling_rate: u32,
    pub pcm_mode: OmxAudioPcmMode,
    pub channel_mapping: [OmxAudioChannel; OMX_AUDIO_MAXCHANNELS],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamAdpcm {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub sample_rate: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamAmr {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub bit_rate: u32,
    pub amr_band_mode: OmxAudioAmrBandMode,
    pub amr_dtx_mode: OmxAudioAmrDtxMode,
    pub amr_frame_format: OmxAudioAmrFrameFormat,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamG723 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub dtx: bool,
    pub bit_rate: OmxAudioG723Rate,
    pub hi_pass_filter: bool,
    pub post_filter: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamG726 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub g726_mode: OmxAudioG726Mode,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamG729 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub dtx: bool,
    pub bit_type: OmxAudioG729Type,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamAac {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub sample_rate: u32,
    pub bit_rate: u32,
    pub audio_band_width: u32,
    pub frame_length: u32,
    pub aac_tools: u32,
    pub aac_er_tools: u32,
    pub aac_profile: OmxAudioAacProfile,
    pub aac_stream_format: OmxAudioAacStreamFormat,
    pub channel_mode: OmxAudioChannelMode,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamMp3 {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub bit_rate: u32,
    pub sample_rate: u32,
    pub audio_band_width: u32,
    pub channel_mode: OmxAudioChannelMode,
    pub format: OmxAudioMp3StreamFormat,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamSbc {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub bit_rate: u32,
    pub sample_rate: u32,
    pub blocks: u32,
    pub subbands: u32,
    pub bit_pool: u32,
    pub enable_bitrate: bool,
    pub channel_mode: OmxAudioChannelMode,
    pub sbc_alloc_type: OmxAudioSbcAllocMethod,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamVorbis {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub bit_rate: u32,
    pub min_bit_rate: u32,
    pub max_bit_rate: u32,
    pub sample_rate: u32,
    pub audio_band_width: u32,
    pub quality: i32,
    pub managed: bool,
    pub downmix: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamWma {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u16,
    pub bit_rate: u32,
    pub format: OmxAudioWmaFormat,
    pub profile: OmxAudioWmaProfile,
    pub sampling_rate: u32,
    pub block_align: u16,
    pub encode_options: u16,
    pub super_block_align: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct OmxAudioParamRa {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub channels: u32,
    pub sampling_rate: u32,
    pub bits_per_frame: u32,
    pub sample_per_frame: u32,
    pub coupling_quant_bits: u32,
    pub coupling_start_region: u32,
    pub num_regions: u32,
    pub format: OmxAudioRaFormat,
}

/// Safe tagged representation of `OmxFormatParam` union (`omxil_utils.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxFormatParam {
    Common(OmxParamU32),
    Pcm(OmxAudioParamPcm),
    Adpcm(OmxAudioParamAdpcm),
    Amr(OmxAudioParamAmr),
    G723(OmxAudioParamG723),
    G726(OmxAudioParamG726),
    G729(OmxAudioParamG729),
    Aac(OmxAudioParamAac),
    Mp3(OmxAudioParamMp3),
    Sbc(OmxAudioParamSbc),
    Vorbis(OmxAudioParamVorbis),
    Wma(OmxAudioParamWma),
    Ra(OmxAudioParamRa),
}

impl Default for OmxFormatParam {
    fn default() -> Self {
        Self::Common(OmxParamU32::default())
    }
}

struct AudioEncodingParamEntry {
    encoding: OmxAudioCoding,
    index: OmxIndex,
    size: usize,
}

fn audio_encoding_param_table() -> [AudioEncodingParamEntry; 13] {
    [
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Pcm,
            index: OmxIndex::ParamAudioPcm,
            size: std::mem::size_of::<OmxAudioParamPcm>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Adpcm,
            index: OmxIndex::ParamAudioAdpcm,
            size: std::mem::size_of::<OmxAudioParamAdpcm>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Amr,
            index: OmxIndex::ParamAudioAmr,
            size: std::mem::size_of::<OmxAudioParamAmr>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::G711,
            index: OmxIndex::ParamAudioPcm,
            size: std::mem::size_of::<OmxAudioParamPcm>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::G723,
            index: OmxIndex::ParamAudioG723,
            size: std::mem::size_of::<OmxAudioParamG723>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::G726,
            index: OmxIndex::ParamAudioG726,
            size: std::mem::size_of::<OmxAudioParamG726>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::G729,
            index: OmxIndex::ParamAudioG729,
            size: std::mem::size_of::<OmxAudioParamG729>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Aac,
            index: OmxIndex::ParamAudioAac,
            size: std::mem::size_of::<OmxAudioParamAac>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Mp3,
            index: OmxIndex::ParamAudioMp3,
            size: std::mem::size_of::<OmxAudioParamMp3>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Sbc,
            index: OmxIndex::ParamAudioSbc,
            size: std::mem::size_of::<OmxAudioParamSbc>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Vorbis,
            index: OmxIndex::ParamAudioVorbis,
            size: std::mem::size_of::<OmxAudioParamVorbis>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Wma,
            index: OmxIndex::ParamAudioWma,
            size: std::mem::size_of::<OmxAudioParamWma>(),
        },
        AudioEncodingParamEntry {
            encoding: OmxAudioCoding::Ra,
            index: OmxIndex::ParamAudioRa,
            size: std::mem::size_of::<OmxAudioParamRa>(),
        },
    ]
}

fn get_audio_param_format_index(encoding: OmxAudioCoding) -> Option<OmxIndex> {
    audio_encoding_param_table()
        .into_iter()
        .find(|e| e.encoding == encoding)
        .map(|e| e.index)
}

/// Returns the byte size of the OMX audio parameter structure for `index` (`GetAudioParamSize`).
pub fn get_audio_param_size(index: OmxIndex) -> usize {
    audio_encoding_param_table()
        .into_iter()
        .find(|e| e.index == index)
        .map(|e| e.size)
        .unwrap_or(0)
}

// ============================================================================
// Component Parameter/Config Interface & PrintOmx
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxPortParam {
    pub size: u32,
    pub version: OmxVersion,
    pub ports: u32,
    pub start_port_number: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxVideoPortDefinition {
    pub frame_width: u32,
    pub frame_height: u32,
    pub stride: i32,
    pub slice_height: u32,
    pub bitrate: u32,
    pub framerate_q16: u32,
    pub compression_format: OmxVideoCoding,
    pub color_format: OmxColorFormat,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxAudioPortDefinition {
    pub encoding: OmxAudioCoding,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OmxPortDefinition {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub dir: OmxDir,
    pub buffer_count_actual: u32,
    pub buffer_count_min: u32,
    pub buffer_size: u32,
    pub enabled: bool,
    pub populated: bool,
    pub domain: OmxPortDomain,
    pub video: OmxVideoPortDefinition,
    pub audio: OmxAudioPortDefinition,
    pub buffers_contiguous: bool,
    pub buffer_alignment: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OmxConfigRect {
    pub size: u32,
    pub version: OmxVersion,
    pub port_index: u32,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Typed parameter payload exchanged via `OmxComponent::get_parameter` / `set_parameter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxParameter {
    PortInit(OmxPortParam),
    PortDefinition(OmxPortDefinition),
    U32(OmxParamU32),
    Audio(OmxFormatParam),
}

/// Typed config payload exchanged via `OmxComponent::get_config`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum OmxConfig {
    Rect(OmxConfigRect),
}

/// Safe Rust trait abstracting an OpenMAX IL component handle (`OMX_HANDLETYPE`).
pub trait OmxComponent {
    fn set_parameter(&mut self, index: OmxIndex, param: &OmxFormatParam) -> OmxError;
    fn get_parameter(&mut self, index: OmxIndex, param: &mut OmxParameter) -> OmxError;
    fn get_config(&mut self, index: OmxIndex, config: &mut OmxConfig) -> OmxError;
}

/// Extracted audio parameters returned by `get_audio_parameters`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioParameters {
    pub channels: u8,
    pub samplerate: u32,
    pub bitrate: u32,
    pub bps: u32,
    pub blocksize: u32,
}

/// Configures OMX audio parameters for `port` and sends them to `handle` (`SetAudioParameters`).
#[allow(clippy::too_many_arguments)]
pub fn set_audio_parameters(
    handle: &mut dyn OmxComponent,
    param: &mut OmxFormatParam,
    port: u32,
    encoding: OmxAudioCoding,
    codec: VlcFourcc,
    channels: u8,
    samplerate: u32,
    bitrate: u32,
    bps: u32,
    blocksize: u32,
) -> OmxError {
    let version = OmxVersion::current();
    match encoding {
        OmxAudioCoding::Pcm | OmxAudioCoding::G711 => {
            let mut pcm = OmxAudioParamPcm {
                size: std::mem::size_of::<OmxAudioParamPcm>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                sampling_rate: samplerate,
                num_data: OmxNumericalData::Signed,
                pcm_mode: OmxAudioPcmMode::Linear,
                endian: OmxEndian::Little,
                interleaved: true,
                bit_per_sample: bps,
                channel_mapping: [OmxAudioChannel::None; OMX_AUDIO_MAXCHANNELS],
            };
            pcm.channel_mapping[0] = OmxAudioChannel::CF;
            if channels == 2 {
                pcm.channel_mapping[0] = OmxAudioChannel::LF;
                pcm.channel_mapping[1] = OmxAudioChannel::RF;
            }
            *param = OmxFormatParam::Pcm(pcm);
        }
        OmxAudioCoding::Adpcm => {
            *param = OmxFormatParam::Adpcm(OmxAudioParamAdpcm {
                size: std::mem::size_of::<OmxAudioParamAdpcm>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                sample_rate: samplerate,
                bits_per_sample: bps,
            });
        }
        OmxAudioCoding::Amr => {
            let band_mode = if codec == VLC_CODEC_AMR_WB {
                OmxAudioAmrBandMode::WB0
            } else {
                OmxAudioAmrBandMode::NB0
            };
            *param = OmxFormatParam::Amr(OmxAudioParamAmr {
                size: std::mem::size_of::<OmxAudioParamAmr>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                bit_rate: bitrate,
                amr_band_mode: band_mode,
                amr_dtx_mode: OmxAudioAmrDtxMode::Off,
                amr_frame_format: OmxAudioAmrFrameFormat::Fsf,
            });
        }
        OmxAudioCoding::G723 => {
            *param = OmxFormatParam::G723(OmxAudioParamG723 {
                size: std::mem::size_of::<OmxAudioParamG723>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                dtx: false,
                bit_rate: OmxAudioG723Rate::Unused,
                hi_pass_filter: true,
                post_filter: true,
            });
        }
        OmxAudioCoding::G726 => {
            *param = OmxFormatParam::G726(OmxAudioParamG726 {
                size: std::mem::size_of::<OmxAudioParamG726>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                g726_mode: OmxAudioG726Mode::Unused,
            });
        }
        OmxAudioCoding::G729 => {
            *param = OmxFormatParam::G729(OmxAudioParamG729 {
                size: std::mem::size_of::<OmxAudioParamG729>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                dtx: false,
                bit_type: OmxAudioG729Type::G729,
            });
        }
        OmxAudioCoding::Aac => {
            *param = OmxFormatParam::Aac(OmxAudioParamAac {
                size: std::mem::size_of::<OmxAudioParamAac>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                sample_rate: samplerate,
                bit_rate: bitrate,
                audio_band_width: 0,
                frame_length: 1024,
                aac_tools: OMX_AUDIO_AACTOOL_ALL,
                aac_er_tools: OMX_AUDIO_AACER_ALL,
                aac_profile: OmxAudioAacProfile::LC,
                aac_stream_format: OmxAudioAacStreamFormat::Mp4Ff,
                channel_mode: if channels > 1 {
                    OmxAudioChannelMode::Stereo
                } else {
                    OmxAudioChannelMode::Mono
                },
            });
        }
        OmxAudioCoding::Mp3 => {
            *param = OmxFormatParam::Mp3(OmxAudioParamMp3 {
                size: std::mem::size_of::<OmxAudioParamMp3>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                sample_rate: samplerate,
                bit_rate: bitrate,
                audio_band_width: 0,
                channel_mode: if channels > 1 {
                    OmxAudioChannelMode::Stereo
                } else {
                    OmxAudioChannelMode::Mono
                },
                format: OmxAudioMp3StreamFormat::Mp1Layer3,
            });
        }
        OmxAudioCoding::Wma => {
            *param = OmxFormatParam::Wma(OmxAudioParamWma {
                size: std::mem::size_of::<OmxAudioParamWma>() as u32,
                version,
                port_index: port,
                channels: channels as u16,
                bit_rate: bitrate,
                format: OmxAudioWmaFormat::Unused,
                profile: OmxAudioWmaProfile::Unused,
                sampling_rate: samplerate,
                block_align: blocksize as u16,
                encode_options: 0,
                super_block_align: 0,
            });
        }
        OmxAudioCoding::Ra => {
            *param = OmxFormatParam::Ra(OmxAudioParamRa {
                size: std::mem::size_of::<OmxAudioParamRa>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                sampling_rate: samplerate,
                bits_per_frame: bps,
                sample_per_frame: 0,
                coupling_quant_bits: 0,
                coupling_start_region: 0,
                num_regions: 0,
                format: OmxAudioRaFormat::Unused,
            });
        }
        OmxAudioCoding::Vorbis => {
            *param = OmxFormatParam::Vorbis(OmxAudioParamVorbis {
                size: std::mem::size_of::<OmxAudioParamVorbis>() as u32,
                version,
                port_index: port,
                channels: channels as u32,
                bit_rate: bitrate,
                min_bit_rate: 0,
                max_bit_rate: bitrate,
                sample_rate: samplerate,
                audio_band_width: 0,
                quality: 3,
                managed: false,
                downmix: false,
            });
        }
        _ => return OmxError::BadParameter,
    }

    let Some(index) = get_audio_param_format_index(encoding) else {
        return OmxError::BadParameter;
    };
    handle.set_parameter(index, param)
}

/// Queries OMX audio parameters from `handle` for `port` and `encoding` (`GetAudioParameters`).
pub fn get_audio_parameters(
    handle: &mut dyn OmxComponent,
    param: &mut OmxFormatParam,
    port: u32,
    encoding: OmxAudioCoding,
) -> Result<AudioParameters, OmxError> {
    let Some(index) = get_audio_param_format_index(encoding) else {
        return Err(OmxError::NotImplemented);
    };

    let common = OmxParamU32 {
        size: get_audio_param_size(index) as u32,
        version: OmxVersion::current(),
        port_index: port,
        u32_val: 0,
    };
    let mut wrapped = OmxParameter::Audio(OmxFormatParam::Common(common));
    let err = handle.get_parameter(index, &mut wrapped);
    if err != OmxError::None {
        return Err(err);
    }

    if let OmxParameter::Audio(returned) = wrapped {
        *param = returned;
    }

    let mut out = AudioParameters::default();
    match (encoding, &*param) {
        (OmxAudioCoding::Pcm | OmxAudioCoding::G711, OmxFormatParam::Pcm(pcm)) => {
            out.channels = pcm.channels as u8;
            out.samplerate = pcm.sampling_rate;
            out.bps = pcm.bit_per_sample;
        }
        (OmxAudioCoding::Adpcm, OmxFormatParam::Adpcm(adpcm)) => {
            out.channels = adpcm.channels as u8;
            out.samplerate = adpcm.sample_rate;
            out.bps = adpcm.bits_per_sample;
        }
        (OmxAudioCoding::Amr, OmxFormatParam::Amr(amr)) => {
            out.channels = amr.channels as u8;
            out.bitrate = amr.bit_rate;
            out.samplerate = 8000;
        }
        (OmxAudioCoding::G723, OmxFormatParam::G723(g723)) => {
            out.channels = g723.channels as u8;
        }
        (OmxAudioCoding::G726, OmxFormatParam::G726(g726)) => {
            out.channels = g726.channels as u8;
        }
        (OmxAudioCoding::G729, OmxFormatParam::G729(g729)) => {
            out.channels = g729.channels as u8;
        }
        (OmxAudioCoding::Aac, OmxFormatParam::Aac(aac)) => {
            out.samplerate = aac.sample_rate;
            out.bitrate = aac.bit_rate;
            out.channels = if aac.channel_mode == OmxAudioChannelMode::Stereo {
                2
            } else {
                1
            };
        }
        (OmxAudioCoding::Mp3, OmxFormatParam::Mp3(mp3)) => {
            out.samplerate = mp3.sample_rate;
            out.bitrate = mp3.bit_rate;
            out.channels = if mp3.channel_mode == OmxAudioChannelMode::Stereo {
                2
            } else {
                1
            };
        }
        (OmxAudioCoding::Vorbis, OmxFormatParam::Vorbis(vorbis)) => {
            out.channels = vorbis.channels as u8;
            out.bitrate = vorbis.bit_rate;
            out.samplerate = vorbis.sample_rate;
        }
        (OmxAudioCoding::Wma, OmxFormatParam::Wma(wma)) => {
            out.channels = wma.channels as u8;
            out.bitrate = wma.bit_rate;
            out.samplerate = wma.sampling_rate;
            out.blocksize = wma.block_align as u32;
        }
        (OmxAudioCoding::Ra, OmxFormatParam::Ra(ra)) => {
            out.channels = ra.channels as u8;
            out.samplerate = ra.sampling_rate;
            out.bps = ra.bits_per_frame;
        }
        _ => return Err(OmxError::BadParameter),
    }

    Ok(out)
}

/// Inspects an OpenMAX IL component's ports and formats, returning formatted debug lines
/// matching `PrintOmx`.
pub fn print_omx(handle: &mut dyn OmxComponent, port: u32) -> Vec<String> {
    let mut lines = Vec::new();
    let init_indices = [
        (OmxIndex::ParamAudioInit, "audio"),
        (OmxIndex::ParamImageInit, "image"),
        (OmxIndex::ParamVideoInit, "video"),
    ];

    for (init_index, domain_name) in init_indices {
        let mut init_param = OmxParameter::PortInit(OmxPortParam {
            size: std::mem::size_of::<OmxPortParam>() as u32,
            version: OmxVersion::current(),
            ports: 0,
            start_port_number: 0,
        });
        if handle.get_parameter(init_index, &mut init_param) != OmxError::None {
            continue;
        }
        let OmxParameter::PortInit(port_init) = init_param else {
            continue;
        };

        if port == OMX_ALL {
            lines.push(format!("found {} {} ports", port_init.ports, domain_name));
        }

        for j in 0..port_init.ports {
            let port_idx = port_init.start_port_number + j;
            if port != OMX_ALL && port != port_idx {
                continue;
            }

            let mut def_param = OmxParameter::PortDefinition(OmxPortDefinition {
                size: std::mem::size_of::<OmxPortDefinition>() as u32,
                version: OmxVersion::current(),
                port_index: port_idx,
                ..Default::default()
            });
            if handle.get_parameter(OmxIndex::ParamPortDefinition, &mut def_param)
                != OmxError::None
            {
                continue;
            }
            let OmxParameter::PortDefinition(definition) = def_param else {
                continue;
            };

            let mut u32_param = OmxParameter::U32(OmxParamU32 {
                size: std::mem::size_of::<OmxParamU32>() as u32,
                version: OmxVersion::current(),
                port_index: port_idx,
                u32_val: 0,
            });
            let _ = handle.get_parameter(OmxIndex::ParamNumAvailableStreams, &mut u32_param);
            let num_streams = match u32_param {
                OmxParameter::U32(u) => u.u32_val,
                _ => 0,
            };

            lines.push(format!(
                "-> {} {} ({} streams) ({}:{}:{} buffers) ({},{}) {}",
                if definition.dir == OmxDir::Output {
                    "output"
                } else {
                    "input"
                },
                definition.port_index,
                num_streams,
                definition.buffer_count_actual,
                definition.buffer_count_min,
                definition.buffer_size,
                definition.buffers_contiguous as i32,
                definition.buffer_alignment,
                if definition.enabled {
                    "enabled"
                } else {
                    "disabled"
                }
            ));

            match definition.domain {
                OmxPortDomain::Video => {
                    let fourcc = if definition.video.compression_format != OmxVideoCoding::Unused {
                        get_vlc_video_format(definition.video.compression_format)
                    } else {
                        get_vlc_chroma_format(definition.video.color_format)
                    };

                    let mut crop_cfg = OmxConfig::Rect(OmxConfigRect {
                        size: std::mem::size_of::<OmxConfigRect>() as u32,
                        version: OmxVersion::current(),
                        port_index: definition.port_index,
                        left: 0,
                        top: 0,
                        width: 0,
                        height: 0,
                    });
                    let crop_rect = if handle
                        .get_config(OmxIndex::ConfigCommonOutputCrop, &mut crop_cfg)
                        == OmxError::None
                    {
                        let OmxConfig::Rect(r) = crop_cfg;
                        r
                    } else {
                        OmxConfigRect {
                            left: 0,
                            top: 0,
                            width: definition.video.frame_width,
                            height: definition.video.frame_height,
                            ..Default::default()
                        }
                    };

                    let desc = vlc_fourcc_get_description(EsCategory::Video, fourcc);
                    let fps = definition.video.framerate_q16 as f32 / (1 << 16) as f32;
                    lines.push(format!(
                        "  -> video {} {}x{}@{:.2} ({},{}) ({},{}) ({},{},{},{})",
                        desc,
                        definition.video.frame_width,
                        definition.video.frame_height,
                        fps,
                        definition.video.compression_format as u32,
                        definition.video.color_format as u32,
                        definition.video.stride,
                        definition.video.slice_height,
                        crop_rect.left,
                        crop_rect.top,
                        crop_rect.width,
                        crop_rect.height
                    ));
                }
                OmxPortDomain::Audio => {
                    let fourcc = omx_to_vlc_audio_format(definition.audio.encoding);
                    let mut fmt_param = OmxFormatParam::default();
                    let audio = get_audio_parameters(
                        handle,
                        &mut fmt_param,
                        definition.port_index,
                        definition.audio.encoding,
                    )
                    .unwrap_or_default();
                    let desc = vlc_fourcc_get_description(EsCategory::Audio, fourcc);
                    lines.push(format!(
                        "  -> audio {} ({}) {},{},{},{},{}",
                        desc,
                        definition.audio.encoding as u32,
                        audio.channels,
                        audio.samplerate,
                        audio.bitrate,
                        audio.bps,
                        audio.blocksize
                    ));
                }
                _ => {}
            }
        }
    }

    lines
}

// ============================================================================
// Profile IDC Mapping (`convert_omx_to_profile_idc`)
// ============================================================================

struct OmxToProfileIdc {
    omx_profile: i32,
    profile_idc: i32,
}

const AVC_OMX_TO_PROFILE_IDC: &[OmxToProfileIdc] = &[
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_BASELINE,
        profile_idc: PROFILE_H264_BASELINE,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_MAIN,
        profile_idc: PROFILE_H264_MAIN,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_EXTENDED,
        profile_idc: PROFILE_H264_EXTENDED,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_HIGH,
        profile_idc: PROFILE_H264_HIGH,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_HIGH10,
        profile_idc: PROFILE_H264_HIGH_10,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_HIGH422,
        profile_idc: PROFILE_H264_HIGH_422,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_AVC_PROFILE_HIGH444,
        profile_idc: PROFILE_H264_HIGH_444,
    },
];

const HEVC_OMX_TO_PROFILE_IDC: &[OmxToProfileIdc] = &[
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_HEVC_PROFILE_MAIN,
        profile_idc: VLC_HEVC_PROFILE_MAIN,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_HEVC_PROFILE_MAIN10,
        profile_idc: VLC_HEVC_PROFILE_MAIN_10,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_HEVC_PROFILE_MAIN10_HDR10,
        profile_idc: VLC_HEVC_PROFILE_MAIN_10,
    },
];

const MPEG2_OMX_TO_PROFILE_IDC: &[OmxToProfileIdc] = &[
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_HIGH,
        profile_idc: PROFILE_MPEG2_HIGH,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_SPATIAL,
        profile_idc: PROFILE_MPEG2_SPATIALLY_SCALABLE,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_SNR,
        profile_idc: PROFILE_MPEG2_SNR_SCALABLE,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_MAIN,
        profile_idc: PROFILE_MPEG2_MAIN,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_SIMPLE,
        profile_idc: PROFILE_MPEG2_SIMPLE,
    },
    OmxToProfileIdc {
        omx_profile: OMX_VIDEO_MPEG2_PROFILE_422,
        profile_idc: PROFILE_MPEG2_422,
    },
];

/// Converts an OpenMAX IL codec profile constant to VLC's `profile_idc`
/// (`convert_omx_to_profile_idc`).
pub fn convert_omx_to_profile_idc(codec: VlcFourcc, profile_type: i32) -> i32 {
    let table: &[OmxToProfileIdc] = if codec == VLC_CODEC_H264 {
        AVC_OMX_TO_PROFILE_IDC
    } else if codec == VLC_CODEC_HEVC {
        HEVC_OMX_TO_PROFILE_IDC
    } else if codec == VLC_CODEC_MPGV || codec == VLC_CODEC_MP2V {
        MPEG2_OMX_TO_PROFILE_IDC
    } else {
        return 0;
    };

    for entry in table {
        if entry.omx_profile == profile_type {
            return entry.profile_idc;
        }
    }
    0
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct MockOmxComponent {
        stored_audio: Option<OmxFormatParam>,
    }

    impl OmxComponent for MockOmxComponent {
        fn set_parameter(&mut self, _index: OmxIndex, param: &OmxFormatParam) -> OmxError {
            self.stored_audio = Some(param.clone());
            OmxError::None
        }

        fn get_parameter(&mut self, index: OmxIndex, param: &mut OmxParameter) -> OmxError {
            match (index, param) {
                (OmxIndex::ParamAudioPcm | OmxIndex::ParamAudioAac | OmxIndex::ParamAudioAmr, OmxParameter::Audio(out)) => {
                    if let Some(saved) = &self.stored_audio {
                        *out = saved.clone();
                        OmxError::None
                    } else {
                        OmxError::UnsupportedSetting
                    }
                }
                _ => OmxError::UnsupportedIndex,
            }
        }

        fn get_config(&mut self, _index: OmxIndex, _config: &mut OmxConfig) -> OmxError {
            OmxError::UnsupportedIndex
        }
    }

    #[test]
    fn event_queue_post_wait_and_format() {
        let queue = init_omx_event_queue();
        assert_eq!(
            post_omx_event(
                &queue,
                OmxEventType::Mark,
                1,
                2,
                OmxEventData::None
            ),
            OmxError::None
        );
        assert_eq!(
            post_omx_event(
                &queue,
                OmxEventType::Error,
                OmxError::StreamCorrupt as u32,
                7,
                OmxEventData::Text("bad frame".to_string())
            ),
            OmxError::None
        );

        let ev = wait_for_specific_omx_event_timeout(
            &queue,
            OmxEventType::Error,
            Duration::from_millis(50),
        )
        .expect("should receive Error event after discarding Mark");
        let formatted = format_omx_event(ev.event, ev.data_1, ev.data_2, &ev.event_data);
        assert_eq!(
            formatted,
            "OmxEventHandler (OMX_EventError, OMX_ErrorStreamCorrupt, 7, bad frame)"
        );
        assert!(queue.is_empty());
        deinit_omx_event_queue(&queue);
    }

    #[test]
    fn blacklist_and_quirks() {
        assert!(omx_codec_is_blacklisted("OMX.PV.h264.decoder"));
        assert!(omx_codec_is_blacklisted("OMX.google.aac.decoder"));
        assert!(omx_codec_is_blacklisted("OMX.qcom.video.decoder.avc.secure"));
        assert!(omx_codec_is_blacklisted("OMX.SEC.h264.sw.dec"));
        assert!(!omx_codec_is_blacklisted(".secure"));
        assert!(!omx_codec_is_blacklisted("OMX.qcom.video.decoder.avc"));

        let q1 = omx_codec_get_quirks(
            EsCategory::Video,
            VLC_CODEC_H264,
            "OMX.SEC.avc.dec",
        );
        assert_eq!(
            q1,
            OMXCODEC_QUIRKS_NEED_CSD | OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING
        );

        let q2 = omx_codec_get_quirks(
            EsCategory::Video,
            VLC_CODEC_MP4V,
            "OMX.amlogic.avc.decoder.awesome",
        );
        assert_eq!(q2, OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED);
    }

    #[test]
    fn format_role_and_chroma_sizes() {
        let h264_es = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            level: 0,
        };
        assert_eq!(get_omx_video_format(&h264_es), OmxVideoCoding::Avc);
        assert_eq!(get_omx_role(&h264_es, false), Some("video_decoder.avc"));
        assert_eq!(get_omx_role(&h264_es, true), Some("video_encoder.avc"));

        let vp8_alpha = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_VP8,
            level: 0x1000,
        };
        assert_eq!(get_omx_video_format(&vp8_alpha), OmxVideoCoding::Unused);
        assert_eq!(get_omx_role(&vp8_alpha, false), None);

        let sizes = get_vlc_chroma_sizes(VLC_CODEC_I420, 1920, 1080).expect("valid I420");
        assert_eq!(sizes.pitch, 1920);
        assert_eq!(sizes.chroma_pitch_div, 2);
        assert_eq!(sizes.size, 1920 * 1088 * 3 / 2);
        assert!(get_vlc_chroma_sizes(VLC_CODEC_I420, u32::MAX, 16).is_none());
    }

    #[test]
    fn audio_parameters_round_trip() {
        let mut comp = MockOmxComponent { stored_audio: None };
        let mut param = OmxFormatParam::default();

        let err = set_audio_parameters(
            &mut comp,
            &mut param,
            0,
            OmxAudioCoding::Pcm,
            VLC_CODEC_S16N,
            2,
            48_000,
            0,
            16,
            0,
        );
        assert_eq!(err, OmxError::None);
        if let OmxFormatParam::Pcm(ref pcm) = param {
            assert_eq!(pcm.channel_mapping[0], OmxAudioChannel::LF);
            assert_eq!(pcm.channel_mapping[1], OmxAudioChannel::RF);
        } else {
            panic!("expected PCM format param");
        }

        let got = get_audio_parameters(&mut comp, &mut param, 0, OmxAudioCoding::Pcm)
            .expect("get_audio_parameters should succeed");
        assert_eq!(got.channels, 2);
        assert_eq!(got.samplerate, 48_000);
        assert_eq!(got.bps, 16);
        assert!(get_audio_param_size(OmxIndex::ParamAudioPcm) > 0);
    }

    #[test]
    fn picture_copy_and_profile_idc() {
        let mut pic = Picture {
            width: 4,
            height: 4,
            planes: vec![
                PicturePlane {
                    pixels: vec![0; 16],
                    pitch: 4,
                    visible_pitch: 4,
                    visible_lines: 4,
                },
                PicturePlane {
                    pixels: vec![0; 4],
                    pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 2,
                },
                PicturePlane {
                    pixels: vec![0; 4],
                    pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 2,
                },
            ],
        };
        // Source has slice_height = 6 (2 extra padding lines after Y, 1 after U)
        let mut src = Vec::new();
        src.extend_from_slice(&[1u8; 16]); // Y (4 lines * 4)
        src.extend_from_slice(&[0xAAu8; 8]); // Y padding (2 lines * 4)
        src.extend_from_slice(&[2u8; 4]); // U (2 lines * 2)
        src.extend_from_slice(&[0xBBu8; 2]); // U padding (1 line * 2)
        src.extend_from_slice(&[3u8; 4]); // V (2 lines * 2)

        copy_omx_picture(
            OmxColorFormat::YUV420Planar as u32,
            &mut pic,
            6,
            4,
            &src,
            2,
        );
        assert_eq!(pic.planes[0].pixels, vec![1u8; 16]);
        assert_eq!(pic.planes[1].pixels, vec![2u8; 4]);
        assert_eq!(pic.planes[2].pixels, vec![3u8; 4]);

        let mut hdr = OmxBufferHeader {
            buffer: vec![0u8; 24],
            alloc_len: 24,
            ..Default::default()
        };
        copy_vlc_picture(4, 2, &mut hdr, &pic);
        assert_eq!(&hdr.buffer[0..16], &[1u8; 16]);
        assert_eq!(&hdr.buffer[16..20], &[2u8; 4]);
        assert_eq!(&hdr.buffer[20..24], &[3u8; 4]);

        assert_eq!(
            convert_omx_to_profile_idc(VLC_CODEC_H264, OMX_VIDEO_AVC_PROFILE_HIGH),
            PROFILE_H264_HIGH
        );
        assert_eq!(
            convert_omx_to_profile_idc(VLC_CODEC_HEVC, OMX_VIDEO_HEVC_PROFILE_MAIN10_HDR10),
            VLC_HEVC_PROFILE_MAIN_10
        );
        assert_eq!(
            convert_omx_to_profile_idc(VLC_CODEC_MPGV, OMX_VIDEO_MPEG2_PROFILE_MAIN),
            PROFILE_MPEG2_MAIN
        );
        assert_eq!(convert_omx_to_profile_idc(VLC_CODEC_VP8, 1), 0);
    }
}
