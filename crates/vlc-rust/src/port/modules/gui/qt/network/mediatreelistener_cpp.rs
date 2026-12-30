//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/network/mediatreelistener.cpp`
//! (and its paired header contract `modules/gui/qt/network/mediatreelistener.hpp`).
//!
//! Upstream license provenance: GPL-2.0-or-later (`mediatreelistener.hpp`) /
//! LGPL-2.1-or-later (`vlc_media_source.h`).
//!
//! `MediaTreeListener` bridges VLC media tree notifications (`onItemCleared`,
//! `onItemAdded`, `onItemRemoved`, `onItemPreparseEnded`) to a callback sink
//! and automatically unregisters its listener handle on drop before the
//! callback object is destroyed.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Shared reference-counted handle to a [`MediaTree`] (`MediaTreePtr` /
/// `vlc_shared_data_ptr<vlc_media_tree_t, Hold, Release>`).
pub type MediaTreePtr = Arc<MediaTree>;

/// Opaque listener registration identifier (`vlc_media_tree_listener_id *`).
pub type MediaTreeListenerId = u64;

/// Minimal media item representation corresponding to `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item with a display name and URI.
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Tree node corresponding to `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub id: u64,
    pub item: Option<InputItem>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates the synthetic root node (`id = 0`, `item = None`).
    pub fn root() -> Self {
        Self {
            id: 0,
            item: None,
            children: Vec::new(),
        }
    }

    /// Recursively finds a node by its unique tree-assigned identifier.
    pub fn find_node(&self, node_id: u64) -> Option<&InputItemNode> {
        if self.id == node_id {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_node(node_id) {
                return Some(found);
            }
        }
        None
    }

    fn find_node_mut(&mut self, node_id: u64) -> Option<&mut InputItemNode> {
        if self.id == node_id {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_node_mut(node_id) {
                return Some(found);
            }
        }
        None
    }

    fn remove_child_recursive(&mut self, target_id: u64) -> Option<(InputItemNode, InputItemNode)> {
        if let Some(pos) = self.children.iter().position(|c| c.id == target_id) {
            let removed = self.children.remove(pos);
            return Some((self.clone(), removed));
        }
        for child in &mut self.children {
            if let Some(res) = child.remove_child_recursive(target_id) {
                return Some(res);
            }
        }
        None
    }

    /// Returns the number of direct children attached to this node.
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

/// Callback interface mirroring `MediaTreeListener::MediaTreeListenerCb`.
pub trait MediaTreeListenerCb: Send + Sync {
    /// Called when the whole content of a subtree has been reset or cleared.
    fn on_item_cleared(&self, tree: &MediaTreePtr, node: &InputItemNode);

    /// Called when children have been added to `parent`.
    fn on_item_added(
        &self,
        tree: &MediaTreePtr,
        parent: &InputItemNode,
        children: &[InputItemNode],
    );

    /// Called when children have been removed from `node`.
    fn on_item_removed(
        &self,
        tree: &MediaTreePtr,
        node: &InputItemNode,
        children: &[InputItemNode],
    );

    /// Called when preparsing of `node` finishes with `status` (`0` = success).
    fn on_item_preparse_ended(&self, tree: &MediaTreePtr, node: &InputItemNode, status: i32);
}

/// Dispatch table mirroring `struct vlc_media_tree_callbacks`.
#[derive(Copy, Clone)]
pub struct MediaTreeCallbacks {
    pub on_children_reset: fn(&dyn MediaTreeListenerCb, &MediaTreePtr, &InputItemNode),
    pub on_children_added:
        fn(&dyn MediaTreeListenerCb, &MediaTreePtr, &InputItemNode, &[InputItemNode]),
    pub on_children_removed:
        fn(&dyn MediaTreeListenerCb, &MediaTreePtr, &InputItemNode, &[InputItemNode]),
    pub on_preparse_end: fn(&dyn MediaTreeListenerCb, &MediaTreePtr, &InputItemNode, i32),
}

fn on_item_cleared(cb: &dyn MediaTreeListenerCb, tree: &MediaTreePtr, node: &InputItemNode) {
    cb.on_item_cleared(tree, node);
}

fn on_item_added(
    cb: &dyn MediaTreeListenerCb,
    tree: &MediaTreePtr,
    parent: &InputItemNode,
    children: &[InputItemNode],
) {
    cb.on_item_added(tree, parent, children);
}

fn on_item_removed(
    cb: &dyn MediaTreeListenerCb,
    tree: &MediaTreePtr,
    node: &InputItemNode,
    children: &[InputItemNode],
) {
    cb.on_item_removed(tree, node, children);
}

fn on_item_preparse_ended(
    cb: &dyn MediaTreeListenerCb,
    tree: &MediaTreePtr,
    node: &InputItemNode,
    status: i32,
) {
    cb.on_item_preparse_ended(tree, node, status);
}

/// Static callback vtable mirroring `cbs` in `mediatreelistener.cpp`.
pub const MEDIA_TREE_CALLBACKS: MediaTreeCallbacks = MediaTreeCallbacks {
    on_children_reset: on_item_cleared,
    on_children_added: on_item_added,
    on_children_removed: on_item_removed,
    on_preparse_end: on_item_preparse_ended,
};

#[derive(Clone)]
struct ListenerEntry {
    id: MediaTreeListenerId,
    cbs: MediaTreeCallbacks,
    cb: Arc<dyn MediaTreeListenerCb>,
}

struct MediaTreeState {
    root: InputItemNode,
    next_node_id: u64,
    next_listener_id: u64,
    listeners: Vec<ListenerEntry>,
    accepting_listeners: bool,
}

/// Thread-safe media tree backing [`MediaTreeListener`] (`vlc_media_tree_t`).
pub struct MediaTree {
    state: Mutex<MediaTreeState>,
}

impl MediaTree {
    /// Creates an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> MediaTreePtr {
        Arc::new(Self {
            state: Mutex::new(MediaTreeState {
                root: InputItemNode::root(),
                next_node_id: 1,
                next_listener_id: 1,
                listeners: Vec::new(),
                accepting_listeners: true,
            }),
        })
    }

    fn lock_state(&self) -> VlcResult<std::sync::MutexGuard<'_, MediaTreeState>> {
        self.state
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))
    }

    /// Returns a snapshot of the root node and its descendants.
    pub fn root(&self) -> VlcResult<InputItemNode> {
        let guard = self.lock_state()?;
        Ok(guard.root.clone())
    }

    /// Returns the number of active listeners registered on this tree.
    pub fn listener_count(&self) -> VlcResult<usize> {
        let guard = self.lock_state()?;
        Ok(guard.listeners.len())
    }

    /// Rejects future listener registrations (simulating `AddListener` failure).
    pub fn close(&self) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.accepting_listeners = false;
        Ok(())
    }

    /// Registers a listener (`vlc_media_tree_AddListener`).
    ///
    /// When `notify_current_state` is `true`, immediately invokes
    /// `on_children_reset` with a snapshot of the root node.
    pub fn add_listener(
        self: &Arc<Self>,
        cbs: MediaTreeCallbacks,
        cb: Arc<dyn MediaTreeListenerCb>,
        notify_current_state: bool,
    ) -> Option<MediaTreeListenerId> {
        let (entry, root_snapshot) = {
            let mut guard = self.state.lock().ok()?;
            if !guard.accepting_listeners {
                return None;
            }
            let id = guard.next_listener_id;
            guard.next_listener_id = guard.next_listener_id.saturating_add(1);
            let entry = ListenerEntry { id, cbs, cb };
            guard.listeners.push(entry.clone());
            let snapshot = if notify_current_state {
                Some(guard.root.clone())
            } else {
                None
            };
            (entry, snapshot)
        };

        if let Some(root) = root_snapshot {
            (entry.cbs.on_children_reset)(entry.cb.as_ref(), self, &root);
        }

        Some(entry.id)
    }

    /// Removes a listener (`vlc_media_tree_RemoveListener`).
    pub fn remove_listener(&self, id: MediaTreeListenerId) -> bool {
        let Ok(mut guard) = self.state.lock() else {
            return false;
        };
        if let Some(pos) = guard.listeners.iter().position(|e| e.id == id) {
            guard.listeners.remove(pos);
            true
        } else {
            false
        }
    }

    /// Adds `item` as a child of `parent_id` (or root if `None`) and notifies listeners.
    pub fn add_item(
        self: &Arc<Self>,
        parent_id: Option<u64>,
        item: InputItem,
    ) -> VlcResult<InputItemNode> {
        let target_parent = parent_id.unwrap_or(0);
        let (parent_snap, child_node, listeners) = {
            let mut guard = self.lock_state()?;
            let new_id = guard.next_node_id;
            let child = InputItemNode {
                id: new_id,
                item: Some(item),
                children: Vec::new(),
            };
            let parent = guard
                .root
                .find_node_mut(target_parent)
                .ok_or_else(|| VlcError::NotFound(format!("parent node {target_parent}")))?;
            parent.children.push(child.clone());
            let parent_snap = parent.clone();
            guard.next_node_id = new_id.saturating_add(1);
            (parent_snap, child, guard.listeners.clone())
        };

        let added = std::slice::from_ref(&child_node);
        for entry in &listeners {
            (entry.cbs.on_children_added)(entry.cb.as_ref(), self, &parent_snap, added);
        }

        Ok(child_node)
    }

    /// Removes the node with `node_id` (excluding root `0`) and notifies listeners.
    pub fn remove_item(self: &Arc<Self>, node_id: u64) -> VlcResult<bool> {
        if node_id == 0 {
            return Err(VlcError::InvalidArg("cannot remove root node".to_string()));
        }
        let (removed_info, listeners) = {
            let mut guard = self.lock_state()?;
            let info = guard.root.remove_child_recursive(node_id);
            (info, guard.listeners.clone())
        };

        let Some((parent_snap, removed)) = removed_info else {
            return Ok(false);
        };

        let removed_slice = std::slice::from_ref(&removed);
        for entry in &listeners {
            (entry.cbs.on_children_removed)(entry.cb.as_ref(), self, &parent_snap, removed_slice);
        }

        Ok(true)
    }

    /// Clears all children of `node_id` (or root if `None`) and notifies listeners.
    pub fn clear_node(self: &Arc<Self>, node_id: Option<u64>) -> VlcResult<()> {
        let target_id = node_id.unwrap_or(0);
        let (node_snap, listeners) = {
            let mut guard = self.lock_state()?;
            let node = guard
                .root
                .find_node_mut(target_id)
                .ok_or_else(|| VlcError::NotFound(format!("node {target_id}")))?;
            node.children.clear();
            (node.clone(), guard.listeners.clone())
        };

        for entry in &listeners {
            (entry.cbs.on_children_reset)(entry.cb.as_ref(), self, &node_snap);
        }

        Ok(())
    }

    /// Dispatches a preparsing completion notification for `node_id`.
    pub fn notify_preparse_ended(self: &Arc<Self>, node_id: u64, status: i32) -> VlcResult<()> {
        let (node_snap, listeners) = {
            let guard = self.lock_state()?;
            let node = guard
                .root
                .find_node(node_id)
                .ok_or_else(|| VlcError::NotFound(format!("node {node_id}")))?
                .clone();
            (node, guard.listeners.clone())
        };

        for entry in &listeners {
            (entry.cbs.on_preparse_end)(entry.cb.as_ref(), self, &node_snap, status);
        }

        Ok(())
    }
}

/// Pure-Rust port of `MediaTreeListener`.
///
/// Registers `MEDIA_TREE_CALLBACKS` with `notify_current_state = true` on
/// construction and unregisters the listener on [`Drop`] before `cb` is dropped.
pub struct MediaTreeListener {
    // Kept first to mirror C++ teardown ordering: unregister before dropping `cb` or `tree`.
    listener: Option<MediaTreeListenerId>,
    tree: MediaTreePtr,
    cb: Arc<dyn MediaTreeListenerCb>,
}

impl MediaTreeListener {
    /// Constructs a `MediaTreeListener` from an owned boxed callback sink,
    /// mirroring `MediaTreeListener(MediaTreePtr, std::unique_ptr<MediaTreeListenerCb>&&)`.
    pub fn new(tree: MediaTreePtr, cb: Box<dyn MediaTreeListenerCb>) -> Self {
        let cb: Arc<dyn MediaTreeListenerCb> = Arc::from(cb);
        Self::from_arc(tree, cb)
    }

    /// Constructs a `MediaTreeListener` from a shared callback sink.
    pub fn from_arc(tree: MediaTreePtr, cb: Arc<dyn MediaTreeListenerCb>) -> Self {
        let listener = tree.add_listener(MEDIA_TREE_CALLBACKS, Arc::clone(&cb), true);
        Self { listener, tree, cb }
    }

    /// Returns `true` if the listener is currently attached to the media tree.
    pub fn is_registered(&self) -> bool {
        self.listener.is_some()
    }

    /// Returns the registered listener identifier, if attached.
    pub fn listener_id(&self) -> Option<MediaTreeListenerId> {
        self.listener
    }

    /// Returns a reference to the observed media tree.
    pub fn tree(&self) -> &MediaTreePtr {
        &self.tree
    }

    /// Returns a reference to the callback sink.
    pub fn callback(&self) -> &Arc<dyn MediaTreeListenerCb> {
        &self.cb
    }

    /// Detaches the listener from the media tree early.
    pub fn detach(&mut self) -> bool {
        if let Some(id) = self.listener.take() {
            self.tree.remove_listener(id)
        } else {
            false
        }
    }
}

impl Drop for MediaTreeListener {
    fn drop(&mut self) {
        let _ = self.detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum RecordedEvent {
        Cleared {
            node_id: u64,
            child_count: usize,
        },
        Added {
            parent_id: u64,
            child_ids: Vec<u64>,
        },
        Removed {
            node_id: u64,
            child_ids: Vec<u64>,
        },
        PreparseEnded {
            node_id: u64,
            status: i32,
        },
    }

    #[derive(Default)]
    struct RecordingCb {
        events: Mutex<Vec<RecordedEvent>>,
    }

    impl RecordingCb {
        fn snapshot(&self) -> Vec<RecordedEvent> {
            self.events.lock().expect("test lock").clone()
        }
    }

    impl MediaTreeListenerCb for RecordingCb {
        fn on_item_cleared(&self, _tree: &MediaTreePtr, node: &InputItemNode) {
            self.events.lock().expect("test lock").push(RecordedEvent::Cleared {
                node_id: node.id,
                child_count: node.child_count(),
            });
        }

        fn on_item_added(
            &self,
            _tree: &MediaTreePtr,
            parent: &InputItemNode,
            children: &[InputItemNode],
        ) {
            self.events.lock().expect("test lock").push(RecordedEvent::Added {
                parent_id: parent.id,
                child_ids: children.iter().map(|c| c.id).collect(),
            });
        }

        fn on_item_removed(
            &self,
            _tree: &MediaTreePtr,
            node: &InputItemNode,
            children: &[InputItemNode],
        ) {
            self.events.lock().expect("test lock").push(RecordedEvent::Removed {
                node_id: node.id,
                child_ids: children.iter().map(|c| c.id).collect(),
            });
        }

        fn on_item_preparse_ended(&self, _tree: &MediaTreePtr, node: &InputItemNode, status: i32) {
            self.events
                .lock()
                .expect("test lock")
                .push(RecordedEvent::PreparseEnded {
                    node_id: node.id,
                    status,
                });
        }
    }

    #[test]
    fn notifies_current_state_on_construction_and_removes_on_drop() {
        let tree = MediaTree::new();
        let existing = tree
            .add_item(None, InputItem::new("LAN", "smb://server"))
            .expect("add initial item");
        assert_eq!(existing.id, 1);

        let cb = Arc::new(RecordingCb::default());
        {
            let listener = MediaTreeListener::from_arc(Arc::clone(&tree), cb.clone());
            assert!(listener.is_registered());
            assert_eq!(tree.listener_count().expect("count"), 1);
            assert_eq!(
                cb.snapshot(),
                vec![RecordedEvent::Cleared {
                    node_id: 0,
                    child_count: 1,
                }]
            );
        }

        assert_eq!(tree.listener_count().expect("count after drop"), 0);
        tree.add_item(None, InputItem::new("UPnP", "upnp://dev"))
            .expect("add after drop");
        assert_eq!(cb.snapshot().len(), 1);
    }

    #[test]
    fn forwards_add_preparse_remove_and_clear_callbacks() {
        let tree = MediaTree::new();
        let cb = Arc::new(RecordingCb::default());
        let listener = MediaTreeListener::from_arc(Arc::clone(&tree), cb.clone());
        assert!(listener.is_registered());

        let folder = tree
            .add_item(None, InputItem::new("Share", "smb://nas/media"))
            .expect("add folder");
        tree.notify_preparse_ended(folder.id, 0)
            .expect("notify preparse");
        let track = tree
            .add_item(Some(folder.id), InputItem::new("Track", "smb://nas/media/a.flac"))
            .expect("add child track");
        assert!(tree.remove_item(track.id).expect("remove child"));
        tree.clear_node(None).expect("clear root");

        assert_eq!(
            cb.snapshot(),
            vec![
                RecordedEvent::Cleared {
                    node_id: 0,
                    child_count: 0,
                },
                RecordedEvent::Added {
                    parent_id: 0,
                    child_ids: vec![folder.id],
                },
                RecordedEvent::PreparseEnded {
                    node_id: folder.id,
                    status: 0,
                },
                RecordedEvent::Added {
                    parent_id: folder.id,
                    child_ids: vec![track.id],
                },
                RecordedEvent::Removed {
                    node_id: folder.id,
                    child_ids: vec![track.id],
                },
                RecordedEvent::Cleared {
                    node_id: 0,
                    child_count: 0,
                },
            ]
        );
    }

    #[test]
    fn handles_rejected_registration_without_panicking() {
        let tree = MediaTree::new();
        tree.close().expect("close tree");

        let listener = MediaTreeListener::new(Arc::clone(&tree), Box::new(RecordingCb::default()));
        assert!(!listener.is_registered());
        assert!(listener.listener_id().is_none());
        assert_eq!(tree.listener_count().expect("count"), 0);
    }

    #[test]
    fn detach_is_idempotent() {
        let tree = MediaTree::new();
        let mut listener =
            MediaTreeListener::new(Arc::clone(&tree), Box::new(RecordingCb::default()));
        assert!(listener.is_registered());
        assert!(listener.detach());
        assert!(!listener.is_registered());
        assert!(!listener.detach());
        assert_eq!(tree.listener_count().expect("count"), 0);
    }
}
