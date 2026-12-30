//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/equalizer.cpp`
//! (and its interface in `modules/gui/skins2/vars/equalizer.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/vars/equalizer.cpp`
//! - Copyright (C) 2003 the VideoLAN team (Author: Cyril Deguet)
//! - License: GPL-2.0-or-later (compatible with MediaStrike `vlc-rust` LGPL-2.1-or-later provenance)

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::prelude::*;

/// Number of equalizer frequency bands (`EqualizerBands::kNbBands`).
pub const K_NB_BANDS: usize = 10;

/// Minimum equalizer gain in dB.
pub const EQUALIZER_MIN_DB: f32 = -20.0;

/// Maximum equalizer gain in dB.
pub const EQUALIZER_MAX_DB: f32 = 20.0;

/// Total equalizer gain span in dB (`EQUALIZER_MAX_DB - EQUALIZER_MIN_DB`).
pub const EQUALIZER_DB_SPAN: f32 = 40.0;

/// Default normalized band percentage (`0.5` -> `0.0` dB).
pub const DEFAULT_BAND_PERCENT: f32 = 0.5;

/// Default normalized preamp percentage (`0.8` -> `12.0` dB).
pub const DEFAULT_PREAMP_PERCENT: f32 = 0.8;

/// Default step size for [`VarPercent`] (`0.05`).
pub const DEFAULT_PERCENT_STEP: f32 = 0.05;

/// VLC configuration and audio-output variable name for equalizer bands.
pub const EQUALIZER_BANDS_VAR: &str = "equalizer-bands";

/// VLC configuration and audio-output variable name for equalizer preamp.
pub const EQUALIZER_PREAMP_VAR: &str = "equalizer-preamp";

/// Converts a dB gain in `[-20.0, 20.0]` to a normalized `[0.0, 1.0]` percentage.
#[inline]
pub fn db_to_percent(db: f32) -> f32 {
    clamp_percent((db - EQUALIZER_MIN_DB) / EQUALIZER_DB_SPAN)
}

/// Converts a normalized `[0.0, 1.0]` percentage to a dB gain in `[-20.0, 20.0]`.
#[inline]
pub fn percent_to_db(percentage: f32) -> f32 {
    EQUALIZER_DB_SPAN * percentage + EQUALIZER_MIN_DB
}

#[inline]
fn clamp_percent(percentage: f32) -> f32 {
    if percentage.is_nan() {
        0.0
    } else {
        percentage.clamp(0.0, 1.0)
    }
}

/// Percentage skin variable (`VarPercent` from `utils/var_percent.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
    step: f32,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Creates a new `VarPercent` initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            value: 0.0,
            step: DEFAULT_PERCENT_STEP,
        }
    }

    /// Returns the variable type name (`"percent"`).
    pub fn var_type(&self) -> &'static str {
        "percent"
    }

    /// Returns the current normalized percentage in `[0.0, 1.0]`.
    #[inline]
    pub fn get(&self) -> f32 {
        self.value
    }

    /// Clamps `percentage` into `[0.0, 1.0]` and updates the stored value.
    ///
    /// Returns `true` if the stored value changed (matching `VarPercent::set`
    /// observer notification semantics). Non-finite `NaN` inputs are ignored.
    pub fn set(&mut self, percentage: f32) -> bool {
        if percentage.is_nan() {
            return false;
        }
        let clamped = percentage.clamp(0.0, 1.0);
        if self.value != clamped {
            self.value = clamped;
            true
        } else {
            false
        }
    }

    /// Returns the preferred step size.
    #[inline]
    pub fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step size.
    #[inline]
    pub fn set_step(&mut self, step: f32) {
        self.step = step;
    }

    /// Increments or decrements the percentage by `num * step`.
    pub fn increment(&mut self, num: i32) -> bool {
        self.set(self.value + (num as f32) * self.step)
    }
}

/// Abstraction over VLC's configuration store and active `audio_output_t`
/// player reference (`config_Put*`, `vlc_player_aout_Hold`, `var_Set*`,
/// `aout_Release`).
pub trait EqualizerBackend {
    /// Writes a string value to persistent VLC configuration (`config_PutPsz`).
    fn config_put_psz(&mut self, name: &str, value: &str);

