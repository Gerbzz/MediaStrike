//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/encoder/audio.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/transcode/encoder/audio.c` (and accompanying definitions from
//!   `encoder.h`, `encoder_priv.h`, `include/vlc_es.h`, `include/vlc_aout.h`, `include/vlc_codec.h`).
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN; 2018 VideoLabs, VideoLAN and VLC authors.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::Arc;

use crate::prelude::*;

/// Bitmask type for physical audio channel layouts (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

// ECMA-407 / IEC 62574 audio channel flags from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: VlcChannelMask = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Channel-count to physical channel mask mapping (`pi_channels_maps` in `audio.c`).
pub const PI_CHANNELS_MAPS: [VlcChannelMask; 10] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_2_1,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

// Core audio FourCC constants (`include/vlc_fourcc.h`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

/// Elementary stream format description (`es_format_t`) specialized for audio transcoding.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut fmt = Self {
            cat,
            codec,
            bitrate: 0,
            language: None,
            audio: AudioFormat::default(),
        };
        if cat == EsCategory::Audio {
            fmt.audio.format = codec;
        }
        fmt
    }

    /// Releases owned fields and resets the format (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.cat = EsCategory::Unknown;
        self.codec = VlcFourcc(0);
        self.bitrate = 0;
        self.language = None;
        self.audio = AudioFormat::default();
    }
}

/// Key/value option entry representing a `config_chain_t` node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

/// Chain of encoder module options (`config_chain_t`).
pub type ConfigChain = Vec<ConfigChainEntry>;

/// Audio-specific fields of `transcode_encoder_config_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranscodeAudioConfig {
    pub bitrate: u32,
    pub sample_rate: u32,
    pub channels: u32,
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranscodeEncoderConfig {
    pub codec: VlcFourcc,
    pub name: Option<String>,
    pub lang: Option<String>,
    pub config_chain: ConfigChain,
    pub audio: TranscodeAudioConfig,
}

/// Trait representing `struct vlc_encoder_operations` for audio encoders.
pub trait AudioEncoderOps: Send {
    /// Encodes one audio block, or drains buffered frames when `block` is `None`.
    fn encode_audio(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame>;

    /// Optional teardown hook (`ops->close`).
    fn close(&mut self) {}
}

/// Module probe interface backing `module_need(..., "audio encoder", name, strict)`.
pub trait AudioModuleLoader: Send + Sync {
    /// Probes for an audio encoder module matching `name` (or any compatible encoder when `None`).
    ///
    /// Implementations may inspect and negotiate `encoder.fmt_in` / `encoder.fmt_out` before
    /// returning the resolved module name and operations handle.
    fn load_audio_encoder(
        &self,
        encoder: &mut Encoder,
        name: Option<&str>,
        strict: bool,
    ) -> Option<(String, Box<dyn AudioEncoderOps>)>;
}

/// Core VLC encoder state (`encoder_t`).
pub struct Encoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub cfg: ConfigChain,
    pub module_name: Option<String>,
    pub ops: Option<Box<dyn AudioEncoderOps>>,
    pub module_loader: Option<Arc<dyn AudioModuleLoader>>,
    pub last_error: Option<String>,
}

impl Default for Encoder {
    fn default() -> Self {
        Self {
            fmt_in: EsFormat::default(),
            fmt_out: EsFormat::default(),
            cfg: Vec::new(),
            module_name: None,
            ops: None,
            module_loader: None,
            last_error: None,
        }
    }
}

impl Encoder {
    /// Creates an encoder instance with an optional audio module loader.
    pub fn new(module_loader: Option<Arc<dyn AudioModuleLoader>>) -> Self {
        Self {
            module_loader,
            ..Self::default()
        }
    }
}

/// Transcoding encoder wrapper (`struct transcode_encoder_t`).
#[derive(Default)]
pub struct TranscodeEncoder {
    pub encoder: Encoder,
    pub buffers: Vec<VlcFrame>,
    pub threaded: bool,
    pub abort: bool,
}

impl TranscodeEncoder {
    /// Creates a new `TranscodeEncoder` wrapping `encoder`.
    pub fn new(encoder: Encoder) -> Self {
        Self {
            encoder,
            buffers: Vec::new(),
            threaded: false,
            abort: false,
        }
    }
}

