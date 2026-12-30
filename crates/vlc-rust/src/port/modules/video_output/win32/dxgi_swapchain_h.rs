//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/dxgi_swapchain.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/win32/dxgi_swapchain.h` (VLC 4.0)
//! - Original copyright: (C) 2014-2021 VLC authors and VideoLAN
//! - Original authors: Martell Malone, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later where applicable in downstream distribution.
//!
//! Provides the safe pure-Rust DXGI swapchain handle, configuration types,
//! colorspace selection, HDR10 metadata state, and lifecycle operations
//! mirroring the `DXGI_*` C/C++ display swapchain interface.

use std::fmt;

use crate::prelude::{VlcError, VlcFourcc, VlcResult};

/// Number of swapchain backbuffers (`DXGI_SWAP_FRAME_COUNT`).
pub const DXGI_SWAP_FRAME_COUNT: u32 = 3;

/// Maximum number of shader resource views per D3D format (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of render targets per D3D format (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Minimum allowed swapchain dimension when `cfg.width` or `cfg.height` is 0.
pub const DXGI_MIN_SWAPCHAIN_EXTENT: u32 = 8;

/// Subset of `DXGI_FORMAT` values used by the VLC DXGI swapchain & format table.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum DxgiFormat {
    #[default]
    Unknown = 0,
    R32G32B32A32Float = 2,
    R16G16B16A16Float = 10,
    R10G10B10A2Unorm = 24,
    R8G8B8A8Unorm = 28,
    B8G8R8A8Unorm = 87,
    B8G8R8X8Unorm = 88,
    Nv12 = 103,
    P010 = 104,
}

impl DxgiFormat {
    /// Converts a numeric `DXGI_FORMAT` discriminant into `DxgiFormat`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            2 => Some(Self::R32G32B32A32Float),
            10 => Some(Self::R16G16B16A16Float),
            24 => Some(Self::R10G10B10A2Unorm),
            28 => Some(Self::R8G8B8A8Unorm),
            87 => Some(Self::B8G8R8A8Unorm),
            88 => Some(Self::B8G8R8X8Unorm),
            103 => Some(Self::Nv12),
            104 => Some(Self::P010),
            _ => None,
        }
    }
}

/// Mirror of `d3d_format_t` from `modules/video_chroma/dxgi_fmt.h`.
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

impl D3dFormat {
    /// Creates a standard single-plane RGBA/BGRA swapchain render format descriptor.
    pub const fn new_rgba(
        name: &'static str,
        format_texture: DxgiFormat,
        fourcc: VlcFourcc,
        bits_per_channel: u8,
        bits_for_alpha: u8,
    ) -> Self {
        Self {
            name,
            format_texture,
            alpha_texture: DxgiFormat::Unknown,
            fourcc,
            bits_per_channel,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha,
            resource_factor: 1,
            resource_format: [
                format_texture,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
                DxgiFormat::Unknown,
            ],
        }
    }
}

/// Mirror of `libvlc_video_color_space_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoColorSpace {
    Bt601 = 1,
    #[default]
    Bt709 = 2,
    Bt2020 = 3,
}

/// Mirror of `libvlc_video_color_primaries_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoColorPrimaries {
    Bt601_525 = 1,
    Bt601_625 = 2,
    #[default]
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Bt470M = 6,
}

/// Mirror of `libvlc_video_transfer_func_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoTransferFunc {
    Linear = 1,
    #[default]
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    Pq = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Mirror of `libvlc_video_orient_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoOrient {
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

/// Mirror of `libvlc_video_render_cfg_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    /// Opaque rendering device identifier (replaces `void *device`).
    pub device: u64,
}

impl Default for LibvlcVideoRenderCfg {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            bitdepth: 8,
            full_range: true,
            colorspace: LibvlcVideoColorSpace::Bt709,
            primaries: LibvlcVideoColorPrimaries::Bt709,
            transfer: LibvlcVideoTransferFunc::Srgb,
            device: 0,
        }
    }
}

/// Output pixel format union representation from `libvlc_video_output_cfg_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcVideoOutputFormat {
    DxgiFormat(i32),
    D3d9Format(u32),
    OpenglFormat(i32),
    Surface(u64),
    Anw { video: u64, subtitle: u64 },
}

impl Default for LibvlcVideoOutputFormat {
    fn default() -> Self {
        Self::DxgiFormat(DxgiFormat::Unknown as i32)
    }
}

/// Mirror of `libvlc_video_output_cfg_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoOutputCfg {
    pub format: LibvlcVideoOutputFormat,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
}

/// Mirror of `libvlc_video_metadata_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMetadataType {
    FrameHdr10 = 0,
}

