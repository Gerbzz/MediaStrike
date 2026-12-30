//! Vulkan platform-specific surface support for Wayland.
//!
//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/vulkan.c`.
//!
//! Upstream copyright and license provenance:
//! - Copyright © 2020 VideoLabs
//! - Licensed under the GNU Lesser General Public License as published by the
//!   Free Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Vulkan KHR Wayland surface instance extension name
/// (`VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME`).
pub const VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME: &str = "VK_KHR_wayland_surface";

/// Vulkan structure type for `VkWaylandSurfaceCreateInfoKHR`
/// (`VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR`).
pub const VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR: u32 = 1_000_006_000;

/// Vulkan procedure name resolved via `vkGetInstanceProcAddr`.
pub const VK_CREATE_WAYLAND_SURFACE_PROC_NAME: &str = "vkCreateWaylandSurfaceKHR";

/// VLC video output subcategory identifier (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 301;

/// VLC module capability string for Vulkan platform plugins.
pub const VULKAN_PLATFORM_CAPABILITY: &str = "vulkan platform";

/// VLC module capability priority for the Wayland Vulkan platform plugin.
pub const VULKAN_WAYLAND_PRIORITY: i32 = 50;

/// VLC module descriptor metadata (`vlc_module_begin() ... vlc_module_end()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcuts: &'static [&'static str],
}

/// Static module descriptor matching `modules/video_output/wayland/vulkan.c`.
pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: "Vulkan Wayland",
    description: "Wayland platform support for Vulkan",
    subcategory: SUBCAT_VIDEO_VOUT,
    capability: VULKAN_PLATFORM_CAPABILITY,
    priority: VULKAN_WAYLAND_PRIORITY,
    shortcuts: &["vk_wl"],
};

/// VLC window backend type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
    Drm,
    Other(u32),
}

/// Opaque Wayland display and surface handles carried by `vlc_window_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WaylandWindowHandles {
    /// Opaque `struct wl_display *` handle (`window->display.wl`).
    pub display_wl: u64,
    /// Opaque `struct wl_surface *` handle (`window->handle.wl`).
    pub surface_wl: u64,
}

/// Minimal `vlc_window_t` abstraction required by `vulkan.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub wayland: Option<WaylandWindowHandles>,
}

impl VlcWindow {
    /// Creates a Wayland-backed window with the given display and surface handles.
    pub const fn wayland(display_wl: u64, surface_wl: u64) -> Self {
        Self {
            window_type: VlcWindowType::Wayland,
            wayland: Some(WaylandWindowHandles {
                display_wl,
                surface_wl,
            }),
        }
    }

    /// Creates a non-Wayland window of the specified type.
    pub const fn non_wayland(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            wayland: None,
        }
    }
}

/// Opaque Vulkan instance handle (`VkInstance`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkInstanceHandle(pub u64);

/// Opaque Vulkan surface handle (`VkSurfaceKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkSurfaceKhr(pub u64);

/// Vulkan result status subset (`VkResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VkResultCode {
    Success,
    ErrorOutOfHostMemory,
    ErrorOutOfDeviceMemory,
    ErrorInitializationFailed,
    ErrorSurfaceLostKhr,
    Other(i32),
}

impl VkResultCode {
    /// Returns `true` when the Vulkan call returned `VK_SUCCESS`.
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }

    /// Converts from a raw C `VkResult` integer code.
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::Success,
            -1 => Self::ErrorOutOfHostMemory,
            -2 => Self::ErrorOutOfDeviceMemory,
            -3 => Self::ErrorInitializationFailed,
            -1_000_000_000 => Self::ErrorSurfaceLostKhr,
            other => Self::Other(other),
        }
    }

    /// Converts to the raw C `VkResult` integer code.
    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::ErrorOutOfHostMemory => -1,
            Self::ErrorOutOfDeviceMemory => -2,
            Self::ErrorInitializationFailed => -3,
            Self::ErrorSurfaceLostKhr => -1_000_000_000,
            Self::Other(other) => other,
        }
    }
}

/// Safe representation of `VkWaylandSurfaceCreateInfoKHR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VkWaylandSurfaceCreateInfoKhr {
    pub s_type: u32,
    pub flags: u32,
    pub display: u64,
    pub surface: u64,
}

impl VkWaylandSurfaceCreateInfoKhr {
    /// Constructs a `VkWaylandSurfaceCreateInfoKHR` with the standard `sType`.
    pub const fn new(display: u64, surface: u64) -> Self {
        Self {
            s_type: VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR,
            flags: 0,
            display,
            surface,
        }
    }
}

