//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/utils.h`.
//!
//! Original C header:
//!   `modules/video_output/libplacebo/utils.h` — Definition of various libplacebo helpers.
//!   Copyright (C) 2018 Niklas Haas
//!   Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).
//!
//! This module provides self-contained pure-Rust equivalents of all enums,
//! option tables, descriptor strings, filter/scaler mappings, color/HDR/DoVi/plane
//! data structures, option builders, and helper trait signatures declared in
//! `modules/video_output/libplacebo/utils.h`.

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Core libplacebo & VLC descriptor types referenced by utils.h
// ---------------------------------------------------------------------------

/// Color primaries (`enum pl_color_primaries`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorPrimaries {
    #[default]
    Unknown = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt470M = 4,
    Bt2020 = 5,
    Apple = 6,
    Adobe = 7,
    ProPhoto = 8,
    Cie1931 = 9,
    DciP3 = 10,
    VGamut = 11,
    SGamut = 12,
    DisplayP3 = 13,
    Ebu3213 = 14,
    FilmC = 15,
}

/// Transfer characteristics / gamma (`enum pl_color_transfer`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorTransfer {
    #[default]
    Unknown = 0,
    Bt1886 = 1,
    Srgb = 2,
    Linear = 3,
    Gamma18 = 4,
    Gamma22 = 5,
    Gamma28 = 6,
    ProPhoto = 7,
    Pq = 8,
    Hlg = 9,
    VLog = 10,
    SLog1 = 11,
    SLog2 = 12,
}

/// Color system (`enum pl_color_system`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorSystem {
    #[default]
    Unknown = 0,
    Bt601 = 1,
    Bt709 = 2,
    Smpte240m = 3,
    Bt2020Nc = 4,
    Bt2020C = 5,
    Bt2100Pq = 6,
    Bt2100Hlg = 7,
    DolbyVision = 8,
    Rgb = 9,
    Xyz = 10,
}

/// Color levels / range (`enum pl_color_levels`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorLevels {
    #[default]
    Unknown = 0,
    Limited = 1,
    Full = 2,
}

/// Alpha mode (`enum pl_alpha_mode`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlAlphaMode {
    #[default]
    Unknown = 0,
    Independent = 1,
    Premultiplied = 2,
    None = 3,
}

/// Chroma sample location (`enum pl_chroma_location`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlChromaLocation {
    #[default]
    Unknown = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// HDR10+ / static HDR metadata (`struct pl_hdr_metadata`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlHdrMetadata {
    pub min_luma: f32,
    pub max_luma: f32,
    pub max_cll: f32,
    pub max_fall: f32,
    pub scene_max: [f32; 3],
    pub scene_avg: f32,
    pub ootf_knee_x: f32,
    pub ootf_knee_y: f32,
    pub ootf_anchors: [f32; 15],
    pub ootf_num_anchors: u8,
    pub max_pq_y: f32,
    pub avg_pq_y: f32,
}

/// Colorspace descriptor (`struct pl_color_space`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlColorSpace {
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub hdr: PlHdrMetadata,
}

/// Color representation descriptor (`struct pl_color_repr`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlColorRepr {
    pub sys: PlColorSystem,
    pub levels: PlColorLevels,
    pub alpha: PlAlphaMode,
    pub bits_sample_depth: i32,
    pub bits_color_depth: i32,
    pub bits_bit_shift: i32,
}

/// Dolby Vision RPU metadata (`struct pl_dovi_metadata`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlDoviMetadata {
    pub nonlinear_offset: [f32; 3],
    pub nonlinear: [[f32; 3]; 3],
    pub linear: [[f32; 3]; 3],
    pub comp_pivot: [[f32; 9]; 3],
    pub comp_poly_order: [[u8; 8]; 3],
    pub comp_poly_coef: [[[f32; 3]; 8]; 3],
    pub comp_method: [u8; 3],
    pub comp_nlq_offset: [[f32; 3]; 3],
    pub comp_nlq_vdr_in_max: [[f32; 3]; 3],
    pub comp_nlq_linear_dz: [[f32; 3]; 3],
    pub comp_num_pivots: [u8; 3],
}

impl Default for PlDoviMetadata {
    fn default() -> Self {
        Self {
            nonlinear_offset: [0.0; 3],
            nonlinear: [[0.0; 3]; 3],
            linear: [[0.0; 3]; 3],
            comp_pivot: [[0.0; 9]; 3],
            comp_poly_order: [[0; 8]; 3],
            comp_poly_coef: [[[0.0; 3]; 8]; 3],
            comp_method: [0; 3],
            comp_nlq_offset: [[0.0; 3]; 3],
            comp_nlq_vdr_in_max: [[0.0; 3]; 3],
            comp_nlq_linear_dz: [[0.0; 3]; 3],
            comp_num_pivots: [0; 3],
        }
    }
}

/// Plane component mapping (`struct pl_plane`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlPlane {
    pub components: i32,
    pub component_mapping: [i32; 4],
    pub shift_x: i32,
    pub shift_y: i32,
}

/// Plane upload descriptor (`struct pl_plane_data`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlPlaneData {
    pub components: i32,
    pub component_size: [i32; 4],
    pub component_pad: [i32; 4],
    pub component_map: [i32; 4],
    pub pixel_stride: usize,
    pub row_stride: usize,
    pub width: i32,
    pub height: i32,
    pub bytes: Vec<u8>,
}

/// Rendered frame descriptor (`struct pl_frame`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlFrame {
    pub num_planes: i32,
    pub planes: [PlPlane; 4],
    pub repr: PlColorRepr,
    pub color: PlColorSpace,
    pub dovi: Option<PlDoviMetadata>,
}

/// Color mapping parameters (`struct pl_color_map_params`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlColorMapParams {
    pub gamut_mapping: GamutMapping,
    pub tone_mapping_function: TonemapFunc,
    pub tone_mapping_param: f32,
    pub inverse_tone_mapping: bool,
    pub contrast_recovery: f32,
    pub contrast_smoothness: f32,
}

/// Default libplacebo color map parameters (`pl_color_map_default_params`).
pub const PL_COLOR_MAP_DEFAULT_PARAMS: PlColorMapParams = PlColorMapParams {
    gamut_mapping: GamutMapping::Auto,
    tone_mapping_function: TonemapFunc::Auto,
    tone_mapping_param: 0.0,
    inverse_tone_mapping: false,
    contrast_recovery: 0.3,
    contrast_smoothness: 3.5,
};

impl Default for PlColorMapParams {
    fn default() -> Self {
        PL_COLOR_MAP_DEFAULT_PARAMS
    }
}

/// Dither algorithm (`enum pl_dither_method`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlDitherMethod {
    Disabled = -1,
    BlueNoise = 0,
    OrderedLut = 1,
    OrderedFixed = 2,
    WhiteNoise = 3,
}

pub const PL_DITHER_BLUE_NOISE: i32 = PlDitherMethod::BlueNoise as i32;
pub const PL_DITHER_ORDERED_LUT: i32 = PlDitherMethod::OrderedLut as i32;
pub const PL_DITHER_ORDERED_FIXED: i32 = PlDitherMethod::OrderedFixed as i32;
pub const PL_DITHER_WHITE_NOISE: i32 = PlDitherMethod::WhiteNoise as i32;

