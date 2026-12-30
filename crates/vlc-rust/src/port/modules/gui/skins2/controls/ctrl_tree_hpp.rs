//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_tree.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_tree.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea@videolan.org>, Clément Stenac <zorglub@videolan.org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (matching upstream VLC)

use std::fmt;

use crate::prelude::*;

/// Number of pixels inserted between two tree rows (`LINE_INTERVAL` in `ctrl_tree.cpp`).
pub const LINE_INTERVAL: i32 = 1;

/// Minimum icon column width before padding (`itemImageWidth` base width).
pub const DEFAULT_ITEM_BITMAP_WIDTH: i32 = 5;

/// Horizontal padding added to the icon column width (`itemImageWidth`).
pub const ITEM_BITMAP_PADDING: i32 = 2;

/// Custom RTTI control type identifier returned by `CtrlTree::get_type()`.
pub const CTRL_TREE_TYPE: &str = "tree";

/// 2D integer rectangle used for clipping and control bounds (`rect` in skins2).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Computes the intersection of two rectangles, returning `None` if empty.
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        let x1 = a.x.max(b.x);
        let y1 = a.y.max(b.y);
        let x2 = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let y2 = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
        if x2 > x1 && y2 > y1 {
            Some(Self::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }
}

/// Control position and dimensions within a `GenericLayout` (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinPosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinPosition {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }

    pub const fn get_width(&self) -> i32 {
        self.width
    }

    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Boolean variable for control visibility and flat-mode flags (`VarBool`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VarBool {
    value: bool,
}

impl VarBool {
    pub const fn new(value: bool) -> Self {
        Self { value }
    }

    pub const fn get(&self) -> bool {
        self.value
    }

    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Percentage variable clamped to `[0.0, 1.0]` with scroll step support (`VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f64,
    step: f64,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self {
            value: 1.0,
            step: 1.0,
        }
    }
}

impl VarPercent {
    pub fn new(value: f64) -> Self {
        let mut v = Self::default();
        v.set(value);
        v
    }

    pub fn get(&self) -> f64 {
        self.value
    }

    pub fn set(&mut self, value: f64) {
        if value.is_nan() {
            return;
        }
        self.value = value.clamp(0.0, 1.0);
    }

    pub fn get_step(&self) -> f64 {
        self.step
    }

    pub fn set_step(&mut self, step: f64) {
        if step.is_nan() {
            return;
        }
        self.step = step.max(0.0);
    }

    /// Adjusts the percentage by `nb_steps * step` (`VarPercent::increment`).
    pub fn increment(&mut self, nb_steps: i32) {
        let next = self.value + (nb_steps as f64) * self.step;
        self.set(next);
    }
}

/// Bitmap image surface (`GenericBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericBitmap {
    pub width: i32,
    pub height: i32,
    pub label: Option<String>,
}

impl GenericBitmap {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            label: None,
        }
    }

    pub fn with_label(width: i32, height: i32, label: impl Into<String>) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            label: Some(label.into()),
        }
    }

    pub const fn get_width(&self) -> i32 {
        self.width
    }

    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Font abstraction used to measure and render tree entries (`GenericFont`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericFont {
    pub size: i32,
}

impl Default for GenericFont {
    fn default() -> Self {
        Self { size: 12 }
    }
}

impl GenericFont {
    pub fn new(size: i32) -> Self {
        Self { size: size.max(1) }
    }

    pub const fn get_size(&self) -> i32 {
        self.size
    }

    /// Renders `text` into a `GenericBitmap` constrained to `max_width`.
    pub fn draw_string(&self, text: &str, _color: u32, max_width: i32) -> Option<GenericBitmap> {
        if max_width <= 0 {
            return None;
        }
        let est_width = ((text.chars().count() as i32) * (self.size / 2).max(1)).min(max_width);
        Some(GenericBitmap::with_label(est_width, self.size, text))
    }
}

/// Recorded draw operation on an `OSGraphics` surface.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DrawOp {
    FillRect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: u32,
    },
    DrawBitmap {
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
        label: Option<String>,
    },
    DrawGraphics {
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    },
}

/// Offscreen or window graphics surface (`OSGraphics`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub ops: Vec<DrawOp>,
}

impl OSGraphics {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            ops: Vec::new(),
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u32) {
        self.ops.push(DrawOp::FillRect {
            x,
            y,
            width,
            height,
            color,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        bmp: &GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.ops.push(DrawOp::DrawBitmap {
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            blend,
            label: bmp.label.clone(),
        });
    }

    pub fn draw_graphics(
        &mut self,
        src: &OSGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        let _ = src.width;
        self.ops.push(DrawOp::DrawGraphics {
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
    }
}

/// Stable node handle inside `VarTree` (`None` represents `VarTree::end()`).
pub type TreeNodeId = usize;

/// Iterator over visible (or flat leaf) items in `VarTree` (`VarTree::IteratorVisible`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TreeIterator {
    node: Option<TreeNodeId>,
}

impl TreeIterator {
    pub const fn new(node: Option<TreeNodeId>) -> Self {
        Self { node }
    }

    pub const fn end() -> Self {
        Self { node: None }
    }

    pub const fn node_id(self) -> Option<TreeNodeId> {
        self.node
    }

    pub const fn is_end(self) -> bool {
        self.node.is_none()
    }
}

/// Node stored inside `VarTree`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TreeNode {
    pub id: TreeNodeId,
    pub parent: Option<TreeNodeId>,
    pub children: Vec<TreeNodeId>,
    pub text: Option<String>,
    pub selected: bool,
    pub playing: bool,
    pub expanded: bool,
    pub readonly: bool,
}

/// Change notification kind mirroring `tree_update::type_t` in `var_tree.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TreeUpdateType {
    ItemUpdated,
    ItemInserted,
    ItemDeleted,
    DeletingItem,
    ResetAll,
    SliderChanged,
}

/// Tree modification payload mirroring `tree_update` in `var_tree.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TreeUpdate {
    pub update_type: TreeUpdateType,
    pub it: TreeIterator,
}

impl TreeUpdate {
    pub const fn new(update_type: TreeUpdateType, it: TreeIterator) -> Self {
        Self { update_type, it }
    }
}

