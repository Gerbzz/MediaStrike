//! Pure-Rust port of `videolan/vlc` `modules/video_output/vulkan/platform_android.c`.
//!
//! Vulkan platform-specific surface support for Android (`vk_android`).
//!
//! # Upstream Provenance
//! - Source: `modules/video_output/vulkan/platform_android.c`
//! - Copyright © 2018 Niklas Haas, Thomas Guillem
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Vulkan extension name for Android native surfaces (`VK_KHR_ANDROID_SURFACE_EXTENSION_NAME`).
pub const VK_KHR_ANDROID_SURFACE_EXTENSION_NAME: &str = "VK_KHR_android_surface";

/// Vulkan structure type for `VkAndroidSurfaceCreateInfoKHR`
/// (`VK_STRUCTURE_TYPE_ANDROID_SURFACE_CREATE_INFO_KHR`).
pub const VK_STRUCTURE_TYPE_ANDROID_SURFACE_CREATE_INFO_KHR: u32 = 1_000_008_000;

/// Vulkan `VK_SUCCESS` result code.
pub const VK_SUCCESS: i32 = 0;

/// Vulkan `VK_ERROR_INITIALIZATION_FAILED` result code.
pub const VK_ERROR_INITIALIZATION_FAILED: i32 = -3;

/// Proc name looked up via `vkGetInstanceProcAddr` in `CreateSurface`.
pub const VK_CREATE_ANDROID_SURFACE_PROC_NAME: &str = "vkCreateAndroidSurfaceKHR";

/// Upstream VLC module metadata (`vlc_module_begin()` .. `vlc_module_end()`).
pub const MODULE_SHORTNAME: &str = "Vulkan Android";
pub const MODULE_DESCRIPTION: &str = "Android platform support for Vulkan";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_CAPABILITY: &str = "vulkan platform";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SHORTCUT: &str = "vk_android";

/// Static VLC module descriptor matching the `vlc_module_begin` declaration.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VulkanPlatformModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Returns the static module descriptor for `platform_android.c`.
pub const fn module_descriptor() -> VulkanPlatformModuleDescriptor {
    VulkanPlatformModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: MODULE_SUBCATEGORY,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortcut: MODULE_SHORTCUT,
    }
}

/// VLC window type (`enum vlc_window_type`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Xid,
    Hwnd,
    Nsobject,
    AndroidNative,
    Wayland,
    Drm,
    Other(u32),
}

/// Android window surface slot identifier (`enum AWindow_ID`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AWindowId {
    #[default]
    Video = 0,
    Subtitles = 1,
}

/// Opaque safe handle representing an Android `ANativeWindow*`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct ANativeWindowHandle(pub u64);

impl ANativeWindowHandle {
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Safe abstraction over `AWindowHandler` from `modules/video_output/android/utils.h`.
pub trait AWindowHandler: fmt::Debug {
    /// Mirrors `AWindowHandler_getANativeWindow(p_awh, id)`.
    fn get_anative_window(&mut self, id: AWindowId) -> Option<ANativeWindowHandle>;

    /// Mirrors `AWindowHandler_releaseANativeWindow(p_awh, id)`.
    fn release_anative_window(&mut self, id: AWindowId);
}

/// In-memory `AWindowHandler` implementation tracking active Android native window leases.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct MemoryAWindowHandler {
    video_window: Option<ANativeWindowHandle>,
    subtitles_window: Option<ANativeWindowHandle>,
    video_acquired: bool,
    subtitles_acquired: bool,
}

impl MemoryAWindowHandler {
    pub fn new(
        video_window: Option<ANativeWindowHandle>,
        subtitles_window: Option<ANativeWindowHandle>,
    ) -> Self {
        Self {
            video_window,
            subtitles_window,
            video_acquired: false,
            subtitles_acquired: false,
        }
    }

    pub fn is_acquired(&self, id: AWindowId) -> bool {
        match id {
            AWindowId::Video => self.video_acquired,
            AWindowId::Subtitles => self.subtitles_acquired,
        }
    }
}

