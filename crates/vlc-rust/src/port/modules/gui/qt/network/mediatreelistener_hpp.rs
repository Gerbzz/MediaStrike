//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/mediatreelistener.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/network/mediatreelistener.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! Provides [`MediaTreeListener`] and [`MediaTreeListenerCb`], an RAII listener
//! wrapper over a shared [`MediaTree`] (`MediaTreePtr`) that guarantees the
//! listener registration ([`ListenerPtr`]) is unregistered before the callback
//! handler or tree handle is destroyed.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Opaque identifier for a registered media tree listener (`vlc_media_tree_listener_id`).
pub type VlcMediaTreeListenerId = u64;

/// Pure-Rust representation of an upstream `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemNode {
    pub id: u64,
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
    pub children: Vec<Arc<InputItemNode>>,
}

impl InputItemNode {
    /// Creates a new `InputItemNode` with the given identifier, display name, and URI.
    pub fn new(id: u64, name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
            children: Vec::new(),
        }
    }
}

/// RAII listener handle mirroring:
/// `std::unique_ptr<vlc_media_tree_listener_id, std::function<void(vlc_media_tree_listener_id*)>>`.
///
/// Dropping or resetting an active `ListenerPtr` invokes its deleter exactly once.
pub struct ListenerPtr {
    id: Option<VlcMediaTreeListenerId>,
    deleter: Option<Box<dyn FnOnce(VlcMediaTreeListenerId) + Send + Sync>>,
}

impl ListenerPtr {
    /// Creates an active `ListenerPtr` wrapping `id` and a custom `deleter`.
    pub fn new<F>(id: VlcMediaTreeListenerId, deleter: F) -> Self
    where
        F: FnOnce(VlcMediaTreeListenerId) + Send + Sync + 'static,
    {
        Self {
            id: Some(id),
            deleter: Some(Box::new(deleter)),
        }
    }

    /// Creates an empty (`nullptr`) `ListenerPtr`.
    pub fn empty() -> Self {
        Self {
            id: None,
            deleter: None,
        }
    }

    /// Returns the underlying listener ID if active.
    pub fn id(&self) -> Option<VlcMediaTreeListenerId> {
        self.id
    }

    /// Returns `true` if this handle owns an active listener registration.
    pub fn is_active(&self) -> bool {
        self.id.is_some()
    }

    /// Replaces the owned listener handle, running the previous deleter first if active.
    pub fn reset(&mut self, next: Option<Self>) {
        if let (Some(id), Some(deleter)) = (self.id.take(), self.deleter.take()) {
            deleter(id);
        }
        if let Some(mut next_ptr) = next {
            self.id = next_ptr.id.take();
            self.deleter = next_ptr.deleter.take();
        }
    }
}

impl Default for ListenerPtr {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for ListenerPtr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListenerPtr")
            .field("id", &self.id)
            .field("active", &self.is_active())
            .finish()
    }
}

impl Drop for ListenerPtr {
    fn drop(&mut self) {
        if let (Some(id), Some(deleter)) = (self.id.take(), self.deleter.take()) {
            deleter(id);
        }
    }
}

#[derive(Default)]
struct MediaTreeState {
    root: InputItemNode,
    listeners: HashMap<VlcMediaTreeListenerId, Weak<dyn MediaTreeListenerCb>>,
}

/// Shared media tree (`vlc_media_tree_t`) managing item nodes and listener callbacks.
pub struct MediaTree {
    state: Mutex<MediaTreeState>,
    next_listener_id: AtomicU64,
}

/// Shared reference-counted handle mirroring `MediaTreePtr` (`vlc_shared_data_ptr<vlc_media_tree_t>`).
pub type MediaTreePtr = Arc<MediaTree>;

impl Default for MediaTree {
    fn default() -> Self {
        Self {
            state: Mutex::new(MediaTreeState::default()),
            next_listener_id: AtomicU64::new(1),
        }
    }
}

impl fmt::Debug for MediaTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.listener_count();
        f.debug_struct("MediaTree")
            .field("listener_count", &count)
            .finish()
    }
}

impl MediaTree {
    /// Creates an empty shared [`MediaTree`].
    pub fn new() -> MediaTreePtr {
        Arc::new(Self::default())
    }

