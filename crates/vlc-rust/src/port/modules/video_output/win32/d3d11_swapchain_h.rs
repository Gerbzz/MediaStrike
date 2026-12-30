//! Direct3D11 swapchain handled by the display module.
//!
//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/d3d11_swapchain.h`.
//!
//! SPDX-License-Identifier: LGPL-2.1-or-later
//! Copyright (C) 2014-2019 VLC authors and VideoLAN
//! Original authors: Martell Malone <martellmalone@gmail.com>,
//!                   Steve Lhomme <robux4@gmail.com>

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of buffered frames in the DXGI flip-model swapchain (`DXGI_SWAP_FRAME_COUNT`).
pub const DXGI_SWAP_FRAME_COUNT: usize = 3;

/// Maximum render target views per DXGI texture set (`DXGI_MAX_RENDER_TARGET`, e.g. Y + UV for NV12/P010).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Unknown DXGI pixel format (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// 16-bit floating-point RGBA DXGI format (`DXGI_FORMAT_R16G16B16A16_FLOAT`).
pub const DXGI_FORMAT_R16G16B16A16_FLOAT: u32 = 10;

/// 10-bit RGB + 2-bit alpha DXGI format (`DXGI_FORMAT_R10G10B10A2_UNORM`).
pub const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;

/// 8-bit RGBA DXGI format (`DXGI_FORMAT_R8G8B8A8_UNORM`).
pub const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;

/// 8-bit BGRA DXGI format (`DXGI_FORMAT_B8G8R8A8_UNORM`).
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;

/// 8-bit 4:2:0 NV12 DXGI format (`DXGI_FORMAT_NV12`).
pub const DXGI_FORMAT_NV12: u32 = 103;

/// 10-bit 4:2:0 P010 DXGI format (`DXGI_FORMAT_P010`).
pub const DXGI_FORMAT_P010: u32 = 104;

/// Lightweight object descriptor mirroring `vlc_object_t *`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObjectRef {
    pub id: u64,
    pub name: String,
}

impl VlcObjectRef {
    /// Creates a named VLC object reference.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Pure-Rust representation of `d3d11_device_t` from `modules/video_chroma/d3d11_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11Device {
    pub vendor_id: u32,
    pub device_id: u32,
    pub feature_level: u32,
    pub multithread_protected: bool,
    pub supports_10bit: bool,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            vendor_id: 0,
            device_id: 0,
            feature_level: 0xb000, // D3D_FEATURE_LEVEL_11_0
            multithread_protected: true,
            supports_10bit: true,
        }
    }
}

/// Pure-Rust representation of `d3d_format_t` from `modules/video_chroma/dxgi_fmt.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3dFormat {
    pub name: &'static str,
    pub format_texture: u32,
    pub fourcc: VlcFourcc,
    pub bits_per_channel: u8,
    pub bits_for_alpha: u8,
    pub render_targets: usize,
    pub is_yuv: bool,
}

impl Default for D3dFormat {
    fn default() -> Self {
        Self::bgra8()
    }
}

impl D3dFormat {
    /// Standard 8-bit BGRA swapchain format (`DXGI_FORMAT_B8G8R8A8_UNORM`).
    pub const fn bgra8() -> Self {
        Self {
            name: "BGRA",
            format_texture: DXGI_FORMAT_B8G8R8A8_UNORM,
            fourcc: VlcFourcc::from_bytes(*b"BGRA"),
            bits_per_channel: 8,
            bits_for_alpha: 8,
            render_targets: 1,
            is_yuv: false,
        }
    }

    /// Standard 8-bit RGBA swapchain format (`DXGI_FORMAT_R8G8B8A8_UNORM`).
    pub const fn rgba8() -> Self {
        Self {
            name: "RGBA",
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 8,
            bits_for_alpha: 8,
            render_targets: 1,
            is_yuv: false,
        }
    }

