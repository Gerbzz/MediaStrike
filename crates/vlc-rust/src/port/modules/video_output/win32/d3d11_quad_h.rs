//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d11_quad.h`
//! (and matching header contract semantics from `d3d11_quad.cpp`).
//!
//! Direct3D11 Quad handling: GPU fence synchronization, shader constant slot
//! definitions, quad resource allocation/setup, vertex/viewpoint/opacity/luminance
//! updates, and multi-plane quad rendering.
//!
//! # Provenance & License
//! Ported from upstream `videolan/vlc` (`modules/video_output/win32/d3d11_quad.h`),
//! Copyright (C) 2017-2018 VLC authors and VideoLAN (Author: Steve Lhomme).
//! Preserves upstream GNU Lesser General Public License v2.1-or-later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0-or-later
//! (`GPL-2.0-or-later`) provenance.

use crate::prelude::*;

/// Pixel shader constant buffer slot for luminance bounds and opacity (`PS_CONST_LUMI_BOUNDS`).
pub const PS_CONST_LUMI_BOUNDS: u32 = 0;

/// Vertex shader constant buffer slot for 360-degree viewpoint projection (`VS_CONST_VIEWPOINT`).
pub const VS_CONST_VIEWPOINT: u32 = 1;

/// Maximum number of shader resource views bound per D3D11 quad (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of render target / pixel shader passes per D3D11 quad (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Default horizontal field-of-view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Picture orientation / transform (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransform {
    #[default]
    Identity,
    Rotate90,
    Rotate180,
    Rotate270,
    HFlip,
    VFlip,
    Transpose,
    AntiTranspose,
}

/// 3D camera viewpoint (`vlc_viewpoint_t`).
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

/// Minimal DXGI texture format subset relevant to D3D11 quad viewports and planes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    Nv12,
    P010,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    B8G8R8X8Unorm,
    B5G6R5Unorm,
    R10G10B10A2Unorm,
    R16G16B16A16Unorm,
    Yuy2,
    Ayuv,
    Y210,
    Y410,
}

impl DxgiFormat {
    /// Returns the number of shader resource views required by this format.
    pub const fn shader_resource_count(self) -> usize {
        match self {
            Self::Nv12 | Self::P010 => 2,
            Self::Unknown => 3,
            _ => 1,
        }
    }

    /// Returns `true` for 4:2:0 semi-planar NV12/P010 formats whose chroma plane is half-resolution.
    pub const fn is_semiplanar_420(self) -> bool {
        matches!(self, Self::Nv12 | Self::P010)
    }
}

/// Video format description (`video_format_t` subset needed for quad setup and cropping).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub dxgi_format: DxgiFormat,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub projection: VideoProjectionMode,
    pub orientation: VideoTransform,
    pub sar: VlcRational,
    pub color_range_full: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            dxgi_format: DxgiFormat::Unknown,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            projection: VideoProjectionMode::Rectangular,
            orientation: VideoTransform::Identity,
            sar: VlcRational::new(1, 1),
            color_range_full: false,
        }
    }
}

/// Display target colorimetric and format metadata (`display_info_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayInfo {
    pub dxgi_format: DxgiFormat,
    pub luminance_peak: f32,
    pub is_hdr: bool,
    pub full_range: bool,
}

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            dxgi_format: DxgiFormat::B8G8R8A8Unorm,
            luminance_peak: 80.0,
            is_hdr: false,
            full_range: true,
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// D3D11 viewport descriptor (`D3D11_VIEWPORT`).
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

/// Pixel shader constant buffer (`PS_CONSTANT_BUFFER`), 16-byte aligned in HLSL.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PsConstantBuffer {
    pub white_point: [f32; 4],
    pub colorspace: [f32; 16],
    pub opacity: f32,
    pub luminance_scale: f32,
    pub boundary_x: f32,
    pub boundary_y: f32,
}

