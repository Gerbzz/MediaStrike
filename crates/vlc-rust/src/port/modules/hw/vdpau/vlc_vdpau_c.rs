//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/vlc_vdpau.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/vdpau/vlc_vdpau.c` (VDPAU helper for VLC)
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides the VDPAU dispatch table (`VdpVtable`), driver instance (`Vdp`),
//! checked per-function VDPAU API wrappers returning `VdpStatus::NoImplementation`
//! when a function slot is absent, and the X11 loader/teardown lifecycle
//! (`vdp_create_x11`, `vdp_create_x11_with`, `vdp_destroy_x11`, and
//! `vdp_presentation_queue_target_create_x11`).

use std::any::Any;
use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Total number of function slots in `vdp_vtable_t` (`sizeof(vdp_vtable_t) / sizeof(void *)`).
pub const VDP_VTABLE_FUNC_COUNT: usize = 67;

/// Sentinel invalid VDPAU object handle (`VDP_INVALID_HANDLE`).
pub const VDP_INVALID_HANDLE: u32 = 0xffff_ffff;

/// Version constant for `VdpProcamp` (`VDP_PROCAMP_VERSION`).
pub const VDP_PROCAMP_VERSION: u32 = 0;

/// Version constant for `VdpLayer` (`VDP_LAYER_VERSION`).
pub const VDP_LAYER_VERSION: u32 = 0;

/// Version constant for `VdpBitstreamBuffer` (`VDP_BITSTREAM_BUFFER_VERSION`).
pub const VDP_BITSTREAM_BUFFER_VERSION: u32 = 0;

/// Version constant for `VdpOutputSurfaceRenderBlendState` (`VDP_OUTPUT_SURFACE_RENDER_BLEND_STATE_VERSION`).
pub const VDP_OUTPUT_SURFACE_RENDER_BLEND_STATE_VERSION: u32 = 0;

/// Base function ID for window-system specific extensions (`VDP_FUNC_ID_BASE_WINSYS`).
pub const VDP_FUNC_ID_BASE_WINSYS: u32 = 0x1000;

/// Shared library name loaded by `vdp_create_x11`.
pub const VDPAU_LIB_NAME: &str = "libvdpau.so.1";

/// X11 device creation symbol resolved from `libvdpau.so.1`.
pub const VDPAU_X11_CREATE_SYMBOL: &str = "vdp_device_create_x11";

/// VDPAU boolean type (`VdpBool`).
pub type VdpBool = bool;
pub const VDP_FALSE: VdpBool = false;
pub const VDP_TRUE: VdpBool = true;

/// VDPAU presentation timestamp in nanoseconds (`VdpTime`).
pub type VdpTime = u64;

/// 3x4 row-major color space conversion matrix (`VdpCSCMatrix`).
pub type VdpCSCMatrix = [[f32; 4]; 3];

/// Converts a `VdpTime` (nanoseconds) to a `VlcTick` (microseconds).
pub const fn vlc_tick_from_vdp_time(pts: VdpTime) -> VlcTick {
    (pts / 1_000) as VlcTick
}

/// Converts a `VlcTick` (microseconds) to a `VdpTime` (nanoseconds), clamping negative values to 0.
pub const fn vdp_time_from_vlc_tick(tick: VlcTick) -> VdpTime {
    if tick <= VLC_TICK_0 {
        0
    } else {
        (tick as u64).saturating_mul(1_000)
    }
}

macro_rules! vdp_handle_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
        pub struct $name(pub u32);

        impl $name {
            pub const INVALID: Self = Self(VDP_INVALID_HANDLE);

            pub const fn is_valid(self) -> bool {
                self.0 != VDP_INVALID_HANDLE
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::INVALID
            }
        }
    };
}

vdp_handle_type!(
    /// VDPAU device handle (`VdpDevice`).
    VdpDevice
);
vdp_handle_type!(
    /// VDPAU video surface handle (`VdpVideoSurface`).
    VdpVideoSurface
);
vdp_handle_type!(
    /// VDPAU output surface handle (`VdpOutputSurface`).
    VdpOutputSurface
);
vdp_handle_type!(
    /// VDPAU bitmap surface handle (`VdpBitmapSurface`).
    VdpBitmapSurface
);
vdp_handle_type!(
    /// VDPAU hardware decoder handle (`VdpDecoder`).
    VdpDecoder
);
vdp_handle_type!(
    /// VDPAU video mixer handle (`VdpVideoMixer`).
    VdpVideoMixer
);
vdp_handle_type!(
    /// VDPAU presentation queue handle (`VdpPresentationQueue`).
    VdpPresentationQueue
);
vdp_handle_type!(
    /// VDPAU presentation queue target handle (`VdpPresentationQueueTarget`).
    VdpPresentationQueueTarget
);

/// VDPAU status/error codes (`VdpStatus`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpStatus {
    Ok = 0,
    NoImplementation = 1,
    DisplayPreempted = 2,
    InvalidHandle = 3,
    InvalidPointer = 4,
    InvalidChromaType = 5,
    InvalidYCbCrFormat = 6,
    InvalidRgbaFormat = 7,
    InvalidIndexedFormat = 8,
    InvalidColorTableFormat = 9,
    InvalidColorStandard = 10,
    InvalidValue = 11,
    InvalidSize = 12,
    InvalidPosition = 13,
    InvalidCropRect = 14,
    InvalidBlendFactor = 15,
    InvalidBlendEquation = 16,
    InvalidFlag = 17,
    InvalidDecoderProfile = 18,
    InvalidVideoMixerFeature = 19,
    InvalidVideoMixerParameter = 20,
    InvalidVideoMixerAttribute = 21,
    InvalidVideoMixerPictureStructure = 22,
    InvalidFuncId = 23,
    InvalidStructVersion = 24,
    HandleDead = 25,
    HandleNotDestroyed = 26,
    Resources = 27,
    HandleDeviceMismatch = 28,
    Error = 29,
}

impl VdpStatus {
    /// Converts a raw numeric VDPAU status code into `VdpStatus`.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Ok),
            1 => Some(Self::NoImplementation),
            2 => Some(Self::DisplayPreempted),
            3 => Some(Self::InvalidHandle),
            4 => Some(Self::InvalidPointer),
            5 => Some(Self::InvalidChromaType),
            6 => Some(Self::InvalidYCbCrFormat),
            7 => Some(Self::InvalidRgbaFormat),
            8 => Some(Self::InvalidIndexedFormat),
            9 => Some(Self::InvalidColorTableFormat),
            10 => Some(Self::InvalidColorStandard),
            11 => Some(Self::InvalidValue),
            12 => Some(Self::InvalidSize),
            13 => Some(Self::InvalidPosition),
            14 => Some(Self::InvalidCropRect),
            15 => Some(Self::InvalidBlendFactor),
            16 => Some(Self::InvalidBlendEquation),
            17 => Some(Self::InvalidFlag),
            18 => Some(Self::InvalidDecoderProfile),
            19 => Some(Self::InvalidVideoMixerFeature),
            20 => Some(Self::InvalidVideoMixerParameter),
            21 => Some(Self::InvalidVideoMixerAttribute),
            22 => Some(Self::InvalidVideoMixerPictureStructure),
            23 => Some(Self::InvalidFuncId),
            24 => Some(Self::InvalidStructVersion),
            25 => Some(Self::HandleDead),
            26 => Some(Self::HandleNotDestroyed),
            27 => Some(Self::Resources),
            28 => Some(Self::HandleDeviceMismatch),
            29 => Some(Self::Error),
            _ => None,
        }
    }

    /// Returns the default human-readable message when `GET_ERROR_STRING` is unavailable.
    pub const fn default_message(self) -> &'static str {
        match self {
            Self::Ok => "No error",
            _ => "Unknown error",
        }
    }

    /// Converts this `VdpStatus` into a `VlcResult<()>`.
    pub fn to_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::Ok => Ok(()),
            Self::NoImplementation => Err(VlcError::Unsupported("VDPAU function not implemented".into())),
            Self::Resources => Err(VlcError::NoMem),
            Self::InvalidHandle
            | Self::InvalidPointer
            | Self::InvalidChromaType
            | Self::InvalidYCbCrFormat
            | Self::InvalidRgbaFormat
            | Self::InvalidIndexedFormat
            | Self::InvalidColorTableFormat
            | Self::InvalidColorStandard
            | Self::InvalidValue
            | Self::InvalidSize
            | Self::InvalidPosition
            | Self::InvalidCropRect
            | Self::InvalidBlendFactor
            | Self::InvalidBlendEquation
            | Self::InvalidFlag
            | Self::InvalidDecoderProfile
            | Self::InvalidVideoMixerFeature
            | Self::InvalidVideoMixerParameter
            | Self::InvalidVideoMixerAttribute
            | Self::InvalidVideoMixerPictureStructure
            | Self::InvalidFuncId
            | Self::InvalidStructVersion
            | Self::HandleDeviceMismatch => Err(VlcError::InvalidArg(format!("{self:?}"))),
            Self::DisplayPreempted
            | Self::HandleDead
            | Self::HandleNotDestroyed
            | Self::Error => Err(VlcError::Generic(format!("VDPAU error: {self:?}"))),
        }
    }
}

impl fmt::Display for VdpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for VdpStatus {}

/// VDPAU function identifiers (`VdpFuncId`), matching the exact slot layout of `vdp_vtable_t`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpFuncId {
    GetErrorString = 0,
    GetProcAddress = 1,
    GetApiVersion = 2,
    Dummy3 = 3,
    GetInformationString = 4,
    DeviceDestroy = 5,
    GenerateCscMatrix = 6,
    VideoSurfaceQueryCapabilities = 7,
    VideoSurfaceQueryGetPutBitsYCbCrCapabilities = 8,
    VideoSurfaceCreate = 9,
    VideoSurfaceDestroy = 10,
    VideoSurfaceGetParameters = 11,
    VideoSurfaceGetBitsYCbCr = 12,
    VideoSurfacePutBitsYCbCr = 13,
    OutputSurfaceQueryCapabilities = 14,
    OutputSurfaceQueryGetPutBitsNativeCapabilities = 15,
    OutputSurfaceQueryPutBitsIndexedCapabilities = 16,
    OutputSurfaceQueryPutBitsYCbCrCapabilities = 17,
    OutputSurfaceCreate = 18,
    OutputSurfaceDestroy = 19,
    OutputSurfaceGetParameters = 20,
    OutputSurfaceGetBitsNative = 21,
    OutputSurfacePutBitsNative = 22,
    OutputSurfacePutBitsIndexed = 23,
    OutputSurfacePutBitsYCbCr = 24,
    BitmapSurfaceQueryCapabilities = 25,
    BitmapSurfaceCreate = 26,
    BitmapSurfaceDestroy = 27,
    BitmapSurfaceGetParameters = 28,
    BitmapSurfacePutBitsNative = 29,
    Dummy30 = 30,
    Dummy31 = 31,
    Dummy32 = 32,
    OutputSurfaceRenderOutputSurface = 33,
    OutputSurfaceRenderBitmapSurface = 34,
    OutputSurfaceRenderVideoSurfaceLuma = 35,
    DecoderQueryCapabilities = 36,
    DecoderCreate = 37,
    DecoderDestroy = 38,
    DecoderGetParameters = 39,
    DecoderRender = 40,
    VideoMixerQueryFeatureSupport = 41,
    VideoMixerQueryParameterSupport = 42,
    VideoMixerQueryAttributeSupport = 43,
    VideoMixerQueryParameterValueRange = 44,
    VideoMixerQueryAttributeValueRange = 45,
    VideoMixerCreate = 46,
    VideoMixerSetFeatureEnables = 47,
    VideoMixerSetAttributeValues = 48,
    VideoMixerGetFeatureSupport = 49,
    VideoMixerGetFeatureEnables = 50,
    VideoMixerGetParameterValues = 51,
    VideoMixerGetAttributeValues = 52,
    VideoMixerDestroy = 53,
    VideoMixerRender = 54,
    PresentationQueueTargetDestroy = 55,
    PresentationQueueCreate = 56,
    PresentationQueueDestroy = 57,
    PresentationQueueSetBackgroundColor = 58,
    PresentationQueueGetBackgroundColor = 59,
    Dummy60 = 60,
    Dummy61 = 61,
    PresentationQueueGetTime = 62,
    PresentationQueueDisplay = 63,
    PresentationQueueBlockUntilSurfaceIdle = 64,
    PresentationQueueQuerySurfaceStatus = 65,
    PreemptionCallbackRegister = 66,
    PresentationQueueTargetCreateX11 = VDP_FUNC_ID_BASE_WINSYS,
}

