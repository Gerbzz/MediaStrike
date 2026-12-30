//! Pure-Rust port of `modules/video_output/win32/d3d11_quad.cpp` from `videolan/vlc`.
//!
//! Direct3D 11 quad allocation, setup, vertex/constant buffer updates, viewport
//! cropping, rendering dispatch, and GPU fence synchronization.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/video_output/win32/d3d11_quad.cpp`
//! - Header: `modules/video_output/win32/d3d11_quad.h`
//! - Copyright (C) 2017-2018 VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::mem::size_of;

use crate::prelude::*;

/// Maximum shader resource views bound per quad draw (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum render targets per quad (e.g. Y + UV planes for NV12/P010) (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Constant buffer selector for pixel shader luminance/colorspace bounds (`PS_CONST_LUMI_BOUNDS`).
pub const PS_CONST_LUMI_BOUNDS: u32 = 0;

/// Constant buffer selector for vertex shader 360/cubemap viewpoint (`VS_CONST_VIEWPOINT`).
pub const VS_CONST_VIEWPOINT: u32 = 1;

/// VLC FourCC constants referenced by `d3d11_quad_t::UpdateViewport`.
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");

/// Default peak brightness values from `d3d_shaders.h`.
pub const DEFAULT_BRIGHTNESS: f32 = 100.0;
pub const MAX_HLG_BRIGHTNESS: f32 = 1000.0;
pub const MAX_PQ_BRIGHTNESS: f32 = 10000.0;

/// Subset of `DXGI_FORMAT` values handled by Direct3D11 quad rendering.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R16G16B16A16Unorm,
    R10G10B10A2Unorm,
    R8G8B8A8Unorm,
    R16Uint,
    B8G8R8A8Unorm,
    B8G8R8X8Unorm,
    B5G6R5Unorm,
    Nv12,
    P010,
    Yuy2,
    Ayuv,
    Y210,
    Y410,
}

impl DxgiFormat {
    /// Returns `true` if this DXGI format is an RGB/RGBA surface format.
    pub const fn is_rgb(self) -> bool {
        matches!(
            self,
            Self::R8G8B8A8Unorm
                | Self::B8G8R8A8Unorm
                | Self::B8G8R8X8Unorm
                | Self::B5G6R5Unorm
                | Self::R10G10B10A2Unorm
                | Self::R16G16B16A16Unorm
        )
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
    Unsupported(i32),
}

/// Video orientation/flip transform (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Identity,
    R90,
    R180,
    R270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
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
    Hlg,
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

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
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

/// 2D rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Placement rectangle inside the display output (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Direct3D 11 viewport (`D3D11_VIEWPORT`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3d11Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

/// Direct3D texture/render format descriptor (`d3d_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dFormat {
    pub name: String,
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
            name: String::new(),
            format_texture: DxgiFormat::Unknown,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc(0),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Counts non-unknown shader resource views in `resource_format` (`DxgiResourceCount`).
pub fn dxgi_resource_count(format: &D3dFormat) -> usize {
    format
        .resource_format
        .iter()
        .take_while(|&&f| f != DxgiFormat::Unknown)
        .count()
}

/// Returns `true` if `format` represents an RGB texture format (`DxgiIsRGBFormat`).
pub fn dxgi_is_rgb_format(format: &D3dFormat) -> bool {
    format.format_texture.is_rgb()
        || (format.format_texture == DxgiFormat::Unknown
            && format.resource_format[0].is_rgb())
}

/// Video format subset used by Direct3D11 quad configuration (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub orientation: VideoTransform,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: 0,
            i_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            orientation: VideoTransform::Identity,
        }
    }
}

/// Display target format and HDR metadata (`display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayInfo {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub b_full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: D3dFormat,
    pub orientation: VideoTransform,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Srgb,
            color: VideoColorSpace::Bt709,
            b_full_range: true,
            luminance_peak: 100,
            pixel_format: D3dFormat {
                name: "RGBA".to_string(),
                format_texture: DxgiFormat::R8G8B8A8Unorm,
                resource_format: [
                    DxgiFormat::R8G8B8A8Unorm,
                    DxgiFormat::Unknown,
                    DxgiFormat::Unknown,
                    DxgiFormat::Unknown,
                ],
                ..D3dFormat::default()
            },
            orientation: VideoTransform::Identity,
        }
    }
}

/// Viewpoint orientation and field of view (`vlc_viewpoint_t`).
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
            fov: 80.0,
        }
    }
}

/// Vertex structure (`d3d_vertex_t`).
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3dVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
}

/// Pixel shader constant buffer (`PS_CONSTANT_BUFFER`), 16-byte aligned (256 bytes).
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

const _: () = assert!(size_of::<PsConstantBuffer>() % 16 == 0);

impl Default for PsConstantBuffer {
    fn default() -> Self {
        Self {
            colorspace: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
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

/// Vertex shader projection constant buffer (`VS_PROJECTION_CONST`), 16-byte aligned (256 bytes).
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VsProjectionConst {
    pub view: [f32; 4 * 4],
    pub zoom: [f32; 4 * 4],
    pub projection: [f32; 4 * 4],
    pub padding: [f32; 16],
}

const _: () = assert!(size_of::<VsProjectionConst>() % 16 == 0);

impl Default for VsProjectionConst {
    fn default() -> Self {
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        Self {
            view: identity,
            zoom: identity,
            projection: identity,
            padding: [0.0; 16],
        }
    }
}

/// Generic D3D quad geometry and shader parameters (`d3d_quad_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct D3dQuad {
    pub texture_format: D3dFormat,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub projection: VideoProjectionMode,
    pub i_width: u32,
    pub i_height: u32,
    pub shader_constants: PsConstantBuffer,
    pub vertex_constants: VsProjectionConst,
}

/// Primitive topology (`D3D11_PRIMITIVE_TOPOLOGY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3d11PrimitiveTopology {
    TriangleList,
}

/// Buffer usage (`D3D11_USAGE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11Usage {
    #[default]
    Dynamic,
}

/// Buffer bind flags (`D3D11_BIND_FLAG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11BindFlag {
    #[default]
    VertexBuffer,
    IndexBuffer,
    ConstantBuffer,
}

/// Buffer CPU access flags (`D3D11_CPU_ACCESS_FLAG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11CpuAccessFlag {
    #[default]
    Write,
}

/// Buffer description (`D3D11_BUFFER_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11BufferDesc {
    pub usage: D3d11Usage,
    pub byte_width: usize,
    pub bind_flags: D3d11BindFlag,
    pub cpu_access_flags: D3d11CpuAccessFlag,
}