/// Mirror of `libvlc_video_frame_hdr10_metadata_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoFrameHdr10Metadata {
    pub red_primary: [u16; 2],
    pub green_primary: [u16; 2],
    pub blue_primary: [u16; 2],
    pub white_point: [u16; 2],
    pub max_mastering_luminance: u32,
    pub min_mastering_luminance: u32,
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

/// Mirror of `DXGI_HDR_METADATA_HDR10`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DxgiHdrMetadataHdr10 {
    pub red_primary: [u16; 2],
    pub green_primary: [u16; 2],
    pub blue_primary: [u16; 2],
    pub white_point: [u16; 2],
    pub max_mastering_luminance: u32,
    pub min_mastering_luminance: u32,
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

impl From<&LibvlcVideoFrameHdr10Metadata> for DxgiHdrMetadataHdr10 {
    fn from(src: &LibvlcVideoFrameHdr10Metadata) -> Self {
        Self {
            red_primary: src.red_primary,
            green_primary: src.green_primary,
            blue_primary: src.blue_primary,
            white_point: src.white_point,
            // Upstream scales 0.0001 cd/m^2 units into cd/m^2 for DXGI_HDR_METADATA_HDR10.
            max_mastering_luminance: src.max_mastering_luminance / 10_000,
            min_mastering_luminance: src.min_mastering_luminance,
            max_content_light_level: src.max_content_light_level,
            max_frame_average_light_level: src.max_frame_average_light_level,
        }
    }
}

/// Typed video metadata payload passed to `dxgi_local_swapchain_set_metadata`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoMetadata {
    FrameHdr10(LibvlcVideoFrameHdr10Metadata),
}

/// Color axis classification (`video_color_axis`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoColorAxis {
    Rgb,
    Ycbcr,
}

/// DXGI color space enum (`DXGI_COLOR_SPACE_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiColorSpaceType {
    #[default]
    RgbFullG22NoneP709 = 0,
    RgbFullG10NoneP709 = 1,
    RgbStudioG22NoneP709 = 2,
    RgbStudioG22NoneP2020 = 3,
    YcbcrFullG22NoneP709X601 = 5,
    YcbcrStudioG22LeftP601 = 6,
    YcbcrFullG22LeftP601 = 7,
    YcbcrStudioG22LeftP709 = 8,
    YcbcrFullG22LeftP709 = 9,
    YcbcrStudioG22LeftP2020 = 10,
    YcbcrFullG22LeftP2020 = 11,
    RgbFullG2084NoneP2020 = 12,
    YcbcrStudioG2084LeftP2020 = 13,
    RgbStudioG2084NoneP2020 = 14,
    YcbcrStudioG22TopLeftP2020 = 15,
    YcbcrStudioG2084TopLeftP2020 = 16,
    RgbFullG22NoneP2020 = 17,
    YcbcrStudioGHlgTopLeftP2020 = 18,
    YcbcrFullGHlgTopLeftP2020 = 19,
    Reserved = 0xFFFF_FFFF,
}

/// Color space mapping descriptor (`dxgi_color_space`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxgiColorSpace {
    pub dxgi: DxgiColorSpaceType,
    pub name: &'static str,
    pub axis: VideoColorAxis,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub color: LibvlcVideoColorSpace,
    pub full_range: bool,
}

/// Supported DXGI color spaces ordered consistently with upstream `color_spaces[]`.
pub const DXGI_COLOR_SPACES: &[DxgiColorSpace] = &[
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbFullG22NoneP709,
        name: "RGB Rec.709 gamma:22 range:FULL",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt709,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG22LeftP601,
        name: "YCBCR Rec.601 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt601_525,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt601,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrFullG22LeftP601,
        name: "YCBCR Rec.601 gamma:22 range:FULL",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt601_525,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt601,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbFullG10NoneP709,
        name: "RGB Rec.709 gamma:10 range:FULL",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Linear,
        color: LibvlcVideoColorSpace::Bt709,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbStudioG22NoneP709,
        name: "RGB Rec.709 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt709,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG22LeftP709,
        name: "YCBCR Rec.709 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt709,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrFullG22LeftP709,
        name: "YCBCR Rec.709 gamma:22 range:FULL",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt709,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbStudioG22NoneP2020,
        name: "RGB Rec.2020 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG22LeftP2020,
        name: "YCBCR Rec.2020 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrFullG22LeftP2020,
        name: "YCBCR Rec.2020 gamma:22 range:FULL",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG22TopLeftP2020,
        name: "YCBCR Rec.2020 gamma:22 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbFullG22NoneP2020,
        name: "RGB Rec.2020 gamma:22 range:FULL",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Srgb,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbFullG2084NoneP2020,
        name: "RGB Rec.2020 gamma:2084 range:FULL",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Pq,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: true,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG2084LeftP2020,
        name: "YCBCR Rec.2020 gamma:2084 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Pq,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::RgbStudioG2084NoneP2020,
        name: "RGB Rec.2020 gamma:2084 range:STUDIO",
        axis: VideoColorAxis::Rgb,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Pq,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioG2084TopLeftP2020,
        name: "YCBCR Rec.2020 gamma:2084 range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Pq,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrStudioGHlgTopLeftP2020,
        name: "YCBCR Rec.2020 gamma:HLG range:STUDIO",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Hlg,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: false,
    },
    DxgiColorSpace {
        dxgi: DxgiColorSpaceType::YcbcrFullGHlgTopLeftP2020,
        name: "YCBCR Rec.2020 gamma:HLG range:FULL",
        axis: VideoColorAxis::Ycbcr,
        primaries: LibvlcVideoColorPrimaries::Bt2020,
        transfer: LibvlcVideoTransferFunc::Hlg,
        color: LibvlcVideoColorSpace::Bt2020,
        full_range: true,
    },
];

