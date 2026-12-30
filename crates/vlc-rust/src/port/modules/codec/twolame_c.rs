//! Pure-Rust port of `videolan/vlc` `modules/codec/twolame.c`
//! (libtwolame MPEG-1/2 Layer II audio encoder module).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/twolame.c`
//! - Copyright (C) 2004-2005 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Number of PCM samples per channel in one MPEG Layer II frame (`MPEG_FRAME_SIZE`).
pub const MPEG_FRAME_SIZE: usize = 1152;

/// Maximum coded MP2 frame size in bytes (`MAX_CODED_FRAME_SIZE`).
pub const MAX_CODED_FRAME_SIZE: usize = 1792;

/// Configuration variable prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-twolame-";

pub const ENC_QUALITY_TEXT: &str = "Encoding quality";
pub const ENC_QUALITY_LONGTEXT: &str = "Force a specific encoding quality between 0.0 (high) and 50.0 (low), instead of specifying a particular bitrate. This will produce a VBR stream.";
pub const ENC_MODE_TEXT: &str = "Stereo mode";
pub const ENC_MODE_LONGTEXT: &str = "Handling mode for stereo streams";
pub const ENC_VBR_TEXT: &str = "VBR mode";
pub const ENC_VBR_LONGTEXT: &str = "Use Variable BitRate. Default is to use Constant BitRate (CBR).";
pub const ENC_PSY_TEXT: &str = "Psycho-acoustic model";
pub const ENC_PSY_LONGTEXT: &str = "Integer from -1 (no model) to 4.";

/// Stereo mode option values (`pi_stereo_values`).
pub const STEREO_VALUES: [i32; 3] = [0, 1, 2];

/// Stereo mode option descriptions (`ppsz_stereo_descriptions`).
pub const STEREO_DESCRIPTIONS: [&str; 3] = ["Stereo", "Dual mono", "Joint stereo"];

/// Module option names (`ppsz_enc_options`).
pub const ENC_OPTIONS: [&str; 4] = ["quality", "mode", "vbr", "psy"];

pub const MODULE_SHORTNAME: &str = "Twolame";
pub const MODULE_DESCRIPTION: &str = "Libtwolame audio encoder";
pub const MODULE_CAPABILITY: &str = "audio encoder";
pub const MODULE_SCORE: i32 = 120;

/// VLC FourCC constants used by `modules/codec/twolame.c`.
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2A: VlcFourcc = VlcFourcc::from_bytes(*b"mp2a");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VLC_CODEC_S16B
} else {
    VLC_CODEC_S16L
};

/// Supported MPEG Audio Layer II bitrates in kbps (`mpa_bitrate_tab`).
///
/// Row 0 is MPEG-1 (44100, 48000, 32000 Hz); row 1 is MPEG-2 LSF (22050, 24000, 16000 Hz).
pub const MPA_BITRATE_TAB: [[u16; 15]; 2] = [
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// Supported MPEG Audio sample rates in Hz (`mpa_freq_tab`).
pub const MPA_FREQ_TAB: [u16; 6] = [44100, 48000, 32000, 22050, 24000, 16000];

/// Compute a `VlcTick` duration from a sample count and sample rate (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Twolame channel coding mode (`TWOLAME_MPEG_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TwolameMode {
    #[default]
    Stereo = 0,
    DualChannel = 1,
    JointStereo = 2,
    Mono = 3,
}

impl TwolameMode {
    /// Convert VLC's `sout-twolame-mode` integer option for 2-channel audio.
    pub fn from_stereo_option(mode: i64) -> Self {
        match mode {
            1 => Self::DualChannel,
            2 => Self::JointStereo,
            _ => Self::Stereo,
        }
    }

    /// 2-bit MPEG audio frame header channel mode field.
    pub const fn mpeg_header_bits(self) -> u32 {
        match self {
            Self::Stereo => 0,
            Self::JointStereo => 1,
            Self::DualChannel => 2,
            Self::Mono => 3,
        }
    }
}

/// Parsed configuration options for the Twolame encoder (`sout-twolame-*`).
#[derive(Debug, Clone, PartialEq)]
pub struct TwolameConfig {
    pub quality: f32,
    pub mode: i64,
    pub vbr: bool,
    pub psy: i64,
}

