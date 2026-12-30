//! Pure-Rust port of `videolan/vlc` `modules/codec/vt_utils_native.m`.
//!
//! Upstream provenance: `videolan/vlc` (`modules/codec/vt_utils_native.m`),
//! licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! Exposes [`cvpx_system_has_metal_device`] and platform-neutral Metal device
//! probing abstractions matching the upstream `TARGET_OS_IPHONE`
//! (`MTLCreateSystemDefaultDevice`) vs. macOS (`MTLCopyAllDevices`) behavior.

use crate::prelude::*;

/// Target operating-system family for Metal GPU enumeration, matching the
/// `#if TARGET_OS_IPHONE` compile-time split in `vt_utils_native.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MetalPlatformTarget {
    /// iOS / tvOS / visionOS (`TARGET_OS_IPHONE` branch: `MTLCreateSystemDefaultDevice()`).
    IphoneOs,
    /// macOS (`#else` branch: `MTLCopyAllDevices()`).
    MacOs,
    /// Non-Apple platforms where CoreVideo/Metal frameworks are unavailable.
    NonApple,
}

impl MetalPlatformTarget {
    /// Returns the compile-time host platform classification.
    pub const fn host() -> Self {
        if cfg!(any(target_os = "ios", target_os = "tvos", target_os = "visionos")) {
            Self::IphoneOs
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::NonApple
        }
    }
}

/// Pure-Rust descriptor representing an enumerated `id<MTLDevice>`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MetalDeviceDescriptor {
    /// Unique Metal device registry identifier (`MTLDevice.registryID`).
    pub registry_id: u64,
    /// Human-readable GPU name (`MTLDevice.name`).
    pub name: String,
    /// Whether the GPU is integrated/low-power (`MTLDevice.isLowPower`).
    pub is_low_power: bool,
    /// Whether the GPU is headless (`MTLDevice.isHeadless`).
    pub is_headless: bool,
    /// Whether the GPU is removable/eGPU (`MTLDevice.isRemovable`).
    pub is_removable: bool,
}

impl MetalDeviceDescriptor {
    /// Creates a new Metal device descriptor with sensible defaults.
    pub fn new(registry_id: u64, name: impl Into<String>) -> Self {
        Self {
            registry_id,
            name: name.into(),
            is_low_power: false,
            is_headless: false,
            is_removable: false,
        }
    }
}

/// Safe trait abstracting Apple Metal device discovery (`MTLCreateSystemDefaultDevice`
/// and `MTLCopyAllDevices`) without unsafe Objective-C FFI.
pub trait MetalDeviceProvider {
    /// Platform branch used to select the upstream Metal enumeration strategy.
    fn target_platform(&self) -> MetalPlatformTarget;

    /// Equivalent to `MTLCreateSystemDefaultDevice()` on `TARGET_OS_IPHONE`.
    fn create_system_default_device(&self) -> Option<MetalDeviceDescriptor>;

    /// Equivalent to `MTLCopyAllDevices()` on macOS.
    fn copy_all_devices(&self) -> Vec<MetalDeviceDescriptor>;
}

/// Default pure-Rust host probe.
///
/// In a standalone pure-Rust build without Objective-C Metal framework bindings,
/// no native `id<MTLDevice>` instances are exposed directly, so queries safely
/// report no attached Metal devices.
#[derive(Debug, Copy, Clone, Default)]
pub struct HostMetalDeviceProvider;

impl MetalDeviceProvider for HostMetalDeviceProvider {
    fn target_platform(&self) -> MetalPlatformTarget {
        MetalPlatformTarget::host()
    }

    fn create_system_default_device(&self) -> Option<MetalDeviceDescriptor> {
        None
    }

    fn copy_all_devices(&self) -> Vec<MetalDeviceDescriptor> {
        Vec::new()
    }
}

/// Configurable Metal device provider for deterministic pure-Rust testing and
/// injected platform inventories.
#[derive(Debug, Clone, Default)]
pub struct StaticMetalDeviceProvider {
    /// Optional platform override; defaults to [`MetalPlatformTarget::host()`] when `None`.
    pub platform: Option<MetalPlatformTarget>,
    /// Device returned by [`MetalDeviceProvider::create_system_default_device`].
    pub default_device: Option<MetalDeviceDescriptor>,
    /// Devices returned by [`MetalDeviceProvider::copy_all_devices`].
    pub devices: Vec<MetalDeviceDescriptor>,
}

