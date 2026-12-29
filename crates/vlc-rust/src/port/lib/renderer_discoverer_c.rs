//! Pure-Rust port of `videolan/vlc` `lib/renderer_discoverer.c` (LibVLC renderer discoverer API).
//!
//! Upstream provenance:
//! - Source: `lib/renderer_discoverer.c` (and public/internal declarations from
//!   `include/vlc/libvlc_renderer_discoverer.h` and `include/vlc_renderer_discovery.h`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Core renderer capability flag: renderer supports audio (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: i32 = 0x0001;
/// Core renderer capability flag: renderer supports video (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: i32 = 0x0002;

/// LibVLC renderer capability flag: renderer supports audio (`LIBVLC_RENDERER_CAN_AUDIO`).
pub const LIBVLC_RENDERER_CAN_AUDIO: i32 = 0x0001;
/// LibVLC renderer capability flag: renderer supports video (`LIBVLC_RENDERER_CAN_VIDEO`).
pub const LIBVLC_RENDERER_CAN_VIDEO: i32 = 0x0002;

const _: () = assert!(
    VLC_RENDERER_CAN_AUDIO == LIBVLC_RENDERER_CAN_AUDIO
        && VLC_RENDERER_CAN_VIDEO == LIBVLC_RENDERER_CAN_VIDEO
);

/// Inner data for a core VLC renderer item (`struct vlc_renderer_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct VlcRendererItemInner {
    name: String,
    item_type: String,
    sout: String,
    icon_uri: Option<String>,
    demux_filter: Option<String>,
    flags: i32,
}

/// Reference-counted core renderer item (`vlc_renderer_item_t`).
#[derive(Debug, Clone)]
pub struct VlcRendererItem {
    inner: Arc<VlcRendererItemInner>,
}

impl VlcRendererItem {
    /// Creates a new core renderer item with initial reference count 1.
    pub fn new(
        item_type: impl Into<String>,
        name: impl Into<String>,
        sout: impl Into<String>,
        demux_filter: Option<String>,
        icon_uri: Option<String>,
        flags: i32,
    ) -> Self {
        Self {
            inner: Arc::new(VlcRendererItemInner {
                name: name.into(),
                item_type: item_type.into(),
                sout: sout.into(),
                icon_uri,
                demux_filter,
                flags,
            }),
        }
    }

    /// Increments the reference count and returns a new handle (`vlc_renderer_item_hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Returns the human-readable name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Returns the untranslated renderer type (`vlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        &self.inner.item_type
    }

    /// Returns the stream-output command (`vlc_renderer_item_sout`).
    pub fn sout(&self) -> &str {
        &self.inner.sout
    }

    /// Returns the optional icon URI (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.inner.icon_uri.as_deref()
    }

    /// Returns the optional demux filter (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> Option<&str> {
        self.inner.demux_filter.as_deref()
    }

    /// Returns the capability bitmask (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> i32 {
        self.inner.flags
    }

    /// Checks whether two handles point to the same underlying renderer item instance.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Returns the current strong reference count of this item.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }
}

/// Public LibVLC renderer item handle (`libvlc_renderer_item_t`).
#[derive(Debug, Clone)]
pub struct LibvlcRendererItem(VlcRendererItem);

impl LibvlcRendererItem {
    /// Wraps a core `VlcRendererItem` as a `LibvlcRendererItem`.
    pub fn from_vlc(item: VlcRendererItem) -> Self {
        Self(item)
    }

    /// Returns the underlying core `VlcRendererItem` (`libvlc_renderer_item_to_vlc`).
    pub fn to_vlc(&self) -> &VlcRendererItem {
        &self.0
    }

    /// Consumes this handle and returns the underlying `VlcRendererItem`.
    pub fn into_vlc(self) -> VlcRendererItem {
        self.0
    }

    /// Retains the renderer item by incrementing its reference count (`libvlc_renderer_item_retain`).
    pub fn retain(&self) -> Self {
        Self(self.0.hold())
    }

    /// Returns the human-readable name (`libvlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        self.0.name()
    }

    /// Returns the untranslated type (`libvlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        self.0.item_type()
    }

    /// Returns the optional icon URI (`libvlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.0.icon_uri()
    }

    /// Returns the capability bitmask (`libvlc_renderer_item_flags`).
    pub fn flags(&self) -> i32 {
        self.0.flags()
    }

    /// Returns the current strong reference count of this item.
    pub fn ref_count(&self) -> usize {
        self.0.ref_count()
    }
}

/// Converts a `LibvlcRendererItem` reference to a `VlcRendererItem` reference (`libvlc_renderer_item_to_vlc`).
pub fn libvlc_renderer_item_to_vlc(item: &LibvlcRendererItem) -> &VlcRendererItem {
    item.to_vlc()
}