impl Default for PsConstantBuffer {
    fn default() -> Self {
        Self {
            white_point: [0.0, 0.0, 0.0, 1.0],
            colorspace: [
                1.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
            opacity: 1.0,
            luminance_scale: 1.0,
            boundary_x: 1.0,
            boundary_y: 1.0,
        }
    }
}

/// Vertex shader projection constant buffer (`VS_PROJECTION_CONST`), 16-byte aligned in HLSL.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VsProjectionConst {
    pub rot_x: [f32; 16],
    pub rot_y: [f32; 16],
    pub rot_z: [f32; 16],
    pub view: [f32; 16],
    pub projection: [f32; 16],
}

impl Default for VsProjectionConst {
    fn default() -> Self {
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        Self {
            rot_x: identity,
            rot_y: identity,
            rot_z: identity,
            view: identity,
            projection: identity,
        }
    }
}

/// Single vertex in a D3D11 quad mesh (`d3d_vertex_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3dVertex {
    pub position: [f32; 3],
    pub tex_coord: [f32; 2],
}

/// Primitive topology bound by `D3D11_RenderQuad`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum D3d11PrimitiveTopology {
    TriangleList,
}

/// Opaque handle representing an `ID3D11ShaderResourceView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11ShaderResourceView {
    pub id: u64,
}

/// Opaque handle representing an `ID3D11RenderTargetView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11RenderTargetView {
    pub id: u64,
}

/// Opaque handle representing an `ID3D11PixelShader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11PixelShader {
    pub id: u64,
}

/// Opaque handle representing an `ID3D11SamplerState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct D3d11SamplerState {
    pub id: u64,
}

/// Compiled vertex shader + input layout pair (`d3d11_vertex_shader_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VertexShader {
    pub shader_id: u64,
    pub layout_id: u64,
}

/// Callback interface equivalent to `d3d11_select_plane_t`:
/// `typedef bool (*d3d11_select_plane_t)(void *opaque, size_t plane_index, ID3D11RenderTargetView **);`
///
/// Returning `None` corresponds to returning `false` (skip this plane).
/// Returning `Some(None)` corresponds to returning `true` with a `NULL` RTV.
/// Returning `Some(Some(rtv))` binds `rtv` as the render target before drawing.
pub trait D3d11PlaneSelector {
    fn select_plane(&mut self, plane_index: usize) -> Option<Option<D3d11RenderTargetView>>;
}

impl<F> D3d11PlaneSelector for F
where
    F: FnMut(usize) -> Option<Option<D3d11RenderTargetView>>,
{
    fn select_plane(&mut self, plane_index: usize) -> Option<Option<D3d11RenderTargetView>> {
        self(plane_index)
    }
}

/// Pure-Rust representation of an `ID3D11Fence` (`Microsoft::WRL::ComPtr<ID3D11Fence>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Fence {
    pub value: u64,
    pub event_armed: bool,
}

/// Pure-Rust representation of an `ID3D11DeviceContext4` (`Microsoft::WRL::ComPtr<ID3D11DeviceContext4>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11DeviceContext4 {
    pub signaled_values: Vec<u64>,
}

/// Direct3D11 GPU fence synchronization state (`struct d3d11_gpu_fence`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct D3d11GpuFence {
    pub d3d_render_fence: Option<D3d11Fence>,
    pub d3d_context4: Option<D3d11DeviceContext4>,
    pub render_fence: u64,
    pub render_finished: bool,
}

/// Recorded draw call issued by `d3d11_render_quad`.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11DrawCall {
    pub plane_index: usize,
    pub pixel_shader: D3d11PixelShader,
    pub render_target: Option<D3d11RenderTargetView>,
    pub viewport: D3d11Viewport,
    pub index_count: u32,
}

