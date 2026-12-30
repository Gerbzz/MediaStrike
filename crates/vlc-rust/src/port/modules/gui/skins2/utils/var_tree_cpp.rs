//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/var_tree.cpp`
//! (and its interface contract from `var_tree.hpp`).
//!
//! # Upstream Provenance
//! - Upstream file: `modules/gui/skins2/utils/var_tree.cpp` (~484 LOC)
//! - Copyright (C) 2005 the VideoLAN team
//! - Authors: Antoine Cellerier, Clément Stenac, Erwan Tulou
//! - License: GPL-2.0-or-later (compatible with MediaStrike's
//!   LGPL-2.1-or-later / GPL-2.0-or-later VLC provenance).
//!
//! # Design Notes
//! - Self-contained safe pure Rust (`std` + `crate::prelude::*` only, zero `unsafe`).
//! - Uses a generational arena (`TreeNodeId`) inside [`VarTree`] to represent the
//!   doubly-linked tree (`parent` <-> `children`) cleanly without raw pointers or
//!   reference cycles.
//! - Preserves VLC skins2 `VarTree`, `VarPercent`, `TreeUpdate`, and
//!   `IteratorVisible` semantics, including flat leaf mode, expanded/collapsed
//!   visible traversal, and bidirectional slider (`VarPercent`) synchronization.

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Variable type identifier (`VarTree::m_type = "tree"`).
pub const VAR_TREE_TYPE: &str = "tree";

/// Variable type identifier for percentage variables (`VarPercent::m_type = "percent"`).
pub const VAR_PERCENT_TYPE: &str = "percent";

/// Default increment step of [`VarPercent`] (`0.05f`).
pub const VAR_PERCENT_DEFAULT_STEP: f32 = 0.05;

/// Handle to a node stored inside a [`VarTree`] arena.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TreeNodeId {
    index: usize,
    generation: u64,
}

impl TreeNodeId {
    /// Returns the internal arena slot index (primarily for diagnostics/ordering).
    pub const fn slot_index(self) -> usize {
        self.index
    }
}

/// Pure-Rust representation of an `input_item_t` reference held by a tree node.
///
/// Wrapped in [`Arc`] in [`TreeNode`] to mirror `input_item_Hold` /
/// `input_item_Release` reference-counting semantics safely.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaItem {
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl MediaItem {
    /// Creates a new [`MediaItem`] with an invalid duration and empty metadata.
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

/// Percentage variable (`VarPercent`) clamped to `[0.0, 1.0]`.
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
    /// Creates a new [`VarPercent`] initialized to `0.0` with step `0.05`.
    pub const fn new() -> Self {
        Self {
            value: 0.0,
            step: VAR_PERCENT_DEFAULT_STEP,
        }
    }

    /// Returns the variable type (`"percent"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_PERCENT_TYPE
    }

    /// Sets the value clamped to `[0.0, 1.0]`. Returns `true` if the value changed.
    pub fn set(&mut self, mut percentage: f32) -> bool {
        if percentage < 0.0 {
            percentage = 0.0;
        }
        if percentage > 1.0 {
            percentage = 1.0;
        }
        if self.value != percentage {
            self.value = percentage;
            true
        } else {
            false
        }
    }

    /// Returns the current percentage in `[0.0, 1.0]`.
    pub const fn get(&self) -> f32 {
        self.value
    }

    /// Returns the preferred step size.
    pub const fn get_step(&self) -> f32 {
        self.step
    }

    /// Sets the preferred step size.
    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    /// Increments (or decrements) by `num * step`, returning `true` if changed.
    pub fn increment(&mut self, num: i32) -> bool {
        self.set(self.value + (num as f32) * self.step)
    }
}

/// Update kind emitted by [`VarTree`] (`tree_update::type_t`).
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
    pub kind: TreeUpdateType,
    pub item: Option<TreeNodeId>,
}

impl TreeUpdate {
    /// Creates a new [`TreeUpdate`] notification payload.
    pub const fn new(kind: TreeUpdateType, item: Option<TreeNodeId>) -> Self {
        Self { kind, item }
    }
}

/// Data stored for an individual node inside [`VarTree`].
#[derive(Debug, Clone)]
pub struct TreeNode {
    id: TreeNodeId,
    parent: Option<TreeNodeId>,
    children: Vec<TreeNodeId>,
    media: Option<Arc<MediaItem>>,
    text: Option<String>,
    readonly: bool,
    selected: bool,
    playing: bool,
    expanded: bool,
}

impl TreeNode {
    /// Returns this node's [`TreeNodeId`].
    pub const fn id(&self) -> TreeNodeId {
        self.id
    }

    /// Returns the parent node ID, or `None` if this is the root node.
    pub const fn parent(&self) -> Option<TreeNodeId> {
        self.parent
    }

    /// Returns the ordered slice of direct child node IDs.
    pub fn children(&self) -> &[TreeNodeId] {
        &self.children
    }

    /// Returns the number of direct children (`VarTree::size()`).
    pub fn size(&self) -> usize {
        self.children.len()
    }

    /// Returns the associated media item, if any (`getMedia()`).
    pub fn media(&self) -> Option<&Arc<MediaItem>> {
        self.media.as_ref()
    }

    /// Replaces the associated media item (`setMedia()`).
    pub fn set_media(&mut self, media: Option<Arc<MediaItem>>) {
        self.media = media;
    }

