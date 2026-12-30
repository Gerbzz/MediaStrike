//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/dxva2.c`.
//!
//! DirectX Video Acceleration (DXVA) 2.0 hardware-accelerated video decoder
//! helper implementation, ported from `modules/codec/avcodec/dxva2.c`.
//!
//! Original C module copyright & license provenance:
//! - Copyright (C) 2009 Geoffroy Couprie
//! - Copyright (C) 2009 Laurent Aimar
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Module description string (`set_description`).
pub const MODULE_DESCRIPTION: &str = "DirectX Video Acceleration (DXVA) 2.0";
/// Module capability string (`set_capability("hw decoder", 110)`).
pub const MODULE_CAPABILITY: &str = "hw decoder";
/// Module priority (`set_va_callback(Open, 110)`).
pub const MODULE_PRIORITY: i32 = 110;

/// Maximum number of hardware surfaces in a DXVA2 pool (`MAX_SURFACE_COUNT`).
pub const MAX_SURFACE_COUNT: usize = 64;

/// PCI vendor ID for Intel GPUs (`GPU_MANUFACTURER_INTEL`).
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;

/// `DXVA2_E_NEW_VIDEO_DEVICE` HRESULT (`0x80041001`).
pub const DXVA2_E_NEW_VIDEO_DEVICE: i32 = 0x8004_1001_u32 as i32;
/// Generic `S_OK` HRESULT.
pub const HRESULT_OK: i32 = 0;

/// D3D9 memory pool constant (`D3DPOOL_DEFAULT`).
pub const D3DPOOL_DEFAULT: u32 = 0;
/// DXVA2 decoder render target surface type (`DXVA2_VideoDecoderRenderTarget`).
pub const DXVA2_VIDEO_DECODER_RENDER_TARGET: u32 = 1;

/// VLC D3D9 opaque 8-bit chroma (`VLC_CODEC_D3D9_OPAQUE`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
/// VLC D3D9 opaque 10-bit chroma (`VLC_CODEC_D3D9_OPAQUE_10B`).
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Pixel format identifier matching `AV_PIX_FMT_DXVA2_VLD`.
pub const AV_PIX_FMT_DXVA2_VLD: i32 = 51;
/// Codec identifier matching `AV_CODEC_ID_H264`.
pub const AV_CODEC_ID_H264: i32 = 27;

/// Standard `DXVA_NoEncrypt` GUID (`{1B81BED0-A0C7-11D3-B984-00C04F2E73C5}`).
pub const DXVA_NO_ENCRYPT: Guid = Guid {
    data1: 0x1b81_bed0,
    data2: 0xa0c7,
    data3: 0x11d3,
    data4: [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
};

/// `VLC_VIDEO_CONTEXT_DXVA2` discriminator.
pub const VLC_VIDEO_CONTEXT_DXVA2: u32 = 1;

/// Returns `true` when an HRESULT indicates failure (sign bit set).
pub const fn hresult_failed(hr: i32) -> bool {
    hr < 0
}

/// Returns `true` when an HRESULT indicates success.
pub const fn hresult_succeeded(hr: i32) -> bool {
    hr >= 0
}

/// Packs four ASCII bytes into a Direct3D `D3DFORMAT` (`MAKEFOURCC`).
pub const fn make_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    u32::from_le_bytes([a, b, c, d])
}

pub const D3DFMT_YV12: u32 = make_fourcc(b'Y', b'V', b'1', b'2');
pub const D3DFMT_NV12: u32 = make_fourcc(b'N', b'V', b'1', b'2');
pub const D3DFMT_P010: u32 = make_fourcc(b'P', b'0', b'1', b'0');
pub const D3DFMT_AYUV: u32 = make_fourcc(b'A', b'Y', b'U', b'V');
pub const D3DFMT_YUY2: u32 = make_fourcc(b'Y', b'U', b'Y', b'2');
pub const D3DFMT_Y410: u32 = make_fourcc(b'Y', b'4', b'1', b'0');
pub const D3DFMT_Y210: u32 = make_fourcc(b'Y', b'2', b'1', b'0');
pub const D3DFMT_UYVY: u32 = make_fourcc(b'U', b'Y', b'V', b'Y');
pub const D3DFMT_X8R8G8B8: u32 = 22;
pub const D3DFMT_A8R8G8B8: u32 = 21;
pub const D3DFMT_R8G8B8: u32 = 20;
pub const D3DFMT_R5G6B5: u32 = 23;
pub const D3DFMT_X1R5G5B5: u32 = 24;

/// Windows COM / DXVA GUID.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Mirrors `IsEqualGUID`.
    pub fn is_equal(&self, other: &Self) -> bool {
        self == other
    }
}

/// D3D9 pixel format descriptor (`d3d9_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9Format {
    pub name: &'static str,
    pub format: u32,
    pub vlc_chroma: VlcFourcc,
}