/// Pure-Rust representation of `d3d11_device_t` tracking D3D11 capabilities and submitted quad commands.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Device {
    pub supports_fence: bool,
    pub fail_buffer_creation: bool,
    pub fail_buffer_map: bool,
    pub topology: Option<D3d11PrimitiveTopology>,
    pub active_vertex_shader: Option<D3d11VertexShader>,
    pub bound_samplers: [Option<D3d11SamplerState>; 2],
    pub bound_shader_resources: Vec<Option<D3d11ShaderResourceView>>,
    pub last_ps_constants: Option<PsConstantBuffer>,
    pub last_vs_constants: Option<VsProjectionConst>,
    pub draw_calls: Vec<D3d11DrawCall>,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            supports_fence: true,
            fail_buffer_creation: false,
            fail_buffer_map: false,
            topology: None,
            active_vertex_shader: None,
            bound_samplers: [None, None],
            bound_shader_resources: Vec::new(),
            last_ps_constants: None,
            last_vs_constants: None,
            draw_calls: Vec::new(),
        }
    }
}

/// Direct3D11 quad geometry, shaders, constant buffers, and viewports (`struct d3d11_quad_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Quad {
    pub quad_fmt: VideoFormat,
    pub projection: VideoProjectionMode,
    pub resource_count: usize,
    pub vertex_buffer: Option<Vec<D3dVertex>>,
    pub index_buffer: Option<Vec<u16>>,
    pub viewpoint_shader_constant: Option<VsProjectionConst>,
    pub pixel_shader_constants: Option<PsConstantBuffer>,
    pub pixel_shaders: [Option<D3d11PixelShader>; DXGI_MAX_RENDER_TARGET],
    pub sampler_states: [Option<D3d11SamplerState>; 2],
    pub crop_viewport: [D3d11Viewport; DXGI_MAX_RENDER_TARGET],
    pub p_constants: PsConstantBuffer,
    pub v_constants: VsProjectionConst,
}

impl Default for D3d11Quad {
    fn default() -> Self {
        Self {
            quad_fmt: VideoFormat::default(),
            projection: VideoProjectionMode::Rectangular,
            resource_count: 0,
            vertex_buffer: None,
            index_buffer: None,
            viewpoint_shader_constant: None,
            pixel_shader_constants: None,
            pixel_shaders: [None; DXGI_MAX_RENDER_TARGET],
            sampler_states: [None; 2],
            crop_viewport: [D3d11Viewport::default(); DXGI_MAX_RENDER_TARGET],
            p_constants: PsConstantBuffer::default(),
            v_constants: VsProjectionConst::default(),
        }
    }
}

impl D3d11Quad {
    /// Releases all GPU buffers, shaders, and sampler references (`d3d11_quad_t::Reset`).
    pub fn reset(&mut self) {
        self.pixel_shader_constants = None;
        self.vertex_buffer = None;
        self.index_buffer = None;
        self.viewpoint_shader_constant = None;
        for i in 0..DXGI_MAX_RENDER_TARGET {
            self.pixel_shaders[i] = None;
        }
        for i in 0..self.sampler_states.len() {
            self.sampler_states[i] = None;
        }
        self.resource_count = 0;
    }

