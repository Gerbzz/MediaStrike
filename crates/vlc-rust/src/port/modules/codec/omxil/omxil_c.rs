//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/omxil.c` (~1860 LOC).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/omxil/omxil.c` in `videolan/vlc`
//! - Copyright (C) 2010 VLC authors and VideoLAN (Gildas Bazin <gbazin@videolan.org>)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (matching upstream VLC module tree).
//!
//! Implements the OpenMAX IL audio/video decoder and video encoder module logic,
//! including component initialization/teardown, port definition negotiation,
//! implementation-specific vendor workarounds (TI OMAP/Ducati, Broadcom RPi,
//! Qualcomm Nexus One, Samsung SEC, ST Bellagio), dynamic port reconfiguration
//! via FIFO sentinel buffers, H.264/HEVC/WMV3 codec configuration conversion,
//! and video/audio decode and video encode pipelines.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// Constants & Vendor Extensions (omxil.c, omxil.h, omxil_utils.h, OMX_Broadcom.h)
// ============================================================================

/// Module configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "omxil-";

/// Sentinel buffer flag pushed onto the input FIFO on `PortSettingsChanged` (`SENTINEL_FLAG`).
pub const SENTINEL_FLAG: u32 = 0x0001_0000;

/// Broadcom `OMX_IndexConfigRequestCallback`.
pub const OMX_INDEX_CONFIG_REQUEST_CALLBACK: u32 = 0x7f00_0063;
/// Broadcom `OMX_IndexParamBrcmPixelAspectRatio`.
pub const OMX_INDEX_PARAM_BRCM_PIXEL_ASPECT_RATIO: u32 = 0x7f00_004d;
/// Broadcom `OMX_IndexParamBrcmVideoDecodeErrorConcealment`.
pub const OMX_INDEX_PARAM_BRCM_VIDEO_DECODE_ERROR_CONCEALMENT: u32 = 0x7f00_0080;
/// Broadcom `OMX_EventParamOrConfigChanged`.
pub const OMX_EVENT_PARAM_OR_CONFIG_CHANGED: u32 = 0x7f00_0001;

/// Vendor color formats and indices from `omxil_utils.h`.
pub const OMX_QCOM_COLOR_FORMAT_YVU420_SEMIPLANAR: u32 = 0x7FA3_0C00;
pub const OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR: u32 = 0x7F00_0100;
pub const QOMX_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR_64X32_TILE_2M8KA: u32 = 0x7FA3_0C03;
pub const OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR_32M: u32 = 0x7FA3_0C04;
pub const OMX_INDEX_VENDOR_SET_YUV420P_MODE: u32 = 0x7f00_0003;

/// Maximum OMX component/role string length (`OMX_MAX_STRINGNAME_SIZE`).
pub const OMX_MAX_STRINGNAME_SIZE: usize = 128;
/// Maximum number of enumerated OMX components (`MAX_COMPONENTS_LIST_SIZE`).
pub const MAX_COMPONENTS_LIST_SIZE: usize = 32;
/// Wildcard port index (`OMX_ALL`).
pub const OMX_ALL: u32 = 0xFFFF_FFFF;

/// OMX buffer header flags (`OMX_Core.h` / `OMX_Broadcom.h`).
pub const OMX_BUFFERFLAG_EOS: u32 = 0x0000_0001;
pub const OMX_BUFFERFLAG_STARTTIME: u32 = 0x0000_0002;
pub const OMX_BUFFERFLAG_DECODEONLY: u32 = 0x0000_0004;
pub const OMX_BUFFERFLAG_DATACORRUPT: u32 = 0x0000_0008;
pub const OMX_BUFFERFLAG_ENDOFFRAME: u32 = 0x0000_0010;
pub const OMX_BUFFERFLAG_SYNCFRAME: u32 = 0x0000_0020;
pub const OMX_BUFFERFLAG_EXTRADATA: u32 = 0x0000_0040;
pub const OMX_BUFFERFLAG_CODECCONFIG: u32 = 0x0000_0080;

/// VLC corrupted block flag (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// H.264 Baseline profile IDC (`PROFILE_H264_BASELINE`).
pub const PROFILE_H264_BASELINE: u8 = 66;

/// OMX IL version constants (`omxil_utils.h`).
pub const OMX_VERSION_1_1_1_0: u32 = u32::from_le_bytes([1, 1, 1, 0]);
pub const OMX_VERSION_1_1_2_0: u32 = u32::from_le_bytes([1, 1, 2, 0]);

/// Codec quirk bitmask constants (`omxil_utils.h`).
pub const OMXCODEC_NO_QUIRKS: u32 = 0;
pub const OMXCODEC_QUIRKS_NEED_CSD: u32 = 0x1;
pub const OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

/// Decoder input FIFO timeout for video (`10_000` us = 10 ms in `DecodeVideoInput`).
pub const VIDEO_INPUT_FIFO_TIMEOUT: Duration = Duration::from_micros(10_000);
/// Decoder input FIFO timeout for audio (`200_000` us = 200 ms in `DecodeAudio`).
pub const AUDIO_INPUT_FIFO_TIMEOUT: Duration = Duration::from_micros(200_000);
/// Default OMX event wait timeout (`1` second in `WaitForOmxEvent`).
pub const OMX_EVENT_WAIT_TIMEOUT: Duration = Duration::from_secs(1);

// ============================================================================
// Common VLC FourCC Constants Used by omxil.c / utils.c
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
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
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
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");

/// VLC channel layout masks indexed by channel count (`vlc_chan_maps`).
pub const VLC_CHAN_MAPS: [u32; 9] = [
    0,
    0x0004, // 1: Center
    0x0006, // 2: Left | Right
    0x0007, // 3: Left | Right | Center
    0x001E, // 4: Left | Right | RearLeft | RearRight
    0x001F, // 5: Left | Right | RearLeft | RearRight | Center
    0x003F, // 6: 5.1
    0x01FF, // 7: 6.1
    0x03FF, // 8: 7.1
];

/// Module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmxModuleDescriptor {
    pub description: &'static str,
    pub video_decoder_priority: i32,
    pub audio_decoder_priority: i32,
    pub video_encoder_priority: i32,
    pub cfg_prefix: &'static str,
}

pub const OMXIL_MODULE_DESCRIPTOR: OmxModuleDescriptor = OmxModuleDescriptor {
    description: "Audio/Video decoder (using OpenMAX IL)",
    video_decoder_priority: 80,
    audio_decoder_priority: 80,
    video_encoder_priority: 0,
    cfg_prefix: CFG_PREFIX,
};

// ============================================================================
// OpenMAX IL Core Enums & Error Types
// ============================================================================

/// OpenMAX IL error code (`OMX_ERRORTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxError {
    #[default]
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
}

impl OmxError {
    /// Mirrors `ErrorToString(OMX_ERRORTYPE)`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "OMX_ErrorNone",
            Self::InsufficientResources => "OMX_ErrorInsufficientResources",
            Self::Undefined => "OMX_ErrorUndefined",
            Self::InvalidComponentName => "OMX_ErrorInvalidComponentName",
            Self::ComponentNotFound => "OMX_ErrorComponentNotFound",
            Self::InvalidComponent => "OMX_ErrorInvalidComponent",
            Self::BadParameter => "OMX_ErrorBadParameter",
            Self::NotImplemented => "OMX_ErrorNotImplemented",
            Self::Underflow => "OMX_ErrorUnderflow",
            Self::Overflow => "OMX_ErrorOverflow",
            Self::Hardware => "OMX_ErrorHardware",
            Self::InvalidState => "OMX_ErrorInvalidState",
            Self::StreamCorrupt => "OMX_ErrorStreamCorrupt",
            Self::PortsNotCompatible => "OMX_ErrorPortsNotCompatible",
            Self::ResourcesLost => "OMX_ErrorResourcesLost",
            Self::NoMore => "OMX_ErrorNoMore",
            Self::VersionMismatch => "OMX_ErrorVersionMismatch",
            Self::NotReady => "OMX_ErrorNotReady",
            Self::Timeout => "OMX_ErrorTimeout",
            Self::SameState => "OMX_ErrorSameState",
            Self::ResourcesPreempted => "OMX_ErrorResourcesPreempted",
            Self::PortUnresponsiveDuringAllocation => "OMX_ErrorPortUnresponsiveDuringAllocation",
            Self::PortUnresponsiveDuringDeallocation => {
                "OMX_ErrorPortUnresponsiveDuringDeallocation"
            }
            Self::PortUnresponsiveDuringStop => "OMX_ErrorPortUnresponsiveDuringStop",
            Self::IncorrectStateTransition => "OMX_ErrorIncorrectStateTransition",
            Self::IncorrectStateOperation => "OMX_ErrorIncorrectStateOperation",
            Self::UnsupportedSetting => "OMX_ErrorUnsupportedSetting",
            Self::UnsupportedIndex => "OMX_ErrorUnsupportedIndex",
            Self::BadPortIndex => "OMX_ErrorBadPortIndex",
            Self::PortUnpopulated => "OMX_ErrorPortUnpopulated",
            Self::ComponentSuspended => "OMX_ErrorComponentSuspended",
            Self::DynamicResourcesUnavailable => "OMX_ErrorDynamicResourcesUnavailable",
            Self::MbErrorsInFrame => "OMX_ErrorMbErrorsInFrame",
            Self::FormatNotDetected => "OMX_ErrorFormatNotDetected",
            Self::ContentPipeOpenFailed => "OMX_ErrorContentPipeOpenFailed",
            Self::ContentPipeCreationFailed => "OMX_ErrorContentPipeCreationFailed",
            Self::SeperateTablesUsed => "OMX_ErrorSeperateTablesUsed",
            Self::TunnelingUnsupported => "OMX_ErrorTunnelingUnsupported",
        }
    }
}

impl fmt::Display for OmxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (0x{:08x})", self.as_str(), *self as u32)
    }
}

impl From<OmxError> for VlcError {
    fn from(err: OmxError) -> Self {
        match err {
            OmxError::InsufficientResources => VlcError::NoMem,
            OmxError::Timeout => VlcError::Timeout,
            OmxError::NotImplemented => VlcError::Unsupported(err.as_str().to_string()),
            OmxError::BadParameter | OmxError::BadPortIndex => {
                VlcError::InvalidArg(err.as_str().to_string())
            }
            OmxError::ComponentNotFound => VlcError::NotFound(err.as_str().to_string()),
            _ => VlcError::Generic(err.to_string()),
        }
    }
}

pub type OmxResult<T> = Result<T, OmxError>;

/// OpenMAX IL component state (`OMX_STATETYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxState {
    Invalid = 0,
    #[default]
    Loaded = 1,
    Idle = 2,
    Executing = 3,
    Pause = 4,
    WaitForResources = 5,
}

impl OmxState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invalid => "OMX_StateInvalid",
            Self::Loaded => "OMX_StateLoaded",
            Self::Idle => "OMX_StateIdle",
            Self::Executing => "OMX_StateExecuting",
            Self::Pause => "OMX_StatePause",
            Self::WaitForResources => "OMX_StateWaitForResources",
        }
    }

    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Invalid),
            1 => Some(Self::Loaded),
            2 => Some(Self::Idle),
            3 => Some(Self::Executing),
            4 => Some(Self::Pause),
            5 => Some(Self::WaitForResources),
            _ => None,
        }
    }
}

/// OpenMAX IL command (`OMX_COMMANDTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxCommand {
    StateSet = 0,
    Flush = 1,
    PortDisable = 2,
    PortEnable = 3,
    MarkBuffer = 4,
}

impl OmxCommand {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::StateSet => "OMX_CommandStateSet",
            Self::Flush => "OMX_CommandFlush",
            Self::PortDisable => "OMX_CommandPortDisable",
            Self::PortEnable => "OMX_CommandPortEnable",
            Self::MarkBuffer => "OMX_CommandMarkBuffer",
        }
    }

    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::StateSet),
            1 => Some(Self::Flush),
            2 => Some(Self::PortDisable),
            3 => Some(Self::PortEnable),
            4 => Some(Self::MarkBuffer),
            _ => None,
        }
    }
}

/// OpenMAX IL event type (`OMX_EVENTTYPE` + Broadcom extension).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    BroadcomParamOrConfigChanged = OMX_EVENT_PARAM_OR_CONFIG_CHANGED,
}

impl OmxEventType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CmdComplete => "OMX_EventCmdComplete",
            Self::Error => "OMX_EventError",
            Self::Mark => "OMX_EventMark",
            Self::PortSettingsChanged => "OMX_EventPortSettingsChanged",
            Self::BufferFlag => "OMX_EventBufferFlag",
            Self::ResourcesAcquired => "OMX_EventResourcesAcquired",
            Self::ComponentResumed => "OMX_EventComponentResumed",
            Self::DynamicResourcesAvailable => "OMX_EventDynamicResourcesAvailable",
            Self::PortFormatDetected => "OMX_EventPortFormatDetected",
            Self::BroadcomParamOrConfigChanged => "OMX_EventParamOrConfigChanged",
        }
    }
}

/// OpenMAX IL port direction (`OMX_DIRTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxDir {
    #[default]
    Input = 0,
    Output = 1,
}

/// OpenMAX IL port domain (`OMX_PORTDOMAINTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxPortDomain {
    Audio = 0,
    #[default]
    Video = 1,
    Image = 2,
    Other = 3,
}

/// OpenMAX IL parameter/config index values referenced by `omxil.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OmxIndex {
    ParamAudioInit,
    ParamImageInit,
    ParamVideoInit,
    ParamOtherInit,
    ParamStandardComponentRole,
    ParamPortDefinition,
    ParamAudioPcm,
    ConfigCommonOutputCrop,
    VendorSetYuv420pMode,
    BroadcomRequestCallback,
    BroadcomPixelAspectRatio,
    BroadcomVideoDecodeErrorConcealment,
    Extension(u32),
}

impl OmxIndex {
    pub const PARAM_AUDIO_INIT: u32 = 0x0100_0002;
    pub const PARAM_IMAGE_INIT: u32 = 0x0100_0003;
    pub const PARAM_VIDEO_INIT: u32 = 0x0100_0004;
    pub const PARAM_OTHER_INIT: u32 = 0x0100_0005;
    pub const PARAM_STANDARD_COMPONENT_ROLE: u32 = 0x0100_0017;
    pub const PARAM_PORT_DEFINITION: u32 = 0x0200_0001;
    pub const PARAM_AUDIO_PCM: u32 = 0x0400_0002;
    pub const CONFIG_COMMON_OUTPUT_CROP: u32 = 0x0700_000F;

    pub const fn to_raw(self) -> u32 {
        match self {
            Self::ParamAudioInit => Self::PARAM_AUDIO_INIT,
            Self::ParamImageInit => Self::PARAM_IMAGE_INIT,
            Self::ParamVideoInit => Self::PARAM_VIDEO_INIT,
            Self::ParamOtherInit => Self::PARAM_OTHER_INIT,
            Self::ParamStandardComponentRole => Self::PARAM_STANDARD_COMPONENT_ROLE,
            Self::ParamPortDefinition => Self::PARAM_PORT_DEFINITION,
            Self::ParamAudioPcm => Self::PARAM_AUDIO_PCM,
            Self::ConfigCommonOutputCrop => Self::CONFIG_COMMON_OUTPUT_CROP,
            Self::VendorSetYuv420pMode => OMX_INDEX_VENDOR_SET_YUV420P_MODE,
            Self::BroadcomRequestCallback => OMX_INDEX_CONFIG_REQUEST_CALLBACK,
            Self::BroadcomPixelAspectRatio => OMX_INDEX_PARAM_BRCM_PIXEL_ASPECT_RATIO,
            Self::BroadcomVideoDecodeErrorConcealment => {
                OMX_INDEX_PARAM_BRCM_VIDEO_DECODE_ERROR_CONCEALMENT
            }
            Self::Extension(v) => v,
        }
    }
}

