//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/d3d_shaders.h`
//! (Direct3D Shaders constants, constant-buffer layouts, quad descriptors, shader
//! blobs, and shader/geometry setup APIs).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/win32/d3d_shaders.h`
//! - Copyright (C) 2017-2021 VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::any::Any;
use std::f32::consts::PI;
use std::fmt;
use std::mem::size_of;

use crate::prelude::*;

/// Default SDR display brightness in nits (`DEFAULT_BRIGHTNESS`).
pub const DEFAULT_BRIGHTNESS: u32 = 100;
/// Default sRGB display brightness in nits (`DEFAULT_SRGB_BRIGHTNESS`).
pub const DEFAULT_SRGB_BRIGHTNESS: u32 = 100;
/// Maximum HLG display brightness in nits (`MAX_HLG_BRIGHTNESS`).
pub const MAX_HLG_BRIGHTNESS: u32 = 1000;
/// Maximum PQ (SMPTE ST 2084) display brightness in nits (`MAX_PQ_BRIGHTNESS`).
pub const MAX_PQ_BRIGHTNESS: u32 = 10000;

/// Maximum shader resource views per D3D texture format (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;
/// Maximum render targets per D3D texture format (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Viewpoint field-of-view limits in degrees (`include/vlc_viewpoint.h`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Default unit sphere geometry parameters used for equirectangular projection.
pub const SPHERE_RADIUS: f32 = 1.0;
pub const SPHERE_SLICES: u32 = 128;

/// Common DXGI_FORMAT numeric identifiers referenced by `dxgi_fmt.h`.
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;
pub const DXGI_FORMAT_R16G16B16A16_UNORM: u32 = 11;
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
pub const DXGI_FORMAT_R16G16_UNORM: u32 = 35;
pub const DXGI_FORMAT_R8G8_UNORM: u32 = 49;
pub const DXGI_FORMAT_R16_UNORM: u32 = 56;
pub const DXGI_FORMAT_R8_UNORM: u32 = 61;
pub const DXGI_FORMAT_B5G6R5_UNORM: u32 = 85;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
pub const DXGI_FORMAT_B8G8R8X8_UNORM: u32 = 88;
pub const DXGI_FORMAT_AYUV: u32 = 100;
pub const DXGI_FORMAT_Y410: u32 = 101;
pub const DXGI_FORMAT_NV12: u32 = 103;
pub const DXGI_FORMAT_P010: u32 = 104;
pub const DXGI_FORMAT_420_OPAQUE: u32 = 106;
pub const DXGI_FORMAT_YUY2: u32 = 107;
pub const DXGI_FORMAT_Y210: u32 = 108;

/// Video color primaries (`enum video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const SMTPE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer function (`enum video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video YCbCr color space (`enum video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`enum video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

impl VideoColorRange {
    pub const STUDIO: Self = Self::Limited;
}

/// Picture orientation (`enum video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
}

/// Video transform operation (`enum video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Video projection mode (`enum video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Win32 integer rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Viewpoint angles and field of view (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
#[repr(C)]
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
    pub fn init(&mut self) {
        *self = Self::default();
    }

    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }

    /// Generates a column-major 4x4 rotation matrix from `(yaw, pitch, roll)` in degrees,
    /// mirroring `vlc_viewpoint_to_4x4`.
    pub fn to_4x4(&self, matrix: &mut [f32; 16]) {
        let yaw = -self.yaw.to_radians();
        let pitch = -self.pitch.to_radians();
        let roll = -self.roll.to_radians();

        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        // Column-major R = R_z(roll) * R_x(pitch) * R_y(yaw)
        *matrix = [
            cr * cy - sr * sp * sy,
            sr * cp,
            -cr * sy - sr * sp * cy,
            0.0,
            -sr * cy - cr * sp * sy,
            cr * cp,
            sr * sy - cr * sp * cy,
            0.0,
            cp * sy,
            sp,
            cp * cy,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ];
    }
}

/// DXGI texture / pixel format descriptor (`d3d_format_t` from `dxgi_fmt.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: String,
    pub format_texture: u32,
    pub alpha_texture: u32,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub bits_for_alpha: u8,
    pub resource_factor: u8,
    pub resource_format: [u32; DXGI_MAX_SHADER_VIEW],
}

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: String::from("B8G8R8A8"),
            format_texture: DXGI_FORMAT_B8G8R8A8_UNORM,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc::from_bytes(*b"BGRA"),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 8,
            resource_factor: 1,
            resource_format: [DXGI_FORMAT_B8G8R8A8_UNORM, 0, 0, 0],
        }
    }
}

impl D3dFormat {
    /// Returns `true` if this format represents RGB samples rather than YUV (`DxgiIsRGBFormat`).
    pub fn is_rgb_format(&self) -> bool {
        self.resource_format[0] != DXGI_FORMAT_R8_UNORM
            && self.resource_format[0] != DXGI_FORMAT_R16_UNORM
            && self.format_texture != DXGI_FORMAT_YUY2
            && self.format_texture != DXGI_FORMAT_AYUV
            && self.format_texture != DXGI_FORMAT_Y210
            && self.format_texture != DXGI_FORMAT_Y410
            && self.format_texture != DXGI_FORMAT_420_OPAQUE
    }

