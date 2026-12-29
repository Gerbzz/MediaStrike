//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/compressor.c` — Dynamic range compressor.
//!
//! Upstream source: `modules/audio_filter/compressor.c`
//! Copyright (C) 2010 Ronald Wright
//! Author: Ronald Wright <logiconcepts819@gmail.com>
//! Original author: Steve Harris <steve@plugin.org.uk>
//! Modified by Brandon Li <brandonli2006ma@gmail.com>, 2026
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream VideoLAN VLC provenance.

use std::collections::HashMap;

use crate::prelude::*;

/// Module short name (`set_shortname(N_("Compressor"))`).
pub const MODULE_SHORTNAME: &str = "Compressor";
/// Module description (`set_description(N_("Dynamic range compressor"))`).
pub const MODULE_DESCRIPTION: &str = "Dynamic range compressor";
/// Module capability (`set_capability("audio filter", 0)`).
pub const MODULE_CAPABILITY: &str = "audio filter";
/// Module priority (`0`).
pub const MODULE_PRIORITY: i32 = 0;
/// Module subcategory identifier (`SUBCAT_AUDIO_AFILTER`).
pub const MODULE_SUBCATEGORY: &str = "Audio filters";
/// Module shortcut (`add_shortcut("compressor")`).
pub const MODULE_SHORTCUT: &str = "compressor";

/// Minimum threshold level in dB passed by `Open()` to `vlc_dynamics_OpenCommon()`.
pub const COMPRESSOR_THRESHOLD_MIN: f32 = -30.0;

/// UI labels and descriptions for dynamics parameters (from `dynamics.h`).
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

/// Default and range bounds for `compressor-rms-peak`.
pub const DEFAULT_RMS_PEAK: f32 = 0.2;
pub const MIN_RMS_PEAK: f32 = 0.0;
pub const MAX_RMS_PEAK: f32 = 1.0;

/// Default and range bounds for `compressor-attack` (ms).
pub const DEFAULT_ATTACK_MS: f32 = 25.0;
pub const MIN_ATTACK_MS: f32 = 1.5;
pub const MAX_ATTACK_MS: f32 = 400.0;

/// Default and range bounds for `compressor-release` (ms).
pub const DEFAULT_RELEASE_MS: f32 = 100.0;
pub const MIN_RELEASE_MS: f32 = 2.0;
pub const MAX_RELEASE_MS: f32 = 800.0;

/// Default and range bounds for `compressor-threshold` (dB).
pub const DEFAULT_THRESHOLD_DB: f32 = -11.0;
pub const MIN_THRESHOLD_DB: f32 = COMPRESSOR_THRESHOLD_MIN;
pub const MAX_THRESHOLD_DB: f32 = 0.0;

/// Default and range bounds for `compressor-ratio` (n:1).
pub const DEFAULT_RATIO: f32 = 4.0;
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 20.0;

/// Default and range bounds for `compressor-knee` (dB).
pub const DEFAULT_KNEE_DB: f32 = 5.0;
pub const MIN_KNEE_DB: f32 = 1.0;
pub const MAX_KNEE_DB: f32 = 10.0;

/// Default and range bounds for `compressor-makeup-gain` (dB).
pub const DEFAULT_MAKEUP_GAIN_DB: f32 = 7.0;
pub const MIN_MAKEUP_GAIN_DB: f32 = 0.0;
pub const MAX_MAKEUP_GAIN_DB: f32 = 24.0;

/// Configuration variable names struct (`vlc_dynamics_varnames_t`).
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

/// Static variable name table for the compressor module (`compressor_varnames`).
pub const COMPRESSOR_VARNAMES: VlcDynamicsVarnames = VlcDynamicsVarnames {
    rms_peak: "compressor-rms-peak",
    attack: "compressor-attack",
    release: "compressor-release",
    threshold: "compressor-threshold",
    ratio: "compressor-ratio",
    knee: "compressor-knee",
    makeup_gain: "compressor-makeup-gain",
};

/// Float option descriptor matching VLC's `add_float_with_range(...)`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FloatParamSpec {
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub text: &'static str,
    pub longtext: &'static str,
}

