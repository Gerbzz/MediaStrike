//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/display.c`.
//!
//! Copyright © 2021 Niklas Haas (upstream VLC C implementation)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::HashMap;
use std::fs;

use crate::prelude::*;

/// Default libplacebo API version targeted by this port (`PL_API_VER`).
pub const DEFAULT_PL_API_VER: u32 = 320;

/// FourCC codec constants used by `modules/video_output/libplacebo/display.c`.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"XRGB");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");

/// Hard-coded list of supported non-planar subtitle chromas (`subfmts[]`).
pub const SUBPICTURE_CHROMAS: [VlcFourcc; 8] = [
    VLC_CODEC_RGBA,
    VLC_CODEC_BGRA,
    VLC_CODEC_RGB555LE,
    VLC_CODEC_RGB565LE,
    VLC_CODEC_RGB24,
    VLC_CODEC_XRGB,
    VLC_CODEC_RGB233,
    VLC_CODEC_GREY,
];

/// Module option labels matching upstream `display.c`.
pub const PROVIDER_TEXT: &str = "GPU instance provider";
pub const PROVIDER_LONGTEXT: &str = "Extension which provides the GPU instance to use.";

/// Output colorspace hint modes (`OUTPUT_*` in `utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum OutputHint {
    #[default]
    Auto = 0,
    Sdr = 1,
    Hdr10 = 2,
    Hlg = 3,
}

impl OutputHint {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Sdr,
            2 => Self::Hdr10,
            3 => Self::Hlg,
            _ => Self::Auto,
        }
    }
}

/// Custom `.cube` LUT application modes (`LUT_*` in `utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum LutMode {
    #[default]
    Disabled = 0,
    Native = 1,
    Linear = 2,
    Conversion = 3,
    Decoding = 4,
    Encoding = 5,
}

impl LutMode {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Native,
            2 => Self::Linear,
            3 => Self::Conversion,
            4 => Self::Decoding,
            5 => Self::Encoding,
            _ => Self::Disabled,
        }
    }
}

/// libplacebo LUT conversion type (`enum pl_lut_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlLutType {
    #[default]
    Unknown,
    Native,
    Normalized,
    Conversion,
}

/// Color primaries (`enum pl_color_primaries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PlColorPrimaries {
    #[default]
    Unknown = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt470m = 4,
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

impl PlColorPrimaries {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Bt601_525,
            2 => Self::Bt601_625,
            3 => Self::Bt709,
            4 => Self::Bt470m,
            5 => Self::Bt2020,
            6 => Self::Apple,
            7 => Self::Adobe,
            8 => Self::ProPhoto,
            9 => Self::Cie1931,
            10 => Self::DciP3,
            11 => Self::VGamut,
            12 => Self::SGamut,
            13 => Self::DisplayP3,
            14 => Self::Ebu3213,
            15 => Self::FilmC,
            _ => Self::Unknown,
        }
    }
}

/// Color transfer characteristics (`enum pl_color_transfer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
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

impl PlColorTransfer {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Bt1886,
            2 => Self::Srgb,
            3 => Self::Linear,
            4 => Self::Gamma18,
            5 => Self::Gamma22,
            6 => Self::Gamma28,
            7 => Self::ProPhoto,
            8 => Self::Pq,
            9 => Self::Hlg,
            10 => Self::VLog,
            11 => Self::SLog1,
            12 => Self::SLog2,
            _ => Self::Unknown,
        }
    }
}

/// Chroma sample location (`enum pl_chroma_location`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlChromaLocation {
    #[default]
    Unknown,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

/// Returns `(shift_x, shift_y)` matching `pl_chroma_location_offset`.
pub const fn pl_chroma_location_offset(loc: PlChromaLocation) -> (f32, f32) {
    match loc {
        PlChromaLocation::Unknown | PlChromaLocation::Center => (0.0, 0.0),
        PlChromaLocation::Left => (-0.5, 0.0),
        PlChromaLocation::TopLeft => (-0.5, -0.5),
        PlChromaLocation::TopCenter => (0.0, -0.5),
        PlChromaLocation::BottomLeft => (-0.5, 0.5),
        PlChromaLocation::BottomCenter => (0.0, 0.5),
    }
}

/// Rotation angles (`pl_rotation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlRotation {
    #[default]
    Rot0 = 0,
    Rot90 = 1,
    Rot180 = 2,
    Rot270 = 3,
}

/// VLC video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    HFlipped,
    VFlipped,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Dithering methods (`enum pl_dither_method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PlDitherMethod {
    #[default]
    BlueNoise = 0,
    OrderedFixed = 1,
    OrderedLut = 2,
    WhiteNoise = 3,
}

impl PlDitherMethod {
    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            0 => Some(Self::BlueNoise),
            1 => Some(Self::OrderedFixed),
            2 => Some(Self::OrderedLut),
            3 => Some(Self::WhiteNoise),
            _ => None,
        }
    }
}

/// Scaler preset indices (`SCALE_*` in `utils.h`, preserving upstream integer gaps).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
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
    // SCALE_CATMULL_ROM = SCALE_EWA_HANN + 2 in upstream utils.h
    CatmullRom = 15,
    Robidoux = 16,
    RobidouxSharp = 17,
    EwaRobidoux = 18,
    EwaRobidouxSharp = 19,
    Sinc = 20,
    EwaJinc = 21,
    Custom = 22,
}

impl ScalePreset {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Spline16,
            2 => Self::Spline36,
            3 => Self::Spline64,
            4 => Self::Mitchell,
            5 => Self::Bicubic,
            6 => Self::EwaLanczos,
            7 => Self::Nearest,
            8 => Self::Bilinear,
            9 => Self::Gaussian,
            10 => Self::Lanczos,
            11 => Self::Ginseng,
            12 => Self::EwaGinseng,
            13 => Self::EwaHann,
            15 => Self::CatmullRom,
            16 => Self::Robidoux,
            17 => Self::RobidouxSharp,
            18 => Self::EwaRobidoux,
            19 => Self::EwaRobidouxSharp,
            20 => Self::Sinc,
            21 => Self::EwaJinc,
            22 => Self::Custom,
            _ => Self::Builtin,
        }
    }
}

/// Filter kernel / window functions (`FILTER_*` in `utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum FilterKernel {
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
    BcSpline = 12,
    Bicubic = 13,
    Spline16 = 14,
    Spline36 = 15,
    Spline64 = 16,
}

impl FilterKernel {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Box,
            2 => Self::Triangle,
            3 => Self::Hann,
            4 => Self::Hamming,
            5 => Self::Welch,
            6 => Self::Kaiser,
            7 => Self::Blackman,
            8 => Self::Gaussian,
            9 => Self::Sinc,
            10 => Self::Jinc,
            11 => Self::Sphinx,
            12 => Self::BcSpline,
            13 => Self::Bicubic,
            14 => Self::Spline16,
            15 => Self::Spline36,
            16 => Self::Spline64,
            _ => Self::None,
        }
    }

    pub fn into_option(self) -> Option<Self> {
        match self {
            Self::None => None,
            other => Some(other),
        }
    }
}

/// Gamut mapping modes (`GAMUT_*` in `utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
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

impl GamutMapping {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Clip,
            2 => Self::Perceptual,
            3 => Self::Relative,
            4 => Self::Saturation,
            5 => Self::Absolute,
            6 => Self::Desaturate,
            7 => Self::Darken,
            8 => Self::Warn,
            9 => Self::Linear,
            _ => Self::Auto,
        }
    }
}

/// Tone-mapping function modes (`TONEMAP_*` in `utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum ToneMapping {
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

impl ToneMapping {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Clip,
            2 => Self::Bt2390,
            3 => Self::Reinhard,
            4 => Self::Mobius,
            5 => Self::Hable,
            6 => Self::Gamma,
            7 => Self::Linear,
            8 => Self::Bt2446a,
            9 => Self::Spline,
            _ => Self::Auto,
        }
    }
}

/// Overlay blending mode (`enum pl_overlay_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlOverlayMode {
    #[default]
    Normal,
    Monochrome,
}

/// Floating-point 2D rectangle (`struct pl_rect2df`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlRect2df {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Bit depth encoding descriptor (`struct pl_bit_encoding`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlBitEncoding {
    pub sample_depth: i32,
    pub color_depth: i32,
    pub bit_shift: i32,
}

impl Default for PlBitEncoding {
    fn default() -> Self {
        Self {
            sample_depth: 8,
            color_depth: 8,
            bit_shift: 0,
        }
    }
}

/// CIE xy chromaticity pair.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlChromaticity {
    pub x: f32,
    pub y: f32,
}