    /// Returns the node label (`getString()`).
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Sets the node label (`setString()`).
    pub fn set_text(&mut self, text: Option<String>) {
        self.text = text;
    }

    /// Returns `true` if the node is read-only (`isReadonly()`).
    pub const fn is_readonly(&self) -> bool {
        self.readonly
    }

    /// Returns `true` if the node is selected (`isSelected()`).
    pub const fn is_selected(&self) -> bool {
        self.selected
    }

    /// Sets the selected flag (`setSelected()`).
    pub fn set_selected(&mut self, val: bool) {
        self.selected = val;
    }

    /// Toggles the selected flag (`toggleSelected()`).
    pub fn toggle_selected(&mut self) {
        self.selected = !self.selected;
    }

    /// Returns `true` if the node is currently marked as playing (`isPlaying()`).
    pub const fn is_playing(&self) -> bool {
        self.playing
    }

    /// Sets the playing flag (`setPlaying()`).
    pub fn set_playing(&mut self, val: bool) {
        self.playing = val;
    }

    /// Returns `true` if the node is expanded (`isExpanded()`).
    pub const fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// Sets the expanded flag (`setExpanded()`).
    pub fn set_expanded(&mut self, val: bool) {
        self.expanded = val;
    }

    /// Toggles the expanded flag (`toggleExpanded()`).
    pub fn toggle_expanded(&mut self) {
        self.expanded = !self.expanded;
    }
}

#[derive(Debug, Clone)]
struct ArenaSlot {
    generation: u64,
    node: Option<TreeNode>,
}

/// Callback invoked whenever the observed position variable triggers `onUpdateSlider`.
pub type SliderUpdateCallback = Box<dyn FnMut(&VarTree) + Send>;

/// Hierarchical tree variable (`VarTree`) for VLC skins2 playlists/trees.
pub struct VarTree {
    nodes: Vec<ArenaSlot>,
    free_indices: Vec<usize>,
    next_generation: u64,
    root: TreeNodeId,
    flat: bool,
    dont_move: bool,
    position: VarPercent,
    slider_update_count: u64,
    last_slider_update_dont_move: bool,
    on_slider_update: Option<SliderUpdateCallback>,
}

impl fmt::Debug for VarTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarTree")
            .field("root", &self.root)
            .field("size", &self.size())
            .field("flat", &self.flat)
            .field("dont_move", &self.dont_move)
            .field("position", &self.position)
            .field("slider_update_count", &self.slider_update_count)
            .finish()
    }
}

impl Default for VarTree {
    fn default() -> Self {
        Self::new()
    }
}

/// Mirrors `VarTree::VarTree(const VarTree& v)`: preserves the tree nodes,
/// flags, and media references while resetting `flat`, `dont_move`, slider
/// observer state, and setting the cloned position variable to `1.0`.
impl Clone for VarTree {
    fn clone(&self) -> Self {
        let mut position = VarPercent::new();
        position.set(1.0);
        Self {
            nodes: self.nodes.clone(),
            free_indices: self.free_indices.clone(),
            next_generation: self.next_generation,
            root: self.root,
            flat: false,
            dont_move: false,
            position,
            slider_update_count: 0,
            last_slider_update_dont_move: false,
            on_slider_update: None,
        }
    }
}

impl VarTree {
    /// Creates an empty root [`VarTree`] with `position` initialized to `1.0`.
    pub fn new() -> Self {
        let root_id = TreeNodeId {
            index: 0,
            generation: 1,
        };
        let root_node = TreeNode {
            id: root_id,
            parent: None,
            children: Vec::new(),
            media: None,
            text: None,
            readonly: false,
            selected: false,
            playing: false,
            expanded: false,
        };
        let mut position = VarPercent::new();
        position.set(1.0);

        Self {
            nodes: vec![ArenaSlot {
                generation: 1,
                node: Some(root_node),
            }],
            free_indices: Vec::new(),
            next_generation: 2,
            root: root_id,
            flat: false,
            dont_move: false,
            position,
            slider_update_count: 0,
            last_slider_update_dont_move: false,
            on_slider_update: None,
        }
    }

    /// Creates a [`VarTree`] whose root node is initialized with explicit fields.
    pub fn with_root_fields(
        media: Option<Arc<MediaItem>>,
        text: Option<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> Self {
        let mut tree = Self::new();
        if let Some(root) = tree.node_mut(tree.root) {
            root.media = media;
            root.text = text;
            root.selected = selected;
            root.playing = playing;
            root.expanded = expanded;
            root.readonly = readonly;
        }
        tree
    }

    /// Returns the variable type string (`"tree"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_TREE_TYPE
    }

    /// Returns the [`TreeNodeId`] of the root node.
    pub const fn root_id(&self) -> TreeNodeId {
        self.root
    }

    /// Returns an immutable reference to a node if `id` is live in this tree.
    pub fn node(&self, id: TreeNodeId) -> Option<&TreeNode> {
        let slot = self.nodes.get(id.index)?;
        if slot.generation == id.generation {
            slot.node.as_ref()
        } else {
            None
        }
    }

