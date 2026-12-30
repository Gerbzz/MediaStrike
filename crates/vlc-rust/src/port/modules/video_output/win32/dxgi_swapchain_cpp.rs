//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/dxgi_swapchain.cpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/win32/dxgi_swapchain.cpp` (and `dxgi_swapchain.h`)
//! - Copyright (C) 2014-2021 VLC authors and VideoLAN
//! - Authors: Martell Malone, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements safe pure-Rust DXGI swapchain state management,
//! color-space selection/scoring, swapchain descriptor construction, HDR10
//! mastering metadata deduplication, and output configuration updates via
//! trait-abstracted DXGI/DirectComposition backends.

use std::fmt;

use crate::prelude::*;

/// Number of buffers allocated in the DXGI swapchain (`DXGI_SWAP_FRAME_COUNT`).
pub const DXGI_SWAP_FRAME_COUNT: u32 = 3;

/// Full dynamic range (0–255) flag (`DXGI_COLOR_RANGE_FULL`).
pub const DXGI_COLOR_RANGE_FULL: bool = true;

/// Studio/limited dynamic range (16–235) flag (`DXGI_COLOR_RANGE_STUDIO`).
pub const DXGI_COLOR_RANGE_STUDIO: bool = false;

/// `DXGI_USAGE_RENDER_TARGET_OUTPUT`.
pub const DXGI_USAGE_RENDER_TARGET_OUTPUT: u32 = 1 << (1 + 4);

/// `DXGI_HDR_METADATA_TYPE_HDR10`.
pub const DXGI_HDR_METADATA_TYPE_HDR10: u32 = 1;

/// `DXGI_ERROR_INVALID_CALL` HRESULT.
pub const DXGI_ERROR_INVALID_CALL: u32 = 0x887A_0001;

/// `DXGI_ERROR_DEVICE_REMOVED` HRESULT.
pub const DXGI_ERROR_DEVICE_REMOVED: u32 = 0x887A_0005;

/// `DXGI_ERROR_DEVICE_RESET` HRESULT.
pub const DXGI_ERROR_DEVICE_RESET: u32 = 0x887A_0007;

/// Maximum shader resource views per format (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum render targets per format (`DXGI_MAX_RENDER_TARGET`).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// `DXGI_FORMAT` identifier wrapper.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DxgiFormat(pub u32);

impl DxgiFormat {
    pub const UNKNOWN: Self = Self(0);
    pub const R10G10B10A2_UNORM: Self = Self(24);
    pub const R8G8B8A8_UNORM: Self = Self(28);
    pub const B8G8R8A8_UNORM: Self = Self(87);
    pub const NV12: Self = Self(103);
    pub const P010: Self = Self(104);
}

/// `DXGI_COLOR_SPACE_TYPE` constants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiColorSpaceType {
    #[default]
    RgbFullG22NoneP709 = 0,
    RgbFullG10NoneP709 = 1,
    RgbStudioG22NoneP709 = 2,
    RgbStudioG22NoneP2020 = 3,
    Reserved = 4,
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
    YcbcrStudioG22TopleftP2020 = 15,
    YcbcrStudioG2084TopleftP2020 = 16,
    RgbFullG22NoneP2020 = 17,
    YcbcrStudioGhlgTopleftP2020 = 18,
    YcbcrFullGhlgTopleftP2020 = 19,
    Custom = 0xFFFF_FFFF,
}

/// `DXGI_SWAP_EFFECT` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiSwapEffect {
    Discard = 0,
    Sequential = 1,
    FlipSequential = 3,
    #[default]
    FlipDiscard = 4,
}

/// `DXGI_SCALING` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiScaling {
    #[default]
    Stretch = 0,
    None = 1,
    AspectRatioStretch = 2,
}

/// `DXGI_ALPHA_MODE` values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiAlphaMode {
    #[default]
    Unspecified = 0,
    Premultiplied = 1,
    Straight = 2,
    Ignore = 3,
}

/// Color axis (`video_color_axis`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoColorAxis {
    Rgb,
    Ycbcr,
}

/// Swapchain surface backing kind (`swapchain_surface_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SwapchainSurfaceType {
    Hwnd,
    DComp,
}

/// Video color primaries (`video_color_primaries_t` / `libvlc_video_color_primaries_t`).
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
    /// Upstream `COLOR_PRIMARIES_BT601` alias (`COLOR_PRIMARIES_BT601_525`).
    pub const BT601: Self = Self::Bt601_525;
}

/// Video transfer function (`video_transfer_func_t` / `libvlc_video_transfer_func_t`).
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
    /// Upstream `TRANSFER_FUNC_10` alias (`TRANSFER_FUNC_LINEAR`).
    pub const G10: Self = Self::Linear;
    /// Upstream `TRANSFER_FUNC_22` alias (`TRANSFER_FUNC_SRGB`).
    pub const G22: Self = Self::Srgb;
    /// Upstream `TRANSFER_FUNC_2084` / `libvlc_video_transfer_func_PQ` alias.
    pub const G2084: Self = Self::SmpteSt2084;
}

/// Video color space (`video_color_space_t` / `libvlc_video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video output orientation (`libvlc_video_orient_t`).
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

/// Metadata kind (`libvlc_video_metadata_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMetadataType {
    FrameHdr10 = 0,
}

/// Descriptor mapping DXGI color space enum values to VLC colorimetry (`dxgi_color_space`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DxgiColorSpace {
    pub dxgi: DxgiColorSpaceType,
    pub name: Option<&'static str>,
    pub axis: VideoColorAxis,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub color: VideoColorSpace,
    pub b_full_range: bool,
}