/// OpenMAX IL video coding type (`OMX_VIDEO_CODINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// OpenMAX IL audio coding type (`OMX_AUDIO_CODINGTYPE`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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
}

/// OpenMAX IL color format (`OMX_COLOR_FORMATTYPE` + vendor formats).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OmxColorFormat {
    #[default]
    Unused = 0,
    Yuv420Planar = 19,
    Yuv420PackedPlanar = 20,
    Yuv420SemiPlanar = 21,
    YCbYCr = 25,
    YCrYCb = 26,
    CbYCrY = 27,
    CrYCbY = 28,
    QcomYvu420SemiPlanar = OMX_QCOM_COLOR_FORMAT_YVU420_SEMIPLANAR,
    TiYuv420PackedSemiPlanar = OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR,
    QomxYuv420PackedSemiPlanar64x32Tile2m8ka =
        QOMX_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR_64X32_TILE_2M8KA,
    QcomYuv420PackedSemiPlanar32m = OMX_QCOM_COLOR_FORMAT_YUV420_PACKED_SEMIPLANAR_32M,
}

// ============================================================================
// OMX Parameter / Config Structures
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxVideoPortDefinition {
    pub mime_type: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub stride: i32,
    pub slice_height: u32,
    pub bitrate: u32,
    pub x_framerate: u32,
    pub flag_error_concealment: bool,
    pub compression_format: OmxVideoCoding,
    pub color_format: OmxColorFormat,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxAudioPortDefinition {
    pub mime_type: String,
    pub flag_error_concealment: bool,
    pub encoding: OmxAudioCoding,
}

/// Mirror of `OMX_PARAM_PORTDEFINITIONTYPE`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxPortDefinition {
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

/// Mirror of `OMX_PORT_PARAM_TYPE`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct OmxPortParam {
    pub ports: u32,
    pub start_port_number: u32,
}

/// Mirror of `OMX_CONFIG_RECTTYPE`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct OmxConfigRect {
    pub port_index: u32,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
}

/// Mirror of `OMX_CONFIG_POINTTYPE`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct OmxConfigPoint {
    pub port_index: u32,
    pub x: i32,
    pub y: i32,
}

/// Mirror of `OMX_CONFIG_REQUESTCALLBACKTYPE`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct OmxConfigRequestCallback {
    pub port_index: u32,
    pub index: u32,
    pub enable: bool,
}

/// Mirror of `OMX_PARAM_BRCMVIDEODECODEERRORCONCEALMENTTYPE`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct OmxParamBrcmErrorConcealment {
    pub start_with_valid_frame: bool,
}

/// Mirror of `OmxFormatParam` audio fields used by `SetAudioParameters` / `GetAudioParameters`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxAudioFormatParam {
    pub port_index: u32,
    pub encoding: OmxAudioCoding,
    pub channels: u8,
    pub sample_rate: u32,
    pub bitrate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
}

/// Typed parameter/config payload passed to `OmxComponentBackend`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmxParam {
    PortInit(OmxPortParam),
    ComponentRole(String),
    PortDefinition(OmxPortDefinition),
    Audio(OmxAudioFormatParam),
    OutputCrop(OmxConfigRect),
    Point(OmxConfigPoint),
    RequestCallback(OmxConfigRequestCallback),
    BrcmErrorConcealment(OmxParamBrcmErrorConcealment),
    Bool(bool),
}

// ============================================================================
// VLC Media Format, Picture, and Timestamp Utilities
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub channels: u8,
    pub rate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub physical_channels: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub level: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    pub fn has_vpx_alpha(&self) -> bool {
        self.level != 0 && self.level != -1
    }
}

/// Mirror of a single plane inside VLC's `picture_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxPlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

/// Mirror of VLC's `picture_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OmxPicture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub date: VlcTick,
    pub planes: Vec<OmxPlane>,
}

impl OmxPicture {
    pub fn new_planar(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        let w = width as usize;
        let h = height as usize;
        let planes = if chroma == VLC_CODEC_I420 {
            vec![
                OmxPlane {
                    pixels: vec![0u8; w * h],
                    pitch: w,
                    visible_pitch: w,
                    visible_lines: h,
                },
                OmxPlane {
                    pixels: vec![0u8; (w / 2) * (h / 2)],
                    pitch: w / 2,
                    visible_pitch: w / 2,
                    visible_lines: h / 2,
                },
                OmxPlane {
                    pixels: vec![0u8; (w / 2) * (h / 2)],
                    pitch: w / 2,
                    visible_pitch: w / 2,
                    visible_lines: h / 2,
                },
            ]
        } else if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV21 {
            vec![
                OmxPlane {
                    pixels: vec![0u8; w * h],
                    pitch: w,
                    visible_pitch: w,
                    visible_lines: h,
                },
                OmxPlane {
                    pixels: vec![0u8; w * (h / 2)],
                    pitch: w,
                    visible_pitch: w,
                    visible_lines: h / 2,
                },
            ]
        } else {
            vec![OmxPlane {
                pixels: vec![0u8; w * 2 * h],
                pitch: w * 2,
                visible_pitch: w * 2,
                visible_lines: h,
            }]
        };
        Self {
            chroma,
            width,
            height,
            date: VLC_TICK_INVALID,
            planes,
        }
    }
}

/// Mirror of VLC's `date_t` accumulator (`date_Init`, `date_Set`, `date_Get`, `date_Increment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = self.divider_num as i128;
        let total = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128)
            + (self.remainder as i128);
        self.date = self.date.saturating_add((total / num) as i64);
        self.remainder = (total % num) as u32;
        self.date
    }
}

/// Converts a VLC tick to OpenMAX ticks (`ToOmxTicks`).
#[inline]
pub const fn to_omx_ticks(value: VlcTick) -> i64 {
    value
}

/// Converts OpenMAX ticks to a VLC tick (`FromOmxTicks`).
#[inline]
pub const fn from_omx_ticks(value: i64) -> VlcTick {
    value
}

// ============================================================================
// Buffer Headers, FIFO, and Event Queue
// ============================================================================

/// Mirror of `OMX_BUFFERHEADERTYPE`.
#[derive(Debug, Clone)]
pub struct OmxBufferHeader {
    pub id: usize,
    pub port_index: u32,
    pub buffer: Vec<u8>,
    pub alloc_len: u32,
    pub filled_len: u32,
    pub offset: u32,
    pub timestamp: i64,
    pub flags: u32,
    pub is_sentinel: bool,
    pub app_private_frame: Option<VlcFrame>,
    pub app_private_picture: Option<OmxPicture>,
    pub input_port_private: Option<Vec<u8>>,
    pub output_port_private: Option<Vec<u8>>,
}

impl OmxBufferHeader {
    pub fn new(id: usize, port_index: u32, size: u32) -> Self {
        Self {
            id,
            port_index,
            buffer: vec![0u8; size as usize],
            alloc_len: size,
            filled_len: 0,
            offset: 0,
            timestamp: 0,
            flags: 0,
            is_sentinel: false,
            app_private_frame: None,
            app_private_picture: None,
            input_port_private: None,
            output_port_private: None,
        }
    }

    pub fn sentinel() -> Self {
        Self {
            id: usize::MAX,
            port_index: 0,
            buffer: Vec::new(),
            alloc_len: 0,
            filled_len: 0,
            offset: 0,
            timestamp: 0,
            flags: SENTINEL_FLAG,
            is_sentinel: true,
            app_private_frame: None,
            app_private_picture: None,
            input_port_private: None,
            output_port_private: None,
        }
    }
}

pub type OmxBufferHandle = Arc<Mutex<OmxBufferHeader>>;

/// Thread-safe FIFO matching `OmxFifo` (`OMX_FIFO_*` macros).
#[derive(Debug, Default)]
pub struct OmxFifo {
    queue: Mutex<VecDeque<OmxBufferHandle>>,
    wait: Condvar,
}