    /// Returns a mutable reference to a node if `id` is live in this tree.
    pub fn node_mut(&mut self, id: TreeNodeId) -> Option<&mut TreeNode> {
        let slot = self.nodes.get_mut(id.index)?;
        if slot.generation == id.generation {
            slot.node.as_mut()
        } else {
            None
        }
    }

    /// Returns a checked immutable reference to a node, or [`VlcError::NotFound`].
    pub fn try_node(&self, id: TreeNodeId) -> VlcResult<&TreeNode> {
        self.node(id)
            .ok_or_else(|| VlcError::NotFound(format!("stale or invalid TreeNodeId {:?}", id)))
    }

    /// Returns a checked mutable reference to a node, or [`VlcError::NotFound`].
    pub fn try_node_mut(&mut self, id: TreeNodeId) -> VlcResult<&mut TreeNode> {
        self.node_mut(id)
            .ok_or_else(|| VlcError::NotFound(format!("stale or invalid TreeNodeId {:?}", id)))
    }

    /// Returns the number of direct children of the root node (`VarTree::size()`).
    pub fn size(&self) -> usize {
        self.node(self.root).map_or(0, |r| r.children.len())
    }

    /// Returns `true` if flat mode is enabled (`isFlat()`).
    pub const fn is_flat(&self) -> bool {
        self.flat
    }

    /// Sets flat mode (`setFlat()`).
    pub fn set_flat(&mut self, val: bool) {
        self.flat = val;
    }

    /// Returns `true` while `set_slider_from_item` is updating the position variable.
    pub const fn is_dont_move(&self) -> bool {
        self.dont_move
    }

    /// Returns a reference to the position variable (`getPositionVar()`).
    pub const fn position_var(&self) -> &VarPercent {
        &self.position
    }

    /// Sets the position variable and triggers `on_update()` if the value changed.
    pub fn set_position(&mut self, percentage: f32) {
        if self.position.set(percentage) {
            self.on_update();
        }
    }

    /// Registers a callback invoked on `onUpdateSlider()`.
    pub fn set_slider_update_callback(&mut self, cb: Option<SliderUpdateCallback>) {
        self.on_slider_update = cb;
    }

    /// Returns the total number of `onUpdateSlider()` invocations observed.
    pub const fn slider_update_count(&self) -> u64 {
        self.slider_update_count
    }

    /// Returns the `dont_move` state seen during the most recent `onUpdateSlider()`.
    pub const fn last_slider_update_dont_move(&self) -> bool {
        self.last_slider_update_dont_move
    }

    /// Sets the root node's media item (`setMedia()`).
    pub fn set_media(&mut self, media: Option<Arc<MediaItem>>) {
        if let Some(root) = self.node_mut(self.root) {
            root.set_media(media);
        }
    }

    /// Sets a specific node's media item (`setMedia()`).
    pub fn set_node_media(
        &mut self,
        id: TreeNodeId,
        media: Option<Arc<MediaItem>>,
    ) -> VlcResult<()> {
        self.try_node_mut(id)?.set_media(media);
        Ok(())
    }

