//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/chroma.c`
//! ("VLC picture import into VDPAU").
//!
//! Upstream provenance:
//! - Source file: `modules/hw/vdpau/chroma.c` (and associated definitions from
//!   `modules/hw/vdpau/vlc_vdpau.h` / `include/vlc_fourcc.h`)
//! - Copyright (C) 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::f32::consts::PI;

use crate::prelude::*;

/// Picture history depth before the current field, as recommended by VDPAU.
pub const MAX_PAST: usize = 2;
/// Picture history depth after the current field, as recommended by VDPAU.
pub const MAX_FUTURE: usize = 1;
/// Total number of slots in the mixer picture history ring.
pub const HISTORY_LEN: usize = MAX_PAST + 1 + MAX_FUTURE;
/// Number of pre-allocated output surfaces in the mixer output pool.
pub const OUTPUT_POOL_SIZE: usize = 3;
/// Sentinel invalid VDPAU handle (`VDP_INVALID_HANDLE`).
pub const VDP_INVALID_HANDLE: u32 = u32::MAX;

/// VDPAU video surface YCbCr chroma (`VLC_CODEC_VDPAU_VIDEO`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");
/// VDPAU output surface RGBA (`VLC_CODEC_VDPAU_OUTPUT`).
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = VlcFourcc::from_bytes(*b"VDOR");

/// Planar YUV 4:2:0 Y:U:V (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YUV 4:2:0 Y:V:U (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Semi-planar Y/UV 4:2:0 (`VLC_CODEC_NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Planar YUV 4:2:2 Y:U:V (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// Semi-planar Y/UV 4:2:2 (`VLC_CODEC_NV16`).
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
/// Packed YUV 4:2:2 Y:U:Y:V (`VLC_CODEC_YUYV`).
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
/// Packed YUV 4:2:2 U:Y:V:Y (`VLC_CODEC_UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
/// Planar YUV 4:4:4 Y:U:V (`VLC_CODEC_I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// Semi-planar Y/UV 4:4:4 (`VLC_CODEC_NV24`).
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");

/// Opaque VDPAU video surface handle (`VdpVideoSurface`).
pub type VdpVideoSurface = u32;
/// Opaque VDPAU output surface handle (`VdpOutputSurface`).
pub type VdpOutputSurface = u32;
/// Opaque VDPAU video mixer handle (`VdpVideoMixer`).
pub type VdpVideoMixer = u32;

/// VDPAU status codes (`VdpStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpStatus {
    Ok,
    NoImplementation,
    InvalidHandle,
    InvalidPointer,
    InvalidChromaType,
    InvalidYCbCrFormat,
    InvalidRgbaFormat,
    InvalidColorStandard,
    InvalidVideoMixerFeature,
    InvalidVideoMixerParameter,
    InvalidVideoMixerAttribute,
    InvalidVideoMixerPictureStructure,
    InvalidFuncId,
    InvalidSize,
    InvalidValue,
    Resources,
    DisplayPreempted,
    Error,
}

impl VdpStatus {
    /// Human-readable error string mirroring `vdp_get_error_string`.
    pub const fn error_string(self) -> &'static str {
        match self {
            Self::Ok => "The operation completed successfully.",
            Self::NoImplementation => "No backend implementation could be loaded.",
            Self::InvalidHandle => "An invalid handle value was provided.",
            Self::InvalidPointer => "An invalid pointer was provided.",
            Self::InvalidChromaType => "An invalid chroma type was provided.",
            Self::InvalidYCbCrFormat => "An invalid YCbCr format was provided.",
            Self::InvalidRgbaFormat => "An invalid RGBA format was provided.",
            Self::InvalidColorStandard => "An invalid color standard was provided.",
            Self::InvalidVideoMixerFeature => "An invalid VdpVideoMixerFeature was provided.",
            Self::InvalidVideoMixerParameter => "An invalid VdpVideoMixerParameter was provided.",
            Self::InvalidVideoMixerAttribute => "An invalid VdpVideoMixerAttribute was provided.",
            Self::InvalidVideoMixerPictureStructure => {
                "An invalid VdpVideoMixerPictureStructure was provided."
            }
            Self::InvalidFuncId => "An invalid VdpFuncId was provided.",
            Self::InvalidSize => "An invalid surface size was provided.",
            Self::InvalidValue => "An invalid attribute value was provided.",
            Self::Resources => "Insufficient resources to complete the operation.",
            Self::DisplayPreempted => "The display was preempted.",
            Self::Error => "A catch-all error occurred.",
        }
    }
}

/// VDPAU video surface chroma subsampling type (`VdpChromaType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpChromaType {
    Chroma420 = 0,
    Chroma422 = 1,
    Chroma444 = 2,
}

/// VDPAU YCbCr pixel layout (`VdpYCbCrFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpYCbCrFormat {
    Nv12 = 0,
    Yv12 = 1,
    Uyvy = 2,
    Yuyv = 3,
    Y8U8V8A8 = 4,
    V8U8Y8A8 = 5,
}

/// VDPAU RGBA output surface pixel format (`VdpRGBAFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpRgbaFormat {
    B8G8R8A8 = 0,
    R8G8B8A8 = 1,
    R10G10B10A2 = 2,
    B10G10R10A2 = 3,
    A8 = 4,
}

/// Preferred RGBA output formats checked in order by `OutputCheckFormat`.
pub const SUPPORTED_OUTPUT_RGBA_FORMATS: [VdpRgbaFormat; 4] = [
    VdpRgbaFormat::R10G10B10A2,
    VdpRgbaFormat::B10G10R10A2,
    VdpRgbaFormat::B8G8R8A8,
    VdpRgbaFormat::R8G8B8A8,
];

/// VDPAU color space standard (`VdpColorStandard`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpColorStandard {
    ItuBt601 = 0,
    ItuBt709 = 1,
    Smpte240M = 2,
}

/// VDPAU picture field structure (`VdpVideoMixerPictureStructure`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VdpVideoMixerPictureStructure {
    TopField = 0,
    BottomField = 1,
    #[default]
    Frame = 2,
}

/// Output surface rotation flags (`VdpOutputSurfaceRenderRotate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VdpOutputSurfaceRenderRotate {
    #[default]
    Rotate0 = 0,
    Rotate90 = 1,
    Rotate180 = 2,
    Rotate270 = 3,
}

/// VDPAU video mixer features (`VdpVideoMixerFeature`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VdpVideoMixerFeature {
    DeinterlaceTemporal = 0,
    DeinterlaceTemporalSpatial = 1,
    InverseTelecine = 2,
    NoiseReduction = 3,
    Sharpness = 4,
    LumaKey = 5,
    HighQualityScalingL1 = 11,
    HighQualityScalingL2 = 12,
    HighQualityScalingL3 = 13,
    HighQualityScalingL4 = 14,
    HighQualityScalingL5 = 15,
    HighQualityScalingL6 = 16,
    HighQualityScalingL7 = 17,
    HighQualityScalingL8 = 18,
    HighQualityScalingL9 = 19,
}

impl VdpVideoMixerFeature {
    /// Returns the high-quality scaling feature for level `1..=9`, if valid.
    pub const fn high_quality_scaling(level: u32) -> Option<Self> {
        match level {
            1 => Some(Self::HighQualityScalingL1),
            2 => Some(Self::HighQualityScalingL2),
            3 => Some(Self::HighQualityScalingL3),
            4 => Some(Self::HighQualityScalingL4),
            5 => Some(Self::HighQualityScalingL5),
            6 => Some(Self::HighQualityScalingL6),
            7 => Some(Self::HighQualityScalingL7),
            8 => Some(Self::HighQualityScalingL8),
            9 => Some(Self::HighQualityScalingL9),
            _ => None,
        }
    }
}

