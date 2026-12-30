//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/filters.c`.
//!
//! Upstream provenance:
//! - Source: `modules/hw/vaapi/filters.c` (VAAPI video filters: adjust,
//!   deinterlace, denoise, sharpen, and chroma probe descriptor)
//! - Copyright (C) 2017 VLC authors, VideoLAN and VideoLabs
//! - Author: Victorien Le Couviour--Tuffet
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Destination picture pool size (`DEST_PICS_POOL_SZ`).
pub const DEST_PICS_POOL_SZ: usize = 3;

/// Number of deinterlace timing history metadata slots (`METADATA_SIZE`).
pub const METADATA_SIZE: usize = 3;

/// Number of color-balance adjustment modes (`NUM_ADJUST_MODES`).
pub const NUM_ADJUST_MODES: usize = 4;

/// Invalid VAAPI object identifier (`VA_INVALID_ID`).
pub const VA_INVALID_ID: u32 = 0xffff_ffff;

/// VAAPI pipeline fast-mode flag (`VA_PROC_PIPELINE_FAST`).
pub const VA_PROC_PIPELINE_FAST: u32 = 0x0000_0002;

/// VAAPI deinterlacing flag: bottom field comes first (`VA_DEINTERLACING_BOTTOM_FIELD_FIRST`).
pub const VA_DEINTERLACING_BOTTOM_FIELD_FIRST: u32 = 0x0001;

/// VAAPI deinterlacing flag: output/process bottom field (`VA_DEINTERLACING_BOTTOM_FIELD`).
pub const VA_DEINTERLACING_BOTTOM_FIELD: u32 = 0x0002;

/// Maximum number of color-balance attributes (`VAProcColorBalanceCount`).
pub const VA_PROC_COLOR_BALANCE_COUNT: usize = 8;

/// Maximum number of deinterlacing algorithms (`VAProcDeinterlacingCount`).
pub const VA_PROC_DEINTERLACING_COUNT: usize = 5;

pub type VaSurfaceId = u32;
pub type VaConfigId = u32;
pub type VaContextId = u32;
pub type VaBufferId = u32;
pub type VaDisplay = usize;

// VLC VAAPI and software FourCC constants referenced by `ProbeChroma`.
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA44");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");

pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");

/// Returns `true` if `chroma` is an opaque VAAPI hardware surface chroma.
pub fn vlc_vaapi_is_chroma_opaque(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_VAAPI_420
            | VLC_CODEC_VAAPI_420_10BPP
            | VLC_CODEC_VAAPI_420_12BPP
            | VLC_CODEC_VAAPI_422_10BPP
            | VLC_CODEC_VAAPI_422_12BPP
            | VLC_CODEC_VAAPI_444
            | VLC_CODEC_VAAPI_444_10BPP
            | VLC_CODEC_VAAPI_444_12BPP
    )
}

/// VA profile identifier (`VAProfile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProfile {
    None,
}

/// VA entrypoint identifier (`VAEntrypoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaEntrypoint {
    VideoProc,
}

/// VA video-processing filter type (`VAProcFilterType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProcFilterType {
    None,
    NoiseReduction,
    Deinterlacing,
    Sharpening,
    ColorBalance,
}

/// VA color-balance attribute type (`VAProcColorBalanceType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProcColorBalanceType {
    None,
    Hue,
    Saturation,
    Brightness,
    Contrast,
    AutoSaturation,
    AutoBrightness,
    AutoContrast,
}

/// VA deinterlacing algorithm (`VAProcDeinterlacingType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaProcDeinterlacingType {
    None,
    Bob,
    Weave,
    MotionAdaptive,
    MotionCompensated,
}

/// VA buffer type (`VABufferType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaBufferType {
    ProcFilterParameter,
    ProcPipelineParameter,
}

/// Driver-reported parameter value range (`VAProcFilterValueRange`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VaProcFilterValueRange {
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub step: f32,
}

impl Default for VaProcFilterValueRange {
    fn default() -> Self {
        Self {
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            step: 0.01,
        }
    }
}

/// Generic filter capability (`VAProcFilterCap`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VaProcFilterCap {
    pub range: VaProcFilterValueRange,
}

/// Color-balance filter capability (`VAProcFilterCapColorBalance`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VaProcFilterCapColorBalance {
    pub attrib_type: VaProcColorBalanceType,
    pub range: VaProcFilterValueRange,
}

/// Deinterlacing filter capability (`VAProcFilterCapDeinterlacing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VaProcFilterCapDeinterlacing {
    pub deint_type: VaProcDeinterlacingType,
}

/// Driver-reported filter capability union.
#[derive(Debug, Clone, PartialEq)]
pub enum VaProcFilterCaps {
    Basic(Vec<VaProcFilterCap>),
    ColorBalance(Vec<VaProcFilterCapColorBalance>),
    Deinterlacing(Vec<VaProcFilterCapDeinterlacing>),
}

/// Video-processing pipeline capabilities (`VAProcPipelineCaps`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VaProcPipelineCaps {
    pub pipeline_flags: u32,
    pub filter_flags: u32,
    pub num_forward_references: u32,
    pub num_backward_references: u32,
}

/// Basic VA filter parameter buffer (`VAProcFilterParameterBuffer`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VaProcFilterParameterBuffer {
    pub filter_type: VaProcFilterType,
    pub value: f32,
}

/// Color-balance VA filter parameter buffer (`VAProcFilterParameterBufferColorBalance`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VaProcFilterParameterBufferColorBalance {
    pub filter_type: VaProcFilterType,
    pub attrib: VaProcColorBalanceType,
    pub value: f32,
}

/// Deinterlacing VA filter parameter buffer (`VAProcFilterParameterBufferDeinterlacing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VaProcFilterParameterBufferDeinterlacing {
    pub filter_type: VaProcFilterType,
    pub algorithm: VaProcDeinterlacingType,
    pub flags: u32,
}

/// Video-processing pipeline parameter buffer (`VAProcPipelineParameterBuffer`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaProcPipelineParameterBuffer {
    pub surface: VaSurfaceId,
    pub filters: Vec<VaBufferId>,
    pub pipeline_flags: u32,
    pub forward_references: Vec<VaSurfaceId>,
    pub backward_references: Vec<VaSurfaceId>,
}

/// Typed mapped VA parameter buffer payload.
#[derive(Debug, Clone, PartialEq)]
pub enum VaBufferPayload {
    BasicFilter(VaProcFilterParameterBuffer),
    ColorBalance(Vec<VaProcFilterParameterBufferColorBalance>),
    Deinterlacing(VaProcFilterParameterBufferDeinterlacing),
    Pipeline(VaProcPipelineParameterBuffer),
}

/// VLC floating-point parameter range (`struct range`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SigmaRange {
    pub min_value: f32,
    pub max_value: f32,
}

/// Clips `val` to `[min_val, max_val]` (`VLC_CLIP`).
#[inline]
pub fn vlc_clip(val: f32, min_val: f32, max_val: f32) -> f32 {
    if val < min_val {
        min_val
    } else if val > max_val {
        max_val
    } else {
        val
    }
}

/// Linearly maps `vlc_sigma` from `vlc_range` into `[drv_range.min_value, drv_range.max_value]`
/// (`GET_DRV_SIGMA`).
#[inline]
pub fn get_drv_sigma(vlc_sigma: f32, vlc_range: SigmaRange, drv_min: f32, drv_max: f32) -> f32 {
    let span = vlc_range.max_value - vlc_range.min_value;
    if span == 0.0 {
        return drv_min;
    }
    (vlc_sigma - vlc_range.min_value) * (drv_max - drv_min) / span + drv_min
}

/// Converts sample count at `samp_rate` to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: i64) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    CLOCK_FREQ.saturating_mul(samples) / samp_rate
}

