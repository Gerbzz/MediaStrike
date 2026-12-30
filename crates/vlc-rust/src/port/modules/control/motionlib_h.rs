//! Pure-Rust port of `videolan/vlc` `modules/control/motionlib.h`.
//!
//! Upstream provenance:
//! - File: `modules/control/motionlib.h`
//! - Copyright (C) 2012 the VideoLAN team
//! - Author: Pierre Ynard
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares the opaque [`MotionSensors`] (`motion_sensors_t`) handle and the
//! lifecycle/query API (`motion_create`, `motion_destroy`, `motion_get_angle`)
//! for laptop built-in motion sensors reporting orientation angles in the
//! `[-1800, +1800]` range (tenths of a degree, smoothed over a 16-sample moving
//! average).

use std::fmt;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Minimum nominal laptop orientation angle returned by [`motion_get_angle`] (-180.0 deg).
pub const MOTION_ANGLE_MIN: i32 = -1800;

/// Maximum nominal laptop orientation angle returned by [`motion_get_angle`] (+180.0 deg).
pub const MOTION_ANGLE_MAX: i32 = 1800;

/// Number of samples in the circular moving-average filter (`p_oldx[16]`).
pub const MOTION_FILTER_LENGTH: usize = 16;

/// Sysfs paths probed for IBM HDAPS motion sensors.
pub const HDAPS_POSITION_PATH: &str = "/sys/devices/platform/hdaps/position";
pub const HDAPS_CALIBRATE_PATH: &str = "/sys/devices/platform/hdaps/calibrate";

/// Sysfs path probed for Apple Motion Sensor (AMS).
pub const AMS_X_PATH: &str = "/sys/devices/ams/x";

/// Sysfs paths probed for Apple SMC motion sensors.
pub const APPLESMC_POSITION_PATH: &str = "/sys/devices/platform/applesmc.768/position";
pub const APPLESMC_CALIBRATE_PATH: &str = "/sys/devices/platform/applesmc.768/calibrate";

/// Hardware sensor family backing a [`MotionSensors`] handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MotionSensorKind {
    /// IBM/Lenovo ThinkPad Active Protection System (`/sys/devices/platform/hdaps/*`).
    Hdaps,
    /// Apple Motion Sensor (`/sys/devices/ams/x`).
    Ams,
    /// Apple System Management Controller (`/sys/devices/platform/applesmc.768/*`).
    AppleSmc,
    /// Custom or injected backend (for platform adapters or deterministic testing).
    Custom(&'static str),
}

impl fmt::Display for MotionSensorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hdaps => write!(f, "HDAPS"),
            Self::Ams => write!(f, "AMS"),
            Self::AppleSmc => write!(f, "AppleSMC"),
            Self::Custom(name) => write!(f, "{name}"),
        }
    }
}

/// Abstract orientation sensor source sampled by [`motion_get_angle`].
pub trait MotionSensorBackend {
    /// Identifies the underlying motion sensor hardware or adapter.
    fn sensor_kind(&self) -> MotionSensorKind;

    /// Reads an instantaneous unsmoothed orientation sample in tenths of a degree.
    fn read_orientation(&mut self) -> VlcResult<i32>;
}

/// Parses a `(x,y)` coordinate tuple such as `"(512,498)"`, returning `(x, y)`.
pub fn parse_xy_tuple(text: &str) -> VlcResult<(i32, i32)> {
    let trimmed = text.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(|| VlcError::InvalidArg(format!("expected (x,y) tuple, got {trimmed:?}")))?;
    let mut parts = inner.split(',');
    let x_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing x component".to_owned()))?;
    let y_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing y component".to_owned()))?;
    if parts.next().is_some() {
        return Err(VlcError::InvalidArg(format!(
            "unexpected extra component in (x,y) tuple: {trimmed:?}"
        )));
    }
    let x = x_str
        .trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid x integer: {e}")))?;
    let y = y_str
        .trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid y integer: {e}")))?;
    Ok((x, y))
}

