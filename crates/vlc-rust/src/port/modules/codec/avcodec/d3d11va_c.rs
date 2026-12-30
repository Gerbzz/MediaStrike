//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/d3d11va.c`
//! (Direct3D11 Video Acceleration decoder).
//!
//! Upstream copyright & provenance:
//! - Copyright (C) 2009 Geoffroy Couprie
//! - Copyright (C) 2009 Laurent Aimar
//! - Copyright (C) 2015 Steve Lhomme
//! - Copyright (C) 2015 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::HashSet;
use std::sync::Arc;

/// Module description matching `set_description(N_("Direct3D11 Video Acceleration"))`.
pub const MODULE_DESCRIPTION: &str = "Direct3D11 Video Acceleration";
/// Module subcategory (`SUBCAT_INPUT_VCODEC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_VCODEC";
/// Module capability priority (`set_va_callback(Open, 110)`).
pub const MODULE_PRIORITY: i32 = 110;

/// Maximum number of decoder output surfaces (`MAX_SURFACE_COUNT` in `directx_va.h`).
pub const MAX_SURFACE_COUNT: usize = 64;
/// Maximum shader resource views per texture/surface (`DXGI_MAX_SHADER_VIEW` in `dxgi_fmt.h`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Maximum H.264 width or height supported on Xbox 1/S hardware (`2304` in `d3d11va.c`).
pub const XBOX_H264_MAX_DIMENSION: u32 = 2304;

/// Libavcodec pixel format identifier for D3D11VA VLD (`AV_PIX_FMT_D3D11VA_VLD`).
pub const AV_PIX_FMT_D3D11VA_VLD: u32 = 0x4433_3131;
/// Libavcodec codec identifier for H.264 (`AV_CODEC_ID_H264`).
pub const AV_CODEC_ID_H264: i32 = 27;

/// D3D11 device creation flag requiring video support (`D3D11_CREATE_DEVICE_VIDEO_SUPPORT`).
pub const D3D11_CREATE_DEVICE_VIDEO_SUPPORT: u32 = 0x0800;

/// D3D11 format support flags used in `DxSetupOutput` and `DxCreateDecoderSurfaces`.
pub const D3D11_FORMAT_SUPPORT_SHADER_LOAD: u32 = 0x0000_0040;
pub const D3D11_FORMAT_SUPPORT_DECODER_OUTPUT: u32 = 0x0000_8000;
pub const D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_INPUT: u32 = 0x0002_0000;

/// D3D11 texture bind flags used in `DxCreateDecoderSurfaces`.
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x0000_0008;
pub const D3D11_BIND_DECODER: u32 = 0x0000_0200;

/// D3D11 resource usage (`D3D11_USAGE_DEFAULT`).
pub const D3D11_USAGE_DEFAULT: u32 = 0;

/// D3D11 video decoder output view dimension (`D3D11_VDOV_DIMENSION_TEXTURE2D`).
pub const D3D11_VDOV_DIMENSION_TEXTURE2D: u32 = 1;

/// DXGI format category flags (`dxgi_fmt.h`).
pub const DXGI_RGB_FORMAT: i32 = 1 << 0;
pub const DXGI_YUV_FORMAT: i32 = 1 << 1;
pub const DXGI_CHROMA_CPU: i32 = 1;
pub const DXGI_CHROMA_GPU: i32 = 2;

/// Number of DXGI formats probed in debug diagnostics (`for (int format = 0; format < 188; format++)`).
pub const DXGI_DEBUG_FORMAT_LIMIT: u32 = 188;

/// GPU manufacturer PCI vendor IDs (`dxgi_fmt.h`).
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
pub const GPU_MANUFACTURER_VIA: u32 = 0x1106;
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
pub const GPU_MANUFACTURER_S3: u32 = 0x5333;
pub const GPU_MANUFACTURER_QUALCOMM: u32 = 0x4D4F_4351;
pub const GPU_MANUFACTURER_MICROSOFT: u32 = 0x1414;
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

/// Windows GUID representation for DXVA decoder profiles and encryption modes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DxGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl DxGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// `DXVA_NoEncrypt` GUID used when scoring `D3D11_VIDEO_DECODER_CONFIG::guidConfigBitstreamEncryption`.
pub const DXVA_NO_ENCRYPT: DxGuid = DxGuid::new(
    0x1b81_bed0,
    0xa0c7,
    0x11d3,
    [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5],
);

/// Subset of `DXGI_FORMAT` values referenced by `d3d11va.c` and `dxgi_fmt.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DxgiFormat {
    #[default]
    Unknown,
    R8G8B8A8Unorm,
    B8G8R8A8Unorm,
    Nv12,
    P010,
    P016,
    Opaque420,
    Ayuv,
    Y410,
    Y416,
    Custom(u32),
}

impl DxgiFormat {
    /// Returns the numeric `DXGI_FORMAT` value.
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::Unknown => 0,
            Self::R8G8B8A8Unorm => 28,
            Self::B8G8R8A8Unorm => 87,
            Self::Nv12 => 103,
            Self::P010 => 104,
            Self::P016 => 105,
            Self::Opaque420 => 106,
            Self::Ayuv => 100,
            Self::Y410 => 101,
            Self::Y416 => 102,
            Self::Custom(v) => v,
        }
    }

    /// Equivalent to `DxgiFormatToStr(DXGI_FORMAT)`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "DXGI_FORMAT_UNKNOWN",
            Self::R8G8B8A8Unorm => "DXGI_FORMAT_R8G8B8A8_UNORM",
            Self::B8G8R8A8Unorm => "DXGI_FORMAT_B8G8R8A8_UNORM",
            Self::Nv12 => "DXGI_FORMAT_NV12",
            Self::P010 => "DXGI_FORMAT_P010",
            Self::P016 => "DXGI_FORMAT_P016",
            Self::Opaque420 => "DXGI_FORMAT_420_OPAQUE",
            Self::Ayuv => "DXGI_FORMAT_AYUV",
            Self::Y410 => "DXGI_FORMAT_Y410",
            Self::Y416 => "DXGI_FORMAT_Y416",
            Self::Custom(_) => "DXGI_FORMAT_CUSTOM",
        }
    }
}

/// Maps a PCI vendor ID to its readable name (`DxgiVendorStr`).
pub const fn dxgi_vendor_str(vendor_id: u32) -> &'static str {
    match vendor_id {
        GPU_MANUFACTURER_AMD => "ATI",
        GPU_MANUFACTURER_NVIDIA => "NVIDIA",
        GPU_MANUFACTURER_VIA => "VIA",
        GPU_MANUFACTURER_INTEL => "Intel",
        GPU_MANUFACTURER_S3 => "S3 Graphics",
        GPU_MANUFACTURER_QUALCOMM => "Qualcomm",
        GPU_MANUFACTURER_MICROSOFT => "Microsoft",
        GPU_MANUFACTURER_MTGPU => "Moore Threads",
        _ => "Unknown",
    }
}

/// Windows Display Driver Model version (`struct wddm_version`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

/// Adapter metadata (`DXGI_ADAPTER_DESC`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
}

