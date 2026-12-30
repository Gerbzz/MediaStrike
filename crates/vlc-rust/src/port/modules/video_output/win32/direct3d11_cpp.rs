//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/direct3d11.cpp`.
//!
//! Upstream source: `modules/video_output/win32/direct3d11.cpp`
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Copyright (C) 2014-2021 VLC authors and VideoLAN
//! Original authors: Martell Malone, Steve Lhomme, Alexandre Janniaux.

#![allow(clippy::too_many_arguments)]

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream VLC module help and configuration strings.
pub const D3D11_HELP: &str = "Recommended video output for Windows 8 and later versions";
pub const HW_BLENDING_TEXT: &str = "Use hardware blending support";
pub const HW_BLENDING_LONGTEXT: &str =
    "Try to use hardware acceleration for subtitle/OSD blending.";

pub const UPSCALE_MODE_TEXT: &str = "Video Upscaling Mode";
pub const UPSCALE_MODE_LONGTEXT: &str = "Select the upscaling mode for video.";

pub const PPSZ_UPSCALE_MODE: [&str; 4] = ["linear", "point", "processor", "super"];
pub const PPSZ_UPSCALE_MODE_TEXT: [&str; 4] = [
    "Linear Sampler",
    "Point Sampler",
    "Video Processor",
    "Super Resolution",
];

pub const HDR_MODE_TEXT: &str = "HDR Output Mode";
pub const HDR_MODE_LONGTEXT: &str = "Use HDR output even if the source is SDR.";

pub const PPSZ_HDR_MODE: [&str; 4] = ["auto", "never", "always", "generate"];
pub const PPSZ_HDR_MODE_TEXT: [&str; 4] = [
    "Auto",
    "Never out HDR",
    "Always output HDR",
    "Generate HDR from SDR",
];

pub const MODULE_SHORTNAME: &str = "Direct3D11";
pub const MODULE_DESCRIPTION: &str = "Direct3D11 video output";
pub const DISPLAY_SHORTCUT: &str = "direct3d11";
pub const DISPLAY_CAPABILITY: i32 = 300;
pub const DRAWABLE_SHORTCUT: &str = "d3d11drawable";
pub const DRAWABLE_CAPABILITY: i32 = 0;

pub const CFG_HW_BLENDING: &str = "direct3d11-hw-blending";
pub const CFG_UPSCALE_MODE: &str = "d3d11-upscale-mode";
pub const CFG_HDR_MODE: &str = "d3d11-hdr-mode";
pub const VOUT_TITLE: &str = "VLC media player";

/// Shared D3D11 / DXGI shader constants from `d3d_shaders.h` and `dxgi_fmt.h`.
pub const DEFAULT_BRIGHTNESS: u32 = 100;
pub const DEFAULT_SRGB_BRIGHTNESS: u32 = 100;
pub const MAX_HLG_BRIGHTNESS: u32 = 1000;
pub const MAX_PQ_BRIGHTNESS: u32 = 10000;

pub const DXGI_MAX_SHADER_VIEW: usize = 4;
pub const DXGI_MAX_RENDER_TARGET: usize = 2;
pub const KNOWN_DXGI_INDEX: usize = 0;
pub const PICTURE_PLANE_MAX: usize = 5;

pub const DXGI_RGB_FORMAT: u32 = 1 << 0;
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

pub const DXGI_CHROMA_CPU: u32 = 1;
pub const DXGI_CHROMA_GPU: u32 = 2;

pub const D3D11_FORMAT_SUPPORT_SHADER_LOAD: u32 = 1 << 0;
pub const D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_INPUT: u32 = 1 << 1;
pub const D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT: u32 = 1 << 2;
pub const D3D11_FORMAT_SUPPORT_BLENDABLE: u32 = 1 << 3;
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x8;

/// Common VLC FourCC constants referenced by `direct3d11.cpp`.
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DXBG");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"R10L");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Upscaling mode (`enum d3d11_upscale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11Upscale {
    #[default]
    LinearSampler = 0,
    PointSampler = 1,
    VideoProcessor = 2,
    SuperResolution = 3,
}

impl D3d11Upscale {
    pub fn as_str(self) -> &'static str {
        PPSZ_UPSCALE_MODE[self as usize]
    }

    pub fn label(self) -> &'static str {
        PPSZ_UPSCALE_MODE_TEXT[self as usize]
    }

    pub fn parse(mode: &str) -> Result<Self, &'static str> {
        match mode {
            "linear" => Ok(Self::LinearSampler),
            "point" => Ok(Self::PointSampler),
            "processor" => Ok(Self::VideoProcessor),
            "super" => Ok(Self::SuperResolution),
            _ => Err("unknown upscale mode, using linear sampler"),
        }
    }
}

/// HDR output mode (`enum d3d11_hdr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3d11Hdr {
    #[default]
    Auto = 0,
    Never = 1,
    Always = 2,
    Fake = 3,
}

impl D3d11Hdr {
    pub fn as_str(self) -> &'static str {
        PPSZ_HDR_MODE[self as usize]
    }

    pub fn label(self) -> &'static str {
        PPSZ_HDR_MODE_TEXT[self as usize]
    }
}