/// Supported D3D9 output formats in preference order (`d3d_formats` in `d3d9_fmt.c`).
pub const D3D9_FORMATS: &[D3d9Format] = &[
    D3d9Format {
        name: "YV12",
        format: D3DFMT_YV12,
        vlc_chroma: VlcFourcc::from_bytes(*b"YV12"),
    },
    D3d9Format {
        name: "NV12",
        format: D3DFMT_NV12,
        vlc_chroma: VlcFourcc::from_bytes(*b"NV12"),
    },
    D3d9Format {
        name: "P010",
        format: D3DFMT_P010,
        vlc_chroma: VlcFourcc::from_bytes(*b"P010"),
    },
    D3d9Format {
        name: "AYUV",
        format: D3DFMT_AYUV,
        vlc_chroma: VlcFourcc::from_bytes(*b"YUVA"),
    },
    D3d9Format {
        name: "YUY2",
        format: D3DFMT_YUY2,
        vlc_chroma: VlcFourcc::from_bytes(*b"YUYV"),
    },
    D3d9Format {
        name: "Y410",
        format: D3DFMT_Y410,
        vlc_chroma: VlcFourcc::from_bytes(*b"Y410"),
    },
    D3d9Format {
        name: "Y210",
        format: D3DFMT_Y210,
        vlc_chroma: VlcFourcc::from_bytes(*b"Y210"),
    },
    D3d9Format {
        name: "UYVY",
        format: D3DFMT_UYVY,
        vlc_chroma: VlcFourcc::from_bytes(*b"UYVY"),
    },
    D3d9Format {
        name: "X8R8G8B8",
        format: D3DFMT_X8R8G8B8,
        vlc_chroma: VlcFourcc::from_bytes(*b"BGRX"),
    },
    D3d9Format {
        name: "A8R8G8B8",
        format: D3DFMT_A8R8G8B8,
        vlc_chroma: VlcFourcc::from_bytes(*b"BGRA"),
    },
    D3d9Format {
        name: "R8G8B8",
        format: D3DFMT_R8G8B8,
        vlc_chroma: VlcFourcc::from_bytes(*b"RV24"),
    },
    D3d9Format {
        name: "R5G6B5",
        format: D3DFMT_R5G6B5,
        vlc_chroma: VlcFourcc::from_bytes(*b"RV16"),
    },
    D3d9Format {
        name: "X1R5G5B5",
        format: D3DFMT_X1R5G5B5,
        vlc_chroma: VlcFourcc::from_bytes(*b"RV15"),
    },
];

/// Looks up a `D3d9Format` entry by raw `D3DFORMAT` value (`D3D9FormatFourcc`).
pub fn d3d9_format_fourcc(d3dfmt: u32) -> Option<&'static D3d9Format> {
    D3D9_FORMATS.iter().find(|entry| entry.format == d3dfmt)
}

/// D3D9 adapter identifier (`D3DADAPTER_IDENTIFIER9`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dAdapterIdentifier9 {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub revision: u32,
    pub driver_version_low_part: u32,
    pub driver_version_high_part: u32,
}

/// `DXVA2_Frequency` rational frequency pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2Frequency {
    pub numerator: u32,
    pub denominator: u32,
}

/// `DXVA2_ExtendedFormat` descriptor fields.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ExtendedFormat {
    pub sample_format: u32,
    pub video_chroma_subsampling: u32,
    pub nominal_range: u32,
    pub video_transfer_matrix: u32,
    pub video_lighting: u32,
    pub video_primaries: u32,
    pub video_transfer_function: u32,
}

/// `DXVA2_VideoDesc` structure passed to `GetDecoderConfigurations` / `CreateVideoDecoder`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2VideoDesc {
    pub sample_width: u32,
    pub sample_height: u32,
    pub sample_format: Dxva2ExtendedFormat,
    pub format: u32,
    pub input_sample_freq: Dxva2Frequency,
    pub output_frame_freq: Dxva2Frequency,
    pub uab_protection_level: u32,
    pub reserved: u32,
}

/// `DXVA2_ConfigPictureDecode` bitstream/decoder configuration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dxva2ConfigPictureDecode {
    pub guid_config_bitstream_encryption: Guid,
    pub guid_config_mbcontrol_encryption: Guid,
    pub guid_config_resid_diff_encryption: Guid,
    pub config_bitstream_raw: u16,
    pub config_mbcontrol_raster_order: u16,
    pub config_resid_diff_host: u16,
    pub config_spatial_resid8: u16,
    pub config_resid8_subtraction: u16,
    pub config_spatial_host8or9_clipping: u16,
    pub config_spatial_resid_interleaved: u16,
    pub config_intra_resid_unsigned: u16,
    pub config_resid_diff_accelerator: u16,
    pub config_host_inverse_scan: u16,
    pub config_specific_idct: u16,
    pub config_4grouped_coefs: u16,
    pub config_min_render_target_buff_count: u16,
    pub config_decoder_specific: u16,
}

/// `directx_va_mode_t` decoder profile descriptor.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirectxVaMode {
    pub name: String,
    pub guid: Guid,
    pub bit_depth: u8,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub codec_id: i32,
}

/// Subset of `video_format_t` needed by DXVA2 setup and surface allocation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub chroma: VlcFourcc,
}

/// `struct dxva_context` attached to `AVCodecContext::hwaccel_context`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxvaContext {
    pub decoder_id: Option<u64>,
    pub cfg: Option<Dxva2ConfigPictureDecode>,
    pub surface_count: usize,
    pub surface_ids: Vec<u64>,
}

/// Minimal `AVCodecContext` state touched by `dxva2.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvCodecContext {
    pub codec_id: i32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub hwaccel_context: Option<DxvaContext>,
}

/// Opaque D3D9 picture system handle (`picture_sys_d3d9_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureSysD3d9 {
    pub surface_id: u64,
}

/// `d3d9_pic_context` base context.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9PicContext {
    pub video_context_format: u32,
    pub picsys: PictureSysD3d9,
}