impl VdpFuncId {
    /// Converts a raw `VdpFuncId` integer into a `VdpFuncId` variant.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::GetErrorString),
            1 => Some(Self::GetProcAddress),
            2 => Some(Self::GetApiVersion),
            3 => Some(Self::Dummy3),
            4 => Some(Self::GetInformationString),
            5 => Some(Self::DeviceDestroy),
            6 => Some(Self::GenerateCscMatrix),
            7 => Some(Self::VideoSurfaceQueryCapabilities),
            8 => Some(Self::VideoSurfaceQueryGetPutBitsYCbCrCapabilities),
            9 => Some(Self::VideoSurfaceCreate),
            10 => Some(Self::VideoSurfaceDestroy),
            11 => Some(Self::VideoSurfaceGetParameters),
            12 => Some(Self::VideoSurfaceGetBitsYCbCr),
            13 => Some(Self::VideoSurfacePutBitsYCbCr),
            14 => Some(Self::OutputSurfaceQueryCapabilities),
            15 => Some(Self::OutputSurfaceQueryGetPutBitsNativeCapabilities),
            16 => Some(Self::OutputSurfaceQueryPutBitsIndexedCapabilities),
            17 => Some(Self::OutputSurfaceQueryPutBitsYCbCrCapabilities),
            18 => Some(Self::OutputSurfaceCreate),
            19 => Some(Self::OutputSurfaceDestroy),
            20 => Some(Self::OutputSurfaceGetParameters),
            21 => Some(Self::OutputSurfaceGetBitsNative),
            22 => Some(Self::OutputSurfacePutBitsNative),
            23 => Some(Self::OutputSurfacePutBitsIndexed),
            24 => Some(Self::OutputSurfacePutBitsYCbCr),
            25 => Some(Self::BitmapSurfaceQueryCapabilities),
            26 => Some(Self::BitmapSurfaceCreate),
            27 => Some(Self::BitmapSurfaceDestroy),
            28 => Some(Self::BitmapSurfaceGetParameters),
            29 => Some(Self::BitmapSurfacePutBitsNative),
            30 => Some(Self::Dummy30),
            31 => Some(Self::Dummy31),
            32 => Some(Self::Dummy32),
            33 => Some(Self::OutputSurfaceRenderOutputSurface),
            34 => Some(Self::OutputSurfaceRenderBitmapSurface),
            35 => Some(Self::OutputSurfaceRenderVideoSurfaceLuma),
            36 => Some(Self::DecoderQueryCapabilities),
            37 => Some(Self::DecoderCreate),
            38 => Some(Self::DecoderDestroy),
            39 => Some(Self::DecoderGetParameters),
            40 => Some(Self::DecoderRender),
            41 => Some(Self::VideoMixerQueryFeatureSupport),
            42 => Some(Self::VideoMixerQueryParameterSupport),
            43 => Some(Self::VideoMixerQueryAttributeSupport),
            44 => Some(Self::VideoMixerQueryParameterValueRange),
            45 => Some(Self::VideoMixerQueryAttributeValueRange),
            46 => Some(Self::VideoMixerCreate),
            47 => Some(Self::VideoMixerSetFeatureEnables),
            48 => Some(Self::VideoMixerSetAttributeValues),
            49 => Some(Self::VideoMixerGetFeatureSupport),
            50 => Some(Self::VideoMixerGetFeatureEnables),
            51 => Some(Self::VideoMixerGetParameterValues),
            52 => Some(Self::VideoMixerGetAttributeValues),
            53 => Some(Self::VideoMixerDestroy),
            54 => Some(Self::VideoMixerRender),
            55 => Some(Self::PresentationQueueTargetDestroy),
            56 => Some(Self::PresentationQueueCreate),
            57 => Some(Self::PresentationQueueDestroy),
            58 => Some(Self::PresentationQueueSetBackgroundColor),
            59 => Some(Self::PresentationQueueGetBackgroundColor),
            60 => Some(Self::Dummy60),
            61 => Some(Self::Dummy61),
            62 => Some(Self::PresentationQueueGetTime),
            63 => Some(Self::PresentationQueueDisplay),
            64 => Some(Self::PresentationQueueBlockUntilSurfaceIdle),
            65 => Some(Self::PresentationQueueQuerySurfaceStatus),
            66 => Some(Self::PreemptionCallbackRegister),
            VDP_FUNC_ID_BASE_WINSYS => Some(Self::PresentationQueueTargetCreateX11),
            _ => None,
        }
    }

    /// Returns the index in `VdpVtable` (`0..VDP_VTABLE_FUNC_COUNT`), or `None` for winsys extensions.
    pub const fn vtable_index(self) -> Option<usize> {
        let raw = self as u32;
        if (raw as usize) < VDP_VTABLE_FUNC_COUNT {
            Some(raw as usize)
        } else {
            None
        }
    }
}

/// VDPAU video surface chroma subsampling type (`VdpChromaType`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpChromaType {
    #[default]
    Chroma420 = 0,
    Chroma422 = 1,
    Chroma444 = 2,
}

/// VDPAU YCbCr pixel memory layout (`VdpYCbCrFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpYCbCrFormat {
    #[default]
    Yv12 = 0,
    Nv12 = 1,
    Uyvy = 2,
    Yuyv = 3,
    Y8u8v8a8 = 4,
    V8u8y8a8 = 5,
}

/// VDPAU RGBA surface format (`VdpRGBAFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpRGBAFormat {
    #[default]
    B8G8R8A8 = 0,
    R8G8B8A8 = 1,
    R10G10B10A2 = 2,
    B10G10R10A2 = 3,
    A8 = 4,
}

/// VDPAU indexed surface format (`VdpIndexedFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpIndexedFormat {
    #[default]
    A4I4 = 0,
    I4A4 = 1,
    A8I8 = 2,
    I8A8 = 3,
}

/// VDPAU color table format (`VdpColorTableFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpColorTableFormat {
    #[default]
    B8G8R8X8 = 0,
}

/// VDPAU color standard (`VdpColorStandard`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpColorStandard {
    #[default]
    ItuRBT601 = 0,
    ItuRBT709 = 1,
    Smpte240M = 2,
}

/// VDPAU decoder profile (`VdpDecoderProfile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpDecoderProfile(pub u32);

impl VdpDecoderProfile {
    pub const MPEG1: Self = Self(0);
    pub const MPEG2_SIMPLE: Self = Self(1);
    pub const MPEG2_MAIN: Self = Self(2);
    pub const H264_BASELINE: Self = Self(6);
    pub const H264_MAIN: Self = Self(7);
    pub const H264_HIGH: Self = Self(8);
    pub const VC1_SIMPLE: Self = Self(9);
    pub const VC1_MAIN: Self = Self(10);
    pub const VC1_ADVANCED: Self = Self(11);
    pub const MPEG4_PART2_SP: Self = Self(12);
    pub const MPEG4_PART2_ASP: Self = Self(13);
    pub const H264_CONSTRAINED_BASELINE: Self = Self(22);
    pub const H264_EXTENDED: Self = Self(23);
    pub const H264_PROGRESSIVE_HIGH: Self = Self(24);
    pub const H264_CONSTRAINED_HIGH: Self = Self(25);
    pub const H264_HIGH_444_PREDICTIVE: Self = Self(26);
    pub const HEVC_MAIN: Self = Self(100);
    pub const HEVC_MAIN_10: Self = Self(101);
    pub const HEVC_MAIN_STILL: Self = Self(102);
    pub const HEVC_MAIN_12: Self = Self(103);
    pub const HEVC_MAIN_444: Self = Self(104);
}

/// VDPAU video mixer feature ID (`VdpVideoMixerFeature`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpVideoMixerFeature(pub u32);

impl VdpVideoMixerFeature {
    pub const DEINTERLACE_TEMPORAL: Self = Self(0);
    pub const DEINTERLACE_TEMPORAL_SPATIAL: Self = Self(1);
    pub const INVERSE_TELECINE: Self = Self(2);
    pub const NOISE_REDUCTION: Self = Self(3);
    pub const SHARPNESS: Self = Self(4);
    pub const LUMA_KEY: Self = Self(5);
    pub const HIGH_QUALITY_SCALING_L1: Self = Self(11);
}

/// VDPAU video mixer parameter ID (`VdpVideoMixerParameter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpVideoMixerParameter(pub u32);

impl VdpVideoMixerParameter {
    pub const VIDEO_SURFACE_WIDTH: Self = Self(0);
    pub const VIDEO_SURFACE_HEIGHT: Self = Self(1);
    pub const CHROMA_TYPE: Self = Self(2);
    pub const LAYERS: Self = Self(3);
}

/// VDPAU video mixer attribute ID (`VdpVideoMixerAttribute`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpVideoMixerAttribute(pub u32);

impl VdpVideoMixerAttribute {
    pub const BACKGROUND_COLOR: Self = Self(0);
    pub const CSC_MATRIX: Self = Self(1);
    pub const NOISE_REDUCTION_LEVEL: Self = Self(2);
    pub const SHARPNESS_LEVEL: Self = Self(3);
    pub const LUMA_KEY_MIN_LUMA: Self = Self(4);
    pub const LUMA_KEY_MAX_LUMA: Self = Self(5);
    pub const SKIP_CHROMA_DEINTERLACE: Self = Self(6);
}

/// Picture structure passed to `vdp_video_mixer_render` (`VdpVideoMixerPictureStructure`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpVideoMixerPictureStructure {
    TopField = 0,
    BottomField = 1,
    #[default]
    Frame = 2,
}

/// Presentation queue surface status (`VdpPresentationQueueStatus`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpPresentationQueueStatus {
    #[default]
    Idle = 0,
    Queued = 1,
    Visible = 2,
}

/// Output surface blend factor (`VdpOutputSurfaceRenderBlendFactor`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpOutputSurfaceRenderBlendFactor {
    Zero = 0,
    #[default]
    One = 1,
    SrcColor = 2,
    OneMinusSrcColor = 3,
    SrcAlpha = 4,
    OneMinusSrcAlpha = 5,
    DstAlpha = 6,
    OneMinusDstAlpha = 7,
    DstColor = 8,
    OneMinusDstColor = 9,
    SrcAlphaSaturate = 10,
    ConstantColor = 11,
    OneMinusConstantColor = 12,
    ConstantAlpha = 13,
    OneMinusConstantAlpha = 14,
}

/// Output surface blend equation (`VdpOutputSurfaceRenderBlendEquation`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpOutputSurfaceRenderBlendEquation {
    #[default]
    Add = 0,
    Subtract = 1,
    ReverseSubtract = 2,
    Min = 3,
    Max = 4,
}

/// 2D rectangle (`VdpRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpRect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

/// RGBA floating-point color (`VdpColor`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VdpColor {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

/// ProcAmp color adjustment parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            struct_version: VDP_PROCAMP_VERSION,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// Output surface render blend configuration (`VdpOutputSurfaceRenderBlendState`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpOutputSurfaceRenderBlendState {
    pub struct_version: u32,
    pub blend_factor_source_color: VdpOutputSurfaceRenderBlendFactor,
    pub blend_factor_source_alpha: VdpOutputSurfaceRenderBlendFactor,
    pub blend_factor_destination_color: VdpOutputSurfaceRenderBlendFactor,
    pub blend_factor_destination_alpha: VdpOutputSurfaceRenderBlendFactor,
    pub blend_equation_color: VdpOutputSurfaceRenderBlendEquation,
    pub blend_equation_alpha: VdpOutputSurfaceRenderBlendEquation,
    pub blend_constant: VdpColor,
}

impl Default for VdpOutputSurfaceRenderBlendState {
    fn default() -> Self {
        Self {
            struct_version: VDP_OUTPUT_SURFACE_RENDER_BLEND_STATE_VERSION,
            blend_factor_source_color: VdpOutputSurfaceRenderBlendFactor::One,
            blend_factor_source_alpha: VdpOutputSurfaceRenderBlendFactor::One,
            blend_factor_destination_color: VdpOutputSurfaceRenderBlendFactor::Zero,
            blend_factor_destination_alpha: VdpOutputSurfaceRenderBlendFactor::Zero,
            blend_equation_color: VdpOutputSurfaceRenderBlendEquation::Add,
            blend_equation_alpha: VdpOutputSurfaceRenderBlendEquation::Add,
            blend_constant: VdpColor::default(),
        }
    }
}

/// Composition layer passed to `vdp_video_mixer_render` (`VdpLayer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VdpLayer {
    pub struct_version: u32,
    pub source_surface: VdpOutputSurface,
    pub source_rect: Option<VdpRect>,
    pub destination_rect: Option<VdpRect>,
}

/// Coded bitstream buffer passed to `vdp_decoder_render` (`VdpBitstreamBuffer`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VdpBitstreamBuffer {
    pub struct_version: u32,
    pub bitstream: Vec<u8>,
}

/// Picture parameter payload passed to `vdp_decoder_render` (`VdpPictureInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VdpPictureInfo {
    pub profile: VdpDecoderProfile,
    pub payload: Vec<u8>,
}

/// Typed representation of dynamically-typed VDPAU parameter/attribute `void *` values.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum VdpParamValue {
    #[default]
    None,
    Bool(VdpBool),
    U8(u8),
    U32(u32),
    I32(i32),
    F32(f32),
    ChromaType(VdpChromaType),
    Color(VdpColor),
    CscMatrix(VdpCSCMatrix),
    Procamp(VdpProcamp),
    Bytes(Vec<u8>),
}

/// Preemption notification callback (`VdpPreemptionCallback`).
pub type VdpPreemptionCallback = Arc<dyn Fn(VdpDevice, usize) + Send + Sync>;

