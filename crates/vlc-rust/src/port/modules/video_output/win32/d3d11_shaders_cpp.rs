//! Direct3D11 Shaders.
//!
//! Pure-Rust port of `videolan/vlc` source `modules/video_output/win32/d3d11_shaders.cpp`
//! (and matching declarations from `modules/video_output/win32/d3d11_shaders.h`).
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2017 VLC authors and VideoLAN
//! Original author: Steve Lhomme <robux4@gmail.com>

use crate::prelude::*;

/// Maximum number of shader resource views per DXGI texture set (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of simultaneous render targets (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// `D3D11_FLOAT32_MAX` sentinel used for sampler `max_lod`.
pub const D3D11_FLOAT32_MAX: f32 = 3.402823466e+38_f32;

/// `D3D11_APPEND_ALIGNED_ELEMENT` sentinel for input element byte offsets.
pub const D3D11_APPEND_ALIGNED_ELEMENT: u32 = 0xffff_ffff;

/// Unknown DXGI format (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;
/// `DXGI_FORMAT_R32G32B32_FLOAT`.
pub const DXGI_FORMAT_R32G32B32_FLOAT: u32 = 6;
/// `DXGI_FORMAT_R16G16B16A16_UNORM`.
pub const DXGI_FORMAT_R16G16B16A16_UNORM: u32 = 11;
/// `DXGI_FORMAT_R32G32_FLOAT`.
pub const DXGI_FORMAT_R32G32_FLOAT: u32 = 16;
/// `DXGI_FORMAT_R10G10B10A2_UNORM`.
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;
/// `DXGI_FORMAT_R8G8B8A8_UNORM`.
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
/// `DXGI_FORMAT_B5G6R5_UNORM`.
pub const DXGI_FORMAT_B5G6R5_UNORM: u32 = 85;
/// `DXGI_FORMAT_B8G8R8A8_UNORM`.
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
/// `DXGI_FORMAT_B8G8R8X8_UNORM`.
pub const DXGI_FORMAT_B8G8R8X8_UNORM: u32 = 88;
/// `DXGI_FORMAT_AYUV`.
pub const DXGI_FORMAT_AYUV: u32 = 100;
/// `DXGI_FORMAT_NV12`.
pub const DXGI_FORMAT_NV12: u32 = 103;
/// `DXGI_FORMAT_P010`.
pub const DXGI_FORMAT_P010: u32 = 104;
/// `DXGI_FORMAT_YUY2`.
pub const DXGI_FORMAT_YUY2: u32 = 107;
/// `DXGI_FORMAT_Y210`.
pub const DXGI_FORMAT_Y210: u32 = 108;
/// `DXGI_FORMAT_Y410`.
pub const DXGI_FORMAT_Y410: u32 = 109;

/// `D3D_FEATURE_LEVEL_11_0` (`0xb000`).
pub const D3D_FEATURE_LEVEL_11_0: u32 = 0xb000;

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    Bt470Bg,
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
    Flipped,
    Rotated90,
    Rotated180,
    Rotated270,
}

/// DXGI/D3D format descriptor (`d3d_format_t`).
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

