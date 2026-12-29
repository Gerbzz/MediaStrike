//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/param_eq.c`.
//!
//! Parametric Equalizer audio filter (3 peaking EQ bands + low shelf + high shelf)
//! using RBJ Audio EQ Cookbook Direct Form I biquad IIR sections.
//!
//! Upstream copyright & license provenance:
//! - File: `modules/audio_filter/param_eq.c`
//! - Copyright © 2006 VLC authors and VideoLAN
//! - Authors: Antti Huovilainen, Sigmund A. Helberg <dnumgis@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// FourCC for native-endian 32-bit floating-point PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Number of cascaded biquad EQ sections (3 peaking + 1 low shelf + 1 high shelf).
pub const PARAM_EQ_BAND_COUNT: usize = 5;

/// Number of biquad coefficients per section (`[b0, b1, b2, a1, a2]`).
pub const COEFFS_PER_BAND: usize = 5;

/// Number of Direct Form I state floats per channel per section (`[x1, x2, y1, y2]`).
pub const STATE_FLOATS_PER_BAND: usize = 4;

/// Module metadata constants matching `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Parametric Equalizer";
pub const MODULE_SHORTNAME: &str = "Parametric Equalizer";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SCORE: i32 = 0;

/// VLC option names.
pub const OPT_LOW_FREQ: &str = "param-eq-lowf";
pub const OPT_LOW_GAIN: &str = "param-eq-lowgain";
pub const OPT_HIGH_FREQ: &str = "param-eq-highf";
pub const OPT_HIGH_GAIN: &str = "param-eq-highgain";
pub const OPT_F1: &str = "param-eq-f1";
pub const OPT_GAIN1: &str = "param-eq-gain1";
pub const OPT_Q1: &str = "param-eq-q1";
pub const OPT_F2: &str = "param-eq-f2";
pub const OPT_GAIN2: &str = "param-eq-gain2";
pub const OPT_Q2: &str = "param-eq-q2";
pub const OPT_F3: &str = "param-eq-f3";
pub const OPT_GAIN3: &str = "param-eq-gain3";
pub const OPT_Q3: &str = "param-eq-q3";

/// Default configuration values and parameter bounds from the VLC module descriptor.
pub const DEFAULT_LOW_FREQ_HZ: f32 = 100.0;
pub const DEFAULT_HIGH_FREQ_HZ: f32 = 10000.0;
pub const DEFAULT_F1_HZ: f32 = 300.0;
pub const DEFAULT_F2_HZ: f32 = 1000.0;
pub const DEFAULT_F3_HZ: f32 = 3000.0;
pub const DEFAULT_GAIN_DB: f32 = 0.0;
pub const DEFAULT_Q: f32 = 3.0;

pub const GAIN_DB_MIN: f32 = -20.0;
pub const GAIN_DB_MAX: f32 = 20.0;
pub const Q_MIN: f32 = 0.1;
pub const Q_MAX: f32 = 100.0;

/// Internal coefficient clamps used by `CalcPeakEQCoeffs` and `CalcShelfEQCoeffs`.
const INTERNAL_GAIN_DB_MIN: f32 = -40.0;
const INTERNAL_GAIN_DB_MAX: f32 = 40.0;
const NYQUIST_SAFETY_FACTOR: f32 = 0.95;

/// Static configuration of the 5-band parametric equalizer (`filter_sys_t` config fields).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParamEqConfig {
    pub low_f: f32,
    pub low_gain: f32,
    pub f1: f32,
    pub q1: f32,
    pub gain1: f32,
    pub f2: f32,
    pub q2: f32,
    pub gain2: f32,
    pub f3: f32,
    pub q3: f32,
    pub gain3: f32,
    pub high_f: f32,
    pub high_gain: f32,
}

impl Default for ParamEqConfig {
    fn default() -> Self {
        Self {
            low_f: DEFAULT_LOW_FREQ_HZ,
            low_gain: DEFAULT_GAIN_DB,
            f1: DEFAULT_F1_HZ,
            q1: DEFAULT_Q,
            gain1: DEFAULT_GAIN_DB,
            f2: DEFAULT_F2_HZ,
            q2: DEFAULT_Q,
            gain2: DEFAULT_GAIN_DB,
            f3: DEFAULT_F3_HZ,
            q3: DEFAULT_Q,
            gain3: DEFAULT_GAIN_DB,
            high_f: DEFAULT_HIGH_FREQ_HZ,
            high_gain: DEFAULT_GAIN_DB,
        }
    }
}