/// Safe callback types matching each slot in `vdp_vtable_t`.
pub type VdpGetErrorStringFn = Arc<dyn Fn(VdpStatus) -> Cow<'static, str> + Send + Sync>;
pub type VdpGetProcAddressFn =
    Arc<dyn Fn(VdpDevice, VdpFuncId, &mut Option<VdpProcEntry>) -> VdpStatus + Send + Sync>;
pub type VdpGetApiVersionFn = Arc<dyn Fn(&mut u32) -> VdpStatus + Send + Sync>;
pub type VdpGetInformationStringFn = Arc<dyn Fn(&mut Cow<'static, str>) -> VdpStatus + Send + Sync>;
pub type VdpDeviceDestroyFn = Arc<dyn Fn(VdpDevice) -> VdpStatus + Send + Sync>;
pub type VdpGenerateCscMatrixFn =
    Arc<dyn Fn(Option<&mut VdpProcamp>, VdpColorStandard, &mut VdpCSCMatrix) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceQueryCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpChromaType, &mut VdpBool, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceQueryGetPutBitsYCbCrCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpChromaType, VdpYCbCrFormat, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceCreateFn =
    Arc<dyn Fn(VdpDevice, VdpChromaType, u32, u32, &mut VdpVideoSurface) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceDestroyFn = Arc<dyn Fn(VdpVideoSurface) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceGetParametersFn =
    Arc<dyn Fn(VdpVideoSurface, &mut VdpChromaType, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfaceGetBitsYCbCrFn =
    Arc<dyn Fn(VdpVideoSurface, VdpYCbCrFormat, &mut [&mut [u8]], &[u32]) -> VdpStatus + Send + Sync>;
pub type VdpVideoSurfacePutBitsYCbCrFn =
    Arc<dyn Fn(VdpVideoSurface, VdpYCbCrFormat, &[&[u8]], &[u32]) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceQueryCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, &mut VdpBool, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceQueryGetPutBitsNativeCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceQueryPutBitsIndexedCapabilitiesFn = Arc<
    dyn Fn(VdpDevice, VdpRGBAFormat, VdpIndexedFormat, VdpColorTableFormat, &mut VdpBool) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpOutputSurfaceQueryPutBitsYCbCrCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, VdpYCbCrFormat, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceCreateFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, u32, u32, &mut VdpOutputSurface) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceDestroyFn = Arc<dyn Fn(VdpOutputSurface) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceGetParametersFn =
    Arc<dyn Fn(VdpOutputSurface, &mut VdpRGBAFormat, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceGetBitsNativeFn =
    Arc<dyn Fn(VdpOutputSurface, Option<&VdpRect>, &mut [&mut [u8]], &[u32]) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfacePutBitsNativeFn =
    Arc<dyn Fn(VdpOutputSurface, &[&[u8]], &[u32], Option<&VdpRect>) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfacePutBitsIndexedFn = Arc<
    dyn Fn(
            VdpOutputSurface,
            VdpIndexedFormat,
            &[&[u8]],
            &[u32],
            Option<&VdpRect>,
            VdpColorTableFormat,
            &[u8],
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpOutputSurfacePutBitsYCbCrFn = Arc<
    dyn Fn(
            VdpOutputSurface,
            VdpYCbCrFormat,
            &[&[u8]],
            &[u32],
            Option<&VdpRect>,
            Option<&VdpCSCMatrix>,
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpBitmapSurfaceQueryCapabilitiesFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, &mut VdpBool, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpBitmapSurfaceCreateFn =
    Arc<dyn Fn(VdpDevice, VdpRGBAFormat, u32, u32, VdpBool, &mut VdpBitmapSurface) -> VdpStatus + Send + Sync>;
pub type VdpBitmapSurfaceDestroyFn = Arc<dyn Fn(VdpBitmapSurface) -> VdpStatus + Send + Sync>;
pub type VdpBitmapSurfaceGetParametersFn = Arc<
    dyn Fn(VdpBitmapSurface, &mut VdpRGBAFormat, &mut u32, &mut u32, &mut VdpBool) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpBitmapSurfacePutBitsNativeFn =
    Arc<dyn Fn(VdpBitmapSurface, &[&[u8]], &[u32], Option<&VdpRect>) -> VdpStatus + Send + Sync>;
pub type VdpOutputSurfaceRenderOutputSurfaceFn = Arc<
    dyn Fn(
            VdpOutputSurface,
            Option<&VdpRect>,
            VdpOutputSurface,
            Option<&VdpRect>,
            Option<&[VdpColor]>,
            Option<&VdpOutputSurfaceRenderBlendState>,
            u32,
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpOutputSurfaceRenderBitmapSurfaceFn = Arc<
    dyn Fn(
            VdpOutputSurface,
            Option<&VdpRect>,
            VdpBitmapSurface,
            Option<&VdpRect>,
            Option<&[VdpColor]>,
            Option<&VdpOutputSurfaceRenderBlendState>,
            u32,
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpDecoderQueryCapabilitiesFn = Arc<
    dyn Fn(VdpDevice, VdpDecoderProfile, &mut VdpBool, &mut u32, &mut u32, &mut u32, &mut u32) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpDecoderCreateFn =
    Arc<dyn Fn(VdpDevice, VdpDecoderProfile, u32, u32, u32, &mut VdpDecoder) -> VdpStatus + Send + Sync>;
pub type VdpDecoderDestroyFn = Arc<dyn Fn(VdpDecoder) -> VdpStatus + Send + Sync>;
pub type VdpDecoderGetParametersFn =
    Arc<dyn Fn(VdpDecoder, &mut VdpDecoderProfile, &mut u32, &mut u32) -> VdpStatus + Send + Sync>;
pub type VdpDecoderRenderFn =
    Arc<dyn Fn(VdpDecoder, VdpVideoSurface, &VdpPictureInfo, &[VdpBitstreamBuffer]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerQueryFeatureSupportFn =
    Arc<dyn Fn(VdpDevice, VdpVideoMixerFeature, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerQueryParameterSupportFn =
    Arc<dyn Fn(VdpDevice, VdpVideoMixerParameter, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerQueryAttributeSupportFn =
    Arc<dyn Fn(VdpDevice, VdpVideoMixerAttribute, &mut VdpBool) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerQueryParameterValueRangeFn =
    Arc<dyn Fn(VdpDevice, VdpVideoMixerParameter, &mut VdpParamValue, &mut VdpParamValue) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerQueryAttributeValueRangeFn =
    Arc<dyn Fn(VdpDevice, VdpVideoMixerAttribute, &mut VdpParamValue, &mut VdpParamValue) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerCreateFn = Arc<
    dyn Fn(
            VdpDevice,
            &[VdpVideoMixerFeature],
            &[VdpVideoMixerParameter],
            &[VdpParamValue],
            &mut VdpVideoMixer,
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpVideoMixerSetFeatureEnablesFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerFeature], &[VdpBool]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerSetAttributeValuesFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerAttribute], &[VdpParamValue]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerGetFeatureSupportFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerFeature], &mut [VdpBool]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerGetFeatureEnablesFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerFeature], &mut [VdpBool]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerGetParameterValuesFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerParameter], &mut [VdpParamValue]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerGetAttributeValuesFn =
    Arc<dyn Fn(VdpVideoMixer, &[VdpVideoMixerAttribute], &mut [VdpParamValue]) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerDestroyFn = Arc<dyn Fn(VdpVideoMixer) -> VdpStatus + Send + Sync>;
pub type VdpVideoMixerRenderFn = Arc<
    dyn Fn(
            VdpVideoMixer,
            VdpOutputSurface,
            Option<&VdpRect>,
            VdpVideoMixerPictureStructure,
            &[VdpVideoSurface],
            VdpVideoSurface,
            &[VdpVideoSurface],
            Option<&VdpRect>,
            VdpOutputSurface,
            Option<&VdpRect>,
            Option<&VdpRect>,
            &[VdpLayer],
        ) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpPresentationQueueTargetDestroyFn =
    Arc<dyn Fn(VdpPresentationQueueTarget) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueCreateFn =
    Arc<dyn Fn(VdpDevice, VdpPresentationQueueTarget, &mut VdpPresentationQueue) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueDestroyFn = Arc<dyn Fn(VdpPresentationQueue) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueSetBackgroundColorFn =
    Arc<dyn Fn(VdpPresentationQueue, &mut VdpColor) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueGetBackgroundColorFn =
    Arc<dyn Fn(VdpPresentationQueue, &mut VdpColor) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueGetTimeFn =
    Arc<dyn Fn(VdpPresentationQueue, &mut VdpTime) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueDisplayFn =
    Arc<dyn Fn(VdpPresentationQueue, VdpOutputSurface, u32, u32, VdpTime) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueBlockUntilSurfaceIdleFn =
    Arc<dyn Fn(VdpPresentationQueue, VdpOutputSurface, &mut VdpTime) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueQuerySurfaceStatusFn = Arc<
    dyn Fn(VdpPresentationQueue, VdpOutputSurface, &mut VdpPresentationQueueStatus, &mut VdpTime) -> VdpStatus
        + Send
        + Sync,
>;
pub type VdpPreemptionCallbackRegisterFn =
    Arc<dyn Fn(VdpDevice, Option<VdpPreemptionCallback>, usize) -> VdpStatus + Send + Sync>;
pub type VdpPresentationQueueTargetCreateX11Fn =
    Arc<dyn Fn(VdpDevice, u32, &mut VdpPresentationQueueTarget) -> VdpStatus + Send + Sync>;
pub type VdpOpaqueProcFn = Arc<dyn Fn() -> VdpStatus + Send + Sync>;

/// Entry returned by `vdp_get_proc_address` for populating `VdpVtable` or winsys functions.
#[derive(Clone)]
pub enum VdpProcEntry {
    GetErrorString(VdpGetErrorStringFn),
    GetProcAddress(VdpGetProcAddressFn),
    GetApiVersion(VdpGetApiVersionFn),
    Dummy3(VdpOpaqueProcFn),
    GetInformationString(VdpGetInformationStringFn),
    DeviceDestroy(VdpDeviceDestroyFn),
    GenerateCscMatrix(VdpGenerateCscMatrixFn),
    VideoSurfaceQueryCapabilities(VdpVideoSurfaceQueryCapabilitiesFn),
    VideoSurfaceQueryGetPutBitsYCbCrCapabilities(VdpVideoSurfaceQueryGetPutBitsYCbCrCapabilitiesFn),
    VideoSurfaceCreate(VdpVideoSurfaceCreateFn),
    VideoSurfaceDestroy(VdpVideoSurfaceDestroyFn),
    VideoSurfaceGetParameters(VdpVideoSurfaceGetParametersFn),
    VideoSurfaceGetBitsYCbCr(VdpVideoSurfaceGetBitsYCbCrFn),
    VideoSurfacePutBitsYCbCr(VdpVideoSurfacePutBitsYCbCrFn),
    OutputSurfaceQueryCapabilities(VdpOutputSurfaceQueryCapabilitiesFn),
    OutputSurfaceQueryGetPutBitsNativeCapabilities(VdpOutputSurfaceQueryGetPutBitsNativeCapabilitiesFn),
    OutputSurfaceQueryPutBitsIndexedCapabilities(VdpOutputSurfaceQueryPutBitsIndexedCapabilitiesFn),
    OutputSurfaceQueryPutBitsYCbCrCapabilities(VdpOutputSurfaceQueryPutBitsYCbCrCapabilitiesFn),
    OutputSurfaceCreate(VdpOutputSurfaceCreateFn),
    OutputSurfaceDestroy(VdpOutputSurfaceDestroyFn),
    OutputSurfaceGetParameters(VdpOutputSurfaceGetParametersFn),
    OutputSurfaceGetBitsNative(VdpOutputSurfaceGetBitsNativeFn),
    OutputSurfacePutBitsNative(VdpOutputSurfacePutBitsNativeFn),
    OutputSurfacePutBitsIndexed(VdpOutputSurfacePutBitsIndexedFn),
    OutputSurfacePutBitsYCbCr(VdpOutputSurfacePutBitsYCbCrFn),
    BitmapSurfaceQueryCapabilities(VdpBitmapSurfaceQueryCapabilitiesFn),
    BitmapSurfaceCreate(VdpBitmapSurfaceCreateFn),
    BitmapSurfaceDestroy(VdpBitmapSurfaceDestroyFn),
    BitmapSurfaceGetParameters(VdpBitmapSurfaceGetParametersFn),
    BitmapSurfacePutBitsNative(VdpBitmapSurfacePutBitsNativeFn),
    Dummy30(VdpOpaqueProcFn),
    Dummy31(VdpOpaqueProcFn),
    Dummy32(VdpOpaqueProcFn),
    OutputSurfaceRenderOutputSurface(VdpOutputSurfaceRenderOutputSurfaceFn),
    OutputSurfaceRenderBitmapSurface(VdpOutputSurfaceRenderBitmapSurfaceFn),
    OutputSurfaceRenderVideoSurfaceLuma(VdpOpaqueProcFn),
    DecoderQueryCapabilities(VdpDecoderQueryCapabilitiesFn),
    DecoderCreate(VdpDecoderCreateFn),
    DecoderDestroy(VdpDecoderDestroyFn),
    DecoderGetParameters(VdpDecoderGetParametersFn),
    DecoderRender(VdpDecoderRenderFn),
    VideoMixerQueryFeatureSupport(VdpVideoMixerQueryFeatureSupportFn),
    VideoMixerQueryParameterSupport(VdpVideoMixerQueryParameterSupportFn),
    VideoMixerQueryAttributeSupport(VdpVideoMixerQueryAttributeSupportFn),
    VideoMixerQueryParameterValueRange(VdpVideoMixerQueryParameterValueRangeFn),
    VideoMixerQueryAttributeValueRange(VdpVideoMixerQueryAttributeValueRangeFn),
    VideoMixerCreate(VdpVideoMixerCreateFn),
    VideoMixerSetFeatureEnables(VdpVideoMixerSetFeatureEnablesFn),
    VideoMixerSetAttributeValues(VdpVideoMixerSetAttributeValuesFn),
    VideoMixerGetFeatureSupport(VdpVideoMixerGetFeatureSupportFn),
    VideoMixerGetFeatureEnables(VdpVideoMixerGetFeatureEnablesFn),
    VideoMixerGetParameterValues(VdpVideoMixerGetParameterValuesFn),
    VideoMixerGetAttributeValues(VdpVideoMixerGetAttributeValuesFn),
    VideoMixerDestroy(VdpVideoMixerDestroyFn),
    VideoMixerRender(VdpVideoMixerRenderFn),
    PresentationQueueTargetDestroy(VdpPresentationQueueTargetDestroyFn),
    PresentationQueueCreate(VdpPresentationQueueCreateFn),
    PresentationQueueDestroy(VdpPresentationQueueDestroyFn),
    PresentationQueueSetBackgroundColor(VdpPresentationQueueSetBackgroundColorFn),
    PresentationQueueGetBackgroundColor(VdpPresentationQueueGetBackgroundColorFn),
    Dummy60(VdpOpaqueProcFn),
    Dummy61(VdpOpaqueProcFn),
    PresentationQueueGetTime(VdpPresentationQueueGetTimeFn),
    PresentationQueueDisplay(VdpPresentationQueueDisplayFn),
    PresentationQueueBlockUntilSurfaceIdle(VdpPresentationQueueBlockUntilSurfaceIdleFn),
    PresentationQueueQuerySurfaceStatus(VdpPresentationQueueQuerySurfaceStatusFn),
    PreemptionCallbackRegister(VdpPreemptionCallbackRegisterFn),
    PresentationQueueTargetCreateX11(VdpPresentationQueueTargetCreateX11Fn),
}

/// VDPAU function table (`vdp_vtable_t`) containing all 67 slots indexed by `VdpFuncId`.
#[derive(Default, Clone)]
pub struct VdpVtable {
    pub get_error_string: Option<VdpGetErrorStringFn>,
    pub get_proc_address: Option<VdpGetProcAddressFn>,
    pub get_api_version: Option<VdpGetApiVersionFn>,
    pub dummy3: Option<VdpOpaqueProcFn>,
    pub get_information_string: Option<VdpGetInformationStringFn>,
    pub device_destroy: Option<VdpDeviceDestroyFn>,
    pub generate_csc_matrix: Option<VdpGenerateCscMatrixFn>,
    pub video_surface_query_capabilities: Option<VdpVideoSurfaceQueryCapabilitiesFn>,
    pub video_surface_query_get_put_bits_y_cb_cr_capabilities:
        Option<VdpVideoSurfaceQueryGetPutBitsYCbCrCapabilitiesFn>,
    pub video_surface_create: Option<VdpVideoSurfaceCreateFn>,
    pub video_surface_destroy: Option<VdpVideoSurfaceDestroyFn>,
    pub video_surface_get_parameters: Option<VdpVideoSurfaceGetParametersFn>,
    pub video_surface_get_bits_y_cb_cr: Option<VdpVideoSurfaceGetBitsYCbCrFn>,
    pub video_surface_put_bits_y_cb_cr: Option<VdpVideoSurfacePutBitsYCbCrFn>,
    pub output_surface_query_capabilities: Option<VdpOutputSurfaceQueryCapabilitiesFn>,
    pub output_surface_query_get_put_bits_native_capabilities:
        Option<VdpOutputSurfaceQueryGetPutBitsNativeCapabilitiesFn>,
    pub output_surface_query_put_bits_indexed_capabilities:
        Option<VdpOutputSurfaceQueryPutBitsIndexedCapabilitiesFn>,
    pub output_surface_query_put_bits_y_cb_cr_capabilities:
        Option<VdpOutputSurfaceQueryPutBitsYCbCrCapabilitiesFn>,
    pub output_surface_create: Option<VdpOutputSurfaceCreateFn>,
    pub output_surface_destroy: Option<VdpOutputSurfaceDestroyFn>,
    pub output_surface_get_parameters: Option<VdpOutputSurfaceGetParametersFn>,
    pub output_surface_get_bits_native: Option<VdpOutputSurfaceGetBitsNativeFn>,
    pub output_surface_put_bits_native: Option<VdpOutputSurfacePutBitsNativeFn>,
    pub output_surface_put_bits_indexed: Option<VdpOutputSurfacePutBitsIndexedFn>,
    pub output_surface_put_bits_y_cb_cr: Option<VdpOutputSurfacePutBitsYCbCrFn>,
    pub bitmap_surface_query_capabilities: Option<VdpBitmapSurfaceQueryCapabilitiesFn>,
    pub bitmap_surface_create: Option<VdpBitmapSurfaceCreateFn>,
    pub bitmap_surface_destroy: Option<VdpBitmapSurfaceDestroyFn>,
    pub bitmap_surface_get_parameters: Option<VdpBitmapSurfaceGetParametersFn>,
    pub bitmap_surface_put_bits_native: Option<VdpBitmapSurfacePutBitsNativeFn>,
    pub dummy30: Option<VdpOpaqueProcFn>,
    pub dummy31: Option<VdpOpaqueProcFn>,
    pub dummy32: Option<VdpOpaqueProcFn>,
    pub output_surface_render_output_surface: Option<VdpOutputSurfaceRenderOutputSurfaceFn>,
    pub output_surface_render_bitmap_surface: Option<VdpOutputSurfaceRenderBitmapSurfaceFn>,
    pub output_surface_render_video_surface_luma: Option<VdpOpaqueProcFn>,
    pub decoder_query_capabilities: Option<VdpDecoderQueryCapabilitiesFn>,
    pub decoder_create: Option<VdpDecoderCreateFn>,
    pub decoder_destroy: Option<VdpDecoderDestroyFn>,
    pub decoder_get_parameters: Option<VdpDecoderGetParametersFn>,
    pub decoder_render: Option<VdpDecoderRenderFn>,
    pub video_mixer_query_feature_support: Option<VdpVideoMixerQueryFeatureSupportFn>,
    pub video_mixer_query_parameter_support: Option<VdpVideoMixerQueryParameterSupportFn>,
    pub video_mixer_query_attribute_support: Option<VdpVideoMixerQueryAttributeSupportFn>,
    pub video_mixer_query_parameter_value_range: Option<VdpVideoMixerQueryParameterValueRangeFn>,
    pub video_mixer_query_attribute_value_range: Option<VdpVideoMixerQueryAttributeValueRangeFn>,
    pub video_mixer_create: Option<VdpVideoMixerCreateFn>,
    pub video_mixer_set_feature_enables: Option<VdpVideoMixerSetFeatureEnablesFn>,
    pub video_mixer_set_attribute_values: Option<VdpVideoMixerSetAttributeValuesFn>,
    pub video_mixer_get_feature_support: Option<VdpVideoMixerGetFeatureSupportFn>,
    pub video_mixer_get_feature_enables: Option<VdpVideoMixerGetFeatureEnablesFn>,
    pub video_mixer_get_parameter_values: Option<VdpVideoMixerGetParameterValuesFn>,
    pub video_mixer_get_attribute_values: Option<VdpVideoMixerGetAttributeValuesFn>,
    pub video_mixer_destroy: Option<VdpVideoMixerDestroyFn>,
    pub video_mixer_render: Option<VdpVideoMixerRenderFn>,
    pub presentation_queue_target_destroy: Option<VdpPresentationQueueTargetDestroyFn>,
    pub presentation_queue_create: Option<VdpPresentationQueueCreateFn>,
    pub presentation_queue_destroy: Option<VdpPresentationQueueDestroyFn>,
    pub presentation_queue_set_background_color: Option<VdpPresentationQueueSetBackgroundColorFn>,
    pub presentation_queue_get_background_color: Option<VdpPresentationQueueGetBackgroundColorFn>,
    pub dummy60: Option<VdpOpaqueProcFn>,
    pub dummy61: Option<VdpOpaqueProcFn>,
    pub presentation_queue_get_time: Option<VdpPresentationQueueGetTimeFn>,
    pub presentation_queue_display: Option<VdpPresentationQueueDisplayFn>,
    pub presentation_queue_block_until_surface_idle:
        Option<VdpPresentationQueueBlockUntilSurfaceIdleFn>,
    pub presentation_queue_query_surface_status: Option<VdpPresentationQueueQuerySurfaceStatusFn>,
    pub preemption_callback_register: Option<VdpPreemptionCallbackRegisterFn>,
}

impl VdpVtable {
    /// Returns `true` if the vtable slot for `id` is populated.
    pub fn has_slot(&self, id: VdpFuncId) -> bool {
        match id {
            VdpFuncId::GetErrorString => self.get_error_string.is_some(),
            VdpFuncId::GetProcAddress => self.get_proc_address.is_some(),
            VdpFuncId::GetApiVersion => self.get_api_version.is_some(),
            VdpFuncId::Dummy3 => self.dummy3.is_some(),
            VdpFuncId::GetInformationString => self.get_information_string.is_some(),
            VdpFuncId::DeviceDestroy => self.device_destroy.is_some(),
            VdpFuncId::GenerateCscMatrix => self.generate_csc_matrix.is_some(),
            VdpFuncId::VideoSurfaceQueryCapabilities => {
                self.video_surface_query_capabilities.is_some()
            }
            VdpFuncId::VideoSurfaceQueryGetPutBitsYCbCrCapabilities => {
                self.video_surface_query_get_put_bits_y_cb_cr_capabilities.is_some()
            }
            VdpFuncId::VideoSurfaceCreate => self.video_surface_create.is_some(),
            VdpFuncId::VideoSurfaceDestroy => self.video_surface_destroy.is_some(),
            VdpFuncId::VideoSurfaceGetParameters => self.video_surface_get_parameters.is_some(),
            VdpFuncId::VideoSurfaceGetBitsYCbCr => self.video_surface_get_bits_y_cb_cr.is_some(),
            VdpFuncId::VideoSurfacePutBitsYCbCr => self.video_surface_put_bits_y_cb_cr.is_some(),
            VdpFuncId::OutputSurfaceQueryCapabilities => {
                self.output_surface_query_capabilities.is_some()
            }
            VdpFuncId::OutputSurfaceQueryGetPutBitsNativeCapabilities => {
                self.output_surface_query_get_put_bits_native_capabilities.is_some()
            }
            VdpFuncId::OutputSurfaceQueryPutBitsIndexedCapabilities => {
                self.output_surface_query_put_bits_indexed_capabilities.is_some()
            }
            VdpFuncId::OutputSurfaceQueryPutBitsYCbCrCapabilities => {
                self.output_surface_query_put_bits_y_cb_cr_capabilities.is_some()
            }
            VdpFuncId::OutputSurfaceCreate => self.output_surface_create.is_some(),
            VdpFuncId::OutputSurfaceDestroy => self.output_surface_destroy.is_some(),
            VdpFuncId::OutputSurfaceGetParameters => self.output_surface_get_parameters.is_some(),
            VdpFuncId::OutputSurfaceGetBitsNative => self.output_surface_get_bits_native.is_some(),
            VdpFuncId::OutputSurfacePutBitsNative => self.output_surface_put_bits_native.is_some(),
            VdpFuncId::OutputSurfacePutBitsIndexed => {
                self.output_surface_put_bits_indexed.is_some()
            }
            VdpFuncId::OutputSurfacePutBitsYCbCr => self.output_surface_put_bits_y_cb_cr.is_some(),
            VdpFuncId::BitmapSurfaceQueryCapabilities => {
                self.bitmap_surface_query_capabilities.is_some()
            }
            VdpFuncId::BitmapSurfaceCreate => self.bitmap_surface_create.is_some(),
            VdpFuncId::BitmapSurfaceDestroy => self.bitmap_surface_destroy.is_some(),
            VdpFuncId::BitmapSurfaceGetParameters => self.bitmap_surface_get_parameters.is_some(),
            VdpFuncId::BitmapSurfacePutBitsNative => self.bitmap_surface_put_bits_native.is_some(),
            VdpFuncId::Dummy30 => self.dummy30.is_some(),
            VdpFuncId::Dummy31 => self.dummy31.is_some(),
            VdpFuncId::Dummy32 => self.dummy32.is_some(),
            VdpFuncId::OutputSurfaceRenderOutputSurface => {
                self.output_surface_render_output_surface.is_some()
            }
            VdpFuncId::OutputSurfaceRenderBitmapSurface => {
                self.output_surface_render_bitmap_surface.is_some()
            }
            VdpFuncId::OutputSurfaceRenderVideoSurfaceLuma => {
                self.output_surface_render_video_surface_luma.is_some()
            }
            VdpFuncId::DecoderQueryCapabilities => self.decoder_query_capabilities.is_some(),
            VdpFuncId::DecoderCreate => self.decoder_create.is_some(),
            VdpFuncId::DecoderDestroy => self.decoder_destroy.is_some(),
            VdpFuncId::DecoderGetParameters => self.decoder_get_parameters.is_some(),
            VdpFuncId::DecoderRender => self.decoder_render.is_some(),
            VdpFuncId::VideoMixerQueryFeatureSupport => {
                self.video_mixer_query_feature_support.is_some()
            }
            VdpFuncId::VideoMixerQueryParameterSupport => {
                self.video_mixer_query_parameter_support.is_some()
            }
            VdpFuncId::VideoMixerQueryAttributeSupport => {
                self.video_mixer_query_attribute_support.is_some()
            }
            VdpFuncId::VideoMixerQueryParameterValueRange => {
                self.video_mixer_query_parameter_value_range.is_some()
            }
            VdpFuncId::VideoMixerQueryAttributeValueRange => {
                self.video_mixer_query_attribute_value_range.is_some()
            }
            VdpFuncId::VideoMixerCreate => self.video_mixer_create.is_some(),
            VdpFuncId::VideoMixerSetFeatureEnables => {
                self.video_mixer_set_feature_enables.is_some()
            }
            VdpFuncId::VideoMixerSetAttributeValues => {
                self.video_mixer_set_attribute_values.is_some()
            }
            VdpFuncId::VideoMixerGetFeatureSupport => {
                self.video_mixer_get_feature_support.is_some()
            }
            VdpFuncId::VideoMixerGetFeatureEnables => {
                self.video_mixer_get_feature_enables.is_some()
            }
            VdpFuncId::VideoMixerGetParameterValues => {
                self.video_mixer_get_parameter_values.is_some()
            }
            VdpFuncId::VideoMixerGetAttributeValues => {
                self.video_mixer_get_attribute_values.is_some()
            }
            VdpFuncId::VideoMixerDestroy => self.video_mixer_destroy.is_some(),
            VdpFuncId::VideoMixerRender => self.video_mixer_render.is_some(),
            VdpFuncId::PresentationQueueTargetDestroy => {
                self.presentation_queue_target_destroy.is_some()
            }
            VdpFuncId::PresentationQueueCreate => self.presentation_queue_create.is_some(),
            VdpFuncId::PresentationQueueDestroy => self.presentation_queue_destroy.is_some(),
            VdpFuncId::PresentationQueueSetBackgroundColor => {
                self.presentation_queue_set_background_color.is_some()
            }
            VdpFuncId::PresentationQueueGetBackgroundColor => {
                self.presentation_queue_get_background_color.is_some()
            }
            VdpFuncId::Dummy60 => self.dummy60.is_some(),
            VdpFuncId::Dummy61 => self.dummy61.is_some(),
            VdpFuncId::PresentationQueueGetTime => self.presentation_queue_get_time.is_some(),
            VdpFuncId::PresentationQueueDisplay => self.presentation_queue_display.is_some(),
            VdpFuncId::PresentationQueueBlockUntilSurfaceIdle => {
                self.presentation_queue_block_until_surface_idle.is_some()
            }
            VdpFuncId::PresentationQueueQuerySurfaceStatus => {
                self.presentation_queue_query_surface_status.is_some()
            }
            VdpFuncId::PreemptionCallbackRegister => self.preemption_callback_register.is_some(),
            VdpFuncId::PresentationQueueTargetCreateX11 => false,
        }
    }

    /// Populates or clears the vtable slot for `id`.
    pub fn set_slot(&mut self, id: VdpFuncId, entry: Option<VdpProcEntry>) -> VdpStatus {
        match (id, entry) {
            (VdpFuncId::GetErrorString, None) => self.get_error_string = None,
            (VdpFuncId::GetErrorString, Some(VdpProcEntry::GetErrorString(f))) => {
                self.get_error_string = Some(f)
            }
            (VdpFuncId::GetProcAddress, None) => self.get_proc_address = None,
            (VdpFuncId::GetProcAddress, Some(VdpProcEntry::GetProcAddress(f))) => {
                self.get_proc_address = Some(f)
            }
            (VdpFuncId::GetApiVersion, None) => self.get_api_version = None,
            (VdpFuncId::GetApiVersion, Some(VdpProcEntry::GetApiVersion(f))) => {
                self.get_api_version = Some(f)
            }
            (VdpFuncId::Dummy3, None) => self.dummy3 = None,
            (VdpFuncId::Dummy3, Some(VdpProcEntry::Dummy3(f))) => self.dummy3 = Some(f),
            (VdpFuncId::GetInformationString, None) => self.get_information_string = None,
            (VdpFuncId::GetInformationString, Some(VdpProcEntry::GetInformationString(f))) => {
                self.get_information_string = Some(f)
            }
            (VdpFuncId::DeviceDestroy, None) => self.device_destroy = None,
            (VdpFuncId::DeviceDestroy, Some(VdpProcEntry::DeviceDestroy(f))) => {
                self.device_destroy = Some(f)
            }
            (VdpFuncId::GenerateCscMatrix, None) => self.generate_csc_matrix = None,
            (VdpFuncId::GenerateCscMatrix, Some(VdpProcEntry::GenerateCscMatrix(f))) => {
                self.generate_csc_matrix = Some(f)
            }
            (VdpFuncId::VideoSurfaceQueryCapabilities, None) => {
                self.video_surface_query_capabilities = None
            }
            (
                VdpFuncId::VideoSurfaceQueryCapabilities,
                Some(VdpProcEntry::VideoSurfaceQueryCapabilities(f)),
            ) => self.video_surface_query_capabilities = Some(f),
            (VdpFuncId::VideoSurfaceQueryGetPutBitsYCbCrCapabilities, None) => {
                self.video_surface_query_get_put_bits_y_cb_cr_capabilities = None
            }
            (
                VdpFuncId::VideoSurfaceQueryGetPutBitsYCbCrCapabilities,
                Some(VdpProcEntry::VideoSurfaceQueryGetPutBitsYCbCrCapabilities(f)),
            ) => self.video_surface_query_get_put_bits_y_cb_cr_capabilities = Some(f),
            (VdpFuncId::VideoSurfaceCreate, None) => self.video_surface_create = None,
            (VdpFuncId::VideoSurfaceCreate, Some(VdpProcEntry::VideoSurfaceCreate(f))) => {
                self.video_surface_create = Some(f)
            }
            (VdpFuncId::VideoSurfaceDestroy, None) => self.video_surface_destroy = None,
            (VdpFuncId::VideoSurfaceDestroy, Some(VdpProcEntry::VideoSurfaceDestroy(f))) => {
                self.video_surface_destroy = Some(f)
            }
            (VdpFuncId::VideoSurfaceGetParameters, None) => {
                self.video_surface_get_parameters = None
            }
            (
                VdpFuncId::VideoSurfaceGetParameters,
                Some(VdpProcEntry::VideoSurfaceGetParameters(f)),
            ) => self.video_surface_get_parameters = Some(f),
            (VdpFuncId::VideoSurfaceGetBitsYCbCr, None) => {
                self.video_surface_get_bits_y_cb_cr = None
            }
            (
                VdpFuncId::VideoSurfaceGetBitsYCbCr,
                Some(VdpProcEntry::VideoSurfaceGetBitsYCbCr(f)),
            ) => self.video_surface_get_bits_y_cb_cr = Some(f),
            (VdpFuncId::VideoSurfacePutBitsYCbCr, None) => {
                self.video_surface_put_bits_y_cb_cr = None
            }
            (
                VdpFuncId::VideoSurfacePutBitsYCbCr,
                Some(VdpProcEntry::VideoSurfacePutBitsYCbCr(f)),
            ) => self.video_surface_put_bits_y_cb_cr = Some(f),
            (VdpFuncId::OutputSurfaceQueryCapabilities, None) => {
                self.output_surface_query_capabilities = None
            }
            (
                VdpFuncId::OutputSurfaceQueryCapabilities,
                Some(VdpProcEntry::OutputSurfaceQueryCapabilities(f)),
            ) => self.output_surface_query_capabilities = Some(f),
            (VdpFuncId::OutputSurfaceQueryGetPutBitsNativeCapabilities, None) => {
                self.output_surface_query_get_put_bits_native_capabilities = None
            }
            (
                VdpFuncId::OutputSurfaceQueryGetPutBitsNativeCapabilities,
                Some(VdpProcEntry::OutputSurfaceQueryGetPutBitsNativeCapabilities(f)),
            ) => self.output_surface_query_get_put_bits_native_capabilities = Some(f),
            (VdpFuncId::OutputSurfaceQueryPutBitsIndexedCapabilities, None) => {
                self.output_surface_query_put_bits_indexed_capabilities = None
            }
            (
                VdpFuncId::OutputSurfaceQueryPutBitsIndexedCapabilities,
                Some(VdpProcEntry::OutputSurfaceQueryPutBitsIndexedCapabilities(f)),
            ) => self.output_surface_query_put_bits_indexed_capabilities = Some(f),
            (VdpFuncId::OutputSurfaceQueryPutBitsYCbCrCapabilities, None) => {
                self.output_surface_query_put_bits_y_cb_cr_capabilities = None
            }
            (
                VdpFuncId::OutputSurfaceQueryPutBitsYCbCrCapabilities,
                Some(VdpProcEntry::OutputSurfaceQueryPutBitsYCbCrCapabilities(f)),
            ) => self.output_surface_query_put_bits_y_cb_cr_capabilities = Some(f),
            (VdpFuncId::OutputSurfaceCreate, None) => self.output_surface_create = None,
            (VdpFuncId::OutputSurfaceCreate, Some(VdpProcEntry::OutputSurfaceCreate(f))) => {
                self.output_surface_create = Some(f)
            }
            (VdpFuncId::OutputSurfaceDestroy, None) => self.output_surface_destroy = None,
            (VdpFuncId::OutputSurfaceDestroy, Some(VdpProcEntry::OutputSurfaceDestroy(f))) => {
                self.output_surface_destroy = Some(f)
            }
            (VdpFuncId::OutputSurfaceGetParameters, None) => {
                self.output_surface_get_parameters = None
            }
            (
                VdpFuncId::OutputSurfaceGetParameters,
                Some(VdpProcEntry::OutputSurfaceGetParameters(f)),
            ) => self.output_surface_get_parameters = Some(f),
            (VdpFuncId::OutputSurfaceGetBitsNative, None) => {
                self.output_surface_get_bits_native = None
            }
            (
                VdpFuncId::OutputSurfaceGetBitsNative,
                Some(VdpProcEntry::OutputSurfaceGetBitsNative(f)),
            ) => self.output_surface_get_bits_native = Some(f),
            (VdpFuncId::OutputSurfacePutBitsNative, None) => {
                self.output_surface_put_bits_native = None
            }
            (
                VdpFuncId::OutputSurfacePutBitsNative,
                Some(VdpProcEntry::OutputSurfacePutBitsNative(f)),
            ) => self.output_surface_put_bits_native = Some(f),
            (VdpFuncId::OutputSurfacePutBitsIndexed, None) => {
                self.output_surface_put_bits_indexed = None
            }
            (
                VdpFuncId::OutputSurfacePutBitsIndexed,
                Some(VdpProcEntry::OutputSurfacePutBitsIndexed(f)),
            ) => self.output_surface_put_bits_indexed = Some(f),
            (VdpFuncId::OutputSurfacePutBitsYCbCr, None) => {
                self.output_surface_put_bits_y_cb_cr = None
            }
            (
                VdpFuncId::OutputSurfacePutBitsYCbCr,
                Some(VdpProcEntry::OutputSurfacePutBitsYCbCr(f)),
            ) => self.output_surface_put_bits_y_cb_cr = Some(f),
            (VdpFuncId::BitmapSurfaceQueryCapabilities, None) => {
                self.bitmap_surface_query_capabilities = None
            }
            (
                VdpFuncId::BitmapSurfaceQueryCapabilities,
                Some(VdpProcEntry::BitmapSurfaceQueryCapabilities(f)),
            ) => self.bitmap_surface_query_capabilities = Some(f),
            (VdpFuncId::BitmapSurfaceCreate, None) => self.bitmap_surface_create = None,
            (VdpFuncId::BitmapSurfaceCreate, Some(VdpProcEntry::BitmapSurfaceCreate(f))) => {
                self.bitmap_surface_create = Some(f)
            }
            (VdpFuncId::BitmapSurfaceDestroy, None) => self.bitmap_surface_destroy = None,
            (VdpFuncId::BitmapSurfaceDestroy, Some(VdpProcEntry::BitmapSurfaceDestroy(f))) => {
                self.bitmap_surface_destroy = Some(f)
            }
            (VdpFuncId::BitmapSurfaceGetParameters, None) => {
                self.bitmap_surface_get_parameters = None
            }
            (
                VdpFuncId::BitmapSurfaceGetParameters,
                Some(VdpProcEntry::BitmapSurfaceGetParameters(f)),
            ) => self.bitmap_surface_get_parameters = Some(f),
            (VdpFuncId::BitmapSurfacePutBitsNative, None) => {
                self.bitmap_surface_put_bits_native = None
            }
            (
                VdpFuncId::BitmapSurfacePutBitsNative,
                Some(VdpProcEntry::BitmapSurfacePutBitsNative(f)),
            ) => self.bitmap_surface_put_bits_native = Some(f),
            (VdpFuncId::Dummy30, None) => self.dummy30 = None,
            (VdpFuncId::Dummy30, Some(VdpProcEntry::Dummy30(f))) => self.dummy30 = Some(f),
            (VdpFuncId::Dummy31, None) => self.dummy31 = None,
            (VdpFuncId::Dummy31, Some(VdpProcEntry::Dummy31(f))) => self.dummy31 = Some(f),
            (VdpFuncId::Dummy32, None) => self.dummy32 = None,
            (VdpFuncId::Dummy32, Some(VdpProcEntry::Dummy32(f))) => self.dummy32 = Some(f),
            (VdpFuncId::OutputSurfaceRenderOutputSurface, None) => {
                self.output_surface_render_output_surface = None
            }
            (
                VdpFuncId::OutputSurfaceRenderOutputSurface,
                Some(VdpProcEntry::OutputSurfaceRenderOutputSurface(f)),
            ) => self.output_surface_render_output_surface = Some(f),
            (VdpFuncId::OutputSurfaceRenderBitmapSurface, None) => {
                self.output_surface_render_bitmap_surface = None
            }
            (
                VdpFuncId::OutputSurfaceRenderBitmapSurface,
                Some(VdpProcEntry::OutputSurfaceRenderBitmapSurface(f)),
            ) => self.output_surface_render_bitmap_surface = Some(f),
            (VdpFuncId::OutputSurfaceRenderVideoSurfaceLuma, None) => {
                self.output_surface_render_video_surface_luma = None
            }
            (
                VdpFuncId::OutputSurfaceRenderVideoSurfaceLuma,
                Some(VdpProcEntry::OutputSurfaceRenderVideoSurfaceLuma(f)),
            ) => self.output_surface_render_video_surface_luma = Some(f),
            (VdpFuncId::DecoderQueryCapabilities, None) => self.decoder_query_capabilities = None,
            (
                VdpFuncId::DecoderQueryCapabilities,
                Some(VdpProcEntry::DecoderQueryCapabilities(f)),
            ) => self.decoder_query_capabilities = Some(f),
            (VdpFuncId::DecoderCreate, None) => self.decoder_create = None,
            (VdpFuncId::DecoderCreate, Some(VdpProcEntry::DecoderCreate(f))) => {
                self.decoder_create = Some(f)
            }
            (VdpFuncId::DecoderDestroy, None) => self.decoder_destroy = None,
            (VdpFuncId::DecoderDestroy, Some(VdpProcEntry::DecoderDestroy(f))) => {
                self.decoder_destroy = Some(f)
            }
            (VdpFuncId::DecoderGetParameters, None) => self.decoder_get_parameters = None,
            (VdpFuncId::DecoderGetParameters, Some(VdpProcEntry::DecoderGetParameters(f))) => {
                self.decoder_get_parameters = Some(f)
            }
            (VdpFuncId::DecoderRender, None) => self.decoder_render = None,
            (VdpFuncId::DecoderRender, Some(VdpProcEntry::DecoderRender(f))) => {
                self.decoder_render = Some(f)
            }
            (VdpFuncId::VideoMixerQueryFeatureSupport, None) => {
                self.video_mixer_query_feature_support = None
            }
            (
                VdpFuncId::VideoMixerQueryFeatureSupport,
                Some(VdpProcEntry::VideoMixerQueryFeatureSupport(f)),
            ) => self.video_mixer_query_feature_support = Some(f),
            (VdpFuncId::VideoMixerQueryParameterSupport, None) => {
                self.video_mixer_query_parameter_support = None
            }
            (
                VdpFuncId::VideoMixerQueryParameterSupport,
                Some(VdpProcEntry::VideoMixerQueryParameterSupport(f)),
            ) => self.video_mixer_query_parameter_support = Some(f),
            (VdpFuncId::VideoMixerQueryAttributeSupport, None) => {
                self.video_mixer_query_attribute_support = None
            }
            (
                VdpFuncId::VideoMixerQueryAttributeSupport,
                Some(VdpProcEntry::VideoMixerQueryAttributeSupport(f)),
            ) => self.video_mixer_query_attribute_support = Some(f),
            (VdpFuncId::VideoMixerQueryParameterValueRange, None) => {
                self.video_mixer_query_parameter_value_range = None
            }
            (
                VdpFuncId::VideoMixerQueryParameterValueRange,
                Some(VdpProcEntry::VideoMixerQueryParameterValueRange(f)),
            ) => self.video_mixer_query_parameter_value_range = Some(f),
            (VdpFuncId::VideoMixerQueryAttributeValueRange, None) => {
                self.video_mixer_query_attribute_value_range = None
            }
            (
                VdpFuncId::VideoMixerQueryAttributeValueRange,
                Some(VdpProcEntry::VideoMixerQueryAttributeValueRange(f)),
            ) => self.video_mixer_query_attribute_value_range = Some(f),
            (VdpFuncId::VideoMixerCreate, None) => self.video_mixer_create = None,
            (VdpFuncId::VideoMixerCreate, Some(VdpProcEntry::VideoMixerCreate(f))) => {
                self.video_mixer_create = Some(f)
            }
            (VdpFuncId::VideoMixerSetFeatureEnables, None) => {
                self.video_mixer_set_feature_enables = None
            }
            (
                VdpFuncId::VideoMixerSetFeatureEnables,
                Some(VdpProcEntry::VideoMixerSetFeatureEnables(f)),
            ) => self.video_mixer_set_feature_enables = Some(f),
            (VdpFuncId::VideoMixerSetAttributeValues, None) => {
                self.video_mixer_set_attribute_values = None
            }
            (
                VdpFuncId::VideoMixerSetAttributeValues,
                Some(VdpProcEntry::VideoMixerSetAttributeValues(f)),
            ) => self.video_mixer_set_attribute_values = Some(f),
            (VdpFuncId::VideoMixerGetFeatureSupport, None) => {
                self.video_mixer_get_feature_support = None
            }
            (
                VdpFuncId::VideoMixerGetFeatureSupport,
                Some(VdpProcEntry::VideoMixerGetFeatureSupport(f)),
            ) => self.video_mixer_get_feature_support = Some(f),
            (VdpFuncId::VideoMixerGetFeatureEnables, None) => {
                self.video_mixer_get_feature_enables = None
            }
            (
                VdpFuncId::VideoMixerGetFeatureEnables,
                Some(VdpProcEntry::VideoMixerGetFeatureEnables(f)),
            ) => self.video_mixer_get_feature_enables = Some(f),
            (VdpFuncId::VideoMixerGetParameterValues, None) => {
                self.video_mixer_get_parameter_values = None
            }
            (
                VdpFuncId::VideoMixerGetParameterValues,
                Some(VdpProcEntry::VideoMixerGetParameterValues(f)),
            ) => self.video_mixer_get_parameter_values = Some(f),
            (VdpFuncId::VideoMixerGetAttributeValues, None) => {
                self.video_mixer_get_attribute_values = None
            }
            (
                VdpFuncId::VideoMixerGetAttributeValues,
                Some(VdpProcEntry::VideoMixerGetAttributeValues(f)),
            ) => self.video_mixer_get_attribute_values = Some(f),
            (VdpFuncId::VideoMixerDestroy, None) => self.video_mixer_destroy = None,
            (VdpFuncId::VideoMixerDestroy, Some(VdpProcEntry::VideoMixerDestroy(f))) => {
                self.video_mixer_destroy = Some(f)
            }
            (VdpFuncId::VideoMixerRender, None) => self.video_mixer_render = None,
            (VdpFuncId::VideoMixerRender, Some(VdpProcEntry::VideoMixerRender(f))) => {
                self.video_mixer_render = Some(f)
            }
            (VdpFuncId::PresentationQueueTargetDestroy, None) => {
                self.presentation_queue_target_destroy = None
            }
            (
                VdpFuncId::PresentationQueueTargetDestroy,
                Some(VdpProcEntry::PresentationQueueTargetDestroy(f)),
            ) => self.presentation_queue_target_destroy = Some(f),
            (VdpFuncId::PresentationQueueCreate, None) => self.presentation_queue_create = None,
            (
                VdpFuncId::PresentationQueueCreate,
                Some(VdpProcEntry::PresentationQueueCreate(f)),
            ) => self.presentation_queue_create = Some(f),
            (VdpFuncId::PresentationQueueDestroy, None) => self.presentation_queue_destroy = None,
            (
                VdpFuncId::PresentationQueueDestroy,
                Some(VdpProcEntry::PresentationQueueDestroy(f)),
            ) => self.presentation_queue_destroy = Some(f),
            (VdpFuncId::PresentationQueueSetBackgroundColor, None) => {
                self.presentation_queue_set_background_color = None
            }
            (
                VdpFuncId::PresentationQueueSetBackgroundColor,
                Some(VdpProcEntry::PresentationQueueSetBackgroundColor(f)),
            ) => self.presentation_queue_set_background_color = Some(f),
            (VdpFuncId::PresentationQueueGetBackgroundColor, None) => {
                self.presentation_queue_get_background_color = None
            }
            (
                VdpFuncId::PresentationQueueGetBackgroundColor,
                Some(VdpProcEntry::PresentationQueueGetBackgroundColor(f)),
            ) => self.presentation_queue_get_background_color = Some(f),
            (VdpFuncId::Dummy60, None) => self.dummy60 = None,
            (VdpFuncId::Dummy60, Some(VdpProcEntry::Dummy60(f))) => self.dummy60 = Some(f),
            (VdpFuncId::Dummy61, None) => self.dummy61 = None,
            (VdpFuncId::Dummy61, Some(VdpProcEntry::Dummy61(f))) => self.dummy61 = Some(f),
            (VdpFuncId::PresentationQueueGetTime, None) => self.presentation_queue_get_time = None,
            (
                VdpFuncId::PresentationQueueGetTime,
                Some(VdpProcEntry::PresentationQueueGetTime(f)),
            ) => self.presentation_queue_get_time = Some(f),
            (VdpFuncId::PresentationQueueDisplay, None) => self.presentation_queue_display = None,
            (
                VdpFuncId::PresentationQueueDisplay,
                Some(VdpProcEntry::PresentationQueueDisplay(f)),
            ) => self.presentation_queue_display = Some(f),
            (VdpFuncId::PresentationQueueBlockUntilSurfaceIdle, None) => {
                self.presentation_queue_block_until_surface_idle = None
            }
            (
                VdpFuncId::PresentationQueueBlockUntilSurfaceIdle,
                Some(VdpProcEntry::PresentationQueueBlockUntilSurfaceIdle(f)),
            ) => self.presentation_queue_block_until_surface_idle = Some(f),
            (VdpFuncId::PresentationQueueQuerySurfaceStatus, None) => {
                self.presentation_queue_query_surface_status = None
            }
            (
                VdpFuncId::PresentationQueueQuerySurfaceStatus,
                Some(VdpProcEntry::PresentationQueueQuerySurfaceStatus(f)),
            ) => self.presentation_queue_query_surface_status = Some(f),
            (VdpFuncId::PreemptionCallbackRegister, None) => {
                self.preemption_callback_register = None
            }
            (
                VdpFuncId::PreemptionCallbackRegister,
                Some(VdpProcEntry::PreemptionCallbackRegister(f)),
            ) => self.preemption_callback_register = Some(f),
            _ => return VdpStatus::InvalidFuncId,
        }
        VdpStatus::Ok
    }
}

/// Abstract handle to a loaded VDPAU shared library (`void *handle` in `struct vdp_s`).
pub trait VdpLibraryHandle: Send + Sync {
    /// Resolves `vdp_device_create_x11` from the library handle.
    fn resolve_device_create_x11(&self) -> Option<VdpDeviceCreateX11Fn>;
}

/// Callback type for `vdp_device_create_x11`.
pub type VdpDeviceCreateX11Fn = Arc<
    dyn Fn(Option<&dyn Any>, i32, &mut VdpDevice) -> Result<VdpGetProcAddressFn, VdpStatus>
        + Send
        + Sync,
>;

/// Abstract shared library loader used by `vdp_create_x11_with` (`dlopen`).
pub trait VdpX11Loader {
    fn open(&self, library_name: &str) -> Option<Box<dyn VdpLibraryHandle>>;
}

/// VDPAU instance (`vdp_t` / `struct vdp_s`).
#[derive(Default)]
pub struct Vdp {
    pub vt: VdpVtable,
    pub handle: Option<Box<dyn VdpLibraryHandle>>,
}

impl fmt::Debug for Vdp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let populated = (0..VDP_VTABLE_FUNC_COUNT)
            .filter_map(|i| VdpFuncId::from_raw(i as u32))
            .filter(|&id| self.vt.has_slot(id))
            .count();
        f.debug_struct("Vdp")
            .field("populated_slots", &populated)
            .field("has_handle", &self.handle.is_some())
            .finish()
    }
}

macro_rules! check_func {
    ($slot:expr) => {
        match $slot.as_ref() {
            Some(f) => f,
            None => return VdpStatus::NoImplementation,
        }
    };
}

pub fn vdp_get_error_string(vdp: &Vdp, status: VdpStatus) -> Cow<'static, str> {
    match vdp.vt.get_error_string.as_ref() {
        Some(f) => f(status),
        None => Cow::Borrowed(status.default_message()),
    }
}

pub fn vdp_get_proc_address(
    vdp: &Vdp,
    device: VdpDevice,
    func_id: VdpFuncId,
    func_ptr: &mut Option<VdpProcEntry>,
) -> VdpStatus {
    let f = check_func!(vdp.vt.get_proc_address);
    f(device, func_id, func_ptr)
}

pub fn vdp_get_api_version(vdp: &Vdp, ver: &mut u32) -> VdpStatus {
    let f = check_func!(vdp.vt.get_api_version);
    f(ver)
}

pub fn vdp_get_information_string(vdp: &Vdp, info: &mut Cow<'static, str>) -> VdpStatus {
    let f = check_func!(vdp.vt.get_information_string);
    f(info)
}

/*** Device ***/

pub fn vdp_device_destroy(vdp: &Vdp, device: VdpDevice) -> VdpStatus {
    let f = check_func!(vdp.vt.device_destroy);
    f(device)
}

pub fn vdp_generate_csc_matrix(
    vdp: &Vdp,
    procamp: Option<&VdpProcamp>,
    standard: VdpColorStandard,
    csc_matrix: &mut VdpCSCMatrix,
) -> VdpStatus {
    let mut buf: VdpProcamp;
    let copy = match procamp {
        Some(p) => {
            buf = *p;
            Some(&mut buf)
        }
        None => None,
    };
    let f = check_func!(vdp.vt.generate_csc_matrix);
    f(copy, standard, csc_matrix)
}

/*** Video surface ***/

pub fn vdp_video_surface_query_capabilities(
    vdp: &Vdp,
    dev: VdpDevice,
    chroma_type: VdpChromaType,
    ok: &mut VdpBool,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_query_capabilities);
    f(dev, chroma_type, ok, max_width, max_height)
}

pub fn vdp_video_surface_query_get_put_bits_y_cb_cr_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    chroma_type: VdpChromaType,
    fmt: VdpYCbCrFormat,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_query_get_put_bits_y_cb_cr_capabilities);
    f(device, chroma_type, fmt, ok)
}

