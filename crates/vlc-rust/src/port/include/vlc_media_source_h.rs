//! Pure-Rust port of `videolan/vlc` `include/vlc_media_source.h` (~355 LOC).
//!
//! Upstream source: `videolan/vlc/include/vlc_media_source.h`
//! Copyright (C) 2018 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version.
//!
//! Media source API for managing services discovery modules, hierarchical
//! media trees (`vlc_media_tree_t`), tree event listeners, preparsing requests,
//! and refcounted media source providers (`vlc_media_source_provider_t`).

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Preparser constants & types (from vlc_preparser.h referenced by header)
// ---------------------------------------------------------------------------

/// Parse input item metadata and subitems.
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Fetch metadata/art from local caches.
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Fetch metadata/art from network sources.
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Generate thumbnail in memory.
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Generate thumbnail directly to output files.
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Fetch metadata from both local and network sources.
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Allow user interaction during preparsing.
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Expand subitems during preparsing.
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

// ---------------------------------------------------------------------------
// Services discovery category enum (from vlc_services_discovery.h)
// ---------------------------------------------------------------------------

/// Service discovery categories (`enum services_discovery_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum ServicesDiscoveryCategory {
    /// Devices, like portable music players (`SD_CAT_DEVICES`).
    Devices = 1,
    /// LAN/WAN services, like UPnP or SAP (`SD_CAT_LAN`).
    Lan = 2,
    /// Internet or website channel services (`SD_CAT_INTERNET`).
    Internet = 3,
    /// Computer services, like discs or apps (`SD_CAT_MYCOMPUTER`).
    MyComputer = 4,
}

impl ServicesDiscoveryCategory {
    /// Convert a raw C enum integer (`0` denotes "all categories" in listing APIs).
    pub fn from_raw(raw: i32) -> VlcResult<Option<Self>> {
        match raw {
            0 => Ok(None),
            1 => Ok(Some(Self::Devices)),
            2 => Ok(Some(Self::Lan)),
            3 => Ok(Some(Self::Internet)),
            4 => Ok(Some(Self::MyComputer)),
            other => Err(VlcError::InvalidArg(format!(
                "unknown services_discovery_category_e value: {other}"
            ))),
        }
    }

    /// Return the underlying integer discriminant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

// ---------------------------------------------------------------------------
// Input item & tree node types (self-contained mirror of vlc_input_item.h)
// ---------------------------------------------------------------------------

static NEXT_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Input item classification (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Media item descriptor (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Create a new `InputItem` wrapped in `Arc` for shared identity across trees.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            item_type: InputItemType::Unknown,
            meta: VlcMeta::new(),
        })
    }

    /// Create a new `InputItem` with explicit duration and type.
    pub fn with_details(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            meta: VlcMeta::new(),
        })
    }
}

/// Node in a hierarchical media tree (`input_item_node_t`).
///
/// The root node of a `VlcMediaTree` has `item == None` and `node_id == 0`.
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub node_id: u64,
    pub item: Option<Arc<InputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Construct an empty root node (`item == None`, `node_id == 0`).
    pub fn new_root() -> Self {
        Self {
            node_id: 0,
            item: None,
            children: Vec::new(),
        }
    }

    /// Construct a node wrapping a media item.
    pub fn new_item(node_id: u64, item: Arc<InputItem>) -> Self {
        Self {
            node_id,
            item: Some(item),
            children: Vec::new(),
        }
    }

    /// Return the direct children slice.
    pub fn children(&self) -> &[InputItemNode] {
        &self.children
    }

    /// Return total number of descendant nodes in this subtree.
    pub fn descendant_count(&self) -> usize {
        self.children
            .iter()
            .map(|c| 1 + c.descendant_count())
            .sum()
    }

    fn find_by_id_mut(&mut self, target_id: u64) -> Option<&mut InputItemNode> {
        if self.node_id == target_id {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_by_id_mut(target_id) {
                return Some(found);
            }
        }
        None
    }

    fn find_by_id(&self, target_id: u64) -> Option<&InputItemNode> {
        if self.node_id == target_id {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_by_id(target_id) {
                return Some(found);
            }
        }
        None
    }

    fn find_by_media(
        &self,
        media: &Arc<InputItem>,
    ) -> Option<(&InputItemNode, Option<u64>)> {
        for child in &self.children {
            if child
                .item
                .as_ref()
                .is_some_and(|item| Arc::ptr_eq(item, media))
            {
                return Some((child, Some(self.node_id)));
            }
            if let Some(found) = child.find_by_media(media) {
                return Some(found);
            }
        }
        None
    }

    fn remove_by_media(&mut self, media: &Arc<InputItem>) -> Option<(u64, InputItemNode)> {
        if let Some(idx) = self.children.iter().position(|c| {
            c.item
                .as_ref()
                .is_some_and(|item| Arc::ptr_eq(item, media))
        }) {
            let removed = self.children.remove(idx);
            return Some((self.node_id, removed));
        }
        for child in &mut self.children {
            if let Some(res) = child.remove_by_media(media) {
                return Some(res);
            }
        }
        None
    }
}

/// Snapshot of a node and its parent returned by `VlcMediaTree` lookup.
#[derive(Debug, Clone)]
pub struct MediaTreeFindResult {
    pub node: InputItemNode,
    pub parent_node_id: Option<u64>,
}

