//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/encoder/encoder.h`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/transcode/encoder/encoder.h`
//! - Copyright (C) 2018 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later when combined with GPL VLC components.
//!
//! This module defines the transcoding encoder configuration, encoder handle,
//! format negotiation contracts, and video/audio configuration routines in
//! 100% safe pure Rust.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Default encoder framerate numerator (`ENC_FRAMERATE = 25 * 1000`).
pub const ENC_FRAMERATE: u32 = 25 * 1000;

/// Default encoder framerate denominator (`ENC_FRAMERATE_BASE = 1000`).
pub const ENC_FRAMERATE_BASE: u32 = 1000;

/// Returns the first non-zero value among `(a, b, c)`, matching VLC's `FIRSTVALID(a, b, c)`.
#[inline]
pub const fn first_valid_u32(a: u32, b: u32, c: u32) -> u32 {
    if a != 0 {
        a
    } else if b != 0 {
        b
    } else {
        c
    }
}

/// Returns the first `Some` value between `a` and `b`, falling back to `c`,
/// mirroring VLC's `FIRSTVALID(a, b, c)` for optional values.
#[inline]
pub fn first_valid<T>(a: Option<T>, b: Option<T>, c: T) -> T {
    match a {
        Some(v) => v,
        None => match b {
            Some(v) => v,
            None => c,
        },
    }
}

/// Configuration chain entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

/// Linked/ordered option chain (`config_chain_t`).
pub type ConfigChain = Vec<ConfigChainEntry>;

/// Video thread pool configuration nested inside `transcode_encoder_config_t::video.threads`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TranscodeVideoThreadConfig {
    pub count: u32,
    pub pool_size: u32,
}

/// Video-specific transcode encoder settings (`transcode_encoder_config_t::video`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TranscodeVideoEncoderConfig {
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

impl Default for TranscodeVideoEncoderConfig {
    fn default() -> Self {
        Self {
            bitrate: 0,
            scale: 0.0,
            width: 0,
            max_width: 0,
            height: 0,
            max_height: 0,
            hurry_up: false,
            fps: VlcRational::new(0, 0),
            threads: TranscodeVideoThreadConfig::default(),
        }
    }
}

/// Audio-specific transcode encoder settings (`transcode_encoder_config_t::audio`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TranscodeAudioEncoderConfig {
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u32,
}

/// Subtitle/SPU-specific transcode encoder settings (`transcode_encoder_config_t::spu`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TranscodeSpuEncoderConfig {
    /// Render width.
    pub width: u32,
    /// Render height.
    pub height: u32,
}

/// Safe Rust representation of the anonymous media union inside `transcode_encoder_config_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum TranscodeEncoderMediaConfig {
    None,
    Video(TranscodeVideoEncoderConfig),
    Audio(TranscodeAudioEncoderConfig),
    Spu(TranscodeSpuEncoderConfig),
}

impl Default for TranscodeEncoderMediaConfig {
    fn default() -> Self {
        Self::None
    }
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TranscodeEncoderConfig {
    /// Target codec fourcc (`VlcFourcc(0)` if not transcoding).
    pub codec: VlcFourcc,
    /// Explicit encoder module name (`psz_name`).
    pub name: Option<String>,
    /// Target elementary stream language (`psz_lang`).
    pub lang: Option<String>,
    /// Module option chain (`p_config_chain`).
    pub config_chain: ConfigChain,
    /// Category-specific settings (video / audio / spu).
    pub media: TranscodeEncoderMediaConfig,
}

impl TranscodeEncoderConfig {
    /// Creates a zeroed/default configuration (`transcode_encoder_config_init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a reference to the video configuration if this config targets video.
    pub fn video(&self) -> Option<&TranscodeVideoEncoderConfig> {
        match &self.media {
            TranscodeEncoderMediaConfig::Video(v) => Some(v),
            _ => None,
        }
    }

    /// Returns a reference to the audio configuration if this config targets audio.
    pub fn audio(&self) -> Option<&TranscodeAudioEncoderConfig> {
        match &self.media {
            TranscodeEncoderMediaConfig::Audio(a) => Some(a),
            _ => None,
        }
    }

    /// Returns a reference to the SPU configuration if this config targets SPU.
    pub fn spu(&self) -> Option<&TranscodeSpuEncoderConfig> {
        match &self.media {
            TranscodeEncoderMediaConfig::Spu(s) => Some(s),
            _ => None,
        }
    }
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Flipped,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undefined,
    Bt601,
    Bt709,
    Bt2020,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undefined,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Hlg,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undefined,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undefined,
    Limited,
    Full,
}

/// Video elementary stream format (`video_format_t`).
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

/// Standard VLC audio channel mask constants matching `pi_channels_maps` in `audio.c`.
const AOUT_CHAN_CENTER: u16 = 0x1;
const AOUT_CHAN_LEFT: u16 = 0x2;
const AOUT_CHAN_RIGHT: u16 = 0x4;
const AOUT_CHAN_REARCENTER: u16 = 0x10;
const AOUT_CHAN_REARLEFT: u16 = 0x20;
const AOUT_CHAN_REARRIGHT: u16 = 0x40;
const AOUT_CHAN_MIDDLELEFT: u16 = 0x100;
const AOUT_CHAN_MIDDLERIGHT: u16 = 0x200;
const AOUT_CHAN_LFE: u16 = 0x1000;

const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
const AOUT_CHANS_STEREO: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
const AOUT_CHANS_2_1: u16 = AOUT_CHANS_STEREO | AOUT_CHAN_LFE;
const AOUT_CHANS_4_0: u16 = AOUT_CHANS_STEREO | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
const AOUT_CHANS_7_0: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
const AOUT_CHANS_8_1: u16 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

const PI_CHANNELS_MAPS: [u16; 10] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_STEREO,
    AOUT_CHANS_2_1,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

/// Audio elementary stream format (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub channels: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
}

