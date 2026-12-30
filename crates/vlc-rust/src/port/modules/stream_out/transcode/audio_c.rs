//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/audio.c`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/transcode/audio.c` (transcoding stream output module - audio)
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Gildas Bazin, Jean-Paul Saman, Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later under VLC licensing terms.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Standard VLC audio codec FourCCs for linear PCM and float32 formats.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Default fallback audio sample rate when decoder output rate is uninitialized.
pub const DEFAULT_AUDIO_SAMPLE_RATE: u32 = 48_000;

/// Channel mask bits matching VLC's `vlc_aout.h`.
pub const AOUT_CHAN_LEFT: u16 = 0x0002;
pub const AOUT_CHAN_RIGHT: u16 = 0x0004;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Returns the first non-zero `u32` value among `(a, b, c)`, matching `FIRSTVALID(a, b, c)`.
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

/// Returns the first non-zero `u16` value among `(a, b, c)`, matching `FIRSTVALID(a, b, c)`.
#[inline]
pub const fn first_valid_u16(a: u16, b: u16, c: u16) -> u16 {
    if a != 0 {
        a
    } else if b != 0 {
        b
    } else {
        c
    }
}

/// Returns the first non-zero `VlcFourcc` among `(a, b, c)`, matching `FIRSTVALID(a, b, c)`.
#[inline]
pub const fn first_valid_fourcc(a: VlcFourcc, b: VlcFourcc, c: VlcFourcc) -> VlcFourcc {
    if a.0 != 0 {
        a
    } else if b.0 != 0 {
        b
    } else {
        c
    }
}

/// Audio stream format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_original_channels: u16,
    pub i_channels: u8,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u16,
}

impl AudioFormat {
    /// Returns bits per sample for recognized linear PCM / float formats.
    pub const fn bits_per_sample_for_format(fcc: VlcFourcc) -> u16 {
        match fcc {
            VLC_CODEC_U8 | VLC_CODEC_S8 => 8,
            VLC_CODEC_U16L | VLC_CODEC_U16B | VLC_CODEC_S16L | VLC_CODEC_S16B => 16,
            VLC_CODEC_U24L | VLC_CODEC_U24B | VLC_CODEC_S24L | VLC_CODEC_S24B => 24,
            VLC_CODEC_U32L
            | VLC_CODEC_U32B
            | VLC_CODEC_S32L
            | VLC_CODEC_S32B
            | VLC_CODEC_FL32
            | VLC_CODEC_F32B => 32,
            VLC_CODEC_FL64 | VLC_CODEC_F64B => 64,
            _ => 0,
        }
    }

    /// Mirrors `aout_FormatPrepare`: computes channel count, bits/sample, and bytes/frame.
    pub fn prepare(&mut self) {
        self.i_channels = self.i_physical_channels.count_ones() as u8;
        let bits = Self::bits_per_sample_for_format(self.i_format);
        if bits != 0 {
            self.i_bitspersample = bits;
            if self.i_channels > 0 {
                self.i_bytes_per_frame = u32::from(bits / 8) * u32::from(self.i_channels);
                self.i_frame_length = 1;
            }
        }
    }

    /// Mirrors `AOUT_FMT_LINEAR(p_format)`: checks whether the format is linear PCM.
    pub fn is_linear(&self) -> bool {
        Self::bits_per_sample_for_format(self.i_format) != 0 && self.i_bytes_per_frame > 0
    }
}

/// Elementary stream format description (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub audio: AudioFormat,
    pub i_group: i32,
    pub i_id: i32,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub meta: VlcMeta,
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn init(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self {
            i_cat: cat,
            i_codec: codec,
            ..Self::default()
        };
    }

    /// Mirrors `es_format_Clean`.
    pub fn clean(&mut self) {
        *self = Self::default();
    }

    /// Mirrors `es_format_Copy`.
    pub fn copy_from(&mut self, src: &Self) {
        *self = src.clone();
    }

    /// Mirrors `es_format_SetMeta` in `transcode.h`.
    pub fn set_meta_from(&mut self, src: &Self) {
        self.i_group = src.i_group;
        self.i_id = src.i_id;
        if let Some(lang) = &src.psz_language {
            self.psz_language = Some(lang.clone());
        }
        if let Some(desc) = &src.psz_description {
            self.psz_description = Some(desc.clone());
        }
    }
}

/// Mirrors `aout_FormatPrepare(&mut fmt)`.
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    fmt.prepare();
}