/// Filter kernel function descriptor (`struct pl_filter_function`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlFilterFunction {
    pub name: &'static str,
    pub radius: f32,
    pub resizable: bool,
    pub tunable: [bool; 2],
    pub params: [f32; 2],
}

/// Filter configuration preset (`struct pl_filter_config`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlFilterConfig {
    pub name: &'static str,
    pub kernel: &'static PlFilterFunction,
    pub window: Option<&'static PlFilterFunction>,
    pub clamp: f32,
    pub blur: f32,
    pub taper: f32,
    pub polar: bool,
}

/// VLC OpenGL scaler identifiers (`enum vlc_gl_scale` from `../opengl/gl_scale.h`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlScale {
    Builtin = 0,
    Spline16 = 1,
    Spline36 = 2,
    Spline64 = 3,
    Mitchell = 4,
    Bicubic = 5,
    EwaLanczos = 6,
    Nearest = 7,
    Bilinear = 8,
    Gaussian = 9,
    Lanczos = 10,
    Ginseng = 11,
    EwaGinseng = 12,
    EwaHann = 13,
    CatmullRom = 14,
    Robidoux = 15,
    RobidouxSharp = 16,
    EwaRobidoux = 17,
    EwaRobidouxSharp = 18,
    Sinc = 19,
    EwaJinc = 20,
}

/// Minimal VLC video format view used by libplacebo conversion helpers.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub space: PlColorSystem,
    pub color_range: PlColorLevels,
    pub chroma_location: PlChromaLocation,
    pub bpp: u8,
}

impl Default for VlcVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::default(),
            primaries: PlColorPrimaries::Unknown,
            transfer: PlColorTransfer::Unknown,
            space: PlColorSystem::Unknown,
            color_range: PlColorLevels::Unknown,
            chroma_location: PlChromaLocation::Unknown,
            bpp: 8,
        }
    }
}

/// Minimal HDR10+ dynamic metadata view (`vlc_video_hdr_dynamic_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoHdrDynamicMetadata {
    pub country_code: u8,
    pub application_identifier: u8,
    pub application_version: u8,
    pub num_windows: u8,
    pub maxscl: [f32; 3],
    pub average_maxrgb: f32,
    pub fraction_bright_pixels: f32,
    pub knee_point_x: f32,
    pub knee_point_y: f32,
    pub num_bezier_curve_anchors: u8,
    pub bezier_curve_anchors: [f32; 15],
}

/// Minimal Dolby Vision RPU metadata view (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub nonlinear_offset: [u16; 3],
    pub nonlinear: [[i32; 3]; 3],
    pub linear: [[i32; 3]; 3],
}

/// Plane storage slice for a decoded picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: u32,
    pub visible_pitch: usize,
}

/// Decoded video picture container (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPicture {
    pub format: VlcVideoFormat,
    pub planes: Vec<VlcPicturePlane>,
    pub date: VlcTick,
    pub dovi_metadata: Option<VlcVideoDoviMetadata>,
    pub hdr_dynamic_metadata: Option<VlcVideoHdrDynamicMetadata>,
}

/// Opaque libplacebo log handle (`pl_log`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlLogHandle {
    pub name: String,
    pub level: i32,
}

/// Opaque libplacebo GPU descriptor (`pl_gpu`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlGpuCaps {
    pub name: String,
    pub supported_fourccs: Vec<VlcFourcc>,
}

/// Helper operations contract declared in `modules/video_output/libplacebo/utils.h`.
pub trait VlcPlaceboHelpers {
    /// `pl_log vlc_placebo_CreateLog(vlc_object_t *)`
    fn vlc_placebo_create_log(&self, object_name: &str) -> VlcResult<PlLogHandle>;

    /// `struct pl_color_space vlc_placebo_ColorSpace(const video_format_t *)`
    fn vlc_placebo_color_space(&self, fmt: &VlcVideoFormat) -> PlColorSpace;

    /// `struct pl_color_repr vlc_placebo_ColorRepr(const video_format_t *)`
    fn vlc_placebo_color_repr(&self, fmt: &VlcVideoFormat) -> PlColorRepr;

    /// `enum pl_chroma_location vlc_placebo_ChromaLoc(const video_format_t *)`
    fn vlc_placebo_chroma_loc(&self, fmt: &VlcVideoFormat) -> PlChromaLocation;

    /// `void vlc_placebo_HdrMetadata(const vlc_video_hdr_dynamic_metadata_t *, struct pl_hdr_metadata *)`
    fn vlc_placebo_hdr_metadata(
        &self,
        src: &VlcVideoHdrDynamicMetadata,
        dst: &mut PlHdrMetadata,
    );

    /// `void vlc_placebo_DoviMetadata(const vlc_video_dovi_metadata_t *, struct pl_dovi_metadata *)`
    fn vlc_placebo_dovi_metadata(&self, src: &VlcVideoDoviMetadata, dst: &mut PlDoviMetadata);

    /// `void vlc_placebo_frame_DoviMetadata(struct pl_frame *, const picture_t *, struct pl_dovi_metadata *)`
    fn vlc_placebo_frame_dovi_metadata(
        &self,
        frame: &mut PlFrame,
        pic: &VlcPicture,
        data: &mut PlDoviMetadata,
    );

    /// `int vlc_placebo_PlaneComponents(const video_format_t *, struct pl_plane[4])`
    fn vlc_placebo_plane_components(
        &self,
        fmt: &VlcVideoFormat,
        planes: &mut [PlPlane; 4],
    ) -> i32;

    /// `int vlc_placebo_PlaneData(const picture_t *, struct pl_plane_data[4])`
    fn vlc_placebo_plane_data(
        &self,
        pic: &VlcPicture,
        planes: &mut [PlPlaneData; 4],
    ) -> i32;

    /// `bool vlc_placebo_FormatSupported(pl_gpu, vlc_fourcc_t)`
    fn vlc_placebo_format_supported(&self, gpu: &PlGpuCaps, fourcc: VlcFourcc) -> bool;

    /// `void vlc_placebo_ColorMapParams(vlc_object_t *obj, const char *prefix, struct pl_color_map_params *out_params)`
    fn vlc_placebo_color_map_params(
        &self,
        vars: &std::collections::HashMap<String, VlcValue>,
        prefix: &str,
        out_params: &mut PlColorMapParams,
    );
}

// ---------------------------------------------------------------------------
// Color primaries & transfer option tables
// ---------------------------------------------------------------------------

pub const PRIM_TEXT: &str = "Override detected display primaries";
pub const PRIM_LONGTEXT: &str = "Override the auto-detected display primaries.";

pub const PRIM_VALUES: &[PlColorPrimaries] = &[
    PlColorPrimaries::Unknown,
    PlColorPrimaries::Bt601_525,
    PlColorPrimaries::Bt601_625,
    PlColorPrimaries::Bt709,
    PlColorPrimaries::Bt470M,
    PlColorPrimaries::Bt2020,
    PlColorPrimaries::Apple,
    PlColorPrimaries::Adobe,
    PlColorPrimaries::ProPhoto,
    PlColorPrimaries::Cie1931,
    PlColorPrimaries::DciP3,
    PlColorPrimaries::VGamut,
    PlColorPrimaries::SGamut,
    PlColorPrimaries::DisplayP3,
    PlColorPrimaries::Ebu3213,
    PlColorPrimaries::FilmC,
];