/// D3D11 device wrapper (`d3d11_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11DeviceInfo {
    pub creation_flags: u32,
    pub has_context_mutex: bool,
    pub wddm: WddmVersion,
    pub adapter_desc: DxgiAdapterDesc,
    pub xbox_hardware: bool,
    pub multithread_protected: bool,
}

impl Default for D3d11DeviceInfo {
    fn default() -> Self {
        Self {
            creation_flags: D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            has_context_mutex: true,
            wddm: WddmVersion::default(),
            adapter_desc: DxgiAdapterDesc::default(),
            xbox_hardware: false,
            multithread_protected: false,
        }
    }
}

/// DXGI render/decoder format descriptor (`d3d_format_t`).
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
            bits_per_channel: 8,
            width_denominator: 2,
            height_denominator: 2,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DxgiFormat::Unknown; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Video format subset used by `d3d11va.c` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

/// Elementary stream input format subset (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub video: VideoFormat,
}

/// Pixel format descriptor (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtDescriptor {
    pub name: String,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub bit_depth: u8,
}

/// DirectX VA codec mode descriptor (`directx_va_mode_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DirectxVaMode {
    pub name: &'static str,
    pub guid: DxGuid,
    pub bit_depth: i32,
    pub nb_components: u8,
    pub log2_chroma_w: u8,
    pub log2_chroma_h: u8,
    pub codec: i32,
    pub workaround: i32,
}

/// `D3D11_VIDEO_DECODER_DESC`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoDecoderDesc {
    pub guid: DxGuid,
    pub sample_width: u32,
    pub sample_height: u32,
    pub output_format: DxgiFormat,
}

/// `D3D11_VIDEO_DECODER_CONFIG`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoDecoderConfig {
    pub guid_config_bitstream_encryption: DxGuid,
    pub guid_config_mb_control_encryption: DxGuid,
    pub guid_config_resid_diff_encryption: DxGuid,
    pub config_bitstream_raw: u32,
    pub config_mb_control_raster_order: u32,
    pub config_resid_diff_host: u32,
    pub config_spatial_resid8: u32,
    pub config_resid8_subtraction: u32,
    pub config_spatial_host_8or9_clipping: u32,
    pub config_spatial_resid_interleaved: u32,
    pub config_intra_resid_unsigned: u32,
    pub config_resid_diff_accelerator: u32,
    pub config_host_inverse_scan: u32,
    pub config_specific_idct: u32,
    pub config_4grouped_coefs: u32,
    pub config_min_render_target_buff_count: u16,
    pub config_decoder_specific: u16,
}

/// `D3D11_TEXTURE2D_DESC`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2DDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
    pub sample_count: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

/// `D3D11_VIDEO_DECODER_OUTPUT_VIEW_DESC`
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoDecoderOutputViewDesc {
    pub decode_profile: DxGuid,
    pub view_dimension: u32,
    pub array_slice: u32,
}

/// Opaque resource/view handle identifiers for pure-Rust D3D11 surface tracking.
pub type ResourceId = u64;
pub type ShaderResourceViewId = u64;
pub type OutputViewId = u64;
pub type VideoDecoderId = u64;
pub type VideoContextHandle = u64;
pub type VideoDeviceHandle = u64;

/// Video context metadata (`vlc_video_context` + `d3d11_video_context_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoContext {
    pub id: u64,
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

/// `picture_sys_d3d11_t`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureSysD3d11 {
    pub resource: [Option<ResourceId>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub render_src: [Option<ShaderResourceViewId>; DXGI_MAX_SHADER_VIEW],
    pub has_shared_handle: bool,
    pub own_handle: bool,
}

/// Tracked VA surface handle (`vlc_va_surface_t` in pure safe Rust).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaSurface {
    pub index: usize,
    pub ref_count: Arc<()>,
}

impl VaSurface {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            ref_count: Arc::new(()),
        }
    }

    /// Equivalent to `va_surface_GetIndex`.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Equivalent to `va_surface_AddRef`.
    pub fn add_ref(&self) -> Self {
        Self {
            index: self.index,
            ref_count: Arc::clone(&self.ref_count),
        }
    }

    /// Returns the number of live references to this VA surface.
    pub fn strong_count(&self) -> usize {
        Arc::strong_count(&self.ref_count)
    }
}

/// `struct d3d11va_pic_context`
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VaPicContext {
    pub vctx: Arc<D3d11VideoContext>,
    pub picsys: PictureSysD3d11,
    pub va_surface: VaSurface,
}

impl D3d11VaPicContext {
    /// Equivalent to `CreatePicContext` + attaching `va_surface` in `NewSurfacePicContext`.
    pub fn create(
        resource: Option<ResourceId>,
        slice: u32,
        render_src: [Option<ShaderResourceViewId>; DXGI_MAX_SHADER_VIEW],
        vctx: Arc<D3d11VideoContext>,
        va_surface: VaSurface,
    ) -> Self {
        let mut picsys = PictureSysD3d11 {
            resource: [None; DXGI_MAX_SHADER_VIEW],
            slice_index: slice,
            render_src,
            has_shared_handle: false,
            own_handle: false,
        };
        for i in 0..DXGI_MAX_SHADER_VIEW {
            picsys.resource[i] = resource;
        }
        Self {
            vctx,
            picsys,
            va_surface,
        }
    }

    /// Equivalent to `d3d11va_pic_context_copy`.
    pub fn copy_context(&self) -> Self {
        Self {
            vctx: Arc::clone(&self.vctx),
            picsys: self.picsys.clone(),
            va_surface: self.va_surface.add_ref(),
        }
    }
}

/// `struct AVD3D11VAContext`
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvD3d11VaContext {
    pub decoder: Option<VideoDecoderId>,
    pub video_context: Option<VideoContextHandle>,
    pub cfg: Option<D3d11VideoDecoderConfig>,
    pub surface_count: usize,
    pub surface: Vec<OutputViewId>,
    pub workaround: i32,
    pub context_mutex_present: bool,
}

/// `AVCodecContext` subset relevant to `d3d11va.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvCodecContext {
    pub codec_id: i32,
    pub width: u32,
    pub height: u32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub hwaccel_context: Option<AvD3d11VaContext>,
}

/// Output picture handle returned by `Get` (`picture_t` + `AVFrame::data[3]`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AcquiredSurfacePicture {
    pub pic_context: D3d11VaPicContext,
    pub output_view: OutputViewId,
}

/// `struct vlc_va_cfg` passed into `Open`.
#[derive(Debug, Clone)]
pub struct VaOpenConfig {
    pub hwfmt: u32,
    pub desc: AvPixFmtDescriptor,
    pub fmt_in: EsFormat,
    pub video_fmt_out: VideoFormat,
}

/// Output of opening the D3D11VA module (`Open`).
#[derive(Debug)]
pub struct D3d11VaOpenOutput {
    pub sys: D3d11VaSys,
    pub video_fmt_out: VideoFormat,
    pub vctx_out: Arc<D3d11VideoContext>,
}