/// Color-balance adjustment mode indices (`ADJUST_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum AdjustMode {
    Contrast = 0,
    Brightness = 1,
    Hue = 2,
    Saturation = 3,
}

/// Mapping from `AdjustMode` index to `VaProcColorBalanceType` (`va_adjust_modes`).
pub const VA_ADJUST_MODES: [VaProcColorBalanceType; NUM_ADJUST_MODES] = [
    VaProcColorBalanceType::Contrast,
    VaProcColorBalanceType::Brightness,
    VaProcColorBalanceType::Hue,
    VaProcColorBalanceType::Saturation,
];

/// VLC variable names for color-balance adjustment modes (`adjust_params_names`).
pub const ADJUST_PARAMS_NAMES: [&str; NUM_ADJUST_MODES] =
    ["contrast", "brightness", "hue", "saturation"];

/// VLC input sigma ranges for color-balance adjustment modes (`vlc_adjust_sigma_ranges`).
pub const VLC_ADJUST_SIGMA_RANGES: [SigmaRange; NUM_ADJUST_MODES] = [
    SigmaRange { min_value: 0.0, max_value: 2.0 },
    SigmaRange { min_value: 0.0, max_value: 2.0 },
    SigmaRange { min_value: -180.0, max_value: 180.0 },
    SigmaRange { min_value: 0.0, max_value: 3.0 },
];

/// Denoise filter sigma range (`vlc_denoise_sigma_range`).
pub const VLC_DENOISE_SIGMA_RANGE: SigmaRange = SigmaRange {
    min_value: 0.0,
    max_value: 2.0,
};

/// Sharpen filter sigma range (`vlc_sharpen_sigma_range`).
pub const VLC_SHARPEN_SIGMA_RANGE: SigmaRange = SigmaRange {
    min_value: 0.0,
    max_value: 2.0,
};

/// Adaptation of VAAPI adjust filter sigma so it matches the CPU adjust filter (`adapt_adjust_sigma`).
pub fn adapt_adjust_sigma(var_name: &str, sigma: f32, range: &SigmaRange) -> f32 {
    match var_name {
        "contrast" => get_drv_sigma(sigma, *range, 0.0, 0.35),
        "saturation" => get_drv_sigma(sigma, *range, 0.0, 1.0),
        _ => sigma,
    }
}

/// Atomic `f32` wrapper matching C `_Atomic float` with `memory_order_relaxed`.
#[derive(Debug, Default)]
pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    pub fn new(val: f32) -> Self {
        Self {
            bits: AtomicU32::new(val.to_bits()),
        }
    }

    pub fn load_relaxed(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::Relaxed))
    }

    pub fn store_relaxed(&self, val: f32) {
        self.bits.store(val.to_bits(), Ordering::Relaxed);
    }
}

/// Per-attribute state for VAAPI adjust filter.
#[derive(Debug, Default)]
pub struct AdjustSigmaSlot {
    pub drv_value: AtomicF32,
    pub drv_range: VaProcFilterValueRange,
    pub is_available: bool,
}

/// Adjust filter parameters (`struct adjust_params`).
#[derive(Debug, Default)]
pub struct AdjustParams {
    pub sigma: [AdjustSigmaSlot; NUM_ADJUST_MODES],
}

/// Adjust filter private data (`struct adjust_data`).
#[derive(Debug, Default)]
pub struct AdjustData {
    pub params: AdjustParams,
    pub num_available_modes: usize,
}

/// Basic filter private data (`struct basic_filter_data`).
#[derive(Debug)]
pub struct BasicFilterData {
    pub drv_value: AtomicF32,
    pub drv_range: VaProcFilterValueRange,
    pub vlc_range: SigmaRange,
    pub name: &'static str,
    pub filter_type: VaProcFilterType,
}

/// Deinterlacing mode entry (`struct deint_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeintMode {
    pub name: &'static str,
    pub deint_type: VaProcDeinterlacingType,
    pub b_double_rate: bool,
}

/// Supported VAAPI deinterlacing modes in priority order (`deint_modes`).
pub const DEINT_MODES: [DeintMode; 4] = [
    DeintMode {
        name: "x",
        deint_type: VaProcDeinterlacingType::MotionAdaptive,
        b_double_rate: true,
    },
    DeintMode {
        name: "x",
        deint_type: VaProcDeinterlacingType::MotionCompensated,
        b_double_rate: true,
    },
    DeintMode {
        name: "bob",
        deint_type: VaProcDeinterlacingType::Bob,
        b_double_rate: true,
    },
    DeintMode {
        name: "mean",
        deint_type: VaProcDeinterlacingType::Weave,
        b_double_rate: false,
    },
];

/// Timing metadata entry for double-rate deinterlacing (`meta[METADATA_SIZE]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeintMeta {
    pub date: VlcTick,
    pub i_nb_fields: i32,
}

impl Default for DeintMeta {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_nb_fields: 2,
        }
    }
}

/// Deinterlace filter private data (`struct deint_data`).
#[derive(Debug, Clone)]
pub struct DeintData {
    pub history: Vec<VaPicture>,
    pub cur_pic_idx: usize,
    pub history_sz: usize,
    pub backward_refs: Vec<VaSurfaceId>,
    pub forward_refs: Vec<VaSurfaceId>,
    pub num_backward_refs: usize,
    pub num_forward_refs: usize,
    pub meta: [DeintMeta; METADATA_SIZE],
    pub b_double_rate: bool,
    pub cur_frame: usize,
}

impl Default for DeintData {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            cur_pic_idx: 0,
            history_sz: 1,
            backward_refs: Vec::new(),
            forward_refs: Vec::new(),
            num_backward_refs: 0,
            num_forward_refs: 0,
            meta: [DeintMeta::default(); METADATA_SIZE],
            b_double_rate: false,
            cur_frame: 0,
        }
    }
}

/// Video context type (`vlc_video_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VaVideoContextType {
    #[default]
    None,
    Vaapi,
}

/// Video format description (`video_format_t` subset used by VAAPI filters).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VLC_CODEC_VAAPI_420,
            i_width: 0,
            i_height: 0,
            i_frame_rate: 0,
            i_frame_rate_base: 0,
        }
    }
}

impl VideoFormat {
    /// Checks format similarity (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        self.i_chroma == other.i_chroma
            && self.i_width == other.i_width
            && self.i_height == other.i_height
    }
}

/// Hardware-backed picture frame (`picture_t` subset for VAAPI filters).
#[derive(Debug, Clone, PartialEq)]
pub struct VaPicture {
    pub surface: VaSurfaceId,
    pub date: VlcTick,
    pub b_top_field_first: bool,
    pub b_progressive: bool,
    pub i_nb_fields: i32,
    pub format: VideoFormat,
}

impl Default for VaPicture {
    fn default() -> Self {
        Self {
            surface: VA_INVALID_ID,
            date: VLC_TICK_INVALID,
            b_top_field_first: true,
            b_progressive: false,
            i_nb_fields: 2,
            format: VideoFormat::default(),
        }
    }
}

impl VaPicture {
    /// Copies frame timing and format metadata (`picture_CopyProperties`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.b_top_field_first = src.b_top_field_first;
        self.b_progressive = src.b_progressive;
        self.i_nb_fields = src.i_nb_fields;
    }
}

/// Filter host context (`filter_t` subset).
#[derive(Debug, Clone)]
pub struct FilterContext {
    pub psz_name: String,
    pub vctx_in: VaVideoContextType,
    pub vctx_out: VaVideoContextType,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<String>,
}

impl FilterContext {
    pub fn new(name: impl Into<String>, fmt: VideoFormat) -> Self {
        Self {
            psz_name: name.into(),
            vctx_in: VaVideoContextType::Vaapi,
            vctx_out: VaVideoContextType::None,
            fmt_in: fmt,
            fmt_out: fmt,
            vars: HashMap::new(),
            logs: Vec::new(),
        }
    }