/// All 7 module option descriptors declared in `vlc_module_begin() ... vlc_module_end()`.
pub const COMPRESSOR_PARAMS: [FloatParamSpec; 7] = [
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.rms_peak,
        default: DEFAULT_RMS_PEAK,
        min: MIN_RMS_PEAK,
        max: MAX_RMS_PEAK,
        text: RMS_PEAK_TEXT,
        longtext: RMS_PEAK_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.attack,
        default: DEFAULT_ATTACK_MS,
        min: MIN_ATTACK_MS,
        max: MAX_ATTACK_MS,
        text: ATTACK_TEXT,
        longtext: ATTACK_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.release,
        default: DEFAULT_RELEASE_MS,
        min: MIN_RELEASE_MS,
        max: MAX_RELEASE_MS,
        text: RELEASE_TEXT,
        longtext: RELEASE_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.threshold,
        default: DEFAULT_THRESHOLD_DB,
        min: MIN_THRESHOLD_DB,
        max: MAX_THRESHOLD_DB,
        text: THRESHOLD_TEXT,
        longtext: THRESHOLD_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.ratio,
        default: DEFAULT_RATIO,
        min: MIN_RATIO,
        max: MAX_RATIO,
        text: RATIO_TEXT,
        longtext: RATIO_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.knee,
        default: DEFAULT_KNEE_DB,
        min: MIN_KNEE_DB,
        max: MAX_KNEE_DB,
        text: KNEE_TEXT,
        longtext: KNEE_LONGTEXT,
    },
    FloatParamSpec {
        name: COMPRESSOR_VARNAMES.makeup_gain,
        default: DEFAULT_MAKEUP_GAIN_DB,
        min: MIN_MAKEUP_GAIN_DB,
        max: MAX_MAKEUP_GAIN_DB,
        text: MAKEUP_GAIN_TEXT,
        longtext: MAKEUP_GAIN_LONGTEXT,
    },
];

/// Abstraction over `vlc_dynamics_Lin2Db` and `vlc_dynamics_Db2Lin`.
///
/// Upstream `compressor.c` calls into `dynamics.c` lookup tables via `filter_sys_t *`;
/// this trait decouples `CompressorGain` from a specific lookup-table implementation
/// while remaining 100% self-contained.
pub trait DynamicsDbConverter {
    /// Converts a linear amplitude ratio to decibels (`vlc_dynamics_Lin2Db`).
    fn lin_to_db(&self, lin: f32) -> f32;
    /// Converts a decibel value to a linear amplitude ratio (`vlc_dynamics_Db2Lin`).
    fn db_to_lin(&self, db: f32) -> f32;
}

/// Standard mathematical dB <-> linear converter (`20 * log10(x)` and `10^(dB / 20)`).
#[derive(Debug, Copy, Clone, Default)]
pub struct ExactDbConverter;

impl ExactDbConverter {
    /// Minimum linear floor used to avoid `-inf` on `log10(0.0)` (`LIN_MIN` in `dynamics.c`).
    pub const LIN_FLOOR: f32 = 0.000_000_000_2;
}

impl DynamicsDbConverter for ExactDbConverter {
    #[inline]
    fn lin_to_db(&self, lin: f32) -> f32 {
        20.0 * lin.max(Self::LIN_FLOOR).log10()
    }

    #[inline]
    fn db_to_lin(&self, db: f32) -> f32 {
        10.0_f32.powf(db * 0.05)
    }
}

/// Port of `CompressorGain()` from `modules/audio_filter/compressor.c` using a custom
/// dB/linear converter (`vlc_dynamics_Lin2Db` / `vlc_dynamics_Db2Lin`).
///
/// Parameters match the upstream signature:
/// - `f_env`: detected envelope level (linear)
/// - `f_threshold`: compression threshold (dB)
/// - `f_knee`: soft-knee radius (dB)
/// - `f_rs`: compression slope `(ratio - 1.0) / ratio`
/// - `f_kn_lo`: lower knee boundary in linear units (`Db2Lin(threshold - knee)`)
/// - `f_kn_hi`: upper knee boundary in linear units (`Db2Lin(threshold + knee)`)
#[inline]
pub fn compressor_gain_with<C: DynamicsDbConverter>(
    f_env: f32,
    f_threshold: f32,
    f_knee: f32,
    f_rs: f32,
    f_kn_lo: f32,
    f_kn_hi: f32,
    converter: &C,
) -> f32 {
    if f_env <= f_kn_lo {
        return 1.0;
    }

    if f_env < f_kn_hi {
        let f_x = -(f_threshold - f_knee - converter.lin_to_db(f_env)) / f_knee;
        return converter.db_to_lin(-f_knee * f_rs * f_x * f_x * 0.25);
    }

    converter.db_to_lin((f_threshold - converter.lin_to_db(f_env)) * f_rs)
}

