//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/volume.cpp`
//! (and its paired header `modules/gui/skins2/vars/volume.hpp`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, Erwan Tulou
//! - Licensed under the GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   within the broader VideoLAN/VLC project (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).

use std::fmt;

use crate::prelude::*;

/// Nominal default audio output volume (`AOUT_VOLUME_DEFAULT` from `include/vlc_aout.h`).
pub const AOUT_VOLUME_DEFAULT: f32 = 256.0;

/// Maximum audio output volume (`AOUT_VOLUME_MAX` from `include/vlc_aout.h`).
pub const AOUT_VOLUME_MAX: f32 = 512.0;

/// Default `"volume-step"` configuration value (`AOUT_VOLUME_STEP` from `src/libvlc-module.c`).
pub const AOUT_VOLUME_STEP: f32 = 12.8;

/// Variable type identifier for `VarPercent` (`VarPercent::m_type`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default step for `VarPercent` in `[0.0, 1.0]` (`VarPercent::VarPercent`).
pub const VAR_PERCENT_DEFAULT_STEP: f32 = 0.05;

/// Observer callback invoked when a percentage variable changes value.
pub type PercentObserver = Box<dyn FnMut(f32) + Send>;

/// Player audio-output callback invoked when `Volume::set(_, true)` updates VLC.
pub type PlayerVolumeCallback = Box<dyn FnMut(f32) + Send>;

/// Percentage variable in `[0.0, 1.0]` (`VarPercent` from `skins2/utils/var_percent.*`).
pub struct VarPercent {
    value: f32,
    step: f32,
    notify_count: u64,
    observers: Vec<PercentObserver>,
}

impl fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarPercent")
            .field("value", &self.value)
            .field("step", &self.step)
            .field("notify_count", &self.notify_count)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Creates a new `VarPercent` initialized to `0.0` with default step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: VAR_PERCENT_DEFAULT_STEP,
            notify_count: 0,
            observers: Vec::new(),
        }
    }

    /// Returns the variable type string (`"percent"`).
    pub fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Clamps `percentage` to `[0.0, 1.0]` and notifies observers if the value changed.
    pub fn set(&mut self, percentage: f32) {
        let clamped = if percentage.is_nan() || percentage < 0.0 {
            0.0
        } else if percentage > 1.0 {
            1.0
        } else {
            percentage
        };

        if self.value != clamped {
            self.value = clamped;
            self.notify_count += 1;
            for observer in &mut self.observers {
                observer(clamped);
            }
        }
    }

    /// Returns the normalized percentage in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step in `[0.0, 1.0]`.
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step in `[0.0, 1.0]`.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the percentage by `num * step`.
    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }

    /// Returns the number of observer notifications emitted due to value changes.
    pub fn notify_count(&self) -> u64 {
        self.notify_count
    }

    /// Registers an observer callback invoked whenever `value` changes.
    pub fn add_observer(&mut self, observer: PercentObserver) {
        self.observers.push(observer);
    }
}

/// Variable for VLC skins2 audio volume (`Volume` in `modules/gui/skins2/vars/volume.cpp`).
///
/// Maps between the normalized `[0.0, 1.0]` skin slider percentage range and
/// VLC's audio-output linear volume range `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]`
/// (`[0.0, 2.0]`, i.e., `0%` to `200%`).
pub struct Volume {
    base: VarPercent,
    /// Preferred volume step in `[0.0, 1.0]` (`m_step`).
    step: f32,
    /// Most recent volume pushed to VLC when `update_vlc == true`.
    last_vlc_volume: Option<f32>,
    /// Optional sink mirroring `vlc_player_aout_SetVolume(player, getVolume())`.
    player_callback: Option<PlayerVolumeCallback>,
}

impl fmt::Debug for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Volume")
            .field("base", &self.base)
            .field("step", &self.step)
            .field("last_vlc_volume", &self.last_vlc_volume)
            .field("has_player_callback", &self.player_callback.is_some())
            .finish()
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self::new(AOUT_VOLUME_STEP)
    }
}

impl Volume {
    /// Constructs a new `Volume` using the given `"volume-step"` setting
    /// (typically [`AOUT_VOLUME_STEP`], `12.8`).
    ///
    /// Computes `step = volume_step / AOUT_VOLUME_MAX` and initializes the
    /// volume to `0.0` without updating VLC, matching `Volume::Volume(...)`.
    pub fn new(volume_step: f32) -> Self {
        let mut vol = Self {
            base: VarPercent::new(),
            step: volume_step / AOUT_VOLUME_MAX,
            last_vlc_volume: None,
            player_callback: None,
        };
        vol.set_volume(0.0, false);
        vol
    }

    /// Attaches a callback mirroring `vlc_player_aout_SetVolume(player, volume)`.
    pub fn set_player_callback(&mut self, callback: PlayerVolumeCallback) {
        self.player_callback = Some(callback);
    }

    /// Registers a `VarPercent` change observer.
    pub fn add_observer(&mut self, observer: PercentObserver) {
        self.base.add_observer(observer);
    }