    fn alloc_node(
        &mut self,
        parent: TreeNodeId,
        media: Option<Arc<MediaItem>>,
        text: Option<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> TreeNodeId {
        let generation = self.next_generation;
        self.next_generation += 1;

        if let Some(index) = self.free_indices.pop() {
            let id = TreeNodeId { index, generation };
            self.nodes[index] = ArenaSlot {
                generation,
                node: Some(TreeNode {
                    id,
                    parent: Some(parent),
                    children: Vec::new(),
                    media,
                    text,
                    readonly,
                    selected,
                    playing,
                    expanded,
                }),
            };
            id
        } else {
            let index = self.nodes.len();
            let id = TreeNodeId { index, generation };
            self.nodes.push(ArenaSlot {
                generation,
                node: Some(TreeNode {
                    id,
                    parent: Some(parent),
                    children: Vec::new(),
                    media,
                    text,
                    readonly,
                    selected,
                    playing,
                    expanded,
                }),
            });
            id
        }
    }

    fn free_subtree(&mut self, root_id: TreeNodeId) {
        let mut stack = vec![root_id];
        while let Some(id) = stack.pop() {
            if let Some(slot) = self.nodes.get_mut(id.index) {
                if slot.generation == id.generation {
                    if let Some(node) = slot.node.take() {
                        stack.extend(node.children);
                        // Bump generation so stale handles can never match this slot.
                        slot.generation = self.next_generation;
                        self.next_generation += 1;
                        if id != self.root {
                            self.free_indices.push(id.index);
                        }
                    }
                }
            }
        }
    }

    /// Adds a child directly under the root node (`VarTree::add()`).
    ///
    /// `pos == -1` (or any negative value) appends at the end; non-negative
    /// values insert at `min(pos as usize, children.len())`.
    pub fn add(
        &mut self,
        media: Option<Arc<MediaItem>>,
        text: Option<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: isize,
    ) -> TreeNodeId {
        self.add_to(
            self.root, media, text, selected, playing, expanded, readonly, pos,
        )
        .expect("root node is always present in VarTree")
    }

    /// Adds a child under `parent_id` (`VarTree::add()` on a subtree node).
    #[allow(clippy::too_many_arguments)]
    pub fn add_to(
        &mut self,
        parent_id: TreeNodeId,
        media: Option<Arc<MediaItem>>,
        text: Option<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
        pos: isize,
    ) -> VlcResult<TreeNodeId> {
        let child_len = self.try_node(parent_id)?.children.len();
        let insert_idx = if pos < 0 {
            child_len
        } else {
            (pos as usize).min(child_len)
        };
        let child_id = self.alloc_node(
            parent_id, media, text, selected, playing, expanded, readonly,
        );
        if let Some(parent) = self.node_mut(parent_id) {
            parent.children.insert(insert_idx, child_id);
        }
        Ok(child_id)
    }

    /// Removes all selected direct children of the root node (`delSelected()`).
    pub fn del_selected(&mut self) {
        let _ = self.del_selected_in(self.root);
    }

    /// Removes all selected direct children of `parent_id`.
    pub fn del_selected_in(&mut self, parent_id: TreeNodeId) -> VlcResult<()> {
        let children = self.try_node(parent_id)?.children.clone();
        let mut kept = Vec::with_capacity(children.len());
        let mut removed = Vec::new();
        for cid in children {
            if self.node(cid).is_some_and(|n| n.selected) {
                removed.push(cid);
            } else {
                kept.push(cid);
            }
        }
        if let Some(parent) = self.node_mut(parent_id) {
            parent.children = kept;
        }
        for cid in removed {
            self.free_subtree(cid);
        }
        Ok(())
    }

    /// Removes all children of the root node (`clear()`).
    pub fn clear(&mut self) {
        let _ = self.clear_node(self.root);
    }

    /// Removes all children of `parent_id`.
    pub fn clear_node(&mut self, parent_id: TreeNodeId) -> VlcResult<()> {
        let children = {
            let parent = self.try_node_mut(parent_id)?;
            std::mem::take(&mut parent.children)
        };
        for cid in children {
            self.free_subtree(cid);
        }
        Ok(())
    }

    /// Removes a specific node (and its subtree) from its parent (`removeChild()`).
    pub fn remove_child(&mut self, child_id: TreeNodeId) -> VlcResult<()> {
        if child_id == self.root {
            return Err(VlcError::InvalidArg("cannot remove root node".into()));
        }
        let parent_id = self.try_node(child_id)?.parent;
        if let Some(pid) = parent_id {
            if let Some(parent) = self.node_mut(pid) {
                parent.children.retain(|&c| c != child_id);
            }
        }
        self.free_subtree(child_id);
        Ok(())
    }

    /// Returns the 0-based position of `id` among its parent's children, or `None` for root (`getIndex()` on node).
    pub fn index_in_parent(&self, id: TreeNodeId) -> Option<usize> {
        let parent_id = self.node(id)?.parent?;
        let parent = self.node(parent_id)?;
        parent.children.iter().position(|&c| c == id)
    }

    /// Returns the depth of `id`, where the root node has depth `0` (`depth()`).
    pub fn depth(&self, id: TreeNodeId) -> usize {
        let mut depth = 0usize;
        let mut cur = id;
        while let Some(parent_id) = self.node(cur).and_then(|n| n.parent) {
            depth += 1;
            cur = parent_id;
        }
        depth
    }

    /// Returns the next sibling of `id`, or if it is the last child, its next uncle (`getNextSiblingOrUncle()`).
    pub fn get_next_sibling_or_uncle(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let parent_id = self.node(id)?.parent?;
        let parent = self.node(parent_id)?;
        let idx = parent.children.iter().position(|&c| c == id)?;
        if idx + 1 < parent.children.len() {
            Some(parent.children[idx + 1])
        } else {
            self.next_uncle(id)
        }
    }

    /// Returns the previous sibling of `id`, or if it is the first child, its previous uncle (`getPrevSiblingOrUncle()`).
    pub fn get_prev_sibling_or_uncle(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let parent_id = self.node(id)?.parent?;
        let parent = self.node(parent_id)?;
        let idx = parent.children.iter().position(|&c| c == id)?;
        if idx > 0 {
            Some(parent.children[idx - 1])
        } else {
            self.prev_uncle(id)
        }
    }

    /// Finds the next sibling of the nearest ancestor that has one (`next_uncle()`).
    pub fn next_uncle(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let mut cur_parent = self.node(id)?.parent;
        while let Some(p_id) = cur_parent {
            let gp_id = self.node(p_id)?.parent?;
            let gp = self.node(gp_id)?;
            let idx = gp.children.iter().position(|&c| c == p_id)?;
            if idx + 1 < gp.children.len() {
                return Some(gp.children[idx + 1]);
            }
            cur_parent = Some(gp_id);
        }
        None
    }

    /// Finds the previous sibling of the nearest ancestor that has one (`prev_uncle()`).
    pub fn prev_uncle(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let mut cur_parent = self.node(id)?.parent;
        while let Some(p_id) = cur_parent {
            let gp_id = self.node(p_id)?.parent?;
            let gp = self.node(gp_id)?;
            let idx = gp.children.iter().position(|&c| c == p_id)?;
            if idx > 0 {
                return Some(gp.children[idx - 1]);
            }
            cur_parent = Some(gp_id);
        }
        None
    }

    /// Counts visible items under the root node (`visibleItems()`).
    pub fn visible_items(&self) -> usize {
        self.visible_items_of(self.root)
    }

    /// Counts visible items under `id` (`visibleItems()`).
    pub fn visible_items_of(&self, id: TreeNodeId) -> usize {
        let Some(start) = self.node(id) else {
            return 0;
        };
        let mut count = start.children.len();
        let mut stack: Vec<TreeNodeId> = start.children.iter().copied().collect();
        while let Some(cid) = stack.pop() {
            if let Some(child) = self.node(cid) {
                if child.expanded {
                    count += child.children.len();
                    stack.extend(child.children.iter().copied());
                }
            }
        }
        count
    }

    /// Counts leaves under the root node (`countLeafs()`).
    pub fn count_leafs(&self) -> usize {
        self.count_leafs_of(self.root)
    }

    /// Counts leaves under `id` (`countLeafs()`). Returns `1` when `id` has no children.
    pub fn count_leafs_of(&self, id: TreeNodeId) -> usize {
        let Some(start) = self.node(id) else {
            return 0;
        };
        if start.children.is_empty() {
            return 1;
        }
        let mut count = 0usize;
        let mut stack: Vec<TreeNodeId> = start.children.iter().copied().collect();
        while let Some(cid) = stack.pop() {
            if let Some(child) = self.node(cid) {
                if child.children.is_empty() {
                    count += 1;
                } else {
                    stack.extend(child.children.iter().copied());
                }
            }
        }
        count
    }

    /// Returns the 1-based `n`-th visible item under the root (`getVisibleItem(int n)`).
    pub fn get_visible_item(&self, n: isize) -> Option<TreeNodeId> {
        self.get_visible_item_of(self.root, n)
    }

    /// Returns the 1-based `n`-th visible item under `id`.
    pub fn get_visible_item_of(&self, id: TreeNodeId, mut n: isize) -> Option<TreeNodeId> {
        let mut cur_parent = id;
        'outer: loop {
            let children = &self.node(cur_parent)?.children;
            for &child_id in children {
                n -= 1;
                if n <= 0 {
                    return Some(child_id);
                }
                let child = self.node(child_id)?;
                if child.expanded {
                    let vis = self.visible_items_of(child_id) as isize;
                    let rem = n - vis;
                    if rem <= 0 {
                        cur_parent = child_id;
                        continue 'outer;
                    }
                    n = rem;
                }
            }
            return None;
        }
    }

