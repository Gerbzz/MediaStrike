//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/registry.c`.
//!
//! Wayland client registry common helpers for VLC media player.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/wayland/registry.c` (and `registry.h`)
//! - Copyright © 2019 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{BTreeMap, VecDeque};

use crate::prelude::{VlcError, VlcResult};

/// Default Wayland interface descriptor for `wl_compositor`.
pub const WL_COMPOSITOR_INTERFACE_NAME: &str = "wl_compositor";

/// Default Wayland interface descriptor for `wl_shm`.
pub const WL_SHM_INTERFACE_NAME: &str = "wl_shm";

/// Wayland protocol interface metadata (`struct wl_interface`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WlInterface {
    pub name: &'static str,
    pub version: u32,
}

/// Static interface descriptor matching upstream `wl_compositor_interface`.
pub const WL_COMPOSITOR_INTERFACE: WlInterface = WlInterface {
    name: WL_COMPOSITOR_INTERFACE_NAME,
    version: 4,
};

/// Static interface descriptor matching upstream `wl_shm_interface`.
pub const WL_SHM_INTERFACE: WlInterface = WlInterface {
    name: WL_SHM_INTERFACE_NAME,
    version: 1,
};

/// Wayland event queue identifier (`struct wl_event_queue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WlEventQueue {
    pub id: u64,
}

impl WlEventQueue {
    /// Creates a new event queue descriptor with the given queue identifier.
    pub const fn new(id: u64) -> Self {
        Self { id }
    }
}

/// Bound Wayland client proxy (`struct wl_proxy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlProxy {
    pub name: u32,
    pub interface: String,
    pub version: u32,
    pub queue_id: Option<u64>,
}

/// Bound `wl_compositor` proxy (`struct wl_compositor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlCompositor {
    pub proxy: WlProxy,
}

/// Bound `wl_shm` proxy (`struct wl_shm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlShm {
    pub proxy: WlProxy,
}

/// Events emitted by a Wayland `wl_registry` during enumeration and hotplug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WlRegistryEvent {
    Global {
        name: u32,
        interface: String,
        version: u32,
    },
    GlobalRemove {
        name: u32,
    },
}

/// Internal `wl_registry` proxy handle (`struct wl_registry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlRegistry {
    pub id: u64,
    pub queue_id: Option<u64>,
    pub destroyed: bool,
}

impl WlRegistry {
    fn bind(&self, name: u32, wi: &WlInterface, version: u32) -> WlProxy {
        WlProxy {
            name,
            interface: wi.name.to_owned(),
            version,
            queue_id: self.queue_id,
        }
    }
}

/// Temporary proxy wrapper created via `wl_proxy_create_wrapper`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WlDisplayWrapper {
    queue_id: Option<u64>,
}

/// Pure-Rust Wayland display connection state (`struct wl_display`) used to
/// enumerate registry globals and perform roundtrip queue dispatch.
#[derive(Debug, Clone, Default)]
pub struct WlDisplay {
    next_registry_id: u64,
    events: Vec<WlRegistryEvent>,
    roundtrip_error: Option<String>,
}

impl WlDisplay {
    /// Creates an empty Wayland display model.
    pub fn new() -> Self {
        Self {
            next_registry_id: 1,
            events: Vec::new(),
            roundtrip_error: None,
        }
    }

    /// Advertises a global object on the display (`wl_registry::global`).
    pub fn advertise_global(
        &mut self,
        name: u32,
        interface: impl Into<String>,
        version: u32,
    ) {
        self.events.push(WlRegistryEvent::Global {
            name,
            interface: interface.into(),
            version,
        });
    }

    /// Schedules a global removal event (`wl_registry::global_remove`).
    pub fn remove_global(&mut self, name: u32) {
        self.events.push(WlRegistryEvent::GlobalRemove { name });
    }

    /// Configures `wl_display_roundtrip_queue` to fail with an I/O error.
    pub fn set_roundtrip_error(&mut self, message: impl Into<String>) {
        self.roundtrip_error = Some(message.into());
    }

