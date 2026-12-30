//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d11_swapchain.cpp`.
//!
//! Original C++ module: Direct3D11 swapchain handled by the display module.
//! Copyright (C) 2014-2019 VLC authors and VideoLAN
//! Authors: Martell Malone, Steve Lhomme
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use crate::prelude::*;

/// Maximum number of shader resource views per D3D11 texture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum number of render target views (`DXGI_MAX_RENDER_TARGET`, e.g. Y + UV for NV12/P010).
pub const DXGI_MAX_RENDER_TARGET: usize = 2;

/// Number of swapchain buffers (`DXGI_SWAP_FRAME_COUNT`).
pub const DXGI_SWAP_FRAME_COUNT: u32 = 3;

/// Format selection flag for RGB formats (`DXGI_RGB_FORMAT`).
pub const DXGI_RGB_FORMAT: u32 = 1 << 0;

/// Format selection flag for YUV formats (`DXGI_YUV_FORMAT`).
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

/// CPU-accessible chroma flag (`DXGI_CHROMA_CPU`).
pub const DXGI_CHROMA_CPU: i32 = 1;

/// GPU-only chroma flag (`DXGI_CHROMA_GPU`).
pub const DXGI_CHROMA_GPU: i32 = 2;

/// Direct3D11 display output format support flag (`D3D11_FORMAT_SUPPORT_DISPLAY`).
pub const D3D11_FORMAT_SUPPORT_DISPLAY: u32 = 0x0002_0000;

/// Video color primaries (`libvlc_video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoColorPrimaries {
    BT601_525 = 1,
    BT601_625 = 2,
    #[default]
    BT709 = 3,
    BT2020 = 4,
    DciP3 = 5,
    BT470M = 6,
}

/// Video color spaces (`libvlc_video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoColorSpace {
    BT601 = 1,
    #[default]
    BT709 = 2,
    BT2020 = 3,
}

/// Video transfer functions (`libvlc_video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LibvlcVideoTransferFunc {
    Linear = 1,
    Srgb = 2,
    BT470Bg = 3,
    BT470M = 4,
    #[default]
    BT709 = 5,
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

/// Render target configuration passed to `UpdateOutput` (`libvlc_video_render_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
}

/// Output swapchain configuration returned by `UpdateOutput` (`libvlc_video_output_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoOutputCfg {
    pub dxgi_format: i32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorSpace,
    pub primaries: LibvlcVideoColorPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: LibvlcVideoOrient,
}

/// HDR10 frame metadata (`libvlc_video_frame_hdr10_metadata_t`).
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

/// Metadata type discriminator (`libvlc_video_metadata_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum LibvlcVideoMetadataType {
    FrameHdr10 = 0,
}

/// Typed video frame metadata payload.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoMetadata {
    FrameHdr10(LibvlcVideoFrameHdr10Metadata),
}

/// DXGI/D3D11 pixel format descriptor (`d3d_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dFormat {
    pub name: String,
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

/// Subset of `D3D11_TEXTURE2D_DESC` inspected by swapchain resizing logic.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: u32,
    pub usage: u32,
    pub bind_flags: u32,
}

/// Safe representation of an `ID3D11RenderTargetView` bound to a backbuffer texture.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11RenderTargetView {
    pub plane_index: usize,
    pub texture_desc: D3d11Texture2dDesc,
    pub format: u32,
}

/// Safe representation of a swapchain backbuffer (`ID3D11Resource` / `ID3D11Texture2D`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d11BackBuffer {
    pub desc: D3d11Texture2dDesc,
}

/// Safe representation of a DXGI adapter (`IDXGIAdapter`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterHandle {
    pub vendor_id: u32,
    pub device_id: u32,
    pub description: String,
}

/// Parameters forwarded to `FindD3D11Format`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11FormatQuery {
    pub src_chroma: VlcFourcc,
    pub rgb_yuv: u32,
    pub bits_per_channel: u8,
    pub width_denominator: u8,
    pub height_denominator: u8,
    pub alpha_bits: i32,
    pub cpu_gpu: i32,
    pub support_flags: u32,
}

/// Abstraction over the D3D11 device and DXGI swapchain (`d3d11_device_t` + `dxgi_swapchain`).
pub trait D3d11SwapchainBackend {
    /// Returns the currently configured pixel format (`DXGI_GetPixelFormat`).
    fn pixel_format(&self) -> Option<&D3dFormat>;

