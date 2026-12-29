//! Pure-Rust port of `videolan/vlc` `lib/media_discoverer.c` (and its
//! companion public declarations from `include/vlc/libvlc_media_discoverer.h`
//! and `include/vlc_services_discovery.h`).
//!
//! Upstream provenance:
//! - Original file: `lib/media_discoverer.c`
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Authors: Pierre d'Herbemont <pdherbemont # videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later compatible).

#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Service discovery categories (`enum services_discovery_category_e` in
/// `vlc_services_discovery.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES = 1`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN = 2`).
    Lan = 2,
    /// Internet or website channel services (`SD_CAT_INTERNET = 3`).
    Internet = 3,
    /// Computer services, like discs or local apps (`SD_CAT_MYCOMPUTER = 4`).
    MyComputer = 4,
}

pub const SD_CAT_DEVICES: i32 = ServicesDiscoveryCategory::Devices as i32;
pub const SD_CAT_LAN: i32 = ServicesDiscoveryCategory::Lan as i32;
pub const SD_CAT_INTERNET: i32 = ServicesDiscoveryCategory::Internet as i32;
pub const SD_CAT_MYCOMPUTER: i32 = ServicesDiscoveryCategory::MyComputer as i32;

/// Service discovery control commands (`enum services_discovery_command_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServicesDiscoveryCommand {
    /// Query search (`SD_CMD_SEARCH = 1`).
    Search = 1,
    /// Query descriptor (`SD_CMD_DESCRIPTOR = 2`).
    Descriptor = 2,
}

/// Service discovery capabilities (`enum services_discovery_capability_e`).
pub const SD_CAP_SEARCH: i32 = 1;

/// Category of a LibVLC media discoverer (`enum libvlc_media_discoverer_category_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum LibvlcMediaDiscovererCategory {
    /// Devices, like portable music player (`libvlc_media_discoverer_devices`).
    Devices = 0,
    /// LAN/WAN services, like UPnP, SMB, or SAP (`libvlc_media_discoverer_lan`).
    Lan = 1,
    /// Podcasts (`libvlc_media_discoverer_podcasts`).
    Podcasts = 2,
    /// Local directories, like Video, Music or Pictures directories
    /// (`libvlc_media_discoverer_localdirs`).
    LocalDirs = 3,
}

impl LibvlcMediaDiscovererCategory {
    /// Converts a public LibVLC category to the core `SD_CAT_*` category
    /// (`switch (i_cat)` in `libvlc_media_discoverer_list_get`).
    pub const fn to_core_category(self) -> ServicesDiscoveryCategory {
        match self {
            Self::Devices => ServicesDiscoveryCategory::Devices,
            Self::Lan => ServicesDiscoveryCategory::Lan,
            Self::Podcasts => ServicesDiscoveryCategory::Internet,
            Self::LocalDirs => ServicesDiscoveryCategory::MyComputer,
        }
    }

    /// Converts a core `SD_CAT_*` category back into the public LibVLC category.
    pub const fn from_core_category(cat: ServicesDiscoveryCategory) -> Self {
        match cat {
            ServicesDiscoveryCategory::Devices => Self::Devices,
            ServicesDiscoveryCategory::Lan => Self::Lan,
            ServicesDiscoveryCategory::Internet => Self::Podcasts,
            ServicesDiscoveryCategory::MyComputer => Self::LocalDirs,
        }
    }
}

/// Media discoverer description (`struct libvlc_media_discoverer_description_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibvlcMediaDiscovererDescription {
    pub name: String,
    pub longname: String,
    pub category: LibvlcMediaDiscovererCategory,
}

/// Input item representation (`input_item_t`) sufficient for service discovery
/// item ownership tracking and media wrapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub meta: VlcMeta,
    owner_media_id: Option<u64>,
}

