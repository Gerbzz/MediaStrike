//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/encoder/video.c`.
//!
//! Upstream source: `modules/stream_out/transcode/encoder/video.c`
//! Copyright (C) 2003-2009 VLC authors and VideoLAN
//!               2018 VideoLabs, VideoLAN and VLC authors
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VLC provenance.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Default transcode video framerate numerator (`ENC_FRAMERATE` in `encoder.h`).
pub const ENC_FRAMERATE: u32 = 25 * 1000;
/// Default transcode video framerate denominator (`ENC_FRAMERATE_BASE` in `encoder.h`).
pub const ENC_FRAMERATE_BASE: u32 = 1000;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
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

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video format descriptor (`video_format_t`).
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
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
    pub transfer: VideoTransferFunc,
    pub primaries: VideoColorPrimaries,
    pub color_range: VideoColorRange,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub video: VideoFormat,
}

/// Key/value encoder configuration chain entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

/// Opaque video context metadata (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoContext {
    pub driver_name: String,
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub data: Vec<u8>,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u8,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            format: VideoFormat::default(),
            date: VLC_TICK_INVALID,
            data: Vec::new(),
            progressive: true,
            top_field_first: true,
            nb_fields: 2,
        }
    }
}

/// Threading settings for video transcode encoder (`threads` struct in `transcode_encoder_config_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TranscodeVideoThreadConfig {
    pub count: u32,
    pub pool_size: u32,
}

/// Video-specific transcode encoder settings (`video` member of `transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TranscodeVideoConfig {
    pub bitrate: u32,
    pub scale: f32,
    pub width: u32,
    pub max_width: u32,
    pub height: u32,
    pub max_height: u32,
    pub hurry_up: bool,
    pub fps: VlcRational,
    pub threads: TranscodeVideoThreadConfig,
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TranscodeEncoderConfig {
    pub codec: VlcFourcc,
    pub name: Option<String>,
    pub lang: Option<String>,
    pub config_chain: Vec<ConfigChainEntry>,
    pub video: TranscodeVideoConfig,
}

/// Operations implemented by a loaded VLC `"video encoder"` module (`struct vlc_encoder_operations`).
pub trait VideoEncoderOps: Send {
    /// Encode a single video frame, or flush buffered output when `pic` is `None`.
    fn encode_video(&mut self, encoder: &mut Encoder, pic: Option<&Picture>) -> Vec<VlcFrame>;

    /// Optional module teardown callback (`ops->close`).
    fn close(&mut self, _encoder: &mut Encoder) {}
}

/// Module factory callback mirroring `module_need(p_encoder, "video encoder", psz_name, true)`.
pub type VideoEncoderModuleLoader =
    Arc<dyn Fn(&mut Encoder, Option<&str>, bool) -> VlcResult<(String, Box<dyn VideoEncoderOps>)> + Send + Sync>;

/// Core VLC encoder state (`encoder_t`).
#[derive(Clone, Default)]
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub threads: u32,
    pub cfg: Vec<ConfigChainEntry>,
    pub vctx_in: Option<VideoContext>,
    pub module_name: Option<String>,
    pub debug_logs: Vec<String>,
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            fmt_in: EsFormat {
                cat: EsCategory::Video,
                ..EsFormat::default()
            },
            fmt_out: EsFormat {
                cat: EsCategory::Video,
                ..EsFormat::default()
            },
            ..Self::default()
        }
    }

    fn log_dbg(&mut self, msg: String) {
        self.debug_logs.push(msg);
    }
}

/// Thread-safe FIFO queue of pictures (`picture_fifo_t`).
#[derive(Debug, Default)]
pub struct PictureFifo {
    inner: Mutex<VecDeque<Picture>>,
}

