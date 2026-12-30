//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/devicelister.cpp`
//! (and `modules/misc/medialibrary/fs/devicelister.h`).
//!
//! Upstream provenance:
//! - File: `modules/misc/medialibrary/fs/devicelister.cpp`
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the VLC medialibrary network device lister (`DeviceLister`),
//! bridging VLC's `SD_CAT_LAN` media source trees (`vlc_media_source_t` /
//! `vlc_media_tree_t`) to the medialibrary `IDeviceLister` / `IDeviceListerCb`
//! callbacks.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use crate::prelude::*;

/// Service discovery category (`enum services_discovery_category_e` in
/// `include/vlc_services_discovery.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES = 1`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN = 2`).
    Lan = 2,
    /// Internet or website channels services (`SD_CAT_INTERNET = 3`).
    Internet = 3,
    /// Computer services, like Discs or Apps (`SD_CAT_MYCOMPUTER = 4`).
    MyComputer = 4,
}

/// Upstream constant alias matching `SD_CAT_LAN` passed to
/// `vlc_media_source_provider_List`.
pub const SD_CAT_LAN: ServicesDiscoveryCategory = ServicesDiscoveryCategory::Lan;

/// Media item metadata exposed by an `InputItemNode` (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Node in a `vlc_media_tree_t` hierarchy (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    pub fn with_children(item: InputItem, children: Vec<InputItemNode>) -> Self {
        Self { item, children }
    }
}

/// Opaque listener handle returned by `MediaTree::add_listener`
/// (`vlc_media_tree_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MediaTreeListenerId(pub u64);

/// Callback interface matching `vlc_media_tree_callbacks`.
pub trait MediaTreeCallbacks: Send + Sync {
    fn on_children_reset(&self, tree: &MediaTree, node: Option<&InputItemNode>);
    fn on_children_added(
        &self,
        tree: &MediaTree,
        node: Option<&InputItemNode>,
        children: &[InputItemNode],
    );
    fn on_children_removed(
        &self,
        tree: &MediaTree,
        node: Option<&InputItemNode>,
        children: &[InputItemNode],
    );
}

#[derive(Default)]
struct MediaTreeState {
    root: InputItemNode,
    listeners: Vec<(MediaTreeListenerId, Arc<dyn MediaTreeCallbacks>)>,
}

/// Thread-safe media tree (`vlc_media_tree_t`) notifying registered listeners on
/// root resets, child additions, and child removals.
pub struct MediaTree {
    state: Mutex<MediaTreeState>,
    next_listener_id: AtomicU64,
}

impl Default for MediaTree {
    fn default() -> Self {
        Self {
            state: Mutex::new(MediaTreeState::default()),
            next_listener_id: AtomicU64::new(1),
        }
    }
}