/// `struct dxva2_pic_context` linking picture context with pooled VA surface.
#[derive(Debug, Clone)]
pub struct Dxva2PicContext {
    pub ctx: D3d9PicContext,
    pub va_surface: Arc<VaSurface>,
}

impl Dxva2PicContext {
    /// Mirrors `dxva2_pic_context_copy` by incrementing the VA surface reference count.
    pub fn duplicate(&self) -> Self {
        self.va_surface.add_ref();
        Self {
            ctx: self.ctx.clone(),
            va_surface: Arc::clone(&self.va_surface),
        }
    }

    /// Mirrors `dxva2_pic_context_destroy` by releasing the VA surface reference.
    pub fn destroy(self) {
        self.va_surface.release();
    }
}

/// Reference-counted VA pool surface (`vlc_va_surface_t`).
#[derive(Debug)]
pub struct VaSurface {
    index: usize,
    ref_count: AtomicUsize,
}

impl VaSurface {
    fn new(index: usize) -> Self {
        Self {
            index,
            ref_count: AtomicUsize::new(1),
        }
    }

    /// Mirrors `va_surface_GetIndex`.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Mirrors `va_surface_AddRef`.
    pub fn add_ref(&self) {
        self.ref_count.fetch_add(1, Ordering::Relaxed);
    }

    /// Mirrors `va_surface_Release`, returning the remaining reference count.
    pub fn release(&self) -> usize {
        let prev = self.ref_count.fetch_sub(1, Ordering::AcqRel);
        prev.saturating_sub(1)
    }

    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }
}

/// Pure-Rust surface pool mirroring `va_pool_t` behavior used by `dxva2.c`.
#[derive(Debug)]
pub struct VaPool {
    free_indices: VecDeque<usize>,
    total_surfaces: usize,
    closed: bool,
}

impl VaPool {
    pub fn new() -> Self {
        Self {
            free_indices: VecDeque::new(),
            total_surfaces: 0,
            closed: false,
        }
    }

    /// Configures `count` surfaces in the pool (bounded by `MAX_SURFACE_COUNT`).
    pub fn setup(&mut self, count: usize) -> VlcResult<()> {
        if count == 0 || count > MAX_SURFACE_COUNT {
            return Err(VlcError::InvalidArg(format!(
                "surface count {count} out of range 1..={MAX_SURFACE_COUNT}"
            )));
        }
        self.free_indices.clear();
        for i in 0..count {
            self.free_indices.push_back(i);
        }
        self.total_surfaces = count;
        Ok(())
    }

    /// Allocates an available surface from the pool (`va_pool_Get`).
    pub fn acquire(&mut self) -> Option<Arc<VaSurface>> {
        if self.closed {
            return None;
        }
        let idx = self.free_indices.pop_front()?;
        Some(Arc::new(VaSurface::new(idx)))
    }

    /// Returns a released surface index back to the pool.
    pub fn recycle(&mut self, surface: Arc<VaSurface>) {
        let remaining = surface.release();
        if remaining == 0 && !self.closed && surface.index() < self.total_surfaces {
            self.free_indices.push_back(surface.index());
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
        self.free_indices.clear();
    }

    pub fn available_count(&self) -> usize {
        self.free_indices.len()
    }
}

impl Default for VaPool {
    fn default() -> Self {
        Self::new()
    }
}

/// Abstract DXVA2 / D3D9 device & decoder service interface.
///
/// Replaces Windows COM calls (`IDirect3DDeviceManager9`,
/// `IDirectXVideoDecoderService`, `IDirectXVideoDecoder`, `IDirect3DSurface9`)
/// with a deterministic, safe Rust trait boundary.
pub trait Dxva2Backend {
    /// Returns adapter identification (`d3d9_decoder->d3ddev.identifier`).
    fn adapter_identifier(&self) -> &D3dAdapterIdentifier9;

    /// `DXVA2CreateDirect3DDeviceManager9` + `ResetDevice` + `OpenDeviceHandle` + `GetVideoService`.
    fn open_video_service(&mut self) -> Result<u64, i32>;

    /// `IDirect3DDeviceManager9_TestDevice(devmng, device)`.
    fn test_device(&self, device_handle: u64) -> i32;

    /// `IDirectXVideoDecoderService_GetDecoderDeviceGuids`.
    fn get_decoder_device_guids(&self) -> Result<Vec<Guid>, i32>;

    /// `directx_va_canUseDecoder` blocklist check.
    fn can_use_decoder(&self, vendor_id: u32, device_id: u32, codec_guid: &Guid, driver_build: u32) -> bool;

    /// `IDirectXVideoDecoderService_GetDecoderRenderTargets`.
    fn get_decoder_render_targets(&self, codec_guid: &Guid) -> Result<Vec<u32>, i32>;

    /// `IDirectXVideoDecoderService_CreateSurface` allocating `count` surfaces.
    fn create_surfaces(
        &mut self,
        width: u32,
        height: u32,
        count: usize,
        format: u32,
        pool: u32,
        usage: u32,
        surface_type: u32,
    ) -> Result<Vec<u64>, i32>;

    /// Releases a list of surface handles.
    fn release_surfaces(&mut self, surfaces: &[u64]);

    /// `IDirectXVideoDecoderService_GetDecoderConfigurations`.
    fn get_decoder_configurations(
        &self,
        codec_guid: &Guid,
        desc: &Dxva2VideoDesc,
    ) -> Result<Vec<Dxva2ConfigPictureDecode>, i32>;

