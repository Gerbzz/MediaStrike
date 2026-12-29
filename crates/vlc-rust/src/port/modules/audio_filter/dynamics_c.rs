//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/dynamics.c` (and `dynamics.h`).
//!
//! Shared core for dynamic range compressor, expander, and limiter audio filters,
//! originally ported from LADSPA SWH (`sc4_1882`) by Ronald Wright and Steve Harris,
//! and refactored into shared dynamics infrastructure in VLC.
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::sync::Mutex;

use crate::prelude::*;

pub const A_TBL: usize = 256;
pub const DB_TABLE_SIZE: usize = 1024;
pub const DB_MIN: f32 = -60.0;
pub const DB_MAX: f32 = 24.0;
pub const LIN_TABLE_SIZE: usize = 1024;
pub const LIN_MIN: f32 = 0.0000000002;
pub const LIN_MAX: f32 = 9.0;
pub const RMS_BUF_SIZE: usize = 960;
pub const LOOKAHEAD_SIZE: usize = RMS_BUF_SIZE << 1;

/// Maximum number of audio channels supported in a VLC `aout` buffer (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// FourCC for 32-bit IEEE float little-endian PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

const ANTI_DENORMAL: f32 = 1e-18;

/// Localized/UI label constants from `modules/audio_filter/dynamics.h`.
pub const RMS_PEAK_TEXT: &str = "RMS/peak";
pub const RMS_PEAK_LONGTEXT: &str = "Set the RMS/peak.";
pub const ATTACK_TEXT: &str = "Attack time";
pub const ATTACK_LONGTEXT: &str = "Set the attack time in milliseconds.";
pub const RELEASE_TEXT: &str = "Release time";
pub const RELEASE_LONGTEXT: &str = "Set the release time in milliseconds.";
pub const THRESHOLD_TEXT: &str = "Threshold level";
pub const THRESHOLD_LONGTEXT: &str = "Set the threshold level in dB.";
pub const RATIO_TEXT: &str = "Ratio";
pub const RATIO_LONGTEXT: &str = "Set the ratio (n:1).";
pub const KNEE_TEXT: &str = "Knee radius";
pub const KNEE_LONGTEXT: &str = "Set the knee radius in dB.";
pub const MAKEUP_GAIN_TEXT: &str = "Makeup gain";
pub const MAKEUP_GAIN_LONGTEXT: &str = "Set the makeup gain in dB (0 ... 24).";

/// Linear interpolation (`LIN_INTERP`).
#[inline]
pub fn lin_interp(f: f32, a: f32, b: f32) -> f32 {
    a + f * (b - a)
}

/// Scalar range limit (`LIMIT`).
#[inline]
pub fn limit(v: f32, l: f32, u: f32) -> f32 {
    if v < l {
        l
    } else if v > u {
        u
    } else {
        v
    }
}

/// Branchless maximum from Laurent de Soras (`Max`).
#[inline]
pub fn branchless_max(mut x: f32, a: f32) -> f32 {
    x -= a;
    x += x.abs();
    x *= 0.5;
    x += a;
    x
}

/// Branchless clamp from Laurent de Soras (`Clamp`).
#[inline]
pub fn branchless_clamp(mut x: f32, a: f32, b: f32) -> f32 {
    let x1 = (x - a).abs();
    let x2 = (x - b).abs();

    x = x1 + a + b;
    x -= x2;
    x *= 0.5;
    x
}

/// Round float to nearest integer using IEEE-754 mantissa-shift trick (`Round`).
#[inline]
pub fn round_ieee(x: f32) -> i32 {
    let shifted = x + ((3_u32 << 22) as f32);
    (shifted.to_bits() as i32).wrapping_sub(0x4b40_0000)
}

/// Zero out denormals by adding and subtracting a small anti-denormal bias (`RoundToZero`).
#[inline]
pub fn round_to_zero(x: &mut f32) {
    *x += ANTI_DENORMAL;
    *x -= ANTI_DENORMAL;
}

