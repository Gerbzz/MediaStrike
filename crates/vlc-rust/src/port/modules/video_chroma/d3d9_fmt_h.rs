//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/d3d9_fmt.h`.
//!
//! Direct3D 9 surface, device, video-context, and pixel-format helper
//! definitions for DXVA2 / D3D9 hardware-accelerated video decoding and
//! chroma conversion.
//!
//! Upstream provenance:
//! - Source: `modules/video_chroma/d3d9_fmt.h` (and paired format table / helper
//!   contracts from `modules/video_chroma/d3d9_fmt.c`)
//! - Copyright © 2017 VLC authors, VideoLAN and VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Module configuration text for enabling DXVA-HD color conversion (`DXVAHD_TEXT`).
pub const DXVAHD_TEXT: &str = "Use DXVA-HD for color conversion";

/// VLC opaque chroma FourCC for 8-bit 4:2:0 Direct3D 9 surfaces (`VLC_CODEC_D3D9_OPAQUE`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");

/// VLC opaque chroma FourCC for 10-bit 4:2:0 Direct3D 9 surfaces (`VLC_CODEC_D3D9_OPAQUE_10B`).
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Standard VLC chroma FourCCs referenced by the D3D9 format table.
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");

/// Direct3D 9 surface/pixel format code (`D3DFORMAT`).
pub type D3dFormat = u32;

/// Constructs a Direct3D 9 FourCC format identifier (`MAKEFOURCC`).
pub const fn make_d3d_fourcc(a: u8, b: u8, c: u8, d: u8) -> D3dFormat {
    u32::from_le_bytes([a, b, c, d])
}

pub const D3DFMT_UNKNOWN: D3dFormat = 0;
pub const D3DFMT_R8G8B8: D3dFormat = 20;
pub const D3DFMT_A8R8G8B8: D3dFormat = 21;
pub const D3DFMT_X8R8G8B8: D3dFormat = 22;
pub const D3DFMT_R5G6B5: D3dFormat = 23;
pub const D3DFMT_X1R5G5B5: D3dFormat = 24;
pub const D3DFMT_UYVY: D3dFormat = make_d3d_fourcc(b'U', b'Y', b'V', b'Y');
pub const D3DFMT_YUY2: D3dFormat = make_d3d_fourcc(b'Y', b'U', b'Y', b'2');
pub const D3DFMT_YV12: D3dFormat = make_d3d_fourcc(b'Y', b'V', b'1', b'2');
pub const D3DFMT_NV12: D3dFormat = make_d3d_fourcc(b'N', b'V', b'1', b'2');
pub const D3DFMT_P010: D3dFormat = make_d3d_fourcc(b'P', b'0', b'1', b'0');
pub const D3DFMT_AYUV: D3dFormat = make_d3d_fourcc(b'A', b'Y', b'U', b'V');
pub const D3DFMT_Y410: D3dFormat = make_d3d_fourcc(b'Y', b'4', b'1', b'0');
pub const D3DFMT_Y210: D3dFormat = make_d3d_fourcc(b'Y', b'2', b'1', b'0');

/// Default adapter index (`D3DADAPTER_DEFAULT`).
pub const D3DADAPTER_DEFAULT: u32 = 0;

/// Device capability flag required by `D3D9_CreateDevice`
/// (`D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES`).
pub const D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES: u32 = 0x0000_0010;

/// Direct3D 9 device types (`D3DDEVTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum D3dDevType {
    #[default]
    Hal = 1,
    Ref = 2,
}

/// Presentation flags and swap effects used when resetting the D3D9 device.
pub const D3DPRESENTFLAG_VIDEO: u32 = 0x0000_0010;
pub const D3DMULTISAMPLE_NONE: u32 = 0;
pub const D3DPRESENT_INTERVAL_DEFAULT: u32 = 0;
pub const D3DSWAPEFFECT_COPY: u32 = 3;

/// Safe reference-counted handle mirroring `IDirect3DSurface9`.
#[derive(Debug, Clone)]
pub struct D3d9Surface {
    inner: Arc<D3d9SurfaceInner>,
}

