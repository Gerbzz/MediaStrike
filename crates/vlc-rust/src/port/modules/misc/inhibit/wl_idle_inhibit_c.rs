//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/wl-idle-inhibit.c`.
//!
//! Wayland idle inhibitor module (`zwp_idle_inhibit_manager_v1`) for VLC media player.
//!
//! # Upstream Provenance
//! - Upstream file: `modules/misc/inhibit/wl-idle-inhibit.c`
//! - Copyright © 2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream VLC module short name (`set_shortname(N_("WL idle"))`).
pub const MODULE_SHORTNAME: &str = "WL idle";
/// Upstream VLC module description (`set_description(N_("Wayland idle inhibitor"))`).
pub const MODULE_DESCRIPTION: &str = "Wayland idle inhibitor";
/// Upstream VLC module subcategory (`set_subcategory(SUBCAT_ADVANCED_MISC)`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_ADVANCED_MISC";
/// Upstream VLC module capability (`set_capability("inhibit", 30)`).
pub const MODULE_CAPABILITY: &str = "inhibit";
/// Upstream VLC module priority score.
pub const MODULE_SCORE: u32 = 30;

/// Wayland idle-inhibit protocol global interface name.
pub const ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE: &str = "zwp_idle_inhibit_manager_v1";
/// Protocol version bound by `wl-idle-inhibit.c`.
pub const ZWP_IDLE_INHIBIT_MANAGER_V1_VERSION: u32 = 1;

/// No inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;
/// Processor is in use - do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// Display is in use - do not blank/lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// Audio playback inhibition mask (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// Video playback inhibition mask (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Static VLC module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: u32,
}

/// Module descriptor instance for `wl-idle-inhibit.c`.
pub const MODULE_DESCRIPTOR: VlcModuleDescriptor = VlcModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: MODULE_SUBCATEGORY,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Window handle type (`enum vlc_window_type` from `include/vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
    Dcomp,
    Kms,
    Mmal,
}

/// Opaque Wayland object identifier.
pub type WlObjectId = u32;

/// Handle to a Wayland surface (`struct wl_surface *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlSurface(pub WlObjectId);

/// Handle to a Wayland event queue (`struct wl_event_queue *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlEventQueueId(pub WlObjectId);

/// Handle to a Wayland registry proxy (`struct wl_registry *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlRegistryId(pub WlObjectId);

/// Handle to `struct zwp_idle_inhibit_manager_v1 *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ZwpIdleInhibitManagerV1(pub WlObjectId);

/// Handle to `struct zwp_idle_inhibitor_v1 *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ZwpIdleInhibitorV1(pub WlObjectId);

/// Global object advertisement received from `wl_registry`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlGlobal {
    pub name: u32,
    pub interface: String,
    pub version: u32,
}

/// Safe pure-Rust abstraction of the Wayland client calls used by `wl-idle-inhibit.c`.
pub trait WaylandDisplay {
    /// Mirrors `wl_display_create_queue`.
    fn create_queue(&mut self) -> Option<WlEventQueueId>;
    /// Mirrors `wl_event_queue_destroy`.
    fn destroy_queue(&mut self, queue: WlEventQueueId);
    /// Mirrors `wl_display_get_registry`.
    fn get_registry(&mut self) -> Option<WlRegistryId>;
    /// Mirrors `wl_proxy_set_queue((struct wl_proxy *)registry, queue)`.
    fn set_registry_queue(&mut self, registry: WlRegistryId, queue: WlEventQueueId);
    /// Mirrors `wl_display_roundtrip_queue(display, queue)`, returning advertised globals.
    fn roundtrip_queue(&mut self, queue: WlEventQueueId) -> Vec<WlGlobal>;
    /// Mirrors `wl_registry_bind(registry, name, iface, version)`.
    fn bind_idle_inhibit_manager(
        &mut self,
        registry: WlRegistryId,
        name: u32,
        interface: &str,
        version: u32,
    ) -> Option<ZwpIdleInhibitManagerV1>;
    /// Mirrors `wl_registry_destroy`.
    fn destroy_registry(&mut self, registry: WlRegistryId);
    /// Mirrors `zwp_idle_inhibit_manager_v1_create_inhibitor`.
    fn create_inhibitor(
        &mut self,
        manager: ZwpIdleInhibitManagerV1,
        surface: WlSurface,
    ) -> Option<ZwpIdleInhibitorV1>;
    /// Mirrors `zwp_idle_inhibitor_v1_destroy`.
    fn destroy_inhibitor(&mut self, inhibitor: ZwpIdleInhibitorV1);
    /// Mirrors `zwp_idle_inhibit_manager_v1_destroy`.
    fn destroy_manager(&mut self, manager: ZwpIdleInhibitManagerV1);
    /// Mirrors `wl_display_flush`.
    fn flush(&mut self);
}

