//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/limiter.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/audio_filter/limiter.c` (Peak limiter module)
//! - Copyright (C) 2026 VideoLAN
//! - Authors: Brandon Li <brandonli2006ma@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Minimum threshold value (in dB) passed to common dynamics initialization.
pub const LIMITER_THRESHOLD_MIN: f32 = -60.0;

/// Option UI labels from `modules/audio_filter/dynamics.h`.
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

/// VLC variable names shared with the common dynamics engine (`vlc_dynamics_varnames_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDynamicsVarnames {
    pub rms_peak: &'static str,
    pub attack: &'static str,
    pub release: &'static str,
    pub threshold: &'static str,
    pub ratio: &'static str,
    pub knee: &'static str,
    pub makeup_gain: &'static str,
}

/// Static variable name mapping for the peak limiter (`limiter_varnames`).
pub const LIMITER_VARNAMES: VlcDynamicsVarnames = VlcDynamicsVarnames {
    rms_peak: "limiter-rms-peak",
    attack: "limiter-attack",
    release: "limiter-release",
    threshold: "limiter-threshold",
    ratio: "limiter-ratio",
    knee: "limiter-knee",
    makeup_gain: "limiter-makeup-gain",
};

/// Bounded floating-point module option specification (`add_float_with_range`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FloatOptionSpec {
    pub name: &'static str,
    pub default_value: f32,
    pub min_value: f32,
    pub max_value: f32,
    pub short_text: &'static str,
    pub long_text: &'static str,
}

impl FloatOptionSpec {
    /// Returns `true` if `value` is finite and within `[min_value, max_value]`.
    pub fn contains(&self, value: f32) -> bool {
        value.is_finite() && value >= self.min_value && value <= self.max_value
    }

    /// Clamps `value` to `[min_value, max_value]`, falling back to `default_value` for NaN.
    pub fn clamp(&self, value: f32) -> f32 {
        if value.is_nan() {
            self.default_value
        } else {
            value.clamp(self.min_value, self.max_value)
        }
    }
}

/// Parameter declarations from `vlc_module_begin()` .. `vlc_module_end()`.
pub const LIMITER_OPTIONS: [FloatOptionSpec; 7] = [
    FloatOptionSpec {
        name: LIMITER_VARNAMES.rms_peak,
        default_value: 1.0,
        min_value: 0.0,
        max_value: 1.0,
        short_text: RMS_PEAK_TEXT,
        long_text: RMS_PEAK_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.attack,
        default_value: 1.5,
        min_value: 1.5,
        max_value: 400.0,
        short_text: ATTACK_TEXT,
        long_text: ATTACK_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.release,
        default_value: 50.0,
        min_value: 2.0,
        max_value: 800.0,
        short_text: RELEASE_TEXT,
        long_text: RELEASE_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.threshold,
        default_value: -3.0,
        min_value: -60.0,
        max_value: 0.0,
        short_text: THRESHOLD_TEXT,
        long_text: THRESHOLD_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.ratio,
        default_value: 20.0,
        min_value: 1.0,
        max_value: 20.0,
        short_text: RATIO_TEXT,
        long_text: RATIO_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.knee,
        default_value: 1.0,
        min_value: 1.0,
        max_value: 10.0,
        short_text: KNEE_TEXT,
        long_text: KNEE_LONGTEXT,
    },
    FloatOptionSpec {
        name: LIMITER_VARNAMES.makeup_gain,
        default_value: 0.0,
        min_value: 0.0,
        max_value: 24.0,
        short_text: MAKEUP_GAIN_TEXT,
        long_text: MAKEUP_GAIN_LONGTEXT,
    },
];

/// Module descriptor mirroring the VLC plugin metadata block in `limiter.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LimiterModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub category: EsCategory,
    pub shortcut: &'static str,
    pub threshold_min: f32,
    pub varnames: VlcDynamicsVarnames,
    pub options: [FloatOptionSpec; 7],
}

