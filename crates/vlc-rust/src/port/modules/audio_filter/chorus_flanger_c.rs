//! Pure-Rust port of `videolan/vlc`: `modules/audio_filter/chorus_flanger.c`.
//!
//! Basic chorus / flanger / delay audio filter.
//!
//! Upstream provenance:
//! - Original C source: `modules/audio_filter/chorus_flanger.c`
//! - Copyright (C) 2009-12 VLC authors and VideoLAN
//! - Authors: Srikanth Raju, Sukrit Sangwan
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Module description string (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Sound Delay";
/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Delay";
/// Module help string (`set_help`).
pub const MODULE_HELP: &str = "Add a delay effect to the sound";
/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "delay";
/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "audio filter";
/// Module capability score (`set_capability`).
pub const MODULE_SCORE: i32 = 0;

/// FourCC for 32-bit little-endian floating point PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Variable name for average delay time in milliseconds.
pub const CFG_DELAY_TIME: &str = "delay-time";
/// Variable name for maximum sweep depth in milliseconds.
pub const CFG_SWEEP_DEPTH: &str = "sweep-depth";
/// Variable name for sweep rate in milliseconds shift per second of play.
pub const CFG_SWEEP_RATE: &str = "sweep-rate";
/// Variable name for feedback loop gain.
pub const CFG_FEEDBACK_GAIN: &str = "feedback-gain";
/// Variable name for delayed (wet) signal level.
pub const CFG_WET_MIX: &str = "wet-mix";
/// Variable name for input (dry) signal level.
pub const CFG_DRY_MIX: &str = "dry-mix";

/// Default average delay time in milliseconds.
pub const DEFAULT_DELAY_TIME: f32 = 20.0;
/// Default maximum sweep depth in milliseconds.
pub const DEFAULT_SWEEP_DEPTH: f32 = 6.0;
/// Default sweep rate in ms/s.
pub const DEFAULT_SWEEP_RATE: f32 = 6.0;
/// Default feedback gain.
pub const DEFAULT_FEEDBACK_GAIN: f32 = 0.5;
/// Minimum allowed feedback gain from module descriptor.
pub const MIN_FEEDBACK_GAIN: f32 = -0.9;
/// Maximum allowed feedback gain from module descriptor.
pub const MAX_FEEDBACK_GAIN: f32 = 0.9;
/// Default wet mix level.
pub const DEFAULT_WET_MIX: f32 = 0.4;
/// Minimum allowed wet mix level from module descriptor.
pub const MIN_WET_MIX: f32 = -0.999;
/// Maximum allowed wet mix level from module descriptor.
pub const MAX_WET_MIX: f32 = 0.999;
/// Default dry mix level.
pub const DEFAULT_DRY_MIX: f32 = 0.4;
/// Minimum allowed dry mix level from module descriptor.
pub const MIN_DRY_MIX: f32 = -0.999;
/// Maximum allowed dry mix level from module descriptor.
pub const MAX_DRY_MIX: f32 = 0.999;

/// Denormal / noise-floor threshold (`2^-24`, sufficient for 24-bit DACs).
pub const SMALL_VALUE: f32 = 1.0 / 16_777_216.0;

/// Returns the small-amplitude cutoff (`1.0 / 16777216.0`).
#[inline]
pub const fn small_value() -> f32 {
    SMALL_VALUE
}

/// Eliminates sub-threshold amplitudes to prevent denormal / residual noise.
#[inline]
pub fn sanitize(value: &mut f32) {
    if value.abs() < small_value() {
        *value = 0.0;
    }
}

/// Audio stream format descriptor matching fields used by `chorus_flanger.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 44_100,
            channels: 2,
        }
    }
}

impl AudioFormat {
    /// Creates a new audio format descriptor.
    pub const fn new(format: VlcFourcc, rate: u32, channels: u16) -> Self {
        Self {
            format,
            rate,
            channels,
        }
    }
}

