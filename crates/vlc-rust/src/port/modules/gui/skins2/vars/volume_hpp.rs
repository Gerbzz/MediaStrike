//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/volume.hpp`
//! (including companion behavior from `modules/gui/skins2/vars/volume.cpp`
//! and `modules/gui/skins2/utils/var_percent.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/vars/volume.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream skins2 is GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Variable type identifier for `VarPercent` / `Volume`.
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default step increment for base percentage variables (`0.05f` in `VarPercent`).
pub const DEFAULT_PERCENT_STEP: f32 = 0.05;

/// Nominal VLC audio output volume scale factor (`AOUT_VOLUME_DEFAULT` in `vlc_aout.h`).
pub const AOUT_VOLUME_DEFAULT: f32 = 256.0;

/// Maximum VLC audio output volume scale factor (`AOUT_VOLUME_MAX` in `vlc_aout.h`).
pub const AOUT_VOLUME_MAX: f32 = 512.0;

/// Default VLC `"volume-step"` configuration value (`AOUT_VOLUME_STEP` in `src/libvlc-module.c`).
pub const AOUT_VOLUME_STEP: f32 = 12.8;

/// Default normalized volume step in `[0.0, 1.0]` (`AOUT_VOLUME_STEP / AOUT_VOLUME_MAX`).
pub const DEFAULT_VOLUME_STEP: f32 = AOUT_VOLUME_STEP / AOUT_VOLUME_MAX;

/// Clamps a normalized percentage value to `[0.0, 1.0]`, treating `NaN` as `0.0`.
#[inline]
pub fn clamp_percent(percentage: f32) -> f32 {
    if percentage.is_nan() {
        0.0
    } else {
        percentage.clamp(0.0, 1.0)
    }
}

/// Converts a VLC linear volume (`[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]`,
/// i.e. `[0.0, 2.0]`) into a normalized percentage in `[0.0, 1.0]`.
#[inline]
pub fn volume_to_percentage(volume: f32) -> f32 {
    if volume > 0.0 {
        clamp_percent(volume * AOUT_VOLUME_DEFAULT / AOUT_VOLUME_MAX)
    } else {
        0.0
    }
}

/// Converts a normalized percentage in `[0.0, 1.0]` into a VLC linear volume
/// in `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]` (`[0.0, 2.0]`).
#[inline]
pub fn percentage_to_volume(percentage: f32) -> f32 {
    clamp_percent(percentage) * AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT
}

/// Formats a VLC linear volume as an integer percentage string (`"0"`..`"200"`),
/// matching `Volume::getAsStringPercent`.
pub fn format_volume_percent(volume: f32) -> String {
    let clamped = if volume.is_nan() || volume <= 0.0 {
        0.0_f64
    } else {
        (volume as f64).min((AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT) as f64)
    };
    let value = (clamped * 100.0).round() as i32;
    value.to_string()
}

/// Base percentage variable state mirroring `VarPercent` in
/// `modules/gui/skins2/utils/var_percent.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercentState {
    value: f32,
    step: f32,
}

impl Default for VarPercentState {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercentState {
    /// Constructs a new `VarPercentState` initialized to `0.0` with step `0.05`.
    pub const fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_PERCENT_STEP,
        }
    }

    /// Returns the variable type name (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the normalized percentage value, clamped to `[0.0, 1.0]`.
    ///
    /// Returns `true` if the stored value changed.
    pub fn set(&mut self, percentage: f32) -> bool {
        let clamped = clamp_percent(percentage);
        if self.value != clamped {
            self.value = clamped;
            true
        } else {
            false
        }
    }

    /// Returns the current normalized percentage value in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step increment.
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step increment.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the percentage by `num * step`.
    pub fn increment(&mut self, num: i32) -> bool {
        let next = self.value + (num as f32) * self.step;
        self.set(next)
    }
}

/// Audio output volume sink corresponding to `vlc_player_aout_SetVolume`.
pub trait VolumeBackend {
    /// Applies the linear VLC volume (`0.0` = mute, `1.0` = nominal, `2.0` = max)
    /// to the underlying player audio output.
    fn set_player_volume(&mut self, volume: f32) -> VlcResult<()>;