impl PictureFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, pic: Picture) {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.push_back(pic);
    }

    pub fn pop(&self) -> Option<Picture> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.pop_front()
    }

    pub fn len(&self) -> usize {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Counting semaphore mirroring `vlc_sem_t`.
#[derive(Debug)]
struct CountingSemaphore {
    count: Mutex<u32>,
    cvar: Condvar,
}

impl CountingSemaphore {
    fn new(initial: u32) -> Self {
        Self {
            count: Mutex::new(initial),
            cvar: Condvar::new(),
        }
    }

    fn reset(&self, value: u32) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = value;
        if value > 0 {
            self.cvar.notify_all();
        }
    }

    fn wait(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *guard == 0 {
            guard = self.cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        *guard -= 1;
    }

    fn post(&self) {
        let mut guard = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *guard = guard.saturating_add(1);
        self.cvar.notify_one();
    }
}

struct OutQueueState {
    abort: bool,
    buffers: VecDeque<VlcFrame>,
}

struct EncoderRuntime {
    encoder: Encoder,
    ops: Option<Box<dyn VideoEncoderOps>>,
}

struct TranscodeEncoderShared {
    runtime: Mutex<EncoderRuntime>,
    lock_out: Mutex<OutQueueState>,
    cond: Condvar,
    pics: PictureFifo,
    picture_pool_has_room: CountingSemaphore,
}

/// Video transcode encoder wrapper (`transcode_encoder_t`).
pub struct TranscodeEncoder {
    shared: Arc<TranscodeEncoderShared>,
    thread: Option<JoinHandle<()>>,
    threaded: bool,
    module_loader: Option<VideoEncoderModuleLoader>,
}

impl Default for TranscodeEncoder {
    fn default() -> Self {
        Self::new(Encoder::new())
    }
}

impl Drop for TranscodeEncoder {
    fn drop(&mut self) {
        transcode_encoder_video_stop(self);
    }
}

impl TranscodeEncoder {
    /// Creates a new `TranscodeEncoder` wrapping an initialized `Encoder`.
    pub fn new(encoder: Encoder) -> Self {
        Self {
            shared: Arc::new(TranscodeEncoderShared {
                runtime: Mutex::new(EncoderRuntime { encoder, ops: None }),
                lock_out: Mutex::new(OutQueueState {
                    abort: false,
                    buffers: VecDeque::new(),
                }),
                cond: Condvar::new(),
                pics: PictureFifo::new(),
                picture_pool_has_room: CountingSemaphore::new(0),
            }),
            thread: None,
            threaded: false,
            module_loader: None,
        }
    }

    /// Registers the `"video encoder"` module loader used by `transcode_encoder_video_open`.
    pub fn set_module_loader(&mut self, loader: VideoEncoderModuleLoader) {
        self.module_loader = Some(loader);
    }

    /// Installs pre-opened encoder operations directly (useful when a module is already bound).
    pub fn set_ops(&self, module_name: impl Into<String>, ops: Box<dyn VideoEncoderOps>) {
        let mut rt = self.shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
        rt.encoder.module_name = Some(module_name.into());
        rt.ops = Some(ops);
    }

    /// Executes a closure with read-only access to the underlying `Encoder`.
    pub fn with_encoder<R>(&self, f: impl FnOnce(&Encoder) -> R) -> R {
        let rt = self.shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
        f(&rt.encoder)
    }

    /// Executes a closure with mutable access to the underlying `Encoder`.
    pub fn with_encoder_mut<R>(&self, f: impl FnOnce(&mut Encoder) -> R) -> R {
        let mut rt = self.shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut rt.encoder)
    }

    /// Returns whether the background encoder thread is active.
    pub fn is_threaded(&self) -> bool {
        self.threaded
    }

    /// Pops all asynchronously produced output buffers (`transcode_encoder_get_output_async`).
    pub fn take_output_async(&self) -> Vec<VlcFrame> {
        let mut out = self.shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());
        out.buffers.drain(..).collect()
    }
}

/// Computes `gcd(a, b)` via Euclid's algorithm.
const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Exact fraction reduction matching VLC's `vlc_ureduce`.
///
/// Reduces `num / den` by GCD and, if `max > 0` and either term exceeds `max`,
/// computes the closest continued-fraction convergent bounded by `max`.
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32, bool) {
    vlc_ureduce_u128(num as u128, den as u128, max as u128)
}

