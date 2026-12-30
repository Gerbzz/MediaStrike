//! Pure-Rust port of `videolan/vlc` `modules/video_output/vulkan/platform_win32.c`.
//!
//! Vulkan platform-specific surface creation support for Win32 (`HWND` / `VK_KHR_win32_surface`).
//!
//! # Upstream Provenance
//! - Source: `modules/video_output/vulkan/platform_win32.c` (~82 LOC)
//! - Copyright © 2018 Niklas Haas, Marvin Scholz
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Vulkan `VkResult` success code (`VK_SUCCESS`).
pub const VK_SUCCESS: i32 = 0;

/// Vulkan `VkResult` initialization failure (`VK_ERROR_INITIALIZATION_FAILED`).
pub const VK_ERROR_INITIALIZATION_FAILED: i32 = -3;

/// Vulkan `VkStructureType` for `VkWin32SurfaceCreateInfoKHR`
/// (`VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR`).
pub const VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR: u32 = 1_000_009_000;

/// Vulkan extension name required for Win32 surfaces (`VK_KHR_WIN32_SURFACE_EXTENSION_NAME`).
pub const VK_KHR_WIN32_SURFACE_EXTENSION_NAME: &str = "VK_KHR_win32_surface";

/// Vulkan instance procedure name resolved by `CreateSurface`.
pub const VK_CREATE_WIN32_SURFACE_PROC_NAME: &str = "vkCreateWin32SurfaceKHR";

/// Video output module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 301;

/// VLC module descriptor metadata matching the upstream `vlc_module_begin()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcuts: &'static [&'static str],
}

/// Static module descriptor for the Win32 Vulkan platform plugin.
pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: "Vulkan Win32",
    description: "Win32 platform support for Vulkan",
    subcategory: SUBCAT_VIDEO_VOUT,
    capability: "vulkan platform",
    priority: 50,
    shortcuts: &["vk_win32"],
};

/// Native window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    /// Win32 `HWND` window (`VLC_WINDOW_TYPE_HWND`).
    Hwnd,
    /// X11 `Window` (`VLC_WINDOW_TYPE_XID`).
    Xid,
    /// Wayland `wl_surface` (`VLC_WINDOW_TYPE_WAYLAND`).
    Wayland,
    /// macOS `NSView` (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject,
    /// Android `ANativeWindow` (`VLC_WINDOW_TYPE_ANDROID_NATIVE`).
    AndroidNative,
    /// Dummy or platform-specific other window type.
    Other,
}

/// Native window descriptor (`struct vlc_window` subset needed by Vulkan Win32).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    /// Win32 `HWND` represented as an opaque handle value (`0` if unset).
    pub hwnd: usize,
}

impl VlcWindow {
    /// Creates a Win32 `HWND` window descriptor.
    pub const fn new_hwnd(hwnd: usize) -> Self {
        Self {
            window_type: VlcWindowType::Hwnd,
            hwnd,
        }
    }
}

/// Opaque Vulkan instance handle (`VkInstance`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkInstanceHandle(pub usize);

/// Opaque Vulkan surface handle (`VkSurfaceKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkSurfaceKhr(pub u64);

/// Win32 surface creation info (`VkWin32SurfaceCreateInfoKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VkWin32SurfaceCreateInfoKhr {
    pub s_type: u32,
    pub hinstance: usize,
    pub hwnd: usize,
}

/// Safe callback type representing resolved `PFN_vkCreateWin32SurfaceKHR`.
pub type CreateWin32SurfaceFn =
    Box<dyn Fn(VkInstanceHandle, &VkWin32SurfaceCreateInfoKhr) -> (i32, VkSurfaceKhr) + Send + Sync>;

/// Safe abstraction over `vlc_vk_instance_t` (`instance` + `get_proc_address`).
pub trait VulkanInstanceBackend {
    /// Returns the underlying Vulkan instance handle (`inst->instance`).
    fn instance(&self) -> VkInstanceHandle;

    /// Resolves `proc_name` via `inst->get_proc_address(inst->instance, proc_name)`.
    fn get_win32_surface_proc(
        &self,
        instance: VkInstanceHandle,
        proc_name: &str,
    ) -> Option<CreateWin32SurfaceFn>;
}

/// Operations vtable matching `struct vlc_vk_platform_operations`.
pub trait VlcVkPlatformOperations: Sync {
    /// Releases platform resources (`ClosePlatform`).
    fn close(&self, state: &mut VlcVkPlatformState);

