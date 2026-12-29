//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/expander.c`.
//!
//! Upstream file: `modules/audio_filter/expander.c` (Dynamic range expander module)
//! Copyright (C) 2026 VideoLAN
//! Authors: Brandon Li <brandonli2006ma@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use crate::prelude::*;

/// Minimum threshold allowed by the expander module (`-60.0f` passed to `vlc_dynamics_OpenCommon`).
pub const EXPANDER_THRESHOLD_MIN_DB: f32 = -60.0;

/// Module short name (`set_shortname( N_("Expander") )`).
pub const EXPANDER_SHORTNAME: &str = "Expander";

/// Module description (`set_description( N_("Dynamic range expander") )`).
pub const EXPANDER_DESCRIPTION: &str = "Dynamic range expander";

/// Module capability (`set_capability( "audio filter", 0 )`).
pub const EXPANDER_CAPABILITY: &str = "audio filter";

/// Module capability priority score.
pub const EXPANDER_SCORE: i32 = 0;

/// Module shortcut (`add_shortcut( "expander" )`).
pub const EXPANDER_SHORTCUT: &str = "expander";

/// Module stream category (`SUBCAT_AUDIO_AFILTER`).
pub const EXPANDER_CATEGORY: EsCategory = EsCategory::Audio;

/// Option names passed to `vlc_dynamics_OpenCommon` (`vlc_dynamics_varnames_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ExpanderVarNames {
    pub rms_peak: &'static str,
    pub attack: &'static str,
    pub release: &'static str,
    pub threshold: &'static str,
    pub ratio: &'static str,
    pub knee: &'static str,
    pub makeup_gain: &'static str,
}

/// Static variable-name table matching `expander_varnames` in `expander.c`.
pub const EXPANDER_VARNAMES: ExpanderVarNames = ExpanderVarNames {
    rms_peak: "expander-rms-peak",
    attack: "expander-attack",
    release: "expander-release",
    threshold: "expander-threshold",
    ratio: "expander-ratio",
    knee: "expander-knee",
    makeup_gain: "expander-makeup-gain",
};

/// Float option specification matching `add_float_with_range(...)` in `vlc_module_begin()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ExpanderOptionSpec {
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub text: &'static str,
    pub long_text: &'static str,
}

impl ExpanderOptionSpec {
    /// Checks whether `value` is finite and within `[self.min, self.max]`.
    pub fn contains(&self, value: f32) -> bool {
        value.is_finite() && value >= self.min && value <= self.max
    }

    /// Clamps `value` to `[self.min, self.max]` (returning `self.default` if non-finite).
    pub fn clamp(&self, value: f32) -> f32 {
        if !value.is_finite() {
            return self.default;
        }
        value.clamp(self.min, self.max)
    }
}

/// All 7 float parameter specs declared in `expander.c`'s module descriptor.
pub const EXPANDER_OPTION_SPECS: [ExpanderOptionSpec; 7] = [
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.rms_peak,
        default: 0.2,
        min: 0.0,
        max: 1.0,
        text: "RMS/peak",
        long_text: "Set the RMS/peak.",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.attack,
        default: 25.0,
        min: 1.5,
        max: 400.0,
        text: "Attack time",
        long_text: "Set the attack time in milliseconds.",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.release,
        default: 100.0,
        min: 2.0,
        max: 800.0,
        text: "Release time",
        long_text: "Set the release time in milliseconds.",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.threshold,
        default: -25.0,
        min: EXPANDER_THRESHOLD_MIN_DB,
        max: 0.0,
        text: "Threshold level",
        long_text: "Set the threshold level in dB.",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.ratio,
        default: 2.0,
        min: 1.0,
        max: 20.0,
        text: "Ratio",
        long_text: "Set the ratio (n:1).",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.knee,
        default: 5.0,
        min: 1.0,
        max: 10.0,
        text: "Knee radius",
        long_text: "Set the knee radius in dB.",
    },
    ExpanderOptionSpec {
        name: EXPANDER_VARNAMES.makeup_gain,
        default: 0.0,
        min: 0.0,
        max: 24.0,
        text: "Makeup gain",
        long_text: "Set the makeup gain in dB (0 ... 24).",
    },
];