    /// Writes a float value to persistent VLC configuration (`config_PutFloat`).
    fn config_put_float(&mut self, name: &str, value: f32);

    /// Acquires a reference to the player's audio output (`vlc_player_aout_Hold`).
    /// Returns `true` if an audio output is active and held.
    fn hold_aout(&mut self) -> bool;

    /// Sets a string variable on the held audio output (`var_SetString`).
    fn var_set_string(&mut self, name: &str, value: &str);

    /// Sets a float variable on the held audio output (`var_SetFloat`).
    fn var_set_float(&mut self, name: &str, value: f32);

    /// Releases the previously held audio output (`aout_Release`).
    fn release_aout(&mut self);
}

/// In-memory [`EqualizerBackend`] recording VLC configuration and audio-output
/// variable updates.
#[derive(Debug, Clone, Default)]
pub struct MemoryEqualizerBackend {
    pub config: HashMap<String, VlcValue>,
    pub aout_vars: HashMap<String, VlcValue>,
    pub has_aout: bool,
    pub aout_hold_count: usize,
    pub aout_release_count: usize,
}

impl MemoryEqualizerBackend {
    /// Creates a new in-memory backend, optionally simulating an active `aout`.
    pub fn new(has_aout: bool) -> Self {
        Self {
            config: HashMap::new(),
            aout_vars: HashMap::new(),
            has_aout,
            aout_hold_count: 0,
            aout_release_count: 0,
        }
    }

    /// Reads a stored configuration value.
    pub fn config_get(&self, name: &str) -> Option<&VlcValue> {
        self.config.get(name)
    }

    /// Reads a stored audio-output variable value.
    pub fn aout_get(&self, name: &str) -> Option<&VlcValue> {
        self.aout_vars.get(name)
    }

    /// Returns `true` when every `hold_aout` call was matched by `release_aout`.
    pub fn is_aout_balanced(&self) -> bool {
        self.aout_hold_count == self.aout_release_count
    }
}

impl EqualizerBackend for MemoryEqualizerBackend {
    fn config_put_psz(&mut self, name: &str, value: &str) {
        self.config
            .insert(name.to_owned(), VlcValue::String(value.to_owned()));
    }

    fn config_put_float(&mut self, name: &str, value: f32) {
        self.config.insert(name.to_owned(), VlcValue::Float(value));
    }

    fn hold_aout(&mut self) -> bool {
        if self.has_aout {
            self.aout_hold_count += 1;
            true
        } else {
            false
        }
    }

    fn var_set_string(&mut self, name: &str, value: &str) {
        self.aout_vars
            .insert(name.to_owned(), VlcValue::String(value.to_owned()));
    }

    fn var_set_float(&mut self, name: &str, value: f32) {
        self.aout_vars
            .insert(name.to_owned(), VlcValue::Float(value));
    }

    fn release_aout(&mut self) {
        self.aout_release_count += 1;
    }
}

/// Parses up to [`K_NB_BANDS`] whitespace-separated dB values from `bands`,
/// matching `std::stringstream` extraction semantics in `EqualizerBands::set`.
pub fn parse_equalizer_bands(bands: &str) -> [f32; K_NB_BANDS] {
    let mut result = [0.0f32; K_NB_BANDS];
    let mut tokens = bands.split_whitespace();
    let mut val = 0.0f32;
    let mut stream_failed = false;

    for slot in &mut result {
        if !stream_failed {
            match tokens.next() {
                Some(tok) => match tok.parse::<f32>() {
                    Ok(parsed) if parsed.is_finite() => {
                        val = parsed;
                    }
                    _ => {
                        val = 0.0;
                        stream_failed = true;
                    }
                },
                None => {
                    stream_failed = true;
                }
            }
        }
        *slot = val;
    }

    result
}

/// Formats 10 normalized band percentages into a space-separated dB string
/// with one decimal place (`std::fixed << std::setprecision(1)`).
pub fn format_equalizer_bands(bands: &[VarPercent; K_NB_BANDS]) -> String {
    let mut out = String::new();
    for (i, band) in bands.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut val = percent_to_db(band.get());
        if val == 0.0 {
            val = 0.0;
        }
        let _ = write!(out, "{val:.1}");
    }
    out
}