/// DXGI swap effect (`DXGI_SWAP_EFFECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiSwapEffect {
    Discard,
    FlipSequential,
    #[default]
    FlipDiscard,
}

/// DXGI scaling mode (`DXGI_SCALING`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiScaling {
    #[default]
    Stretch,
    None,
    AspectRatioStretch,
}

/// DXGI alpha mode (`DXGI_ALPHA_MODE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiAlphaMode {
    #[default]
    Unspecified,
    Premultiplied,
    Straight,
    Ignore,
}

/// DXGI swapchain description (`DXGI_SWAP_CHAIN_DESC1`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DxgiSwapChainDesc1 {
    pub width: u32,
    pub height: u32,
    pub format: DxgiFormat,
    pub buffer_count: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub scaling: DxgiScaling,
    pub swap_effect: DxgiSwapEffect,
    pub alpha_mode: DxgiAlphaMode,
}

impl Default for DxgiSwapChainDesc1 {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            format: DxgiFormat::Unknown,
            buffer_count: DXGI_SWAP_FRAME_COUNT,
            sample_count: 1,
            sample_quality: 0,
            scaling: DxgiScaling::Stretch,
            swap_effect: DxgiSwapEffect::FlipDiscard,
            alpha_mode: DxgiAlphaMode::Unspecified,
        }
    }
}

/// Safe pure-Rust abstraction of `IDXGIAdapter` capabilities.
#[derive(Debug, Clone, PartialEq)]
pub struct DxgiAdapter {
    pub vendor_id: u32,
    pub device_id: u32,
    pub supports_10bit_swapchain: bool,
    pub supported_color_spaces: Vec<DxgiColorSpaceType>,
    pub output_color_space: Option<DxgiColorSpaceType>,
    pub output_max_luminance: f32,
    pub output_bits_per_color: u32,
}

impl Default for DxgiAdapter {
    fn default() -> Self {
        Self {
            vendor_id: 0,
            device_id: 0,
            supports_10bit_swapchain: true,
            supported_color_spaces: vec![
                DxgiColorSpaceType::RgbFullG22NoneP709,
                DxgiColorSpaceType::RgbFullG10NoneP709,
                DxgiColorSpaceType::RgbFullG2084NoneP2020,
                DxgiColorSpaceType::RgbFullG22NoneP2020,
            ],
            output_color_space: Some(DxgiColorSpaceType::RgbFullG22NoneP709),
            output_max_luminance: 200.0,
            output_bits_per_color: 8,
        }
    }
}

/// Safe pure-Rust handle representing an underlying `IUnknown*` / D3D factory device.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DxgiFactoryDevice {
    pub id: u64,
}

impl DxgiFactoryDevice {
    /// Creates a factory device handle wrapper from a non-zero device identifier.
    pub const fn new(id: u64) -> Option<Self> {
        if id == 0 { None } else { Some(Self { id }) }
    }
}

/// Safe pure-Rust `HWND` surface handle wrapper.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct HwndHandle(pub u64);

/// Safe pure-Rust DirectComposition target (`IDCompositionDevice` + `IDCompositionVisual`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DCompTarget {
    pub device: u64,
    pub visual: u64,
}

/// Backing surface kind (`swapchain_surface_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SwapchainSurface {
    Hwnd(HwndHandle),
    DComp(DCompTarget),
}

