//! Pure-Rust port of `videolan/vlc` `src/media_source/media_tree.c`.
//!
//! Upstream source: `src/media_source/media_tree.c` (~359 LOC), paired with
//! public declarations in `include/vlc_media_source.h`.
//!
//! Copyright (C) 2018 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), matching upstream `videolan/vlc` provenance.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Preparser flag: parse input item (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Preparser flag: fetch local metadata (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Preparser flag: fetch network metadata (`VLC_PREPARSER_TYPE_FETCHMETA_NET`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Preparser flag: generate thumbnail (`VLC_PREPARSER_TYPE_THUMBNAIL`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Preparser flag: generate thumbnail to files (`VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Preparser flag: fetch all metadata (`VLC_PREPARSER_TYPE_FETCHMETA_ALL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Preparser option: allow interaction (`VLC_PREPARSER_OPTION_INTERACT`).
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Preparser option: expand subitems (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// Placeholder duration for items with no known duration (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;
/// Placeholder duration for live/continuous items (`INPUT_DURATION_INDEFINITE`).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Status code representing `VLC_SUCCESS` in C preparser callbacks.
pub const VLC_STATUS_SUCCESS: i32 = 0;
/// Status code representing `VLC_ETIMEOUT` in C preparser callbacks.
pub const VLC_STATUS_ETIMEOUT: i32 = -110;
/// Status code representing `-EINTR` (cancelled) in C preparser callbacks.
pub const VLC_STATUS_EINTR: i32 = -4;

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown = 0,
    File = 1,
    Directory = 2,
    Disc = 3,
    Card = 4,
    Stream = 5,
    Playlist = 6,
    Node = 7,
}

/// Input item network locality (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Unknown = 0,
    Net = 1,
    Local = 2,
}

/// Minimal pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net_type: InputItemNetType,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new ref-counted input item (`input_item_New`).
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Arc<Self> {
        Self::new_ext(
            uri,
            name,
            INPUT_DURATION_UNSET,
            InputItemType::Unknown,
            InputItemNetType::Unknown,
        )
    }

    /// Creates a new ref-counted input item with explicit type and duration (`input_item_NewExt`).
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Arc<Self> {
        Arc::new(Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            net_type,
            meta: VlcMeta::new(),
        })
    }
}

/// Stable identifier of a node within a [`VlcMediaTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct NodeId(pub u64);

impl NodeId {
    /// Identifier of the implicit root node (`tree->root`).
    pub const ROOT: Self = Self(0);
}

/// Lightweight node summary passed to O(1) tree notifications.
#[derive(Debug, Clone)]
pub struct InputItemNodeInfo {
    pub id: NodeId,
    pub item: Option<Arc<InputItem>>,
    pub child_count: usize,
}

/// Tree node snapshot/builder (`input_item_node_t`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub id: NodeId,
    pub item: Option<Arc<InputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a new node holding `item` (`input_item_node_Create`).
    pub fn new(item: Option<Arc<InputItem>>) -> Self {
        Self {
            id: NodeId::ROOT,
            item,
            children: Vec::new(),
        }
    }

    /// Appends an already-created child node (`input_item_node_AppendNode`).
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    /// Creates and appends a child node for `item` (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: Arc<InputItem>) -> &mut InputItemNode {
        self.children.push(Self::new(Some(item)));
        let idx = self.children.len() - 1;
        &mut self.children[idx]
    }

    /// Removes the direct child matching `child_id` (`input_item_node_RemoveNode`).
    pub fn remove_node(&mut self, child_id: NodeId) -> Option<InputItemNode> {
        let pos = self.children.iter().position(|c| c.id == child_id)?;
        Some(self.children.remove(pos))
    }

    /// Returns a lightweight header describing this node.
    pub fn info(&self) -> InputItemNodeInfo {
        InputItemNodeInfo {
            id: self.id,
            item: self.item.clone(),
            child_count: self.children.len(),
        }
    }
}

/// Result returned by [`VlcMediaTree::find`] / [`vlc_media_tree_Find`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MediaTreeFindResult {
    pub node: NodeId,
    pub parent: NodeId,
}

/// Preparsing termination status passed to `on_preparse_end`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PreparseStatus {
    Success,
    Timeout,
    Interrupted,
    Error(VlcError),
}

impl PreparseStatus {
    /// Converts a VLC C status integer into [`PreparseStatus`].
    pub fn from_code(code: i32) -> Self {
        match code {
            VLC_STATUS_SUCCESS => Self::Success,
            VLC_STATUS_ETIMEOUT => Self::Timeout,
            VLC_STATUS_EINTR => Self::Interrupted,
            other => Self::Error(VlcError::Generic(format!("preparse failed with code {other}"))),
        }
    }

