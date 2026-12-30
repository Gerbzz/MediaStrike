//! Pure-Rust port of `videolan/vlc` `modules/audio_output/volume.h`.
//!
//! Helper for software audio amplification (cubic volume-to-gain mapping,
//! mute handling, gain persistence, and initial/start volume reporting).
//!
//! Upstream provenance:
//! - File: `modules/audio_output/volume.h`
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Default linear software gain (`1.0`).
pub const SW_GAIN_DEFAULT: f32 = 1.0;

/// Minimum allowed linear software gain (`0.0`).
pub const SW_GAIN_MIN: f32 = 0.0;

/// Maximum allowed linear software gain (`8.0`).
pub const SW_GAIN_MAX: f32 = 8.0;

/// Suffix appended to `MODULE_STRING` for the software gain config option.
pub const SW_GAIN_OPTION_SUFFIX: &str = "-gain";

/// Configuration variable name for volume persistence (`"volume-save"`).
pub const VAR_VOLUME_SAVE: &str = "volume-save";

/// Configuration variable name for initial mute state (`"mute"`).
pub const VAR_MUTE: &str = "mute";

/// Short UI label for the software gain option (`add_sw_gain`).
pub const SW_GAIN_TEXT: &str = "Software gain";

/// Long UI description for the software gain option (`add_sw_gain`).
pub const SW_GAIN_LONGTEXT: &str = "This linear gain will be applied in software.";

/// Metadata produced by the upstream `add_sw_gain()` module option macro.
#[derive(Debug, Clone, PartialEq)]
pub struct SwGainOption {
    /// Option name (`"<module>-gain"`).
    pub name: String,
    /// Default gain value (`1.0`).
    pub default_value: f32,
    /// Minimum range value (`0.0`).
    pub min_value: f32,
    /// Maximum range value (`8.0`).
    pub max_value: f32,
    /// Short description (`"Software gain"`).
    pub text: &'static str,
    /// Long description (`"This linear gain will be applied in software."`).
    pub longtext: &'static str,
}

/// Builds the module option name `<module_name>-gain`.
pub fn sw_gain_option_name(module_name: &str) -> String {
    format!("{module_name}{SW_GAIN_OPTION_SUFFIX}")
}

/// Pure-Rust equivalent of the `add_sw_gain()` module configuration macro.
pub fn add_sw_gain(module_name: &str) -> SwGainOption {
    SwGainOption {
        name: sw_gain_option_name(module_name),
        default_value: SW_GAIN_DEFAULT,
        min_value: SW_GAIN_MIN,
        max_value: SW_GAIN_MAX,
        text: SW_GAIN_TEXT,
        longtext: SW_GAIN_LONGTEXT,
    }
}

/// Converts a software volume scalar to a linear amplification gain factor.
///
/// Upstream uses a cubic mapping (`volume * volume * volume`) as a tradeoff
/// between low and high volume ranges.
#[inline]
pub fn soft_volume_to_gain(volume: f32) -> f32 {
    volume * volume * volume
}

/// Converts a linear amplification gain factor back to software volume (`cbrtf(gain)`).
#[inline]
pub fn soft_gain_to_volume(gain: f32) -> f32 {
    gain.cbrt()
}

/// State fields expected on `aout_sys_t` by `volume.h`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftVolumeState {
    /// Cached linear software gain (`sys->soft_gain`).
    pub soft_gain: f32,
    /// Cached software mute flag (`sys->soft_mute`).
    pub soft_mute: bool,
    /// Indicates whether `aout_SoftVolumeInit` bound `volume_set` / `mute_set`.
    pub callbacks_bound: bool,
}

impl Default for SoftVolumeState {
    fn default() -> Self {
        Self {
            soft_gain: SW_GAIN_DEFAULT,
            soft_mute: false,
            callbacks_bound: false,
        }
    }
}

impl SoftVolumeState {
    /// Creates a new `SoftVolumeState` with default gain (`1.0`) and unmuted state.
    pub const fn new() -> Self {
        Self {
            soft_gain: SW_GAIN_DEFAULT,
            soft_mute: false,
            callbacks_bound: false,
        }
    }

    /// Returns the effective gain currently required (`0.0` when muted, otherwise `soft_gain`).
    #[inline]
    pub const fn effective_gain(&self) -> f32 {
        if self.soft_mute { 0.0 } else { self.soft_gain }
    }
}

/// Host interface abstracting `audio_output_t` callbacks, variable inheritance,
/// and config persistence used by `volume.h`.
pub trait SoftVolumeHost {
    /// Requests the audio output plugin to apply a linear `gain` (`aout_GainRequest`).
    fn gain_request(&mut self, gain: f32) -> VlcResult<()>;

