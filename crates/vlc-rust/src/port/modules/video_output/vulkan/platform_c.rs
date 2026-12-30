//! Pure-Rust port of `videolan/vlc` `modules/video_output/vulkan/platform.c`.
//!
//! Vulkan platform abstraction for creating and releasing platform-specific
//! Vulkan surface providers (`vlc_vk_platform_t`) bound to a `vlc_window`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/vulkan/platform.c`
//! - Copyright (C) 2018 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Module capability string passed to `vlc_module_load` in `platform.c`.
pub const VLC_VK_PLATFORM_CAPABILITY: &str = "vulkan platform";

/// Opaque Vulkan instance handle (`VkInstance`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkInstanceHandle(pub u64);

/// Opaque Vulkan surface handle (`VkSurfaceKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkSurfaceKhr(pub u64);

/// Function pointer type mirroring `PFN_vkDestroySurfaceKHR`.
pub type VkDestroySurfaceFn = fn(VkInstanceHandle, VkSurfaceKhr);

/// Function pointer type mirroring `PFN_vkGetInstanceProcAddr` for surface destruction.
pub type VkGetInstanceProcAddrFn = fn(VkInstanceHandle, &str) -> Option<VkDestroySurfaceFn>;

/// Vulkan instance wrapper (`vlc_vk_instance_t` from `platform.h` / `instance.h`).
#[derive(Copy, Clone, Default)]
pub struct VlcVkInstance {
    pub instance: VkInstanceHandle,
    pub get_proc_address: Option<VkGetInstanceProcAddrFn>,
}

impl fmt::Debug for VlcVkInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkInstance")
            .field("instance", &self.instance)
            .field("has_get_proc_address", &self.get_proc_address.is_some())
            .finish()
    }
}

impl VlcVkInstance {
    pub const fn new(
        instance: VkInstanceHandle,
        get_proc_address: Option<VkGetInstanceProcAddrFn>,
    ) -> Self {
        Self {
            instance,
            get_proc_address,
        }
    }
}

/// Window descriptor mirroring `struct vlc_window` passed to `vlc_vk_platform_Create`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub title: String,
    pub window_type: String,
}

impl VlcWindow {
    pub fn new(id: u64, window_type: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            window_type: window_type.into(),
        }
    }
}

/// Platform-specific Vulkan surface operations (`struct vlc_vk_platform_operations`).
pub trait VlcVkPlatformOps: Send + Sync {
    /// Closes and cleans up platform-specific resources (`ops->close`).
    fn close(&mut self, vk: &mut VlcVkPlatform);

    /// Creates a Vulkan surface for the given instance (`ops->create_surface`).
    fn create_surface(
        &mut self,
        vk: &mut VlcVkPlatform,
        instance: &VlcVkInstance,
    ) -> VlcResult<VkSurfaceKhr>;
}

/// Activation callback signature matching `int (*activate)(vlc_vk_platform_t *vk)`.
pub type VlcVkActivateFn = fn(&mut VlcVkPlatform) -> VlcResult<()>;

/// Registered `"vulkan platform"` module descriptor.
#[derive(Clone)]
pub struct VlcVkPlatformModule {
    pub name: String,
    pub capability: String,
    pub score: i32,
    pub activate: VlcVkActivateFn,
}

impl fmt::Debug for VlcVkPlatformModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkPlatformModule")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("score", &self.score)
            .finish()
    }
}

impl VlcVkPlatformModule {
    pub fn new(name: impl Into<String>, score: i32, activate: VlcVkActivateFn) -> Self {
        Self {
            name: name.into(),
            capability: VLC_VK_PLATFORM_CAPABILITY.to_string(),
            score,
            activate,
        }
    }
}

/// Registry of available `"vulkan platform"` modules used by `vlc_vk_platform_create`.
#[derive(Debug, Default, Clone)]
pub struct VlcVkPlatformRegistry {
    modules: Vec<VlcVkPlatformModule>,
}

