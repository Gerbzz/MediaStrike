//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d_dynamic_shader.h`.
//!
//! Direct3D dynamic pixel/vertex shader compilation contracts, shader blob
//! management, feature-level target selection, and display/pixel-format
//! shader configuration types.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/win32/d3d_dynamic_shader.h`
//! - Copyright (C) 2017-2021 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::fmt;

use crate::prelude::*;

/// Maximum number of shader resource views bound per Direct3D texture format (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of simultaneous render targets produced by pixel shaders (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Standard Windows COM `HRESULT` success code (`S_OK`).
pub const S_OK: HResult = HResult(0);
/// Standard Windows COM `HRESULT` non-fatal alternate success (`S_FALSE`).
pub const S_FALSE: HResult = HResult(1);
/// Standard Windows COM `HRESULT` unspecified failure (`E_FAIL`).
pub const E_FAIL: HResult = HResult(0x8000_4005u32 as i32);
/// Standard Windows COM `HRESULT` invalid argument (`E_INVALIDARG`).
pub const E_INVALIDARG: HResult = HResult(0x8007_0057u32 as i32);
/// Standard Windows COM `HRESULT` out-of-memory error (`E_OUTOFMEMORY`).
pub const E_OUTOFMEMORY: HResult = HResult(0x8007_000Eu32 as i32);
/// Standard Windows COM `HRESULT` not-implemented error (`E_NOTIMPL`).
pub const E_NOTIMPL: HResult = HResult(0x8000_4001u32 as i32);

/// Windows COM status code (`HRESULT`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HResult(pub i32);

/// C-style type alias matching `HRESULT`.
pub type HRESULT = HResult;

impl HResult {
    /// Returns `true` when the status code indicates success (`code >= 0`, matching `SUCCEEDED(hr)`).
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` when the status code indicates failure (`code < 0`, matching `FAILED(hr)`).
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Converts this `HResult` into a `VlcResult<()>`.
    pub fn to_vlc_result(self) -> VlcResult<()> {
        if self.succeeded() {
            Ok(())
        } else if self == E_INVALIDARG {
            Err(VlcError::InvalidArg("D3D shader compilation invalid argument".to_string()))
        } else if self == E_OUTOFMEMORY {
            Err(VlcError::NoMem)
        } else if self == E_NOTIMPL {
            Err(VlcError::Unsupported("D3D shader feature not implemented".to_string()))
        } else {
            Err(VlcError::Generic(format!("HRESULT(0x{:08X})", self.0 as u32)))
        }
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08X})", self.0 as u32)
    }
}

impl From<VlcError> for HResult {
    fn from(err: VlcError) -> Self {
        match err {
            VlcError::NoMem => E_OUTOFMEMORY,
            VlcError::InvalidArg(_) => E_INVALIDARG,
            VlcError::Unsupported(_) => E_NOTIMPL,
            _ => E_FAIL,
        }
    }
}

/// Direct3D hardware feature level (`D3D_FEATURE_LEVEL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u32)]
pub enum D3dFeatureLevel {
    Level9_1 = 0x9100,
    Level9_2 = 0x9200,
    Level9_3 = 0x9300,
    Level10_0 = 0xa000,
    Level10_1 = 0xa100,
    #[default]
    Level11_0 = 0xb000,
    Level11_1 = 0xb100,
    Level12_0 = 0xc000,
    Level12_1 = 0xc100,
}

/// C-style type alias matching `D3D_FEATURE_LEVEL`.
pub type D3D_FEATURE_LEVEL = D3dFeatureLevel;

pub const D3D_FEATURE_LEVEL_9_1: D3dFeatureLevel = D3dFeatureLevel::Level9_1;
pub const D3D_FEATURE_LEVEL_9_2: D3dFeatureLevel = D3dFeatureLevel::Level9_2;
pub const D3D_FEATURE_LEVEL_9_3: D3dFeatureLevel = D3dFeatureLevel::Level9_3;
pub const D3D_FEATURE_LEVEL_10_0: D3dFeatureLevel = D3dFeatureLevel::Level10_0;
pub const D3D_FEATURE_LEVEL_10_1: D3dFeatureLevel = D3dFeatureLevel::Level10_1;
pub const D3D_FEATURE_LEVEL_11_0: D3dFeatureLevel = D3dFeatureLevel::Level11_0;
pub const D3D_FEATURE_LEVEL_11_1: D3dFeatureLevel = D3dFeatureLevel::Level11_1;
pub const D3D_FEATURE_LEVEL_12_0: D3dFeatureLevel = D3dFeatureLevel::Level12_0;
pub const D3D_FEATURE_LEVEL_12_1: D3dFeatureLevel = D3dFeatureLevel::Level12_1;

