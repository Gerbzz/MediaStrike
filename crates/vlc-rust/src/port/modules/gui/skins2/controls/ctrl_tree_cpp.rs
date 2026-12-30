//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_tree.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/controls/ctrl_tree.cpp` (and `ctrl_tree.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Antoine Cellerier, Clément Stenac, Erwan Tulou
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the skins2 tree control (`CtrlTree`) for hierarchical or flattened
//! playlist/media trees: layout capacity calculation, keyboard and mouse navigation,
//! multi-selection (Ctrl, Shift, Ctrl+Shift), drag-and-drop insertion, scroll slider
//! synchronization, and offscreen image composition.

#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::{max, min};

/// Number of pixels inserted between two lines (`LINE_INTERVAL` in `ctrl_tree.cpp`).
pub const LINE_INTERVAL: i32 = 1;

/// Minimum icon/bitmap column width before padding (`itemImageWidth`).
pub const MIN_ITEM_BITMAP_WIDTH: i32 = 5;

/// Horizontal padding added to item icon width (`bitmapWidth + 2`).
pub const ITEM_BITMAP_PADDING: i32 = 2;

/// VLC key codes from `include/vlc_actions.h` handled by `CtrlTree::handleEvent`.
pub mod vlc_keys {
    pub const KEY_ENTER: i32 = 0x0D;
    pub const KEY_SPACE: i32 = b' ' as i32;
    pub const KEY_LEFT: i32 = 0x0020_0000;
    pub const KEY_RIGHT: i32 = 0x0021_0000;
    pub const KEY_UP: i32 = 0x0022_0000;
    pub const KEY_DOWN: i32 = 0x0023_0000;
    pub const KEY_DELETE: i32 = 0x004A_0000;
    pub const KEY_PAGEUP: i32 = 0x004C_0000;
    pub const KEY_PAGEDOWN: i32 = 0x004D_0000;
}

/// 2D rectangle matching `skins2/utils/position.hpp::rect`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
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

    pub const fn are_disjunct(rect2: &Self, rect1: &Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    pub fn intersect(rect1: &Self, rect2: &Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = max(rect1.x, rect2.x);
        let right = min(rect1.x + rect1.width - 1, rect2.x + rect2.width - 1);
        let top = max(rect1.y, rect2.y);
        let bottom = min(rect1.y + rect1.height - 1, rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Control bounding box (`Position` in `position.hpp`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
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
}

/// Simple RGBA bitmap (`GenericBitmap` / `ScaledBitmap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinBitmap {
    pub width: i32,
    pub height: i32,
    /// ARGB/RGBA pixel buffer (`width * height` entries when allocated).
    pub pixels: Vec<u32>,
}

impl SkinBitmap {
    pub fn solid(width: i32, height: i32, color: u32) -> Self {
        let w = max(0, width) as usize;
        let h = max(0, height) as usize;
        Self {
            width: max(0, width),
            height: max(0, height),
            pixels: vec![color; w.saturating_mul(h)],
        }
    }

    /// Nearest-neighbor scale matching `ScaledBitmap` dimensions.
    pub fn scaled(&self, new_width: i32, new_height: i32) -> Self {
        let nw = max(0, new_width);
        let nh = max(0, new_height);
        if nw == 0 || nh == 0 || self.width <= 0 || self.height <= 0 || self.pixels.is_empty() {
            return Self::solid(nw, nh, 0);
        }
        let mut out = vec![0u32; (nw as usize).saturating_mul(nh as usize)];
        for y in 0..nh {
            let sy = ((y as i64) * (self.height as i64) / (nh as i64)) as usize;
            for x in 0..nw {
                let sx = ((x as i64) * (self.width as i64) / (nw as i64)) as usize;
                let src_idx = sy * (self.width as usize) + sx;
                out[(y as usize) * (nw as usize) + (x as usize)] =
                    self.pixels.get(src_idx).copied().unwrap_or(0);
            }
        }
        Self {
            width: nw,
            height: nh,
            pixels: out,
        }
    }
}

/// Font interface (`GenericFont`).
pub trait TreeFont {
    fn size(&self) -> i32;
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<SkinBitmap>;
}

/// Deterministic fixed-metrics font implementation for headless / pure-Rust usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedMetricFont {
    pub font_size: i32,
    pub char_width: i32,
}

impl FixedMetricFont {
    pub const fn new(font_size: i32, char_width: i32) -> Self {
        Self {
            font_size,
            char_width,
        }
    }
}

impl TreeFont for FixedMetricFont {
    fn size(&self) -> i32 {
        self.font_size
    }

    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<SkinBitmap> {
        if max_width <= 0 || self.font_size <= 0 {
            return None;
        }
        let cw = max(1, self.char_width);
        let max_chars = (max_width / cw).max(0) as usize;
        let char_count = text.chars().count().min(max_chars);
        let width = min(max_width, (char_count as i32) * cw);
        Some(SkinBitmap::solid(width, self.font_size, color))
    }
}

/// Recorded drawing operation on `OsGraphics` for deterministic inspection & rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Offscreen graphics surface (`OSGraphics`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsGraphics {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
    pub ops: Vec<DrawOp>,
}