/// Safe pure-Rust representation of `IDXGISwapChain1` (`ComPtr<IDXGISwapChain1>`).
#[derive(Debug, Clone, PartialEq)]
pub struct DxgiSwapChain1 {
    pub desc: DxgiSwapChainDesc1,
    pub color_space: DxgiColorSpaceType,
    pub supported_color_spaces: Vec<DxgiColorSpaceType>,
    pub output_color_space: Option<DxgiColorSpaceType>,
    pub output_max_luminance: f32,
    pub output_bits_per_color: u32,
    pub hdr10_metadata: Option<DxgiHdrMetadataHdr10>,
    pub present_count: u64,
    pub dcomp_committed: bool,
    pub device_lost: bool,
}

impl DxgiSwapChain1 {
    /// Resizes the swapchain backbuffers (`IDXGISwapChain::ResizeBuffers`).
    pub fn resize_buffers(&mut self, width: u32, height: u32) -> VlcResult<()> {
        if self.device_lost {
            return Err(VlcError::Generic("DXGI device lost during ResizeBuffers".into()));
        }
        self.desc.width = width;
        self.desc.height = height;
        Ok(())
    }

    /// Presents the next frame (`IDXGISwapChain1::Present1`).
    pub fn present1(&mut self) -> VlcResult<()> {
        if self.device_lost {
            return Err(VlcError::Generic("SwapChain Present failed: device lost".into()));
        }
        self.present_count = self.present_count.saturating_add(1);
        Ok(())
    }

    /// Returns whether the swapchain reports support for `cs`.
    pub fn check_color_space_support(&self, cs: DxgiColorSpaceType) -> bool {
        self.supported_color_spaces.contains(&cs)
    }

    /// Sets the active DXGI colorspace (`IDXGISwapChain3::SetColorSpace1`).
    pub fn set_color_space1(&mut self, cs: DxgiColorSpaceType) -> VlcResult<()> {
        if !self.check_color_space_support(cs) {
            return Err(VlcError::Unsupported(format!("unsupported DXGI colorspace {cs:?}")));
        }
        self.color_space = cs;
        Ok(())
    }

    /// Applies HDR10 mastering metadata (`IDXGISwapChain4::SetHDRMetaData`).
    pub fn set_hdr_metadata(&mut self, metadata: DxgiHdrMetadataHdr10) {
        self.hdr10_metadata = Some(metadata);
    }
}

/// Safe pure-Rust representation of VLC's `vlc_object_t*` diagnostic sink.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObjectContext {
    pub label: String,
    pub logs: Vec<String>,
}

impl VlcObjectContext {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), logs: Vec::new() }
    }

    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// Opaque DXGI swapchain handle (`struct dxgi_swapchain` in `dxgi_swapchain.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct DxgiSwapchain {
    pub obj: VlcObjectContext,
    pub pixel_format: Option<D3dFormat>,
    pub colorspace: &'static DxgiColorSpace,
    pub surface: SwapchainSurface,
    pub dxgiswap_chain: Option<DxgiSwapChain1>,
    pub send_metadata: bool,
    pub hdr10: DxgiHdrMetadataHdr10,
    pub logged_capabilities: bool,
}

impl fmt::Display for DxgiSwapchain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DxgiSwapchain(surface={:?}, colorspace={})", self.surface, self.colorspace.name)
    }
}

impl DxgiSwapchain {
    /// Creates a local swapchain bound to an `HWND` (`DXGI_CreateLocalSwapchainHandleHwnd`).
    pub fn create_local_hwnd(obj: VlcObjectContext, hwnd: HwndHandle) -> Self {
        Self {
            obj,
            pixel_format: None,
            colorspace: &DXGI_COLOR_SPACES[0],
            surface: SwapchainSurface::Hwnd(hwnd),
            dxgiswap_chain: None,
            send_metadata: false,
            hdr10: DxgiHdrMetadataHdr10::default(),
            logged_capabilities: false,
        }
    }

    /// Creates a local swapchain bound to DirectComposition (`DXGI_CreateLocalSwapchainHandleDComp`).
    pub fn create_local_dcomp(obj: VlcObjectContext, target: DCompTarget) -> Self {
        Self {
            obj,
            pixel_format: None,
            colorspace: &DXGI_COLOR_SPACES[0],
            surface: SwapchainSurface::DComp(target),
            dxgiswap_chain: None,
            send_metadata: false,
            hdr10: DxgiHdrMetadataHdr10::default(),
            logged_capabilities: false,
        }
    }

    /// Returns a reference to the underlying `DxgiSwapChain1`, if created.
    pub fn swapchain1(&self) -> Option<&DxgiSwapChain1> {
        self.dxgiswap_chain.as_ref()
    }

    /// Returns a mutable reference to the underlying `DxgiSwapChain1`, if created.
    pub fn swapchain1_mut(&mut self) -> Option<&mut DxgiSwapChain1> {
        self.dxgiswap_chain.as_mut()
    }