// ---------------------------------------------------------------------------
// Media tree callbacks & listener identifier
// ---------------------------------------------------------------------------

/// Listener identifier returned by `VlcMediaTree::add_listener`
/// (`vlc_media_tree_listener_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMediaTreeListenerId(pub u64);

/// Callbacks to receive media tree events (`struct vlc_media_tree_callbacks`).
pub trait VlcMediaTreeCallbacks: Send {
    /// Called when the whole content of a subtree has changed.
    fn on_children_reset(&mut self, _tree_id: u64, _node: &InputItemNode) {}

    /// Called when children have been added to a node.
    fn on_children_added(
        &mut self,
        _tree_id: u64,
        _parent: &InputItemNode,
        _children: &[InputItemNode],
    ) {
    }

    /// Called when children have been removed from a node.
    fn on_children_removed(
        &mut self,
        _tree_id: u64,
        _parent: &InputItemNode,
        _children: &[InputItemNode],
    ) {
    }

    /// Called when the preparsing of a node is complete.
    fn on_preparse_end(
        &mut self,
        _tree_id: u64,
        _node: &InputItemNode,
        _status: &VlcResult<()>,
    ) {
    }
}

struct ListenerEntry {
    id: VlcMediaTreeListenerId,
    callbacks: Arc<Mutex<Box<dyn VlcMediaTreeCallbacks>>>,
}

// ---------------------------------------------------------------------------
// Preparser request & backend abstraction
// ---------------------------------------------------------------------------

/// Cancellable handle returned by `vlc_media_tree_Preparse` (`vlc_preparser_req`).
#[derive(Debug, Clone)]
pub struct VlcPreparserReq {
    id: u64,
    media: Arc<InputItem>,
    options: u32,
    cancelled: Arc<AtomicBool>,
    completed: Arc<AtomicBool>,
}

impl VlcPreparserReq {
    /// Create a new preparser request handle for `media`.
    pub fn new(id: u64, media: Arc<InputItem>, options: u32) -> Self {
        Self {
            id,
            media,
            options,
            cancelled: Arc::new(AtomicBool::new(false)),
            completed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Unique request identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Media item targeted by this request.
    pub fn item(&self) -> &Arc<InputItem> {
        &self.media
    }

    /// Preparser option flags (`VLC_PREPARSER_*`).
    pub fn options(&self) -> u32 {
        self.options
    }

    /// Cancel the request (`vlc_preparser_Cancel`).
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Whether the preparse run has finished.
    pub fn is_completed(&self) -> bool {
        self.completed.load(Ordering::SeqCst)
    }

    fn mark_completed(&self) {
        self.completed.store(true, Ordering::SeqCst);
    }

    /// Release ownership of the request handle (`vlc_preparser_req_Release`).
    pub fn release(self) {
        drop(self);
    }
}

/// Output produced by a `VlcPreparser` execution.
#[derive(Debug, Clone, Default)]
pub struct PreparseResult {
    /// Optional subitems discovered while preparsing the item.
    pub subitems: Vec<Arc<InputItem>>,
    /// Termination status (`Ok(())` for `VLC_SUCCESS`).
    pub status: Option<VlcError>,
}

impl PreparseResult {
    /// Successful preparse with optional discovered subitems.
    pub fn success(subitems: Vec<Arc<InputItem>>) -> Self {
        Self {
            subitems,
            status: None,
        }
    }

    /// Failed preparse with explicit `VlcError`.
    pub fn failure(err: VlcError) -> Self {
        Self {
            subitems: Vec::new(),
            status: Some(err),
        }
    }
}

/// Preparser backend abstraction (`vlc_preparser_t`).
pub trait VlcPreparser: Send + Sync {
    /// Parse `media` with `options` (`VLC_PREPARSER_TYPE_* | VLC_PREPARSER_OPTION_*`).
    fn preparse(&self, media: &Arc<InputItem>, options: u32) -> VlcResult<PreparseResult>;
}

// ---------------------------------------------------------------------------
// Media tree (`vlc_media_tree_t`)
// ---------------------------------------------------------------------------

static NEXT_TREE_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_PREPARSE_REQ_ID: AtomicU64 = AtomicU64::new(1);

struct MediaTreeState {
    tree_id: u64,
    root: InputItemNode,
    next_node_id: u64,
    next_listener_id: u64,
    listeners: Vec<ListenerEntry>,
}

impl MediaTreeState {
    fn allocate_node_id(&mut self) -> u64 {
        let id = self.next_node_id;
        self.next_node_id += 1;
        id
    }

    fn notify_reset(&self, node: &InputItemNode) {
        for entry in &self.listeners {
            if let Ok(mut cb) = entry.callbacks.lock() {
                cb.on_children_reset(self.tree_id, node);
            }
        }
    }

    fn notify_added(&self, parent: &InputItemNode, added: &[InputItemNode]) {
        for entry in &self.listeners {
            if let Ok(mut cb) = entry.callbacks.lock() {
                cb.on_children_added(self.tree_id, parent, added);
            }
        }
    }

    fn notify_removed(&self, parent: &InputItemNode, removed: &[InputItemNode]) {
        for entry in &self.listeners {
            if let Ok(mut cb) = entry.callbacks.lock() {
                cb.on_children_removed(self.tree_id, parent, removed);
            }
        }
    }

    fn notify_preparse_end(&self, node: &InputItemNode, status: &VlcResult<()>) {
        for entry in &self.listeners {
            if let Ok(mut cb) = entry.callbacks.lock() {
                cb.on_preparse_end(self.tree_id, node, status);
            }
        }
    }

    fn add_to_parent(&mut self, parent_node_id: u64, media: Arc<InputItem>) -> VlcResult<u64> {
        let new_id = self.allocate_node_id();
        let child = InputItemNode::new_item(new_id, media);
        let parent_mut = self.root.find_by_id_mut(parent_node_id).ok_or_else(|| {
            VlcError::NotFound(format!("parent node {parent_node_id} not in media tree"))
        })?;
        parent_mut.children.push(child.clone());
        let parent_snapshot = parent_mut.clone();
        self.notify_added(&parent_snapshot, std::slice::from_ref(&child));
        Ok(new_id)
    }

    fn remove_media(&mut self, media: &Arc<InputItem>) -> bool {
        let Some((parent_id, removed)) = self.root.remove_by_media(media) else {
            return false;
        };
        if let Some(parent_snapshot) = self.root.find_by_id(parent_id).cloned() {
            self.notify_removed(&parent_snapshot, std::slice::from_ref(&removed));
        }
        true
    }

    fn find_media(&self, media: &Arc<InputItem>) -> Option<MediaTreeFindResult> {
        self.root
            .find_by_media(media)
            .map(|(node, parent_node_id)| MediaTreeFindResult {
                node: node.clone(),
                parent_node_id,
            })
    }

    fn replace_subitems_for_media(
        &mut self,
        media: &Arc<InputItem>,
        subitems: Vec<Arc<InputItem>>,
    ) -> bool {
        let Some((found_node, _)) = self.root.find_by_media(media) else {
            return false;
        };
        let target_id = found_node.node_id;
        let mut new_children = Vec::with_capacity(subitems.len());
        for item in subitems {
            let child_id = self.allocate_node_id();
            new_children.push(InputItemNode::new_item(child_id, item));
        }
        let Some(subtree_root) = self.root.find_by_id_mut(target_id) else {
            return false;
        };
        subtree_root.children = new_children;
        let snapshot = subtree_root.clone();
        self.notify_reset(&snapshot);
        true
    }
}

/// Thread-safe hierarchical media tree (`vlc_media_tree_t`).
///
/// Reference counting is managed via `Arc<VlcMediaTree>` (`hold`/`release`).
/// Traversal and mutations acquire the internal non-recursive mutex via
/// `lock()` (returning `VlcMediaTreeGuard`).
pub struct VlcMediaTree {
    id: u64,
    state: Mutex<MediaTreeState>,
}

impl fmt::Debug for VlcMediaTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcMediaTree")
            .field("id", &self.id)
            .finish()
    }
}