    /// Returns the most recently applied player volume, if known.
    fn player_volume(&self) -> Option<f32>;
}

/// Lightweight in-memory backend tracking player volume updates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VolumeBackendState {
    pub last_volume: Option<f32>,
    pub update_count: usize,
}

impl VolumeBackendState {
    /// Creates an empty `VolumeBackendState`.
    pub const fn new() -> Self {
        Self {
            last_volume: None,
            update_count: 0,
        }
    }
}

impl VolumeBackend for VolumeBackendState {
    fn set_player_volume(&mut self, volume: f32) -> VlcResult<()> {
        if volume.is_nan() || volume < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid volume value: {volume}"
            )));
        }
        self.last_volume = Some(volume);
        self.update_count += 1;
        Ok(())
    }

    fn player_volume(&self) -> Option<f32> {
        self.last_volume
    }
}

impl<T: VolumeBackend> VolumeBackend for Option<T> {
    fn set_player_volume(&mut self, volume: f32) -> VlcResult<()> {
        match self.as_mut() {
            Some(inner) => inner.set_player_volume(volume),
            None => Ok(()),
        }
    }

    fn player_volume(&self) -> Option<f32> {
        self.as_ref().and_then(VolumeBackend::player_volume)
    }
}

/// Variable for VLC volume (`class Volume : public VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct Volume<B = VolumeBackendState> {
    percent: VarPercentState,
    /// Preferred volume step on `[0.0, 1.0]` (`m_step`).
    step: f32,
    backend: B,
}

impl<B: Default + VolumeBackend> Default for Volume<B> {
    fn default() -> Self {
        Self::new(B::default())
    }
}

impl<B: VolumeBackend> Volume<B> {
    /// Constructs a `Volume` variable with the default VLC `"volume-step"`
    /// (`AOUT_VOLUME_STEP / AOUT_VOLUME_MAX = 0.025`) and initial volume `0.0`.
    pub fn new(backend: B) -> Self {
        Self::with_volume_step_config(backend, AOUT_VOLUME_STEP)
    }

    /// Constructs a `Volume` variable computing `m_step = volume_step_config / AOUT_VOLUME_MAX`
    /// and initializing the volume to `0.0` without updating VLC.
    pub fn with_volume_step_config(backend: B, volume_step_config: f32) -> Self {
        let step = if volume_step_config.is_finite() && volume_step_config >= 0.0 {
            (volume_step_config / AOUT_VOLUME_MAX).clamp(0.0, 1.0)
        } else {
            DEFAULT_VOLUME_STEP
        };
        let mut vol = Self {
            percent: VarPercentState::new(),
            step,
            backend,
        };
        vol.set_volume(0.0, false);
        vol
    }

    /// Returns a shared reference to the underlying backend.
    pub const fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns the variable type identifier (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        self.percent.get_type()
    }