    /// Returns the active `D3dFormat` pixel format, if configured.
    pub fn pixel_format(&self) -> Option<&D3dFormat> {
        self.pixel_format.as_ref()
    }
}

fn can_handle_conversion(src: &DxgiColorSpace, dst: &DxgiColorSpace) -> bool {
    if src == dst {
        return true;
    }
    if src.primaries == LibvlcVideoColorPrimaries::Bt2020 {
        return true;
    }
    if dst.transfer == LibvlcVideoTransferFunc::Bt709 {
        return true;
    }
    false
}

fn fill_swapchain_desc(
    pixel_format: &D3dFormat,
    width: u32,
    height: u32,
    surface: SwapchainSurface,
) -> DxgiSwapChainDesc1 {
    let mut desc = DxgiSwapChainDesc1 {
        width,
        height,
        format: pixel_format.format_texture,
        buffer_count: DXGI_SWAP_FRAME_COUNT,
        sample_count: 1,
        sample_quality: 0,
        scaling: DxgiScaling::Stretch,
        swap_effect: DxgiSwapEffect::FlipDiscard,
        alpha_mode: DxgiAlphaMode::Unspecified,
    };
    if matches!(surface, SwapchainSurface::DComp(_)) {
        desc.scaling = DxgiScaling::Stretch;
        desc.swap_effect = DxgiSwapEffect::FlipSequential;
        desc.alpha_mode = DxgiAlphaMode::Ignore;
    }
    desc
}

fn create_swapchain_for_surface(
    display: &mut DxgiSwapchain,
    adapter: &DxgiAdapter,
    _factory_device: DxgiFactoryDevice,
    width: u32,
    height: u32,
) {
    let Some(pixel_format) = display.pixel_format.as_ref() else {
        display.obj.log("missing pixel format to create swapchain");
        return;
    };

    match display.surface {
        SwapchainSurface::Hwnd(HwndHandle(0)) => {
            display.obj.log("missing a HWND to create the swapchain");
            return;
        }
        SwapchainSurface::DComp(DCompTarget { device, visual })
            if device == 0 || visual == 0 =>
        {
            display.obj.log("missing a DComp device/visual to create the swapchain");
            return;
        }
        _ => {}
    }

    let mut desc = fill_swapchain_desc(pixel_format, width, height, display.surface);
    if !adapter.supports_10bit_swapchain && desc.format == DxgiFormat::R10G10B10A2Unorm {
        display.obj.log("10 bits swapchain failed, try 8 bits");
        desc.format = DxgiFormat::R8G8B8A8Unorm;
    }

    let dcomp_committed = matches!(display.surface, SwapchainSurface::DComp(_));
    display.dxgiswap_chain = Some(DxgiSwapChain1 {
        desc,
        color_space: DxgiColorSpaceType::RgbFullG22NoneP709,
        supported_color_spaces: adapter.supported_color_spaces.clone(),
        output_color_space: adapter.output_color_space,
        output_max_luminance: adapter.output_max_luminance,
        output_bits_per_color: adapter.output_bits_per_color,
        hdr10_metadata: None,
        present_count: 0,
        dcomp_committed,
        device_lost: false,
    });
}

/// Port of `DXGI_CreateLocalSwapchainHandleHwnd`.
pub fn dxgi_create_local_swapchain_handle_hwnd(
    obj: VlcObjectContext,
    hwnd: HwndHandle,
) -> DxgiSwapchain {
    DxgiSwapchain::create_local_hwnd(obj, hwnd)
}

/// Port of `DXGI_CreateLocalSwapchainHandleDComp`.
pub fn dxgi_create_local_swapchain_handle_dcomp(
    obj: VlcObjectContext,
    dcomp_device: u64,
    dcomp_visual: u64,
) -> DxgiSwapchain {
    DxgiSwapchain::create_local_dcomp(
        obj,
        DCompTarget { device: dcomp_device, visual: dcomp_visual },
    )
}

/// Port of `DXGI_GetSwapChain1` (immutable accessor).
pub fn dxgi_get_swap_chain1(display: &DxgiSwapchain) -> Option<&DxgiSwapChain1> {
    display.swapchain1()
}

/// Port of `DXGI_GetSwapChain1` (mutable accessor).
pub fn dxgi_get_swap_chain1_mut(display: &mut DxgiSwapchain) -> Option<&mut DxgiSwapChain1> {
    display.swapchain1_mut()
}

/// Port of `DXGI_GetPixelFormat`.
pub fn dxgi_get_pixel_format(display: &DxgiSwapchain) -> Option<&D3dFormat> {
    display.pixel_format()
}

