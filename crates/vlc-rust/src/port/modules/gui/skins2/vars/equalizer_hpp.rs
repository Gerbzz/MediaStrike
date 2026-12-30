//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/vars/equalizer.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/vars/equalizer.hpp` (VideoLAN / VLC media player)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (repository crate provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the skins2 graphical equalizer variable models:
//! - [`VarPercent`] and [`VariablePtr`]: normalized `[0.0, 1.0]` observable percentage variables.
//! - [`EqualizerBands`]: 10-band equalizer variable container observing band updates and
//!   converting between whitespace-separated dB strings (`[-20.0, +20.0]` dB) and normalized
//!   percentage values.
//! - [`EqualizerPreamp`]: preamp [`VarPercent`] variable defaulting to `0.8` (`+12.0` dB) with
//!   optional VLC audio-output/config propagation control.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Number of equalizer frequency bands (`EqualizerBands::kNbBands`).
pub const EQUALIZER_NUM_BANDS: usize = 10;

/// Minimum equalizer band/preamp gain in decibels.
pub const EQUALIZER_MIN_DB: f32 = -20.0;

/// Maximum equalizer band/preamp gain in decibels.
pub const EQUALIZER_MAX_DB: f32 = 20.0;

/// Total equalizer gain span in decibels (`[-20.0, +20.0]`).
pub const EQUALIZER_DB_RANGE: f32 = 40.0;

/// Initial normalized percentage for each equalizer band (`0.0` dB).
pub const EQUALIZER_DEFAULT_BAND_PERCENT: f32 = 0.5;

/// Initial normalized percentage for the equalizer preamp (`+12.0` dB).
pub const EQUALIZER_DEFAULT_PREAMP_PERCENT: f32 = 0.8;

/// Type tag for `VarPercent` (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default step increment for `VarPercent` (`0.05f`).
pub const VAR_PERCENT_DEFAULT_STEP: f32 = 0.05;

/// VLC config / audio-output variable name for equalizer bands.
pub const EQUALIZER_BANDS_VAR: &str = "equalizer-bands";

/// VLC config / audio-output variable name for equalizer preamp.
pub const EQUALIZER_PREAMP_VAR: &str = "equalizer-preamp";

/// Clamp a percentage value into `[0.0, 1.0]`, mapping `NaN` to `0.0`.
#[inline]
pub fn clamp_percent(percentage: f32) -> f32 {
    if percentage.is_nan() {
        0.0
    } else {
        percentage.clamp(0.0, 1.0)
    }
}

/// Convert an equalizer gain in dB (`[-20.0, +20.0]`) to a normalized `[0.0, 1.0]` percentage.
#[inline]
pub fn equalizer_db_to_percent(db: f32) -> f32 {
    if db.is_nan() {
        EQUALIZER_DEFAULT_BAND_PERCENT
    } else {
        clamp_percent((db - EQUALIZER_MIN_DB) / EQUALIZER_DB_RANGE)
    }
}

/// Convert a normalized `[0.0, 1.0]` percentage to an equalizer gain in dB (`[-20.0, +20.0]`).
#[inline]
pub fn equalizer_percent_to_db(percentage: f32) -> f32 {
    EQUALIZER_DB_RANGE * clamp_percent(percentage) + EQUALIZER_MIN_DB
}

/// Observer interface mirroring skins2 `Observer<VarPercent>`.
pub trait VarPercentObserver: Send + Sync {
    /// Invoked whenever an observed [`VarPercent`] changes value.
    fn on_update(&self, subject: &VarPercent);
}

/// Shared handle to a [`VarPercent`] variable, mirroring skins2 `VariablePtr`.
pub type VariablePtr = Arc<VarPercent>;

#[derive(Debug)]
struct VarPercentState {
    value: f32,
    step: f32,
}

/// Normalized `[0.0, 1.0]` percentage variable (`VarPercent` in `var_percent.hpp`).
pub struct VarPercent {
    state: Mutex<VarPercentState>,
    observers: Mutex<Vec<Weak<dyn VarPercentObserver>>>,
}

