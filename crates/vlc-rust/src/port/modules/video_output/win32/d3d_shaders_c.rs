//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d_shaders.c`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/win32/d3d_shaders.c` (and `d3d_shaders.h`)
//! - Copyright (C) 2017-2021 VLC authors and VideoLAN
//! - Author: Steve Lhomme <robux4@gmail.com>
//! - License: LGPL-2.1-or-later (and GPL-2.0-or-later compatible)

use crate::prelude::*;
use std::f32::consts::PI as PI_F32;
use std::f64::consts::PI as PI_F64;

/// Default SDR peak brightness in nits.
pub const DEFAULT_BRIGHTNESS: u32 = 100;
/// Default sRGB peak brightness in nits.
pub const DEFAULT_SRGB_BRIGHTNESS: u32 = 100;
/// Default HLG peak brightness in nits.
pub const MAX_HLG_BRIGHTNESS: u32 = 1000;
/// Default SMPTE ST.2084 (PQ) peak brightness in nits.
pub const MAX_PQ_BRIGHTNESS: u32 = 10000;

/// Unit sphere radius used for 360-degree equirectangular projection.
pub const SPHERE_RADIUS: f32 = 1.0;
/// Number of latitude/longitude subdivisions for the sphere mesh.
pub const SPHERE_SLICES: usize = 128;
pub const NB_LAT_BANDS: usize = SPHERE_SLICES;
pub const NB_LON_BANDS: usize = SPHERE_SLICES;

/// Default viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum viewpoint field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

pub const DXGI_MAX_SHADER_VIEW: usize = 4;
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Subset of `DXGI_FORMAT` values referenced by Direct3D shader setup and `DxgiIsRGBFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R8Unorm,
    R8G8Unorm,
    R16Unorm,
    R16G16Unorm,
    R8G8B8A8Unorm,
    R8G8B8A8UnormSrgb,
    B8G8R8A8Unorm,
    B8G8R8A8UnormSrgb,
    B8G8R8X8Unorm,
    R10G10B10A2Unorm,
    R16G16B16A16Unorm,
    R16G16B16A16Float,
    B5G6R5Unorm,
    Nv12,
    P010,
    P016,
    Yuy2,
    Ayuv,
    Y210,
    Y410,
    Y416,
    Opaque420,
}

/// DXGI pixel format descriptor (`d3d_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: DxgiFormat,
    pub alpha_texture: DxgiFormat,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [DxgiFormat; DXGI_MAX_SHADER_VIEW],
}

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: "B8G8R8A8",
            format_texture: DxgiFormat::B8G8R8A8Unorm,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"BGRA"),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 8,
            resource_factor: 1,
            resource_format: [
                DxgiFormat::B8G8R8A8Unorm,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
            ],
        }
    }
}

impl D3dFormat {
    /// Mirrors `DxgiIsRGBFormat(const d3d_format_t *)`.
    pub fn is_rgb_format(&self) -> bool {
        self.resource_format[0] != DxgiFormat::R8Unorm
            && self.resource_format[0] != DxgiFormat::R16Unorm
            && self.format_texture != DxgiFormat::Yuy2
            && self.format_texture != DxgiFormat::Ayuv
            && self.format_texture != DxgiFormat::Y210
            && self.format_texture != DxgiFormat::Y410
            && self.format_texture != DxgiFormat::Opaque420
    }
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video orientation (`video_orientation_t`).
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

/// Video transform (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R270 = 5,
    R90 = 6,
    AntiTranspose = 7,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
    Unsupported(u32),
}

/// Video format subset required by Direct3D shader setup (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub projection_mode: VideoProjectionMode,
}

/// Display target format metadata (`display_info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayInfo {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub b_full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: D3dFormat,
    pub orientation: VideoOrientation,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Srgb,
            color: VideoColorSpace::Bt709,
            b_full_range: true,
            luminance_peak: DEFAULT_BRIGHTNESS,
            pixel_format: D3dFormat::default(),
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Pixel shader constant buffer (`PS_CONSTANT_BUFFER`), 256-byte aligned layout.
#[derive(Debug, Clone, PartialEq)]
pub struct PsConstantBuffer {
    pub colorspace: [f32; 4 * 3],
    pub opacity: f32,
    pub luminance_scale: f32,
    pub boundary_x: f32,
    pub boundary_y: f32,
    pub padding: [f32; 48],
}

impl Default for PsConstantBuffer {
    fn default() -> Self {
        Self {
            colorspace: IDENTITY_4X3,
            opacity: 1.0,
            luminance_scale: 1.0,
            boundary_x: 1.0,
            boundary_y: 1.0,
            padding: [0.0; 48],
        }
    }
}

/// Vertex shader projection constant buffer (`VS_PROJECTION_CONST`), 256-byte aligned layout.
#[derive(Debug, Clone, PartialEq)]
pub struct VsProjectionConst {
    pub view: [f32; 4 * 4],
    pub zoom: [f32; 4 * 4],
    pub projection: [f32; 4 * 4],
    pub padding: [f32; 16],
}

impl Default for VsProjectionConst {
    fn default() -> Self {
        Self {
            view: [0.0; 16],
            zoom: [0.0; 16],
            projection: [0.0; 16],
            padding: [0.0; 16],
        }
    }
}

/// 3D vertex position component.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3dVertexPosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// 2D texture coordinate component.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3dVertexTexture {
    pub uv: [f32; 2],
}

/// Direct3D vertex (`d3d_vertex_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3dVertex {
    pub position: D3dVertexPosition,
    pub texture: D3dVertexTexture,
}

/// Textured quad state (`d3d_quad_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct D3dQuad {
    pub texture_format: D3dFormat,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub projection: VideoProjectionMode,
    pub width: u32,
    pub height: u32,
    pub shader_constants: PsConstantBuffer,
    pub vertex_constants: VsProjectionConst,
}

/// Compiled shader bytecode container (`d3d_shader_blob`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct D3dShaderBlob {
    pub buffer: Vec<u8>,
}

impl D3dShaderBlob {
    /// Releases the shader blob buffer (`D3D_ShaderBlobRelease`).
    pub fn release(&mut self) {
        self.buffer.clear();
        self.buffer.shrink_to_fit();
    }

    pub fn buf_size(&self) -> usize {
        self.buffer.len()
    }
}