/// Cubic interpolation (`CubeInterp` when `DB_DEFAULT_CUBE` is enabled).
#[inline]
pub fn cube_interp(fr: f32, inm1: f32, in0: f32, inp1: f32, inp2: f32) -> f32 {
    in0 + 0.5
        * fr
        * (inp1 - inm1
            + fr * (4.0 * inp1 + 2.0 * inm1 - 5.0 * in0 - inp2
                + fr * (3.0 * (in0 - inp1) - inm1 + inp2)))
}

/// Variable names used by a dynamics filter instance (`vlc_dynamics_varnames_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcDynamicsVarnames {
    pub rms_peak: String,
    pub attack: String,
    pub release: String,
    pub threshold: String,
    pub ratio: String,
    pub knee: String,
    pub makeup_gain: String,
}

impl Default for VlcDynamicsVarnames {
    fn default() -> Self {
        Self {
            rms_peak: "compressor-rms-peak".to_owned(),
            attack: "compressor-attack".to_owned(),
            release: "compressor-release".to_owned(),
            threshold: "compressor-threshold".to_owned(),
            ratio: "compressor-ratio".to_owned(),
            knee: "compressor-knee".to_owned(),
            makeup_gain: "compressor-makeup-gain".to_owned(),
        }
    }
}

/// User-configurable parameters protected by `lock` in `filter_sys`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct DynamicsParams {
    pub rms_peak: f32,
    pub attack: f32,
    pub release: f32,
    pub threshold: f32,
    pub ratio: f32,
    pub knee: f32,
    pub makeup_gain: f32,
}

impl Default for DynamicsParams {
    fn default() -> Self {
        Self {
            rms_peak: 0.2,
            attack: 25.0,
            release: 100.0,
            threshold: -11.0,
            ratio: 4.0,
            knee: 5.0,
            makeup_gain: 0.0,
        }
    }
}

/// Precomputed dB <-> linear lookup tables (`pf_db_data`, `pf_lin_data`).
#[derive(Debug, Clone)]
pub struct DynamicsTables {
    pub db_data: Vec<f32>,
    pub lin_data: Vec<f32>,
}

impl DynamicsTables {
    /// Initialize the linear and logarithmic lookup tables (`DbInit`).
    pub fn new() -> Self {
        let mut lin_data = Vec::with_capacity(LIN_TABLE_SIZE);
        for i in 0..LIN_TABLE_SIZE {
            let db = (DB_MAX - DB_MIN) * (i as f32) / (LIN_TABLE_SIZE as f32) + DB_MIN;
            lin_data.push(10.0_f32.powf(db / 20.0));
        }

        let mut db_data = Vec::with_capacity(DB_TABLE_SIZE);
        for i in 0..DB_TABLE_SIZE {
            let lin = (LIN_MAX - LIN_MIN) * (i as f32) / (DB_TABLE_SIZE as f32) + LIN_MIN;
            db_data.push(20.0 * lin.log10());
        }

        Self { db_data, lin_data }
    }
}