impl OmxFifo {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a buffer header onto the tail of the FIFO (`OMX_FIFO_PUT`).
    pub fn put(&self, buffer: OmxBufferHandle) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(buffer);
            self.wait.notify_one();
        }
    }

    /// Peeks the head of the FIFO without removing it (`OMX_FIFO_PEEK`).
    pub fn peek(&self) -> Option<OmxBufferHandle> {
        self.queue.lock().ok().and_then(|q| q.front().cloned())
    }

    /// Pops immediately if available without blocking.
    pub fn try_get(&self) -> Option<OmxBufferHandle> {
        self.queue.lock().ok().and_then(|mut q| q.pop_front())
    }

    /// Pops the head of the FIFO, waiting up to `timeout` (`OMX_FIFO_GET_TIMEOUT`).
    pub fn get_timeout(&self, timeout: Duration) -> Option<OmxBufferHandle> {
        let mut q = self.queue.lock().ok()?;
        if let Some(item) = q.pop_front() {
            return Some(item);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return q.pop_front();
            }
            let (guard, wait_res) = self.wait.wait_timeout(q, deadline - now).ok()?;
            q = guard;
            if let Some(item) = q.pop_front() {
                return Some(item);
            }
            if wait_res.timed_out() {
                return None;
            }
        }
    }

    /// Drains all remaining buffers from the FIFO.
    pub fn drain_all(&self) -> Vec<OmxBufferHandle> {
        match self.queue.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.queue.lock().map(|q| q.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Mirror of `OmxEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmxEvent {
    pub event: OmxEventType,
    pub data_1: u32,
    pub data_2: u32,
    pub event_data: Option<String>,
}

/// Thread-safe queue matching `OmxEventQueue`.
#[derive(Debug, Default)]
pub struct OmxEventQueue {
    events: Mutex<VecDeque<OmxEvent>>,
    cond: Condvar,
}

impl OmxEventQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `PostOmxEvent`.
    pub fn post(
        &self,
        event: OmxEventType,
        data_1: u32,
        data_2: u32,
        event_data: Option<String>,
    ) -> OmxError {
        match self.events.lock() {
            Ok(mut q) => {
                q.push_back(OmxEvent {
                    event,
                    data_1,
                    data_2,
                    event_data,
                });
                self.cond.notify_one();
                OmxError::None
            }
            Err(_) => OmxError::Undefined,
        }
    }

    /// Mirrors `WaitForOmxEvent` with a bounded timeout (defaults to 1s).
    pub fn wait_event(&self, timeout: Duration) -> OmxResult<OmxEvent> {
        let mut q = self.events.lock().map_err(|_| OmxError::Undefined)?;
        if let Some(ev) = q.pop_front() {
            return Ok(ev);
        }
        let deadline = Instant::now() + timeout;
        loop {
            let now = Instant::now();
            if now >= deadline {
                return q.pop_front().ok_or(OmxError::Timeout);
            }
            let (guard, wait_res) = self
                .cond
                .wait_timeout(q, deadline - now)
                .map_err(|_| OmxError::Undefined)?;
            q = guard;
            if let Some(ev) = q.pop_front() {
                return Ok(ev);
            }
            if wait_res.timed_out() {
                return Err(OmxError::Timeout);
            }
        }
    }

    /// Mirrors `WaitForSpecificOmxEvent`.
    pub fn wait_for_specific(
        &self,
        specific_event: OmxEventType,
        timeout: Duration,
    ) -> OmxResult<OmxEvent> {
        let start = Instant::now();
        loop {
            let elapsed = start.elapsed();
            if elapsed >= timeout {
                return Err(OmxError::Timeout);
            }
            let ev = self.wait_event(timeout - elapsed)?;
            if ev.event == specific_event {
                return Ok(ev);
            }
            if start.elapsed() > timeout {
                return Err(OmxError::Timeout);
            }
        }
    }
}

// ============================================================================
// Port & Decoder/Encoder System Structures
// ============================================================================

/// Mirror of `OmxPort` (`omxil.h`).
pub struct OmxPort {
    pub valid: bool,
    pub dir: OmxDir,
    pub port_index: u32,
    pub definition: OmxPortDefinition,
    pub fmt: EsFormat,
    pub frame_size: u32,
    pub frame_stride: u32,
    pub frame_stride_chroma_div: u32,
    pub buffers: Vec<OmxBufferHandle>,
    pub fifo: OmxFifo,
    pub format_param: OmxAudioFormatParam,
    pub reconfigure: bool,
    pub update_def: bool,
    pub direct: bool,
    pub flushed: bool,
}

impl OmxPort {
    pub fn new(dir: OmxDir) -> Self {
        Self {
            valid: false,
            dir,
            port_index: 0,
            definition: OmxPortDefinition {
                dir,
                ..OmxPortDefinition::default()
            },
            fmt: EsFormat::default(),
            frame_size: 0,
            frame_stride: 0,
            frame_stride_chroma_div: 0,
            buffers: Vec::new(),
            fifo: OmxFifo::new(),
            format_param: OmxAudioFormatParam::default(),
            reconfigure: false,
            update_def: false,
            direct: false,
            flushed: true,
        }
    }
}

// ============================================================================
// OpenMAX IL Component & Core Backend Traits
// ============================================================================

/// Safe Rust abstraction over an instantiated OpenMAX IL component (`OMX_HANDLETYPE`).
pub trait OmxComponentBackend: Send {
    fn component_role_enum(&self, index: u32) -> OmxResult<String>;
    fn get_state(&self) -> OmxResult<OmxState>;
    fn send_command(
        &mut self,
        cmd: OmxCommand,
        param1: u32,
        in_fifo: &OmxFifo,
        out_fifo: &OmxFifo,
        event_sink: &OmxEventQueue,
    ) -> OmxResult<()>;
    fn get_parameter(&mut self, index: OmxIndex, port_index: u32) -> OmxResult<OmxParam>;
    fn set_parameter(&mut self, index: OmxIndex, param: &OmxParam) -> OmxResult<()>;
    fn get_config(&mut self, index: OmxIndex, port_index: u32) -> OmxResult<OmxParam>;
    fn set_config(&mut self, index: OmxIndex, param: &OmxParam) -> OmxResult<()>;
    fn get_extension_index(&self, name: &str) -> OmxResult<u32>;
    fn allocate_buffer(&mut self, port_index: u32, size: u32) -> OmxResult<OmxBufferHandle>;
    fn use_buffer(
        &mut self,
        port_index: u32,
        size: u32,
        direct_hint: bool,
    ) -> OmxResult<OmxBufferHandle>;
    fn free_buffer(&mut self, port_index: u32, buffer: &OmxBufferHandle) -> OmxResult<()>;
    fn empty_this_buffer(
        &mut self,
        buffer: OmxBufferHandle,
        in_fifo: &OmxFifo,
        out_fifo: &OmxFifo,
        event_queue: &OmxEventQueue,
    ) -> OmxResult<()>;
    fn fill_this_buffer(
        &mut self,
        buffer: OmxBufferHandle,
        out_fifo: &OmxFifo,
    ) -> OmxResult<()>;
}

/// Safe Rust abstraction over the OpenMAX IL core (`omxil_core.h`).
pub trait OmxCoreBackend: Send {
    fn init_core(&mut self) -> VlcResult<()>;
    fn deinit_core(&mut self);
    fn create_components_list(&mut self, role: &str) -> Vec<String>;
    fn get_handle(&mut self, component_name: &str) -> OmxResult<Box<dyn OmxComponentBackend>>;
    fn free_handle(&mut self, component: Box<dyn OmxComponentBackend>) -> OmxResult<()>;
}

// ============================================================================
// Format Mapping, Quirks, Blacklist, and Bitstream Conversion Helpers
// ============================================================================

struct VideoFormatEntry {
    fourcc: VlcFourcc,
    omx_codec: OmxVideoCoding,
    role: &'static str,
}

const VIDEO_FORMAT_TABLE: &[VideoFormatEntry] = &[
    VideoFormatEntry {
        fourcc: VLC_CODEC_MPGV,
        omx_codec: OmxVideoCoding::Mpeg2,
        role: "video_decoder.mpeg2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MP4V,
        omx_codec: OmxVideoCoding::Mpeg4,
        role: "video_decoder.mpeg4",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_HEVC,
        omx_codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.hevc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H264,
        omx_codec: OmxVideoCoding::Avc,
        role: "video_decoder.avc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H263,
        omx_codec: OmxVideoCoding::H263,
        role: "video_decoder.h263",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV1,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv1",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV2,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV3,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VC1,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_decoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        omx_codec: OmxVideoCoding::Mjpeg,
        role: "video_decoder.jpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        omx_codec: OmxVideoCoding::Mjpeg,
        role: "video_decoder.mjpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV10,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV20,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV30,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV40,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_decoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VP8,
        omx_codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.vp8",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_VP9,
        omx_codec: OmxVideoCoding::AutoDetect,
        role: "video_decoder.vp9",
    },
];

const VIDEO_ENC_FORMAT_TABLE: &[VideoFormatEntry] = &[
    VideoFormatEntry {
        fourcc: VLC_CODEC_MPGV,
        omx_codec: OmxVideoCoding::Mpeg2,
        role: "video_encoder.mpeg2",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MP4V,
        omx_codec: OmxVideoCoding::Mpeg4,
        role: "video_encoder.mpeg4",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H264,
        omx_codec: OmxVideoCoding::Avc,
        role: "video_encoder.avc",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_H263,
        omx_codec: OmxVideoCoding::H263,
        role: "video_encoder.h263",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV1,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV2,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_WMV3,
        omx_codec: OmxVideoCoding::Wmv,
        role: "video_encoder.wmv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_MJPG,
        omx_codec: OmxVideoCoding::Mjpeg,
        role: "video_encoder.jpeg",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV10,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV20,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV30,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
    VideoFormatEntry {
        fourcc: VLC_CODEC_RV40,
        omx_codec: OmxVideoCoding::Rv,
        role: "video_encoder.rv",
    },
];

struct AudioFormatEntry {
    fourcc: VlcFourcc,
    omx_codec: OmxAudioCoding,
    role: &'static str,
}

const AUDIO_FORMAT_TABLE: &[AudioFormatEntry] = &[
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_NB,
        omx_codec: OmxAudioCoding::Amr,
        role: "audio_decoder.amrnb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_WB,
        omx_codec: OmxAudioCoding::Amr,
        role: "audio_decoder.amrwb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP4A,
        omx_codec: OmxAudioCoding::Aac,
        role: "audio_decoder.aac",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_S16N,
        omx_codec: OmxAudioCoding::Pcm,
        role: "audio_decoder.pcm",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP3,
        omx_codec: OmxAudioCoding::Mp3,
        role: "audio_decoder.mp3",
    },
];

const AUDIO_ENC_FORMAT_TABLE: &[AudioFormatEntry] = &[
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_NB,
        omx_codec: OmxAudioCoding::Amr,
        role: "audio_encoder.amrnb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_AMR_WB,
        omx_codec: OmxAudioCoding::Amr,
        role: "audio_encoder.amrwb",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_MP4A,
        omx_codec: OmxAudioCoding::Aac,
        role: "audio_encoder.aac",
    },
    AudioFormatEntry {
        fourcc: VLC_CODEC_S16N,
        omx_codec: OmxAudioCoding::Pcm,
        role: "audio_encoder.pcm",
    },
];

struct ChromaFormatEntry {
    fourcc: VlcFourcc,
    omx_color: OmxColorFormat,
    size_mul: u32,
    line_mul: u32,
    line_chroma_div: u32,
}

const CHROMA_FORMAT_TABLE: &[ChromaFormatEntry] = &[
    ChromaFormatEntry {
        fourcc: VLC_CODEC_I420,
        omx_color: OmxColorFormat::Yuv420Planar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 2,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_I420,
        omx_color: OmxColorFormat::Yuv420PackedPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 2,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        omx_color: OmxColorFormat::Yuv420SemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV21,
        omx_color: OmxColorFormat::QcomYvu420SemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        omx_color: OmxColorFormat::TiYuv420PackedSemiPlanar,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        omx_color: OmxColorFormat::QomxYuv420PackedSemiPlanar64x32Tile2m8ka,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_NV12,
        omx_color: OmxColorFormat::QcomYuv420PackedSemiPlanar32m,
        size_mul: 3,
        line_mul: 1,
        line_chroma_div: 1,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_YUYV,
        omx_color: OmxColorFormat::YCbYCr,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_YVYU,
        omx_color: OmxColorFormat::YCrYCb,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_UYVY,
        omx_color: OmxColorFormat::CbYCrY,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
    ChromaFormatEntry {
        fourcc: VLC_CODEC_VYUY,
        omx_color: OmxColorFormat::CrYCbY,
        size_mul: 4,
        line_mul: 2,
        line_chroma_div: 0,
    },
];

pub fn get_omx_video_format(es: &EsFormat) -> OmxVideoCoding {
    if es.cat != EsCategory::Video {
        return OmxVideoCoding::Unused;
    }
    for entry in VIDEO_FORMAT_TABLE {
        if entry.fourcc == es.codec {
            if (es.codec == VLC_CODEC_VP8 || es.codec == VLC_CODEC_VP9) && es.has_vpx_alpha() {
                continue;
            }
            return entry.omx_codec;
        }
    }
    OmxVideoCoding::Unused
}

pub fn get_vlc_video_format(omx_codec: OmxVideoCoding) -> Option<VlcFourcc> {
    if omx_codec == OmxVideoCoding::Unused {
        return None;
    }
    VIDEO_FORMAT_TABLE
        .iter()
        .find(|e| e.omx_codec == omx_codec)
        .map(|e| e.fourcc)
}

pub fn get_omx_audio_format(fourcc: VlcFourcc) -> OmxAudioCoding {
    AUDIO_FORMAT_TABLE
        .iter()
        .find(|e| e.fourcc == fourcc)
        .map(|e| e.omx_codec)
        .unwrap_or(OmxAudioCoding::Unused)
}

pub fn omx_to_vlc_audio_format(omx_codec: OmxAudioCoding) -> Option<VlcFourcc> {
    if omx_codec == OmxAudioCoding::Unused {
        return None;
    }
    AUDIO_FORMAT_TABLE
        .iter()
        .find(|e| e.omx_codec == omx_codec)
        .map(|e| e.fourcc)
}

pub fn get_omx_role(es: &EsFormat, encode: bool) -> Option<&'static str> {
    if encode {
        return match es.cat {
            EsCategory::Video => VIDEO_ENC_FORMAT_TABLE
                .iter()
                .find(|e| e.fourcc == es.codec)
                .map(|e| e.role),
            EsCategory::Audio => AUDIO_ENC_FORMAT_TABLE
                .iter()
                .find(|e| e.fourcc == es.codec)
                .map(|e| e.role),
            _ => None,
        };
    }

    match es.cat {
        EsCategory::Video => VIDEO_FORMAT_TABLE
            .iter()
            .find(|e| {
                e.fourcc == es.codec
                    && !((es.codec == VLC_CODEC_VP8 || es.codec == VLC_CODEC_VP9)
                        && es.has_vpx_alpha())
            })
            .map(|e| e.role),
        EsCategory::Audio => AUDIO_FORMAT_TABLE
            .iter()
            .find(|e| e.fourcc == es.codec)
            .map(|e| e.role),
        _ => None,
    }
}

pub fn get_omx_chroma_format(fourcc: VlcFourcc) -> OmxColorFormat {
    CHROMA_FORMAT_TABLE
        .iter()
        .find(|e| e.fourcc == fourcc)
        .map(|e| e.omx_color)
        .unwrap_or(OmxColorFormat::Unused)
}

pub fn get_vlc_chroma_format(color: OmxColorFormat) -> Option<VlcFourcc> {
    if color == OmxColorFormat::Unused {
        return None;
    }
    CHROMA_FORMAT_TABLE
        .iter()
        .find(|e| e.omx_color == color)
        .map(|e| e.fourcc)
}

/// Computes aligned frame buffer size, stride, and chroma stride divisor (`GetVlcChromaSizes`).
pub fn get_vlc_chroma_sizes(fourcc: VlcFourcc, width: u32, height: u32) -> Option<(u32, u32, u32)> {
    let entry = CHROMA_FORMAT_TABLE.iter().find(|e| e.fourcc == fourcc)?;
    let w = width.checked_add(15)? & !0xFu32;
    let h = height.checked_add(15)? & !0xFu32;
    let size = w.checked_mul(h)?.checked_mul(entry.size_mul)? / 2;
    let pitch = w.checked_mul(entry.line_mul)?;
    Some((size, pitch, entry.line_chroma_div))
}

/// Checks Android component blacklist (`OMXCodec_IsBlacklisted`).
pub fn omx_codec_is_blacklisted(name: &str) -> bool {
    const BLACKLISTED_PREFIXES: &[&str] = &[
        "OMX.PV.",
        "OMX.google.",
        "OMX.ARICENT.",
        "OMX.SEC.WMV.Decoder",
        "OMX.SEC.MP3.Decoder",
        "OMX.MTK.VIDEO.DECODER.VC1",
        "OMX.SEC.vp8.dec",
    ];
    const BLACKLISTED_SUFFIXES: &[&str] = &[".secure", ".sw.dec"];

    BLACKLISTED_PREFIXES.iter().any(|p| name.starts_with(p))
        || BLACKLISTED_SUFFIXES
            .iter()
            .any(|s| name.len() > s.len() && name.ends_with(s))
}

/// Computes component & codec quirks (`OMXCodec_GetQuirks`).
pub fn omx_codec_get_quirks(cat: EsCategory, codec: VlcFourcc, name: &str) -> u32 {
    const QUIRKS_PREFIXES: &[(&str, u32)] = &[
        ("OMX.MTK.VIDEO.DECODER.MPEG4", OMXCODEC_QUIRKS_NEED_CSD),
        ("OMX.Marvell", OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS),
        ("OMX.SEC.avc.dec", OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING),
        ("OMX.SEC.avcdec", OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING),
        ("OMX.SEC.MPEG4.Decoder", OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING),
        ("OMX.SEC.mpeg4.dec", OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING),
        ("OMX.SEC.vc1.dec", OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING),
        (
            "OMX.amlogic.avc.decoder.awesome",
            OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED,
        ),
    ];

    let mut quirks = OMXCODEC_NO_QUIRKS;
    match cat {
        EsCategory::Video => {
            if codec == VLC_CODEC_H264 || codec == VLC_CODEC_VC1 {
                quirks |= OMXCODEC_QUIRKS_NEED_CSD;
            }
        }
        EsCategory::Audio => {
            if codec == VLC_CODEC_VORBIS || codec == VLC_CODEC_MP4A {
                quirks |= OMXCODEC_QUIRKS_NEED_CSD;
            }
        }
        _ => {}
    }

    for &(prefix, q) in QUIRKS_PREFIXES {
        if name.starts_with(prefix) {
            quirks |= q;
        }
    }
    quirks
}

// ============================================================================
// H.264 / HEVC / WMV3 Bitstream & Picture Copy Helpers
// ============================================================================

/// Checks whether extradata is an ISO/IEC 14496-15 `avcC` record (`h264_isavcC`).
#[inline]
pub fn h264_is_avcc(extra: &[u8]) -> bool {
    extra.len() >= 7 && extra[0] == 1
}

/// Extracts `(profile, level, nal_size_length)` from H.264 `avcC` extradata (`h264_get_profile_level`).
pub fn h264_get_profile_level(fmt: &EsFormat) -> Option<(u8, u8, u8)> {
    if !h264_is_avcc(&fmt.extra) {
        return None;
    }
    let profile = fmt.extra[1];
    let level = fmt.extra[3];
    let nal_size_length = (fmt.extra[4] & 0x03) + 1;
    Some((profile, level, nal_size_length))
}

/// Converts `avcC` extradata SPS/PPS records to Annex B byte-stream (`h264_avcC_to_AnnexB_NAL`).
pub fn h264_avcc_to_annexb_nal(extra: &[u8]) -> Option<Vec<u8>> {
    if !h264_is_avcc(extra) {
        return None;
    }
    let mut out = Vec::with_capacity(extra.len() + 16);
    let mut pos = 5usize;

    let num_sps = (extra[pos] & 0x1F) as usize;
    pos += 1;
    for _ in 0..num_sps {
        if pos + 2 > extra.len() {
            return None;
        }
        let nal_len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
        pos += 2;
        if pos + nal_len > extra.len() {
            return None;
        }
        out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        out.extend_from_slice(&extra[pos..pos + nal_len]);
        pos += nal_len;
    }

    if pos >= extra.len() {
        return None;
    }
    let num_pps = extra[pos] as usize;
    pos += 1;
    for _ in 0..num_pps {
        if pos + 2 > extra.len() {
            return None;
        }
        let nal_len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
        pos += 2;
        if pos + nal_len > extra.len() {
            return None;
        }
        out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        out.extend_from_slice(&extra[pos..pos + nal_len]);
        pos += nal_len;
    }

    Some(out)
}

/// Converts AVC length-prefixed NAL units to Annex B start codes in-place (`h264_AVC_to_AnnexB`).
pub fn h264_avc_to_annexb(buf: &mut [u8], nal_length_size: u8) {
    if nal_length_size == 0 || nal_length_size > 4 {
        return;
    }
    let len_size = nal_length_size as usize;
    if len_size == 4 {
        let mut pos = 0usize;
        while pos + 4 <= buf.len() {
            let nal_len =
                u32::from_be_bytes([buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]]) as usize;
            buf[pos] = 0x00;
            buf[pos + 1] = 0x00;
            buf[pos + 2] = 0x00;
            buf[pos + 3] = 0x01;
            pos += 4;
            if nal_len > buf.len().saturating_sub(pos) {
                break;
            }
            pos += nal_len;
        }
    } else if len_size == 3 {
        let mut pos = 0usize;
        while pos + 3 <= buf.len() {
            let nal_len = ((buf[pos] as usize) << 16)
                | ((buf[pos + 1] as usize) << 8)
                | (buf[pos + 2] as usize);
            buf[pos] = 0x00;
            buf[pos + 1] = 0x00;
            buf[pos + 2] = 0x01;
            pos += 3;
            if nal_len > buf.len().saturating_sub(pos) {
                break;
            }
            pos += nal_len;
        }
    }
}

/// Converts HEVC `hvcC` extradata to Annex B byte-stream and returns `(annexb, nal_size_length)` (`hevc_hvcC_to_AnnexB_NAL`).
pub fn hevc_hvcc_to_annexb_nal(extra: &[u8]) -> Option<(Vec<u8>, u8)> {
    if extra.len() < 23 || extra[0] != 1 {
        return None;
    }
    let nal_size_length = (extra[21] & 0x03) + 1;
    let num_arrays = extra[22] as usize;
    let mut pos = 23usize;
    let mut out = Vec::with_capacity(extra.len() + 16);

    for _ in 0..num_arrays {
        if pos + 3 > extra.len() {
            return None;
        }
        let _nal_type = extra[pos] & 0x3F;
        let num_nalus = u16::from_be_bytes([extra[pos + 1], extra[pos + 2]]) as usize;
        pos += 3;
        for _ in 0..num_nalus {
            if pos + 2 > extra.len() {
                return None;
            }
            let nal_len = u16::from_be_bytes([extra[pos], extra[pos + 1]]) as usize;
            pos += 2;
            if pos + nal_len > extra.len() {
                return None;
            }
            out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            out.extend_from_slice(&extra[pos..pos + nal_len]);
            pos += nal_len;
        }
    }

    Some((out, nal_size_length))
}

/// Builds the 36-byte VC-1 Simple/Main (`WMV3`) sequence config header (Table 265, OMX IL 1.2.0 spec).
pub fn build_wmv3_sequence_header(extra: &[u8], width: u32, height: u32) -> Option<[u8; 36]> {
    if extra.len() < 4 {
        return None;
    }
    let mut seq = [
        0xff, 0xff, 0xff, 0xc5, // numframes=ffffff, marker byte
        0x04, 0x00, 0x00, 0x00, // marker byte
        0x00, 0x00, 0x00, 0x00, // struct C, almost equal to p_extra
        0x00, 0x00, 0x00, 0x00, // struct A, vert size
        0x00, 0x00, 0x00, 0x00, // struct A, horiz size
        0x0c, 0x00, 0x00, 0x00, // marker byte
        0xff, 0xff, 0x00, 0x80, // struct B, level=4, cbr=0, hrd_buffer=ffff
        0xff, 0xff, 0x00, 0x00, // struct B, hrd_rate=ffff
        0xff, 0xff, 0xff, 0xff, // struct B, framerate=ffffffff
    ];
    seq[8..12].copy_from_slice(&extra[..4]);
    let profile = seq[8] >> 6;
    seq[8] = (seq[8] & 0x0F) | (profile << 4);
    seq[12..16].copy_from_slice(&height.to_le_bytes());
    seq[16..20].copy_from_slice(&width.to_le_bytes());
    Some(seq)
}

/// Copies an OMX output buffer into a VLC `OmxPicture` (`CopyOmxPicture`).
pub fn copy_omx_picture(
    color_format: OmxColorFormat,
    pic: &mut OmxPicture,
    slice_height: u32,
    src_stride: u32,
    src: &[u8],
    chroma_div: u32,
) {
    let _ = color_format;
    let mut stride = src_stride as usize;
    let mut src_offset = 0usize;
    let slice_h = slice_height as usize;

    for (plane_idx, plane) in pic.planes.iter_mut().enumerate() {
        if plane_idx == 1 && chroma_div != 0 {
            stride /= chroma_div as usize;
        }
        let copy_w = plane.visible_pitch.min(stride).min(plane.pitch);
        for line in 0..plane.visible_lines {
            let s_start = src_offset + line * stride;
            let d_start = line * plane.pitch;
            if s_start + copy_w <= src.len() && d_start + copy_w <= plane.pixels.len() {
                plane.pixels[d_start..d_start + copy_w]
                    .copy_from_slice(&src[s_start..s_start + copy_w]);
            }
        }
        src_offset += stride * plane.visible_lines;

        if plane_idx == 0 && slice_h > plane.visible_lines {
            src_offset += stride * (slice_h - plane.visible_lines);
        } else if plane_idx > 0 && (slice_h / 2) > plane.visible_lines {
            src_offset += stride * (slice_h / 2 - plane.visible_lines);
        }
    }
}

/// Copies a VLC `OmxPicture` into an OMX input buffer (`CopyVlcPicture`).
pub fn copy_vlc_picture(
    out_frame_stride: u32,
    in_chroma_div: u32,
    header: &mut OmxBufferHeader,
    pic: &OmxPicture,
) {
    let mut dst_stride = out_frame_stride as usize;
    let mut dst_offset = header.offset as usize;

    for (plane_idx, plane) in pic.planes.iter().enumerate() {
        if plane_idx == 1 && in_chroma_div != 0 {
            dst_stride /= in_chroma_div as usize;
        }
        let copy_w = plane.visible_pitch.min(dst_stride).min(plane.pitch);
        for line in 0..plane.visible_lines {
            let s_start = line * plane.pitch;
            let d_start = dst_offset + line * dst_stride;
            if s_start + copy_w <= plane.pixels.len() && d_start + copy_w <= header.buffer.len() {
                header.buffer[d_start..d_start + copy_w]
                    .copy_from_slice(&plane.pixels[s_start..s_start + copy_w]);
            }
        }
        dst_offset += dst_stride * plane.visible_lines;
    }
}

// ============================================================================
// Decoder / Encoder System State (`decoder_sys_t` + Module Callbacks)
// ============================================================================

/// Configuration options controlling platform-specific branches from `omxil.c`.
#[derive(Debug, Clone, Default)]
pub struct OmxPlatformConfig {
    /// Emulates `#ifdef __ANDROID__` component blacklisting and 2-port fallback.
    pub android_mode: bool,
    /// Emulates `#ifdef RPI_OMX` stride/sliceHeight clearing for `OMX.broadcom.video_decode`.
    pub rpi_omx: bool,
    /// Optional limit on empty decode iterations when mock queues provide no buffers synchronously.
    pub max_decode_attempts: Option<usize>,
}

/// Main OpenMAX IL decoder/encoder session state (`decoder_sys_t`).
pub struct OmxIlModule {
    pub core: Box<dyn OmxCoreBackend>,
    pub component: Option<Box<dyn OmxComponentBackend>>,
    pub encode: bool,
    pub component_name: String,
    pub components_list: Vec<String>,
    pub quirks: u32,
    pub event_queue: OmxEventQueue,
    pub in_port: OmxPort,
    pub out_port: OmxPort,
    pub error: bool,
    pub aspect_ratio_handled: bool,
    pub end_date: VlcDate,
    pub nal_size_length: u8,
    pub use_pts: bool,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub queued_video: Vec<OmxPicture>,
    pub queued_audio: Vec<VlcFrame>,
    pub logs: Vec<String>,
    pub platform: OmxPlatformConfig,
    core_initialized: bool,
}

impl OmxIlModule {
    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }

    /// Mirrors `OpenDecoder`.
    pub fn open_decoder(
        core: Box<dyn OmxCoreBackend>,
        fmt_in: EsFormat,
        platform: OmxPlatformConfig,
    ) -> VlcResult<Self> {
        if get_omx_role(&fmt_in, false).is_none() {
            return Err(VlcError::Unsupported(format!(
                "unsupported OMX decoder role for {}",
                fmt_in.codec
            )));
        }
        Self::open_generic(core, fmt_in, EsFormat::default(), false, platform)
    }

    /// Mirrors `OpenEncoder`.
    pub fn open_encoder(
        core: Box<dyn OmxCoreBackend>,
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        platform: OmxPlatformConfig,
    ) -> VlcResult<Self> {
        if get_omx_role(&fmt_out, true).is_none() {
            return Err(VlcError::Unsupported(format!(
                "unsupported OMX encoder role for {}",
                fmt_out.codec
            )));
        }
        Self::open_generic(core, fmt_in, fmt_out, true, platform)
    }

    /// Mirrors `OpenGeneric`.
    pub fn open_generic(
        mut core: Box<dyn OmxCoreBackend>,
        fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        encode: bool,
        platform: OmxPlatformConfig,
    ) -> VlcResult<Self> {
        core.init_core()?;

        if !encode {
            fmt_out.cat = fmt_in.cat;
            fmt_out.video = fmt_in.video.clone();
            fmt_out.audio = fmt_in.audio.clone();
            fmt_out.codec = VlcFourcc::default();
            if fmt_out.video.sar_num == 0 {
                fmt_out.video.sar_num = 1;
            }
            if fmt_out.video.sar_den == 0 {
                fmt_out.video.sar_den = 1;
            }
        }

        let mut in_port = OmxPort::new(OmxDir::Input);
        in_port.fmt = fmt_in.clone();
        let mut out_port = OmxPort::new(OmxDir::Output);
        out_port.fmt = fmt_out.clone();

        let mut module = Self {
            core,
            component: None,
            encode,
            component_name: String::new(),
            components_list: Vec::new(),
            quirks: OMXCODEC_NO_QUIRKS,
            event_queue: OmxEventQueue::new(),
            in_port,
            out_port,
            error: false,
            aspect_ratio_handled: false,
            end_date: VlcDate::default(),
            nal_size_length: 0,
            use_pts: true,
            fmt_in,
            fmt_out,
            queued_video: Vec::new(),
            queued_audio: Vec::new(),
            logs: Vec::new(),
            platform,
            core_initialized: true,
        };

        let role_fmt = if module.encode {
            &module.fmt_out
        } else {
            &module.fmt_in
        };
        let role = match get_omx_role(role_fmt, module.encode) {
            Some(r) => r,
            None => {
                module.close_generic();
                return Err(VlcError::Generic("missing OMX role".into()));
            }
        };

        module.components_list = module.core.create_components_list(role);
        if module.components_list.is_empty() {
            module.log(format!(
                "couldn't find an omx component for codec {}",
                module.fmt_in.codec
            ));
            module.close_generic();
            return Err(VlcError::NotFound(format!(
                "no OMX component for {}",
                module.fmt_in.codec
            )));
        }

        let mut init_err = OmxError::Undefined;
        let candidates = module.components_list.clone();
        for name in candidates {
            if module.platform.android_mode && omx_codec_is_blacklisted(&name) {
                continue;
            }
            match module.initialise_component(&name) {
                Ok(()) => {
                    init_err = OmxError::None;
                    break;
                }
                Err(e) => {
                    init_err = e;
                }
            }
        }
        if init_err != OmxError::None {
            module.log("no component could be initialised");
            module.close_generic();
            return Err(init_err.into());
        }

        // Move component to Idle then Executing state
        let res = (|| -> OmxResult<()> {
            if let Some(comp) = module.component.as_mut() {
                comp.send_command(
                    OmxCommand::StateSet,
                    OmxState::Idle as u32,
                    &module.in_port.fifo,
                    &module.out_port.fifo,
                    &module.event_queue,
                )?;
            }
            module.allocate_buffers(OmxDir::Input)?;
            module.allocate_buffers(OmxDir::Output)?;
            module
                .event_queue
                .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)?;

            if let Some(comp) = module.component.as_mut() {
                comp.send_command(
                    OmxCommand::StateSet,
                    OmxState::Executing as u32,
                    &module.in_port.fifo,
                    &module.out_port.fifo,
                    &module.event_queue,
                )?;
            }
            module
                .event_queue
                .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)?;
            Ok(())
        })();

        if let Err(e) = res {
            module.log(format!("failed transitioning to Executing: {e}"));
            module.close_generic();
            return Err(e.into());
        }

        // Send codec configuration data
        if !module.fmt_in.extra.is_empty() {
            if let Some(header_handle) = module.in_port.fifo.get_timeout(OMX_EVENT_WAIT_TIMEOUT) {
                let mut config_ok = true;
                {
                    let mut header = header_handle.lock().map_err(|_| {
                        VlcError::Generic("mutex poisoned on codec config buffer".into())
                    })?;
                    header.filled_len = module.fmt_in.extra.len() as u32;

                    if module.nal_size_length != 0
                        && !module.in_port.direct
                        && h264_is_avcc(&module.fmt_in.extra)
                    {
                        if let Some(annexb) = h264_avcc_to_annexb_nal(&module.fmt_in.extra) {
                            if annexb.len() > header.alloc_len as usize {
                                module.log(format!(
                                    "buffer too small ({},{})",
                                    annexb.len(),
                                    header.alloc_len
                                ));
                                config_ok = false;
                            } else {
                                header.buffer[..annexb.len()].copy_from_slice(&annexb);
                                header.filled_len = annexb.len() as u32;
                            }
                        } else {
                            module.log("h264_avcC_to_AnnexB_NAL() failed");
                            config_ok = false;
                        }
                    } else if module.fmt_in.codec == VLC_CODEC_HEVC && !module.in_port.direct {
                        if let Some((annexb, nal_len)) =
                            hevc_hvcc_to_annexb_nal(&module.fmt_in.extra)
                        {
                            module.nal_size_length = nal_len;
                            if annexb.len() > header.alloc_len as usize {
                                module.log(format!(
                                    "buffer too small ({},{})",
                                    annexb.len(),
                                    header.alloc_len
                                ));
                                config_ok = false;
                            } else {
                                header.buffer[..annexb.len()].copy_from_slice(&annexb);
                                header.filled_len = annexb.len() as u32;
                            }
                        } else {
                            module.log("hevc_hvcC_to_AnnexB_NAL() failed");
                            config_ok = false;
                        }
                    } else if module.in_port.direct {
                        let backup = std::mem::take(&mut header.buffer);
                        header.output_port_private = Some(backup);
                        header.buffer = module.fmt_in.extra.clone();
                    } else if module.fmt_in.codec == VLC_CODEC_WMV3
                        && module.fmt_in.extra.len() >= 4
                        && header.alloc_len >= 36
                    {
                        if let Some(seq) = build_wmv3_sequence_header(
                            &module.fmt_in.extra,
                            module.fmt_in.video.width,
                            module.fmt_in.video.height,
                        ) {
                            header.filled_len = seq.len() as u32;
                            header.buffer[..seq.len()].copy_from_slice(&seq);
                        }
                    } else {
                        let copy_len = header.filled_len.min(header.alloc_len) as usize;
                        header.filled_len = copy_len as u32;
                        header.buffer[..copy_len]
                            .copy_from_slice(&module.fmt_in.extra[..copy_len]);
                    }

                    header.offset = 0;
                    header.flags = OMX_BUFFERFLAG_CODECCONFIG | OMX_BUFFERFLAG_ENDOFFRAME;
                }

                if !config_ok {
                    module.close_generic();
                    return Err(VlcError::Generic("codec config preparation failed".into()));
                }

                if let Some(comp) = module.component.as_mut() {
                    let _ = comp.empty_this_buffer(
                        header_handle,
                        &module.in_port.fifo,
                        &module.out_port.fifo,
                        &module.event_queue,
                    );
                }
            } else {
                module.close_generic();
                return Err(VlcError::Timeout);
            }
        }

        if let Err(e) = module.get_port_definition(OmxDir::Output) {
            module.log(format!("GetPortDefinition failed: {e}"));
            module.close_generic();
            return Err(e.into());
        }
        module.fmt_out = module.out_port.fmt.clone();

        if module.error {
            module.close_generic();
            return Err(VlcError::Generic("OMX decoder entered error state".into()));
        }

        if !module.use_pts {
            module.log(format!(
                "using dts timestamp mode for {}",
                module.component_name
            ));
        }

        Ok(module)
    }

    /// Mirrors `ImplementationSpecificWorkarounds`.
    pub fn implementation_specific_workarounds(&mut self, dir: OmxDir) -> OmxResult<()> {
        let port = match dir {
            OmxDir::Input => &mut self.in_port,
            OmxDir::Output => &mut self.out_port,
        };
        let def = &mut port.definition;
        let fmt = &mut port.fmt;

        let mut profile = 0xFFu8;
        let mut level = 0xFFu8;

        if fmt.cat == EsCategory::Video && def.dir == OmxDir::Input && fmt.codec == VLC_CODEC_H264
        {
            if let Some((p, l, nal_len)) = h264_get_profile_level(&self.fmt_in) {
                profile = p;
                level = l;
                self.nal_size_length = nal_len;
            }
        }

        if self.component_name == "OMX.TI.Video.Decoder" {
            if fmt.cat == EsCategory::Video
                && def.dir == OmxDir::Input
                && fmt.codec == VLC_CODEC_H264
                && (profile != PROFILE_H264_BASELINE || level > 30)
            {
                self.logs.push(format!(
                    "h264 profile/level not supported (0x{profile:x}, 0x{level:x})"
                ));
                return Err(OmxError::NotImplemented);
            }

            if fmt.cat == EsCategory::Video
                && def.dir == OmxDir::Output
                && fmt.codec == VLC_CODEC_I420
            {
                // I420 xvideo is slow on OMAP
                def.video.color_format = OmxColorFormat::CbYCrY;
                let chroma = get_vlc_chroma_format(def.video.color_format)
                    .ok_or(OmxError::BadParameter)?;
                fmt.codec = chroma;
                fmt.video.chroma = chroma;
                let (size, stride, chroma_div) =
                    get_vlc_chroma_sizes(chroma, def.video.frame_width, def.video.frame_height)
                        .ok_or(OmxError::BadParameter)?;
                port.frame_size = size;
                port.frame_stride = stride;
                port.frame_stride_chroma_div = chroma_div;
                def.video.stride = stride as i32;
                def.buffer_size = size;
            }
        } else if self.component_name == "OMX.st.video_encoder" {
            if fmt.cat == EsCategory::Video {
                // Bellagio's encoder doesn't encode the framerate in Q16
                def.video.x_framerate >>= 16;
            }
        } else if self.platform.rpi_omx && self.component_name == "OMX.broadcom.video_decode" {
            def.video.stride = 0;
            def.video.slice_height = 0;
        }

        Ok(())
    }

    /// Mirrors `SetPortDefinition`.
    pub fn set_port_definition(&mut self, dir: OmxDir) -> OmxResult<()> {
        let port_index = self.port(dir).port_index;
        let param = self
            .component
            .as_mut()
            .ok_or(OmxError::InvalidComponent)?
            .get_parameter(OmxIndex::ParamPortDefinition, port_index)?;

        let mut def = match param {
            OmxParam::PortDefinition(d) => d,
            _ => return Err(OmxError::BadParameter),
        };

        {
            let port = match dir {
                OmxDir::Input => &mut self.in_port,
                OmxDir::Output => &mut self.out_port,
            };
            let fmt = &mut port.fmt;

            match fmt.cat {
                EsCategory::Video => {
                    def.video.frame_width = fmt.video.width;
                    def.video.frame_height = fmt.video.height;
                    if def.video.compression_format == OmxVideoCoding::Unused {
                        def.video.stride = def.video.frame_width as i32;
                    }
                    if fmt.video.frame_rate > 0 && fmt.video.frame_rate_base > 0 {
                        def.video.x_framerate =
                            (fmt.video.frame_rate << 16) / fmt.video.frame_rate_base;
                    }

                    if def.dir == OmxDir::Input || self.encode {
                        if def.dir == OmxDir::Input && self.encode {
                            def.buffer_size =
                                def.video.frame_width * def.video.frame_height * 2;
                        }
                        port.frame_size = def.buffer_size;

                        def.video.compression_format = get_omx_video_format(fmt);
                        if def.video.compression_format == OmxVideoCoding::Unused {
                            def.video.color_format = get_omx_chroma_format(fmt.codec);
                            if def.video.color_format == OmxColorFormat::Unused {
                                return Err(OmxError::NotImplemented);
                            }
                            let (size, stride, chroma_div) = get_vlc_chroma_sizes(
                                fmt.codec,
                                def.video.frame_width,
                                def.video.frame_height,
                            )
                            .ok_or(OmxError::BadParameter)?;
                            port.frame_size = size;
                            port.frame_stride = stride;
                            port.frame_stride_chroma_div = chroma_div;
                            def.video.stride = stride as i32;
                            def.buffer_size = size;
                        }
                    } else {
                        let codec = get_vlc_chroma_format(def.video.color_format)
                            .ok_or(OmxError::NotImplemented)?;
                        fmt.codec = codec;
                        let (size, stride, chroma_div) = get_vlc_chroma_sizes(
                            codec,
                            def.video.frame_width,
                            def.video.frame_height,
                        )
                        .ok_or(OmxError::BadParameter)?;
                        port.frame_size = size;
                        port.frame_stride = stride;
                        port.frame_stride_chroma_div = chroma_div;
                        def.video.stride = stride as i32;
                        if port.frame_size > def.buffer_size {
                            def.buffer_size = port.frame_size;
                        }
                    }
                }
                EsCategory::Audio => {
                    port.frame_size = def.buffer_size;
                    if def.dir == OmxDir::Input {
                        def.audio.encoding = get_omx_audio_format(fmt.codec);
                        if def.audio.encoding == OmxAudioCoding::Unused {
                            return Err(OmxError::NotImplemented);
                        }
                    } else {
                        fmt.codec = omx_to_vlc_audio_format(def.audio.encoding)
                            .ok_or(OmxError::NotImplemented)?;
                    }
                }
                _ => return Err(OmxError::NotImplemented),
            }

            port.definition = def;
        }

        self.implementation_specific_workarounds(dir)?;

        let updated_def = self.port(dir).definition.clone();
        {
            let comp = self.component.as_mut().ok_or(OmxError::InvalidComponent)?;
            comp.set_parameter(
                OmxIndex::ParamPortDefinition,
                &OmxParam::PortDefinition(updated_def),
            )?;
            let readback = comp.get_parameter(OmxIndex::ParamPortDefinition, port_index)?;
            let mut def_back = match readback {
                OmxParam::PortDefinition(d) => d,
                _ => return Err(OmxError::BadParameter),
            };

            let port = match dir {
                OmxDir::Input => &mut self.in_port,
                OmxDir::Output => &mut self.out_port,
            };
            if port.frame_size > def_back.buffer_size {
                def_back.buffer_size = port.frame_size;
            }
            port.frame_size = def_back.buffer_size;

            if port.fmt.cat == EsCategory::Audio {
                let audio_param = OmxAudioFormatParam {
                    port_index: def_back.port_index,
                    encoding: def_back.audio.encoding,
                    channels: port.fmt.audio.channels,
                    sample_rate: port.fmt.audio.rate,
                    bitrate: port.fmt.bitrate,
                    bits_per_sample: port.fmt.audio.bits_per_sample,
                    block_align: port.fmt.audio.block_align,
                };
                port.format_param = audio_param.clone();
                if let Err(e) =
                    comp.set_parameter(OmxIndex::ParamAudioPcm, &OmxParam::Audio(audio_param))
                {
                    if def_back.dir == OmxDir::Input {
                        return Err(e);
                    }
                    self.logs
                        .push(format!("SetAudioParameters failed ({e}) on output port"));
                }
            }

            if self.component_name == "OMX.TI.DUCATI1.VIDEO.DECODER"
                && def_back.dir == OmxDir::Output
            {
                def_back.buffer_size *= 2;
            }

            let port_mut = match dir {
                OmxDir::Input => &mut self.in_port,
                OmxDir::Output => &mut self.out_port,
            };
            port_mut.definition = def_back;
        }

        Ok(())
    }

    /// Mirrors `UpdatePixelAspect`.
    pub fn update_pixel_aspect(&mut self) -> OmxResult<()> {
        if !self.component_name.starts_with("OMX.broadcom.") {
            return Err(OmxError::NotImplemented);
        }
        let out_index = self.out_port.port_index;
        let comp = self.component.as_mut().ok_or(OmxError::InvalidComponent)?;
        match comp.get_parameter(OmxIndex::BroadcomPixelAspectRatio, out_index) {
            Ok(OmxParam::Point(pt)) => {
                self.fmt_out.video.sar_num = pt.x.max(0) as u32;
                self.fmt_out.video.sar_den = pt.y.max(0) as u32;
                self.out_port.fmt.video.sar_num = self.fmt_out.video.sar_num;
                self.out_port.fmt.video.sar_den = self.fmt_out.video.sar_den;
                Ok(())
            }
            Ok(_) => Err(OmxError::BadParameter),
            Err(e) => {
                self.log("Failed to retrieve aspect ratio");
                Err(e)
            }
        }
    }

    /// Mirrors `AllocateBuffers`.
    pub fn allocate_buffers(&mut self, dir: OmxDir) -> OmxResult<()> {
        let (count, buf_size, port_index, direct) = {
            let port = self.port(dir);
            (
                port.definition.buffer_count_actual,
                port.definition.buffer_size,
                port.port_index,
                port.direct,
            )
        };

        let mut allocated = Vec::with_capacity(count as usize);
        let mut last_err = OmxError::None;
        {
            let comp = self.component.as_mut().ok_or(OmxError::InvalidComponent)?;
            for _ in 0..count {
                let res = if direct {
                    comp.use_buffer(port_index, buf_size, true)
                } else {
                    comp.allocate_buffer(port_index, buf_size)
                };
                match res {
                    Ok(buf) => allocated.push(buf),
                    Err(e) => {
                        last_err = e;
                        break;
                    }
                }
            }
        }

        let port = self.port_mut(dir);
        for buf in &allocated {
            port.fifo.put(Arc::clone(buf));
        }
        port.buffers = allocated;

        if last_err != OmxError::None {
            return Err(last_err);
        }
        Ok(())
    }

    /// Mirrors `FreeBuffers`.
    pub fn free_buffers(&mut self, dir: OmxDir) -> OmxResult<()> {
        let wait_count = self.port(dir).buffers.len();
        let mut collected = 0usize;
        while collected < wait_count {
            let Some(buf) = self.port(dir).fifo.get_timeout(OMX_EVENT_WAIT_TIMEOUT) else {
                break;
            };
            let is_sentinel = buf.lock().map(|g| g.is_sentinel).unwrap_or(false);
            if is_sentinel {
                continue;
            }
            collected += 1;
        }

        let (port_index, buffers) = {
            let port = self.port_mut(dir);
            (port.port_index, std::mem::take(&mut port.buffers))
        };

        let mut omx_err = OmxError::None;
        if let Some(comp) = self.component.as_mut() {
            for buf in &buffers {
                if let Ok(mut guard) = buf.lock() {
                    guard.app_private_picture = None;
                }
                if let Err(e) = comp.free_buffer(port_index, buf) {
                    omx_err = e;
                    break;
                }
            }
        }

        if omx_err != OmxError::None {
            self.log(format!("OMX_FreeBuffer failed ({omx_err}, {port_index})"));
        }
        Ok(())
    }

    /// Mirrors `GetPortDefinition`.
    pub fn get_port_definition(&mut self, dir: OmxDir) -> OmxResult<()> {
        let port_index = self.port(dir).port_index;
        let param = self
            .component
            .as_mut()
            .ok_or(OmxError::InvalidComponent)?
            .get_parameter(OmxIndex::ParamPortDefinition, port_index)?;

        let mut def = match param {
            OmxParam::PortDefinition(d) => d,
            _ => return Err(OmxError::BadParameter),
        };

        let cat = self.port(dir).fmt.cat;
        match cat {
            EsCategory::Video => {
                let mut fmt_width = def.video.frame_width;
                let mut fmt_height = def.video.frame_height;
                let fr = self.fmt_in.video.frame_rate;
                let fr_base = self.fmt_in.video.frame_rate_base;

                let crop_res = self
                    .component
                    .as_mut()
                    .ok_or(OmxError::InvalidComponent)?
                    .get_config(OmxIndex::ConfigCommonOutputCrop, def.port_index);
                if let Ok(OmxParam::OutputCrop(crop)) = crop_res {
                    if def.video.slice_height == 0 {
                        def.video.slice_height = def.video.frame_height;
                    }
                    if def.video.stride == 0 {
                        def.video.stride = def.video.frame_width as i32;
                    }
                    fmt_width = crop.width;
                    fmt_height = crop.height;
                    if def.video.color_format == OmxColorFormat::TiYuv420PackedSemiPlanar {
                        let top_half = (crop.top.max(0) as u32) / 2;
                        def.video.slice_height = def.video.slice_height.saturating_sub(top_half);
                    }
                }

                // Nexus One NV21 hack
                if def.video.color_format == OmxColorFormat::Yuv420Planar
                    && self.component_name.starts_with("OMX.qcom.video.decoder")
                {
                    def.video.color_format = OmxColorFormat::QcomYvu420SemiPlanar;
                }

                if (self.quirks & OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING) != 0 {
                    def.video.slice_height = 0;
                    def.video.stride = fmt_width as i32;
                }

                let mut codec = get_vlc_video_format(def.video.compression_format);
                let mut frame_size = self.port(dir).frame_size;
                let mut chroma_div = self.port(dir).frame_stride_chroma_div;
                if codec.is_none() {
                    let chroma = get_vlc_chroma_format(def.video.color_format)
                        .ok_or(OmxError::NotImplemented)?;
                    let (sz, _stride, cdiv) =
                        get_vlc_chroma_sizes(chroma, def.video.frame_width, def.video.frame_height)
                            .ok_or(OmxError::BadParameter)?;
                    codec = Some(chroma);
                    frame_size = sz;
                    chroma_div = cdiv;
                }

                if frame_size > def.buffer_size {
                    def.buffer_size = frame_size;
                }
                frame_size = def.buffer_size;

                {
                    let port = self.port_mut(dir);
                    port.fmt.video.width = fmt_width;
                    port.fmt.video.visible_width = fmt_width;
                    port.fmt.video.height = fmt_height;
                    port.fmt.video.visible_height = fmt_height;
                    port.fmt.video.frame_rate = fr;
                    port.fmt.video.frame_rate_base = fr_base;
                    if let Some(c) = codec {
                        port.fmt.codec = c;
                        port.fmt.video.chroma = c;
                    }
                    port.frame_size = frame_size;
                    port.frame_stride = def.video.stride.max(0) as u32;
                    port.frame_stride_chroma_div = chroma_div;
                    port.definition = def;
                }
                let _ = self.update_pixel_aspect();
            }
            EsCategory::Audio => {
                let codec = omx_to_vlc_audio_format(def.audio.encoding)
                    .ok_or(OmxError::NotImplemented)?;
                let audio_param = self
                    .component
                    .as_mut()
                    .ok_or(OmxError::InvalidComponent)?
                    .get_parameter(OmxIndex::ParamAudioPcm, def.port_index)?;
                let ap = match audio_param {
                    OmxParam::Audio(a) => a,
                    _ => return Err(OmxError::BadParameter),
                };

                {
                    let port = self.port_mut(dir);
                    port.fmt.codec = codec;
                    port.fmt.audio.channels = ap.channels;
                    port.fmt.audio.rate = ap.sample_rate;
                    port.fmt.bitrate = ap.bitrate;
                    port.fmt.audio.bits_per_sample = ap.bits_per_sample;
                    port.fmt.audio.block_align = ap.block_align;
                    if (ap.channels as usize) < VLC_CHAN_MAPS.len() {
                        port.fmt.audio.physical_channels = VLC_CHAN_MAPS[ap.channels as usize];
                    }
                    port.format_param = ap.clone();
                    port.definition = def;
                }
                self.end_date.init(ap.sample_rate, 1);
            }
            _ => return Err(OmxError::NotImplemented),
        }

        if dir == OmxDir::Output {
            self.fmt_out = self.out_port.fmt.clone();
        }
        Ok(())
    }

    /// Mirrors `InitialiseComponent`.
    pub fn initialise_component(&mut self, component_name: &str) -> OmxResult<()> {
        let mut comp = self.core.get_handle(component_name)?;
        self.component_name = component_name.to_string();

        let codec_for_quirks = if self.encode {
            self.fmt_out.codec
        } else {
            self.fmt_in.codec
        };
        let quirks = omx_codec_get_quirks(self.fmt_in.cat, codec_for_quirks, &self.component_name);
        if !self.encode && (quirks & OMXCODEC_QUIRKS_NEED_CSD) != 0 && self.fmt_in.extra.is_empty()
        {
            self.log("codec need CSD");
            let _ = self.core.free_handle(comp);
            return Err(OmxError::Undefined);
        }

        if let Ok(role_enum) = comp.component_role_enum(0) {
            self.log(format!(
                "loaded component {component_name} of role {role_enum}"
            ));
        } else {
            self.log(format!("loaded component {component_name}"));
        }

        let role_fmt = if self.encode {
            &self.fmt_out
        } else {
            &self.fmt_in
        };
        if let Some(role) = get_omx_role(role_fmt, self.encode) {
            let _ = comp.set_parameter(
                OmxIndex::ParamStandardComponentRole,
                &OmxParam::ComponentRole(role.to_string()),
            );
            if let Ok(OmxParam::ComponentRole(actual_role)) =
                comp.get_parameter(OmxIndex::ParamStandardComponentRole, OMX_ALL)
            {
                self.log(format!("component standard role set to {actual_role}"));
            }
        }

        let init_idx = if self.fmt_in.cat == EsCategory::Video {
            OmxIndex::ParamVideoInit
        } else {
            OmxIndex::ParamAudioInit
        };
        let port_param = match comp.get_parameter(init_idx, OMX_ALL) {
            Ok(OmxParam::PortInit(p)) => p,
            _ if self.platform.android_mode => OmxPortParam {
                ports: 2,
                start_port_number: 0,
            },
            _ => OmxPortParam {
                ports: 0,
                start_port_number: 0,
            },
        };

        for i in 0..port_param.ports {
            let idx = port_param.start_port_number + i;
            if let Ok(OmxParam::PortDefinition(def)) =
                comp.get_parameter(OmxIndex::ParamPortDefinition, idx)
            {
                let port = match def.dir {
                    OmxDir::Input => &mut self.in_port,
                    OmxDir::Output => &mut self.out_port,
                };
                port.valid = true;
                port.port_index = def.port_index;
                port.definition = def;
            }
        }

        if !self.in_port.valid || !self.out_port.valid {
            let _ = self.core.free_handle(comp);
            return Err(OmxError::InvalidComponent);
        }

        if self.component_name.starts_with("OMX.SEC.") && self.fmt_in.cat == EsCategory::Video {
            if let Ok(ext_idx) = comp.get_extension_index("OMX.SEC.index.ThumbnailMode") {
                if let Err(e) = comp.set_config(OmxIndex::Extension(ext_idx), &OmxParam::Bool(true))
                {
                    let _ = self.core.free_handle(comp);
                    return Err(e);
                }
            } else {
                let _ = comp.set_config(OmxIndex::VendorSetYuv420pMode, &OmxParam::Bool(true));
            }
        }

        if self.component_name.starts_with("OMX.broadcom.") {
            let notif = OmxConfigRequestCallback {
                port_index: self.out_port.port_index,
                index: OMX_INDEX_PARAM_BRCM_PIXEL_ASPECT_RATIO,
                enable: true,
            };
            if comp
                .set_parameter(
                    OmxIndex::BroadcomRequestCallback,
                    &OmxParam::RequestCallback(notif),
                )
                .is_ok()
            {
                self.log("Enabled aspect ratio notifications");
                self.aspect_ratio_handled = true;
            } else {
                self.log("Could not enable aspect ratio notifications");
            }
        }

        self.component = Some(comp);

        if let Err(e) = self.set_port_definition(OmxDir::Input) {
            self.deinitialise_component();
            return Err(e);
        }
        if let Err(e) = self.set_port_definition(OmxDir::Output) {
            self.deinitialise_component();
            return Err(e);
        }

        if self.component_name.starts_with("OMX.broadcom.")
            && self.in_port.fmt.codec == VLC_CODEC_H264
        {
            if let Some(c) = self.component.as_mut() {
                let _ = c.set_parameter(
                    OmxIndex::BroadcomVideoDecodeErrorConcealment,
                    &OmxParam::BrcmErrorConcealment(OmxParamBrcmErrorConcealment {
                        start_with_valid_frame: false,
                    }),
                );
            }
        }

        for dir in [OmxDir::Input, OmxDir::Output] {
            let (enabled, port_index) = {
                let p = self.port(dir);
                (p.definition.enabled, p.port_index)
            };
            if !enabled {
                if let Some(c) = self.component.as_mut() {
                    if let Err(e) = c.send_command(
                        OmxCommand::PortEnable,
                        port_index,
                        &self.in_port.fifo,
                        &self.out_port.fifo,
                        &self.event_queue,
                    ) {
                        self.deinitialise_component();
                        return Err(e);
                    }
                }
                if let Err(e) = self
                    .event_queue
                    .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)
                {
                    self.deinitialise_component();
                    return Err(e);
                }
            }
        }

        self.quirks = quirks;
        Ok(())
    }

    /// Mirrors `DeinitialiseComponent`.
    pub fn deinitialise_component(&mut self) -> OmxError {
        if self.component.is_none() {
            return OmxError::None;
        }

        let state = match self.component.as_ref().unwrap().get_state() {
            Ok(s) => s,
            Err(e) => {
                self.drain_stray_buffers();
                if let Some(c) = self.component.take() {
                    return self.core.free_handle(c).err().unwrap_or(e);
                }
                return e;
            }
        };

        if state == OmxState::Executing {
            if let Some(c) = self.component.as_mut() {
                if let Err(e) = c.send_command(
                    OmxCommand::StateSet,
                    OmxState::Idle as u32,
                    &self.in_port.fifo,
                    &self.out_port.fifo,
                    &self.event_queue,
                ) {
                    self.drain_stray_buffers();
                    if let Some(c) = self.component.take() {
                        let _ = self.core.free_handle(c);
                    }
                    return e;
                }
            }
            loop {
                match self
                    .event_queue
                    .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)
                {
                    Ok(ev) => {
                        if ev.data_1 == OmxCommand::StateSet as u32
                            && ev.data_2 == OmxState::Idle as u32
                        {
                            break;
                        }
                    }
                    Err(e) => {
                        self.drain_stray_buffers();
                        if let Some(c) = self.component.take() {
                            let _ = self.core.free_handle(c);
                        }
                        return e;
                    }
                }
            }
        }

        let state2 = self
            .component
            .as_ref()
            .and_then(|c| c.get_state().ok())
            .unwrap_or(OmxState::Invalid);

        if state2 == OmxState::Idle {
            if let Some(c) = self.component.as_mut() {
                let _ = c.send_command(
                    OmxCommand::StateSet,
                    OmxState::Loaded as u32,
                    &self.in_port.fifo,
                    &self.out_port.fifo,
                    &self.event_queue,
                );
            }
            let _ = self.free_buffers(OmxDir::Input);
            let _ = self.free_buffers(OmxDir::Output);
            let _ = self
                .event_queue
                .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT);
        }

        self.drain_stray_buffers();
        if let Some(c) = self.component.take() {
            match self.core.free_handle(c) {
                Ok(()) => OmxError::None,
                Err(e) => e,
            }
        } else {
            OmxError::None
        }
    }

    fn drain_stray_buffers(&mut self) {
        for dir in [OmxDir::Input, OmxDir::Output] {
            let drained = self.port_mut(dir).fifo.drain_all();
            for buf in drained {
                let is_sentinel = buf.lock().map(|g| g.is_sentinel).unwrap_or(false);
                if !is_sentinel {
                    self.log("Stray buffer left in fifo");
                }
            }
            self.port_mut(dir).buffers.clear();
        }
    }

    /// Mirrors `PortReconfigure`.
    pub fn port_reconfigure(&mut self, dir: OmxDir) -> OmxResult<()> {
        let port_index = self.port(dir).port_index;
        let param = self
            .component
            .as_mut()
            .ok_or(OmxError::InvalidComponent)?
            .get_parameter(OmxIndex::ParamPortDefinition, port_index)?;
        let def = match param {
            OmxParam::PortDefinition(d) => d,
            _ => return Err(OmxError::Undefined),
        };

        if self.fmt_in.cat == EsCategory::Video
            && (def.video.frame_width == 0 || def.video.frame_height == 0)
        {
            return Err(OmxError::Undefined);
        }

        if let Some(comp) = self.component.as_mut() {
            comp.send_command(
                OmxCommand::PortDisable,
                port_index,
                &self.in_port.fifo,
                &self.out_port.fifo,
                &self.event_queue,
            )?;
        }
        self.free_buffers(dir)?;
        self.event_queue
            .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)?;

        self.get_port_definition(OmxDir::Output)?;

        if self.fmt_in.cat != EsCategory::Audio {
            if let Some(comp) = self.component.as_mut() {
                comp.set_parameter(OmxIndex::ParamPortDefinition, &OmxParam::PortDefinition(def))?;
            }
        }

        if let Some(comp) = self.component.as_mut() {
            comp.send_command(
                OmxCommand::PortEnable,
                port_index,
                &self.in_port.fifo,
                &self.out_port.fifo,
                &self.event_queue,
            )?;
        }
        self.allocate_buffers(dir)?;
        self.event_queue
            .wait_for_specific(OmxEventType::CmdComplete, OMX_EVENT_WAIT_TIMEOUT)?;
        Ok(())
    }

    /// Mirrors `Flush`.
    pub fn flush(&mut self) {
        if !self.in_port.flushed {
            self.log("flushing");
            let idx = self.in_port.definition.port_index;
            if let Some(comp) = self.component.as_mut() {
                let _ = comp.send_command(
                    OmxCommand::Flush,
                    idx,
                    &self.in_port.fifo,
                    &self.out_port.fifo,
                    &self.event_queue,
                );
            }
        }
        self.in_port.flushed = true;
    }

    /// Mirrors `DecodeVideoOutput`.
    pub fn decode_video_output(&mut self) -> OmxResult<Option<OmxPicture>> {
        let mut pic: Option<OmxPicture> = None;

        while pic.is_none() {
            let Some(header_handle) = self.out_port.fifo.peek() else {
                break;
            };

            if self.out_port.update_def {
                self.out_port.update_def = false;
                self.get_port_definition(OmxDir::Output)?;
            }

            {
                let mut header = header_handle
                    .lock()
                    .map_err(|_| OmxError::Undefined)?;
                if header.filled_len > 0 {
                    let mut p = header.app_private_picture.take();
                    if p.is_none() {
                        let mut new_pic = OmxPicture::new_planar(
                            self.out_port.fmt.codec,
                            self.out_port.fmt.video.width,
                            self.out_port.fmt.video.height,
                        );
                        let slice_h = self.out_port.definition.video.slice_height;
                        let stride = self.out_port.frame_stride;
                        let chroma_div = self.out_port.frame_stride_chroma_div;
                        let color_fmt = self.out_port.definition.video.color_format;
                        let offset = header.offset as usize;
                        if offset <= header.buffer.len() {
                            copy_omx_picture(
                                color_fmt,
                                &mut new_pic,
                                slice_h,
                                stride,
                                &header.buffer[offset..],
                                chroma_div,
                            );
                        }
                        p = Some(new_pic);
                    }
                    if let Some(ref mut out_pic) = p {
                        out_pic.date = from_omx_ticks(header.timestamp);
                    }
                    header.filled_len = 0;
                    pic = p;
                }
            }

            let popped = self.out_port.fifo.try_get();
            if let Some(popped_handle) = popped {
                if self.out_port.direct {
                    if let Ok(mut header) = popped_handle.lock() {
                        if header.app_private_picture.is_none() {
                            let next_pic = OmxPicture::new_planar(
                                self.out_port.fmt.codec,
                                self.out_port.fmt.video.width,
                                self.out_port.fmt.video.height,
                            );
                            header.app_private_picture = Some(next_pic);
                        }
                    }
                }
                if let Some(comp) = self.component.as_mut() {
                    let _ = comp.fill_this_buffer(popped_handle, &self.out_port.fifo);
                }
            }
        }

        Ok(pic)
    }

    /// Mirrors `DecodeVideoInput`.
    pub fn decode_video_input(
        &mut self,
        block: &mut Option<VlcFrame>,
        mut input_used: usize,
    ) -> OmxResult<bool> {
        loop {
            let Some(header_handle) = self.in_port.fifo.get_timeout(VIDEO_INPUT_FIFO_TIMEOUT)
            else {
                return Ok(false);
            };

            let is_sentinel = header_handle
                .lock()
                .map(|g| g.is_sentinel)
                .unwrap_or(false);
            if is_sentinel {
                return Ok(true);
            }

            let Some(cur_block) = block.as_ref() else {
                self.in_port.fifo.put(header_handle);
                return Ok(false);
            };

            let mut decode_more = false;
            {
                let mut header = header_handle
                    .lock()
                    .map_err(|_| OmxError::Undefined)?;
                let remaining = cur_block.data.len().saturating_sub(input_used);
                header.filled_len = remaining as u32;
                header.offset = 0;
                header.flags = OMX_BUFFERFLAG_ENDOFFRAME;
                header.timestamp = if self.use_pts && cur_block.pts != VLC_TICK_INVALID {
                    to_omx_ticks(cur_block.pts)
                } else {
                    to_omx_ticks(cur_block.dts)
                };

                if self.in_port.direct {
                    let backup = std::mem::take(&mut header.buffer);
                    header.output_port_private = Some(backup);
                    header.buffer = cur_block.data.clone();
                    header.app_private_frame = block.take();
                    input_used = header.filled_len as usize;
                } else {
                    let copy_len = (header.filled_len.min(header.alloc_len)) as usize;
                    header.filled_len = copy_len as u32;
                    header.buffer[..copy_len]
                        .copy_from_slice(&cur_block.data[input_used..input_used + copy_len]);
                    input_used += copy_len;
                    if input_used >= cur_block.data.len() {
                        *block = None;
                    } else {
                        decode_more = true;
                        header.flags &= !OMX_BUFFERFLAG_ENDOFFRAME;
                    }
                }

                let filled = header.filled_len as usize;
                h264_avc_to_annexb(&mut header.buffer[..filled], self.nal_size_length);
            }

            if let Some(comp) = self.component.as_mut() {
                comp.empty_this_buffer(
                    header_handle,
                    &self.in_port.fifo,
                    &self.out_port.fifo,
                    &self.event_queue,
                )?;
            }
            self.in_port.flushed = false;

            if !decode_more {
                return Ok(false);
            }
        }
    }

    /// Mirrors `DecodeVideo`.
    pub fn decode_video(&mut self, block_opt: Option<VlcFrame>) -> VlcResult<Vec<OmxPicture>> {
        let mut out_pics = Vec::new();
        let Some(block) = block_opt else {
            return Ok(out_pics);
        };

        if self.error {
            self.log("error during decoding");
            return Ok(out_pics);
        }

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            self.flush();
            return Ok(out_pics);
        }

        if (self.fmt_in.video.sar_num != 0 && self.fmt_in.video.sar_den != 0)
            && (self.fmt_out.video.sar_num == 0
                || self.fmt_out.video.sar_den == 0
                || !self.aspect_ratio_handled)
        {
            self.fmt_out.video.sar_num = self.fmt_in.video.sar_num;
            self.fmt_out.video.sar_den = self.fmt_in.video.sar_den;
        }

        let mut opt_block = Some(block);
        let mut attempts = 0usize;
        while opt_block.is_some() {
            if let Some(max) = self.platform.max_decode_attempts {
                if attempts >= max {
                    break;
                }
            }

            let reconfig = match self.decode_video_input(&mut opt_block, 0) {
                Ok(r) => r,
                Err(_) => {
                    self.error = true;
                    return Ok(out_pics);
                }
            };

            let mut pic = None;
            if !reconfig {
                match self.decode_video_output() {
                    Ok(p) => pic = p,
                    Err(_) => {
                        self.error = true;
                        return Ok(out_pics);
                    }
                }
            }

            if let Err(e) = self.handle_port_events() {
                self.log(format!("Port event handling failed: {e}"));
                self.error = true;
                return Ok(out_pics);
            }

            if let Some(p) = pic {
                self.queued_video.push(p.clone());
                out_pics.push(p);
                continue;
            }
            attempts += 1;
        }

        Ok(out_pics)
    }

    fn handle_port_events(&mut self) -> OmxResult<()> {
        for dir in [OmxDir::Input, OmxDir::Output] {
            if self.port(dir).reconfigure {
                self.port_mut(dir).reconfigure = false;
                self.port_reconfigure(dir)?;
            }
            if self.port(dir).update_def {
                self.port_mut(dir).update_def = false;
                self.get_port_definition(dir)?;
            }
        }
        Ok(())
    }

    /// Mirrors `DecodeAudio`.
    pub fn decode_audio(&mut self, block_opt: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let mut out_frames = Vec::new();
        let Some(block) = block_opt else {
            return Ok(out_frames);
        };

        if self.error {
            self.log("error during decoding");
            return Ok(out_frames);
        }

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            self.end_date.set(VLC_TICK_INVALID);
            self.flush();
            return Ok(out_frames);
        }

        if self.end_date.get() == VLC_TICK_INVALID {
            if block.pts == VLC_TICK_INVALID {
                return Ok(out_frames);
            }
            self.end_date.set(block.pts);
        }

        let mut opt_block = Some(block);
        let mut attempts = 0usize;
        while let Some(cur_block) = opt_block.take() {
            if let Some(max) = self.platform.max_decode_attempts {
                if attempts >= max {
                    break;
                }
            }
            attempts += 1;

            if let Some(out_header) = self.out_port.fifo.peek() {
                let mut produced: Option<VlcFrame> = None;
                {
                    let mut header = out_header
                        .lock()
                        .map_err(|_| OmxError::Undefined)?;
                    let channels = self.out_port.fmt.audio.channels as u32;
                    let samples = if channels > 0 {
                        header.filled_len / channels / 2
                    } else {
                        0
                    };
                    if samples > 0 {
                        let byte_len = (samples * channels * 2) as usize;
                        let copy_len = byte_len.min(header.buffer.len());
                        let mut frame = VlcFrame::new(header.buffer[..copy_len].to_vec());
                        frame.nb_samples = samples;
                        header.filled_len = 0;

                        let timestamp = from_omx_ticks(header.timestamp);
                        if timestamp != 0 && timestamp != self.end_date.get() {
                            self.end_date.set(timestamp);
                        }
                        frame.pts = self.end_date.get();
                        frame.length = self.end_date.increment(samples) - frame.pts;
                        produced = Some(frame);
                    }
                }
                if let Some(frame) = produced {
                    self.queued_audio.push(frame.clone());
                    out_frames.push(frame);
                }
                if let Some(popped) = self.out_port.fifo.try_get() {
                    if let Some(comp) = self.component.as_mut() {
                        let _ = comp.fill_this_buffer(popped, &self.out_port.fifo);
                    }
                }
            }

            let Some(in_header) = self.in_port.fifo.get_timeout(AUDIO_INPUT_FIFO_TIMEOUT) else {
                opt_block = Some(cur_block);
                continue;
            };
            let is_sentinel = in_header.lock().map(|g| g.is_sentinel).unwrap_or(false);
            if is_sentinel {
                break;
            }

            {
                let mut header = in_header.lock().map_err(|_| OmxError::Undefined)?;
                header.filled_len = cur_block.data.len() as u32;
                header.offset = 0;
                header.flags = OMX_BUFFERFLAG_ENDOFFRAME;
                header.timestamp = to_omx_ticks(cur_block.dts);
                if self.in_port.direct {
                    let backup = std::mem::take(&mut header.buffer);
                    header.output_port_private = Some(backup);
                    header.buffer = cur_block.data;
                } else {
                    if header.filled_len > header.alloc_len {
                        self.logs.push(format!(
                            "buffer too small ({},{})",
                            header.filled_len, header.alloc_len
                        ));
                        header.filled_len = header.alloc_len;
                    }
                    let copy_len = header.filled_len as usize;
                    header.buffer[..copy_len].copy_from_slice(&cur_block.data[..copy_len]);
                }
            }

            if let Some(comp) = self.component.as_mut() {
                if comp
                    .empty_this_buffer(
                        in_header,
                        &self.in_port.fifo,
                        &self.out_port.fifo,
                        &self.event_queue,
                    )
                    .is_err()
                {
                    self.error = true;
                    return Ok(out_frames);
                }
            }
            self.in_port.flushed = false;
        }

        if let Err(e) = self.handle_port_events() {
            self.log(format!("PortReconfigure failed: {e}"));
            self.error = true;
        }

        Ok(out_frames)
    }

    /// Mirrors `EncodeVideo`.
    pub fn encode_video(&mut self, pic_opt: Option<&OmxPicture>) -> Option<VlcFrame> {
        let pic = pic_opt?;
        if self.error {
            self.log("error during encoding");
            return None;
        }

        if let Some(in_header) = self.in_port.fifo.get_timeout(OMX_EVENT_WAIT_TIMEOUT) {
            {
                let Ok(mut header) = in_header.lock() else {
                    self.error = true;
                    return None;
                };
                if self.in_port.direct {
                    let backup = std::mem::take(&mut header.buffer);
                    header.output_port_private = Some(backup);
                    if let Some(first_plane) = pic.planes.first() {
                        header.buffer = first_plane.pixels.clone();
                    }
                } else {
                    copy_vlc_picture(
                        self.out_port.frame_stride,
                        self.in_port.frame_stride_chroma_div,
                        &mut header,
                        pic,
                    );
                }
                header.filled_len = self.in_port.frame_size;
                header.offset = 0;
                header.flags = OMX_BUFFERFLAG_ENDOFFRAME;
                header.timestamp = to_omx_ticks(pic.date);
            }
            if let Some(comp) = self.component.as_mut() {
                let _ = comp.empty_this_buffer(
                    in_header,
                    &self.in_port.fifo,
                    &self.out_port.fifo,
                    &self.event_queue,
                );
            }
            self.in_port.flushed = false;
        }

        if self.handle_port_events().is_err() {
            self.error = true;
            return None;
        }

        let mut out_block: Option<VlcFrame> = None;
        while out_block.is_none() {
            let out_header = self.out_port.fifo.get_timeout(OMX_EVENT_WAIT_TIMEOUT)?;
            {
                let Ok(mut header) = out_header.lock() else {
                    self.error = true;
                    return None;
                };
                if header.filled_len > 0 {
                    if (header.flags & OMX_BUFFERFLAG_CODECCONFIG) != 0 {
                        self.logs
                            .push(format!("received codec config {}", header.filled_len));
                    }
                    let mut blk = header.app_private_frame.take().unwrap_or_else(|| {
                        let len = (header.filled_len as usize).min(header.buffer.len());
                        VlcFrame::new(header.buffer[..len].to_vec())
                    });
                    let ts = from_omx_ticks(header.timestamp);
                    blk.pts = ts;
                    blk.dts = ts;
                    header.filled_len = 0;
                    out_block = Some(blk);
                }
            }
            if let Some(comp) = self.component.as_mut() {
                let _ = comp.fill_this_buffer(out_header, &self.out_port.fifo);
            }
        }

        self.log("done");
        out_block
    }

    /// Mirrors `OmxEventHandler`.
    pub fn omx_event_handler(
        &mut self,
        event: OmxEventType,
        data_1: u32,
        data_2: u32,
        event_data: Option<String>,
    ) -> OmxError {
        self.logs.push(format!(
            "OmxEventHandler ({}, {}, {})",
            event.as_str(),
            data_1,
            data_2
        ));

        match event {
            OmxEventType::Error => {}
            OmxEventType::PortSettingsChanged => {
                if data_2 == 0
                    || data_2 == OmxIndex::PARAM_PORT_DEFINITION
                    || data_2 == OmxIndex::PARAM_AUDIO_PCM
                {
                    self.out_port.reconfigure = true;
                    let sentinel = Arc::new(Mutex::new(OmxBufferHeader::sentinel()));
                    self.in_port.fifo.put(sentinel);
                } else if data_2 == OmxIndex::CONFIG_COMMON_OUTPUT_CROP {
                    if self.in_port.definition.port_index == data_1 {
                        self.in_port.update_def = true;
                    }
                    if self.out_port.definition.port_index == data_1 {
                        self.out_port.update_def = true;
                    }
                } else {
                    self.logs
                        .push(format!("Unhandled setting change {data_2:x}"));
                }
            }
            OmxEventType::BroadcomParamOrConfigChanged => {
                let _ = self.update_pixel_aspect();
            }
            _ => {}
        }

        self.event_queue.post(event, data_1, data_2, event_data);
        OmxError::None
    }

    /// Mirrors `OmxEmptyBufferDone`.
    pub fn omx_empty_buffer_done(&self, header_handle: OmxBufferHandle) -> OmxError {
        if let Ok(mut header) = header_handle.lock() {
            if header.app_private_frame.is_some() || header.output_port_private.is_some() {
                if let Some(orig) = header.output_port_private.take() {
                    header.buffer = orig;
                }
                header.app_private_frame = None;
            }
        }
        self.in_port.fifo.put(header_handle);
        OmxError::None
    }

    /// Mirrors `OmxFillBufferDone`.
    pub fn omx_fill_buffer_done(&self, header_handle: OmxBufferHandle) -> OmxError {
        if let Ok(mut header) = header_handle.lock() {
            if let Some(orig) = header.input_port_private.take() {
                header.buffer = orig;
            }
        }
        self.out_port.fifo.put(header_handle);
        OmxError::None
    }

    /// Mirrors `CloseGeneric`.
    pub fn close_generic(&mut self) {
        if self.component.is_some() {
            self.deinitialise_component();
        }
        if self.core_initialized {
            self.core.deinit_core();
            self.core_initialized = false;
        }
        self.drain_stray_buffers();
    }

    fn port(&self, dir: OmxDir) -> &OmxPort {
        match dir {
            OmxDir::Input => &self.in_port,
            OmxDir::Output => &self.out_port,
        }
    }

    fn port_mut(&mut self, dir: OmxDir) -> &mut OmxPort {
        match dir {
            OmxDir::Input => &mut self.in_port,
            OmxDir::Output => &mut self.out_port,
        }
    }
}

