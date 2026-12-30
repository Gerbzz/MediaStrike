//! Pure-Rust port of `videolan/vlc` `modules/video_output/vulkan/platform.h`.
//!
//! Vulkan platform abstraction defining the window-system surface lifecycle
//! (`vlc_vk_platform_t`, `vlc_vk_platform_operations`, `vlc_vk_CreateSurface`,
//! `vlc_vk_DestroySurface`, `vlc_vk_platform_Create`, and
//! `vlc_vk_platform_Release`).
//!
//! Upstream provenance:
//! - File: `modules/video_output/vulkan/platform.h`
//! - Copyright (C) 2018 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Name of the Vulkan surface destruction entry point queried via
/// `get_proc_address` in `vlc_vk_DestroySurface`.
pub const VK_DESTROY_SURFACE_KHR_PROC_NAME: &str = "vkDestroySurfaceKHR";

/// Opaque Vulkan instance handle (`VkInstance`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkInstance(pub u64);

impl VkInstance {
    /// Null Vulkan instance handle (`VK_NULL_HANDLE`).
    pub const NULL: Self = Self(0);

    /// Returns `true` if this handle is `VK_NULL_HANDLE`.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Opaque Vulkan surface handle (`VkSurfaceKHR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VkSurfaceKhr(pub u64);

impl VkSurfaceKhr {
    /// Null Vulkan surface handle (`VK_NULL_HANDLE`).
    pub const NULL: Self = Self(0);

    /// Returns `true` if this handle is `VK_NULL_HANDLE`.
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

/// Function signature corresponding to `PFN_vkDestroySurfaceKHR` without
/// external allocation callback pointers.
pub type VkDestroySurfaceKhrFn = Arc<dyn Fn(VkInstance, VkSurfaceKhr) + Send + Sync>;

/// Resolved Vulkan instance procedure handle returned by
/// `PFN_vkGetInstanceProcAddr`.
#[derive(Clone)]
pub enum VlcVkProc {
    /// Resolved `vkDestroySurfaceKHR` entry point.
    DestroySurfaceKhr(VkDestroySurfaceKhrFn),
    /// Any other named Vulkan instance procedure.
    Named(String),
}

impl fmt::Debug for VlcVkProc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DestroySurfaceKhr(_) => f.write_str("VlcVkProc::DestroySurfaceKhr(<fn>)"),
            Self::Named(name) => f.debug_tuple("VlcVkProc::Named").field(name).finish(),
        }
    }
}

/// Safe callback equivalent to `PFN_vkGetInstanceProcAddr`.
pub type VlcVkGetInstanceProcAddr =
    Arc<dyn Fn(VkInstance, &str) -> Option<VlcVkProc> + Send + Sync>;

/// Vulkan instance abstraction (`vlc_vk_instance_t` from `instance.h`).
#[derive(Clone)]
pub struct VlcVkInstance {
    /// Underlying Vulkan instance handle.
    pub instance: VkInstance,
    /// Instance procedure lookup function (`get_proc_address`).
    pub get_proc_address: VlcVkGetInstanceProcAddr,
}

impl fmt::Debug for VlcVkInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkInstance")
            .field("instance", &self.instance)
            .finish_non_exhaustive()
    }
}

impl VlcVkInstance {
    /// Creates a new `VlcVkInstance` wrapping `instance` and `get_proc_address`.
    pub fn new(instance: VkInstance, get_proc_address: VlcVkGetInstanceProcAddr) -> Self {
        Self {
            instance,
            get_proc_address,
        }
    }

    /// Resolves a Vulkan instance procedure by name.
    pub fn get_proc(&self, name: &str) -> Option<VlcVkProc> {
        (self.get_proc_address)(self.instance, name)
    }
}

/// Minimal safe representation of `struct vlc_object_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObjectHeader {
    pub parent_id: Option<u64>,
    pub object_type: String,
}

impl VlcObjectHeader {
    /// Creates a new object header for a Vulkan platform object.
    pub fn new(parent_id: Option<u64>, object_type: impl Into<String>) -> Self {
        Self {
            parent_id,
            object_type: object_type.into(),
        }
    }
}