/// Display primaries (`struct pl_raw_primaries`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlPrimaries {
    pub red: PlChromaticity,
    pub green: PlChromaticity,
    pub blue: PlChromaticity,
    pub white: PlChromaticity,
}

/// HDR static/dynamic metadata (`struct pl_hdr_metadata`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlHdrMetadata {
    pub prim: PlPrimaries,
    pub min_luma: f32,
    pub max_luma: f32,
    pub max_cll: f32,
    pub max_fall: f32,
}

/// Colorspace descriptor (`struct pl_color_space`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlColorSpace {
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub hdr: PlHdrMetadata,
}

/// Color representation descriptor (`struct pl_color_repr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PlColorRepr {
    pub bits: PlBitEncoding,
    pub full_range: bool,
}

/// ICC profile payload + computed signature (`struct pl_icc_profile`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlIccProfile {
    pub data: Vec<u8>,
    pub signature: u64,
}

/// Computes a deterministic 64-bit signature for ICC profile bytes (`pl_icc_profile_compute_signature`).
pub fn pl_icc_profile_compute_signature(data: &[u8]) -> u64 {
    if data.is_empty() {
        return 0;
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    // Guarantee non-zero signature for non-empty profiles (display.c checks `!target.profile.signature`).
    if hash == 0 { 1 } else { hash }
}

/// Scaler filter configuration (`struct pl_filter_config`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlFilterConfig {
    pub kernel: Option<FilterKernel>,
    pub window: Option<FilterKernel>,
    pub clamp: f32,
    pub blur: f32,
    pub taper: f32,
    pub polar: bool,
}

impl Default for PlFilterConfig {
    fn default() -> Self {
        Self {
            kernel: None,
            window: None,
            clamp: 0.0,
            blur: 1.0,
            taper: 0.0,
            polar: false,
        }
    }
}

/// Maps a built-in `ScalePreset` to its `PlFilterConfig` (`scale_config[]` in `utils.h`).
pub fn scale_config_for_preset(preset: ScalePreset) -> Option<PlFilterConfig> {
    let mk = |kernel: FilterKernel, window: Option<FilterKernel>, polar: bool| PlFilterConfig {
        kernel: Some(kernel),
        window,
        clamp: 0.0,
        blur: 1.0,
        taper: 0.0,
        polar,
    };
    match preset {
        ScalePreset::Builtin | ScalePreset::Custom => None,
        ScalePreset::Spline16 => Some(mk(FilterKernel::Spline16, None, false)),
        ScalePreset::Spline36 => Some(mk(FilterKernel::Spline36, None, false)),
        ScalePreset::Spline64 => Some(mk(FilterKernel::Spline64, None, false)),
        ScalePreset::Nearest => Some(mk(FilterKernel::Box, None, false)),
        ScalePreset::Bilinear => Some(mk(FilterKernel::Triangle, None, false)),
        ScalePreset::Gaussian => Some(mk(FilterKernel::Gaussian, None, false)),
        ScalePreset::Sinc => Some(mk(FilterKernel::Sinc, None, false)),
        ScalePreset::Lanczos => Some(mk(FilterKernel::Sinc, Some(FilterKernel::Sinc), false)),
        ScalePreset::Ginseng => Some(mk(FilterKernel::Sinc, Some(FilterKernel::Jinc), false)),
        ScalePreset::EwaJinc => Some(mk(FilterKernel::Jinc, None, true)),
        ScalePreset::EwaLanczos => Some(mk(FilterKernel::Jinc, Some(FilterKernel::Jinc), true)),
        ScalePreset::EwaGinseng => Some(mk(FilterKernel::Jinc, Some(FilterKernel::Sinc), true)),
        ScalePreset::EwaHann => Some(mk(FilterKernel::Jinc, Some(FilterKernel::Hann), true)),
        ScalePreset::Bicubic => Some(mk(FilterKernel::Bicubic, None, false)),
        ScalePreset::CatmullRom => Some(mk(FilterKernel::BcSpline, None, false)),
        ScalePreset::Mitchell => Some(mk(FilterKernel::BcSpline, None, false)),
        ScalePreset::Robidoux => Some(mk(FilterKernel::BcSpline, None, false)),
        ScalePreset::RobidouxSharp => Some(mk(FilterKernel::BcSpline, None, false)),
        ScalePreset::EwaRobidoux => Some(mk(FilterKernel::BcSpline, None, true)),
        ScalePreset::EwaRobidouxSharp => Some(mk(FilterKernel::BcSpline, None, true)),
    }
}

/// Debanding parameters (`struct pl_deband_params`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlDebandParams {
    pub iterations: i32,
    pub threshold: f32,
    pub radius: f32,
    pub grain: f32,
}

impl Default for PlDebandParams {
    fn default() -> Self {
        Self {
            iterations: 1,
            threshold: 4.0,
            radius: 16.0,
            grain: 6.0,
        }
    }
}

/// Sigmoidization parameters (`struct pl_sigmoid_params`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlSigmoidParams {
    pub center: f32,
    pub slope: f32,
}

impl Default for PlSigmoidParams {
    fn default() -> Self {
        Self {
            center: 0.75,
            slope: 6.5,
        }
    }
}

/// Color mapping parameters (`struct pl_color_map_params`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlColorMapParams {
    pub gamut_mapping: GamutMapping,
    pub tone_mapping_function: ToneMapping,
    pub tone_mapping_param: f32,
    pub inverse_tone_mapping: bool,
    pub contrast_recovery: f32,
    pub contrast_smoothness: f32,
}

impl Default for PlColorMapParams {
    fn default() -> Self {
        Self {
            gamut_mapping: GamutMapping::Auto,
            tone_mapping_function: ToneMapping::Auto,
            tone_mapping_param: 0.0,
            inverse_tone_mapping: false,
            contrast_recovery: 0.30,
            contrast_smoothness: 3.5,
        }
    }
}

/// Dithering parameters (`struct pl_dither_params`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlDitherParams {
    pub method: PlDitherMethod,
    pub lut_size: i32,
    pub temporal: bool,
}

impl Default for PlDitherParams {
    fn default() -> Self {
        Self {
            method: PlDitherMethod::BlueNoise,
            lut_size: 6,
            temporal: false,
        }
    }
}

/// HDR peak detection parameters (`struct pl_peak_detect_params`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PlPeakDetectParams {
    pub smoothing_period: f32,
    pub scene_threshold_low: f32,
    pub scene_threshold_high: f32,
    pub allow_delayed: bool,
}

impl Default for PlPeakDetectParams {
    fn default() -> Self {
        Self {
            smoothing_period: 100.0,
            scene_threshold_low: 5.5,
            scene_threshold_high: 10.0,
            allow_delayed: false,
        }
    }
}

/// Parsed Adobe `.cube` LUT (`struct pl_custom_lut`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlCustomLut {
    pub title: Option<String>,
    pub size_1d: Option<usize>,
    pub size_3d: Option<usize>,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub table: Vec<[f32; 3]>,
}

/// Parses an Adobe `.cube` LUT file (`pl_lut_parse_cube`).
pub fn parse_cube_lut(raw: &[u8]) -> VlcResult<PlCustomLut> {
    let text = std::str::from_utf8(raw)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in .cube LUT: {e}")))?;

    let mut title = None;
    let mut size_1d = None;
    let mut size_3d = None;
    let mut domain_min = [0.0f32, 0.0, 0.0];
    let mut domain_max = [1.0f32, 1.0, 1.0];
    let mut table = Vec::new();

    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(first) = parts.next() else {
            continue;
        };
        match first {
            "TITLE" => {
                let rest = line["TITLE".len()..].trim().trim_matches('"').to_string();
                title = Some(rest);
            }
            "LUT_1D_SIZE" => {
                let sz: usize = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| VlcError::InvalidArg("invalid LUT_1D_SIZE".into()))?;
                if !(2..=65536).contains(&sz) {
                    return Err(VlcError::InvalidArg("LUT_1D_SIZE out of bounds".into()));
                }
                size_1d = Some(sz);
            }
            "LUT_3D_SIZE" => {
                let sz: usize = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| VlcError::InvalidArg("invalid LUT_3D_SIZE".into()))?;
                if !(2..=256).contains(&sz) {
                    return Err(VlcError::InvalidArg("LUT_3D_SIZE out of bounds".into()));
                }
                size_3d = Some(sz);
            }
            "DOMAIN_MIN" => {
                domain_min = parse_vec3(parts)?;
            }
            "DOMAIN_MAX" => {
                domain_max = parse_vec3(parts)?;
            }
            "LUT_1D_INPUT_RANGE" => {}
            _ => {
                let r: f32 = first
                    .parse()
                    .map_err(|_| VlcError::InvalidArg(format!("unexpected LUT token: {first}")))?;
                let g: f32 = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| VlcError::InvalidArg("missing G LUT entry".into()))?;
                let b: f32 = parts
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| VlcError::InvalidArg("missing B LUT entry".into()))?;
                table.push([r, g, b]);
            }
        }
    }

    let expected = match (size_1d, size_3d) {
        (Some(n), None) => n,
        (None, Some(n)) => n * n * n,
        _ => return Err(VlcError::InvalidArg("missing or ambiguous LUT size".into())),
    };

    if table.len() != expected {
        return Err(VlcError::InvalidArg(format!(
            "LUT entry count {} does not match declared size {}",
            table.len(),
            expected
        )));
    }

    Ok(PlCustomLut {
        title,
        size_1d,
        size_3d,
        domain_min,
        domain_max,
        table,
    })
}

