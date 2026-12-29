//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_renderer_discoverer.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_renderer_discoverer.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! LibVLC renderer discoverer external API for discovering audio/video
//! renderers (such as Chromecast, UPnP, AirPlay) available on the local network.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// The renderer can render audio (`LIBVLC_RENDERER_CAN_AUDIO`).
pub const LIBVLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// The renderer can render video (`LIBVLC_RENDERER_CAN_VIDEO`).
pub const LIBVLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Bitmask of all currently defined renderer capability flags.
pub const LIBVLC_RENDERER_CAN_ALL: u32 = LIBVLC_RENDERER_CAN_AUDIO | LIBVLC_RENDERER_CAN_VIDEO;

/// Current version of [`LibvlcRendererDiscovererCbs`] (`version == 0`).
pub const LIBVLC_RENDERER_DISCOVERER_CBS_VERSION: u32 = 0;

/// Well-known renderer type string for Chromecast renderers.
pub const LIBVLC_RENDERER_TYPE_CHROMECAST: &str = "chromecast";

/// Well-known renderer type string for UPnP renderers.
pub const LIBVLC_RENDERER_TYPE_UPNP: &str = "upnp";

/// Well-known renderer type string for AirPlay renderers.
pub const LIBVLC_RENDERER_TYPE_AIRPLAY: &str = "airplay";

/// Renderer discoverer service description (`libvlc_rd_description_t`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LibvlcRdDescription {
    /// Machine-readable service name (`psz_name`).
    pub name: String,
    /// Human-readable service description (`psz_longname`).
    pub longname: String,
}

impl LibvlcRdDescription {
    /// Creates a new renderer discoverer service description.
    pub fn new(name: impl Into<String>, longname: impl Into<String>) -> VlcResult<Self> {
        let name = name.into();
        let longname = longname.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discoverer service name must not be empty".to_string(),
            ));
        }
        Ok(Self { name, longname })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RendererItemInner {
    name: String,
    item_type: String,
    icon_uri: Option<String>,
    flags: u32,
}

/// Reference-counted renderer item (`libvlc_renderer_item_t`).
///
/// An item remains valid while retained via [`LibvlcRendererItem::retain`]
/// (or [`Clone`]), and is automatically released when all handles are dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcRendererItem {
    inner: Arc<RendererItemInner>,
}

