//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/vlc_vdpau.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/hw/vdpau/vlc_vdpau.h` ("VDPAU helper for VLC")
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides safe pure-Rust equivalents of the VDPAU dispatch table (`vdp_t` / `Vdp`),
//! `vdp_*` API entry points, VLC FourCC-to-VDPAU chroma/format conversion
//! (`vlc_fourcc_to_vdp_ycc`), decoder device / video context accessors
//! (`GetVDPAUOpaqueDevice`, `GetVDPAUOpaqueContext`), reference-counted VDPAU
//! video frame & field picture contexts (`vlc_vdp_video_frame_t`,
//! `vlc_vdp_video_field_t`, `vlc_vdp_video_create`, `vlc_vdp_video_attach`,
//! `vlc_vdp_video_copy`, `vlc_vdp_video_destroy`), and output surface pools
//! (`vlc_vdp_output_surface_t`, `vlc_vdp_output_pool_create`).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Header guard equivalent of `#define VLC_VDPAU_H`.
pub const VLC_VDPAU_H: u32 = 1;

// ---------------------------------------------------------------------------
// Core VDPAU primitive types & constants (self-contained mirror of <vdpau/vdpau.h>)
// ---------------------------------------------------------------------------

/// VDPAU boolean (`VdpBool`).
pub type VdpBool = i32;
pub const VDP_FALSE: VdpBool = 0;
pub const VDP_TRUE: VdpBool = 1;

/// Invalid VDPAU object handle sentinel (`VDP_INVALID_HANDLE`).
pub const VDP_INVALID_HANDLE: u32 = u32::MAX;

/// VDPAU device handle (`VdpDevice`).
pub type VdpDevice = u32;
/// VDPAU video surface handle (`VdpVideoSurface`).
pub type VdpVideoSurface = u32;
/// VDPAU output surface handle (`VdpOutputSurface`).
pub type VdpOutputSurface = u32;
/// VDPAU bitmap surface handle (`VdpBitmapSurface`).
pub type VdpBitmapSurface = u32;
/// VDPAU hardware decoder handle (`VdpDecoder`).
pub type VdpDecoder = u32;
/// VDPAU video mixer handle (`VdpVideoMixer`).
pub type VdpVideoMixer = u32;
/// VDPAU presentation queue target handle (`VdpPresentationQueueTarget`).
pub type VdpPresentationQueueTarget = u32;
/// VDPAU presentation queue handle (`VdpPresentationQueue`).
pub type VdpPresentationQueue = u32;
/// VDPAU presentation timestamp in nanoseconds (`VdpTime`).
pub type VdpTime = u64;
/// VDPAU function identifier (`VdpFuncId`).
pub type VdpFuncId = u32;

pub const VDP_FUNC_ID_GET_ERROR_STRING: VdpFuncId = 0;
pub const VDP_FUNC_ID_GET_PROC_ADDRESS: VdpFuncId = 1;
pub const VDP_FUNC_ID_GET_API_VERSION: VdpFuncId = 2;
pub const VDP_FUNC_ID_GET_INFORMATION_STRING: VdpFuncId = 4;
pub const VDP_FUNC_ID_DEVICE_DESTROY: VdpFuncId = 5;
pub const VDP_FUNC_ID_GENERATE_CSC_MATRIX: VdpFuncId = 6;
pub const VDP_FUNC_ID_VIDEO_SURFACE_QUERY_CAPABILITIES: VdpFuncId = 7;
pub const VDP_FUNC_ID_VIDEO_SURFACE_QUERY_GET_PUT_BITS_Y_CB_CR_CAPABILITIES: VdpFuncId = 8;
pub const VDP_FUNC_ID_VIDEO_SURFACE_CREATE: VdpFuncId = 9;
pub const VDP_FUNC_ID_VIDEO_SURFACE_DESTROY: VdpFuncId = 10;
pub const VDP_FUNC_ID_VIDEO_SURFACE_GET_PARAMETERS: VdpFuncId = 11;
pub const VDP_FUNC_ID_VIDEO_SURFACE_GET_BITS_Y_CB_CR: VdpFuncId = 12;
pub const VDP_FUNC_ID_VIDEO_SURFACE_PUT_BITS_Y_CB_CR: VdpFuncId = 13;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_QUERY_CAPABILITIES: VdpFuncId = 14;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_QUERY_GET_PUT_BITS_NATIVE_CAPABILITIES: VdpFuncId = 15;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_QUERY_PUT_BITS_INDEXED_CAPABILITIES: VdpFuncId = 16;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_QUERY_PUT_BITS_Y_CB_CR_CAPABILITIES: VdpFuncId = 17;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_CREATE: VdpFuncId = 18;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_DESTROY: VdpFuncId = 19;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_GET_PARAMETERS: VdpFuncId = 20;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_GET_BITS_NATIVE: VdpFuncId = 21;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_PUT_BITS_NATIVE: VdpFuncId = 22;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_PUT_BITS_INDEXED: VdpFuncId = 23;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_PUT_BITS_Y_CB_CR: VdpFuncId = 24;
pub const VDP_FUNC_ID_BITMAP_SURFACE_QUERY_CAPABILITIES: VdpFuncId = 25;
pub const VDP_FUNC_ID_BITMAP_SURFACE_CREATE: VdpFuncId = 26;
pub const VDP_FUNC_ID_BITMAP_SURFACE_DESTROY: VdpFuncId = 27;
pub const VDP_FUNC_ID_BITMAP_SURFACE_GET_PARAMETERS: VdpFuncId = 28;
pub const VDP_FUNC_ID_BITMAP_SURFACE_PUT_BITS_NATIVE: VdpFuncId = 29;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_RENDER_OUTPUT_SURFACE: VdpFuncId = 33;
pub const VDP_FUNC_ID_OUTPUT_SURFACE_RENDER_BITMAP_SURFACE: VdpFuncId = 34;
pub const VDP_FUNC_ID_DECODER_QUERY_CAPABILITIES: VdpFuncId = 36;
pub const VDP_FUNC_ID_DECODER_CREATE: VdpFuncId = 37;
pub const VDP_FUNC_ID_DECODER_DESTROY: VdpFuncId = 38;
pub const VDP_FUNC_ID_DECODER_GET_PARAMETERS: VdpFuncId = 39;
pub const VDP_FUNC_ID_DECODER_RENDER: VdpFuncId = 40;
pub const VDP_FUNC_ID_VIDEO_MIXER_QUERY_FEATURE_SUPPORT: VdpFuncId = 41;
pub const VDP_FUNC_ID_VIDEO_MIXER_QUERY_PARAMETER_SUPPORT: VdpFuncId = 42;
pub const VDP_FUNC_ID_VIDEO_MIXER_QUERY_ATTRIBUTE_SUPPORT: VdpFuncId = 43;
pub const VDP_FUNC_ID_VIDEO_MIXER_QUERY_PARAMETER_VALUE_RANGE: VdpFuncId = 44;
pub const VDP_FUNC_ID_VIDEO_MIXER_QUERY_ATTRIBUTE_VALUE_RANGE: VdpFuncId = 45;
pub const VDP_FUNC_ID_VIDEO_MIXER_CREATE: VdpFuncId = 46;
pub const VDP_FUNC_ID_VIDEO_MIXER_SET_FEATURE_ENABLES: VdpFuncId = 47;
pub const VDP_FUNC_ID_VIDEO_MIXER_SET_ATTRIBUTE_VALUES: VdpFuncId = 48;
pub const VDP_FUNC_ID_VIDEO_MIXER_GET_FEATURE_SUPPORT: VdpFuncId = 49;
pub const VDP_FUNC_ID_VIDEO_MIXER_GET_FEATURE_ENABLES: VdpFuncId = 50;
pub const VDP_FUNC_ID_VIDEO_MIXER_GET_PARAMETER_VALUES: VdpFuncId = 51;
pub const VDP_FUNC_ID_VIDEO_MIXER_GET_ATTRIBUTE_VALUES: VdpFuncId = 52;
pub const VDP_FUNC_ID_VIDEO_MIXER_DESTROY: VdpFuncId = 53;
pub const VDP_FUNC_ID_VIDEO_MIXER_RENDER: VdpFuncId = 54;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_TARGET_DESTROY: VdpFuncId = 55;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_CREATE: VdpFuncId = 56;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_DESTROY: VdpFuncId = 57;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_SET_BACKGROUND_COLOR: VdpFuncId = 58;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_GET_BACKGROUND_COLOR: VdpFuncId = 59;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_GET_TIME: VdpFuncId = 62;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_DISPLAY: VdpFuncId = 63;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_BLOCK_UNTIL_SURFACE_IDLE: VdpFuncId = 64;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_QUERY_SURFACE_STATUS: VdpFuncId = 65;
pub const VDP_FUNC_ID_PREEMPTION_CALLBACK_REGISTER: VdpFuncId = 66;
pub const VDP_FUNC_ID_PRESENTATION_QUEUE_TARGET_CREATE_X11: VdpFuncId = 67;

/// VDPAU status return codes (`VdpStatus`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpStatus {
    #[default]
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
    InvalidDisplay = 13,
    InvalidScreen = 14,
    InvalidDecoderProfile = 15,
    InvalidDecoderLevel = 16,
    InvalidDecoderMacroblocks = 17,
    InvalidFuncId = 18,
    InvalidVideoMixerFeature = 19,
    InvalidVideoMixerParameter = 20,
    InvalidVideoMixerAttribute = 21,
    InvalidVideoMixerPictureStructure = 22,
    InvalidOutputSurfaceRenderBlendFactor = 23,
    InvalidOutputSurfaceRenderBlendEquation = 24,
    InvalidBlendState = 25,
    InvalidStructVersion = 26,
    Resources = 27,
    HandleMemory = 28,
    Error = 29,
}