/// Integer display rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// Mirrors `RECTWidth(r)`.
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    /// Mirrors `RECTHeight(r)`.
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl VlcViewpoint {
    /// Converts this viewpoint into a column-major 4x4 transform matrix (`vlc_viewpoint_to_4x4`).
    pub fn to_4x4(&self) -> [f32; 16] {
        let yaw = -self.yaw * PI_F32 / 180.0;
        let pitch = -self.pitch * PI_F32 / 180.0;
        let roll = -self.roll * PI_F32 / 180.0;

        let (s_p, c_p) = pitch.sin_cos();
        let x_rot = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, c_p, -s_p, 0.0],
            [0.0, s_p, c_p, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let (s_y, c_y) = yaw.sin_cos();
        let y_rot = [
            [c_y, 0.0, s_y, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-s_y, 0.0, c_y, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let (s_r, c_r) = roll.sin_cos();
        let z_rot = [
            [c_r, s_r, 0.0, 0.0],
            [-s_r, c_r, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let mut m = [0.0f32; 16];
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..4 {
                    for l in 0..4 {
                        m[4 * i + l] += y_rot[i][j] * x_rot[j][k] * z_rot[k][l];
                    }
                }
            }
        }
        m
    }
}

/// Returns the nominal peak luminance in nits for a video format's transfer function (`D3D_GetFormatLuminance`).
pub fn d3d_get_format_luminance(fmt: &VideoFormat) -> f32 {
    match fmt.transfer {
        VideoTransferFunc::SmpteSt2084 => MAX_PQ_BRIGHTNESS as f32,
        VideoTransferFunc::Hlg => MAX_HLG_BRIGHTNESS as f32,
        VideoTransferFunc::Bt470Bg
        | VideoTransferFunc::Bt470M
        | VideoTransferFunc::Bt709
        | VideoTransferFunc::Srgb => DEFAULT_BRIGHTNESS as f32,
        _ => DEFAULT_BRIGHTNESS as f32,
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
struct XyPrimary {
    x: f64,
    y: f64,
}

#[derive(Debug, Copy, Clone, PartialEq)]
struct Cie1931Primaries {
    red: XyPrimary,
    green: XyPrimary,
    blue: XyPrimary,
    white: XyPrimary,
}

const CIE_D65: XyPrimary = XyPrimary {
    x: 0.31271,
    y: 0.32902,
};
const CIE_C: XyPrimary = XyPrimary {
    x: 0.31006,
    y: 0.31616,
};

fn standard_primaries(primaries: VideoColorPrimaries) -> Option<Cie1931Primaries> {
    match primaries {
        VideoColorPrimaries::Bt601_525 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.630, y: 0.340 },
            green: XyPrimary { x: 0.310, y: 0.595 },
            blue: XyPrimary { x: 0.155, y: 0.070 },
            white: CIE_D65,
        }),
        VideoColorPrimaries::Bt601_625 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.640, y: 0.330 },
            green: XyPrimary { x: 0.290, y: 0.600 },
            blue: XyPrimary { x: 0.150, y: 0.060 },
            white: CIE_D65,
        }),
        VideoColorPrimaries::Bt709 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.640, y: 0.330 },
            green: XyPrimary { x: 0.300, y: 0.600 },
            blue: XyPrimary { x: 0.150, y: 0.060 },
            white: CIE_D65,
        }),
        VideoColorPrimaries::Bt2020 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.708, y: 0.292 },
            green: XyPrimary { x: 0.170, y: 0.797 },
            blue: XyPrimary { x: 0.131, y: 0.046 },
            white: CIE_D65,
        }),
        VideoColorPrimaries::DciP3 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.680, y: 0.320 },
            green: XyPrimary { x: 0.265, y: 0.690 },
            blue: XyPrimary { x: 0.150, y: 0.060 },
            white: CIE_D65,
        }),
        VideoColorPrimaries::Fcc1953 => Some(Cie1931Primaries {
            red: XyPrimary { x: 0.670, y: 0.330 },
            green: XyPrimary { x: 0.210, y: 0.710 },
            blue: XyPrimary { x: 0.140, y: 0.080 },
            white: CIE_C,
        }),
        VideoColorPrimaries::Undef => None,
    }
}

fn chromatic_adaptation(src_white: &XyPrimary, dst_white: &XyPrimary, _in_out: &mut [f64; 9]) {
    if (src_white.x - dst_white.x).abs() < 1e-6 && (src_white.y - dst_white.y).abs() < 1e-6 {
        return;
    }
    // Upstream VLC leaves chromatic adaptation as a no-op stub for differing white points.
}

fn float3x3_inverse(in_out: &mut [f64; 9]) {
    let (m00, m01, m02) = (in_out[0], in_out[1], in_out[2]);
    let (m10, m11, m12) = (in_out[3], in_out[4], in_out[5]);
    let (m20, m21, m22) = (in_out[6], in_out[7], in_out[8]);

    // Calculate the adjoint.
    in_out[0] = m11 * m22 - m21 * m12;
    in_out[1] = -(m01 * m22 - m21 * m02);
    in_out[2] = m01 * m12 - m11 * m02;
    in_out[3] = -(m10 * m22 - m20 * m12);
    in_out[4] = m00 * m22 - m20 * m02;
    in_out[5] = -(m00 * m12 - m10 * m02);
    in_out[6] = m10 * m21 - m20 * m11;
    in_out[7] = -(m00 * m21 - m20 * m01);
    in_out[8] = m00 * m11 - m10 * m01;

    // Calculate the determinant (adjoint * m == identity * det).
    let det = m00 * in_out[0] + m10 * in_out[1] + m20 * in_out[2];
    let inv_det = 1.0 / det;

    for v in in_out.iter_mut() {
        *v *= inv_det;
    }
}

fn float3x3_multiply(m1: &mut [f64; 9], m2: &[f64; 9]) {
    let (a00, a01, a02) = (m1[0], m1[1], m1[2]);
    let (a10, a11, a12) = (m1[3], m1[4], m1[5]);
    let (a20, a21, a22) = (m1[6], m1[7], m1[8]);

    for i in 0..3 {
        m1[i] = a00 * m2[i] + a01 * m2[i + 3] + a02 * m2[i + 6];
        m1[i + 3] = a10 * m2[i] + a11 * m2[i + 3] + a12 * m2[i + 6];
        m1[i + 6] = a20 * m2[i] + a21 * m2[i + 3] + a22 * m2[i + 6];
    }
}

fn float3_multiply(input: &[f64; 3], mult: &[f64; 9]) -> [f64; 3] {
    let mut out = [0.0f64; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = mult[i] * input[0] + mult[i + 3] * input[1] + mult[i + 6] * input[2];
    }
    out
}