/// RAII lock guard for `VlcMediaTree` (`vlc_media_tree_Lock` / `vlc_media_tree_Unlock`).
pub struct VlcMediaTreeGuard<'a> {
    guard: MutexGuard<'a, MediaTreeState>,
}

impl<'a> VlcMediaTreeGuard<'a> {
    /// Inspect the root node (`&tree->root`).
    pub fn root(&self) -> &InputItemNode {
        &self.guard.root
    }

    /// Look up a node by its `node_id`.
    pub fn node(&self, node_id: u64) -> Option<&InputItemNode> {
        self.guard.root.find_by_id(node_id)
    }

    /// Add `media` as a child of `parent_node_id` (`0` for root) and notify listeners.
    ///
    /// Mirrors `vlc_media_tree_Add`.
    pub fn add(&mut self, parent_node_id: u64, media: Arc<InputItem>) -> VlcResult<u64> {
        self.guard.add_to_parent(parent_node_id, media)
    }

    /// Remove `media` from the tree and notify listeners (`vlc_media_tree_Remove`).
    pub fn remove(&mut self, media: &Arc<InputItem>) -> bool {
        self.guard.remove_media(media)
    }

    /// Find the node containing `media` and its parent node ID (`vlc_media_tree_Find`).
    pub fn find(&self, media: &Arc<InputItem>) -> Option<MediaTreeFindResult> {
        self.guard.find_media(media)
    }
}

impl VlcMediaTree {
    /// Create an empty media tree (`vlc_media_tree_New`).
    pub fn new() -> Arc<Self> {
        let id = NEXT_TREE_ID.fetch_add(1, Ordering::Relaxed);
        Arc::new(Self {
            id,
            state: Mutex::new(MediaTreeState {
                tree_id: id,
                root: InputItemNode::new_root(),
                next_node_id: 1,
                next_listener_id: 1,
                listeners: Vec::new(),
            }),
        })
    }

    /// Unique identifier for this tree instance.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Increase reference count (`vlc_media_tree_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Decrease reference count (`vlc_media_tree_Release`).
    pub fn release(tree: Arc<Self>) {
        drop(tree);
    }