#[derive(Debug)]
struct D3d9SurfaceInner {
    id: u64,
    format: D3dFormat,
    width: u32,
    height: u32,
    com_refs: AtomicUsize,
}

impl D3d9Surface {
    /// Creates a new surface handle with an initial COM reference count of `1`.
    pub fn new(id: u64, format: D3dFormat, width: u32, height: u32) -> Self {
        Self {
            inner: Arc::new(D3d9SurfaceInner {
                id,
                format,
                width,
                height,
                com_refs: AtomicUsize::new(1),
            }),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.id
    }

    pub fn format(&self) -> D3dFormat {
        self.inner.format
    }

    pub fn width(&self) -> u32 {
        self.inner.width
    }

    pub fn height(&self) -> u32 {
        self.inner.height
    }

    /// Mirrors `IDirect3DSurface9_AddRef`, returning the incremented reference count.
    pub fn add_ref(&self) -> usize {
        self.inner.com_refs.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Mirrors `IDirect3DSurface9_Release`, returning the remaining reference count.
    pub fn release(&self) -> usize {
        let mut prev = self.inner.com_refs.load(Ordering::Acquire);
        loop {
            if prev == 0 {
                return 0;
            }
            match self.inner.com_refs.compare_exchange_weak(
                prev,
                prev - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return prev - 1,
                Err(actual) => prev = actual,
            }
        }
    }

    /// Returns the current COM-style reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.com_refs.load(Ordering::Acquire)
    }
}

/// Picture system payload owned by the vout for `VLC_CODEC_D3D9_OPAQUE` (`picture_sys_d3d9_t`).
#[derive(Debug, Clone, Default)]
pub struct PictureSysD3d9 {
    pub surface: Option<D3d9Surface>,
}

/// Video context handle (`vlc_video_context`).
#[derive(Debug, Clone)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub device: Option<Arc<VlcDecoderDevice>>,
    pub private_data: Option<D3d9VideoContext>,
}

/// Video context kind (`vlc_video_context` type tag).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoContextType {
    #[default]
    None,
    Dxva2,
    Other(u32),
}

/// Video context operations table (`struct vlc_video_context_operations`).
#[derive(Debug, Copy, Clone, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<fn(&mut D3d9VideoContext)>,
}

/// Global D3D9 video context operations (`d3d9_vctx_ops`).
pub const D3D9_VCTX_OPS: VlcVideoContextOperations = VlcVideoContextOperations { destroy: None };

impl VlcVideoContext {
    /// Creates a new video context bound to an optional decoder device.
    pub fn new(
        context_type: VlcVideoContextType,
        device: Option<Arc<VlcDecoderDevice>>,
        private_data: Option<D3d9VideoContext>,
    ) -> Self {
        Self {
            context_type,
            device,
            private_data,
        }
    }

    /// Mirrors `vlc_video_context_HoldDevice`.
    pub fn hold_device(&self) -> Option<Arc<VlcDecoderDevice>> {
        self.device.as_ref().map(Arc::clone)
    }

    /// Mirrors `vlc_video_context_GetPrivate`.
    pub fn get_private(&self, expected_type: VlcVideoContextType) -> Option<&D3d9VideoContext> {
        if self.context_type == expected_type {
            self.private_data.as_ref()
        } else {
            None
        }
    }
}

/// Base picture context (`picture_context_t`).
#[derive(Debug, Clone, Default)]
pub struct PictureContext {
    pub vctx: Option<Arc<VlcVideoContext>>,
}

/// D3D9 picture context wrapping `picture_context_t` and `picture_sys_d3d9_t`
/// (`struct d3d9_pic_context`).
#[derive(Debug, Clone, Default)]
pub struct D3d9PicContext {
    pub s: PictureContext,
    pub picsys: PictureSysD3d9,
}

/// Minimal VLC picture representation for `ActiveD3D9PictureSys` (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub context: Option<D3d9PicContext>,
    pub has_p_sys: bool,
}

/// Direct3D 9 interface handle (`IDirect3D9` / `IDirect3D9Ex`).
#[derive(Debug, Clone)]
pub struct D3d9Interface {
    pub use_ex: bool,
    pub adapter_count: u32,
}