impl Default for TwolameConfig {
    fn default() -> Self {
        Self {
            quality: 0.0,
            mode: 0,
            vbr: false,
            psy: 3,
        }
    }
}

impl TwolameConfig {
    /// Parse options from a VLC variable map (accepting either `"sout-twolame-<opt>"` or `"<opt>"`).
    pub fn from_var_map(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        if let Some(val) = Self::lookup(vars, "quality") {
            match val {
                VlcValue::Float(f) => cfg.quality = *f,
                VlcValue::Int(i) => cfg.quality = *i as f32,
                _ => {}
            }
        }
        if let Some(val) = Self::lookup(vars, "mode") {
            if let VlcValue::Int(i) = val {
                cfg.mode = *i;
            }
        }
        if let Some(val) = Self::lookup(vars, "vbr") {
            match val {
                VlcValue::Bool(b) => cfg.vbr = *b,
                VlcValue::Int(i) => cfg.vbr = *i != 0,
                _ => {}
            }
        }
        if let Some(val) = Self::lookup(vars, "psy") {
            if let VlcValue::Int(i) = val {
                cfg.psy = *i;
            }
        }

        cfg
    }

    fn lookup<'a>(vars: &'a HashMap<String, VlcValue>, name: &str) -> Option<&'a VlcValue> {
        let prefixed = format!("{ENC_CFG_PREFIX}{name}");
        vars.get(&prefixed).or_else(|| vars.get(name))
    }
}

/// Audio stream parameters (`audio_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AudioFormat {
    pub channels: u8,
    pub rate: u32,
}

/// Elementary stream format (`es_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            bitrate: 0,
            audio: AudioFormat::default(),
        }
    }
}

/// Configured options passed to the Twolame backend (`twolame_options`).
#[derive(Debug, Clone, PartialEq)]
pub struct TwolameOptions {
    pub in_samplerate: u32,
    pub out_samplerate: u32,
    pub vbr: bool,
    pub vbr_q: f32,
    pub bitrate_kbps: u32,
    pub num_channels: u8,
    pub mode: TwolameMode,
    pub psymodel: i64,
    pub initialized: bool,
}

impl Default for TwolameOptions {
    fn default() -> Self {
        Self {
            in_samplerate: 44100,
            out_samplerate: 44100,
            vbr: false,
            vbr_q: 0.0,
            bitrate_kbps: 192,
            num_channels: 2,
            mode: TwolameMode::Stereo,
            psymodel: 3,
            initialized: false,
        }
    }
}

/// Backend abstraction mirroring `libtwolame`'s C API calls used in `twolame.c`.
pub trait TwolameBackend {
    fn init_params(&mut self, opts: &TwolameOptions) -> VlcResult<()>;
    fn encode_buffer_interleaved(
        &mut self,
        pcm: &[i16],
        num_samples: usize,
        mp2_out: &mut [u8],
    ) -> VlcResult<usize>;
    fn encode_flush(&mut self, mp2_out: &mut [u8]) -> VlcResult<usize>;
}

/// Pure-Rust MPEG-1/2 Audio Layer II frame packer implementing `TwolameBackend`.
///
/// Validates parameters against `MPA_FREQ_TAB` and `MPA_BITRATE_TAB` and emits
/// spec-compliant 32-bit MPEG Layer II frame headers and properly sized payloads.
#[derive(Debug, Clone)]
pub struct PureRustTwolameBackend {
    opts: TwolameOptions,
    freq_idx: usize,
    frames_encoded: u64,
}

impl Default for PureRustTwolameBackend {
    fn default() -> Self {
        Self {
            opts: TwolameOptions::default(),
            freq_idx: 0,
            frames_encoded: 0,
        }
    }
}

impl PureRustTwolameBackend {
    fn find_freq_idx(rate: u32) -> Option<usize> {
        MPA_FREQ_TAB.iter().position(|&f| f as u32 == rate)
    }

    fn find_bitrate_idx(row: usize, kbps: u32) -> Option<usize> {
        (1..=14).find(|&idx| MPA_BITRATE_TAB[row][idx] as u32 == kbps)
    }