fn get_rgb2xyz_matrix(primaries: &Cie1931Primaries) -> [f64; 9] {
    let x = [
        primaries.red.x / primaries.red.y,
        1.0,
        (1.0 - primaries.red.x - primaries.red.y) / primaries.red.y,
    ];
    let y = [
        primaries.green.x / primaries.green.y,
        1.0,
        (1.0 - primaries.green.x - primaries.green.y) / primaries.green.y,
    ];
    let z = [
        primaries.blue.x / primaries.blue.y,
        1.0,
        (1.0 - primaries.blue.x - primaries.blue.y) / primaries.blue.y,
    ];

    let mut w_to_s = [
        x[0], x[1], x[2], //
        y[0], y[1], y[2], //
        z[0], z[1], z[2], //
    ];

    float3x3_inverse(&mut w_to_s);

    let w = [
        primaries.white.x / primaries.white.y,
        1.0,
        (1.0 - primaries.white.x - primaries.white.y) / primaries.white.y,
    ];

    let s = float3_multiply(&w, &w_to_s);

    [
        s[0] * x[0],
        s[1] * y[0],
        s[2] * z[0],
        s[0] * x[1],
        s[1] * y[1],
        s[2] * z[1],
        s[0] * x[2],
        s[1] * y[2],
        s[2] * z[2],
    ]
}

fn get_xyz2rgb_matrix(primaries: &Cie1931Primaries) -> [f64; 9] {
    let mut out = get_rgb2xyz_matrix(primaries);
    float3x3_inverse(&mut out);
    out
}

/// Computes the 4x3 color-primaries conversion matrix from `src` to `dst` (`GetPrimariesTransform`).
pub fn get_primaries_transform(src: VideoColorPrimaries, dst: VideoColorPrimaries) -> [f32; 12] {
    let (Some(p_src), Some(p_dst)) = (standard_primaries(src), standard_primaries(dst)) else {
        return IDENTITY_4X3;
    };

    let mut rgb2xyz = get_rgb2xyz_matrix(&p_src);
    chromatic_adaptation(&p_src.white, &p_dst.white, &mut rgb2xyz);

    let mut xyz2rgb = get_xyz2rgb_matrix(&p_dst);
    float3x3_multiply(&mut xyz2rgb, &rgb2xyz);

    let mut primaries = [0.0f32; 12];
    for i in 0..3 {
        for j in 0..3 {
            primaries[j + i * 4] = xyz2rgb[j + i * 3] as f32;
        }
        primaries[3 + i * 4] = 0.0;
    }
    primaries
}

/// Updates quad opacity in the shader constant buffer (`D3D_UpdateQuadOpacity`).
pub fn d3d_update_quad_opacity(quad: &mut D3dQuad, opacity: f32) -> bool {
    if quad.shader_constants.opacity == opacity {
        return false;
    }
    quad.shader_constants.opacity = opacity;
    true
}

/// Updates quad luminance scale in the shader constant buffer (`D3D_UpdateQuadLuminanceScale`).
pub fn d3d_update_quad_luminance_scale(quad: &mut D3dQuad, luminance_scale: f32) -> bool {
    if quad.shader_constants.luminance_scale == luminance_scale {
        return false;
    }
    quad.shader_constants.luminance_scale = luminance_scale;
    true
}

fn mult_mat43(left: &[f32; 12], right: &[f32; 12]) -> [f32; 12] {
    let mut dst = [0.0f32; 12];
    for row in 0..3 {
        let x = left[row * 4];
        let y = left[row * 4 + 1];
        let z = left[row * 4 + 2];
        let w = left[row * 4 + 3];
        dst[row * 4] = (right[0] * x) + (right[4] * y) + (right[8] * z);
        dst[row * 4 + 1] = (right[1] * x) + (right[5] * y) + (right[9] * z);
        dst[row * 4 + 2] = (right[2] * x) + (right[6] * y) + (right[10] * z);
        dst[row * 4 + 3] = (right[3] * x) + (right[7] * y) + (right[11] * z) + w;
    }
    dst
}

const COLOR_CONSTANTS_601_KR: f64 = 0.2990;
const COLOR_CONSTANTS_601_KB: f64 = 0.1140;
const COLOR_CONSTANTS_601_KG: f64 = 1.0 - COLOR_CONSTANTS_601_KR - COLOR_CONSTANTS_601_KB;

const COLOR_CONSTANTS_709_KR: f64 = 0.2126;
const COLOR_CONSTANTS_709_KB: f64 = 0.0722;
const COLOR_CONSTANTS_709_KG: f64 = 1.0 - COLOR_CONSTANTS_709_KR - COLOR_CONSTANTS_709_KB;

const COLOR_CONSTANTS_2020_KR: f64 = 0.2627;
const COLOR_CONSTANTS_2020_KB: f64 = 0.0593;
const COLOR_CONSTANTS_2020_KG: f64 = 1.0 - COLOR_CONSTANTS_2020_KR - COLOR_CONSTANTS_2020_KB;

const COLOR_SHIFT_STUDIO_8_MIN_Y: f64 = 16.0;
const COLOR_SHIFT_STUDIO_8_MAX_Y: f64 = 235.0;
const COLOR_SHIFT_STUDIO_8_MIN_UV: f64 = 16.0;
const COLOR_SHIFT_STUDIO_8_MAX_UV: f64 = 240.0;
const COLOR_SHIFT_STUDIO_8_UV: f64 = 128.0;
const COLOR_COEFF_STUDIO_8_Y: f64 = COLOR_SHIFT_STUDIO_8_MAX_Y - COLOR_SHIFT_STUDIO_8_MIN_Y;
const COLOR_COEFF_STUDIO_8_UV: f64 = (COLOR_SHIFT_STUDIO_8_MAX_UV - COLOR_SHIFT_STUDIO_8_MIN_UV) / 2.0;

const COLOR_SHIFT_STUDIO_10_MIN_Y: f64 = 64.0;
const COLOR_SHIFT_STUDIO_10_MAX_Y: f64 = 940.0;
const COLOR_SHIFT_STUDIO_10_MIN_UV: f64 = 64.0;
const COLOR_SHIFT_STUDIO_10_MAX_UV: f64 = 960.0;
const COLOR_SHIFT_STUDIO_10_UV: f64 = 512.0;
const COLOR_COEFF_STUDIO_10_Y: f64 = COLOR_SHIFT_STUDIO_10_MAX_Y - COLOR_SHIFT_STUDIO_10_MIN_Y;
const COLOR_COEFF_STUDIO_10_UV: f64 = (COLOR_SHIFT_STUDIO_10_MAX_UV - COLOR_SHIFT_STUDIO_10_MIN_UV) / 2.0;

const COLOR_SHIFT_STUDIO_12_MIN_Y: f64 = 256.0;
const COLOR_SHIFT_STUDIO_12_MAX_Y: f64 = 3760.0;
const COLOR_SHIFT_STUDIO_12_MIN_UV: f64 = 256.0;
const COLOR_SHIFT_STUDIO_12_MAX_UV: f64 = 3840.0;
const COLOR_SHIFT_STUDIO_12_UV: f64 = 2048.0;
const COLOR_COEFF_STUDIO_12_Y: f64 = COLOR_SHIFT_STUDIO_12_MAX_Y - COLOR_SHIFT_STUDIO_12_MIN_Y;
const COLOR_COEFF_STUDIO_12_UV: f64 = (COLOR_SHIFT_STUDIO_12_MAX_UV - COLOR_SHIFT_STUDIO_12_MIN_UV) / 2.0;