    /// Creates a `VkSurfaceKHR` for the Win32 `HWND` (`CreateSurface`).
    fn create_surface(
        &self,
        state: &VlcVkPlatformState,
        inst: &dyn VulkanInstanceBackend,
    ) -> VlcResult<VkSurfaceKhr>;
}

/// State fields of `vlc_vk_platform_t` managed by `platform_win32.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVkPlatformState {
    pub window: VlcWindow,
    pub hinstance: usize,
    pub platform_ext: &'static str,
    pub closed: bool,
}

/// Concrete Win32 implementation of `vlc_vk_platform_operations`.
#[derive(Debug, Copy, Clone, Default)]
pub struct Win32PlatformOps;

/// Static operations table mirroring `static const struct vlc_vk_platform_operations platform_ops`.
pub static PLATFORM_OPS: Win32PlatformOps = Win32PlatformOps;

impl VlcVkPlatformOperations for Win32PlatformOps {
    fn close(&self, state: &mut VlcVkPlatformState) {
        // Mirrors `ClosePlatform(vlc_vk_platform_t *vk)` (`VLC_UNUSED(vk)`).
        state.closed = true;
    }

    fn create_surface(
        &self,
        state: &VlcVkPlatformState,
        inst: &dyn VulkanInstanceBackend,
    ) -> VlcResult<VkSurfaceKhr> {
        if state.closed {
            return Err(VlcError::Generic("Win32 Vulkan platform is closed".to_string()));
        }

        let instance = inst.instance();
        let create_win32_surface = inst
            .get_win32_surface_proc(instance, VK_CREATE_WIN32_SURFACE_PROC_NAME)
            .ok_or_else(|| {
                VlcError::Unsupported(format!(
                    "Vulkan instance does not expose {VK_CREATE_WIN32_SURFACE_PROC_NAME}"
                ))
            })?;

        let winfo = VkWin32SurfaceCreateInfoKhr {
            s_type: VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR,
            hinstance: state.hinstance,
            hwnd: state.window.hwnd,
        };

        let (res, surface_out) = create_win32_surface(instance, &winfo);
        if res != VK_SUCCESS {
            return Err(VlcError::Generic("Failed creating Win32 surface".to_string()));
        }

        Ok(surface_out)
    }
}

/// Initialized Win32 Vulkan platform instance (`vlc_vk_platform_t`).
pub struct VlcVkPlatform {
    pub state: VlcVkPlatformState,
    pub ops: &'static dyn VlcVkPlatformOperations,
}

impl VlcVkPlatform {
    /// Initializes the Win32 Vulkan platform (`InitPlatform`), verifying the window is an `HWND`.
    pub fn init(window: VlcWindow) -> VlcResult<Self> {
        Self::init_with_hinstance(window, 0)
    }

    /// Initializes the Win32 Vulkan platform with an explicit process `HINSTANCE` handle.
    pub fn init_with_hinstance(window: VlcWindow, hinstance: usize) -> VlcResult<Self> {
        if window.window_type != VlcWindowType::Hwnd {
            return Err(VlcError::Generic(
                "Unsupported window type for Vulkan Win32 platform".to_string(),
            ));
        }

        Ok(Self {
            state: VlcVkPlatformState {
                window,
                hinstance,
                platform_ext: VK_KHR_WIN32_SURFACE_EXTENSION_NAME,
                closed: false,
            },
            ops: &PLATFORM_OPS,
        })
    }

    /// Creates a `VkSurfaceKHR` using the bound `platform_ops.create_surface`.
    pub fn create_surface(&self, inst: &dyn VulkanInstanceBackend) -> VlcResult<VkSurfaceKhr> {
        self.ops.create_surface(&self.state, inst)
    }

    /// Closes the platform (`platform_ops.close`).
    pub fn close(&mut self) {
        self.ops.close(&mut self.state);
    }
}

/// Thread-safe recorder helper useful when observing `VkWin32SurfaceCreateInfoKHR` calls.
#[derive(Debug, Default, Clone)]
pub struct RecordedWin32Calls {
    pub calls: Arc<Mutex<Vec<(VkInstanceHandle, VkWin32SurfaceCreateInfoKhr)>>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVulkanInstance {
        handle: VkInstanceHandle,
        expose_proc: bool,
        result_code: i32,
        returned_surface: VkSurfaceKhr,
        recorded: RecordedWin32Calls,
    }

    impl VulkanInstanceBackend for MockVulkanInstance {
        fn instance(&self) -> VkInstanceHandle {
            self.handle
        }

