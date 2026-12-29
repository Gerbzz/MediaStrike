//! Pure-Rust port of `videolan/vlc` `src/input/decoder_helpers.c`.
//!
//! Upstream provenance:
//! - File: `src/input/decoder_helpers.c`
//! - Copyright (C) 1999-2019 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Gildas Bazin, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides decoder initialization, capability-based module loading, cleanup,
//! video format/output negotiation (HDTV 1088->1080 quirk, SAR reduction,
//! YUV chroma plane alignment, visible bounds validation, color space defaults),
//! picture allocation, and encoder helper functions.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum numerator/denominator bound used by `vlc_ureduce` for SAR normalization.
pub const SAR_REDUCE_MAX: u64 = 50_000;

/// Broken HDTV coded height fixed when the `hdtv-fix` option is enabled.
pub const HDTV_BROKEN_HEIGHT: u32 = 1088;

/// Target HDTV visible height after applying the `hdtv-fix` correction.
pub const HDTV_FIXED_HEIGHT: u32 = 1080;

/// Numerator multiplier applied to SAR when fixing 1088->1080 HDTV streams.
pub const HDTV_SAR_NUM_FACTOR: u32 = 135;

/// Denominator multiplier applied to SAR when fixing 1088->1080 HDTV streams.
pub const HDTV_SAR_DEN_FACTOR: u32 = 136;

/// Module capability names for decoders, indexed by [`EsCategory`].
pub const DECODER_CAPS: [(EsCategory, &str); 3] = [
    (EsCategory::Video, "video decoder"),
    (EsCategory::Audio, "audio decoder"),
    (EsCategory::Spu, "spu decoder"),
];

/// Module capability names for packetizers, indexed by [`EsCategory`].
pub const PACKETIZER_CAPS: [(EsCategory, &str); 3] = [
    (EsCategory::Video, "video packetizer"),
    (EsCategory::Audio, "audio packetizer"),
    (EsCategory::Spu, "spu packetizer"),
];

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Color transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    Bt470Bg,
    Bt470M,
    SmpteSt2084,
    Hlg,
}

/// YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
    Srgb,
}

/// Color quantization range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bitspersample: u16,
}

/// Subtitle / SPU format description (`subs_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubsFormat {
    pub encoding: Option<String>,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    /// Initializes an `EsFormat` for a given category and codec (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }

    /// Copies all format fields from `src` into `self` (`es_format_Copy`).
    pub fn copy_from(&mut self, src: &Self) {
        *self = src.clone();
    }

    /// Resets and releases format buffers (`es_format_Clean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Plane scaling ratio (`vlc_rational_t` equivalent in `vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneRatio {
    pub num: u32,
    pub den: u32,
}

/// Per-plane sampling factors for a chroma format.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneDesc {
    pub w: PlaneRatio,
    pub h: PlaneRatio,
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcChromaDescription {
    pub plane_count: usize,
    pub planes: [ChromaPlaneDesc; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub is_yuv: bool,
}

const PLANE_1X1: ChromaPlaneDesc = ChromaPlaneDesc {
    w: PlaneRatio { num: 1, den: 1 },
    h: PlaneRatio { num: 1, den: 1 },
};

const PLANE_HALF_WH: ChromaPlaneDesc = ChromaPlaneDesc {
    w: PlaneRatio { num: 1, den: 2 },
    h: PlaneRatio { num: 1, den: 2 },
};

const PLANE_HALF_W: ChromaPlaneDesc = ChromaPlaneDesc {
    w: PlaneRatio { num: 1, den: 2 },
    h: PlaneRatio { num: 1, den: 1 },
};

/// Returns the chroma plane description for a known picture FourCC (`vlc_fourcc_GetChromaDescription`).
pub const fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<VlcChromaDescription> {
    let b = fourcc.to_bytes();
    match &b {
        b"I420" | b"IYUV" | b"YV12" => Some(VlcChromaDescription {
            plane_count: 3,
            planes: [PLANE_1X1, PLANE_HALF_WH, PLANE_HALF_WH, PLANE_1X1],
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
        }),
        b"NV12" | b"NV21" => Some(VlcChromaDescription {
            plane_count: 2,
            planes: [PLANE_1X1, PLANE_HALF_WH, PLANE_1X1, PLANE_1X1],
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
        }),
        b"P010" | b"P016" => Some(VlcChromaDescription {
            plane_count: 2,
            planes: [PLANE_1X1, PLANE_HALF_WH, PLANE_1X1, PLANE_1X1],
            pixel_size: 2,
            pixel_bits: 10,
            is_yuv: true,
        }),
        b"I422" | b"YV16" => Some(VlcChromaDescription {
            plane_count: 3,
            planes: [PLANE_1X1, PLANE_HALF_W, PLANE_HALF_W, PLANE_1X1],
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
        }),
        b"YUY2" | b"UYVY" | b"YVYU" => Some(VlcChromaDescription {
            plane_count: 1,
            planes: [PLANE_HALF_W, PLANE_1X1, PLANE_1X1, PLANE_1X1],
            pixel_size: 2,
            pixel_bits: 16,
            is_yuv: true,
        }),
        b"I444" => Some(VlcChromaDescription {
            plane_count: 3,
            planes: [PLANE_1X1, PLANE_1X1, PLANE_1X1, PLANE_1X1],
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
        }),
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" => Some(VlcChromaDescription {
            plane_count: 1,
            planes: [PLANE_1X1, PLANE_1X1, PLANE_1X1, PLANE_1X1],
            pixel_size: 4,
            pixel_bits: 32,
            is_yuv: false,
        }),
        b"RV24" => Some(VlcChromaDescription {
            plane_count: 1,
            planes: [PLANE_1X1, PLANE_1X1, PLANE_1X1, PLANE_1X1],
            pixel_size: 3,
            pixel_bits: 24,
            is_yuv: false,
        }),
        b"RV16" => Some(VlcChromaDescription {
            plane_count: 1,
            planes: [PLANE_1X1, PLANE_1X1, PLANE_1X1, PLANE_1X1],
            pixel_size: 2,
            pixel_bits: 16,
            is_yuv: false,
        }),
        _ => None,
    }
}

