//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/avcodec.c` (~252 LOC).
//!
//! VDPAU hardware-accelerated video decoder backend (`vlc_va_t`) for libavcodec.
//!
//! Upstream provenance:
//! - File: `modules/hw/vdpau/avcodec.c`
//! - Copyright (C) 2012-2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// FourCC for VDPAU hardware video surfaces (`VLC_CODEC_VDPAU_VIDEO`).
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");

/// Pool-exhaustion sleep interval (`VOUT_OUTMEM_SLEEP = VLC_TICK_FROM_MS(20)`).
pub const VOUT_OUTMEM_SLEEP: VlcTick = vlc_tick_from_ms(20);

/// FFmpeg hwaccel flag allowing high bit-depth decoding (`AV_HWACCEL_FLAG_ALLOW_HIGH_DEPTH`).
pub const AV_HWACCEL_FLAG_ALLOW_HIGH_DEPTH: u32 = 1 << 1;

/// VLC module subcategory (`SUBCAT_INPUT_VCODEC`).
pub const SUBCAT_INPUT_VCODEC: u32 = 202;

/// VLC hardware decoder module priority (`set_va_callback(Open, 100)`).
pub const VDPAU_VA_PRIORITY: i32 = 100;

/// Minimum extra surfaces added to the VDPAU surface pool (`codec_refs + 2 * thread_count + 5`).
pub const VDPAU_BASE_EXTRA_SURFACES: u32 = 5;

/// Default reference frame count for codecs other than H.264, HEVC, and VP9.
pub const DEFAULT_CODEC_REFS: u32 = 2;

/// Reference frame count for HEVC (`AV_CODEC_ID_HEVC`).
pub const HEVC_CODEC_REFS: u32 = 16;

/// Reference frame count for VP9 (`AV_CODEC_ID_VP9`).
pub const VP9_CODEC_REFS: u32 = 8;

/// Static VLC module descriptor matching `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdpauModuleDescriptor {
    pub description: &'static str,
    pub subcategory: u32,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
}

pub const MODULE_DESCRIPTOR: VdpauModuleDescriptor = VdpauModuleDescriptor {
    description: "VDPAU video decoder",
    subcategory: SUBCAT_INPUT_VCODEC,
    capability: "hw decoder",
    priority: VDPAU_VA_PRIORITY,
    shortcut: "vdpau",
};

/// Opaque VDPAU device handle (`VdpDevice`).
pub type VdpDevice = u32;

/// Opaque VDPAU video surface handle (`VdpVideoSurface`).
pub type VdpVideoSurface = u32;

/// Opaque VDPAU `GetProcAddress` symbol/table handle passed to `av_vdpau_bind_context`.
pub type VdpProcAddressHandle = u64;

/// VDPAU status codes (`VdpStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpStatus {
    Ok,
    NoInitialization,
    InvalidHandle,
    InvalidPointer,
    InvalidChromaType,
    InvalidSize,
    Resources,
    DisplayPreempted,
    NoImplementation,
    Error,
}

impl VdpStatus {
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Ok)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "The operation completed successfully.",
            Self::NoInitialization => "The display was not initialized.",
            Self::InvalidHandle => "An invalid handle value was provided.",
            Self::InvalidPointer => "An invalid pointer was provided.",
            Self::InvalidChromaType => "An invalid/unsupported VdpChromaType value was supplied.",
            Self::InvalidSize => "An invalid/unsupported size was supplied.",
            Self::Resources => "The system does not have enough resources to complete the operation.",
            Self::DisplayPreempted => "The display was preempted.",
            Self::NoImplementation => "The backend has no implementation for this operation.",
            Self::Error => "A catch-all error occurred.",
        }
    }
}

impl fmt::Display for VdpStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// VDPAU chroma types (`VdpChromaType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpChromaType {
    #[default]
    Type420,
    Type422,
    Type444,
    Type420_16,
    Type422_16,
    Type444_16,
}

/// VDPAU function identifiers (`VdpFuncId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VdpFuncId {
    GetProcAddress,
    VideoSurfaceCreate,
    VideoSurfaceDestroy,
    Other(u32),
}

