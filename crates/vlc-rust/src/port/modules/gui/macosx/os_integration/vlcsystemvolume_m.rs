//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/VLCSystemVolume.m`
//! (with public interface constants from `VLCSystemVolume.h`).
//!
//! Copyright (C) 2003-2020 VLC authors and VideoLAN
//!
//! Authors:
//! - Jon Lech Johansen <jon-vl@nanocrew.net>
//! - Felix Paul Kühne <fkuehne at videolan dot org>
//! - Marvin Scholz <epirat07 at gmail dot com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later) / compatible with MediaStrike's pure-Rust VLC port.

use std::collections::HashMap;

use crate::prelude::*;

/// CoreAudio device/object identifier (`AudioObjectID` / `AudioDeviceID`).
pub type AudioDeviceId = u32;

/// Sentinel returned when no valid CoreAudio object or device is available (`kAudioObjectUnknown`).
pub const K_AUDIO_OBJECT_UNKNOWN: AudioDeviceId = 0;

/// Root CoreAudio system object (`kAudioObjectSystemObject`).
pub const K_AUDIO_OBJECT_SYSTEM_OBJECT: AudioDeviceId = 1;

/// Master/main element index (`kAudioObjectPropertyElementMaster`).
pub const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER: u32 = 0;

/// Output scope FourCC (`kAudioObjectPropertyScopeOutput` = `'outp'`).
pub const K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT: u32 = u32::from_be_bytes(*b"outp");

/// Default output device selector FourCC (`kAudioHardwarePropertyDefaultOutputDevice` = `'dOut'`).
pub const K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE: u32 = u32::from_be_bytes(*b"dOut");

/// Virtual main volume selector FourCC (`kAudioHardwareServiceDeviceProperty_VirtualMainVolume` = `'vmvc'`).
pub const K_AUDIO_HARDWARE_SERVICE_DEVICE_PROPERTY_VIRTUAL_MAIN_VOLUME: u32 =
    u32::from_be_bytes(*b"vmvc");

/// Constant to increase the system volume by the default OS step (`+1/16`, `kVLCSystemVolumeIncreaseDefault`).
pub const K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT: f32 = 0.0625;

/// Constant to decrease the system volume by the default OS step (`-1/16`, `kVLCSystemVolumeDecreaseDefault`).
pub const K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT: f32 = -0.0625;

/// Minimum normalized system volume.
pub const VLC_SYSTEM_VOLUME_MIN: f32 = 0.0;

/// Maximum normalized system volume.
pub const VLC_SYSTEM_VOLUME_MAX: f32 = 1.0;

/// CoreAudio property address (`AudioObjectPropertyAddress`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioObjectPropertyAddress {
    pub selector: u32,
    pub scope: u32,
    pub element: u32,
}

impl AudioObjectPropertyAddress {
    pub const fn new(selector: u32, scope: u32, element: u32) -> Self {
        Self {
            selector,
            scope,
            element,
        }
    }

    /// Returns the selector as a [`VlcFourcc`] using little-endian byte order for display/inspection.
    pub const fn selector_fourcc(&self) -> VlcFourcc {
        VlcFourcc::from_bytes(self.selector.to_be_bytes())
    }
}

/// Static property address for querying/setting virtual main output volume (`virtualMasterPropertyAddress`).
pub const VIRTUAL_MASTER_PROPERTY_ADDRESS: AudioObjectPropertyAddress =
    AudioObjectPropertyAddress {
        selector: K_AUDIO_HARDWARE_SERVICE_DEVICE_PROPERTY_VIRTUAL_MAIN_VOLUME,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER,
    };

/// Static property address for querying the default output audio device (`defaultDevicePropertyAddress`).
pub const DEFAULT_DEVICE_PROPERTY_ADDRESS: AudioObjectPropertyAddress =
    AudioObjectPropertyAddress {
        selector: K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
        scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER,
    };

