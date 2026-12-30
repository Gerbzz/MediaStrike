//! Direct3D 9 format and device helper routines.
//!
//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/d3d9_fmt.c`
//! (and accompanying declarations from `modules/video_chroma/d3d9_fmt.h`).
//!
//! Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! Authors: Steve Lhomme <robux4@gmail.com>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Direct3D 9 SDK version passed to `Direct3DCreate9` / `Direct3DCreate9Ex`.
pub const D3D_SDK_VERSION: u32 = 32;

/// Default display adapter index (`D3DADAPTER_DEFAULT`).
pub const D3DADAPTER_DEFAULT: u32 = 0;

/// Presentation flag indicating video content (`D3DPRESENTFLAG_VIDEO`).
pub const D3DPRESENTFLAG_VIDEO: u32 = 0x0000_0010;

/// No multisampling (`D3DMULTISAMPLE_NONE`).
pub const D3DMULTISAMPLE_NONE: u32 = 0;

/// Default presentation swap interval (`D3DPRESENT_INTERVAL_DEFAULT`).
pub const D3DPRESENT_INTERVAL_DEFAULT: u32 = 0x0000_0000;

/// Copy swap effect (`D3DSWAPEFFECT_COPY`).
pub const D3DSWAPEFFECT_COPY: u32 = 3;

/// Device capability flag required for stretching from textures
/// (`D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES`).
pub const D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES: u32 = 0x0000_0010;

/// Device creation flags (`D3DCREATE_*`).
pub const D3DCREATE_MULTITHREADED: u32 = 0x0000_0004;
pub const D3DCREATE_PUREDEVICE: u32 = 0x0000_0010;
pub const D3DCREATE_SOFTWARE_VERTEXPROCESSING: u32 = 0x0000_0020;
pub const D3DCREATE_HARDWARE_VERTEXPROCESSING: u32 = 0x0000_0040;
pub const D3DCREATE_MIXED_VERTEXPROCESSING: u32 = 0x0000_0080;

/// Direct3D9 format identifier (`D3DFORMAT`).
pub type D3dFormat = u32;

/// Construct a packed little-endian FourCC value (`MAKEFOURCC`).
pub const fn make_fourcc(a: u8, b: u8, c: u8, d: u8) -> D3dFormat {
    u32::from_le_bytes([a, b, c, d])
}

/// Standard `D3DFMT_*` constants referenced by `d3d9_fmt.c`.
pub const D3DFMT_R8G8B8: D3dFormat = 20;
pub const D3DFMT_A8R8G8B8: D3dFormat = 21;
pub const D3DFMT_X8R8G8B8: D3dFormat = 22;
pub const D3DFMT_R5G6B5: D3dFormat = 23;
pub const D3DFMT_X1R5G5B5: D3dFormat = 24;
pub const D3DFMT_UYVY: D3dFormat = make_fourcc(b'U', b'Y', b'V', b'Y');
pub const D3DFMT_YUY2: D3dFormat = make_fourcc(b'Y', b'U', b'Y', b'2');
pub const D3DFMT_YV12: D3dFormat = make_fourcc(b'Y', b'V', b'1', b'2');
pub const D3DFMT_NV12: D3dFormat = make_fourcc(b'N', b'V', b'1', b'2');
pub const D3DFMT_P010: D3dFormat = make_fourcc(b'P', b'0', b'1', b'0');
pub const D3DFMT_AYUV: D3dFormat = make_fourcc(b'A', b'Y', b'U', b'V');
pub const D3DFMT_Y410: D3dFormat = make_fourcc(b'Y', b'4', b'1', b'0');
pub const D3DFMT_Y210: D3dFormat = make_fourcc(b'Y', b'2', b'1', b'0');

/// VLC FourCC chroma constants referenced by `d3d9_fmt.c`.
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

/// Opaque DXVA2 chroma FourCCs (`is_d3d9_opaque`).
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");

/// Returns `true` if `chroma` is an opaque D3D9 surface format.
pub const fn is_d3d9_opaque(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_D3D9_OPAQUE.0 || chroma.0 == VLC_CODEC_D3D9_OPAQUE_10B.0
}

/// Mapping between a D3D9 pixel format and its VLC chroma (`d3d9_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct D3d9Format {
    pub name: &'static str,
    pub format: D3dFormat,
    pub vlc_chroma: VlcFourcc,
}

