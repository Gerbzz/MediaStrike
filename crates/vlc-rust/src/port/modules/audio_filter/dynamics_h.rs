//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/dynamics.h`.
//!
//! Shared declarations, configuration variable names, lookup-table conversions,
//! and common initialization contract for audio dynamics modules (compressor,
//! expander, and limiter).
//!
//! Upstream provenance:
//! - Original C header: `modules/audio_filter/dynamics.h`
//! - Copyright (C) 2010 Ronald Wright (original author: Steve Harris)
//! - Modified by Brandon Li, 2026
//! - License: GNU Lesser General Public License as published by the Free Software
//!   Foundation; either version 2.1 of the License, or (at your option) any later
//!   version (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// UI label for RMS/peak blend factor (`RMS_PEAK_TEXT`).
pub const RMS_PEAK_TEXT: &str = "RMS/peak";
/// UI tooltip for RMS/peak blend factor (`RMS_PEAK_LONGTEXT`).
pub const RMS_PEAK_LONGTEXT: &str = "Set the RMS/peak.";

/// UI label for attack time (`ATTACK_TEXT`).
pub const ATTACK_TEXT: &str = "Attack time";
/// UI tooltip for attack time (`ATTACK_LONGTEXT`).
pub const ATTACK_LONGTEXT: &str = "Set the attack time in milliseconds.";

/// UI label for release time (`RELEASE_TEXT`).
pub const RELEASE_TEXT: &str = "Release time";
/// UI tooltip for release time (`RELEASE_LONGTEXT`).
pub const RELEASE_LONGTEXT: &str = "Set the release time in milliseconds.";

/// UI label for threshold level (`THRESHOLD_TEXT`).
pub const THRESHOLD_TEXT: &str = "Threshold level";
/// UI tooltip for threshold level (`THRESHOLD_LONGTEXT`).
pub const THRESHOLD_LONGTEXT: &str = "Set the threshold level in dB.";

/// UI label for compression/expansion ratio (`RATIO_TEXT`).
pub const RATIO_TEXT: &str = "Ratio";
/// UI tooltip for compression/expansion ratio (`RATIO_LONGTEXT`).
pub const RATIO_LONGTEXT: &str = "Set the ratio (n:1).";

/// UI label for knee radius (`KNEE_TEXT`).
pub const KNEE_TEXT: &str = "Knee radius";
/// UI tooltip for knee radius (`KNEE_LONGTEXT`).
pub const KNEE_LONGTEXT: &str = "Set the knee radius in dB.";

/// UI label for makeup gain (`MAKEUP_GAIN_TEXT`).
pub const MAKEUP_GAIN_TEXT: &str = "Makeup gain";
/// UI tooltip for makeup gain (`MAKEUP_GAIN_LONGTEXT`).
pub const MAKEUP_GAIN_LONGTEXT: &str = "Set the makeup gain in dB (0 ... 24).";

/// Attack/release coefficient table size (`A_TBL`).
pub const A_TBL: usize = 256;
/// Number of entries in the linear-to-dB lookup table (`DB_TABLE_SIZE`).
pub const DB_TABLE_SIZE: usize = 1024;
/// Minimum dB value covered by the lookup table (`DB_MIN`).
pub const DB_MIN: f32 = -60.0;
/// Maximum dB value covered by the lookup table (`DB_MAX`).
pub const DB_MAX: f32 = 24.0;
/// Number of entries in the dB-to-linear lookup table (`LIN_TABLE_SIZE`).
pub const LIN_TABLE_SIZE: usize = 1024;
/// Minimum linear amplitude covered by the lookup table (`LIN_MIN`).
pub const LIN_MIN: f32 = 0.000_000_000_2;
/// Maximum linear amplitude covered by the lookup table (`LIN_MAX`).
pub const LIN_MAX: f32 = 9.0;
/// Maximum RMS circular buffer length (`RMS_BUF_SIZE`).
pub const RMS_BUF_SIZE: usize = 960;
/// Maximum lookahead circular buffer length (`LOOKAHEAD_SIZE`).
pub const LOOKAHEAD_SIZE: usize = RMS_BUF_SIZE << 1;