impl InputItem {
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: next_id(),
            uri: uri.into(),
            name: name.into(),
            meta: VlcMeta::new(),
            owner_media_id: None,
        }
    }

    /// Mirrors `input_item_GetLibvlcOwner()`.
    pub fn libvlc_owner_id(&self) -> Option<u64> {
        self.owner_media_id
    }

    pub fn set_libvlc_owner_id(&mut self, media_id: u64) {
        self.owner_media_id = Some(media_id);
    }
}

/// LibVLC media item (`libvlc_media_t`) created from an `InputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcMedia {
    pub id: u64,
    pub item: InputItem,
}

impl LibvlcMedia {
    /// Mirrors `libvlc_media_new_from_input_item()`.
    pub fn new_from_input_item(item: &InputItem) -> Arc<Self> {
        let id = item.libvlc_owner_id().unwrap_or_else(next_id);
        let mut cloned = item.clone();
        cloned.set_libvlc_owner_id(id);
        Arc::new(Self { id, item: cloned })
    }
}

/// Thread-safe media list (`libvlc_media_list_t`).
#[derive(Debug, Default)]
pub struct LibvlcMediaList {
    inner: Mutex<MediaListState>,
}

#[derive(Debug, Default)]
struct MediaListState {
    read_only: bool,
    items: Vec<Arc<LibvlcMedia>>,
}

impl LibvlcMediaList {
    /// Mirrors `libvlc_media_list_new()`.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn set_read_only(&self, read_only: bool) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.read_only = read_only;
        }
    }

    pub fn is_read_only(&self) -> bool {
        self.inner.lock().map(|g| g.read_only).unwrap_or(false)
    }

    /// Mirrors `libvlc_media_list_internal_add_media()`.
    pub fn internal_add_media(&self, media: Arc<LibvlcMedia>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".to_string()))?;
        guard.items.push(media);
        Ok(())
    }

    /// Mirrors `libvlc_media_list_count()`.
    pub fn count(&self) -> usize {
        self.inner.lock().map(|g| g.items.len()).unwrap_or(0)
    }

    /// Mirrors `libvlc_media_list_item_at_index()`.
    pub fn item_at_index(&self, index: usize) -> Option<Arc<LibvlcMedia>> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.items.get(index).cloned())
    }

    /// Mirrors `libvlc_media_list_internal_remove_index()`.
    pub fn internal_remove_index(&self, index: usize) -> Option<Arc<LibvlcMedia>> {
        self.inner.lock().ok().and_then(|mut g| {
            if index < g.items.len() {
                Some(g.items.remove(index))
            } else {
                None
            }
        })
    }

    /// Snapshot of all media items currently in the list.
    pub fn snapshot(&self) -> Vec<Arc<LibvlcMedia>> {
        self.inner
            .lock()
            .map(|g| g.items.clone())
            .unwrap_or_default()
    }
}

/// Registered service discovery descriptor (`vlc_sd_probe_Add` metadata).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ServiceDiscoveryModule {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

/// Active service discovery instance (`services_discovery_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ServicesDiscovery {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub category: ServicesDiscoveryCategory,
}

/// LibVLC instance (`libvlc_instance_t`) holding available service discovery
/// modules.
#[derive(Debug, Default)]
pub struct LibvlcInstance {
    modules: Mutex<Vec<ServiceDiscoveryModule>>,
}

impl LibvlcInstance {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Registers a service discovery module in this instance's probe list.
    pub fn register_service_discovery(
        &self,
        name: impl Into<String>,
        longname: impl Into<String>,
        category: ServicesDiscoveryCategory,
    ) -> VlcResult<()> {
        let mut guard = self
            .modules
            .lock()
            .map_err(|_| VlcError::Generic("instance modules lock poisoned".to_string()))?;
        guard.push(ServiceDiscoveryModule {
            name: name.into(),
            longname: longname.into(),
            category,
        });
        Ok(())
    }