pub fn vdp_video_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    chroma: VdpChromaType,
    w: u32,
    h: u32,
    surface: &mut VdpVideoSurface,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_create);
    f(device, chroma, w, h, surface)
}

pub fn vdp_video_surface_destroy(vdp: &Vdp, surface: VdpVideoSurface) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_destroy);
    f(surface)
}

pub fn vdp_video_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    chroma_type: &mut VdpChromaType,
    w: &mut u32,
    h: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_get_parameters);
    f(surface, chroma_type, w, h)
}

pub fn vdp_video_surface_get_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    fmt: VdpYCbCrFormat,
    data: &mut [&mut [u8]],
    pitches: &[u32],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_get_bits_y_cb_cr);
    f(surface, fmt, data, pitches)
}

pub fn vdp_video_surface_put_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    fmt: VdpYCbCrFormat,
    data: &[&[u8]],
    pitches: &[u32],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_surface_put_bits_y_cb_cr);
    f(surface, fmt, data, pitches)
}

/*** Output surface ***/

pub fn vdp_output_surface_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    ok: &mut VdpBool,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_query_capabilities);
    f(device, fmt, ok, max_width, max_height)
}

pub fn vdp_output_surface_query_get_put_bits_native_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_query_get_put_bits_native_capabilities);
    f(device, fmt, ok)
}