/// Abstraction for `vlc_dynamics_Lin2Db` and `vlc_dynamics_Db2Lin`.
pub trait DynamicsDbConverter {
    fn lin_to_db(&self, lin: f32) -> f32;
    fn db_to_lin(&self, db: f32) -> f32;
}

/// Exact IEEE floating-point `dB <-> linear` converter (`20 * log10(x)` / `10^(db / 20)`).
#[derive(Debug, Copy, Clone, Default)]
pub struct ExactDbConverter;

impl DynamicsDbConverter for ExactDbConverter {
    fn lin_to_db(&self, lin: f32) -> f32 {
        if lin <= 0.0 {
            -200.0
        } else {
            20.0 * lin.log10()
        }
    }

    fn db_to_lin(&self, db: f32) -> f32 {
        10.0_f32.powf(db / 20.0)
    }
}

/// Computes the expander gain multiplier for envelope level `f_env` using a custom dB converter.
///
/// Direct port of `ExpanderGain()` in `modules/audio_filter/expander.c`:
/// - Above `f_kn_hi`: unity gain (`1.0`).
/// - Inside the soft knee `(f_kn_lo, f_kn_hi)`: quadratic dB attenuation
///   `Db2Lin(-f_knee * f_rs * f_x * f_x * 0.25)` where
///   `f_x = (f_threshold + f_knee - Lin2Db(f_env)) / f_knee`.
/// - Below `f_kn_lo`: linear-in-dB downward expansion
///   `Db2Lin((Lin2Db(f_env) - f_threshold) * f_rs)`.
pub fn expander_gain_with<C: DynamicsDbConverter + ?Sized>(
    f_env: f32,
    f_threshold: f32,
    f_knee: f32,
    f_rs: f32,
    f_kn_lo: f32,
    f_kn_hi: f32,
    converter: &C,
) -> f32 {
    if f_env >= f_kn_hi {
        return 1.0;
    }

    if f_env > f_kn_lo {
        let f_x = (f_threshold + f_knee - converter.lin_to_db(f_env)) / f_knee;
        return converter.db_to_lin(-f_knee * f_rs * f_x * f_x * 0.25);
    }

    converter.db_to_lin((converter.lin_to_db(f_env) - f_threshold) * f_rs)
}

/// Computes the expander gain multiplier using [`ExactDbConverter`].
pub fn expander_gain(
    f_env: f32,
    f_threshold: f32,
    f_knee: f32,
    f_rs: f32,
    f_kn_lo: f32,
    f_kn_hi: f32,
) -> f32 {
    expander_gain_with(
        f_env,
        f_threshold,
        f_knee,
        f_rs,
        f_kn_lo,
        f_kn_hi,
        &ExactDbConverter,
    )
}

/// Validated runtime parameters for the VLC dynamic range expander.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ExpanderParams {
    pub rms_peak: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub makeup_gain_db: f32,
}

impl Default for ExpanderParams {
    fn default() -> Self {
        Self {
            rms_peak: EXPANDER_OPTION_SPECS[0].default,
            attack_ms: EXPANDER_OPTION_SPECS[1].default,
            release_ms: EXPANDER_OPTION_SPECS[2].default,
            threshold_db: EXPANDER_OPTION_SPECS[3].default,
            ratio: EXPANDER_OPTION_SPECS[4].default,
            knee_db: EXPANDER_OPTION_SPECS[5].default,
            makeup_gain_db: EXPANDER_OPTION_SPECS[6].default,
        }
    }
}

impl ExpanderParams {
    /// Validates all fields against the upstream `add_float_with_range` bounds.
    pub fn validate(&self) -> VlcResult<()> {
        let checks = [
            (&EXPANDER_OPTION_SPECS[0], self.rms_peak),
            (&EXPANDER_OPTION_SPECS[1], self.attack_ms),
            (&EXPANDER_OPTION_SPECS[2], self.release_ms),
            (&EXPANDER_OPTION_SPECS[3], self.threshold_db),
            (&EXPANDER_OPTION_SPECS[4], self.ratio),
            (&EXPANDER_OPTION_SPECS[5], self.knee_db),
            (&EXPANDER_OPTION_SPECS[6], self.makeup_gain_db),
        ];

        for (spec, val) in checks {
            if !spec.contains(val) {
                return Err(VlcError::InvalidArg(format!(
                    "{} ({val}) out of range [{}, {}]",
                    spec.name, spec.min, spec.max
                )));
            }
        }
        Ok(())
    }