/// Recorded Wayland protocol operation for deterministic state inspection and testing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WaylandOp {
    CreateQueue(WlEventQueueId),
    DestroyQueue(WlEventQueueId),
    GetRegistry(WlRegistryId),
    SetRegistryQueue {
        registry: WlRegistryId,
        queue: WlEventQueueId,
    },
    RoundtripQueue(WlEventQueueId),
    BindIdleInhibitManager {
        registry: WlRegistryId,
        name: u32,
        interface: String,
        version: u32,
        manager: ZwpIdleInhibitManagerV1,
    },
    DestroyRegistry(WlRegistryId),
    CreateInhibitor {
        manager: ZwpIdleInhibitManagerV1,
        surface: WlSurface,
        inhibitor: ZwpIdleInhibitorV1,
    },
    DestroyInhibitor(ZwpIdleInhibitorV1),
    DestroyManager(ZwpIdleInhibitManagerV1),
    Flush,
}

/// In-memory pure-Rust Wayland display backend modeling `wl_display`, `wl_registry`,
/// `wl_event_queue`, and `zwp_idle_inhibit_manager_v1` state transitions.
#[derive(Debug)]
pub struct InMemoryWaylandDisplay {
    next_id: WlObjectId,
    globals: Vec<WlGlobal>,
    active_queues: Vec<WlEventQueueId>,
    active_registries: Vec<(WlRegistryId, Option<WlEventQueueId>)>,
    active_managers: Vec<ZwpIdleInhibitManagerV1>,
    active_inhibitors: Vec<(ZwpIdleInhibitorV1, WlSurface)>,
    ops: Vec<WaylandOp>,
    fail_create_queue: bool,
    fail_get_registry: bool,
    fail_create_inhibitor: bool,
}

impl Default for InMemoryWaylandDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryWaylandDisplay {
    /// Creates an empty Wayland display state.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            globals: Vec::new(),
            active_queues: Vec::new(),
            active_registries: Vec::new(),
            active_managers: Vec::new(),
            active_inhibitors: Vec::new(),
            ops: Vec::new(),
            fail_create_queue: false,
            fail_get_registry: false,
            fail_create_inhibitor: false,
        }
    }

    /// Creates a Wayland display advertising `zwp_idle_inhibit_manager_v1`.
    pub fn with_idle_inhibit_manager() -> Self {
        let mut display = Self::new();
        display.add_global(1, ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE, ZWP_IDLE_INHIBIT_MANAGER_V1_VERSION);
        display
    }

    fn alloc_id(&mut self) -> WlObjectId {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Advertises a compositor global in the registry.
    pub fn add_global(&mut self, name: u32, interface: impl Into<String>, version: u32) {
        self.globals.push(WlGlobal {
            name,
            interface: interface.into(),
            version,
        });
    }

    /// Removes a compositor global by numeric name.
    pub fn remove_global(&mut self, name: u32) {
        self.globals.retain(|g| g.name != name);
    }

    /// Configures whether `wl_display_create_queue` fails (returns `None`).
    pub fn set_fail_create_queue(&mut self, fail: bool) {
        self.fail_create_queue = fail;
    }

    /// Configures whether `wl_display_get_registry` fails (returns `None`).
    pub fn set_fail_get_registry(&mut self, fail: bool) {
        self.fail_get_registry = fail;
    }

    /// Configures whether `zwp_idle_inhibit_manager_v1_create_inhibitor` fails (returns `None`).
    pub fn set_fail_create_inhibitor(&mut self, fail: bool) {
        self.fail_create_inhibitor = fail;
    }

    /// Returns the currently active inhibitors and their target surfaces.
    pub fn active_inhibitors(&self) -> &[(ZwpIdleInhibitorV1, WlSurface)] {
        &self.active_inhibitors
    }

    /// Returns the currently active event queues.
    pub fn active_queues(&self) -> &[WlEventQueueId] {
        &self.active_queues
    }

    /// Returns the currently active registries.
    pub fn active_registries(&self) -> &[(WlRegistryId, Option<WlEventQueueId>)] {
        &self.active_registries
    }

    /// Returns the currently active managers.
    pub fn active_managers(&self) -> &[ZwpIdleInhibitManagerV1] {
        &self.active_managers
    }

    /// Returns all Wayland protocol operations executed on this display.
    pub fn ops(&self) -> &[WaylandOp] {
        &self.ops
    }
}

