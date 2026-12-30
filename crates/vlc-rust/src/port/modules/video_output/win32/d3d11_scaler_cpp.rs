//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/d3d11_scaler.cpp`
//! (and its matching header declarations in `modules/video_output/win32/d3d11_scaler.h`).
//!
//! Direct3D11 VideoProcessor (and optional AMD AMF HQScaler) output scaling and
//! GPU vendor Super Resolution (NVIDIA RTX VSR, Intel VPE, Moore Threads MTVSR,
//! AMD AMF VideoSR) control logic.
//!
//! # Provenance & License
//! - Upstream file: `videolan/vlc` `modules/video_output/win32/d3d11_scaler.cpp`
//! - Upstream license: `LGPL-2.1-or-later` (compatible with `GPL-2.0-or-later`)
//! - Upstream authors: Chilledheart, Steve Lhomme (2023 Videolabs, VLC authors and VideoLAN)

use crate::prelude::*;

/// Maximum number of DXGI shader resource views per picture (`DXGI_MAX_SHADER_VIEW`).
pub const DXGI_MAX_SHADER_VIEW: usize = 4;

/// Index for textures/resources that use a known DXGI format (`KNOWN_DXGI_INDEX`).
pub const KNOWN_DXGI_INDEX: usize = 0;

/// Unknown DXGI pixel format sentinel (`DXGI_FORMAT_UNKNOWN`).
pub const DXGI_FORMAT_UNKNOWN: u32 = 0;

/// DXGI RGB format mask (`DXGI_RGB_FORMAT`).
pub const DXGI_RGB_FORMAT: u32 = 1 << 0;

/// DXGI YUV format mask (`DXGI_YUV_FORMAT`).
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

/// GPU-based chroma flag (`DXGI_CHROMA_GPU`).
pub const DXGI_CHROMA_GPU: u32 = 2;

/// `D3D11_FORMAT_SUPPORT_SHADER_LOAD`.
pub const D3D11_FORMAT_SUPPORT_SHADER_LOAD: u32 = 0x0000_0100;

/// `D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT`.
pub const D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT: u32 = 0x0800_0000;

/// `D3D11_BIND_SHADER_RESOURCE`.
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x0000_0008;

/// `D3D11_BIND_RENDER_TARGET`.
pub const D3D11_BIND_RENDER_TARGET: u32 = 0x0000_0020;

/// `D3D11_RESOURCE_MISC_SHARED`.
pub const D3D11_RESOURCE_MISC_SHARED: u32 = 0x0000_0002;

/// `D3D11_USAGE_DEFAULT`.
pub const D3D11_USAGE_DEFAULT: u32 = 0;

/// PCI Vendor IDs matching `dxgi_fmt.h`.
pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

/// Minimum combined WDDM `revision * 10000 + build` for NVIDIA RTX VSR (530+ driver).
pub const NVIDIA_VSR_MIN_WDDM_VERSION: i32 = 153_000;

/// Windows/DirectX `GUID` representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// NVIDIA Pixel Processing Engine interface GUID (`kNvidiaPPEInterfaceGUID`).
pub const K_NVIDIA_PPE_INTERFACE_GUID: Guid = Guid {
    data1: 0xd43ce1b3,
    data2: 0x1f4b,
    data3: 0x48ac,
    data4: [0xba, 0xee, 0xc3, 0xc2, 0x53, 0x75, 0xe6, 0xf7],
};
pub const K_NVIDIA_STREAM_EXTENSION_VERSION_V1: u32 = 0x1;
pub const K_NVIDIA_STREAM_EXTENSION_METHOD_RTX_VSR: u32 = 0x2;

/// Intel Video Processing Engine interface GUID (`GUID_INTEL_VPE_INTERFACE`).
pub const GUID_INTEL_VPE_INTERFACE: Guid = Guid {
    data1: 0xedd1d4b9,
    data2: 0x8659,
    data3: 0x4cbc,
    data4: [0xa4, 0xd6, 0x98, 0x31, 0xa2, 0x16, 0x3a, 0xc3],
};
pub const K_INTEL_VPE_FN_VERSION: u32 = 0x01;
pub const K_INTEL_VPE_FN_MODE: u32 = 0x20;
pub const K_INTEL_VPE_FN_SCALING: u32 = 0x37;
pub const K_INTEL_VPE_VERSION_3: u32 = 0x0003;
pub const K_INTEL_VPE_MODE_NONE: u32 = 0x0;
pub const K_INTEL_VPE_MODE_PREPROC: u32 = 0x1;
pub const K_INTEL_VPE_SCALING_DEFAULT: u32 = 0x0;
pub const K_INTEL_VPE_SCALING_SUPER_RESOLUTION: u32 = 0x2;

/// Moore Threads Video Super Resolution GUID (`kMtvsrGUID`).
pub const K_MTVSR_GUID: Guid = Guid {
    data1: 0x28D65B12,
    data2: 0x957F,
    data3: 0x4C0C,
    data4: [0xA9, 0x34, 0x3B, 0x5D, 0xBE, 0xB4, 0x31, 0x0F],
};
pub const K_MTVSR_VERSION: u32 = 0x1;
pub const K_MTVSR_METHOD: u32 = 0x1;
pub const K_MTVSR_LEVEL: u32 = 1;

/// AMF HQScaler algorithm constant (`AMF_HQ_SCALER_ALGORITHM_VIDEOSR1_0`).
pub const AMF_HQ_SCALER_ALGORITHM_VIDEOSR1_0: u32 = 2;

/// AMF HQScaler default sharpness (`0.5`).
pub const AMF_HQ_SCALER_DEFAULT_SHARPNESS: f64 = 0.5;

/// WDDM driver version tuple (`struct wddm_version`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

impl WddmVersion {
    /// Combined driver metric checked in `D3D11_UpscalerCreate` (`revision * 10000 + build`).
    pub const fn driver_score(self) -> i32 {
        self.revision.saturating_mul(10_000).saturating_add(self.build)
    }
}

/// Minimal DXGI adapter description (`DXGI_ADAPTER_DESC`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub vendor_id: u32,
    pub device_id: u32,
    pub description: String,
}

/// D3D/DXGI pixel format descriptor (`d3d_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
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