/// Hierarchical playlist/tree variable mirroring `VarTree` in `var_tree.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarTree {
    nodes: Vec<Option<TreeNode>>,
    root_children: Vec<TreeNodeId>,
    flat: bool,
    position: VarPercent,
    last_action_id: Option<TreeNodeId>,
}

impl Default for VarTree {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            root_children: Vec::new(),
            flat: false,
            position: VarPercent::default(),
            last_action_id: None,
        }
    }
}

impl VarTree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_type(&self) -> &'static str {
        "tree"
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    pub fn get_position_var(&self) -> &VarPercent {
        &self.position
    }

    pub fn get_position_var_mut(&mut self) -> &mut VarPercent {
        &mut self.position
    }

    /// Adds a node under `parent` (or the root when `parent` is `None`).
    pub fn add(
        &mut self,
        parent: Option<TreeNodeId>,
        text: impl Into<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> TreeIterator {
        let id = self.nodes.len();
        let node = TreeNode {
            id,
            parent,
            children: Vec::new(),
            text: Some(text.into()),
            selected,
            playing,
            expanded,
            readonly,
        };
        self.nodes.push(Some(node));
        if let Some(pid) = parent {
            if let Some(Some(pnode)) = self.nodes.get_mut(pid) {
                pnode.children.push(id);
            } else {
                self.root_children.push(id);
            }
        } else {
            self.root_children.push(id);
        }
        TreeIterator::new(Some(id))
    }

    /// Inserts dropped file paths under `parent` (`Playtree::insertItems`).
    pub fn insert_items(&mut self, parent: Option<TreeNodeId>, files: &[String]) {
        let valid_parent = parent.filter(|&pid| self.get_node(pid).is_some());
        for file in files {
            self.add(valid_parent, file.clone(), false, false, false, false);
        }
    }

    pub fn get_node(&self, id: TreeNodeId) -> Option<&TreeNode> {
        self.nodes.get(id).and_then(|slot| slot.as_ref())
    }

    pub fn get_node_mut(&mut self, id: TreeNodeId) -> Option<&mut TreeNode> {
        self.nodes.get_mut(id).and_then(|slot| slot.as_mut())
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.root_children.clear();
        self.last_action_id = None;
    }

    /// Returns the number of direct children of `id` (or root when `None`).
    pub fn size(&self, id: Option<TreeNodeId>) -> usize {
        match id {
            Some(nid) => self.get_node(nid).map_or(0, |n| n.children.len()),
            None => self.root_children.len(),
        }
    }

    /// Returns depth of `id` where direct children of the root have depth `1` (`VarTree::depth`).
    pub fn depth(&self, id: TreeNodeId) -> i32 {
        let mut depth = 0;
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let Some(node) = self.get_node(nid) else {
                break;
            };
            depth += 1;
            cur = node.parent;
        }
        depth
    }

    /// Clears selection on all nodes (`VarTree::unselectTree`).
    pub fn unselect_tree(&mut self) {
        for slot in &mut self.nodes {
            if let Some(node) = slot {
                node.selected = false;
            }
        }
    }

    /// Removes all selected non-readonly nodes and their subtrees (`VarTree::delSelected`).
    pub fn del_selected(&mut self) {
        let to_delete: Vec<TreeNodeId> = self
            .nodes
            .iter()
            .filter_map(|slot| slot.as_ref())
            .filter(|n| n.selected && !n.readonly)
            .map(|n| n.id)
            .collect();
        for id in to_delete {
            self.remove_subtree(id);
        }
    }

    fn remove_subtree(&mut self, id: TreeNodeId) {
        let Some(node) = self.nodes.get(id).and_then(|s| s.clone()) else {
            return;
        };
        for child_id in node.children {
            self.remove_subtree(child_id);
        }
        if let Some(pid) = node.parent {
            if let Some(Some(parent_node)) = self.nodes.get_mut(pid) {
                parent_node.children.retain(|&c| c != id);
            }
        } else {
            self.root_children.retain(|&c| c != id);
        }
        if let Some(slot) = self.nodes.get_mut(id) {
            *slot = None;
        }
    }

    pub fn end(&self) -> TreeIterator {
        TreeIterator::end()
    }

    pub fn begin(&self) -> TreeIterator {
        if self.flat {
            self.first_leaf()
        } else {
            TreeIterator::new(self.root_children.first().copied())
        }
    }

    fn collect_visible_order(&self) -> Vec<TreeNodeId> {
        let mut out = Vec::new();
        for &cid in &self.root_children {
            self.collect_visible_rec(cid, &mut out);
        }
        out
    }

    fn collect_visible_rec(&self, id: TreeNodeId, out: &mut Vec<TreeNodeId>) {
        let Some(node) = self.get_node(id) else {
            return;
        };
        if self.flat {
            if node.children.is_empty() {
                out.push(id);
            } else {
                for &cid in &node.children {
                    self.collect_visible_rec(cid, out);
                }
            }
        } else {
            out.push(id);
            if node.expanded {
                for &cid in &node.children {
                    self.collect_visible_rec(cid, out);
                }
            }
        }
    }

    pub fn first_leaf(&self) -> TreeIterator {
        let mut out = Vec::new();
        for &cid in &self.root_children {
            self.collect_leafs_rec(cid, &mut out);
            if let Some(&first) = out.first() {
                return TreeIterator::new(Some(first));
            }
        }
        TreeIterator::end()
    }

    fn collect_leafs_rec(&self, id: TreeNodeId, out: &mut Vec<TreeNodeId>) {
        let Some(node) = self.get_node(id) else {
            return;
        };
        if node.children.is_empty() {
            out.push(id);
        } else {
            for &cid in &node.children {
                self.collect_leafs_rec(cid, out);
            }
        }
    }

    pub fn visible_items(&self) -> usize {
        self.collect_visible_order().len()
    }

    pub fn count_leafs(&self) -> usize {
        let mut out = Vec::new();
        for &cid in &self.root_children {
            self.collect_leafs_rec(cid, &mut out);
        }
        out.len()
    }

    pub fn get_item(&self, index: usize) -> TreeIterator {
        let items = self.collect_visible_order();
        TreeIterator::new(items.get(index).copied())
    }

    pub fn get_index(&self, it: TreeIterator) -> isize {
        let Some(target) = it.node_id() else {
            return -1;
        };
        self.collect_visible_order()
            .iter()
            .position(|&id| id == target)
            .map_or(-1, |idx| idx as isize)
    }

    pub fn next_visible(&self, it: TreeIterator) -> TreeIterator {
        let Some(target) = it.node_id() else {
            return TreeIterator::end();
        };
        let items = self.collect_visible_order();
        match items.iter().position(|&id| id == target) {
            Some(idx) if idx + 1 < items.len() => TreeIterator::new(Some(items[idx + 1])),
            _ => TreeIterator::end(),
        }
    }

    pub fn prev_visible(&self, it: TreeIterator) -> TreeIterator {
        let Some(target) = it.node_id() else {
            return TreeIterator::end();
        };
        let items = self.collect_visible_order();
        match items.iter().position(|&id| id == target) {
            Some(idx) if idx > 0 => TreeIterator::new(Some(items[idx - 1])),
            _ => TreeIterator::end(),
        }
    }

    pub fn get_parent(&self, it: TreeIterator) -> TreeIterator {
        let Some(id) = it.node_id() else {
            return TreeIterator::end();
        };
        TreeIterator::new(self.get_node(id).and_then(|n| n.parent))
    }

    /// Expands all ancestors of `it` so that `it` becomes visible (`VarTree::ensureExpanded`).
    pub fn ensure_expanded(&mut self, it: TreeIterator) {
        let mut cur = it.node_id().and_then(|id| self.get_node(id).and_then(|n| n.parent));
        while let Some(pid) = cur {
            let next_parent = if let Some(node) = self.get_node_mut(pid) {
                node.expanded = true;
                node.parent
            } else {
                None
            };
            cur = next_parent;
        }
    }

    /// Updates the slider position so `it` is positioned in view (`VarTree::setSliderFromItem`).
    pub fn set_slider_from_item(&mut self, it: TreeIterator) {
        let idx = self.get_index(it);
        if idx < 0 {
            return;
        }
        let total = if self.flat {
            self.count_leafs()
        } else {
            self.visible_items()
        };
        if total <= 1 {
            self.position.set(1.0);
        } else {
            let pct = 1.0 - (idx as f64) / ((total - 1) as f64);
            self.position.set(pct);
        }
    }

    /// Executes the action associated with `id` (`VarTree::action`).
    pub fn action(&mut self, id: TreeNodeId) -> VlcResult<()> {
        if self.get_node(id).is_none() {
            return Err(VlcError::InvalidArg(format!(
                "tree node id {id} does not exist"
            )));
        }
        self.last_action_id = Some(id);
        Ok(())
    }

    pub fn last_action_id(&self) -> Option<TreeNodeId> {
        self.last_action_id
    }
}

