//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/VLCKeyboardBacklightControl.h`.
//!
//! Upstream file: `modules/gui/macosx/os-integration/VLCKeyboardBacklightControl.h`
//! Copyright (C) 2015 VLC authors and VideoLAN
//! Author: Maxime Mouchet <max@maxmouchet.com>
//! License: GPL-2.0-or-later (preserving upstream VLC header provenance).
//!
//! Declares the `VLCKeyboardBacklightControl` interface and pure-Rust state
//! machine for smoothly or instantly toggling MacBook keyboard backlighting
//! while respecting manual user adjustments via hardware keys.

use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Maximum raw 12-bit brightness value used by the Apple LMU controller (`0x0fff`).
pub const LMU_MAX_BRIGHTNESS_RAW: u16 = 0x0fff;

/// Default normalized step size per fade iteration (`0.08`).
pub const DEFAULT_FADE_STEP: f32 = 0.08;

/// Default delay between fade steps in VLC ticks (`50 ms`).
pub const DEFAULT_FADE_INTERVAL: VlcTick = vlc_tick_from_ms(50);

/// Tolerance when comparing normalized brightness against `0.0` ("off").
const BRIGHTNESS_OFF_EPSILON: f32 = 1e-6;

/// Converts a normalized brightness `[0.0, 1.0]` to the 12-bit Apple LMU raw scale (`0..=0x0fff`).
pub fn brightness_to_raw(brightness: f32) -> VlcResult<u16> {
    if !brightness.is_finite() {
        return Err(VlcError::InvalidArg("brightness must be finite".to_string()));
    }
    let clamped = brightness.clamp(0.0, 1.0);
    Ok((clamped * f32::from(LMU_MAX_BRIGHTNESS_RAW)).round() as u16)
}

/// Converts a 12-bit Apple LMU raw brightness value (`0..=0x0fff`) to `[0.0, 1.0]`.
pub fn raw_to_brightness(raw: u16) -> f32 {
    let clamped = raw.min(LMU_MAX_BRIGHTNESS_RAW);
    f32::from(clamped) / f32::from(LMU_MAX_BRIGHTNESS_RAW)
}

/// Smooth-fade parameters for `lights_up` and `lights_down`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct BacklightFadeConfig {
    /// Incremental normalized brightness step per iteration (`> 0.0`).
    pub step: f32,
    /// Delay between fade steps (`VlcTick`, `>= 0`).
    pub interval: VlcTick,
}

impl Default for BacklightFadeConfig {
    fn default() -> Self {
        Self {
            step: DEFAULT_FADE_STEP,
            interval: DEFAULT_FADE_INTERVAL,
        }
    }
}

impl BacklightFadeConfig {
    /// Creates a validated fade configuration.
    pub fn new(step: f32, interval: VlcTick) -> VlcResult<Self> {
        if !step.is_finite() || step <= 0.0 {
            return Err(VlcError::InvalidArg(
                "fade step must be finite and greater than 0.0".to_string(),
            ));
        }
        if interval < 0 {
            return Err(VlcError::InvalidArg(
                "fade interval must be non-negative".to_string(),
            ));
        }
        Ok(Self { step, interval })
    }
}

/// Direction of a keyboard backlight transition.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BacklightTransition {
    LightsUp,
    LightsDown,
}

/// Hardware abstraction for reading and writing keyboard backlight brightness.
pub trait KeyboardBacklightBackend: Send + Sync + 'static {
    /// Returns whether an underlying backlight controller is attached/available.
    fn is_available(&self) -> bool;

    /// Reads the current normalized brightness in `[0.0, 1.0]`.
    fn get_brightness(&self) -> VlcResult<f32>;

    /// Sets the normalized brightness in `[0.0, 1.0]`.
    fn set_brightness(&mut self, brightness: f32) -> VlcResult<()>;
}

/// In-memory pure-Rust backlight backend recording every applied brightness value.
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualBacklightBackend {
    available: bool,
    brightness: f32,
    history: Vec<f32>,
}