/// Safe handle corresponding to `d3d9_handle_t`.
#[derive(Debug, Clone, Default)]
pub struct D3d9Handle {
    pub obj: Option<D3d9Interface>,
    pub use_ex: bool,
}

/// Direct3D 9 device capabilities (`D3DCAPS9`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dCaps9 {
    pub device_type: D3dDevType,
    pub adapter_ordinal: u32,
    pub dev_caps: u32,
    pub dev_caps2: u32,
    pub max_texture_width: u32,
    pub max_texture_height: u32,
}

/// Direct3D 9 adapter identifier (`D3DADAPTER_IDENTIFIER9`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dAdapterIdentifier9 {
    pub driver: String,
    pub description: String,
    pub device_name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
}

/// Direct3D 9 presentation parameters (`D3DPRESENT_PARAMETERS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dPresentParameters {
    pub flags: u32,
    pub windowed: bool,
    pub multi_sample_type: u32,
    pub presentation_interval: u32,
    pub enable_auto_depth_stencil: bool,
    pub swap_effect: u32,
    pub back_buffer_count: u32,
    pub back_buffer_width: u32,
    pub back_buffer_height: u32,
}

/// Safe handle mirroring `IDirect3DDevice9` / `IDirect3DDevice9Ex`.
#[derive(Debug, Clone)]
pub struct D3d9DeviceHandle {
    pub is_ex: bool,
    pub device_type: D3dDevType,
    pub reset_count: u32,
    pub last_present_params: D3dPresentParameters,
    pub simulate_reset_failure: bool,
}

/// Direct3D 9 device state and creation parameters (`d3d9_device_t`).
#[derive(Debug, Clone, Default)]
pub struct D3d9Device {
    pub dev: Option<D3d9DeviceHandle>,
    pub adapter_id: u32,
    pub caps: D3dCaps9,
    pub identifier: D3dAdapterIdentifier9,
}

/// Combined Direct3D 9 interface and device wrapper (`d3d9_decoder_device_t`).
#[derive(Debug, Clone, Default)]
pub struct D3d9DecoderDevice {
    pub hd3d: D3d9Handle,
    pub d3ddev: D3d9Device,
}

/// Private D3D9 video context payload (`d3d9_video_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3d9VideoContext {
    pub format: D3dFormat,
}

/// Decoder device type tag (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Dxva2,
    Other(u32),
}

/// Decoder device wrapper (`vlc_decoder_device`).
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<Arc<D3d9DecoderDevice>>,
}

impl VlcDecoderDevice {
    pub fn new_dxva2(opaque: Arc<D3d9DecoderDevice>) -> Self {
        Self {
            device_type: VlcDecoderDeviceType::Dxva2,
            opaque: Some(opaque),
        }
    }
}

/// Video engine selector matching `vout-cb-type` (`libvlc_video_engine_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVideoEngine {
    #[default]
    Disable,
    D3d9,
    Opengl,
    Other(i32),
}

/// Adapter descriptor passed through `VlcObject` when simulating or configuring D3D9 devices.
#[derive(Debug, Clone)]
pub struct D3d9AdapterConfig {
    pub adapter_id: u32,
    pub caps: D3dCaps9,
    pub identifier: D3dAdapterIdentifier9,
}

/// Lightweight VLC object configuration for `D3D9_CreateDevice` and `D3D9_ResetDevice` (`vlc_object_t`).
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub video_engine: VlcVideoEngine,
    pub d3d9_available: bool,
    pub use_ex: bool,
    pub screen_width: u32,
    pub screen_height: u32,
    pub preferred_adapter: Option<u32>,
    pub adapters: Vec<D3d9AdapterConfig>,
    pub prefer_perfhud: bool,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            video_engine: VlcVideoEngine::Disable,
            d3d9_available: false,
            use_ex: false,
            screen_width: 1920,
            screen_height: 1080,
            preferred_adapter: None,
            adapters: Vec::new(),
            prefer_perfhud: false,
        }
    }
}

/// Mapping entry between a Direct3D 9 `D3DFORMAT` and a VLC chroma FourCC (`d3d9_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9Format {
    pub name: &'static str,
    pub format: D3dFormat,
    pub vlc_chroma: VlcFourcc,
}

