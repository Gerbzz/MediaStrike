//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d_dynamic_shader.c`.
//!
//! Direct3D dynamic HLSL pixel and vertex shader generation and compilation
//! descriptor APIs (originally authored by Steve Lhomme).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/win32/d3d_dynamic_shader.c`
//! - Copyright (C) 2017-2021 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use crate::prelude::*;
use std::fmt::Write as _;

/// Maximum number of shader resource views per D3D format (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of simultaneous render targets (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

const DEFAULT_NOOP: &str = "0";

/// VLC codec fourcc constants referenced by `D3D_CompilePixelShader`.
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// HLSL pixel shader template (`globPixelShaderDefault`).
pub const GLOB_PIXEL_SHADER_DEFAULT: &str = "\
#pragma warning( disable: 3571 )
cbuffer PS_CONSTANT_BUFFER : register(b0)
{
    float4x3 Colorspace;
    float Opacity;
    float LuminanceScale;
    float2 Boundary;
};
Texture2D shaderTexture[TEXTURE_RESOURCES];
SamplerState normalSampler : register(s0);
SamplerState borderSampler : register(s1);

struct PS_INPUT
{
    float4 Position   : SV_POSITION;
    float2 uv         : TEXCOORD;
};

#define TONE_MAP_HABLE       1

#define SRC_TRANSFER_709     1
#define SRC_TRANSFER_PQ      2
#define SRC_TRANSFER_HLG     3
#define SRC_TRANSFER_SRGB    4
#define SRC_TRANSFER_470BG   5

#define DST_TRANSFER_SRGB    1
#define DST_TRANSFER_PQ      2

#define FULL_RANGE           1
#define STUDIO_RANGE         2

#define SAMPLE_NV12_TO_YUVA          1
#define SAMPLE_YUY2_TO_YUVA          2
#define SAMPLE_Y210_TO_YUVA          3
#define SAMPLE_Y410_TO_YUVA          4
#define SAMPLE_AYUV_TO_YUVA          5
#define SAMPLE_RGBA_TO_RGBA          6
#define SAMPLE_TRIPLANAR_TO_YUVA     7
#define SAMPLE_TRIPLANARVU_TO_YUVA  18
#define SAMPLE_TRIPLANAR10_TO_YUVA   8
#define SAMPLE_PLANAR_YUVA_TO_YUVA   9
#define SAMPLE_BGRX_TO_RGBA         17

#define SAMPLE_NV12_TO_NV_Y         10
#define SAMPLE_NV12_TO_NV_UV        11
#define SAMPLE_RGBA_TO_NV_R         12
#define SAMPLE_RGBA_TO_NV_GB        13
#define SAMPLE_PLANAR_YUVA_TO_NV_Y  14
#define SAMPLE_PLANAR_YUVA_TO_NV_UV 15
#define SAMPLE_NV12A_TO_YUVA        16

#if (TONE_MAPPING==TONE_MAP_HABLE)
/* see http://filmicworlds.com/blog/filmic-tonemapping-operators/ */
inline float3 hable(float3 x) {
    const float A = 0.15, B = 0.50, C = 0.10, D = 0.20, E = 0.02, F = 0.30;
    return ((x * (A*x + (C*B))+(D*E))/(x * (A*x + B) + (D*F))) - E/F;
}
#endif

#if (SRC_TO_LINEAR==SRC_TRANSFER_HLG)
/* https://en.wikipedia.org/wiki/Hybrid_Log-Gamma#Technical_details */
inline float inverse_HLG(float x){
    const float B67_a = 0.17883277;
    const float B67_b = 0.28466892;
    const float B67_c = 0.55991073;
    const float B67_inv_r2 = 4.0; /* 1/0.5² */
    if (x <= 0.5)
        x = x * x * B67_inv_r2;
    else
        x = exp((x - B67_c) / B67_a) + B67_b;
    return x;
}
#endif

inline float3 sourceToLinear(float3 rgb) {
#if (SRC_TO_LINEAR==SRC_TRANSFER_PQ)
    const float ST2084_m1 = 2610.0 / (4096.0 * 4);
    const float ST2084_m2 = (2523.0 / 4096.0) * 128.0;
    const float ST2084_c1 = 3424.0 / 4096.0;
    const float ST2084_c2 = (2413.0 / 4096.0) * 32.0;
    const float ST2084_c3 = (2392.0 / 4096.0) * 32.0;
    rgb = pow(max(rgb, 0), 1.0/ST2084_m2);
    rgb = max(rgb - ST2084_c1, 0.0) / (ST2084_c2 - ST2084_c3 * rgb);
    rgb = pow(rgb, 1.0/ST2084_m1);
    return rgb * 10000;
#elif (SRC_TO_LINEAR==SRC_TRANSFER_HLG)
    /* TODO: in one call */
    rgb.r = inverse_HLG(rgb.r);
    rgb.g = inverse_HLG(rgb.g);
    rgb.b = inverse_HLG(rgb.b);
    float3 ootf_2020 = float3(0.2627, 0.6780, 0.0593);
    float ootf_ys = 1000 * dot(ootf_2020, rgb);
    return rgb * pow(ootf_ys, 0.200);
#elif (SRC_TO_LINEAR==SRC_TRANSFER_709)
    return pow(rgb, 1.0 / 0.45);
#elif (SRC_TO_LINEAR==SRC_TRANSFER_SRGB)
    return pow(rgb, 2.2);
#elif (SRC_TO_LINEAR==SRC_TRANSFER_470BG)
    return pow(rgb, 2.8);
#else
    return rgb;
#endif
}

