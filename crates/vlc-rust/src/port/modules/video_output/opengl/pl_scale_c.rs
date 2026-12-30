//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/pl_scale.c`
//! (~396 LOC).
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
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
use std::fmt;

use crate::prelude::*;

/// Configuration option prefix (`#define CFG_PREFIX "plscale-"`).
pub const CFG_PREFIX: &str = "plscale-";

/// Supported filter option names (`filter_options`).
pub const FILTER_OPTIONS: [&str; 2] = ["upscaler", "downscaler"];

/// Module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "pl_scale";
pub const MODULE_DESCRIPTION: &str = "OpenGL scaler";
pub const MODULE_CAPABILITY: &str = "opengl filter";
pub const MODULE_PRIORITY: i32 = 0;
pub const MODULE_SHORTCUT: &str = "pl_scale";

pub const UPSCALER_TEXT: &str = "OpenGL upscaler";
pub const UPSCALER_LONGTEXT: &str = "Upscaler filter to apply during rendering";
pub const DOWNSCALER_TEXT: &str = "OpenGL downscaler";
pub const DOWNSCALER_LONGTEXT: &str = "Downscaler filter to apply during rendering";

/// Maximum number of picture planes (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 4;

/// Relevant OpenGL constants used by `pl_scale.c`.
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RGBA8: u32 = 0x8058;
pub const GL_DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
pub const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;

/// VLC OpenGL generic scaler indices (`enum vlc_gl_scale` in `gl_scale.h`).
pub const VLC_GLSCALE_BUILTIN: i32 = 0;
pub const VLC_GLSCALE_SPLINE16: i32 = 1;
pub const VLC_GLSCALE_SPLINE36: i32 = 2;
pub const VLC_GLSCALE_SPLINE64: i32 = 3;
pub const VLC_GLSCALE_MITCHELL: i32 = 4;
pub const VLC_GLSCALE_BICUBIC: i32 = 5;
pub const VLC_GLSCALE_EWA_LANCZOS: i32 = 6;
pub const VLC_GLSCALE_NEAREST: i32 = 7;
pub const VLC_GLSCALE_BILINEAR: i32 = 8;
pub const VLC_GLSCALE_GAUSSIAN: i32 = 9;
pub const VLC_GLSCALE_LANCZOS: i32 = 10;
pub const VLC_GLSCALE_GINSENG: i32 = 11;
pub const VLC_GLSCALE_EWA_GINSENG: i32 = 12;
pub const VLC_GLSCALE_EWA_HANN: i32 = 13;
pub const VLC_GLSCALE_CATMULL_ROM: i32 = 14;
pub const VLC_GLSCALE_ROBIDOUX: i32 = 15;
pub const VLC_GLSCALE_ROBIDOUXSHARP: i32 = 16;
pub const VLC_GLSCALE_EWA_ROBIDOUX: i32 = 17;
pub const VLC_GLSCALE_EWA_ROBIDOUXSHARP: i32 = 18;
pub const VLC_GLSCALE_SINC: i32 = 19;
pub const VLC_GLSCALE_EWA_JINC: i32 = 20;

/// libplacebo scaler enum indices (`video_output/libplacebo/utils.h`).
/// Note that `SCALE_CATMULL_ROM == SCALE_EWA_HANN + 2` preserves option order.
pub const SCALE_BUILTIN: i32 = 0;
pub const SCALE_SPLINE16: i32 = 1;
pub const SCALE_SPLINE36: i32 = 2;
pub const SCALE_SPLINE64: i32 = 3;
pub const SCALE_MITCHELL: i32 = 4;
pub const SCALE_BICUBIC: i32 = 5;
pub const SCALE_EWA_LANCZOS: i32 = 6;
pub const SCALE_NEAREST: i32 = 7;
pub const SCALE_BILINEAR: i32 = 8;
pub const SCALE_GAUSSIAN: i32 = 9;
pub const SCALE_LANCZOS: i32 = 10;
pub const SCALE_GINSENG: i32 = 11;
pub const SCALE_EWA_GINSENG: i32 = 12;
pub const SCALE_EWA_HANN: i32 = 13;
pub const SCALE_CATMULL_ROM: i32 = SCALE_EWA_HANN + 2;
pub const SCALE_ROBIDOUX: i32 = 16;
pub const SCALE_ROBIDOUXSHARP: i32 = 17;
pub const SCALE_EWA_ROBIDOUX: i32 = 18;
pub const SCALE_EWA_ROBIDOUXSHARP: i32 = 19;
pub const SCALE_SINC: i32 = 20;
pub const SCALE_EWA_JINC: i32 = 21;
pub const SCALE_CUSTOM: i32 = 22;

/// Valid integer option values (`scale_values[]` in `utils.h`).
pub const SCALE_VALUES: [i32; 22] = [
    SCALE_BUILTIN,
    SCALE_SPLINE16,
    SCALE_SPLINE36,
    SCALE_SPLINE64,
    SCALE_MITCHELL,
    SCALE_BICUBIC,
    SCALE_EWA_LANCZOS,
    SCALE_NEAREST,
    SCALE_BILINEAR,
    SCALE_GAUSSIAN,
    SCALE_LANCZOS,
    SCALE_GINSENG,
    SCALE_EWA_GINSENG,
    SCALE_EWA_HANN,
    SCALE_CATMULL_ROM,
    SCALE_ROBIDOUX,
    SCALE_ROBIDOUXSHARP,
    SCALE_EWA_ROBIDOUX,
    SCALE_EWA_ROBIDOUXSHARP,
    SCALE_SINC,
    SCALE_EWA_JINC,
    SCALE_CUSTOM,
];