impl D3dFeatureLevel {
    /// Selects the HLSL pixel shader target profile for this Direct3D feature level.
    pub const fn pixel_shader_profile(self) -> &'static str {
        match self {
            Self::Level9_1 | Self::Level9_2 => "ps_4_0_level_9_1",
            Self::Level9_3 => "ps_4_0_level_9_3",
            Self::Level10_0 | Self::Level10_1 => "ps_4_0",
            Self::Level11_0 | Self::Level11_1 | Self::Level12_0 | Self::Level12_1 => "ps_5_0",
        }
    }

    /// Selects the HLSL vertex shader target profile for this Direct3D feature level.
    pub const fn vertex_shader_profile(self) -> &'static str {
        match self {
            Self::Level9_1 | Self::Level9_2 => "vs_4_0_level_9_1",
            Self::Level9_3 => "vs_4_0_level_9_3",
            Self::Level10_0 | Self::Level10_1 => "vs_4_0",
            Self::Level11_0 | Self::Level11_1 | Self::Level12_0 | Self::Level12_1 => "vs_5_0",
        }
    }

    /// Returns `true` if Shader Model 5.0 (`D3D_FEATURE_LEVEL_11_0` or newer) is supported.
    pub const fn supports_shader_model_5(self) -> bool {
        (self as u32) >= (Self::Level11_0 as u32)
    }
}

/// Subset of DXGI pixel/chroma formats used by VLC Direct3D video output (`DXGI_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    B8G8R8X8Unorm,
    R10G10B10A2Unorm,
    R16G16B16A16Unorm,
    B5G6R5Unorm,
    NV12,
    P010,
    YUY2,
    Y210,
    Y410,
    AYUV,
}

/// C-style type alias matching `DXGI_FORMAT`.
pub type DXGI_FORMAT = DxgiFormat;

impl DxgiFormat {
    /// Returns `true` when the format stores RGB(A) channels directly.
    pub const fn is_rgb(self) -> bool {
        matches!(
            self,
            Self::R8G8B8A8Unorm
                | Self::B8G8R8A8Unorm
                | Self::B8G8R8X8Unorm
                | Self::R10G10B10A2Unorm
                | Self::R16G16B16A16Unorm
                | Self::B5G6R5Unorm
        )
    }

    /// Returns `true` when the format represents a hardware-decodable YUV surface.
    pub const fn is_yuv(self) -> bool {
        matches!(
            self,
            Self::NV12 | Self::P010 | Self::YUY2 | Self::Y210 | Self::Y410 | Self::AYUV
        )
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
    Bt470M,
}

/// Video optical/electro-optical transfer function (`video_transfer_func_t`).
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

/// C-style type alias matching `video_transfer_func_t`.
pub type video_transfer_func_t = VideoTransferFunc;

/// Video color space matrix (`video_color_space_t`).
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
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Direct3D / DXGI chroma texture format descriptor (`d3d_format_t`).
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

/// C-style type alias matching `d3d_format_t`.
pub type d3d_format_t = D3dFormat;

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: String::new(),
            format_texture: DxgiFormat::Unknown,
            alpha_texture: DxgiFormat::Unknown,
            fourcc: VlcFourcc::default(),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW],
        }
    }
}

impl D3dFormat {
    /// Returns `true` if this format uses an RGB DXGI texture format (`DxgiIsRGBFormat`).
    pub const fn is_rgb(&self) -> bool {
        self.format_texture.is_rgb()
    }
}

/// Target display colorimetry and format characteristics (`display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayInfo {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub b_full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: D3dFormat,
    pub orientation: VideoOrientation,
}

/// C-style type alias matching `display_info_t`.
pub type display_info_t = DisplayInfo;

