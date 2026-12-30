//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/VLCKeyboardBacklightControl.m`
//! (and its paired interface `VLCKeyboardBacklightControl.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2015, 2019 VLC authors and VideoLAN
//! - Authors: Maxime Mouchet <max@maxmouchet.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)
//!
//! This module ports the MacBook `AppleLMUController` keyboard backlight fade/control state
//! machine, IOKit scalar method identifiers, `0xfff` fixed-scale brightness conversion,
//! user-override guards, and synchronized fade/async switching logic into 100% safe pure Rust.

use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::{VlcError, VlcResult, VlcTick, ms_from_vlc_tick, vlc_tick_from_ms};

/// IOKit service name queried for MacBook keyboard backlight control.
pub const APPLE_LMU_CONTROLLER_SERVICE: &str = "AppleLMUController";

/// Maximum raw 12-bit LED brightness value accepted by `AppleLMUController` (`0xfff`).
pub const LMU_MAX_BRIGHTNESS_RAW: u64 = 0xfff;

/// Normalized brightness increment/decrement per fade step in `lightsUp` / `lightsDown`.
pub const LMU_FADE_STEP: f32 = 0.08;

/// Delay between consecutive fade steps in milliseconds (`0.05` seconds upstream).
pub const LMU_FADE_STEP_INTERVAL_MS: i64 = 50;

/// Delay between consecutive fade steps expressed as a `VlcTick`.
pub const LMU_FADE_STEP_TICK: VlcTick = vlc_tick_from_ms(LMU_FADE_STEP_INTERVAL_MS);

/// Sentinel brightness returned by `get_brightness` when a scalar read fails.
pub const LMU_BRIGHTNESS_READ_ERROR: f32 = -1.0;

/// IOKit user-client scalar method selectors for `AppleLMUController`.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LmuMethodId {
    /// `getSensorReading(int *, int *)`
    GetSensorReading = 0,
    /// `getLEDBrightness(int, int *)`
    GetLedBrightness = 1,
    /// `setLEDBrightness(int, int, int *)`
    SetLedBrightness = 2,
    /// `setLEDFade(int, int, int, int *)`
    SetLedFade = 3,
}

/// Safe abstraction over the macOS IOKit `AppleLMUController` service connection.
///
/// Mirrors `IOServiceGetMatchingService`, `IOServiceOpen`, `IOConnectCallScalarMethod`,
/// and `IOServiceClose` without requiring raw FFI or `unsafe` code.
pub trait LmuControllerBackend: Send + Sync {
    /// Locates and opens `service_name` (e.g. `"AppleLMUController"`), returning a non-zero
    /// `io_connect_t` data port handle on success.
    ///
    /// Return `VlcError::NotFound(_)` when the service does not exist on the host, or another
    /// `VlcError` variant if locating succeeded but opening the connection failed.
    fn open_service(&mut self, service_name: &str) -> VlcResult<u32>;

    /// Closes a previously opened `data_port` (`IOServiceClose`).
    fn close_service(&mut self, data_port: u32);

    /// Invokes `IOConnectCallScalarMethod` on `data_port` for `selector`.
    fn call_scalar_method(
        &mut self,
        data_port: u32,
        selector: LmuMethodId,
        inputs: &[u64],
        output_count: usize,
    ) -> VlcResult<Vec<u64>>;
}

/// Default pure-Rust backend used when no native IOKit `AppleLMUController` bridge is attached.
///
/// Matches upstream behavior on hardware without `AppleLMUController`: `open_service` reports
/// `NotFound`, leaving `data_port == 0` so all backlight calls become safe no-ops.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableLmuBackend;

impl LmuControllerBackend for UnavailableLmuBackend {
    fn open_service(&mut self, service_name: &str) -> VlcResult<u32> {
        Err(VlcError::NotFound(format!(
            "IOKit service {service_name:?} unavailable in pure-Rust mode"
        )))
    }

    fn close_service(&mut self, _data_port: u32) {}

    fn call_scalar_method(
        &mut self,
        _data_port: u32,
        _selector: LmuMethodId,
        _inputs: &[u64],
        _output_count: usize,
    ) -> VlcResult<Vec<u64>> {
        Err(VlcError::Unsupported(
            "AppleLMUController scalar calls unavailable".to_string(),
        ))
    }
}

/// Shared observable state for [`SimulatedLmuBackend`].
#[derive(Debug, Clone)]
pub struct SimulatedLmuState {
    pub service_available: bool,
    pub open_fails: bool,
    pub call_fails: bool,
    pub next_port: u32,
    pub open_ports: Vec<u32>,
    pub closed_ports: Vec<u32>,
    pub raw_brightness: u64,
    pub sensor_readings: (u64, u64),
    pub call_log: Vec<(LmuMethodId, Vec<u64>)>,
}

