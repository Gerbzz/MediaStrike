//! Direct3D11 Shaders header & quad/shader lifecycle management.
//!
//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/d3d11_shaders.h`
//! (and its inline/companion definitions in `d3d11_shaders.cpp` / `d3d11_quad.cpp`).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2017-2021 VLC authors and VideoLAN
//! Original author: Steve Lhomme <robux4@gmail.com>

use crate::prelude::*;

/// Maximum number of shader resource views per DXGI texture set (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of simultaneous render targets (`DXGI_MAX_RENDER_TARGET`, e.g. Y and UV for NV12/P010).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// DXGI format constants referenced by D3D11 shader/viewport setup.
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
pub const DXGI_FORMAT_YUY2: u32 = 107;
pub const DXGI_FORMAT_Y210: u32 = 108;

/// Common `D3D_FEATURE_LEVEL` values.
pub const D3D_FEATURE_LEVEL_9_1: u32 = 0x9100;
pub const D3D_FEATURE_LEVEL_9_3: u32 = 0x9300;
pub const D3D_FEATURE_LEVEL_10_0: u32 = 0xa000;
pub const D3D_FEATURE_LEVEL_10_1: u32 = 0xa100;
pub const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;
pub const D3D_FEATURE_LEVEL_11_1: u32 = 0xb100;

/// VLC fourcc codes used by `D3d11Quad::update_viewport`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");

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
    Smpte240,
    SmpteSt2084,
    Hlg,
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
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Pure-Rust representation of `d3d_format_t` from `modules/video_chroma/dxgi_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dFormat {
    pub name: &'static str,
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
            name: "UNKNOWN",
            format_texture: DXGI_FORMAT_UNKNOWN,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc(0),
            bits_per_channel: 0,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DXGI_FORMAT_UNKNOWN; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Pure-Rust representation of `display_info_t` from `modules/video_output/win32/d3d_shaders.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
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
            luminance_peak: 100,
            pixel_format: None,
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Pure-Rust representation of `video_format_t` fields used by D3D11 shaders/quads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

impl VideoFormat {
    /// Initializes a `VideoFormat` for `chroma` (`video_format_Init`).
    pub fn init(&mut self, chroma: VlcFourcc) {
        *self = Self {
            chroma,
            ..Self::default()
        };
    }

    /// Releases any owned metadata (`video_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Pure-Rust representation of `vout_display_place_t`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Pixel shader constant buffer (`PS_CONSTANT_BUFFER`, 256-byte aligned).
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq)]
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
            colorspace: [0.0; 12],
            opacity: 1.0,
            luminance_scale: 1.0,
            boundary_x: 1.0,
            boundary_y: 1.0,
            padding: [0.0; 48],
        }
    }
}

/// Vertex shader projection constant buffer (`VS_PROJECTION_CONST`, 256-byte aligned).
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VsProjectionConst {
    pub view: [f32; 4 * 4],
    pub zoom: [f32; 4 * 4],
    pub projection: [f32; 4 * 4],
    pub padding: [f32; 16],
}

impl Default for VsProjectionConst {
    fn default() -> Self {
        Self {
            view: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
            zoom: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
            projection: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
            padding: [0.0; 16],
        }
    }
}

/// Pure-Rust representation of `D3D11_VIEWPORT`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct D3d11Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

impl Default for D3d11Viewport {
    fn default() -> Self {
        Self {
            top_left_x: 0.0,
            top_left_y: 0.0,
            width: 0.0,
            height: 0.0,
            min_depth: 0.0,
            max_depth: 1.0,
        }
    }
}

/// Sampler filter mode (`D3D11_FILTER` subset used by D3D11 quad pixel shaders).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11Filter {
    #[default]
    MinMagMipPoint,
    MinMagLinearMipPoint,
}

/// Compiled shader bytecode container (`d3d_shader_blob`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3dShaderBlob {
    pub buffer: Vec<u8>,
    pub shader_kind: Option<ShaderKind>,
}

impl D3dShaderBlob {
    /// Releases the shader blob buffer and resets state (`D3D_ShaderBlobRelease`).
    pub fn release(&mut self) {
        self.buffer.clear();
        self.shader_kind = None;
    }

    /// Returns `true` when compiled bytecode is present.
    pub fn is_valid(&self) -> bool {
        !self.buffer.is_empty()
    }
}

/// Kind of shader represented by a `D3dShaderBlob`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShaderKind {
    VertexFlat,
    VertexProjection,
    PixelPlane(usize),
}

