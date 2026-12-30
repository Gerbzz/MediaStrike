//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/vaapi.c`:
//! VAAPI helpers for the libavcodec hardware-accelerated video decoder.
//!
//! Upstream provenance:
//! - Source: `modules/codec/avcodec/vaapi.c` (and companion headers `va.h`, `vlc_vaapi.h`, `vlc_fourcc.h`)
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - Copyright (C) 2012-2014 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const VAAPI_MODULE_DESCRIPTION: &str = "VA-API video decoder";
pub const VAAPI_MODULE_SHORTCUT: &str = "vaapi";
pub const VAAPI_MODULE_PRIORITY: i32 = 100;

/// Invalid VAAPI object identifier (`VA_INVALID_ID`).
pub const VA_INVALID_ID: u32 = 0xffff_ffff;

/// VA render target formats (`VA_RT_FORMAT_*`).
pub const VA_RT_FORMAT_YUV420: u32 = 0x0000_0001;
pub const VA_RT_FORMAT_YUV420_10BPP: u32 = 0x0000_0100;

/// VA surface pixel fourcc constants (`VA_FOURCC_*`).
pub const VA_FOURCC_NV12: u32 = u32::from_le_bytes(*b"NV12");
pub const VA_FOURCC_P010: u32 = 0x3031_3050;

/// VA context flags and surface attribute flags.
pub const VA_PROGRESSIVE: i32 = 0x0000_0001;
pub const VA_SURFACE_ATTRIB_SETTABLE: u32 = 0x0000_0002;

/// Extra picture count required for AV1 playback/seeking to avoid deadlocks.
pub const AV1_EXTRA_PICTURES: u32 = 10;

/// Additional base work surfaces added on top of `ff_decode_get_hw_frames_ctx()`'s 1 surface
/// to guarantee 4 base work surfaces when `initial_pool_size > 0`.
pub const INITIAL_POOL_BASE_SURFACES_EXTRA: i32 = 3;

/// VLC opaque VAAPI surface chromas (`include/vlc_fourcc.h`).
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

/// Opaque VA display handle (`VADisplay`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VaDisplayId(pub usize);

/// VA configuration identifier (`VAConfigID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaConfigId(pub u32);

impl VaConfigId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

impl Default for VaConfigId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// VA surface identifier (`VASurfaceID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaSurfaceId(pub u32);

impl VaSurfaceId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

impl Default for VaSurfaceId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// VA context identifier (`VAContextID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaContextId(pub u32);

impl VaContextId {
    pub const INVALID: Self = Self(VA_INVALID_ID);

    pub const fn is_valid(self) -> bool {
        self.0 != VA_INVALID_ID
    }
}

impl Default for VaContextId {
    fn default() -> Self {
        Self::INVALID
    }
}

/// VA codec profile (`VAProfile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProfile {
    Av1Profile0,
    Av1Profile1,
    Other(i32),
}

/// VA decoding/processing entrypoint (`VAEntrypoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaEntrypoint {
    Vld,
    Other(i32),
}

/// VA surface attribute type (`VASurfaceAttribType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaSurfaceAttribType {
    PixelFormat,
    Other(i32),
}

/// Generic VA attribute value (`VAGenericValue`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VaGenericValue {
    Integer(i32),
}

/// VA surface creation attribute (`VASurfaceAttrib`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VaSurfaceAttrib {
    pub attrib_type: VaSurfaceAttribType,
    pub flags: u32,
    pub value: VaGenericValue,
}

/// Codec identifiers relevant to VAAPI probing (`enum AVCodecID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvCodecId {
    Av1,
    Other(u32),
}

/// Codec profile identifiers (`AVProfile` / `AV_PROFILE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvProfile {
    Av1Main,
    Av1High,
    Other(i32),
}

/// FFmpeg/libavutil pixel formats (`enum AVPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvPixelFormat {
    Vaapi,
    Yuv420p,
    Nv12,
    P010Le,
    P010Be,
    Yuv420p10Be,
    Yuv420p10Le,
    Vuyx,
    P012Le,
    P012Be,
    Y210Be,
    Y210Le,
    Y212Be,
    Y212Le,
    Xv30Be,
    Xv30Le,
    Xv36Be,
    Xv36Le,
    Other(i32),
}