    /// Acquire the non-recursive media tree lock (`vlc_media_tree_Lock`).
    ///
    /// Dropping the returned guard releases the lock (`vlc_media_tree_Unlock`).
    pub fn lock(&self) -> VlcResult<VlcMediaTreeGuard<'_>> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))?;
        Ok(VlcMediaTreeGuard { guard })
    }

    /// Register a listener (`vlc_media_tree_AddListener`).
    ///
    /// The caller must NOT hold `self.lock()`. When `notify_current_state` is
    /// `true`, `on_children_reset` is invoked immediately for the root node.
    pub fn add_listener<C: VlcMediaTreeCallbacks + 'static>(
        &self,
        callbacks: C,
        notify_current_state: bool,
    ) -> VlcResult<VlcMediaTreeListenerId> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))?;
        let listener_id = VlcMediaTreeListenerId(guard.next_listener_id);
        guard.next_listener_id += 1;

        let cb_arc: Arc<Mutex<Box<dyn VlcMediaTreeCallbacks>>> =
            Arc::new(Mutex::new(Box::new(callbacks)));
        guard.listeners.push(ListenerEntry {
            id: listener_id,
            callbacks: Arc::clone(&cb_arc),
        });

        if notify_current_state {
            let root_snapshot = guard.root.clone();
            if let Ok(mut cb) = cb_arc.lock() {
                cb.on_children_reset(guard.tree_id, &root_snapshot);
            }
        }

        Ok(listener_id)
    }

    /// Remove a previously added listener (`vlc_media_tree_RemoveListener`).
    ///
    /// The caller must NOT hold `self.lock()`.
    pub fn remove_listener(&self, listener: VlcMediaTreeListenerId) -> VlcResult<bool> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))?;
        let before = guard.listeners.len();
        guard.listeners.retain(|entry| entry.id != listener);
        Ok(guard.listeners.len() != before)
    }

    /// Preparse a media item and expand its subitems in the tree
    /// (`vlc_media_tree_Preparse`).
    pub fn preparse(
        &self,
        parser: &dyn VlcPreparser,
        media: Arc<InputItem>,
    ) -> VlcResult<VlcPreparserReq> {
        let options = VLC_PREPARSER_TYPE_PARSE
            | VLC_PREPARSER_OPTION_INTERACT
            | VLC_PREPARSER_OPTION_SUBITEMS;
        let req_id = NEXT_PREPARSE_REQ_ID.fetch_add(1, Ordering::Relaxed);
        let req = VlcPreparserReq::new(req_id, Arc::clone(&media), options);

        let result = parser.preparse(&media, options)?;
        if req.is_cancelled() {
            return Err(VlcError::Generic("preparse request cancelled".to_string()));
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("media tree mutex poisoned".to_string()))?;

        if !result.subitems.is_empty() {
            guard.replace_subitems_for_media(&media, result.subitems);
        }

        let status = match result.status {
            None => Ok(()),
            Some(err) => Err(err),
        };
        if let Some(found) = guard.find_media(&media) {
            guard.notify_preparse_end(&found.node, &status);
        }
        req.mark_completed();
        Ok(req)
    }
}

// ---------------------------------------------------------------------------
// Services discovery bridge for media sources
// ---------------------------------------------------------------------------

/// Context provided to a running services discovery instance so it can push
/// discovered items into its owning `VlcMediaSource`'s `VlcMediaTree`.
#[derive(Clone)]
pub struct ServicesDiscoveryContext {
    tree: Weak<VlcMediaTree>,
}

impl ServicesDiscoveryContext {
    /// Notify that a media item was added under optional `parent`
    /// (`services_discovery_item_added`).
    pub fn item_added(
        &self,
        parent: Option<&Arc<InputItem>>,
        media: Arc<InputItem>,
    ) -> VlcResult<u64> {
        let tree = self
            .tree
            .upgrade()
            .ok_or_else(|| VlcError::NoObj)?;
        let mut guard = tree.lock()?;
        let parent_id = match parent {
            Some(p) => guard
                .find(p)
                .map(|r| r.node.node_id)
                .ok_or_else(|| VlcError::NotFound("parent item not found in tree".to_string()))?,
            None => 0,
        };
        guard.add(parent_id, media)
    }

    /// Notify that a media item was removed (`services_discovery_item_removed`).
    pub fn item_removed(&self, media: &Arc<InputItem>) -> VlcResult<bool> {
        let tree = self
            .tree
            .upgrade()
            .ok_or_else(|| VlcError::NoObj)?;
        let mut guard = tree.lock()?;
        Ok(guard.remove(media))
    }
}

/// Running services discovery module instance attached to a `VlcMediaSource`.
pub trait ServicesDiscoveryInstance: Send + Sync {
    /// Human-readable description of the discovery source.
    fn description(&self) -> &str;

    /// Close the services discovery instance when the last media source client releases it.
    fn close(&mut self) {}
}

/// Factory creating a `ServicesDiscoveryInstance` for a registered media source name.
pub trait ServicesDiscoveryFactory: Send + Sync {
    /// Metadata describing this services discovery module.
    fn meta(&self) -> &VlcMediaSourceMeta;

    /// Open and start the services discovery, populating items via `ctx`.
    fn open(&self, ctx: ServicesDiscoveryContext) -> VlcResult<Box<dyn ServicesDiscoveryInstance>>;
}

// ---------------------------------------------------------------------------
// Media source (`vlc_media_source_t`)
// ---------------------------------------------------------------------------

/// Media source associated with a services discovery module (`vlc_media_source_t`).
pub struct VlcMediaSource {
    name: String,
    description: String,
    tree: Arc<VlcMediaTree>,
    sd: Mutex<Option<Box<dyn ServicesDiscoveryInstance>>>,
    provider_sources: Weak<Mutex<HashMap<String, Weak<VlcMediaSource>>>>,
}

