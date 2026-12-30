//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/d3d11_fmt.cpp` (with supporting
//! declarations from `d3d11_fmt.h` / `dxgi_fmt.h`).
//!
//! Upstream file: `modules/video_chroma/d3d11_fmt.cpp`
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! Authors: Steve Lhomme <robux4@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ============================================================================
// Constants & Vendor / Format Identifiers
// ============================================================================

pub const DXGI_MAX_SHADER_VIEW: usize = 4;
pub const DXGI_MAX_RENDER_TARGET: usize = 2;
pub const KNOWN_DXGI_INDEX: usize = 0;
pub const PICTURE_PLANE_MAX: usize = 5;

pub const GPU_MANUFACTURER_AMD: u32 = 0x1002;
pub const GPU_MANUFACTURER_NVIDIA: u32 = 0x10DE;
pub const GPU_MANUFACTURER_VIA: u32 = 0x1106;
pub const GPU_MANUFACTURER_INTEL: u32 = 0x8086;
pub const GPU_MANUFACTURER_S3: u32 = 0x5333;
pub const GPU_MANUFACTURER_QUALCOMM: u32 = 0x4D4F_4351;
pub const GPU_MANUFACTURER_MICROSOFT: u32 = 0x1414;
pub const GPU_MANUFACTURER_MTGPU: u32 = 0x1ED5;

pub const DXGI_RGB_FORMAT: u32 = 1 << 0;
pub const DXGI_YUV_FORMAT: u32 = 1 << 1;

pub const DXGI_CHROMA_CPU: u32 = 1;
pub const DXGI_CHROMA_GPU: u32 = 2;

pub const D3D11_SDK_VERSION: u32 = 7;

// D3D11 format support flags (`D3D11_FORMAT_SUPPORT`)
pub const D3D11_FORMAT_SUPPORT_TEXTURE2D: u32 = 0x0000_0020;
pub const D3D11_FORMAT_SUPPORT_SHADER_LOAD: u32 = 0x0000_2000;
pub const D3D11_FORMAT_SUPPORT_SHADER_SAMPLE: u32 = 0x0000_4000;
pub const D3D11_FORMAT_SUPPORT_RENDER_TARGET: u32 = 0x0002_0000;
pub const D3D11_FORMAT_SUPPORT_DECODER_OUTPUT: u32 = 0x8000_0000;

// D3D11 bind flags (`D3D11_BIND_FLAG`)
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x0000_0008;
pub const D3D11_BIND_RENDER_TARGET: u32 = 0x0000_0020;

// D3D11 CPU access flags (`D3D11_CPU_ACCESS_FLAG`)
pub const D3D11_CPU_ACCESS_WRITE: u32 = 0x0001_0000;

// D3D11 resource misc flags (`D3D11_RESOURCE_MISC_FLAG`)
pub const D3D11_RESOURCE_MISC_SHARED: u32 = 0x0000_0002;
pub const D3D11_RESOURCE_MISC_SHARED_NTHANDLE: u32 = 0x0000_0800;

// D3D11 device creation flags (`D3D11_CREATE_DEVICE_FLAG`)
pub const D3D11_CREATE_DEVICE_DEBUG: u32 = 0x0000_0002;
pub const D3D11_CREATE_DEVICE_VIDEO_SUPPORT: u32 = 0x0000_0800;

// DXGI shared resource access flags
pub const DXGI_SHARED_RESOURCE_READ: u32 = 0x8000_0000;
pub const DXGI_SHARED_RESOURCE_WRITE: u32 = 0x0000_0001;

// VLC FourCC codes used by D3D11 / DXGI format helpers
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRA");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"R10L");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");

const TEST_TEX_WIDTH: u32 = 176;
const TEST_TEX_HEIGHT: u32 = 144;

// ============================================================================
// DXGI / D3D11 Enums & Core Structures
// ============================================================================

/// Subset of `DXGI_FORMAT` used in VLC D3D11 format probing and texture allocation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DxgiFormat {
    #[default]
    Unknown = 0,
    R16G16B16A16Float = 10,
    R16G16B16A16Unorm = 11,
    R10G10B10A2Unorm = 24,
    R8G8B8A8Unorm = 28,
    R8G8B8A8UnormSrgb = 29,
    R16G16Unorm = 35,
    R8G8Unorm = 49,
    R16Unorm = 56,
    R8Unorm = 61,
    B5G6R5Unorm = 85,
    B8G8R8A8Unorm = 87,
    B8G8R8X8Unorm = 88,
    B8G8R8A8UnormSrgb = 91,
    Ayuv = 100,
    Y410 = 101,
    Y416 = 102,
    Nv12 = 103,
    P010 = 104,
    P016 = 105,
    Format420Opaque = 106,
    Yuy2 = 107,
    Y210 = 108,
    Nv11 = 110,
    Ai44 = 111,
    P8 = 113,
    A8P8 = 114,
}

/// `D3D_FEATURE_LEVEL` constants ordered highest-to-lowest as tried by `CreateDevice`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u32)]
pub enum D3dFeatureLevel {
    Level9_1 = 0x9100,
    Level9_2 = 0x9200,
    Level9_3 = 0x9300,
    Level10_0 = 0xA000,
    Level10_1 = 0xA100,
    Level11_0 = 0xB000,
    Level11_1 = 0xB100,
}