/// Typed contents stored inside a mapped D3D11 buffer.
#[derive(Debug, Clone, PartialEq)]
pub enum D3d11BufferData {
    Vertices(Vec<D3dVertex>),
    Indices(Vec<u16>),
    PsConstants(PsConstantBuffer),
    VsConstants(VsProjectionConst),
}

/// Opaque handle representing a Direct3D 11 buffer (`ID3D11Buffer`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Buffer {
    pub id: u64,
    pub desc: D3d11BufferDesc,
}

/// Opaque handle representing a Direct3D 11 input layout (`ID3D11InputLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11InputLayout {
    pub id: u64,
}

/// Opaque handle representing a Direct3D 11 vertex shader (`ID3D11VertexShader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11VertexShaderHandle {
    pub id: u64,
}

/// Opaque handle representing a Direct3D 11 pixel shader (`ID3D11PixelShader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11PixelShader {
    pub id: u64,
}

/// Opaque handle representing a Direct3D 11 sampler state (`ID3D11SamplerState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11SamplerState {
    pub id: u64,
}

/// Opaque handle representing a shader resource view (`ID3D11ShaderResourceView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11ShaderResourceView {
    pub id: u64,
}

/// Opaque handle representing a render target view (`ID3D11RenderTargetView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11RenderTargetView {
    pub id: u64,
}

/// Compiled vertex shader pair (`d3d11_vertex_shader_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VertexShader {
    pub shader: D3d11VertexShaderHandle,
    pub layout: D3d11InputLayout,
}

/// Picture system resource holder (`picture_sys_d3d11_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureSysD3d11 {
    pub resource_views: [Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
}

impl PictureSysD3d11 {
    /// Releases all bound picture shader resource views (`ReleaseD3D11PictureSys`).
    pub fn release(&mut self) {
        self.resource_views = [None; DXGI_MAX_SHADER_VIEW];
    }
}

/// Direct3D 11 quad state (`d3d11_quad_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Quad {
    pub pic_sys: PictureSysD3d11,
    pub generic: D3dQuad,
    pub quad_fmt: VideoFormat,
    pub resource_count: usize,
    pub vertex_buffer: Option<D3d11Buffer>,
    pub index_buffer: Option<D3d11Buffer>,
    pub viewpoint_shader_constant: Option<D3d11Buffer>,
    pub p_pixel_shader_constants: Option<D3d11Buffer>,
    pub ps_constants_count: u32,
    pub d3d_pixel_shader: [Option<D3d11PixelShader>; DXGI_MAX_RENDER_TARGET],
    pub sampler_states: [Option<D3d11SamplerState>; DXGI_MAX_RENDER_TARGET],
    pub crop_viewport: [D3d11Viewport; DXGI_MAX_RENDER_TARGET],
}

impl Default for D3d11Quad {
    fn default() -> Self {
        Self {
            pic_sys: PictureSysD3d11::default(),
            generic: D3dQuad::default(),
            quad_fmt: VideoFormat::default(),
            resource_count: 0,
            vertex_buffer: None,
            index_buffer: None,
            viewpoint_shader_constant: None,
            p_pixel_shader_constants: None,
            ps_constants_count: 0,
            d3d_pixel_shader: [None; DXGI_MAX_RENDER_TARGET],
            sampler_states: [None; DXGI_MAX_RENDER_TARGET],
            crop_viewport: [D3d11Viewport::default(); DXGI_MAX_RENDER_TARGET],
        }
    }
}

impl D3d11Quad {
    /// Releases GPU resources associated with the quad (`d3d11_quad_t::Reset`).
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

    /// Updates per-plane crop viewports for the active texture and display formats
    /// (`d3d11_quad_t::UpdateViewport`).
    pub fn update_viewport(&mut self, place: &VoutDisplayPlace, display: &D3dFormat) -> VlcResult<()> {
        self.crop_viewport[0].top_left_x = place.x as f32;
        self.crop_viewport[0].top_left_y = place.y as f32;
        self.crop_viewport[0].width = place.width as f32;
        self.crop_viewport[0].height = place.height as f32;

        let half_x = (place.x / 2) as f32;
        let half_y = (place.y / 2) as f32;
        let half_w = (place.width / 2) as f32;
        let half_h = (place.height / 2) as f32;

        let set_half_plane1 = |vp: &mut D3d11Viewport| {
            vp.top_left_x = half_x;
            vp.top_left_y = half_y;
            vp.width = half_w;
            vp.height = half_h;
        };

        let display_is_subsampled_nv = matches!(
            display.format_texture,
            DxgiFormat::Nv12 | DxgiFormat::P010
        );

        match self.generic.texture_format.format_texture {
            DxgiFormat::Nv12 | DxgiFormat::P010 => {
                set_half_plane1(&mut self.crop_viewport[1]);
            }
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::B8G8R8X8Unorm
            | DxgiFormat::B5G6R5Unorm
            | DxgiFormat::R10G10B10A2Unorm
            | DxgiFormat::R16G16B16A16Unorm
            | DxgiFormat::Yuy2
            | DxgiFormat::Ayuv
            | DxgiFormat::Y210
            | DxgiFormat::Y410 => {
                if display_is_subsampled_nv {
                    set_half_plane1(&mut self.crop_viewport[1]);
                }
            }
            DxgiFormat::Unknown => {
                let fourcc = self.generic.texture_format.fourcc;
                if fourcc == VLC_CODEC_I444_16L
                    || fourcc == VLC_CODEC_I444_12L
                    || fourcc == VLC_CODEC_I444_10L
                    || fourcc == VLC_CODEC_I444
                {
                    if !display_is_subsampled_nv {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    }
                } else if fourcc == VLC_CODEC_YUVA {
                    if !display_is_subsampled_nv {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    } else {
                        set_half_plane1(&mut self.crop_viewport[1]);
                    }
                } else if fourcc == VLC_CODEC_I420_10L
                    || fourcc == VLC_CODEC_I420
                    || fourcc == VLC_CODEC_YUV420A
                {
                    set_half_plane1(&mut self.crop_viewport[1]);
                }
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported texture format in UpdateViewport: {other:?}"
                )));
            }
        }

        Ok(())
    }
}

/// GPU fence state (`d3d11_gpu_fence`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11GpuFence {
    pub d3d_render_fence: Option<u64>,
    pub d3d_context4: Option<u64>,
    pub render_fence: u64,
    pub render_finished: Option<u64>,
}