pub const PRIM_TEXT_LIST: &[&str] = &[
    "Automatic (no override)",
    "ITU-R Rec. BT.601 (525-line = NTSC, SMPTE-C)",
    "ITU-R Rec. BT.601 (625-line = PAL, SECAM)",
    "ITU-R Rec. BT.709 (HD), also sRGB",
    "ITU-R Rec. BT.470 M",
    "ITU-R Rec. BT.2020 (UltraHD)",
    "Apple RGB",
    "Adobe RGB (1998)",
    "ProPhoto RGB (ROMM)",
    "CIE 1931 RGB primaries",
    "DCI-P3 (Digital Cinema)",
    "Panasonic V-Gamut (VARICAM)",
    "Sony S-Gamut",
    "Display-P3 (Digital Cinema with D65)",
    "EBU Tech. 3213-E / JEDEC P22 phosphors",
    "Traditional film primaries with Illuminant C",
];

pub const TRC_TEXT: &str = "Override detected display gamma";
pub const TRC_LONGTEXT: &str =
    "Override the auto-detected display gamma / transfer function.";

pub const TRC_VALUES: &[PlColorTransfer] = &[
    PlColorTransfer::Unknown,
    PlColorTransfer::Bt1886,
    PlColorTransfer::Srgb,
    PlColorTransfer::Linear,
    PlColorTransfer::Gamma18,
    PlColorTransfer::Gamma22,
    PlColorTransfer::Gamma28,
    PlColorTransfer::ProPhoto,
    PlColorTransfer::Pq,
    PlColorTransfer::Hlg,
    PlColorTransfer::VLog,
    PlColorTransfer::SLog1,
    PlColorTransfer::SLog2,
];

pub const TRC_TEXT_LIST: &[&str] = &[
    "Automatic (no override)",
    "ITU-R Rec. BT.1886 (CRT emulation + OOTF)",
    "IEC 61966-2-4 sRGB (CRT emulation)",
    "Linear light content",
    "Pure power gamma 1.8",
    "Pure power gamma 2.2",
    "Pure power gamma 2.8",
    "ProPhoto RGB (ROMM)",
    "ITU-R BT.2100 PQ (perceptual quantizer), aka SMPTE ST2084",
    "ITU-R BT.2100 HLG (hybrid log-gamma), aka ARIB STD-B67",
    "Panasonic V-Log (VARICAM)",
    "Sony S-Log1",
    "Sony S-Log2",
];

// ---------------------------------------------------------------------------
// Custom LUT & user shader options
// ---------------------------------------------------------------------------

pub const LUT_FILE_TEXT: &str = "Custom LUT file (.cube)";
pub const LUT_FILE_LONGTEXT: &str =
    "Path to a file containing an Adobe .cube style LUT to apply during rendering.";

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LutMode {
    #[default]
    Disabled = 0,
    Native = 1,
    Linear = 2,
    Conversion = 3,
    Decoding = 4,
    Encoding = 5,
}

pub const LUT_MODE_VALUES: &[LutMode] = &[
    LutMode::Disabled,
    LutMode::Native,
    LutMode::Linear,
    LutMode::Conversion,
    LutMode::Decoding,
    LutMode::Encoding,
];

pub const LUT_MODE_TEXT_LIST: &[&str] = &[
    "None / Disabled",
    "Postprocessing (RGB->RGB)",
    "Postprocessing, linear light (RGB->RGB)",
    "Gamut mapping / tone mapping (RGB->RGB)",
    "Input decoding (e.g. custom YUV->RGB)",
    "Output encoding (e.g. custom RGB->YUV)",
];

pub const LUT_MODE_TEXT: &str = "Custom LUT type";
pub const LUT_MODE_LONGTEXT: &str = "The type of operation this LUT should be used for.";

pub const USER_SHADER_FILE_TEXT: &str = "Custom shader";
pub const USER_SHADER_FILE_LONGTEXT: &str =
    "Path to a file containing a custom user shader, in mpv .hook format.";

// ---------------------------------------------------------------------------
// Display output hint options
// ---------------------------------------------------------------------------

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OutputHint {
    #[default]
    Auto = 0,
    Sdr = 1,
    Hdr10 = 2,
    Hlg = 3,
}

pub const OUTPUT_VALUES: &[OutputHint] = &[
    OutputHint::Auto,
    OutputHint::Sdr,
    OutputHint::Hdr10,
    OutputHint::Hlg,
];

pub const OUTPUT_TEXT: &[&str] = &[
    "Automatic (passthrough)",
    "Standard gamut SDR",
    "HDR10 (BT.2020+PQ)",
    "BT.2020+HLG",
];

pub const OUTPUT_HINT_TEXT: &str = "Display output colorspace";
pub const OUTPUT_HINT_LONGTEXT: &str = "Determines what colorspace to try configuring the display to. Note that the HDR modes require a compatible driver and display.";

// ---------------------------------------------------------------------------
// Tone mapping & gamut mapping options
// ---------------------------------------------------------------------------

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TonemapFunc {
    #[default]
    Auto = 0,
    Clip = 1,
    Bt2390 = 2,
    Reinhard = 3,
    Mobius = 4,
    Hable = 5,
    Gamma = 6,
    Linear = 7,
    Bt2446a = 8,
    Spline = 9,
}

pub const TONE_VALUES: &[TonemapFunc] = &[
    TonemapFunc::Auto,
    TonemapFunc::Clip,
    TonemapFunc::Bt2390,
    TonemapFunc::Reinhard,
    TonemapFunc::Mobius,
    TonemapFunc::Hable,
    TonemapFunc::Gamma,
    TonemapFunc::Linear,
    TonemapFunc::Bt2446a,
    TonemapFunc::Spline,
];

pub const TONE_TEXT: &[&str] = &[
    "Automatic selection (recommended)",
    "Hard clip out-of-range",
    "ITU-R BT.2390 EETF",
    "Reinhard (simple non-linear)",
    "Mobius (linear + knee)",
    "Hable (filmic mapping)",
    "Gamma-Power law",
    "Perceptually linear stretch",
    "ITU-R BT.2446 method A",
    "Single-pivot spline",
];

pub const TONEMAP_FUNC_TEXT: &str = "Tone-mapping function";
pub const TONEMAP_FUNC_LONGTEXT: &str =
    "Algorithm to use when converting from wide gamut to standard gamut, or from HDR to SDR.";

pub const TONEMAP_PARAM_TEXT: &str = "Tone-mapping parameter";
pub const TONEMAP_PARAM_LONGTEXT: &str = "This parameter can be used to tune the tone-mapping curve. Specifics depend on the curve used. If left as 0, the curve's preferred default is used.";

#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GamutMapping {
    #[default]
    Auto = 0,
    Clip = 1,
    Perceptual = 2,
    Relative = 3,
    Saturation = 4,
    Absolute = 5,
    Desaturate = 6,
    Darken = 7,
    Warn = 8,
    Linear = 9,
}