/// Static descriptor for the `"limiter"` audio filter module.
pub const LIMITER_MODULE: LimiterModuleDescriptor = LimiterModuleDescriptor {
    shortname: "Limiter",
    description: "Peak limiter",
    capability: "audio filter",
    score: 0,
    category: EsCategory::Audio,
    shortcut: "limiter",
    threshold_min: LIMITER_THRESHOLD_MIN,
    varnames: LIMITER_VARNAMES,
    options: LIMITER_OPTIONS,
};

/// Abstraction over `vlc_dynamics_Lin2Db` and `vlc_dynamics_Db2Lin`.
pub trait DynamicsDbConverter {
    /// Converts a linear amplitude envelope to decibels (`vlc_dynamics_Lin2Db`).
    fn lin_to_db(&self, lin: f32) -> f32;

    /// Converts decibels to a linear gain multiplier (`vlc_dynamics_Db2Lin`).
    fn db_to_lin(&self, db: f32) -> f32;
}

/// Exact mathematical dB <-> linear converter (`20 * log10(lin)` / `10^(db / 20)`).
#[derive(Debug, Copy, Clone, Default)]
pub struct ExactDbConverter;

impl DynamicsDbConverter for ExactDbConverter {
    fn lin_to_db(&self, lin: f32) -> f32 {
        20.0 * lin.max(1e-10).log10()
    }

    fn db_to_lin(&self, db: f32) -> f32 {
        10.0_f32.powf(db / 20.0)
    }
}

/// Signature of the gain curve callback (`gain_fn_t` in `dynamics.h`).
pub type GainFn = fn(
    env: f32,
    threshold: f32,
    knee: f32,
    rs: f32,
    kn_lo: f32,
    kn_hi: f32,
    sys: &dyn DynamicsDbConverter,
) -> f32;

/// Computes the peak limiter linear gain multiplier (`LimiterGain` in `limiter.c`).
///
/// - Below or at `kn_lo`: unity gain (`1.0`).
/// - Above or at `kn_hi`: hard peak limiting (`db_to_lin(-(env_db - threshold))`).
/// - Inside the soft knee `(kn_lo, kn_hi)`: quadratic transition in dB domain.
pub fn limiter_gain(
    env: f32,
    threshold: f32,
    knee: f32,
    _rs: f32,
    kn_lo: f32,
    kn_hi: f32,
    sys: &dyn DynamicsDbConverter,
) -> f32 {
    if env <= kn_lo {
        return 1.0;
    }

    let env_db = sys.lin_to_db(env);
    let excess_db = env_db - threshold;

    if env >= kn_hi {
        return sys.db_to_lin(-excess_db);
    }

    let x = (env_db - (threshold - knee)) / (2.0 * knee);
    sys.db_to_lin(-excess_db * x * x)
}

/// Runtime configuration parameters for the peak limiter filter.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct LimiterConfig {
    pub rms_peak: f32,
    pub attack: f32,
    pub release: f32,
    pub threshold: f32,
    pub ratio: f32,
    pub knee: f32,
    pub makeup_gain: f32,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            rms_peak: LIMITER_OPTIONS[0].default_value,
            attack: LIMITER_OPTIONS[1].default_value,
            release: LIMITER_OPTIONS[2].default_value,
            threshold: LIMITER_OPTIONS[3].default_value,
            ratio: LIMITER_OPTIONS[4].default_value,
            knee: LIMITER_OPTIONS[5].default_value,
            makeup_gain: LIMITER_OPTIONS[6].default_value,
        }
    }
}

impl LimiterConfig {
    /// Validates every parameter against `LIMITER_OPTIONS`.
    pub fn validate(&self) -> VlcResult<()> {
        let values = [
            self.rms_peak,
            self.attack,
            self.release,
            self.threshold,
            self.ratio,
            self.knee,
            self.makeup_gain,
        ];
        for (spec, value) in LIMITER_OPTIONS.iter().zip(values) {
            if !spec.contains(value) {
                return Err(VlcError::InvalidArg(format!(
                    "{} ({}) out of range [{}, {}]",
                    spec.name, value, spec.min_value, spec.max_value
                )));
            }
        }
        Ok(())
    }