pub fn vdp_output_surface_query_put_bits_indexed_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    idxfmt: VdpIndexedFormat,
    colfmt: VdpColorTableFormat,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_query_put_bits_indexed_capabilities);
    f(device, fmt, idxfmt, colfmt, ok)
}

pub fn vdp_output_surface_query_put_bits_y_cb_cr_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    yccfmt: VdpYCbCrFormat,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_query_put_bits_y_cb_cr_capabilities);
    f(device, fmt, yccfmt, ok)
}

pub fn vdp_output_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    w: u32,
    h: u32,
    surface: &mut VdpOutputSurface,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_create);
    f(device, fmt, w, h, surface)
}

pub fn vdp_output_surface_destroy(vdp: &Vdp, surface: VdpOutputSurface) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_destroy);
    f(surface)
}

pub fn vdp_output_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    fmt: &mut VdpRGBAFormat,
    w: &mut u32,
    h: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_get_parameters);
    f(surface, fmt, w, h)
}

pub fn vdp_output_surface_get_bits_native(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    src: Option<&VdpRect>,
    data: &mut [&mut [u8]],
    pitches: &[u32],
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_get_bits_native);
    f(surface, src, data, pitches)
}

pub fn vdp_output_surface_put_bits_native(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    data: &[&[u8]],
    pitches: &[u32],
    dst: Option<&VdpRect>,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_put_bits_native);
    f(surface, data, pitches, dst)
}