impl VlcVkPlatformRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, module: VlcVkPlatformModule) {
        self.modules.push(module);
    }

    pub fn modules(&self) -> &[VlcVkPlatformModule] {
        &self.modules
    }

    /// Returns candidate modules matching `capability` and `name` sorted by descending score.
    ///
    /// Mirrors `vlc_module_load(..., "vulkan platform", name, strict=true, ...)`:
    /// - `None`, `""`, or `"any"` matches any registered `"vulkan platform"` module.
    /// - A specific module name matches only that module (with `strict = true`).
    fn matching_candidates(&self, name: Option<&str>) -> Vec<&VlcVkPlatformModule> {
        let requested = name.map(str::trim).filter(|s| !s.is_empty());
        let match_any = matches!(requested, None | Some("any"));

        let mut candidates: Vec<&VlcVkPlatformModule> = self
            .modules
            .iter()
            .filter(|m| m.capability == VLC_VK_PLATFORM_CAPABILITY)
            .filter(|m| match_any || Some(m.name.as_str()) == requested)
            .collect();

        candidates.sort_by(|a, b| b.score.cmp(&a.score));
        candidates
    }
}

/// Platform-specific Vulkan state (`vlc_vk_platform_t`).
pub struct VlcVkPlatform {
    /// Window bound to this Vulkan platform surface provider.
    pub window: VlcWindow,
    /// Loaded module name (mirrors `module_t *module != NULL`).
    pub module_name: Option<String>,
    /// Platform-specific opaque state (`void *platform_sys`).
    pub platform_sys: Option<Box<dyn Any + Send + Sync>>,
    /// Required Vulkan platform instance extension name (`const char *platform_ext`).
    pub platform_ext: Option<String>,
    /// Platform operations vtable (`const struct vlc_vk_platform_operations *ops`).
    pub ops: Option<Box<dyn VlcVkPlatformOps>>,
    released: bool,
}

impl fmt::Debug for VlcVkPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkPlatform")
            .field("window", &self.window)
            .field("module_name", &self.module_name)
            .field("platform_ext", &self.platform_ext)
            .field("has_platform_sys", &self.platform_sys.is_some())
            .field("has_ops", &self.ops.is_some())
            .field("released", &self.released)
            .finish()
    }
}

impl VlcVkPlatform {
    fn new_unloaded(window: VlcWindow) -> Self {
        Self {
            window,
            module_name: None,
            platform_sys: None,
            platform_ext: None,
            ops: None,
            released: false,
        }
    }

    fn reset_module_fields(&mut self) {
        self.module_name = None;
        self.platform_sys = None;
        self.platform_ext = None;
        self.ops = None;
    }

    /// Returns `true` if `vlc_vk_platform_release` has already run.
    pub fn is_released(&self) -> bool {
        self.released
    }

    /// Stores typed platform-specific state in `platform_sys`.
    pub fn set_platform_sys<T: Any + Send + Sync>(&mut self, sys: T) {
        self.platform_sys = Some(Box::new(sys));
    }

    /// Borrows typed platform-specific state from `platform_sys`.
    pub fn platform_sys_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.platform_sys.as_deref()?.downcast_ref::<T>()
    }

    /// Mutably borrows typed platform-specific state from `platform_sys`.
    pub fn platform_sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.platform_sys.as_deref_mut()?.downcast_mut::<T>()
    }

    /// Convenience method delegating to `vlc_vk_create_surface`.
    pub fn create_surface(&mut self, instance: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
        vlc_vk_create_surface(self, instance)
    }

    /// Convenience method delegating to `vlc_vk_platform_release`.
    pub fn release(self) {
        vlc_vk_platform_release(self);
    }
}

impl Drop for VlcVkPlatform {
    fn drop(&mut self) {
        if !self.released {
            if let Some(mut ops) = self.ops.take() {
                ops.close(self);
            }
            self.reset_module_fields();
            self.released = true;
        }
    }
}

/// Module probe callback (`vlc_vk_start` in `platform.c`).
///
/// Invokes the platform module's `activate` callback on `vk`. The `forced`
/// parameter is intentionally ignored, matching `(void)forced` in upstream VLC.
pub fn vlc_vk_start(
    activate: VlcVkActivateFn,
    forced: bool,
    vk: &mut VlcVkPlatform,
) -> VlcResult<()> {
    let _ = forced;
    let res = activate(vk);
    if res.is_err() {
        vk.reset_module_fields();
    }
    res
}