/// Maps known FourCC aliases to canonical codec identifiers (`vlc_fourcc_GetCodec`).
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    if cat != EsCategory::Audio {
        return fourcc;
    }

    let raw = fourcc.to_bytes();
    match &raw {
        // Common MPEG audio aliases -> `mpga`
        b"mp3 " | b"MP3 " | b".mp3" | b"LAME" => VLC_CODEC_MPGA,
        // Common AAC aliases -> `mp4a`
        b"aac " | b"AAC " | b"MP4A" => VLC_CODEC_MP4A,
        // AC-3 aliases -> `a52 `
        b"ac3 " | b"AC3 " | b"ac-3" => VLC_CODEC_A52,
        // Vorbis / Opus / FLAC aliases
        b"VORB" => VLC_CODEC_VORBIS,
        b"opus" => VLC_CODEC_OPUS,
        b"FLAC" => VLC_CODEC_FLAC,
        // Native-endian aliases
        b"s16n" => VLC_CODEC_S16N,
        b"fl32" => VLC_CODEC_FL32,
        // PCM aliases
        b"raw " => VLC_CODEC_U8,
        b"twos" => VLC_CODEC_S16B,
        b"sowt" => VLC_CODEC_S16L,
        _ => fourcc,
    }
}

/// Returns bits per sample for linear / companded PCM FourCCs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    let codec = vlc_fourcc_get_codec(EsCategory::Audio, format);
    if codec == VLC_CODEC_U8
        || codec == VLC_CODEC_S8
        || codec == VLC_CODEC_ALAW
        || codec == VLC_CODEC_MULAW
    {
        8
    } else if codec == VLC_CODEC_U16L
        || codec == VLC_CODEC_S16L
        || codec == VLC_CODEC_U16B
        || codec == VLC_CODEC_S16B
    {
        16
    } else if codec == VLC_CODEC_U24L
        || codec == VLC_CODEC_S24L
        || codec == VLC_CODEC_U24B
        || codec == VLC_CODEC_S24B
    {
        24
    } else if codec == VLC_CODEC_S24L32
        || codec == VLC_CODEC_S24B32
        || codec == VLC_CODEC_U32L
        || codec == VLC_CODEC_U32B
        || codec == VLC_CODEC_S32L
        || codec == VLC_CODEC_S32B
        || codec == VLC_CODEC_F32L
        || codec == VLC_CODEC_F32B
    {
        32
    } else if codec == VLC_CODEC_F64L || codec == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

/// Computes derived channel count, bits/sample, bytes/frame, and frame length (`aout_FormatPrepare`).
pub fn aout_format_prepare(format: &mut AudioFormat) {
    let ch = format.physical_channels.count_ones() as u8;
    if ch > 0 {
        format.channels = ch;
    }
    format.bits_per_sample = aout_bits_per_sample(format.format);
    if format.bits_per_sample > 0 {
        format.bytes_per_frame = (format.bits_per_sample / 8) * u32::from(format.channels);
        format.frame_length = 1;
    }
}

/// Probes and attaches a matching audio encoder module (`module_need`).
fn module_need_audio_encoder(encoder: &mut Encoder, name: Option<&str>, strict: bool) -> bool {
    let Some(loader) = encoder.module_loader.clone() else {
        return false;
    };
    if let Some((mod_name, ops)) = loader.load_audio_encoder(encoder, name, strict) {
        encoder.module_name = Some(mod_name);
        encoder.ops = Some(ops);
        true
    } else {
        false
    }
}

/// Destroys encoder module state (`vlc_encoder_Destroy`).
pub fn vlc_encoder_destroy(encoder: &mut Encoder) {
    if let Some(mut ops) = encoder.ops.take() {
        ops.close();
    }
    encoder.module_name = None;
    encoder.fmt_in.clean();
    encoder.fmt_out.clean();
}

/// Invokes the loaded audio encoder (`vlc_encoder_EncodeAudio`).
pub fn vlc_encoder_encode_audio(
    encoder: &mut Encoder,
    audio: Option<VlcFrame>,
) -> Option<VlcFrame> {
    if encoder.fmt_in.cat != EsCategory::Audio {
        return None;
    }
    encoder.ops.as_mut()?.encode_audio(audio)
}

/// Opens the audio encoder module (`transcode_encoder_audio_open`).
pub fn transcode_encoder_audio_open(
    enc: &mut TranscodeEncoder,
    cfg: &TranscodeEncoderConfig,
) -> VlcResult<()> {
    enc.encoder.cfg = cfg.config_chain.clone();
    enc.encoder.fmt_out.codec = cfg.codec;
    enc.encoder.ops = None;
    enc.encoder.module_name = None;

    if module_need_audio_encoder(&mut enc.encoder, cfg.name.as_deref(), true) {
        if enc.encoder.ops.is_none() {
            return Err(VlcError::Generic(
                "audio encoder module loaded without ops".to_string(),
            ));
        }
        enc.encoder.fmt_out.codec =
            vlc_fourcc_get_codec(EsCategory::Audio, enc.encoder.fmt_out.codec);
        Ok(())
    } else {
        Err(VlcError::NotFound(format!(
            "audio encoder module not found (name={:?}, codec={})",
            cfg.name, cfg.codec
        )))
    }
}