inline float3 linearToDisplay(float3 rgb) {
#if (LINEAR_TO_DST==DST_TRANSFER_SRGB)
    return pow(rgb, 1.0 / 2.2);
#elif (LINEAR_TO_DST==DST_TRANSFER_PQ)
    const float ST2084_m1 = 2610.0 / (4096.0 * 4);
    const float ST2084_m2 = (2523.0 / 4096.0) * 128.0;
    const float ST2084_c1 = 3424.0 / 4096.0;
    const float ST2084_c2 = (2413.0 / 4096.0) * 32.0;
    const float ST2084_c3 = (2392.0 / 4096.0) * 32.0;
    rgb = pow(rgb / 10000, ST2084_m1);
    rgb = (ST2084_c1 + ST2084_c2 * rgb) / (1 + ST2084_c3 * rgb);
    return pow(rgb, ST2084_m2);
#else
    return rgb;
#endif
}

inline float3 toneMapping(float3 rgb) {
    rgb = rgb * LuminanceScale;
#if (TONE_MAPPING==TONE_MAP_HABLE)
    const float3 HABLE_DIV = hable(11.2);
    rgb = hable(rgb) / HABLE_DIV;
#endif
    return rgb;
}

inline float4 sampleTexture(SamplerState samplerState, float2 coords) {
    float4 sample;
    /* sampling routine in sample */
#if (SAMPLE_TEXTURES==SAMPLE_NV12_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.yz = shaderTexture[1].Sample(samplerState, coords).xy;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_NV12A_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.yz = shaderTexture[1].Sample(samplerState, coords).xy;
    sample.a  = shaderTexture[2].Sample(samplerState, coords).x;
#elif (SAMPLE_TEXTURES==SAMPLE_YUY2_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y  = shaderTexture[0].Sample(samplerState, coords).y;
    sample.z  = shaderTexture[0].Sample(samplerState, coords).a;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_Y210_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).r;
    sample.y  = shaderTexture[0].Sample(samplerState, coords).g;
    sample.z  = shaderTexture[0].Sample(samplerState, coords).a;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_Y410_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).g;
    sample.y  = shaderTexture[0].Sample(samplerState, coords).r;
    sample.z  = shaderTexture[0].Sample(samplerState, coords).b;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_AYUV_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).z;
    sample.y  = shaderTexture[0].Sample(samplerState, coords).y;
    sample.z  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_RGBA_TO_RGBA)
    sample = shaderTexture[0].Sample(samplerState, coords);
#elif (SAMPLE_TEXTURES==SAMPLE_BGRX_TO_RGBA)
    sample = shaderTexture[0].Sample(samplerState, coords);
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_TRIPLANAR_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y  = shaderTexture[1].Sample(samplerState, coords).x;
    sample.z  = shaderTexture[2].Sample(samplerState, coords).x;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_TRIPLANARVU_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y  = shaderTexture[2].Sample(samplerState, coords).x;
    sample.z  = shaderTexture[1].Sample(samplerState, coords).x;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_TRIPLANAR10_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y  = shaderTexture[1].Sample(samplerState, coords).x;
    sample.z  = shaderTexture[2].Sample(samplerState, coords).x;
    sample = sample * 64;
    sample.a  = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_PLANAR_YUVA_TO_YUVA)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y  = shaderTexture[1].Sample(samplerState, coords).x;
    sample.z  = shaderTexture[2].Sample(samplerState, coords).x;
    sample.a  = shaderTexture[3].Sample(samplerState, coords).x;
#elif (SAMPLE_TEXTURES==SAMPLE_NV12_TO_NV_Y)
    sample.x  = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y = 0.0;
    sample.z = 0.0;
    sample.a = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_NV12_TO_NV_UV)
    // TODO should be shaderTexture[0] ?
    sample.xy  = shaderTexture[1].Sample(samplerState, coords).xy;
    sample.z = 0.0;
    sample.a = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_RGBA_TO_NV_R)
    sample = shaderTexture[0].Sample(samplerState, coords);
#elif (SAMPLE_TEXTURES==SAMPLE_RGBA_TO_NV_GB)
    sample.x = shaderTexture[0].Sample(samplerState, coords).y;
    sample.y = shaderTexture[0].Sample(samplerState, coords).z;
    sample.z = 0;
    sample.a = 1;
#elif (SAMPLE_TEXTURES==SAMPLE_PLANAR_YUVA_TO_NV_Y)
    sample.x = shaderTexture[0].Sample(samplerState, coords).x;
    sample.y = 0.0;
    sample.z = 0.0;
    sample.a = shaderTexture[3].Sample(samplerState, coords).x;