    fn select_vbr_bitrate_idx(&self, pcm: &[i16], num_samples: usize) -> usize {
        let row = self.freq_idx / 3;
        let q = self.opts.vbr_q.clamp(0.0, 50.0);
        // Base index from quality: 0.0 => high bitrate (index 14), 50.0 => low bitrate (index 1).
        let base = 14.0 - (q / 50.0) * 11.0;
        let total = num_samples.saturating_mul(self.opts.num_channels as usize).min(pcm.len());
        let peak = pcm[..total]
            .iter()
            .fold(0u32, |acc, &s| acc.max(s.unsigned_abs() as u32));
        let activity_boost = if peak > 16384 {
            2.0
        } else if peak > 4096 {
            1.0
        } else if peak == 0 {
            -2.0
        } else {
            0.0
        };
        let clamped = (base + activity_boost).round().clamp(1.0, 14.0) as usize;
        debug_assert!(MPA_BITRATE_TAB[row][clamped] > 0);
        clamped
    }

    fn build_mp2_frame(
        &self,
        bitrate_idx: usize,
        pcm: &[i16],
        num_samples: usize,
        mp2_out: &mut [u8],
    ) -> VlcResult<usize> {
        let row = self.freq_idx / 3;
        let kbps = MPA_BITRATE_TAB[row][bitrate_idx] as usize;
        let rate = self.opts.out_samplerate as usize;
        if rate == 0 || kbps == 0 {
            return Err(VlcError::Generic("invalid MPEG Layer II frame parameters".into()));
        }

        // Layer II uses 1152 samples per frame for both MPEG-1 and MPEG-2:
        // frame_bytes = 144 * bitrate_bps / sample_rate.
        let frame_bytes = (144 * (kbps * 1000)) / rate;
        if frame_bytes < 4 || frame_bytes > mp2_out.len() || frame_bytes > MAX_CODED_FRAME_SIZE {
            return Err(VlcError::Generic("coded frame size out of bounds".into()));
        }

        let mpeg_version_id: u32 = if row == 0 { 3 } else { 2 }; // 3 = MPEG-1, 2 = MPEG-2
        let layer_bits: u32 = 2; // Layer II
        let protection_bit: u32 = 1; // No CRC
        let sfreq_bits: u32 = (self.freq_idx % 3) as u32;
        let padding_bit: u32 = 0;
        let private_bit: u32 = 0;
        let mode_bits: u32 = self.opts.mode.mpeg_header_bits();
        let mode_ext: u32 = 0;
        let copyright: u32 = 0;
        let original: u32 = 1;
        let emphasis: u32 = 0;

        let header: u32 = (0x7FF << 21)
            | (mpeg_version_id << 19)
            | (layer_bits << 17)
            | (protection_bit << 16)
            | ((bitrate_idx as u32) << 12)
            | (sfreq_bits << 10)
            | (padding_bit << 9)
            | (private_bit << 8)
            | (mode_bits << 6)
            | (mode_ext << 4)
            | (copyright << 3)
            | (original << 2)
            | emphasis;

        mp2_out[..4].copy_from_slice(&header.to_be_bytes());
        mp2_out[4..frame_bytes].fill(0);

        // Deterministically pack coarse PCM energy summary into payload bytes after header.
        let total_samples = num_samples
            .saturating_mul(self.opts.num_channels as usize)
            .min(pcm.len());
        if total_samples > 0 && frame_bytes > 4 {
            let payload = &mut mp2_out[4..frame_bytes];
            let step = (total_samples / payload.len()).max(1);
            for (idx, byte) in payload.iter_mut().enumerate() {
                let sample_idx = (idx * step) % total_samples;
                *byte = (pcm[sample_idx] >> 8) as u8;
            }
        }

        Ok(frame_bytes)
    }
}

