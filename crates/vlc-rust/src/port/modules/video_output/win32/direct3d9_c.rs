//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/direct3d9.c`.
//!
//! Windows Direct3D9 video output module.
//!
//! # Provenance
//! - Upstream source: `modules/video_output/win32/direct3d9.c` (VLC ~1869 LOC)
//! - Upstream copyright: Copyright (C) 2006-2014 VLC authors and VideoLAN
//! - Upstream license: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::prelude::*;

// ============================================================================
// Module metadata & option constants
// ============================================================================

pub const MODULE_SHORTNAME: &str = "Direct3D9";
pub const MODULE_DESCRIPTION: &str = "Direct3D9 video output";
pub const MODULE_HELP: &str = "Recommended video output for Windows Vista and later versions";
pub const MODULE_CAPABILITY_PRIORITY: i32 = 280;
pub const MODULE_SHORTCUTS: &[&str] = &["direct3d9", "direct3d"];

pub const OPT_HW_BLENDING: &str = "direct3d9-hw-blending";
pub const OPT_HW_YUV: &str = "directx-hw-yuv";
pub const OPT_PIXEL_SHADER: &str = "direct3d9-shader";
pub const OPT_PIXEL_SHADER_FILE: &str = "direct3d9-shader-file";
pub const OPT_DXVAHD: &str = "direct3d9-dxvahd";

pub const HW_BLENDING_TEXT: &str = "Use hardware blending support";
pub const HW_BLENDING_LONGTEXT: &str =
    "Try to use hardware acceleration for subtitle/OSD blending.";
pub const HW_YUV_TEXT: &str = "Use hardware YUV to RGB conversions";
pub const HW_YUV_LONGTEXT: &str = "Try to use hardware acceleration for YUV to RGB conversions. \
This option doesn't have any effect when using overlays.";
pub const PIXEL_SHADER_TEXT: &str = "Pixel Shader";
pub const PIXEL_SHADER_LONGTEXT: &str = "Choose a pixel shader to apply.";
pub const PIXEL_SHADER_FILE_TEXT: &str = "Path to HLSL file";
pub const PIXEL_SHADER_FILE_LONGTEXT: &str =
    "Path to an HLSL file containing a single pixel shader.";
pub const SELECTED_SHADER_FILE: &str = "HLSL File";
pub const VOUT_TITLE: &str = "VLC media player";

/// Maximum HLSL shader file size accepted by `direct3d9_create_shaders` (1 MiB).
pub const MAX_SHADER_FILE_SIZE: usize = 1024 * 1024;

/// Vendor ID for NVIDIA GPUs (`GPU_MANUFACTURER_NVIDIA`).
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;

/// Minimum and maximum `D3dx9_<N>.dll` version indices probed at startup.
pub const D3DX9_MIN_DLL_VERSION: u32 = 24;
pub const D3DX9_MAX_DLL_VERSION: u32 = 43;

// ============================================================================
// Direct3D9 & FourCC constants
// ============================================================================

/// Direct3D9 surface/backbuffer pixel format identifier (`D3DFORMAT`).
pub type D3dFormatId = u32;

pub const fn make_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    u32::from_le_bytes([a, b, c, d])
}

pub const fn d3d_color_argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

pub const fn d3d_color_xrgb(r: u8, g: u8, b: u8) -> u32 {
    d3d_color_argb(0xFF, r, g, b)
}

pub const D3DFMT_UNKNOWN: D3dFormatId = 0;
pub const D3DFMT_R8G8B8: D3dFormatId = 20;
pub const D3DFMT_A8R8G8B8: D3dFormatId = 21;
pub const D3DFMT_X8R8G8B8: D3dFormatId = 22;
pub const D3DFMT_R5G6B5: D3dFormatId = 23;
pub const D3DFMT_X1R5G5B5: D3dFormatId = 24;
pub const D3DFMT_A8B8G8R8: D3dFormatId = 32;
pub const D3DFMT_UYVY: D3dFormatId = make_fourcc(b'U', b'Y', b'V', b'Y');
pub const D3DFMT_YUY2: D3dFormatId = make_fourcc(b'Y', b'U', b'Y', b'2');
pub const D3DFMT_YV12: D3dFormatId = make_fourcc(b'Y', b'V', b'1', b'2');
pub const D3DFMT_NV12: D3dFormatId = make_fourcc(b'N', b'V', b'1', b'2');
pub const D3DFMT_AYUV: D3dFormatId = make_fourcc(b'A', b'Y', b'U', b'V');
pub const D3DFMT_P010: D3dFormatId = make_fourcc(b'P', b'0', b'1', b'0');
pub const D3DFMT_Y210: D3dFormatId = make_fourcc(b'Y', b'2', b'1', b'0');
pub const D3DFMT_Y410: D3dFormatId = make_fourcc(b'Y', b'4', b'1', b'0');

pub const D3DFVF_XYZRHW: u32 = 0x004;
pub const D3DFVF_DIFFUSE: u32 = 0x040;
pub const D3DFVF_TEX1: u32 = 0x100;
pub const D3DFVF_CUSTOMVERTEX: u32 = D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1;

pub const D3DCLEAR_TARGET: u32 = 0x0000_0001;

// D3D9 capability bitflags referenced by Direct3D9CreateScene & Open
pub const D3DPTFILTERCAPS_MINFLINEAR: u32 = 0x0000_0200;
pub const D3DPTFILTERCAPS_MAGFLINEAR: u32 = 0x0200_0000;
pub const D3DPCMPCAPS_GREATER: u32 = 0x0000_0010;
pub const D3DPBLENDCAPS_SRCALPHA: u32 = 0x0000_0010;
pub const D3DPBLENDCAPS_INVSRCALPHA: u32 = 0x0000_0020;
pub const D3DPTEXTURECAPS_ALPHA: u32 = 0x0000_0002;
pub const D3DTEXOPCAPS_SELECTARG1: u32 = 0x0000_0002;
pub const D3DTEXOPCAPS_MODULATE: u32 = 0x0000_0008;

// VLC codec FourCCs used by direct3d9.c
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");

/// Supported subpicture chroma list (`d3d_subpicture_chromas`).
pub const D3D_SUBPICTURE_CHROMAS: &[VlcFourcc] = &[VLC_CODEC_RGBA];

/// Builtin HLSL pixel shader descriptor (`builtin_shader_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BuiltinShader {
    pub name: &'static str,
    pub code: &'static str,
}

/// Supported pixel format entry (`d3d9_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9Format {
    pub name: &'static str,
    pub format: D3dFormatId,
    pub vlc_chroma: VlcFourcc,
}

/// Direct3D9 surface/texture format table (`d3d_formats`).
pub const D3D_FORMATS: &[D3d9Format] = &[
    // YV12 is always used for planar 420, the planes are then swapped in Lock()
    D3d9Format { name: "YV12", format: D3DFMT_YV12, vlc_chroma: VLC_CODEC_YV12 },
    D3d9Format { name: "YV12", format: D3DFMT_YV12, vlc_chroma: VLC_CODEC_I420 },
    D3d9Format { name: "NV12", format: D3DFMT_NV12, vlc_chroma: VLC_CODEC_NV12 },
    D3d9Format { name: "DXA9", format: D3DFMT_NV12, vlc_chroma: VLC_CODEC_D3D9_OPAQUE },
    D3d9Format { name: "DXA9_422", format: D3DFMT_YUY2, vlc_chroma: VLC_CODEC_D3D9_OPAQUE },
    D3d9Format { name: "DXA9_444", format: D3DFMT_AYUV, vlc_chroma: VLC_CODEC_D3D9_OPAQUE },
    D3d9Format { name: "DXA9_10", format: D3DFMT_P010, vlc_chroma: VLC_CODEC_D3D9_OPAQUE_10B },
    D3d9Format { name: "DXA9_10_422", format: D3DFMT_Y210, vlc_chroma: VLC_CODEC_D3D9_OPAQUE_10B },
    D3d9Format { name: "DXA9_10_444", format: D3DFMT_Y410, vlc_chroma: VLC_CODEC_D3D9_OPAQUE_10B },
    D3d9Format { name: "UYVY", format: D3DFMT_UYVY, vlc_chroma: VLC_CODEC_UYVY },
    D3d9Format { name: "YUY2", format: D3DFMT_YUY2, vlc_chroma: VLC_CODEC_YUYV },
    D3d9Format { name: "X8R8G8B8", format: D3DFMT_X8R8G8B8, vlc_chroma: VLC_CODEC_BGRX },
    D3d9Format { name: "A8R8G8B8", format: D3DFMT_A8R8G8B8, vlc_chroma: VLC_CODEC_BGRA },
    D3d9Format { name: "R8G8B8", format: D3DFMT_R8G8B8, vlc_chroma: VLC_CODEC_BGR24 },
    D3d9Format { name: "R5G6B5", format: D3DFMT_R5G6B5, vlc_chroma: VLC_CODEC_RGB565LE },
    D3d9Format { name: "X1R5G5B5", format: D3DFMT_X1R5G5B5, vlc_chroma: VLC_CODEC_RGB555LE },
];

// ============================================================================
// Geometry, Video Format, and Rendering State Types
// ============================================================================

/// Rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    HFlipped,
    VFlipped,
    AntiTransposed,
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Limited,
    Full,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
    Bt709,
    Pq,
    Hlg,
}

/// Mastering display metadata (`video_mastering_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringMeta {
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: VideoOrientation,
    pub projection_mode: ProjectionMode,
    pub color_range: ColorRange,
    pub space: ColorSpace,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub mastering: MasteringMeta,
}

/// Transformed, lit, textured vertex (`CUSTOMVERTEX`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CustomVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rhw: f32,
    pub diffuse: u32,
    pub tu: f32,
    pub tv: f32,
}

/// Opaque handle to a D3D9 texture managed by a [`Direct3d9Backend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TextureId(pub u64);

/// Opaque handle to a D3D9 surface managed by a [`Direct3d9Backend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SurfaceId(pub u64);