/// VDPAU picture structure for video mixer fields (`VdpVideoMixerPictureStructure`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VdpVideoMixerPictureStructure {
    #[default]
    Frame,
    TopField,
    BottomField,
}

/// VDPAU procamp color-adjustment parameters (`VdpProcamp`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VdpProcamp {
    pub struct_version: u32,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub hue: f32,
}

impl Default for VdpProcamp {
    fn default() -> Self {
        Self {
            struct_version: 0,
            brightness: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            hue: 0.0,
        }
    }
}

/// FFmpeg hardware pixel format (`enum AVPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvPixelFormat {
    Vdpau,
    Vaapi,
    Dxva2Vld,
    D3d11,
    Other(u32),
}

/// FFmpeg codec identifier (`enum AVCodecID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvCodecId {
    H264,
    Hevc,
    Vp9,
    Mpeg1Video,
    Mpeg2Video,
    Mpeg4,
    Vc1,
    Wmv3,
    Other(u32),
}

/// VLC decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    Vdpau,
    Other(u32),
}

/// VLC video context type (`enum vlc_video_context_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVideoContextType {
    None,
    Vdpau,
    Other(u32),
}

/// Operations table for a VLC video context (`struct vlc_video_context_operations`).
#[derive(Debug, Copy, Clone, Default)]
pub struct VlcVideoContextOperations {
    pub destroy: Option<fn(&mut VdpChromaType)>,
}

/// Equivalent of `const struct vlc_video_context_operations vdpau_vctx_ops = { NULL };`.
pub const VDPAU_VCTX_OPS: VlcVideoContextOperations = VlcVideoContextOperations { destroy: None };

/// VDPAU driver/backend interface replacing `vdp_t` and `av_vdpau_*` C calls in pure safe Rust.
pub trait VdpauDriver: Send + Sync {
    /// Returns a human-readable error message (`vdp_get_error_string`).
    fn get_error_string(&self, status: VdpStatus) -> &'static str {
        status.as_str()
    }

    /// Resolves a VDPAU function handle (`vdp_get_proc_address`).
    fn get_proc_address(
        &self,
        device: VdpDevice,
        func_id: VdpFuncId,
    ) -> Result<VdpProcAddressHandle, VdpStatus>;

    /// Allocates a VDPAU video surface (`vdp_video_surface_create`).
    fn video_surface_create(
        &self,
        device: VdpDevice,
        chroma_type: VdpChromaType,
        width: u32,
        height: u32,
    ) -> Result<VdpVideoSurface, VdpStatus>;

    /// Destroys a VDPAU video surface (`vdp_video_surface_destroy`).
    fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus;

    /// Computes surface parameters from the codec context (`av_vdpau_get_surface_parameters`).
    fn get_surface_parameters(&self, avctx: &AvCodecContext) -> Option<(VdpChromaType, u32, u32)> {
        if avctx.coded_width == 0 || avctx.coded_height == 0 {
            return None;
        }
        Some((avctx.chroma_type, avctx.coded_width, avctx.coded_height))
    }

    /// Binds a VDPAU context to `avctx` (`av_vdpau_bind_context`).
    fn bind_context(
        &self,
        device: VdpDevice,
        get_proc_address: VdpProcAddressHandle,
        flags: u32,
    ) -> Result<VdpauHwaccelContext, VdpStatus> {
        Ok(VdpauHwaccelContext {
            device,
            get_proc_address,
            flags,
        })
    }
}

/// In-memory deterministic VDPAU driver useful for pure-Rust pipelines and unit tests.
#[derive(Debug)]
pub struct VirtualVdpauDriver {
    next_surface: AtomicUsize,
    max_surfaces: Option<usize>,
    active_surfaces: Mutex<Vec<VdpVideoSurface>>,
    fail_proc_address: bool,
    fail_bind_context: bool,
}

impl Default for VirtualVdpauDriver {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VirtualVdpauDriver {
    pub fn new(max_surfaces: Option<usize>) -> Self {
        Self {
            next_surface: AtomicUsize::new(1),
            max_surfaces,
            active_surfaces: Mutex::new(Vec::new()),
            fail_proc_address: false,
            fail_bind_context: false,
        }
    }