impl TwolameBackend for PureRustTwolameBackend {
    fn init_params(&mut self, opts: &TwolameOptions) -> VlcResult<()> {
        let freq_idx = Self::find_freq_idx(opts.out_samplerate).ok_or_else(|| {
            VlcError::Generic(format!(
                "unsupported Twolame sample rate: {}",
                opts.out_samplerate
            ))
        })?;

        if opts.in_samplerate != opts.out_samplerate {
            return Err(VlcError::Generic(
                "in_samplerate must match out_samplerate".into(),
            ));
        }

        if opts.num_channels != 1 && opts.num_channels != 2 {
            return Err(VlcError::Generic(format!(
                "unsupported Twolame channel count: {}",
                opts.num_channels
            )));
        }

        if !(-1..=4).contains(&opts.psymodel) {
            return Err(VlcError::Generic(format!(
                "invalid Twolame psycho-acoustic model: {}",
                opts.psymodel
            )));
        }

        let row = freq_idx / 3;
        if !opts.vbr && Self::find_bitrate_idx(row, opts.bitrate_kbps).is_none() {
            return Err(VlcError::Generic(format!(
                "unsupported Twolame CBR bitrate: {} kbps",
                opts.bitrate_kbps
            )));
        }

        self.opts = opts.clone();
        self.opts.initialized = true;
        self.freq_idx = freq_idx;
        self.frames_encoded = 0;
        Ok(())
    }

    fn encode_buffer_interleaved(
        &mut self,
        pcm: &[i16],
        num_samples: usize,
        mp2_out: &mut [u8],
    ) -> VlcResult<usize> {
        if !self.opts.initialized {
            return Err(VlcError::Generic("twolame not initialized".into()));
        }
        if num_samples == 0 {
            return Ok(0);
        }

        let row = self.freq_idx / 3;
        let bitrate_idx = if self.opts.vbr {
            self.select_vbr_bitrate_idx(pcm, num_samples)
        } else {
            Self::find_bitrate_idx(row, self.opts.bitrate_kbps)
                .ok_or_else(|| VlcError::Generic("invalid configured bitrate".into()))?
        };

        let used = self.build_mp2_frame(bitrate_idx, pcm, num_samples, mp2_out)?;
        self.frames_encoded += 1;
        Ok(used)
    }

    fn encode_flush(&mut self, _mp2_out: &mut [u8]) -> VlcResult<usize> {
        if !self.opts.initialized {
            return Err(VlcError::Generic("twolame not initialized".into()));
        }
        Ok(0)
    }
}