pub fn vdp_output_surface_put_bits_indexed(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    fmt: VdpIndexedFormat,
    data: &[&[u8]],
    pitch: &[u32],
    dst: Option<&VdpRect>,
    tabfmt: VdpColorTableFormat,
    tab: &[u8],
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_put_bits_indexed);
    f(surface, fmt, data, pitch, dst, tabfmt, tab)
}

pub fn vdp_output_surface_put_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    fmt: VdpYCbCrFormat,
    data: &[&[u8]],
    pitches: &[u32],
    dst: Option<&VdpRect>,
    mtx: Option<&VdpCSCMatrix>,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_put_bits_y_cb_cr);
    f(surface, fmt, data, pitches, dst, mtx)
}

/*** Bitmap surface ***/

pub fn vdp_bitmap_surface_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    ok: &mut VdpBool,
    w: &mut u32,
    h: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.bitmap_surface_query_capabilities);
    f(device, fmt, ok, w, h)
}

pub fn vdp_bitmap_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    fmt: VdpRGBAFormat,
    w: u32,
    h: u32,
    fq: VdpBool,
    surface: &mut VdpBitmapSurface,
) -> VdpStatus {
    let f = check_func!(vdp.vt.bitmap_surface_create);
    f(device, fmt, w, h, fq, surface)
}