        fn get_win32_surface_proc(
            &self,
            _instance: VkInstanceHandle,
            proc_name: &str,
        ) -> Option<CreateWin32SurfaceFn> {
            if !self.expose_proc || proc_name != VK_CREATE_WIN32_SURFACE_PROC_NAME {
                return None;
            }
            let result_code = self.result_code;
            let returned_surface = self.returned_surface;
            let calls = Arc::clone(&self.recorded.calls);
            Some(Box::new(move |inst_handle, info| {
                if let Ok(mut guard) = calls.lock() {
                    guard.push((inst_handle, *info));
                }
                (result_code, returned_surface)
            }))
        }
    }

    #[test]
    fn init_platform_accepts_hwnd_and_sets_extension_and_descriptor() {
        let vk = VlcVkPlatform::init_with_hinstance(VlcWindow::new_hwnd(0x1234_5678), 0x0040_0000)
            .expect("HWND window should initialize Vulkan Win32 platform");

        assert_eq!(vk.state.platform_ext, "VK_KHR_win32_surface");
        assert_eq!(vk.state.window.hwnd, 0x1234_5678);
        assert_eq!(vk.state.hinstance, 0x0040_0000);
        assert!(!vk.state.closed);

        assert_eq!(MODULE_DESCRIPTOR.shortname, "Vulkan Win32");
        assert_eq!(MODULE_DESCRIPTOR.capability, "vulkan platform");
        assert_eq!(MODULE_DESCRIPTOR.priority, 50);
        assert_eq!(MODULE_DESCRIPTOR.shortcuts, &["vk_win32"]);
    }

    #[test]
    fn init_platform_rejects_non_hwnd_window() {
        for kind in [
            VlcWindowType::Xid,
            VlcWindowType::Wayland,
            VlcWindowType::NsObject,
            VlcWindowType::AndroidNative,
            VlcWindowType::Other,
        ] {
            let err = VlcVkPlatform::init(VlcWindow {
                window_type: kind,
                hwnd: 0xDEAD_BEEF,
            })
            .err()
            .expect("non-HWND window type must fail InitPlatform");

            assert!(matches!(err, VlcError::Generic(_)));
        }
    }

    #[test]
    fn create_surface_populates_win32_create_info_and_succeeds() {
        let recorded = RecordedWin32Calls::default();
        let inst = MockVulkanInstance {
            handle: VkInstanceHandle(0xCAFE_BABE),
            expose_proc: true,
            result_code: VK_SUCCESS,
            returned_surface: VkSurfaceKhr(99),
            recorded: recorded.clone(),
        };

        let vk = VlcVkPlatform::init_with_hinstance(VlcWindow::new_hwnd(0xABCD), 0x0080_0000)
            .expect("HWND init");
        let surface = vk
            .create_surface(&inst)
            .expect("CreateSurface should succeed when VK_SUCCESS is returned");

        assert_eq!(surface, VkSurfaceKhr(99));

        let calls = recorded.calls.lock().expect("lock recorded calls");
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, VkInstanceHandle(0xCAFE_BABE));
        assert_eq!(
            calls[0].1,
            VkWin32SurfaceCreateInfoKhr {
                s_type: VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR,
                hinstance: 0x0080_0000,
                hwnd: 0xABCD,
            }
        );
    }

    #[test]
    fn create_surface_handles_vk_failure_and_missing_proc() {
        let vk = VlcVkPlatform::init(VlcWindow::new_hwnd(0x1111)).expect("HWND init");

        let failing_inst = MockVulkanInstance {
            handle: VkInstanceHandle(1),
            expose_proc: true,
            result_code: VK_ERROR_INITIALIZATION_FAILED,
            returned_surface: VkSurfaceKhr(0),
            recorded: RecordedWin32Calls::default(),
        };
        let err = vk.create_surface(&failing_inst).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("Failed creating Win32 surface".to_string())
        );

        let missing_proc_inst = MockVulkanInstance {
            handle: VkInstanceHandle(2),
            expose_proc: false,
            result_code: VK_SUCCESS,
            returned_surface: VkSurfaceKhr(0),
            recorded: RecordedWin32Calls::default(),
        };
        let err = vk.create_surface(&missing_proc_inst).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn close_platform_marks_closed_and_prevents_surface_creation() {
        let mut vk = VlcVkPlatform::init(VlcWindow::new_hwnd(0x2222)).expect("HWND init");
        vk.close();
        assert!(vk.state.closed);

        let inst = MockVulkanInstance {
            handle: VkInstanceHandle(3),
            expose_proc: true,
            result_code: VK_SUCCESS,
            returned_surface: VkSurfaceKhr(7),
            recorded: RecordedWin32Calls::default(),
        };
        let err = vk.create_surface(&inst).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