fn parse_vec3<'a>(mut parts: impl Iterator<Item = &'a str>) -> VlcResult<[f32; 3]> {
    let x = parts
        .next()
        .and_then(|s| s.parse::<f32>().ok())
        .ok_or_else(|| VlcError::InvalidArg("invalid vec3 x".into()))?;
    let y = parts
        .next()
        .and_then(|s| s.parse::<f32>().ok())
        .ok_or_else(|| VlcError::InvalidArg("invalid vec3 y".into()))?;
    let z = parts
        .next()
        .and_then(|s| s.parse::<f32>().ok())
        .ok_or_else(|| VlcError::InvalidArg("invalid vec3 z".into()))?;
    Ok([x, y, z])
}

/// Parsed mpv `.hook` user shader (`struct pl_hook`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlUserHook {
    pub hooks: Vec<String>,
    pub description: Option<String>,
    pub source_len: usize,
}

/// Parses an mpv user shader (`pl_mpv_user_shader_parse`).
pub fn parse_mpv_user_shader(raw: &[u8]) -> VlcResult<PlUserHook> {
    let text = std::str::from_utf8(raw)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in user shader: {e}")))?;
    let mut hooks = Vec::new();
    let mut description = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("//!HOOK") {
            let stage = rest.trim();
            if !stage.is_empty() {
                hooks.push(stage.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("//!DESC") {
            if description.is_none() {
                description = Some(rest.trim().to_string());
            }
        }
    }
    if hooks.is_empty() {
        return Err(VlcError::InvalidArg(
            "mpv user shader must declare at least one //!HOOK directive".into(),
        ));
    }
    Ok(PlUserHook {
        hooks,
        description,
        source_len: raw.len(),
    })
}

/// Full libplacebo renderer parameter set (`struct pl_render_params`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlRenderParams {
    pub upscaler: Option<PlFilterConfig>,
    pub downscaler: Option<PlFilterConfig>,
    pub deband_params: Option<PlDebandParams>,
    pub sigmoid_params: Option<PlSigmoidParams>,
    pub color_map_params: PlColorMapParams,
    pub dither_params: Option<PlDitherParams>,
    pub peak_detect_params: Option<PlPeakDetectParams>,
    pub lut: Option<PlCustomLut>,
    pub lut_type: PlLutType,
    pub hooks: Vec<PlUserHook>,
    pub lut_entries: i32,
    pub antiringing_strength: f32,
    pub skip_anti_aliasing: bool,
    pub polar_cutoff: f32,
    pub disable_linear_scaling: bool,
    pub disable_builtin_scalers: bool,
    pub allow_delayed_peak_detect: bool,
}

impl Default for PlRenderParams {
    fn default() -> Self {
        Self {
            upscaler: None,
            downscaler: None,
            deband_params: None,
            sigmoid_params: Some(PlSigmoidParams::default()),
            color_map_params: PlColorMapParams::default(),
            dither_params: Some(PlDitherParams::default()),
            peak_detect_params: None,
            lut: None,
            lut_type: PlLutType::Unknown,
            hooks: Vec::new(),
            lut_entries: 64,
            antiringing_strength: 0.0,
            skip_anti_aliasing: false,
            polar_cutoff: 0.001,
            disable_linear_scaling: false,
            disable_builtin_scalers: false,
            allow_delayed_peak_detect: false,
        }
    }
}

/// Dolby Vision per-frame metadata (`struct pl_dovi_metadata`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlDoviMetadata {
    pub rpu_present: bool,
    pub min_pq: u16,
    pub max_pq: u16,
    pub l2_trim_present: bool,
}

/// GPU texture handle (`pl_tex`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlTex {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub clear_color: Option<[f32; 4]>,
    pub uploaded_bytes: usize,
}

/// Single image plane descriptor (`struct pl_plane`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlPlane {
    pub texture: Option<PlTex>,
    pub components: u8,
    pub shift_x: f32,
    pub shift_y: f32,
}

/// Plane upload data (`struct pl_plane_data`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlPlaneData {
    pub width: u32,
    pub height: u32,
    pub row_stride: usize,
    pub pixel_stride: usize,
    pub chroma: VlcFourcc,
    pub data_len: usize,
}

/// Subpicture overlay part (`struct pl_overlay_part`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlOverlayPart {
    pub src: PlRect2df,
    pub dst: PlRect2df,
}

/// Subpicture overlay (`struct pl_overlay`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlOverlay {
    pub tex: PlTex,
    pub mode: PlOverlayMode,
    pub color: PlColorSpace,
    pub repr: PlColorRepr,
    pub parts: Vec<PlOverlayPart>,
}

/// Frame passed to `pl_render_image` (`struct pl_frame`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlFrame {
    pub num_planes: usize,
    pub planes: [PlPlane; 4],
    pub color: PlColorSpace,
    pub repr: PlColorRepr,
    pub crop: PlRect2df,
    pub rotation: PlRotation,
    pub profile: Option<PlIccProfile>,
    pub dovi: Option<PlDoviMetadata>,
    pub overlays: Vec<PlOverlay>,
    pub lut: Option<PlCustomLut>,
    pub lut_type: PlLutType,
}

/// Swapchain acquired frame (`struct pl_swapchain_frame`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlSwapchainFrame {
    pub fbo: PlTex,
    pub flipped: bool,
}

/// Swapchain colorspace hint (`struct pl_swapchain_colors`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlSwapchainColors {
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub hdr: PlHdrMetadata,
}

/// Mastering display color volume (`video_format_t.mastering`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct MasteringDisplayInfo {
    /// Gx, Gy, Bx, By, Rx, Ry in units of 0.00002 (1 / 50000).
    pub primaries: [u16; 6],
    /// Wx, Wy in units of 0.00002 (1 / 50000).
    pub white_point: [u16; 2],
    /// In units of 0.0001 cd/m^2 (1 / 10000).
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level (`video_format_t.lighting`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub orientation: VideoOrientation,
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub chroma_loc: PlChromaLocation,
    pub mastering: MasteringDisplayInfo,
    pub lighting: ContentLightLevel,
    pub sample_depth: i32,
    pub color_depth: i32,
    pub full_range: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_RGBA,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            x_offset: 0,
            y_offset: 0,
            orientation: VideoOrientation::Normal,
            primaries: PlColorPrimaries::Bt709,
            transfer: PlColorTransfer::Bt1886,
            chroma_loc: PlChromaLocation::Left,
            mastering: MasteringDisplayInfo::default(),
            lighting: ContentLightLevel::default(),
            sample_depth: 8,
            color_depth: 8,
            full_range: false,
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Ancillary HDR10+ dynamic metadata.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct HdrDynamicMetadata {
    pub max_luma: f32,
    pub min_luma: f32,
}

/// Input picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub plane_strides: Vec<usize>,
    pub icc_profile: Option<Vec<u8>>,
    pub hdr_dynamic: Option<HdrDynamicMetadata>,
    pub dovi: Option<PlDoviMetadata>,
}

/// Rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: DisplayPlace,
}

/// Subpicture list passed to `PictureRender` (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayConfig {
    pub display_width: u32,
    pub display_height: u32,
    pub icc_profile: Option<Vec<u8>>,
    pub options: HashMap<String, VlcValue>,
    pub pl_api_ver: u32,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            display_width: 1920,
            display_height: 1080,
            icc_profile: None,
            options: HashMap::new(),
            pl_api_ver: DEFAULT_PL_API_VER,
        }
    }
}

impl DisplayConfig {
    pub fn get_int(&self, key: &str, default: i64) -> i64 {
        match self.options.get(key) {
            Some(VlcValue::Int(v)) => *v,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => default,
        }
    }