/// Display target colorimetry and pixel format information (`display_info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayInfo {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub full_range: bool,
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
            full_range: true,
            luminance_peak: 100,
            pixel_format: D3dFormat::default(),
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Generic D3D quad properties (`d3d_quad_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3dQuadGeneric {
    pub texture_format: Option<D3dFormat>,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub width: u32,
    pub height: u32,
}

/// Compiled shader bytecode blob (`d3d_shader_blob`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3dShaderBlob {
    pub buffer: Vec<u8>,
    pub entry_point: &'static str,
    pub target_profile: &'static str,
}

impl D3dShaderBlob {
    /// Returns `true` if the shader blob contains no compiled bytecode.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Returns the bytecode size in bytes (`buf_size`).
    pub fn buf_size(&self) -> usize {
        self.buffer.len()
    }
}

/// Releases and zeroes a `D3dShaderBlob` (`D3D_ShaderBlobRelease`).
pub fn d3d_shader_blob_release(blob: &mut D3dShaderBlob) {
    blob.buffer.clear();
    blob.buffer.shrink_to_fit();
    blob.entry_point = "";
    blob.target_profile = "";
}

/// D3D11 sampler filter mode (`D3D11_FILTER`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11Filter {
    #[default]
    MinMagMipPoint,
    MinMagLinearMipPoint,
}

/// D3D11 texture address mode (`D3D11_TEXTURE_ADDRESS_MODE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11TextureAddressMode {
    Wrap,
    Mirror,
    #[default]
    Clamp,
    Border,
    MirrorOnce,
}

/// D3D11 comparison function (`D3D11_COMPARISON_FUNC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11ComparisonFunc {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    #[default]
    Always,
}

/// D3D11 sampler state descriptor (`D3D11_SAMPLER_DESC`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11SamplerDesc {
    pub filter: D3d11Filter,
    pub address_u: D3d11TextureAddressMode,
    pub address_v: D3d11TextureAddressMode,
    pub address_w: D3d11TextureAddressMode,
    pub mip_lod_bias: f32,
    pub max_anisotropy: u32,
    pub comparison_func: D3d11ComparisonFunc,
    pub border_color: [f32; 4],
    pub min_lod: f32,
    pub max_lod: f32,
}

impl Default for D3d11SamplerDesc {
    fn default() -> Self {
        Self {
            filter: D3d11Filter::MinMagMipPoint,
            address_u: D3d11TextureAddressMode::Clamp,
            address_v: D3d11TextureAddressMode::Clamp,
            address_w: D3d11TextureAddressMode::Clamp,
            mip_lod_bias: 0.0,
            max_anisotropy: 1,
            comparison_func: D3d11ComparisonFunc::Always,
            border_color: [0.0; 4],
            min_lod: 0.0,
            max_lod: D3D11_FLOAT32_MAX,
        }
    }
}

/// D3D11 render target view dimension (`D3D11_RTV_DIMENSION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11RtvDimension {
    #[default]
    Texture2D,
}

/// D3D11 render target view descriptor (`D3D11_RENDER_TARGET_VIEW_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11RenderTargetViewDesc {
    pub format: u32,
    pub view_dimension: D3d11RtvDimension,
    pub mip_slice: u32,
}

/// D3D11 input classification (`D3D11_INPUT_CLASSIFICATION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11InputClassification {
    #[default]
    PerVertexData,
    PerInstanceData,
}

/// D3D11 input element descriptor (`D3D11_INPUT_ELEMENT_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11InputElementDesc {
    pub semantic_name: &'static str,
    pub semantic_index: u32,
    pub format: u32,
    pub input_slot: u32,
    pub aligned_byte_offset: u32,
    pub input_slot_class: D3d11InputClassification,
    pub instance_data_step_rate: u32,
}

/// Standard quad vertex layout matching `d3d_vertex_t` (`POSITION` + `TEXCOORD`).
pub const D3D11_QUAD_INPUT_LAYOUT: [D3d11InputElementDesc; 2] = [
    D3d11InputElementDesc {
        semantic_name: "POSITION",
        semantic_index: 0,
        format: DXGI_FORMAT_R32G32B32_FLOAT,
        input_slot: 0,
        aligned_byte_offset: D3D11_APPEND_ALIGNED_ELEMENT,
        input_slot_class: D3d11InputClassification::PerVertexData,
        instance_data_step_rate: 0,
    },
    D3d11InputElementDesc {
        semantic_name: "TEXCOORD",
        semantic_index: 0,
        format: DXGI_FORMAT_R32G32_FLOAT,
        input_slot: 0,
        aligned_byte_offset: D3D11_APPEND_ALIGNED_ELEMENT,
        input_slot_class: D3d11InputClassification::PerVertexData,
        instance_data_step_rate: 0,
    },
];