impl AWindowHandler for MemoryAWindowHandler {
    fn get_anative_window(&mut self, id: AWindowId) -> Option<ANativeWindowHandle> {
        match id {
            AWindowId::Video => {
                if let Some(handle) = self.video_window {
                    self.video_acquired = true;
                    Some(handle)
                } else {
                    None
                }
            }
            AWindowId::Subtitles => {
                if let Some(handle) = self.subtitles_window {
                    self.subtitles_acquired = true;
                    Some(handle)
                } else {
                    None
                }
            }
        }
    }

    fn release_anative_window(&mut self, id: AWindowId) {
        match id {
            AWindowId::Video => self.video_acquired = false,
            AWindowId::Subtitles => self.subtitles_acquired = false,
        }
    }
}

/// Safe representation of `vlc_window_t` fields accessed by `platform_android.c`.
#[derive(Debug)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub android_id: AWindowId,
    pub anativewindow: Option<Box<dyn AWindowHandler>>,
}

impl VlcWindow {
    pub fn new_android(
        android_id: AWindowId,
        handler: Box<dyn AWindowHandler>,
    ) -> Self {
        Self {
            window_type: VlcWindowType::AndroidNative,
            android_id,
            anativewindow: Some(handler),
        }
    }

    pub fn new_other(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            android_id: AWindowId::Video,
            anativewindow: None,
        }
    }
}

/// Opaque Vulkan `VkInstance` handle.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct VkInstance(pub u64);

/// Opaque Vulkan `VkSurfaceKHR` handle.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct VkSurfaceKhr(pub u64);

/// Vulkan `VkResult` status code wrapper.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct VkResultCode(pub i32);

impl VkResultCode {
    pub const SUCCESS: Self = Self(VK_SUCCESS);

    pub const fn is_success(self) -> bool {
        self.0 == VK_SUCCESS
    }
}

/// Safe mirror of `VkAndroidSurfaceCreateInfoKHR`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VkAndroidSurfaceCreateInfoKhr {
    pub s_type: u32,
    pub flags: u32,
    pub window: Option<ANativeWindowHandle>,
}

impl VkAndroidSurfaceCreateInfoKhr {
    pub const fn new(window: Option<ANativeWindowHandle>) -> Self {
        Self {
            s_type: VK_STRUCTURE_TYPE_ANDROID_SURFACE_CREATE_INFO_KHR,
            flags: 0,
            window,
        }
    }
}

/// Function signature mirroring `PFN_vkCreateAndroidSurfaceKHR`.
pub type PfnVkCreateAndroidSurfaceKhr =
    fn(VkInstance, &VkAndroidSurfaceCreateInfoKhr) -> Result<VkSurfaceKhr, VkResultCode>;

/// Function signature mirroring `PFN_vkGetInstanceProcAddr` for Android surface creation.
pub type PfnVkGetInstanceProcAddr =
    fn(VkInstance, &str) -> Option<PfnVkCreateAndroidSurfaceKhr>;

/// Safe mirror of `vlc_vk_instance_t` from `modules/video_output/vulkan/instance.h`.
#[derive(Clone, Copy)]
pub struct VlcVkInstance {
    pub instance: VkInstance,
    pub get_proc_address: PfnVkGetInstanceProcAddr,
}

impl fmt::Debug for VlcVkInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkInstance")
            .field("instance", &self.instance)
            .finish_non_exhaustive()
    }
}

impl VlcVkInstance {
    pub const fn new(instance: VkInstance, get_proc_address: PfnVkGetInstanceProcAddr) -> Self {
        Self {
            instance,
            get_proc_address,
        }
    }

    pub fn resolve_create_android_surface(&self) -> Option<PfnVkCreateAndroidSurfaceKhr> {
        (self.get_proc_address)(self.instance, VK_CREATE_ANDROID_SURFACE_PROC_NAME)
    }
}

/// Operations table mirroring `struct vlc_vk_platform_operations`.
#[derive(Clone, Copy)]
pub struct VlcVkPlatformOperations {
    pub close: fn(&mut VlcVkPlatform),
    pub create_surface: fn(&mut VlcVkPlatform, &VlcVkInstance) -> VlcResult<VkSurfaceKhr>,
}

impl fmt::Debug for VlcVkPlatformOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkPlatformOperations").finish_non_exhaustive()
    }
}