    /// Converts [`PreparseStatus`] into a VLC C status integer.
    pub fn to_code(&self) -> i32 {
        match self {
            Self::Success => VLC_STATUS_SUCCESS,
            Self::Timeout => VLC_STATUS_ETIMEOUT,
            Self::Interrupted => VLC_STATUS_EINTR,
            Self::Error(_) => -1,
        }
    }

    /// Converts [`PreparseStatus`] into a [`VlcResult`].
    pub fn into_result(self) -> VlcResult<()> {
        match self {
            Self::Success => Ok(()),
            Self::Timeout => Err(VlcError::Timeout),
            Self::Interrupted => Err(VlcError::Generic("preparse cancelled".to_string())),
            Self::Error(err) => Err(err),
        }
    }
}

/// Opaque listener handle returned by [`vlc_media_tree_AddListener`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMediaTreeListenerId(pub u64);

/// Callbacks to receive media tree events (`struct vlc_media_tree_callbacks`).
pub trait VlcMediaTreeCallbacks: Send + Sync {
    /// Called when the whole content of a subtree has changed (`on_children_reset`).
    fn on_children_reset(&self, _tree: &VlcMediaTree, _node: &InputItemNode) {}

    /// Called when children have been added to a node (`on_children_added`).
    fn on_children_added(
        &self,
        _tree: &VlcMediaTree,
        _node: &InputItemNodeInfo,
        _children: &[InputItemNode],
    ) {
    }

    /// Called when children have been removed from a node (`on_children_removed`).
    fn on_children_removed(
        &self,
        _tree: &VlcMediaTree,
        _node: &InputItemNodeInfo,
        _children: &[InputItemNode],
    ) {
    }

    /// Called when the preparsing of a node is complete (`on_preparse_end`).
    fn on_preparse_end(
        &self,
        _tree: &VlcMediaTree,
        _node: &InputItemNodeInfo,
        _status: &PreparseStatus,
    ) {
    }
}

#[derive(Debug)]
struct NodeRecord {
    id: NodeId,
    item: Option<Arc<InputItem>>,
    children: Vec<NodeId>,
}

struct ListenerEntry {
    id: VlcMediaTreeListenerId,
    cbs: Arc<dyn VlcMediaTreeCallbacks>,
}

#[derive(Debug, Default)]
struct TreeLockState {
    locked: bool,
    owner: Option<ThreadId>,
}

/// Non-recursive mutex matching `vlc_mutex_t` + `vlc_mutex_assert` semantics.
struct NonRecursiveTreeLock {
    state: Mutex<TreeLockState>,
    cvar: Condvar,
}

impl NonRecursiveTreeLock {
    fn new() -> Self {
        Self {
            state: Mutex::new(TreeLockState::default()),
            cvar: Condvar::new(),
        }
    }

    fn lock(&self) {
        let current = thread::current().id();
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.locked && guard.owner == Some(current) {
            panic!("vlc_media_tree_Lock: recursive lock attempt on non-recursive mutex");
        }
        while guard.locked {
            guard = self
                .cvar
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        guard.locked = true;
        guard.owner = Some(current);
    }

    fn unlock(&self) {
        let current = thread::current().id();
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert!(
            guard.locked && guard.owner == Some(current),
            "vlc_media_tree_Unlock: mutex not held by current thread"
        );
        guard.locked = false;
        guard.owner = None;
        self.cvar.notify_one();
    }

    fn assert_locked(&self) {
        let current = thread::current().id();
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert!(
            guard.locked && guard.owner == Some(current),
            "vlc_media_tree_AssertLocked: media tree lock must be held by current thread"
        );
    }
}

/// RAII guard for [`VlcMediaTree::lock_guard`].
pub struct MediaTreeLockGuard<'a> {
    tree: &'a VlcMediaTree,
}

impl Drop for MediaTreeLockGuard<'_> {
    fn drop(&mut self) {
        self.tree.unlock();
    }
}

struct MediaTreeInner {
    nodes: HashMap<NodeId, NodeRecord>,
    next_node_id: u64,
    listeners: Vec<ListenerEntry>,
    next_listener_id: u64,
}

impl MediaTreeInner {
    fn new() -> Self {
        let mut nodes = HashMap::new();
        nodes.insert(
            NodeId::ROOT,
            NodeRecord {
                id: NodeId::ROOT,
                item: None,
                children: Vec::new(),
            },
        );
        Self {
            nodes,
            next_node_id: 1,
            listeners: Vec::new(),
            next_listener_id: 1,
        }
    }