    pub fn with_proc_address_failure(mut self, fail: bool) -> Self {
        self.fail_proc_address = fail;
        self
    }

    pub fn with_bind_context_failure(mut self, fail: bool) -> Self {
        self.fail_bind_context = fail;
        self
    }

    pub fn active_surface_count(&self) -> usize {
        self.active_surfaces
            .lock()
            .map(|guard| guard.len())
            .unwrap_or(0)
    }
}

impl VdpauDriver for VirtualVdpauDriver {
    fn get_proc_address(
        &self,
        device: VdpDevice,
        func_id: VdpFuncId,
    ) -> Result<VdpProcAddressHandle, VdpStatus> {
        if self.fail_proc_address || device == 0 {
            return Err(VdpStatus::InvalidHandle);
        }
        let tag = match func_id {
            VdpFuncId::GetProcAddress => 1,
            VdpFuncId::VideoSurfaceCreate => 2,
            VdpFuncId::VideoSurfaceDestroy => 3,
            VdpFuncId::Other(v) => u64::from(v),
        };
        Ok(((device as u64) << 32) | tag)
    }

    fn video_surface_create(
        &self,
        device: VdpDevice,
        _chroma_type: VdpChromaType,
        width: u32,
        height: u32,
    ) -> Result<VdpVideoSurface, VdpStatus> {
        if device == 0 {
            return Err(VdpStatus::InvalidHandle);
        }
        if width == 0 || height == 0 {
            return Err(VdpStatus::InvalidSize);
        }
        let mut active = self
            .active_surfaces
            .lock()
            .map_err(|_| VdpStatus::Error)?;
        if let Some(limit) = self.max_surfaces {
            if active.len() >= limit {
                return Err(VdpStatus::Resources);
            }
        }
        let id = self.next_surface.fetch_add(1, Ordering::Relaxed) as VdpVideoSurface;
        active.push(id);
        Ok(id)
    }

    fn video_surface_destroy(&self, surface: VdpVideoSurface) -> VdpStatus {
        let Ok(mut active) = self.active_surfaces.lock() else {
            return VdpStatus::Error;
        };
        if let Some(pos) = active.iter().position(|&s| s == surface) {
            active.swap_remove(pos);
            VdpStatus::Ok
        } else {
            VdpStatus::InvalidHandle
        }
    }

    fn bind_context(
        &self,
        device: VdpDevice,
        get_proc_address: VdpProcAddressHandle,
        flags: u32,
    ) -> Result<VdpauHwaccelContext, VdpStatus> {
        if self.fail_bind_context {
            return Err(VdpStatus::NoImplementation);
        }
        Ok(VdpauHwaccelContext {
            device,
            get_proc_address,
            flags,
        })
    }
}

/// VDPAU decoder device (`vdpau_decoder_device_t` / `struct vlc_vdp_device`).
#[derive(Clone)]
pub struct VdpauDecoderDevice {
    pub vdp: Arc<dyn VdpauDriver>,
    pub device: VdpDevice,
}

impl fmt::Debug for VdpauDecoderDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VdpauDecoderDevice")
            .field("device", &self.device)
            .finish()
    }
}

/// Generic VLC decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<VdpauDecoderDevice>,
}

impl VlcDecoderDevice {
    pub fn new_vdpau(vdp: Arc<dyn VdpauDriver>, device: VdpDevice) -> Self {
        Self {
            device_type: VlcDecoderDeviceType::Vdpau,
            opaque: Some(VdpauDecoderDevice { vdp, device }),
        }
    }
}

/// Equivalent of `GetVDPAUOpaqueDevice(vlc_decoder_device *device)`.
pub fn get_vdpau_opaque_device(device: Option<&VlcDecoderDevice>) -> Option<&VdpauDecoderDevice> {
    let dev = device?;
    if dev.device_type != VlcDecoderDeviceType::Vdpau {
        return None;
    }
    dev.opaque.as_ref()
}

/// VLC video context (`vlc_video_context`) holding `VdpChromaType` private data.
#[derive(Debug)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub dec_device: VlcDecoderDevice,
    pub private_chroma: Mutex<VdpChromaType>,
    pub ops: VlcVideoContextOperations,
}