impl Drop for OmxIlModule {
    fn drop(&mut self) {
        self.close_generic();
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MockOmxComponent {
        name: String,
        state: OmxState,
        role: String,
        ports: HashMap<u32, OmxPortDefinition>,
        audio_params: HashMap<u32, OmxAudioFormatParam>,
        crop_rects: HashMap<u32, OmxConfigRect>,
        pixel_aspect: OmxConfigPoint,
        next_buf_id: usize,
        decoded_payload: Vec<u8>,
        decoded_ts: i64,
        pending_out_buffers: VecDeque<OmxBufferHandle>,
        empty_count: usize,
    }

    impl MockOmxComponent {
        fn new_video(name: &str, width: u32, height: u32, color: OmxColorFormat) -> Self {
            let mut ports = HashMap::new();
            ports.insert(
                0,
                OmxPortDefinition {
                    port_index: 0,
                    dir: OmxDir::Input,
                    buffer_count_actual: 2,
                    buffer_count_min: 1,
                    buffer_size: 4096,
                    enabled: true,
                    populated: false,
                    domain: OmxPortDomain::Video,
                    video: OmxVideoPortDefinition {
                        frame_width: width,
                        frame_height: height,
                        compression_format: OmxVideoCoding::Avc,
                        ..OmxVideoPortDefinition::default()
                    },
                    ..OmxPortDefinition::default()
                },
            );
            ports.insert(
                1,
                OmxPortDefinition {
                    port_index: 1,
                    dir: OmxDir::Output,
                    buffer_count_actual: 2,
                    buffer_count_min: 1,
                    buffer_size: width * height * 3 / 2,
                    enabled: true,
                    populated: false,
                    domain: OmxPortDomain::Video,
                    video: OmxVideoPortDefinition {
                        frame_width: width,
                        frame_height: height,
                        stride: width as i32,
                        slice_height: height,
                        compression_format: OmxVideoCoding::Unused,
                        color_format: color,
                        ..OmxVideoPortDefinition::default()
                    },
                    ..OmxPortDefinition::default()
                },
            );
            Self {
                name: name.to_string(),
                state: OmxState::Loaded,
                role: String::new(),
                ports,
                audio_params: HashMap::new(),
                crop_rects: HashMap::new(),
                pixel_aspect: OmxConfigPoint {
                    port_index: 1,
                    x: 4,
                    y: 3,
                },
                next_buf_id: 1,
                decoded_payload: vec![0xAA; (width * height * 3 / 2) as usize],
                decoded_ts: 42_000,
                pending_out_buffers: VecDeque::new(),
                empty_count: 0,
            }
        }

        fn new_audio(name: &str, sample_rate: u32, channels: u8) -> Self {
            let mut ports = HashMap::new();
            ports.insert(
                0,
                OmxPortDefinition {
                    port_index: 0,
                    dir: OmxDir::Input,
                    buffer_count_actual: 2,
                    buffer_count_min: 1,
                    buffer_size: 2048,
                    enabled: true,
                    domain: OmxPortDomain::Audio,
                    audio: OmxAudioPortDefinition {
                        encoding: OmxAudioCoding::Aac,
                        ..OmxAudioPortDefinition::default()
                    },
                    ..OmxPortDefinition::default()
                },
            );
            ports.insert(
                1,
                OmxPortDefinition {
                    port_index: 1,
                    dir: OmxDir::Output,
                    buffer_count_actual: 1,
                    buffer_count_min: 1,
                    buffer_size: 4096,
                    enabled: true,
                    domain: OmxPortDomain::Audio,
                    audio: OmxAudioPortDefinition {
                        encoding: OmxAudioCoding::Pcm,
                        ..OmxAudioPortDefinition::default()
                    },
                    ..OmxPortDefinition::default()
                },
            );
            let mut audio_params = HashMap::new();
            audio_params.insert(
                1,
                OmxAudioFormatParam {
                    port_index: 1,
                    encoding: OmxAudioCoding::Pcm,
                    channels,
                    sample_rate,
                    bitrate: 0,
                    bits_per_sample: 16,
                    block_align: (channels as u32) * 2,
                },
            );
            Self {
                name: name.to_string(),
                state: OmxState::Loaded,
                role: String::new(),
                ports,
                audio_params,
                crop_rects: HashMap::new(),
                pixel_aspect: OmxConfigPoint::default(),
                next_buf_id: 1,
                decoded_payload: vec![0x11; 64],
                decoded_ts: 100_000,
                pending_out_buffers: VecDeque::new(),
                empty_count: 0,
            }
        }
    }

    impl OmxComponentBackend for MockOmxComponent {
        fn component_role_enum(&self, index: u32) -> OmxResult<String> {
            if index == 0 {
                Ok(format!("{}.role", self.name))
            } else {
                Err(OmxError::NoMore)
            }
        }

        fn get_state(&self) -> OmxResult<OmxState> {
            Ok(self.state)
        }

        fn send_command(
            &mut self,
            cmd: OmxCommand,
            param1: u32,
            _in_fifo: &OmxFifo,
            out_fifo: &OmxFifo,
            event_sink: &OmxEventQueue,
        ) -> OmxResult<()> {
            match cmd {
                OmxCommand::StateSet => {
                    self.state = OmxState::from_u32(param1).ok_or(OmxError::BadParameter)?;
                    if self.state == OmxState::Idle || self.state == OmxState::Loaded {
                        while let Some(buf) = self.pending_out_buffers.pop_front() {
                            out_fifo.put(buf);
                        }
                    }
                }
                OmxCommand::PortEnable => {
                    if let Some(p) = self.ports.get_mut(&param1) {
                        p.enabled = true;
                    }
                }
                OmxCommand::PortDisable => {
                    if let Some(p) = self.ports.get_mut(&param1) {
                        p.enabled = false;
                        if p.dir == OmxDir::Output {
                            while let Some(buf) = self.pending_out_buffers.pop_front() {
                                out_fifo.put(buf);
                            }
                        }
                    }
                }
                OmxCommand::Flush | OmxCommand::MarkBuffer => {}
            }
            event_sink.post(OmxEventType::CmdComplete, cmd as u32, param1, None);
            Ok(())
        }

        fn get_parameter(&mut self, index: OmxIndex, port_index: u32) -> OmxResult<OmxParam> {
            match index {
                OmxIndex::ParamVideoInit | OmxIndex::ParamAudioInit => {
                    Ok(OmxParam::PortInit(OmxPortParam {
                        ports: self.ports.len() as u32,
                        start_port_number: 0,
                    }))
                }
                OmxIndex::ParamStandardComponentRole => {
                    Ok(OmxParam::ComponentRole(self.role.clone()))
                }
                OmxIndex::ParamPortDefinition => self
                    .ports
                    .get(&port_index)
                    .cloned()
                    .map(OmxParam::PortDefinition)
                    .ok_or(OmxError::BadPortIndex),
                OmxIndex::ParamAudioPcm => self
                    .audio_params
                    .get(&port_index)
                    .cloned()
                    .map(OmxParam::Audio)
                    .ok_or(OmxError::NotImplemented),
                OmxIndex::BroadcomPixelAspectRatio => Ok(OmxParam::Point(self.pixel_aspect)),
                _ => Err(OmxError::UnsupportedIndex),
            }
        }

        fn set_parameter(&mut self, index: OmxIndex, param: &OmxParam) -> OmxResult<()> {
            match (index, param) {
                (OmxIndex::ParamStandardComponentRole, OmxParam::ComponentRole(r)) => {
                    self.role = r.clone();
                    Ok(())
                }
                (OmxIndex::ParamPortDefinition, OmxParam::PortDefinition(d)) => {
                    self.ports.insert(d.port_index, d.clone());
                    Ok(())
                }
                (OmxIndex::ParamAudioPcm, OmxParam::Audio(a)) => {
                    self.audio_params.insert(a.port_index, a.clone());
                    Ok(())
                }
                (OmxIndex::BroadcomRequestCallback, _)
                | (OmxIndex::BroadcomVideoDecodeErrorConcealment, _) => Ok(()),
                _ => Err(OmxError::UnsupportedIndex),
            }
        }

        fn get_config(&mut self, index: OmxIndex, port_index: u32) -> OmxResult<OmxParam> {
            match index {
                OmxIndex::ConfigCommonOutputCrop => self
                    .crop_rects
                    .get(&port_index)
                    .copied()
                    .map(OmxParam::OutputCrop)
                    .ok_or(OmxError::UnsupportedIndex),
                _ => Err(OmxError::UnsupportedIndex),
            }
        }

        fn set_config(&mut self, _index: OmxIndex, _param: &OmxParam) -> OmxResult<()> {
            Ok(())
        }

        fn get_extension_index(&self, _name: &str) -> OmxResult<u32> {
            Err(OmxError::NotImplemented)
        }

        fn allocate_buffer(&mut self, port_index: u32, size: u32) -> OmxResult<OmxBufferHandle> {
            let id = self.next_buf_id;
            self.next_buf_id += 1;
            Ok(Arc::new(Mutex::new(OmxBufferHeader::new(id, port_index, size))))
        }

        fn use_buffer(
            &mut self,
            port_index: u32,
            size: u32,
            _direct_hint: bool,
        ) -> OmxResult<OmxBufferHandle> {
            self.allocate_buffer(port_index, size)
        }

        fn free_buffer(&mut self, _port_index: u32, _buffer: &OmxBufferHandle) -> OmxResult<()> {
            Ok(())
        }

        fn empty_this_buffer(
            &mut self,
            buffer: OmxBufferHandle,
            in_fifo: &OmxFifo,
            out_fifo: &OmxFifo,
            _event_queue: &OmxEventQueue,
        ) -> OmxResult<()> {
            self.empty_count += 1;
            let is_config = buffer
                .lock()
                .map(|g| (g.flags & OMX_BUFFERFLAG_CODECCONFIG) != 0)
                .unwrap_or(false);
            in_fifo.put(buffer);
            if !is_config {
                let target_out = self
                    .pending_out_buffers
                    .pop_front()
                    .or_else(|| out_fifo.try_get());
                if let Some(out_buf) = target_out {
                    if let Ok(mut g) = out_buf.lock() {
                        let len = self.decoded_payload.len().min(g.buffer.len());
                        g.buffer[..len].copy_from_slice(&self.decoded_payload[..len]);
                        g.filled_len = len as u32;
                        g.timestamp = self.decoded_ts;
                    }
                    out_fifo.put(out_buf);
                }
            }
            Ok(())
        }

        fn fill_this_buffer(
            &mut self,
            buffer: OmxBufferHandle,
            _out_fifo: &OmxFifo,
        ) -> OmxResult<()> {
            self.pending_out_buffers.push_back(buffer);
            Ok(())
        }
    }

    struct MockOmxCore {
        components: Vec<String>,
        factory: Box<dyn FnMut(&str) -> OmxResult<Box<dyn OmxComponentBackend>> + Send>,
    }

    impl OmxCoreBackend for MockOmxCore {
        fn init_core(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn deinit_core(&mut self) {}
        fn create_components_list(&mut self, _role: &str) -> Vec<String> {
            self.components.clone()
        }
        fn get_handle(&mut self, component_name: &str) -> OmxResult<Box<dyn OmxComponentBackend>> {
            (self.factory)(component_name)
        }
        fn free_handle(&mut self, _component: Box<dyn OmxComponentBackend>) -> OmxResult<()> {
            Ok(())
        }
    }

    #[test]
    fn test_omx_constants_and_tick_conversions() {
        assert_eq!(SENTINEL_FLAG, 0x10000);
        assert_eq!(OMX_INDEX_CONFIG_REQUEST_CALLBACK, 0x7f00_0063);
        assert_eq!(OMX_INDEX_PARAM_BRCM_PIXEL_ASPECT_RATIO, 0x7f00_004d);
        assert_eq!(
            OMX_INDEX_PARAM_BRCM_VIDEO_DECODE_ERROR_CONCEALMENT,
            0x7f00_0080
        );
        assert_eq!(OMX_EVENT_PARAM_OR_CONFIG_CHANGED, 0x7f00_0001);
        assert_eq!(OmxError::NotImplemented.as_str(), "OMX_ErrorNotImplemented");
        assert_eq!(OmxState::Executing.as_str(), "OMX_StateExecuting");
        assert_eq!(
            from_omx_ticks(to_omx_ticks(vlc_tick_from_ms(250))),
            250_000
        );
        assert!(omx_codec_is_blacklisted("OMX.google.h264.decoder"));
        assert!(omx_codec_is_blacklisted("OMX.qcom.video.decoder.avc.secure"));
        assert!(!omx_codec_is_blacklisted("OMX.broadcom.video_decode"));
    }

    #[test]
    fn test_avcc_hvcc_and_wmv3_codec_config() {
        let avcc = vec![
            1, 100, 0, 40, 0xFF, 0xE1, 0x00, 0x04, 0x67, 0x64, 0x00, 0x28, 0x01, 0x00, 0x02,
            0x68, 0xEE,
        ];
        assert!(h264_is_avcc(&avcc));
        let annexb = h264_avcc_to_annexb_nal(&avcc).expect("avcC -> AnnexB");
        assert_eq!(
            annexb,
            vec![0, 0, 0, 1, 0x67, 0x64, 0x00, 0x28, 0, 0, 0, 1, 0x68, 0xEE]
        );

        let mut nal_pkt = vec![0, 0, 0, 3, 0x65, 0x88, 0x84];
        h264_avc_to_annexb(&mut nal_pkt, 4);
        assert_eq!(nal_pkt, vec![0, 0, 0, 1, 0x65, 0x88, 0x84]);

        let mut hvcc = vec![0u8; 23];
        hvcc[0] = 1;
        hvcc[21] = 0x03;
        hvcc[22] = 1;
        hvcc.extend_from_slice(&[32, 0, 1, 0, 3, 0x40, 0x01, 0x0C]);
        let (hevc_annexb, nal_len) = hevc_hvcc_to_annexb_nal(&hvcc).expect("hvcC -> AnnexB");
        assert_eq!(nal_len, 4);
        assert_eq!(hevc_annexb, vec![0, 0, 0, 1, 0x40, 0x01, 0x0C]);

        let wmv3 =
            build_wmv3_sequence_header(&[0xC5, 0x1A, 0x00, 0x01], 1280, 720).expect("WMV3 seq");
        assert_eq!(&wmv3[0..4], &[0xff, 0xff, 0xff, 0xc5]);
        assert_eq!(wmv3[8], 0x35);
        assert_eq!(
            u32::from_le_bytes([wmv3[12], wmv3[13], wmv3[14], wmv3[15]]),
            720
        );
        assert_eq!(
            u32::from_le_bytes([wmv3[16], wmv3[17], wmv3[18], wmv3[19]]),
            1280
        );
    }

    #[test]
    fn test_implementation_workarounds_and_port_definition() {
        let mut fmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            extra: vec![1, 100, 0, 41, 0xFF, 0xE1, 0x00, 0x01, 0x67, 0x01, 0x00, 0x01, 0x68],
            video: VideoFormat {
                width: 640,
                height: 360,
                frame_rate: 30,
                frame_rate_base: 1,
                ..VideoFormat::default()
            },
            ..EsFormat::default()
        };

        let core = Box::new(MockOmxCore {
            components: vec!["OMX.TI.Video.Decoder".to_string()],
            factory: Box::new(|name| {
                Ok(Box::new(MockOmxComponent::new_video(
                    name,
                    640,
                    360,
                    OmxColorFormat::Yuv420Planar,
                )))
            }),
        });
        assert!(
            OmxIlModule::open_decoder(core, fmt_in.clone(), OmxPlatformConfig::default()).is_err()
        );

        fmt_in.extra[1] = PROFILE_H264_BASELINE;
        fmt_in.extra[3] = 30;
        let core2 = Box::new(MockOmxCore {
            components: vec!["OMX.TI.Video.Decoder".to_string()],
            factory: Box::new(|name| {
                Ok(Box::new(MockOmxComponent::new_video(
                    name,
                    640,
                    360,
                    OmxColorFormat::Yuv420Planar,
                )))
            }),
        });
        let module = OmxIlModule::open_decoder(core2, fmt_in, OmxPlatformConfig::default())
            .expect("TI baseline");
        assert_eq!(
            module.out_port.definition.video.color_format,
            OmxColorFormat::CbYCrY
        );
        assert_eq!(module.fmt_out.codec, VLC_CODEC_UYVY);
    }

    #[test]
    fn test_video_decode_lifecycle_and_reconfigure() {
        let fmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            extra: vec![
                1, 66, 0, 30, 0xFF, 0xE1, 0x00, 0x02, 0x67, 0x42, 0x01, 0x00, 0x02, 0x68, 0xCE,
            ],
            video: VideoFormat {
                width: 32,
                height: 16,
                frame_rate: 25,
                frame_rate_base: 1,
                ..VideoFormat::default()
            },
            ..EsFormat::default()
        };

        let core = Box::new(MockOmxCore {
            components: vec!["OMX.broadcom.video_decode".to_string()],
            factory: Box::new(|name| {
                let mut comp =
                    MockOmxComponent::new_video(name, 32, 16, OmxColorFormat::Yuv420Planar);
                comp.crop_rects.insert(
                    1,
                    OmxConfigRect {
                        port_index: 1,
                        left: 0,
                        top: 0,
                        width: 32,
                        height: 16,
                    },
                );
                Ok(Box::new(comp))
            }),
        });

        let mut dec =
            OmxIlModule::open_decoder(core, fmt_in, OmxPlatformConfig::default()).expect("open");
        assert!(dec.aspect_ratio_handled);
        assert_eq!(dec.fmt_out.video.sar_num, 4);
        assert_eq!(dec.fmt_out.video.sar_den, 3);

        let mut frame = VlcFrame::new(vec![0, 0, 0, 4, 0x65, 0x88, 0x84, 0x21]);
        frame.pts = 90_000;
        let pics = dec.decode_video(Some(frame)).expect("decode_video");
        assert_eq!(pics.len(), 1);
        assert_eq!(pics[0].date, 42_000);
        assert_eq!(pics[0].width, 32);
        assert_eq!(pics[0].height, 16);

        dec.omx_event_handler(
            OmxEventType::PortSettingsChanged,
            1,
            OmxIndex::PARAM_PORT_DEFINITION,
            None,
        );
        assert!(dec.out_port.reconfigure);
        let frame2 = VlcFrame::new(vec![0, 0, 0, 4, 0x41, 0x9A, 0x01, 0x02]);
        let pics2 = dec.decode_video(Some(frame2)).expect("decode after reconfig");
        assert!(!dec.out_port.reconfigure);
        assert_eq!(pics2.len(), 1);

        dec.flush();
        assert!(dec.in_port.flushed);
        dec.close_generic();
    }