impl WaylandDisplay for InMemoryWaylandDisplay {
    fn create_queue(&mut self) -> Option<WlEventQueueId> {
        if self.fail_create_queue {
            return None;
        }
        let id = WlEventQueueId(self.alloc_id());
        self.active_queues.push(id);
        self.ops.push(WaylandOp::CreateQueue(id));
        Some(id)
    }

    fn destroy_queue(&mut self, queue: WlEventQueueId) {
        self.active_queues.retain(|&q| q != queue);
        self.ops.push(WaylandOp::DestroyQueue(queue));
    }

    fn get_registry(&mut self) -> Option<WlRegistryId> {
        if self.fail_get_registry {
            return None;
        }
        let id = WlRegistryId(self.alloc_id());
        self.active_registries.push((id, None));
        self.ops.push(WaylandOp::GetRegistry(id));
        Some(id)
    }

    fn set_registry_queue(&mut self, registry: WlRegistryId, queue: WlEventQueueId) {
        for (reg, q) in &mut self.active_registries {
            if *reg == registry {
                *q = Some(queue);
            }
        }
        self.ops.push(WaylandOp::SetRegistryQueue { registry, queue });
    }

    fn roundtrip_queue(&mut self, queue: WlEventQueueId) -> Vec<WlGlobal> {
        self.ops.push(WaylandOp::RoundtripQueue(queue));
        self.globals.clone()
    }

    fn bind_idle_inhibit_manager(
        &mut self,
        registry: WlRegistryId,
        name: u32,
        interface: &str,
        version: u32,
    ) -> Option<ZwpIdleInhibitManagerV1> {
        if interface != ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE {
            return None;
        }
        let has_global = self
            .globals
            .iter()
            .any(|g| g.name == name && g.interface == interface);
        if !has_global {
            return None;
        }
        let manager = ZwpIdleInhibitManagerV1(self.alloc_id());
        self.active_managers.push(manager);
        self.ops.push(WaylandOp::BindIdleInhibitManager {
            registry,
            name,
            interface: interface.to_string(),
            version,
            manager,
        });
        Some(manager)
    }

    fn destroy_registry(&mut self, registry: WlRegistryId) {
        self.active_registries.retain(|(reg, _)| *reg != registry);
        self.ops.push(WaylandOp::DestroyRegistry(registry));
    }

    fn create_inhibitor(
        &mut self,
        manager: ZwpIdleInhibitManagerV1,
        surface: WlSurface,
    ) -> Option<ZwpIdleInhibitorV1> {
        if self.fail_create_inhibitor || !self.active_managers.contains(&manager) {
            return None;
        }
        let inhibitor = ZwpIdleInhibitorV1(self.alloc_id());
        self.active_inhibitors.push((inhibitor, surface));
        self.ops.push(WaylandOp::CreateInhibitor {
            manager,
            surface,
            inhibitor,
        });
        Some(inhibitor)
    }

    fn destroy_inhibitor(&mut self, inhibitor: ZwpIdleInhibitorV1) {
        self.active_inhibitors.retain(|(inh, _)| *inh != inhibitor);
        self.ops.push(WaylandOp::DestroyInhibitor(inhibitor));
    }

    fn destroy_manager(&mut self, manager: ZwpIdleInhibitManagerV1) {
        self.active_managers.retain(|&m| m != manager);
        self.ops.push(WaylandOp::DestroyManager(manager));
    }

    fn flush(&mut self) {
        self.ops.push(WaylandOp::Flush);
    }
}

/// Parent `vlc_window_t` handle passed to the inhibitor module.
#[derive(Clone)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub wl_display: Option<Arc<Mutex<dyn WaylandDisplay + Send + Sync>>>,
    pub wl_surface: Option<WlSurface>,
}

impl std::fmt::Debug for VlcWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcWindow")
            .field("window_type", &self.window_type)
            .field("has_wl_display", &self.wl_display.is_some())
            .field("wl_surface", &self.wl_surface)
            .finish()
    }
}

