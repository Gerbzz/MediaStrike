//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/normvol.c` (volume normalizer).
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/normvol.c`
//! - Copyright (C) 2001, 2006 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use crate::prelude::{VlcError, VlcFourcc, VlcFrame, VlcResult, VlcValue};

/// Minimum allowed maximal volume level (`MIN_FMAX` in `normvol.c`).
pub const MIN_FMAX: f32 = 0.01;

/// Default sliding-window buffer count (`norm-buff-size` default).
pub const DEFAULT_BUFF_SIZE: usize = 20;

/// Default maximal volume level (`norm-max-level` default).
pub const DEFAULT_MAX_LEVEL: f32 = 2.0;

/// 32-bit native floating-point PCM audio codec (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Module metadata constants mirroring `vlc_module_begin()` in `normvol.c`.
pub const MODULE_DESCRIPTION: &str = "Volume normalizer";
pub const MODULE_SHORTNAME: &str = "Volume normalizer";
pub const MODULE_SHORTCUT: &str = "volnorm";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SCORE: i32 = 0;

/// VLC configuration variable names.
pub const CFG_BUFF_SIZE: &str = "norm-buff-size";
pub const CFG_MAX_LEVEL: &str = "norm-max-level";

/// Option descriptions from `normvol.c`.
pub const BUFF_TEXT: &str = "Number of audio buffers";
pub const BUFF_LONGTEXT: &str = "This is the number of audio buffers on which the \
power measurement is made. A higher number of buffers will \
increase the response time of the filter to a spike \
but will make it less sensitive to short variations.";

pub const LEVEL_TEXT: &str = "Maximal volume level";
pub const LEVEL_LONGTEXT: &str = "If the average power over the last N buffers \
is higher than this value, the volume will be normalized. \
This value is a positive floating point number. A value \
between 0.5 and 10 seems sensible.";

/// Minimal audio stream format descriptor mirroring `audio_format_t` fields used by `normvol.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NormVolAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for NormVolAudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            channels: 2,
            physical_channels: 0,
            bytes_per_frame: 8,
            frame_length: 1,
        }
    }
}

impl NormVolAudioFormat {
    /// Creates a new audio format with the given sample rate and channel count.
    pub fn new(rate: u32, channels: u16) -> Self {
        let mut fmt = Self {
            format: VLC_CODEC_FL32,
            rate,
            channels,
            physical_channels: 0,
            bytes_per_frame: 0,
            frame_length: 1,
        };
        fmt.prepare();
        fmt
    }

    /// Mirrors `aout_FormatNbChannels` for configured channel count.
    pub const fn nb_channels(&self) -> usize {
        self.channels as usize
    }

    /// Mirrors `aout_FormatPrepare` for `VLC_CODEC_FL32`.
    pub fn prepare(&mut self) {
        if self.format == VLC_CODEC_FL32 {
            self.frame_length = 1;
            self.bytes_per_frame = (self.channels as u32).saturating_mul(4);
        }
    }
}

/// Configuration for [`NormVolFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormVolConfig {
    /// Number of buffers over which the power sliding window is maintained (`i_nb`).
    pub buff_size: usize,
    /// Threshold above which average buffer energy triggers attenuation (`f_max`).
    pub max_level: f32,
    /// Number of interleaved audio channels.
    pub channels: usize,
}

impl Default for NormVolConfig {
    fn default() -> Self {
        Self {
            buff_size: DEFAULT_BUFF_SIZE,
            max_level: DEFAULT_MAX_LEVEL,
            channels: 2,
        }
    }
}

impl NormVolConfig {
    /// Builds a [`NormVolConfig`] from optional dynamic [`VlcValue`] options (`norm-buff-size`, `norm-max-level`).
    pub fn from_vlc_values(
        channels: usize,
        buff_size: Option<&VlcValue>,
        max_level: Option<&VlcValue>,
    ) -> VlcResult<Self> {
        let parsed_buff = match buff_size {
            None => DEFAULT_BUFF_SIZE,
            Some(VlcValue::Int(n)) => {
                if *n <= 0 {
                    return Err(VlcError::InvalidArg(format!(
                        "{CFG_BUFF_SIZE} must be positive, got {n}"
                    )));
                }
                usize::try_from(*n).map_err(|_| VlcError::NoMem)?
            }
            Some(_) => return Err(VlcError::BadVar),
        };

        let parsed_level = match max_level {
            None => DEFAULT_MAX_LEVEL,
            Some(VlcValue::Float(v)) => *v,
            Some(_) => return Err(VlcError::BadVar),
        };

        Ok(Self {
            buff_size: parsed_buff,
            max_level: parsed_level,
            channels,
        })
    }
}