/// Graphical 10-band equalizer variable controller (`EqualizerBands`).
///
/// Maintains 10 [`VarPercent`] bands initialized to `0.5` (`0.0` dB), updates
/// bands from configuration strings without re-entering VLC updates, and
/// pushes formatted band strings to VLC configuration and the active `aout`
/// whenever individual bands change.
#[derive(Debug, Clone)]
pub struct EqualizerBands<B: EqualizerBackend = MemoryEqualizerBackend> {
    bands: [VarPercent; K_NB_BANDS],
    is_updating: bool,
    backend: B,
}

impl Default for EqualizerBands<MemoryEqualizerBackend> {
    fn default() -> Self {
        Self::new(MemoryEqualizerBackend::new(true))
    }
}

impl<B: EqualizerBackend> EqualizerBands<B> {
    /// Creates a new `EqualizerBands` with all 10 bands initialized to `0.5` (`0.0` dB).
    pub fn new(backend: B) -> Self {
        let mut bands: [VarPercent; K_NB_BANDS] = std::array::from_fn(|_| VarPercent::new());
        for band in &mut bands {
            band.set(DEFAULT_BAND_PERCENT);
        }
        Self {
            bands,
            is_updating: false,
            backend,
        }
    }

    /// Sets the equalizer bands from a configuration string such as
    /// `"1 5.2 -3.6 0 0 2.5 0 0 0 0"`.
    ///
    /// Suppresses VLC config/aout write-back while applying the parsed values.
    pub fn set(&mut self, bands: &str) {
        let parsed = parse_equalizer_bands(bands);
        self.is_updating = true;
        for (band, val) in self.bands.iter_mut().zip(parsed) {
            band.set((val + 20.0) / EQUALIZER_DB_SPAN);
        }
        self.is_updating = false;
    }

    /// Returns a reference to the [`VarPercent`] variable for `band` (`0..10`).
    pub fn get_band(&self, band: usize) -> VlcResult<&VarPercent> {
        self.bands.get(band).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "equalizer band index {band} out of range (0..{K_NB_BANDS})"
            ))
        })
    }

    /// Sets a single band (`0..10`) to `percentage` (`[0.0, 1.0]`) and triggers
    /// [`Self::on_update`] if the value changed.
    pub fn set_band(&mut self, band: usize, percentage: f32) -> VlcResult<bool> {
        let slot = self.bands.get_mut(band).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "equalizer band index {band} out of range (0..{K_NB_BANDS})"
            ))
        })?;
        let changed = slot.set(percentage);
        if changed {
            self.on_update();
        }
        Ok(changed)
    }

    /// Increments or decrements a single band (`0..10`) by `num * step` and
    /// triggers [`Self::on_update`] if the value changed.
    pub fn increment_band(&mut self, band: usize, num: i32) -> VlcResult<bool> {
        let slot = self.bands.get_mut(band).ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "equalizer band index {band} out of range (0..{K_NB_BANDS})"
            ))
        })?;
        let changed = slot.increment(num);
        if changed {
            self.on_update();
        }
        Ok(changed)
    }

    /// Returns the dB gain of `band` (`0..10`).
    pub fn band_db(&self, band: usize) -> VlcResult<f32> {
        self.get_band(band).map(|b| percent_to_db(b.get()))
    }

    /// Formats all 10 bands into a VLC `"equalizer-bands"` configuration string.
    pub fn format_bands(&self) -> String {
        format_equalizer_bands(&self.bands)
    }

    /// Observer callback invoked when a band variable changes (`onUpdate`).
    pub fn on_update(&mut self) {
        let has_aout = self.backend.hold_aout();

        // Make sure we are not called from set()
        if !self.is_updating {
            let bands = self.format_bands();
            self.backend.config_put_psz(EQUALIZER_BANDS_VAR, &bands);
            if has_aout {
                self.backend.var_set_string(EQUALIZER_BANDS_VAR, &bands);
            }
        }

        if has_aout {
            self.backend.release_aout();
        }
    }

    /// Returns whether a bulk [`Self::set`] update is currently in progress.
    pub fn is_updating(&self) -> bool {
        self.is_updating
    }

    /// Returns a shared reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
}