impl VdpStatus {
    /// Returns `true` if status is `VdpStatus::Ok`.
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    /// Returns a human-readable description matching VDPAU error strings.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "No error",
            Self::NoImplementation => "No backend implementation",
            Self::DisplayPreempted => "The display was preempted",
            Self::InvalidHandle => "An invalid handle value was provided",
            Self::InvalidPointer => "An invalid pointer was provided",
            Self::InvalidChromaType => "An invalid chroma type was provided",
            Self::InvalidYCbCrFormat => "An invalid YCbCr format was provided",
            Self::InvalidRgbaFormat => "An invalid RGBA format was provided",
            Self::InvalidIndexedFormat => "An invalid indexed format was provided",
            Self::InvalidColorTableFormat => "An invalid color table format was provided",
            Self::InvalidColorStandard => "An invalid color standard was provided",
            Self::InvalidValue => "An invalid value was provided",
            Self::InvalidSize => "An invalid size was provided",
            Self::InvalidDisplay => "An invalid display was provided",
            Self::InvalidScreen => "An invalid screen was provided",
            Self::InvalidDecoderProfile => "An invalid decoder profile was provided",
            Self::InvalidDecoderLevel => "An invalid decoder level was provided",
            Self::InvalidDecoderMacroblocks => "An invalid decoder macroblocks value was provided",
            Self::InvalidFuncId => "An invalid function ID was provided",
            Self::InvalidVideoMixerFeature => "An invalid video mixer feature was provided",
            Self::InvalidVideoMixerParameter => "An invalid video mixer parameter was provided",
            Self::InvalidVideoMixerAttribute => "An invalid video mixer attribute was provided",
            Self::InvalidVideoMixerPictureStructure => {
                "An invalid video mixer picture structure was provided"
            }
            Self::InvalidOutputSurfaceRenderBlendFactor => {
                "An invalid output surface render blend factor was provided"
            }
            Self::InvalidOutputSurfaceRenderBlendEquation => {
                "An invalid output surface render blend equation was provided"
            }
            Self::InvalidBlendState => "An invalid blend state was provided",
            Self::InvalidStructVersion => "An invalid struct version was provided",
            Self::Resources => "Insufficient resources",
            Self::HandleMemory => "Insufficient handle memory",
            Self::Error => "A catch-all error occurred",
        }
    }

    /// Converts this `VdpStatus` into a `VlcResult<()>`.
    pub fn to_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::Ok => Ok(()),
            Self::NoImplementation => Err(VlcError::Unsupported(self.as_str().to_owned())),
            Self::Resources | Self::HandleMemory => Err(VlcError::NoMem),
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
            | Self::InvalidDisplay
            | Self::InvalidScreen
            | Self::InvalidDecoderProfile
            | Self::InvalidDecoderLevel
            | Self::InvalidDecoderMacroblocks
            | Self::InvalidFuncId
            | Self::InvalidVideoMixerFeature
            | Self::InvalidVideoMixerParameter
            | Self::InvalidVideoMixerAttribute
            | Self::InvalidVideoMixerPictureStructure
            | Self::InvalidOutputSurfaceRenderBlendFactor
            | Self::InvalidOutputSurfaceRenderBlendEquation
            | Self::InvalidBlendState
            | Self::InvalidStructVersion => Err(VlcError::InvalidArg(self.as_str().to_owned())),
            Self::DisplayPreempted | Self::Error => Err(VlcError::Generic(self.as_str().to_owned())),
        }
    }
}

impl fmt::Display for VdpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub const VDP_STATUS_OK: VdpStatus = VdpStatus::Ok;
pub const VDP_STATUS_NO_IMPLEMENTATION: VdpStatus = VdpStatus::NoImplementation;
pub const VDP_STATUS_RESOURCES: VdpStatus = VdpStatus::Resources;

/// VDPAU chroma subsampling format (`VdpChromaType`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpChromaType {
    #[default]
    Chroma420 = 0,
    Chroma422 = 1,
    Chroma444 = 2,
    Chroma420_16 = 3,
    Chroma422_16 = 4,
    Chroma444_16 = 5,
}

pub const VDP_CHROMA_TYPE_420: VdpChromaType = VdpChromaType::Chroma420;
pub const VDP_CHROMA_TYPE_422: VdpChromaType = VdpChromaType::Chroma422;
pub const VDP_CHROMA_TYPE_444: VdpChromaType = VdpChromaType::Chroma444;

/// VDPAU YCbCr pixel memory layout (`VdpYCbCrFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpYCbCrFormat {
    #[default]
    Nv12 = 0,
    Yv12 = 1,
    Uyvy = 2,
    Yuyv = 3,
    Y8u8v8a8 = 4,
    V8u8y8a8 = 5,
    P010 = 6,
    P016 = 7,
    Yuv444P16 = 8,
}

pub const VDP_YCBCR_FORMAT_NV12: VdpYCbCrFormat = VdpYCbCrFormat::Nv12;
pub const VDP_YCBCR_FORMAT_YV12: VdpYCbCrFormat = VdpYCbCrFormat::Yv12;
pub const VDP_YCBCR_FORMAT_UYVY: VdpYCbCrFormat = VdpYCbCrFormat::Uyvy;
pub const VDP_YCBCR_FORMAT_YUYV: VdpYCbCrFormat = VdpYCbCrFormat::Yuyv;

/// VDPAU RGBA surface format (`VdpRGBAFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpRGBAFormat {
    #[default]
    B8g8r8a8 = 0,
    R8g8b8a8 = 1,
    R10g10b10a2 = 2,
    B10g10r10a2 = 3,
    A8 = 4,
}

/// VDPAU indexed surface format (`VdpIndexedFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpIndexedFormat {
    A4i4 = 0,
    I4a4 = 1,
    A8i8 = 2,
    I8a8 = 3,
}

/// VDPAU color table format (`VdpColorTableFormat`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpColorTableFormat {
    B8g8r8x8 = 0,
}

/// VDPAU color standard for YCbCr-to-RGB matrix generation (`VdpColorStandard`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpColorStandard {
    #[default]
    IturBt601 = 0,
    IturBt709 = 1,
    Smpte240m = 2,
}

/// VDPAU hardware decoder profile (`VdpDecoderProfile`).
pub type VdpDecoderProfile = u32;
pub const VDP_DECODER_PROFILE_MPEG1: VdpDecoderProfile = 0;
pub const VDP_DECODER_PROFILE_MPEG2_SIMPLE: VdpDecoderProfile = 1;
pub const VDP_DECODER_PROFILE_MPEG2_MAIN: VdpDecoderProfile = 2;
pub const VDP_DECODER_PROFILE_H264_BASELINE: VdpDecoderProfile = 6;
pub const VDP_DECODER_PROFILE_H264_MAIN: VdpDecoderProfile = 7;
pub const VDP_DECODER_PROFILE_H264_HIGH: VdpDecoderProfile = 8;
pub const VDP_DECODER_PROFILE_VC1_SIMPLE: VdpDecoderProfile = 9;
pub const VDP_DECODER_PROFILE_VC1_MAIN: VdpDecoderProfile = 10;
pub const VDP_DECODER_PROFILE_VC1_ADVANCED: VdpDecoderProfile = 11;
pub const VDP_DECODER_PROFILE_MPEG4_PART2_SP: VdpDecoderProfile = 12;
pub const VDP_DECODER_PROFILE_MPEG4_PART2_ASP: VdpDecoderProfile = 13;
pub const VDP_DECODER_PROFILE_HEVC_MAIN: VdpDecoderProfile = 100;
pub const VDP_DECODER_PROFILE_HEVC_MAIN_10: VdpDecoderProfile = 101;
pub const VDP_DECODER_PROFILE_HEVC_MAIN_444: VdpDecoderProfile = 103;

/// VDPAU video mixer feature identifier (`VdpVideoMixerFeature`).
pub type VdpVideoMixerFeature = u32;
/// VDPAU video mixer creation parameter identifier (`VdpVideoMixerParameter`).
pub type VdpVideoMixerParameter = u32;
/// VDPAU video mixer runtime attribute identifier (`VdpVideoMixerAttribute`).
pub type VdpVideoMixerAttribute = u32;

/// VDPAU video mixer input picture structure (`VdpVideoMixerPictureStructure`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpVideoMixerPictureStructure {
    TopField = 0,
    BottomField = 1,
    #[default]
    Frame = 2,
}

pub const VDP_VIDEO_MIXER_PICTURE_STRUCTURE_TOP_FIELD: VdpVideoMixerPictureStructure =
    VdpVideoMixerPictureStructure::TopField;
pub const VDP_VIDEO_MIXER_PICTURE_STRUCTURE_BOTTOM_FIELD: VdpVideoMixerPictureStructure =
    VdpVideoMixerPictureStructure::BottomField;
pub const VDP_VIDEO_MIXER_PICTURE_STRUCTURE_FRAME: VdpVideoMixerPictureStructure =
    VdpVideoMixerPictureStructure::Frame;

/// VDPAU presentation queue surface status (`VdpPresentationQueueStatus`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpPresentationQueueStatus {
    #[default]
    Idle = 0,
    Queued = 1,
    Visible = 2,
}

/// 2D rectangle (`VdpRect`), half-open `[x0, x1) x [y0, y1)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpRect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

/// Normalized RGBA color (`VdpColor`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VdpColor {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

/// Current version of `VdpProcamp` (`VDP_PROCAMP_VERSION`).
pub const VDP_PROCAMP_VERSION: u32 = 0;

/// Color adjustment parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    /// Returns VLC's default neutral procamp (`brightness: 0.0, contrast: 1.0, saturation: 1.0, hue: 0.0`).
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

/// 3x4 color space conversion matrix (`VdpCSCMatrix`): `[R, G, B]^T = M * [Y, Cb, Cr, 1]^T`.
pub type VdpCSCMatrix = [[f32; 4]; 3];

/// Blend factor (`VdpOutputSurfaceRenderBlendFactor`).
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

/// Blend equation (`VdpOutputSurfaceRenderBlendEquation`).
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

pub const VDP_OUTPUT_SURFACE_RENDER_BLEND_STATE_VERSION: u32 = 0;

