//! Pure-Rust port of `videolan/vlc` `modules/control/motionlib.c` (and `motionlib.h`).
//!
//! Laptop built-in motion sensor probing and moving-average orientation filter
//! supporting IBM HDAPS, Apple Motion Sensor (AMS), and Apple SMC (`applesmc.768`).
//!
//! Upstream provenance:
//! - Source: `modules/control/motionlib.c` (Copyright (C) 2006 - 2012 the VideoLAN team;
//!   Authors: Sam Hocevar, Jérôme Decoodt)
//! - License: GPL-2.0-or-later (ported into `vlc-rust` with LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::fs;
use std::path::PathBuf;

use crate::prelude::*;

/// Length of the boxcar moving-average filter (`ARRAY_SIZE(motion->p_oldx)`).
pub const MOTION_FILTER_LENGTH: usize = 16;

/// Sysfs path for IBM HDAPS current position (`(x,y)`).
pub const HDAPS_POSITION_PATH: &str = "/sys/devices/platform/hdaps/position";
/// Sysfs path for IBM HDAPS calibration baseline (`(x,y)`).
pub const HDAPS_CALIBRATE_PATH: &str = "/sys/devices/platform/hdaps/calibrate";

/// Sysfs path for Apple Motion Sensor (AMS) X-axis reading (`x`).
pub const AMS_X_PATH: &str = "/sys/devices/ams/x";

/// Sysfs path for Apple SMC current position (`(x,y,z)`).
pub const APPLESMC_POSITION_PATH: &str = "/sys/devices/platform/applesmc.768/position";
/// Sysfs path for Apple SMC calibration baseline (`(x,y)`).
pub const APPLESMC_CALIBRATE_PATH: &str = "/sys/devices/platform/applesmc.768/calibrate";

/// Detected hardware motion sensor backend.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MotionSensor {
    /// IBM/Lenovo ThinkPad Hard Drive Active Protection System (`hdaps`).
    Hdaps,
    /// PowerBook/iBook Apple Motion Sensor (`ams`).
    Ams,
    /// Intel MacBook Apple System Management Controller (`applesmc.768`).
    Applesmc,
}

/// Configurable sysfs file paths probed when initializing [`MotionSensors`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MotionSensorPaths {
    pub hdaps_position: PathBuf,
    pub hdaps_calibrate: PathBuf,
    pub ams_x: PathBuf,
    pub applesmc_position: PathBuf,
    pub applesmc_calibrate: PathBuf,
}

impl Default for MotionSensorPaths {
    fn default() -> Self {
        Self {
            hdaps_position: PathBuf::from(HDAPS_POSITION_PATH),
            hdaps_calibrate: PathBuf::from(HDAPS_CALIBRATE_PATH),
            ams_x: PathBuf::from(AMS_X_PATH),
            applesmc_position: PathBuf::from(APPLESMC_POSITION_PATH),
            applesmc_calibrate: PathBuf::from(APPLESMC_CALIBRATE_PATH),
        }
    }
}

/// State for reading and smoothing laptop motion sensor orientation (`motion_sensors_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MotionSensors {
    sensor: MotionSensor,
    calibrate: i32,
    oldx: [i32; MOTION_FILTER_LENGTH],
    index: usize,
    sum: i32,
    position_path: PathBuf,
}

impl MotionSensors {
    /// Probe the default Linux sysfs motion sensor endpoints and initialize filter state.
    pub fn create() -> VlcResult<Self> {
        Self::create_with_paths(MotionSensorPaths::default())
    }

    /// Probe motion sensor endpoints using explicit paths (useful for testing or custom sysfs mounts).
    pub fn create_with_paths(paths: MotionSensorPaths) -> VlcResult<Self> {
        if fs::File::open(&paths.hdaps_position).is_ok() {
            if let Ok(cal_str) = fs::read_to_string(&paths.hdaps_calibrate) {
                let calibrate = parse_pair(&cal_str).map(|(x, _)| x).unwrap_or(0);
                return Ok(Self {
                    sensor: MotionSensor::Hdaps,
                    calibrate,
                    oldx: [0; MOTION_FILTER_LENGTH],
                    index: 0,
                    sum: 0,
                    position_path: paths.hdaps_position,
                });
            }
        }

        if fs::File::open(&paths.ams_x).is_ok() {
            return Ok(Self {
                sensor: MotionSensor::Ams,
                calibrate: 0,
                oldx: [0; MOTION_FILTER_LENGTH],
                index: 0,
                sum: 0,
                position_path: paths.ams_x,
            });
        }

        if fs::File::open(&paths.applesmc_position).is_ok() {
            if let Ok(cal_str) = fs::read_to_string(&paths.applesmc_calibrate) {
                let calibrate = parse_pair(&cal_str).map(|(x, _)| x).unwrap_or(0);
                return Ok(Self {
                    sensor: MotionSensor::Applesmc,
                    calibrate,
                    oldx: [0; MOTION_FILTER_LENGTH],
                    index: 0,
                    sum: 0,
                    position_path: paths.applesmc_position,
                });
            }
        }

        Err(VlcError::NotFound("No motion sensor available".to_string()))
    }