/// Sentinel color space matching the null-terminated end entry of `color_spaces[]`.
pub const RESERVED_COLOR_SPACE: DxgiColorSpace = DxgiColorSpace {
    dxgi: DxgiColorSpaceType::Reserved,
    name: None,
    axis: VideoColorAxis::Rgb,
    primaries: VideoColorPrimaries::Undef,
    transfer: VideoTransferFunc::Undef,
    color: VideoColorSpace::Undef,
    b_full_range: false,
};

macro_rules! dxgi_map {
    ($dxgi:expr, $axis_str:expr, $prim_str:expr, $gamma_str:expr, $range_str:expr, $axis:expr, $prim:expr, $transfer:expr, $color:expr, $range:expr) => {
        DxgiColorSpace {
            dxgi: $dxgi,
            name: Some(concat!(
                $axis_str,
                " Rec.",
                $prim_str,
                " gamma:",
                $gamma_str,
                " range:",
                $range_str
            )),
            axis: $axis,
            primaries: $prim,
            transfer: $transfer,
            color: $color,
            b_full_range: $range,
        }
    };
}

/// Exact table of supported DXGI swapchain color spaces from `dxgi_swapchain.cpp`.
pub const COLOR_SPACES: &[DxgiColorSpace] = &[
    dxgi_map!(
        DxgiColorSpaceType::RgbFullG22NoneP709,
        "RGB", "709", "22", "FULL",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt709,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt709,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG22LeftP601,
        "YCBCR", "601", "22", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::BT601,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt601,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrFullG22LeftP601,
        "YCBCR", "601", "22", "FULL",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::BT601,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt601,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbFullG10NoneP709,
        "RGB", "709", "10", "FULL",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt709,
        VideoTransferFunc::G10,
        VideoColorSpace::Bt709,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbStudioG22NoneP709,
        "RGB", "709", "22", "STUDIO",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt709,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt709,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG22LeftP709,
        "YCBCR", "709", "22", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt709,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt709,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrFullG22LeftP709,
        "YCBCR", "709", "22", "FULL",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt709,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt709,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbStudioG22NoneP2020,
        "RGB", "2020", "22", "STUDIO",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG22LeftP2020,
        "YCBCR", "2020", "22", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrFullG22LeftP2020,
        "YCBCR", "2020", "22", "FULL",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG22TopleftP2020,
        "YCBCR", "2020", "22", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbFullG22NoneP2020,
        "RGB", "2020", "22", "FULL",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G22,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbFullG2084NoneP2020,
        "RGB", "2020", "2084", "FULL",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G2084,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_FULL
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG2084LeftP2020,
        "YCBCR", "2020", "2084", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G2084,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::RgbStudioG2084NoneP2020,
        "RGB", "2020", "2084", "STUDIO",
        VideoColorAxis::Rgb,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G2084,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioG2084TopleftP2020,
        "YCBCR", "2020", "2084", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::G2084,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrStudioGhlgTopleftP2020,
        "YCBCR", "2020", "HLG", "STUDIO",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::Hlg,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_STUDIO
    ),
    dxgi_map!(
        DxgiColorSpaceType::YcbcrFullGhlgTopleftP2020,
        "YCBCR", "2020", "HLG", "FULL",
        VideoColorAxis::Ycbcr,
        VideoColorPrimaries::Bt2020,
        VideoTransferFunc::Hlg,
        VideoColorSpace::Bt2020,
        DXGI_COLOR_RANGE_FULL
    ),
    RESERVED_COLOR_SPACE,
];

/// Direct3D/DXGI pixel format descriptor (`d3d_format_t`).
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
            format_texture: DxgiFormat::UNKNOWN,
            alpha_texture: DxgiFormat::UNKNOWN,
            fourcc: VlcFourcc::default(),
            bits_per_channel: 0,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 0,
            resource_format: [DxgiFormat::UNKNOWN; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Render configuration input (`libvlc_video_render_cfg_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: VideoColorSpace,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
}

/// Output configuration returned to LibVLC (`libvlc_video_output_cfg_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct LibvlcVideoOutputCfg {
    pub dxgi_format: DxgiFormat,
    pub full_range: bool,
    pub colorspace: VideoColorSpace,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
}

/// Input HDR10 mastering metadata (`libvlc_video_frame_hdr10_metadata_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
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

/// DXGI HDR10 metadata payload (`DXGI_HDR_METADATA_HDR10`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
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

/// `DXGI_SAMPLE_DESC`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DxgiSampleDesc {
    pub count: u32,
    pub quality: u32,
}

/// `DXGI_SWAP_CHAIN_DESC1`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DxgiSwapChainDesc1 {
    pub width: u32,
    pub height: u32,
    pub format: DxgiFormat,
    pub stereo: bool,
    pub sample_desc: DxgiSampleDesc,
    pub buffer_usage: u32,
    pub buffer_count: u32,
    pub scaling: DxgiScaling,
    pub swap_effect: DxgiSwapEffect,
    pub alpha_mode: DxgiAlphaMode,
    pub flags: u32,
}

/// `DXGI_OUTPUT_DESC1` subset used by swapchain color-space selection.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DxgiOutputDesc1 {
    pub bits_per_color: u32,
    pub color_space: DxgiColorSpaceType,
    pub max_full_frame_luminance: f32,
}

/// `DXGI_PRESENT_PARAMETERS`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DxgiPresentParameters {
    pub dirty_rects_count: u32,
    pub has_scroll_rect: bool,
    pub has_scroll_offset: bool,
}

/// Windows OS tier controlling swapchain `SwapEffect` fallback in `FillSwapChainDesc`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum WindowsVersionTier {
    #[default]
    Win10OrGreater,
    Win8OrGreater,
    Win7OrOlder,
}