    /// Returns the number of active shader resource views (`DxgiResourceCount`).
    pub fn resource_count(&self) -> u32 {
        self.resource_format
            .iter()
            .take_while(|&&fmt| fmt != DXGI_FORMAT_UNKNOWN)
            .count() as u32
    }
}

/// Video format description subset used by Direct3D shader setup (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
}

/// Display characteristics used during shader color/luminance setup (`display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayInfo {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub b_full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: Option<D3dFormat>,
    pub orientation: VideoOrientation,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Srgb,
            color: VideoColorSpace::Bt709,
            b_full_range: true,
            luminance_peak: DEFAULT_SRGB_BRIGHTNESS,
            pixel_format: Some(D3dFormat::default()),
            orientation: VideoOrientation::NORMAL,
        }
    }
}

/// Constant buffer passed to the Direct3D pixel shader (`PS_CONSTANT_BUFFER`, 256-byte aligned).
#[derive(Debug, Copy, Clone, PartialEq)]
#[repr(C)]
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
            colorspace: [
                1.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0,
            ],
            opacity: 1.0,
            luminance_scale: 1.0,
            boundary_x: 1.0,
            boundary_y: 1.0,
            padding: [0.0; 48],
        }
    }
}

/// Constant buffer passed to the Direct3D vertex shader for projection (`VS_PROJECTION_CONST`, 256-byte aligned).
#[derive(Debug, Copy, Clone, PartialEq)]
#[repr(C)]
pub struct VsProjectionConst {
    pub view: [f32; 4 * 4],
    pub zoom: [f32; 4 * 4],
    pub projection: [f32; 4 * 4],
    pub padding: [f32; 16],
}

impl Default for VsProjectionConst {
    fn default() -> Self {
        const IDENTITY_4X4: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ];
        Self {
            view: IDENTITY_4X4,
            zoom: IDENTITY_4X4,
            projection: IDENTITY_4X4,
            padding: [0.0; 16],
        }
    }
}

/// 3D vertex position (`d3d_vertex_t::position`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
#[repr(C)]
pub struct D3dVertexPosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// 2D vertex texture coordinate (`d3d_vertex_t::texture`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
#[repr(C)]
pub struct D3dVertexTexture {
    pub uv: [f32; 2],
}

/// Vertex structure used for Direct3D quad/sphere/cube rendering (`d3d_vertex_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
#[repr(C)]
pub struct D3dVertex {
    pub position: D3dVertexPosition,
    pub texture: D3dVertexTexture,
}

/// Displayable textured quad geometry and shader constant state (`d3d_quad_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct D3dQuad {
    pub texture_format: Option<D3dFormat>,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub projection: VideoProjectionMode,
    pub i_width: u32,
    pub i_height: u32,
    pub shader_constants: PsConstantBuffer,
    pub vertex_constants: VsProjectionConst,
}

/// Compiled shader bytecode blob with optional release hook (`d3d_shader_blob`).
pub struct D3dShaderBlob {
    pub opaque: Option<Box<dyn Any + Send + Sync>>,
    pub pf_release: Option<fn(&mut D3dShaderBlob)>,
    pub buf_size: usize,
    pub buffer: Vec<u8>,
}

impl Default for D3dShaderBlob {
    fn default() -> Self {
        Self {
            opaque: None,
            pf_release: None,
            buf_size: 0,
            buffer: Vec::new(),
        }
    }
}

impl fmt::Debug for D3dShaderBlob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("D3dShaderBlob")
            .field("has_opaque", &self.opaque.is_some())
            .field("has_release", &self.pf_release.is_some())
            .field("buf_size", &self.buf_size)
            .field("buffer_len", &self.buffer.len())
            .finish()
    }
}

impl D3dShaderBlob {
    /// Creates a new shader blob from bytecode bytes.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        let buf_size = bytes.len();
        Self {
            opaque: None,
            pf_release: None,
            buf_size,
            buffer: bytes,
        }
    }

    /// Releases the shader blob using `pf_release` if present and resets it (`D3D_ShaderBlobRelease`).
    pub fn release(&mut self) {
        d3d_shader_blob_release(self);
    }
}

/// Releases and zeroes a [`D3dShaderBlob`] (`D3D_ShaderBlobRelease`).
pub fn d3d_shader_blob_release(blob: &mut D3dShaderBlob) {
    if let Some(release_fn) = blob.pf_release.take() {
        release_fn(blob);
    }
    *blob = D3dShaderBlob::default();
}