fn vlc_ureduce_u128(mut num: u128, mut den: u128, mut max: u128) -> (u32, u32, bool) {
    if num == 0 && den == 0 {
        return (0, 1, false);
    }
    if den == 0 {
        return (1, 0, false);
    }
    if num == 0 {
        return (0, 1, true);
    }

    let g = gcd_u128(num, den);
    num /= g;
    den /= g;

    if max == 0 {
        max = u32::MAX as u128;
    }

    if num <= max && den <= max {
        return (num as u32, den as u32, true);
    }

    // Continued fraction approximation bounded by `max`.
    let mut p0: u128 = 0;
    let mut q0: u128 = 1;
    let mut p1: u128 = 1;
    let mut q1: u128 = 0;
    let mut a_num = num;
    let mut a_den = den;

    loop {
        let a = a_num / a_den;
        let next_p = a.saturating_mul(p1).saturating_add(p0);
        let next_q = a.saturating_mul(q1).saturating_add(q0);
        if next_p > max || next_q > max {
            // Try semi-convergent step k such that p0 + k * p1 <= max and q0 + k * q1 <= max.
            let mut k = u128::MAX;
            if p1 > 0 && max >= p0 {
                k = k.min((max - p0) / p1);
            } else if p1 > 0 {
                k = 0;
            }
            if q1 > 0 && max >= q0 {
                k = k.min((max - q0) / q1);
            } else if q1 > 0 {
                k = 0;
            }
            let cand_p = p0 + k * p1;
            let cand_q = q0 + k * q1;
            if cand_q > 0 && cand_p <= max && cand_q <= max && k > 0 {
                // Compare cand vs (p1, q1) error to exact ratio.
                let err_cand = (num * cand_q).abs_diff(cand_p * den);
                let err_prev = (num * q1).abs_diff(p1 * den);
                if err_cand.saturating_mul(q1) <= err_prev.saturating_mul(cand_q) {
                    return (cand_p as u32, cand_q as u32, false);
                }
            }
            return (p1 as u32, q1 as u32, false);
        }

        p0 = p1;
        q0 = q1;
        p1 = next_p;
        q1 = next_q;

        let rem = a_num % a_den;
        if rem == 0 {
            return (p1 as u32, q1 as u32, true);
        }
        a_num = a_den;
        a_den = rem;
    }
}

/// Canonicalizes common video FourCC aliases (`vlc_fourcc_GetCodec(VIDEO_ES, ...)`).
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    if cat != EsCategory::Video {
        return fourcc;
    }
    let bytes = fourcc.to_bytes();
    match &bytes {
        b"avc1" | b"AVC1" | b"h264" | b"H264" | b"x264" | b"X264" => {
            VlcFourcc::from_bytes(*b"h264")
        }
        b"hevc" | b"HEVC" | b"hvc1" | b"hev1" | b"h265" | b"H265" => {
            VlcFourcc::from_bytes(*b"hevc")
        }
        b"av01" | b"AV01" => VlcFourcc::from_bytes(*b"av01"),
        b"VP80" | b"vp80" => VlcFourcc::from_bytes(*b"VP80"),
        b"VP90" | b"vp90" => VlcFourcc::from_bytes(*b"VP90"),
        b"mp4v" | b"MP4V" | b"DIVX" | b"divx" | b"XVID" | b"xvid" => {
            VlcFourcc::from_bytes(*b"mp4v")
        }
        b"mpgv" | b"MPGV" | b"mpg2" | b"MPG2" => VlcFourcc::from_bytes(*b"mpgv"),
        b"MJPG" | b"mjpg" | b"JPEG" | b"jpeg" => VlcFourcc::from_bytes(*b"MJPG"),
        _ => fourcc,
    }
}

/// Applies frame rate conversion from `src` or VLC defaults onto `dst`
/// (`transcode_video_framerate_apply`).
pub fn transcode_video_framerate_apply(src: &VideoFormat, dst: &mut VideoFormat) {
    if dst.frame_rate == 0 || dst.frame_rate_base == 0 {
        dst.frame_rate = src.frame_rate;
        dst.frame_rate_base = src.frame_rate_base;

        if dst.frame_rate == 0 || dst.frame_rate_base == 0 {
            dst.frame_rate = ENC_FRAMERATE;
            dst.frame_rate_base = ENC_FRAMERATE_BASE;
        }
    }

    let (num, den, _) = vlc_ureduce(dst.frame_rate as u64, dst.frame_rate_base as u64, 0);
    dst.frame_rate = num;
    dst.frame_rate_base = den;
}