impl VlcVideoContext {
    /// Equivalent of `vlc_video_context_Create(dec_device, VLC_VIDEO_CONTEXT_VDPAU, ...)`.
    pub fn create(
        dec_device: &VlcDecoderDevice,
        context_type: VlcVideoContextType,
        ops: VlcVideoContextOperations,
    ) -> VlcResult<Arc<Self>> {
        Ok(Arc::new(Self {
            context_type,
            dec_device: dec_device.clone(),
            private_chroma: Mutex::new(VdpChromaType::default()),
            ops,
        }))
    }

    /// Equivalent of `vlc_video_context_GetPrivate(vctx, VLC_VIDEO_CONTEXT_VDPAU)`.
    pub fn set_private_chroma(
        &self,
        expected_type: VlcVideoContextType,
        chroma: VdpChromaType,
    ) -> VlcResult<()> {
        if self.context_type != expected_type {
            return Err(VlcError::InvalidArg("mismatched video context type".into()));
        }
        let mut guard = self
            .private_chroma
            .lock()
            .map_err(|_| VlcError::Generic("video context lock poisoned".into()))?;
        *guard = chroma;
        Ok(())
    }

    pub fn private_chroma(&self) -> Option<VdpChromaType> {
        self.private_chroma.lock().ok().map(|g| *g)
    }
}

/// Bound FFmpeg VDPAU hardware context (`AVVDPAUContext` stored in `avctx->hwaccel_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdpauHwaccelContext {
    pub device: VdpDevice,
    pub get_proc_address: VdpProcAddressHandle,
    pub flags: u32,
}

/// Subset of `AVCodecContext` fields used by `avcodec.c`.
#[derive(Debug, Clone)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub refs: u32,
    pub thread_count: u32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub chroma_type: VdpChromaType,
    pub hwaccel_context: Option<VdpauHwaccelContext>,
}

impl AvCodecContext {
    pub fn new(codec_id: AvCodecId, width: u32, height: u32) -> Self {
        Self {
            codec_id,
            refs: DEFAULT_CODEC_REFS,
            thread_count: 1,
            coded_width: width,
            coded_height: height,
            chroma_type: VdpChromaType::Type420,
            hwaccel_context: None,
        }
    }
}

/// Subset of `AVFrame` fields used by `Lock()` (`frame->data[3]`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvFrame {
    pub data_3: Option<VdpVideoSurface>,
}

/// Subset of `video_format_t` fields updated in `Open()`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Shared VDPAU video frame (`vlc_vdp_video_frame_t`) with atomic refcounting.
#[derive(Debug)]
pub struct VlcVdpVideoFrame {
    pub surface: VdpVideoSurface,
    pub refs: AtomicUsize,
}

impl VlcVdpVideoFrame {
    pub fn new(surface: VdpVideoSurface) -> Self {
        Self {
            surface,
            refs: AtomicUsize::new(1),
        }
    }

    pub fn ref_count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

/// VDPAU video field context (`vlc_vdp_video_field_t`) attached to a `picture_t`.
#[derive(Debug)]
pub struct VlcVdpVideoField {
    pub vctx: Arc<VlcVideoContext>,
    pub frame: Arc<VlcVdpVideoFrame>,
    pub structure: VdpVideoMixerPictureStructure,
    pub procamp: VdpProcamp,
    pub sharpen: f32,
}

impl VlcVdpVideoField {
    /// Wraps a VDPAU video surface (`vlc_vdp_video_create`).
    pub fn create(vctx: Arc<VlcVideoContext>, surface: VdpVideoSurface) -> Self {
        Self {
            vctx,
            frame: Arc::new(VlcVdpVideoFrame::new(surface)),
            structure: VdpVideoMixerPictureStructure::default(),
            procamp: VdpProcamp::default(),
            sharpen: 0.0,
        }
    }

    /// Performs a shallow copy sharing the underlying `VlcVdpVideoFrame` (`vlc_vdp_video_copy`).
    pub fn shallow_copy(&self) -> Self {
        self.frame.refs.fetch_add(1, Ordering::AcqRel);
        Self {
            vctx: Arc::clone(&self.vctx),
            frame: Arc::clone(&self.frame),
            structure: self.structure,
            procamp: self.procamp,
            sharpen: self.sharpen,
        }
    }