/// Returns `true` when `fourcc` represents a YUV pixel format (`vlc_fourcc_IsYUV`).
pub const fn vlc_fourcc_is_yuv(fourcc: VlcFourcc) -> bool {
    match vlc_fourcc_get_chroma_description(fourcc) {
        Some(desc) => desc.is_yuv,
        None => false,
    }
}

/// Computes greatest common divisor of two `u64` values.
const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

/// Reduces fraction `num / den` such that both components do not exceed `max` (`vlc_ureduce`).
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> VlcRational {
    if num == 0 && den == 0 {
        return VlcRational::new(0, 1);
    }
    if den == 0 {
        return VlcRational::new(1, 0);
    }
    if num == 0 {
        return VlcRational::new(0, 1);
    }

    let g = gcd_u64(num, den);
    let mut a = num / g;
    let mut b = den / g;

    if max == 0 || (a <= max && b <= max) {
        return VlcRational::new(
            u32::try_from(a).unwrap_or(u32::MAX),
            u32::try_from(b).unwrap_or(u32::MAX),
        );
    }

    let mut p0: u64 = 0;
    let mut q0: u64 = 1;
    let mut p1: u64 = 1;
    let mut q1: u64 = 0;

    while b != 0 {
        let k = a / b;
        let next_p = p0.saturating_add(k.saturating_mul(p1));
        let next_q = q0.saturating_add(k.saturating_mul(q1));
        if next_p > max || next_q > max {
            let m_p = if p1 > 0 && max >= p0 {
                (max - p0) / p1
            } else {
                u64::MAX
            };
            let m_q = if q1 > 0 && max >= q0 {
                (max - q0) / q1
            } else {
                u64::MAX
            };
            let m = m_p.min(m_q);
            if m > 0 {
                let semi_p = p0 + m * p1;
                let semi_q = q0 + m * q1;
                if q1 == 0 || m.saturating_mul(2) >= k {
                    return VlcRational::new(
                        u32::try_from(semi_p).unwrap_or(u32::MAX),
                        u32::try_from(semi_q).unwrap_or(u32::MAX),
                    );
                }
            }
            return VlcRational::new(
                u32::try_from(p1).unwrap_or(u32::MAX),
                u32::try_from(q1).unwrap_or(u32::MAX),
            );
        }
        p0 = p1;
        q0 = q1;
        p1 = next_p;
        q1 = next_q;
        let r = a % b;
        a = b;
        b = r;
    }

    VlcRational::new(
        u32::try_from(p1).unwrap_or(u32::MAX),
        u32::try_from(q1).unwrap_or(u32::MAX),
    )
}