pub const D3D11_FEATURE_LEVELS: [D3dFeatureLevel; 7] = [
    D3dFeatureLevel::Level11_1,
    D3dFeatureLevel::Level11_0,
    D3dFeatureLevel::Level10_1,
    D3dFeatureLevel::Level10_0,
    D3dFeatureLevel::Level9_3,
    D3dFeatureLevel::Level9_2,
    D3dFeatureLevel::Level9_1,
];

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3dDriverType {
    Unknown,
    Hardware,
    Reference,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum D3d11Usage {
    #[default]
    Default = 0,
    Dynamic = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3d11SrvDimension {
    Texture2D,
    Texture2DArray,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum D3d11Map {
    WriteDiscard = 4,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum LibvlcVideoEngine {
    #[default]
    Disable = 0,
    Opengl = 1,
    Opengles = 2,
    D3d11 = 3,
    D3d9 = 4,
    Anativewindow = 5,
}

/// WDDM driver version tuple (`struct wddm_version`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WddmVersion {
    pub wddm: i32,
    pub d3d_features: i32,
    pub revision: i32,
    pub build: i32,
}

/// `DXGI_ADAPTER_DESC` subset used by D3D11 format and driver checks.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DxgiAdapterDesc {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
}

/// `d3d_format_t` describing a DXGI / VLC chroma mapping.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: DxgiFormat,
    pub sample_count: u32,
    pub usage: D3d11Usage,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d11ShaderResourceViewDesc {
    pub format: DxgiFormat,
    pub view_dimension: D3d11SrvDimension,
    pub mip_levels: u32,
    pub array_size: u32,
    pub first_array_slice: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d11MappedSubresource {
    pub row_pitch: u32,
    pub depth_pitch: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ChromaPlaneDesc {
    pub w: VlcRational,
    pub h: VlcRational,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcChromaDescription {
    pub plane_count: usize,
    pub p: [ChromaPlaneDesc; PICTURE_PLANE_MAX],
    pub pixel_size: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaneInfo {
    pub i_lines: u32,
    pub i_visible_lines: u32,
    pub i_pitch: u32,
    pub i_visible_pitch: u32,
    pub i_pixel_pitch: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
}

// ============================================================================
// Pure-Rust D3D11 / DXGI / WMI Device & Resource Abstraction
// ============================================================================

static NEXT_RESOURCE_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_RESOURCE_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone)]
pub struct D3d11Texture2D {
    pub id: u64,
    pub desc: D3d11Texture2dDesc,
    pub shared_handle: Option<u64>,
}

impl D3d11Texture2D {
    pub fn get_desc(&self) -> D3d11Texture2dDesc {
        self.desc
    }

    pub fn create_shared_handle(&self, _access_flags: u32) -> VlcResult<u64> {
        if (self.desc.misc_flags & D3D11_RESOURCE_MISC_SHARED_NTHANDLE) == 0
            && (self.desc.misc_flags & D3D11_RESOURCE_MISC_SHARED) == 0
        {
            return Err(VlcError::Unsupported(
                "texture was not created with shared misc flags".into(),
            ));
        }
        Ok(self.shared_handle.unwrap_or(self.id | 0x8000_0000))
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11ShaderResourceView {
    pub id: u64,
    pub texture_id: u64,
    pub desc: D3d11ShaderResourceViewDesc,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoProcessorInputView {
    pub id: u64,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct D3d11VideoProcessorOutputView {
    pub id: u64,
}

/// Trait abstracting a D3D11 / DXGI adapter + device + context + optional WMI lookup
/// so pure-Rust callers and tests can inspect or simulate hardware behavior cleanly.
pub trait D3d11AdapterBackend: Send + Sync + std::fmt::Debug {
    fn adapter_desc(&self) -> DxgiAdapterDesc;
    fn check_interface_support(&self) -> Option<u64>;
    fn wmi_driver_version(&self, _wql_query: &str) -> Option<String> {
        None
    }
    fn max_feature_level(&self) -> D3dFeatureLevel {
        D3dFeatureLevel::Level11_1
    }
    fn supported_format_flags(&self, format: DxgiFormat) -> u32;
    fn create_texture_2d(
        &self,
        desc: &D3d11Texture2dDesc,
    ) -> VlcResult<D3d11Texture2D> {
        Ok(D3d11Texture2D {
            id: next_id(),
            desc: *desc,
            shared_handle: None,
        })
    }
    fn create_shader_resource_view(
        &self,
        texture: &D3d11Texture2D,
        desc: &D3d11ShaderResourceViewDesc,
    ) -> VlcResult<D3d11ShaderResourceView> {
        if desc.format == DxgiFormat::Unknown {
            return Err(VlcError::InvalidArg(
                "cannot create SRV for DXGI_FORMAT_UNKNOWN".into(),
            ));
        }
        Ok(D3d11ShaderResourceView {
            id: next_id(),
            texture_id: texture.id,
            desc: *desc,
        })
    }
    fn map_texture(
        &self,
        texture: &D3d11Texture2D,
        _subresource: u32,
        _map_type: D3d11Map,
    ) -> VlcResult<D3d11MappedSubresource> {
        let bpp = match texture.desc.format {
            DxgiFormat::Yuy2 => 2,
            DxgiFormat::B5G6R5Unorm => 2,
            DxgiFormat::R8Unorm | DxgiFormat::Nv12 => 1,
            DxgiFormat::R16Unorm | DxgiFormat::P010 => 2,
            _ => 4,
        };
        Ok(D3d11MappedSubresource {
            row_pitch: texture.desc.width.saturating_mul(bpp),
            depth_pitch: texture
                .desc
                .width
                .saturating_mul(bpp)
                .saturating_mul(texture.desc.height),
        })
    }
}

/// Default software/simulated D3D11 backend suitable for deterministic testing and inspection.
#[derive(Debug, Clone)]
pub struct DefaultD3d11Backend {
    pub adapter_desc: DxgiAdapterDesc,
    pub interface_version: Option<u64>,
    pub wmi_version: Option<String>,
    pub feature_level: D3dFeatureLevel,
    pub default_support: u32,
    pub unsupported_formats: Vec<DxgiFormat>,
    pub override_yuy2_pitch: Option<u32>,
}

impl Default for DefaultD3d11Backend {
    fn default() -> Self {
        Self {
            adapter_desc: DxgiAdapterDesc {
                description: "Pure-Rust D3D11 Adapter".into(),
                vendor_id: GPU_MANUFACTURER_INTEL,
                device_id: 0x5912,
                sub_sys_id: 0,
                revision: 4,
            },
            interface_version: Some(pack_driver_version(27, 20, 100, 8681)),
            wmi_version: None,
            feature_level: D3dFeatureLevel::Level11_1,
            default_support: D3D11_FORMAT_SUPPORT_TEXTURE2D
                | D3D11_FORMAT_SUPPORT_SHADER_LOAD
                | D3D11_FORMAT_SUPPORT_SHADER_SAMPLE
                | D3D11_FORMAT_SUPPORT_RENDER_TARGET
                | D3D11_FORMAT_SUPPORT_DECODER_OUTPUT,
            unsupported_formats: Vec::new(),
            override_yuy2_pitch: None,
        }
    }
}

impl D3d11AdapterBackend for DefaultD3d11Backend {
    fn adapter_desc(&self) -> DxgiAdapterDesc {
        self.adapter_desc.clone()
    }

    fn check_interface_support(&self) -> Option<u64> {
        self.interface_version
    }

    fn wmi_driver_version(&self, _wql_query: &str) -> Option<String> {
        self.wmi_version.clone()
    }

    fn max_feature_level(&self) -> D3dFeatureLevel {
        self.feature_level
    }

    fn supported_format_flags(&self, format: DxgiFormat) -> u32 {
        if format == DxgiFormat::Unknown || self.unsupported_formats.contains(&format) {
            0
        } else {
            self.default_support
        }
    }

    fn map_texture(
        &self,
        texture: &D3d11Texture2D,
        _subresource: u32,
        _map_type: D3d11Map,
    ) -> VlcResult<D3d11MappedSubresource> {
        if texture.desc.format == DxgiFormat::Yuy2 {
            if let Some(pitch) = self.override_yuy2_pitch {
                return Ok(D3d11MappedSubresource {
                    row_pitch: pitch,
                    depth_pitch: pitch.saturating_mul(texture.desc.height),
                });
            }
        }
        let bpp = match texture.desc.format {
            DxgiFormat::Yuy2 | DxgiFormat::B5G6R5Unorm | DxgiFormat::R16Unorm | DxgiFormat::P010 => 2,
            DxgiFormat::R8Unorm | DxgiFormat::Nv12 => 1,
            _ => 4,
        };
        Ok(D3d11MappedSubresource {
            row_pitch: texture.desc.width.saturating_mul(bpp),
            depth_pitch: texture
                .desc
                .width
                .saturating_mul(bpp)
                .saturating_mul(texture.desc.height),
        })
    }
}

/// Non-blocking context mutex representation matching `HANDLE context_mutex`.
#[derive(Debug, Default)]
pub struct ContextMutex {
    pub locked: AtomicBool,
}

impl ContextMutex {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            locked: AtomicBool::new(false),
        })
    }
}

/// `ID3D11Device` safe handle.
#[derive(Debug)]
pub struct D3d11DeviceHandle {
    pub backend: Arc<dyn D3d11AdapterBackend>,
    pub creation_flags: u32,
    pub feature_level: D3dFeatureLevel,
    pub live_textures: AtomicU64,
    pub live_srvs: AtomicU64,
}

impl D3d11DeviceHandle {
    pub fn new(
        backend: Arc<dyn D3d11AdapterBackend>,
        creation_flags: u32,
        feature_level: D3dFeatureLevel,
    ) -> Arc<Self> {
        Arc::new(Self {
            backend,
            creation_flags,
            feature_level,
            live_textures: AtomicU64::new(0),
            live_srvs: AtomicU64::new(0),
        })
    }

    pub fn get_creation_flags(&self) -> u32 {
        self.creation_flags
    }

    pub fn get_feature_level(&self) -> D3dFeatureLevel {
        self.feature_level
    }

    pub fn check_format_support(&self, format: DxgiFormat) -> VlcResult<u32> {
        if format == DxgiFormat::Unknown {
            return Err(VlcError::InvalidArg("DXGI_FORMAT_UNKNOWN".into()));
        }
        Ok(self.backend.supported_format_flags(format))
    }

    pub fn create_texture_2d(&self, desc: &D3d11Texture2dDesc) -> VlcResult<Arc<D3d11Texture2D>> {
        let tex = self.backend.create_texture_2d(desc)?;
        self.live_textures.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(tex))
    }

    pub fn create_shader_resource_view(
        &self,
        texture: &D3d11Texture2D,
        desc: &D3d11ShaderResourceViewDesc,
    ) -> VlcResult<Arc<D3d11ShaderResourceView>> {
        let srv = self.backend.create_shader_resource_view(texture, desc)?;
        self.live_srvs.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(srv))
    }

    pub fn adapter(&self) -> Arc<dyn D3d11AdapterBackend> {
        Arc::clone(&self.backend)
    }
}

/// `ID3D11DeviceContext` safe handle.
#[derive(Debug)]
pub struct D3d11DeviceContextHandle {
    pub device: Arc<D3d11DeviceHandle>,
    pub flush_count: AtomicU64,
}

impl D3d11DeviceContextHandle {
    pub fn new(device: Arc<D3d11DeviceHandle>) -> Arc<Self> {
        Arc::new(Self {
            device,
            flush_count: AtomicU64::new(0),
        })
    }

    pub fn get_device(&self) -> Arc<D3d11DeviceHandle> {
        Arc::clone(&self.device)
    }

    pub fn flush(&self) {
        self.flush_count.fetch_add(1, Ordering::Relaxed);
    }

    pub fn map(
        &self,
        texture: &D3d11Texture2D,
        subresource: u32,
        map_type: D3d11Map,
    ) -> VlcResult<D3d11MappedSubresource> {
        self.device.backend.map_texture(texture, subresource, map_type)
    }

    pub fn unmap(&self, _texture: &D3d11Texture2D, _subresource: u32) {}
}

/// `d3d11_device_t`
#[derive(Debug, Clone)]
pub struct D3d11Device {
    pub d3ddevice: Option<Arc<D3d11DeviceHandle>>,
    pub d3dcontext: Option<Arc<D3d11DeviceContextHandle>>,
    pub mutex_owner: bool,
    pub context_mutex: Option<Arc<ContextMutex>>,
    pub wddm: WddmVersion,
    pub feature_level: D3dFeatureLevel,
    pub adapter_desc: DxgiAdapterDesc,
}

impl Default for D3d11Device {
    fn default() -> Self {
        Self {
            d3ddevice: None,
            d3dcontext: None,
            mutex_owner: false,
            context_mutex: None,
            wddm: WddmVersion::default(),
            feature_level: D3dFeatureLevel::Level11_0,
            adapter_desc: DxgiAdapterDesc::default(),
        }
    }
}

/// `picture_sys_d3d11_t`
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d11 {
    pub texture: [Option<Arc<D3d11Texture2D>>; DXGI_MAX_SHADER_VIEW],
    pub slice_index: u32,
    pub processor_input: Option<Arc<D3d11VideoProcessorInputView>>,
    pub processor_output: Option<Arc<D3d11VideoProcessorOutputView>>,
    pub render_src: [Option<Arc<D3d11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW],
    pub shared_handle: Option<u64>,
    pub own_handle: bool,
}

#[derive(Debug, Clone)]
pub struct D3d11VideoContext {
    pub format: DxgiFormat,
    pub secondary: DxgiFormat,
}

#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    pub dec_dev: Arc<Mutex<D3d11DecoderDevice>>,
    pub priv_data: D3d11VideoContext,
}

#[derive(Debug, Clone)]
pub struct D3d11PicContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub picsys: PictureSysD3d11,
}

#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: [PlaneInfo; PICTURE_PLANE_MAX],
    pub context: Option<D3d11PicContext>,
}