/// Initializes a Vulkan platform module for a given window (`vlc_vk_platform_Create`).
///
/// Probes registered `"vulkan platform"` modules matching `name` (or `"any"` / `None`)
/// via `vlc_vk_start`. Returns `Err` if no module activates successfully.
pub fn vlc_vk_platform_create(
    wnd: VlcWindow,
    name: Option<&str>,
    registry: &VlcVkPlatformRegistry,
) -> VlcResult<VlcVkPlatform> {
    let mut vk = VlcVkPlatform::new_unloaded(wnd);
    let candidates = registry.matching_candidates(name);

    let mut last_err: Option<VlcError> = None;
    for candidate in candidates {
        match vlc_vk_start(candidate.activate, false, &mut vk) {
            Ok(()) => {
                vk.module_name = Some(candidate.name.clone());
                return Ok(vk);
            }
            Err(err) => {
                last_err = Some(err);
            }
        }
    }

    vk.released = true;
    Err(last_err.unwrap_or_else(|| {
        let requested = name.unwrap_or("any");
        VlcError::NotFound(format!(
            "no '{}' module matched '{requested}'",
            VLC_VK_PLATFORM_CAPABILITY
        ))
    }))
}

/// Releases a Vulkan platform object (`vlc_vk_platform_Release`).
///
/// Invokes `vk->ops->close(vk)` when `ops` is present, then tears down `vk`.
pub fn vlc_vk_platform_release(mut vk: VlcVkPlatform) {
    if !vk.released {
        if let Some(mut ops) = vk.ops.take() {
            ops.close(&mut vk);
        }
        vk.reset_module_fields();
        vk.released = true;
    }
    drop(vk);
}

/// Creates a Vulkan surface for the platform window (`vlc_vk_CreateSurface`).
pub fn vlc_vk_create_surface(
    vk: &mut VlcVkPlatform,
    instance: &VlcVkInstance,
) -> VlcResult<VkSurfaceKhr> {
    if vk.released {
        return Err(VlcError::NoObj);
    }

    let mut ops = vk
        .ops
        .take()
        .ok_or_else(|| VlcError::Unsupported("vulkan platform has no operations vtable".into()))?;

    let result = ops.create_surface(vk, instance);
    if vk.ops.is_none() {
        vk.ops = Some(ops);
    }
    result
}