/// Key codes handled by `CtrlTree`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KeyCode {
    Delete,
    PageDown,
    PageUp,
    Up,
    Down,
    Right,
    Left,
    Enter,
    Space,
    Other(i32),
}

/// Mouse button modifier flags for left mouse events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseModifiers {
    pub ctrl: bool,
    pub shift: bool,
}

/// Scroll direction (`EvtScroll::kUp`, `EvtScroll::kDown`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Input event dispatched to skins2 controls (`EvtGeneric`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EvtGeneric {
    KeyDown(KeyCode),
    MouseLeftDown {
        x: i32,
        y: i32,
        modifiers: MouseModifiers,
    },
    MouseLeftDblClick {
        x: i32,
        y: i32,
    },
    Scroll {
        direction: ScrollDirection,
    },
    DragOver {
        x: i32,
        y: i32,
    },
    DragDrop {
        files: Vec<String>,
    },
    DragLeave,
    Other(String),
}

impl EvtGeneric {
    /// Returns the canonical skins2 event string representation.
    pub fn get_as_string(&self) -> String {
        match self {
            Self::KeyDown(_) => "key:down".to_string(),
            Self::MouseLeftDown { modifiers, .. } => match (modifiers.ctrl, modifiers.shift) {
                (true, true) => "mouse:left:down:ctrl,shift".to_string(),
                (true, false) => "mouse:left:down:ctrl".to_string(),
                (false, true) => "mouse:left:down:shift".to_string(),
                (false, false) => "mouse:left:down".to_string(),
            },
            Self::MouseLeftDblClick { .. } => "mouse:left:dblclick".to_string(),
            Self::Scroll { direction } => match direction {
                ScrollDirection::Up => "scroll:up".to_string(),
                ScrollDirection::Down => "scroll:down".to_string(),
            },
            Self::DragOver { .. } => "drag:over".to_string(),
            Self::DragDrop { .. } => "drag:drop".to_string(),
            Self::DragLeave => "drag:leave".to_string(),
            Self::Other(s) => s.clone(),
        }
    }
}

/// Observer notification interface matching `Observer<S, ARG>` in `observer.hpp`.
pub trait Observer<S, Arg> {
    fn on_update(&mut self, subject: &S, arg: &Arg);
}

/// Base control interface mirroring `CtrlGeneric` in `ctrl_generic.hpp`.
pub trait CtrlGeneric {
    fn handle_event(&mut self, event: &EvtGeneric);
    fn mouse_over(&self, x: i32, y: i32) -> bool;
    fn draw(&self, dest: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);
    fn on_resize(&mut self);
    fn is_focusable(&self) -> bool {
        false
    }
    fn is_scrollable(&self) -> bool {
        false
    }
    fn get_type(&self) -> &'static str {
        ""
    }
}