/// Optional DXGI debug live-object tracking handle (`dxgi_debug_handle_t`).
#[derive(Debug, Default)]
pub struct DxgiDebugHandle {
    pub initialized: bool,
    pub debugger_present: bool,
    pub logged_reports: Vec<String>,
}

impl DxgiDebugHandle {
    pub fn init(&mut self, debugger_present: bool) {
        self.debugger_present = debugger_present;
        self.initialized = debugger_present;
    }

    pub fn release(&mut self) {
        self.initialized = false;
    }

    pub fn log_resource(&mut self, d3d_dev: &D3d11Device) {
        if self.initialized {
            let (tex, srv) = match &d3d_dev.d3ddevice {
                Some(dev) => (
                    dev.live_textures.load(Ordering::Relaxed),
                    dev.live_srvs.load(Ordering::Relaxed),
                ),
                None => (0, 0),
            };
            self.logged_reports.push(format!(
                "DXGI_DEBUG_ALL: live_textures={tex}, live_srvs={srv}"
            ));
        }
    }
}

pub type ExternalCleanupCb = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct ExternalDeviceCallbacks {
    pub device_context: Option<Arc<D3d11DeviceContextHandle>>,
    pub context_mutex: Option<Arc<ContextMutex>>,
    pub cleanup_cb: Option<ExternalCleanupCb>,
}

impl std::fmt::Debug for ExternalDeviceCallbacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExternalDeviceCallbacks")
            .field("has_device_context", &self.device_context.is_some())
            .field("has_context_mutex", &self.context_mutex.is_some())
            .field("has_cleanup_cb", &self.cleanup_cb.is_some())
            .finish()
    }
}

/// `d3d11_decoder_device_t` + internal `d3d11_decoder_device` wrapper.
#[derive(Default)]
pub struct D3d11DecoderDevice {
    pub external_cleanup: Option<ExternalCleanupCb>,
    pub dxgi_debug: DxgiDebugHandle,
    pub d3d_dev: D3d11Device,
}

impl std::fmt::Debug for D3d11DecoderDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("D3d11DecoderDevice")
            .field("has_external_cleanup", &self.external_cleanup.is_some())
            .field("dxgi_debug", &self.dxgi_debug)
            .field("d3d_dev", &self.d3d_dev)
            .finish()
    }
}

/// VLC object / config context passed into D3D11 device & format helpers.
#[derive(Debug, Clone)]
pub struct VlcObjectContext {
    pub force: bool,
    pub is_win81_or_greater: bool,
    pub is_uap: bool,
    pub debugger_present: bool,
    pub engine_type: LibvlcVideoEngine,
    pub external_setup: Option<ExternalDeviceCallbacks>,
    pub logs: Vec<String>,
}

impl Default for VlcObjectContext {
    fn default() -> Self {
        Self {
            force: false,
            is_win81_or_greater: true,
            is_uap: false,
            debugger_present: false,
            engine_type: LibvlcVideoEngine::D3d11,
            external_setup: None,
            logs: Vec::new(),
        }
    }
}

impl VlcObjectContext {
    fn log(&mut self, level: &str, msg: impl Into<String>) {
        self.logs.push(format!("[{level}] {}", msg.into()));
    }
}

// ============================================================================
// DXGI Format Table & Chroma Metadata Helpers (self-contained from dxgi_fmt.c)
// ============================================================================

pub static DXGI_RENDER_FORMATS: &[D3dFormat] = &[
    D3dFormat {
        name: "NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_NV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_NV12",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_NV12A",
        format_texture: DxgiFormat::Nv12,
        alpha_texture: DxgiFormat::Nv12,
        fourcc: VLC_CODEC_D3D11_OPAQUE_ALPHA,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8G8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_P010,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16G16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_P010",
        format_texture: DxgiFormat::P010,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16G16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUYV,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_YUY2",
        format_texture: DxgiFormat::Yuy2,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_Y210",
        format_texture: DxgiFormat::Y210,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16G16B16A16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_Y410",
        format_texture: DxgiFormat::Y410,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_10B,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R10G10B10A2Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I420",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I420,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "YV12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YV12,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I420_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I420_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I40A",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUV420A,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
        ],
    },
    D3dFormat {
        name: "I422_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I422_10L,
        bits_per_channel: 10,
        width_denominator: 2,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "YUVA",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_YUVA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
        ],
    },
    D3dFormat {
        name: "I444",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::R8Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I444_10",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_10L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 6,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I444_12",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_12L,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1 << 4,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I444_16",
        format_texture: DxgiFormat::Unknown,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_I444_16L,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::R16Unorm,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "B8G8R8A8",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::B8G8R8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_BGRA",
        format_texture: DxgiFormat::B8G8R8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_BGRA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::B8G8R8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "R8G8B8A8",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_RGBA",
        format_texture: DxgiFormat::R8G8B8A8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "R8G8B8X8",
        format_texture: DxgiFormat::B8G8R8X8Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_BGRX,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::B8G8R8X8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "RGBA64",
        format_texture: DxgiFormat::R16G16B16A16Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA64,
        bits_per_channel: 16,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 16,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R16G16B16A16Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "RGB10A2",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGBA10LE,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R10G10B10A2Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "VA_RGB10",
        format_texture: DxgiFormat::R10G10B10A2Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE_RGBA,
        bits_per_channel: 10,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 2,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R10G10B10A2Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "AYUV",
        format_texture: DxgiFormat::Ayuv,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_VUYA,
        bits_per_channel: 8,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 8,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::R8G8B8A8Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "B5G6R5",
        format_texture: DxgiFormat::B5G6R5Unorm,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_RGB565LE,
        bits_per_channel: 5,
        width_denominator: 1,
        height_denominator: 1,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::B5G6R5Unorm,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
    D3dFormat {
        name: "I420_OPAQUE",
        format_texture: DxgiFormat::Format420Opaque,
        alpha_texture: DxgiFormat::Unknown,
        fourcc: VLC_CODEC_D3D11_OPAQUE,
        bits_per_channel: 8,
        width_denominator: 2,
        height_denominator: 2,
        bits_for_alpha: 0,
        resource_factor: 1,
        resource_format: [
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
            DxgiFormat::Unknown,
        ],
    },
];

pub fn dxgi_get_render_format_list() -> &'static [D3dFormat] {
    DXGI_RENDER_FORMATS
}

pub fn dxgi_format_to_str(format: DxgiFormat) -> &'static str {
    match format {
        DxgiFormat::Nv12 => "NV12",
        DxgiFormat::Format420Opaque => "I420_OPAQUE",
        DxgiFormat::R8G8B8A8Unorm => "RGBA",
        DxgiFormat::R8G8B8A8UnormSrgb => "RGBA_SRGB",
        DxgiFormat::B8G8R8X8Unorm => "BGRX",
        DxgiFormat::B8G8R8A8Unorm => "BGRA",
        DxgiFormat::B8G8R8A8UnormSrgb => "BGRA_SRGB",
        DxgiFormat::Ayuv => "AYUV",
        DxgiFormat::Yuy2 => "YUY2",
        DxgiFormat::Ai44 => "AI44",
        DxgiFormat::P8 => "P8",
        DxgiFormat::A8P8 => "A8P8",
        DxgiFormat::B5G6R5Unorm => "B5G6R5",
        DxgiFormat::Y416 => "Y416",
        DxgiFormat::P010 => "P010",
        DxgiFormat::P016 => "P016",
        DxgiFormat::Y210 => "Y210",
        DxgiFormat::Y410 => "Y410",
        DxgiFormat::Nv11 => "NV11",
        DxgiFormat::R10G10B10A2Unorm => "RGB10A2",
        DxgiFormat::R16G16B16A16Unorm => "RGB16",
        DxgiFormat::R16G16B16A16Float => "RGB16_FLOAT",
        DxgiFormat::R8Unorm => "R8_UNORM",
        DxgiFormat::R8G8Unorm => "R8G8_UNORM",
        DxgiFormat::R16Unorm => "R16_UNORM",
        DxgiFormat::R16G16Unorm => "R16G16_UNORM",
        DxgiFormat::Unknown => "UNKNOWN",
    }
}