    /// 10-bit RGB10A2 swapchain format (`DXGI_FORMAT_R10G10B10A2_UNORM`).
    pub const fn rgb10a2() -> Self {
        Self {
            name: "R10G10B10A2",
            format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 10,
            bits_for_alpha: 2,
            render_targets: 1,
            is_yuv: false,
        }
    }

    /// 16-bit half-float RGBA swapchain format (`DXGI_FORMAT_R16G16B16A16_FLOAT`).
    pub const fn rgba16f() -> Self {
        Self {
            name: "RGBA16F",
            format_texture: DXGI_FORMAT_R16G16B16A16_FLOAT,
            fourcc: VlcFourcc::from_bytes(*b"RGBA"),
            bits_per_channel: 16,
            bits_for_alpha: 16,
            render_targets: 1,
            is_yuv: false,
        }
    }

    /// 8-bit NV12 YUV swapchain format (`DXGI_FORMAT_NV12`).
    pub const fn nv12() -> Self {
        Self {
            name: "NV12",
            format_texture: DXGI_FORMAT_NV12,
            fourcc: VlcFourcc::from_bytes(*b"NV12"),
            bits_per_channel: 8,
            bits_for_alpha: 0,
            render_targets: 2,
            is_yuv: true,
        }
    }

    /// 10-bit P010 YUV swapchain format (`DXGI_FORMAT_P010`).
    pub const fn p010() -> Self {
        Self {
            name: "P010",
            format_texture: DXGI_FORMAT_P010,
            fourcc: VlcFourcc::from_bytes(*b"P010"),
            bits_per_channel: 10,
            bits_for_alpha: 0,
            render_targets: 2,
            is_yuv: true,
        }
    }
}

/// Video color primaries (`libvlc_video_color_primaries_t`).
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

/// Video color space (`libvlc_video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoColorSpace {
    Bt601 = 1,
    #[default]
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video transfer function (`libvlc_video_transfer_func_t`).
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

/// Video surface orientation (`libvlc_video_orient_t`).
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

/// Frame metadata discriminant (`libvlc_video_metadata_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoMetadataType {
    #[default]
    FrameHdr10 = 0,
}

/// SMPTE ST 2086 / CTA-861-G HDR10 mastering metadata (`libvlc_video_frame_hdr10_metadata_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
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

/// Typed video metadata payload passed to `D3D11_LocalSwapchainSetMetadata`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum LibvlcVideoMetadata {
    FrameHdr10(LibvlcVideoFrameHdr10Metadata),
}

impl LibvlcVideoMetadata {
    /// Returns the matching `LibvlcVideoMetadataType` discriminant.
    pub const fn metadata_type(&self) -> LibvlcVideoMetadataType {
        match self {
            Self::FrameHdr10(_) => LibvlcVideoMetadataType::FrameHdr10,
        }
    }
}

/// Render input configuration (`libvlc_video_render_cfg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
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
        }
    }
}

/// Negotiated swapchain output configuration (`libvlc_video_output_cfg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcVideoOutputCfg {
    pub dxgi_format: i32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
}

impl Default for LibvlcVideoOutputCfg {
    fn default() -> Self {
        Self {
            dxgi_format: DXGI_FORMAT_UNKNOWN as i32,
            full_range: true,
            colorspace: LibvlcVideoColorSpace::Bt709,
            primaries: LibvlcVideoColorPrimaries::Bt709,
            transfer: LibvlcVideoTransferFunc::Srgb,
            orientation: LibvlcVideoOrient::TopLeft,
        }
    }
}

/// Safe descriptor representing a Direct3D11 render target view (`ID3D11RenderTargetView`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11RenderTargetView {
    pub plane_index: usize,
    pub dxgi_format: u32,
    pub width: u32,
    pub height: u32,
    pub clear_count: u64,
}

/// Safe pure-Rust representation of `struct dxgi_swapchain` from `dxgi_swapchain.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DxgiSwapchain {
    pub pixel_format: Option<D3dFormat>,
    pub width: u32,
    pub height: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
    pub current_frame_index: usize,
    pub swap_count: u64,
    pub hdr10_metadata: Option<LibvlcVideoFrameHdr10Metadata>,
    pub cleaned_up: bool,
}