/// Log severity corresponding to VLC's `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum DxgiLogLevel {
    Dbg,
    Warn,
    Err,
}

/// Recorded diagnostic log message from swapchain operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DxgiLogEntry {
    pub level: DxgiLogLevel,
    pub message: String,
}

/// Safe representation of the `swapchainSurface` union.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SwapchainSurface {
    Hwnd { hwnd: u64 },
    DComp { device_id: u64, visual_id: u64 },
}

impl SwapchainSurface {
    pub const fn surface_type(self) -> SwapchainSurfaceType {
        match self {
            Self::Hwnd { .. } => SwapchainSurfaceType::Hwnd,
            Self::DComp { .. } => SwapchainSurfaceType::DComp,
        }
    }
}

/// Trait abstracting `IDXGISwapChain1` / `IDXGISwapChain3` / `IDXGISwapChain4`.
pub trait DxgiSwapChainBackend {
    fn resize_buffers(
        &mut self,
        buffer_count: u32,
        width: u32,
        height: u32,
        new_format: DxgiFormat,
        swap_chain_flags: u32,
    ) -> Result<(), u32>;

    fn present1(
        &mut self,
        sync_interval: u32,
        present_flags: u32,
        params: &DxgiPresentParameters,
    ) -> Result<(), u32>;

    fn supports_swap_chain3(&self) -> bool;

    fn check_color_space_support(&self, color_space: DxgiColorSpaceType) -> Result<u32, u32>;

    fn set_color_space1(&mut self, color_space: DxgiColorSpaceType) -> Result<(), u32>;

    fn get_containing_output_desc1(&self) -> Result<DxgiOutputDesc1, u32>;

    fn supports_swap_chain4(&self) -> bool;

    fn set_hdr_metadata(
        &mut self,
        metadata_type: u32,
        metadata: &DxgiHdrMetadataHdr10,
    ) -> Result<(), u32>;
}

/// Trait abstracting `IDXGIFactory2` and DirectComposition visual binding.
pub trait DxgiFactoryBackend {
    fn create_swap_chain_for_hwnd(
        &mut self,
        hwnd: u64,
        desc: &DxgiSwapChainDesc1,
    ) -> Result<Box<dyn DxgiSwapChainBackend>, u32>;

    fn create_swap_chain_for_composition(
        &mut self,
        desc: &DxgiSwapChainDesc1,
    ) -> Result<Box<dyn DxgiSwapChainBackend>, u32>;

    fn commit_dcomp_visual(&mut self, _device_id: u64, _visual_id: u64) {}
}

/// Checks whether VLC's rendering pipeline can convert from `src` to `dst`
/// (`canHandleConversion`).
pub fn can_handle_conversion(src: &DxgiColorSpace, dst: &DxgiColorSpace) -> bool {
    if src == dst {
        return true;
    }
    if src.primaries == VideoColorPrimaries::Bt2020 {
        return true;
    }
    if dst.transfer == VideoTransferFunc::Bt709 {
        return true;
    }
    false
}

/// Pure-Rust representation of `struct dxgi_swapchain`.
pub struct DxgiSwapchain {
    pixel_format: Option<D3dFormat>,
    colorspace: Option<&'static DxgiColorSpace>,
    surface: SwapchainSurface,
    swapchain: Option<Box<dyn DxgiSwapChainBackend>>,
    send_metadata: bool,
    hdr10: DxgiHdrMetadataHdr10,
    logged_capabilities: bool,
    windows_tier: WindowsVersionTier,
    logs: Vec<DxgiLogEntry>,
}

impl fmt::Debug for DxgiSwapchain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DxgiSwapchain")
            .field("pixel_format", &self.pixel_format)
            .field("colorspace", &self.colorspace)
            .field("surface", &self.surface)
            .field("has_swapchain", &self.swapchain.is_some())
            .field("send_metadata", &self.send_metadata)
            .field("hdr10", &self.hdr10)
            .field("logged_capabilities", &self.logged_capabilities)
            .field("windows_tier", &self.windows_tier)
            .finish()
    }
}

impl DxgiSwapchain {
    /// Creates an HWND-backed swapchain handle (`DXGI_CreateLocalSwapchainHandleHwnd`).
    pub fn new_hwnd(hwnd: u64) -> Self {
        Self {
            pixel_format: None,
            colorspace: None,
            surface: SwapchainSurface::Hwnd { hwnd },
            swapchain: None,
            send_metadata: false,
            hdr10: DxgiHdrMetadataHdr10::default(),
            logged_capabilities: false,
            windows_tier: WindowsVersionTier::Win10OrGreater,
            logs: Vec::new(),
        }
    }

    /// Creates a DirectComposition-backed swapchain handle (`DXGI_CreateLocalSwapchainHandleDComp`).
    pub fn new_dcomp(device_id: u64, visual_id: u64) -> Self {
        Self {
            pixel_format: None,
            colorspace: None,
            surface: SwapchainSurface::DComp {
                device_id,
                visual_id,
            },
            swapchain: None,
            send_metadata: false,
            hdr10: DxgiHdrMetadataHdr10::default(),
            logged_capabilities: false,
            windows_tier: WindowsVersionTier::Win10OrGreater,
            logs: Vec::new(),
        }
    }

    /// Configures the simulated Windows version tier used by `fill_swap_chain_desc`.
    pub fn set_windows_tier(&mut self, tier: WindowsVersionTier) {
        self.windows_tier = tier;
    }

    pub fn surface_type(&self) -> SwapchainSurfaceType {
        self.surface.surface_type()
    }

    pub fn surface(&self) -> SwapchainSurface {
        self.surface
    }