/// Port of `CompressorGain()` using [`ExactDbConverter`].
#[inline]
pub fn compressor_gain(
    f_env: f32,
    f_threshold: f32,
    f_knee: f32,
    f_rs: f32,
    f_kn_lo: f32,
    f_kn_hi: f32,
) -> f32 {
    compressor_gain_with(
        f_env,
        f_threshold,
        f_knee,
        f_rs,
        f_kn_lo,
        f_kn_hi,
        &ExactDbConverter,
    )
}

/// Gain callback function pointer signature matching `gain_fn_t` in `dynamics.h`.
pub type GainFn = fn(f32, f32, f32, f32, f32, f32) -> f32;

/// Compressor parameter configuration matching the module's 7 float options.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CompressorConfig {
    pub rms_peak: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub makeup_gain_db: f32,
}

impl Default for CompressorConfig {
    fn default() -> Self {
        Self {
            rms_peak: DEFAULT_RMS_PEAK,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            knee_db: DEFAULT_KNEE_DB,
            makeup_gain_db: DEFAULT_MAKEUP_GAIN_DB,
        }
    }
}

fn clamp_finite(val: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if val.is_nan() {
        fallback
    } else {
        val.clamp(min, max)
    }
}

fn extract_float(vars: &HashMap<String, VlcValue>, name: &str, default: f32) -> VlcResult<f32> {
    match vars.get(name) {
        None => Ok(default),
        Some(VlcValue::Float(v)) => Ok(*v),
        Some(VlcValue::Int(v)) => Ok(*v as f32),
        Some(_) => Err(VlcError::BadVar),
    }
}

impl CompressorConfig {
    /// Returns a copy of this configuration with every parameter clamped to its
    /// declared VLC option range.
    pub fn clamped(self) -> Self {
        Self {
            rms_peak: clamp_finite(self.rms_peak, MIN_RMS_PEAK, MAX_RMS_PEAK, DEFAULT_RMS_PEAK),
            attack_ms: clamp_finite(
                self.attack_ms,
                MIN_ATTACK_MS,
                MAX_ATTACK_MS,
                DEFAULT_ATTACK_MS,
            ),
            release_ms: clamp_finite(
                self.release_ms,
                MIN_RELEASE_MS,
                MAX_RELEASE_MS,
                DEFAULT_RELEASE_MS,
            ),
            threshold_db: clamp_finite(
                self.threshold_db,
                MIN_THRESHOLD_DB,
                MAX_THRESHOLD_DB,
                DEFAULT_THRESHOLD_DB,
            ),
            ratio: clamp_finite(self.ratio, MIN_RATIO, MAX_RATIO, DEFAULT_RATIO),
            knee_db: clamp_finite(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB, DEFAULT_KNEE_DB),
            makeup_gain_db: clamp_finite(
                self.makeup_gain_db,
                MIN_MAKEUP_GAIN_DB,
                MAX_MAKEUP_GAIN_DB,
                DEFAULT_MAKEUP_GAIN_DB,
            ),
        }
    }