impl AvPixelFormat {
    /// Human-readable name corresponding to `av_get_pix_fmt_name`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Vaapi => "vaapi",
            Self::Yuv420p => "yuv420p",
            Self::Nv12 => "nv12",
            Self::P010Le => "p010le",
            Self::P010Be => "p010be",
            Self::Yuv420p10Be => "yuv420p10be",
            Self::Yuv420p10Le => "yuv420p10le",
            Self::Vuyx => "vuyx",
            Self::P012Le => "p012le",
            Self::P012Be => "p012be",
            Self::Y210Be => "y210be",
            Self::Y210Le => "y210le",
            Self::Y212Be => "y212be",
            Self::Y212Le => "y212le",
            Self::Xv30Be => "xv30be",
            Self::Xv30Le => "xv30le",
            Self::Xv36Be => "xv36be",
            Self::Xv36Le => "xv36le",
            Self::Other(_) => "unknown",
        }
    }
}

/// Component descriptor (`AVComponentDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtComponent {
    pub depth: u8,
}

/// Pixel format descriptor (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvPixFmtDescriptor {
    pub nb_components: u8,
    pub comp: Vec<AvPixFmtComponent>,
}

/// Hardware frames pool configuration (`AVHWFramesContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvHwFramesContext {
    pub width: i32,
    pub height: i32,
    pub format: AvPixelFormat,
    pub sw_format: AvPixelFormat,
    pub initial_pool_size: i32,
}

/// Compares two `AvHwFramesContext` descriptors for video-context reuse (`AVHWFramesContextCompare`).
///
/// Returns `0` when dimensions, hardware/software pixel formats, and initial pool size all match,
/// or `1` when they differ.
pub fn av_hwframes_context_compare(c1: &AvHwFramesContext, c2: &AvHwFramesContext) -> i32 {
    if c1.width == c2.width
        && c1.height == c2.height
        && c1.format == c2.format
        && c1.sw_format == c2.sw_format
        && c1.initial_pool_size == c2.initial_pool_size
    {
        0
    } else {
        1
    }
}

/// Decoded hardware frame wrapper (`AVFrame`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvFrame {
    /// Hardware surface identifier stored in `frame->data[3]`.
    pub surface_id: VaSurfaceId,
    /// Number of attached side-data entries (`nb_side_data`).
    pub side_data_count: usize,
    /// Whether `opaque_ref` is held (`av_buffer_unref(&frame->opaque_ref)`).
    pub has_opaque_ref: bool,
    /// Whether the raw `opaque` pointer is set (`frame->opaque`).
    pub has_opaque: bool,
}

/// Minimal `AVCodecContext` subset required by VAAPI setup and frame allocation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub profile: AvProfile,
    pub coded_width: i32,
    pub coded_height: i32,
    pub hw_frames_ctx: Option<Arc<AvHwFramesContext>>,
}

/// Decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    Vaapi,
    Other(i32),
}

/// VLC decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub va_dpy: VaDisplayId,
}

/// Video output format (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoFormat {
    pub i_chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Counting semaphore mirroring `vlc_sem_t` for fixed-size VA surface pools.
#[derive(Debug)]
pub struct PoolSemaphore {
    state: Mutex<usize>,
    cv: Condvar,
}

impl PoolSemaphore {
    pub fn new(initial_count: usize) -> Self {
        Self {
            state: Mutex::new(initial_count),
            cv: Condvar::new(),
        }
    }