/// Output surface blending state (`VdpOutputSurfaceRenderBlendState`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpOutputSurfaceRenderBlendState {
    pub struct_version: u32,
    pub blend_factor_source_color: VdpOutputSurfaceRenderBlendFactor,
    pub blend_factor_destination_color: VdpOutputSurfaceRenderBlendFactor,
    pub blend_factor_source_alpha: VdpOutputSurfaceRenderBlendFactor,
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
            blend_factor_destination_color: VdpOutputSurfaceRenderBlendFactor::Zero,
            blend_factor_source_alpha: VdpOutputSurfaceRenderBlendFactor::One,
            blend_factor_destination_alpha: VdpOutputSurfaceRenderBlendFactor::Zero,
            blend_equation_color: VdpOutputSurfaceRenderBlendEquation::Add,
            blend_equation_alpha: VdpOutputSurfaceRenderBlendEquation::Add,
            blend_constant: VdpColor::default(),
        }
    }
}

pub const VDP_LAYER_VERSION: u32 = 0;

/// Video mixer composition layer (`VdpLayer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VdpLayer {
    pub struct_version: u32,
    pub source_surface: VdpOutputSurface,
    pub source_rect: Option<VdpRect>,
    pub destination_rect: Option<VdpRect>,
}

/// Bitstream slice buffer passed to `vdp_decoder_render` (`VdpBitstreamBuffer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdpBitstreamBuffer {
    pub struct_version: u32,
    pub bitstream: Vec<u8>,
}

/// Codec-agnostic picture metadata passed to `vdp_decoder_render` (`VdpPictureInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct VdpPictureInfo {
    pub profile: VdpDecoderProfile,
    pub frame_num: u32,
    pub field_pic_flag: bool,
    pub bottom_field_flag: bool,
    pub num_ref_frames: u32,
    pub is_reference: bool,
    pub payload: Vec<u8>,
}

/// Typed value container for video mixer parameters/attributes.
#[derive(Debug, Clone, PartialEq)]
pub enum VdpMixerValue {
    Bool(bool),
    U32(u32),
    F32(f32),
    ChromaType(VdpChromaType),
    Color(VdpColor),
    CscMatrix(VdpCSCMatrix),
}

/// Preemption callback type (`VdpPreemptionCallback`).
pub type VdpPreemptionCallback = Arc<dyn Fn(VdpDevice) + Send + Sync>;

/// Computes a standard VDPAU 3x4 YCbCr-to-RGB color space conversion matrix.
///
/// Mirrors the VDPAU `VdpGenerateCSCMatrix` specification for ITU-R BT.601,
/// ITU-R BT.709, and SMPTE 240M with `VdpProcamp` brightness, contrast,
/// saturation, and hue adjustments.
pub fn generate_csc_matrix(
    procamp: Option<&VdpProcamp>,
    standard: VdpColorStandard,
) -> Result<VdpCSCMatrix, VdpStatus> {
    let default_pc = VdpProcamp::default();
    let pc = procamp.unwrap_or(&default_pc);
    if pc.struct_version != VDP_PROCAMP_VERSION {
        return Err(VdpStatus::InvalidStructVersion);
    }

    // Luma weight constants (Kr, Kb) per color standard.
    let (kr, kb) = match standard {
        VdpColorStandard::IturBt601 => (0.299_f32, 0.114_f32),
        VdpColorStandard::IturBt709 => (0.2126_f32, 0.0722_f32),
        VdpColorStandard::Smpte240m => (0.212_f32, 0.087_f32),
    };
    let kg = 1.0 - kr - kb;

    // Studio-range (16..235 / 16..240) to full-range RGB scale factors.
    let y_scale = (255.0 / 219.0) * pc.contrast;
    let c_scale = (255.0 / 224.0) * pc.contrast * pc.saturation;

    let cos_hue = pc.hue.cos();
    let sin_hue = pc.hue.sin();

    // Base studio-swing YCbCr -> RGB coefficients before hue rotation:
    // R = y_scale * (Y - 16/255) + c_scale * 2*(1 - kr) * Cr'
    // G = y_scale * (Y - 16/255) - c_scale * (2*kb*(1-kb)/kg * Cb' + 2*kr*(1-kr)/kg * Cr')
    // B = y_scale * (Y - 16/255) + c_scale * 2*(1 - kb) * Cb'
    // where [Cb', Cr'] = R(hue) * [Cb - 0.5, Cr - 0.5].
    let r_cr = c_scale * 2.0 * (1.0 - kr);
    let g_cb = -c_scale * 2.0 * kb * (1.0 - kb) / kg;
    let g_cr = -c_scale * 2.0 * kr * (1.0 - kr) / kg;
    let b_cb = c_scale * 2.0 * (1.0 - kb);

    let r_u = r_cr * sin_hue;
    let r_v = r_cr * cos_hue;

    let g_u = g_cb * cos_hue + g_cr * sin_hue;
    let g_v = -g_cb * sin_hue + g_cr * cos_hue;

    let b_u = b_cb * cos_hue;
    let b_v = -b_cb * sin_hue;

    let y_bias = -16.0 / 255.0;
    let c_bias = -128.0 / 255.0;

    let r_off = y_scale * y_bias + (r_u + r_v) * c_bias + pc.brightness;
    let g_off = y_scale * y_bias + (g_u + g_v) * c_bias + pc.brightness;
    let b_off = y_scale * y_bias + (b_u + b_v) * c_bias + pc.brightness;

    Ok([
        [y_scale, r_u, r_v, r_off],
        [y_scale, g_u, g_v, g_off],
        [y_scale, b_u, b_v, b_off],
    ])
}

// ---------------------------------------------------------------------------
// VDPAU dispatch table & driver interface (`vdp_t` / `vdp_*`)
// ---------------------------------------------------------------------------

