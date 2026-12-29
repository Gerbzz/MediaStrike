//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/gate.c` (noise gate audio filter).
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/gate.c`
//! - Copyright © 2025 VLC authors and VideoLAN
//! - Author: Paschalis Melissas <melissaspaschalis@gmail.com>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Native-endian 32-bit float PCM codec (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Native-endian 32-bit float PCM codec (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Module descriptor metadata matching `vlc_module_begin()` in `gate.c`.
pub const MODULE_SHORTNAME: &str = "Noise Gate";
pub const MODULE_DESCRIPTION: &str = "Noise gate audio filter";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "gate";

/// VLC configuration variable names and ranges.
pub const CFG_THRESHOLD: &str = "gate-threshold";
pub const DEFAULT_THRESHOLD_DB: f32 = -30.0;
pub const MIN_THRESHOLD_DB: f32 = -60.0;
pub const MAX_THRESHOLD_DB: f32 = 0.0;
pub const THRESHOLD_TEXT: &str = "Threshold";
pub const THRESHOLD_LONGTEXT: &str = "Threshold level in dB (negative values)";

pub const CFG_ATTACK: &str = "gate-attack";
pub const DEFAULT_ATTACK_MS: f32 = 50.0;
pub const MIN_ATTACK_MS: f32 = 10.0;
pub const MAX_ATTACK_MS: f32 = 500.0;
pub const ATTACK_TEXT: &str = "Attack time";
pub const ATTACK_LONGTEXT: &str = "Attack time in milliseconds";

pub const CFG_RELEASE: &str = "gate-release";
pub const DEFAULT_RELEASE_MS: f32 = 300.0;
pub const MIN_RELEASE_MS: f32 = 50.0;
pub const MAX_RELEASE_MS: f32 = 1000.0;
pub const RELEASE_TEXT: &str = "Release time";
pub const RELEASE_LONGTEXT: &str = "Release time in milliseconds";

pub const CFG_SMOOTHING_TIME: &str = "smoothing-time";
pub const DEFAULT_SMOOTHING_TIME_MS: f32 = 10.0;
pub const MIN_SMOOTHING_TIME_MS: f32 = 1.0;
pub const MAX_SMOOTHING_TIME_MS: f32 = 30.0;
pub const SMOOTHING_TEXT: &str = "Smoothing time";
pub const SMOOTHING_LONGTEXT: &str = "Amount of time for the smoothed response in milliseconds";

/// Audio format and user-configured parameters used to initialize [`GateFilter`].
#[derive(Debug, Clone, PartialEq)]
pub struct GateConfig {
    /// Input audio sample format (must be [`VLC_CODEC_FL32`]).
    pub format: VlcFourcc,
    /// Number of interleaved audio channels.
    pub channels: usize,
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Gate threshold in dB (`gate-threshold`).
    pub thresh: f32,
    /// Attack time in milliseconds (`gate-attack`).
    pub attack: f32,
    /// Release time in milliseconds (`gate-release`).
    pub release: f32,
    /// Exponential smoothing time constant in milliseconds (`smoothing-time`).
    pub smoothing_time: f32,
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            channels: 2,
            sample_rate: 48_000,
            thresh: DEFAULT_THRESHOLD_DB,
            attack: DEFAULT_ATTACK_MS,
            release: DEFAULT_RELEASE_MS,
            smoothing_time: DEFAULT_SMOOTHING_TIME_MS,
        }
    }
}

impl GateConfig {
    /// Apply a `VlcValue` configuration option by VLC variable name.
    pub fn apply_var(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        let fval = match value {
            VlcValue::Float(v) => *v,
            VlcValue::Int(v) => *v as f32,
            _ => return Err(VlcError::BadVar),
        };
        match name {
            CFG_THRESHOLD => self.thresh = fval,
            CFG_ATTACK => self.attack = fval,
            CFG_RELEASE => self.release = fval,
            CFG_SMOOTHING_TIME => self.smoothing_time = fval,
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }
}

/// Converts a decibel value to a linear amplitude ratio (`10^(db / 20)`).
#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0_f32)
}

/// Computes the exponential smoothing factor `alpha = 1 - exp(-dt / tau)`
/// for power estimation, given `sample_rate` (Hz) and `smoothing_time` (ms).
#[inline]
pub fn set_alpha(sample_rate: u32, smoothing_time: f32) -> f32 {
    let time_constant_sec = smoothing_time / 1000.0_f32;
    let delta_t = 1.0_f32 / (sample_rate as f32);
    let tau_normalizer = -delta_t / time_constant_sec;
    1.0_f32 - tau_normalizer.exp()
}

/// Noise gate audio filter state (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct GateFilter {
    /// Time to estimate power [ms] (`smoothing-time`).
    pub time: f32,
    /// Threshold [dB].
    pub thresh: f32,
    /// Attack time [ms].
    pub attack: f32,
    /// Release time [ms].
    pub release: f32,
    /// Estimated power level per channel.
    pub pow: Vec<f32>,
    /// Current gain per channel (for smooth transitions).
    pub gain: Vec<f32>,
    /// Number of interleaved audio channels.
    pub channels: usize,
    /// Forgetting/smoothing factor for power estimation (Anders Johansson approach).
    pub alpha: f32,
    /// Threshold in the linear power domain (`db_to_linear(thresh)^2`).
    pub thresh_linear: f32,
    /// Attack factor for gain smoothing.
    pub attack_factor: f32,
    /// Release factor for gain smoothing.
    pub release_factor: f32,
}

impl GateFilter {
    /// Initializes a [`GateFilter`] from `config`, mirroring `Open()` in `gate.c`.
    pub fn open(config: &GateConfig) -> VlcResult<Self> {
        if config.format != VLC_CODEC_FL32 {
            return Err(VlcError::Generic("unsupported format".to_owned()));
        }

        if config.sample_rate == 0 {
            return Err(VlcError::InvalidArg("sample rate is zero".to_owned()));
        }

        if config.smoothing_time <= 0.0_f32 {
            return Err(VlcError::InvalidArg(format!(
                "Invalid smoothing time ({}), smoothing time must be between 1 and 30 ms",
                config.smoothing_time
            )));
        }

        let thresh_lin = db_to_linear(config.thresh);
        let thresh_linear = thresh_lin * thresh_lin;

        let sample_rate_f = config.sample_rate as f32;
        let attack_samples = (sample_rate_f * config.attack) / 1000.0_f32;
        let release_samples = (sample_rate_f * config.release) / 1000.0_f32;

        let attack_factor = if attack_samples > 0.0_f32 {
            1.0_f32 / attack_samples
        } else {
            1.0_f32
        };
        let release_factor = if release_samples > 0.0_f32 {
            1.0_f32 / release_samples
        } else {
            1.0_f32
        };

        let alpha = set_alpha(config.sample_rate, config.smoothing_time);
        let pow = vec![0.0_f32; config.channels];
        let gain = vec![1.0_f32; config.channels];

        Ok(Self {
            time: config.smoothing_time,
            thresh: config.thresh,
            attack: config.attack,
            release: config.release,
            pow,
            gain,
            channels: config.channels,
            alpha,
            thresh_linear,
            attack_factor,
            release_factor,
        })
    }

    /// Processes interleaved `f32` audio samples in-place, mirroring `Process()` in `gate.c`.
    ///
    /// Returns the number of sample frames processed. Any trailing incomplete frame
    /// (`samples.len() % channels != 0`) is left untouched.
    pub fn process_samples(&mut self, samples: &mut [f32]) -> usize {
        if self.channels == 0 || samples.is_empty() {
            return 0;
        }

        let nb_samples = samples.len() / self.channels;
        if nb_samples == 0 {
            return 0;
        }

        let total = nb_samples * self.channels;
        for ch in 0..self.channels {
            let mut i = ch;
            while i < total {
                let x = samples[i];
                let sample_pow = x * x;

                // Update power estimate with low-pass filter
                self.pow[ch] = (1.0_f32 - self.alpha) * self.pow[ch] + sample_pow * self.alpha;

                // Determine target gain
                let target_gain = if self.pow[ch] < self.thresh_linear {
                    0.0_f32
                } else {
                    1.0_f32
                };

                // Calculate gain delta
                let gain_delta = target_gain - self.gain[ch];

                // Apply smoothing to gain changes
                let gain_change_factor = if gain_delta > 0.0_f32 {
                    self.attack_factor
                } else {
                    self.release_factor
                };

                // Smoothly adjust gain
                self.gain[ch] += gain_change_factor * gain_delta;

                // Apply gain to sample
                samples[i] = x * self.gain[ch];

                i += self.channels;
            }
        }

        nb_samples
    }

    /// Processes a [`VlcFrame`] containing interleaved native-endian `f32` samples in-place.
    pub fn process(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        if frame.nb_samples == 0 || self.channels == 0 {
            return Ok(());
        }

        let nb_samples = frame.nb_samples as usize;
        let sample_count = nb_samples
            .checked_mul(self.channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_owned()))?;
        let required_bytes = sample_count
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("byte length overflow".to_owned()))?;

        if frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame buffer too small: got {} bytes, need {} bytes",
                frame.data.len(),
                required_bytes
            )));
        }

        let mut samples = Vec::with_capacity(sample_count);
        for chunk in frame.data[..required_bytes].chunks_exact(4) {
            samples.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        self.process_samples(&mut samples);

        for (chunk, sample) in frame.data[..required_bytes]
            .chunks_exact_mut(4)
            .zip(samples.into_iter())
        {
            chunk.copy_from_slice(&sample.to_ne_bytes());
        }

        Ok(())
    }

    /// Resets per-channel power estimates and restores initial unity gains.
    pub fn reset(&mut self) {
        self.pow.fill(0.0_f32);
        self.gain.fill(1.0_f32);
    }

    /// Closes and drops the filter state, mirroring `Close()` in `gate.c`.
    pub fn close(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_to_linear_and_set_alpha() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
        assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-6);
        assert!((db_to_linear(-60.0) - 0.001).abs() < 1e-6);

        let alpha = set_alpha(48_000, 10.0);
        let expected = 1.0_f32 - (-1.0_f32 / (48_000.0_f32 * 0.01_f32)).exp();
        assert!((alpha - expected).abs() < 1e-7);
        assert!(alpha > 0.0 && alpha < 1.0);
    }

    #[test]
    fn test_open_validation_and_initial_state() {
        let bad_fmt = GateConfig {
            format: VlcFourcc::from_bytes(*b"s16l"),
            ..GateConfig::default()
        };
        assert!(matches!(GateFilter::open(&bad_fmt), Err(VlcError::Generic(_))));

        let zero_rate = GateConfig {
            sample_rate: 0,
            ..GateConfig::default()
        };
        assert!(matches!(GateFilter::open(&zero_rate), Err(VlcError::InvalidArg(_))));

        let bad_smoothing = GateConfig {
            smoothing_time: 0.0,
            ..GateConfig::default()
        };
        assert!(matches!(
            GateFilter::open(&bad_smoothing),
            Err(VlcError::InvalidArg(_))
        ));

        let filter = GateFilter::open(&GateConfig::default()).expect("default config should open");
        assert_eq!(filter.channels, 2);
        assert_eq!(filter.pow, vec![0.0, 0.0]);
        assert_eq!(filter.gain, vec![1.0, 1.0]);
        assert!((filter.thresh_linear - 0.001).abs() < 1e-6);
    }

    #[test]
    fn test_gate_attenuates_quiet_and_recovers_on_loud() {
        let cfg = GateConfig {
            format: VLC_CODEC_FL32,
            channels: 1,
            sample_rate: 1_000,
            thresh: -20.0, // linear 0.1, power 0.01
            attack: 10.0,  // attack_factor = 1 / 10 = 0.1
            release: 50.0, // release_factor = 1 / 50 = 0.02
            smoothing_time: 1.0,
        };
        let mut filter = GateFilter::open(&cfg).expect("open should succeed");

        // Feed quiet signal well below -20 dB threshold: gain must decay smoothly toward 0.
        let mut quiet = vec![0.01_f32; 200];
        let processed = filter.process_samples(&mut quiet);
        assert_eq!(processed, 200);
        assert!(filter.gain[0] < 0.05);
        assert!(quiet[199].abs() < quiet[0].abs());

        // Feed loud signal well above -20 dB threshold: gain must attack back toward 1.
        let mut loud = vec![0.5_f32; 100];
        filter.process_samples(&mut loud);
        assert!(filter.gain[0] > 0.95);
        assert!(loud[99] > 0.45);
    }

    #[test]
    fn test_process_vlc_frame_and_apply_var() {
        let mut cfg = GateConfig {
            sample_rate: 48_000,
            channels: 2,
            ..GateConfig::default()
        };
        cfg.apply_var(CFG_THRESHOLD, &VlcValue::Float(-20.0))
            .expect("known float var");
        assert!(matches!(
            cfg.apply_var("unknown-var", &VlcValue::Float(1.0)),
            Err(VlcError::NoVar)
        ));

        let mut filter = GateFilter::open(&cfg).expect("open");

        // Empty frame is a no-op.
        let mut empty = VlcFrame::new(Vec::new());
        filter.process(&mut empty).expect("empty frame ok");

        // Stereo frame with 4 frames (8 f32 samples = 32 bytes).
        let input_samples = [0.001_f32; 8];
        let mut bytes = Vec::with_capacity(32);
        for s in input_samples {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = 4;
        filter.process(&mut frame).expect("valid frame ok");
        assert_eq!(frame.data.len(), 32);
        assert!(filter.gain[0] < 1.0 && filter.gain[1] < 1.0);

        // Truncated frame must error safely.
        let mut truncated = VlcFrame::new(vec![0_u8; 16]);
        truncated.nb_samples = 4;
        assert!(matches!(
            filter.process(&mut truncated),
            Err(VlcError::InvalidArg(_))
        ));

        filter.close();
    }
}