/// Parses a `(x,y,z)` coordinate triple such as `"(12,-4,250)"`, returning `(x, y, z)`.
pub fn parse_xyz_triple(text: &str) -> VlcResult<(i32, i32, i32)> {
    let trimmed = text.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(|| VlcError::InvalidArg(format!("expected (x,y,z) triple, got {trimmed:?}")))?;
    let mut parts = inner.split(',');
    let x_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing x component".to_owned()))?;
    let y_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing y component".to_owned()))?;
    let z_str = parts
        .next()
        .ok_or_else(|| VlcError::InvalidArg("missing z component".to_owned()))?;
    if parts.next().is_some() {
        return Err(VlcError::InvalidArg(format!(
            "unexpected extra component in (x,y,z) triple: {trimmed:?}"
        )));
    }
    let x = x_str
        .trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid x integer: {e}")))?;
    let y = y_str
        .trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid y integer: {e}")))?;
    let z = z_str
        .trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid z integer: {e}")))?;
    Ok((x, y, z))
}

/// Parses a single signed integer reading such as `"-14"`.
pub fn parse_single_axis(text: &str) -> VlcResult<i32> {
    text.trim()
        .parse::<i32>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid axis integer: {e}")))
}

/// Sysfs-backed motion sensor reader matching VLC's HDAPS / AMS / AppleSMC probe order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysfsMotionBackend {
    kind: MotionSensorKind,
    calibrate_x: i32,
    position_path: String,
}

impl SysfsMotionBackend {
    fn probe_calibrated(
        kind: MotionSensorKind,
        position_path: &str,
        calibrate_path: &str,
    ) -> Option<Self> {
        if !Path::new(position_path).exists() {
            return None;
        }
        let cal_text = fs::read_to_string(calibrate_path).ok()?;
        let calibrate_x = parse_xy_tuple(&cal_text).map(|(x, _)| x).unwrap_or(0);
        Some(Self {
            kind,
            calibrate_x,
            position_path: position_path.to_owned(),
        })
    }

    /// Probes standard Linux sysfs sensor paths (`HDAPS`, then `AMS`, then `AppleSMC`).
    pub fn probe() -> VlcResult<Self> {
        if let Some(backend) = Self::probe_calibrated(
            MotionSensorKind::Hdaps,
            HDAPS_POSITION_PATH,
            HDAPS_CALIBRATE_PATH,
        ) {
            return Ok(backend);
        }

        if Path::new(AMS_X_PATH).exists() {
            return Ok(Self {
                kind: MotionSensorKind::Ams,
                calibrate_x: 0,
                position_path: AMS_X_PATH.to_owned(),
            });
        }

        if let Some(backend) = Self::probe_calibrated(
            MotionSensorKind::AppleSmc,
            APPLESMC_POSITION_PATH,
            APPLESMC_CALIBRATE_PATH,
        ) {
            return Ok(backend);
        }

        Err(VlcError::NotFound("No motion sensor available".to_owned()))
    }

    /// Creates a [`SysfsMotionBackend`] explicitly from a sensor kind, calibration offset, and path.
    pub fn new(
        kind: MotionSensorKind,
        calibrate_x: i32,
        position_path: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            calibrate_x,
            position_path: position_path.into(),
        }
    }

    /// Converts a raw sysfs position payload into an unsmoothed orientation angle.
    pub fn decode_payload(&self, payload: &str) -> VlcResult<i32> {
        match self.kind {
            MotionSensorKind::Hdaps => {
                let (x, _) = parse_xy_tuple(payload)?;
                Ok(x.saturating_sub(self.calibrate_x).saturating_mul(10))
            }
            MotionSensorKind::Ams => {
                let x = parse_single_axis(payload)?;
                Ok(x.saturating_neg().saturating_mul(30))
            }
            MotionSensorKind::AppleSmc => {
                let (x, _, _) = parse_xyz_triple(payload)?;
                Ok(x.saturating_sub(self.calibrate_x).saturating_mul(10))
            }
            MotionSensorKind::Custom(_) => parse_single_axis(payload),
        }
    }

    /// Returns the baseline calibration X offset used for HDAPS / AppleSMC sensors.
    pub const fn calibrate_x(&self) -> i32 {
        self.calibrate_x
    }

    /// Returns the sysfs node path read on each sample.
    pub fn position_path(&self) -> &str {
        &self.position_path
    }
}