const COLOR_COEFF_FULL_8_RGB: f64 = 255.0;
const COLOR_COEFF_FULL_10_RGB: f64 = 1023.0;
const COLOR_COEFF_FULL_12_RGB: f64 = 4095.0;

const COLOR_SHIFT_FULL_8_MAX_Y: f64 = COLOR_COEFF_FULL_8_RGB;
const COLOR_COEFF_FULL_8_Y: f64 = COLOR_SHIFT_FULL_8_MAX_Y;
const COLOR_COEFF_FULL_8_UV: f64 = COLOR_SHIFT_FULL_8_MAX_Y / 2.0;

const COLOR_SHIFT_FULL_10_MAX_Y: f64 = COLOR_COEFF_FULL_10_RGB;
const COLOR_COEFF_FULL_10_Y: f64 = COLOR_SHIFT_FULL_10_MAX_Y;
const COLOR_COEFF_FULL_10_UV: f64 = COLOR_SHIFT_FULL_10_MAX_Y / 2.0;

const COLOR_SHIFT_FULL_12_MAX_Y: f64 = COLOR_COEFF_FULL_12_RGB;
const COLOR_COEFF_FULL_12_Y: f64 = COLOR_SHIFT_FULL_12_MAX_Y;
const COLOR_COEFF_FULL_12_UV: f64 = COLOR_SHIFT_FULL_12_MAX_Y / 2.0;

const fn yuv2rgb_matrix(kr: f64, kg: f64, kb: f64, y_coeff: f64, uv_coeff: f64, rgb_coeff: f64) -> [f32; 12] {
    [
        (rgb_coeff / y_coeff) as f32,
        0.0,
        (rgb_coeff / uv_coeff * (1.0 - kr)) as f32,
        0.0,
        (rgb_coeff / y_coeff) as f32,
        (-rgb_coeff / uv_coeff * (1.0 - kb) * kb / kg) as f32,
        (-rgb_coeff / uv_coeff * (1.0 - kr) * kr / kg) as f32,
        0.0,
        (rgb_coeff / y_coeff) as f32,
        (rgb_coeff / uv_coeff * (1.0 - kb)) as f32,
        0.0,
        0.0,
    ]
}

const IDENTITY_4X3: [f32; 12] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
];

const COLORSPACE_BT601_STUDIO_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_STUDIO_8_Y,
    COLOR_COEFF_STUDIO_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);
const COLORSPACE_BT709_STUDIO_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_STUDIO_8_Y,
    COLOR_COEFF_STUDIO_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);
const COLORSPACE_BT2020_STUDIO_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_STUDIO_8_Y,
    COLOR_COEFF_STUDIO_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);

const COLORSPACE_BT601_STUDIO_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_STUDIO_10_Y,
    COLOR_COEFF_STUDIO_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);
const COLORSPACE_BT709_STUDIO_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_STUDIO_10_Y,
    COLOR_COEFF_STUDIO_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);
const COLORSPACE_BT2020_STUDIO_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_STUDIO_10_Y,
    COLOR_COEFF_STUDIO_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);

const COLORSPACE_BT601_STUDIO_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_STUDIO_12_Y,
    COLOR_COEFF_STUDIO_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);
const COLORSPACE_BT709_STUDIO_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_STUDIO_12_Y,
    COLOR_COEFF_STUDIO_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);
const COLORSPACE_BT2020_STUDIO_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_STUDIO_12_Y,
    COLOR_COEFF_STUDIO_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);

const COLORSPACE_BT601_FULL_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_FULL_8_Y,
    COLOR_COEFF_FULL_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);
const COLORSPACE_BT709_FULL_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_FULL_8_Y,
    COLOR_COEFF_FULL_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);
const COLORSPACE_BT2020_FULL_8_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_FULL_8_Y,
    COLOR_COEFF_FULL_8_UV,
    COLOR_COEFF_FULL_8_RGB,
);

const COLORSPACE_BT601_FULL_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_FULL_10_Y,
    COLOR_COEFF_FULL_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);
const COLORSPACE_BT709_FULL_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_FULL_10_Y,
    COLOR_COEFF_FULL_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);
const COLORSPACE_BT2020_FULL_10_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_FULL_10_Y,
    COLOR_COEFF_FULL_10_UV,
    COLOR_COEFF_FULL_10_RGB,
);

const COLORSPACE_BT601_FULL_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_601_KR,
    COLOR_CONSTANTS_601_KG,
    COLOR_CONSTANTS_601_KB,
    COLOR_COEFF_FULL_12_Y,
    COLOR_COEFF_FULL_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);
const COLORSPACE_BT709_FULL_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_709_KR,
    COLOR_CONSTANTS_709_KG,
    COLOR_CONSTANTS_709_KB,
    COLOR_COEFF_FULL_12_Y,
    COLOR_COEFF_FULL_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);
const COLORSPACE_BT2020_FULL_12_TO_FULL_RGBA: [f32; 12] = yuv2rgb_matrix(
    COLOR_CONSTANTS_2020_KR,
    COLOR_CONSTANTS_2020_KG,
    COLOR_CONSTANTS_2020_KB,
    COLOR_COEFF_FULL_12_Y,
    COLOR_COEFF_FULL_12_UV,
    COLOR_COEFF_FULL_12_RGB,
);

const COLORSPACE_FULL_RGBA_TO_BT601_YUV: [f32; 12] = [
    0.299000, 0.587000, 0.114000, 0.0, //
    -0.168736, -0.331264, 0.500000, 0.0, //
    0.500000, -0.418688, -0.081312, 0.0, //
];