impl Default for D3dFormat {
    fn default() -> Self {
        Self {
            name: String::new(),
            format_texture: DXGI_FORMAT_UNKNOWN,
            alpha_texture: DXGI_FORMAT_UNKNOWN,
            fourcc: VlcFourcc::default(),
            bits_per_channel: 8,
            width_denominator: 1,
            height_denominator: 1,
            bits_for_alpha: 0,
            resource_factor: 1,
            resource_format: [DXGI_FORMAT_UNKNOWN; DXGI_MAX_SHADER_VIEW],
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl VoutDisplayPlace {
    /// Mirrors `vout_display_PlaceEquals`.
    pub const fn equals(&self, other: &Self) -> bool {
        self.x == other.x
            && self.y == other.y
            && self.width == other.width
            && self.height == other.height
    }
}

/// Video format geometry & frame-rate fields (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Win32 integer rectangle (`RECT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// D3D11 subresource copy box (`D3D11_BOX`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Box {
    pub left: u32,
    pub top: u32,
    pub front: u32,
    pub right: u32,
    pub bottom: u32,
    pub back: u32,
}

/// D3D11 video frame format (`D3D11_VIDEO_FRAME_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3d11VideoFrameFormat {
    #[default]
    Progressive,
    InterlacedTopFieldFirst,
    InterlacedBottomFieldFirst,
}

/// D3D11 video usage hint (`D3D11_VIDEO_USAGE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3d11VideoUsage {
    #[default]
    PlaybackNormal,
    OptimalSpeed,
    OptimalQuality,
}

/// `D3D11_VIDEO_PROCESSOR_CONTENT_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorContentDesc {
    pub input_frame_format: D3d11VideoFrameFormat,
    pub input_frame_rate: VlcRational,
    pub input_width: u32,
    pub input_height: u32,
    pub output_frame_rate: VlcRational,
    pub output_width: u32,
    pub output_height: u32,
    pub usage: D3d11VideoUsage,
}

/// `D3D11_TEXTURE2D_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: u32,
    pub sample_count: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

/// `D3D11_VIDEO_COLOR_RGBA`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct D3d11VideoColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// `D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorOutputViewDesc {
    pub mip_slice: u32,
}

/// `D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorInputViewDesc {
    pub fourcc: u32,
    pub mip_slice: u32,
    pub array_slice: u32,
}

/// `D3D11_VIDEO_PROCESSOR_STREAM`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11VideoProcessorStream {
    pub enable: bool,
    pub input_surface: u64,
}

/// Opaque handle IDs for D3D11 / AMF GPU objects.
pub type ResourceHandle = u64;
pub type SrvHandle = u64;

/// Vendor stream/output extension payload passed to D3D11 VideoContext.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VideoProcessorExtension {
    NvidiaRtxVsr {
        version: u32,
        method: u32,
        enable: u32,
    },
    IntelVpe {
        function: u32,
        param: u32,
    },
    MtgpuVsr {
        version: u32,
        method: u32,
        level: u32,
        enable: u32,
    },
}

/// AMF surface format identifier (`amf::AMF_SURFACE_FORMAT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AmfSurfaceFormat {
    #[default]
    Unknown,
    Bgra,
    Rgba,
    RgbaF16,
    R10G10B10A2,
    Nv12,
    P010,
}

/// AMF HQScaler configuration properties applied during `D3D11_UpscalerUpdate`.
#[derive(Debug, Clone, PartialEq)]
pub struct AmfScalerConfig {
    pub output_width: u32,
    pub output_height: u32,
    pub from_srgb: bool,
    pub sharpness: f64,
    pub fill: bool,
    pub fill_color_rgba: [u8; 4],
    pub algorithm: u32,
}

/// Result of submitting input to AMF HQScaler.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AmfSubmitStatus {
    Ok,
    InputFull,
}

/// Picture system D3D11 backing (`picture_sys_d3d11_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PictureSysD3d11 {
    pub texture: [Option<ResourceHandle>; DXGI_MAX_SHADER_VIEW],
    pub resource: [Option<ResourceHandle>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<ResourceHandle>,
    pub processor_output: Option<ResourceHandle>,
    pub render_src: [Option<SrvHandle>; DXGI_MAX_SHADER_VIEW],
}

/// Hardware/driver capability and command interface abstracting the D3D11 device
/// and optional AMD AMF runtime used by `d3d11_scaler.cpp`.
pub trait D3d11ScalerDevice {
    fn adapter_desc(&self) -> &DxgiAdapterDesc;
    fn wddm_version(&self) -> WddmVersion;
    fn lock(&mut self);
    fn unlock(&mut self);

    /// Mirrors `FindD3D11Format`.
    fn find_d3d11_format(
        &self,
        src_chroma: VlcFourcc,
        rgb_yuv: u32,
        bits_per_channel: u8,
        width_denom: u8,
        height_denom: u8,
        alpha_bits: u8,
        chroma_location: u32,
        support_flags: u32,
    ) -> Option<D3dFormat>;

    /// Probes `ID3D11VideoContext::VideoProcessorGetStreamExtension` for NVIDIA PPE VSR.
    fn probe_nvidia_ppe_extension(&mut self) -> VlcResult<u32>;

    fn query_video_interfaces(&mut self) -> VlcResult<()>;

    fn create_video_processor_enumerator(
        &mut self,
        desc: &D3d11VideoProcessorContentDesc,
    ) -> VlcResult<ResourceHandle>;

    fn create_video_processor(
        &mut self,
        enumerator: ResourceHandle,
        rate_conversion_index: u32,
    ) -> VlcResult<ResourceHandle>;

    fn create_texture_2d(&mut self, desc: &D3d11Texture2dDesc) -> VlcResult<ResourceHandle>;

    fn texture_desc(&self, texture: ResourceHandle) -> VlcResult<D3d11Texture2dDesc>;

    fn create_video_processor_output_view(
        &mut self,
        texture: ResourceHandle,
        enumerator: ResourceHandle,
        desc: &D3d11VideoProcessorOutputViewDesc,
    ) -> VlcResult<ResourceHandle>;

    fn create_video_processor_input_view(
        &mut self,
        resource: ResourceHandle,
        enumerator: ResourceHandle,
        desc: &D3d11VideoProcessorInputViewDesc,
    ) -> VlcResult<ResourceHandle>;

    /// Mirrors `D3D11_AllocateResourceView`.
    fn allocate_resource_view(
        &mut self,
        format: &D3dFormat,
        textures: [Option<ResourceHandle>; DXGI_MAX_SHADER_VIEW],
        slice_index: u32,
    ) -> VlcResult<[Option<SrvHandle>; DXGI_MAX_SHADER_VIEW]>;

    fn release_srv(&mut self, srv: SrvHandle);

    fn video_processor_set_stream_source_rect(
        &mut self,
        processor: ResourceHandle,
        stream_index: u32,
        enable: bool,
        rect: &Rect,
    );

    fn video_processor_set_stream_dest_rect(
        &mut self,
        processor: ResourceHandle,
        stream_index: u32,
        enable: bool,
        rect: &Rect,
    );

    fn video_processor_set_output_background_color(
        &mut self,
        processor: ResourceHandle,
        ycbcr: bool,
        color: &D3d11VideoColorRgba,
    );