impl OsGraphics {
    pub fn new(width: i32, height: i32) -> Self {
        let w = max(0, width) as usize;
        let h = max(0, height) as usize;
        Self {
            width: max(0, width),
            height: max(0, height),
            pixels: vec![0; w.saturating_mul(h)],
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
        if width <= 0 || height <= 0 || self.width <= 0 || self.height <= 0 {
            return;
        }
        let x0 = max(0, x);
        let y0 = max(0, y);
        let x1 = min(self.width, x.saturating_add(width));
        let y1 = min(self.height, y.saturating_add(height));
        for py in y0..y1 {
            let row = (py as usize) * (self.width as usize);
            for px in x0..x1 {
                self.pixels[row + (px as usize)] = color;
            }
        }
    }

    pub fn draw_bitmap(
        &mut self,
        bitmap: &SkinBitmap,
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
        });
        if width <= 0 || height <= 0 || bitmap.width <= 0 || bitmap.height <= 0 {
            return;
        }
        for dy in 0..height {
            let sy = y_src + dy;
            let py = y_dest + dy;
            if sy < 0 || sy >= bitmap.height || py < 0 || py >= self.height {
                continue;
            }
            for dx in 0..width {
                let sx = x_src + dx;
                let px = x_dest + dx;
                if sx < 0 || sx >= bitmap.width || px < 0 || px >= self.width {
                    continue;
                }
                if let Some(&pixel) = bitmap
                    .pixels
                    .get((sy as usize) * (bitmap.width as usize) + (sx as usize))
                {
                    if !blend || (pixel & 0xFF00_0000) != 0 || pixel != 0 {
                        self.pixels[(py as usize) * (self.width as usize) + (px as usize)] = pixel;
                    }
                }
            }
        }
    }

    pub fn draw_bitmap_full(&mut self, bitmap: &SkinBitmap, x_dest: i32, y_dest: i32) {
        self.draw_bitmap(
            bitmap,
            0,
            0,
            x_dest,
            y_dest,
            bitmap.width,
            bitmap.height,
            false,
        );
    }

    pub fn draw_graphics(
        &mut self,
        src: &OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) {
        self.ops.push(DrawOp::DrawGraphics {
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
        });
        if width <= 0 || height <= 0 || src.width <= 0 || src.height <= 0 {
            return;
        }
        for dy in 0..height {
            let sy = y_src + dy;
            let py = y_dest + dy;
            if sy < 0 || sy >= src.height || py < 0 || py >= self.height {
                continue;
            }
            for dx in 0..width {
                let sx = x_src + dx;
                let px = x_dest + dx;
                if sx < 0 || sx >= src.width || px < 0 || px >= self.width {
                    continue;
                }
                if let Some(&pixel) = src
                    .pixels
                    .get((sy as usize) * (src.width as usize) + (sx as usize))
                {
                    self.pixels[(py as usize) * (self.width as usize) + (px as usize)] = pixel;
                }
            }
        }
    }
}

/// Percentage slider variable (`VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f32,
    step: f32,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self {
            value: 1.0,
            step: 0.05,
        }
    }
}

impl VarPercent {
    pub fn new(value: f32, step: f32) -> Self {
        Self {
            value: value.clamp(0.0, 1.0),
            step,
        }
    }

    pub fn get(&self) -> f32 {
        self.value
    }

    pub fn set(&mut self, percentage: f32) {
        self.value = if percentage.is_nan() {
            0.0
        } else {
            percentage.clamp(0.0, 1.0)
        };
    }

    pub fn step(&self) -> f32 {
        self.step
    }

    pub fn set_step(&mut self, val: f32) {
        self.step = val;
    }

    pub fn increment(&mut self, num: i32) {
        self.set(self.value + (num as f32) * self.step);
    }
}

/// Identifier of a node within `VarTree`.
pub type TreeNodeId = usize;

/// Node inside `VarTree`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarTreeNode {
    pub id: TreeNodeId,
    pub parent: Option<TreeNodeId>,
    pub children: Vec<TreeNodeId>,
    pub text: Option<String>,
    pub selected: bool,
    pub playing: bool,
    pub expanded: bool,
    pub readonly: bool,
    pub alive: bool,
}

/// Update notification emitted by `VarTree` (`tree_update` in `var_tree.hpp`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TreeUpdateType {
    ItemUpdated,
    ItemInserted,
    ItemDeleted,
    DeletingItem,
    ResetAll,
    SliderChanged,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TreeUpdate {
    pub kind: TreeUpdateType,
    pub item: Option<TreeNodeId>,
}

/// Hierarchical media/playlist tree (`VarTree` / `Playtree`).
#[derive(Debug, Clone)]
pub struct VarTree {
    nodes: Vec<VarTreeNode>,
    root_children: Vec<TreeNodeId>,
    flat: bool,
    position: VarPercent,
    action_log: Vec<TreeNodeId>,
    dropped_batches: Vec<(Option<TreeNodeId>, Vec<String>, bool)>,
}

impl Default for VarTree {
    fn default() -> Self {
        Self::new()
    }
}