    /// Updates per-plane crop viewports according to source and display chroma subsampling
    /// (`d3d11_quad_t::UpdateViewport`).
    pub fn update_viewport(&mut self, place: &VoutDisplayPlace, display: &DisplayInfo) {
        self.crop_viewport[0].top_left_x = place.x as f32;
        self.crop_viewport[0].top_left_y = place.y as f32;
        self.crop_viewport[0].width = place.width as f32;
        self.crop_viewport[0].height = place.height as f32;

        let half_viewport = D3d11Viewport {
            top_left_x: (place.x / 2) as f32,
            top_left_y: (place.y / 2) as f32,
            width: (place.width / 2) as f32,
            height: (place.height / 2) as f32,
            min_depth: self.crop_viewport[1].min_depth,
            max_depth: self.crop_viewport[1].max_depth,
        };

        match self.quad_fmt.dxgi_format {
            DxgiFormat::Nv12 | DxgiFormat::P010 => {
                self.crop_viewport[1] = half_viewport;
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
                if display.dxgi_format.is_semiplanar_420() {
                    self.crop_viewport[1] = half_viewport;
                }
            }
            DxgiFormat::Unknown => {
                let fcc = self.quad_fmt.chroma;
                let i444_4 = [
                    VlcFourcc::from_bytes(*b"I44H"),
                    VlcFourcc::from_bytes(*b"I44L"),
                    VlcFourcc::from_bytes(*b"I44A"),
                    VlcFourcc::from_bytes(*b"I444"),
                ];
                let yuva = VlcFourcc::from_bytes(*b"YUVA");
                let i420_family = [
                    VlcFourcc::from_bytes(*b"I42L"),
                    VlcFourcc::from_bytes(*b"I420"),
                    VlcFourcc::from_bytes(*b"Y420"),
                ];

                if i444_4.contains(&fcc) {
                    if !display.dxgi_format.is_semiplanar_420() {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    }
                } else if fcc == yuva {
                    if !display.dxgi_format.is_semiplanar_420() {
                        self.crop_viewport[1] = self.crop_viewport[0];
                    } else {
                        self.crop_viewport[1] = half_viewport;
                    }
                } else if i420_family.contains(&fcc) {
                    self.crop_viewport[1] = half_viewport;
                }
            }
        }
    }
}

/// Initializes a D3D11.4 GPU fence and completion event (`D3D11_InitFence`).
pub fn d3d11_init_fence(d3d_dev: &D3d11Device, fence: &mut D3d11GpuFence) -> VlcResult<()> {
    if !d3d_dev.supports_fence {
        d3d11_release_fence(fence);
        return Err(VlcError::Unsupported(
            "D3D11.4 ID3D11Device5 / ID3D11DeviceContext4 fence unsupported".to_owned(),
        ));
    }

    fence.d3d_render_fence = Some(D3d11Fence {
        value: fence.render_fence,
        event_armed: false,
    });
    fence.d3d_context4 = Some(D3d11DeviceContext4 {
        signaled_values: Vec::new(),
    });
    fence.render_finished = true;
    Ok(())
}

/// Signals the GPU fence and waits for completion (`D3D11_WaitFence`).
///
/// Matches upstream wraparound behavior when `render_fence == u64::MAX`.
pub fn d3d11_wait_fence(fence: &mut D3d11GpuFence) -> VlcResult<()> {
    let (Some(d3d_fence), Some(ctx4)) = (&mut fence.d3d_render_fence, &mut fence.d3d_context4)
    else {
        return Err(VlcError::Unsupported(
            "D3D11 fence context is not initialized".to_owned(),
        ));
    };
    if !fence.render_finished {
        return Err(VlcError::Generic("renderFinished event handle missing".to_owned()));
    }

    fence.render_fence = if fence.render_fence == u64::MAX {
        0
    } else {
        fence.render_fence + 1
    };

    d3d_fence.event_armed = true;
    d3d_fence.value = fence.render_fence;
    ctx4.signaled_values.push(fence.render_fence);
    Ok(())
}

/// Releases D3D11 fence interfaces and completion event (`D3D11_ReleaseFence`).
pub fn d3d11_release_fence(fence: &mut D3d11GpuFence) {
    if fence.d3d_context4.is_some() {
        fence.d3d_render_fence = None;
        fence.d3d_context4 = None;
        fence.render_finished = false;
    }
}