/// Opaque handle to a D3D9 vertex buffer managed by a [`Direct3d9Backend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VertexBufferId(pub u64);

/// Opaque handle to a compiled D3D9 pixel shader managed by a [`Direct3d9Backend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PixelShaderId(pub u64);

/// Opaque handle to a DXVA-HD video processor managed by a [`Direct3d9Backend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoProcessorId(pub u64);

/// Textured quad region (`d3d_region_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct D3dRegion {
    pub format: D3dFormatId,
    pub width: u32,
    pub height: u32,
    pub vertex: [CustomVertex; 4],
    pub texture: Option<TextureId>,
}

/// External video render configuration (`libvlc_video_render_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub primaries: ColorPrimaries,
    pub colorspace: ColorSpace,
    pub transfer: TransferFunc,
}

/// External video output configuration (`libvlc_video_output_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoOutputCfg {
    pub d3d9_format: D3dFormatId,
    pub full_range: bool,
    pub colorspace: ColorSpace,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub orientation: VideoOrientation,
}

/// Direct3D9 device capabilities subset used by `direct3d9.c` (`D3DCAPS9`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9Caps {
    pub max_texture_width: u32,
    pub max_texture_height: u32,
    pub texture_filter_caps: u32,
    pub alpha_cmp_caps: u32,
    pub src_blend_caps: u32,
    pub dest_blend_caps: u32,
    pub texture_caps: u32,
    pub texture_op_caps: u32,
}

impl Default for D3d9Caps {
    fn default() -> Self {
        Self {
            max_texture_width: 8192,
            max_texture_height: 8192,
            texture_filter_caps: D3DPTFILTERCAPS_MINFLINEAR | D3DPTFILTERCAPS_MAGFLINEAR,
            alpha_cmp_caps: D3DPCMPCAPS_GREATER,
            src_blend_caps: D3DPBLENDCAPS_SRCALPHA,
            dest_blend_caps: D3DPBLENDCAPS_INVSRCALPHA,
            texture_caps: D3DPTEXTURECAPS_ALPHA,
            texture_op_caps: D3DTEXOPCAPS_SELECTARG1 | D3DTEXOPCAPS_MODULATE,
        }
    }
}

/// Cooperative level status returned by `TestCooperativeLevel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CooperativeLevel {
    Ok,
    DeviceLost,
    DeviceNotReset,
}

/// Texture / sampler filter mode (`D3DTEXTUREFILTERTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3dTextureFilter {
    None,
    Point,
    Linear,
}

/// Texture usage (`D3DUSAGE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextureUsage {
    RenderTarget,
    Dynamic,
}

/// Render states configured on the D3D9 device (`D3DRENDERSTATETYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RenderState {
    Ambient(u32),
    CullModeNone,
    ZEnable(bool),
    Lighting(bool),
    DitherEnable(bool),
    StencilEnable(bool),
    AlphaBlendEnable(bool),
    SrcBlendAlpha,
    DestBlendInvSrcAlpha,
    AlphaTestEnable(bool),
    AlphaRef(u32),
    AlphaFuncGreater,
}

/// DXVA-HD rational frame rate (`DXVAHD_RATIONAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdRational {
    pub numerator: u32,
    pub denominator: u32,
}

/// DXVA-HD content description (`DXVAHD_CONTENT_DESC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxvahdContentDesc {
    pub input_frame_rate: DxvahdRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: DxvahdRational,
    pub output_width: u32,
    pub output_height: u32,
}

/// DXVA-HD processor device capabilities (`DXVAHD_VPDEVCAPS`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxvahdDevCaps {
    pub input_formats: Vec<D3dFormatId>,
    pub output_formats: Vec<D3dFormatId>,
    pub video_processor_count: u32,
}

/// DXVA-HD stream color space configuration (`DXVAHD_STREAM_STATE_INPUT_COLOR_SPACE_DATA`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxvahdInputColorSpace {
    pub full_range: bool,
    pub bt601: bool,
}

/// DXVA-HD blt output color space configuration (`DXVAHD_BLT_STATE_OUTPUT_COLOR_SPACE_DATA`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxvahdOutputColorSpace {
    pub full_range: bool,
    pub bt601: bool,
}

/// Planar/packed software picture passed to `Prepare`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub opaque_surface: Option<SurfaceId>,
}

/// Rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegionRendered {
    pub format: VideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub place: VoutDisplayPlace,
    pub alpha: u8,
}

/// Subpicture list passed to `Prepare` (`vlc_render_subpicture`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutDisplayCfg {
    pub display_width: u32,
    pub display_height: u32,
    pub force: bool,
    pub allow_hw_yuv: bool,
    pub hw_blending: bool,
    pub dxva_hd: bool,
    pub shader_name: String,
    pub shader_file: Option<String>,
    pub has_external_callbacks: bool,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            display_width: 1280,
            display_height: 720,
            force: false,
            allow_hw_yuv: true,
            hw_blending: true,
            dxva_hd: true,
            shader_name: String::new(),
            shader_file: None,
            has_external_callbacks: false,
        }
    }
}

/// Display capabilities advertised by `Open` (`vd->info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: &'static [VlcFourcc],
    pub window_title: String,
}

// ============================================================================
// Pure-Rust Backend Abstraction
// ============================================================================

/// Safe trait encapsulating Direct3D9 device, resource, shader, DXVA-HD, and
/// swapchain operations used by `direct3d9.c`.
pub trait Direct3d9Backend {
    /// Device adapter caps (`d3ddev.caps`).
    fn caps(&self) -> D3d9Caps;
    /// PCI VendorId of the adapter (`d3ddev.identifier.VendorId`).
    fn vendor_id(&self) -> u32;
    /// Whether D3D9Ex `PresentEx` is active (`hd3d.use_ex`).
    fn use_ex(&self) -> bool;
    /// Decoder-provided D3DFORMAT when `source.chroma` is opaque (`GetD3D9ContextPrivate`).
    fn decoder_format(&self) -> Option<D3dFormatId>;

    /// `IDirect3D9_GetAdapterDisplayMode`
    fn adapter_display_mode(&self) -> VlcResult<D3dFormatId>;
    /// `IDirect3D9_CheckDeviceFormat`
    fn check_device_format(
        &self,
        adapter_format: D3dFormatId,
        usage_dynamic: bool,
        is_texture: bool,
        check_format: D3dFormatId,
    ) -> bool;
    /// `IDirect3D9_CheckDeviceFormatConversion`
    fn check_device_format_conversion(&self, src_format: D3dFormatId, dst_format: D3dFormatId)
    -> bool;

    /// `IDirect3DDevice9_TestCooperativeLevel`
    fn test_cooperative_level(&mut self) -> CooperativeLevel;
    /// `D3D9_ResetDevice`
    fn reset_device(&mut self) -> VlcResult<()>;

    /// `IDirect3DDevice9_CreateTexture`
    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        usage: TextureUsage,
        format: D3dFormatId,
    ) -> VlcResult<TextureId>;
    /// `IDirect3DTexture9_Release`
    fn release_texture(&mut self, texture: TextureId);
    /// `IDirect3DTexture9_GetSurfaceLevel(..., 0, ...)`
    fn texture_surface_level0(&mut self, texture: TextureId) -> VlcResult<SurfaceId>;
    /// Lock + update texture pixels (`IDirect3DTexture9_LockRect`/`UnlockRect`).
    fn upload_texture_bgra(
        &mut self,
        texture: TextureId,
        width: u32,
        height: u32,
        bgra_pixels: &[u8],
    ) -> VlcResult<()>;

    /// `IDirect3DDevice9_CreateOffscreenPlainSurface`
    fn create_offscreen_surface(
        &mut self,
        width: u32,
        height: u32,
        format: D3dFormatId,
    ) -> VlcResult<SurfaceId>;
    /// `IDirect3DSurface9_Release`
    fn release_surface(&mut self, surface: SurfaceId);
    /// Upload CPU picture pixels into an offscreen surface (simulates `LockRect` + `picture_CopyPixels`).
    fn upload_surface_pixels(
        &mut self,
        surface: SurfaceId,
        pixels: &[u8],
        pitch: usize,
        swap_uv: bool,
    ) -> VlcResult<()>;
    /// `IDirect3DSurface9_GetDesc` returning `(width, height, format)`.
    fn surface_desc(&self, surface: SurfaceId) -> VlcResult<(u32, u32, D3dFormatId)>;
    /// `IDirect3DDevice9_StretchRect`
    fn stretch_rect(
        &mut self,
        src: SurfaceId,
        src_rect: Rect,
        dst: SurfaceId,
        dst_rect: Rect,
        filter: D3dTextureFilter,
    ) -> VlcResult<()>;

    /// `IDirect3DDevice9_CreateVertexBuffer`
    fn create_vertex_buffer(&mut self, byte_len: usize, fvf: u32) -> VlcResult<VertexBufferId>;
    /// `IDirect3DVertexBuffer9_Release`
    fn release_vertex_buffer(&mut self, vb: VertexBufferId);
    /// `IDirect3DVertexBuffer9_Lock` + copy + `Unlock`
    fn write_vertex_buffer(
        &mut self,
        vb: VertexBufferId,
        vertices: &[CustomVertex; 4],
    ) -> VlcResult<()>;

    /// `IDirect3DDevice9_SetFVF`
    fn set_fvf(&mut self, fvf: u32) -> VlcResult<()>;
    /// `IDirect3DDevice9_SetSamplerState`
    fn set_sampler_clamp(&mut self) -> VlcResult<()>;
    fn set_sampler_filter(&mut self, min_filter: D3dTextureFilter, mag_filter: D3dTextureFilter);
    /// `IDirect3DDevice9_SetRenderState`
    fn set_render_state(&mut self, state: RenderState);
    /// `IDirect3DDevice9_SetTextureStageState`
    fn set_default_texture_stages(&mut self);

    /// `IDirect3DDevice9_Clear`
    fn clear(&mut self, color_xrgb: u32) -> VlcResult<()>;
    /// `IDirect3DDevice9_BeginScene`
    fn begin_scene(&mut self) -> VlcResult<()>;
    /// `IDirect3DDevice9_EndScene`
    fn end_scene(&mut self) -> VlcResult<()>;
    /// `IDirect3DDevice9_SetStreamSource`
    fn set_stream_source(&mut self, vb: VertexBufferId, stride: usize) -> VlcResult<()>;
    /// `IDirect3DDevice9_SetTexture`
    fn set_texture(&mut self, texture: TextureId) -> VlcResult<()>;
    /// `IDirect3DDevice9_SetPixelShader`
    fn set_pixel_shader(&mut self, shader: Option<PixelShaderId>) -> VlcResult<()>;
    /// `IDirect3DDevice9_SetPixelShaderConstantF`
    fn set_pixel_shader_constant_f(&mut self, reg: u32, data: [f32; 4]) -> VlcResult<()>;
    /// `IDirect3DDevice9_DrawPrimitive(..., D3DPT_TRIANGLEFAN, 0, 2)`
    fn draw_triangle_fan(&mut self, primitive_count: u32) -> VlcResult<()>;

    /// `Direct3D9LoadShaderLibrary` availability check.
    fn has_d3dx_library(&self) -> bool;
    /// Builtin HLSL shaders (`builtin_shaders`).
    fn builtin_shaders(&self) -> &[BuiltinShader];
    /// `D3DXCompileShader` + `IDirect3DDevice9_CreatePixelShader`.
    fn compile_pixel_shader(&mut self, source: &str) -> VlcResult<PixelShaderId>;
    /// `IDirect3DPixelShader9_Release`.
    fn release_pixel_shader(&mut self, shader: PixelShaderId);

    /// DXVA-HD device probe + processor creation (`InitRangeProcessor`).
    fn dxvahd_caps(&self, desc: &DxvahdContentDesc) -> VlcResult<DxvahdDevCaps>;
    fn create_dxvahd_processor(&mut self, desc: &DxvahdContentDesc) -> VlcResult<VideoProcessorId>;
    fn release_dxvahd_processor(&mut self, proc_id: VideoProcessorId);
    fn dxvahd_set_input(
        &mut self,
        proc_id: VideoProcessorId,
        format: D3dFormatId,
        colorspace: DxvahdInputColorSpace,
        src_rect: Rect,
        dst_rect: Rect,
    ) -> VlcResult<()>;
    fn dxvahd_set_output_colorspace(
        &mut self,
        proc_id: VideoProcessorId,
        colorspace: DxvahdOutputColorSpace,
    ) -> VlcResult<()>;
    fn dxvahd_process_blt(
        &mut self,
        proc_id: VideoProcessorId,
        src: SurfaceId,
        dst: SurfaceId,
    ) -> VlcResult<()>;

    /// External or local swapchain hooks.
    fn update_output(
        &mut self,
        render_cfg: &VideoRenderCfg,
    ) -> VlcResult<VideoOutputCfg>;
    fn start_end_rendering(&mut self, enter: bool) -> bool;
    fn present(&mut self, src_rect: Rect) -> VlcResult<()>;
}