pub fn dxgi_vendor_str(gpu_vendor: u32) -> &'static str {
    match gpu_vendor {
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

pub fn is_d3d11_opaque(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_D3D11_OPAQUE
        || chroma == VLC_CODEC_D3D11_OPAQUE_10B
        || chroma == VLC_CODEC_D3D11_OPAQUE_RGBA
        || chroma == VLC_CODEC_D3D11_OPAQUE_BGRA
        || chroma == VLC_CODEC_D3D11_OPAQUE_ALPHA
}

pub fn vlc_fourcc_is_yuv(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_D3D11_OPAQUE
        || chroma == VLC_CODEC_D3D11_OPAQUE_10B
        || chroma == VLC_CODEC_D3D11_OPAQUE_ALPHA
        || chroma == VLC_CODEC_NV12
        || chroma == VLC_CODEC_P010
        || chroma == VLC_CODEC_P016
        || chroma == VLC_CODEC_YUYV
        || chroma == VLC_CODEC_Y210
        || chroma == VLC_CODEC_Y410
        || chroma == VLC_CODEC_VUYA
        || chroma == VLC_CODEC_I420
        || chroma == VLC_CODEC_YV12
        || chroma == VLC_CODEC_I420_10L
        || chroma == VLC_CODEC_YUV420A
        || chroma == VLC_CODEC_I422_10L
        || chroma == VLC_CODEC_YUVA
        || chroma == VLC_CODEC_I444
        || chroma == VLC_CODEC_I444_10L
        || chroma == VLC_CODEC_I444_12L
        || chroma == VLC_CODEC_I444_16L
}

fn plane_desc(wn: u32, wd: u32, hn: u32, hd: u32) -> ChromaPlaneDesc {
    ChromaPlaneDesc {
        w: VlcRational::new(wn, wd),
        h: VlcRational::new(hn, hd),
    }
}

pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<VlcChromaDescription> {
    let mut desc = VlcChromaDescription::default();
    if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        desc.plane_count = 3;
        desc.pixel_size = 1;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 2, 1, 2);
        desc.p[2] = plane_desc(1, 2, 1, 2);
        Some(desc)
    } else if chroma == VLC_CODEC_I420_10L {
        desc.plane_count = 3;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 2, 1, 2);
        desc.p[2] = plane_desc(1, 2, 1, 2);
        Some(desc)
    } else if chroma == VLC_CODEC_YUV420A {
        desc.plane_count = 4;
        desc.pixel_size = 1;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 2, 1, 2);
        desc.p[2] = plane_desc(1, 2, 1, 2);
        desc.p[3] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_I422_10L {
        desc.plane_count = 3;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 2, 1, 1);
        desc.p[2] = plane_desc(1, 2, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_YUVA {
        desc.plane_count = 4;
        desc.pixel_size = 1;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 1, 1, 1);
        desc.p[2] = plane_desc(1, 1, 1, 1);
        desc.p[3] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_I444 {
        desc.plane_count = 3;
        desc.pixel_size = 1;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 1, 1, 1);
        desc.p[2] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_I444_10L
        || chroma == VLC_CODEC_I444_12L
        || chroma == VLC_CODEC_I444_16L
    {
        desc.plane_count = 3;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 1, 1, 1);
        desc.p[2] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_NV12 {
        desc.plane_count = 2;
        desc.pixel_size = 1;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 1, 1, 2);
        Some(desc)
    } else if chroma == VLC_CODEC_P010 || chroma == VLC_CODEC_P016 {
        desc.plane_count = 2;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        desc.p[1] = plane_desc(1, 1, 1, 2);
        Some(desc)
    } else if chroma == VLC_CODEC_YUYV {
        desc.plane_count = 1;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_BGRA
        || chroma == VLC_CODEC_RGBA
        || chroma == VLC_CODEC_BGRX
        || chroma == VLC_CODEC_VUYA
        || chroma == VLC_CODEC_RGBA10LE
        || chroma == VLC_CODEC_Y210
        || chroma == VLC_CODEC_Y410
    {
        desc.plane_count = 1;
        desc.pixel_size = 4;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_RGBA64 {
        desc.plane_count = 1;
        desc.pixel_size = 8;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if chroma == VLC_CODEC_RGB565LE {
        desc.plane_count = 1;
        desc.pixel_size = 2;
        desc.p[0] = plane_desc(1, 1, 1, 1);
        Some(desc)
    } else if is_d3d11_opaque(chroma) {
        desc.plane_count = 0;
        desc.pixel_size = 0;
        Some(desc)
    } else {
        None
    }
}

pub fn d3d11_render_format(
    opaque: DxgiFormat,
    alpha: DxgiFormat,
    gpu_based: bool,
) -> Option<&'static D3dFormat> {
    DXGI_RENDER_FORMATS
        .iter()
        .find(|output_format| {
            output_format.format_texture == opaque
                && output_format.alpha_texture == alpha
                && is_d3d11_opaque(output_format.fourcc) == gpu_based
        })
}

// ============================================================================
// Ported D3D11 Functions from `d3d11_fmt.cpp`
// ============================================================================

/// Returns `&PictureSysD3d11` attached to `pic->context` (`ActiveD3D11PictureSys`).
pub fn active_d3d11_picture_sys(pic: &Picture) -> VlcResult<&PictureSysD3d11> {
    pic.context
        .as_ref()
        .map(|ctx| &ctx.picsys)
        .ok_or_else(|| VlcError::InvalidArg("picture has no D3D11 context".into()))
}

pub fn active_d3d11_picture_sys_mut(pic: &mut Picture) -> VlcResult<&mut PictureSysD3d11> {
    pic.context
        .as_mut()
        .map(|ctx| &mut ctx.picsys)
        .ok_or_else(|| VlcError::InvalidArg("picture has no D3D11 context".into()))
}

/// Increments COM-equivalent reference counts on all views/textures (`AcquireD3D11PictureSys`).
pub fn acquire_d3d11_picture_sys(p_sys: &PictureSysD3d11) -> PictureSysD3d11 {
    p_sys.clone()
}

/// Releases all texture/view references held by `p_sys` (`ReleaseD3D11PictureSys`).
pub fn release_d3d11_picture_sys(p_sys: &mut PictureSysD3d11) {
    for i in 0..DXGI_MAX_SHADER_VIEW {
        p_sys.render_src[i] = None;
        p_sys.texture[i] = None;
    }
    p_sys.processor_input = None;
    p_sys.processor_output = None;
}

/// Maps texture planes to shader resource views (`D3D11_AllocateResourceView`).
pub fn d3d11_allocate_resource_view(
    obj: &mut VlcObjectContext,
    d3ddevice: &D3d11DeviceHandle,
    format: &D3dFormat,
    p_texture: &[Option<Arc<D3d11Texture2D>>; DXGI_MAX_SHADER_VIEW],
    slice_index: u32,
    render_src: &mut [Option<Arc<D3d11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW],
) -> VlcResult<()> {
    let tex0 = p_texture[0]
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("p_texture[0] is None".into()))?;
    let tex_desc = tex0.get_desc();
    if (tex_desc.bind_flags & D3D11_BIND_SHADER_RESOURCE) == 0 {
        return Err(VlcError::InvalidArg(
            "texture missing D3D11_BIND_SHADER_RESOURCE".into(),
        ));
    }

    let (view_dimension, mip_levels, array_size, first_array_slice) = if tex_desc.array_size == 1 {
        (D3d11SrvDimension::Texture2D, 1, 0, 0)
    } else {
        if slice_index >= tex_desc.array_size {
            return Err(VlcError::InvalidArg(format!(
                "slice_index {slice_index} >= array_size {}",
                tex_desc.array_size
            )));
        }
        (
            D3d11SrvDimension::Texture2DArray,
            u32::MAX,
            1,
            slice_index,
        )
    };

    let mut created_up_to = 0usize;
    for i in 0..DXGI_MAX_SHADER_VIEW {
        let fmt = format.resource_format[i];
        if fmt == DxgiFormat::Unknown {
            render_src[i] = None;
            created_up_to = i + 1;
        } else {
            let tex = match p_texture[i].as_ref() {
                Some(t) => t,
                None => {
                    obj.log(
                        "error",
                        format!("Missing texture plane {i} for slice {slice_index}"),
                    );
                    break;
                }
            };
            let resview_desc = D3d11ShaderResourceViewDesc {
                format: fmt,
                view_dimension,
                mip_levels,
                array_size,
                first_array_slice,
            };
            match d3ddevice.create_shader_resource_view(tex, &resview_desc) {
                Ok(srv) => {
                    render_src[i] = Some(srv);
                    created_up_to = i + 1;
                }
                Err(err) => {
                    obj.log(
                        "error",
                        format!(
                            "Could not Create the Texture ResourceView {i} slice {slice_index}. ({err})"
                        ),
                    );
                    break;
                }
            }
        }
    }

    if created_up_to != DXGI_MAX_SHADER_VIEW {
        for slot in render_src.iter_mut().take(created_up_to) {
            *slot = None;
        }
        return Err(VlcError::Generic(
            "failed to allocate all shader resource views".into(),
        ));
    }

    Ok(())
}

/// Packs `(wddm, d3d_features, revision, build)` into a 64-bit `LARGE_INTEGER`-compatible value.
pub const fn pack_driver_version(wddm: i32, d3d_features: i32, revision: i32, build: i32) -> u64 {
    let high_part = ((wddm as u16 as u32) << 16) | (d3d_features as u16 as u32);
    let low_part = ((revision as u16 as u32) << 16) | (build as u16 as u32);
    ((high_part as u64) << 32) | (low_part as u64)
}