/// Mirrors `AOUT_FMT_LINEAR(fmt)`.
pub fn aout_fmt_linear(fmt: &AudioFormat) -> bool {
    fmt.is_linear()
}

/// Sample-accurate timestamp accumulator (`date_t` in `vlc_tick.h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DateTick {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateTick {
    /// Mirrors `date_Init(date_t *, uint32_t i_divider_n, uint32_t i_divider_d)`.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Mirrors `date_Set(date_t *, vlc_tick_t i_new_date)`.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(const date_t *)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date_t *, uint32_t i_nb_samples)`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = u128::from(nb_samples)
            * u128::from(CLOCK_FREQ as u64)
            * u128::from(self.divider_den)
            + u128::from(self.remainder);
        let den = u128::from(self.divider_num);
        let delta = (num / den) as i64;
        self.remainder = (num % den) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// User filter configuration for sout transcoding (`sout_filters_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoutFiltersConfig {
    pub psz_filters: Option<String>,
}

/// Audio encoder configuration portion of `transcode_encoder_config_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioEncoderConfig {
    pub i_bitrate: u32,
    pub i_sample_rate: u32,
    pub i_channels: u32,
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranscodeEncoderConfig {
    pub i_codec: VlcFourcc,
    pub psz_name: Option<String>,
    pub psz_lang: Option<String>,
    pub audio: AudioEncoderConfig,
}

/// Log severity levels mirroring VLC `msg_*` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Error,
}

/// Recorded log message from stream output audio transcoding.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Shared FIFO and decoded format state protected by `id->fifo.lock` in `audio.c`.
#[derive(Debug, Default)]
pub struct AudioFifoState {
    pub queue: VecDeque<VlcFrame>,
    pub decoder_out: EsFormat,
    pub i_drift: VlcTick,
}

/// Thread-safe handle to `id->fifo` and `id->decoder_out`.
#[derive(Debug, Clone, Default)]
pub struct SharedAudioFifo {
    inner: Arc<Mutex<AudioFifoState>>,
}

impl SharedAudioFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, AudioFifoState> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// Decoder owner callbacks interface, mirroring `struct decoder_owner_callbacks` for audio.
pub struct AudioDecoderOwner {
    fifo: SharedAudioFifo,
}

impl AudioDecoderOwner {
    pub fn new(fifo: SharedAudioFifo) -> Self {
        Self { fifo }
    }

    /// Mirrors `audio_update_format(decoder_t *p_dec)` (`audio.c:41-58`).
    pub fn audio_update_format(&self, fmt_out: &mut EsFormat) -> VlcResult<()> {
        fmt_out.audio.i_format = fmt_out.i_codec;
        aout_format_prepare(&mut fmt_out.audio);

        if !aout_fmt_linear(&fmt_out.audio) {
            return Err(VlcError::Unsupported(format!(
                "non-linear decoder output format {}",
                fmt_out.audio.i_format
            )));
        }

        let mut guard = self.fifo.lock();
        guard.decoder_out.clean();
        guard.decoder_out.copy_from(fmt_out);
        Ok(())
    }

    /// Mirrors `decoder_queue_audio(decoder_t *p_dec, block_t *p_audio)` (`audio.c:78-87`).
    pub fn queue_audio(&self, audio_buf: VlcFrame) {
        let mut guard = self.fifo.lock();
        guard.queue.push_back(audio_buf);
    }
}

/// Mirrors `transcode_dequeue_all_audios(sout_stream_id_sys_t *id)` (`audio.c:89-98`).
pub fn transcode_dequeue_all_audios(fifo: &SharedAudioFifo) -> VecDeque<VlcFrame> {
    let mut guard = fifo.lock();
    std::mem::take(&mut guard.queue)
}

/// Trait representing a loaded audio decoder module (`decoder_t`).
pub trait AudioDecoderBackend {
    /// Returns the input elementary stream format (`p_decoder->fmt_in`).
    fn fmt_in(&self) -> &EsFormat;

    /// Returns the output elementary stream format (`p_decoder->fmt_out`).
    fn fmt_out(&self) -> &EsFormat;

    /// Mutable access to output elementary stream format.
    fn fmt_out_mut(&mut self) -> &mut EsFormat;

    /// Loads/opens the decoder module (`decoder_LoadModule`).
    /// Implementations may call `owner.audio_update_format(...)` during open.
    fn load_module(&mut self, owner: &AudioDecoderOwner) -> VlcResult<()>;