/// Human-readable labels matching `scale_text[]`.
pub const SCALE_TEXT: [&str; 22] = [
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

/// Mapping from `VLC_GLSCALE_*` option indices to `SCALE_*` indices
/// (`libplacebo_scale_map[]` in `utils.h`).
pub const LIBPLACEBO_SCALE_MAP: [i32; 21] = [
    SCALE_BUILTIN,
    SCALE_SPLINE16,
    SCALE_SPLINE36,
    SCALE_SPLINE64,
    SCALE_MITCHELL,
    SCALE_BICUBIC,
    SCALE_EWA_LANCZOS,
    SCALE_NEAREST,
    SCALE_BILINEAR,
    SCALE_GAUSSIAN,
    SCALE_LANCZOS,
    SCALE_GINSENG,
    SCALE_EWA_GINSENG,
    SCALE_EWA_HANN,
    SCALE_CATMULL_ROM,
    SCALE_ROBIDOUX,
    SCALE_ROBIDOUXSHARP,
    SCALE_EWA_ROBIDOUX,
    SCALE_EWA_ROBIDOUXSHARP,
    SCALE_SINC,
    SCALE_EWA_JINC,
];

/// Named libplacebo filter kernel presets referenced by `scale_config[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlFilterConfig {
    Spline16,
    Spline36,
    Spline64,
    Box,
    Triangle,
    Gaussian,
    Sinc,
    Lanczos,
    Ginseng,
    EwaJinc,
    EwaLanczos,
    EwaGinseng,
    EwaHann,
    Bicubic,
    CatmullRom,
    Mitchell,
    Robidoux,
    RobidouxSharp,
}

/// Lookup table `scale_config[]` indexed by `SCALE_*` constants.
pub const SCALE_CONFIG: [Option<PlFilterConfig>; 23] = [
    None,                                // SCALE_BUILTIN = 0
    Some(PlFilterConfig::Spline16),      // SCALE_SPLINE16 = 1
    Some(PlFilterConfig::Spline36),      // SCALE_SPLINE36 = 2
    Some(PlFilterConfig::Spline64),      // SCALE_SPLINE64 = 3
    Some(PlFilterConfig::Mitchell),      // SCALE_MITCHELL = 4
    Some(PlFilterConfig::Bicubic),       // SCALE_BICUBIC = 5
    Some(PlFilterConfig::EwaLanczos),    // SCALE_EWA_LANCZOS = 6
    Some(PlFilterConfig::Box),           // SCALE_NEAREST = 7
    Some(PlFilterConfig::Triangle),      // SCALE_BILINEAR = 8
    Some(PlFilterConfig::Gaussian),      // SCALE_GAUSSIAN = 9
    Some(PlFilterConfig::Lanczos),       // SCALE_LANCZOS = 10
    Some(PlFilterConfig::Ginseng),       // SCALE_GINSENG = 11
    Some(PlFilterConfig::EwaGinseng),    // SCALE_EWA_GINSENG = 12
    Some(PlFilterConfig::EwaHann),       // SCALE_EWA_HANN = 13
    None,                                // gap at 14 (SCALE_EWA_HANN + 1)
    Some(PlFilterConfig::CatmullRom),    // SCALE_CATMULL_ROM = 15
    Some(PlFilterConfig::Robidoux),      // SCALE_ROBIDOUX = 16
    Some(PlFilterConfig::RobidouxSharp), // SCALE_ROBIDOUXSHARP = 17
    Some(PlFilterConfig::Robidoux),      // SCALE_EWA_ROBIDOUX = 18
    Some(PlFilterConfig::RobidouxSharp), // SCALE_EWA_ROBIDOUXSHARP = 19
    Some(PlFilterConfig::Sinc),          // SCALE_SINC = 20
    Some(PlFilterConfig::EwaJinc),       // SCALE_EWA_JINC = 21
    None,                                // SCALE_CUSTOM = 22
];

/// Video orientation (`video_orientation_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Mirrors `ORIENT_IS_SWAP(orient)`: true when width and height are swapped
    /// (90° or 270° rotation).
    pub const fn is_swap(self) -> bool {
        matches!(
            self,
            Self::LeftTop | Self::LeftBottom | Self::RightTop | Self::RightBottom
        )
    }
}

/// 2D floating-point rectangle (`struct pl_rect2df`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlRect2df {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Libplacebo frame rotation (`pl_rotation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlRotation {
    #[default]
    Rotation0 = 0,
    Rotation90 = 1,
    Rotation180 = 2,
    Rotation270 = 3,
}

/// Libplacebo color channel identifiers (`PL_CHANNEL_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlChannel {
    #[default]
    R = 0,
    G = 1,
    B = 2,
    A = 3,
}

/// Color primaries (`enum pl_color_primaries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorPrimaries {
    #[default]
    Unknown,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt470M,
    Bt2020,
    DciP3,
}

/// Transfer function (`enum pl_color_transfer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorTransfer {
    #[default]
    Unknown,
    Bt1886,
    Srgb,
    Linear,
    Pq,
    Hlg,
}

/// Color system (`enum pl_color_system`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorSystem {
    #[default]
    Unknown,
    Bt601,
    Bt709,
    Bt2020Nc,
    Rgb,
    Xyz,
    DolbyVision,
}

/// Signal range (`enum pl_color_levels`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlColorLevels {
    #[default]
    Unknown,
    Tv,
    Pc,
}

/// Alpha mode (`enum pl_alpha_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlAlphaMode {
    #[default]
    Unknown,
    Independent,
    Premultiplied,
}

/// HDR luminance scale (`enum pl_hdr_scaling`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlHdrScale {
    Linear,
    Pq,
    Nits,
}