// ============================================================================
// Pure Helper Functions Ported from direct3d9.c
// ============================================================================

/// Returns the ordered list of `D3dx9_<N>.dll` filenames probed by
/// `Direct3D9LoadShaderLibrary` (descending from `D3dx9_43.dll` to `D3dx9_24.dll`).
pub fn direct3d9_load_shader_library_candidates() -> Vec<String> {
    (D3DX9_MIN_DLL_VERSION..=D3DX9_MAX_DLL_VERSION)
        .rev()
        .map(|i| format!("D3dx9_{i}.dll"))
        .collect()
}

/// Computes the vertex ordering needed to rotate/flip the video rectangle
/// (`orientationVertexOrder`).
///
/// The unrotated clockwise order is:
/// ```text
/// 0--1
/// |  |
/// 3--2
/// ```
pub const fn orientation_vertex_order(orientation: VideoOrientation) -> [usize; 4] {
    match orientation {
        VideoOrientation::Rotated90 => [1, 2, 3, 0],
        VideoOrientation::Rotated270 => [3, 0, 1, 2],
        VideoOrientation::Rotated180 => [2, 3, 0, 1],
        VideoOrientation::Transposed => [0, 3, 2, 1],
        VideoOrientation::HFlipped => [1, 0, 3, 2],
        VideoOrientation::VFlipped => [3, 2, 1, 0],
        VideoOrientation::AntiTransposed => [2, 1, 0, 3],
        VideoOrientation::Normal => [0, 1, 2, 3],
    }
}

/// Builds the 4 `CUSTOMVERTEX` entries for a video or subpicture quad
/// (`Direct3D9SetupVertices`).
pub fn direct3d9_setup_vertices(
    full_texture: &Rect,
    src_fmt: &VideoFormat,
    place_in_display: &VoutDisplayPlace,
    alpha: u8,
    orientation: VideoOrientation,
) -> [CustomVertex; 4] {
    let rect_in_display = Rect {
        left: place_in_display.x,
        right: place_in_display.x + place_in_display.width as i32,
        top: place_in_display.y,
        bottom: place_in_display.y + place_in_display.height as i32,
    };

    let visible_texture = Rect {
        left: src_fmt.x_offset as i32,
        right: (src_fmt.x_offset + src_fmt.visible_width) as i32,
        top: src_fmt.y_offset as i32,
        bottom: (src_fmt.y_offset + src_fmt.visible_height) as i32,
    };

    let vertices_coords = [
        [rect_in_display.left, rect_in_display.top],
        [rect_in_display.right, rect_in_display.top],
        [rect_in_display.right, rect_in_display.bottom],
        [rect_in_display.left, rect_in_display.bottom],
    ];

    let vertex_order = orientation_vertex_order(orientation);

    let tex_w = if full_texture.right == 0 {
        1.0
    } else {
        full_texture.right as f32
    };
    let tex_h = if full_texture.bottom == 0 {
        1.0
    } else {
        full_texture.bottom as f32
    };

    let texture_left = visible_texture.left as f32 / tex_w;
    let texture_right = visible_texture.right as f32 / tex_w;
    let texture_top = visible_texture.top as f32 / tex_h;
    let texture_bottom = visible_texture.bottom as f32 / tex_h;

    let tex_coords = [
        (texture_left, texture_top),
        (texture_right, texture_top),
        (texture_right, texture_bottom),
        (texture_left, texture_bottom),
    ];

    let diffuse = d3d_color_argb(alpha, 255, 255, 255);
    let mut vertices = [CustomVertex::default(); 4];
    for i in 0..4 {
        let coord = vertices_coords[vertex_order[i]];
        // -0.5f is a feature of Direct3D9 rasterisation to align texel centers.
        vertices[i] = CustomVertex {
            x: coord[0] as f32 - 0.5,
            y: coord[1] as f32 - 0.5,
            z: 0.0,
            rhw: 1.0,
            diffuse,
            tu: tex_coords[i].0,
            tv: tex_coords[i].1,
        };
    }

    vertices
}

/// Rounds odd texture/surface dimensions up to even (`StretchRect` requirement on
/// NVIDIA and AMD hardware).
pub const fn even_dimension_ceil(dim: u32) -> u32 {
    if (dim & 1) != 0 { dim + 1 } else { dim }
}

/// Returns `true` when `chroma` represents an opaque DXVA2/D3D9 hardware surface.
pub fn is_d3d9_opaque(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_D3D9_OPAQUE || chroma == VLC_CODEC_D3D9_OPAQUE_10B
}

/// Returns `true` when `chroma` is a YUV pixel format (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_YV12
            | VLC_CODEC_I420
            | VLC_CODEC_NV12
            | VLC_CODEC_UYVY
            | VLC_CODEC_YUYV
            | VLC_CODEC_D3D9_OPAQUE
            | VLC_CODEC_D3D9_OPAQUE_10B
    )
}

/// Fallback YUV chroma preference list (`vlc_fourcc_GetYUVFallback`).
pub fn vlc_fourcc_get_yuv_fallback(chroma: VlcFourcc) -> Vec<VlcFourcc> {
    match chroma {
        VLC_CODEC_YV12 => vec![VLC_CODEC_YV12, VLC_CODEC_I420, VLC_CODEC_NV12, VLC_CODEC_YUYV, VLC_CODEC_UYVY],
        VLC_CODEC_I420 => vec![VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_NV12, VLC_CODEC_YUYV, VLC_CODEC_UYVY],
        VLC_CODEC_NV12 => vec![VLC_CODEC_NV12, VLC_CODEC_YV12, VLC_CODEC_I420, VLC_CODEC_YUYV, VLC_CODEC_UYVY],
        VLC_CODEC_UYVY => vec![VLC_CODEC_UYVY, VLC_CODEC_YUYV, VLC_CODEC_YV12, VLC_CODEC_NV12],
        VLC_CODEC_YUYV => vec![VLC_CODEC_YUYV, VLC_CODEC_UYVY, VLC_CODEC_YV12, VLC_CODEC_NV12],
        _ => Vec::new(),
    }
}

/// Fallback RGB chroma preference list (`vlc_fourcc_GetRGBFallback`).
pub fn vlc_fourcc_get_rgb_fallback(chroma: VlcFourcc) -> Vec<VlcFourcc> {
    match chroma {
        VLC_CODEC_BGRA => vec![
            VLC_CODEC_BGRA,
            VLC_CODEC_BGRX,
            VLC_CODEC_BGR24,
            VLC_CODEC_RGB565LE,
            VLC_CODEC_RGB555LE,
        ],
        VLC_CODEC_BGRX => vec![
            VLC_CODEC_BGRX,
            VLC_CODEC_BGRA,
            VLC_CODEC_BGR24,
            VLC_CODEC_RGB565LE,
            VLC_CODEC_RGB555LE,
        ],
        VLC_CODEC_BGR24 => vec![
            VLC_CODEC_BGR24,
            VLC_CODEC_BGRX,
            VLC_CODEC_BGRA,
            VLC_CODEC_RGB565LE,
            VLC_CODEC_RGB555LE,
        ],
        VLC_CODEC_RGB565LE => vec![
            VLC_CODEC_RGB565LE,
            VLC_CODEC_RGB555LE,
            VLC_CODEC_BGRX,
            VLC_CODEC_BGRA,
            VLC_CODEC_BGR24,
        ],
        VLC_CODEC_RGB555LE => vec![
            VLC_CODEC_RGB555LE,
            VLC_CODEC_RGB565LE,
            VLC_CODEC_BGRX,
            VLC_CODEC_BGRA,
            VLC_CODEC_BGR24,
        ],
        _ => vec![
            VLC_CODEC_BGRX,
            VLC_CODEC_BGRA,
            VLC_CODEC_BGR24,
            VLC_CODEC_RGB565LE,
            VLC_CODEC_RGB555LE,
        ],
    }
}