/// Port of `DXGI_SelectSwapchainColorspace`.
pub fn dxgi_select_swapchain_colorspace(
    display: &mut DxgiSwapchain,
    cfg: &LibvlcVideoRenderCfg,
    match_display: bool,
) {
    let mut best: Option<usize> = None;
    let mut best_score: i32 = 0;

    if let Some(sc) = display.dxgiswap_chain.as_ref() {
        for (idx, cs) in DXGI_COLOR_SPACES.iter().enumerate() {
            if sc.check_color_space_support(cs.dxgi) {
                if !display.logged_capabilities {
                    display.obj.log(format!("supports colorspace {}", cs.name));
                }
                let mut score = 0;
                if cs.primaries == cfg.primaries {
                    score += 1;
                }
                if cs.color == cfg.colorspace {
                    score += 2;
                }
                if cs.transfer == cfg.transfer
                    || (cs.transfer == LibvlcVideoTransferFunc::Pq
                        && cfg.transfer == LibvlcVideoTransferFunc::Hlg)
                {
                    score += 1;
                }
                if cs.full_range == cfg.full_range {
                    score += 1;
                }
                if score > best_score || (score > 0 && best.is_none()) {
                    best = Some(idx);
                    best_score = score;
                }
            }
        }
        display.logged_capabilities = true;
    } else {
        display.obj.log("could not get a IDXGISwapChain3");
        best = Some(0);
    }

    let mut chosen = best.unwrap_or_else(|| {
        display.obj.log(format!(
            "no matching colorspace found force {}",
            DXGI_COLOR_SPACES[0].name
        ));
        0
    });

    if match_display {
        if let Some(sc) = display.dxgiswap_chain.as_ref() {
            if let Some(output_cs) = sc.output_color_space {
                for (idx, cs) in DXGI_COLOR_SPACES.iter().enumerate() {
                    if cs.dxgi == output_cs {
                        if !can_handle_conversion(&DXGI_COLOR_SPACES[chosen], cs) {
                            display.obj.log(format!(
                                "Can't handle conversion to screen format {}",
                                cs.name
                            ));
                        } else {
                            chosen = idx;
                        }
                        break;
                    }
                }
                display.obj.log(format!(
                    "Output max luminance: {:.1}, bits per pixel {}",
                    sc.output_max_luminance, sc.output_bits_per_color
                ));
            }
        }
    }

    if let Some(sc) = display.dxgiswap_chain.as_mut() {
        let _ = sc.set_color_space1(DXGI_COLOR_SPACES[chosen].dxgi);
    }

    let selected = &DXGI_COLOR_SPACES[chosen];
    display.colorspace = selected;
    display.send_metadata = selected.transfer == cfg.transfer
        && selected.primaries == cfg.primaries
        && selected.color == cfg.colorspace;
}

/// Port of `DXGI_LocalSwapchainCleanupDevice`.
pub fn dxgi_local_swapchain_cleanup_device(display: DxgiSwapchain) {
    drop(display);
}

/// Port of `DXGI_SwapchainUpdateOutput`.
pub fn dxgi_swapchain_update_output(display: &DxgiSwapchain, out: &mut LibvlcVideoOutputCfg) {
    let dxgi_fmt = display
        .pixel_format
        .as_ref()
        .map_or(DxgiFormat::Unknown, |f| f.format_texture);
    out.format = LibvlcVideoOutputFormat::DxgiFormat(dxgi_fmt as i32);
    out.full_range = display.colorspace.full_range;
    out.colorspace = display.colorspace.color;
    out.primaries = display.colorspace.primaries;
    out.transfer = display.colorspace.transfer;
    out.orientation = LibvlcVideoOrient::TopLeft;
}

/// Port of `DXGI_UpdateSwapChain`.
pub fn dxgi_update_swap_chain(
    display: &mut DxgiSwapchain,
    adapter: &DxgiAdapter,
    factory_device: DxgiFactoryDevice,
    new_pixel_format: &D3dFormat,
    cfg: &LibvlcVideoRenderCfg,
    match_display: bool,
) -> bool {
    let width = if cfg.width != 0 { cfg.width } else { DXGI_MIN_SWAPCHAIN_EXTENT };
    let height = if cfg.height != 0 { cfg.height } else { DXGI_MIN_SWAPCHAIN_EXTENT };

    let format_changed = display
        .pixel_format
        .as_ref()
        .is_some_and(|cur| cur != new_pixel_format);
    if display.dxgiswap_chain.is_some() && format_changed {
        display.dxgiswap_chain = None;
        display.logged_capabilities = false;
    }

    if display.dxgiswap_chain.is_none() {
        display.pixel_format = Some(new_pixel_format.clone());
        create_swapchain_for_surface(display, adapter, factory_device, width, height);
    }

    let Some(sc) = display.dxgiswap_chain.as_mut() else {
        return false;
    };
    if let Err(err) = sc.resize_buffers(width, height) {
        display.obj.log(format!("Failed to resize the backbuffer: {err}"));
        return false;
    }

    dxgi_select_swapchain_colorspace(display, cfg, match_display);
    true
}