/// Mirrors `HdrModeFromString` from `direct3d11.cpp`.
pub fn hdr_mode_from_string(logger: Option<&mut Vec<String>>, hdr: &str) -> D3d11Hdr {
    match hdr {
        "auto" => D3d11Hdr::Auto,
        "never" => D3d11Hdr::Never,
        "always" => D3d11Hdr::Always,
        "generate" => D3d11Hdr::Fake,
        _ => {
            if let Some(log) = logger {
                log.push(format!("warning: unknown HDR mode {hdr}, using auto mode"));
            }
            D3d11Hdr::Auto
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R10G10B10A2Unorm,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    R16G16B16A16Float,
    Nv12,
    P010,
    Other(u32),
}

impl DxgiFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "DXGI_FORMAT_UNKNOWN",
            Self::R10G10B10A2Unorm => "DXGI_FORMAT_R10G10B10A2_UNORM",
            Self::R8G8B8A8Unorm => "DXGI_FORMAT_R8G8B8A8_UNORM",
            Self::B8G8R8A8Unorm => "DXGI_FORMAT_B8G8R8A8_UNORM",
            Self::R16G16B16A16Float => "DXGI_FORMAT_R16G16B16A16_FLOAT",
            Self::Nv12 => "DXGI_FORMAT_NV12",
            Self::P010 => "DXGI_FORMAT_P010",
            Self::Other(_) => "DXGI_FORMAT_OTHER",
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiColorSpace {
    #[default]
    RgbFullG22NoneP709,
    RgbFullG2084NoneP2020,
    Other(u32),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    SmpteSt2084,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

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

/// Computes the relative transform between source and target orientations.
pub fn video_format_get_transform(
    src: VideoOrientation,
    dst: VideoOrientation,
) -> VideoTransform {
    if src == dst {
        return VideoTransform::Identity;
    }
    match (src, dst) {
        (VideoOrientation::Normal, VideoOrientation::Rotated90) => VideoTransform::R90,
        (VideoOrientation::Normal, VideoOrientation::Rotated180) => VideoTransform::R180,
        (VideoOrientation::Normal, VideoOrientation::Rotated270) => VideoTransform::R270,
        (VideoOrientation::Normal, VideoOrientation::HFlipped) => VideoTransform::HFlip,
        (VideoOrientation::Normal, VideoOrientation::VFlipped) => VideoTransform::VFlip,
        (VideoOrientation::Normal, VideoOrientation::Transposed) => VideoTransform::Transpose,
        (VideoOrientation::Normal, VideoOrientation::AntiTransposed) => {
            VideoTransform::AntiTranspose
        }
        (VideoOrientation::Rotated180, VideoOrientation::Normal) => VideoTransform::R180,
        (VideoOrientation::Rotated90, VideoOrientation::Normal) => VideoTransform::R270,
        (VideoOrientation::Rotated270, VideoOrientation::Normal) => VideoTransform::R90,
        (VideoOrientation::HFlipped, VideoOrientation::Normal) => VideoTransform::HFlip,
        (VideoOrientation::VFlipped, VideoOrientation::Normal) => VideoTransform::VFlip,
        (VideoOrientation::Transposed, VideoOrientation::Normal) => VideoTransform::Transpose,
        (VideoOrientation::AntiTransposed, VideoOrientation::Normal) => {
            VideoTransform::AntiTranspose
        }
        _ => VideoTransform::Identity,
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Hwnd,
    Dcomp,
    Dummy,
    Other,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn vout_display_place_equals(a: &VoutDisplayPlace, b: &VoutDisplayPlace) -> bool {
    a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringMetadata {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LightingMetadata {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: ColorPrimaries,
    pub space: ColorSpace,
    pub transfer: TransferFunc,
    pub color_range: ColorRange,
    pub orientation: VideoOrientation,
    pub mastering: MasteringMetadata,
    pub lighting: LightingMetadata,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneDesc {
    pub w_num: u8,
    pub w_den: u8,
    pub h_num: u8,
    pub h_den: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_bits: u8,
    pub pixel_size: u8,
    pub planes: [ChromaPlaneDesc; PICTURE_PLANE_MAX],
}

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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DisplayInfo {
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub color: ColorSpace,
    pub full_range: bool,
    pub luminance_peak: u32,
    pub pixel_format: Option<D3dFormat>,
    pub orientation: VideoOrientation,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3d11Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PicturePlane {
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub pixels: Vec<u8>,
}

/// Pure-Rust equivalent of VLC `plane_CopyPixels`.
pub fn plane_copy_pixels(dst: &mut PicturePlane, src: &PicturePlane) {
    let lines = dst.visible_lines.min(src.visible_lines).min(dst.lines).min(src.lines);
    let bytes_per_line = dst.visible_pitch.min(src.visible_pitch);
    for line in 0..lines {
        let dst_off = line.saturating_mul(dst.pitch);
        let src_off = line.saturating_mul(src.pitch);
        if dst_off + bytes_per_line <= dst.pixels.len()
            && src_off + bytes_per_line <= src.pixels.len()
        {
            dst.pixels[dst_off..dst_off + bytes_per_line]
                .copy_from_slice(&src.pixels[src_off..src_off + bytes_per_line]);
        }
    }
}

pub type TextureHandle = u64;
pub type ShaderResourceViewHandle = u64;
pub type RenderTargetViewHandle = u64;
pub type ProcessorInputHandle = u64;
pub type ProcessorOutputHandle = u64;
pub type PixelShaderHandle = u64;
pub type VertexShaderHandle = u64;

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureSysD3d11 {
    pub texture: [Option<TextureHandle>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<ProcessorInputHandle>,
    pub processor_output: Option<ProcessorOutputHandle>,
    pub render_src: [Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: Option<u64>,
    pub own_handle: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub d3d11_sys: Option<PictureSysD3d11>,
    pub region_quad: Option<Box<D3d11Quad>>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            planes: Vec::new(),
            d3d11_sys: None,
            region_quad: None,
        }
    }

    pub fn update_planes(&mut self, data: Vec<u8>, pitch: usize) {
        if self.planes.is_empty() {
            self.planes.push(PicturePlane {
                pitch,
                lines: self.format.height as usize,
                visible_pitch: pitch,
                visible_lines: self.format.visible_height as usize,
                pixels: data,
            });
        } else {
            self.planes[0].pitch = pitch;
            self.planes[0].pixels = data;
        }
    }

    pub fn copy_pixels(&mut self, src: &Picture) {
        let count = self.planes.len().min(src.planes.len());
        for i in 0..count {
            plane_copy_pixels(&mut self.planes[i], &src.planes[i]);
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dQuadGeneric {
    pub texture_format: Option<D3dFormat>,
    pub vertex_count: u32,
    pub vertex_stride: u32,
    pub index_count: u32,
    pub projection: ProjectionMode,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct D3d11Quad {
    pub pic_sys: PictureSysD3d11,
    pub generic: D3dQuadGeneric,
    pub quad_fmt: VideoFormat,
    pub resource_count: u32,
    pub has_viewpoint_shader_constant: bool,
    pub pixel_shaders: [Option<PixelShaderHandle>; DXGI_MAX_RENDER_TARGET],
    pub crop_viewport: [D3d11Viewport; DXGI_MAX_RENDER_TARGET],
    pub opacity: f32,
    pub luminance_scale: f32,
    pub transform: VideoTransform,
    pub viewpoint: VlcViewpoint,
    pub display_aspect: f32,
}

impl D3d11Quad {
    pub fn reset(&mut self) {
        self.pic_sys = PictureSysD3d11::default();
        self.generic = D3dQuadGeneric::default();
        self.quad_fmt = VideoFormat::default();
        self.resource_count = 0;
        self.has_viewpoint_shader_constant = false;
        self.pixel_shaders = [None; DXGI_MAX_RENDER_TARGET];
        self.crop_viewport = [D3d11Viewport::default(); DXGI_MAX_RENDER_TARGET];
        self.opacity = 1.0;
        self.luminance_scale = 1.0;
        self.transform = VideoTransform::Identity;
        self.viewpoint = VlcViewpoint::default();
        self.display_aspect = 1.0;
    }

    pub fn update_viewport(&mut self, place: &VoutDisplayPlace, display_fmt: Option<&D3dFormat>) {
        let mut vw = place.width as f32;
        let mut vh = place.height as f32;
        if let Some(fmt) = display_fmt {
            if fmt.width_denominator > 1 && fmt.height_denominator > 1 {
                vw = place.width as f32;
                vh = place.height as f32;
            }
        }
        self.crop_viewport[0] = D3d11Viewport {
            top_left_x: place.x as f32,
            top_left_y: place.y as f32,
            width: vw,
            height: vh,
            min_depth: 0.0,
            max_depth: 1.0,
        };
        if let Some(fmt) = display_fmt {
            if fmt.width_denominator > 1 || fmt.height_denominator > 1 {
                let w_div = fmt.width_denominator.max(1) as f32;
                let h_div = fmt.height_denominator.max(1) as f32;
                self.crop_viewport[1] = D3d11Viewport {
                    top_left_x: place.x as f32 / w_div,
                    top_left_y: place.y as f32 / h_div,
                    width: vw / w_div,
                    height: vh / h_div,
                    min_depth: 0.0,
                    max_depth: 1.0,
                };
            }
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11VertexShader {
    pub handle: Option<VertexShaderHandle>,
    pub is_flat: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11GpuFence {
    pub initialized: bool,
    pub fence_value: u64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OldFeatureProcessor {
    pub has_d3dviddev: bool,
    pub has_d3dvidctx: bool,
    pub has_enumerator: bool,
    pub has_processor: bool,
    pub output_view: Option<ProcessorOutputHandle>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibVlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u8,
    pub full_range: bool,
    pub primaries: ColorPrimaries,
    pub colorspace: ColorSpace,
    pub transfer: TransferFunc,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibVlcVideoOutputCfg {
    pub dxgi_format: DxgiFormat,
    pub full_range: bool,
    pub colorspace: ColorSpace,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub orientation: VideoOrientation,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibVlcVideoFrameHdr10Metadata {
    pub green_primary: [u16; 2],
    pub blue_primary: [u16; 2],
    pub red_primary: [u16; 2],
    pub white_point: [u16; 2],
    pub max_mastering_luminance: u32,
    pub min_mastering_luminance: u32,
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibVlcVideoMetadataType {
    FrameHdr10,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureRegionRendered {
    pub picture: Picture,
    pub place: VoutDisplayPlace,
    pub alpha: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayConfig {
    pub window_type: VlcWindowType,
    pub display_width: u32,
    pub display_height: u32,
    pub projection: ProjectionMode,
    pub viewpoint: VlcViewpoint,
}

impl Default for VoutDisplayConfig {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            display_width: 1920,
            display_height: 1080,
            projection: ProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: Vec<VlcFourcc>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VoutDisplayContext {
    pub cfg: VoutDisplayConfig,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub info: VoutDisplayInfo,
    pub force: bool,
    pub window_title: String,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<String>,
}

impl VoutDisplayContext {
    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn var_inherit_bool(&self, name: &str, default: bool) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            _ => default,
        }
    }

    pub fn var_inherit_integer(&self, name: &str, default: i64) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => default,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub format: DxgiFormat,
    pub bind_flags: u32,
}

/// Checks whether a chroma is one of VLC's hardware D3D11 opaque formats.
pub fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_D3D11_OPAQUE
        || chroma == VLC_CODEC_D3D11_OPAQUE_10B
        || chroma == VLC_CODEC_D3D11_OPAQUE_RGBA
        || chroma == VLC_CODEC_D3D11_OPAQUE_BGRA
        || chroma == VLC_CODEC_D3D11_OPAQUE_ALPHA
}

/// Checks whether a chroma is an NVDEC hardware opaque format.
pub fn is_nvdec_opaque(chroma: VlcFourcc) -> bool {
    let b = chroma.to_bytes();
    &b[..3] == b"NVD"
}

/// Maps NVDEC opaque chroma to its underlying VLC CPU chroma.
pub fn nvdec_to_vlc_chroma(chroma: VlcFourcc) -> VlcFourcc {
    match &chroma.to_bytes() {
        b"NVD8" => VLC_CODEC_NV12,
        b"NVD0" => VLC_CODEC_P010,
        _ => chroma,
    }
}

/// Checks whether a chroma is a YUV format.
pub fn vlc_fourcc_is_yuv(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_NV12
        || chroma == VLC_CODEC_P010
        || chroma == VLC_CODEC_I420
        || chroma == VLC_CODEC_YUVA
        || chroma == VLC_CODEC_YUV422A
        || chroma == VLC_CODEC_YUV420A
        || chroma == VLC_CODEC_VUYA
        || chroma == VLC_CODEC_YUVA_444_10L
        || chroma == VLC_CODEC_YUVA_444_10B
        || chroma == VLC_CODEC_YUVA_444_12L
        || chroma == VLC_CODEC_YUVA_444_12B
}

/// Maps a `DxgiFormat` to its equivalent VLC FourCC.
pub fn dxgi_format_fourcc(format: DxgiFormat) -> VlcFourcc {
    match format {
        DxgiFormat::Nv12 => VLC_CODEC_NV12,
        DxgiFormat::P010 => VLC_CODEC_P010,
        DxgiFormat::R8G8B8A8Unorm => VLC_CODEC_RGBA,
        DxgiFormat::B8G8R8A8Unorm => VLC_CODEC_BGRA,
        DxgiFormat::R10G10B10A2Unorm => VLC_CODEC_RGBA10LE,
        DxgiFormat::R16G16B16A16Float => VLC_CODEC_RGBA64,
        DxgiFormat::Unknown | DxgiFormat::Other(_) => VlcFourcc::default(),
    }
}

/// Returns fallback chromas for software formats when direct selection fails.
pub fn vlc_fourcc_get_fallback(chroma: VlcFourcc) -> Vec<VlcFourcc> {
    if vlc_fourcc_is_yuv(chroma) {
        vec![chroma, VLC_CODEC_NV12, VLC_CODEC_I420, VLC_CODEC_RGBA, VLC_CODEC_BGRA]
    } else {
        vec![chroma, VLC_CODEC_RGBA, VLC_CODEC_BGRA]
    }
}

/// Returns chroma plane/bit-depth metadata mirroring `vlc_fourcc_GetChromaDescription`.
pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    let p1 = ChromaPlaneDesc {
        w_num: 1,
        w_den: 1,
        h_num: 1,
        h_den: 1,
    };
    let p2 = ChromaPlaneDesc {
        w_num: 1,
        w_den: 2,
        h_num: 1,
        h_den: 2,
    };
    let empty = ChromaPlaneDesc {
        w_num: 0,
        w_den: 1,
        h_num: 0,
        h_den: 1,
    };
    if chroma == VLC_CODEC_RGBA
        || chroma == VLC_CODEC_BGRA
        || chroma == VLC_CODEC_ARGB
        || chroma == VLC_CODEC_ABGR
        || chroma == VLC_CODEC_YUVA
        || chroma == VLC_CODEC_VUYA
    {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_bits: 32,
            pixel_size: 4,
            planes: [p1, empty, empty, empty, empty],
        })
    } else if chroma == VLC_CODEC_RGBA10LE {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_bits: 32,
            pixel_size: 4,
            planes: [p1, empty, empty, empty, empty],
        })
    } else if chroma == VLC_CODEC_RGBA64 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_bits: 64,
            pixel_size: 8,
            planes: [p1, empty, empty, empty, empty],
        })
    } else if chroma == VLC_CODEC_NV12 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_bits: 8,
            pixel_size: 1,
            planes: [p1, p2, empty, empty, empty],
        })
    } else if chroma == VLC_CODEC_P010 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_bits: 10,
            pixel_size: 2,
            planes: [p1, p2, empty, empty, empty],
        })
    } else if chroma == VLC_CODEC_I420 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_bits: 8,
            pixel_size: 1,
            planes: [p1, p2, p2, empty, empty],
        })
    } else {
        None
    }
}

/// Abstract D3D11/DXGI/Swapchain/Shader backend trait replacing raw COM & LibVLC callbacks.
pub trait D3d11Backend {
    fn lock_device(&mut self);
    fn unlock_device(&mut self);

    fn device_supports_format(&self, format: DxgiFormat, support_flags: u32) -> bool;
    fn render_format(
        &self,
        opaque: DxgiFormat,
        alpha: DxgiFormat,
        gpu_based: bool,
    ) -> Option<D3dFormat>;
    fn find_d3d11_format(
        &self,
        src_chroma: VlcFourcc,
        rgb_yuv: u32,
        bits_per_channel: u8,
        width_denominator: u8,
        height_denominator: u8,
        alpha_bits: u8,
        chroma_origin: u32,
        support_flags: u32,
    ) -> Option<D3dFormat>;

    fn update_output(&mut self, cfg: &LibVlcVideoRenderCfg) -> Option<LibVlcVideoOutputCfg>;
    fn swap(&mut self);
    fn start_end_rendering(&mut self, enter: bool) -> bool;
    fn send_metadata(
        &mut self,
        meta_type: LibVlcVideoMetadataType,
        hdr10: &LibVlcVideoFrameHdr10Metadata,
    );
    fn select_render_plane(&mut self, plane: usize) -> (bool, Option<RenderTargetViewHandle>);

    fn primary_output_colorspace(&self) -> Option<DxgiColorSpace>;
    fn create_tonemapper(&mut self, fmt: &VideoFormat) -> bool;
    fn destroy_tonemapper(&mut self);
    fn tonemapper_process(&mut self, pic_sys: &PictureSysD3d11) -> VlcResult<()>;
    fn tonemapper_output(&self) -> PictureSysD3d11;

    fn create_upscaler(
        &mut self,
        chroma: VlcFourcc,
        super_res: bool,
        texture_format: &mut Option<D3dFormat>,
    ) -> bool;
    fn destroy_upscaler(&mut self);
    fn upscaler_update(
        &mut self,
        source: &VideoFormat,
        quad_fmt: &VideoFormat,
        display_width: u32,
        display_height: u32,
        place: &VoutDisplayPlace,
    );
    fn upscaler_used(&self) -> bool;
    fn upscaler_size(&self) -> (u32, u32);
    fn upscaler_scale(&mut self, pic_sys: &PictureSysD3d11) -> VlcResult<()>;
    fn upscaler_srv(&self) -> [Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW];

    fn setup_video_processor(&mut self, fmt: &VideoFormat) -> VlcResult<OldFeatureProcessor>;
    fn create_processor_input(&mut self, pic_sys: &mut PictureSysD3d11) -> VlcResult<()>;
    fn create_processor_output(&mut self, texture: TextureHandle) -> VlcResult<ProcessorOutputHandle>;
    fn video_processor_blt(
        &mut self,
        input: ProcessorInputHandle,
        output: ProcessorOutputHandle,
    );

    fn allocate_textures(
        &mut self,
        fmt: &D3dFormat,
        video_fmt: &VideoFormat,
        planes: &mut Vec<PicturePlane>,
    ) -> VlcResult<[Option<TextureHandle>; DXGI_MAX_SHADER_VIEW]>;
    fn allocate_resource_view(
        &mut self,
        fmt: &D3dFormat,
        textures: &[Option<TextureHandle>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
    ) -> VlcResult<[Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW]>;
    fn texture_desc(&self, texture: TextureHandle) -> Option<Texture2dDesc>;
    fn map_texture(&mut self, texture: TextureHandle) -> VlcResult<Vec<u8>>;
    fn unmap_texture(&mut self, texture: TextureHandle, data: &[u8]);
    fn copy_subresource_region(
        &mut self,
        dst: TextureHandle,
        src: TextureHandle,
        slice_index: u32,
        width: u32,
        height: u32,
    );

    fn compile_and_set_quad_pixel_shader(
        &mut self,
        display: &DisplayInfo,
        transfer: TransferFunc,
        src_full_range: bool,
        sharp: bool,
        quad: &mut D3d11Quad,
    ) -> VlcResult<()>;
    fn compile_vertex_shader(&mut self, flat: bool) -> VlcResult<D3d11VertexShader>;
    fn allocate_and_setup_quad(
        &mut self,
        projection: ProjectionMode,
        quad_fmt: &VideoFormat,
        quad: &mut D3d11Quad,
        display: &DisplayInfo,
    ) -> VlcResult<()>;
    fn update_quad_position(&mut self, quad: &mut D3d11Quad, transform: VideoTransform) -> bool;
    fn update_quad_opacity(&mut self, quad: &mut D3d11Quad, opacity: f32);
    fn update_quad_luminance_scale(&mut self, quad: &mut D3d11Quad, scale: f32);
    fn update_viewpoint(&mut self, quad: &mut D3d11Quad, viewpoint: &VlcViewpoint, aspect: f32);
    fn render_quad(
        &mut self,
        quad: &D3d11Quad,
        vshader: &D3d11VertexShader,
        render_src: &[Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW],
        target_view: Option<RenderTargetViewHandle>,
    );

    fn init_fence(&mut self, fence: &mut D3d11GpuFence) -> VlcResult<()>;
    fn wait_fence(&mut self, fence: &mut D3d11GpuFence) -> u64;
    fn release_fence(&mut self, fence: &mut D3d11GpuFence);
    fn format_luminance(&self, fmt: &VideoFormat) -> f32;
}

/// Core Direct3D11 video output state (`vout_display_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplaySys {
    pub window_initialized: bool,
    pub place_changed: bool,
    pub log_level: i64,
    pub display: DisplayInfo,
    pub has_local_d3d_dev: bool,
    pub using_local_swapchain: bool,
    pub has_external_callbacks: bool,
    pub pic_quad: D3d11Quad,
    pub fence: D3d11GpuFence,
    pub use_staging_texture: bool,
    pub staging_sys: PictureSysD3d11,
    pub staging_planes: Vec<PicturePlane>,
    pub old_feature: OldFeatureProcessor,
    pub projection_mode: ProjectionMode,
    pub projection_vshader: D3d11VertexShader,
    pub flat_vshader: D3d11VertexShader,
    pub subpicture_chromas: [VlcFourcc; 2],
    pub region_quad: D3d11Quad,
    pub d3dregions: Vec<Option<Picture>>,
    pub upscale_mode: D3d11Upscale,
    pub scale_proc_active: bool,
    pub scale_place: VoutDisplayPlace,
    pub hdr_mode: D3d11Hdr,
    pub tonemap_proc_active: bool,
    pub opened: bool,
}

/// Direct3D11 video output driver porting all entry points and helpers of `direct3d11.cpp`.
pub struct Direct3D11Vout<B: D3d11Backend> {
    pub vd: VoutDisplayContext,
    pub sys: VoutDisplaySys,
    pub vctx: Option<D3d11VideoContext>,
    pub backend: B,
    pub last_hdr10_metadata: Option<LibVlcVideoFrameHdr10Metadata>,
    pub rendered_quad_count: usize,
}

impl<B: D3d11Backend> Direct3D11Vout<B> {
    pub fn new(vd: VoutDisplayContext, vctx: Option<D3d11VideoContext>, backend: B) -> Self {
        Self {
            vd,
            sys: VoutDisplaySys {
                log_level: 1,
                ..VoutDisplaySys::default()
            },
            vctx,
            backend,
            last_hdr10_metadata: None,
            rendered_quad_count: 0,
        }
    }

    /// Mirrors `OpenDisplay`.
    pub fn open_display(&mut self, fmtp: &mut VideoFormat) -> VlcResult<()> {
        if self.vd.cfg.window_type != VlcWindowType::Hwnd
            && self.vd.cfg.window_type != VlcWindowType::Dcomp
        {
            return Err(VlcError::Unsupported(
                "window type is neither HWND nor DComp".to_string(),
            ));
        }
        self.open_generic(fmtp)
    }

    /// Mirrors `OpenDrawable`.
    pub fn open_drawable(&mut self, fmtp: &mut VideoFormat) -> VlcResult<()> {
        if self.vd.cfg.window_type != VlcWindowType::Dummy {
            return Err(VlcError::Unsupported(
                "drawable output requires dummy window".to_string(),
            ));
        }
        self.open_generic(fmtp)
    }

    /// Mirrors `OpenGeneric`.
    pub fn open_generic(&mut self, fmtp: &mut VideoFormat) -> VlcResult<()> {
        let hdr_str = self
            .vd
            .var_inherit_string(CFG_HDR_MODE)
            .unwrap_or("auto")
            .to_string();
        self.sys.hdr_mode = hdr_mode_from_string(Some(&mut self.vd.logs), &hdr_str);

        if self.vctx.is_none() {
            self.sys.has_local_d3d_dev = true;
        }
        self.sys.projection_mode = self.vd.cfg.projection;

        self.init_tonemap_processor();

        if !self.sys.has_external_callbacks {
            if self.vd.cfg.window_type == VlcWindowType::Hwnd {
                self.sys.window_initialized = true;
            }
            self.sys.using_local_swapchain = true;
        }

        if let Err(err) = self.direct3d11_open(fmtp) {
            self.vd
                .logs
                .push("error: Direct3D11 could not be opened".to_string());
            self.close();
            return Err(err);
        }

        self.vd.window_title = format!("{VOUT_TITLE} (Direct3D11 output)");
        self.vd
            .logs
            .push("dbg: Direct3D11 display adapter successfully initialized".to_string());

        if self.vd.var_inherit_bool(CFG_HW_BLENDING, true) {
            if let Some(ref tex_fmt) = self.sys.region_quad.generic.texture_format {
                self.sys.subpicture_chromas = [tex_fmt.fourcc, VlcFourcc::default()];
                self.vd.info.subpicture_chromas = vec![tex_fmt.fourcc];
            } else {
                self.vd.info.subpicture_chromas.clear();
            }
        } else {
            self.vd.info.subpicture_chromas.clear();
        }

        self.sys.opened = true;
        self.vd
            .logs
            .push("dbg: Direct3D11 Open Succeeded".to_string());
        Ok(())
    }

    /// Mirrors `Close`.
    pub fn close(&mut self) {
        self.sys.window_initialized = false;
        self.direct3d11_close();
        self.sys.opened = false;
    }

    /// Mirrors `Direct3D11Open`.
    pub fn direct3d11_open(&mut self, fmtp: &mut VideoFormat) -> VlcResult<()> {
        let mut fmt = self.vd.source.clone();
        self.sys.pic_quad.quad_fmt = fmt.clone();

        let vctx_snapshot = self.vctx.clone();
        let mut err = self.setup_output_format(&mut fmt, vctx_snapshot.as_ref(), true);
        if err.is_err() {
            if !is_d3d11_opaque(self.vd.source.chroma) && self.vd.force {
                let fallbacks = vlc_fourcc_get_fallback(self.vd.source.chroma);
                for candidate in fallbacks {
                    if candidate == self.vd.source.chroma {
                        continue;
                    }
                    fmt.chroma = candidate;
                    err = self.setup_output_format(&mut fmt, None, true);
                    if err.is_ok() {
                        break;
                    }
                }
            }
            if let Err(e) = err {
                if self.sys.using_local_swapchain {
                    self.sys.using_local_swapchain = false;
                }
                return Err(e);
            }
        }

        if !is_d3d11_opaque(fmt.chroma) {
            if let Some(ref tex_fmt) = self.sys.pic_quad.generic.texture_format {
                self.sys.pic_quad.quad_fmt.chroma = tex_fmt.fourcc;
            }
        }

        if let Some(ref tex_fmt) = self.sys.pic_quad.generic.texture_format {
            if tex_fmt.height_denominator != 1 || tex_fmt.width_denominator != 1 {
                self.sys.pic_quad.quad_fmt.width = (self.sys.pic_quad.quad_fmt.width + 1) & !1;
                self.sys.pic_quad.quad_fmt.height = (self.sys.pic_quad.quad_fmt.height + 1) & !1;
            }
        }
        self.sys.pic_quad.generic.width = self.sys.pic_quad.quad_fmt.width;
        self.sys.pic_quad.generic.height = self.sys.pic_quad.quad_fmt.height;

        let upscale_str = self
            .vd
            .var_inherit_string(CFG_UPSCALE_MODE)
            .unwrap_or("linear")
            .to_string();
        match D3d11Upscale::parse(&upscale_str) {
            Ok(mode) => self.sys.upscale_mode = mode,
            Err(warn) => {
                self.vd
                    .logs
                    .push(format!("warn: {warn}: {upscale_str}"));
                self.sys.upscale_mode = D3d11Upscale::LinearSampler;
            }
        }

        self.init_scale_processor();

        self.sys.scale_place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: self.vd.cfg.display_width,
            height: self.vd.cfg.display_height,
        };
        self.sys.place_changed = true;

        let quad_fmt_copy = self.sys.pic_quad.quad_fmt.clone();
        self.update_display_format(&quad_fmt_copy)?;

        if let Err(e) = self.direct3d11_create_generic_resources() {
            self.vd
                .logs
                .push("error: Failed to allocate resources".to_string());
            if self.sys.using_local_swapchain {
                self.sys.using_local_swapchain = false;
            }
            return Err(e);
        }

        *fmtp = fmt;
        self.sys.log_level = self.vd.var_inherit_integer("verbose", 1);
        Ok(())
    }

    /// Mirrors `Direct3D11Close`.
    pub fn direct3d11_close(&mut self) {
        self.direct3d11_destroy_resources();
        if self.sys.using_local_swapchain {
            self.sys.using_local_swapchain = false;
        }
        self.sys.has_local_d3d_dev = false;
        self.vd
            .logs
            .push("dbg: Direct3D11 display adapter closed".to_string());
    }

    /// Mirrors `InitTonemapProcessor`.
    pub fn init_tonemap_processor(&mut self) {
        if self.sys.hdr_mode != D3d11Hdr::Fake {
            return;
        }
        let Some(cs) = self.backend.primary_output_colorspace() else {
            self.sys.hdr_mode = D3d11Hdr::Auto;
            return;
        };
        if cs != DxgiColorSpace::RgbFullG2084NoneP2020 {
            self.vd.logs.push("warn: not an HDR display".to_string());
            self.sys.hdr_mode = D3d11Hdr::Auto;
            return;
        }
        if self.backend.create_tonemapper(&self.vd.source) {
            self.sys.tonemap_proc_active = true;
            self.vd.logs.push("dbg: Using tonemapper".to_string());
        } else {
            self.sys.hdr_mode = D3d11Hdr::Auto;
            self.vd
                .logs
                .push("dbg: failed to create the tone mapper, using default HDR mode".to_string());
        }
    }

    /// Mirrors `InitScaleProcessor`.
    pub fn init_scale_processor(&mut self) {
        if self.sys.upscale_mode != D3d11Upscale::VideoProcessor
            && self.sys.upscale_mode != D3d11Upscale::SuperResolution
        {
            return;
        }
        let created = self.backend.create_upscaler(
            self.sys.pic_quad.quad_fmt.chroma,
            self.sys.upscale_mode == D3d11Upscale::SuperResolution,
            &mut self.sys.pic_quad.generic.texture_format,
        );
        if created {
            self.sys.scale_proc_active = true;
        } else {
            self.vd
                .logs
                .push("dbg: forcing linear sampler".to_string());
            self.sys.upscale_mode = D3d11Upscale::LinearSampler;
        }
        self.vd.logs.push(format!(
            "dbg: Using {} scaler",
            self.sys.upscale_mode.label()
        ));
    }

    /// Mirrors `GetDirectRenderingFormat`.
    pub fn get_direct_rendering_format(&self, src_chroma: VlcFourcc) -> Option<D3dFormat> {
        self.backend.find_d3d11_format(
            src_chroma,
            DXGI_RGB_FORMAT | DXGI_YUV_FORMAT,
            0,
            0,
            0,
            0,
            DXGI_CHROMA_CPU,
            D3D11_FORMAT_SUPPORT_SHADER_LOAD,
        )
    }

    /// Mirrors `GetDisplayFormatByDepth`.
    pub fn get_display_format_by_depth(
        &mut self,
        bit_depth: u8,
        width_denominator: u8,
        height_denominator: u8,
        alpha_bits: u8,
        from_processor: bool,
        rgb_yuv: u32,
    ) -> Option<D3dFormat> {
        let mut support_flags = D3D11_FORMAT_SUPPORT_SHADER_LOAD;
        let mut effective_alpha = alpha_bits;
        if from_processor {
            support_flags |= D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT;
            if effective_alpha == 0 {
                effective_alpha = 1;
            }
        }
        let res = self.backend.find_d3d11_format(
            VlcFourcc::default(),
            rgb_yuv,
            bit_depth,
            width_denominator.saturating_add(1),
            height_denominator.saturating_add(1),
            effective_alpha,
            if from_processor {
                DXGI_CHROMA_GPU
            } else {
                DXGI_CHROMA_CPU
            },
            support_flags,
        );
        if res.is_none() {
            self.vd.logs.push(format!(
                "dbg: No display format for {bit_depth}-bit {width_denominator}:{height_denominator}{}{}{}",
                if rgb_yuv & DXGI_YUV_FORMAT != 0 { " YUV" } else { "" },
                if rgb_yuv & DXGI_RGB_FORMAT != 0 { " RGB" } else { "" },
                if from_processor { " supporting video processor" } else { "" },
            ));
        }
        res
    }

    /// Mirrors `GetBlendableFormat`.
    pub fn get_blendable_format(&self, src_chroma: VlcFourcc) -> Option<D3dFormat> {
        self.backend.find_d3d11_format(
            src_chroma,
            DXGI_RGB_FORMAT | DXGI_YUV_FORMAT,
            0,
            0,
            0,
            8,
            DXGI_CHROMA_CPU,
            D3D11_FORMAT_SUPPORT_SHADER_LOAD | D3D11_FORMAT_SUPPORT_BLENDABLE,
        )
    }

    /// Mirrors `SelectOutputFormat`.
    pub fn select_output_format(
        &mut self,
        fmt: &VideoFormat,
        vctx: Option<&D3d11VideoContext>,
    ) -> Option<D3dFormat> {
        let mut allow_processor = false;

        if let Some(vtcx_sys) = vctx {
            if self
                .backend
                .device_supports_format(vtcx_sys.format, D3D11_FORMAT_SUPPORT_SHADER_LOAD)
            {
                if let Some(res) =
                    self.backend
                        .render_format(vtcx_sys.format, vtcx_sys.secondary, true)
                {
                    return Some(res);
                }
                self.vd.logs.push(format!(
                    "dbg: Unsupported rendering texture format {}/{}",
                    vtcx_sys.format.as_str(),
                    vtcx_sys.secondary.as_str()
                ));
            } else {
                self.vd.logs.push(format!(
                    "dbg: Texture format {} not supported by shaders",
                    vtcx_sys.format.as_str()
                ));
                if !self.backend.device_supports_format(
                    vtcx_sys.format,
                    D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_INPUT,
                ) {
                    self.vd.logs.push(format!(
                        "dbg: Texture format {} not supported in video processor",
                        vtcx_sys.format.as_str()
                    ));
                } else {
                    allow_processor = true;
                }
            }
        } else if let Some(res) = self.get_direct_rendering_format(fmt.chroma) {
            return Some(res);
        }

        self.vd.logs.push(format!(
            "dbg: Direct rendering not usable for {}",
            fmt.chroma
        ));

        let cpu_chroma = if is_d3d11_opaque(fmt.chroma) {
            vctx.map(|v| dxgi_format_fourcc(v.format))
                .unwrap_or(fmt.chroma)
        } else if is_nvdec_opaque(fmt.chroma) {
            nvdec_to_vlc_chroma(fmt.chroma)
        } else {
            fmt.chroma
        };

        let mut bits_per_channel: u8;
        let mut width_denominator: u8;
        let mut height_denominator: u8;
        let mut alpha_bits: u8 = 0;

        if let Some(p_format) = vlc_fourcc_get_chroma_description(cpu_chroma) {
            if p_format.plane_count == 0 {
                bits_per_channel = 8;
                width_denominator = 2;
                height_denominator = 2;
            } else {
                let div = if p_format.plane_count == 1 {
                    p_format.pixel_size.max(1)
                } else {
                    1
                };
                bits_per_channel = p_format.pixel_bits / div;
                width_denominator = 1;
                height_denominator = 1;
                for i in 0..p_format.plane_count {
                    if width_denominator < p_format.planes[i].w_den {
                        width_denominator = p_format.planes[i].w_den;
                    }
                    if height_denominator < p_format.planes[i].h_den {
                        height_denominator = p_format.planes[i].h_den;
                    }
                }
                if cpu_chroma == VLC_CODEC_YUVA
                    || cpu_chroma == VLC_CODEC_YUV422A
                    || cpu_chroma == VLC_CODEC_YUV420A
                    || cpu_chroma == VLC_CODEC_VUYA
                    || cpu_chroma == VLC_CODEC_RGBA
                    || cpu_chroma == VLC_CODEC_ARGB
                    || cpu_chroma == VLC_CODEC_BGRA
                    || cpu_chroma == VLC_CODEC_ABGR
                    || cpu_chroma == VLC_CODEC_D3D11_OPAQUE_RGBA
                    || cpu_chroma == VLC_CODEC_D3D11_OPAQUE_BGRA
                    || cpu_chroma == VLC_CODEC_D3D11_OPAQUE_ALPHA
                {
                    alpha_bits = 8;
                } else if cpu_chroma == VLC_CODEC_YUVA_444_10L
                    || cpu_chroma == VLC_CODEC_YUVA_444_10B
                {
                    alpha_bits = 10;
                } else if cpu_chroma == VLC_CODEC_RGBA10LE {
                    bits_per_channel = 10;
                    alpha_bits = 2;
                } else if cpu_chroma == VLC_CODEC_YUVA_444_12L
                    || cpu_chroma == VLC_CODEC_YUVA_444_12B
                {
                    alpha_bits = 12;
                } else if cpu_chroma == VLC_CODEC_RGBA64 {
                    alpha_bits = 16;
                }
            }
        } else {
            bits_per_channel = 8;
            width_denominator = 2;
            height_denominator = 2;
        }

        let is_rgb = !vlc_fourcc_is_yuv(fmt.chroma);
        if let Some(res) = self.get_display_format_by_depth(
            bits_per_channel,
            width_denominator,
            height_denominator,
            alpha_bits,
            allow_processor,
            if is_rgb {
                DXGI_RGB_FORMAT
            } else {
                DXGI_YUV_FORMAT
            },
        ) {
            return Some(res);
        }

        if let Some(res) = self.get_display_format_by_depth(
            bits_per_channel,
            width_denominator,
            height_denominator,
            alpha_bits,
            allow_processor,
            if is_rgb {
                DXGI_YUV_FORMAT
            } else {
                DXGI_RGB_FORMAT
            },
        ) {
            return Some(res);
        }

        if is_d3d11_opaque(fmt.chroma) {
            if let Some(res) = self.get_display_format_by_depth(
                0,
                0,
                0,
                0,
                true,
                DXGI_YUV_FORMAT | DXGI_RGB_FORMAT,
            ) {
                return Some(res);
            }
            if !self.vd.force {
                return None;
            }
        }

        self.get_display_format_by_depth(
            0,
            0,
            0,
            0,
            false,
            DXGI_YUV_FORMAT | DXGI_RGB_FORMAT,
        )
    }

    /// Mirrors `SetupOutputFormat`.
    pub fn setup_output_format(
        &mut self,
        fmt: &mut VideoFormat,
        vctx: Option<&D3d11VideoContext>,
        update_quad_fmt: bool,
    ) -> VlcResult<()> {
        let mut decoder_format: Option<D3dFormat> = None;

        if self.sys.hdr_mode == D3d11Hdr::Fake {
            if self.backend.device_supports_format(
                DxgiFormat::R10G10B10A2Unorm,
                D3D11_FORMAT_SUPPORT_SHADER_LOAD,
            ) {
                let render_fmt = self.backend.render_format(
                    DxgiFormat::R10G10B10A2Unorm,
                    DxgiFormat::Unknown,
                    true,
                );
                if let Some(ref rf) = render_fmt {
                    if update_quad_fmt {
                        self.sys.pic_quad.quad_fmt.chroma = rf.fourcc;
                        self.sys.pic_quad.quad_fmt.primaries = ColorPrimaries::Bt2020;
                        self.sys.pic_quad.quad_fmt.transfer = TransferFunc::SmpteSt2084;
                        self.sys.pic_quad.quad_fmt.space = ColorSpace::Bt2020;
                        self.sys.pic_quad.quad_fmt.color_range = ColorRange::Full;
                    }
                }
                self.sys.pic_quad.generic.texture_format = render_fmt;
            } else {
                self.vd
                    .logs
                    .push("error: Could not use R10G10B10A2 in shaders!".to_string());
                return Err(VlcError::Generic(
                    "Could not use R10G10B10A2 in shaders".to_string(),
                ));
            }
        } else {
            let quad_fmt_snapshot = self.sys.pic_quad.quad_fmt.clone();
            self.sys.pic_quad.generic.texture_format =
                self.select_output_format(&quad_fmt_snapshot, vctx);
        }

        let Some(selected_tex_fmt) = self.sys.pic_quad.generic.texture_format.clone() else {
            self.vd
                .logs
                .push("error: Could not get a suitable texture pixel format".to_string());
            return Err(VlcError::Generic(
                "Could not get a suitable texture pixel format".to_string(),
            ));
        };

        if let Some(vtcx_sys) = vctx {
            if selected_tex_fmt.format_texture != vtcx_sys.format
                && self.sys.hdr_mode != D3d11Hdr::Fake
            {
                decoder_format = self.backend.find_d3d11_format(
                    fmt.chroma,
                    DXGI_RGB_FORMAT | DXGI_YUV_FORMAT,
                    0,
                    0,
                    0,
                    0,
                    DXGI_CHROMA_GPU,
                    D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_INPUT,
                );
                self.sys.old_feature = self.backend.setup_video_processor(fmt)?;
            }
        }

        self.vd.logs.push(format!(
            "dbg: Using pixel format {} for chroma {}",
            selected_tex_fmt.name, fmt.chroma
        ));

        fmt.chroma = decoder_format
            .map(|d| d.fourcc)
            .unwrap_or(selected_tex_fmt.fourcc);

        self.sys.region_quad.generic.texture_format = self
            .get_blendable_format(VLC_CODEC_RGBA)
            .or_else(|| self.get_blendable_format(VLC_CODEC_BGRA));

        Ok(())
    }

    /// Mirrors `UpdateDisplayFormat`.
    pub fn update_display_format(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        let mut cfg = LibVlcVideoRenderCfg {
            width: self.vd.cfg.display_width,
            height: self.vd.cfg.display_height,
            ..LibVlcVideoRenderCfg::default()
        };

        if self.sys.hdr_mode == D3d11Hdr::Always || self.sys.hdr_mode == D3d11Hdr::Fake {
            cfg.bitdepth = 10;
            cfg.full_range = true;
            cfg.primaries = ColorPrimaries::Bt2020;
            cfg.colorspace = ColorSpace::Bt2020;
            cfg.transfer = TransferFunc::SmpteSt2084;
        } else if self.sys.hdr_mode == D3d11Hdr::Never {
            cfg.bitdepth = 8;
            cfg.full_range = true;
            cfg.primaries = ColorPrimaries::Bt709;
            cfg.colorspace = ColorSpace::Bt709;
            cfg.transfer = TransferFunc::Bt709;
        } else {
            cfg.bitdepth = if fmt.chroma == VLC_CODEC_D3D11_OPAQUE
                || fmt.chroma == VLC_CODEC_D3D11_OPAQUE_ALPHA
                || fmt.chroma == VLC_CODEC_D3D11_OPAQUE_RGBA
                || fmt.chroma == VLC_CODEC_D3D11_OPAQUE_BGRA
            {
                8
            } else if fmt.chroma == VLC_CODEC_RGBA10LE
                || fmt.chroma == VLC_CODEC_D3D11_OPAQUE_10B
            {
                10
            } else {
                match vlc_fourcc_get_chroma_description(fmt.chroma) {
                    None => 8,
                    Some(desc) => {
                        if desc.pixel_bits == 0 {
                            8
                        } else if desc.plane_count == 1 {
                            desc.pixel_bits / desc.pixel_size.max(1)
                        } else {
                            desc.pixel_bits
                        }
                    }
                }
            };
            cfg.full_range = self.sys.pic_quad.quad_fmt.color_range == ColorRange::Full
                || is_d3d11_opaque(self.sys.pic_quad.quad_fmt.chroma)
                || vlc_fourcc_is_yuv(self.sys.pic_quad.quad_fmt.chroma);
            cfg.primaries = self.sys.pic_quad.quad_fmt.primaries;
            cfg.colorspace = self.sys.pic_quad.quad_fmt.space;
            cfg.transfer = self.sys.pic_quad.quad_fmt.transfer;
        }

        let Some(out) = self.backend.update_output(&cfg) else {
            self.vd.logs.push(format!(
                "error: Failed to set format {}x{} {} bits on output",
                cfg.width, cfg.height, cfg.bitdepth
            ));
            return Err(VlcError::Generic(
                "Failed to set output format".to_string(),
            ));
        };

        if self.sys.upscale_mode == D3d11Upscale::VideoProcessor
            || self.sys.upscale_mode == D3d11Upscale::SuperResolution
        {
            self.backend.upscaler_update(
                &self.vd.source,
                &self.sys.pic_quad.quad_fmt,
                self.vd.cfg.display_width,
                self.vd.cfg.display_height,
                &self.vd.place,
            );
            if self.sys.scale_proc_active && self.backend.upscaler_used() {
                let (w, h) = self.backend.upscaler_size();
                self.sys.pic_quad.quad_fmt.width = w;
                self.sys.pic_quad.quad_fmt.height = h;
                self.sys.pic_quad.quad_fmt.x_offset = 0;
                self.sys.pic_quad.quad_fmt.y_offset = 0;
                self.sys.pic_quad.quad_fmt.visible_width = w;
                self.sys.pic_quad.quad_fmt.visible_height = h;
                self.sys.pic_quad.generic.width = w;
                self.sys.pic_quad.generic.height = h;

                let before_place = self.sys.scale_place;
                self.sys.scale_place = VoutDisplayPlace {
                    x: 0,
                    y: 0,
                    width: w,
                    height: h,
                };
                self.sys.place_changed |=
                    !vout_display_place_equals(&before_place, &self.sys.scale_place);
            }
        }

        let pixel_format = self
            .backend
            .render_format(out.dxgi_format, DxgiFormat::Unknown, false);
        if pixel_format.is_none() {
            self.vd
                .logs
                .push("error: Could not find the output format.".to_string());
            return Err(VlcError::Generic(
                "Could not find the output format".to_string(),
            ));
        }

        let luminance_peak = match out.transfer {
            TransferFunc::Linear | TransferFunc::Srgb => DEFAULT_SRGB_BRIGHTNESS,
            TransferFunc::SmpteSt2084 => MAX_PQ_BRIGHTNESS,
            _ => DEFAULT_SRGB_BRIGHTNESS,
        };

        let new_display = DisplayInfo {
            pixel_format,
            color: out.colorspace,
            transfer: out.transfer,
            primaries: out.primaries,
            full_range: out.full_range,
            orientation: out.orientation,
            luminance_peak,
        };

        if self.sys.display.pixel_format.is_none() || self.sys.display != new_display {
            self.sys.display = new_display;
            self.direct3d11_create_format_resources(fmt)?;
        }

        Ok(())
    }

    /// Mirrors `UpdateSize`.
    pub fn update_size(&mut self) {
        self.vd.logs.push(format!(
            "dbg: Detected size change {}x{}",
            self.vd.cfg.display_width, self.vd.cfg.display_height
        ));

        let fmt_snapshot = self.vd.fmt.clone();
        let _ = self.update_display_format(&fmt_snapshot);

        let quad_place = if self.sys.scale_proc_active && self.backend.upscaler_used() {
            self.sys.scale_place
        } else {
            self.vd.place
        };
        let display_pixel_fmt = self.sys.display.pixel_format.clone();
        self.sys
            .pic_quad
            .update_viewport(&quad_place, display_pixel_fmt.as_ref());

        self.backend.lock_device();
        let transform =
            video_format_get_transform(self.vd.source.orientation, self.sys.display.orientation);
        self.backend
            .update_quad_position(&mut self.sys.pic_quad, transform);

        let aspect = if self.vd.cfg.display_height > 0 {
            self.vd.cfg.display_width as f32 / self.vd.cfg.display_height as f32
        } else {
            1.0
        };
        self.backend.update_viewpoint(
            &mut self.sys.pic_quad,
            &self.vd.cfg.viewpoint,
            aspect,
        );
        self.backend.unlock_device();

        self.sys.place_changed = false;
    }

    /// Mirrors `SetViewpoint`.
    pub fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) -> VlcResult<()> {
        if self.sys.pic_quad.has_viewpoint_shader_constant {
            self.backend.lock_device();
            let aspect = if self.vd.cfg.display_height > 0 {
                self.vd.cfg.display_width as f32 / self.vd.cfg.display_height as f32
            } else {
                1.0
            };
            self.backend
                .update_viewpoint(&mut self.sys.pic_quad, viewpoint, aspect);
            self.backend.unlock_device();
        }
        Ok(())
    }

    /// Mirrors `ChangeSourceProjection`.
    pub fn change_source_projection(&mut self, projection: ProjectionMode) -> VlcResult<()> {
        self.sys.projection_mode = projection;
        let src_snapshot = self.vd.source.clone();
        self.direct3d11_create_format_resources(&src_snapshot)
    }

    /// Mirrors `UpdateFormat`.
    pub fn update_format(
        &mut self,
        fmtp: &VideoFormat,
        vctx: Option<&D3d11VideoContext>,
    ) -> VlcResult<()> {
        let old_texture_format = self.sys.pic_quad.generic.texture_format.clone();
        let old_quad_fmt = self.sys.pic_quad.quad_fmt.clone();

        let mut fmt = fmtp.clone();
        self.sys.pic_quad.quad_fmt = fmt.clone();

        self.setup_output_format(&mut fmt, vctx, true)?;

        if fmt.chroma != fmtp.chroma {
            self.vd.logs.push(format!(
                "warn: Could not update format, the display changed the requested chroma from {} to {}",
                fmtp.chroma, fmt.chroma
            ));
            self.sys.pic_quad.generic.texture_format = old_texture_format;
            self.sys.pic_quad.quad_fmt = old_quad_fmt;
            return Err(VlcError::Generic("Requested chroma changed".to_string()));
        }

        let quad_fmt_snapshot = self.sys.pic_quad.quad_fmt.clone();
        self.update_display_format(&quad_fmt_snapshot)?;
        self.direct3d11_create_format_resources(&fmt)
    }

    /// Mirrors `PlacementChanged`.
    pub fn placement_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        self.update_source(true)
    }

    /// Mirrors `AspectChanged`.
    pub fn aspect_changed(&mut self, _source: &VideoFormat) -> VlcResult<()> {
        self.update_source(false)
    }

    /// Mirrors `SetDisplaySize`.
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let mut use_scaler = false;
        if self.sys.upscale_mode == D3d11Upscale::VideoProcessor
            || self.sys.upscale_mode == D3d11Upscale::SuperResolution
        {
            self.backend.upscaler_update(
                &self.vd.source,
                &self.sys.pic_quad.quad_fmt,
                width,
                height,
                &self.vd.place,
            );
            if self.sys.scale_proc_active && self.backend.upscaler_used() {
                let (w, h) = self.backend.upscaler_size();
                self.sys.pic_quad.quad_fmt.width = w;
                self.sys.pic_quad.quad_fmt.height = h;
                self.sys.pic_quad.quad_fmt.x_offset = 0;
                self.sys.pic_quad.quad_fmt.y_offset = 0;
                self.sys.pic_quad.quad_fmt.visible_width = w;
                self.sys.pic_quad.quad_fmt.visible_height = h;
                self.sys.pic_quad.generic.width = w;
                self.sys.pic_quad.generic.height = h;
                use_scaler = true;
            }
        }

        if !use_scaler {
            self.sys.pic_quad.quad_fmt.sar_num = self.vd.source.sar_num;
            self.sys.pic_quad.quad_fmt.sar_den = self.vd.source.sar_den;
            self.sys.pic_quad.quad_fmt.x_offset = self.vd.source.x_offset;
            self.sys.pic_quad.quad_fmt.y_offset = self.vd.source.y_offset;
            self.sys.pic_quad.quad_fmt.visible_width = self.vd.source.visible_width;
            self.sys.pic_quad.quad_fmt.visible_height = self.vd.source.visible_height;
        }

        if self.sys.place_changed {
            self.update_size();
        }
        Ok(())
    }

    /// Mirrors `UpdateSource`.
    pub fn update_source(&mut self, force_placement: bool) -> VlcResult<()> {
        let mut use_scaler = false;
        if self.sys.upscale_mode == D3d11Upscale::VideoProcessor
            || self.sys.upscale_mode == D3d11Upscale::SuperResolution
        {
            self.backend.upscaler_update(
                &self.vd.source,
                &self.sys.pic_quad.quad_fmt,
                self.vd.cfg.display_width,
                self.vd.cfg.display_height,
                &self.vd.place,
            );
            if self.sys.scale_proc_active && self.backend.upscaler_used() {
                let (w, h) = self.backend.upscaler_size();
                self.sys.pic_quad.quad_fmt.width = w;
                self.sys.pic_quad.quad_fmt.height = h;
                self.sys.pic_quad.quad_fmt.x_offset = 0;
                self.sys.pic_quad.quad_fmt.y_offset = 0;
                self.sys.pic_quad.quad_fmt.visible_width = w;
                self.sys.pic_quad.quad_fmt.visible_height = h;
                self.sys.pic_quad.generic.width = w;
                self.sys.pic_quad.generic.height = h;
                use_scaler = true;
            }
        }

        if !use_scaler {
            self.sys.pic_quad.quad_fmt.sar_num = self.vd.source.sar_num;
            self.sys.pic_quad.quad_fmt.sar_den = self.vd.source.sar_den;
            self.sys.pic_quad.quad_fmt.x_offset = self.vd.source.x_offset;
            self.sys.pic_quad.quad_fmt.y_offset = self.vd.source.y_offset;
            self.sys.pic_quad.quad_fmt.visible_width = self.vd.source.visible_width;
            self.sys.pic_quad.quad_fmt.visible_height = self.vd.source.visible_height;
        }

        if force_placement {
            self.sys.place_changed = true;
        }

        if use_scaler {
            let before_place = self.sys.scale_place;
            self.sys.scale_place = VoutDisplayPlace {
                x: 0,
                y: 0,
                width: self.sys.pic_quad.quad_fmt.width,
                height: self.sys.pic_quad.quad_fmt.height,
            };
            self.sys.place_changed |=
                !vout_display_place_equals(&before_place, &self.sys.scale_place);
        }

        if self.sys.place_changed {
            self.update_size();
        }
        Ok(())
    }

    /// Mirrors `UpdateStaging`.
    pub fn update_staging(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        if !self.sys.use_staging_texture {
            return Ok(());
        }

        let Some(tex_fmt) = self.sys.pic_quad.generic.texture_format.clone() else {
            return Err(VlcError::Generic("missing texture format".to_string()));
        };

        let mut texture_fmt = self.vd.source.clone();
        texture_fmt.width = self.sys.pic_quad.generic.width;
        texture_fmt.height = self.sys.pic_quad.generic.height;
        if !is_d3d11_opaque(fmt.chroma) {
            texture_fmt.chroma = tex_fmt.fourcc;
        }

        let textures = self.backend.allocate_textures(
            &tex_fmt,
            &texture_fmt,
            &mut self.sys.staging_planes,
        )?;
        let srvs = self
            .backend
            .allocate_resource_view(&tex_fmt, &textures, 0)?;

        self.sys.staging_sys.texture = textures;
        self.sys.staging_sys.render_src = srvs;

        if self.sys.old_feature.has_processor {
            if let Some(tex0) = textures[0] {
                let out_view = self.backend.create_processor_output(tex0)?;
                self.sys.old_feature.output_view = Some(out_view);
            } else {
                return Err(VlcError::Generic(
                    "missing staging texture 0 for processor output".to_string(),
                ));
            }
        }
        Ok(())
    }

    /// Mirrors `Direct3D11CreateFormatResources`.
    pub fn direct3d11_create_format_resources(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        if !self.sys.tonemap_proc_active && !is_d3d11_opaque(fmt.chroma) {
            self.sys.use_staging_texture = true;
        } else if self.sys.old_feature.has_d3dviddev {
            self.sys.use_staging_texture = true;
        } else {
            self.sys.use_staging_texture = false;
        }

        self.backend.compile_and_set_quad_pixel_shader(
            &self.sys.display,
            fmt.transfer,
            fmt.color_range == ColorRange::Full,
            self.sys.upscale_mode != D3d11Upscale::LinearSampler,
            &mut self.sys.pic_quad,
        )?;

        let quad_fmt = self.sys.pic_quad.quad_fmt.clone();
        self.backend.allocate_and_setup_quad(
            self.sys.projection_mode,
            &quad_fmt,
            &mut self.sys.pic_quad,
            &self.sys.display,
        )?;

        let transform =
            video_format_get_transform(quad_fmt.orientation, self.sys.display.orientation);
        if !self
            .backend
            .update_quad_position(&mut self.sys.pic_quad, transform)
        {
            return Err(VlcError::Generic(
                "Could not set quad picture position".to_string(),
            ));
        }

        if self.sys.projection_mode == ProjectionMode::Equirectangular
            || self.sys.projection_mode == ProjectionMode::CubemapLayoutStandard
        {
            let aspect = if self.vd.cfg.display_height > 0 {
                self.vd.cfg.display_width as f32 / self.vd.cfg.display_height as f32
            } else {
                1.0
            };
            self.backend.update_viewpoint(
                &mut self.sys.pic_quad,
                &self.vd.cfg.viewpoint,
                aspect,
            );
        }

        self.update_staging(fmt)
    }

    /// Mirrors `Direct3D11CreateGenericResources`.
    pub fn direct3d11_create_generic_resources(&mut self) -> VlcResult<()> {
        if self.backend.init_fence(&mut self.sys.fence).is_ok() {
            self.vd
                .logs
                .push("dbg: using GPU render fence".to_string());
        }

        if self.sys.region_quad.generic.texture_format.is_some() {
            self.backend.compile_and_set_quad_pixel_shader(
                &self.sys.display,
                TransferFunc::Srgb,
                true,
                true,
                &mut self.sys.region_quad,
            )?;
        }

        self.sys.flat_vshader = self.backend.compile_vertex_shader(true)?;
        self.sys.projection_vshader = self.backend.compile_vertex_shader(false)?;

        let quad_place = if self.sys.scale_proc_active && self.backend.upscaler_used() {
            self.sys.scale_place
        } else {
            self.vd.place
        };
        let display_fmt = self.sys.display.pixel_format.clone();
        self.sys
            .pic_quad
            .update_viewport(&quad_place, display_fmt.as_ref());

        let aspect = if self.vd.cfg.display_height > 0 {
            self.vd.cfg.display_width as f32 / self.vd.cfg.display_height as f32
        } else {
            1.0
        };
        self.backend.update_viewpoint(
            &mut self.sys.pic_quad,
            &self.vd.cfg.viewpoint,
            aspect,
        );

        self.vd
            .logs
            .push("dbg: Direct3D11 resources created".to_string());
        Ok(())
    }

    /// Mirrors `Direct3D11DestroyResources`.
    pub fn direct3d11_destroy_resources(&mut self) {
        if self.sys.tonemap_proc_active {
            self.backend.destroy_tonemapper();
            self.sys.tonemap_proc_active = false;
        }
        if self.sys.scale_proc_active {
            self.backend.destroy_upscaler();
            self.sys.scale_proc_active = false;
        }

        self.sys.pic_quad.reset();
        self.direct3d11_delete_regions();
        self.sys.region_quad.reset();
        self.sys.staging_sys = PictureSysD3d11::default();
        self.sys.staging_planes.clear();
        self.sys.flat_vshader = D3d11VertexShader::default();
        self.sys.projection_vshader = D3d11VertexShader::default();
        self.backend.release_fence(&mut self.sys.fence);
        self.vd
            .logs
            .push("dbg: Direct3D11 resources destroyed".to_string());
    }

    /// Mirrors `Direct3D11DeleteRegions`.
    pub fn direct3d11_delete_regions(&mut self) {
        self.sys.d3dregions.clear();
    }

    /// Mirrors `Direct3D11MapSubpicture`.
    pub fn direct3d11_map_subpicture(
        &mut self,
        subpicture: &RenderSubpicture,
    ) -> VlcResult<Vec<Option<Picture>>> {
        let Some(region_tex_fmt) = self.sys.region_quad.generic.texture_format.clone() else {
            return Err(VlcError::Generic("missing region texture format".to_string()));
        };

        let render_orientation =
            video_format_get_transform(VideoOrientation::Normal, self.sys.display.orientation);
        let mut regions: Vec<Option<Picture>> = vec![None; subpicture.regions.len()];

        for (i, r) in subpicture.regions.iter().enumerate() {
            if r.place.width == 0 || r.place.height == 0 {
                continue;
            }

            // Try to reuse a cached region texture with matching dimensions and format.
            for cache_slot in &mut self.sys.d3dregions {
                let matches = cache_slot.as_ref().is_some_and(|cache| {
                    cache.region_quad.as_ref().is_some_and(|q| {
                        q.pic_sys.texture[KNOWN_DXGI_INDEX]
                            .and_then(|t| self.backend.texture_desc(t))
                            .is_some_and(|desc| {
                                desc.format == region_tex_fmt.format_texture
                                    && desc.width == r.picture.format.width
                                    && desc.height == r.picture.format.height
                            })
                    })
                });
                if matches {
                    regions[i] = cache_slot.take();
                    break;
                }
            }

            let mut quad_picture = if let Some(existing) = regions[i].take() {
                let mut pic = existing;
                if let Some(ref mut q) = pic.region_quad {
                    q.quad_fmt = r.picture.format.clone();
                }
                pic
            } else {
                let mut d3dquad = Box::new(D3d11Quad::default());
                let mut dummy_planes = Vec::new();
                let Ok(textures) = self.backend.allocate_textures(
                    &region_tex_fmt,
                    &r.picture.format,
                    &mut dummy_planes,
                ) else {
                    continue;
                };
                d3dquad.pic_sys.texture = textures;

                let Ok(srvs) =
                    self.backend
                        .allocate_resource_view(&region_tex_fmt, &textures, 0)
                else {
                    continue;
                };
                d3dquad.pic_sys.render_src = srvs;
                d3dquad.quad_fmt = r.picture.format.clone();
                d3dquad.generic.width = r.picture.format.width;
                d3dquad.generic.height = r.picture.format.height;
                d3dquad.generic.texture_format = Some(region_tex_fmt.clone());

                if self
                    .backend
                    .allocate_and_setup_quad(
                        ProjectionMode::Rectangular,
                        &r.picture.format,
                        &mut d3dquad,
                        &self.sys.display,
                    )
                    .is_err()
                {
                    continue;
                }
                d3dquad.pixel_shaders = self.sys.region_quad.pixel_shaders;

                let mut no_crop = r.picture.format.clone();
                no_crop.x_offset = 0;
                no_crop.y_offset = 0;
                no_crop.visible_width = no_crop.width;
                no_crop.visible_height = no_crop.height;
                let mut pic = Picture::new(no_crop);
                pic.planes = r.picture.planes.clone();
                pic.region_quad = Some(d3dquad);
                pic
            };

            if let Some(tex) = quad_picture
                .region_quad
                .as_ref()
                .and_then(|q| q.pic_sys.texture[KNOWN_DXGI_INDEX])
            {
                if let Ok(mapped) = self.backend.map_texture(tex) {
                    let pitch = quad_picture
                        .planes
                        .first()
                        .map(|p| p.pitch)
                        .unwrap_or(mapped.len());
                    quad_picture.update_planes(mapped, pitch);
                    quad_picture.copy_pixels(&r.picture);
                    let unmap_bytes = quad_picture
                        .planes
                        .first()
                        .map(|p| p.pixels.as_slice())
                        .unwrap_or(&[]);
                    self.backend.unmap_texture(tex, unmap_bytes);
                } else {
                    continue;
                }
            }

            let mut render_place = r.place;
            match render_orientation {
                VideoTransform::R180 => {
                    render_place.y = self.vd.cfg.display_height as i32
                        - render_place.y
                        - render_place.height as i32;
                    render_place.x = self.vd.cfg.display_width as i32
                        - render_place.x
                        - render_place.width as i32;
                }
                VideoTransform::VFlip => {
                    render_place.y = self.vd.cfg.display_height as i32
                        - render_place.y
                        - render_place.height as i32;
                }
                VideoTransform::HFlip => {
                    render_place.x = self.vd.cfg.display_width as i32
                        - render_place.x
                        - render_place.width as i32;
                }
                _ => {}
            }

            let display_fmt = self.sys.display.pixel_format.clone();
            if let Some(ref mut quad) = quad_picture.region_quad {
                self.backend.update_quad_position(quad, render_orientation);
                quad.update_viewport(&render_place, display_fmt.as_ref());
                self.backend
                    .update_quad_opacity(quad, r.alpha as f32 / 255.0);
            }

            regions[i] = Some(quad_picture);
        }

        Ok(regions)
    }

    /// Mirrors `PreparePicture`.
    pub fn prepare_picture(
        &mut self,
        picture: &mut Picture,
        subpicture: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) {
        let format_tex = self
            .sys
            .pic_quad
            .generic
            .texture_format
            .as_ref()
            .map(|f| f.format_texture)
            .unwrap_or(DxgiFormat::Unknown);

        if format_tex == DxgiFormat::Unknown {
            let mut mapped_ok = true;
            let mut mapped_count = 0usize;
            for i in 0..picture.planes.len().min(self.sys.staging_planes.len()) {
                if let Some(tex) = self.sys.staging_sys.texture[i] {
                    if let Ok(buf) = self.backend.map_texture(tex) {
                        self.sys.staging_planes[i].pixels = buf;
                        mapped_count += 1;
                    } else {
                        for j in (0..mapped_count).rev() {
                            if let Some(prev_tex) = self.sys.staging_sys.texture[j] {
                                self.backend
                                    .unmap_texture(prev_tex, &self.sys.staging_planes[j].pixels);
                            }
                        }
                        mapped_ok = false;
                        break;
                    }
                }
            }
            if mapped_ok {
                for i in 0..picture.planes.len().min(self.sys.staging_planes.len()) {
                    plane_copy_pixels(&mut self.sys.staging_planes[i], &picture.planes[i]);
                }
                for i in 0..mapped_count {
                    if let Some(tex) = self.sys.staging_sys.texture[i] {
                        self.backend
                            .unmap_texture(tex, &self.sys.staging_planes[i].pixels);
                    }
                }
            }
        } else if !is_d3d11_opaque(picture.format.chroma) {
            if let Some(tex0) = self.sys.staging_sys.texture[0] {
                match self.backend.map_texture(tex0) {
                    Err(_) => {
                        self.vd.logs.push(format!(
                            "error: Failed to map the {} staging picture",
                            picture.format.chroma
                        ));
                    }
                    Ok(mut buf) => {
                        let mut offset = 0usize;
                        for i in 0..picture.planes.len().min(self.sys.staging_planes.len()) {
                            let plane_bytes = self.sys.staging_planes[i]
                                .pitch
                                .saturating_mul(self.sys.staging_planes[i].lines);
                            let end = (offset + plane_bytes).min(buf.len());
                            let mut slice_plane = self.sys.staging_planes[i].clone();
                            slice_plane.pixels = buf[offset..end].to_vec();
                            plane_copy_pixels(&mut slice_plane, &picture.planes[i]);
                            let copy_len = end.saturating_sub(offset);
                            buf[offset..end].copy_from_slice(&slice_plane.pixels[..copy_len]);
                            offset = end;
                        }
                        self.backend.unmap_texture(tex0, &buf);
                    }
                }
            }
        } else if let Some(ref mut p_sys) = picture.d3d11_sys {
            let mut src_desc = p_sys.texture[KNOWN_DXGI_INDEX]
                .and_then(|t| self.backend.texture_desc(t))
                .unwrap_or_default();

            if self.sys.tonemap_proc_active {
                if self.backend.tonemapper_process(p_sys).is_err() {
                    return;
                }
            } else if self.sys.scale_proc_active && self.backend.upscaler_used() {
                if self.backend.upscaler_scale(p_sys).is_err() {
                    return;
                }
                let (w, h) = self.backend.upscaler_size();
                src_desc.width = w;
                src_desc.height = h;
            } else if self.sys.use_staging_texture {
                if self.sys.old_feature.has_processor {
                    if p_sys.processor_input.is_none()
                        && self.backend.create_processor_input(p_sys).is_err()
                    {
                        self.vd
                            .logs
                            .push("error: fail to create upscaler input".to_string());
                    } else if let (Some(inp), Some(out)) =
                        (p_sys.processor_input, self.sys.old_feature.output_view)
                    {
                        self.backend.video_processor_blt(inp, out);
                    }
                } else if let (Some(dst), Some(src)) = (
                    self.sys.staging_sys.texture[KNOWN_DXGI_INDEX],
                    p_sys.texture[KNOWN_DXGI_INDEX],
                ) {
                    let tex_desc = self.backend.texture_desc(dst).unwrap_or_default();
                    let w = src_desc.width.min(tex_desc.width);
                    let h = src_desc.height.min(tex_desc.height);
                    self.backend.copy_subresource_region(
                        dst,
                        src,
                        p_sys.slice_index,
                        w,
                        h,
                    );
                }
            } else if self.sys.pic_quad.generic.height != src_desc.height
                || self.sys.pic_quad.generic.width != src_desc.width
            {
                self.sys.pic_quad.quad_fmt.width = src_desc.width;
                self.sys.pic_quad.quad_fmt.height = src_desc.height;
                self.sys.pic_quad.generic.width = src_desc.width;
                self.sys.pic_quad.generic.height = src_desc.height;
                self.update_size();
            }
        }

        if let Some(spu) = subpicture {
            if let Ok(regions) = self.direct3d11_map_subpicture(spu) {
                self.direct3d11_delete_regions();
                self.sys.d3dregions = regions;
            }
        }

        if picture.format.mastering.max_luminance != 0 {
            let fmt_lum = self.backend.format_luminance(&picture.format).max(1.0);
            let scale = self.sys.display.luminance_peak as f32 / fmt_lum;
            self.backend
                .update_quad_luminance_scale(&mut self.sys.pic_quad, scale);
        }

        let render_src = if self.sys.scale_proc_active && self.backend.upscaler_used() {
            self.backend.upscaler_srv()
        } else if self.sys.use_staging_texture {
            self.sys.staging_sys.render_src
        } else if self.sys.tonemap_proc_active {
            self.backend.tonemapper_output().render_src
        } else {
            picture
                .d3d11_sys
                .as_ref()
                .map(|s| s.render_src)
                .unwrap_or([None; DXGI_MAX_SHADER_VIEW])
        };

        let vshader = if self.sys.projection_mode == ProjectionMode::Rectangular {
            self.sys.flat_vshader.clone()
        } else {
            self.sys.projection_vshader.clone()
        };
        let (ok, target_view) = self.backend.select_render_plane(0);
        if ok {
            self.backend
                .render_quad(&self.sys.pic_quad, &vshader, &render_src, target_view);
            self.rendered_quad_count += 1;
        }

        if subpicture.is_some() {
            for region_opt in &self.sys.d3dregions {
                if let Some(region_pic) = region_opt {
                    if let Some(ref quad) = region_pic.region_quad {
                        let (r_ok, r_target) = self.backend.select_render_plane(0);
                        if r_ok {
                            self.backend.render_quad(
                                quad,
                                &self.sys.flat_vshader,
                                &quad.pic_sys.render_src,
                                r_target,
                            );
                            self.rendered_quad_count += 1;
                        }
                    }
                }
            }
        }

        let elapsed_ticks = self.backend.wait_fence(&mut self.sys.fence);
        if self.sys.log_level >= 4 {
            let elapsed_ms = ms_from_vlc_tick(elapsed_ticks as VlcTick);
            self.vd.logs.push(format!(
                "dbg: waited {elapsed_ms} ms for the render fence"
            ));
        }
    }

    /// Mirrors `Prepare`.
    pub fn prepare(
        &mut self,
        picture: &mut Picture,
        subpicture: Option<&RenderSubpicture>,
        date: VlcTick,
    ) {
        self.backend.lock_device();
        if self.backend.start_end_rendering(true) {
            if picture.format.mastering.max_luminance != 0 {
                let hdr10 = LibVlcVideoFrameHdr10Metadata {
                    green_primary: [
                        picture.format.mastering.primaries[0],
                        picture.format.mastering.primaries[1],
                    ],
                    blue_primary: [
                        picture.format.mastering.primaries[2],
                        picture.format.mastering.primaries[3],
                    ],
                    red_primary: [
                        picture.format.mastering.primaries[4],
                        picture.format.mastering.primaries[5],
                    ],
                    white_point: picture.format.mastering.white_point,
                    max_mastering_luminance: picture.format.mastering.max_luminance,
                    min_mastering_luminance: picture.format.mastering.min_luminance,
                    max_content_light_level: picture.format.lighting.max_cll,
                    max_frame_average_light_level: picture.format.lighting.max_fall,
                };
                self.last_hdr10_metadata = Some(hdr10);
                self.backend
                    .send_metadata(LibVlcVideoMetadataType::FrameHdr10, &hdr10);
            }

            self.prepare_picture(picture, subpicture, date);
            self.backend.start_end_rendering(false);
        }
        self.backend.unlock_device();
    }

    /// Mirrors `Display`.
    pub fn display(&mut self, _picture: &Picture) {
        self.backend.lock_device();
        self.backend.swap();
        self.backend.unlock_device();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBackend {
        swap_count: usize,
        locked: bool,
        hdr_output_colorspace: DxgiColorSpace,
        upscaler_enabled: bool,
        last_quad_opacity: f32,
        last_viewport: D3d11Viewport,
    }

    impl Default for TestBackend {
        fn default() -> Self {
            Self {
                swap_count: 0,
                locked: false,
                hdr_output_colorspace: DxgiColorSpace::RgbFullG22NoneP709,
                upscaler_enabled: false,
                last_quad_opacity: 1.0,
                last_viewport: D3d11Viewport::default(),
            }
        }
    }

    impl D3d11Backend for TestBackend {
        fn lock_device(&mut self) {
            self.locked = true;
        }
        fn unlock_device(&mut self) {
            self.locked = false;
        }
        fn device_supports_format(&self, _format: DxgiFormat, _support_flags: u32) -> bool {
            true
        }
        fn render_format(
            &self,
            opaque: DxgiFormat,
            _alpha: DxgiFormat,
            _gpu_based: bool,
        ) -> Option<D3dFormat> {
            Some(D3dFormat {
                name: opaque.as_str(),
                format_texture: opaque,
                alpha_texture: DxgiFormat::Unknown,
                fourcc: VLC_CODEC_RGBA,
                bits_per_channel: 8,
                width_denominator: 1,
                height_denominator: 1,
                bits_for_alpha: 8,
                resource_factor: 1,
                resource_format: [opaque, DxgiFormat::Unknown, DxgiFormat::Unknown, DxgiFormat::Unknown],
            })
        }
        fn find_d3d11_format(
            &self,
            _src_chroma: VlcFourcc,
            _rgb_yuv: u32,
            _bits_per_channel: u8,
            _width_denominator: u8,
            _height_denominator: u8,
            _alpha_bits: u8,
            _chroma_origin: u32,
            _support_flags: u32,
        ) -> Option<D3dFormat> {
            self.render_format(DxgiFormat::R8G8B8A8Unorm, DxgiFormat::Unknown, false)
        }
        fn update_output(&mut self, cfg: &LibVlcVideoRenderCfg) -> Option<LibVlcVideoOutputCfg> {
            Some(LibVlcVideoOutputCfg {
                dxgi_format: if cfg.bitdepth >= 10 {
                    DxgiFormat::R10G10B10A2Unorm
                } else {
                    DxgiFormat::R8G8B8A8Unorm
                },
                full_range: cfg.full_range,
                colorspace: cfg.colorspace,
                transfer: cfg.transfer,
                primaries: cfg.primaries,
                orientation: VideoOrientation::Normal,
            })
        }
        fn swap(&mut self) {
            self.swap_count += 1;
        }
        fn start_end_rendering(&mut self, _enter: bool) -> bool {
            true
        }
        fn send_metadata(
            &mut self,
            _meta_type: LibVlcVideoMetadataType,
            _hdr10: &LibVlcVideoFrameHdr10Metadata,
        ) {
        }
        fn select_render_plane(&mut self, plane: usize) -> (bool, Option<RenderTargetViewHandle>) {
            (plane == 0, None)
        }
        fn primary_output_colorspace(&self) -> Option<DxgiColorSpace> {
            Some(self.hdr_output_colorspace)
        }
        fn create_tonemapper(&mut self, _fmt: &VideoFormat) -> bool {
            true
        }
        fn destroy_tonemapper(&mut self) {}
        fn tonemapper_process(&mut self, _pic_sys: &PictureSysD3d11) -> VlcResult<()> {
            Ok(())
        }
        fn tonemapper_output(&self) -> PictureSysD3d11 {
            PictureSysD3d11::default()
        }
        fn create_upscaler(
            &mut self,
            _chroma: VlcFourcc,
            _super_res: bool,
            _texture_format: &mut Option<D3dFormat>,
        ) -> bool {
            self.upscaler_enabled
        }
        fn destroy_upscaler(&mut self) {}
        fn upscaler_update(
            &mut self,
            _source: &VideoFormat,
            _quad_fmt: &VideoFormat,
            _display_width: u32,
            _display_height: u32,
            _place: &VoutDisplayPlace,
        ) {
        }
        fn upscaler_used(&self) -> bool {
            self.upscaler_enabled
        }
        fn upscaler_size(&self) -> (u32, u32) {
            (3840, 2160)
        }
        fn upscaler_scale(&mut self, _pic_sys: &PictureSysD3d11) -> VlcResult<()> {
            Ok(())
        }
        fn upscaler_srv(&self) -> [Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW] {
            [Some(99), None, None, None]
        }
        fn setup_video_processor(&mut self, _fmt: &VideoFormat) -> VlcResult<OldFeatureProcessor> {
            Ok(OldFeatureProcessor::default())
        }
        fn create_processor_input(&mut self, _pic_sys: &mut PictureSysD3d11) -> VlcResult<()> {
            Ok(())
        }
        fn create_processor_output(
            &mut self,
            _texture: TextureHandle,
        ) -> VlcResult<ProcessorOutputHandle> {
            Ok(1)
        }
        fn video_processor_blt(
            &mut self,
            _input: ProcessorInputHandle,
            _output: ProcessorOutputHandle,
        ) {
        }
        fn allocate_textures(
            &mut self,
            _fmt: &D3dFormat,
            video_fmt: &VideoFormat,
            planes: &mut Vec<PicturePlane>,
        ) -> VlcResult<[Option<TextureHandle>; DXGI_MAX_SHADER_VIEW]> {
            let pitch = (video_fmt.width as usize).saturating_mul(4);
            let lines = video_fmt.height as usize;
            planes.clear();
            planes.push(PicturePlane {
                pitch,
                lines,
                visible_pitch: pitch,
                visible_lines: lines,
                pixels: vec![0u8; pitch.saturating_mul(lines)],
            });
            Ok([Some(1), None, None, None])
        }
        fn allocate_resource_view(
            &mut self,
            _fmt: &D3dFormat,
            _textures: &[Option<TextureHandle>; DXGI_MAX_SHADER_VIEW],
            _slice_index: u32,
        ) -> VlcResult<[Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW]> {
            Ok([Some(10), None, None, None])
        }
        fn texture_desc(&self, _texture: TextureHandle) -> Option<Texture2dDesc> {
            Some(Texture2dDesc {
                width: 64,
                height: 64,
                format: DxgiFormat::R8G8B8A8Unorm,
                bind_flags: D3D11_BIND_SHADER_RESOURCE,
            })
        }
        fn map_texture(&mut self, _texture: TextureHandle) -> VlcResult<Vec<u8>> {
            Ok(vec![0u8; 64 * 64 * 4])
        }
        fn unmap_texture(&mut self, _texture: TextureHandle, _data: &[u8]) {}
        fn copy_subresource_region(
            &mut self,
            _dst: TextureHandle,
            _src: TextureHandle,
            _slice_index: u32,
            _width: u32,
            _height: u32,
        ) {
        }
        fn compile_and_set_quad_pixel_shader(
            &mut self,
            _display: &DisplayInfo,
            _transfer: TransferFunc,
            _src_full_range: bool,
            _sharp: bool,
            quad: &mut D3d11Quad,
        ) -> VlcResult<()> {
            quad.pixel_shaders[0] = Some(7);
            Ok(())
        }
        fn compile_vertex_shader(&mut self, flat: bool) -> VlcResult<D3d11VertexShader> {
            Ok(D3d11VertexShader {
                handle: Some(if flat { 1 } else { 2 }),
                is_flat: flat,
            })
        }
        fn allocate_and_setup_quad(
            &mut self,
            projection: ProjectionMode,
            _quad_fmt: &VideoFormat,
            quad: &mut D3d11Quad,
            _display: &DisplayInfo,
        ) -> VlcResult<()> {
            quad.generic.projection = projection;
            Ok(())
        }
        fn update_quad_position(&mut self, quad: &mut D3d11Quad, transform: VideoTransform) -> bool {
            quad.transform = transform;
            true
        }
        fn update_quad_opacity(&mut self, quad: &mut D3d11Quad, opacity: f32) {
            quad.opacity = opacity;
            self.last_quad_opacity = opacity;
        }
        fn update_quad_luminance_scale(&mut self, quad: &mut D3d11Quad, scale: f32) {
            quad.luminance_scale = scale;
        }
        fn update_viewpoint(
            &mut self,
            quad: &mut D3d11Quad,
            viewpoint: &VlcViewpoint,
            aspect: f32,
        ) {
            quad.viewpoint = *viewpoint;
            quad.display_aspect = aspect;
        }
        fn render_quad(
            &mut self,
            quad: &D3d11Quad,
            _vshader: &D3d11VertexShader,
            _render_src: &[Option<ShaderResourceViewHandle>; DXGI_MAX_SHADER_VIEW],
            _target_view: Option<RenderTargetViewHandle>,
        ) {
            self.last_viewport = quad.crop_viewport[0];
        }
        fn init_fence(&mut self, fence: &mut D3d11GpuFence) -> VlcResult<()> {
            fence.initialized = true;
            Ok(())
        }
        fn wait_fence(&mut self, fence: &mut D3d11GpuFence) -> u64 {
            fence.fence_value += 1;
            vlc_tick_from_ms(2) as u64
        }
        fn release_fence(&mut self, fence: &mut D3d11GpuFence) {
            fence.initialized = false;
        }
        fn format_luminance(&self, _fmt: &VideoFormat) -> f32 {
            1000.0
        }
    }

    #[test]
    fn hdr_and_upscale_mode_parsing() {
        let mut logs = Vec::new();
        assert_eq!(hdr_mode_from_string(Some(&mut logs), "auto"), D3d11Hdr::Auto);
        assert_eq!(hdr_mode_from_string(Some(&mut logs), "never"), D3d11Hdr::Never);
        assert_eq!(hdr_mode_from_string(Some(&mut logs), "always"), D3d11Hdr::Always);
        assert_eq!(hdr_mode_from_string(Some(&mut logs), "generate"), D3d11Hdr::Fake);
        assert_eq!(
            hdr_mode_from_string(Some(&mut logs), "invalid"),
            D3d11Hdr::Auto
        );
        assert_eq!(logs.len(), 1);

        assert_eq!(D3d11Upscale::parse("linear"), Ok(D3d11Upscale::LinearSampler));
        assert_eq!(D3d11Upscale::parse("point"), Ok(D3d11Upscale::PointSampler));
        assert_eq!(
            D3d11Upscale::parse("processor"),
            Ok(D3d11Upscale::VideoProcessor)
        );
        assert_eq!(
            D3d11Upscale::parse("super"),
            Ok(D3d11Upscale::SuperResolution)
        );
        assert!(D3d11Upscale::parse("unknown").is_err());
    }

    #[test]
    fn open_prepare_display_lifecycle() {
        let mut vd = VoutDisplayContext::default();
        vd.cfg.window_type = VlcWindowType::Hwnd;
        vd.cfg.display_width = 1280;
        vd.cfg.display_height = 720;
        vd.source = VideoFormat {
            chroma: VLC_CODEC_RGBA,
            width: 64,
            height: 64,
            visible_width: 64,
            visible_height: 64,
            ..VideoFormat::default()
        };
        vd.vars.insert(
            CFG_HDR_MODE.to_string(),
            VlcValue::String("always".to_string()),
        );

        let mut vout = Direct3D11Vout::new(vd, None, TestBackend::default());
        let mut out_fmt = VideoFormat::default();
        assert!(vout.open_display(&mut out_fmt).is_ok());
        assert!(vout.sys.opened);
        assert_eq!(vout.sys.display.luminance_peak, MAX_PQ_BRIGHTNESS);
        assert_eq!(vout.vd.info.subpicture_chromas, vec![VLC_CODEC_RGBA]);

        let mut pic = Picture::new(vout.vd.source.clone());
        pic.format.mastering = MasteringMetadata {
            primaries: [1, 2, 3, 4, 5, 6],
            white_point: [7, 8],
            max_luminance: 1000,
            min_luminance: 1,
        };
        pic.planes.push(PicturePlane {
            pitch: 64 * 4,
            lines: 64,
            visible_pitch: 64 * 4,
            visible_lines: 64,
            pixels: vec![42u8; 64 * 64 * 4],
        });

        vout.prepare(&mut pic, None, vlc_tick_from_sec(1));
        assert!(vout.last_hdr10_metadata.is_some());
        assert_eq!(vout.rendered_quad_count, 1);

        vout.display(&pic);
        assert_eq!(vout.backend.swap_count, 1);
        assert!(!vout.backend.locked);

        vout.close();
        assert!(!vout.sys.opened);
    }

    #[test]
    fn subpicture_mapping_applies_orientation_and_opacity() {
        let mut vd = VoutDisplayContext::default();
        vd.cfg.window_type = VlcWindowType::Dummy;
        vd.cfg.display_width = 1000;
        vd.cfg.display_height = 500;
        vd.source = VideoFormat {
            chroma: VLC_CODEC_RGBA,
            width: 64,
            height: 64,
            visible_width: 64,
            visible_height: 64,
            ..VideoFormat::default()
        };

        let mut vout = Direct3D11Vout::new(vd, None, TestBackend::default());
        let mut out_fmt = VideoFormat::default();
        assert!(vout.open_drawable(&mut out_fmt).is_ok());

        vout.sys.display.orientation = VideoOrientation::Rotated180;
        let mut sub_pic = Picture::new(vout.vd.source.clone());
        sub_pic.planes.push(PicturePlane {
            pitch: 64 * 4,
            lines: 64,
            visible_pitch: 64 * 4,
            visible_lines: 64,
            pixels: vec![255u8; 64 * 64 * 4],
        });
        let spu = RenderSubpicture {
            regions: vec![SubpictureRegionRendered {
                picture: sub_pic,
                place: VoutDisplayPlace {
                    x: 100,
                    y: 50,
                    width: 200,
                    height: 100,
                },
                alpha: 128,
            }],
        };

        let mapped = vout.direct3d11_map_subpicture(&spu).expect("map subpicture");
        let region = mapped[0].as_ref().expect("region quad created");
        let quad = region.region_quad.as_ref().expect("quad attached");
        assert_eq!(quad.crop_viewport[0].top_left_x, 700.0);
        assert_eq!(quad.crop_viewport[0].top_left_y, 350.0);
        assert!((vout.backend.last_quad_opacity - (128.0 / 255.0)).abs() < 1e-5);
    }
}