/// Sanitizes `norm-max-level` to at least [`MIN_FMAX`], matching `if (f_max <= 0) f_max = MIN_FMAX`
/// (and guarding against `NaN`).
#[inline]
pub fn sanitize_max_level(max_level: f32) -> f32 {
    if max_level > 0.0 {
        max_level
    } else {
        MIN_FMAX
    }
}

/// Volume normalizer audio filter (`filter_sys_t` + `Open`/`DoWork`/`Close` in `normvol.c`).
#[derive(Debug, Clone)]
pub struct NormVolFilter {
    /// Number of buffers in the per-channel sliding window (`i_nb`).
    nb_buffers: usize,
    /// Per-channel sliding window of `sqrt(sum(sample^2))` values (`p_last`), length `channels * nb_buffers`.
    last: Vec<f32>,
    /// Maximum average level before attenuation is applied (`f_max`).
    max_level: f32,
    /// Number of audio channels.
    channels: usize,
    /// Pre-allocated per-channel energy sum scratch buffer (`pf_sum`).
    sum_scratch: Vec<f32>,
    /// Pre-allocated per-channel gain divisor scratch buffer (`pf_gain`).
    gain_scratch: Vec<f32>,
    /// Input audio format negotiated on `Open`.
    pub fmt_in: NormVolAudioFormat,
    /// Output audio format negotiated on `Open`.
    pub fmt_out: NormVolAudioFormat,
}

impl NormVolFilter {
    /// Initializes the volume normalizer filter (ports `Open`).
    pub fn open(config: NormVolConfig) -> VlcResult<Self> {
        let fmt = NormVolAudioFormat::new(48_000, u16::try_from(config.channels).map_err(|_| {
            VlcError::InvalidArg(format!("channel count {} exceeds u16::MAX", config.channels))
        })?);
        Self::open_with_format(fmt, config.buff_size, config.max_level)
    }