    /// Unloads the decoder module (`module_unneed`).
    fn unload_module(&mut self);

    /// Whether the decoder module is currently loaded (`p_decoder->p_module != NULL`).
    fn is_loaded(&self) -> bool;

    /// Decodes an input packet (`pf_decode`), queuing zero or more frames via `owner.queue_audio`.
    fn decode(&mut self, input: Option<&VlcFrame>, owner: &AudioDecoderOwner) -> VlcResult<()>;
}

/// Trait representing an audio filter chain (`aout_filters_t`).
pub trait AudioFilterChain {
    /// Mirrors `aout_FiltersPlay(p_af_chain, p_audio_buf, 1.f)`.
    fn play(&mut self, frame: VlcFrame, rate: f32) -> Option<VlcFrame>;
}

/// Trait representing a transcode audio encoder (`transcode_encoder_t`).
pub trait TranscodeAudioEncoder {
    /// Mirrors `transcode_encoder_opened(id->encoder)`.
    fn is_opened(&self) -> bool;

    /// Mirrors `transcode_encoder_audio_configure(cfg, dec_out, encoder, enforce)`.
    fn audio_configure(
        &mut self,
        cfg: &TranscodeEncoderConfig,
        dec_out: &AudioFormat,
        enforce: bool,
    ) -> VlcResult<()>;

    /// Mirrors `transcode_encoder_open(id->encoder, id->p_enccfg)`.
    fn open(&mut self, cfg: &TranscodeEncoderConfig) -> VlcResult<()>;

    /// Mirrors `transcode_encoder_format_in(id->encoder)`.
    fn format_in(&self) -> &EsFormat;

    /// Mirrors `transcode_encoder_format_out(id->encoder)`.
    fn format_out(&self) -> &EsFormat;

    /// Mirrors `transcode_encoder_encode(id->encoder, p_audio_buf)`.
    fn encode(&mut self, frame: &VlcFrame) -> Option<VlcFrame>;

    /// Mirrors `transcode_encoder_drain(id->encoder, out)`.
    fn drain(&mut self, out: &mut Vec<VlcFrame>) -> VlcResult<()>;
}

/// Trait representing the host `sout_stream_t` environment for variables, factories, and logs.
pub trait SoutAudioHost {
    fn var_create(&mut self, name: &str, value: VlcValue);
    fn var_set(&mut self, name: &str, value: VlcValue);
    fn var_destroy(&mut self, name: &str);

    fn log(&mut self, level: LogLevel, message: String);

    /// Mirrors `aout_FiltersNew(p_stream, p_dec_out, p_enc_in, NULL)`.
    fn create_audio_filters(
        &mut self,
        dec_out: &AudioFormat,
        enc_in: &AudioFormat,
    ) -> VlcResult<Box<dyn AudioFilterChain>>;

    /// Mirrors `transcode_encoder_test(sout_EncoderCreate(...), cfg, dec_out, codec_in, tested_fmt_in)`.
    fn test_encoder(
        &mut self,
        cfg: &TranscodeEncoderConfig,
        dec_out: &EsFormat,
        codec_in: VlcFourcc,
        tested_fmt_in: &mut EsFormat,
    ) -> VlcResult<()>;

    /// Mirrors `transcode_encoder_new(sout_EncoderCreate(...), &encoder_tested_fmt_in)`.
    fn create_encoder(
        &mut self,
        tested_fmt_in: &EsFormat,
    ) -> VlcResult<Box<dyn TranscodeAudioEncoder>>;

    /// Mirrors `id->pf_transcode_downstream_add(...)`.
    fn add_downstream(
        &mut self,
        orig: &EsFormat,
        current: &EsFormat,
        es_id: Option<&str>,
    ) -> Option<u64>;
}

/// Optional drift validation callback (`pf_drift_validate`).
pub type DriftValidateFn = Box<dyn FnMut(VlcTick) -> VlcResult<()>>;

/// Stream output transcode ID state for audio (`sout_stream_id_sys_t` audio fields).
pub struct TranscodeAudioStream {
    pub b_transcode: bool,
    pub downstream_id: Option<u64>,
    pub es_id: Option<String>,
    pub decoder: Box<dyn AudioDecoderBackend>,
    pub owner: AudioDecoderOwner,
    pub fifo: SharedAudioFifo,
    pub af_chain: Option<Box<dyn AudioFilterChain>>,
    pub fmt_input_audio: AudioFormat,
    pub filters_cfg: SoutFiltersConfig,
    pub enc_cfg: TranscodeEncoderConfig,
    pub encoder: Option<Box<dyn TranscodeAudioEncoder>>,
    pub next_input_pts: DateTick,
    pub pf_drift_validate: Option<DriftValidateFn>,
}