impl LibvlcRendererItem {
    /// Creates a new renderer item with non-empty `name` and `item_type`.
    pub fn new(
        name: impl Into<String>,
        item_type: impl Into<String>,
        icon_uri: Option<String>,
        flags: u32,
    ) -> VlcResult<Self> {
        let name = name.into();
        let item_type = item_type.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item name must not be empty".to_string(),
            ));
        }
        if item_type.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer item type must not be empty".to_string(),
            ));
        }
        let icon_uri = icon_uri.filter(|s| !s.is_empty());
        Ok(Self {
            inner: Arc::new(RendererItemInner {
                name,
                item_type,
                icon_uri,
                flags,
            }),
        })
    }

    /// Holds a renderer item by creating a new reference (`libvlc_renderer_item_retain`).
    pub fn retain(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases this renderer item reference (`libvlc_renderer_item_release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the current strong reference count for this renderer item.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns the human-readable name of this renderer item (`libvlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Returns the untranslated type of this renderer item (`libvlc_renderer_item_type`),
    /// e.g. `"chromecast"`, `"upnp"`, or `"airplay"`.
    pub fn item_type(&self) -> &str {
        &self.inner.item_type
    }

    /// Returns the optional icon URI of this renderer item (`libvlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.inner.icon_uri.as_deref()
    }

    /// Returns the capability bitmask of this renderer item (`libvlc_renderer_item_flags`).
    pub fn flags(&self) -> u32 {
        self.inner.flags
    }

    /// Returns `true` if the renderer advertises audio capability (`LIBVLC_RENDERER_CAN_AUDIO`).
    pub fn can_audio(&self) -> bool {
        (self.inner.flags & LIBVLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if the renderer advertises video capability (`LIBVLC_RENDERER_CAN_VIDEO`).
    pub fn can_video(&self) -> bool {
        (self.inner.flags & LIBVLC_RENDERER_CAN_VIDEO) != 0
    }

    /// Returns `true` if both handles point to the exact same underlying renderer item instance.
    pub fn same_item(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Callback table for [`LibvlcRendererDiscoverer`] (`struct libvlc_renderer_discoverer_cbs`).
///
/// In pure Rust, closures capture any opaque state directly, replacing the C `void *opaque` pointer.
pub struct LibvlcRendererDiscovererCbs {
    /// Version of the callback structure (must be [`LIBVLC_RENDERER_DISCOVERER_CBS_VERSION`]).
    pub version: u32,
    /// Mandatory callback invoked when the discoverer adds a renderer item.
    pub on_item_added: Box<dyn FnMut(&LibvlcRendererItem) + Send>,
    /// Optional callback invoked when the discoverer removes a renderer item.
    pub on_item_removed: Option<Box<dyn FnMut(&LibvlcRendererItem) + Send>>,
}

impl LibvlcRendererDiscovererCbs {
    /// Creates a version-0 callback table with the mandatory `on_item_added` handler.
    pub fn new(on_item_added: impl FnMut(&LibvlcRendererItem) + Send + 'static) -> Self {
        Self {
            version: LIBVLC_RENDERER_DISCOVERER_CBS_VERSION,
            on_item_added: Box::new(on_item_added),
            on_item_removed: None,
        }
    }

    /// Attaches the optional `on_item_removed` handler.
    pub fn with_on_item_removed(
        mut self,
        on_item_removed: impl FnMut(&LibvlcRendererItem) + Send + 'static,
    ) -> Self {
        self.on_item_removed = Some(Box::new(on_item_removed));
        self
    }
}

impl fmt::Debug for LibvlcRendererDiscovererCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LibvlcRendererDiscovererCbs")
            .field("version", &self.version)
            .field("on_item_added", &"<callback>")
            .field(
                "on_item_removed",
                &self.on_item_removed.as_ref().map(|_| "<callback>"),
            )
            .finish()
    }
}

/// Lightweight LibVLC instance context (`libvlc_instance_t`) holding registered
/// renderer discoverer services.
#[derive(Debug, Clone, Default)]
pub struct LibvlcInstance {
    services: Vec<LibvlcRdDescription>,
}

impl LibvlcInstance {
    /// Creates an empty LibVLC instance with no registered renderer discoverer services.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a LibVLC instance pre-populated with standard built-in renderer discoverers.
    pub fn with_default_services() -> Self {
        Self {
            services: vec![
                LibvlcRdDescription {
                    name: "microdns_renderer".to_string(),
                    longname: "mDNS Network Renderer Discovery".to_string(),
                },
                LibvlcRdDescription {
                    name: "upnp".to_string(),
                    longname: "Universal Plug'n'Play Renderer Discovery".to_string(),
                },
            ],
        }
    }

    /// Registers a renderer discoverer service descriptor.
    pub fn register_service(
        &mut self,
        name: impl Into<String>,
        longname: impl Into<String>,
    ) -> VlcResult<()> {
        let desc = LibvlcRdDescription::new(name, longname)?;
        if self.services.iter().any(|s| s.name == desc.name) {
            return Err(VlcError::InvalidArg(format!(
                "renderer discoverer service '{}' is already registered",
                desc.name
            )));
        }
        self.services.push(desc);
        Ok(())
    }

    /// Unregisters a renderer discoverer service by name. Returns `true` if found and removed.
    pub fn unregister_service(&mut self, name: &str) -> bool {
        if let Some(idx) = self.services.iter().position(|s| s.name == name) {
            self.services.remove(idx);
            true
        } else {
            false
        }
    }

    /// Returns the registered renderer discoverer services.
    pub fn services(&self) -> &[LibvlcRdDescription] {
        &self.services
    }
}

/// Lifecycle state of a [`LibvlcRendererDiscoverer`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum RendererDiscovererState {
    /// Discoverer is created or stopped and not actively discovering items.
    Stopped,
    /// Discoverer is actively discovering items.
    Running,
}

/// LibVLC renderer discoverer (`libvlc_renderer_discoverer_t`).
#[derive(Debug)]
pub struct LibvlcRendererDiscoverer {
    name: String,
    longname: String,
    cbs: LibvlcRendererDiscovererCbs,
    state: RendererDiscovererState,
    items: Vec<LibvlcRendererItem>,
}

impl LibvlcRendererDiscoverer {
    /// Creates a renderer discoverer object by service name (`libvlc_renderer_discoverer_new`).
    ///
    /// Call [`LibvlcRendererDiscoverer::start`] to begin discovery.
    pub fn new(
        inst: &LibvlcInstance,
        name: &str,
        cbs: LibvlcRendererDiscovererCbs,
    ) -> VlcResult<Self> {
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discoverer name must not be empty".to_string(),
            ));
        }
        if cbs.version != LIBVLC_RENDERER_DISCOVERER_CBS_VERSION {
            return Err(VlcError::Unsupported(format!(
                "unsupported libvlc_renderer_discoverer_cbs version {}",
                cbs.version
            )));
        }
        let service = inst
            .services()
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| {
                VlcError::NotFound(format!("renderer discoverer service '{name}' not found"))
            })?;

        Ok(Self {
            name: service.name.clone(),
            longname: service.longname.clone(),
            cbs,
            state: RendererDiscovererState::Stopped,
            items: Vec::new(),
        })
    }

    /// Returns the service name of this discoverer.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the human-readable description of this discoverer's service.
    pub fn longname(&self) -> &str {
        &self.longname
    }

    /// Returns the current lifecycle state of this discoverer.
    pub fn state(&self) -> RendererDiscovererState {
        self.state
    }

    /// Returns `true` if discovery is currently running.
    pub fn is_running(&self) -> bool {
        self.state == RendererDiscovererState::Running
    }

    /// Returns the slice of currently active discovered renderer items.
    pub fn items(&self) -> &[LibvlcRendererItem] {
        &self.items
    }

    /// Starts renderer discovery (`libvlc_renderer_discoverer_start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.state == RendererDiscovererState::Running {
            return Err(VlcError::Generic(format!(
                "renderer discoverer '{}' is already running",
                self.name
            )));
        }
        self.state = RendererDiscovererState::Running;
        Ok(())
    }

    /// Stops renderer discovery (`libvlc_renderer_discoverer_stop`) and notifies
    /// `on_item_removed` for all active items before clearing them.
    pub fn stop(&mut self) {
        if self.state == RendererDiscovererState::Stopped {
            return;
        }
        self.state = RendererDiscovererState::Stopped;
        let removed: Vec<LibvlcRendererItem> = self.items.drain(..).collect();
        if let Some(on_removed) = self.cbs.on_item_removed.as_mut() {
            for item in &removed {
                on_removed(item);
            }
        }
    }

    /// Publishes a newly discovered renderer item to the discoverer and invokes `on_item_added`.
    pub fn add_item(&mut self, item: LibvlcRendererItem) -> VlcResult<()> {
        if self.state != RendererDiscovererState::Running {
            return Err(VlcError::Generic(format!(
                "cannot add renderer item while discoverer '{}' is stopped",
                self.name
            )));
        }
        if self.items.iter().any(|existing| existing.same_item(&item)) {
            return Err(VlcError::InvalidArg(format!(
                "renderer item '{}' is already tracked by discoverer '{}'",
                item.name(),
                self.name
            )));
        }
        (self.cbs.on_item_added)(&item);
        self.items.push(item);
        Ok(())
    }

    /// Removes a previously added renderer item (matched by item instance identity)
    /// and invokes `on_item_removed` if registered.
    pub fn remove_item(&mut self, item: &LibvlcRendererItem) -> bool {
        if let Some(idx) = self.items.iter().position(|existing| existing.same_item(item)) {
            let removed = self.items.remove(idx);
            if let Some(on_removed) = self.cbs.on_item_removed.as_mut() {
                on_removed(&removed);
            }
            true
        } else {
            false
        }
    }

    /// Stops discovery (if running) and destroys the discoverer (`libvlc_renderer_discoverer_destroy`).
    pub fn destroy(mut self) {
        self.stop();
    }
}