/// `input_list_t` returned by `DxGetInputList`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputList {
    pub profiles: Vec<DxGuid>,
}

/// Output view entry stored per allocated surface slice.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AllocatedOutputView {
    pub view_id: OutputViewId,
    pub resource_id: ResourceId,
    pub desc: D3d11VideoDecoderOutputViewDesc,
}

/// Backend abstraction representing the underlying Direct3D11 / DXGI / VA-pool services
/// so all `d3d11va.c` logic runs in 100% safe, deterministic Rust.
pub trait D3d11VaBackend {
    fn device_info(&self) -> &D3d11DeviceInfo;

    fn set_multithread_protected(&mut self, enabled: bool) -> VlcResult<()>;

    fn lock_device(&mut self) -> VlcResult<()>;
    fn unlock_device(&mut self);

    fn query_video_context(&mut self) -> VlcResult<VideoContextHandle>;
    fn release_video_context(&mut self, ctx: VideoContextHandle);

    fn query_video_device(&mut self) -> VlcResult<VideoDeviceHandle>;
    fn release_video_device(&mut self, dev: VideoDeviceHandle);

    fn get_video_decoder_profile_count(&self, dev: VideoDeviceHandle) -> u32;
    fn get_video_decoder_profile(&self, dev: VideoDeviceHandle, index: u32) -> VlcResult<DxGuid>;

    fn can_use_decoder(
        &self,
        vendor_id: u32,
        device_id: u32,
        guid: &DxGuid,
        driver_build: i32,
    ) -> bool;

    fn find_d3d11_format(
        &self,
        rgb_yuv: i32,
        bits_per_channel: u8,
        width_denominator: u8,
        height_denominator: u8,
        alpha_bits: i32,
        chroma_location: i32,
        support_flags: u32,
    ) -> Option<D3dFormat>;

    fn render_format(
        &self,
        opaque: DxgiFormat,
        alpha: DxgiFormat,
        gpu_based: bool,
    ) -> Option<D3dFormat>;

    fn check_video_decoder_format(
        &self,
        dev: VideoDeviceHandle,
        guid: &DxGuid,
        format: DxgiFormat,
    ) -> VlcResult<bool>;

    fn device_supports_format(&self, format: DxgiFormat, support_flags: u32) -> bool;

    fn get_video_decoder_config_count(
        &self,
        dev: VideoDeviceHandle,
        desc: &D3d11VideoDecoderDesc,
    ) -> VlcResult<u32>;

    fn get_video_decoder_config(
        &self,
        dev: VideoDeviceHandle,
        desc: &D3d11VideoDecoderDesc,
        index: u32,
    ) -> VlcResult<D3d11VideoDecoderConfig>;

    fn create_texture_2d(&mut self, desc: &D3d11Texture2DDesc) -> VlcResult<ResourceId>;
    fn release_texture_2d(&mut self, resource: ResourceId);

    fn create_video_decoder_output_view(
        &mut self,
        dev: VideoDeviceHandle,
        resource: ResourceId,
        desc: &D3d11VideoDecoderOutputViewDesc,
    ) -> VlcResult<OutputViewId>;

    fn release_video_decoder_output_view(&mut self, view: OutputViewId);

    fn allocate_resource_view(
        &mut self,
        format: &D3dFormat,
        resource: ResourceId,
        slice_index: u32,
    ) -> [Option<ShaderResourceViewId>; DXGI_MAX_SHADER_VIEW];

    fn release_shader_resource_view(&mut self, srv: ShaderResourceViewId);

    fn create_video_decoder(
        &mut self,
        dev: VideoDeviceHandle,
        desc: &D3d11VideoDecoderDesc,
        cfg: &D3d11VideoDecoderConfig,
    ) -> VlcResult<VideoDecoderId>;

    fn release_video_decoder(&mut self, decoder: VideoDecoderId);

    fn create_video_context(
        &mut self,
        format: DxgiFormat,
        secondary: DxgiFormat,
    ) -> VlcResult<Arc<D3d11VideoContext>>;

    fn setup_decoder_mode(
        &self,
        input_list: &InputList,
        avctx: &AvCodecContext,
        desc: &AvPixFmtDescriptor,
        fmt_in: &EsFormat,
        flag_xbox: bool,
        fmt_out: &mut VideoFormat,
    ) -> VlcResult<(DirectxVaMode, usize)>;
}

/// Core D3D11VA decoder state (`vlc_va_sys_t`).
#[derive(Debug)]
pub struct D3d11VaSys {
    pub d3d_dev: D3d11DeviceInfo,
    pub vctx: Option<Arc<D3d11VideoContext>>,
    pub render_fmt: Option<D3dFormat>,
    pub cfg: Option<D3d11VideoDecoderConfig>,
    pub selected_decoder: Option<DirectxVaMode>,
    pub d3ddec: Option<VideoDeviceHandle>,
    pub hw: AvD3d11VaContext,
    pub hw_surface: Vec<AllocatedOutputView>,
    pub render_src: Vec<Option<ShaderResourceViewId>>,
    pub free_surface_indices: Vec<usize>,
    pub diagnostics: Vec<String>,
}