/// Preferred format table (`d3d_formats[]` in `modules/video_chroma/d3d9_fmt.c`).
///
/// Preferred formats come first so callers scanning sequentially pick hardware-native YUV before RGB.
pub const D3D_FORMATS: &[D3d9Format] = &[
    D3d9Format { name: "YV12",     format: D3DFMT_YV12,     vlc_chroma: VLC_CODEC_YV12 },
    D3d9Format { name: "NV12",     format: D3DFMT_NV12,     vlc_chroma: VLC_CODEC_NV12 },
    D3d9Format { name: "P010",     format: D3DFMT_P010,     vlc_chroma: VLC_CODEC_P010 },
    D3d9Format { name: "AYUV",     format: D3DFMT_AYUV,     vlc_chroma: VLC_CODEC_YUVA },
    D3d9Format { name: "YUY2",     format: D3DFMT_YUY2,     vlc_chroma: VLC_CODEC_YUYV },
    D3d9Format { name: "Y410",     format: D3DFMT_Y410,     vlc_chroma: VLC_CODEC_Y410 },
    D3d9Format { name: "Y210",     format: D3DFMT_Y210,     vlc_chroma: VLC_CODEC_Y210 },
    D3d9Format { name: "UYVY",     format: D3DFMT_UYVY,     vlc_chroma: VLC_CODEC_UYVY },
    D3d9Format { name: "YUY2",     format: D3DFMT_YUY2,     vlc_chroma: VLC_CODEC_YUYV },
    D3d9Format { name: "X8R8G8B8", format: D3DFMT_X8R8G8B8, vlc_chroma: VLC_CODEC_BGRX },
    D3d9Format { name: "A8R8G8B8", format: D3DFMT_A8R8G8B8, vlc_chroma: VLC_CODEC_BGRA },
    D3d9Format { name: "R8G8B8",   format: D3DFMT_R8G8B8,   vlc_chroma: VLC_CODEC_BGR24 },
    D3d9Format { name: "R5G6B5",   format: D3DFMT_R5G6B5,   vlc_chroma: VLC_CODEC_RGB565LE },
    D3d9Format { name: "X1R5G5B5", format: D3DFMT_X1R5G5B5, vlc_chroma: VLC_CODEC_RGB555LE },
];

/// Looks up the `D3d9Format` entry matching `d3dfmt` (`D3D9FormatFourcc`).
pub fn d3d9_format_fourcc(d3dfmt: D3dFormat) -> Option<&'static D3d9Format> {
    D3D_FORMATS.iter().find(|entry| entry.format == d3dfmt)
}

/// Direct3D 9 device type (`D3DDEVTYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(u32)]
pub enum D3dDevType {
    Hal = 1,
    Ref = 2,
}

/// Direct3D 9 presentation parameters (`D3DPRESENT_PARAMETERS`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dPresentParameters {
    pub back_buffer_width: u32,
    pub back_buffer_height: u32,
    pub back_buffer_count: u32,
    pub multi_sample_type: u32,
    pub swap_effect: u32,
    pub device_window: Option<usize>,
    pub windowed: bool,
    pub enable_auto_depth_stencil: bool,
    pub flags: u32,
    pub presentation_interval: u32,
}

/// Sets up presentation parameters for the virtual screen (`FillPresentationParameters`).
pub fn fill_presentation_parameters(
    virtual_screen_width: u32,
    virtual_screen_height: u32,
) -> D3dPresentParameters {
    D3dPresentParameters {
        flags: D3DPRESENTFLAG_VIDEO,
        windowed: true,
        multi_sample_type: D3DMULTISAMPLE_NONE,
        presentation_interval: D3DPRESENT_INTERVAL_DEFAULT,
        enable_auto_depth_stencil: false,
        device_window: None,
        swap_effect: D3DSWAPEFFECT_COPY,
        back_buffer_count: 1,
        back_buffer_width: virtual_screen_width,
        back_buffer_height: virtual_screen_height,
    }
}

/// Direct3D 9 device capabilities (`D3DCAPS9` subset used by `d3d9_fmt.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct D3dCaps9 {
    pub dev_caps: u32,
    pub dev_caps2: u32,
}

/// Direct3D 9 adapter identifier (`D3DADAPTER_IDENTIFIER9` subset used by `d3d9_fmt.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3dAdapterIdentifier9 {
    pub description: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub revision: u32,
}

/// Surface reference tracker representing an `IDirect3DSurface9 *`.
#[derive(Debug)]
pub struct D3d9Surface {
    pub id: u64,
    pub format: D3dFormat,
    ref_count: AtomicUsize,
}

impl D3d9Surface {
    /// Creates a new surface handle with an initial reference count of 1.
    pub fn new(id: u64, format: D3dFormat) -> Arc<Self> {
        Arc::new(Self {
            id,
            format,
            ref_count: AtomicUsize::new(1),
        })
    }