    pub fn var_create_float(&mut self, name: &str, default_val: f32) {
        self.vars
            .entry(name.to_string())
            .or_insert(VlcValue::Float(default_val));
    }

    pub fn var_destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }

    pub fn var_inherit_float(&self, name: &str, fallback: f32) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => fallback,
        }
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

/// VAAPI driver/device abstraction mirroring `vlc_vaapi_*` helper calls.
pub trait VaapiBackend {
    fn hold_device(&mut self) -> VlcResult<VaDisplay>;
    fn release_device(&mut self, dpy: VaDisplay);

    fn pool_new(&mut self, dpy: VaDisplay, count: usize, fmt: &VideoFormat)
        -> VlcResult<Vec<VaSurfaceId>>;
    fn pool_wait(&mut self, pool: &[VaSurfaceId]) -> VlcResult<VaPicture>;
    fn pool_release(&mut self, dpy: VaDisplay, pool: Vec<VaSurfaceId>);

    fn create_config_checked(
        &mut self,
        dpy: VaDisplay,
        profile: VaProfile,
        entrypoint: VaEntrypoint,
        chroma: VlcFourcc,
    ) -> VlcResult<VaConfigId>;
    fn destroy_config(&mut self, dpy: VaDisplay, conf: VaConfigId);

    fn create_context(
        &mut self,
        dpy: VaDisplay,
        conf: VaConfigId,
        width: u32,
        height: u32,
        surface_ids: &[VaSurfaceId],
    ) -> VlcResult<VaContextId>;
    fn destroy_context(&mut self, dpy: VaDisplay, ctx: VaContextId);

    fn is_video_proc_filter_available(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        filter_type: VaProcFilterType,
    ) -> VlcResult<()>;

    fn query_video_proc_filter_caps(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        filter_type: VaProcFilterType,
    ) -> VlcResult<VaProcFilterCaps>;

    fn query_video_proc_pipeline_caps(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        filters: &[VaBufferId],
    ) -> VlcResult<VaProcPipelineCaps>;

    fn create_buffer(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        buf_type: VaBufferType,
        payload: VaBufferPayload,
    ) -> VlcResult<VaBufferId>;
    fn destroy_buffer(&mut self, dpy: VaDisplay, buf: VaBufferId);

    fn map_buffer_mut<'a>(
        &'a mut self,
        dpy: VaDisplay,
        buf: VaBufferId,
    ) -> VlcResult<&'a mut VaBufferPayload>;
    fn unmap_buffer(&mut self, dpy: VaDisplay, buf: VaBufferId) -> VlcResult<()>;

    fn begin_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        render_target: VaSurfaceId,
    ) -> VlcResult<()>;
    fn render_picture(
        &mut self,
        dpy: VaDisplay,
        ctx: VaContextId,
        buffers: &[VaBufferId],
    ) -> VlcResult<()>;
    fn end_picture(&mut self, dpy: VaDisplay, ctx: VaContextId) -> VlcResult<()>;
}

/// VAAPI resource descriptor (`struct va_filter_desc`).
#[derive(Debug, Clone)]
pub struct VaFilterDesc {
    pub dpy: VaDisplay,
    pub conf: VaConfigId,
    pub ctx: VaContextId,
    pub buf: VaBufferId,
    pub surface_ids: Vec<VaSurfaceId>,
}

impl Default for VaFilterDesc {
    fn default() -> Self {
        Self {
            dpy: 0,
            conf: VA_INVALID_ID,
            ctx: VA_INVALID_ID,
            buf: VA_INVALID_ID,
            surface_ids: Vec::new(),
        }
    }
}

/// Filter-specific private payload (`filter_sys_t::p_data`).
#[derive(Debug)]
pub enum VaFilterData {
    Adjust(AdjustData),
    Basic(BasicFilterData),
    Deinterlace(DeintData),
}

/// Common VAAPI filter system state (`filter_sys_t`).
#[derive(Debug)]
pub struct VaFilterSys {
    pub va: VaFilterDesc,
    pub b_pipeline_fast: bool,
    pub data: VaFilterData,
}

impl VaFilterSys {
    /// Opens and initializes a VAAPI video-processing filter (`Open` in `filters.c`).
    pub fn open<B: VaapiBackend>(
        filter: &mut FilterContext,
        backend: &mut B,
        filter_type: VaProcFilterType,
        mut data: VaFilterData,
    ) -> VlcResult<(Self, VaProcPipelineCaps)> {
        if filter.vctx_in != VaVideoContextType::Vaapi {
            return Err(VlcError::Generic("input context is not VAAPI".into()));
        }
        if !vlc_vaapi_is_chroma_opaque(filter.fmt_out.i_chroma)
            || !filter.fmt_out.is_similar(&filter.fmt_in)
        {
            return Err(VlcError::Generic("incompatible VAAPI filter format".into()));
        }

        let dpy = backend.hold_device()?;
        let mut va = VaFilterDesc {
            dpy,
            conf: VA_INVALID_ID,
            ctx: VA_INVALID_ID,
            buf: VA_INVALID_ID,
            surface_ids: Vec::new(),
        };

        let init_res = (|| -> VlcResult<(VaBufferPayload, VaProcPipelineCaps)> {
            va.surface_ids = backend.pool_new(dpy, DEST_PICS_POOL_SZ, &filter.fmt_out)?;
            va.conf = backend.create_config_checked(
                dpy,
                VaProfile::None,
                VaEntrypoint::VideoProc,
                filter.fmt_out.i_chroma,
            )?;
            va.ctx = backend.create_context(
                dpy,
                va.conf,
                filter.fmt_out.i_width,
                filter.fmt_out.i_height,
                &va.surface_ids,
            )?;
            backend.is_video_proc_filter_available(dpy, va.ctx, filter_type)?;

            let payload = match &mut data {
                VaFilterData::Adjust(adjust_data) => {
                    open_adjust_init_filter_params(filter, backend, dpy, va.ctx, adjust_data)?
                }
                VaFilterData::Basic(basic_data) => {
                    open_basic_filter_init_filter_params(filter, backend, dpy, va.ctx, basic_data)?
                }
                VaFilterData::Deinterlace(deint_data) => {
                    open_deinterlace_init_filter_params(filter, backend, dpy, va.ctx, deint_data)?
                }
            };

            va.buf = backend.create_buffer(dpy, va.ctx, VaBufferType::ProcFilterParameter, payload.clone())?;
            let pipeline_caps = backend.query_video_proc_pipeline_caps(dpy, va.ctx, &[va.buf])?;

            if let VaFilterData::Deinterlace(deint_data) = &mut data {
                open_deinterlace_init_history(deint_data, &pipeline_caps);
            }

            Ok((payload, pipeline_caps))
        })();

        match init_res {
            Ok((_payload, pipeline_caps)) => {
                filter.vctx_out = filter.vctx_in;
                let b_pipeline_fast = (pipeline_caps.pipeline_flags & VA_PROC_PIPELINE_FAST) != 0;
                Ok((
                    Self {
                        va,
                        b_pipeline_fast,
                        data,
                    },
                    pipeline_caps,
                ))
            }
            Err(err) => {
                Self::cleanup_va_desc(backend, &mut va);
                Err(err)
            }
        }
    }

    fn cleanup_va_desc<B: VaapiBackend>(backend: &mut B, va: &mut VaFilterDesc) {
        if va.buf != VA_INVALID_ID {
            backend.destroy_buffer(va.dpy, va.buf);
            va.buf = VA_INVALID_ID;
        }
        if va.ctx != VA_INVALID_ID {
            backend.destroy_context(va.dpy, va.ctx);
            va.ctx = VA_INVALID_ID;
        }
        if va.conf != VA_INVALID_ID {
            backend.destroy_config(va.dpy, va.conf);
            va.conf = VA_INVALID_ID;
        }
        if !va.surface_ids.is_empty() {
            let pool = std::mem::take(&mut va.surface_ids);
            backend.pool_release(va.dpy, pool);
        }
        if va.dpy != 0 {
            backend.release_device(va.dpy);
            va.dpy = 0;
        }
    }