/// Supported D3D9 formats in preference order (mirrors `d3d_formats` in `d3d9_fmt.c`).
pub const D3D9_FORMATS: &[D3d9Format] = &[
    D3d9Format {
        name: "YV12",
        format: D3DFMT_YV12,
        vlc_chroma: VLC_CODEC_YV12,
    },
    D3d9Format {
        name: "NV12",
        format: D3DFMT_NV12,
        vlc_chroma: VLC_CODEC_NV12,
    },
    D3d9Format {
        name: "P010",
        format: D3DFMT_P010,
        vlc_chroma: VLC_CODEC_P010,
    },
    D3d9Format {
        name: "AYUV",
        format: D3DFMT_AYUV,
        vlc_chroma: VLC_CODEC_YUVA,
    },
    D3d9Format {
        name: "YUY2",
        format: D3DFMT_YUY2,
        vlc_chroma: VLC_CODEC_YUYV,
    },
    D3d9Format {
        name: "Y410",
        format: D3DFMT_Y410,
        vlc_chroma: VLC_CODEC_Y410,
    },
    D3d9Format {
        name: "Y210",
        format: D3DFMT_Y210,
        vlc_chroma: VLC_CODEC_Y210,
    },
    D3d9Format {
        name: "UYVY",
        format: D3DFMT_UYVY,
        vlc_chroma: VLC_CODEC_UYVY,
    },
    D3d9Format {
        name: "X8R8G8B8",
        format: D3DFMT_X8R8G8B8,
        vlc_chroma: VLC_CODEC_BGRX,
    },
    D3d9Format {
        name: "A8R8G8B8",
        format: D3DFMT_A8R8G8B8,
        vlc_chroma: VLC_CODEC_BGRA,
    },
    D3d9Format {
        name: "R8G8B8",
        format: D3DFMT_R8G8B8,
        vlc_chroma: VLC_CODEC_BGR24,
    },
    D3d9Format {
        name: "R5G6B5",
        format: D3DFMT_R5G6B5,
        vlc_chroma: VLC_CODEC_RGB565LE,
    },
    D3d9Format {
        name: "X1R5G5B5",
        format: D3DFMT_X1R5G5B5,
        vlc_chroma: VLC_CODEC_RGB555LE,
    },
];

/// Returns `true` if `chroma` is an opaque Direct3D 9 surface format (`is_d3d9_opaque`).
pub const fn is_d3d9_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D9_OPAQUE.0 || chroma.0 == VLC_CODEC_D3D9_OPAQUE_10B.0
}

/// Returns the mutable `PictureSysD3d9` associated with an active D3D9 picture
/// (`ActiveD3D9PictureSys`).
pub fn active_d3d9_picture_sys(pic: &mut Picture) -> VlcResult<&mut PictureSysD3d9> {
    if pic.has_p_sys {
        return Err(VlcError::InvalidArg(
            "D3D9 opaque picture must not have p_sys set".to_string(),
        ));
    }
    let ctx = pic
        .context
        .as_mut()
        .ok_or_else(|| VlcError::InvalidArg("picture context is missing".to_string()))?;
    Ok(&mut ctx.picsys)
}

/// Read-only variant of [`active_d3d9_picture_sys`].
pub fn active_d3d9_picture_sys_ref(pic: &Picture) -> VlcResult<&PictureSysD3d9> {
    if pic.has_p_sys {
        return Err(VlcError::InvalidArg(
            "D3D9 opaque picture must not have p_sys set".to_string(),
        ));
    }
    let ctx = pic
        .context
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("picture context is missing".to_string()))?;
    Ok(&ctx.picsys)
}

/// Extracts the `D3d9DecoderDevice` from a `VlcDecoderDevice` if its type is
/// `VlcDecoderDeviceType::Dxva2` (`GetD3D9OpaqueDevice`).
pub fn get_d3d9_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<Arc<D3d9DecoderDevice>> {
    let dev = device?;
    if dev.device_type != VlcDecoderDeviceType::Dxva2 {
        return None;
    }
    dev.opaque.as_ref().map(Arc::clone)
}