    pub fn get_float(&self, key: &str, default: f32) -> f32 {
        match self.options.get(key) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => default,
        }
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.options.get(key) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => default,
        }
    }

    pub fn get_string(&self, key: &str) -> Option<&str> {
        match self.options.get(key) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Checks if a FourCC represents a YUV pixel format (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fcc: VlcFourcc) -> bool {
    matches!(
        fcc,
        VLC_CODEC_I420 | VLC_CODEC_NV12 | VLC_CODEC_P010 | VLC_CODEC_YUYV
    )
}

/// Returns fallback chromas in priority order (`vlc_fourcc_GetFallback`).
pub fn vlc_fourcc_get_fallback(fcc: VlcFourcc) -> Vec<VlcFourcc> {
    if vlc_fourcc_is_yuv(fcc) {
        vec![VLC_CODEC_I420, VLC_CODEC_NV12, VLC_CODEC_RGBA, VLC_CODEC_BGRA]
    } else {
        vec![VLC_CODEC_RGBA, VLC_CODEC_BGRA, VLC_CODEC_XRGB, VLC_CODEC_RGB24]
    }
}

/// Converts a `VideoFormat` to `PlColorSpace` (`vlc_placebo_ColorSpace`).
pub fn vlc_placebo_color_space(fmt: &VideoFormat) -> PlColorSpace {
    PlColorSpace {
        primaries: fmt.primaries,
        transfer: fmt.transfer,
        hdr: PlHdrMetadata::default(),
    }
}

/// Converts a `VideoFormat` to `PlColorRepr` (`vlc_placebo_ColorRepr`).
pub fn vlc_placebo_color_repr(fmt: &VideoFormat) -> PlColorRepr {
    PlColorRepr {
        bits: PlBitEncoding {
            sample_depth: fmt.sample_depth,
            color_depth: fmt.color_depth,
            bit_shift: 0,
        },
        full_range: fmt.full_range,
    }
}

/// Converts a `Picture` into per-plane upload descriptors (`vlc_placebo_PlaneData`).
pub fn vlc_placebo_plane_data(pic: &Picture) -> VlcResult<Vec<PlPlaneData>> {
    if pic.planes.is_empty() || pic.planes.len() > 4 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported plane count: {}",
            pic.planes.len()
        )));
    }
    let mut out = Vec::with_capacity(pic.planes.len());
    for (idx, plane) in pic.planes.iter().enumerate() {
        let is_chroma_subsampled = vlc_fourcc_is_yuv(pic.format.chroma) && idx > 0 && idx < 3;
        let w = if is_chroma_subsampled {
            pic.format.width.div_ceil(2)
        } else {
            pic.format.width
        };
        let h = if is_chroma_subsampled && pic.format.chroma == VLC_CODEC_I420 {
            pic.format.height.div_ceil(2)
        } else {
            pic.format.height
        };
        let pixel_stride = if pic.format.chroma == VLC_CODEC_P010 {
            2
        } else if pic.planes.len() == 1 {
            4
        } else {
            1
        };
        let row_stride = pic
            .plane_strides
            .get(idx)
            .copied()
            .unwrap_or_else(|| w as usize * pixel_stride);
        out.push(PlPlaneData {
            width: w,
            height: h,
            row_stride,
            pixel_stride,
            chroma: pic.format.chroma,
            data_len: plane.len(),
        });
    }
    Ok(out)
}

/// Abstraction over `instance.c` + `libplacebo` GPU/swapchain/renderer operations.
pub trait PlaceboBackend {
    fn create(&mut self, cfg: &DisplayConfig, gpu_name: Option<&str>) -> VlcResult<()>;
    fn release(&mut self);
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    fn resize(&mut self, width: u32, height: u32);

    fn swapchain_resize(&mut self, width: i32, height: i32) -> bool;
    fn swapchain_colorspace_hint(&mut self, colors: &PlSwapchainColors);
    fn swapchain_start_frame(&mut self) -> Option<PlSwapchainFrame>;
    fn swapchain_submit_frame(&mut self) -> bool;
    fn swapchain_swap_buffers(&mut self);

    fn renderer_create(&mut self) -> bool;
    fn renderer_destroy(&mut self);
    fn render_image(
        &mut self,
        img: &PlFrame,
        target: &PlFrame,
        params: &PlRenderParams,
    ) -> bool;

    fn format_supported(&self, chroma: VlcFourcc) -> bool;
    fn upload_plane(&mut self, tex: &mut Option<PlTex>, data: &PlPlaneData) -> bool;
    fn tex_destroy(&mut self, tex: &mut Option<PlTex>);
    fn tex_clear(&mut self, tex: &mut PlTex, color: [f32; 4]);
    fn gpu_flush(&mut self);
}

/// Self-contained stateful reference backend implementing `PlaceboBackend` for pure-Rust execution & verification.
#[derive(Debug, Clone)]
pub struct InMemoryPlaceboBackend {
    pub initialized: bool,
    pub gpu_name: Option<String>,
    pub current: bool,
    pub renderer_active: bool,
    pub width: u32,
    pub height: u32,
    pub swapchain_flipped: bool,
    pub supported_formats: Vec<VlcFourcc>,
    pub last_colorspace_hint: Option<PlSwapchainColors>,
    pub last_rendered_source: Option<PlFrame>,
    pub last_rendered_target: Option<PlFrame>,
    pub last_render_params: Option<PlRenderParams>,
    pub last_fbo_clear_color: Option<[f32; 4]>,
    pub submitted_frames: u64,
    pub swapped_buffers: u64,
    pub flush_count: u64,
    pub destroyed_textures: u64,
    pub next_tex_id: u64,
    pub fail_next_render: bool,
    pub fail_next_upload: bool,
}

impl Default for InMemoryPlaceboBackend {
    fn default() -> Self {
        Self {
            initialized: false,
            gpu_name: None,
            current: false,
            renderer_active: false,
            width: 0,
            height: 0,
            swapchain_flipped: false,
            supported_formats: vec![
                VLC_CODEC_RGBA,
                VLC_CODEC_BGRA,
                VLC_CODEC_I420,
                VLC_CODEC_NV12,
                VLC_CODEC_P010,
                VLC_CODEC_RGB24,
                VLC_CODEC_GREY,
            ],
            last_colorspace_hint: None,
            last_rendered_source: None,
            last_rendered_target: None,
            last_render_params: None,
            last_fbo_clear_color: None,
            submitted_frames: 0,
            swapped_buffers: 0,
            flush_count: 0,
            destroyed_textures: 0,
            next_tex_id: 1,
            fail_next_render: false,
            fail_next_upload: false,
        }
    }
}

impl PlaceboBackend for InMemoryPlaceboBackend {
    fn create(&mut self, cfg: &DisplayConfig, gpu_name: Option<&str>) -> VlcResult<()> {
        self.initialized = true;
        self.gpu_name = gpu_name.map(str::to_string);
        self.width = cfg.display_width;
        self.height = cfg.display_height;
        Ok(())
    }

    fn release(&mut self) {
        self.initialized = false;
        self.current = false;
    }

    fn make_current(&mut self) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::Generic("placebo instance not initialized".into()));
        }
        self.current = true;
        Ok(())
    }

    fn release_current(&mut self) {
        self.current = false;
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    fn swapchain_resize(&mut self, width: i32, height: i32) -> bool {
        if width <= 0 || height <= 0 {
            return false;
        }
        self.width = width as u32;
        self.height = height as u32;
        true
    }

    fn swapchain_colorspace_hint(&mut self, colors: &PlSwapchainColors) {
        self.last_colorspace_hint = Some(*colors);
    }

    fn swapchain_start_frame(&mut self) -> Option<PlSwapchainFrame> {
        if !self.current || self.width == 0 || self.height == 0 {
            return None;
        }
        let fbo_id = self.next_tex_id;
        self.next_tex_id += 1;
        Some(PlSwapchainFrame {
            fbo: PlTex {
                id: fbo_id,
                width: self.width,
                height: self.height,
                chroma: VLC_CODEC_RGBA,
                clear_color: None,
                uploaded_bytes: 0,
            },
            flipped: self.swapchain_flipped,
        })
    }

    fn swapchain_submit_frame(&mut self) -> bool {
        if !self.current {
            return false;
        }
        self.submitted_frames += 1;
        true
    }

    fn swapchain_swap_buffers(&mut self) {
        self.swapped_buffers += 1;
    }

    fn renderer_create(&mut self) -> bool {
        if !self.current {
            return false;
        }
        self.renderer_active = true;
        true
    }

    fn renderer_destroy(&mut self) {
        self.renderer_active = false;
    }

    fn render_image(
        &mut self,
        img: &PlFrame,
        target: &PlFrame,
        params: &PlRenderParams,
    ) -> bool {
        if !self.current || !self.renderer_active {
            return false;
        }
        if self.fail_next_render {
            self.fail_next_render = false;
            return false;
        }
        self.last_rendered_source = Some(img.clone());
        self.last_rendered_target = Some(target.clone());
        self.last_render_params = Some(params.clone());
        true
    }

    fn format_supported(&self, chroma: VlcFourcc) -> bool {
        self.supported_formats.contains(&chroma)
    }

    fn upload_plane(&mut self, tex: &mut Option<PlTex>, data: &PlPlaneData) -> bool {
        if !self.current || self.fail_next_upload {
            self.fail_next_upload = false;
            return false;
        }
        let id = match tex {
            Some(existing) => existing.id,
            None => {
                let id = self.next_tex_id;
                self.next_tex_id += 1;
                id
            }
        };
        *tex = Some(PlTex {
            id,
            width: data.width,
            height: data.height,
            chroma: data.chroma,
            clear_color: None,
            uploaded_bytes: data.data_len,
        });
        true
    }

    fn tex_destroy(&mut self, tex: &mut Option<PlTex>) {
        if tex.take().is_some() {
            self.destroyed_textures += 1;
        }
    }

    fn tex_clear(&mut self, tex: &mut PlTex, color: [f32; 4]) {
        tex.clear_color = Some(color);
        self.last_fbo_clear_color = Some(color);
    }

    fn gpu_flush(&mut self) {
        self.flush_count += 1;
    }
}