pub const GAMUT_VALUES: &[GamutMapping] = &[
    GamutMapping::Auto,
    GamutMapping::Clip,
    GamutMapping::Perceptual,
    GamutMapping::Relative,
    GamutMapping::Saturation,
    GamutMapping::Absolute,
    GamutMapping::Desaturate,
    GamutMapping::Darken,
    GamutMapping::Warn,
    GamutMapping::Linear,
];

pub const GAMUT_TEXT: &[&str] = &[
    "Automatic selection",
    "Hard clip",
    "Perceptual soft-clip",
    "Relative colorimetric",
    "Saturation mapping",
    "Absolute colorimetric",
    "Colorimetrically desaturate",
    "Darken and clip",
    "Highlight invalid pixels",
    "Linear desaturate",
];

pub const GAMUT_MAPPING_TEXT: &str = "Out-of-gamut handling";
pub const GAMUT_MAPPING_LONGTEXT: &str =
    "How to handle out-of-gamut colors while tone mapping.";

pub const INVERSE_TONEMAPPING_TEXT: &str = "Inverse tone-mapping";
pub const INVERSE_TONEMAPPING_LONGTEXT: &str =
    "Expand SDR signals to HDR (only works for certain curves).";

pub const PEAK_FRAMES_TEXT: &str = "HDR peak detection buffer size";
pub const PEAK_FRAMES_LONGTEXT: &str = "How many input frames to consider when determining the brightness of HDR signals. Higher values result in a slower/smoother response to brightness level changes. Setting this to 0 disables peak detection entirely.";

pub const PEAK_PERIOD_TEXT: &str = "HDR peak detection period";
pub const PEAK_PERIOD_LONGTEXT: &str = "This option enables peak detection with the specified smoothing period. A value of 0.0 disables peak detection. Higher values result in a larger smoothing period which means the detected values will be stable over a longer number of frames, at the cost of responding more slowly to changes in scene brightness";

pub const SCENE_THRESHOLD_TEXT: &str = "HDR peak scene change threshold";
pub const SCENE_THRESHOLD_LONGTEXT: &str = "When using HDR peak detection, this sets a threshold for sudden brightness changes that should be considered as scene changes. This will result in the detected peak being immediately updated to the new value, rather than gradually being adjusted. Setting this to 0 disables this feature.";

pub const SCENE_THRESHOLD_LOW_TEXT: &str = "Scene change lower threshold";
pub const SCENE_THRESHOLD_LOW_LONGTEXT: &str = "When using HDR peak detection, this sets the lower boundary of a brightness change indicating a scene change. Brightness changes between frames that exceed this threshold will begin to be mixed into the detected peak more strongly, bypassing the peak smoothing. Setting this to a negative number disables this logic.";

pub const SCENE_THRESHOLD_HIGH_TEXT: &str = "Scene change upper threshold";
pub const SCENE_THRESHOLD_HIGH_LONGTEXT: &str = "This sets the upper boundary of a brightness change indicating a scene change. Brightness changes that exceed this value will instantly replace the detected peak, bypassing all smoothing. Setting this to a negative number disables this logic.";

pub const CONTRAST_RECOVERY_TEXT: &str = "HDR contrast recovery strength";
pub const CONTRAST_RECOVERY_LONGTEXT: &str = "This sets the strength of the HDR contrast recovery algorithms. Higher values indicate more contrast boosting.";

pub const CONTRAST_SMOOTHNESS_TEXT: &str = "HDR contrast recovery smoothness";
pub const CONTRAST_SMOOTHNESS_LONGTEXT: &str = "This sets the smoothness (lowpass frequency) of the HDR contrast recovery algorithm.";

// ---------------------------------------------------------------------------
// Dithering options
// ---------------------------------------------------------------------------

pub const DITHER_TEXT: &str = "Dithering algorithm";
pub const DITHER_LONGTEXT: &str =
    "The algorithm to use when dithering to a lower bit depth.";

pub const DITHER_VALUES: &[i32] = &[
    -1, // no dithering
    PL_DITHER_BLUE_NOISE,
    PL_DITHER_ORDERED_FIXED,
    PL_DITHER_ORDERED_LUT,
    PL_DITHER_WHITE_NOISE,
];

pub const DITHER_TEXT_LIST: &[&str] = &[
    "Disabled",
    "Blue noise (high quality)",
    "Bayer matrix (ordered dither), 16x16 fixed size (fast)",
    "Bayer matrix (ordered dither), any size",
    "White noise (fast but low quality)",
];

pub const DITHER_SIZE_TEXT: &str = "Dither LUT size (log 2)";
pub const DITHER_SIZE_LONGTEXT: &str = "Controls the size of the dither matrix, as a power of two (e.g. the default of 6 corresponds to a 64x64 matrix). Does not affect all algorithms.";

pub const TEMPORAL_DITHER_TEXT: &str = "Temporal dithering";
pub const TEMPORAL_DITHER_LONGTEXT: &str = "Enables perturbing the dither matrix across frames. This reduces the persistence of dithering artifacts, but can cause flickering on some (cheap) LCD screens.";

pub const DITHER_DEPTH_TEXT: &str = "Dither depth override (0 = auto)";
pub const DITHER_DEPTH_LONGTEXT: &str = "Overrides the detected framebuffer depth. Useful to dither to lower bit depths than otherwise required.";

// ---------------------------------------------------------------------------
// Filter functions & scaler preset definitions
// ---------------------------------------------------------------------------