    /// Reads compressor options from a VLC variable map, falling back to module
    /// defaults for unset variables and clamping values into their valid ranges.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let raw = Self {
            rms_peak: extract_float(vars, COMPRESSOR_VARNAMES.rms_peak, DEFAULT_RMS_PEAK)?,
            attack_ms: extract_float(vars, COMPRESSOR_VARNAMES.attack, DEFAULT_ATTACK_MS)?,
            release_ms: extract_float(vars, COMPRESSOR_VARNAMES.release, DEFAULT_RELEASE_MS)?,
            threshold_db: extract_float(vars, COMPRESSOR_VARNAMES.threshold, DEFAULT_THRESHOLD_DB)?,
            ratio: extract_float(vars, COMPRESSOR_VARNAMES.ratio, DEFAULT_RATIO)?,
            knee_db: extract_float(vars, COMPRESSOR_VARNAMES.knee, DEFAULT_KNEE_DB)?,
            makeup_gain_db: extract_float(
                vars,
                COMPRESSOR_VARNAMES.makeup_gain,
                DEFAULT_MAKEUP_GAIN_DB,
            )?,
        };
        Ok(raw.clamped())
    }

    /// Serializes this configuration into VLC variable bindings keyed by [`COMPRESSOR_VARNAMES`].
    pub fn to_vars(&self) -> HashMap<String, VlcValue> {
        let mut map = HashMap::with_capacity(7);
        map.insert(
            COMPRESSOR_VARNAMES.rms_peak.to_string(),
            VlcValue::Float(self.rms_peak),
        );
        map.insert(
            COMPRESSOR_VARNAMES.attack.to_string(),
            VlcValue::Float(self.attack_ms),
        );
        map.insert(
            COMPRESSOR_VARNAMES.release.to_string(),
            VlcValue::Float(self.release_ms),
        );
        map.insert(
            COMPRESSOR_VARNAMES.threshold.to_string(),
            VlcValue::Float(self.threshold_db),
        );
        map.insert(
            COMPRESSOR_VARNAMES.ratio.to_string(),
            VlcValue::Float(self.ratio),
        );
        map.insert(
            COMPRESSOR_VARNAMES.knee.to_string(),
            VlcValue::Float(self.knee_db),
        );
        map.insert(
            COMPRESSOR_VARNAMES.makeup_gain.to_string(),
            VlcValue::Float(self.makeup_gain_db),
        );
        map
    }
}

/// Instantiated compressor binding returned by [`open_compressor`], mirroring
/// the arguments and derived gain-curve state passed from `Open()` to `vlc_dynamics_OpenCommon()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CompressorModule {
    pub varnames: &'static VlcDynamicsVarnames,
    pub threshold_min: f32,
    pub config: CompressorConfig,
    pub gain_fn: GainFn,
    pub rs: f32,
    pub kn_lo: f32,
    pub kn_hi: f32,
}

impl CompressorModule {
    /// Recomputes derived knee and slope parameters (`f_rs`, `f_knee_min`, `f_knee_max`).
    pub fn recompute_derived_with<C: DynamicsDbConverter>(&mut self, converter: &C) {
        self.rs = (self.config.ratio - 1.0) / self.config.ratio;
        self.kn_lo = converter.db_to_lin(self.config.threshold_db - self.config.knee_db);
        self.kn_hi = converter.db_to_lin(self.config.threshold_db + self.config.knee_db);
    }

    /// Evaluates the compressor gain curve for envelope `env` using [`ExactDbConverter`].
    #[inline]
    pub fn compute_gain(&self, env: f32) -> f32 {
        (self.gain_fn)(
            env,
            self.config.threshold_db,
            self.config.knee_db,
            self.rs,
            self.kn_lo,
            self.kn_hi,
        )
    }

    /// Evaluates the compressor gain curve for envelope `env` using a custom [`DynamicsDbConverter`].
    #[inline]
    pub fn compute_gain_with<C: DynamicsDbConverter>(&self, env: f32, converter: &C) -> f32 {
        compressor_gain_with(
            env,
            self.config.threshold_db,
            self.config.knee_db,
            self.rs,
            self.kn_lo,
            self.kn_hi,
            converter,
        )
    }

    /// Applies a live variable update by VLC variable name (clamping to option bounds).
    pub fn update_var(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        let raw = match value {
            VlcValue::Float(v) => *v,
            VlcValue::Int(v) => *v as f32,
            _ => return Err(VlcError::BadVar),
        };

        if name == self.varnames.rms_peak {
            self.config.rms_peak =
                clamp_finite(raw, MIN_RMS_PEAK, MAX_RMS_PEAK, DEFAULT_RMS_PEAK);
        } else if name == self.varnames.attack {
            self.config.attack_ms =
                clamp_finite(raw, MIN_ATTACK_MS, MAX_ATTACK_MS, DEFAULT_ATTACK_MS);
        } else if name == self.varnames.release {
            self.config.release_ms =
                clamp_finite(raw, MIN_RELEASE_MS, MAX_RELEASE_MS, DEFAULT_RELEASE_MS);
        } else if name == self.varnames.threshold {
            self.config.threshold_db = clamp_finite(
                raw,
                self.threshold_min,
                MAX_THRESHOLD_DB,
                DEFAULT_THRESHOLD_DB,
            );
        } else if name == self.varnames.ratio {
            self.config.ratio = clamp_finite(raw, MIN_RATIO, MAX_RATIO, DEFAULT_RATIO);
        } else if name == self.varnames.knee {
            self.config.knee_db = clamp_finite(raw, MIN_KNEE_DB, MAX_KNEE_DB, DEFAULT_KNEE_DB);
        } else if name == self.varnames.makeup_gain {
            self.config.makeup_gain_db = clamp_finite(
                raw,
                MIN_MAKEUP_GAIN_DB,
                MAX_MAKEUP_GAIN_DB,
                DEFAULT_MAKEUP_GAIN_DB,
            );
        } else {
            return Err(VlcError::NoVar);
        }

        self.recompute_derived_with(&ExactDbConverter);
        Ok(())
    }
}