impl AudioFormat {
    /// Derives `channels`, `bitspersample`, `bytes_per_frame`, and `frame_length`
    /// where missing, mirroring `aout_FormatPrepare`.
    pub fn prepare(&mut self) {
        if self.channels == 0 && self.physical_channels != 0 {
            self.channels = self.physical_channels.count_ones() as u8;
        }
        if self.bitspersample == 0 {
            self.bitspersample = match &self.format.to_bytes() {
                b"u8  " | b"s8  " => 8,
                b"s16l" | b"s16b" | b"u16l" | b"u16b" => 16,
                b"s24l" | b"s24b" => 24,
                b"s32l" | b"s32b" | b"f32l" | b"f32b" => 32,
                b"f64l" | b"f64b" => 64,
                _ => 0,
            };
        }
        if self.frame_length == 0 {
            self.frame_length = 1;
        }
        if self.bytes_per_frame == 0 && self.channels > 0 && self.bitspersample > 0 {
            self.bytes_per_frame =
                u32::from(self.channels) * (self.bitspersample / 8) * self.frame_length;
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initializes an `EsFormat` for a given category and codec (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut fmt = Self {
            cat,
            codec,
            id: -1,
            group: 0,
            bitrate: 0,
            language: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
        };
        match cat {
            EsCategory::Video => fmt.video.chroma = codec,
            EsCategory::Audio => fmt.audio.format = codec,
            _ => {}
        }
        fmt
    }
}

/// Lightweight VLC object / diagnostic log sink (`vlc_object_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    pub name: String,
    pub debug_messages: Vec<String>,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            debug_messages: Vec::new(),
        }
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_messages.push(msg.into());
    }
}

/// Video hardware/decoder context handle (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcVideoContext {
    pub name: String,
    pub device_type: u32,
}

/// Decoded video picture passed to the transcoding encoder (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct PictureFrame {
    pub format: VideoFormat,
    pub data: Vec<u8>,
    pub date: VlcTick,
    pub length: VlcTick,
}

/// Subtitle/SPU region payload passed to the transcoding encoder (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubpictureFrame {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub data: Vec<u8>,
}

/// Unified input payload for `transcode_encoder_encode`.
#[derive(Debug, Clone, PartialEq)]
pub enum TranscodeEncoderInput {
    Video(PictureFrame),
    Audio(VlcFrame),
    Spu(SubpictureFrame),
}

/// Trait implemented by concrete video/audio/SPU encoder modules (`vlc_encoder_operations`).
pub trait EncoderBackend: Send {
    fn open(&mut self, fmt_in: &EsFormat, fmt_out: &mut EsFormat, cfg: &ConfigChain) -> VlcResult<()>;
    fn encode_video(&mut self, pic: Option<&PictureFrame>) -> VlcResult<Vec<VlcFrame>>;
    fn encode_audio(&mut self, block: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>>;
    fn encode_spu(&mut self, spu: Option<&SubpictureFrame>) -> VlcResult<Vec<VlcFrame>>;
    fn close(&mut self) {}
}

/// Core VLC encoder instance (`encoder_t`).
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub cfg: ConfigChain,
    pub vctx_in: Option<VlcVideoContext>,
    pub opened: bool,
    pub backend: Option<Box<dyn EncoderBackend>>,
}

impl Encoder {
    pub fn new() -> Self {
        Self {
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            cfg: Vec::new(),
            vctx_in: None,
            opened: false,
            backend: None,
        }
    }