#elif (SAMPLE_TEXTURES==SAMPLE_PLANAR_YUVA_TO_NV_UV)
    sample.x = shaderTexture[1].Sample(samplerState, coords).x;
    sample.y = shaderTexture[2].Sample(samplerState, coords).x;
    sample.z = 0.0;
    sample.a = shaderTexture[3].Sample(samplerState, coords).x;
#endif
    return sample;
}

float4 main( PS_INPUT In ) : SV_TARGET
{
    float4 sample;
    
    if (In.uv.x > Boundary.x || In.uv.y > Boundary.y) 
        sample = sampleTexture( borderSampler, In.uv );
    else
        sample = sampleTexture( normalSampler, In.uv );
    float srcAlpha = saturate(sample.a  * Opacity);
    sample.a = 1.0;
    float3 rgb = max(mul(sample, Colorspace),0);
    rgb = sourceToLinear(rgb);
    rgb = toneMapping(rgb);
    rgb = linearToDisplay(rgb);
    return float4(rgb, srcAlpha);
}
";

/// HLSL vertex shader template (`globVertexShader`).
pub const GLOB_VERTEX_SHADER: &str = "
#if HAS_PROJECTION
cbuffer VS_PROJECTION_CONST : register(b0)
{
    float4x4 View;
    float4x4 Zoom;
    float4x4 Projection;
};
#endif
struct d3d_vertex_t
{
    float3 Position   : POSITION;
    float2 uv         : TEXCOORD;
};

struct PS_INPUT
{
    float4 Position   : SV_POSITION;
    float2 uv         : TEXCOORD;
};

PS_INPUT main( d3d_vertex_t In )
{
    PS_INPUT Output;
    float4 pos = float4(In.Position, 1);
#if HAS_PROJECTION
    pos = mul(View, pos);
    pos = mul(Zoom, pos);
    pos = mul(Projection, pos);
#endif
    Output.Position = pos;
    Output.uv = In.uv;
    return Output;
}
";

/// Direct3D feature levels (`D3D_FEATURE_LEVEL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u32)]
pub enum D3dFeatureLevel {
    Level9_1 = 0x9100,
    Level9_3 = 0x9300,
    Level10_0 = 0xa000,
    Level10_1 = 0xa100,
    Level11_0 = 0xb000,
    Level11_1 = 0xb100,
    Level12_0 = 0xc000,
    Level12_1 = 0xc100,
}

/// DXGI pixel/texture formats used by Direct3D dynamic shaders (`DXGI_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R16G16B16A16Unorm,
    R10G10B10A2Unorm,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    B8G8R8X8Unorm,
    B5G6R5Unorm,
    R8Unorm,
    R8G8Unorm,
    R16Unorm,
    R16G16Unorm,
    Nv12,
    P010,
    Yuy2,
    Y210,
    Y410,
    Ayuv,
    Four20Opaque,
    Other(u32),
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

/// DXGI/D3D texture format description (`d3d_format_t`).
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
            name: "",
            format_texture: DxgiFormat::Unknown,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::default(),
            bits_per_channel: 0,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW],
        }
    }
}

impl D3dFormat {
    /// Returns `true` if this format represents an RGB surface (`DxgiIsRGBFormat`).
    pub fn is_rgb_format(&self) -> bool {
        self.resource_format[0] != DxgiFormat::R8Unorm
            && self.resource_format[0] != DxgiFormat::R16Unorm
            && self.format_texture != DxgiFormat::Yuy2
            && self.format_texture != DxgiFormat::Ayuv
            && self.format_texture != DxgiFormat::Y210
            && self.format_texture != DxgiFormat::Y410
            && self.format_texture != DxgiFormat::Four20Opaque
    }
}

/// Display target characteristics (`display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayInfo {
    pub transfer: VideoTransferFunc,
    pub b_full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: D3dFormat,
}

/// HLSL preprocessor macro definition (`D3D_SHADER_MACRO`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3dShaderMacro {
    pub name: &'static str,
    pub definition: &'static str,
}

/// Compiled/preprocessed shader blob (`d3d_shader_blob`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dShaderBlob {
    pub buffer: Vec<u8>,
    pub source: String,
    pub target: &'static str,
    pub entry_point: &'static str,
    pub defines: Vec<D3dShaderMacro>,
    pub released: bool,
}

impl D3dShaderBlob {
    /// Size in bytes of the shader payload (`buf_size`).
    pub fn buf_size(&self) -> usize {
        self.buffer.len()
    }

    /// Returns the shader payload bytes (`buffer`).
    pub fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    /// Releases the shader blob contents (`D3D_ShaderBlobRelease` / `ReleaseID3D10Blob`).
    pub fn release(&mut self) {
        self.buffer.clear();
        self.source.clear();
        self.defines.clear();
        self.target = "";
        self.entry_point = "";
        self.released = true;
    }
}