/// Compiled `ID3D11SamplerState` handle.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11SamplerState {
    pub id: u64,
    pub desc: D3d11SamplerDesc,
}

/// Compiled `ID3D11PixelShader` handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11PixelShader {
    pub id: u64,
    pub bytecode: Vec<u8>,
}

/// Compiled `ID3D11VertexShader` handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11VertexShaderObj {
    pub id: u64,
    pub bytecode: Vec<u8>,
}

/// Compiled `ID3D11InputLayout` handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11InputLayout {
    pub id: u64,
    pub elements: Vec<D3d11InputElementDesc>,
}

/// D3D11 texture/resource descriptor (`ID3D11Resource`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Resource {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
}

/// D3D11 render target view (`ID3D11RenderTargetView`).
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11RenderTargetView {
    pub id: u64,
    pub resource_id: u64,
    pub desc: D3d11RenderTargetViewDesc,
    pub last_clear_color: Option<[f32; 4]>,
}

/// Vertex shader + input layout pair (`d3d11_vertex_shader_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct D3d11VertexShader {
    pub shader: Option<D3d11VertexShaderObj>,
    pub layout: Option<D3d11InputLayout>,
}

/// D3D11 quad object (`d3d11_quad_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct D3d11Quad {
    pub generic: D3dQuadGeneric,
    pub d3d_pixel_shader: [Option<D3d11PixelShader>; DXGI_MAX_RENDER_TARGET],
    pub sampler_states: [Option<D3d11SamplerState>; 2],
}

/// Pure-Rust D3D11 device + immediate context (`d3d11_device_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Device {
    pub feature_level: u32,
    next_handle_id: u64,
    /// Optional fault-injection counter for testing sampler creation failures.
    pub fail_sampler_create_on_call: Option<u32>,
    /// Optional fault-injection flag for testing RTV creation failures.
    pub fail_rtv_create: bool,
    /// Optional fault-injection flag for testing vertex shader creation failures.
    pub fail_vs_create: bool,
    /// Optional fault-injection flag for testing input layout creation failures.
    pub fail_input_layout_create: bool,
    sampler_create_calls: u32,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            feature_level: D3D_FEATURE_LEVEL_11_0,
            next_handle_id: 1,
            fail_sampler_create_on_call: None,
            fail_rtv_create: false,
            fail_vs_create: false,
            fail_input_layout_create: false,
            sampler_create_calls: 0,
        }
    }
}