    fn alloc_node_id(&mut self) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id = self.next_node_id.saturating_add(1);
        id
    }

    /// Depth-first search matching `vlc_media_tree_FindNodeByMedia`.
    fn find_node_by_media(
        &self,
        parent: NodeId,
        media: &Arc<InputItem>,
    ) -> Option<MediaTreeFindResult> {
        let parent_rec = self.nodes.get(&parent)?;
        for &child_id in &parent_rec.children {
            let child_rec = self.nodes.get(&child_id)?;
            if let Some(child_item) = &child_rec.item {
                if Arc::ptr_eq(child_item, media) {
                    return Some(MediaTreeFindResult {
                        node: child_id,
                        parent,
                    });
                }
            }
            if let Some(found) = self.find_node_by_media(child_id, media) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively removes all descendants of `node_id` (`vlc_media_tree_ClearChildren`).
    fn clear_children(&mut self, node_id: NodeId) {
        let child_ids = match self.nodes.get_mut(&node_id) {
            Some(rec) => std::mem::take(&mut rec.children),
            None => return,
        };
        for child_id in child_ids {
            self.delete_node_subtree(child_id);
        }
    }

    fn delete_node_subtree(&mut self, node_id: NodeId) {
        if let Some(rec) = self.nodes.remove(&node_id) {
            for child_id in rec.children {
                self.delete_node_subtree(child_id);
            }
        }
    }

    fn destroy_root_node(&mut self) {
        self.clear_children(NodeId::ROOT);
    }

    fn node_info(&self, node_id: NodeId) -> Option<InputItemNodeInfo> {
        self.nodes.get(&node_id).map(|rec| InputItemNodeInfo {
            id: rec.id,
            item: rec.item.clone(),
            child_count: rec.children.len(),
        })
    }

    fn snapshot_node(&self, node_id: NodeId) -> Option<InputItemNode> {
        let rec = self.nodes.get(&node_id)?;
        let mut children = Vec::with_capacity(rec.children.len());
        for &child_id in &rec.children {
            if let Some(child_snap) = self.snapshot_node(child_id) {
                children.push(child_snap);
            }
        }
        Some(InputItemNode {
            id: rec.id,
            item: rec.item.clone(),
            children,
        })
    }

    fn add_child(&mut self, parent_id: NodeId, media: Arc<InputItem>) -> Option<NodeId> {
        if !self.nodes.contains_key(&parent_id) {
            return None;
        }
        let child_id = self.alloc_node_id();
        self.nodes.insert(
            child_id,
            NodeRecord {
                id: child_id,
                item: Some(media),
                children: Vec::new(),
            },
        );
        if let Some(parent_rec) = self.nodes.get_mut(&parent_id) {
            parent_rec.children.push(child_id);
        }
        Some(child_id)
    }

    fn take_subtree(&mut self, node_id: NodeId) -> Option<InputItemNode> {
        let rec = self.nodes.remove(&node_id)?;
        let mut children = Vec::with_capacity(rec.children.len());
        for child_id in rec.children {
            if let Some(child) = self.take_subtree(child_id) {
                children.push(child);
            }
        }
        Some(InputItemNode {
            id: rec.id,
            item: rec.item,
            children,
        })
    }

    fn adopt_children(&mut self, parent_id: NodeId, incoming_children: Vec<InputItemNode>) {
        let mut adopted_ids = Vec::with_capacity(incoming_children.len());
        for child in incoming_children {
            let child_id = self.insert_subtree(child);
            adopted_ids.push(child_id);
        }
        if let Some(parent_rec) = self.nodes.get_mut(&parent_id) {
            parent_rec.children = adopted_ids;
        }
    }

    fn insert_subtree(&mut self, node: InputItemNode) -> NodeId {
        let id = self.alloc_node_id();
        let mut child_ids = Vec::with_capacity(node.children.len());
        for child in node.children {
            child_ids.push(self.insert_subtree(child));
        }
        self.nodes.insert(
            id,
            NodeRecord {
                id,
                item: node.item,
                children: child_ids,
            },
        );
        id
    }

    fn listener_callbacks(&self) -> Vec<Arc<dyn VlcMediaTreeCallbacks>> {
        self.listeners.iter().map(|l| Arc::clone(&l.cbs)).collect()
    }
}

/// Media tree storing items discovered by services discovery and preparsing (`vlc_media_tree_t`).
pub struct VlcMediaTree {
    lock: NonRecursiveTreeLock,
    rc: AtomicUsize,
    inner: Mutex<MediaTreeInner>,
}

impl VlcMediaTree {
    /// Creates an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            lock: NonRecursiveTreeLock::new(),
            rc: AtomicUsize::new(1),
            inner: Mutex::new(MediaTreeInner::new()),
        })
    }

    /// Increases the logical reference count (`vlc_media_tree_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.rc.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    /// Decreases the logical reference count and clears resources when reaching zero (`vlc_media_tree_Release`).
    pub fn release(self: Arc<Self>) {
        if self.rc.fetch_sub(1, Ordering::Release) == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            self.delete_contents();
        }
        drop(self);
    }

    /// Returns the current logical reference count.
    pub fn ref_count(&self) -> usize {
        self.rc.load(Ordering::Relaxed)
    }

    /// Locks the media tree using its non-recursive mutex (`vlc_media_tree_Lock`).
    pub fn lock(&self) {
        self.lock.lock();
    }

    /// Unlocks the media tree (`vlc_media_tree_Unlock`).
    pub fn unlock(&self) {
        self.lock.unlock();
    }

    /// Acquires the media tree lock with an RAII guard that unlocks on drop.
    pub fn lock_guard(&self) -> MediaTreeLockGuard<'_> {
        self.lock();
        MediaTreeLockGuard { tree: self }
    }

    /// Asserts that the current thread holds the media tree lock (`vlc_media_tree_AssertLocked`).
    pub fn assert_locked(&self) {
        self.lock.assert_locked();
    }

    /// Registers a listener; the tree lock must NOT be held (`vlc_media_tree_AddListener`).
    pub fn add_listener(
        &self,
        cbs: Arc<dyn VlcMediaTreeCallbacks>,
        notify_current_state: bool,
    ) -> VlcMediaTreeListenerId {
        self.lock();
        let (id, root_snapshot) = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let id = VlcMediaTreeListenerId(inner.next_listener_id);
            inner.next_listener_id = inner.next_listener_id.saturating_add(1);
            inner.listeners.push(ListenerEntry {
                id,
                cbs: Arc::clone(&cbs),
            });
            let snap = if notify_current_state {
                inner.snapshot_node(NodeId::ROOT)
            } else {
                None
            };
            (id, snap)
        };

        if let Some(root) = root_snapshot {
            cbs.on_children_reset(self, &root);
        }
        self.unlock();
        id
    }

    /// Unregisters a listener; the tree lock must NOT be held (`vlc_media_tree_RemoveListener`).
    pub fn remove_listener(&self, listener_id: VlcMediaTreeListenerId) -> bool {
        self.lock();
        let removed = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(pos) = inner.listeners.iter().position(|l| l.id == listener_id) {
                inner.listeners.remove(pos);
                true
            } else {
                false
            }
        };
        self.unlock();
        removed
    }

    /// Adds `media` as a child of `parent`; the tree lock MUST be held (`vlc_media_tree_Add`).
    pub fn add(&self, parent: NodeId, media: Arc<InputItem>) -> Option<NodeId> {
        self.assert_locked();

        let (child_id, parent_info, child_snap, listeners) = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let child_id = inner.add_child(parent, media)?;
            let parent_info = inner.node_info(parent)?;
            let child_snap = inner.snapshot_node(child_id)?;
            let listeners = inner.listener_callbacks();
            (child_id, parent_info, child_snap, listeners)
        };

        let children = [child_snap];
        for listener in listeners {
            listener.on_children_added(self, &parent_info, &children);
        }
        Some(child_id)
    }

    /// Depth-first search for `media`; the tree lock MUST be held (`vlc_media_tree_Find`).
    pub fn find(&self, media: &Arc<InputItem>) -> Option<MediaTreeFindResult> {
        self.assert_locked();
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.find_node_by_media(NodeId::ROOT, media)
    }

    /// Removes `media` (and any subtree under it); the tree lock MUST be held (`vlc_media_tree_Remove`).
    pub fn remove(&self, media: &Arc<InputItem>) -> bool {
        self.assert_locked();

        let (parent_info, removed_node, listeners) = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Some(found) = inner.find_node_by_media(NodeId::ROOT, media) else {
                return false;
            };

            if let Some(parent_rec) = inner.nodes.get_mut(&found.parent) {
                parent_rec.children.retain(|&id| id != found.node);
            }
            let Some(parent_info) = inner.node_info(found.parent) else {
                return false;
            };
            let Some(removed_node) = inner.take_subtree(found.node) else {
                return false;
            };
            let listeners = inner.listener_callbacks();
            (parent_info, removed_node, listeners)
        };

        let removed_slice = [removed_node];
        for listener in listeners {
            listener.on_children_removed(self, &parent_info, &removed_slice);
        }
        true
    }

    /// Returns a snapshot of `node_id` and its descendants; the tree lock MUST be held.
    pub fn snapshot_node(&self, node_id: NodeId) -> Option<InputItemNode> {
        self.assert_locked();
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.snapshot_node(node_id)
    }

    /// Returns lightweight header info for `node_id`; the tree lock MUST be held.
    pub fn node_info(&self, node_id: NodeId) -> Option<InputItemNodeInfo> {
        self.assert_locked();
        let inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.node_info(node_id)
    }

    fn delete_contents(&self) {
        let mut inner = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.listeners.clear();
        inner.destroy_root_node();
    }
}