impl Default for DxgiSwapchain {
    fn default() -> Self {
        Self {
            pixel_format: None,
            width: 0,
            height: 0,
            full_range: true,
            colorspace: LibvlcVideoColorSpace::Bt709,
            primaries: LibvlcVideoColorPrimaries::Bt709,
            transfer: LibvlcVideoTransferFunc::Srgb,
            orientation: LibvlcVideoOrient::TopLeft,
            current_frame_index: 0,
            swap_count: 0,
            hdr10_metadata: None,
            cleaned_up: false,
        }
    }
}

impl DxgiSwapchain {
    /// Selects a DXGI swapchain pixel format and updates size/colorspace parameters.
    pub fn update_swapchain(
        &mut self,
        pixel_format: D3dFormat,
        cfg: &LibvlcVideoRenderCfg,
        match_display: bool,
    ) -> bool {
        if cfg.width == 0 || cfg.height == 0 {
            return false;
        }
        self.pixel_format = Some(pixel_format);
        self.width = cfg.width;
        self.height = cfg.height;
        self.cleaned_up = false;

        if match_display {
            // Preserve the display-matched SDR/HDR output colorspace defaults unless HDR PQ is requested.
            if matches!(cfg.transfer, LibvlcVideoTransferFunc::Pq | LibvlcVideoTransferFunc::Hlg) {
                self.colorspace = LibvlcVideoColorSpace::Bt2020;
                self.primaries = LibvlcVideoColorPrimaries::Bt2020;
                self.transfer = cfg.transfer;
            } else {
                self.colorspace = LibvlcVideoColorSpace::Bt709;
                self.primaries = LibvlcVideoColorPrimaries::Bt709;
                self.transfer = LibvlcVideoTransferFunc::Srgb;
            }
            self.full_range = true;
        } else {
            self.colorspace = cfg.colorspace;
            self.primaries = cfg.primaries;
            self.transfer = cfg.transfer;
            self.full_range = cfg.full_range;
        }
        true
    }

    /// Populates `LibvlcVideoOutputCfg` from the current DXGI swapchain state.
    pub fn update_output(&self, out: &mut LibvlcVideoOutputCfg) {
        out.dxgi_format = self
            .pixel_format
            .as_ref()
            .map_or(DXGI_FORMAT_UNKNOWN as i32, |f| f.format_texture as i32);
        out.full_range = self.full_range;
        out.colorspace = self.colorspace;
        out.primaries = self.primaries;
        out.transfer = self.transfer;
        out.orientation = self.orientation;
    }

    /// Presents the current backbuffer and advances the frame ring index.
    pub fn swap(&mut self) {
        self.swap_count = self.swap_count.saturating_add(1);
        self.current_frame_index = (self.current_frame_index + 1) % DXGI_SWAP_FRAME_COUNT;
    }

    /// Stores frame metadata on the DXGI swapchain.
    pub fn set_metadata(&mut self, metadata: LibvlcVideoMetadata) {
        match metadata {
            LibvlcVideoMetadata::FrameHdr10(hdr10) => {
                self.hdr10_metadata = Some(hdr10);
            }
        }
    }

    /// Releases DXGI swapchain resources on device cleanup.
    pub fn cleanup_device(&mut self) {
        self.pixel_format = None;
        self.width = 0;
        self.height = 0;
        self.cleaned_up = true;
    }
}

/// Direct3D11 local swapchain state (`struct d3d11_local_swapchain`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct D3d11LocalSwapchain {
    pub sys: DxgiSwapchain,
    pub obj: VlcObjectRef,
    pub d3d_dev: D3d11Device,
    pub match_display: bool,
    pub render_targets: [Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
    pub rendering_active: bool,
}