    /// Executes the common VAAPI video-processing filter pass (`Filter` in `filters.c`).
    pub fn run_filter<B: VaapiBackend>(&mut self, backend: &mut B, src: &VaPicture) -> VlcResult<VaPicture> {
        let mut dest = backend.pool_wait(&self.va.surface_ids)?;
        dest.copy_properties_from(src);

        {
            let payload = backend.map_buffer_mut(self.va.dpy, self.va.buf)?;
            match (&self.data, payload) {
                (VaFilterData::Adjust(adjust), VaBufferPayload::ColorBalance(bufs)) => {
                    adjust_update_va_filter_params(adjust, bufs);
                }
                (VaFilterData::Basic(basic), VaBufferPayload::BasicFilter(buf)) => {
                    basic_filter_update_va_filter_params(basic, buf);
                }
                (VaFilterData::Deinterlace(deint), VaBufferPayload::Deinterlacing(buf)) => {
                    deinterlace_update_filter_params(deint, buf);
                }
                _ => {
                    let _ = backend.unmap_buffer(self.va.dpy, self.va.buf);
                    return Err(VlcError::Generic("mismatched VA buffer payload".into()));
                }
            }
        }
        backend.unmap_buffer(self.va.dpy, self.va.buf)?;

        if let VaFilterData::Deinterlace(deint) = &mut self.data {
            deinterlace_update_reference_frames(deint);
        }

        let mut pipeline_params = VaProcPipelineParameterBuffer {
            surface: src.surface,
            filters: vec![self.va.buf],
            pipeline_flags: if self.b_pipeline_fast {
                VA_PROC_PIPELINE_FAST
            } else {
                0
            },
            forward_references: Vec::new(),
            backward_references: Vec::new(),
        };

        if let VaFilterData::Deinterlace(deint) = &self.data {
            deinterlace_update_pipeline_params(deint, &mut pipeline_params);
        }

        let pipeline_buf = backend.create_buffer(
            self.va.dpy,
            self.va.ctx,
            VaBufferType::ProcPipelineParameter,
            VaBufferPayload::Pipeline(pipeline_params),
        )?;

        let render_res = (|| -> VlcResult<()> {
            backend.begin_picture(self.va.dpy, self.va.ctx, dest.surface)?;
            backend.render_picture(self.va.dpy, self.va.ctx, &[pipeline_buf])?;
            backend.end_picture(self.va.dpy, self.va.ctx)?;
            Ok(())
        })();

        if let Err(err) = render_res {
            backend.destroy_buffer(self.va.dpy, pipeline_buf);
            return Err(err);
        }

        Ok(dest)
    }

    /// Updates filter sigma atomically in response to a VLC variable callback (`FilterCallback`).
    pub fn filter_callback(&self, var_name: &str, new_val: f32) -> VlcResult<()> {
        let (vlc_range, drv_range, drv_value, is_adjust) = match &self.data {
            VaFilterData::Adjust(adjust_data) => {
                let mut found = None;
                for (i, &name) in ADJUST_PARAMS_NAMES.iter().enumerate() {
                    if var_name == name {
                        if !adjust_data.params.sigma[i].is_available {
                            return Err(VlcError::Generic("adjust mode not available".into()));
                        }
                        found = Some((
                            VLC_ADJUST_SIGMA_RANGES[i],
                            adjust_data.params.sigma[i].drv_range,
                            &adjust_data.params.sigma[i].drv_value,
                            true,
                        ));
                        break;
                    }
                }
                found.ok_or_else(|| VlcError::NoVar)?
            }
            VaFilterData::Basic(basic_data) => {
                if var_name == "denoise-sigma" || var_name == "sharpen-sigma" {
                    (
                        basic_data.vlc_range,
                        basic_data.drv_range,
                        &basic_data.drv_value,
                        false,
                    )
                } else {
                    return Err(VlcError::NoVar);
                }
            }
            VaFilterData::Deinterlace(_) => return Err(VlcError::NoVar),
        };

        let mut vlc_sigma = vlc_clip(new_val, vlc_range.min_value, vlc_range.max_value);
        if is_adjust {
            vlc_sigma = adapt_adjust_sigma(var_name, vlc_sigma, &vlc_range);
        }
        let drv_sigma = get_drv_sigma(vlc_sigma, vlc_range, drv_range.min_value, drv_range.max_value);
        drv_value.store_relaxed(drv_sigma);
        Ok(())
    }

    /// Releases VAAPI filter resources (`Close` in `filters.c`).
    pub fn close<B: VaapiBackend>(mut self, filter: &mut FilterContext, backend: &mut B) {
        match &mut self.data {
            VaFilterData::Adjust(_) => {
                for name in ADJUST_PARAMS_NAMES {
                    filter.var_destroy(name);
                }
            }
            VaFilterData::Basic(basic) => {
                filter.var_destroy(basic.name);
            }
            VaFilterData::Deinterlace(deint) => {
                deinterlace_flush_data(deint);
            }
        }
        Self::cleanup_va_desc(backend, &mut self.va);
        filter.vctx_out = VaVideoContextType::None;
    }
}

/* ----------------
 * Adjust functions
 * ---------------- */

fn adjust_update_va_filter_params(
    adjust_data: &AdjustData,
    va_params: &mut [VaProcFilterParameterBufferColorBalance],
) {
    let mut idx = 0;
    for slot in &adjust_data.params.sigma {
        if slot.is_available && idx < va_params.len() {
            va_params[idx].value = slot.drv_value.load_relaxed();
            idx += 1;
        }
    }
}

fn open_adjust_init_filter_params<B: VaapiBackend>(
    filter: &FilterContext,
    backend: &mut B,
    dpy: VaDisplay,
    ctx: VaContextId,
    adjust_data: &mut AdjustData,
) -> VlcResult<VaBufferPayload> {
    let caps = match backend.query_video_proc_filter_caps(
        dpy,
        ctx,
        VaProcFilterType::ColorBalance,
    )? {
        VaProcFilterCaps::ColorBalance(c) => c,
        _ => return Err(VlcError::Generic("unexpected caps type for ColorBalance".into())),
    };

    for i in 0..NUM_ADJUST_MODES {
        for cap in &caps {
            if cap.attrib_type == VA_ADJUST_MODES[i] {
                let default_vlc = match i {
                    0 | 1 | 3 => 1.0,
                    _ => 0.0,
                };
                let mut vlc_sigma = vlc_clip(
                    filter.var_inherit_float(ADJUST_PARAMS_NAMES[i], default_vlc),
                    VLC_ADJUST_SIGMA_RANGES[i].min_value,
                    VLC_ADJUST_SIGMA_RANGES[i].max_value,
                );
                vlc_sigma = adapt_adjust_sigma(
                    ADJUST_PARAMS_NAMES[i],
                    vlc_sigma,
                    &VLC_ADJUST_SIGMA_RANGES[i],
                );

                let slot = &mut adjust_data.params.sigma[i];
                slot.drv_range = cap.range;
                slot.is_available = true;
                adjust_data.num_available_modes += 1;

                let drv_sigma = get_drv_sigma(
                    vlc_sigma,
                    VLC_ADJUST_SIGMA_RANGES[i],
                    slot.drv_range.min_value,
                    slot.drv_range.max_value,
                );
                slot.drv_value = AtomicF32::new(drv_sigma);
                break;
            }
        }
    }

    let mut va_params = Vec::with_capacity(adjust_data.num_available_modes);
    for (j, slot) in adjust_data.params.sigma.iter().enumerate() {
        if slot.is_available {
            va_params.push(VaProcFilterParameterBufferColorBalance {
                filter_type: VaProcFilterType::ColorBalance,
                attrib: VA_ADJUST_MODES[j],
                value: slot.drv_value.load_relaxed(),
            });
        }
    }

    Ok(VaBufferPayload::ColorBalance(va_params))
}