    fn create_wrapper(&self) -> WlDisplayWrapper {
        WlDisplayWrapper { queue_id: None }
    }

    fn get_registry(&mut self, wrapper: &WlDisplayWrapper) -> WlRegistry {
        let id = self.next_registry_id;
        self.next_registry_id = self.next_registry_id.saturating_add(1);
        WlRegistry {
            id,
            queue_id: wrapper.queue_id,
            destroyed: false,
        }
    }

    fn roundtrip_queue(
        &self,
        _queue: Option<&WlEventQueue>,
        registry: &mut VlcWlRegistry,
    ) -> VlcResult<()> {
        if let Some(err) = &self.roundtrip_error {
            return Err(VlcError::Io(err.clone()));
        }
        for event in &self.events {
            match event {
                WlRegistryEvent::Global {
                    name,
                    interface,
                    version,
                } => {
                    registry.registry_global_cb(*name, interface, *version);
                }
                WlRegistryEvent::GlobalRemove { name } => {
                    registry.registry_global_remove_cb(*name);
                }
            }
        }
        Ok(())
    }
}

/// Global entry stored per name and linked into an interface's global list
/// (`struct vlc_wl_global`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct VlcWlGlobal {
    name: u32,
    version: u32,
    interface: String,
}

/// Interface bucket tracking advertised globals of the same interface name
/// (`struct vlc_wl_interface`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct VlcWlInterface {
    /// Ordered with the most recently added global at the front, mirroring
    /// `wl_list_insert(&vi->globals, &vg->node)` in upstream C.
    globals: VecDeque<u32>,
}

/// Wayland client registry wrapper indexing advertised globals by interface
/// name and by numeric global ID (`struct vlc_wl_registry`).
#[derive(Debug, Clone)]
pub struct VlcWlRegistry {
    registry: WlRegistry,
    interfaces: BTreeMap<String, VlcWlInterface>,
    names: BTreeMap<u32, VlcWlGlobal>,
}

impl VlcWlRegistry {
    /// Creates a registry handle bound to `display` and `queue`, and performs
    /// the initial roundtrip to enumerate all advertised globals.
    ///
    /// Mirrors `vlc_wl_registry_get`.
    pub fn get(display: &mut WlDisplay, queue: Option<&WlEventQueue>) -> VlcResult<Self> {
        let mut wrapper = display.create_wrapper();
        wrapper.queue_id = queue.map(|q| q.id);
        let registry = display.get_registry(&wrapper);
        // `wrapper` is destroyed here (`wl_proxy_wrapper_destroy`).

        let mut vr = Self {
            registry,
            interfaces: BTreeMap::new(),
            names: BTreeMap::new(),
        };

        if let Err(err) = display.roundtrip_queue(queue, &mut vr) {
            vr.destroy();
            return Err(err);
        }

        Ok(vr)
    }

    /// Destroys the registry and tears down all tracked globals and interfaces.
    ///
    /// Mirrors `vlc_wl_registry_destroy`.
    pub fn destroy(mut self) {
        self.registry.destroyed = true;

        // Equivalent to `tdestroy(vr->names, name_destroy)`: remove every global
        // from its interface list before destroying interface records.
        let names = std::mem::take(&mut self.names);
        for (name, vg) in names {
            if let Some(vi) = self.interfaces.get_mut(&vg.interface) {
                vi.globals.retain(|&n| n != name);
            }
        }

        // Equivalent to `tdestroy(vr->interfaces, interface_destroy)`: verify
        // every interface's global list is empty.
        let interfaces = std::mem::take(&mut self.interfaces);
        for (_key, vi) in interfaces {
            debug_assert!(vi.globals.is_empty());
        }
    }