    fn video_processor_set_stream_extension(
        &mut self,
        processor: ResourceHandle,
        stream_index: u32,
        guid: &Guid,
        ext: &VideoProcessorExtension,
    ) -> VlcResult<()>;

    fn video_processor_set_output_extension(
        &mut self,
        processor: ResourceHandle,
        guid: &Guid,
        ext: &VideoProcessorExtension,
    ) -> VlcResult<()>;

    fn video_processor_blt(
        &mut self,
        processor: ResourceHandle,
        output_view: ResourceHandle,
        output_frame: u32,
        streams: &[D3d11VideoProcessorStream],
    ) -> VlcResult<()>;

    // --- Optional AMD AMF HQScaler backend hooks (`HAVE_AMF_SCALER`) ---

    fn amf_supported(&self) -> bool {
        false
    }

    fn dxgi_to_amf(&self, _dxgi_format: u32) -> AmfSurfaceFormat {
        AmfSurfaceFormat::Unknown
    }

    fn amf_create_hq_scaler(&mut self) -> VlcResult<ResourceHandle> {
        Err(VlcError::Unsupported("AMF scaler unavailable".into()))
    }

    fn amf_alloc_surface(
        &mut self,
        _format: AmfSurfaceFormat,
        _width: u32,
        _height: u32,
    ) -> VlcResult<ResourceHandle> {
        Err(VlcError::Unsupported("AMF surface allocation unavailable".into()))
    }

    fn amf_release_surface(&mut self, _surface: ResourceHandle) {}

    fn amf_configure_scaler(
        &mut self,
        _scaler: ResourceHandle,
        _config: &AmfScalerConfig,
        _format: AmfSurfaceFormat,
        _input_width: u32,
        _input_height: u32,
        _reinit: bool,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported("AMF scaler configuration unavailable".into()))
    }

    fn copy_subresource_region(
        &mut self,
        _dst_texture: ResourceHandle,
        _dst_subresource: u32,
        _src_texture: ResourceHandle,
        _src_subresource: u32,
        _src_box: &D3d11Box,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported("CopySubresourceRegion unavailable".into()))
    }

    fn amf_submit_input(
        &mut self,
        _scaler: ResourceHandle,
        _surface: ResourceHandle,
    ) -> VlcResult<AmfSubmitStatus> {
        Err(VlcError::Unsupported("AMF SubmitInput unavailable".into()))
    }

    fn amf_query_output(&mut self, _scaler: ResourceHandle) -> VlcResult<ResourceHandle> {
        Err(VlcError::Unsupported("AMF QueryOutput unavailable".into()))
    }

    fn amf_terminate_scaler(&mut self, _scaler: ResourceHandle) {}
}

/// Pure-Rust representation of `struct d3d11_scaler`.
#[derive(Debug, Clone, PartialEq)]
pub struct D3d11Scaler {
    pub usable: bool,
    pub d3d_fmt: D3dFormat,
    pub place: VoutDisplayPlace,
    pub super_res: bool,
    pub upscaling: bool,
    pub width: u32,
    pub height: u32,
    pub has_video_interfaces: bool,
    pub enumerator: Option<ResourceHandle>,
    pub processor: Option<ResourceHandle>,
    pub output_view: Option<ResourceHandle>,
    pub srvs: [Option<SrvHandle>; DXGI_MAX_SHADER_VIEW],
    // AMF scaler state
    pub amf_scaler: Option<ResourceHandle>,
    pub amf_initialized: bool,
    pub amf_input: Option<ResourceHandle>,
    pub diagnostics: Vec<String>,
}

/// Mirrors `GetDirectRenderingFormat` in `d3d11_scaler.cpp`.
fn get_direct_rendering_format<D: D3d11ScalerDevice>(
    d3d_dev: &D,
    bits_per_channel: u8,
    alpha_bits: u8,
) -> Option<D3dFormat> {
    let support_flags =
        D3D11_FORMAT_SUPPORT_SHADER_LOAD | D3D11_FORMAT_SUPPORT_VIDEO_PROCESSOR_OUTPUT;
    d3d_dev.find_d3d11_format(
        VlcFourcc::default(),
        DXGI_RGB_FORMAT,
        bits_per_channel,
        0,
        0,
        alpha_bits,
        DXGI_CHROMA_GPU,
        support_flags,
    )
}

/// Releases all active shader resource views on `scale_proc` (`ReleaseSRVs`).
fn release_srvs<D: D3d11ScalerDevice>(d3d_dev: &mut D, scale_proc: &mut D3d11Scaler) {
    for slot in &mut scale_proc.srvs {
        if let Some(srv) = slot.take() {
            d3d_dev.release_srv(srv);
        }
    }
}

/// Aligns a dimension up to the nearest multiple of a power-of-two denominator.
fn align_to_denominator(val: u32, denom: u8) -> u32 {
    let d = denom.max(1) as u32;
    let mask = d - 1;
    (val.saturating_add(mask)) & !mask
}

