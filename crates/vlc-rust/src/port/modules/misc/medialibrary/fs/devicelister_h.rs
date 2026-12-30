//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/devicelister.h`.
//!
//! Upstream source: `modules/misc/medialibrary/fs/devicelister.h`
//! Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Declares the `vlc::medialibrary::DeviceLister` adapter implementing
//! `medialibrary::IDeviceLister` over VLC's `vlc_media_source_t` /
//! `vlc_media_tree_t` LAN discovery callbacks.

use std::sync::{Arc, Mutex, RwLock, Weak};

use crate::prelude::*;

/// Service discovery category matching VLC's `SD_CAT_LAN`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ServiceDiscoveryCategory {
    Devices,
    #[default]
    Lan,
    Podcasts,
    LocalDirs,
}

/// Lightweight metadata for a VLC parent object (`vlc_object_t*`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObject {
    pub name: String,
    pub instance_id: u64,
}

impl VlcObject {
    pub fn new(name: impl Into<String>, instance_id: u64) -> Self {
        Self {
            name: name.into(),
            instance_id,
        }
    }
}

/// Minimal representation of a VLC input item (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItem {
    pub psz_name: String,
    pub psz_uri: String,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            psz_uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Node in a VLC media tree (`input_item_node_t`).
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

/// Opaque listener handle returned when subscribing to a [`MediaTree`]
/// (`vlc_media_tree_listener_id*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MediaTreeListenerId(pub u64);

/// Callback sink mirroring `vlc_media_tree_callbacks`.
pub trait MediaTreeObserver: Send + Sync {
    fn on_children_reset(&self, tree: &MediaTree, node: &InputItemNode);
    fn on_children_added(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    );
    fn on_children_removed(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    );
}

struct RegisteredListener {
    id: MediaTreeListenerId,
    observer: Weak<dyn MediaTreeObserver>,
}

/// Thread-safe pure-Rust model of `vlc_media_tree_t`.
pub struct MediaTree {
    root: RwLock<InputItemNode>,
    listeners: Mutex<Vec<RegisteredListener>>,
    next_listener_id: Mutex<u64>,
}

impl Default for MediaTree {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaTree {
    pub fn new() -> Self {
        Self {
            root: RwLock::new(InputItemNode::default()),
            listeners: Mutex::new(Vec::new()),
            next_listener_id: Mutex::new(1),
        }
    }

