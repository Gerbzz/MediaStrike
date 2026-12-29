//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/resampler/speex.c`
//! (libspeex DSP audio resampler).
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/resampler/speex.c`
//! - Copyright © 2011-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides both the VLC audio converter/resampler filter interface
//! (`open`, `open_resampler`, `resample`, `close`) and a self-contained safe
//! pure-Rust polyphase windowed-sinc `SpeexResamplerState` implementation supporting
//! `VLC_CODEC_FL32` and `VLC_CODEC_S16N` interleaved audio streams.

use std::f64::consts::PI;
use std::fmt;

use crate::prelude::*;

/// Upstream module short name.
pub const MODULE_SHORTNAME: &str = "Speex resampler";
/// Upstream module description.
pub const MODULE_DESCRIPTION: &str = "Speex resampler";
/// Primary capability (`Open` callback; rejects identical in/out rates).
pub const CAPABILITY_CONVERTER: &str = "audio converter";
/// Submodule capability (`OpenResampler` callback; allows identical in/out rates).
pub const CAPABILITY_RESAMPLER: &str = "audio resampler";
/// Submodule shortcut.
pub const MODULE_SHORTCUT: &str = "speex";

/// VLC configuration option name for resampling quality.
pub const QUALITY_OPTION: &str = "speex-resampler-quality";
/// Short description for `speex-resampler-quality`.
pub const QUALITY_TEXT: &str = "Resampling quality";
/// Long description for `speex-resampler-quality`.
pub const QUALITY_LONGTEXT: &str = "Resampling quality, from worst to best";
/// Default Speex resampling quality.
pub const QUALITY_DEFAULT: u32 = 4;
/// Minimum Speex resampling quality.
pub const QUALITY_MIN: u32 = 0;
/// Maximum Speex resampling quality.
pub const QUALITY_MAX: u32 = 10;
/// Fallback quality used in `speex.c` when configured quality exceeds `10`.
pub const QUALITY_FALLBACK: u32 = 3;

/// Little-endian signed 16-bit PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Big-endian signed 16-bit PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// Little-endian 32-bit IEEE float PCM (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Big-endian 32-bit IEEE float PCM (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VLC_CODEC_S16B
} else {
    VLC_CODEC_S16L
};

/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = if cfg!(target_endian = "big") {
    VLC_CODEC_F32B
} else {
    VLC_CODEC_F32L
};

/// Maximum scaled filter length to bound memory and CPU on extreme rate ratios.
const MAX_SCALED_FILTER_LEN: usize = 4096;

/// Converts a sample count at `rate` Hz into a `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return VLC_TICK_INVALID;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Audio stream format descriptor corresponding to `audio_format_t` fields used by `speex.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    /// FourCC sample format (`VLC_CODEC_FL32` or `VLC_CODEC_S16N`).
    pub format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Number of interleaved channels (`i_channels`).
    pub channels: u32,
    /// Physical channel mask (`i_physical_channels`; non-zero required by `speex.c`).
    pub physical_channels: u32,
    /// Byte size of one interleaved multi-channel frame (`i_bytes_per_frame`).
    pub bytes_per_frame: usize,
}

impl AudioFormat {
    /// Creates an `AudioFormat` for native 32-bit float PCM (`VLC_CODEC_FL32`).
    pub const fn new_fl32(rate: u32, channels: u32, physical_channels: u32) -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate,
            channels,
            physical_channels,
            bytes_per_frame: (channels as usize).saturating_mul(std::mem::size_of::<f32>()),
        }
    }

    /// Creates an `AudioFormat` for native 16-bit signed integer PCM (`VLC_CODEC_S16N`).
    pub const fn new_s16n(rate: u32, channels: u32, physical_channels: u32) -> Self {
        Self {
            format: VLC_CODEC_S16N,
            rate,
            channels,
            physical_channels,
            bytes_per_frame: (channels as usize).saturating_mul(std::mem::size_of::<i16>()),
        }
    }
}

/// Error codes mirroring `<speex/speex_resampler.h>` `RESAMPLER_ERR_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum SpeexResamplerError {
    Success = 0,
    AllocFailed = 1,
    BadState = 2,
    InvalidArg = 3,
    PtrOverlap = 4,
    Overflow = 5,
}