/// Pure-Rust handle modeling `ID3D11VertexShader`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11VertexShaderHandle {
    pub id: u64,
    pub bytecode_len: usize,
    pub flat: bool,
}

/// Vertex input element descriptor (`D3D11_INPUT_ELEMENT_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11InputElementDesc {
    pub semantic_name: &'static str,
    pub semantic_index: u32,
    pub dxgi_format: u32,
    pub input_slot: u32,
}

/// Pure-Rust handle modeling `ID3D11InputLayout`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11InputLayoutHandle {
    pub id: u64,
    pub elements: [D3d11InputElementDesc; 2],
}

/// Pure-Rust handle modeling `ID3D11PixelShader`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11PixelShaderHandle {
    pub id: u64,
    pub plane_index: usize,
    pub bytecode_len: usize,
}

/// Pure-Rust handle modeling `ID3D11SamplerState`.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11SamplerStateHandle {
    pub id: u64,
    pub filter: D3d11Filter,
    pub min_lod: f32,
    pub max_lod: f32,
}

/// Pure-Rust handle modeling `ID3D11Buffer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11BufferHandle {
    pub id: u64,
    pub byte_width: u32,
}

/// Pure-Rust handle modeling `ID3D11Resource`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Resource {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub dxgi_format: u32,
}

/// Pure-Rust handle modeling `ID3D11RenderTargetView`.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11RenderTargetViewHandle {
    pub id: u64,
    pub resource_id: u64,
    pub dxgi_format: u32,
    pub mip_slice: u32,
    pub last_clear_color: Option<[f32; 4]>,
}

/// Pure-Rust representation of `picture_sys_d3d11_t` from `modules/video_chroma/d3d11_fmt.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PictureSysD3d11 {
    pub slice_index: u32,
    pub resources: [Option<D3d11Resource>; DXGI_MAX_SHADER_VIEW],
    pub own_handle: bool,
}

impl PictureSysD3d11 {
    /// Releases texture/resource references (`ReleaseD3D11PictureSys`).
    pub fn release(&mut self) {
        for slot in &mut self.resources {
            *slot = None;
        }
        self.own_handle = false;
    }
}

/// Pure-Rust representation of `d3d_quad_t` from `modules/video_output/win32/d3d_shaders.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3dQuad {
    pub texture_format: Option<D3dFormat>,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub projection: VideoProjectionMode,
    pub width: u32,
    pub height: u32,
}

/// Pure-Rust representation of `d3d11_device_t` from `modules/video_chroma/d3d11_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Device {
    pub feature_level: u32,
    pub next_resource_id: u64,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            feature_level: D3D_FEATURE_LEVEL_11_0,
            next_resource_id: 1,
        }
    }
}

impl D3d11Device {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_resource_id;
        self.next_resource_id = self.next_resource_id.wrapping_add(1).max(1);
        id
    }
}

/// Compiled vertex shader and matching input layout (`struct d3d11_vertex_shader_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3d11VertexShader {
    pub shader: Option<D3d11VertexShaderHandle>,
    pub layout: Option<D3d11InputLayoutHandle>,
}

/// A textured quad displayed inside a D3D11 viewport (`struct d3d11_quad_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Quad {
    pub pic_sys: PictureSysD3d11,
    pub generic: D3dQuad,
    pub quad_fmt: VideoFormat,
    pub resource_count: u32,
    pub vertex_buffer: Option<D3d11BufferHandle>,
    pub index_buffer: Option<D3d11BufferHandle>,
    pub viewpoint_shader_constant: Option<D3d11BufferHandle>,
    pub p_pixel_shader_constants: Option<D3d11BufferHandle>,
    pub ps_constants_count: u32,
    pub d3d_pixel_shader: [Option<D3d11PixelShaderHandle>; DXGI_MAX_RENDER_TARGET],
    pub sampler_states: [Option<D3d11SamplerStateHandle>; 2],
    pub crop_viewport: [D3d11Viewport; DXGI_MAX_RENDER_TARGET],
    pub p_constants: PsConstantBuffer,
    pub v_constants: VsProjectionConst,
}