/// Configures input and output audio formats on `enc` (`encoder_audio_configure`).
fn encoder_audio_configure(
    cfg: &TranscodeEncoderConfig,
    dec_out: &AudioFormat,
    enc: &mut Encoder,
    keep_fmtin: bool,
) -> VlcResult<()> {
    enc.cfg = cfg.config_chain.clone();

    if let Some(lang) = cfg.lang.as_ref() {
        enc.fmt_in.language = Some(lang.clone());
        enc.fmt_out.language = Some(lang.clone());
    }

    // Complete destination format.
    enc.fmt_out.codec = cfg.codec;
    enc.fmt_out.audio.format = cfg.codec;
    enc.fmt_out.bitrate = cfg.audio.bitrate;
    enc.fmt_out.audio.rate = if cfg.audio.sample_rate != 0 {
        cfg.audio.sample_rate
    } else {
        dec_out.rate
    };
    enc.fmt_out.audio.bits_per_sample = dec_out.bits_per_sample;
    enc.fmt_out.audio.channels = if cfg.audio.channels != 0 {
        cfg.audio.channels.min(u8::MAX as u32) as u8
    } else {
        dec_out.channels
    };

    aout_format_prepare(&mut enc.fmt_out.audio);

    if enc.fmt_out.audio.channels == 0 {
        return Err(VlcError::InvalidArg(
            "audio encoder output channel count must be greater than zero".to_string(),
        ));
    }

    let max_idx = PI_CHANNELS_MAPS.len() - 1;
    let clamped_channels = usize::from(enc.fmt_out.audio.channels).min(max_idx);
    enc.fmt_out.audio.channels = clamped_channels as u8;
    enc.fmt_out.audio.physical_channels = PI_CHANNELS_MAPS[clamped_channels];

    if keep_fmtin {
        // Tested/wanted decoder fmt_in already determined.
        return Ok(());
    }

    // Initialization of encoder input format structures.
    enc.fmt_in.codec = dec_out.format;
    enc.fmt_in.audio.format = dec_out.format;
    enc.fmt_in.audio.rate = enc.fmt_out.audio.rate;
    enc.fmt_in.audio.physical_channels = enc.fmt_out.audio.physical_channels;
    aout_format_prepare(&mut enc.fmt_in.audio);

    // Fix input format.
    enc.fmt_in.audio.format = enc.fmt_in.codec;
    if enc.fmt_in.audio.physical_channels == 0 {
        let idx = usize::from(enc.fmt_in.audio.channels);
        if idx < PI_CHANNELS_MAPS.len() {
            enc.fmt_in.audio.physical_channels = PI_CHANNELS_MAPS[idx];
        }
    }
    aout_format_prepare(&mut enc.fmt_in.audio);

    Ok(())
}

/// Public wrapper for configuring audio encoder formats (`transcode_encoder_audio_configure`).
pub fn transcode_encoder_audio_configure(
    cfg: &TranscodeEncoderConfig,
    dec_out: &AudioFormat,
    enc: &mut TranscodeEncoder,
    keep_fmtin: bool,
) -> VlcResult<()> {
    encoder_audio_configure(cfg, dec_out, &mut enc.encoder, keep_fmtin)
}