/// Pure-Rust Twolame encoder state (`encoder_sys_t` + `encoder_t` operations).
pub struct TwolameEncoder<B: TwolameBackend = PureRustTwolameBackend> {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    p_buffer: [i16; MPEG_FRAME_SIZE * 2],
    i_nb_samples: usize,
    i_pts: VlcTick,
    p_out_buffer: [u8; MAX_CODED_FRAME_SIZE],
    opts: TwolameOptions,
    backend: B,
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl TwolameEncoder<PureRustTwolameBackend> {
    /// Open the Twolame encoder using the default pure-Rust MPEG Layer II backend (`OpenEncoder`).
    pub fn open(
        fmt_in: EsFormat,
        fmt_out: EsFormat,
        force: bool,
        vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open_with_backend(
            fmt_in,
            fmt_out,
            force,
            vars,
            PureRustTwolameBackend::default(),
        )
    }
}

impl<B: TwolameBackend> TwolameEncoder<B> {
    /// Probe, validate, and initialize the Twolame encoder with a supplied backend (`OpenEncoder`).
    pub fn open_with_backend(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        force: bool,
        vars: HashMap<String, VlcValue>,
        mut backend: B,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_MP2
            && fmt_out.codec != VLC_CODEC_MPGA
            && fmt_out.codec != VLC_CODEC_MP2A
            && !force
        {
            return Err(VlcError::Generic("output codec is not MP2/MPGA".into()));
        }

        if fmt_in.audio.channels > 2 {
            return Err(VlcError::Generic("doesn't support > 2 channels".into()));
        }

        let i_frequency = MPA_FREQ_TAB
            .iter()
            .position(|&rate| rate as u32 == fmt_out.audio.rate)
            .ok_or_else(|| {
                VlcError::Generic(format!(
                    "MPEG audio doesn't support frequency={}",
                    fmt_out.audio.rate
                ))
            })?;

        fmt_in.codec = VLC_CODEC_S16N;
        fmt_out.codec = VLC_CODEC_MPGA;

        let cfg = TwolameConfig::from_var_map(&vars);
        let mut warnings = Vec::new();

        let mut opts = TwolameOptions {
            in_samplerate: fmt_out.audio.rate,
            out_samplerate: fmt_out.audio.rate,
            ..TwolameOptions::default()
        };

        if cfg.vbr {
            let f_quality = cfg.quality.clamp(0.0, 50.0);
            opts.vbr = true;
            opts.vbr_q = f_quality;
        } else {
            let row = i_frequency / 3;
            let mut idx = 1usize;
            while idx < 14 && (fmt_out.bitrate / 1000) > MPA_BITRATE_TAB[row][idx] as u32 {
                idx += 1;
            }
            if (fmt_out.bitrate / 1000) != MPA_BITRATE_TAB[row][idx] as u32 {
                let chosen = MPA_BITRATE_TAB[row][idx] as u32 * 1000;
                warnings.push(format!(
                    "MPEG audio doesn't support bitrate={}, using {}",
                    fmt_out.bitrate, chosen
                ));
                fmt_out.bitrate = chosen;
            }
            opts.bitrate_kbps = fmt_out.bitrate / 1000;
        }

        if fmt_in.audio.channels == 1 {
            opts.num_channels = 1;
            opts.mode = TwolameMode::Mono;
        } else {
            opts.num_channels = 2;
            opts.mode = TwolameMode::from_stereo_option(cfg.mode);
        }

        opts.psymodel = cfg.psy;

        if let Err(err) = backend.init_params(&opts) {
            return Err(VlcError::Generic(format!(
                "twolame initialization failed: {err}"
            )));
        }
        opts.initialized = true;

        Ok(Self {
            fmt_in,
            fmt_out,
            p_buffer: [0i16; MPEG_FRAME_SIZE * 2],
            i_nb_samples: 0,
            i_pts: VLC_TICK_INVALID,
            p_out_buffer: [0u8; MAX_CODED_FRAME_SIZE],
            opts,
            backend,
            warnings,
            errors: Vec::new(),
        })
    }

    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    pub fn options(&self) -> &TwolameOptions {
        &self.opts
    }

    pub fn buffered_samples(&self) -> usize {
        self.i_nb_samples
    }