impl VarTree {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            root_children: Vec::new(),
            flat: false,
            position: VarPercent::default(),
            action_log: Vec::new(),
            dropped_batches: Vec::new(),
        }
    }

    pub fn is_flat(&self) -> bool {
        self.flat
    }

    pub fn set_flat(&mut self, flat: bool) {
        self.flat = flat;
    }

    pub fn position_var(&self) -> &VarPercent {
        &self.position
    }

    pub fn position_var_mut(&mut self) -> &mut VarPercent {
        &mut self.position
    }

    pub fn action_log(&self) -> &[TreeNodeId] {
        &self.action_log
    }

    pub fn dropped_batches(&self) -> &[(Option<TreeNodeId>, Vec<String>, bool)] {
        &self.dropped_batches
    }

    pub fn node(&self, id: TreeNodeId) -> Option<&VarTreeNode> {
        self.nodes.get(id).filter(|n| n.alive)
    }

    pub fn node_mut(&mut self, id: TreeNodeId) -> Option<&mut VarTreeNode> {
        self.nodes.get_mut(id).filter(|n| n.alive)
    }

    pub fn add_root(
        &mut self,
        text: Option<&str>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> TreeNodeId {
        self.add_child(None, text, selected, playing, expanded, readonly)
    }

    pub fn add_child(
        &mut self,
        parent: Option<TreeNodeId>,
        text: Option<&str>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> TreeNodeId {
        let id = self.nodes.len();
        self.nodes.push(VarTreeNode {
            id,
            parent,
            children: Vec::new(),
            text: text.map(str::to_owned),
            selected,
            playing,
            expanded,
            readonly,
            alive: true,
        });
        match parent {
            Some(pid) => {
                if let Some(p) = self.nodes.get_mut(pid) {
                    p.children.push(id);
                }
            }
            None => self.root_children.push(id),
        }
        id
    }

    /// Depth of a node (1 for root's direct children, matching `VarTree::depth()`).
    pub fn depth(&self, id: TreeNodeId) -> i32 {
        let mut d = 0;
        let mut cur = Some(id);
        while let Some(nid) = cur {
            let Some(node) = self.node(nid) else {
                break;
            };
            d += 1;
            cur = node.parent;
        }
        d
    }

    pub fn children_count(&self, id: TreeNodeId) -> usize {
        self.node(id).map_or(0, |n| n.children.len())
    }

    pub fn parent_of(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        self.node(id).and_then(|n| n.parent)
    }

    /// Ordered list of all currently visible item IDs (`flat` -> leaves only; otherwise expanded DFS).
    pub fn visible_sequence(&self) -> Vec<TreeNodeId> {
        let mut out = Vec::new();
        for &cid in &self.root_children {
            self.collect_visible(cid, &mut out);
        }
        out
    }

    fn collect_visible(&self, id: TreeNodeId, out: &mut Vec<TreeNodeId>) {
        let Some(node) = self.node(id) else {
            return;
        };
        if self.flat {
            if node.children.is_empty() {
                out.push(id);
            } else {
                for &cid in &node.children {
                    self.collect_visible(cid, out);
                }
            }
        } else {
            out.push(id);
            if node.expanded {
                for &cid in &node.children {
                    self.collect_visible(cid, out);
                }
            }
        }
    }

    pub fn begin(&self) -> Option<TreeNodeId> {
        self.visible_sequence().into_iter().next()
    }

    pub fn next_visible(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let seq = self.visible_sequence();
        let pos = seq.iter().position(|&x| x == id)?;
        seq.get(pos + 1).copied()
    }

    pub fn prev_visible(&self, id: TreeNodeId) -> Option<TreeNodeId> {
        let seq = self.visible_sequence();
        let pos = seq.iter().position(|&x| x == id)?;
        if pos == 0 {
            None
        } else {
            seq.get(pos - 1).copied()
        }
    }

    pub fn visible_items(&self) -> i32 {
        self.count_visible_nonflat_roots()
    }

    fn count_visible_nonflat_roots(&self) -> i32 {
        fn count_rec(tree: &VarTree, id: TreeNodeId) -> i32 {
            let Some(node) = tree.node(id) else {
                return 0;
            };
            let mut total = 1;
            if node.expanded {
                for &c in &node.children {
                    total += count_rec(tree, c);
                }
            }
            total
        }
        self.root_children.iter().map(|&c| count_rec(self, c)).sum()
    }

    pub fn count_leafs(&self) -> i32 {
        fn count_rec(tree: &VarTree, id: TreeNodeId) -> i32 {
            let Some(node) = tree.node(id) else {
                return 0;
            };
            if node.children.is_empty() {
                1
            } else {
                node.children.iter().map(|&c| count_rec(tree, c)).sum()
            }
        }
        self.root_children.iter().map(|&c| count_rec(self, c)).sum()
    }

    pub fn get_item(&self, index: i32) -> Option<TreeNodeId> {
        if index < 0 {
            return None;
        }
        self.visible_sequence().get(index as usize).copied()
    }

    pub fn get_index(&self, item: Option<TreeNodeId>) -> i32 {
        let Some(id) = item else {
            return 0;
        };
        self.visible_sequence()
            .iter()
            .position(|&x| x == id)
            .unwrap_or(0) as i32
    }

    pub fn ensure_expanded(&mut self, id: TreeNodeId) {
        let mut cur = self.parent_of(id);
        while let Some(pid) = cur {
            if let Some(p) = self.node_mut(pid) {
                p.expanded = true;
                cur = p.parent;
            } else {
                break;
            }
        }
    }

    pub fn set_slider_from_item(&mut self, item: TreeNodeId) {
        let seq = self.visible_sequence();
        if seq.is_empty() {
            self.position.set(1.0);
            return;
        }
        if let Some(idx) = seq.iter().position(|&x| x == item) {
            if seq.len() <= 1 {
                self.position.set(1.0);
            } else {
                let pct = 1.0 - (idx as f32) / ((seq.len() - 1) as f32);
                self.position.set(pct);
            }
        }
    }

    pub fn unselect_tree(&mut self) {
        for n in &mut self.nodes {
            n.selected = false;
        }
    }

    pub fn del_selected(&mut self) {
        let to_delete: Vec<TreeNodeId> = self
            .nodes
            .iter()
            .filter(|n| n.alive && n.selected && !n.readonly)
            .map(|n| n.id)
            .collect();
        for id in to_delete {
            self.mark_deleted_subtree(id);
        }
    }

    fn mark_deleted_subtree(&mut self, id: TreeNodeId) {
        let children = match self.node(id) {
            Some(n) => n.children.clone(),
            None => return,
        };
        for c in children {
            self.mark_deleted_subtree(c);
        }
        if let Some(parent_id) = self.nodes[id].parent {
            if let Some(p) = self.nodes.get_mut(parent_id) {
                p.children.retain(|&c| c != id);
            }
        } else {
            self.root_children.retain(|&c| c != id);
        }
        self.nodes[id].alive = false;
        self.nodes[id].selected = false;
        self.nodes[id].children.clear();
    }

    pub fn action(&mut self, id: TreeNodeId) {
        if self.node(id).is_some() {
            self.action_log.push(id);
        }
    }

    pub fn insert_items(&mut self, target: Option<TreeNodeId>, files: &[String], play: bool) {
        self.dropped_batches.push((target, files.to_vec(), play));
        for f in files {
            self.add_child(target, Some(f), false, play, false, false);
        }
    }
}

/// Mouse left-button event variants.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum MouseLeftKind {
    Down,
    DoubleClick,
}

/// Scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Events handled by `CtrlTree::handle_event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CtrlTreeEvent {
    KeyDown {
        key: i32,
        mod_key: i32,
    },
    MouseLeft {
        kind: MouseLeftKind,
        x: i32,
        y: i32,
        ctrl: bool,
        shift: bool,
    },
    Scroll(ScrollDirection),
    DragOver {
        y: i32,
    },
    DragDrop {
        files: Vec<String>,
    },
    DragLeave,
}

/// Visual configuration colors and bitmaps for `CtrlTree`.
#[derive(Debug, Clone)]
pub struct CtrlTreeStyle {
    pub bg_bitmap: Option<SkinBitmap>,
    pub item_bitmap: Option<SkinBitmap>,
    pub open_bitmap: Option<SkinBitmap>,
    pub closed_bitmap: Option<SkinBitmap>,
    pub fg_color: u32,
    pub play_color: u32,
    pub bg_color1: u32,
    pub bg_color2: u32,
    pub sel_color: u32,
}