    /// Reports the current logical volume to the VLC core (`aout_VolumeReport`).
    fn volume_report(&mut self, volume: f32);

    /// Reports the current mute state to the VLC core (`aout_MuteReport`).
    fn mute_report(&mut self, mute: bool);

    /// Reads an inherited boolean variable (`var_InheritBool`).
    fn inherit_bool(&self, name: &str) -> bool;

    /// Reads an inherited float variable (`var_InheritFloat`).
    fn inherit_float(&self, name: &str) -> f32;

    /// Persists a float configuration value (`config_PutFloat`).
    fn config_put_float(&mut self, name: &str, value: f32);
}

/// Sets the software volume using cubic gain mapping (`aout_SoftVolumeSet`).
///
/// If not currently muted, requests the new gain from the host first; if that
/// fails, returns the error without updating `sys->soft_gain`, persisting config,
/// or reporting volume.
pub fn aout_soft_volume_set<H: SoftVolumeHost>(
    host: &mut H,
    sys: &mut SoftVolumeState,
    module_name: &str,
    volume: f32,
) -> VlcResult<()> {
    let gain = soft_volume_to_gain(volume);

    if !sys.soft_mute {
        host.gain_request(gain)?;
    }

    sys.soft_gain = gain;
    if host.inherit_bool(VAR_VOLUME_SAVE) {
        let opt_name = sw_gain_option_name(module_name);
        host.config_put_float(&opt_name, gain);
    }

    host.volume_report(volume);
    Ok(())
}

/// Sets the software mute state (`aout_SoftMuteSet`).
///
/// Requests either `0.0` (when muting) or `sys->soft_gain` (when unmuting).
/// If `gain_request` fails, `sys->soft_mute` is left unchanged and no mute
/// report is emitted.
pub fn aout_soft_mute_set<H: SoftVolumeHost>(
    host: &mut H,
    sys: &mut SoftVolumeState,
    mute: bool,
) -> VlcResult<()> {
    let target_gain = if mute { 0.0 } else { sys.soft_gain };
    host.gain_request(target_gain)?;

    sys.soft_mute = mute;
    host.mute_report(mute);
    Ok(())
}

/// Initializes software volume state from inherited config (`aout_SoftVolumeInit`).
///
/// Reads `<module_name>-gain` and `"mute"`, binds the software volume/mute
/// callbacks, and emits initial mute and volume (`cbrtf(gain)`) reports.
pub fn aout_soft_volume_init<H: SoftVolumeHost>(
    host: &mut H,
    sys: &mut SoftVolumeState,
    module_name: &str,
) {
    let opt_name = sw_gain_option_name(module_name);
    let gain = host.inherit_float(&opt_name);
    let mute = host.inherit_bool(VAR_MUTE);

    sys.callbacks_bound = true;
    sys.soft_gain = gain;
    sys.soft_mute = mute;

    host.mute_report(mute);
    host.volume_report(soft_gain_to_volume(gain));
}