/// Skins2 hierarchical tree control (`CtrlTree` in `ctrl_tree.hpp`).
#[derive(Debug, Clone)]
pub struct CtrlTree {
    /// Tree associated to the control (`m_rTree`).
    tree: VarTree,
    /// Font (`m_rFont`).
    font: GenericFont,
    /// Background bitmap (`m_pBgBitmap`).
    bg_bitmap: Option<GenericBitmap>,
    /// Item (leaf) bitmap (`m_pItemBitmap`).
    item_bitmap: Option<GenericBitmap>,
    /// Open (expanded) node bitmap (`m_pOpenBitmap`).
    open_bitmap: Option<GenericBitmap>,
    /// Closed node bitmap (`m_pClosedBitmap`).
    closed_bitmap: Option<GenericBitmap>,
    /// Scaled background bitmap (`m_pScaledBitmap`).
    scaled_bitmap: Option<GenericBitmap>,
    /// Cached rendered image of the control (`m_pImage`).
    image: Option<OSGraphics>,
    /// Color of normal text (`m_fgColor`).
    fg_color: u32,
    /// Color of the playing item (`m_playColor`).
    play_color: u32,
    /// Background colors used when no background bitmap is given (`m_bgColor1`, `m_bgColor2`).
    bg_color1: u32,
    bg_color2: u32,
    /// Background color of selected items (`m_selColor`).
    sel_color: u32,
    /// First item in the visible area (`m_firstPos`).
    first_pos: TreeIterator,
    /// Iterator to the last clicked item in the tree (`m_lastClicked`).
    last_clicked: TreeIterator,
    /// Iterator to the item currently hovered during drag-and-drop (`m_itOver`).
    it_over: TreeIterator,
    /// Whether the tree should be displayed flattened (`m_flat`).
    flat: bool,
    /// Number of visible lines (`m_capacity`).
    capacity: f32,
    /// Flag for deferred refresh across `DeletingItem` -> `ItemDeleted` (`m_bRefreshOnDelete`).
    refresh_on_delete: bool,
    /// Optional layout position (`CtrlGeneric::m_pPosition`).
    position: Option<SkinPosition>,
    /// Help text (`CtrlGeneric::m_help`).
    help: String,
    /// Optional visibility variable (`CtrlGeneric::m_pVisible`).
    visible: Option<VarBool>,
    /// Count of layout repaint notifications triggered (`notifyLayout`).
    layout_notifications: usize,
    /// Non-control keys forwarded to VLC core dialogs.
    forwarded_keys: Vec<i32>,
}