/// Abstract Direct3D 11 device/context interface required by `d3d11_quad.cpp`.
pub trait D3d11DeviceContext {
    fn create_buffer(&mut self, desc: D3d11BufferDesc) -> VlcResult<D3d11Buffer>;
    fn write_buffer(&mut self, buffer: &D3d11Buffer, data: D3d11BufferData) -> VlcResult<()>;

    fn ia_set_primitive_topology(&mut self, topology: D3d11PrimitiveTopology);
    fn ia_set_input_layout(&mut self, layout: D3d11InputLayout);
    fn ia_set_vertex_buffer(&mut self, slot: u32, buffer: &D3d11Buffer, stride: u32, offset: u32);
    fn ia_set_index_buffer(&mut self, buffer: &D3d11Buffer, format: DxgiFormat, offset: u32);

    fn vs_set_constant_buffer(&mut self, slot: u32, buffer: &D3d11Buffer);
    fn vs_set_shader(&mut self, shader: D3d11VertexShaderHandle);

    fn ps_set_samplers(&mut self, start_slot: u32, samplers: &[Option<D3d11SamplerState>]);
    fn ps_set_constant_buffer(&mut self, slot: u32, buffer: &D3d11Buffer);
    fn ps_set_shader_resources(&mut self, start_slot: u32, views: &[Option<D3d11ShaderResourceView>]);
    fn ps_set_shader(&mut self, shader: D3d11PixelShader);

    fn om_set_render_targets(&mut self, rtv: D3d11RenderTargetView);
    fn rs_set_viewports(&mut self, viewports: &[D3d11Viewport]);
    fn draw_indexed(&mut self, index_count: u32, start_index: u32, base_vertex: i32);

    fn supports_fence(&self) -> bool;
    fn create_fence(&mut self, initial_value: u64) -> VlcResult<(u64, u64, u64)>;
    fn signal_and_wait_fence(&mut self, fence_id: u64, context4_id: u64, event_id: u64, value: u64) -> VlcResult<()>;
    fn close_fence_event(&mut self, event_id: u64);
}

/// Recorded draw call for pure-Rust inspection and testing.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedDrawCall {
    pub index_count: u32,
    pub pixel_shader: D3d11PixelShader,
    pub render_target: Option<D3d11RenderTargetView>,
    pub viewport: D3d11Viewport,
}

/// Pure-Rust in-memory Direct3D 11 device & immediate context implementation.
#[derive(Debug, Clone)]
pub struct SoftwareD3d11Device {
    next_id: u64,
    pub fence_supported: bool,
    pub fail_next_buffer_create: bool,
    pub fail_next_map: bool,
    pub buffers: Vec<(u64, D3d11BufferDesc, Option<D3d11BufferData>)>,
    pub topology: Option<D3d11PrimitiveTopology>,
    pub input_layout: Option<D3d11InputLayout>,
    pub bound_vertex_buffer: Option<(u64, u32, u32)>,
    pub bound_index_buffer: Option<(u64, DxgiFormat, u32)>,
    pub bound_vs_const: Option<u64>,
    pub bound_vs: Option<D3d11VertexShaderHandle>,
    pub bound_samplers: Vec<Option<D3d11SamplerState>>,
    pub bound_ps_const: Option<u64>,
    pub bound_ps_srvs: Vec<Option<D3d11ShaderResourceView>>,
    pub current_rtv: Option<D3d11RenderTargetView>,
    pub current_ps: Option<D3d11PixelShader>,
    pub current_viewport: Option<D3d11Viewport>,
    pub draw_calls: Vec<RecordedDrawCall>,
    pub last_signaled_fence: Option<u64>,
}

impl Default for SoftwareD3d11Device {
    fn default() -> Self {
        Self {
            next_id: 1,
            fence_supported: true,
            fail_next_buffer_create: false,
            fail_next_map: false,
            buffers: Vec::new(),
            topology: None,
            input_layout: None,
            bound_vertex_buffer: None,
            bound_index_buffer: None,
            bound_vs_const: None,
            bound_vs: None,
            bound_samplers: Vec::new(),
            bound_ps_const: None,
            bound_ps_srvs: Vec::new(),
            current_rtv: None,
            current_ps: None,
            current_viewport: None,
            draw_calls: Vec::new(),
            last_signaled_fence: None,
        }
    }
}

impl SoftwareD3d11Device {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn buffer_data(&self, id: u64) -> Option<&D3d11BufferData> {
        self.buffers
            .iter()
            .find(|(buf_id, _, _)| *buf_id == id)
            .and_then(|(_, _, data)| data.as_ref())
    }
}

