//! Pure-Rust port of `videolan/vlc` `lib/media_player_internal.h`.
//!
//! Upstream provenance:
//! - File: `lib/media_player_internal.h` ("Definition of opaque structures for libvlc exported API")
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Author: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(unused_imports)]

use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of equalizer frequency bands (`EQZ_BANDS_MAX` from
/// `modules/audio_filter/equalizer_presets.h`).
pub const EQZ_BANDS_MAX: usize = 10;

/// Minimum allowed equalizer gain / preamp in dB.
pub const EQZ_GAIN_MIN_DB: f32 = -20.0;

/// Maximum allowed equalizer gain / preamp in dB.
pub const EQZ_GAIN_MAX_DB: f32 = 20.0;

/// Callback invoked to detach the currently active video output / window
/// integration from a [`LibvlcMediaPlayer`] (`libvlc_media_player_vout_detach_cb`).
pub type LibvlcMediaPlayerVoutDetachCb = fn(&mut LibvlcMediaPlayer);

/// Atomic reference counter mirroring `vlc_atomic_rc_t`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    count: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes the reference counter to `1` (`vlc_atomic_rc_init`).
    pub fn new() -> Self {
        Self {
            count: AtomicUsize::new(1),
        }
    }

    /// Returns the current reference count.
    pub fn get(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    /// Decrements the reference count and returns `true` when it reaches zero
    /// (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let mut prev = self.count.load(Ordering::Acquire);
        loop {
            if prev == 0 {
                return true;
            }
            match self.count.compare_exchange_weak(
                prev,
                prev - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return prev == 1,
                Err(actual) => prev = actual,
            }
        }
    }
}

/// Condition variable wrapper mirroring `vlc_cond_t`.
#[derive(Debug, Clone)]
pub struct VlcCond {
    inner: Arc<(Mutex<bool>, Condvar)>,
}