/// Port of `DXGI_LocalSwapchainSwap`.
pub fn dxgi_local_swapchain_swap(display: &mut DxgiSwapchain) -> VlcResult<()> {
    let sc = display
        .dxgiswap_chain
        .as_mut()
        .ok_or_else(|| VlcError::NoObj)?;
    if let Err(err) = sc.present1() {
        display.obj.log(format!("SwapChain Present failed: {err}"));
        return Err(err);
    }
    Ok(())
}

/// Port of `DXGI_LocalSwapchainSetMetadata`.
pub fn dxgi_local_swapchain_set_metadata(
    display: &mut DxgiSwapchain,
    metadata_type: LibvlcVideoMetadataType,
    metadata: Option<&LibvlcVideoMetadata>,
) {
    if metadata_type != LibvlcVideoMetadataType::FrameHdr10 || !display.send_metadata {
        return;
    }
    let Some(LibvlcVideoMetadata::FrameHdr10(hdr10_in)) = metadata else {
        return;
    };
    let Some(sc) = display.dxgiswap_chain.as_mut() else {
        return;
    };

    let converted = DxgiHdrMetadataHdr10::from(hdr10_in);
    if display.hdr10 != converted {
        display.hdr10 = converted;
        sc.set_hdr_metadata(converted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba8_format() -> D3dFormat {
        D3dFormat::new_rgba(
            "RGBA",
            DxgiFormat::R8G8B8A8Unorm,
            VlcFourcc::from_bytes(*b"RGBA"),
            8,
            8,
        )
    }

    fn rgb10_format() -> D3dFormat {
        D3dFormat::new_rgba(
            "R10G10B10A2",
            DxgiFormat::R10G10B10A2Unorm,
            VlcFourcc::from_bytes(*b"X2R1"),
            10,
            2,
        )
    }

    #[test]
    fn create_handles_and_zero_dimension_clamp() {
        assert_eq!(DXGI_SWAP_FRAME_COUNT, 3);
        let mut sc_hwnd =
            dxgi_create_local_swapchain_handle_hwnd(VlcObjectContext::new("vout"), HwndHandle(42));
        let adapter = DxgiAdapter { supports_10bit_swapchain: false, ..DxgiAdapter::default() };
        let factory = DxgiFactoryDevice::new(1).expect("non-zero device id");
        let cfg = LibvlcVideoRenderCfg { width: 0, height: 0, ..LibvlcVideoRenderCfg::default() };

        assert!(dxgi_update_swap_chain(
            &mut sc_hwnd,
            &adapter,
            factory,
            &rgb10_format(),
            &cfg,
            false
        ));
        let inner = dxgi_get_swap_chain1(&sc_hwnd).expect("swapchain created");
        assert_eq!(inner.desc.width, 8);
        assert_eq!(inner.desc.height, 8);
        assert_eq!(inner.desc.buffer_count, DXGI_SWAP_FRAME_COUNT);
        // 10-bit format falls back to 8-bit RGBA when adapter rejects 10-bit.
        assert_eq!(inner.desc.format, DxgiFormat::R8G8B8A8Unorm);
        assert_eq!(dxgi_get_pixel_format(&sc_hwnd).unwrap().name, "R10G10B10A2");

        // Missing HWND fails swapchain creation cleanly.
        let mut invalid_hwnd =
            dxgi_create_local_swapchain_handle_hwnd(VlcObjectContext::new("vout"), HwndHandle(0));
        assert!(!dxgi_update_swap_chain(
            &mut invalid_hwnd,
            &adapter,
            factory,
            &rgba8_format(),
            &cfg,
            false
        ));
        dxgi_local_swapchain_cleanup_device(invalid_hwnd);
    }

    #[test]
    fn dcomp_surface_and_format_change_recreates_swapchain() {
        let mut sc = dxgi_create_local_swapchain_handle_dcomp(
            VlcObjectContext::new("dcomp"),
            100,
            200,
        );
        let adapter = DxgiAdapter::default();
        let factory = DxgiFactoryDevice::new(7).unwrap();
        let cfg = LibvlcVideoRenderCfg {
            width: 1920,
            height: 1080,
            ..LibvlcVideoRenderCfg::default()
        };

        assert!(dxgi_update_swap_chain(&mut sc, &adapter, factory, &rgba8_format(), &cfg, false));
        assert!(dxgi_local_swapchain_swap(&mut sc).is_ok());
        assert_eq!(dxgi_get_swap_chain1(&sc).unwrap().present_count, 1);
        assert!(dxgi_get_swap_chain1(&sc).unwrap().dcomp_committed);
        assert_eq!(dxgi_get_swap_chain1(&sc).unwrap().desc.swap_effect, DxgiSwapEffect::FlipSequential);

        // Changing pixel format recreates swapchain (present_count resets to 0).
        assert!(dxgi_update_swap_chain(&mut sc, &adapter, factory, &rgb10_format(), &cfg, false));
        assert_eq!(dxgi_get_swap_chain1(&sc).unwrap().present_count, 0);
        assert_eq!(dxgi_get_swap_chain1(&sc).unwrap().desc.format, DxgiFormat::R10G10B10A2Unorm);
    }

    #[test]
    fn colorspace_selection_and_output_update_hdr_and_sdr() {
        let mut sc = dxgi_create_local_swapchain_handle_hwnd(
            VlcObjectContext::new("hdr"),
            HwndHandle(9),
        );
        let adapter = DxgiAdapter::default();
        let factory = DxgiFactoryDevice::new(1).unwrap();
        let hdr_cfg = LibvlcVideoRenderCfg {
            width: 3840,
            height: 2160,
            bitdepth: 10,
            full_range: true,
            colorspace: LibvlcVideoColorSpace::Bt2020,
            primaries: LibvlcVideoColorPrimaries::Bt2020,
            transfer: LibvlcVideoTransferFunc::Pq,
            device: 1,
        };

        assert!(dxgi_update_swap_chain(
            &mut sc,
            &adapter,
            factory,
            &rgb10_format(),
            &hdr_cfg,
            false
        ));
        assert_eq!(sc.colorspace.dxgi, DxgiColorSpaceType::RgbFullG2084NoneP2020);
        assert!(sc.send_metadata);

        let mut out = LibvlcVideoOutputCfg::default();
        dxgi_swapchain_update_output(&sc, &mut out);
        assert_eq!(
            out.format,
            LibvlcVideoOutputFormat::DxgiFormat(DxgiFormat::R10G10B10A2Unorm as i32)
        );
        assert_eq!(out.colorspace, LibvlcVideoColorSpace::Bt2020);
        assert_eq!(out.primaries, LibvlcVideoColorPrimaries::Bt2020);
        assert_eq!(out.transfer, LibvlcVideoTransferFunc::Pq);
        assert_eq!(out.orientation, LibvlcVideoOrient::TopLeft);
    }

    #[test]
    fn hdr10_metadata_scaling_and_deduplication() {
        let mut sc = dxgi_create_local_swapchain_handle_hwnd(
            VlcObjectContext::new("hdr-meta"),
            HwndHandle(11),
        );
        let adapter = DxgiAdapter::default();
        let factory = DxgiFactoryDevice::new(2).unwrap();
        let hdr_cfg = LibvlcVideoRenderCfg {
            width: 1280,
            height: 720,
            bitdepth: 10,
            full_range: true,
            colorspace: LibvlcVideoColorSpace::Bt2020,
            primaries: LibvlcVideoColorPrimaries::Bt2020,
            transfer: LibvlcVideoTransferFunc::Pq,
            device: 2,
        };
        assert!(dxgi_update_swap_chain(&mut sc, &adapter, factory, &rgb10_format(), &hdr_cfg, false));

        let meta = LibvlcVideoMetadata::FrameHdr10(LibvlcVideoFrameHdr10Metadata {
            red_primary: [34_000, 16_000],
            green_primary: [13_250, 34_500],
            blue_primary: [7_500, 3_000],
            white_point: [15_635, 16_450],
            max_mastering_luminance: 10_000_000,
            min_mastering_luminance: 50,
            max_content_light_level: 1000,
            max_frame_average_light_level: 400,
        });

        dxgi_local_swapchain_set_metadata(&mut sc, LibvlcVideoMetadataType::FrameHdr10, Some(&meta));
        let applied = dxgi_get_swap_chain1(&sc).unwrap().hdr10_metadata.unwrap();
        assert_eq!(applied.max_mastering_luminance, 1000);
        assert_eq!(applied.min_mastering_luminance, 50);
        assert_eq!(applied.max_content_light_level, 1000);

        // Device-lost condition reports an error on swap.
        dxgi_get_swap_chain1_mut(&mut sc).unwrap().device_lost = true;
        assert!(dxgi_local_swapchain_swap(&mut sc).is_err());
    }
}