/// Initializes pixel shader constant buffer fields for a quad (`D3D_SetupQuad`).
pub fn d3d_setup_quad(fmt: &VideoFormat, quad: &mut D3dQuad, display_format: &DisplayInfo) {
    quad.shader_constants.luminance_scale =
        display_format.luminance_peak as f32 / d3d_get_format_luminance(fmt);

    quad.shader_constants.opacity = 1.0;
    quad.shader_constants.boundary_x = if fmt.visible_width == fmt.width || fmt.width == 0 {
        1.0
    } else if fmt.visible_width == 0 {
        0.0
    } else {
        (fmt.visible_width - 1) as f32 / fmt.width as f32
    };
    quad.shader_constants.boundary_y = if fmt.visible_height == fmt.height || fmt.height == 0 {
        1.0
    } else if fmt.visible_height == 0 {
        0.0
    } else {
        (fmt.visible_height - 1) as f32 / fmt.height as f32
    };

    let rgb_src_shader = quad.texture_format.is_rgb_format();

    let mut itu_black_level = 0.0f32;
    let mut itu_achromacy = 0.0f32;
    if !rgb_src_shader || fmt.color_range == VideoColorRange::Limited {
        match quad.texture_format.bits_per_channel {
            8 => {
                itu_black_level = (COLOR_SHIFT_STUDIO_8_MIN_Y / COLOR_SHIFT_FULL_8_MAX_Y) as f32;
                itu_achromacy = (COLOR_SHIFT_STUDIO_8_UV / COLOR_SHIFT_FULL_8_MAX_Y) as f32;
            }
            10 => {
                itu_black_level = (COLOR_SHIFT_STUDIO_10_MIN_Y / COLOR_SHIFT_FULL_10_MAX_Y) as f32;
                itu_achromacy = (COLOR_SHIFT_STUDIO_10_UV / COLOR_SHIFT_FULL_10_MAX_Y) as f32;
            }
            12 => {
                itu_black_level = (COLOR_SHIFT_STUDIO_12_MIN_Y / COLOR_SHIFT_FULL_12_MAX_Y) as f32;
                itu_achromacy = (COLOR_SHIFT_STUDIO_12_UV / COLOR_SHIFT_FULL_12_MAX_Y) as f32;
            }
            _ => {
                itu_black_level = 16.0 / 256.0;
                itu_achromacy = 128.0 / 256.0;
            }
        }
    }

    let mut white_point = IDENTITY_4X3;
    let pp_colorspace: &[f32; 12] = if rgb_src_shader == display_format.pixel_format.is_rgb_format()
    {
        white_point[3] = -itu_black_level;
        white_point[7] = -itu_black_level;
        white_point[11] = -itu_black_level;
        &IDENTITY_4X3
    } else if rgb_src_shader {
        white_point[3] = -itu_black_level;
        white_point[7] = itu_achromacy;
        white_point[11] = itu_achromacy;
        &COLORSPACE_FULL_RGBA_TO_BT601_YUV
    } else {
        let bpc = quad.texture_format.bits_per_channel;
        let full = fmt.color_range == VideoColorRange::Full;
        let matrix = match fmt.space {
            VideoColorSpace::Bt709 => match (full, bpc) {
                (true, 12) => &COLORSPACE_BT709_FULL_12_TO_FULL_RGBA,
                (true, 10) => &COLORSPACE_BT709_FULL_10_TO_FULL_RGBA,
                (true, _) => &COLORSPACE_BT709_FULL_8_TO_FULL_RGBA,
                (false, 12) => &COLORSPACE_BT709_STUDIO_12_TO_FULL_RGBA,
                (false, 10) => &COLORSPACE_BT709_STUDIO_10_TO_FULL_RGBA,
                (false, _) => &COLORSPACE_BT709_STUDIO_8_TO_FULL_RGBA,
            },
            VideoColorSpace::Bt2020 => match (full, bpc) {
                (true, 12) => &COLORSPACE_BT2020_FULL_12_TO_FULL_RGBA,
                (true, 10) => &COLORSPACE_BT2020_FULL_10_TO_FULL_RGBA,
                (true, _) => &COLORSPACE_BT2020_FULL_8_TO_FULL_RGBA,
                (false, 12) => &COLORSPACE_BT2020_STUDIO_12_TO_FULL_RGBA,
                (false, 10) => &COLORSPACE_BT2020_STUDIO_10_TO_FULL_RGBA,
                (false, _) => &COLORSPACE_BT2020_STUDIO_8_TO_FULL_RGBA,
            },
            VideoColorSpace::Bt601 => match (full, bpc) {
                (true, 12) => &COLORSPACE_BT601_FULL_12_TO_FULL_RGBA,
                (true, 10) => &COLORSPACE_BT601_FULL_10_TO_FULL_RGBA,
                (true, _) => &COLORSPACE_BT601_FULL_8_TO_FULL_RGBA,
                (false, 12) => &COLORSPACE_BT601_STUDIO_12_TO_FULL_RGBA,
                (false, 10) => &COLORSPACE_BT601_STUDIO_10_TO_FULL_RGBA,
                (false, _) => &COLORSPACE_BT601_STUDIO_8_TO_FULL_RGBA,
            },
            VideoColorSpace::Undef => &COLORSPACE_BT709_STUDIO_8_TO_FULL_RGBA,
        };

        if fmt.color_range != VideoColorRange::Full {
            white_point[3] = -itu_black_level;
        }
        white_point[7] = -itu_achromacy;
        white_point[11] = -itu_achromacy;
        matrix
    };

    let factor = quad.texture_format.resource_factor as f32;
    white_point[0] *= factor;
    white_point[5] *= factor;
    white_point[10] *= factor;

    quad.shader_constants.colorspace = mult_mat43(pp_colorspace, &white_point);

    if fmt.primaries != display_format.primaries {
        let primaries = get_primaries_transform(fmt.primaries, display_format.primaries);
        quad.shader_constants.colorspace =
            mult_mat43(&primaries, &quad.shader_constants.colorspace);
    }
}

/// Computes the vertex index remapping for a video transform (`orientationVertexOrder`).
pub fn orientation_vertex_order(orientation: VideoTransform) -> [usize; 4] {
    match orientation {
        VideoTransform::R90 => [3, 0, 1, 2],
        VideoTransform::R270 => [1, 2, 3, 0],
        VideoTransform::R180 => [2, 3, 0, 1],
        VideoTransform::Transpose => [2, 1, 0, 3],
        VideoTransform::HFlip => [1, 0, 3, 2],
        VideoTransform::VFlip => [3, 2, 1, 0],
        VideoTransform::AntiTranspose => [0, 3, 2, 1],
        VideoTransform::Identity => [0, 1, 2, 3],
    }
}

