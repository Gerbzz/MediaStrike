//! Pure-Rust port of `modules/gui/macosx/os-integration/VLCSystemVolume.h` from `videolan/vlc`.
//!
//! Upstream copyright & provenance:
//! - Copyright (C) 2003-2020 VLC authors and VideoLAN
//! - Authors: Jon Lech Johansen, Felix Paul Kühne, Marvin Scholz
//! - Upstream license: GPL-2.0-or-later (project-wide VLC/MediaStrike dual provenance:
//!   LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Provides constants, error-checked volume delta math, a device abstraction trait, and
//! non-instantiable helpers matching the `VLCSystemVolume` Objective-C interface.

use crate::prelude::*;

/// Constant to use with [`VlcSystemVolume::change_system_volume`] (and
/// [`VlcSystemVolume::change_system_volume_on`]) to increase the volume by the default amount
/// (`+1/16` to match macOS step granularity).
///
/// Mirrors `kVLCSystemVolumeIncreaseDefault`.
pub const K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT: f32 = 0.0625;

/// Constant to use with [`VlcSystemVolume::change_system_volume`] (and
/// [`VlcSystemVolume::change_system_volume_on`]) to decrease the volume by the default amount
/// (`-1/16` to match macOS step granularity).
///
/// Mirrors `kVLCSystemVolumeDecreaseDefault`.
pub const K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT: f32 = -0.0625;

/// Minimum normalized virtual master volume (`0.0`).
pub const VLC_SYSTEM_VOLUME_MIN: f32 = 0.0;

/// Maximum normalized virtual master volume (`1.0`).
pub const VLC_SYSTEM_VOLUME_MAX: f32 = 1.0;

/// Abstraction over a system default audio output device supporting virtual master volume
/// inspection and mutation.
///
/// In upstream macOS VLC, `VLCSystemVolume` queries CoreAudio's
/// `kAudioHardwarePropertyDefaultOutputDevice` and
/// `kAudioHardwareServiceDeviceProperty_VirtualMainVolume`. Implement this trait to connect a
/// safe platform audio backend or test fixture.
pub trait SystemVolumeDevice {
    /// Returns `true` if a default audio output device is present and exposes virtual master
    /// volume control.
    fn has_default_output_device(&self) -> bool;

    /// Reads the current normalized volume in `[0.0, 1.0]` for the default output device.
    fn virtual_master_volume(&self) -> VlcResult<f32>;

    /// Updates the normalized volume in `[0.0, 1.0]` for the default output device.
    fn set_virtual_master_volume(&mut self, volume: f32) -> VlcResult<()>;
}

/// Pure-Rust in-memory model of a system audio output device's virtual master volume state.
#[derive(Debug, Clone, PartialEq)]
pub struct VirtualSystemVolumeDevice {
    available: bool,
    settable: bool,
    volume: f32,
}

impl Default for VirtualSystemVolumeDevice {
    fn default() -> Self {
        Self {
            available: true,
            settable: true,
            volume: 0.5,
        }
    }
}

impl VirtualSystemVolumeDevice {
    /// Creates a new virtual output device initialized to `initial_volume` (clamped to `[0.0, 1.0]`).
    pub fn new(initial_volume: f32) -> VlcResult<Self> {
        let clamped = VlcSystemVolume::clamp_volume(initial_volume)?;
        Ok(Self {
            available: true,
            settable: true,
            volume: clamped,
        })
    }

    /// Creates an unavailable device representing `kAudioObjectUnknown`.
    pub const fn unavailable() -> Self {
        Self {
            available: false,
            settable: false,
            volume: 0.0,
        }
    }

    /// Sets whether the virtual master volume property is writable (`AudioObjectIsPropertySettable`).
    pub fn set_writable(&mut self, settable: bool) {
        self.settable = settable;
    }

    /// Returns the current stored volume without mutating state.
    pub const fn current_volume(&self) -> f32 {
        self.volume
    }
}

impl SystemVolumeDevice for VirtualSystemVolumeDevice {
    fn has_default_output_device(&self) -> bool {
        self.available
    }

    fn virtual_master_volume(&self) -> VlcResult<f32> {
        if !self.available {
            return Err(VlcError::NoObj);
        }
        Ok(self.volume)
    }

    fn set_virtual_master_volume(&mut self, volume: f32) -> VlcResult<()> {
        if !self.available {
            return Err(VlcError::NoObj);
        }
        if !self.settable {
            return Err(VlcError::Unsupported(
                "virtual master volume property is not settable".to_owned(),
            ));
        }
        self.volume = VlcSystemVolume::clamp_volume(volume)?;
        Ok(())
    }
}

/// Non-instantiable helper namespace providing methods to manage the system default audio output
/// device volume.
///
/// Mirrors `@interface VLCSystemVolume : NSObject` where `+new` and `-init` are marked
/// `NS_UNAVAILABLE`. Because this enum has no variants, it cannot be instantiated.
pub enum VlcSystemVolume {}

impl VlcSystemVolume {
    /// Default volume increment (`+0.0625`, i.e. `+1/16`).
    pub const INCREASE_DEFAULT: f32 = K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT;

    /// Default volume decrement (`-0.0625`, i.e. `-1/16`).
    pub const DECREASE_DEFAULT: f32 = K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT;

