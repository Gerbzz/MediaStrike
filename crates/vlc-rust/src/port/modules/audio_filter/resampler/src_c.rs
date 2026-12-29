//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/resampler/src.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/resampler/src.c`
//! - Copyright (C) 2011-2012 Rémi Denis-Courmont
//! - Upstream license: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later); linking against libsamplerate subjects compiled
//!   binaries to GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements the VLC Secret Rabbit Code (libsamplerate) audio
//! converter/resampler contract in 100% self-contained safe pure Rust, including
//! all five converter algorithms (`SincBestQuality`, `SincMediumQuality`,
//! `SincFastest`, `ZeroOrderHold`, `Linear`), filter capability validation,
//! frame delay handling, and VLC tick/frame metadata calculation.

use crate::prelude::*;

/// VLC fourcc for 32-bit IEEE float PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Module shortname matching `set_shortname("SRC resampler")`.
pub const SRC_MODULE_SHORTNAME: &str = "SRC resampler";

/// Module description matching `set_description(...)`.
pub const SRC_MODULE_DESCRIPTION: &str = "Secret Rabbit Code (libsamplerate) resampler";

/// Module configuration key (`add_integer("src-converter-type", ...)`).
pub const SRC_CFG_CONVERTER_TYPE: &str = "src-converter-type";

/// Configuration short text (`SRC_CONV_TYPE_TEXT`).
pub const SRC_CONV_TYPE_TEXT: &str = "Sample rate converter type";

/// Configuration long help text (`SRC_CONV_TYPE_LONGTEXT`).
pub const SRC_CONV_TYPE_LONGTEXT: &str = "Different resampling algorithms are supported. \
The best one is slower, while the fast one exhibits low quality.";

/// Primary module capability (`set_capability("audio converter", 50)`).
pub const SRC_CAPABILITY_CONVERTER: &str = "audio converter";

/// Submodule capability (`set_capability("audio resampler", 50)`).
pub const SRC_CAPABILITY_RESAMPLER: &str = "audio resampler";

/// Capability priority score (`50`).
pub const SRC_CAPABILITY_SCORE: i32 = 50;

/// Minimum supported resampling ratio in libsamplerate (`1 / 256`).
pub const SRC_MIN_RATIO: f64 = 1.0 / 256.0;

/// Maximum supported resampling ratio in libsamplerate (`256`).
pub const SRC_MAX_RATIO: f64 = 256.0;

/// Converter algorithm matching libsamplerate's `SRC_SINC_*`, `SRC_ZERO_ORDER_HOLD`,
/// and `SRC_LINEAR` constants.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SrcConverterType {
    /// `SRC_SINC_BEST_QUALITY` (0)
    SincBestQuality = 0,
    /// `SRC_SINC_MEDIUM_QUALITY` (1)
    SincMediumQuality = 1,
    /// `SRC_SINC_FASTEST` (2) — upstream VLC default for `"src-converter-type"`.
    #[default]
    SincFastest = 2,
    /// `SRC_ZERO_ORDER_HOLD` (3)
    ZeroOrderHold = 3,
    /// `SRC_LINEAR` (4)
    Linear = 4,
}

impl SrcConverterType {
    /// Converts a VLC integer option value into a `SrcConverterType`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::SincBestQuality),
            1 => Some(Self::SincMediumQuality),
            2 => Some(Self::SincFastest),
            3 => Some(Self::ZeroOrderHold),
            4 => Some(Self::Linear),
            _ => None,
        }
    }

    /// Returns the integer value matching libsamplerate's C enum.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the human-readable option text from `conv_type_texts[]`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::SincBestQuality => "Sinc function (best quality)",
            Self::SincMediumQuality => "Sinc function (medium quality)",
            Self::SincFastest => "Sinc function (fast)",
            Self::ZeroOrderHold => "Zero Order Hold (fastest)",
            Self::Linear => "Linear (fastest)",
        }
    }

    /// Half-width (in input frames per side) of the interpolation kernel.
    pub const fn half_width(self) -> usize {
        match self {
            Self::SincBestQuality => 64,
            Self::SincMediumQuality => 32,
            Self::SincFastest => 16,
            Self::ZeroOrderHold => 0,
            Self::Linear => 1,
        }
    }
}