pub fn vdp_bitmap_surface_destroy(vdp: &Vdp, surface: VdpBitmapSurface) -> VdpStatus {
    let f = check_func!(vdp.vt.bitmap_surface_destroy);
    f(surface)
}

pub fn vdp_bitmap_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpBitmapSurface,
    fmt: &mut VdpRGBAFormat,
    w: &mut u32,
    h: &mut u32,
    fq: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.bitmap_surface_get_parameters);
    f(surface, fmt, w, h, fq)
}

pub fn vdp_bitmap_surface_put_bits_native(
    vdp: &Vdp,
    surface: VdpBitmapSurface,
    data: &[&[u8]],
    pitch: &[u32],
    rect: Option<&VdpRect>,
) -> VdpStatus {
    let f = check_func!(vdp.vt.bitmap_surface_put_bits_native);
    f(surface, data, pitch, rect)
}

pub fn vdp_output_surface_render_output_surface(
    vdp: &Vdp,
    dst_surface: VdpOutputSurface,
    dst_rect: Option<&VdpRect>,
    src_surface: VdpOutputSurface,
    src_rect: Option<&VdpRect>,
    colors: Option<&[VdpColor]>,
    state: Option<&VdpOutputSurfaceRenderBlendState>,
    flags: u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_render_output_surface);
    f(
        dst_surface,
        dst_rect,
        src_surface,
        src_rect,
        colors,
        state,
        flags,
    )
}

pub fn vdp_output_surface_render_bitmap_surface(
    vdp: &Vdp,
    dst_surface: VdpOutputSurface,
    dst_rect: Option<&VdpRect>,
    src_surface: VdpBitmapSurface,
    src_rect: Option<&VdpRect>,
    colors: Option<&[VdpColor]>,
    state: Option<&VdpOutputSurfaceRenderBlendState>,
    flags: u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.output_surface_render_bitmap_surface);
    f(
        dst_surface,
        dst_rect,
        src_surface,
        src_rect,
        colors,
        state,
        flags,
    )
}

/*** Decoder ***/

pub fn vdp_decoder_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    profile: VdpDecoderProfile,
    ok: &mut VdpBool,
    level: &mut u32,
    max_macroblocks: &mut u32,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.decoder_query_capabilities);
    f(
        device,
        profile,
        ok,
        level,
        max_macroblocks,
        max_width,
        max_height,
    )
}

pub fn vdp_decoder_create(
    vdp: &Vdp,
    device: VdpDevice,
    profile: VdpDecoderProfile,
    w: u32,
    h: u32,
    refs: u32,
    decoder: &mut VdpDecoder,
) -> VdpStatus {
    let f = check_func!(vdp.vt.decoder_create);
    f(device, profile, w, h, refs, decoder)
}

pub fn vdp_decoder_destroy(vdp: &Vdp, decoder: VdpDecoder) -> VdpStatus {
    let f = check_func!(vdp.vt.decoder_destroy);
    f(decoder)
}

pub fn vdp_decoder_get_parameters(
    vdp: &Vdp,
    decoder: VdpDecoder,
    profile: &mut VdpDecoderProfile,
    w: &mut u32,
    h: &mut u32,
) -> VdpStatus {
    let f = check_func!(vdp.vt.decoder_get_parameters);
    f(decoder, profile, w, h)
}

pub fn vdp_decoder_render(
    vdp: &Vdp,
    decoder: VdpDecoder,
    target: VdpVideoSurface,
    info: &VdpPictureInfo,
    buffers: &[VdpBitstreamBuffer],
) -> VdpStatus {
    let f = check_func!(vdp.vt.decoder_render);
    f(decoder, target, info, buffers)
}

/*** Video mixer ***/

pub fn vdp_video_mixer_query_feature_support(
    vdp: &Vdp,
    device: VdpDevice,
    feature: VdpVideoMixerFeature,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_query_feature_support);
    f(device, feature, ok)
}

pub fn vdp_video_mixer_query_parameter_support(
    vdp: &Vdp,
    device: VdpDevice,
    parameter: VdpVideoMixerParameter,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_query_parameter_support);
    f(device, parameter, ok)
}

pub fn vdp_video_mixer_query_attribute_support(
    vdp: &Vdp,
    device: VdpDevice,
    attribute: VdpVideoMixerAttribute,
    ok: &mut VdpBool,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_query_attribute_support);
    f(device, attribute, ok)
}

pub fn vdp_video_mixer_query_parameter_value_range(
    vdp: &Vdp,
    device: VdpDevice,
    parameter: VdpVideoMixerParameter,
    min: &mut VdpParamValue,
    max: &mut VdpParamValue,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_query_parameter_value_range);
    f(device, parameter, min, max)
}

pub fn vdp_video_mixer_query_attribute_value_range(
    vdp: &Vdp,
    device: VdpDevice,
    attribute: VdpVideoMixerAttribute,
    min: &mut VdpParamValue,
    max: &mut VdpParamValue,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_query_attribute_value_range);
    f(device, attribute, min, max)
}

pub fn vdp_video_mixer_create(
    vdp: &Vdp,
    device: VdpDevice,
    features: &[VdpVideoMixerFeature],
    parameters: &[VdpVideoMixerParameter],
    parameter_values: &[VdpParamValue],
    mixer: &mut VdpVideoMixer,
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_create);
    f(device, features, parameters, parameter_values, mixer)
}

pub fn vdp_video_mixer_set_feature_enables(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerFeature],
    values: &[VdpBool],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_set_feature_enables);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_set_attribute_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerAttribute],
    values: &[VdpParamValue],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_set_attribute_values);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_get_feature_support(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerFeature],
    values: &mut [VdpBool],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_get_feature_support);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_get_feature_enables(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerFeature],
    values: &mut [VdpBool],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_get_feature_enables);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_get_parameter_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerParameter],
    values: &mut [VdpParamValue],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_get_parameter_values);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_get_attribute_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    ids: &[VdpVideoMixerAttribute],
    values: &mut [VdpParamValue],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_get_attribute_values);
    f(mixer, ids, values)
}