    /// Returns the current COM-style reference count.
    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }

    /// Increments the COM-style reference count (`IDirect3DSurface9_AddRef`).
    pub fn add_ref(&self) -> usize {
        self.ref_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Decrements the COM-style reference count (`IDirect3DSurface9_Release`), saturating at 0.
    pub fn release(&self) -> usize {
        let prev = self
            .ref_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .unwrap_or(0);
        prev.saturating_sub(1)
    }
}

/// Owned by the vout for `VLC_CODEC_D3D9_OPAQUE` (`picture_sys_d3d9_t`).
#[derive(Debug, Clone)]
pub struct PictureSysD3d9 {
    pub surface: Option<Arc<D3d9Surface>>,
}

impl PictureSysD3d9 {
    /// Increments the underlying surface reference count (`AcquireD3D9PictureSys`).
    pub fn acquire(&self) {
        if let Some(surface) = &self.surface {
            surface.add_ref();
        }
    }

    /// Decrements the underlying surface reference count (`ReleaseD3D9PictureSys`).
    pub fn release(&self) {
        if let Some(surface) = &self.surface {
            surface.release();
        }
    }
}

/// Video context operations table (`vlc_video_context_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<fn()>,
}

/// Empty operations table matching `const struct vlc_video_context_operations d3d9_vctx_ops = { NULL };`.
pub const D3D9_VCTX_OPS: VlcVideoContextOperations = VlcVideoContextOperations { destroy: None };

/// Minimal ref-counted video context (`vlc_video_context`) for picture contexts.
#[derive(Debug)]
pub struct VlcVideoContext {
    pub format: D3dFormat,
    pub ops: VlcVideoContextOperations,
    ref_count: AtomicUsize,
}

impl VlcVideoContext {
    /// Creates a new `VlcVideoContext` with an initial reference count of 1.
    pub fn new(format: D3dFormat) -> Arc<Self> {
        Arc::new(Self {
            format,
            ops: D3D9_VCTX_OPS,
            ref_count: AtomicUsize::new(1),
        })
    }

    /// Increments the video context reference count (`vlc_video_context_Hold`).
    pub fn hold(&self) -> usize {
        self.ref_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Decrements the video context reference count (`vlc_video_context_Release`).
    pub fn release(&self) -> usize {
        let prev = self
            .ref_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .unwrap_or(0);
        prev.saturating_sub(1)
    }

    /// Returns the current reference count.
    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }
}

/// Generic picture context header (`picture_context_t`).
#[derive(Debug, Clone)]
pub struct PictureContextHeader {
    pub vctx: Option<Arc<VlcVideoContext>>,
}

/// D3D9 picture context (`struct d3d9_pic_context`).
#[derive(Debug, Clone)]
pub struct D3d9PicContext {
    pub s: PictureContextHeader,
    pub picsys: PictureSysD3d9,
}

/// Minimal picture container modeling the invariants checked by `ActiveD3D9PictureSys`.
#[derive(Debug, Clone)]
pub struct D3d9Picture {
    pub context: Option<D3d9PicContext>,
    pub has_p_sys: bool,
}

/// Extracts `&PictureSysD3d9` from a picture's `D3d9PicContext` (`ActiveD3D9PictureSys`).
///
/// Enforces the upstream assertions: `pic.context` must be present and `pic.p_sys` must be null.
pub fn active_d3d9_picture_sys(pic: &D3d9Picture) -> VlcResult<&PictureSysD3d9> {
    if pic.has_p_sys {
        return Err(VlcError::InvalidArg(
            "D3D9 picture must not carry legacy p_sys when context is active".into(),
        ));
    }
    let ctx = pic
        .context
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("D3D9 picture context is missing".into()))?;
    Ok(&ctx.picsys)
}

/// Copies a `D3d9PicContext`, holding its video context and acquiring its surface (`d3d9_pic_context_copy`).
pub fn d3d9_pic_context_copy(ctx: &D3d9PicContext) -> D3d9PicContext {
    let copied = ctx.clone();
    if let Some(vctx) = &copied.s.vctx {
        vctx.hold();
    }
    copied.picsys.acquire();
    copied
}

/// Destroys a `D3d9PicContext`, releasing its surface and video context (`d3d9_pic_context_destroy`).
pub fn d3d9_pic_context_destroy(ctx: D3d9PicContext) {
    ctx.picsys.release();
    if let Some(vctx) = &ctx.s.vctx {
        vctx.release();
    }
}