/// Computes the per-component bit depth passed to `updateOutputCb` in `UpdateOutput`.
pub fn compute_render_cfg_bitdepth(chroma: VlcFourcc) -> u32 {
    if chroma == VLC_CODEC_D3D9_OPAQUE {
        8
    } else if chroma == VLC_CODEC_D3D9_OPAQUE_10B {
        10
    } else if chroma == VLC_CODEC_RGB565LE || chroma == VLC_CODEC_RGB555LE {
        // pixel_bits = 16, plane_count = 1, pixel_size = 2 => 16 / 2 = 8
        8
    } else {
        8
    }
}

/// Looks up a D3D9 format descriptor by `D3DFORMAT` (`FindBufferFormat`).
pub fn find_buffer_format(fmt: D3dFormatId) -> Option<&'static D3d9Format> {
    D3D_FORMATS.iter().find(|entry| entry.format == fmt)
}

/// Builds the DXVA-HD frame rate rational (`GetFrameRate`).
pub const fn dxvahd_frame_rate(fmt: &VideoFormat) -> DxvahdRational {
    if fmt.frame_rate != 0 && fmt.frame_rate_base != 0 {
        DxvahdRational {
            numerator: fmt.frame_rate,
            denominator: fmt.frame_rate_base,
        }
    } else {
        DxvahdRational {
            numerator: 0,
            denominator: 0,
        }
    }
}

/// Enumerates shader option values and descriptions (`ListShaders` / `FindShadersCallback`).
pub fn list_shaders(builtin_shaders: &[BuiltinShader]) -> (Vec<String>, Vec<String>) {
    let mut values = Vec::with_capacity(builtin_shaders.len() + 1);
    let mut descs = Vec::with_capacity(builtin_shaders.len() + 1);
    for shader in builtin_shaders {
        values.push(shader.name.to_string());
        descs.push(shader.name.to_string());
    }
    values.push(SELECTED_SHADER_FILE.to_string());
    descs.push(SELECTED_SHADER_FILE.to_string());
    (values, descs)
}

/// Converts a subpicture pixel buffer into `target_format` (`D3DFMT_A8B8G8R8` or
/// `D3DFMT_A8R8G8B8`) as performed in `Direct3D9ImportSubpicture`.
pub fn convert_subpicture_rgba_to_d3d(
    src_data: &[u8],
    src_pitch: usize,
    width: u32,
    height: u32,
    target_format: D3dFormatId,
) -> Vec<u8> {
    let row_bytes = (width as usize).saturating_mul(4);
    let copy_pitch = row_bytes.min(src_pitch);
    let mut dst = vec![0u8; row_bytes.saturating_mul(height as usize)];

    for y in 0..height as usize {
        let src_start = y.saturating_mul(src_pitch);
        let dst_start = y.saturating_mul(row_bytes);
        if src_start >= src_data.len() {
            break;
        }
        let avail = (src_data.len() - src_start).min(copy_pitch);
        if target_format == D3DFMT_A8B8G8R8 {
            dst[dst_start..dst_start + avail]
                .copy_from_slice(&src_data[src_start..src_start + avail]);
        } else {
            // Byte-swap R and B channels (RGBA -> BGRA for D3DFMT_A8R8G8B8).
            let aligned = avail - (avail % 4);
            for x in (0..aligned).step_by(4) {
                dst[dst_start + x] = src_data[src_start + x + 2];
                dst[dst_start + x + 1] = src_data[src_start + x + 1];
                dst[dst_start + x + 2] = src_data[src_start + x];
                dst[dst_start + x + 3] = src_data[src_start + x + 3];
            }
        }
    }

    dst
}

// ============================================================================
// Direct3D9 Video Output State Machine (`vout_display_sys_t`)
// ============================================================================

/// Pure-Rust representation of `vout_display_sys_t` and its associated `vout_display_t`
/// state for `direct3d9.c`.
pub struct Direct3d9Display<B: Direct3d9Backend> {
    pub backend: B,
    pub cfg: VoutDisplayCfg,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub info: VoutDisplayInfo,

    pub place_changed: bool,
    pub allow_hw_yuv: bool,
    pub buffer_format: D3dFormatId,
    pub d3dx_shader: Option<PixelShaderId>,

    pub texture_width: u32,
    pub texture_height: u32,

    pub scene_texture: Option<TextureId>,
    pub scene_vertex_buffer: Option<VertexBufferId>,
    pub d3dregion_format: D3dFormatId,
    pub d3dregion: Vec<D3dRegion>,

    pub sw_texture_fmt: Option<&'static D3d9Format>,
    pub dx_render: Option<SurfaceId>,

    pub reset_device: bool,
    pub lost_not_ready: bool,
    pub clear_scene: bool,
    pub processor: Option<VideoProcessorId>,
    pub opened: bool,
}

impl<B: Direct3d9Backend> Direct3d9Display<B> {
    /// Creates and opens a Direct3D9 video output (`Open` in `direct3d9.c`).
    pub fn open(
        backend: B,
        cfg: VoutDisplayCfg,
        source: VideoFormat,
        place: VoutDisplayPlace,
    ) -> VlcResult<Self> {
        if !cfg.force && source.projection_mode != ProjectionMode::Rectangular {
            return Err(VlcError::Unsupported(
                "non-rectangular projection requires another vout".into(),
            ));
        }

        if !cfg.force && source.mastering.max_luminance != 0 {
            return Err(VlcError::Unsupported(
                "HDR mastering metadata requires another vout".into(),
            ));
        }

        let caps = backend.caps();
        if source.visible_width > caps.max_texture_width
            || source.visible_height > caps.max_texture_height
        {
            return Err(VlcError::Generic(format!(
                "Textures too large {}x{} max possible: {}x{}",
                source.visible_width,
                source.visible_height,
                caps.max_texture_width,
                caps.max_texture_height
            )));
        }

        let mut display = Self {
            backend,
            allow_hw_yuv: cfg.allow_hw_yuv,
            cfg,
            source: source.clone(),
            fmt: source,
            place,
            info: VoutDisplayInfo {
                subpicture_chromas: &[],
                window_title: format!("{VOUT_TITLE} (Direct3D9 output)"),
            },
            place_changed: false,
            buffer_format: D3DFMT_UNKNOWN,
            d3dx_shader: None,
            texture_width: 0,
            texture_height: 0,
            scene_texture: None,
            scene_vertex_buffer: None,
            d3dregion_format: D3DFMT_UNKNOWN,
            d3dregion: Vec::new(),
            sw_texture_fmt: None,
            dx_render: None,
            reset_device: false,
            lost_not_ready: false,
            clear_scene: false,
            processor: None,
            opened: false,
        };

        if let Err(err) = display.direct3d9_open() {
            display.direct3d9_close();
            display.direct3d9_destroy();
            return Err(err);
        }

        if display.cfg.hw_blending
            && display.d3dregion_format != D3DFMT_UNKNOWN
            && (caps.src_blend_caps & D3DPBLENDCAPS_SRCALPHA) != 0
            && (caps.dest_blend_caps & D3DPBLENDCAPS_INVSRCALPHA) != 0
            && (caps.texture_caps & D3DPTEXTURECAPS_ALPHA) != 0
            && (caps.texture_op_caps & D3DTEXOPCAPS_SELECTARG1) != 0
            && (caps.texture_op_caps & D3DTEXOPCAPS_MODULATE) != 0
        {
            display.info.subpicture_chromas = D3D_SUBPICTURE_CHROMAS;
        }

        display.opened = true;
        Ok(display)
    }

    /// Updates external or local swapchain output configuration (`UpdateOutput`).
    pub fn update_output(&mut self, fmt: &VideoFormat) -> VlcResult<VideoOutputCfg> {
        let render_cfg = VideoRenderCfg {
            width: self.cfg.display_width,
            height: self.cfg.display_height,
            bitdepth: compute_render_cfg_bitdepth(fmt.chroma),
            full_range: fmt.color_range == ColorRange::Full,
            primaries: fmt.primaries,
            colorspace: fmt.space,
            transfer: fmt.transfer,
        };

        if self.cfg.has_external_callbacks {
            self.backend.update_output(&render_cfg)
        } else {
            let format = self.backend.adapter_display_mode()?;
            Ok(VideoOutputCfg {
                d3d9_format: format,
                full_range: true,
                colorspace: ColorSpace::Bt709,
                primaries: ColorPrimaries::Bt709,
                transfer: TransferFunc::Srgb,
                orientation: VideoOrientation::Normal,
            })
        }
    }

    /// Checks whether `src` can be created as an offscreen surface convertible to
    /// `buffer_format` (`Direct3D9CheckConversion`).
    pub fn check_conversion(&self, src: D3dFormatId) -> bool {
        self.backend
            .check_device_format(self.buffer_format, false, false, src)
    }

    /// Selects the closest hardware-supported surface pixel format (`Direct3DFindFormat`).
    pub fn find_format(&self, fmt: &VideoFormat) -> Option<&'static D3d9Format> {
        let hardware_scale_ok =
            (fmt.visible_width & 1) == 0 && (fmt.visible_height & 1) == 0;