/// Deinterlace algorithm option selection matching `algo_values` / `algo_names`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpDeinterlaceAlgo {
    /// Bob deinterlacing (`-1`, no mixer temporal/spatial feature).
    Bob,
    /// Temporal deinterlacing (`VDP_VIDEO_MIXER_FEATURE_DEINTERLACE_TEMPORAL`).
    Temporal,
    /// Temporal-spatial deinterlacing (`VDP_VIDEO_MIXER_FEATURE_DEINTERLACE_TEMPORAL_SPATIAL`).
    TemporalSpatial,
}

impl Default for VdpDeinterlaceAlgo {
    fn default() -> Self {
        Self::TemporalSpatial
    }
}

impl VdpDeinterlaceAlgo {
    /// Converts from the VLC integer option value (`-1`, `0`, `1`).
    pub const fn from_vlc_int(value: i32) -> Self {
        if value == VdpVideoMixerFeature::DeinterlaceTemporalSpatial as i32 {
            Self::TemporalSpatial
        } else if value == VdpVideoMixerFeature::DeinterlaceTemporal as i32 {
            Self::Temporal
        } else {
            Self::Bob
        }
    }

    /// Converts to the VLC integer option value.
    pub const fn to_vlc_int(self) -> i32 {
        match self {
            Self::Bob => -1,
            Self::Temporal => VdpVideoMixerFeature::DeinterlaceTemporal as i32,
            Self::TemporalSpatial => VdpVideoMixerFeature::DeinterlaceTemporalSpatial as i32,
        }
    }

    /// Returns the corresponding VDPAU mixer feature, or `None` for Bob.
    pub const fn as_feature(self) -> Option<VdpVideoMixerFeature> {
        match self {
            Self::Bob => None,
            Self::Temporal => Some(VdpVideoMixerFeature::DeinterlaceTemporal),
            Self::TemporalSpatial => Some(VdpVideoMixerFeature::DeinterlaceTemporalSpatial),
        }
    }
}

/// Integer list values for `"vdpau-deinterlace"`.
pub const ALGO_VALUES: [i32; 3] = [
    -1,
    VdpVideoMixerFeature::DeinterlaceTemporal as i32,
    VdpVideoMixerFeature::DeinterlaceTemporalSpatial as i32,
];

/// Integer list display names for `"vdpau-deinterlace"`.
pub const ALGO_NAMES: [&str; 3] = ["Bob", "Temporal", "Temporal-spatial"];

/// VDPAU procamp color adjustment parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// 3x4 color-space conversion matrix (`VdpCSCMatrix`).
pub type VdpCscMatrix = [[f32; 4]; 3];

/// VDPAU mixer attribute assignment (`VdpVideoMixerAttribute` + value).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum VdpMixerAttrValue {
    CscMatrix(VdpCscMatrix),
    NoiseReductionLevel(f32),
    SharpnessLevel(f32),
    SkipChromaDeinterlace(bool),
}

/// VDPAU rectangle (`VdpRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VdpRect {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
    Srgb,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

impl VideoOrientation {
    /// Mirrors `ORIENT_IS_SWAP(orient)`.
    pub const fn is_swap(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::RightTop | Self::LeftBottom | Self::RightBottom
        )
    }
}

/// Video format description (`video_format_t` subset needed by VDPAU chroma).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub space: VideoColorSpace,
    pub orientation: VideoOrientation,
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
            sar: VlcRational::new(1, 1),
            space: VideoColorSpace::Undef,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Video field context attached to `VLC_CODEC_VDPAU_VIDEO` pictures (`vlc_vdp_video_field_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpVideoFieldContext {
    pub surface: VdpVideoSurface,
    pub chroma_type: VdpChromaType,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

impl Default for VdpVideoFieldContext {
    fn default() -> Self {
        Self {
            surface: VDP_INVALID_HANDLE,
            chroma_type: VdpChromaType::Chroma420,
            structure: VdpVideoMixerPictureStructure::Frame,
            procamp: VdpProcamp::default(),
            sharpen: 0.0,
        }
    }
}

/// Output surface context attached to `VLC_CODEC_VDPAU_OUTPUT` pictures (`vlc_vdp_output_surface_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VdpOutputSurfaceContext {
    pub surface: VdpOutputSurface,
    pub format: VdpRgbaFormat,
    pub width: u32,
    pub height: u32,
}

/// Picture plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: u32,
}

/// Pure-Rust representation of `picture_t` for VDPAU import/export filters.
#[derive(Debug, Clone, PartialEq)]
pub struct VdpPicture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub planes: Vec<PicturePlane>,
    pub video_field: Option<VdpVideoFieldContext>,
    pub output_surface: Option<VdpOutputSurfaceContext>,
}

impl VdpPicture {
    /// Creates a blank picture with the given format.
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            planes: Vec::new(),
            video_field: None,
            output_surface: None,
        }
    }

    /// Creates a VDPAU video surface picture with attached `VdpVideoFieldContext`.
    pub fn with_video_field(format: VideoFormat, field: VdpVideoFieldContext) -> Self {
        let mut pic = Self::new(format);
        pic.video_field = Some(field);
        pic
    }

    /// Copies presentation metadata (`picture_CopyProperties` subset).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.force = src.force;
        self.still = src.still;
    }
}

/// Converts a VLC YUV FourCC to VDPAU chroma type and YCbCr format (`vlc_fourcc_to_vdp_ycc`).
pub const fn vlc_fourcc_to_vdp_ycc(fourcc: VlcFourcc) -> Option<(VdpChromaType, VdpYCbCrFormat)> {
    if fourcc.0 == VLC_CODEC_I420.0 || fourcc.0 == VLC_CODEC_YV12.0 {
        Some((VdpChromaType::Chroma420, VdpYCbCrFormat::Yv12))
    } else if fourcc.0 == VLC_CODEC_NV12.0 {
        Some((VdpChromaType::Chroma420, VdpYCbCrFormat::Nv12))
    } else if fourcc.0 == VLC_CODEC_I422.0 {
        Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Yv12))
    } else if fourcc.0 == VLC_CODEC_NV16.0 {
        Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Nv12))
    } else if fourcc.0 == VLC_CODEC_YUYV.0 {
        Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Yuyv))
    } else if fourcc.0 == VLC_CODEC_UYVY.0 {
        Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Uyvy))
    } else if fourcc.0 == VLC_CODEC_I444.0 {
        Some((VdpChromaType::Chroma444, VdpYCbCrFormat::Yv12))
    } else if fourcc.0 == VLC_CODEC_NV24.0 {
        Some((VdpChromaType::Chroma444, VdpYCbCrFormat::Nv12))
    } else {
        None
    }
}