/// Formats the WMI query used by `D3D11_GetSystemDriver`.
pub fn format_win32_video_controller_query(desc: &DxgiAdapterDesc) -> String {
    format!(
        "SELECT * FROM Win32_VideoController WHERE PNPDeviceID LIKE 'PCI\\\\VEN_{:04X}&DEV_{:04X}&SUBSYS_{:08X}&REV_{:02X}%'",
        desc.vendor_id, desc.device_id, desc.sub_sys_id, desc.revision
    )
}

/// Parses a `DriverVersion` string `"wddm.d3d_features.revision.build"` into packed 64-bit form.
pub fn parse_driver_version_str(version_str: &str) -> Option<u64> {
    let mut parts = version_str.trim().split('.');
    let wddm: i32 = parts.next()?.parse().ok()?;
    let d3d_features: i32 = parts.next()?.parse().ok()?;
    let revision: i32 = parts.next()?.parse().ok()?;
    let build: i32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(pack_driver_version(wddm, d3d_features, revision, build))
}

fn d3d11_get_system_driver(
    obj: &mut VlcObjectContext,
    d3d_dev: &D3d11Device,
    adapter: &dyn D3d11AdapterBackend,
) -> u64 {
    let query = format_win32_video_controller_query(&d3d_dev.adapter_desc);
    let Some(driver_str) = adapter.wmi_driver_version(&query) else {
        obj.log("warn", "failed to find the device driver");
        return 0;
    };
    match parse_driver_version_str(&driver_str) {
        Some(packed) => packed,
        None => {
            obj.log(
                "warn",
                format!(
                    "the adapter DriverVersion '{driver_str}' doesn't match the expected format"
                ),
            );
            0
        }
    }
}

/// Extracts WDDM driver version from `CheckInterfaceSupport` or WMI fallback (`D3D11_GetDriverVersion`).
pub fn d3d11_get_driver_version(
    obj: &mut VlcObjectContext,
    d3d_dev: &mut D3d11Device,
    adapter: &dyn D3d11AdapterBackend,
) {
    let mut driver = match adapter.check_interface_support() {
        Some(v) => {
            let high_word = ((v >> 48) & 0xFFFF) as u16;
            if high_word < 23 {
                // Starting with WDDM 2.3 driver versions must be coherent
                obj.log("dbg", format!("unsupported interface version {v:x}"));
                d3d11_get_system_driver(obj, d3d_dev, adapter)
            } else {
                v
            }
        }
        None => {
            obj.log("dbg", "failed to get interface version");
            d3d11_get_system_driver(obj, d3d_dev, adapter)
        }
    };

    if driver == 0 {
        // Keep zeroed WDDM fields as in C `LARGE_INTEGER driver = {}`
        driver = 0;
    }

    let wddm = ((driver >> 48) & 0xFFFF) as i32;
    let d3d_features = ((driver >> 32) & 0xFFFF) as i32;
    let revision = ((driver >> 16) & 0xFFFF) as i32;
    let mut build = (driver & 0xFFFF) as i32;

    obj.log(
        "dbg",
        format!(
            "{} WDDM driver {wddm}.{d3d_features}.{revision}.{build}",
            dxgi_vendor_str(d3d_dev.adapter_desc.vendor_id)
        ),
    );
    if d3d_dev.adapter_desc.vendor_id == GPU_MANUFACTURER_INTEL && revision >= 100 {
        // New Intel driver format
        build += (revision - 100) * 1000;
    }
    d3d_dev.wddm = WddmVersion {
        wddm,
        d3d_features,
        revision,
        build,
    };
}

/// Releases D3D11 device resources and invokes any external cleanup callback (`D3D11_ReleaseDevice`).
pub fn d3d11_release_device(dev_sys: &mut D3d11DecoderDevice) {
    let d3d_dev = &mut dev_sys.d3d_dev;
    if let Some(ctx) = d3d_dev.d3dcontext.take() {
        ctx.flush();
    }
    d3d_dev.d3ddevice = None;
    if d3d_dev.mutex_owner {
        d3d_dev.context_mutex = None;
    }
    if let Some(cb) = dev_sys.external_cleanup.take() {
        cb();
    }
    dev_sys.dxgi_debug.log_resource(&dev_sys.d3d_dev);
    dev_sys.dxgi_debug.release();
}

fn d3d11_create_device_external(
    obj: &mut VlcObjectContext,
    d3d11ctx: Option<Arc<D3d11DeviceContextHandle>>,
    context_lock: Option<Arc<ContextMutex>>,
    out: &mut D3d11Device,
) -> VlcResult<()> {
    let Some(ctx) = d3d11ctx else {
        obj.log("err", "missing external ID3D11DeviceContext");
        return Err(VlcError::InvalidArg(
            "missing external ID3D11DeviceContext".into(),
        ));
    };

    let dev = ctx.get_device();
    if (dev.get_creation_flags() & D3D11_CREATE_DEVICE_VIDEO_SUPPORT) == 0 {
        obj.log("warn", "the provided D3D11 device doesn't support decoding");
    }

    let adapter = d3d11_device_adapter(&dev);
    out.adapter_desc = adapter.adapter_desc();
    out.d3ddevice = Some(Arc::clone(&dev));
    out.d3dcontext = Some(ctx);
    out.feature_level = dev.get_feature_level();

    if let Some(lock) = context_lock {
        out.mutex_owner = false;
        out.context_mutex = Some(lock);
    } else {
        obj.log(
            "warn",
            "external ID3D11DeviceContext mutex not provided, using internal one",
        );
        out.mutex_owner = true;
        out.context_mutex = Some(ContextMutex::new());
    }

    d3d11_get_driver_version(obj, out, adapter.as_ref());
    Ok(())
}

fn create_device(
    obj: &mut VlcObjectContext,
    adapter: Option<Arc<dyn D3d11AdapterBackend>>,
    hw_decoding: bool,
    out: &mut D3d11Device,
) -> VlcResult<()> {
    let mut creation_flags = 0u32;
    if hw_decoding || !obj.force {
        creation_flags |= D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
    }
    if !obj.is_uap && obj.debugger_present {
        creation_flags |= D3D11_CREATE_DEVICE_DEBUG;
    }

    let driver_attempts = [D3dDriverType::Hardware];
    let attempt_count = if adapter.is_some() { 1 } else { driver_attempts.len() };

    let mut last_err = VlcError::Unsupported("D3D11CreateDevice failed".into());
    let mut succeeded = false;

    for attempt_idx in 0..attempt_count {
        let driver_type = if adapter.is_some() {
            D3dDriverType::Unknown
        } else {
            driver_attempts[attempt_idx]
        };

        let chosen_adapter: Arc<dyn D3d11AdapterBackend> = match &adapter {
            Some(a) => Arc::clone(a),
            None => Arc::new(DefaultD3d11Backend::default()),
        };

        let max_level = chosen_adapter.max_feature_level();
        let selected_level = D3D11_FEATURE_LEVELS
            .iter()
            .copied()
            .find(|&lvl| lvl <= max_level);

        let Some(feature_level) = selected_level else {
            last_err = VlcError::Unsupported("no matching D3D feature level".into());
            continue;
        };

        let dev = D3d11DeviceHandle::new(Arc::clone(&chosen_adapter), creation_flags, feature_level);
        let ctx = D3d11DeviceContextHandle::new(Arc::clone(&dev));
        out.d3ddevice = Some(dev);
        out.d3dcontext = Some(ctx);
        out.feature_level = feature_level;

        obj.log(
            "dbg",
            format!(
                "Created the D3D11 device type {:?} level {:x} (flags {:08x}).",
                driver_type, feature_level as u32, creation_flags
            ),
        );

        out.adapter_desc = chosen_adapter.adapter_desc();
        d3d11_get_driver_version(obj, out, chosen_adapter.as_ref());

        // We can work with legacy levels only if forced
        if obj.force || out.feature_level >= D3dFeatureLevel::Level11_0 {
            succeeded = true;
            break;
        }

        obj.log(
            "warn",
            format!("Incompatible feature level {:x}", out.feature_level as u32),
        );
        out.d3dcontext = None;
        out.d3ddevice = None;
        last_err = VlcError::Unsupported("incompatible D3D11 feature level".into());
    }

    if !succeeded {
        return Err(last_err);
    }

    if hw_decoding {
        out.context_mutex = Some(ContextMutex::new());
        out.mutex_owner = true;
    } else {
        out.context_mutex = None;
        out.mutex_owner = false;
    }

    Ok(())
}

/// Creates a `D3d11DecoderDevice` from external callbacks or an adapter (`D3D11_CreateDevice`).
pub fn d3d11_create_device(
    obj: &mut VlcObjectContext,
    adapter: Option<Arc<dyn D3d11AdapterBackend>>,
    hw_decoding: bool,
    forced: bool,
) -> VlcResult<D3d11DecoderDevice> {
    let mut sys = D3d11DecoderDevice::default();
    sys.dxgi_debug.init(obj.debugger_present);

    let res = if let (LibvlcVideoEngine::D3d11, Some(ext)) =
        (obj.engine_type, obj.external_setup.clone())
    {
        sys.external_cleanup = ext.cleanup_cb.clone();
        if ext.device_context.is_none() {
            if let Some(cb) = sys.external_cleanup.take() {
                cb();
            }
            obj.log("err", "Failed to setup external D3D11 device");
            Err(VlcError::Generic("Failed to setup external D3D11 device".into()))
        } else {
            d3d11_create_device_external(obj, ext.device_context, ext.context_mutex, &mut sys.d3d_dev)
        }
    } else if obj.engine_type == LibvlcVideoEngine::Disable
        || obj.engine_type == LibvlcVideoEngine::D3d11
    {
        if !obj.is_uap && !forced && !obj.is_win81_or_greater {
            obj.log("dbg", "D3D11 not forced on Win7/8");
            Err(VlcError::Unsupported("D3D11 not forced on Win7/8".into()))
        } else {
            create_device(obj, adapter, hw_decoding, &mut sys.d3d_dev)
        }
    } else {
        obj.log(
            "dbg",
            format!("Unsupported engine type {:?}", obj.engine_type),
        );
        Err(VlcError::Unsupported("Unsupported video engine type".into()))
    };

    if let Err(err) = res {
        sys.dxgi_debug.log_resource(&sys.d3d_dev);
        sys.dxgi_debug.release();
        return Err(err);
    }

    Ok(sys)
}