impl Drop for VlcMediaTree {
    fn drop(&mut self) {
        self.delete_contents();
    }
}

/// Callback invoked when preparsing finishes (`on_ended`).
pub type PreparserEndedFn = Arc<dyn Fn(&Arc<VlcPreparserReq>, PreparseStatus) + Send + Sync>;
/// Callback invoked when preparsing discovers subitems (`on_subtree_added`).
pub type PreparserSubtreeAddedFn = Arc<dyn Fn(&Arc<VlcPreparserReq>, InputItemNode) + Send + Sync>;

/// Preparser callback table (`struct vlc_preparser_cbs`).
#[derive(Clone)]
pub struct VlcPreparserCallbacks {
    pub on_ended: PreparserEndedFn,
    pub on_subtree_added: Option<PreparserSubtreeAddedFn>,
}

/// Preparser request handle (`vlc_preparser_req`).
pub struct VlcPreparserReq {
    item: Arc<InputItem>,
    type_option: u32,
    cbs: VlcPreparserCallbacks,
    cancelled: AtomicBool,
    finished: AtomicBool,
}

impl VlcPreparserReq {
    /// Creates a new request (`vlc_preparser_req_NewParse`).
    pub fn new_parse(
        item: Arc<InputItem>,
        type_option: u32,
        cbs: VlcPreparserCallbacks,
    ) -> Arc<Self> {
        Arc::new(Self {
            item,
            type_option,
            cbs,
            cancelled: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        })
    }