/// Opens a VAAPI color-balance (`adjust`) filter (`OpenAdjust`).
pub fn open_adjust<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
) -> VlcResult<VaFilterSys> {
    for (i, &name) in ADJUST_PARAMS_NAMES.iter().enumerate() {
        let default_val = if i == AdjustMode::Hue as usize {
            0.0
        } else {
            1.0
        };
        filter.var_create_float(name, default_val);
    }

    let data = VaFilterData::Adjust(AdjustData::default());
    match VaFilterSys::open(filter, backend, VaProcFilterType::ColorBalance, data) {
        Ok((sys, _)) => Ok(sys),
        Err(err) => {
            for name in ADJUST_PARAMS_NAMES {
                filter.var_destroy(name);
            }
            Err(err)
        }
    }
}

/// Runs one frame through the VAAPI `adjust` filter (`Adjust`).
pub fn adjust_frame<B: VaapiBackend>(
    sys: &mut VaFilterSys,
    backend: &mut B,
    src: &VaPicture,
) -> VlcResult<VaPicture> {
    sys.run_filter(backend, src)
}

/* -----------------------
 * Basic filters functions
 * ----------------------- */

fn basic_filter_update_va_filter_params(
    basic_data: &BasicFilterData,
    va_param: &mut VaProcFilterParameterBuffer,
) {
    va_param.value = basic_data.drv_value.load_relaxed();
}

fn open_basic_filter_init_filter_params<B: VaapiBackend>(
    filter: &FilterContext,
    backend: &mut B,
    dpy: VaDisplay,
    ctx: VaContextId,
    basic_data: &mut BasicFilterData,
) -> VlcResult<VaBufferPayload> {
    let caps = match backend.query_video_proc_filter_caps(dpy, ctx, basic_data.filter_type)? {
        VaProcFilterCaps::Basic(c) => c,
        _ => return Err(VlcError::Generic("unexpected caps type for basic filter".into())),
    };
    let cap = caps
        .first()
        .ok_or_else(|| VlcError::Generic("no capabilities reported for basic filter".into()))?;

    let vlc_sigma = vlc_clip(
        filter.var_inherit_float(basic_data.name, 1.0),
        basic_data.vlc_range.min_value,
        basic_data.vlc_range.max_value,
    );
    basic_data.drv_range = cap.range;

    let drv_sigma = get_drv_sigma(
        vlc_sigma,
        basic_data.vlc_range,
        basic_data.drv_range.min_value,
        basic_data.drv_range.max_value,
    );
    basic_data.drv_value = AtomicF32::new(drv_sigma);

    Ok(VaBufferPayload::BasicFilter(VaProcFilterParameterBuffer {
        filter_type: basic_data.filter_type,
        value: drv_sigma,
    }))
}

/// Opens a generic single-sigma VAAPI filter (`OpenBasicFilter`).
pub fn open_basic_filter<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
    filter_type: VaProcFilterType,
    sigma_name: &'static str,
    vlc_range: SigmaRange,
) -> VlcResult<VaFilterSys> {
    filter.var_create_float(sigma_name, 1.0);
    let data = VaFilterData::Basic(BasicFilterData {
        drv_value: AtomicF32::new(0.0),
        drv_range: VaProcFilterValueRange::default(),
        vlc_range,
        name: sigma_name,
        filter_type,
    });

    match VaFilterSys::open(filter, backend, filter_type, data) {
        Ok((sys, _)) => Ok(sys),
        Err(err) => {
            filter.var_destroy(sigma_name);
            Err(err)
        }
    }
}

/// Opens the VAAPI denoise filter (`OpenDenoiseFilter`).
pub fn open_denoise_filter<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
) -> VlcResult<VaFilterSys> {
    open_basic_filter(
        filter,
        backend,
        VaProcFilterType::NoiseReduction,
        "denoise-sigma",
        VLC_DENOISE_SIGMA_RANGE,
    )
}

/// Opens the VAAPI sharpen filter (`OpenSharpenFilter`).
pub fn open_sharpen_filter<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
) -> VlcResult<VaFilterSys> {
    open_basic_filter(
        filter,
        backend,
        VaProcFilterType::Sharpening,
        "sharpen-sigma",
        VLC_SHARPEN_SIGMA_RANGE,
    )
}

/// Runs one frame through a VAAPI basic filter (`BasicFilter`).
pub fn basic_filter_frame<B: VaapiBackend>(
    sys: &mut VaFilterSys,
    backend: &mut B,
    src: &VaPicture,
) -> VlcResult<VaPicture> {
    sys.run_filter(backend, src)
}

/* ---------------------
 * Deinterlace functions
 * --------------------- */

/// Updates the deinterlacing picture history ring and returns the current center picture.
pub fn deinterlace_update_history(deint_data: &mut DeintData, src: VaPicture) -> VaPicture {
    if deint_data.history.len() == deint_data.history_sz {
        deint_data.history.remove(0);
    }
    deint_data.history.push(src);
    let idx = deint_data
        .cur_pic_idx
        .min(deint_data.history.len().saturating_sub(1));
    deint_data.history[idx].clone()
}

fn deinterlace_update_filter_params(
    deint_data: &DeintData,
    va_params: &mut VaProcFilterParameterBufferDeinterlacing,
) {
    let cur = &deint_data.history[deint_data.cur_pic_idx];
    va_params.flags = if cur.b_top_field_first {
        0
    } else {
        VA_DEINTERLACING_BOTTOM_FIELD_FIRST
    };
    let bottom_frame = if cur.b_top_field_first { 1 } else { 0 };
    if deint_data.cur_frame == bottom_frame {
        va_params.flags |= VA_DEINTERLACING_BOTTOM_FIELD;
    }
}

fn deinterlace_update_reference_frames(deint_data: &mut DeintData) {
    for i in 0..deint_data.num_backward_refs {
        let idx = deint_data.num_forward_refs + 1 + i;
        deint_data.backward_refs[i] = deint_data.history[idx].surface;
    }
    for i in 0..deint_data.num_forward_refs {
        let idx = deint_data.num_forward_refs - 1 - i;
        deint_data.forward_refs[i] = deint_data.history[idx].surface;
    }
}

fn deinterlace_update_pipeline_params(
    deint_data: &DeintData,
    pipeline_param: &mut VaProcPipelineParameterBuffer,
) {
    pipeline_param.backward_references = deint_data.backward_refs.clone();
    pipeline_param.forward_references = deint_data.forward_refs.clone();
}

/// Flushes deinterlace history and resets timing metadata (`Deinterlace_Flush`).
pub fn deinterlace_flush_data(deint_data: &mut DeintData) {
    deint_data.history.clear();
    for meta in &mut deint_data.meta {
        meta.date = VLC_TICK_INVALID;
        meta.i_nb_fields = 2;
    }
}

/// Flushes a VAAPI deinterlace filter (`Deinterlace_Flush`).
pub fn deinterlace_flush(sys: &mut VaFilterSys) {
    if let VaFilterData::Deinterlace(deint) = &mut sys.data {
        deinterlace_flush_data(deint);
    }
}

fn open_deinterlace_is_valid_type(
    caps: &[VaProcFilterCapDeinterlacing],
    deint_mode: &DeintMode,
) -> bool {
    caps.iter().any(|c| c.deint_type == deint_mode.deint_type)
}

