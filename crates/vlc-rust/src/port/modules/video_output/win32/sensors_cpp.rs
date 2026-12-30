//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/sensors.cpp`.
//!
//! Windows 3D inclinometer sensor integration for viewpoint tracking.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/win32/sensors.cpp`
//! - Copyright (C) 2017 Steve Lhomme, VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Default vertical field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Win32 `PROPVARIANT` tag for empty value (`VT_EMPTY`).
pub const VT_EMPTY: u16 = 0;

/// Win32 `PROPVARIANT` tag for 32-bit IEEE float (`VT_R4`).
pub const VT_R4: u16 = 4;

/// Windows sensor operational state (`SensorState` in `sensorsapi.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SensorState {
    Ready = 0,
    #[default]
    NotAvailable = 1,
    NoData = 2,
    Initializing = 3,
    AccessDenied = 4,
    Error = 5,
}

impl SensorState {
    /// Minimum sensor state constant (`SENSOR_STATE_MIN`).
    pub const MIN: Self = Self::Ready;
}

/// Windows sensor category identifiers used by this module.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SensorType {
    /// 3-axis inclinometer (`SENSOR_TYPE_INCLINOMETER_3D`).
    Inclinometer3D,
}

/// Windows sensor property / data keys used for 3D tilt reporting (`sensors.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SensorDataType {
    /// Pitch angle around X axis in degrees (`SENSOR_DATA_TYPE_TILT_X_DEGREES`).
    TiltXDegrees,
    /// Roll angle around Y axis in degrees (`SENSOR_DATA_TYPE_TILT_Y_DEGREES`).
    TiltYDegrees,
    /// Yaw angle around Z axis in degrees (`SENSOR_DATA_TYPE_TILT_Z_DEGREES`).
    TiltZDegrees,
}

/// Safe representation of Win32 `PROPVARIANT` values used by sensor reports.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub enum PropVariant {
    #[default]
    Empty,
    R4(f32),
}

impl PropVariant {
    /// Equivalent to `PropVariantInit`.
    pub fn init() -> Self {
        Self::Empty
    }

    /// Equivalent to `PropVariantClear`.
    pub fn clear(&mut self) {
        *self = Self::Empty;
    }

    /// Returns the Win32 `VARTYPE` tag (`pvRot.vt`).
    pub const fn vt(&self) -> u16 {
        match self {
            Self::Empty => VT_EMPTY,
            Self::R4(_) => VT_R4,
        }
    }

    /// Returns `Some(f32)` when `vt() == VT_R4`.
    pub const fn as_r4(&self) -> Option<f32> {
        match self {
            Self::R4(v) => Some(*v),
            Self::Empty => None,
        }
    }
}

/// Viewpoint orientation in degrees (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl VlcViewpoint {
    /// Initializes a viewpoint to origin orientation and default field of view.
    pub fn init(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.0;
        self.roll = 0.0;
        self.fov = FIELD_OF_VIEW_DEGREES_DEFAULT;
    }

    /// Populates the viewpoint angles from Euler degrees (`vlc_viewpoint_from_euler`).
    pub fn from_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.roll = roll;
    }
}

/// Initializes a `VlcViewpoint` (`vlc_viewpoint_init`).
pub fn vlc_viewpoint_init(vp: &mut VlcViewpoint) {
    vp.init();
}

/// Sets Euler orientation on a `VlcViewpoint` (`vlc_viewpoint_from_euler`).
pub fn vlc_viewpoint_from_euler(vp: &mut VlcViewpoint, yaw: f32, pitch: f32, roll: f32) {
    vp.from_euler(yaw, pitch, roll);
}

/// Callback type for `vout_display_owner_t::viewpoint_moved`.
pub type ViewpointMovedCallback = Arc<Mutex<dyn FnMut(&VlcViewpoint) + Send>>;

/// Video output display owner callback holder (`vout_display_owner_t`).
#[derive(Clone, Default)]
pub struct VoutDisplayOwner {
    pub viewpoint_moved: Option<ViewpointMovedCallback>,
}

impl VoutDisplayOwner {
    /// Creates an owner with no callback registered.
    pub fn empty() -> Self {
        Self {
            viewpoint_moved: None,
        }
    }