    /// Active sensor backend selected during creation.
    pub fn sensor(&self) -> MotionSensor {
        self.sensor
    }

    /// Calibration X offset read during initialization (`0` for AMS or unparseable calibrate files).
    pub fn calibrate(&self) -> i32 {
        self.calibrate
    }

    /// Read raw instantaneous laptop orientation, nominally in range `-1800 / +1800`
    /// (`GetOrientation` in `motionlib.c`). Returns `0` on I/O or parse failure.
    pub fn get_orientation(&self) -> i32 {
        let Ok(content) = fs::read_to_string(&self.position_path) else {
            return 0;
        };

        match self.sensor {
            MotionSensor::Hdaps => match parse_pair(&content) {
                Some((x, _y)) => x.wrapping_sub(self.calibrate).wrapping_mul(10),
                None => 0,
            },
            MotionSensor::Ams => match parse_single(&content) {
                Some(x) => x.wrapping_neg().wrapping_mul(30),
                None => 0,
            },
            MotionSensor::Applesmc => match parse_triple(&content) {
                Some((x, _y, _z)) => x.wrapping_sub(self.calibrate).wrapping_mul(10),
                None => 0,
            },
        }
    }

    /// Feed a single raw orientation sample into the 16-tap moving-average filter.
    pub fn apply_filter_sample(&mut self, sample: i32) -> i32 {
        let prev = self.oldx[self.index];
        self.sum = self.sum.wrapping_add(sample.wrapping_sub(prev));
        self.oldx[self.index] = sample;
        self.index = (self.index + 1) % MOTION_FILTER_LENGTH;
        self.sum / (MOTION_FILTER_LENGTH as i32)
    }

    /// Read current orientation and return the 16-sample averaged angle (`motion_get_angle`).
    pub fn get_angle(&mut self) -> i32 {
        let x = self.get_orientation();
        self.apply_filter_sample(x)
    }
}

/// Probe system motion sensors and allocate state (`motion_create` in `motionlib.c`).
pub fn motion_create() -> VlcResult<MotionSensors> {
    MotionSensors::create()
}

/// Release a [`MotionSensors`] instance (`motion_destroy` in `motionlib.c`).
pub fn motion_destroy(motion: MotionSensors) {
    drop(motion);
}

/// Get averaged laptop orientation in range `-1800 / +1800` (`motion_get_angle` in `motionlib.c`).
pub fn motion_get_angle(motion: &mut MotionSensors) -> i32 {
    motion.get_angle()
}

/// Parse `"(%d,%d)"` as used by HDAPS position/calibrate and AppleSMC calibrate files.
pub fn parse_pair(input: &str) -> Option<(i32, i32)> {
    let inner = input.trim().strip_prefix('(')?.split_once(')')?.0;
    let mut parts = inner.split(',');
    let x = parts.next()?.trim().parse::<i32>().ok()?;
    let y = parts.next()?.trim().parse::<i32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((x, y))
}

/// Parse `"%d"` as used by AMS X-axis sysfs files.
pub fn parse_single(input: &str) -> Option<i32> {
    input.split_whitespace().next()?.parse::<i32>().ok()
}