pub const PL_FILTER_FUNCTION_BOX: PlFilterFunction = PlFilterFunction {
    name: "box",
    radius: 0.5,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_TRIANGLE: PlFilterFunction = PlFilterFunction {
    name: "triangle",
    radius: 1.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_HANN: PlFilterFunction = PlFilterFunction {
    name: "hann",
    radius: 1.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_HAMMING: PlFilterFunction = PlFilterFunction {
    name: "hamming",
    radius: 1.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_WELCH: PlFilterFunction = PlFilterFunction {
    name: "welch",
    radius: 1.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_KAISER: PlFilterFunction = PlFilterFunction {
    name: "kaiser",
    radius: 1.0,
    resizable: false,
    tunable: [true, false],
    params: [2.0, 0.0],
};

pub const PL_FILTER_FUNCTION_BLACKMAN: PlFilterFunction = PlFilterFunction {
    name: "blackman",
    radius: 1.0,
    resizable: false,
    tunable: [true, false],
    params: [0.16, 0.0],
};

pub const PL_FILTER_FUNCTION_GAUSSIAN: PlFilterFunction = PlFilterFunction {
    name: "gaussian",
    radius: 2.0,
    resizable: false,
    tunable: [true, false],
    params: [1.0, 0.0],
};

pub const PL_FILTER_FUNCTION_SINC: PlFilterFunction = PlFilterFunction {
    name: "sinc",
    radius: 1.0,
    resizable: true,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_JINC: PlFilterFunction = PlFilterFunction {
    name: "jinc",
    radius: 1.0,
    resizable: true,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_SPHINX: PlFilterFunction = PlFilterFunction {
    name: "sphinx",
    radius: 1.430_296_7,
    resizable: true,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_BCSPLINE: PlFilterFunction = PlFilterFunction {
    name: "bcspline",
    radius: 2.0,
    resizable: false,
    tunable: [true, true],
    params: [0.5, 0.5],
};

pub const PL_FILTER_FUNCTION_BICUBIC: PlFilterFunction = PlFilterFunction {
    name: "bicubic",
    radius: 2.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_SPLINE16: PlFilterFunction = PlFilterFunction {
    name: "spline16",
    radius: 2.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_SPLINE36: PlFilterFunction = PlFilterFunction {
    name: "spline36",
    radius: 3.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_FUNCTION_SPLINE64: PlFilterFunction = PlFilterFunction {
    name: "spline64",
    radius: 4.0,
    resizable: false,
    tunable: [false, false],
    params: [0.0, 0.0],
};

pub const PL_FILTER_SPLINE16: PlFilterConfig = PlFilterConfig {
    name: "spline16",
    kernel: &PL_FILTER_FUNCTION_SPLINE16,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_SPLINE36: PlFilterConfig = PlFilterConfig {
    name: "spline36",
    kernel: &PL_FILTER_FUNCTION_SPLINE36,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_SPLINE64: PlFilterConfig = PlFilterConfig {
    name: "spline64",
    kernel: &PL_FILTER_FUNCTION_SPLINE64,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_BOX: PlFilterConfig = PlFilterConfig {
    name: "box",
    kernel: &PL_FILTER_FUNCTION_BOX,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_TRIANGLE: PlFilterConfig = PlFilterConfig {
    name: "triangle",
    kernel: &PL_FILTER_FUNCTION_TRIANGLE,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_GAUSSIAN: PlFilterConfig = PlFilterConfig {
    name: "gaussian",
    kernel: &PL_FILTER_FUNCTION_GAUSSIAN,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_SINC: PlFilterConfig = PlFilterConfig {
    name: "sinc",
    kernel: &PL_FILTER_FUNCTION_SINC,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_LANCZOS: PlFilterConfig = PlFilterConfig {
    name: "lanczos",
    kernel: &PL_FILTER_FUNCTION_SINC,
    window: Some(&PL_FILTER_FUNCTION_SINC),
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_GINSENG: PlFilterConfig = PlFilterConfig {
    name: "ginseng",
    kernel: &PL_FILTER_FUNCTION_SINC,
    window: Some(&PL_FILTER_FUNCTION_JINC),
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_EWA_JINC: PlFilterConfig = PlFilterConfig {
    name: "ewa_jinc",
    kernel: &PL_FILTER_FUNCTION_JINC,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: true,
};

pub const PL_FILTER_EWA_LANCZOS: PlFilterConfig = PlFilterConfig {
    name: "ewa_lanczos",
    kernel: &PL_FILTER_FUNCTION_JINC,
    window: Some(&PL_FILTER_FUNCTION_JINC),
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: true,
};

pub const PL_FILTER_EWA_GINSENG: PlFilterConfig = PlFilterConfig {
    name: "ewa_ginseng",
    kernel: &PL_FILTER_FUNCTION_JINC,
    window: Some(&PL_FILTER_FUNCTION_SINC),
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: true,
};

pub const PL_FILTER_EWA_HANN: PlFilterConfig = PlFilterConfig {
    name: "ewa_hann",
    kernel: &PL_FILTER_FUNCTION_JINC,
    window: Some(&PL_FILTER_FUNCTION_HANN),
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: true,
};

pub const PL_FILTER_BICUBIC: PlFilterConfig = PlFilterConfig {
    name: "bicubic",
    kernel: &PL_FILTER_FUNCTION_BICUBIC,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_CATMULL_ROM: PlFilterConfig = PlFilterConfig {
    name: "catmull_rom",
    kernel: &PL_FILTER_FUNCTION_BCSPLINE,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_MITCHELL: PlFilterConfig = PlFilterConfig {
    name: "mitchell",
    kernel: &PL_FILTER_FUNCTION_BCSPLINE,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_ROBIDOUX: PlFilterConfig = PlFilterConfig {
    name: "robidoux",
    kernel: &PL_FILTER_FUNCTION_BCSPLINE,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

pub const PL_FILTER_ROBIDOUXSHARP: PlFilterConfig = PlFilterConfig {
    name: "robidouxsharp",
    kernel: &PL_FILTER_FUNCTION_BCSPLINE,
    window: None,
    clamp: 0.0,
    blur: 1.0,
    taper: 0.0,
    polar: false,
};

/// Scaler preset enum matching the exact C discriminant values in `utils.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScalePreset {
    #[default]
    Builtin = 0,
    Spline16 = 1,
    Spline36 = 2,
    Spline64 = 3,
    Mitchell = 4,
    Bicubic = 5,
    EwaLanczos = 6,
    Nearest = 7,
    Bilinear = 8,
    Gaussian = 9,
    Lanczos = 10,
    Ginseng = 11,
    EwaGinseng = 12,
    EwaHann = 13,
    /// Preserves option order (`SCALE_EWA_HANN + 2` in C).
    CatmullRom = 15,
    Robidoux = 16,
    RobidouxSharp = 17,
    EwaRobidoux = 18,
    EwaRobidouxSharp = 19,
    Sinc = 20,
    EwaJinc = 21,
    Custom = 22,
}

/// Mapping table from `VlcGlScale` to `ScalePreset` (`libplacebo_scale_map`).
pub const LIBPLACEBO_SCALE_MAP: [ScalePreset; 21] = [
    ScalePreset::Builtin,          // VLC_GLSCALE_BUILTIN
    ScalePreset::Spline16,         // VLC_GLSCALE_SPLINE16
    ScalePreset::Spline36,         // VLC_GLSCALE_SPLINE36
    ScalePreset::Spline64,         // VLC_GLSCALE_SPLINE64
    ScalePreset::Mitchell,         // VLC_GLSCALE_MITCHELL
    ScalePreset::Bicubic,          // VLC_GLSCALE_BICUBIC
    ScalePreset::EwaLanczos,       // VLC_GLSCALE_EWA_LANCZOS
    ScalePreset::Nearest,          // VLC_GLSCALE_NEAREST
    ScalePreset::Bilinear,         // VLC_GLSCALE_BILINEAR
    ScalePreset::Gaussian,         // VLC_GLSCALE_GAUSSIAN
    ScalePreset::Lanczos,          // VLC_GLSCALE_LANCZOS
    ScalePreset::Ginseng,          // VLC_GLSCALE_GINSENG
    ScalePreset::EwaGinseng,       // VLC_GLSCALE_EWA_GINSENG
    ScalePreset::EwaHann,          // VLC_GLSCALE_EWA_HANN
    ScalePreset::CatmullRom,       // VLC_GLSCALE_CATMULL_ROM
    ScalePreset::Robidoux,         // VLC_GLSCALE_ROBIDOUX
    ScalePreset::RobidouxSharp,    // VLC_GLSCALE_ROBIDOUXSHARP
    ScalePreset::EwaRobidoux,      // VLC_GLSCALE_EWA_ROBIDOUX
    ScalePreset::EwaRobidouxSharp, // VLC_GLSCALE_EWA_ROBIDOUXSHARP
    ScalePreset::Sinc,             // VLC_GLSCALE_SINC
    ScalePreset::EwaJinc,          // VLC_GLSCALE_EWA_JINC
];

/// Convert a `VlcGlScale` value to the corresponding `ScalePreset`.
pub const fn vlc_glscale_to_placebo(gl_scale: VlcGlScale) -> ScalePreset {
    LIBPLACEBO_SCALE_MAP[gl_scale as usize]
}

pub const SCALE_VALUES: &[ScalePreset] = &[
    ScalePreset::Builtin,
    ScalePreset::Spline16,
    ScalePreset::Spline36,
    ScalePreset::Spline64,
    ScalePreset::Mitchell,
    ScalePreset::Bicubic,
    ScalePreset::EwaLanczos,
    ScalePreset::Nearest,
    ScalePreset::Bilinear,
    ScalePreset::Gaussian,
    ScalePreset::Lanczos,
    ScalePreset::Ginseng,
    ScalePreset::EwaGinseng,
    ScalePreset::EwaHann,
    ScalePreset::CatmullRom,
    ScalePreset::Robidoux,
    ScalePreset::RobidouxSharp,
    ScalePreset::EwaRobidoux,
    ScalePreset::EwaRobidouxSharp,
    ScalePreset::Sinc,
    ScalePreset::EwaJinc,
    ScalePreset::Custom,
];

pub const SCALE_TEXT: &[&str] = &[
    "Built-in / fixed function (fast)",
    "Spline 2 taps",
    "Spline 3 taps (recommended upscaler)",
    "Spline 4 taps",
    "Mitchell-Netravali (recommended downscaler)",
    "Bicubic",
    "Jinc / EWA Lanczos 3 taps (high quality, slow)",
    "Nearest neighbor",
    "Bilinear",
    "Gaussian",
    "Lanczos 3 taps",
    "Ginseng 3 taps",
    "EWA Ginseng",
    "EWA Hann",
    "Catmull-Rom",
    "Robidoux",
    "RobidouxSharp",
    "EWA Robidoux",
    "EWA RobidouxSharp",
    "Unwindowed sinc (clipped)",
    "Unwindowed EWA Jinc (clipped)",
    "Custom (see below)",
];

/// Filter preset configuration lookup array indexed by `ScalePreset as usize` (`scale_config`).
pub const SCALE_CONFIG: [Option<&'static PlFilterConfig>; 23] = [
    None,                              // 0: SCALE_BUILTIN
    Some(&PL_FILTER_SPLINE16),         // 1: SCALE_SPLINE16
    Some(&PL_FILTER_SPLINE36),         // 2: SCALE_SPLINE36
    Some(&PL_FILTER_SPLINE64),         // 3: SCALE_SPLINE64
    Some(&PL_FILTER_MITCHELL),         // 4: SCALE_MITCHELL
    Some(&PL_FILTER_BICUBIC),          // 5: SCALE_BICUBIC
    Some(&PL_FILTER_EWA_LANCZOS),      // 6: SCALE_EWA_LANCZOS
    Some(&PL_FILTER_BOX),              // 7: SCALE_NEAREST
    Some(&PL_FILTER_TRIANGLE),         // 8: SCALE_BILINEAR
    Some(&PL_FILTER_GAUSSIAN),         // 9: SCALE_GAUSSIAN
    Some(&PL_FILTER_LANCZOS),          // 10: SCALE_LANCZOS
    Some(&PL_FILTER_GINSENG),          // 11: SCALE_GINSENG
    Some(&PL_FILTER_EWA_GINSENG),      // 12: SCALE_EWA_GINSENG
    Some(&PL_FILTER_EWA_HANN),         // 13: SCALE_EWA_HANN
    None,                              // 14: reserved gap
    Some(&PL_FILTER_CATMULL_ROM),      // 15: SCALE_CATMULL_ROM
    Some(&PL_FILTER_ROBIDOUX),         // 16: SCALE_ROBIDOUX
    Some(&PL_FILTER_ROBIDOUXSHARP),    // 17: SCALE_ROBIDOUXSHARP
    Some(&PL_FILTER_ROBIDOUX),         // 18: SCALE_EWA_ROBIDOUX
    Some(&PL_FILTER_ROBIDOUXSHARP),    // 19: SCALE_EWA_ROBIDOUXSHARP
    Some(&PL_FILTER_SINC),             // 20: SCALE_SINC
    Some(&PL_FILTER_EWA_JINC),         // 21: SCALE_EWA_JINC
    None,                              // 22: SCALE_CUSTOM
];

/// Look up the `PlFilterConfig` associated with a `ScalePreset`.
pub const fn scale_config_for(preset: ScalePreset) -> Option<&'static PlFilterConfig> {
    SCALE_CONFIG[preset as usize]
}

pub const UPSCALER_PRESET_TEXT: &str = "Upscaler preset";
pub const DOWNSCALER_PRESET_TEXT: &str = "Downscaler preset";
pub const SCALER_PRESET_LONGTEXT: &str = "Choose from one of the built-in scaler presets. If set to custom, you can choose your own combination of kernel/window functions.";

pub const LUT_ENTRIES_TEXT: &str = "Scaler LUT size";
pub const LUT_ENTRIES_LONGTEXT: &str = "Size of the LUT texture used for up/downscalers that require one. Reducing this may boost performance at the cost of quality.";

pub const ANTIRING_TEXT: &str = "Anti-ringing strength";
pub const ANTIRING_LONGTEXT: &str = "Enables anti-ringing for non-polar filters. A value of 1.0 completely removes ringing, a value of 0.0 is a no-op.";

/// Filter kernel/window function selector (`FILTER_*`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FilterFunction {
    #[default]
    None = 0,
    Box = 1,
    Triangle = 2,
    Hann = 3,
    Hamming = 4,
    Welch = 5,
    Kaiser = 6,
    Blackman = 7,
    Gaussian = 8,
    Sinc = 9,
    Jinc = 10,
    Sphinx = 11,
    Bcspline = 12,
    Bicubic = 13,
    Spline16 = 14,
    Spline36 = 15,
    Spline64 = 16,
}

pub const FILTER_VALUES: &[FilterFunction] = &[
    FilterFunction::None,
    FilterFunction::Box,
    FilterFunction::Triangle,
    FilterFunction::Hann,
    FilterFunction::Hamming,
    FilterFunction::Welch,
    FilterFunction::Kaiser,
    FilterFunction::Blackman,
    FilterFunction::Gaussian,
    FilterFunction::Sinc,
    FilterFunction::Jinc,
    FilterFunction::Sphinx,
    FilterFunction::Bcspline,
    FilterFunction::Bicubic,
    FilterFunction::Spline16,
    FilterFunction::Spline36,
    FilterFunction::Spline64,
];

pub const FILTER_TEXT: &[&str] = &[
    "None",
    "Box / Nearest",
    "Triangle / Linear",
    "Hann",
    "Hamming",
    "Welch",
    "Kaiser",
    "Blackman",
    "Gaussian",
    "Sinc",
    "Jinc",
    "Sphinx",
    "BC spline",
    "Bicubic",
    "Spline16",
    "Spline36",
    "Spline64",
];

/// Filter function lookup array indexed by `FilterFunction as usize` (`filter_fun`).
pub const FILTER_FUN: [Option<&'static PlFilterFunction>; 17] = [
    None,
    Some(&PL_FILTER_FUNCTION_BOX),
    Some(&PL_FILTER_FUNCTION_TRIANGLE),
    Some(&PL_FILTER_FUNCTION_HANN),
    Some(&PL_FILTER_FUNCTION_HAMMING),
    Some(&PL_FILTER_FUNCTION_WELCH),
    Some(&PL_FILTER_FUNCTION_KAISER),
    Some(&PL_FILTER_FUNCTION_BLACKMAN),
    Some(&PL_FILTER_FUNCTION_GAUSSIAN),
    Some(&PL_FILTER_FUNCTION_SINC),
    Some(&PL_FILTER_FUNCTION_JINC),
    Some(&PL_FILTER_FUNCTION_SPHINX),
    Some(&PL_FILTER_FUNCTION_BCSPLINE),
    Some(&PL_FILTER_FUNCTION_BICUBIC),
    Some(&PL_FILTER_FUNCTION_SPLINE16),
    Some(&PL_FILTER_FUNCTION_SPLINE36),
    Some(&PL_FILTER_FUNCTION_SPLINE64),
];

/// Look up the `PlFilterFunction` associated with a `FilterFunction`.
pub const fn filter_function_for(func: FilterFunction) -> Option<&'static PlFilterFunction> {
    FILTER_FUN[func as usize]
}

pub const KERNEL_TEXT: &str = "Kernel function";
pub const KERNEL_LONGTEXT: &str = "Main function defining the filter kernel.";

pub const WINDOW_TEXT: &str = "Window function";
pub const WINDOW_LONGTEXT: &str = "Window the kernel by an additional function. (Optional)";

pub const CLAMP_TEXT: &str = "Clamping coefficient";
pub const CLAMP_LONGTEXT: &str = "If 1.0, clamp the kernel to only allow non-negative coefficients. If 0.0, no clamping is performed. Values in between are linear.";

pub const BLUR_TEXT: &str = "Blur/Sharpen coefficient";
pub const BLUR_LONGTEXT: &str = "If 1.0, no change is performed. Values below 1.0 sharpen/narrow the kernel, values above 1.0 blur/widen the kernel. Avoid setting too low values!";

pub const TAPER_TEXT: &str = "Taper width";
pub const TAPER_LONGTEXT: &str = "Taper the kernel - all inputs within the range [0, taper] will return 1.0, and the rest of the kernel is squished into (taper, radius].";

pub const POLAR_TEXT: &str = "Use as EWA / Polar filter";
pub const POLAR_LONGTEXT: &str = "EWA/Polar filters are much slower but higher quality. Not all functions are good candidates. It's recommended to use jinc as the kernel.";

// ---------------------------------------------------------------------------
// Debanding & advanced rendering options
// ---------------------------------------------------------------------------

pub const DEBAND_TEXT: &str = "Enable debanding";
pub const DEBAND_LONGTEXT: &str = "Turns on the debanding step. This algorithm can be further tuned with the iterations and grain options.";

pub const DEBAND_ITER_TEXT: &str = "Debanding iterations";
pub const DEBAND_ITER_LONGTEXT: &str = "The number of debanding steps to perform per sample. Each step reduces a bit more banding, but takes time to compute. Note that the strength of each step falls off very quickly, so high numbers (>4) are practically useless. A value of 0 is a no-op.";

pub const DEBAND_THRESH_TEXT: &str = "Gradient threshold";
pub const DEBAND_THRESH_LONGTEXT: &str = "The debanding filter's cut-off threshold. Higher numbers increase the debanding strength dramatically, but progressively diminish image details.";

pub const DEBAND_RADIUS_TEXT: &str = "Search radius";
pub const DEBAND_RADIUS_LONGTEXT: &str = "The debanding filter's initial radius. The radius increases linearly for each iteration. A higher radius will find more gradients, but a lower radius will smooth more aggressively.";

pub const DEBAND_GRAIN_TEXT: &str = "Grain strength";
pub const DEBAND_GRAIN_LONGTEXT: &str = "Add some extra noise to the image. This significantly helps cover up remaining quantization artifacts. Higher numbers add more noise.";

pub const SIGMOID_TEXT: &str = "Use sigmoidization when upscaling";
pub const SIGMOID_LONGTEXT: &str = "If true, sigmoidizes the signal before upscaling. This helps prevent ringing artifacts. Not always in effect, even if enabled.";

pub const SIGMOID_CENTER_TEXT: &str = "Sigmoid center";
pub const SIGMOID_CENTER_LONGTEXT: &str = "The center (bias) of the sigmoid curve.";

pub const SIGMOID_SLOPE_TEXT: &str = "Sigmoid slope";
pub const SIGMOID_SLOPE_LONGTEXT: &str = "The slope (steepness) of the sigmoid curve.";

pub const POLAR_CUTOFF_TEXT: &str = "Cut-off value for polar samplers";
pub const POLAR_CUTOFF_LONGTEXT: &str = "As a micro-optimization, all samples with a weight below this value will be ignored. This reduces the need to perform unnecessary work that doesn't noticeably change the resulting image. Setting it to a value of 0.0 disables this optimization.";

pub const SKIP_AA_TEXT: &str = "Disable anti-aliasing when downscaling";
pub const SKIP_AA_LONGTEXT: &str = "This will result in moiré artifacts and nasty, jagged pixels when downscaling, except for some very limited special cases (e.g. bilinear downsampling to exactly 0.5x). Significantly speeds up downscaling with high downscaling ratios.";

pub const OVERLAY_DIRECT_TEXT: &str = "Force GPU built-in sampling for overlay textures";
pub const OVERLAY_DIRECT_LONGTEXT: &str = "Normally, the configured up/downscalers will be used when overlay textures (such as subtitles) need to be scaled up or down. Enabling this option overrides this behavior and forces overlay textures to go through the GPU's built-in sampling instead (typically bilinear).";

pub const DISABLE_LINEAR_TEXT: &str = "Don't linearize before scaling";
pub const DISABLE_LINEAR_LONGTEXT: &str = "Normally, the image is converted to linear light before scaling (under certain conditions). Enabling this option disables this behavior.";

pub const FORCE_GENERAL_TEXT: &str = "Force the use of general-purpose scalers";
pub const FORCE_GENERAL_LONGTEXT: &str = "Normally, certain special scalers will be replaced by faster versions instead of going through the general scaler architecture. Enabling this option disables these optimizations.";

pub const DELAYED_PEAK_TEXT: &str = "Allow delaying peak detection by up to one frame";
pub const DELAYED_PEAK_LONGTEXT: &str = "In some cases, peak detection may be more convenient to compute if the results are delayed by a frame. When this option is disabled, libplacebo will use an indirect buffer simply to force peak detection results to be up-to-date. Enabling it allows skipping this indirection in order to improve performance at the cost of some potentially noticeable brightness flickering immediately after a scene change.";

// ---------------------------------------------------------------------------
// Option registration macro expansion (`add_placebo_color_map_opts`)
// ---------------------------------------------------------------------------

/// Typed representation of a VLC module configuration option entry produced
/// by `add_placebo_color_map_opts(prefix)`.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaceboOptionSpec {
    Integer {
        name: String,
        default: i64,
        text: &'static str,
        longtext: &'static str,
        choices: Vec<(i64, &'static str)>,
    },
    Float {
        name: String,
        default: f32,
        text: &'static str,
        longtext: &'static str,
    },
    Bool {
        name: String,
        default: bool,
        text: &'static str,
        longtext: &'static str,
    },
    ObsoleteInteger {
        name: String,
        since: &'static str,
    },
}

impl fmt::Display for PlaceboOptionSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer { name, default, .. } => write!(f, "{name} (int, default={default})"),
            Self::Float { name, default, .. } => write!(f, "{name} (float, default={default})"),
            Self::Bool { name, default, .. } => write!(f, "{name} (bool, default={default})"),
            Self::ObsoleteInteger { name, since } => {
                write!(f, "{name} (obsolete int since {since})")
            }
        }
    }
}

/// Rust equivalent of the `add_placebo_color_map_opts(prefix)` C macro.
///
/// Produces the exact ordered sequence of active and obsolete color-mapping
/// configuration options for a given module prefix (e.g. `"pl"` or `"gl"`).
pub fn add_placebo_color_map_opts(prefix: &str) -> Vec<PlaceboOptionSpec> {
    let gamut_choices = GAMUT_VALUES
        .iter()
        .zip(GAMUT_TEXT.iter())
        .map(|(&val, &label)| (val as i64, label))
        .collect();

    let tone_choices = TONE_VALUES
        .iter()
        .zip(TONE_TEXT.iter())
        .map(|(&val, &label)| (val as i64, label))
        .collect();

    vec![
        PlaceboOptionSpec::Integer {
            name: format!("{prefix}-gamut-mapping"),
            default: GamutMapping::Auto as i64,
            text: GAMUT_MAPPING_TEXT,
            longtext: GAMUT_MAPPING_LONGTEXT,
            choices: gamut_choices,
        },
        PlaceboOptionSpec::ObsoleteInteger {
            name: format!("{prefix}-gamut-mode"),
            since: "4.0.0",
        },
        PlaceboOptionSpec::ObsoleteInteger {
            name: format!("{prefix}-rendering-intent"),
            since: "4.0.0",
        },
        PlaceboOptionSpec::Integer {
            name: format!("{prefix}-tone-mapping-function"),
            default: TonemapFunc::Auto as i64,
            text: TONEMAP_FUNC_TEXT,
            longtext: TONEMAP_FUNC_LONGTEXT,
            choices: tone_choices,
        },
        PlaceboOptionSpec::Float {
            name: format!("{prefix}-tone-mapping-param"),
            default: PL_COLOR_MAP_DEFAULT_PARAMS.tone_mapping_param,
            text: TONEMAP_PARAM_TEXT,
            longtext: TONEMAP_PARAM_LONGTEXT,
        },
        PlaceboOptionSpec::ObsoleteInteger {
            name: format!("{prefix}-tone-mapping-mode"),
            since: "4.0.0",
        },
        PlaceboOptionSpec::Bool {
            name: format!("{prefix}-inverse-tone-mapping"),
            default: false,
            text: INVERSE_TONEMAPPING_TEXT,
            longtext: INVERSE_TONEMAPPING_LONGTEXT,
        },
        PlaceboOptionSpec::ObsoleteInteger {
            name: format!("{prefix}-crosstalk"),
            since: "4.0.0",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_table_lengths_match() {
        assert_eq!(PRIM_VALUES.len(), PRIM_TEXT_LIST.len());
        assert_eq!(TRC_VALUES.len(), TRC_TEXT_LIST.len());
        assert_eq!(LUT_MODE_VALUES.len(), LUT_MODE_TEXT_LIST.len());
        assert_eq!(OUTPUT_VALUES.len(), OUTPUT_TEXT.len());
        assert_eq!(TONE_VALUES.len(), TONE_TEXT.len());
        assert_eq!(GAMUT_VALUES.len(), GAMUT_TEXT.len());
        assert_eq!(DITHER_VALUES.len(), DITHER_TEXT_LIST.len());
        assert_eq!(SCALE_VALUES.len(), SCALE_TEXT.len());
        assert_eq!(FILTER_VALUES.len(), FILTER_TEXT.len());
        assert_eq!(FILTER_VALUES.len(), FILTER_FUN.len());
    }

    #[test]
    fn scale_enum_gap_and_glscale_mapping() {
        assert_eq!(ScalePreset::EwaHann as i32, 13);
        assert_eq!(ScalePreset::CatmullRom as i32, 15);
        assert_eq!(ScalePreset::Custom as i32, 22);

        assert!(scale_config_for(ScalePreset::Builtin).is_none());
        assert!(scale_config_for(ScalePreset::Custom).is_none());
        assert!(SCALE_CONFIG[14].is_none());

        assert_eq!(
            scale_config_for(ScalePreset::CatmullRom).map(|c| c.name),
            Some("catmull_rom")
        );
        assert_eq!(
            scale_config_for(ScalePreset::EwaLanczos).map(|c| c.polar),
            Some(true)
        );
        assert_eq!(
            vlc_glscale_to_placebo(VlcGlScale::CatmullRom),
            ScalePreset::CatmullRom
        );
        assert_eq!(
            vlc_glscale_to_placebo(VlcGlScale::EwaJinc),
            ScalePreset::EwaJinc
        );
    }

    #[test]
    fn filter_function_lookup_matches_expected_kernels() {
        assert!(filter_function_for(FilterFunction::None).is_none());
        assert_eq!(
            filter_function_for(FilterFunction::Jinc).map(|f| (f.name, f.resizable)),
            Some(("jinc", true))
        );
        assert_eq!(
            filter_function_for(FilterFunction::Spline36).map(|f| f.radius),
            Some(3.0)
        );
    }

    #[test]
    fn add_placebo_color_map_opts_generates_expected_entries() {
        let opts = add_placebo_color_map_opts("pl");
        assert_eq!(opts.len(), 8);

        match &opts[0] {
            PlaceboOptionSpec::Integer {
                name,
                default,
                choices,
                ..
            } => {
                assert_eq!(name, "pl-gamut-mapping");
                assert_eq!(*default, GamutMapping::Auto as i64);
                assert_eq!(choices.len(), GAMUT_VALUES.len());
            }
            other => panic!("unexpected first option: {other:?}"),
        }

        match &opts[3] {
            PlaceboOptionSpec::Integer {
                name,
                default,
                choices,
                ..
            } => {
                assert_eq!(name, "pl-tone-mapping-function");
                assert_eq!(*default, TonemapFunc::Auto as i64);
                assert_eq!(choices.len(), TONE_VALUES.len());
            }
            other => panic!("unexpected tone-mapping option: {other:?}"),
        }

        assert!(matches!(
            &opts[6],
            PlaceboOptionSpec::Bool { name, default: false, .. } if name == "pl-inverse-tone-mapping"
        ));
        assert!(matches!(
            &opts[7],
            PlaceboOptionSpec::ObsoleteInteger { name, since: "4.0.0" } if name == "pl-crosstalk"
        ));
    }
}