    /// Blocks until a permit is available, then consumes one (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut count = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = self.cv.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Non-blocking attempt to acquire a permit (`vlc_sem_trywait`).
    pub fn try_wait(&self) -> bool {
        let mut count = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Releases one permit back to the pool and wakes one waiter (`vlc_sem_post`).
    pub fn post(&self) {
        let mut count = self.state.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_add(1);
        self.cv.notify_one();
    }

    /// Returns the currently available permit count.
    pub fn count(&self) -> usize {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Private VAAPI video context payload (`struct vaapi_vctx`).
#[derive(Debug)]
pub struct VaapiVctx {
    pub va_dpy: VaDisplayId,
    pub hwframes_ref: Mutex<Arc<AvHwFramesContext>>,
    pub pool_sem: Arc<PoolSemaphore>,
    pub dynamic_pool: bool,
}

/// Video context (`vlc_video_context`) holding the `VaapiVctx` private state.
#[derive(Debug)]
pub struct VlcVideoContext {
    vaapi: VaapiVctx,
}

impl VlcVideoContext {
    pub fn new(
        va_dpy: VaDisplayId,
        hwframes_ref: Arc<AvHwFramesContext>,
    ) -> Arc<Self> {
        let dynamic_pool = hwframes_ref.initial_pool_size < 1;
        let sem_count = if hwframes_ref.initial_pool_size > 0 {
            hwframes_ref.initial_pool_size as usize
        } else {
            0
        };
        Arc::new(Self {
            vaapi: VaapiVctx {
                va_dpy,
                hwframes_ref: Mutex::new(hwframes_ref),
                pool_sem: Arc::new(PoolSemaphore::new(sem_count)),
                dynamic_pool,
            },
        })
    }

    /// Accesses the `VaapiVctx` private payload (`vlc_video_context_GetPrivate(..., VLC_VIDEO_CONTEXT_VAAPI)`).
    pub fn vaapi(&self) -> &VaapiVctx {
        &self.vaapi
    }

    /// Returns a cloned handle to the current `AvHwFramesContext`.
    pub fn hwframes_ref(&self) -> Arc<AvHwFramesContext> {
        self.vaapi
            .hwframes_ref
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Atomically replaces the stored `hwframes_ref` when reusing a video context.
    pub fn replace_hwframes_ref(&self, new_ref: Arc<AvHwFramesContext>) {
        let mut guard = self
            .vaapi
            .hwframes_ref
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = new_ref;
    }
}

/// Per-picture VAAPI context (`struct vaapi_pic_context`).
#[derive(Debug, Clone)]
pub struct VaapiPicContext {
    pub vctx: Arc<VlcVideoContext>,
    pub surface: VaSurfaceId,
    pub va_dpy: VaDisplayId,
}

/// Decoder picture context wrapping `VaapiPicContext` and its backing `AvFrame` (`vaapi_dec_pic_context`).
///
/// Dropping a non-cloned (`cloned == false`) context for a non-dynamic pool releases one slot on
/// `vaapi_vctx.pool_sem` (`vaapi_dec_pic_context_destroy`).
#[derive(Debug)]
pub struct VaapiDecPicContext {
    pub ctx: VaapiPicContext,
    pub avframe: AvFrame,
    pub cloned: bool,
}

impl VaapiDecPicContext {
    /// Clones this picture context (`vaapi_dec_pic_context_copy`).
    ///
    /// The copy holds `vctx` via `Arc::clone`, clones `avframe`, and sets `cloned = true` so
    /// dropping the copy does not double-post `pool_sem`.
    pub fn copy(&self) -> Self {
        Self {
            ctx: self.ctx.clone(),
            avframe: self.avframe.clone(),
            cloned: true,
        }
    }
}

impl Drop for VaapiDecPicContext {
    fn drop(&mut self) {
        let vaapi_vctx = self.ctx.vctx.vaapi();
        if !self.cloned && !vaapi_vctx.dynamic_pool {
            vaapi_vctx.pool_sem.post();
        }
    }
}

/// Minimal `picture_t` wrapper carrying a `VaapiDecPicContext` (`vlc_vaapi_PicSetContext`).
#[derive(Debug, Default)]
pub struct VlcPicture {
    pub context: Option<VaapiDecPicContext>,
}

impl VlcPicture {
    pub fn set_context(&mut self, ctx: VaapiDecPicContext) {
        self.context = Some(ctx);
    }

    pub fn surface_id(&self) -> Option<VaSurfaceId> {
        self.context.as_ref().map(|c| c.ctx.surface)
    }
}

/// VA module configuration structure (`struct vlc_va_cfg`).
#[derive(Debug)]
pub struct VlcVaCfg {
    pub avctx: AvCodecContext,
    pub hwfmt: AvPixelFormat,
    pub desc: AvPixFmtDescriptor,
    pub dec_device: Option<VlcDecoderDevice>,
    pub video_fmt_out: VlcVideoFormat,
    pub vctx_prev: Option<Arc<VlcVideoContext>>,
    pub vctx_out: Option<Arc<VlcVideoContext>>,
    pub use_hwframes: bool,
    pub extra_pictures: u32,
}

/// Safe trait abstracting libva + libavcodec hardware-frames driver operations.
pub trait VaapiBackend {
    /// Returns the VA driver vendor string (`vaQueryVendorString`).
    fn query_vendor_string(&self, va_dpy: VaDisplayId) -> &str;

    /// Creates a checked `VAConfigID` (`vlc_vaapi_CreateConfigChecked`).
    fn create_config_checked(
        &mut self,
        va_dpy: VaDisplayId,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        force_vlc_chroma: i32,
    ) -> VaConfigId;

    /// Allocates one or more VA surfaces (`vaCreateSurfaces`).
    fn create_surfaces(
        &mut self,
        va_dpy: VaDisplayId,
        rt_format: u32,
        width: i32,
        height: i32,
        attribs: &[VaSurfaceAttrib],
    ) -> VlcResult<VaSurfaceId>;

    /// Destroys a VA surface (`vaDestroySurfaces`).
    fn destroy_surfaces(&mut self, va_dpy: VaDisplayId, surface: VaSurfaceId);

    /// Creates a VA decode context (`vlc_vaapi_CreateContext`).
    fn create_context(
        &mut self,
        va_dpy: VaDisplayId,
        config_id: VaConfigId,
        width: i32,
        height: i32,
        flag: i32,
        render_target: VaSurfaceId,
    ) -> VaContextId;

    /// Destroys a VA configuration (`vlc_vaapi_DestroyConfig`).
    fn destroy_config(&mut self, va_dpy: VaDisplayId, config_id: VaConfigId);

    /// Destroys a VA context (`vlc_vaapi_DestroyContext`).
    fn destroy_context(&mut self, va_dpy: VaDisplayId, context_id: VaContextId);

    /// Queries libavcodec for hardware frames parameters (`avcodec_get_hw_frames_parameters`).
    fn get_hw_frames_parameters(
        &mut self,
        avctx: &AvCodecContext,
        va_dpy: VaDisplayId,
        hwfmt: AvPixelFormat,
    ) -> VlcResult<AvHwFramesContext>;

    /// Initializes the `AVHWFramesContext` pool (`av_hwframe_ctx_init`).
    fn init_hwframe_ctx(&mut self, hwframes_ctx: &mut AvHwFramesContext) -> VlcResult<()>;

    /// Allocates a surface buffer from the initialized `AVHWFramesContext` (`av_hwframe_get_buffer`).
    fn get_hwframe_buffer(&mut self, hwframes_ctx: &AvHwFramesContext) -> VlcResult<AvFrame>;
}

/// Maps libavutil `AVHWFramesContext` pixel formats to VLC VAAPI chromas (lines 347-391 of `vaapi.c`).
pub const fn sw_format_to_vlc_chroma(
    hw_format: AvPixelFormat,
    sw_format: AvPixelFormat,
) -> Option<VlcFourcc> {
    if !matches!(hw_format, AvPixelFormat::Vaapi) {
        return None;
    }

    match sw_format {
        AvPixelFormat::Yuv420p | AvPixelFormat::Nv12 => Some(VLC_CODEC_VAAPI_420),
        AvPixelFormat::P010Le
        | AvPixelFormat::P010Be
        | AvPixelFormat::Yuv420p10Be
        | AvPixelFormat::Yuv420p10Le => Some(VLC_CODEC_VAAPI_420_10BPP),
        AvPixelFormat::Vuyx => Some(VLC_CODEC_VAAPI_444),
        AvPixelFormat::P012Le | AvPixelFormat::P012Be => Some(VLC_CODEC_VAAPI_420_12BPP),
        AvPixelFormat::Y210Be | AvPixelFormat::Y210Le => Some(VLC_CODEC_VAAPI_422_10BPP),
        AvPixelFormat::Y212Be | AvPixelFormat::Y212Le => Some(VLC_CODEC_VAAPI_422_12BPP),
        AvPixelFormat::Xv30Be | AvPixelFormat::Xv30Le => Some(VLC_CODEC_VAAPI_444_10BPP),
        AvPixelFormat::Xv36Be | AvPixelFormat::Xv36Le => Some(VLC_CODEC_VAAPI_444_12BPP),
        _ => None,
    }
}

/// Validates AV1 VAAPI decode config, surface creation, and context creation (`CheckCodecConfig`).
pub fn check_codec_config<B: VaapiBackend>(
    backend: &mut B,
    ctx: &AvCodecContext,
    va_dpy: VaDisplayId,
    sw_desc: &AvPixFmtDescriptor,
) -> VlcResult<()> {
    if ctx.codec_id != AvCodecId::Av1 {
        return Err(VlcError::InvalidArg(
            "CheckCodecConfig only supports AV1".to_string(),
        ));
    }

    if sw_desc.nb_components < 2 || sw_desc.comp.is_empty() {
        return Err(VlcError::Generic("insufficient pixel components".to_string()));
    }

    let (va_rt_format, vc_fourcc) = match sw_desc.comp[0].depth {
        8 => (VA_RT_FORMAT_YUV420, VA_FOURCC_NV12),
        10 => (VA_RT_FORMAT_YUV420_10BPP, VA_FOURCC_P010),
        _ => {
            return Err(VlcError::Generic(
                "unsupported AV1 component bit depth".to_string(),
            ));
        }
    };

    let profile = match ctx.profile {
        AvProfile::Av1Main => VaProfile::Av1Profile0,
        AvProfile::Av1High => VaProfile::Av1Profile1,
        _ => {
            return Err(VlcError::Generic("unsupported AV1 profile".to_string()));
        }
    };

    let config_id = backend.create_config_checked(va_dpy, profile, VaEntrypoint::Vld, 0);
    let mut render_target = VaSurfaceId::INVALID;
    let mut context_id = VaContextId::INVALID;

    if config_id.is_valid() {
        let fourcc_attribs = [VaSurfaceAttrib {
            attrib_type: VaSurfaceAttribType::PixelFormat,
            flags: VA_SURFACE_ATTRIB_SETTABLE,
            value: VaGenericValue::Integer(vc_fourcc as i32),
        }];

        if let Ok(surface) = backend.create_surfaces(
            va_dpy,
            va_rt_format,
            ctx.coded_width,
            ctx.coded_height,
            &fourcc_attribs,
        ) {
            render_target = surface;
            context_id = backend.create_context(
                va_dpy,
                config_id,
                ctx.coded_width,
                ctx.coded_height,
                VA_PROGRESSIVE,
                render_target,
            );
        }
    }

    if render_target.is_valid() {
        backend.destroy_surfaces(va_dpy, render_target);
    }
    if config_id.is_valid() {
        backend.destroy_config(va_dpy, config_id);
    }
    if context_id.is_valid() {
        backend.destroy_context(va_dpy, context_id);
        return Ok(());
    }

    Err(VlcError::Generic(
        "VAAPI AV1 codec configuration check failed".to_string(),
    ))
}

/// Attempts to reuse an existing `VlcVideoContext` if its `AvHwFramesContext` matches (`ReuseVideoContext`).
pub fn reuse_video_context(
    vctx_prev: Option<&Arc<VlcVideoContext>>,
    hwframes_ref_new: Arc<AvHwFramesContext>,
) -> Option<Arc<VlcVideoContext>> {
    let vctx = vctx_prev?;
    let prev = vctx.hwframes_ref();
    if av_hwframes_context_compare(&prev, &hwframes_ref_new) != 0 {
        return None;
    }
    vctx.replace_hwframes_ref(hwframes_ref_new);
    Some(Arc::clone(vctx))
}

/// Active VAAPI `vlc_va_t` instance produced by [`vaapi_create`].
#[derive(Debug)]
pub struct VlcVa {
    pub sys: Arc<VlcVideoContext>,
    pub vendor_string: String,
}

impl VlcVa {
    /// Acquires a VAAPI surface buffer and attaches a `VaapiDecPicContext` to `pic` (`Get`).
    pub fn get<B: VaapiBackend>(
        &self,
        backend: &mut B,
        pic: &mut VlcPicture,
        ctx: &AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()> {
        let vaapi_vctx = self.sys.vaapi();

        if !vaapi_vctx.dynamic_pool {
            vaapi_vctx.pool_sem.wait();
        }

        let Some(hw_frames_ctx) = ctx.hw_frames_ctx.as_ref() else {
            if !vaapi_vctx.dynamic_pool {
                vaapi_vctx.pool_sem.post();
            }
            return Err(VlcError::InvalidArg(
                "missing AvCodecContext.hw_frames_ctx".to_string(),
            ));
        };

        let got_frame = match backend.get_hwframe_buffer(hw_frames_ctx) {
            Ok(f) => f,
            Err(err) => {
                if !vaapi_vctx.dynamic_pool {
                    vaapi_vctx.pool_sem.post();
                }
                return Err(err);
            }
        };

        *frame = got_frame;

        let mut cloned_frame = frame.clone();
        cloned_frame.side_data_count = 0;
        cloned_frame.has_opaque_ref = false;
        cloned_frame.has_opaque = false;

        let pic_ctx = VaapiDecPicContext {
            ctx: VaapiPicContext {
                vctx: Arc::clone(&self.sys),
                surface: frame.surface_id,
                va_dpy: vaapi_vctx.va_dpy,
            },
            avframe: cloned_frame,
            cloned: false,
        };

        pic.set_context(pic_ctx);
        Ok(())
    }

    /// Releases the decoder hardware frames reference and consumes this `VlcVa` (`Delete`).
    pub fn delete(self, ctx: Option<&mut AvCodecContext>) {
        if let Some(avctx) = ctx {
            avctx.hw_frames_ctx = None;
        }
        drop(self.sys);
    }
}

/// Initializes a VAAPI hardware-acceleration decoder instance (`Create`).
pub fn vaapi_create<B: VaapiBackend>(backend: &mut B, cfg: &mut VlcVaCfg) -> VlcResult<VlcVa> {
    if cfg.hwfmt != AvPixelFormat::Vaapi {
        return Err(VlcError::Generic("unsupported hardware pixel format".to_string()));
    }

    let Some(dec_device) = cfg.dec_device.as_ref() else {
        return Err(VlcError::Generic("missing decoder device".to_string()));
    };
    if dec_device.device_type != VlcDecoderDeviceType::Vaapi {
        return Err(VlcError::Generic("decoder device is not VAAPI".to_string()));
    }

    let va_dpy = dec_device.va_dpy;

    if cfg.avctx.codec_id == AvCodecId::Av1 {
        cfg.extra_pictures = AV1_EXTRA_PICTURES;
        check_codec_config(backend, &cfg.avctx, va_dpy, &cfg.desc)?;
    }

    let mut hwframes_ctx = backend.get_hw_frames_parameters(&cfg.avctx, va_dpy, cfg.hwfmt)?;

    if hwframes_ctx.initial_pool_size > 0 {
        hwframes_ctx.initial_pool_size += INITIAL_POOL_BASE_SURFACES_EXTRA;
    }

    backend.init_hwframe_ctx(&mut hwframes_ctx)?;

    let Some(vlc_chroma) = sw_format_to_vlc_chroma(hwframes_ctx.format, hwframes_ctx.sw_format)
    else {
        return Err(VlcError::Generic(format!(
            "ffmpeg chroma not compatible with vlc: hw: {}, sw: {}",
            hwframes_ctx.format.name(),
            hwframes_ctx.sw_format.name()
        )));
    };

    let hwframes_ref = Arc::new(hwframes_ctx);
    cfg.avctx.hw_frames_ctx = Some(Arc::clone(&hwframes_ref));

    let vctx = match reuse_video_context(cfg.vctx_prev.as_ref(), Arc::clone(&hwframes_ref)) {
        Some(reused) => reused,
        None => VlcVideoContext::new(va_dpy, hwframes_ref),
    };

    let vendor_string = backend.query_vendor_string(va_dpy).to_string();

    cfg.video_fmt_out.i_chroma = vlc_chroma;
    cfg.vctx_out = Some(Arc::clone(&vctx));
    cfg.use_hwframes = true;

    Ok(VlcVa {
        sys: vctx,
        vendor_string,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVaapiBackend {
        vendor: String,
        initial_pool_size: i32,
        sw_format: AvPixelFormat,
        fail_config: bool,
        fail_get_buffer: bool,
        next_surface: u32,
        live_configs: usize,
        live_surfaces: usize,
        live_contexts: usize,
    }

    impl Default for MockVaapiBackend {
        fn default() -> Self {
            Self {
                vendor: "Intel iHD driver".to_string(),
                initial_pool_size: 1,
                sw_format: AvPixelFormat::Nv12,
                fail_config: false,
                fail_get_buffer: false,
                next_surface: 100,
                live_configs: 0,
                live_surfaces: 0,
                live_contexts: 0,
            }
        }
    }

    impl VaapiBackend for MockVaapiBackend {
        fn query_vendor_string(&self, _va_dpy: VaDisplayId) -> &str {
            &self.vendor
        }

        fn create_config_checked(
            &mut self,
            _va_dpy: VaDisplayId,
            _profile: VaProfile,
            _entrypoint: VaEntrypoint,
            _force_vlc_chroma: i32,
        ) -> VaConfigId {
            if self.fail_config {
                return VaConfigId::INVALID;
            }
            self.live_configs += 1;
            VaConfigId(1)
        }

        fn create_surfaces(
            &mut self,
            _va_dpy: VaDisplayId,
            _rt_format: u32,
            _width: i32,
            _height: i32,
            _attribs: &[VaSurfaceAttrib],
        ) -> VlcResult<VaSurfaceId> {
            self.live_surfaces += 1;
            let id = self.next_surface;
            self.next_surface += 1;
            Ok(VaSurfaceId(id))
        }

        fn destroy_surfaces(&mut self, _va_dpy: VaDisplayId, _surface: VaSurfaceId) {
            self.live_surfaces = self.live_surfaces.saturating_sub(1);
        }

        fn create_context(
            &mut self,
            _va_dpy: VaDisplayId,
            _config_id: VaConfigId,
            _width: i32,
            _height: i32,
            _flag: i32,
            _render_target: VaSurfaceId,
        ) -> VaContextId {
            self.live_contexts += 1;
            VaContextId(2)
        }

        fn destroy_config(&mut self, _va_dpy: VaDisplayId, _config_id: VaConfigId) {
            self.live_configs = self.live_configs.saturating_sub(1);
        }

        fn destroy_context(&mut self, _va_dpy: VaDisplayId, _context_id: VaContextId) {
            self.live_contexts = self.live_contexts.saturating_sub(1);
        }

        fn get_hw_frames_parameters(
            &mut self,
            avctx: &AvCodecContext,
            _va_dpy: VaDisplayId,
            hwfmt: AvPixelFormat,
        ) -> VlcResult<AvHwFramesContext> {
            Ok(AvHwFramesContext {
                width: avctx.coded_width,
                height: avctx.coded_height,
                format: hwfmt,
                sw_format: self.sw_format,
                initial_pool_size: self.initial_pool_size,
            })
        }

        fn init_hwframe_ctx(&mut self, _hwframes_ctx: &mut AvHwFramesContext) -> VlcResult<()> {
            Ok(())
        }

        fn get_hwframe_buffer(&mut self, _hwframes_ctx: &AvHwFramesContext) -> VlcResult<AvFrame> {
            if self.fail_get_buffer {
                return Err(VlcError::Generic("buffer allocation failed".to_string()));
            }
            let id = self.next_surface;
            self.next_surface += 1;
            Ok(AvFrame {
                surface_id: VaSurfaceId(id),
                side_data_count: 2,
                has_opaque_ref: true,
                has_opaque: true,
            })
        }
    }

    fn make_av1_cfg(vctx_prev: Option<Arc<VlcVideoContext>>) -> VlcVaCfg {
        VlcVaCfg {
            avctx: AvCodecContext {
                codec_id: AvCodecId::Av1,
                profile: AvProfile::Av1Main,
                coded_width: 1920,
                coded_height: 1080,
                hw_frames_ctx: None,
            },
            hwfmt: AvPixelFormat::Vaapi,
            desc: AvPixFmtDescriptor {
                nb_components: 3,
                comp: vec![AvPixFmtComponent { depth: 8 }],
            },
            dec_device: Some(VlcDecoderDevice {
                device_type: VlcDecoderDeviceType::Vaapi,
                va_dpy: VaDisplayId(7),
            }),
            video_fmt_out: VlcVideoFormat::default(),
            vctx_prev,
            vctx_out: None,
            use_hwframes: false,
            extra_pictures: 0,
        }
    }

    #[test]
    fn sw_format_mapping_matches_upstream_chromas() {
        assert_eq!(
            sw_format_to_vlc_chroma(AvPixelFormat::Vaapi, AvPixelFormat::Nv12),
            Some(VLC_CODEC_VAAPI_420)
        );
        assert_eq!(
            sw_format_to_vlc_chroma(AvPixelFormat::Vaapi, AvPixelFormat::P010Le),
            Some(VLC_CODEC_VAAPI_420_10BPP)
        );
        assert_eq!(
            sw_format_to_vlc_chroma(AvPixelFormat::Vaapi, AvPixelFormat::Vuyx),
            Some(VLC_CODEC_VAAPI_444)
        );
        assert_eq!(
            sw_format_to_vlc_chroma(AvPixelFormat::Vaapi, AvPixelFormat::Y212Be),
            Some(VLC_CODEC_VAAPI_422_12BPP)
        );
        assert_eq!(
            sw_format_to_vlc_chroma(AvPixelFormat::Yuv420p, AvPixelFormat::Nv12),
            None
        );
    }

    #[test]
    fn av1_create_checks_config_adds_pool_surfaces_and_reuses_vctx() {
        let mut backend = MockVaapiBackend::default();
        let mut cfg = make_av1_cfg(None);

        let va = vaapi_create(&mut backend, &mut cfg).expect("vaapi_create should succeed");
        assert_eq!(cfg.extra_pictures, AV1_EXTRA_PICTURES);
        assert!(cfg.use_hwframes);
        assert_eq!(cfg.video_fmt_out.i_chroma, VLC_CODEC_VAAPI_420);
        assert_eq!(va.vendor_string, "Intel iHD driver");
        // Initial pool size 1 + 3 = 4 base surfaces.
        assert_eq!(va.sys.vaapi().pool_sem.count(), 4);
        assert!(!va.sys.vaapi().dynamic_pool);
        // CheckCodecConfig must clean up all temporary VA objects.
        assert_eq!(backend.live_configs, 0);
        assert_eq!(backend.live_surfaces, 0);
        assert_eq!(backend.live_contexts, 0);

        // Recreate with matching parameters -> reuses the same Arc<VlcVideoContext>.
        let prev = cfg.vctx_out.take();
        let mut cfg2 = make_av1_cfg(prev.clone());
        let va2 = vaapi_create(&mut backend, &mut cfg2).expect("reuse create should succeed");
        assert!(Arc::ptr_eq(&prev.unwrap(), &va2.sys));
    }

    #[test]
    fn pool_semaphore_acquire_copy_and_drop_lifecycle() {
        let mut backend = MockVaapiBackend {
            initial_pool_size: 1,
            ..Default::default()
        };
        let mut cfg = make_av1_cfg(None);
        let va = vaapi_create(&mut backend, &mut cfg).expect("vaapi_create should succeed");

        let mut pic = VlcPicture::default();
        let mut frame = AvFrame::default();
        va.get(&mut backend, &mut pic, &cfg.avctx, &mut frame)
            .expect("va.get should succeed");

        assert_eq!(va.sys.vaapi().pool_sem.count(), 3);
        let ctx = pic.context.as_ref().expect("picture context must be set");
        assert_eq!(ctx.avframe.side_data_count, 0);
        assert!(!ctx.avframe.has_opaque_ref);
        assert!(!ctx.avframe.has_opaque);
        assert!(!ctx.cloned);

        // Copying the context marks cloned = true and must not post on drop.
        let copy = ctx.copy();
        assert!(copy.cloned);
        drop(copy);
        assert_eq!(va.sys.vaapi().pool_sem.count(), 3);

        // Dropping the original picture context posts back to pool_sem.
        drop(pic);
        assert_eq!(va.sys.vaapi().pool_sem.count(), 4);

        // Failed buffer allocation must restore the semaphore permit.
        backend.fail_get_buffer = true;
        let mut pic_err = VlcPicture::default();
        let mut frame_err = AvFrame::default();
        assert!(va.get(&mut backend, &mut pic_err, &cfg.avctx, &mut frame_err).is_err());
        assert_eq!(va.sys.vaapi().pool_sem.count(), 4);

        va.delete(Some(&mut cfg.avctx));
        assert!(cfg.avctx.hw_frames_ctx.is_none());
    }

    #[test]
    fn check_codec_config_rejects_invalid_depth_or_failed_config() {
        let mut backend = MockVaapiBackend::default();
        let ctx = AvCodecContext {
            codec_id: AvCodecId::Av1,
            profile: AvProfile::Av1High,
            coded_width: 3840,
            coded_height: 2160,
            hw_frames_ctx: None,
        };
        let desc_12bit = AvPixFmtDescriptor {
            nb_components: 3,
            comp: vec![AvPixFmtComponent { depth: 12 }],
        };
        assert!(check_codec_config(&mut backend, &ctx, VaDisplayId(1), &desc_12bit).is_err());

        let desc_10bit = AvPixFmtDescriptor {
            nb_components: 3,
            comp: vec![AvPixFmtComponent { depth: 10 }],
        };
        assert!(check_codec_config(&mut backend, &ctx, VaDisplayId(1), &desc_10bit).is_ok());

        backend.fail_config = true;
        assert!(check_codec_config(&mut backend, &ctx, VaDisplayId(1), &desc_10bit).is_err());
        assert_eq!(backend.live_configs, 0);
        assert_eq!(backend.live_surfaces, 0);
        assert_eq!(backend.live_contexts, 0);
    }
}