    /// Handles a `wl_registry::global` event (`registry_global_cb`).
    pub fn registry_global_cb(&mut self, name: u32, iface: &str, vers: u32) {
        let vi = self
            .interfaces
            .entry(iface.to_owned())
            .or_default();

        // Mirrors `tsearch(vg, &vr->names, vwncmp)` checking `*pvg != vg`:
        // if the display server sends a duplicate global ID, drop the new
        // entry and preserve the existing one.
        if self.names.contains_key(&name) {
            return;
        }

        vi.globals.push_front(name);
        self.names.insert(
            name,
            VlcWlGlobal {
                name,
                version: vers,
                interface: iface.to_owned(),
            },
        );
    }

    /// Handles a `wl_registry::global_remove` event (`registry_global_remove_cb`).
    pub fn registry_global_remove_cb(&mut self, name: u32) {
        if let Some(vg) = self.names.remove(&name) {
            if let Some(vi) = self.interfaces.get_mut(&vg.interface) {
                vi.globals.retain(|&n| n != name);
            }
        }
    }

    fn find_global(&self, interface: &str) -> Option<&VlcWlGlobal> {
        let vi = self.interfaces.get(interface)?;
        let &first_name = vi.globals.front()?;
        self.names.get(&first_name)
    }

    /// Returns the advertised version of `interface`, or `0` if absent.
    ///
    /// Mirrors `vlc_wl_interface_get_version`.
    pub fn interface_get_version(&self, interface: &str) -> u32 {
        self.find_global(interface).map_or(0, |vg| vg.version)
    }

    /// Binds `interface` using `wi` and optional requested `version`.
    ///
    /// If `version` is `None`, version `1` is requested. If the requested
    /// version exceeds the advertised global version, the version is clamped to
    /// the advertised version (and written back through `version` when `Some`).
    ///
    /// Mirrors `vlc_wl_interface_bind`.
    pub fn interface_bind(
        &self,
        interface: &str,
        wi: &WlInterface,
        version: Option<&mut u32>,
    ) -> Option<WlProxy> {
        let vg = self.find_global(interface)?;
        let mut vers = match version.as_deref() {
            Some(&v) => v,
            None => 1,
        };

        if vers > vg.version {
            vers = vg.version;
            if let Some(v_ref) = version {
                *v_ref = vers;
            }
        }

        Some(self.registry.bind(vg.name, wi, vers))
    }

    /// Binds the `wl_compositor` global if advertised.
    ///
    /// Mirrors `vlc_wl_compositor_get`.
    pub fn compositor_get(&self) -> Option<WlCompositor> {
        self.interface_bind(WL_COMPOSITOR_INTERFACE_NAME, &WL_COMPOSITOR_INTERFACE, None)
            .map(|proxy| WlCompositor { proxy })
    }

    /// Binds the `wl_shm` global if advertised.
    ///
    /// Mirrors `vlc_wl_shm_get`.
    pub fn shm_get(&self) -> Option<WlShm> {
        self.interface_bind(WL_SHM_INTERFACE_NAME, &WL_SHM_INTERFACE, None)
            .map(|proxy| WlShm { proxy })
    }

    /// Returns the number of currently registered global IDs.
    pub fn global_count(&self) -> usize {
        self.names.len()
    }

    /// Returns the event queue ID associated with the underlying `wl_registry`.
    pub fn queue_id(&self) -> Option<u64> {
        self.registry.queue_id
    }
}

/// Creates a [`VlcWlRegistry`] for `display` on `queue`.
pub fn vlc_wl_registry_get(
    display: &mut WlDisplay,
    queue: Option<&WlEventQueue>,
) -> VlcResult<VlcWlRegistry> {
    VlcWlRegistry::get(display, queue)
}

/// Destroys a [`VlcWlRegistry`].
pub fn vlc_wl_registry_destroy(vr: VlcWlRegistry) {
    vr.destroy();
}

/// Returns the advertised version of `interface`, or `0` if not present.
pub fn vlc_wl_interface_get_version(vr: &VlcWlRegistry, interface: &str) -> u32 {
    vr.interface_get_version(interface)
}