    pub fn with_backend(backend: Box<dyn EncoderBackend>) -> Self {
        let mut enc = Self::new();
        enc.backend = Some(backend);
        enc
    }
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Transcode encoder wrapper (`transcode_encoder_t`).
pub struct TranscodeEncoder {
    pub encoder: Encoder,
    pub abort: bool,
    pub threaded: bool,
    pub pic_fifo: VecDeque<PictureFrame>,
    pub output_buffers: Mutex<VecDeque<VlcFrame>>,
}

/// Initializes a `TranscodeEncoderConfig` to its zeroed/default state (`transcode_encoder_config_init`).
pub fn transcode_encoder_config_init(cfg: &mut TranscodeEncoderConfig) {
    *cfg = TranscodeEncoderConfig::default();
}

/// Releases heap-owned fields inside `TranscodeEncoderConfig` (`transcode_encoder_config_clean`).
pub fn transcode_encoder_config_clean(cfg: &mut TranscodeEncoderConfig) {
    cfg.name = None;
    cfg.lang = None;
    cfg.config_chain.clear();
}

/// Returns a shared reference to the encoder input format (`transcode_encoder_format_in`).
pub fn transcode_encoder_format_in(enc: &TranscodeEncoder) -> &EsFormat {
    &enc.encoder.fmt_in
}

/// Returns a shared reference to the encoder output format (`transcode_encoder_format_out`).
pub fn transcode_encoder_format_out(enc: &TranscodeEncoder) -> &EsFormat {
    &enc.encoder.fmt_out
}

/// Updates the encoder input format if the encoder has not been opened yet
/// (`transcode_encoder_update_format_in`).
pub fn transcode_encoder_update_format_in(
    enc: &mut TranscodeEncoder,
    fmt: &EsFormat,
    cfg: &TranscodeEncoderConfig,
) {
    if !transcode_encoder_opened(enc) {
        enc.encoder.fmt_in = fmt.clone();
        if fmt.cat == EsCategory::Video {
            transcode_encoder_video_set_src(&mut enc.encoder, &fmt.video, cfg);
        }
    }
}

/// Updates the encoder output format (`transcode_encoder_update_format_out`).
pub fn transcode_encoder_update_format_out(enc: &mut TranscodeEncoder, fmt: &EsFormat) {
    enc.encoder.fmt_out = fmt.clone();
}

/// Creates a new `TranscodeEncoder` wrapping an `Encoder` for `fmt` (`transcode_encoder_new`).
pub fn transcode_encoder_new(
    mut encoder: Encoder,
    fmt: &EsFormat,
) -> VlcResult<TranscodeEncoder> {
    match fmt.cat {
        EsCategory::Video | EsCategory::Audio | EsCategory::Spu => {}
        _ => {
            return Err(VlcError::InvalidArg(
                "transcode encoder supports only video, audio, or SPU streams".into(),
            ));
        }
    }

    encoder.opened = false;
    encoder.fmt_in = fmt.clone();
    let mut fmt_out = EsFormat::init(fmt.cat, VlcFourcc(0));
    fmt_out.id = fmt.id;
    fmt_out.group = fmt.group;
    fmt_out.language = fmt.language.clone();
    encoder.fmt_out = fmt_out;

    Ok(TranscodeEncoder {
        encoder,
        abort: false,
        threaded: false,
        pic_fifo: VecDeque::new(),
        output_buffers: Mutex::new(VecDeque::new()),
    })
}

/// Returns `true` when the underlying encoder backend is open (`transcode_encoder_opened`).
pub fn transcode_encoder_opened(enc: &TranscodeEncoder) -> bool {
    enc.encoder.opened && enc.encoder.backend.is_some()
}

/// Opens the underlying encoder for its configured elementary stream category
/// (`transcode_encoder_open`).
pub fn transcode_encoder_open(
    enc: &mut TranscodeEncoder,
    cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    match enc.encoder.fmt_in.cat {
        EsCategory::Spu | EsCategory::Audio | EsCategory::Video => {}
        _ => return Err(VlcError::Generic("unsupported elementary stream category".into())),
    }

    enc.encoder.cfg = cfg.config_chain.clone();
    enc.encoder.fmt_out.codec = cfg.codec;

    let Some(backend) = enc.encoder.backend.as_mut() else {
        return Err(VlcError::NotFound(format!(
            "cannot find encoder module {:?} for codec {}",
            cfg.name, cfg.codec
        )));
    };

    backend.open(&enc.encoder.fmt_in, &mut enc.encoder.fmt_out, &enc.encoder.cfg)?;
    enc.encoder.opened = true;
    Ok(())
}

/// Encodes one input unit (`transcode_encoder_encode`).
pub fn transcode_encoder_encode(
    enc: &mut TranscodeEncoder,
    input: TranscodeEncoderInput,
) -> VlcResult<Vec<VlcFrame>> {
    if !transcode_encoder_opened(enc) {
        return Err(VlcError::Generic("encoder is not opened".into()));
    }
    let Some(backend) = enc.encoder.backend.as_mut() else {
        return Err(VlcError::NoObj);
    };

    match (enc.encoder.fmt_in.cat, input) {
        (EsCategory::Video, TranscodeEncoderInput::Video(pic)) => {
            backend.encode_video(Some(&pic))
        }
        (EsCategory::Audio, TranscodeEncoderInput::Audio(block)) => {
            backend.encode_audio(Some(&block))
        }
        (EsCategory::Spu, TranscodeEncoderInput::Spu(spu)) => backend.encode_spu(Some(&spu)),
        (cat, _) => Err(VlcError::InvalidArg(format!(
            "encoder category {cat:?} does not match input payload"
        ))),
    }
}

/// Drains buffered frames produced by an asynchronous encoding pass
/// (`transcode_encoder_get_output_async`).
pub fn transcode_encoder_get_output_async(enc: &mut TranscodeEncoder) -> Vec<VlcFrame> {
    match enc.output_buffers.lock() {
        Ok(mut guard) => guard.drain(..).collect(),
        Err(poisoned) => poisoned.into_inner().drain(..).collect(),
    }
}

/// Closes the underlying encoder module if open (`transcode_encoder_close`).
pub fn transcode_encoder_close(enc: &mut TranscodeEncoder) {
    if !enc.encoder.opened {
        return;
    }
    enc.abort = true;
    if let Some(backend) = enc.encoder.backend.as_mut() {
        backend.close();
    }
    enc.encoder.opened = false;
}

/// Closes and consumes the `TranscodeEncoder`, releasing queued frames (`transcode_encoder_delete`).
pub fn transcode_encoder_delete(mut enc: TranscodeEncoder) {
    transcode_encoder_close(&mut enc);
    enc.pic_fifo.clear();
    if let Ok(mut guard) = enc.output_buffers.lock() {
        guard.clear();
    }
}

/// Drains any remaining frames from an open encoder (`transcode_encoder_drain`).
pub fn transcode_encoder_drain(enc: &mut TranscodeEncoder) -> VlcResult<Vec<VlcFrame>> {
    if !transcode_encoder_opened(enc) {
        return Err(VlcError::Generic("encoder is not opened".into()));
    }

    let Some(backend) = enc.encoder.backend.as_mut() else {
        return Err(VlcError::NoObj);
    };

    let mut out = Vec::new();
    match enc.encoder.fmt_in.cat {
        EsCategory::Video => loop {
            let chunk = backend.encode_video(None)?;
            if chunk.is_empty() {
                break;
            }
            out.extend(chunk);
        },
        EsCategory::Audio => loop {
            let chunk = backend.encode_audio(None)?;
            if chunk.is_empty() {
                break;
            }
            out.extend(chunk);
        },
        EsCategory::Spu => {}
        _ => return Err(VlcError::Generic("unsupported elementary stream category".into())),
    }
    Ok(out)
}

/// Probes an encoder configuration against an input format and writes the encoder's
/// accepted input format to `enc_wanted_in` (`transcode_encoder_test`).
pub fn transcode_encoder_test(
    encoder: &mut Encoder,
    cfg: &TranscodeEncoderConfig,
    dec_fmt_in: &EsFormat,
    codec_in: VlcFourcc,
    enc_wanted_in: &mut EsFormat,
) -> VlcResult<()> {
    match dec_fmt_in.cat {
        EsCategory::Audio => {
            encoder.cfg = cfg.config_chain.clone();
            encoder.fmt_in = EsFormat::init(EsCategory::Audio, codec_in);
            encoder.fmt_in.audio = dec_fmt_in.audio.clone();
            encoder.fmt_out = EsFormat::init(EsCategory::Audio, cfg.codec);

            configure_audio_inner(cfg, &dec_fmt_in.audio, encoder, false)?;
            encoder.fmt_in.audio.format = codec_in;

            if encoder.fmt_out.audio.channels == 0 {
                encoder.fmt_out.audio.channels = 2;
                encoder.fmt_out.audio.physical_channels = AOUT_CHANS_STEREO;
            }

            let Some(backend) = encoder.backend.as_mut() else {
                return Err(VlcError::NotFound(format!(
                    "cannot find audio encoder (module:{} fourcc:{})",
                    cfg.name.as_deref().unwrap_or("any"),
                    cfg.codec
                )));
            };

            backend.open(&encoder.fmt_in, &mut encoder.fmt_out, &encoder.cfg)?;
            encoder.fmt_in.audio.format = encoder.fmt_in.codec;
            encoder.fmt_in.audio.prepare();
            *enc_wanted_in = encoder.fmt_in.clone();
            backend.close();
            Ok(())
        }
        _ => Err(VlcError::Unsupported(
            "transcode_encoder_test only supports audio encoders".into(),
        )),
    }
}

/// Reduces a fraction `num / den` by GCD, optionally bounding both terms by `max`
/// (`vlc_ureduce` from `vlc_common.h`).
fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (u32::MAX, 1);
    }
    if num == 0 {
        return (0, 1);
    }

    let g = gcd_u64(num, den);
    let mut n = num / g;
    let mut d = den / g;

    if max > 0 && (n > max || d > max) {
        // Continued fraction convergents bounded by `max`.
        let mut p0: u64 = 0;
        let mut q0: u64 = 1;
        let mut p1: u64 = 1;
        let mut q1: u64 = 0;
        let mut a_num = n;
        let mut a_den = d;
        while a_den != 0 {
            let q = a_num / a_den;
            let p2 = q.saturating_mul(p1).saturating_add(p0);
            let q2 = q.saturating_mul(q1).saturating_add(q0);
            if p2 > max || q2 > max {
                break;
            }
            p0 = p1;
            q0 = q1;
            p1 = p2;
            q1 = q2;
            let rem = a_num % a_den;
            a_num = a_den;
            a_den = rem;
        }
        if q1 != 0 {
            n = p1;
            d = q1;
        }
    }

    (
        u32::try_from(n).unwrap_or(u32::MAX),
        u32::try_from(d).unwrap_or(u32::MAX),
    )
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