    /// Returns the input item associated with the request (`vlc_preparser_req_GetItem`).
    pub fn item(&self) -> &Arc<InputItem> {
        &self.item
    }

    /// Returns the option bitmask configured on this request.
    pub fn type_option(&self) -> u32 {
        self.type_option
    }

    /// Returns whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    /// Marks the request as cancelled.
    pub fn mark_cancelled(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Dispatches a discovered subtree to `on_subtree_added`.
    pub fn emit_subtree_added(self: &Arc<Self>, subtree: InputItemNode) {
        if self.is_cancelled() || self.finished.load(Ordering::Acquire) {
            return;
        }
        if let Some(cb) = &self.cbs.on_subtree_added {
            cb(self, subtree);
        }
    }

    /// Completes the request once and invokes `on_ended`.
    pub fn emit_ended(self: &Arc<Self>, status: PreparseStatus) {
        if !self.finished.swap(true, Ordering::AcqRel) {
            (self.cbs.on_ended)(self, status);
        }
    }
}

/// Backend interface for `vlc_preparser_t`.
pub trait VlcPreparserBackend: Send + Sync {
    /// Creates a new parse request (`vlc_preparser_req_NewParse`).
    fn new_parse(
        &self,
        item: Arc<InputItem>,
        type_option: u32,
        cbs: VlcPreparserCallbacks,
    ) -> Option<Arc<VlcPreparserReq>> {
        Some(VlcPreparserReq::new_parse(item, type_option, cbs))
    }

    /// Submits a previously created parse request (`vlc_preparser_Submit`).
    fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()>;

    /// Cancels a pending or active request (`vlc_preparser_Cancel`).
    fn cancel(&self, req: &Arc<VlcPreparserReq>) -> usize {
        req.mark_cancelled();
        1
    }
}

/// Preparser facade (`vlc_preparser_t`).
pub struct VlcPreparser {
    backend: Arc<dyn VlcPreparserBackend>,
}

impl VlcPreparser {
    /// Wraps a preparser backend.
    pub fn new(backend: Arc<dyn VlcPreparserBackend>) -> Self {
        Self { backend }
    }

    /// Allocates a parse request (`vlc_preparser_req_NewParse`).
    pub fn new_parse(
        &self,
        item: Arc<InputItem>,
        type_option: u32,
        cbs: VlcPreparserCallbacks,
    ) -> Option<Arc<VlcPreparserReq>> {
        self.backend.new_parse(item, type_option, cbs)
    }

    /// Submits a parse request (`vlc_preparser_Submit`).
    pub fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
        self.backend.submit(req)
    }

    /// Cancels a parse request (`vlc_preparser_Cancel`).
    pub fn cancel(&self, req: &Arc<VlcPreparserReq>) -> usize {
        self.backend.cancel(req)
    }
}

/// Subtree update handler (`media_subtree_changed`).
fn media_subtree_changed(tree: &VlcMediaTree, req: &Arc<VlcPreparserReq>, node: InputItemNode) {
    let media = req.item();

    tree.lock();
    let (subtree_snap, listeners) = {
        let mut inner = tree
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(found) = inner.find_node_by_media(NodeId::ROOT, media) else {
            drop(inner);
            tree.unlock();
            return;
        };

        inner.clear_children(found.node);
        // Transfer ownership of the discovered children onto `subtree_root`.
        inner.adopt_children(found.node, node.children);
        let Some(snap) = inner.snapshot_node(found.node) else {
            drop(inner);
            tree.unlock();
            return;
        };
        let listeners = inner.listener_callbacks();
        (snap, listeners)
    };

    for listener in listeners {
        listener.on_children_reset(tree, &subtree_snap);
    }
    tree.unlock();
}