/// Private state of the libplacebo video output (`struct vout_display_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplaySys {
    pub plane_tex: [Option<PlTex>; 4],
    pub fbo: Option<PlTex>,

    pub overlays: Vec<PlOverlay>,
    pub overlay_parts: Vec<Vec<PlOverlayPart>>,
    pub overlay_tex: Vec<Option<PlTex>>,

    pub upscaler: PlFilterConfig,
    pub downscaler: PlFilterConfig,
    pub deband: PlDebandParams,
    pub sigmoid: PlSigmoidParams,
    pub color_map: PlColorMapParams,
    pub dither: PlDitherParams,
    pub params: PlRenderParams,
    pub target: PlColorSpace,
    pub target_icc_signature: u64,
    pub peak_detect: PlPeakDetectParams,
    pub yuv_chroma_loc: PlChromaLocation,
    pub dither_depth: i32,

    pub lut: Option<PlCustomLut>,
    pub lut_path: Option<String>,
    pub lut_mode: LutMode,

    pub hook: Option<PlUserHook>,
    pub hook_path: Option<String>,

    pub dovi_metadata: PlDoviMetadata,
}

/// Full video output display instance (`vout_display_t` + `vout_display_sys_t`).
pub struct PlaceboDisplay<B: PlaceboBackend> {
    pub cfg: DisplayConfig,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: DisplayPlace,
    pub subpicture_chromas: &'static [VlcFourcc],
    pub sys: VoutDisplaySys,
    pub backend: B,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl<B: PlaceboBackend> PlaceboDisplay<B> {
    /// Opens and initializes the libplacebo display (`Open` in `display.c`).
    pub fn open(
        mut backend: B,
        cfg: DisplayConfig,
        source: VideoFormat,
        fmt: &mut VideoFormat,
        place: DisplayPlace,
    ) -> VlcResult<Self> {
        let gpu_name = cfg.get_string("pl-gpu").map(str::to_string);
        backend.create(&cfg, gpu_name.as_deref())?;

        if let Err(e) = backend.make_current() {
            backend.release();
            return Err(e);
        }

        let mut display = Self {
            cfg,
            source: source.clone(),
            fmt: fmt.clone(),
            place,
            subpicture_chromas: &SUBPICTURE_CHROMAS,
            sys: VoutDisplaySys::default(),
            backend,
            warnings: Vec::new(),
            errors: Vec::new(),
        };

        // Set colorspace hint *before* first swapchain resize
        display.update_colorspace_hint(fmt);

        let width = display.cfg.display_width as i32;
        let height = display.cfg.display_height as i32;
        if !display.backend.swapchain_resize(width, height) {
            display.backend.renderer_destroy();
            display.backend.release_current();
            display.backend.release();
            return Err(VlcError::Generic("pl_swapchain_resize failed".into()));
        }

        if !display.backend.renderer_create() {
            display.backend.renderer_destroy();
            display.backend.release_current();
            display.backend.release();
            return Err(VlcError::Generic("pl_renderer_create failed".into()));
        }

        display.backend.release_current();

        // Attempt using the input format as the display format
        if display.backend.format_supported(display.source.chroma) {
            fmt.chroma = display.source.chroma;
        } else {
            fmt.chroma = VlcFourcc(0);
            for fcc in vlc_fourcc_get_fallback(display.source.chroma) {
                if display.backend.format_supported(fcc) {
                    fmt.chroma = fcc;
                    break;
                }
            }
            if fmt.chroma.0 == 0 {
                fmt.chroma = VLC_CODEC_RGBA;
                display.warnings.push(
                    "Failed picking any suitable input format, falling back to RGBA for sanity!"
                        .into(),
                );
            }
        }

        display.fmt = fmt.clone();
        display.sys.yuv_chroma_loc = if vlc_fourcc_is_yuv(fmt.chroma) {
            fmt.chroma_loc
        } else {
            PlChromaLocation::Unknown
        };

        display.update_params();
        Ok(display)
    }

    /// Closes the display and releases all GPU textures/renderer resources (`Close`).
    pub fn close(&mut self) {
        if self.backend.make_current().is_ok() {
            for tex in &mut self.sys.plane_tex {
                self.backend.tex_destroy(tex);
            }
            for tex in &mut self.sys.overlay_tex {
                self.backend.tex_destroy(tex);
            }
            self.backend.renderer_destroy();
            self.backend.release_current();
        }

        self.sys.overlays.clear();
        self.sys.overlay_parts.clear();
        self.sys.overlay_tex.clear();
        self.sys.lut = None;
        self.sys.lut_path = None;
        self.sys.hook = None;
        self.sys.hook_path = None;
        self.backend.release();
    }

    /// Prepares and renders a picture + optional subpictures (`PictureRender`).
    pub fn picture_render(
        &mut self,
        pic: &Picture,
        subpicture: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) {
        if self.backend.make_current().is_err() {
            return;
        }

        let Some(mut frame) = self.backend.swapchain_start_frame() else {
            self.backend.release_current();
            return;
        };

        let mut failed = false;
        let need_vflip = if self.cfg.pl_api_ver >= 199 {
            false
        } else {
            frame.flipped
        };

        let mut img = PlFrame {
            num_planes: pic.planes.len(),
            planes: Default::default(),
            color: vlc_placebo_color_space(&self.fmt),
            repr: vlc_placebo_color_repr(&self.fmt),
            crop: PlRect2df {
                x0: pic.format.x_offset as f32,
                y0: pic.format.y_offset as f32,
                x1: (pic.format.x_offset + pic.format.visible_width) as f32,
                y1: (pic.format.y_offset + pic.format.visible_height) as f32,
            },
            rotation: PlRotation::Rot0,
            profile: None,
            dovi: pic.dovi.clone(),
            overlays: Vec::new(),
            lut: None,
            lut_type: PlLutType::Unknown,
        };

        if let Some(dovi) = &pic.dovi {
            self.sys.dovi_metadata = dovi.clone();
        }

        if let Some(icc_bytes) = &pic.icc_profile {
            let sig = pl_icc_profile_compute_signature(icc_bytes);
            img.profile = Some(PlIccProfile {
                data: icc_bytes.clone(),
                signature: sig,
            });
        }

        if let Some(hdrplus) = pic.hdr_dynamic {
            img.color.hdr.max_luma = hdrplus.max_luma;
            img.color.hdr.min_luma = hdrplus.min_luma;
        }

        let plane_data = match vlc_placebo_plane_data(pic) {
            Ok(data) => data,
            Err(e) => {
                self.errors
                    .push(format!("Failed processing picture_t into pl_plane_data: {e}"));
                failed = true;
                Vec::new()
            }
        };

        if !failed {
            for (i, pdata) in plane_data.iter().enumerate() {
                if !self
                    .backend
                    .upload_plane(&mut self.sys.plane_tex[i], pdata)
                {
                    self.errors.push("Failed uploading image data!".into());
                    failed = true;
                    break;
                }
                img.planes[i].texture = self.sys.plane_tex[i].clone();
                if self.sys.yuv_chroma_loc != PlChromaLocation::Unknown && i != 0 && i != 3 {
                    let (sx, sy) = pl_chroma_location_offset(self.sys.yuv_chroma_loc);
                    img.planes[i].shift_x = sx;
                    img.planes[i].shift_y = sy;
                }
            }
        }

        if !failed {
            let mut target = PlFrame {
                color: PlColorSpace {
                    primaries: PlColorPrimaries::Unknown,
                    transfer: PlColorTransfer::Unknown,
                    hdr: PlHdrMetadata::default(),
                },
                repr: PlColorRepr {
                    bits: PlBitEncoding::default(),
                    full_range: true,
                },
                ..Default::default()
            };

            if let Some(icc_bytes) = &self.cfg.icc_profile {
                let mut sig = self.sys.target_icc_signature;
                if sig == 0 {
                    sig = pl_icc_profile_compute_signature(icc_bytes);
                    self.sys.target_icc_signature = sig;
                }
                target.profile = Some(PlIccProfile {
                    data: icc_bytes.clone(),
                    signature: sig,
                });
            }

            let mut place = self.place;
            if need_vflip {
                place.y += place.height;
                place.height = -place.height;
            }

            match self.fmt.orientation {
                VideoOrientation::HFlipped => {
                    std::mem::swap(&mut img.crop.x0, &mut img.crop.x1);
                }
                VideoOrientation::VFlipped => {
                    std::mem::swap(&mut img.crop.y0, &mut img.crop.y1);
                }
                VideoOrientation::Rotated90 => img.rotation = PlRotation::Rot90,
                VideoOrientation::Rotated180 => img.rotation = PlRotation::Rot180,
                VideoOrientation::Rotated270 => img.rotation = PlRotation::Rot270,
                VideoOrientation::Transposed => {
                    img.rotation = PlRotation::Rot90;
                    std::mem::swap(&mut img.crop.y0, &mut img.crop.y1);
                }
                VideoOrientation::AntiTransposed => {
                    img.rotation = PlRotation::Rot90;
                    std::mem::swap(&mut img.crop.x0, &mut img.crop.x1);
                }
                VideoOrientation::Normal => {}
            }

            target.crop = PlRect2df {
                x0: place.x as f32,
                y0: place.y as f32,
                x1: (place.x + place.width) as f32,
                y1: (place.y + place.height) as f32,
            };

            if self.sys.target.primaries != PlColorPrimaries::Unknown {
                target.color.primaries = self.sys.target.primaries;
            }
            if self.sys.target.transfer != PlColorTransfer::Unknown {
                target.color.transfer = self.sys.target.transfer;
            }
            if self.sys.dither_depth > 0 {
                let bits = &mut target.repr.bits;
                let scale = if bits.sample_depth != 0 {
                    bits.color_depth as f32 / bits.sample_depth as f32
                } else {
                    1.0
                };
                bits.sample_depth = self.sys.dither_depth;
                bits.color_depth = (scale * self.sys.dither_depth as f32) as i32;
            }

            if let Some(sub) = subpicture {
                let mut num_regions = sub.regions.len();
                if num_regions > self.sys.overlay_tex.len() {
                    self.sys.overlay_tex.resize(num_regions, None);
                }
                self.sys.overlays.clear();
                self.sys.overlay_parts.clear();

                let ysign = if need_vflip { -1 } else { 1 };
                for (i, region) in sub.regions.iter().enumerate() {
                    let Ok(subdata) = vlc_placebo_plane_data(&region.picture) else {
                        self.errors
                            .push("Failed processing subpicture_t into pl_plane_data!".into());
                        num_regions = i;
                        break;
                    };
                    if subdata.is_empty()
                        || !self
                            .backend
                            .upload_plane(&mut self.sys.overlay_tex[i], &subdata[0])
                    {
                        self.errors.push("Failed uploading subpicture region!".into());
                        num_regions = i;
                        break;
                    }
                    let Some(tex) = self.sys.overlay_tex[i].clone() else {
                        num_regions = i;
                        break;
                    };
                    let part = PlOverlayPart {
                        src: PlRect2df {
                            x0: 0.0,
                            y0: 0.0,
                            x1: region.picture.format.visible_width as f32,
                            y1: region.picture.format.visible_height as f32,
                        },
                        dst: PlRect2df {
                            x0: region.place.x as f32,
                            y0: (region.place.y * ysign) as f32,
                            x1: (region.place.x + region.place.width) as f32,
                            y1: ((region.place.y + region.place.height) * ysign) as f32,
                        },
                    };
                    self.sys.overlay_parts.push(vec![part.clone()]);
                    self.sys.overlays.push(PlOverlay {
                        tex,
                        mode: PlOverlayMode::Normal,
                        color: vlc_placebo_color_space(&region.picture.format),
                        repr: vlc_placebo_color_repr(&region.picture.format),
                        parts: vec![part],
                    });
                }
                target.overlays = self.sys.overlays[..num_regions].to_vec();
            }

            self.backend.tex_clear(&mut frame.fbo, [0.0, 0.0, 0.0, 0.0]);

            match self.sys.lut_mode {
                LutMode::Decoding => {
                    img.lut_type = PlLutType::Conversion;
                    img.lut = self.sys.lut.clone();
                }
                LutMode::Encoding => {
                    target.lut_type = PlLutType::Conversion;
                    target.lut = self.sys.lut.clone();
                }
                _ => {}
            }

            if !self.backend.render_image(&img, &target, &self.sys.params) {
                self.errors.push("Failed rendering frame!".into());
                failed = true;
            }
        }

        if failed {
            self.backend.tex_clear(&mut frame.fbo, [1.0, 0.0, 0.0, 1.0]);
        }

        self.sys.fbo = Some(frame.fbo);
        self.backend.gpu_flush();
        self.backend.release_current();
    }

    /// Presents the previously rendered swapchain frame (`PictureDisplay`).
    pub fn picture_display(&mut self, _pic: &Picture) {
        if self.sys.fbo.is_none() {
            return;
        }
        self.sys.fbo = None;
        if self.backend.make_current().is_ok() {
            if !self.backend.swapchain_submit_frame() {
                self.errors.push("Failed rendering frame!".into());
            }
            self.backend.swapchain_swap_buffers();
            self.backend.release_current();
        }
    }

    /// Updates swapchain colorspace hint from format and user preference (`UpdateColorspaceHint`).
    pub fn update_colorspace_hint(&mut self, fmt: &VideoFormat) {
        let mut hint = PlSwapchainColors::default();
        match OutputHint::from_i64(self.cfg.get_int("pl-output-hint", OutputHint::Sdr as i64)) {
            OutputHint::Auto => {
                let csp = vlc_placebo_color_space(fmt);
                hint.primaries = csp.primaries;
                hint.transfer = csp.transfer;
                hint.hdr = PlHdrMetadata {
                    prim: PlPrimaries {
                        green: PlChromaticity {
                            x: fmt.mastering.primaries[0] as f32 / 50000.0,
                            y: fmt.mastering.primaries[1] as f32 / 50000.0,
                        },
                        blue: PlChromaticity {
                            x: fmt.mastering.primaries[2] as f32 / 50000.0,
                            y: fmt.mastering.primaries[3] as f32 / 50000.0,
                        },
                        red: PlChromaticity {
                            x: fmt.mastering.primaries[4] as f32 / 50000.0,
                            y: fmt.mastering.primaries[5] as f32 / 50000.0,
                        },
                        white: PlChromaticity {
                            x: fmt.mastering.white_point[0] as f32 / 50000.0,
                            y: fmt.mastering.white_point[1] as f32 / 50000.0,
                        },
                    },
                    max_luma: fmt.mastering.max_luminance as f32 / 10000.0,
                    min_luma: fmt.mastering.min_luminance as f32 / 10000.0,
                    max_cll: fmt.lighting.max_cll as f32,
                    max_fall: fmt.lighting.max_fall as f32,
                };
            }
            OutputHint::Sdr => {}
            OutputHint::Hdr10 => {
                hint.primaries = PlColorPrimaries::Bt2020;
                hint.transfer = PlColorTransfer::Pq;
            }
            OutputHint::Hlg => {
                hint.primaries = PlColorPrimaries::Bt2020;
                hint.transfer = PlColorTransfer::Hlg;
            }
        }
        self.backend.swapchain_colorspace_hint(&hint);
    }

    /// Invalidates cached target ICC signature (`UpdateIccProfile`).
    pub fn update_icc_profile(&mut self, _prof: Option<&[u8]>) {
        self.sys.target_icc_signature = 0;
    }

    /// Resizes the libplacebo window & swapchain (`SetDisplaySize`).
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        if self.backend.make_current().is_err() {
            return Ok(());
        }
        self.backend.resize(width, height);
        self.backend.swapchain_resize(width as i32, height as i32);
        self.backend.release_current();
        Ok(())
    }