impl D3d11VaSys {
    fn new(d3d_dev: D3d11DeviceInfo) -> Self {
        Self {
            d3d_dev,
            vctx: None,
            render_fmt: None,
            cfg: None,
            selected_decoder: None,
            d3ddec: None,
            hw: AvD3d11VaContext::default(),
            hw_surface: Vec::new(),
            render_src: Vec::new(),
            free_surface_indices: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}

/// Scores a `D3D11_VIDEO_DECODER_CONFIG` according to the exact heuristic in `DxCreateDecoderSurfaces`:
/// - `ConfigBitstreamRaw == 1` -> base score `1`
/// - `codec_id == AV_CODEC_ID_H264 && ConfigBitstreamRaw == 2` -> base score `2`
/// - any other `ConfigBitstreamRaw` -> `None` (unsupported)
/// - `+16` if `guidConfigBitstreamEncryption == DXVA_NoEncrypt`
pub fn score_decoder_config(codec_id: i32, cfg: &D3d11VideoDecoderConfig) -> Option<i32> {
    let mut score = if cfg.config_bitstream_raw == 1 {
        1
    } else if codec_id == AV_CODEC_ID_H264 && cfg.config_bitstream_raw == 2 {
        2
    } else {
        return None;
    };

    if cfg.guid_config_bitstream_encryption == DXVA_NO_ENCRYPT {
        score += 16;
    }

    Some(score)
}

/// Selects the highest-scoring decoder configuration from `configs`.
pub fn select_best_decoder_config(
    codec_id: i32,
    configs: &[D3d11VideoDecoderConfig],
) -> VlcResult<(D3d11VideoDecoderConfig, i32)> {
    let mut best_cfg: Option<D3d11VideoDecoderConfig> = None;
    let mut best_score = 0;

    for cfg in configs {
        if let Some(score) = score_decoder_config(codec_id, cfg) {
            if best_score < score {
                best_score = score;
                best_cfg = Some(*cfg);
            }
        }
    }

    match best_cfg {
        Some(cfg) if best_score > 0 => Ok((cfg, best_score)),
        _ => Err(VlcError::Generic(
            "Failed to find a supported decoder configuration".to_string(),
        )),
    }
}

/// `SetupAVCodecContext`: populates `avctx->hwaccel_context` from `D3d11VaSys`.
pub fn setup_av_codec_context(sys: &mut D3d11VaSys, avctx: &mut AvCodecContext) {
    sys.hw.cfg = sys.cfg;
    sys.hw.surface = sys.hw_surface.iter().map(|v| v.view_id).collect();
    sys.hw.context_mutex_present = sys.d3d_dev.has_context_mutex;
    sys.hw.workaround = sys
        .selected_decoder
        .as_ref()
        .map_or(0, |decoder| decoder.workaround);
    avctx.hwaccel_context = Some(sys.hw.clone());
}

/// `D3dCreateDevice`: queries `ID3D11VideoContext` and `ID3D11VideoDevice`.
pub fn d3d_create_device<B: D3d11VaBackend>(
    sys: &mut D3d11VaSys,
    backend: &mut B,
) -> VlcResult<()> {
    let video_ctx = backend.query_video_context()?;
    sys.hw.video_context = Some(video_ctx);

    match backend.query_video_device() {
        Ok(video_dev) => {
            sys.d3ddec = Some(video_dev);
            Ok(())
        }
        Err(err) => {
            if let Some(ctx) = sys.hw.video_context.take() {
                backend.release_video_context(ctx);
            }
            Err(err)
        }
    }
}

/// `DxGetInputList`: enumerates all video decoder profile GUIDs from `ID3D11VideoDevice`.
pub fn dx_get_input_list<B: D3d11VaBackend>(
    sys: &D3d11VaSys,
    backend: &B,
) -> VlcResult<InputList> {
    let d3ddec = sys
        .d3ddec
        .ok_or_else(|| VlcError::Generic("ID3D11VideoDevice not initialized".to_string()))?;

    let input_count = backend.get_video_decoder_profile_count(d3ddec);
    let mut profiles = Vec::with_capacity(input_count as usize);

    for i in 0..input_count {
        let guid = backend.get_video_decoder_profile(d3ddec, i)?;
        profiles.push(guid);
    }

    Ok(InputList { profiles })
}

/// `DxSetupOutput`: checks GPU blocklists, builds the candidate output format fallback list,
/// verifies decoder format support + shader-load / video-processor support + config count > 0,
/// and assigns `sys.render_fmt`.
pub fn dx_setup_output<B: D3d11VaBackend>(
    sys: &mut D3d11VaSys,
    backend: &B,
    mode: &DirectxVaMode,
    fmt: &VideoFormat,
) -> VlcResult<()> {
    let d3ddec = sys
        .d3ddec
        .ok_or_else(|| VlcError::Generic("ID3D11VideoDevice not initialized".to_string()))?;

    if !backend.can_use_decoder(
        sys.d3d_dev.adapter_desc.vendor_id,
        sys.d3d_dev.adapter_desc.device_id,
        &mode.guid,
        sys.d3d_dev.wddm.build,
    ) {
        sys.diagnostics
            .push(format!("GPU blocklisted for {} codec", mode.name));
        return Err(VlcError::Unsupported(format!(
            "GPU blocklisted for {} codec",
            mode.name
        )));
    }

    let support_flags = D3D11_FORMAT_SUPPORT_DECODER_OUTPUT;
    let rgb_yuv = DXGI_RGB_FORMAT | DXGI_YUV_FORMAT;
    let bit_depth = u8::try_from(mode.bit_depth.clamp(0, u8::MAX as i32)).unwrap_or(0);

    // 1. Enough sub-sampling + bit depth, with any alpha (-1)
    let mut decoder_format = backend.find_d3d11_format(
        rgb_yuv,
        bit_depth,
        mode.log2_chroma_h.saturating_add(1),
        mode.log2_chroma_w.saturating_add(1),
        -1,
        DXGI_CHROMA_GPU,
        support_flags,
    );
    // 2. Other chroma sub-sampling
    if decoder_format.is_none() {
        decoder_format = backend.find_d3d11_format(
            rgb_yuv,
            bit_depth,
            0,
            0,
            0,
            DXGI_CHROMA_GPU,
            support_flags,
        );
    }
    // 3. 10 bits fallback when source bit_depth > 10
    if decoder_format.is_none() && mode.bit_depth > 10 {
        decoder_format =
            backend.find_d3d11_format(rgb_yuv, 10, 0, 0, 0, DXGI_CHROMA_GPU, support_flags);
    }
    // 4. Any bit depth fallback
    if decoder_format.is_none() {
        decoder_format =
            backend.find_d3d11_format(rgb_yuv, 0, 0, 0, 0, DXGI_CHROMA_GPU, support_flags);
    }

    let mut candidates: Vec<D3dFormat> = Vec::with_capacity(3);
    if let Some(ref fmt_choice) = decoder_format {
        sys.diagnostics
            .push(format!("favor decoder format {}", fmt_choice.name));
        candidates.push(fmt_choice.clone());
    }

    let is_nv12 = decoder_format
        .as_ref()
        .is_some_and(|f| f.format_texture == DxgiFormat::Nv12);
    if !is_nv12 {
        if let Some(nv12) = backend.render_format(DxgiFormat::Nv12, DxgiFormat::Unknown, true) {
            candidates.push(nv12);
        }
    }

    if let Some(opaque_420) =
        backend.render_format(DxgiFormat::Opaque420, DxgiFormat::Unknown, true)
    {
        candidates.push(opaque_420);
    }

    for candidate in candidates {
        let supported = backend
            .check_video_decoder_format(d3ddec, &mode.guid, candidate.format_texture)
            .unwrap_or(false);
        if !supported {
            sys.diagnostics.push(format!(
                "Can't get a decoder output format {} for decoder {}.",
                candidate.format_texture.as_str(),
                mode.name
            ));
            continue;
        }

        if !backend.device_supports_format(candidate.format_texture, D3D11_FORMAT_SUPPORT_SHADER_LOAD)
            && !backend.device_supports_format(
                candidate.format_texture,
                D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_INPUT,
            )
        {
            sys.diagnostics.push(format!(
                "Format {} needs a processor but is not available",
                candidate.format_texture.as_str()
            ));
            continue;
        }

        let decoder_desc = D3d11VideoDecoderDesc {
            guid: mode.guid,
            sample_width: fmt.width,
            sample_height: fmt.height,
            output_format: candidate.format_texture,
        };

        let Ok(cfg_count) = backend.get_video_decoder_config_count(d3ddec, &decoder_desc) else {
            continue;
        };
        if cfg_count == 0 {
            sys.diagnostics.push(format!(
                "No decoder configuration possible for {} {}x{}",
                decoder_desc.output_format.as_str(),
                decoder_desc.sample_width,
                decoder_desc.sample_height
            ));
            continue;
        }

        sys.diagnostics.push(format!(
            "Using output format {} for decoder {}",
            candidate.format_texture.as_str(),
            mode.name
        ));
        sys.render_fmt = Some(candidate);
        return Ok(());
    }

    Err(VlcError::Unsupported(
        "Output format from picture source not supported.".to_string(),
    ))
}

/// `DxCreateDecoderSurfaces`: allocates Texture2D array, output views, SRVs,
/// selects the best decoder configuration, and creates the `ID3D11VideoDecoder`.
pub fn dx_create_decoder_surfaces<B: D3d11VaBackend>(
    sys: &mut D3d11VaSys,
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

    let d3ddec = sys
        .d3ddec
        .ok_or_else(|| VlcError::Generic("ID3D11VideoDevice not initialized".to_string()))?;
    let selected_decoder = sys
        .selected_decoder
        .clone()
        .ok_or_else(|| VlcError::Generic("No decoder mode selected".to_string()))?;
    let render_fmt = sys
        .render_fmt
        .clone()
        .ok_or_else(|| VlcError::Generic("No output render format selected".to_string()))?;

    backend.lock_device()?;
    let res = dx_create_decoder_surfaces_locked(
        sys,
        backend,
        d3ddec,
        &selected_decoder,
        &render_fmt,
        codec_id,
        fmt,
        surface_count,
    );
    backend.unlock_device();
    res
}

#[allow(clippy::too_many_arguments)]
fn dx_create_decoder_surfaces_locked<B: D3d11VaBackend>(
    sys: &mut D3d11VaSys,
    backend: &mut B,
    d3ddec: VideoDeviceHandle,
    selected_decoder: &DirectxVaMode,
    render_fmt: &D3dFormat,
    codec_id: i32,
    fmt: &VideoFormat,
    surface_count: usize,
) -> VlcResult<()> {
    let _ = backend.set_multithread_protected(true);
    sys.d3d_dev.multithread_protected = true;

    // On the Xbox 1/S, any decoding of H264 with one dimension over 2304
    // crashes totally the device.
    if codec_id == AV_CODEC_ID_H264
        && (fmt.width > XBOX_H264_MAX_DIMENSION || fmt.height > XBOX_H264_MAX_DIMENSION)
        && sys.d3d_dev.xbox_hardware
    {
        return Err(VlcError::Unsupported(format!(
            "{}x{} resolution not supported by Xbox hardware",
            fmt.width, fmt.height
        )));
    }

    let mut tex_desc = D3d11Texture2DDesc {
        width: fmt.width,
        height: fmt.height,
        mip_levels: 1,
        array_size: surface_count as u32,
        format: render_fmt.format_texture,
        sample_count: 1,
        usage: D3D11_USAGE_DEFAULT,
        bind_flags: D3D11_BIND_DECODER,
        cpu_access_flags: 0,
        misc_flags: 0,
    };

    if backend.device_supports_format(tex_desc.format, D3D11_FORMAT_SUPPORT_SHADER_LOAD) {
        tex_desc.bind_flags |= D3D11_BIND_SHADER_RESOURCE;
    }

    let p_texture = backend.create_texture_2d(&tex_desc)?;

    sys.hw_surface.clear();
    sys.render_src = vec![None; surface_count * DXGI_MAX_SHADER_VIEW];

    for surface_idx in 0..surface_count {
        let view_desc = D3d11VideoDecoderOutputViewDesc {
            decode_profile: selected_decoder.guid,
            view_dimension: D3D11_VDOV_DIMENSION_TEXTURE2D,
            array_slice: surface_idx as u32,
        };

        let view_id = match backend.create_video_decoder_output_view(d3ddec, p_texture, &view_desc)
        {
            Ok(id) => id,
            Err(err) => {
                backend.release_texture_2d(p_texture);
                return Err(err);
            }
        };

        sys.hw_surface.push(AllocatedOutputView {
            view_id,
            resource_id: p_texture,
            desc: view_desc,
        });

        if (tex_desc.bind_flags & D3D11_BIND_SHADER_RESOURCE) != 0 {
            let srvs = backend.allocate_resource_view(render_fmt, p_texture, surface_idx as u32);
            let base = surface_idx * DXGI_MAX_SHADER_VIEW;
            sys.render_src[base..base + DXGI_MAX_SHADER_VIEW].copy_from_slice(&srvs);
        }
    }

    // Texture array ref is held by the output views now.
    backend.release_texture_2d(p_texture);

    let decoder_desc = D3d11VideoDecoderDesc {
        guid: selected_decoder.guid,
        sample_width: fmt.width,
        sample_height: fmt.height,
        output_format: render_fmt.format_texture,
    };

    let cfg_count = backend.get_video_decoder_config_count(d3ddec, &decoder_desc)?;
    let mut cfg_list = Vec::with_capacity(cfg_count as usize);
    for i in 0..cfg_count {
        cfg_list.push(backend.get_video_decoder_config(d3ddec, &decoder_desc, i)?);
    }

    let (best_cfg, _best_score) = select_best_decoder_config(codec_id, &cfg_list)?;
    sys.cfg = Some(best_cfg);

    let decoder = backend.create_video_decoder(d3ddec, &decoder_desc, &best_cfg)?;
    sys.hw.decoder = Some(decoder);
    sys.hw.surface_count = surface_count;
    sys.free_surface_indices = (0..surface_count).rev().collect();

    Ok(())
}

/// `DxDestroySurfaces`: releases all D3D11 decoder, output view, SRV, device, and video context handles.
pub fn dx_destroy_surfaces<B: D3d11VaBackend>(sys: &mut D3d11VaSys, backend: &mut B) {
    if let Some(decoder) = sys.hw.decoder.take() {
        backend.release_video_decoder(decoder);
    }

    for srv in sys.render_src.drain(..).flatten() {
        backend.release_shader_resource_view(srv);
    }

    for view in sys.hw_surface.drain(..) {
        backend.release_video_decoder_output_view(view.view_id);
    }

    if let Some(d3ddec) = sys.d3ddec.take() {
        backend.release_video_device(d3ddec);
    }

    if let Some(video_ctx) = sys.hw.video_context.take() {
        backend.release_video_context(video_ctx);
    }

    sys.hw.surface.clear();
    sys.hw.surface_count = 0;
    sys.free_surface_indices.clear();
}

/// `Open`: initializes the D3D11VA hardware accelerator and returns `D3d11VaOpenOutput`.
pub fn open<B: D3d11VaBackend>(
    backend: &mut B,
    avctx: &mut AvCodecContext,
    cfg: &VaOpenConfig,
) -> VlcResult<D3d11VaOpenOutput> {
    avctx.hwaccel_context = None;

    if cfg.hwfmt != AV_PIX_FMT_D3D11VA_VLD {
        return Err(VlcError::Unsupported(format!(
            "Unsupported hwfmt 0x{:08x}",
            cfg.hwfmt
        )));
    }

    let dev_info = backend.device_info().clone();
    if (dev_info.creation_flags & D3D11_CREATE_DEVICE_VIDEO_SUPPORT) == 0 {
        return Err(VlcError::Unsupported(
            "Missing D3D11_CREATE_DEVICE_VIDEO_SUPPORT".to_string(),
        ));
    }

    let mut sys = D3d11VaSys::new(dev_info);
    if !sys.d3d_dev.has_context_mutex {
        sys.diagnostics
            .push("No mutex found to lock the decoder".to_string());
    }

    if let Err(err) = d3d_create_device(&mut sys, backend) {
        dx_destroy_surfaces(&mut sys, backend);
        return Err(err);
    }

    let input_list = match dx_get_input_list(&sys, backend) {
        Ok(list) => list,
        Err(err) => {
            dx_destroy_surfaces(&mut sys, backend);
            return Err(err);
        }
    };

    let mut final_fmt = cfg.video_fmt_out;
    let (selected_mode, surface_count) = match backend.setup_decoder_mode(
        &input_list,
        avctx,
        &cfg.desc,
        &cfg.fmt_in,
        sys.d3d_dev.xbox_hardware,
        &mut final_fmt,
    ) {
        Ok(res) => res,
        Err(err) => {
            dx_destroy_surfaces(&mut sys, backend);
            return Err(err);
        }
    };

    if let Err(err) = dx_setup_output(&mut sys, backend, &selected_mode, &final_fmt) {
        dx_destroy_surfaces(&mut sys, backend);
        return Err(err);
    }

    sys.selected_decoder = Some(selected_mode);
    if let Some(ref render_fmt) = sys.render_fmt {
        final_fmt.chroma = render_fmt.fourcc;
    }

    if let Err(err) = dx_create_decoder_surfaces(
        &mut sys,
        backend,
        avctx.codec_id,
        &final_fmt,
        surface_count,
    ) {
        dx_destroy_surfaces(&mut sys, backend);
        return Err(err);
    }

    setup_av_codec_context(&mut sys, avctx);

    let (format_texture, alpha_texture) = sys
        .render_fmt
        .as_ref()
        .map_or((DxgiFormat::Unknown, DxgiFormat::Unknown), |rf| {
            (rf.format_texture, rf.alpha_texture)
        });

    let vctx = match backend.create_video_context(format_texture, alpha_texture) {
        Ok(ctx) => ctx,
        Err(err) => {
            close(&mut sys, backend, Some(avctx));
            return Err(err);
        }
    };

    sys.vctx = Some(Arc::clone(&vctx));
    sys.diagnostics.push(format!(
        "Using D3D11VA ({}, vendor {:x}({}), device {:x}, revision {:x})",
        sys.d3d_dev.adapter_desc.description,
        sys.d3d_dev.adapter_desc.vendor_id,
        dxgi_vendor_str(sys.d3d_dev.adapter_desc.vendor_id),
        sys.d3d_dev.adapter_desc.device_id,
        sys.d3d_dev.adapter_desc.revision,
    ));

    Ok(D3d11VaOpenOutput {
        sys,
        video_fmt_out: final_fmt,
        vctx_out: vctx,
    })
}

/// `NewSurfacePicContext`: creates a `D3d11VaPicContext` bound to the surface's output view and SRVs.
pub fn new_surface_pic_context(
    sys: &D3d11VaSys,
    va_surface: VaSurface,
) -> VlcResult<D3d11VaPicContext> {
    let idx = va_surface.index();
    let surface = sys
        .hw_surface
        .get(idx)
        .ok_or_else(|| VlcError::NotFound(format!("surface index {idx} out of bounds")))?;
    let vctx = sys
        .vctx
        .as_ref()
        .ok_or_else(|| VlcError::Generic("D3D11 video context is not initialized".to_string()))?;

    let slice = surface.desc.array_slice as usize;
    let base = slice * DXGI_MAX_SHADER_VIEW;
    let mut resource_view = [None; DXGI_MAX_SHADER_VIEW];
    if base + DXGI_MAX_SHADER_VIEW <= sys.render_src.len() {
        resource_view.copy_from_slice(&sys.render_src[base..base + DXGI_MAX_SHADER_VIEW]);
    }

    Ok(D3d11VaPicContext::create(
        Some(surface.resource_id),
        surface.desc.array_slice,
        resource_view,
        Arc::clone(vctx),
        va_surface,
    ))
}

/// `Get`: acquires an available VA surface from the pool and builds its picture context.
pub fn get_surface(sys: &mut D3d11VaSys) -> VlcResult<AcquiredSurfacePicture> {
    let surface_idx = sys
        .free_surface_indices
        .pop()
        .ok_or_else(|| VlcError::NotFound("no free D3D11VA surface in pool".to_string()))?;

    let va_surface = VaSurface::new(surface_idx);
    let pic_context = match new_surface_pic_context(sys, va_surface) {
        Ok(ctx) => ctx,
        Err(err) => {
            sys.free_surface_indices.push(surface_idx);
            return Err(err);
        }
    };

    let output_view = sys.hw_surface[surface_idx].view_id;
    Ok(AcquiredSurfacePicture {
        pic_context,
        output_view,
    })
}

/// Returns a surface index back into the VA pool when all references are dropped.
pub fn release_surface(sys: &mut D3d11VaSys, pic_context: D3d11VaPicContext) {
    let idx = pic_context.va_surface.index();
    let is_last = pic_context.va_surface.strong_count() == 1;
    drop(pic_context);
    if is_last && idx < sys.hw_surface.len() && !sys.free_surface_indices.contains(&idx) {
        sys.free_surface_indices.push(idx);
    }
}

/// `Close`: tears down video context, surfaces/pool, and clears `avctx.hwaccel_context`.
pub fn close<B: D3d11VaBackend>(
    sys: &mut D3d11VaSys,
    backend: &mut B,
    avctx: Option<&mut AvCodecContext>,
) {
    sys.vctx = None;
    dx_destroy_surfaces(sys, backend);
    if let Some(ctx) = avctx {
        ctx.hwaccel_context = None;
    }
}

/// Helper tracker that can be used to verify surface uniqueness and cleanup invariants.
pub fn validate_unique_output_views(sys: &D3d11VaSys) -> bool {
    let mut seen = HashSet::with_capacity(sys.hw_surface.len());
    sys.hw_surface.iter().all(|v| seen.insert(v.view_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockD3d11Backend {
        device: D3d11DeviceInfo,
        profiles: Vec<DxGuid>,
        supported_formats: Vec<DxgiFormat>,
        configs: Vec<D3d11VideoDecoderConfig>,
        blocklisted: bool,
        shader_load_supported: bool,
        next_handle: u64,
        live_resources: HashSet<u64>,
        live_views: HashSet<u64>,
        live_srvs: HashSet<u64>,
        live_decoders: HashSet<u64>,
        live_video_ctxs: HashSet<u64>,
        live_video_devs: HashSet<u64>,
    }

    impl MockD3d11Backend {
        fn new() -> Self {
            Self {
                device: D3d11DeviceInfo {
                    creation_flags: D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                    has_context_mutex: true,
                    wddm: WddmVersion {
                        wddm: 2,
                        d3d_features: 1,
                        revision: 0,
                        build: 19041,
                    },
                    adapter_desc: DxgiAdapterDesc {
                        description: "Mock D3D11 Adapter".to_string(),
                        vendor_id: GPU_MANUFACTURER_NVIDIA,
                        device_id: 0x2204,
                        sub_sys_id: 0,
                        revision: 0xA1,
                    },
                    xbox_hardware: false,
                    multithread_protected: false,
                },
                profiles: vec![DxGuid::new(1, 2, 3, [4; 8])],
                supported_formats: vec![DxgiFormat::Nv12, DxgiFormat::Opaque420],
                configs: vec![
                    D3d11VideoDecoderConfig {
                        config_bitstream_raw: 1,
                        ..Default::default()
                    },
                    D3d11VideoDecoderConfig {
                        guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
                        config_bitstream_raw: 2,
                        ..Default::default()
                    },
                ],
                blocklisted: false,
                shader_load_supported: true,
                next_handle: 100,
                live_resources: HashSet::new(),
                live_views: HashSet::new(),
                live_srvs: HashSet::new(),
                live_decoders: HashSet::new(),
                live_video_ctxs: HashSet::new(),
                live_video_devs: HashSet::new(),
            }
        }

        fn alloc_id(&mut self) -> u64 {
            self.next_handle += 1;
            self.next_handle
        }
    }

    impl D3d11VaBackend for MockD3d11Backend {
        fn device_info(&self) -> &D3d11DeviceInfo {
            &self.device
        }

        fn set_multithread_protected(&mut self, enabled: bool) -> VlcResult<()> {
            self.device.multithread_protected = enabled;
            Ok(())
        }

        fn lock_device(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn unlock_device(&mut self) {}

        fn query_video_context(&mut self) -> VlcResult<VideoContextHandle> {
            let id = self.alloc_id();
            self.live_video_ctxs.insert(id);
            Ok(id)
        }

        fn release_video_context(&mut self, ctx: VideoContextHandle) {
            self.live_video_ctxs.remove(&ctx);
        }

        fn query_video_device(&mut self) -> VlcResult<VideoDeviceHandle> {
            let id = self.alloc_id();
            self.live_video_devs.insert(id);
            Ok(id)
        }

        fn release_video_device(&mut self, dev: VideoDeviceHandle) {
            self.live_video_devs.remove(&dev);
        }

        fn get_video_decoder_profile_count(&self, _dev: VideoDeviceHandle) -> u32 {
            self.profiles.len() as u32
        }

        fn get_video_decoder_profile(&self, _dev: VideoDeviceHandle, index: u32) -> VlcResult<DxGuid> {
            self.profiles
                .get(index as usize)
                .copied()
                .ok_or_else(|| VlcError::NotFound("profile index out of range".to_string()))
        }

        fn can_use_decoder(
            &self,
            _vendor_id: u32,
            _device_id: u32,
            _guid: &DxGuid,
            _driver_build: i32,
        ) -> bool {
            !self.blocklisted
        }

        fn find_d3d11_format(
            &self,
            _rgb_yuv: i32,
            bits_per_channel: u8,
            _width_denominator: u8,
            _height_denominator: u8,
            _alpha_bits: i32,
            _chroma_location: i32,
            _support_flags: u32,
        ) -> Option<D3dFormat> {
            if bits_per_channel == 10 {
                return Some(D3dFormat {
                    name: "P010",
                    format_texture: DxgiFormat::P010,
                    fourcc: VlcFourcc::from_bytes(*b"DX10"),
                    bits_per_channel: 10,
                    ..Default::default()
                });
            }
            Some(D3dFormat {
                name: "NV12",
                format_texture: DxgiFormat::Nv12,
                fourcc: VlcFourcc::from_bytes(*b"DX11"),
                bits_per_channel: 8,
                ..Default::default()
            })
        }

        fn render_format(
            &self,
            opaque: DxgiFormat,
            alpha: DxgiFormat,
            _gpu_based: bool,
        ) -> Option<D3dFormat> {
            match opaque {
                DxgiFormat::Nv12 => Some(D3dFormat {
                    name: "NV12",
                    format_texture: DxgiFormat::Nv12,
                    alpha_texture: alpha,
                    fourcc: VlcFourcc::from_bytes(*b"DX11"),
                    ..Default::default()
                }),
                DxgiFormat::Opaque420 => Some(D3dFormat {
                    name: "420_OPAQUE",
                    format_texture: DxgiFormat::Opaque420,
                    alpha_texture: alpha,
                    fourcc: VlcFourcc::from_bytes(*b"DX11"),
                    ..Default::default()
                }),
                _ => None,
            }
        }

        fn check_video_decoder_format(
            &self,
            _dev: VideoDeviceHandle,
            _guid: &DxGuid,
            format: DxgiFormat,
        ) -> VlcResult<bool> {
            Ok(self.supported_formats.contains(&format))
        }

        fn device_supports_format(&self, format: DxgiFormat, support_flags: u32) -> bool {
            if !self.supported_formats.contains(&format) {
                return false;
            }
            if support_flags == D3D11_FORMAT_SUPPORT_SHADER_LOAD {
                self.shader_load_supported
            } else {
                true
            }
        }

        fn get_video_decoder_config_count(
            &self,
            _dev: VideoDeviceHandle,
            _desc: &D3d11VideoDecoderDesc,
        ) -> VlcResult<u32> {
            Ok(self.configs.len() as u32)
        }

        fn get_video_decoder_config(
            &self,
            _dev: VideoDeviceHandle,
            _desc: &D3d11VideoDecoderDesc,
            index: u32,
        ) -> VlcResult<D3d11VideoDecoderConfig> {
            self.configs
                .get(index as usize)
                .copied()
                .ok_or_else(|| VlcError::NotFound("config index out of range".to_string()))
        }

        fn create_texture_2d(&mut self, _desc: &D3d11Texture2DDesc) -> VlcResult<ResourceId> {
            let id = self.alloc_id();
            self.live_resources.insert(id);
            Ok(id)
        }

        fn release_texture_2d(&mut self, resource: ResourceId) {
            self.live_resources.remove(&resource);
        }

        fn create_video_decoder_output_view(
            &mut self,
            _dev: VideoDeviceHandle,
            _resource: ResourceId,
            _desc: &D3d11VideoDecoderOutputViewDesc,
        ) -> VlcResult<OutputViewId> {
            let id = self.alloc_id();
            self.live_views.insert(id);
            Ok(id)
        }

        fn release_video_decoder_output_view(&mut self, view: OutputViewId) {
            self.live_views.remove(&view);
        }

        fn allocate_resource_view(
            &mut self,
            _format: &D3dFormat,
            _resource: ResourceId,
            _slice_index: u32,
        ) -> [Option<ShaderResourceViewId>; DXGI_MAX_SHADER_VIEW] {
            let y = self.alloc_id();
            let uv = self.alloc_id();
            self.live_srvs.insert(y);
            self.live_srvs.insert(uv);
            [Some(y), Some(uv), None, None]
        }

        fn release_shader_resource_view(&mut self, srv: ShaderResourceViewId) {
            self.live_srvs.remove(&srv);
        }

        fn create_video_decoder(
            &mut self,
            _dev: VideoDeviceHandle,
            _desc: &D3d11VideoDecoderDesc,
            _cfg: &D3d11VideoDecoderConfig,
        ) -> VlcResult<VideoDecoderId> {
            let id = self.alloc_id();
            self.live_decoders.insert(id);
            Ok(id)
        }

        fn release_video_decoder(&mut self, decoder: VideoDecoderId) {
            self.live_decoders.remove(&decoder);
        }

        fn create_video_context(
            &mut self,
            format: DxgiFormat,
            secondary: DxgiFormat,
        ) -> VlcResult<Arc<D3d11VideoContext>> {
            Ok(Arc::new(D3d11VideoContext {
                id: self.alloc_id(),
                format,
                secondary,
            }))
        }

        fn setup_decoder_mode(
            &self,
            input_list: &InputList,
            avctx: &AvCodecContext,
            _desc: &AvPixFmtDescriptor,
            _fmt_in: &EsFormat,
            _flag_xbox: bool,
            _fmt_out: &mut VideoFormat,
        ) -> VlcResult<(DirectxVaMode, usize)> {
            let guid = *input_list
                .profiles
                .first()
                .ok_or_else(|| VlcError::NotFound("no decoder profile".to_string()))?;
            Ok((
                DirectxVaMode {
                    name: "H.264 variable-length decoder, no film grain technology",
                    guid,
                    bit_depth: 8,
                    nb_components: 3,
                    log2_chroma_w: 1,
                    log2_chroma_h: 1,
                    codec: avctx.codec_id,
                    workaround: 0,
                },
                4,
            ))
        }
    }

    #[test]
    fn test_decoder_config_scoring_prefers_h264_raw2_and_no_encrypt() {
        let raw1_enc = D3d11VideoDecoderConfig {
            config_bitstream_raw: 1,
            ..Default::default()
        };
        let raw2_noenc = D3d11VideoDecoderConfig {
            guid_config_bitstream_encryption: DXVA_NO_ENCRYPT,
            config_bitstream_raw: 2,
            ..Default::default()
        };
        let raw3_invalid = D3d11VideoDecoderConfig {
            config_bitstream_raw: 3,
            ..Default::default()
        };

        assert_eq!(score_decoder_config(AV_CODEC_ID_H264, &raw1_enc), Some(1));
        assert_eq!(score_decoder_config(AV_CODEC_ID_H264, &raw2_noenc), Some(18));
        assert_eq!(score_decoder_config(999, &raw2_noenc), None);
        assert_eq!(score_decoder_config(AV_CODEC_ID_H264, &raw3_invalid), None);

        let (best, score) =
            select_best_decoder_config(AV_CODEC_ID_H264, &[raw1_enc, raw2_noenc, raw3_invalid])
                .expect("should select best H264 config");
        assert_eq!(score, 18);
        assert_eq!(best, raw2_noenc);
    }

    #[test]
    fn test_open_get_copy_and_close_lifecycle() {
        let mut backend = MockD3d11Backend::new();
        let mut avctx = AvCodecContext {
            codec_id: AV_CODEC_ID_H264,
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        let cfg = VaOpenConfig {
            hwfmt: AV_PIX_FMT_D3D11VA_VLD,
            desc: AvPixFmtDescriptor {
                name: "d3d11va_vld".to_string(),
                nb_components: 3,
                log2_chroma_w: 1,
                log2_chroma_h: 1,
                bit_depth: 8,
            },
            fmt_in: EsFormat::default(),
            video_fmt_out: VideoFormat {
                width: 1920,
                height: 1080,
                ..Default::default()
            },
        };

        let mut opened = open(&mut backend, &mut avctx, &cfg).expect("open should succeed");
        assert_eq!(opened.video_fmt_out.chroma, VlcFourcc::from_bytes(*b"DX11"));
        assert!(avctx.hwaccel_context.is_some());
        assert!(validate_unique_output_views(&opened.sys));
        assert_eq!(opened.sys.hw_surface.len(), 4);
        assert_eq!(backend.live_views.len(), 4);
        assert_eq!(backend.live_srvs.len(), 8);
        assert!(backend.live_resources.is_empty());

        let acquired = get_surface(&mut opened.sys).expect("get_surface should succeed");
        assert_eq!(acquired.pic_context.va_surface.strong_count(), 1);
        let copied = acquired.pic_context.copy_context();
        assert_eq!(acquired.pic_context.va_surface.strong_count(), 2);

        release_surface(&mut opened.sys, copied);
        assert_eq!(acquired.pic_context.va_surface.strong_count(), 1);
        release_surface(&mut opened.sys, acquired.pic_context);
        assert_eq!(opened.sys.free_surface_indices.len(), 4);

        close(&mut opened.sys, &mut backend, Some(&mut avctx));
        assert!(avctx.hwaccel_context.is_none());
        assert!(backend.live_views.is_empty());
        assert!(backend.live_srvs.is_empty());
        assert!(backend.live_decoders.is_empty());
        assert!(backend.live_video_ctxs.is_empty());
        assert!(backend.live_video_devs.is_empty());
    }

    #[test]
    fn test_open_rejects_missing_video_support_and_xbox_h264_oversize() {
        let mut backend = MockD3d11Backend::new();
        backend.device.creation_flags = 0;

        let mut avctx = AvCodecContext {
            codec_id: AV_CODEC_ID_H264,
            ..Default::default()
        };
        let cfg = VaOpenConfig {
            hwfmt: AV_PIX_FMT_D3D11VA_VLD,
            desc: AvPixFmtDescriptor::default(),
            fmt_in: EsFormat::default(),
            video_fmt_out: VideoFormat {
                width: 1920,
                height: 1080,
                ..Default::default()
            },
        };

        let err = open(&mut backend, &mut avctx, &cfg).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Enable video support, switch to Xbox hardware, and test > 2304px H264 rejection.
        backend.device.creation_flags = D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        backend.device.xbox_hardware = true;
        let oversize_cfg = VaOpenConfig {
            video_fmt_out: VideoFormat {
                width: 3840,
                height: 2160,
                ..Default::default()
            },
            ..cfg
        };

        let xbox_err = open(&mut backend, &mut avctx, &oversize_cfg).unwrap_err();
        assert!(matches!(xbox_err, VlcError::Unsupported(_)));
        assert!(backend.live_video_ctxs.is_empty());
        assert!(backend.live_video_devs.is_empty());
    }

    #[test]
    fn test_dx_vendor_and_format_strings() {
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_NVIDIA), "NVIDIA");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_AMD), "ATI");
        assert_eq!(dxgi_vendor_str(GPU_MANUFACTURER_INTEL), "Intel");
        assert_eq!(dxgi_vendor_str(0xDEAD), "Unknown");
        assert_eq!(DxgiFormat::Nv12.as_str(), "DXGI_FORMAT_NV12");
        assert_eq!(DxgiFormat::Opaque420.as_str(), "DXGI_FORMAT_420_OPAQUE");
    }
}