    /// `IDirectXVideoDecoderService_CreateVideoDecoder`.
    fn create_video_decoder(
        &mut self,
        codec_guid: &Guid,
        desc: &Dxva2VideoDesc,
        cfg: &Dxva2ConfigPictureDecode,
        surfaces: &[u64],
    ) -> Result<u64, i32>;

    /// Releases decoder, surfaces, device handle, and device manager.
    fn destroy_video_decoder(&mut self, decoder_id: Option<u64>, surfaces: &[u64], device_handle: Option<u64>);
}

/// Configuration input matching `struct vlc_va_cfg`.
#[derive(Debug, Clone)]
pub struct VlcVaConfig {
    pub hwfmt: i32,
    pub fmt_out: VideoFormat,
    pub candidate_modes: Vec<DirectxVaMode>,
    pub surface_count: usize,
}

/// Output frame descriptor populated by `dxva2_get`.
#[derive(Debug, Clone)]
pub struct Dxva2OutputFrame {
    pub pic_context: Dxva2PicContext,
    /// Mirrors `frame->data[3]` storing the surface handle/pointer identifier.
    pub frame_surface_handle: u64,
}

/// Internal state of an open DXVA2 VA module instance (`vlc_va_sys_t`).
#[derive(Debug)]
pub struct VlcVaDxva2 {
    pub vctx_format: u32,
    pub device_handle: Option<u64>,
    pub render: u32,
    pub cfg: Dxva2ConfigPictureDecode,
    pub selected_decoder: Option<DirectxVaMode>,
    pub hw_surfaces: Vec<u64>,
    pub hw: DxvaContext,
    pub va_pool: VaPool,
    pub diagnostics: Vec<String>,
}

/// Computes the normalized Intel driver build number as done in `DxSetupOutput`.
pub fn intel_driver_build(identifier: &D3dAdapterIdentifier9) -> u32 {
    let mut driver_build = identifier.driver_version_low_part & 0xFFFF;
    let high_word = identifier.driver_version_low_part >> 16;
    if identifier.vendor_id == GPU_MANUFACTURER_INTEL && high_word >= 100 {
        driver_build += (high_word - 100) * 1000;
    }
    driver_build
}

/// Selects the preferred D3D9 render target format for a `DirectxVaMode`.
pub fn preferred_output_format(mode: &DirectxVaMode) -> u32 {
    if mode.bit_depth > 8 {
        if mode.log2_chroma_w == 0 && mode.log2_chroma_h == 0 {
            D3DFMT_Y410
        } else if mode.log2_chroma_w == 1 && mode.log2_chroma_h == 0 {
            D3DFMT_Y210
        } else {
            D3DFMT_P010
        }
    } else if mode.log2_chroma_w == 0 && mode.log2_chroma_h == 0 {
        D3DFMT_AYUV
    } else if mode.log2_chroma_w == 1 && mode.log2_chroma_h == 0 {
        D3DFMT_YUY2
    } else {
        D3DFMT_NV12
    }
}

/// Maps the chosen D3D9 render target format to VLC's opaque D3D9 chroma.
pub fn chroma_for_render_format(render: u32) -> VlcFourcc {
    if render == D3DFMT_P010 || render == D3DFMT_Y410 || render == D3DFMT_Y210 {
        VLC_CODEC_D3D9_OPAQUE_10B
    } else {
        VLC_CODEC_D3D9_OPAQUE
    }
}

/// Constructs `DXVA2_VideoDesc` from a `VideoFormat` and render `D3DFORMAT`.
pub fn build_video_desc(fmt: &VideoFormat, render: u32) -> Dxva2VideoDesc {
    let freq = if fmt.frame_rate > 0 && fmt.frame_rate_base > 0 {
        Dxva2Frequency {
            numerator: fmt.frame_rate,
            denominator: fmt.frame_rate_base,
        }
    } else {
        Dxva2Frequency {
            numerator: 0,
            denominator: 0,
        }
    };

    Dxva2VideoDesc {
        sample_width: fmt.width,
        sample_height: fmt.height,
        sample_format: Dxva2ExtendedFormat::default(),
        format: render,
        input_sample_freq: freq,
        output_frame_freq: freq,
        uab_protection_level: 0,
        reserved: 0,
    }
}

/// Scores and selects the best `DXVA2_ConfigPictureDecode` (`DxCreateVideoDecoder`).
pub fn select_best_decoder_config(
    configs: &[Dxva2ConfigPictureDecode],
    codec_id: i32,
) -> Option<Dxva2ConfigPictureDecode> {
    let mut best_cfg: Option<Dxva2ConfigPictureDecode> = None;
    let mut best_score: i32 = 0;

    for cfg in configs {
        let mut score = if cfg.config_bitstream_raw == 1 {
            1
        } else if codec_id == AV_CODEC_ID_H264 && cfg.config_bitstream_raw == 2 {
            2
        } else {
            continue;
        };

        if cfg.guid_config_bitstream_encryption.is_equal(&DXVA_NO_ENCRYPT) {
            score += 16;
        }

        if best_score < score {
            best_score = score;
            best_cfg = Some(*cfg);
        }
    }

    if best_score > 0 { best_cfg } else { None }
}

/// Formats a `u32` D3DFORMAT as a 4-character string if printable.
pub fn format_fourcc_name(fmt: u32) -> String {
    VlcFourcc(fmt).to_string()
}

impl VlcVaDxva2 {
    /// Opens and initializes a DXVA2 video acceleration instance (`Open`).
    pub fn open<B: Dxva2Backend>(
        backend: &mut B,
        avctx: &mut AvCodecContext,
        cfg: &VlcVaConfig,
    ) -> VlcResult<(Self, VideoFormat)> {
        if cfg.hwfmt != AV_PIX_FMT_DXVA2_VLD {
            return Err(VlcError::Unsupported(format!(
                "unsupported hw pixel format: {}",
                cfg.hwfmt
            )));
        }
        if cfg.surface_count == 0 || cfg.surface_count > MAX_SURFACE_COUNT {
            return Err(VlcError::InvalidArg(format!(
                "invalid DXVA2 surface count: {}",
                cfg.surface_count
            )));
        }

        avctx.hwaccel_context = None;

        let mut sys = Self {
            vctx_format: 0,
            device_handle: None,
            render: 0,
            cfg: Dxva2ConfigPictureDecode::default(),
            selected_decoder: None,
            hw_surfaces: Vec::new(),
            hw: DxvaContext::default(),
            va_pool: VaPool::new(),
            diagnostics: Vec::new(),
        };

        if let Err(err) = sys.d3d_create_device(backend) {
            sys.close(backend, Some(avctx));
            return Err(err);
        }

        let input_guids = match sys.dx_get_input_list(backend) {
            Ok(list) => list,
            Err(err) => {
                sys.close(backend, Some(avctx));
                return Err(err);
            }
        };

        let mut selected = None;
        for mode in &cfg.candidate_modes {
            if !input_guids.iter().any(|g| g.is_equal(&mode.guid)) {
                continue;
            }
            if sys.dx_setup_output(backend, mode, &cfg.fmt_out).is_ok() {
                selected = Some(mode.clone());
                break;
            }
        }

        let Some(mode) = selected else {
            sys.close(backend, Some(avctx));
            return Err(VlcError::NotFound(
                "no supported DXVA2 decoder mode and output format".to_string(),
            ));
        };
        sys.selected_decoder = Some(mode);

        let mut final_fmt = cfg.fmt_out;
        final_fmt.chroma = chroma_for_render_format(sys.render);

        if let Err(err) =
            sys.dx_create_video_decoder(backend, avctx.codec_id, &final_fmt, cfg.surface_count)
        {
            sys.close(backend, Some(avctx));
            return Err(err);
        }

        sys.va_pool.setup(cfg.surface_count)?;
        sys.setup_avcodec_context(avctx);

        let ident = backend.adapter_identifier();
        sys.diagnostics.push(format!(
            "Using DXVA2 ({}, vendor 0x{:x}, device 0x{:x}, revision 0x{:x})",
            ident.description, ident.vendor_id, ident.device_id, ident.revision
        ));
        sys.vctx_format = sys.render;

        Ok((sys, final_fmt))
    }