        for pass in 0..2 {
            let mut decoder_format = D3DFMT_UNKNOWN;
            let list: Vec<VlcFourcc> = if pass == 0 && is_d3d9_opaque(fmt.chroma) {
                if let Some(dfmt) = self.backend.decoder_format() {
                    decoder_format = dfmt;
                }
                vec![fmt.chroma]
            } else if pass == 0
                && hardware_scale_ok
                && self.allow_hw_yuv
                && vlc_fourcc_is_yuv(fmt.chroma)
            {
                vlc_fourcc_get_yuv_fallback(fmt.chroma)
            } else if pass == 1 {
                vlc_fourcc_get_rgb_fallback(fmt.chroma)
            } else {
                Vec::new()
            };

            for chroma in list {
                for format in D3D_FORMATS {
                    if format.vlc_chroma != chroma {
                        continue;
                    }
                    if decoder_format != D3DFMT_UNKNOWN && format.format != decoder_format {
                        continue;
                    }
                    if self.check_conversion(format.format) {
                        return Some(format);
                    }
                }
            }
        }

        None
    }

    fn setup_processor_input(
        &mut self,
        proc_id: VideoProcessorId,
        d3dfmt: &D3d9Format,
    ) -> VlcResult<()> {
        let colorspace = DxvahdInputColorSpace {
            full_range: self.source.color_range == ColorRange::Full,
            bt601: self.source.space == ColorSpace::Bt601,
        };
        let src_rect = Rect {
            left: self.source.x_offset as i32,
            right: (self.source.x_offset + self.source.visible_width) as i32,
            top: self.source.y_offset as i32,
            bottom: (self.source.y_offset + self.source.visible_height) as i32,
        };
        let dst_rect = Rect {
            left: 0,
            right: self.source.visible_width as i32,
            top: 0,
            bottom: self.source.visible_height as i32,
        };
        self.backend
            .dxvahd_set_input(proc_id, d3dfmt.format, colorspace, src_rect, dst_rect)
    }

    fn init_range_processor(
        &mut self,
        d3dfmt: &D3d9Format,
        render_out: &VideoOutputCfg,
    ) -> VlcResult<()> {
        let frame_rate = dxvahd_frame_rate(&self.source);
        let desc = DxvahdContentDesc {
            input_frame_rate: frame_rate,
            input_width: self.source.visible_width,
            input_height: self.source.visible_height,
            output_frame_rate: frame_rate,
            output_width: self.source.visible_width,
            output_height: self.source.visible_height,
        };

        let devcaps = self.backend.dxvahd_caps(&desc)?;
        if devcaps.video_processor_count == 0 {
            return Err(VlcError::Unsupported(
                "no video processor found for range conversion".into(),
            ));
        }
        if !devcaps.input_formats.contains(&d3dfmt.format) {
            return Err(VlcError::Unsupported(format!(
                "input format {} not supported for range conversion",
                d3dfmt.name
            )));
        }
        if !devcaps.output_formats.contains(&self.buffer_format) {
            return Err(VlcError::Unsupported(format!(
                "output format {} not supported for range conversion",
                self.buffer_format
            )));
        }

        let proc_id = self.backend.create_dxvahd_processor(&desc)?;
        if let Err(err) = self.setup_processor_input(proc_id, d3dfmt) {
            self.backend.release_dxvahd_processor(proc_id);
            return Err(err);
        }
        let out_cs = DxvahdOutputColorSpace {
            full_range: render_out.full_range,
            bt601: render_out.colorspace == ColorSpace::Bt601,
        };
        if let Err(err) = self.backend.dxvahd_set_output_colorspace(proc_id, out_cs) {
            self.backend.release_dxvahd_processor(proc_id);
            return Err(err);
        }

        self.processor = Some(proc_id);
        Ok(())
    }

    fn direct3d9_open(&mut self) -> VlcResult<()> {
        let source = self.source.clone();
        let render_out = self.update_output(&source)?;
        self.buffer_format = render_out.d3d9_format;
        let dst_format = find_buffer_format(self.buffer_format);

        let d3dfmt = self.find_format(&source).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported source pixel format {}", source.chroma))
        })?;

        let mut force_dxva_hd = self.cfg.dxva_hd;
        let nvidia_yuv_bug = dst_format.is_some_and(|dst| {
            source.color_range != ColorRange::Full
                && self.backend.vendor_id() == GPU_MANUFACTURER_NVIDIA
                && !vlc_fourcc_is_yuv(dst.vlc_chroma)
                && vlc_fourcc_is_yuv(d3dfmt.vlc_chroma)
        });

        if force_dxva_hd || nvidia_yuv_bug {
            if self.init_range_processor(d3dfmt, &render_out).is_err() {
                force_dxva_hd = false;
            }
        }

        if !force_dxva_hd
            && !self
                .backend
                .check_device_format_conversion(d3dfmt.format, self.buffer_format)
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported conversion from {} to {}",
                d3dfmt.name,
                dst_format.map_or("unknown", |d| d.name)
            )));
        }

        self.fmt = source;
        self.fmt.chroma = d3dfmt.vlc_chroma;
        self.sw_texture_fmt = Some(d3dfmt);

        let fmt = self.fmt.clone();
        self.create_resources(&fmt)?;
        Ok(())
    }

    /// Allocates and initializes the scene texture, vertex buffer, and device states
    /// (`Direct3D9CreateScene`).
    pub fn create_scene(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        self.texture_width = even_dimension_ceil(fmt.visible_width);
        self.texture_height = even_dimension_ceil(fmt.visible_height);

        let texture = self.backend.create_texture(
            self.texture_width,
            self.texture_height,
            TextureUsage::RenderTarget,
            self.buffer_format,
        )?;
        self.scene_texture = Some(texture);

        let vb_size = std::mem::size_of::<CustomVertex>() * 4;
        let vb = match self.backend.create_vertex_buffer(vb_size, D3DFVF_CUSTOMVERTEX) {
            Ok(vb) => vb,
            Err(err) => {
                self.backend.release_texture(texture);
                self.scene_texture = None;
                return Err(err);
            }
        };
        self.scene_vertex_buffer = Some(vb);

        self.backend.set_fvf(D3DFVF_CUSTOMVERTEX)?;
        self.d3dregion.clear();
        self.clear_scene = true;

        self.backend.set_sampler_clamp()?;
        let caps = self.backend.caps();
        let min_filter = if (caps.texture_filter_caps & D3DPTFILTERCAPS_MINFLINEAR) != 0 {
            D3dTextureFilter::Linear
        } else {
            D3dTextureFilter::Point
        };
        let mag_filter = if (caps.texture_filter_caps & D3DPTFILTERCAPS_MAGFLINEAR) != 0 {
            D3dTextureFilter::Linear
        } else {
            D3dTextureFilter::Point
        };
        self.backend.set_sampler_filter(min_filter, mag_filter);

        self.backend
            .set_render_state(RenderState::Ambient(d3d_color_xrgb(255, 255, 255)));
        self.backend.set_render_state(RenderState::CullModeNone);
        self.backend.set_render_state(RenderState::ZEnable(false));
        self.backend.set_render_state(RenderState::Lighting(false));
        self.backend
            .set_render_state(RenderState::DitherEnable(true));
        self.backend
            .set_render_state(RenderState::StencilEnable(false));
        self.backend
            .set_render_state(RenderState::AlphaBlendEnable(false));
        self.backend.set_render_state(RenderState::SrcBlendAlpha);
        self.backend
            .set_render_state(RenderState::DestBlendInvSrcAlpha);

        if (caps.alpha_cmp_caps & D3DPCMPCAPS_GREATER) != 0 {
            self.backend
                .set_render_state(RenderState::AlphaTestEnable(true));
            self.backend.set_render_state(RenderState::AlphaRef(0));
            self.backend
                .set_render_state(RenderState::AlphaFuncGreater);
        }

        self.backend.set_default_texture_stages();
        Ok(())
    }

    /// Loads and compiles a builtin or file-based HLSL pixel shader (`Direct3D9CreateShaders`).
    pub fn create_shaders(&mut self) -> VlcResult<()> {
        if !self.backend.has_d3dx_library() {
            return Err(VlcError::Unsupported(
                "Direct3D9 Shader Library not available".into(),
            ));
        }

        let selected = self.cfg.shader_name.trim();
        if selected.is_empty() {
            return Ok(());
        }

        let builtin_code = self
            .backend
            .builtin_shaders()
            .iter()
            .find(|s| s.name == selected)
            .map(|s| s.code.to_string());

        let shader_source = if let Some(code) = builtin_code {
            code
        } else if selected == SELECTED_SHADER_FILE {
            let path = self.cfg.shader_file.as_deref().ok_or_else(|| {
                VlcError::InvalidArg("direct3d9-shader-file not configured".into())
            })?;
            read_shader_file(Path::new(path))?
        } else {
            return Err(VlcError::NotFound(format!(
                "unrecognized pixel shader: {selected}"
            )));
        };

        match self.backend.compile_pixel_shader(&shader_source) {
            Ok(shader) => {
                self.d3dx_shader = Some(shader);
                Ok(())
            }
            Err(err) => {
                self.destroy_shaders();
                Err(err)
            }
        }
    }

    /// Allocates scene, shaders, OSD format, and offscreen CPU-upload surface
    /// (`Direct3D9CreateResources`).
    pub fn create_resources(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        self.create_scene(fmt)?;
        // Failing to initialize shaders is non-fatal in upstream direct3d9.c.
        let _ = self.create_shaders();

        self.d3dregion_format = D3DFMT_UNKNOWN;
        for dfmt in [D3DFMT_A8B8G8R8, D3DFMT_A8R8G8B8] {
            if self
                .backend
                .check_device_format(self.buffer_format, true, true, dfmt)
            {
                self.d3dregion_format = dfmt;
                break;
            }
        }

        if !is_d3d9_opaque(fmt.chroma) {
            let sw_fmt = self.sw_texture_fmt.ok_or_else(|| {
                VlcError::Generic("missing software texture format".into())
            })?;
            let surface =
                self.backend
                    .create_offscreen_surface(fmt.width, fmt.height, sw_fmt.format)?;
            self.dx_render = Some(surface);
        }

        Ok(())
    }

    fn delete_regions(&mut self, mut regions: Vec<D3dRegion>) {
        for region in &mut regions {
            if let Some(tex) = region.texture.take() {
                self.backend.release_texture(tex);
            }
        }
    }

    /// Releases scene vertex buffer, scene texture, and cached subpicture regions
    /// (`Direct3D9DestroyScene`).
    pub fn destroy_scene(&mut self) {
        let regions = std::mem::take(&mut self.d3dregion);
        self.delete_regions(regions);

        if let Some(vb) = self.scene_vertex_buffer.take() {
            self.backend.release_vertex_buffer(vb);
        }
        if let Some(tex) = self.scene_texture.take() {
            self.backend.release_texture(tex);
        }
    }

    /// Releases compiled pixel shader (`Direct3D9DestroyShaders`).
    pub fn destroy_shaders(&mut self) {
        if let Some(shader) = self.d3dx_shader.take() {
            self.backend.release_pixel_shader(shader);
        }
    }

    /// Releases all scene, surface, and shader resources (`Direct3D9DestroyResources`).
    pub fn destroy_resources(&mut self) {
        self.destroy_scene();
        if let Some(surface) = self.dx_render.take() {
            self.backend.release_surface(surface);
        }
        self.destroy_shaders();
    }

    /// Resets the D3D9 device and recreates all resources (`Direct3D9Reset`).
    pub fn reset(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        self.backend.reset_device()?;
        self.destroy_resources();
        let _ = self.update_output(fmt)?;
        self.create_resources(fmt)
    }

    /// Copies the source picture surface into `scene_texture` and sets up the target
    /// quad (`Direct3D9ImportPicture`).
    pub fn import_picture(&mut self, source_surface: SurfaceId) -> VlcResult<D3dRegion> {
        let scene_texture = self
            .scene_texture
            .ok_or_else(|| VlcError::Generic("scene texture not initialized".into()))?;
        let destination = self.backend.texture_surface_level0(scene_texture)?;

        let mut source_visible_rect = Rect {
            left: self.source.x_offset as i32,
            right: (self.source.x_offset + self.source.visible_width) as i32,
            top: self.source.y_offset as i32,
            bottom: (self.source.y_offset + self.source.visible_height) as i32,
        };
        if (source_visible_rect.right & 1) != 0 {
            source_visible_rect.right += 1;
        }
        if (source_visible_rect.bottom & 1) != 0 {
            source_visible_rect.bottom += 1;
        }

        let texture_visible_rect = Rect {
            left: 0,
            right: self.texture_width as i32,
            top: 0,
            bottom: self.texture_height as i32,
        };

        let copy_res = if let Some(proc_id) = self.processor {
            self.backend
                .dxvahd_process_blt(proc_id, source_surface, destination)
        } else {
            self.backend.stretch_rect(
                source_surface,
                source_visible_rect,
                destination,
                texture_visible_rect,
                D3dTextureFilter::None,
            )
        };
        self.backend.release_surface(destination);
        copy_res?;

        let vertex = direct3d9_setup_vertices(
            &texture_visible_rect,
            &self.source,
            &self.place,
            255,
            self.source.orientation,
        );

        Ok(D3dRegion {
            format: self.buffer_format,
            width: self.source.visible_width,
            height: self.source.visible_height,
            vertex,
            texture: Some(scene_texture),
        })
    }

    /// Imports subpicture regions into dynamic textures, reusing matching cached
    /// textures from `self.d3dregion` (`Direct3D9ImportSubpicture`).
    pub fn import_subpicture(&mut self, subpicture: &RenderSubpicture) -> Vec<D3dRegion> {
        let mut out = Vec::with_capacity(subpicture.regions.len());

        for r in &subpicture.regions {
            let mut region = D3dRegion::default();

            if let Some(cached) = self.d3dregion.iter_mut().find(|cache| {
                cache.texture.is_some()
                    && cache.format == self.d3dregion_format
                    && cache.width == r.format.width
                    && cache.height == r.format.height
            }) {
                region = std::mem::take(cached);
                self.clear_scene = true;
            }

            if region.texture.is_none() {
                region.format = self.d3dregion_format;
                region.width = r.format.width;
                region.height = r.format.height;
                match self.backend.create_texture(
                    region.width,
                    region.height,
                    TextureUsage::Dynamic,
                    region.format,
                ) {
                    Ok(tex) => region.texture = Some(tex),
                    Err(_) => {
                        out.push(region);
                        continue;
                    }
                }
            }

            if let Some(tex) = region.texture {
                let converted = convert_subpicture_rgba_to_d3d(
                    &r.pixels,
                    r.pitch,
                    r.format.width,
                    r.format.height,
                    region.format,
                );
                let _ = self.backend.upload_texture_bgra(
                    tex,
                    r.format.width,
                    r.format.height,
                    &converted,
                );
            }

            let texture_rect = Rect {
                left: 0,
                right: r.format.width as i32,
                top: 0,
                bottom: r.format.height as i32,
            };
            region.vertex = direct3d9_setup_vertices(
                &texture_rect,
                &r.format,
                &r.place,
                r.alpha,
                VideoOrientation::Normal,
            );
            out.push(region);
        }

        out
    }

    fn render_region(&mut self, region: &D3dRegion, use_pixel_shader: bool) -> VlcResult<()> {
        let vb = self
            .scene_vertex_buffer
            .ok_or_else(|| VlcError::Generic("missing scene vertex buffer".into()))?;
        let tex = region
            .texture
            .ok_or_else(|| VlcError::Generic("missing region texture".into()))?;

        self.backend.write_vertex_buffer(vb, &region.vertex)?;
        self.backend
            .set_stream_source(vb, std::mem::size_of::<CustomVertex>())?;
        self.backend.set_texture(tex)?;

        if let Some(shader) = self.d3dx_shader {
            if use_pixel_shader {
                self.backend.set_pixel_shader(Some(shader))?;
                let shader_data = [region.width as f32, region.height as f32, 0.0, 0.0];
                self.backend.set_pixel_shader_constant_f(0, shader_data)?;
            } else {
                self.backend.set_pixel_shader(None)?;
            }
        }

        self.backend.draw_triangle_fan(2)
    }

    /// Renders the video quad and optional subpicture overlay quads (`Direct3D9RenderScene`).
    pub fn render_scene(&mut self, picture: &D3dRegion, subpictures: &[D3dRegion]) -> VlcResult<()> {
        if self.cfg.has_external_callbacks && !self.backend.start_end_rendering(true) {
            return Ok(());
        }

        if self.clear_scene || self.d3dregion.len() != subpictures.len() {
            self.backend.clear(d3d_color_xrgb(0, 0, 0))?;
            self.clear_scene = false;
        }

        self.backend.begin_scene()?;
        let _ = self.render_region(picture, true);

        if !subpictures.is_empty() {
            self.backend
                .set_render_state(RenderState::AlphaBlendEnable(true));
            for region in subpictures {
                if region.texture.is_some() {
                    let _ = self.render_region(region, false);
                }
            }
            self.backend
                .set_render_state(RenderState::AlphaBlendEnable(false));
        }

        self.backend.end_scene()?;

        if self.cfg.has_external_callbacks {
            self.backend.start_end_rendering(false);
        }

        Ok(())
    }

    /// Uploads `picture` and renders the scene (`Prepare`).
    pub fn prepare(
        &mut self,
        picture: &Picture,
        subpicture: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) -> VlcResult<()> {
        if self.place_changed {
            let fmt = self.fmt.clone();
            let _ = self.update_output(&fmt);
            self.clear_scene = true;
            self.place_changed = false;
        }

        match self.backend.test_cooperative_level() {
            CooperativeLevel::Ok => {}
            CooperativeLevel::DeviceNotReset => {
                if !self.reset_device {
                    self.reset_device = true;
                    let fmt = self.fmt.clone();
                    self.reset(&fmt)?;
                    self.reset_device = false;
                    self.lost_not_ready = false;
                }
                return Ok(());
            }
            CooperativeLevel::DeviceLost => {
                if !self.lost_not_ready {
                    self.lost_not_ready = true;
                }
                return Ok(());
            }
        }

        let surface = if !is_d3d9_opaque(picture.format.chroma) {
            let dx_render = self
                .dx_render
                .ok_or_else(|| VlcError::Generic("missing offscreen render surface".into()))?;
            let swap_uv = picture.format.chroma == VLC_CODEC_I420;
            self.backend.upload_surface_pixels(
                dx_render,
                &picture.pixels,
                picture.pitch,
                swap_uv,
            )?;
            dx_render
        } else {
            picture
                .opaque_surface
                .ok_or_else(|| VlcError::Generic("missing opaque D3D9 surface".into()))?
        };

        let mut picture_region = self.import_picture(surface)?;
        picture_region.width = picture.format.visible_width;
        picture_region.height = picture.format.visible_height;

        let subpicture_regions = match subpicture {
            Some(spu) => self.import_subpicture(spu),
            None => Vec::new(),
        };

        self.render_scene(&picture_region, &subpicture_regions)?;

        let old_regions = std::mem::replace(&mut self.d3dregion, subpicture_regions);
        self.delete_regions(old_regions);

        Ok(())
    }

    /// Presents the rendered backbuffer (`Swap` / `Display`).
    pub fn display(&mut self, _picture: Option<&Picture>) -> VlcResult<()> {
        if self.lost_not_ready {
            return Ok(());
        }
        let src = Rect {
            left: 0,
            right: self.cfg.display_width as i32,
            top: 0,
            bottom: self.cfg.display_height as i32,
        };
        self.backend.present(src)
    }

    /// Updates display dimensions (`SetDisplaySize`).
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.cfg.display_width = width;
        self.cfg.display_height = height;
        Ok(())
    }

    /// Marks the display placement as dirty (`PlacementChanged`).
    pub fn placement_changed(&mut self, place: VoutDisplayPlace) -> VlcResult<()> {
        self.place = place;
        self.place_changed = true;
        Ok(())
    }

    fn direct3d9_close(&mut self) {
        self.destroy_resources();
    }

    fn direct3d9_destroy(&mut self) {
        if let Some(proc_id) = self.processor.take() {
            self.backend.release_dxvahd_processor(proc_id);
        }
    }

    /// Closes and releases the Direct3D9 video output (`Close`).
    pub fn close(mut self) {
        self.direct3d9_close();
        self.direct3d9_destroy();
        self.opened = false;
    }
}