impl CtrlTree {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mut tree: VarTree,
        font: GenericFont,
        bg_bitmap: Option<GenericBitmap>,
        item_bitmap: Option<GenericBitmap>,
        open_bitmap: Option<GenericBitmap>,
        closed_bitmap: Option<GenericBitmap>,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        help: impl Into<String>,
        visible: Option<VarBool>,
        flat: Option<VarBool>,
    ) -> Self {
        let is_flat = flat.is_some_and(|f| f.get());
        tree.set_flat(is_flat);
        Self {
            tree,
            font,
            bg_bitmap,
            item_bitmap,
            open_bitmap,
            closed_bitmap,
            scaled_bitmap: None,
            image: None,
            fg_color,
            play_color,
            bg_color1,
            bg_color2,
            sel_color,
            first_pos: TreeIterator::end(),
            last_clicked: TreeIterator::end(),
            it_over: TreeIterator::end(),
            flat: is_flat,
            capacity: -1.0,
            refresh_on_delete: false,
            position: None,
            help: help.into(),
            visible,
            layout_notifications: 0,
            forwarded_keys: Vec::new(),
        }
    }

    pub fn tree(&self) -> &VarTree {
        &self.tree
    }

    pub fn tree_mut(&mut self) -> &mut VarTree {
        &mut self.tree
    }

    pub fn help_text(&self) -> &str {
        &self.help
    }

    pub fn is_visible(&self) -> bool {
        self.visible.map_or(true, |v| v.get())
    }

    pub fn set_visible(&mut self, visible: Option<VarBool>) {
        self.visible = visible;
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn capacity(&self) -> f32 {
        self.capacity
    }

    pub fn first_pos(&self) -> TreeIterator {
        self.first_pos
    }

    pub fn last_clicked(&self) -> TreeIterator {
        self.last_clicked
    }

    pub fn it_over(&self) -> TreeIterator {
        self.it_over
    }

    pub fn get_position(&self) -> Option<&SkinPosition> {
        self.position.as_ref()
    }

    pub fn set_position(&mut self, position: SkinPosition) {
        self.position = Some(position);
        self.on_position_change();
    }

    pub fn unset_position(&mut self) {
        self.position = None;
        self.image = None;
    }

    pub fn cached_image(&self) -> Option<&OSGraphics> {
        self.image.as_ref()
    }

    pub fn layout_notifications(&self) -> usize {
        self.layout_notifications
    }

    pub fn forwarded_keys(&self) -> &[i32] {
        &self.forwarded_keys
    }

    fn notify_layout(&mut self) {
        self.layout_notifications = self.layout_notifications.saturating_add(1);
    }

    /// Computes the item's height in pixels (`itemHeight`).
    pub fn item_height(&self) -> i32 {
        let mut h = self.font.get_size();
        if !self.flat {
            if let Some(bmp) = &self.closed_bitmap {
                h = h.max(bmp.get_height());
            }
            if let Some(bmp) = &self.open_bitmap {
                h = h.max(bmp.get_height());
            }
        }
        if let Some(bmp) = &self.item_bitmap {
            h = h.max(bmp.get_height());
        }
        h + LINE_INTERVAL
    }

    /// Computes the width of an item's bitmap column in pixels (`itemImageWidth`).
    pub fn item_image_width(&self) -> i32 {
        let mut bitmap_width = DEFAULT_ITEM_BITMAP_WIDTH;
        if !self.flat {
            if let Some(bmp) = &self.closed_bitmap {
                bitmap_width = bitmap_width.max(bmp.get_width());
            }
            if let Some(bmp) = &self.open_bitmap {
                bitmap_width = bitmap_width.max(bmp.get_width());
            }
        }
        if let Some(bmp) = &self.item_bitmap {
            bitmap_width = bitmap_width.max(bmp.get_width());
        }
        bitmap_width + ITEM_BITMAP_PADDING
    }

    /// Computes the number of lines that can be displayed (`maxItems`).
    pub fn max_items(&self) -> f32 {
        let Some(pos) = self.position else {
            return -1.0;
        };
        let ih = self.item_height();
        if ih <= 0 {
            return -1.0;
        }
        (pos.get_height() as f32) / (ih as f32)
    }

    /// Makes sure an item is visible (`ensureVisible`).
    ///
    /// Returns `true` if it changed the slider/scroll position.
    pub fn ensure_visible(&mut self, it: TreeIterator) -> bool {
        let mut cur = self.first_pos;
        let max = (self.capacity as i32).max(0);
        for _ in 0..max {
            if cur.is_end() {
                break;
            }
            if cur == it {
                return false;
            }
            cur = self.tree.next_visible(cur);
        }

        self.tree.set_slider_from_item(it);
        self.first_pos = self.get_first_from_slider();
        true
    }

    /// Called when the position is set (`onPositionChange`).
    pub fn on_position_change(&mut self) {
        self.capacity = self.max_items();
        self.set_scroll_step();
        self.first_pos = self.get_first_from_slider();
        self.make_image();
    }

    /// Handles a tree modification notification (`onUpdate(Subject<VarTree, tree_update>&, tree_update*)`).
    pub fn on_tree_update(&mut self, arg: &TreeUpdate) {
        match arg.update_type {
            TreeUpdateType::ItemInserted => {
                if self.is_item_visible(arg.it) {
                    self.make_image();
                    self.notify_layout();
                }
                self.set_slider_from_first();
            }
            TreeUpdateType::ItemUpdated => {
                let is_playing = arg
                    .it
                    .node_id()
                    .and_then(|id| self.tree.get_node(id))
                    .is_some_and(|n| n.playing);
                if is_playing {
                    self.tree.ensure_expanded(arg.it);
                    self.ensure_visible(arg.it);
                    self.make_image();
                    self.notify_layout();
                    self.set_slider_from_first();
                } else if self.is_item_visible(arg.it) {
                    self.make_image();
                    self.notify_layout();
                }
            }
            TreeUpdateType::DeletingItem => {
                if self.is_item_visible(arg.it) {
                    self.refresh_on_delete = true;
                }
                if self.first_pos == arg.it {
                    self.first_pos = self.get_nearest_item(arg.it);
                }
                if self.last_clicked == arg.it {
                    let was_selected = arg
                        .it
                        .node_id()
                        .and_then(|id| self.tree.get_node(id))
                        .is_some_and(|n| n.selected);
                    self.last_clicked = self.get_nearest_item(arg.it);
                    if let Some(id) = self.last_clicked.node_id() {
                        if let Some(node) = self.tree.get_node_mut(id) {
                            node.selected = was_selected;
                        }
                    }
                }
            }
            TreeUpdateType::ItemDeleted => {
                if self.refresh_on_delete {
                    self.refresh_on_delete = false;
                    self.make_image();
                    self.notify_layout();
                }
                self.set_slider_from_first();
            }
            TreeUpdateType::ResetAll => {
                self.last_clicked = self.tree.end();
                self.first_pos = self.get_first_from_slider();
                self.make_image();
                self.notify_layout();
                self.set_slider_from_first();
            }
            TreeUpdateType::SliderChanged => {
                let it = self.get_first_from_slider();
                if self.first_pos != it {
                    self.first_pos = it;
                    self.make_image();
                    self.notify_layout();
                }
            }
        }
    }

    fn excess_items(&self) -> i32 {
        let count = if self.flat {
            self.tree.count_leafs()
        } else {
            self.tree.visible_items()
        };
        count as i32 - (self.capacity as i32)
    }

    fn get_first_from_slider(&self) -> TreeIterator {
        let percentage = self.tree.get_position_var().get();
        let excess = self.excess_items();
        let index = if excess > 0 {
            ((1.0 - percentage) * (excess as f64)).round().max(0.0) as usize
        } else {
            0
        };
        self.tree.get_item(index)
    }

    fn set_scroll_step(&mut self) {
        let excess = self.excess_items();
        let pos_var = self.tree.get_position_var_mut();
        if excess > 0 {
            pos_var.set_step(1.0 / (excess as f64));
        } else {
            pos_var.set_step(1.0);
        }
    }

    fn set_slider_from_first(&mut self) {
        let excess = self.excess_items();
        let index = self.tree.get_index(self.first_pos);
        let pos_var = self.tree.get_position_var_mut();
        if excess > 0 {
            pos_var.set(1.0 - (index as f64) / (excess as f64));
            pos_var.set_step(1.0 / (excess as f64));
        } else {
            pos_var.set(1.0);
            pos_var.set_step(1.0);
        }
    }

    fn find_item_at_pos(&self, pos: i32) -> TreeIterator {
        if pos < 0 {
            return self.tree.end();
        }
        let mut it = self.first_pos;
        let mut rem = pos;
        while !it.is_end() && rem != 0 {
            it = self.tree.next_visible(it);
            rem -= 1;
        }
        it
    }

    fn get_nearest_item(&self, item: TreeIterator) -> TreeIterator {
        let prev = self.tree.prev_visible(item);
        if !prev.is_end() && prev != item {
            return prev;
        }
        self.tree.next_visible(item)
    }

    fn is_item_visible(&self, it_ref: TreeIterator) -> bool {
        if it_ref.is_end() {
            return false;
        }
        let mut it = self.first_pos;
        if it.is_end() {
            return true;
        }
        let mut max = (self.capacity as i32).max(0);
        if (max as f32) < self.capacity {
            max += 1;
        }
        for _ in 0..max {
            if it.is_end() {
                break;
            }
            if it == it_ref {
                return true;
            }
            it = self.tree.next_visible(it);
        }
        false
    }

    /// Draws the image of the control into the cached offscreen surface (`makeImage`).
    pub fn make_image(&mut self) {
        self.image = None;
        let Some(pos) = self.position else {
            return;
        };
        let width = pos.get_width();
        let height = pos.get_height();
        if width <= 0 || height <= 0 {
            return;
        }

        let i_item_height = self.item_height();
        let mut graphics = OSGraphics::new(width, height);
        let mut it = self.first_pos;

        if let Some(bg_bmp) = &self.bg_bitmap {
            let needs_rescale = self
                .scaled_bitmap
                .as_ref()
                .is_none_or(|s| s.get_width() != width || s.get_height() != height);
            if needs_rescale {
                self.scaled_bitmap = Some(GenericBitmap::with_label(
                    width,
                    height,
                    bg_bmp.label.clone().unwrap_or_default(),
                ));
            }
            if let Some(scaled) = &self.scaled_bitmap {
                graphics.draw_bitmap(scaled, 0, 0, 0, 0, width, height, false);
            }
            let mut y_pos = 0;
            while y_pos < height && !it.is_end() {
                let selected = it
                    .node_id()
                    .and_then(|id| self.tree.get_node(id))
                    .is_some_and(|n| n.selected);
                if selected {
                    let rect_height = i_item_height.min(height - y_pos);
                    graphics.fill_rect(0, y_pos, width, rect_height, self.sel_color);
                }
                y_pos += i_item_height;
                it = self.tree.next_visible(it);
            }
        } else {
            let mut bg_color = self.bg_color1;
            graphics.fill_rect(0, 0, width, height, bg_color);
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = i_item_height.min(height - y_pos);
                if it.is_end() {
                    graphics.fill_rect(0, y_pos, width, rect_height, bg_color);
                } else {
                    let selected = it
                        .node_id()
                        .and_then(|id| self.tree.get_node(id))
                        .is_some_and(|n| n.selected);
                    let color = if selected { self.sel_color } else { bg_color };
                    graphics.fill_rect(0, y_pos, width, rect_height, color);
                    it = self.tree.next_visible(it);
                }
                bg_color = if bg_color == self.bg_color1 {
                    self.bg_color2
                } else {
                    self.bg_color1
                };
                y_pos += i_item_height;
            }
        }

        let bitmap_width = self.item_image_width();
        it = self.first_pos;
        let mut y_pos = 0;
        while y_pos < height && !it.is_end() {
            let Some(node_id) = it.node_id() else {
                break;
            };
            let Some(node) = self.tree.get_node(node_id) else {
                break;
            };
            if let Some(text_str) = &node.text {
                let color = if node.playing {
                    self.play_color
                } else {
                    self.fg_color
                };
                let depth = if self.flat { 1 } else { self.tree.depth(node_id) };
                let Some(text_bmp) =
                    self.font
                        .draw_string(text_str, color, width - bitmap_width * depth)
                else {
                    return;
                };

                let cur_bitmap = if !node.children.is_empty() {
                    if node.expanded {
                        self.open_bitmap.as_ref()
                    } else {
                        self.closed_bitmap.as_ref()
                    }
                } else {
                    self.item_bitmap.as_ref()
                };

                if let Some(bmp) = cur_bitmap {
                    let y_pos2 = y_pos + (i_item_height - bmp.get_height() + 1) / 2;
                    if y_pos2 >= height {
                        break;
                    }
                    graphics.draw_bitmap(
                        bmp,
                        0,
                        0,
                        bitmap_width * (depth - 1),
                        y_pos2,
                        bmp.get_width(),
                        bmp.get_height().min(height - y_pos2),
                        true,
                    );
                }

                y_pos += i_item_height - text_bmp.get_height();
                if y_pos >= height {
                    break;
                }

                let mut y_src = 0;
                if y_pos < 0 {
                    y_src = -y_pos;
                    y_pos = 0;
                }
                let line_height = (text_bmp.get_height() - y_src).min(height - y_pos);
                graphics.draw_bitmap(
                    &text_bmp,
                    0,
                    y_src,
                    bitmap_width * depth,
                    y_pos,
                    text_bmp.get_width(),
                    line_height,
                    true,
                );
                y_pos += text_bmp.get_height() - y_src;

                if it == self.it_over {
                    graphics.fill_rect(
                        bitmap_width * (depth - 1),
                        y_pos - 2,
                        bitmap_width + text_bmp.get_width(),
                        (line_height / 5).max(3),
                        self.sel_color,
                    );
                }
            }
            it = self.tree.next_visible(it);
        }

        self.image = Some(graphics);
    }

    fn step_up(&mut self) -> (bool, bool, TreeIterator) {
        self.tree.unselect_tree();
        if !self.last_clicked.is_end() {
            let prev = self.tree.prev_visible(self.last_clicked);
            self.last_clicked = prev;
            if let Some(id) = prev.node_id() {
                if let Some(node) = self.tree.get_node_mut(id) {
                    node.selected = true;
                }
            }
        }
        if self.last_clicked.is_end() {
            self.last_clicked = self.first_pos;
            if let Some(id) = self.last_clicked.node_id() {
                if let Some(node) = self.tree.get_node_mut(id) {
                    node.selected = true;
                }
            }
        }
        (true, true, self.last_clicked)
    }

    fn step_down(&mut self) -> (bool, bool, TreeIterator) {
        self.tree.unselect_tree();
        if !self.last_clicked.is_end() {
            let it_old = self.last_clicked;
            let next = self.tree.next_visible(self.last_clicked);
            if !next.is_end() {
                self.last_clicked = next;
                if let Some(id) = next.node_id() {
                    if let Some(node) = self.tree.get_node_mut(id) {
                        node.selected = true;
                    }
                }
            } else {
                if let Some(id) = it_old.node_id() {
                    if let Some(node) = self.tree.get_node_mut(id) {
                        node.selected = true;
                    }
                }
                self.last_clicked = it_old;
            }
        } else {
            self.last_clicked = self.first_pos;
            if let Some(id) = self.last_clicked.node_id() {
                if let Some(node) = self.tree.get_node_mut(id) {
                    node.selected = true;
                }
            }
        }
        (true, true, self.last_clicked)
    }

    fn apply_range_selection(&mut self, it_clicked: TreeIterator, preserve_existing: bool) {
        let mut select = false;
        let mut it = self.first_pos;
        while !it.is_end() {
            let mut next_select = select;
            if it == it_clicked || it == self.last_clicked {
                if select {
                    next_select = false;
                } else {
                    select = true;
                    if it_clicked != self.last_clicked {
                        next_select = true;
                    }
                }
            }
            if let Some(id) = it.node_id() {
                if let Some(node) = self.tree.get_node_mut(id) {
                    node.selected = if preserve_existing {
                        node.selected || select
                    } else {
                        select
                    };
                }
            }
            select = next_select;
            it = self.tree.next_visible(it);
        }
    }
}