impl Default for VlcCond {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcCond {
    /// Creates an unsignaled condition variable (`vlc_cond_init`).
    pub fn new() -> Self {
        Self {
            inner: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    /// Signals one waiting thread (`vlc_cond_signal`).
    pub fn signal(&self) {
        let (lock, cvar) = &*self.inner;
        if let Ok(mut signaled) = lock.lock() {
            *signaled = true;
            cvar.notify_one();
        }
    }

    /// Broadcasts to all waiting threads (`vlc_cond_broadcast`).
    pub fn broadcast(&self) {
        let (lock, cvar) = &*self.inner;
        if let Ok(mut signaled) = lock.lock() {
            *signaled = true;
            cvar.notify_all();
        }
    }

    /// Resets the signaled flag.
    pub fn reset(&self) {
        let (lock, _) = &*self.inner;
        if let Ok(mut signaled) = lock.lock() {
            *signaled = false;
        }
    }

    /// Waits up to `timeout` for a signal (`vlc_cond_timedwait`).
    /// Returns `Ok(true)` if signaled, `Ok(false)` on timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<bool> {
        let (lock, cvar) = &*self.inner;
        let guard = lock
            .lock()
            .map_err(|_| VlcError::Generic("condition mutex poisoned".into()))?;
        if *guard {
            return Ok(true);
        }
        let (guard, result) = cvar
            .wait_timeout_while(guard, timeout, |signaled| !*signaled)
            .map_err(|_| VlcError::Generic("condition wait poisoned".into()))?;
        Ok(*guard && !result.timed_out())
    }
}

/// Base VLC object metadata and variable store mirroring `struct vlc_object_t`.
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    pub object_type: String,
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObject {
    /// Creates a new VLC object with the given type name.
    pub fn new(object_type: impl Into<String>) -> Self {
        Self {
            object_type: object_type.into(),
            vars: HashMap::new(),
        }
    }

    /// Sets a named variable on the object.
    pub fn var_set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a named variable from the object.
    pub fn var_get(&self, name: &str) -> VlcResult<&VlcValue> {
        self.vars.get(name).ok_or(VlcError::NoVar)
    }

    /// Removes a named variable from the object.
    pub fn var_unset(&mut self, name: &str) -> Option<VlcValue> {
        self.vars.remove(name)
    }
}

/// Opaque handle mirroring `vlc_player_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayerHandle(pub u64);

/// Opaque handle mirroring `vlc_player_listener_id *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayerListenerId(pub u64);

/// Opaque handle mirroring `vlc_player_aout_listener_id *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayerAoutListenerId(pub u64);

/// Opaque handle mirroring `vlc_player_timer_id *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcPlayerTimerId(pub u64);

/// Opaque handle mirroring `struct libvlc_instance_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LibvlcInstanceHandle(pub u64);

/// Media player event callback table mirroring `struct libvlc_media_player_cbs`.
#[derive(Debug, Copy, Clone, Default)]
pub struct LibvlcMediaPlayerCbs {
    pub on_event: Option<fn(&str)>,
}

/// Watch-time callback table mirroring `struct libvlc_media_player_watch_time_cbs`.
#[derive(Debug, Copy, Clone, Default)]
pub struct LibvlcMediaPlayerWatchTimeCbs {
    pub on_update: Option<fn(VlcTick, f64)>,
    pub on_discontinuity: Option<fn(VlcTick)>,
}

/// Timer state nested inside `struct libvlc_media_player_t`.
#[derive(Debug, Clone, Default)]
pub struct LibvlcMediaPlayerTimer {
    pub id: Option<VlcPlayerTimerId>,
    pub cbs: Option<LibvlcMediaPlayerWatchTimeCbs>,
    pub cbs_data: Option<Arc<dyn Any + Send + Sync>>,
    pub seeking: bool,
}

impl LibvlcMediaPlayerTimer {
    /// Clears active timer registration and resets seeking state.
    pub fn clear(&mut self) {
        self.id = None;
        self.cbs = None;
        self.cbs_data = None;
        self.seeking = false;
    }
}

/// Tracks the active libvlc window/output integration and the default values
/// to restore when switching integrations (`vout` sub-struct of
/// `struct libvlc_media_player_t`).
#[derive(Debug, Clone, Default)]
pub struct LibvlcMediaPlayerVout {
    pub window_detach: Option<LibvlcMediaPlayerVoutDetachCb>,
    pub default_dec_dev: Option<String>,
    pub default_vout: Option<String>,
    pub default_gl: Option<String>,
    pub default_gles2: Option<String>,
}

/// Internal opaque structure behind `libvlc_media_player_t`.
#[derive(Debug)]
pub struct LibvlcMediaPlayer {
    pub obj: VlcObject,
    pub rc: VlcAtomicRc,

    pub cbs: Option<LibvlcMediaPlayerCbs>,
    pub cbs_opaque: Option<Arc<dyn Any + Send + Sync>>,

    pub player: Option<VlcPlayerHandle>,
    pub listener: Option<VlcPlayerListenerId>,
    pub aout_listener: Option<VlcPlayerAoutListenerId>,
    pub wait: VlcCond,
    pub error_reported: bool,

    /// Parent `libvlc_instance_t` handle.
    pub p_libvlc_instance: Option<LibvlcInstanceHandle>,

    pub timer: LibvlcMediaPlayerTimer,
    pub vout: LibvlcMediaPlayerVout,
}

impl Default for LibvlcMediaPlayer {
    fn default() -> Self {
        Self::new(None)
    }
}

impl LibvlcMediaPlayer {
    /// Creates a new `LibvlcMediaPlayer` attached to an optional parent instance.
    pub fn new(p_libvlc_instance: Option<LibvlcInstanceHandle>) -> Self {
        Self {
            obj: VlcObject::new("libvlc_media_player"),
            rc: VlcAtomicRc::new(),
            cbs: None,
            cbs_opaque: None,
            player: None,
            listener: None,
            aout_listener: None,
            wait: VlcCond::new(),
            error_reported: false,
            p_libvlc_instance,
            timer: LibvlcMediaPlayerTimer::default(),
            vout: LibvlcMediaPlayerVout::default(),
        }
    }