pub fn d3d11_device_adapter(d3ddev: &D3d11DeviceHandle) -> Arc<dyn D3d11AdapterBackend> {
    d3ddev.adapter()
}

pub fn is_xbox_hardware(d3ddev: &D3d11Device, is_uap: bool) -> bool {
    if !is_uap {
        return false;
    }
    d3ddev.adapter_desc.vendor_id == 0
        && d3ddev.adapter_desc.device_id == 0
        && d3ddev.adapter_desc.description == "ROOT\\SraKmd\\0000"
}

/// Checks each WDDM version component against `min_ver` (`D3D11CheckDriverVersion`).
pub fn d3d11_check_driver_version(
    d3d_dev: &D3d11Device,
    vendor_id: u32,
    min_ver: &WddmVersion,
) -> VlcResult<()> {
    if vendor_id != 0 && d3d_dev.adapter_desc.vendor_id != vendor_id {
        return Ok(());
    }

    if min_ver.wddm != 0 {
        if d3d_dev.wddm.wddm > min_ver.wddm {
            return Ok(());
        }
        if d3d_dev.wddm.wddm != min_ver.wddm {
            return Err(VlcError::Generic("WDDM version too old".into()));
        }
    }
    if min_ver.d3d_features != 0 {
        if d3d_dev.wddm.d3d_features > min_ver.d3d_features {
            return Ok(());
        }
        if d3d_dev.wddm.d3d_features != min_ver.d3d_features {
            return Err(VlcError::Generic("WDDM d3d_features version too old".into()));
        }
    }
    if min_ver.revision != 0 {
        if d3d_dev.wddm.revision > min_ver.revision {
            return Ok(());
        }
        if d3d_dev.wddm.revision != min_ver.revision {
            return Err(VlcError::Generic("WDDM revision too old".into()));
        }
    }
    if min_ver.build != 0 {
        if d3d_dev.wddm.build > min_ver.build {
            return Ok(());
        }
        if d3d_dev.wddm.build != min_ver.build {
            return Err(VlcError::Generic("WDDM build too old".into()));
        }
    }

    Ok(())
}

/// Tests formats that report support but fail dynamic allocation/mapping or YUY2 pitch (`CanReallyUseFormat`).
fn can_really_use_format(
    obj: &mut VlcObjectContext,
    d3d_dev: &D3d11Device,
    i_chroma: VlcFourcc,
    dxgi: DxgiFormat,
) -> bool {
    if dxgi == DxgiFormat::Unknown {
        return true;
    }
    if is_d3d11_opaque(i_chroma) {
        return true;
    }

    let (Some(device), Some(context)) = (&d3d_dev.d3ddevice, &d3d_dev.d3dcontext) else {
        return false;
    };

    let tex_desc = D3d11Texture2dDesc {
        mip_levels: 1,
        sample_count: 1,
        misc_flags: 0,
        bind_flags: D3D11_BIND_SHADER_RESOURCE,
        usage: D3d11Usage::Dynamic,
        cpu_access_flags: D3D11_CPU_ACCESS_WRITE,
        array_size: 1,
        format: dxgi,
        height: TEST_TEX_HEIGHT,
        width: TEST_TEX_WIDTH,
    };

    let texture = match device.create_texture_2d(&tex_desc) {
        Ok(tex) => tex,
        Err(err) => {
            obj.log(
                "dbg",
                format!(
                    "cannot allocate a writable texture type {}. ({err})",
                    dxgi_format_to_str(dxgi)
                ),
            );
            return false;
        }
    };

    let mapped = match context.map(&texture, 0, D3d11Map::WriteDiscard) {
        Ok(m) => m,
        Err(err) => {
            obj.log(
                "err",
                format!(
                    "The texture type {} cannot be mapped. ({err})",
                    dxgi_format_to_str(dxgi)
                ),
            );
            return false;
        }
    };
    context.unmap(&texture, 0);

    if dxgi == DxgiFormat::Yuy2 {
        let Some(chroma_desc) = vlc_fourcc_get_chroma_description(i_chroma) else {
            obj.log("err", format!("No pixel format for {i_chroma}"));
            return false;
        };
        let den = chroma_desc.p[0].w.den.max(1);
        let expected_pitch =
            tex_desc.width * chroma_desc.p[0].w.num / den * chroma_desc.pixel_size;
        if mapped.row_pitch >= 2 * expected_pitch {
            obj.log(
                "err",
                format!(
                    "Bogus {i_chroma} pitch detected type {}. {} should be {}",
                    dxgi_format_to_str(dxgi),
                    mapped.row_pitch,
                    expected_pitch
                ),
            );
            return false;
        }
    }

    true
}

/// Checks whether the D3D11 device supports `format` with all `support_flags` (`D3D11_DeviceSupportsFormat`).
pub fn d3d11_device_supports_format(
    d3d_dev: &D3d11Device,
    format: DxgiFormat,
    support_flags: u32,
) -> bool {
    let Some(device) = &d3d_dev.d3ddevice else {
        return false;
    };
    match device.check_format_support(format) {
        Ok(i_format_support) => (i_format_support & support_flags) == support_flags,
        Err(_) => false,
    }
}

/// Finds the first matching `D3dFormat` supported by the D3D11 device (`FindD3D11Format`).
#[allow(clippy::too_many_arguments)]
pub fn find_d3d11_format(
    obj: &mut VlcObjectContext,
    d3d_dev: &D3d11Device,
    i_src_chroma: VlcFourcc,
    rgb_yuv: u32,
    bits_per_channel: u8,
    width_denominator: u8,
    height_denominator: u8,
    alpha_bits: i32,
    cpu_gpu: u32,
    mut support_flags: u32,
) -> Option<&'static D3dFormat> {
    support_flags |= D3D11_FORMAT_SUPPORT_TEXTURE2D;
    for output_format in dxgi_get_render_format_list() {
        if i_src_chroma.0 != 0 && i_src_chroma != output_format.fourcc {
            continue;
        }
        if bits_per_channel != 0 && bits_per_channel > output_format.bits_per_channel {
            continue;
        }
        let cpu_gpu_fmt = if is_d3d11_opaque(output_format.fourcc) {
            DXGI_CHROMA_GPU
        } else {
            DXGI_CHROMA_CPU
        };
        if (cpu_gpu & cpu_gpu_fmt) == 0 {
            continue;
        }
        let format = if vlc_fourcc_is_yuv(output_format.fourcc) {
            DXGI_YUV_FORMAT
        } else {
            DXGI_RGB_FORMAT
        };
        if (rgb_yuv & format) == 0 {
            continue;
        }
        if width_denominator != 0 && width_denominator < output_format.width_denominator {
            continue;
        }
        if height_denominator != 0 && height_denominator < output_format.height_denominator {
            continue;
        }
        if alpha_bits > 0 && (output_format.bits_for_alpha as i32) < alpha_bits {
            continue;
        }
        if alpha_bits == 0 && output_format.bits_for_alpha != 0 {
            continue;
        }

        let texture_format = if output_format.format_texture == DxgiFormat::Unknown {
            output_format.resource_format[0]
        } else {
            output_format.format_texture
        };

        if d3d11_device_supports_format(d3d_dev, texture_format, support_flags)
            && can_really_use_format(obj, d3d_dev, output_format.fourcc, output_format.format_texture)
        {
            return Some(output_format);
        }
    }
    None
}

fn fill_plane_info(fmt: &VideoFormat, chroma_desc: &VlcChromaDescription) -> [PlaneInfo; PICTURE_PLANE_MAX] {
    let mut planes = [PlaneInfo::default(); PICTURE_PLANE_MAX];
    for i in 0..chroma_desc.plane_count.min(PICTURE_PLANE_MAX) {
        let h_den = chroma_desc.p[i].h.den.max(1);
        let w_den = chroma_desc.p[i].w.den.max(1);
        planes[i] = PlaneInfo {
            i_lines: fmt.i_height * chroma_desc.p[i].h.num / h_den,
            i_visible_lines: fmt.i_visible_height * chroma_desc.p[i].h.num / h_den,
            i_pitch: fmt.i_width * chroma_desc.p[i].w.num / w_den * chroma_desc.pixel_size,
            i_visible_pitch: fmt.i_visible_width * chroma_desc.p[i].w.num / w_den * chroma_desc.pixel_size,
            i_pixel_pitch: chroma_desc.pixel_size,
        };
    }
    planes
}