impl Default for CtrlTreeStyle {
    fn default() -> Self {
        Self {
            bg_bitmap: None,
            item_bitmap: None,
            open_bitmap: None,
            closed_bitmap: None,
            fg_color: 0xFFFF_FFFF,
            play_color: 0xFF00_FF00,
            bg_color1: 0xFF1E_1E1E,
            bg_color2: 0xFF28_2828,
            sel_color: 0xFF3A_6EA5,
        }
    }
}

/// Skins2 tree control (`CtrlTree` in `modules/gui/skins2/controls/ctrl_tree.cpp`).
#[derive(Debug, Clone)]
pub struct CtrlTree<F: TreeFont = FixedMetricFont> {
    pub tree: VarTree,
    pub font: F,
    pub style: CtrlTreeStyle,
    pub help: String,
    pub visible: bool,
    pub flat: bool,

    position: Option<SkinPosition>,
    scaled_bitmap: Option<SkinBitmap>,
    image: Option<OsGraphics>,

    first_pos: Option<TreeNodeId>,
    last_clicked: Option<TreeNodeId>,
    it_over: Option<TreeNodeId>,

    capacity: f32,
    refresh_on_delete: bool,

    layout_notifications: u64,
    forwarded_keys: Vec<i32>,
}

impl<F: TreeFont> CtrlTree<F> {
    pub fn new(
        mut tree: VarTree,
        font: F,
        style: CtrlTreeStyle,
        help: impl Into<String>,
        visible: bool,
        flat: bool,
    ) -> Self {
        tree.set_flat(flat);
        Self {
            tree,
            font,
            style,
            help: help.into(),
            visible,
            flat,
            position: None,
            scaled_bitmap: None,
            image: None,
            first_pos: None,
            last_clicked: None,
            it_over: None,
            capacity: -1.0,
            refresh_on_delete: false,
            layout_notifications: 0,
            forwarded_keys: Vec::new(),
        }
    }

    pub fn is_focusable(&self) -> bool {
        true
    }

    pub fn is_scrollable(&self) -> bool {
        true
    }