/// LibVLC video output engine selection (`libvlc_video_engine_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LibvlcVideoEngine {
    Disable,
    OpenGl,
    Gles2,
    D3d11,
    D3d9,
    Other(i32),
}

/// External device setup configuration (`libvlc_video_setup_device_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoSetupDeviceCfg {
    pub hardware_decoding: bool,
}

/// External D3D9 device setup output (`libvlc_video_setup_device_info_t::u::d3d9`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoSetupDeviceInfoD3d9 {
    pub device_id: Option<u64>,
    pub adapter: i32,
}

impl Default for VideoSetupDeviceInfoD3d9 {
    fn default() -> Self {
        Self {
            device_id: None,
            adapter: -1,
        }
    }
}

/// External setup and cleanup callbacks matching `vout-cb-setup` / `vout-cb-cleanup`.
pub type SetupDeviceCb =
    fn(opaque: &mut Option<usize>, cfg: &VideoSetupDeviceCfg, out: &mut VideoSetupDeviceInfoD3d9) -> bool;
pub type CleanupDeviceCb = fn(opaque: Option<usize>);

/// Configuration variables read via `var_Inherit*` in `D3D9_CreateDevice`.
#[derive(Clone, Default)]
pub struct D3d9CreateOptions {
    pub engine_type: Option<LibvlcVideoEngine>,
    pub setup_cb: Option<SetupDeviceCb>,
    pub cleanup_cb: Option<CleanupDeviceCb>,
    pub opaque: Option<usize>,
    pub virtual_screen_width: u32,
    pub virtual_screen_height: u32,
}

/// Direct3D9 runtime handle (`d3d9_handle_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9Handle {
    pub obj_id: Option<u64>,
    pub use_ex: bool,
    pub ref_count: usize,
}

/// Direct3D9 device wrapper (`d3d9_device_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9Device {
    pub dev_id: Option<u64>,
    pub adapter_id: u32,
    pub caps: D3dCaps9,
    pub identifier: D3dAdapterIdentifier9,
    pub creation_flags: u32,
    pub device_type: Option<D3dDevType>,
}

/// Public D3D9 decoder device (`d3d9_decoder_device_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct D3d9DecoderDevice {
    pub hd3d: D3d9Handle,
    pub d3ddev: D3d9Device,
}

/// Private decoder device container (`d3d9_decoder_device` in `d3d9_fmt.c`).
#[derive(Clone)]
pub struct D3d9DecoderDeviceSys {
    pub opaque: Option<usize>,
    pub cleanup_device_cb: Option<CleanupDeviceCb>,
    pub dec_device: D3d9DecoderDevice,
    pub log_messages: Vec<String>,
}

/// Backend interface abstracting Win32/Direct3D9 COM operations in pure safe Rust.
pub trait D3d9Backend {
    fn direct3d_create9_ex(&mut self, sdk_version: u32) -> Result<u64, u32>;
    fn direct3d_create9(&mut self, sdk_version: u32) -> Option<u64>;
    fn query_d3d9_ex(&mut self, obj_id: u64) -> bool;
    fn add_ref_d3d9(&mut self, obj_id: u64);
    fn release_d3d9(&mut self, obj_id: u64);
    fn get_adapter_count(&self, obj_id: u64) -> u32;
    fn get_adapter_identifier(
        &self,
        obj_id: u64,
        adapter: u32,
        flags: u32,
    ) -> Result<D3dAdapterIdentifier9, u32>;
    fn get_device_caps(
        &self,
        obj_id: u64,
        adapter: u32,
        device_type: D3dDevType,
    ) -> Result<D3dCaps9, u32>;
    fn create_device_ex(
        &mut self,
        obj_id: u64,
        adapter: u32,
        device_type: D3dDevType,
        behavior_flags: u32,
        presentation_params: &D3dPresentParameters,
    ) -> Result<u64, u32>;
    fn create_device(
        &mut self,
        obj_id: u64,
        adapter: u32,
        device_type: D3dDevType,
        behavior_flags: u32,
        presentation_params: &D3dPresentParameters,
    ) -> Result<u64, u32>;
    fn reset_device_ex(&mut self, dev_id: u64, presentation_params: &D3dPresentParameters) -> Result<(), u32>;
    fn reset_device(&mut self, dev_id: u64, presentation_params: &D3dPresentParameters) -> Result<(), u32>;
    fn release_device(&mut self, dev_id: u64);
}

/// Releases the Direct3D9 handle (`D3D9_Destroy`).
pub fn d3d9_destroy(backend: &mut dyn D3d9Backend, hd3d: &mut D3d9Handle) {
    if let Some(obj_id) = hd3d.obj_id.take() {
        backend.release_d3d9(obj_id);
        hd3d.ref_count = hd3d.ref_count.saturating_sub(1);
    }
}