/// Trait abstracting the VDPAU driver function table (`vdp_vtable_t`).
///
/// Every method defaults to returning `VdpStatus::NoImplementation` (matching
/// `CHECK_FUNC` in `vlc_vdpau.c` when a function pointer is `NULL`).
pub trait VdpBackend: Send + Sync {
    fn get_error_string(&self, _status: VdpStatus) -> Option<&'static str> {
        None
    }

    fn get_proc_address(&self, _device: VdpDevice, _func_id: VdpFuncId) -> Result<(), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn get_api_version(&self) -> Result<u32, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn get_information_string(&self) -> Result<String, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn device_destroy(&self, _device: VdpDevice) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn generate_csc_matrix(
        &self,
        _procamp: Option<&VdpProcamp>,
        _standard: VdpColorStandard,
    ) -> Result<VdpCSCMatrix, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_surface_query_capabilities(
        &self,
        _device: VdpDevice,
        _chroma_type: VdpChromaType,
    ) -> Result<(VdpBool, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_surface_query_get_put_bits_y_cb_cr_capabilities(
        &self,
        _device: VdpDevice,
        _chroma_type: VdpChromaType,
        _format: VdpYCbCrFormat,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_surface_create(
        &self,
        _device: VdpDevice,
        _chroma_type: VdpChromaType,
        _width: u32,
        _height: u32,
    ) -> Result<VdpVideoSurface, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_surface_destroy(&self, _surface: VdpVideoSurface) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn video_surface_get_parameters(
        &self,
        _surface: VdpVideoSurface,
    ) -> Result<(VdpChromaType, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_surface_get_bits_y_cb_cr(
        &self,
        _surface: VdpVideoSurface,
        _format: VdpYCbCrFormat,
        _planes: &mut [&mut [u8]],
        _pitches: &[u32],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn video_surface_put_bits_y_cb_cr(
        &self,
        _surface: VdpVideoSurface,
        _format: VdpYCbCrFormat,
        _planes: &[&[u8]],
        _pitches: &[u32],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_query_capabilities(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
    ) -> Result<(VdpBool, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_query_get_put_bits_native_capabilities(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_query_put_bits_indexed_capabilities(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
        _indexed_format: VdpIndexedFormat,
        _color_table_format: VdpColorTableFormat,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_query_put_bits_y_cb_cr_capabilities(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
        _ycc_format: VdpYCbCrFormat,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_create(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
        _width: u32,
        _height: u32,
    ) -> Result<VdpOutputSurface, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_destroy(&self, _surface: VdpOutputSurface) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_get_parameters(
        &self,
        _surface: VdpOutputSurface,
    ) -> Result<(VdpRGBAFormat, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn output_surface_get_bits_native(
        &self,
        _surface: VdpOutputSurface,
        _src_rect: Option<&VdpRect>,
        _planes: &mut [&mut [u8]],
        _pitches: &[u32],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_put_bits_native(
        &self,
        _surface: VdpOutputSurface,
        _planes: &[&[u8]],
        _pitches: &[u32],
        _dst_rect: Option<&VdpRect>,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_put_bits_indexed(
        &self,
        _surface: VdpOutputSurface,
        _indexed_format: VdpIndexedFormat,
        _planes: &[&[u8]],
        _pitches: &[u32],
        _dst_rect: Option<&VdpRect>,
        _color_table_format: VdpColorTableFormat,
        _color_table: &[u8],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_put_bits_y_cb_cr(
        &self,
        _surface: VdpOutputSurface,
        _ycc_format: VdpYCbCrFormat,
        _planes: &[&[u8]],
        _pitches: &[u32],
        _dst_rect: Option<&VdpRect>,
        _csc_matrix: Option<&VdpCSCMatrix>,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn bitmap_surface_query_capabilities(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
    ) -> Result<(VdpBool, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn bitmap_surface_create(
        &self,
        _device: VdpDevice,
        _format: VdpRGBAFormat,
        _width: u32,
        _height: u32,
        _frequently_accessed: VdpBool,
    ) -> Result<VdpBitmapSurface, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn bitmap_surface_destroy(&self, _surface: VdpBitmapSurface) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn bitmap_surface_get_parameters(
        &self,
        _surface: VdpBitmapSurface,
    ) -> Result<(VdpRGBAFormat, u32, u32, VdpBool), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn bitmap_surface_put_bits_native(
        &self,
        _surface: VdpBitmapSurface,
        _planes: &[&[u8]],
        _pitches: &[u32],
        _dst_rect: Option<&VdpRect>,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_render_output_surface(
        &self,
        _dst_surface: VdpOutputSurface,
        _dst_rect: Option<&VdpRect>,
        _src_surface: VdpOutputSurface,
        _src_rect: Option<&VdpRect>,
        _colors: Option<&[VdpColor]>,
        _blend_state: Option<&VdpOutputSurfaceRenderBlendState>,
        _flags: u32,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn output_surface_render_bitmap_surface(
        &self,
        _dst_surface: VdpOutputSurface,
        _dst_rect: Option<&VdpRect>,
        _src_surface: VdpBitmapSurface,
        _src_rect: Option<&VdpRect>,
        _colors: Option<&[VdpColor]>,
        _blend_state: Option<&VdpOutputSurfaceRenderBlendState>,
        _flags: u32,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn decoder_query_capabilities(
        &self,
        _device: VdpDevice,
        _profile: VdpDecoderProfile,
    ) -> Result<(VdpBool, u32, u32, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn decoder_create(
        &self,
        _device: VdpDevice,
        _profile: VdpDecoderProfile,
        _width: u32,
        _height: u32,
        _max_references: u32,
    ) -> Result<VdpDecoder, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn decoder_destroy(&self, _decoder: VdpDecoder) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn decoder_get_parameters(
        &self,
        _decoder: VdpDecoder,
    ) -> Result<(VdpDecoderProfile, u32, u32), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn decoder_render(
        &self,
        _decoder: VdpDecoder,
        _target: VdpVideoSurface,
        _picture_info: &VdpPictureInfo,
        _bitstream_buffers: &[VdpBitstreamBuffer],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn video_mixer_query_feature_support(
        &self,
        _device: VdpDevice,
        _feature: VdpVideoMixerFeature,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_query_parameter_support(
        &self,
        _device: VdpDevice,
        _parameter: VdpVideoMixerParameter,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_query_attribute_support(
        &self,
        _device: VdpDevice,
        _attribute: VdpVideoMixerAttribute,
    ) -> Result<VdpBool, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_query_parameter_value_range(
        &self,
        _device: VdpDevice,
        _parameter: VdpVideoMixerParameter,
    ) -> Result<(VdpMixerValue, VdpMixerValue), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_query_attribute_value_range(
        &self,
        _device: VdpDevice,
        _attribute: VdpVideoMixerAttribute,
    ) -> Result<(VdpMixerValue, VdpMixerValue), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_create(
        &self,
        _device: VdpDevice,
        _features: &[VdpVideoMixerFeature],
        _parameters: &[(VdpVideoMixerParameter, VdpMixerValue)],
    ) -> Result<VdpVideoMixer, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_set_feature_enables(
        &self,
        _mixer: VdpVideoMixer,
        _features: &[VdpVideoMixerFeature],
        _enables: &[VdpBool],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn video_mixer_set_attribute_values(
        &self,
        _mixer: VdpVideoMixer,
        _attributes: &[(VdpVideoMixerAttribute, VdpMixerValue)],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn video_mixer_get_feature_support(
        &self,
        _mixer: VdpVideoMixer,
        _features: &[VdpVideoMixerFeature],
    ) -> Result<Vec<VdpBool>, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_get_feature_enables(
        &self,
        _mixer: VdpVideoMixer,
        _features: &[VdpVideoMixerFeature],
    ) -> Result<Vec<VdpBool>, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_get_parameter_values(
        &self,
        _mixer: VdpVideoMixer,
        _parameters: &[VdpVideoMixerParameter],
    ) -> Result<Vec<VdpMixerValue>, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_get_attribute_values(
        &self,
        _mixer: VdpVideoMixer,
        _attributes: &[VdpVideoMixerAttribute],
    ) -> Result<Vec<VdpMixerValue>, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn video_mixer_destroy(&self, _mixer: VdpVideoMixer) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    #[allow(clippy::too_many_arguments)]
    fn video_mixer_render(
        &self,
        _mixer: VdpVideoMixer,
        _background_surface: VdpOutputSurface,
        _background_source_rect: Option<&VdpRect>,
        _current_picture_structure: VdpVideoMixerPictureStructure,
        _video_surfaces_past: &[VdpVideoSurface],
        _video_surface_current: VdpVideoSurface,
        _video_surfaces_future: &[VdpVideoSurface],
        _video_source_rect: Option<&VdpRect>,
        _destination_surface: VdpOutputSurface,
        _destination_rect: Option<&VdpRect>,
        _destination_video_rect: Option<&VdpRect>,
        _layers: &[VdpLayer],
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_target_destroy(&self, _target: VdpPresentationQueueTarget) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_create(
        &self,
        _device: VdpDevice,
        _target: VdpPresentationQueueTarget,
    ) -> Result<VdpPresentationQueue, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn presentation_queue_destroy(&self, _queue: VdpPresentationQueue) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_set_background_color(
        &self,
        _queue: VdpPresentationQueue,
        _color: &VdpColor,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_get_background_color(
        &self,
        _queue: VdpPresentationQueue,
    ) -> Result<VdpColor, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn presentation_queue_get_time(&self, _queue: VdpPresentationQueue) -> Result<VdpTime, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn presentation_queue_display(
        &self,
        _queue: VdpPresentationQueue,
        _surface: VdpOutputSurface,
        _clip_width: u32,
        _clip_height: u32,
        _earliest_presentation_time: VdpTime,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_block_until_surface_idle(
        &self,
        _queue: VdpPresentationQueue,
        _surface: VdpOutputSurface,
    ) -> Result<VdpTime, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn presentation_queue_query_surface_status(
        &self,
        _queue: VdpPresentationQueue,
        _surface: VdpOutputSurface,
    ) -> Result<(VdpPresentationQueueStatus, VdpTime), VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }

    fn preemption_callback_register(
        &self,
        _device: VdpDevice,
        _callback: VdpPreemptionCallback,
    ) -> VdpStatus {
        VdpStatus::NoImplementation
    }

    fn presentation_queue_target_create_x11(
        &self,
        _device: VdpDevice,
        _drawable: u32,
    ) -> Result<VdpPresentationQueueTarget, VdpStatus> {
        Err(VdpStatus::NoImplementation)
    }
}

/// Default empty backend returning `VdpStatus::NoImplementation`.
#[derive(Debug, Default)]
pub struct NullVdpBackend;

impl VdpBackend for NullVdpBackend {}

/// VDPAU driver instance (`struct vdp_s` / `vdp_t`).
pub struct Vdp {
    backend: Arc<dyn VdpBackend>,
    display_name: Option<String>,
    screen_num: i32,
}

/// C alias matching `typedef struct vdp_s vdp_t;`.
pub type vdp_t = Vdp;

impl fmt::Debug for Vdp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vdp")
            .field("display_name", &self.display_name)
            .field("screen_num", &self.screen_num)
            .finish_non_exhaustive()
    }
}

impl Vdp {
    /// Creates a new `Vdp` instance backed by the given `VdpBackend`.
    pub fn new(backend: Arc<dyn VdpBackend>) -> Self {
        Self {
            backend,
            display_name: None,
            screen_num: 0,
        }
    }

    /// Creates a `Vdp` instance with an unimplemented (`NullVdpBackend`) table.
    pub fn null() -> Self {
        Self::new(Arc::new(NullVdpBackend))
    }

    /// Returns a reference to the underlying backend.
    pub fn backend(&self) -> &dyn VdpBackend {
        self.backend.as_ref()
    }
}

// ---------------------------------------------------------------------------
// Free-standing `vdp_*` API wrappers mirroring `vlc_vdpau.h` lines 30-173
// ---------------------------------------------------------------------------

pub fn vdp_get_error_string(vdp: &Vdp, status: VdpStatus) -> &'static str {
    match vdp.backend.get_error_string(status) {
        Some(s) => s,
        None => {
            if status != VdpStatus::Ok {
                "Unknown error"
            } else {
                "No error"
            }
        }
    }
}

pub fn vdp_get_proc_address(vdp: &Vdp, device: VdpDevice, func_id: VdpFuncId) -> VdpStatus {
    match vdp.backend.get_proc_address(device, func_id) {
        Ok(()) => VdpStatus::Ok,
        Err(e) => e,
    }
}

pub fn vdp_get_api_version(vdp: &Vdp, version: &mut u32) -> VdpStatus {
    match vdp.backend.get_api_version() {
        Ok(v) => {
            *version = v;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_get_information_string(vdp: &Vdp, info: &mut String) -> VdpStatus {
    match vdp.backend.get_information_string() {
        Ok(s) => {
            *info = s;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_device_destroy(vdp: &Vdp, device: VdpDevice) -> VdpStatus {
    vdp.backend.device_destroy(device)
}

pub fn vdp_generate_csc_matrix(
    vdp: &Vdp,
    procamp: Option<&VdpProcamp>,
    standard: VdpColorStandard,
    csc_matrix: &mut VdpCSCMatrix,
) -> VdpStatus {
    match vdp.backend.generate_csc_matrix(procamp, standard) {
        Ok(m) => {
            *csc_matrix = m;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_surface_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    chroma_type: VdpChromaType,
    is_supported: &mut VdpBool,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    match vdp
        .backend
        .video_surface_query_capabilities(device, chroma_type)
    {
        Ok((ok, mw, mh)) => {
            *is_supported = ok;
            *max_width = mw;
            *max_height = mh;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_surface_query_get_put_bits_y_cb_cr_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    chroma_type: VdpChromaType,
    format: VdpYCbCrFormat,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .video_surface_query_get_put_bits_y_cb_cr_capabilities(device, chroma_type, format)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    chroma_type: VdpChromaType,
    width: u32,
    height: u32,
    surface: &mut VdpVideoSurface,
) -> VdpStatus {
    match vdp
        .backend
        .video_surface_create(device, chroma_type, width, height)
    {
        Ok(s) => {
            *surface = s;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_surface_destroy(vdp: &Vdp, surface: VdpVideoSurface) -> VdpStatus {
    vdp.backend.video_surface_destroy(surface)
}

pub fn vdp_video_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    chroma_type: &mut VdpChromaType,
    width: &mut u32,
    height: &mut u32,
) -> VdpStatus {
    match vdp.backend.video_surface_get_parameters(surface) {
        Ok((ct, w, h)) => {
            *chroma_type = ct;
            *width = w;
            *height = h;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_surface_get_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    format: VdpYCbCrFormat,
    planes: &mut [&mut [u8]],
    pitches: &[u32],
) -> VdpStatus {
    vdp.backend
        .video_surface_get_bits_y_cb_cr(surface, format, planes, pitches)
}

pub fn vdp_video_surface_put_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpVideoSurface,
    format: VdpYCbCrFormat,
    planes: &[&[u8]],
    pitches: &[u32],
) -> VdpStatus {
    vdp.backend
        .video_surface_put_bits_y_cb_cr(surface, format, planes, pitches)
}

pub fn vdp_output_surface_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    is_supported: &mut VdpBool,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    match vdp.backend.output_surface_query_capabilities(device, format) {
        Ok((ok, mw, mh)) => {
            *is_supported = ok;
            *max_width = mw;
            *max_height = mh;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_query_get_put_bits_native_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .output_surface_query_get_put_bits_native_capabilities(device, format)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_query_put_bits_indexed_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    indexed_format: VdpIndexedFormat,
    color_table_format: VdpColorTableFormat,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .output_surface_query_put_bits_indexed_capabilities(
            device,
            format,
            indexed_format,
            color_table_format,
        ) {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_query_put_bits_y_cb_cr_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    ycc_format: VdpYCbCrFormat,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .output_surface_query_put_bits_y_cb_cr_capabilities(device, format, ycc_format)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    width: u32,
    height: u32,
    surface: &mut VdpOutputSurface,
) -> VdpStatus {
    match vdp
        .backend
        .output_surface_create(device, format, width, height)
    {
        Ok(s) => {
            *surface = s;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_destroy(vdp: &Vdp, surface: VdpOutputSurface) -> VdpStatus {
    vdp.backend.output_surface_destroy(surface)
}

pub fn vdp_output_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    format: &mut VdpRGBAFormat,
    width: &mut u32,
    height: &mut u32,
) -> VdpStatus {
    match vdp.backend.output_surface_get_parameters(surface) {
        Ok((fmt, w, h)) => {
            *format = fmt;
            *width = w;
            *height = h;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_output_surface_get_bits_native(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    src_rect: Option<&VdpRect>,
    planes: &mut [&mut [u8]],
    pitches: &[u32],
) -> VdpStatus {
    vdp.backend
        .output_surface_get_bits_native(surface, src_rect, planes, pitches)
}

pub fn vdp_output_surface_put_bits_native(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    planes: &[&[u8]],
    pitches: &[u32],
    dst_rect: Option<&VdpRect>,
) -> VdpStatus {
    vdp.backend
        .output_surface_put_bits_native(surface, planes, pitches, dst_rect)
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_output_surface_put_bits_indexed(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    indexed_format: VdpIndexedFormat,
    planes: &[&[u8]],
    pitches: &[u32],
    dst_rect: Option<&VdpRect>,
    color_table_format: VdpColorTableFormat,
    color_table: &[u8],
) -> VdpStatus {
    vdp.backend.output_surface_put_bits_indexed(
        surface,
        indexed_format,
        planes,
        pitches,
        dst_rect,
        color_table_format,
        color_table,
    )
}

pub fn vdp_output_surface_put_bits_y_cb_cr(
    vdp: &Vdp,
    surface: VdpOutputSurface,
    ycc_format: VdpYCbCrFormat,
    planes: &[&[u8]],
    pitches: &[u32],
    dst_rect: Option<&VdpRect>,
    csc_matrix: Option<&VdpCSCMatrix>,
) -> VdpStatus {
    vdp.backend.output_surface_put_bits_y_cb_cr(
        surface, ycc_format, planes, pitches, dst_rect, csc_matrix,
    )
}

pub fn vdp_bitmap_surface_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    is_supported: &mut VdpBool,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    match vdp.backend.bitmap_surface_query_capabilities(device, format) {
        Ok((ok, mw, mh)) => {
            *is_supported = ok;
            *max_width = mw;
            *max_height = mh;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_bitmap_surface_create(
    vdp: &Vdp,
    device: VdpDevice,
    format: VdpRGBAFormat,
    width: u32,
    height: u32,
    frequently_accessed: VdpBool,
    surface: &mut VdpBitmapSurface,
) -> VdpStatus {
    match vdp
        .backend
        .bitmap_surface_create(device, format, width, height, frequently_accessed)
    {
        Ok(s) => {
            *surface = s;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_bitmap_surface_destroy(vdp: &Vdp, surface: VdpBitmapSurface) -> VdpStatus {
    vdp.backend.bitmap_surface_destroy(surface)
}

pub fn vdp_bitmap_surface_get_parameters(
    vdp: &Vdp,
    surface: VdpBitmapSurface,
    format: &mut VdpRGBAFormat,
    width: &mut u32,
    height: &mut u32,
    frequently_accessed: &mut VdpBool,
) -> VdpStatus {
    match vdp.backend.bitmap_surface_get_parameters(surface) {
        Ok((fmt, w, h, fq)) => {
            *format = fmt;
            *width = w;
            *height = h;
            *frequently_accessed = fq;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_bitmap_surface_put_bits_native(
    vdp: &Vdp,
    surface: VdpBitmapSurface,
    planes: &[&[u8]],
    pitches: &[u32],
    dst_rect: Option<&VdpRect>,
) -> VdpStatus {
    vdp.backend
        .bitmap_surface_put_bits_native(surface, planes, pitches, dst_rect)
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_output_surface_render_output_surface(
    vdp: &Vdp,
    dst_surface: VdpOutputSurface,
    dst_rect: Option<&VdpRect>,
    src_surface: VdpOutputSurface,
    src_rect: Option<&VdpRect>,
    colors: Option<&[VdpColor]>,
    blend_state: Option<&VdpOutputSurfaceRenderBlendState>,
    flags: u32,
) -> VdpStatus {
    vdp.backend.output_surface_render_output_surface(
        dst_surface,
        dst_rect,
        src_surface,
        src_rect,
        colors,
        blend_state,
        flags,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_output_surface_render_bitmap_surface(
    vdp: &Vdp,
    dst_surface: VdpOutputSurface,
    dst_rect: Option<&VdpRect>,
    src_surface: VdpBitmapSurface,
    src_rect: Option<&VdpRect>,
    colors: Option<&[VdpColor]>,
    blend_state: Option<&VdpOutputSurfaceRenderBlendState>,
    flags: u32,
) -> VdpStatus {
    vdp.backend.output_surface_render_bitmap_surface(
        dst_surface,
        dst_rect,
        src_surface,
        src_rect,
        colors,
        blend_state,
        flags,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_decoder_query_capabilities(
    vdp: &Vdp,
    device: VdpDevice,
    profile: VdpDecoderProfile,
    is_supported: &mut VdpBool,
    max_level: &mut u32,
    max_macroblocks: &mut u32,
    max_width: &mut u32,
    max_height: &mut u32,
) -> VdpStatus {
    match vdp.backend.decoder_query_capabilities(device, profile) {
        Ok((ok, lvl, mb, mw, mh)) => {
            *is_supported = ok;
            *max_level = lvl;
            *max_macroblocks = mb;
            *max_width = mw;
            *max_height = mh;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_decoder_create(
    vdp: &Vdp,
    device: VdpDevice,
    profile: VdpDecoderProfile,
    width: u32,
    height: u32,
    max_references: u32,
    decoder: &mut VdpDecoder,
) -> VdpStatus {
    match vdp
        .backend
        .decoder_create(device, profile, width, height, max_references)
    {
        Ok(d) => {
            *decoder = d;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_decoder_destroy(vdp: &Vdp, decoder: VdpDecoder) -> VdpStatus {
    vdp.backend.decoder_destroy(decoder)
}

pub fn vdp_decoder_get_parameters(
    vdp: &Vdp,
    decoder: VdpDecoder,
    profile: &mut VdpDecoderProfile,
    width: &mut u32,
    height: &mut u32,
) -> VdpStatus {
    match vdp.backend.decoder_get_parameters(decoder) {
        Ok((p, w, h)) => {
            *profile = p;
            *width = w;
            *height = h;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_decoder_render(
    vdp: &Vdp,
    decoder: VdpDecoder,
    target: VdpVideoSurface,
    picture_info: &VdpPictureInfo,
    bitstream_buffers: &[VdpBitstreamBuffer],
) -> VdpStatus {
    vdp.backend
        .decoder_render(decoder, target, picture_info, bitstream_buffers)
}

pub fn vdp_video_mixer_query_feature_support(
    vdp: &Vdp,
    device: VdpDevice,
    feature: VdpVideoMixerFeature,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_query_feature_support(device, feature)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_query_parameter_support(
    vdp: &Vdp,
    device: VdpDevice,
    parameter: VdpVideoMixerParameter,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_query_parameter_support(device, parameter)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_query_attribute_support(
    vdp: &Vdp,
    device: VdpDevice,
    attribute: VdpVideoMixerAttribute,
    is_supported: &mut VdpBool,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_query_attribute_support(device, attribute)
    {
        Ok(ok) => {
            *is_supported = ok;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_query_parameter_value_range(
    vdp: &Vdp,
    device: VdpDevice,
    parameter: VdpVideoMixerParameter,
    min_value: &mut VdpMixerValue,
    max_value: &mut VdpMixerValue,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_query_parameter_value_range(device, parameter)
    {
        Ok((min_v, max_v)) => {
            *min_value = min_v;
            *max_value = max_v;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_query_attribute_value_range(
    vdp: &Vdp,
    device: VdpDevice,
    attribute: VdpVideoMixerAttribute,
    min_value: &mut VdpMixerValue,
    max_value: &mut VdpMixerValue,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_query_attribute_value_range(device, attribute)
    {
        Ok((min_v, max_v)) => {
            *min_value = min_v;
            *max_value = max_v;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_create(
    vdp: &Vdp,
    device: VdpDevice,
    features: &[VdpVideoMixerFeature],
    parameters: &[(VdpVideoMixerParameter, VdpMixerValue)],
    mixer: &mut VdpVideoMixer,
) -> VdpStatus {
    match vdp.backend.video_mixer_create(device, features, parameters) {
        Ok(m) => {
            *mixer = m;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_set_feature_enables(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    features: &[VdpVideoMixerFeature],
    enables: &[VdpBool],
) -> VdpStatus {
    vdp.backend
        .video_mixer_set_feature_enables(mixer, features, enables)
}

pub fn vdp_video_mixer_set_attribute_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    attributes: &[(VdpVideoMixerAttribute, VdpMixerValue)],
) -> VdpStatus {
    vdp.backend
        .video_mixer_set_attribute_values(mixer, attributes)
}

pub fn vdp_video_mixer_get_feature_support(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    features: &[VdpVideoMixerFeature],
    values: &mut [VdpBool],
) -> VdpStatus {
    match vdp.backend.video_mixer_get_feature_support(mixer, features) {
        Ok(res) => {
            let n = values.len().min(res.len());
            values[..n].copy_from_slice(&res[..n]);
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_get_feature_enables(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    features: &[VdpVideoMixerFeature],
    values: &mut [VdpBool],
) -> VdpStatus {
    match vdp.backend.video_mixer_get_feature_enables(mixer, features) {
        Ok(res) => {
            let n = values.len().min(res.len());
            values[..n].copy_from_slice(&res[..n]);
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_get_parameter_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    parameters: &[VdpVideoMixerParameter],
    values: &mut Vec<VdpMixerValue>,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_get_parameter_values(mixer, parameters)
    {
        Ok(res) => {
            *values = res;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_get_attribute_values(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    attributes: &[VdpVideoMixerAttribute],
    values: &mut Vec<VdpMixerValue>,
) -> VdpStatus {
    match vdp
        .backend
        .video_mixer_get_attribute_values(mixer, attributes)
    {
        Ok(res) => {
            *values = res;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_video_mixer_destroy(vdp: &Vdp, mixer: VdpVideoMixer) -> VdpStatus {
    vdp.backend.video_mixer_destroy(mixer)
}

#[allow(clippy::too_many_arguments)]
pub fn vdp_video_mixer_render(
    vdp: &Vdp,
    mixer: VdpVideoMixer,
    background_surface: VdpOutputSurface,
    background_source_rect: Option<&VdpRect>,
    current_picture_structure: VdpVideoMixerPictureStructure,
    video_surfaces_past: &[VdpVideoSurface],
    video_surface_current: VdpVideoSurface,
    video_surfaces_future: &[VdpVideoSurface],
    video_source_rect: Option<&VdpRect>,
    destination_surface: VdpOutputSurface,
    destination_rect: Option<&VdpRect>,
    destination_video_rect: Option<&VdpRect>,
    layers: &[VdpLayer],
) -> VdpStatus {
    vdp.backend.video_mixer_render(
        mixer,
        background_surface,
        background_source_rect,
        current_picture_structure,
        video_surfaces_past,
        video_surface_current,
        video_surfaces_future,
        video_source_rect,
        destination_surface,
        destination_rect,
        destination_video_rect,
        layers,
    )
}

pub fn vdp_presentation_queue_target_destroy(
    vdp: &Vdp,
    target: VdpPresentationQueueTarget,
) -> VdpStatus {
    vdp.backend.presentation_queue_target_destroy(target)
}

pub fn vdp_presentation_queue_create(
    vdp: &Vdp,
    device: VdpDevice,
    target: VdpPresentationQueueTarget,
    queue: &mut VdpPresentationQueue,
) -> VdpStatus {
    match vdp.backend.presentation_queue_create(device, target) {
        Ok(q) => {
            *queue = q;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_presentation_queue_destroy(vdp: &Vdp, queue: VdpPresentationQueue) -> VdpStatus {
    vdp.backend.presentation_queue_destroy(queue)
}

pub fn vdp_presentation_queue_set_background_color(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    color: &VdpColor,
) -> VdpStatus {
    vdp.backend
        .presentation_queue_set_background_color(queue, color)
}

pub fn vdp_presentation_queue_get_background_color(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    color: &mut VdpColor,
) -> VdpStatus {
    match vdp.backend.presentation_queue_get_background_color(queue) {
        Ok(c) => {
            *color = c;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_presentation_queue_get_time(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    current_time: &mut VdpTime,
) -> VdpStatus {
    match vdp.backend.presentation_queue_get_time(queue) {
        Ok(t) => {
            *current_time = t;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_presentation_queue_display(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    clip_width: u32,
    clip_height: u32,
    earliest_presentation_time: VdpTime,
) -> VdpStatus {
    vdp.backend.presentation_queue_display(
        queue,
        surface,
        clip_width,
        clip_height,
        earliest_presentation_time,
    )
}

pub fn vdp_presentation_queue_block_until_surface_idle(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    first_presentation_time: &mut VdpTime,
) -> VdpStatus {
    match vdp
        .backend
        .presentation_queue_block_until_surface_idle(queue, surface)
    {
        Ok(t) => {
            *first_presentation_time = t;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_presentation_queue_query_surface_status(
    vdp: &Vdp,
    queue: VdpPresentationQueue,
    surface: VdpOutputSurface,
    status: &mut VdpPresentationQueueStatus,
    first_presentation_time: &mut VdpTime,
) -> VdpStatus {
    match vdp
        .backend
        .presentation_queue_query_surface_status(queue, surface)
    {
        Ok((st, t)) => {
            *status = st;
            *first_presentation_time = t;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

pub fn vdp_preemption_callback_register(
    vdp: &Vdp,
    device: VdpDevice,
    callback: VdpPreemptionCallback,
) -> VdpStatus {
    vdp.backend.preemption_callback_register(device, callback)
}

pub fn vdp_presentation_queue_target_create_x11(
    vdp: &Vdp,
    device: VdpDevice,
    drawable: u32,
    target: &mut VdpPresentationQueueTarget,
) -> VdpStatus {
    match vdp
        .backend
        .presentation_queue_target_create_x11(device, drawable)
    {
        Ok(t) => {
            *target = t;
            VdpStatus::Ok
        }
        Err(e) => e,
    }
}

/// Pure-Rust equivalent of `vdp_create_x11()`.
///
/// In upstream C, `vdp_create_x11()` dynamically opens `libvdpau.so.1` and
/// resolves `vdp_device_create_x11` on X11. Without an active native X11/VDPAU
/// backend, this pure-Rust entry point returns `VdpStatus::NoImplementation`
/// unless constructed via [`vdp_create_with_backend`].
pub fn vdp_create_x11(
    display_name: Option<&str>,
    screen_num: i32,
) -> Result<(Vdp, VdpDevice), VdpStatus> {
    if screen_num < 0 {
        return Err(VdpStatus::InvalidScreen);
    }
    let _ = display_name;
    Err(VdpStatus::NoImplementation)
}

/// Constructs a `Vdp` instance with an explicit `VdpBackend` for a display/screen.
pub fn vdp_create_with_backend(
    backend: Arc<dyn VdpBackend>,
    display_name: Option<String>,
    screen_num: i32,
) -> Result<Vdp, VdpStatus> {
    if screen_num < 0 {
        return Err(VdpStatus::InvalidScreen);
    }
    Ok(Vdp {
        backend,
        display_name,
        screen_num,
    })
}

/// Destroys a VDPAU instance created with `vdp_create_x11()` / `vdp_create_with_backend()`.
pub fn vdp_destroy_x11(vdp: Vdp) {
    drop(vdp);
}

// ---------------------------------------------------------------------------
// VLC specifics (`vlc_vdpau.h` lines 175-319)
// ---------------------------------------------------------------------------

/// Planar YUV 4:2:0 Y:U:V (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YUV 4:2:0 Y:V:U (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Semi-planar 2-plane Y/UV 4:2:0 (`VLC_CODEC_NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Planar YUV 4:2:2 Y:U:V (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// Semi-planar 2-plane Y/UV 4:2:2 (`VLC_CODEC_NV16`).
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
/// Packed YUV 4:2:2 Y:U:Y:V (`VLC_CODEC_YUYV`, FourCC `'Y','U','Y','2'`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
/// Packed YUV 4:2:2 U:Y:V:Y (`VLC_CODEC_UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
/// Planar YUV 4:4:4 Y:U:V (`VLC_CODEC_I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// Semi-planar 2-plane Y/UV 4:4:4 (`VLC_CODEC_NV24`).
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
/// VDPAU opaque video surface chroma (`VLC_CODEC_VDPAU_VIDEO`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");
/// VDPAU opaque output surface chroma (`VLC_CODEC_VDPAU_OUTPUT`).
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = VlcFourcc::from_bytes(*b"VDOR");

/// VDPAU driver/device pair (`struct vlc_vdp_device` / `vdpau_decoder_device_t`).
#[derive(Debug, Clone)]
pub struct VlcVdpDevice {
    /// VDPAU driver instance (`vdp_t *vdp`).
    pub vdp: Arc<Vdp>,
    /// VDPAU device handle (`VdpDevice device`).
    pub device: VdpDevice,
}

/// C aliases matching `struct vlc_vdp_device` and `typedef struct vlc_vdp_device vdpau_decoder_device_t;`.
pub type vlc_vdp_device = VlcVdpDevice;
pub type vdpau_decoder_device_t = VlcVdpDevice;

/// Converts a VLC YUV FourCC to VDPAU chroma type and YCbCr format.
///
/// Direct Rust port of `vlc_fourcc_to_vdp_ycc`.
pub const fn vlc_fourcc_to_vdp_ycc(fourcc: VlcFourcc) -> Option<(VdpChromaType, VdpYCbCrFormat)> {
    match fourcc.0 {
        x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_YV12.0 => {
            Some((VDP_CHROMA_TYPE_420, VDP_YCBCR_FORMAT_YV12))
        }
        x if x == VLC_CODEC_NV12.0 => Some((VDP_CHROMA_TYPE_420, VDP_YCBCR_FORMAT_NV12)),
        x if x == VLC_CODEC_I422.0 => Some((VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_YV12)),
        x if x == VLC_CODEC_NV16.0 => Some((VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_NV12)),
        x if x == VLC_CODEC_YUYV.0 => Some((VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_YUYV)),
        x if x == VLC_CODEC_UYVY.0 => Some((VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_UYVY)),
        x if x == VLC_CODEC_I444.0 => Some((VDP_CHROMA_TYPE_444, VDP_YCBCR_FORMAT_YV12)),
        x if x == VLC_CODEC_NV24.0 => Some((VDP_CHROMA_TYPE_444, VDP_YCBCR_FORMAT_NV12)),
        _ => None,
    }
}

/// C-signature helper matching `bool vlc_fourcc_to_vdp_ycc(vlc_fourcc_t, VdpChromaType *, VdpYCbCrFormat *)`.
pub fn vlc_fourcc_to_vdp_ycc_out(
    fourcc: VlcFourcc,
    chroma_type: &mut VdpChromaType,
    ycc_format: &mut VdpYCbCrFormat,
) -> bool {
    if let Some((ct, fmt)) = vlc_fourcc_to_vdp_ycc(fourcc) {
        *chroma_type = ct;
        *ycc_format = fmt;
        true
    } else {
        false
    }
}

/// Decoder device type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Vdpau,
    Vaapi,
    Dxva2,
    D3d11va,
    Nvdec,
    Videotoolbox,
    Mediacodec,
    MmAl,
}

pub const VLC_DECODER_DEVICE_VDPAU: VlcDecoderDeviceType = VlcDecoderDeviceType::Vdpau;

/// Minimal safe representation of `vlc_decoder_device` for VDPAU helpers.
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<Arc<VlcVdpDevice>>,
}

impl VlcDecoderDevice {
    /// Creates a VDPAU decoder device wrapping `VlcVdpDevice`.
    pub fn new_vdpau(vdp_device: Arc<VlcVdpDevice>) -> Self {
        Self {
            device_type: VlcDecoderDeviceType::Vdpau,
            opaque: Some(vdp_device),
        }
    }

    /// Creates a non-VDPAU decoder device.
    pub fn new_other(device_type: VlcDecoderDeviceType) -> Self {
        Self {
            device_type,
            opaque: None,
        }
    }
}

/// Minimal safe representation of `struct vlc_video_context` for VDPAU helpers.
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    device: Option<Arc<VlcDecoderDevice>>,
}

impl VlcVideoContext {
    /// Creates a video context backed by a decoder device.
    pub fn new(device: Option<Arc<VlcDecoderDevice>>) -> Self {
        Self { device }
    }

    /// Mirrors `vlc_video_context_HoldDevice`.
    pub fn hold_device(&self) -> Option<Arc<VlcDecoderDevice>> {
        self.device.clone()
    }
}

/// Mirrors `GetVDPAUOpaqueDevice(vlc_decoder_device *)`.
pub fn GetVDPAUOpaqueDevice(device: Option<&VlcDecoderDevice>) -> Option<Arc<VlcVdpDevice>> {
    let dev = device?;
    if dev.device_type != VlcDecoderDeviceType::Vdpau {
        return None;
    }
    dev.opaque.clone()
}

/// Mirrors `GetVDPAUOpaqueContext(vlc_video_context *)`.
pub fn GetVDPAUOpaqueContext(vctx: Option<&VlcVideoContext>) -> Option<Arc<VlcVdpDevice>> {
    let device = vctx?.hold_device()?;
    if device.device_type == VlcDecoderDeviceType::Vdpau {
        debug_assert!(device.opaque.is_some());
        GetVDPAUOpaqueDevice(Some(device.as_ref()))
    } else {
        None
    }
}

/// Reference-counted VDPAU video surface wrapper (`vlc_vdp_video_frame_t`).
#[derive(Debug)]
pub struct VlcVdpVideoFrame {
    pub surface: VdpVideoSurface,
    pub refs: AtomicUsize,
}

pub type vlc_vdp_video_frame_t = VlcVdpVideoFrame;

impl VlcVdpVideoFrame {
    /// Allocates a new `VlcVdpVideoFrame` with `refs = 1`.
    pub fn new(surface: VdpVideoSurface) -> Self {
        Self {
            surface,
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the internal reference count and returns the previous value.
    pub fn inc_ref(&self) -> usize {
        self.refs.fetch_add(1, Ordering::Relaxed)
    }

    /// Decrements the internal reference count and returns the previous value.
    pub fn dec_ref(&self) -> usize {
        self.refs.fetch_sub(1, Ordering::AcqRel)
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// Safe picture context metadata (`picture_context_t` equivalent for VDPAU).
#[derive(Debug, Clone)]
pub struct VlcPictureContext {
    pub vctx: Arc<VlcVideoContext>,
}

pub type picture_context_t = VlcPictureContext;

/// VDPAU video field picture context (`vlc_vdp_video_field_t`).
#[derive(Debug)]
pub struct VlcVdpVideoField {
    pub context: VlcPictureContext,
    pub frame: Arc<VlcVdpVideoFrame>,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

pub type vlc_vdp_video_field_t = VlcVdpVideoField;

impl VlcVdpVideoField {
    /// Mirrors `VDPAU_FIELD_FROM_PICCTX` for field references.
    pub fn from_context_ref(field: &VlcVdpVideoField) -> &VlcVdpVideoField {
        field
    }

    /// Performs a shallow copy sharing the underlying `VlcVdpVideoFrame` and
    /// incrementing its reference count (`vlc_vdp_video_copy`).
    pub fn copy_field(&self) -> Self {
        self.frame.inc_ref();
        Self {
            context: self.context.clone(),
            frame: Arc::clone(&self.frame),
            structure: self.structure,
            procamp: self.procamp,
            sharpen: self.sharpen,
        }
    }

    /// Releases this field and destroys the underlying VDPAU video surface if
    /// this was the last field referencing `frame` (`vlc_vdp_video_destroy`).
    pub fn destroy(self) -> VdpStatus {
        let prev = self.frame.dec_ref();
        if prev != 1 {
            return VdpStatus::Ok;
        }
        if let Some(device) = GetVDPAUOpaqueContext(Some(self.context.vctx.as_ref())) {
            vdp_video_surface_destroy(&device.vdp, self.frame.surface)
        } else {
            VdpStatus::InvalidHandle
        }
    }
}

/// Video format subset used by `vlc_vdp_output_pool_create` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

pub type video_format_t = VlcVideoFormat;

/// Minimal picture container (`picture_t`) carrying a VDPAU video field or output surface.
#[derive(Debug)]
pub struct VlcVdpPicture {
    pub format: VlcVideoFormat,
    pub context: Option<VlcVdpVideoField>,
    pub output_surface: Option<VlcVdpOutputSurface>,
}

pub type picture_t = VlcVdpPicture;

impl VlcVdpPicture {
    /// Creates an empty picture with the given format.
    pub fn new(format: VlcVideoFormat) -> Self {
        Self {
            format,
            context: None,
            output_surface: None,
        }
    }
}

/// Wraps a VDPAU video surface into a `VlcVdpVideoField` (`vlc_vdp_video_create`).
///
/// Requires `vctx` to carry a valid `VlcVdpDevice` (`VlcDecoderDeviceType::Vdpau`).
pub fn vlc_vdp_video_create(
    vctx: &Arc<VlcVideoContext>,
    surface: VdpVideoSurface,
) -> Option<VlcVdpVideoField> {
    let _device = GetVDPAUOpaqueContext(Some(vctx.as_ref()))?;
    Some(VlcVdpVideoField {
        context: VlcPictureContext {
            vctx: Arc::clone(vctx),
        },
        frame: Arc::new(VlcVdpVideoFrame::new(surface)),
        structure: VDP_VIDEO_MIXER_PICTURE_STRUCTURE_FRAME,
        procamp: VdpProcamp::default(),
        sharpen: 0.0,
    })
}

/// Attaches a VDPAU video surface as the context of a VLC picture (`vlc_vdp_video_attach`).
pub fn vlc_vdp_video_attach(
    vctx: &Arc<VlcVideoContext>,
    surface: VdpVideoSurface,
    pic: &mut VlcVdpPicture,
) -> VdpStatus {
    if pic.format.chroma != VLC_CODEC_VDPAU_VIDEO || pic.context.is_some() {
        return VdpStatus::InvalidValue;
    }
    let Some(field) = vlc_vdp_video_create(vctx, surface) else {
        return VdpStatus::Resources;
    };
    pic.context = Some(field);
    VdpStatus::Ok
}

/// Destroys a VDPAU video field context (`vlc_vdp_video_destroy`).
pub fn vlc_vdp_video_destroy(field: VlcVdpVideoField) -> VdpStatus {
    field.destroy()
}

/// Performs a shallow copy of a VDPAU video surface context (`vlc_vdp_video_copy`).
pub fn vlc_vdp_video_copy(fold: &VlcVdpVideoField) -> VlcVdpVideoField {
    fold.copy_field()
}

/// VDPAU output surface attachment (`vlc_vdp_output_surface_t`).
#[derive(Debug)]
pub struct VlcVdpOutputSurface {
    pub surface: VdpOutputSurface,
    pub vctx: Arc<VlcVideoContext>,
    pub gl_nv_surface: isize,
}

pub type vlc_vdp_output_surface_t = VlcVdpOutputSurface;

impl Drop for VlcVdpOutputSurface {
    fn drop(&mut self) {
        if let Some(device) = GetVDPAUOpaqueContext(Some(self.vctx.as_ref())) {
            let _ = vdp_output_surface_destroy(&device.vdp, self.surface);
        }
    }
}

/// Picture pool holding pre-allocated VDPAU output surface pictures (`struct picture_pool_t`).
#[derive(Debug)]
pub struct VlcPicturePool {
    pictures: Mutex<Vec<VlcVdpPicture>>,
    total: usize,
}

pub type picture_pool_t = VlcPicturePool;

impl VlcPicturePool {
    /// Returns the total capacity of the pool.
    pub fn total_count(&self) -> usize {
        self.total
    }

    /// Returns the number of currently available pictures in the pool.
    pub fn available_count(&self) -> usize {
        self.pictures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Acquires a picture from the pool, or `None` if exhausted.
    pub fn get(&self) -> Option<VlcVdpPicture> {
        self.pictures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop()
    }

    /// Returns a picture back to the pool.
    pub fn release(&self, pic: VlcVdpPicture) {
        self.pictures
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(pic);
    }
}

/// Allocates a pool of `VdpOutputSurface`-backed pictures (`vlc_vdp_output_pool_create`).
pub fn vlc_vdp_output_pool_create(
    vctx: &Arc<VlcVideoContext>,
    rgb_fmt: VdpRGBAFormat,
    fmt: &VlcVideoFormat,
    requested_count: u32,
) -> Option<VlcPicturePool> {
    let device = GetVDPAUOpaqueContext(Some(vctx.as_ref()))?;
    if requested_count == 0 {
        return None;
    }

    let mut pics = Vec::with_capacity(requested_count as usize);
    for _ in 0..requested_count {
        let mut surface: VdpOutputSurface = VDP_INVALID_HANDLE;
        let err = vdp_output_surface_create(
            &device.vdp,
            device.device,
            rgb_fmt,
            fmt.visible_width,
            fmt.visible_height,
            &mut surface,
        );
        if err != VdpStatus::Ok {
            break;
        }
        let mut pic = VlcVdpPicture::new(*fmt);
        pic.output_surface = Some(VlcVdpOutputSurface {
            surface,
            vctx: Arc::clone(vctx),
            gl_nv_surface: 0,
        });
        pics.push(pic);
    }

    if pics.is_empty() {
        return None;
    }

    let total = pics.len();
    Some(VlcPicturePool {
        pictures: Mutex::new(pics),
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    struct TestBackend {
        next_surface: AtomicU32,
        destroyed_video_surfaces: Mutex<Vec<VdpVideoSurface>>,
        destroyed_output_surfaces: Mutex<Vec<VdpOutputSurface>>,
    }

    impl TestBackend {
        fn new() -> Self {
            Self {
                next_surface: AtomicU32::new(100),
                destroyed_video_surfaces: Mutex::new(Vec::new()),
                destroyed_output_surfaces: Mutex::new(Vec::new()),
            }
        }
    }

    impl VdpBackend for TestBackend {
        fn get_api_version(&self) -> Result<u32, VdpStatus> {
            Ok(1)
        }

        fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus {
            self.destroyed_video_surfaces
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(surface);
            VdpStatus::Ok
        }

        fn output_surface_create(
            &self,
            _device: VdpDevice,
            _format: VdpRGBAFormat,
            width: u32,
            height: u32,
        ) -> Result<VdpOutputSurface, VdpStatus> {
            if width == 0 || height == 0 {
                return Err(VdpStatus::InvalidSize);
            }
            Ok(self.next_surface.fetch_add(1, Ordering::Relaxed))
        }

        fn output_surface_destroy(&self, surface: VdpOutputSurface) -> VdpStatus {
            self.destroyed_output_surfaces
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(surface);
            VdpStatus::Ok
        }
    }

    #[test]
    fn fourcc_to_vdp_ycc_mapping() {
        let expected = [
            (VLC_CODEC_I420, VDP_CHROMA_TYPE_420, VDP_YCBCR_FORMAT_YV12),
            (VLC_CODEC_YV12, VDP_CHROMA_TYPE_420, VDP_YCBCR_FORMAT_YV12),
            (VLC_CODEC_NV12, VDP_CHROMA_TYPE_420, VDP_YCBCR_FORMAT_NV12),
            (VLC_CODEC_I422, VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_YV12),
            (VLC_CODEC_NV16, VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_NV12),
            (VLC_CODEC_YUYV, VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_YUYV),
            (VLC_CODEC_UYVY, VDP_CHROMA_TYPE_422, VDP_YCBCR_FORMAT_UYVY),
            (VLC_CODEC_I444, VDP_CHROMA_TYPE_444, VDP_YCBCR_FORMAT_YV12),
            (VLC_CODEC_NV24, VDP_CHROMA_TYPE_444, VDP_YCBCR_FORMAT_NV12),
        ];
        for (fourcc, ct, fmt) in expected {
            assert_eq!(vlc_fourcc_to_vdp_ycc(fourcc), Some((ct, fmt)));
            let mut out_ct = VDP_CHROMA_TYPE_420;
            let mut out_fmt = VDP_YCBCR_FORMAT_NV12;
            assert!(vlc_fourcc_to_vdp_ycc_out(fourcc, &mut out_ct, &mut out_fmt));
            assert_eq!((out_ct, out_fmt), (ct, fmt));
        }

        let unsupported = VlcFourcc::from_bytes(*b"RGBA");
        assert_eq!(vlc_fourcc_to_vdp_ycc(unsupported), None);
    }

    #[test]
    fn null_backend_and_error_strings() {
        let vdp = Vdp::null();
        assert_eq!(vdp_get_error_string(&vdp, VdpStatus::Ok), "No error");
        assert_eq!(
            vdp_get_error_string(&vdp, VdpStatus::InvalidHandle),
            "Unknown error"
        );
        let mut ver = 0;
        assert_eq!(
            vdp_get_api_version(&vdp, &mut ver),
            VdpStatus::NoImplementation
        );
        assert!(vdp_create_x11(None, -1).is_err());
    }

    #[test]
    fn csc_matrix_bt601_and_bt709_defaults() {
        let m601 = generate_csc_matrix(None, VdpColorStandard::IturBt601).unwrap();
        let m709 = generate_csc_matrix(None, VdpColorStandard::IturBt709).unwrap();

        // Studio Y gain is 255/219 ~= 1.164384
        assert!((m601[0][0] - (255.0 / 219.0)).abs() < 1e-5);
        assert!((m709[0][0] - (255.0 / 219.0)).abs() < 1e-5);
        // R from Cb is 0 when hue == 0
        assert!(m601[0][1].abs() < 1e-6);
        // B from Cr is 0 when hue == 0
        assert!(m709[2][2].abs() < 1e-6);
        // BT.709 R_Cr coefficient (255/224 * 2 * (1 - 0.2126) ~= 1.79274)
        assert!((m709[0][2] - ((255.0 / 224.0) * 2.0 * (1.0 - 0.2126))).abs() < 1e-4);

        let bad_pc = VdpProcamp {
            struct_version: 99,
            ..VdpProcamp::default()
        };
        assert_eq!(
            generate_csc_matrix(Some(&bad_pc), VdpColorStandard::IturBt601),
            Err(VdpStatus::InvalidStructVersion)
        );
    }

    #[test]
    fn video_field_refcount_copy_and_destroy() {
        let backend = Arc::new(TestBackend::new());
        let vdp = Arc::new(Vdp::new(backend.clone()));
        let vdp_dev = Arc::new(VlcVdpDevice { vdp, device: 1 });
        let dec_dev = Arc::new(VlcDecoderDevice::new_vdpau(vdp_dev));
        let vctx = Arc::new(VlcVideoContext::new(Some(dec_dev.clone())));

        assert!(GetVDPAUOpaqueDevice(Some(dec_dev.as_ref())).is_some());
        assert!(GetVDPAUOpaqueContext(Some(vctx.as_ref())).is_some());

        let other_dev = VlcDecoderDevice::new_other(VlcDecoderDeviceType::Vaapi);
        assert!(GetVDPAUOpaqueDevice(Some(&other_dev)).is_none());

        let mut pic = VlcVdpPicture::new(VlcVideoFormat {
            chroma: VLC_CODEC_VDPAU_VIDEO,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
        });
        assert_eq!(vlc_vdp_video_attach(&vctx, 42, &mut pic), VdpStatus::Ok);
        let field = pic.context.take().unwrap();
        assert_eq!(field.frame.ref_count(), 1);

        let field2 = vlc_vdp_video_copy(&field);
        assert_eq!(field.frame.ref_count(), 2);

        // Destroying first field decrements refcount without destroying surface.
        assert_eq!(vlc_vdp_video_destroy(field), VdpStatus::Ok);
        assert_eq!(field2.frame.ref_count(), 1);
        assert!(
            backend
                .destroyed_video_surfaces
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_empty()
        );

        // Destroying second field destroys surface 42.
        assert_eq!(vlc_vdp_video_destroy(field2), VdpStatus::Ok);
        assert_eq!(
            *backend
                .destroyed_video_surfaces
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            vec![42]
        );
    }

    #[test]
    fn output_pool_create_and_drop() {
        let backend = Arc::new(TestBackend::new());
        let vdp = Arc::new(Vdp::new(backend.clone()));
        let vdp_dev = Arc::new(VlcVdpDevice { vdp, device: 7 });
        let dec_dev = Arc::new(VlcDecoderDevice::new_vdpau(vdp_dev));
        let vctx = Arc::new(VlcVideoContext::new(Some(dec_dev)));

        let fmt = VlcVideoFormat {
            chroma: VLC_CODEC_VDPAU_OUTPUT,
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
        };
        let pool = vlc_vdp_output_pool_create(&vctx, VdpRGBAFormat::B8g8r8a8, &fmt, 3).unwrap();
        assert_eq!(pool.total_count(), 3);
        assert_eq!(pool.available_count(), 3);

        let p = pool.get().unwrap();
        assert_eq!(pool.available_count(), 2);
        pool.release(p);
        assert_eq!(pool.available_count(), 3);

        drop(pool);
        assert_eq!(
            backend
                .destroyed_output_surfaces
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .len(),
            3
        );
    }
}