    /// Finds a supported D3D11 display format (`FindD3D11Format`).
    fn find_d3d11_format(&self, query: &D3d11FormatQuery) -> Option<D3dFormat>;

    /// Queries the DXGI device and its underlying adapter (`IDXGIDevice::GetAdapter`).
    fn get_dxgi_adapter(&self) -> VlcResult<DxgiAdapterHandle>;

    /// Updates or recreates the underlying DXGI swapchain (`DXGI_UpdateSwapChain`).
    fn dxgi_update_swapchain(
        &mut self,
        adapter: &DxgiAdapterHandle,
        format: &D3dFormat,
        cfg: &LibvlcVideoRenderCfg,
        match_display: bool,
    ) -> bool;

    /// Retrieves backbuffer `buffer_index` from `IDXGISwapChain1::GetBuffer`.
    fn get_swapchain_back_buffer(&self, buffer_index: u32) -> VlcResult<D3d11BackBuffer>;

    /// Creates render target views for the swapchain backbuffer (`D3D11_CreateRenderTargets`).
    fn create_render_targets(
        &mut self,
        back_buffer: &D3d11BackBuffer,
        format: &D3dFormat,
    ) -> VlcResult<[Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET]>;

    /// Clears all bound render target views (`D3D11_ClearRenderTargets`).
    fn clear_render_targets(
        &mut self,
        format: &D3dFormat,
        targets: &[Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
    );

    /// Populates output configuration after a swapchain update (`DXGI_SwapchainUpdateOutput`).
    fn dxgi_swapchain_update_output(&self, out: &mut LibvlcVideoOutputCfg);

    /// Presents the swapchain (`DXGI_LocalSwapchainSwap`).
    fn dxgi_local_swapchain_swap(&mut self);

    /// Sets frame metadata such as HDR10 mastering info (`DXGI_LocalSwapchainSetMetadata`).
    fn dxgi_local_swapchain_set_metadata(
        &mut self,
        metadata_type: LibvlcVideoMetadataType,
        metadata: Option<&LibvlcVideoMetadata>,
    );

    /// Releases DXGI swapchain resources (`DXGI_LocalSwapchainCleanupDevice`).
    fn dxgi_local_swapchain_cleanup_device(&mut self);

    /// Logs an error message equivalent to `msg_Err`.
    fn log_err(&mut self, _message: &str) {}
}

/// Direct3D11 local swapchain state (`struct d3d11_local_swapchain`).
#[derive(Debug)]
pub struct D3d11LocalSwapchain<B: D3d11SwapchainBackend> {
    sys: B,
    match_display: bool,
    swapchain_target_view: [Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
}

impl<B: D3d11SwapchainBackend> D3d11LocalSwapchain<B> {
    /// Creates a new local D3D11 swapchain wrapping `sys` (`D3D11_CreateLocalSwapchain`).
    pub fn new(sys: B, match_display: bool) -> Self {
        Self {
            sys,
            match_display,
            swapchain_target_view: [None, None],
        }
    }

    /// Returns a shared reference to the underlying DXGI/D3D11 backend.
    pub fn backend(&self) -> &B {
        &self.sys
    }

    /// Returns a mutable reference to the underlying DXGI/D3D11 backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.sys
    }

    /// Returns whether swapchain colorspace should match the display (`match_display`).
    pub fn match_display(&self) -> bool {
        self.match_display
    }

    /// Returns the currently bound render target views.
    pub fn swapchain_target_views(&self) -> &[Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET] {
        &self.swapchain_target_view
    }