impl D3d11Device {
    /// Creates a new `D3d11Device` with the given D3D feature level.
    pub fn new(feature_level: u32) -> Self {
        Self {
            feature_level,
            ..Self::default()
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_handle_id;
        self.next_handle_id = self.next_handle_id.saturating_add(1);
        id
    }

    fn create_sampler_state(&mut self, desc: &D3d11SamplerDesc) -> VlcResult<D3d11SamplerState> {
        self.sampler_create_calls = self.sampler_create_calls.saturating_add(1);
        if self.fail_sampler_create_on_call == Some(self.sampler_create_calls) {
            return Err(VlcError::Generic(format!(
                "Could not Create the D3d11 Sampler State (call #{})",
                self.sampler_create_calls
            )));
        }
        Ok(D3d11SamplerState {
            id: self.alloc_id(),
            desc: desc.clone(),
        })
    }

    fn create_pixel_shader(&mut self, bytecode: &[u8]) -> VlcResult<D3d11PixelShader> {
        if bytecode.is_empty() {
            return Err(VlcError::InvalidArg(
                "pixel shader bytecode must not be empty".to_string(),
            ));
        }
        Ok(D3d11PixelShader {
            id: self.alloc_id(),
            bytecode: bytecode.to_vec(),
        })
    }

    fn create_render_target_view(
        &mut self,
        texture: &D3d11Resource,
        desc: &D3d11RenderTargetViewDesc,
    ) -> VlcResult<D3d11RenderTargetView> {
        if self.fail_rtv_create {
            return Err(VlcError::Generic(
                "CreateRenderTargetView failed".to_string(),
            ));
        }
        if desc.mip_slice >= texture.mip_levels.max(1) {
            return Err(VlcError::InvalidArg(
                "RTV mip_slice exceeds texture mip_levels".to_string(),
            ));
        }
        Ok(D3d11RenderTargetView {
            id: self.alloc_id(),
            resource_id: texture.id,
            desc: *desc,
            last_clear_color: None,
        })
    }

    fn clear_render_target_view(
        &mut self,
        rtv: &mut D3d11RenderTargetView,
        color_rgba: [f32; 4],
    ) {
        rtv.last_clear_color = Some(color_rgba);
    }

    fn create_vertex_shader(&mut self, bytecode: &[u8]) -> VlcResult<D3d11VertexShaderObj> {
        if self.fail_vs_create || bytecode.is_empty() {
            return Err(VlcError::Generic(
                "Failed to create the vertex shader".to_string(),
            ));
        }
        Ok(D3d11VertexShaderObj {
            id: self.alloc_id(),
            bytecode: bytecode.to_vec(),
        })
    }

    fn create_input_layout(
        &mut self,
        elements: &[D3d11InputElementDesc],
        shader_bytecode: &[u8],
    ) -> VlcResult<D3d11InputLayout> {
        if self.fail_input_layout_create || shader_bytecode.is_empty() || elements.is_empty() {
            return Err(VlcError::Generic(
                "Failed to create the vertex input layout".to_string(),
            ));
        }
        Ok(D3d11InputLayout {
            id: self.alloc_id(),
            elements: elements.to_vec(),
        })
    }
}

fn shader_profile_suffix(feature_level: u32) -> &'static str {
    if feature_level >= 0xb000 {
        "5_0"
    } else if feature_level >= 0xa100 {
        "4_1"
    } else if feature_level >= 0xa000 {
        "4_0"
    } else {
        "4_0_level_9_3"
    }
}

fn render_target_count_for_format(dxgi_fmt: &D3dFormat) -> usize {
    match dxgi_fmt.format_texture {
        DXGI_FORMAT_NV12 | DXGI_FORMAT_P010 => 2,
        _ => 1,
    }
}

fn resource_view_count(dxgi_fmt: &D3dFormat) -> usize {
    dxgi_fmt
        .resource_format
        .iter()
        .take_while(|&&f| f != DXGI_FORMAT_UNKNOWN)
        .count()
}