impl SpeexResamplerError {
    /// Returns the human-readable error message matching `speex_resampler_strerror`.
    pub const fn strerror(self) -> &'static str {
        match self {
            Self::Success => "Success.",
            Self::AllocFailed => "Memory allocation failed.",
            Self::BadState => "Bad resampler state.",
            Self::InvalidArg => "Invalid argument.",
            Self::PtrOverlap => "Input and output buffers overlap.",
            Self::Overflow => "Buffer overflow.",
        }
    }
}

impl fmt::Display for SpeexResamplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.strerror())
    }
}

impl std::error::Error for SpeexResamplerError {}

/// Convenience wrapper matching `speex_resampler_strerror`.
pub const fn speex_resampler_strerror(err: SpeexResamplerError) -> &'static str {
    err.strerror()
}

/// Per-quality filter tuning parameters modeled after `libspeexdsp`'s `QualityMap`.
#[derive(Debug, Copy, Clone)]
struct QualityMapping {
    base_length: usize,
    oversample: usize,
    downsample_bandwidth: f64,
    upsample_bandwidth: f64,
    kaiser_beta: f64,
}

const QUALITY_MAP: [QualityMapping; 11] = [
    QualityMapping {
        base_length: 8,
        oversample: 4,
        downsample_bandwidth: 0.825,
        upsample_bandwidth: 0.825,
        kaiser_beta: 5.65,
    },
    QualityMapping {
        base_length: 16,
        oversample: 4,
        downsample_bandwidth: 0.85,
        upsample_bandwidth: 0.85,
        kaiser_beta: 5.65,
    },
    QualityMapping {
        base_length: 32,
        oversample: 4,
        downsample_bandwidth: 0.88,
        upsample_bandwidth: 0.88,
        kaiser_beta: 5.65,
    },
    QualityMapping {
        base_length: 48,
        oversample: 8,
        downsample_bandwidth: 0.89,
        upsample_bandwidth: 0.89,
        kaiser_beta: 7.10,
    },
    QualityMapping {
        base_length: 64,
        oversample: 8,
        downsample_bandwidth: 0.91,
        upsample_bandwidth: 0.91,
        kaiser_beta: 7.10,
    },
    QualityMapping {
        base_length: 80,
        oversample: 16,
        downsample_bandwidth: 0.92,
        upsample_bandwidth: 0.92,
        kaiser_beta: 8.55,
    },
    QualityMapping {
        base_length: 96,
        oversample: 16,
        downsample_bandwidth: 0.94,
        upsample_bandwidth: 0.94,
        kaiser_beta: 8.55,
    },
    QualityMapping {
        base_length: 128,
        oversample: 16,
        downsample_bandwidth: 0.945,
        upsample_bandwidth: 0.945,
        kaiser_beta: 9.50,
    },
    QualityMapping {
        base_length: 160,
        oversample: 32,
        downsample_bandwidth: 0.95,
        upsample_bandwidth: 0.95,
        kaiser_beta: 9.50,
    },
    QualityMapping {
        base_length: 192,
        oversample: 32,
        downsample_bandwidth: 0.955,
        upsample_bandwidth: 0.955,
        kaiser_beta: 10.80,
    },
    QualityMapping {
        base_length: 256,
        oversample: 32,
        downsample_bandwidth: 0.96,
        upsample_bandwidth: 0.96,
        kaiser_beta: 10.80,
    },
];

/// Greatest common divisor for reducing `in_rate / out_rate` ratios.
const fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Zeroth-order modified Bessel function of the first kind `I_0(x)`.
fn bessel_i0(x: f64) -> f64 {
    let half_x = 0.5 * x;
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    for k in 1..=64 {
        let ratio = half_x / (k as f64);
        term *= ratio * ratio;
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
    }
    sum
}

/// Normalized sinc function `sin(pi * x) / (pi * x)`.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        let pix = PI * x;
        pix.sin() / pix
    }
}

/// Pure-Rust polyphase windowed-sinc resampler mirroring `SpeexResamplerState`.
#[derive(Debug, Clone)]
pub struct SpeexResamplerState {
    in_rate: u32,
    out_rate: u32,
    num_rate: u32,
    den_rate: u32,
    quality: u32,
    channels: usize,
    filt_len: usize,
    oversample: usize,
    cutoff: f64,
    sinc_table: Vec<f64>,
    mem: Vec<Vec<f32>>,
    last_sample: Vec<usize>,
    samp_frac_num: Vec<u32>,
}