    /// Invokes the currently installed `vout.window_detach` callback (if any)
    /// and replaces it with `next_detach`.
    ///
    /// Matches the upstream contract where each setter detaches the previous
    /// window/output provider before installing its own state so stale variables
    /// (`vout`, `gl`, `gles2`, `dec-dev`, `window`, `vmem-*`, `vout-cb-*`) are
    /// never left behind.
    pub fn switch_vout_integration(&mut self, next_detach: Option<LibvlcMediaPlayerVoutDetachCb>) {
        if let Some(prev_detach) = self.vout.window_detach.take() {
            prev_detach(self);
        }
        self.vout.window_detach = next_detach;
    }

    /// Restores the saved default `vout`, `gl`, `gles2`, and `dec-dev` values
    /// onto `self.obj` variables if they were recorded.
    pub fn restore_vout_defaults(&mut self) {
        if let Some(val) = self.vout.default_dec_dev.clone() {
            self.obj.var_set("dec-dev", VlcValue::String(val));
        } else {
            self.obj.var_unset("dec-dev");
        }
        if let Some(val) = self.vout.default_vout.clone() {
            self.obj.var_set("vout", VlcValue::String(val));
        } else {
            self.obj.var_unset("vout");
        }
        if let Some(val) = self.vout.default_gl.clone() {
            self.obj.var_set("gl", VlcValue::String(val));
        } else {
            self.obj.var_unset("gl");
        }
        if let Some(val) = self.vout.default_gles2.clone() {
            self.obj.var_set("gles2", VlcValue::String(val));
        } else {
            self.obj.var_unset("gles2");
        }
    }

    /// Retains a reference to this media player (`libvlc_media_player_retain`).
    pub fn retain(&self) {
        self.rc.inc();
    }

    /// Releases a reference to this media player (`libvlc_media_player_release`).
    /// Returns `true` if this was the final reference.
    pub fn release(&self) -> bool {
        self.rc.dec()
    }
}

/// Internal equalizer structure (`struct libvlc_equalizer_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LibvlcEqualizer {
    pub f_preamp: f32,
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

impl LibvlcEqualizer {
    /// Creates a flat equalizer (`0.0` dB preamp and all band gains `0.0` dB).
    pub const fn new() -> Self {
        Self {
            f_preamp: 0.0,
            f_amp: [0.0; EQZ_BANDS_MAX],
        }
    }

    /// Creates an equalizer with explicit preamp and band gains, validating all values.
    pub fn from_bands(preamp: f32, bands: [f32; EQZ_BANDS_MAX]) -> VlcResult<Self> {
        let mut eq = Self::new();
        eq.set_preamp(preamp)?;
        for (idx, gain) in bands.into_iter().enumerate() {
            eq.set_amp_at_index(idx, gain)?;
        }
        Ok(eq)
    }

    /// Returns the preamp value in dB.
    pub const fn preamp(&self) -> f32 {
        self.f_preamp
    }

    /// Sets the preamp value in dB, clamping to `[EQZ_GAIN_MIN_DB, EQZ_GAIN_MAX_DB]`.
    /// Rejects non-finite (`NaN`/`inf`) values.
    pub fn set_preamp(&mut self, preamp: f32) -> VlcResult<()> {
        if !preamp.is_finite() {
            return Err(VlcError::InvalidArg("preamp must be finite".into()));
        }
        self.f_preamp = preamp.clamp(EQZ_GAIN_MIN_DB, EQZ_GAIN_MAX_DB);
        Ok(())
    }

    /// Returns the amplification value in dB for `band_index` (`0..EQZ_BANDS_MAX`).
    pub fn amp_at_index(&self, band_index: usize) -> VlcResult<f32> {
        self.f_amp.get(band_index).copied().ok_or_else(|| {
            VlcError::InvalidArg(format!("equalizer band index {band_index} out of range"))
        })
    }