/// Returns the nominal peak luminance in nits for `fmt`'s transfer function (`D3D_GetFormatLuminance`).
pub fn d3d_get_format_luminance(fmt: &VideoFormat) -> f32 {
    match fmt.transfer {
        VideoTransferFunc::SmpteSt2084 => MAX_PQ_BRIGHTNESS as f32,
        VideoTransferFunc::Hlg => MAX_HLG_BRIGHTNESS as f32,
        VideoTransferFunc::Bt470Bg
        | VideoTransferFunc::Bt470M
        | VideoTransferFunc::Bt709
        | VideoTransferFunc::Srgb => DEFAULT_BRIGHTNESS as f32,
        VideoTransferFunc::Undef | VideoTransferFunc::Linear | VideoTransferFunc::Smpte240 => {
            DEFAULT_BRIGHTNESS as f32
        }
    }
}

/// Updates the quad pixel-shader opacity and returns `true` if the value changed (`D3D_UpdateQuadOpacity`).
pub fn d3d_update_quad_opacity(quad: &mut D3dQuad, opacity: f32) -> bool {
    if quad.shader_constants.opacity == opacity {
        return false;
    }
    quad.shader_constants.opacity = opacity;
    true
}

/// Updates the quad pixel-shader luminance scale and returns `true` if changed (`D3D_UpdateQuadLuminanceScale`).
pub fn d3d_update_quad_luminance_scale(quad: &mut D3dQuad, luminance_scale: f32) -> bool {
    if quad.shader_constants.luminance_scale == luminance_scale {
        return false;
    }
    quad.shader_constants.luminance_scale = luminance_scale;
    true
}

#[derive(Copy, Clone)]
struct XyPrimary {
    x: f64,
    y: f64,
}

#[derive(Copy, Clone)]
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
        VideoColorPrimaries::Undef => None,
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
    }
}

fn float3x3_inverse(m: &mut [f64; 9]) -> bool {
    let [m00, m01, m02, m10, m11, m12, m20, m21, m22] = *m;

    m[0] = m11 * m22 - m21 * m12;
    m[1] = -(m01 * m22 - m21 * m02);
    m[2] = m01 * m12 - m11 * m02;
    m[3] = -(m10 * m22 - m20 * m12);
    m[4] = m00 * m22 - m20 * m02;
    m[5] = -(m00 * m12 - m10 * m02);
    m[6] = m10 * m21 - m20 * m11;
    m[7] = -(m00 * m21 - m20 * m01);
    m[8] = m00 * m11 - m10 * m01;

    let det = m00 * m[0] + m10 * m[1] + m20 * m[2];
    if det.abs() < 1e-12 {
        return false;
    }
    let inv_det = 1.0 / det;
    for v in m.iter_mut() {
        *v *= inv_det;
    }
    true
}

fn float3x3_multiply(left: &[f64; 9], right: &[f64; 9]) -> [f64; 9] {
    let mut out = [0.0; 9];
    for i in 0..3 {
        for j in 0..3 {
            out[i * 3 + j] = left[i * 3] * right[j]
                + left[i * 3 + 1] * right[3 + j]
                + left[i * 3 + 2] * right[6 + j];
        }
    }
    out
}

fn rgb_to_xyz_matrix(p: &Cie1931Primaries) -> Option<[f64; 9]> {
    let mut m = [
        p.red.x / p.red.y,
        p.green.x / p.green.y,
        p.blue.x / p.blue.y,
        1.0,
        1.0,
        1.0,
        (1.0 - p.red.x - p.red.y) / p.red.y,
        (1.0 - p.green.x - p.green.y) / p.green.y,
        (1.0 - p.blue.x - p.blue.y) / p.blue.y,
    ];
    let mut inv = m;
    if !float3x3_inverse(&mut inv) {
        return None;
    }
    let wx = p.white.x / p.white.y;
    let wy = 1.0;
    let wz = (1.0 - p.white.x - p.white.y) / p.white.y;
    let sr = inv[0] * wx + inv[1] * wy + inv[2] * wz;
    let sg = inv[3] * wx + inv[4] * wy + inv[5] * wz;
    let sb = inv[6] * wx + inv[7] * wy + inv[8] * wz;
    m[0] *= sr;
    m[3] *= sr;
    m[6] *= sr;
    m[1] *= sg;
    m[4] *= sg;
    m[7] *= sg;
    m[2] *= sb;
    m[5] *= sb;
    m[8] *= sb;
    Some(m)
}

fn primaries_transform(
    src: VideoColorPrimaries,
    dst: VideoColorPrimaries,
) -> Option<[f32; 4 * 3]> {
    let p_src = standard_primaries(src)?;
    let p_dst = standard_primaries(dst)?;
    let rgb2xyz = rgb_to_xyz_matrix(&p_src)?;
    let mut xyz2rgb = rgb_to_xyz_matrix(&p_dst)?;
    if !float3x3_inverse(&mut xyz2rgb) {
        return None;
    }
    let combined = float3x3_multiply(&xyz2rgb, &rgb2xyz);
    let mut out = [0.0f32; 12];
    for i in 0..3 {
        for j in 0..3 {
            out[j + i * 4] = combined[j + i * 3] as f32;
        }
    }
    Some(out)
}