/// Generates an ITU-R BT.601 / BT.709 / SMPTE-240M CSC matrix with procamp adjustments.
pub fn generate_vdp_csc_matrix(
    procamp: Option<&VdpProcamp>,
    std: VdpColorStandard,
) -> VdpCscMatrix {
    let p = procamp.copied().unwrap_or_default();
    let (kr, kb) = match std {
        VdpColorStandard::ItuBt601 => (0.299_f32, 0.114_f32),
        VdpColorStandard::ItuBt709 => (0.2126_f32, 0.0722_f32),
        VdpColorStandard::Smpte240M => (0.212_f32, 0.087_f32),
    };
    let kg = 1.0 - kr - kb;

    // Limited-range YCbCr -> full-range RGB base coefficients.
    let y_scale = 255.0 / 219.0;
    let c_scale = 255.0 / 224.0;
    let u_to_b = 2.0 * (1.0 - kb) * c_scale;
    let u_to_g = -2.0 * kb * (1.0 - kb) / kg * c_scale;
    let v_to_g = -2.0 * kr * (1.0 - kr) / kg * c_scale;
    let v_to_r = 2.0 * (1.0 - kr) * c_scale;

    let angle = p.hue * PI;
    let cos_h = angle.cos();
    let sin_h = angle.sin();
    let c = p.contrast;
    let s = p.saturation * c;

    let y_c = y_scale * c;
    let r_u = s * (-v_to_r * sin_h);
    let r_v = s * (v_to_r * cos_h);
    let g_u = s * (u_to_g * cos_h - v_to_g * sin_h);
    let g_v = s * (u_to_g * sin_h + v_to_g * cos_h);
    let b_u = s * (u_to_b * cos_h);
    let b_v = s * (u_to_b * sin_h);

    let y_off = -16.0 / 255.0;
    let c_off = -128.0 / 255.0;

    let r_off = p.brightness + y_c * y_off + (r_u + r_v) * c_off;
    let g_off = p.brightness + y_c * y_off + (g_u + g_v) * c_off;
    let b_off = p.brightness + y_c * y_off + (b_u + b_v) * c_off;

    [
        [y_c, r_u, r_v, r_off],
        [y_c, g_u, g_v, g_off],
        [y_c, b_u, b_v, b_off],
    ]
}

/// Parameters for a single `vdp_video_mixer_render` invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct VdpMixerRenderParams {
    pub mixer: VdpVideoMixer,
    pub structure: VdpVideoMixerPictureStructure,
    pub past: [VdpVideoSurface; MAX_PAST],
    pub current: VdpVideoSurface,
    pub future: [VdpVideoSurface; MAX_FUTURE],
    pub src_rect: VdpRect,
    pub output: VdpOutputSurface,
    pub dst_rect: VdpRect,
}

/// Trait abstracting VDPAU device/mixer/surface calls used by `chroma.c`.
pub trait VdpauBackend {
    fn generate_csc_matrix(
        &self,
        procamp: Option<&VdpProcamp>,
        std: VdpColorStandard,
    ) -> Result<VdpCscMatrix, VdpStatus>;

    fn video_mixer_query_feature_support(
        &self,
        feature: VdpVideoMixerFeature,
    ) -> Result<bool, VdpStatus>;

    fn video_mixer_create(
        &mut self,
        features: &[VdpVideoMixerFeature],
        width: u32,
        height: u32,
        chroma: VdpChromaType,
    ) -> Result<VdpVideoMixer, VdpStatus>;

    fn video_mixer_destroy(&mut self, mixer: VdpVideoMixer) -> Result<(), VdpStatus>;

    fn video_mixer_set_feature_enables(
        &mut self,
        mixer: VdpVideoMixer,
        features: &[(VdpVideoMixerFeature, bool)],
    ) -> Result<(), VdpStatus>;

    fn video_mixer_set_attribute_values(
        &mut self,
        mixer: VdpVideoMixer,
        attrs: &[VdpMixerAttrValue],
    ) -> Result<(), VdpStatus>;

    fn video_mixer_render(&mut self, params: &VdpMixerRenderParams) -> Result<(), VdpStatus>;

    fn output_surface_query_capabilities(
        &self,
        format: VdpRgbaFormat,
    ) -> Result<(bool, u32, u32), VdpStatus>;

    fn output_surface_get_parameters(
        &self,
        surface: VdpOutputSurface,
    ) -> Result<(VdpRgbaFormat, u32, u32), VdpStatus>;

    fn output_surface_create(
        &mut self,
        format: VdpRgbaFormat,
        width: u32,
        height: u32,
    ) -> Result<VdpOutputSurface, VdpStatus>;

    fn output_surface_destroy(&mut self, surface: VdpOutputSurface) -> Result<(), VdpStatus>;

    fn output_surface_render_output_surface(
        &mut self,
        dst: VdpOutputSurface,
        src: VdpOutputSurface,
        rotate: VdpOutputSurfaceRenderRotate,
    ) -> Result<(), VdpStatus>;

    fn video_surface_get_bits_y_cb_cr(
        &self,
        surface: VdpVideoSurface,
        format: VdpYCbCrFormat,
        planes: &mut [&mut [u8]],
        pitches: &[u32],
    ) -> Result<(), VdpStatus>;
}

/// Configuration options declared by `vlc_module_begin()` in `chroma.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct VdpauMixerConfig {
    /// `"vdpau-deinterlace"` (default: `TemporalSpatial`).
    pub deinterlace: VdpDeinterlaceAlgo,
    /// `"vdpau-ivtc"` (default: `false`).
    pub ivtc: bool,
    /// `"vdpau-chroma-skip"` (default: `false`).
    pub chroma_skip: bool,
    /// `"vdpau-noise-reduction"` in `[0.0, 1.0]` (default: `0.0`).
    pub noise_reduction: f32,
    /// `"vdpau-scaling"` in `0..=9` (default: `0`).
    pub scaling: u32,
}

impl Default for VdpauMixerConfig {
    fn default() -> Self {
        Self {
            deinterlace: VdpDeinterlaceAlgo::TemporalSpatial,
            ivtc: false,
            chroma_skip: false,
            noise_reduction: 0.0,
            scaling: 0,
        }
    }
}

impl VdpauMixerConfig {
    /// Normalizes option bounds to the module's declared parameter ranges.
    pub fn clamped(&self) -> Self {
        Self {
            deinterlace: self.deinterlace,
            ivtc: self.ivtc,
            chroma_skip: self.chroma_skip,
            noise_reduction: self.noise_reduction.clamp(0.0, 1.0),
            scaling: self.scaling.min(9),
        }
    }
}

/// VDPAU video-to-output mixer filter (`vlc_vdp_mixer_t` + `OutputOpen`/`Render`/`Flush`/`OutputClose`).
pub struct VlcVdpMixer<B: VdpauBackend> {
    backend: B,
    mixer: VdpVideoMixer,
    pool: Vec<VdpOutputSurfaceContext>,
    pool_cursor: usize,
    history: [Option<VdpPicture>; HISTORY_LEN],
    procamp: VdpProcamp,
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    diagnostics: Vec<String>,
}

impl<B: VdpauBackend> VlcVdpMixer<B> {
    /// Queries supported output surface RGBA formats (`OutputCheckFormat`).
    pub fn check_output_format(backend: &B, fmt: &VideoFormat) -> VlcResult<VdpRgbaFormat> {
        for &rgb_fmt in &SUPPORTED_OUTPUT_RGBA_FORMATS {
            match backend.output_surface_query_capabilities(rgb_fmt) {
                Ok((ok, max_w, max_h)) => {
                    if ok && max_w >= fmt.width && max_h >= fmt.height {
                        return Ok(rgb_fmt);
                    }
                }
                Err(_) => continue,
            }
        }
        Err(VlcError::Generic(
            "no supported output surface format".to_owned(),
        ))
    }