    pub fn pixel_format(&self) -> Option<&D3dFormat> {
        self.pixel_format.as_ref()
    }

    pub fn colorspace(&self) -> Option<&'static DxgiColorSpace> {
        self.colorspace
    }

    pub fn swapchain(&self) -> Option<&dyn DxgiSwapChainBackend> {
        self.swapchain.as_deref()
    }

    pub fn swapchain_mut(&mut self) -> Option<&mut (dyn DxgiSwapChainBackend + 'static)> {
        self.swapchain.as_deref_mut()
    }

    pub fn send_metadata(&self) -> bool {
        self.send_metadata
    }

    pub fn hdr10(&self) -> &DxgiHdrMetadataHdr10 {
        &self.hdr10
    }

    pub fn logs(&self) -> &[DxgiLogEntry] {
        &self.logs
    }

    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }

    fn log_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(DxgiLogEntry {
            level: DxgiLogLevel::Dbg,
            message: message.into(),
        });
    }

    fn log_warn(&mut self, message: impl Into<String>) {
        self.logs.push(DxgiLogEntry {
            level: DxgiLogLevel::Warn,
            message: message.into(),
        });
    }

    fn log_err(&mut self, message: impl Into<String>) {
        self.logs.push(DxgiLogEntry {
            level: DxgiLogLevel::Err,
            message: message.into(),
        });
    }

    /// Populates `DXGI_SWAP_CHAIN_DESC1` (`FillSwapChainDesc`).
    pub fn fill_swap_chain_desc(
        &self,
        width: u32,
        height: u32,
    ) -> VlcResult<DxgiSwapChainDesc1> {
        let format = self
            .pixel_format
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("swapchain pixelFormat is not set".into()))?
            .format_texture;

        let mut out = DxgiSwapChainDesc1 {
            width,
            height,
            format,
            stereo: false,
            sample_desc: DxgiSampleDesc {
                count: 1,
                quality: 0,
            },
            buffer_usage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            buffer_count: DXGI_SWAP_FRAME_COUNT,
            scaling: DxgiScaling::Stretch,
            swap_effect: DxgiSwapEffect::FlipDiscard,
            alpha_mode: DxgiAlphaMode::Unspecified,
            flags: 0,
        };

        match self.windows_tier {
            WindowsVersionTier::Win10OrGreater => {
                out.swap_effect = DxgiSwapEffect::FlipDiscard;
            }
            WindowsVersionTier::Win8OrGreater => {
                out.swap_effect = DxgiSwapEffect::FlipSequential;
            }
            WindowsVersionTier::Win7OrOlder => {
                out.swap_effect = DxgiSwapEffect::Discard;
                out.buffer_count = 1;
            }
        }

        Ok(out)
    }

    /// Selects and applies the best matching swapchain color space (`DXGI_SelectSwapchainColorspace`).
    pub fn select_swapchain_colorspace(
        &mut self,
        cfg: &LibvlcVideoRenderCfg,
        match_display: bool,
    ) {
        let mut best: usize = 0;

        let can_use_sc3 = self
            .swapchain
            .as_ref()
            .is_some_and(|sc| sc.supports_swap_chain3());

        if !can_use_sc3 {
            self.log_warn("could not get a IDXGISwapChain3");
        } else {
            let mut best_idx: Option<usize> = None;
            let mut best_score: i32 = 0;
            let already_logged = self.logged_capabilities;

            // Collect support flags first so we do not borrow `self.swapchain` across log calls.
            let mut support_results = [0u32; COLOR_SPACES.len()];
            let mut support_ok = [false; COLOR_SPACES.len()];
            if let Some(sc) = self.swapchain.as_ref() {
                for (i, cs) in COLOR_SPACES.iter().enumerate() {
                    if cs.name.is_none() {
                        break;
                    }
                    if let Ok(support) = sc.check_color_space_support(cs.dxgi) {
                        support_ok[i] = true;
                        support_results[i] = support;
                    }
                }
            }

            for (i, cs) in COLOR_SPACES.iter().enumerate() {
                let Some(name) = cs.name else {
                    break;
                };
                if support_ok[i] && support_results[i] != 0 {
                    if !already_logged {
                        self.log_dbg(format!("supports colorspace {name}"));
                    }
                    let mut score = 0;
                    if cs.primaries == cfg.primaries {
                        score += 1;
                    }
                    if cs.color == cfg.colorspace {
                        score += 2;
                    }
                    if cs.transfer == cfg.transfer
                        || (cs.transfer == VideoTransferFunc::SmpteSt2084
                            && cfg.transfer == VideoTransferFunc::Hlg)
                    {
                        score += 1;
                    }
                    if cs.b_full_range == cfg.full_range {
                        score += 1;
                    }
                    if score > best_score || (score != 0 && best_idx.is_none()) {
                        best_idx = Some(i);
                        best_score = score;
                    }
                }
            }
            self.logged_capabilities = true;

            best = match best_idx {
                Some(i) => i,
                None => {
                    let fallback_name = COLOR_SPACES[0].name.unwrap_or("unknown");
                    self.log_warn(format!("no matching colorspace found force {fallback_name}"));
                    0
                }
            };

            if match_display {
                if let Some(desc1) = self
                    .swapchain
                    .as_ref()
                    .and_then(|sc| sc.get_containing_output_desc1().ok())
                {
                    let mut csp: Option<&'static DxgiColorSpace> = None;
                    for (i, cs) in COLOR_SPACES.iter().enumerate() {
                        if cs.name.is_none() {
                            break;
                        }
                        if cs.dxgi == desc1.color_space {
                            if !can_handle_conversion(&COLOR_SPACES[best], cs) {
                                self.log_warn(format!(
                                    "Can't handle conversion to screen format {}",
                                    cs.name.unwrap_or("unknown")
                                ));
                            } else {
                                best = i;
                                csp = Some(cs);
                            }
                            break;
                        }
                    }

                    self.log_dbg(format!(
                        "Output max luminance: {:.1}, colorspace {}, bits per pixel {}",
                        desc1.max_full_frame_luminance,
                        csp.and_then(|c| c.name).unwrap_or("unknown"),
                        desc1.bits_per_color
                    ));
                }
            }

            let target_dxgi = COLOR_SPACES[best].dxgi;
            let target_name = COLOR_SPACES[best].name.unwrap_or("unknown");
            let set_res = self
                .swapchain
                .as_mut()
                .map(|sc| sc.set_color_space1(target_dxgi));
            match set_res {
                Some(Ok(())) => self.log_dbg(format!("using colorspace {target_name}")),
                Some(Err(hr)) => self.log_err(format!(
                    "Failed to set colorspace {target_name}. (hr=0x{hr:X})"
                )),
                None => {}
            }
        }

        let chosen = &COLOR_SPACES[best];
        self.colorspace = Some(chosen);
        self.send_metadata = chosen.transfer == cfg.transfer
            && chosen.primaries == cfg.primaries
            && chosen.color == cfg.colorspace;
    }

    fn create_swapchain_hwnd(
        &mut self,
        factory: &mut dyn DxgiFactoryBackend,
        hwnd: u64,
        width: u32,
        height: u32,
    ) {
        if hwnd == 0 {
            self.log_err("missing a HWND to create the swapchain");
            return;
        }

        let Ok(mut scd) = self.fill_swap_chain_desc(width, height) else {
            self.log_err("Could not build swapchain description");
            return;
        };

        let mut res = factory.create_swap_chain_for_hwnd(hwnd, &scd);
        if res.as_ref().err() == Some(&DXGI_ERROR_INVALID_CALL)
            && scd.format == DxgiFormat::R10G10B10A2_UNORM
        {
            self.log_warn("10 bits swapchain failed, try 8 bits");
            scd.format = DxgiFormat::R8G8B8A8_UNORM;
            res = factory.create_swap_chain_for_hwnd(hwnd, &scd);
        }

        match res {
            Ok(sc) => self.swapchain = Some(sc),
            Err(hr) => self.log_err(format!("Could not create the SwapChain. (hr=0x{hr:X})")),
        }
    }

    fn create_swapchain_dcomp(
        &mut self,
        factory: &mut dyn DxgiFactoryBackend,
        device_id: u64,
        visual_id: u64,
        width: u32,
        height: u32,
    ) {
        if device_id == 0 || visual_id == 0 {
            self.log_err("missing a HWND to create the swapchain");
            return;
        }

        let Ok(mut scd) = self.fill_swap_chain_desc(width, height) else {
            self.log_err("Could not build swapchain description");
            return;
        };
        scd.scaling = DxgiScaling::Stretch;
        scd.swap_effect = DxgiSwapEffect::FlipSequential;
        scd.alpha_mode = DxgiAlphaMode::Ignore;

        let mut res = factory.create_swap_chain_for_composition(&scd);
        if res.as_ref().err() == Some(&DXGI_ERROR_INVALID_CALL)
            && scd.format == DxgiFormat::R10G10B10A2_UNORM
        {
            self.log_warn("10 bits swapchain failed, try 8 bits");
            scd.format = DxgiFormat::R8G8B8A8_UNORM;
            res = factory.create_swap_chain_for_composition(&scd);
        }

        match res {
            Ok(sc) => {
                self.swapchain = Some(sc);
                factory.commit_dcomp_visual(device_id, visual_id);
            }
            Err(hr) => self.log_err(format!("Could not create the SwapChain. (hr=0x{hr:X})")),
        }
    }

    /// Presents the backbuffer (`DXGI_LocalSwapchainSwap`).
    pub fn swap(&mut self) {
        let present_params = DxgiPresentParameters::default();
        let res = self
            .swapchain
            .as_mut()
            .map(|sc| sc.present1(0, 0, &present_params));

        if let Some(Err(hr)) = res {
            if hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET {
                self.log_err(format!("SwapChain Present failed. (hr=0x{hr:X})"));
            }
        }
    }

    /// Updates HDR10 mastering metadata on the swapchain if changed (`DXGI_LocalSwapchainSetMetadata`).
    pub fn set_metadata(
        &mut self,
        metadata_type: LibvlcVideoMetadataType,
        metadata: Option<&LibvlcVideoFrameHdr10Metadata>,
    ) {
        if metadata_type != LibvlcVideoMetadataType::FrameHdr10 {
            return;
        }
        let Some(p_hdr10) = metadata else {
            return;
        };
        if !self.send_metadata {
            return;
        }
        let Some(sc) = self.swapchain.as_mut() else {
            return;
        };
        if !sc.supports_swap_chain4() {
            return;
        }

        let hdr10 = DxgiHdrMetadataHdr10 {
            green_primary: p_hdr10.green_primary,
            blue_primary: p_hdr10.blue_primary,
            red_primary: p_hdr10.red_primary,
            white_point: p_hdr10.white_point,
            max_mastering_luminance: p_hdr10.max_mastering_luminance / 10_000,
            min_mastering_luminance: p_hdr10.min_mastering_luminance,
            max_content_light_level: p_hdr10.max_content_light_level,
            max_frame_average_light_level: p_hdr10.max_frame_average_light_level,
        };

        if self.hdr10 != hdr10 {
            self.hdr10 = hdr10;
            let _ = sc.set_hdr_metadata(DXGI_HDR_METADATA_TYPE_HDR10, &self.hdr10);
        }
    }

    /// Exports the active swapchain output settings (`DXGI_SwapchainUpdateOutput`).
    pub fn update_output(&self) -> VlcResult<LibvlcVideoOutputCfg> {
        let pixel_format = self
            .pixel_format
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("swapchain pixelFormat is not set".into()))?;
        let colorspace = self
            .colorspace
            .ok_or_else(|| VlcError::InvalidArg("swapchain colorspace is not set".into()))?;

        Ok(LibvlcVideoOutputCfg {
            dxgi_format: pixel_format.format_texture,
            full_range: colorspace.b_full_range,
            colorspace: colorspace.color,
            primaries: colorspace.primaries,
            transfer: colorspace.transfer,
            orientation: LibvlcVideoOrient::TopLeft,
        })
    }

    /// Creates or resizes the swapchain and re-selects its color space (`DXGI_UpdateSwapChain`).
    pub fn update_swap_chain(
        &mut self,
        factory: &mut dyn DxgiFactoryBackend,
        new_pixel_format: &D3dFormat,
        cfg: &LibvlcVideoRenderCfg,
        match_display: bool,
    ) -> bool {
        // 0 dimensions are not allowed, a value of 8 is used otherwise
        let width = if cfg.width != 0 { cfg.width } else { 8 };
        let height = if cfg.height != 0 { cfg.height } else { 8 };

        if self.swapchain.is_some() && self.pixel_format.as_ref() != Some(new_pixel_format) {
            // the pixel format changed, we need a new swapchain
            self.swapchain = None;
            self.logged_capabilities = false;
        }

        if self.swapchain.is_none() {
            self.pixel_format = Some(new_pixel_format.clone());
            match self.surface {
                SwapchainSurface::DComp {
                    device_id,
                    visual_id,
                } => self.create_swapchain_dcomp(factory, device_id, visual_id, width, height),
                SwapchainSurface::Hwnd { hwnd } => {
                    self.create_swapchain_hwnd(factory, hwnd, width, height)
                }
            }
        }

        let resize_res = match self.swapchain.as_mut() {
            Some(sc) => sc.resize_buffers(0, width, height, DxgiFormat::UNKNOWN, 0),
            None => return false,
        };

        if let Err(hr) = resize_res {
            self.log_err(format!("Failed to resize the backbuffer. (hr=0x{hr:X})"));
            return false;
        }

        self.select_swapchain_colorspace(cfg, match_display);
        true
    }
}