impl D3d11LocalSwapchain {
    /// Creates a new `D3d11LocalSwapchain` (`D3D11_CreateLocalSwapchain`).
    pub fn new(
        obj: VlcObjectRef,
        d3d_dev: D3d11Device,
        sys: DxgiSwapchain,
        match_display: bool,
    ) -> Self {
        Self {
            sys,
            obj,
            d3d_dev,
            match_display,
            render_targets: [None, None],
            rendering_active: false,
        }
    }

    /// Selects a display-compatible DXGI format for the requested bit depth.
    fn select_swapchain_format(&self, bitdepth: u32) -> Option<D3dFormat> {
        if bitdepth > 10 {
            Some(D3dFormat::rgba16f())
        } else if bitdepth > 8 && self.d3d_dev.supports_10bit {
            Some(D3dFormat::rgb10a2())
        } else {
            Some(D3dFormat::bgra8())
        }
    }

    /// Clears all bound render target views.
    fn clear_render_targets(&mut self) {
        for rtv in self.render_targets.iter_mut().flatten() {
            rtv.clear_count = rtv.clear_count.saturating_add(1);
        }
    }

    /// Updates swapchain buffers and render target views if size or bitdepth changed.
    fn update_swapchain_internal(&mut self, cfg: &LibvlcVideoRenderCfg) -> bool {
        if cfg.width == 0 || cfg.height == 0 {
            return false;
        }

        if let (Some(rtv), Some(fmt)) = (&self.render_targets[0], &self.sys.pixel_format) {
            if rtv.width == cfg.width
                && rtv.height == cfg.height
                && cfg.bitdepth <= u32::from(fmt.bits_per_channel)
            {
                return true;
            }
        }

        self.render_targets = [None, None];

        let Some(new_pixel_format) = self.select_swapchain_format(cfg.bitdepth) else {
            return false;
        };

        let target_count = new_pixel_format.render_targets.min(DXGI_MAX_RENDER_TARGET);
        let dxgi_format = new_pixel_format.format_texture;
        if !self.sys.update_swapchain(new_pixel_format, cfg, self.match_display) {
            return false;
        }

        for plane_index in 0..target_count {
            self.render_targets[plane_index] = Some(D3d11RenderTargetView {
                plane_index,
                dxgi_format,
                width: cfg.width,
                height: cfg.height,
                clear_count: 0,
            });
        }
        self.clear_render_targets();
        true
    }

    /// Releases device resources (`D3D11_LocalSwapchainCleanupDevice`).
    pub fn cleanup_device(&mut self) {
        self.render_targets = [None, None];
        self.rendering_active = false;
        self.sys.cleanup_device();
    }

    /// Updates output dimensions/format and populates `out` (`D3D11_LocalSwapchainUpdateOutput`).
    pub fn update_output(
        &mut self,
        cfg: &LibvlcVideoRenderCfg,
        out: &mut LibvlcVideoOutputCfg,
    ) -> bool {
        if !self.update_swapchain_internal(cfg) {
            return false;
        }
        self.sys.update_output(out);
        true
    }

    /// Begins (`enter == true`) or ends (`enter == false`) a rendering pass
    /// (`D3D11_LocalSwapchainStartEndRendering`).
    pub fn start_end_rendering(&mut self, enter: bool) -> bool {
        if enter {
            if self.render_targets[0].is_none() {
                return false;
            }
            self.clear_render_targets();
            self.rendering_active = true;
        } else {
            self.rendering_active = false;
        }
        true
    }

    /// Selects the active render target view for `plane` (`D3D11_LocalSwapchainSelectPlane`).
    pub fn select_plane(&self, plane: usize) -> Option<&D3d11RenderTargetView> {
        self.render_targets.get(plane).and_then(|rtv| rtv.as_ref())
    }

    /// Presents the swapchain (`D3D11_LocalSwapchainSwap`).
    pub fn swap(&mut self) {
        self.rendering_active = false;
        self.sys.swap();
    }