/// Fills unspecified colorimetry fields in `video` based on resolution and chroma (`video_format_AdjustColorSpace`).
pub fn video_format_adjust_color_space(video: &mut VideoFormat) {
    if !vlc_fourcc_is_yuv(video.chroma) {
        if video.primaries == ColorPrimaries::Undef {
            video.primaries = ColorPrimaries::Bt709;
        }
        if video.transfer == TransferFunc::Undef {
            video.transfer = TransferFunc::Srgb;
        }
        if video.space == ColorSpace::Undef {
            video.space = ColorSpace::Srgb;
        }
        if video.color_range == ColorRange::Undef {
            video.color_range = ColorRange::Full;
        }
        return;
    }

    let is_hd = video.visible_height > 576 || video.visible_width > 768;
    if video.primaries == ColorPrimaries::Undef {
        video.primaries = if is_hd {
            ColorPrimaries::Bt709
        } else {
            ColorPrimaries::Bt601_625
        };
    }
    if video.transfer == TransferFunc::Undef {
        video.transfer = match video.primaries {
            ColorPrimaries::Bt709 => TransferFunc::Bt709,
            ColorPrimaries::Bt601_525 | ColorPrimaries::Bt601_625 => TransferFunc::Bt470Bg,
            ColorPrimaries::Bt2020 => TransferFunc::Bt709,
            _ => TransferFunc::Bt709,
        };
    }
    if video.space == ColorSpace::Undef {
        video.space = if is_hd {
            ColorSpace::Bt709
        } else {
            ColorSpace::Bt601
        };
    }
    if video.color_range == ColorRange::Undef {
        video.color_range = ColorRange::Limited;
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Vec<u8>>,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
}

/// Allocates a new picture sized for `video` (`picture_NewFromFormat`).
pub fn picture_new_from_format(video: &VideoFormat) -> Picture {
    let mut planes = Vec::new();
    if let Some(dsc) = vlc_fourcc_get_chroma_description(video.chroma) {
        for idx in 0..dsc.plane_count {
            let p = dsc.planes[idx];
            let pw = (video.width as u64)
                .saturating_mul(p.w.num as u64)
                / (p.w.den.max(1) as u64);
            let ph = (video.height as u64)
                .saturating_mul(p.h.num as u64)
                / (p.h.den.max(1) as u64);
            let byte_len = pw
                .saturating_mul(ph)
                .saturating_mul(dsc.pixel_size as u64) as usize;
            planes.push(vec![0u8; byte_len]);
        }
    }
    Picture {
        format: video.clone(),
        planes,
        pts: VLC_TICK_INVALID,
        dts: VLC_TICK_INVALID,
        progressive: true,
        top_field_first: false,
    }
}

/// Opaque hardware video context (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoContext {
    pub name: String,
    pub device_type: u32,
}

/// Opaque hardware decoder device (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecoderDevice {
    pub name: String,
    pub device_type: u32,
}

/// Descriptor for an available module (`module_t` metadata).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

/// Active loaded module instance (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleHandle {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

/// Log severity level for decoder diagnostic messages.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Warn,
    Err,
}

/// Diagnostic message recorded by decoder helpers (`msg_Warn` / `msg_Err`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Callback invoked to update downstream video output (`decoder_owner_callbacks.video.format_update`).
pub type FormatUpdateFn = Arc<dyn Fn(&mut Decoder, Option<&VideoContext>) -> VlcResult<()> + Send + Sync>;

/// Callback invoked to allocate a new picture (`decoder_owner_callbacks.video.buffer_new`).
pub type BufferNewFn = Arc<dyn Fn(&mut Decoder) -> VlcResult<Picture> + Send + Sync>;

/// Video callbacks inside `decoder_owner_callbacks`.
#[derive(Clone, Default)]
pub struct DecoderVideoCallbacks {
    pub format_update: Option<FormatUpdateFn>,
    pub buffer_new: Option<BufferNewFn>,
}

impl fmt::Debug for DecoderVideoCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecoderVideoCallbacks")
            .field("format_update", &self.format_update.is_some())
            .field("buffer_new", &self.buffer_new.is_some())
            .finish()
    }
}

/// Owner callbacks attached to a [`Decoder`] (`struct decoder_owner_callbacks`).
#[derive(Clone, Default, Debug)]
pub struct DecoderCallbacks {
    pub video: DecoderVideoCallbacks,
}