/// Free-function wrapper matching `DXGI_CreateLocalSwapchainHandleHwnd`.
pub fn dxgi_create_local_swapchain_handle_hwnd(hwnd: u64) -> DxgiSwapchain {
    DxgiSwapchain::new_hwnd(hwnd)
}

/// Free-function wrapper matching `DXGI_CreateLocalSwapchainHandleDComp`.
pub fn dxgi_create_local_swapchain_handle_dcomp(
    device_id: u64,
    visual_id: u64,
) -> DxgiSwapchain {
    DxgiSwapchain::new_dcomp(device_id, visual_id)
}

/// Free-function wrapper matching `DXGI_LocalSwapchainCleanupDevice`.
pub fn dxgi_local_swapchain_cleanup_device(display: DxgiSwapchain) {
    drop(display);
}

/// Free-function wrapper matching `DXGI_SelectSwapchainColorspace`.
pub fn dxgi_select_swapchain_colorspace(
    display: &mut DxgiSwapchain,
    cfg: &LibvlcVideoRenderCfg,
    match_display: bool,
) {
    display.select_swapchain_colorspace(cfg, match_display);
}

/// Free-function wrapper matching `DXGI_LocalSwapchainSwap`.
pub fn dxgi_local_swapchain_swap(display: &mut DxgiSwapchain) {
    display.swap();
}