/// Computes scaled output dimensions aligned to even visible size and 16px width / 2px height
/// (`transcode_video_scale_apply`).
fn transcode_video_scale_apply(
    logs: Option<&mut Vec<String>>,
    src: &VideoFormat,
    scale: f32,
    max_width: u32,
    max_height: u32,
    dst: &mut VideoFormat,
) {
    let src_width = src.visible_width;
    let src_height = src.visible_height;

    let mut logs = logs;
    let frame_aspect =
        (src.sar_num as f64 * src_width as f64) / (src.sar_den as f64 * src_height as f64);
    if let Some(ref mut l) = logs {
        l.push(format!("decoder aspect is {frame_aspect}:1"));
    }

    let mut pixel_aspect = src.sar_num as f32 / src.sar_den as f32;
    if let Some(ref mut l) = logs {
        l.push(format!("source pixel aspect is {pixel_aspect}:1"));
    }

    let new_height = (src_height as f32 * scale).max(16.0) as u32;

    let mut scale_width = scale;
    let mut scale_height = new_height as f32 / src_height as f32;

    if max_width != 0 && scale_width > (max_width as f32 / src_width as f32) {
        scale_width = max_width as f32 / src_width as f32;
    }

    if max_height != 0 && scale_height > (max_height as f32 / src_height as f32) {
        scale_height = max_height as f32 / src_height as f32;
    }

    pixel_aspect = pixel_aspect * scale_height / scale_width;
    if let Some(ref mut l) = logs {
        l.push(format!("scaled pixel aspect is {pixel_aspect}:1"));
    }

    let mut dst_visible_width = (scale_width * src_width as f32).round().max(0.0) as u32;
    let mut dst_visible_height = (scale_height * src_height as f32).round().max(0.0) as u32;
    if (dst_visible_width & 1) != 0 {
        dst_visible_width -= 1;
    }
    if (dst_visible_height & 1) != 0 {
        dst_visible_height -= 1;
    }
    let dst_width = (dst_visible_width + 0x0F) & !0x0F;
    let dst_height = (dst_visible_height + 0x01) & !0x01;

    dst.width = dst_width;
    dst.visible_width = dst_visible_width;
    dst.height = dst_height;
    dst.visible_height = dst_visible_height;

    if let Some(ref mut l) = logs {
        l.push(format!(
            "source {src_width}x{src_height}, destination {dst_visible_width}x{dst_visible_height}"
        ));
    }
}

/// Computes and reduces output sample aspect ratio (`transcode_video_sar_apply`).
pub fn transcode_video_sar_apply(src: &VideoFormat, dst: &mut VideoFormat) {
    if dst.sar_num == 0 || dst.sar_den == 0 {
        let num = (src.sar_num as u128)
            * ((dst.x_offset + dst.visible_width) as u128)
            * ((src.x_offset + src.visible_height) as u128);
        let den = (src.sar_den as u128)
            * ((dst.y_offset + dst.visible_height) as u128)
            * ((src.y_offset + src.visible_width) as u128);
        let (sar_num, sar_den, _) = vlc_ureduce_u128(num, den, 0);
        dst.sar_num = sar_num;
        dst.sar_den = sar_den;
    } else {
        let (sar_num, sar_den, _) = vlc_ureduce(dst.sar_num as u64, dst.sar_den as u64, 0);
        dst.sar_num = sar_num;
        dst.sar_den = sar_den;
    }
}

/// Applies explicit width/height/scale/max constraints from `cfg` onto `dst`
/// (`transcode_video_size_config_apply`).
fn transcode_video_size_config_apply(
    logs: Option<&mut Vec<String>>,
    src_ref: &VideoFormat,
    cfg: &TranscodeEncoderConfig,
    dst: &mut VideoFormat,
) {
    if cfg.video.scale == 0.0
        && (cfg.video.width & !1) != 0
        && (cfg.video.height & !1) != 0
    {
        dst.width = cfg.video.width & !1;
        dst.visible_width = dst.width;
        dst.height = cfg.video.height & !1;
        dst.visible_height = dst.height;
    } else if cfg.video.scale != 0.0 {
        transcode_video_scale_apply(
            logs,
            src_ref,
            cfg.video.scale,
            cfg.video.max_width,
            cfg.video.max_height,
            dst,
        );
    } else if cfg.video.height != 0 || cfg.video.width != 0 {
        if cfg.video.height == 0 {
            transcode_video_scale_apply(
                logs,
                src_ref,
                cfg.video.width as f32 / src_ref.visible_width as f32,
                cfg.video.max_width,
                cfg.video.max_height,
                dst,
            );
        } else if cfg.video.width == 0 {
            transcode_video_scale_apply(
                logs,
                src_ref,
                cfg.video.height as f32 / src_ref.visible_height as f32,
                cfg.video.max_width,
                cfg.video.max_height,
                dst,
            );
        } else {
            dst.visible_width = cfg.video.width;
            dst.visible_height = cfg.video.height;

            if cfg.video.max_width != 0 && dst.visible_width > cfg.video.max_width {
                dst.visible_width = cfg.video.max_width;
            }
            if cfg.video.max_height != 0 && dst.visible_height > cfg.video.max_height {
                dst.visible_height = cfg.video.max_height;
            }

            dst.width = (dst.visible_width + 1) & !1;
            dst.height = (dst.visible_height + 1) & !1;
        }
    } else {
        dst.width = src_ref.width;
        dst.visible_width = src_ref.visible_width;
        dst.height = src_ref.height;
        dst.visible_height = src_ref.visible_height;
    }
}