impl Default for SimulatedLmuState {
    fn default() -> Self {
        Self {
            service_available: true,
            open_fails: false,
            call_fails: false,
            next_port: 1,
            open_ports: Vec::new(),
            closed_ports: Vec::new(),
            raw_brightness: LMU_MAX_BRIGHTNESS_RAW / 2,
            sensor_readings: (0, 0),
            call_log: Vec::new(),
        }
    }
}

/// In-memory deterministic `AppleLMUController` backend for testing and simulation.
#[derive(Debug, Clone, Default)]
pub struct SimulatedLmuBackend {
    state: Arc<Mutex<SimulatedLmuState>>,
}

impl SimulatedLmuBackend {
    /// Creates a simulated backend wrapping the given initial state.
    pub fn new(initial_state: SimulatedLmuState) -> Self {
        Self {
            state: Arc::new(Mutex::new(initial_state)),
        }
    }

    /// Returns a handle to the shared simulated state for inspection.
    pub fn state(&self) -> Arc<Mutex<SimulatedLmuState>> {
        Arc::clone(&self.state)
    }
}

impl LmuControllerBackend for SimulatedLmuBackend {
    fn open_service(&mut self, service_name: &str) -> VlcResult<u32> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("simulated LMU lock poisoned".to_string()))?;

        if service_name != APPLE_LMU_CONTROLLER_SERVICE || !guard.service_available {
            return Err(VlcError::NotFound(format!(
                "service {service_name:?} not found"
            )));
        }
        if guard.open_fails {
            return Err(VlcError::Io(format!(
                "failed to open service {service_name:?}"
            )));
        }

        let port = if guard.next_port == 0 {
            1
        } else {
            guard.next_port
        };
        guard.next_port = port.saturating_add(1);
        guard.open_ports.push(port);
        Ok(port)
    }

    fn close_service(&mut self, data_port: u32) {
        if data_port == 0 {
            return;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.open_ports.retain(|&p| p != data_port);
            guard.closed_ports.push(data_port);
        }
    }

    fn call_scalar_method(
        &mut self,
        data_port: u32,
        selector: LmuMethodId,
        inputs: &[u64],
        output_count: usize,
    ) -> VlcResult<Vec<u64>> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("simulated LMU lock poisoned".to_string()))?;

        if data_port == 0 || !guard.open_ports.contains(&data_port) {
            return Err(VlcError::NoObj);
        }
        if guard.call_fails {
            return Err(VlcError::Io("IOConnectCallScalarMethod failed".to_string()));
        }

        guard.call_log.push((selector, inputs.to_vec()));

        let mut outputs = vec![0_u64; output_count];
        match selector {
            LmuMethodId::GetSensorReading => {
                if !outputs.is_empty() {
                    outputs[0] = guard.sensor_readings.0;
                }
                if outputs.len() > 1 {
                    outputs[1] = guard.sensor_readings.1;
                }
            }
            LmuMethodId::GetLedBrightness => {
                if inputs.is_empty() {
                    return Err(VlcError::InvalidArg(
                        "GetLedBrightness requires 1 input scalar".to_string(),
                    ));
                }
                if !outputs.is_empty() {
                    outputs[0] = guard.raw_brightness;
                }
            }
            LmuMethodId::SetLedBrightness => {
                if inputs.len() < 2 {
                    return Err(VlcError::InvalidArg(
                        "SetLedBrightness requires 2 input scalars".to_string(),
                    ));
                }
                guard.raw_brightness = inputs[1].min(LMU_MAX_BRIGHTNESS_RAW);
            }
            LmuMethodId::SetLedFade => {
                if inputs.len() < 3 {
                    return Err(VlcError::InvalidArg(
                        "SetLedFade requires 3 input scalars".to_string(),
                    ));
                }
                guard.raw_brightness = inputs[1].min(LMU_MAX_BRIGHTNESS_RAW);
            }
        }
        Ok(outputs)
    }
}

struct BacklightState {
    data_port: u32,
    last_brightness_level: f32,
    step_interval: Duration,
    backend: Box<dyn LmuControllerBackend>,
    warnings: Vec<String>,
}