/// Creates and initializes a `D3d11Scaler` (`D3D11_UpscalerCreate`).
pub fn d3d11_upscaler_create<D: D3d11ScalerDevice>(
    d3d_dev: &mut D,
    i_chroma: VlcFourcc,
    super_res: bool,
    out_fmt: &mut D3dFormat,
) -> VlcResult<D3d11Scaler> {
    if out_fmt.format_texture == DXGI_FORMAT_UNKNOWN {
        return Err(VlcError::Unsupported(format!(
            "chroma upscale of {i_chroma} not supported"
        )));
    }

    let mut can_process = !super_res;
    let mut amf_scaler: Option<ResourceHandle> = None;

    if super_res {
        let vendor_id = d3d_dev.adapter_desc().vendor_id;
        let wddm = d3d_dev.wddm_version();

        if vendor_id == GPU_MANUFACTURER_NVIDIA
            && wddm.driver_score() > NVIDIA_VSR_MIN_WDDM_VERSION
        {
            d3d_dev.lock();
            let probe = d3d_dev.probe_nvidia_ppe_extension();
            d3d_dev.unlock();
            can_process = matches!(probe, Ok(available) if available != 0);
        } else if vendor_id == GPU_MANUFACTURER_INTEL || vendor_id == GPU_MANUFACTURER_MTGPU {
            // Detection doesn't work on Intel / Moore Threads drivers.
            can_process = true;
        } else if vendor_id == GPU_MANUFACTURER_AMD && d3d_dev.amf_supported() {
            if let Ok(scaler_handle) = d3d_dev.amf_create_hq_scaler() {
                amf_scaler = Some(scaler_handle);
                can_process = true;
            }
        }
    }

    if !can_process {
        if let Some(scaler) = amf_scaler {
            d3d_dev.amf_terminate_scaler(scaler);
        }
        return Err(VlcError::Unsupported(
            "Super Resolution filter not supported".into(),
        ));
    }

    let mut selected_fmt: Option<D3dFormat> = None;
    if amf_scaler.is_some() {
        let amf_fmt = d3d_dev.dxgi_to_amf(out_fmt.format_texture);
        if amf_fmt == AmfSurfaceFormat::Unknown {
            if let Some(scaler) = amf_scaler {
                d3d_dev.amf_terminate_scaler(scaler);
            }
            return Err(VlcError::Unsupported(format!(
                "upscale of DXGI {} not supported",
                out_fmt.format_texture
            )));
        }
        selected_fmt = Some(out_fmt.clone());
    }

    let bpc = out_fmt.bits_per_channel;
    if selected_fmt.is_none() {
        selected_fmt = get_direct_rendering_format(d3d_dev, bpc, bpc);
    }
    if selected_fmt.is_none() {
        selected_fmt = get_direct_rendering_format(d3d_dev, bpc, 0);
    }
    if selected_fmt.is_none() && bpc > 10 {
        selected_fmt = get_direct_rendering_format(d3d_dev, 10, 10);
    }
    if selected_fmt.is_none() && bpc > 8 {
        selected_fmt = get_direct_rendering_format(d3d_dev, 8, 8);
    }
    if selected_fmt.is_none() {
        selected_fmt = get_direct_rendering_format(d3d_dev, 8, 0);
    }

    let fmt = match selected_fmt {
        Some(f) if f.format_texture != DXGI_FORMAT_UNKNOWN => f,
        _ => {
            if let Some(scaler) = amf_scaler {
                d3d_dev.amf_terminate_scaler(scaler);
            }
            return Err(VlcError::Unsupported(format!(
                "chroma upscale of {i_chroma} not supported"
            )));
        }
    };

    let mut has_video_interfaces = false;
    if amf_scaler.is_none() {
        if let Err(err) = d3d_dev.query_video_interfaces() {
            return Err(err);
        }
        has_video_interfaces = true;
    }

    *out_fmt = fmt.clone();
    Ok(D3d11Scaler {
        usable: false,
        d3d_fmt: fmt,
        place: VoutDisplayPlace::default(),
        super_res,
        upscaling: false,
        width: 0,
        height: 0,
        has_video_interfaces,
        enumerator: None,
        processor: None,
        output_view: None,
        srvs: [None; DXGI_MAX_SHADER_VIEW],
        amf_scaler,
        amf_initialized: false,
        amf_input: None,
        diagnostics: Vec::new(),
    })
}

/// Cleans up video processor state on failure (`done_super:` label in `d3d11_scaler.cpp`).
fn cleanup_on_update_error<D: D3d11ScalerDevice>(
    d3d_dev: &mut D,
    scale_proc: &mut D3d11Scaler,
) {
    release_srvs(d3d_dev, scale_proc);
    scale_proc.processor = None;
    scale_proc.enumerator = None;
}