impl Default for D3d11Quad {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for D3d11Quad {
    fn drop(&mut self) {
        self.pic_sys.release();
        self.quad_fmt.clean();
    }
}

impl D3d11Quad {
    /// Constructs an initialized quad (`d3d11_quad_t::d3d11_quad_t()`).
    pub fn new() -> Self {
        let mut quad_fmt = VideoFormat::default();
        quad_fmt.init(VlcFourcc(0));
        Self {
            pic_sys: PictureSysD3d11::default(),
            generic: D3dQuad::default(),
            quad_fmt,
            resource_count: 0,
            vertex_buffer: None,
            index_buffer: None,
            viewpoint_shader_constant: None,
            p_pixel_shader_constants: None,
            ps_constants_count: 0,
            d3d_pixel_shader: Default::default(),
            sampler_states: Default::default(),
            crop_viewport: Default::default(),
            p_constants: PsConstantBuffer::default(),
            v_constants: VsProjectionConst::default(),
        }
    }

    /// Releases GPU buffers, shaders, samplers, and picture resources (`d3d11_quad_t::Reset()`).
    pub fn reset(&mut self) {
        self.p_pixel_shader_constants = None;
        self.vertex_buffer = None;
        self.index_buffer = None;
        self.viewpoint_shader_constant = None;
        for i in 0..DXGI_MAX_RENDER_TARGET {
            self.d3d_pixel_shader[i] = None;
            self.sampler_states[i] = None;
        }
        self.pic_sys.release();
    }

    /// Updates per-target crop viewports from display placement and output format (`d3d11_quad_t::UpdateViewport`).
    pub fn update_viewport(&mut self, place: &VoutDisplayPlace, display: &D3dFormat) {
        self.crop_viewport[0].top_left_x = place.x as f32;
        self.crop_viewport[0].top_left_y = place.y as f32;
        self.crop_viewport[0].width = place.width as f32;
        self.crop_viewport[0].height = place.height as f32;

        let Some(tex_fmt) = &self.generic.texture_format else {
            return;
        };

        let half_viewport = D3d11Viewport {
            top_left_x: (place.x / 2) as f32,
            top_left_y: (place.y / 2) as f32,
            width: (place.width / 2) as f32,
            height: (place.height / 2) as f32,
            min_depth: self.crop_viewport[1].min_depth,
            max_depth: self.crop_viewport[1].max_depth,
        };

        let display_is_subsampled_nv = display.format_texture == DXGI_FORMAT_NV12
            || display.format_texture == DXGI_FORMAT_P010;

        match tex_fmt.format_texture {
            DXGI_FORMAT_NV12 | DXGI_FORMAT_P010 => {
                self.crop_viewport[1] = half_viewport;
            }
            DXGI_FORMAT_R8G8B8A8_UNORM
            | DXGI_FORMAT_B8G8R8A8_UNORM
            | DXGI_FORMAT_B8G8R8X8_UNORM
            | DXGI_FORMAT_B5G6R5_UNORM
            | DXGI_FORMAT_R10G10B10A2_UNORM
            | DXGI_FORMAT_R16G16B16A16_UNORM
            | DXGI_FORMAT_YUY2
            | DXGI_FORMAT_AYUV
            | DXGI_FORMAT_Y210
            | DXGI_FORMAT_Y410 => {
                if display_is_subsampled_nv {
                    self.crop_viewport[1] = half_viewport;
                }
            }
            DXGI_FORMAT_UNKNOWN => match tex_fmt.fourcc {
                c if c == VLC_CODEC_I444_16L
                    || c == VLC_CODEC_I444_12L
                    || c == VLC_CODEC_I444_10L
                    || c == VLC_CODEC_I444 =>
                {
                    if !display_is_subsampled_nv {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    }
                }
                c if c == VLC_CODEC_YUVA => {
                    if !display_is_subsampled_nv {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    } else {
                        self.crop_viewport[1] = half_viewport;
                    }
                }
                c if c == VLC_CODEC_I420_10L
                    || c == VLC_CODEC_I420
                    || c == VLC_CODEC_YUV420A =>
                {
                    self.crop_viewport[1] = half_viewport;
                }
                _ => {}
            },
            _ => {}
        }
    }
}

fn target_count_for_format(fmt: &D3dFormat) -> usize {
    if fmt.format_texture == DXGI_FORMAT_NV12 || fmt.format_texture == DXGI_FORMAT_P010 {
        2
    } else if fmt.format_texture == DXGI_FORMAT_UNKNOWN && fmt.resource_format[1] != DXGI_FORMAT_UNKNOWN {
        // Planar subsampled/YUV formats rendered across two targets when needed.
        2
    } else {
        1
    }
}

fn dxgi_get_black_color(pixel_format: &D3dFormat) -> ([ [f32; 4]; DXGI_MAX_RENDER_TARGET ], [usize; DXGI_MAX_RENDER_TARGET]) {
    const BLACK_Y: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
    const BLACK_UV: [f32; 4] = [0.5, 0.5, 0.0, 0.0];
    const BLACK_RGBA: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    const BLACK_YUY2: [f32; 4] = [0.0, 0.5, 0.0, 0.5];
    const BLACK_VUYA: [f32; 4] = [0.5, 0.5, 0.0, 1.0];
    const BLACK_Y210: [f32; 4] = [0.0, 0.5, 0.5, 0.0];

    match pixel_format.format_texture {
        DXGI_FORMAT_NV12 | DXGI_FORMAT_P010 => ([BLACK_Y, BLACK_UV], [1, 2]),
        DXGI_FORMAT_R8G8B8A8_UNORM
        | DXGI_FORMAT_B8G8R8A8_UNORM
        | DXGI_FORMAT_B8G8R8X8_UNORM
        | DXGI_FORMAT_R10G10B10A2_UNORM
        | DXGI_FORMAT_B5G6R5_UNORM
        | DXGI_FORMAT_R16G16B16A16_UNORM => ([BLACK_RGBA, [0.0; 4]], [4, 0]),
        DXGI_FORMAT_YUY2 => ([BLACK_YUY2, [0.0; 4]], [4, 0]),
        DXGI_FORMAT_Y410 | DXGI_FORMAT_AYUV => ([BLACK_VUYA, [0.0; 4]], [4, 0]),
        DXGI_FORMAT_Y210 => ([BLACK_Y210, [0.0; 4]], [4, 0]),
        _ => ([[0.0; 4]; DXGI_MAX_RENDER_TARGET], [0, 0]),
    }
}

fn encode_shader_bytecode(tag: &[u8], feature_level: u32, flags: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(tag.len() + 8);
    out.extend_from_slice(tag);
    out.extend_from_slice(&feature_level.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out
}

/// Compiles pixel shader bytecode blobs for the quad's texture format (`D3D11_CompilePixelShaderBlob`).
pub fn d3d11_compile_pixel_shader_blob(
    d3d_dev: &D3d11Device,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    quad: &D3d11Quad,
    ps_blob: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    let tex_fmt = quad.generic.texture_format.as_ref().ok_or_else(|| {
        VlcError::InvalidArg("quad generic texture_format must be set before compiling pixel shader".to_string())
    })?;

    if tex_fmt.format_texture == DXGI_FORMAT_UNKNOWN && tex_fmt.resource_format[0] == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::Unsupported(format!(
            "unsupported texture format {}",
            tex_fmt.name
        )));
    }