    /// Returns the variable type string (`"percent"`).
    pub fn get_type(&self) -> &'static str {
        self.base.get_type()
    }

    /// Sets the normalized percentage in `[0.0, 1.0]` and optionally pushes the
    /// resulting volume to the VLC player (`Volume::set(float, bool)`).
    pub fn set(&mut self, percentage: f32, update_vlc: bool) {
        self.base.set(percentage);
        if update_vlc {
            let vlc_vol = self.get_volume();
            self.last_vlc_volume = Some(vlc_vol);
            if let Some(cb) = &mut self.player_callback {
                cb(vlc_vol);
            }
        }
    }

    /// Convenience overload matching `Volume::set(float)` (`update_vlc = true`).
    pub fn set_and_update(&mut self, percentage: f32) {
        self.set(percentage, true);
    }

    /// Returns the normalized slider percentage in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.base.get()
    }

    /// Sets the volume from VLC's `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]`
    /// range into `[0.0, 1.0]` (`Volume::setVolume(float, bool)`).
    pub fn set_volume(&mut self, volume: f32, update_vlc: bool) {
        // Translate from [0., AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT] into [0., 1.]
        let percentage = if volume > 0.0 {
            volume * AOUT_VOLUME_DEFAULT / AOUT_VOLUME_MAX
        } else {
            0.0
        };
        self.set(percentage, update_vlc);
    }

    /// Translates the stored `[0.0, 1.0]` percentage into VLC's
    /// `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]` range (`Volume::getVolume()`).
    pub fn get_volume(&self) -> f32 {
        self.base.get() * AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT
    }

    /// Returns the preferred volume step in `[0.0, 1.0]` (`Volume::getStep()`).
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Steps the normalized percentage by `num * self.step`.
    pub fn increment(&mut self, num: i32, update_vlc: bool) {
        let next = self.base.get() + (num as f32) * self.step;
        self.set(next, update_vlc);
    }

    /// Formats the current volume as a rounded percentage string in `"0"..="200"`
    /// (`Volume::getAsStringPercent()`).
    pub fn get_as_string_percent(&self) -> String {
        let value = (f64::from(self.get_volume()) * 100.0).round() as i64;
        format!("{value}")
    }

    /// Returns the current VLC volume wrapped as a [`VlcValue::Float`].
    pub fn as_vlc_value(&self) -> VlcValue {
        VlcValue::Float(self.get_volume())
    }

    /// Returns the most recent volume forwarded to VLC via `update_vlc = true`.
    pub fn last_vlc_volume(&self) -> Option<f32> {
        self.last_vlc_volume
    }

    /// Returns the number of observer notifications emitted by the underlying `VarPercent`.
    pub fn notify_count(&self) -> u64 {
        self.base.notify_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn initial_state_and_step_calculation() {
        let vol = Volume::default();
        assert_eq!(vol.get_type(), "percent");
        assert_eq!(vol.get(), 0.0);
        assert_eq!(vol.get_volume(), 0.0);
        assert_eq!(vol.get_as_string_percent(), "0");
        assert_eq!(vol.last_vlc_volume(), None);
        assert!((vol.get_step() - (12.8 / 512.0)).abs() < 1e-6);
    }

    #[test]
    fn volume_and_percentage_conversions_and_clamping() {
        let mut vol = Volume::default();

        // Nominal volume (1.0 = 100%) maps to 0.5 slider percentage.
        vol.set_volume(1.0, false);
        assert!((vol.get() - 0.5).abs() < 1e-6);
        assert!((vol.get_volume() - 1.0).abs() < 1e-6);
        assert_eq!(vol.get_as_string_percent(), "100");
        assert_eq!(vol.as_vlc_value(), VlcValue::Float(1.0));
        assert_eq!(vol.last_vlc_volume(), None);

        // Max volume (2.0 = 200%) maps to 1.0; values above 2.0 clamp to 1.0 (200%).
        vol.set_volume(3.5, true);
        assert_eq!(vol.get(), 1.0);
        assert_eq!(vol.get_volume(), 2.0);
        assert_eq!(vol.get_as_string_percent(), "200");
        assert_eq!(vol.last_vlc_volume(), Some(2.0));

        // Negative and NaN inputs clamp safely to 0.0.
        vol.set_volume(-0.25, false);
        assert_eq!(vol.get(), 0.0);
        assert_eq!(vol.get_as_string_percent(), "0");

        vol.set(f32::NAN, false);
        assert_eq!(vol.get(), 0.0);
    }

    #[test]
    fn observer_and_player_callback_dispatch() {
        let mut vol = Volume::new(25.6);
        let observed = Arc::new(Mutex::new(Vec::new()));
        let observed_ref = Arc::clone(&observed);
        vol.add_observer(Box::new(move |pct| {
            observed_ref.lock().unwrap().push(pct);
        }));

        let pushed = Arc::new(Mutex::new(Vec::new()));
        let pushed_ref = Arc::clone(&pushed);
        vol.set_player_callback(Box::new(move |v| {
            pushed_ref.lock().unwrap().push(v);
        }));

        // Step up twice without updating VLC, then set same value with update_vlc = true.
        vol.increment(2, false);
        assert!((vol.get() - 0.1).abs() < 1e-6);
        assert_eq!(vol.notify_count(), 1);
        assert!(pushed.lock().unwrap().is_empty());

        // Setting the exact same percentage does not re-notify observers, but update_vlc = true pushes.
        vol.set_and_update(vol.get());
        assert_eq!(vol.notify_count(), 1);
        assert_eq!(observed.lock().unwrap().len(), 1);
        let pushed_vals = pushed.lock().unwrap();
        assert_eq!(pushed_vals.len(), 1);
        assert!((pushed_vals[0] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn string_percent_rounding_matches_lround() {
        let mut vol = Volume::default();
        // 0.0625 (exact 1/16 in f32) * 2.0 * 100 = 12.5 -> rounds half away from zero to 13
        vol.set(0.0625, false);
        assert_eq!(vol.get_as_string_percent(), "13");

        // 0.3125 (exact 5/16 in f32) * 2.0 * 100 = 62.5 -> rounds half away from zero to 63
        vol.set(0.3125, false);
        assert_eq!(vol.get_as_string_percent(), "63");

        // 0.75 * 2.0 * 100 = 150
        vol.set(0.75, false);
        assert_eq!(vol.get_as_string_percent(), "150");
    }
}