impl Default for DisplayInfo {
    fn default() -> Self {
        Self {
            primaries: VideoColorPrimaries::Bt709,
            transfer: VideoTransferFunc::Srgb,
            color: VideoColorSpace::Bt709,
            b_full_range: true,
            luminance_peak: 100,
            pixel_format: D3dFormat {
                name: "R8G8B8A8".to_string(),
                format_texture: DxgiFormat::R8G8B8A8Unorm,
                fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                ..D3dFormat::default()
            },
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Preprocessor macro passed to HLSL shader compilation (`D3D_SHADER_MACRO`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3dShaderMacro {
    pub name: String,
    pub definition: String,
}

/// C-style type alias matching `D3D_SHADER_MACRO`.
pub type D3D_SHADER_MACRO = D3dShaderMacro;

impl D3dShaderMacro {
    /// Creates a new shader preprocessor macro definition.
    pub fn new(name: impl Into<String>, definition: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            definition: definition.into(),
        }
    }
}

/// Compiled Direct3D shader bytecode blob (`d3d_shader_blob`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dShaderBlob {
    pub buffer: Vec<u8>,
    pub target_profile: String,
    pub defines: Vec<D3dShaderMacro>,
    pub is_pixel_shader: bool,
}

/// C-style type alias matching `d3d_shader_blob`.
pub type d3d_shader_blob = D3dShaderBlob;

impl D3dShaderBlob {
    /// Returns the byte length of the compiled shader blob (`buf_size`).
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Returns `true` if the shader blob contains no bytes.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Returns the compiled shader bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Releases the shader blob contents and resets it to an empty state.
    pub fn release(&mut self) {
        self.buffer.clear();
        self.target_profile.clear();
        self.defines.clear();
        self.is_pixel_shader = false;
    }
}

/// Releases a `D3dShaderBlob`, mirroring `D3D_ShaderBlobRelease`.
pub fn D3D_ShaderBlobRelease(blob: &mut D3dShaderBlob) {
    blob.release();
}

/// Diagnostic log level emitted during shader compilation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShaderLogLevel {
    Debug,
    Warning,
    Error,
}

/// Lightweight VLC object logging context (`vlc_object_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
    pub logs: Vec<(ShaderLogLevel, String)>,
}

/// C-style type alias matching `vlc_object_t`.
pub type vlc_object_t = VlcObject;

impl VlcObject {
    /// Creates a named `VlcObject` diagnostic context.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            logs: Vec::new(),
        }
    }

    /// Appends a debug log entry (`msg_Dbg`).
    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push((ShaderLogLevel::Debug, msg.into()));
    }

    /// Appends a warning log entry (`msg_Warn`).
    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push((ShaderLogLevel::Warning, msg.into()));
    }

    /// Appends an error log entry (`msg_Err`).
    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push((ShaderLogLevel::Error, msg.into()));
    }
}

/// Backend interface for compiling Direct3D HLSL shader blobs from resolved macros and target profile.
pub trait D3dShaderCompiler {
    /// Compiles either a pixel or vertex shader for `feature_level` with `defines`.
    fn compile_shader(
        &mut self,
        obj: &mut VlcObject,
        feature_level: D3dFeatureLevel,
        defines: &[D3dShaderMacro],
        is_pixel_shader: bool,
    ) -> VlcResult<D3dShaderBlob>;
}

/// Pure-Rust deterministic shader descriptor compiler that encodes the target profile
/// and resolved HLSL preprocessor defines into a self-contained `D3dShaderBlob`.
#[derive(Debug, Default, Copy, Clone)]
pub struct DescriptorShaderCompiler;

impl D3dShaderCompiler for DescriptorShaderCompiler {
    fn compile_shader(
        &mut self,
        _obj: &mut VlcObject,
        feature_level: D3dFeatureLevel,
        defines: &[D3dShaderMacro],
        is_pixel_shader: bool,
    ) -> VlcResult<D3dShaderBlob> {
        let profile = if is_pixel_shader {
            feature_level.pixel_shader_profile()
        } else {
            feature_level.vertex_shader_profile()
        };

        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"VLCS");
        bytes.push(if is_pixel_shader { b'P' } else { b'V' });
        bytes.extend_from_slice(&(profile.len() as u16).to_le_bytes());
        bytes.extend_from_slice(profile.as_bytes());
        bytes.extend_from_slice(&(defines.len() as u16).to_le_bytes());
        for macro_def in defines {
            bytes.extend_from_slice(&(macro_def.name.len() as u16).to_le_bytes());
            bytes.extend_from_slice(macro_def.name.as_bytes());
            bytes.extend_from_slice(&(macro_def.definition.len() as u16).to_le_bytes());
            bytes.extend_from_slice(macro_def.definition.as_bytes());
        }