impl SpeexResamplerState {
    /// Initializes a new resampler (`speex_resampler_init`).
    pub fn init(
        nb_channels: u32,
        in_rate: u32,
        out_rate: u32,
        quality: u32,
    ) -> Result<Self, SpeexResamplerError> {
        if nb_channels == 0 || in_rate == 0 || out_rate == 0 || quality > QUALITY_MAX {
            return Err(SpeexResamplerError::InvalidArg);
        }
        let channels = nb_channels as usize;
        let mut st = Self {
            in_rate: 0,
            out_rate: 0,
            num_rate: 0,
            den_rate: 1,
            quality,
            channels,
            filt_len: 0,
            oversample: 0,
            cutoff: 1.0,
            sinc_table: Vec::new(),
            mem: vec![Vec::new(); channels],
            last_sample: vec![0; channels],
            samp_frac_num: vec![0; channels],
        };
        st.set_rate(in_rate, out_rate)?;
        Ok(st)
    }

    /// Updates input/output sample rates (`speex_resampler_set_rate`).
    pub fn set_rate(&mut self, in_rate: u32, out_rate: u32) -> Result<(), SpeexResamplerError> {
        if in_rate == 0 || out_rate == 0 {
            return Err(SpeexResamplerError::InvalidArg);
        }
        if self.in_rate == in_rate && self.out_rate == out_rate {
            return Ok(());
        }

        let old_den = self.den_rate.max(1) as u64;
        self.in_rate = in_rate;
        self.out_rate = out_rate;

        let g = gcd_u32(in_rate, out_rate).max(1);
        self.num_rate = in_rate / g;
        self.den_rate = out_rate / g;

        for frac in &mut self.samp_frac_num {
            *frac = ((*frac as u64 * self.den_rate as u64) / old_den) as u32;
            if *frac >= self.den_rate {
                *frac = self.den_rate - 1;
            }
        }

        self.rebuild_filter();
        Ok(())
    }

    /// Returns the configured `(in_rate, out_rate)`.
    pub const fn rates(&self) -> (u32, u32) {
        (self.in_rate, self.out_rate)
    }

    /// Returns the configured quality (`0..=10`).
    pub const fn quality(&self) -> u32 {
        self.quality
    }

    /// Returns the configured channel count.
    pub const fn channels(&self) -> usize {
        self.channels
    }

    /// Returns the active FIR filter tap count.
    pub const fn filter_len(&self) -> usize {
        self.filt_len
    }

    /// Returns the normalized anti-aliasing filter cutoff (`0.0..=1.0`).
    pub const fn cutoff(&self) -> f64 {
        self.cutoff
    }

    /// Resets internal per-channel history and fractional phase state.
    pub fn reset_mem(&mut self) {
        for c in 0..self.channels {
            self.mem[c].fill(0.0);
            self.last_sample[c] = 0;
            self.samp_frac_num[c] = 0;
        }
    }

    /// Rebuilds the oversampled Kaiser-windowed sinc filter and resizes history buffers cleanly.
    fn rebuild_filter(&mut self) {
        let qmap = QUALITY_MAP[self.quality as usize];
        let (cutoff, mut new_filt_len) = if self.den_rate < self.num_rate {
            let ratio = self.num_rate as f64 / self.den_rate as f64;
            let scaled = (qmap.base_length as f64 * ratio).ceil() as usize;
            let clamped = scaled.clamp(qmap.base_length, MAX_SCALED_FILTER_LEN);
            (
                qmap.downsample_bandwidth * (self.den_rate as f64 / self.num_rate as f64),
                clamped,
            )
        } else {
            (qmap.upsample_bandwidth, qmap.base_length)
        };

        // Ensure even filter length >= 2 for symmetric half-window indexing.
        if new_filt_len < 2 {
            new_filt_len = 2;
        } else if new_filt_len % 2 != 0 {
            new_filt_len += 1;
        }

        let oversample = qmap.oversample;
        let half = (new_filt_len / 2) as f64;
        let inv_i0_beta = 1.0 / bessel_i0(qmap.kaiser_beta);
        let table_len = new_filt_len * oversample + 2;
        let mut table = Vec::with_capacity(table_len);

        for idx in 0..=(new_filt_len * oversample) {
            let d = (idx as f64) / (oversample as f64) - half;
            let norm = d / half;
            let win = if norm.abs() >= 1.0 {
                0.0
            } else {
                let arg = qmap.kaiser_beta * (1.0 - norm * norm).max(0.0).sqrt();
                bessel_i0(arg) * inv_i0_beta
            };
            table.push(cutoff * sinc(cutoff * d) * win);
        }
        table.push(0.0);

        let needed_mem = new_filt_len - 1;
        for c in 0..self.channels {
            let old = &self.mem[c];
            let mut next = vec![0.0_f32; needed_mem];
            if old.len() >= needed_mem {
                next.copy_from_slice(&old[old.len() - needed_mem..]);
            } else if !old.is_empty() {
                let start = needed_mem - old.len();
                next[start..].copy_from_slice(old);
            }
            self.mem[c] = next;
        }

        self.filt_len = new_filt_len;
        self.oversample = oversample;
        self.cutoff = cutoff;
        self.sinc_table = table;
    }