/// Rescale HDR luminance values between `PlHdrScale` units (`pl_hdr_rescale`).
///
/// Implements the SMPTE ST 2084 PQ EOTF / OETF between normalized PQ [0, 1]
/// and absolute nits (cd/m^2, peak 10000 nits).
pub fn pl_hdr_rescale(from: PlHdrScale, to: PlHdrScale, value: f32) -> f32 {
    if from == to {
        return value;
    }

    const PQ_M1: f64 = 2610.0 / 16384.0;
    const PQ_M2: f64 = 2523.0 / 32.0;
    const PQ_C1: f64 = 3424.0 / 4096.0;
    const PQ_C2: f64 = 2413.0 / 128.0;
    const PQ_C3: f64 = 2392.0 / 128.0;
    const PEAK_NITS: f64 = 10_000.0;

    let nits = match from {
        PlHdrScale::Nits => value as f64,
        PlHdrScale::Linear => value as f64 * PEAK_NITS,
        PlHdrScale::Pq => {
            let v = (value as f64).clamp(0.0, 1.0);
            let p = v.powf(1.0 / PQ_M2);
            let num = (p - PQ_C1).max(0.0);
            let den = (PQ_C2 - PQ_C3 * p).max(1e-12);
            PEAK_NITS * (num / den).powf(1.0 / PQ_M1)
        }
    };

    match to {
        PlHdrScale::Nits => nits as f32,
        PlHdrScale::Linear => (nits / PEAK_NITS) as f32,
        PlHdrScale::Pq => {
            let y = (nits / PEAK_NITS).clamp(0.0, 1.0);
            let ym1 = y.powf(PQ_M1);
            let num = PQ_C1 + PQ_C2 * ym1;
            let den = 1.0 + PQ_C3 * ym1;
            (num / den).powf(PQ_M2) as f32
        }
    }
}

/// HDR metadata (`struct pl_hdr_metadata`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlHdrMetadata {
    pub min_luma: f32,
    pub max_luma: f32,
    pub max_cll: f32,
    pub max_fall: f32,
}

/// Color space description (`struct pl_color_space`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlColorSpace {
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub hdr: PlHdrMetadata,
}

/// Bit depth representation (`struct pl_bit_encoding`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlBitEncoding {
    pub sample_depth: u8,
    pub color_depth: u8,
    pub bit_shift: u8,
}

/// Dolby Vision reshape method (`VLC_DOVI_RESHAPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DoviReshapeMethod {
    #[default]
    Polynomial = 0,
    Mmr = 1,
}

/// Per-component VLC Dolby Vision reshaping curve (`struct vlc_dovi_reshape_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDoviReshape {
    pub num_pivots: usize,
    pub pivots: [u16; 9],
    pub mapping_idc: [DoviReshapeMethod; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: i64,
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

impl Default for VlcDoviReshape {
    fn default() -> Self {
        Self {
            num_pivots: 0,
            pivots: [0; 9],
            mapping_idc: [DoviReshapeMethod::Polynomial; 8],
            poly_order: [0; 8],
            poly_coef: [[0; 3]; 8],
            mmr_order: [0; 8],
            mmr_constant: 0,
            mmr_coef: [[[0; 7]; 3]; 8],
        }
    }
}

/// VLC Dolby Vision RPU metadata (`vlc_video_dovi_metadata_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoDoviMetadata {
    pub coef_log2_denom: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub vdr_bit_depth: u8,
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub curves: [VlcDoviReshape; 3],
}

impl Default for VlcVideoDoviMetadata {
    fn default() -> Self {
        Self {
            coef_log2_denom: 13,
            bl_bit_depth: 10,
            el_bit_depth: 10,
            vdr_bit_depth: 12,
            source_min_pq: 0,
            source_max_pq: 0,
            nonlinear_offset: [0.0; 3],
            nonlinear_matrix: [0.0; 9],
            linear_matrix: [0.0; 9],
            curves: Default::default(),
        }
    }
}

/// Libplacebo per-component reshape data (`struct pl_reshape_data`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlReshapeData {
    pub num_pivots: usize,
    pub pivots: [f32; 9],
    pub method: [DoviReshapeMethod; 8],
    pub poly_coeffs: [[f32; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [f32; 8],
    pub mmr_coeffs: [[[f32; 7]; 3]; 8],
}

impl Default for PlReshapeData {
    fn default() -> Self {
        Self {
            num_pivots: 0,
            pivots: [0.0; 9],
            method: [DoviReshapeMethod::Polynomial; 8],
            poly_coeffs: [[0.0; 3]; 8],
            mmr_order: [0; 8],
            mmr_constant: [0.0; 8],
            mmr_coeffs: [[[0.0; 7]; 3]; 8],
        }
    }
}

/// Libplacebo Dolby Vision metadata (`struct pl_dovi_metadata`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlDoviMetadata {
    pub nonlinear_offset: [f32; 3],
    pub nonlinear: [f32; 9],
    pub linear: [f32; 9],
    pub comp: [PlReshapeData; 3],
}