/// Ordered converter variants matching `conv_type_values[]`.
pub const CONV_TYPE_VALUES: [SrcConverterType; 5] = [
    SrcConverterType::SincBestQuality,
    SrcConverterType::SincMediumQuality,
    SrcConverterType::SincFastest,
    SrcConverterType::ZeroOrderHold,
    SrcConverterType::Linear,
];

/// Ordered integer option values matching `conv_type_values[]`.
pub const CONV_TYPE_INT_VALUES: [i32; 5] = [0, 1, 2, 3, 4];

/// Ordered UI labels matching `conv_type_texts[]`.
pub const CONV_TYPE_TEXTS: [&str; 5] = [
    "Sinc function (best quality)",
    "Sinc function (medium quality)",
    "Sinc function (fast)",
    "Zero Order Hold (fastest)",
    "Linear (fastest)",
];

/// Computes `vlc_tick_from_samples(samples, rate)` matching VLC's `vlc_tick.h`.
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128).saturating_mul(CLOCK_FREQ as i128) / (rate as i128)) as VlcTick
}

/// Minimal audio stream format descriptor corresponding to `audio_format_t`
/// fields inspected by `src.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bytes_per_frame: usize,
}

impl AudioFormat {
    /// Constructs a standard packed `VLC_CODEC_FL32` audio format.
    pub const fn new_fl32(rate: u32, channels: u16) -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate,
            channels,
            bytes_per_frame: (channels as usize) * std::mem::size_of::<f32>(),
        }
    }

    /// Returns `bytes_per_frame`, deriving it from `channels * 4` if zero.
    pub const fn effective_bytes_per_frame(&self) -> usize {
        if self.bytes_per_frame > 0 {
            self.bytes_per_frame
        } else {
            (self.channels as usize) * std::mem::size_of::<f32>()
        }
    }
}

/// Errors produced by the SRC state machine (`src_strerror` equivalents).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SrcError {
    BadConverter,
    BadChannelCount,
    BadRatio,
    BadData,
    BadDataPtr,
    NoMemory,
    Unknown(i32),
}

impl SrcError {
    /// Human-readable error string mirroring `src_strerror(err)`.
    pub const fn strerror(self) -> &'static str {
        match self {
            Self::BadConverter => "Bad converter number.",
            Self::BadChannelCount => "Channel count must be >= 1.",
            Self::BadRatio => "Sample rate ratio out of range.",
            Self::BadData => "Internal error. Bad data.",
            Self::BadDataPtr => "SRC_DATA pointer is NULL or invalid.",
            Self::NoMemory => "Malloc failed.",
            Self::Unknown(_) => "Unknown error.",
        }
    }
}

impl std::fmt::Display for SrcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.strerror())
    }
}

impl std::error::Error for SrcError {}

impl From<SrcError> for VlcError {
    fn from(err: SrcError) -> Self {
        VlcError::Generic(err.strerror().to_string())
    }
}

/// Checks whether a resampling ratio (`out_rate / in_rate`) is valid for SRC.
pub fn src_is_valid_ratio(ratio: f64) -> bool {
    ratio.is_finite() && (SRC_MIN_RATIO..=SRC_MAX_RATIO).contains(&ratio)
}

/// Pure-Rust equivalent of `SRC_DATA` passed to `src_process`.
pub struct SrcData<'a> {
    pub data_in: &'a [f32],
    pub data_out: &'a mut [f32],
    pub input_frames: usize,
    pub output_frames: usize,
    pub input_frames_used: usize,
    pub output_frames_gen: usize,
    pub end_of_input: bool,
    pub src_ratio: f64,
}

/// Pure-Rust Secret Rabbit Code converter state (`SRC_STATE`).
#[derive(Debug, Clone)]
pub struct SrcState {
    converter_type: SrcConverterType,
    channels: usize,
    last_ratio: f64,
    phase: f64,
    history: Vec<f32>,
    prev_frame: Vec<f32>,
    has_prev: bool,
}

impl SrcState {
    /// Creates a new converter state (`src_new`).
    pub fn new(converter_type: SrcConverterType, channels: u16) -> Result<Self, SrcError> {
        if channels == 0 {
            return Err(SrcError::BadChannelCount);
        }
        let ch = channels as usize;
        Ok(Self {
            converter_type,
            channels: ch,
            last_ratio: 1.0,
            phase: 0.0,
            history: Vec::new(),
            prev_frame: vec![0.0; ch],
            has_prev: false,
        })
    }