/// Lightweight diagnostic context mirroring `vlc_object_t` logging and verbosity.
#[derive(Debug, Clone, Default)]
pub struct ShaderLogContext {
    pub verbose: i32,
    pub debug_logs: Vec<String>,
    pub warn_logs: Vec<String>,
    pub err_logs: Vec<String>,
}

impl ShaderLogContext {
    pub fn new(verbose: i32) -> Self {
        Self {
            verbose,
            ..Self::default()
        }
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }

    fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warn_logs.push(msg.into());
    }

    #[allow(dead_code)]
    fn msg_err(&mut self, msg: impl Into<String>) {
        self.err_logs.push(msg.into());
    }
}

/// Maps `D3D_FEATURE_LEVEL` and shader stage to the HLSL shader model profile string.
pub fn shader_target(feature_level: D3dFeatureLevel, pixel_shader: bool) -> &'static str {
    if pixel_shader {
        if feature_level >= D3dFeatureLevel::Level12_0 {
            "ps_5_0"
        } else if feature_level >= D3dFeatureLevel::Level10_0 {
            "ps_4_0"
        } else if feature_level >= D3dFeatureLevel::Level9_3 {
            "ps_4_0_level_9_3"
        } else {
            "ps_4_0_level_9_1"
        }
    } else if feature_level >= D3dFeatureLevel::Level12_0 {
        "vs_5_0"
    } else if feature_level >= D3dFeatureLevel::Level10_0 {
        "vs_4_0"
    } else if feature_level >= D3dFeatureLevel::Level9_3 {
        "vs_4_0_level_9_3"
    } else {
        "vs_4_0_level_9_1"
    }
}

/// Builds a preprocessed HLSL shader blob (`CompileShader`).
pub fn compile_shader(
    _ctx: &mut ShaderLogContext,
    feature_level: D3dFeatureLevel,
    psz_shader: &str,
    pixel_shader: bool,
    defines: &[D3dShaderMacro],
) -> VlcResult<D3dShaderBlob> {
    if psz_shader.is_empty() {
        return Err(VlcError::InvalidArg("empty shader source".to_owned()));
    }

    let target = shader_target(feature_level, pixel_shader);
    let mut assembled = String::with_capacity(psz_shader.len() + defines.len() * 48 + 32);
    let _ = writeln!(assembled, "// target: {target}");
    for macro_def in defines {
        let _ = writeln!(assembled, "#define {} {}", macro_def.name, macro_def.definition);
    }
    assembled.push_str(psz_shader);

    let buffer = assembled.as_bytes().to_vec();
    Ok(D3dShaderBlob {
        buffer,
        source: assembled,
        target,
        entry_point: "main",
        defines: defines.to_vec(),
        released: false,
    })
}

/// Compiles a pixel shader blob with the 5 dynamic HLSL macros (`CompilePixelShaderBlob`).
pub fn compile_pixel_shader_blob(
    ctx: &mut ShaderLogContext,
    feature_level: D3dFeatureLevel,
    psz_sampler: &'static str,
    psz_shader_resource_views: &'static str,
    psz_src_to_linear: &'static str,
    psz_linear_to_display: &'static str,
    psz_tone_mapping: &'static str,
) -> VlcResult<D3dShaderBlob> {
    if ctx.verbose >= 4 {
        ctx.msg_dbg(format!("shader {GLOB_PIXEL_SHADER_DEFAULT}"));
    }

    let defines = [
        D3dShaderMacro {
            name: "TEXTURE_RESOURCES",
            definition: psz_shader_resource_views,
        },
        D3dShaderMacro {
            name: "TONE_MAPPING",
            definition: psz_tone_mapping,
        },
        D3dShaderMacro {
            name: "SRC_TO_LINEAR",
            definition: psz_src_to_linear,
        },
        D3dShaderMacro {
            name: "LINEAR_TO_DST",
            definition: psz_linear_to_display,
        },
        D3dShaderMacro {
            name: "SAMPLE_TEXTURES",
            definition: psz_sampler,
        },
    ];

    for def in &defines {
        ctx.msg_dbg(format!("{} = {}", def.name, def.definition));
    }

    compile_shader(
        ctx,
        feature_level,
        GLOB_PIXEL_SHADER_DEFAULT,
        true,
        &defines,
    )
}