/// Convert `VlcVideoDoviMetadata` into `PlDoviMetadata` (`vlc_placebo_DoviMetadata`).
pub fn vlc_placebo_dovi_metadata(src: &VlcVideoDoviMetadata, dst: &mut PlDoviMetadata) {
    dst.nonlinear_offset = src.nonlinear_offset;
    dst.nonlinear = src.nonlinear_matrix;
    dst.linear = src.linear_matrix;

    let pivot_denom = ((1u64 << src.bl_bit_depth.min(30)) - 1).max(1) as f32;
    let pivot_scale = 1.0f32 / pivot_denom;
    let coef_scale = 1.0f32 / (1u64 << src.coef_log2_denom.min(30)) as f32;

    for (csrc, cdst) in src.curves.iter().zip(dst.comp.iter_mut()) {
        let num_pivots = csrc.num_pivots.min(csrc.pivots.len());
        cdst.num_pivots = num_pivots;
        for i in 0..num_pivots {
            cdst.pivots[i] = pivot_scale * csrc.pivots[i] as f32;
        }
        let segments = num_pivots.saturating_sub(1).min(8);
        for i in 0..segments {
            cdst.method[i] = csrc.mapping_idc[i];
            match csrc.mapping_idc[i] {
                DoviReshapeMethod::Polynomial => {
                    for k in 0..3 {
                        cdst.poly_coeffs[i][k] = if k <= csrc.poly_order[i] as usize {
                            coef_scale * csrc.poly_coef[i][k] as f32
                        } else {
                            0.0
                        };
                    }
                }
                DoviReshapeMethod::Mmr => {
                    cdst.mmr_order[i] = csrc.mmr_order[i];
                    cdst.mmr_constant[i] = coef_scale * csrc.mmr_constant as f32;
                    let order = (csrc.mmr_order[i] as usize).min(3);
                    for j in 0..order {
                        for k in 0..7 {
                            cdst.mmr_coeffs[i][j][k] = coef_scale * csrc.mmr_coef[i][j][k] as f32;
                        }
                    }
                }
            }
        }
    }
}

/// Color representation (`struct pl_color_repr`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlColorRepr {
    pub sys: PlColorSystem,
    pub alpha: PlAlphaMode,
    pub levels: PlColorLevels,
    pub bits: PlBitEncoding,
    pub has_dovi: bool,
    pub dovi: Option<PlDoviMetadata>,
}

/// Wrapped libplacebo texture handle (`pl_tex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlTex {
    pub id: u64,
    pub texture: u32,
    pub framebuffer: u32,
    pub width: u32,
    pub height: u32,
    pub target: u32,
    pub iformat: u32,
}

/// Parameters for `pl_opengl_wrap` (`struct pl_opengl_wrap_params`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlOpenglWrapParams {
    pub texture: u32,
    pub framebuffer: u32,
    pub width: u32,
    pub height: u32,
    pub target: u32,
    pub iformat: u32,
}

/// Plane description in `pl_frame` (`struct pl_plane`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlPlane {
    pub texture: Option<PlTex>,
    pub components: u8,
    pub component_mapping: [PlChannel; 4],
}

/// Frame passed to `pl_render_image` (`struct pl_frame`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlFrame {
    pub num_planes: usize,
    pub planes: [PlPlane; PICTURE_PLANE_MAX],
    pub repr: PlColorRepr,
    pub color: PlColorSpace,
    pub rotation: PlRotation,
    pub crop: PlRect2df,
}

/// Render parameters (`struct pl_render_params`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PlRenderParams {
    pub upscaler: Option<PlFilterConfig>,
    pub downscaler: Option<PlFilterConfig>,
}

pub const PL_RENDER_DEFAULT_PARAMS: PlRenderParams = PlRenderParams {
    upscaler: None,
    downscaler: None,
};

/// Input Dolby Vision format flags (`fmt->dovi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcFormatDovi {
    pub rpu_present: bool,
    pub el_present: bool,
}

/// Simplified VLC `video_format_t` fields read by `pl_scale.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub orientation: VideoOrientation,
    pub primaries: PlColorPrimaries,
    pub transfer: PlColorTransfer,
    pub space: PlColorSystem,
    pub full_range: bool,
    pub bit_depth: u8,
    pub dovi: VlcFormatDovi,
}

/// OpenGL sampler (`struct vlc_gl_sampler`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSampler {
    pub fmt_in: VideoFormat,
    pub tex_count: usize,
    pub tex_widths: [u32; PICTURE_PLANE_MAX],
    pub tex_heights: [u32; PICTURE_PLANE_MAX],
    pub tex_target: u32,
}

impl Default for VlcGlSampler {
    fn default() -> Self {
        Self {
            fmt_in: VideoFormat::default(),
            tex_count: 1,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            tex_target: GL_TEXTURE_2D,
        }
    }
}

/// OpenGL picture (`struct vlc_gl_picture`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Column-major 2x3 affine matrix `[a, d, b, e, c, f]`.
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Convert picture coordinates to texture coordinates (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords_in_place(&self, coords: &mut [f32]) {
        let mtx = &self.mtx;
        for pair in coords.chunks_exact_mut(2) {
            let x = pair[0];
            let y = pair[1];
            pair[0] = mtx[0] * x + mtx[2] * y + mtx[4];
            pair[1] = mtx[1] * x + mtx[3] * y + mtx[5];
        }
    }
}

/// Per-frame metadata (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub dovi_rpu: Option<VlcVideoDoviMetadata>,
    pub orientation: VideoOrientation,
}

/// Texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

/// Configuration chain (`config_chain_t`) used when opening the filter.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FilterConfig {
    pub options: HashMap<String, VlcValue>,
}

impl FilterConfig {
    pub fn set_int(&mut self, name: &str, value: i64) {
        let key = format!("{CFG_PREFIX}{name}");
        self.options.insert(key, VlcValue::Int(value));
    }

    pub fn inherit_integer(&self, full_name: &str, default: i32) -> i32 {
        match self.options.get(full_name) {
            Some(VlcValue::Int(v)) => (*v).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            _ => default,
        }
    }
}

/// Abstraction over OpenGL vtable state (`struct vlc_gl_api`).
pub trait GlApiBackend: fmt::Debug {
    fn get_draw_framebuffer_binding(&self) -> u32;
    fn bind_draw_framebuffer(&mut self, framebuffer: u32);
}

/// Default in-memory OpenGL API implementation for headless/test execution.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoftwareGlApi {
    pub draw_framebuffer_binding: u32,
    pub bind_history: Vec<u32>,
}