impl TranscodeAudioStream {
    /// Constructs a new uninitialized audio transcode stream handle.
    pub fn new(
        decoder: Box<dyn AudioDecoderBackend>,
        filters_cfg: SoutFiltersConfig,
        enc_cfg: TranscodeEncoderConfig,
        es_id: Option<String>,
    ) -> Self {
        let fifo = SharedAudioFifo::new();
        let owner = AudioDecoderOwner::new(fifo.clone());
        Self {
            b_transcode: false,
            downstream_id: None,
            es_id,
            decoder,
            owner,
            fifo,
            af_chain: None,
            fmt_input_audio: AudioFormat::default(),
            filters_cfg,
            enc_cfg,
            encoder: None,
            next_input_pts: DateTick::default(),
            pf_drift_validate: None,
        }
    }
}

/// Mirrors `transcode_audio_format_IsSimilar(a, b)` (`audio.c:213-219`).
pub fn transcode_audio_format_is_similar(a: &AudioFormat, b: &AudioFormat) -> bool {
    a.i_rate == b.i_rate && a.i_physical_channels == b.i_physical_channels
}

/// Mirrors `transcode_audio_filters_init` (`audio.c:60-76`).
pub fn transcode_audio_filters_init(
    host: &mut dyn SoutAudioHost,
    cfg: &SoutFiltersConfig,
    dec_out: &AudioFormat,
    enc_in: &AudioFormat,
) -> VlcResult<Box<dyn AudioFilterChain>> {
    host.var_create("audio-time-stretch", VlcValue::Bool(false));
    host.var_create("audio-filter", VlcValue::String(String::new()));
    if let Some(filters) = &cfg.psz_filters {
        host.var_set("audio-filter", VlcValue::String(filters.clone()));
    }
    let res = host.create_audio_filters(dec_out, enc_in);
    host.var_destroy("audio-filter");
    host.var_destroy("audio-time-stretch");
    res
}

/// Mirrors `transcode_audio_init(p_stream, p_fmt, id)` (`audio.c:100-199`).
pub fn transcode_audio_init(
    host: &mut dyn SoutAudioHost,
    fmt: &EsFormat,
    id: &mut TranscodeAudioStream,
) -> VlcResult<()> {
    host.log(
        LogLevel::Debug,
        format!(
            "creating audio transcoding from fcc=`{}' to fcc=`{}'",
            fmt.i_codec, id.enc_cfg.i_codec
        ),
    );

    {
        let mut guard = id.fifo.lock();
        guard.queue.clear();
        guard.decoder_out.init(EsCategory::Audio, VlcFourcc(0));
    }
    id.b_transcode = true;

    if let Err(err) = id.decoder.load_module(&id.owner) {
        host.log(LogLevel::Error, "cannot find audio decoder".to_string());
        id.fifo.lock().decoder_out.clean();
        return Err(err);
    }

    if !id.decoder.is_loaded() {
        host.log(LogLevel::Error, "cannot find audio decoder".to_string());
        id.fifo.lock().decoder_out.clean();
        return Err(VlcError::NotFound("cannot find audio decoder".to_string()));
    }

    {
        let mut guard = id.fifo.lock();
        if guard.decoder_out.i_codec == VlcFourcc(0) {
            guard.decoder_out.clean();
            guard.decoder_out.copy_from(id.decoder.fmt_out());
        }

        // The decoder fmt_out can be uninitialized here (since it can initialize
        // asynchronously). Fix decoder_out with default values in that case.
        let dec_fmt_in_rate = id.decoder.fmt_in().audio.i_rate;
        let dec_fmt_in_chans = id.decoder.fmt_in().audio.i_physical_channels;
        let dec_fmt_out_codec = id.decoder.fmt_out().i_codec;

        guard.decoder_out.audio.i_format = first_valid_fourcc(
            guard.decoder_out.audio.i_format,
            dec_fmt_out_codec,
            VLC_CODEC_FL32,
        );
        guard.decoder_out.audio.i_rate = first_valid_u32(
            guard.decoder_out.audio.i_rate,
            dec_fmt_in_rate,
            DEFAULT_AUDIO_SAMPLE_RATE,
        );
        guard.decoder_out.audio.i_physical_channels = first_valid_u16(
            guard.decoder_out.audio.i_physical_channels,
            dec_fmt_in_chans,
            AOUT_CHANS_STEREO,
        );
        aout_format_prepare(&mut guard.decoder_out.audio);
    }

    let mut encoder_tested_fmt_in = EsFormat::default();
    {
        let guard = id.fifo.lock();
        encoder_tested_fmt_in.init(guard.decoder_out.i_cat, VlcFourcc(0));

        if let Err(err) = host.test_encoder(
            &id.enc_cfg,
            &guard.decoder_out,
            id.decoder.fmt_out().i_codec,
            &mut encoder_tested_fmt_in,
        ) {
            drop(guard);
            id.decoder.unload_module();
            id.fifo.lock().decoder_out.clean();
            encoder_tested_fmt_in.clean();
            return Err(err);
        }

        encoder_tested_fmt_in.set_meta_from(fmt);
    }

    let encoder = match host.create_encoder(&encoder_tested_fmt_in) {
        Ok(enc) => enc,
        Err(err) => {
            id.decoder.unload_module();
            id.fifo.lock().decoder_out.clean();
            encoder_tested_fmt_in.clean();
            return Err(err);
        }
    };

    id.encoder = Some(encoder);
    encoder_tested_fmt_in.clean();
    Ok(())
}