    /// Mirrors `vlc_sd_GetNames()`.
    pub fn vlc_sd_get_names(&self) -> Vec<ServiceDiscoveryModule> {
        self.modules
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Mirrors `vlc_sd_Create()`.
    pub fn vlc_sd_create(&self, name: &str) -> Option<ServicesDiscovery> {
        let guard = self.modules.lock().ok()?;
        guard.iter().find(|m| m.name == name).map(|m| ServicesDiscovery {
            id: next_id(),
            name: m.name.clone(),
            description: m.longname.clone(),
            category: m.category,
        })
    }
}

/// Callback type notified when a discoverer adds a media item.
pub type MediaAddedCallback =
    Arc<dyn Fn(Option<Arc<LibvlcMedia>>, Arc<LibvlcMedia>) + Send + Sync>;

/// Callback type notified when a discoverer removes a media item.
pub type MediaRemovedCallback = Arc<dyn Fn(Arc<LibvlcMedia>) + Send + Sync>;

/// Callbacks for `libvlc_media_discoverer_new()` (`struct libvlc_media_discoverer_cbs`).
#[derive(Clone, Default)]
pub struct LibvlcMediaDiscovererCbs {
    /// Version of `LibvlcMediaDiscovererCbs` (currently only `0` is valid).
    pub version: u32,
    /// Optional callback invoked when the discoverer adds a media item.
    pub on_media_added: Option<MediaAddedCallback>,
    /// Optional callback invoked when the discoverer removes a media item.
    pub on_media_removed: Option<MediaRemovedCallback>,
}

impl std::fmt::Debug for LibvlcMediaDiscovererCbs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibvlcMediaDiscovererCbs")
            .field("version", &self.version)
            .field("on_media_added", &self.on_media_added.is_some())
            .field("on_media_removed", &self.on_media_removed.is_some())
            .finish()
    }
}

/// LibVLC media discoverer (`struct libvlc_media_discoverer_t`).
#[derive(Debug)]
pub struct LibvlcMediaDiscoverer {
    instance: Arc<LibvlcInstance>,
    sd: Option<ServicesDiscovery>,
    media_list: Arc<LibvlcMediaList>,
    cbs: Option<LibvlcMediaDiscovererCbs>,
    name: String,
}

