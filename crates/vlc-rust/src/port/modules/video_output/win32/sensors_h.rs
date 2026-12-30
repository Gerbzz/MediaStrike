//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/sensors.h`.
//!
//! Upstream provenance:
//! - Path: `modules/video_output/win32/sensors.h`
//! - Copyright © 2017 Steve Lhomme, VideoLabs
//! - Authors: Steve Lhomme <robux4@gmail.com>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! Declares the Windows inclinometer sensor hooking and unhooking interface
//! (`HookWindowsSensors` / `UnhookWindowsSensors`) used by Win32 video output
//! modules to feed device orientation changes into the player viewpoint.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Mirror of upstream header include guard `VLC_WIN32_COMMON_SENSOR_H`.
pub const VLC_WIN32_COMMON_SENSOR_H: bool = true;

/// Default horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Safe opaque Windows window handle (`HWND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

/// Upstream C alias for [`Hwnd`].
pub type HWND = Hwnd;

impl Hwnd {
    /// Null window handle.
    pub const NULL: Self = Self(0);

    /// Creates a new handle from a raw pointer-sized integer value.
    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the underlying integer value.
    pub const fn raw(self) -> usize {
        self.0
    }
}

/// 360-degree camera viewpoint orientation (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::init()
    }
}

impl VlcViewpoint {
    /// Initializes a neutral viewpoint with default field of view (`vlc_viewpoint_init`).
    pub const fn init() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Constructs a viewpoint from Euler angles in degrees with zeroed field of view
    /// (`vlc_viewpoint_from_euler` for delta notifications).
    pub const fn from_euler(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov: 0.0,
        }
    }
}

/// Logger interface corresponding to `struct vlc_logger *`.
pub trait VlcLogger {
    /// Emits a debug diagnostic message (`vlc_debug`).
    fn debug(&mut self, msg: &str);
}

/// No-op logger implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullLogger;

impl VlcLogger for NullLogger {
    fn debug(&mut self, _msg: &str) {}
}

/// In-memory logger collecting debug lines for diagnostics and tests.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct BufferedLogger {
    pub messages: Vec<String>,
}

impl BufferedLogger {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcLogger for BufferedLogger {
    fn debug(&mut self, msg: &str) {
        self.messages.push(msg.to_string());
    }
}

/// Viewpoint change callback signature (`vout_display_owner_t::viewpoint_moved`).
pub type ViewpointMovedCallback = Arc<dyn Fn(&VlcViewpoint) + Send + Sync>;

/// Display owner callback descriptor (`vout_display_owner_t`).
#[derive(Clone, Default)]
pub struct vout_display_owner_t {
    pub viewpoint_moved: Option<ViewpointMovedCallback>,
}

/// Idiomatic alias for [`vout_display_owner_t`].
pub type VoutDisplayOwner = vout_display_owner_t;

impl vout_display_owner_t {
    /// Creates an owner descriptor with a `viewpoint_moved` callback.
    pub fn with_viewpoint_moved<F>(callback: F) -> Self
    where
        F: Fn(&VlcViewpoint) + Send + Sync + 'static,
    {
        Self {
            viewpoint_moved: Some(Arc::new(callback)),
        }
    }

    /// Invokes `viewpoint_moved` if registered.
    pub fn notify_viewpoint_moved(&self, vp: &VlcViewpoint) {
        if let Some(cb) = &self.viewpoint_moved {
            cb(vp);
        }
    }
}

impl fmt::Debug for vout_display_owner_t {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vout_display_owner_t")
            .field("has_viewpoint_moved", &self.viewpoint_moved.is_some())
            .finish()
    }
}

/// Windows Sensor API readiness state (`SensorState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SensorState {
    Ready,
    Initializing,
    NoData,
    AccessDenied,
    #[default]
    NotAvailable,
    Error,
}

/// 3-axis inclinometer reading in degrees (`SENSOR_DATA_TYPE_TILT_{X,Y,Z}_DEGREES`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct InclinometerReading {
    pub tilt_x_degrees: Option<f32>,
    pub tilt_y_degrees: Option<f32>,
    pub tilt_z_degrees: Option<f32>,
}

impl InclinometerReading {
    /// Creates a complete 3-axis reading.
    pub const fn new(tilt_x_degrees: f32, tilt_y_degrees: f32, tilt_z_degrees: f32) -> Self {
        Self {
            tilt_x_degrees: Some(tilt_x_degrees),
            tilt_y_degrees: Some(tilt_y_degrees),
            tilt_z_degrees: Some(tilt_z_degrees),
        }
    }