impl ParamEqConfig {
    /// Reads configuration from a VLC variable map (mirroring `var_InheritFloat` calls in `Open`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(v) = inherit_float(vars, OPT_LOW_FREQ) {
            cfg.low_f = v;
        }
        if let Some(v) = inherit_float(vars, OPT_LOW_GAIN) {
            cfg.low_gain = v;
        }
        if let Some(v) = inherit_float(vars, OPT_HIGH_FREQ) {
            cfg.high_f = v;
        }
        if let Some(v) = inherit_float(vars, OPT_HIGH_GAIN) {
            cfg.high_gain = v;
        }
        if let Some(v) = inherit_float(vars, OPT_F1) {
            cfg.f1 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_Q1) {
            cfg.q1 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_GAIN1) {
            cfg.gain1 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_F2) {
            cfg.f2 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_Q2) {
            cfg.q2 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_GAIN2) {
            cfg.gain2 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_F3) {
            cfg.f3 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_Q3) {
            cfg.q3 = v;
        }
        if let Some(v) = inherit_float(vars, OPT_GAIN3) {
            cfg.gain3 = v;
        }
        cfg
    }
}

fn inherit_float(vars: &HashMap<String, VlcValue>, name: &str) -> Option<f32> {
    match vars.get(name) {
        Some(VlcValue::Float(v)) => Some(*v),
        Some(VlcValue::Int(v)) => Some(*v as f32),
        _ => None,
    }
}

/// Parametric equalizer filter instance (`filter_sys_t` + audio format parameters).
#[derive(Debug, Clone, PartialEq)]
pub struct ParamEqFilter {
    pub config: ParamEqConfig,
    pub samplerate: u32,
    pub channels: u32,
    pub format: VlcFourcc,
    /// Cascaded biquad coefficients (`5 bands * 5 coeffs = 25 floats`).
    pub coeffs: [f32; PARAM_EQ_BAND_COUNT * COEFFS_PER_BAND],
    /// Direct Form I filter state (`channels * 5 * 4` floats).
    pub state: Vec<f32>,
}

impl ParamEqFilter {
    /// Opens and initializes a parametric equalizer (`Open` in `param_eq.c`).
    pub fn open(config: ParamEqConfig, samplerate: u32, channels: u32) -> VlcResult<Self> {
        if samplerate == 0 {
            return Err(VlcError::InvalidArg("samplerate must be non-zero".into()));
        }
        if channels == 0 {
            return Err(VlcError::InvalidArg("channels must be non-zero".into()));
        }

        let state_len = (channels as usize)
            .checked_mul(PARAM_EQ_BAND_COUNT * STATE_FLOATS_PER_BAND)
            .ok_or(VlcError::NoMem)?;

        let mut filter = Self {
            config,
            samplerate,
            channels,
            format: VLC_CODEC_FL32,
            coeffs: [0.0; PARAM_EQ_BAND_COUNT * COEFFS_PER_BAND],
            state: vec![0.0; state_len],
        };
        filter.recompute_coeffs();
        Ok(filter)
    }

    /// Opens a parametric equalizer using variable inheritance (`var_InheritFloat`).
    pub fn open_with_vars(
        vars: &HashMap<String, VlcValue>,
        samplerate: u32,
        channels: u32,
    ) -> VlcResult<Self> {
        Self::open(ParamEqConfig::from_vars(vars), samplerate, channels)
    }

    /// Recomputes all 5 biquad bands from the current `config` and `samplerate`.
    pub fn recompute_coeffs(&mut self) {
        let fs = self.samplerate as f32;
        self.coeffs[0..5].copy_from_slice(&calc_peak_eq_coeffs(
            self.config.f1,
            self.config.q1,
            self.config.gain1,
            fs,
        ));
        self.coeffs[5..10].copy_from_slice(&calc_peak_eq_coeffs(
            self.config.f2,
            self.config.q2,
            self.config.gain2,
            fs,
        ));
        self.coeffs[10..15].copy_from_slice(&calc_peak_eq_coeffs(
            self.config.f3,
            self.config.q3,
            self.config.gain3,
            fs,
        ));
        self.coeffs[15..20].copy_from_slice(&calc_shelf_eq_coeffs(
            self.config.low_f,
            1.0,
            self.config.low_gain,
            false,
            fs,
        ));
        self.coeffs[20..25].copy_from_slice(&calc_shelf_eq_coeffs(
            self.config.high_f,
            1.0,
            self.config.high_gain,
            true,
            fs,
        ));
    }