/// Parse `"(%d,%d,%d)"` as used by AppleSMC position files.
pub fn parse_triple(input: &str) -> Option<(i32, i32, i32)> {
    let inner = input.trim().strip_prefix('(')?.split_once(')')?.0;
    let mut parts = inner.split(',');
    let x = parts.next()?.trim().parse::<i32>().ok()?;
    let y = parts.next()?.trim().parse::<i32>().ok()?;
    let z = parts.next()?.trim().parse::<i32>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((x, y, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("vlc_motionlib_{}_{}", std::process::id(), label));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_parse_sensor_formats() {
        assert_eq!(parse_pair("(512, 498)\n"), Some((512, 498)));
        assert_eq!(parse_pair("(-12,34)"), Some((-12, 34)));
        assert_eq!(parse_pair("512,498"), None);
        assert_eq!(parse_pair("(512)"), None);
        assert_eq!(parse_pair("(1,2,3)"), None);

        assert_eq!(parse_single("  -42\n"), Some(-42));
        assert_eq!(parse_single("17 trailing"), Some(17));
        assert_eq!(parse_single("abc"), None);

        assert_eq!(parse_triple("(-10, 20, 300)\n"), Some((-10, 20, 300)));
        assert_eq!(parse_triple("(1,2)"), None);
        assert_eq!(parse_triple("(1,2,3,4)"), None);
    }

    #[test]
    fn test_hdaps_probe_orientation_and_moving_average() {
        let guard = TempDirGuard::new("hdaps");
        let root = guard.path();
        let pos = root.join("hdaps_position");
        let cal = root.join("hdaps_calibrate");
        fs::write(&cal, "(500,500)\n").unwrap();
        fs::write(&pos, "(516,500)\n").unwrap();

        let paths = MotionSensorPaths {
            hdaps_position: pos.clone(),
            hdaps_calibrate: cal,
            ams_x: root.join("missing_ams_x"),
            applesmc_position: root.join("missing_smc_pos"),
            applesmc_calibrate: root.join("missing_smc_cal"),
        };

        let mut motion = MotionSensors::create_with_paths(paths).unwrap();
        assert_eq!(motion.sensor(), MotionSensor::Hdaps);
        assert_eq!(motion.calibrate(), 500);
        assert_eq!(motion.get_orientation(), 160);

        // Ramp across 16 samples: 10, 20, ..., 160.
        for step in 1..=MOTION_FILTER_LENGTH {
            let avg = motion_get_angle(&mut motion);
            assert_eq!(avg, (step as i32) * 10);
        }

        // Next sample drops to 0: sum decreases from 2560 to 2400 -> 150.
        fs::write(&pos, "(500,500)\n").unwrap();
        assert_eq!(motion_get_angle(&mut motion), 150);

        motion_destroy(motion);
    }

    #[test]
    fn test_ams_applesmc_and_not_found() {
        let guard = TempDirGuard::new("ams_smc");
        let root = guard.path();

        // No sensors present -> VlcError::NotFound
        let empty_paths = MotionSensorPaths {
            hdaps_position: root.join("hdaps_pos"),
            hdaps_calibrate: root.join("hdaps_cal"),
            ams_x: root.join("ams_x"),
            applesmc_position: root.join("smc_pos"),
            applesmc_calibrate: root.join("smc_cal"),
        };
        assert!(matches!(
            MotionSensors::create_with_paths(empty_paths.clone()),
            Err(VlcError::NotFound(_))
        ));

        // AppleSMC when HDAPS and AMS absent
        fs::write(&empty_paths.applesmc_calibrate, "(100,200)\n").unwrap();
        fs::write(&empty_paths.applesmc_position, "(115,200,50)\n").unwrap();
        let smc = MotionSensors::create_with_paths(empty_paths.clone()).unwrap();
        assert_eq!(smc.sensor(), MotionSensor::Applesmc);
        assert_eq!(smc.get_orientation(), 150);

        // AMS takes priority over AppleSMC
        fs::write(&empty_paths.ams_x, "-25\n").unwrap();
        let ams = MotionSensors::create_with_paths(empty_paths).unwrap();
        assert_eq!(ams.sensor(), MotionSensor::Ams);
        assert_eq!(ams.get_orientation(), 750);
    }

    #[test]
    fn test_malformed_or_missing_position_returns_zero() {
        let guard = TempDirGuard::new("malformed");
        let root = guard.path();
        let pos = root.join("hdaps_position");
        let cal = root.join("hdaps_calibrate");
        fs::write(&cal, "not-a-pair").unwrap();
        fs::write(&pos, "corrupt").unwrap();

        let paths = MotionSensorPaths {
            hdaps_position: pos.clone(),
            hdaps_calibrate: cal,
            ams_x: root.join("missing_ams_x"),
            applesmc_position: root.join("missing_smc_pos"),
            applesmc_calibrate: root.join("missing_smc_cal"),
        };

        let motion = MotionSensors::create_with_paths(paths).unwrap();
        assert_eq!(motion.calibrate(), 0);
        assert_eq!(motion.get_orientation(), 0);

        fs::remove_file(&pos).unwrap();
        assert_eq!(motion.get_orientation(), 0);
    }
}