/// Preparse completion handler (`media_subtree_preparse_ended`).
fn media_subtree_preparse_ended(
    tree: &VlcMediaTree,
    req: &Arc<VlcPreparserReq>,
    status: PreparseStatus,
) {
    let media = req.item();

    tree.lock();
    let (subtree_info, listeners) = {
        let inner = tree
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let Some(found) = inner.find_node_by_media(NodeId::ROOT, media) else {
            drop(inner);
            tree.unlock();
            return;
        };
        let Some(info) = inner.node_info(found.node) else {
            drop(inner);
            tree.unlock();
            return;
        };
        let listeners = inner.listener_callbacks();
        (info, listeners)
    };

    for listener in listeners {
        listener.on_preparse_end(tree, &subtree_info, &status);
    }
    tree.unlock();
}

/// Creates an empty media tree (`vlc_media_tree_New`).
pub fn vlc_media_tree_New() -> Arc<VlcMediaTree> {
    VlcMediaTree::new()
}

/// Increases the media tree reference count (`vlc_media_tree_Hold`).
pub fn vlc_media_tree_Hold(tree: &Arc<VlcMediaTree>) -> Arc<VlcMediaTree> {
    tree.hold()
}

/// Decreases the media tree reference count (`vlc_media_tree_Release`).
pub fn vlc_media_tree_Release(tree: Arc<VlcMediaTree>) {
    tree.release();
}

/// Locks the media tree (`vlc_media_tree_Lock`).
pub fn vlc_media_tree_Lock(tree: &VlcMediaTree) {
    tree.lock();
}

/// Unlocks the media tree (`vlc_media_tree_Unlock`).
pub fn vlc_media_tree_Unlock(tree: &VlcMediaTree) {
    tree.unlock();
}

/// Adds a listener to the media tree; the lock must NOT be held (`vlc_media_tree_AddListener`).
pub fn vlc_media_tree_AddListener(
    tree: &VlcMediaTree,
    cbs: Arc<dyn VlcMediaTreeCallbacks>,
    notify_current_state: bool,
) -> VlcMediaTreeListenerId {
    tree.add_listener(cbs, notify_current_state)
}

/// Removes a listener from the media tree; the lock must NOT be held (`vlc_media_tree_RemoveListener`).
pub fn vlc_media_tree_RemoveListener(
    tree: &VlcMediaTree,
    listener: VlcMediaTreeListenerId,
) -> bool {
    tree.remove_listener(listener)
}

/// Adds an item as a child of `parent`; the lock MUST be held (`vlc_media_tree_Add`).
pub fn vlc_media_tree_Add(
    tree: &VlcMediaTree,
    parent: NodeId,
    media: Arc<InputItem>,
) -> Option<NodeId> {
    tree.add(parent, media)
}

/// Finds the node (and parent) matching `media`; the lock MUST be held (`vlc_media_tree_Find`).
pub fn vlc_media_tree_Find(
    tree: &VlcMediaTree,
    media: &Arc<InputItem>,
) -> Option<MediaTreeFindResult> {
    tree.find(media)
}

/// Removes the node matching `media`; the lock MUST be held (`vlc_media_tree_Remove`).
pub fn vlc_media_tree_Remove(tree: &VlcMediaTree, media: &Arc<InputItem>) -> bool {
    tree.remove(media)
}