    /// Creates a shared [`MediaTree`] initialized with the provided root node.
    pub fn with_root(root: InputItemNode) -> MediaTreePtr {
        Arc::new(Self {
            state: Mutex::new(MediaTreeState {
                root,
                listeners: HashMap::new(),
            }),
            next_listener_id: AtomicU64::new(1),
        })
    }

    /// Returns the number of currently registered live listeners.
    pub fn listener_count(&self) -> usize {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.listeners.retain(|_, cb| cb.strong_count() > 0);
        guard.listeners.len()
    }

    /// Registers `cb` on this tree (mirroring `vlc_media_tree_AddListener`).
    ///
    /// When `notify_current_state` is `true` and the root node already has children,
    /// `on_item_added` is immediately delivered to `cb` outside the tree lock.
    pub fn add_listener(
        self: &Arc<Self>,
        cb: &Arc<dyn MediaTreeListenerCb>,
        notify_current_state: bool,
    ) -> ListenerPtr {
        let id = self.next_listener_id.fetch_add(1, Ordering::Relaxed);
        let initial_root = {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.listeners.insert(id, Arc::downgrade(cb));
            if notify_current_state && !guard.root.children.is_empty() {
                Some(guard.root.clone())
            } else {
                None
            }
        };

        if let Some(root) = initial_root {
            cb.on_item_added(self, &root, &root.children);
        }

        let weak_tree = Arc::downgrade(self);
        ListenerPtr::new(id, move |listener_id| {
            if let Some(tree) = weak_tree.upgrade() {
                tree.remove_listener(listener_id);
            }
        })
    }

    /// Removes the listener identified by `id` (mirroring `vlc_media_tree_RemoveListener`).
    pub fn remove_listener(&self, id: VlcMediaTreeListenerId) -> bool {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.listeners.remove(&id).is_some()
    }

    fn snapshot_listeners(&self) -> Vec<Arc<dyn MediaTreeListenerCb>> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut active = Vec::with_capacity(guard.listeners.len());
        guard.listeners.retain(|_, weak_cb| {
            if let Some(cb) = weak_cb.upgrade() {
                active.push(cb);
                true
            } else {
                false
            }
        });
        active
    }

    /// Dispatches `on_item_cleared` to all active listeners.
    pub fn notify_item_cleared(self: &Arc<Self>, node: &InputItemNode) {
        for cb in self.snapshot_listeners() {
            cb.on_item_cleared(self, node);
        }
    }

    /// Dispatches `on_item_added` to all active listeners.
    pub fn notify_item_added(
        self: &Arc<Self>,
        parent: &InputItemNode,
        children: &[Arc<InputItemNode>],
    ) {
        for cb in self.snapshot_listeners() {
            cb.on_item_added(self, parent, children);
        }
    }

    /// Dispatches `on_item_removed` to all active listeners.
    pub fn notify_item_removed(
        self: &Arc<Self>,
        node: &InputItemNode,
        children: &[Arc<InputItemNode>],
    ) {
        for cb in self.snapshot_listeners() {
            cb.on_item_removed(self, node, children);
        }
    }

    /// Dispatches `on_item_preparse_ended` to all active listeners.
    pub fn notify_item_preparse_ended(self: &Arc<Self>, node: &InputItemNode, status: i32) {
        for cb in self.snapshot_listeners() {
            cb.on_item_preparse_ended(self, node, status);
        }
    }
}

/// Callback interface mirroring `MediaTreeListener::MediaTreeListenerCb`.
pub trait MediaTreeListenerCb: Send + Sync {
    /// Invoked when `node` in `tree` is cleared.
    fn on_item_cleared(&self, tree: &MediaTreePtr, node: &InputItemNode);

    /// Invoked when `children` are added under `parent` in `tree`.
    fn on_item_added(
        &self,
        tree: &MediaTreePtr,
        parent: &InputItemNode,
        children: &[Arc<InputItemNode>],
    );

    /// Invoked when `children` are removed from `node` in `tree`.
    fn on_item_removed(
        &self,
        tree: &MediaTreePtr,
        node: &InputItemNode,
        children: &[Arc<InputItemNode>],
    );

    /// Invoked when preparsing of `node` in `tree` finishes with `status`.
    fn on_item_preparse_ended(
        &self,
        tree: &MediaTreePtr,
        node: &InputItemNode,
        status: i32,
    );
}