impl Default for VirtualBacklightBackend {
    fn default() -> Self {
        Self::new(0.5)
    }
}

impl VirtualBacklightBackend {
    /// Creates an available virtual backlight initialized to `initial_brightness` (clamped to `[0.0, 1.0]`).
    pub fn new(initial_brightness: f32) -> Self {
        let clamped = if initial_brightness.is_finite() {
            initial_brightness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            available: true,
            brightness: clamped,
            history: Vec::new(),
        }
    }

    /// Creates an unavailable (no hardware controller present) virtual backend.
    pub fn unavailable() -> Self {
        Self {
            available: false,
            brightness: 0.0,
            history: Vec::new(),
        }
    }

    /// Returns the sequence of brightness values written to this backend.
    pub fn history(&self) -> &[f32] {
        &self.history
    }

    /// Simulates the user pressing a hardware backlight key directly.
    pub fn set_manual_brightness(&mut self, brightness: f32) {
        if brightness.is_finite() {
            self.brightness = brightness.clamp(0.0, 1.0);
        }
    }
}

impl KeyboardBacklightBackend for VirtualBacklightBackend {
    fn is_available(&self) -> bool {
        self.available
    }

    fn get_brightness(&self) -> VlcResult<f32> {
        if !self.available {
            return Err(VlcError::Unsupported(
                "keyboard backlight controller unavailable".to_string(),
            ));
        }
        Ok(self.brightness)
    }

    fn set_brightness(&mut self, brightness: f32) -> VlcResult<()> {
        if !self.available {
            return Err(VlcError::Unsupported(
                "keyboard backlight controller unavailable".to_string(),
            ));
        }
        if !brightness.is_finite() {
            return Err(VlcError::InvalidArg("brightness must be finite".to_string()));
        }
        let clamped = brightness.clamp(0.0, 1.0);
        self.brightness = clamped;
        self.history.push(clamped);
        Ok(())
    }
}

/// Public Objective-C `@interface VLCKeyboardBacklightControl` contract in pure Rust.
pub trait VlcKeyboardBacklightControlling {
    /// Smoothly turn on backlight on MacBook keyboard.
    ///
    /// Restores the previous brightness level. If the user has put the backlight
    /// on manually (using hardware keys), nothing will be done.
    fn lights_up(&self) -> VlcResult<()>;

    /// Smoothly turn off backlight on MacBook keyboard.
    fn lights_down(&self) -> VlcResult<()>;

    /// Smoothly switch on or off backlight on MacBook keyboard.
    ///
    /// Returns immediately while running the transition asynchronously.
    fn switch_lights_async(&self, on: bool);

    /// Instantly switch on or off backlight on MacBook keyboard.
    fn switch_lights_instantly(&self, on: bool) -> VlcResult<()>;
}

#[derive(Debug)]
struct ControllerState<B> {
    backend: B,
    last_brightness_level: f32,
    fade: BacklightFadeConfig,
}

impl<B: KeyboardBacklightBackend> ControllerState<B> {
    fn sleep_step(&self) {
        let ms = ms_from_vlc_tick(self.fade.interval);
        if ms > 0 {
            thread::sleep(Duration::from_millis(ms as u64));
        }
    }

    fn lights_up(&mut self) -> VlcResult<()> {
        if !self.backend.is_available() {
            return Ok(());
        }

        let start = self.backend.get_brightness()?;
        let target = self.last_brightness_level.clamp(0.0, 1.0);

        // Don't do anything if the user has turned the backlight on manually.
        if start.abs() > BRIGHTNESS_OFF_EPSILON {
            return Ok(());
        }

        let step = self.fade.step;
        let mut level = start;
        while level <= target {
            self.backend.set_brightness(level)?;
            self.sleep_step();
            level += step;
        }
        self.backend.set_brightness(target)
    }