/// Configuration parameters for [`ChorusFlangerFilter`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChorusFlangerConfig {
    /// Average delay time in milliseconds (`delay-time`).
    pub delay_time: f32,
    /// Maximum sweep depth in milliseconds (`sweep-depth`).
    pub sweep_depth: f32,
    /// Sweep rate in milliseconds shift per second (`sweep-rate`).
    pub sweep_rate: f32,
    /// Feedback loop gain (`feedback-gain`).
    pub feedback_gain: f32,
    /// Delayed signal level (`wet-mix`).
    pub wet_level: f32,
    /// Input signal level (`dry-mix`).
    pub dry_level: f32,
}

impl Default for ChorusFlangerConfig {
    fn default() -> Self {
        Self {
            delay_time: DEFAULT_DELAY_TIME,
            sweep_depth: DEFAULT_SWEEP_DEPTH,
            sweep_rate: DEFAULT_SWEEP_RATE,
            feedback_gain: DEFAULT_FEEDBACK_GAIN,
            wet_level: DEFAULT_WET_MIX,
            dry_level: DEFAULT_DRY_MIX,
        }
    }
}

/// Chorus / flanger / delay audio filter state (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChorusFlangerFilter {
    cumulative: i32,
    channels: usize,
    sample_rate: u32,
    delay_time: f32,
    feedback_gain: f32,
    wet_level: f32,
    dry_level: f32,
    sweep_depth: f32,
    sweep_rate: f32,
    offset: f32,
    step: i32,
    temp: f32,
    sin_multiplier: f32,
    delay_line: Vec<f32>,
    write_idx: usize,
    output_format: AudioFormat,
}

impl ChorusFlangerFilter {
    /// Initializes and opens the chorus/flanger filter (`Open`).
    ///
    /// Sets `fmt_in.format` to [`VLC_CODEC_FL32`] on success.
    pub fn open(fmt_in: &mut AudioFormat, config: ChorusFlangerConfig) -> VlcResult<Self> {
        if config.delay_time < 0.0 {
            return Err(VlcError::Generic("Delay Time is invalid".to_owned()));
        }
        if config.sweep_depth > config.delay_time || config.sweep_depth < 0.0 {
            return Err(VlcError::Generic("Sweep Depth is invalid".to_owned()));
        }
        if config.sweep_rate < 0.0 {
            return Err(VlcError::Generic("Sweep Rate is invalid".to_owned()));
        }

        let channels = usize::from(fmt_in.channels);
        let sample_rate = fmt_in.rate;
        let buffer_length = compute_buffer_length(
            channels,
            sample_rate,
            config.delay_time,
            config.sweep_depth,
        )?;

        let delay_line = vec![0.0_f32; buffer_length];
        let step = if config.sweep_rate > 0.0 { 1 } else { 0 };
        let sin_multiplier = compute_sin_multiplier(
            config.sweep_rate,
            config.sweep_depth,
            sample_rate,
        );

        fmt_in.format = VLC_CODEC_FL32;

        Ok(Self {
            cumulative: 0,
            channels,
            sample_rate,
            delay_time: config.delay_time,
            feedback_gain: config.feedback_gain,
            wet_level: config.wet_level,
            dry_level: config.dry_level,
            sweep_depth: config.sweep_depth,
            sweep_rate: config.sweep_rate,
            offset: 0.0,
            step,
            temp: 0.0,
            sin_multiplier,
            delay_line,
            write_idx: 0,
            output_format: *fmt_in,
        })
    }

    /// Initializes the filter with default VLC parameters.
    pub fn open_with_defaults(fmt_in: &mut AudioFormat) -> VlcResult<Self> {
        Self::open(fmt_in, ChorusFlangerConfig::default())
    }

    /// Returns the negotiated output audio format (`fmt_out.audio`).
    pub const fn output_format(&self) -> AudioFormat {
        self.output_format
    }

    /// Processes an interleaved `f32` PCM frame (`VlcFrame`) in place (`DoWork`).
    pub fn do_work(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        let sample_stride = self
            .channels
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("channel byte stride overflow".to_owned()))?;
        if sample_stride == 0 {
            return Err(VlcError::InvalidArg("channel count cannot be zero".to_owned()));
        }