    /// Loads and parses a custom `.cube` LUT file (`LoadCustomLUT`).
    pub fn load_custom_lut(&mut self, filepath: Option<&str>) {
        let Some(path) = filepath.filter(|s| !s.is_empty()) else {
            self.sys.lut = None;
            return;
        };
        if self.sys.lut_path.as_deref() == Some(path) {
            return;
        }
        self.sys.lut_path = Some(path.to_string());
        match fs::read(path) {
            Ok(bytes) => match parse_cube_lut(&bytes) {
                Ok(lut) => self.sys.lut = Some(lut),
                Err(e) => self.errors.push(format!("Failed parsing LUT '{path}': {e}")),
            },
            Err(e) => self.errors.push(format!("Failed reading LUT '{path}': {e}")),
        }
    }

    /// Loads and parses a custom mpv `.hook` user shader (`LoadUserShader`).
    pub fn load_user_shader(&mut self, filepath: Option<&str>) {
        let Some(path) = filepath.filter(|s| !s.is_empty()) else {
            self.sys.hook = None;
            return;
        };
        if self.sys.hook_path.as_deref() == Some(path) {
            return;
        }
        self.sys.hook_path = Some(path.to_string());
        match fs::read(path) {
            Ok(bytes) => match parse_mpv_user_shader(&bytes) {
                Ok(hook) => self.sys.hook = Some(hook),
                Err(e) => self
                    .errors
                    .push(format!("Failed parsing shader '{path}': {e}")),
            },
            Err(e) => self
                .errors
                .push(format!("Failed reading shader '{path}': {e}")),
        }
    }