    /// Parses and validates parameter overrides from `(name, VlcValue)` pairs.
    pub fn from_vlc_values<'a, I>(vars: I) -> VlcResult<Self>
    where
        I: IntoIterator<Item = (&'a str, &'a VlcValue)>,
    {
        let mut params = Self::default();
        for (name, val) in vars {
            let f = match val {
                VlcValue::Float(v) => *v,
                VlcValue::Int(v) => *v as f32,
                _ => {
                    return Err(VlcError::BadVar);
                }
            };

            if name == EXPANDER_VARNAMES.rms_peak {
                params.rms_peak = f;
            } else if name == EXPANDER_VARNAMES.attack {
                params.attack_ms = f;
            } else if name == EXPANDER_VARNAMES.release {
                params.release_ms = f;
            } else if name == EXPANDER_VARNAMES.threshold {
                params.threshold_db = f;
            } else if name == EXPANDER_VARNAMES.ratio {
                params.ratio = f;
            } else if name == EXPANDER_VARNAMES.knee {
                params.knee_db = f;
            } else if name == EXPANDER_VARNAMES.makeup_gain {
                params.makeup_gain_db = f;
            } else {
                return Err(VlcError::NoVar);
            }
        }
        params.validate()?;
        Ok(params)
    }

    /// Slope factor `(ratio - 1.0) / ratio` computed by `dynamics.c` and passed as `f_rs`.
    pub fn ratio_slope(&self) -> f32 {
        (self.ratio - 1.0) / self.ratio
    }

    /// Lower and upper linear knee bounds `(f_kn_lo, f_kn_hi)` for a given converter.
    pub fn knee_bounds<C: DynamicsDbConverter + ?Sized>(&self, converter: &C) -> (f32, f32) {
        (
            converter.db_to_lin(self.threshold_db - self.knee_db),
            converter.db_to_lin(self.threshold_db + self.knee_db),
        )
    }
}

/// Opened expander filter instance corresponding to `Open(vlc_object_t *p_this)`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ExpanderFilter {
    pub varnames: ExpanderVarNames,
    pub threshold_min_db: f32,
    pub params: ExpanderParams,
}

/// Opens the expander filter (`Open` in `modules/audio_filter/expander.c`), validating parameters
/// and binding `EXPANDER_VARNAMES` and `EXPANDER_THRESHOLD_MIN_DB`.
pub fn open(params: ExpanderParams) -> VlcResult<ExpanderFilter> {
    params.validate()?;
    Ok(ExpanderFilter {
        varnames: EXPANDER_VARNAMES,
        threshold_min_db: EXPANDER_THRESHOLD_MIN_DB,
        params,
    })
}

impl ExpanderFilter {
    /// Evaluates the expander gain curve for envelope `f_env` using `ExactDbConverter`.
    pub fn gain(&self, f_env: f32) -> f32 {
        self.gain_with(f_env, &ExactDbConverter)
    }