    /// Processes interleaved `f32` audio (`speex_resampler_process_interleaved_float`).
    ///
    /// `in_len` and `out_len` are frame counts (samples per channel). On return,
    /// `in_len` holds the number of input frames consumed and `out_len` holds the
    /// number of output frames written.
    pub fn process_interleaved_float(
        &mut self,
        input: &[f32],
        in_len: &mut u32,
        output: &mut [f32],
        out_len: &mut u32,
    ) -> Result<(), SpeexResamplerError> {
        let ch = self.channels;
        if ch == 0 || self.filt_len < 2 || self.den_rate == 0 {
            return Err(SpeexResamplerError::BadState);
        }

        let n_in = *in_len as usize;
        let max_out = *out_len as usize;
        let req_in = n_in
            .checked_mul(ch)
            .ok_or(SpeexResamplerError::Overflow)?;
        let req_out = max_out
            .checked_mul(ch)
            .ok_or(SpeexResamplerError::Overflow)?;
        if input.len() < req_in || output.len() < req_out {
            return Err(SpeexResamplerError::InvalidArg);
        }

        if self.in_rate == self.out_rate {
            let frames = n_in.min(max_out);
            let total_samples = frames * ch;
            output[..total_samples].copy_from_slice(&input[..total_samples]);
            self.push_history_interleaved_f32(&input[..total_samples], frames);
            *in_len = frames as u32;
            *out_len = frames as u32;
            return Ok(());
        }

        let filt_len = self.filt_len;
        let mem_len = filt_len - 1;
        let oversample = self.oversample;
        let oversample_f = oversample as f64;
        let num_rate = self.num_rate;
        let den_rate = self.den_rate;
        let den_rate_f = den_rate as f64;

        let mut min_out_written = max_out;
        let mut min_in_consumed = n_in;

        for c in 0..ch {
            let mut last_sample = self.last_sample[c];
            let mut samp_frac_num = self.samp_frac_num[c];
            let mut out_idx = 0usize;

            while last_sample < n_in && out_idx < max_out {
                let frac = (samp_frac_num as f64) / den_rate_f;
                let offset_f = (1.0 - frac) * oversample_f;
                let base = (offset_f.floor() as usize).min(oversample);
                let alpha = offset_f - (base as f64);
                let one_minus_alpha = 1.0 - alpha;

                let mut acc = 0.0_f64;
                let mut weight_sum = 0.0_f64;

                for k in 0..filt_len {
                    let s_idx = last_sample + k;
                    let sample = if s_idx < mem_len {
                        self.mem[c][s_idx] as f64
                    } else {
                        let in_frame = s_idx - mem_len;
                        input[in_frame * ch + c] as f64
                    };

                    let t_idx = k * oversample + base;
                    let w = self.sinc_table[t_idx] * one_minus_alpha
                        + self.sinc_table[t_idx + 1] * alpha;
                    acc += sample * w;
                    weight_sum += w;
                }

                let out_sample = if weight_sum.abs() > 1e-12 {
                    (acc / weight_sum) as f32
                } else {
                    acc as f32
                };
                output[out_idx * ch + c] = out_sample;
                out_idx += 1;

                let adv = samp_frac_num as u64 + num_rate as u64;
                last_sample += (adv / den_rate as u64) as usize;
                samp_frac_num = (adv % den_rate as u64) as u32;
            }

            let consumed = last_sample.min(n_in);
            if c == 0 {
                min_out_written = out_idx;
                min_in_consumed = consumed;
            } else {
                min_out_written = min_out_written.min(out_idx);
                min_in_consumed = min_in_consumed.min(consumed);
            }

            // Update per-channel history with the consumed input frames.
            if consumed >= mem_len {
                let start = consumed - mem_len;
                for m in 0..mem_len {
                    self.mem[c][m] = input[(start + m) * ch + c];
                }
            } else if consumed > 0 {
                self.mem[c].copy_within(consumed..mem_len, 0);
                let dst_start = mem_len - consumed;
                for m in 0..consumed {
                    self.mem[c][dst_start + m] = input[m * ch + c];
                }
            }

            self.last_sample[c] = last_sample - consumed;
            self.samp_frac_num[c] = samp_frac_num;
        }

        *in_len = min_in_consumed as u32;
        *out_len = min_out_written as u32;
        Ok(())
    }