impl Drop for LibvlcRendererDiscoverer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Retains a renderer item (`libvlc_renderer_item_retain`).
pub fn libvlc_renderer_item_retain(item: &LibvlcRendererItem) -> LibvlcRendererItem {
    item.retain()
}

/// Releases a renderer item (`libvlc_renderer_item_release`).
pub fn libvlc_renderer_item_release(item: LibvlcRendererItem) {
    item.release();
}

/// Gets the human-readable name of a renderer item (`libvlc_renderer_item_name`).
pub fn libvlc_renderer_item_name(item: &LibvlcRendererItem) -> &str {
    item.name()
}

/// Gets the untranslated type of a renderer item (`libvlc_renderer_item_type`).
pub fn libvlc_renderer_item_type(item: &LibvlcRendererItem) -> &str {
    item.item_type()
}

/// Gets the optional icon URI of a renderer item (`libvlc_renderer_item_icon_uri`).
pub fn libvlc_renderer_item_icon_uri(item: &LibvlcRendererItem) -> Option<&str> {
    item.icon_uri()
}

/// Gets the capability bitmask of a renderer item (`libvlc_renderer_item_flags`).
pub fn libvlc_renderer_item_flags(item: &LibvlcRendererItem) -> u32 {
    item.flags()
}

/// Creates a renderer discoverer object by service name (`libvlc_renderer_discoverer_new`).
pub fn libvlc_renderer_discoverer_new(
    inst: &LibvlcInstance,
    name: &str,
    cbs: LibvlcRendererDiscovererCbs,
) -> VlcResult<LibvlcRendererDiscoverer> {
    LibvlcRendererDiscoverer::new(inst, name, cbs)
}