/// Initializes an instance of Direct3D9, preferring Extended (`Ex`) API (`D3D9_Create`).
pub fn d3d9_create(
    backend: &mut dyn D3d9Backend,
    hd3d: &mut D3d9Handle,
    logs: &mut Vec<String>,
) -> VlcResult<()> {
    hd3d.use_ex = false;
    if let Ok(obj_id) = backend.direct3d_create9_ex(D3D_SDK_VERSION) {
        logs.push("Using Direct3D9 Extended API!".to_string());
        hd3d.obj_id = Some(obj_id);
        hd3d.use_ex = true;
        hd3d.ref_count = 1;
    }

    if hd3d.obj_id.is_none() {
        match backend.direct3d_create9(D3D_SDK_VERSION) {
            Some(obj_id) => {
                hd3d.obj_id = Some(obj_id);
                hd3d.ref_count = 1;
            }
            None => {
                logs.push("Could not create Direct3D9 instance.".to_string());
                d3d9_destroy(backend, hd3d);
                return Err(VlcError::Generic(
                    "Could not create Direct3D9 instance".into(),
                ));
            }
        }
    }

    Ok(())
}

/// Clones an external `IDirect3D9` handle and probes for `IDirect3D9Ex` (`D3D9_CloneExternal`).
pub fn d3d9_clone_external(backend: &mut dyn D3d9Backend, hd3d: &mut D3d9Handle, external_obj_id: u64) {
    hd3d.obj_id = Some(external_obj_id);
    backend.add_ref_d3d9(external_obj_id);
    hd3d.ref_count = hd3d.ref_count.saturating_add(1);
    hd3d.use_ex = backend.query_d3d9_ex(external_obj_id);
}

/// Resets the D3D9 device with fresh presentation parameters (`D3D9_ResetDevice`).
pub fn d3d9_reset_device(
    backend: &mut dyn D3d9Backend,
    dec_dev: &D3d9DecoderDevice,
    virtual_screen_width: u32,
    virtual_screen_height: u32,
) -> VlcResult<()> {
    let dev_id = dec_dev
        .d3ddev
        .dev_id
        .ok_or_else(|| VlcError::InvalidArg("D3D9 device handle is not initialized".into()))?;
    let d3dpp = fill_presentation_parameters(virtual_screen_width, virtual_screen_height);

    let res = if dec_dev.hd3d.use_ex {
        backend.reset_device_ex(dev_id, &d3dpp)
    } else {
        backend.reset_device(dev_id, &d3dpp)
    };

    match res {
        Ok(()) => Ok(()),
        Err(hr) => Err(VlcError::Generic(format!(
            "IDirect3DDevice9_Reset failed! (hr=0x{hr:X})"
        ))),
    }
}

/// Creates and configures a D3D9 decoder device (`D3D9_CreateDevice`).
pub fn d3d9_create_device(
    backend: &mut dyn D3d9Backend,
    opts: &D3d9CreateOptions,
) -> VlcResult<D3d9DecoderDeviceSys> {
    let mut sys = D3d9DecoderDeviceSys {
        opaque: opts.opaque,
        cleanup_device_cb: None,
        dec_device: D3d9DecoderDevice::default(),
        log_messages: Vec::new(),
    };

    let result = d3d9_create_device_inner(backend, opts, &mut sys);
    match result {
        Ok(()) => Ok(sys),
        Err(err) => {
            if let Some(cleanup) = sys.cleanup_device_cb {
                cleanup(sys.opaque);
            }
            Err(err)
        }
    }
}