    /// Returns a snapshot of the root node (`tree->root`).
    pub fn root_snapshot(&self) -> InputItemNode {
        self.root
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Subscribes `observer` to tree changes (`vlc_media_tree_AddListener`).
    ///
    /// When `notify_current_state` is `true`, `on_children_reset` is
    /// immediately dispatched for the current root node.
    pub fn add_listener(
        &self,
        observer: Weak<dyn MediaTreeObserver>,
        notify_current_state: bool,
    ) -> MediaTreeListenerId {
        let id = {
            let mut next = self
                .next_listener_id
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let assigned = MediaTreeListenerId(*next);
            *next = next.saturating_add(1);
            assigned
        };

        {
            let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
            listeners.push(RegisteredListener {
                id,
                observer: observer.clone(),
            });
        }

        if notify_current_state {
            if let Some(strong) = observer.upgrade() {
                let root = self.root_snapshot();
                strong.on_children_reset(self, &root);
            }
        }

        id
    }

    /// Unsubscribes a previously registered listener (`vlc_media_tree_RemoveListener`).
    pub fn remove_listener(&self, id: MediaTreeListenerId) -> bool {
        let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        let before = listeners.len();
        listeners.retain(|entry| entry.id != id);
        listeners.len() != before
    }

    /// Returns the number of currently active listeners.
    pub fn listener_count(&self) -> usize {
        let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        listeners.retain(|entry| entry.observer.strong_count() > 0);
        listeners.len()
    }

    /// Replaces the root children and notifies all active observers (`onChildrenReset`).
    pub fn reset_children(&self, children: Vec<InputItemNode>) {
        let snapshot = {
            let mut root = self.root.write().unwrap_or_else(|e| e.into_inner());
            root.children = children;
            root.clone()
        };

        for observer in self.active_observers() {
            observer.on_children_reset(self, &snapshot);
        }
    }

    /// Appends `added` children to the root and notifies observers (`onChildrenAdded`).
    pub fn add_children(&self, added: Vec<InputItemNode>) {
        if added.is_empty() {
            return;
        }
        let snapshot = {
            let mut root = self.root.write().unwrap_or_else(|e| e.into_inner());
            root.children.extend(added.iter().cloned());
            root.clone()
        };

        for observer in self.active_observers() {
            observer.on_children_added(self, &snapshot, &added);
        }
    }

    /// Removes matching children by URI/name from the root and notifies observers
    /// (`onChildrenRemoved`).
    pub fn remove_children(&self, removed: &[InputItemNode]) {
        if removed.is_empty() {
            return;
        }
        let snapshot = {
            let mut root = self.root.write().unwrap_or_else(|e| e.into_inner());
            root.children.retain(|existing| {
                !removed.iter().any(|target| {
                    existing.item.psz_uri == target.item.psz_uri
                        && existing.item.psz_name == target.item.psz_name
                })
            });
            root.clone()
        };

        for observer in self.active_observers() {
            observer.on_children_removed(self, &snapshot, removed);
        }
    }

    fn active_observers(&self) -> Vec<Arc<dyn MediaTreeObserver>> {
        let mut listeners = self.listeners.lock().unwrap_or_else(|e| e.into_inner());
        let mut active = Vec::with_capacity(listeners.len());
        listeners.retain(|entry| match entry.observer.upgrade() {
            Some(obs) => {
                active.push(obs);
                true
            }
            None => false,
        });
        active
    }
}

/// Pure-Rust representation of `vlc_media_source_t`.
pub struct VlcMediaSource {
    pub name: String,
    pub description: String,
    pub category: ServiceDiscoveryCategory,
    pub tree: Arc<MediaTree>,
}

impl VlcMediaSource {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        category: ServiceDiscoveryCategory,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            category,
            tree: Arc::new(MediaTree::new()),
        }
    }
}

/// Provider interface corresponding to `vlc_media_source_provider_t`.
pub trait MediaSourceProvider: Send + Sync {
    fn list_sources(&self, category: ServiceDiscoveryCategory) -> Vec<Arc<VlcMediaSource>>;
}

/// Pure-Rust port of `medialibrary::IDeviceListerCb`.
pub trait IDeviceListerCb: Send + Sync {
    /// Invoked when a device becomes available (`onDeviceMounted`).
    fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) -> bool;

    /// Invoked when a device disappears (`onDeviceUnmounted`).
    fn on_device_unmounted(&self, uuid: &str, mountpoint: &str);
}

/// Pure-Rust port of `medialibrary::IDeviceLister`.
pub trait IDeviceLister: Send + Sync {
    fn refresh(&self);
    fn start(&self, cb: Arc<dyn IDeviceListerCb>) -> bool;
    fn stop(&self);
}

/// RAII wrapper for a subscribed `vlc_media_source_t` and its
/// `vlc_media_tree_listener_id` (`DeviceLister::MediaSource`).
///
/// Mirrors the C++ move-only semantics (`MediaSource(const MediaSource&) = delete`,
/// `MediaSource(MediaSource&&) noexcept`, `~MediaSource()`): copying is
/// disallowed, moves transfer ownership, and dropping unregisters the tree
/// listener and releases the media source reference.
pub struct MediaSource {
    pub s: Option<Arc<VlcMediaSource>>,
    pub l: Option<MediaTreeListenerId>,
}

impl MediaSource {
    pub fn new(source: Arc<VlcMediaSource>) -> Self {
        Self {
            s: Some(source),
            l: None,
        }
    }