/// Signature of `PFN_vkCreateWaylandSurfaceKHR` in safe Rust.
pub type PfnVkCreateWaylandSurfaceKhr =
    fn(VkInstanceHandle, &VkWaylandSurfaceCreateInfoKhr) -> (VkResultCode, VkSurfaceKhr);

/// Resolved Vulkan instance procedure variant returned by `get_proc_address`.
#[derive(Copy, Clone)]
pub enum VkInstanceProc {
    CreateWaylandSurfaceKhr(PfnVkCreateWaylandSurfaceKhr),
}

/// Safe representation of `vlc_vk_instance_t` (`inst`).
#[derive(Copy, Clone)]
pub struct VlcVkInstance {
    pub instance: VkInstanceHandle,
    pub get_proc_address: fn(VkInstanceHandle, &str) -> Option<VkInstanceProc>,
}

/// Vulkan platform operations table (`struct vlc_vk_platform_operations`).
#[derive(Copy, Clone)]
pub struct VlcVkPlatformOps {
    pub close: fn(&mut VlcVkPlatform),
    pub create_surface: fn(&mut VlcVkPlatform, &VlcVkInstance) -> VlcResult<VkSurfaceKhr>,
}

/// Safe representation of `vlc_vk_platform_t`.
#[derive(Clone)]
pub struct VlcVkPlatform {
    pub window: VlcWindow,
    pub platform_ext: Option<&'static str>,
    pub ops: Option<&'static VlcVkPlatformOps>,
    pub last_error: Option<String>,
}

impl VlcVkPlatform {
    /// Creates an uninitialized Vulkan platform state bound to `window`.
    pub const fn new(window: VlcWindow) -> Self {
        Self {
            window,
            platform_ext: None,
            ops: None,
            last_error: None,
        }
    }

    /// Invokes the attached `create_surface` operation (`vlc_vk_CreateSurface`).
    pub fn create_surface(&mut self, inst: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
        let Some(ops) = self.ops else {
            return Err(VlcError::Generic(
                "Vulkan platform operations not initialized".to_string(),
            ));
        };
        (ops.create_surface)(self, inst)
    }

    /// Invokes the attached `close` operation if initialized.
    pub fn close(&mut self) {
        if let Some(ops) = self.ops {
            (ops.close)(self);
        }
    }
}

/// Static operations table mirroring `platform_ops` in `vulkan.c`.
pub static WAYLAND_PLATFORM_OPS: VlcVkPlatformOps = VlcVkPlatformOps {
    close: close_platform,
    create_surface,
};

/// Closes the Wayland Vulkan platform (`ClosePlatform` in `vulkan.c`).
pub fn close_platform(vk: &mut VlcVkPlatform) {
    let _ = vk;
}

/// Records and returns the standard Wayland surface creation failure error.
fn surface_creation_error(vk: &mut VlcVkPlatform) -> VlcError {
    let msg = "Failed creating Wayland surface".to_string();
    vk.last_error = Some(msg.clone());
    VlcError::Generic(msg)
}

/// Creates a `VkSurfaceKHR` backed by the Wayland display and surface handles
/// (`CreateSurface` in `vulkan.c`).
pub fn create_surface(vk: &mut VlcVkPlatform, inst: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
    vk.last_error = None;

    if vk.window.window_type != VlcWindowType::Wayland {
        return Err(surface_creation_error(vk));
    }

    let Some(handles) = vk.window.wayland else {
        return Err(surface_creation_error(vk));
    };

    let Some(VkInstanceProc::CreateWaylandSurfaceKhr(proc_fn)) =
        (inst.get_proc_address)(inst.instance, VK_CREATE_WAYLAND_SURFACE_PROC_NAME)
    else {
        return Err(surface_creation_error(vk));
    };

    let surface_info =
        VkWaylandSurfaceCreateInfoKhr::new(handles.display_wl, handles.surface_wl);

    let (res, surface_out) = proc_fn(inst.instance, &surface_info);
    if !res.is_success() {
        return Err(surface_creation_error(vk));
    }

    Ok(surface_out)
}