/// Mirrors `transcode_audio_clean(p_stream, id)` (`audio.c:201-211`).
pub fn transcode_audio_clean(id: &mut TranscodeAudioStream) {
    id.encoder = None;
    id.fifo.lock().decoder_out.clean();
    id.af_chain = None;
}

/// Mirrors `transcode_audio_process(p_stream, id, in, out)` (`audio.c:221-354`).
pub fn transcode_audio_process(
    host: &mut dyn SoutAudioHost,
    id: &mut TranscodeAudioStream,
    input: Option<&VlcFrame>,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    out.clear();

    id.decoder.decode(input, &id.owner)?;

    let mut audio_bufs = transcode_dequeue_all_audios(&id.fifo);
    let mut error = false;

    while let Some(mut audio_buf) = audio_bufs.pop_front() {
        if error {
            continue;
        }

        let (encoder_opened, decoder_out_audio, format_changed) = {
            let guard = id.fifo.lock();
            let opened = id
                .encoder
                .as_ref()
                .map(|enc| enc.is_opened())
                .unwrap_or(false);
            let changed =
                !transcode_audio_format_is_similar(&id.fmt_input_audio, &guard.decoder_out.audio);
            (opened, guard.decoder_out.audio.clone(), changed)
        };

        if !encoder_opened || format_changed {
            if !encoder_opened {
                if let Some(enc) = id.encoder.as_mut() {
                    if enc
                        .audio_configure(&id.enc_cfg, &decoder_out_audio, true)
                        .is_err()
                    {
                        error = true;
                        continue;
                    }
                    id.fmt_input_audio = decoder_out_audio.clone();
                } else {
                    error = true;
                    continue;
                }
            } else {
                host.log(
                    LogLevel::Info,
                    "Audio changed, trying to reinitialize filters".to_string(),
                );
                id.af_chain = None;
                id.fmt_input_audio = decoder_out_audio.clone();
            }

            if id.af_chain.is_none() {
                let enc_in_audio = id
                    .encoder
                    .as_ref()
                    .map(|enc| enc.format_in().audio.clone())
                    .unwrap_or_default();
                match transcode_audio_filters_init(
                    host,
                    &id.filters_cfg,
                    &decoder_out_audio,
                    &enc_in_audio,
                ) {
                    Ok(chain) => {
                        id.af_chain = Some(chain);
                    }
                    Err(_) => {
                        error = true;
                        continue;
                    }
                }
            }

            id.next_input_pts.init(decoder_out_audio.i_rate, 1);
            id.next_input_pts.set(audio_buf.pts);

            let still_unopened = id
                .encoder
                .as_ref()
                .map(|enc| !enc.is_opened())
                .unwrap_or(true);
            if still_unopened {
                if let Some(enc) = id.encoder.as_mut() {
                    if enc.open(&id.enc_cfg).is_err() {
                        error = true;
                        continue;
                    }
                } else {
                    error = true;
                    continue;
                }
            }

            if id.downstream_id.is_none() {
                if let Some(enc) = id.encoder.as_ref() {
                    id.downstream_id = host.add_downstream(
                        id.decoder.fmt_in(),
                        enc.format_out(),
                        id.es_id.as_deref(),
                    );
                }
            }

            if id.downstream_id.is_none() {
                host.log(
                    LogLevel::Error,
                    format!(
                        "cannot output transcoded stream {}",
                        id.enc_cfg.i_codec
                    ),
                );
                error = true;
                continue;
            }
        }

        if let Some(validate) = id.pf_drift_validate.as_mut() {
            let pts = id.next_input_pts.get();
            let mut drift = if audio_buf.pts != VLC_TICK_INVALID {
                audio_buf.pts - pts
            } else {
                0
            };

            if validate(drift).is_err() {
                id.next_input_pts.set(audio_buf.pts);
                drift = 0;
            }

            {
                let mut guard = id.fifo.lock();
                guard.i_drift = drift;
            }
            id.next_input_pts.increment(audio_buf.nb_samples);
        }

        audio_buf.dts = audio_buf.pts;

        let filtered = if let Some(chain) = id.af_chain.as_mut() {
            chain.play(audio_buf, 1.0)
        } else {
            Some(audio_buf)
        };

        if let Some(mut filtered_buf) = filtered {
            filtered_buf.dts = filtered_buf.pts;
            if let Some(enc) = id.encoder.as_mut() {
                if let Some(encoded_block) = enc.encode(&filtered_buf) {
                    out.push(encoded_block);
                }
            }
        }
    }

    let encoder_opened = id
        .encoder
        .as_ref()
        .map(|enc| enc.is_opened())
        .unwrap_or(false);
    if !error && input.is_none() && encoder_opened {
        if let Some(enc) = id.encoder.as_mut() {
            enc.drain(out)?;
        }
    }

    if error {
        Err(VlcError::Generic("audio transcoding failed".to_string()))
    } else {
        Ok(())
    }
}