pub fn vdp_video_mixer_destroy(vdp: &Vdp, mixer: VdpVideoMixer) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_destroy);
    f(mixer)
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_video_mixer_render(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    bgsurface: VdpOutputSurface,
    bgrect: Option<&VdpRect>,
    pic_struct: VdpVideoMixerPictureStructure,
    prev: &[VdpVideoSurface],
    cur: VdpVideoSurface,
    next: &[VdpVideoSurface],
    src_rect: Option<&VdpRect>,
    dst: VdpOutputSurface,
    dst_rect: Option<&VdpRect>,
    dst_v_rect: Option<&VdpRect>,
    layers: &[VdpLayer],
) -> VdpStatus {
    let f = check_func!(vdp.vt.video_mixer_render);
    f(
        mixer, bgsurface, bgrect, pic_struct, prev, cur, next, src_rect, dst, dst_rect,
        dst_v_rect, layers,
    )
}

/*** Presentation queue ***/

pub fn vdp_presentation_queue_target_destroy(
    vdp: &Vdp,
    target: VdpPresentationQueueTarget,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_target_destroy);
    f(target)
}

pub fn vdp_presentation_queue_create(
    vdp: &Vdp,
    device: VdpDevice,
    target: VdpPresentationQueueTarget,
    queue: &mut VdpPresentationQueue,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_create);
    f(device, target, queue)
}

pub fn vdp_presentation_queue_destroy(vdp: &Vdp, queue: VdpPresentationQueue) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_destroy);
    f(queue)
}

pub fn vdp_presentation_queue_set_background_color(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    color: &VdpColor,
) -> VdpStatus {
    let mut bak = *color;
    let f = check_func!(vdp.vt.presentation_queue_set_background_color);
    f(queue, &mut bak)
}

pub fn vdp_presentation_queue_get_background_color(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    color: &mut VdpColor,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_get_background_color);
    f(queue, color)
}

pub fn vdp_presentation_queue_get_time(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    current_time: &mut VdpTime,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_get_time);
    f(queue, current_time)
}

pub fn vdp_presentation_queue_display(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    clip_width: u32,
    clip_height: u32,
    pts: VdpTime,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_display);
    f(queue, surface, clip_width, clip_height, pts)
}

pub fn vdp_presentation_queue_block_until_surface_idle(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    pts: &mut VdpTime,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_block_until_surface_idle);
    f(queue, surface, pts)
}

pub fn vdp_presentation_queue_query_surface_status(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    status: &mut VdpPresentationQueueStatus,
    pts: &mut VdpTime,
) -> VdpStatus {
    let f = check_func!(vdp.vt.presentation_queue_query_surface_status);
    f(queue, surface, status, pts)
}

/*** Preemption ***/

pub fn vdp_preemption_callback_register(
    vdp: &Vdp,
    device: VdpDevice,
    cb: Option<VdpPreemptionCallback>,
    ctx: usize,
) -> VdpStatus {
    let f = check_func!(vdp.vt.preemption_callback_register);
    f(device, cb, ctx)
}

/*** X11 & VLC ***/

pub fn vdp_presentation_queue_target_create_x11(
    vdp: &Vdp,
    device: VdpDevice,
    drawable: u32,
    target: &mut VdpPresentationQueueTarget,
) -> VdpStatus {
    let mut ptr: Option<VdpProcEntry> = None;
    let err = vdp_get_proc_address(
        vdp,
        device,
        VdpFuncId::PresentationQueueTargetCreateX11,
        &mut ptr,
    );
    if err != VdpStatus::Ok {
        return err;
    }
    match ptr {
        Some(VdpProcEntry::PresentationQueueTargetCreateX11(f)) => f(device, drawable, target),
        _ => VdpStatus::NoImplementation,
    }
}

/// Pure-Rust `vdp_create_x11` using an explicit `VdpX11Loader` (safe equivalent of `dlopen`).
pub fn vdp_create_x11_with(
    loader: &dyn VdpX11Loader,
    display: Option<&dyn Any>,
    screen: i32,
    vdpp: &mut Option<Box<Vdp>>,
    devp: &mut VdpDevice,
) -> VdpStatus {
    *vdpp = None;

    let Some(handle) = loader.open(VDPAU_LIB_NAME) else {
        return VdpStatus::NoImplementation;
    };

    let Some(create) = handle.resolve_device_create_x11() else {
        drop(handle);
        return VdpStatus::NoImplementation;
    };

    let mut vdp = Box::new(Vdp {
        vt: VdpVtable::default(),
        handle: Some(handle),
    });

    let gpa = match create(display, screen, devp) {
        Ok(gpa) => gpa,
        Err(err) => {
            vdp_destroy_x11(vdp);
            return err;
        }
    };

    for idx in 0..VDP_VTABLE_FUNC_COUNT {
        if let Some(func_id) = VdpFuncId::from_raw(idx as u32) {
            let mut proc_entry = None;
            if gpa(*devp, func_id, &mut proc_entry) == VdpStatus::Ok {
                let _ = vdp.vt.set_slot(func_id, proc_entry);
            } else {
                let _ = vdp.vt.set_slot(func_id, None);
            }
        }
    }

    *vdpp = Some(vdp);
    VdpStatus::Ok
}

/// Default pure-Rust `vdp_create_x11` when no native `libvdpau.so.1` loader is present.
pub fn vdp_create_x11(
    display: Option<&dyn Any>,
    screen: i32,
    vdpp: &mut Option<Box<Vdp>>,
    devp: &mut VdpDevice,
) -> VdpStatus {
    struct NoopLoader;
    impl VdpX11Loader for NoopLoader {
        fn open(&self, _library_name: &str) -> Option<Box<dyn VdpLibraryHandle>> {
            None
        }
    }
    vdp_create_x11_with(&NoopLoader, display, screen, vdpp, devp)
}

/// Destroys a `Vdp` instance created with `vdp_create_x11` / `vdp_create_x11_with`.
pub fn vdp_destroy_x11(mut vdp: Box<Vdp>) {
    vdp.handle.take();
    drop(vdp);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockHandle {
        closed: Arc<AtomicBool>,
        create_fn: Option<VdpDeviceCreateX11Fn>,
    }

    impl Drop for MockHandle {
        fn drop(&mut self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    impl VdpLibraryHandle for MockHandle {
        fn resolve_device_create_x11(&self) -> Option<VdpDeviceCreateX11Fn> {
            self.create_fn.clone()
        }
    }

    struct MockLoader {
        closed: Arc<AtomicBool>,
        create_fn: Option<VdpDeviceCreateX11Fn>,
    }

    impl VdpX11Loader for MockLoader {
        fn open(&self, library_name: &str) -> Option<Box<dyn VdpLibraryHandle>> {
            if library_name == VDPAU_LIB_NAME {
                Some(Box::new(MockHandle {
                    closed: Arc::clone(&self.closed),
                    create_fn: self.create_fn.clone(),
                }))
            } else {
                None
            }
        }
    }

    #[test]
    fn test_vtable_slots_and_unimplemented_fallbacks() {
        assert_eq!(VDP_VTABLE_FUNC_COUNT, 67);
        for idx in 0..VDP_VTABLE_FUNC_COUNT {
            let id = VdpFuncId::from_raw(idx as u32).expect("every slot 0..67 must exist");
            assert_eq!(id.vtable_index(), Some(idx));
        }
        assert_eq!(
            VdpFuncId::PresentationQueueTargetCreateX11.vtable_index(),
            None
        );
        assert_eq!(
            VdpFuncId::from_raw(VDP_FUNC_ID_BASE_WINSYS),
            Some(VdpFuncId::PresentationQueueTargetCreateX11)
        );

        let vdp = Vdp::default();
        assert_eq!(vdp_get_error_string(&vdp, VdpStatus::Ok), "No error");
        assert_eq!(
            vdp_get_error_string(&vdp, VdpStatus::InvalidHandle),
            "Unknown error"
        );

        let mut ver = 99;
        assert_eq!(
            vdp_get_api_version(&vdp, &mut ver),
            VdpStatus::NoImplementation
        );
        assert_eq!(ver, 99);
        assert_eq!(
            vdp_device_destroy(&vdp, VdpDevice(1)),
            VdpStatus::NoImplementation
        );
    }

    #[test]
    fn test_copy_semantics_for_procamp_and_bg_color() {
        let mut vdp = Vdp::default();
        vdp.vt.generate_csc_matrix = Some(Arc::new(|procamp, standard, matrix| {
            if let Some(p) = procamp {
                p.brightness = 99.0;
                p.contrast = -5.0;
            }
            let scale = match standard {
                VdpColorStandard::ItuRBT709 => 1.0,
                _ => 0.5,
            };
            matrix[0][0] = scale;
            VdpStatus::Ok
        }));
        vdp.vt.presentation_queue_set_background_color = Some(Arc::new(|_q, color| {
            color.red = 0.0;
            color.alpha = 0.0;
            VdpStatus::Ok
        }));

        let original_procamp = VdpProcamp {
            struct_version: VDP_PROCAMP_VERSION,
            brightness: 0.25,
            contrast: 1.5,
            saturation: 1.0,
            hue: 0.1,
        };
        let mut mtx = [[0.0f32; 4]; 3];
        assert_eq!(
            vdp_generate_csc_matrix(&vdp, Some(&original_procamp), VdpColorStandard::ItuRBT709, &mut mtx),
            VdpStatus::Ok
        );
        assert_eq!(mtx[0][0], 1.0);
        assert_eq!(original_procamp.brightness, 0.25);
        assert_eq!(original_procamp.contrast, 1.5);

        let original_color = VdpColor {
            red: 0.8,
            green: 0.4,
            blue: 0.2,
            alpha: 1.0,
        };
        assert_eq!(
            vdp_presentation_queue_set_background_color(
                &vdp,
                VdpPresentationQueue(7),
                &original_color
            ),
            VdpStatus::Ok
        );
        assert_eq!(original_color.red, 0.8);
        assert_eq!(original_color.alpha, 1.0);
    }

    #[test]
    fn test_x11_lifecycle_and_dynamic_winsys_lookup() {
        let mut vdp_none = None;
        let mut dev_none = VdpDevice::INVALID;
        assert_eq!(
            vdp_create_x11(None, 0, &mut vdp_none, &mut dev_none),
            VdpStatus::NoImplementation
        );
        assert!(vdp_none.is_none());

        let closed = Arc::new(AtomicBool::new(false));
        let gpa: VdpGetProcAddressFn = Arc::new(|_dev, func_id, out| {
            *out = match func_id {
                VdpFuncId::GetProcAddress => Some(VdpProcEntry::GetProcAddress(Arc::new(
                    |_d, fid, entry| match fid {
                        VdpFuncId::PresentationQueueTargetCreateX11 => {
                            *entry = Some(VdpProcEntry::PresentationQueueTargetCreateX11(
                                Arc::new(|_dev, drawable, target| {
                                    *target = VdpPresentationQueueTarget(drawable + 10);
                                    VdpStatus::Ok
                                }),
                            ));
                            VdpStatus::Ok
                        }
                        _ => VdpStatus::InvalidFuncId,
                    },
                ))),
                VdpFuncId::GetApiVersion => {
                    Some(VdpProcEntry::GetApiVersion(Arc::new(|ver| {
                        *ver = 1;
                        VdpStatus::Ok
                    })))
                }
                _ => return VdpStatus::InvalidFuncId,
            };
            VdpStatus::Ok
        });

        let loader = MockLoader {
            closed: Arc::clone(&closed),
            create_fn: Some(Arc::new(move |_dpy, screen, dev| {
                *dev = VdpDevice((screen + 1) as u32);
                Ok(Arc::clone(&gpa))
            })),
        };

        let mut vdp_opt = None;
        let mut dev = VdpDevice::INVALID;
        assert_eq!(
            vdp_create_x11_with(&loader, None, 2, &mut vdp_opt, &mut dev),
            VdpStatus::Ok
        );
        assert_eq!(dev, VdpDevice(3));
        let vdp = vdp_opt.expect("Vdp instance must be initialized");
        assert!(vdp.vt.has_slot(VdpFuncId::GetApiVersion));
        assert!(!vdp.vt.has_slot(VdpFuncId::DeviceDestroy));

        let mut api_ver = 0;
        assert_eq!(vdp_get_api_version(&vdp, &mut api_ver), VdpStatus::Ok);
        assert_eq!(api_ver, 1);

        let mut target = VdpPresentationQueueTarget::INVALID;
        assert_eq!(
            vdp_presentation_queue_target_create_x11(&vdp, dev, 42, &mut target),
            VdpStatus::Ok
        );
        assert_eq!(target, VdpPresentationQueueTarget(52));

        assert!(!closed.load(Ordering::SeqCst));
        vdp_destroy_x11(vdp);
        assert!(closed.load(Ordering::SeqCst));
    }

    #[test]
    fn test_status_conversion_and_time_helpers() {
        assert!(VdpStatus::Ok.to_vlc_result().is_ok());
        assert_eq!(VdpStatus::Resources.to_vlc_result(), Err(VlcError::NoMem));
        assert!(matches!(
            VdpStatus::NoImplementation.to_vlc_result(),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(vlc_tick_from_vdp_time(5_000_000), 5_000);
        assert_eq!(vdp_time_from_vlc_tick(vlc_tick_from_ms(2)), 2_000_000);
        assert_eq!(vdp_time_from_vlc_tick(VLC_TICK_INVALID), 0);
    }
}