impl Default for DynamicsTables {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert decibels to linear amplitude using `DynamicsTables` (`vlc_dynamics_Db2Lin`).
pub fn vlc_dynamics_db2lin(db: f32, tables: &DynamicsTables) -> f32 {
    let scale = (db - DB_MIN) * (LIN_TABLE_SIZE as f32) / (DB_MAX - DB_MIN);
    let base = round_ieee(scale - 0.5);
    let ofs = scale - (base as f32);
    let lin_data = &tables.lin_data;

    if base < 1 {
        return 0.0;
    } else if base > (LIN_TABLE_SIZE as i32) - 3 {
        return lin_data[LIN_TABLE_SIZE - 2];
    }

    let idx = base as usize;
    cube_interp(
        ofs,
        lin_data[idx - 1],
        lin_data[idx],
        lin_data[idx + 1],
        lin_data[idx + 2],
    )
}

/// Convert linear amplitude to decibels using `DynamicsTables` (`vlc_dynamics_Lin2Db`).
pub fn vlc_dynamics_lin2db(lin: f32, tables: &DynamicsTables) -> f32 {
    let scale = (lin - LIN_MIN) * (DB_TABLE_SIZE as f32) / (LIN_MAX - LIN_MIN);
    let base = round_ieee(scale - 0.5);
    let ofs = scale - (base as f32);
    let db_data = &tables.db_data;

    if base < 2 {
        return db_data[2] * scale * 0.5 - 23.0 * (2.0 - scale);
    } else if base > (DB_TABLE_SIZE as i32) - 3 {
        return db_data[DB_TABLE_SIZE - 2];
    }

    let idx = base as usize;
    cube_interp(
        ofs,
        db_data[idx - 1],
        db_data[idx],
        db_data[idx + 1],
        db_data[idx + 2],
    )
}

/// Gain-curve callback signature (`gain_fn_t`).
pub type GainFn = fn(
    env: f32,
    threshold: f32,
    knee: f32,
    rs: f32,
    kn_lo: f32,
    kn_hi: f32,
    tables: &DynamicsTables,
) -> f32;

/// Circular RMS envelope buffer (`rms_env`).
#[derive(Debug, Clone)]
pub struct RmsEnv {
    pub buf: Vec<f32>,
    pub pos: usize,
    pub count: usize,
    pub sum: f32,
}

impl RmsEnv {
    pub fn new(count: usize) -> Self {
        let clamped_count = count.clamp(1, RMS_BUF_SIZE);
        Self {
            buf: vec![0.0; RMS_BUF_SIZE],
            pos: 0,
            count: clamped_count,
            sum: 0.0,
        }
    }

    /// Update the circular RMS buffer and return the current RMS level (`RmsEnvProcess`).
    pub fn process(&mut self, x: f32) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        self.sum -= self.buf[self.pos];
        self.sum += x;

        if self.sum < 1.0e-6 {
            self.sum = 0.0;
        }

        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) % self.count;

        ((self.sum as f64) / (self.count as f64)).sqrt() as f32
    }
}

/// Single sample frame slot in the lookahead delay ring buffer.
#[derive(Debug, Copy, Clone, Default)]
pub struct LookaheadSlot {
    pub vals: [f32; AOUT_CHAN_MAX],
    pub lev_in: f32,
}

/// Circular lookahead delay buffer (`lookahead`).
#[derive(Debug, Clone)]
pub struct Lookahead {
    pub buf: Vec<LookaheadSlot>,
    pub pos: usize,
    pub count: usize,
}

impl Lookahead {
    pub fn new(count: usize) -> Self {
        let clamped_count = count.clamp(1, LOOKAHEAD_SIZE);
        Self {
            buf: vec![LookaheadSlot::default(); LOOKAHEAD_SIZE],
            pos: 0,
            count: clamped_count,
        }
    }

    /// Output delayed sample scaled by `gain * mug` and store incoming sample (`BufferProcess`).
    pub fn process_frame(&mut self, frame: &mut [f32], gain: f32, mug: f32) {
        if self.count == 0 {
            return;
        }
        let slot = &mut self.buf[self.pos];
        for (chan, sample) in frame.iter_mut().enumerate() {
            let x = *sample;
            *sample = slot.vals[chan] * gain * mug;
            slot.vals[chan] = x;
        }
        self.pos = (self.pos + 1) % self.count;
    }
}

/// Minimal audio format descriptor matching `fmt_in.audio` / `fmt_out.audio`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            channels: 2,
        }
    }
}

/// Shared dynamics filter state (`filter_sys_t`).
pub struct DynamicsFilterSys {
    pub amp: f32,
    pub pf_as: [f32; A_TBL],
    pub count: u32,
    pub env: f32,
    pub env_peak: f32,
    pub env_rms: f32,
    pub gain: f32,
    pub gain_out: f32,
    pub rms: RmsEnv,
    pub sum: f32,
    pub la: Lookahead,