/// Updates scaler output resolution, rects, and vendor super-resolution settings (`D3D11_UpscalerUpdate`).
pub fn d3d11_upscaler_update<D: D3d11ScalerDevice>(
    scale_proc: &mut D3d11Scaler,
    d3d_dev: &mut D,
    fmt: &VideoFormat,
    quad_fmt: &mut VideoFormat,
    display_width: u32,
    display_height: u32,
    video_place: &VoutDisplayPlace,
) -> VlcResult<()> {
    let out_width = align_to_denominator(display_width, scale_proc.d3d_fmt.width_denominator);
    let out_height = align_to_denominator(display_height, scale_proc.d3d_fmt.height_denominator);

    quad_fmt.i_x_offset = 0;
    quad_fmt.i_width = out_width;
    quad_fmt.i_visible_width = out_width;
    quad_fmt.i_y_offset = 0;
    quad_fmt.i_height = out_height;
    quad_fmt.i_visible_height = out_height;
    quad_fmt.i_sar_num = 1;
    quad_fmt.i_sar_den = 1;

    if scale_proc.width == out_width
        && scale_proc.height == out_height
        && scale_proc.place.equals(video_place)
    {
        return Ok(());
    }

    scale_proc.place = *video_place;
    scale_proc.usable = false;

    if scale_proc.amf_scaler.is_none() && scale_proc.enumerator.is_none() {
        let processor_desc = D3d11VideoProcessorContentDesc {
            input_frame_format: D3d11VideoFrameFormat::Progressive,
            input_frame_rate: VlcRational::new(fmt.i_frame_rate, fmt.i_frame_rate_base),
            input_width: fmt.i_width,
            input_height: fmt.i_height,
            output_frame_rate: VlcRational::new(fmt.i_frame_rate, fmt.i_frame_rate_base),
            output_width: out_width,
            output_height: out_height,
            usage: D3d11VideoUsage::PlaybackNormal,
        };

        d3d_dev.lock();
        let enum_res = d3d_dev.create_video_processor_enumerator(&processor_desc);
        let enumerator = match enum_res {
            Ok(e) => e,
            Err(err) => {
                scale_proc
                    .diagnostics
                    .push(format!("Can't get a video processor for the video: {err}"));
                d3d_dev.unlock();
                cleanup_on_update_error(d3d_dev, scale_proc);
                return Err(err);
            }
        };
        scale_proc.enumerator = Some(enumerator);

        let proc_res = d3d_dev.create_video_processor(enumerator, 0);
        d3d_dev.unlock();
        match proc_res {
            Ok(p) => scale_proc.processor = Some(p),
            Err(err) => {
                scale_proc
                    .diagnostics
                    .push(format!("failed to create the processor: {err}"));
                cleanup_on_update_error(d3d_dev, scale_proc);
                return Err(err);
            }
        }
    }

    if scale_proc.width != out_width || scale_proc.height != out_height {
        scale_proc.width = out_width;
        scale_proc.height = out_height;

        let mut tex_desc = D3d11Texture2dDesc {
            width: scale_proc.width,
            height: scale_proc.height,
            mip_levels: 1,
            array_size: 1,
            format: scale_proc.d3d_fmt.format_texture,
            sample_count: 1,
            usage: D3D11_USAGE_DEFAULT,
            bind_flags: D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE,
            cpu_access_flags: 0,
            misc_flags: 0,
        };
        if scale_proc.amf_scaler.is_some() {
            tex_desc.misc_flags |= D3D11_RESOURCE_MISC_SHARED;
        }

        let upscaled = match d3d_dev.create_texture_2d(&tex_desc) {
            Ok(tex) => tex,
            Err(err) => {
                scale_proc
                    .diagnostics
                    .push(format!("Failed to create the upscale texture: {err}"));
                cleanup_on_update_error(d3d_dev, scale_proc);
                return Err(err);
            }
        };

        scale_proc.diagnostics.push(format!(
            "upscale resolution {}x{}",
            tex_desc.width, tex_desc.height
        ));

        if scale_proc.amf_scaler.is_some() {
            let src_w = fmt.i_x_offset.saturating_add(fmt.i_visible_width);
            let src_h = fmt.i_y_offset.saturating_add(fmt.i_visible_height);

            if let Some(amf_in) = scale_proc.amf_input {
                if let Ok(staging_desc) = d3d_dev.texture_desc(amf_in) {
                    if staging_desc.width != src_w || staging_desc.height != src_h {
                        d3d_dev.amf_release_surface(amf_in);
                        scale_proc.amf_input = None;
                    }
                }
            }

            if scale_proc.amf_input.is_none() {
                let amf_fmt = d3d_dev.dxgi_to_amf(scale_proc.d3d_fmt.format_texture);
                match d3d_dev.amf_alloc_surface(amf_fmt, src_w, src_h) {
                    Ok(surf) => scale_proc.amf_input = Some(surf),
                    Err(err) => {
                        scale_proc
                            .diagnostics
                            .push(format!("Failed to wrap D3D11 output texture: {err}"));
                        cleanup_on_update_error(d3d_dev, scale_proc);
                        return Err(err);
                    }
                }
            }
        } else {
            let out_desc = D3d11VideoProcessorOutputViewDesc { mip_slice: 0 };
            let enumerator = scale_proc.enumerator.ok_or_else(|| {
                VlcError::Generic("missing video processor enumerator".into())
            })?;
            match d3d_dev.create_video_processor_output_view(upscaled, enumerator, &out_desc) {
                Ok(ov) => scale_proc.output_view = Some(ov),
                Err(err) => {
                    scale_proc
                        .diagnostics
                        .push(format!("Failed to create processor output: {err}"));
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }
            }
        }

        release_srvs(d3d_dev, scale_proc);
        let upscaled_views = [Some(upscaled); DXGI_MAX_SHADER_VIEW];
        match d3d_dev.allocate_resource_view(&scale_proc.d3d_fmt, upscaled_views, 0) {
            Ok(srvs) => scale_proc.srvs = srvs,
            Err(err) => {
                cleanup_on_update_error(d3d_dev, scale_proc);
                return Err(err);
            }
        }

        if let Some(amf_scaler) = scale_proc.amf_scaler {
            let config = AmfScalerConfig {
                output_width: out_width,
                output_height: out_height,
                from_srgb: false,
                sharpness: AMF_HQ_SCALER_DEFAULT_SHARPNESS,
                fill: true,
                fill_color_rgba: [0, 0, 0, 255],
                algorithm: AMF_HQ_SCALER_ALGORITHM_VIDEOSR1_0,
            };
            let amf_fmt = d3d_dev.dxgi_to_amf(scale_proc.d3d_fmt.format_texture);
            let src_w = fmt.i_x_offset.saturating_add(fmt.i_visible_width);
            let src_h = fmt.i_y_offset.saturating_add(fmt.i_visible_height);
            d3d_dev.amf_configure_scaler(
                amf_scaler,
                &config,
                amf_fmt,
                src_w,
                src_h,
                scale_proc.amf_initialized,
            )?;
            scale_proc.amf_initialized = true;
        }
    }

    let mut upscale = false;
    if scale_proc.amf_scaler.is_none() {
        let processor = scale_proc
            .processor
            .ok_or_else(|| VlcError::Generic("missing video processor".into()))?;

        let src_rect = Rect {
            left: fmt.i_x_offset as i32,
            top: fmt.i_y_offset as i32,
            right: (fmt.i_x_offset.saturating_add(fmt.i_visible_width)) as i32,
            bottom: (fmt.i_y_offset.saturating_add(fmt.i_visible_height)) as i32,
        };
        let dst_rect = Rect {
            left: video_place.x,
            top: video_place.y,
            right: video_place.x.saturating_add(video_place.width as i32),
            bottom: video_place.y.saturating_add(video_place.height as i32),
        };
        let black = D3d11VideoColorRgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };

        d3d_dev.lock();
        d3d_dev.video_processor_set_stream_source_rect(processor, 0, true, &src_rect);
        d3d_dev.video_processor_set_stream_dest_rect(processor, 0, true, &dst_rect);
        d3d_dev.video_processor_set_output_background_color(processor, false, &black);

        if scale_proc.super_res {
            // Only use super resolution when source is smaller than display.
            upscale = fmt.i_visible_width < video_place.width
                || fmt.i_visible_height < video_place.height;

            let vendor_id = d3d_dev.adapter_desc().vendor_id;
            if vendor_id == GPU_MANUFACTURER_NVIDIA {
                let ext = VideoProcessorExtension::NvidiaRtxVsr {
                    version: K_NVIDIA_STREAM_EXTENSION_VERSION_V1,
                    method: K_NVIDIA_STREAM_EXTENSION_METHOD_RTX_VSR,
                    enable: if upscale { 1 } else { 0 },
                };
                if let Err(err) = d3d_dev.video_processor_set_stream_extension(
                    processor,
                    0,
                    &K_NVIDIA_PPE_INTERFACE_GUID,
                    &ext,
                ) {
                    scale_proc.diagnostics.push(format!(
                        "Failed to set the NVIDIA video process stream extension: {err}"
                    ));
                    d3d_dev.unlock();
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }
            } else if vendor_id == GPU_MANUFACTURER_INTEL {
                let ext_ver = VideoProcessorExtension::IntelVpe {
                    function: K_INTEL_VPE_FN_VERSION,
                    param: K_INTEL_VPE_VERSION_3,
                };
                if let Err(err) = d3d_dev.video_processor_set_output_extension(
                    processor,
                    &GUID_INTEL_VPE_INTERFACE,
                    &ext_ver,
                ) {
                    scale_proc
                        .diagnostics
                        .push(format!("Failed to set the Intel VPE version: {err}"));
                    d3d_dev.unlock();
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }

                let ext_mode = VideoProcessorExtension::IntelVpe {
                    function: K_INTEL_VPE_FN_MODE,
                    param: if upscale {
                        K_INTEL_VPE_MODE_PREPROC
                    } else {
                        K_INTEL_VPE_MODE_NONE
                    },
                };
                if let Err(err) = d3d_dev.video_processor_set_output_extension(
                    processor,
                    &GUID_INTEL_VPE_INTERFACE,
                    &ext_mode,
                ) {
                    scale_proc
                        .diagnostics
                        .push(format!("Failed to set the Intel VPE mode: {err}"));
                    d3d_dev.unlock();
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }

                let ext_scaling = VideoProcessorExtension::IntelVpe {
                    function: K_INTEL_VPE_FN_SCALING,
                    param: if upscale {
                        K_INTEL_VPE_SCALING_SUPER_RESOLUTION
                    } else {
                        K_INTEL_VPE_SCALING_DEFAULT
                    },
                };
                if let Err(err) = d3d_dev.video_processor_set_stream_extension(
                    processor,
                    0,
                    &GUID_INTEL_VPE_INTERFACE,
                    &ext_scaling,
                ) {
                    scale_proc
                        .diagnostics
                        .push(format!("Failed to set the Intel VPE scaling type: {err}"));
                    d3d_dev.unlock();
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }
            } else if vendor_id == GPU_MANUFACTURER_MTGPU {
                let ext = VideoProcessorExtension::MtgpuVsr {
                    version: K_MTVSR_VERSION,
                    method: K_MTVSR_METHOD,
                    level: K_MTVSR_LEVEL,
                    enable: if upscale { 1 } else { 0 },
                };
                if let Err(err) = d3d_dev.video_processor_set_stream_extension(
                    processor,
                    0,
                    &K_MTVSR_GUID,
                    &ext,
                ) {
                    scale_proc.diagnostics.push(format!(
                        "Failed to set the Mthreads video super resolution extension: {err}"
                    ));
                    d3d_dev.unlock();
                    cleanup_on_update_error(d3d_dev, scale_proc);
                    return Err(err);
                }
            }
        }
        d3d_dev.unlock();
    }

    if scale_proc.upscaling != upscale {
        scale_proc.diagnostics.push(format!(
            "turning VSR {}",
            if upscale { "ON" } else { "OFF" }
        ));
        scale_proc.upscaling = upscale;
    }

    scale_proc.usable = true;
    Ok(())
}