fn d3d9_create_device_inner(
    backend: &mut dyn D3d9Backend,
    opts: &D3d9CreateOptions,
    sys: &mut D3d9DecoderDeviceSys,
) -> VlcResult<()> {
    #[allow(unused_mut)]
    let mut device_type = D3dDevType::Hal;
    let engine_type = opts.engine_type.unwrap_or(LibvlcVideoEngine::Disable);
    let setup_cb = if engine_type == LibvlcVideoEngine::D3d9 {
        opts.setup_cb
    } else {
        None
    };

    let mut adapter_to_use: i32;
    if let Some(setup) = setup_cb {
        // External rendering path
        let mut extern_out = VideoSetupDeviceInfoD3d9::default();
        sys.cleanup_device_cb = opts.cleanup_cb;
        let cfg = VideoSetupDeviceCfg {
            hardware_decoding: true,
        };
        if !setup(&mut sys.opaque, &cfg, &mut extern_out) {
            return Err(VlcError::Generic("external D3D9 setup callback failed".into()));
        }
        let external_id = extern_out.device_id.ok_or_else(|| {
            VlcError::Generic("external D3D9 setup returned no device handle".into())
        })?;
        d3d9_clone_external(backend, &mut sys.dec_device.hd3d, external_id);
        adapter_to_use = extern_out.adapter;
    } else if matches!(
        engine_type,
        LibvlcVideoEngine::Disable | LibvlcVideoEngine::D3d9 | LibvlcVideoEngine::OpenGl
    ) {
        // Internal rendering path
        if let Err(err) = d3d9_create(
            backend,
            &mut sys.dec_device.hd3d,
            &mut sys.log_messages,
        ) {
            sys.log_messages
                .push("Direct3D9 could not be initialized".to_string());
            return Err(err);
        }
        adapter_to_use = -1;
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported video engine for D3D9: {engine_type:?}"
        )));
    }

    let obj_id = sys
        .dec_device
        .hd3d
        .obj_id
        .ok_or_else(|| VlcError::Generic("missing IDirect3D9 handle".into()))?;

    if adapter_to_use == -1 {
        adapter_to_use = D3DADAPTER_DEFAULT as i32;
        #[cfg(debug_assertions)]
        {
            // Check for 'NVIDIA PerfHUD' adapter in debug builds (`#ifndef NDEBUG`).
            let count = backend.get_adapter_count(obj_id);
            for adapter in 0..count {
                if let Ok(ident) = backend.get_adapter_identifier(obj_id, adapter, 0) {
                    if ident.description.contains("PerfHUD") {
                        adapter_to_use = adapter as i32;
                        device_type = D3dDevType::Ref;
                        break;
                    }
                }
            }
        }
    }

    let adapter_u32 = u32::try_from(adapter_to_use)
        .map_err(|_| VlcError::InvalidArg(format!("invalid adapter index: {adapter_to_use}")))?;

    let caps = backend
        .get_device_caps(obj_id, adapter_u32, device_type)
        .map_err(|hr| {
            let msg = format!("Could not read adapter capabilities. (hr=0x{hr:X})");
            sys.log_messages.push(msg.clone());
            VlcError::Generic(msg)
        })?;
    sys.dec_device.d3ddev.caps = caps;
    sys.log_messages.push(format!(
        "D3D9 device caps 0x{:X} / 0x{:X}",
        caps.dev_caps, caps.dev_caps2
    ));

    if (caps.dev_caps2 & D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES) == 0 {
        let msg = "Device does not support stretching from textures.".to_string();
        sys.log_messages.push(msg.clone());
        return Err(VlcError::Unsupported(msg));
    }

    sys.dec_device.d3ddev.adapter_id = adapter_u32;

    let d3dpp = fill_presentation_parameters(opts.virtual_screen_width, opts.virtual_screen_height);

    match backend.get_adapter_identifier(obj_id, adapter_u32, 0) {
        Ok(ident) => {
            sys.log_messages.push(format!(
                "Direct3d9 Device: {} {:x} {:x} {:x}",
                ident.description, ident.vendor_id, ident.device_id, ident.revision
            ));
            sys.dec_device.d3ddev.identifier = ident;
        }
        Err(_) => {
            sys.log_messages
                .push("IDirect3D9_GetAdapterIdentifier failed".to_string());
        }
    }

    let thread_modes = [D3DCREATE_MULTITHREADED, 0];
    let vertex_modes = [
        D3DCREATE_HARDWARE_VERTEXPROCESSING | D3DCREATE_PUREDEVICE,
        D3DCREATE_HARDWARE_VERTEXPROCESSING,
        D3DCREATE_MIXED_VERTEXPROCESSING,
        D3DCREATE_SOFTWARE_VERTEXPROCESSING,
    ];

    let mut last_hr: u32 = 0;
    for &t_mode in &thread_modes {
        for &v_mode in &vertex_modes {
            let creation_flags = t_mode | v_mode;
            let res = if sys.dec_device.hd3d.use_ex {
                backend.create_device_ex(obj_id, adapter_u32, device_type, creation_flags, &d3dpp)
            } else {
                backend.create_device(obj_id, adapter_u32, device_type, creation_flags, &d3dpp)
            };

            match res {
                Ok(dev_id) => {
                    sys.dec_device.d3ddev.dev_id = Some(dev_id);
                    sys.dec_device.d3ddev.creation_flags = creation_flags;
                    sys.dec_device.d3ddev.device_type = Some(device_type);
                    return Ok(());
                }
                Err(hr) => last_hr = hr,
            }
        }
    }

    let msg = format!(
        "failed to create the D3D9{} device {}/{}. (hr=0x{last_hr:X})",
        if sys.dec_device.hd3d.use_ex { "Ex" } else { "" },
        adapter_u32,
        device_type as u32
    );
    sys.log_messages.push(msg.clone());
    Err(VlcError::Generic(msg))
}