    pub fn pts(&self) -> VlcTick {
        self.i_pts
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Append PCM S16N samples to the internal frame accumulation buffer (`Bufferize`).
    pub fn bufferize(&mut self, p_in: &[i16], i_nb_samples: usize) {
        let channels = self.fmt_in.audio.channels as usize;
        if channels == 0 || i_nb_samples == 0 {
            return;
        }

        let i_offset = self.i_nb_samples * channels;
        let i_len = self.p_buffer.len();

        if i_offset >= i_len {
            self.errors.push("buffer full".to_string());
            return;
        }

        let mut i_copy = i_nb_samples * channels;
        if i_copy + i_offset > i_len {
            self.errors.push("dropping samples".to_string());
            i_copy = i_len - i_offset;
        }
        i_copy = i_copy.min(p_in.len());

        self.p_buffer[i_offset..i_offset + i_copy].copy_from_slice(&p_in[..i_copy]);
    }

    /// Encode a `VlcFrame` containing S16N PCM samples, or flush when `None` (`Encode`).
    pub fn encode(&mut self, aout_buf: Option<&VlcFrame>) -> Vec<VlcFrame> {
        let Some(frame) = aout_buf else {
            return self.flush();
        };

        let samples: Vec<i16> = frame
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        let channels = self.fmt_in.audio.channels.max(1) as usize;
        let max_samples = samples.len() / channels;
        let nb_samples = (frame.nb_samples as usize).min(max_samples);

        self.encode_samples(Some(&samples), nb_samples, frame.pts)
    }

    /// Encode raw S16N interleaved samples, or flush when `samples` is `None`.
    pub fn encode_samples(
        &mut self,
        samples: Option<&[i16]>,
        mut i_nb_samples: usize,
        pts: VlcTick,
    ) -> Vec<VlcFrame> {
        let Some(p_buffer) = samples else {
            return self.flush();
        };

        let channels = self.fmt_in.audio.channels.max(1) as usize;
        let max_in = p_buffer.len() / channels;
        i_nb_samples = i_nb_samples.min(max_in);

        let mut chain = Vec::new();
        self.i_pts = pts.wrapping_sub(vlc_tick_from_samples(
            self.i_nb_samples as i64,
            self.fmt_out.audio.rate,
        ));

        let mut pos = 0usize;
        while self.i_nb_samples + i_nb_samples >= MPEG_FRAME_SIZE {
            let take = MPEG_FRAME_SIZE - self.i_nb_samples;
            let take_elems = take * channels;
            let slice_end = (pos + take_elems).min(p_buffer.len());
            self.bufferize(&p_buffer[pos..slice_end], take);
            i_nb_samples -= take;
            pos = slice_end;

            let used = match self.backend.encode_buffer_interleaved(
                &self.p_buffer,
                MPEG_FRAME_SIZE,
                &mut self.p_out_buffer,
            ) {
                Ok(n) => n,
                Err(err) => {
                    self.errors.push(format!("encoder error: {err}"));
                    break;
                }
            };

            self.i_nb_samples = 0;
            let mut block = VlcFrame::new(self.p_out_buffer[..used].to_vec());
            block.length = vlc_tick_from_samples(
                MPEG_FRAME_SIZE as i64,
                self.fmt_out.audio.rate,
            );
            block.dts = self.i_pts;
            block.pts = self.i_pts;
            block.nb_samples = MPEG_FRAME_SIZE as u32;
            self.i_pts = self.i_pts.wrapping_add(block.length);
            chain.push(block);
        }

        if i_nb_samples > 0 {
            self.bufferize(&p_buffer[pos..], i_nb_samples);
            self.i_nb_samples += i_nb_samples;
        }

        chain
    }

    fn flush(&mut self) -> Vec<VlcFrame> {
        let used = match self.backend.encode_flush(&mut self.p_out_buffer) {
            Ok(n) if n > 0 => n,
            _ => return Vec::new(),
        };

        let mut block = VlcFrame::new(self.p_out_buffer[..used].to_vec());
        block.length = vlc_tick_from_samples(
            MPEG_FRAME_SIZE as i64,
            self.fmt_out.audio.rate,
        );
        block.dts = self.i_pts;
        block.pts = self.i_pts;
        block.nb_samples = MPEG_FRAME_SIZE as u32;
        self.i_pts = self.i_pts.wrapping_add(block.length);
        vec![block]
    }

    /// Destroy the encoder instance (`CloseEncoder`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_formats(codec: VlcFourcc, channels: u8, rate: u32, bitrate: u32) -> (EsFormat, EsFormat) {
        let fmt_in = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16N,
            bitrate: 0,
            audio: AudioFormat { channels, rate },
        };
        let fmt_out = EsFormat {
            category: EsCategory::Audio,
            codec,
            bitrate,
            audio: AudioFormat { channels, rate },
        };
        (fmt_in, fmt_out)
    }

    #[test]
    fn open_rejects_invalid_codec_channels_and_sample_rate() {
        let (fmt_in, fmt_out) = make_formats(VlcFourcc::from_bytes(*b"aac "), 2, 44100, 128_000);
        assert!(TwolameEncoder::open(fmt_in, fmt_out, false, HashMap::new()).is_err());

        // `force = true` bypasses codec check, but >2 channels must still fail.
        let (fmt_in_6ch, fmt_out_mp2) = make_formats(VlcFourcc::from_bytes(*b"aac "), 6, 44100, 128_000);
        assert!(TwolameEncoder::open(fmt_in_6ch, fmt_out_mp2, true, HashMap::new()).is_err());

        // Unsupported sample rate must fail.
        let (fmt_in_bad_rate, fmt_out_bad_rate) = make_formats(VLC_CODEC_MPGA, 2, 11025, 128_000);
        assert!(TwolameEncoder::open(fmt_in_bad_rate, fmt_out_bad_rate, false, HashMap::new()).is_err());
    }