/// Self-contained in-memory variable store helper for hosts implementing `SoutAudioHost`.
#[derive(Debug, Default)]
pub struct SoutVarStore {
    pub vars: HashMap<String, VlcValue>,
}

impl SoutVarStore {
    pub fn create(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }

    pub fn set(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }

    pub fn destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDecoder {
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        loaded: bool,
        emit_on_open: bool,
        switch_rate_on_second_decode: bool,
        decode_calls: u32,
    }

    impl MockDecoder {
        fn new(rate: u32, channels: u16, emit_on_open: bool) -> Self {
            let mut fmt_in = EsFormat::default();
            fmt_in.init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
            fmt_in.audio.i_rate = rate;
            fmt_in.audio.i_physical_channels = channels;
            fmt_in.psz_language = Some("eng".to_string());

            let mut fmt_out = EsFormat::default();
            fmt_out.init(EsCategory::Audio, VLC_CODEC_FL32);
            fmt_out.audio.i_rate = rate;
            fmt_out.audio.i_physical_channels = channels;

            Self {
                fmt_in,
                fmt_out,
                loaded: false,
                emit_on_open,
                switch_rate_on_second_decode: false,
                decode_calls: 0,
            }
        }
    }

    impl AudioDecoderBackend for MockDecoder {
        fn fmt_in(&self) -> &EsFormat {
            &self.fmt_in
        }

        fn fmt_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn fmt_out_mut(&mut self) -> &mut EsFormat {
            &mut self.fmt_out
        }

        fn load_module(&mut self, owner: &AudioDecoderOwner) -> VlcResult<()> {
            self.loaded = true;
            if self.emit_on_open {
                let mut fmt = self.fmt_out.clone();
                owner.audio_update_format(&mut fmt)?;
                self.fmt_out = fmt;
            }
            Ok(())
        }

        fn unload_module(&mut self) {
            self.loaded = false;
        }

        fn is_loaded(&self) -> bool {
            self.loaded
        }

        fn decode(&mut self, input: Option<&VlcFrame>, owner: &AudioDecoderOwner) -> VlcResult<()> {
            let Some(pkt) = input else {
                return Ok(());
            };
            self.decode_calls += 1;
            if self.switch_rate_on_second_decode && self.decode_calls == 2 {
                self.fmt_out.audio.i_rate = 44_100;
                let mut fmt = self.fmt_out.clone();
                owner.audio_update_format(&mut fmt)?;
            }
            let mut pcm = VlcFrame::new(pkt.data.clone());
            pcm.pts = pkt.pts;
            pcm.nb_samples = pkt.nb_samples;
            owner.queue_audio(pcm);
            Ok(())
        }
    }

    struct PassThroughFilterChain {
        played: Arc<Mutex<u32>>,
    }