    /// Creates a new converter state from a raw integer converter ID.
    pub fn new_from_id(converter_id: i32, channels: u16) -> Result<Self, SrcError> {
        let converter_type =
            SrcConverterType::from_i32(converter_id).ok_or(SrcError::BadConverter)?;
        Self::new(converter_type, channels)
    }

    /// Returns the configured converter algorithm.
    pub const fn converter_type(&self) -> SrcConverterType {
        self.converter_type
    }

    /// Returns the configured channel count.
    pub const fn channels(&self) -> usize {
        self.channels
    }

    /// Resets internal filter delay and fractional phase (`src_reset`).
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.history.clear();
        self.prev_frame.fill(0.0);
        self.has_prev = false;
    }

    /// Updates the resampling ratio (`src_set_ratio`).
    pub fn set_ratio(&mut self, new_ratio: f64) -> Result<(), SrcError> {
        if !src_is_valid_ratio(new_ratio) {
            return Err(SrcError::BadRatio);
        }
        self.last_ratio = new_ratio;
        Ok(())
    }

    /// Processes interleaved `f32` frames (`src_process`).
    pub fn process(&mut self, data: &mut SrcData<'_>) -> Result<(), SrcError> {
        if !src_is_valid_ratio(data.src_ratio) {
            return Err(SrcError::BadRatio);
        }
        let ch = self.channels;
        if data.data_in.len() < data.input_frames.saturating_mul(ch)
            || data.data_out.len() < data.output_frames.saturating_mul(ch)
        {
            return Err(SrcError::BadData);
        }

        data.input_frames_used = 0;
        data.output_frames_gen = 0;
        self.last_ratio = data.src_ratio;

        match self.converter_type {
            SrcConverterType::ZeroOrderHold => self.process_zoh(data),
            SrcConverterType::Linear => self.process_linear(data),
            SrcConverterType::SincBestQuality
            | SrcConverterType::SincMediumQuality
            | SrcConverterType::SincFastest => self.process_sinc(data),
        }

        Ok(())
    }

    fn process_zoh(&mut self, data: &mut SrcData<'_>) {
        let ch = self.channels;
        let in_frames = data.input_frames;
        let out_frames = data.output_frames;
        if in_frames == 0 || out_frames == 0 {
            return;
        }

        let step = 1.0 / data.src_ratio;
        let mut out_idx = 0usize;
        let mut pos = self.phase;

        while out_idx < out_frames && pos < in_frames as f64 {
            let out_slice = &mut data.data_out[out_idx * ch..(out_idx + 1) * ch];
            if pos < 0.0 {
                out_slice.copy_from_slice(&self.prev_frame);
            } else {
                let idx = pos.floor() as usize;
                out_slice.copy_from_slice(&data.data_in[idx * ch..(idx + 1) * ch]);
            }
            pos += step;
            out_idx += 1;
        }

        self.prev_frame
            .copy_from_slice(&data.data_in[(in_frames - 1) * ch..in_frames * ch]);
        self.has_prev = true;
        self.phase = pos - in_frames as f64;
        data.input_frames_used = in_frames;
        data.output_frames_gen = out_idx;
    }

    fn process_linear(&mut self, data: &mut SrcData<'_>) {
        let ch = self.channels;
        let in_frames = data.input_frames;
        let out_frames = data.output_frames;
        if in_frames == 0 || out_frames == 0 {
            return;
        }

        let step = 1.0 / data.src_ratio;
        let mut out_idx = 0usize;
        let mut pos = self.phase;
        let limit = if data.end_of_input {
            in_frames as f64
        } else {
            (in_frames - 1) as f64
        };

        while out_idx < out_frames && pos < limit {
            let out_slice = &mut data.data_out[out_idx * ch..(out_idx + 1) * ch];
            if pos < 0.0 {
                let frac = (pos + 1.0).clamp(0.0, 1.0) as f32;
                let s0 = if self.has_prev {
                    &self.prev_frame[..]
                } else {
                    &data.data_in[..ch]
                };
                let s1 = &data.data_in[..ch];
                for c in 0..ch {
                    out_slice[c] = s0[c] + frac * (s1[c] - s0[c]);
                }
            } else {
                let idx = pos.floor() as usize;
                let frac = (pos - idx as f64) as f32;
                let s0 = &data.data_in[idx * ch..(idx + 1) * ch];
                let s1 = if idx + 1 < in_frames {
                    &data.data_in[(idx + 1) * ch..(idx + 2) * ch]
                } else {
                    s0
                };
                for c in 0..ch {
                    out_slice[c] = s0[c] + frac * (s1[c] - s0[c]);
                }
            }
            pos += step;
            out_idx += 1;
        }

        self.prev_frame
            .copy_from_slice(&data.data_in[(in_frames - 1) * ch..in_frames * ch]);
        self.has_prev = true;
        self.phase = pos - in_frames as f64;
        data.input_frames_used = in_frames;
        data.output_frames_gen = out_idx;
    }

    fn process_sinc(&mut self, data: &mut SrcData<'_>) {
        let ch = self.channels;
        let in_frames = data.input_frames;
        let out_frames = data.output_frames;
        let half_w = self.converter_type.half_width();

        if in_frames > 0 {
            self.history
                .extend_from_slice(&data.data_in[..in_frames * ch]);
        }
        data.input_frames_used = in_frames;

        let avail = self.history.len() / ch;
        if avail == 0 || out_frames == 0 {
            return;
        }

        let step = 1.0 / data.src_ratio;
        // Scale lowpass cutoff when downsampling to attenuate aliasing.
        let cutoff = if data.src_ratio < 1.0 {
            0.95 * data.src_ratio
        } else {
            0.95
        };

        let mut pos = self.phase;
        let mut out_idx = 0usize;
        let max_pos = if data.end_of_input {
            avail as f64
        } else if avail > half_w {
            (avail - half_w) as f64
        } else {
            0.0
        };

        while out_idx < out_frames && pos < max_pos {
            let center = pos.floor() as isize;
            let frac = pos - center as f64;
            let out_slice = &mut data.data_out[out_idx * ch..(out_idx + 1) * ch];
            for sample in out_slice.iter_mut() {
                *sample = 0.0;
            }

            let mut weight_sum = 0.0_f64;
            let half_isize = half_w as isize;

            for k in -half_isize..=half_isize {
                let x = k as f64 - frac;
                if x.abs() >= half_w as f64 {
                    continue;
                }
                let sinc = if x.abs() < 1e-12 {
                    cutoff
                } else {
                    let pix = std::f64::consts::PI * x;
                    (pix * cutoff).sin() / pix
                };
                // Blackman window over [-half_w, +half_w].
                let u = x / half_w as f64;
                let window = 0.42
                    + 0.50 * (std::f64::consts::PI * u).cos()
                    + 0.08 * (2.0 * std::f64::consts::PI * u).cos();
                let w = sinc * window;
                weight_sum += w;

                let sample_idx = center + k;
                if sample_idx >= 0 && (sample_idx as usize) < avail {
                    let base = (sample_idx as usize) * ch;
                    let wf = w as f32;
                    for c in 0..ch {
                        out_slice[c] += self.history[base + c] * wf;
                    }
                }
            }

            if weight_sum.abs() > 1e-12 {
                let inv = (1.0 / weight_sum) as f32;
                for sample in out_slice.iter_mut() {
                    *sample *= inv;
                }
            }

            pos += step;
            out_idx += 1;
        }

        let consumed_frames = (pos.floor().max(0.0) as usize)
            .saturating_sub(half_w)
            .min(avail);
        if consumed_frames > 0 {
            self.history.drain(..consumed_frames * ch);
            pos -= consumed_frames as f64;
        }
        self.phase = pos;
        data.output_frames_gen = out_idx;
    }
}

