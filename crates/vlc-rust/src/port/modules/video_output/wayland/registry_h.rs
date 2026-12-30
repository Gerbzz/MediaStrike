//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/registry.h`.
//!
//! Wayland client registry common helpers for VLC media player.
//!
//! # Upstream Provenance
//! - File: `modules/video_output/wayland/registry.h` (and companion contracts from `registry.c`)
//! - Copyright © 2019 Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later

use std::collections::{BTreeMap, VecDeque};

use crate::prelude::{VlcError, VlcResult};

/// Standard Wayland interface name for `wl_compositor`.
pub const WL_COMPOSITOR_INTERFACE_NAME: &str = "wl_compositor";

/// Standard Wayland interface name for `wl_shm`.
pub const WL_SHM_INTERFACE_NAME: &str = "wl_shm";

/// Pure-Rust representation of Wayland `struct wl_interface`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WlInterface {
    pub name: &'static str,
    pub version: u32,
}

/// Built-in descriptor for `wl_compositor_interface`.
pub const WL_COMPOSITOR_INTERFACE: WlInterface = WlInterface {
    name: WL_COMPOSITOR_INTERFACE_NAME,
    version: 4,
};

/// Built-in descriptor for `wl_shm_interface`.
pub const WL_SHM_INTERFACE: WlInterface = WlInterface {
    name: WL_SHM_INTERFACE_NAME,
    version: 1,
};

/// Pure-Rust representation of a Wayland event queue (`struct wl_event_queue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlEventQueue {
    pub id: u64,
    pub label: String,
}

impl WlEventQueue {
    /// Creates a new event queue descriptor.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Metadata for a global object advertised by a Wayland compositor (`struct vlc_wl_global`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlGlobal {
    pub name: u32,
    pub version: u32,
    pub interface: String,
}

/// Pure-Rust representation of a bound Wayland proxy (`struct wl_proxy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlProxy {
    pub object_id: u32,
    pub global_name: u32,
    pub interface: String,
    pub version: u32,
    pub queue_id: Option<u64>,
}

/// Pure-Rust representation of a bound `struct wl_compositor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlCompositor {
    pub proxy: WlProxy,
}

impl WlCompositor {
    /// Returns the negotiated `wl_compositor` protocol version.
    pub fn version(&self) -> u32 {
        self.proxy.version
    }

    /// Returns the underlying Wayland proxy handle.
    pub fn proxy(&self) -> &WlProxy {
        &self.proxy
    }
}

/// Pure-Rust representation of a bound `struct wl_shm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlShm {
    pub proxy: WlProxy,
}

impl WlShm {
    /// Returns the negotiated `wl_shm` protocol version.
    pub fn version(&self) -> u32 {
        self.proxy.version
    }

    /// Returns the underlying Wayland proxy handle.
    pub fn proxy(&self) -> &WlProxy {
        &self.proxy
    }
}

/// Pure-Rust representation of a Wayland display connection (`struct wl_display`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WlDisplay {
    connected: bool,
    globals: Vec<WlGlobal>,
}

impl Default for WlDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl WlDisplay {
    /// Creates a connected Wayland display with no advertised globals yet.
    pub fn new() -> Self {
        Self {
            connected: true,
            globals: Vec::new(),
        }
    }

    /// Creates a disconnected Wayland display (roundtrips fail with an I/O error).
    pub fn disconnected() -> Self {
        Self {
            connected: false,
            globals: Vec::new(),
        }
    }

    /// Returns `true` if the display connection is active.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Advertises a global object on the display so registry roundtrips discover it.
    pub fn advertise_global(&mut self, name: u32, interface: impl Into<String>, version: u32) {
        self.globals.push(WlGlobal {
            name,
            version,
            interface: interface.into(),
        });
    }

    /// Retracts a previously advertised global object by numeric `name`.
    pub fn retract_global(&mut self, name: u32) -> bool {
        let before = self.globals.len();
        self.globals.retain(|g| g.name != name);
        self.globals.len() != before
    }

    /// Returns the slice of globals currently advertised by the display.
    pub fn globals(&self) -> &[WlGlobal] {
        &self.globals
    }
}

/// VLC Wayland registry state (`struct vlc_wl_registry`).
///
/// Tracks advertised Wayland globals indexed both by interface name (in LIFO order
/// matching `wl_list_insert` head insertion in upstream `registry.c`) and by global
/// numeric `name`.
#[derive(Debug, Clone)]
pub struct VlcWlRegistry {
    queue_id: Option<u64>,
    interfaces: BTreeMap<String, VecDeque<u32>>,
    names: BTreeMap<u32, WlGlobal>,
    next_proxy_id: u32,
}