    /// Returns the 1-based `n`-th leaf under the root (`getLeaf(int n)`).
    pub fn get_leaf(&self, n: isize) -> Option<TreeNodeId> {
        self.get_leaf_of(self.root, n)
    }

    /// Returns the 1-based `n`-th leaf under `id`.
    pub fn get_leaf_of(&self, id: TreeNodeId, mut n: isize) -> Option<TreeNodeId> {
        let mut cur_parent = id;
        'outer: loop {
            let children = &self.node(cur_parent)?.children;
            for &child_id in children {
                let child = self.node(child_id)?;
                if !child.children.is_empty() {
                    let leafs = self.count_leafs_of(child_id) as isize;
                    let rem = n - leafs;
                    if rem <= 0 {
                        cur_parent = child_id;
                        continue 'outer;
                    }
                    n = rem;
                } else {
                    n -= 1;
                    if n <= 0 {
                        return Some(child_id);
                    }
                }
            }
            return None;
        }
    }

    /// Given a visible item `id`, returns the next visible item (`getNextVisibleItem()`).
    pub fn get_next_visible_item(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let node = self.node(id)?;
        if node.expanded && !node.children.is_empty() {
            Some(node.children[0])
        } else {
            self.get_next_sibling_or_uncle(id)
        }
    }

    /// Given a visible item (or `None` for `end()`), returns the previous visible item (`getPrevVisibleItem()`).
    pub fn get_prev_visible_item(&self, item: Option<TreeNodeId>) -> Option<TreeNodeId> {
        let root_children = &self.node(self.root)?.children;
        let first_root_child = *root_children.first()?;

        let Some(id) = item else {
            // `it == root()->m_children.end()`: step back to the last visible descendant.
            let mut cur = *root_children.last()?;
            while let Some(node) = self.node(cur) {
                if node.expanded && !node.children.is_empty() {
                    cur = *node.children.last()?;
                } else {
                    break;
                }
            }
            return Some(cur);
        };

        if id == first_root_child {
            return Some(id);
        }

        let parent_id = self.node(id)?.parent?;
        let parent = self.node(parent_id)?;
        let idx = parent.children.iter().position(|&c| c == id)?;
        if idx == 0 {
            Some(parent_id)
        } else {
            let mut cur = parent.children[idx - 1];
            while let Some(node) = self.node(cur) {
                if node.expanded && !node.children.is_empty() {
                    cur = *node.children.last()?;
                } else {
                    break;
                }
            }
            Some(cur)
        }
    }

    /// Given an item `id`, returns the next item in pre-order regardless of expansion (`getNextItem()`).
    pub fn get_next_item(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let node = self.node(id)?;
        if !node.children.is_empty() {
            Some(node.children[0])
        } else {
            self.get_next_sibling_or_uncle(id)
        }
    }

    /// Given an item (or `None` for `end()`), returns the previous item in pre-order (`getPrevItem()`).
    pub fn get_prev_item(&self, item: Option<TreeNodeId>) -> Option<TreeNodeId> {
        let root_children = &self.node(self.root)?.children;
        let first_root_child = *root_children.first()?;

        let Some(id) = item else {
            let mut cur = *root_children.last()?;
            while let Some(node) = self.node(cur) {
                if !node.children.is_empty() {
                    cur = *node.children.last()?;
                } else {
                    break;
                }
            }
            return Some(cur);
        };

        if id == first_root_child {
            return Some(id);
        }

        let parent_id = self.node(id)?.parent?;
        let parent = self.node(parent_id)?;
        let idx = parent.children.iter().position(|&c| c == id)?;
        if idx == 0 {
            Some(parent_id)
        } else {
            let mut cur = parent.children[idx - 1];
            while let Some(node) = self.node(cur) {
                if !node.children.is_empty() {
                    cur = *node.children.last()?;
                } else {
                    break;
                }
            }
            Some(cur)
        }
    }

    /// Given an item `id`, returns the next leaf in the tree (`getNextLeaf()`).
    pub fn get_next_leaf(&self, mut id: TreeNodeId) -> Option<TreeNodeId> {
        loop {
            id = self.get_next_item(id)?;
            if self.node(id)?.children.is_empty() {
                return Some(id);
            }
        }
    }

    /// Given an item `id`, returns the previous leaf in the tree (`getPrevLeaf()`).
    pub fn get_prev_leaf(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let mut cur = self.get_prev_sibling_or_uncle(id)?;
        while let Some(node) = self.node(cur) {
            if !node.children.is_empty() {
                cur = *node.children.last()?;
            } else {
                break;
            }
        }
        Some(cur)
    }

    /// Same as [`VarTree::get_prev_leaf`], but accepts `None` (`end()`) to yield the final leaf.
    pub fn get_prev_leaf_or_end(&self, item: Option<TreeNodeId>) -> Option<TreeNodeId> {
        match item {
            Some(id) => self.get_prev_leaf(id),
            None => {
                let mut cur = *self.node(self.root)?.children.last()?;
                while let Some(node) = self.node(cur) {
                    if !node.children.is_empty() {
                        cur = *node.children.last()?;
                    } else {
                        break;
                    }
                }
                Some(cur)
            }
        }
    }

    /// Returns the parent node of `id`, or `None` if `id` is a top-level child of root (`getParent()`).
    pub fn get_parent(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let parent_id = self.node(id)?.parent?;
        if parent_id == self.root {
            None
        } else {
            Some(parent_id)
        }
    }

    /// Expands all non-root ancestors of `id` without modifying `id` itself (`ensureExpanded()`).
    pub fn ensure_expanded(&mut self, id: TreeNodeId) {
        let mut cur = self.node(id).and_then(|n| n.parent);
        while let Some(p_id) = cur {
            if p_id == self.root {
                break;
            }
            let next_parent = self.node(p_id).and_then(|n| n.parent);
            if let Some(node) = self.node_mut(p_id) {
                node.expanded = true;
            }
            cur = next_parent;
        }
    }

    /// Returns the first leaf in the tree (`firstLeaf()`).
    pub fn first_leaf(&self) -> Option<TreeNodeId> {
        let first = *self.node(self.root)?.children.first()?;
        if !self.node(first)?.children.is_empty() {
            self.get_next_leaf(first)
        } else {
            Some(first)
        }
    }

    /// Returns the 0-based visible (or flat leaf) index of `item`, or `-1` if not found (`getIndex(const Iterator&)`).
    pub fn get_index(&self, item: TreeNodeId) -> isize {
        let mut index = 0isize;
        let mut cur = if self.flat {
            self.first_leaf()
        } else {
            self.node(self.root).and_then(|r| r.children.first().copied())
        };
        while let Some(id) = cur {
            if id == item {
                return index;
            }
            index += 1;
            cur = if self.flat {
                self.get_next_leaf(id)
            } else {
                self.get_next_visible_item(id)
            };
        }
        -1
    }

    /// Computes the first visible item / leaf matching the current slider `position` (`getItemFromSlider()`).
    pub fn get_item_from_slider(&self) -> Option<TreeNodeId> {
        let percentage = self.position.get() as f64;
        let index_max = if self.flat {
            self.count_leafs() as isize - 1
        } else {
            self.visible_items() as isize - 1
        };
        if index_max < 0 {
            return None;
        }
        let index = ((1.0 - percentage) * (index_max as f64)).round_ties_even() as isize;
        if self.flat {
            self.get_leaf(index + 1)
        } else {
            self.get_visible_item(index + 1)
        }
    }

    /// Updates the slider `position` variable from `item` while guarding `dont_move` (`setSliderFromItem()`).
    pub fn set_slider_from_item(&mut self, item: TreeNodeId) {
        let index_max = if self.flat {
            self.count_leafs() as isize - 1
        } else {
            self.visible_items() as isize - 1
        };
        let index = self.get_index(item);
        if index < 0 {
            return;
        }
        let percentage = if index_max <= 0 {
            1.0
        } else {
            1.0 - (index as f64 / index_max as f64)
        };

        self.dont_move = true;
        if self.position.set(percentage as f32) {
            self.on_update();
        }
        self.dont_move = false;
    }

    /// Observer callback from `VarPercent` (`onUpdate()`).
    pub fn on_update(&mut self) {
        self.on_update_slider();
    }

    /// Virtual hook invoked when the slider position changes (`onUpdateSlider()`).
    pub fn on_update_slider(&mut self) {
        self.slider_update_count += 1;
        self.last_slider_update_dont_move = self.dont_move;
        if let Some(mut cb) = self.on_slider_update.take() {
            cb(self);
            self.on_slider_update = Some(cb);
        }
    }

    /// Recursively clears `selected` across the entire tree (`unselectTree()`).
    pub fn unselect_tree(&mut self) {
        let mut stack = vec![self.root];
        while let Some(id) = stack.pop() {
            if let Some(node) = self.node_mut(id) {
                node.selected = false;
                stack.extend(node.children.iter().copied());
            }
        }
    }

    /// Returns a visible-item cursor at the 0-based `index` (`getItem(int index)`).
    pub fn get_item(&self, index: isize) -> IteratorVisible<'_> {
        let cur = if self.flat {
            self.get_leaf(index + 1)
        } else {
            self.get_visible_item(index + 1)
        };
        IteratorVisible {
            tree: self,
            current: cur,
        }
    }

    /// Returns a visible-item cursor positioned at the beginning (`begin()`).
    pub fn begin(&self) -> IteratorVisible<'_> {
        let cur = if self.flat {
            self.first_leaf()
        } else {
            self.node(self.root).and_then(|r| r.children.first().copied())
        };
        IteratorVisible {
            tree: self,
            current: cur,
        }
    }

    /// Returns a visible-item cursor positioned at the end sentinel (`end()`).
    pub const fn end(&self) -> IteratorVisible<'_> {
        IteratorVisible {
            tree: self,
            current: None,
        }
    }
}