    /// Initializes the volume normalizer filter from an input [`NormVolAudioFormat`] (ports `Open`).
    pub fn open_with_format(
        mut fmt_in: NormVolAudioFormat,
        buff_size: usize,
        max_level: f32,
    ) -> VlcResult<Self> {
        let channels = fmt_in.nb_channels();
        if channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be greater than zero".to_string(),
            ));
        }
        if buff_size == 0 {
            return Err(VlcError::InvalidArg(format!(
                "{CFG_BUFF_SIZE} must be greater than zero"
            )));
        }

        let history_len = channels.checked_mul(buff_size).ok_or(VlcError::NoMem)?;
        let last = vec![0.0f32; history_len];
        let sum_scratch = vec![0.0f32; channels];
        let gain_scratch = vec![1.0f32; channels];

        fmt_in.format = VLC_CODEC_FL32;
        fmt_in.prepare();
        let fmt_out = fmt_in;

        Ok(Self {
            nb_buffers: buff_size,
            last,
            max_level: sanitize_max_level(max_level),
            channels,
            sum_scratch,
            gain_scratch,
            fmt_in,
            fmt_out,
        })
    }

    /// Updates `norm-max-level` at runtime (mirrors `var_GetFloat` in `DoWork`).
    pub fn set_max_level(&mut self, max_level: f32) {
        self.max_level = sanitize_max_level(max_level);
    }

    /// Returns the active sanitized `f_max` threshold.
    pub const fn max_level(&self) -> f32 {
        self.max_level
    }

    /// Returns the sliding window buffer count (`i_nb`).
    pub const fn buff_size(&self) -> usize {
        self.nb_buffers
    }

    /// Returns the number of audio channels.
    pub const fn channels(&self) -> usize {
        self.channels
    }

    /// Returns the per-channel sliding window history (`p_last`), indexed as `chan * buff_size + i`.
    pub fn history(&self) -> &[f32] {
        &self.last
    }

    /// Returns the gain divisors computed during the most recent `process_samples` / `do_work` call.
    pub fn last_gains(&self) -> &[f32] {
        &self.gain_scratch
    }

    /// Resets the sliding window history and gain divisors to their initial zero/unity state.
    pub fn reset(&mut self) {
        self.last.fill(0.0);
        self.sum_scratch.fill(0.0);
        self.gain_scratch.fill(1.0);
    }

    /// Normalizes interleaved `f32` samples in-place (core DSP loop of `DoWork`).
    pub fn process_samples(&mut self, samples: &mut [f32]) -> VlcResult<()> {
        if samples.len() % self.channels != 0 {
            return Err(VlcError::InvalidArg(format!(
                "sample buffer length {} is not divisible by {} channels",
                samples.len(),
                self.channels
            )));
        }

        self.sum_scratch.fill(0.0);

        // Calculate the energy sum sigma(value^2) per channel on this buffer.
        for frame in samples.chunks_exact(self.channels) {
            for (chan, &sample) in frame.iter().enumerate() {
                self.sum_scratch[chan] += sample * sample;
            }
        }

        let nb = self.nb_buffers;
        let nb_f32 = nb as f32;

        for chan in 0..self.channels {
            let base = chan * nb;
            // Shift our lastbuff left by 1 entry.
            if nb > 1 {
                self.last.copy_within((base + 1)..(base + nb), base);
            }

            // Insert the new entry: sqrt(sigma(value^2)).
            self.last[base + nb - 1] = (self.sum_scratch[chan] as f64).sqrt() as f32;
            self.sum_scratch[chan] = 0.0;

            // Compute average over the sliding window.
            let mut average = 0.0f32;
            for i in 0..nb {
                average += self.last[base + i];
            }
            average /= nb_f32;

            self.gain_scratch[chan] = if average > self.max_level {
                average / self.max_level
            } else {
                1.0
            };
        }

        // Apply per-channel attenuation in-place.
        for frame in samples.chunks_exact_mut(self.channels) {
            for (chan, sample) in frame.iter_mut().enumerate() {
                *sample /= self.gain_scratch[chan];
            }
        }

        Ok(())
    }

    /// Normalizes a [`VlcFrame`] containing native-endian `f32` interleaved PCM samples (ports `DoWork`).
    pub fn do_work(&mut self, mut buf: VlcFrame) -> VlcResult<VlcFrame> {
        let nb_samples = buf.nb_samples as usize;
        let total_samples = nb_samples
            .checked_mul(self.channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_string()))?;
        let needed_bytes = total_samples
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("byte size overflow".to_string()))?;

        if buf.data.len() < needed_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame buffer too small: need {needed_bytes} bytes for {nb_samples} samples x {} channels, got {}",
                self.channels,
                buf.data.len()
            )));
        }

        if total_samples == 0 {
            self.process_samples(&mut [])?;
            return Ok(buf);
        }

        let mut samples = Vec::with_capacity(total_samples);
        for chunk in buf.data[..needed_bytes].chunks_exact(4) {
            samples.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        self.process_samples(&mut samples)?;

        for (dst, &val) in buf.data[..needed_bytes]
            .chunks_exact_mut(4)
            .zip(samples.iter())
        {
            dst.copy_from_slice(&val.to_ne_bytes());
        }

        Ok(buf)
    }

    /// Releases filter resources (ports `Close`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validation() {
        assert_eq!(DEFAULT_BUFF_SIZE, 20);
        assert_eq!(DEFAULT_MAX_LEVEL, 2.0);
        assert_eq!(MIN_FMAX, 0.01);
        assert_eq!(VLC_CODEC_FL32.to_bytes(), *b"fl32");

        let zero_chan = NormVolFilter::open(NormVolConfig {
            buff_size: 4,
            max_level: 1.0,
            channels: 0,
        });
        assert!(matches!(zero_chan, Err(VlcError::InvalidArg(_))));

        let zero_buf = NormVolFilter::open(NormVolConfig {
            buff_size: 0,
            max_level: 1.0,
            channels: 2,
        });
        assert!(matches!(zero_buf, Err(VlcError::InvalidArg(_))));

        let clamped = NormVolFilter::open(NormVolConfig {
            buff_size: 4,
            max_level: -5.0,
            channels: 2,
        })
        .expect("valid filter");
        assert_eq!(clamped.max_level(), MIN_FMAX);

        let mut nan_clamped = clamped;
        nan_clamped.set_max_level(f32::NAN);
        assert_eq!(nan_clamped.max_level(), MIN_FMAX);
    }

    #[test]
    fn below_threshold_uses_unity_gain() {
        let mut filter = NormVolFilter::open(NormVolConfig {
            buff_size: 4,
            max_level: 2.0,
            channels: 2,
        })
        .expect("open filter");

        let original = [0.25f32, -0.5, 0.5, 0.25];
        let mut samples = original;
        filter.process_samples(&mut samples).expect("process");

        assert_eq!(filter.last_gains(), &[1.0, 1.0]);
        assert_eq!(samples, original);
    }

    #[test]
    fn normalizes_per_channel_independently_over_sliding_window() {
        let mut filter = NormVolFilter::open(NormVolConfig {
            buff_size: 2,
            max_level: 1.0,
            channels: 2,
        })
        .expect("open filter");

        // Buffer 1: ch0 = [3.0, 4.0] -> sqrt(25) = 5.0, avg over [0.0, 5.0] = 2.5 -> gain = 2.5.
        //           ch1 = [0.1, 0.2] -> sqrt(0.05) ~ 0.2236, avg ~ 0.1118 <= 1.0 -> gain = 1.0.
        let mut buf1 = [3.0f32, 0.1, 4.0, 0.2];
        filter.process_samples(&mut buf1).expect("buf1");

        assert!((filter.last_gains()[0] - 2.5).abs() < 1e-6);
        assert_eq!(filter.last_gains()[1], 1.0);
        assert!((buf1[0] - 1.2).abs() < 1e-6);
        assert!((buf1[1] - 0.1).abs() < 1e-6);
        assert!((buf1[2] - 1.6).abs() < 1e-6);
        assert!((buf1[3] - 0.2).abs() < 1e-6);

        // Buffer 2: ch0 = [5.0] -> window becomes [5.0, 5.0], avg = 5.0 -> gain = 5.0.
        //           ch1 = [0.1] -> stays below max_level -> gain = 1.0.
        let mut buf2 = [5.0f32, 0.1];
        filter.process_samples(&mut buf2).expect("buf2");

        assert!((filter.last_gains()[0] - 5.0).abs() < 1e-6);
        assert_eq!(filter.last_gains()[1], 1.0);
        assert!((buf2[0] - 1.0).abs() < 1e-6);
        assert!((buf2[1] - 0.1).abs() < 1e-6);
    }

    #[test]
    fn vlc_frame_do_work_roundtrip_and_bounds_check() {
        let mut filter = NormVolFilter::open(NormVolConfig {
            buff_size: 1,
            max_level: 1.0,
            channels: 1,
        })
        .expect("open mono filter");

        let input_samples = [2.0f32, 0.0];
        let mut raw = Vec::with_capacity(8);
        for s in input_samples {
            raw.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(raw);
        frame.nb_samples = 2;
        frame.pts = 123_456;
        frame.flags = 0x04;

        let out = filter.do_work(frame).expect("do_work");
        assert_eq!(out.pts, 123_456);
        assert_eq!(out.flags, 0x04);
        assert_eq!(out.nb_samples, 2);

        let s0 = f32::from_ne_bytes(out.data[0..4].try_into().unwrap());
        let s1 = f32::from_ne_bytes(out.data[4..8].try_into().unwrap());
        // sqrt(2^2 + 0^2) = 2.0 -> gain = 2.0 / 1.0 = 2.0 -> output [1.0, 0.0].
        assert!((s0 - 1.0).abs() < 1e-6);
        assert!(s1.abs() < 1e-6);

        let mut bad_frame = VlcFrame::new(vec![0u8; 4]);
        bad_frame.nb_samples = 2;
        assert!(matches!(
            filter.do_work(bad_frame),
            Err(VlcError::InvalidArg(_))
        ));

        filter.close();
    }
}