impl Default for VlcWlRegistry {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcWlRegistry {
    /// Creates an empty registry optionally associated with `queue`.
    pub fn new(queue: Option<&WlEventQueue>) -> Self {
        Self {
            queue_id: queue.map(|q| q.id),
            interfaces: BTreeMap::new(),
            names: BTreeMap::new(),
            next_proxy_id: 2,
        }
    }

    /// Returns the event queue ID associated with this registry, if any.
    pub fn queue_id(&self) -> Option<u64> {
        self.queue_id
    }

    /// Returns the number of currently registered globals.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Returns `true` if no globals are currently registered.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Returns the number of distinct interface names currently present.
    pub fn interface_count(&self) -> usize {
        self.interfaces.len()
    }

    /// Registers a global advertisement (`registry_global_cb`).
    ///
    /// Rejects empty interface names and duplicate global `name` IDs.
    pub fn global_add(&mut self, name: u32, interface: &str, version: u32) -> bool {
        if interface.is_empty() || self.names.contains_key(&name) {
            return false;
        }

        let global = WlGlobal {
            name,
            version,
            interface: interface.to_owned(),
        };
        self.names.insert(name, global);
        self.interfaces
            .entry(interface.to_owned())
            .or_default()
            .push_front(name);
        true
    }

    /// Removes a previously advertised global by numeric `name` (`registry_global_remove_cb`).
    pub fn global_remove(&mut self, name: u32) -> bool {
        let Some(removed) = self.names.remove(&name) else {
            return false;
        };

        if let Some(list) = self.interfaces.get_mut(&removed.interface) {
            list.retain(|&n| n != name);
            if list.is_empty() {
                self.interfaces.remove(&removed.interface);
            }
        }
        true
    }

    fn find_global(&self, interface: &str) -> Option<&WlGlobal> {
        let list = self.interfaces.get(interface)?;
        let &head_name = list.front()?;
        self.names.get(&head_name)
    }