    pub fn surface(&self) -> VdpVideoSurface {
        self.frame.surface
    }
}

impl Drop for VlcVdpVideoField {
    fn drop(&mut self) {
        self.frame.refs.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Output VLC picture (`picture_t`) receiving `pic->context`.
#[derive(Debug, Default)]
pub struct Picture {
    pub context: Option<VlcVdpVideoField>,
}

/// Configuration passed into `Open(vlc_va_t *va, struct vlc_va_cfg *cfg)`.
pub struct VlcVaCfg<'a> {
    pub avctx: &'a mut AvCodecContext,
    pub hwfmt: AvPixelFormat,
    pub dec_device: Option<&'a VlcDecoderDevice>,
    pub video_fmt_out: &'a mut VideoFormat,
    pub vctx_out: Option<Arc<VlcVideoContext>>,
    /// Bounded retries when the surface pool is full (0 = non-blocking check, avoiding stalls).
    pub max_wait_retries: usize,
    /// Delay per retry when `max_wait_retries > 0` (defaults to `VOUT_OUTMEM_SLEEP`).
    pub wait_step: Duration,
}

impl<'a> VlcVaCfg<'a> {
    pub fn new(
        avctx: &'a mut AvCodecContext,
        hwfmt: AvPixelFormat,
        dec_device: Option<&'a VlcDecoderDevice>,
        video_fmt_out: &'a mut VideoFormat,
    ) -> Self {
        Self {
            avctx,
            hwfmt,
            dec_device,
            video_fmt_out,
            vctx_out: None,
            max_wait_retries: 0,
            wait_step: Duration::from_micros(VOUT_OUTMEM_SLEEP as u64),
        }
    }
}

/// Trait matching `struct vlc_va_operations` (`get` and `close`).
pub trait VlcVaOperations {
    fn get(
        &mut self,
        pic: &mut Picture,
        ctx: Option<&AvCodecContext>,
        frame: &mut AvFrame,
    ) -> VlcResult<()>;