    for blob in ps_blob.iter_mut() {
        blob.release();
    }

    let targets = target_count_for_format(tex_fmt);
    let flags = u32::from(src_full_range)
        | (u32::from(display.b_full_range) << 1)
        | ((transfer as u32) << 8);

    for (idx, blob) in ps_blob.iter_mut().take(targets).enumerate() {
        let mut tag = Vec::with_capacity(16);
        tag.extend_from_slice(b"DXBC_PS_");
        tag.push(b'0' + idx as u8);
        blob.buffer = encode_shader_bytecode(&tag, d3d_dev.feature_level, flags);
        blob.shader_kind = Some(ShaderKind::PixelPlane(idx));
    }

    Ok(())
}

/// Creates sampler states and pixel shaders on `quad` from compiled blobs (`D3D11_SetQuadPixelShader`).
pub fn d3d11_set_quad_pixel_shader(
    d3d_dev: &mut D3d11Device,
    sharp: bool,
    quad: &mut D3d11Quad,
    ps_blob: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    if !ps_blob[0].is_valid() {
        ps_blob[0].release();
        ps_blob[1].release();
        return Err(VlcError::InvalidArg(
            "primary pixel shader blob is empty".to_string(),
        ));
    }

    let primary_filter = if sharp {
        D3d11Filter::MinMagMipPoint
    } else {
        D3d11Filter::MinMagLinearMipPoint
    };

    let sampler0_id = d3d_dev.alloc_id();
    quad.sampler_states[0] = Some(D3d11SamplerStateHandle {
        id: sampler0_id,
        filter: primary_filter,
        min_lod: 0.0,
        max_lod: f32::MAX,
    });

    let sampler1_id = d3d_dev.alloc_id();
    quad.sampler_states[1] = Some(D3d11SamplerStateHandle {
        id: sampler1_id,
        filter: D3d11Filter::MinMagMipPoint,
        min_lod: 0.0,
        max_lod: f32::MAX,
    });

    let ps0_id = d3d_dev.alloc_id();
    quad.d3d_pixel_shader[0] = Some(D3d11PixelShaderHandle {
        id: ps0_id,
        plane_index: 0,
        bytecode_len: ps_blob[0].buffer.len(),
    });
    ps_blob[0].release();

    if ps_blob[1].is_valid() {
        let ps1_id = d3d_dev.alloc_id();
        quad.d3d_pixel_shader[1] = Some(D3d11PixelShaderHandle {
            id: ps1_id,
            plane_index: 1,
            bytecode_len: ps_blob[1].buffer.len(),
        });
        ps_blob[1].release();
    } else {
        quad.d3d_pixel_shader[1] = None;
    }

    Ok(())
}

