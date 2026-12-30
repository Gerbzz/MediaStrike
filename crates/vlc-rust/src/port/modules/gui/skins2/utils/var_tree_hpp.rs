//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_tree.hpp`.
//!
//! Provenance:
//! - Upstream file: `modules/gui/skins2/utils/var_tree.hpp` (~318 LOC)
//! - Copyright (C) 2005 the VideoLAN team (Antoine Cellerier, Clément Stenac)
//! - Upstream license: GPL-2.0-or-later (adapted for `vlc-rust` LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Provides the skins2 hierarchical playlist/media tree variable (`VarTree`),
//! visible/leaf item iterators (`TreeIterator`, `IteratorVisible`), percentage
//! slider coupling (`VarPercent`), and tree change notifications (`TreeUpdate`,
//! `TreeUpdateType`).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::sync::Arc;

/// Variable type identifier for `VarTree` (`VarTree::m_type = "tree"`).
pub const VAR_TREE_TYPE: &str = "tree";

/// Variable type identifier for `VarPercent` (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Reserved arena handle for the root node of a `VarTree`.
pub const ROOT_NODE_ID: NodeId = NodeId(0);

/// Opaque arena identifier referencing a node inside a [`VarTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct NodeId(pub usize);

/// Lightweight skins2 Unicode string (`UString` / `UStringPtr`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct UString(pub Arc<str>);

impl UString {
    /// Creates a new `UString` from any string slice or owned string.
    pub fn new(text: impl AsRef<str>) -> Self {
        Self(Arc::from(text.as_ref()))
    }

    /// Returns the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the byte length of the string.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the string is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for UString {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for UString {
    fn from(value: String) -> Self {
        Self(Arc::from(value.into_boxed_str()))
    }
}

impl fmt::Display for UString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Pure-Rust representation of `input_item_t` referenced by tree items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with the given id, URI, and display name.
    pub fn new(id: u64, uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Reference-counted pointer to an [`InputItem`] (mirrors `input_item_Hold` / `input_item_Release`).
pub type InputItemPtr = Arc<InputItem>;

/// Percentage variable (`VarPercent` in `var_percent.hpp`), clamped to `[0.0, 1.0]`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
    step: f32,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self::new()
    }
}

impl VarPercent {
    /// Creates a new percentage variable initialized to `0.0` with step `0.05`.
    pub const fn new() -> Self {
        Self {
            value: 0.0,
            step: 0.05,
        }
    }

    /// Returns the variable type (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the percentage clamped to `[0.0, 1.0]`. Returns `true` if the value changed.
    pub fn set(&mut self, percentage: f32) -> bool {
        let clamped = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
        if self.value != clamped {
            self.value = clamped;
            true
        } else {
            false
        }
    }

    /// Returns the current percentage in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred scrolling step.
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred scrolling step.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments or decrements the percentage by `num * step`. Returns `true` if changed.
    pub fn increment(&mut self, num: i32) -> bool {
        self.set(self.value + (num as f32) * self.step)
    }
}

/// Iterator over tree items (`VarTree::Iterator` / `VarTree::ConstIterator`).
///
/// `node_id == None` represents the `end()` sentinel (`m_children.end()` on root).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TreeIterator {
    pub node_id: Option<NodeId>,
}

impl TreeIterator {
    /// Creates a `TreeIterator` pointing to `node_id`.
    pub const fn from_node(node_id: NodeId) -> Self {
        Self {
            node_id: Some(node_id),
        }
    }

    /// Creates the `end()` sentinel iterator.
    pub const fn end() -> Self {
        Self { node_id: None }
    }

    /// Returns `true` if this iterator points to the `end()` sentinel.
    pub const fn is_end(self) -> bool {
        self.node_id.is_none()
    }

    /// Returns the underlying `NodeId`, if not at `end()`.
    pub const fn node_id(self) -> Option<NodeId> {
        self.node_id
    }
}

impl From<NodeId> for TreeIterator {
    fn from(id: NodeId) -> Self {
        Self::from_node(id)
    }
}

/// Iterator over visible items (or leaves when flat mode is enabled) (`VarTree::IteratorVisible`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct IteratorVisible {
    pub iter: TreeIterator,
}

impl IteratorVisible {
    /// Wraps a [`TreeIterator`] as a visible-item iterator.
    pub const fn new(iter: TreeIterator) -> Self {
        Self { iter }
    }

    /// Creates a visible iterator pointing directly at `node_id`.
    pub const fn from_node(node_id: NodeId) -> Self {
        Self {
            iter: TreeIterator::from_node(node_id),
        }
    }

    /// Creates the `end()` sentinel visible iterator.
    pub const fn end() -> Self {
        Self {
            iter: TreeIterator::end(),
        }
    }

    /// Returns the underlying [`TreeIterator`].
    pub const fn iter(self) -> TreeIterator {
        self.iter
    }

    /// Returns the referenced [`NodeId`], or `None` if at `end()`.
    pub const fn node_id(self) -> Option<NodeId> {
        self.iter.node_id
    }

    /// Returns `true` if this iterator is at `end()`.
    pub const fn is_end(self) -> bool {
        self.iter.is_end()
    }

    /// Advances to the next visible item (or next leaf in flat mode), mirroring `operator++`.
    pub fn advance(&mut self, tree: &VarTree) {
        if self.iter.is_end() {
            return;
        }
        self.iter = if tree.is_flat() {
            tree.get_next_leaf(self.iter)
        } else {
            tree.get_next_visible_item(self.iter)
        };
    }