/// Computes black clear colors per render target (`DXGI_GetBlackColor`).
pub fn dxgi_get_black_color(
    pixel_format: &D3dFormat,
    black: &mut [[f32; 4]; DXGI_MAX_RENDER_TARGET],
    colors: &mut [usize; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    match pixel_format.format_texture {
        DXGI_FORMAT_NV12 | DXGI_FORMAT_P010 => {
            colors[0] = 1;
            black[0] = [0.0, 0.0, 0.0, 0.0];
            colors[1] = 2;
            black[1] = [0.5, 0.5, 0.0, 0.0];
            Ok(())
        }
        DXGI_FORMAT_R8G8B8A8_UNORM
        | DXGI_FORMAT_B8G8R8A8_UNORM
        | DXGI_FORMAT_B8G8R8X8_UNORM
        | DXGI_FORMAT_R10G10B10A2_UNORM
        | DXGI_FORMAT_B5G6R5_UNORM
        | DXGI_FORMAT_R16G16B16A16_UNORM => {
            colors[0] = 4;
            black[0] = [0.0, 0.0, 0.0, 1.0];
            colors[1] = 0;
            black[1] = [0.0; 4];
            Ok(())
        }
        DXGI_FORMAT_YUY2 => {
            colors[0] = 4;
            black[0] = [0.0, 0.5, 0.0, 0.5];
            colors[1] = 0;
            black[1] = [0.0; 4];
            Ok(())
        }
        DXGI_FORMAT_Y410 | DXGI_FORMAT_AYUV => {
            colors[0] = 4;
            black[0] = [0.5, 0.5, 0.0, 1.0];
            colors[1] = 0;
            black[1] = [0.0; 4];
            Ok(())
        }
        DXGI_FORMAT_Y210 => {
            colors[0] = 4;
            black[0] = [0.0, 0.5, 0.5, 0.0];
            colors[1] = 0;
            black[1] = [0.0; 4];
            Ok(())
        }
        other => Err(VlcError::Unsupported(format!(
            "unsupported DXGI format for black color: {other}"
        ))),
    }
}

/// Compiles pixel shader bytecode blobs for a quad's source format (`D3D11_CompilePixelShaderBlob`).
pub fn d3d11_compile_pixel_shader_blob(
    d3d_dev: &D3d11Device,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    quad: &D3d11Quad,
    p_ps_blob: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<[usize; DXGI_MAX_RENDER_TARGET]> {
    let dxgi_fmt = quad.generic.texture_format.as_ref().ok_or_else(|| {
        VlcError::InvalidArg("quad texture format is not configured".to_string())
    })?;

    if dxgi_fmt.format_texture == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::Unsupported(
            "cannot compile pixel shader for DXGI_FORMAT_UNKNOWN".to_string(),
        ));
    }

    for blob in p_ps_blob.iter_mut() {
        d3d_shader_blob_release(blob);
    }

    let mut shader_views = [0usize; DXGI_MAX_RENDER_TARGET];
    let target_count = render_target_count_for_format(dxgi_fmt);
    let view_count = resource_view_count(dxgi_fmt).max(1);
    let suffix = shader_profile_suffix(d3d_dev.feature_level);
    let target_profile = match suffix {
        "5_0" => "ps_5_0",
        "4_1" => "ps_4_1",
        "4_0" => "ps_4_0",
        _ => "ps_4_0_level_9_3",
    };

    for rt_idx in 0..target_count {
        shader_views[rt_idx] = if target_count == 2 { 1 } else { view_count };
        let desc = format!(
            "VLC_D3D11_PS;profile={target_profile};rt={rt_idx};src_fmt={};dst_fmt={};src_tf={transfer:?};dst_tf={:?};src_full={src_full_range};dst_full={};views={}",
            dxgi_fmt.name,
            display.pixel_format.name,
            display.transfer,
            display.full_range,
            shader_views[rt_idx],
        );
        p_ps_blob[rt_idx] = D3dShaderBlob {
            buffer: desc.into_bytes(),
            entry_point: "main",
            target_profile,
        };
    }

    Ok(shader_views)
}