/// Cursor / iterator over visible items (or leaves in flat mode) (`VarTree::IteratorVisible`).
#[derive(Debug, Copy, Clone)]
pub struct IteratorVisible<'a> {
    tree: &'a VarTree,
    current: Option<TreeNodeId>,
}

impl<'a> IteratorVisible<'a> {
    /// Returns the currently pointed node ID, or `None` if at `end()`.
    pub const fn current(&self) -> Option<TreeNodeId> {
        self.current
    }

    /// Returns `true` if the cursor is at the `end()` sentinel.
    pub const fn is_end(&self) -> bool {
        self.current.is_none()
    }

    /// Returns the currently pointed [`TreeNode`], or `None` if at `end()`.
    pub fn node(&self) -> Option<&'a TreeNode> {
        self.current.and_then(|id| self.tree.node(id))
    }

    /// Advances to the next visible item (or leaf in flat mode) (`operator++()`).
    pub fn step_next(&mut self) -> Option<TreeNodeId> {
        let id = self.current?;
        self.current = if self.tree.is_flat() {
            self.tree.get_next_leaf(id)
        } else {
            self.tree.get_next_visible_item(id)
        };
        self.current
    }

    /// Steps backward to the previous visible item (or leaf in flat mode) (`operator--()`).
    pub fn step_prev(&mut self) -> Option<TreeNodeId> {
        self.current = if self.tree.is_flat() {
            self.tree.get_prev_leaf_or_end(self.current)
        } else {
            self.tree.get_prev_visible_item(self.current)
        };
        self.current
    }

    /// Returns a cursor to the parent item, or `end()` if at top level (`getParent()`).
    pub fn get_parent(&self) -> Self {
        let parent = self.current.and_then(|id| self.tree.get_parent(id));
        Self {
            tree: self.tree,
            current: parent,
        }
    }
}