impl CtrlGeneric for CtrlTree {
    fn handle_event(&mut self, event: &EvtGeneric) {
        let mut need_show = false;
        let mut need_refresh = false;
        let mut to_show = self.first_pos;

        match event {
            EvtGeneric::KeyDown(key) => match *key {
                KeyCode::Delete => {
                    self.tree.del_selected();
                }
                KeyCode::PageDown => {
                    let num_steps = (self.capacity as i32) / 2;
                    self.tree.get_position_var_mut().increment(-num_steps);
                }
                KeyCode::PageUp => {
                    let num_steps = (self.capacity as i32) / 2;
                    self.tree.get_position_var_mut().increment(num_steps);
                }
                KeyCode::Up => {
                    (need_refresh, need_show, to_show) = self.step_up();
                }
                KeyCode::Down => {
                    (need_refresh, need_show, to_show) = self.step_down();
                }
                KeyCode::Right => {
                    if let Some(id) = self.last_clicked.node_id() {
                        let should_expand = self
                            .tree
                            .get_node(id)
                            .is_some_and(|n| !self.flat && !n.expanded && !n.children.is_empty());
                        if should_expand {
                            if let Some(node) = self.tree.get_node_mut(id) {
                                node.expanded = true;
                            }
                            need_refresh = true;
                        } else {
                            (need_refresh, need_show, to_show) = self.step_down();
                        }
                    }
                }
                KeyCode::Left => {
                    if let Some(id) = self.last_clicked.node_id() {
                        if self.flat {
                            (need_refresh, need_show, to_show) = self.step_up();
                        } else {
                            let is_expanded =
                                self.tree.get_node(id).is_some_and(|n| n.expanded);
                            if is_expanded {
                                if let Some(node) = self.tree.get_node_mut(id) {
                                    node.expanded = false;
                                }
                                need_refresh = true;
                            } else {
                                let it_parent = self.tree.get_parent(self.last_clicked);
                                if let Some(pid) = it_parent.node_id() {
                                    if let Some(node) = self.tree.get_node_mut(id) {
                                        node.selected = false;
                                    }
                                    self.last_clicked = it_parent;
                                    if let Some(pnode) = self.tree.get_node_mut(pid) {
                                        pnode.selected = true;
                                    }
                                    need_refresh = true;
                                    need_show = true;
                                    to_show = self.last_clicked;
                                }
                            }
                        }
                    }
                }
                KeyCode::Enter | KeyCode::Space => {
                    if let Some(id) = self.last_clicked.node_id() {
                        let _ = self.tree.action(id);
                    }
                }
                KeyCode::Other(code) => {
                    self.forwarded_keys.push(code);
                }
            },
            EvtGeneric::MouseLeftDown { x, y, modifiers } => {
                let Some(pos) = self.position else {
                    return;
                };
                let ih = self.item_height();
                if ih <= 0 {
                    return;
                }
                let x_pos = *x - pos.get_left();
                let y_pos = (*y - pos.get_top()) / ih;
                let it_clicked = self.find_item_at_pos(y_pos);
                if let Some(clicked_id) = it_clicked.node_id() {
                    match (modifiers.ctrl, modifiers.shift) {
                        (true, true) => {
                            self.apply_range_selection(it_clicked, true);
                            need_refresh = true;
                        }
                        (true, false) => {
                            if let Some(node) = self.tree.get_node_mut(clicked_id) {
                                node.selected = !node.selected;
                            }
                            self.last_clicked = it_clicked;
                            need_refresh = true;
                        }
                        (false, true) => {
                            self.apply_range_selection(it_clicked, false);
                            need_refresh = true;
                        }
                        (false, false) => {
                            let img_w = self.item_image_width();
                            let depth = self.tree.depth(clicked_id);
                            let has_children = self
                                .tree
                                .get_node(clicked_id)
                                .is_some_and(|n| !n.children.is_empty());
                            if !self.flat
                                && has_children
                                && x_pos > (depth - 1) * img_w
                                && x_pos < depth * img_w
                            {
                                if let Some(node) = self.tree.get_node_mut(clicked_id) {
                                    node.expanded = !node.expanded;
                                }
                            } else {
                                self.tree.unselect_tree();
                                if let Some(node) = self.tree.get_node_mut(clicked_id) {
                                    node.selected = true;
                                }
                                self.last_clicked = it_clicked;
                            }
                            need_refresh = true;
                        }
                    }
                }
            }
            EvtGeneric::MouseLeftDblClick { y, .. } => {
                let Some(pos) = self.position else {
                    return;
                };
                let ih = self.item_height();
                if ih <= 0 {
                    return;
                }
                let y_pos = (*y - pos.get_top()) / ih;
                let it_clicked = self.find_item_at_pos(y_pos);
                if let Some(clicked_id) = it_clicked.node_id() {
                    let _ = self.tree.action(clicked_id);
                }
            }
            EvtGeneric::Scroll { direction } => {
                let pos_var = self.tree.get_position_var_mut();
                match direction {
                    ScrollDirection::Up => pos_var.increment(1),
                    ScrollDirection::Down => pos_var.increment(-1),
                }
            }
            EvtGeneric::DragOver { y, .. } => {
                let Some(pos) = self.position else {
                    return;
                };
                let ih = self.item_height();
                if ih <= 0 {
                    return;
                }
                let y_pos = (*y - pos.get_top()) / ih;
                let it = self.find_item_at_pos(y_pos);
                if it != self.it_over {
                    self.it_over = it;
                    need_refresh = true;
                }
            }
            EvtGeneric::DragDrop { files } => {
                self.tree.insert_items(self.it_over.node_id(), files);
                self.it_over = self.tree.end();
                need_refresh = true;
            }
            EvtGeneric::DragLeave => {
                self.it_over = self.tree.end();
                need_refresh = true;
            }
            EvtGeneric::Other(_) => {}
        }

        if need_show && (to_show.is_end() || !self.ensure_visible(to_show)) {
            need_refresh = true;
        }
        if need_refresh {
            self.set_slider_from_first();
            self.make_image();
            self.notify_layout();
        }
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        let Some(pos) = self.position else {
            return false;
        };
        x >= 0 && x <= pos.get_width() && y >= 0 && y <= pos.get_height()
    }