/// Applies configured FPS, normal orientation, and target size/scale onto `encoder.fmt_in.video`
/// (`transcode_encoder_video_set_src`).
pub fn transcode_encoder_video_set_src(
    encoder: &mut Encoder,
    src: &VideoFormat,
    cfg: &TranscodeEncoderConfig,
) {
    if cfg.video.fps.num != 0 {
        encoder.fmt_in.video.frame_rate = cfg.video.fps.num;
        encoder.fmt_in.video.frame_rate_base = cfg.video.fps.den.max(1);
    }
    encoder.fmt_in.video.orientation = VideoOrientation::Normal;

    let mut dst = encoder.fmt_in.video.clone();
    transcode_video_size_config_apply(Some(&mut encoder.debug_logs), src, cfg, &mut dst);
    encoder.fmt_in.video = dst;
}

/// Configures source and destination video formats, framerate, SAR, colorspace, and language
/// on `enc` (`transcode_encoder_video_configure`).
pub fn transcode_encoder_video_configure(
    dec_out: &VideoFormat,
    cfg: &TranscodeEncoderConfig,
    src: &VideoFormat,
    vctx_in: Option<VideoContext>,
    enc: &mut TranscodeEncoder,
) {
    let shared = Arc::clone(&enc.shared);
    let mut rt = shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
    let encoder = &mut rt.encoder;

    encoder.fmt_out.codec = cfg.codec;
    encoder.fmt_out.bitrate = cfg.video.bitrate;
    encoder.fmt_out.video.sar_num = 0;
    encoder.fmt_out.video.sar_den = 0;

    transcode_encoder_video_set_src(encoder, src, cfg);

    if encoder.fmt_in.video.frame_rate != 0 && encoder.fmt_in.video.frame_rate_base != 0 {
        encoder.fmt_out.video.frame_rate = encoder.fmt_in.video.frame_rate;
        encoder.fmt_out.video.frame_rate_base = encoder.fmt_in.video.frame_rate_base;
    }

    encoder.fmt_out.video.orientation = encoder.fmt_in.video.orientation;
    encoder.fmt_in.video.chroma = encoder.fmt_in.codec;

    transcode_video_framerate_apply(src, &mut encoder.fmt_in.video);
    encoder.fmt_out.video.frame_rate = encoder.fmt_in.video.frame_rate;
    encoder.fmt_out.video.frame_rate_base = encoder.fmt_in.video.frame_rate_base;
    encoder.log_dbg(format!(
        "source fps {}/{}, destination {}/{}",
        dec_out.frame_rate,
        dec_out.frame_rate_base,
        encoder.fmt_in.video.frame_rate,
        encoder.fmt_in.video.frame_rate_base,
    ));

    encoder.fmt_out.video.width = encoder.fmt_in.video.width;
    encoder.fmt_out.video.visible_width = encoder.fmt_in.video.visible_width;
    encoder.fmt_out.video.height = encoder.fmt_in.video.height;
    encoder.fmt_out.video.visible_height = encoder.fmt_in.video.visible_height;

    transcode_video_sar_apply(src, &mut encoder.fmt_in.video);
    encoder.fmt_out.video.sar_num = encoder.fmt_in.video.sar_num;
    encoder.fmt_out.video.sar_den = encoder.fmt_in.video.sar_den;
    encoder.log_dbg(format!(
        "encoder aspect is {}:{}",
        encoder.fmt_out.video.sar_num.saturating_mul(encoder.fmt_out.video.width),
        encoder.fmt_out.video.sar_den.saturating_mul(encoder.fmt_out.video.height),
    ));

    encoder.vctx_in = vctx_in;

    encoder.fmt_out.video.space = src.space;
    encoder.fmt_out.video.transfer = src.transfer;
    encoder.fmt_out.video.primaries = src.primaries;
    encoder.fmt_out.video.color_range = src.color_range;

    if let Some(ref lang) = cfg.lang {
        encoder.fmt_in.language = Some(lang.clone());
        encoder.fmt_out.language = Some(lang.clone());
    }

    let src_chroma = dec_out.chroma;
    let dst_chroma = encoder.fmt_in.video.chroma;
    encoder.log_dbg(format!(
        "source chroma: {src_chroma}, destination {dst_chroma}"
    ));
}