/// Releases the D3D9 device, D3D9 handle, and invokes any external cleanup callback (`D3D9_ReleaseDevice`).
pub fn d3d9_release_device(backend: &mut dyn D3d9Backend, mut sys: D3d9DecoderDeviceSys) {
    if let Some(dev_id) = sys.dec_device.d3ddev.dev_id.take() {
        backend.release_device(dev_id);
    }
    d3d9_destroy(backend, &mut sys.dec_device.hd3d);
    if let Some(cleanup) = sys.cleanup_device_cb {
        cleanup(sys.opaque);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockD3d9Backend {
        allow_ex: bool,
        allow_create: bool,
        stretch_rect_supported: bool,
        allowed_creation_flags: Vec<u32>,
        adapters: Vec<D3dAdapterIdentifier9>,
        next_id: u64,
        d3d9_refs: usize,
        dev_refs: usize,
        reset_ex_calls: usize,
        reset_calls: usize,
    }

    impl Default for MockD3d9Backend {
        fn default() -> Self {
            Self {
                allow_ex: true,
                allow_create: true,
                stretch_rect_supported: true,
                allowed_creation_flags: vec![
                    D3DCREATE_MULTITHREADED | D3DCREATE_HARDWARE_VERTEXPROCESSING,
                ],
                adapters: vec![D3dAdapterIdentifier9 {
                    description: "Mock GPU".into(),
                    vendor_id: 0x10DE,
                    device_id: 0x1234,
                    revision: 1,
                }],
                next_id: 1,
                d3d9_refs: 0,
                dev_refs: 0,
                reset_ex_calls: 0,
                reset_calls: 0,
            }
        }
    }

    impl D3d9Backend for MockD3d9Backend {
        fn direct3d_create9_ex(&mut self, _sdk_version: u32) -> Result<u64, u32> {
            if self.allow_ex {
                let id = self.next_id;
                self.next_id += 1;
                self.d3d9_refs += 1;
                Ok(id)
            } else {
                Err(0x8000_4005)
            }
        }

        fn direct3d_create9(&mut self, _sdk_version: u32) -> Option<u64> {
            if self.allow_create {
                let id = self.next_id;
                self.next_id += 1;
                self.d3d9_refs += 1;
                Some(id)
            } else {
                None
            }
        }

        fn query_d3d9_ex(&mut self, _obj_id: u64) -> bool {
            self.allow_ex
        }

        fn add_ref_d3d9(&mut self, _obj_id: u64) {
            self.d3d9_refs += 1;
        }

        fn release_d3d9(&mut self, _obj_id: u64) {
            self.d3d9_refs = self.d3d9_refs.saturating_sub(1);
        }

        fn get_adapter_count(&self, _obj_id: u64) -> u32 {
            self.adapters.len() as u32
        }

        fn get_adapter_identifier(
            &self,
            _obj_id: u64,
            adapter: u32,
            _flags: u32,
        ) -> Result<D3dAdapterIdentifier9, u32> {
            self.adapters
                .get(adapter as usize)
                .cloned()
                .ok_or(0x8876_086C)
        }

        fn get_device_caps(
            &self,
            _obj_id: u64,
            _adapter: u32,
            _device_type: D3dDevType,
        ) -> Result<D3dCaps9, u32> {
            Ok(D3dCaps9 {
                dev_caps: 0,
                dev_caps2: if self.stretch_rect_supported {
                    D3DDEVCAPS2_CAN_STRETCHRECT_FROM_TEXTURES
                } else {
                    0
                },
            })
        }

        fn create_device_ex(
            &mut self,
            _obj_id: u64,
            _adapter: u32,
            _device_type: D3dDevType,
            behavior_flags: u32,
            _presentation_params: &D3dPresentParameters,
        ) -> Result<u64, u32> {
            if self.allowed_creation_flags.contains(&behavior_flags) {
                let id = self.next_id;
                self.next_id += 1;
                self.dev_refs += 1;
                Ok(id)
            } else {
                Err(0x8876_086C)
            }
        }

        fn create_device(
            &mut self,
            _obj_id: u64,
            _adapter: u32,
            _device_type: D3dDevType,
            behavior_flags: u32,
            _presentation_params: &D3dPresentParameters,
        ) -> Result<u64, u32> {
            if self.allowed_creation_flags.contains(&behavior_flags) {
                let id = self.next_id;
                self.next_id += 1;
                self.dev_refs += 1;
                Ok(id)
            } else {
                Err(0x8876_086C)
            }
        }

        fn reset_device_ex(
            &mut self,
            _dev_id: u64,
            _presentation_params: &D3dPresentParameters,
        ) -> Result<(), u32> {
            self.reset_ex_calls += 1;
            Ok(())
        }

        fn reset_device(
            &mut self,
            _dev_id: u64,
            _presentation_params: &D3dPresentParameters,
        ) -> Result<(), u32> {
            self.reset_calls += 1;
            Ok(())
        }

        fn release_device(&mut self, _dev_id: u64) {
            self.dev_refs = self.dev_refs.saturating_sub(1);
        }
    }

    #[test]
    fn format_table_lookup_and_opaque_checks() {
        let nv12 = d3d9_format_fourcc(D3DFMT_NV12).expect("NV12 should exist");
        assert_eq!(nv12.name, "NV12");
        assert_eq!(nv12.vlc_chroma, VLC_CODEC_NV12);

        let bgra = d3d9_format_fourcc(D3DFMT_A8R8G8B8).expect("A8R8G8B8 should exist");
        assert_eq!(bgra.name, "A8R8G8B8");
        assert_eq!(bgra.vlc_chroma, VLC_CODEC_BGRA);

        assert!(d3d9_format_fourcc(0xDEAD_BEEF).is_none());
        assert!(is_d3d9_opaque(VLC_CODEC_D3D9_OPAQUE));
        assert!(is_d3d9_opaque(VLC_CODEC_D3D9_OPAQUE_10B));
        assert!(!is_d3d9_opaque(VLC_CODEC_NV12));
    }

    #[test]
    fn create_reset_and_release_device_ex_fallback_to_hw_vp() {
        let mut backend = MockD3d9Backend::default();
        let opts = D3d9CreateOptions {
            engine_type: Some(LibvlcVideoEngine::D3d9),
            virtual_screen_width: 1920,
            virtual_screen_height: 1080,
            ..Default::default()
        };

        let sys = d3d9_create_device(&mut backend, &opts).expect("device creation should succeed");
        assert!(sys.dec_device.hd3d.use_ex);
        assert_eq!(
            sys.dec_device.d3ddev.creation_flags,
            D3DCREATE_MULTITHREADED | D3DCREATE_HARDWARE_VERTEXPROCESSING
        );
        assert_eq!(backend.d3d9_refs, 1);
        assert_eq!(backend.dev_refs, 1);

        d3d9_reset_device(&mut backend, &sys.dec_device, 1920, 1080)
            .expect("reset ex should succeed");
        assert_eq!(backend.reset_ex_calls, 1);
        assert_eq!(backend.reset_calls, 0);

        d3d9_release_device(&mut backend, sys);
        assert_eq!(backend.d3d9_refs, 0);
        assert_eq!(backend.dev_refs, 0);
    }

    #[test]
    fn create_device_rejects_missing_stretchrect_cap() {
        let mut backend = MockD3d9Backend {
            stretch_rect_supported: false,
            ..Default::default()
        };
        let opts = D3d9CreateOptions {
            engine_type: Some(LibvlcVideoEngine::Disable),
            ..Default::default()
        };

        let err = d3d9_create_device(&mut backend, &opts)
            .err()
            .expect("missing stretchrect capability must fail");
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn pic_context_refcounts_copy_and_destroy() {
        let surface = D3d9Surface::new(42, D3DFMT_NV12);
        let vctx = VlcVideoContext::new(D3DFMT_NV12);
        let ctx = D3d9PicContext {
            s: PictureContextHeader {
                vctx: Some(Arc::clone(&vctx)),
            },
            picsys: PictureSysD3d9 {
                surface: Some(Arc::clone(&surface)),
            },
        };

        let pic = D3d9Picture {
            context: Some(ctx.clone()),
            has_p_sys: false,
        };
        assert_eq!(
            active_d3d9_picture_sys(&pic)
                .unwrap()
                .surface
                .as_ref()
                .unwrap()
                .id,
            42
        );

        let copied = d3d9_pic_context_copy(&ctx);
        assert_eq!(surface.ref_count(), 2);
        assert_eq!(vctx.ref_count(), 2);

        d3d9_pic_context_destroy(copied);
        assert_eq!(surface.ref_count(), 1);
        assert_eq!(vctx.ref_count(), 1);
    }
}