/// Port of `Open(vlc_object_t *p_this)` from `modules/audio_filter/compressor.c`.
///
/// Binds `&COMPRESSOR_VARNAMES`, `compressor_gain`, and `COMPRESSOR_THRESHOLD_MIN` (`-30.0`).
pub fn open_compressor(vars: &HashMap<String, VlcValue>) -> VlcResult<CompressorModule> {
    let config = CompressorConfig::from_vars(vars)?;
    let mut module = CompressorModule {
        varnames: &COMPRESSOR_VARNAMES,
        threshold_min: COMPRESSOR_THRESHOLD_MIN,
        config,
        gain_fn: compressor_gain,
        rs: 0.0,
        kn_lo: 0.0,
        kn_hi: 0.0,
    };
    module.recompute_derived_with(&ExactDbConverter);
    Ok(module)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_metadata_and_varnames() {
        assert_eq!(MODULE_SHORTNAME, "Compressor");
        assert_eq!(MODULE_DESCRIPTION, "Dynamic range compressor");
        assert_eq!(MODULE_CAPABILITY, "audio filter");
        assert_eq!(MODULE_PRIORITY, 0);
        assert_eq!(MODULE_SHORTCUT, "compressor");
        assert_eq!(COMPRESSOR_THRESHOLD_MIN, -30.0);

        assert_eq!(COMPRESSOR_VARNAMES.rms_peak, "compressor-rms-peak");
        assert_eq!(COMPRESSOR_VARNAMES.attack, "compressor-attack");
        assert_eq!(COMPRESSOR_VARNAMES.release, "compressor-release");
        assert_eq!(COMPRESSOR_VARNAMES.threshold, "compressor-threshold");
        assert_eq!(COMPRESSOR_VARNAMES.ratio, "compressor-ratio");
        assert_eq!(COMPRESSOR_VARNAMES.knee, "compressor-knee");
        assert_eq!(COMPRESSOR_VARNAMES.makeup_gain, "compressor-makeup-gain");

        assert_eq!(COMPRESSOR_PARAMS.len(), 7);
        for spec in COMPRESSOR_PARAMS {
            assert!(spec.min <= spec.default && spec.default <= spec.max);
        }
    }

    #[test]
    fn test_compressor_gain_curve_regions_and_continuity() {
        let conv = ExactDbConverter;
        let threshold = -11.0_f32;
        let knee = 5.0_f32;
        let ratio = 4.0_f32;
        let rs = (ratio - 1.0) / ratio; // 0.75
        let kn_lo = conv.db_to_lin(threshold - knee); // -16 dB
        let kn_hi = conv.db_to_lin(threshold + knee); // -6 dB

        // Below or at lower knee boundary -> unity gain (1.0).
        assert_eq!(compressor_gain(0.0, threshold, knee, rs, kn_lo, kn_hi), 1.0);
        assert_eq!(
            compressor_gain(kn_lo * 0.5, threshold, knee, rs, kn_lo, kn_hi),
            1.0
        );
        assert_eq!(
            compressor_gain(kn_lo, threshold, knee, rs, kn_lo, kn_hi),
            1.0
        );

        // Soft knee midpoint (env = threshold = -11 dB -> x = 1.0 -> -knee * rs * 0.25 dB).
        let env_mid = conv.db_to_lin(threshold);
        let gain_mid = compressor_gain(env_mid, threshold, knee, rs, kn_lo, kn_hi);
        let expected_mid = conv.db_to_lin(-knee * rs * 0.25);
        assert!((gain_mid - expected_mid).abs() < 1e-5);

        // Continuity right below and at upper knee boundary (-6 dB).
        let gain_just_below = compressor_gain(kn_hi * 0.9999, threshold, knee, rs, kn_lo, kn_hi);
        let gain_at_hi = compressor_gain(kn_hi, threshold, knee, rs, kn_lo, kn_hi);
        let expected_hi = conv.db_to_lin(-knee * rs);
        assert!((gain_at_hi - expected_hi).abs() < 1e-5);
        assert!((gain_just_below - gain_at_hi).abs() < 1e-4);

        // Above knee: env = -3 dB (8 dB over -11 dB threshold) -> -8 * 0.75 = -6 dB gain.
        let env_above = conv.db_to_lin(-3.0);
        let gain_above = compressor_gain(env_above, threshold, knee, rs, kn_lo, kn_hi);
        let expected_above = conv.db_to_lin(-6.0);
        assert!((gain_above - expected_above).abs() < 1e-5);
    }

    #[test]
    fn test_compressor_gain_custom_converter() {
        struct ScaledConverter;
        impl DynamicsDbConverter for ScaledConverter {
            fn lin_to_db(&self, lin: f32) -> f32 {
                20.0 * lin.max(1e-9).log10()
            }
            fn db_to_lin(&self, db: f32) -> f32 {
                10.0_f32.powf(db / 20.0)
            }
        }

        let conv = ScaledConverter;
        let module = open_compressor(&HashMap::new()).unwrap();
        let env = conv.db_to_lin(-1.0); // above kn_hi (-6 dB)
        let g = module.compute_gain_with(env, &conv);
        // (-11 - (-1)) * 0.75 = -7.5 dB
        let expected = conv.db_to_lin(-7.5);
        assert!((g - expected).abs() < 1e-5);
    }

    #[test]
    fn test_open_compressor_defaults_clamping_and_bad_var() {
        let defaults = open_compressor(&HashMap::new()).unwrap();
        assert_eq!(defaults.config, CompressorConfig::default());
        assert_eq!(defaults.threshold_min, -30.0);
        assert!((defaults.rs - 0.75).abs() < 1e-6);

        let mut vars = HashMap::new();
        vars.insert(
            COMPRESSOR_VARNAMES.threshold.to_string(),
            VlcValue::Float(-99.0),
        );
        vars.insert(
            COMPRESSOR_VARNAMES.ratio.to_string(),
            VlcValue::Int(100),
        );
        vars.insert(
            COMPRESSOR_VARNAMES.attack.to_string(),
            VlcValue::Float(0.1),
        );
        let clamped = open_compressor(&vars).unwrap();
        assert_eq!(clamped.config.threshold_db, -30.0);
        assert_eq!(clamped.config.ratio, 20.0);
        assert_eq!(clamped.config.attack_ms, 1.5);

        vars.insert(
            COMPRESSOR_VARNAMES.knee.to_string(),
            VlcValue::String("invalid".to_string()),
        );
        assert_eq!(open_compressor(&vars), Err(VlcError::BadVar));
    }

    #[test]
    fn test_open_compressor_runtime_update_var() {
        let mut module = open_compressor(&HashMap::new()).unwrap();
        module
            .update_var(COMPRESSOR_VARNAMES.ratio, &VlcValue::Float(2.0))
            .unwrap();
        assert_eq!(module.config.ratio, 2.0);
        assert!((module.rs - 0.5).abs() < 1e-6);

        module
            .update_var(COMPRESSOR_VARNAMES.threshold, &VlcValue::Float(-20.0))
            .unwrap();
        assert_eq!(module.config.threshold_db, -20.0);
        assert!((module.kn_lo - ExactDbConverter.db_to_lin(-25.0)).abs() < 1e-5);
        assert!((module.kn_hi - ExactDbConverter.db_to_lin(-15.0)).abs() < 1e-5);

        assert_eq!(
            module.update_var("nonexistent-var", &VlcValue::Float(1.0)),
            Err(VlcError::NoVar)
        );
        assert_eq!(
            module.update_var(COMPRESSOR_VARNAMES.makeup_gain, &VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        );
    }
}