        let nb_samples = if frame.nb_samples > 0 {
            frame.nb_samples as usize
        } else {
            frame.data.len() / sample_stride
        };
        let required_bytes = nb_samples
            .checked_mul(sample_stride)
            .ok_or_else(|| VlcError::InvalidArg("frame byte count overflow".to_owned()))?;

        if frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame buffer too small: need {required_bytes} bytes, got {}",
                frame.data.len()
            )));
        }

        let mut samples = Vec::with_capacity(nb_samples * self.channels);
        for chunk in frame.data[..required_bytes].chunks_exact(4) {
            samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        self.process_samples(&mut samples)?;

        for (dst, &sample) in frame.data[..required_bytes]
            .chunks_exact_mut(4)
            .zip(samples.iter())
        {
            dst.copy_from_slice(&sample.to_le_bytes());
        }

        Ok(())
    }

    /// Processes interleaved `f32` samples in place, returning the number of frames processed.
    pub fn process_samples(&mut self, samples: &mut [f32]) -> VlcResult<usize> {
        if self.channels == 0 {
            return Err(VlcError::InvalidArg("channel count cannot be zero".to_owned()));
        }
        if samples.len() % self.channels != 0 {
            return Err(VlcError::InvalidArg(format!(
                "sample slice length {} is not a multiple of {} channels",
                samples.len(),
                self.channels
            )));
        }

        let nb_samples = samples.len() / self.channels;
        let max_offset = (self.sweep_depth * (self.sample_rate as f32) / 1000.0).floor() as i32;
        let ring_len = self.delay_line.len().saturating_sub(self.channels);

        for frame_idx in 0..nb_samples {
            let frame_base = frame_idx * self.channels;

            self.cumulative = self.cumulative.wrapping_add(self.step);
            self.offset = ((self.cumulative as f32) * self.sin_multiplier).sin()
                * (self.sweep_depth * (self.sample_rate as f32) / 1000.0).floor();

            if self.step.abs() > 0 && self.sweep_rate > 0.0 {
                let pos_limit =
                    (self.sweep_depth * (self.sample_rate as f32) / self.sweep_rate).floor();
                if (self.cumulative as f32) >= pos_limit {
                    self.offset = max_offset as f32;
                    self.step = -self.step;
                }
                let neg_limit =
                    (-1.0 * self.sweep_depth * (self.sample_rate as f32) / self.sweep_rate).floor();
                if (self.cumulative as f32) <= neg_limit {
                    self.offset = -(max_offset as f32);
                    self.step = -self.step;
                }
            }

            let offset = self.offset.floor() as i32;
            let ptr_idx = if ring_len == 0 {
                0
            } else {
                let raw = self.write_idx as isize
                    + (max_offset as isize - offset as isize) * (self.channels as isize);
                raw.rem_euclid(ring_len as isize) as usize
            };

            for chan in 0..self.channels {
                let mut temp = self.delay_line[ptr_idx + chan];
                sanitize(&mut temp);

                let in_sample = samples[frame_base + chan];
                let out_sample = self.dry_level * in_sample + self.wet_level * temp;
                samples[frame_base + chan] = out_sample;

                // Upstream chorus_flanger.c aliases p_in and p_out to p_in_buf->p_buffer,
                // so the feedback write observes the newly updated sample in p_out[i_chan].
                self.delay_line[self.write_idx + chan] = out_sample + self.feedback_gain * temp;
            }

            if self.write_idx == 0 && self.delay_line.len() >= self.channels {
                let tail_start = self.delay_line.len() - self.channels;
                for chan in 0..self.channels {
                    self.delay_line[tail_start + chan] = self.delay_line[chan];
                }
            }

            self.write_idx += self.channels;
            if self.write_idx >= ring_len {
                self.write_idx = 0;
            }
        }

        Ok(nb_samples)
    }

    /// Updates filter parameters dynamically (`paramCallback`).
    ///
    /// Invalid out-of-range values are ignored without error, matching upstream VLC.
    pub fn param_callback(
        &mut self,
        var_name: &str,
        old_val: VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        let new_float = extract_float(&new_val)?;

        if var_name.starts_with(CFG_DELAY_TIME) {
            if new_float < 0.0 {
                return Ok(());
            }
            self.delay_time = new_float;
            if !self.reallocate_buffer() {
                if let VlcValue::Float(old_float) = old_val {
                    self.delay_time = old_float;
                }
                let _ = self.reallocate_buffer();
            }
        } else if var_name.starts_with(CFG_SWEEP_DEPTH) {
            if new_float < 0.0 || new_float > self.delay_time {
                return Ok(());
            }
            self.sweep_depth = new_float;
            if !self.reallocate_buffer() {
                if let VlcValue::Float(old_float) = old_val {
                    self.sweep_depth = old_float;
                }
                let _ = self.reallocate_buffer();
            }
        } else if var_name.starts_with(CFG_SWEEP_RATE) {
            if new_float > self.sweep_depth {
                return Ok(());
            }
            self.sweep_rate = new_float;
            self.sin_multiplier =
                compute_sin_multiplier(self.sweep_rate, self.sweep_depth, self.sample_rate);
        } else if var_name.starts_with(CFG_FEEDBACK_GAIN) {
            self.feedback_gain = new_float;
        } else if var_name.starts_with(CFG_WET_MIX) {
            self.wet_level = new_float;
        } else if var_name.starts_with(CFG_DRY_MIX) {
            self.dry_level = new_float;
        }

        Ok(())
    }

    /// Reallocates the circular delay line buffer when delay time or sweep depth changes.
    fn reallocate_buffer(&mut self) -> bool {
        let Ok(new_length) = compute_buffer_length(
            self.channels,
            self.sample_rate,
            self.delay_time,
            self.sweep_depth,
        ) else {
            return false;
        };

        self.delay_line.resize(new_length, 0.0);
        let ring_len = self.delay_line.len().saturating_sub(self.channels);
        if self.write_idx >= ring_len {
            self.write_idx = 0;
        }
        true
    }

    /// Releases the filter (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns the number of audio channels.
    pub const fn channels(&self) -> usize {
        self.channels
    }

    /// Returns the sample rate in Hz.
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the configured average delay time in ms.
    pub const fn delay_time(&self) -> f32 {
        self.delay_time
    }

    /// Returns the configured sweep depth in ms.
    pub const fn sweep_depth(&self) -> f32 {
        self.sweep_depth
    }

    /// Returns the configured sweep rate in ms/s.
    pub const fn sweep_rate(&self) -> f32 {
        self.sweep_rate
    }

    /// Returns the configured feedback gain.
    pub const fn feedback_gain(&self) -> f32 {
        self.feedback_gain
    }

    /// Returns the configured wet mix level.
    pub const fn wet_level(&self) -> f32 {
        self.wet_level
    }

    /// Returns the configured dry mix level.
    pub const fn dry_level(&self) -> f32 {
        self.dry_level
    }

    /// Returns the delay line buffer length in `f32` samples.
    pub fn buffer_length(&self) -> usize {
        self.delay_line.len()
    }

    /// Returns the current oscillator sine multiplier.
    pub const fn sin_multiplier(&self) -> f32 {
        self.sin_multiplier
    }

    /// Returns the cumulative sample counter.
    pub const fn cumulative(&self) -> i32 {
        self.cumulative
    }

    /// Returns the current oscillator step direction (`-1`, `0`, or `1`).
    pub const fn step(&self) -> i32 {
        self.step
    }

    /// Returns the current LFO offset in samples.
    pub const fn offset(&self) -> f32 {
        self.offset
    }

    /// Returns the current write index into `delay_line`.
    pub const fn write_index(&self) -> usize {
        self.write_idx
    }

    /// Returns an immutable view of the internal circular delay line buffer.
    pub fn delay_line(&self) -> &[f32] {
        &self.delay_line
    }
}