    /// Clamps `volume` to `[VLC_SYSTEM_VOLUME_MIN, VLC_SYSTEM_VOLUME_MAX]`, rejecting `NaN`.
    pub fn clamp_volume(volume: f32) -> VlcResult<f32> {
        if volume.is_nan() {
            return Err(VlcError::InvalidArg(
                "system volume must not be NaN".to_owned(),
            ));
        }
        Ok(volume.clamp(VLC_SYSTEM_VOLUME_MIN, VLC_SYSTEM_VOLUME_MAX))
    }

    /// Computes `current_volume + amount` clamped to `[0.0, 1.0]`, rejecting non-finite inputs.
    pub fn apply_volume_delta(current_volume: f32, amount: f32) -> VlcResult<f32> {
        if !current_volume.is_finite() {
            return Err(VlcError::InvalidArg(
                "current system volume must be finite".to_owned(),
            ));
        }
        if !amount.is_finite() {
            return Err(VlcError::InvalidArg(
                "system volume delta must be finite".to_owned(),
            ));
        }
        Self::clamp_volume(current_volume + amount)
    }

    /// Changes the system volume on `device` by `amount`, returning the resulting clamped volume.
    ///
    /// Mirrors the CoreAudio sequence: check default output device availability, read virtual
    /// master volume, add `amount`, clip to `[0.0, 1.0]`, and write back the new volume.
    pub fn try_change_system_volume_on<D: SystemVolumeDevice>(
        device: &mut D,
        amount: f32,
    ) -> VlcResult<f32> {
        if !device.has_default_output_device() {
            return Err(VlcError::NoObj);
        }
        let current = device.virtual_master_volume()?;
        let new_volume = Self::apply_volume_delta(current, amount)?;
        device.set_virtual_master_volume(new_volume)?;
        Ok(new_volume)
    }

    /// Changes the system volume on `device` by `amount`, returning `true` on success or `false`
    /// on failure.
    ///
    /// Mirrors `+ (BOOL)changeSystemVolume:(Float32)amount` against an explicit
    /// [`SystemVolumeDevice`] backend.
    pub fn change_system_volume_on<D: SystemVolumeDevice>(device: &mut D, amount: f32) -> bool {
        Self::try_change_system_volume_on(device, amount).is_ok()
    }

    /// Changes the system volume by `amount` on the host's default output device.
    ///
    /// In pure safe Rust without CoreAudio FFI bindings, no host `AudioDeviceID` is attached,
    /// so this returns `false` (matching CoreAudio returning `kAudioObjectUnknown` / `NO` when
    /// no default output device can be obtained). Call [`Self::change_system_volume_on`] when
    /// supplying a [`SystemVolumeDevice`] backend.
    pub fn change_system_volume(amount: f32) -> bool {
        if !amount.is_finite() {
            return false;
        }
        let mut no_device = VirtualSystemVolumeDevice::unavailable();
        Self::change_system_volume_on(&mut no_device, amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_step_constants_match_sixteenth_increments() {
        assert_eq!(K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT, 0.0625_f32);
        assert_eq!(K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT, -0.0625_f32);
        assert_eq!(
            VlcSystemVolume::INCREASE_DEFAULT + VlcSystemVolume::DECREASE_DEFAULT,
            0.0_f32
        );
        assert_eq!(K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT * 16.0, 1.0_f32);
    }

    #[test]
    fn volume_changes_clamp_to_unit_interval() {
        let mut dev = VirtualSystemVolumeDevice::new(0.5).expect("valid initial volume");
        assert!(VlcSystemVolume::change_system_volume_on(
            &mut dev,
            K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT
        ));
        assert!((dev.current_volume() - 0.5625).abs() < f32::EPSILON);

        assert!(VlcSystemVolume::change_system_volume_on(&mut dev, 1.0));
        assert_eq!(dev.current_volume(), 1.0);

        assert!(VlcSystemVolume::change_system_volume_on(&mut dev, -2.0));
        assert_eq!(dev.current_volume(), 0.0);
    }

    #[test]
    fn rejects_non_finite_values_and_preserves_state() {
        let mut dev = VirtualSystemVolumeDevice::new(0.4).expect("valid initial volume");
        assert!(!VlcSystemVolume::change_system_volume_on(&mut dev, f32::NAN));
        assert!(!VlcSystemVolume::change_system_volume_on(
            &mut dev,
            f32::INFINITY
        ));
        assert_eq!(dev.current_volume(), 0.4);
        assert!(matches!(
            VlcSystemVolume::clamp_volume(f32::NAN),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn unavailable_or_read_only_device_fails_cleanly() {
        let mut missing = VirtualSystemVolumeDevice::unavailable();
        assert!(!VlcSystemVolume::change_system_volume_on(
            &mut missing,
            K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT
        ));
        assert!(!VlcSystemVolume::change_system_volume(
            K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT
        ));

        let mut ro = VirtualSystemVolumeDevice::new(0.75).expect("valid initial volume");
        ro.set_writable(false);
        assert_eq!(
            VlcSystemVolume::try_change_system_volume_on(
                &mut ro,
                K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT
            ),
            Err(VlcError::Unsupported(
                "virtual master volume property is not settable".to_owned()
            ))
        );
        assert_eq!(ro.current_volume(), 0.75);
    }
}