impl GlApiBackend for SoftwareGlApi {
    fn get_draw_framebuffer_binding(&self) -> u32 {
        self.draw_framebuffer_binding
    }

    fn bind_draw_framebuffer(&mut self, framebuffer: u32) {
        self.draw_framebuffer_binding = framebuffer;
        self.bind_history.push(framebuffer);
    }
}

/// Abstraction over `pl_gpu` / `pl_opengl` / `pl_renderer` lifecycle and rendering.
pub trait PlaceboBackend: fmt::Debug {
    fn wrap_opengl(&mut self, params: &PlOpenglWrapParams) -> VlcResult<PlTex>;
    fn destroy_texture(&mut self, tex: PlTex);
    fn render_image(
        &mut self,
        frame_in: &PlFrame,
        frame_out: &PlFrame,
        params: &PlRenderParams,
    ) -> VlcResult<()>;
}

/// Recorded render invocation for deterministic verification.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedRender {
    pub frame_in: PlFrame,
    pub frame_out: PlFrame,
    pub params: PlRenderParams,
}

/// Pure-Rust software `PlaceboBackend` tracking wrapped textures, destruction,
/// and rendered frames.
#[derive(Debug, Clone, Default)]
pub struct SoftwarePlaceboBackend {
    next_tex_id: u64,
    pub live_textures: Vec<PlTex>,
    pub destroyed_textures: Vec<PlTex>,
    pub renders: Vec<RecordedRender>,
    pub fail_wrap_after: Option<usize>,
    pub fail_render: bool,
    wrap_calls: usize,
}

impl PlaceboBackend for SoftwarePlaceboBackend {
    fn wrap_opengl(&mut self, params: &PlOpenglWrapParams) -> VlcResult<PlTex> {
        if let Some(limit) = self.fail_wrap_after {
            if self.wrap_calls >= limit {
                return Err(VlcError::Generic("pl_opengl_wrap failed".to_owned()));
            }
        }
        self.wrap_calls += 1;
        self.next_tex_id += 1;
        let tex = PlTex {
            id: self.next_tex_id,
            texture: params.texture,
            framebuffer: params.framebuffer,
            width: params.width,
            height: params.height,
            target: params.target,
            iformat: params.iformat,
        };
        self.live_textures.push(tex);
        Ok(tex)
    }

    fn destroy_texture(&mut self, tex: PlTex) {
        if let Some(pos) = self.live_textures.iter().position(|t| t.id == tex.id) {
            self.live_textures.remove(pos);
        }
        self.destroyed_textures.push(tex);
    }

    fn render_image(
        &mut self,
        frame_in: &PlFrame,
        frame_out: &PlFrame,
        params: &PlRenderParams,
    ) -> VlcResult<()> {
        if self.fail_render {
            return Err(VlcError::Generic("pl_render_image failed".to_owned()));
        }
        self.renders.push(RecordedRender {
            frame_in: frame_in.clone(),
            frame_out: frame_out.clone(),
            params: *params,
        });
        Ok(())
    }
}

/// Helper mirroring `vlc_placebo_ColorRepr`.
pub fn vlc_placebo_color_repr(fmt: &VideoFormat) -> PlColorRepr {
    let sys = if fmt.space != PlColorSystem::Unknown {
        fmt.space
    } else {
        PlColorSystem::Bt709
    };
    let depth = if fmt.bit_depth == 0 { 8 } else { fmt.bit_depth };
    PlColorRepr {
        sys,
        alpha: PlAlphaMode::Premultiplied,
        levels: if fmt.full_range {
            PlColorLevels::Pc
        } else {
            PlColorLevels::Tv
        },
        bits: PlBitEncoding {
            sample_depth: depth,
            color_depth: depth,
            bit_shift: 0,
        },
        has_dovi: false,
        dovi: None,
    }
}

/// Helper mirroring `vlc_placebo_ColorSpace`.
pub fn vlc_placebo_color_space(fmt: &VideoFormat) -> PlColorSpace {
    PlColorSpace {
        primaries: fmt.primaries,
        transfer: fmt.transfer,
        hdr: PlHdrMetadata::default(),
    }
}

/// Helper mirroring `vlc_placebo_PlaneComponents`.
///
/// Populates `planes` for `tex_count` planes and returns the plane count.
pub fn vlc_placebo_plane_components(
    fmt: &VideoFormat,
    tex_count: usize,
    planes: &mut [PlPlane; PICTURE_PLANE_MAX],
) -> usize {
    let _ = fmt;
    let count = tex_count.min(PICTURE_PLANE_MAX);
    match count {
        0 => 0,
        1 => {
            planes[0] = PlPlane {
                texture: None,
                components: 4,
                component_mapping: [PlChannel::R, PlChannel::G, PlChannel::B, PlChannel::A],
            };
            1
        }
        2 => {
            planes[0] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::R, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[1] = PlPlane {
                texture: None,
                components: 2,
                component_mapping: [PlChannel::G, PlChannel::B, PlChannel::R, PlChannel::R],
            };
            2
        }
        3 => {
            planes[0] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::R, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[1] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::G, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[2] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::B, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            3
        }
        _ => {
            planes[0] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::R, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[1] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::G, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[2] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::B, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            planes[3] = PlPlane {
                texture: None,
                components: 1,
                component_mapping: [PlChannel::A, PlChannel::R, PlChannel::R, PlChannel::R],
            };
            4
        }
    }
}

/// Destroy an array of wrapped libplacebo textures (`DestroyTextures`).
pub fn destroy_textures<B: PlaceboBackend>(backend: &mut B, textures: &[PlTex]) {
    for &tex in textures {
        backend.destroy_texture(tex);
    }
}