/// Safe pure-Rust abstraction over CoreAudio `AudioObject*` property accessors.
pub trait AudioObjectBackend {
    fn has_property(&self, object_id: AudioDeviceId, address: &AudioObjectPropertyAddress) -> bool;

    fn is_property_settable(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<bool>;

    fn get_device_id_property(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<AudioDeviceId>;

    fn get_float32_property(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<f32>;

    fn set_float32_property(
        &mut self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
        value: f32,
    ) -> VlcResult<()>;
}

/// Stored property value inside [`InMemoryAudioBackend`].
#[derive(Debug, Clone, PartialEq)]
pub struct AudioPropertyEntry {
    pub value: VlcValue,
    pub settable: bool,
}

/// In-memory CoreAudio property backend for deterministic pure-Rust execution and testing.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAudioBackend {
    properties: HashMap<(AudioDeviceId, AudioObjectPropertyAddress), AudioPropertyEntry>,
}

impl InMemoryAudioBackend {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a backend configured with a single default output device and initial volume.
    pub fn with_default_device(
        device_id: AudioDeviceId,
        initial_volume: f32,
        volume_settable: bool,
    ) -> Self {
        let mut backend = Self::new();
        backend.set_default_output_device(device_id);
        backend.set_device_virtual_master_volume(device_id, initial_volume, volume_settable);
        backend
    }

    pub fn set_default_output_device(&mut self, device_id: AudioDeviceId) {
        self.properties.insert(
            (K_AUDIO_OBJECT_SYSTEM_OBJECT, DEFAULT_DEVICE_PROPERTY_ADDRESS),
            AudioPropertyEntry {
                value: VlcValue::Int(i64::from(device_id)),
                settable: false,
            },
        );
    }

    pub fn clear_default_output_device(&mut self) {
        self.properties
            .remove(&(K_AUDIO_OBJECT_SYSTEM_OBJECT, DEFAULT_DEVICE_PROPERTY_ADDRESS));
    }

    pub fn set_device_virtual_master_volume(
        &mut self,
        device_id: AudioDeviceId,
        volume: f32,
        settable: bool,
    ) {
        self.properties.insert(
            (device_id, VIRTUAL_MASTER_PROPERTY_ADDRESS),
            AudioPropertyEntry {
                value: VlcValue::Float(volume),
                settable,
            },
        );
    }

    pub fn remove_device_virtual_master_volume(&mut self, device_id: AudioDeviceId) {
        self.properties
            .remove(&(device_id, VIRTUAL_MASTER_PROPERTY_ADDRESS));
    }
}

impl AudioObjectBackend for InMemoryAudioBackend {
    fn has_property(&self, object_id: AudioDeviceId, address: &AudioObjectPropertyAddress) -> bool {
        self.properties.contains_key(&(object_id, *address))
    }

    fn is_property_settable(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<bool> {
        self.properties
            .get(&(object_id, *address))
            .map(|entry| entry.settable)
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "property {:?} not found on object {}",
                    address.selector_fourcc(),
                    object_id
                ))
            })
    }

    fn get_device_id_property(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<AudioDeviceId> {
        let entry = self.properties.get(&(object_id, *address)).ok_or_else(|| {
            VlcError::NotFound(format!(
                "device property {:?} not found on object {}",
                address.selector_fourcc(),
                object_id
            ))
        })?;
        match entry.value {
            VlcValue::Int(id) => u32::try_from(id)
                .map_err(|_| VlcError::BadVar),
            _ => Err(VlcError::BadVar),
        }
    }

    fn get_float32_property(
        &self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
    ) -> VlcResult<f32> {
        let entry = self.properties.get(&(object_id, *address)).ok_or_else(|| {
            VlcError::NotFound(format!(
                "float32 property {:?} not found on object {}",
                address.selector_fourcc(),
                object_id
            ))
        })?;
        match entry.value {
            VlcValue::Float(v) => Ok(v),
            _ => Err(VlcError::BadVar),
        }
    }

    fn set_float32_property(
        &mut self,
        object_id: AudioDeviceId,
        address: &AudioObjectPropertyAddress,
        value: f32,
    ) -> VlcResult<()> {
        let entry = self
            .properties
            .get_mut(&(object_id, *address))
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "float32 property {:?} not found on object {}",
                    address.selector_fourcc(),
                    object_id
                ))
            })?;
        if !entry.settable {
            return Err(VlcError::Unsupported(
                "CoreAudio property is not settable".to_string(),
            ));
        }
        entry.value = VlcValue::Float(value);
        Ok(())
    }
}