fn setup_quad_flat(
    dst_data: &mut [D3dVertex],
    output: &Rect,
    quad: &D3dQuad,
    triangle_pos: &mut [u16],
    orientation: VideoTransform,
) -> bool {
    if dst_data.len() < 4 || triangle_pos.len() < 6 {
        return false;
    }

    let src_width = quad.width as f32;
    let src_height = quad.height as f32;
    let out_left = output.left as f32;
    let out_right = output.right as f32;
    let out_top = output.top as f32;
    let out_bottom = output.bottom as f32;

    let (top, bottom, left, right) = match orientation {
        VideoTransform::R90 => {
            let mid_y = (out_left + out_right) / 2.0;
            let mid_x = (out_top + out_bottom) / 2.0;
            (
                mid_y / (mid_y - out_top),
                -(src_height - mid_x) / (mid_x - out_top),
                (mid_x - src_height) / (mid_x - out_left),
                mid_x / (mid_x - (src_width - out_right)),
            )
        }
        VideoTransform::R180 | VideoTransform::VFlip => {
            let mid_y = (out_top + out_bottom) / 2.0;
            let mid_x = (out_left + out_right) / 2.0;
            (
                (src_height - mid_y) / (out_bottom - mid_y),
                -mid_y / (mid_y - out_top),
                -mid_x / (mid_x - out_left),
                (src_width - mid_x) / (out_right - mid_x),
            )
        }
        VideoTransform::R270 => {
            let mid_y = (out_left + out_right) / 2.0;
            let mid_x = (out_top + out_bottom) / 2.0;
            (
                (src_width - mid_x) / (out_right - mid_x),
                -mid_y / (mid_y - out_top),
                -mid_x / (mid_x - out_left),
                (src_height - mid_x) / (out_bottom - mid_x),
            )
        }
        VideoTransform::AntiTranspose => {
            let mid_y = (out_left + out_right) / 2.0;
            let mid_x = (out_top + out_bottom) / 2.0;
            (
                (src_width - mid_x) / (out_right - mid_x),
                -mid_y / (mid_y - out_top),
                -(src_height - mid_y) / (out_bottom - mid_y),
                mid_x / (mid_x - out_left),
            )
        }
        VideoTransform::Transpose => {
            let mid_y = (out_left + out_right) / 2.0;
            let mid_x = (out_top + out_bottom) / 2.0;
            (
                (src_width - mid_x) / (out_right - mid_x),
                -mid_y / (mid_y - out_top),
                -mid_x / (mid_x - out_left),
                (src_height - mid_y) / (out_bottom - mid_y),
            )
        }
        VideoTransform::HFlip => {
            let mid_y = (out_top + out_bottom) / 2.0;
            let mid_x = (out_left + out_right) / 2.0;
            (
                mid_y / (mid_y - out_top),
                -(src_height - mid_y) / (out_bottom - mid_y),
                -(src_width - mid_x) / (out_right - mid_x),
                mid_x / (mid_x - out_left),
            )
        }
        VideoTransform::Identity => {
            let mid_y = (out_top + out_bottom) / 2.0;
            let mid_x = (out_left + out_right) / 2.0;
            (
                mid_y / (mid_y - out_top),
                -(src_height - mid_y) / (out_bottom - mid_y),
                -mid_x / (mid_x - out_left),
                (src_width - mid_x) / (out_right - mid_x),
            )
        }
    };

    let vertices_coords = [
        [left, bottom],
        [right, bottom],
        [right, top],
        [left, top],
    ];

    let vertex_order = orientation_vertex_order(orientation);
    for i in 0..4 {
        dst_data[i].position.x = vertices_coords[vertex_order[i]][0];
        dst_data[i].position.y = vertices_coords[vertex_order[i]][1];
        dst_data[i].position.z = 0.0;
    }

    dst_data[0].texture.uv = [0.0, 1.0];
    dst_data[1].texture.uv = [1.0, 1.0];
    dst_data[2].texture.uv = [1.0, 0.0];
    dst_data[3].texture.uv = [0.0, 0.0];

    if matches!(
        orientation,
        VideoTransform::HFlip
            | VideoTransform::VFlip
            | VideoTransform::Transpose
            | VideoTransform::AntiTranspose
    ) {
        triangle_pos[..6].copy_from_slice(&[0, 1, 3, 3, 1, 2]);
    } else {
        triangle_pos[..6].copy_from_slice(&[3, 1, 0, 2, 1, 3]);
    }
    true
}

fn setup_quad_sphere(
    dst_data: &mut [D3dVertex],
    output: &Rect,
    quad: &D3dQuad,
    triangle_pos: &mut [u16],
) -> bool {
    let needed_verts = (NB_LAT_BANDS + 1) * (NB_LON_BANDS + 1);
    let needed_indices = NB_LAT_BANDS * NB_LON_BANDS * 6;
    if dst_data.len() < needed_verts || triangle_pos.len() < needed_indices {
        return false;
    }

    let scale_x = output.width() as f32 / quad.width as f32;
    let scale_y = output.height() as f32 / quad.height as f32;

    for lat in 0..=NB_LAT_BANDS {
        let theta = lat as f32 * PI_F32 / NB_LAT_BANDS as f32;
        let (sin_theta, cos_theta) = theta.sin_cos();

        for lon in 0..=NB_LON_BANDS {
            let phi = lon as f32 * 2.0 * PI_F32 / NB_LON_BANDS as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();

            let x = -sin_phi * sin_theta;
            let y = cos_theta;
            let z = cos_phi * sin_theta;

            let off1 = lat * (NB_LON_BANDS + 1) + lon;
            dst_data[off1].position = D3dVertexPosition {
                x: SPHERE_RADIUS * x,
                y: SPHERE_RADIUS * y,
                z: SPHERE_RADIUS * z,
            };
            dst_data[off1].texture = D3dVertexTexture {
                uv: [
                    scale_x * lon as f32 / NB_LON_BANDS as f32,
                    scale_y * lat as f32 / NB_LAT_BANDS as f32,
                ],
            };
        }
    }

    for lat in 0..NB_LAT_BANDS {
        for lon in 0..NB_LON_BANDS {
            let first = (lat * (NB_LON_BANDS + 1) + lon) as u16;
            let second = first + (NB_LON_BANDS as u16) + 1;
            let off = (lat * NB_LAT_BANDS + lon) * 6;

            triangle_pos[off] = first;
            triangle_pos[off + 1] = first + 1;
            triangle_pos[off + 2] = second;

            triangle_pos[off + 3] = second;
            triangle_pos[off + 4] = first + 1;
            triangle_pos[off + 5] = second + 1;
        }
    }
    true
}

fn setup_quad_cube(
    dst_data: &mut [D3dVertex],
    output: &Rect,
    quad: &D3dQuad,
    triangle_pos: &mut [u16],
) -> bool {
    const COORD: [f32; 24 * 3] = [
        // FRONT (z = -1)
        -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0,
        // BACK (z = +1)
        -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0,
        // LEFT (x = -1)
        -1.0, 1.0, -1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0,
        // RIGHT (x = +1)
        1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0, 1.0, -1.0, 1.0,
        // BOTTOM (y = -1)
        -1.0, -1.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0,
        // TOP (y = +1)
        -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, 1.0, 1.0, 1.0, 1.0, 1.0, -1.0,
    ];
    const INDICES: [u16; 36] = [
        2, 1, 0, 3, 1, 2, // front
        4, 7, 6, 5, 7, 4, // back
        8, 11, 10, 9, 11, 8, // left
        14, 13, 12, 15, 13, 14, // right
        16, 19, 18, 17, 19, 16, // bottom
        22, 21, 20, 23, 21, 22, // top
    ];

    if dst_data.len() < 24 || triangle_pos.len() < 36 {
        return false;
    }

    let scale_x = (output.right - output.left) as f32 / quad.width as f32;
    let scale_y = (output.bottom - output.top) as f32 / quad.height as f32;

    let col = [0.0, scale_x / 3.0, scale_x * 2.0 / 3.0, scale_x];
    let row = [0.0, scale_y / 2.0, scale_y];

    let tex: [f32; 24 * 2] = [
        col[1], row[1], // front
        col[1], row[2], //
        col[2], row[1], //
        col[2], row[2], //
        col[3], row[1], // back
        col[3], row[2], //
        col[2], row[1], //
        col[2], row[2], //
        col[2], row[0], // left
        col[2], row[1], //
        col[1], row[0], //
        col[1], row[1], //
        col[0], row[0], // right
        col[0], row[1], //
        col[1], row[0], //
        col[1], row[1], //
        col[0], row[2], // bottom
        col[0], row[1], //
        col[1], row[2], //
        col[1], row[1], //
        col[2], row[0], // top
        col[2], row[1], //
        col[3], row[0], //
        col[3], row[1], //
    ];

    for v in 0..24 {
        dst_data[v].position = D3dVertexPosition {
            x: COORD[3 * v],
            y: COORD[3 * v + 1],
            z: COORD[3 * v + 2],
        };
        dst_data[v].texture = D3dVertexTexture {
            uv: [tex[2 * v], tex[2 * v + 1]],
        };
    }

    triangle_pos[..36].copy_from_slice(&INDICES);
    true
}