    /// Initializes the VDPAU output converter (`OutputOpen`).
    pub fn open(
        mut backend: B,
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        chroma: VdpChromaType,
        config: VdpauMixerConfig,
    ) -> VlcResult<Self> {
        if fmt_in.chroma != VLC_CODEC_VDPAU_VIDEO || fmt_out.chroma != VLC_CODEC_VDPAU_OUTPUT {
            return Err(VlcError::Unsupported(
                "unsupported chroma pair for VDPAU output converter".to_owned(),
            ));
        }

        if fmt_out.orientation != VideoOrientation::TopLeft
            && fmt_in.orientation != fmt_out.orientation
        {
            return Err(VlcError::InvalidArg(
                "output orientation must be TopLeft or match input orientation".to_owned(),
            ));
        }

        let rgb_fmt = Self::check_output_format(&backend, &fmt_out)?;

        let mut pool = Vec::with_capacity(OUTPUT_POOL_SIZE);
        for _ in 0..OUTPUT_POOL_SIZE {
            match backend.output_surface_create(rgb_fmt, fmt_out.width, fmt_out.height) {
                Ok(surface) => pool.push(VdpOutputSurfaceContext {
                    surface,
                    format: rgb_fmt,
                    width: fmt_out.width,
                    height: fmt_out.height,
                }),
                Err(err) => {
                    for s in pool {
                        let _ = backend.output_surface_destroy(s.surface);
                    }
                    return Err(VlcError::Generic(format!(
                        "output surface pool creation failed: {}",
                        err.error_string()
                    )));
                }
            }
        }

        let mut diagnostics = Vec::new();
        let mut procamp = VdpProcamp::default();
        let mixer = Self::create_mixer(
            &mut backend,
            &fmt_in,
            chroma,
            &config.clamped(),
            &mut procamp,
            &mut diagnostics,
        );

        let mixer = match mixer {
            Ok(handle) if handle != VDP_INVALID_HANDLE => handle,
            Ok(_) => {
                for s in pool {
                    let _ = backend.output_surface_destroy(s.surface);
                }
                return Err(VlcError::Generic(
                    "video mixer creation returned invalid handle".to_owned(),
                ));
            }
            Err(err) => {
                for s in pool {
                    let _ = backend.output_surface_destroy(s.surface);
                }
                return Err(err);
            }
        };

        Ok(Self {
            backend,
            mixer,
            pool,
            pool_cursor: 0,
            history: [None, None, None, None],
            procamp,
            fmt_in,
            fmt_out,
            diagnostics,
        })
    }

    /// Initializes the colour space conversion matrix (`MixerSetupColors`).
    fn setup_colors_with(
        backend: &B,
        fmt_in: &VideoFormat,
        procamp_in: Option<&VdpProcamp>,
        procamp_state: &mut VdpProcamp,
        diagnostics: &mut Vec<String>,
    ) -> Result<VdpCscMatrix, VdpStatus> {
        let std = match fmt_in.space {
            VideoColorSpace::Bt601 => VdpColorStandard::ItuBt601,
            VideoColorSpace::Bt709 => VdpColorStandard::ItuBt709,
            _ => {
                if fmt_in.height >= 720 {
                    VdpColorStandard::ItuBt709
                } else {
                    VdpColorStandard::ItuBt601
                }
            }
        };

        let csc = match backend.generate_csc_matrix(procamp_in, std) {
            Ok(m) => m,
            Err(err) => {
                diagnostics.push(format!(
                    "video color space matrix failure: {}",
                    err.error_string()
                ));
                return Err(err);
            }
        };

        *procamp_state = procamp_in.copied().unwrap_or_default();
        Ok(csc)
    }

    /// Creates and configures the VDPAU video mixer (`MixerCreate`).
    fn create_mixer(
        backend: &mut B,
        fmt_in: &VideoFormat,
        chroma: VdpChromaType,
        config: &VdpauMixerConfig,
        procamp_state: &mut VdpProcamp,
        diagnostics: &mut Vec<String>,
    ) -> VlcResult<VdpVideoMixer> {
        let mut featv = Vec::with_capacity(5);
        let mut algo = config.deinterlace;
        let mut ivtc = false;

        if algo == VdpDeinterlaceAlgo::TemporalSpatial {
            match backend
                .video_mixer_query_feature_support(VdpVideoMixerFeature::DeinterlaceTemporalSpatial)
            {
                Ok(true) => diagnostics.push("using video mixer temporal-spatial deinterlace feature".to_owned()),
                _ => algo = VdpDeinterlaceAlgo::Temporal,
            }
        }
        if algo == VdpDeinterlaceAlgo::Temporal {
            match backend
                .video_mixer_query_feature_support(VdpVideoMixerFeature::DeinterlaceTemporal)
            {
                Ok(true) => diagnostics.push("using video mixer temporal deinterlace feature".to_owned()),
                _ => algo = VdpDeinterlaceAlgo::Bob,
            }
        }
        if let Some(deint_feat) = algo.as_feature() {
            featv.push(deint_feat);
            ivtc = config.ivtc;
            if ivtc {
                if let Ok(true) = backend
                    .video_mixer_query_feature_support(VdpVideoMixerFeature::InverseTelecine)
                {
                    diagnostics.push("using video mixer inverse telecine feature".to_owned());
                }
                featv.push(VdpVideoMixerFeature::InverseTelecine);
            }
        }

        let noise = config.noise_reduction;
        if noise > 0.0 {
            if let Ok(true) =
                backend.video_mixer_query_feature_support(VdpVideoMixerFeature::NoiseReduction)
            {
                diagnostics.push("using video mixer noise reduction feature".to_owned());
                featv.push(VdpVideoMixerFeature::NoiseReduction);
            }
        }

        if let Ok(true) =
            backend.video_mixer_query_feature_support(VdpVideoMixerFeature::Sharpness)
        {
            diagnostics.push("using video mixer sharpness feature".to_owned());
            featv.push(VdpVideoMixerFeature::Sharpness);
        }

        let mut level = config.scaling;
        while level > 0 {
            if let Some(scale_feat) = VdpVideoMixerFeature::high_quality_scaling(level) {
                if let Ok(true) = backend.video_mixer_query_feature_support(scale_feat) {
                    diagnostics.push(format!("using video mixer high quality scaling L{level}"));
                    featv.push(scale_feat);
                    break;
                }
            }
            level -= 1;
        }

        let mixer = backend
            .video_mixer_create(&featv, fmt_in.width, fmt_in.height, chroma)
            .map_err(|err| {
                VlcError::Generic(format!(
                    "video mixer creation failure: {}",
                    err.error_string()
                ))
            })?;

        diagnostics.push(format!("using video mixer {mixer}"));

        let mut attrs = Vec::with_capacity(3);
        let mut enable_feats = Vec::with_capacity(5);

        if let Ok(csc) =
            Self::setup_colors_with(backend, fmt_in, None, procamp_state, diagnostics)
        {
            attrs.push(VdpMixerAttrValue::CscMatrix(csc));
        }

        if let Some(deint_feat) = algo.as_feature() {
            enable_feats.push((deint_feat, true));
            if ivtc {
                enable_feats.push((VdpVideoMixerFeature::InverseTelecine, true));
            }
            attrs.push(VdpMixerAttrValue::SkipChromaDeinterlace(config.chroma_skip));
        }

        if noise > 0.0 {
            enable_feats.push((VdpVideoMixerFeature::NoiseReduction, true));
            attrs.push(VdpMixerAttrValue::NoiseReductionLevel(noise));
        }

        if level > 0 {
            if let Some(scale_feat) = VdpVideoMixerFeature::high_quality_scaling(level) {
                enable_feats.push((scale_feat, true));
            }
        }

        if !enable_feats.is_empty() {
            if let Err(err) = backend.video_mixer_set_feature_enables(mixer, &enable_feats) {
                diagnostics.push(format!(
                    "video mixer features failure: {}",
                    err.error_string()
                ));
            }
        }

        if !attrs.is_empty() {
            if let Err(err) = backend.video_mixer_set_attribute_values(mixer, &attrs) {
                diagnostics.push(format!(
                    "video mixer attributes failure: {}",
                    err.error_string()
                ));
            }
        }

        Ok(mixer)
    }