    #[test]
    fn test_audio_decode_and_video_encode_flows() {
        let afmt_in = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP4A,
            extra: vec![0x12, 0x10],
            audio: AudioFormat {
                channels: 2,
                rate: 48_000,
                bits_per_sample: 16,
                block_align: 4,
                physical_channels: 0,
            },
            ..EsFormat::default()
        };
        let acore = Box::new(MockOmxCore {
            components: vec!["OMX.mock.aac.decoder".to_string()],
            factory: Box::new(|name| Ok(Box::new(MockOmxComponent::new_audio(name, 48_000, 2)))),
        });
        let mut adec = OmxIlModule::open_decoder(
            acore,
            afmt_in,
            OmxPlatformConfig {
                max_decode_attempts: Some(4),
                ..OmxPlatformConfig::default()
            },
        )
        .expect("audio open");

        let no_pts = VlcFrame::new(vec![1, 2, 3, 4]);
        assert!(adec.decode_audio(Some(no_pts)).unwrap().is_empty());

        let mut with_pts = VlcFrame::new(vec![0xAA, 0xBB, 0xCC, 0xDD]);
        with_pts.pts = 100_000;
        with_pts.dts = 100_000;
        let frames = adec.decode_audio(Some(with_pts)).unwrap();
        assert_eq!(frames.len(), 0);