    /// Processes interleaved `i16` audio (`speex_resampler_process_interleaved_int`).
    pub fn process_interleaved_int(
        &mut self,
        input: &[i16],
        in_len: &mut u32,
        output: &mut [i16],
        out_len: &mut u32,
    ) -> Result<(), SpeexResamplerError> {
        let ch = self.channels;
        let n_in = *in_len as usize;
        let max_out = *out_len as usize;
        let req_in = n_in
            .checked_mul(ch)
            .ok_or(SpeexResamplerError::Overflow)?;
        let req_out = max_out
            .checked_mul(ch)
            .ok_or(SpeexResamplerError::Overflow)?;
        if input.len() < req_in || output.len() < req_out {
            return Err(SpeexResamplerError::InvalidArg);
        }

        let in_f32: Vec<f32> = input[..req_in].iter().map(|&s| s as f32).collect();
        let mut out_f32 = vec![0.0_f32; req_out];

        self.process_interleaved_float(&in_f32, in_len, &mut out_f32, out_len)?;

        let written_samples = (*out_len as usize) * ch;
        for i in 0..written_samples {
            let rounded = out_f32[i].round();
            output[i] = rounded.clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        }
        Ok(())
    }

    fn push_history_interleaved_f32(&mut self, samples: &[f32], frames: usize) {
        let mem_len = self.filt_len.saturating_sub(1);
        if mem_len == 0 || frames == 0 {
            return;
        }
        let ch = self.channels;
        for c in 0..ch {
            if frames >= mem_len {
                let start = frames - mem_len;
                for m in 0..mem_len {
                    self.mem[c][m] = samples[(start + m) * ch + c];
                }
            } else {
                self.mem[c].copy_within(frames..mem_len, 0);
                let dst_start = mem_len - frames;
                for m in 0..frames {
                    self.mem[c][dst_start + m] = samples[m * ch + c];
                }
            }
            self.last_sample[c] = 0;
        }
    }
}

/// Active Speex resampler filter instance mirroring `filter_t` state from `speex.c`.
#[derive(Debug, Clone)]
pub struct SpeexResamplerFilter {
    /// Input audio format (`filter->fmt_in.audio`).
    pub fmt_in: AudioFormat,
    /// Output audio format (`filter->fmt_out.audio`).
    pub fmt_out: AudioFormat,
    /// Effective Speex resampling quality (`0..=10`).
    pub quality: u32,
    /// Underlying resampler state (`filter->p_sys`).
    state: SpeexResamplerState,
    /// Count of input frames dropped by the resampler across calls (for diagnostics).
    pub lost_frames_total: u64,
    /// Last Speex error encountered during `Resample`, if any.
    pub last_error: Option<SpeexResamplerError>,
}