/// Wrap raw OpenGL input textures into `PlTex` handles (`WrapTextures`).
pub fn wrap_textures<B: PlaceboBackend>(
    backend: &mut B,
    textures: &[u32],
    tex_widths: &[u32],
    tex_heights: &[u32],
    tex_target: u32,
) -> VlcResult<Vec<PlTex>> {
    let count = textures
        .len()
        .min(tex_widths.len())
        .min(tex_heights.len());
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let params = PlOpenglWrapParams {
            texture: textures[i],
            framebuffer: 0,
            width: tex_widths[i],
            height: tex_heights[i],
            target: tex_target,
            iformat: GL_RGBA8,
        };
        match backend.wrap_opengl(&params) {
            Ok(tex) => out.push(tex),
            Err(err) => {
                destroy_textures(backend, &out);
                return Err(err);
            }
        }
    }
    Ok(out)
}

/// Wrap the destination OpenGL framebuffer into a `PlTex` handle (`WrapFramebuffer`).
pub fn wrap_framebuffer<B: PlaceboBackend>(
    backend: &mut B,
    framebuffer: u32,
    width: u32,
    height: u32,
) -> VlcResult<PlTex> {
    let params = PlOpenglWrapParams {
        texture: 0,
        framebuffer,
        width,
        height,
        target: 0,
        iformat: GL_RGBA8,
    };
    backend.wrap_opengl(&params)
}

/// Internal filter state (`struct sys` in `pl_scale.c`).
#[derive(Debug, Clone)]
pub struct PlScaleSys {
    pub frame_in: PlFrame,
    pub frame_out: PlFrame,
    pub render_params: PlRenderParams,
    pub dovi_metadata: PlDoviMetadata,
    pub out_width: u32,
    pub out_height: u32,
}

/// Validate a scaler option index and resolve its `PlFilterConfig`.
fn resolve_scaler_config(scaler: i32, role: &str) -> VlcResult<Option<PlFilterConfig>> {
    if scaler < 0
        || (scaler as usize) >= SCALE_VALUES.len()
        || (scaler as usize) >= LIBPLACEBO_SCALE_MAP.len()
        || scaler == SCALE_CUSTOM
    {
        return Err(VlcError::Unsupported(format!(
            "Unsupported {role}: {scaler}"
        )));
    }
    let mapped_idx = LIBPLACEBO_SCALE_MAP[scaler as usize] as usize;
    Ok(SCALE_CONFIG[mapped_idx])
}

/// OpenGL scaler filter using libplacebo (`pl_scale.c`).
#[derive(Debug)]
pub struct PlScaleFilter<G: GlApiBackend, P: PlaceboBackend> {
    pub gl_api: G,
    pub placebo: P,
    pub sampler: VlcGlSampler,
    pub sys: PlScaleSys,
    closed: bool,
}