fn read_shader_file(path: &Path) -> VlcResult<String> {
    let mut file = File::open(path).map_err(|e| VlcError::Io(e.to_string()))?;
    let meta = file.metadata().map_err(|e| VlcError::Io(e.to_string()))?;
    if meta.len() as usize >= MAX_SHADER_FILE_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "shader file exceeds max size of {MAX_SHADER_FILE_SIZE} bytes"
        )));
    }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.read_to_end(&mut buf)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if buf.len() >= MAX_SHADER_FILE_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "shader file exceeds max size of {MAX_SHADER_FILE_SIZE} bytes"
        )));
    }
    String::from_utf8(buf).map_err(|e| VlcError::InvalidArg(e.to_string()))
}

// ============================================================================
// Software Reference Backend (useful for deterministic headless verification)
// ============================================================================

/// Lightweight safe in-memory Direct3D9 backend mirroring device state transitions,
/// surface/texture allocations, DXVA-HD negotiation, and draw calls.
#[derive(Debug, Default)]
pub struct InMemoryD3d9Backend {
    pub caps: D3d9Caps,
    pub vendor_id: u32,
    pub use_ex: bool,
    pub adapter_format: D3dFormatId,
    pub decoder_format: Option<D3dFormatId>,
    pub supported_formats: Vec<D3dFormatId>,
    pub supported_conversions: Vec<(D3dFormatId, D3dFormatId)>,
    pub cooperative_queue: Vec<CooperativeLevel>,
    pub has_d3dx: bool,
    pub builtin_shaders: Vec<BuiltinShader>,
    pub dxvahd_dev_caps: Option<DxvahdDevCaps>,