/// Binds `interface` with descriptor `wi` and optional `version` negotiation.
pub fn vlc_wl_interface_bind(
    vr: &VlcWlRegistry,
    interface: &str,
    wi: &WlInterface,
    version: Option<&mut u32>,
) -> Option<WlProxy> {
    vr.interface_bind(interface, wi, version)
}

/// Binds `wl_compositor` from `vr`.
pub fn vlc_wl_compositor_get(vr: &VlcWlRegistry) -> Option<WlCompositor> {
    vr.compositor_get()
}

/// Binds `wl_shm` from `vr`.
pub fn vlc_wl_shm_get(vr: &VlcWlRegistry) -> Option<WlShm> {
    vr.shm_get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_enumerates_and_binds_compositor_and_shm() {
        let mut display = WlDisplay::new();
        display.advertise_global(1, "wl_compositor", 4);
        display.advertise_global(2, "wl_shm", 1);
        let queue = WlEventQueue::new(42);

        let vr = vlc_wl_registry_get(&mut display, Some(&queue)).expect("roundtrip succeeds");
        assert_eq!(vr.queue_id(), Some(42));
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_compositor"), 4);
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_shm"), 1);
        assert_eq!(vlc_wl_interface_get_version(&vr, "xdg_wm_base"), 0);

        let comp = vlc_wl_compositor_get(&vr).expect("wl_compositor present");
        assert_eq!(comp.proxy.name, 1);
        assert_eq!(comp.proxy.interface, "wl_compositor");
        assert_eq!(comp.proxy.version, 1);
        assert_eq!(comp.proxy.queue_id, Some(42));

        let shm = vlc_wl_shm_get(&vr).expect("wl_shm present");
        assert_eq!(shm.proxy.name, 2);
        assert_eq!(shm.proxy.interface, "wl_shm");
        assert_eq!(shm.proxy.version, 1);

        vlc_wl_registry_destroy(vr);
    }

    #[test]
    fn interface_bind_clamps_requested_version() {
        let mut display = WlDisplay::new();
        display.advertise_global(7, "wl_compositor", 3);
        let vr = vlc_wl_registry_get(&mut display, None).expect("roundtrip succeeds");

        let mut requested = 6;
        let proxy = vlc_wl_interface_bind(
            &vr,
            "wl_compositor",
            &WL_COMPOSITOR_INTERFACE,
            Some(&mut requested),
        )
        .expect("bind succeeds");

        assert_eq!(requested, 3);
        assert_eq!(proxy.version, 3);
        assert_eq!(proxy.name, 7);
    }

    #[test]
    fn duplicate_names_and_global_removal_preserve_consistency() {
        let mut display = WlDisplay::new();
        display.advertise_global(10, "wl_output", 2);
        display.advertise_global(10, "wl_output", 99);
        display.advertise_global(11, "wl_output", 4);

        let mut vr = vlc_wl_registry_get(&mut display, None).expect("roundtrip succeeds");
        // Most recently added valid global (name 11) is at the head of the list.
        assert_eq!(vr.global_count(), 2);
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 4);

        // Removing head global falls back to remaining earlier global (name 10, version 2).
        vr.registry_global_remove_cb(11);
        assert_eq!(vr.global_count(), 1);
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 2);

        vr.registry_global_remove_cb(10);
        assert_eq!(vr.global_count(), 0);
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 0);
        assert!(vlc_wl_interface_bind(&vr, "wl_output", &WL_COMPOSITOR_INTERFACE, None).is_none());
    }

    #[test]
    fn roundtrip_failure_returns_error() {
        let mut display = WlDisplay::new();
        display.advertise_global(1, "wl_compositor", 4);
        display.set_roundtrip_error("wayland display roundtrip failed");

        let err = vlc_wl_registry_get(&mut display, None).unwrap_err();
        assert_eq!(
            err,
            VlcError::Io("wayland display roundtrip failed".to_owned())
        );
    }
}