/// Configures quad sampler states and binds compiled pixel shaders (`D3D11_SetQuadPixelShader`).
pub fn d3d11_set_quad_pixel_shader(
    d3d_dev: &mut D3d11Device,
    sharp: bool,
    quad: &mut D3d11Quad,
    p_ps_blob: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    let mut samp_desc = D3d11SamplerDesc {
        filter: if sharp {
            D3d11Filter::MinMagMipPoint
        } else {
            D3d11Filter::MinMagLinearMipPoint
        },
        address_u: D3d11TextureAddressMode::Clamp,
        address_v: D3d11TextureAddressMode::Clamp,
        address_w: D3d11TextureAddressMode::Clamp,
        comparison_func: D3d11ComparisonFunc::Always,
        min_lod: 0.0,
        max_lod: D3D11_FLOAT32_MAX,
        ..D3d11SamplerDesc::default()
    };

    let s0 = match d3d_dev.create_sampler_state(&samp_desc) {
        Ok(s) => s,
        Err(err) => {
            d3d_shader_blob_release(&mut p_ps_blob[0]);
            d3d_shader_blob_release(&mut p_ps_blob[1]);
            return Err(err);
        }
    };
    quad.sampler_states[0] = Some(s0);

    samp_desc.filter = D3d11Filter::MinMagMipPoint;
    let s1 = match d3d_dev.create_sampler_state(&samp_desc) {
        Ok(s) => s,
        Err(err) => {
            quad.sampler_states[0] = None;
            d3d_shader_blob_release(&mut p_ps_blob[0]);
            d3d_shader_blob_release(&mut p_ps_blob[1]);
            return Err(err);
        }
    };
    quad.sampler_states[1] = Some(s1);

    let res0 = d3d_dev.create_pixel_shader(&p_ps_blob[0].buffer);
    d3d_shader_blob_release(&mut p_ps_blob[0]);
    match res0 {
        Ok(ps0) => quad.d3d_pixel_shader[0] = Some(ps0),
        Err(err) => {
            d3d_shader_blob_release(&mut p_ps_blob[1]);
            return Err(err);
        }
    }

    if !p_ps_blob[1].is_empty() {
        let res1 = d3d_dev.create_pixel_shader(&p_ps_blob[1].buffer);
        d3d_shader_blob_release(&mut p_ps_blob[1]);
        quad.d3d_pixel_shader[1] = Some(res1?);
    }

    Ok(())
}