fn get_zoom_matrix(zoom: f32) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, zoom, 1.0, //
    ]
}

fn get_projection_matrix(sar: f32, fovy: f32) -> [f32; 16] {
    let z_far = 1000.0f32;
    let z_near = 0.01f32;
    let f = 1.0 / (fovy / 2.0).tan();

    [
        f / sar,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (z_near + z_far) / (z_near - z_far),
        -1.0,
        0.0,
        0.0,
        (2.0 * z_near * z_far) / (z_near - z_far),
        0.0,
    ]
}

fn update_fovy(f_fovx: f32, f_sar: f32) -> f32 {
    2.0 * ((f_fovx / 2.0).tan() / f_sar).atan()
}

fn update_z(f_fovx: f32, f_fovy: f32) -> f32 {
    let tan_fovx_2 = (f_fovx / 2.0).tan();
    let tan_fovy_2 = (f_fovy / 2.0).tan();
    let z_min = -SPHERE_RADIUS
        / (tan_fovx_2 * tan_fovx_2 + tan_fovy_2 * tan_fovy_2)
            .sqrt()
            .atan()
            .sin();

    let z_thresh = 90.0f64;
    let z_thresh_rad = z_thresh * PI_F64 / 180.0;
    if (f_fovx as f64) <= z_thresh_rad {
        0.0
    } else {
        let f = z_min / (((FIELD_OF_VIEW_DEGREES_MAX as f64 - z_thresh) * PI_F64 / 180.0) as f32);
        let mut f_z = f * f_fovx - f * (z_thresh_rad as f32);
        if f_z < z_min {
            f_z = z_min;
        }
        f_z
    }
}

/// Updates vertex shader projection/zoom/view matrices from a camera viewpoint (`D3D_UpdateViewpoint`).
pub fn d3d_update_viewpoint(quad: &mut D3dQuad, viewpoint: &VlcViewpoint, f_sar: f32) {
    let f_fovx = viewpoint.fov * PI_F32 / 180.0;
    if (f_fovx as f64) > (FIELD_OF_VIEW_DEGREES_MAX as f64) * PI_F64 / 180.0 + 0.001
        || f_fovx < -0.001
    {
        return;
    }

    let f_fovy = update_fovy(f_fovx, f_sar);
    let f_z = update_z(f_fovx, f_fovy);

    quad.vertex_constants.zoom = get_zoom_matrix(SPHERE_RADIUS * f_z);
    quad.vertex_constants.projection = get_projection_matrix(f_sar, f_fovy);
    quad.vertex_constants.view = viewpoint.to_4x4();
}

/// Configures quad vertex/index counts and stride for a projection mode (`D3D_QuadSetupBuffers`).
pub fn d3d_quad_setup_buffers(quad: &mut D3dQuad, projection: VideoProjectionMode) -> bool {
    match projection {
        VideoProjectionMode::Rectangular => {
            quad.vertex_count = 4;
            quad.index_count = 2 * 3;
        }
        VideoProjectionMode::Equirectangular => {
            quad.vertex_count = ((SPHERE_SLICES + 1) * (SPHERE_SLICES + 1)) as u32;
            quad.index_count = (NB_LAT_BANDS * NB_LON_BANDS * 2 * 3) as u32;
        }
        VideoProjectionMode::CubemapLayoutStandard => {
            quad.vertex_count = 4 * 6;
            quad.index_count = 6 * 2 * 3;
        }
        VideoProjectionMode::Unsupported(_) => return false,
    }

    quad.vertex_stride = std::mem::size_of::<D3dVertex>() as u32;
    quad.projection = projection;
    true
}

/// Populates vertex and index buffers for the quad's configured projection (`D3D_SetupQuadData`).
pub fn d3d_setup_quad_data(
    quad: &D3dQuad,
    output: &Rect,
    dst_data: &mut [D3dVertex],
    triangle_pos: &mut [u16],
    orientation: VideoTransform,
) -> bool {
    match quad.projection {
        VideoProjectionMode::Rectangular => {
            setup_quad_flat(dst_data, output, quad, triangle_pos, orientation)
        }
        VideoProjectionMode::Equirectangular => {
            setup_quad_sphere(dst_data, output, quad, triangle_pos)
        }
        VideoProjectionMode::CubemapLayoutStandard => {
            setup_quad_cube(dst_data, output, quad, triangle_pos)
        }
        VideoProjectionMode::Unsupported(_) => false,
    }
}