/// Selects the best supported VAAPI deinterlacing mode (`OpenDeinterlace_GetMode`).
pub fn open_deinterlace_get_mode(
    filter: &mut FilterContext,
    deint_mode: Option<&str>,
    caps: &[VaProcFilterCapDeinterlacing],
) -> VlcResult<DeintMode> {
    let mut fallback = false;
    if let Some(requested) = deint_mode
        && requested != "auto"
    {
        for mode in DEINT_MODES {
            if requested == mode.name && open_deinterlace_is_valid_type(caps, &mode) {
                filter
                    .logs
                    .push(format!("using {} deinterlace method", mode.name));
                return Ok(mode);
            }
        }
        fallback = true;
    }

    for mode in DEINT_MODES {
        if open_deinterlace_is_valid_type(caps, &mode) {
            if fallback {
                filter.logs.push(format!(
                    "{} algorithm not available, falling back to {} algorithm",
                    deint_mode.unwrap_or("unknown"),
                    mode.name
                ));
            } else {
                filter
                    .logs
                    .push(format!("using {} deinterlace method", mode.name));
            }
            return Ok(mode);
        }
    }

    filter.logs.push("no algorithm available".to_string());
    Err(VlcError::Generic("no deinterlace algorithm available".into()))
}

fn open_deinterlace_init_filter_params<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
    dpy: VaDisplay,
    ctx: VaContextId,
    deint_data: &mut DeintData,
) -> VlcResult<VaBufferPayload> {
    let caps = match backend.query_video_proc_filter_caps(
        dpy,
        ctx,
        VaProcFilterType::Deinterlacing,
    )? {
        VaProcFilterCaps::Deinterlacing(c) => c,
        _ => return Err(VlcError::Generic("unexpected caps type for Deinterlacing".into())),
    };

    let requested = filter.var_inherit_string("deinterlace-mode");
    let mode = open_deinterlace_get_mode(filter, requested.as_deref(), &caps)?;

    deint_data.b_double_rate = mode.b_double_rate;

    Ok(VaBufferPayload::Deinterlacing(
        VaProcFilterParameterBufferDeinterlacing {
            filter_type: VaProcFilterType::Deinterlacing,
            algorithm: mode.deint_type,
            flags: 0,
        },
    ))
}

fn open_deinterlace_init_history(deint_data: &mut DeintData, pipeline_caps: &VaProcPipelineCaps) {
    let sz_backward = pipeline_caps.num_backward_references as usize;
    let sz_forward = pipeline_caps.num_forward_references as usize;
    let history_sz = sz_backward + 1 + sz_forward;

    deint_data.history = Vec::with_capacity(history_sz);
    deint_data.cur_pic_idx = sz_forward;
    deint_data.history_sz = history_sz;
    deint_data.backward_refs = vec![VA_INVALID_ID; sz_backward];
    deint_data.forward_refs = vec![VA_INVALID_ID; sz_forward];
    deint_data.num_backward_refs = sz_backward;
    deint_data.num_forward_refs = sz_forward;
}

/// Opens the VAAPI deinterlace filter (`OpenDeinterlace`).
pub fn open_deinterlace<B: VaapiBackend>(
    filter: &mut FilterContext,
    backend: &mut B,
) -> VlcResult<VaFilterSys> {
    let mut deint = DeintData::default();
    for meta in &mut deint.meta {
        meta.date = VLC_TICK_INVALID;
        meta.i_nb_fields = 2;
    }

    let (sys, _) = VaFilterSys::open(
        filter,
        backend,
        VaProcFilterType::Deinterlacing,
        VaFilterData::Deinterlace(deint),
    )?;
    Ok(sys)
}

/// Single-rate VAAPI deinterlacing (`Deinterlace` in `filters.c`).
pub fn deinterlace_frame<B: VaapiBackend>(
    sys: &mut VaFilterSys,
    backend: &mut B,
    src: VaPicture,
) -> VlcResult<Option<VaPicture>> {
    let cur = match &mut sys.data {
        VaFilterData::Deinterlace(deint) => {
            let cur = deinterlace_update_history(deint, src);
            if deint.history.len() < deint.history_sz {
                return Ok(None);
            }
            cur
        }
        _ => return Err(VlcError::Generic("filter is not a deinterlacer".into())),
    };

    let mut dest = sys.run_filter(backend, &cur)?;
    dest.b_progressive = true;
    Ok(Some(dest))
}

/// Double-rate VAAPI deinterlacing (`DeinterlaceX2` in `filters.c`).
pub fn deinterlace_x2_frame<B: VaapiBackend>(
    sys: &mut VaFilterSys,
    filter: &FilterContext,
    backend: &mut B,
    src: VaPicture,
) -> VlcResult<Vec<VaPicture>> {
    let src_date = src.date;
    let src_fields = src.i_nb_fields;
    let (cur, field_dur) = match &mut sys.data {
        VaFilterData::Deinterlace(deint) => {
            for i in 1..METADATA_SIZE {
                deint.meta[i - 1] = deint.meta[i];
            }
            deint.meta[METADATA_SIZE - 1] = DeintMeta {
                date: src_date,
                i_nb_fields: src_fields,
            };

            let cur = deinterlace_update_history(deint, src);
            if deint.history.len() < deint.history_sz {
                return Ok(Vec::new());
            }

            let mut first_valid = None;
            for i in 0..(METADATA_SIZE - 1) {
                if deint.meta[i].date != VLC_TICK_INVALID {
                    first_valid = Some(i);
                    break;
                }
            }

            let mut field_dur: VlcTick = 0;
            if let Some(idx) = first_valid {
                let mut fields_total: i64 = 0;
                for j in idx..(METADATA_SIZE - 1) {
                    fields_total += deint.meta[j].i_nb_fields as i64;
                }
                if fields_total > 0 && src_date != VLC_TICK_INVALID {
                    field_dur = (src_date - deint.meta[idx].date) / fields_total;
                }
            } else if filter.fmt_out.i_frame_rate_base != 0 {
                field_dur = vlc_tick_from_samples(
                    filter.fmt_out.i_frame_rate_base as i64,
                    filter.fmt_out.i_frame_rate as i64,
                );
            }

            (cur, field_dur)
        }
        _ => return Err(VlcError::Generic("filter is not a deinterlacer".into())),
    };

    let mut out = Vec::with_capacity(2);
    for frame_idx in 0..2 {
        if let VaFilterData::Deinterlace(deint) = &mut sys.data {
            deint.cur_frame = frame_idx;
        }
        let mut pic = sys.run_filter(backend, &cur)?;
        pic.b_progressive = true;
        pic.i_nb_fields = 1;
        out.push(pic);
    }

    out[0].date = cur.date;
    out[1].date = if out[0].date != VLC_TICK_INVALID {
        out[0].date + field_dur
    } else {
        VLC_TICK_INVALID
    };

    Ok(out)
}

/// Dispatches deinterlacing in either single-rate or double-rate mode.
pub fn deinterlace_auto_frame<B: VaapiBackend>(
    sys: &mut VaFilterSys,
    filter: &FilterContext,
    backend: &mut B,
    src: VaPicture,
) -> VlcResult<Vec<VaPicture>> {
    let double_rate = match &sys.data {
        VaFilterData::Deinterlace(d) => d.b_double_rate,
        _ => return Err(VlcError::Generic("filter is not a deinterlacer".into())),
    };
    if double_rate {
        deinterlace_x2_frame(sys, filter, backend, src)
    } else {
        Ok(deinterlace_frame(sys, backend, src)?.into_iter().collect())
    }
}

/* -----------------
 * Module descriptor
 * ----------------- */

/// Chroma conversion capability entry (`vlc_chroma_conv_add` in `ProbeChroma`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaConvEntry {
    pub cost: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
    pub bidirectional: bool,
}