impl D3d11DeviceContext for SoftwareD3d11Device {
    fn create_buffer(&mut self, desc: D3d11BufferDesc) -> VlcResult<D3d11Buffer> {
        if self.fail_next_buffer_create {
            self.fail_next_buffer_create = false;
            return Err(VlcError::Generic("simulated CreateBuffer failure".to_string()));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.buffers.push((id, desc, None));
        Ok(D3d11Buffer { id, desc })
    }

    fn write_buffer(&mut self, buffer: &D3d11Buffer, data: D3d11BufferData) -> VlcResult<()> {
        if self.fail_next_map {
            self.fail_next_map = false;
            return Err(VlcError::Generic("simulated Map(WRITE_DISCARD) failure".to_string()));
        }
        let entry = self
            .buffers
            .iter_mut()
            .find(|(id, _, _)| *id == buffer.id)
            .ok_or(VlcError::NoObj)?;
        entry.2 = Some(data);
        Ok(())
    }

    fn ia_set_primitive_topology(&mut self, topology: D3d11PrimitiveTopology) {
        self.topology = Some(topology);
    }

    fn ia_set_input_layout(&mut self, layout: D3d11InputLayout) {
        self.input_layout = Some(layout);
    }

    fn ia_set_vertex_buffer(&mut self, _slot: u32, buffer: &D3d11Buffer, stride: u32, offset: u32) {
        self.bound_vertex_buffer = Some((buffer.id, stride, offset));
    }

    fn ia_set_index_buffer(&mut self, buffer: &D3d11Buffer, format: DxgiFormat, offset: u32) {
        self.bound_index_buffer = Some((buffer.id, format, offset));
    }

    fn vs_set_constant_buffer(&mut self, _slot: u32, buffer: &D3d11Buffer) {
        self.bound_vs_const = Some(buffer.id);
    }

    fn vs_set_shader(&mut self, shader: D3d11VertexShaderHandle) {
        self.bound_vs = Some(shader);
    }

    fn ps_set_samplers(&mut self, _start_slot: u32, samplers: &[Option<D3d11SamplerState>]) {
        self.bound_samplers = samplers.to_vec();
    }

    fn ps_set_constant_buffer(&mut self, _slot: u32, buffer: &D3d11Buffer) {
        self.bound_ps_const = Some(buffer.id);
    }

    fn ps_set_shader_resources(&mut self, _start_slot: u32, views: &[Option<D3d11ShaderResourceView>]) {
        self.bound_ps_srvs = views.to_vec();
    }

    fn ps_set_shader(&mut self, shader: D3d11PixelShader) {
        self.current_ps = Some(shader);
    }

    fn om_set_render_targets(&mut self, rtv: D3d11RenderTargetView) {
        self.current_rtv = Some(rtv);
    }

    fn rs_set_viewports(&mut self, viewports: &[D3d11Viewport]) {
        self.current_viewport = viewports.first().copied();
    }

    fn draw_indexed(&mut self, index_count: u32, _start_index: u32, _base_vertex: i32) {
        if let (Some(pixel_shader), Some(viewport)) = (self.current_ps, self.current_viewport) {
            self.draw_calls.push(RecordedDrawCall {
                index_count,
                pixel_shader,
                render_target: self.current_rtv,
                viewport,
            });
        }
    }

    fn supports_fence(&self) -> bool {
        self.fence_supported
    }

    fn create_fence(&mut self, _initial_value: u64) -> VlcResult<(u64, u64, u64)> {
        if !self.fence_supported {
            return Err(VlcError::Unsupported("ID3D11Device5 fence unsupported".to_string()));
        }
        let fence_id = self.next_id;
        let ctx_id = self.next_id + 1;
        let evt_id = self.next_id + 2;
        self.next_id += 3;
        Ok((fence_id, ctx_id, evt_id))
    }

    fn signal_and_wait_fence(&mut self, _fence_id: u64, _context4_id: u64, _event_id: u64, value: u64) -> VlcResult<()> {
        self.last_signaled_fence = Some(value);
        Ok(())
    }

    fn close_fence_event(&mut self, _event_id: u64) {}
}

/// Renders the quad across its configured pixel-shader planes (`D3D11_RenderQuad`).
pub fn d3d11_render_quad<D, F>(
    d3d_dev: &mut D,
    quad: &D3d11Quad,
    vsshader: &D3d11VertexShader,
    resource_view: &[Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    mut select_plane: F,
) -> VlcResult<()>
where
    D: D3d11DeviceContext,
    F: FnMut(usize) -> Option<Option<D3d11RenderTargetView>>,
{
    if quad.resource_count > DXGI_MAX_SHADER_VIEW {
        return Err(VlcError::InvalidArg(format!(
            "quad resource_count {} exceeds DXGI_MAX_SHADER_VIEW ({})",
            quad.resource_count, DXGI_MAX_SHADER_VIEW
        )));
    }

    let vertex_buffer = quad
        .vertex_buffer
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing quad vertexBuffer".to_string()))?;
    let index_buffer = quad
        .index_buffer
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing quad indexBuffer".to_string()))?;
    let ps_const = quad
        .p_pixel_shader_constants
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("missing quad pPixelShaderConstants".to_string()))?;

    /* Render the quad */
    d3d_dev.ia_set_primitive_topology(D3d11PrimitiveTopology::TriangleList);

    /* vertex shader */
    d3d_dev.ia_set_input_layout(vsshader.layout);
    d3d_dev.ia_set_vertex_buffer(0, vertex_buffer, quad.generic.vertex_stride, 0);
    d3d_dev.ia_set_index_buffer(index_buffer, DxgiFormat::R16Uint, 0);
    if let Some(ref vs_const) = quad.viewpoint_shader_constant {
        d3d_dev.vs_set_constant_buffer(0, vs_const);
    }

    d3d_dev.vs_set_shader(vsshader.shader);

    if quad.sampler_states[0].is_some() {
        d3d_dev.ps_set_samplers(0, &quad.sampler_states[..2]);
    }

    /* pixel shader */
    d3d_dev.ps_set_constant_buffer(0, ps_const);
    d3d_dev.ps_set_shader_resources(0, &resource_view[..quad.resource_count]);

    for i in 0..DXGI_MAX_RENDER_TARGET {
        let Some(pixel_shader) = quad.d3d_pixel_shader[i] else {
            break;
        };

        let Some(render_view) = select_plane(i) else {
            continue;
        };

        if let Some(rtv) = render_view {
            d3d_dev.om_set_render_targets(rtv);
        }

        d3d_dev.ps_set_shader(pixel_shader);
        d3d_dev.rs_set_viewports(&[quad.crop_viewport[i]]);
        d3d_dev.draw_indexed(quad.generic.index_count, 0, 0);
    }

    Ok(())
}

const SPHERE_RADIUS: f32 = 1.0;
const SPHERE_SLICES: u32 = 128;

fn d3d_quad_setup_buffers(quad: &mut D3dQuad, projection: VideoProjectionMode) -> VlcResult<()> {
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
        VideoProjectionMode::Unsupported(mode) => {
            return Err(VlcError::Unsupported(format!(
                "Projection mode {mode} not handled"
            )));
        }
    }

    quad.vertex_stride = size_of::<D3dVertex>() as u32;
    quad.projection = projection;
    Ok(())
}

fn alloc_quad_vertices<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &mut D3d11Quad,
    projection: VideoProjectionMode,
) -> VlcResult<()> {
    d3d_quad_setup_buffers(&mut quad.generic, projection)?;

    let vb_desc = D3d11BufferDesc {
        usage: D3d11Usage::Dynamic,
        byte_width: (quad.generic.vertex_stride * quad.generic.vertex_count) as usize,
        bind_flags: D3d11BindFlag::VertexBuffer,
        cpu_access_flags: D3d11CpuAccessFlag::Write,
    };

    let vb = match d3d_dev.create_buffer(vb_desc) {
        Ok(buf) => buf,
        Err(err) => {
            quad.vertex_buffer = None;
            quad.index_buffer = None;
            return Err(err);
        }
    };
    quad.vertex_buffer = Some(vb);

    let ib_desc = D3d11BufferDesc {
        usage: D3d11Usage::Dynamic,
        byte_width: size_of::<u16>() * quad.generic.index_count as usize,
        bind_flags: D3d11BindFlag::IndexBuffer,
        cpu_access_flags: D3d11CpuAccessFlag::Write,
    };

    let ib = match d3d_dev.create_buffer(ib_desc) {
        Ok(buf) => buf,
        Err(err) => {
            quad.vertex_buffer = None;
            quad.index_buffer = None;
            return Err(err);
        }
    };
    quad.index_buffer = Some(ib);

    Ok(())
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
    quad: &D3dQuad,
    output: Rect,
    orientation: VideoTransform,
) -> (Vec<D3dVertex>, Vec<u16>) {
    let src_width = quad.i_width as f32;
    let src_height = quad.i_height as f32;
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
            let mid_x = (out_top + out_bottom) / 2.0;
            let mid_y = (out_left + out_right) / 2.0;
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
    let order = orientation_vertex_order(orientation);
    let uvs = [
        [0.0f32, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.0],
    ];

    let vertices: Vec<D3dVertex> = (0..4)
        .map(|i| D3dVertex {
            position: [
                vertices_coords[order[i]][0],
                vertices_coords[order[i]][1],
                0.0,
            ],
            uv: uvs[i],
        })
        .collect();

    let indices = match orientation {
        VideoTransform::HFlip
        | VideoTransform::VFlip
        | VideoTransform::Transpose
        | VideoTransform::AntiTranspose => vec![0, 1, 3, 3, 1, 2],
        _ => vec![3, 1, 0, 2, 1, 3],
    };

    (vertices, indices)
}