/// Decoder / packetizer function slots (`pf_decode`, `pf_get_cc`, `pf_packetize`, `pf_flush`).
pub type DecodeFn = Arc<dyn Fn(&mut Decoder, Option<VlcFrame>) -> VlcResult<()> + Send + Sync>;
pub type GetCcFn = Arc<dyn Fn(&mut Decoder) -> Option<VlcFrame> + Send + Sync>;
pub type PacketizeFn = Arc<dyn Fn(&mut Decoder, Option<VlcFrame>) -> Option<VlcFrame> + Send + Sync>;
pub type FlushFn = Arc<dyn Fn(&mut Decoder) + Send + Sync>;

/// Pure-Rust representation of VLC `decoder_t`.
#[derive(Clone, Default)]
pub struct Decoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub i_extra_picture_buffers: i32,
    pub b_frame_drop_allowed: bool,
    pub pf_decode: Option<DecodeFn>,
    pub pf_get_cc: Option<GetCcFn>,
    pub pf_packetize: Option<PacketizeFn>,
    pub pf_flush: Option<FlushFn>,
    pub module: Option<ModuleHandle>,
    pub description: Option<VlcMeta>,
    pub cbs: Option<DecoderCallbacks>,
    pub vars: HashMap<String, VlcValue>,
    pub available_modules: Vec<ModuleDescriptor>,
    pub logs: Vec<DecoderLogEntry>,
}

impl fmt::Debug for Decoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoder")
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("i_extra_picture_buffers", &self.i_extra_picture_buffers)
            .field("b_frame_drop_allowed", &self.b_frame_drop_allowed)
            .field("has_pf_decode", &self.pf_decode.is_some())
            .field("has_pf_get_cc", &self.pf_get_cc.is_some())
            .field("has_pf_packetize", &self.pf_packetize.is_some())
            .field("has_pf_flush", &self.pf_flush.is_some())
            .field("module", &self.module)
            .field("description", &self.description)
            .field("cbs", &self.cbs)
            .finish()
    }
}

impl Decoder {
    /// Creates a new uninitialized decoder instance.
    pub fn new() -> Self {
        Self::default()
    }

    fn var_create_get_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }

    fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }

    fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push(DecoderLogEntry {
            level: LogLevel::Warn,
            message: msg.into(),
        });
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(DecoderLogEntry {
            level: LogLevel::Err,
            message: msg.into(),
        });
    }
}

/// Callback invoked by an encoder to obtain a hardware decoder device.
pub type EncoderGetDeviceFn = Arc<dyn Fn(&mut Encoder) -> Option<DecoderDevice> + Send + Sync>;

/// Video callbacks inside `vlc_encoder_owner_callbacks`.
#[derive(Clone, Default)]
pub struct EncoderVideoCallbacks {
    pub get_device: Option<EncoderGetDeviceFn>,
}

impl fmt::Debug for EncoderVideoCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncoderVideoCallbacks")
            .field("get_device", &self.get_device.is_some())
            .finish()
    }
}

/// Owner callbacks attached to an [`Encoder`].
#[derive(Clone, Default, Debug)]
pub struct EncoderCallbacks {
    pub video: EncoderVideoCallbacks,
}

/// Close operation callback in `vlc_encoder_operations`.
pub type EncoderCloseFn = Arc<dyn Fn(&mut Encoder) + Send + Sync>;

/// Operations table for an [`Encoder`] (`struct vlc_encoder_operations`).
#[derive(Clone, Default)]
pub struct EncoderOps {
    pub close: Option<EncoderCloseFn>,
}

impl fmt::Debug for EncoderOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncoderOps")
            .field("close", &self.close.is_some())
            .finish()
    }
}

/// Pure-Rust representation of VLC `encoder_t`.
#[derive(Clone, Default, Debug)]
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub cbs: Option<EncoderCallbacks>,
    pub ops: Option<EncoderOps>,
    pub objres: Vec<String>,
    pub destroyed: bool,
}

/// Looks up the capability string for `cat` in `DECODER_CAPS` or `PACKETIZER_CAPS`.
pub fn capability_for_category(cat: EsCategory, packetizer: bool) -> Option<&'static str> {
    let table = if packetizer {
        &PACKETIZER_CAPS
    } else {
        &DECODER_CAPS
    };
    table
        .iter()
        .find_map(|(entry_cat, cap)| (*entry_cat == cat).then_some(*cap))
}