impl BacklightState {
    fn get_data_port(&mut self) -> u32 {
        if self.data_port != 0 {
            return self.data_port;
        }

        match self.backend.open_service(APPLE_LMU_CONTROLLER_SERVICE) {
            Ok(port) if port != 0 => {
                self.data_port = port;
                port
            }
            Ok(_) | Err(VlcError::NotFound(_)) => {
                self.warnings.push(
                    "Failed to get an AppleLMUController service, keyboard dimming will not work"
                        .to_string(),
                );
                0
            }
            Err(_) => {
                self.warnings.push(
                    "Failed to open an AppleLMUController service, keyboard dimming will not work"
                        .to_string(),
                );
                0
            }
        }
    }

    fn set_brightness(&mut self, brightness: f32) {
        if self.data_port == 0 {
            return;
        }

        let raw = VLCKeyboardBacklightControl::brightness_to_raw(brightness);
        let input_values = [0_u64, raw];
        let _ = self.backend.call_scalar_method(
            self.data_port,
            LmuMethodId::SetLedBrightness,
            &input_values,
            1,
        );
    }

    fn get_brightness(&mut self) -> f32 {
        if self.data_port == 0 {
            return 0.0;
        }

        let input_values = [0_u64];
        match self.backend.call_scalar_method(
            self.data_port,
            LmuMethodId::GetLedBrightness,
            &input_values,
            1,
        ) {
            Ok(output_values) if !output_values.is_empty() => {
                VLCKeyboardBacklightControl::raw_to_brightness(output_values[0])
            }
            _ => LMU_BRIGHTNESS_READ_ERROR,
        }
    }

    fn lights_up(&mut self) {
        if self.data_port == 0 {
            return;
        }

        let start = self.get_brightness();
        let target = self.last_brightness_level;

        // Don't do anything if the user has put backlight on again during playback.
        if start != 0.0 {
            return;
        }

        let mut i = start;
        while i <= target {
            self.set_brightness(i);
            if !self.step_interval.is_zero() {
                thread::sleep(self.step_interval);
            }
            i += LMU_FADE_STEP;
        }

        self.set_brightness(target);
    }

    fn lights_down(&mut self) {
        if self.data_port == 0 {
            return;
        }

        let start = self.get_brightness();
        let target = 0.0_f32;

        self.last_brightness_level = start;

        let mut i = start;
        while i >= target {
            self.set_brightness(i);
            if !self.step_interval.is_zero() {
                thread::sleep(self.step_interval);
            }
            i -= LMU_FADE_STEP;
        }

        self.set_brightness(target);
    }

    fn switch_lights_instantly(&mut self, on: bool) {
        if on {
            // Don't do anything if the user has put backlight on again during playback.
            if self.get_brightness() == 0.0 {
                let target = self.last_brightness_level;
                self.set_brightness(target);
            }
        } else {
            self.set_brightness(0.0);
        }
    }
}

impl Drop for BacklightState {
    fn drop(&mut self) {
        if self.data_port != 0 {
            self.backend.close_service(self.data_port);
            self.data_port = 0;
        }
    }
}

/// MacBook keyboard backlight controller ported from `VLCKeyboardBacklightControl`.
///
/// Cloning shares the same underlying synchronized controller state (matching `@synchronized(self)`
/// and `IOServiceClose` on final deallocation).
#[derive(Clone)]
pub struct VLCKeyboardBacklightControl {
    state: Arc<Mutex<BacklightState>>,
}

impl Default for VLCKeyboardBacklightControl {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCKeyboardBacklightControl {
    /// Initializes a controller using [`UnavailableLmuBackend`] (no native IOKit device).
    pub fn new() -> Self {
        Self::with_backend(Box::new(UnavailableLmuBackend))
    }

    /// Initializes a controller with a custom [`LmuControllerBackend`].
    ///
    /// Mirrors `-[VLCKeyboardBacklightControl init]`: acquires the `AppleLMUController` data
    /// port and captures the initial brightness as `last_brightness_level`.
    pub fn with_backend(backend: Box<dyn LmuControllerBackend>) -> Self {
        let mut state = BacklightState {
            data_port: 0,
            last_brightness_level: 0.0,
            step_interval: Duration::from_millis(LMU_FADE_STEP_INTERVAL_MS as u64),
            backend,
            warnings: Vec::new(),
        };
        state.get_data_port();
        state.last_brightness_level = state.get_brightness();

        Self {
            state: Arc::new(Mutex::new(state)),
        }
    }

    /// Converts a normalized `[0.0, 1.0]` brightness level into the `0x000..=0xfff` LMU integer.
    pub fn brightness_to_raw(brightness: f32) -> u64 {
        if !brightness.is_finite() || brightness <= 0.0 {
            return 0;
        }
        let clamped = brightness.min(1.0);
        (clamped * LMU_MAX_BRIGHTNESS_RAW as f32) as u64
    }