    fn close(&mut self, ctx: Option<&mut AvCodecContext>);
}

/// Internal state (`vlc_va_sys_t`) for the VDPAU `vlc_va_t` instance.
#[derive(Debug)]
pub struct VlcVaSys {
    pub chroma_type: VdpChromaType,
    pub hwaccel_context: Option<VdpauHwaccelContext>,
    pub width: u32,
    pub height: u32,
    pub vctx: Arc<VlcVideoContext>,
    pub pool: Vec<VlcVdpVideoField>,
}

/// Pure-Rust VDPAU `vlc_va_t` instance created by `open()`.
#[derive(Debug)]
pub struct VlcVaVdpau {
    pub sys: VlcVaSys,
    vdpau_decoder: VdpauDecoderDevice,
    max_wait_retries: usize,
    wait_step: Duration,
    errors: Vec<String>,
    closed: bool,
}

/// Computes the codec reference surface count from `AVCodecContext`.
pub const fn codec_ref_frames(codec_id: AvCodecId, avctx_refs: u32) -> u32 {
    match codec_id {
        AvCodecId::H264 => avctx_refs,
        AvCodecId::Hevc => HEVC_CODEC_REFS,
        AvCodecId::Vp9 => VP9_CODEC_REFS,
        _ => DEFAULT_CODEC_REFS,
    }
}

/// Computes total VDPAU pool size: `codec_refs + 2 * thread_count + 5`.
pub fn compute_pool_size(avctx: &AvCodecContext) -> VlcResult<usize> {
    let codec_refs = codec_ref_frames(avctx.codec_id, avctx.refs);
    let threads_part = avctx
        .thread_count
        .checked_mul(2)
        .ok_or(VlcError::InvalidArg("thread_count overflow".into()))?;
    let total = codec_refs
        .checked_add(threads_part)
        .and_then(|v| v.checked_add(VDPAU_BASE_EXTRA_SURFACES))
        .ok_or(VlcError::InvalidArg("surface pool count overflow".into()))?;
    usize::try_from(total).map_err(|_| VlcError::NoMem)
}

fn create_surface(
    vdpau_decoder: &VdpauDecoderDevice,
    chroma_type: VdpChromaType,
    width: u32,
    height: u32,
    vctx: &Arc<VlcVideoContext>,
    errors: &mut Vec<String>,
) -> Option<VlcVdpVideoField> {
    match vdpau_decoder.vdp.video_surface_create(
        vdpau_decoder.device,
        chroma_type,
        width,
        height,
    ) {
        Ok(surface) => Some(VlcVdpVideoField::create(Arc::clone(vctx), surface)),
        Err(err) => {
            errors.push(format!(
                "video surface creation failure: {}",
                vdpau_decoder.vdp.get_error_string(err)
            ));
            None
        }
    }
}

fn destroy_pool(pool: &mut Vec<VlcVdpVideoField>, vdpau_decoder: &VdpauDecoderDevice) {
    let surfaces: Vec<VdpVideoSurface> = pool.iter().map(VlcVdpVideoField::surface).collect();
    pool.clear();
    for surface in surfaces {
        let _ = vdpau_decoder.vdp.video_surface_destroy(surface);
    }
}

impl VlcVaVdpau {
    /// Opens and initializes a VDPAU `vlc_va_t` instance (`Open`).
    pub fn open(cfg: &mut VlcVaCfg<'_>) -> VlcResult<Self> {
        if cfg.hwfmt != AvPixelFormat::Vdpau {
            return Err(VlcError::Generic("unsupported hardware pixel format".into()));
        }
        let Some(vdpau_decoder) = get_vdpau_opaque_device(cfg.dec_device).cloned() else {
            return Err(VlcError::Generic("missing VDPAU decoder device".into()));
        };

        let Some((chroma_type, width, height)) =
            vdpau_decoder.vdp.get_surface_parameters(cfg.avctx)
        else {
            return Err(VlcError::Generic(
                "av_vdpau_get_surface_parameters failed".into(),
            ));
        };

        cfg.video_fmt_out.i_chroma = VLC_CODEC_VDPAU_VIDEO;

        let refs = compute_pool_size(cfg.avctx)?;
        let dec_device = cfg
            .dec_device
            .ok_or_else(|| VlcError::Generic("missing decoder device".into()))?;
        let vctx = VlcVideoContext::create(dec_device, VlcVideoContextType::Vdpau, VDPAU_VCTX_OPS)?;
        vctx.set_private_chroma(VlcVideoContextType::Vdpau, chroma_type)?;

        let func = vdpau_decoder
            .vdp
            .get_proc_address(vdpau_decoder.device, VdpFuncId::GetProcAddress)
            .map_err(|err| {
                VlcError::Generic(format!(
                    "vdp_get_proc_address failed: {}",
                    vdpau_decoder.vdp.get_error_string(err)
                ))
            })?;

        let flags = AV_HWACCEL_FLAG_ALLOW_HIGH_DEPTH;
        let hwaccel_ctx = vdpau_decoder
            .vdp
            .bind_context(vdpau_decoder.device, func, flags)
            .map_err(|err| {
                VlcError::Generic(format!(
                    "av_vdpau_bind_context failed: {}",
                    vdpau_decoder.vdp.get_error_string(err)
                ))
            })?;
        cfg.avctx.hwaccel_context = Some(hwaccel_ctx.clone());

        let mut errors = Vec::new();
        let mut pool = Vec::with_capacity(refs);
        for _ in 0..refs {
            match create_surface(
                &vdpau_decoder,
                chroma_type,
                width,
                height,
                &vctx,
                &mut errors,
            ) {
                Some(field) => pool.push(field),
                None => break,
            }
        }

        let allocated = pool.len();
        let sys = VlcVaSys {
            chroma_type,
            hwaccel_context: Some(hwaccel_ctx),
            width,
            height,
            vctx: Arc::clone(&vctx),
            pool,
        };

        let mut va = Self {
            sys,
            vdpau_decoder,
            max_wait_retries: cfg.max_wait_retries,
            wait_step: cfg.wait_step,
            errors,
            closed: false,
        };

        if allocated < refs {
            va.errors.push("not enough video RAM".to_string());
            va.close(Some(cfg.avctx));
            return Err(VlcError::NoMem);
        }

        cfg.vctx_out = Some(vctx);
        Ok(va)
    }