/// Free-function wrapper matching `DXGI_LocalSwapchainSetMetadata`.
pub fn dxgi_local_swapchain_set_metadata(
    display: &mut DxgiSwapchain,
    metadata_type: LibvlcVideoMetadataType,
    metadata: Option<&LibvlcVideoFrameHdr10Metadata>,
) {
    display.set_metadata(metadata_type, metadata);
}

/// Free-function wrapper matching `DXGI_SwapchainUpdateOutput`.
pub fn dxgi_swapchain_update_output(display: &DxgiSwapchain) -> VlcResult<LibvlcVideoOutputCfg> {
    display.update_output()
}

/// Free-function wrapper matching `DXGI_UpdateSwapChain`.
pub fn dxgi_update_swap_chain(
    display: &mut DxgiSwapchain,
    factory: &mut dyn DxgiFactoryBackend,
    new_pixel_format: &D3dFormat,
    cfg: &LibvlcVideoRenderCfg,
    match_display: bool,
) -> bool {
    display.update_swap_chain(factory, new_pixel_format, cfg, match_display)
}

/// Free-function wrapper matching `DXGI_GetPixelFormat`.
pub fn dxgi_get_pixel_format(display: &DxgiSwapchain) -> Option<&D3dFormat> {
    display.pixel_format()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockState {
        created_hwnd_descs: Vec<DxgiSwapChainDesc1>,
        created_dcomp_descs: Vec<DxgiSwapChainDesc1>,
        dcomp_commits: Vec<(u64, u64)>,
        resizes: Vec<(u32, u32, u32, DxgiFormat, u32)>,
        selected_colorspaces: Vec<DxgiColorSpaceType>,
        hdr_metadata_calls: Vec<DxgiHdrMetadataHdr10>,
        present_calls: u32,
    }

    struct MockSwapChain {
        state: Rc<RefCell<MockState>>,
        supported_cs: Vec<DxgiColorSpaceType>,
        output_desc1: Option<DxgiOutputDesc1>,
        supports_sc3: bool,
        supports_sc4: bool,
        present_err: Option<u32>,
    }

    impl DxgiSwapChainBackend for MockSwapChain {
        fn resize_buffers(
            &mut self,
            buffer_count: u32,
            width: u32,
            height: u32,
            new_format: DxgiFormat,
            swap_chain_flags: u32,
        ) -> Result<(), u32> {
            self.state.borrow_mut().resizes.push((
                buffer_count,
                width,
                height,
                new_format,
                swap_chain_flags,
            ));
            Ok(())
        }

        fn present1(
            &mut self,
            _sync_interval: u32,
            _present_flags: u32,
            _params: &DxgiPresentParameters,
        ) -> Result<(), u32> {
            self.state.borrow_mut().present_calls += 1;
            match self.present_err {
                Some(hr) => Err(hr),
                None => Ok(()),
            }
        }

        fn supports_swap_chain3(&self) -> bool {
            self.supports_sc3
        }

        fn check_color_space_support(&self, color_space: DxgiColorSpaceType) -> Result<u32, u32> {
            Ok(u32::from(self.supported_cs.contains(&color_space)))
        }

        fn set_color_space1(&mut self, color_space: DxgiColorSpaceType) -> Result<(), u32> {
            self.state
                .borrow_mut()
                .selected_colorspaces
                .push(color_space);
            Ok(())
        }

        fn get_containing_output_desc1(&self) -> Result<DxgiOutputDesc1, u32> {
            self.output_desc1.ok_or(DXGI_ERROR_INVALID_CALL)
        }

        fn supports_swap_chain4(&self) -> bool {
            self.supports_sc4
        }

        fn set_hdr_metadata(
            &mut self,
            _metadata_type: u32,
            metadata: &DxgiHdrMetadataHdr10,
        ) -> Result<(), u32> {
            self.state.borrow_mut().hdr_metadata_calls.push(*metadata);
            Ok(())
        }
    }

    struct MockFactory {
        state: Rc<RefCell<MockState>>,
        supported_cs: Vec<DxgiColorSpaceType>,
        output_desc1: Option<DxgiOutputDesc1>,
        fail_10bit: bool,
        supports_sc3: bool,
        supports_sc4: bool,
        present_err: Option<u32>,
    }

    impl MockFactory {
        fn new(state: Rc<RefCell<MockState>>) -> Self {
            Self {
                state,
                supported_cs: vec![
                    DxgiColorSpaceType::RgbFullG22NoneP709,
                    DxgiColorSpaceType::RgbFullG2084NoneP2020,
                    DxgiColorSpaceType::YcbcrStudioG2084LeftP2020,
                ],
                output_desc1: None,
                fail_10bit: false,
                supports_sc3: true,
                supports_sc4: true,
                present_err: None,
            }
        }

        fn make_sc(&self) -> Box<dyn DxgiSwapChainBackend> {
            Box::new(MockSwapChain {
                state: Rc::clone(&self.state),
                supported_cs: self.supported_cs.clone(),
                output_desc1: self.output_desc1,
                supports_sc3: self.supports_sc3,
                supports_sc4: self.supports_sc4,
                present_err: self.present_err,
            })
        }
    }

    impl DxgiFactoryBackend for MockFactory {
        fn create_swap_chain_for_hwnd(
            &mut self,
            _hwnd: u64,
            desc: &DxgiSwapChainDesc1,
        ) -> Result<Box<dyn DxgiSwapChainBackend>, u32> {
            self.state.borrow_mut().created_hwnd_descs.push(*desc);
            if self.fail_10bit && desc.format == DxgiFormat::R10G10B10A2_UNORM {
                return Err(DXGI_ERROR_INVALID_CALL);
            }
            Ok(self.make_sc())
        }

        fn create_swap_chain_for_composition(
            &mut self,
            desc: &DxgiSwapChainDesc1,
        ) -> Result<Box<dyn DxgiSwapChainBackend>, u32> {
            self.state.borrow_mut().created_dcomp_descs.push(*desc);
            if self.fail_10bit && desc.format == DxgiFormat::R10G10B10A2_UNORM {
                return Err(DXGI_ERROR_INVALID_CALL);
            }
            Ok(self.make_sc())
        }

        fn commit_dcomp_visual(&mut self, device_id: u64, visual_id: u64) {
            self.state
                .borrow_mut()
                .dcomp_commits
                .push((device_id, visual_id));
        }
    }

    fn sample_format(fmt: DxgiFormat) -> D3dFormat {
        D3dFormat {
            name: "TEST".into(),
            format_texture: fmt,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 8,
            ..D3dFormat::default()
        }
    }

    #[test]
    fn color_space_table_and_conversion_rules() {
        assert_eq!(COLOR_SPACES.len(), 19);
        assert!(COLOR_SPACES[18].name.is_none());
        assert_eq!(COLOR_SPACES[18].dxgi, DxgiColorSpaceType::Reserved);

        let bt709_srgb = &COLOR_SPACES[0];
        let bt2020_pq = &COLOR_SPACES[12];
        assert!(can_handle_conversion(bt709_srgb, bt709_srgb));
        assert!(can_handle_conversion(bt2020_pq, bt709_srgb));
        assert!(!can_handle_conversion(bt709_srgb, bt2020_pq));
    }

    #[test]
    fn hwnd_10bit_fallback_zero_dim_clamping_and_output_cfg() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut factory = MockFactory::new(Rc::clone(&state));
        factory.fail_10bit = true;

        let mut sc = dxgi_create_local_swapchain_handle_hwnd(0x1234);
        let fmt10 = sample_format(DxgiFormat::R10G10B10A2_UNORM);
        let cfg = LibvlcVideoRenderCfg {
            width: 0,
            height: 0,
            bitdepth: 10,
            full_range: true,
            colorspace: VideoColorSpace::Bt2020,
            primaries: VideoColorPrimaries::Bt2020,
            transfer: VideoTransferFunc::Hlg,
        };

        assert!(dxgi_update_swap_chain(&mut sc, &mut factory, &fmt10, &cfg, false));

        let st = state.borrow();
        assert_eq!(st.created_hwnd_descs.len(), 2);
        assert_eq!(st.created_hwnd_descs[0].format, DxgiFormat::R10G10B10A2_UNORM);
        assert_eq!(st.created_hwnd_descs[1].format, DxgiFormat::R8G8B8A8_UNORM);
        assert_eq!(st.resizes, vec![(0, 8, 8, DxgiFormat::UNKNOWN, 0)]);
        // HLG source favors 2084 output (`RgbFullG2084NoneP2020`).
        assert_eq!(
            st.selected_colorspaces,
            vec![DxgiColorSpaceType::RgbFullG2084NoneP2020]
        );
        drop(st);

        // HLG != PQ, so send_metadata must be false.
        assert!(!sc.send_metadata());
        let out_cfg = dxgi_swapchain_update_output(&sc).expect("output cfg");
        assert_eq!(out_cfg.dxgi_format, DxgiFormat::R10G10B10A2_UNORM);
        assert_eq!(out_cfg.colorspace, VideoColorSpace::Bt2020);
        assert_eq!(out_cfg.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(out_cfg.orientation, LibvlcVideoOrient::TopLeft);
    }

    #[test]
    fn hdr10_metadata_scaling_and_deduplication() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut factory = MockFactory::new(Rc::clone(&state));
        let mut sc = dxgi_create_local_swapchain_handle_dcomp(10, 20);
        let fmt = sample_format(DxgiFormat::R10G10B10A2_UNORM);
        let cfg = LibvlcVideoRenderCfg {
            width: 1920,
            height: 1080,
            bitdepth: 10,
            full_range: true,
            colorspace: VideoColorSpace::Bt2020,
            primaries: VideoColorPrimaries::Bt2020,
            transfer: VideoTransferFunc::SmpteSt2084,
        };

        assert!(dxgi_update_swap_chain(&mut sc, &mut factory, &fmt, &cfg, false));
        assert!(sc.send_metadata());
        assert_eq!(state.borrow().dcomp_commits, vec![(10, 20)]);
        assert_eq!(
            state.borrow().created_dcomp_descs[0].swap_effect,
            DxgiSwapEffect::FlipSequential
        );
        assert_eq!(
            state.borrow().created_dcomp_descs[0].alpha_mode,
            DxgiAlphaMode::Ignore
        );

        let meta = LibvlcVideoFrameHdr10Metadata {
            red_primary: [34000, 16000],
            green_primary: [13250, 34500],
            blue_primary: [7500, 3000],
            white_point: [15635, 16450],
            max_mastering_luminance: 10_000_000,
            min_mastering_luminance: 50,
            max_content_light_level: 1000,
            max_frame_average_light_level: 400,
        };

        dxgi_local_swapchain_set_metadata(&mut sc, LibvlcVideoMetadataType::FrameHdr10, Some(&meta));
        dxgi_local_swapchain_set_metadata(&mut sc, LibvlcVideoMetadataType::FrameHdr10, Some(&meta));

        let calls = &state.borrow().hdr_metadata_calls;
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].max_mastering_luminance, 1000);
        assert_eq!(calls[0].min_mastering_luminance, 50);
    }

    #[test]
    fn match_display_and_device_lost_present_logging() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut factory = MockFactory::new(Rc::clone(&state));
        factory.output_desc1 = Some(DxgiOutputDesc1 {
            bits_per_color: 10,
            color_space: DxgiColorSpaceType::RgbFullG22NoneP709,
            max_full_frame_luminance: 350.0,
        });
        factory.present_err = Some(DXGI_ERROR_DEVICE_REMOVED);

        let mut sc = dxgi_create_local_swapchain_handle_hwnd(0x42);
        sc.set_windows_tier(WindowsVersionTier::Win7OrOlder);
        let fmt = sample_format(DxgiFormat::B8G8R8A8_UNORM);
        let cfg = LibvlcVideoRenderCfg {
            width: 1280,
            height: 720,
            bitdepth: 10,
            full_range: true,
            colorspace: VideoColorSpace::Bt2020,
            primaries: VideoColorPrimaries::Bt2020,
            transfer: VideoTransferFunc::SmpteSt2084,
        };

        assert!(dxgi_update_swap_chain(&mut sc, &mut factory, &fmt, &cfg, true));
        assert_eq!(state.borrow().created_hwnd_descs[0].buffer_count, 1);
        assert_eq!(
            state.borrow().created_hwnd_descs[0].swap_effect,
            DxgiSwapEffect::Discard
        );
        // BT.2020 source converts to screen BT.709 format.
        assert_eq!(
            state.borrow().selected_colorspaces,
            vec![DxgiColorSpaceType::RgbFullG22NoneP709]
        );

        dxgi_local_swapchain_swap(&mut sc);
        assert!(
            sc.logs()
                .iter()
                .any(|e| e.level == DxgiLogLevel::Err && e.message.contains("SwapChain Present failed"))
        );
        dxgi_local_swapchain_cleanup_device(sc);
    }
}
