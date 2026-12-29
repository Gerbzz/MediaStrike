//! Pure-Rust port of `videolan/vlc` `src/media_source/media_source.c` (~363 LOC).
//!
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(unused_imports)]

use crate::prelude::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// Module name macro equivalent when compiled under test mode (`TEST_MEDIA_SOURCE`).
pub const VLC_MODULE_NAME_TEST: &str = "test";

/// VLC object type name used for `vlc_custom_create(..., "media-source-provider")`.
pub const MEDIA_SOURCE_PROVIDER_TYPENAME: &str = "media-source-provider";

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Service discovery categories (`enum services_discovery_category_e` in `vlc_services_discovery.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN`).
    Lan = 2,
    /// Internet or Website channels services (`SD_CAT_INTERNET`).
    Internet = 3,
    /// Computer services, like Discs or Apps (`SD_CAT_MYCOMPUTER`).
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Convert a raw C integer category into `Option<ServicesDiscoveryCategory>`.
    /// Returns `None` for `0` (all categories) or unknown values.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Devices),
            2 => Some(Self::Lan),
            3 => Some(Self::Internet),
            4 => Some(Self::MyComputer),
            _ => None,
        }
    }

    /// Return the underlying integer discriminant matching upstream C.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Self-contained representation of a VLC `input_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Construct a new `input_item_t` equivalent with a unique identity.
    pub fn new(uri: impl Into<String>, name: Option<impl Into<String>>) -> Self {
        Self {
            id: NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            uri: uri.into(),
            name: name.map(Into::into),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Display name matching `media->psz_name ? media->psz_name : "(null)"`.
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or("(null)")
    }
}

/// Tree node (`input_item_node_t`) inside a `VlcMediaTree`.
#[derive(Debug, Clone, Default)]
pub struct InputItemNode {
    pub item: Option<Arc<InputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Create a root node with no item.
    pub fn root() -> Self {
        Self {
            item: None,
            children: Vec::new(),
        }
    }

    /// Create a child node wrapping an `InputItem`.
    pub fn with_item(item: Arc<InputItem>) -> Self {
        Self {
            item: Some(item),
            children: Vec::new(),
        }
    }

    fn find_mut(&mut self, item_id: u64) -> Option<&mut InputItemNode> {
        for child in &mut self.children {
            if child.item.as_ref().is_some_and(|m| m.id == item_id) {
                return Some(child);
            }
            if let Some(found) = child.find_mut(item_id) {
                return Some(found);
            }
        }
        None
    }

    fn find_ref(&self, item_id: u64) -> Option<&InputItemNode> {
        for child in &self.children {
            if child.item.as_ref().is_some_and(|m| m.id == item_id) {
                return Some(child);
            }
            if let Some(found) = child.find_ref(item_id) {
                return Some(found);
            }
        }
        None
    }

    fn remove_by_id(&mut self, item_id: u64) -> bool {
        if let Some(pos) = self
            .children
            .iter()
            .position(|c| c.item.as_ref().is_some_and(|m| m.id == item_id))
        {
            self.children.remove(pos);
            return true;
        }
        for child in &mut self.children {
            if child.remove_by_id(item_id) {
                return true;
            }
        }
        false
    }
}

/// Thread-safe media tree (`vlc_media_tree_t`) storing discovered items.
#[derive(Debug)]
pub struct VlcMediaTree {
    root: Mutex<InputItemNode>,
    logs: Mutex<Vec<String>>,
}

impl Default for VlcMediaTree {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaTree {
    /// Allocate an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Self {
        Self {
            root: Mutex::new(InputItemNode::root()),
            logs: Mutex::new(Vec::new()),
        }
    }