    /// Applies any present tilt axes onto `viewpoint`.
    pub fn apply_to(&self, viewpoint: &mut VlcViewpoint) {
        if let Some(x) = self.tilt_x_degrees {
            viewpoint.pitch = x;
        }
        if let Some(y) = self.tilt_y_degrees {
            viewpoint.roll = y;
        }
        if let Some(z) = self.tilt_z_degrees {
            viewpoint.yaw = z;
        }
    }
}

/// Stateful event receiver tracking inclinometer updates (`SensorReceiver`).
#[derive(Clone)]
pub struct SensorReceiver {
    owner: vout_display_owner_t,
    current_pos: VlcViewpoint,
    last_state: SensorState,
    detached: bool,
}

impl SensorReceiver {
    /// Creates a receiver initialized with the sensor's starting viewpoint.
    pub fn new(owner: vout_display_owner_t, init_viewpoint: VlcViewpoint) -> Self {
        Self {
            owner,
            current_pos: init_viewpoint,
            last_state: SensorState::Ready,
            detached: false,
        }
    }

    /// Returns the currently tracked viewpoint.
    pub const fn current_pos(&self) -> VlcViewpoint {
        self.current_pos
    }

    /// Returns the most recently observed sensor state.
    pub const fn last_state(&self) -> SensorState {
        self.last_state
    }

    /// Handles a sensor state transition (`ISensorEvents::OnStateChanged`).
    pub fn on_state_changed(&mut self, state: SensorState) {
        self.last_state = state;
    }

    /// Handles an updated inclinometer sample (`ISensorEvents::OnDataUpdated`),
    /// computing the relative Euler delta and notifying `owner.viewpoint_moved`.
    pub fn on_data_updated(&mut self, reading: InclinometerReading) -> VlcViewpoint {
        let old_pos = self.current_pos;
        reading.apply_to(&mut self.current_pos);

        let delta = VlcViewpoint::from_euler(
            old_pos.yaw - self.current_pos.yaw,
            old_pos.pitch - self.current_pos.pitch,
            old_pos.roll - self.current_pos.roll,
        );
        if !self.detached {
            self.owner.notify_viewpoint_moved(&delta);
        }
        delta
    }

    /// Marks the receiver as detached (`ISensorEvents::OnLeave` / unhook).
    pub fn on_leave(&mut self) {
        self.detached = true;
    }
}

impl fmt::Debug for SensorReceiver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SensorReceiver")
            .field("owner", &self.owner)
            .field("current_pos", &self.current_pos)
            .field("last_state", &self.last_state)
            .field("detached", &self.detached)
            .finish()
    }
}

/// Platform sensor device abstraction (`ISensor`) for pure-Rust sensor providers.
pub trait InclinometerDevice {
    /// Queries the current state of the sensor (`ISensor::GetState`).
    fn state(&self) -> VlcResult<SensorState>;

    /// Reads the initial tilt angles (`ISensor::GetProperty`).
    fn initial_reading(&self) -> VlcResult<InclinometerReading>;

    /// Attaches the event sink (`ISensor::SetEventSink`).
    fn set_event_sink(&mut self, active: bool) -> VlcResult<()>;
}

/// Platform sensor manager abstraction (`ISensorManager`).
pub trait SensorProvider {
    /// Returns available 3D inclinometer devices (`GetSensorsByType`).
    fn inclinometers(&mut self) -> VlcResult<Vec<Box<dyn InclinometerDevice>>>;

    /// Requests user permission to access sensors (`RequestPermissions`).
    fn request_permissions(&mut self, hwnd: Hwnd) -> VlcResult<()>;
}

/// Default pure-Rust sensor provider when no Win32 COM SensorManager is attached.
#[derive(Debug, Default, Copy, Clone)]
pub struct UnavailableSensorProvider;

impl SensorProvider for UnavailableSensorProvider {
    fn inclinometers(&mut self) -> VlcResult<Vec<Box<dyn InclinometerDevice>>> {
        Err(VlcError::NotFound("Windows SensorManager unavailable".into()))
    }

    fn request_permissions(&mut self, _hwnd: Hwnd) -> VlcResult<()> {
        Err(VlcError::Unsupported("Windows SensorManager unavailable".into()))
    }
}

/// Opaque handle to an active Windows sensor hook (replaces `void*` in `sensors.h`).
pub struct WindowsSensorHandle {
    hwnd: Hwnd,
    receiver: SensorReceiver,
    device: Option<Box<dyn InclinometerDevice>>,
    hooked: bool,
}

impl WindowsSensorHandle {
    /// Returns the window handle associated with this sensor hook.
    pub const fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Returns `true` if the sensor hook is currently active.
    pub const fn is_hooked(&self) -> bool {
        self.hooked
    }