impl MediaTree {
    pub fn new(root_name: impl Into<String>, root_uri: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(MediaTreeState {
                root: InputItemNode::new(InputItem::new(root_name, root_uri)),
                listeners: Vec::new(),
            }),
            next_listener_id: AtomicU64::new(1),
        })
    }

    /// Registers a listener (`vlc_media_tree_AddListener`).
    ///
    /// When `notify_existing` is `true`, immediately emits `on_children_reset`
    /// with the current root snapshot outside the internal tree lock.
    pub fn add_listener(
        &self,
        callbacks: Arc<dyn MediaTreeCallbacks>,
        notify_existing: bool,
    ) -> MediaTreeListenerId {
        let id = MediaTreeListenerId(self.next_listener_id.fetch_add(1, Ordering::Relaxed));
        let root_snapshot = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.listeners.push((id, Arc::clone(&callbacks)));
            if notify_existing {
                Some(guard.root.clone())
            } else {
                None
            }
        };

        if let Some(root) = root_snapshot {
            callbacks.on_children_reset(self, Some(&root));
        }

        id
    }

    /// Unregisters a previously added listener (`vlc_media_tree_RemoveListener`).
    pub fn remove_listener(&self, id: MediaTreeListenerId) -> bool {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.listeners.len();
        guard.listeners.retain(|(existing, _)| *existing != id);
        guard.listeners.len() != before
    }

    /// Returns the number of currently active listeners.
    pub fn listener_count(&self) -> usize {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .listeners
            .len()
    }

    /// Returns a cloned snapshot of the root node and its children.
    pub fn root_snapshot(&self) -> InputItemNode {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .root
            .clone()
    }

    /// Replaces root children and notifies all listeners via `on_children_reset`.
    pub fn reset(&self, children: Vec<InputItemNode>) {
        let (root_snapshot, listeners) = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.root.children = children;
            let listeners: Vec<Arc<dyn MediaTreeCallbacks>> =
                guard.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect();
            (guard.root.clone(), listeners)
        };

        for listener in listeners {
            listener.on_children_reset(self, Some(&root_snapshot));
        }
    }

    /// Appends child nodes to the root and notifies all listeners via
    /// `on_children_added`.
    pub fn add_children(&self, children: Vec<InputItemNode>) {
        if children.is_empty() {
            return;
        }
        let (root_snapshot, listeners) = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard.root.children.extend(children.iter().cloned());
            let listeners: Vec<Arc<dyn MediaTreeCallbacks>> =
                guard.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect();
            (guard.root.clone(), listeners)
        };

        for listener in listeners {
            listener.on_children_added(self, Some(&root_snapshot), &children);
        }
    }

    /// Removes root children matching any URI in `uris` and notifies all
    /// listeners via `on_children_removed`.
    pub fn remove_children_by_uri(&self, uris: &[&str]) {
        if uris.is_empty() {
            return;
        }
        let (root_snapshot, removed, listeners) = {
            let mut guard = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut removed = Vec::new();
            let mut retained = Vec::with_capacity(guard.root.children.len());
            for child in guard.root.children.drain(..) {
                if uris.iter().any(|u| *u == child.item.uri) {
                    removed.push(child);
                } else {
                    retained.push(child);
                }
            }
            guard.root.children = retained;
            let listeners: Vec<Arc<dyn MediaTreeCallbacks>> =
                guard.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect();
            (guard.root.clone(), removed, listeners)
        };

        if removed.is_empty() {
            return;
        }
        for listener in listeners {
            listener.on_children_removed(self, Some(&root_snapshot), &removed);
        }
    }
}

/// Media source (`vlc_media_source_t`) owning a `MediaTree`.
pub struct MediaSource {
    name: String,
    tree: Arc<MediaTree>,
}

impl MediaSource {
    pub fn new(name: impl Into<String>, tree: Arc<MediaTree>) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            tree,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn tree(&self) -> &Arc<MediaTree> {
        &self.tree
    }
}

/// Descriptor returned by `MediaSourceProvider::list`
/// (`vlc_media_source_meta_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

impl MediaSourceMeta {
    pub fn new(
        name: impl Into<String>,
        longname: impl Into<String>,
        category: ServicesDiscoveryCategory,
    ) -> Self {
        Self {
            name: name.into(),
            longname: longname.into(),
            category,
        }
    }
}

/// Provider of `MediaSource` descriptors and instances
/// (`vlc_media_source_provider_t`).
pub trait MediaSourceProvider: Send + Sync {
    /// Lists media source metadata for `category`
    /// (`vlc_media_source_provider_List`). Returning `None` models a null
    /// provider list in upstream C++.
    fn list(&self, category: ServicesDiscoveryCategory) -> Option<Vec<MediaSourceMeta>>;

    /// Resolves a media source by name
    /// (`vlc_media_source_provider_GetMediaSource`).
    fn get_media_source(&self, name: &str) -> Option<Arc<MediaSource>>;
}

/// Default in-memory `MediaSourceProvider` implementation for configuring and
/// testing media sources.
#[derive(Default)]
pub struct RegistryMediaSourceProvider {
    entries: Mutex<HashMap<String, (MediaSourceMeta, Option<Arc<MediaSource>>)>>,
    order: Mutex<Vec<String>>,
}

impl RegistryMediaSourceProvider {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Registers a media source descriptor and optional backing `MediaSource`.
    /// Passing `None` for `source` models a provider entry whose
    /// `vlc_media_source_provider_GetMediaSource` lookup returns `nullptr`.
    pub fn register(&self, meta: MediaSourceMeta, source: Option<Arc<MediaSource>>) {
        let key = meta.name.clone();
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut order = self
            .order
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !entries.contains_key(&key) {
            order.push(key.clone());
        }
        entries.insert(key, (meta, source));
    }
}

impl MediaSourceProvider for RegistryMediaSourceProvider {
    fn list(&self, category: ServicesDiscoveryCategory) -> Option<Vec<MediaSourceMeta>> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let order = self
            .order
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut out = Vec::new();
        for key in order.iter() {
            if let Some((meta, _)) = entries.get(key)
                && meta.category == category
            {
                out.push(meta.clone());
            }
        }
        Some(out)
    }

    fn get_media_source(&self, name: &str) -> Option<Arc<MediaSource>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(name)
            .and_then(|(_, src)| src.clone())
    }
}