/// Extracts the `D3d9DecoderDevice` from a `VlcVideoContext` by temporarily holding its
/// decoder device (`GetD3D9OpaqueContext`).
pub fn get_d3d9_opaque_context(vctx: Option<&VlcVideoContext>) -> Option<Arc<D3d9DecoderDevice>> {
    let device = vctx?.hold_device()?;
    if device.device_type != VlcDecoderDeviceType::Dxva2 {
        return None;
    }
    get_d3d9_opaque_device(Some(&device))
}

/// Returns the private `D3d9VideoContext` attached to a DXVA2 video context
/// (`GetD3D9ContextPrivate`).
pub fn get_d3d9_context_private(vctx: Option<&VlcVideoContext>) -> Option<&D3d9VideoContext> {
    vctx?.get_private(VlcVideoContextType::Dxva2)
}

/// Increments the underlying surface COM reference count (`AcquireD3D9PictureSys`).
pub fn acquire_d3d9_picture_sys(p_sys: &PictureSysD3d9) -> usize {
    match &p_sys.surface {
        Some(surface) => surface.add_ref(),
        None => 0,
    }
}

/// Decrements the underlying surface COM reference count (`ReleaseD3D9PictureSys`).
/// Clears the surface handle when the reference count reaches zero.
pub fn release_d3d9_picture_sys(p_sys: &mut PictureSysD3d9) -> usize {
    let remaining = match &p_sys.surface {
        Some(surface) => surface.release(),
        None => return 0,
    };
    if remaining == 0 {
        p_sys.surface = None;
    }
    remaining
}

/// Builds default presentation parameters matching `FillPresentationParameters`.
pub const fn fill_presentation_parameters(width: u32, height: u32) -> D3dPresentParameters {
    D3dPresentParameters {
        flags: D3DPRESENTFLAG_VIDEO,
        windowed: true,
        multi_sample_type: D3DMULTISAMPLE_NONE,
        presentation_interval: D3DPRESENT_INTERVAL_DEFAULT,
        enable_auto_depth_stencil: false,
        swap_effect: D3DSWAPEFFECT_COPY,
        back_buffer_count: 1,
        back_buffer_width: width,
        back_buffer_height: height,
    }
}

/// Creates a D3D9 decoder device for the given VLC object (`D3D9_CreateDevice`).
pub fn d3d9_create_device(obj: &VlcObject) -> VlcResult<D3d9DecoderDevice> {
    match obj.video_engine {
        VlcVideoEngine::Disable | VlcVideoEngine::D3d9 | VlcVideoEngine::Opengl => {}
        VlcVideoEngine::Other(id) => {
            return Err(VlcError::Unsupported(format!(
                "unsupported video engine id {id} for D3D9"
            )));
        }
    }

    if !obj.d3d9_available {
        return Err(VlcError::Generic(
            "Direct3D9 could not be initialized".to_string(),
        ));
    }

    let mut adapter_id = obj.preferred_adapter.unwrap_or(D3DADAPTER_DEFAULT);
    let mut device_type = D3dDevType::Hal;

    if obj.preferred_adapter.is_none() && obj.prefer_perfhud {
        for adapter in &obj.adapters {
            if adapter.identifier.description.contains("PerfHUD") {
                adapter_id = adapter.adapter_id;
                device_type = D3dDevType::Ref;
                break;
            }
        }
    }

    let selected = obj
        .adapters
        .iter()
        .find(|a| a.adapter_id == adapter_id)
        .ok_or_else(|| {
            VlcError::NotFound(format!("D3D9 adapter {adapter_id} not found"))
        })?;

    if (selected.caps.dev_caps2 & D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES) == 0 {
        return Err(VlcError::Unsupported(
            "Device does not support stretching from textures.".to_string(),
        ));
    }

    let d3dpp = fill_presentation_parameters(obj.screen_width, obj.screen_height);
    let hd3d = D3d9Handle {
        obj: Some(D3d9Interface {
            use_ex: obj.use_ex,
            adapter_count: obj.adapters.len() as u32,
        }),
        use_ex: obj.use_ex,
    };
    let d3ddev = D3d9Device {
        dev: Some(D3d9DeviceHandle {
            is_ex: obj.use_ex,
            device_type,
            reset_count: 0,
            last_present_params: d3dpp,
            simulate_reset_failure: false,
        }),
        adapter_id,
        caps: selected.caps,
        identifier: selected.identifier.clone(),
    };

    Ok(D3d9DecoderDevice { hd3d, d3ddev })
}

