//! Pure-Rust port of `modules/video_output/vulkan/instance.h` from `videolan/vlc`.
//!
//! Vulkan instance abstraction (`vlc_vk_instance_t`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/vulkan/instance.h`
//! - Copyright (C) 2018 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Null Vulkan handle value (`VK_NULL_HANDLE`).
pub const VK_NULL_HANDLE: u64 = 0;

/// Safe pure-Rust representation of an opaque Vulkan `VkInstance` handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkInstance(pub u64);

impl VkInstance {
    /// Null `VkInstance` handle (`VK_NULL_HANDLE`).
    pub const NULL: Self = Self(VK_NULL_HANDLE);

    /// Wraps a non-zero raw handle identifier into a `VkInstance`.
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying handle identifier.
    pub const fn as_raw(self) -> u64 {
        self.0
    }

    /// Returns `true` if this handle is `VK_NULL_HANDLE`.
    pub const fn is_null(self) -> bool {
        self.0 == VK_NULL_HANDLE
    }
}

/// Safe representation of a resolved Vulkan function entry point (`PFN_vkVoidFunction`).
pub type PfnVkVoidFunction = usize;

/// Safe representation of `PFN_vkGetInstanceProcAddr`.
///
/// Resolves a Vulkan instance-level or global function pointer by name for a
/// given [`VkInstance`].
pub type PfnVkGetInstanceProcAddr = fn(VkInstance, &str) -> Option<PfnVkVoidFunction>;

/// Vulkan instance abstraction (`vlc_vk_instance_t`).
///
/// Bundles a [`VkInstance`] handle together with its instance procedure
/// address resolver (`get_proc_address`).
#[derive(Copy, Clone, Default)]
pub struct VlcVkInstance {
    pub instance: VkInstance,
    pub get_proc_address: Option<PfnVkGetInstanceProcAddr>,
}

impl VlcVkInstance {
    /// Creates an empty / uninitialized `VlcVkInstance`.
    pub const fn null() -> Self {
        Self {
            instance: VkInstance::NULL,
            get_proc_address: None,
        }
    }

    /// Creates a new `VlcVkInstance` from an instance handle and proc resolver.
    pub const fn new(
        instance: VkInstance,
        get_proc_address: Option<PfnVkGetInstanceProcAddr>,
    ) -> Self {
        Self {
            instance,
            get_proc_address,
        }
    }

    /// Returns `true` if both a non-null `VkInstance` and a `get_proc_address`
    /// resolver are present.
    pub const fn is_valid(&self) -> bool {
        !self.instance.is_null() && self.get_proc_address.is_some()
    }

    /// Resolves a Vulkan procedure address using `get_proc_address`.
    pub fn get_proc_addr(&self, name: &str) -> VlcResult<PfnVkVoidFunction> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "Vulkan procedure name cannot be empty".to_owned(),
            ));
        }
        let resolver = self.get_proc_address.ok_or_else(|| {
            VlcError::Unsupported("missing vkGetInstanceProcAddr callback".to_owned())
        })?;
        resolver(self.instance, name)
            .ok_or_else(|| VlcError::NotFound(format!("Vulkan procedure `{name}` not found")))
    }
}

impl fmt::Debug for VlcVkInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkInstance")
            .field("instance", &self.instance)
            .field("has_get_proc_address", &self.get_proc_address.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_get_proc_addr(instance: VkInstance, name: &str) -> Option<PfnVkVoidFunction> {
        match (instance.is_null(), name) {
            (true, "vkEnumerateInstanceVersion") => Some(0x1000),
            (false, "vkDestroyInstance") => Some(0x2000),
            (false, "vkCreateDevice") => Some(0x3000),
            _ => None,
        }
    }

    #[test]
    fn null_and_validity_checks() {
        let empty = VlcVkInstance::null();
        assert!(empty.instance.is_null());
        assert!(!empty.is_valid());
        assert_eq!(empty.instance.as_raw(), VK_NULL_HANDLE);

        let only_handle = VlcVkInstance::new(VkInstance::from_raw(42), None);
        assert!(!only_handle.is_valid());

        let valid = VlcVkInstance::new(VkInstance::from_raw(42), Some(mock_get_proc_addr));
        assert!(valid.is_valid());
        assert_eq!(valid.instance.as_raw(), 42);
    }

    #[test]
    fn proc_addr_resolution_and_errors() {
        let unconfigured = VlcVkInstance::null();
        assert!(matches!(
            unconfigured.get_proc_addr("vkDestroyInstance"),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            unconfigured.get_proc_addr(""),
            Err(VlcError::InvalidArg(_))
        ));

        let global_only = VlcVkInstance::new(VkInstance::NULL, Some(mock_get_proc_addr));
        assert_eq!(
            global_only.get_proc_addr("vkEnumerateInstanceVersion"),
            Ok(0x1000)
        );
        assert!(matches!(
            global_only.get_proc_addr("vkDestroyInstance"),
            Err(VlcError::NotFound(_))
        ));

        let inst = VlcVkInstance::new(VkInstance::from_raw(7), Some(mock_get_proc_addr));
        assert_eq!(inst.get_proc_addr("vkDestroyInstance"), Ok(0x2000));
        assert_eq!(inst.get_proc_addr("vkCreateDevice"), Ok(0x3000));
        assert!(matches!(
            inst.get_proc_addr("vkMissingProc"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn debug_formatting_is_safe_and_descriptive() {
        let inst = VlcVkInstance::new(VkInstance::from_raw(99), Some(mock_get_proc_addr));
        let formatted = format!("{inst:?}");
        assert!(formatted.contains("VlcVkInstance"));
        assert!(formatted.contains("VkInstance(99)"));
        assert!(formatted.contains("has_get_proc_address: true"));
    }
}