/// Variable for equalizer preamp (`EqualizerPreamp`).
///
/// Wraps a [`VarPercent`] initialized to `0.8` (`12.0` dB) and optionally
/// propagates updates to VLC configuration and the active audio output.
#[derive(Debug, Clone)]
pub struct EqualizerPreamp<B: EqualizerBackend = MemoryEqualizerBackend> {
    var: VarPercent,
    backend: B,
}

impl Default for EqualizerPreamp<MemoryEqualizerBackend> {
    fn default() -> Self {
        Self::new(MemoryEqualizerBackend::new(true))
    }
}

impl<B: EqualizerBackend> EqualizerPreamp<B> {
    /// Creates a new `EqualizerPreamp` initialized to `0.8` (`12.0` dB)
    /// without pushing an initial update to VLC.
    pub fn new(backend: B) -> Self {
        let mut var = VarPercent::new();
        var.set(DEFAULT_PREAMP_PERCENT);
        Self { var, backend }
    }

    /// Sets the preamp percentage and optionally updates VLC config and `aout`
    /// (`EqualizerPreamp::set(float percentage, bool updateVLC)`).
    pub fn set_with_update(&mut self, percentage: f32, update_vlc: bool) {
        let has_aout = self.backend.hold_aout();

        self.var.set(percentage);

        // Avoid infinite loop
        if update_vlc {
            let val = percent_to_db(percentage);
            self.backend.config_put_float(EQUALIZER_PREAMP_VAR, val);
            if has_aout {
                self.backend.var_set_float(EQUALIZER_PREAMP_VAR, val);
            }
        }

        if has_aout {
            self.backend.release_aout();
        }
    }

    /// Sets the preamp percentage and updates VLC (`update_vlc = true`).
    pub fn set(&mut self, percentage: f32) {
        self.set_with_update(percentage, true);
    }

    /// Returns the normalized preamp percentage in `[0.0, 1.0]`.
    #[inline]
    pub fn get(&self) -> f32 {
        self.var.get()
    }

    /// Returns the current preamp gain in dB (`[-20.0, 20.0]`).
    #[inline]
    pub fn db(&self) -> f32 {
        percent_to_db(self.var.get())
    }

    /// Returns the preferred step size.
    #[inline]
    pub fn get_step(&self) -> f32 {
        self.var.get_step()
    }

    /// Sets the preferred step size.
    #[inline]
    pub fn set_step(&mut self, step: f32) {
        self.var.set_step(step);
    }

    /// Increments or decrements the preamp by `num * step` and updates VLC.
    pub fn increment(&mut self, num: i32) {
        let next = self.var.get() + (num as f32) * self.var.get_step();
        self.set(next);
    }

    /// Returns a reference to the underlying [`VarPercent`].
    pub fn as_var(&self) -> &VarPercent {
        &self.var
    }