/// Compiles a flat or projection vertex shader bytecode blob (`D3D11_CompileVertexShaderBlob`).
pub fn d3d11_compile_vertex_shader_blob(
    d3d_dev: &D3d11Device,
    flat: bool,
    vs_blob: &mut D3dShaderBlob,
) -> VlcResult<()> {
    if d3d_dev.feature_level < D3D_FEATURE_LEVEL_9_1 {
        return Err(VlcError::Unsupported(format!(
            "unsupported D3D feature level 0x{:x}",
            d3d_dev.feature_level
        )));
    }

    vs_blob.release();
    let tag: &[u8] = if flat { b"DXBC_VS_FLAT" } else { b"DXBC_VS_PROJ" };
    vs_blob.buffer = encode_shader_bytecode(tag, d3d_dev.feature_level, u32::from(flat));
    vs_blob.shader_kind = Some(if flat {
        ShaderKind::VertexFlat
    } else {
        ShaderKind::VertexProjection
    });
    Ok(())
}

/// Creates a D3D11 vertex shader and `d3d_vertex_t` input layout (`D3D11_CreateVertexShader`).
///
/// Always releases `vs_blob` on both success and failure, matching VLC's `D3D_ShaderBlobRelease`.
pub fn d3d11_create_vertex_shader(
    vs_blob: &mut D3dShaderBlob,
    d3d_dev: &mut D3d11Device,
    output: &mut D3d11VertexShader,
) -> VlcResult<()> {
    if !vs_blob.is_valid() {
        vs_blob.release();
        return Err(VlcError::InvalidArg(
            "vertex shader blob is empty".to_string(),
        ));
    }

    let flat = matches!(vs_blob.shader_kind, Some(ShaderKind::VertexFlat));
    let bytecode_len = vs_blob.buffer.len();
    let shader_id = d3d_dev.alloc_id();
    let layout_id = d3d_dev.alloc_id();

    // Matches d3d_vertex_t: POSITION (float3) + TEXCOORD (float2)
    const DXGI_FORMAT_R32G32B32_FLOAT: u32 = 6;
    const DXGI_FORMAT_R32G32_FLOAT: u32 = 16;

    output.shader = Some(D3d11VertexShaderHandle {
        id: shader_id,
        bytecode_len,
        flat,
    });
    output.layout = Some(D3d11InputLayoutHandle {
        id: layout_id,
        elements: [
            D3d11InputElementDesc {
                semantic_name: "POSITION",
                semantic_index: 0,
                dxgi_format: DXGI_FORMAT_R32G32B32_FLOAT,
                input_slot: 0,
            },
            D3d11InputElementDesc {
                semantic_name: "TEXCOORD",
                semantic_index: 0,
                dxgi_format: DXGI_FORMAT_R32G32_FLOAT,
                input_slot: 0,
            },
        ],
    });

    vs_blob.release();
    Ok(())
}