/// Preparses `media` and expands subitems into `tree` (`vlc_media_tree_Preparse`).
pub fn vlc_media_tree_Preparse(
    tree: &Arc<VlcMediaTree>,
    parser: &VlcPreparser,
    media: Arc<InputItem>,
) -> Option<Arc<VlcPreparserReq>> {
    let tree_for_end = Arc::clone(tree);
    let tree_for_subtree = Arc::clone(tree);

    let cbs = VlcPreparserCallbacks {
        on_ended: Arc::new(move |req, status| {
            media_subtree_preparse_ended(&tree_for_end, req, status);
        }),
        on_subtree_added: Some(Arc::new(move |req, subtree| {
            media_subtree_changed(&tree_for_subtree, req, subtree);
        })),
    };

    let req = parser.new_parse(
        media,
        VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_OPTION_INTERACT | VLC_PREPARSER_OPTION_SUBITEMS,
        cbs,
    )?;

    if parser.submit(&req).is_err() {
        drop(req);
        return None;
    }

    Some(req)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordedEvents {
        resets: Vec<(NodeId, usize)>,
        added: Vec<(NodeId, Vec<String>)>,
        removed: Vec<(NodeId, Vec<String>)>,
        preparse_ends: Vec<(NodeId, PreparseStatus)>,
    }

    struct RecordingCallbacks {
        events: Mutex<RecordedEvents>,
    }

    impl RecordingCallbacks {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(RecordedEvents::default()),
            })
        }
    }

    impl VlcMediaTreeCallbacks for RecordingCallbacks {
        fn on_children_reset(&self, _tree: &VlcMediaTree, node: &InputItemNode) {
            self.events
                .lock()
                .unwrap()
                .resets
                .push((node.id, node.children.len()));
        }

        fn on_children_added(
            &self,
            _tree: &VlcMediaTree,
            node: &InputItemNodeInfo,
            children: &[InputItemNode],
        ) {
            let names = children
                .iter()
                .filter_map(|c| c.item.as_ref().map(|i| i.name.clone()))
                .collect();
            self.events.lock().unwrap().added.push((node.id, names));
        }

        fn on_children_removed(
            &self,
            _tree: &VlcMediaTree,
            node: &InputItemNodeInfo,
            children: &[InputItemNode],
        ) {
            let names = children
                .iter()
                .filter_map(|c| c.item.as_ref().map(|i| i.name.clone()))
                .collect();
            self.events.lock().unwrap().removed.push((node.id, names));
        }

        fn on_preparse_end(
            &self,
            _tree: &VlcMediaTree,
            node: &InputItemNodeInfo,
            status: &PreparseStatus,
        ) {
            self.events
                .lock()
                .unwrap()
                .preparse_ends
                .push((node.id, status.clone()));
        }
    }

    struct StubPreparserBackend {
        should_fail: bool,
        submitted: Mutex<Vec<Arc<VlcPreparserReq>>>,
    }

    impl StubPreparserBackend {
        fn new(should_fail: bool) -> Arc<Self> {
            Arc::new(Self {
                should_fail,
                submitted: Mutex::new(Vec::new()),
            })
        }
    }

    impl VlcPreparserBackend for StubPreparserBackend {
        fn submit(&self, req: &Arc<VlcPreparserReq>) -> VlcResult<()> {
            if self.should_fail {
                return Err(VlcError::Generic("submit rejected".to_string()));
            }
            self.submitted.lock().unwrap().push(Arc::clone(req));
            Ok(())
        }
    }

    #[test]
    fn add_find_and_remove_subtree() {
        let tree = vlc_media_tree_New();
        let cbs = RecordingCallbacks::new();
        let _listener = vlc_media_tree_AddListener(&tree, cbs.clone(), false);

        let folder = InputItem::new_ext(
            "file:///music",
            "Music",
            INPUT_DURATION_UNSET,
            InputItemType::Directory,
            InputItemNetType::Local,
        );
        let track = InputItem::new("file:///music/song.flac", "Song");
        let nested = InputItem::new("file:///music/sub/clip.mkv", "Clip");

        vlc_media_tree_Lock(&tree);
        let folder_id = vlc_media_tree_Add(&tree, NodeId::ROOT, folder.clone()).unwrap();
        let track_id = vlc_media_tree_Add(&tree, folder_id, track.clone()).unwrap();
        let _nested_id = vlc_media_tree_Add(&tree, track_id, nested.clone()).unwrap();

        let found_track = vlc_media_tree_Find(&tree, &track).unwrap();
        assert_eq!(found_track.node, track_id);
        assert_eq!(found_track.parent, folder_id);

        assert!(vlc_media_tree_Remove(&tree, &folder));
        assert!(!vlc_media_tree_Remove(&tree, &folder));
        assert!(vlc_media_tree_Find(&tree, &folder).is_none());
        assert!(vlc_media_tree_Find(&tree, &track).is_none());
        assert!(vlc_media_tree_Find(&tree, &nested).is_none());
        vlc_media_tree_Unlock(&tree);

        let ev = cbs.events.lock().unwrap();
        assert_eq!(ev.added.len(), 3);
        assert_eq!(ev.removed, vec![(NodeId::ROOT, vec!["Music".to_string()])]);
    }

    #[test]
    fn listener_notify_current_state_and_removal() {
        let tree = vlc_media_tree_New();
        let item1 = InputItem::new("http://example.com/1", "Item 1");
        let item2 = InputItem::new("http://example.com/2", "Item 2");

        {
            let _guard = tree.lock_guard();
            assert!(vlc_media_tree_Add(&tree, NodeId::ROOT, item1.clone()).is_some());
        }

        let existing = RecordingCallbacks::new();
        let _existing_id = vlc_media_tree_AddListener(&tree, existing.clone(), false);

        let late = RecordingCallbacks::new();
        let late_id = vlc_media_tree_AddListener(&tree, late.clone(), true);

        // Only the late listener receives the immediate current-state reset.
        assert!(existing.events.lock().unwrap().resets.is_empty());
        assert_eq!(
            late.events.lock().unwrap().resets,
            vec![(NodeId::ROOT, 1)]
        );

        assert!(vlc_media_tree_RemoveListener(&tree, late_id));
        assert!(!vlc_media_tree_RemoveListener(&tree, late_id));

        {
            let _guard = tree.lock_guard();
            assert!(vlc_media_tree_Add(&tree, NodeId::ROOT, item2).is_some());
        }

        assert_eq!(existing.events.lock().unwrap().added.len(), 1);
        assert!(late.events.lock().unwrap().added.is_empty());
    }

    #[test]
    fn preparse_updates_subtree_and_emits_end() {
        let tree = vlc_media_tree_New();
        let cbs = RecordingCallbacks::new();
        let _listener = vlc_media_tree_AddListener(&tree, cbs.clone(), false);

        let dir_item = InputItem::new("file:///videos", "Videos");
        let stale_child = InputItem::new("file:///videos/old.mp4", "Old");

        let dir_id = {
            let _guard = tree.lock_guard();
            let id = vlc_media_tree_Add(&tree, NodeId::ROOT, dir_item.clone()).unwrap();
            vlc_media_tree_Add(&tree, id, stale_child.clone()).unwrap();
            id
        };

        let backend = StubPreparserBackend::new(false);
        let parser = VlcPreparser::new(backend.clone());
        let req = vlc_media_tree_Preparse(&tree, &parser, dir_item.clone()).unwrap();
        assert_eq!(
            req.type_option(),
            VLC_PREPARSER_TYPE_PARSE
                | VLC_PREPARSER_OPTION_INTERACT
                | VLC_PREPARSER_OPTION_SUBITEMS
        );

        let new_a = InputItem::new("file:///videos/a.mp4", "A");
        let new_b = InputItem::new("file:///videos/b.mp4", "B");
        let new_b_sub = InputItem::new("file:///videos/b/sub.srt", "Sub");
        let mut subtree = InputItemNode::new(Some(dir_item.clone()));
        subtree.append_item(new_a.clone());
        subtree.append_item(new_b.clone()).append_item(new_b_sub.clone());

        req.emit_subtree_added(subtree);
        req.emit_ended(PreparseStatus::Success);

        {
            let _guard = tree.lock_guard();
            assert!(vlc_media_tree_Find(&tree, &stale_child).is_none());
            assert_eq!(vlc_media_tree_Find(&tree, &new_a).unwrap().parent, dir_id);
            let b_res = vlc_media_tree_Find(&tree, &new_b).unwrap();
            assert_eq!(vlc_media_tree_Find(&tree, &new_b_sub).unwrap().parent, b_res.node);
        }

        let ev = cbs.events.lock().unwrap();
        assert_eq!(ev.resets, vec![(dir_id, 2)]);
        assert_eq!(ev.preparse_ends, vec![(dir_id, PreparseStatus::Success)]);
    }

    #[test]
    fn preparse_handles_removed_item_and_submit_failure() {
        let tree = vlc_media_tree_New();
        let cbs = RecordingCallbacks::new();
        let _listener = vlc_media_tree_AddListener(&tree, cbs.clone(), false);

        let item = InputItem::new("file:///ephemeral", "Ephemeral");
        {
            let _guard = tree.lock_guard();
            vlc_media_tree_Add(&tree, NodeId::ROOT, item.clone()).unwrap();
        }

        let failing_parser = VlcPreparser::new(StubPreparserBackend::new(true));
        assert!(vlc_media_tree_Preparse(&tree, &failing_parser, item.clone()).is_none());

        let ok_parser = VlcPreparser::new(StubPreparserBackend::new(false));
        let req = vlc_media_tree_Preparse(&tree, &ok_parser, item.clone()).unwrap();

        {
            let _guard = tree.lock_guard();
            assert!(vlc_media_tree_Remove(&tree, &item));
        }

        let mut subtree = InputItemNode::new(Some(item));
        subtree.append_item(InputItem::new("file:///ephemeral/x", "X"));
        req.emit_subtree_added(subtree);
        req.emit_ended(PreparseStatus::Timeout);

        let ev = cbs.events.lock().unwrap();
        assert!(ev.resets.is_empty());
        assert!(ev.preparse_ends.is_empty());

        assert_eq!(PreparseStatus::from_code(VLC_STATUS_SUCCESS), PreparseStatus::Success);
        assert_eq!(PreparseStatus::from_code(VLC_STATUS_ETIMEOUT), PreparseStatus::Timeout);
        assert_eq!(PreparseStatus::from_code(VLC_STATUS_EINTR), PreparseStatus::Interrupted);
        assert!(PreparseStatus::Timeout.into_result().is_err());
    }

    #[test]
    fn non_recursive_lock_and_refcount_hold_release() {
        let tree = vlc_media_tree_New();
        assert_eq!(tree.ref_count(), 1);
        let held = vlc_media_tree_Hold(&tree);
        assert_eq!(tree.ref_count(), 2);

        let recursive_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            vlc_media_tree_Lock(&tree);
            vlc_media_tree_Lock(&tree);
        }));
        assert!(recursive_panic.is_err());
        vlc_media_tree_Unlock(&tree);

        let unlocked_assert = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tree.assert_locked();
        }));
        assert!(unlocked_assert.is_err());

        vlc_media_tree_Release(held);
        assert_eq!(tree.ref_count(), 1);
    }
}