    /// Creates the D3D9 device manager and video decoder service (`D3dCreateDevice`).
    fn d3d_create_device<B: Dxva2Backend>(&mut self, backend: &mut B) -> VlcResult<()> {
        let handle = backend.open_video_service().map_err(|hr| {
            VlcError::Generic(format!("DXVA2 open_video_service failed (hr=0x{hr:08X})"))
        })?;
        self.device_handle = Some(handle);
        self.diagnostics
            .push("obtained IDirect3DDeviceManager9".to_string());
        Ok(())
    }

    /// Queries decoder GUIDs supported by the device (`DxGetInputList`).
    fn dx_get_input_list<B: Dxva2Backend>(&mut self, backend: &B) -> VlcResult<Vec<Guid>> {
        backend.get_decoder_device_guids().map_err(|hr| {
            VlcError::Generic(format!(
                "IDirectXVideoDecoderService_GetDecoderDeviceGuids failed (hr=0x{hr:08X})"
            ))
        })
    }

    /// Selects a blocklist-clean decoder render target format (`DxSetupOutput`).
    pub fn dx_setup_output<B: Dxva2Backend>(
        &mut self,
        backend: &B,
        mode: &DirectxVaMode,
        _fmt: &VideoFormat,
    ) -> VlcResult<()> {
        let ident = backend.adapter_identifier();
        let driver_build = intel_driver_build(ident);
        if !backend.can_use_decoder(ident.vendor_id, ident.device_id, &mode.guid, driver_build) {
            self.diagnostics
                .push(format!("GPU blocklisted for {} codec", mode.name));
            return Err(VlcError::Unsupported(format!(
                "GPU blocklisted for {} codec",
                mode.name
            )));
        }

        let output_list = backend
            .get_decoder_render_targets(&mode.guid)
            .map_err(|hr| {
                VlcError::Generic(format!(
                    "GetDecoderRenderTargets failed (hr=0x{hr:08X})"
                ))
            })?;

        for &f in &output_list {
            if let Some(format) = d3d9_format_fourcc(f) {
                self.diagnostics
                    .push(format!("{} is supported for output", format.name));
            } else {
                self.diagnostics.push(format!(
                    "{f} is supported for output ({})",
                    format_fourcc_name(f)
                ));
            }
        }

        let preferred = preferred_output_format(mode);
        self.diagnostics.push(format!(
            "favor decoder format {} (for 4:{}:{} {} bits)",
            format_fourcc_name(preferred),
            (2 - mode.log2_chroma_w as i32) * 2,
            (2 - mode.log2_chroma_w as i32 - mode.log2_chroma_h as i32) * 2,
            mode.bit_depth
        ));

        for pass in 0..2 {
            for &candidate in &output_list {
                if pass == 0 && candidate != preferred {
                    continue;
                }
                if let Some(format) = d3d9_format_fourcc(candidate) {
                    self.diagnostics
                        .push(format!("Using decoder output '{}'", format.name));
                    self.render = format.format;
                    return Ok(());
                }
            }
        }

        Err(VlcError::NotFound(
            "no compatible D3D9 output format found".to_string(),
        ))
    }