    /// Resets the IIR delay state to silence.
    pub fn reset_state(&mut self) {
        self.state.fill(0.0);
    }

    /// Processes interleaved `f32` samples in-place (`ProcessEQ` wrapper).
    pub fn process_samples(&mut self, samples_interleaved: &mut [f32], nb_samples: usize) -> VlcResult<()> {
        process_eq_in_place(
            samples_interleaved,
            &mut self.state,
            self.channels as usize,
            nb_samples,
            &self.coeffs,
            PARAM_EQ_BAND_COUNT,
        )
    }

    /// Processes a `VlcFrame` containing interleaved native-endian `f32` audio (`DoWork` in `param_eq.c`).
    pub fn do_work(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        let ch = self.channels as usize;
        let nb_samples = frame.nb_samples as usize;
        let expected_floats = ch
            .checked_mul(nb_samples)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".into()))?;
        let expected_bytes = expected_floats
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("byte count overflow".into()))?;

        if frame.data.len() < expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame buffer too small: got {} bytes, need {expected_bytes} bytes",
                frame.data.len()
            )));
        }

        if expected_floats == 0 {
            return Ok(());
        }

        let mut samples = Vec::with_capacity(expected_floats);
        for chunk in frame.data[..expected_bytes].chunks_exact(4) {
            samples.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        self.process_samples(&mut samples, nb_samples)?;

        for (chunk, sample) in frame.data[..expected_bytes]
            .chunks_exact_mut(4)
            .zip(samples.into_iter())
        {
            chunk.copy_from_slice(&sample.to_ne_bytes());
        }

        Ok(())
    }

    /// Releases filter state (`Close` in `param_eq.c`).
    pub fn close(mut self) {
        self.state.clear();
    }
}