    /// Creates an owner with a `viewpoint_moved` callback.
    pub fn with_callback<F>(callback: F) -> Self
    where
        F: FnMut(&VlcViewpoint) + Send + 'static,
    {
        Self {
            viewpoint_moved: Some(Arc::new(Mutex::new(callback))),
        }
    }

    /// Dispatches `viewpoint_moved` if registered.
    pub fn notify_viewpoint_moved(&self, vp: &VlcViewpoint) {
        if let Some(cb) = &self.viewpoint_moved {
            if let Ok(mut guard) = cb.lock() {
                guard(vp);
            }
        }
    }
}

/// Diagnostic logger interface mirroring `vlc_logger` / `vlc_debug`.
pub trait VlcLogger {
    fn debug(&mut self, msg: &str);
}

/// No-op logger.
#[derive(Debug, Default)]
pub struct NullLogger;

impl VlcLogger for NullLogger {
    fn debug(&mut self, _msg: &str) {}
}

/// In-memory logger collecting debug messages.
#[derive(Debug, Default)]
pub struct VecLogger {
    pub messages: Vec<String>,
}

impl VlcLogger for VecLogger {
    fn debug(&mut self, msg: &str) {
        self.messages.push(msg.to_string());
    }
}

/// Read-only view of a sensor data report (`ISensorDataReport`).
pub trait SensorDataReport: Send + Sync {
    fn get_sensor_value(&self, key: SensorDataType) -> VlcResult<PropVariant>;
}

/// Event sink interface for Windows sensor callbacks (`ISensorEvents`).
pub trait SensorEvents: Send {
    fn on_state_changed(&mut self, sensor_id: &str, state: SensorState) -> VlcResult<()>;
    fn on_data_updated(&mut self, report: &dyn SensorDataReport) -> VlcResult<()>;
    fn on_event(&mut self, event_id: &str) -> VlcResult<()>;
    fn on_leave(&mut self, sensor_id: &str) -> VlcResult<()>;
}

/// Individual sensor device abstraction (`ISensor`).
pub trait Sensor: Send {
    fn id(&self) -> &str;
    fn get_state(&self) -> VlcResult<SensorState>;
    fn get_property(&self, key: SensorDataType) -> VlcResult<PropVariant>;
    fn set_event_sink(&mut self, sink: Option<Arc<Mutex<dyn SensorEvents + Send>>>) -> VlcResult<()>;
}

/// Enumerable collection of sensors (`ISensorCollection`).
pub trait SensorCollection: Send {
    fn get_count(&self) -> usize;
    fn get_at(&self, index: usize) -> VlcResult<Arc<Mutex<dyn Sensor + Send>>>;
}

/// Sensor manager entry point (`ISensorManager`).
pub trait SensorManager {
    fn get_sensors_by_type(&self, sensor_type: SensorType) -> VlcResult<Box<dyn SensorCollection>>;
    fn request_permissions(
        &mut self,
        hwnd: usize,
        sensors: &dyn SensorCollection,
        modal: bool,
    ) -> VlcResult<()>;
}

/// Receives inclinometer updates and forwards viewpoint deltas to `VoutDisplayOwner`.
///
/// Mirrors C++ `class SensorReceiver : public ISensorEvents`.
pub struct SensorReceiver {
    owner: VoutDisplayOwner,
    current_pos: VlcViewpoint,
}

impl SensorReceiver {
    /// Creates a new receiver initialized at `init_viewpoint`.
    pub fn new(owner: VoutDisplayOwner, init_viewpoint: VlcViewpoint) -> Self {
        Self {
            owner,
            current_pos: init_viewpoint,
        }
    }

    /// Returns the most recently tracked sensor orientation.
    pub fn current_pos(&self) -> VlcViewpoint {
        self.current_pos
    }
}

impl SensorEvents for SensorReceiver {
    fn on_state_changed(&mut self, _sensor_id: &str, _state: SensorState) -> VlcResult<()> {
        Ok(())
    }