    pub tables: DynamicsTables,
    pub lock: Mutex<DynamicsParams>,

    pub pf_gain: GainFn,
    pub threshold_min: f32,
    pub varnames: VlcDynamicsVarnames,

    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
}

impl DynamicsFilterSys {
    /// Open and initialize shared dynamics state (`vlc_dynamics_OpenCommon`).
    pub fn open_common(
        mut fmt_in: AudioFormat,
        varnames: VlcDynamicsVarnames,
        pf_gain: GainFn,
        threshold_min: f32,
        initial_params: DynamicsParams,
    ) -> VlcResult<Self> {
        if fmt_in.rate == 0 {
            return Err(VlcError::InvalidArg("sample rate must be non-zero".to_owned()));
        }
        if fmt_in.channels == 0 || (fmt_in.channels as usize) > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "channel count {} out of supported range 1..={AOUT_CHAN_MAX}",
                fmt_in.channels
            )));
        }

        let sample_rate = fmt_in.rate as f32;
        let mut pf_as = [0.0_f32; A_TBL];
        pf_as[0] = 1.0;
        for (i, slot) in pf_as.iter_mut().enumerate().skip(1) {
            *slot = (-1.0_f32 / (sample_rate * (i as f32) / (A_TBL as f32))).exp();
        }

        let num = 0.01_f32 * sample_rate;
        let rms_count = round_ieee(branchless_clamp(0.5 * num, 1.0, RMS_BUF_SIZE as f32)).max(1) as usize;
        let la_count = round_ieee(branchless_clamp(num, 1.0, LOOKAHEAD_SIZE as f32)).max(1) as usize;

        let clamped_params = DynamicsParams {
            rms_peak: branchless_clamp(initial_params.rms_peak, 0.0, 1.0),
            attack: branchless_clamp(initial_params.attack, 1.5, 400.0),
            release: branchless_clamp(initial_params.release, 2.0, 800.0),
            threshold: branchless_clamp(initial_params.threshold, threshold_min, 0.0),
            ratio: branchless_clamp(initial_params.ratio, 1.0, 20.0),
            knee: branchless_clamp(initial_params.knee, 1.0, 10.0),
            makeup_gain: branchless_clamp(initial_params.makeup_gain, 0.0, 24.0),
        };

        fmt_in.format = VLC_CODEC_FL32;
        let fmt_out = fmt_in;

        Ok(Self {
            amp: 0.0,
            pf_as,
            count: 0,
            env: 0.0,
            env_peak: 0.0,
            env_rms: 0.0,
            gain: 0.0,
            gain_out: 0.0,
            rms: RmsEnv::new(rms_count),
            sum: 0.0,
            la: Lookahead::new(la_count),
            tables: DynamicsTables::new(),
            lock: Mutex::new(clamped_params),
            pf_gain,
            threshold_min,
            varnames,
            fmt_in,
            fmt_out,
        })
    }

    /// Snapshot current thread-safe configurable parameters.
    pub fn params_snapshot(&self) -> VlcResult<DynamicsParams> {
        self.lock
            .lock()
            .map(|guard| *guard)
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))
    }

    /// Convert dB to linear amplitude using this filter's lookup tables.
    pub fn db2lin(&self, db: f32) -> f32 {
        vlc_dynamics_db2lin(db, &self.tables)
    }

    /// Convert linear amplitude to dB using this filter's lookup tables.
    pub fn lin2db(&self, lin: f32) -> f32 {
        vlc_dynamics_lin2db(lin, &self.tables)
    }

    /// Update `rms_peak` clamped to `[0.0, 1.0]` (`RMSPeakCallback`).
    pub fn set_rms_peak(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.rms_peak = branchless_clamp(val, 0.0, 1.0);
        Ok(())
    }

    /// Update `attack` clamped to `[1.5, 400.0]` ms (`AttackCallback`).
    pub fn set_attack(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.attack = branchless_clamp(val, 1.5, 400.0);
        Ok(())
    }

    /// Update `release` clamped to `[2.0, 800.0]` ms (`ReleaseCallback`).
    pub fn set_release(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.release = branchless_clamp(val, 2.0, 800.0);
        Ok(())
    }

    /// Update `threshold` clamped to `[threshold_min, 0.0]` dB (`ThresholdCallback`).
    pub fn set_threshold(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.threshold = branchless_clamp(val, self.threshold_min, 0.0);
        Ok(())
    }

    /// Update `ratio` clamped to `[1.0, 20.0]` (`RatioCallback`).
    pub fn set_ratio(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.ratio = branchless_clamp(val, 1.0, 20.0);
        Ok(())
    }

    /// Update `knee` clamped to `[1.0, 10.0]` dB (`KneeCallback`).
    pub fn set_knee(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.knee = branchless_clamp(val, 1.0, 10.0);
        Ok(())
    }

    /// Update `makeup_gain` clamped to `[0.0, 24.0]` dB (`MakeupGainCallback`).
    pub fn set_makeup_gain(&self, val: f32) -> VlcResult<()> {
        let mut guard = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("dynamics parameter mutex poisoned".to_owned()))?;
        guard.makeup_gain = branchless_clamp(val, 0.0, 24.0);
        Ok(())
    }

    /// Dispatch a VLC variable callback by variable name and `VlcValue`.
    pub fn handle_var_callback(&self, name: &str, new_val: &VlcValue) -> VlcResult<()> {
        let val = match *new_val {
            VlcValue::Float(v) => v,
            _ => return Err(VlcError::BadVar),
        };

        if name == self.varnames.rms_peak {
            self.set_rms_peak(val)
        } else if name == self.varnames.attack {
            self.set_attack(val)
        } else if name == self.varnames.release {
            self.set_release(val)
        } else if name == self.varnames.threshold {
            self.set_threshold(val)
        } else if name == self.varnames.ratio {
            self.set_ratio(val)
        } else if name == self.varnames.knee {
            self.set_knee(val)
        } else if name == self.varnames.makeup_gain {
            self.set_makeup_gain(val)
        } else {
            Err(VlcError::NoVar)
        }
    }

    /// Process interleaved `f32` PCM samples in-place (`DoWork` core loop).
    pub fn process_samples(&mut self, buf: &mut [f32]) -> VlcResult<()> {
        let channels = self.fmt_in.channels as usize;
        if channels == 0 || channels > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid channel count {channels}"
            )));
        }
        if buf.len() % channels != 0 {
            return Err(VlcError::InvalidArg(format!(
                "sample buffer length {} is not a multiple of channel count {channels}",
                buf.len()
            )));
        }

        let params = self.params_snapshot()?;
        let rms_peak = params.rms_peak;
        let attack = params.attack;
        let release = params.release;
        let threshold = params.threshold;
        let ratio = params.ratio;
        let knee = params.knee;
        let makeup_gain = params.makeup_gain;

        let mut amp = self.amp;
        let mut env = self.env;
        let mut env_peak = self.env_peak;
        let mut env_rms = self.env_rms;
        let mut gain = self.gain;
        let mut gain_out = self.gain_out;
        let mut sum = self.sum;

        let ga_idx = round_ieee(attack * 0.001 * ((A_TBL - 1) as f32)).clamp(0, (A_TBL - 1) as i32)
            as usize;
        let gr_idx = round_ieee(release * 0.001 * ((A_TBL - 1) as f32))
            .clamp(0, (A_TBL - 1) as i32) as usize;

        let ga = if attack < 2.0 {
            0.0
        } else {
            self.pf_as[ga_idx]
        };
        let gr = self.pf_as[gr_idx];
        let rs = if ratio == 0.0 {
            0.0
        } else {
            (ratio - 1.0) / ratio
        };
        let mug = vlc_dynamics_db2lin(makeup_gain, &self.tables);
        let knee_min = vlc_dynamics_db2lin(threshold - knee, &self.tables);
        let knee_max = vlc_dynamics_db2lin(threshold + knee, &self.tables);
        let ef_a = ga * 0.25;
        let ef_ai = 1.0 - ef_a;

        for frame in buf.chunks_exact_mut(channels) {
            let lev_in_old = self.la.buf[self.la.pos].lev_in;

            let mut lev_in_new = frame[0].abs();
            for &sample in &frame[1..] {
                lev_in_new = branchless_max(lev_in_new, sample.abs());
            }
            self.la.buf[self.la.pos].lev_in = lev_in_new;

            sum += lev_in_new * lev_in_new;

            if amp > env_rms {
                env_rms = env_rms * ga + amp * (1.0 - ga);
            } else {
                env_rms = env_rms * gr + amp * (1.0 - gr);
            }
            round_to_zero(&mut env_rms);

            if lev_in_old > env_peak {
                env_peak = env_peak * ga + lev_in_old * (1.0 - ga);
            } else {
                env_peak = env_peak * gr + lev_in_old * (1.0 - gr);
            }
            round_to_zero(&mut env_peak);

            let prev_count = self.count;
            self.count = self.count.wrapping_add(1);
            if (prev_count & 3) == 3 {
                amp = self.rms.process(sum * 0.25);
                sum = 0.0;
                if env_rms.is_nan() {
                    env_rms = 0.0;
                }

                env = lin_interp(rms_peak, env_rms, env_peak);
                gain_out = (self.pf_gain)(
                    env,
                    threshold,
                    knee,
                    rs,
                    knee_min,
                    knee_max,
                    &self.tables,
                );
            }

            gain = gain * ef_a + gain_out * ef_ai;
            self.la.process_frame(frame, gain, mug);
        }

        self.sum = sum;
        self.amp = amp;
        self.gain = gain;
        self.gain_out = gain_out;
        self.env = env;
        self.env_rms = env_rms;
        self.env_peak = env_peak;

        Ok(())
    }

    /// Process a `VlcFrame` containing packed little-endian `f32` samples (`DoWork`).
    pub fn do_work(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        let channels = self.fmt_in.channels as usize;
        let expected_bytes = (frame.nb_samples as usize)
            .checked_mul(channels)
            .and_then(|n| n.checked_mul(std::mem::size_of::<f32>()))
            .ok_or_else(|| VlcError::InvalidArg("sample byte count overflow".to_owned()))?;

        if frame.data.len() < expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame buffer too small: {} < {expected_bytes}",
                frame.data.len()
            )));
        }

        let mut samples: Vec<f32> = frame.data[..expected_bytes]
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        self.process_samples(&mut samples)?;

        for (dst, &sample) in frame.data[..expected_bytes].chunks_exact_mut(4).zip(&samples) {
            dst.copy_from_slice(&sample.to_le_bytes());
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unity_gain(
        _env: f32,
        _threshold: f32,
        _knee: f32,
        _rs: f32,
        _kn_lo: f32,
        _kn_hi: f32,
        _tables: &DynamicsTables,
    ) -> f32 {
        1.0
    }

    #[test]
    fn test_math_helpers_and_rounding() {
        assert_eq!(round_ieee(0.0), 0);
        assert_eq!(round_ieee(3.6), 4);
        assert_eq!(round_ieee(-2.6), -3);

        assert!((branchless_max(2.0, 5.0) - 5.0).abs() < 1e-6);
        assert!((branchless_max(7.0, 5.0) - 7.0).abs() < 1e-6);
        assert!((branchless_clamp(-3.0, 0.0, 10.0) - 0.0).abs() < 1e-6);
        assert!((branchless_clamp(15.0, 0.0, 10.0) - 10.0).abs() < 1e-6);
        assert!((branchless_clamp(4.5, 0.0, 10.0) - 4.5).abs() < 1e-6);

        let mut denorm = 1e-30_f32;
        round_to_zero(&mut denorm);
        assert_eq!(denorm, 0.0);
    }

    #[test]
    fn test_db_lin_lookup_roundtrip() {
        let tables = DynamicsTables::new();

        let unity = vlc_dynamics_db2lin(0.0, &tables);
        assert!((unity - 1.0).abs() < 1e-3, "0 dB should map near 1.0, got {unity}");

        let minus_6db = vlc_dynamics_db2lin(-6.0206, &tables);
        assert!(
            (minus_6db - 0.5).abs() < 2e-3,
            "-6 dB should map near 0.5, got {minus_6db}"
        );

        let back_db = vlc_dynamics_lin2db(1.0, &tables);
        assert!(back_db.abs() < 0.05, "linear 1.0 should map near 0 dB, got {back_db}");

        assert_eq!(vlc_dynamics_db2lin(DB_MIN - 10.0, &tables), 0.0);
    }

    #[test]
    fn test_rms_env_and_callbacks() {
        let mut rms = RmsEnv::new(4);
        assert!((rms.process(1.0) - 0.5).abs() < 1e-6);
        assert!((rms.process(1.0) - (2.0_f32 / 4.0).sqrt()).abs() < 1e-6);
        assert!((rms.process(1.0) - (3.0_f32 / 4.0).sqrt()).abs() < 1e-6);
        assert!((rms.process(1.0) - 1.0).abs() < 1e-6);

        let sys = DynamicsFilterSys::open_common(
            AudioFormat {
                format: VLC_CODEC_FL32,
                rate: 48_000,
                channels: 2,
            },
            VlcDynamicsVarnames::default(),
            unity_gain,
            -30.0,
            DynamicsParams::default(),
        )
        .expect("open_common should succeed");

        assert_eq!(sys.rms.count, 240);
        assert_eq!(sys.la.count, 480);

        sys.handle_var_callback("compressor-threshold", &VlcValue::Float(-50.0))
            .expect("threshold callback");
        sys.handle_var_callback("compressor-makeup-gain", &VlcValue::Float(40.0))
            .expect("makeup callback");
        let snap = sys.params_snapshot().unwrap();
        assert!((snap.threshold - (-30.0)).abs() < 1e-5);
        assert!((snap.makeup_gain - 24.0).abs() < 1e-5);
    }

    #[test]
    fn test_do_work_lookahead_and_gain_delay() {
        let mut sys = DynamicsFilterSys::open_common(
            AudioFormat {
                format: VLC_CODEC_FL32,
                rate: 1_000,
                channels: 1,
            },
            VlcDynamicsVarnames::default(),
            unity_gain,
            -30.0,
            DynamicsParams {
                attack: 1.5,
                makeup_gain: 0.0,
                ..DynamicsParams::default()
            },
        )
        .expect("open_common should succeed");

        // At 1000 Hz, 10 ms lookahead = 10 samples.
        assert_eq!(sys.la.count, 10);

        // Feed 14 mono samples: first 10 outputs come from zero-initialized lookahead buffer,
        // and samples 10..14 emerge after gain settles to 1.0 at sample index 3 (attack < 2.0 -> ef_a = 0).
        let input: Vec<f32> = (1..=14).map(|v| v as f32 * 0.05).collect();
        let mut bytes = Vec::with_capacity(input.len() * 4);
        for &s in &input {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = input.len() as u32;

        sys.do_work(&mut frame).expect("do_work should succeed");

        let output: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        for &s in &output[..10] {
            assert_eq!(s, 0.0);
        }
        for (idx, &s) in output[10..14].iter().enumerate() {
            assert!(
                (s - input[idx]).abs() < 1e-3,
                "delayed sample {idx} expected ~{}, got {s}",
                input[idx]
            );
        }
    }
}