/// RAII listener binding a [`MediaTreePtr`] and [`MediaTreeListenerCb`].
///
/// Mirrors `MediaTreeListener` from `mediatreelistener.hpp`. Non-copyable;
/// the internal [`ListenerPtr`] is explicitly dropped first so the tree stops
/// dispatching callbacks before `cb` and `tree` are released.
pub struct MediaTreeListener {
    // Must be destroyed first: callbacks run from other threads and use `cb`
    // until the listener is removed from the tree.
    listener: Option<ListenerPtr>,
    pub cb: Arc<dyn MediaTreeListenerCb>,
    pub tree: MediaTreePtr,
}

impl MediaTreeListener {
    /// Constructs a [`MediaTreeListener`] and registers `cb` on `tree`,
    /// notifying any existing root children (`notify_current_state = true`).
    pub fn new(tree: MediaTreePtr, cb: Arc<dyn MediaTreeListenerCb>) -> Self {
        Self::with_notify(tree, cb, true)
    }

    /// Constructs a [`MediaTreeListener`] with explicit `notify_current_state` control.
    pub fn with_notify(
        tree: MediaTreePtr,
        cb: Arc<dyn MediaTreeListenerCb>,
        notify_current_state: bool,
    ) -> Self {
        let listener = tree.add_listener(&cb, notify_current_state);
        Self {
            listener: Some(listener),
            cb,
            tree,
        }
    }

    /// Returns `true` if the listener is currently attached to `tree`.
    pub fn is_listening(&self) -> bool {
        self.listener.as_ref().is_some_and(ListenerPtr::is_active)
    }

    /// Returns the active listener registration ID, if attached.
    pub fn listener_id(&self) -> Option<VlcMediaTreeListenerId> {
        self.listener.as_ref().and_then(ListenerPtr::id)
    }

    /// Unregisters the listener from the media tree immediately.
    pub fn detach(&mut self) {
        drop(self.listener.take());
    }
}

impl fmt::Debug for MediaTreeListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaTreeListener")
            .field("listener", &self.listener)
            .field("tree", &self.tree)
            .finish()
    }
}

impl Drop for MediaTreeListener {
    fn drop(&mut self) {
        // Remove the listener before `cb` and `tree` are dropped.
        drop(self.listener.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Event {
        Cleared(u64),
        Added { parent_id: u64, child_ids: Vec<u64> },
        Removed { node_id: u64, child_ids: Vec<u64> },
        PreparseEnded { node_id: u64, status: i32 },
    }

    struct RecordingCb {
        events: Mutex<Vec<Event>>,
        drop_log: Option<Arc<Mutex<Vec<&'static str>>>>,
    }

    impl RecordingCb {
        fn new(drop_log: Option<Arc<Mutex<Vec<&'static str>>>>) -> Self {
            Self {
                events: Mutex::new(Vec::new()),
                drop_log,
            }
        }

        fn take_events(&self) -> Vec<Event> {
            std::mem::take(&mut *self.events.lock().unwrap_or_else(|e| e.into_inner()))
        }
    }

    impl Drop for RecordingCb {
        fn drop(&mut self) {
            if let Some(log) = &self.drop_log {
                log.lock().unwrap_or_else(|e| e.into_inner()).push("cb_dropped");
            }
        }
    }

    impl MediaTreeListenerCb for RecordingCb {
        fn on_item_cleared(&self, _tree: &MediaTreePtr, node: &InputItemNode) {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Event::Cleared(node.id));
        }

        fn on_item_added(
            &self,
            _tree: &MediaTreePtr,
            parent: &InputItemNode,
            children: &[Arc<InputItemNode>],
        ) {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Event::Added {
                    parent_id: parent.id,
                    child_ids: children.iter().map(|c| c.id).collect(),
                });
        }

        fn on_item_removed(
            &self,
            _tree: &MediaTreePtr,
            node: &InputItemNode,
            children: &[Arc<InputItemNode>],
        ) {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Event::Removed {
                    node_id: node.id,
                    child_ids: children.iter().map(|c| c.id).collect(),
                });
        }