/// Applies the initial software gain when playback starts (`aout_SoftVolumeStart`).
///
/// If applying the gain fails, falls back by reporting unmuted (`false`) and
/// unity volume (`1.0`).
pub fn aout_soft_volume_start<H: SoftVolumeHost>(
    host: &mut H,
    sys: &SoftVolumeState,
) {
    if host.gain_request(sys.effective_gain()).is_err() {
        host.mute_report(false);
        host.volume_report(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockAoutHost {
        bool_vars: HashMap<String, bool>,
        float_vars: HashMap<String, f32>,
        saved_floats: HashMap<String, f32>,
        gain_requests: Vec<f32>,
        volume_reports: Vec<f32>,
        mute_reports: Vec<bool>,
        fail_gain_request: bool,
    }

    impl SoftVolumeHost for MockAoutHost {
        fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
            self.gain_requests.push(gain);
            if self.fail_gain_request {
                Err(VlcError::Generic("gain request failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn volume_report(&mut self, volume: f32) {
            self.volume_reports.push(volume);
        }

        fn mute_report(&mut self, mute: bool) {
            self.mute_reports.push(mute);
        }

        fn inherit_bool(&self, name: &str) -> bool {
            self.bool_vars.get(name).copied().unwrap_or(false)
        }

        fn inherit_float(&self, name: &str) -> f32 {
            self.float_vars.get(name).copied().unwrap_or(SW_GAIN_DEFAULT)
        }

        fn config_put_float(&mut self, name: &str, value: f32) {
            self.saved_floats.insert(name.to_string(), value);
        }
    }

    #[test]
    fn test_add_sw_gain_metadata() {
        let opt = add_sw_gain("dummy");
        assert_eq!(opt.name, "dummy-gain");
        assert_eq!(opt.default_value, 1.0);
        assert_eq!(opt.min_value, 0.0);
        assert_eq!(opt.max_value, 8.0);
        assert_eq!(opt.text, "Software gain");
        assert_eq!(opt.longtext, "This linear gain will be applied in software.");
    }

    #[test]
    fn test_init_and_cubic_volume_set_with_save() {
        let mut host = MockAoutHost::default();
        host.float_vars.insert("wasapi-gain".to_string(), 0.125);
        host.bool_vars.insert("mute".to_string(), false);
        host.bool_vars.insert("volume-save".to_string(), true);

        let mut sys = SoftVolumeState::new();
        aout_soft_volume_init(&mut host, &mut sys, "wasapi");

        assert!(sys.callbacks_bound);
        assert!((sys.soft_gain - 0.125).abs() < 1e-6);
        assert!(!sys.soft_mute);
        assert_eq!(host.mute_reports, vec![false]);
        assert!((host.volume_reports[0] - 0.5).abs() < 1e-6);

        aout_soft_volume_set(&mut host, &mut sys, "wasapi", 1.5).unwrap();
        let expected_gain = 1.5_f32 * 1.5 * 1.5;
        assert!((sys.soft_gain - expected_gain).abs() < 1e-6);
        assert_eq!(host.gain_requests, vec![expected_gain]);
        assert!((host.saved_floats["wasapi-gain"] - expected_gain).abs() < 1e-6);
        assert_eq!(host.volume_reports.last().copied(), Some(1.5));
    }

    #[test]
    fn test_mute_skips_gain_request_on_volume_set_and_restores_on_unmute() {
        let mut host = MockAoutHost::default();
        let mut sys = SoftVolumeState::new();
        aout_soft_volume_init(&mut host, &mut sys, "alsa");

        aout_soft_mute_set(&mut host, &mut sys, true).unwrap();
        assert!(sys.soft_mute);
        assert_eq!(host.gain_requests, vec![0.0]);
        assert_eq!(host.mute_reports, vec![false, true]);

        // Updating volume while muted updates soft_gain without calling gain_request.
        aout_soft_volume_set(&mut host, &mut sys, "alsa", 0.5).unwrap();
        assert!((sys.soft_gain - 0.125).abs() < 1e-6);
        assert_eq!(host.gain_requests, vec![0.0]);
        assert_eq!(host.volume_reports.last().copied(), Some(0.5));

        // Unmuting requests the stored soft_gain.
        aout_soft_mute_set(&mut host, &mut sys, false).unwrap();
        assert!(!sys.soft_mute);
        assert_eq!(host.gain_requests, vec![0.0, 0.125]);
        assert_eq!(host.mute_reports, vec![false, true, false]);
    }

    #[test]
    fn test_start_and_error_fallback() {
        let mut host = MockAoutHost::default();
        let mut sys = SoftVolumeState {
            soft_gain: 0.5,
            soft_mute: false,
            callbacks_bound: true,
        };

        // Failure on volume_set does not mutate soft_gain or report volume.
        host.fail_gain_request = true;
        assert!(aout_soft_volume_set(&mut host, &mut sys, "pulse", 2.0).is_err());
        assert_eq!(sys.soft_gain, 0.5);
        assert!(host.volume_reports.is_empty());

        // Failure on mute_set does not mutate soft_mute or report mute.
        assert!(aout_soft_mute_set(&mut host, &mut sys, true).is_err());
        assert!(!sys.soft_mute);
        assert!(host.mute_reports.is_empty());

        // Failure on start reports unmuted and unity volume (1.0).
        sys.soft_mute = true;
        aout_soft_volume_start(&mut host, &sys);
        assert_eq!(host.gain_requests.last().copied(), Some(0.0));
        assert_eq!(host.mute_reports, vec![false]);
        assert_eq!(host.volume_reports, vec![1.0]);

        // Success on start emits no extra fallback reports.
        host.fail_gain_request = false;
        host.mute_reports.clear();
        host.volume_reports.clear();
        sys.soft_mute = false;
        aout_soft_volume_start(&mut host, &sys);
        assert_eq!(host.gain_requests.last().copied(), Some(0.5));
        assert!(host.mute_reports.is_empty());
        assert!(host.volume_reports.is_empty());
    }
}