    /// Sets the amplification value in dB for `band_index`, clamping to
    /// `[EQZ_GAIN_MIN_DB, EQZ_GAIN_MAX_DB]`. Rejects non-finite values and
    /// out-of-range band indices.
    pub fn set_amp_at_index(&mut self, band_index: usize, amp: f32) -> VlcResult<()> {
        if !amp.is_finite() {
            return Err(VlcError::InvalidArg("band amp must be finite".into()));
        }
        let slot = self.f_amp.get_mut(band_index).ok_or_else(|| {
            VlcError::InvalidArg(format!("equalizer band index {band_index} out of range"))
        })?;
        *slot = amp.clamp(EQZ_GAIN_MIN_DB, EQZ_GAIN_MAX_DB);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_detach_reset_vout(mp: &mut LibvlcMediaPlayer) {
        mp.restore_vout_defaults();
        mp.obj.var_unset("window");
    }

    fn second_detach(mp: &mut LibvlcMediaPlayer) {
        mp.obj.var_unset("vmem-chroma");
    }

    #[test]
    fn atomic_rc_retain_and_release() {
        let mp = LibvlcMediaPlayer::new(Some(LibvlcInstanceHandle(42)));
        assert_eq!(mp.rc.get(), 1);
        mp.retain();
        assert_eq!(mp.rc.get(), 2);
        assert!(!mp.release());
        assert_eq!(mp.rc.get(), 1);
        assert!(mp.release());
        assert_eq!(mp.rc.get(), 0);
        // Further release stays safely at 0 without underflow.
        assert!(mp.release());
        assert_eq!(mp.rc.get(), 0);
    }

    #[test]
    fn vout_integration_switch_runs_previous_detach_and_restores_defaults() {
        let mut mp = LibvlcMediaPlayer::default();
        mp.vout.default_vout = Some("gl".to_string());
        mp.vout.default_gl = Some("any".to_string());
        mp.obj.var_set("vout", VlcValue::String("vmem".into()));
        mp.obj.var_set("window", VlcValue::String("embed".into()));
        mp.obj.var_set("vmem-chroma", VlcValue::String("RV32".into()));

        mp.switch_vout_integration(Some(dummy_detach_reset_vout));
        assert!(mp.vout.window_detach.is_some());
        assert_eq!(
            mp.obj.var_get("vout").unwrap(),
            &VlcValue::String("vmem".into())
        );

        // Switching to a second integration invokes the first detach callback.
        mp.switch_vout_integration(Some(second_detach));
        assert_eq!(
            mp.obj.var_get("vout").unwrap(),
            &VlcValue::String("gl".into())
        );
        assert_eq!(
            mp.obj.var_get("gl").unwrap(),
            &VlcValue::String("any".into())
        );
        assert_eq!(mp.obj.var_get("window"), Err(VlcError::NoVar));

        // Detaching completely invokes second_detach.
        mp.switch_vout_integration(None);
        assert!(mp.vout.window_detach.is_none());
        assert_eq!(mp.obj.var_get("vmem-chroma"), Err(VlcError::NoVar));
    }

    #[test]
    fn equalizer_bands_validation_and_clamping() {
        let mut eq = LibvlcEqualizer::new();
        assert_eq!(eq.f_amp.len(), EQZ_BANDS_MAX);
        assert_eq!(eq.preamp(), 0.0);

        eq.set_preamp(25.0).unwrap();
        assert_eq!(eq.preamp(), EQZ_GAIN_MAX_DB);
        eq.set_preamp(-30.0).unwrap();
        assert_eq!(eq.preamp(), EQZ_GAIN_MIN_DB);
        assert!(eq.set_preamp(f32::NAN).is_err());

        eq.set_amp_at_index(0, 6.5).unwrap();
        assert_eq!(eq.amp_at_index(0).unwrap(), 6.5);
        assert!(eq.amp_at_index(EQZ_BANDS_MAX).is_err());
        assert!(eq.set_amp_at_index(EQZ_BANDS_MAX, 1.0).is_err());
        assert!(eq.set_amp_at_index(1, f32::INFINITY).is_err());
    }

    #[test]
    fn cond_signal_and_nonblocking_timeout() {
        let cond = VlcCond::new();
        // Should return false immediately without blocking when unsignaled.
        let got = cond.wait_timeout(Duration::ZERO).unwrap();
        assert!(!got);

        cond.signal();
        let got = cond.wait_timeout(Duration::ZERO).unwrap();
        assert!(got);

        cond.reset();
        let got = cond.wait_timeout(Duration::ZERO).unwrap();
        assert!(!got);
    }
}