fn mult_mat43(left: &[f32; 12], right: &[f32; 12]) -> [f32; 12] {
    let mut dst = [0.0f32; 12];
    for row in 0..3 {
        let x = left[row * 4];
        let y = left[row * 4 + 1];
        let z = left[row * 4 + 2];
        let w = left[row * 4 + 3];
        dst[row * 4] = right[0] * x + right[4] * y + right[8] * z;
        dst[row * 4 + 1] = right[1] * x + right[5] * y + right[9] * z;
        dst[row * 4 + 2] = right[2] * x + right[6] * y + right[10] * z;
        dst[row * 4 + 3] = right[3] * x + right[7] * y + right[11] * z + w;
    }
    dst
}

const fn yuv2rgb_matrix(kr: f64, kb: f64, bits: u8, studio_yuv: bool) -> [f32; 12] {
    let kg = 1.0 - kr - kb;
    let (coeff_y, coeff_uv, coeff_rgb) = match (bits, studio_yuv) {
        (8, true) => (235.0 - 16.0, (240.0 - 16.0) / 2.0, 255.0),
        (10, true) => (940.0 - 64.0, (960.0 - 64.0) / 2.0, 1023.0),
        (12, true) => (3760.0 - 256.0, (3840.0 - 256.0) / 2.0, 4095.0),
        (10, false) => (1023.0, 1023.0 / 2.0, 1023.0),
        (12, false) => (4095.0, 4095.0 / 2.0, 4095.0),
        (_, false) => (255.0, 255.0 / 2.0, 255.0),
        (_, true) => (235.0 - 16.0, (240.0 - 16.0) / 2.0, 255.0),
    };
    let y_scale = (coeff_rgb / coeff_y) as f32;
    let uv_scale = (coeff_rgb / coeff_uv) as f32;
    [
        y_scale,
        0.0,
        uv_scale * (1.0 - kr as f32),
        0.0,
        y_scale,
        -uv_scale * (1.0 - kb as f32) * (kb as f32) / (kg as f32),
        -uv_scale * (1.0 - kr as f32) * (kr as f32) / (kg as f32),
        0.0,
        y_scale,
        uv_scale * (1.0 - kb as f32),
        0.0,
        0.0,
    ]
}

/// Initializes a quad's pixel shader constant buffer for the source and display formats (`D3D_SetupQuad`).
pub fn d3d_setup_quad(fmt: &VideoFormat, quad: &mut D3dQuad, display_format: &DisplayInfo) {
    let format_lum = d3d_get_format_luminance(fmt);
    quad.shader_constants.luminance_scale = if format_lum > 0.0 {
        display_format.luminance_peak as f32 / format_lum
    } else {
        1.0
    };
    quad.shader_constants.opacity = 1.0;

    quad.shader_constants.boundary_x = if fmt.i_visible_width == fmt.i_width || fmt.i_width == 0 {
        1.0
    } else {
        fmt.i_visible_width.saturating_sub(1) as f32 / fmt.i_width as f32
    };

    quad.shader_constants.boundary_y = if fmt.i_visible_height == fmt.i_height || fmt.i_height == 0 {
        1.0
    } else {
        fmt.i_visible_height.saturating_sub(1) as f32 / fmt.i_height as f32
    };

    let tex_fmt = quad.texture_format.as_ref();
    let rgb_src_shader = tex_fmt.map_or(true, D3dFormat::is_rgb_format);
    let rgb_dst_shader = display_format
        .pixel_format
        .as_ref()
        .map_or(true, D3dFormat::is_rgb_format);
    let bits = tex_fmt.map_or(8, |f| f.bits_per_channel);
    let resource_factor = tex_fmt.map_or(1.0, |f| f.resource_factor.max(1) as f32);

    let (itu_black_level, itu_achromacy) =
        if !rgb_src_shader || fmt.color_range == VideoColorRange::Limited {
            match bits {
                8 => (16.0f32 / 255.0f32, 128.0f32 / 255.0f32),
                10 => (64.0f32 / 1023.0f32, 512.0f32 / 1023.0f32),
                12 => (256.0f32 / 4095.0f32, 2048.0f32 / 4095.0f32),
                _ => (16.0f32 / 256.0f32, 128.0f32 / 256.0f32),
            }
        } else {
            (0.0, 0.0)
        };

    const IDENTITY_4X3: [f32; 12] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0,
    ];
    const FULL_RGBA_TO_BT601_YUV: [f32; 12] = [
        0.299000, 0.587000, 0.114000, 0.0, //
        -0.168736, -0.331264, 0.500000, 0.0, //
        0.500000, -0.418688, -0.081312, 0.0,
    ];

    let mut white_point = IDENTITY_4X3;
    let studio_yuv = fmt.color_range != VideoColorRange::Full;

    let colorspace_matrix = if rgb_src_shader == rgb_dst_shader {
        white_point[3] = -itu_black_level;
        white_point[7] = -itu_black_level;
        white_point[11] = -itu_black_level;
        IDENTITY_4X3
    } else if rgb_src_shader {
        white_point[3] = -itu_black_level;
        white_point[7] = itu_achromacy;
        white_point[11] = itu_achromacy;
        FULL_RGBA_TO_BT601_YUV
    } else {
        let matrix = match fmt.space {
            VideoColorSpace::Bt601 => yuv2rgb_matrix(0.2990, 0.1140, bits, studio_yuv),
            VideoColorSpace::Bt2020 => yuv2rgb_matrix(0.2627, 0.0593, bits, studio_yuv),
            VideoColorSpace::Bt709 | VideoColorSpace::Undef => {
                yuv2rgb_matrix(0.2126, 0.0722, bits, studio_yuv)
            }
        };
        if studio_yuv {
            white_point[3] = -itu_black_level;
        }
        white_point[7] = -itu_achromacy;
        white_point[11] = -itu_achromacy;
        matrix
    };

    white_point[0] *= resource_factor;
    white_point[5] *= resource_factor;
    white_point[10] *= resource_factor;

    quad.shader_constants.colorspace = mult_mat43(&colorspace_matrix, &white_point);

    if fmt.primaries != display_format.primaries {
        if let Some(primaries) = primaries_transform(fmt.primaries, display_format.primaries) {
            quad.shader_constants.colorspace =
                mult_mat43(&primaries, &quad.shader_constants.colorspace);
        }
    }
}