impl LibvlcMediaDiscoverer {
    /// Create a media discoverer object by name (`libvlc_media_discoverer_new`).
    ///
    /// Rejects callback struct versions `> 0` and rejects `"podcast"` services
    /// (matching the upstream `strncasecmp(psz_name, "podcast", 7)` check).
    pub fn new(
        inst: Arc<LibvlcInstance>,
        name: &str,
        cbs: Option<LibvlcMediaDiscovererCbs>,
    ) -> VlcResult<Self> {
        if let Some(ref callbacks) = cbs {
            if callbacks.version > 0 {
                return Err(VlcError::InvalidArg(format!(
                    "unsupported media discoverer callback version: {}",
                    callbacks.version
                )));
            }
        }

        // podcast SD is a hack and only works with custom playlist callbacks.
        if name
            .as_bytes()
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"podcast"))
        {
            return Err(VlcError::Unsupported(
                "podcast service discovery is unsupported by libvlc_media_discoverer".to_string(),
            ));
        }

        let media_list = LibvlcMediaList::new();
        media_list.set_read_only(true);

        Ok(Self {
            instance: inst,
            sd: None,
            media_list,
            cbs,
            name: name.to_string(),
        })
    }

    /// Returns the discoverer's service name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the read-only media list populated by this discoverer.
    pub fn media_list(&self) -> Arc<LibvlcMediaList> {
        Arc::clone(&self.media_list)
    }

    /// Private event callback equivalent to `services_discovery_item_added()`.
    ///
    /// Wraps `item` into a `LibvlcMedia`, appends it to `media_list` while
    /// holding the list lock, releases the lock, and then notifies
    /// `cbs.on_media_added`.
    pub fn on_services_discovery_item_added(
        &self,
        parent: Option<&InputItem>,
        item: &mut InputItem,
    ) -> VlcResult<Arc<LibvlcMedia>> {
        let media = LibvlcMedia::new_from_input_item(item);
        item.set_libvlc_owner_id(media.id);

        let parent_media = parent.and_then(|p| {
            let owner_id = p.libvlc_owner_id()?;
            let snapshot = self.media_list.snapshot();
            snapshot
                .into_iter()
                .find(|m| m.id == owner_id || m.item.id == p.id)
                .or_else(|| Some(LibvlcMedia::new_from_input_item(p)))
        });

        self.media_list.internal_add_media(Arc::clone(&media))?;

        if let Some(ref cbs) = self.cbs {
            if let Some(ref on_added) = cbs.on_media_added {
                on_added(parent_media, Arc::clone(&media));
            }
        }

        Ok(media)
    }

    /// Private event callback equivalent to `services_discovery_item_removed()`.
    ///
    /// Finds the `LibvlcMedia` matching `item`'s owner ID inside `media_list`,
    /// removes it while holding the list lock, releases the lock, and then
    /// notifies `cbs.on_media_removed`.
    pub fn on_services_discovery_item_removed(&self, item: &InputItem) -> VlcResult<Arc<LibvlcMedia>> {
        let target_owner_id = item.libvlc_owner_id().ok_or_else(|| {
            VlcError::NotFound("input item has no libvlc media owner".to_string())
        })?;

        let removed = {
            let mut guard = self
                .media_list
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("media list lock poisoned".to_string()))?;

            let idx = guard
                .items
                .iter()
                .position(|m| m.id == target_owner_id)
                .ok_or_else(|| {
                    VlcError::NotFound(format!(
                        "media item for owner id {target_owner_id} not found in discoverer list"
                    ))
                })?;

            guard.items.remove(idx)
        };

        if let Some(ref cbs) = self.cbs {
            if let Some(ref on_removed) = cbs.on_media_removed {
                on_removed(Arc::clone(&removed));
            }
        }

        Ok(removed)
    }

    /// Start media discovery (`libvlc_media_discoverer_start`).
    pub fn start(&mut self) -> VlcResult<()> {
        if self.sd.is_some() {
            return Ok(());
        }
        match self.instance.vlc_sd_create(&self.name) {
            Some(sd) => {
                self.sd = Some(sd);
                Ok(())
            }
            None => Err(VlcError::NotFound(format!(
                "{}: no such discovery module found",
                self.name
            ))),
        }
    }

    /// Stop media discovery (`libvlc_media_discoverer_stop`).
    pub fn stop(&mut self) {
        self.sd = None;
    }

    /// Destroy a media discoverer object (`libvlc_media_discoverer_destroy`).
    ///
    /// If discovery is running, stops it first.
    pub fn destroy(mut self) {
        if self.sd.is_some() {
            self.stop();
        }
    }

    /// Query if the media discoverer is running (`libvlc_media_discoverer_is_running`).
    pub fn is_running(&self) -> bool {
        self.sd.is_some()
    }
}

impl Drop for LibvlcMediaDiscoverer {
    fn drop(&mut self) {
        if self.sd.is_some() {
            self.stop();
        }
    }
}

/// Create a media discoverer object by name (`libvlc_media_discoverer_new`).
pub fn libvlc_media_discoverer_new(
    inst: Arc<LibvlcInstance>,
    name: &str,
    cbs: Option<LibvlcMediaDiscovererCbs>,
) -> VlcResult<LibvlcMediaDiscoverer> {
    LibvlcMediaDiscoverer::new(inst, name, cbs)
}

/// Start media discovery (`libvlc_media_discoverer_start`).
pub fn libvlc_media_discoverer_start(mdis: &mut LibvlcMediaDiscoverer) -> VlcResult<()> {
    mdis.start()
}