    /// Applies per-frame metadata such as HDR10 mastering info (`D3D11_LocalSwapchainSetMetadata`).
    pub fn set_metadata(&mut self, metadata_type: LibvlcVideoMetadataType, metadata: Option<&LibvlcVideoMetadata>) {
        if let Some(meta) = metadata {
            if meta.metadata_type() == metadata_type {
                self.sys.set_metadata(*meta);
            }
        }
    }
}

/// Trait abstracting the Direct3D11 local swapchain operations declared in `d3d11_swapchain.h`.
pub trait D3d11SwapchainOps {
    fn cleanup_device(&mut self);
    fn update_output(&mut self, cfg: &LibvlcVideoRenderCfg, out: &mut LibvlcVideoOutputCfg) -> bool;
    fn start_end_rendering(&mut self, enter: bool) -> bool;
    fn select_plane(&self, plane: usize) -> Option<&D3d11RenderTargetView>;
    fn swap(&mut self);
    fn set_metadata(&mut self, metadata_type: LibvlcVideoMetadataType, metadata: Option<&LibvlcVideoMetadata>);
}

impl D3d11SwapchainOps for D3d11LocalSwapchain {
    fn cleanup_device(&mut self) {
        Self::cleanup_device(self);
    }

    fn update_output(&mut self, cfg: &LibvlcVideoRenderCfg, out: &mut LibvlcVideoOutputCfg) -> bool {
        Self::update_output(self, cfg, out)
    }

    fn start_end_rendering(&mut self, enter: bool) -> bool {
        Self::start_end_rendering(self, enter)
    }

    fn select_plane(&self, plane: usize) -> Option<&D3d11RenderTargetView> {
        Self::select_plane(self, plane)
    }

    fn swap(&mut self) {
        Self::swap(self);
    }

    fn set_metadata(&mut self, metadata_type: LibvlcVideoMetadataType, metadata: Option<&LibvlcVideoMetadata>) {
        Self::set_metadata(self, metadata_type, metadata);
    }
}