/// Diagnostic counters recorded during a `Resample` call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResampleStats {
    pub src_ratio: f64,
    pub input_frames: usize,
    pub input_frames_used: usize,
    pub lost_frames: usize,
    pub output_frames_gen: usize,
}

/// Pure-Rust VLC SRC audio filter (`filter_t` + `p_sys = SRC_STATE *`).
#[derive(Debug, Clone)]
pub struct SrcResampler {
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,
    state: SrcState,
}

impl SrcResampler {
    /// Entry point matching `Open(vlc_object_t *)` (`"audio converter"` capability).
    ///
    /// Rejects pass-through configurations where `fmt_in.rate == fmt_out.rate`
    /// and otherwise delegates to [`Self::open_resampler`].
    pub fn open(
        fmt_in: AudioFormat,
        fmt_out: AudioFormat,
        converter_type: Option<SrcConverterType>,
    ) -> VlcResult<Self> {
        if fmt_in.rate == fmt_out.rate {
            return Err(VlcError::Unsupported(
                "audio converter requires input and output sample rates to differ".into(),
            ));
        }
        Self::open_resampler(fmt_in, fmt_out, converter_type)
    }

    /// Entry point matching `OpenResampler(vlc_object_t *)` (`"audio resampler"` capability).
    ///
    /// Enforces float-to-float (`VLC_CODEC_FL32`) and matching channel counts
    /// (no channel remapping), then allocates `SRC_STATE`.
    pub fn open_resampler(
        fmt_in: AudioFormat,
        fmt_out: AudioFormat,
        converter_type: Option<SrcConverterType>,
    ) -> VlcResult<Self> {
        if fmt_in.format != VLC_CODEC_FL32
            || fmt_out.format != VLC_CODEC_FL32
            || fmt_in.channels != fmt_out.channels
        {
            return Err(VlcError::Unsupported(
                "SRC resampler only supports FL32->FL32 without channel remapping".into(),
            ));
        }
        if fmt_in.rate == 0 || fmt_out.rate == 0 {
            return Err(VlcError::InvalidArg(
                "sample rate must be non-zero".into(),
            ));
        }

        let conv = converter_type.unwrap_or_default();
        let state = SrcState::new(conv, fmt_in.channels).map_err(VlcError::from)?;

        Ok(Self {
            fmt_in,
            fmt_out,
            state,
        })
    }