/// Parent VLC object context (`vlc_object_t*`) providing access to the
/// `MediaSourceProvider` (`vlc_object_instance` + `vlc_media_source_provider_Get`).
#[derive(Default)]
pub struct VlcObject {
    provider: Option<Arc<dyn MediaSourceProvider>>,
}

impl VlcObject {
    pub fn new(provider: Option<Arc<dyn MediaSourceProvider>>) -> Arc<Self> {
        Arc::new(Self { provider })
    }

    pub fn media_source_provider(&self) -> Option<&Arc<dyn MediaSourceProvider>> {
        self.provider.as_ref()
    }
}

/// Medialibrary device-lister callback sink (`ml::IDeviceListerCb`).
pub trait DeviceListerCb: Send + Sync {
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool);
    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str);
}

/// Medialibrary device-lister interface (`ml::IDeviceLister`).
pub trait IDeviceLister: Send + Sync {
    fn refresh(&self);
    fn start(&self, cb: Arc<dyn DeviceListerCb>) -> bool;
    fn stop(&self);
}

/// RAII handle mirroring `DeviceLister::MediaSource` in `devicelister.h/.cpp`.
///
/// Dropping the handle removes any registered media-tree listener before
/// releasing the `MediaSource` reference.
struct MediaSourceHandle {
    source: Arc<MediaSource>,
    listener_id: Option<MediaTreeListenerId>,
}

impl MediaSourceHandle {
    fn new(source: Arc<MediaSource>) -> Self {
        Self {
            source,
            listener_id: None,
        }
    }
}

impl Drop for MediaSourceHandle {
    fn drop(&mut self) {
        if let Some(id) = self.listener_id.take() {
            self.source.tree().remove_listener(id);
        }
    }
}

/// Shared callback dispatch bridge registered as a `MediaTreeCallbacks`
/// listener so media-tree callbacks remain decoupled from `DeviceLister`'s
/// lifecycle mutex (preventing deadlock during `start(..., notify_existing=true)`).
struct CallbackBridge {
    cb: RwLock<Option<Arc<dyn DeviceListerCb>>>,
}