impl<'a> Iterator for IteratorVisible<'a> {
    type Item = TreeNodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.current?;
        self.step_next();
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree() -> (VarTree, [TreeNodeId; 6]) {
        let mut tree = VarTree::new();
        // Root -> [A (expanded), B (collapsed), C]
        let a = tree.add(None, Some("A".into()), false, false, true, false, -1);
        let a1 = tree
            .add_to(a, None, Some("A1".into()), false, false, false, false, -1)
            .unwrap();
        let a2 = tree
            .add_to(a, None, Some("A2".into()), false, false, false, false, -1)
            .unwrap();
        let b = tree.add(None, Some("B".into()), false, false, false, false, -1);
        let b1 = tree
            .add_to(b, None, Some("B1".into()), false, false, false, false, -1)
            .unwrap();
        let c = tree.add(None, Some("C".into()), false, false, false, false, -1);
        (tree, [a, a1, a2, b, b1, c])
    }

    #[test]
    fn visible_items_indexing_and_ancestors() {
        let (mut tree, [a, a1, a2, b, b1, c]) = build_sample_tree();
        assert_eq!(tree.get_type(), "tree");
        // Visible: A, A1, A2, B, C (B1 hidden because B is collapsed)
        assert_eq!(tree.visible_items(), 5);
        assert_eq!(tree.get_visible_item(1), Some(a));
        assert_eq!(tree.get_visible_item(2), Some(a1));
        assert_eq!(tree.get_visible_item(3), Some(a2));
        assert_eq!(tree.get_visible_item(4), Some(b));
        assert_eq!(tree.get_visible_item(5), Some(c));
        assert_eq!(tree.get_visible_item(6), None);

        assert_eq!(tree.get_item(2).current(), Some(a2));
        assert_eq!(tree.get_index(a2), 2);
        assert_eq!(tree.get_index(b1), -1);
        assert_eq!(tree.depth(a), 1);
        assert_eq!(tree.depth(a1), 2);
        assert_eq!(tree.get_parent(a), None);
        assert_eq!(tree.get_parent(a1), Some(a));

        // ensure_expanded on b1 expands B without expanding b1 itself
        tree.ensure_expanded(b1);
        assert!(tree.node(b).unwrap().is_expanded());
        assert!(!tree.node(b1).unwrap().is_expanded());
        assert_eq!(tree.visible_items(), 6);
        assert_eq!(tree.get_index(b1), 4);
    }