    fn on_data_updated(&mut self, report: &dyn SensorDataReport) -> VlcResult<()> {
        let old_pos = self.current_pos;

        if let Ok(pv_rot) = report.get_sensor_value(SensorDataType::TiltXDegrees) {
            if pv_rot.vt() == VT_R4 {
                if let Some(val) = pv_rot.as_r4() {
                    self.current_pos.pitch = val;
                }
            }
        }
        if let Ok(pv_rot) = report.get_sensor_value(SensorDataType::TiltYDegrees) {
            if pv_rot.vt() == VT_R4 {
                if let Some(val) = pv_rot.as_r4() {
                    self.current_pos.roll = val;
                }
            }
        }
        if let Ok(pv_rot) = report.get_sensor_value(SensorDataType::TiltZDegrees) {
            if pv_rot.vt() == VT_R4 {
                if let Some(val) = pv_rot.as_r4() {
                    self.current_pos.yaw = val;
                }
            }
        }

        let mut vp = VlcViewpoint::default();
        vp.fov = 0.0;
        vlc_viewpoint_from_euler(
            &mut vp,
            old_pos.yaw - self.current_pos.yaw,
            old_pos.pitch - self.current_pos.pitch,
            old_pos.roll - self.current_pos.roll,
        );
        self.owner.notify_viewpoint_moved(&vp);
        Ok(())
    }

    fn on_event(&mut self, _event_id: &str) -> VlcResult<()> {
        Ok(())
    }

    fn on_leave(&mut self, _sensor_id: &str) -> VlcResult<()> {
        Ok(())
    }
}

/// In-memory sensor data report implementation.
#[derive(Debug, Clone, Default)]
pub struct MemorySensorDataReport {
    values: HashMap<SensorDataType, PropVariant>,
}

impl MemorySensorDataReport {
    /// Creates an empty data report.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a report populated with 3-axis tilt angles in degrees.
    pub fn from_tilt(pitch_x: f32, roll_y: f32, yaw_z: f32) -> Self {
        let mut report = Self::new();
        report.set_value(SensorDataType::TiltXDegrees, PropVariant::R4(pitch_x));
        report.set_value(SensorDataType::TiltYDegrees, PropVariant::R4(roll_y));
        report.set_value(SensorDataType::TiltZDegrees, PropVariant::R4(yaw_z));
        report
    }

    /// Sets or overrides a sensor data property.
    pub fn set_value(&mut self, key: SensorDataType, value: PropVariant) {
        self.values.insert(key, value);
    }
}

impl SensorDataReport for MemorySensorDataReport {
    fn get_sensor_value(&self, key: SensorDataType) -> VlcResult<PropVariant> {
        self.values
            .get(&key)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("missing sensor value {key:?}")))
    }
}

/// In-memory sensor device state model.
pub struct VirtualSensor {
    id: String,
    sensor_type: SensorType,
    state: SensorState,
    properties: HashMap<SensorDataType, PropVariant>,
    event_sink: Option<Arc<Mutex<dyn SensorEvents + Send>>>,
}

impl VirtualSensor {
    /// Creates a new virtual sensor with the given ID, type, and initial state.
    pub fn new(id: impl Into<String>, sensor_type: SensorType, state: SensorState) -> Self {
        Self {
            id: id.into(),
            sensor_type,
            state,
            properties: HashMap::new(),
            event_sink: None,
        }
    }

    /// Returns the sensor category.
    pub fn sensor_type(&self) -> SensorType {
        self.sensor_type
    }

    /// Updates the sensor state and notifies any attached sink.
    pub fn set_state(&mut self, state: SensorState) -> VlcResult<()> {
        self.state = state;
        if let Some(sink) = &self.event_sink {
            if let Ok(mut guard) = sink.lock() {
                guard.on_state_changed(&self.id, state)?;
            }
        }
        Ok(())
    }

    /// Sets a sensor property value.
    pub fn set_property(&mut self, key: SensorDataType, value: PropVariant) {
        self.properties.insert(key, value);
    }

    /// Returns whether an event sink is currently attached.
    pub fn has_event_sink(&self) -> bool {
        self.event_sink.is_some()
    }

    /// Dispatches a data report to the attached event sink, if any.
    pub fn push_data_report(&self, report: &dyn SensorDataReport) -> VlcResult<()> {
        if let Some(sink) = &self.event_sink {
            if let Ok(mut guard) = sink.lock() {
                guard.on_data_updated(report)?;
            }
        }
        Ok(())
    }
}

impl Sensor for VirtualSensor {
    fn id(&self) -> &str {
        &self.id
    }

    fn get_state(&self) -> VlcResult<SensorState> {
        Ok(self.state)
    }