/// Minimal safe representation of `struct vlc_window`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

impl VlcWindow {
    /// Creates a new window descriptor for Vulkan surface creation.
    pub fn new(id: u64, name: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            name: name.into(),
            width,
            height,
        }
    }
}

/// Platform-specific Vulkan state excluding the operations vtable, matching
/// the data fields of `struct vlc_vk_platform_t`.
#[derive(Debug)]
pub struct VlcVkPlatformState {
    // Set by platform initialization (`platform.c`).
    pub obj: VlcObjectHeader,
    pub window: VlcWindow,
    pub module: Option<String>,

    // Set by the platform backend.
    pub platform_sys: Option<Box<dyn Any + Send + Sync>>,
    pub platform_ext: Option<String>,
}

impl VlcVkPlatformState {
    /// Creates an unactivated `VlcVkPlatformState` bound to `window`.
    pub fn new(window: VlcWindow, module: Option<String>) -> Self {
        let parent_id = Some(window.id);
        Self {
            obj: VlcObjectHeader::new(parent_id, "vulkan platform"),
            window,
            module,
            platform_sys: None,
            platform_ext: None,
        }
    }

    /// Stores typed platform-private state in `platform_sys`.
    pub fn set_platform_sys<T: Any + Send + Sync>(&mut self, sys: T) {
        self.platform_sys = Some(Box::new(sys));
    }

    /// Returns a shared reference to `platform_sys` downcast to `T`.
    pub fn platform_sys_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.platform_sys
            .as_deref()
            .and_then(|sys| sys.downcast_ref::<T>())
    }

    /// Returns a mutable reference to `platform_sys` downcast to `T`.
    pub fn platform_sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.platform_sys
            .as_deref_mut()
            .and_then(|sys| sys.downcast_mut::<T>())
    }
}

/// Operations table trait corresponding to `struct vlc_vk_platform_operations`.
pub trait VlcVkPlatformOperations: Send + Sync {
    /// Tears down platform-specific state (`ops->close`).
    fn close(&mut self, state: &mut VlcVkPlatformState);

    /// Creates a Vulkan surface for the platform window (`ops->create_surface`).
    fn create_surface(
        &mut self,
        state: &mut VlcVkPlatformState,
        instance: &VlcVkInstance,
    ) -> VlcResult<VkSurfaceKhr>;
}

/// Function-pointer operations table mirroring `struct vlc_vk_platform_operations`.
#[derive(Copy, Clone)]
pub struct VlcVkPlatformOps {
    pub close: fn(&mut VlcVkPlatformState),
    pub create_surface: fn(&mut VlcVkPlatformState, &VlcVkInstance) -> VlcResult<VkSurfaceKhr>,
}

impl fmt::Debug for VlcVkPlatformOps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkPlatformOps")
            .field("close", &"<fn>")
            .field("create_surface", &"<fn>")
            .finish()
    }
}

impl VlcVkPlatformOperations for VlcVkPlatformOps {
    fn close(&mut self, state: &mut VlcVkPlatformState) {
        (self.close)(state);
    }

    fn create_surface(
        &mut self,
        state: &mut VlcVkPlatformState,
        instance: &VlcVkInstance,
    ) -> VlcResult<VkSurfaceKhr> {
        (self.create_surface)(state, instance)
    }
}

/// Vulkan platform abstraction (`typedef struct vlc_vk_platform_t`).
pub struct VlcVkPlatform {
    /// Platform object, window, module, private state, and extension name.
    pub state: VlcVkPlatformState,
    /// Platform operations vtable (`ops`), set by the platform backend.
    pub ops: Option<Box<dyn VlcVkPlatformOperations>>,
    closed: bool,
}