    impl AudioFilterChain for PassThroughFilterChain {
        fn play(&mut self, frame: VlcFrame, _rate: f32) -> Option<VlcFrame> {
            *self.played.lock().unwrap() += 1;
            Some(frame)
        }
    }

    struct MockEncoder {
        opened: bool,
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        drained: bool,
    }

    impl MockEncoder {
        fn new(fmt_in: &EsFormat, codec_out: VlcFourcc) -> Self {
            let mut fmt_out = fmt_in.clone();
            fmt_out.i_codec = codec_out;
            Self {
                opened: false,
                fmt_in: fmt_in.clone(),
                fmt_out,
                drained: false,
            }
        }
    }

    impl TranscodeAudioEncoder for MockEncoder {
        fn is_opened(&self) -> bool {
            self.opened
        }

        fn audio_configure(
            &mut self,
            cfg: &TranscodeEncoderConfig,
            dec_out: &AudioFormat,
            _enforce: bool,
        ) -> VlcResult<()> {
            self.fmt_in.audio = dec_out.clone();
            self.fmt_out.i_codec = cfg.i_codec;
            Ok(())
        }

        fn open(&mut self, _cfg: &TranscodeEncoderConfig) -> VlcResult<()> {
            self.opened = true;
            Ok(())
        }

        fn format_in(&self) -> &EsFormat {
            &self.fmt_in
        }

        fn format_out(&self) -> &EsFormat {
            &self.fmt_out
        }

        fn encode(&mut self, frame: &VlcFrame) -> Option<VlcFrame> {
            let mut out = frame.clone();
            out.flags |= 1;
            Some(out)
        }

        fn drain(&mut self, out: &mut Vec<VlcFrame>) -> VlcResult<()> {
            self.drained = true;
            let mut eos = VlcFrame::new(Vec::new());
            eos.flags = 0xDEAD;
            out.push(eos);
            Ok(())
        }
    }

    struct MockHost {
        vars: SoutVarStore,
        logs: Vec<LogEntry>,
        filter_inits: u32,
        frames_filtered: Arc<Mutex<u32>>,
        downstream_added: u32,
        observed_filter_var: Option<String>,
    }

    impl MockHost {
        fn new() -> Self {
            Self {
                vars: SoutVarStore::default(),
                logs: Vec::new(),
                filter_inits: 0,
                frames_filtered: Arc::new(Mutex::new(0)),
                downstream_added: 0,
                observed_filter_var: None,
            }
        }
    }

    impl SoutAudioHost for MockHost {
        fn var_create(&mut self, name: &str, value: VlcValue) {
            self.vars.create(name, value);
        }

        fn var_set(&mut self, name: &str, value: VlcValue) {
            if name == "audio-filter" {
                if let VlcValue::String(ref s) = value {
                    self.observed_filter_var = Some(s.clone());
                }
            }
            self.vars.set(name, value);
        }

        fn var_destroy(&mut self, name: &str) {
            self.vars.destroy(name);
        }

        fn log(&mut self, level: LogLevel, message: String) {
            self.logs.push(LogEntry { level, message });
        }

        fn create_audio_filters(
            &mut self,
            _dec_out: &AudioFormat,
            _enc_in: &AudioFormat,
        ) -> VlcResult<Box<dyn AudioFilterChain>> {
            self.filter_inits += 1;
            Ok(Box::new(PassThroughFilterChain {
                played: self.frames_filtered.clone(),
            }))
        }

        fn test_encoder(
            &mut self,
            cfg: &TranscodeEncoderConfig,
            dec_out: &EsFormat,
            _codec_in: VlcFourcc,
            tested_fmt_in: &mut EsFormat,
        ) -> VlcResult<()> {
            tested_fmt_in.copy_from(dec_out);
            if cfg.audio.i_sample_rate != 0 {
                tested_fmt_in.audio.i_rate = cfg.audio.i_sample_rate;
            }
            Ok(())
        }

        fn create_encoder(
            &mut self,
            tested_fmt_in: &EsFormat,
        ) -> VlcResult<Box<dyn TranscodeAudioEncoder>> {
            Ok(Box::new(MockEncoder::new(
                tested_fmt_in,
                VlcFourcc::from_bytes(*b"opus"),
            )))
        }

        fn add_downstream(
            &mut self,
            _orig: &EsFormat,
            _current: &EsFormat,
            _es_id: Option<&str>,
        ) -> Option<u64> {
            self.downstream_added += 1;
            Some(42)
        }
    }