    /// Returns a shared reference to the underlying [`SensorReceiver`].
    pub const fn receiver(&self) -> &SensorReceiver {
        &self.receiver
    }

    /// Returns a mutable reference to the underlying [`SensorReceiver`].
    pub fn receiver_mut(&mut self) -> &mut SensorReceiver {
        &mut self.receiver
    }

    /// Detaches the event sink and marks the handle unhooked.
    pub fn unhook(&mut self) {
        if !self.hooked {
            return;
        }
        self.hooked = false;
        self.receiver.on_leave();
        if let Some(mut dev) = self.device.take() {
            let _ = dev.set_event_sink(false);
        }
    }
}

impl Drop for WindowsSensorHandle {
    fn drop(&mut self) {
        self.unhook();
    }
}

impl fmt::Debug for WindowsSensorHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowsSensorHandle")
            .field("hwnd", &self.hwnd)
            .field("receiver", &self.receiver)
            .field("hooked", &self.hooked)
            .finish()
    }
}

/// Hooks an available Windows 3D inclinometer using an explicit [`SensorProvider`].
///
/// Mirrors the discovery, permission-prompt, initial-property read, and
/// `SetEventSink` flow of upstream `HookWindowsSensors`.
pub fn hook_windows_sensors_with_provider(
    mut logger: Option<&mut dyn VlcLogger>,
    owner: &vout_display_owner_t,
    hwnd: Hwnd,
    provider: &mut dyn SensorProvider,
) -> Option<WindowsSensorHandle> {
    let devices = match provider.inclinometers() {
        Ok(devs) => devs,
        Err(err) => {
            if let Some(log) = logger.as_deref_mut() {
                log.debug(&format!("inclinometer not found. ({err})"));
            }
            return None;
        }
    };

    if let Some(log) = logger.as_deref_mut() {
        log.debug(&format!("Found {} inclinometer", devices.len()));
    }

    for mut device in devices {
        let state = match device.state() {
            Ok(s) => s,
            Err(_) => continue,
        };

        if state == SensorState::AccessDenied && provider.request_permissions(hwnd).is_err() {
            continue;
        }

        let mut start_viewpoint = VlcViewpoint::init();
        if let Ok(reading) = device.initial_reading() {
            reading.apply_to(&mut start_viewpoint);
        }

        if device.set_event_sink(true).is_err() {
            continue;
        }

        let receiver = SensorReceiver::new(owner.clone(), start_viewpoint);
        return Some(WindowsSensorHandle {
            hwnd,
            receiver,
            device: Some(device),
            hooked: true,
        });
    }

    None
}

/// Port of `void* HookWindowsSensors(struct vlc_logger *, const vout_display_owner_t *, HWND)`.
///
/// Attempts to hook the platform's 3D inclinometer sensor. In pure-Rust builds
/// without a live Win32 COM sensor provider, safely logs unavailability and
/// returns `None` (equivalent to `NULL`).
#[allow(non_snake_case)]
pub fn HookWindowsSensors(
    logger: Option<&mut dyn VlcLogger>,
    owner: &vout_display_owner_t,
    hwnd: Hwnd,
) -> Option<WindowsSensorHandle> {
    let mut provider = UnavailableSensorProvider;
    hook_windows_sensors_with_provider(logger, owner, hwnd, &mut provider)
}

/// Port of `void UnhookWindowsSensors(void*)`.
///
/// Safely detaches and releases the sensor hook, ignoring `None` (`NULL`).
#[allow(non_snake_case)]
pub fn UnhookWindowsSensors(sensor: Option<WindowsSensorHandle>) {
    if let Some(mut handle) = sensor {
        handle.unhook();
    }
}

/// Idiomatic snake_case alias for [`HookWindowsSensors`].
pub fn hook_windows_sensors(
    logger: Option<&mut dyn VlcLogger>,
    owner: &vout_display_owner_t,
    hwnd: Hwnd,
) -> Option<WindowsSensorHandle> {
    HookWindowsSensors(logger, owner, hwnd)
}