    fn get_property(&self, key: SensorDataType) -> VlcResult<PropVariant> {
        self.properties
            .get(&key)
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("missing property {key:?}")))
    }

    fn set_event_sink(&mut self, sink: Option<Arc<Mutex<dyn SensorEvents + Send>>>) -> VlcResult<()> {
        self.event_sink = sink;
        Ok(())
    }
}

/// In-memory collection of sensors.
pub struct VirtualSensorCollection {
    sensors: Vec<Arc<Mutex<dyn Sensor + Send>>>,
}

impl VirtualSensorCollection {
    /// Creates a collection wrapping a list of sensor handles.
    pub fn new(sensors: Vec<Arc<Mutex<dyn Sensor + Send>>>) -> Self {
        Self { sensors }
    }
}

impl SensorCollection for VirtualSensorCollection {
    fn get_count(&self) -> usize {
        self.sensors.len()
    }

    fn get_at(&self, index: usize) -> VlcResult<Arc<Mutex<dyn Sensor + Send>>> {
        self.sensors
            .get(index)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg(format!("sensor index {index} out of bounds")))
    }
}

/// In-memory sensor manager supporting lookup and permission requests.
#[derive(Default)]
pub struct VirtualSensorManager {
    sensors: Vec<Arc<Mutex<VirtualSensor>>>,
    grant_permissions: bool,
    permission_requests: Vec<(usize, bool)>,
}

impl VirtualSensorManager {
    /// Creates a manager configured with whether `request_permissions` grants access.
    pub fn new(grant_permissions: bool) -> Self {
        Self {
            sensors: Vec::new(),
            grant_permissions,
            permission_requests: Vec::new(),
        }
    }

    /// Registers a sensor with this manager.
    pub fn add_sensor(&mut self, sensor: VirtualSensor) -> Arc<Mutex<VirtualSensor>> {
        let handle = Arc::new(Mutex::new(sensor));
        self.sensors.push(handle.clone());
        handle
    }

    /// Returns recorded `(hwnd, modal)` pairs passed to `request_permissions`.
    pub fn permission_requests(&self) -> &[(usize, bool)] {
        &self.permission_requests
    }
}

impl SensorManager for VirtualSensorManager {
    fn get_sensors_by_type(&self, sensor_type: SensorType) -> VlcResult<Box<dyn SensorCollection>> {
        let mut matched: Vec<Arc<Mutex<dyn Sensor + Send>>> = Vec::new();
        for sensor in &self.sensors {
            let Ok(guard) = sensor.lock() else {
                continue;
            };
            if guard.sensor_type() == sensor_type {
                let as_trait: Arc<Mutex<dyn Sensor + Send>> = sensor.clone();
                matched.push(as_trait);
            }
        }
        if matched.is_empty() {
            return Err(VlcError::NotFound(format!(
                "no sensors of type {sensor_type:?}"
            )));
        }
        Ok(Box::new(VirtualSensorCollection::new(matched)))
    }