    /// Allocates DXVA2 surfaces, selects the optimal bitstream config, and creates the decoder (`DxCreateVideoDecoder`).
    pub fn dx_create_video_decoder<B: Dxva2Backend>(
        &mut self,
        backend: &mut B,
        codec_id: i32,
        fmt: &VideoFormat,
        surface_count: usize,
    ) -> VlcResult<()> {
        if surface_count == 0 || surface_count > MAX_SURFACE_COUNT {
            return Err(VlcError::InvalidArg(format!(
                "surface_count {surface_count} out of range 1..={MAX_SURFACE_COUNT}"
            )));
        }

        let surfaces = backend
            .create_surfaces(
                fmt.width,
                fmt.height,
                surface_count,
                self.render,
                D3DPOOL_DEFAULT,
                0,
                DXVA2_VIDEO_DECODER_RENDER_TARGET,
            )
            .map_err(|hr| {
                VlcError::Generic(format!(
                    "CreateSurface {} failed (hr=0x{hr:08X})",
                    surface_count - 1
                ))
            })?;

        self.hw_surfaces = surfaces;
        self.hw.surface_count = self.hw_surfaces.len();

        // Extra single-surface allocation probe to avoid driver crash (`tstCrash`).
        match backend.create_surfaces(
            fmt.width,
            fmt.height,
            1,
            self.render,
            D3DPOOL_DEFAULT,
            0,
            DXVA2_VIDEO_DECODER_RENDER_TARGET,
        ) {
            Ok(extra) => backend.release_surfaces(&extra),
            Err(hr) => {
                backend.release_surfaces(&self.hw_surfaces);
                self.hw_surfaces.clear();
                return Err(VlcError::Generic(format!(
                    "extra buffer impossible, avoid a crash (hr=0x{hr:08X})"
                )));
            }
        }

        let dsc = build_video_desc(fmt, self.render);
        let decoder_guid = self
            .selected_decoder
            .as_ref()
            .map(|m| m.guid)
            .ok_or_else(|| VlcError::Generic("no selected decoder mode".to_string()))?;

        let configs = match backend.get_decoder_configurations(&decoder_guid, &dsc) {
            Ok(c) => c,
            Err(hr) => {
                backend.release_surfaces(&self.hw_surfaces);
                self.hw_surfaces.clear();
                return Err(VlcError::Generic(format!(
                    "GetDecoderConfigurations failed (hr=0x{hr:08X})"
                )));
            }
        };

        let Some(best_cfg) = select_best_decoder_config(&configs, codec_id) else {
            backend.release_surfaces(&self.hw_surfaces);
            self.hw_surfaces.clear();
            return Err(VlcError::Unsupported(
                "Failed to find a supported decoder configuration".to_string(),
            ));
        };
        self.cfg = best_cfg;

        match backend.create_video_decoder(&decoder_guid, &dsc, &self.cfg, &self.hw_surfaces) {
            Ok(decoder_id) => {
                self.hw.decoder_id = Some(decoder_id);
                self.hw.cfg = Some(self.cfg);
                self.hw.surface_ids = self.hw_surfaces.clone();
                Ok(())
            }
            Err(hr) => {
                backend.release_surfaces(&self.hw_surfaces);
                self.hw_surfaces.clear();
                Err(VlcError::Generic(format!(
                    "CreateVideoDecoder failed (hr=0x{hr:08X})"
                )))
            }
        }
    }

    /// Binds the DXVA2 `dxva_context` to `AVCodecContext` (`SetupAVCodecContext`).
    pub fn setup_avcodec_context(&self, avctx: &mut AvCodecContext) {
        avctx.hwaccel_context = Some(DxvaContext {
            decoder_id: self.hw.decoder_id,
            cfg: Some(self.cfg),
            surface_count: self.hw_surfaces.len(),
            surface_ids: self.hw_surfaces.clone(),
        });
    }

    /// Acquires a surface and builds the picture context for a decoded frame (`Get`).
    pub fn get<B: Dxva2Backend>(&mut self, backend: &B) -> VlcResult<Dxva2OutputFrame> {
        let device_handle = self
            .device_handle
            .ok_or_else(|| VlcError::Generic("missing DXVA2 device handle".to_string()))?;

        let hr = backend.test_device(device_handle);
        if hresult_failed(hr) {
            if hr == DXVA2_E_NEW_VIDEO_DEVICE {
                self.diagnostics
                    .push("New video device detected.".to_string());
            } else {
                self.diagnostics
                    .push(format!("device not usable. (hr=0x{hr:08X})"));
            }
            return Err(VlcError::Generic(format!(
                "DXVA2 TestDevice failed (hr=0x{hr:08X})"
            )));
        }

        let va_surface = self
            .va_pool
            .acquire()
            .ok_or_else(|| VlcError::NotFound("no available VA surface in pool".to_string()))?;

        let surface_id = *self
            .hw_surfaces
            .get(va_surface.index())
            .ok_or_else(|| VlcError::Generic("surface index out of bounds".to_string()))?;

        let pic_context = Dxva2PicContext {
            ctx: D3d9PicContext {
                video_context_format: self.vctx_format,
                picsys: PictureSysD3d9 { surface_id },
            },
            va_surface,
        };

        Ok(Dxva2OutputFrame {
            frame_surface_handle: pic_context.ctx.picsys.surface_id,
            pic_context,
        })
    }