    #[test]
    fn format_prepare_and_first_valid_defaults() {
        let mut fmt = AudioFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            ..AudioFormat::default()
        };
        aout_format_prepare(&mut fmt);
        assert_eq!(fmt.i_channels, 2);
        assert_eq!(fmt.i_bitspersample, 32);
        assert_eq!(fmt.i_bytes_per_frame, 8);
        assert!(aout_fmt_linear(&fmt));

        assert_eq!(first_valid_u32(0, 0, DEFAULT_AUDIO_SAMPLE_RATE), 48_000);
        assert_eq!(first_valid_u32(0, 44_100, 48_000), 44_100);
        assert_eq!(
            first_valid_fourcc(VlcFourcc(0), VlcFourcc(0), VLC_CODEC_FL32),
            VLC_CODEC_FL32
        );
    }

    #[test]
    fn date_tick_tracks_exact_sample_increments() {
        let mut dt = DateTick::default();
        dt.init(48_000, 1);
        dt.set(VLC_TICK_0);
        // 480 samples at 48 kHz = 10 ms = 10_000 ticks
        let next = dt.increment(480);
        assert_eq!(next, VLC_TICK_0 + vlc_tick_from_ms(10));
        // 48_000 samples = 1 second
        let sec_later = dt.increment(48_000);
        assert_eq!(sec_later, VLC_TICK_0 + vlc_tick_from_ms(10) + vlc_tick_from_sec(1));
    }

    #[test]
    fn transcode_audio_init_process_reinit_and_drain() {
        let mut host = MockHost::new();
        let mut dec = MockDecoder::new(48_000, AOUT_CHANS_STEREO, false);
        dec.switch_rate_on_second_decode = true;

        let mut enc_cfg = TranscodeEncoderConfig::default();
        enc_cfg.i_codec = VlcFourcc::from_bytes(*b"opus");
        let filters_cfg = SoutFiltersConfig {
            psz_filters: Some("equalizer".to_string()),
        };

        let mut id = TranscodeAudioStream::new(
            Box::new(dec),
            filters_cfg,
            enc_cfg,
            Some("audio/0".to_string()),
        );
        id.pf_drift_validate = Some(Box::new(|drift| {
            if drift.abs() > vlc_tick_from_ms(100) {
                Err(VlcError::Generic("excessive drift".to_string()))
            } else {
                Ok(())
            }
        }));

        let input_fmt = id.decoder.fmt_in().clone();
        transcode_audio_init(&mut host, &input_fmt, &mut id).unwrap();
        assert!(id.b_transcode);
        assert!(id.encoder.is_some());

        let mut pkt1 = VlcFrame::new(vec![1, 2, 3, 4]);
        pkt1.pts = VLC_TICK_0 + vlc_tick_from_ms(20);
        pkt1.nb_samples = 960;

        let mut out = Vec::new();
        transcode_audio_process(&mut host, &mut id, Some(&pkt1), &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].dts, pkt1.pts);
        assert_eq!(id.downstream_id, Some(42));
        assert_eq!(host.filter_inits, 1);
        assert_eq!(host.observed_filter_var.as_deref(), Some("equalizer"));
        assert!(!host.vars.vars.contains_key("audio-filter"));
        assert!(!host.vars.vars.contains_key("audio-time-stretch"));

        // Second packet triggers sample-rate change and filter reinitialization.
        let mut pkt2 = VlcFrame::new(vec![5, 6, 7, 8]);
        pkt2.pts = pkt1.pts + vlc_tick_from_ms(20);
        pkt2.nb_samples = 960;
        transcode_audio_process(&mut host, &mut id, Some(&pkt2), &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(host.filter_inits, 2);
        assert_eq!(host.downstream_added, 1);

        // Null input drains the opened encoder.
        transcode_audio_process(&mut host, &mut id, None, &mut out).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].flags, 0xDEAD);

        transcode_audio_clean(&mut id);
        assert!(id.encoder.is_none());
        assert!(id.af_chain.is_none());
    }

    #[test]
    fn audio_update_format_rejects_non_linear_codec() {
        let fifo = SharedAudioFifo::new();
        let owner = AudioDecoderOwner::new(fifo.clone());
        let mut non_linear = EsFormat::default();
        non_linear.init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));

        let res = owner.audio_update_format(&mut non_linear);
        assert!(res.is_err());
        assert_eq!(fifo.lock().decoder_out.i_codec, VlcFourcc(0));
    }
}