/// High-level checked wrapper converting boolean buffer setup into `VlcResult<()>`.
pub fn d3d_quad_setup_buffers_checked(
    quad: &mut D3dQuad,
    projection: VideoProjectionMode,
) -> VlcResult<()> {
    if d3d_quad_setup_buffers(quad, projection) {
        Ok(())
    } else {
        Err(VlcError::Unsupported(format!(
            "projection mode {projection:?} not handled"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_luminance_and_quad_constant_updates() {
        let mut fmt = VideoFormat::default();
        assert_eq!(d3d_get_format_luminance(&fmt), DEFAULT_BRIGHTNESS as f32);
        fmt.transfer = VideoTransferFunc::SmpteSt2084;
        assert_eq!(d3d_get_format_luminance(&fmt), MAX_PQ_BRIGHTNESS as f32);
        fmt.transfer = VideoTransferFunc::Hlg;
        assert_eq!(d3d_get_format_luminance(&fmt), MAX_HLG_BRIGHTNESS as f32);

        let mut quad = D3dQuad::default();
        assert!(!d3d_update_quad_opacity(&mut quad, 1.0));
        assert!(d3d_update_quad_opacity(&mut quad, 0.5));
        assert!(!d3d_update_quad_opacity(&mut quad, 0.5));

        assert!(!d3d_update_quad_luminance_scale(&mut quad, 1.0));
        assert!(d3d_update_quad_luminance_scale(&mut quad, 2.5));
        assert_eq!(quad.shader_constants.luminance_scale, 2.5);
    }

    #[test]
    fn setup_quad_yuv_to_rgb_and_primaries_transform() {
        let nv12 = D3dFormat {
            name: "NV12",
            format_texture: DxgiFormat::Nv12,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::from_bytes(*b"NV12"),
            bits_per_channel: 8,
            width_denominator: 2,
            height_denominator: 2,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [
                DxgiFormat::R8Unorm,
                DxgiFormat::R8G8Unorm,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
            ],
        };
        assert!(!nv12.is_rgb_format());

        let fmt = VideoFormat {
            width: 1920,
            height: 1088,
            visible_width: 1920,
            visible_height: 1080,
            primaries: VideoColorPrimaries::Bt2020,
            transfer: VideoTransferFunc::SmpteSt2084,
            space: VideoColorSpace::Bt2020,
            color_range: VideoColorRange::Limited,
            ..Default::default()
        };
        let display = DisplayInfo {
            primaries: VideoColorPrimaries::Bt709,
            luminance_peak: 1000,
            ..Default::default()
        };
        assert!(display.pixel_format.is_rgb_format());

        let mut quad = D3dQuad {
            texture_format: nv12,
            width: 1920,
            height: 1088,
            ..Default::default()
        };
        d3d_setup_quad(&fmt, &mut quad, &display);

        assert!((quad.shader_constants.luminance_scale - 0.1).abs() < 1e-6);
        assert_eq!(quad.shader_constants.boundary_x, 1.0);
        assert!(
            (quad.shader_constants.boundary_y - (1079.0 / 1088.0)).abs() < 1e-6
        );
        // White point offset should yield positive/negative finite matrix entries.
        assert!(quad.shader_constants.colorspace.iter().all(|v| v.is_finite()));
        // Primaries transform Bt709 -> Bt709 should be identity.
        let id = get_primaries_transform(VideoColorPrimaries::Bt709, VideoColorPrimaries::Bt709);
        for (a, b) in id.iter().zip(IDENTITY_4X3.iter()) {
            assert!((a - b).abs() < 1e-5, "expected identity, got {a} vs {b}");
        }
    }

    #[test]
    fn quad_buffers_and_flat_cube_sphere_geometry() {
        let mut quad = D3dQuad {
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        let rect = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };

        assert!(d3d_quad_setup_buffers(&mut quad, VideoProjectionMode::Rectangular));
        assert_eq!((quad.vertex_count, quad.index_count), (4, 6));
        let mut flat_verts = vec![D3dVertex::default(); quad.vertex_count as usize];
        let mut flat_idx = vec![0u16; quad.index_count as usize];
        assert!(d3d_setup_quad_data(
            &quad,
            &rect,
            &mut flat_verts,
            &mut flat_idx,
            VideoTransform::Identity
        ));
        assert_eq!(flat_idx, [3, 1, 0, 2, 1, 3]);
        assert!((flat_verts[0].position.x + 1.0).abs() < 1e-5);
        assert!((flat_verts[0].position.y + 1.0).abs() < 1e-5);

        assert!(d3d_quad_setup_buffers(
            &mut quad,
            VideoProjectionMode::CubemapLayoutStandard
        ));
        assert_eq!((quad.vertex_count, quad.index_count), (24, 36));
        let mut cube_verts = vec![D3dVertex::default(); quad.vertex_count as usize];
        let mut cube_idx = vec![0u16; quad.index_count as usize];
        assert!(d3d_setup_quad_data(
            &quad,
            &rect,
            &mut cube_verts,
            &mut cube_idx,
            VideoTransform::Identity
        ));
        assert_eq!(&cube_idx[0..6], &[2, 1, 0, 3, 1, 2]);

        assert!(d3d_quad_setup_buffers(
            &mut quad,
            VideoProjectionMode::Equirectangular
        ));
        assert_eq!(
            (quad.vertex_count, quad.index_count),
            (129 * 129, 128 * 128 * 6)
        );
        let mut sphere_verts = vec![D3dVertex::default(); quad.vertex_count as usize];
        let mut sphere_idx = vec![0u16; quad.index_count as usize];
        assert!(d3d_setup_quad_data(
            &quad,
            &rect,
            &mut sphere_verts,
            &mut sphere_idx,
            VideoTransform::Identity
        ));
        // North pole vertex at lat=0 should be at (0, SPHERE_RADIUS, 0).
        assert!(sphere_verts[0].position.x.abs() < 1e-6);
        assert!((sphere_verts[0].position.y - SPHERE_RADIUS).abs() < 1e-6);
        assert!(sphere_verts[0].position.z.abs() < 1e-6);

        assert!(!d3d_quad_setup_buffers(
            &mut quad,
            VideoProjectionMode::Unsupported(99)
        ));
        assert!(d3d_quad_setup_buffers_checked(&mut quad, VideoProjectionMode::Unsupported(99)).is_err());
    }

    #[test]
    fn viewpoint_projection_and_blob_release() {
        let mut quad = D3dQuad::default();
        let vp = VlcViewpoint {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 120.0,
        };
        d3d_update_viewpoint(&mut quad, &vp, 16.0 / 9.0);
        // FOV > 90 deg produces a negative zoom offset in column 3 / row 2 (index 14).
        assert!(quad.vertex_constants.zoom[14] < 0.0);
        // Projection matrix entry [11] == -1.0 for perspective divide.
        assert_eq!(quad.vertex_constants.projection[11], -1.0);
        // Identity viewpoint produces identity 4x4 view matrix.
        assert!((quad.vertex_constants.view[0] - 1.0).abs() < 1e-6);
        assert!((quad.vertex_constants.view[5] - 1.0).abs() < 1e-6);
        assert!((quad.vertex_constants.view[10] - 1.0).abs() < 1e-6);
        assert!((quad.vertex_constants.view[15] - 1.0).abs() < 1e-6);

        // Out-of-range FOV should be ignored.
        let prev_zoom = quad.vertex_constants.zoom;
        let bad_vp = VlcViewpoint {
            fov: 170.0,
            ..vp
        };
        d3d_update_viewpoint(&mut quad, &bad_vp, 1.0);
        assert_eq!(quad.vertex_constants.zoom, prev_zoom);

        let mut blob = D3dShaderBlob {
            buffer: vec![0x44, 0x58, 0x42, 0x43],
        };
        assert_eq!(blob.buf_size(), 4);
        blob.release();
        assert_eq!(blob.buf_size(), 0);
    }
}