impl MotionSensorBackend for SysfsMotionBackend {
    fn sensor_kind(&self) -> MotionSensorKind {
        self.kind
    }

    fn read_orientation(&mut self) -> VlcResult<i32> {
        let payload = fs::read_to_string(&self.position_path)
            .map_err(|e| VlcError::Io(format!("{}: {e}", self.position_path)))?;
        self.decode_payload(&payload)
    }
}

/// Pure-Rust representation of `struct motion_sensors_t` declared in `modules/control/motionlib.h`.
///
/// Maintains the active [`MotionSensorBackend`] and the 16-sample circular
/// moving-average filter state.
pub struct MotionSensors {
    backend: Box<dyn MotionSensorBackend>,
    old_x: [i32; MOTION_FILTER_LENGTH],
    index: usize,
    sum: i64,
}

/// C-header type alias matching `typedef struct motion_sensors_t motion_sensors_t;`.
#[allow(non_camel_case_types)]
pub type motion_sensors_t = MotionSensors;

impl fmt::Debug for MotionSensors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MotionSensors")
            .field("sensor_kind", &self.backend.sensor_kind())
            .field("index", &self.index)
            .field("sum", &self.sum)
            .finish()
    }
}

impl MotionSensors {
    /// Initializes a [`MotionSensors`] instance with an explicit sensor backend.
    pub fn with_backend<B: MotionSensorBackend + 'static>(backend: B) -> Self {
        Self {
            backend: Box::new(backend),
            old_x: [0; MOTION_FILTER_LENGTH],
            index: 0,
            sum: 0,
        }
    }

    /// Returns the active sensor family.
    pub fn sensor_kind(&self) -> MotionSensorKind {
        self.backend.sensor_kind()
    }

    /// Resets the 16-sample circular moving-average buffer to zero.
    pub fn reset_filter(&mut self) {
        self.old_x = [0; MOTION_FILTER_LENGTH];
        self.index = 0;
        self.sum = 0;
    }

    /// Samples the sensor and updates the 16-sample moving average, returning the
    /// smoothed orientation angle (nominally in `[-1800, +1800]`).
    ///
    /// Matches upstream `motion_get_angle`: if reading the underlying sensor fails,
    /// `0` is fed into the filter for that tick.
    pub fn get_angle(&mut self) -> i32 {
        let sample = self.backend.read_orientation().unwrap_or(0);
        let prev = self.old_x[self.index];
        self.sum += i64::from(sample) - i64::from(prev);
        self.old_x[self.index] = sample;
        self.index = (self.index + 1) % MOTION_FILTER_LENGTH;
        (self.sum / MOTION_FILTER_LENGTH as i64) as i32
    }
}

/// Ports `motion_sensors_t *motion_create( vlc_object_t *obj )` from `modules/control/motionlib.h`.
///
/// Probes the host sysfs motion sensors and initializes a 16-sample moving-average
/// handle, returning `Err(VlcError::NotFound(_))` when no sensor is available.
pub fn motion_create() -> VlcResult<MotionSensors> {
    let backend = SysfsMotionBackend::probe()?;
    Ok(MotionSensors::with_backend(backend))
}

/// Creates a [`MotionSensors`] handle using a caller-supplied [`MotionSensorBackend`].
pub fn motion_create_with_backend<B: MotionSensorBackend + 'static>(backend: B) -> MotionSensors {
    MotionSensors::with_backend(backend)
}