/// Retains a `LibvlcRendererItem` (`libvlc_renderer_item_retain`).
pub fn libvlc_renderer_item_retain(item: &LibvlcRendererItem) -> LibvlcRendererItem {
    item.retain()
}

/// Releases a `LibvlcRendererItem` reference (`libvlc_renderer_item_release`).
pub fn libvlc_renderer_item_release(item: LibvlcRendererItem) {
    drop(item);
}

/// Returns the human-readable name of a renderer item (`libvlc_renderer_item_name`).
pub fn libvlc_renderer_item_name(item: &LibvlcRendererItem) -> &str {
    item.name()
}

/// Returns the type of a renderer item (`libvlc_renderer_item_type`).
pub fn libvlc_renderer_item_type(item: &LibvlcRendererItem) -> &str {
    item.item_type()
}

/// Returns the icon URI of a renderer item (`libvlc_renderer_item_icon_uri`).
pub fn libvlc_renderer_item_icon_uri(item: &LibvlcRendererItem) -> Option<&str> {
    item.icon_uri()
}

/// Returns the capability flags of a renderer item (`libvlc_renderer_item_flags`).
pub fn libvlc_renderer_item_flags(item: &LibvlcRendererItem) -> i32 {
    item.flags()
}

/// Description of an available renderer discovery service (`libvlc_rd_description_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcRdDescription {
    pub name: String,
    pub longname: String,
}

/// Callback set for `libvlc_renderer_discoverer_new` (`struct libvlc_renderer_discoverer_cbs`).
pub struct LibvlcRendererDiscovererCbs {
    /// Structure version (currently must be `0`).
    pub version: u32,
    /// Mandatory callback invoked when a renderer item is added.
    pub on_item_added: Box<dyn FnMut(&LibvlcRendererItem) + Send>,
    /// Optional callback invoked when a renderer item is removed.
    pub on_item_removed: Option<Box<dyn FnMut(&LibvlcRendererItem) + Send>>,
}

impl LibvlcRendererDiscovererCbs {
    /// Creates a version-0 callback set with a mandatory `on_item_added` handler.
    pub fn new(on_item_added: impl FnMut(&LibvlcRendererItem) + Send + 'static) -> Self {
        Self {
            version: 0,
            on_item_added: Box::new(on_item_added),
            on_item_removed: None,
        }
    }

    /// Attaches an optional `on_item_removed` callback.
    pub fn with_on_item_removed(
        mut self,
        on_item_removed: impl FnMut(&LibvlcRendererItem) + Send + 'static,
    ) -> Self {
        self.on_item_removed = Some(Box::new(on_item_removed));
        self
    }
}

/// Owner bridge passed to a renderer discovery backend (`struct vlc_renderer_discovery_owner`).
#[derive(Clone)]
pub struct VlcRendererDiscoveryOwner {
    items: Weak<Mutex<Vec<VlcRendererItem>>>,
    cbs: Weak<Mutex<LibvlcRendererDiscovererCbs>>,
}

impl VlcRendererDiscoveryOwner {
    /// Notifies the discoverer that a renderer item was added (`renderer_discovery_item_added`).
    pub fn item_added(&self, item: VlcRendererItem) -> VlcResult<()> {
        let Some(items_arc) = self.items.upgrade() else {
            return Err(VlcError::NoObj);
        };
        let Some(cbs_arc) = self.cbs.upgrade() else {
            return Err(VlcError::NoObj);
        };

        // Hold item in the discoverer table before invoking the user callback.
        let held = item.hold();
        {
            let mut items = items_arc
                .lock()
                .map_err(|_| VlcError::Generic("discoverer items lock poisoned".into()))?;
            items.push(held);
        }

        let lib_item = LibvlcRendererItem::from_vlc(item);
        let mut cbs = cbs_arc
            .lock()
            .map_err(|_| VlcError::Generic("discoverer callbacks lock poisoned".into()))?;
        (cbs.on_item_added)(&lib_item);
        Ok(())
    }