    /// Releases all pictures currently held in the history ring (`Flush`).
    pub fn flush(&mut self) {
        for slot in &mut self.history {
            *slot = None;
        }
    }

    /// Advances the history ring by one slot, dropping the oldest picture.
    fn advance_history(&mut self) {
        self.history[0] = self.history[1].take();
        self.history[1] = self.history[2].take();
        self.history[2] = self.history[3].take();
    }

    /// Acquires the next output surface from the pre-allocated pool.
    fn acquire_output_surface(&mut self) -> Option<VdpOutputSurfaceContext> {
        if self.pool.is_empty() {
            return None;
        }
        let ctx = self.pool[self.pool_cursor];
        self.pool_cursor = (self.pool_cursor + 1) % self.pool.len();
        Some(ctx)
    }

    /// Renders a VDPAU video surface picture into a VDPAU output surface (`Render`).
    pub fn render(&mut self, src: VdpPicture) -> Option<VdpPicture> {
        if src.video_field.is_none() {
            self.diagnostics
                .push("corrupt VDPAU video surface".to_owned());
            return None;
        }

        let src_force = src.force;
        self.history[MAX_PAST + MAX_FUTURE] = Some(src);

        if self.history[MAX_PAST].is_none() {
            if !src_force {
                self.advance_history();
                return None;
            }
            for _ in 0..HISTORY_LEN {
                if self.history[MAX_PAST].is_some() {
                    break;
                }
                self.advance_history();
            }
        }

        let f = match self.history[MAX_PAST]
            .as_ref()
            .and_then(|pic| pic.video_field)
        {
            Some(field) => field,
            None => {
                self.advance_history();
                return None;
            }
        };

        let out_ctx = match self.acquire_output_surface() {
            Some(ctx) => ctx,
            None => {
                self.advance_history();
                return None;
            }
        };

        let mut dst = VdpPicture::new(self.fmt_out.clone());
        if let Some(pic_f) = self.history[MAX_PAST].as_ref() {
            dst.copy_properties_from(pic_f);
        }
        dst.output_surface = Some(out_ctx);

        // Enable/disable per-frame sharpness feature.
        if let Err(err) = self.backend.video_mixer_set_feature_enables(
            self.mixer,
            &[(VdpVideoMixerFeature::Sharpness, f.sharpen != 0.0)],
        ) {
            self.diagnostics.push(format!(
                "video mixer features failure: {}",
                err.error_string()
            ));
        }

        // Configure mixer attributes from upstream filter metadata.
        let mut attrs = Vec::with_capacity(2);
        attrs.push(VdpMixerAttrValue::SharpnessLevel(f.sharpen));

        if self.procamp != f.procamp {
            if let Ok(csc) = Self::setup_colors_with(
                &self.backend,
                &self.fmt_in,
                Some(&f.procamp),
                &mut self.procamp,
                &mut self.diagnostics,
            ) {
                attrs.push(VdpMixerAttrValue::CscMatrix(csc));
            }
        }

        if let Err(err) = self
            .backend
            .video_mixer_set_attribute_values(self.mixer, &attrs)
        {
            self.diagnostics.push(format!(
                "video mixer attributes failure: {}",
                err.error_string()
            ));
        }

        // Orientation handling and optional intermediate swapped surface.
        let mut swap = false;
        let mut hflip = false;
        let mut vflip = false;

        if self.fmt_in.orientation != self.fmt_out.orientation {
            debug_assert_eq!(self.fmt_out.orientation, VideoOrientation::TopLeft);
            swap = self.fmt_in.orientation.is_swap();
            match self.fmt_in.orientation {
                VideoOrientation::TopLeft | VideoOrientation::RightTop => {}
                VideoOrientation::TopRight | VideoOrientation::RightBottom => hflip = true,
                VideoOrientation::BottomLeft | VideoOrientation::LeftTop => vflip = true,
                VideoOrientation::BottomRight | VideoOrientation::LeftBottom => {
                    vflip = true;
                    hflip = true;
                }
            }
        }

        let mut output = out_ctx.surface;
        if swap {
            let (fmt, width, height) = match self.backend.output_surface_get_parameters(output) {
                Ok(params) => params,
                Err(err) => {
                    self.diagnostics.push(format!(
                        "output surface query failure: {}",
                        err.error_string()
                    ));
                    self.advance_history();
                    return None;
                }
            };

            output = match self.backend.output_surface_create(fmt, height, width) {
                Ok(handle) => handle,
                Err(err) => {
                    self.diagnostics.push(format!(
                        "output surface creation failure: {}",
                        err.error_string()
                    ));
                    self.advance_history();
                    return None;
                }
            };
        }

        let mut src_rect = VdpRect {
            x0: self.fmt_in.x_offset,
            y0: self.fmt_in.y_offset,
            x1: self.fmt_in.x_offset,
            y1: self.fmt_in.y_offset,
        };
        if hflip {
            src_rect.x0 += self.fmt_in.visible_width;
        } else {
            src_rect.x1 += self.fmt_in.visible_width;
        }
        if vflip {
            src_rect.y0 += self.fmt_in.visible_height;
        } else {
            src_rect.y1 += self.fmt_in.visible_height;
        }

        let dst_rect = VdpRect {
            x0: 0,
            y0: 0,
            x1: if swap {
                self.fmt_out.visible_height
            } else {
                self.fmt_out.visible_width
            },
            y1: if swap {
                self.fmt_out.visible_width
            } else {
                self.fmt_out.visible_height
            },
        };

        let mut past = [VDP_INVALID_HANDLE; MAX_PAST];
        for (i, slot) in past.iter_mut().enumerate() {
            if let Some(pic) = self.history[(MAX_PAST - 1) - i].as_ref() {
                if let Some(field) = pic.video_field {
                    *slot = field.surface;
                }
            }
        }

        let mut future = [VDP_INVALID_HANDLE; MAX_FUTURE];
        for (i, slot) in future.iter_mut().enumerate() {
            if let Some(pic) = self.history[(MAX_PAST + 1) + i].as_ref() {
                if let Some(field) = pic.video_field {
                    *slot = field.surface;
                }
            }
        }

        let params = VdpMixerRenderParams {
            mixer: self.mixer,
            structure: f.structure,
            past,
            current: f.surface,
            future,
            src_rect,
            output,
            dst_rect,
        };

        let render_res = self.backend.video_mixer_render(&params);
        if let Err(err) = render_res {
            self.diagnostics.push(format!(
                "video mixer rendering failure: {}",
                err.error_string()
            ));
            if swap {
                let _ = self.backend.output_surface_destroy(output);
            }
            self.advance_history();
            return None;
        }

        if swap {
            let rot_res = self.backend.output_surface_render_output_surface(
                out_ctx.surface,
                output,
                VdpOutputSurfaceRenderRotate::Rotate90,
            );
            let _ = self.backend.output_surface_destroy(output);
            if let Err(err) = rot_res {
                self.diagnostics.push(format!(
                    "output surface render failure: {}",
                    err.error_string()
                ));
                self.advance_history();
                return None;
            }
        }

        self.advance_history();
        Some(dst)
    }