/// Configures vertex count, index count, stride, and projection mode on `quad` (`D3D_QuadSetupBuffers`).
pub fn d3d_quad_setup_buffers(quad: &mut D3dQuad, projection: VideoProjectionMode) -> bool {
    match projection {
        VideoProjectionMode::Rectangular => {
            quad.vertex_count = 4;
            quad.index_count = 2 * 3;
        }
        VideoProjectionMode::Equirectangular => {
            quad.vertex_count = (SPHERE_SLICES + 1) * (SPHERE_SLICES + 1);
            quad.index_count = SPHERE_SLICES * SPHERE_SLICES * 2 * 3;
        }
        VideoProjectionMode::CubemapLayoutStandard => {
            quad.vertex_count = 4 * 6;
            quad.index_count = 6 * 2 * 3;
        }
    }
    quad.vertex_stride = size_of::<D3dVertex>() as u32;
    quad.projection = projection;
    true
}

fn orientation_vertex_order(orientation: VideoTransform) -> [usize; 4] {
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

    let src_width = quad.i_width as f32;
    let src_height = quad.i_height as f32;
    let o_left = output.left as f32;
    let o_top = output.top as f32;
    let o_right = output.right as f32;
    let o_bottom = output.bottom as f32;

    let (top, bottom, left, right) = match orientation {
        VideoTransform::R90 => {
            let mid_y = (o_left + o_right) / 2.0;
            let mid_x = (o_top + o_bottom) / 2.0;
            (
                mid_y / (mid_y - o_top),
                -(src_height - mid_x) / (mid_x - o_top),
                (mid_x - src_height) / (mid_x - o_left),
                mid_x / (mid_x - (src_width - o_right)),
            )
        }
        VideoTransform::R180 => {
            let mid_y = (o_top + o_bottom) / 2.0;
            let mid_x = (o_left + o_right) / 2.0;
            (
                (src_height - mid_y) / (o_bottom - mid_y),
                -mid_y / (mid_y - o_top),
                -mid_x / (mid_x - o_left),
                (src_width - mid_x) / (o_right - mid_x),
            )
        }
        VideoTransform::R270 => {
            let mid_y = (o_left + o_right) / 2.0;
            let mid_x = (o_top + o_bottom) / 2.0;
            (
                (src_width - mid_x) / (o_right - mid_x),
                -mid_y / (mid_y - o_top),
                -mid_x / (mid_x - o_left),
                (src_height - mid_x) / (o_bottom - mid_x),
            )
        }
        VideoTransform::AntiTranspose => {
            let mid_y = (o_left + o_right) / 2.0;
            let mid_x = (o_top + o_bottom) / 2.0;
            (
                (src_width - mid_x) / (o_right - mid_x),
                -mid_y / (mid_y - o_top),
                -(src_height - mid_y) / (o_bottom - mid_y),
                mid_x / (mid_x - o_left),
            )
        }
        VideoTransform::Transpose => {
            let mid_y = (o_left + o_right) / 2.0;
            let mid_x = (o_top + o_bottom) / 2.0;
            (
                (src_width - mid_x) / (o_right - mid_x),
                -mid_y / (mid_y - o_top),
                -mid_x / (mid_x - o_left),
                (src_height - mid_y) / (o_bottom - mid_y),
            )
        }
        VideoTransform::VFlip => {
            let mid_y = (o_top + o_bottom) / 2.0;
            let mid_x = (o_left + o_right) / 2.0;
            (
                (src_height - mid_y) / (o_bottom - mid_y),
                -mid_y / (mid_y - o_top),
                -mid_x / (mid_x - o_left),
                (src_width - mid_x) / (o_right - mid_x),
            )
        }
        VideoTransform::HFlip => {
            let mid_y = (o_top + o_bottom) / 2.0;
            let mid_x = (o_left + o_right) / 2.0;
            (
                mid_y / (mid_y - o_top),
                -(src_height - mid_y) / (o_bottom - mid_y),
                -(src_width - mid_x) / (o_right - mid_x),
                mid_x / (mid_x - o_left),
            )
        }
        VideoTransform::Identity => {
            let mid_y = (o_top + o_bottom) / 2.0;
            let mid_x = (o_left + o_right) / 2.0;
            (
                mid_y / (mid_y - o_top),
                -(src_height - mid_y) / (o_bottom - mid_y),
                -mid_x / (mid_x - o_left),
                (src_width - mid_x) / (o_right - mid_x),
            )
        }
    };

    let vertices_coords = [[left, bottom], [right, bottom], [right, top], [left, top]];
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
    let needed_verts = ((SPHERE_SLICES + 1) * (SPHERE_SLICES + 1)) as usize;
    let needed_indices = (SPHERE_SLICES * SPHERE_SLICES * 2 * 3) as usize;
    if dst_data.len() < needed_verts
        || triangle_pos.len() < needed_indices
        || quad.i_width == 0
        || quad.i_height == 0
    {
        return false;
    }

    let scale_x = output.width() as f32 / quad.i_width as f32;
    let scale_y = output.height() as f32 / quad.i_height as f32;

    for lat in 0..=SPHERE_SLICES {
        let theta = (lat as f32) * PI / (SPHERE_SLICES as f32);
        let (sin_theta, cos_theta) = theta.sin_cos();

        for lon in 0..=SPHERE_SLICES {
            let phi = (lon as f32) * 2.0 * PI / (SPHERE_SLICES as f32);
            let (sin_phi, cos_phi) = phi.sin_cos();

            let off = (lat * (SPHERE_SLICES + 1) + lon) as usize;
            dst_data[off].position = D3dVertexPosition {
                x: SPHERE_RADIUS * (-sin_phi * sin_theta),
                y: SPHERE_RADIUS * cos_theta,
                z: SPHERE_RADIUS * (cos_phi * sin_theta),
            };
            dst_data[off].texture.uv = [
                scale_x * (lon as f32) / (SPHERE_SLICES as f32),
                scale_y * (lat as f32) / (SPHERE_SLICES as f32),
            ];
        }
    }

    for lat in 0..SPHERE_SLICES {
        for lon in 0..SPHERE_SLICES {
            let first = (lat * (SPHERE_SLICES + 1) + lon) as u16;
            let second = first + (SPHERE_SLICES + 1) as u16;
            let off = ((lat * SPHERE_SLICES + lon) * 6) as usize;
            triangle_pos[off..off + 6]
                .copy_from_slice(&[first, first + 1, second, second, first + 1, second + 1]);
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
    if dst_data.len() < 24 || triangle_pos.len() < 36 || quad.i_width == 0 || quad.i_height == 0 {
        return false;
    }

    #[rustfmt::skip]
    const COORD: [f32; 72] = [
        // FRONT (z = -1)
        -1.0,  1.0, -1.0,  -1.0, -1.0, -1.0,   1.0,  1.0, -1.0,   1.0, -1.0, -1.0,
        // BACK (z = +1)
        -1.0,  1.0,  1.0,  -1.0, -1.0,  1.0,   1.0,  1.0,  1.0,   1.0, -1.0,  1.0,
        // LEFT (x = -1)
        -1.0,  1.0, -1.0,  -1.0, -1.0, -1.0,  -1.0,  1.0,  1.0,  -1.0, -1.0,  1.0,
        // RIGHT (x = +1)
         1.0,  1.0, -1.0,   1.0, -1.0, -1.0,   1.0,  1.0,  1.0,   1.0, -1.0,  1.0,
        // BOTTOM (y = -1)
        -1.0, -1.0,  1.0,  -1.0, -1.0, -1.0,   1.0, -1.0,  1.0,   1.0, -1.0, -1.0,
        // TOP (y = +1)
        -1.0,  1.0,  1.0,  -1.0,  1.0, -1.0,   1.0,  1.0,  1.0,   1.0,  1.0, -1.0,
    ];

    let scale_x = output.width() as f32 / quad.i_width as f32;
    let scale_y = output.height() as f32 / quad.i_height as f32;
    let col = [0.0, scale_x / 3.0, scale_x * 2.0 / 3.0, scale_x];
    let row = [0.0, scale_y / 2.0, scale_y];

    #[rustfmt::skip]
    let tex: [f32; 48] = [
        col[1], row[1], col[1], row[2], col[2], row[1], col[2], row[2], // front
        col[3], row[1], col[3], row[2], col[2], row[1], col[2], row[2], // back
        col[2], row[0], col[2], row[1], col[1], row[0], col[1], row[1], // left
        col[0], row[0], col[0], row[1], col[1], row[0], col[1], row[1], // right
        col[0], row[2], col[0], row[1], col[1], row[2], col[1], row[1], // bottom
        col[2], row[0], col[2], row[1], col[3], row[0], col[3], row[1], // top
    ];

    for v in 0..24 {
        dst_data[v].position = D3dVertexPosition {
            x: COORD[3 * v],
            y: COORD[3 * v + 1],
            z: COORD[3 * v + 2],
        };
        dst_data[v].texture.uv = [tex[2 * v], tex[2 * v + 1]];
    }

    const IND: [u16; 36] = [
        2, 1, 0, 3, 1, 2, // front
        4, 7, 6, 5, 7, 4, // back
        8, 11, 10, 9, 11, 8, // left
        14, 13, 12, 15, 13, 14, // right
        16, 19, 18, 17, 19, 16, // bottom
        22, 21, 20, 23, 21, 22, // top
    ];
    triangle_pos[..36].copy_from_slice(&IND);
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
    }
}

fn get_zoom_matrix(zoom: f32, matrix: &mut [f32; 16]) {
    *matrix = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, zoom, 1.0,
    ];
}