    /// Clears all tracked globals and interface indices.
    pub fn clear(&mut self) {
        self.names.clear();
        self.interfaces.clear();
    }
}

/// Acquires a Wayland registry for `display` on optional `queue` and completes
/// initial global enumeration (`vlc_wl_registry_get`).
pub fn vlc_wl_registry_get(
    display: &WlDisplay,
    queue: Option<&WlEventQueue>,
) -> VlcResult<VlcWlRegistry> {
    if !display.is_connected() {
        return Err(VlcError::Io(
            "wayland display roundtrip failed: disconnected".to_owned(),
        ));
    }

    let mut vr = VlcWlRegistry::new(queue);
    for global in display.globals() {
        vr.global_add(global.name, &global.interface, global.version);
    }
    Ok(vr)
}

/// Destroys a `VlcWlRegistry` and releases its tracked resources (`vlc_wl_registry_destroy`).
pub fn vlc_wl_registry_destroy(mut vr: VlcWlRegistry) {
    vr.clear();
}

/// Returns the advertised protocol version for `interface`, or `0` if absent
/// (`vlc_wl_interface_get_version`).
pub fn vlc_wl_interface_get_version(vr: &VlcWlRegistry, interface: &str) -> u32 {
    vr.find_global(interface).map_or(0, |vg| vg.version)
}

/// Binds a global interface from `vr`, negotiating `version` down to the server's
/// advertised version if necessary (`vlc_wl_interface_bind`).
///
/// When `version` is `None`, binds version `1` (matching upstream `registry.c`).
pub fn vlc_wl_interface_bind(
    vr: &mut VlcWlRegistry,
    interface: &str,
    wi: &WlInterface,
    version: Option<&mut u32>,
) -> Option<WlProxy> {
    let vg = vr.find_global(interface)?.clone();

    let mut vers = match version.as_deref() {
        Some(&v) => v,
        None => 1,
    };

    if vers > vg.version {
        vers = vg.version;
        if let Some(v_mut) = version {
            *v_mut = vers;
        }
    }

    let object_id = vr.next_proxy_id;
    vr.next_proxy_id = vr.next_proxy_id.saturating_add(1);

    Some(WlProxy {
        object_id,
        global_name: vg.name,
        interface: wi.name.to_owned(),
        version: vers,
        queue_id: vr.queue_id,
    })
}

/// Binds the `wl_compositor` global at version 1 (`vlc_wl_compositor_get`).
pub fn vlc_wl_compositor_get(vr: &mut VlcWlRegistry) -> Option<WlCompositor> {
    vlc_wl_interface_bind(vr, WL_COMPOSITOR_INTERFACE_NAME, &WL_COMPOSITOR_INTERFACE, None)
        .map(|proxy| WlCompositor { proxy })
}

/// Binds the `wl_shm` global at version 1 (`vlc_wl_shm_get`).
pub fn vlc_wl_shm_get(vr: &mut VlcWlRegistry) -> Option<WlShm> {
    vlc_wl_interface_bind(vr, WL_SHM_INTERFACE_NAME, &WL_SHM_INTERFACE, None)
        .map(|proxy| WlShm { proxy })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_get_handles_disconnected_and_connected_displays() {
        let disconnected = WlDisplay::disconnected();
        assert!(matches!(
            vlc_wl_registry_get(&disconnected, None),
            Err(VlcError::Io(_))
        ));

        let mut display = WlDisplay::new();
        display.advertise_global(1, WL_COMPOSITOR_INTERFACE_NAME, 4);
        display.advertise_global(2, WL_SHM_INTERFACE_NAME, 1);

        let queue = WlEventQueue::new(42, "vlc-vout");
        let vr = vlc_wl_registry_get(&display, Some(&queue)).expect("connected display succeeds");
        assert_eq!(vr.len(), 2);
        assert_eq!(vr.interface_count(), 2);
        assert_eq!(vr.queue_id(), Some(42));
    }

    #[test]
    fn interface_get_version_and_bind_clamps_version() {
        let mut display = WlDisplay::new();
        display.advertise_global(7, "xdg_wm_base", 3);

        let mut vr = vlc_wl_registry_get(&display, None).unwrap();
        assert_eq!(vlc_wl_interface_get_version(&vr, "xdg_wm_base"), 3);
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_seat"), 0);

        let xdg_iface = WlInterface {
            name: "xdg_wm_base",
            version: 6,
        };

        // Request above server version (5 > 3) should clamp both returned proxy and out param to 3.
        let mut requested = 5;
        let proxy = vlc_wl_interface_bind(&mut vr, "xdg_wm_base", &xdg_iface, Some(&mut requested))
            .expect("xdg_wm_base present");
        assert_eq!(requested, 3);
        assert_eq!(proxy.version, 3);
        assert_eq!(proxy.global_name, 7);

        // Request below server version stays as requested; None defaults to 1.
        let mut lower = 2;
        let proxy2 =
            vlc_wl_interface_bind(&mut vr, "xdg_wm_base", &xdg_iface, Some(&mut lower)).unwrap();
        assert_eq!(lower, 2);
        assert_eq!(proxy2.version, 2);
        assert_ne!(proxy.object_id, proxy2.object_id);

        let proxy_default =
            vlc_wl_interface_bind(&mut vr, "xdg_wm_base", &xdg_iface, None).unwrap();
        assert_eq!(proxy_default.version, 1);

        assert!(vlc_wl_interface_bind(&mut vr, "wl_seat", &xdg_iface, None).is_none());
    }

    #[test]
    fn global_add_and_remove_preserves_lifo_head_and_rejects_duplicates() {
        let mut vr = VlcWlRegistry::default();
        assert!(vr.is_empty());

        assert!(vr.global_add(10, "wl_output", 2));
        // Duplicate global name is rejected.
        assert!(!vr.global_add(10, "wl_output", 4));
        // Empty interface name is rejected.
        assert!(!vr.global_add(11, "", 1));

        // Second wl_output becomes active head (version 4).
        assert!(vr.global_add(12, "wl_output", 4));
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 4);

        // Removing head (12) exposes earlier global (10, version 2).
        assert!(vr.global_remove(12));
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 2);

        // Removing remaining global clears the interface entry.
        assert!(vr.global_remove(10));
        assert!(!vr.global_remove(10));
        assert_eq!(vlc_wl_interface_get_version(&vr, "wl_output"), 0);
        assert!(vr.is_empty());
        assert_eq!(vr.interface_count(), 0);
    }

    #[test]
    fn compositor_and_shm_helpers_and_destroy() {
        let mut display = WlDisplay::new();
        display.advertise_global(3, WL_COMPOSITOR_INTERFACE_NAME, 5);

        let queue = WlEventQueue::new(9, "main");
        let mut vr = vlc_wl_registry_get(&display, Some(&queue)).unwrap();

        let comp = vlc_wl_compositor_get(&mut vr).expect("wl_compositor should bind");
        assert_eq!(comp.version(), 1);
        assert_eq!(comp.proxy().interface, WL_COMPOSITOR_INTERFACE_NAME);
        assert_eq!(comp.proxy().queue_id, Some(9));

        assert!(vlc_wl_shm_get(&mut vr).is_none());

        assert!(vr.global_add(4, WL_SHM_INTERFACE_NAME, 2));
        let shm = vlc_wl_shm_get(&mut vr).expect("wl_shm should bind once advertised");
        assert_eq!(shm.version(), 1);
        assert_eq!(shm.proxy().global_name, 4);

        vlc_wl_registry_destroy(vr);
    }
}