/// Stop media discovery (`libvlc_media_discoverer_stop`).
pub fn libvlc_media_discoverer_stop(mdis: &mut LibvlcMediaDiscoverer) {
    mdis.stop();
}

/// Destroy a media discoverer object (`libvlc_media_discoverer_destroy`).
pub fn libvlc_media_discoverer_destroy(mdis: LibvlcMediaDiscoverer) {
    mdis.destroy();
}

/// Query if a media discoverer object is running (`libvlc_media_discoverer_is_running`).
pub fn libvlc_media_discoverer_is_running(mdis: &LibvlcMediaDiscoverer) -> bool {
    mdis.is_running()
}

/// Release an array of media discoverer service descriptions
/// (`libvlc_media_discoverer_list_release`).
pub fn libvlc_media_discoverer_list_release(services: Vec<LibvlcMediaDiscovererDescription>) {
    drop(services);
}

/// Get media discoverer services by category (`libvlc_media_discoverer_list_get`).
pub fn libvlc_media_discoverer_list_get(
    inst: &LibvlcInstance,
    category: LibvlcMediaDiscovererCategory,
) -> Vec<LibvlcMediaDiscovererDescription> {
    let core_cat = category.to_core_category();
    inst.vlc_sd_get_names()
        .into_iter()
        .filter(|m| m.category == core_cat)
        .map(|m| LibvlcMediaDiscovererDescription {
            name: m.name,
            longname: m.longname,
            category,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn test_new_rejects_podcast_prefix_and_invalid_callback_version() {
        let inst = LibvlcInstance::new();

        let err_podcast = libvlc_media_discoverer_new(Arc::clone(&inst), "podcast", None)
            .expect_err("exact 'podcast' must be rejected");
        assert!(matches!(err_podcast, VlcError::Unsupported(_)));

        let err_podcast_ci = libvlc_media_discoverer_new(Arc::clone(&inst), "Podcasts", None)
            .expect_err("case-insensitive 7-byte 'podcast' prefix must be rejected");
        assert!(matches!(err_podcast_ci, VlcError::Unsupported(_)));

        let short_name = libvlc_media_discoverer_new(Arc::clone(&inst), "pod", None)
            .expect("names shorter than 7 bytes must not match strncasecmp(..., 7)");
        assert_eq!(short_name.name(), "pod");
        assert!(short_name.media_list().is_read_only());

        let bad_cbs = LibvlcMediaDiscovererCbs {
            version: 1,
            on_media_added: None,
            on_media_removed: None,
        };
        let err_ver = libvlc_media_discoverer_new(inst, "upnp", Some(bad_cbs))
            .expect_err("version > 0 must fail");
        assert!(matches!(err_ver, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_start_stop_is_running_lifecycle() {
        let inst = LibvlcInstance::new();
        inst.register_service_discovery(
            "upnp",
            "Universal Plug'n'Play",
            ServicesDiscoveryCategory::Lan,
        )
        .unwrap();

        let mut missing = libvlc_media_discoverer_new(Arc::clone(&inst), "nonexistent", None)
            .expect("discoverer allocation succeeds before start");
        assert!(!libvlc_media_discoverer_is_running(&missing));
        assert!(matches!(
            libvlc_media_discoverer_start(&mut missing),
            Err(VlcError::NotFound(_))
        ));
        assert!(!libvlc_media_discoverer_is_running(&missing));

        let mut upnp = libvlc_media_discoverer_new(inst, "upnp", None).unwrap();
        assert!(!libvlc_media_discoverer_is_running(&upnp));
        libvlc_media_discoverer_start(&mut upnp).unwrap();
        assert!(libvlc_media_discoverer_is_running(&upnp));
        libvlc_media_discoverer_stop(&mut upnp);
        assert!(!libvlc_media_discoverer_is_running(&upnp));

        libvlc_media_discoverer_start(&mut upnp).unwrap();
        assert!(libvlc_media_discoverer_is_running(&upnp));
        libvlc_media_discoverer_destroy(upnp);
    }

    #[test]
    fn test_item_added_and_removed_callbacks_and_media_list() {
        let inst = LibvlcInstance::new();
        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

        let events_add = Arc::clone(&events);
        let events_rem = Arc::clone(&events);
        let cbs = LibvlcMediaDiscovererCbs {
            version: 0,
            on_media_added: Some(Arc::new(move |parent, media| {
                let p = parent.map(|m| m.item.name.clone()).unwrap_or_default();
                events_add
                    .lock()
                    .unwrap()
                    .push(format!("add:{}:{}", p, media.item.name));
            })),
            on_media_removed: Some(Arc::new(move |media| {
                events_rem
                    .lock()
                    .unwrap()
                    .push(format!("rem:{}", media.item.name));
            })),
        };

        let disc = libvlc_media_discoverer_new(inst, "sap", Some(cbs)).unwrap();

        let mut root_item = InputItem::new("sap://", "SAP Root");
        let root_media = disc
            .on_services_discovery_item_added(None, &mut root_item)
            .unwrap();
        assert_eq!(root_item.libvlc_owner_id(), Some(root_media.id));

        let mut child_item = InputItem::new("rtp://239.0.0.1:5004", "Channel 1");
        let child_media = disc
            .on_services_discovery_item_added(Some(&root_item), &mut child_item)
            .unwrap();
        assert_eq!(disc.media_list().count(), 2);
        assert_eq!(
            disc.media_list().item_at_index(1).map(|m| m.id),
            Some(child_media.id)
        );

        let removed = disc.on_services_discovery_item_removed(&child_item).unwrap();
        assert_eq!(removed.id, child_media.id);
        assert_eq!(disc.media_list().count(), 1);

        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                "add::SAP Root".to_string(),
                "add:SAP Root:Channel 1".to_string(),
                "rem:Channel 1".to_string(),
            ]
        );
    }

    #[test]
    fn test_list_get_filters_categories_and_release() {
        let inst = LibvlcInstance::new();
        inst.register_service_discovery("mtp", "MTP devices", ServicesDiscoveryCategory::Devices)
            .unwrap();
        inst.register_service_discovery("upnp", "UPnP", ServicesDiscoveryCategory::Lan)
            .unwrap();
        inst.register_service_discovery("sap", "SAP", ServicesDiscoveryCategory::Lan)
            .unwrap();
        inst.register_service_discovery(
            "radio",
            "Internet Radios",
            ServicesDiscoveryCategory::Internet,
        )
        .unwrap();
        inst.register_service_discovery(
            "mediadirs",
            "My Videos",
            ServicesDiscoveryCategory::MyComputer,
        )
        .unwrap();

        let lan = libvlc_media_discoverer_list_get(&inst, LibvlcMediaDiscovererCategory::Lan);
        assert_eq!(lan.len(), 2);
        assert_eq!(lan[0].name, "upnp");
        assert_eq!(lan[1].name, "sap");
        assert_eq!(lan[0].category, LibvlcMediaDiscovererCategory::Lan);
        libvlc_media_discoverer_list_release(lan);

        let devs = libvlc_media_discoverer_list_get(&inst, LibvlcMediaDiscovererCategory::Devices);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].name, "mtp");
        libvlc_media_discoverer_list_release(devs);

        let pods = libvlc_media_discoverer_list_get(&inst, LibvlcMediaDiscovererCategory::Podcasts);
        assert_eq!(pods.len(), 1);
        assert_eq!(pods[0].name, "radio");
        libvlc_media_discoverer_list_release(pods);

        let dirs =
            libvlc_media_discoverer_list_get(&inst, LibvlcMediaDiscovererCategory::LocalDirs);
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0].name, "mediadirs");
        libvlc_media_discoverer_list_release(dirs);
    }
}