impl fmt::Debug for VlcMediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcMediaSource")
            .field("name", &self.name)
            .field("description", &self.description)
            .field("tree_id", &self.tree.id())
            .finish()
    }
}

impl VlcMediaSource {
    /// Media tree storing items discovered by this media source.
    pub fn tree(&self) -> &Arc<VlcMediaTree> {
        &self.tree
    }

    /// Human-readable description (`ms->description`).
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Registered name of this media source.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Increase reference count (`vlc_media_source_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Decrease reference count (`vlc_media_source_Release`).
    ///
    /// When the last client reference is dropped, the associated services
    /// discovery is closed automatically.
    pub fn release(source: Arc<Self>) {
        drop(source);
    }
}

impl Drop for VlcMediaSource {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.sd.lock() {
            if let Some(mut sd) = guard.take() {
                sd.close();
            }
        }
        if let Some(sources) = self.provider_sources.upgrade() {
            if let Ok(mut map) = sources.lock() {
                if let Some(existing) = map.get(&self.name) {
                    if existing.strong_count() == 0 {
                        map.remove(&self.name);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Media source metadata & list (`vlc_media_source_meta`, `*_meta_list_t`)
// ---------------------------------------------------------------------------

/// Description of a media source (`struct vlc_media_source_meta`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSourceMeta {
    pub name: String,
    pub longname: String,
    pub category: ServicesDiscoveryCategory,
}

/// List of media source metadata (`vlc_media_source_meta_list_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMediaSourceMetaList {
    items: Vec<VlcMediaSourceMeta>,
}

impl VlcMediaSourceMetaList {
    /// Construct a list from metadata items.
    pub fn new(items: Vec<VlcMediaSourceMeta>) -> Self {
        Self { items }
    }

    /// Return the number of items in the list (`vlc_media_source_meta_list_Count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Return whether the list is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Return the item at `index` (`vlc_media_source_meta_list_Get`).
    pub fn get(&self, index: usize) -> Option<&VlcMediaSourceMeta> {
        self.items.get(index)
    }

    /// Slice access to all metadata entries.
    pub fn as_slice(&self) -> &[VlcMediaSourceMeta] {
        &self.items
    }

    /// Consume and delete the list (`vlc_media_source_meta_list_Delete`).
    pub fn delete(self) {
        drop(self);
    }
}

// ---------------------------------------------------------------------------
// Media source provider (`vlc_media_source_provider_t`) & LibVLC handle
// ---------------------------------------------------------------------------

/// Media source provider (`vlc_media_source_provider_t`), managing shared
/// refcounted `VlcMediaSource` instances and available discovery factories.
pub struct VlcMediaSourceProvider {
    factories: Mutex<Vec<Arc<dyn ServicesDiscoveryFactory>>>,
    active_sources: Arc<Mutex<HashMap<String, Weak<VlcMediaSource>>>>,
}

impl fmt::Debug for VlcMediaSourceProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.factories.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("VlcMediaSourceProvider")
            .field("registered_factories", &count)
            .finish()
    }
}

impl VlcMediaSourceProvider {
    /// Create a new empty media source provider.
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            factories: Mutex::new(Vec::new()),
            active_sources: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// Register a services discovery factory with this provider.
    pub fn register_factory(&self, factory: Arc<dyn ServicesDiscoveryFactory>) -> VlcResult<()> {
        let mut guard = self
            .factories
            .lock()
            .map_err(|_| VlcError::Generic("provider factories mutex poisoned".to_string()))?;
        let name = &factory.meta().name;
        if guard.iter().any(|f| f.meta().name == *name) {
            return Err(VlcError::InvalidArg(format!(
                "services discovery '{name}' already registered"
            )));
        }
        guard.push(factory);
        Ok(())
    }

    /// Return the media source identified by `name`
    /// (`vlc_media_source_provider_GetMediaSource`).
    ///
    /// Multiple callers requesting the same `name` receive references to the
    /// same `Arc<VlcMediaSource>` while it remains alive.
    pub fn get_media_source(&self, name: &str) -> VlcResult<Arc<VlcMediaSource>> {
        let mut active = self
            .active_sources
            .lock()
            .map_err(|_| VlcError::Generic("active sources mutex poisoned".to_string()))?;

        if let Some(weak) = active.get(name) {
            if let Some(existing) = weak.upgrade() {
                return Ok(existing);
            }
        }

        let factory = {
            let factories = self
                .factories
                .lock()
                .map_err(|_| VlcError::Generic("provider factories mutex poisoned".to_string()))?;
            factories
                .iter()
                .find(|f| f.meta().name == name)
                .cloned()
                .ok_or_else(|| {
                    VlcError::NotFound(format!("services discovery '{name}' not found"))
                })?
        };

        // Initialize tree before opening SD so startup callbacks can populate it.
        let tree = VlcMediaTree::new();
        let ctx = ServicesDiscoveryContext {
            tree: Arc::downgrade(&tree),
        };
        let sd = factory.open(ctx)?;
        let description = sd.description().to_string();

        let source = Arc::new(VlcMediaSource {
            name: name.to_string(),
            description,
            tree,
            sd: Mutex::new(Some(sd)),
            provider_sources: Arc::downgrade(&self.active_sources),
        });
        active.insert(name.to_string(), Arc::downgrade(&source));
        Ok(source)
    }