/// Applies source or fallback framerate and reduces it (`transcode_video_framerate_apply`).
pub fn transcode_video_framerate_apply(src: &VideoFormat, dst: &mut VideoFormat) {
    if dst.frame_rate == 0 || dst.frame_rate_base == 0 {
        dst.frame_rate = src.frame_rate;
        dst.frame_rate_base = src.frame_rate_base;

        if dst.frame_rate == 0 || dst.frame_rate_base == 0 {
            dst.frame_rate = ENC_FRAMERATE;
            dst.frame_rate_base = ENC_FRAMERATE_BASE;
        }
    }

    let (num, den) = vlc_ureduce(u64::from(dst.frame_rate), u64::from(dst.frame_rate_base), 0);
    dst.frame_rate = num;
    dst.frame_rate_base = den;
}

/// Computes and reduces the sample aspect ratio for `dst` from `src`
/// (`transcode_video_sar_apply`).
pub fn transcode_video_sar_apply(src: &VideoFormat, dst: &mut VideoFormat) {
    if dst.sar_num == 0 || dst.sar_den == 0 {
        let num = u64::from(src.sar_num)
            .saturating_mul(u64::from(dst.x_offset) + u64::from(dst.visible_width))
            .saturating_mul(u64::from(src.x_offset) + u64::from(src.visible_height));
        let den = u64::from(src.sar_den)
            .saturating_mul(u64::from(dst.y_offset) + u64::from(dst.visible_height))
            .saturating_mul(u64::from(src.y_offset) + u64::from(src.visible_width));

        if num == 0 || den == 0 {
            dst.sar_num = 1;
            dst.sar_den = 1;
        } else {
            let (rn, rd) = vlc_ureduce(num, den, 0);
            dst.sar_num = rn;
            dst.sar_den = rd;
        }
    } else {
        let (rn, rd) = vlc_ureduce(u64::from(dst.sar_num), u64::from(dst.sar_den), 0);
        dst.sar_num = rn;
        dst.sar_den = rd;
    }
}