    #[test]
    fn bidirectional_visible_and_preorder_navigation() {
        let (tree, [a, a1, a2, b, b1, c]) = build_sample_tree();
        let visible_forward: Vec<TreeNodeId> = tree.begin().collect();
        assert_eq!(visible_forward, vec![a, a1, a2, b, c]);

        // Step backwards from end() across visible items
        let mut cursor = tree.end();
        assert_eq!(cursor.step_prev(), Some(c));
        assert_eq!(cursor.step_prev(), Some(b));
        assert_eq!(cursor.step_prev(), Some(a2));
        assert_eq!(cursor.step_prev(), Some(a1));
        assert_eq!(cursor.step_prev(), Some(a));
        // Clamps at first root child
        assert_eq!(cursor.step_prev(), Some(a));

        // Full pre-order traversal ignores collapsed state on B
        assert_eq!(tree.get_next_item(b), Some(b1));
        assert_eq!(tree.get_next_item(b1), Some(c));
        assert_eq!(tree.get_next_item(c), None);
        assert_eq!(tree.get_prev_item(Some(c)), Some(b1));
        assert_eq!(tree.get_prev_item(None), Some(c));
    }

    #[test]
    fn flat_mode_and_leaf_traversal() {
        let (mut tree, [_a, a1, a2, _b, b1, c]) = build_sample_tree();
        assert_eq!(tree.count_leafs(), 4);
        assert_eq!(tree.first_leaf(), Some(a1));
        assert_eq!(tree.get_leaf(1), Some(a1));
        assert_eq!(tree.get_leaf(2), Some(a2));
        assert_eq!(tree.get_leaf(3), Some(b1));
        assert_eq!(tree.get_leaf(4), Some(c));
        assert_eq!(tree.get_leaf(5), None);

        tree.set_flat(true);
        let flat_items: Vec<TreeNodeId> = tree.begin().collect();
        assert_eq!(flat_items, vec![a1, a2, b1, c]);
        assert_eq!(tree.get_index(b1), 2);
        assert_eq!(tree.get_item(3).current(), Some(c));
        assert_eq!(tree.get_prev_leaf(c), Some(b1));
        assert_eq!(tree.get_prev_leaf(a1), None);
    }

    #[test]
    fn slider_position_synchronization_and_dont_move_guard() {
        let (mut tree, [a, _a1, a2, _b, _b1, c]) = build_sample_tree();
        assert!((tree.position_var().get() - 1.0).abs() < 1e-6);
        assert_eq!(tree.get_item_from_slider(), Some(a));

        // 5 visible items -> index_max = 4. Middle item a2 (index 2) -> percentage 0.5
        tree.set_slider_from_item(a2);
        assert!((tree.position_var().get() - 0.5).abs() < 1e-6);
        assert_eq!(tree.slider_update_count(), 1);
        assert!(tree.last_slider_update_dont_move());
        assert!(!tree.is_dont_move());
        assert_eq!(tree.get_item_from_slider(), Some(a2));

        // Bottom of slider (0.0) -> last visible item C
        tree.set_position(-0.5); // clamped to 0.0
        assert_eq!(tree.position_var().get(), 0.0);
        assert!(!tree.last_slider_update_dont_move());
        assert_eq!(tree.get_item_from_slider(), Some(c));
    }

    #[test]
    fn selection_deletion_media_and_clone_semantics() {
        let (mut tree, [a, _a1, _a2, b, b1, c]) = build_sample_tree();
        let media = Arc::new(MediaItem::new(42, "file:///track.flac", "Track"));
        tree.set_node_media(c, Some(Arc::clone(&media))).unwrap();
        assert_eq!(Arc::strong_count(&media), 2);

        tree.set_flat(true);
        let cloned = tree.clone();
        // C++ copy constructor resets flat/dont_move and sets position to 1.0
        assert!(!cloned.is_flat());
        assert!(!cloned.is_dont_move());
        assert!((cloned.position_var().get() - 1.0).abs() < 1e-6);
        assert_eq!(Arc::strong_count(&media), 3);

        tree.node_mut(a).unwrap().set_selected(true);
        tree.node_mut(b1).unwrap().set_selected(true);
        tree.del_selected();
        // Only direct root child `a` was deleted; `b` and `c` remain.
        assert_eq!(tree.size(), 2);
        assert!(tree.node(a).is_none());
        assert!(tree.try_node(a).is_err());
        assert!(tree.node(b).is_some());

        tree.unselect_tree();
        assert!(!tree.node(b1).unwrap().is_selected());

        tree.clear();
        assert_eq!(tree.size(), 0);
        assert_eq!(tree.visible_items(), 0);
        assert_eq!(tree.count_leafs(), 1);
        drop(cloned);
        assert_eq!(Arc::strong_count(&media), 1);
    }
}