/// Probes an audio encoder with the given candidate input codec (`transcode_encoder_audio_test`).
pub fn transcode_encoder_audio_test(
    encoder: &mut Encoder,
    cfg: &TranscodeEncoderConfig,
    dec_out: &EsFormat,
    codec_in: VlcFourcc,
    enc_wanted_in: &mut EsFormat,
) -> VlcResult<()> {
    encoder.cfg = cfg.config_chain.clone();
    encoder.ops = None;
    encoder.module_name = None;
    encoder.last_error = None;

    encoder.fmt_in = EsFormat::init(EsCategory::Audio, codec_in);
    encoder.fmt_in.audio = dec_out.audio.clone();
    encoder.fmt_out = EsFormat::init(EsCategory::Audio, cfg.codec);

    if let Err(err) = encoder_audio_configure(cfg, &dec_out.audio, encoder, false) {
        encoder.fmt_in.clean();
        encoder.fmt_out.clean();
        return Err(err);
    }

    encoder.fmt_in.audio.format = codec_in;

    if encoder.fmt_out.audio.channels == 0 {
        encoder.fmt_out.audio.channels = 2;
        encoder.fmt_out.audio.physical_channels = AOUT_CHANS_STEREO;
    }

    let loaded = module_need_audio_encoder(encoder, cfg.name.as_deref(), true);
    if !loaded {
        encoder.last_error = Some(format!(
            "cannot find audio encoder (module:{} fourcc:{}). Take a look few lines earlier to see possible reason.",
            cfg.name.as_deref().unwrap_or("any"),
            cfg.codec
        ));
    }

    encoder.fmt_in.audio.format = encoder.fmt_in.codec;
    aout_format_prepare(&mut encoder.fmt_in.audio);

    // Copy our requested input format.
    *enc_wanted_in = encoder.fmt_in.clone();

    vlc_encoder_destroy(encoder);

    if loaded {
        Ok(())
    } else {
        Err(VlcError::NotFound(format!(
            "cannot find audio encoder (module:{}, fourcc:{})",
            cfg.name.as_deref().unwrap_or("any"),
            cfg.codec
        )))
    }
}

/// Encodes one audio block (`transcode_encoder_audio_encode`).
pub fn transcode_encoder_audio_encode(
    enc: &mut TranscodeEncoder,
    block: Option<VlcFrame>,
) -> Option<VlcFrame> {
    vlc_encoder_encode_audio(&mut enc.encoder, block)
}