    /// Returns the current normalized volume percentage in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.percent.get()
    }

    /// Sets the normalized volume percentage (`[0.0, 1.0]`) and optionally
    /// propagates the converted linear volume to the VLC audio output backend.
    pub fn set(&mut self, percentage: f32, update_vlc: bool) {
        let _ = self.try_set(percentage, update_vlc);
    }

    /// Fallible variant of [`Self::set`] returning any backend error.
    pub fn try_set(&mut self, percentage: f32, update_vlc: bool) -> VlcResult<()> {
        self.percent.set(percentage);
        if update_vlc {
            self.backend.set_player_volume(self.get_volume())?;
        }
        Ok(())
    }

    /// Sets the normalized volume percentage (`[0.0, 1.0]`) and updates VLC
    /// (`Volume::set(float percentage)` overload in C++).
    pub fn set_and_update(&mut self, percentage: f32) {
        self.set(percentage, true);
    }

    /// Returns the linear VLC volume in `[0.0, AOUT_VOLUME_MAX / AOUT_VOLUME_DEFAULT]`
    /// (`[0.0, 2.0]`).
    pub fn get_volume(&self) -> f32 {
        percentage_to_volume(self.percent.get())
    }

    /// Sets the linear VLC volume (`[0.0, 2.0]`), translating into `[0.0, 1.0]`
    /// and optionally updating the VLC audio output backend.
    pub fn set_volume(&mut self, volume: f32, update_vlc: bool) {
        let percentage = volume_to_percentage(volume);
        self.set(percentage, update_vlc);
    }

    /// Returns the preferred volume step on `[0.0, 1.0]` (`Volume::getStep`).
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Increments or decrements the volume by `num * get_step()` and updates VLC.
    pub fn increment(&mut self, num: i32) {
        let next = self.percent.get() + (num as f32) * self.step;
        self.set(next, true);
    }

    /// Formats the current volume as an integer percentage string (`"0"`..`"200"`),
    /// matching `Volume::getAsStringPercent`.
    pub fn get_as_string_percent(&self) -> String {
        format_volume_percent(self.get_volume())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_initialization_and_step() {
        let vol = Volume::new(VolumeBackendState::new());
        assert_eq!(vol.get_type(), "percent");
        assert!((vol.get() - 0.0).abs() < f32::EPSILON);
        assert!((vol.get_volume() - 0.0).abs() < f32::EPSILON);
        assert!((vol.get_step() - DEFAULT_VOLUME_STEP).abs() < 1e-6);
        assert_eq!(vol.get_as_string_percent(), "0");
        assert_eq!(vol.backend().update_count, 0);
        assert_eq!(vol.backend().player_volume(), None);
    }

    #[test]
    fn test_percentage_and_volume_conversions_with_clamping() {
        let mut vol = Volume::new(VolumeBackendState::new());

        // Nominal VLC volume (1.0) maps to 50% of [0.0, 1.0] (since max is 200%).
        vol.set_volume(1.0, false);
        assert!((vol.get() - 0.5).abs() < 1e-6);
        assert!((vol.get_volume() - 1.0).abs() < 1e-6);
        assert_eq!(vol.get_as_string_percent(), "100");

        // Max VLC volume (2.0) maps to 100% of [0.0, 1.0] => "200".
        vol.set_volume(2.5, false);
        assert!((vol.get() - 1.0).abs() < 1e-6);
        assert!((vol.get_volume() - 2.0).abs() < 1e-6);
        assert_eq!(vol.get_as_string_percent(), "200");

        // Negative or NaN values clamp safely to 0.0.
        vol.set_volume(-0.5, false);
        assert!((vol.get() - 0.0).abs() < f32::EPSILON);
        vol.set(f32::NAN, false);
        assert!((vol.get() - 0.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_vlc_backend_update_flag() {
        let mut vol = Volume::new(VolumeBackendState::new());

        vol.set(0.25, false);
        assert_eq!(vol.backend().update_count, 0);
        assert_eq!(vol.backend().player_volume(), None);

        vol.set(0.5, true);
        assert_eq!(vol.backend().update_count, 1);
        assert_eq!(vol.backend().player_volume(), Some(1.0));

        vol.set_and_update(0.75);
        assert_eq!(vol.backend().update_count, 2);
        assert_eq!(vol.backend().player_volume(), Some(1.5));
        assert_eq!(vol.get_as_string_percent(), "150");
    }

    #[test]
    fn test_increment_steps_and_clamps() {
        let mut vol = Volume::new(VolumeBackendState::new());

        vol.increment(4);
        assert!((vol.get() - 0.1).abs() < 1e-6);
        assert!((vol.get_volume() - 0.2).abs() < 1e-6);
        assert_eq!(vol.get_as_string_percent(), "20");
        assert_eq!(vol.backend().update_count, 1);

        vol.increment(-10);
        assert!((vol.get() - 0.0).abs() < f32::EPSILON);
        assert_eq!(vol.backend().player_volume(), Some(0.0));
        assert_eq!(vol.backend().update_count, 2);
    }
}