    pub fn control_type(&self) -> &'static str {
        "tree"
    }

    pub fn position(&self) -> Option<SkinPosition> {
        self.position
    }

    pub fn set_position(&mut self, pos: SkinPosition) {
        self.position = Some(pos);
        self.on_position_change();
    }

    pub fn image(&self) -> Option<&OsGraphics> {
        self.image.as_ref()
    }

    pub fn layout_notifications(&self) -> u64 {
        self.layout_notifications
    }

    pub fn forwarded_keys(&self) -> &[i32] {
        &self.forwarded_keys
    }

    pub fn first_pos(&self) -> Option<TreeNodeId> {
        self.first_pos
    }

    pub fn last_clicked(&self) -> Option<TreeNodeId> {
        self.last_clicked
    }

    pub fn drag_over_item(&self) -> Option<TreeNodeId> {
        self.it_over
    }

    pub fn capacity(&self) -> f32 {
        self.capacity
    }

    fn notify_layout(&mut self) {
        self.layout_notifications += 1;
    }

    /// Compute the height of one item row (`CtrlTree::itemHeight`).
    pub fn item_height(&self) -> i32 {
        let mut h = self.font.size();
        if !self.flat {
            if let Some(ref b) = self.style.closed_bitmap {
                h = max(b.height, h);
            }
            if let Some(ref b) = self.style.open_bitmap {
                h = max(b.height, h);
            }
        }
        if let Some(ref b) = self.style.item_bitmap {
            h = max(b.height, h);
        }
        h + LINE_INTERVAL
    }

    /// Compute the width reserved for an item's icon (`CtrlTree::itemImageWidth`).
    pub fn item_image_width(&self) -> i32 {
        let mut w = MIN_ITEM_BITMAP_WIDTH;
        if !self.flat {
            if let Some(ref b) = self.style.closed_bitmap {
                w = max(b.width, w);
            }
            if let Some(ref b) = self.style.open_bitmap {
                w = max(b.width, w);
            }
        }
        if let Some(ref b) = self.style.item_bitmap {
            w = max(b.width, w);
        }
        w + ITEM_BITMAP_PADDING
    }

    /// Compute the number of visible lines (`CtrlTree::maxItems`).
    pub fn max_items(&self) -> f32 {
        let Some(pos) = self.position else {
            return -1.0;
        };
        let ih = self.item_height();
        if ih <= 0 {
            return -1.0;
        }
        (pos.height as f32) / (ih as f32)
    }

    /// Called when the layout is resized (`CtrlTree::onResize`).
    pub fn on_resize(&mut self) {
        self.on_position_change();
    }

    /// Called when the position changes (`CtrlTree::onPositionChange`).
    pub fn on_position_change(&mut self) {
        self.capacity = self.max_items();
        self.set_scroll_step();
        self.first_pos = self.get_first_from_slider();
        self.make_image();
    }

    /// Check whether coordinates are inside the control (`CtrlTree::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        match self.position {
            None => false,
            Some(pos) => x >= 0 && x <= pos.width && y >= 0 && y <= pos.height,
        }
    }

    /// Draw the cached control image onto `dest` (`CtrlTree::draw`).
    pub fn draw(&self, dest: &mut OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let (Some(pos), Some(img)) = (self.position, self.image.as_ref()) else {
            return;
        };
        let region = SkinRect::new(pos.left, pos.top, pos.width, pos.height);
        let clip = SkinRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinRect::intersect(&region, &clip) {
            dest.draw_graphics(
                img,
                inter.x - pos.left,
                inter.y - pos.top,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
            );
        }
    }

    /// Handle tree model notifications (`CtrlTree::onUpdate`).
    pub fn on_update(&mut self, update: TreeUpdate) {
        match update.kind {
            TreeUpdateType::ItemInserted => {
                if self.is_item_visible(update.item) {
                    self.make_image();
                    self.notify_layout();
                }
                self.set_slider_from_first();
            }
            TreeUpdateType::ItemUpdated => {
                if let Some(id) = update.item {
                    let is_playing = self.tree.node(id).is_some_and(|n| n.playing);
                    if is_playing {
                        self.tree.ensure_expanded(id);
                        self.ensure_visible(Some(id));
                        self.make_image();
                        self.notify_layout();
                        self.set_slider_from_first();
                    } else if self.is_item_visible(Some(id)) {
                        self.make_image();
                        self.notify_layout();
                    }
                }
            }
            TreeUpdateType::DeletingItem => {
                if self.is_item_visible(update.item) {
                    self.refresh_on_delete = true;
                }
                if let Some(id) = update.item {
                    let was_selected = self.tree.node(id).is_some_and(|n| n.selected);
                    if self.first_pos == Some(id) {
                        self.first_pos = self.get_nearest_item(Some(id));
                    }
                    if self.last_clicked == Some(id) {
                        self.last_clicked = self.get_nearest_item(Some(id));
                        if let Some(new_id) = self.last_clicked {
                            if let Some(n) = self.tree.node_mut(new_id) {
                                n.selected = was_selected;
                            }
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
                self.last_clicked = None;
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

    /// Handle input and drag-and-drop events (`CtrlTree::handleEvent`).
    pub fn handle_event(&mut self, event: &CtrlTreeEvent) {
        let mut need_show = false;
        let mut need_refresh = false;
        let mut to_show = self.first_pos;

        match event {
            CtrlTreeEvent::KeyDown { key, mod_key } => {
                match *key {
                    vlc_keys::KEY_DELETE => {
                        self.tree.del_selected();
                    }
                    vlc_keys::KEY_PAGEDOWN => {
                        let num_steps = (self.capacity as i32) / 2;
                        self.tree.position_var_mut().increment(-num_steps);
                    }
                    vlc_keys::KEY_PAGEUP => {
                        let num_steps = (self.capacity as i32) / 2;
                        self.tree.position_var_mut().increment(num_steps);
                    }
                    vlc_keys::KEY_UP => {
                        self.tree.unselect_tree();
                        if let Some(last) = self.last_clicked {
                            self.last_clicked = self.tree.prev_visible(last);
                            if let Some(prev) = self.last_clicked {
                                if let Some(n) = self.tree.node_mut(prev) {
                                    n.selected = true;
                                }
                            }
                        }
                        if self.last_clicked.is_none() {
                            self.last_clicked = self.first_pos;
                            if let Some(first) = self.last_clicked {
                                if let Some(n) = self.tree.node_mut(first) {
                                    n.selected = true;
                                }
                            }
                        }
                        need_refresh = true;
                        need_show = true;
                        to_show = self.last_clicked;
                    }
                    vlc_keys::KEY_DOWN => {
                        self.tree.unselect_tree();
                        if let Some(it_old) = self.last_clicked {
                            let next = self.tree.next_visible(it_old);
                            if let Some(nid) = next {
                                self.last_clicked = Some(nid);
                                if let Some(n) = self.tree.node_mut(nid) {
                                    n.selected = true;
                                }
                            } else {
                                if let Some(n) = self.tree.node_mut(it_old) {
                                    n.selected = true;
                                }
                                self.last_clicked = Some(it_old);
                            }
                        } else {
                            self.last_clicked = self.first_pos;
                            if let Some(first) = self.last_clicked {
                                if let Some(n) = self.tree.node_mut(first) {
                                    n.selected = true;
                                }
                            }
                        }
                        need_refresh = true;
                        need_show = true;
                        to_show = self.last_clicked;
                    }
                    vlc_keys::KEY_RIGHT => {
                        if let Some(it) = self.last_clicked {
                            let can_expand = !self.flat
                                && self
                                    .tree
                                    .node(it)
                                    .is_some_and(|n| !n.expanded && !n.children.is_empty());
                            if can_expand {
                                if let Some(n) = self.tree.node_mut(it) {
                                    n.expanded = true;
                                }
                                need_refresh = true;
                            } else {
                                self.tree.unselect_tree();
                                let next = self.tree.next_visible(it);
                                if let Some(nid) = next {
                                    self.last_clicked = Some(nid);
                                    if let Some(n) = self.tree.node_mut(nid) {
                                        n.selected = true;
                                    }
                                } else {
                                    if let Some(n) = self.tree.node_mut(it) {
                                        n.selected = true;
                                    }
                                    self.last_clicked = Some(it);
                                }
                                need_refresh = true;
                                need_show = true;
                                to_show = self.last_clicked;
                            }
                        }
                    }
                    vlc_keys::KEY_LEFT => {
                        if let Some(it) = self.last_clicked {
                            if self.flat {
                                self.tree.unselect_tree();
                                self.last_clicked = self.tree.prev_visible(it);
                                if let Some(prev) = self.last_clicked {
                                    if let Some(n) = self.tree.node_mut(prev) {
                                        n.selected = true;
                                    }
                                } else {
                                    self.last_clicked = self.first_pos;
                                    if let Some(first) = self.last_clicked {
                                        if let Some(n) = self.tree.node_mut(first) {
                                            n.selected = true;
                                        }
                                    }
                                }
                                need_refresh = true;
                                need_show = true;
                                to_show = self.last_clicked;
                            } else if self.tree.node(it).is_some_and(|n| n.expanded) {
                                if let Some(n) = self.tree.node_mut(it) {
                                    n.expanded = false;
                                }
                                need_refresh = true;
                            } else if let Some(parent_id) = self.tree.parent_of(it) {
                                if let Some(n) = self.tree.node_mut(it) {
                                    n.selected = false;
                                }
                                self.last_clicked = Some(parent_id);
                                if let Some(pn) = self.tree.node_mut(parent_id) {
                                    pn.selected = true;
                                }
                                need_refresh = true;
                                need_show = true;
                                to_show = self.last_clicked;
                            }
                        }
                    }
                    vlc_keys::KEY_ENTER | vlc_keys::KEY_SPACE => {
                        if let Some(it) = self.last_clicked {
                            self.tree.action(it);
                        }
                    }
                    _ => {
                        self.forwarded_keys.push(*mod_key);
                    }
                }
            }
            CtrlTreeEvent::MouseLeft {
                kind,
                x,
                y,
                ctrl,
                shift,
            } => {
                if let Some(pos) = self.position {
                    let ih = max(1, self.item_height());
                    let x_pos = *x - pos.left;
                    let y_pos = (*y - pos.top) / ih;
                    if let Some(it_clicked) = self.find_item_at_pos(y_pos) {
                        match kind {
                            MouseLeftKind::Down if *ctrl && *shift => {
                                let seq = self.visible_from_first();
                                let mut select = false;
                                for id in seq {
                                    let mut next_select = select;
                                    if Some(id) == Some(it_clicked) || Some(id) == self.last_clicked
                                    {
                                        if select {
                                            next_select = false;
                                        } else {
                                            select = true;
                                            if Some(it_clicked) != self.last_clicked {
                                                next_select = true;
                                            }
                                        }
                                    }
                                    if let Some(n) = self.tree.node_mut(id) {
                                        n.selected = n.selected || select;
                                    }
                                    select = next_select;
                                    need_refresh = true;
                                }
                            }
                            MouseLeftKind::Down if *ctrl => {
                                if let Some(n) = self.tree.node_mut(it_clicked) {
                                    n.selected = !n.selected;
                                }
                                self.last_clicked = Some(it_clicked);
                                need_refresh = true;
                            }
                            MouseLeftKind::Down if *shift => {
                                let seq = self.visible_from_first();
                                let mut select = false;
                                for id in seq {
                                    let mut next_select = select;
                                    if Some(id) == Some(it_clicked) || Some(id) == self.last_clicked
                                    {
                                        if select {
                                            next_select = false;
                                        } else {
                                            select = true;
                                            if Some(it_clicked) != self.last_clicked {
                                                next_select = true;
                                            }
                                        }
                                    }
                                    if let Some(n) = self.tree.node_mut(id) {
                                        n.selected = select;
                                    }
                                    select = next_select;
                                }
                                need_refresh = true;
                            }
                            MouseLeftKind::Down => {
                                let depth = self.tree.depth(it_clicked);
                                let has_children = self.tree.children_count(it_clicked) > 0;
                                let icon_w = self.item_image_width();
                                if !self.flat
                                    && has_children
                                    && x_pos > (depth - 1) * icon_w
                                    && x_pos < depth * icon_w
                                {
                                    if let Some(n) = self.tree.node_mut(it_clicked) {
                                        n.expanded = !n.expanded;
                                    }
                                } else {
                                    self.tree.unselect_tree();
                                    if let Some(n) = self.tree.node_mut(it_clicked) {
                                        n.selected = true;
                                    }
                                    self.last_clicked = Some(it_clicked);
                                }
                                need_refresh = true;
                            }
                            MouseLeftKind::DoubleClick => {
                                self.tree.action(it_clicked);
                            }
                        }
                    }
                }
            }
            CtrlTreeEvent::Scroll(dir) => match dir {
                ScrollDirection::Up => self.tree.position_var_mut().increment(1),
                ScrollDirection::Down => self.tree.position_var_mut().increment(-1),
            },
            CtrlTreeEvent::DragOver { y } => {
                if let Some(pos) = self.position {
                    let ih = max(1, self.item_height());
                    let y_pos = (*y - pos.top) / ih;
                    let it = self.find_item_at_pos(y_pos);
                    if it != self.it_over {
                        self.it_over = it;
                        need_refresh = true;
                    }
                }
            }
            CtrlTreeEvent::DragDrop { files } => {
                self.tree.insert_items(self.it_over, files, false);
                self.it_over = None;
                need_refresh = true;
            }
            CtrlTreeEvent::DragLeave => {
                self.it_over = None;
                need_refresh = true;
            }
        }

        if need_show && (to_show.is_none() || !self.ensure_visible(to_show)) {
            need_refresh = true;
        }
        if need_refresh {
            self.set_slider_from_first();
            self.make_image();
            self.notify_layout();
        }
    }

    fn visible_from_first(&self) -> Vec<TreeNodeId> {
        let Some(first) = self.first_pos else {
            return Vec::new();
        };
        let seq = self.tree.visible_sequence();
        if let Some(idx) = seq.iter().position(|&id| id == first) {
            seq[idx..].to_vec()
        } else {
            Vec::new()
        }
    }

    /// Render the control's offscreen image (`CtrlTree::makeImage`).
    pub fn make_image(&mut self) {
        self.image = None;
        let Some(pos) = self.position else {
            return;
        };
        let width = pos.width;
        let height = pos.height;
        let i_item_height = self.item_height();
        if width <= 0 || height <= 0 || i_item_height <= 0 {
            return;
        }

        let mut img = OsGraphics::new(width, height);
        let visible_seq = self.visible_from_first();

        if let Some(ref bg_bmp) = self.style.bg_bitmap {
            let needs_rescale = self
                .scaled_bitmap
                .as_ref()
                .is_none_or(|b| b.width != width || b.height != height);
            if needs_rescale {
                self.scaled_bitmap = Some(bg_bmp.scaled(width, height));
            }
            if let Some(ref scaled) = self.scaled_bitmap {
                img.draw_bitmap_full(scaled, 0, 0);
            }

            let mut y_pos = 0;
            for &id in &visible_seq {
                if y_pos >= height {
                    break;
                }
                if self.tree.node(id).is_some_and(|n| n.selected) {
                    let rect_height = min(i_item_height, height - y_pos);
                    img.fill_rect(0, y_pos, width, rect_height, self.style.sel_color);
                }
                y_pos += i_item_height;
            }
        } else {
            let mut bg_color = self.style.bg_color1;
            img.fill_rect(0, 0, width, height, bg_color);
            let mut idx = 0usize;
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = min(i_item_height, height - y_pos);
                if let Some(&id) = visible_seq.get(idx) {
                    let selected = self.tree.node(id).is_some_and(|n| n.selected);
                    let color = if selected {
                        self.style.sel_color
                    } else {
                        bg_color
                    };
                    img.fill_rect(0, y_pos, width, rect_height, color);
                    idx += 1;
                } else {
                    img.fill_rect(0, y_pos, width, rect_height, bg_color);
                }
                bg_color = if bg_color == self.style.bg_color1 {
                    self.style.bg_color2
                } else {
                    self.style.bg_color1
                };
                y_pos += i_item_height;
            }
        }

        let bitmap_width = self.item_image_width();
        let mut y_pos = 0;
        for &id in &visible_seq {
            if y_pos >= height {
                break;
            }
            let Some(node) = self.tree.node(id) else {
                continue;
            };
            let Some(ref text) = node.text else {
                continue;
            };
            let color = if node.playing {
                self.style.play_color
            } else {
                self.style.fg_color
            };
            let depth = if self.flat { 1 } else { self.tree.depth(id) };
            let Some(text_bmp) = self.font.draw_string(text, color, width - bitmap_width * depth)
            else {
                self.image = Some(img);
                return;
            };

            let cur_bitmap = if !node.children.is_empty() {
                if node.expanded {
                    self.style.open_bitmap.as_ref()
                } else {
                    self.style.closed_bitmap.as_ref()
                }
            } else {
                self.style.item_bitmap.as_ref()
            };

            if let Some(bmp) = cur_bitmap {
                let y_pos2 = y_pos + (i_item_height - bmp.height + 1) / 2;
                if y_pos2 >= height {
                    break;
                }
                img.draw_bitmap(
                    bmp,
                    0,
                    0,
                    bitmap_width * (depth - 1),
                    y_pos2,
                    bmp.width,
                    min(bmp.height, height - y_pos2),
                    true,
                );
            }

            y_pos += i_item_height - text_bmp.height;
            if y_pos >= height {
                break;
            }

            let mut y_src = 0;
            if y_pos < 0 {
                y_src = -y_pos;
                y_pos = 0;
            }
            let line_height = min(text_bmp.height - y_src, height - y_pos);
            img.draw_bitmap(
                &text_bmp,
                0,
                y_src,
                bitmap_width * depth,
                y_pos,
                text_bmp.width,
                line_height,
                true,
            );
            y_pos += text_bmp.height - y_src;

            if Some(id) == self.it_over {
                img.fill_rect(
                    bitmap_width * (depth - 1),
                    y_pos - 2,
                    bitmap_width + text_bmp.width,
                    max(line_height / 5, 3),
                    self.style.sel_color,
                );
            }
        }

        self.image = Some(img);
    }

    /// Return the `pos`'th displayed item starting at `first_pos` (`CtrlTree::findItemAtPos`).
    pub fn find_item_at_pos(&self, pos: i32) -> Option<TreeNodeId> {
        if pos < 0 {
            return None;
        }
        let seq = self.visible_from_first();
        seq.get(pos as usize).copied()
    }

    fn excess_items(&self) -> i32 {
        let cap = self.capacity as i32;
        if self.flat {
            self.tree.count_leafs() - cap
        } else {
            self.tree.visible_items() - cap
        }
    }

    /// Compute the first visible item from the slider percentage (`CtrlTree::getFirstFromSlider`).
    pub fn get_first_from_slider(&self) -> Option<TreeNodeId> {
        let percentage = self.tree.position_var().get() as f64;
        let excess = self.excess_items();
        let index = if excess > 0 {
            ((1.0 - percentage) * (excess as f64)).round_ties_even() as i32
        } else {
            0
        };
        self.tree.get_item(index)
    }

    /// Configure scroll step size on the tree's `VarPercent` (`CtrlTree::setScrollStep`).
    pub fn set_scroll_step(&mut self) {
        let excess = self.excess_items();
        if excess > 0 {
            self.tree
                .position_var_mut()
                .set_step(1.0 / (excess as f32));
        } else {
            self.tree.position_var_mut().set_step(1.0);
        }
    }

    /// Update slider position and step from `first_pos` (`CtrlTree::setSliderFromFirst`).
    pub fn set_slider_from_first(&mut self) {
        let excess = self.excess_items();
        let index = self.tree.get_index(self.first_pos);
        if excess > 0 {
            self.tree
                .position_var_mut()
                .set(1.0 - (index as f32) / (excess as f32));
            self.tree
                .position_var_mut()
                .set_step(1.0 / (excess as f32));
        } else {
            self.tree.position_var_mut().set(1.0);
            self.tree.position_var_mut().set_step(1.0);
        }
    }

    /// Return whether `item_ref` is currently visible in the viewport (`CtrlTree::isItemVisible`).
    pub fn is_item_visible(&self, item_ref: Option<TreeNodeId>) -> bool {
        let Some(target) = item_ref else {
            return false;
        };
        if self.first_pos.is_none() {
            return true;
        }
        let mut max_vis = self.capacity as i32;
        if (max_vis as f32) < self.capacity {
            max_vis += 1;
        }
        let seq = self.visible_from_first();
        seq.into_iter().take(max(0, max_vis) as usize).any(|id| id == target)
    }

    /// Ensure an item is visible, updating slider if scrolled (`CtrlTree::ensureVisible`).
    /// Returns `true` if the position changed.
    pub fn ensure_visible(&mut self, item: Option<TreeNodeId>) -> bool {
        let Some(target) = item else {
            return false;
        };
        let max_vis = max(0, self.capacity as i32) as usize;
        if self
            .visible_from_first()
            .into_iter()
            .take(max_vis)
            .any(|id| id == target)
        {
            return false;
        }
        self.tree.set_slider_from_item(target);
        true
    }

    /// Return the nearest surviving neighbor item (`CtrlTree::getNearestItem`).
    pub fn get_nearest_item(&self, item: Option<TreeNodeId>) -> Option<TreeNodeId> {
        let id = item?;
        if let Some(prev) = self.tree.prev_visible(id) {
            if prev != id {
                return Some(prev);
            }
        }
        self.tree.next_visible(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree() -> (VarTree, TreeNodeId, TreeNodeId, TreeNodeId, TreeNodeId) {
        let mut tree = VarTree::new();
        let album = tree.add_root(Some("Album"), false, false, true, false);
        let t1 = tree.add_child(Some(album), Some("Track 1"), false, false, false, false);
        let t2 = tree.add_child(Some(album), Some("Track 2"), false, false, false, false);
        let solo = tree.add_root(Some("Solo"), false, false, false, false);
        (tree, album, t1, t2, solo)
    }

    #[test]
    fn metrics_and_capacity_match_upstream_formulas() {
        let (tree, _, _, _, _) = build_sample_tree();
        let font = FixedMetricFont::new(12, 7);
        let style = CtrlTreeStyle {
            open_bitmap: Some(SkinBitmap::solid(10, 14, 0xFFFF_FFFF)),
            closed_bitmap: Some(SkinBitmap::solid(8, 10, 0xFFFF_FFFF)),
            item_bitmap: Some(SkinBitmap::solid(6, 12, 0xFFFF_FFFF)),
            ..CtrlTreeStyle::default()
        };
        let mut ctrl = CtrlTree::new(tree, font, style, "Playlist", true, false);
        assert_eq!(ctrl.item_height(), 14 + LINE_INTERVAL);
        assert_eq!(ctrl.item_image_width(), 10 + ITEM_BITMAP_PADDING);

        ctrl.set_position(SkinPosition::new(10, 20, 200, 45));
        assert!((ctrl.max_items() - 3.0).abs() < 1e-5);
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(200, 45));
        assert!(!ctrl.mouse_over(201, 45));
    }

    #[test]
    fn keyboard_navigation_expand_collapse_and_action() {
        let (tree, album, t1, _t2, _solo) = build_sample_tree();
        let font = FixedMetricFont::new(10, 6);
        let mut ctrl = CtrlTree::new(tree, font, CtrlTreeStyle::default(), "", true, false);
        ctrl.set_position(SkinPosition::new(0, 0, 160, 44));
        assert_eq!(ctrl.first_pos(), Some(album));

        // Down selects first item (album) when nothing clicked yet
        ctrl.handle_event(&CtrlTreeEvent::KeyDown {
            key: vlc_keys::KEY_DOWN,
            mod_key: vlc_keys::KEY_DOWN,
        });
        assert_eq!(ctrl.last_clicked(), Some(album));
        assert!(ctrl.tree.node(album).unwrap().selected);

        // Left on expanded node collapses it
        ctrl.handle_event(&CtrlTreeEvent::KeyDown {
            key: vlc_keys::KEY_LEFT,
            mod_key: vlc_keys::KEY_LEFT,
        });
        assert!(!ctrl.tree.node(album).unwrap().expanded);

        // Right on collapsed node expands it
        ctrl.handle_event(&CtrlTreeEvent::KeyDown {
            key: vlc_keys::KEY_RIGHT,
            mod_key: vlc_keys::KEY_RIGHT,
        });
        assert!(ctrl.tree.node(album).unwrap().expanded);

        // Down moves to t1, Enter dispatches action
        ctrl.handle_event(&CtrlTreeEvent::KeyDown {
            key: vlc_keys::KEY_DOWN,
            mod_key: vlc_keys::KEY_DOWN,
        });
        assert_eq!(ctrl.last_clicked(), Some(t1));
        ctrl.handle_event(&CtrlTreeEvent::KeyDown {
            key: vlc_keys::KEY_ENTER,
            mod_key: vlc_keys::KEY_ENTER,
        });
        assert_eq!(ctrl.tree.action_log(), &[t1]);
    }

    #[test]
    fn mouse_multi_selection_toggle_and_drag_drop() {
        let (tree, album, t1, t2, solo) = build_sample_tree();
        let font = FixedMetricFont::new(9, 6); // item_height = 10
        let mut ctrl = CtrlTree::new(tree, font, CtrlTreeStyle::default(), "", true, false);
        ctrl.set_position(SkinPosition::new(0, 0, 200, 40));

        // Click on Track 1 (row 1, outside expander icon column)
        ctrl.handle_event(&CtrlTreeEvent::MouseLeft {
            kind: MouseLeftKind::Down,
            x: 60,
            y: 12,
            ctrl: false,
            shift: false,
        });
        assert_eq!(ctrl.last_clicked(), Some(t1));
        assert!(ctrl.tree.node(t1).unwrap().selected);

        // Shift-click on Solo (row 3) selects t1..=solo
        ctrl.handle_event(&CtrlTreeEvent::MouseLeft {
            kind: MouseLeftKind::Down,
            x: 60,
            y: 32,
            ctrl: false,
            shift: true,
        });
        assert!(!ctrl.tree.node(album).unwrap().selected);
        assert!(ctrl.tree.node(t1).unwrap().selected);
        assert!(ctrl.tree.node(t2).unwrap().selected);
        assert!(ctrl.tree.node(solo).unwrap().selected);

        // Drag over row 0 (Album) and drop a file
        ctrl.handle_event(&CtrlTreeEvent::DragOver { y: 3 });
        assert_eq!(ctrl.drag_over_item(), Some(album));
        ctrl.handle_event(&CtrlTreeEvent::DragDrop {
            files: vec!["Track 3".to_string()],
        });
        assert_eq!(ctrl.drag_over_item(), None);
        assert_eq!(ctrl.tree.children_count(album), 3);
    }

    #[test]
    fn update_notifications_and_draw_rendering() {
        let (tree, album, _t1, t2, _solo) = build_sample_tree();
        let font = FixedMetricFont::new(9, 6); // item_height = 10
        let mut ctrl = CtrlTree::new(tree, font, CtrlTreeStyle::default(), "", true, false);
        ctrl.set_position(SkinPosition::new(5, 5, 120, 20)); // capacity = 2.0

        // Simulate deleting Track 1 while Track 2 is selected/last_clicked
        ctrl.handle_event(&CtrlTreeEvent::MouseLeft {
            kind: MouseLeftKind::Down,
            x: 50,
            y: 27, // (27 - 5) / 10 = row 2 (Track 2)
            ctrl: false,
            shift: false,
        });
        assert_eq!(ctrl.last_clicked(), Some(t2));
        ctrl.on_update(TreeUpdate {
            kind: TreeUpdateType::DeletingItem,
            item: Some(t2),
        });
        assert_ne!(ctrl.last_clicked(), Some(t2));

        // Ensure image renders and draw clips to destination canvas
        ctrl.on_update(TreeUpdate {
            kind: TreeUpdateType::ItemInserted,
            item: Some(album),
        });
        let mut dest = OsGraphics::new(150, 50);
        ctrl.draw(&mut dest, 0, 0, 150, 50);
        assert!(!dest.ops.is_empty());
    }
}