    fn lights_down(&mut self) -> VlcResult<()> {
        if !self.backend.is_available() {
            return Ok(());
        }

        let start = self.backend.get_brightness()?.clamp(0.0, 1.0);
        let target = 0.0_f32;
        self.last_brightness_level = start;

        let step = self.fade.step;
        let mut level = start;
        while level >= target {
            self.backend.set_brightness(level)?;
            self.sleep_step();
            level -= step;
        }
        self.backend.set_brightness(target)
    }

    fn switch_lights_instantly(&mut self, on: bool) -> VlcResult<()> {
        if !self.backend.is_available() {
            return Ok(());
        }

        if on {
            // Don't do anything if the user has put the backlight on manually.
            if self.backend.get_brightness()?.abs() <= BRIGHTNESS_OFF_EPSILON {
                let target = self.last_brightness_level.clamp(0.0, 1.0);
                self.backend.set_brightness(target)?;
            }
        } else {
            self.backend.set_brightness(0.0)?;
        }
        Ok(())
    }
}

/// MacBook keyboard backlight controller (`VLCKeyboardBacklightControl`).
#[derive(Debug, Clone)]
pub struct VlcKeyboardBacklightControl<B = VirtualBacklightBackend> {
    inner: Arc<Mutex<ControllerState<B>>>,
}

impl Default for VlcKeyboardBacklightControl<VirtualBacklightBackend> {
    fn default() -> Self {
        Self::new(VirtualBacklightBackend::default())
    }
}

impl<B: KeyboardBacklightBackend> VlcKeyboardBacklightControl<B> {
    /// Creates a new `VlcKeyboardBacklightControl` using the supplied backend
    /// and default fade configuration.
    pub fn new(backend: B) -> Self {
        Self::with_fade_config(backend, BacklightFadeConfig::default())
    }

    /// Creates a new `VlcKeyboardBacklightControl` with a custom fade configuration.
    pub fn with_fade_config(backend: B, fade: BacklightFadeConfig) -> Self {
        let initial = if backend.is_available() {
            backend.get_brightness().unwrap_or(0.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            inner: Arc::new(Mutex::new(ControllerState {
                backend,
                last_brightness_level: initial,
                fade,
            })),
        }
    }

    /// Returns the remembered brightness level that will be restored on `lights_up`.
    pub fn last_brightness_level(&self) -> VlcResult<f32> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        Ok(guard.last_brightness_level)
    }

    /// Inspects the underlying backend through a closure.
    pub fn inspect_backend<R>(&self, f: impl FnOnce(&B) -> R) -> VlcResult<R> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        Ok(f(&guard.backend))
    }

    /// Mutates the underlying backend through a closure (e.g., to simulate hardware keys).
    pub fn with_backend_mut<R>(&self, f: impl FnOnce(&mut B) -> R) -> VlcResult<R> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        Ok(f(&mut guard.backend))
    }

    /// Smoothly turn on backlight on MacBook keyboard.
    pub fn lights_up(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        guard.lights_up()
    }

    /// Smoothly turn off backlight on MacBook keyboard.
    pub fn lights_down(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        guard.lights_down()
    }

    /// Spawns an asynchronous `lights_up` or `lights_down` transition and returns its handle.
    pub fn switch_lights_async_handle(&self, on: bool) -> JoinHandle<VlcResult<()>> {
        let inner = Arc::clone(&self.inner);
        thread::spawn(move || {
            let mut guard = inner
                .lock()
                .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
            if on {
                guard.lights_up()
            } else {
                guard.lights_down()
            }
        })
    }

    /// Smoothly switch on or off backlight on MacBook keyboard, returning immediately.
    pub fn switch_lights_async(&self, on: bool) {
        let _handle = self.switch_lights_async_handle(on);
    }

    /// Instantly switch on or off backlight on MacBook keyboard.
    pub fn switch_lights_instantly(&self, on: bool) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backlight mutex poisoned".to_string()))?;
        guard.switch_lights_instantly(on)
    }
}