/// Initializes a decoder from an input elementary stream format (`decoder_Init`).
///
/// Resets picture buffer count, frame drop flag, module/function pointers, copies `fmt`
/// into both `fmt_in` and `dec.fmt_in`, and initializes `dec.fmt_out` with `fmt.cat`
/// and a zero codec.
pub fn decoder_init(dec: &mut Decoder, fmt_in: &mut EsFormat, fmt: &EsFormat) {
    dec.i_extra_picture_buffers = 0;
    dec.b_frame_drop_allowed = false;

    dec.pf_decode = None;
    dec.pf_get_cc = None;
    dec.pf_packetize = None;
    dec.pf_flush = None;
    dec.module = None;

    fmt_in.copy_from(fmt);
    dec.fmt_in = fmt_in.clone();
    dec.fmt_out = EsFormat::init(fmt.cat, VlcFourcc(0));
}

/// Loads a decoder or packetizer module matching `dec.fmt_in.cat` (`decoder_LoadModule`).
///
/// Returns `Ok(())` when a matching module is bound to `dec.module`, `Err(VlcError::InvalidArg)`
/// if `dec.fmt_in.cat` has no capability or a module is already loaded, or `Err(VlcError::NotFound)`
/// (`VLC_ENOENT`) if no matching module is available.
pub fn decoder_load_module(
    dec: &mut Decoder,
    packetizer: bool,
    use_varoption: bool,
) -> VlcResult<()> {
    if dec.fmt_in.cat == EsCategory::Unknown {
        return Err(VlcError::InvalidArg(
            "decoder_load_module requires known ES category".into(),
        ));
    }
    if dec.module.is_some() {
        return Err(VlcError::InvalidArg(
            "decoder_load_module called with module already loaded".into(),
        ));
    }

    let cap = capability_for_category(dec.fmt_in.cat, packetizer).ok_or_else(|| {
        VlcError::InvalidArg(format!("unsupported ES category {:?}", dec.fmt_in.cat))
    })?;

    let option = if use_varoption {
        Some(if packetizer { "packetizer" } else { "codec" })
    } else {
        None
    };

    let preferred_name = option.and_then(|opt| dec.var_inherit_string(opt).map(str::to_owned));

    let chosen = dec
        .available_modules
        .iter()
        .filter(|m| m.capability == cap)
        .filter(|m| match &preferred_name {
            Some(pref) => m.name == *pref,
            None => true,
        })
        .max_by_key(|m| m.score)
        .cloned();

    match chosen {
        Some(m) => {
            dec.module = Some(ModuleHandle {
                name: m.name,
                capability: m.capability,
                score: m.score,
            });
            Ok(())
        }
        None => Err(VlcError::NotFound(format!(
            "no module found for capability '{cap}'"
        ))),
    }
}

/// Cleans up a decoder by unloading its module, cleaning `fmt_out`, and dropping `description`
/// (`decoder_Clean`).
pub fn decoder_clean(dec: &mut Decoder) {
    if dec.module.is_some() {
        dec.module = None;
    }

    dec.fmt_out.clean();

    if dec.description.is_some() {
        dec.description = None;
    }
}

/// Updates the decoder's video output format without an explicit hardware video context
/// (`decoder_UpdateVideoFormat`).
pub fn decoder_update_video_format(dec: &mut Decoder) -> VlcResult<()> {
    decoder_update_video_output(dec, None)
}