    /// Opens using a raw integer `"src-converter-type"` value from VLC config.
    pub fn open_with_int_type(
        fmt_in: AudioFormat,
        fmt_out: AudioFormat,
        converter_id: i32,
        allow_same_rate: bool,
    ) -> VlcResult<Self> {
        let conv = SrcConverterType::from_i32(converter_id)
            .ok_or_else(|| VlcError::from(SrcError::BadConverter))?;
        if allow_same_rate {
            Self::open_resampler(fmt_in, fmt_out, Some(conv))
        } else {
            Self::open(fmt_in, fmt_out, Some(conv))
        }
    }

    /// Returns the input audio format.
    pub const fn fmt_in(&self) -> AudioFormat {
        self.fmt_in
    }

    /// Returns the output audio format.
    pub const fn fmt_out(&self) -> AudioFormat {
        self.fmt_out
    }

    /// Updates the output sample rate dynamically (e.g. audio clock drift compensation).
    pub fn set_output_rate(&mut self, rate: u32) -> VlcResult<()> {
        if rate == 0 {
            return Err(VlcError::InvalidArg("output rate must be non-zero".into()));
        }
        self.fmt_out.rate = rate;
        Ok(())
    }

    /// Resets the underlying resampler delay line (`src_reset`).
    pub fn reset(&mut self) {
        self.state.reset();
    }

    /// Resamples one incoming `VlcFrame` (`Resample(filter_t *, block_t *)`).
    ///
    /// Returns `Ok(None)` when the converter keeps all input frames inside its
    /// filter delay and produces zero output frames (matching `src.c` lines 165-172:
    /// "never return an empty block").
    pub fn resample(&mut self, in_frame: VlcFrame) -> VlcResult<Option<VlcFrame>> {
        let (frame, _stats) = self.resample_with_stats(in_frame)?;
        Ok(frame)
    }