    /// Return metadata of available media sources (`vlc_media_source_provider_List`).
    ///
    /// Mirrors upstream behavior: returns `None` when no services discovery
    /// modules are registered at all; otherwise returns a list filtered by
    /// `category` (or all categories when `category` is `None`).
    pub fn list(&self, category: Option<ServicesDiscoveryCategory>) -> Option<VlcMediaSourceMetaList> {
        let factories = self.factories.lock().ok()?;
        if factories.is_empty() {
            return None;
        }
        let items = factories
            .iter()
            .map(|f| f.meta().clone())
            .filter(|meta| match category {
                None => true,
                Some(cat) => meta.category == cat,
            })
            .collect();
        Some(VlcMediaSourceMetaList::new(items))
    }
}

/// Minimal `libvlc_int_t` handle carrying the instance's `VlcMediaSourceProvider`.
#[derive(Debug, Clone)]
pub struct LibVlcInt {
    media_source_provider: Arc<VlcMediaSourceProvider>,
}

impl LibVlcInt {
    /// Construct a new `LibVlcInt` instance with an associated provider.
    pub fn new() -> Self {
        Self {
            media_source_provider: VlcMediaSourceProvider::new(),
        }
    }

    /// Access the associated `VlcMediaSourceProvider` (`vlc_media_source_provider_Get`).
    pub fn media_source_provider(&self) -> &Arc<VlcMediaSourceProvider> {
        &self.media_source_provider
    }
}

impl Default for LibVlcInt {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// C API function mirrors from include/vlc_media_source.h
// ---------------------------------------------------------------------------

/// Mirror of `vlc_media_tree_New()`.
pub fn vlc_media_tree_New() -> Arc<VlcMediaTree> {
    VlcMediaTree::new()
}

/// Mirror of `vlc_media_tree_AddListener()`.
pub fn vlc_media_tree_AddListener<C: VlcMediaTreeCallbacks + 'static>(
    tree: &VlcMediaTree,
    callbacks: C,
    notify_current_state: bool,
) -> VlcResult<VlcMediaTreeListenerId> {
    tree.add_listener(callbacks, notify_current_state)
}

/// Mirror of `vlc_media_tree_RemoveListener()`.
pub fn vlc_media_tree_RemoveListener(
    tree: &VlcMediaTree,
    listener: VlcMediaTreeListenerId,
) -> VlcResult<bool> {
    tree.remove_listener(listener)
}

/// Mirror of `vlc_media_tree_Hold()`.
pub fn vlc_media_tree_Hold(tree: &Arc<VlcMediaTree>) -> Arc<VlcMediaTree> {
    tree.hold()
}

/// Mirror of `vlc_media_tree_Release()`.
pub fn vlc_media_tree_Release(tree: Arc<VlcMediaTree>) {
    VlcMediaTree::release(tree);
}

/// Mirror of `vlc_media_tree_Add()` (called with tree guard held).
pub fn vlc_media_tree_Add(
    guard: &mut VlcMediaTreeGuard<'_>,
    parent_node_id: u64,
    media: Arc<InputItem>,
) -> VlcResult<u64> {
    guard.add(parent_node_id, media)
}

/// Mirror of `vlc_media_tree_Remove()` (called with tree guard held).
pub fn vlc_media_tree_Remove(
    guard: &mut VlcMediaTreeGuard<'_>,
    media: &Arc<InputItem>,
) -> bool {
    guard.remove(media)
}

/// Mirror of `vlc_media_tree_Find()` (called with tree guard held).
pub fn vlc_media_tree_Find(
    guard: &VlcMediaTreeGuard<'_>,
    media: &Arc<InputItem>,
) -> Option<MediaTreeFindResult> {
    guard.find(media)
}

/// Mirror of `vlc_media_tree_Preparse()`.
pub fn vlc_media_tree_Preparse(
    tree: &VlcMediaTree,
    parser: &dyn VlcPreparser,
    media: Arc<InputItem>,
) -> VlcResult<VlcPreparserReq> {
    tree.preparse(parser, media)
}

/// Mirror of `vlc_media_source_Hold()`.
pub fn vlc_media_source_Hold(source: &Arc<VlcMediaSource>) -> Arc<VlcMediaSource> {
    source.hold()
}

/// Mirror of `vlc_media_source_Release()`.
pub fn vlc_media_source_Release(source: Arc<VlcMediaSource>) {
    VlcMediaSource::release(source);
}

/// Mirror of `vlc_media_source_provider_Get()`.
pub fn vlc_media_source_provider_Get(libvlc: &LibVlcInt) -> Arc<VlcMediaSourceProvider> {
    Arc::clone(libvlc.media_source_provider())
}

/// Mirror of `vlc_media_source_provider_GetMediaSource()`.
pub fn vlc_media_source_provider_GetMediaSource(
    provider: &VlcMediaSourceProvider,
    name: &str,
) -> VlcResult<Arc<VlcMediaSource>> {
    provider.get_media_source(name)
}

/// Mirror of `vlc_media_source_provider_List()`.
pub fn vlc_media_source_provider_List(
    provider: &VlcMediaSourceProvider,
    category: Option<ServicesDiscoveryCategory>,
) -> Option<VlcMediaSourceMetaList> {
    provider.list(category)
}

/// Mirror of `vlc_media_source_meta_list_Count()`.
pub fn vlc_media_source_meta_list_Count(list: &VlcMediaSourceMetaList) -> usize {
    list.count()
}