fn setup_quad_sphere(quad: &D3dQuad, output: Rect) -> (Vec<D3dVertex>, Vec<u16>) {
    let scale_x = output.width() as f32 / quad.i_width as f32;
    let scale_y = output.height() as f32 / quad.i_height as f32;
    let bands = SPHERE_SLICES as usize;

    let mut vertices = Vec::with_capacity((bands + 1) * (bands + 1));
    for lat in 0..=bands {
        let theta = lat as f32 * std::f32::consts::PI / bands as f32;
        let (sin_theta, cos_theta) = theta.sin_cos();

        for lon in 0..=bands {
            let phi = lon as f32 * 2.0 * std::f32::consts::PI / bands as f32;
            let (sin_phi, cos_phi) = phi.sin_cos();

            vertices.push(D3dVertex {
                position: [
                    SPHERE_RADIUS * (-sin_phi * sin_theta),
                    SPHERE_RADIUS * cos_theta,
                    SPHERE_RADIUS * (cos_phi * sin_theta),
                ],
                uv: [
                    scale_x * lon as f32 / bands as f32,
                    scale_y * lat as f32 / bands as f32,
                ],
            });
        }
    }

    let mut indices = Vec::with_capacity(bands * bands * 6);
    for lat in 0..bands {
        for lon in 0..bands {
            let first = (lat * (bands + 1) + lon) as u16;
            let second = first + (bands as u16) + 1;
            indices.extend_from_slice(&[first, first + 1, second, second, first + 1, second + 1]);
        }
    }

    (vertices, indices)
}

fn setup_quad_cube(quad: &D3dQuad, output: Rect) -> (Vec<D3dVertex>, Vec<u16>) {
    let coord: [f32; 24 * 3] = [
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

    let scale_x = output.width() as f32 / quad.i_width as f32;
    let scale_y = output.height() as f32 / quad.i_height as f32;

    let col = [0.0, scale_x / 3.0, scale_x * 2.0 / 3.0, scale_x];
    let row = [0.0, scale_y / 2.0, scale_y];

    let tex: [f32; 24 * 2] = [
        col[1], row[1], col[1], row[2], col[2], row[1], col[2], row[2], // front
        col[3], row[1], col[3], row[2], col[2], row[1], col[2], row[2], // back
        col[2], row[0], col[2], row[1], col[1], row[0], col[1], row[1], // left
        col[0], row[0], col[0], row[1], col[1], row[0], col[1], row[1], // right
        col[0], row[2], col[0], row[1], col[1], row[2], col[1], row[1], // bottom
        col[2], row[0], col[2], row[1], col[3], row[0], col[3], row[1], // top
    ];

    let vertices = (0..24)
        .map(|v| D3dVertex {
            position: [coord[3 * v], coord[3 * v + 1], coord[3 * v + 2]],
            uv: [tex[2 * v], tex[2 * v + 1]],
        })
        .collect();

    let indices = vec![
        2, 1, 0, 3, 1, 2,
        4, 7, 6, 5, 7, 4,
        8, 11, 10, 9, 11, 8,
        14, 13, 12, 15, 13, 14,
        16, 19, 18, 17, 19, 16,
        22, 21, 20, 23, 21, 22,
    ];

    (vertices, indices)
}

fn d3d_setup_quad_data(
    quad: &D3dQuad,
    output: Rect,
    orientation: VideoTransform,
) -> VlcResult<(Vec<D3dVertex>, Vec<u16>)> {
    match quad.projection {
        VideoProjectionMode::Rectangular => Ok(setup_quad_flat(quad, output, orientation)),
        VideoProjectionMode::Equirectangular => Ok(setup_quad_sphere(quad, output)),
        VideoProjectionMode::CubemapLayoutStandard => Ok(setup_quad_cube(quad, output)),
        VideoProjectionMode::Unsupported(mode) => Err(VlcError::Unsupported(format!(
            "Projection mode {mode} not handled"
        ))),
    }
}

/// Updates vertex and index buffers for the quad's visible crop and orientation
/// (`D3D11_UpdateQuadPosition`).
pub fn d3d11_update_quad_position<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &D3d11Quad,
    orientation: VideoTransform,
) -> VlcResult<()> {
    let vertex_buffer = quad
        .vertex_buffer
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("quad vertexBuffer is null".to_string()))?;
    let index_buffer = quad
        .index_buffer
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("quad indexBuffer is null".to_string()))?;

    let output = Rect {
        left: quad.quad_fmt.i_x_offset as i32,
        right: (quad.quad_fmt.i_x_offset + quad.quad_fmt.i_visible_width) as i32,
        top: quad.quad_fmt.i_y_offset as i32,
        bottom: (quad.quad_fmt.i_y_offset + quad.quad_fmt.i_visible_height) as i32,
    };

    let (vertices, indices) = d3d_setup_quad_data(&quad.generic, output, orientation)?;
    d3d_dev.write_buffer(vertex_buffer, D3d11BufferData::Vertices(vertices))?;
    d3d_dev.write_buffer(index_buffer, D3d11BufferData::Indices(indices))?;
    Ok(())
}