    /// Evaluates the expander gain curve for envelope `f_env` using a custom `DynamicsDbConverter`.
    pub fn gain_with<C: DynamicsDbConverter + ?Sized>(&self, f_env: f32, converter: &C) -> f32 {
        let (f_kn_lo, f_kn_hi) = self.params.knee_bounds(converter);
        expander_gain_with(
            f_env,
            self.params.threshold_db,
            self.params.knee_db,
            self.params.ratio_slope(),
            f_kn_lo,
            f_kn_hi,
            converter,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_varnames_and_module_defaults() {
        assert_eq!(EXPANDER_VARNAMES.rms_peak, "expander-rms-peak");
        assert_eq!(EXPANDER_VARNAMES.attack, "expander-attack");
        assert_eq!(EXPANDER_VARNAMES.release, "expander-release");
        assert_eq!(EXPANDER_VARNAMES.threshold, "expander-threshold");
        assert_eq!(EXPANDER_VARNAMES.ratio, "expander-ratio");
        assert_eq!(EXPANDER_VARNAMES.knee, "expander-knee");
        assert_eq!(EXPANDER_VARNAMES.makeup_gain, "expander-makeup-gain");
        assert_eq!(EXPANDER_THRESHOLD_MIN_DB, -60.0);
        assert_eq!(EXPANDER_CATEGORY, EsCategory::Audio);
        assert_eq!(EXPANDER_SHORTCUT, "expander");

        let defaults = ExpanderParams::default();
        assert_eq!(defaults.rms_peak, 0.2);
        assert_eq!(defaults.attack_ms, 25.0);
        assert_eq!(defaults.release_ms, 100.0);
        assert_eq!(defaults.threshold_db, -25.0);
        assert_eq!(defaults.ratio, 2.0);
        assert_eq!(defaults.knee_db, 5.0);
        assert_eq!(defaults.makeup_gain_db, 0.0);
        assert!(defaults.validate().is_ok());
    }

    #[test]
    fn test_expander_gain_regions_and_continuity() {
        let filter = open(ExpanderParams {
            threshold_db: -25.0,
            ratio: 2.0,
            knee_db: 5.0,
            ..ExpanderParams::default()
        })
        .expect("default params should open");

        let conv = ExactDbConverter;
        let (kn_lo, kn_hi) = filter.params.knee_bounds(&conv);

        // Above upper knee: unity gain (1.0).
        assert_eq!(filter.gain(kn_hi), 1.0);
        assert_eq!(filter.gain(kn_hi * 2.0), 1.0);

        // At lower knee boundary: soft-knee and below-knee formulas match.
        // At threshold - knee (-30 dB), f_x = 2.0 => -5 * 0.5 * 4 * 0.25 = -2.5 dB.
        // Below-knee at -30 dB: (-30 - (-25)) * 0.5 = -2.5 dB.
        let just_above_lo = filter.gain(kn_lo * 1.0001);
        let at_lo = filter.gain(kn_lo);
        assert!((just_above_lo - at_lo).abs() < 1e-3);

        // At threshold (-25 dB): f_x = 1.0 => -5 * 0.5 * 1 * 0.25 = -0.625 dB.
        let env_at_thresh = conv.db_to_lin(-25.0);
        let expected_at_thresh = conv.db_to_lin(-0.625);
        assert!((filter.gain(env_at_thresh) - expected_at_thresh).abs() < 1e-5);

        // Far below threshold (-45 dB): (-45 - (-25)) * 0.5 = -10 dB gain.
        let env_low = conv.db_to_lin(-45.0);
        let expected_low = conv.db_to_lin(-10.0);
        assert!((filter.gain(env_low) - expected_low).abs() < 1e-5);
    }

    #[test]
    fn test_from_vlc_values_and_validation() {
        let thresh = VlcValue::Float(-30.0);
        let ratio = VlcValue::Float(4.0);
        let params = ExpanderParams::from_vlc_values([
            (EXPANDER_VARNAMES.threshold, &thresh),
            (EXPANDER_VARNAMES.ratio, &ratio),
        ])
        .expect("valid overrides should parse");

        assert_eq!(params.threshold_db, -30.0);
        assert_eq!(params.ratio, 4.0);
        assert!((params.ratio_slope() - 0.75).abs() < 1e-6);

        let bad_thresh = VlcValue::Float(-75.0);
        let err = ExpanderParams::from_vlc_values([(EXPANDER_VARNAMES.threshold, &bad_thresh)])
            .expect_err("threshold below -60 dB must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let bad_type = VlcValue::String("fast".to_owned());
        assert_eq!(
            ExpanderParams::from_vlc_values([(EXPANDER_VARNAMES.attack, &bad_type)]),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            ExpanderParams::from_vlc_values([("unknown-var", &thresh)]),
            Err(VlcError::NoVar)
        );
    }
}