/// Drains all remaining audio frames from the encoder into `out` (`transcode_encoder_audio_drain`).
pub fn transcode_encoder_audio_drain(
    enc: &mut TranscodeEncoder,
    out: &mut Vec<VlcFrame>,
) -> VlcResult<()> {
    if enc.encoder.fmt_in.cat != EsCategory::Audio || enc.encoder.ops.is_none() {
        return Err(VlcError::InvalidArg(
            "audio encoder is not opened for Audio ES".to_string(),
        ));
    }
    while let Some(block) = transcode_encoder_audio_encode(enc, None) {
        out.push(block);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct DummyPcmToMpgaOps {
        buffered: VecDeque<VlcFrame>,
        closed: Arc<AtomicBool>,
    }

    impl AudioEncoderOps for DummyPcmToMpgaOps {
        fn encode_audio(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
            match block {
                Some(mut frame) => {
                    frame.flags |= 0x1;
                    self.buffered.push_back(frame.clone());
                    Some(frame)
                }
                None => self.buffered.pop_front(),
            }
        }

        fn close(&mut self) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct TestLoader {
        force_input_codec: Option<VlcFourcc>,
        reject: bool,
        closed_flag: Arc<AtomicBool>,
    }

    impl AudioModuleLoader for TestLoader {
        fn load_audio_encoder(
            &self,
            encoder: &mut Encoder,
            name: Option<&str>,
            _strict: bool,
        ) -> Option<(String, Box<dyn AudioEncoderOps>)> {
            if self.reject {
                return None;
            }
            if let Some(requested_in) = self.force_input_codec {
                encoder.fmt_in.codec = requested_in;
            }
            Some((
                name.unwrap_or("dummy_audio_enc").to_string(),
                Box::new(DummyPcmToMpgaOps {
                    buffered: VecDeque::new(),
                    closed: Arc::clone(&self.closed_flag),
                }),
            ))
        }
    }

    #[test]
    fn configure_maps_channels_and_respects_keep_fmtin() {
        let dec_out = AudioFormat {
            format: VLC_CODEC_S16L,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1,
            channels: 6,
            bits_per_sample: 16,
            ..AudioFormat::default()
        };
        let cfg = TranscodeEncoderConfig {
            codec: VLC_CODEC_MP4A,
            name: Some("aac".to_string()),
            lang: Some("eng".to_string()),
            config_chain: vec![ConfigChainEntry {
                name: "ab".to_string(),
                value: Some("192".to_string()),
            }],
            audio: TranscodeAudioConfig {
                bitrate: 192_000,
                sample_rate: 44_100,
                channels: 12, // exceeds PI_CHANNELS_MAPS -> clamped to 9 (8.1)
            },
        };

        let mut enc = TranscodeEncoder::new(Encoder::default());
        enc.encoder.fmt_in = EsFormat::init(EsCategory::Audio, VLC_CODEC_FL32);
        enc.encoder.fmt_out = EsFormat::init(EsCategory::Audio, VLC_CODEC_MP4A);

        transcode_encoder_audio_configure(&cfg, &dec_out, &mut enc, true).unwrap();
        assert_eq!(enc.encoder.fmt_out.audio.channels, 9);
        assert_eq!(enc.encoder.fmt_out.audio.physical_channels, AOUT_CHANS_8_1);
        assert_eq!(enc.encoder.fmt_out.audio.rate, 44_100);
        assert_eq!(enc.encoder.fmt_in.language.as_deref(), Some("eng"));
        // keep_fmtin=true must preserve existing fmt_in.codec
        assert_eq!(enc.encoder.fmt_in.codec, VLC_CODEC_FL32);

        transcode_encoder_audio_configure(&cfg, &dec_out, &mut enc, false).unwrap();
        assert_eq!(enc.encoder.fmt_in.codec, VLC_CODEC_S16L);
        assert_eq!(enc.encoder.fmt_in.audio.bits_per_sample, 16);
        assert_eq!(enc.encoder.fmt_in.audio.bytes_per_frame, 18); // 2 bytes * 9 ch
        assert_eq!(enc.encoder.fmt_in.audio.frame_length, 1);
    }

    #[test]
    fn open_normalizes_fourcc_and_drain_collects_frames() {
        let loader = Arc::new(TestLoader {
            force_input_codec: None,
            reject: false,
            closed_flag: Arc::new(AtomicBool::new(false)),
        });
        let mut enc = TranscodeEncoder::new(Encoder::new(Some(loader)));
        enc.encoder.fmt_in = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16L);

        let cfg = TranscodeEncoderConfig {
            codec: VlcFourcc::from_bytes(*b"mp3 "),
            name: Some("twolame".to_string()),
            ..TranscodeEncoderConfig::default()
        };

        transcode_encoder_audio_open(&mut enc, &cfg).unwrap();
        assert_eq!(enc.encoder.fmt_out.codec, VLC_CODEC_MPGA);

        let f1 = transcode_encoder_audio_encode(&mut enc, Some(VlcFrame::new(vec![1, 2, 3, 4])));
        assert!(f1.is_some());
        let f2 = transcode_encoder_audio_encode(&mut enc, Some(VlcFrame::new(vec![5, 6, 7, 8])));
        assert!(f2.is_some());

        let mut drained = Vec::new();
        transcode_encoder_audio_drain(&mut enc, &mut drained).unwrap();
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0].data, vec![1, 2, 3, 4]);
        assert_eq!(drained[1].data, vec![5, 6, 7, 8]);
    }

    #[test]
    fn test_audio_negotiates_input_format_and_reports_missing_module() {
        let mut dec_out = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16L);
        dec_out.audio.rate = 48_000;
        dec_out.audio.channels = 2;
        dec_out.audio.physical_channels = AOUT_CHANS_STEREO;
        aout_format_prepare(&mut dec_out.audio);

        let cfg = TranscodeEncoderConfig {
            codec: VLC_CODEC_OPUS,
            name: Some("opus".to_string()),
            ..TranscodeEncoderConfig::default()
        };

        let closed_flag = Arc::new(AtomicBool::new(false));
        let ok_loader = Arc::new(TestLoader {
            force_input_codec: Some(VlcFourcc::from_bytes(*b"fl32")),
            reject: false,
            closed_flag: Arc::clone(&closed_flag),
        });
        let mut encoder = Encoder::new(Some(ok_loader));
        let mut wanted_in = EsFormat::default();
        transcode_encoder_audio_test(&mut encoder, &cfg, &dec_out, VLC_CODEC_S16L, &mut wanted_in)
            .unwrap();
        assert_eq!(wanted_in.audio.format, VlcFourcc::from_bytes(*b"fl32"));
        assert_eq!(wanted_in.audio.bits_per_sample, 32);
        assert_eq!(wanted_in.audio.bytes_per_frame, 8);
        assert!(encoder.ops.is_none());
        assert!(closed_flag.load(Ordering::SeqCst));

        let fail_loader = Arc::new(TestLoader {
            force_input_codec: None,
            reject: true,
            closed_flag: Arc::new(AtomicBool::new(false)),
        });
        let mut failing_encoder = Encoder::new(Some(fail_loader));
        let mut wanted_fail = EsFormat::default();
        let res = transcode_encoder_audio_test(
            &mut failing_encoder,
            &cfg,
            &dec_out,
            VLC_CODEC_S16L,
            &mut wanted_fail,
        );
        assert!(matches!(res, Err(VlcError::NotFound(_))));
        assert!(failing_encoder
            .last_error
            .as_deref()
            .unwrap_or("")
            .contains("cannot find audio encoder"));
    }
}