fn encode_runtime_frame(shared: &TranscodeEncoderShared, pic: Option<&Picture>) -> Vec<VlcFrame> {
    let mut rt = shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
    let EncoderRuntime { encoder, ops } = &mut *rt;
    match ops {
        Some(backend) => backend.encode_video(encoder, pic),
        None => Vec::new(),
    }
}

fn encoder_thread_loop(shared: Arc<TranscodeEncoderShared>) {
    let mut out = shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());

    loop {
        let mut pic = None;
        while !out.abort {
            pic = shared.pics.pop();
            if pic.is_some() {
                break;
            }
            out = shared.cond.wait(out).unwrap_or_else(|e| e.into_inner());
        }
        shared.picture_pool_has_room.post();

        if let Some(ref p) = pic {
            drop(out);
            let blocks = encode_runtime_frame(&shared, Some(p));
            out = shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());
            out.buffers.extend(blocks);
        }

        if out.abort {
            break;
        }
    }

    // Encode remaining buffered pictures on closing.
    while let Some(p) = shared.pics.pop() {
        shared.picture_pool_has_room.post();
        let blocks = encode_runtime_frame(&shared, Some(&p));
        out.buffers.extend(blocks);
    }

    // Flush encoder until it produces no more output.
    loop {
        let blocks = encode_runtime_frame(&shared, None);
        if blocks.is_empty() {
            break;
        }
        out.buffers.extend(blocks);
    }
}

/// Drains and flushes the video encoder, joining the worker thread if threaded
/// (`transcode_encoder_video_drain`).
pub fn transcode_encoder_video_drain(
    enc: &mut TranscodeEncoder,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    if !enc.threaded {
        loop {
            let blocks = encode_runtime_frame(&enc.shared, None);
            if blocks.is_empty() {
                break;
            }
            out.extend(blocks);
        }
    } else {
        transcode_encoder_video_stop(enc);
        out.extend(enc.take_output_async());
    }
    Ok(())
}

/// Signals abort and joins the worker thread if threaded (`transcode_encoder_video_stop`).
pub fn transcode_encoder_video_stop(enc: &mut TranscodeEncoder) {
    if enc.threaded {
        {
            let mut out = enc.shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());
            if !out.abort {
                out.abort = true;
                enc.shared.cond.notify_one();
            }
        }
        if let Some(handle) = enc.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Opens the `"video encoder"` module and optionally launches the asynchronous encoder thread
/// (`transcode_encoder_video_open`).
pub fn transcode_encoder_video_open(
    enc: &mut TranscodeEncoder,
    cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    {
        let mut rt = enc.shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
        rt.encoder.threads = cfg.video.threads.count;
        rt.encoder.cfg = cfg.config_chain.clone();

        if let Some(ref loader) = enc.module_loader {
            rt.ops = None;
            rt.encoder.module_name = None;
            let (mod_name, backend) =
                loader(&mut rt.encoder, cfg.name.as_deref(), true).map_err(|e| {
                    VlcError::Generic(format!("cannot open video encoder module: {e}"))
                })?;
            rt.encoder.module_name = Some(mod_name);
            rt.ops = Some(backend);
        } else if rt.ops.is_none() {
            return Err(VlcError::NotFound("video encoder module".to_string()));
        }

        rt.encoder.fmt_in.video.chroma = rt.encoder.fmt_in.codec;
        rt.encoder.fmt_out.codec =
            vlc_fourcc_get_codec(EsCategory::Video, rt.encoder.fmt_out.codec);
    }

    enc.shared
        .picture_pool_has_room
        .reset(cfg.video.threads.pool_size);
    {
        let mut out = enc.shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());
        out.buffers.clear();
        out.abort = false;
    }

    if cfg.video.threads.count > 0 {
        let shared_clone = Arc::clone(&enc.shared);
        match thread::Builder::new()
            .name("vlc-encoder".to_string())
            .spawn(move || encoder_thread_loop(shared_clone))
        {
            Ok(handle) => {
                enc.thread = Some(handle);
                enc.threaded = true;
            }
            Err(err) => {
                let mut rt = enc.shared.runtime.lock().unwrap_or_else(|e| e.into_inner());
                let EncoderRuntime { encoder, ops } = &mut *rt;
                if let Some(mut backend) = ops.take() {
                    backend.close(encoder);
                }
                encoder.module_name = None;
                return Err(VlcError::Generic(format!(
                    "failed to spawn encoder thread: {err}"
                )));
            }
        }
    }

    Ok(())
}