    /// Ensures the swapchain matches `cfg`, recreating render targets if dimensions or bitdepth changed.
    ///
    /// Mirrors `static bool UpdateSwapchain(d3d11_local_swapchain *, const libvlc_video_render_cfg_t *)`.
    pub fn update_swapchain(&mut self, cfg: &LibvlcVideoRenderCfg) -> bool {
        let mut dsc = D3d11Texture2dDesc::default();
        let mut bits_per_channel: u8 = 0;

        if let Some(rtv0) = &self.swapchain_target_view[0] {
            dsc = rtv0.texture_desc.clone();
            if let Some(fmt) = self.sys.pixel_format() {
                debug_assert_eq!(fmt.format_texture, dsc.format);
                bits_per_channel = fmt.bits_per_channel;
            }
        }

        if dsc.width == cfg.width
            && dsc.height == cfg.height
            && cfg.bitdepth <= u32::from(bits_per_channel)
        {
            // TODO also check the colorimetry
            return true; // nothing changed
        }

        for slot in &mut self.swapchain_target_view {
            *slot = None;
        }

        let target_bits: u8 = if cfg.bitdepth > 8 { 10 } else { 8 };

        // Favor RGB formats first, then RGB with alpha, then YUV without alpha.
        let new_pixel_format = self
            .sys
            .find_d3d11_format(&D3d11FormatQuery {
                src_chroma: VlcFourcc(0),
                rgb_yuv: DXGI_RGB_FORMAT,
                bits_per_channel: target_bits,
                width_denominator: 0,
                height_denominator: 0,
                alpha_bits: 0,
                cpu_gpu: DXGI_CHROMA_CPU,
                support_flags: D3D11_FORMAT_SUPPORT_DISPLAY,
            })
            .or_else(|| {
                // try with alpha
                self.sys.find_d3d11_format(&D3d11FormatQuery {
                    src_chroma: VlcFourcc(0),
                    rgb_yuv: DXGI_RGB_FORMAT,
                    bits_per_channel: target_bits,
                    width_denominator: 0,
                    height_denominator: 0,
                    alpha_bits: 1,
                    cpu_gpu: DXGI_CHROMA_CPU,
                    support_flags: D3D11_FORMAT_SUPPORT_DISPLAY,
                })
            })
            .or_else(|| {
                // try YUV without alpha
                self.sys.find_d3d11_format(&D3d11FormatQuery {
                    src_chroma: VlcFourcc(0),
                    rgb_yuv: DXGI_YUV_FORMAT,
                    bits_per_channel: target_bits,
                    width_denominator: 0,
                    height_denominator: 0,
                    alpha_bits: 0,
                    cpu_gpu: DXGI_CHROMA_CPU,
                    support_flags: D3D11_FORMAT_SUPPORT_DISPLAY,
                })
            });

        let Some(new_pixel_format) = new_pixel_format else {
            self.sys.log_err("Could not get the SwapChain format.");
            return false;
        };

        let Ok(dxgi_adapter) = self.sys.get_dxgi_adapter() else {
            return false;
        };

        if !self.sys.dxgi_update_swapchain(
            &dxgi_adapter,
            &new_pixel_format,
            cfg,
            self.match_display,
        ) {
            return false;
        }

        let back_buffer = match self.sys.get_swapchain_back_buffer(0) {
            Ok(bb) => bb,
            Err(err) => {
                self.sys.log_err(&format!(
                    "Could not get the backbuffer for the Swapchain. ({err})"
                ));
                return false;
            }
        };

        let active_format = self
            .sys
            .pixel_format()
            .cloned()
            .unwrap_or(new_pixel_format);

        let targets = match self.sys.create_render_targets(&back_buffer, &active_format) {
            Ok(targets) => targets,
            Err(err) => {
                self.sys
                    .log_err(&format!("Failed to create the target view. ({err})"));
                return false;
            }
        };

        self.swapchain_target_view = targets;
        self.sys
            .clear_render_targets(&active_format, &self.swapchain_target_view);

        true
    }

    /// Cleans up swapchain device resources (`D3D11_LocalSwapchainCleanupDevice`).
    pub fn cleanup_device(mut self) {
        for slot in &mut self.swapchain_target_view {
            *slot = None;
        }
        self.sys.dxgi_local_swapchain_cleanup_device();
    }

    /// Updates swapchain size/format and writes the resulting output configuration (`D3D11_LocalSwapchainUpdateOutput`).
    pub fn update_output(
        &mut self,
        cfg: &LibvlcVideoRenderCfg,
        out: &mut LibvlcVideoOutputCfg,
    ) -> bool {
        if !self.update_swapchain(cfg) {
            return false;
        }
        self.sys.dxgi_swapchain_update_output(out);
        true
    }

    /// Presents the current backbuffer (`D3D11_LocalSwapchainSwap`).
    pub fn swap(&mut self) {
        self.sys.dxgi_local_swapchain_swap();
    }