impl VlcWindow {
    /// Constructs a Wayland-backed `VlcWindow`.
    pub fn new_wayland(
        display: Arc<Mutex<dyn WaylandDisplay + Send + Sync>>,
        surface: WlSurface,
    ) -> Self {
        Self {
            window_type: VlcWindowType::Wayland,
            wl_display: Some(display),
            wl_surface: Some(surface),
        }
    }

    /// Constructs a non-Wayland `VlcWindow`.
    pub fn new_non_wayland(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            wl_display: None,
            wl_surface: None,
        }
    }
}

/// Private state (`struct vlc_inhibit_sys`) for the Wayland idle inhibitor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInhibitSys {
    pub eventq: WlEventQueueId,
    pub manager: ZwpIdleInhibitManagerV1,
    pub inhibitor: Option<ZwpIdleInhibitorV1>,
}

/// Ports `registry_global_cb` from `wl-idle-inhibit.c`.
///
/// Binds `zwp_idle_inhibit_manager_v1` at version 1 whenever advertised by `wl_registry`.
pub fn registry_global_cb(
    display: &mut dyn WaylandDisplay,
    manager_slot: &mut Option<ZwpIdleInhibitManagerV1>,
    registry: WlRegistryId,
    name: u32,
    iface: &str,
    _vers: u32,
) {
    if iface == ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE {
        *manager_slot = display.bind_idle_inhibit_manager(
            registry,
            name,
            ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE,
            ZWP_IDLE_INHIBIT_MANAGER_V1_VERSION,
        );
    }
}

/// Ports `registry_global_remove_cb` from `wl-idle-inhibit.c` (explicit no-op).
pub fn registry_global_remove_cb(_registry: WlRegistryId, _name: u32) {}

/// Active Wayland idle inhibitor instance (`vlc_inhibit_t` + `vlc_inhibit_sys_t`).
pub struct VlcInhibit {
    window: VlcWindow,
    sys: VlcInhibitSys,
    closed: bool,
}

impl std::fmt::Debug for VlcInhibit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcInhibit")
            .field("window", &self.window)
            .field("sys", &self.sys)
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcInhibit {
    /// Opens and binds the Wayland idle inhibitor (`Open` in `wl-idle-inhibit.c`).
    ///
    /// Returns:
    /// - `Err(VlcError::Generic(_))` if the window is not `VlcWindowType::Wayland`,
    ///   has no Wayland display/surface, registry acquisition fails, or
    ///   `zwp_idle_inhibit_manager_v1` is not advertised.
    /// - `Err(VlcError::NoMem)` if `wl_display_create_queue` fails.
    pub fn open(window: VlcWindow) -> VlcResult<Self> {
        if window.window_type != VlcWindowType::Wayland {
            return Err(VlcError::Generic(
                "window is not of type VLC_WINDOW_TYPE_WAYLAND".to_string(),
            ));
        }

        let display_arc = window
            .wl_display
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing wl_display on Wayland window".to_string()))?
            .clone();

        if window.wl_surface.is_none() {
            return Err(VlcError::Generic(
                "missing wl_surface handle on Wayland window".to_string(),
            ));
        }

        let mut display = display_arc
            .lock()
            .map_err(|_| VlcError::Generic("wl_display mutex poisoned".to_string()))?;

        let eventq = display.create_queue().ok_or(VlcError::NoMem)?;

        let Some(registry) = display.get_registry() else {
            display.destroy_queue(eventq);
            return Err(VlcError::Generic(
                "wl_display_get_registry failed".to_string(),
            ));
        };

        display.set_registry_queue(registry, eventq);
        let globals = display.roundtrip_queue(eventq);

        let mut manager: Option<ZwpIdleInhibitManagerV1> = None;
        for global in &globals {
            registry_global_cb(
                &mut *display,
                &mut manager,
                registry,
                global.name,
                &global.interface,
                global.version,
            );
        }

        display.destroy_registry(registry);

        let Some(manager) = manager else {
            display.destroy_queue(eventq);
            return Err(VlcError::Generic(
                "zwp_idle_inhibit_manager_v1 global not available".to_string(),
            ));
        };

        drop(display);

        Ok(Self {
            window,
            sys: VlcInhibitSys {
                eventq,
                manager,
                inhibitor: None,
            },
            closed: false,
        })
    }

    /// Updates the idle inhibition state (`Inhibit` in `wl-idle-inhibit.c`).
    ///
    /// Destroys any existing `zwp_idle_inhibitor_v1`, and if `(mask & VLC_INHIBIT_DISPLAY) != 0`,
    /// creates a fresh inhibitor on the window's Wayland surface.
    pub fn inhibit(&mut self, mask: u32) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic("inhibitor already closed".to_string()));
        }

        let display_arc = self
            .window
            .wl_display
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing wl_display".to_string()))?;
        let surface = self
            .window
            .wl_surface
            .ok_or_else(|| VlcError::Generic("missing wl_surface".to_string()))?;

        let mut display = display_arc
            .lock()
            .map_err(|_| VlcError::Generic("wl_display mutex poisoned".to_string()))?;

        let suspend = (mask & VLC_INHIBIT_DISPLAY) != 0;

        if let Some(inhibitor) = self.sys.inhibitor.take() {
            display.destroy_inhibitor(inhibitor);
        }

        if suspend {
            self.sys.inhibitor = display.create_inhibitor(self.sys.manager, surface);
        }

        Ok(())
    }

    /// Returns whether a Wayland idle inhibitor is currently active.
    pub fn is_inhibited(&self) -> bool {
        self.sys.inhibitor.is_some()
    }

    /// Returns the internal Wayland inhibitor state (`vlc_inhibit_sys_t`).
    pub fn sys(&self) -> &VlcInhibitSys {
        &self.sys
    }

    /// Returns the associated window.
    pub fn window(&self) -> &VlcWindow {
        &self.window
    }

    fn cleanup(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;

        let display_arc = self
            .window
            .wl_display
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing wl_display".to_string()))?;
        let mut display = display_arc
            .lock()
            .map_err(|_| VlcError::Generic("wl_display mutex poisoned".to_string()))?;

        if let Some(inhibitor) = self.sys.inhibitor.take() {
            display.destroy_inhibitor(inhibitor);
        }
        display.destroy_manager(self.sys.manager);
        display.flush();
        display.destroy_queue(self.sys.eventq);

        Ok(())
    }

    /// Closes the module and tears down Wayland resources (`Close` in `wl-idle-inhibit.c`).
    pub fn close(mut self) -> VlcResult<()> {
        self.cleanup()
    }
}