/// Releases all handles owned by a `D3d9DecoderDevice` (`D3D9_ReleaseDevice`).
pub fn d3d9_release_device(dec_dev: &mut D3d9DecoderDevice) {
    dec_dev.d3ddev.dev = None;
    dec_dev.hd3d.obj = None;
    dec_dev.hd3d.use_ex = false;
}

/// Resets the D3D9 device with fresh presentation parameters (`D3D9_ResetDevice`).
pub fn d3d9_reset_device(obj: &VlcObject, dec_dev: &mut D3d9DecoderDevice) -> VlcResult<()> {
    let d3dpp = fill_presentation_parameters(obj.screen_width, obj.screen_height);
    let dev = dec_dev.d3ddev.dev.as_mut().ok_or_else(|| {
        VlcError::Generic("IDirect3DDevice9_Reset failed: no active device".to_string())
    })?;
    if dev.simulate_reset_failure {
        return Err(VlcError::Generic(
            "IDirect3DDevice9_Reset failed!".to_string(),
        ));
    }
    dev.is_ex = dec_dev.hd3d.use_ex;
    dev.last_present_params = d3dpp;
    dev.reset_count = dev.reset_count.saturating_add(1);
    Ok(())
}

/// Destroys a `D3d9PicContext`, releasing its surface reference (`d3d9_pic_context_destroy`).
pub fn d3d9_pic_context_destroy(mut ctx: D3d9PicContext) {
    let _ = release_d3d9_picture_sys(&mut ctx.picsys);
    drop(ctx);
}

/// Copies a `D3d9PicContext`, acquiring a new surface reference (`d3d9_pic_context_copy`).
pub fn d3d9_pic_context_copy(ctx: &D3d9PicContext) -> D3d9PicContext {
    let copy = ctx.clone();
    let _ = acquire_d3d9_picture_sys(&copy.picsys);
    copy
}

/// Looks up the VLC chroma mapping for a Direct3D 9 `D3DFORMAT` (`D3D9FormatFourcc`).
pub fn d3d9_format_fourcc(d3dfmt: D3dFormat) -> Option<&'static D3d9Format> {
    D3D9_FORMATS.iter().find(|entry| entry.format == d3dfmt)
}

/// Tracks whether a [`D3d9DecoderDevice`] is still initialized.
#[derive(Debug, Default)]
pub struct D3d9DeviceLiveness {
    alive: AtomicBool,
}