/// Compiles up to `DXGI_MAX_RENDER_TARGET` pixel shaders for the source and display formats
/// (`D3D_CompilePixelShader`), returning the compiled blobs and per-target shader view counts.
pub fn d3d_compile_pixel_shader(
    ctx: &mut ShaderLogContext,
    feature_level: D3dFeatureLevel,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    dxgi_fmt: &D3dFormat,
) -> VlcResult<(
    [Option<D3dShaderBlob>; DXGI_MAX_RENDER_TARGET],
    [usize; DXGI_MAX_RENDER_TARGET],
)> {
    let mut psz_sampler: [Option<&'static str>; DXGI_MAX_RENDER_TARGET] = [None, None];
    let mut psz_shader_resource_views: [Option<&'static str>; DXGI_MAX_RENDER_TARGET] = [None, None];
    let mut shader_views: [usize; DXGI_MAX_RENDER_TARGET] = [0, 0];

    let mut psz_src_to_linear: &'static str = DEFAULT_NOOP;
    let mut psz_linear_to_display: &'static str = DEFAULT_NOOP;
    let mut psz_tone_mapping: &'static str = DEFAULT_NOOP;

    if display.pixel_format.format_texture == DxgiFormat::Nv12
        || display.pixel_format.format_texture == DxgiFormat::P010
    {
        /* we need 2 shaders, one for the Y target, one for the UV target */
        match dxgi_fmt.format_texture {
            DxgiFormat::Nv12 | DxgiFormat::P010 => {
                psz_sampler[0] = Some("SAMPLE_NV12_TO_NV_Y");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
                psz_sampler[1] = Some("SAMPLE_NV12_TO_NV_UV");
                psz_shader_resource_views[1] = Some("2");
                shader_views[1] = 2;
            }
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::B8G8R8X8Unorm
            | DxgiFormat::R10G10B10A2Unorm
            | DxgiFormat::R16G16B16A16Unorm
            | DxgiFormat::B5G6R5Unorm => {
                /* Y */
                psz_sampler[0] = Some("SAMPLE_RGBA_TO_NV_R");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
                /* UV */
                psz_sampler[1] = Some("SAMPLE_RGBA_TO_NV_GB");
                psz_shader_resource_views[1] = Some("1");
                shader_views[1] = 1;
            }
            DxgiFormat::Unknown => {
                if dxgi_fmt.fourcc == VLC_CODEC_YUVA {
                    /* Y */
                    psz_sampler[0] = Some("SAMPLE_PLANAR_YUVA_TO_NV_Y");
                    psz_shader_resource_views[0] = Some("4");
                    shader_views[0] = 4;
                    /* UV */
                    psz_sampler[1] = Some("SAMPLE_PLANAR_YUVA_TO_NV_UV");
                    psz_shader_resource_views[1] = Some("4");
                    shader_views[1] = 4;
                } else {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported unknown DXGI fourcc for NV12/P010 target: {}",
                        dxgi_fmt.fourcc
                    )));
                }
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported DXGI texture format for NV12/P010 target: {other:?}"
                )));
            }
        }
    } else {
        match dxgi_fmt.format_texture {
            DxgiFormat::Nv12 | DxgiFormat::P010 => match dxgi_fmt.alpha_texture {
                DxgiFormat::Unknown => {
                    psz_sampler[0] = Some("SAMPLE_NV12_TO_YUVA");
                    psz_shader_resource_views[0] = Some("2");
                    shader_views[0] = 2;
                }
                DxgiFormat::Nv12 => {
                    psz_sampler[0] = Some("SAMPLE_NV12A_TO_YUVA");
                    psz_shader_resource_views[0] = Some("4");
                    shader_views[0] = 4;
                }
                other => {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported alpha texture format for NV12/P010: {other:?}"
                    )));
                }
            },
            DxgiFormat::Yuy2 => {
                psz_sampler[0] = Some("SAMPLE_YUY2_TO_YUVA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::Y210 => {
                psz_sampler[0] = Some("SAMPLE_Y210_TO_YUVA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::Y410 => {
                psz_sampler[0] = Some("SAMPLE_Y410_TO_YUVA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::Ayuv => {
                psz_sampler[0] = Some("SAMPLE_AYUV_TO_YUVA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::R10G10B10A2Unorm
            | DxgiFormat::R16G16B16A16Unorm
            | DxgiFormat::B5G6R5Unorm => {
                psz_sampler[0] = Some("SAMPLE_RGBA_TO_RGBA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::B8G8R8X8Unorm => {
                psz_sampler[0] = Some("SAMPLE_BGRX_TO_RGBA");
                psz_shader_resource_views[0] = Some("1");
                shader_views[0] = 1;
            }
            DxgiFormat::Unknown => {
                let fc = dxgi_fmt.fourcc;
                if fc == VLC_CODEC_I420_10L {
                    psz_sampler[0] = Some("SAMPLE_TRIPLANAR10_TO_YUVA");
                    psz_shader_resource_views[0] = Some("3");
                    shader_views[0] = 3;
                } else if fc == VLC_CODEC_I444_16L
                    || fc == VLC_CODEC_I444_12L
                    || fc == VLC_CODEC_I444_10L
                    || fc == VLC_CODEC_I444
                    || fc == VLC_CODEC_I422_10L
                    || fc == VLC_CODEC_I420
                {
                    psz_sampler[0] = Some("SAMPLE_TRIPLANAR_TO_YUVA");
                    psz_shader_resource_views[0] = Some("3");
                    shader_views[0] = 3;
                } else if fc == VLC_CODEC_YV12 {
                    psz_sampler[0] = Some("SAMPLE_TRIPLANARVU_TO_YUVA");
                    psz_shader_resource_views[0] = Some("3");
                    shader_views[0] = 3;
                } else if fc == VLC_CODEC_YUVA || fc == VLC_CODEC_YUV420A {
                    psz_sampler[0] = Some("SAMPLE_PLANAR_YUVA_TO_YUVA");
                    psz_shader_resource_views[0] = Some("4");
                    shader_views[0] = 4;
                } else {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported unknown DXGI fourcc: {fc}"
                    )));
                }
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported DXGI texture format: {other:?}"
                )));
            }
        }
    }

    if transfer != display.transfer {
        /* we need to go in linear mode */
        let src_transfer = match transfer {
            VideoTransferFunc::SmpteSt2084 => {
                /* ST2084 to Linear */
                psz_src_to_linear = "SRC_TRANSFER_PQ";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Hlg => {
                psz_src_to_linear = "SRC_TRANSFER_HLG";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt709 => {
                psz_src_to_linear = "SRC_TRANSFER_709";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt470M | VideoTransferFunc::Srgb => {
                psz_src_to_linear = "SRC_TRANSFER_SRGB";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt470Bg => {
                psz_src_to_linear = "SRC_TRANSFER_470BG";
                VideoTransferFunc::Linear
            }
            other => {
                ctx.msg_dbg(format!("unhandled source transfer {other:?}"));
                other
            }
        };

        match display.transfer {
            VideoTransferFunc::Srgb => {
                if src_transfer == VideoTransferFunc::Linear {
                    /* Linear to sRGB */
                    psz_linear_to_display = "DST_TRANSFER_SRGB";
                    if transfer == VideoTransferFunc::SmpteSt2084
                        || transfer == VideoTransferFunc::Hlg
                    {
                        /* HDR tone mapping */
                        psz_tone_mapping = "TONE_MAP_HABLE";
                    }
                } else {
                    ctx.msg_warn(format!(
                        "don't know how to transfer from {src_transfer:?} to sRGB"
                    ));
                }
            }
            VideoTransferFunc::SmpteSt2084 => {
                if src_transfer == VideoTransferFunc::Linear {
                    /* Linear to ST2084 */
                    psz_linear_to_display = "DST_TRANSFER_PQ";
                } else {
                    ctx.msg_warn(format!(
                        "don't know how to transfer from {src_transfer:?} to SMPTE ST 2084"
                    ));
                }
            }
            other => {
                ctx.msg_warn(format!(
                    "don't know how to transfer from {src_transfer:?} to {other:?}"
                ));
            }
        }
    }

    let dst_full_range = display.b_full_range;
    if !dxgi_fmt.is_rgb_format()
        && display.pixel_format.is_rgb_format()
        && src_full_range
        && !dst_full_range
    {
        ctx.msg_warn("unsupported display full range YUV on studio range RGB");
    }

    let sampler0 = psz_sampler[0]
        .ok_or_else(|| VlcError::Generic("missing primary pixel shader sampler".to_owned()))?;
    let views0 = psz_shader_resource_views[0].unwrap_or(DEFAULT_NOOP);

    let mut blob0 = compile_pixel_shader_blob(
        ctx,
        feature_level,
        sampler0,
        views0,
        psz_src_to_linear,
        psz_linear_to_display,
        psz_tone_mapping,
    )?;

    let blob1 = if let Some(sampler1) = psz_sampler[1] {
        let views1 = psz_shader_resource_views[1].unwrap_or(DEFAULT_NOOP);
        match compile_pixel_shader_blob(
            ctx,
            feature_level,
            sampler1,
            views1,
            psz_src_to_linear,
            psz_linear_to_display,
            psz_tone_mapping,
        ) {
            Ok(b) => Some(b),
            Err(e) => {
                blob0.release();
                return Err(e);
            }
        }
    } else {
        None
    };

    Ok(([Some(blob0), blob1], shader_views))
}

/// Compiles the vertex shader (`D3D_CompileVertexShader`).
pub fn d3d_compile_vertex_shader(
    ctx: &mut ShaderLogContext,
    feature_level: D3dFeatureLevel,
    flat: bool,
) -> VlcResult<D3dShaderBlob> {
    let defines = [D3dShaderMacro {
        name: "HAS_PROJECTION",
        definition: if flat { "0" } else { "1" },
    }];
    compile_shader(ctx, feature_level, GLOB_VERTEX_SHADER, false, &defines)
}

/// Pure-Rust evaluation of the HLSL Hable filmic tone-mapping operator (`hable`).
pub fn hable_operator(x: [f32; 3]) -> [f32; 3] {
    const A: f32 = 0.15;
    const B: f32 = 0.50;
    const C: f32 = 0.10;
    const D: f32 = 0.20;
    const E: f32 = 0.02;
    const F: f32 = 0.30;
    x.map(|v| ((v * (A * v + (C * B)) + (D * E)) / (v * (A * v + B) + (D * F))) - E / F)
}

/// Pure-Rust evaluation of the HLSL inverse Hybrid Log-Gamma OETF (`inverse_HLG`).
pub fn inverse_hlg(x: f32) -> f32 {
    const B67_A: f32 = 0.17883277;
    const B67_B: f32 = 0.28466892;
    const B67_C: f32 = 0.55991073;
    const B67_INV_R2: f32 = 4.0;
    if x <= 0.5 {
        x * x * B67_INV_R2
    } else {
        ((x - B67_C) / B67_A).exp() + B67_B
    }
}

/// Pure-Rust evaluation of the HLSL `sourceToLinear` function.
pub fn source_to_linear(rgb: [f32; 3], transfer: VideoTransferFunc) -> [f32; 3] {
    match transfer {
        VideoTransferFunc::SmpteSt2084 => {
            const ST2084_M1: f32 = 2610.0 / (4096.0 * 4.0);
            const ST2084_M2: f32 = (2523.0 / 4096.0) * 128.0;
            const ST2084_C1: f32 = 3424.0 / 4096.0;
            const ST2084_C2: f32 = (2413.0 / 4096.0) * 32.0;
            const ST2084_C3: f32 = (2392.0 / 4096.0) * 32.0;
            rgb.map(|c| {
                let p = c.max(0.0).powf(1.0 / ST2084_M2);
                let num = (p - ST2084_C1).max(0.0);
                let den = ST2084_C2 - ST2084_C3 * p;
                (num / den).powf(1.0 / ST2084_M1) * 10000.0
            })
        }
        VideoTransferFunc::Hlg => {
            let lin = [
                inverse_hlg(rgb[0]),
                inverse_hlg(rgb[1]),
                inverse_hlg(rgb[2]),
            ];
            let ootf_ys = 1000.0 * (0.2627 * lin[0] + 0.6780 * lin[1] + 0.0593 * lin[2]);
            let gain = ootf_ys.powf(0.200);
            [lin[0] * gain, lin[1] * gain, lin[2] * gain]
        }
        VideoTransferFunc::Bt709 => rgb.map(|c| c.max(0.0).powf(1.0 / 0.45)),
        VideoTransferFunc::Srgb | VideoTransferFunc::Bt470M => rgb.map(|c| c.max(0.0).powf(2.2)),
        VideoTransferFunc::Bt470Bg => rgb.map(|c| c.max(0.0).powf(2.8)),
        _ => rgb,
    }
}

/// Pure-Rust evaluation of the HLSL `linearToDisplay` function.
pub fn linear_to_display(rgb: [f32; 3], transfer: VideoTransferFunc) -> [f32; 3] {
    match transfer {
        VideoTransferFunc::Srgb => rgb.map(|c| c.max(0.0).powf(1.0 / 2.2)),
        VideoTransferFunc::SmpteSt2084 => {
            const ST2084_M1: f32 = 2610.0 / (4096.0 * 4.0);
            const ST2084_M2: f32 = (2523.0 / 4096.0) * 128.0;
            const ST2084_C1: f32 = 3424.0 / 4096.0;
            const ST2084_C2: f32 = (2413.0 / 4096.0) * 32.0;
            const ST2084_C3: f32 = (2392.0 / 4096.0) * 32.0;
            rgb.map(|c| {
                let p = (c.max(0.0) / 10000.0).powf(ST2084_M1);
                ((ST2084_C1 + ST2084_C2 * p) / (1.0 + ST2084_C3 * p)).powf(ST2084_M2)
            })
        }
        _ => rgb,
    }
}

/// Pure-Rust evaluation of the HLSL `toneMapping` function.
pub fn tone_mapping(rgb: [f32; 3], luminance_scale: f32, use_hable: bool) -> [f32; 3] {
    let scaled = [
        rgb[0] * luminance_scale,
        rgb[1] * luminance_scale,
        rgb[2] * luminance_scale,
    ];
    if use_hable {
        let hable_div = hable_operator([11.2, 11.2, 11.2]);
        let mapped = hable_operator(scaled);
        [
            mapped[0] / hable_div[0],
            mapped[1] / hable_div[1],
            mapped[2] / hable_div[2],
        ]
    } else {
        scaled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_display(transfer: VideoTransferFunc, full_range: bool) -> DisplayInfo {
        DisplayInfo {
            transfer,
            b_full_range: full_range,
            luminance_peak: 100,
            pixel_format: D3dFormat {
                name: "R8G8B8A8",
                format_texture: DxgiFormat::R8G8B8A8Unorm,
                alpha_texture: DxgiFormat::Unknown,
                fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                bits_per_channel: 8,
                width_denominator: 1,
                height_denominator: 1,
                bits_for_alpha: 8,
                resource_factor: 1,
                resource_format: [
                    DxgiFormat::R8G8B8A8Unorm,
                    DxgiFormat::Unknown,
                    DxgiFormat::Unknown,
                    DxgiFormat::Unknown,
                ],
            },
        }
    }

    #[test]
    fn shader_target_profiles_match_feature_levels() {
        assert_eq!(shader_target(D3dFeatureLevel::Level12_0, true), "ps_5_0");
        assert_eq!(shader_target(D3dFeatureLevel::Level11_0, true), "ps_4_0");
        assert_eq!(shader_target(D3dFeatureLevel::Level10_0, false), "vs_4_0");
        assert_eq!(shader_target(D3dFeatureLevel::Level9_3, true), "ps_4_0_level_9_3");
        assert_eq!(shader_target(D3dFeatureLevel::Level9_1, false), "vs_4_0_level_9_1");
    }

    #[test]
    fn compile_pixel_shader_hdr_pq_to_srgb_enables_hable() {
        let mut ctx = ShaderLogContext::new(0);
        let display = rgba_display(VideoTransferFunc::Srgb, true);
        let src_nv12 = D3dFormat {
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

        let (blobs, views) = d3d_compile_pixel_shader(
            &mut ctx,
            D3dFeatureLevel::Level11_0,
            &display,
            VideoTransferFunc::SmpteSt2084,
            false,
            &src_nv12,
        )
        .expect("NV12 PQ->sRGB pixel shader compilation should succeed");

        assert_eq!(views, [2, 0]);
        assert!(blobs[1].is_none());
        let mut blob0 = blobs[0].clone().expect("primary shader blob present");
        assert_eq!(blob0.target, "ps_4_0");
        assert!(blob0.defines.contains(&D3dShaderMacro {
            name: "SAMPLE_TEXTURES",
            definition: "SAMPLE_NV12_TO_YUVA",
        }));
        assert!(blob0.defines.contains(&D3dShaderMacro {
            name: "SRC_TO_LINEAR",
            definition: "SRC_TRANSFER_PQ",
        }));
        assert!(blob0.defines.contains(&D3dShaderMacro {
            name: "LINEAR_TO_DST",
            definition: "DST_TRANSFER_SRGB",
        }));
        assert!(blob0.defines.contains(&D3dShaderMacro {
            name: "TONE_MAPPING",
            definition: "TONE_MAP_HABLE",
        }));
        assert!(!blob0.buffer().is_empty());
        blob0.release();
        assert!(blob0.released);
        assert_eq!(blob0.buf_size(), 0);
    }

    #[test]
    fn compile_pixel_shader_dual_target_nv12_output() {
        let mut ctx = ShaderLogContext::new(0);
        let display = DisplayInfo {
            transfer: VideoTransferFunc::Bt709,
            b_full_range: false,
            luminance_peak: 100,
            pixel_format: D3dFormat {
                name: "NV12",
                format_texture: DxgiFormat::Nv12,
                resource_format: [
                    DxgiFormat::R8Unorm,
                    DxgiFormat::R8G8Unorm,
                    DxgiFormat::Unknown,
                    DxgiFormat::Unknown,
                ],
                ..D3dFormat::default()
            },
        };
        let src_yuva = D3dFormat {
            name: "YUVA",
            format_texture: DxgiFormat::Unknown,
            fourcc: VLC_CODEC_YUVA,
            resource_format: [DxgiFormat::R8Unorm; DXGI_MAX_SHADER_VIEW],
            ..D3dFormat::default()
        };

        let (blobs, views) = d3d_compile_pixel_shader(
            &mut ctx,
            D3dFeatureLevel::Level12_0,
            &display,
            VideoTransferFunc::Bt709,
            false,
            &src_yuva,
        )
        .expect("YUVA->NV12 dual-target shader compilation should succeed");

        assert_eq!(views, [4, 4]);
        let b0 = blobs[0].as_ref().expect("Y target shader");
        let b1 = blobs[1].as_ref().expect("UV target shader");
        assert!(b0.defines.contains(&D3dShaderMacro {
            name: "SAMPLE_TEXTURES",
            definition: "SAMPLE_PLANAR_YUVA_TO_NV_Y",
        }));
        assert!(b1.defines.contains(&D3dShaderMacro {
            name: "SAMPLE_TEXTURES",
            definition: "SAMPLE_PLANAR_YUVA_TO_NV_UV",
        }));
    }

    #[test]
    fn compile_vertex_shader_projection_toggle() {
        let mut ctx = ShaderLogContext::new(0);
        let vs_flat = d3d_compile_vertex_shader(&mut ctx, D3dFeatureLevel::Level11_0, true)
            .expect("flat vertex shader");
        assert_eq!(vs_flat.target, "vs_4_0");
        assert!(vs_flat.source.contains("#define HAS_PROJECTION 0"));

        let vs_proj = d3d_compile_vertex_shader(&mut ctx, D3dFeatureLevel::Level12_1, false)
            .expect("projected vertex shader");
        assert_eq!(vs_proj.target, "vs_5_0");
        assert!(vs_proj.source.contains("#define HAS_PROJECTION 1"));
    }

    #[test]
    fn transfer_and_tonemap_math_roundtrip() {
        let lin = source_to_linear([0.5, 0.5, 0.5], VideoTransferFunc::SmpteSt2084);
        let pq = linear_to_display(lin, VideoTransferFunc::SmpteSt2084);
        assert!((pq[0] - 0.5).abs() < 1e-4);

        let mapped = tone_mapping([11.2, 5.0, 1.0], 1.0, true);
        assert!((mapped[0] - 1.0).abs() < 1e-6);
        assert!(mapped[1] < 1.0 && mapped[1] > mapped[2]);
    }
}