/// Ports `void motion_destroy( motion_sensors_t *motion )` from `modules/control/motionlib.h`.
pub fn motion_destroy(motion: MotionSensors) {
    drop(motion);
}

/// Ports `int motion_get_angle( motion_sensors_t *motion )` from `modules/control/motionlib.h`.
pub fn motion_get_angle(motion: &mut MotionSensors) -> i32 {
    motion.get_angle()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct SequenceBackend {
        kind: MotionSensorKind,
        samples: VecDeque<VlcResult<i32>>,
    }

    impl SequenceBackend {
        fn new(kind: MotionSensorKind, samples: impl IntoIterator<Item = VlcResult<i32>>) -> Self {
            Self {
                kind,
                samples: samples.into_iter().collect(),
            }
        }
    }

    impl MotionSensorBackend for SequenceBackend {
        fn sensor_kind(&self) -> MotionSensorKind {
            self.kind
        }

        fn read_orientation(&mut self) -> VlcResult<i32> {
            self.samples
                .pop_front()
                .unwrap_or_else(|| Err(VlcError::Eof))
        }
    }

    #[test]
    fn moving_average_converges_and_rolls_over_16_samples() {
        let mut samples = vec![Ok(160); 16];
        samples.extend(std::iter::repeat(Ok(0)).take(16));
        let backend = SequenceBackend::new(MotionSensorKind::Custom("MockTilt"), samples);
        let mut motion = motion_create_with_backend(backend);

        assert_eq!(motion.sensor_kind(), MotionSensorKind::Custom("MockTilt"));
        assert_eq!(motion_get_angle(&mut motion), 10);
        assert_eq!(motion_get_angle(&mut motion), 20);

        let mut peak = 0;
        for _ in 2..16 {
            peak = motion_get_angle(&mut motion);
        }
        assert_eq!(peak, 160);

        let mut last = peak;
        for _ in 0..16 {
            last = motion_get_angle(&mut motion);
        }
        assert_eq!(last, 0);

        motion_destroy(motion);
    }

    #[test]
    fn sysfs_payload_decoding_matches_upstream_formulas() {
        let hdaps = SysfsMotionBackend::new(MotionSensorKind::Hdaps, 500, HDAPS_POSITION_PATH);
        assert_eq!(hdaps.decode_payload("(515,490)\n").unwrap(), 150);

        let ams = SysfsMotionBackend::new(MotionSensorKind::Ams, 0, AMS_X_PATH);
        assert_eq!(ams.decode_payload("-12\n").unwrap(), 360);

        let applesmc =
            SysfsMotionBackend::new(MotionSensorKind::AppleSmc, 10, APPLESMC_POSITION_PATH);
        assert_eq!(applesmc.decode_payload("(-5,0,250)").unwrap(), -150);
    }

    #[test]
    fn failed_backend_reads_feed_zero_into_filter() {
        let backend = SequenceBackend::new(
            MotionSensorKind::Hdaps,
            [Ok(1600), Err(VlcError::Io("read failed".to_owned()))],
        );
        let mut motion = motion_create_with_backend(backend);

        assert_eq!(motion_get_angle(&mut motion), 100);
        assert_eq!(motion_get_angle(&mut motion), 100);
        motion.reset_filter();
        assert_eq!(motion_get_angle(&mut motion), 0);
    }

    #[test]
    fn tuple_and_triple_parsers_reject_malformed_inputs() {
        assert!(parse_xy_tuple("512,498").is_err());
        assert!(parse_xy_tuple("(512)").is_err());
        assert!(parse_xy_tuple("(1,2,3)").is_err());
        assert!(parse_xyz_triple("(1,2)").is_err());
        assert!(parse_xyz_triple("(1,2,abc)").is_err());
        assert_eq!(parse_xyz_triple(" ( -3 , 4 , 5 ) ").unwrap(), (-3, 4, 5));
    }
}