    pub next_id: u64,
    pub textures: HashMap<TextureId, (u32, u32, D3dFormatId, Vec<u8>)>,
    pub surfaces: HashMap<SurfaceId, (u32, u32, D3dFormatId, Vec<u8>)>,
    pub vertex_buffers: HashMap<VertexBufferId, [CustomVertex; 4]>,
    pub shaders: HashMap<PixelShaderId, String>,
    pub processors: HashMap<VideoProcessorId, DxvahdContentDesc>,
    pub render_states: Vec<RenderState>,
    pub draw_calls: u32,
    pub presents: u32,
    pub resets: u32,
    pub clears: u32,
    pub last_shader_constants: Option<(u32, [f32; 4])>,
}

impl InMemoryD3d9Backend {
    pub fn new() -> Self {
        Self {
            caps: D3d9Caps::default(),
            vendor_id: 0x8086,
            use_ex: true,
            adapter_format: D3DFMT_X8R8G8B8,
            decoder_format: None,
            supported_formats: vec![
                D3DFMT_YV12,
                D3DFMT_NV12,
                D3DFMT_X8R8G8B8,
                D3DFMT_A8R8G8B8,
                D3DFMT_A8B8G8R8,
            ],
            supported_conversions: vec![
                (D3DFMT_YV12, D3DFMT_X8R8G8B8),
                (D3DFMT_NV12, D3DFMT_X8R8G8B8),
                (D3DFMT_X8R8G8B8, D3DFMT_X8R8G8B8),
                (D3DFMT_A8R8G8B8, D3DFMT_X8R8G8B8),
            ],
            cooperative_queue: Vec::new(),
            has_d3dx: true,
            builtin_shaders: vec![
                BuiltinShader {
                    name: "Invert",
                    code: "sampler2D s0; float4 main(float2 uv:TEXCOORD0):COLOR{return 1-tex2D(s0,uv);}",
                },
                BuiltinShader {
                    name: "Grayscale",
                    code: "sampler2D s0; float4 main(float2 uv:TEXCOORD0):COLOR{return tex2D(s0,uv);}",
                },
            ],
            dxvahd_dev_caps: None,
            next_id: 1,
            textures: HashMap::new(),
            surfaces: HashMap::new(),
            vertex_buffers: HashMap::new(),
            shaders: HashMap::new(),
            processors: HashMap::new(),
            render_states: Vec::new(),
            draw_calls: 0,
            presents: 0,
            resets: 0,
            clears: 0,
            last_shader_constants: None,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl Direct3d9Backend for InMemoryD3d9Backend {
    fn caps(&self) -> D3d9Caps {
        self.caps
    }

    fn vendor_id(&self) -> u32 {
        self.vendor_id
    }

    fn use_ex(&self) -> bool {
        self.use_ex
    }

    fn decoder_format(&self) -> Option<D3dFormatId> {
        self.decoder_format
    }

    fn adapter_display_mode(&self) -> VlcResult<D3dFormatId> {
        Ok(self.adapter_format)
    }

    fn check_device_format(
        &self,
        _adapter_format: D3dFormatId,
        _usage_dynamic: bool,
        _is_texture: bool,
        check_format: D3dFormatId,
    ) -> bool {
        self.supported_formats.contains(&check_format)
    }

    fn check_device_format_conversion(
        &self,
        src_format: D3dFormatId,
        dst_format: D3dFormatId,
    ) -> bool {
        self.supported_conversions
            .contains(&(src_format, dst_format))
    }

    fn test_cooperative_level(&mut self) -> CooperativeLevel {
        if self.cooperative_queue.is_empty() {
            CooperativeLevel::Ok
        } else {
            self.cooperative_queue.remove(0)
        }
    }

    fn reset_device(&mut self) -> VlcResult<()> {
        self.resets += 1;
        Ok(())
    }

    fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        _usage: TextureUsage,
        format: D3dFormatId,
    ) -> VlcResult<TextureId> {
        let id = TextureId(self.alloc_id());
        self.textures.insert(id, (width, height, format, Vec::new()));
        Ok(id)
    }

    fn release_texture(&mut self, texture: TextureId) {
        self.textures.remove(&texture);
    }

    fn texture_surface_level0(&mut self, texture: TextureId) -> VlcResult<SurfaceId> {
        let (w, h, fmt) = self
            .textures
            .get(&texture)
            .map(|(w, h, fmt, _)| (*w, *h, *fmt))
            .ok_or(VlcError::NoObj)?;
        let surf_id = SurfaceId(self.alloc_id());
        self.surfaces.insert(surf_id, (w, h, fmt, Vec::new()));
        Ok(surf_id)
    }

    fn upload_texture_bgra(
        &mut self,
        texture: TextureId,
        width: u32,
        height: u32,
        bgra_pixels: &[u8],
    ) -> VlcResult<()> {
        let entry = self
            .textures
            .get_mut(&texture)
            .ok_or(VlcError::NoObj)?;
        entry.0 = width;
        entry.1 = height;
        entry.3 = bgra_pixels.to_vec();
        Ok(())
    }

    fn create_offscreen_surface(
        &mut self,
        width: u32,
        height: u32,
        format: D3dFormatId,
    ) -> VlcResult<SurfaceId> {
        let id = SurfaceId(self.alloc_id());
        self.surfaces.insert(id, (width, height, format, Vec::new()));
        Ok(id)
    }

    fn release_surface(&mut self, surface: SurfaceId) {
        self.surfaces.remove(&surface);
    }

    fn upload_surface_pixels(
        &mut self,
        surface: SurfaceId,
        pixels: &[u8],
        _pitch: usize,
        _swap_uv: bool,
    ) -> VlcResult<()> {
        let entry = self.surfaces.get_mut(&surface).ok_or(VlcError::NoObj)?;
        entry.3 = pixels.to_vec();
        Ok(())
    }

    fn surface_desc(&self, surface: SurfaceId) -> VlcResult<(u32, u32, D3dFormatId)> {
        let (w, h, f, _) = self.surfaces.get(&surface).ok_or(VlcError::NoObj)?;
        Ok((*w, *h, *f))
    }

    fn stretch_rect(
        &mut self,
        src: SurfaceId,
        _src_rect: Rect,
        dst: SurfaceId,
        _dst_rect: Rect,
        _filter: D3dTextureFilter,
    ) -> VlcResult<()> {
        if !self.surfaces.contains_key(&src) || !self.surfaces.contains_key(&dst) {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    fn create_vertex_buffer(&mut self, _byte_len: usize, _fvf: u32) -> VlcResult<VertexBufferId> {
        let id = VertexBufferId(self.alloc_id());
        self.vertex_buffers.insert(id, [CustomVertex::default(); 4]);
        Ok(id)
    }

    fn release_vertex_buffer(&mut self, vb: VertexBufferId) {
        self.vertex_buffers.remove(&vb);
    }

    fn write_vertex_buffer(
        &mut self,
        vb: VertexBufferId,
        vertices: &[CustomVertex; 4],
    ) -> VlcResult<()> {
        let entry = self.vertex_buffers.get_mut(&vb).ok_or(VlcError::NoObj)?;
        *entry = *vertices;
        Ok(())
    }

    fn set_fvf(&mut self, _fvf: u32) -> VlcResult<()> {
        Ok(())
    }

    fn set_sampler_clamp(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn set_sampler_filter(&mut self, _min_filter: D3dTextureFilter, _mag_filter: D3dTextureFilter) {}

    fn set_render_state(&mut self, state: RenderState) {
        self.render_states.push(state);
    }

    fn set_default_texture_stages(&mut self) {}

    fn clear(&mut self, _color_xrgb: u32) -> VlcResult<()> {
        self.clears += 1;
        Ok(())
    }

    fn begin_scene(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn end_scene(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn set_stream_source(&mut self, _vb: VertexBufferId, _stride: usize) -> VlcResult<()> {
        Ok(())
    }

    fn set_texture(&mut self, _texture: TextureId) -> VlcResult<()> {
        Ok(())
    }

    fn set_pixel_shader(&mut self, _shader: Option<PixelShaderId>) -> VlcResult<()> {
        Ok(())
    }

    fn set_pixel_shader_constant_f(&mut self, reg: u32, data: [f32; 4]) -> VlcResult<()> {
        self.last_shader_constants = Some((reg, data));
        Ok(())
    }

    fn draw_triangle_fan(&mut self, _primitive_count: u32) -> VlcResult<()> {
        self.draw_calls += 1;
        Ok(())
    }

    fn has_d3dx_library(&self) -> bool {
        self.has_d3dx
    }

    fn builtin_shaders(&self) -> &[BuiltinShader] {
        &self.builtin_shaders
    }

    fn compile_pixel_shader(&mut self, source: &str) -> VlcResult<PixelShaderId> {
        let id = PixelShaderId(self.alloc_id());
        self.shaders.insert(id, source.to_string());
        Ok(id)
    }

    fn release_pixel_shader(&mut self, shader: PixelShaderId) {
        self.shaders.remove(&shader);
    }

    fn dxvahd_caps(&self, _desc: &DxvahdContentDesc) -> VlcResult<DxvahdDevCaps> {
        self.dxvahd_dev_caps
            .clone()
            .ok_or_else(|| VlcError::Unsupported("DXVA-HD unavailable".into()))
    }

    fn create_dxvahd_processor(&mut self, desc: &DxvahdContentDesc) -> VlcResult<VideoProcessorId> {
        let id = VideoProcessorId(self.alloc_id());
        self.processors.insert(id, *desc);
        Ok(id)
    }

    fn release_dxvahd_processor(&mut self, proc_id: VideoProcessorId) {
        self.processors.remove(&proc_id);
    }

    fn dxvahd_set_input(
        &mut self,
        proc_id: VideoProcessorId,
        _format: D3dFormatId,
        _colorspace: DxvahdInputColorSpace,
        _src_rect: Rect,
        _dst_rect: Rect,
    ) -> VlcResult<()> {
        if !self.processors.contains_key(&proc_id) {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    fn dxvahd_set_output_colorspace(
        &mut self,
        proc_id: VideoProcessorId,
        _colorspace: DxvahdOutputColorSpace,
    ) -> VlcResult<()> {
        if !self.processors.contains_key(&proc_id) {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    fn dxvahd_process_blt(
        &mut self,
        proc_id: VideoProcessorId,
        src: SurfaceId,
        dst: SurfaceId,
    ) -> VlcResult<()> {
        if !self.processors.contains_key(&proc_id)
            || !self.surfaces.contains_key(&src)
            || !self.surfaces.contains_key(&dst)
        {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    fn update_output(&mut self, _render_cfg: &VideoRenderCfg) -> VlcResult<VideoOutputCfg> {
        Ok(VideoOutputCfg {
            d3d9_format: self.adapter_format,
            full_range: true,
            colorspace: ColorSpace::Bt709,
            primaries: ColorPrimaries::Bt709,
            transfer: TransferFunc::Srgb,
            orientation: VideoOrientation::Normal,
        })
    }

    fn start_end_rendering(&mut self, _enter: bool) -> bool {
        true
    }

    fn present(&mut self, _src_rect: Rect) -> VlcResult<()> {
        self.presents += 1;
        Ok(())
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_and_vertex_setup_matches_direct3d9_geometry() {
        assert_eq!(orientation_vertex_order(VideoOrientation::Normal), [0, 1, 2, 3]);
        assert_eq!(orientation_vertex_order(VideoOrientation::Rotated180), [2, 3, 0, 1]);
        assert_eq!(orientation_vertex_order(VideoOrientation::Rotated90), [1, 2, 3, 0]);

        let full_tex = Rect {
            left: 0,
            top: 0,
            right: 200,
            bottom: 100,
        };
        let fmt = VideoFormat {
            x_offset: 20,
            y_offset: 10,
            visible_width: 100,
            visible_height: 50,
            ..Default::default()
        };
        let place = VoutDisplayPlace {
            x: 10,
            y: 20,
            width: 640,
            height: 480,
        };

        let verts = direct3d9_setup_vertices(
            &full_tex,
            &fmt,
            &place,
            128,
            VideoOrientation::Rotated180,
        );

        // Vertex 0 maps to bottom-right display corner (index 2: 650, 500) minus 0.5f.
        assert_eq!(verts[0].x, 649.5);
        assert_eq!(verts[0].y, 499.5);
        assert!((verts[0].tu - 0.1).abs() < 1e-6);
        assert!((verts[0].tv - 0.1).abs() < 1e-6);
        assert!((verts[2].tu - 0.6).abs() < 1e-6);
        assert!((verts[2].tv - 0.6).abs() < 1e-6);
        assert_eq!(verts[0].diffuse, d3d_color_argb(128, 255, 255, 255));
        assert_eq!(verts[0].rhw, 1.0);
    }

    #[test]
    fn format_table_and_odd_dimension_fallback_behavior() {
        assert_eq!(
            find_buffer_format(D3DFMT_X8R8G8B8).map(|f| f.vlc_chroma),
            Some(VLC_CODEC_BGRX)
        );
        assert_eq!(compute_render_cfg_bitdepth(VLC_CODEC_D3D9_OPAQUE), 8);
        assert_eq!(compute_render_cfg_bitdepth(VLC_CODEC_D3D9_OPAQUE_10B), 10);
        assert_eq!(even_dimension_ceil(1919), 1920);
        assert_eq!(even_dimension_ceil(1080), 1080);

        let backend = InMemoryD3d9Backend::new();
        let cfg = VoutDisplayCfg::default();
        // Odd visible dimensions must disable hardware YUV pass and fall back to RGB.
        let odd_source = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 641,
            height: 480,
            visible_width: 641,
            visible_height: 480,
            ..Default::default()
        };
        let display = Direct3d9Display::open(
            backend,
            cfg,
            odd_source,
            VoutDisplayPlace {
                x: 0,
                y: 0,
                width: 641,
                height: 480,
            },
        )
        .expect("RGB fallback should succeed for odd dimensions");

        assert_eq!(display.fmt.chroma, VLC_CODEC_BGRX);
        assert_eq!(display.texture_width, 642);
        assert_eq!(display.texture_height, 480);
        display.close();
    }

    #[test]
    fn prepare_display_subpicture_cache_and_device_reset_lifecycle() {
        let mut backend = InMemoryD3d9Backend::new();
        backend.supported_formats.retain(|&f| f != D3DFMT_A8B8G8R8);
        backend.cooperative_queue = vec![
            CooperativeLevel::Ok,
            CooperativeLevel::DeviceLost,
            CooperativeLevel::DeviceNotReset,
            CooperativeLevel::Ok,
        ];

        let cfg = VoutDisplayCfg {
            display_width: 1280,
            display_height: 720,
            shader_name: "Invert".into(),
            ..Default::default()
        };
        let source = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 640,
            height: 360,
            visible_width: 640,
            visible_height: 360,
            ..Default::default()
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };

        let mut display = Direct3d9Display::open(backend, cfg, source.clone(), place).unwrap();
        assert_eq!(display.info.subpicture_chromas, D3D_SUBPICTURE_CHROMAS);
        assert!(display.d3dx_shader.is_some());

        let pic = Picture {
            format: source,
            pixels: vec![0x80; 640 * 360],
            pitch: 640,
            opaque_surface: None,
        };
        let spu = RenderSubpicture {
            regions: vec![SubpictureRegionRendered {
                format: VideoFormat {
                    chroma: VLC_CODEC_RGBA,
                    width: 2,
                    height: 1,
                    visible_width: 2,
                    visible_height: 1,
                    ..Default::default()
                },
                pixels: vec![10, 20, 30, 255, 40, 50, 60, 128],
                pitch: 8,
                place: VoutDisplayPlace {
                    x: 0,
                    y: 0,
                    width: 2,
                    height: 1,
                },
                alpha: 255,
            }],
        };

        // 1) Normal prepare + display
        display.prepare(&pic, Some(&spu), VLC_TICK_0).unwrap();
        assert_eq!(display.backend.draw_calls, 2);
        assert_eq!(
            display.backend.last_shader_constants,
            Some((0, [640.0, 360.0, 0.0, 0.0]))
        );
        // Subpicture format fell back to A8R8G8B8, verify R<->B swap happened.
        let spu_tex = display.d3dregion[0].texture.unwrap();
        assert_eq!(display.backend.textures[&spu_tex].3, vec![30, 20, 10, 255, 60, 50, 40, 128]);
        display.display(Some(&pic)).unwrap();
        assert_eq!(display.backend.presents, 1);

        // 2) DeviceLost suppresses display
        display.prepare(&pic, None, VLC_TICK_0 + 1).unwrap();
        assert!(display.lost_not_ready);
        display.display(Some(&pic)).unwrap();
        assert_eq!(display.backend.presents, 1);

        // 3) DeviceNotReset triggers reset and clears lost_not_ready
        display.prepare(&pic, None, VLC_TICK_0 + 2).unwrap();
        assert_eq!(display.backend.resets, 1);
        assert!(!display.lost_not_ready);

        // 4) Normal again with cached subpicture reuse
        display.prepare(&pic, Some(&spu), VLC_TICK_0 + 3).unwrap();
        display.display(Some(&pic)).unwrap();
        assert_eq!(display.backend.presents, 2);

        display.close();
    }

    #[test]
    fn shader_candidates_and_enumeration_match_upstream() {
        let candidates = direct3d9_load_shader_library_candidates();
        assert_eq!(candidates.len(), 20);
        assert_eq!(candidates.first().map(String::as_str), Some("D3dx9_43.dll"));
        assert_eq!(candidates.last().map(String::as_str), Some("D3dx9_24.dll"));

        let backend = InMemoryD3d9Backend::new();
        let (values, descs) = list_shaders(backend.builtin_shaders());
        assert_eq!(values, vec!["Invert", "Grayscale", SELECTED_SHADER_FILE]);
        assert_eq!(values, descs);
    }
}