    /// Updates all libplacebo rendering parameters from `cfg` (`UpdateParams`).
    pub fn update_params(&mut self) {
        self.sys.color_map = PlColorMapParams {
            gamut_mapping: GamutMapping::from_i64(self.cfg.get_int("pl-gamut-mapping", 0)),
            tone_mapping_function: ToneMapping::from_i64(
                self.cfg.get_int("pl-tone-mapping-function", 0),
            ),
            tone_mapping_param: self.cfg.get_float("pl-tone-mapping-param", 0.0),
            inverse_tone_mapping: self.cfg.get_bool("pl-inverse-tone-mapping", false),
            contrast_recovery: self.cfg.get_float("pl-contrast-recovery", 0.30),
            contrast_smoothness: self.cfg.get_float("pl-contrast-smoothness", 3.5),
        };

        let def_deband = PlDebandParams::default();
        self.sys.deband = PlDebandParams {
            iterations: self
                .cfg
                .get_int("pl-iterations", def_deband.iterations as i64) as i32,
            threshold: self.cfg.get_float("pl-threshold", def_deband.threshold),
            radius: self.cfg.get_float("pl-radius", def_deband.radius),
            grain: self.cfg.get_float("pl-grain", def_deband.grain),
        };
        let use_deband = (self.sys.deband.iterations > 0 || self.sys.deband.grain > 0.0)
            && self.cfg.get_bool("pl-debanding", false);

        let def_sig = PlSigmoidParams::default();
        self.sys.sigmoid = PlSigmoidParams {
            center: self.cfg.get_float("pl-sigmoid-center", def_sig.center),
            slope: self.cfg.get_float("pl-sigmoid-slope", def_sig.slope),
        };
        let use_sigmoid = self.cfg.get_bool("pl-sigmoid", true);

        let def_dither = PlDitherParams::default();
        let method_val = self.cfg.get_int("pl-dither", -1);
        let dither_method = PlDitherMethod::from_i64(method_val);
        self.sys.dither = PlDitherParams {
            method: dither_method.unwrap_or(PlDitherMethod::BlueNoise),
            lut_size: self
                .cfg
                .get_int("pl-dither-size", def_dither.lut_size as i64) as i32,
            temporal: self
                .cfg
                .get_bool("pl-temporal-dither", def_dither.temporal),
        };

        let mut params = PlRenderParams::default();
        params.deband_params = if use_deband {
            Some(self.sys.deband)
        } else {
            None
        };
        params.sigmoid_params = if use_sigmoid {
            Some(self.sys.sigmoid)
        } else {
            None
        };
        params.color_map_params = self.sys.color_map;
        params.dither_params = if dither_method.is_some() {
            Some(self.sys.dither)
        } else {
            None
        };
        params.lut_entries = self.cfg.get_int("pl-lut-entries", 64) as i32;
        params.antiringing_strength = self.cfg.get_float("pl-antiringing", 0.0);
        params.skip_anti_aliasing = self.cfg.get_bool("pl-skip-aa", false);
        params.polar_cutoff = self.cfg.get_float("pl-polar-cutoff", 0.001);
        params.disable_linear_scaling = self.cfg.get_bool("pl-disable-linear", false);
        params.disable_builtin_scalers = self.cfg.get_bool("pl-force-general", false);

        let def_peak = PlPeakDetectParams::default();
        self.sys.peak_detect = PlPeakDetectParams {
            smoothing_period: self
                .cfg
                .get_float("pl-peak-period", def_peak.smoothing_period),
            scene_threshold_low: self
                .cfg
                .get_float("pl-scene-threshold-low", def_peak.scene_threshold_low),
            scene_threshold_high: self
                .cfg
                .get_float("pl-scene-threshold-high", def_peak.scene_threshold_high),
            allow_delayed: self.cfg.get_bool("pl-delayed-peak", false),
        };
        if self.cfg.pl_api_ver < 254 {
            params.allow_delayed_peak_detect = self.sys.peak_detect.allow_delayed;
        }
        if self.sys.peak_detect.smoothing_period > 0.0 {
            params.peak_detect_params = Some(self.sys.peak_detect);
        }

        let up_preset = ScalePreset::from_i64(self.cfg.get_int("pl-upscaler-preset", 0));
        params.upscaler = scale_config_for_preset(up_preset);
        if up_preset == ScalePreset::Custom {
            let kernel = FilterKernel::from_i64(
                self.cfg
                    .get_int("pl-upscaler-kernel", FilterKernel::Box as i64),
            )
            .into_option();
            let window = FilterKernel::from_i64(
                self.cfg
                    .get_int("pl-upscaler-window", FilterKernel::None as i64),
            )
            .into_option();
            self.sys.upscaler = PlFilterConfig {
                kernel,
                window,
                clamp: self.cfg.get_float("pl-upscaler-clamp", 0.0),
                blur: self.cfg.get_float("pl-upscaler-blur", 1.0),
                taper: self.cfg.get_float("pl-upscaler-taper", 0.0),
                polar: self.cfg.get_bool("pl-upscaler-polar", false),
            };
            if self.sys.upscaler.kernel.is_none() {
                self.errors
                    .push("Tried specifying a custom upscaler with no kernel!".into());
                params.upscaler = None;
            } else {
                params.upscaler = Some(self.sys.upscaler);
            }
        }

        let down_preset = ScalePreset::from_i64(self.cfg.get_int("pl-downscaler-preset", 0));
        params.downscaler = scale_config_for_preset(down_preset);
        if down_preset == ScalePreset::Custom {
            let kernel = FilterKernel::from_i64(
                self.cfg
                    .get_int("pl-downscaler-kernel", FilterKernel::Box as i64),
            )
            .into_option();
            let window = FilterKernel::from_i64(
                self.cfg
                    .get_int("pl-downscaler-window", FilterKernel::None as i64),
            )
            .into_option();
            self.sys.downscaler = PlFilterConfig {
                kernel,
                window,
                clamp: self.cfg.get_float("pl-downscaler-clamp", 0.0),
                blur: self.cfg.get_float("pl-downscaler-blur", 1.0),
                taper: self.cfg.get_float("pl-downscaler-taper", 0.0),
                polar: self.cfg.get_bool("pl-downscaler-polar", false),
            };
            if self.sys.downscaler.kernel.is_none() {
                self.errors
                    .push("Tried specifying a custom downscaler with no kernel!".into());
                params.downscaler = None;
            } else {
                params.downscaler = Some(self.sys.downscaler);
            }
        }

        self.sys.dither_depth = self.cfg.get_int("pl-dither-depth", 0) as i32;
        self.sys.target = PlColorSpace {
            primaries: PlColorPrimaries::from_i64(self.cfg.get_int("pl-target-prim", 0)),
            transfer: PlColorTransfer::from_i64(self.cfg.get_int("pl-target-trc", 0)),
            hdr: PlHdrMetadata::default(),
        };

        self.sys.lut_mode = LutMode::from_i64(self.cfg.get_int("pl-lut-mode", 0));
        let lut_file = self.cfg.get_string("pl-lut-file").map(str::to_string);
        self.load_custom_lut(lut_file.as_deref());
        if let Some(lut) = self.sys.lut.clone() {
            match self.sys.lut_mode {
                LutMode::Native => {
                    params.lut = Some(lut);
                    params.lut_type = PlLutType::Native;
                }
                LutMode::Linear => {
                    params.lut = Some(lut);
                    params.lut_type = PlLutType::Normalized;
                }
                LutMode::Conversion => {
                    params.lut = Some(lut);
                    params.lut_type = PlLutType::Conversion;
                }
                LutMode::Disabled | LutMode::Decoding | LutMode::Encoding => {
                    params.lut = None;
                }
            }
        }

        let shader_file = self.cfg.get_string("pl-user-shader").map(str::to_string);
        self.load_user_shader(shader_file.as_deref());
        if let Some(hook) = self.sys.hook.clone() {
            params.hooks = vec![hook];
        } else {
            params.hooks.clear();
        }

        self.sys.params = params;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_renders_with_orientation_dither_and_overlays() {
        let mut cfg = DisplayConfig {
            display_width: 1280,
            display_height: 720,
            icc_profile: Some(vec![0xAA, 0xBB, 0xCC, 0xDD]),
            ..Default::default()
        };
        cfg.options
            .insert("pl-dither-depth".into(), VlcValue::Int(10));
        cfg.options
            .insert("pl-dither".into(), VlcValue::Int(PlDitherMethod::BlueNoise as i64));
        cfg.options
            .insert("pl-output-hint".into(), VlcValue::Int(OutputHint::Hdr10 as i64));

        let source = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 640,
            height: 360,
            visible_width: 640,
            visible_height: 360,
            orientation: VideoOrientation::Transposed,
            chroma_loc: PlChromaLocation::Left,
            ..Default::default()
        };
        let mut fmt = source.clone();
        let place = DisplayPlace {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };

        let mut disp =
            PlaceboDisplay::open(InMemoryPlaceboBackend::default(), cfg, source.clone(), &mut fmt, place)
                .expect("open should succeed");

        assert_eq!(disp.subpicture_chromas, SUBPICTURE_CHROMAS.as_slice());
        assert_eq!(disp.sys.yuv_chroma_loc, PlChromaLocation::Left);
        let hint = disp
            .backend
            .last_colorspace_hint
            .expect("colorspace hint set before resize");
        assert_eq!(hint.primaries, PlColorPrimaries::Bt2020);
        assert_eq!(hint.transfer, PlColorTransfer::Pq);

        let pic = Picture {
            format: source,
            planes: vec![vec![0; 640 * 360], vec![0; 320 * 180], vec![0; 320 * 180]],
            plane_strides: vec![640, 320, 320],
            icc_profile: Some(vec![1, 2, 3]),
            hdr_dynamic: Some(HdrDynamicMetadata {
                max_luma: 1000.0,
                min_luma: 0.005,
            }),
            dovi: None,
        };

        let sub = RenderSubpicture {
            regions: vec![SubpictureRegionRendered {
                picture: Picture {
                    format: VideoFormat {
                        chroma: VLC_CODEC_RGBA,
                        width: 100,
                        height: 40,
                        visible_width: 100,
                        visible_height: 40,
                        ..Default::default()
                    },
                    planes: vec![vec![0xFF; 100 * 40 * 4]],
                    plane_strides: vec![400],
                    icc_profile: None,
                    hdr_dynamic: None,
                    dovi: None,
                },
                place: DisplayPlace {
                    x: 10,
                    y: 20,
                    width: 100,
                    height: 40,
                },
            }],
        };

        disp.picture_render(&pic, Some(&sub), VLC_TICK_0);
        let rendered_src = disp.backend.last_rendered_source.as_ref().unwrap();
        assert_eq!(rendered_src.rotation, PlRotation::Rot90);
        // Transposed swaps crop.y0 and crop.y1
        assert_eq!(rendered_src.crop.y0, 360.0);
        assert_eq!(rendered_src.crop.y1, 0.0);
        // Chroma plane 1 receives Left chroma offset (-0.5, 0.0), luma plane 0 stays (0.0, 0.0)
        assert_eq!(rendered_src.planes[0].shift_x, 0.0);
        assert_eq!(rendered_src.planes[1].shift_x, -0.5);

        let rendered_tgt = disp.backend.last_rendered_target.as_ref().unwrap();
        assert_eq!(rendered_tgt.repr.bits.sample_depth, 10);
        assert_eq!(rendered_tgt.repr.bits.color_depth, 10);
        assert_eq!(rendered_tgt.overlays.len(), 1);
        assert_ne!(disp.sys.target_icc_signature, 0);

        disp.picture_display(&pic);
        assert_eq!(disp.backend.submitted_frames, 1);
        assert_eq!(disp.backend.swapped_buffers, 1);

        disp.set_display_size(1920, 1080).unwrap();
        assert_eq!(disp.backend.width, 1920);
        assert_eq!(disp.backend.height, 1080);

        disp.close();
        assert!(!disp.backend.initialized);
        assert!(!disp.backend.renderer_active);
    }