impl fmt::Debug for VarPercent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (value, step) = match self.state.lock() {
            Ok(guard) => (guard.value, guard.step),
            Err(poisoned) => {
                let guard = poisoned.into_inner();
                (guard.value, guard.step)
            }
        };
        f.debug_struct("VarPercent")
            .field("type", &VAR_PERCENT_TYPE)
            .field("value", &value)
            .field("step", &step)
            .finish()
    }
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Create a new percentage variable initialized to `0.0` with step `0.05`.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(VarPercentState {
                value: 0.0,
                step: VAR_PERCENT_DEFAULT_STEP,
            }),
            observers: Mutex::new(Vec::new()),
        }
    }

    /// Return the variable type identifier (`"percent"`).
    pub fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Return the current normalized percentage in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        match self.state.lock() {
            Ok(guard) => guard.value,
            Err(poisoned) => poisoned.into_inner().value,
        }
    }

    /// Set the percentage value (clamped to `[0.0, 1.0]`) and notify observers on change.
    pub fn set(&self, percentage: f32) {
        let clamped = clamp_percent(percentage);
        let changed = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if guard.value != clamped {
                guard.value = clamped;
                true
            } else {
                false
            }
        };

        if changed {
            self.notify();
        }
    }

    /// Return the preferred scroll/step size.
    pub fn get_step(&self) -> f32 {
        match self.state.lock() {
            Ok(guard) => guard.step,
            Err(poisoned) => poisoned.into_inner().step,
        }
    }

    /// Set the preferred scroll/step size.
    pub fn set_step(&self, step: f32) {
        let mut guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.step = if step.is_nan() {
            VAR_PERCENT_DEFAULT_STEP
        } else {
            step
        };
    }

    /// Increment or decrement the variable by `num * step`.
    pub fn increment(&self, num: i32) {
        let (value, step) = {
            let guard = match self.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            (guard.value, guard.step)
        };
        self.set(value + (num as f32) * step);
    }

    /// Register a weak observer on this variable (duplicates by pointer identity are ignored).
    pub fn add_observer(&self, observer: &Arc<dyn VarPercentObserver>) {
        let mut guard = match self.observers.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.retain(|existing| existing.strong_count() > 0);
        let already_present = guard.iter().any(|existing| {
            existing
                .upgrade()
                .is_some_and(|arc| Arc::ptr_eq(observer, &arc))
        });
        if !already_present {
            guard.push(Arc::downgrade(observer));
        }
    }

    /// Unregister an observer from this variable.
    pub fn del_observer(&self, observer: &Arc<dyn VarPercentObserver>) {
        let mut guard = match self.observers.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.retain(|existing| match existing.upgrade() {
            Some(arc) => !Arc::ptr_eq(observer, &arc),
            None => false,
        });
    }

    /// Notify all live observers without holding internal locks.
    pub fn notify(&self) {
        let active: Vec<Arc<dyn VarPercentObserver>> = {
            let mut guard = match self.observers.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let mut live = Vec::with_capacity(guard.len());
            guard.retain(|weak| match weak.upgrade() {
                Some(arc) => {
                    live.push(arc);
                    true
                }
                None => false,
            });
            live
        };

        for observer in active {
            observer.on_update(self);
        }
    }

    /// Represent the variable as a `VlcValue::Float`.
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Float(self.get())
    }
}

/// Sink for propagating skins2 equalizer updates to VLC configuration and audio output.
pub trait EqualizerSink: Send + Sync {
    /// Called when `"equalizer-bands"` changes (formatted as 10 space-separated dB values).
    fn update_bands(&self, bands: &str);

    /// Called when `"equalizer-preamp"` changes (gain in dB within `[-20.0, +20.0]`).
    fn update_preamp(&self, preamp_db: f32);
}

/// Default in-memory [`EqualizerSink`] recording the latest bands and preamp updates.
#[derive(Debug, Default)]
pub struct MemoryEqualizerSink {
    bands: Mutex<Option<String>>,
    preamp_db: Mutex<Option<f32>>,
}

impl MemoryEqualizerSink {
    /// Create an empty in-memory equalizer sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the most recently emitted `"equalizer-bands"` configuration string.
    pub fn last_bands(&self) -> Option<String> {
        match self.bands.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Return the most recently emitted `"equalizer-preamp"` dB value.
    pub fn last_preamp_db(&self) -> Option<f32> {
        match self.preamp_db.lock() {
            Ok(guard) => *guard,
            Err(poisoned) => *poisoned.into_inner(),
        }
    }
}

impl EqualizerSink for MemoryEqualizerSink {
    fn update_bands(&self, bands: &str) {
        let mut guard = match self.bands.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = Some(bands.to_owned());
    }