    /// Moves to the previous visible item (or previous leaf in flat mode), mirroring `operator--`.
    pub fn retreat(&mut self, tree: &VarTree) {
        self.iter = if tree.is_flat() {
            tree.get_prev_leaf(self.iter)
        } else {
            tree.get_prev_visible_item(self.iter)
        };
    }

    /// Returns an iterator to the parent item, or `end()` if the parent is the root node.
    pub fn get_parent(&self, tree: &VarTree) -> Self {
        if let Some(id) = self.iter.node_id {
            if let Some(parent_id) = tree.parent(id) {
                if parent_id != ROOT_NODE_ID {
                    return Self::from_node(parent_id);
                }
            }
        }
        Self::end()
    }
}

/// Kind of mutation or event reported by [`TreeUpdate`] (`tree_update::type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TreeUpdateType {
    ItemUpdated,
    ItemInserted,
    ItemDeleted,
    DeletingItem,
    ResetAll,
    SliderChanged,
}

/// Description of an update to the tree (`struct tree_update`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TreeUpdate {
    pub update_type: TreeUpdateType,
    pub item: IteratorVisible,
}

impl TreeUpdate {
    /// Creates a new `TreeUpdate` event.
    pub const fn new(update_type: TreeUpdateType, item: IteratorVisible) -> Self {
        Self { update_type, item }
    }
}

/// Observer handle returned when registering a listener on [`VarTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ObserverId(pub usize);

/// Trait for observers reacting to [`TreeUpdate`] notifications from [`VarTree`].
pub trait TreeObserver {
    fn on_update(&mut self, tree: &VarTree, update: &TreeUpdate);
}

/// Per-node data stored inside a [`VarTree`].
#[derive(Debug, Clone, PartialEq)]
pub struct VarTreeNode {
    id: NodeId,
    parent: Option<NodeId>,
    children: Vec<NodeId>,
    media: Option<InputItemPtr>,
    string: Option<UString>,
    readonly: bool,
    selected: bool,
    playing: bool,
    expanded: bool,
    flat: bool,
    dont_move: bool,
    position: VarPercent,
}

impl VarTreeNode {
    fn new_root() -> Self {
        let mut position = VarPercent::new();
        position.set(1.0);
        Self {
            id: ROOT_NODE_ID,
            parent: None,
            children: Vec::new(),
            media: None,
            string: None,
            readonly: false,
            selected: false,
            playing: false,
            expanded: false,
            flat: false,
            dont_move: false,
            position,
        }
    }

    fn new_child(
        id: NodeId,
        parent: NodeId,
        media: Option<InputItemPtr>,
        string: Option<UString>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> Self {
        let mut position = VarPercent::new();
        position.set(1.0);
        Self {
            id,
            parent: Some(parent),
            children: Vec::new(),
            media,
            string,
            readonly,
            selected,
            playing,
            expanded,
            flat: false,
            dont_move: false,
            position,
        }
    }

    /// Returns this node's `NodeId`.
    pub const fn id(&self) -> NodeId {
        self.id
    }

    /// Returns the parent `NodeId`, or `None` for the root node.
    pub const fn parent(&self) -> Option<NodeId> {
        self.parent
    }

    /// Returns the slice of child `NodeId`s.
    pub fn children(&self) -> &[NodeId] {
        &self.children
    }

    /// Returns the associated media item (`getMedia`).
    pub fn get_media(&self) -> Option<&InputItemPtr> {
        self.media.as_ref()
    }

    /// Sets the associated media item (`setMedia`).
    pub fn set_media(&mut self, media: Option<InputItemPtr>) {
        self.media = media;
    }

    /// Returns the display string (`getString`).
    pub fn get_string(&self) -> Option<&UString> {
        self.string.as_ref()
    }

    /// Sets the display string (`setString`).
    pub fn set_string(&mut self, val: Option<UString>) {
        self.string = val;
    }

    pub const fn is_readonly(&self) -> bool {
        self.readonly
    }

    pub const fn is_selected(&self) -> bool {
        self.selected
    }

    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    pub const fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub const fn is_flat(&self) -> bool {
        self.flat
    }

    pub const fn is_dont_move(&self) -> bool {
        self.dont_move
    }

    pub fn set_selected(&mut self, val: bool) {
        self.selected = val;
    }

    pub fn set_playing(&mut self, val: bool) {
        self.playing = val;
    }

    pub fn set_expanded(&mut self, val: bool) {
        self.expanded = val;
    }

    pub fn set_flat(&mut self, val: bool) {
        self.flat = val;
    }

    pub fn toggle_selected(&mut self) {
        self.selected = !self.selected;
    }

    pub fn toggle_expanded(&mut self) {
        self.set_expanded(!self.expanded);
    }

    /// Returns the number of direct children (`size()`).
    pub fn size(&self) -> usize {
        self.children.len()
    }

    /// Returns a reference to the node's position `VarPercent`.
    pub const fn get_position_var(&self) -> &VarPercent {
        &self.position
    }

    /// Returns a mutable reference to the node's position `VarPercent`.
    pub fn get_position_var_mut(&mut self) -> &mut VarPercent {
        &mut self.position
    }
}

type ObserverCallback = Box<dyn FnMut(&TreeUpdate)>;

/// Hierarchical skins2 tree variable (`VarTree`), supporting visible/leaf iteration,
/// flat mode, expansion/selection management, slider coupling, and observers.
pub struct VarTree {
    nodes: Vec<Option<VarTreeNode>>,
    free_list: Vec<usize>,
    observers: Vec<(ObserverId, ObserverCallback)>,
    next_observer_id: usize,
    slider_update_count: usize,
}

impl fmt::Debug for VarTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarTree")
            .field("node_count", &self.nodes.iter().filter(|n| n.is_some()).count())
            .field("observer_count", &self.observers.len())
            .field("flat", &self.is_flat())
            .field("slider_update_count", &self.slider_update_count)
            .finish()
    }
}