fn shader_update_constants<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &D3d11Quad,
    const_type: u32,
) -> VlcResult<()> {
    match const_type {
        PS_CONST_LUMI_BOUNDS => {
            let res = quad
                .p_pixel_shader_constants
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("missing pixel shader constant buffer".to_string()))?;
            d3d_dev.write_buffer(res, D3d11BufferData::PsConstants(quad.generic.shader_constants))
        }
        VS_CONST_VIEWPOINT => {
            let res = quad
                .viewpoint_shader_constant
                .as_ref()
                .ok_or_else(|| VlcError::InvalidArg("missing viewpoint constant buffer".to_string()))?;
            d3d_dev.write_buffer(res, D3d11BufferData::VsConstants(quad.generic.vertex_constants))
        }
        other => Err(VlcError::InvalidArg(format!(
            "unknown shader constant type {other}"
        ))),
    }
}

/// Updates quad opacity and uploads the pixel shader constant buffer on change
/// (`D3D11_UpdateQuadOpacity`).
pub fn d3d11_update_quad_opacity<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &mut D3d11Quad,
    opacity: f32,
) -> VlcResult<()> {
    let old = quad.generic.shader_constants.opacity;
    if old == opacity {
        return Ok(());
    }
    quad.generic.shader_constants.opacity = opacity;

    if let Err(err) = shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS) {
        quad.generic.shader_constants.opacity = old;
        return Err(err);
    }
    Ok(())
}

/// Updates quad luminance scale and uploads the pixel shader constant buffer on change
/// (`D3D11_UpdateQuadLuminanceScale`).
pub fn d3d11_update_quad_luminance_scale<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &mut D3d11Quad,
    luminance_scale: f32,
) -> VlcResult<()> {
    let old = quad.generic.shader_constants.luminance_scale;
    if old == luminance_scale {
        return Ok(());
    }
    quad.generic.shader_constants.luminance_scale = luminance_scale;

    if let Err(err) = shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS) {
        quad.generic.shader_constants.luminance_scale = old;
        return Err(err);
    }
    Ok(())
}

const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

fn d3d_update_viewpoint(quad: &mut D3dQuad, viewpoint: &VlcViewpoint, f_sar: f32) {
    let f_fovx = viewpoint.fov * std::f32::consts::PI / 180.0;
    if f_fovx > FIELD_OF_VIEW_DEGREES_MAX * std::f32::consts::PI / 180.0 + 0.001
        || f_fovx < -0.001
        || f_sar <= 0.0
    {
        return;
    }

    let f_fovy = 2.0 * ((f_fovx / 2.0).tan() / f_sar).atan();

    let tan_fovx_2 = (f_fovx / 2.0).tan();
    let tan_fovy_2 = (f_fovy / 2.0).tan();
    let z_min = -SPHERE_RADIUS
        / ((tan_fovx_2 * tan_fovx_2 + tan_fovy_2 * tan_fovy_2).sqrt())
            .atan()
            .sin();

    let z_thresh = 90.0f32;
    let z_thresh_rad = z_thresh * std::f32::consts::PI / 180.0;
    let f_z = if f_fovx <= z_thresh_rad {
        0.0
    } else {
        let f = z_min / ((FIELD_OF_VIEW_DEGREES_MAX - z_thresh) * std::f32::consts::PI / 180.0);
        (f * f_fovx - f * z_thresh_rad).max(z_min)
    };

    let zoom = SPHERE_RADIUS * f_z;
    quad.vertex_constants.zoom = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, zoom, 1.0,
    ];

    let z_far = 1000.0f32;
    let z_near = 0.01f32;
    let f = 1.0 / (f_fovy / 2.0).tan();
    quad.vertex_constants.projection = [
        f / f_sar,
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

    let yaw = viewpoint.yaw.to_radians();
    let pitch = viewpoint.pitch.to_radians();
    let roll = viewpoint.roll.to_radians();
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sr, cr) = roll.sin_cos();

    // Rotation matrix matching VLC viewpoint ZYX/Euler convention.
    quad.vertex_constants.view = [
        cy * cr + sy * sp * sr,
        cp * sr,
        -sy * cr + cy * sp * sr,
        0.0,
        -cy * sr + sy * sp * cr,
        cp * cr,
        sy * sr + cy * sp * cr,
        0.0,
        sy * cp,
        -sp,
        cy * cp,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
}

/// Updates the 360/cubemap viewpoint vertex shader constant buffer (`D3D11_UpdateViewpoint`).
pub fn d3d11_update_viewpoint<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    quad: &mut D3d11Quad,
    viewpoint: &VlcViewpoint,
    f_sar: f32,
) -> VlcResult<()> {
    if quad.viewpoint_shader_constant.is_none() {
        return Ok(());
    }

    d3d_update_viewpoint(&mut quad.generic, viewpoint, f_sar);
    shader_update_constants(d3d_dev, quad, VS_CONST_VIEWPOINT)
}

/// Allocates pixel shader constant buffer, optional viewpoint constant buffer,
/// and dynamic vertex/index buffers (`D3D11_AllocateQuad`).
pub fn d3d11_allocate_quad<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    projection: VideoProjectionMode,
    quad: &mut D3d11Quad,
) -> VlcResult<()> {
    let mut constant_desc = D3d11BufferDesc {
        usage: D3d11Usage::Dynamic,
        byte_width: size_of::<PsConstantBuffer>(),
        bind_flags: D3d11BindFlag::ConstantBuffer,
        cpu_access_flags: D3d11CpuAccessFlag::Write,
    };

    match d3d_dev.create_buffer(constant_desc) {
        Ok(buf) => quad.p_pixel_shader_constants = Some(buf),
        Err(err) => {
            quad.reset();
            return Err(err);
        }
    }

    if matches!(
        projection,
        VideoProjectionMode::Equirectangular | VideoProjectionMode::CubemapLayoutStandard
    ) {
        constant_desc.byte_width = size_of::<VsProjectionConst>();
        match d3d_dev.create_buffer(constant_desc) {
            Ok(buf) => quad.viewpoint_shader_constant = Some(buf),
            Err(err) => {
                quad.reset();
                return Err(err);
            }
        }
    }

    if let Err(err) = alloc_quad_vertices(d3d_dev, quad, projection) {
        quad.reset();
        return Err(err);
    }

    Ok(())
}