/// Creates `ID3D11RenderTargetView`s for each non-unknown plane of `cfg` (`D3D11_CreateRenderTargets`).
pub fn d3d11_create_render_targets(
    d3d_dev: &mut D3d11Device,
    texture: &D3d11Resource,
    cfg: &D3dFormat,
    output: &mut [Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    let mut render_target_view_desc = D3d11RenderTargetViewDesc {
        format: DXGI_FORMAT_UNKNOWN,
        view_dimension: D3d11RtvDimension::Texture2D,
        mip_slice: 0,
    };

    for i in 0..DXGI_MAX_SHADER_VIEW {
        let fmt = cfg.resource_format[i];
        if fmt != DXGI_FORMAT_UNKNOWN {
            if i >= DXGI_MAX_RENDER_TARGET {
                return Err(VlcError::InvalidArg(format!(
                    "render target plane index {i} exceeds DXGI_MAX_RENDER_TARGET ({DXGI_MAX_RENDER_TARGET})"
                )));
            }
            render_target_view_desc.format = fmt;
            output[i] = Some(d3d_dev.create_render_target_view(texture, &render_target_view_desc)?);
        }
    }

    Ok(())
}

/// Clears configured render target views to format-appropriate black (`D3D11_ClearRenderTargets`).
pub fn d3d11_clear_render_targets(
    d3d_dev: &mut D3d11Device,
    cfg: &D3dFormat,
    targets: &mut [Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    let mut black = [[0.0_f32; 4]; DXGI_MAX_RENDER_TARGET];
    let mut color_count = [0usize; DXGI_MAX_RENDER_TARGET];
    dxgi_get_black_color(cfg, &mut black, &mut color_count)?;

    if color_count[0] > 0 {
        if let Some(rtv0) = targets[0].as_mut() {
            d3d_dev.clear_render_target_view(rtv0, black[0]);
        }
    }
    if color_count[1] > 0 {
        if let Some(rtv1) = targets[1].as_mut() {
            d3d_dev.clear_render_target_view(rtv1, black[1]);
        }
    }

    Ok(())
}

/// Creates a D3D11 vertex shader and its matching input layout (`D3D11_CreateVertexShader`).
pub fn d3d11_create_vertex_shader(
    p_vs_blob: &mut D3dShaderBlob,
    d3d_dev: &mut D3d11Device,
    output: &mut D3d11VertexShader,
) -> VlcResult<()> {
    let result = (|| {
        output.shader = Some(d3d_dev.create_vertex_shader(&p_vs_blob.buffer)?);
        output.layout = Some(d3d_dev.create_input_layout(&D3D11_QUAD_INPUT_LAYOUT, &p_vs_blob.buffer)?);
        Ok(())
    })();

    d3d_shader_blob_release(p_vs_blob);
    result
}

/// Releases the shader and input layout stored in `D3d11VertexShader` (`D3D11_ReleaseVertexShader`).
pub fn d3d11_release_vertex_shader(shader: &mut D3d11VertexShader) {
    shader.layout = None;
    shader.shader = None;
}

/// Compiles vertex shader bytecode for flat or projected rendering (`D3D11_CompileVertexShaderBlob`).
pub fn d3d11_compile_vertex_shader_blob(
    d3d_dev: &D3d11Device,
    flat: bool,
    p_vs_blob: &mut D3dShaderBlob,
) -> VlcResult<()> {
    d3d_shader_blob_release(p_vs_blob);
    let suffix = shader_profile_suffix(d3d_dev.feature_level);
    let target_profile = match suffix {
        "5_0" => "vs_5_0",
        "4_1" => "vs_4_1",
        "4_0" => "vs_4_0",
        _ => "vs_4_0_level_9_3",
    };

    let mode = if flat { "flat" } else { "projection" };
    let desc = format!("VLC_D3D11_VS;profile={target_profile};mode={mode}");
    *p_vs_blob = D3dShaderBlob {
        buffer: desc.into_bytes(),
        entry_point: "main",
        target_profile,
    };

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_format() -> D3dFormat {
        D3dFormat {
            name: "R8G8B8A8",
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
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

    fn nv12_format() -> D3dFormat {
        D3dFormat {
            name: "NV12",
            format_texture: DXGI_FORMAT_NV12,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc::from_bytes(*b"NV12"),
            bits_per_channel: 8,
            width_denominator: 2,
            height_denominator: 2,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [
                DXGI_FORMAT_NV12,
                DXGI_FORMAT_NV12,
                DXGI_FORMAT_UNKNOWN,
                DXGI_FORMAT_UNKNOWN,
            ],
        }
    }

    #[test]
    fn compile_and_set_quad_pixel_shader_sharp_and_two_plane_nv12() {
        let mut dev = D3d11Device::new(D3D_FEATURE_LEVEL_11_0);
        let display = DisplayInfo {
            pixel_format: rgba_format(),
            ..DisplayInfo::default()
        };
        let mut quad = D3d11Quad {
            generic: D3dQuadGeneric {
                texture_format: Some(nv12_format()),
                ..D3dQuadGeneric::default()
            },
            ..D3d11Quad::default()
        };
        let mut blobs: [D3dShaderBlob; DXGI_MAX_RENDER_TARGET] = Default::default();

        let views = d3d11_compile_pixel_shader_blob(
            &dev,
            &display,
            VideoTransferFunc::Bt709,
            false,
            &quad,
            &mut blobs,
        )
        .expect("NV12 pixel shader compilation should succeed");

        assert_eq!(views, [1, 1]);
        assert!(!blobs[0].is_empty());
        assert!(!blobs[1].is_empty());

        d3d11_set_quad_pixel_shader(&mut dev, true, &mut quad, &mut blobs)
            .expect("setting sharp quad pixel shader should succeed");

        assert!(blobs[0].is_empty());
        assert!(blobs[1].is_empty());
        assert_eq!(
            quad.sampler_states[0].as_ref().map(|s| s.desc.filter),
            Some(D3d11Filter::MinMagMipPoint)
        );
        assert_eq!(
            quad.sampler_states[1].as_ref().map(|s| s.desc.filter),
            Some(D3d11Filter::MinMagMipPoint)
        );
        assert!(quad.d3d_pixel_shader[0].is_some());
        assert!(quad.d3d_pixel_shader[1].is_some());
    }

    #[test]
    fn set_quad_pixel_shader_resets_sampler0_when_sampler1_fails() {
        let mut dev = D3d11Device {
            fail_sampler_create_on_call: Some(2),
            ..D3d11Device::default()
        };
        let display = DisplayInfo::default();
        let mut quad = D3d11Quad {
            generic: D3dQuadGeneric {
                texture_format: Some(rgba_format()),
                ..D3dQuadGeneric::default()
            },
            ..D3d11Quad::default()
        };
        let mut blobs: [D3dShaderBlob; DXGI_MAX_RENDER_TARGET] = Default::default();

        d3d11_compile_pixel_shader_blob(
            &dev,
            &display,
            VideoTransferFunc::Srgb,
            true,
            &quad,
            &mut blobs,
        )
        .expect("RGBA compilation should succeed");

        let err = d3d11_set_quad_pixel_shader(&mut dev, false, &mut quad, &mut blobs)
            .expect_err("second sampler creation should fail");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(quad.sampler_states[0].is_none());
        assert!(quad.sampler_states[1].is_none());
        assert!(blobs[0].is_empty());
    }

    #[test]
    fn create_and_clear_render_targets_for_nv12() {
        let mut dev = D3d11Device::default();
        let cfg = nv12_format();
        let texture = D3d11Resource {
            id: 42,
            width: 1920,
            height: 1080,
            mip_levels: 1,
        };
        let mut rtvs: [Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET] = Default::default();

        d3d11_create_render_targets(&mut dev, &texture, &cfg, &mut rtvs)
            .expect("RTV creation should succeed");
        assert_eq!(rtvs[0].as_ref().map(|r| r.desc.format), Some(DXGI_FORMAT_NV12));
        assert_eq!(rtvs[1].as_ref().map(|r| r.desc.format), Some(DXGI_FORMAT_NV12));

        d3d11_clear_render_targets(&mut dev, &cfg, &mut rtvs)
            .expect("RTV clear should succeed");
        assert_eq!(
            rtvs[0].as_ref().and_then(|r| r.last_clear_color),
            Some([0.0, 0.0, 0.0, 0.0])
        );
        assert_eq!(
            rtvs[1].as_ref().and_then(|r| r.last_clear_color),
            Some([0.5, 0.5, 0.0, 0.0])
        );
    }

    #[test]
    fn compile_create_and_release_vertex_shader() {
        let mut dev = D3d11Device::default();
        let mut vs_blob = D3dShaderBlob::default();
        d3d11_compile_vertex_shader_blob(&dev, true, &mut vs_blob)
            .expect("flat vertex shader compile should succeed");
        assert!(!vs_blob.is_empty());
        assert_eq!(vs_blob.target_profile, "vs_5_0");

        let mut vs = D3d11VertexShader::default();
        d3d11_create_vertex_shader(&mut vs_blob, &mut dev, &mut vs)
            .expect("vertex shader creation should succeed");
        assert!(vs_blob.is_empty());
        assert!(vs.shader.is_some());
        let layout = vs.layout.as_ref().expect("input layout must be created");
        assert_eq!(layout.elements, D3D11_QUAD_INPUT_LAYOUT);

        d3d11_release_vertex_shader(&mut vs);
        assert!(vs.shader.is_none());
        assert!(vs.layout.is_none());
    }

    #[test]
    fn create_vertex_shader_releases_blob_even_on_error() {
        let mut dev = D3d11Device {
            fail_input_layout_create: true,
            ..D3d11Device::default()
        };
        let mut vs_blob = D3dShaderBlob::default();
        d3d11_compile_vertex_shader_blob(&dev, false, &mut vs_blob).unwrap();
        assert!(!vs_blob.is_empty());

        let mut vs = D3d11VertexShader::default();
        assert!(d3d11_create_vertex_shader(&mut vs_blob, &mut dev, &mut vs).is_err());
        assert!(vs_blob.is_empty());
        assert!(vs.layout.is_none());
    }
}