    /// Resamples one incoming `VlcFrame` and returns diagnostic `ResampleStats`.
    pub fn resample_with_stats(
        &mut self,
        in_frame: VlcFrame,
    ) -> VlcResult<(Option<VlcFrame>, ResampleStats)> {
        let framesize = self.fmt_out.effective_bytes_per_frame();
        let channels = self.fmt_in.channels as usize;
        let expected_in_framesize = self.fmt_in.effective_bytes_per_frame();

        let src_ratio = (self.fmt_out.rate as f64) / (self.fmt_in.rate as f64);
        self.state.set_ratio(src_ratio).map_err(VlcError::from)?;

        let input_frames = if in_frame.nb_samples > 0 {
            in_frame.nb_samples as usize
        } else if expected_in_framesize > 0 {
            in_frame.data.len() / expected_in_framesize
        } else {
            0
        };

        let required_bytes = input_frames.saturating_mul(channels).saturating_mul(4);
        if in_frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(format!(
                "input frame buffer ({} bytes) smaller than {} samples * {} channels",
                in_frame.data.len(),
                input_frames,
                channels
            )));
        }

        let in_samples = bytes_to_f32_samples(&in_frame.data[..required_bytes]);
        let output_frames = (src_ratio * (input_frames as f64)).ceil() as usize;
        let mut out_samples = vec![0.0_f32; output_frames.saturating_mul(channels)];

        let mut src_data = SrcData {
            data_in: &in_samples,
            data_out: &mut out_samples,
            input_frames,
            output_frames,
            input_frames_used: 0,
            output_frames_gen: 0,
            end_of_input: false,
            src_ratio,
        };

        self.state.process(&mut src_data).map_err(VlcError::from)?;

        let input_frames_used = src_data.input_frames_used;
        let output_frames_gen = src_data.output_frames_gen;
        let lost_frames = input_frames.saturating_sub(input_frames_used);
        let stats = ResampleStats {
            src_ratio,
            input_frames,
            input_frames_used,
            lost_frames,
            output_frames_gen,
        };

        // The sinc converters can keep all the input frames for their filter
        // delay: never return an empty block.
        if output_frames_gen == 0 {
            return Ok((None, stats));
        }

        let out_sample_count = output_frames_gen * channels;
        let out_bytes = f32_samples_to_bytes(&out_samples[..out_sample_count]);
        debug_assert_eq!(out_bytes.len(), output_frames_gen * framesize);

        let mut out_frame = VlcFrame::new(out_bytes);
        out_frame.nb_samples = output_frames_gen as u32;
        out_frame.pts = in_frame.pts;
        out_frame.dts = in_frame.dts;
        out_frame.flags = in_frame.flags;
        out_frame.length = vlc_tick_from_samples(output_frames_gen as u64, self.fmt_out.rate);

        Ok((Some(out_frame), stats))
    }

    /// Explicitly closes and drops the resampler (`Close(filter_t *)`).
    pub fn close(self) {
        drop(self);
    }
}