/// Destroys a renderer discoverer object (`libvlc_renderer_discoverer_destroy`).
pub fn libvlc_renderer_discoverer_destroy(rd: LibvlcRendererDiscoverer) {
    rd.destroy();
}

/// Starts renderer discovery (`libvlc_renderer_discoverer_start`).
pub fn libvlc_renderer_discoverer_start(rd: &mut LibvlcRendererDiscoverer) -> VlcResult<()> {
    rd.start()
}

/// Stops renderer discovery (`libvlc_renderer_discoverer_stop`).
pub fn libvlc_renderer_discoverer_stop(rd: &mut LibvlcRendererDiscoverer) {
    rd.stop();
}

/// Returns the list of available renderer discoverer services (`libvlc_renderer_discoverer_list_get`).
pub fn libvlc_renderer_discoverer_list_get(
    inst: &LibvlcInstance,
) -> VlcResult<Vec<LibvlcRdDescription>> {
    Ok(inst.services().to_vec())
}

/// Releases an array of renderer discoverer services (`libvlc_renderer_discoverer_list_release`).
pub fn libvlc_renderer_discoverer_list_release(services: Vec<LibvlcRdDescription>) {
    drop(services);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn renderer_item_retain_release_and_flags() {
        let item = LibvlcRendererItem::new(
            "Living Room TV",
            LIBVLC_RENDERER_TYPE_CHROMECAST,
            Some("http://192.168.1.50/icon.png".to_string()),
            LIBVLC_RENDERER_CAN_AUDIO | LIBVLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid renderer item");

        assert_eq!(item.ref_count(), 1);
        assert_eq!(libvlc_renderer_item_name(&item), "Living Room TV");
        assert_eq!(libvlc_renderer_item_type(&item), "chromecast");
        assert_eq!(
            libvlc_renderer_item_icon_uri(&item),
            Some("http://192.168.1.50/icon.png")
        );
        assert_eq!(
            libvlc_renderer_item_flags(&item),
            LIBVLC_RENDERER_CAN_AUDIO | LIBVLC_RENDERER_CAN_VIDEO
        );
        assert!(item.can_audio());
        assert!(item.can_video());

        let retained = libvlc_renderer_item_retain(&item);
        assert!(item.same_item(&retained));
        assert_eq!(item.ref_count(), 2);

        libvlc_renderer_item_release(retained);
        assert_eq!(item.ref_count(), 1);

        assert!(LibvlcRendererItem::new("", "chromecast", None, 0).is_err());
        assert!(LibvlcRendererItem::new("Speaker", "", None, LIBVLC_RENDERER_CAN_AUDIO).is_err());
    }

    #[test]
    fn discoverer_lifecycle_and_callbacks() {
        let mut inst = LibvlcInstance::new();
        inst.register_service("microdns_renderer", "mDNS Renderer")
            .expect("register service");

        let services = libvlc_renderer_discoverer_list_get(&inst).expect("list services");
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].name, "microdns_renderer");
        libvlc_renderer_discoverer_list_release(services);

        let events: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let added_log = Arc::clone(&events);
        let removed_log = Arc::clone(&events);

        let cbs = LibvlcRendererDiscovererCbs::new(move |item| {
            added_log
                .lock()
                .unwrap()
                .push(("added".to_string(), item.name().to_string()));
        })
        .with_on_item_removed(move |item| {
            removed_log
                .lock()
                .unwrap()
                .push(("removed".to_string(), item.name().to_string()));
        });

        let mut rd = libvlc_renderer_discoverer_new(&inst, "microdns_renderer", cbs)
            .expect("create discoverer");
        assert_eq!(rd.state(), RendererDiscovererState::Stopped);
        assert!(!rd.is_running());

        let chromecast = LibvlcRendererItem::new(
            "Kitchen Speaker",
            LIBVLC_RENDERER_TYPE_CHROMECAST,
            None,
            LIBVLC_RENDERER_CAN_AUDIO,
        )
        .unwrap();

        // Adding while stopped fails.
        assert!(rd.add_item(chromecast.retain()).is_err());

        libvlc_renderer_discoverer_start(&mut rd).expect("start discoverer");
        assert_eq!(rd.state(), RendererDiscovererState::Running);
        assert!(rd.is_running());

        // Double start fails.
        assert!(libvlc_renderer_discoverer_start(&mut rd).is_err());

        rd.add_item(chromecast.retain()).expect("add item");
        assert_eq!(rd.items().len(), 1);

        // Duplicate item instance is rejected.
        assert!(rd.add_item(chromecast.retain()).is_err());

        // Stop notifies on_item_removed for remaining active items and clears state.
        libvlc_renderer_discoverer_stop(&mut rd);
        assert_eq!(rd.state(), RendererDiscovererState::Stopped);
        assert!(rd.items().is_empty());

        libvlc_renderer_discoverer_destroy(rd);

        let recorded = events.lock().unwrap();
        assert_eq!(
            *recorded,
            vec![
                ("added".to_string(), "Kitchen Speaker".to_string()),
                ("removed".to_string(), "Kitchen Speaker".to_string()),
            ]
        );
    }

    #[test]
    fn discoverer_validation_and_explicit_item_removal() {
        let inst = LibvlcInstance::with_default_services();

        let bad_cbs = LibvlcRendererDiscovererCbs {
            version: 99,
            on_item_added: Box::new(|_| {}),
            on_item_removed: None,
        };
        assert!(matches!(
            libvlc_renderer_discoverer_new(&inst, "upnp", bad_cbs),
            Err(VlcError::Unsupported(_))
        ));

        assert!(matches!(
            libvlc_renderer_discoverer_new(
                &inst,
                "nonexistent",
                LibvlcRendererDiscovererCbs::new(|_| {})
            ),
            Err(VlcError::NotFound(_))
        ));

        let removed_names: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let removed_ref = Arc::clone(&removed_names);
        let mut rd = libvlc_renderer_discoverer_new(
            &inst,
            "upnp",
            LibvlcRendererDiscovererCbs::new(|_| {}).with_on_item_removed(move |item| {
                removed_ref.lock().unwrap().push(item.name().to_string());
            }),
        )
        .unwrap();

        rd.start().unwrap();
        let tv = LibvlcRendererItem::new(
            "Studio Display",
            LIBVLC_RENDERER_TYPE_UPNP,
            None,
            LIBVLC_RENDERER_CAN_ALL,
        )
        .unwrap();
        let other_same_name = LibvlcRendererItem::new(
            "Studio Display",
            LIBVLC_RENDERER_TYPE_UPNP,
            None,
            LIBVLC_RENDERER_CAN_ALL,
        )
        .unwrap();

        rd.add_item(tv.retain()).unwrap();
        // Removal matches pointer/Arc identity, not merely matching field values.
        assert!(!rd.remove_item(&other_same_name));
        assert!(rd.remove_item(&tv));
        assert!(!rd.remove_item(&tv));
        assert_eq!(
            *removed_names.lock().unwrap(),
            vec!["Studio Display".to_string()]
        );
    }
}