/// Static operations table `platform_ops` from `platform_android.c`.
pub const PLATFORM_OPS: VlcVkPlatformOperations = VlcVkPlatformOperations {
    close: close_platform,
    create_surface,
};

/// Safe mirror of `vlc_vk_platform_t` from `modules/video_output/vulkan/platform.h`.
#[derive(Debug)]
pub struct VlcVkPlatform {
    pub window: VlcWindow,
    pub platform_ext: Option<&'static str>,
    pub ops: Option<VlcVkPlatformOperations>,
    pub last_error: Option<String>,
}

impl VlcVkPlatform {
    pub fn new(window: VlcWindow) -> Self {
        Self {
            window,
            platform_ext: None,
            ops: None,
            last_error: None,
        }
    }

    /// Initializes the Android Vulkan platform (`InitPlatform`).
    pub fn init(&mut self) -> VlcResult<()> {
        init_platform(self)
    }

    /// Closes the platform and releases the native window (`vlc_vk_platform_operations::close`).
    pub fn close(&mut self) {
        if let Some(ops) = self.ops {
            (ops.close)(self);
        } else {
            close_platform(self);
        }
    }

    /// Creates a Vulkan surface using the bound platform ops (`vlc_vk_CreateSurface`).
    pub fn create_surface(&mut self, inst: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
        let ops = self.ops.ok_or_else(|| {
            VlcError::Generic("Vulkan Android platform is not initialized".to_string())
        })?;
        (ops.create_surface)(self, inst)
    }
}

/// Port of `InitPlatform(vlc_vk_platform_t *vk)`.
///
/// Validates `vk->window->type == VLC_WINDOW_TYPE_ANDROID_NATIVE`, sets
/// `platform_ext` to `VK_KHR_ANDROID_SURFACE_EXTENSION_NAME`, and assigns `PLATFORM_OPS`.
pub fn init_platform(vk: &mut VlcVkPlatform) -> VlcResult<()> {
    if vk.window.window_type != VlcWindowType::AndroidNative {
        return Err(VlcError::Generic(
            "Vulkan Android platform requires VLC_WINDOW_TYPE_ANDROID_NATIVE".to_string(),
        ));
    }

    vk.platform_ext = Some(VK_KHR_ANDROID_SURFACE_EXTENSION_NAME);
    vk.ops = Some(PLATFORM_OPS);
    vk.last_error = None;
    Ok(())
}

/// Port of `ClosePlatform(vlc_vk_platform_t *vk)`.
///
/// Releases the Android native window via `AWindowHandler_releaseANativeWindow`.
pub fn close_platform(vk: &mut VlcVkPlatform) {
    let android_id = vk.window.android_id;
    if let Some(handler) = vk.window.anativewindow.as_mut() {
        handler.release_anative_window(android_id);
    }
}