    fn request_permissions(
        &mut self,
        hwnd: usize,
        sensors: &dyn SensorCollection,
        modal: bool,
    ) -> VlcResult<()> {
        self.permission_requests.push((hwnd, modal));
        if !self.grant_permissions {
            return Err(VlcError::Generic(
                "sensor permissions denied by user".to_string(),
            ));
        }

        for i in 0..sensors.get_count() {
            if let Ok(sensor) = sensors.get_at(i) {
                if let Ok(guard) = sensor.lock() {
                    let target_id = guard.id().to_string();
                    drop(guard);
                    for managed in &self.sensors {
                        if let Ok(mut m_guard) = managed.lock() {
                            if m_guard.id() == target_id && m_guard.state == SensorState::AccessDenied {
                                m_guard.state = SensorState::Ready;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Active sensor hook handle returned by [`hook_windows_sensors`].
pub struct WindowsSensorHook {
    sensor: Arc<Mutex<dyn Sensor + Send>>,
    receiver: Arc<Mutex<SensorReceiver>>,
}

impl WindowsSensorHook {
    /// Returns the hooked sensor handle.
    pub fn sensor(&self) -> &Arc<Mutex<dyn Sensor + Send>> {
        &self.sensor
    }

    /// Returns the attached `SensorReceiver`.
    pub fn receiver(&self) -> &Arc<Mutex<SensorReceiver>> {
        &self.receiver
    }
}

/// Hooks the first available Windows 3D inclinometer sensor (`HookWindowsSensors`).
pub fn hook_windows_sensors(
    logger: &mut dyn VlcLogger,
    manager: &mut dyn SensorManager,
    owner: VoutDisplayOwner,
    hwnd: usize,
) -> Option<WindowsSensorHook> {
    let inclinometers = match manager.get_sensors_by_type(SensorType::Inclinometer3D) {
        Ok(collection) => collection,
        Err(err) => {
            logger.debug(&format!("inclinometer not found. ({err})"));
            return None;
        }
    };

    let count = inclinometers.get_count();
    logger.debug(&format!("Found {count} inclinometer"));

    for i in 0..count {
        let Ok(sensor_arc) = inclinometers.get_at(i) else {
            continue;
        };

        let state = {
            let Ok(sensor) = sensor_arc.lock() else {
                continue;
            };
            match sensor.get_state() {
                Ok(s) => s,
                Err(_) => continue,
            }
        };

        if state == SensorState::AccessDenied
            && manager
                .request_permissions(hwnd, &*inclinometers, true)
                .is_err()
        {
            continue;
        }

        let mut start_viewpoint = VlcViewpoint::default();
        vlc_viewpoint_init(&mut start_viewpoint);

        let receiver = {
            let mut sensor = match sensor_arc.lock() {
                Ok(s) => s,
                Err(_) => continue,
            };

            if let Ok(pv_rot) = sensor.get_property(SensorDataType::TiltXDegrees) {
                if pv_rot.vt() == VT_R4 {
                    if let Some(val) = pv_rot.as_r4() {
                        start_viewpoint.pitch = val;
                    }
                }
            }
            if let Ok(pv_rot) = sensor.get_property(SensorDataType::TiltYDegrees) {
                if pv_rot.vt() == VT_R4 {
                    if let Some(val) = pv_rot.as_r4() {
                        start_viewpoint.roll = val;
                    }
                }
            }
            if let Ok(pv_rot) = sensor.get_property(SensorDataType::TiltZDegrees) {
                if pv_rot.vt() == VT_R4 {
                    if let Some(val) = pv_rot.as_r4() {
                        start_viewpoint.yaw = val;
                    }
                }
            }

            let receiver = Arc::new(Mutex::new(SensorReceiver::new(
                owner.clone(),
                start_viewpoint,
            )));
            let sink: Arc<Mutex<dyn SensorEvents + Send>> = receiver.clone();
            if sensor.set_event_sink(Some(sink)).is_err() {
                continue;
            }
            receiver
        };

        return Some(WindowsSensorHook {
            sensor: sensor_arc,
            receiver,
        });
    }

    None
}

/// Detaches the event sink and releases the hooked Windows sensor (`UnhookWindowsSensors`).
pub fn unhook_windows_sensors(hook: Option<WindowsSensorHook>) {
    let Some(hook) = hook else {
        return;
    };

    if let Ok(mut sensor) = hook.sensor.lock() {
        let _ = sensor.set_event_sink(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewpoint_init_and_from_euler() {
        let mut vp = VlcViewpoint::default();
        vlc_viewpoint_init(&mut vp);
        assert_eq!(vp.yaw, 0.0);
        assert_eq!(vp.pitch, 0.0);
        assert_eq!(vp.roll, 0.0);
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_DEFAULT);

        vlc_viewpoint_from_euler(&mut vp, 15.0, -10.0, 5.0);
        assert_eq!(vp.yaw, 15.0);
        assert_eq!(vp.pitch, -10.0);
        assert_eq!(vp.roll, 5.0);
    }

    #[test]
    fn test_sensor_receiver_delta_calculation() {
        let events = Arc::new(Mutex::new(Vec::<VlcViewpoint>::new()));
        let events_clone = events.clone();
        let owner = VoutDisplayOwner::with_callback(move |vp| {
            events_clone.lock().unwrap().push(*vp);
        });

        let init = VlcViewpoint {
            yaw: 100.0,
            pitch: 20.0,
            roll: -5.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        };
        let mut receiver = SensorReceiver::new(owner, init);

        let report1 = MemorySensorDataReport::from_tilt(25.0, -2.0, 90.0);
        receiver.on_data_updated(&report1).unwrap();

        let mut partial_report = MemorySensorDataReport::new();
        partial_report.set_value(SensorDataType::TiltZDegrees, PropVariant::R4(85.0));
        receiver.on_data_updated(&partial_report).unwrap();

        let recorded = events.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].yaw, 10.0);
        assert_eq!(recorded[0].pitch, -5.0);
        assert_eq!(recorded[0].roll, -3.0);
        assert_eq!(recorded[0].fov, 0.0);

        assert_eq!(recorded[1].yaw, 5.0);
        assert_eq!(recorded[1].pitch, 0.0);
        assert_eq!(recorded[1].roll, 0.0);
        assert_eq!(recorded[1].fov, 0.0);
        assert_eq!(receiver.current_pos().yaw, 85.0);
        assert_eq!(receiver.current_pos().pitch, 25.0);
    }

    #[test]
    fn test_hook_and_unhook_windows_sensors_ready() {
        let mut sensor = VirtualSensor::new(
            "incl-0",
            SensorType::Inclinometer3D,
            SensorState::Ready,
        );
        sensor.set_property(SensorDataType::TiltXDegrees, PropVariant::R4(12.5));
        sensor.set_property(SensorDataType::TiltYDegrees, PropVariant::R4(-3.5));
        sensor.set_property(SensorDataType::TiltZDegrees, PropVariant::R4(45.0));

        let mut manager = VirtualSensorManager::new(true);
        let sensor_handle = manager.add_sensor(sensor);

        let deltas = Arc::new(Mutex::new(Vec::<VlcViewpoint>::new()));
        let deltas_clone = deltas.clone();
        let owner = VoutDisplayOwner::with_callback(move |vp| {
            deltas_clone.lock().unwrap().push(*vp);
        });

        let mut logger = VecLogger::default();
        let hook = hook_windows_sensors(&mut logger, &mut manager, owner, 0x1234)
            .expect("expected inclinometer to hook");

        assert!(logger.messages.iter().any(|m| m.contains("Found 1 inclinometer")));
        {
            let recv = hook.receiver().lock().unwrap();
            assert_eq!(recv.current_pos().pitch, 12.5);
            assert_eq!(recv.current_pos().roll, -3.5);
            assert_eq!(recv.current_pos().yaw, 45.0);
            assert_eq!(recv.current_pos().fov, FIELD_OF_VIEW_DEGREES_DEFAULT);
        }

        let report = MemorySensorDataReport::from_tilt(10.0, -3.5, 40.0);
        sensor_handle.lock().unwrap().push_data_report(&report).unwrap();
        assert_eq!(deltas.lock().unwrap().len(), 1);
        assert_eq!(deltas.lock().unwrap()[0].pitch, 2.5);
        assert_eq!(deltas.lock().unwrap()[0].yaw, 5.0);

        assert!(sensor_handle.lock().unwrap().has_event_sink());
        unhook_windows_sensors(Some(hook));
        assert!(!sensor_handle.lock().unwrap().has_event_sink());
    }

    #[test]
    fn test_hook_windows_sensors_access_denied_requests_permission() {
        let mut manager_grant = VirtualSensorManager::new(true);
        manager_grant.add_sensor(VirtualSensor::new(
            "incl-perm",
            SensorType::Inclinometer3D,
            SensorState::AccessDenied,
        ));

        let mut logger = NullLogger;
        let hook = hook_windows_sensors(&mut logger, &mut manager_grant, VoutDisplayOwner::empty(), 99);
        assert!(hook.is_some());
        assert_eq!(manager_grant.permission_requests(), &[(99, true)]);
        unhook_windows_sensors(hook);

        let mut manager_deny = VirtualSensorManager::new(false);
        manager_deny.add_sensor(VirtualSensor::new(
            "incl-deny",
            SensorType::Inclinometer3D,
            SensorState::AccessDenied,
        ));

        let hook_denied =
            hook_windows_sensors(&mut logger, &mut manager_deny, VoutDisplayOwner::empty(), 77);
        assert!(hook_denied.is_none());
        assert_eq!(manager_deny.permission_requests(), &[(77, true)]);
    }

    #[test]
    fn test_hook_windows_sensors_not_found() {
        let mut manager = VirtualSensorManager::new(true);
        let mut logger = VecLogger::default();

        let hook = hook_windows_sensors(&mut logger, &mut manager, VoutDisplayOwner::empty(), 0);
        assert!(hook.is_none());
        assert_eq!(logger.messages.len(), 1);
        assert!(logger.messages[0].contains("inclinometer not found."));
    }
}