/// Decodes packed little-endian `f32` PCM bytes into a `Vec<f32>`.
pub fn bytes_to_f32_samples(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

/// Encodes `f32` PCM samples into packed little-endian bytes.
pub fn f32_samples_to_bytes(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 4);
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sine_frame(rate: u32, channels: u16, frames: usize, freq_hz: f64, pts: VlcTick) -> VlcFrame {
        let mut samples = Vec::with_capacity(frames * channels as usize);
        for i in 0..frames {
            let t = i as f64 / rate as f64;
            let val = (2.0 * std::f64::consts::PI * freq_hz * t).sin() as f32 * 0.5;
            for _ in 0..channels {
                samples.push(val);
            }
        }
        let mut frame = VlcFrame::new(f32_samples_to_bytes(&samples));
        frame.nb_samples = frames as u32;
        frame.pts = pts;
        frame.length = vlc_tick_from_samples(frames as u64, rate);
        frame
    }

    #[test]
    fn test_open_validation_and_converter_constants() {
        assert_eq!(SrcConverterType::default(), SrcConverterType::SincFastest);
        assert_eq!(CONV_TYPE_VALUES.len(), 5);
        assert_eq!(CONV_TYPE_INT_VALUES, [0, 1, 2, 3, 4]);
        assert_eq!(
            SrcConverterType::from_i32(0),
            Some(SrcConverterType::SincBestQuality)
        );
        assert_eq!(SrcConverterType::from_i32(99), None);

        let f48 = AudioFormat::new_fl32(48_000, 2);
        let f44 = AudioFormat::new_fl32(44_100, 2);
        let mono = AudioFormat::new_fl32(44_100, 1);
        let s16 = AudioFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 44_100,
            channels: 2,
            bytes_per_frame: 4,
        };

        // Open rejects identical rates ("audio converter" only changes rate).
        assert!(SrcResampler::open(f48, f48, None).is_err());
        // OpenResampler accepts identical rates ("audio resampler" allows variable drift).
        assert!(SrcResampler::open_resampler(f48, f48, None).is_ok());
        // Rejects channel mismatch and non-FL32 formats.
        assert!(SrcResampler::open(f48, mono, None).is_err());
        assert!(SrcResampler::open(s16, f44, None).is_err());
    }

    #[test]
    fn test_sinc_delay_empty_block_returns_none() {
        let fmt_in = AudioFormat::new_fl32(44_100, 2);
        let fmt_out = AudioFormat::new_fl32(48_000, 2);
        let mut resampler =
            SrcResampler::open(fmt_in, fmt_out, Some(SrcConverterType::SincBestQuality))
                .expect("open SincBestQuality");

        // Fewer frames than SincBestQuality half_width (64) stay inside filter delay.
        let tiny = make_sine_frame(44_100, 2, 8, 440.0, VLC_TICK_0 + 1_000);
        let out = resampler.resample(tiny).expect("resample tiny block");
        assert!(out.is_none(), "never return an empty block");
    }

    #[test]
    fn test_upsample_and_downsample_metadata_and_bounds() {
        let fmt_in = AudioFormat::new_fl32(44_100, 2);
        let fmt_out = AudioFormat::new_fl32(48_000, 2);
        let mut resampler =
            SrcResampler::open(fmt_in, fmt_out, Some(SrcConverterType::SincFastest))
                .expect("open SincFastest");

        let pts = vlc_tick_from_ms(250);
        let frame = make_sine_frame(44_100, 2, 1024, 440.0, pts);
        let (out_opt, stats) = resampler
            .resample_with_stats(frame)
            .expect("upsample 44.1k->48k");

        let out = out_opt.expect("1024 frames should emit audio");
        assert_eq!(out.pts, pts);
        assert_eq!(out.nb_samples as usize, stats.output_frames_gen);
        assert_eq!(out.data.len(), stats.output_frames_gen * 8);
        assert_eq!(
            out.length,
            vlc_tick_from_samples(out.nb_samples as u64, 48_000)
        );
        assert!(stats.output_frames_gen > 1024);

        let samples = bytes_to_f32_samples(&out.data);
        for &s in &samples {
            assert!(s.is_finite() && s.abs() <= 0.65, "unexpected sample {s}");
        }

        // Downsample 48k -> 24k with Linear.
        let mut down = SrcResampler::open(
            AudioFormat::new_fl32(48_000, 1),
            AudioFormat::new_fl32(24_000, 1),
            Some(SrcConverterType::Linear),
        )
        .expect("open Linear downsampler");
        let in_down = make_sine_frame(48_000, 1, 480, 1000.0, VLC_TICK_0);
        let out_down = down.resample(in_down).expect("downsample").expect("non-empty");
        assert!(out_down.nb_samples >= 238 && out_down.nb_samples <= 241);
    }

    #[test]
    fn test_zoh_and_linear_dc_and_ratio_validation() {
        assert!(src_is_valid_ratio(1.0));
        assert!(src_is_valid_ratio(SRC_MIN_RATIO));
        assert!(src_is_valid_ratio(SRC_MAX_RATIO));
        assert!(!src_is_valid_ratio(0.0));
        assert!(!src_is_valid_ratio(-1.0));
        assert!(!src_is_valid_ratio(300.0));
        assert!(!src_is_valid_ratio(f64::NAN));

        for conv in [
            SrcConverterType::ZeroOrderHold,
            SrcConverterType::Linear,
            SrcConverterType::SincMediumQuality,
        ] {
            let mut r = SrcResampler::open(
                AudioFormat::new_fl32(32_000, 2),
                AudioFormat::new_fl32(48_000, 2),
                Some(conv),
            )
            .expect("open converter");

            let dc = vec![0.75_f32; 256 * 2];
            let mut frame = VlcFrame::new(f32_samples_to_bytes(&dc));
            frame.nb_samples = 256;
            frame.pts = VLC_TICK_0;

            let out = r.resample(frame).expect("resample dc").expect("output");
            let samples = bytes_to_f32_samples(&out.data);
            // Skip initial causal boundary samples for SincMediumQuality.
            let check_start = if conv == SrcConverterType::SincMediumQuality {
                conv.half_width() * 3
            } else {
                0
            };
            for &s in &samples[check_start..] {
                assert!(
                    (s - 0.75).abs() < 1e-4,
                    "{conv:?} DC mismatch: got {s}"
                );
            }
        }
    }
}