/// Encodes a video picture either synchronously or via the threaded worker queue
/// (`transcode_encoder_video_encode`).
pub fn transcode_encoder_video_encode(enc: &mut TranscodeEncoder, pic: Picture) -> Vec<VlcFrame> {
    if !enc.threaded {
        return encode_runtime_frame(&enc.shared, Some(&pic));
    }

    enc.shared.picture_pool_has_room.wait();
    {
        let _out = enc.shared.lock_out.lock().unwrap_or_else(|e| e.into_inner());
        enc.shared.pics.push(pic);
        enc.shared.cond.notify_one();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVideoEncoder {
        buffered: VecDeque<VlcFrame>,
        closed: Arc<Mutex<bool>>,
    }

    impl MockVideoEncoder {
        fn new() -> Self {
            Self {
                buffered: VecDeque::new(),
                closed: Arc::new(Mutex::new(false)),
            }
        }
    }

    impl VideoEncoderOps for MockVideoEncoder {
        fn encode_video(&mut self, _encoder: &mut Encoder, pic: Option<&Picture>) -> Vec<VlcFrame> {
            match pic {
                Some(p) => {
                    let mut frame = VlcFrame::new(p.data.clone());
                    frame.pts = p.date;
                    // Buffer one frame to exercise drain/flush behavior.
                    if let Some(prev) = self.buffered.pop_front() {
                        self.buffered.push_back(frame);
                        vec![prev]
                    } else {
                        self.buffered.push_back(frame);
                        Vec::new()
                    }
                }
                None => self.buffered.pop_front().into_iter().collect(),
            }
        }

        fn close(&mut self, _encoder: &mut Encoder) {
            *self.closed.lock().unwrap_or_else(|e| e.into_inner()) = true;
        }
    }

    #[test]
    fn framerate_and_sar_apply_match_vlc_rules() {
        let mut src = VideoFormat {
            visible_width: 1920,
            visible_height: 1080,
            width: 1920,
            height: 1080,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 60000,
            frame_rate_base: 1001,
            ..VideoFormat::default()
        };
        let mut dst = VideoFormat::default();

        transcode_video_framerate_apply(&src, &mut dst);
        assert_eq!((dst.frame_rate, dst.frame_rate_base), (60000, 1001));

        // Missing framerate in both src and dst falls back to 25000/1000 -> reduced 25/1.
        src.frame_rate = 0;
        dst.frame_rate = 0;
        transcode_video_framerate_apply(&src, &mut dst);
        assert_eq!((dst.frame_rate, dst.frame_rate_base), (25, 1));

        // SAR calculation for 1:1 source scaled to 960x540 -> 1:1.
        dst.visible_width = 960;
        dst.visible_height = 540;
        dst.sar_num = 0;
        dst.sar_den = 0;
        transcode_video_sar_apply(&src, &mut dst);
        assert_eq!((dst.sar_num, dst.sar_den), (1, 1));
    }

    #[test]
    fn configure_scales_and_propagates_colorspace_and_lang() {
        let src = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1280,
            height: 720,
            visible_width: 1280,
            visible_height: 720,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 30,
            frame_rate_base: 1,
            space: VideoColorSpace::Bt709,
            transfer: VideoTransferFunc::Bt709,
            primaries: VideoColorPrimaries::Bt709,
            color_range: VideoColorRange::Limited,
            ..VideoFormat::default()
        };
        let mut enc_inner = Encoder::new();
        enc_inner.fmt_in.codec = VlcFourcc::from_bytes(*b"I420");
        let mut enc = TranscodeEncoder::new(enc_inner);

        let cfg = TranscodeEncoderConfig {
            codec: VlcFourcc::from_bytes(*b"h264"),
            lang: Some("eng".to_string()),
            video: TranscodeVideoConfig {
                bitrate: 2_500_000,
                scale: 0.5,
                fps: VlcRational::new(24, 1),
                ..TranscodeVideoConfig::default()
            },
            ..TranscodeEncoderConfig::default()
        };

        transcode_encoder_video_configure(&src, &cfg, &src, None, &mut enc);

        enc.with_encoder(|e| {
            assert_eq!(e.fmt_out.video.visible_width, 640);
            assert_eq!(e.fmt_out.video.visible_height, 360);
            assert_eq!(e.fmt_out.video.width, 640); // aligned to 16
            assert_eq!(e.fmt_out.video.height, 360);
            assert_eq!(e.fmt_out.video.frame_rate, 24);
            assert_eq!(e.fmt_out.video.frame_rate_base, 1);
            assert_eq!(e.fmt_out.video.space, VideoColorSpace::Bt709);
            assert_eq!(e.fmt_out.video.color_range, VideoColorRange::Limited);
            assert_eq!(e.fmt_in.language.as_deref(), Some("eng"));
            assert_eq!(e.fmt_out.language.as_deref(), Some("eng"));
        });
    }

    #[test]
    fn sync_encode_and_drain_flushes_all_frames() {
        let mut enc_inner = Encoder::new();
        enc_inner.fmt_in.codec = VlcFourcc::from_bytes(*b"I420");
        enc_inner.fmt_out.codec = VlcFourcc::from_bytes(*b"H264");
        let mut enc = TranscodeEncoder::new(enc_inner);
        enc.set_module_loader(Arc::new(|_e, _name, _strict| {
            Ok(("mock_h264".to_string(), Box::new(MockVideoEncoder::new())))
        }));

        let cfg = TranscodeEncoderConfig::default();
        transcode_encoder_video_open(&mut enc, &cfg).expect("open sync encoder");
        assert!(!enc.is_threaded());
        enc.with_encoder(|e| {
            assert_eq!(e.fmt_out.codec, VlcFourcc::from_bytes(*b"h264"));
        });

        let mut out = Vec::new();
        for i in 1..=3_i64 {
            let pic = Picture {
                date: vlc_tick_from_ms(i * 40),
                data: vec![i as u8],
                ..Picture::default()
            };
            out.extend(transcode_encoder_video_encode(&mut enc, pic));
        }
        transcode_encoder_video_drain(&mut enc, &mut out).expect("drain");

        assert_eq!(out.len(), 3);
        assert_eq!(out[0].data, vec![1]);
        assert_eq!(out[1].data, vec![2]);
        assert_eq!(out[2].data, vec![3]);
    }

    #[test]
    fn threaded_encode_and_drain_joins_cleanly() {
        let mut enc_inner = Encoder::new();
        enc_inner.fmt_in.codec = VlcFourcc::from_bytes(*b"I420");
        enc_inner.fmt_out.codec = VlcFourcc::from_bytes(*b"avc1");
        let mut enc = TranscodeEncoder::new(enc_inner);
        enc.set_module_loader(Arc::new(|_e, _name, _strict| {
            Ok(("mock_threaded".to_string(), Box::new(MockVideoEncoder::new())))
        }));

        let mut cfg = TranscodeEncoderConfig::default();
        cfg.video.threads = TranscodeVideoThreadConfig {
            count: 2,
            pool_size: 4,
        };

        transcode_encoder_video_open(&mut enc, &cfg).expect("open threaded encoder");
        assert!(enc.is_threaded());

        for i in 1..=4_i64 {
            let pic = Picture {
                date: vlc_tick_from_ms(i * 33),
                data: vec![i as u8; 4],
                ..Picture::default()
            };
            let immediate = transcode_encoder_video_encode(&mut enc, pic);
            assert!(immediate.is_empty());
        }

        let mut out = Vec::new();
        transcode_encoder_video_drain(&mut enc, &mut out).expect("drain threaded");
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].data, vec![1; 4]);
        assert_eq!(out[3].data, vec![4; 4]);
    }
}