    fn update_preamp(&self, preamp_db: f32) {
        let mut guard = match self.preamp_db.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = Some(preamp_db);
    }
}

struct UpdatingGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for UpdatingGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

struct EqualizerBandsObserver {
    bands: [VariablePtr; EQUALIZER_NUM_BANDS],
    is_updating: Arc<AtomicBool>,
    sink: Arc<dyn EqualizerSink>,
}

impl VarPercentObserver for EqualizerBandsObserver {
    fn on_update(&self, _subject: &VarPercent) {
        if self.is_updating.load(Ordering::SeqCst) {
            return;
        }
        let formatted = format_band_values(&self.bands);
        self.sink.update_bands(&formatted);
    }
}

fn format_band_values(bands: &[VariablePtr; EQUALIZER_NUM_BANDS]) -> String {
    let mut out = String::with_capacity(EQUALIZER_NUM_BANDS * 6);
    for (idx, band) in bands.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let db = equalizer_percent_to_db(band.get());
        // Match `std::setprecision(1) << std::fixed` in upstream `equalizer.cpp`
        // while avoiding "-0.0" artifacts.
        let normalized = if db.abs() < 0.05 { 0.0 } else { db };
        out.push_str(&format!("{normalized:.1}"));
    }
    out
}

/// Variable container for the 10-band graphical equalizer (`EqualizerBands` in `equalizer.hpp`).
pub struct EqualizerBands {
    bands: [VariablePtr; EQUALIZER_NUM_BANDS],
    is_updating: Arc<AtomicBool>,
    observer: Arc<dyn VarPercentObserver>,
    sink: Arc<dyn EqualizerSink>,
}

impl fmt::Debug for EqualizerBands {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EqualizerBands")
            .field("nb_bands", &Self::K_NB_BANDS)
            .field("is_updating", &self.is_updating.load(Ordering::SeqCst))
            .field("bands_db", &self.bands_db())
            .finish()
    }
}

impl Default for EqualizerBands {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for EqualizerBands {
    fn drop(&mut self) {
        for band in &self.bands {
            band.del_observer(&self.observer);
        }
    }
}

impl EqualizerBands {
    /// Number of equalizer bands (`EqualizerBands::kNbBands`).
    pub const K_NB_BANDS: usize = EQUALIZER_NUM_BANDS;

    /// Create a new 10-band equalizer with an internal [`MemoryEqualizerSink`].
    ///
    /// Each band variable is initialized to `0.5` (`0.0` dB) and observed for changes.
    pub fn new() -> Self {
        Self::with_sink(Arc::new(MemoryEqualizerSink::new()))
    }

    /// Create a new 10-band equalizer forwarding updates to `sink`.
    pub fn with_sink(sink: Arc<dyn EqualizerSink>) -> Self {
        let bands: [VariablePtr; EQUALIZER_NUM_BANDS] =
            std::array::from_fn(|_| Arc::new(VarPercent::new()));
        let is_updating = Arc::new(AtomicBool::new(false));

        for band in &bands {
            band.set(EQUALIZER_DEFAULT_BAND_PERCENT);
        }

        let observer_concrete = Arc::new(EqualizerBandsObserver {
            bands: bands.clone(),
            is_updating: Arc::clone(&is_updating),
            sink: Arc::clone(&sink),
        });
        let observer: Arc<dyn VarPercentObserver> = observer_concrete;

        for band in &bands {
            band.add_observer(&observer);
        }

        Self {
            bands,
            is_updating,
            observer,
            sink,
        }
    }

    /// Set the equalizer bands from a configuration string, e.g. `"1 5.2 -3.6 0 0 2.5 0 0 0 0"`.
    ///
    /// Mirrors `EqualizerBands::set(std::string bands)`: parses up to 10 whitespace-separated
    /// dB values (defaulting missing or unparseable trailing tokens to `0.0` dB / `0.5`), suppresses
    /// re-entrant VLC config propagation while updating, and applies each band in `[0.0, 1.0]`.
    pub fn set(&self, bands: &str) {
        self.is_updating.store(true, Ordering::SeqCst);
        let _guard = UpdatingGuard {
            flag: &self.is_updating,
        };

        let mut iter = bands.split_whitespace();
        let mut stopped = false;
        for band in &self.bands {
            let db = if stopped {
                0.0
            } else {
                match iter.next().and_then(|tok| tok.parse::<f32>().ok()) {
                    Some(val) if val.is_finite() => val,
                    _ => {
                        stopped = true;
                        0.0
                    }
                }
            };
            band.set(equalizer_db_to_percent(db));
        }
    }