/// Port of `CreateSurface(vlc_vk_platform_t *vk, const vlc_vk_instance_t *inst, VkSurfaceKHR *surface_out)`.
///
/// Obtains `ANativeWindow` via `AWindowHandler_getANativeWindow`, resolves
/// `vkCreateAndroidSurfaceKHR`, builds `VkAndroidSurfaceCreateInfoKHR`, and
/// creates the `VkSurfaceKHR`.
pub fn create_surface(vk: &mut VlcVkPlatform, inst: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
    let android_id = vk.window.android_id;
    let anw = vk
        .window
        .anativewindow
        .as_mut()
        .and_then(|handler| handler.get_anative_window(android_id));

    let create_android_surface_khr = inst.resolve_create_android_surface().ok_or_else(|| {
        let msg = "Failed creating Android surface: vkCreateAndroidSurfaceKHR not found";
        vk.last_error = Some(msg.to_string());
        VlcError::Generic(msg.to_string())
    })?;

    let ainfo = VkAndroidSurfaceCreateInfoKhr::new(anw);
    match create_android_surface_khr(inst.instance, &ainfo) {
        Ok(surface) => {
            vk.last_error = None;
            Ok(surface)
        }
        Err(code) => {
            let msg = format!("Failed creating Android surface (VkResult={})", code.0);
            vk.last_error = Some(msg.clone());
            Err(VlcError::Generic(msg))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_create_surface_ok(
        inst: VkInstance,
        info: &VkAndroidSurfaceCreateInfoKhr,
    ) -> Result<VkSurfaceKhr, VkResultCode> {
        assert_eq!(info.s_type, VK_STRUCTURE_TYPE_ANDROID_SURFACE_CREATE_INFO_KHR);
        assert_eq!(info.flags, 0);
        let win = info.window.ok_or(VkResultCode(VK_ERROR_INITIALIZATION_FAILED))?;
        if win.is_null() {
            return Err(VkResultCode(VK_ERROR_INITIALIZATION_FAILED));
        }
        Ok(VkSurfaceKhr(inst.0 ^ win.0))
    }

    fn mock_create_surface_fail(
        _inst: VkInstance,
        _info: &VkAndroidSurfaceCreateInfoKhr,
    ) -> Result<VkSurfaceKhr, VkResultCode> {
        Err(VkResultCode(VK_ERROR_INITIALIZATION_FAILED))
    }

    fn mock_get_proc_ok(_inst: VkInstance, name: &str) -> Option<PfnVkCreateAndroidSurfaceKhr> {
        if name == VK_CREATE_ANDROID_SURFACE_PROC_NAME {
            Some(mock_create_surface_ok)
        } else {
            None
        }
    }

    fn mock_get_proc_fail(_inst: VkInstance, name: &str) -> Option<PfnVkCreateAndroidSurfaceKhr> {
        if name == VK_CREATE_ANDROID_SURFACE_PROC_NAME {
            Some(mock_create_surface_fail)
        } else {
            None
        }
    }

    #[test]
    fn init_platform_rejects_non_android_window() {
        let mut vk = VlcVkPlatform::new(VlcWindow::new_other(VlcWindowType::Wayland));
        let err = vk.init().unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(vk.platform_ext.is_none());
        assert!(vk.ops.is_none());
    }

    #[test]
    fn init_create_and_close_android_surface_lifecycle() {
        let handler = MemoryAWindowHandler::new(Some(ANativeWindowHandle::new(0x1234)), None);
        let window = VlcWindow::new_android(AWindowId::Video, Box::new(handler));
        let mut vk = VlcVkPlatform::new(window);

        vk.init().expect("InitPlatform should succeed for AndroidNative");
        assert_eq!(vk.platform_ext, Some(VK_KHR_ANDROID_SURFACE_EXTENSION_NAME));
        assert!(vk.ops.is_some());

        let inst = VlcVkInstance::new(VkInstance(0xABCD_0000), mock_get_proc_ok);
        let surface = vk
            .create_surface(&inst)
            .expect("CreateSurface should succeed");
        assert_eq!(surface, VkSurfaceKhr(0xABCD_0000 ^ 0x1234));

        vk.close();
    }

    #[test]
    fn create_surface_propagates_vulkan_error() {
        let handler = MemoryAWindowHandler::new(Some(ANativeWindowHandle::new(0x42)), None);
        let window = VlcWindow::new_android(AWindowId::Video, Box::new(handler));
        let mut vk = VlcVkPlatform::new(window);
        vk.init().unwrap();

        let inst = VlcVkInstance::new(VkInstance(1), mock_get_proc_fail);
        let err = vk.create_surface(&inst).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(
            vk.last_error
                .as_deref()
                .unwrap_or_default()
                .contains("Failed creating Android surface")
        );
    }

    #[test]
    fn module_descriptor_and_handler_lease_tracking() {
        let desc = module_descriptor();
        assert_eq!(desc.shortname, "Vulkan Android");
        assert_eq!(desc.capability, "vulkan platform");
        assert_eq!(desc.score, 50);
        assert_eq!(desc.shortcut, "vk_android");

        let mut handler = MemoryAWindowHandler::new(
            Some(ANativeWindowHandle::new(10)),
            Some(ANativeWindowHandle::new(20)),
        );
        assert!(!handler.is_acquired(AWindowId::Subtitles));
        assert_eq!(
            handler.get_anative_window(AWindowId::Subtitles),
            Some(ANativeWindowHandle::new(20))
        );
        assert!(handler.is_acquired(AWindowId::Subtitles));
        handler.release_anative_window(AWindowId::Subtitles);
        assert!(!handler.is_acquired(AWindowId::Subtitles));
    }
}