/// Probes supported VAAPI hardware-to-software chroma conversions (`ProbeChroma`).
pub fn probe_chroma() -> Vec<VlcChromaConvEntry> {
    vec![
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_420,
            out_chroma: VLC_CODEC_I420,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_420_10BPP,
            out_chroma: VLC_CODEC_P010,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_420_10BPP,
            out_chroma: VLC_CODEC_I420_10L,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_420_12BPP,
            out_chroma: VLC_CODEC_P012,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_420_12BPP,
            out_chroma: VLC_CODEC_I420_12L,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_422_10BPP,
            out_chroma: VLC_CODEC_Y210,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_422_12BPP,
            out_chroma: VLC_CODEC_Y212,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_444,
            out_chroma: VLC_CODEC_VUYX,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_444_10BPP,
            out_chroma: VLC_CODEC_Y410,
            bidirectional: true,
        },
        VlcChromaConvEntry {
            cost: 1.1,
            in_chroma: VLC_CODEC_VAAPI_444_12BPP,
            out_chroma: VLC_CODEC_Y412,
            bidirectional: true,
        },
    ]
}

/// Submodule capability descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct VaapiSubmoduleDescriptor {
    pub capability: &'static str,
    pub priority: i32,
    pub shortcuts: &'static [&'static str],
}

/// Module descriptor metadata for `modules/hw/vaapi/filters.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct VaapiModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub submodules: Vec<VaapiSubmoduleDescriptor>,
}