fn get_projection_matrix(sar: f32, fovy: f32, matrix: &mut [f32; 16]) {
    let z_far = 1000.0f32;
    let z_near = 0.01f32;
    let f = 1.0f32 / (fovy / 2.0f32).tan();

    *matrix = [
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
    ];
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

    let z_thresh = 90.0f32;
    let z_thresh_rad = z_thresh.to_radians();
    if f_fovx <= z_thresh_rad {
        0.0
    } else {
        let f = z_min / (FIELD_OF_VIEW_DEGREES_MAX - z_thresh).to_radians();
        (f * f_fovx - f * z_thresh_rad).max(z_min)
    }
}

/// Updates the vertex shader View/Zoom/Projection matrices for `viewpoint` (`D3D_UpdateViewpoint`).
pub fn d3d_update_viewpoint(quad: &mut D3dQuad, viewpoint: &VlcViewpoint, f_sar: f32) {
    if f_sar <= 0.0 {
        return;
    }
    let f_fovx = viewpoint.fov * PI / 180.0;
    if f_fovx > FIELD_OF_VIEW_DEGREES_MAX * PI / 180.0 + 0.001 || f_fovx < -0.001 {
        return;
    }

    let f_fovy = update_fovy(f_fovx, f_sar);
    let f_z = update_z(f_fovx, f_fovy);

    get_zoom_matrix(SPHERE_RADIUS * f_z, &mut quad.vertex_constants.zoom);
    get_projection_matrix(f_sar, f_fovy, &mut quad.vertex_constants.projection);
    viewpoint.to_4x4(&mut quad.vertex_constants.view);
}