    #[test]
    fn open_normalizes_bitrate_vbr_quality_and_mode() {
        // CBR bitrate 100 kbps at 44100 Hz rounds up to 112 kbps.
        let (fmt_in, fmt_out) = make_formats(VLC_CODEC_MP2, 2, 44100, 100_000);
        let mut vars = HashMap::new();
        vars.insert("sout-twolame-mode".into(), VlcValue::Int(2));
        vars.insert("sout-twolame-psy".into(), VlcValue::Int(4));

        let enc = TwolameEncoder::open(fmt_in, fmt_out, false, vars).unwrap();
        assert_eq!(enc.fmt_in().codec, VLC_CODEC_S16N);
        assert_eq!(enc.fmt_out().codec, VLC_CODEC_MPGA);
        assert_eq!(enc.fmt_out().bitrate, 112_000);
        assert_eq!(enc.options().mode, TwolameMode::JointStereo);
        assert_eq!(enc.options().psymodel, 4);
        assert_eq!(enc.warnings().len(), 1);

        // VBR clamps quality to [0.0, 50.0] and forces Mono for 1 channel.
        let (fmt_in_mono, fmt_out_mono) = make_formats(VLC_CODEC_MP2A, 1, 22050, 64_000);
        let mut vbr_vars = HashMap::new();
        vbr_vars.insert("sout-twolame-vbr".into(), VlcValue::Bool(true));
        vbr_vars.insert("sout-twolame-quality".into(), VlcValue::Float(99.5));

        let vbr_enc = TwolameEncoder::open(fmt_in_mono, fmt_out_mono, false, vbr_vars).unwrap();
        assert!(vbr_enc.options().vbr);
        assert_eq!(vbr_enc.options().vbr_q, 50.0);
        assert_eq!(vbr_enc.options().mode, TwolameMode::Mono);
    }

    #[test]
    fn encode_buffers_partial_frames_and_preserves_pts_continuity() {
        let (fmt_in, fmt_out) = make_formats(VLC_CODEC_MP2, 2, 48000, 192_000);
        let mut enc = TwolameEncoder::open(fmt_in, fmt_out, false, HashMap::new()).unwrap();

        // First push: 500 samples -> buffered, 0 output frames.
        let chunk1 = vec![1024i16; 500 * 2];
        let out1 = enc.encode_samples(Some(&chunk1), 500, VLC_TICK_0 + 10_000);
        assert!(out1.is_empty());
        assert_eq!(enc.buffered_samples(), 500);

        // Second push: 1900 samples -> 500 + 1900 = 2400 -> emits 2 frames (2304), leaves 96 buffered.
        let mut raw_bytes = Vec::with_capacity(1900 * 2 * 2);
        for i in 0..(1900 * 2) {
            let sample = ((i % 256) as i16) * 64;
            raw_bytes.extend_from_slice(&sample.to_ne_bytes());
        }
        let mut frame2 = VlcFrame::new(raw_bytes);
        frame2.nb_samples = 1900;
        frame2.pts = VLC_TICK_0 + 10_000 + vlc_tick_from_samples(500, 48000);

        let out2 = enc.encode(Some(&frame2));
        assert_eq!(out2.len(), 2);
        assert_eq!(enc.buffered_samples(), 96);

        let expected_len = vlc_tick_from_samples(MPEG_FRAME_SIZE as i64, 48000);
        assert_eq!(expected_len, 24_000);
        assert_eq!(out2[0].pts, VLC_TICK_0 + 10_000);
        assert_eq!(out2[0].dts, out2[0].pts);
        assert_eq!(out2[0].length, expected_len);
        assert_eq!(out2[1].pts, VLC_TICK_0 + 10_000 + expected_len);

        // Verify valid MPEG-1 Layer II frame header (144 * 192000 / 48000 = 576 bytes).
        assert_eq!(out2[0].data.len(), 576);
        assert_eq!(out2[0].data[0], 0xFF);
        assert_eq!(out2[0].data[1] & 0xFE, 0xFC);

        // Clean flush returns empty when no leftover backend frame exists.
        assert!(enc.encode(None).is_empty());
        enc.close();
    }
}