        Ok(D3dShaderBlob {
            buffer: bytes,
            target_profile: profile.to_string(),
            defines: defines.to_vec(),
            is_pixel_shader,
        })
    }
}

/// Resolves sampler macro names and shader resource view counts for `dxgi_fmt`
/// when targeting `display`.
fn resolve_pixel_shader_samplers(
    display: &DisplayInfo,
    dxgi_fmt: &D3dFormat,
) -> VlcResult<([Option<&'static str>; DXGI_MAX_RENDER_TARGET], [usize; DXGI_MAX_RENDER_TARGET])> {
    let mut samplers: [Option<&'static str>; DXGI_MAX_RENDER_TARGET] = [None, None];
    let mut views: [usize; DXGI_MAX_RENDER_TARGET] = [0, 0];

    let dst_is_nv = matches!(
        display.pixel_format.format_texture,
        DxgiFormat::NV12 | DxgiFormat::P010
    );

    if dst_is_nv {
        match dxgi_fmt.format_texture {
            DxgiFormat::NV12 | DxgiFormat::P010 => {
                samplers[0] = Some("SAMPLE_NV12_TO_NV_Y");
                views[0] = 1;
                samplers[1] = Some("SAMPLE_NV12_TO_NV_UV");
                views[1] = 2;
            }
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::B8G8R8X8Unorm
            | DxgiFormat::R10G10B10A2Unorm
            | DxgiFormat::R16G16B16A16Unorm
            | DxgiFormat::B5G6R5Unorm => {
                samplers[0] = Some("SAMPLE_RGBA_TO_NV_R");
                views[0] = 1;
                samplers[1] = Some("SAMPLE_RGBA_TO_NV_GB");
                views[1] = 1;
            }
            DxgiFormat::Unknown => {
                if dxgi_fmt.fourcc == VlcFourcc::from_bytes(*b"YUVA") {
                    samplers[0] = Some("SAMPLE_PLANAR_YUVA_TO_NV_Y");
                    views[0] = 4;
                    samplers[1] = Some("SAMPLE_PLANAR_YUVA_TO_NV_UV");
                    views[1] = 4;
                } else {
                    return Err(VlcError::InvalidArg(format!(
                        "unsupported planar fourcc {} for NV render target",
                        dxgi_fmt.fourcc
                    )));
                }
            }
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported source DXGI format {other:?} for NV render target"
                )));
            }
        }
    } else {
        match dxgi_fmt.format_texture {
            DxgiFormat::NV12 | DxgiFormat::P010 => match dxgi_fmt.alpha_texture {
                DxgiFormat::Unknown => {
                    samplers[0] = Some("SAMPLE_NV12_TO_YUVA");
                    views[0] = 2;
                }
                DxgiFormat::NV12 => {
                    samplers[0] = Some("SAMPLE_NV12A_TO_YUVA");
                    views[0] = 4;
                }
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "unsupported NV12 alpha texture format {other:?}"
                    )));
                }
            },
            DxgiFormat::YUY2 => {
                samplers[0] = Some("SAMPLE_YUY2_TO_YUVA");
                views[0] = 1;
            }
            DxgiFormat::Y210 => {
                samplers[0] = Some("SAMPLE_Y210_TO_YUVA");
                views[0] = 1;
            }
            DxgiFormat::Y410 => {
                samplers[0] = Some("SAMPLE_Y410_TO_YUVA");
                views[0] = 1;
            }
            DxgiFormat::AYUV => {
                samplers[0] = Some("SAMPLE_AYUV_TO_YUVA");
                views[0] = 1;
            }
            DxgiFormat::R8G8B8A8Unorm
            | DxgiFormat::B8G8R8A8Unorm
            | DxgiFormat::R10G10B10A2Unorm
            | DxgiFormat::R16G16B16A16Unorm
            | DxgiFormat::B5G6R5Unorm => {
                samplers[0] = Some("SAMPLE_RGBA_TO_RGBA");
                views[0] = 1;
            }
            DxgiFormat::B8G8R8X8Unorm => {
                samplers[0] = Some("SAMPLE_BGRX_TO_RGBA");
                views[0] = 1;
            }
            DxgiFormat::Unknown => {
                let fcc = dxgi_fmt.fourcc;
                if fcc == VlcFourcc::from_bytes(*b"I0AL") {
                    samplers[0] = Some("SAMPLE_TRIPLANAR10_TO_YUVA");
                    views[0] = 3;
                } else if fcc == VlcFourcc::from_bytes(*b"I4FL")
                    || fcc == VlcFourcc::from_bytes(*b"I4CL")
                    || fcc == VlcFourcc::from_bytes(*b"I4AL")
                    || fcc == VlcFourcc::from_bytes(*b"I444")
                    || fcc == VlcFourcc::from_bytes(*b"I2AL")
                    || fcc == VlcFourcc::from_bytes(*b"I420")
                {
                    samplers[0] = Some("SAMPLE_TRIPLANAR_TO_YUVA");
                    views[0] = 3;
                } else if fcc == VlcFourcc::from_bytes(*b"YV12") {
                    samplers[0] = Some("SAMPLE_TRIPLANARVU_TO_YUVA");
                    views[0] = 3;
                } else if fcc == VlcFourcc::from_bytes(*b"YUVA")
                    || fcc == VlcFourcc::from_bytes(*b"I40A")
                {
                    samplers[0] = Some("SAMPLE_PLANAR_YUVA_TO_YUVA");
                    views[0] = 4;
                } else {
                    return Err(VlcError::InvalidArg(format!(
                        "unsupported unknown-DXGI planar fourcc {fcc}"
                    )));
                }
            }
        }
    }

    Ok((samplers, views))
}