impl Drop for VlcInhibit {
    fn drop(&mut self) {
        let _ = self.cleanup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_invalid_windows_and_errors() {
        // Non-Wayland window fails with VLC_EGENERIC
        let x11_win = VlcWindow::new_non_wayland(VlcWindowType::Xid);
        assert!(matches!(VlcInhibit::open(x11_win), Err(VlcError::Generic(_))));

        // Queue allocation failure returns VLC_ENOMEM
        let disp_nomem = Arc::new(Mutex::new(InMemoryWaylandDisplay::with_idle_inhibit_manager()));
        disp_nomem.lock().unwrap().set_fail_create_queue(true);
        let win_nomem = VlcWindow::new_wayland(disp_nomem, WlSurface(42));
        assert_eq!(VlcInhibit::open(win_nomem).unwrap_err(), VlcError::NoMem);

        // Registry failure cleans up the allocated queue and returns VLC_EGENERIC
        let disp_noreg = Arc::new(Mutex::new(InMemoryWaylandDisplay::with_idle_inhibit_manager()));
        disp_noreg.lock().unwrap().set_fail_get_registry(true);
        let win_noreg = VlcWindow::new_wayland(disp_noreg.clone(), WlSurface(42));
        assert!(matches!(VlcInhibit::open(win_noreg), Err(VlcError::Generic(_))));
        assert!(disp_noreg.lock().unwrap().active_queues().is_empty());

        // Missing zwp_idle_inhibit_manager_v1 cleans up registry and queue
        let disp_nomgr = Arc::new(Mutex::new(InMemoryWaylandDisplay::new()));
        let win_nomgr = VlcWindow::new_wayland(disp_nomgr.clone(), WlSurface(42));
        assert!(matches!(VlcInhibit::open(win_nomgr), Err(VlcError::Generic(_))));
        let guard = disp_nomgr.lock().unwrap();
        assert!(guard.active_queues().is_empty());
        assert!(guard.active_registries().is_empty());
    }

    #[test]
    fn open_inhibit_toggle_and_close_lifecycle() {
        let surface = WlSurface(77);
        let disp = Arc::new(Mutex::new(InMemoryWaylandDisplay::with_idle_inhibit_manager()));
        let window = VlcWindow::new_wayland(disp.clone(), surface);

        let mut ih = VlcInhibit::open(window).expect("Wayland idle inhibitor should open");
        assert!(!ih.is_inhibited());

        // Enable display inhibition
        ih.inhibit(VLC_INHIBIT_DISPLAY).unwrap();
        assert!(ih.is_inhibited());
        let first_inhibitor = ih.sys().inhibitor.expect("first inhibitor created");
        assert_eq!(disp.lock().unwrap().active_inhibitors(), &[(first_inhibitor, surface)]);

        // Re-inhibiting with VLC_INHIBIT_VIDEO destroys old inhibitor and creates a new one
        ih.inhibit(VLC_INHIBIT_VIDEO).unwrap();
        assert!(ih.is_inhibited());
        let second_inhibitor = ih.sys().inhibitor.expect("second inhibitor created");
        assert_ne!(first_inhibitor, second_inhibitor);
        assert_eq!(disp.lock().unwrap().active_inhibitors(), &[(second_inhibitor, surface)]);

        // Close destroys active inhibitor, manager, flushes display, and destroys queue
        ih.close().unwrap();
        let guard = disp.lock().unwrap();
        assert!(guard.active_inhibitors().is_empty());
        assert!(guard.active_managers().is_empty());
        assert!(guard.active_queues().is_empty());
        assert!(guard.ops().contains(&WaylandOp::Flush));

        let n = guard.ops().len();
        assert!(matches!(guard.ops()[n - 4], WaylandOp::DestroyInhibitor(_)));
        assert!(matches!(guard.ops()[n - 3], WaylandOp::DestroyManager(_)));
        assert_eq!(guard.ops()[n - 2], WaylandOp::Flush);
        assert!(matches!(guard.ops()[n - 1], WaylandOp::DestroyQueue(_)));
    }

    #[test]
    fn audio_only_suspend_does_not_inhibit_display() {
        let disp = Arc::new(Mutex::new(InMemoryWaylandDisplay::with_idle_inhibit_manager()));
        let window = VlcWindow::new_wayland(disp.clone(), WlSurface(9));
        let mut ih = VlcInhibit::open(window).unwrap();

        // VLC_INHIBIT_AUDIO / VLC_INHIBIT_SUSPEND has VLC_INHIBIT_DISPLAY == 0
        ih.inhibit(VLC_INHIBIT_AUDIO).unwrap();
        assert!(!ih.is_inhibited());
        assert!(disp.lock().unwrap().active_inhibitors().is_empty());

        // Switching to video creates inhibitor; dropping back to audio-only clears it
        ih.inhibit(VLC_INHIBIT_VIDEO).unwrap();
        assert!(ih.is_inhibited());
        ih.inhibit(VLC_INHIBIT_SUSPEND).unwrap();
        assert!(!ih.is_inhibited());
        assert!(disp.lock().unwrap().active_inhibitors().is_empty());
    }

    #[test]
    fn registry_callbacks_bind_version_one() {
        let mut disp = InMemoryWaylandDisplay::new();
        disp.add_global(10, "wl_compositor", 4);
        disp.add_global(20, ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE, 3);
        let reg = disp.get_registry().unwrap();

        let mut manager = None;
        registry_global_cb(&mut disp, &mut manager, reg, 10, "wl_compositor", 4);
        assert!(manager.is_none());

        registry_global_cb(
            &mut disp,
            &mut manager,
            reg,
            20,
            ZWP_IDLE_INHIBIT_MANAGER_V1_INTERFACE,
            3,
        );
        assert!(manager.is_some());
        assert!(disp.ops().iter().any(|op| matches!(
            op,
            WaylandOp::BindIdleInhibitManager {
                name: 20,
                version: 1,
                ..
            }
        )));

        registry_global_remove_cb(reg, 20);
        disp.destroy_registry(reg);
    }

    #[test]
    fn module_descriptor_and_constants_match_upstream() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "WL idle");
        assert_eq!(MODULE_DESCRIPTOR.description, "Wayland idle inhibitor");
        assert_eq!(MODULE_DESCRIPTOR.subcategory, "SUBCAT_ADVANCED_MISC");
        assert_eq!(MODULE_DESCRIPTOR.capability, "inhibit");
        assert_eq!(MODULE_DESCRIPTOR.score, 30);

        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_SUSPEND, 1);
        assert_eq!(VLC_INHIBIT_DISPLAY, 2);
        assert_eq!(VLC_INHIBIT_AUDIO, 1);
        assert_eq!(VLC_INHIBIT_VIDEO, 3);
    }
}