        let mut next_pts = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x44]);
        next_pts.pts = 110_000;
        let frames2 = adec.decode_audio(Some(next_pts)).unwrap();
        assert_eq!(frames2.len(), 1);
        assert_eq!(frames2[0].nb_samples, 16);

        let efmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_I420,
            video: VideoFormat {
                chroma: VLC_CODEC_I420,
                width: 32,
                height: 16,
                frame_rate: 30,
                frame_rate_base: 1,
                ..VideoFormat::default()
            },
            ..EsFormat::default()
        };
        let efmt_out = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            video: efmt_in.video.clone(),
            ..EsFormat::default()
        };
        let ecore = Box::new(MockOmxCore {
            components: vec!["OMX.st.video_encoder".to_string()],
            factory: Box::new(|name| {
                let mut c =
                    MockOmxComponent::new_video(name, 32, 16, OmxColorFormat::Yuv420Planar);
                c.decoded_payload = vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA];
                c.decoded_ts = 55_000;
                Ok(Box::new(c))
            }),
        });
        let mut enc = OmxIlModule::open_encoder(
            ecore,
            efmt_in,
            efmt_out,
            OmxPlatformConfig::default(),
        )
        .expect("encoder open");
        let mut pic = OmxPicture::new_planar(VLC_CODEC_I420, 32, 16);
        pic.date = 55_000;
        let encoded = enc.encode_video(Some(&pic)).expect("encoded block");
        assert_eq!(encoded.data, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA]);
        assert_eq!(encoded.pts, 55_000);
        assert_eq!(encoded.dts, 55_000);
    }
}