    #[test]
    fn cube_lut_and_user_shader_parsing() {
        let cube = b"\
# Sample 2x2x2 LUT
TITLE \"Rec709 Test\"
LUT_3D_SIZE 2
DOMAIN_MIN 0.0 0.0 0.0
DOMAIN_MAX 1.0 1.0 1.0
0.0 0.0 0.0
1.0 0.0 0.0
0.0 1.0 0.0
1.0 1.0 0.0
0.0 0.0 1.0
1.0 0.0 1.0
0.0 1.0 1.0
1.0 1.0 1.0
";
        let lut = parse_cube_lut(cube).expect("valid .cube LUT");
        assert_eq!(lut.title.as_deref(), Some("Rec709 Test"));
        assert_eq!(lut.size_3d, Some(2));
        assert_eq!(lut.table.len(), 8);

        let shader = b"\
//!DESC Simple Sharpen
//!HOOK LUMA
//!BIND HOOKED
vec4 hook() { return HOOKED_tex(HOOKED_pos); }
";
        let hook = parse_mpv_user_shader(shader).expect("valid mpv hook");
        assert_eq!(hook.description.as_deref(), Some("Simple Sharpen"));
        assert_eq!(hook.hooks, vec!["LUMA".to_string()]);
    }

    #[test]
    fn custom_scaler_validation_and_failed_render_clears_red() {
        let mut cfg = DisplayConfig::default();
        cfg.options.insert(
            "pl-upscaler-preset".into(),
            VlcValue::Int(ScalePreset::Custom as i64),
        );
        cfg.options.insert(
            "pl-upscaler-kernel".into(),
            VlcValue::Int(FilterKernel::None as i64),
        );

        let source = VideoFormat::default();
        let mut fmt = source.clone();
        let mut backend = InMemoryPlaceboBackend::default();
        backend.fail_next_render = true;

        let mut disp =
            PlaceboDisplay::open(backend, cfg, source.clone(), &mut fmt, DisplayPlace::default())
                .unwrap();

        // Kernel == None must record an error and leave upscaler unset
        assert!(disp.sys.params.upscaler.is_none());
        assert!(!disp.errors.is_empty());

        let pic = Picture {
            format: source,
            planes: vec![vec![0; 1920 * 1080 * 4]],
            plane_strides: vec![1920 * 4],
            icc_profile: None,
            hdr_dynamic: None,
            dovi: None,
        };
        disp.picture_render(&pic, None, VLC_TICK_0);
        // Failed render must clear FBO to opaque red [1.0, 0.0, 0.0, 1.0]
        assert_eq!(disp.backend.last_fbo_clear_color, Some([1.0, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn auto_colorspace_hint_scales_hdr_mastering() {
        let mut cfg = DisplayConfig::default();
        cfg.options
            .insert("pl-output-hint".into(), VlcValue::Int(OutputHint::Auto as i64));

        let source = VideoFormat {
            primaries: PlColorPrimaries::Bt2020,
            transfer: PlColorTransfer::Pq,
            mastering: MasteringDisplayInfo {
                primaries: [8500, 39850, 6550, 2300, 35400, 14600],
                white_point: [15635, 16450],
                max_luminance: 10_000_000, // 1000 nits
                min_luminance: 50,         // 0.005 nits
            },
            lighting: ContentLightLevel {
                max_cll: 1000,
                max_fall: 400,
            },
            ..Default::default()
        };
        let mut fmt = source.clone();
        let disp = PlaceboDisplay::open(
            InMemoryPlaceboBackend::default(),
            cfg,
            source,
            &mut fmt,
            DisplayPlace::default(),
        )
        .unwrap();

        let hint = disp.backend.last_colorspace_hint.unwrap();
        assert_eq!(hint.primaries, PlColorPrimaries::Bt2020);
        assert_eq!(hint.transfer, PlColorTransfer::Pq);
        assert!((hint.hdr.max_luma - 1000.0).abs() < 1e-4);
        assert!((hint.hdr.min_luma - 0.005).abs() < 1e-6);
        assert_eq!(hint.hdr.max_cll, 1000.0);
        assert_eq!(hint.hdr.max_fall, 400.0);
    }
}