    /// Returns current procamp state.
    pub const fn procamp(&self) -> VdpProcamp {
        self.procamp
    }

    /// Returns the VDPAU video mixer handle.
    pub const fn mixer_handle(&self) -> VdpVideoMixer {
        self.mixer
    }

    /// Returns the number of currently populated history entries.
    pub fn history_count(&self) -> usize {
        self.history.iter().filter(|slot| slot.is_some()).count()
    }

    /// Returns recorded diagnostic messages.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Borrows the underlying VDPAU backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Releases the mixer and output pool surfaces (`OutputClose`), returning the backend.
    pub fn close(mut self) -> B {
        self.flush();
        let _ = self.backend.video_mixer_destroy(self.mixer);
        for ctx in self.pool.drain(..) {
            let _ = self.backend.output_surface_destroy(ctx.surface);
        }
        self.backend
    }
}

/// VDPAU video-surface-to-YCbCr-CPU exporter (`vlc_vdp_yuv_getter_t` + `YCbCrOpen`/`VideoExport`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdpYCbCrExporter {
    format: VdpYCbCrFormat,
}

impl VdpYCbCrExporter {
    /// Validates formats and creates a YCbCr exporter (`YCbCrOpen`).
    pub fn open(
        fmt_in: &VideoFormat,
        vctx_chroma: Option<VdpChromaType>,
        fmt_out: &VideoFormat,
    ) -> VlcResult<Self> {
        if fmt_in.chroma != VLC_CODEC_VDPAU_VIDEO {
            return Err(VlcError::Unsupported(
                "input chroma is not VDPAU video".to_owned(),
            ));
        }
        let chroma = vctx_chroma.ok_or_else(|| {
            VlcError::InvalidArg("missing VDPAU video context chroma type".to_owned())
        })?;

        let (mapped_type, format) = vlc_fourcc_to_vdp_ycc(fmt_out.chroma).ok_or_else(|| {
            VlcError::Generic("unsupported YCbCr output chroma for VDPAU export".to_owned())
        })?;
        if mapped_type != chroma {
            return Err(VlcError::Generic(
                "VDPAU video chroma type does not match output YCbCr format".to_owned(),
            ));
        }

        let sar_lhs = u64::from(fmt_in.sar.num) * u64::from(fmt_out.sar.den);
        let sar_rhs = u64::from(fmt_in.sar.den) * u64::from(fmt_out.sar.num);
        if fmt_in.visible_width != fmt_out.visible_width
            || fmt_in.visible_height != fmt_out.visible_height
            || fmt_in.x_offset != fmt_out.x_offset
            || fmt_in.y_offset != fmt_out.y_offset
            || sar_lhs != sar_rhs
        {
            return Err(VlcError::Generic(
                "VDPAU YCbCr export geometry or SAR mismatch".to_owned(),
            ));
        }

        Ok(Self { format })
    }

    /// Returns the configured VDPAU YCbCr export format.
    pub const fn format(&self) -> VdpYCbCrFormat {
        self.format
    }

    /// Exports a VDPAU video surface into a normal planar/semi-planar/packed picture (`VideoExport`).
    pub fn video_export<B: VdpauBackend>(
        &self,
        backend: &B,
        src: &VdpPicture,
        dst: &mut VdpPicture,
    ) -> VlcResult<()> {
        let field = src.video_field.ok_or_else(|| {
            VlcError::InvalidArg("corrupt VDPAU video surface (missing context)".to_owned())
        })?;

        dst.copy_properties_from(src);

        let mut pitches: Vec<u32> = dst.planes.iter().map(|p| p.pitch).collect();
        let mut planes: Vec<&mut [u8]> = dst
            .planes
            .iter_mut()
            .map(|p| p.pixels.as_mut_slice())
            .collect();

        if (dst.format.chroma == VLC_CODEC_I420
            || dst.format.chroma == VLC_CODEC_I422
            || dst.format.chroma == VLC_CODEC_I444)
            && planes.len() >= 3
        {
            planes.swap(1, 2);
            pitches.swap(1, 2);
        }

        backend
            .video_surface_get_bits_y_cb_cr(field.surface, self.format, &mut planes, &pitches)
            .map_err(|err| {
                VlcError::Generic(format!(
                    "video surface export failure: {}",
                    err.error_string()
                ))
            })
    }
}

/// Chroma conversion cost entry registered by `ProbeChroma`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConversionEntry {
    pub cost: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
    pub passthrough: bool,
}

/// Registers VDPAU video surface conversions (`ProbeChroma`).
pub fn probe_chroma() -> Vec<ChromaConversionEntry> {
    let mut entries = Vec::with_capacity(10);
    entries.push(ChromaConversionEntry {
        cost: 0.25,
        in_chroma: VLC_CODEC_VDPAU_VIDEO,
        out_chroma: VLC_CODEC_VDPAU_OUTPUT,
        passthrough: false,
    });

    for out_chroma in [
        VLC_CODEC_I420,
        VLC_CODEC_YV12,
        VLC_CODEC_NV12,
        VLC_CODEC_I422,
        VLC_CODEC_NV16,
        VLC_CODEC_YUYV,
        VLC_CODEC_UYVY,
        VLC_CODEC_I444,
        VLC_CODEC_NV24,
    ] {
        entries.push(ChromaConversionEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VDPAU_VIDEO,
            out_chroma,
            passthrough: false,
        });
    }

    entries
}

/// Module metadata descriptor corresponding to `vlc_module_begin()`..`vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct VdpauModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub converter_priority: i32,
    pub algo_values: [i32; 3],
    pub algo_names: [&'static str; 3],
    pub default_config: VdpauMixerConfig,
}

/// Returns the static descriptor for the VDPAU chroma conversion module.
pub fn module_descriptor() -> VdpauModuleDescriptor {
    VdpauModuleDescriptor {
        shortname: "VDPAU",
        description: "VDPAU surface conversions",
        converter_priority: 10,
        algo_values: ALGO_VALUES,
        algo_names: ALGO_NAMES,
        default_config: VdpauMixerConfig::default(),
    }
}

/// In-memory reference VDPAU backend useful for deterministic testing and dry-run pipelines.
#[derive(Debug, Default)]
pub struct SoftwareVdpauBackend {
    pub supported_features: Vec<VdpVideoMixerFeature>,
    pub supported_rgba_formats: Vec<(VdpRgbaFormat, u32, u32)>,
    pub next_handle: u32,
    pub mixers: HashMap<VdpVideoMixer, (u32, u32, VdpChromaType, Vec<VdpVideoMixerFeature>)>,
    pub output_surfaces: HashMap<VdpOutputSurface, (VdpRgbaFormat, u32, u32)>,
    pub video_planes: HashMap<VdpVideoSurface, Vec<Vec<u8>>>,
    pub enabled_features: Vec<(VdpVideoMixer, VdpVideoMixerFeature, bool)>,
    pub set_attributes: Vec<(VdpVideoMixer, VdpMixerAttrValue)>,
    pub render_calls: Vec<VdpMixerRenderParams>,
    pub rotate_calls: Vec<(
        VdpOutputSurface,
        VdpOutputSurface,
        VdpOutputSurfaceRenderRotate,
    )>,
}