/// Idiomatic snake_case alias for [`UnhookWindowsSensors`].
pub fn unhook_windows_sensors(sensor: Option<WindowsSensorHandle>) {
    UnhookWindowsSensors(sensor);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct TestInclinometer {
        state: SensorState,
        reading: InclinometerReading,
        sink_active: Arc<Mutex<bool>>,
    }

    impl InclinometerDevice for TestInclinometer {
        fn state(&self) -> VlcResult<SensorState> {
            Ok(self.state)
        }

        fn initial_reading(&self) -> VlcResult<InclinometerReading> {
            Ok(self.reading)
        }

        fn set_event_sink(&mut self, active: bool) -> VlcResult<()> {
            if let Ok(mut guard) = self.sink_active.lock() {
                *guard = active;
            }
            Ok(())
        }
    }

    struct TestProvider {
        devices: Vec<TestInclinometer>,
        permission_granted: bool,
        permission_requested_for: Option<Hwnd>,
    }

    impl SensorProvider for TestProvider {
        fn inclinometers(&mut self) -> VlcResult<Vec<Box<dyn InclinometerDevice>>> {
            let drained: Vec<Box<dyn InclinometerDevice>> = self
                .devices
                .drain(..)
                .map(|d| Box::new(d) as Box<dyn InclinometerDevice>)
                .collect();
            Ok(drained)
        }

        fn request_permissions(&mut self, hwnd: Hwnd) -> VlcResult<()> {
            self.permission_requested_for = Some(hwnd);
            if self.permission_granted {
                Ok(())
            } else {
                Err(VlcError::Generic("access denied".into()))
            }
        }
    }

    #[test]
    fn default_hook_returns_none_and_logs_safely() {
        let mut logger = BufferedLogger::new();
        let owner = VoutDisplayOwner::default();
        let handle = HookWindowsSensors(Some(&mut logger), &owner, Hwnd::new(0x1234));
        assert!(handle.is_none());
        assert_eq!(logger.messages.len(), 1);
        assert!(logger.messages[0].contains("inclinometer not found"));
        UnhookWindowsSensors(handle);
    }

    #[test]
    fn hook_requests_permission_and_dispatches_euler_deltas() {
        let sink_active = Arc::new(Mutex::new(false));
        let mut provider = TestProvider {
            devices: vec![TestInclinometer {
                state: SensorState::AccessDenied,
                reading: InclinometerReading::new(10.0, 5.0, 20.0),
                sink_active: Arc::clone(&sink_active),
            }],
            permission_granted: true,
            permission_requested_for: None,
        };

        let deltas = Arc::new(Mutex::new(Vec::<VlcViewpoint>::new()));
        let deltas_clone = Arc::clone(&deltas);
        let owner = vout_display_owner_t::with_viewpoint_moved(move |vp| {
            if let Ok(mut list) = deltas_clone.lock() {
                list.push(*vp);
            }
        });

        let mut logger = BufferedLogger::new();
        let hwnd = Hwnd::new(42);
        let mut handle =
            hook_windows_sensors_with_provider(Some(&mut logger), &owner, hwnd, &mut provider)
                .expect("expected sensor handle when permission is granted");

        assert_eq!(provider.permission_requested_for, Some(hwnd));
        assert!(*sink_active.lock().unwrap());
        assert_eq!(handle.hwnd(), hwnd);
        assert!(handle.is_hooked());
        assert_eq!(
            handle.receiver().current_pos(),
            VlcViewpoint {
                pitch: 10.0,
                roll: 5.0,
                yaw: 20.0,
                fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
            }
        );

        let delta = handle
            .receiver_mut()
            .on_data_updated(InclinometerReading::new(12.5, 3.0, 25.0));
        assert_eq!(delta, VlcViewpoint::from_euler(-5.0, -2.5, 2.0));
        let recorded = deltas.lock().unwrap();
        assert_eq!(recorded.as_slice(), &[delta]);
        drop(recorded);

        UnhookWindowsSensors(Some(handle));
        assert!(!*sink_active.lock().unwrap());
    }

    #[test]
    fn permission_denial_prevents_hook() {
        let sink_active = Arc::new(Mutex::new(false));
        let mut provider = TestProvider {
            devices: vec![TestInclinometer {
                state: SensorState::AccessDenied,
                reading: InclinometerReading::default(),
                sink_active: Arc::clone(&sink_active),
            }],
            permission_granted: false,
            permission_requested_for: None,
        };
        let owner = VoutDisplayOwner::default();
        let handle = hook_windows_sensors_with_provider(None, &owner, Hwnd::new(99), &mut provider);
        assert!(handle.is_none());
        assert_eq!(provider.permission_requested_for, Some(Hwnd::new(99)));
        assert!(!*sink_active.lock().unwrap());
    }

    #[test]
    fn viewpoint_and_hwnd_basics() {
        assert!(VLC_WIN32_COMMON_SENSOR_H);
        assert!(Hwnd::NULL.is_null());
        assert_eq!(Hwnd::new(7).raw(), 7);
        assert_eq!(VlcViewpoint::init().fov, FIELD_OF_VIEW_DEGREES_DEFAULT);
    }
}