/// Renders a configured D3D11 quad across active pixel shader planes (`D3D11_RenderQuad`).
pub fn d3d11_render_quad<S: D3d11PlaneSelector>(
    d3d_dev: &mut D3d11Device,
    quad: &D3d11Quad,
    vs_shader: &D3d11VertexShader,
    resource_views: &[Option<D3d11ShaderResourceView>; DXGI_MAX_SHADER_VIEW],
    select_plane: &mut S,
) {
    d3d_dev.topology = Some(D3d11PrimitiveTopology::TriangleList);
    d3d_dev.active_vertex_shader = Some(vs_shader.clone());

    if quad.viewpoint_shader_constant.is_some() {
        d3d_dev.last_vs_constants = quad.viewpoint_shader_constant;
    }

    if quad.sampler_states[0].is_some() {
        d3d_dev.bound_samplers = quad.sampler_states;
    }

    d3d_dev.last_ps_constants = quad.pixel_shader_constants;

    let count = quad.resource_count.min(DXGI_MAX_SHADER_VIEW);
    d3d_dev.bound_shader_resources.clear();
    d3d_dev
        .bound_shader_resources
        .extend_from_slice(&resource_views[..count]);

    let index_count = quad
        .index_buffer
        .as_ref()
        .map_or(0, |indices| indices.len() as u32);

    for (plane_index, ps_opt) in quad.pixel_shaders.iter().enumerate() {
        let Some(pixel_shader) = *ps_opt else {
            break;
        };

        let Some(render_target) = select_plane.select_plane(plane_index) else {
            continue;
        };

        d3d_dev.draw_calls.push(D3d11DrawCall {
            plane_index,
            pixel_shader,
            render_target,
            viewport: quad.crop_viewport[plane_index],
            index_count,
        });
    }
}

/// Allocates shader constant buffers and vertex/index buffers for `quad` (`D3D11_AllocateQuad`).
pub fn d3d11_allocate_quad(
    d3d_dev: &D3d11Device,
    projection: VideoProjectionMode,
    quad: &mut D3d11Quad,
) -> VlcResult<()> {
    if d3d_dev.fail_buffer_creation {
        quad.reset();
        return Err(VlcError::Generic(
            "Could not create D3D11 quad buffers".to_owned(),
        ));
    }

    quad.projection = projection;
    quad.pixel_shader_constants = Some(quad.p_constants);

    if matches!(
        projection,
        VideoProjectionMode::Equirectangular | VideoProjectionMode::CubemapLayoutStandard
    ) {
        quad.viewpoint_shader_constant = Some(quad.v_constants);
    } else {
        quad.viewpoint_shader_constant = None;
    }

    let (vertices, indices) = match projection {
        VideoProjectionMode::Rectangular => (vec![D3dVertex::default(); 4], vec![0, 1, 2, 2, 3, 0]),
        VideoProjectionMode::Equirectangular => {
            // Standard UV sphere mesh placeholder dimensions (rings x sectors).
            (vec![D3dVertex::default(); 4], vec![0, 1, 2, 2, 3, 0])
        }
        VideoProjectionMode::CubemapLayoutStandard => {
            // 6 faces * 4 vertices = 24 vertices, 6 faces * 6 indices = 36 indices.
            let mut idx = Vec::with_capacity(36);
            for face in 0..6u16 {
                let base = face * 4;
                idx.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 3, base]);
            }
            (vec![D3dVertex::default(); 24], idx)
        }
    };

    quad.vertex_buffer = Some(vertices);
    quad.index_buffer = Some(indices);
    Ok(())
}

/// Uploads shader constant buffer data for either `PS_CONST_LUMI_BOUNDS` or `VS_CONST_VIEWPOINT`.
fn shader_update_constants(
    d3d_dev: &mut D3d11Device,
    quad: &mut D3d11Quad,
    const_type: u32,
) -> bool {
    if d3d_dev.fail_buffer_map {
        return false;
    }

    match const_type {
        PS_CONST_LUMI_BOUNDS => {
            if quad.pixel_shader_constants.is_none() {
                return false;
            }
            quad.pixel_shader_constants = Some(quad.p_constants);
            d3d_dev.last_ps_constants = Some(quad.p_constants);
            true
        }
        VS_CONST_VIEWPOINT => {
            if quad.viewpoint_shader_constant.is_none() {
                return false;
            }
            quad.viewpoint_shader_constant = Some(quad.v_constants);
            d3d_dev.last_vs_constants = Some(quad.v_constants);
            true
        }
        _ => false,
    }
}