/// Destroys a Vulkan surface via `vkDestroySurfaceKHR` (`vlc_vk_DestroySurface`).
pub fn vlc_vk_destroy_surface(inst: &VlcVkInstance, surface: VkSurfaceKhr) -> VlcResult<()> {
    let get_proc_addr = inst
        .get_proc_address
        .ok_or_else(|| VlcError::Unsupported("missing vkGetInstanceProcAddr".into()))?;
    let destroy_surface = get_proc_addr(inst.instance, "vkDestroySurfaceKHR")
        .ok_or_else(|| VlcError::NotFound("vkDestroySurfaceKHR symbol not found".into()))?;
    destroy_surface(inst.instance, surface);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        static CLOSE_CALLS: Cell<usize> = const { Cell::new(0) };
        static DESTROY_CALLS: Cell<usize> = const { Cell::new(0) };
    }

    struct DummyOps {
        surface_id: u64,
    }

    impl VlcVkPlatformOps for DummyOps {
        fn close(&mut self, vk: &mut VlcVkPlatform) {
            CLOSE_CALLS.with(|c| c.set(c.get() + 1));
            assert!(vk.platform_sys_ref::<u32>().is_some());
        }

        fn create_surface(
            &mut self,
            vk: &mut VlcVkPlatform,
            instance: &VlcVkInstance,
        ) -> VlcResult<VkSurfaceKhr> {
            let tag = vk.platform_sys_ref::<u32>().copied().unwrap_or(0) as u64;
            Ok(VkSurfaceKhr(instance.instance.0 + self.surface_id + tag))
        }
    }

    fn activate_x11(vk: &mut VlcVkPlatform) -> VlcResult<()> {
        vk.platform_ext = Some("VK_KHR_xcb_surface".to_string());
        vk.set_platform_sys(42u32);
        vk.ops = Some(Box::new(DummyOps { surface_id: 100 }));
        Ok(())
    }

    fn activate_wayland(vk: &mut VlcVkPlatform) -> VlcResult<()> {
        vk.platform_ext = Some("VK_KHR_wayland_surface".to_string());
        vk.set_platform_sys(7u32);
        vk.ops = Some(Box::new(DummyOps { surface_id: 200 }));
        Ok(())
    }

    fn activate_failing(vk: &mut VlcVkPlatform) -> VlcResult<()> {
        vk.platform_ext = Some("VK_EXT_stale_ext".to_string());
        vk.set_platform_sys(999u32);
        Err(VlcError::Generic("backend unavailable".into()))
    }

    fn record_destroy(_inst: VkInstanceHandle, _surf: VkSurfaceKhr) {
        DESTROY_CALLS.with(|c| c.set(c.get() + 1));
    }

    fn resolve_proc(_inst: VkInstanceHandle, name: &str) -> Option<VkDestroySurfaceFn> {
        if name == "vkDestroySurfaceKHR" {
            Some(record_destroy)
        } else {
            None
        }
    }

    #[test]
    fn test_create_and_release_explicit_module() {
        CLOSE_CALLS.with(|c| c.set(0));

        let mut registry = VlcVkPlatformRegistry::new();
        registry.register(VlcVkPlatformModule::new("wayland", 100, activate_wayland));
        registry.register(VlcVkPlatformModule::new("x11", 50, activate_x11));

        let wnd = VlcWindow::new(1, "xid", "VLC Video");
        let mut vk = vlc_vk_platform_create(wnd, Some("x11"), &registry)
            .expect("explicit x11 module should activate");

        assert_eq!(vk.module_name.as_deref(), Some("x11"));
        assert_eq!(vk.platform_ext.as_deref(), Some("VK_KHR_xcb_surface"));

        let inst = VlcVkInstance::new(VkInstanceHandle(10), Some(resolve_proc));
        let surface = vlc_vk_create_surface(&mut vk, &inst).expect("surface should be created");
        assert_eq!(surface, VkSurfaceKhr(152));

        vlc_vk_platform_release(vk);
        assert_eq!(CLOSE_CALLS.with(|c| c.get()), 1);
    }

    #[test]
    fn test_create_any_falls_back_by_score_and_clears_failed_state() {
        CLOSE_CALLS.with(|c| c.set(0));

        let mut registry = VlcVkPlatformRegistry::new();
        registry.register(VlcVkPlatformModule::new("broken", 200, activate_failing));
        registry.register(VlcVkPlatformModule::new("wayland", 100, activate_wayland));

        let wnd = VlcWindow::new(2, "wayland", "Main");
        let vk = vlc_vk_platform_create(wnd, Some("any"), &registry)
            .expect("fallback to wayland should succeed");

        assert_eq!(vk.module_name.as_deref(), Some("wayland"));
        assert_eq!(vk.platform_ext.as_deref(), Some("VK_KHR_wayland_surface"));
        assert_eq!(vk.platform_sys_ref::<u32>(), Some(&7));

        vlc_vk_platform_release(vk);
        assert_eq!(CLOSE_CALLS.with(|c| c.get()), 1);
    }

    #[test]
    fn test_create_unknown_module_fails_strictly() {
        let mut registry = VlcVkPlatformRegistry::new();
        registry.register(VlcVkPlatformModule::new("wayland", 100, activate_wayland));

        let wnd = VlcWindow::new(3, "win32", "Window");
        let err = vlc_vk_platform_create(wnd, Some("win32"), &registry)
            .expect_err("strict module lookup should not fall back to wayland");
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn test_vlc_vk_start_forwards_result_and_resets_on_error() {
        let wnd = VlcWindow::new(4, "dummy", "Test");
        let mut vk = VlcVkPlatform::new_unloaded(wnd);

        let err = vlc_vk_start(activate_failing, true, &mut vk)
            .expect_err("failing activation should propagate error");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(vk.platform_ext.is_none());
        assert!(vk.platform_sys.is_none());
        assert!(vk.ops.is_none());

        vlc_vk_start(activate_x11, false, &mut vk).expect("x11 activation should succeed");
        assert_eq!(vk.platform_ext.as_deref(), Some("VK_KHR_xcb_surface"));
    }

    #[test]
    fn test_destroy_surface_resolves_symbol() {
        DESTROY_CALLS.with(|c| c.set(0));

        let inst = VlcVkInstance::new(VkInstanceHandle(77), Some(resolve_proc));
        vlc_vk_destroy_surface(&inst, VkSurfaceKhr(88))
            .expect("vkDestroySurfaceKHR should resolve and run");
        assert_eq!(DESTROY_CALLS.with(|c| c.get()), 1);

        let empty_inst = VlcVkInstance::default();
        let err = vlc_vk_destroy_surface(&empty_inst, VkSurfaceKhr(88))
            .expect_err("missing proc addr must fail");
        assert!(matches!(err, VlcError::Unsupported(_)));
    }
}