/// Pure-Rust equivalent of `D3D11_CreateLocalSwapchain`.
pub fn d3d11_create_local_swapchain(
    obj: VlcObjectRef,
    d3d_dev: D3d11Device,
    sys: DxgiSwapchain,
    match_display: bool,
) -> VlcResult<Box<D3d11LocalSwapchain>> {
    if d3d_dev.feature_level == 0 {
        return Err(VlcError::InvalidArg("invalid D3D11 feature level".to_owned()));
    }
    Ok(Box::new(D3d11LocalSwapchain::new(
        obj,
        d3d_dev,
        sys,
        match_display,
    )))
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainCleanupDevice`.
pub fn d3d11_local_swapchain_cleanup_device(mut swapchain: Box<D3d11LocalSwapchain>) {
    swapchain.cleanup_device();
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainUpdateOutput`.
pub fn d3d11_local_swapchain_update_output(
    swapchain: &mut D3d11LocalSwapchain,
    cfg: &LibvlcVideoRenderCfg,
    out: &mut LibvlcVideoOutputCfg,
) -> bool {
    swapchain.update_output(cfg, out)
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainStartEndRendering`.
pub fn d3d11_local_swapchain_start_end_rendering(
    swapchain: &mut D3d11LocalSwapchain,
    enter: bool,
) -> bool {
    swapchain.start_end_rendering(enter)
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainSelectPlane`.
pub fn d3d11_local_swapchain_select_plane<'a>(
    swapchain: &'a D3d11LocalSwapchain,
    plane: usize,
    output: &mut Option<&'a D3d11RenderTargetView>,
) -> bool {
    *output = swapchain.select_plane(plane);
    output.is_some()
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainSwap`.
pub fn d3d11_local_swapchain_swap(swapchain: &mut D3d11LocalSwapchain) {
    swapchain.swap();
}

/// Pure-Rust equivalent of `D3D11_LocalSwapchainSetMetadata`.
pub fn d3d11_local_swapchain_set_metadata(
    swapchain: &mut D3d11LocalSwapchain,
    metadata_type: LibvlcVideoMetadataType,
    metadata: Option<&LibvlcVideoMetadata>,
) {
    swapchain.set_metadata(metadata_type, metadata);
}

/// Upstream-named compatibility wrapper for `D3D11_CreateLocalSwapchain`.
#[allow(non_snake_case)]
pub fn D3D11_CreateLocalSwapchain(
    obj: VlcObjectRef,
    d3d_dev: D3d11Device,
    sys: DxgiSwapchain,
    match_display: bool,
) -> Option<Box<D3d11LocalSwapchain>> {
    d3d11_create_local_swapchain(obj, d3d_dev, sys, match_display).ok()
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainCleanupDevice`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainCleanupDevice(swapchain: Box<D3d11LocalSwapchain>) {
    d3d11_local_swapchain_cleanup_device(swapchain);
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainUpdateOutput`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainUpdateOutput(
    swapchain: &mut D3d11LocalSwapchain,
    cfg: &LibvlcVideoRenderCfg,
    out: &mut LibvlcVideoOutputCfg,
) -> bool {
    d3d11_local_swapchain_update_output(swapchain, cfg, out)
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainStartEndRendering`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainStartEndRendering(
    swapchain: &mut D3d11LocalSwapchain,
    enter: bool,
) -> bool {
    d3d11_local_swapchain_start_end_rendering(swapchain, enter)
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainSelectPlane`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainSelectPlane<'a>(
    swapchain: &'a D3d11LocalSwapchain,
    plane: usize,
    output: &mut Option<&'a D3d11RenderTargetView>,
) -> bool {
    d3d11_local_swapchain_select_plane(swapchain, plane, output)
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainSwap`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainSwap(swapchain: &mut D3d11LocalSwapchain) {
    d3d11_local_swapchain_swap(swapchain);
}

/// Upstream-named compatibility wrapper for `D3D11_LocalSwapchainSetMetadata`.
#[allow(non_snake_case)]
pub fn D3D11_LocalSwapchainSetMetadata(
    swapchain: &mut D3d11LocalSwapchain,
    metadata_type: LibvlcVideoMetadataType,
    metadata: Option<&LibvlcVideoMetadata>,
) {
    d3d11_local_swapchain_set_metadata(swapchain, metadata_type, metadata);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_cleanup_swapchain_lifecycle() {
        let obj = VlcObjectRef::new(1, "d3d11-display");
        let dev = D3d11Device::default();
        let dxgi = DxgiSwapchain::default();

        let mut sc = D3D11_CreateLocalSwapchain(obj, dev, dxgi, true)
            .expect("swapchain creation should succeed");
        assert!(sc.match_display);
        assert!(sc.render_targets.iter().all(Option::is_none));

        let cfg = LibvlcVideoRenderCfg {
            width: 1920,
            height: 1080,
            bitdepth: 8,
            ..Default::default()
        };
        let mut out = LibvlcVideoOutputCfg::default();
        assert!(D3D11_LocalSwapchainUpdateOutput(&mut sc, &cfg, &mut out));
        assert!(sc.render_targets[0].is_some());

        D3D11_LocalSwapchainCleanupDevice(sc);
    }

    #[test]
    fn update_output_format_negotiation_and_resize() {
        let mut sc = d3d11_create_local_swapchain(
            VlcObjectRef::new(2, "vout"),
            D3d11Device::default(),
            DxgiSwapchain::default(),
            false,
        )
        .unwrap();

        let invalid_cfg = LibvlcVideoRenderCfg {
            width: 0,
            height: 720,
            ..Default::default()
        };
        let mut out = LibvlcVideoOutputCfg::default();
        assert!(!d3d11_local_swapchain_update_output(&mut sc, &invalid_cfg, &mut out));

        let cfg_8bit = LibvlcVideoRenderCfg {
            width: 1280,
            height: 720,
            bitdepth: 8,
            full_range: false,
            colorspace: LibvlcVideoColorSpace::Bt709,
            primaries: LibvlcVideoColorPrimaries::Bt709,
            transfer: LibvlcVideoTransferFunc::Bt709,
        };
        assert!(d3d11_local_swapchain_update_output(&mut sc, &cfg_8bit, &mut out));
        assert_eq!(out.dxgi_format, DXGI_FORMAT_B8G8R8A8_UNORM as i32);
        assert!(!out.full_range);

        // Calling again with identical geometry and <= bitdepth keeps existing RTV without reallocating.
        assert!(d3d11_local_swapchain_update_output(&mut sc, &cfg_8bit, &mut out));
        assert_eq!(sc.render_targets[0].as_ref().unwrap().clear_count, 1);

        // Increasing to 10-bit switches to R10G10B10A2.
        let cfg_10bit = LibvlcVideoRenderCfg {
            bitdepth: 10,
            transfer: LibvlcVideoTransferFunc::Pq,
            ..cfg_8bit
        };
        assert!(d3d11_local_swapchain_update_output(&mut sc, &cfg_10bit, &mut out));
        assert_eq!(out.dxgi_format, DXGI_FORMAT_R10G10B10A2_UNORM as i32);
    }

    #[test]
    fn rendering_select_plane_and_swap_ring() {
        let mut sc = D3D11_CreateLocalSwapchain(
            VlcObjectRef::new(3, "vout"),
            D3d11Device::default(),
            DxgiSwapchain::default(),
            true,
        )
        .unwrap();

        // Rendering cannot start before output is configured.
        assert!(!D3D11_LocalSwapchainStartEndRendering(&mut sc, true));

        let cfg = LibvlcVideoRenderCfg {
            width: 640,
            height: 360,
            bitdepth: 8,
            ..Default::default()
        };
        let mut out = LibvlcVideoOutputCfg::default();
        assert!(D3D11_LocalSwapchainUpdateOutput(&mut sc, &cfg, &mut out));

        assert!(D3D11_LocalSwapchainStartEndRendering(&mut sc, true));
        assert!(sc.rendering_active);
        assert_eq!(sc.render_targets[0].as_ref().unwrap().clear_count, 2);

        let mut selected = None;
        assert!(D3D11_LocalSwapchainSelectPlane(&sc, 0, &mut selected));
        assert_eq!(selected.unwrap().width, 640);
        assert!(!D3D11_LocalSwapchainSelectPlane(&sc, 1, &mut selected));
        assert!(!D3D11_LocalSwapchainSelectPlane(&sc, 99, &mut selected));

        assert!(D3D11_LocalSwapchainStartEndRendering(&mut sc, false));
        assert!(!sc.rendering_active);

        for expected_idx in [1, 2, 0, 1] {
            D3D11_LocalSwapchainSwap(&mut sc);
            assert_eq!(sc.sys.current_frame_index, expected_idx);
        }
        assert_eq!(sc.sys.swap_count, 4);
    }

    #[test]
    fn set_metadata_stores_hdr10_payload() {
        let mut sc = d3d11_create_local_swapchain(
            VlcObjectRef::new(4, "hdr"),
            D3d11Device::default(),
            DxgiSwapchain::default(),
            true,
        )
        .unwrap();

        let hdr10 = LibvlcVideoFrameHdr10Metadata {
            red_primary: [34_000, 16_000],
            green_primary: [13_250, 34_500],
            blue_primary: [7_500, 3_000],
            white_point: [15_635, 16_450],
            max_mastering_luminance: 10_000_000,
            min_mastering_luminance: 500,
            max_content_light_level: 1000,
            max_frame_average_light_level: 400,
        };
        let meta = LibvlcVideoMetadata::FrameHdr10(hdr10);
        D3D11_LocalSwapchainSetMetadata(&mut sc, LibvlcVideoMetadataType::FrameHdr10, Some(&meta));

        assert_eq!(sc.sys.hdr10_metadata, Some(hdr10));
    }
}