    /// Converts a raw `AppleLMUController` scalar value into a normalized `f32` brightness level.
    pub fn raw_to_brightness(raw: u64) -> f32 {
        (raw as f32) / (LMU_MAX_BRIGHTNESS_RAW as f32)
    }

    /// Returns the currently open `io_connect_t` data port (`0` if unavailable).
    pub fn data_port(&self) -> u32 {
        self.state.lock().map(|s| s.data_port).unwrap_or(0)
    }

    /// Returns the saved brightness level used to restore the backlight in `lights_up` and
    /// `switch_lights_instantly(true)`.
    pub fn last_brightness_level(&self) -> f32 {
        self.state
            .lock()
            .map(|s| s.last_brightness_level)
            .unwrap_or(0.0)
    }

    /// Returns diagnostic warnings recorded during service discovery/opening.
    pub fn warnings(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|s| s.warnings.clone())
            .unwrap_or_default()
    }

    /// Returns the delay between fade steps.
    pub fn step_interval(&self) -> Duration {
        self.state
            .lock()
            .map(|s| s.step_interval)
            .unwrap_or_else(|_| Duration::from_millis(LMU_FADE_STEP_INTERVAL_MS as u64))
    }

    /// Configures the delay between fade steps (default is `50 ms`).
    pub fn set_step_interval(&self, interval: Duration) {
        if let Ok(mut guard) = self.state.lock() {
            guard.step_interval = interval;
        }
    }

    /// Configures the fade step delay from a `VlcTick` duration.
    pub fn set_step_interval_tick(&self, tick: VlcTick) {
        let ms = ms_from_vlc_tick(tick).max(0) as u64;
        self.set_step_interval(Duration::from_millis(ms));
    }

    /// Sets the keyboard backlight brightness (`0.0..=1.0`), matching `-setBrightness:`.
    pub fn set_brightness(&self, brightness: f32) {
        if let Ok(mut guard) = self.state.lock() {
            guard.set_brightness(brightness);
        }
    }

    /// Reads the current keyboard backlight brightness, matching `-getBrightness`.
    ///
    /// Returns `0.0` if no data port is open, or [`LMU_BRIGHTNESS_READ_ERROR`] (`-1.0`) if the
    /// scalar call fails.
    pub fn get_brightness(&self) -> f32 {
        self.state
            .lock()
            .map(|mut guard| guard.get_brightness())
            .unwrap_or(LMU_BRIGHTNESS_READ_ERROR)
    }