impl SpeexResamplerFilter {
    /// Opens the filter as an `"audio resampler"` (`OpenResampler` in `speex.c`).
    ///
    /// Allows `fmt_in.rate == fmt_out.rate`. Rejects format mismatches, channel
    /// mismatches, `physical_channels == 0`, and codecs other than `VLC_CODEC_FL32`
    /// or `VLC_CODEC_S16N` with `VlcError::Generic`.
    pub fn open_resampler(
        fmt_in: AudioFormat,
        fmt_out: AudioFormat,
        quality: u32,
    ) -> VlcResult<Self> {
        if fmt_in.format != fmt_out.format
            || fmt_in.channels != fmt_out.channels
            || fmt_in.physical_channels == 0
        {
            return Err(VlcError::Generic(
                "Speex resampler cannot convert format or remix channels".to_owned(),
            ));
        }

        if fmt_in.format != VLC_CODEC_FL32 && fmt_in.format != VLC_CODEC_S16N {
            return Err(VlcError::Generic(format!(
                "unsupported audio format for Speex resampler: {}",
                fmt_in.format
            )));
        }

        let effective_quality = if quality > QUALITY_MAX {
            QUALITY_FALLBACK
        } else {
            quality
        };

        let state = SpeexResamplerState::init(
            fmt_in.channels,
            fmt_in.rate,
            fmt_out.rate,
            effective_quality,
        )
        .map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            fmt_in,
            fmt_out,
            quality: effective_quality,
            state,
            lost_frames_total: 0,
            last_error: None,
        })
    }

    /// Opens the filter as an `"audio converter"` (`Open` in `speex.c`).
    ///
    /// Rejects identical input and output sample rates with `VlcError::Generic`
    /// and otherwise delegates to [`Self::open_resampler`].
    pub fn open(fmt_in: AudioFormat, fmt_out: AudioFormat, quality: u32) -> VlcResult<Self> {
        if fmt_in.rate == fmt_out.rate {
            return Err(VlcError::Generic(
                "Speex audio converter requires differing input and output rates".to_owned(),
            ));
        }
        Self::open_resampler(fmt_in, fmt_out, quality)
    }

    /// Computes the overflow-checked output frame buffer capacity `olen` using the
    /// exact arithmetic from `speex.c` (`((ilen + 2) * orate * 11) / (irate * 10)`).
    pub fn compute_output_capacity(
        ilen: u32,
        irate: u32,
        orate: u32,
        framesize: usize,
    ) -> Option<u32> {
        if framesize == 0 {
            return None;
        }
        let ilen_plus_2 = ilen.checked_add(2)?;
        let num_rate = (orate as u64).checked_mul(11)?;
        let den = (irate as u64).checked_mul(10)?;
        let num = (ilen_plus_2 as u64).checked_mul(num_rate)?;
        if den == 0 || num / (u32::MAX as u64) >= den {
            return None;
        }
        let olen = (num / den) as u32;
        if usize::MAX / framesize < olen as usize {
            return None;
        }
        Some(olen)
    }

    /// Updates the output sample rate dynamically (e.g. for clock-drift compensation).
    pub fn set_rates(&mut self, in_rate: u32, out_rate: u32) -> VlcResult<()> {
        self.state
            .set_rate(in_rate, out_rate)
            .map_err(|e| VlcError::InvalidArg(e.strerror().to_owned()))?;
        self.fmt_in.rate = in_rate;
        self.fmt_out.rate = out_rate;
        Ok(())
    }

    /// Returns a shared reference to the underlying [`SpeexResamplerState`].
    pub const fn state(&self) -> &SpeexResamplerState {
        &self.state
    }

    /// Resamples one audio frame (`Resample` in `speex.c`).
    ///
    /// Consumes `input` and returns `Some(output_frame)` on success, or `None` on
    /// overflow/resampler error or when the resampler buffered all input frames
    /// (`olen == 0`).
    pub fn resample(&mut self, input: VlcFrame) -> Option<VlcFrame> {
        let framesize = self.fmt_out.bytes_per_frame;
        let irate = self.fmt_in.rate;
        let orate = self.fmt_out.rate;

        if let Err(err) = self.state.set_rate(irate, orate) {
            self.last_error = Some(err);
            return None;
        }

        let mut ilen = input.nb_samples;
        let mut olen = Self::compute_output_capacity(ilen, irate, orate, framesize)?;

        let required_in_bytes = (ilen as usize).checked_mul(framesize)?;
        if input.data.len() < required_in_bytes {
            self.last_error = Some(SpeexResamplerError::InvalidArg);
            return None;
        }

        let mut out_bytes = vec![0_u8; (olen as usize) * framesize];

        let res = if self.fmt_in.format == VLC_CODEC_FL32 {
            let in_samples: Vec<f32> = input.data[..required_in_bytes]
                .chunks_exact(4)
                .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
            let mut out_samples = vec![0.0_f32; (olen as usize) * (self.fmt_out.channels as usize)];
            let r = self.state.process_interleaved_float(
                &in_samples,
                &mut ilen,
                &mut out_samples,
                &mut olen,
            );
            if r.is_ok() {
                let written_samples = (olen as usize) * (self.fmt_out.channels as usize);
                for (dst, &val) in out_bytes.chunks_exact_mut(4).zip(out_samples[..written_samples].iter()) {
                    dst.copy_from_slice(&val.to_ne_bytes());
                }
            }
            r
        } else {
            let in_samples: Vec<i16> = input.data[..required_in_bytes]
                .chunks_exact(2)
                .map(|c| i16::from_ne_bytes([c[0], c[1]]))
                .collect();
            let mut out_samples = vec![0_i16; (olen as usize) * (self.fmt_out.channels as usize)];
            let r = self.state.process_interleaved_int(
                &in_samples,
                &mut ilen,
                &mut out_samples,
                &mut olen,
            );
            if r.is_ok() {
                let written_samples = (olen as usize) * (self.fmt_out.channels as usize);
                for (dst, &val) in out_bytes.chunks_exact_mut(2).zip(out_samples[..written_samples].iter()) {
                    dst.copy_from_slice(&val.to_ne_bytes());
                }
            }
            r
        };

        if let Err(err) = res {
            self.last_error = Some(err);
            return None;
        }
        self.last_error = None;

        if ilen < input.nb_samples {
            self.lost_frames_total += (input.nb_samples - ilen) as u64;
        }

        // The resampler can keep all the input frames: never return an empty block.
        if olen == 0 {
            return None;
        }

        out_bytes.truncate((olen as usize) * framesize);
        let mut out = VlcFrame::new(out_bytes);
        out.nb_samples = olen;
        out.pts = input.pts;
        out.length = vlc_tick_from_samples(olen, self.fmt_out.rate);
        Some(out)
    }

    /// Closes and consumes the filter instance (`Close` in `speex.c`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_validation_and_quality_fallback() {
        let fl32_44 = AudioFormat::new_fl32(44_100, 2, 0x3);
        let fl32_48 = AudioFormat::new_fl32(48_000, 2, 0x3);
        let s16_48 = AudioFormat::new_s16n(48_000, 2, 0x3);
        let fl32_mono = AudioFormat::new_fl32(48_000, 1, 0x1);
        let fl32_no_phys = AudioFormat::new_fl32(48_000, 2, 0);

        // `open` (audio converter) rejects identical rates, while `open_resampler` accepts them.
        assert!(SpeexResamplerFilter::open(fl32_44, fl32_44, QUALITY_DEFAULT).is_err());
        assert!(SpeexResamplerFilter::open_resampler(fl32_44, fl32_44, QUALITY_DEFAULT).is_ok());

        // Mismatched format, channel count, or zero physical_channels are rejected.
        assert!(SpeexResamplerFilter::open(fl32_44, s16_48, QUALITY_DEFAULT).is_err());
        assert!(SpeexResamplerFilter::open(fl32_44, fl32_mono, QUALITY_DEFAULT).is_err());
        assert!(SpeexResamplerFilter::open(fl32_no_phys, fl32_48, QUALITY_DEFAULT).is_err());

        // Unsupported codec is rejected.
        let mut s32 = fl32_44;
        s32.format = VlcFourcc::from_bytes(*b"s32l");
        assert!(SpeexResamplerFilter::open(s32, s32, QUALITY_DEFAULT).is_err());

        // Out-of-range quality (> 10) falls back to 3 (`QUALITY_FALLBACK`).
        let f = SpeexResamplerFilter::open(fl32_44, fl32_48, 99).unwrap();
        assert_eq!(f.quality, QUALITY_FALLBACK);
        f.close();
    }

    #[test]
    fn test_output_capacity_math_and_overflow_guards() {
        // ((1024 + 2) * 48000 * 11) / (44100 * 10) = 541728000 / 441000 = 1228
        assert_eq!(
            SpeexResamplerFilter::compute_output_capacity(1024, 44_100, 48_000, 8),
            Some(1228)
        );
        // Zero input rate or zero frame size fails cleanly.
        assert_eq!(
            SpeexResamplerFilter::compute_output_capacity(1024, 0, 48_000, 8),
            None
        );
        assert_eq!(
            SpeexResamplerFilter::compute_output_capacity(1024, 44_100, 48_000, 0),
            None
        );
        // Overflow on `ilen + 2` fails cleanly.
        assert_eq!(
            SpeexResamplerFilter::compute_output_capacity(u32::MAX, 44_100, 48_000, 8),
            None
        );
    }

    #[test]
    fn test_resample_fl32_dc_preservation_and_timing() {
        let in_fmt = AudioFormat::new_fl32(44_100, 2, 0x3);
        let out_fmt = AudioFormat::new_fl32(48_000, 2, 0x3);
        let mut filter = SpeexResamplerFilter::open(in_fmt, out_fmt, 4).unwrap();

        let nb_samples = 441_u32;
        let mut data = Vec::with_capacity(nb_samples as usize * 8);
        for _ in 0..nb_samples {
            data.extend_from_slice(&0.5_f32.to_ne_bytes());
            data.extend_from_slice(&(-0.25_f32).to_ne_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = nb_samples;
        frame.pts = VLC_TICK_0 + vlc_tick_from_ms(100);

        let out = filter.resample(frame).expect("expected resampled output frame");
        assert_eq!(filter.lost_frames_total, 0);
        assert_eq!(out.pts, VLC_TICK_0 + vlc_tick_from_ms(100));
        assert!((475..=485).contains(&out.nb_samples), "got {} samples", out.nb_samples);
        assert_eq!(out.data.len(), out.nb_samples as usize * 8);
        assert_eq!(out.length, vlc_tick_from_samples(out.nb_samples, 48_000));

        // After the initial FIR warm-up tail, DC levels must match closely.
        let tail_start = out.data.len() - 80;
        for pair in out.data[tail_start..].chunks_exact(8) {
            let l = f32::from_ne_bytes([pair[0], pair[1], pair[2], pair[3]]);
            let r = f32::from_ne_bytes([pair[4], pair[5], pair[6], pair[7]]);
            assert!((l - 0.5).abs() < 1e-3, "left DC drift: {l}");
            assert!((r - (-0.25)).abs() < 1e-3, "right DC drift: {r}");
        }
    }

    #[test]
    fn test_resample_s16n_downsampling_and_dynamic_rate() {
        let in_fmt = AudioFormat::new_s16n(48_000, 1, 0x4);
        let out_fmt = AudioFormat::new_s16n(24_000, 1, 0x4);
        let mut filter = SpeexResamplerFilter::open(in_fmt, out_fmt, 2).unwrap();

        let nb_samples = 480_u32;
        let mut data = Vec::with_capacity(nb_samples as usize * 2);
        for i in 0..nb_samples {
            // 1 kHz sine wave at 48 kHz
            let s = ((2.0 * PI * 1000.0 * (i as f64) / 48_000.0).sin() * 12_000.0) as i16;
            data.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = nb_samples;
        frame.pts = VLC_TICK_0;

        let out = filter.resample(frame).expect("expected downsampled output");
        assert!((236..=244).contains(&out.nb_samples), "got {} samples", out.nb_samples);
        assert_eq!(out.data.len(), out.nb_samples as usize * 2);

        // Dynamic rate change to 32 kHz must succeed and produce ~320 samples from 480 input frames.
        filter.set_rates(48_000, 32_000).unwrap();
        let mut data2 = Vec::with_capacity(nb_samples as usize * 2);
        for _ in 0..nb_samples {
            data2.extend_from_slice(&10_000_i16.to_ne_bytes());
        }
        let mut frame2 = VlcFrame::new(data2);
        frame2.nb_samples = nb_samples;
        let out2 = filter.resample(frame2).expect("expected dynamically resampled output");
        assert!((316..=324).contains(&out2.nb_samples), "got {} samples", out2.nb_samples);
        assert_eq!(speex_resampler_strerror(SpeexResamplerError::Success), "Success.");
    }
}