    /// Releases a previously acquired picture context back into the VA pool.
    pub fn release_frame(&mut self, frame: Dxva2OutputFrame) {
        self.va_pool.recycle(frame.pic_context.va_surface);
    }

    /// Closes the VA module and destroys decoder/device resources (`Close` / `DxDestroyVideoDecoder`).
    pub fn close<B: Dxva2Backend>(&mut self, backend: &mut B, avctx: Option<&mut AvCodecContext>) {
        if let Some(ctx) = avctx {
            ctx.hwaccel_context = None;
        }
        self.va_pool.close();
        backend.destroy_video_decoder(
            self.hw.decoder_id.take(),
            &self.hw_surfaces,
            self.device_handle.take(),
        );
        self.hw_surfaces.clear();
        self.hw.surface_ids.clear();
        self.hw.surface_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDxva2Backend {
        identifier: D3dAdapterIdentifier9,
        guids: Vec<Guid>,
        render_targets: Vec<u32>,
        configs: Vec<Dxva2ConfigPictureDecode>,
        test_device_hr: i32,
        fail_extra_surface: bool,
        blocklisted: bool,
        destroyed: bool,
        next_surface_id: u64,
        released_surfaces: Vec<u64>,
    }

    impl MockDxva2Backend {
        fn new_h264(guid: Guid) -> Self {
            Self {
                identifier: D3dAdapterIdentifier9 {
                    description: "Mock Intel Iris".to_string(),
                    vendor_id: GPU_MANUFACTURER_INTEL,
                    device_id: 0x9A49,
                    revision: 1,
                    driver_version_low_part: (101 << 16) | 512,
                    driver_version_high_part: 27,
                },
                guids: vec![guid],
                render_targets: vec![D3DFMT_YV12, D3DFMT_NV12],
                configs: vec![
                    Dxva2ConfigPictureDecode {
                        config_bitstream_raw: 1,
                        guid_config_bitstream_encryption: Guid::default(),
                        ..Default::default()
                    },
                    Dxva2ConfigPictureDecode {
                        config_bitstream_raw: 2,
                        guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
                        ..Default::default()
                    },
                ],
                test_device_hr: HRESULT_OK,
                fail_extra_surface: false,
                blocklisted: false,
                destroyed: false,
                next_surface_id: 100,
                released_surfaces: Vec::new(),
            }
        }
    }

    impl Dxva2Backend for MockDxva2Backend {
        fn adapter_identifier(&self) -> &D3dAdapterIdentifier9 {
            &self.identifier
        }

        fn open_video_service(&mut self) -> Result<u64, i32> {
            Ok(42)
        }

        fn test_device(&self, _device_handle: u64) -> i32 {
            self.test_device_hr
        }

        fn get_decoder_device_guids(&self) -> Result<Vec<Guid>, i32> {
            Ok(self.guids.clone())
        }

        fn can_use_decoder(
            &self,
            _vendor_id: u32,
            _device_id: u32,
            _codec_guid: &Guid,
            _driver_build: u32,
        ) -> bool {
            !self.blocklisted
        }

        fn get_decoder_render_targets(&self, _codec_guid: &Guid) -> Result<Vec<u32>, i32> {
            Ok(self.render_targets.clone())
        }

        fn create_surfaces(
            &mut self,
            _width: u32,
            _height: u32,
            count: usize,
            _format: u32,
            _pool: u32,
            _usage: u32,
            _surface_type: u32,
        ) -> Result<Vec<u64>, i32> {
            if self.fail_extra_surface && count == 1 {
                return Err(0x8007_000E_u32 as i32);
            }
            let mut ids = Vec::with_capacity(count);
            for _ in 0..count {
                self.next_surface_id += 1;
                ids.push(self.next_surface_id);
            }
            Ok(ids)
        }

        fn release_surfaces(&mut self, surfaces: &[u64]) {
            self.released_surfaces.extend_from_slice(surfaces);
        }

        fn get_decoder_configurations(
            &self,
            _codec_guid: &Guid,
            _desc: &Dxva2VideoDesc,
        ) -> Result<Vec<Dxva2ConfigPictureDecode>, i32> {
            Ok(self.configs.clone())
        }

        fn create_video_decoder(
            &mut self,
            _codec_guid: &Guid,
            _desc: &Dxva2VideoDesc,
            _cfg: &Dxva2ConfigPictureDecode,
            _surfaces: &[u64],
        ) -> Result<u64, i32> {
            Ok(777)
        }

        fn destroy_video_decoder(
            &mut self,
            _decoder_id: Option<u64>,
            surfaces: &[u64],
            _device_handle: Option<u64>,
        ) {
            self.released_surfaces.extend_from_slice(surfaces);
            self.destroyed = true;
        }
    }

    #[test]
    fn preferred_format_and_intel_driver_build() {
        let ident = D3dAdapterIdentifier9 {
            vendor_id: GPU_MANUFACTURER_INTEL,
            driver_version_low_part: (102 << 16) | 1234,
            ..Default::default()
        };
        assert_eq!(intel_driver_build(&ident), 3234);

        let m_420_8 = DirectxVaMode {
            name: "H264".to_string(),
            guid: Guid::default(),
            bit_depth: 8,
            nb_components: 3,
            log2_chroma_w: 1,
            log2_chroma_h: 1,
            codec_id: AV_CODEC_ID_H264,
        };
        assert_eq!(preferred_output_format(&m_420_8), D3DFMT_NV12);
        assert_eq!(chroma_for_render_format(D3DFMT_NV12), VLC_CODEC_D3D9_OPAQUE);

        let m_444_10 = DirectxVaMode {
            bit_depth: 10,
            log2_chroma_w: 0,
            log2_chroma_h: 0,
            ..m_420_8
        };
        assert_eq!(preferred_output_format(&m_444_10), D3DFMT_Y410);
        assert_eq!(
            chroma_for_render_format(D3DFMT_Y410),
            VLC_CODEC_D3D9_OPAQUE_10B
        );
    }

    #[test]
    fn decoder_config_scoring_prefers_unencrypted_h264_raw2() {
        let configs = [
            Dxva2ConfigPictureDecode {
                config_bitstream_raw: 1,
                guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
                ..Default::default()
            },
            Dxva2ConfigPictureDecode {
                config_bitstream_raw: 2,
                guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
                ..Default::default()
            },
            Dxva2ConfigPictureDecode {
                config_bitstream_raw: 3,
                guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
                ..Default::default()
            },
        ];
        let best_h264 = select_best_decoder_config(&configs, AV_CODEC_ID_H264).unwrap();
        assert_eq!(best_h264.config_bitstream_raw, 2);

        let best_other = select_best_decoder_config(&configs, 999).unwrap();
        assert_eq!(best_other.config_bitstream_raw, 1);
    }

    #[test]
    fn open_get_recycle_and_close_lifecycle() {
        let h264_guid = Guid::new(0x1b81_be68, 0xa0c7, 0x11d3, [0xb9, 0x84, 0, 0xc0, 0x4f, 0x2e, 0x73, 0xc5]);
        let mut backend = MockDxva2Backend::new_h264(h264_guid);
        let mut avctx = AvCodecContext {
            codec_id: AV_CODEC_ID_H264,
            coded_width: 1920,
            coded_height: 1080,
            hwaccel_context: None,
        };
        let cfg = VlcVaConfig {
            hwfmt: AV_PIX_FMT_DXVA2_VLD,
            fmt_out: VideoFormat {
                width: 1920,
                height: 1080,
                frame_rate: 60000,
                frame_rate_base: 1001,
                chroma: VlcFourcc::default(),
            },
            candidate_modes: vec![DirectxVaMode {
                name: "H.264 VLD".to_string(),
                guid: h264_guid,
                bit_depth: 8,
                nb_components: 3,
                log2_chroma_w: 1,
                log2_chroma_h: 1,
                codec_id: AV_CODEC_ID_H264,
            }],
            surface_count: 4,
        };

        let (mut va, final_fmt) = VlcVaDxva2::open(&mut backend, &mut avctx, &cfg).unwrap();
        assert_eq!(final_fmt.chroma, VLC_CODEC_D3D9_OPAQUE);
        assert_eq!(va.render, D3DFMT_NV12);
        assert!(avctx.hwaccel_context.is_some());

        let frame = va.get(&backend).unwrap();
        assert_eq!(frame.frame_surface_handle, 101);
        assert_eq!(va.va_pool.available_count(), 3);

        va.release_frame(frame);
        assert_eq!(va.va_pool.available_count(), 4);

        backend.test_device_hr = DXVA2_E_NEW_VIDEO_DEVICE;
        assert!(va.get(&backend).is_err());

        va.close(&mut backend, Some(&mut avctx));
        assert!(avctx.hwaccel_context.is_none());
        assert!(backend.destroyed);
    }

    #[test]
    fn extra_surface_probe_failure_releases_pool_and_cleans_up() {
        let h264_guid = Guid::new(0x1b81_be68, 0xa0c7, 0x11d3, [0xb9, 0x84, 0, 0xc0, 0x4f, 0x2e, 0x73, 0xc5]);
        let mut backend = MockDxva2Backend::new_h264(h264_guid);
        backend.fail_extra_surface = true;

        let mut avctx = AvCodecContext {
            codec_id: AV_CODEC_ID_H264,
            coded_width: 1280,
            coded_height: 720,
            hwaccel_context: None,
        };
        let cfg = VlcVaConfig {
            hwfmt: AV_PIX_FMT_DXVA2_VLD,
            fmt_out: VideoFormat {
                width: 1280,
                height: 720,
                frame_rate: 30,
                frame_rate_base: 1,
                chroma: VlcFourcc::default(),
            },
            candidate_modes: vec![DirectxVaMode {
                name: "H.264 VLD".to_string(),
                guid: h264_guid,
                bit_depth: 8,
                nb_components: 3,
                log2_chroma_w: 1,
                log2_chroma_h: 1,
                codec_id: AV_CODEC_ID_H264,
            }],
            surface_count: 3,
        };

        assert!(VlcVaDxva2::open(&mut backend, &mut avctx, &cfg).is_err());
        assert_eq!(backend.released_surfaces.len(), 3);
        assert!(backend.destroyed);
        assert!(avctx.hwaccel_context.is_none());
    }
}