/// Mirror of `vlc_media_source_meta_list_Get()`.
pub fn vlc_media_source_meta_list_Get(
    list: &VlcMediaSourceMetaList,
    index: usize,
) -> Option<&VlcMediaSourceMeta> {
    list.get(index)
}

/// Mirror of `vlc_media_source_meta_list_Delete()`.
pub fn vlc_media_source_meta_list_Delete(list: VlcMediaSourceMetaList) {
    list.delete();
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct EventLog {
        resets: Arc<Mutex<Vec<(u64, usize)>>>,
        added: Arc<Mutex<Vec<(u64, Vec<String>)>>>,
        removed: Arc<Mutex<Vec<(u64, Vec<String>)>>>,
        preparse_ends: Arc<Mutex<Vec<(u64, bool)>>>,
    }

    struct LogCallbacks(EventLog);

    impl VlcMediaTreeCallbacks for LogCallbacks {
        fn on_children_reset(&mut self, _tree_id: u64, node: &InputItemNode) {
            self.0
                .resets
                .lock()
                .unwrap()
                .push((node.node_id, node.children.len()));
        }

        fn on_children_added(
            &mut self,
            _tree_id: u64,
            parent: &InputItemNode,
            children: &[InputItemNode],
        ) {
            let names = children
                .iter()
                .filter_map(|c| c.item.as_ref().map(|i| i.name.clone()))
                .collect();
            self.0
                .added
                .lock()
                .unwrap()
                .push((parent.node_id, names));
        }

        fn on_children_removed(
            &mut self,
            _tree_id: u64,
            parent: &InputItemNode,
            children: &[InputItemNode],
        ) {
            let names = children
                .iter()
                .filter_map(|c| c.item.as_ref().map(|i| i.name.clone()))
                .collect();
            self.0
                .removed
                .lock()
                .unwrap()
                .push((parent.node_id, names));
        }

        fn on_preparse_end(
            &mut self,
            _tree_id: u64,
            node: &InputItemNode,
            status: &VlcResult<()>,
        ) {
            self.0
                .preparse_ends
                .lock()
                .unwrap()
                .push((node.node_id, status.is_ok()));
        }
    }

    #[test]
    fn tree_add_find_remove_and_listener_notifications() {
        let tree = vlc_media_tree_New();
        let folder = InputItem::new("file:///music", "Music");
        let track = InputItem::new("file:///music/song.flac", "Song");

        let folder_id = {
            let mut guard = tree.lock().unwrap();
            vlc_media_tree_Add(&mut guard, 0, Arc::clone(&folder)).unwrap()
        };

        let log = EventLog::default();
        let listener_id =
            vlc_media_tree_AddListener(&tree, LogCallbacks(log.clone()), true).unwrap();

        // notify_current_state should have emitted initial reset on root with 1 child.
        assert_eq!(*log.resets.lock().unwrap(), vec![(0, 1)]);

        {
            let mut guard = tree.lock().unwrap();
            let track_id = vlc_media_tree_Add(&mut guard, folder_id, Arc::clone(&track)).unwrap();
            let found = vlc_media_tree_Find(&guard, &track).unwrap();
            assert_eq!(found.node.node_id, track_id);
            assert_eq!(found.parent_node_id, Some(folder_id));
            assert!(vlc_media_tree_Remove(&mut guard, &track));
            assert!(vlc_media_tree_Find(&guard, &track).is_none());
        }

        assert_eq!(
            *log.added.lock().unwrap(),
            vec![(folder_id, vec!["Song".to_string()])]
        );
        assert_eq!(
            *log.removed.lock().unwrap(),
            vec![(folder_id, vec!["Song".to_string()])]
        );
        assert!(vlc_media_tree_RemoveListener(&tree, listener_id).unwrap());
    }

    #[test]
    fn tree_preparse_expands_subitems_and_notifies_end() {
        struct MockPreparser;
        impl VlcPreparser for MockPreparser {
            fn preparse(
                &self,
                _media: &Arc<InputItem>,
                options: u32,
            ) -> VlcResult<PreparseResult> {
                assert_ne!(options & VLC_PREPARSER_TYPE_PARSE, 0);
                assert_ne!(options & VLC_PREPARSER_OPTION_SUBITEMS, 0);
                Ok(PreparseResult::success(vec![
                    InputItem::new("file:///album/01.ogg", "Track 01"),
                    InputItem::new("file:///album/02.ogg", "Track 02"),
                ]))
            }
        }

        let tree = vlc_media_tree_New();
        let album = InputItem::new("file:///album", "Album");
        let album_id = {
            let mut guard = tree.lock().unwrap();
            vlc_media_tree_Add(&mut guard, 0, Arc::clone(&album)).unwrap()
        };

        let log = EventLog::default();
        vlc_media_tree_AddListener(&tree, LogCallbacks(log.clone()), false).unwrap();

        let req = vlc_media_tree_Preparse(&tree, &MockPreparser, Arc::clone(&album)).unwrap();
        assert!(req.is_completed());
        assert!(!req.is_cancelled());

        let guard = tree.lock().unwrap();
        let album_node = guard.node(album_id).unwrap();
        assert_eq!(album_node.children.len(), 2);
        assert_eq!(*log.resets.lock().unwrap(), vec![(album_id, 2)]);
        assert_eq!(*log.preparse_ends.lock().unwrap(), vec![(album_id, true)]);
    }

    #[test]
    fn provider_shares_refcounted_media_source_and_closes_on_release() {
        struct MockSd {
            desc: String,
            closed: Arc<AtomicBool>,
        }
        impl ServicesDiscoveryInstance for MockSd {
            fn description(&self) -> &str {
                &self.desc
            }
            fn close(&mut self) {
                self.closed.store(true, Ordering::SeqCst);
            }
        }

        struct MockFactory {
            meta: VlcMediaSourceMeta,
            open_count: Arc<AtomicU64>,
            last_closed: Arc<Mutex<Option<Arc<AtomicBool>>>>,
        }
        impl ServicesDiscoveryFactory for MockFactory {
            fn meta(&self) -> &VlcMediaSourceMeta {
                &self.meta
            }
            fn open(
                &self,
                ctx: ServicesDiscoveryContext,
            ) -> VlcResult<Box<dyn ServicesDiscoveryInstance>> {
                self.open_count.fetch_add(1, Ordering::SeqCst);
                ctx.item_added(None, InputItem::new("upnp://server1", "Home NAS"))?;
                let closed = Arc::new(AtomicBool::new(false));
                *self.last_closed.lock().unwrap() = Some(Arc::clone(&closed));
                Ok(Box::new(MockSd {
                    desc: self.meta.longname.clone(),
                    closed,
                }))
            }
        }

        let libvlc = LibVlcInt::new();
        let provider = vlc_media_source_provider_Get(&libvlc);
        assert!(vlc_media_source_provider_List(&provider, None).is_none());

        let open_count = Arc::new(AtomicU64::new(0));
        let last_closed = Arc::new(Mutex::new(None));
        provider
            .register_factory(Arc::new(MockFactory {
                meta: VlcMediaSourceMeta {
                    name: "upnp".to_string(),
                    longname: "Universal Plug'n'Play".to_string(),
                    category: ServicesDiscoveryCategory::Lan,
                },
                open_count: Arc::clone(&open_count),
                last_closed: Arc::clone(&last_closed),
            }))
            .unwrap();

        let ms1 = vlc_media_source_provider_GetMediaSource(&provider, "upnp").unwrap();
        let ms2 = vlc_media_source_provider_GetMediaSource(&provider, "upnp").unwrap();
        assert!(Arc::ptr_eq(&ms1, &ms2));
        assert_eq!(open_count.load(Ordering::SeqCst), 1);
        assert_eq!(ms1.description(), "Universal Plug'n'Play");
        assert_eq!(ms1.tree().lock().unwrap().root().children.len(), 1);

        let closed_flag = last_closed.lock().unwrap().clone().unwrap();
        vlc_media_source_Release(ms1);
        assert!(!closed_flag.load(Ordering::SeqCst));
        vlc_media_source_Release(ms2);
        assert!(closed_flag.load(Ordering::SeqCst));

        // Re-requesting after full release opens a fresh discovery session.
        let ms3 = vlc_media_source_provider_GetMediaSource(&provider, "upnp").unwrap();
        assert_eq!(open_count.load(Ordering::SeqCst), 2);
        vlc_media_source_Release(ms3);
    }

    #[test]
    fn provider_list_filters_by_category_and_meta_list_accessors() {
        struct DummyFactory(VlcMediaSourceMeta);
        struct DummySd(String);
        impl ServicesDiscoveryInstance for DummySd {
            fn description(&self) -> &str {
                &self.0
            }
        }
        impl ServicesDiscoveryFactory for DummyFactory {
            fn meta(&self) -> &VlcMediaSourceMeta {
                &self.0
            }
            fn open(
                &self,
                _ctx: ServicesDiscoveryContext,
            ) -> VlcResult<Box<dyn ServicesDiscoveryInstance>> {
                Ok(Box::new(DummySd(self.0.longname.clone())))
            }
        }

        assert_eq!(ServicesDiscoveryCategory::from_raw(0).unwrap(), None);
        assert_eq!(
            ServicesDiscoveryCategory::from_raw(2).unwrap(),
            Some(ServicesDiscoveryCategory::Lan)
        );
        assert!(ServicesDiscoveryCategory::from_raw(99).is_err());

        let provider = VlcMediaSourceProvider::new();
        provider
            .register_factory(Arc::new(DummyFactory(VlcMediaSourceMeta {
                name: "sap".to_string(),
                longname: "Network streams (SAP)".to_string(),
                category: ServicesDiscoveryCategory::Lan,
            })))
            .unwrap();
        provider
            .register_factory(Arc::new(DummyFactory(VlcMediaSourceMeta {
                name: "podcast".to_string(),
                longname: "Podcasts".to_string(),
                category: ServicesDiscoveryCategory::Internet,
            })))
            .unwrap();

        let all = vlc_media_source_provider_List(&provider, None).unwrap();
        assert_eq!(vlc_media_source_meta_list_Count(&all), 2);
        vlc_media_source_meta_list_Delete(all);

        let internet =
            vlc_media_source_provider_List(&provider, Some(ServicesDiscoveryCategory::Internet))
                .unwrap();
        assert_eq!(vlc_media_source_meta_list_Count(&internet), 1);
        let item = vlc_media_source_meta_list_Get(&internet, 0).unwrap();
        assert_eq!(item.name, "podcast");
        assert!(vlc_media_source_meta_list_Get(&internet, 1).is_none());
        vlc_media_source_meta_list_Delete(internet);
    }
}