    pub fn with_listener(source: Arc<VlcMediaSource>, listener: MediaTreeListenerId) -> Self {
        Self {
            s: Some(source),
            l: Some(listener),
        }
    }
}

impl Drop for MediaSource {
    fn drop(&mut self) {
        if let (Some(source), Some(listener_id)) = (self.s.as_ref(), self.l.take()) {
            source.tree.remove_listener(listener_id);
        }
        self.s = None;
    }
}

/// Shared internal state for [`DeviceLister`] accessed by media-tree callbacks.
pub struct DeviceListerState {
    parent: VlcObject,
    provider: Option<Arc<dyn MediaSourceProvider>>,
    cb: RwLock<Option<Arc<dyn IDeviceListerCb>>>,
    mutex: Mutex<Vec<MediaSource>>,
}

impl DeviceListerState {
    fn current_cb(&self) -> Option<Arc<dyn IDeviceListerCb>> {
        self.cb.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn on_children_reset_impl(&self, tree: &MediaTree, _node: &InputItemNode) {
        let Some(cb) = self.current_cb() else {
            return;
        };
        let root = tree.root_snapshot();
        for child in &root.children {
            cb.on_device_mounted(&child.item.psz_name, &child.item.psz_uri, true);
        }
    }

    fn on_children_added_impl(
        &self,
        _tree: &MediaTree,
        _node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        let Some(cb) = self.current_cb() else {
            return;
        };
        for child in children {
            cb.on_device_mounted(&child.item.psz_name, &child.item.psz_uri, true);
        }
    }

    fn on_children_removed_impl(
        &self,
        _tree: &MediaTree,
        _node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        let Some(cb) = self.current_cb() else {
            return;
        };
        for child in children {
            cb.on_device_unmounted(&child.item.psz_name, &child.item.psz_uri);
        }
    }
}

impl MediaTreeObserver for DeviceListerState {
    fn on_children_reset(&self, tree: &MediaTree, node: &InputItemNode) {
        self.on_children_reset_impl(tree, node);
    }

    fn on_children_added(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        self.on_children_added_impl(tree, node, children);
    }