// C-style type and function aliases matching `modules/video_output/win32/d3d_shaders.h`.

pub type display_info_t = DisplayInfo;
pub type PS_CONSTANT_BUFFER = PsConstantBuffer;
pub type VS_PROJECTION_CONST = VsProjectionConst;
pub type d3d_vertex_t = D3dVertex;
pub type d3d_quad_t = D3dQuad;
pub type d3d_shader_blob = D3dShaderBlob;
pub type d3d_format_t = D3dFormat;
pub type video_format_t = VideoFormat;
pub type vlc_viewpoint_t = VlcViewpoint;
pub type RECT = Rect;

pub fn D3D_ShaderBlobRelease(blob: &mut d3d_shader_blob) {
    d3d_shader_blob_release(blob);
}

pub fn D3D_GetFormatLuminance(fmt: &video_format_t) -> f32 {
    d3d_get_format_luminance(fmt)
}

pub fn D3D_UpdateQuadOpacity(quad: &mut d3d_quad_t, opacity: f32) -> bool {
    d3d_update_quad_opacity(quad, opacity)
}

pub fn D3D_UpdateQuadLuminanceScale(quad: &mut d3d_quad_t, luminance_scale: f32) -> bool {
    d3d_update_quad_luminance_scale(quad, luminance_scale)
}

pub fn D3D_SetupQuad(
    fmt: &video_format_t,
    quad: &mut d3d_quad_t,
    display_format: &display_info_t,
) {
    d3d_setup_quad(fmt, quad, display_format);
}

pub fn D3D_QuadSetupBuffers(quad: &mut d3d_quad_t, projection: VideoProjectionMode) -> bool {
    d3d_quad_setup_buffers(quad, projection)
}

pub fn D3D_SetupQuadData(
    quad: &d3d_quad_t,
    output: &RECT,
    dst_data: &mut [d3d_vertex_t],
    triangle_pos: &mut [u16],
    orientation: VideoTransform,
) -> bool {
    d3d_setup_quad_data(quad, output, dst_data, triangle_pos, orientation)
}