fn d3d_get_format_luminance(fmt: &VideoFormat) -> f32 {
    match fmt.transfer {
        VideoTransferFunc::SmpteSt2084 => MAX_PQ_BRIGHTNESS,
        VideoTransferFunc::Hlg => MAX_HLG_BRIGHTNESS,
        VideoTransferFunc::Bt470Bg
        | VideoTransferFunc::Bt470M
        | VideoTransferFunc::Bt709
        | VideoTransferFunc::Srgb => DEFAULT_BRIGHTNESS,
        _ => DEFAULT_BRIGHTNESS,
    }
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

fn d3d_setup_quad(fmt: &VideoFormat, quad: &mut D3dQuad, display_format: &DisplayInfo) {
    quad.shader_constants.luminance_scale =
        display_format.luminance_peak as f32 / d3d_get_format_luminance(fmt);
    quad.shader_constants.opacity = 1.0;

    quad.shader_constants.boundary_x = if fmt.i_visible_width == fmt.i_width || fmt.i_width == 0 {
        1.0
    } else {
        (fmt.i_visible_width.saturating_sub(1)) as f32 / fmt.i_width as f32
    };
    quad.shader_constants.boundary_y = if fmt.i_visible_height == fmt.i_height || fmt.i_height == 0 {
        1.0
    } else {
        (fmt.i_visible_height.saturating_sub(1)) as f32 / fmt.i_height as f32
    };

    let rgb_src = dxgi_is_rgb_format(&quad.texture_format);
    let rgb_dst = dxgi_is_rgb_format(&display_format.pixel_format);

    let (itu_black_level, itu_achromacy) =
        if !rgb_src || fmt.color_range == VideoColorRange::Limited {
            match quad.texture_format.bits_per_channel {
                8 => (16.0 / 255.0, 128.0 / 255.0),
                10 => (64.0 / 1023.0, 512.0 / 1023.0),
                12 => (256.0 / 4095.0, 2048.0 / 4095.0),
                _ => (16.0 / 256.0, 128.0 / 256.0),
            }
        } else {
            (0.0f32, 0.0f32)
        };

    let identity: [f32; 12] = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
    ];
    let mut white_point = identity;

    let colorspace: [f32; 12] = if rgb_src == rgb_dst {
        white_point[3] = -itu_black_level;
        white_point[7] = -itu_black_level;
        white_point[11] = -itu_black_level;
        identity
    } else if rgb_src {
        white_point[3] = -itu_black_level;
        white_point[7] = itu_achromacy;
        white_point[11] = itu_achromacy;
        [
            0.299000, 0.587000, 0.114000, 0.0,
            -0.168736, -0.331264, 0.500000, 0.0,
            0.500000, -0.418688, -0.081312, 0.0,
        ]
    } else {
        if fmt.color_range != VideoColorRange::Full {
            white_point[3] = -itu_black_level;
        }
        white_point[7] = -itu_achromacy;
        white_point[11] = -itu_achromacy;

        let (kr, kb) = match fmt.space {
            VideoColorSpace::Bt2020 => (0.2627f32, 0.0593f32),
            VideoColorSpace::Bt601 => (0.2990f32, 0.1140f32),
            VideoColorSpace::Bt709 | VideoColorSpace::Undef => (0.2126f32, 0.0722f32),
        };
        let kg = 1.0 - kr - kb;

        let (y_coeff, uv_coeff, rgb_coeff) = if fmt.color_range == VideoColorRange::Full {
            match quad.texture_format.bits_per_channel {
                12 => (4095.0f32, 4095.0 / 2.0, 4095.0),
                10 => (1023.0f32, 1023.0 / 2.0, 1023.0),
                _ => (255.0f32, 255.0 / 2.0, 255.0),
            }
        } else {
            match quad.texture_format.bits_per_channel {
                12 => (3504.0f32, 1792.0, 4095.0),
                10 => (876.0f32, 448.0, 1023.0),
                _ => (219.0f32, 112.0, 255.0),
            }
        };

        let y_scale = rgb_coeff / y_coeff;
        let uv_scale = rgb_coeff / uv_coeff;
        [
            y_scale,
            0.0,
            uv_scale * (1.0 - kr),
            0.0,
            y_scale,
            -uv_scale * (1.0 - kb) * kb / kg,
            -uv_scale * (1.0 - kr) * kr / kg,
            0.0,
            y_scale,
            uv_scale * (1.0 - kb),
            0.0,
            0.0,
        ]
    };

    let factor = quad.texture_format.resource_factor.max(1) as f32;
    white_point[0] *= factor;
    white_point[5] *= factor;
    white_point[10] *= factor;

    quad.shader_constants.colorspace = mult_mat43(&colorspace, &white_point);
}

/// Configures the quad's shader constants, crop depth bounds, and resource count
/// (`D3D11_SetupQuad`).
pub fn d3d11_setup_quad<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    fmt: &VideoFormat,
    quad: &mut D3d11Quad,
    display_format: &DisplayInfo,
) -> VlcResult<()> {
    d3d_setup_quad(fmt, &mut quad.generic, display_format);
    shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS)?;

    for vp in &mut quad.crop_viewport {
        vp.min_depth = 0.0;
        vp.max_depth = 1.0;
    }
    quad.resource_count = dxgi_resource_count(&quad.generic.texture_format);

    Ok(())
}

/// Initializes a Direct3D 11.4 GPU fence and event handle (`D3D11_InitFence`).
pub fn d3d11_init_fence<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    fence: &mut D3d11GpuFence,
) -> VlcResult<()> {
    match d3d_dev.create_fence(fence.render_fence) {
        Ok((fence_id, ctx4_id, event_id)) => {
            fence.d3d_render_fence = Some(fence_id);
            fence.d3d_context4 = Some(ctx4_id);
            fence.render_finished = Some(event_id);
            Ok(())
        }
        Err(err) => {
            fence.d3d_render_fence = None;
            fence.d3d_context4 = None;
            if let Some(evt) = fence.render_finished.take() {
                d3d_dev.close_fence_event(evt);
            }
            Err(err)
        }
    }
}

/// Releases GPU fence resources (`D3D11_ReleaseFence`).
pub fn d3d11_release_fence<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    fence: &mut D3d11GpuFence,
) {
    if fence.d3d_context4.is_some() {
        fence.d3d_render_fence = None;
        fence.d3d_context4 = None;
        if let Some(evt) = fence.render_finished.take() {
            d3d_dev.close_fence_event(evt);
        }
    }
}