/// Normalizes `dec.fmt_out.video` and notifies the owner's `format_update` callback
/// (`decoder_UpdateVideoOutput`).
pub fn decoder_update_video_output(
    dec: &mut Decoder,
    vctx_out: Option<&VideoContext>,
) -> VlcResult<()> {
    if dec.fmt_in.cat != EsCategory::Video || dec.cbs.is_none() {
        return Err(VlcError::InvalidArg(
            "decoder_update_video_output requires video ES and owner callbacks".into(),
        ));
    }

    let dsc = vlc_fourcc_get_chroma_description(dec.fmt_out.codec).ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported picture chroma {}",
            dec.fmt_out.codec
        ))
    })?;
    dec.fmt_out.video.chroma = dec.fmt_out.codec;

    if dec.fmt_out.video.visible_height == HDTV_BROKEN_HEIGHT && dec.var_create_get_bool("hdtv-fix")
    {
        dec.fmt_out.video.visible_height = HDTV_FIXED_HEIGHT;
        if dec.fmt_out.video.sar_num % HDTV_SAR_DEN_FACTOR == 0 {
            dec.fmt_out.video.sar_num = dec
                .fmt_out
                .video
                .sar_num
                .saturating_mul(HDTV_SAR_NUM_FACTOR);
            dec.fmt_out.video.sar_den = dec
                .fmt_out
                .video
                .sar_den
                .saturating_mul(HDTV_SAR_DEN_FACTOR);
        }
        dec.msg_warn("Fixing broken HDTV stream (display_height=1088)");
    }

    if dec.fmt_out.video.sar_num == 0 || dec.fmt_out.video.sar_den == 0 {
        dec.fmt_out.video.sar_num = 1;
        dec.fmt_out.video.sar_den = 1;
    }

    let reduced_sar = vlc_ureduce(
        dec.fmt_out.video.sar_num as u64,
        dec.fmt_out.video.sar_den as u64,
        SAR_REDUCE_MAX,
    );
    dec.fmt_out.video.sar_num = reduced_sar.num;
    dec.fmt_out.video.sar_den = reduced_sar.den;

    if vlc_fourcc_is_yuv(dec.fmt_out.video.chroma) {
        for plane in dsc.planes.iter().take(dsc.plane_count) {
            let w_den = plane.w.den;
            if w_den > 0 {
                let extra_padding = dec.fmt_out.video.width % w_den;
                if extra_padding != 0 {
                    let add = w_den - extra_padding;
                    match dec.fmt_out.video.width.checked_add(add) {
                        Some(v) => dec.fmt_out.video.width = v,
                        None => {
                            let cur_w = dec.fmt_out.video.width;
                            dec.msg_err(format!(
                                "Cannot add {add} to the decoder width {cur_w}"
                            ));
                            return Err(VlcError::InvalidArg(
                                "decoder video width overflow".into(),
                            ));
                        }
                    }
                }
            }

            let h_den = plane.h.den;
            if h_den > 0 {
                let extra_padding = dec.fmt_out.video.height % h_den;
                if extra_padding != 0 {
                    let add = h_den - extra_padding;
                    match dec.fmt_out.video.height.checked_add(add) {
                        Some(v) => dec.fmt_out.video.height = v,
                        None => {
                            let cur_h = dec.fmt_out.video.height;
                            dec.msg_err(format!(
                                "Cannot add {add} to the decoder height {cur_h}"
                            ));
                            return Err(VlcError::InvalidArg(
                                "decoder video height overflow".into(),
                            ));
                        }
                    }
                }
            }
        }
    }

    if dec.fmt_out.video.visible_width == 0 || dec.fmt_out.video.visible_height == 0 {
        if dec.fmt_in.video.visible_width != 0 && dec.fmt_in.video.visible_height != 0 {
            dec.fmt_out.video.visible_width = dec.fmt_in.video.visible_width;
            dec.fmt_out.video.visible_height = dec.fmt_in.video.visible_height;
            dec.fmt_out.video.x_offset = dec.fmt_in.video.x_offset;
            dec.fmt_out.video.y_offset = dec.fmt_in.video.y_offset;
        } else {
            dec.fmt_out.video.visible_width = dec.fmt_out.video.width;
            dec.fmt_out.video.visible_height = dec.fmt_out.video.height;
            dec.fmt_out.video.x_offset = 0;
            dec.fmt_out.video.y_offset = 0;
        }
    }

    let valid_x = dec
        .fmt_out
        .video
        .visible_width
        .checked_add(dec.fmt_out.video.x_offset)
        .is_some_and(|v| v <= dec.fmt_out.video.width);
    let valid_y = dec
        .fmt_out
        .video
        .visible_height
        .checked_add(dec.fmt_out.video.y_offset)
        .is_some_and(|v| v <= dec.fmt_out.video.height);
    if !valid_x || !valid_y {
        return Err(VlcError::InvalidArg(
            "visible video rectangle exceeds coded picture dimensions".into(),
        ));
    }

    video_format_adjust_color_space(&mut dec.fmt_out.video);

    let format_update = dec
        .cbs
        .as_ref()
        .and_then(|cbs| cbs.video.format_update.clone());
    match format_update {
        None => Ok(()),
        Some(cb) => cb(dec, vctx_out),
    }
}

/// Allocates a new output picture for a video decoder (`decoder_NewPicture`).
pub fn decoder_new_picture(dec: &mut Decoder) -> VlcResult<Picture> {
    if dec.fmt_in.cat != EsCategory::Video {
        return Err(VlcError::InvalidArg(
            "decoder_new_picture requires video ES".into(),
        ));
    }
    let cbs = dec
        .cbs
        .as_ref()
        .ok_or_else(|| VlcError::InvalidArg("decoder_new_picture requires owner callbacks".into()))?;

    match cbs.video.buffer_new.clone() {
        None => Ok(picture_new_from_format(&dec.fmt_out.video)),
        Some(cb) => cb(dec),
    }
}