impl fmt::Debug for VlcVkPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkPlatform")
            .field("state", &self.state)
            .field("has_ops", &self.ops.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcVkPlatform {
    /// Constructs a new unactivated `VlcVkPlatform` for `window`.
    pub fn new(window: VlcWindow, module_name: Option<&str>) -> Self {
        let module = module_name.map(str::to_owned);
        Self {
            state: VlcVkPlatformState::new(window, module),
            ops: None,
            closed: false,
        }
    }

    /// Sets the platform operations implementation and required surface extension.
    pub fn configure(
        &mut self,
        platform_ext: impl Into<String>,
        ops: impl VlcVkPlatformOperations + 'static,
    ) {
        self.state.platform_ext = Some(platform_ext.into());
        self.ops = Some(Box::new(ops));
        self.closed = false;
    }

    /// Returns the Vulkan WSI instance extension required by this platform
    /// (e.g., `"VK_KHR_xcb_surface"`, `"VK_KHR_win32_surface"`).
    pub fn platform_ext(&self) -> Option<&str> {
        self.state.platform_ext.as_deref()
    }

    /// Creates a Vulkan surface using `ops->create_surface`.
    pub fn create_surface(&mut self, instance: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
        vlc_vk_create_surface(self, instance)
    }

    fn close_internal(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(ops) = self.ops.as_mut() {
            ops.close(&mut self.state);
        }
    }
}

impl Drop for VlcVkPlatform {
    fn drop(&mut self) {
        self.close_internal();
    }
}

/// Initializes a Vulkan platform object for `window` and activates it via
/// `activate` (mirroring `vlc_vk_platform_Create`).
pub fn vlc_vk_platform_create<F>(
    window: VlcWindow,
    name: Option<&str>,
    activate: F,
) -> VlcResult<VlcVkPlatform>
where
    F: FnOnce(&mut VlcVkPlatform) -> VlcResult<()>,
{
    let module_name = match name {
        Some("") | None => Some("any"),
        Some(n) => Some(n),
    };
    let mut vk = VlcVkPlatform::new(window, module_name);
    activate(&mut vk)?;
    if vk.ops.is_none() || vk.state.platform_ext.is_none() {
        return Err(VlcError::Generic(
            "vulkan platform activation did not initialize ops and platform_ext".into(),
        ));
    }
    Ok(vk)
}

/// Closes and releases a `VlcVkPlatform` (mirroring `vlc_vk_platform_Release`).
pub fn vlc_vk_platform_release(mut vk: VlcVkPlatform) {
    vk.close_internal();
    drop(vk);
}

/// Creates a Vulkan surface for `vk` and returns it (mirroring
/// `vlc_vk_CreateSurface`).
pub fn vlc_vk_create_surface(
    vk: &mut VlcVkPlatform,
    instance: &VlcVkInstance,
) -> VlcResult<VkSurfaceKhr> {
    if vk.closed {
        return Err(VlcError::InvalidArg(
            "vulkan platform has already been closed".into(),
        ));
    }
    if instance.instance.is_null() {
        return Err(VlcError::InvalidArg(
            "vulkan instance handle must not be null".into(),
        ));
    }
    let ops = vk.ops.as_mut().ok_or_else(|| {
        VlcError::Unsupported("vulkan platform operations are not initialized".into())
    })?;
    ops.create_surface(&mut vk.state, instance)
}

/// Destroys `surface` by resolving `vkDestroySurfaceKHR` from `inst`
/// (mirroring `vlc_vk_DestroySurface`).
pub fn vlc_vk_destroy_surface(inst: &VlcVkInstance, surface: VkSurfaceKhr) -> VlcResult<()> {
    if inst.instance.is_null() {
        return Err(VlcError::InvalidArg(
            "vulkan instance handle must not be null".into(),
        ));
    }
    let proc = inst
        .get_proc(VK_DESTROY_SURFACE_KHR_PROC_NAME)
        .ok_or_else(|| VlcError::NotFound(VK_DESTROY_SURFACE_KHR_PROC_NAME.into()))?;

    match proc {
        VlcVkProc::DestroySurfaceKhr(destroy_fn) => {
            destroy_fn(inst.instance, surface);
            Ok(())
        }
        VlcVkProc::Named(_) => Err(VlcError::BadVar),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug, Default)]
    struct MockSys {
        created_count: usize,
        closed: bool,
    }

    fn mock_close(state: &mut VlcVkPlatformState) {
        if let Some(sys) = state.platform_sys_mut::<MockSys>() {
            sys.closed = true;
        }
    }

    fn mock_create_surface(
        state: &mut VlcVkPlatformState,
        instance: &VlcVkInstance,
    ) -> VlcResult<VkSurfaceKhr> {
        let sys = state
            .platform_sys_mut::<MockSys>()
            .ok_or_else(|| VlcError::NoObj)?;
        sys.created_count += 1;
        Ok(VkSurfaceKhr(instance.instance.0 ^ state.window.id))
    }

    #[test]
    fn platform_create_surface_and_release_lifecycle() {
        let window = VlcWindow::new(42, "main-window", 1920, 1080);
        let mut vk = vlc_vk_platform_create(window, Some("win32"), |platform| {
            platform.state.set_platform_sys(MockSys::default());
            platform.configure(
                "VK_KHR_win32_surface",
                VlcVkPlatformOps {
                    close: mock_close,
                    create_surface: mock_create_surface,
                },
            );
            Ok(())
        })
        .expect("platform activation succeeds");

        assert_eq!(vk.platform_ext(), Some("VK_KHR_win32_surface"));
        assert_eq!(vk.state.module.as_deref(), Some("win32"));

        let instance = VlcVkInstance::new(VkInstance(100), Arc::new(|_, _| None));
        let surface = vlc_vk_create_surface(&mut vk, &instance).expect("surface creation succeeds");
        assert_eq!(surface, VkSurfaceKhr(100 ^ 42));
        assert_eq!(
            vk.state
                .platform_sys_ref::<MockSys>()
                .map(|s| s.created_count),
            Some(1)
        );

        vk.close_internal();
        assert_eq!(
            vk.state.platform_sys_ref::<MockSys>().map(|s| s.closed),
            Some(true)
        );
        assert!(vlc_vk_create_surface(&mut vk, &instance).is_err());

        vlc_vk_platform_release(vk);
    }

    #[test]
    fn destroy_surface_resolves_and_invokes_proc() {
        let destroyed = Arc::new(AtomicUsize::new(0));
        let destroyed_clone = Arc::clone(&destroyed);

        let inst = VlcVkInstance::new(
            VkInstance(0x1234),
            Arc::new(move |_, name| {
                if name == VK_DESTROY_SURFACE_KHR_PROC_NAME {
                    let counter = Arc::clone(&destroyed_clone);
                    Some(VlcVkProc::DestroySurfaceKhr(Arc::new(move |inst, surf| {
                        assert_eq!(inst, VkInstance(0x1234));
                        assert_eq!(surf, VkSurfaceKhr(0x5678));
                        counter.fetch_add(1, Ordering::SeqCst);
                    })))
                } else {
                    None
                }
            }),
        );

        vlc_vk_destroy_surface(&inst, VkSurfaceKhr(0x5678)).expect("surface destroyed");
        assert_eq!(destroyed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn rejects_missing_ops_null_instance_and_missing_proc() {
        let window = VlcWindow::new(7, "test", 640, 480);
        let err = vlc_vk_platform_create(window.clone(), None, |_| Ok(()))
            .expect_err("missing ops/ext should fail");
        assert!(matches!(err, VlcError::Generic(_)));

        let mut uninit = VlcVkPlatform::new(window, None);
        let valid_inst = VlcVkInstance::new(VkInstance(1), Arc::new(|_, _| None));
        assert!(matches!(
            vlc_vk_create_surface(&mut uninit, &valid_inst),
            Err(VlcError::Unsupported(_))
        ));

        let null_inst = VlcVkInstance::new(VkInstance::NULL, Arc::new(|_, _| None));
        assert!(matches!(
            vlc_vk_create_surface(&mut uninit, &null_inst),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_vk_destroy_surface(&null_inst, VkSurfaceKhr(9)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_vk_destroy_surface(&valid_inst, VkSurfaceKhr(9)),
            Err(VlcError::NotFound(_))
        ));
    }
}