fn transcode_video_scale_apply(
    obj: &mut VlcObject,
    src: &VideoFormat,
    scale: f32,
    max_width: u32,
    max_height: u32,
    dst: &mut VideoFormat,
) {
    let src_width = src.visible_width;
    let src_height = src.visible_height;
    if src_width == 0 || src_height == 0 {
        return;
    }

    let sar_den = if src.sar_den == 0 { 1 } else { src.sar_den };
    let dar = (f64::from(src.sar_num) * f64::from(src_width))
        / (f64::from(sar_den) * f64::from(src_height));
    obj.msg_dbg(format!("decoder aspect is {dar}:1"));

    let mut aspect = src.sar_num as f32 / sar_den as f32;
    obj.msg_dbg(format!("source pixel aspect is {aspect}:1"));

    let new_height = (16.0_f32).max(src_height as f32 * scale) as u32;
    let mut scale_width = scale;
    let mut scale_height = new_height as f32 / src_height as f32;

    if max_width > 0 && scale_width > max_width as f32 / src_width as f32 {
        scale_width = max_width as f32 / src_width as f32;
    }
    if max_height > 0 && scale_height > max_height as f32 / src_height as f32 {
        scale_height = max_height as f32 / src_height as f32;
    }

    aspect = if scale_width != 0.0 {
        aspect * scale_height / scale_width
    } else {
        aspect
    };
    obj.msg_dbg(format!("scaled pixel aspect is {aspect}:1"));

    let mut dst_visible_width = (scale_width * src_width as f32).round().max(0.0) as u32;
    let mut dst_visible_height = (scale_height * src_height as f32).round().max(0.0) as u32;
    if dst_visible_width & 1 != 0 {
        dst_visible_width = dst_visible_width.saturating_sub(1);
    }
    if dst_visible_height & 1 != 0 {
        dst_visible_height = dst_visible_height.saturating_sub(1);
    }

    let dst_width = (dst_visible_width + 0x0F) & !0x0F;
    let dst_height = (dst_visible_height + 0x01) & !0x01;

    dst.width = dst_width;
    dst.visible_width = dst_visible_width;
    dst.height = dst_height;
    dst.visible_height = dst_visible_height;

    obj.msg_dbg(format!(
        "source {src_width}x{src_height}, destination {dst_visible_width}x{dst_visible_height}"
    ));
}