impl SoftwareVdpauBackend {
    /// Creates a backend supporting all standard features and RGBA output formats up to 4096x4096.
    pub fn new() -> Self {
        Self {
            supported_features: vec![
                VdpVideoMixerFeature::DeinterlaceTemporal,
                VdpVideoMixerFeature::DeinterlaceTemporalSpatial,
                VdpVideoMixerFeature::InverseTelecine,
                VdpVideoMixerFeature::NoiseReduction,
                VdpVideoMixerFeature::Sharpness,
                VdpVideoMixerFeature::HighQualityScalingL1,
                VdpVideoMixerFeature::HighQualityScalingL2,
                VdpVideoMixerFeature::HighQualityScalingL3,
            ],
            supported_rgba_formats: vec![
                (VdpRgbaFormat::B8G8R8A8, 4096, 4096),
                (VdpRgbaFormat::R8G8B8A8, 4096, 4096),
            ],
            next_handle: 1,
            ..Self::default()
        }
    }

    fn alloc_handle(&mut self) -> u32 {
        let h = self.next_handle.max(1);
        self.next_handle = h.wrapping_add(1).max(1);
        h
    }
}

impl VdpauBackend for SoftwareVdpauBackend {
    fn generate_csc_matrix(
        &self,
        procamp: Option<&VdpProcamp>,
        std: VdpColorStandard,
    ) -> Result<VdpCscMatrix, VdpStatus> {
        Ok(generate_vdp_csc_matrix(procamp, std))
    }

    fn video_mixer_query_feature_support(
        &self,
        feature: VdpVideoMixerFeature,
    ) -> Result<bool, VdpStatus> {
        Ok(self.supported_features.contains(&feature))
    }

    fn video_mixer_create(
        &mut self,
        features: &[VdpVideoMixerFeature],
        width: u32,
        height: u32,
        chroma: VdpChromaType,
    ) -> Result<VdpVideoMixer, VdpStatus> {
        let id = self.alloc_handle();
        self.mixers
            .insert(id, (width, height, chroma, features.to_vec()));
        Ok(id)
    }

    fn video_mixer_destroy(&mut self, mixer: VdpVideoMixer) -> Result<(), VdpStatus> {
        if self.mixers.remove(&mixer).is_some() {
            Ok(())
        } else {
            Err(VdpStatus::InvalidHandle)
        }
    }

    fn video_mixer_set_feature_enables(
        &mut self,
        mixer: VdpVideoMixer,
        features: &[(VdpVideoMixerFeature, bool)],
    ) -> Result<(), VdpStatus> {
        if !self.mixers.contains_key(&mixer) {
            return Err(VdpStatus::InvalidHandle);
        }
        for &(feat, en) in features {
            self.enabled_features.push((mixer, feat, en));
        }
        Ok(())
    }

    fn video_mixer_set_attribute_values(
        &mut self,
        mixer: VdpVideoMixer,
        attrs: &[VdpMixerAttrValue],
    ) -> Result<(), VdpStatus> {
        if !self.mixers.contains_key(&mixer) {
            return Err(VdpStatus::InvalidHandle);
        }
        for &attr in attrs {
            self.set_attributes.push((mixer, attr));
        }
        Ok(())
    }

    fn video_mixer_render(&mut self, params: &VdpMixerRenderParams) -> Result<(), VdpStatus> {
        if !self.mixers.contains_key(&params.mixer)
            || !self.output_surfaces.contains_key(&params.output)
        {
            return Err(VdpStatus::InvalidHandle);
        }
        self.render_calls.push(params.clone());
        Ok(())
    }

    fn output_surface_query_capabilities(
        &self,
        format: VdpRgbaFormat,
    ) -> Result<(bool, u32, u32), VdpStatus> {
        if let Some(&(_, max_w, max_h)) = self
            .supported_rgba_formats
            .iter()
            .find(|(f, _, _)| *f == format)
        {
            Ok((true, max_w, max_h))
        } else {
            Ok((false, 0, 0))
        }
    }

    fn output_surface_get_parameters(
        &self,
        surface: VdpOutputSurface,
    ) -> Result<(VdpRgbaFormat, u32, u32), VdpStatus> {
        self.output_surfaces
            .get(&surface)
            .copied()
            .ok_or(VdpStatus::InvalidHandle)
    }

    fn output_surface_create(
        &mut self,
        format: VdpRgbaFormat,
        width: u32,
        height: u32,
    ) -> Result<VdpOutputSurface, VdpStatus> {
        if width == 0 || height == 0 {
            return Err(VdpStatus::InvalidSize);
        }
        let id = self.alloc_handle();
        self.output_surfaces.insert(id, (format, width, height));
        Ok(id)
    }

    fn output_surface_destroy(&mut self, surface: VdpOutputSurface) -> Result<(), VdpStatus> {
        if self.output_surfaces.remove(&surface).is_some() {
            Ok(())
        } else {
            Err(VdpStatus::InvalidHandle)
        }
    }

    fn output_surface_render_output_surface(
        &mut self,
        dst: VdpOutputSurface,
        src: VdpOutputSurface,
        rotate: VdpOutputSurfaceRenderRotate,
    ) -> Result<(), VdpStatus> {
        if !self.output_surfaces.contains_key(&dst) || !self.output_surfaces.contains_key(&src) {
            return Err(VdpStatus::InvalidHandle);
        }
        self.rotate_calls.push((dst, src, rotate));
        Ok(())
    }