impl D3d9DeviceLiveness {
    pub fn new(alive: bool) -> Self {
        Self {
            alive: AtomicBool::new(alive),
        }
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn mark_released(&self) {
        self.alive.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_adapter(id: u32, description: &str, can_stretch: bool) -> D3d9AdapterConfig {
        D3d9AdapterConfig {
            adapter_id: id,
            caps: D3dCaps9 {
                device_type: D3dDevType::Hal,
                adapter_ordinal: id,
                dev_caps: 0,
                dev_caps2: if can_stretch {
                    D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES
                } else {
                    0
                },
                max_texture_width: 4096,
                max_texture_height: 4096,
            },
            identifier: D3dAdapterIdentifier9 {
                driver: "nvd3dum.dll".to_string(),
                description: description.to_string(),
                device_name: "\\\\.\\DISPLAY1".to_string(),
                vendor_id: 0x10DE,
                device_id: 0x2684,
                sub_sys_id: 0,
                revision: 0xA1,
            },
        }
    }

    #[test]
    fn test_is_d3d9_opaque_and_fourcc_lookup() {
        assert!(is_d3d9_opaque(VLC_CODEC_D3D9_OPAQUE));
        assert!(is_d3d9_opaque(VLC_CODEC_D3D9_OPAQUE_10B));
        assert!(!is_d3d9_opaque(VLC_CODEC_NV12));

        let nv12 = d3d9_format_fourcc(D3DFMT_NV12).expect("NV12 mapping must exist");
        assert_eq!(nv12.name, "NV12");
        assert_eq!(nv12.vlc_chroma, VLC_CODEC_NV12);

        let bgra = d3d9_format_fourcc(D3DFMT_A8R8G8B8).expect("A8R8G8B8 mapping must exist");
        assert_eq!(bgra.vlc_chroma, VLC_CODEC_BGRA);
        assert!(d3d9_format_fourcc(D3DFMT_UNKNOWN).is_none());
    }

    #[test]
    fn test_pic_context_refcounting_and_active_sys() {
        let surface = D3d9Surface::new(42, D3DFMT_NV12, 1920, 1080);
        assert_eq!(surface.ref_count(), 1);

        let pic_ctx = D3d9PicContext {
            s: PictureContext { vctx: None },
            picsys: PictureSysD3d9 {
                surface: Some(surface.clone()),
            },
        };

        let copied = d3d9_pic_context_copy(&pic_ctx);
        assert_eq!(surface.ref_count(), 2);

        let mut pic = Picture {
            context: Some(copied),
            has_p_sys: false,
        };
        let active = active_d3d9_picture_sys(&mut pic).expect("active picture sys");
        assert_eq!(active.surface.as_ref().unwrap().id(), 42);

        d3d9_pic_context_destroy(pic.context.take().unwrap());
        assert_eq!(surface.ref_count(), 1);

        d3d9_pic_context_destroy(pic_ctx);
        assert_eq!(surface.ref_count(), 0);
    }

    #[test]
    fn test_opaque_device_and_video_context_accessors() {
        let dec_dev = Arc::new(D3d9DecoderDevice {
            hd3d: D3d9Handle {
                obj: None,
                use_ex: true,
            },
            d3ddev: D3d9Device {
                adapter_id: 1,
                ..Default::default()
            },
        });
        let dev = Arc::new(VlcDecoderDevice::new_dxva2(Arc::clone(&dec_dev)));
        let vctx = VlcVideoContext::new(
            VlcVideoContextType::Dxva2,
            Some(Arc::clone(&dev)),
            Some(D3d9VideoContext {
                format: D3DFMT_P010,
            }),
        );

        let got_dev = get_d3d9_opaque_device(Some(&dev)).expect("dxva2 device");
        assert_eq!(got_dev.d3ddev.adapter_id, 1);

        let got_ctx_dev = get_d3d9_opaque_context(Some(&vctx)).expect("dxva2 context device");
        assert!(got_ctx_dev.hd3d.use_ex);

        let priv_ctx = get_d3d9_context_private(Some(&vctx)).expect("private D3D9 context");
        assert_eq!(priv_ctx.format, D3DFMT_P010);
        assert!(get_d3d9_opaque_context(None).is_none());
    }

    #[test]
    fn test_create_reset_and_release_device() {
        let obj = VlcObject {
            video_engine: VlcVideoEngine::D3d9,
            d3d9_available: true,
            use_ex: true,
            screen_width: 2560,
            screen_height: 1440,
            preferred_adapter: None,
            adapters: vec![
                sample_adapter(0, "Primary GPU", true),
                sample_adapter(1, "NVIDIA PerfHUD", true),
            ],
            prefer_perfhud: true,
        };

        let mut dec_dev = d3d9_create_device(&obj).expect("create D3D9 device");
        assert_eq!(dec_dev.d3ddev.adapter_id, 1);
        assert!(dec_dev.hd3d.use_ex);

        d3d9_reset_device(&obj, &mut dec_dev).expect("reset D3D9 device");
        let handle = dec_dev.d3ddev.dev.as_ref().expect("device handle present");
        assert_eq!(handle.reset_count, 1);
        assert_eq!(handle.last_present_params.back_buffer_width, 2560);
        assert_eq!(handle.last_present_params.back_buffer_height, 1440);

        d3d9_release_device(&mut dec_dev);
        assert!(dec_dev.d3ddev.dev.is_none());
        assert!(dec_dev.hd3d.obj.is_none());

        let bad_caps_obj = VlcObject {
            adapters: vec![sample_adapter(0, "Broken GPU", false)],
            prefer_perfhud: false,
            ..obj
        };
        assert!(d3d9_create_device(&bad_caps_obj).is_err());
    }
}