/// Gain curve callback type (`gain_fn_t`).
///
/// Computes the linear output gain factor for the current envelope `f_env`
/// given `f_threshold` (dB), `f_knee` (dB), `f_rs` (`(ratio - 1) / ratio`),
/// lower knee linear bound `f_kn_lo`, upper knee linear bound `f_kn_hi`, and
/// the filter state `p_sys`.
pub type gain_fn_t = fn(
    f_env: f32,
    f_threshold: f32,
    f_knee: f32,
    f_rs: f32,
    f_kn_lo: f32,
    f_kn_hi: f32,
    p_sys: &filter_sys_t,
) -> f32;

/// Idiomatic Rust alias for [`gain_fn_t`].
pub type GainFn = gain_fn_t;

/// Variable names used to bind VLC configuration parameters for a dynamics
/// audio filter (`vlc_dynamics_varnames_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct vlc_dynamics_varnames_t {
    pub rms_peak: &'static str,
    pub attack: &'static str,
    pub release: &'static str,
    pub threshold: &'static str,
    pub ratio: &'static str,
    pub knee: &'static str,
    pub makeup_gain: &'static str,
}

/// Idiomatic Rust alias for [`vlc_dynamics_varnames_t`].
pub type VlcDynamicsVarnames = vlc_dynamics_varnames_t;

impl vlc_dynamics_varnames_t {
    /// Returns all seven configuration variable names in declaration order.
    pub const fn all(&self) -> [&'static str; 7] {
        [
            self.rms_peak,
            self.attack,
            self.release,
            self.threshold,
            self.ratio,
            self.knee,
            self.makeup_gain,
        ]
    }