fn compute_buffer_length(
    channels: usize,
    sample_rate: u32,
    delay_time: f32,
    sweep_depth: f32,
) -> VlcResult<usize> {
    let frames = ((delay_time + sweep_depth) * (sample_rate as f32) / 1000.0) as isize + 1;
    let total = (channels as isize).saturating_mul(frames);
    if total <= 0 {
        return Err(VlcError::Generic(
            "Delay-time, Sample rate or Channels was incorrect".to_owned(),
        ));
    }
    Ok(total as usize)
}

fn compute_sin_multiplier(sweep_rate: f32, sweep_depth: f32, sample_rate: u32) -> f32 {
    if sweep_depth < small_value() || (sample_rate as f32) < small_value() {
        0.0
    } else {
        11.0 * sweep_rate / (7.0 * sweep_depth * (sample_rate as f32))
    }
}

fn extract_float(val: &VlcValue) -> VlcResult<f32> {
    match val {
        VlcValue::Float(v) => Ok(*v),
        _ => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_parameters_and_sets_fl32() {
        let mut fmt = AudioFormat::new(VlcFourcc::from_bytes(*b"s16l"), 44_100, 2);

        let bad_delay = ChorusFlangerConfig {
            delay_time: -1.0,
            ..Default::default()
        };
        assert!(matches!(
            ChorusFlangerFilter::open(&mut fmt, bad_delay),
            Err(VlcError::Generic(_))
        ));

        let bad_depth = ChorusFlangerConfig {
            delay_time: 10.0,
            sweep_depth: 12.0,
            ..Default::default()
        };
        assert!(matches!(
            ChorusFlangerFilter::open(&mut fmt, bad_depth),
            Err(VlcError::Generic(_))
        ));

        let bad_rate = ChorusFlangerConfig {
            sweep_rate: -0.5,
            ..Default::default()
        };
        assert!(matches!(
            ChorusFlangerFilter::open(&mut fmt, bad_rate),
            Err(VlcError::Generic(_))
        ));

        let mut zero_chan_fmt = AudioFormat::new(VLC_CODEC_FL32, 44_100, 0);
        assert!(matches!(
            ChorusFlangerFilter::open_with_defaults(&mut zero_chan_fmt),
            Err(VlcError::Generic(_))
        ));

        let filter = ChorusFlangerFilter::open_with_defaults(&mut fmt).expect("valid defaults");
        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(filter.output_format(), fmt);
        assert_eq!(filter.channels(), 2);
        assert_eq!(filter.sample_rate(), 44_100);
        assert_eq!(filter.step(), 1);
        let expected_len = 2 * (((20.0_f32 + 6.0_f32) * 44_100.0_f32 / 1000.0_f32) as usize + 1);
        assert_eq!(filter.buffer_length(), expected_len);
        let expected_mul = 11.0 * 6.0 / (7.0 * 6.0 * 44_100.0);
        assert!((filter.sin_multiplier() - expected_mul).abs() < 1e-12);
    }

    #[test]
    fn small_value_and_sanitize_threshold() {
        assert_eq!(small_value(), 1.0 / 16_777_216.0);

        let mut tiny_pos = small_value() * 0.5;
        let mut tiny_neg = -small_value() * 0.5;
        let mut keep = small_value() * 2.0;

        sanitize(&mut tiny_pos);
        sanitize(&mut tiny_neg);
        sanitize(&mut keep);

        assert_eq!(tiny_pos, 0.0);
        assert_eq!(tiny_neg, 0.0);
        assert_eq!(keep, small_value() * 2.0);
    }

    #[test]
    fn do_work_processes_frame_and_produces_delayed_wet_signal() {
        let mut fmt = AudioFormat::new(VLC_CODEC_FL32, 1000, 1);
        let cfg = ChorusFlangerConfig {
            delay_time: 1.0,
            sweep_depth: 0.0,
            sweep_rate: 0.0,
            feedback_gain: 0.5,
            wet_level: 0.5,
            dry_level: 0.5,
        };
        let mut filter = ChorusFlangerFilter::open(&mut fmt, cfg).expect("open filter");
        assert_eq!(filter.buffer_length(), 2);

        let input = [1.0_f32, 0.0_f32, 0.0_f32];
        let mut data = Vec::with_capacity(input.len() * 4);
        for s in input {
            data.extend_from_slice(&s.to_le_bytes());
        }

        let mut frame = VlcFrame {
            data,
            pts: vlc_tick_from_ms(10),
            dts: vlc_tick_from_ms(10),
            length: vlc_tick_from_ms(3),
            flags: 7,
            nb_samples: 3,
        };

        filter.do_work(&mut frame).expect("do_work");

        assert_eq!(frame.pts, vlc_tick_from_ms(10));
        assert_eq!(frame.dts, vlc_tick_from_ms(10));
        assert_eq!(frame.length, vlc_tick_from_ms(3));
        assert_eq!(frame.flags, 7);
        assert_eq!(frame.nb_samples, 3);

        let out: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        // Frame 0: dry = 0.5 * 1.0, delay line = 0.5 written to ring[0]
        // Frame 1: reads ring[0] (0.5), out = 0.5 * 0 + 0.5 * 0.5 = 0.25, writes 0.25 + 0.5*0.5 = 0.5
        // Frame 2: reads ring[0] (0.5), out = 0.25
        assert!((out[0] - 0.5).abs() < 1e-6);
        assert!((out[1] - 0.25).abs() < 1e-6);
        assert!((out[2] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn sweep_oscillator_and_param_callback_update_state() {
        let mut fmt = AudioFormat::new(VLC_CODEC_FL32, 1000, 1);
        let cfg = ChorusFlangerConfig {
            delay_time: 10.0,
            sweep_depth: 2.0,
            sweep_rate: 1000.0,
            feedback_gain: 0.25,
            wet_level: 0.5,
            dry_level: 0.5,
        };
        let mut filter = ChorusFlangerFilter::open(&mut fmt, cfg).expect("open filter");
        assert_eq!(filter.step(), 1);

        // pos_limit = floor(2.0 * 1000 / 1000) = 2; after 2 samples, step flips to -1.
        let mut buf = [0.0_f32; 3];
        filter.process_samples(&mut buf).expect("process sweep");
        assert_eq!(filter.step(), -1);
        assert_eq!(filter.cumulative(), 1);

        // Invalid negative delay-time is ignored.
        filter
            .param_callback(
                CFG_DELAY_TIME,
                VlcValue::Float(10.0),
                VlcValue::Float(-5.0),
            )
            .expect("ignore negative delay");
        assert_eq!(filter.delay_time(), 10.0);

        // Increasing delay-time grows buffer and zero-initializes new region.
        let old_len = filter.buffer_length();
        filter
            .param_callback(
                CFG_DELAY_TIME,
                VlcValue::Float(10.0),
                VlcValue::Float(20.0),
            )
            .expect("grow delay line");
        assert_eq!(filter.delay_time(), 20.0);
        assert!(filter.buffer_length() > old_len);
        assert!(filter.delay_line()[old_len..].iter().all(|&s| s == 0.0));

        // sweep-depth > delay-time is ignored.
        filter
            .param_callback(
                CFG_SWEEP_DEPTH,
                VlcValue::Float(2.0),
                VlcValue::Float(25.0),
            )
            .expect("ignore excessive sweep depth");
        assert_eq!(filter.sweep_depth(), 2.0);

        // Updating sweep-rate updates sin_multiplier; mix and feedback update directly.
        filter
            .param_callback(
                CFG_SWEEP_RATE,
                VlcValue::Float(1000.0),
                VlcValue::Float(1.0),
            )
            .expect("update sweep rate");
        assert_eq!(filter.sweep_rate(), 1.0);
        let expected_mul = 11.0 * 1.0 / (7.0 * 2.0 * 1000.0);
        assert!((filter.sin_multiplier() - expected_mul).abs() < 1e-12);

        filter
            .param_callback(
                CFG_FEEDBACK_GAIN,
                VlcValue::Float(0.25),
                VlcValue::Float(0.75),
            )
            .expect("update feedback");
        filter
            .param_callback(CFG_WET_MIX, VlcValue::Float(0.5), VlcValue::Float(0.8))
            .expect("update wet");
        filter
            .param_callback(CFG_DRY_MIX, VlcValue::Float(0.5), VlcValue::Float(0.2))
            .expect("update dry");
        assert_eq!(filter.feedback_gain(), 0.75);
        assert_eq!(filter.wet_level(), 0.8);
        assert_eq!(filter.dry_level(), 0.2);

        filter.close();
    }
}