impl StaticMetalDeviceProvider {
    /// Resolves the active Metal device according to the upstream platform rules,
    /// returning a structured [`VlcError`] when Metal is unsupported or absent.
    pub fn require_metal_device(&self) -> VlcResult<MetalDeviceDescriptor> {
        match self.target_platform() {
            MetalPlatformTarget::IphoneOs => self
                .create_system_default_device()
                .ok_or_else(|| VlcError::NotFound("no default Metal GPU device".into())),
            MetalPlatformTarget::MacOs => self
                .copy_all_devices()
                .into_iter()
                .next()
                .ok_or_else(|| VlcError::NotFound("no Metal GPU devices available".into())),
            MetalPlatformTarget::NonApple => {
                Err(VlcError::Unsupported("Metal is only supported on Apple platforms".into()))
            }
        }
    }
}

impl MetalDeviceProvider for StaticMetalDeviceProvider {
    fn target_platform(&self) -> MetalPlatformTarget {
        self.platform.unwrap_or_else(MetalPlatformTarget::host)
    }

    fn create_system_default_device(&self) -> Option<MetalDeviceDescriptor> {
        self.default_device.clone()
    }

    fn copy_all_devices(&self) -> Vec<MetalDeviceDescriptor> {
        self.devices.clone()
    }
}

/// Checks whether a given [`MetalDeviceProvider`] reports at least one usable
/// Metal GPU device using the exact upstream branching logic from
/// `modules/codec/vt_utils_native.m`.
pub fn cvpx_system_has_metal_device_with<P: MetalDeviceProvider + ?Sized>(provider: &P) -> bool {
    match provider.target_platform() {
        MetalPlatformTarget::IphoneOs => provider.create_system_default_device().is_some(),
        MetalPlatformTarget::MacOs => !provider.copy_all_devices().is_empty(),
        MetalPlatformTarget::NonApple => false,
    }
}

/// Checks whether the current system has at least one Metal GPU device.
///
/// Direct pure-Rust counterpart of `bool cvpx_system_has_metal_device()` in
/// `modules/codec/vt_utils_native.m` / `modules/codec/vt_utils.h`.
pub fn cvpx_system_has_metal_device() -> bool {
    cvpx_system_has_metal_device_with(&HostMetalDeviceProvider)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iphone_branch_uses_system_default_device() {
        let missing = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::IphoneOs),
            default_device: None,
            devices: vec![MetalDeviceDescriptor::new(1, "Ignored Desktop GPU")],
        };
        assert!(!cvpx_system_has_metal_device_with(&missing));

        let present = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::IphoneOs),
            default_device: Some(MetalDeviceDescriptor::new(42, "Apple A17 GPU")),
            devices: Vec::new(),
        };
        assert!(cvpx_system_has_metal_device_with(&present));
    }

    #[test]
    fn macos_branch_uses_copy_all_devices_count() {
        let empty = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::MacOs),
            default_device: Some(MetalDeviceDescriptor::new(7, "Ignored Default")),
            devices: Vec::new(),
        };
        assert!(!cvpx_system_has_metal_device_with(&empty));

        let populated = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::MacOs),
            default_device: None,
            devices: vec![MetalDeviceDescriptor::new(100, "Apple M3 Max")],
        };
        assert!(cvpx_system_has_metal_device_with(&populated));
    }

    #[test]
    fn non_apple_and_host_probe_are_safe() {
        let non_apple = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::NonApple),
            default_device: Some(MetalDeviceDescriptor::new(1, "Mock GPU")),
            devices: vec![MetalDeviceDescriptor::new(2, "Mock GPU 2")],
        };
        assert!(!cvpx_system_has_metal_device_with(&non_apple));

        // Safe pure-Rust host probe must complete deterministically without panicking.
        let _ = cvpx_system_has_metal_device();
    }

    #[test]
    fn require_metal_device_returns_expected_vlc_errors() {
        let non_apple = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::NonApple),
            ..Default::default()
        };
        assert!(matches!(
            non_apple.require_metal_device(),
            Err(VlcError::Unsupported(_))
        ));

        let mac_empty = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::MacOs),
            ..Default::default()
        };
        assert!(matches!(
            mac_empty.require_metal_device(),
            Err(VlcError::NotFound(_))
        ));

        let mac_ok = StaticMetalDeviceProvider {
            platform: Some(MetalPlatformTarget::MacOs),
            devices: vec![MetalDeviceDescriptor::new(9, "Apple M2 Pro")],
            ..Default::default()
        };
        let dev = mac_ok.require_metal_device().expect("expected device");
        assert_eq!(dev.registry_id, 9);
        assert_eq!(dev.name, "Apple M2 Pro");
    }
}