impl CallbackBridge {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            cb: RwLock::new(None),
        })
    }

    fn set(&self, cb: Option<Arc<dyn DeviceListerCb>>) {
        let mut guard = self
            .cb
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = cb;
    }

    fn current(&self) -> Option<Arc<dyn DeviceListerCb>> {
        self.cb
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

impl MediaTreeCallbacks for CallbackBridge {
    fn on_children_reset(&self, tree: &MediaTree, _node: Option<&InputItemNode>) {
        let Some(cb) = self.current() else {
            return;
        };
        let root = tree.root_snapshot();
        for child in &root.children {
            cb.on_device_mounted(&child.item.name, &child.item.uri, true);
        }
    }

    fn on_children_added(
        &self,
        _tree: &MediaTree,
        _node: Option<&InputItemNode>,
        children: &[InputItemNode],
    ) {
        let Some(cb) = self.current() else {
            return;
        };
        for child in children {
            cb.on_device_mounted(&child.item.name, &child.item.uri, true);
        }
    }

    fn on_children_removed(
        &self,
        _tree: &MediaTree,
        _node: Option<&InputItemNode>,
        children: &[InputItemNode],
    ) {
        let Some(cb) = self.current() else {
            return;
        };
        for child in children {
            cb.on_device_unmounted(&child.item.name, &child.item.uri);
        }
    }
}

/// Pure-Rust port of `vlc::medialibrary::DeviceLister`.
pub struct DeviceLister {
    parent: Arc<VlcObject>,
    mutex: Mutex<Vec<MediaSourceHandle>>,
    bridge: Arc<CallbackBridge>,
}

impl DeviceLister {
    /// Constructs a `DeviceLister` bound to `parent` (`DeviceLister::DeviceLister`).
    pub fn new(parent: Arc<VlcObject>) -> Self {
        Self {
            parent,
            mutex: Mutex::new(Vec::new()),
            bridge: CallbackBridge::new(),
        }
    }

    /// Returns the parent `VlcObject`.
    pub fn parent(&self) -> &Arc<VlcObject> {
        &self.parent
    }

    /// Returns the number of active attached `MediaSource` handles.
    pub fn media_source_count(&self) -> usize {
        self.mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Equivalent to `DeviceLister::refresh`.
    ///
    /// Intentionally empty since device changes are propagated continuously
    /// through media source / media tree callbacks.
    pub fn refresh(&self) {}

    /// Starts listening to all `SD_CAT_LAN` media sources (`DeviceLister::start`).
    ///
    /// Returns `true` if at least one media source was attached, `false` if the
    /// provider or its `SD_CAT_LAN` list is unavailable or yields no sources.
    pub fn start(&self, cb: Arc<dyn DeviceListerCb>) -> bool {
        let mut media_sources = self
            .mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        media_sources.clear();

        let Some(provider) = self.parent.media_source_provider() else {
            self.bridge.set(None);
            return false;
        };

        let Some(provider_list) = provider.list(SD_CAT_LAN) else {
            self.bridge.set(None);
            return false;
        };

        self.bridge.set(Some(cb));

        for meta in provider_list {
            let Some(media_source) = provider.get_media_source(&meta.name) else {
                continue;
            };
            let mut handle = MediaSourceHandle::new(media_source);
            let listener_callbacks: Arc<dyn MediaTreeCallbacks> = Arc::clone(&self.bridge) as _;
            let listener_id = handle
                .source
                .tree()
                .add_listener(listener_callbacks, true);
            handle.listener_id = Some(listener_id);
            media_sources.push(handle);
        }

        if media_sources.is_empty() {
            self.bridge.set(None);
            return false;
        }

        true
    }

    /// Fallible wrapper around [`DeviceLister::start`] returning `VlcResult<bool>`.
    pub fn try_start(&self, cb: Arc<dyn DeviceListerCb>) -> VlcResult<bool> {
        if self.parent.media_source_provider().is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(self.start(cb))
    }

    /// Stops all attached media source listeners and clears the callback
    /// (`DeviceLister::stop`).
    pub fn stop(&self) {
        let mut media_sources = self
            .mutex
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        media_sources.clear();
        self.bridge.set(None);
    }

    /// Direct dispatch helper matching `DeviceLister::onChildrenReset`.
    pub fn on_children_reset(&self, tree: &MediaTree, node: Option<&InputItemNode>) {
        self.bridge.on_children_reset(tree, node);
    }

    /// Direct dispatch helper matching `DeviceLister::onChildrenAdded`.
    pub fn on_children_added(
        &self,
        tree: &MediaTree,
        node: Option<&InputItemNode>,
        children: &[InputItemNode],
    ) {
        self.bridge.on_children_added(tree, node, children);
    }

    /// Direct dispatch helper matching `DeviceLister::onChildrenRemoved`.
    pub fn on_children_removed(
        &self,
        tree: &MediaTree,
        node: Option<&InputItemNode>,
        children: &[InputItemNode],
    ) {
        self.bridge.on_children_removed(tree, node, children);
    }
}

impl IDeviceLister for DeviceLister {
    fn refresh(&self) {
        DeviceLister::refresh(self);
    }

    fn start(&self, cb: Arc<dyn DeviceListerCb>) -> bool {
        DeviceLister::start(self, cb)
    }

    fn stop(&self) {
        DeviceLister::stop(self);
    }
}

impl Drop for DeviceLister {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq)]
    enum DeviceEvent {
        Mounted {
            uuid: String,
            mountpoint: String,
            removable: bool,
        },
        Unmounted {
            uuid: String,
            mountpoint: String,
        },
    }

    #[derive(Default)]
    struct RecordingCb {
        events: Mutex<Vec<DeviceEvent>>,
    }

    impl RecordingCb {
        fn new() -> Arc<Self> {
            Arc::new(Self::default())
        }

        fn snapshot(&self) -> Vec<DeviceEvent> {
            self.events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone()
        }
    }

    impl DeviceListerCb for RecordingCb {
        fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) {
            self.events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(DeviceEvent::Mounted {
                    uuid: uuid.to_string(),
                    mountpoint: mountpoint.to_string(),
                    removable,
                });
        }

        fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
            self.events
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(DeviceEvent::Unmounted {
                    uuid: uuid.to_string(),
                    mountpoint: mountpoint.to_string(),
                });
        }
    }

    struct NullListProvider;
    impl MediaSourceProvider for NullListProvider {
        fn list(&self, _category: ServicesDiscoveryCategory) -> Option<Vec<MediaSourceMeta>> {
            None
        }

        fn get_media_source(&self, _name: &str) -> Option<Arc<MediaSource>> {
            None
        }
    }

    #[test]
    fn start_returns_false_when_provider_or_lan_sources_unavailable() {
        let cb = RecordingCb::new();

        // Missing provider -> Err(VlcError::NoObj) on try_start, false on start.
        let lister_no_provider = DeviceLister::new(VlcObject::new(None));
        assert_eq!(lister_no_provider.try_start(cb.clone()), Err(VlcError::NoObj));
        assert!(!lister_no_provider.start(cb.clone()));

        // Null provider list -> false.
        let lister_null_list = DeviceLister::new(VlcObject::new(Some(Arc::new(NullListProvider))));
        assert!(!lister_null_list.start(cb.clone()));

        // Only non-LAN sources or unresolvable LAN sources -> false.
        let provider = RegistryMediaSourceProvider::new();
        let usb_tree = MediaTree::new("usb", "");
        provider.register(
            MediaSourceMeta::new("usb", "USB", ServicesDiscoveryCategory::Devices),
            Some(MediaSource::new("usb", usb_tree)),
        );
        provider.register(
            MediaSourceMeta::new("ghost_lan", "Ghost LAN", SD_CAT_LAN),
            None,
        );
        let lister = DeviceLister::new(VlcObject::new(Some(provider)));
        assert!(!lister.start(cb.clone()));
        assert_eq!(lister.media_source_count(), 0);
        assert!(cb.snapshot().is_empty());
    }

    #[test]
    fn start_notifies_existing_children_and_propagates_tree_events() {
        let provider = RegistryMediaSourceProvider::new();
        let upnp_tree = MediaTree::new("upnp", "");
        upnp_tree.reset(vec![InputItemNode::new(InputItem::new(
            "NAS-1",
            "upnp://nas-1/",
        ))]);
        provider.register(
            MediaSourceMeta::new("upnp", "Universal Plug'n'Play", SD_CAT_LAN),
            Some(MediaSource::new("upnp", upnp_tree.clone())),
        );

        let lister = DeviceLister::new(VlcObject::new(Some(provider)));
        let cb = RecordingCb::new();
        assert!(lister.start(cb.clone()));
        assert_eq!(lister.media_source_count(), 1);
        assert_eq!(upnp_tree.listener_count(), 1);

        upnp_tree.add_children(vec![InputItemNode::new(InputItem::new(
            "SMB-Box",
            "smb://smb-box/",
        ))]);
        upnp_tree.remove_children_by_uri(&["upnp://nas-1/"]);
        upnp_tree.reset(vec![InputItemNode::new(InputItem::new(
            "DLNA-TV",
            "upnp://dlna-tv/",
        ))]);

        assert_eq!(
            cb.snapshot(),
            vec![
                DeviceEvent::Mounted {
                    uuid: "NAS-1".to_string(),
                    mountpoint: "upnp://nas-1/".to_string(),
                    removable: true,
                },
                DeviceEvent::Mounted {
                    uuid: "SMB-Box".to_string(),
                    mountpoint: "smb://smb-box/".to_string(),
                    removable: true,
                },
                DeviceEvent::Unmounted {
                    uuid: "NAS-1".to_string(),
                    mountpoint: "upnp://nas-1/".to_string(),
                },
                DeviceEvent::Mounted {
                    uuid: "DLNA-TV".to_string(),
                    mountpoint: "upnp://dlna-tv/".to_string(),
                    removable: true,
                },
            ]
        );
    }

    #[test]
    fn stop_detaches_listeners_and_refresh_preserves_state() {
        let provider = RegistryMediaSourceProvider::new();
        let tree = MediaTree::new("smb", "");
        provider.register(
            MediaSourceMeta::new("smb", "Samba Shares", SD_CAT_LAN),
            Some(MediaSource::new("smb", tree.clone())),
        );

        let lister = DeviceLister::new(VlcObject::new(Some(provider)));
        let cb = RecordingCb::new();
        assert!(lister.start(cb.clone()));
        assert_eq!(tree.listener_count(), 1);

        lister.refresh();
        assert_eq!(tree.listener_count(), 1);
        assert_eq!(lister.media_source_count(), 1);

        lister.stop();
        assert_eq!(tree.listener_count(), 0);
        assert_eq!(lister.media_source_count(), 0);

        tree.add_children(vec![InputItemNode::new(InputItem::new(
            "LateServer",
            "smb://late/",
        ))]);
        assert!(cb.snapshot().is_empty());
    }
}