/// Attaches a sliced texture to a `Picture` and populates plane pitches if CPU-accessible (`D3D11_PictureAttach`).
pub fn d3d11_picture_attach(
    pic: &mut Picture,
    sliced_texture: &Arc<D3d11Texture2D>,
    cfg: &D3dFormat,
) {
    let tex_desc = sliced_texture.get_desc();
    if tex_desc.cpu_access_flags != 0 {
        let Some(chroma_desc) = vlc_fourcc_get_chroma_description(pic.format.i_chroma) else {
            return;
        };
        let planes = fill_plane_info(&pic.format, &chroma_desc);
        for i in 0..chroma_desc.plane_count.min(PICTURE_PLANE_MAX) {
            pic.p[i] = planes[i];
        }
    }

    if let Some(ctx) = pic.context.as_mut() {
        for plane in 0..DXGI_MAX_SHADER_VIEW {
            if cfg.resource_format[plane] == DxgiFormat::Unknown {
                ctx.picsys.texture[plane] = None;
            } else {
                ctx.picsys.texture[plane] = Some(Arc::clone(sliced_texture));
            }
        }
    }
}

/// Allocates D3D11 textures for a `VideoFormat` and `D3dFormat` (`AllocateTextures`).
pub fn allocate_textures(
    obj: &mut VlcObjectContext,
    d3d_dev: &D3d11Device,
    cfg: &D3dFormat,
    fmt: &VideoFormat,
    shared: bool,
    textures: &mut [Option<Arc<D3d11Texture2D>>; DXGI_MAX_SHADER_VIEW],
    out_planes: Option<&mut [PlaneInfo; PICTURE_PLANE_MAX]>,
) -> VlcResult<()> {
    let Some(device) = &d3d_dev.d3ddevice else {
        return Err(VlcError::InvalidArg("D3D11 device is not initialized".into()));
    };

    let mut tex_desc = D3d11Texture2dDesc {
        mip_levels: 1,
        sample_count: 1,
        misc_flags: if shared {
            D3D11_RESOURCE_MISC_SHARED | D3D11_RESOURCE_MISC_SHARED_NTHANDLE
        } else {
            0
        },
        bind_flags: D3D11_BIND_SHADER_RESOURCE,
        array_size: 1,
        ..Default::default()
    };

    if is_d3d11_opaque(fmt.i_chroma) {
        tex_desc.bind_flags |= D3D11_BIND_RENDER_TARGET;
        tex_desc.usage = D3d11Usage::Default;
        tex_desc.cpu_access_flags = 0;
    } else {
        tex_desc.usage = D3d11Usage::Dynamic;
        tex_desc.cpu_access_flags = D3D11_CPU_ACCESS_WRITE;
    }

    let Some(chroma_desc) = vlc_fourcc_get_chroma_description(fmt.i_chroma) else {
        return Err(VlcError::Unsupported(format!(
            "unknown chroma {}",
            fmt.i_chroma
        )));
    };

    let plane_count: usize;
    let sliced_texture: Option<Arc<D3d11Texture2D>>;

    if cfg.format_texture == DxgiFormat::Unknown {
        if chroma_desc.plane_count == 0 {
            obj.log(
                "dbg",
                format!(
                    "failed to get the pixel format planes for {}",
                    fmt.i_chroma
                ),
            );
            return Err(VlcError::Generic("zero pixel format planes".into()));
        }
        if chroma_desc.plane_count > DXGI_MAX_SHADER_VIEW {
            return Err(VlcError::InvalidArg(
                "plane_count exceeds DXGI_MAX_SHADER_VIEW".into(),
            ));
        }
        if cfg.resource_format[1] != cfg.resource_format[0]
            || cfg.resource_format[2] != cfg.resource_format[0]
        {
            return Err(VlcError::InvalidArg(
                "planar format resource formats must match".into(),
            ));
        }
        plane_count = chroma_desc.plane_count;
        tex_desc.format = cfg.resource_format[0];
        sliced_texture = None;
    } else {
        plane_count = chroma_desc.plane_count.max(1);
        tex_desc.format = cfg.format_texture;
        tex_desc.height = fmt.i_height;
        tex_desc.width = fmt.i_width;
        match device.create_texture_2d(&tex_desc) {
            Ok(tex) => sliced_texture = Some(tex),
            Err(err) => {
                obj.log("err", format!("CreateTexture2D failed. ({err})"));
                return Err(err);
            }
        }
    }

    let planes = fill_plane_info(fmt, &chroma_desc);

    let mut allocated_planes = 0usize;
    for plane in 0..plane_count {
        if let Some(sliced) = &sliced_texture {
            textures[plane] = Some(Arc::clone(sliced));
            allocated_planes = plane + 1;
        } else {
            tex_desc.height = planes[plane].i_lines;
            tex_desc.width = planes[plane].i_pitch / chroma_desc.pixel_size.max(1);
            match device.create_texture_2d(&tex_desc) {
                Ok(tex) => {
                    textures[plane] = Some(tex);
                    allocated_planes = plane + 1;
                }
                Err(err) => {
                    obj.log(
                        "err",
                        format!("CreateTexture2D failed for plane {plane}. ({err})"),
                    );
                    for slot in textures.iter_mut().take(allocated_planes) {
                        *slot = None;
                    }
                    return Err(err);
                }
            }
        }
    }

    if let Some(out) = out_planes {
        for plane in 0..chroma_desc.plane_count.min(PICTURE_PLANE_MAX) {
            out[plane] = planes[plane];
        }
    }

    let primary_tex = textures[0].as_ref().map(Arc::clone);
    for plane in plane_count..DXGI_MAX_SHADER_VIEW {
        if cfg.resource_format[plane] == DxgiFormat::Unknown {
            textures[plane] = None;
        } else {
            textures[plane] = primary_tex.clone();
        }
    }

    Ok(())
}

pub fn d3d11_log_resources(dev_sys: &mut D3d11DecoderDevice) {
    dev_sys.dxgi_debug.log_resource(&dev_sys.d3d_dev);
}

pub fn d3d11_create_video_context(
    dec_dev: Arc<Mutex<D3d11DecoderDevice>>,
    vctx_fmt: DxgiFormat,
    alpha: DxgiFormat,
) -> Arc<VlcVideoContext> {
    Arc::new(VlcVideoContext {
        dec_dev,
        priv_data: D3d11VideoContext {
            format: vctx_fmt,
            secondary: alpha,
        },
    })
}

pub fn d3d11_pic_context_destroy(ctx: &mut D3d11PicContext) {
    release_d3d11_picture_sys(&mut ctx.picsys);
    if ctx.picsys.shared_handle.is_some() && ctx.picsys.own_handle {
        ctx.picsys.shared_handle = None;
        ctx.picsys.own_handle = false;
    }
    ctx.vctx = None;
}

pub fn d3d11_pic_context_copy(ctx: &D3d11PicContext) -> D3d11PicContext {
    D3d11PicContext {
        vctx: ctx.vctx.as_ref().map(Arc::clone),
        picsys: acquire_d3d11_picture_sys(&ctx.picsys),
    }
}

/// Fills an existing `Picture` with D3D11 textures, SRVs, optional shared handle, and pic context (`D3D11_PictureFill`).
pub fn d3d11_picture_fill(
    obj: &mut VlcObjectContext,
    pic: &mut Picture,
    vctx_out: &Arc<VlcVideoContext>,
    shared: bool,
    cfg: Option<&D3dFormat>,
) -> VlcResult<()> {
    let Some(cfg) = cfg else {
        return Err(VlcError::InvalidArg("missing D3dFormat cfg".into()));
    };

    let mut picsys = PictureSysD3d11::default();
    let d3d_dev = {
        let guard = vctx_out
            .dec_dev
            .lock()
            .map_err(|_| VlcError::Generic("decoder device mutex poisoned".into()))?;
        guard.d3d_dev.clone()
    };

    allocate_textures(
        obj,
        &d3d_dev,
        cfg,
        &pic.format,
        shared,
        &mut picsys.texture,
        None,
    )?;

    if let Some(device) = &d3d_dev.d3ddevice {
        let _ = d3d11_allocate_resource_view(
            obj,
            device,
            cfg,
            &picsys.texture,
            0,
            &mut picsys.render_src,
        );
    }

    if shared {
        if let Some(tex0) = &picsys.texture[0] {
            if let Ok(handle) = tex0.create_shared_handle(DXGI_SHARED_RESOURCE_READ) {
                picsys.shared_handle = Some(handle);
                picsys.own_handle = true;
            }
        }
    }

    pic.context = Some(D3d11PicContext {
        vctx: Some(Arc::clone(vctx_out)),
        picsys,
    });

    Ok(())
}

/// Allocates a new `Picture` from `fmt` and attaches D3D11 GPU surfaces (`D3D11_AllocPicture`).
pub fn d3d11_alloc_picture(
    obj: &mut VlcObjectContext,
    fmt: &VideoFormat,
    vctx_out: &Arc<VlcVideoContext>,
    shared: bool,
    cfg: Option<&D3dFormat>,
) -> VlcResult<Picture> {
    let mut pic = Picture {
        format: *fmt,
        p: [PlaneInfo::default(); PICTURE_PLANE_MAX],
        context: None,
    };
    if let Some(chroma_desc) = vlc_fourcc_get_chroma_description(fmt.i_chroma) {
        pic.p = fill_plane_info(fmt, &chroma_desc);
    }
    d3d11_picture_fill(obj, &mut pic, vctx_out, shared, cfg)?;
    Ok(pic)
}