impl Default for VarTree {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for VarTree {
    /// Clones the tree nodes and hierarchy, starting with an empty observer list
    /// (matching C++ `VarTree(const VarTree&)`).
    fn clone(&self) -> Self {
        Self {
            nodes: self.nodes.clone(),
            free_list: self.free_list.clone(),
            observers: Vec::new(),
            next_observer_id: 1,
            slider_update_count: 0,
        }
    }
}

impl VarTree {
    /// Creates a new root `VarTree` with its position variable initialized to `1.0`.
    pub fn new() -> Self {
        Self {
            nodes: vec![Some(VarTreeNode::new_root())],
            free_list: Vec::new(),
            observers: Vec::new(),
            next_observer_id: 1,
            slider_update_count: 0,
        }
    }

    /// Returns the variable type (`"tree"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_TREE_TYPE
    }

    fn alloc_node(&mut self, node_builder: impl FnOnce(NodeId) -> VarTreeNode) -> NodeId {
        if let Some(idx) = self.free_list.pop() {
            let id = NodeId(idx);
            self.nodes[idx] = Some(node_builder(id));
            id
        } else {
            let idx = self.nodes.len();
            let id = NodeId(idx);
            self.nodes.push(Some(node_builder(id)));
            id
        }
    }

    fn free_subtree(&mut self, id: NodeId) {
        if id == ROOT_NODE_ID {
            return;
        }
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            if let Some(Some(node)) = self.nodes.get_mut(cur.0) {
                stack.extend_from_slice(&node.children);
                self.nodes[cur.0] = None;
                self.free_list.push(cur.0);
            }
        }
    }

    /// Returns a reference to the root node.
    pub fn root_node(&self) -> &VarTreeNode {
        self.nodes[ROOT_NODE_ID.0]
            .as_ref()
            .expect("VarTree root node must always exist")
    }

    /// Returns a mutable reference to the root node.
    pub fn root_node_mut(&mut self) -> &mut VarTreeNode {
        self.nodes[ROOT_NODE_ID.0]
            .as_mut()
            .expect("VarTree root node must always exist")
    }

    /// Returns a reference to the node for `id`, if present.
    pub fn node(&self, id: NodeId) -> Option<&VarTreeNode> {
        self.nodes.get(id.0).and_then(|slot| slot.as_ref())
    }

    /// Returns a mutable reference to the node for `id`, if present.
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut VarTreeNode> {
        self.nodes.get_mut(id.0).and_then(|slot| slot.as_mut())
    }

    /// Registers an observer callback and returns its [`ObserverId`].
    pub fn add_observer(&mut self, cb: impl FnMut(&TreeUpdate) + 'static) -> ObserverId {
        let id = ObserverId(self.next_observer_id);
        self.next_observer_id += 1;
        self.observers.push((id, Box::new(cb)));
        id
    }

    /// Unregisters an observer callback by [`ObserverId`].
    pub fn del_observer(&mut self, id: ObserverId) -> bool {
        if let Some(pos) = self.observers.iter().position(|(oid, _)| *oid == id) {
            self.observers.remove(pos);
            true
        } else {
            false
        }
    }

    /// Notifies all registered observers of a [`TreeUpdate`].
    pub fn notify(&mut self, update: &TreeUpdate) {
        for (_, cb) in &mut self.observers {
            cb(update);
        }
    }

    /// Adds a child item to the root node (`pos == -1` appends at the end).
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        media: Option<InputItemPtr>,
        text: Option<UString>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: isize,
    ) -> TreeIterator {
        self.add_child(
            ROOT_NODE_ID,
            media,
            text,
            selected,
            playing,
            expanded,
            readonly,
            pos,
        )
        .unwrap_or_else(|_| TreeIterator::end())
    }

    /// Adds a child item under `parent` (`pos == -1` appends at the end).
    #[allow(clippy::too_many_arguments)]
    pub fn add_child(
        &mut self,
        parent: NodeId,
        media: Option<InputItemPtr>,
        text: Option<UString>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: isize,
    ) -> VlcResult<TreeIterator> {
        if self.node(parent).is_none() {
            return Err(VlcError::NoObj);
        }
        let new_id = self.alloc_node(|id| {
            VarTreeNode::new_child(id, parent, media, text, selected, playing, expanded, readonly)
        });
        let parent_node = self
            .node_mut(parent)
            .ok_or(VlcError::NoObj)?;
        if pos < 0 {
            parent_node.children.push(new_id);
        } else {
            let insert_idx = (pos as usize).min(parent_node.children.len());
            parent_node.children.insert(insert_idx, new_id);
        }
        Ok(TreeIterator::from_node(new_id))
    }

    /// Removes all selected direct children of the root node (`delSelected`).
    pub fn del_selected(&mut self) {
        self.del_selected_in(ROOT_NODE_ID);
    }

    /// Removes all selected direct children of `parent`.
    pub fn del_selected_in(&mut self, parent: NodeId) {
        let Some(children) = self.node(parent).map(|n| n.children.clone()) else {
            return;
        };
        let mut kept = Vec::with_capacity(children.len());
        let mut removed = Vec::new();
        for child_id in children {
            if self.node(child_id).is_some_and(|n| n.selected) {
                removed.push(child_id);
            } else {
                kept.push(child_id);
            }
        }
        if let Some(p) = self.node_mut(parent) {
            p.children = kept;
        }
        for child_id in removed {
            self.free_subtree(child_id);
        }
    }

    /// Removes all children from the root node (`clear`).
    pub fn clear(&mut self) {
        self.clear_children(ROOT_NODE_ID);
    }

    /// Removes all children from `parent`.
    pub fn clear_children(&mut self, parent: NodeId) {
        let Some(children) = self.node_mut(parent).map(|n| std::mem::take(&mut n.children)) else {
            return;
        };
        for child_id in children {
            self.free_subtree(child_id);
        }
    }

    /// Removes the child referenced by `it` from its parent (`removeChild`).
    pub fn remove_child(&mut self, it: TreeIterator) -> bool {
        let Some(id) = it.node_id else {
            return false;
        };
        if id == ROOT_NODE_ID {
            return false;
        }
        let Some(parent_id) = self.parent(id) else {
            return false;
        };
        if let Some(parent_node) = self.node_mut(parent_id) {
            if let Some(pos) = parent_node.children.iter().position(|&c| c == id) {
                parent_node.children.remove(pos);
            }
        }
        self.free_subtree(id);
        true
    }

    /// Returns the media item on the root node.
    pub fn get_media(&self) -> Option<&InputItemPtr> {
        self.root_node().get_media()
    }

    /// Sets the media item on the root node.
    pub fn set_media(&mut self, media: Option<InputItemPtr>) {
        self.root_node_mut().set_media(media);
    }

    /// Returns the string on the root node.
    pub fn get_string(&self) -> Option<&UString> {
        self.root_node().get_string()
    }

    /// Sets the string on the root node.
    pub fn set_string(&mut self, val: Option<UString>) {
        self.root_node_mut().set_string(val);
    }

    pub fn is_readonly(&self) -> bool {
        self.root_node().is_readonly()
    }

    pub fn is_selected(&self) -> bool {
        self.root_node().is_selected()
    }

    pub fn is_playing(&self) -> bool {
        self.root_node().is_playing()
    }

    pub fn is_expanded(&self) -> bool {
        self.root_node().is_expanded()
    }

    pub fn is_flat(&self) -> bool {
        self.root_node().is_flat()
    }

    pub fn is_dont_move(&self) -> bool {
        self.root_node().is_dont_move()
    }

    pub fn set_selected(&mut self, val: bool) {
        self.root_node_mut().set_selected(val);
    }

    pub fn set_playing(&mut self, val: bool) {
        self.root_node_mut().set_playing(val);
    }

    pub fn set_expanded(&mut self, val: bool) {
        self.root_node_mut().set_expanded(val);
    }

    pub fn set_flat(&mut self, val: bool) {
        self.root_node_mut().set_flat(val);
    }

    pub fn toggle_selected(&mut self) {
        self.root_node_mut().toggle_selected();
    }

    pub fn toggle_expanded(&mut self) {
        self.root_node_mut().toggle_expanded();
    }

    /// Returns the number of direct children of the root node (`size()`).
    pub fn size(&self) -> usize {
        self.root_node().size()
    }

    /// Returns the number of direct children of `id`.
    pub fn node_size(&self, id: NodeId) -> usize {
        self.node(id).map_or(0, |n| n.size())
    }

    /// Returns the parent `NodeId` of `id` (`None` for the root node).
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).and_then(|n| n.parent)
    }

    /// Returns an iterator pointing to `id` (`getSelf`).
    pub fn get_self(&self, id: NodeId) -> TreeIterator {
        if self.node(id).is_some() && id != ROOT_NODE_ID {
            TreeIterator::from_node(id)
        } else {
            TreeIterator::end()
        }
    }

    /// Returns the 0-based sibling index of `id` within its parent's children, or `-1`.
    pub fn get_index_in_parent(&self, id: NodeId) -> isize {
        let Some(parent_id) = self.parent(id) else {
            return -1;
        };
        let Some(parent_node) = self.node(parent_id) else {
            return -1;
        };
        parent_node
            .children
            .iter()
            .position(|&c| c == id)
            .map_or(-1, |idx| idx as isize)
    }

    /// Returns the depth of `id` (`0` for root, `1` for root's children, etc.).
    pub fn depth(&self, id: NodeId) -> usize {
        let mut depth = 0;
        let mut cur = id;
        while let Some(p) = self.parent(cur) {
            depth += 1;
            cur = p;
        }
        depth
    }

    /// Returns an [`IteratorVisible`] to the first visible item (or first leaf if flat).
    pub fn begin(&self) -> IteratorVisible {
        if self.is_flat() {
            IteratorVisible::new(self.first_leaf())
        } else {
            match self.root_node().children.first().copied() {
                Some(first) => IteratorVisible::from_node(first),
                None => IteratorVisible::end(),
            }
        }
    }

    /// Returns the `end()` sentinel [`IteratorVisible`].
    pub const fn end(&self) -> IteratorVisible {
        IteratorVisible::end()
    }

    /// Returns the last direct child of the root node (`back()`).
    pub fn back(&self) -> Option<NodeId> {
        self.root_node().children.last().copied()
    }

    /// Returns the next sibling of `id`, or the next uncle (`getNextSiblingOrUncle`).
    pub fn get_next_sibling_or_uncle(&self, id: NodeId) -> TreeIterator {
        let Some(parent_id) = self.parent(id) else {
            return TreeIterator::end();
        };
        let Some(parent_node) = self.node(parent_id) else {
            return TreeIterator::end();
        };
        if let Some(pos) = parent_node.children.iter().position(|&c| c == id) {
            if let Some(&next_id) = parent_node.children.get(pos + 1) {
                return TreeIterator::from_node(next_id);
            }
        }
        self.next_uncle(id)
    }

    /// Returns the previous sibling of `id`, or the previous uncle (`getPrevSiblingOrUncle`).
    pub fn get_prev_sibling_or_uncle(&self, id: NodeId) -> TreeIterator {
        let Some(parent_id) = self.parent(id) else {
            return TreeIterator::end();
        };
        let Some(parent_node) = self.node(parent_id) else {
            return TreeIterator::end();
        };
        if let Some(pos) = parent_node.children.iter().position(|&c| c == id) {
            if pos > 0 {
                return TreeIterator::from_node(parent_node.children[pos - 1]);
            }
        }
        self.prev_uncle(id)
    }

    /// Finds the next sibling of the nearest ancestor (`next_uncle`).
    pub fn next_uncle(&self, id: NodeId) -> TreeIterator {
        let mut cur_parent = self.parent(id);
        while let Some(p) = cur_parent {
            let Some(grandparent) = self.parent(p) else {
                break;
            };
            if let Some(gp_node) = self.node(grandparent) {
                if let Some(pos) = gp_node.children.iter().position(|&c| c == p) {
                    if let Some(&next_id) = gp_node.children.get(pos + 1) {
                        return TreeIterator::from_node(next_id);
                    }
                }
            }
            cur_parent = Some(grandparent);
        }
        TreeIterator::end()
    }

    /// Finds the previous sibling of the nearest ancestor (`prev_uncle`).
    pub fn prev_uncle(&self, id: NodeId) -> TreeIterator {
        let mut cur_parent = self.parent(id);
        while let Some(p) = cur_parent {
            let Some(grandparent) = self.parent(p) else {
                break;
            };
            if let Some(gp_node) = self.node(grandparent) {
                if let Some(pos) = gp_node.children.iter().position(|&c| c == p) {
                    if pos > 0 {
                        return TreeIterator::from_node(gp_node.children[pos - 1]);
                    }
                }
            }
            cur_parent = Some(grandparent);
        }
        TreeIterator::end()
    }

    /// Returns an iterator to the first leaf in the tree (`firstLeaf`).
    pub fn first_leaf(&self) -> TreeIterator {
        let Some(&first) = self.root_node().children.first() else {
            return TreeIterator::end();
        };
        if self.node_size(first) > 0 {
            self.get_next_leaf(TreeIterator::from_node(first))
        } else {
            TreeIterator::from_node(first)
        }
    }

    /// Counts the total number of visible items under root (`visibleItems`).
    pub fn visible_items(&self) -> usize {
        self.visible_items_of(ROOT_NODE_ID)
    }

    /// Counts the total number of visible items under `id`.
    pub fn visible_items_of(&self, id: NodeId) -> usize {
        let Some(node) = self.node(id) else {
            return 0;
        };
        let mut count = node.children.len();
        for &child_id in &node.children {
            if self.node(child_id).is_some_and(|c| c.expanded) {
                count += self.visible_items_of(child_id);
            }
        }
        count
    }

    /// Counts the number of leaves in the entire tree (`countLeafs`).
    pub fn count_leafs(&self) -> usize {
        if self.root_node().children.is_empty() {
            return 0;
        }
        let mut count = 0;
        for &child_id in &self.root_node().children {
            count += self.count_leafs_of(child_id);
        }
        count
    }

    /// Counts the number of leaves in the subtree rooted at `id`.
    pub fn count_leafs_of(&self, id: NodeId) -> usize {
        let Some(node) = self.node(id) else {
            return 0;
        };
        if node.children.is_empty() {
            return 1;
        }
        node.children
            .iter()
            .map(|&child_id| self.count_leafs_of(child_id))
            .sum()
    }

    /// Returns an iterator to the 1-based `n`-th visible item under root (`getVisibleItem`).
    pub fn get_visible_item(&self, n: isize) -> TreeIterator {
        self.get_visible_item_of(ROOT_NODE_ID, n)
    }

    /// Returns an iterator to the 1-based `n`-th visible item under `id`.
    pub fn get_visible_item_of(&self, id: NodeId, mut n: isize) -> TreeIterator {
        let Some(node) = self.node(id) else {
            return TreeIterator::end();
        };
        for &child_id in &node.children {
            n -= 1;
            if n <= 0 {
                return TreeIterator::from_node(child_id);
            }
            if self.node(child_id).is_some_and(|c| c.expanded) {
                let child_vis = self.visible_items_of(child_id) as isize;
                let rem = n - child_vis;
                if rem <= 0 {
                    return self.get_visible_item_of(child_id, n);
                }
                n = rem;
            }
        }
        TreeIterator::end()
    }

    /// Returns an iterator to the 1-based `n`-th leaf under root (`getLeaf`).
    pub fn get_leaf(&self, n: isize) -> TreeIterator {
        self.get_leaf_of(ROOT_NODE_ID, n)
    }

    /// Returns an iterator to the 1-based `n`-th leaf under `id`.
    pub fn get_leaf_of(&self, id: NodeId, mut n: isize) -> TreeIterator {
        let Some(node) = self.node(id) else {
            return TreeIterator::end();
        };
        for &child_id in &node.children {
            if self.node_size(child_id) > 0 {
                let child_leaves = self.count_leafs_of(child_id) as isize;
                let rem = n - child_leaves;
                if rem <= 0 {
                    return self.get_leaf_of(child_id, n);
                }
                n = rem;
            } else {
                n -= 1;
                if n <= 0 {
                    return TreeIterator::from_node(child_id);
                }
            }
        }
        TreeIterator::end()
    }

    fn get_next_item_inner(&self, it: TreeIterator, only_expanded: bool) -> TreeIterator {
        let Some(id) = it.node_id else {
            return TreeIterator::end();
        };
        let Some(node) = self.node(id) else {
            return TreeIterator::end();
        };
        if (!only_expanded || node.expanded) && !node.children.is_empty() {
            return TreeIterator::from_node(node.children[0]);
        }
        self.get_next_sibling_or_uncle(id)
    }

    fn descend_last_child(&self, mut cur: NodeId, only_expanded: bool) -> NodeId {
        while let Some(node) = self.node(cur) {
            if !node.children.is_empty() && (!only_expanded || node.expanded) {
                cur = *node.children.last().expect("non-empty children");
            } else {
                break;
            }
        }
        cur
    }

    fn get_prev_item_inner(&self, it: TreeIterator, only_expanded: bool) -> TreeIterator {
        let first_root_child = self.root_node().children.first().copied();
        if it.node_id == first_root_child && first_root_child.is_some() {
            return it;
        }
        let Some(id) = it.node_id else {
            let Some(last) = self.root_node().children.last().copied() else {
                return TreeIterator::end();
            };
            return TreeIterator::from_node(self.descend_last_child(last, only_expanded));
        };
        let Some(parent_id) = self.parent(id) else {
            return TreeIterator::end();
        };
        let Some(parent_node) = self.node(parent_id) else {
            return TreeIterator::end();
        };
        let Some(pos) = parent_node.children.iter().position(|&c| c == id) else {
            return TreeIterator::end();
        };
        if pos == 0 {
            if parent_id == ROOT_NODE_ID {
                TreeIterator::from_node(id)
            } else {
                TreeIterator::from_node(parent_id)
            }
        } else {
            let prev_sibling = parent_node.children[pos - 1];
            TreeIterator::from_node(self.descend_last_child(prev_sibling, only_expanded))
        }
    }

    /// Given a visible item iterator, returns the next visible item (`getNextVisibleItem`).
    pub fn get_next_visible_item(&self, it: TreeIterator) -> TreeIterator {
        self.get_next_item_inner(it, true)
    }

    /// Given a visible item iterator, returns the previous visible item (`getPrevVisibleItem`).
    pub fn get_prev_visible_item(&self, it: TreeIterator) -> TreeIterator {
        self.get_prev_item_inner(it, true)
    }

    /// Given an item iterator, returns the next item ignoring expansion (`getNextItem`).
    pub fn get_next_item(&self, it: TreeIterator) -> TreeIterator {
        self.get_next_item_inner(it, false)
    }

    /// Given an item iterator, returns the previous item ignoring expansion (`getPrevItem`).
    pub fn get_prev_item(&self, it: TreeIterator) -> TreeIterator {
        self.get_prev_item_inner(it, false)
    }

    /// Given an item iterator, returns the next leaf item (`getNextLeaf`).
    pub fn get_next_leaf(&self, mut it: TreeIterator) -> TreeIterator {
        loop {
            it = self.get_next_item(it);
            let Some(id) = it.node_id else {
                return TreeIterator::end();
            };
            if self.node_size(id) == 0 {
                return it;
            }
        }
    }

    /// Given an item iterator, returns the previous leaf item (`getPrevLeaf`).
    pub fn get_prev_leaf(&self, it: TreeIterator) -> TreeIterator {
        let mut cur = match it.node_id {
            Some(id) => match self.get_prev_sibling_or_uncle(id).node_id {
                Some(prev_id) => prev_id,
                None => return TreeIterator::end(),
            },
            None => match self.root_node().children.last().copied() {
                Some(last_id) => last_id,
                None => return TreeIterator::end(),
            },
        };
        while let Some(node) = self.node(cur) {
            if !node.children.is_empty() {
                cur = *node.children.last().expect("non-empty children");
            } else {
                break;
            }
        }
        TreeIterator::from_node(cur)
    }

    /// Returns an iterator to the parent item of `it`, or `end()` (`getParent`).
    pub fn get_parent(&self, it: TreeIterator) -> TreeIterator {
        let Some(id) = it.node_id else {
            return TreeIterator::end();
        };
        match self.parent(id) {
            Some(p) if p != ROOT_NODE_ID => TreeIterator::from_node(p),
            _ => TreeIterator::end(),
        }
    }

    /// Returns the 0-based visible index of `item` (or leaf index when flat), or `-1` (`getIndex`).
    pub fn get_index(&self, item: TreeIterator) -> isize {
        if item.is_end() {
            return -1;
        }
        let mut index = 0isize;
        let mut cur = self.begin().iter();
        while !cur.is_end() {
            if cur == item {
                return index;
            }
            index += 1;
            cur = if self.is_flat() {
                self.get_next_leaf(cur)
            } else {
                self.get_next_visible_item(cur)
            };
        }
        -1
    }

    /// Ensures all ancestors of `it` are expanded without expanding `it` itself (`ensureExpanded`).
    pub fn ensure_expanded(&mut self, it: TreeIterator) {
        let Some(id) = it.node_id else {
            return;
        };
        let mut cur = self.parent(id);
        while let Some(cid) = cur {
            if cid == ROOT_NODE_ID {
                break;
            }
            if let Some(node) = self.node_mut(cid) {
                node.expanded = true;
                cur = node.parent;
            } else {
                break;
            }
        }
    }

    /// Returns a reference to the root position variable (`getPositionVar`).
    pub fn get_position_var(&self) -> &VarPercent {
        self.root_node().get_position_var()
    }

    /// Returns a mutable reference to the root position variable.
    pub fn get_position_var_mut(&mut self) -> &mut VarPercent {
        self.root_node_mut().get_position_var_mut()
    }

    /// Sets the root position variable and invokes slider update notifications if changed.
    pub fn set_position(&mut self, percentage: f32) {
        if self.root_node_mut().get_position_var_mut().set(percentage) {
            self.on_update_percent();
        }
    }

    /// Computes the item corresponding to the current slider percentage (`getItemFromSlider`).
    pub fn get_item_from_slider(&self) -> TreeIterator {
        let percentage = self.get_position_var().get() as f64;
        let count = if self.is_flat() {
            self.count_leafs()
        } else {
            self.visible_items()
        };
        if count == 0 {
            return TreeIterator::end();
        }
        let index_max = (count as isize) - 1;
        let index = ((1.0 - percentage) * (index_max as f64)).round() as isize;
        if self.is_flat() {
            self.get_leaf(index + 1)
        } else {
            self.get_visible_item(index + 1)
        }
    }

    /// Updates the slider percentage to reflect the position of `it` (`setSliderFromItem`).
    pub fn set_slider_from_item(&mut self, it: TreeIterator) {
        let count = if self.is_flat() {
            self.count_leafs()
        } else {
            self.visible_items()
        };
        let index_max = (count as isize) - 1;
        let index = self.get_index(it);
        let percentage = if index_max > 0 && index >= 0 {
            1.0 - (index as f64) / (index_max as f64)
        } else {
            1.0
        };
        self.root_node_mut().dont_move = true;
        let changed = self
            .root_node_mut()
            .get_position_var_mut()
            .set(percentage as f32);
        self.root_node_mut().dont_move = false;
        if changed {
            self.on_update_percent();
        }
    }

    /// Observer callback invoked when the position `VarPercent` changes (`onUpdate`).
    pub fn on_update_percent(&mut self) {
        self.on_update_slider();
    }

    /// Virtual hook called when the slider updates (`onUpdateSlider`).
    pub fn on_update_slider(&mut self) {
        self.slider_update_count += 1;
        let update = TreeUpdate::new(TreeUpdateType::SliderChanged, IteratorVisible::end());
        self.notify(&update);
    }

    /// Returns the number of slider updates observed.
    pub const fn slider_update_count(&self) -> usize {
        self.slider_update_count
    }

    /// Clears `selected` recursively across the entire tree (`unselectTree`).
    pub fn unselect_tree(&mut self) {
        self.unselect_subtree(ROOT_NODE_ID);
    }

    /// Clears `selected` recursively starting at `id`.
    pub fn unselect_subtree(&mut self, id: NodeId) {
        let Some(children) = self.node_mut(id).map(|node| {
            node.selected = false;
            node.children.clone()
        }) else {
            return;
        };
        for child_id in children {
            self.unselect_subtree(child_id);
        }
    }

    /// Returns a visible iterator to the 0-based `index`-th item (`getItem`).
    pub fn get_item(&self, index: isize) -> IteratorVisible {
        let it = if self.is_flat() {
            self.get_leaf(index + 1)
        } else {
            self.get_visible_item(index + 1)
        };
        IteratorVisible::new(it)
    }

    /// Executes the action associated with `item` (`action`).
    pub fn action(&self, _item: Option<NodeId>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn test_tree_basics_and_percent_clamping() {
        let mut tree = VarTree::new();
        assert_eq!(tree.get_type(), "tree");
        assert_eq!(tree.size(), 0);
        assert_eq!(tree.get_position_var().get(), 1.0);

        assert!(!tree.get_position_var_mut().set(1.5));
        assert_eq!(tree.get_position_var().get(), 1.0);
        assert!(tree.get_position_var_mut().set(-0.25));
        assert_eq!(tree.get_position_var().get(), 0.0);

        let a = tree.add(
            Some(Arc::new(InputItem::new(1, "file:///a.mp3", "A"))),
            Some(UString::from("Track A")),
            false,
            false,
            false,
            false,
            -1,
        );
        let c = tree.add(None, Some(UString::from("Track C")), false, false, false, false, -1);
        let b = tree.add(None, Some(UString::from("Track B")), true, false, false, false, 1);

        assert_eq!(tree.size(), 3);
        assert_eq!(tree.depth(a.node_id().unwrap()), 1);
        assert_eq!(tree.get_index_in_parent(b.node_id().unwrap()), 1);
        assert_eq!(tree.back(), c.node_id());
    }

    #[test]
    fn test_visible_and_leaf_traversal() {
        let mut tree = VarTree::new();
        let folder1 = tree
            .add(None, Some(UString::from("Folder 1")), false, false, true, false, -1)
            .node_id()
            .unwrap();
        let f1_a = tree
            .add_child(folder1, None, Some(UString::from("F1-A")), false, false, false, false, -1)
            .unwrap()
            .node_id()
            .unwrap();
        let f1_b = tree
            .add_child(folder1, None, Some(UString::from("F1-B")), false, false, false, false, -1)
            .unwrap()
            .node_id()
            .unwrap();

        let folder2 = tree
            .add(None, Some(UString::from("Folder 2")), false, false, false, false, -1)
            .node_id()
            .unwrap();
        let f2_a = tree
            .add_child(folder2, None, Some(UString::from("F2-A")), false, false, false, false, -1)
            .unwrap()
            .node_id()
            .unwrap();

        // folder1 is expanded (3 visible: folder1, f1_a, f1_b); folder2 is collapsed (1 visible: folder2)
        assert_eq!(tree.visible_items(), 4);
        assert_eq!(tree.count_leafs(), 3);

        let mut vis = tree.begin();
        let mut collected = Vec::new();
        while !vis.is_end() {
            collected.push(vis.node_id().unwrap());
            vis.advance(&tree);
        }
        assert_eq!(collected, vec![folder1, f1_a, f1_b, folder2]);

        // Backward traversal from end()
        vis.retreat(&tree);
        assert_eq!(vis.node_id(), Some(folder2));
        vis.retreat(&tree);
        assert_eq!(vis.node_id(), Some(f1_b));
        assert_eq!(vis.get_parent(&tree).node_id(), Some(folder1));

        // 0-based get_item and get_index
        assert_eq!(tree.get_item(2).node_id(), Some(f1_b));
        assert_eq!(tree.get_index(TreeIterator::from_node(folder2)), 3);

        // Leaf traversal ignores collapsed state
        assert_eq!(tree.first_leaf().node_id(), Some(f1_a));
        assert_eq!(tree.get_next_leaf(TreeIterator::from_node(f1_b)).node_id(), Some(f2_a));
        assert_eq!(tree.get_prev_leaf(TreeIterator::from_node(f2_a)).node_id(), Some(f1_b));
    }

    #[test]
    fn test_flat_mode_ensure_expanded_and_unselect() {
        let mut tree = VarTree::new();
        let top = tree
            .add(None, Some(UString::from("Top")), true, false, false, false, -1)
            .node_id()
            .unwrap();
        let sub = tree
            .add_child(top, None, Some(UString::from("Sub")), true, false, false, false, -1)
            .unwrap()
            .node_id()
            .unwrap();
        let leaf = tree
            .add_child(sub, None, Some(UString::from("Leaf")), true, false, false, false, -1)
            .unwrap()
            .node_id()
            .unwrap();

        tree.set_flat(true);
        assert_eq!(tree.begin().node_id(), Some(leaf));
        assert_eq!(tree.get_item(0).node_id(), Some(leaf));
        assert_eq!(tree.get_index(TreeIterator::from_node(leaf)), 0);

        tree.set_flat(false);
        assert_eq!(tree.visible_items(), 1);
        tree.ensure_expanded(TreeIterator::from_node(leaf));
        assert!(tree.node(top).unwrap().is_expanded());
        assert!(tree.node(sub).unwrap().is_expanded());
        assert!(!tree.node(leaf).unwrap().is_expanded());
        assert_eq!(tree.visible_items(), 3);

        tree.unselect_tree();
        assert!(!tree.node(top).unwrap().is_selected());
        assert!(!tree.node(sub).unwrap().is_selected());
        assert!(!tree.node(leaf).unwrap().is_selected());
    }

    #[test]
    fn test_slider_sync_observers_and_deletions() {
        let mut tree = VarTree::new();
        let events: Rc<RefCell<Vec<TreeUpdateType>>> = Rc::new(RefCell::new(Vec::new()));
        let events_clone = Rc::clone(&events);
        let obs_id = tree.add_observer(move |u| {
            events_clone.borrow_mut().push(u.update_type);
        });

        let i0 = tree.add(None, Some(UString::from("0")), true, false, false, false, -1);
        let i1 = tree.add(None, Some(UString::from("1")), false, false, false, false, -1);
        let i2 = tree.add(None, Some(UString::from("2")), true, false, false, false, -1);

        tree.notify(&TreeUpdate::new(TreeUpdateType::ItemInserted, IteratorVisible::new(i0)));
        tree.set_slider_from_item(i2);
        assert!((tree.get_position_var().get() - 0.0).abs() < 1e-6);
        assert_eq!(tree.get_item_from_slider(), i2);

        tree.set_slider_from_item(i1);
        assert!((tree.get_position_var().get() - 0.5).abs() < 1e-6);
        assert_eq!(tree.get_item_from_slider(), i1);

        assert_eq!(
            *events.borrow(),
            vec![
                TreeUpdateType::ItemInserted,
                TreeUpdateType::SliderChanged,
                TreeUpdateType::SliderChanged,
            ]
        );
        assert!(tree.del_observer(obs_id));

        tree.del_selected();
        assert_eq!(tree.size(), 1);
        assert_eq!(tree.begin().node_id(), i1.node_id());

        tree.clear();
        assert_eq!(tree.size(), 0);
        assert!(tree.begin().is_end());
    }
}