impl<G: GlApiBackend, P: PlaceboBackend> PlScaleFilter<G, P> {
    /// Open and initialize the `pl_scale` OpenGL filter (`Open`).
    pub fn open(
        gl_api: G,
        placebo: P,
        config: &FilterConfig,
        sampler: VlcGlSampler,
        size_out: &mut VlcGlTexSize,
    ) -> VlcResult<Self> {
        if sampler.tex_count == 0 || sampler.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "Invalid sampler tex_count: {}",
                sampler.tex_count
            )));
        }

        // By default, do not scale. The dimensions will be modified dynamically
        // by request_output_size().
        let mut width = sampler.tex_widths[0];
        let mut height = sampler.tex_heights[0];
        if sampler.fmt_in.orientation.is_swap() {
            // The output is upright.
            width = sampler.tex_heights[0];
            height = sampler.tex_widths[0];
        }

        let upscaler = config.inherit_integer("plscale-upscaler", SCALE_BUILTIN);
        let downscaler = config.inherit_integer("plscale-downscaler", SCALE_BUILTIN);

        let upscaler_cfg = resolve_scaler_config(upscaler, "upscaler")?;
        let downscaler_cfg = resolve_scaler_config(downscaler, "downscaler")?;

        let mut frame_in = PlFrame {
            num_planes: sampler.tex_count,
            planes: [PlPlane::default(); PICTURE_PLANE_MAX],
            repr: vlc_placebo_color_repr(&sampler.fmt_in),
            color: vlc_placebo_color_space(&sampler.fmt_in),
            rotation: PlRotation::Rotation0,
            crop: PlRect2df::default(),
        };

        let dovi_metadata = PlDoviMetadata::default();
        if sampler.fmt_in.dovi.rpu_present && !sampler.fmt_in.dovi.el_present {
            frame_in.color.primaries = PlColorPrimaries::Bt2020;
            frame_in.color.transfer = PlColorTransfer::Pq;
            frame_in.repr.sys = PlColorSystem::DolbyVision;
            frame_in.repr.has_dovi = true;
            frame_in.repr.dovi = Some(dovi_metadata.clone());
        }

        let plane_count = vlc_placebo_plane_components(
            &sampler.fmt_in,
            sampler.tex_count,
            &mut frame_in.planes,
        );
        if plane_count != sampler.tex_count {
            return Err(VlcError::Generic(format!(
                "Unexpected plane count ({plane_count}) != tex count ({})",
                sampler.tex_count
            )));
        }

        let mut out_planes = [PlPlane::default(); PICTURE_PLANE_MAX];
        out_planes[0] = PlPlane {
            texture: None,
            components: 4,
            component_mapping: [PlChannel::R, PlChannel::G, PlChannel::B, PlChannel::A],
        };
        let frame_out = PlFrame {
            num_planes: 1,
            planes: out_planes,
            ..PlFrame::default()
        };

        let mut render_params = PL_RENDER_DEFAULT_PARAMS;
        render_params.upscaler = upscaler_cfg;
        render_params.downscaler = downscaler_cfg;

        size_out.width = width;
        size_out.height = height;

        let sys = PlScaleSys {
            frame_in,
            frame_out,
            render_params,
            dovi_metadata,
            out_width: width,
            out_height: height,
        };

        Ok(Self {
            gl_api,
            placebo,
            sampler,
            sys,
            closed: false,
        })
    }

    /// Render the input picture to the active OpenGL framebuffer (`Draw`).
    pub fn draw(&mut self, pic: &VlcGlPicture, meta: &VlcGlInputMeta) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("filter already closed".to_owned()));
        }

        if pic.mtx_has_changed {
            let mtx = &pic.mtx;
            // The direction is either horizontal or vertical, and the two
            // vectors are orthogonal.
            if !((mtx[1] == 0.0 && mtx[2] == 0.0) || (mtx[0] == 0.0 && mtx[3] == 0.0)) {
                return Err(VlcError::InvalidArg(
                    "Non-orthogonal picture transform matrix".to_owned(),
                ));
            }

            // Is the video rotated by 90° (or 270°)?
            let rotated90 = mtx[0] == 0.0;

            self.sys.frame_in.rotation = if rotated90 {
                PlRotation::Rotation90
            } else {
                PlRotation::Rotation0
            };

            let mut coords = [
                if rotated90 { 1.0 } else { 0.0 },
                0.0,
                if rotated90 { 0.0 } else { 1.0 },
                1.0,
            ];
            pic.to_tex_coords_in_place(&mut coords);

            let w = self.sampler.tex_widths[0] as f32;
            let h = self.sampler.tex_heights[0] as f32;
            self.sys.frame_in.crop = PlRect2df {
                x0: coords[0] * w,
                y0: coords[1] * h,
                x1: coords[2] * w,
                y1: coords[3] * h,
            };
        }

        if self.sys.frame_in.repr.has_dovi {
            if let Some(rpu) = &meta.dovi_rpu {
                vlc_placebo_dovi_metadata(rpu, &mut self.sys.dovi_metadata);
                self.sys.frame_in.repr.dovi = Some(self.sys.dovi_metadata.clone());
                const SCALE: f32 = 1.0 / ((1u32 << 12) - 1) as f32;
                self.sys.frame_in.color.hdr.min_luma = pl_hdr_rescale(
                    PlHdrScale::Pq,
                    PlHdrScale::Nits,
                    SCALE * rpu.source_min_pq as f32,
                );
                self.sys.frame_in.color.hdr.max_luma = pl_hdr_rescale(
                    PlHdrScale::Pq,
                    PlHdrScale::Nits,
                    SCALE * rpu.source_max_pq as f32,
                );
            }
        }

        let final_draw_framebuffer = self.gl_api.get_draw_framebuffer_binding();
        let tex_count = self.sampler.tex_count;

        let texs_in = match wrap_textures(
            &mut self.placebo,
            &pic.textures[..tex_count],
            &self.sampler.tex_widths[..tex_count],
            &self.sampler.tex_heights[..tex_count],
            self.sampler.tex_target,
        ) {
            Ok(texs) => texs,
            Err(err) => {
                self.gl_api.bind_draw_framebuffer(final_draw_framebuffer);
                return Err(err);
            }
        };

        for (i, &tex) in texs_in.iter().enumerate() {
            self.sys.frame_in.planes[i].texture = Some(tex);
        }

        let result = match wrap_framebuffer(
            &mut self.placebo,
            final_draw_framebuffer,
            self.sys.out_width,
            self.sys.out_height,
        ) {
            Ok(tex_out) => {
                self.sys.frame_out.planes[0].texture = Some(tex_out);
                let render_res = self.placebo.render_image(
                    &self.sys.frame_in,
                    &self.sys.frame_out,
                    &self.sys.render_params,
                );
                self.sys.frame_out.planes[0].texture = None;
                destroy_textures(&mut self.placebo, &[tex_out]);
                render_res
            }
            Err(err) => Err(err),
        };

        for i in 0..tex_count {
            self.sys.frame_in.planes[i].texture = None;
        }
        destroy_textures(&mut self.placebo, &texs_in);
        self.gl_api.bind_draw_framebuffer(final_draw_framebuffer);

        result
    }

    /// Update the desired output size (`RequestOutputSize`).
    pub fn request_output_size(
        &mut self,
        req: &VlcGlTexSize,
        _optimal_in: Option<&mut VlcGlTexSize>,
    ) -> VlcResult<()> {
        self.sys.out_width = req.width;
        self.sys.out_height = req.height;
        Ok(())
    }

    /// Release filter resources (`Close`).
    pub fn close(&mut self) {
        self.closed = true;
        for plane in &mut self.sys.frame_in.planes {
            plane.texture = None;
        }
        for plane in &mut self.sys.frame_out.planes {
            plane.texture = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_sampler(orientation: VideoOrientation) -> VlcGlSampler {
        VlcGlSampler {
            fmt_in: VideoFormat {
                orientation,
                ..VideoFormat::default()
            },
            tex_count: 1,
            tex_widths: [1920, 0, 0, 0],
            tex_heights: [1080, 0, 0, 0],
            tex_target: GL_TEXTURE_2D,
        }
    }

    #[test]
    fn open_swaps_dimensions_and_validates_scalers() {
        let mut cfg = FilterConfig::default();
        cfg.set_int("upscaler", VLC_GLSCALE_SPLINE36 as i64);
        cfg.set_int("downscaler", VLC_GLSCALE_MITCHELL as i64);

        let mut size_out = VlcGlTexSize::default();
        let filter = PlScaleFilter::open(
            SoftwareGlApi::default(),
            SoftwarePlaceboBackend::default(),
            &cfg,
            sample_sampler(VideoOrientation::LeftTop),
            &mut size_out,
        )
        .expect("valid scaler config should open");

        assert_eq!(size_out, VlcGlTexSize { width: 1080, height: 1920 });
        assert_eq!(filter.sys.render_params.upscaler, Some(PlFilterConfig::Spline36));
        assert_eq!(filter.sys.render_params.downscaler, Some(PlFilterConfig::Mitchell));

        // SCALE_CUSTOM and negative/out-of-range values must be rejected.
        let mut bad_cfg = FilterConfig::default();
        bad_cfg.set_int("upscaler", SCALE_CUSTOM as i64);
        let mut unused_out = VlcGlTexSize::default();
        let err = PlScaleFilter::open(
            SoftwareGlApi::default(),
            SoftwarePlaceboBackend::default(),
            &bad_cfg,
            sample_sampler(VideoOrientation::TopLeft),
            &mut unused_out,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn draw_computes_rotated_crop_and_restores_framebuffer() {
        let mut cfg = FilterConfig::default();
        cfg.set_int("upscaler", VLC_GLSCALE_EWA_LANCZOS as i64);

        let mut size_out = VlcGlTexSize::default();
        let gl_api = SoftwareGlApi {
            draw_framebuffer_binding: 42,
            bind_history: Vec::new(),
        };

        let mut filter = PlScaleFilter::open(
            gl_api,
            SoftwarePlaceboBackend::default(),
            &cfg,
            sample_sampler(VideoOrientation::TopLeft),
            &mut size_out,
        )
        .expect("open succeeds");

        filter
            .request_output_size(&VlcGlTexSize { width: 3840, height: 2160 }, None)
            .expect("resize succeeds");

        // 90° clockwise rotation matrix: column-major [0, 1, -1, 0, 1, 0]
        // maps (1,0)->(0,1) and (0,1)->(1,0).
        let pic = VlcGlPicture {
            textures: [7, 0, 0, 0],
            mtx: [0.0, 1.0, -1.0, 0.0, 1.0, 0.0],
            mtx_has_changed: true,
        };
        let meta = VlcGlInputMeta::default();

        filter.draw(&pic, &meta).expect("draw succeeds");

        assert_eq!(filter.sys.frame_in.rotation, PlRotation::Rotation90);
        assert_eq!(
            filter.sys.frame_in.crop,
            PlRect2df {
                x0: 1920.0,
                y0: 1080.0,
                x1: 0.0,
                y1: 0.0,
            }
        );
        assert!(filter.placebo.live_textures.is_empty());
        assert_eq!(filter.placebo.destroyed_textures.len(), 2);
        assert_eq!(filter.gl_api.bind_history, vec![42]);
        assert_eq!(filter.placebo.renders.len(), 1);
        assert_eq!(filter.placebo.renders[0].frame_out.planes[0].texture.unwrap().width, 3840);
        assert_eq!(filter.placebo.renders[0].frame_out.planes[0].texture.unwrap().height, 2160);
    }

    #[test]
    fn draw_updates_dovi_hdr_luma_and_cleans_up_on_wrap_error() {
        let mut sampler = sample_sampler(VideoOrientation::TopLeft);
        sampler.fmt_in.dovi = VlcFormatDovi {
            rpu_present: true,
            el_present: false,
        };

        let mut size_out = VlcGlTexSize::default();
        let mut filter = PlScaleFilter::open(
            SoftwareGlApi {
                draw_framebuffer_binding: 9,
                bind_history: Vec::new(),
            },
            SoftwarePlaceboBackend::default(),
            &FilterConfig::default(),
            sampler,
            &mut size_out,
        )
        .expect("open with dovi succeeds");

        assert_eq!(filter.sys.frame_in.repr.sys, PlColorSystem::DolbyVision);
        assert_eq!(filter.sys.frame_in.color.primaries, PlColorPrimaries::Bt2020);
        assert_eq!(filter.sys.frame_in.color.transfer, PlColorTransfer::Pq);

        let rpu = VlcVideoDoviMetadata {
            source_min_pq: 0,
            source_max_pq: 4095,
            ..VlcVideoDoviMetadata::default()
        };
        let meta = VlcGlInputMeta {
            dovi_rpu: Some(rpu),
            ..VlcGlInputMeta::default()
        };
        let pic = VlcGlPicture {
            textures: [11, 0, 0, 0],
            ..VlcGlPicture::default()
        };

        filter.draw(&pic, &meta).expect("draw with dovi succeeds");
        assert!((filter.sys.frame_in.color.hdr.min_luma - 0.0).abs() < 1e-4);
        assert!((filter.sys.frame_in.color.hdr.max_luma - 10_000.0).abs() < 1.0);

        // Simulate framebuffer wrap failure after input texture wrap succeeds.
        filter.placebo.fail_wrap_after = Some(3);
        let err = filter.draw(&pic, &meta).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(filter.placebo.live_textures.is_empty());
        assert_eq!(*filter.gl_api.bind_history.last().unwrap(), 9);
    }

    #[test]
    fn pq_nits_roundtrip_and_scale_tables_consistency() {
        let nits = pl_hdr_rescale(PlHdrScale::Pq, PlHdrScale::Nits, 0.5);
        assert!(nits > 90.0 && nits < 100.0);
        let back = pl_hdr_rescale(PlHdrScale::Nits, PlHdrScale::Pq, nits);
        assert!((back - 0.5).abs() < 1e-5);

        assert_eq!(SCALE_VALUES.len(), SCALE_TEXT.len());
        assert_eq!(
            SCALE_CONFIG[LIBPLACEBO_SCALE_MAP[VLC_GLSCALE_EWA_JINC as usize] as usize],
            Some(PlFilterConfig::EwaJinc)
        );
    }
}