    fn on_children_removed(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        self.on_children_removed_impl(tree, node, children);
    }
}

/// Pure-Rust port of `vlc::medialibrary::DeviceLister`.
///
/// Subscribes to LAN `vlc_media_source_t` trees and forwards device mount and
/// unmount events to `ml::IDeviceListerCb`.
pub struct DeviceLister {
    state: Arc<DeviceListerState>,
}

impl DeviceLister {
    /// Constructs a `DeviceLister` bound to `parent` (`DeviceLister(vlc_object_t* parent)`).
    pub fn new(parent: VlcObject) -> Self {
        Self {
            state: Arc::new(DeviceListerState {
                parent,
                provider: None,
                cb: RwLock::new(None),
                mutex: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Constructs a `DeviceLister` with an explicit [`MediaSourceProvider`].
    pub fn with_provider(parent: VlcObject, provider: Arc<dyn MediaSourceProvider>) -> Self {
        Self {
            state: Arc::new(DeviceListerState {
                parent,
                provider: Some(provider),
                cb: RwLock::new(None),
                mutex: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Returns a reference to the parent VLC object metadata (`m_parent`).
    pub fn parent(&self) -> &VlcObject {
        &self.state.parent
    }

    /// Returns the number of active subscribed media sources (`m_mediaSources.size()`).
    pub fn media_source_count(&self) -> usize {
        self.state
            .mutex
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Static callback dispatcher corresponding to `DeviceLister::onChildrenReset`.
    pub fn dispatch_children_reset(
        lister: &Weak<DeviceListerState>,
        tree: &MediaTree,
        node: &InputItemNode,
    ) {
        if let Some(state) = lister.upgrade() {
            state.on_children_reset_impl(tree, node);
        }
    }

    /// Static callback dispatcher corresponding to `DeviceLister::onChildrenAdded`.
    pub fn dispatch_children_added(
        lister: &Weak<DeviceListerState>,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        if let Some(state) = lister.upgrade() {
            state.on_children_added_impl(tree, node, children);
        }
    }

    /// Static callback dispatcher corresponding to `DeviceLister::onChildrenRemoved`.
    pub fn dispatch_children_removed(
        lister: &Weak<DeviceListerState>,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        if let Some(state) = lister.upgrade() {
            state.on_children_removed_impl(tree, node, children);
        }
    }

    /// Instance callback corresponding to `DeviceLister::onChildrenReset`.
    pub fn on_children_reset(&self, tree: &MediaTree, node: &InputItemNode) {
        self.state.on_children_reset_impl(tree, node);
    }

    /// Instance callback corresponding to `DeviceLister::onChildrenAdded`.
    pub fn on_children_added(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        self.state.on_children_added_impl(tree, node, children);
    }

    /// Instance callback corresponding to `DeviceLister::onChildrenRemoved`.
    pub fn on_children_removed(
        &self,
        tree: &MediaTree,
        node: &InputItemNode,
        children: &[InputItemNode],
    ) {
        self.state.on_children_removed_impl(tree, node, children);
    }
}

impl IDeviceLister for DeviceLister {
    fn refresh(&self) {
        // Device updates are propagated asynchronously via media tree callbacks.
    }

    fn start(&self, cb: Arc<dyn IDeviceListerCb>) -> bool {
        let mut media_sources = self.state.mutex.lock().unwrap_or_else(|e| e.into_inner());
        let Some(provider) = self.state.provider.as_ref() else {
            return false;
        };

        let discovered = provider.list_sources(ServiceDiscoveryCategory::Lan);
        if discovered.is_empty() {
            return false;
        }

        {
            let mut slot = self.state.cb.write().unwrap_or_else(|e| e.into_inner());
            *slot = Some(cb);
        }

        media_sources.clear();
        let observer: Weak<dyn MediaTreeObserver> =
            Arc::downgrade(&self.state) as Weak<dyn MediaTreeObserver>;
        for raw_source in discovered {
            let listener_id = raw_source.tree.add_listener(observer.clone(), true);
            media_sources.push(MediaSource::with_listener(raw_source, listener_id));
        }

        !media_sources.is_empty()
    }

    fn stop(&self) {
        let mut media_sources = self.state.mutex.lock().unwrap_or_else(|e| e.into_inner());
        media_sources.clear();
        let mut slot = self.state.cb.write().unwrap_or_else(|e| e.into_inner());
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestProvider {
        sources: Vec<Arc<VlcMediaSource>>,
    }

    impl MediaSourceProvider for TestProvider {
        fn list_sources(&self, category: ServiceDiscoveryCategory) -> Vec<Arc<VlcMediaSource>> {
            self.sources
                .iter()
                .filter(|s| s.category == category)
                .cloned()
                .collect()
        }
    }

    #[derive(Default)]
    struct RecordingCb {
        mounted: Mutex<Vec<(String, String, bool)>>,
        unmounted: Mutex<Vec<(String, String)>>,
    }

    impl IDeviceListerCb for RecordingCb {
        fn on_device_mounted(&self, uuid: &str, mountpoint: &str, removable: bool) -> bool {
            self.mounted
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((uuid.to_string(), mountpoint.to_string(), removable));
            true
        }

        fn on_device_unmounted(&self, uuid: &str, mountpoint: &str) {
            self.unmounted
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((uuid.to_string(), mountpoint.to_string()));
        }
    }

    #[test]
    fn start_registers_lan_sources_and_notifies_initial_children() {
        let lan_source = Arc::new(VlcMediaSource::new(
            "smb",
            "SMB Discovery",
            ServiceDiscoveryCategory::Lan,
        ));
        lan_source.tree.reset_children(vec![
            InputItemNode::new(InputItem::new("nas-box", "smb://nas-box.local")),
            InputItemNode::new(InputItem::new("media-srv", "smb://media-srv.local")),
        ]);

        let local_source = Arc::new(VlcMediaSource::new(
            "local",
            "Local Files",
            ServiceDiscoveryCategory::LocalDirs,
        ));

        let provider = Arc::new(TestProvider {
            sources: vec![lan_source.clone(), local_source.clone()],
        });
        let lister = DeviceLister::with_provider(VlcObject::new("ml", 1), provider);
        let cb = Arc::new(RecordingCb::default());

        assert!(lister.start(cb.clone()));
        assert_eq!(lister.media_source_count(), 1);
        assert_eq!(lan_source.tree.listener_count(), 1);
        assert_eq!(local_source.tree.listener_count(), 0);

        let mounted = cb.mounted.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            *mounted,
            vec![
                (
                    "nas-box".to_string(),
                    "smb://nas-box.local".to_string(),
                    true
                ),
                (
                    "media-srv".to_string(),
                    "smb://media-srv.local".to_string(),
                    true
                ),
            ]
        );
    }

    #[test]
    fn tree_mutations_forward_mount_and_unmount_events() {
        let lan_source = Arc::new(VlcMediaSource::new(
            "upnp",
            "UPnP Discovery",
            ServiceDiscoveryCategory::Lan,
        ));
        let provider = Arc::new(TestProvider {
            sources: vec![lan_source.clone()],
        });
        let lister = DeviceLister::with_provider(VlcObject::new("ml", 2), provider);
        let cb = Arc::new(RecordingCb::default());

        assert!(lister.start(cb.clone()));
        lister.refresh();

        let dev = InputItemNode::new(InputItem::new("dlna-tv", "upnp://dlna-tv"));
        lan_source.tree.add_children(vec![dev.clone()]);
        lan_source.tree.remove_children(&[dev]);

        let mounted = cb.mounted.lock().unwrap_or_else(|e| e.into_inner());
        let unmounted = cb.unmounted.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(
            *mounted,
            vec![("dlna-tv".to_string(), "upnp://dlna-tv".to_string(), true)]
        );
        assert_eq!(
            *unmounted,
            vec![("dlna-tv".to_string(), "upnp://dlna-tv".to_string())]
        );
    }

    #[test]
    fn stop_detaches_listeners_and_drops_sources() {
        let lan_source = Arc::new(VlcMediaSource::new(
            "nfs",
            "NFS Discovery",
            ServiceDiscoveryCategory::Lan,
        ));
        let provider = Arc::new(TestProvider {
            sources: vec![lan_source.clone()],
        });
        let lister = DeviceLister::with_provider(VlcObject::new("ml", 3), provider);
        let cb = Arc::new(RecordingCb::default());

        assert!(lister.start(cb.clone()));
        assert_eq!(lan_source.tree.listener_count(), 1);

        lister.stop();
        assert_eq!(lister.media_source_count(), 0);
        assert_eq!(lan_source.tree.listener_count(), 0);

        lan_source
            .tree
            .add_children(vec![InputItemNode::new(InputItem::new(
                "after-stop",
                "nfs://after-stop",
            ))]);
        assert!(
            cb.mounted
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_empty()
        );
    }

    #[test]
    fn start_returns_false_when_no_provider_or_no_lan_sources() {
        let bare = DeviceLister::new(VlcObject::new("ml", 4));
        let cb = Arc::new(RecordingCb::default());
        assert!(!bare.start(cb.clone()));
        assert_eq!(bare.media_source_count(), 0);

        let empty_provider = Arc::new(TestProvider {
            sources: vec![Arc::new(VlcMediaSource::new(
                "podcasts",
                "Podcasts",
                ServiceDiscoveryCategory::Podcasts,
            ))],
        });
        let lister = DeviceLister::with_provider(VlcObject::new("ml", 5), empty_provider);
        assert!(!lister.start(cb));
        assert_eq!(lister.media_source_count(), 0);
    }
}