/// Initializes the Wayland Vulkan platform plugin (`InitPlatform` in `vulkan.c`).
pub fn init_platform(vk: &mut VlcVkPlatform) -> VlcResult<()> {
    if vk.window.window_type != VlcWindowType::Wayland {
        return Err(VlcError::Generic(
            "window is not a Wayland window".to_string(),
        ));
    }

    vk.platform_ext = Some(VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME);
    vk.ops = Some(&WAYLAND_PLATFORM_OPS);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_create_surface_ok(
        instance: VkInstanceHandle,
        info: &VkWaylandSurfaceCreateInfoKhr,
    ) -> (VkResultCode, VkSurfaceKhr) {
        assert_ne!(instance.0, 0);
        assert_eq!(info.s_type, VK_STRUCTURE_TYPE_WAYLAND_SURFACE_CREATE_INFO_KHR);
        assert_eq!(info.flags, 0);
        let surface_id = info.display ^ info.surface.rotate_left(13);
        (VkResultCode::Success, VkSurfaceKhr(surface_id))
    }

    fn mock_create_surface_fail(
        _instance: VkInstanceHandle,
        _info: &VkWaylandSurfaceCreateInfoKhr,
    ) -> (VkResultCode, VkSurfaceKhr) {
        (VkResultCode::ErrorInitializationFailed, VkSurfaceKhr(0))
    }

    fn get_proc_ok(_instance: VkInstanceHandle, name: &str) -> Option<VkInstanceProc> {
        if name == VK_CREATE_WAYLAND_SURFACE_PROC_NAME {
            Some(VkInstanceProc::CreateWaylandSurfaceKhr(
                mock_create_surface_ok,
            ))
        } else {
            None
        }
    }

    fn get_proc_fail(_instance: VkInstanceHandle, name: &str) -> Option<VkInstanceProc> {
        if name == VK_CREATE_WAYLAND_SURFACE_PROC_NAME {
            Some(VkInstanceProc::CreateWaylandSurfaceKhr(
                mock_create_surface_fail,
            ))
        } else {
            None
        }
    }

    fn get_proc_missing(_instance: VkInstanceHandle, _name: &str) -> Option<VkInstanceProc> {
        None
    }

    #[test]
    fn init_platform_accepts_wayland_window() {
        let mut vk = VlcVkPlatform::new(VlcWindow::wayland(0x1122, 0x3344));
        assert!(init_platform(&mut vk).is_ok());
        assert_eq!(vk.platform_ext, Some(VK_KHR_WAYLAND_SURFACE_EXTENSION_NAME));
        assert!(vk.ops.is_some());
        assert_eq!(MODULE_DESCRIPTOR.capability, "vulkan platform");
        assert_eq!(MODULE_DESCRIPTOR.priority, 50);
        assert_eq!(MODULE_DESCRIPTOR.shortcuts, &["vk_wl"]);
    }

    #[test]
    fn init_platform_rejects_non_wayland_window() {
        let mut vk = VlcVkPlatform::new(VlcWindow::non_wayland(VlcWindowType::Xid));
        let err = init_platform(&mut vk).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(vk.platform_ext, None);
        assert!(vk.ops.is_none());
    }

    #[test]
    fn create_surface_succeeds_and_forwards_wayland_handles() {
        let mut vk = VlcVkPlatform::new(VlcWindow::wayland(0xDEAD_BEEF, 0xCAFE_BABE));
        init_platform(&mut vk).unwrap();

        let inst = VlcVkInstance {
            instance: VkInstanceHandle(0x42),
            get_proc_address: get_proc_ok,
        };

        let surface = vk.create_surface(&inst).unwrap();
        assert_eq!(
            surface,
            VkSurfaceKhr(0xDEAD_BEEF ^ 0xCAFE_BABEu64.rotate_left(13))
        );
        assert_eq!(vk.last_error, None);
        vk.close();
    }

    #[test]
    fn create_surface_maps_vulkan_error_and_missing_proc() {
        let mut vk = VlcVkPlatform::new(VlcWindow::wayland(1, 2));
        init_platform(&mut vk).unwrap();

        let failing_inst = VlcVkInstance {
            instance: VkInstanceHandle(1),
            get_proc_address: get_proc_fail,
        };
        let err = vk.create_surface(&failing_inst).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("Failed creating Wayland surface".to_string())
        );
        assert_eq!(
            vk.last_error.as_deref(),
            Some("Failed creating Wayland surface")
        );

        let missing_inst = VlcVkInstance {
            instance: VkInstanceHandle(1),
            get_proc_address: get_proc_missing,
        };
        let err2 = vk.create_surface(&missing_inst).unwrap_err();
        assert_eq!(
            err2,
            VlcError::Generic("Failed creating Wayland surface".to_string())
        );
    }
}