impl<B: KeyboardBacklightBackend> VlcKeyboardBacklightControlling for VlcKeyboardBacklightControl<B> {
    fn lights_up(&self) -> VlcResult<()> {
        self.lights_up()
    }

    fn lights_down(&self) -> VlcResult<()> {
        self.lights_down()
    }

    fn switch_lights_async(&self, on: bool) {
        self.switch_lights_async(on);
    }

    fn switch_lights_instantly(&self, on: bool) -> VlcResult<()> {
        self.switch_lights_instantly(on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_fade_config() -> BacklightFadeConfig {
        BacklightFadeConfig::new(0.25, 0).expect("valid fade config")
    }

    #[test]
    fn raw_lmu_brightness_round_trip_and_validation() {
        assert_eq!(brightness_to_raw(0.0).unwrap(), 0);
        assert_eq!(brightness_to_raw(1.0).unwrap(), LMU_MAX_BRIGHTNESS_RAW);
        assert_eq!(brightness_to_raw(1.5).unwrap(), LMU_MAX_BRIGHTNESS_RAW);
        assert_eq!(brightness_to_raw(-0.2).unwrap(), 0);
        assert!((raw_to_brightness(LMU_MAX_BRIGHTNESS_RAW) - 1.0).abs() < 1e-6);
        assert_eq!(raw_to_brightness(0), 0.0);
        assert!(matches!(brightness_to_raw(f32::NAN), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn lights_down_and_lights_up_smoothly_fade_and_restore_level() {
        let backend = VirtualBacklightBackend::new(0.6);
        let ctrl = VlcKeyboardBacklightControl::with_fade_config(backend, fast_fade_config());

        ctrl.lights_down().unwrap();
        let after_down = ctrl.inspect_backend(|b| (b.get_brightness().unwrap(), b.history().to_vec())).unwrap();
        assert_eq!(after_down.0, 0.0);
        assert!((ctrl.last_brightness_level().unwrap() - 0.6).abs() < 1e-6);
        assert!(after_down.1.len() >= 3);
        assert_eq!(*after_down.1.last().unwrap(), 0.0);

        ctrl.lights_up().unwrap();
        let final_brightness = ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap();
        assert!((final_brightness - 0.6).abs() < 1e-6);
    }

    #[test]
    fn lights_up_and_instant_on_respect_manual_user_override() {
        let backend = VirtualBacklightBackend::new(0.5);
        let ctrl = VlcKeyboardBacklightControl::with_fade_config(backend, fast_fade_config());

        ctrl.switch_lights_instantly(false).unwrap();
        assert_eq!(ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap(), 0.0);

        // User turns backlight up manually with hardware keys while paused/playing.
        ctrl.with_backend_mut(|b| b.set_manual_brightness(0.85)).unwrap();

        ctrl.lights_up().unwrap();
        assert!((ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap() - 0.85).abs() < 1e-6);

        ctrl.switch_lights_instantly(true).unwrap();
        assert!((ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap() - 0.85).abs() < 1e-6);
    }

    #[test]
    fn switch_lights_async_and_unavailable_backend_behave_cleanly() {
        let backend = VirtualBacklightBackend::new(0.4);
        let ctrl = VlcKeyboardBacklightControl::with_fade_config(backend, fast_fade_config());

        ctrl.switch_lights_async_handle(false).join().unwrap().unwrap();
        assert_eq!(ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap(), 0.0);

        ctrl.switch_lights_async_handle(true).join().unwrap().unwrap();
        let restored = ctrl.inspect_backend(|b| b.get_brightness().unwrap()).unwrap();
        assert!((restored - 0.4).abs() < 1e-6);

        let unavailable = VlcKeyboardBacklightControl::with_fade_config(
            VirtualBacklightBackend::unavailable(),
            fast_fade_config(),
        );
        assert!(unavailable.lights_down().is_ok());
        assert!(unavailable.lights_up().is_ok());
        assert!(unavailable.switch_lights_instantly(true).is_ok());
    }
}