/// Destroys a `D3d11Scaler` and releases its GPU resources (`D3D11_UpscalerDestroy`).
pub fn d3d11_upscaler_destroy<D: D3d11ScalerDevice>(
    d3d_dev: &mut D,
    mut scale_proc: D3d11Scaler,
) {
    release_srvs(d3d_dev, &mut scale_proc);
    if let Some(amf_in) = scale_proc.amf_input.take() {
        d3d_dev.amf_release_surface(amf_in);
    }
    if let Some(amf_scaler) = scale_proc.amf_scaler.take() {
        d3d_dev.amf_terminate_scaler(amf_scaler);
    }
}

/// Lazily creates `processor_input` on `p_sys_src` (`assert_ProcessorInput`).
fn assert_processor_input<D: D3d11ScalerDevice>(
    d3d_dev: &mut D,
    scale_proc: &D3d11Scaler,
    p_sys_src: &mut PictureSysD3d11,
) -> VlcResult<()> {
    if p_sys_src.processor_input.is_none() {
        let resource = p_sys_src.resource[KNOWN_DXGI_INDEX]
            .ok_or_else(|| VlcError::InvalidArg("missing D3D11 source resource".into()))?;
        let enumerator = scale_proc
            .enumerator
            .ok_or_else(|| VlcError::Generic("missing video processor enumerator".into()))?;
        let in_desc = D3d11VideoProcessorInputViewDesc {
            fourcc: 0,
            mip_slice: 0,
            array_slice: p_sys_src.slice_index,
        };
        let input_view =
            d3d_dev.create_video_processor_input_view(resource, enumerator, &in_desc)?;
        p_sys_src.processor_input = Some(input_view);
    }
    Ok(())
}

/// Executes one scaling pass for the input picture (`D3D11_UpscalerScale`).
pub fn d3d11_upscaler_scale<D: D3d11ScalerDevice>(
    scale_proc: &mut D3d11Scaler,
    d3d_dev: &mut D,
    p_sys: &mut PictureSysD3d11,
) -> VlcResult<()> {
    if let Some(amf_scaler) = scale_proc.amf_scaler {
        let amf_staging = scale_proc
            .amf_input
            .ok_or_else(|| VlcError::Generic("missing AMF staging surface".into()))?;
        let src_tex = p_sys.texture[KNOWN_DXGI_INDEX]
            .ok_or_else(|| VlcError::InvalidArg("missing source texture".into()))?;

        let staging_desc = d3d_dev.texture_desc(amf_staging)?;
        let input_desc = d3d_dev.texture_desc(src_tex)?;
        if staging_desc.width > input_desc.width
            || staging_desc.height > input_desc.height
            || staging_desc.format != input_desc.format
        {
            return Err(VlcError::InvalidArg(
                "AMF staging surface does not match input texture dimensions/format".into(),
            ));
        }

        let copy_box = D3d11Box {
            left: 0,
            top: 0,
            front: 0,
            right: staging_desc.width,
            bottom: staging_desc.height,
            back: 1,
        };

        d3d_dev.lock();
        let copy_res = d3d_dev.copy_subresource_region(
            amf_staging,
            0,
            src_tex,
            p_sys.slice_index,
            &copy_box,
        );
        d3d_dev.unlock();
        copy_res?;

        match d3d_dev.amf_submit_input(amf_scaler, amf_staging)? {
            AmfSubmitStatus::InputFull => {
                scale_proc
                    .diagnostics
                    .push("scaler input full, skip this frame".into());
                return Ok(());
            }
            AmfSubmitStatus::Ok => {}
        }

        let out_tex = d3d_dev.amf_query_output(amf_scaler)?;
        let out_desc = d3d_dev.texture_desc(out_tex)?;
        if out_desc.width != scale_proc.width
            || out_desc.height != scale_proc.height
            || out_desc.format != input_desc.format
        {
            d3d_dev.amf_release_surface(out_tex);
            return Err(VlcError::Generic(
                "AMF scaler output texture geometry mismatch".into(),
            ));
        }

        release_srvs(d3d_dev, scale_proc);
        let upscaled_views = [Some(out_tex); DXGI_MAX_SHADER_VIEW];
        let alloc_res = d3d_dev.allocate_resource_view(&scale_proc.d3d_fmt, upscaled_views, 0);
        d3d_dev.amf_release_surface(out_tex);
        match alloc_res {
            Ok(srvs) => {
                scale_proc.srvs = srvs;
                return Ok(());
            }
            Err(_) => {
                return Err(VlcError::Unsupported(
                    "failed to allocate AMF output shader resource views".into(),
                ));
            }
        }
    }

    assert_processor_input(d3d_dev, scale_proc, p_sys)?;
    let input_surface = p_sys
        .processor_input
        .ok_or_else(|| VlcError::Generic("missing processor input view".into()))?;
    let processor = scale_proc
        .processor
        .ok_or_else(|| VlcError::Generic("missing video processor".into()))?;
    let output_view = scale_proc
        .output_view
        .ok_or_else(|| VlcError::Generic("missing video processor output view".into()))?;

    let stream = D3d11VideoProcessorStream {
        enable: true,
        input_surface,
    };

    d3d_dev.video_processor_blt(processor, output_view, 0, &[stream])
}