    fn draw(&self, dest: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(img) = &self.image else {
            return;
        };
        let region = SkinRect::new(
            pos.get_left(),
            pos.get_top(),
            pos.get_width(),
            pos.get_height(),
        );
        let clip = SkinRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinRect::intersect(region, clip) {
            dest.draw_graphics(
                img,
                inter.x - pos.get_left(),
                inter.y - pos.get_top(),
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    fn on_resize(&mut self) {
        self.on_position_change();
    }

    fn is_focusable(&self) -> bool {
        true
    }

    fn is_scrollable(&self) -> bool {
        true
    }

    fn get_type(&self) -> &'static str {
        CTRL_TREE_TYPE
    }
}

impl Observer<VarTree, TreeUpdate> for CtrlTree {
    fn on_update(&mut self, _subject: &VarTree, arg: &TreeUpdate) {
        self.on_tree_update(arg);
    }
}

impl fmt::Display for CtrlTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CtrlTree(visible_items={}, flat={}, capacity={}, help={:?})",
            self.tree.visible_items(),
            self.flat,
            self.capacity,
            self.help
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree_ctrl(flat: bool, height: i32) -> CtrlTree {
        let mut tree = VarTree::new();
        let album = tree.add(None, "Album", false, false, true, false);
        let _t1 = tree.add(album.node_id(), "Track 1", false, false, false, false);
        let _t2 = tree.add(album.node_id(), "Track 2", false, true, false, false);
        let _single = tree.add(None, "Single", false, false, false, false);

        let mut ctrl = CtrlTree::new(
            tree,
            GenericFont::new(10),
            None,
            Some(GenericBitmap::new(8, 8)),
            Some(GenericBitmap::new(10, 10)),
            Some(GenericBitmap::new(10, 10)),
            0xFFFFFF,
            0x00FF00,
            0x111111,
            0x222222,
            0x336699,
            "Playtree",
            None,
            Some(VarBool::new(flat)),
        );
        ctrl.set_position(SkinPosition::new(10, 20, 200, height));
        ctrl
    }

    #[test]
    fn rtti_geometry_and_hit_testing() {
        let ctrl = build_sample_tree_ctrl(false, 44);
        assert!(ctrl.is_focusable());
        assert!(ctrl.is_scrollable());
        assert_eq!(ctrl.get_type(), CTRL_TREE_TYPE);
        assert_eq!(ctrl.item_height(), 10 + LINE_INTERVAL);
        assert_eq!(ctrl.item_image_width(), 10 + ITEM_BITMAP_PADDING);
        assert!((ctrl.capacity() - 4.0).abs() < 1e-4);
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(200, 44));
        assert!(!ctrl.mouse_over(-1, 5));
        assert!(!ctrl.mouse_over(201, 5));
    }