        fn on_item_preparse_ended(
            &self,
            _tree: &MediaTreePtr,
            node: &InputItemNode,
            status: i32,
        ) {
            self.events
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(Event::PreparseEnded {
                    node_id: node.id,
                    status,
                });
        }
    }

    #[test]
    fn listener_registration_and_drop_unregisters_before_cb() {
        let drop_log = Arc::new(Mutex::new(Vec::new()));
        let tree = MediaTree::new();
        let cb = Arc::new(RecordingCb::new(Some(Arc::clone(&drop_log))));
        let cb_trait: Arc<dyn MediaTreeListenerCb> = Arc::clone(&cb) as Arc<dyn MediaTreeListenerCb>;

        let listener = MediaTreeListener::new(Arc::clone(&tree), cb_trait);
        assert!(listener.is_listening());
        assert!(listener.listener_id().is_some());
        assert_eq!(tree.listener_count(), 1);

        drop(cb);
        drop(listener);

        assert_eq!(tree.listener_count(), 0);
        let log = drop_log.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(*log, vec!["cb_dropped"]);
    }

    #[test]
    fn callbacks_receive_all_media_tree_events() {
        let tree = MediaTree::new();
        let cb = Arc::new(RecordingCb::new(None));
        let cb_trait: Arc<dyn MediaTreeListenerCb> = Arc::clone(&cb) as Arc<dyn MediaTreeListenerCb>;

        let mut listener = MediaTreeListener::new(Arc::clone(&tree), cb_trait);
        let root = InputItemNode::new(10, "Root", "smb://server");
        let child_a = Arc::new(InputItemNode::new(11, "ShareA", "smb://server/a"));
        let child_b = Arc::new(InputItemNode::new(12, "ShareB", "smb://server/b"));

        tree.notify_item_added(&root, &[Arc::clone(&child_a), Arc::clone(&child_b)]);
        tree.notify_item_preparse_ended(&child_a, 0);
        tree.notify_item_removed(&root, &[Arc::clone(&child_b)]);
        tree.notify_item_cleared(&root);

        assert_eq!(
            cb.take_events(),
            vec![
                Event::Added {
                    parent_id: 10,
                    child_ids: vec![11, 12],
                },
                Event::PreparseEnded {
                    node_id: 11,
                    status: 0,
                },
                Event::Removed {
                    node_id: 10,
                    child_ids: vec![12],
                },
                Event::Cleared(10),
            ]
        );

        listener.detach();
        assert!(!listener.is_listening());
        assert_eq!(tree.listener_count(), 0);

        tree.notify_item_cleared(&root);
        assert!(cb.take_events().is_empty());
    }

    #[test]
    fn notify_current_state_delivers_existing_children_only_when_enabled() {
        let mut root = InputItemNode::new(1, "Network", "");
        root.children.push(Arc::new(InputItemNode::new(2, "NAS", "nfs://nas")));
        let tree = MediaTree::with_root(root);

        let cb_notify = Arc::new(RecordingCb::new(None));
        let _l1 = MediaTreeListener::new(
            Arc::clone(&tree),
            Arc::clone(&cb_notify) as Arc<dyn MediaTreeListenerCb>,
        );
        assert_eq!(
            cb_notify.take_events(),
            vec![Event::Added {
                parent_id: 1,
                child_ids: vec![2],
            }]
        );

        let cb_silent = Arc::new(RecordingCb::new(None));
        let _l2 = MediaTreeListener::with_notify(
            Arc::clone(&tree),
            Arc::clone(&cb_silent) as Arc<dyn MediaTreeListenerCb>,
            false,
        );
        assert!(cb_silent.take_events().is_empty());
    }

    #[test]
    fn listener_ptr_reset_invokes_previous_deleter_once() {
        let deleted = Arc::new(Mutex::new(Vec::new()));
        let d1 = Arc::clone(&deleted);
        let d2 = Arc::clone(&deleted);

        let mut ptr = ListenerPtr::new(42, move |id| {
            d1.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        });
        assert_eq!(ptr.id(), Some(42));

        let next = ListenerPtr::new(99, move |id| {
            d2.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        });
        ptr.reset(Some(next));
        assert_eq!(ptr.id(), Some(99));
        assert_eq!(*deleted.lock().unwrap_or_else(|e| e.into_inner()), vec![42]);

        drop(ptr);
        assert_eq!(
            *deleted.lock().unwrap_or_else(|e| e.into_inner()),
            vec![42, 99]
        );
    }
}