    /// Smoothly turns on the MacBook keyboard backlight, restoring `last_brightness_level`.
    ///
    /// If the user has already turned the backlight on manually (`get_brightness() != 0.0`),
    /// nothing is changed.
    pub fn lights_up(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.lights_up();
        }
    }

    /// Smoothly dims the MacBook keyboard backlight to `0.0`, saving the starting brightness.
    pub fn lights_down(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.lights_down();
        }
    }

    /// Smoothly switches the keyboard backlight on or off on a background thread and returns
    /// immediately (callers may ignore the returned [`JoinHandle`] or join on it).
    pub fn switch_lights_async(&self, on: bool) -> JoinHandle<()> {
        let cloned = self.clone();
        thread::spawn(move || {
            if on {
                cloned.lights_up();
            } else {
                cloned.lights_down();
            }
        })
    }

    /// Instantly switches the keyboard backlight on or off, matching `-switchLightsInstantly:`.
    pub fn switch_lights_instantly(&self, on: bool) {
        if let Ok(mut guard) = self.state.lock() {
            guard.switch_lights_instantly(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_brightness_conversions() {
        assert_eq!(APPLE_LMU_CONTROLLER_SERVICE, "AppleLMUController");
        assert_eq!(LMU_MAX_BRIGHTNESS_RAW, 0xfff);
        assert_eq!(LmuMethodId::GetSensorReading as u32, 0);
        assert_eq!(LmuMethodId::GetLedBrightness as u32, 1);
        assert_eq!(LmuMethodId::SetLedBrightness as u32, 2);
        assert_eq!(LmuMethodId::SetLedFade as u32, 3);
        assert_eq!(ms_from_vlc_tick(LMU_FADE_STEP_TICK), 50);

        assert_eq!(VLCKeyboardBacklightControl::brightness_to_raw(0.0), 0);
        assert_eq!(
            VLCKeyboardBacklightControl::brightness_to_raw(1.0),
            LMU_MAX_BRIGHTNESS_RAW
        );
        assert_eq!(VLCKeyboardBacklightControl::brightness_to_raw(-0.5), 0);
        assert_eq!(VLCKeyboardBacklightControl::brightness_to_raw(f32::NAN), 0);
        assert_eq!(
            VLCKeyboardBacklightControl::brightness_to_raw(2.5),
            LMU_MAX_BRIGHTNESS_RAW
        );
        assert!(
            (VLCKeyboardBacklightControl::raw_to_brightness(LMU_MAX_BRIGHTNESS_RAW) - 1.0).abs()
                < 1e-6
        );
    }

    #[test]
    fn unavailable_service_logs_warning_and_noops() {
        let ctrl = VLCKeyboardBacklightControl::new();
        assert_eq!(ctrl.data_port(), 0);
        assert_eq!(ctrl.get_brightness(), 0.0);
        assert_eq!(ctrl.last_brightness_level(), 0.0);
        assert_eq!(
            ctrl.warnings(),
            vec![
                "Failed to get an AppleLMUController service, keyboard dimming will not work"
                    .to_string()
            ]
        );

        // Must safely no-op without panicking when data_port == 0.
        ctrl.set_brightness(0.75);
        ctrl.lights_down();
        ctrl.lights_up();
        ctrl.switch_lights_instantly(true);
        ctrl.switch_lights_instantly(false);
    }

    #[test]
    fn fade_down_and_up_and_user_override_guard() {
        let sim = SimulatedLmuBackend::new(SimulatedLmuState {
            raw_brightness: 2048, // ~0.5
            ..SimulatedLmuState::default()
        });
        let sim_state = sim.state();
        let ctrl = VLCKeyboardBacklightControl::with_backend(Box::new(sim));
        ctrl.set_step_interval_tick(0);

        assert_ne!(ctrl.data_port(), 0);
        assert!(ctrl.warnings().is_empty());
        let initial = ctrl.last_brightness_level();
        assert!((initial - (2048.0 / 4095.0)).abs() < 1e-5);

        // Smooth fade down to 0.
        ctrl.lights_down();
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 0);
        assert!((ctrl.last_brightness_level() - initial).abs() < 1e-5);

        // Verify multiple SetLedBrightness steps were issued in descending order.
        let set_calls: Vec<u64> = sim_state
            .lock()
            .unwrap()
            .call_log
            .iter()
            .filter_map(|(id, inputs)| {
                if *id == LmuMethodId::SetLedBrightness {
                    Some(inputs[1])
                } else {
                    None
                }
            })
            .collect();
        assert!(set_calls.len() >= 6);
        assert_eq!(*set_calls.last().unwrap(), 0);

        // Smooth fade back up from 0 to saved level.
        ctrl.lights_up();
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 2048);

        // If user manually turned backlight on (non-zero), lights_up and instant-on must not overwrite it.
        sim_state.lock().unwrap().raw_brightness = 1024;
        ctrl.lights_up();
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 1024);
        ctrl.switch_lights_instantly(true);
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 1024);
    }

    #[test]
    fn instant_switch_async_and_drop_closes_port() {
        let sim = SimulatedLmuBackend::new(SimulatedLmuState {
            raw_brightness: 4095,
            ..SimulatedLmuState::default()
        });
        let sim_state = sim.state();
        let ctrl = VLCKeyboardBacklightControl::with_backend(Box::new(sim));
        ctrl.set_step_interval(Duration::ZERO);
        let opened_port = ctrl.data_port();

        ctrl.switch_lights_instantly(false);
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 0);

        // Async turn on should restore initial brightness (4095).
        ctrl.switch_lights_async(true).join().unwrap();
        assert_eq!(sim_state.lock().unwrap().raw_brightness, 4095);

        // Dropping the controller closes the IOKit data port via IOServiceClose.
        drop(ctrl);
        let guard = sim_state.lock().unwrap();
        assert!(guard.open_ports.is_empty());
        assert_eq!(guard.closed_ports, vec![opened_port]);
    }

    #[test]
    fn scalar_call_failure_returns_negative_one_on_read() {
        let sim = SimulatedLmuBackend::new(SimulatedLmuState {
            call_fails: true,
            ..SimulatedLmuState::default()
        });
        let ctrl = VLCKeyboardBacklightControl::with_backend(Box::new(sim));
        assert_ne!(ctrl.data_port(), 0);
        assert_eq!(ctrl.get_brightness(), LMU_BRIGHTNESS_READ_ERROR);
        assert_eq!(ctrl.last_brightness_level(), LMU_BRIGHTNESS_READ_ERROR);
        // Set brightness fails silently as upstream `if (kr != KERN_SUCCESS) return;`
        ctrl.set_brightness(0.5);
    }
}