    /// Scans the pool for an idle surface using atomic CAS (`GetSurface`).
    pub fn get_surface(&self) -> Option<VlcVdpVideoField> {
        for f in &self.sys.pool {
            if f.frame
                .refs
                .compare_exchange(1, 2, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                let field = f.shallow_copy();
                f.frame.refs.fetch_sub(1, Ordering::AcqRel);
                return Some(field);
            }
        }
        None
    }

    /// Acquires a free surface, retrying up to `max_wait_retries` with `wait_step` (`Get`).
    pub fn get_from_pool(&self) -> VlcResult<VlcVdpVideoField> {
        if let Some(field) = self.get_surface() {
            return Ok(field);
        }
        for _ in 0..self.max_wait_retries {
            if !self.wait_step.is_zero() {
                std::thread::sleep(self.wait_step);
            }
            if let Some(field) = self.get_surface() {
                return Ok(field);
            }
        }
        Err(VlcError::NoMem)
    }

    /// Locks a surface into `pic` and `frame` (`Lock`).
    pub fn lock(
        &mut self,
        pic: &mut Picture,
        _ctx: Option<&AvCodecContext>,
        frame: &mut AvFrame,
    ) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("VDPAU VA already closed".into()));
        }
        let field = self.get_from_pool()?;
        let surface = field.surface();
        pic.context = Some(field);
        frame.data_3 = Some(surface);
        Ok(())
    }

    /// Releases all surfaces and clears `ctx.hwaccel_context` (`Close`).
    pub fn close(&mut self, ctx: Option<&mut AvCodecContext>) {
        if self.closed {
            return;
        }
        self.closed = true;
        destroy_pool(&mut self.sys.pool, &self.vdpau_decoder);
        self.sys.hwaccel_context = None;
        if let Some(avctx) = ctx {
            avctx.hwaccel_context = None;
        }
    }

    pub fn pool_len(&self) -> usize {
        self.sys.pool.len()
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl VlcVaOperations for VlcVaVdpau {
    fn get(
        &mut self,
        pic: &mut Picture,
        ctx: Option<&AvCodecContext>,
        frame: &mut AvFrame,
    ) -> VlcResult<()> {
        self.lock(pic, ctx, frame)
    }

    fn close(&mut self, ctx: Option<&mut AvCodecContext>) {
        VlcVaVdpau::close(self, ctx);
    }
}

impl Drop for VlcVaVdpau {
    fn drop(&mut self) {
        if !self.closed {
            self.close(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_size_matches_upstream_codec_rules() {
        let mut h264 = AvCodecContext::new(AvCodecId::H264, 1920, 1080);
        h264.refs = 4;
        h264.thread_count = 2;
        assert_eq!(compute_pool_size(&h264).unwrap(), 4 + 2 * 2 + 5);

        let mut hevc = AvCodecContext::new(AvCodecId::Hevc, 3840, 2160);
        hevc.thread_count = 4;
        assert_eq!(compute_pool_size(&hevc).unwrap(), 16 + 2 * 4 + 5);

        let mut vp9 = AvCodecContext::new(AvCodecId::Vp9, 1280, 720);
        vp9.thread_count = 1;
        assert_eq!(compute_pool_size(&vp9).unwrap(), 8 + 2 * 1 + 5);

        let mut mpeg2 = AvCodecContext::new(AvCodecId::Mpeg2Video, 720, 576);
        mpeg2.thread_count = 1;
        assert_eq!(compute_pool_size(&mpeg2).unwrap(), 2 + 2 * 1 + 5);
    }

    #[test]
    fn open_lock_release_and_close_lifecycle() {
        let driver = Arc::new(VirtualVdpauDriver::default());
        let dec_device = VlcDecoderDevice::new_vdpau(driver.clone(), 42);
        let mut avctx = AvCodecContext::new(AvCodecId::Mpeg2Video, 1280, 720);
        avctx.thread_count = 1; // pool = 2 + 2 + 5 = 9
        let mut fmt_out = VideoFormat::default();

        let mut cfg = VlcVaCfg::new(&mut avctx, AvPixelFormat::Vdpau, Some(&dec_device), &mut fmt_out);
        let mut va = VlcVaVdpau::open(&mut cfg).expect("open should succeed");

        assert_eq!(cfg.video_fmt_out.i_chroma, VLC_CODEC_VDPAU_VIDEO);
        assert_eq!(va.pool_len(), 9);
        assert_eq!(driver.active_surface_count(), 9);
        assert!(cfg.avctx.hwaccel_context.is_some());
        assert_eq!(
            cfg.vctx_out.as_ref().and_then(|v| v.private_chroma()),
            Some(VdpChromaType::Type420)
        );

        let mut held = Vec::new();
        for _ in 0..9 {
            let mut pic = Picture::default();
            let mut frame = AvFrame::default();
            va.get(&mut pic, None, &mut frame)
                .expect("lock should acquire free surface");
            let surf = frame.data_3.expect("frame data[3] must contain surface");
            assert_eq!(pic.context.as_ref().unwrap().surface(), surf);
            assert_eq!(pic.context.as_ref().unwrap().frame.ref_count(), 2);
            held.push(pic);
        }

        // Pool is now exhausted.
        let mut extra_pic = Picture::default();
        let mut extra_frame = AvFrame::default();
        assert_eq!(
            va.get(&mut extra_pic, None, &mut extra_frame),
            Err(VlcError::NoMem)
        );

        // Dropping one picture returns its surface to the pool.
        let recycled_surface = held.pop().unwrap().context.as_ref().unwrap().surface();
        let mut reacquired_pic = Picture::default();
        let mut reacquired_frame = AvFrame::default();
        va.get(&mut reacquired_pic, None, &mut reacquired_frame)
            .expect("recycled surface should be reusable");
        assert_eq!(reacquired_frame.data_3, Some(recycled_surface));

        drop(held);
        drop(reacquired_pic);
        va.close(Some(&mut avctx));
        assert!(va.is_closed());
        assert!(avctx.hwaccel_context.is_none());
        assert_eq!(driver.active_surface_count(), 0);
    }

    #[test]
    fn open_cleans_up_on_insufficient_vram_and_invalid_inputs() {
        // Wrong hwfmt is rejected with Generic error.
        let driver = Arc::new(VirtualVdpauDriver::default());
        let dec_device = VlcDecoderDevice::new_vdpau(driver, 7);
        let mut avctx = AvCodecContext::new(AvCodecId::H264, 1920, 1080);
        let mut fmt_out = VideoFormat::default();
        let mut bad_cfg = VlcVaCfg::new(&mut avctx, AvPixelFormat::Vaapi, Some(&dec_device), &mut fmt_out);
        assert!(matches!(VlcVaVdpau::open(&mut bad_cfg), Err(VlcError::Generic(_))));

        // Surface cap smaller than required pool triggers VRAM cleanup and returns NoMem.
        let small_driver = Arc::new(VirtualVdpauDriver::new(Some(3)));
        let small_dev = VlcDecoderDevice::new_vdpau(small_driver.clone(), 9);
        let mut avctx2 = AvCodecContext::new(AvCodecId::Vp9, 1920, 1080);
        let mut fmt_out2 = VideoFormat::default();
        let mut cfg2 = VlcVaCfg::new(&mut avctx2, AvPixelFormat::Vdpau, Some(&small_dev), &mut fmt_out2);

        let res = VlcVaVdpau::open(&mut cfg2);
        assert_eq!(res.unwrap_err(), VlcError::NoMem);
        assert_eq!(small_driver.active_surface_count(), 0);
        assert!(avctx2.hwaccel_context.is_none());
    }

    #[test]
    fn constants_match_vlc_definitions() {
        assert_eq!(VLC_CODEC_VDPAU_VIDEO.to_bytes(), *b"VDVY");
        assert_eq!(VOUT_OUTMEM_SLEEP, 20_000);
        assert_eq!(MODULE_DESCRIPTOR.shortcut, "vdpau");
        assert_eq!(MODULE_DESCRIPTOR.priority, 100);
    }
}