    /// Notifies the discoverer that a renderer item was removed (`renderer_discovery_item_removed`).
    pub fn item_removed(&self, item: &VlcRendererItem) -> VlcResult<()> {
        let Some(items_arc) = self.items.upgrade() else {
            return Err(VlcError::NoObj);
        };
        let Some(cbs_arc) = self.cbs.upgrade() else {
            return Err(VlcError::NoObj);
        };

        let removed = {
            let mut items = items_arc
                .lock()
                .map_err(|_| VlcError::Generic("discoverer items lock poisoned".into()))?;
            let idx = items
                .iter()
                .position(|entry| entry.ptr_eq(item))
                .ok_or_else(|| {
                    VlcError::NotFound(format!("renderer item '{}' not tracked", item.name()))
                })?;
            items.swap_remove(idx)
        };

        let lib_item = LibvlcRendererItem::from_vlc(removed);
        {
            let mut cbs = cbs_arc
                .lock()
                .map_err(|_| VlcError::Generic("discoverer callbacks lock poisoned".into()))?;
            if let Some(ref mut on_removed) = cbs.on_item_removed {
                on_removed(&lib_item);
            }
        }

        // `lib_item` drops here, mirroring `vlc_renderer_item_release(p_item)`.
        Ok(())
    }
}

/// Active renderer discovery backend instance (`vlc_renderer_discovery_t`).
pub trait VlcRendererDiscoveryBackend: Send {
    /// Stops discovery and releases backend resources (`vlc_rd_release`).
    fn stop(&mut self) {}
}

/// Factory function creating a discovery backend for a service name and owner.
pub type RendererDiscoveryFactory = Arc<
    dyn Fn(&str, VlcRendererDiscoveryOwner) -> VlcResult<Box<dyn VlcRendererDiscoveryBackend>>
        + Send
        + Sync,
>;

#[derive(Clone)]
struct RegisteredRendererService {
    description: LibvlcRdDescription,
    factory: RendererDiscoveryFactory,
}

#[derive(Default)]
struct RegistryInner {
    services: Vec<RegisteredRendererService>,
}

/// Minimal LibVLC instance holding registered renderer discovery services (`libvlc_instance_t`).
#[derive(Clone, Default)]
pub struct LibvlcInstance {
    registry: Arc<Mutex<RegistryInner>>,
}

impl LibvlcInstance {
    /// Creates an empty LibVLC instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a renderer discovery probe and backend factory with this instance.
    pub fn register_renderer_discoverer(
        &self,
        name: impl Into<String>,
        longname: impl Into<String>,
        factory: impl Fn(&str, VlcRendererDiscoveryOwner) -> VlcResult<Box<dyn VlcRendererDiscoveryBackend>>
            + Send
            + Sync
            + 'static,
    ) -> VlcResult<()> {
        let mut reg = self
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("instance registry lock poisoned".into()))?;
        reg.services.push(RegisteredRendererService {
            description: LibvlcRdDescription {
                name: name.into(),
                longname: longname.into(),
            },
            factory: Arc::new(factory),
        });
        Ok(())
    }

    fn rd_get_names(&self) -> VlcResult<Vec<LibvlcRdDescription>> {
        let reg = self
            .registry
            .lock()
            .map_err(|_| VlcError::Generic("instance registry lock poisoned".into()))?;
        if reg.services.is_empty() {
            return Err(VlcError::NotFound("no renderer discovery services".into()));
        }
        Ok(reg
            .services
            .iter()
            .map(|entry| entry.description.clone())
            .collect())
    }

    fn rd_new(
        &self,
        name: &str,
        owner: VlcRendererDiscoveryOwner,
    ) -> VlcResult<Box<dyn VlcRendererDiscoveryBackend>> {
        let base_name = name.split('{').next().unwrap_or(name);
        let factory = {
            let reg = self
                .registry
                .lock()
                .map_err(|_| VlcError::Generic("instance registry lock poisoned".into()))?;
            reg.services
                .iter()
                .find(|entry| entry.description.name == name || entry.description.name == base_name)
                .map(|entry| Arc::clone(&entry.factory))
        };

        let Some(factory) = factory else {
            return Err(VlcError::NotFound(format!(
                "no suitable renderer discovery module for '{name}'"
            )));
        };
        factory(name, owner)
    }
}

/// LibVLC renderer discoverer object (`struct libvlc_renderer_discoverer_t`).
pub struct LibvlcRendererDiscoverer {
    instance: LibvlcInstance,
    rd: Option<Box<dyn VlcRendererDiscoveryBackend>>,
    cbs: Arc<Mutex<LibvlcRendererDiscovererCbs>>,
    items: Arc<Mutex<Vec<VlcRendererItem>>>,
    name: String,
}

impl LibvlcRendererDiscoverer {
    /// Returns the service name configured for this discoverer.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether discovery is currently running.
    pub fn is_running(&self) -> bool {
        self.rd.is_some()
    }