    /// Returns a shared reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_initialization_and_db_conversions() {
        let eq = EqualizerBands::default();
        assert_eq!(
            eq.format_bands(),
            "0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0"
        );
        for i in 0..K_NB_BANDS {
            let b = eq.get_band(i).unwrap();
            assert!((b.get() - 0.5).abs() < 1e-6);
            assert!((eq.band_db(i).unwrap() - 0.0).abs() < 1e-6);
        }
        assert_eq!(
            eq.get_band(K_NB_BANDS),
            Err(VlcError::InvalidArg(
                "equalizer band index 10 out of range (0..10)".to_owned()
            ))
        );
        assert!((db_to_percent(-20.0) - 0.0).abs() < 1e-6);
        assert!((db_to_percent(0.0) - 0.5).abs() < 1e-6);
        assert!((db_to_percent(20.0) - 1.0).abs() < 1e-6);
        assert!((db_to_percent(-50.0) - 0.0).abs() < 1e-6);
        assert!((db_to_percent(50.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn bands_set_string_suppresses_vlc_writeback_and_clamps() {
        let mut eq = EqualizerBands::default();
        eq.set("1 5.2 -3.6 0 0 2.5 0 0 -30 25");

        assert!(!eq.is_updating());
        assert!(eq.backend().config_get(EQUALIZER_BANDS_VAR).is_none());
        assert!(eq.backend().aout_get(EQUALIZER_BANDS_VAR).is_none());

        assert!((eq.band_db(0).unwrap() - 1.0).abs() < 1e-5);
        assert!((eq.band_db(1).unwrap() - 5.2).abs() < 1e-5);
        assert!((eq.band_db(2).unwrap() - (-3.6)).abs() < 1e-5);
        assert!((eq.band_db(5).unwrap() - 2.5).abs() < 1e-5);
        assert!((eq.band_db(8).unwrap() - (-20.0)).abs() < 1e-5);
        assert!((eq.band_db(9).unwrap() - 20.0).abs() < 1e-5);
        assert_eq!(
            eq.format_bands(),
            "1.0 5.2 -3.6 0.0 0.0 2.5 0.0 0.0 -20.0 20.0"
        );
    }

    #[test]
    fn bands_set_band_pushes_formatted_updates_and_balances_aout() {
        let mut eq = EqualizerBands::default();
        assert_eq!(eq.set_band(0, 0.75), Ok(true));
        assert_eq!(eq.set_band(2, 0.25), Ok(true));
        assert_eq!(eq.set_band(2, 0.25), Ok(false));

        let expected = "10.0 0.0 -10.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0".to_owned();
        assert_eq!(
            eq.backend().config_get(EQUALIZER_BANDS_VAR),
            Some(&VlcValue::String(expected.clone()))
        );
        assert_eq!(
            eq.backend().aout_get(EQUALIZER_BANDS_VAR),
            Some(&VlcValue::String(expected))
        );
        assert_eq!(eq.backend().aout_hold_count, 2);
        assert!(eq.backend().is_aout_balanced());
    }

    #[test]
    fn preamp_initial_state_and_update_vlc_control() {
        let mut preamp = EqualizerPreamp::default();
        assert!((preamp.get() - 0.8).abs() < 1e-6);
        assert!((preamp.db() - 12.0).abs() < 1e-5);
        assert!(preamp.backend().config_get(EQUALIZER_PREAMP_VAR).is_none());

        preamp.set_with_update(0.5, false);
        assert!((preamp.get() - 0.5).abs() < 1e-6);
        assert!(preamp.backend().config_get(EQUALIZER_PREAMP_VAR).is_none());
        assert!(preamp.backend().aout_get(EQUALIZER_PREAMP_VAR).is_none());
        assert_eq!(preamp.backend().aout_hold_count, 1);
        assert!(preamp.backend().is_aout_balanced());

        preamp.set(0.25);
        assert!((preamp.db() - (-10.0)).abs() < 1e-5);
        assert_eq!(
            preamp.backend().config_get(EQUALIZER_PREAMP_VAR),
            Some(&VlcValue::Float(-10.0))
        );
        assert_eq!(
            preamp.backend().aout_get(EQUALIZER_PREAMP_VAR),
            Some(&VlcValue::Float(-10.0))
        );
        assert_eq!(preamp.backend().aout_hold_count, 2);
        assert!(preamp.backend().is_aout_balanced());
    }

    #[test]
    fn parse_bands_edge_cases_and_no_aout_backend() {
        assert_eq!(
            parse_equalizer_bands("4.0 -2.0"),
            [4.0, -2.0, -2.0, -2.0, -2.0, -2.0, -2.0, -2.0, -2.0, -2.0]
        );
        assert_eq!(
            parse_equalizer_bands("5.0 invalid 10.0"),
            [5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );

        let mut eq = EqualizerBands::new(MemoryEqualizerBackend::new(false));
        assert_eq!(eq.increment_band(0, 2), Ok(true));
        assert_eq!(
            eq.backend().config_get(EQUALIZER_BANDS_VAR),
            Some(&VlcValue::String(
                "4.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0".to_owned()
            ))
        );
        assert!(eq.backend().aout_get(EQUALIZER_BANDS_VAR).is_none());
        assert_eq!(eq.backend().aout_hold_count, 0);
        assert!(eq.backend().is_aout_balanced());
    }
}