pub fn D3D_UpdateViewpoint(quad: &mut d3d_quad_t, viewpoint: &vlc_viewpoint_t, f_sar: f32) {
    d3d_update_viewpoint(quad, viewpoint, f_sar);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    static RELEASE_CALLED: AtomicBool = AtomicBool::new(false);

    fn mark_released(blob: &mut D3dShaderBlob) {
        RELEASE_CALLED.store(true, Ordering::SeqCst);
        blob.buffer.clear();
        blob.buf_size = 0;
    }

    #[test]
    fn constant_buffer_256_byte_alignment_and_constants() {
        assert_eq!(size_of::<PsConstantBuffer>(), 256);
        assert_eq!(size_of::<VsProjectionConst>(), 256);
        assert_eq!(size_of::<D3dVertex>(), 20);
        assert_eq!(DEFAULT_BRIGHTNESS, 100);
        assert_eq!(DEFAULT_SRGB_BRIGHTNESS, 100);
        assert_eq!(MAX_HLG_BRIGHTNESS, 1000);
        assert_eq!(MAX_PQ_BRIGHTNESS, 10000);
    }

    #[test]
    fn shader_blob_release_invokes_callback_and_resets() {
        RELEASE_CALLED.store(false, Ordering::SeqCst);
        let mut blob = D3dShaderBlob::from_bytes(vec![0x44, 0x58, 0x42, 0x43]);
        blob.pf_release = Some(mark_released);
        assert_eq!(blob.buf_size, 4);

        D3D_ShaderBlobRelease(&mut blob);

        assert!(RELEASE_CALLED.load(Ordering::SeqCst));
        assert!(blob.pf_release.is_none());
        assert_eq!(blob.buf_size, 0);
        assert!(blob.buffer.is_empty());
        assert!(blob.opaque.is_none());
    }

    #[test]
    fn luminance_and_quad_updates() {
        let mut fmt = VideoFormat::default();
        fmt.transfer = VideoTransferFunc::SmpteSt2084;
        assert_eq!(D3D_GetFormatLuminance(&fmt), 10000.0);

        fmt.transfer = VideoTransferFunc::Hlg;
        assert_eq!(D3D_GetFormatLuminance(&fmt), 1000.0);

        fmt.transfer = VideoTransferFunc::Bt709;
        assert_eq!(D3D_GetFormatLuminance(&fmt), 100.0);

        let mut quad = D3dQuad::default();
        assert!(!D3D_UpdateQuadOpacity(&mut quad, 1.0));
        assert!(D3D_UpdateQuadOpacity(&mut quad, 0.5));
        assert_eq!(quad.shader_constants.opacity, 0.5);

        assert!(!D3D_UpdateQuadLuminanceScale(&mut quad, 1.0));
        assert!(D3D_UpdateQuadLuminanceScale(&mut quad, 2.5));
        assert_eq!(quad.shader_constants.luminance_scale, 2.5);
    }

    #[test]
    fn quad_buffers_flat_setup_and_viewpoint() {
        let mut quad = D3dQuad {
            i_width: 1920,
            i_height: 1080,
            ..Default::default()
        };
        assert!(D3D_QuadSetupBuffers(&mut quad, VideoProjectionMode::Rectangular));
        assert_eq!(quad.vertex_count, 4);
        assert_eq!(quad.index_count, 6);
        assert_eq!(quad.vertex_stride as usize, size_of::<D3dVertex>());

        let output = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let mut verts = [D3dVertex::default(); 4];
        let mut indices = [0u16; 6];
        assert!(D3D_SetupQuadData(
            &quad,
            &output,
            &mut verts,
            &mut indices,
            VideoTransform::Identity
        ));
        assert_eq!(verts[0].position.x, -1.0);
        assert_eq!(verts[0].position.y, -1.0);
        assert_eq!(verts[2].position.x, 1.0);
        assert_eq!(verts[2].position.y, 1.0);
        assert_eq!(indices, [3, 1, 0, 2, 1, 3]);

        let vp = VlcViewpoint::default();
        D3D_UpdateViewpoint(&mut quad, &vp, 16.0 / 9.0);
        assert_eq!(quad.vertex_constants.view[15], 1.0);
        assert_eq!(quad.vertex_constants.zoom[14], 0.0);
        assert!(quad.vertex_constants.projection[0] > 0.0);
    }

    #[test]
    fn setup_quad_yuv_to_rgb_and_boundary() {
        let fmt = VideoFormat {
            i_width: 1920,
            i_height: 1088,
            i_visible_width: 1920,
            i_visible_height: 1080,
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Bt709,
            space: VideoColorSpace::Bt709,
            color_range: VideoColorRange::Limited,
            ..Default::default()
        };
        let nv12 = D3dFormat {
            name: String::from("NV12"),
            format_texture: DXGI_FORMAT_NV12,
            bits_per_channel: 8,
            resource_factor: 1,
            resource_format: [DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8_UNORM, 0, 0],
            ..Default::default()
        };
        let mut quad = D3dQuad {
            texture_format: Some(nv12),
            ..Default::default()
        };
        let display = DisplayInfo::default();
        D3D_SetupQuad(&fmt, &mut quad, &display);

        assert_eq!(quad.shader_constants.boundary_x, 1.0);
        assert!((quad.shader_constants.boundary_y - (1079.0 / 1088.0)).abs() < 1e-6);
        assert!((quad.shader_constants.colorspace[0] - (255.0 / 219.0)).abs() < 1e-4);
        assert!(quad.shader_constants.colorspace[3] < 0.0);
    }
}