/// Resolves source-to-linear, linear-to-display, and tone-mapping HLSL macro values.
fn resolve_transfer_macros(
    obj: &mut VlcObject,
    transfer: VideoTransferFunc,
    display_transfer: VideoTransferFunc,
) -> (&'static str, &'static str, &'static str) {
    const DEFAULT_NOOP: &str = "0";
    let mut src_to_linear = DEFAULT_NOOP;
    let mut linear_to_display = DEFAULT_NOOP;
    let mut tone_mapping = DEFAULT_NOOP;

    if transfer != display_transfer {
        let src_transfer = match transfer {
            VideoTransferFunc::SmpteSt2084 => {
                src_to_linear = "SRC_TRANSFER_PQ";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Hlg => {
                src_to_linear = "SRC_TRANSFER_HLG";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt709 => {
                src_to_linear = "SRC_TRANSFER_709";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt470M | VideoTransferFunc::Srgb => {
                src_to_linear = "SRC_TRANSFER_SRGB";
                VideoTransferFunc::Linear
            }
            VideoTransferFunc::Bt470Bg => {
                src_to_linear = "SRC_TRANSFER_470BG";
                VideoTransferFunc::Linear
            }
            other => {
                obj.msg_dbg(format!("unhandled source transfer {other:?}"));
                other
            }
        };

        match display_transfer {
            VideoTransferFunc::Srgb => {
                if src_transfer == VideoTransferFunc::Linear {
                    linear_to_display = "DST_TRANSFER_SRGB";
                    if matches!(
                        transfer,
                        VideoTransferFunc::SmpteSt2084 | VideoTransferFunc::Hlg
                    ) {
                        tone_mapping = "TONE_MAP_HABLE";
                    }
                } else {
                    obj.msg_warn(format!(
                        "don't know how to transfer from {src_transfer:?} to sRGB"
                    ));
                }
            }
            VideoTransferFunc::SmpteSt2084 => {
                if src_transfer == VideoTransferFunc::Linear {
                    linear_to_display = "DST_TRANSFER_PQ";
                } else {
                    obj.msg_warn(format!(
                        "don't know how to transfer from {src_transfer:?} to SMPTE ST 2084"
                    ));
                }
            }
            other => {
                obj.msg_warn(format!(
                    "don't know how to transfer from {src_transfer:?} to {other:?}"
                ));
            }
        }
    }

    (src_to_linear, linear_to_display, tone_mapping)
}

/// Compiles pixel shader blob(s) for the specified display, transfer function, and DXGI format
/// using a caller-supplied [`D3dShaderCompiler`] backend.
pub fn D3D_CompilePixelShaderWith(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    dxgi_fmt: &D3dFormat,
    ps_blobs: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
    shader_views: &mut [usize; DXGI_MAX_RENDER_TARGET],
    compiler: &mut dyn D3dShaderCompiler,
) -> HResult {
    shader_views[1] = 0;

    let (samplers, views) = match resolve_pixel_shader_samplers(display, dxgi_fmt) {
        Ok(res) => res,
        Err(err) => {
            obj.msg_err(err.to_string());
            return HResult::from(err);
        }
    };

    shader_views[0] = views[0];
    shader_views[1] = views[1];

    let (src_to_linear, linear_to_display, tone_mapping) =
        resolve_transfer_macros(obj, transfer, display.transfer);

    if !dxgi_fmt.is_rgb() && display.pixel_format.is_rgb() && src_full_range && !display.b_full_range
    {
        obj.msg_warn("unsupported display full range YUV on studio range RGB");
    }

    let build_defines = |sampler: &str, view_count: usize| -> Vec<D3dShaderMacro> {
        vec![
            D3dShaderMacro::new("TONE_MAPPING", tone_mapping),
            D3dShaderMacro::new("SRC_TO_LINEAR", src_to_linear),
            D3dShaderMacro::new("LINEAR_TO_DISPLAY", linear_to_display),
            D3dShaderMacro::new("SAMPLE_TEXTURES", sampler),
            D3dShaderMacro::new("TEXTURE_RESOURCES", view_count.to_string()),
        ]
    };

    let Some(sampler0) = samplers[0] else {
        return E_INVALIDARG;
    };

    let defines0 = build_defines(sampler0, views[0]);
    match compiler.compile_shader(obj, feature_level, &defines0, true) {
        Ok(blob) => ps_blobs[0] = blob,
        Err(err) => {
            obj.msg_err(err.to_string());
            return HResult::from(err);
        }
    }

    if let Some(sampler1) = samplers[1] {
        let defines1 = build_defines(sampler1, views[1]);
        match compiler.compile_shader(obj, feature_level, &defines1, true) {
            Ok(blob) => ps_blobs[1] = blob,
            Err(err) => {
                obj.msg_err(err.to_string());
                D3D_ShaderBlobRelease(&mut ps_blobs[0]);
                return HResult::from(err);
            }
        }
    }

    S_OK
}

/// Compiles pixel shader blob(s) matching the `D3D_CompilePixelShader` declaration in
/// `modules/video_output/win32/d3d_dynamic_shader.h`.
pub fn D3D_CompilePixelShader(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    dxgi_fmt: &D3dFormat,
    ps_blobs: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
    shader_views: &mut [usize; DXGI_MAX_RENDER_TARGET],
) -> HResult {
    let mut compiler = DescriptorShaderCompiler;
    D3D_CompilePixelShaderWith(
        obj,
        feature_level,
        display,
        transfer,
        src_full_range,
        dxgi_fmt,
        ps_blobs,
        shader_views,
        &mut compiler,
    )
}

/// Compiles a vertex shader blob using a caller-supplied [`D3dShaderCompiler`] backend.
pub fn D3D_CompileVertexShaderWith(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    flat: bool,
    blob: &mut D3dShaderBlob,
    compiler: &mut dyn D3dShaderCompiler,
) -> HResult {
    let defines = [D3dShaderMacro::new(
        "HAS_PROJECTION",
        if flat { "0" } else { "1" },
    )];
    match compiler.compile_shader(obj, feature_level, &defines, false) {
        Ok(compiled) => {
            *blob = compiled;
            S_OK
        }
        Err(err) => {
            obj.msg_err(err.to_string());
            HResult::from(err)
        }
    }
}

/// Compiles a vertex shader blob matching the `D3D_CompileVertexShader` declaration in
/// `modules/video_output/win32/d3d_dynamic_shader.h`.
pub fn D3D_CompileVertexShader(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    flat: bool,
    blob: &mut D3dShaderBlob,
) -> HResult {
    let mut compiler = DescriptorShaderCompiler;
    D3D_CompileVertexShaderWith(obj, feature_level, flat, blob, &mut compiler)
}

/// Idiomatic Rust wrapper for [`D3D_CompilePixelShader`].
pub fn d3d_compile_pixel_shader(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    display: &DisplayInfo,
    transfer: VideoTransferFunc,
    src_full_range: bool,
    dxgi_fmt: &D3dFormat,
    ps_blobs: &mut [D3dShaderBlob; DXGI_MAX_RENDER_TARGET],
    shader_views: &mut [usize; DXGI_MAX_RENDER_TARGET],
) -> VlcResult<()> {
    D3D_CompilePixelShader(
        obj,
        feature_level,
        display,
        transfer,
        src_full_range,
        dxgi_fmt,
        ps_blobs,
        shader_views,
    )
    .to_vlc_result()
}

/// Idiomatic Rust wrapper for [`D3D_CompileVertexShader`].
pub fn d3d_compile_vertex_shader(
    obj: &mut VlcObject,
    feature_level: D3dFeatureLevel,
    flat: bool,
    blob: &mut D3dShaderBlob,
) -> VlcResult<()> {
    D3D_CompileVertexShader(obj, feature_level, flat, blob).to_vlc_result()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_format(format_texture: DxgiFormat, fourcc: [u8; 4]) -> D3dFormat {
        D3dFormat {
            name: String::from_utf8_lossy(&fourcc).into_owned(),
            format_texture,
            fourcc: VlcFourcc::from_bytes(fourcc),
            ..D3dFormat::default()
        }
    }

    #[test]
    fn feature_level_profiles_and_hresult() {
        assert_eq!(D3D_FEATURE_LEVEL_9_1.pixel_shader_profile(), "ps_4_0_level_9_1");
        assert_eq!(D3D_FEATURE_LEVEL_9_3.vertex_shader_profile(), "vs_4_0_level_9_3");
        assert_eq!(D3D_FEATURE_LEVEL_10_0.pixel_shader_profile(), "ps_4_0");
        assert_eq!(D3D_FEATURE_LEVEL_11_0.pixel_shader_profile(), "ps_5_0");
        assert!(D3D_FEATURE_LEVEL_11_0.supports_shader_model_5());
        assert!(!D3D_FEATURE_LEVEL_10_1.supports_shader_model_5());

        assert!(S_OK.succeeded());
        assert!(!S_OK.failed());
        assert!(E_INVALIDARG.failed());
        assert!(E_INVALIDARG.to_vlc_result().is_err());
    }

    #[test]
    fn compile_pixel_shader_hdr_to_srgb_and_release() {
        let mut obj = VlcObject::new("d3d11");
        let display = DisplayInfo {
            transfer: VideoTransferFunc::Srgb,
            b_full_range: false,
            ..DisplayInfo::default()
        };
        let src_fmt = make_format(DxgiFormat::P010, *b"P010");
        let mut blobs = [D3dShaderBlob::default(), D3dShaderBlob::default()];
        let mut views = [0usize; DXGI_MAX_RENDER_TARGET];

        let hr = D3D_CompilePixelShader(
            &mut obj,
            D3D_FEATURE_LEVEL_11_0,
            &display,
            VideoTransferFunc::SmpteSt2084,
            true,
            &src_fmt,
            &mut blobs,
            &mut views,
        );
        assert!(hr.succeeded());
        assert_eq!(views, [2, 0]);
        assert!(!blobs[0].is_empty());
        assert!(blobs[1].is_empty());
        assert_eq!(blobs[0].target_profile, "ps_5_0");
        assert!(blobs[0]
            .defines
            .contains(&D3dShaderMacro::new("TONE_MAPPING", "TONE_MAP_HABLE")));
        assert!(blobs[0]
            .defines
            .contains(&D3dShaderMacro::new("SRC_TO_LINEAR", "SRC_TRANSFER_PQ")));
        assert!(blobs[0]
            .defines
            .contains(&D3dShaderMacro::new("LINEAR_TO_DISPLAY", "DST_TRANSFER_SRGB")));
        assert!(obj
            .logs
            .iter()
            .any(|(lvl, _)| *lvl == ShaderLogLevel::Warning));

        D3D_ShaderBlobRelease(&mut blobs[0]);
        assert!(blobs[0].is_empty());
    }

    #[test]
    fn compile_pixel_shader_dual_render_target_nv12_output() {
        let mut obj = VlcObject::new("d3d11");
        let mut display = DisplayInfo::default();
        display.pixel_format = make_format(DxgiFormat::NV12, *b"NV12");
        let src_fmt = make_format(DxgiFormat::R8G8B8A8Unorm, *b"RGBA");
        let mut blobs = [D3dShaderBlob::default(), D3dShaderBlob::default()];
        let mut views = [0usize; DXGI_MAX_RENDER_TARGET];

        d3d_compile_pixel_shader(
            &mut obj,
            D3D_FEATURE_LEVEL_11_1,
            &display,
            VideoTransferFunc::Srgb,
            true,
            &src_fmt,
            &mut blobs,
            &mut views,
        )
        .expect("dual render target compilation should succeed");

        assert_eq!(views, [1, 1]);
        assert!(!blobs[0].is_empty());
        assert!(!blobs[1].is_empty());
        assert!(blobs[0]
            .defines
            .contains(&D3dShaderMacro::new("SAMPLE_TEXTURES", "SAMPLE_RGBA_TO_NV_R")));
        assert!(blobs[1]
            .defines
            .contains(&D3dShaderMacro::new("SAMPLE_TEXTURES", "SAMPLE_RGBA_TO_NV_GB")));
    }

    #[test]
    fn compile_pixel_shader_cleans_up_first_blob_on_second_target_failure() {
        struct FailOnSecondCompiler {
            calls: usize,
        }
        impl D3dShaderCompiler for FailOnSecondCompiler {
            fn compile_shader(
                &mut self,
                _obj: &mut VlcObject,
                feature_level: D3dFeatureLevel,
                defines: &[D3dShaderMacro],
                is_pixel_shader: bool,
            ) -> VlcResult<D3dShaderBlob> {
                self.calls += 1;
                if self.calls == 2 {
                    return Err(VlcError::Generic("simulated second pass failure".to_string()));
                }
                Ok(D3dShaderBlob {
                    buffer: vec![1, 2, 3, 4],
                    target_profile: feature_level.pixel_shader_profile().to_string(),
                    defines: defines.to_vec(),
                    is_pixel_shader,
                })
            }
        }

        let mut obj = VlcObject::new("d3d11");
        let mut display = DisplayInfo::default();
        display.pixel_format = make_format(DxgiFormat::NV12, *b"NV12");
        let src_fmt = make_format(DxgiFormat::NV12, *b"NV12");
        let mut blobs = [D3dShaderBlob::default(), D3dShaderBlob::default()];
        let mut views = [0usize; DXGI_MAX_RENDER_TARGET];
        let mut compiler = FailOnSecondCompiler { calls: 0 };

        let hr = D3D_CompilePixelShaderWith(
            &mut obj,
            D3D_FEATURE_LEVEL_11_0,
            &display,
            VideoTransferFunc::Srgb,
            false,
            &src_fmt,
            &mut blobs,
            &mut views,
            &mut compiler,
        );
        assert!(hr.failed());
        assert!(blobs[0].is_empty());
        assert!(blobs[1].is_empty());
    }

    #[test]
    fn compile_vertex_shader_flat_and_projected() {
        let mut obj = VlcObject::new("d3d11");
        let mut flat_blob = D3dShaderBlob::default();
        d3d_compile_vertex_shader(&mut obj, D3D_FEATURE_LEVEL_10_0, true, &mut flat_blob)
            .expect("flat VS compile");
        assert_eq!(flat_blob.target_profile, "vs_4_0");
        assert!(!flat_blob.is_pixel_shader);
        assert!(flat_blob
            .defines
            .contains(&D3dShaderMacro::new("HAS_PROJECTION", "0")));

        let mut proj_blob = D3dShaderBlob::default();
        d3d_compile_vertex_shader(&mut obj, D3D_FEATURE_LEVEL_11_0, false, &mut proj_blob)
            .expect("projected VS compile");
        assert_eq!(proj_blob.target_profile, "vs_5_0");
        assert!(proj_blob
            .defines
            .contains(&D3dShaderMacro::new("HAS_PROJECTION", "1")));
    }
}