    /// Returns a copy with all fields clamped to their declared module ranges.
    pub fn clamped(self) -> Self {
        Self {
            rms_peak: LIMITER_OPTIONS[0].clamp(self.rms_peak),
            attack: LIMITER_OPTIONS[1].clamp(self.attack),
            release: LIMITER_OPTIONS[2].clamp(self.release),
            threshold: LIMITER_OPTIONS[3].clamp(self.threshold),
            ratio: LIMITER_OPTIONS[4].clamp(self.ratio),
            knee: LIMITER_OPTIONS[5].clamp(self.knee),
            makeup_gain: LIMITER_OPTIONS[6].clamp(self.makeup_gain),
        }
    }

    /// Builds and validates a `LimiterConfig` from a VLC variable map.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let cfg = Self {
            rms_peak: read_float_var(vars, &LIMITER_OPTIONS[0])?,
            attack: read_float_var(vars, &LIMITER_OPTIONS[1])?,
            release: read_float_var(vars, &LIMITER_OPTIONS[2])?,
            threshold: read_float_var(vars, &LIMITER_OPTIONS[3])?,
            ratio: read_float_var(vars, &LIMITER_OPTIONS[4])?,
            knee: read_float_var(vars, &LIMITER_OPTIONS[5])?,
            makeup_gain: read_float_var(vars, &LIMITER_OPTIONS[6])?,
        };
        cfg.validate()?;
        Ok(cfg)
    }
}

fn read_float_var(vars: &HashMap<String, VlcValue>, spec: &FloatOptionSpec) -> VlcResult<f32> {
    match vars.get(spec.name) {
        None => Ok(spec.default_value),
        Some(VlcValue::Float(v)) => Ok(*v),
        Some(_) => Err(VlcError::BadVar),
    }
}

/// Initialization payload returned by `open()`, mirroring the arguments passed to
/// `vlc_dynamics_OpenCommon` in `limiter.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct LimiterOpenState {
    pub varnames: &'static VlcDynamicsVarnames,
    pub gain_fn: GainFn,
    pub threshold_min: f32,
    pub config: LimiterConfig,
}