/// Clips a volume value to `[0.0, 1.0]` matching upstream `VLC_CLIP(newVolume, 0.0, 1.0)`.
#[inline]
pub fn clip_volume(volume: f32) -> f32 {
    if volume.is_nan() {
        VLC_SYSTEM_VOLUME_MIN
    } else {
        volume.clamp(VLC_SYSTEM_VOLUME_MIN, VLC_SYSTEM_VOLUME_MAX)
    }
}

/// Pure-Rust port of the `VLCSystemVolume` helper class.
///
/// Upstream `VLCSystemVolume` provides static class methods operating on CoreAudio;
/// this type exposes both stateless backend-taking helpers and an instance wrapper
/// capturing `VLCSystemVolume_LogErr` diagnostics.
#[derive(Debug, Default)]
pub struct VlcSystemVolume {
    error_logs: Vec<String>,
}

impl VlcSystemVolume {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all logged `VLCSystemVolume_LogErr` error lines emitted so far.
    pub fn error_logs(&self) -> &[String] {
        &self.error_logs
    }

    /// Clears captured error log entries.
    pub fn clear_error_logs(&mut self) {
        self.error_logs.clear();
    }

    fn log_err(&mut self, msg: &str) {
        self.error_logs
            .push(format!("VLCSystemVolume: {msg}"));
    }

    /// Port of `+[VLCSystemVolume defaultOutputDevice]`.
    pub fn default_output_device(backend: &dyn AudioObjectBackend) -> AudioDeviceId {
        if !backend.has_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, &DEFAULT_DEVICE_PROPERTY_ADDRESS) {
            return K_AUDIO_OBJECT_UNKNOWN;
        }