/// Creates `ID3D11RenderTargetView` handles for each active resource format (`D3D11_CreateRenderTargets`).
pub fn d3d11_create_render_targets(
    d3d_dev: &mut D3d11Device,
    texture: &D3d11Resource,
    cfg: &D3dFormat,
    output: &mut [Option<D3d11RenderTargetViewHandle>; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    for slot in output.iter_mut() {
        *slot = None;
    }

    for i in 0..DXGI_MAX_SHADER_VIEW {
        let fmt = cfg.resource_format[i];
        if fmt != DXGI_FORMAT_UNKNOWN {
            if i >= DXGI_MAX_RENDER_TARGET {
                return Err(VlcError::Unsupported(format!(
                    "render target count exceeds DXGI_MAX_RENDER_TARGET ({DXGI_MAX_RENDER_TARGET})"
                )));
            }
            let rtv_id = d3d_dev.alloc_id();
            output[i] = Some(D3d11RenderTargetViewHandle {
                id: rtv_id,
                resource_id: texture.id,
                dxgi_format: fmt,
                mip_slice: 0,
                last_clear_color: None,
            });
        }
    }

    Ok(())
}

/// Clears active render target views to format-appropriate black (`D3D11_ClearRenderTargets`).
pub fn d3d11_clear_render_targets(
    _d3d_dev: &mut D3d11Device,
    cfg: &D3dFormat,
    targets: &mut [Option<D3d11RenderTargetViewHandle>; DXGI_MAX_RENDER_TARGET],
) {
    let (black, color_count) = dxgi_get_black_color(cfg);
    for i in 0..DXGI_MAX_RENDER_TARGET {
        if color_count[i] > 0 {
            if let Some(rtv) = targets[i].as_mut() {
                rtv.last_clear_color = Some(black[i]);
            }
        }
    }
}

/// Releases the compiled vertex shader and input layout (`D3D11_ReleaseVertexShader`).
pub fn d3d11_release_vertex_shader(shader: &mut D3d11VertexShader) {
    shader.layout = None;
    shader.shader = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;

    fn nv12_format() -> D3dFormat {
        D3dFormat {
            name: "NV12",
            format_texture: DXGI_FORMAT_NV12,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VLC_CODEC_NV12,
            bits_per_channel: 8,
            width_denominator: 2,
            height_denominator: 2,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [
                DXGI_FORMAT_R8_UNORM,
                DXGI_FORMAT_R8G8_UNORM,
                DXGI_FORMAT_UNKNOWN,
                DXGI_FORMAT_UNKNOWN,
            ],
        }
    }

    fn rgba_format() -> D3dFormat {
        D3dFormat {
            name: "R8G8B8A8",
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VLC_CODEC_RGBA,
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 8,
            resource_factor: 1,
            resource_format: [
                DXGI_FORMAT_R8G8B8A8_UNORM,
                DXGI_FORMAT_UNKNOWN,
                DXGI_FORMAT_UNKNOWN,
                DXGI_FORMAT_UNKNOWN,
            ],
        }
    }

    #[test]
    fn constant_buffers_are_16_byte_aligned_256_bytes() {
        assert_eq!(size_of::<PsConstantBuffer>(), 256);
        assert_eq!(size_of::<PsConstantBuffer>() % 16, 0);
        assert_eq!(size_of::<VsProjectionConst>(), 256);
        assert_eq!(size_of::<VsProjectionConst>() % 16, 0);
    }

    #[test]
    fn vertex_shader_compile_create_and_release_always_frees_blob() {
        let mut dev = D3d11Device::default();
        let mut vs_blob = D3dShaderBlob::default();
        d3d11_compile_vertex_shader_blob(&dev, true, &mut vs_blob).expect("compile flat VS");
        assert!(vs_blob.is_valid());

        let mut vs = D3d11VertexShader::default();
        d3d11_create_vertex_shader(&mut vs_blob, &mut dev, &mut vs).expect("create VS");
        assert!(!vs_blob.is_valid(), "blob must be released after creation");
        assert!(vs.shader.as_ref().is_some_and(|s| s.flat));
        assert_eq!(
            vs.layout.as_ref().map(|l| (l.elements[0].semantic_name, l.elements[1].semantic_name)),
            Some(("POSITION", "TEXCOORD"))
        );

        d3d11_release_vertex_shader(&mut vs);
        assert!(vs.shader.is_none());
        assert!(vs.layout.is_none());

        // Empty blob fails and leaves vs untouched.
        assert!(d3d11_create_vertex_shader(&mut vs_blob, &mut dev, &mut vs).is_err());
    }

    #[test]
    fn pixel_shader_compile_set_and_quad_reset_lifecycle() {
        let mut dev = D3d11Device::default();
        let display = DisplayInfo::default();
        let mut quad = D3d11Quad::new();
        quad.generic.texture_format = Some(nv12_format());

        let mut blobs: [D3dShaderBlob; DXGI_MAX_RENDER_TARGET] = Default::default();
        d3d11_compile_pixel_shader_blob(
            &dev,
            &display,
            VideoTransferFunc::Bt709,
            false,
            &quad,
            &mut blobs,
        )
        .expect("compile NV12 pixel shaders");

        assert!(blobs[0].is_valid());
        assert!(blobs[1].is_valid());

        d3d11_set_quad_pixel_shader(&mut dev, true, &mut quad, &mut blobs)
            .expect("attach pixel shaders and samplers");

        assert!(!blobs[0].is_valid());
        assert!(!blobs[1].is_valid());
        assert_eq!(
            quad.sampler_states[0].as_ref().map(|s| s.filter),
            Some(D3d11Filter::MinMagMipPoint)
        );
        assert!(quad.d3d_pixel_shader[0].is_some());
        assert!(quad.d3d_pixel_shader[1].is_some());

        quad.reset();
        assert!(quad.d3d_pixel_shader[0].is_none());
        assert!(quad.d3d_pixel_shader[1].is_none());
        assert!(quad.sampler_states[0].is_none());
        assert!(quad.sampler_states[1].is_none());
    }

    #[test]
    fn update_viewport_handles_nv12_subsampling_and_rgb_display() {
        let place = VoutDisplayPlace {
            x: 10,
            y: 20,
            width: 1920,
            height: 1080,
        };
        let rgba = rgba_format();
        let nv12 = nv12_format();

        let mut quad = D3d11Quad::new();
        quad.generic.texture_format = Some(nv12.clone());
        quad.update_viewport(&place, &rgba);
        assert_eq!(quad.crop_viewport[0].width, 1920.0);
        assert_eq!(quad.crop_viewport[0].height, 1080.0);
        assert_eq!(quad.crop_viewport[1].top_left_x, 5.0);
        assert_eq!(quad.crop_viewport[1].top_left_y, 10.0);
        assert_eq!(quad.crop_viewport[1].width, 960.0);
        assert_eq!(quad.crop_viewport[1].height, 540.0);

        let mut rgba_quad = D3d11Quad::new();
        rgba_quad.generic.texture_format = Some(rgba.clone());
        rgba_quad.update_viewport(&place, &nv12);
        assert_eq!(rgba_quad.crop_viewport[1].width, 960.0);
        assert_eq!(rgba_quad.crop_viewport[1].height, 540.0);
    }

    #[test]
    fn render_targets_create_and_clear_with_format_black_colors() {
        let mut dev = D3d11Device::default();
        let nv12 = nv12_format();
        let tex = D3d11Resource {
            id: 42,
            width: 1920,
            height: 1080,
            dxgi_format: DXGI_FORMAT_NV12,
        };

        let mut rtvs: [Option<D3d11RenderTargetViewHandle>; DXGI_MAX_RENDER_TARGET] = Default::default();
        d3d11_create_render_targets(&mut dev, &tex, &nv12, &mut rtvs).expect("create NV12 RTVs");
        assert_eq!(rtvs[0].as_ref().map(|r| r.dxgi_format), Some(DXGI_FORMAT_R8_UNORM));
        assert_eq!(rtvs[1].as_ref().map(|r| r.dxgi_format), Some(DXGI_FORMAT_R8G8_UNORM));

        d3d11_clear_render_targets(&mut dev, &nv12, &mut rtvs);
        assert_eq!(
            rtvs[0].as_ref().and_then(|r| r.last_clear_color),
            Some([0.0, 0.0, 0.0, 0.0])
        );
        assert_eq!(
            rtvs[1].as_ref().and_then(|r| r.last_clear_color),
            Some([0.5, 0.5, 0.0, 0.0])
        );

        let rgba = rgba_format();
        let mut rgba_rtvs: [Option<D3d11RenderTargetViewHandle>; DXGI_MAX_RENDER_TARGET] = Default::default();
        d3d11_create_render_targets(&mut dev, &tex, &rgba, &mut rgba_rtvs).expect("create RGBA RTV");
        assert!(rgba_rtvs[0].is_some());
        assert!(rgba_rtvs[1].is_none());
        d3d11_clear_render_targets(&mut dev, &rgba, &mut rgba_rtvs);
        assert_eq!(
            rgba_rtvs[0].as_ref().and_then(|r| r.last_clear_color),
            Some([0.0, 0.0, 0.0, 1.0])
        );
    }
}