    /// Strictly parse and apply 10 whitespace-separated finite dB values.
    pub fn try_set(&self, bands: &str) -> VlcResult<()> {
        let mut parsed = [0.0_f32; EQUALIZER_NUM_BANDS];
        let tokens: Vec<&str> = bands.split_whitespace().collect();
        if tokens.len() != EQUALIZER_NUM_BANDS {
            return Err(VlcError::InvalidArg(format!(
                "expected {EQUALIZER_NUM_BANDS} equalizer bands, got {}",
                tokens.len()
            )));
        }
        for (idx, tok) in tokens.iter().enumerate() {
            let val = tok.parse::<f32>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid float at band {idx}: {tok:?}"))
            })?;
            if !val.is_finite() {
                return Err(VlcError::InvalidArg(format!(
                    "non-finite value at band {idx}: {tok:?}"
                )));
            }
            parsed[idx] = val;
        }

        self.is_updating.store(true, Ordering::SeqCst);
        let _guard = UpdatingGuard {
            flag: &self.is_updating,
        };
        for (band, db) in self.bands.iter().zip(parsed) {
            band.set(equalizer_db_to_percent(db));
        }
        Ok(())
    }

    /// Return the variable for a specific band (`0..10`), or `None` if out of range.
    pub fn get_band(&self, band: usize) -> Option<VariablePtr> {
        self.bands.get(band).cloned()
    }

    /// Return a slice of all 10 band variables.
    pub fn bands(&self) -> &[VariablePtr; EQUALIZER_NUM_BANDS] {
        &self.bands
    }

    /// Return all 10 band values as normalized `[0.0, 1.0]` percentages.
    pub fn bands_percent(&self) -> [f32; EQUALIZER_NUM_BANDS] {
        std::array::from_fn(|i| self.bands[i].get())
    }

    /// Return all 10 band values in dB (`[-20.0, +20.0]`).
    pub fn bands_db(&self) -> [f32; EQUALIZER_NUM_BANDS] {
        std::array::from_fn(|i| equalizer_percent_to_db(self.bands[i].get()))
    }

    /// Format the current 10 bands as a space-separated dB string (1 decimal place).
    pub fn format_bands(&self) -> String {
        format_band_values(&self.bands)
    }

    /// Return `true` while [`Self::set`] or [`Self::try_set`] is actively applying a string.
    pub fn is_updating(&self) -> bool {
        self.is_updating.load(Ordering::SeqCst)
    }

    /// Return a reference to the configured [`EqualizerSink`].
    pub fn sink(&self) -> &Arc<dyn EqualizerSink> {
        &self.sink
    }

    /// Export the formatted equalizer-bands string as a `VlcValue::String`.
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::String(self.format_bands())
    }
}

/// Variable for equalizer preamp (`EqualizerPreamp` in `equalizer.hpp`).
pub struct EqualizerPreamp {
    var: VarPercent,
    sink: Arc<dyn EqualizerSink>,
}

impl fmt::Debug for EqualizerPreamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EqualizerPreamp")
            .field("percent", &self.var.get())
            .field("db", &self.db())
            .finish()
    }
}

impl Default for EqualizerPreamp {
    fn default() -> Self {
        Self::new()
    }
}

impl EqualizerPreamp {
    /// Create a new preamp variable initialized to `0.8` (`+12.0` dB).
    pub fn new() -> Self {
        Self::with_sink(Arc::new(MemoryEqualizerSink::new()))
    }

    /// Create a new preamp variable initialized to `0.8` (`+12.0` dB) with a custom sink.
    pub fn with_sink(sink: Arc<dyn EqualizerSink>) -> Self {
        let var = VarPercent::new();
        var.set(EQUALIZER_DEFAULT_PREAMP_PERCENT);
        Self { var, sink }
    }

    /// Set the preamp percentage and propagate the new dB value to VLC (`updateVLC = true`).
    pub fn set(&self, percentage: f32) {
        self.set_with_update(percentage, true);
    }

    /// Set the preamp percentage and conditionally propagate `"equalizer-preamp"` to VLC.
    ///
    /// Mirrors `EqualizerPreamp::set(float percentage, bool updateVLC)`.
    pub fn set_with_update(&self, percentage: f32, update_vlc: bool) {
        self.var.set(percentage);
        if update_vlc {
            let db = equalizer_percent_to_db(self.var.get());
            self.sink.update_preamp(db);
        }
    }