/// Returns the current output dimensions (`D3D11_UpscalerGetSize`).
pub const fn d3d11_upscaler_get_size(scale_proc: &D3d11Scaler) -> (u32, u32) {
    (scale_proc.width, scale_proc.height)
}

/// Returns whether the upscaler is usable (`D3D11_UpscalerUsed`).
pub const fn d3d11_upscaler_used(scale_proc: &D3d11Scaler) -> bool {
    scale_proc.usable
}

/// Copies the current output SRV handles (`D3D11_UpscalerGetSRV`).
pub const fn d3d11_upscaler_get_srv(
    scale_proc: &D3d11Scaler,
) -> [Option<SrvHandle>; DXGI_MAX_SHADER_VIEW] {
    scale_proc.srvs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
    const DXGI_FORMAT_R10G10B10A2_UNORM: u32 = 24;

    struct MockD3d11Device {
        adapter: DxgiAdapterDesc,
        wddm: WddmVersion,
        lock_balance: i32,
        nvidia_ppe_available: u32,
        fail_extension: bool,
        next_handle: u64,
        textures: HashMap<u64, D3d11Texture2dDesc>,
        released_srvs: Vec<u64>,
        extensions_sent: Vec<(Guid, VideoProcessorExtension)>,
        blt_calls: usize,
        amf_enabled: bool,
    }

    impl MockD3d11Device {
        fn new(vendor_id: u32, revision: i32, build: i32) -> Self {
            Self {
                adapter: DxgiAdapterDesc {
                    vendor_id,
                    device_id: 0x1234,
                    description: "Mock GPU".into(),
                },
                wddm: WddmVersion {
                    wddm: 3,
                    d3d_features: 12,
                    revision,
                    build,
                },
                lock_balance: 0,
                nvidia_ppe_available: 1,
                fail_extension: false,
                next_handle: 100,
                textures: HashMap::new(),
                released_srvs: Vec::new(),
                extensions_sent: Vec::new(),
                blt_calls: 0,
                amf_enabled: false,
            }
        }

        fn alloc_id(&mut self) -> u64 {
            self.next_handle += 1;
            self.next_handle
        }
    }

    impl D3d11ScalerDevice for MockD3d11Device {
        fn adapter_desc(&self) -> &DxgiAdapterDesc {
            &self.adapter
        }

        fn wddm_version(&self) -> WddmVersion {
            self.wddm
        }

        fn lock(&mut self) {
            self.lock_balance += 1;
        }

        fn unlock(&mut self) {
            self.lock_balance -= 1;
        }

        fn find_d3d11_format(
            &self,
            _src_chroma: VlcFourcc,
            _rgb_yuv: u32,
            bits_per_channel: u8,
            _width_denom: u8,
            _height_denom: u8,
            alpha_bits: u8,
            _chroma_location: u32,
            _support_flags: u32,
        ) -> Option<D3dFormat> {
            if bits_per_channel == 8 {
                Some(D3dFormat {
                    name: "R8G8B8A8".into(),
                    format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
                    alpha_texture: DXGI_FORMAT_UNKNOWN,
                    fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                    bits_per_channel: 8,
                    width_denominator: 2,
                    height_denominator: 2,
                    bits_for_alpha: alpha_bits,
                    resource_factor: 1,
                    resource_format: [DXGI_FORMAT_R8G8B8A8_UNORM; DXGI_MAX_SHADER_VIEW],
                })
            } else if bits_per_channel == 10 && alpha_bits == 0 {
                Some(D3dFormat {
                    name: "R10G10B10A2".into(),
                    format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
                    alpha_texture: DXGI_FORMAT_UNKNOWN,
                    fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                    bits_per_channel: 10,
                    width_denominator: 2,
                    height_denominator: 2,
                    bits_for_alpha: 2,
                    resource_factor: 1,
                    resource_format: [DXGI_FORMAT_R10G10B10A2_UNORM; DXGI_MAX_SHADER_VIEW],
                })
            } else {
                None
            }
        }

        fn probe_nvidia_ppe_extension(&mut self) -> VlcResult<u32> {
            Ok(self.nvidia_ppe_available)
        }

        fn query_video_interfaces(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn create_video_processor_enumerator(
            &mut self,
            _desc: &D3d11VideoProcessorContentDesc,
        ) -> VlcResult<ResourceHandle> {
            Ok(self.alloc_id())
        }

        fn create_video_processor(
            &mut self,
            _enumerator: ResourceHandle,
            _rate_conversion_index: u32,
        ) -> VlcResult<ResourceHandle> {
            Ok(self.alloc_id())
        }

        fn create_texture_2d(&mut self, desc: &D3d11Texture2dDesc) -> VlcResult<ResourceHandle> {
            let id = self.alloc_id();
            self.textures.insert(id, *desc);
            Ok(id)
        }

        fn texture_desc(&self, texture: ResourceHandle) -> VlcResult<D3d11Texture2dDesc> {
            self.textures
                .get(&texture)
                .copied()
                .ok_or_else(|| VlcError::NotFound("texture not found".into()))
        }

        fn create_video_processor_output_view(
            &mut self,
            _texture: ResourceHandle,
            _enumerator: ResourceHandle,
            _desc: &D3d11VideoProcessorOutputViewDesc,
        ) -> VlcResult<ResourceHandle> {
            Ok(self.alloc_id())
        }

        fn create_video_processor_input_view(
            &mut self,
            _resource: ResourceHandle,
            _enumerator: ResourceHandle,
            _desc: &D3d11VideoProcessorInputViewDesc,
        ) -> VlcResult<ResourceHandle> {
            Ok(self.alloc_id())
        }

        fn allocate_resource_view(
            &mut self,
            _format: &D3dFormat,
            _textures: [Option<ResourceHandle>; DXGI_MAX_SHADER_VIEW],
            _slice_index: u32,
        ) -> VlcResult<[Option<SrvHandle>; DXGI_MAX_SHADER_VIEW]> {
            Ok([Some(self.alloc_id()), None, None, None])
        }

        fn release_srv(&mut self, srv: SrvHandle) {
            self.released_srvs.push(srv);
        }

        fn video_processor_set_stream_source_rect(
            &mut self,
            _processor: ResourceHandle,
            _stream_index: u32,
            _enable: bool,
            _rect: &Rect,
        ) {
        }

        fn video_processor_set_stream_dest_rect(
            &mut self,
            _processor: ResourceHandle,
            _stream_index: u32,
            _enable: bool,
            _rect: &Rect,
        ) {
        }

        fn video_processor_set_output_background_color(
            &mut self,
            _processor: ResourceHandle,
            _ycbcr: bool,
            _color: &D3d11VideoColorRgba,
        ) {
        }

        fn video_processor_set_stream_extension(
            &mut self,
            _processor: ResourceHandle,
            _stream_index: u32,
            guid: &Guid,
            ext: &VideoProcessorExtension,
        ) -> VlcResult<()> {
            if self.fail_extension {
                return Err(VlcError::Generic("extension error".into()));
            }
            self.extensions_sent.push((*guid, ext.clone()));
            Ok(())
        }

        fn video_processor_set_output_extension(
            &mut self,
            _processor: ResourceHandle,
            guid: &Guid,
            ext: &VideoProcessorExtension,
        ) -> VlcResult<()> {
            if self.fail_extension {
                return Err(VlcError::Generic("extension error".into()));
            }
            self.extensions_sent.push((*guid, ext.clone()));
            Ok(())
        }

        fn video_processor_blt(
            &mut self,
            _processor: ResourceHandle,
            _output_view: ResourceHandle,
            _output_frame: u32,
            _streams: &[D3d11VideoProcessorStream],
        ) -> VlcResult<()> {
            self.blt_calls += 1;
            Ok(())
        }

        fn amf_supported(&self) -> bool {
            self.amf_enabled
        }
    }

    #[test]
    fn reject_unknown_format_and_unsupported_super_res() {
        let mut dev = MockD3d11Device::new(GPU_MANUFACTURER_NVIDIA, 15, 3001);
        let mut unknown = D3dFormat::default();
        let err = d3d11_upscaler_create(
            &mut dev,
            VlcFourcc::from_bytes(*b"NV12"),
            false,
            &mut unknown,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // NVIDIA driver below threshold (> 153000) fails super_res probe.
        let mut low_driver = MockD3d11Device::new(GPU_MANUFACTURER_NVIDIA, 15, 2900);
        let mut fmt = D3dFormat {
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            bits_per_channel: 8,
            ..Default::default()
        };
        let err = d3d11_upscaler_create(
            &mut low_driver,
            VlcFourcc::from_bytes(*b"NV12"),
            true,
            &mut fmt,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(low_driver.lock_balance, 0);
    }

    #[test]
    fn nvidia_vsr_create_update_scale_and_destroy() {
        let mut dev = MockD3d11Device::new(GPU_MANUFACTURER_NVIDIA, 15, 3500);
        let mut out_fmt = D3dFormat {
            format_texture: DXGI_FORMAT_R10G10B10A2_UNORM,
            bits_per_channel: 10,
            ..Default::default()
        };

        let mut scaler = d3d11_upscaler_create(
            &mut dev,
            VlcFourcc::from_bytes(*b"P010"),
            true,
            &mut out_fmt,
        )
        .expect("NVIDIA 530+ super_res scaler should succeed");
        assert_eq!(out_fmt.bits_per_channel, 10);
        assert_eq!(dev.lock_balance, 0);
        assert!(!d3d11_upscaler_used(&scaler));

        let src_fmt = VideoFormat {
            i_width: 1280,
            i_height: 720,
            i_visible_width: 1280,
            i_visible_height: 720,
            i_frame_rate: 30,
            i_frame_rate_base: 1,
            ..Default::default()
        };
        let mut quad_fmt = VideoFormat::default();
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };

        // Odd display width 1919 aligns up to 1920 via width_denominator=2.
        d3d11_upscaler_update(&mut scaler, &mut dev, &src_fmt, &mut quad_fmt, 1919, 1080, &place)
            .expect("update should succeed");

        assert!(d3d11_upscaler_used(&scaler));
        assert!(scaler.upscaling);
        assert_eq!(d3d11_upscaler_get_size(&scaler), (1920, 1080));
        assert_eq!(quad_fmt.i_sar_num, 1);
        assert_eq!(quad_fmt.i_sar_den, 1);
        assert_eq!(dev.lock_balance, 0);
        assert_eq!(dev.extensions_sent.len(), 1);
        assert_eq!(
            dev.extensions_sent[0],
            (
                K_NVIDIA_PPE_INTERFACE_GUID,
                VideoProcessorExtension::NvidiaRtxVsr {
                    version: K_NVIDIA_STREAM_EXTENSION_VERSION_V1,
                    method: K_NVIDIA_STREAM_EXTENSION_METHOD_RTX_VSR,
                    enable: 1,
                }
            )
        );

        let mut pic = PictureSysD3d11 {
            resource: [Some(42), None, None, None],
            slice_index: 3,
            ..Default::default()
        };
        d3d11_upscaler_scale(&mut scaler, &mut dev, &mut pic).expect("scale should succeed");
        assert!(pic.processor_input.is_some());
        assert_eq!(dev.blt_calls, 1);
        assert!(d3d11_upscaler_get_srv(&scaler)[0].is_some());

        d3d11_upscaler_destroy(&mut dev, scaler);
        assert_eq!(dev.released_srvs.len(), 1);
    }

    #[test]
    fn intel_vpe_extensions_and_error_cleanup_unlock_device() {
        let mut dev = MockD3d11Device::new(GPU_MANUFACTURER_INTEL, 31, 100);
        let mut out_fmt = D3dFormat {
            format_texture: DXGI_FORMAT_R8G8B8A8_UNORM,
            bits_per_channel: 8,
            ..Default::default()
        };

        let mut scaler = d3d11_upscaler_create(
            &mut dev,
            VlcFourcc::from_bytes(*b"NV12"),
            true,
            &mut out_fmt,
        )
        .unwrap();

        let src_fmt = VideoFormat {
            i_width: 1280,
            i_height: 720,
            i_visible_width: 1280,
            i_visible_height: 720,
            i_frame_rate: 60,
            i_frame_rate_base: 1,
            ..Default::default()
        };
        let mut quad_fmt = VideoFormat::default();
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
        };

        d3d11_upscaler_update(&mut scaler, &mut dev, &src_fmt, &mut quad_fmt, 2560, 1440, &place)
            .unwrap();
        assert_eq!(dev.extensions_sent.len(), 3);
        assert_eq!(dev.extensions_sent[0].0, GUID_INTEL_VPE_INTERFACE);
        assert_eq!(dev.lock_balance, 0);

        // Verify failure during extension unlocks device and cleans up processor/enumerator.
        dev.fail_extension = true;
        let smaller_place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 640,
            height: 360,
        };
        let err = d3d11_upscaler_update(
            &mut scaler,
            &mut dev,
            &src_fmt,
            &mut quad_fmt,
            640,
            360,
            &smaller_place,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(dev.lock_balance, 0);
        assert!(!d3d11_upscaler_used(&scaler));
        assert!(scaler.processor.is_none());
        assert!(scaler.enumerator.is_none());
    }
}