/// Calculates direct-form IIR coefficients `[b0, b1, b2, a1, a2]` for a peaking EQ
/// normalized by `1 / a0` (`CalcPeakEQCoeffs` in `param_eq.c`, RBJ Audio EQ Cookbook).
pub fn calc_peak_eq_coeffs(mut f0: f32, mut q: f32, mut gain_db: f32, fs: f32) -> [f32; 5] {
    // Provide sane limits to avoid overflow
    if q < Q_MIN {
        q = Q_MIN;
    }
    if q > Q_MAX {
        q = Q_MAX;
    }
    let nyquist_limit = (fs / 2.0) * NYQUIST_SAFETY_FACTOR;
    if f0 > nyquist_limit {
        f0 = nyquist_limit;
    }
    if gain_db < INTERNAL_GAIN_DB_MIN {
        gain_db = INTERNAL_GAIN_DB_MIN;
    }
    if gain_db > INTERNAL_GAIN_DB_MAX {
        gain_db = INTERNAL_GAIN_DB_MAX;
    }

    let a = 10.0_f32.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * f0 / fs;
    let alpha = w0.sin() / (2.0 * q);
    let cos_w0 = w0.cos();

    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;

    // Store values to coeffs and normalize by 1/a0
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

/// Calculates direct-form IIR coefficients `[b0, b1, b2, a1, a2]` for a low/high shelf EQ
/// normalized by `1 / a0` (`CalcShelfEQCoeffs` in `param_eq.c`, RBJ Audio EQ Cookbook).
pub fn calc_shelf_eq_coeffs(
    mut f0: f32,
    slope: f32,
    mut gain_db: f32,
    high: bool,
    fs: f32,
) -> [f32; 5] {
    // Provide sane limits to avoid overflow
    let nyquist_limit = (fs / 2.0) * NYQUIST_SAFETY_FACTOR;
    if f0 > nyquist_limit {
        f0 = nyquist_limit;
    }
    if gain_db < INTERNAL_GAIN_DB_MIN {
        gain_db = INTERNAL_GAIN_DB_MIN;
    }
    if gain_db > INTERNAL_GAIN_DB_MAX {
        gain_db = INTERNAL_GAIN_DB_MAX;
    }

    let a = 10.0_f32.powf(gain_db / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * f0 / fs;
    let alpha = (w0.sin() / 2.0) * ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt();
    let cos_w0 = w0.cos();
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

    let (b0, b1, b2, a0, a1, a2) = if high {
        (
            a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
            a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
            (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        )
    } else {
        (
            a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
            a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
            (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        )
    };

    // Store values to coeffs and normalize by 1/a0
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

fn validate_process_buffers(
    src_len: usize,
    dest_len: usize,
    state_len: usize,
    coeffs_len: usize,
    channels: usize,
    samples: usize,
    eq_count: usize,
) -> VlcResult<usize> {
    let total_samples = samples
        .checked_mul(channels)
        .ok_or_else(|| VlcError::InvalidArg("sample count overflow".into()))?;
    let required_state = channels
        .checked_mul(eq_count)
        .and_then(|v| v.checked_mul(STATE_FLOATS_PER_BAND))
        .ok_or_else(|| VlcError::InvalidArg("state size overflow".into()))?;
    let required_coeffs = eq_count
        .checked_mul(COEFFS_PER_BAND)
        .ok_or_else(|| VlcError::InvalidArg("coeff size overflow".into()))?;

    if src_len < total_samples {
        return Err(VlcError::InvalidArg("source buffer too small".into()));
    }
    if dest_len < total_samples {
        return Err(VlcError::InvalidArg("destination buffer too small".into()));
    }
    if state_len < required_state {
        return Err(VlcError::InvalidArg("state buffer too small".into()));
    }
    if coeffs_len < required_coeffs {
        return Err(VlcError::InvalidArg("coeffs buffer too small".into()));
    }
    Ok(total_samples)
}

#[inline]
fn step_biquads(
    mut x: f32,
    state: &mut [f32],
    coeffs: &[f32],
    eq_count: usize,
) -> f32 {
    let mut y = 0.0_f32;
    let mut state_off = 0;
    let mut coeff_off = 0;
    // Direct form 1 IIRs
    for _ in 0..eq_count {
        let b0 = coeffs[coeff_off];
        let b1 = coeffs[coeff_off + 1];
        let b2 = coeffs[coeff_off + 2];
        let a1 = coeffs[coeff_off + 3];
        let a2 = coeffs[coeff_off + 4];
        coeff_off += COEFFS_PER_BAND;

        let s = &mut state[state_off..state_off + STATE_FLOATS_PER_BAND];
        y = x * b0 + s[0] * b1 + s[1] * b2 - s[2] * a1 - s[3] * a2;
        s[1] = s[0];
        s[0] = x;
        s[3] = s[2];
        s[2] = y;
        x = y;
        state_off += STATE_FLOATS_PER_BAND;
    }
    y
}

/// Processes interleaved audio from `src` into `dest` through `eq_count` Direct Form I
/// biquad sections (`ProcessEQ` in `param_eq.c`).
///
/// - `src` and `dest` are interleaved (`channels * samples` floats).
/// - `state` has length at least `4 * channels * eq_count`.
/// - `coeffs` has length at least `5 * eq_count`.
pub fn process_eq(
    src: &[f32],
    dest: &mut [f32],
    state: &mut [f32],
    channels: usize,
    samples: usize,
    coeffs: &[f32],
    eq_count: usize,
) -> VlcResult<()> {
    let total_samples = validate_process_buffers(
        src.len(),
        dest.len(),
        state.len(),
        coeffs.len(),
        channels,
        samples,
        eq_count,
    )?;

    let ch_state_stride = eq_count * STATE_FLOATS_PER_BAND;
    let mut idx = 0;
    for _ in 0..samples {
        let mut state_off = 0;
        for _ in 0..channels {
            dest[idx] = step_biquads(
                src[idx],
                &mut state[state_off..state_off + ch_state_stride],
                coeffs,
                eq_count,
            );
            state_off += ch_state_stride;
            idx += 1;
        }
    }

    debug_assert_eq!(idx, total_samples);
    Ok(())
}

/// In-place variant of [`process_eq`], matching `DoWork` passing the same buffer as `src` and `dest`.
pub fn process_eq_in_place(
    buf: &mut [f32],
    state: &mut [f32],
    channels: usize,
    samples: usize,
    coeffs: &[f32],
    eq_count: usize,
) -> VlcResult<()> {
    let total_samples = validate_process_buffers(
        buf.len(),
        buf.len(),
        state.len(),
        coeffs.len(),
        channels,
        samples,
        eq_count,
    )?;

    let ch_state_stride = eq_count * STATE_FLOATS_PER_BAND;
    let mut idx = 0;
    for _ in 0..samples {
        let mut state_off = 0;
        for _ in 0..channels {
            buf[idx] = step_biquads(
                buf[idx],
                &mut state[state_off..state_off + ch_state_stride],
                coeffs,
                eq_count,
            );
            state_off += ch_state_stride;
            idx += 1;
        }
    }

    debug_assert_eq!(idx, total_samples);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_coeffs_at_zero_db_gain() {
        let peak = calc_peak_eq_coeffs(1000.0, 3.0, 0.0, 48000.0);
        assert!((peak[0] - 1.0).abs() < 1e-6);
        assert!((peak[1] - peak[3]).abs() < 1e-6);
        assert!((peak[2] - peak[4]).abs() < 1e-6);

        let low = calc_shelf_eq_coeffs(100.0, 1.0, 0.0, false, 48000.0);
        assert!((low[0] - 1.0).abs() < 1e-6);
        assert!((low[1] - low[3]).abs() < 1e-6);
        assert!((low[2] - low[4]).abs() < 1e-6);

        let high = calc_shelf_eq_coeffs(10000.0, 1.0, 0.0, true, 48000.0);
        assert!((high[0] - 1.0).abs() < 1e-6);
        assert!((high[1] - high[3]).abs() < 1e-6);
        assert!((high[2] - high[4]).abs() < 1e-6);
    }

    #[test]
    fn coeff_clamping_avoids_overflow_and_nan() {
        let clamped_peak = calc_peak_eq_coeffs(50000.0, 0.001, 120.0, 44100.0);
        let explicit_peak = calc_peak_eq_coeffs(44100.0 / 2.0 * 0.95, 0.1, 40.0, 44100.0);
        for (a, b) in clamped_peak.iter().zip(explicit_peak.iter()) {
            assert!(a.is_finite());
            assert!((a - b).abs() < 1e-6);
        }

        let clamped_shelf = calc_shelf_eq_coeffs(50000.0, 1.0, -100.0, true, 44100.0);
        let explicit_shelf = calc_shelf_eq_coeffs(44100.0 / 2.0 * 0.95, 1.0, -40.0, true, 44100.0);
        for (a, b) in clamped_shelf.iter().zip(explicit_shelf.iter()) {
            assert!(a.is_finite());
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn flat_eq_preserves_multichannel_frame_in_do_work() {
        let mut filter = ParamEqFilter::open(ParamEqConfig::default(), 48000, 2).unwrap();
        let input = [0.25_f32, -0.5, 0.75, -0.125, 0.5, 0.33, -0.9, 0.0];
        let mut bytes = Vec::with_capacity(input.len() * 4);
        for s in input {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = 4;
        filter.do_work(&mut frame).unwrap();

        for (i, chunk) in frame.data.chunks_exact(4).enumerate() {
            let out = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            assert!(
                (out - input[i]).abs() < 1e-5,
                "sample {i}: expected {}, got {out}",
                input[i]
            );
        }
    }

    #[test]
    fn boosted_peak_amplifies_center_frequency_and_inherits_vars() {
        let mut vars = HashMap::new();
        vars.insert(OPT_F2.to_string(), VlcValue::Float(1000.0));
        vars.insert(OPT_GAIN2.to_string(), VlcValue::Float(12.0));
        vars.insert(OPT_Q2.to_string(), VlcValue::Float(4.0));

        let mut filter = ParamEqFilter::open_with_vars(&vars, 48000, 1).unwrap();
        let n = 256;
        let mut buf: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 1000.0 * (i as f32) / 48000.0).sin())
            .collect();
        let in_energy: f32 = buf[128..].iter().map(|s| s * s).sum();

        filter.process_samples(&mut buf, n).unwrap();
        let out_energy: f32 = buf[128..].iter().map(|s| s * s).sum();

        assert!(
            out_energy > in_energy * 4.0,
            "expected >4x energy boost at 1 kHz, got in={in_energy}, out={out_energy}"
        );
    }

    #[test]
    fn rejects_invalid_parameters_and_short_buffers() {
        assert_eq!(
            ParamEqFilter::open(ParamEqConfig::default(), 0, 2),
            Err(VlcError::InvalidArg("samplerate must be non-zero".into()))
        );
        assert_eq!(
            ParamEqFilter::open(ParamEqConfig::default(), 48000, 0),
            Err(VlcError::InvalidArg("channels must be non-zero".into()))
        );

        let mut filter = ParamEqFilter::open(ParamEqConfig::default(), 48000, 2).unwrap();
        let mut short_frame = VlcFrame::new(vec![0; 8]);
        short_frame.nb_samples = 4;
        assert!(matches!(
            filter.do_work(&mut short_frame),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