fn transcode_video_size_config_apply(
    obj: &mut VlcObject,
    src_ref: &VideoFormat,
    vcfg: &TranscodeVideoEncoderConfig,
    dst: &mut VideoFormat,
) {
    if vcfg.scale == 0.0 && (vcfg.width & !1) != 0 && (vcfg.height & !1) != 0 {
        dst.width = vcfg.width & !1;
        dst.visible_width = dst.width;
        dst.height = vcfg.height & !1;
        dst.visible_height = dst.height;
    } else if vcfg.scale != 0.0 {
        transcode_video_scale_apply(
            obj,
            src_ref,
            vcfg.scale,
            vcfg.max_width,
            vcfg.max_height,
            dst,
        );
    } else if vcfg.height != 0 || vcfg.width != 0 {
        if vcfg.height == 0 && src_ref.visible_width > 0 {
            transcode_video_scale_apply(
                obj,
                src_ref,
                vcfg.width as f32 / src_ref.visible_width as f32,
                vcfg.max_width,
                vcfg.max_height,
                dst,
            );
        } else if vcfg.width == 0 && src_ref.visible_height > 0 {
            transcode_video_scale_apply(
                obj,
                src_ref,
                vcfg.height as f32 / src_ref.visible_height as f32,
                vcfg.max_width,
                vcfg.max_height,
                dst,
            );
        } else {
            dst.visible_width = vcfg.width;
            dst.visible_height = vcfg.height;
            if vcfg.max_width != 0 && dst.visible_width > vcfg.max_width {
                dst.visible_width = vcfg.max_width;
            }
            if vcfg.max_height != 0 && dst.visible_height > vcfg.max_height {
                dst.visible_height = vcfg.max_height;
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

/// Applies source video geometry and frame rate overrides from `cfg` onto `encoder.fmt_in.video`
/// (`transcode_encoder_video_set_src`).
pub fn transcode_encoder_video_set_src(
    encoder: &mut Encoder,
    src: &VideoFormat,
    cfg: &TranscodeEncoderConfig,
) {
    let default_video = TranscodeVideoEncoderConfig::default();
    let vcfg = cfg.video().unwrap_or(&default_video);

    if vcfg.fps.num != 0 {
        encoder.fmt_in.video.frame_rate = vcfg.fps.num;
        encoder.fmt_in.video.frame_rate_base = vcfg.fps.den.max(1);
    }
    encoder.fmt_in.video.orientation = VideoOrientation::Normal;

    let mut obj = VlcObject::new("encoder");
    transcode_video_size_config_apply(&mut obj, src, vcfg, &mut encoder.fmt_in.video);
}

/// Configures a video transcoding encoder from decoder output and source formats
/// (`transcode_encoder_video_configure`).
pub fn transcode_encoder_video_configure(
    obj: &mut VlcObject,
    dec_out: &VideoFormat,
    cfg: &TranscodeEncoderConfig,
    src: &VideoFormat,
    vctx_in: Option<VlcVideoContext>,
    enc: &mut TranscodeEncoder,
) {
    let default_video = TranscodeVideoEncoderConfig::default();
    let vcfg = cfg.video().unwrap_or(&default_video);

    enc.encoder.fmt_out.codec = cfg.codec;
    enc.encoder.fmt_out.bitrate = vcfg.bitrate;
    enc.encoder.fmt_out.video.sar_num = 0;
    enc.encoder.fmt_out.video.sar_den = 0;

    transcode_encoder_video_set_src(&mut enc.encoder, src, cfg);

    if enc.encoder.fmt_in.video.frame_rate != 0
        && enc.encoder.fmt_in.video.frame_rate_base != 0
    {
        enc.encoder.fmt_out.video.frame_rate = enc.encoder.fmt_in.video.frame_rate;
        enc.encoder.fmt_out.video.frame_rate_base = enc.encoder.fmt_in.video.frame_rate_base;
    }

    enc.encoder.fmt_out.video.orientation = enc.encoder.fmt_in.video.orientation;
    enc.encoder.fmt_in.video.chroma = enc.encoder.fmt_in.codec;

    transcode_video_framerate_apply(src, &mut enc.encoder.fmt_in.video);
    enc.encoder.fmt_out.video.frame_rate = enc.encoder.fmt_in.video.frame_rate;
    enc.encoder.fmt_out.video.frame_rate_base = enc.encoder.fmt_in.video.frame_rate_base;

    obj.msg_dbg(format!(
        "source fps {}/{}, destination {}/{}",
        dec_out.frame_rate,
        dec_out.frame_rate_base,
        enc.encoder.fmt_in.video.frame_rate,
        enc.encoder.fmt_in.video.frame_rate_base
    ));

    enc.encoder.fmt_out.video.width = enc.encoder.fmt_in.video.width;
    enc.encoder.fmt_out.video.visible_width = enc.encoder.fmt_in.video.visible_width;
    enc.encoder.fmt_out.video.height = enc.encoder.fmt_in.video.height;
    enc.encoder.fmt_out.video.visible_height = enc.encoder.fmt_in.video.visible_height;

    transcode_video_sar_apply(src, &mut enc.encoder.fmt_in.video);
    enc.encoder.fmt_out.video.sar_num = enc.encoder.fmt_in.video.sar_num;
    enc.encoder.fmt_out.video.sar_den = enc.encoder.fmt_in.video.sar_den;

    obj.msg_dbg(format!(
        "encoder aspect is {}:{}",
        u64::from(enc.encoder.fmt_out.video.sar_num) * u64::from(enc.encoder.fmt_out.video.width),
        u64::from(enc.encoder.fmt_out.video.sar_den) * u64::from(enc.encoder.fmt_out.video.height)
    ));

    enc.encoder.vctx_in = vctx_in;
    enc.encoder.fmt_out.video.space = src.space;
    enc.encoder.fmt_out.video.transfer = src.transfer;
    enc.encoder.fmt_out.video.primaries = src.primaries;
    enc.encoder.fmt_out.video.color_range = src.color_range;

    if let Some(lang) = &cfg.lang {
        enc.encoder.fmt_in.language = Some(lang.clone());
        enc.encoder.fmt_out.language = Some(lang.clone());
    }

    obj.msg_dbg(format!(
        "source chroma: {}, destination {}",
        dec_out.chroma, enc.encoder.fmt_in.video.chroma
    ));
}

fn configure_audio_inner(
    cfg: &TranscodeEncoderConfig,
    dec_out: &AudioFormat,
    encoder: &mut Encoder,
    keep_fmt_in: bool,
) -> VlcResult<()> {
    let default_audio = TranscodeAudioEncoderConfig::default();
    let acfg = cfg.audio().unwrap_or(&default_audio);

    encoder.cfg = cfg.config_chain.clone();

    if let Some(lang) = &cfg.lang {
        encoder.fmt_in.language = Some(lang.clone());
        encoder.fmt_out.language = Some(lang.clone());
    }

    encoder.fmt_out.codec = cfg.codec;
    encoder.fmt_out.audio.format = cfg.codec;
    encoder.fmt_out.bitrate = acfg.bitrate;
    encoder.fmt_out.audio.rate = if acfg.sample_rate != 0 {
        acfg.sample_rate
    } else {
        dec_out.rate
    };
    encoder.fmt_out.audio.bitspersample = dec_out.bitspersample;

    let req_channels = if acfg.channels != 0 {
        acfg.channels
    } else {
        u32::from(dec_out.channels)
    };
    let clamped_channels = req_channels.min((PI_CHANNELS_MAPS.len() - 1) as u32) as usize;
    if clamped_channels == 0 {
        return Err(VlcError::InvalidArg(
            "audio encoder channel count must be greater than zero".into(),
        ));
    }

    encoder.fmt_out.audio.channels = clamped_channels as u8;
    encoder.fmt_out.audio.physical_channels = PI_CHANNELS_MAPS[clamped_channels];
    encoder.fmt_out.audio.prepare();

    if keep_fmt_in {
        return Ok(());
    }

    encoder.fmt_in.codec = dec_out.format;
    encoder.fmt_in.audio.format = dec_out.format;
    encoder.fmt_in.audio.rate = encoder.fmt_out.audio.rate;
    encoder.fmt_in.audio.channels = encoder.fmt_out.audio.channels;
    encoder.fmt_in.audio.physical_channels = encoder.fmt_out.audio.physical_channels;
    if encoder.fmt_in.audio.physical_channels == 0
        && (encoder.fmt_in.audio.channels as usize) < PI_CHANNELS_MAPS.len()
    {
        encoder.fmt_in.audio.physical_channels =
            PI_CHANNELS_MAPS[encoder.fmt_in.audio.channels as usize];
    }
    encoder.fmt_in.audio.prepare();
    encoder.fmt_in.audio.format = encoder.fmt_in.codec;

    Ok(())
}

/// Configures an audio transcoding encoder from decoder output and user config
/// (`transcode_encoder_audio_configure`).
pub fn transcode_encoder_audio_configure(
    cfg: &TranscodeEncoderConfig,
    dec_out: &AudioFormat,
    enc: &mut TranscodeEncoder,
    keep_fmt_in: bool,
) -> VlcResult<()> {
    configure_audio_inner(cfg, dec_out, &mut enc.encoder, keep_fmt_in)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVideoBackend;

    impl EncoderBackend for MockVideoBackend {
        fn open(
            &mut self,
            _fmt_in: &EsFormat,
            fmt_out: &mut EsFormat,
            _cfg: &ConfigChain,
        ) -> VlcResult<()> {
            if fmt_out.codec.0 == 0 {
                fmt_out.codec = VlcFourcc::from_bytes(*b"h264");
            }
            Ok(())
        }

        fn encode_video(&mut self, pic: Option<&PictureFrame>) -> VlcResult<Vec<VlcFrame>> {
            match pic {
                Some(p) => {
                    let mut frame = VlcFrame::new(p.data.clone());
                    frame.pts = p.date;
                    frame.length = p.length;
                    Ok(vec![frame])
                }
                None => Ok(Vec::new()),
            }
        }

        fn encode_audio(&mut self, _block: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
            Ok(Vec::new())
        }

        fn encode_spu(&mut self, _spu: Option<&SubpictureFrame>) -> VlcResult<Vec<VlcFrame>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn constants_and_first_valid() {
        assert_eq!(ENC_FRAMERATE, 25_000);
        assert_eq!(ENC_FRAMERATE_BASE, 1_000);
        assert_eq!(first_valid_u32(0, 42, 99), 42);
        assert_eq!(first_valid_u32(0, 0, 99), 99);
        assert_eq!(first_valid(None, Some("eng"), "und"), "eng");
        assert_eq!(first_valid(Some("fra"), Some("eng"), "und"), "fra");
    }

    #[test]
    fn framerate_and_sar_apply_reduce_correctly() {
        let mut src = VideoFormat::default();
        src.visible_width = 1920;
        src.visible_height = 1080;
        src.sar_num = 1;
        src.sar_den = 1;

        let mut dst = VideoFormat::default();
        transcode_video_framerate_apply(&src, &mut dst);
        assert_eq!(dst.frame_rate, 25);
        assert_eq!(dst.frame_rate_base, 1);

        dst.visible_width = 720;
        dst.visible_height = 576;
        transcode_video_sar_apply(&src, &mut dst);
        // (1 * 720 * 1080) / (1 * 576 * 1920) = 777600 / 1105920 = 45 / 64.
        // 720/1920 = 3/8, 1080/576 = 15/8 => (3*15)/(8*8) = 45/64.
        assert_eq!(dst.sar_num, 45);
        assert_eq!(dst.sar_den, 64);
    }

    #[test]
    fn video_configure_and_lifecycle() {
        let mut cfg = TranscodeEncoderConfig::new();
        cfg.codec = VlcFourcc::from_bytes(*b"h264");
        cfg.lang = Some("en".into());
        cfg.media = TranscodeEncoderMediaConfig::Video(TranscodeVideoEncoderConfig {
            bitrate: 2_000_000,
            scale: 0.5,
            fps: VlcRational::new(30000, 1001),
            ..Default::default()
        });

        let mut dec_out = VideoFormat::default();
        dec_out.chroma = VlcFourcc::from_bytes(*b"I420");
        dec_out.width = 1920;
        dec_out.height = 1080;
        dec_out.visible_width = 1920;
        dec_out.visible_height = 1080;
        dec_out.sar_num = 1;
        dec_out.sar_den = 1;
        dec_out.frame_rate = 60_000;
        dec_out.frame_rate_base = 1_001;

        let fmt = EsFormat::init(EsCategory::Video, dec_out.chroma);
        let encoder = Encoder::with_backend(Box::new(MockVideoBackend));
        let mut trans_enc = transcode_encoder_new(encoder, &fmt).expect("valid video encoder");
        assert!(!transcode_encoder_opened(&trans_enc));

        let mut obj = VlcObject::new("test");
        transcode_encoder_video_configure(&mut obj, &dec_out, &cfg, &dec_out, None, &mut trans_enc);

        assert_eq!(transcode_encoder_format_out(&trans_enc).video.visible_width, 960);
        assert_eq!(transcode_encoder_format_out(&trans_enc).video.visible_height, 540);
        assert_eq!(transcode_encoder_format_out(&trans_enc).video.frame_rate, 30_000);
        assert_eq!(transcode_encoder_format_out(&trans_enc).video.frame_rate_base, 1_001);

        transcode_encoder_open(&mut trans_enc, &cfg).expect("open succeeds");
        assert!(transcode_encoder_opened(&trans_enc));

        let pic = PictureFrame {
            format: transcode_encoder_format_in(&trans_enc).video.clone(),
            data: vec![1, 2, 3, 4],
            date: vlc_tick_from_ms(40),
            length: vlc_tick_from_ms(33),
        };
        let encoded = transcode_encoder_encode(&mut trans_enc, TranscodeEncoderInput::Video(pic))
            .expect("encode succeeds");
        assert_eq!(encoded.len(), 1);
        assert_eq!(encoded[0].pts, vlc_tick_from_ms(40));

        let drained = transcode_encoder_drain(&mut trans_enc).expect("drain succeeds");
        assert!(drained.is_empty());

        transcode_encoder_delete(trans_enc);
    }

    #[test]
    fn audio_configure_maps_channels_and_rates() {
        let mut cfg = TranscodeEncoderConfig::new();
        cfg.codec = VlcFourcc::from_bytes(*b"mp4a");
        cfg.media = TranscodeEncoderMediaConfig::Audio(TranscodeAudioEncoderConfig {
            bitrate: 192_000,
            sample_rate: 48_000,
            channels: 6,
        });

        let mut dec_out = AudioFormat::default();
        dec_out.format = VlcFourcc::from_bytes(*b"f32l");
        dec_out.rate = 44_100;
        dec_out.channels = 2;
        dec_out.bitspersample = 32;

        let fmt = EsFormat::init(EsCategory::Audio, dec_out.format);
        let mut enc = transcode_encoder_new(Encoder::new(), &fmt).expect("audio encoder");
        transcode_encoder_audio_configure(&cfg, &dec_out, &mut enc, false).expect("audio config");

        assert_eq!(enc.encoder.fmt_out.audio.rate, 48_000);
        assert_eq!(enc.encoder.fmt_out.audio.channels, 6);
        assert_eq!(enc.encoder.fmt_out.audio.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(enc.encoder.fmt_in.audio.channels, 6);

        transcode_encoder_config_clean(&mut cfg);
        assert!(cfg.name.is_none());
        assert!(cfg.config_chain.is_empty());
    }
}