    /// Lock the media tree (`vlc_media_tree_Lock`).
    pub fn lock(&self) -> MutexGuard<'_, InputItemNode> {
        self.root.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Find a node matching `media` (`vlc_media_tree_Find`).
    pub fn find<'a>(root: &'a InputItemNode, media: &InputItem) -> Option<&'a InputItemNode> {
        root.find_ref(media.id)
    }

    /// Add `media` under `parent` (or the tree root when `parent` is `None`).
    /// Mirrors `vlc_media_tree_Add`.
    pub fn add_locked(
        root: &mut InputItemNode,
        parent: Option<&InputItem>,
        media: Arc<InputItem>,
    ) -> VlcResult<()> {
        let target = match parent {
            Some(p) => root
                .find_mut(p.id)
                .ok_or_else(|| VlcError::NotFound("parent node not found in media tree".into()))?,
            None => root,
        };
        target.children.push(InputItemNode::with_item(media));
        Ok(())
    }

    /// Remove `media` from the tree (`vlc_media_tree_Remove`).
    pub fn remove_locked(root: &mut InputItemNode, media: &InputItem) -> bool {
        root.remove_by_id(media.id)
    }

    /// Append a diagnostic log message (mirrors `msg_Dbg` / `msg_Err` on SD callbacks).
    fn record_log(&self, message: String) {
        let mut logs = self.logs.lock().unwrap_or_else(|e| e.into_inner());
        logs.push(message);
    }

    /// Return a snapshot of diagnostic log messages emitted on this tree.
    pub fn logs(&self) -> Vec<String> {
        self.logs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Owner callbacks context passed to a services discovery module
/// (`struct services_discovery_owner_t` + `struct services_discovery_callbacks`).
#[derive(Debug, Clone)]
pub struct ServicesDiscoveryOwner {
    tree: Arc<VlcMediaTree>,
}

impl ServicesDiscoveryOwner {
    fn new(tree: Arc<VlcMediaTree>) -> Self {
        Self { tree }
    }

    /// Callback invoked when a new item is added by services discovery
    /// (`services_discovery_item_added` in `media_source.c`).
    pub fn item_added(
        &self,
        parent: Option<&InputItem>,
        media: Arc<InputItem>,
    ) -> VlcResult<()> {
        self.tree
            .record_log(format!("adding: {}", media.display_name()));

        let mut root = self.tree.lock();
        let res = VlcMediaTree::add_locked(&mut root, parent, media);
        if res.is_err() {
            self.tree
                .record_log("could not allocate media tree node".to_string());
        }
        res
    }

    /// Callback invoked when an item is removed by services discovery
    /// (`services_discovery_item_removed` in `media_source.c`).
    pub fn item_removed(&self, media: &InputItem) -> bool {
        self.tree
            .record_log(format!("removing: {}", media.display_name()));

        let mut root = self.tree.lock();
        let removed = VlcMediaTree::remove_locked(&mut root, media);
        drop(root);

        if !removed {
            self.tree
                .record_log("removing item not added".to_string());
        }
        removed
    }
}

/// Active services discovery module instance (`services_discovery_t`).
pub trait ServicesDiscoveryInstance: Send + Sync + std::fmt::Debug {
    /// Human-readable description populated during `vlc_sd_Create()`.
    fn description(&self) -> &str;

    /// Optional explicit teardown hook invoked by `vlc_sd_Destroy()`.
    fn destroy(&mut self) {}
}

/// Factory/descriptor for creating a named services discovery module.
pub trait ServicesDiscoveryFactory: Send + Sync + std::fmt::Debug {
    /// Create a services discovery instance (`vlc_sd_Create`).
    /// May invoke `owner.item_added(...)` during creation.
    fn create(
        &self,
        name: &str,
        owner: &ServicesDiscoveryOwner,
    ) -> VlcResult<Box<dyn ServicesDiscoveryInstance>>;
}

/// Default in-memory services discovery descriptor for registered modules.
#[derive(Debug, Clone)]
pub struct RegisteredSdModule {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
    pub description: String,
    pub initial_items: Vec<Arc<InputItem>>,
    pub fail_on_create: bool,
    pub destroyed_counter: Option<Arc<AtomicU64>>,
}

#[derive(Debug)]
struct DefaultSdInstance {
    description: String,
    destroyed_counter: Option<Arc<AtomicU64>>,
}

impl ServicesDiscoveryInstance for DefaultSdInstance {
    fn description(&self) -> &str {
        &self.description
    }

    fn destroy(&mut self) {
        if let Some(counter) = &self.destroyed_counter {
            counter.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Registry holding available services discovery modules (`vlc_sd_GetNames` / `vlc_sd_Create`).
#[derive(Debug, Default)]
pub struct ServicesDiscoveryRegistry {
    modules: Mutex<Vec<RegisteredSdModule>>,
    custom_factories: Mutex<HashMap<String, Arc<dyn ServicesDiscoveryFactory>>>,
}

impl ServicesDiscoveryRegistry {
    /// Create an empty services discovery registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a declarative services discovery module descriptor.
    pub fn register_module(&self, module: RegisteredSdModule) {
        let mut mods = self.modules.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = mods.iter_mut().find(|m| m.name == module.name) {
            *existing = module;
        } else {
            mods.push(module);
        }
    }

    /// Register a custom factory for a module name alongside its metadata.
    pub fn register_factory(
        &self,
        meta: VlcMediaSourceMeta,
        factory: Arc<dyn ServicesDiscoveryFactory>,
    ) {
        self.register_module(RegisteredSdModule {
            name: meta.name.clone(),
            longname: meta.longname,
            category: meta.category,
            description: meta.name.clone(),
            initial_items: Vec::new(),
            fail_on_create: false,
            destroyed_counter: None,
        });
        let mut factories = self
            .custom_factories
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        factories.insert(meta.name, factory);
    }

    /// Query available services discovery module metadata (`vlc_sd_GetNames`).
    /// Returns `None` when no modules are registered, matching upstream `vlc_sd_GetNames()`.
    pub fn get_names(&self) -> Option<Vec<VlcMediaSourceMeta>> {
        let mods = self.modules.lock().unwrap_or_else(|e| e.into_inner());
        if mods.is_empty() {
            return None;
        }
        Some(
            mods.iter()
                .map(|m| VlcMediaSourceMeta {
                    name: m.name.clone(),
                    longname: m.longname.clone(),
                    category: m.category,
                })
                .collect(),
        )
    }

    /// Instantiate a services discovery module (`vlc_sd_Create`).
    pub fn create(
        &self,
        name: &str,
        owner: &ServicesDiscoveryOwner,
    ) -> VlcResult<Box<dyn ServicesDiscoveryInstance>> {
        let custom = {
            let factories = self
                .custom_factories
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            factories.get(name).cloned()
        };
        if let Some(factory) = custom {
            return factory.create(name, owner);
        }

        let module = {
            let mods = self.modules.lock().unwrap_or_else(|e| e.into_inner());
            mods.iter().find(|m| m.name == name).cloned()
        }
        .ok_or_else(|| VlcError::NotFound(format!("services discovery '{name}' not found")))?;

        if module.fail_on_create {
            return Err(VlcError::Generic(format!(
                "services discovery '{name}' failed to initialize"
            )));
        }

        for item in &module.initial_items {
            owner.item_added(None, Arc::clone(item))?;
        }

        Ok(Box::new(DefaultSdInstance {
            description: module.description,
            destroyed_counter: module.destroyed_counter,
        }))
    }
}

/// Private state for a media source (`media_source_private_t`).
#[derive(Debug)]
struct MediaSourceEntry {
    tree: Arc<VlcMediaTree>,
    description: String,
    name: String,
    rc: Mutex<usize>,
    sd: Mutex<Option<Box<dyn ServicesDiscoveryInstance>>>,
}

/// Refcounted media source handle (`vlc_media_source_t`).
///
/// Cloning or calling `hold()` increments the provider-managed reference count.
/// Dropping or calling `release()` decrements the reference count and closes the
/// associated services discovery when it reaches zero.
#[derive(Debug)]
pub struct VlcMediaSource {
    entry: Arc<MediaSourceEntry>,
    owner: Arc<VlcMediaSourceProvider>,
}

impl VlcMediaSource {
    /// Access the media tree associated with this media source (`ms->tree`).
    pub fn tree(&self) -> &Arc<VlcMediaTree> {
        &self.entry.tree
    }

    /// Human-readable description (`ms->description`).
    pub fn description(&self) -> &str {
        &self.entry.description
    }

    /// Name used to open this media source.
    pub fn name(&self) -> &str {
        &self.entry.name
    }

    /// Current reference count (for diagnostics/testing).
    pub fn ref_count(&self) -> usize {
        let _guard = self.owner.lock.lock().unwrap_or_else(|e| e.into_inner());
        *self.entry.rc.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Increase the media source reference count (`vlc_media_source_Hold`).
    pub fn hold(&self) -> Self {
        let _guard = self.owner.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut rc = self.entry.rc.lock().unwrap_or_else(|e| e.into_inner());
        assert!(*rc != 0, "cannot hold media source with zero refcount");
        *rc += 1;
        Self {
            entry: Arc::clone(&self.entry),
            owner: Arc::clone(&self.owner),
        }
    }

    /// Decrease the media source reference count (`vlc_media_source_Release`).
    pub fn release(self) {
        drop(self);
    }
}

impl Clone for VlcMediaSource {
    fn clone(&self) -> Self {
        self.hold()
    }
}

impl Drop for VlcMediaSource {
    fn drop(&mut self) {
        let should_delete = {
            let mut list = self.owner.lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut rc = self.entry.rc.lock().unwrap_or_else(|e| e.into_inner());
            assert!(*rc != 0, "media source refcount underflow");
            *rc -= 1;
            if *rc != 0 {
                false
            } else {
                list.retain(|e| !Arc::ptr_eq(e, &self.entry));
                true
            }
        };

        if should_delete {
            // Destroy SD outside of provider->lock, matching vlc_media_source_Delete().
            let mut sd_slot = self.entry.sd.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(mut sd) = sd_slot.take() {
                sd.destroy();
            }
        }
    }
}

/// Structure containing the description of a media source (`struct vlc_media_source_meta`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

/// List of media source metadata (`vlc_media_source_meta_list_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMediaSourceMetaList {
    vec: Vec<VlcMediaSourceMeta>,
}

impl VlcMediaSourceMetaList {
    /// Return the number of items in the list (`vlc_media_source_meta_list_Count`).
    pub fn count(&self) -> usize {
        self.vec.len()
    }

    /// Return `true` when the list contains no items.
    pub fn is_empty(&self) -> bool {
        self.vec.is_empty()
    }

    /// Return the item at `index` (`vlc_media_source_meta_list_Get`).
    pub fn get(&self, index: usize) -> Option<&VlcMediaSourceMeta> {
        self.vec.get(index)
    }

    /// Iterate over all metadata entries in the list.
    pub fn iter(&self) -> std::slice::Iter<'_, VlcMediaSourceMeta> {
        self.vec.iter()
    }

    /// Borrow the underlying slice of metadata entries.
    pub fn as_slice(&self) -> &[VlcMediaSourceMeta] {
        &self.vec
    }
}

/// Media source provider (`struct vlc_media_source_provider_t`).
#[derive(Debug)]
pub struct VlcMediaSourceProvider {
    lock: Mutex<Vec<Arc<MediaSourceEntry>>>,
    registry: ServicesDiscoveryRegistry,
}

impl Default for VlcMediaSourceProvider {
    fn default() -> Self {
        Self {
            lock: Mutex::new(Vec::new()),
            registry: ServicesDiscoveryRegistry::new(),
        }
    }
}

impl VlcMediaSourceProvider {
    /// Create a new media source provider (`vlc_media_source_provider_New`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Create a provider backed by a pre-populated `ServicesDiscoveryRegistry`.
    pub fn with_registry(registry: ServicesDiscoveryRegistry) -> Arc<Self> {
        Arc::new(Self {
            lock: Mutex::new(Vec::new()),
            registry,
        })
    }

    /// Access the provider's services discovery registry.
    pub fn registry(&self) -> &ServicesDiscoveryRegistry {
        &self.registry
    }

    /// Number of currently open media sources tracked by this provider.
    pub fn active_count(&self) -> usize {
        self.lock.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// Create a new media source and open its services discovery (`vlc_media_source_New`).
    fn create_media_source(&self, name: &str) -> VlcResult<Arc<MediaSourceEntry>> {
        // vlc_sd_Create() may call services_discovery_item_added(), which will read
        // its tree, so the tree must be initialized first.
        let tree = Arc::new(VlcMediaTree::new());
        let owner = ServicesDiscoveryOwner::new(Arc::clone(&tree));
        let sd = self.registry.create(name, &owner)?;
        let description = sd.description().to_string();

        Ok(Arc::new(MediaSourceEntry {
            tree,
            description,
            name: name.to_string(),
            rc: Mutex::new(1),
            sd: Mutex::new(Some(sd)),
        }))
    }

    /// Return the media source identified by `name`, opening it if needed
    /// (`vlc_media_source_provider_GetMediaSource`).
    pub fn get_media_source(self: &Arc<Self>, name: &str) -> VlcResult<VlcMediaSource> {
        let mut list = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = list.iter().find(|e| e.name == name).cloned() {
            let mut rc = entry.rc.lock().unwrap_or_else(|e| e.into_inner());
            assert!(*rc != 0, "found zombie media source with zero refcount");
            *rc += 1;
            drop(rc);
            return Ok(VlcMediaSource {
                entry,
                owner: Arc::clone(self),
            });
        }

        let entry = self.create_media_source(name)?;
        list.push(Arc::clone(&entry));
        Ok(VlcMediaSource {
            entry,
            owner: Arc::clone(self),
        })
    }

    /// Return the list of metadata of available media sources (`vlc_media_source_provider_List`).
    ///
    /// If `category` is `Some(cat)`, only media sources for that category are listed.
    /// Returns `None` when `vlc_sd_GetNames` produces no modules (matching C `NULL`).
    pub fn list(&self, category: Option<ServicesDiscoveryCategory>) -> Option<VlcMediaSourceMetaList> {
        let all = self.registry.get_names()?;
        let vec = match category {
            Some(cat) => all.into_iter().filter(|m| m.category == cat).collect(),
            None => all,
        };
        Some(VlcMediaSourceMetaList { vec })
    }
}

/// Free-function wrapper for `vlc_media_source_Hold`.
pub fn vlc_media_source_hold(ms: &VlcMediaSource) -> VlcMediaSource {
    ms.hold()
}

/// Free-function wrapper for `vlc_media_source_Release`.
pub fn vlc_media_source_release(ms: VlcMediaSource) {
    ms.release();
}

/// Free-function wrapper for `vlc_media_source_provider_New`.
pub fn vlc_media_source_provider_new() -> Arc<VlcMediaSourceProvider> {
    VlcMediaSourceProvider::new()
}

/// Free-function wrapper for `vlc_media_source_provider_Delete`.
pub fn vlc_media_source_provider_delete(provider: Arc<VlcMediaSourceProvider>) {
    drop(provider);
}

/// Free-function wrapper for `vlc_media_source_provider_GetMediaSource`.
pub fn vlc_media_source_provider_get_media_source(
    provider: &Arc<VlcMediaSourceProvider>,
    name: &str,
) -> VlcResult<VlcMediaSource> {
    provider.get_media_source(name)
}

/// Free-function wrapper for `vlc_media_source_provider_List`.
pub fn vlc_media_source_provider_list(
    provider: &VlcMediaSourceProvider,
    category: Option<ServicesDiscoveryCategory>,
) -> Option<VlcMediaSourceMetaList> {
    provider.list(category)
}

/// Free-function wrapper for `vlc_media_source_meta_list_Count`.
pub fn vlc_media_source_meta_list_count(list: &VlcMediaSourceMetaList) -> usize {
    list.count()
}

/// Free-function wrapper for `vlc_media_source_meta_list_Get`.
pub fn vlc_media_source_meta_list_get(
    list: &VlcMediaSourceMetaList,
    index: usize,
) -> Option<&VlcMediaSourceMeta> {
    list.get(index)
}

/// Free-function wrapper for `vlc_media_source_meta_list_Delete`.
pub fn vlc_media_source_meta_list_delete(list: VlcMediaSourceMetaList) {
    drop(list);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_get_hold_release_and_dedup() {
        let destroyed = Arc::new(AtomicU64::new(0));
        let provider = vlc_media_source_provider_new();
        provider.registry().register_module(RegisteredSdModule {
            name: "upnp".into(),
            longname: "Universal Plug'n'Play".into(),
            category: ServicesDiscoveryCategory::Lan,
            description: "UPnP".into(),
            initial_items: Vec::new(),
            fail_on_create: false,
            destroyed_counter: Some(Arc::clone(&destroyed)),
        });

        let ms1 = vlc_media_source_provider_get_media_source(&provider, "upnp").unwrap();
        assert_eq!(ms1.description(), "UPnP");
        assert_eq!(ms1.ref_count(), 1);
        assert_eq!(provider.active_count(), 1);

        let ms2 = vlc_media_source_provider_get_media_source(&provider, "upnp").unwrap();
        assert_eq!(ms1.ref_count(), 2);
        assert_eq!(provider.active_count(), 1);
        assert!(Arc::ptr_eq(ms1.tree(), ms2.tree()));

        let ms3 = vlc_media_source_hold(&ms2);
        assert_eq!(ms1.ref_count(), 3);
        assert_eq!(destroyed.load(Ordering::Relaxed), 0);

        vlc_media_source_release(ms3);
        assert_eq!(ms1.ref_count(), 2);
        assert_eq!(destroyed.load(Ordering::Relaxed), 0);

        vlc_media_source_release(ms2);
        assert_eq!(ms1.ref_count(), 1);
        assert_eq!(destroyed.load(Ordering::Relaxed), 0);

        vlc_media_source_release(ms1);
        assert_eq!(provider.active_count(), 0);
        assert_eq!(destroyed.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn test_provider_list_and_category_filtering() {
        let provider = vlc_media_source_provider_new();
        assert!(vlc_media_source_provider_list(&provider, None).is_none());

        provider.registry().register_module(RegisteredSdModule {
            name: "sap".into(),
            longname: "Network streams (SAP)".into(),
            category: ServicesDiscoveryCategory::Lan,
            description: "SAP".into(),
            initial_items: Vec::new(),
            fail_on_create: false,
            destroyed_counter: None,
        });
        provider.registry().register_module(RegisteredSdModule {
            name: "mtp".into(),
            longname: "MTP devices".into(),
            category: ServicesDiscoveryCategory::Devices,
            description: "MTP".into(),
            initial_items: Vec::new(),
            fail_on_create: false,
            destroyed_counter: None,
        });
        provider.registry().register_module(RegisteredSdModule {
            name: "podcast".into(),
            longname: "Podcasts".into(),
            category: ServicesDiscoveryCategory::Internet,
            description: "Podcasts".into(),
            initial_items: Vec::new(),
            fail_on_create: false,
            destroyed_counter: None,
        });

        let all = vlc_media_source_provider_list(&provider, None).unwrap();
        assert_eq!(vlc_media_source_meta_list_count(&all), 3);
        assert_eq!(
            vlc_media_source_meta_list_get(&all, 1).unwrap().name,
            "mtp"
        );

        let lan =
            vlc_media_source_provider_list(&provider, Some(ServicesDiscoveryCategory::Lan))
                .unwrap();
        assert_eq!(vlc_media_source_meta_list_count(&lan), 1);
        assert_eq!(vlc_media_source_meta_list_get(&lan, 0).unwrap().name, "sap");

        let my_pc = vlc_media_source_provider_list(
            &provider,
            Some(ServicesDiscoveryCategory::MyComputer),
        )
        .unwrap();
        assert_eq!(vlc_media_source_meta_list_count(&my_pc), 0);
        vlc_media_source_meta_list_delete(my_pc);
    }

    #[test]
    fn test_sd_callbacks_item_added_and_removed() {
        #[derive(Debug)]
        struct DynamicFactory {
            parent_item: Arc<InputItem>,
            child_item: Arc<InputItem>,
            unnamed_item: Arc<InputItem>,
        }

        #[derive(Debug)]
        struct DynamicInstance;
        impl ServicesDiscoveryInstance for DynamicInstance {
            fn description(&self) -> &str {
                "Dynamic SD"
            }
        }

        impl ServicesDiscoveryFactory for DynamicFactory {
            fn create(
                &self,
                _name: &str,
                owner: &ServicesDiscoveryOwner,
            ) -> VlcResult<Box<dyn ServicesDiscoveryInstance>> {
                // Emitted synchronously during vlc_sd_Create(), requiring tree pre-init.
                owner.item_added(None, Arc::clone(&self.parent_item))?;
                owner.item_added(Some(&self.parent_item), Arc::clone(&self.child_item))?;
                owner.item_added(None, Arc::clone(&self.unnamed_item))?;
                assert!(owner.item_removed(&self.child_item));
                // Removing an item that was never added should log and return false.
                let stranger = Arc::new(InputItem::new("vlc://stranger", Some("stranger")));
                assert!(!owner.item_removed(&stranger));
                Ok(Box::new(DynamicInstance))
            }
        }

        let parent_item = Arc::new(InputItem::new("vlc://folder", Some("Folder")));
        let child_item = Arc::new(InputItem::new("vlc://folder/track", Some("Track 1")));
        let unnamed_item = Arc::new(InputItem::new("vlc://unnamed", None::<&str>));

        let provider = vlc_media_source_provider_new();
        provider.registry().register_factory(
            VlcMediaSourceMeta {
                name: "dyn".into(),
                longname: "Dynamic".into(),
                category: ServicesDiscoveryCategory::MyComputer,
            },
            Arc::new(DynamicFactory {
                parent_item: Arc::clone(&parent_item),
                child_item: Arc::clone(&child_item),
                unnamed_item: Arc::clone(&unnamed_item),
            }),
        );

        let ms = provider.get_media_source("dyn").unwrap();
        assert_eq!(ms.description(), "Dynamic SD");

        let tree_guard = ms.tree().lock();
        assert_eq!(tree_guard.children.len(), 2);
        let folder_node = VlcMediaTree::find(&tree_guard, &parent_item).unwrap();
        assert!(folder_node.children.is_empty());
        assert!(VlcMediaTree::find(&tree_guard, &unnamed_item).is_some());
        drop(tree_guard);

        let logs = ms.tree().logs();
        assert!(logs.iter().any(|l| l == "adding: Folder"));
        assert!(logs.iter().any(|l| l == "adding: (null)"));
        assert!(logs.iter().any(|l| l == "removing: Track 1"));
        assert!(logs.iter().any(|l| l == "removing item not added"));
    }

    #[test]
    fn test_sd_create_failure_cleans_up_without_registering() {
        let provider = vlc_media_source_provider_new();
        provider.registry().register_module(RegisteredSdModule {
            name: "broken".into(),
            longname: "Broken SD".into(),
            category: ServicesDiscoveryCategory::Devices,
            description: "Broken".into(),
            initial_items: Vec::new(),
            fail_on_create: true,
            destroyed_counter: None,
        });

        assert!(provider.get_media_source("broken").is_err());
        assert!(provider.get_media_source("missing").is_err());
        assert_eq!(provider.active_count(), 0);
    }
}