/// Ports `Open(vlc_object_t *)` by binding `LIMITER_VARNAMES`, `limiter_gain`, and
/// `LIMITER_THRESHOLD_MIN` (`-60.0`), along with validated variable configuration.
pub fn open(vars: &HashMap<String, VlcValue>) -> VlcResult<LimiterOpenState> {
    let config = LimiterConfig::from_vars(vars)?;
    Ok(LimiterOpenState {
        varnames: &LIMITER_VARNAMES,
        gain_fn: limiter_gain,
        threshold_min: LIMITER_THRESHOLD_MIN,
        config,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_varnames_match_upstream() {
        assert_eq!(LIMITER_MODULE.shortname, "Limiter");
        assert_eq!(LIMITER_MODULE.description, "Peak limiter");
        assert_eq!(LIMITER_MODULE.capability, "audio filter");
        assert_eq!(LIMITER_MODULE.score, 0);
        assert_eq!(LIMITER_MODULE.category, EsCategory::Audio);
        assert_eq!(LIMITER_MODULE.shortcut, "limiter");
        assert_eq!(LIMITER_MODULE.threshold_min, -60.0);

        assert_eq!(LIMITER_VARNAMES.rms_peak, "limiter-rms-peak");
        assert_eq!(LIMITER_VARNAMES.attack, "limiter-attack");
        assert_eq!(LIMITER_VARNAMES.release, "limiter-release");
        assert_eq!(LIMITER_VARNAMES.threshold, "limiter-threshold");
        assert_eq!(LIMITER_VARNAMES.ratio, "limiter-ratio");
        assert_eq!(LIMITER_VARNAMES.knee, "limiter-knee");
        assert_eq!(LIMITER_VARNAMES.makeup_gain, "limiter-makeup-gain");
    }

    #[test]
    fn limiter_gain_regions_behave_accurately() {
        let conv = ExactDbConverter;
        let threshold = -6.0;
        let knee = 2.0;
        let kn_lo = conv.db_to_lin(threshold - knee);
        let kn_hi = conv.db_to_lin(threshold + knee);

        // Below or at lower knee boundary: unity gain.
        assert_eq!(limiter_gain(kn_lo, threshold, knee, 0.0, kn_lo, kn_hi, &conv), 1.0);
        assert_eq!(limiter_gain(0.1 * kn_lo, threshold, knee, 0.0, kn_lo, kn_hi, &conv), 1.0);

        // Above upper knee boundary: env * gain == threshold_lin (brickwall ceiling).
        let env_high = conv.db_to_lin(0.0); // 0 dBFS, 6 dB over threshold
        let gain_high = limiter_gain(env_high, threshold, knee, 0.0, kn_lo, kn_hi, &conv);
        let limited_db = conv.lin_to_db(env_high * gain_high);
        assert!((limited_db - threshold).abs() < 1e-4, "limited_db={limited_db}");

        // Midpoint inside soft knee (at threshold, x = 0.5, gain_db = 0.0 since excess_db == 0).
        let env_thresh = conv.db_to_lin(threshold);
        let gain_at_thresh = limiter_gain(env_thresh, threshold, knee, 0.0, kn_lo, kn_hi, &conv);
        assert!((gain_at_thresh - 1.0).abs() < 1e-5);

        // Upper half of soft knee (env_db = threshold + 1.0 => x = 0.75 => -1.0 * 0.5625 dB).
        let env_mid_hi = conv.db_to_lin(threshold + 1.0);
        let gain_mid_hi = limiter_gain(env_mid_hi, threshold, knee, 0.0, kn_lo, kn_hi, &conv);
        let expected_db = -1.0 * 0.75 * 0.75;
        assert!((conv.lin_to_db(gain_mid_hi) - expected_db).abs() < 1e-4);
    }

    #[test]
    fn open_and_config_validation() {
        let vars = HashMap::new();
        let state = open(&vars).expect("default vars should open cleanly");
        assert_eq!(state.threshold_min, -60.0);
        assert_eq!(state.config, LimiterConfig::default());

        let mut custom = HashMap::new();
        custom.insert("limiter-threshold".to_string(), VlcValue::Float(-12.0));
        custom.insert("limiter-knee".to_string(), VlcValue::Float(4.0));
        let state = open(&custom).expect("valid custom vars should open");
        assert_eq!(state.config.threshold, -12.0);
        assert_eq!(state.config.knee, 4.0);

        let mut bad_type = HashMap::new();
        bad_type.insert("limiter-attack".to_string(), VlcValue::Int(10));
        assert_eq!(open(&bad_type).unwrap_err(), VlcError::BadVar);

        let mut out_of_range = HashMap::new();
        out_of_range.insert("limiter-threshold".to_string(), VlcValue::Float(6.0));
        assert!(matches!(open(&out_of_range), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn config_clamping_handles_nan_and_bounds() {
        let dirty = LimiterConfig {
            rms_peak: -0.5,
            attack: 0.0,
            release: 9999.0,
            threshold: f32::NAN,
            ratio: 50.0,
            knee: 0.0,
            makeup_gain: -3.0,
        };
        let clamped = dirty.clamped();
        assert_eq!(clamped.rms_peak, 0.0);
        assert_eq!(clamped.attack, 1.5);
        assert_eq!(clamped.release, 800.0);
        assert_eq!(clamped.threshold, -3.0);
        assert_eq!(clamped.ratio, 20.0);
        assert_eq!(clamped.knee, 1.0);
        assert_eq!(clamped.makeup_gain, 0.0);
        assert!(clamped.validate().is_ok());
    }
}