    /// Return the current preamp percentage in `[0.0, 1.0]`.
    pub fn get(&self) -> f32 {
        self.var.get()
    }

    /// Return the current preamp gain in dB (`[-20.0, +20.0]`).
    pub fn db(&self) -> f32 {
        equalizer_percent_to_db(self.var.get())
    }

    /// Set the preamp from a gain value in dB (`[-20.0, +20.0]`).
    pub fn set_db(&self, db: f32, update_vlc: bool) {
        self.set_with_update(equalizer_db_to_percent(db), update_vlc);
    }

    /// Return the underlying [`VarPercent`] variable.
    pub fn as_var_percent(&self) -> &VarPercent {
        &self.var
    }

    /// Return a reference to the configured [`EqualizerSink`].
    pub fn sink(&self) -> &Arc<dyn EqualizerSink> {
        &self.sink
    }

    /// Represent the current preamp dB value as a `VlcValue::Float`.
    pub fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Float(self.db())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bands_and_preamp_values() {
        let eq = EqualizerBands::new();
        assert_eq!(EqualizerBands::K_NB_BANDS, 10);
        assert!(!eq.is_updating());
        for i in 0..EqualizerBands::K_NB_BANDS {
            let band = eq.get_band(i).expect("band in range");
            assert!((band.get() - 0.5).abs() < 1e-6);
        }
        assert!(eq.get_band(10).is_none());
        assert_eq!(
            eq.format_bands(),
            "0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0 0.0"
        );

        let preamp = EqualizerPreamp::new();
        assert!((preamp.get() - 0.8).abs() < 1e-6);
        assert!((preamp.db() - 12.0).abs() < 1e-4);
    }

    #[test]
    fn set_parses_config_string_without_triggering_sink() {
        let sink = Arc::new(MemoryEqualizerSink::new());
        let eq = EqualizerBands::with_sink(sink.clone());

        eq.set("1 5.2 -3.6 0 0 2.5 0 0 0 0");
        assert!(!eq.is_updating());
        // Setting from config must not re-emit to VLC (`m_isUpdating` guard).
        assert_eq!(sink.last_bands(), None);

        let dbs = eq.bands_db();
        let expected = [1.0, 5.2, -3.6, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0, 0.0];
        for (actual, exp) in dbs.iter().zip(expected.iter()) {
            assert!((actual - exp).abs() < 1e-4, "expected {exp}, got {actual}");
        }
        assert_eq!(
            eq.format_bands(),
            "1.0 5.2 -3.6 0.0 0.0 2.5 0.0 0.0 0.0 0.0"
        );
    }

    #[test]
    fn band_change_notifies_observer_and_updates_sink() {
        let sink = Arc::new(MemoryEqualizerSink::new());
        let eq = EqualizerBands::with_sink(sink.clone());

        let band3 = eq.get_band(3).unwrap();
        band3.set(equalizer_db_to_percent(10.0));
        assert_eq!(
            sink.last_bands().as_deref(),
            Some("0.0 0.0 0.0 10.0 0.0 0.0 0.0 0.0 0.0 0.0")
        );

        // Out-of-range percentage clamps cleanly to [0.0, 1.0] -> [-20.0, +20.0] dB.
        band3.set(2.5);
        assert!((band3.get() - 1.0).abs() < 1e-6);
        assert_eq!(
            sink.last_bands().as_deref(),
            Some("0.0 0.0 0.0 20.0 0.0 0.0 0.0 0.0 0.0 0.0")
        );
    }

    #[test]
    fn preamp_update_flag_and_try_set_validation() {
        let sink = Arc::new(MemoryEqualizerSink::new());
        let preamp = EqualizerPreamp::with_sink(sink.clone());

        preamp.set_with_update(0.25, false);
        assert!((preamp.get() - 0.25).abs() < 1e-6);
        assert!((preamp.db() - (-10.0)).abs() < 1e-4);
        assert_eq!(sink.last_preamp_db(), None);

        preamp.set(0.5);
        assert!((preamp.db() - 0.0).abs() < 1e-4);
        assert!((sink.last_preamp_db().unwrap() - 0.0).abs() < 1e-4);

        let eq = EqualizerBands::new();
        assert!(eq.try_set("1 2 3").is_err());
        assert!(eq.try_set("0 0 0 0 0 0 0 0 0 nope").is_err());
        assert!(eq.try_set("0 0 0 0 0 0 0 0 0 0").is_ok());
    }
}