/// Returns the static module descriptor for VAAPI filters.
pub fn vlc_module_descriptor() -> VaapiModuleDescriptor {
    VaapiModuleDescriptor {
        shortname: "VAAPI filters",
        description: "Video Accelerated API filters",
        submodules: vec![
            VaapiSubmoduleDescriptor {
                capability: "video filter",
                priority: 2,
                shortcuts: &["adjust"],
            },
            VaapiSubmoduleDescriptor {
                capability: "video filter",
                priority: 0,
                shortcuts: &["deinterlace"],
            },
            VaapiSubmoduleDescriptor {
                capability: "video filter",
                priority: 2,
                shortcuts: &["denoise"],
            },
            VaapiSubmoduleDescriptor {
                capability: "video filter",
                priority: 2,
                shortcuts: &["sharpen"],
            },
            VaapiSubmoduleDescriptor {
                capability: "video converter",
                priority: 10,
                shortcuts: &[],
            },
            VaapiSubmoduleDescriptor {
                capability: "chroma conv probe",
                priority: 0,
                shortcuts: &[],
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVaapiBackend {
        next_id: u32,
        buffers: HashMap<VaBufferId, VaBufferPayload>,
        color_balance_caps: Vec<VaProcFilterCapColorBalance>,
        deint_caps: Vec<VaProcFilterCapDeinterlacing>,
        pipeline_caps: VaProcPipelineCaps,
        last_pipeline: Option<VaProcPipelineParameterBuffer>,
        last_filter_payload: Option<VaBufferPayload>,
    }

    impl MockVaapiBackend {
        fn new() -> Self {
            Self {
                next_id: 1,
                buffers: HashMap::new(),
                color_balance_caps: vec![
                    VaProcFilterCapColorBalance {
                        attrib_type: VaProcColorBalanceType::Contrast,
                        range: VaProcFilterValueRange {
                            min_value: 0.0,
                            max_value: 10.0,
                            default_value: 1.0,
                            step: 0.1,
                        },
                    },
                    VaProcFilterCapColorBalance {
                        attrib_type: VaProcColorBalanceType::Brightness,
                        range: VaProcFilterValueRange {
                            min_value: -100.0,
                            max_value: 100.0,
                            default_value: 0.0,
                            step: 1.0,
                        },
                    },
                    VaProcFilterCapColorBalance {
                        attrib_type: VaProcColorBalanceType::Hue,
                        range: VaProcFilterValueRange {
                            min_value: -180.0,
                            max_value: 180.0,
                            default_value: 0.0,
                            step: 1.0,
                        },
                    },
                    VaProcFilterCapColorBalance {
                        attrib_type: VaProcColorBalanceType::Saturation,
                        range: VaProcFilterValueRange {
                            min_value: 0.0,
                            max_value: 10.0,
                            default_value: 1.0,
                            step: 0.1,
                        },
                    },
                ],
                deint_caps: vec![
                    VaProcFilterCapDeinterlacing {
                        deint_type: VaProcDeinterlacingType::Bob,
                    },
                    VaProcFilterCapDeinterlacing {
                        deint_type: VaProcDeinterlacingType::Weave,
                    },
                ],
                pipeline_caps: VaProcPipelineCaps {
                    pipeline_flags: VA_PROC_PIPELINE_FAST,
                    filter_flags: 0,
                    num_forward_references: 1,
                    num_backward_references: 1,
                },
                last_pipeline: None,
                last_filter_payload: None,
            }
        }

        fn alloc_id(&mut self) -> u32 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    impl VaapiBackend for MockVaapiBackend {
        fn hold_device(&mut self) -> VlcResult<VaDisplay> {
            Ok(0x1000)
        }

        fn release_device(&mut self, _dpy: VaDisplay) {}

        fn pool_new(
            &mut self,
            _dpy: VaDisplay,
            count: usize,
            _fmt: &VideoFormat,
        ) -> VlcResult<Vec<VaSurfaceId>> {
            Ok((0..count).map(|_| self.alloc_id()).collect())
        }

        fn pool_wait(&mut self, pool: &[VaSurfaceId]) -> VlcResult<VaPicture> {
            let surface = *pool
                .first()
                .ok_or_else(|| VlcError::Generic("empty pool".into()))?;
            Ok(VaPicture {
                surface,
                ..VaPicture::default()
            })
        }

        fn pool_release(&mut self, _dpy: VaDisplay, _pool: Vec<VaSurfaceId>) {}

        fn create_config_checked(
            &mut self,
            _dpy: VaDisplay,
            _profile: VaProfile,
            _entrypoint: VaEntrypoint,
            _chroma: VlcFourcc,
        ) -> VlcResult<VaConfigId> {
            Ok(self.alloc_id())
        }

        fn destroy_config(&mut self, _dpy: VaDisplay, _conf: VaConfigId) {}

        fn create_context(
            &mut self,
            _dpy: VaDisplay,
            _conf: VaConfigId,
            _width: u32,
            _height: u32,
            _surface_ids: &[VaSurfaceId],
        ) -> VlcResult<VaContextId> {
            Ok(self.alloc_id())
        }

        fn destroy_context(&mut self, _dpy: VaDisplay, _ctx: VaContextId) {}

        fn is_video_proc_filter_available(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            _filter_type: VaProcFilterType,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn query_video_proc_filter_caps(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            filter_type: VaProcFilterType,
        ) -> VlcResult<VaProcFilterCaps> {
            match filter_type {
                VaProcFilterType::ColorBalance => {
                    Ok(VaProcFilterCaps::ColorBalance(self.color_balance_caps.clone()))
                }
                VaProcFilterType::Deinterlacing => {
                    Ok(VaProcFilterCaps::Deinterlacing(self.deint_caps.clone()))
                }
                VaProcFilterType::NoiseReduction | VaProcFilterType::Sharpening => {
                    Ok(VaProcFilterCaps::Basic(vec![VaProcFilterCap {
                        range: VaProcFilterValueRange {
                            min_value: 0.0,
                            max_value: 64.0,
                            default_value: 32.0,
                            step: 1.0,
                        },
                    }]))
                }
                VaProcFilterType::None => Err(VlcError::Unsupported("none".into())),
            }
        }

        fn query_video_proc_pipeline_caps(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            _filters: &[VaBufferId],
        ) -> VlcResult<VaProcPipelineCaps> {
            Ok(self.pipeline_caps.clone())
        }

        fn create_buffer(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            _buf_type: VaBufferType,
            payload: VaBufferPayload,
        ) -> VlcResult<VaBufferId> {
            let id = self.alloc_id();
            if let VaBufferPayload::Pipeline(ref p) = payload {
                self.last_pipeline = Some(p.clone());
            } else {
                self.last_filter_payload = Some(payload.clone());
            }
            self.buffers.insert(id, payload);
            Ok(id)
        }

        fn destroy_buffer(&mut self, _dpy: VaDisplay, buf: VaBufferId) {
            self.buffers.remove(&buf);
        }

        fn map_buffer_mut<'a>(
            &'a mut self,
            _dpy: VaDisplay,
            buf: VaBufferId,
        ) -> VlcResult<&'a mut VaBufferPayload> {
            self.buffers
                .get_mut(&buf)
                .ok_or_else(|| VlcError::NotFound("buffer".into()))
        }

        fn unmap_buffer(&mut self, _dpy: VaDisplay, buf: VaBufferId) -> VlcResult<()> {
            if let Some(payload) = self.buffers.get(&buf) {
                self.last_filter_payload = Some(payload.clone());
            }
            Ok(())
        }

        fn begin_picture(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            _render_target: VaSurfaceId,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn render_picture(
            &mut self,
            _dpy: VaDisplay,
            _ctx: VaContextId,
            _buffers: &[VaBufferId],
        ) -> VlcResult<()> {
            Ok(())
        }

        fn end_picture(&mut self, _dpy: VaDisplay, _ctx: VaContextId) -> VlcResult<()> {
            Ok(())
        }
    }

    #[test]
    fn adjust_sigma_adaptation_and_callback_scaling() {
        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420,
            i_width: 1920,
            i_height: 1080,
            i_frame_rate: 30,
            i_frame_rate_base: 1,
        };
        let mut filter = FilterContext::new("adjust", fmt);
        let mut backend = MockVaapiBackend::new();

        let mut sys = open_adjust(&mut filter, &mut backend).expect("open_adjust");
        assert!(sys.b_pipeline_fast);

        // Update brightness to max (2.0) -> maps linearly to driver max (100.0).
        sys.filter_callback("brightness", 5.0).expect("clipped brightness");
        let src = VaPicture {
            surface: 99,
            date: vlc_tick_from_ms(100),
            ..VaPicture::default()
        };
        let out = adjust_frame(&mut sys, &mut backend, &src).expect("adjust_frame");
        assert_eq!(out.date, src.date);

        match backend.last_filter_payload.as_ref().expect("payload") {
            VaBufferPayload::ColorBalance(items) => {
                assert_eq!(items.len(), 4);
                assert!((items[1].value - 100.0).abs() < 1e-4);
            }
            other => panic!("unexpected payload: {other:?}"),
        }

        // Contrast adapts [0, 2] -> [0, 0.35], so sigma=2.0 gives 0.35/2.0 of drv_range.
        let adapted = adapt_adjust_sigma("contrast", 2.0, &VLC_ADJUST_SIGMA_RANGES[0]);
        assert!((adapted - 0.35).abs() < 1e-6);

        sys.close(&mut filter, &mut backend);
        assert_eq!(filter.vctx_out, VaVideoContextType::None);
    }

    #[test]
    fn denoise_and_sharpen_basic_filter_lifecycle() {
        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420_10BPP,
            i_width: 1280,
            i_height: 720,
            i_frame_rate: 60,
            i_frame_rate_base: 1,
        };
        let mut filter = FilterContext::new("denoise", fmt);
        let mut backend = MockVaapiBackend::new();

        let mut sys = open_denoise_filter(&mut filter, &mut backend).expect("open_denoise");
        sys.filter_callback("denoise-sigma", 1.5).expect("callback");
        assert!(sys.filter_callback("unknown-var", 1.0).is_err());

        let src = VaPicture {
            surface: 42,
            date: vlc_tick_from_ms(50),
            ..VaPicture::default()
        };
        let _dest = basic_filter_frame(&mut sys, &mut backend, &src).expect("denoise_frame");
        match backend.last_filter_payload.as_ref().expect("payload") {
            VaBufferPayload::BasicFilter(buf) => {
                // 1.5 in [0, 2] -> 48.0 in [0, 64].
                assert!((buf.value - 48.0).abs() < 1e-4);
                assert_eq!(buf.filter_type, VaProcFilterType::NoiseReduction);
            }
            other => panic!("unexpected payload: {other:?}"),
        }
        sys.close(&mut filter, &mut backend);
    }

    #[test]
    fn deinterlace_mode_selection_and_x2_history_timing() {
        let fmt = VideoFormat {
            i_chroma: VLC_CODEC_VAAPI_420,
            i_width: 1920,
            i_height: 1080,
            i_frame_rate: 30,
            i_frame_rate_base: 1,
        };
        let mut filter = FilterContext::new("deinterlace", fmt);
        filter
            .vars
            .insert("deinterlace-mode".into(), VlcValue::String("x".into()));
        let mut backend = MockVaapiBackend::new();

        // "x" is absent from mock caps, so it must fall back to "bob" (double-rate).
        let mut sys = open_deinterlace(&mut filter, &mut backend).expect("open_deinterlace");
        assert!(
            filter
                .logs
                .iter()
                .any(|l| l.contains("falling back to bob"))
        );

        // History size = 1 forward + 1 current + 1 backward = 3.
        let p0 = VaPicture {
            surface: 10,
            date: vlc_tick_from_ms(100),
            b_top_field_first: true,
            i_nb_fields: 2,
            ..VaPicture::default()
        };
        let p1 = VaPicture {
            surface: 11,
            date: vlc_tick_from_ms(140),
            b_top_field_first: true,
            i_nb_fields: 2,
            ..VaPicture::default()
        };
        let p2 = VaPicture {
            surface: 12,
            date: vlc_tick_from_ms(180),
            b_top_field_first: true,
            i_nb_fields: 2,
            ..VaPicture::default()
        };

        assert!(
            deinterlace_auto_frame(&mut sys, &filter, &mut backend, p0)
                .unwrap()
                .is_empty()
        );
        assert!(
            deinterlace_auto_frame(&mut sys, &filter, &mut backend, p1)
                .unwrap()
                .is_empty()
        );

        let out = deinterlace_auto_frame(&mut sys, &filter, &mut backend, p2).unwrap();
        assert_eq!(out.len(), 2);
        assert!(out[0].b_progressive && out[1].b_progressive);
        assert_eq!(out[0].i_nb_fields, 1);
        assert_eq!(out[1].i_nb_fields, 1);
        // Current frame is p1 (date 140ms); field_dur = (180 - 100) / 4 = 20ms -> 160ms.
        assert_eq!(out[0].date, vlc_tick_from_ms(140));
        assert_eq!(out[1].date, vlc_tick_from_ms(160));

        let pipe = backend.last_pipeline.as_ref().expect("pipeline params");
        assert_eq!(pipe.surface, 11);
        assert_eq!(pipe.forward_references, vec![10]);
        assert_eq!(pipe.backward_references, vec![12]);

        deinterlace_flush(&mut sys);
        sys.close(&mut filter, &mut backend);
    }

    #[test]
    fn chroma_probe_and_module_descriptor_match_upstream() {
        let chromas = probe_chroma();
        assert_eq!(chromas.len(), 10);
        assert!(chromas.iter().all(|c| vlc_vaapi_is_chroma_opaque(c.in_chroma)));
        assert!(!vlc_vaapi_is_chroma_opaque(VLC_CODEC_I420));

        let desc = vlc_module_descriptor();
        assert_eq!(desc.shortname, "VAAPI filters");
        assert_eq!(desc.submodules.len(), 6);
        assert_eq!(desc.submodules[0].shortcuts, &["adjust"]);
        assert_eq!(desc.submodules[4].priority, 10);
    }
}