    /// Validates that none of the configured variable names are empty.
    pub fn validate(&self) -> VlcResult<()> {
        for name in self.all() {
            if name.is_empty() {
                return Err(VlcError::InvalidArg(
                    "dynamics variable name must not be empty".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

/// Shared internal state and lookup tables for dynamics filters (`filter_sys_t`).
#[derive(Clone)]
pub struct filter_sys_t {
    /// Exponential attack/release smoothing table (`pf_as`).
    pub pf_as: [f32; A_TBL],
    /// Effective RMS window length in samples (`rms.i_count`).
    pub rms_count: usize,
    /// Effective lookahead delay in samples (`la.i_count`).
    pub la_count: usize,
    /// Linear-to-dB lookup table (`pf_db_data`).
    pub pf_db_data: [f32; DB_TABLE_SIZE],
    /// dB-to-linear lookup table (`pf_lin_data`).
    pub pf_lin_data: [f32; LIN_TABLE_SIZE],

    /// RMS/peak blend factor in `[0.0, 1.0]`.
    pub f_rms_peak: f32,
    /// Attack time in milliseconds in `[1.5, 400.0]`.
    pub f_attack: f32,
    /// Release time in milliseconds in `[2.0, 800.0]`.
    pub f_release: f32,
    /// Threshold level in dB in `[f_threshold_min, 0.0]`.
    pub f_threshold: f32,
    /// Compression/expansion ratio in `[1.0, 20.0]`.
    pub f_ratio: f32,
    /// Knee radius in dB in `[1.0, 10.0]`.
    pub f_knee: f32,
    /// Makeup gain in dB in `[0.0, 24.0]`.
    pub f_makeup_gain: f32,

    /// Gain curve callback (`pf_gain`).
    pub pf_gain: gain_fn_t,
    /// Minimum allowed threshold level in dB (`f_threshold_min`).
    pub f_threshold_min: f32,
    /// Bound VLC configuration variable names (`p_varnames`).
    pub p_varnames: &'static vlc_dynamics_varnames_t,
}

/// Idiomatic Rust alias for [`filter_sys_t`].
pub type FilterSys = filter_sys_t;

impl std::fmt::Debug for filter_sys_t {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("filter_sys_t")
            .field("rms_count", &self.rms_count)
            .field("la_count", &self.la_count)
            .field("f_rms_peak", &self.f_rms_peak)
            .field("f_attack", &self.f_attack)
            .field("f_release", &self.f_release)
            .field("f_threshold", &self.f_threshold)
            .field("f_ratio", &self.f_ratio)
            .field("f_knee", &self.f_knee)
            .field("f_makeup_gain", &self.f_makeup_gain)
            .field("f_threshold_min", &self.f_threshold_min)
            .field("p_varnames", &self.p_varnames)
            .finish()
    }
}

/// Self-contained filter host descriptor passed to [`vlc_dynamics_OpenCommon`].
#[derive(Debug, Clone)]
pub struct filter_t {
    /// Input audio sample rate in Hz (`fmt_in.audio.i_rate`).
    pub sample_rate: f32,
    /// Number of audio channels (`aout_FormatNbChannels`).
    pub channels: usize,
    /// Configured input codec (`fmt_in.audio.i_format`), updated to `fl32` on open.
    pub format: VlcFourcc,
    /// Parent object variable store used by `var_CreateGetFloat`.
    pub variables: HashMap<String, VlcValue>,
    /// Initialized dynamics filter state (`p_sys`).
    pub p_sys: Option<Box<filter_sys_t>>,
}

/// Idiomatic Rust alias for [`filter_t`].
pub type DynamicsFilter = filter_t;

impl filter_t {
    /// Creates a new filter host context for the given sample rate and channel count.
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            sample_rate,
            channels,
            format: VlcFourcc::from_bytes(*b"fl32"),
            variables: HashMap::new(),
            p_sys: None,
        }
    }

    fn read_float_var(&self, name: &str, default_val: f32) -> f32 {
        match self.variables.get(name) {
            Some(VlcValue::Float(v)) if v.is_finite() => *v,
            Some(VlcValue::Int(v)) => *v as f32,
            _ => default_val,
        }
    }
}

/// Cubic Catmull-Rom-style interpolation matching `CubeInterp` in `dynamics.c`.
#[inline]
fn cube_interp(f_fr: f32, f_inm1: f32, f_in: f32, f_inp1: f32, f_inp2: f32) -> f32 {
    f_in + 0.5
        * f_fr
        * (f_inp1
            - f_inm1
            + f_fr
                * (4.0 * f_inp1 + 2.0 * f_inm1 - 5.0 * f_in - f_inp2
                    + f_fr * (3.0 * (f_in - f_inp1) - f_inm1 + f_inp2)))
}

#[inline]
fn clamp_param(val: f32, min: f32, max: f32) -> f32 {
    if val.is_nan() {
        min
    } else {
        val.clamp(min, max)
    }
}

impl filter_sys_t {
    /// Initializes a [`filter_sys_t`] lookup-table and timing state for `sample_rate`.
    pub fn new(
        sample_rate: f32,
        p_varnames: &'static vlc_dynamics_varnames_t,
        pf_gain: gain_fn_t,
        f_threshold_min: f32,
    ) -> VlcResult<Self> {
        if !sample_rate.is_finite() || sample_rate <= 0.0 {
            return Err(VlcError::InvalidArg(
                "sample_rate must be a finite positive number".to_owned(),
            ));
        }
        if !f_threshold_min.is_finite() || f_threshold_min > 0.0 {
            return Err(VlcError::InvalidArg(
                "f_threshold_min must be finite and <= 0.0 dB".to_owned(),
            ));
        }
        p_varnames.validate()?;

        let mut pf_as = [0.0_f32; A_TBL];
        pf_as[0] = 1.0;
        for (i, slot) in pf_as.iter_mut().enumerate().skip(1) {
            *slot = (-1.0 / (sample_rate * (i as f32) / (A_TBL as f32))).exp();
        }

        let f_num = 0.01 * sample_rate;
        let rms_count = clamp_param(0.5 * f_num, 1.0, RMS_BUF_SIZE as f32).round_ties_even() as usize;
        let la_count = clamp_param(f_num, 1.0, LOOKAHEAD_SIZE as f32).round_ties_even() as usize;

        let mut pf_lin_data = [0.0_f32; LIN_TABLE_SIZE];
        for (i, slot) in pf_lin_data.iter_mut().enumerate() {
            let db = (DB_MAX - DB_MIN) * (i as f32) / (LIN_TABLE_SIZE as f32) + DB_MIN;
            *slot = 10.0_f32.powf(db / 20.0);
        }

        let mut pf_db_data = [0.0_f32; DB_TABLE_SIZE];
        for (i, slot) in pf_db_data.iter_mut().enumerate() {
            let lin = (LIN_MAX - LIN_MIN) * (i as f32) / (DB_TABLE_SIZE as f32) + LIN_MIN;
            *slot = 20.0 * lin.log10();
        }

        Ok(Self {
            pf_as,
            rms_count: rms_count.max(1),
            la_count: la_count.max(1),
            pf_db_data,
            pf_lin_data,
            f_rms_peak: 0.0,
            f_attack: 25.0,
            f_release: 100.0,
            f_threshold: clamp_param(-12.0, f_threshold_min, 0.0),
            f_ratio: 4.0,
            f_knee: 2.5,
            f_makeup_gain: 0.0,
            pf_gain,
            f_threshold_min,
            p_varnames,
        })
    }
}

/// Converts a decibel value `f_db` to linear amplitude using `p_sys`'s internal
/// lookup table (`vlc_dynamics_Db2Lin`).
pub fn vlc_dynamics_Db2Lin(f_db: f32, p_sys: &filter_sys_t) -> f32 {
    let f_scale = (f_db - DB_MIN) * (LIN_TABLE_SIZE as f32) / (DB_MAX - DB_MIN);
    let i_base = (f_scale - 0.5).round_ties_even() as i32;
    let f_ofs = f_scale - (i_base as f32);

    if i_base < 1 {
        0.0
    } else if i_base > (LIN_TABLE_SIZE as i32) - 3 {
        p_sys.pf_lin_data[LIN_TABLE_SIZE - 2]
    } else {
        let idx = i_base as usize;
        cube_interp(
            f_ofs,
            p_sys.pf_lin_data[idx - 1],
            p_sys.pf_lin_data[idx],
            p_sys.pf_lin_data[idx + 1],
            p_sys.pf_lin_data[idx + 2],
        )
    }
}

/// Converts a linear amplitude `f_lin` to decibels using `p_sys`'s internal
/// lookup table (`vlc_dynamics_Lin2Db`).
pub fn vlc_dynamics_Lin2Db(f_lin: f32, p_sys: &filter_sys_t) -> f32 {
    let f_scale = (f_lin - LIN_MIN) * (DB_TABLE_SIZE as f32) / (LIN_MAX - LIN_MIN);
    let i_base = (f_scale - 0.5).round_ties_even() as i32;
    let f_ofs = f_scale - (i_base as f32);

    if i_base < 2 {
        p_sys.pf_db_data[2] * f_scale * 0.5 - 23.0 * (2.0 - f_scale)
    } else if i_base > (DB_TABLE_SIZE as i32) - 3 {
        p_sys.pf_db_data[DB_TABLE_SIZE - 2]
    } else {
        let idx = i_base as usize;
        cube_interp(
            f_ofs,
            p_sys.pf_db_data[idx - 1],
            p_sys.pf_db_data[idx],
            p_sys.pf_db_data[idx + 1],
            p_sys.pf_db_data[idx + 2],
        )
    }
}

/// Shared filter initialization for dynamic-range audio filters (`vlc_dynamics_OpenCommon`).
///
/// Builds lookup tables, computes sample-rate-dependent RMS/lookahead window
/// counts, reads and clamps initial configuration variables from `p_filter`,
/// and enforces `fl32` sample format.
pub fn vlc_dynamics_OpenCommon(
    p_filter: &mut filter_t,
    p_varnames: &'static vlc_dynamics_varnames_t,
    pf_gain: gain_fn_t,
    f_threshold_min: f32,
) -> VlcResult<()> {
    let mut sys = filter_sys_t::new(p_filter.sample_rate, p_varnames, pf_gain, f_threshold_min)?;

    sys.f_rms_peak = clamp_param(p_filter.read_float_var(p_varnames.rms_peak, 0.0), 0.0, 1.0);
    sys.f_attack = clamp_param(p_filter.read_float_var(p_varnames.attack, 25.0), 1.5, 400.0);
    sys.f_release = clamp_param(p_filter.read_float_var(p_varnames.release, 100.0), 2.0, 800.0);
    sys.f_threshold = clamp_param(
        p_filter.read_float_var(p_varnames.threshold, -12.0),
        f_threshold_min,
        0.0,
    );
    sys.f_ratio = clamp_param(p_filter.read_float_var(p_varnames.ratio, 4.0), 1.0, 20.0);
    sys.f_knee = clamp_param(p_filter.read_float_var(p_varnames.knee, 2.5), 1.0, 10.0);
    sys.f_makeup_gain = clamp_param(
        p_filter.read_float_var(p_varnames.makeup_gain, 0.0),
        0.0,
        24.0,
    );

    p_filter.format = VlcFourcc::from_bytes(*b"fl32");
    p_filter.p_sys = Some(Box::new(sys));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_VARNAMES: vlc_dynamics_varnames_t = vlc_dynamics_varnames_t {
        rms_peak: "compressor-rms-peak",
        attack: "compressor-attack",
        release: "compressor-release",
        threshold: "compressor-threshold",
        ratio: "compressor-ratio",
        knee: "compressor-knee",
        makeup_gain: "compressor-makeup-gain",
    };

    fn unity_gain(
        _f_env: f32,
        _f_threshold: f32,
        _f_knee: f32,
        _f_rs: f32,
        _f_kn_lo: f32,
        _f_kn_hi: f32,
        _p_sys: &filter_sys_t,
    ) -> f32 {
        1.0
    }

    #[test]
    fn text_constants_and_varnames_match_upstream() {
        assert_eq!(RMS_PEAK_TEXT, "RMS/peak");
        assert_eq!(MAKEUP_GAIN_LONGTEXT, "Set the makeup gain in dB (0 ... 24).");
        assert_eq!(TEST_VARNAMES.all().len(), 7);
        assert!(TEST_VARNAMES.validate().is_ok());

        let invalid = vlc_dynamics_varnames_t {
            rms_peak: "",
            ..TEST_VARNAMES
        };
        assert!(matches!(invalid.validate(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn open_common_initializes_clamped_params_and_tables() {
        let mut filter = filter_t::new(48_000.0, 2);
        filter
            .variables
            .insert("compressor-rms-peak".to_owned(), VlcValue::Float(2.5));
        filter
            .variables
            .insert("compressor-attack".to_owned(), VlcValue::Float(0.2));
        filter
            .variables
            .insert("compressor-threshold".to_owned(), VlcValue::Float(-50.0));
        filter
            .variables
            .insert("compressor-makeup-gain".to_owned(), VlcValue::Float(12.0));

        vlc_dynamics_OpenCommon(&mut filter, &TEST_VARNAMES, unity_gain, -30.0)
            .expect("OpenCommon should succeed");

        assert_eq!(filter.format, VlcFourcc::from_bytes(*b"fl32"));
        let sys = filter.p_sys.as_ref().expect("p_sys must be populated");
        assert_eq!(sys.f_rms_peak, 1.0);
        assert_eq!(sys.f_attack, 1.5);
        assert_eq!(sys.f_threshold, -30.0);
        assert_eq!(sys.f_makeup_gain, 12.0);
        assert_eq!(sys.rms_count, 240);
        assert_eq!(sys.la_count, 480);
        assert!((sys.pf_as[0] - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn db_lin_lookup_conversions_are_accurate() {
        let sys = filter_sys_t::new(48_000.0, &TEST_VARNAMES, unity_gain, -30.0)
            .expect("valid filter_sys_t");

        let lin_0db = vlc_dynamics_Db2Lin(0.0, &sys);
        assert!((lin_0db - 1.0).abs() < 0.01, "0 dB -> {lin_0db}");

        let lin_6db = vlc_dynamics_Db2Lin(6.0206, &sys);
        assert!((lin_6db - 2.0).abs() < 0.02, "+6 dB -> {lin_6db}");

        assert_eq!(vlc_dynamics_Db2Lin(-120.0, &sys), 0.0);

        let db_unity = vlc_dynamics_Lin2Db(1.0, &sys);
        assert!(db_unity.abs() < 0.05, "1.0 -> {db_unity} dB");

        let db_half = vlc_dynamics_Lin2Db(0.5, &sys);
        assert!((db_half - (-6.0206)).abs() < 0.05, "0.5 -> {db_half} dB");
    }

    #[test]
    fn open_common_rejects_invalid_sample_rate() {
        let mut filter = filter_t::new(0.0, 2);
        let err = vlc_dynamics_OpenCommon(&mut filter, &TEST_VARNAMES, unity_gain, -30.0)
            .expect_err("zero sample rate must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(filter.p_sys.is_none());
    }
}