    /// Passes frame metadata (e.g. HDR10) to the swapchain (`D3D11_LocalSwapchainSetMetadata`).
    pub fn set_metadata(
        &mut self,
        metadata_type: LibvlcVideoMetadataType,
        metadata: Option<&LibvlcVideoMetadata>,
    ) {
        self.sys
            .dxgi_local_swapchain_set_metadata(metadata_type, metadata);
    }

    /// Begins or ends rendering on the swapchain (`D3D11_LocalSwapchainStartEndRendering`).
    pub fn start_end_rendering(&mut self, enter: bool) -> bool {
        if enter {
            if let Some(fmt) = self.sys.pixel_format().cloned() {
                self.sys
                    .clear_render_targets(&fmt, &self.swapchain_target_view);
            }
        }
        true
    }

    /// Selects the render target view for `plane` (`D3D11_LocalSwapchainSelectPlane`).
    pub fn select_plane(&self, plane: usize) -> Option<&D3d11RenderTargetView> {
        self.swapchain_target_view.get(plane)?.as_ref()
    }
}

/// Allocates and initializes a `D3d11LocalSwapchain` (`D3D11_CreateLocalSwapchain`).
pub fn d3d11_create_local_swapchain<B: D3d11SwapchainBackend>(
    sys: B,
    match_display: bool,
) -> D3d11LocalSwapchain<B> {
    D3d11LocalSwapchain::new(sys, match_display)
}

/// Cleans up and drops a `D3d11LocalSwapchain` (`D3D11_LocalSwapchainCleanupDevice`).
pub fn d3d11_local_swapchain_cleanup_device<B: D3d11SwapchainBackend>(
    display: D3d11LocalSwapchain<B>,
) {
    display.cleanup_device();
}

/// Updates swapchain configuration and output descriptor (`D3D11_LocalSwapchainUpdateOutput`).
pub fn d3d11_local_swapchain_update_output<B: D3d11SwapchainBackend>(
    display: &mut D3d11LocalSwapchain<B>,
    cfg: &LibvlcVideoRenderCfg,
    out: &mut LibvlcVideoOutputCfg,
) -> bool {
    display.update_output(cfg, out)
}

/// Presents the swapchain (`D3D11_LocalSwapchainSwap`).
pub fn d3d11_local_swapchain_swap<B: D3d11SwapchainBackend>(display: &mut D3d11LocalSwapchain<B>) {
    display.swap();
}

/// Sets swapchain metadata (`D3D11_LocalSwapchainSetMetadata`).
pub fn d3d11_local_swapchain_set_metadata<B: D3d11SwapchainBackend>(
    display: &mut D3d11LocalSwapchain<B>,
    metadata_type: LibvlcVideoMetadataType,
    metadata: Option<&LibvlcVideoMetadata>,
) {
    display.set_metadata(metadata_type, metadata);
}

/// Notifies swapchain of rendering start/end (`D3D11_LocalSwapchainStartEndRendering`).
pub fn d3d11_local_swapchain_start_end_rendering<B: D3d11SwapchainBackend>(
    display: &mut D3d11LocalSwapchain<B>,
    enter: bool,
) -> bool {
    display.start_end_rendering(enter)
}

/// Selects the render target view for `plane` into `out` (`D3D11_LocalSwapchainSelectPlane`).
pub fn d3d11_local_swapchain_select_plane<B: D3d11SwapchainBackend>(
    display: &D3d11LocalSwapchain<B>,
    plane: usize,
    out: &mut Option<D3d11RenderTargetView>,
) -> bool {
    match display.select_plane(plane) {
        Some(rtv) => {
            *out = Some(rtv.clone());
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
    const DXGI_FORMAT_B8G8R8X8_UNORM: u32 = 88;
    const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;
    const DXGI_FORMAT_NV12: u32 = 103;

    #[derive(Default)]
    struct MockDxgiBackend {
        supported_formats: Vec<(u32, u8, i32, D3dFormat)>,
        queries: RefCell<Vec<D3d11FormatQuery>>,
        active_format: Option<D3dFormat>,
        width: u32,
        height: u32,
        multi_plane: bool,
        adapter_ok: bool,
        update_swapchain_ok: bool,
        back_buffer_ok: bool,
        create_rtv_ok: bool,
        update_calls: u32,
        clear_calls: u32,
        swap_calls: u32,
        cleaned_up: bool,
        last_metadata: Option<(LibvlcVideoMetadataType, Option<LibvlcVideoMetadata>)>,
        errors: Vec<String>,
    }

    impl MockDxgiBackend {
        fn new_rgb() -> Self {
            let fmt8 = D3dFormat {
                name: "B8G8R8X8".to_string(),
                format_texture: DXGI_FORMAT_B8G8R8X8_UNORM,
                fourcc: VlcFourcc::from_bytes(*b"RV32"),
                bits_per_channel: 8,
                ..D3dFormat::default()
            };
            let fmt10 = D3dFormat {
                name: "R10G10B10A2".to_string(),
                format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
                fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                bits_per_channel: 10,
                bits_for_alpha: 2,
                ..D3dFormat::default()
            };
            Self {
                supported_formats: vec![
                    (DXGI_RGB_FORMAT, 8, 0, fmt8),
                    (DXGI_RGB_FORMAT, 10, 0, fmt10),
                ],
                adapter_ok: true,
                update_swapchain_ok: true,
                back_buffer_ok: true,
                create_rtv_ok: true,
                ..Self::default()
            }
        }
    }

    impl D3d11SwapchainBackend for MockDxgiBackend {
        fn pixel_format(&self) -> Option<&D3dFormat> {
            self.active_format.as_ref()
        }

        fn find_d3d11_format(&self, query: &D3d11FormatQuery) -> Option<D3dFormat> {
            self.queries.borrow_mut().push(query.clone());
            self.supported_formats
                .iter()
                .find(|(rgb_yuv, bpc, alpha, _)| {
                    *rgb_yuv == query.rgb_yuv
                        && *bpc == query.bits_per_channel
                        && *alpha == query.alpha_bits
                })
                .map(|(_, _, _, fmt)| fmt.clone())
        }

        fn get_dxgi_adapter(&self) -> VlcResult<DxgiAdapterHandle> {
            if self.adapter_ok {
                Ok(DxgiAdapterHandle {
                    vendor_id: 0x10DE,
                    device_id: 0x2684,
                    description: "Mock Adapter".to_string(),
                })
            } else {
                Err(VlcError::Generic("no adapter".to_string()))
            }
        }

        fn dxgi_update_swapchain(
            &mut self,
            _adapter: &DxgiAdapterHandle,
            format: &D3dFormat,
            cfg: &LibvlcVideoRenderCfg,
            _match_display: bool,
        ) -> bool {
            self.update_calls += 1;
            if !self.update_swapchain_ok {
                return false;
            }
            self.active_format = Some(format.clone());
            self.width = cfg.width;
            self.height = cfg.height;
            true
        }

        fn get_swapchain_back_buffer(&self, _buffer_index: u32) -> VlcResult<D3d11BackBuffer> {
            if !self.back_buffer_ok {
                return Err(VlcError::Generic("E_FAIL".to_string()));
            }
            let fmt = self
                .active_format
                .as_ref()
                .map(|f| f.format_texture)
                .unwrap_or(0);
            Ok(D3d11BackBuffer {
                desc: D3d11Texture2dDesc {
                    width: self.width,
                    height: self.height,
                    mip_levels: 1,
                    array_size: 1,
                    format: fmt,
                    usage: 0,
                    bind_flags: 0x20,
                },
            })
        }

        fn create_render_targets(
            &mut self,
            back_buffer: &D3d11BackBuffer,
            format: &D3dFormat,
        ) -> VlcResult<[Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET]> {
            if !self.create_rtv_ok {
                return Err(VlcError::Generic("E_INVALIDARG".to_string()));
            }
            let rtv0 = Some(D3d11RenderTargetView {
                plane_index: 0,
                texture_desc: back_buffer.desc.clone(),
                format: format.format_texture,
            });
            let rtv1 = if self.multi_plane {
                Some(D3d11RenderTargetView {
                    plane_index: 1,
                    texture_desc: back_buffer.desc.clone(),
                    format: format.format_texture,
                })
            } else {
                None
            };
            Ok([rtv0, rtv1])
        }

        fn clear_render_targets(
            &mut self,
            _format: &D3dFormat,
            _targets: &[Option<D3d11RenderTargetView>; DXGI_MAX_RENDER_TARGET],
        ) {
            self.clear_calls += 1;
        }

        fn dxgi_swapchain_update_output(&self, out: &mut LibvlcVideoOutputCfg) {
            if let Some(fmt) = &self.active_format {
                out.dxgi_format = fmt.format_texture as i32;
            }
            out.full_range = true;
            out.colorspace = LibvlcVideoColorSpace::BT709;
            out.primaries = LibvlcVideoColorPrimaries::BT709;
            out.transfer = LibvlcVideoTransferFunc::BT709;
            out.orientation = LibvlcVideoOrient::TopLeft;
        }

        fn dxgi_local_swapchain_swap(&mut self) {
            self.swap_calls += 1;
        }

        fn dxgi_local_swapchain_set_metadata(
            &mut self,
            metadata_type: LibvlcVideoMetadataType,
            metadata: Option<&LibvlcVideoMetadata>,
        ) {
            self.last_metadata = Some((metadata_type, metadata.copied()));
        }

        fn dxgi_local_swapchain_cleanup_device(&mut self) {
            self.cleaned_up = true;
        }

        fn log_err(&mut self, message: &str) {
            self.errors.push(message.to_string());
        }
    }

    #[test]
    fn update_output_initializes_and_caches_unchanged_cfg() {
        let mut sc = d3d11_create_local_swapchain(MockDxgiBackend::new_rgb(), true);
        let cfg_1080p = LibvlcVideoRenderCfg {
            width: 1920,
            height: 1080,
            bitdepth: 8,
            ..LibvlcVideoRenderCfg::default()
        };
        let mut out = LibvlcVideoOutputCfg::default();

        assert!(d3d11_local_swapchain_update_output(
            &mut sc,
            &cfg_1080p,
            &mut out
        ));
        assert_eq!(out.dxgi_format, DXGI_FORMAT_B8G8R8X8_UNORM as i32);
        assert_eq!(sc.backend().update_calls, 1);
        assert_eq!(sc.backend().clear_calls, 1);

        // Identical resolution and bitdepth <= 8 must skip swapchain recreation.
        let mut out2 = LibvlcVideoOutputCfg::default();
        assert!(d3d11_local_swapchain_update_output(
            &mut sc,
            &cfg_1080p,
            &mut out2
        ));
        assert_eq!(sc.backend().update_calls, 1);
        assert_eq!(out2.dxgi_format, DXGI_FORMAT_B8G8R8X8_UNORM as i32);

        // Increasing bitdepth > 8 triggers 10-bit swapchain recreation.
        let cfg_10bit = LibvlcVideoRenderCfg {
            width: 1920,
            height: 1080,
            bitdepth: 10,
            ..LibvlcVideoRenderCfg::default()
        };
        assert!(d3d11_local_swapchain_update_output(
            &mut sc,
            &cfg_10bit,
            &mut out2
        ));
        assert_eq!(sc.backend().update_calls, 2);
        assert_eq!(out2.dxgi_format, DXGI_FORMAT_R10G10B10A2_UNORM as i32);
    }

    #[test]
    fn format_search_fallback_order_and_failure() {
        // Fallback 1: RGB with alpha (alpha_bits == 1)
        let mut backend_alpha = MockDxgiBackend {
            supported_formats: vec![(
                DXGI_RGB_FORMAT,
                8,
                1,
                D3dFormat {
                    name: "R8G8B8A8".to_string(),
                    format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
                    bits_per_channel: 8,
                    bits_for_alpha: 8,
                    ..D3dFormat::default()
                },
            )],
            adapter_ok: true,
            update_swapchain_ok: true,
            back_buffer_ok: true,
            create_rtv_ok: true,
            ..MockDxgiBackend::default()
        };
        let mut sc = d3d11_create_local_swapchain(backend_alpha, false);
        let cfg = LibvlcVideoRenderCfg {
            width: 1280,
            height: 720,
            bitdepth: 8,
            ..LibvlcVideoRenderCfg::default()
        };
        assert!(sc.update_swapchain(&cfg));
        let queries = sc.backend().queries.borrow();
        assert_eq!(queries.len(), 2);
        assert_eq!((queries[0].rgb_yuv, queries[0].alpha_bits), (DXGI_RGB_FORMAT, 0));
        assert_eq!((queries[1].rgb_yuv, queries[1].alpha_bits), (DXGI_RGB_FORMAT, 1));
        drop(queries);

        // Fallback 2: YUV without alpha
        backend_alpha = MockDxgiBackend {
            supported_formats: vec![(
                DXGI_YUV_FORMAT,
                8,
                0,
                D3dFormat {
                    name: "NV12".to_string(),
                    format_texture: DXGI_FORMAT_NV12,
                    bits_per_channel: 8,
                    ..D3dFormat::default()
                },
            )],
            adapter_ok: true,
            update_swapchain_ok: true,
            back_buffer_ok: true,
            create_rtv_ok: true,
            ..MockDxgiBackend::default()
        };
        let mut sc_yuv = d3d11_create_local_swapchain(backend_alpha, true);
        assert!(sc_yuv.update_swapchain(&cfg));
        let q_yuv = sc_yuv.backend().queries.borrow();
        assert_eq!(q_yuv.len(), 3);
        assert_eq!((q_yuv[2].rgb_yuv, q_yuv[2].alpha_bits), (DXGI_YUV_FORMAT, 0));

        // Failure when no format matches
        let mut sc_none = d3d11_create_local_swapchain(MockDxgiBackend::default(), true);
        assert!(!sc_none.update_swapchain(&cfg));
        assert_eq!(
            sc_none.backend().errors.last().map(String::as_str),
            Some("Could not get the SwapChain format.")
        );
    }

    #[test]
    fn select_plane_and_start_end_rendering() {
        let mut backend = MockDxgiBackend::new_rgb();
        backend.multi_plane = true;
        let mut sc = d3d11_create_local_swapchain(backend, true);

        let mut selected = None;
        assert!(!d3d11_local_swapchain_select_plane(&sc, 0, &mut selected));
        assert!(!d3d11_local_swapchain_select_plane(
            &sc,
            DXGI_MAX_RENDER_TARGET,
            &mut selected
        ));

        let cfg = LibvlcVideoRenderCfg {
            width: 640,
            height: 360,
            bitdepth: 8,
            ..LibvlcVideoRenderCfg::default()
        };
        let mut out = LibvlcVideoOutputCfg::default();
        assert!(d3d11_local_swapchain_update_output(&mut sc, &cfg, &mut out));

        assert!(d3d11_local_swapchain_select_plane(&sc, 0, &mut selected));
        assert_eq!(selected.as_ref().map(|r| r.plane_index), Some(0));
        assert!(d3d11_local_swapchain_select_plane(&sc, 1, &mut selected));
        assert_eq!(selected.as_ref().map(|r| r.plane_index), Some(1));
        assert!(!d3d11_local_swapchain_select_plane(&sc, 2, &mut selected));

        let clears_before = sc.backend().clear_calls;
        assert!(d3d11_local_swapchain_start_end_rendering(&mut sc, false));
        assert_eq!(sc.backend().clear_calls, clears_before);
        assert!(d3d11_local_swapchain_start_end_rendering(&mut sc, true));
        assert_eq!(sc.backend().clear_calls, clears_before + 1);
    }

    #[test]
    fn swap_metadata_and_cleanup_forward_correctly() {
        let mut sc = d3d11_create_local_swapchain(MockDxgiBackend::new_rgb(), true);
        d3d11_local_swapchain_swap(&mut sc);
        assert_eq!(sc.backend().swap_calls, 1);

        let hdr10 = LibvlcVideoMetadata::FrameHdr10(LibvlcVideoFrameHdr10Metadata {
            max_mastering_luminance: 10_000_000,
            min_mastering_luminance: 50,
            max_content_light_level: 1000,
            max_frame_average_light_level: 400,
            ..LibvlcVideoFrameHdr10Metadata::default()
        });
        d3d11_local_swapchain_set_metadata(
            &mut sc,
            LibvlcVideoMetadataType::FrameHdr10,
            Some(&hdr10),
        );
        assert_eq!(
            sc.backend().last_metadata,
            Some((LibvlcVideoMetadataType::FrameHdr10, Some(hdr10)))
        );

        d3d11_local_swapchain_cleanup_device(sc);
    }
}