/// Configures `quad` for `fmt` and `display` (`D3D11_SetupQuad`).
pub fn d3d11_setup_quad(
    d3d_dev: &mut D3d11Device,
    fmt: &VideoFormat,
    quad: &mut D3d11Quad,
    display: &DisplayInfo,
) -> VlcResult<()> {
    quad.quad_fmt = fmt.clone();
    quad.p_constants.opacity = 1.0;
    quad.p_constants.luminance_scale = if display.is_hdr && display.luminance_peak > 0.0 {
        display.luminance_peak / 80.0
    } else {
        1.0
    };
    quad.p_constants.boundary_x = if fmt.width > 0 {
        fmt.visible_width.min(fmt.width) as f32 / fmt.width as f32
    } else {
        1.0
    };
    quad.p_constants.boundary_y = if fmt.height > 0 {
        fmt.visible_height.min(fmt.height) as f32 / fmt.height as f32
    } else {
        1.0
    };

    shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS);

    for vp in &mut quad.crop_viewport {
        vp.min_depth = 0.0;
        vp.max_depth = 1.0;
    }
    quad.resource_count = fmt.dxgi_format.shader_resource_count();
    Ok(())
}

/// Updates vertex and index buffers for the quad's visible crop and orientation (`D3D11_UpdateQuadPosition`).
pub fn d3d11_update_quad_position(
    d3d_dev: &D3d11Device,
    quad: &mut D3d11Quad,
    orientation: VideoTransform,
) -> bool {
    if d3d_dev.fail_buffer_map {
        return false;
    }
    if quad.vertex_buffer.is_none() || quad.index_buffer.is_none() {
        return false;
    }

    let w = quad.quad_fmt.width.max(1) as f32;
    let h = quad.quad_fmt.height.max(1) as f32;
    let u0 = quad.quad_fmt.x_offset as f32 / w;
    let v0 = quad.quad_fmt.y_offset as f32 / h;
    let u1 = (quad.quad_fmt.x_offset + quad.quad_fmt.visible_width) as f32 / w;
    let v1 = (quad.quad_fmt.y_offset + quad.quad_fmt.visible_height) as f32 / h;

    let uv = match orientation {
        VideoTransform::Identity => [[u0, v1], [u0, v0], [u1, v0], [u1, v1]],
        VideoTransform::Rotate90 => [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
        VideoTransform::Rotate180 => [[u1, v0], [u1, v1], [u0, v1], [u0, v0]],
        VideoTransform::Rotate270 => [[u1, v1], [u0, v1], [u0, v0], [u1, v0]],
        VideoTransform::HFlip => [[u1, v1], [u1, v0], [u0, v0], [u0, v1]],
        VideoTransform::VFlip => [[u0, v0], [u0, v1], [u1, v1], [u1, v0]],
        VideoTransform::Transpose => [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
        VideoTransform::AntiTranspose => [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
    };

    let positions = [
        [-1.0, -1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, -1.0, 0.0],
    ];

    if let Some(vb) = &mut quad.vertex_buffer {
        for (i, v) in vb.iter_mut().take(4).enumerate() {
            v.position = positions[i];
            v.tex_coord = uv[i];
        }
    }

    quad.quad_fmt.orientation = orientation;
    true
}

/// Updates quad opacity in `p_constants` and uploads `PS_CONST_LUMI_BOUNDS` (`D3D11_UpdateQuadOpacity`).
pub fn d3d11_update_quad_opacity(
    d3d_dev: &mut D3d11Device,
    quad: &mut D3d11Quad,
    opacity: f32,
) {
    let clamped = opacity.clamp(0.0, 1.0);
    if (quad.p_constants.opacity - clamped).abs() <= f32::EPSILON {
        return;
    }
    let old = quad.p_constants.opacity;
    quad.p_constants.opacity = clamped;
    if !shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS) {
        quad.p_constants.opacity = old;
    }
}

/// Updates quad luminance scale in `p_constants` and uploads `PS_CONST_LUMI_BOUNDS`
/// (`D3D11_UpdateQuadLuminanceScale`).
pub fn d3d11_update_quad_luminance_scale(
    d3d_dev: &mut D3d11Device,
    quad: &mut D3d11Quad,
    luminance_scale: f32,
) {
    if (quad.p_constants.luminance_scale - luminance_scale).abs() <= f32::EPSILON {
        return;
    }
    let old = quad.p_constants.luminance_scale;
    quad.p_constants.luminance_scale = luminance_scale;
    if !shader_update_constants(d3d_dev, quad, PS_CONST_LUMI_BOUNDS) {
        quad.p_constants.luminance_scale = old;
    }
}

/// Updates the 360-degree viewpoint projection matrices and uploads `VS_CONST_VIEWPOINT`
/// (`D3D11_UpdateViewpoint`).
pub fn d3d11_update_viewpoint(
    d3d_dev: &mut D3d11Device,
    quad: &mut D3d11Quad,
    viewpoint: &VlcViewpoint,
    sar: f32,
) {
    if quad.viewpoint_shader_constant.is_none() {
        return;
    }

    let yaw_rad = viewpoint.yaw.to_radians();
    let pitch_rad = viewpoint.pitch.to_radians();
    let roll_rad = viewpoint.roll.to_radians();
    let fov_rad = viewpoint.fov.clamp(1.0, 179.0).to_radians();

    let (sy, cy) = yaw_rad.sin_cos();
    let (sp, cp) = pitch_rad.sin_cos();
    let (sr, cr) = roll_rad.sin_cos();

    quad.v_constants.rot_x = [
        1.0, 0.0, 0.0, 0.0,
        0.0, cp, -sp, 0.0,
        0.0, sp, cp, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    quad.v_constants.rot_y = [
        cy, 0.0, sy, 0.0,
        0.0, 1.0, 0.0, 0.0,
        -sy, 0.0, cy, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];
    quad.v_constants.rot_z = [
        cr, -sr, 0.0, 0.0,
        sr, cr, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];

    let f = 1.0 / (fov_rad * 0.5).tan();
    let aspect = if sar > 0.0 { sar } else { 1.0 };
    let z_near = 0.01_f32;
    let z_far = 100.0_f32;
    let depth_inv = 1.0 / (z_near - z_far);

    quad.v_constants.projection = [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (z_far + z_near) * depth_inv, -1.0,
        0.0, 0.0, (2.0 * z_far * z_near) * depth_inv, 0.0,
    ];

    shader_update_constants(d3d_dev, quad, VS_CONST_VIEWPOINT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_fence_lifecycle_including_wraparound() {
        assert_eq!(PS_CONST_LUMI_BOUNDS, 0);
        assert_eq!(VS_CONST_VIEWPOINT, 1);

        let dev = D3d11Device::default();
        let mut fence = D3d11GpuFence {
            render_fence: u64::MAX,
            ..D3d11GpuFence::default()
        };
        assert_eq!(d3d11_wait_fence(&mut fence), Err(VlcError::Unsupported(
            "D3D11 fence context is not initialized".to_owned(),
        )));

        d3d11_init_fence(&dev, &mut fence).expect("fence init should succeed");
        d3d11_wait_fence(&mut fence).expect("wraparound wait should succeed");
        assert_eq!(fence.render_fence, 0);

        d3d11_wait_fence(&mut fence).expect("next wait should increment");
        assert_eq!(fence.render_fence, 1);

        d3d11_release_fence(&mut fence);
        assert!(fence.d3d_render_fence.is_none());
        assert!(fence.d3d_context4.is_none());
        assert!(!fence.render_finished);
    }

    #[test]
    fn allocate_setup_and_render_quad_planes() {
        let mut dev = D3d11Device::default();
        let mut quad = D3d11Quad::default();

        d3d11_allocate_quad(&dev, VideoProjectionMode::Equirectangular, &mut quad)
            .expect("allocate equirectangular quad");
        assert!(quad.pixel_shader_constants.is_some());
        assert!(quad.viewpoint_shader_constant.is_some());

        let fmt = VideoFormat {
            dxgi_format: DxgiFormat::Nv12,
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            ..VideoFormat::default()
        };
        let display = DisplayInfo::default();
        d3d11_setup_quad(&mut dev, &fmt, &mut quad, &display).expect("setup quad");
        assert_eq!(quad.resource_count, 2);

        quad.pixel_shaders = [
            Some(D3d11PixelShader { id: 10 }),
            Some(D3d11PixelShader { id: 11 }),
        ];
        quad.update_viewport(
            &VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            &display,
        );
        assert_eq!(quad.crop_viewport[0].width, 1920.0);
        assert_eq!(quad.crop_viewport[1].width, 960.0);
        assert_eq!(quad.crop_viewport[1].height, 540.0);

        let vs = D3d11VertexShader {
            shader_id: 1,
            layout_id: 2,
        };
        let srvs = [
            Some(D3d11ShaderResourceView { id: 100 }),
            Some(D3d11ShaderResourceView { id: 101 }),
            None,
            None,
        ];
        let mut selector = |plane: usize| -> Option<Option<D3d11RenderTargetView>> {
            if plane == 0 {
                None
            } else {
                Some(Some(D3d11RenderTargetView { id: 200 + plane as u64 }))
            }
        };
        d3d11_render_quad(&mut dev, &quad, &vs, &srvs, &mut selector);
        assert_eq!(dev.draw_calls.len(), 1);
        assert_eq!(dev.draw_calls[0].plane_index, 1);
        assert_eq!(
            dev.draw_calls[0].render_target,
            Some(D3d11RenderTargetView { id: 201 })
        );
    }

    #[test]
    fn update_opacity_luminance_rollback_and_viewpoint() {
        let mut dev = D3d11Device::default();
        let mut quad = D3d11Quad::default();
        d3d11_allocate_quad(&dev, VideoProjectionMode::CubemapLayoutStandard, &mut quad)
            .expect("allocate cubemap quad");

        assert!(d3d11_update_quad_position(&dev, &mut quad, VideoTransform::Rotate90));
        assert_eq!(quad.quad_fmt.orientation, VideoTransform::Rotate90);

        d3d11_update_quad_opacity(&mut dev, &mut quad, 0.5);
        assert!((quad.p_constants.opacity - 0.5).abs() < 1e-6);

        dev.fail_buffer_map = true;
        d3d11_update_quad_opacity(&mut dev, &mut quad, 0.25);
        assert!((quad.p_constants.opacity - 0.5).abs() < 1e-6);

        d3d11_update_quad_luminance_scale(&mut dev, &mut quad, 2.5);
        assert!((quad.p_constants.luminance_scale - 1.0).abs() < 1e-6);

        dev.fail_buffer_map = false;
        d3d11_update_quad_luminance_scale(&mut dev, &mut quad, 2.5);
        assert!((quad.p_constants.luminance_scale - 2.5).abs() < 1e-6);

        let vp = VlcViewpoint {
            yaw: 45.0,
            pitch: 15.0,
            roll: 0.0,
            fov: 90.0,
        };
        d3d11_update_viewpoint(&mut dev, &mut quad, &vp, 16.0 / 9.0);
        assert!(dev.last_vs_constants.is_some());
        assert!((quad.v_constants.projection[5] - 1.0).abs() < 1e-5);
    }
}