pub fn d3d11_device_lock(d3d_dev: &D3d11Device) {
    if let Some(mutex) = &d3d_dev.context_mutex {
        mutex.locked.store(true, Ordering::SeqCst);
    }
}

pub fn d3d11_device_unlock(d3d_dev: &D3d11Device) {
    if let Some(mutex) = &d3d_dev.context_mutex {
        mutex.locked.store(false, Ordering::SeqCst);
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_version_parsing_intel_format_and_check() {
        let mut obj = VlcObjectContext::default();
        let mut backend = DefaultD3d11Backend::default();
        // Force WMI fallback by reporting an older WDDM < 23 interface version
        backend.interface_version = Some(pack_driver_version(21, 20, 100, 4590));
        backend.wmi_version = Some("27.20.101.1069".into());

        let mut dev = D3d11Device {
            adapter_desc: backend.adapter_desc(),
            ..Default::default()
        };
        d3d11_get_driver_version(&mut obj, &mut dev, &backend);

        assert_eq!(dev.wddm.wddm, 27);
        assert_eq!(dev.wddm.d3d_features, 20);
        assert_eq!(dev.wddm.revision, 101);
        // Intel revision >= 100 rule: build += (101 - 100) * 1000
        assert_eq!(dev.wddm.build, 2069);

        let min_ok = WddmVersion {
            wddm: 27,
            d3d_features: 20,
            revision: 101,
            build: 2000,
        };
        assert!(d3d11_check_driver_version(&dev, GPU_MANUFACTURER_INTEL, &min_ok).is_ok());

        let min_too_high = WddmVersion {
            wddm: 27,
            d3d_features: 20,
            revision: 101,
            build: 3000,
        };
        assert!(d3d11_check_driver_version(&dev, GPU_MANUFACTURER_INTEL, &min_too_high).is_err());
        // Different vendor ID always passes
        assert!(d3d11_check_driver_version(&dev, GPU_MANUFACTURER_NVIDIA, &min_too_high).is_ok());
    }

    #[test]
    fn find_d3d11_format_rejects_bogus_yuy2_pitch() {
        let mut obj = VlcObjectContext::default();
        let mut backend = DefaultD3d11Backend::default();
        // Bogus YUY2 pitch >= 2 * (176 * 2) = 704 causes CanReallyUseFormat to reject YUY2
        backend.override_yuy2_pitch = Some(704);
        let dec = d3d11_create_device(&mut obj, Some(Arc::new(backend)), true, true).unwrap();

        let rejected = find_d3d11_format(
            &mut obj,
            &dec.d3d_dev,
            VLC_CODEC_YUYV,
            DXGI_YUV_FORMAT,
            8,
            0,
            0,
            0,
            DXGI_CHROMA_CPU,
            D3D11_FORMAT_SUPPORT_SHADER_LOAD,
        );
        assert!(rejected.is_none());

        let nv12 = find_d3d11_format(
            &mut obj,
            &dec.d3d_dev,
            VLC_CODEC_NV12,
            DXGI_YUV_FORMAT,
            8,
            2,
            2,
            0,
            DXGI_CHROMA_CPU,
            D3D11_FORMAT_SUPPORT_SHADER_LOAD,
        );
        assert_eq!(nv12.map(|f| f.name), Some("NV12"));
    }

    #[test]
    fn alloc_picture_and_shared_handle_lifecycle() {
        let mut obj = VlcObjectContext::default();
        let dec = d3d11_create_device(
            &mut obj,
            Some(Arc::new(DefaultD3d11Backend::default())),
            true,
            true,
        )
        .unwrap();
        let dec_arc = Arc::new(Mutex::new(dec));
        let vctx = d3d11_create_video_context(
            Arc::clone(&dec_arc),
            DxgiFormat::Nv12,
            DxgiFormat::Unknown,
        );

        let cfg = d3d11_render_format(DxgiFormat::Nv12, DxgiFormat::Unknown, true).unwrap();
        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_D3D11_OPAQUE,
            i_width: 1920,
            i_height: 1080,
            i_visible_width: 1920,
            i_visible_height: 1080,
        };

        let pic = d3d11_alloc_picture(&mut obj, &fmt, &vctx, true, Some(cfg)).unwrap();
        let picsys = active_d3d11_picture_sys(&pic).unwrap();
        assert!(picsys.texture[0].is_some());
        assert!(picsys.texture[1].is_some());
        assert!(picsys.texture[2].is_none());
        assert!(picsys.render_src[0].is_some());
        assert!(picsys.render_src[1].is_some());
        assert!(picsys.own_handle && picsys.shared_handle.is_some());

        let mut copied_ctx = d3d11_pic_context_copy(pic.context.as_ref().unwrap());
        d3d11_pic_context_destroy(&mut copied_ctx);
        assert!(copied_ctx.picsys.texture[0].is_none());
        assert!(copied_ctx.picsys.shared_handle.is_none());
    }

    #[test]
    fn create_device_enforces_win81_and_feature_level_gates() {
        let mut obj = VlcObjectContext {
            is_win81_or_greater: false,
            ..Default::default()
        };
        let err = d3d11_create_device(&mut obj, None, false, false).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        // Legacy feature level < 11_0 rejected unless obj.force is true
        let mut obj_win10 = VlcObjectContext::default();
        let legacy_backend = Arc::new(DefaultD3d11Backend {
            feature_level: D3dFeatureLevel::Level10_1,
            ..Default::default()
        });
        assert!(d3d11_create_device(&mut obj_win10, Some(legacy_backend.clone()), false, true).is_err());

        obj_win10.force = true;
        let forced_ok = d3d11_create_device(&mut obj_win10, Some(legacy_backend), false, true).unwrap();
        assert_eq!(forced_ok.d3d_dev.feature_level, D3dFeatureLevel::Level10_1);
    }

    #[test]
    fn allocate_planar_i420_textures_and_views() {
        let mut obj = VlcObjectContext::default();
        let dec = d3d11_create_device(
            &mut obj,
            Some(Arc::new(DefaultD3d11Backend::default())),
            false,
            true,
        )
        .unwrap();
        let cfg = find_d3d11_format(
            &mut obj,
            &dec.d3d_dev,
            VLC_CODEC_I420,
            DXGI_YUV_FORMAT,
            8,
            2,
            2,
            0,
            DXGI_CHROMA_CPU,
            0,
        )
        .unwrap();

        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_I420,
            i_width: 640,
            i_height: 480,
            i_visible_width: 640,
            i_visible_height: 480,
        };
        let mut textures: [Option<Arc<D3d11Texture2D>>; DXGI_MAX_SHADER_VIEW] = Default::default();
        let mut planes = [PlaneInfo::default(); PICTURE_PLANE_MAX];

        allocate_textures(
            &mut obj,
            &dec.d3d_dev,
            cfg,
            &fmt,
            false,
            &mut textures,
            Some(&mut planes),
        )
        .unwrap();

        assert_eq!(planes[0].i_lines, 480);
        assert_eq!(planes[0].i_pitch, 640);
        assert_eq!(planes[1].i_lines, 240);
        assert_eq!(planes[1].i_pitch, 320);
        assert!(textures[0].is_some() && textures[1].is_some() && textures[2].is_some());
        assert!(textures[3].is_none());

        let mut srvs: [Option<Arc<D3d11ShaderResourceView>>; DXGI_MAX_SHADER_VIEW] = Default::default();
        d3d11_allocate_resource_view(
            &mut obj,
            dec.d3d_dev.d3ddevice.as_ref().unwrap(),
            cfg,
            &textures,
            0,
            &mut srvs,
        )
        .unwrap();
        assert!(srvs[0].is_some() && srvs[1].is_some() && srvs[2].is_some() && srvs[3].is_none());
    }

    #[test]
    fn decoder_device_debug_and_external_cleanup() {
        let cleaned = Arc::new(AtomicBool::new(false));
        let cleaned_cb = Arc::clone(&cleaned);

        let backend = Arc::new(DefaultD3d11Backend::default());
        let dev_handle = D3d11DeviceHandle::new(
            backend,
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            D3dFeatureLevel::Level11_1,
        );
        let ctx_handle = D3d11DeviceContextHandle::new(Arc::clone(&dev_handle));

        let mut obj = VlcObjectContext {
            engine_type: LibvlcVideoEngine::D3d11,
            external_setup: Some(ExternalDeviceCallbacks {
                device_context: Some(Arc::clone(&ctx_handle)),
                context_mutex: None,
                cleanup_cb: Some(Arc::new(move || {
                    cleaned_cb.store(true, Ordering::SeqCst);
                })),
            }),
            ..Default::default()
        };

        let mut dec = d3d11_create_device(&mut obj, None, true, true).unwrap();
        let dbg_with_cb = format!("{dec:?}");
        assert!(dbg_with_cb.contains("D3d11DecoderDevice"));
        assert!(dbg_with_cb.contains("has_external_cleanup: true"));

        d3d11_release_device(&mut dec);
        assert!(cleaned.load(Ordering::SeqCst));
        assert_eq!(ctx_handle.flush_count.load(Ordering::Relaxed), 1);

        let dbg_after_release = format!("{dec:?}");
        assert!(dbg_after_release.contains("has_external_cleanup: false"));
    }
}