    #[test]
    fn tree_navigation_collapse_expand_and_action() {
        let mut ctrl = build_sample_tree_ctrl(false, 44);
        // Click row 0 ("Album", depth 1) inside text area (x = 10 + 25 = 35 -> x_pos = 25 >= 12)
        ctrl.handle_event(&EvtGeneric::MouseLeftDown {
            x: 35,
            y: 22,
            modifiers: MouseModifiers::default(),
        });
        let album_it = ctrl.last_clicked();
        let album_id = album_it.node_id().unwrap();
        assert!(ctrl.tree().get_node(album_id).unwrap().selected);
        assert_eq!(ctrl.tree().visible_items(), 4);

        // Key Left collapses expanded Album node
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Left));
        assert!(!ctrl.tree().get_node(album_id).unwrap().expanded);
        assert_eq!(ctrl.tree().visible_items(), 2);

        // Key Right expands collapsed Album node
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Right));
        assert!(ctrl.tree().get_node(album_id).unwrap().expanded);
        assert_eq!(ctrl.tree().visible_items(), 4);

        // Key Down moves to Track 1; Enter triggers VarTree::action
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Down));
        let track1_id = ctrl.last_clicked().node_id().unwrap();
        assert_ne!(track1_id, album_id);
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Enter));
        assert_eq!(ctrl.tree().last_action_id(), Some(track1_id));
    }

    #[test]
    fn flat_mode_ensure_visible_drag_drop_and_draw_clipping() {
        // Height 22 -> capacity = 2.0; flat mode exposes 3 leaves ("Track 1", "Track 2", "Single")
        let mut ctrl = build_sample_tree_ctrl(true, 22);
        assert!(ctrl.is_flat());
        assert_eq!(ctrl.tree().count_leafs(), 3);

        let first = ctrl.tree().begin();
        let last = ctrl.tree().get_item(2);
        // First item is already visible; last item (index 2) is offscreen and scrolls into view
        assert!(!ctrl.ensure_visible(first));
        assert!(ctrl.ensure_visible(last));
        assert!(ctrl.tree().get_position_var().get() < 1.0);

        // Drag over row 0, then drop two files onto it
        ctrl.handle_event(&EvtGeneric::DragOver { x: 15, y: 22 });
        assert!(!ctrl.it_over().is_end());
        ctrl.handle_event(&EvtGeneric::DragDrop {
            files: vec!["Dropped1.flac".to_string(), "Dropped2.flac".to_string()],
        });
        assert!(ctrl.it_over().is_end());
        assert_eq!(ctrl.tree().count_leafs(), 4);

        // Draw clipped to overlapping viewport rect
        let mut dest = OSGraphics::new(300, 300);
        ctrl.draw(&mut dest, 0, 0, 100, 35);
        assert_eq!(
            dest.ops,
            vec![DrawOp::DrawGraphics {
                x_src: 0,
                y_src: 0,
                x_dest: 10,
                y_dest: 20,
                width: 90,
                height: 15,
            }]
        );
    }
}