    /// Returns snapshots of the currently tracked renderer items.
    pub fn tracked_items(&self) -> Vec<LibvlcRendererItem> {
        self.items
            .lock()
            .map(|items| {
                items
                    .iter()
                    .map(|item| LibvlcRendererItem::from_vlc(item.hold()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Starts renderer discovery (`libvlc_renderer_discoverer_start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.rd.is_some() {
            return Err(VlcError::InvalidArg(
                "renderer discoverer is already started".into(),
            ));
        }

        let owner = VlcRendererDiscoveryOwner {
            items: Arc::downgrade(&self.items),
            cbs: Arc::downgrade(&self.cbs),
        };
        let backend = self.instance.rd_new(&self.name, owner)?;
        self.rd = Some(backend);
        Ok(())
    }

    /// Stops renderer discovery and releases all tracked items (`libvlc_renderer_discoverer_stop`).
    pub fn stop(&mut self) {
        if let Some(mut backend) = self.rd.take() {
            backend.stop();
        }
        if let Ok(mut items) = self.items.lock() {
            items.clear();
        }
    }
}

impl Drop for LibvlcRendererDiscoverer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Creates a renderer discoverer object by name (`libvlc_renderer_discoverer_new`).
pub fn libvlc_renderer_discoverer_new(
    inst: &LibvlcInstance,
    name: &str,
    cbs: LibvlcRendererDiscovererCbs,
) -> VlcResult<LibvlcRendererDiscoverer> {
    if cbs.version > 0 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported libvlc_renderer_discoverer_cbs version {}",
            cbs.version
        )));
    }

    Ok(LibvlcRendererDiscoverer {
        instance: inst.clone(),
        rd: None,
        cbs: Arc::new(Mutex::new(cbs)),
        items: Arc::new(Mutex::new(Vec::new())),
        name: name.to_owned(),
    })
}

/// Destroys a renderer discoverer object after stopping it (`libvlc_renderer_discoverer_destroy`).
pub fn libvlc_renderer_discoverer_destroy(mut rd: LibvlcRendererDiscoverer) {
    rd.stop();
    drop(rd);
}

/// Starts renderer discovery (`libvlc_renderer_discoverer_start`).
///
/// Mirrors the C return convention: returns `Ok(())` on success or `Err(...)` (equivalent to `-1`).
pub fn libvlc_renderer_discoverer_start(rd: &mut LibvlcRendererDiscoverer) -> VlcResult<()> {
    rd.start()
}

/// Stops renderer discovery (`libvlc_renderer_discoverer_stop`).
pub fn libvlc_renderer_discoverer_stop(rd: &mut LibvlcRendererDiscoverer) {
    rd.stop();
}

/// Lists available renderer discovery services (`libvlc_renderer_discoverer_list_get`).
///
/// Returns an empty list if no services are available or if probing fails.
pub fn libvlc_renderer_discoverer_list_get(inst: &LibvlcInstance) -> Vec<LibvlcRdDescription> {
    inst.rd_get_names().unwrap_or_default()
}

/// Releases a renderer discoverer service list (`libvlc_renderer_discoverer_list_release`).
pub fn libvlc_renderer_discoverer_list_release(services: Vec<LibvlcRdDescription>) {
    drop(services);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        owner: VlcRendererDiscoveryOwner,
        active_items: Vec<VlcRendererItem>,
        stopped: Arc<Mutex<bool>>,
    }

    impl VlcRendererDiscoveryBackend for MockBackend {
        fn stop(&mut self) {
            for item in self.active_items.drain(..) {
                let _ = self.owner.item_removed(&item);
            }
            if let Ok(mut flag) = self.stopped.lock() {
                *flag = true;
            }
        }
    }

    #[test]
    fn item_wrappers_and_refcounting_match_c_contract() {
        let core = VlcRendererItem::new(
            "chromecast",
            "Living Room TV",
            "chromecast{ip=192.168.1.50,port=8009}",
            Some("cc_demux".into()),
            Some("http://192.168.1.50:8008/icon.png".into()),
            LIBVLC_RENDERER_CAN_AUDIO | LIBVLC_RENDERER_CAN_VIDEO,
        );
        let item = LibvlcRendererItem::from_vlc(core);
        assert_eq!(item.ref_count(), 1);
        assert_eq!(libvlc_renderer_item_name(&item), "Living Room TV");
        assert_eq!(libvlc_renderer_item_type(&item), "chromecast");
        assert_eq!(
            libvlc_renderer_item_icon_uri(&item),
            Some("http://192.168.1.50:8008/icon.png")
        );
        assert_eq!(
            libvlc_renderer_item_flags(&item),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
        assert_eq!(
            libvlc_renderer_item_to_vlc(&item).demux_filter(),
            Some("cc_demux")
        );

        let retained = libvlc_renderer_item_retain(&item);
        assert_eq!(item.ref_count(), 2);
        libvlc_renderer_item_release(retained);
        assert_eq!(item.ref_count(), 1);
    }

    #[test]
    fn list_get_and_release_enumerate_registered_services() {
        let inst = LibvlcInstance::new();
        assert!(libvlc_renderer_discoverer_list_get(&inst).is_empty());

        inst.register_renderer_discoverer("microdns_renderer", "mDNS renderer Discovery", |_, _| {
            Ok(Box::new(DummyBackend))
        })
        .unwrap();

        let services = libvlc_renderer_discoverer_list_get(&inst);
        assert_eq!(
            services,
            vec![LibvlcRdDescription {
                name: "microdns_renderer".into(),
                longname: "mDNS renderer Discovery".into(),
            }]
        );
        libvlc_renderer_discoverer_list_release(services);
    }

    struct DummyBackend;
    impl VlcRendererDiscoveryBackend for DummyBackend {}

    #[test]
    fn discoverer_lifecycle_tracks_items_callbacks_and_stop() {
        let inst = LibvlcInstance::new();
        let stopped_flag = Arc::new(Mutex::new(false));
        let stopped_clone = Arc::clone(&stopped_flag);
        let owner_slot: Arc<Mutex<Option<VlcRendererDiscoveryOwner>>> = Arc::new(Mutex::new(None));
        let owner_slot_clone = Arc::clone(&owner_slot);

        inst.register_renderer_discoverer("mock_rd", "Mock Renderer", move |_, owner| {
            let initial = VlcRendererItem::new(
                "chromecast",
                "Kitchen Speaker",
                "chromecast{ip=10.0.0.2,port=8009}",
                None,
                None,
                LIBVLC_RENDERER_CAN_AUDIO,
            );
            owner.item_added(initial.clone())?;
            *owner_slot_clone.lock().unwrap() = Some(owner.clone());
            Ok(Box::new(MockBackend {
                owner,
                active_items: vec![initial],
                stopped: Arc::clone(&stopped_clone),
            }))
        })
        .unwrap();

        let events: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let ev_add = Arc::clone(&events);
        let ev_rem = Arc::clone(&events);

        let cbs = LibvlcRendererDiscovererCbs::new(move |item| {
            ev_add
                .lock()
                .unwrap()
                .push(("added".into(), libvlc_renderer_item_name(item).to_owned()));
        })
        .with_on_item_removed(move |item| {
            ev_rem
                .lock()
                .unwrap()
                .push(("removed".into(), libvlc_renderer_item_name(item).to_owned()));
        });

        let mut rd = libvlc_renderer_discoverer_new(&inst, "mock_rd", cbs).unwrap();
        libvlc_renderer_discoverer_start(&mut rd).unwrap();
        assert!(rd.is_running());
        assert_eq!(rd.tracked_items().len(), 1);
        // Double-start must fail rather than leaking/replacing the active discovery module.
        assert!(libvlc_renderer_discoverer_start(&mut rd).is_err());

        // Removing an unknown item returns NotFound without disturbing tracked items.
        let unknown = VlcRendererItem::new(
            "chromecast",
            "Ghost",
            "chromecast{ip=10.0.0.99,port=8009}",
            None,
            None,
            0,
        );
        let owner = owner_slot.lock().unwrap().clone().unwrap();
        assert!(owner.item_removed(&unknown).is_err());
        assert_eq!(rd.tracked_items().len(), 1);

        libvlc_renderer_discoverer_stop(&mut rd);
        assert!(!rd.is_running());
        assert!(rd.tracked_items().is_empty());
        assert!(*stopped_flag.lock().unwrap());
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                ("added".into(), "Kitchen Speaker".into()),
                ("removed".into(), "Kitchen Speaker".into()),
            ]
        );

        libvlc_renderer_discoverer_destroy(rd);
    }

    #[test]
    fn rejects_unsupported_callback_version_and_unknown_module() {
        let inst = LibvlcInstance::new();
        let mut bad_cbs = LibvlcRendererDiscovererCbs::new(|_| {});
        bad_cbs.version = 1;
        assert!(matches!(
            libvlc_renderer_discoverer_new(&inst, "mock_rd", bad_cbs),
            Err(VlcError::InvalidArg(_))
        ));

        let good_cbs = LibvlcRendererDiscovererCbs::new(|_| {});
        let mut rd = libvlc_renderer_discoverer_new(&inst, "missing_rd", good_cbs).unwrap();
        assert!(matches!(
            libvlc_renderer_discoverer_start(&mut rd),
            Err(VlcError::NotFound(_))
        ));
        assert!(!rd.is_running());
    }
}