        backend
            .get_device_id_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, &DEFAULT_DEVICE_PROPERTY_ADDRESS)
            .unwrap_or(K_AUDIO_OBJECT_UNKNOWN)
    }

    /// Port of `+[VLCSystemVolume virtualMasterVolume:forDevice:]`.
    pub fn virtual_master_volume(
        backend: &dyn AudioObjectBackend,
        device: AudioDeviceId,
    ) -> Option<f32> {
        if !backend.has_property(device, &VIRTUAL_MASTER_PROPERTY_ADDRESS) {
            return None;
        }

        backend
            .get_float32_property(device, &VIRTUAL_MASTER_PROPERTY_ADDRESS)
            .ok()
    }

    /// Port of `+[VLCSystemVolume setVirtualMasterVolume:forDevice:]`.
    pub fn set_virtual_master_volume(
        backend: &mut dyn AudioObjectBackend,
        device: AudioDeviceId,
        volume: f32,
    ) -> bool {
        let is_settable = match backend.is_property_settable(device, &VIRTUAL_MASTER_PROPERTY_ADDRESS)
        {
            Ok(settable) => settable,
            Err(_) => return false,
        };

        if !is_settable {
            return false;
        }

        backend
            .set_float32_property(device, &VIRTUAL_MASTER_PROPERTY_ADDRESS, volume)
            .is_ok()
    }

    /// Port of `+[VLCSystemVolume changeSystemVolume:]`.
    ///
    /// Returns `true` on success or `false` on failure while recording the exact
    /// upstream `VLCSystemVolume_LogErr` diagnostic message.
    pub fn change_system_volume(
        &mut self,
        backend: &mut dyn AudioObjectBackend,
        amount: f32,
    ) -> bool {
        let device_id = Self::default_output_device(backend);
        if device_id == K_AUDIO_OBJECT_UNKNOWN {
            self.log_err("Could not adjust system volume, failed to obtain default output device");
            return false;
        }

        let Some(volume) = Self::virtual_master_volume(backend, device_id) else {
            self.log_err("Could not adjust system volume, failed to obtain current volume");
            return false;
        };

        let new_volume = clip_volume(volume + amount);

        if !Self::set_virtual_master_volume(backend, device_id, new_volume) {
            self.log_err("Could not adjust system volume, failed to set new volume");
            return false;
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_property_addresses_match_upstream() {
        assert_eq!(K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT, 0.0625);
        assert_eq!(K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT, -0.0625);
        assert_eq!(
            DEFAULT_DEVICE_PROPERTY_ADDRESS.selector,
            u32::from_be_bytes(*b"dOut")
        );
        assert_eq!(
            VIRTUAL_MASTER_PROPERTY_ADDRESS.selector,
            u32::from_be_bytes(*b"vmvc")
        );
        assert_eq!(
            VIRTUAL_MASTER_PROPERTY_ADDRESS.scope,
            u32::from_be_bytes(*b"outp")
        );
        assert_eq!(
            VIRTUAL_MASTER_PROPERTY_ADDRESS.element,
            K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER
        );
    }

    #[test]
    fn change_system_volume_increases_decreases_and_clips() {
        let mut backend = InMemoryAudioBackend::with_default_device(42, 0.5, true);
        let mut sys_vol = VlcSystemVolume::new();

        assert!(sys_vol.change_system_volume(&mut backend, K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT));
        assert_eq!(
            VlcSystemVolume::virtual_master_volume(&backend, 42),
            Some(0.5625)
        );

        assert!(sys_vol.change_system_volume(&mut backend, 1.0));
        assert_eq!(
            VlcSystemVolume::virtual_master_volume(&backend, 42),
            Some(1.0)
        );

        assert!(sys_vol.change_system_volume(&mut backend, -2.0));
        assert_eq!(
            VlcSystemVolume::virtual_master_volume(&backend, 42),
            Some(0.0)
        );
        assert!(sys_vol.error_logs().is_empty());
    }

    #[test]
    fn missing_device_or_volume_property_logs_expected_errors() {
        let mut backend = InMemoryAudioBackend::new();
        let mut sys_vol = VlcSystemVolume::new();

        assert!(!sys_vol.change_system_volume(&mut backend, K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT));
        assert_eq!(
            sys_vol.error_logs(),
            &["VLCSystemVolume: Could not adjust system volume, failed to obtain default output device"]
        );

        sys_vol.clear_error_logs();
        backend.set_default_output_device(7);
        assert!(!sys_vol.change_system_volume(&mut backend, K_VLC_SYSTEM_VOLUME_DECREASE_DEFAULT));
        assert_eq!(
            sys_vol.error_logs(),
            &["VLCSystemVolume: Could not adjust system volume, failed to obtain current volume"]
        );
    }

    #[test]
    fn non_settable_volume_property_fails_without_mutating_volume() {
        let mut backend = InMemoryAudioBackend::with_default_device(9, 0.375, false);
        let mut sys_vol = VlcSystemVolume::new();

        assert!(!sys_vol.change_system_volume(&mut backend, K_VLC_SYSTEM_VOLUME_INCREASE_DEFAULT));
        assert_eq!(
            VlcSystemVolume::virtual_master_volume(&backend, 9),
            Some(0.375)
        );
        assert_eq!(
            sys_vol.error_logs(),
            &["VLCSystemVolume: Could not adjust system volume, failed to set new volume"]
        );
    }
}