/// Queries the hardware decoder device from a video encoder's owner callbacks
/// (`vlc_encoder_GetDecoderDevice`).
pub fn vlc_encoder_get_decoder_device(enc: &mut Encoder) -> Option<DecoderDevice> {
    if enc.fmt_in.cat != EsCategory::Video {
        return None;
    }
    let get_device = enc
        .cbs
        .as_ref()
        .and_then(|cbs| cbs.video.get_device.clone())?;
    get_device(enc)
}

/// Closes and cleans up an encoder instance (`vlc_encoder_Destroy`).
pub fn vlc_encoder_destroy(enc: &mut Encoder) {
    let close_cb = enc.ops.as_ref().and_then(|ops| ops.close.clone());
    if let Some(cb) = close_cb {
        cb(enc);
    }

    enc.fmt_in.clean();
    enc.fmt_out.clean();
    enc.objres.clear();
    enc.destroyed = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn decoder_init_and_clean_reset_state() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let mut src_fmt = EsFormat::init(EsCategory::Video, h264);
        src_fmt.video.width = 1920;
        src_fmt.video.height = 1080;

        let mut stored_fmt_in = EsFormat::default();
        let mut dec = Decoder::new();
        dec.i_extra_picture_buffers = 4;
        dec.b_frame_drop_allowed = true;
        dec.description = Some(VlcMeta::new());

        decoder_init(&mut dec, &mut stored_fmt_in, &src_fmt);

        assert_eq!(dec.i_extra_picture_buffers, 0);
        assert!(!dec.b_frame_drop_allowed);
        assert!(dec.module.is_none());
        assert_eq!(stored_fmt_in.codec, h264);
        assert_eq!(dec.fmt_in.codec, h264);
        assert_eq!(dec.fmt_out.cat, EsCategory::Video);
        assert_eq!(dec.fmt_out.codec, VlcFourcc(0));

        dec.module = Some(ModuleHandle {
            name: "avcodec".into(),
            capability: "video decoder".into(),
            score: 70,
        });
        decoder_clean(&mut dec);

        assert!(dec.module.is_none());
        assert!(dec.description.is_none());
        assert_eq!(dec.fmt_out.cat, EsCategory::Unknown);
    }

    #[test]
    fn decoder_load_module_selects_caps_and_options() {
        let mut dec = Decoder::new();
        let mut fmt_in = EsFormat::default();
        let src_fmt = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        decoder_init(&mut dec, &mut fmt_in, &src_fmt);

        dec.available_modules = vec![
            ModuleDescriptor {
                name: "faad".into(),
                capability: "audio decoder".into(),
                score: 100,
            },
            ModuleDescriptor {
                name: "avcodec".into(),
                capability: "audio decoder".into(),
                score: 70,
            },
            ModuleDescriptor {
                name: "mpeg4audio".into(),
                capability: "audio packetizer".into(),
                score: 50,
            },
        ];
        dec.vars
            .insert("codec".into(), VlcValue::String("avcodec".into()));

        decoder_load_module(&mut dec, false, true).expect("should pick named codec");
        assert_eq!(dec.module.as_ref().unwrap().name, "avcodec");

        dec.module = None;
        decoder_load_module(&mut dec, true, false).expect("should pick audio packetizer");
        assert_eq!(dec.module.as_ref().unwrap().name, "mpeg4audio");

        dec.module = None;
        dec.vars
            .insert("packetizer".into(), VlcValue::String("missing".into()));
        let err = decoder_load_module(&mut dec, true, true).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn decoder_update_video_output_hdtv_fix_and_yuv_padding() {
        let mut dec = Decoder::new();
        let mut fmt_in = EsFormat::default();
        let mut src_fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        src_fmt.video.visible_width = 1920;
        src_fmt.video.visible_height = 1080;
        decoder_init(&mut dec, &mut fmt_in, &src_fmt);

        dec.fmt_out.codec = VlcFourcc::from_bytes(*b"I420");
        dec.fmt_out.video.width = 1919;
        dec.fmt_out.video.height = 1087;
        dec.fmt_out.video.visible_width = 1920;
        dec.fmt_out.video.visible_height = 1088;
        dec.fmt_out.video.sar_num = 136;
        dec.fmt_out.video.sar_den = 135;
        dec.vars.insert("hdtv-fix".into(), VlcValue::Bool(true));

        let updated = Arc::new(AtomicBool::new(false));
        let updated_flag = Arc::clone(&updated);
        dec.cbs = Some(DecoderCallbacks {
            video: DecoderVideoCallbacks {
                format_update: Some(Arc::new(move |d, vctx| {
                    assert!(vctx.is_some());
                    assert_eq!(d.fmt_out.video.visible_height, 1080);
                    updated_flag.store(true, Ordering::SeqCst);
                    Ok(())
                })),
                buffer_new: None,
            },
        });

        let vctx = VideoContext {
            name: "vaapi".into(),
            device_type: 1,
        };
        decoder_update_video_output(&mut dec, Some(&vctx)).expect("update should succeed");

        assert!(updated.load(Ordering::SeqCst));
        assert_eq!(dec.fmt_out.video.chroma, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(dec.fmt_out.video.width, 1920);
        assert_eq!(dec.fmt_out.video.height, 1088);
        assert_eq!(dec.fmt_out.video.visible_width, 1920);
        assert_eq!(dec.fmt_out.video.visible_height, 1080);
        assert_eq!(dec.fmt_out.video.sar_num, 1);
        assert_eq!(dec.fmt_out.video.sar_den, 1);
        assert_eq!(dec.fmt_out.video.space, ColorSpace::Bt709);
        assert!(dec
            .logs
            .iter()
            .any(|l| l.level == LogLevel::Warn && l.message.contains("1088")));
    }

    #[test]
    fn decoder_update_video_output_handles_overflow_and_unknown_chroma() {
        let mut dec = Decoder::new();
        let mut fmt_in = EsFormat::default();
        let src_fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        decoder_init(&mut dec, &mut fmt_in, &src_fmt);
        dec.cbs = Some(DecoderCallbacks::default());

        dec.fmt_out.codec = VlcFourcc::from_bytes(*b"XXXX");
        assert!(matches!(
            decoder_update_video_format(&mut dec),
            Err(VlcError::Unsupported(_))
        ));

        dec.fmt_out.codec = VlcFourcc::from_bytes(*b"I420");
        dec.fmt_out.video.width = u32::MAX;
        dec.fmt_out.video.height = 16;
        assert!(matches!(
            decoder_update_video_format(&mut dec),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(dec.logs.iter().any(|l| l.level == LogLevel::Err));
    }

    #[test]
    fn decoder_new_picture_and_encoder_helpers() {
        let mut dec = Decoder::new();
        let mut fmt_in = EsFormat::default();
        let src_fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"hevc"));
        decoder_init(&mut dec, &mut fmt_in, &src_fmt);

        dec.fmt_out.codec = VlcFourcc::from_bytes(*b"I420");
        dec.fmt_out.video.chroma = dec.fmt_out.codec;
        dec.fmt_out.video.width = 64;
        dec.fmt_out.video.height = 32;
        dec.cbs = Some(DecoderCallbacks::default());

        let pic = decoder_new_picture(&mut dec).expect("default picture allocation");
        assert_eq!(pic.planes.len(), 3);
        assert_eq!(pic.planes[0].len(), 64 * 32);
        assert_eq!(pic.planes[1].len(), 32 * 16);
        assert_eq!(pic.planes[2].len(), 32 * 16);

        let closed = Arc::new(AtomicBool::new(false));
        let closed_flag = Arc::clone(&closed);
        let mut enc = Encoder {
            fmt_in: EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"I420")),
            fmt_out: EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
            cbs: Some(EncoderCallbacks {
                video: EncoderVideoCallbacks {
                    get_device: Some(Arc::new(|_| {
                        Some(DecoderDevice {
                            name: "nvdec".into(),
                            device_type: 2,
                        })
                    })),
                },
            }),
            ops: Some(EncoderOps {
                close: Some(Arc::new(move |_| {
                    closed_flag.store(true, Ordering::SeqCst);
                })),
            }),
            objres: vec!["res0".into()],
            destroyed: false,
        };

        let dev = vlc_encoder_get_decoder_device(&mut enc).expect("device expected");
        assert_eq!(dev.name, "nvdec");

        vlc_encoder_destroy(&mut enc);
        assert!(closed.load(Ordering::SeqCst));
        assert!(enc.destroyed);
        assert!(enc.objres.is_empty());
        assert_eq!(enc.fmt_in.cat, EsCategory::Unknown);
        assert_eq!(enc.fmt_out.cat, EsCategory::Unknown);
    }
}