/// Signals and waits on the GPU fence (`D3D11_WaitFence`).
pub fn d3d11_wait_fence<D: D3d11DeviceContext>(
    d3d_dev: &mut D,
    fence: &mut D3d11GpuFence,
) -> VlcResult<()> {
    if let (Some(fence_id), Some(ctx4_id), Some(event_id)) = (
        fence.d3d_render_fence,
        fence.d3d_context4,
        fence.render_finished,
    ) {
        fence.render_fence = if fence.render_fence == u64::MAX {
            0
        } else {
            fence.render_fence + 1
        };

        d3d_dev.signal_and_wait_fence(fence_id, ctx4_id, event_id, fence.render_fence)?;
        return Ok(());
    }

    Err(VlcError::Unsupported(
        "D3D11 GPU fence is not initialized".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocate_setup_update_and_render_quad_workflow() {
        let mut dev = SoftwareD3d11Device::new();
        let mut quad = D3d11Quad::default();
        quad.generic.i_width = 1920;
        quad.generic.i_height = 1080;
        quad.generic.texture_format = D3dFormat {
            name: "NV12".to_string(),
            format_texture: DxgiFormat::Nv12,
            fourcc: VlcFourcc::from_bytes(*b"NV12"),
            bits_per_channel: 8,
            resource_format: [
                DxgiFormat::R8G8B8A8Unorm,
                DxgiFormat::R8G8B8A8Unorm,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
            ],
            ..D3dFormat::default()
        };
        quad.quad_fmt = VideoFormat {
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
            ..VideoFormat::default()
        };

        d3d11_allocate_quad(&mut dev, VideoProjectionMode::Rectangular, &mut quad)
            .expect("allocate rectangular quad");
        assert!(quad.p_pixel_shader_constants.is_some());
        assert!(quad.viewpoint_shader_constant.is_none());
        assert_eq!(quad.generic.vertex_count, 4);
        assert_eq!(quad.generic.index_count, 6);

        let display = DisplayInfo::default();
        d3d11_setup_quad(&mut dev, &quad.quad_fmt.clone(), &mut quad, &display)
            .expect("setup quad");
        assert_eq!(quad.resource_count, 2);
        assert_eq!(quad.crop_viewport[0].min_depth, 0.0);
        assert_eq!(quad.crop_viewport[1].max_depth, 1.0);

        d3d11_update_quad_position(&mut dev, &quad, VideoTransform::Identity)
            .expect("update quad position");
        let vb_id = quad.vertex_buffer.as_ref().unwrap().id;
        assert!(matches!(
            dev.buffer_data(vb_id),
            Some(D3d11BufferData::Vertices(v)) if v.len() == 4
        ));

        quad.d3d_pixel_shader = [
            Some(D3d11PixelShader { id: 10 }),
            Some(D3d11PixelShader { id: 11 }),
        ];
        quad.sampler_states[0] = Some(D3d11SamplerState { id: 20 });
        quad.update_viewport(
            &VoutDisplayPlace {
                x: 10,
                y: 20,
                width: 1280,
                height: 720,
            },
            &display.pixel_format,
        )
        .expect("update viewport");
        assert_eq!(quad.crop_viewport[1].width, 640.0);
        assert_eq!(quad.crop_viewport[1].height, 360.0);

        let vsshader = D3d11VertexShader {
            shader: D3d11VertexShaderHandle { id: 1 },
            layout: D3d11InputLayout { id: 2 },
        };
        let srvs = [
            Some(D3d11ShaderResourceView { id: 100 }),
            Some(D3d11ShaderResourceView { id: 101 }),
            None,
            None,
        ];

        d3d11_render_quad(&mut dev, &quad, &vsshader, &srvs, |plane| {
            Some(Some(D3d11RenderTargetView { id: 200 + plane as u64 }))
        })
        .expect("render quad");

        assert_eq!(dev.draw_calls.len(), 2);
        assert_eq!(dev.draw_calls[0].index_count, 6);
        assert_eq!(dev.draw_calls[1].viewport.width, 640.0);

        quad.reset();
        assert!(quad.vertex_buffer.is_none());
        assert!(quad.p_pixel_shader_constants.is_none());
    }

    #[test]
    fn opacity_and_luminance_scale_rollback_on_map_failure() {
        let mut dev = SoftwareD3d11Device::new();
        let mut quad = D3d11Quad::default();
        d3d11_allocate_quad(&mut dev, VideoProjectionMode::Equirectangular, &mut quad)
            .expect("allocate equirectangular quad");
        assert!(quad.viewpoint_shader_constant.is_some());

        d3d11_update_quad_opacity(&mut dev, &mut quad, 0.5).expect("update opacity");
        assert_eq!(quad.generic.shader_constants.opacity, 0.5);

        dev.fail_next_map = true;
        assert!(d3d11_update_quad_opacity(&mut dev, &mut quad, 0.25).is_err());
        assert_eq!(quad.generic.shader_constants.opacity, 0.5);

        dev.fail_next_map = true;
        assert!(d3d11_update_quad_luminance_scale(&mut dev, &mut quad, 2.5).is_err());
        assert_eq!(quad.generic.shader_constants.luminance_scale, 1.0);
    }

    #[test]
    fn viewport_yuv_planar_and_yuva_fallthrough() {
        let mut quad = D3d11Quad::default();
        quad.generic.texture_format = D3dFormat {
            format_texture: DxgiFormat::Unknown,
            fourcc: VLC_CODEC_YUVA,
            ..D3dFormat::default()
        };
        let place = VoutDisplayPlace {
            x: 100,
            y: 50,
            width: 800,
            height: 600,
        };

        let rgba_display = DisplayInfo::default().pixel_format;
        quad.update_viewport(&place, &rgba_display).unwrap();
        assert_eq!(quad.crop_viewport[1].width, 800.0);
        assert_eq!(quad.crop_viewport[1].height, 600.0);

        let nv12_display = D3dFormat {
            format_texture: DxgiFormat::Nv12,
            ..D3dFormat::default()
        };
        quad.update_viewport(&place, &nv12_display).unwrap();
        assert_eq!(quad.crop_viewport[1].width, 400.0);
        assert_eq!(quad.crop_viewport[1].height, 300.0);
    }

    #[test]
    fn fence_lifecycle_and_u64_max_wraparound() {
        let mut dev = SoftwareD3d11Device::new();
        let mut fence = D3d11GpuFence::default();

        assert!(d3d11_wait_fence(&mut dev, &mut fence).is_err());
        d3d11_init_fence(&mut dev, &mut fence).expect("init fence");

        d3d11_wait_fence(&mut dev, &mut fence).expect("first wait");
        assert_eq!(fence.render_fence, 1);
        assert_eq!(dev.last_signaled_fence, Some(1));

        fence.render_fence = u64::MAX;
        d3d11_wait_fence(&mut dev, &mut fence).expect("wraparound wait");
        assert_eq!(fence.render_fence, 0);

        d3d11_release_fence(&mut dev, &mut fence);
        assert!(fence.d3d_context4.is_none());
        assert!(fence.render_finished.is_none());
    }
}