    fn video_surface_get_bits_y_cb_cr(
        &self,
        surface: VdpVideoSurface,
        _format: VdpYCbCrFormat,
        planes: &mut [&mut [u8]],
        _pitches: &[u32],
    ) -> Result<(), VdpStatus> {
        let src_planes = self
            .video_planes
            .get(&surface)
            .ok_or(VdpStatus::InvalidHandle)?;
        for (dst_plane, src_plane) in planes.iter_mut().zip(src_planes.iter()) {
            let n = dst_plane.len().min(src_plane.len());
            dst_plane[..n].copy_from_slice(&src_plane[..n]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_fmt(chroma: VlcFourcc, width: u32, height: u32) -> VideoFormat {
        VideoFormat {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
            space: VideoColorSpace::Undef,
            orientation: VideoOrientation::TopLeft,
        }
    }

    #[test]
    fn test_fourcc_to_vdp_ycc_mappings() {
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_I420),
            Some((VdpChromaType::Chroma420, VdpYCbCrFormat::Yv12))
        );
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_NV12),
            Some((VdpChromaType::Chroma420, VdpYCbCrFormat::Nv12))
        );
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_YUYV),
            Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Yuyv))
        );
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_UYVY),
            Some((VdpChromaType::Chroma422, VdpYCbCrFormat::Uyvy))
        );
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_I444),
            Some((VdpChromaType::Chroma444, VdpYCbCrFormat::Yv12))
        );
        assert_eq!(
            vlc_fourcc_to_vdp_ycc(VLC_CODEC_NV24),
            Some((VdpChromaType::Chroma444, VdpYCbCrFormat::Nv12))
        );
        assert_eq!(vlc_fourcc_to_vdp_ycc(VLC_CODEC_VDPAU_OUTPUT), None);
    }

    #[test]
    fn test_probe_chroma_and_module_descriptor() {
        let entries = probe_chroma();
        assert_eq!(entries.len(), 10);
        assert_eq!(entries[0].in_chroma, VLC_CODEC_VDPAU_VIDEO);
        assert_eq!(entries[0].out_chroma, VLC_CODEC_VDPAU_OUTPUT);
        assert!((entries[0].cost - 0.25).abs() < f32::EPSILON);
        assert!(!entries[0].passthrough);
        assert!(entries[1..].iter().all(|e| (e.cost - 1.1).abs() < f32::EPSILON));

        let desc = module_descriptor();
        assert_eq!(desc.shortname, "VDPAU");
        assert_eq!(desc.algo_values, [-1, 0, 1]);
        assert_eq!(desc.algo_names, ["Bob", "Temporal", "Temporal-spatial"]);
    }

    #[test]
    fn test_ycbcr_open_and_video_export_plane_swap() {
        let fmt_in = sample_fmt(VLC_CODEC_VDPAU_VIDEO, 64, 64);
        let fmt_out = sample_fmt(VLC_CODEC_I420, 64, 64);
        let exporter = VdpYCbCrExporter::open(&fmt_in, Some(VdpChromaType::Chroma420), &fmt_out)
            .expect("I420 export should open");
        assert_eq!(exporter.format(), VdpYCbCrFormat::Yv12);

        // Chroma mismatch (4:2:2 output on 4:2:0 video surface) must fail.
        let fmt_422 = sample_fmt(VLC_CODEC_I422, 64, 64);
        assert!(
            VdpYCbCrExporter::open(&fmt_in, Some(VdpChromaType::Chroma420), &fmt_422).is_err()
        );

        let mut backend = SoftwareVdpauBackend::new();
        backend.video_planes.insert(
            77,
            vec![vec![0x11; 4], vec![0x22; 2], vec![0x33; 2]],
        );

        let mut src = VdpPicture::with_video_field(
            fmt_in,
            VdpVideoFieldContext {
                surface: 77,
                ..VdpVideoFieldContext::default()
            },
        );
        src.date = vlc_tick_from_ms(40);
        src.still = true;

        let mut dst = VdpPicture::new(fmt_out);
        dst.planes = vec![
            PicturePlane {
                pixels: vec![0; 4],
                pitch: 4,
            },
            PicturePlane {
                pixels: vec![0; 2],
                pitch: 2,
            },
            PicturePlane {
                pixels: vec![0; 2],
                pitch: 2,
            },
        ];

        exporter
            .video_export(&backend, &src, &mut dst)
            .expect("VideoExport should succeed");
        assert_eq!(dst.date, vlc_tick_from_ms(40));
        assert!(dst.still);
        // For I420, planes 1 and 2 are swapped when handed to VDPAU (Yv12: Y, V, U).
        assert_eq!(dst.planes[0].pixels, [0x11; 4]);
        assert_eq!(dst.planes[1].pixels, [0x33; 2]);
        assert_eq!(dst.planes[2].pixels, [0x22; 2]);
    }

    #[test]
    fn test_mixer_history_sliding_and_forced_render() {
        let fmt_in = sample_fmt(VLC_CODEC_VDPAU_VIDEO, 1280, 720);
        let fmt_out = sample_fmt(VLC_CODEC_VDPAU_OUTPUT, 1280, 720);
        let backend = SoftwareVdpauBackend::new();
        let config = VdpauMixerConfig {
            scaling: 5,
            noise_reduction: 0.25,
            ivtc: true,
            chroma_skip: true,
            ..VdpauMixerConfig::default()
        };

        let mut mixer = VlcVdpMixer::open(
            backend,
            fmt_in.clone(),
            fmt_out,
            VdpChromaType::Chroma420,
            config,
        )
        .expect("OutputOpen should succeed");

        // First non-forced frame sits at future slot (MAX_FUTURE = 1 delay) and emits None.
        let mut p1 = VdpPicture::with_video_field(
            fmt_in.clone(),
            VdpVideoFieldContext {
                surface: 101,
                ..VdpVideoFieldContext::default()
            },
        );
        p1.date = vlc_tick_from_ms(10);
        assert!(mixer.render(p1).is_none());
        assert_eq!(mixer.history_count(), 1);

        // Second frame slides p1 into current and stays in future slot -> renders p1.
        let mut p2 = VdpPicture::with_video_field(
            fmt_in.clone(),
            VdpVideoFieldContext {
                surface: 102,
                ..VdpVideoFieldContext::default()
            },
        );
        p2.date = vlc_tick_from_ms(20);
        let out1 = mixer.render(p2).expect("second frame should emit p1");
        assert_eq!(out1.date, vlc_tick_from_ms(10));
        assert_eq!(mixer.backend().render_calls[0].current, 101);
        assert_eq!(mixer.backend().render_calls[0].future, [102]);
        assert_eq!(
            mixer.backend().render_calls[0].past,
            [VDP_INVALID_HANDLE, VDP_INVALID_HANDLE]
        );

        // Flush clears history; forced frame advances immediately and renders itself.
        mixer.flush();
        assert_eq!(mixer.history_count(), 0);

        let mut p_forced = VdpPicture::with_video_field(
            fmt_in,
            VdpVideoFieldContext {
                surface: 103,
                ..VdpVideoFieldContext::default()
            },
        );
        p_forced.force = true;
        p_forced.date = vlc_tick_from_ms(30);
        let out_forced = mixer
            .render(p_forced)
            .expect("forced frame should render immediately");
        assert_eq!(out_forced.date, vlc_tick_from_ms(30));
        assert_eq!(mixer.backend().render_calls.last().unwrap().current, 103);

        let backend = mixer.close();
        assert!(backend.mixers.is_empty());
        assert!(backend.output_surfaces.is_empty());
    }

    #[test]
    fn test_orientation_swap_flip_and_procamp_csc_update() {
        let mut fmt_in = sample_fmt(VLC_CODEC_VDPAU_VIDEO, 640, 480);
        fmt_in.orientation = VideoOrientation::LeftBottom;
        let fmt_out = sample_fmt(VLC_CODEC_VDPAU_OUTPUT, 480, 640);

        let backend = SoftwareVdpauBackend::new();
        let mut mixer = VlcVdpMixer::open(
            backend,
            fmt_in.clone(),
            fmt_out,
            VdpChromaType::Chroma420,
            VdpauMixerConfig::default(),
        )
        .expect("OutputOpen with LeftBottom->TopLeft should succeed");

        let mut pic = VdpPicture::with_video_field(
            fmt_in,
            VdpVideoFieldContext {
                surface: 201,
                sharpen: 0.5,
                procamp: VdpProcamp {
                    brightness: 0.1,
                    contrast: 1.2,
                    saturation: 1.1,
                    hue: 0.05,
                },
                ..VdpVideoFieldContext::default()
            },
        );
        pic.force = true;

        let out = mixer.render(pic).expect("forced rotated frame renders");
        assert!(out.output_surface.is_some());

        let call = &mixer.backend().render_calls[0];
        // LeftBottom sets both hflip and vflip + swap -> x0/y0 flipped and dst_rect swapped.
        assert_eq!(
            call.src_rect,
            VdpRect {
                x0: 640,
                y0: 480,
                x1: 0,
                y1: 0
            }
        );
        assert_eq!(
            call.dst_rect,
            VdpRect {
                x0: 0,
                y0: 0,
                x1: 640,
                y1: 480
            }
        );
        assert_eq!(mixer.backend().rotate_calls.len(), 1);
        assert_eq!(
            mixer.backend().rotate_calls[0].2,
            VdpOutputSurfaceRenderRotate::Rotate90
        );
        assert!((mixer.procamp().contrast - 1.2).abs() < f32::EPSILON);

        let _ = mixer.close();
    }
}
