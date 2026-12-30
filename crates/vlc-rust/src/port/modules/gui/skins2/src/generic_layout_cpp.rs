//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_layout.cpp`
//! (and corresponding interface declarations from `generic_layout.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream Authors: Cyril Deguet <asmax@via.ecp.fr>,
//!                   Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), compatible with upstream VLC skins2 provenance
//! (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

static NEXT_LAYOUT_ID: AtomicU64 = AtomicU64::new(1);

fn allocate_layout_id() -> u64 {
    NEXT_LAYOUT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Rectangular bounds with explicit edges (`SkinsRect` from `utils/position.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinsRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl SkinsRect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }

    pub const fn get_right(&self) -> i32 {
        self.right
    }

    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn get_width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn get_height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Axis-aligned rectangle (`class rect` from `utils/position.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl LayoutRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when `inner` is completely included inside `outer`.
    pub const fn is_included(inner: &Self, outer: &Self) -> bool {
        let x1 = outer.x as i64;
        let y1 = outer.y as i64;
        let w1 = outer.width as i64;
        let h1 = outer.height as i64;

        let x2 = inner.x as i64;
        let y2 = inner.y as i64;
        let w2 = inner.width as i64;
        let h2 = inner.height as i64;

        x2 >= x1 && x2 + w2 <= x1 + w1 && y2 >= y1 && y2 + h2 <= y1 + h1
    }

    /// Returns `true` when `rect2` and `rect1` do not overlap.
    pub const fn are_disjunct(rect2: &Self, rect1: &Self) -> bool {
        let x1 = rect1.x as i64;
        let y1 = rect1.y as i64;
        let w1 = rect1.width as i64;
        let h1 = rect1.height as i64;

        let x2 = rect2.x as i64;
        let y2 = rect2.y as i64;
        let w2 = rect2.width as i64;
        let h2 = rect2.height as i64;

        y2 + h2 - 1 < y1 || y2 > y1 + h1 - 1 || x2 > x1 + w1 - 1 || x2 + w2 - 1 < x1
    }

    /// Computes the intersection of `rect1` and `rect2`, matching `rect::intersect`.
    pub fn intersect(rect1: &Self, rect2: &Self) -> Option<Self> {
        if Self::are_disjunct(rect2, rect1) {
            return None;
        }
        let left = (rect1.x as i64).max(rect2.x as i64);
        let right = (rect1.x as i64 + rect1.width as i64 - 1)
            .min(rect2.x as i64 + rect2.width as i64 - 1);
        let top = (rect1.y as i64).max(rect2.y as i64);
        let bottom = (rect1.y as i64 + rect1.height as i64 - 1)
            .min(rect2.y as i64 + rect2.height as i64 - 1);

        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self {
                x: left as i32,
                y: top as i32,
                width: width as i32,
                height: height as i32,
            })
        } else {
            None
        }
    }

    /// Computes the bounding union of `rect1` and `rect2`, matching `rect::join`.
    pub fn join(rect1: &Self, rect2: &Self) -> Option<Self> {
        let left = (rect1.x as i64).min(rect2.x as i64);
        let right = (rect1.x as i64 + rect1.width as i64 - 1)
            .max(rect2.x as i64 + rect2.width as i64 - 1);
        let top = (rect1.y as i64).min(rect2.y as i64);
        let bottom = (rect1.y as i64 + rect1.height as i64 - 1)
            .max(rect2.y as i64 + rect2.height as i64 - 1);

        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self {
                x: left as i32,
                y: top as i32,
                width: width as i32,
                height: height as i32,
            })
        } else {
            None
        }
    }
}

/// Reference corner for relative layout positioning (`Position::Ref_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Control position within its root layout (`Position` from `utils/position.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LayoutPosition {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
}

impl LayoutPosition {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top: PositionRef::LeftTop,
            ref_right_bottom: PositionRef::LeftTop,
            x_keep_ratio: false,
            y_keep_ratio: false,
        }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }

    pub const fn get_right(&self) -> i32 {
        self.right
    }

    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn get_width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub const fn get_height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }
}

/// Boolean skin variable (`VarBoolImpl` from `utils/var_bool.hpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VarBoolImpl {
    value: bool,
}

impl VarBoolImpl {
    pub const fn new(initial: bool) -> Self {
        Self { value: initial }
    }

    pub const fn get(&self) -> bool {
        self.value
    }

    pub fn set(&mut self, value: bool) {
        self.value = value;
    }
}

/// Skin variable registry (`VarManager` from `src/var_manager.hpp`).
#[derive(Debug, Default)]
pub struct VarManager {
    vars: Vec<Rc<RefCell<VarBoolImpl>>>,
}

impl VarManager {
    pub fn new() -> Self {
        Self { vars: Vec::new() }
    }

    pub fn register_var(&mut self, var: Rc<RefCell<VarBoolImpl>>) {
        self.vars.push(var);
    }

    pub fn registered_count(&self) -> usize {
        self.vars.len()
    }

    pub fn registered_vars(&self) -> &[Rc<RefCell<VarBoolImpl>>] {
        &self.vars
    }
}

/// Offscreen graphics surface and transparency mask (`OSGraphics` from `src/os_graphics.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsGraphics {
    width: i32,
    height: i32,
    /// Per-pixel transparency mask (`0` = transparent/cleared, `255` = opaque),
    /// allocated when dimensions are non-negative and within bounded surface limits.
    alpha_mask: Vec<u8>,
    cleared_rects: Vec<LayoutRect>,
    drawn_rects: Vec<LayoutRect>,
}

impl OsGraphics {
    const MAX_BACKING_PIXELS: u64 = 4_194_304;

    pub fn new(width: i32, height: i32) -> Self {
        let len = if width > 0 && height > 0 {
            let total = (width as u64).saturating_mul(height as u64);
            if total <= Self::MAX_BACKING_PIXELS {
                total as usize
            } else {
                0
            }
        } else {
            0
        };
        Self {
            width,
            height,
            alpha_mask: vec![0; len],
            cleared_rects: Vec::new(),
            drawn_rects: Vec::new(),
        }
    }

    pub const fn get_width(&self) -> i32 {
        self.width
    }

    pub const fn get_height(&self) -> i32 {
        self.height
    }

    /// Clears the rectangular region `(x, y, width, height)` in the transparency mask.
    pub fn clear(&mut self, x: i32, y: i32, width: i32, height: i32) {
        let req = LayoutRect::new(x, y, width, height);
        self.cleared_rects.push(req);

        if self.alpha_mask.is_empty() || self.width <= 0 || self.height <= 0 {
            return;
        }
        let bounds = LayoutRect::new(0, 0, self.width, self.height);
        if let Some(clipped) = LayoutRect::intersect(&bounds, &req) {
            let stride = self.width as usize;
            let row_start = clipped.x as usize;
            let row_end = row_start + clipped.width as usize;
            for row in clipped.y..(clipped.y + clipped.height) {
                let offset = (row as usize) * stride;
                self.alpha_mask[offset + row_start..offset + row_end].fill(0);
            }
        }
    }

    /// Marks a rectangular region as painted with the given alpha value.
    pub fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, alpha: u8) {
        let req = LayoutRect::new(x, y, width, height);
        self.drawn_rects.push(req);

        if self.alpha_mask.is_empty() || self.width <= 0 || self.height <= 0 {
            return;
        }
        let bounds = LayoutRect::new(0, 0, self.width, self.height);
        if let Some(clipped) = LayoutRect::intersect(&bounds, &req) {
            let stride = self.width as usize;
            let row_start = clipped.x as usize;
            let row_end = row_start + clipped.width as usize;
            for row in clipped.y..(clipped.y + clipped.height) {
                let offset = (row as usize) * stride;
                self.alpha_mask[offset + row_start..offset + row_end].fill(alpha);
            }
        }
    }

    pub fn alpha_at(&self, x: i32, y: i32) -> Option<u8> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || self.alpha_mask.is_empty() {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.alpha_mask.get(idx).copied()
    }

    pub fn cleared_rects(&self) -> &[LayoutRect] {
        &self.cleared_rects
    }

    pub fn drawn_rects(&self) -> &[LayoutRect] {
        &self.drawn_rects
    }
}

/// Top-level window interface consumed by `GenericLayout` (`TopWindow` from `src/top_window.hpp`).
pub trait LayoutWindow {
    fn get_left(&self) -> i32;
    fn get_top(&self) -> i32;
    fn on_control_capture(&mut self, ctrl: &dyn SkinControl);
    fn on_control_release(&mut self, ctrl: &dyn SkinControl);
    fn update_shape(&mut self);
    fn invalidate_rect(&mut self, x: i32, y: i32, width: i32, height: i32);
}

/// Skin control interface consumed by `GenericLayout` (`CtrlGeneric` from `controls/ctrl_generic.hpp`).
pub trait SkinControl {
    fn id(&self) -> u64;
    fn control_type(&self) -> &str;
    fn is_visible(&self) -> bool;
    fn get_position(&self) -> Option<&LayoutPosition>;
    fn set_layout(&mut self, layout_id: u64, position: LayoutPosition);
    fn unset_layout(&mut self);
    fn on_resize(&mut self);
    fn draw(&self, image: &mut OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);
}

/// Concrete reusable `SkinControl` implementation for layout controls and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericControl {
    pub id: u64,
    pub kind: String,
    pub visible: bool,
    pub layout_id: Option<u64>,
    pub position: Option<LayoutPosition>,
    pub resize_count: usize,
    pub draw_calls: RefCell<Vec<LayoutRect>>,
}

impl GenericControl {
    pub fn new(id: u64, kind: impl Into<String>, visible: bool) -> Self {
        Self {
            id,
            kind: kind.into(),
            visible,
            layout_id: None,
            position: None,
            resize_count: 0,
            draw_calls: RefCell::new(Vec::new()),
        }
    }
}

impl SkinControl for GenericControl {
    fn id(&self) -> u64 {
        self.id
    }

    fn control_type(&self) -> &str {
        &self.kind
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn get_position(&self) -> Option<&LayoutPosition> {
        self.position.as_ref()
    }

    fn set_layout(&mut self, layout_id: u64, position: LayoutPosition) {
        self.layout_id = Some(layout_id);
        self.position = Some(position);
    }

    fn unset_layout(&mut self) {
        self.layout_id = None;
    }

    fn on_resize(&mut self) {
        self.resize_count += 1;
    }

    fn draw(&self, image: &mut OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let req = LayoutRect::new(x_dest, y_dest, w, h);
        self.draw_calls.borrow_mut().push(req);
        if let Some(pos) = self.position {
            let ctrl_rect = LayoutRect::new(pos.left, pos.top, pos.get_width(), pos.get_height());
            if let Some(inter) = LayoutRect::intersect(&req, &ctrl_rect) {
                image.fill_rect(inter.x, inter.y, inter.width, inter.height, 255);
            }
        }
    }
}

/// Window anchor owned by a `GenericLayout` (`Anchor` from `src/anchor.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub position: LayoutPosition,
    pub range: i32,
    pub priority: i32,
    pub nb_ctrl_points: usize,
}

impl Anchor {
    pub const fn new(
        position: LayoutPosition,
        range: i32,
        priority: i32,
        nb_ctrl_points: usize,
    ) -> Self {
        Self {
            position,
            range,
            priority,
            nb_ctrl_points,
        }
    }

    pub const fn is_point(&self) -> bool {
        self.nb_ctrl_points == 1
    }

    pub const fn get_position(&self) -> &LayoutPosition {
        &self.position
    }
}

/// Control and its associated z-order layer (`struct LayeredControl` from `generic_layout.hpp`).
#[derive(Clone)]
pub struct LayeredControl {
    pub control: Rc<RefCell<dyn SkinControl>>,
    pub layer: i32,
}

/// Base class for layouts (`GenericLayout` from `modules/gui/skins2/src/generic_layout.cpp`).
pub struct GenericLayout {
    id: u64,
    window: Option<Rc<RefCell<dyn LayoutWindow>>>,
    original_width: i32,
    original_height: i32,
    rect: SkinsRect,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    image: Option<OsGraphics>,
    control_list: Vec<LayeredControl>,
    video_ctrl_set: BTreeSet<u64>,
    anchor_list: Vec<Anchor>,
    visible: bool,
    var_active: Rc<RefCell<VarBoolImpl>>,
    debug_logs: Vec<String>,
}

impl GenericLayout {
    /// Creates a new layout and allocates its offscreen graphics buffer and `"active"` variable.
    pub fn new(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> Self {
        let mut default_mgr = VarManager::new();
        Self::with_var_manager(
            width,
            height,
            min_width,
            max_width,
            min_height,
            max_height,
            &mut default_mgr,
        )
    }

    /// Creates a new layout and registers its `"active"` `VarBoolImpl` in `var_manager`.
    pub fn with_var_manager(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
        var_manager: &mut VarManager,
    ) -> Self {
        let image = Some(OsGraphics::new(width, height));
        let var_active = Rc::new(RefCell::new(VarBoolImpl::new(false)));
        var_manager.register_var(Rc::clone(&var_active));

        Self {
            id: allocate_layout_id(),
            window: None,
            original_width: width,
            original_height: height,
            rect: SkinsRect::new(0, 0, width, height),
            min_width,
            max_width,
            min_height,
            max_height,
            image,
            control_list: Vec::new(),
            video_ctrl_set: BTreeSet::new(),
            anchor_list: Vec::new(),
            visible: false,
            var_active,
            debug_logs: Vec::new(),
        }
    }

    /// Unique runtime identifier for this layout instance.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Attaches (or detaches when `None`) the layout to a parent `TopWindow`.
    pub fn set_window(&mut self, window: Option<Rc<RefCell<dyn LayoutWindow>>>) {
        self.window = window;
    }

    /// Returns the associated window, if any.
    pub fn get_window(&self) -> Option<&Rc<RefCell<dyn LayoutWindow>>> {
        self.window.as_ref()
    }

    /// Forwards a mouse-capture request from a control to the associated window.
    pub fn on_control_capture(&self, ctrl: &dyn SkinControl) {
        if let Some(ref win) = self.window {
            win.borrow_mut().on_control_capture(ctrl);
        }
    }

    /// Forwards a mouse-release request from a control to the associated window.
    pub fn on_control_release(&self, ctrl: &dyn SkinControl) {
        if let Some(ref win) = self.window {
            win.borrow_mut().on_control_release(ctrl);
        }
    }

    /// Adds a control to the layout at `position` and `layer`, keeping `control_list`
    /// sorted in ascending order of `layer` (preserving insertion order within a layer).
    pub fn add_control(
        &mut self,
        control: Option<Rc<RefCell<dyn SkinControl>>>,
        position: &LayoutPosition,
        layer: i32,
    ) {
        let Some(ctrl) = control else {
            self.debug_logs
                .push("adding NULL control in the layout".to_string());
            return;
        };

        let (ctrl_id, is_video) = {
            let mut borrowed = ctrl.borrow_mut();
            borrowed.set_layout(self.id, *position);
            (borrowed.id(), borrowed.control_type() == "video")
        };

        let insert_idx = self
            .control_list
            .iter()
            .position(|entry| layer < entry.layer)
            .unwrap_or(self.control_list.len());

        self.control_list.insert(
            insert_idx,
            LayeredControl {
                control: Rc::clone(&ctrl),
                layer,
            },
        );

        if is_video {
            self.video_ctrl_set.insert(ctrl_id);
        }
    }

    /// Returns the controls in this layout, ordered by layer.
    pub fn get_control_list(&self) -> &[LayeredControl] {
        &self.control_list
    }

    /// Returns the set of `"video"` control IDs registered in this layout.
    pub const fn get_video_control_ids(&self) -> &BTreeSet<u64> {
        &self.video_ctrl_set
    }

    /// Called by a control when its rendered region has changed.
    pub fn on_control_update(
        &mut self,
        ctrl: &dyn SkinControl,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        if !self.visible {
            return;
        }

        let Some(pos) = ctrl.get_position() else {
            return;
        };

        if width > 0 && height > 0 {
            let region = LayoutRect::new(
                pos.get_left().saturating_add(x_offset),
                pos.get_top().saturating_add(y_offset),
                width,
                height,
            );
            let layout = LayoutRect::new(0, 0, self.rect.get_width(), self.rect.get_height());
            if let Some(inter) = LayoutRect::intersect(&layout, &region) {
                self.refresh_rect_with_active(
                    inter.x,
                    inter.y,
                    inter.width,
                    inter.height,
                    Some(ctrl),
                );
            }
        }
    }

    /// Resizes the layout, recreates its offscreen graphics buffer, and notifies controls.
    pub fn resize(&mut self, width: i32, height: i32) {
        if width == self.rect.get_width() && height == self.rect.get_height() {
            return;
        }

        self.rect = SkinsRect::new(0, 0, width, height);

        if self.image.is_some() {
            self.image = Some(OsGraphics::new(width, height));
        }

        for entry in &self.control_list {
            entry.control.borrow_mut().on_resize();
        }
    }

    /// Refreshes the entire layout area.
    pub fn refresh_all(&mut self) {
        self.refresh_rect(0, 0, self.rect.get_width(), self.rect.get_height());
    }

    /// Clears and redraws all visible controls intersecting `(x, y, width, height)`,
    /// then updates the window shape and invalidates that rectangle.
    pub fn refresh_rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.refresh_rect_with_active(x, y, width, height, None);
    }

    fn refresh_rect_with_active(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        active_ctrl: Option<&dyn SkinControl>,
    ) {
        if !self.visible {
            return;
        }

        if let Some(ref mut image) = self.image {
            image.clear(x, y, width, height);

            for entry in &self.control_list {
                if let Ok(ctrl) = entry.control.try_borrow() {
                    if ctrl.is_visible() {
                        ctrl.draw(image, x, y, width, height);
                    }
                } else if let Some(ctrl) = active_ctrl {
                    if ctrl.is_visible() {
                        ctrl.draw(image, x, y, width, height);
                    }
                }
            }
        }

        if let Some(ref win) = self.window {
            let mut win_ref = win.borrow_mut();
            win_ref.update_shape();
            win_ref.invalidate_rect(x, y, width, height);
        }
    }

    /// Returns the list of anchors attached to this layout.
    pub fn get_anchor_list(&self) -> &[Anchor] {
        &self.anchor_list
    }

    /// Adds an anchor to this layout.
    pub fn add_anchor(&mut self, anchor: Anchor) {
        self.anchor_list.push(anchor);
    }

    /// Marks the layout visible and triggers a full refresh.
    pub fn on_show(&mut self) {
        self.visible = true;
        self.refresh_all();
    }

    /// Marks the layout hidden.
    pub fn on_hide(&mut self) {
        self.visible = false;
    }

    /// Returns `true` if two layouts share identical original and min/max size bounds.
    pub fn is_tightly_coupled_with(&self, other: &GenericLayout) -> bool {
        self.original_width == other.original_width
            && self.original_height == other.original_height
            && self.min_width == other.min_width
            && self.max_width == other.max_width
            && self.min_height == other.min_height
            && self.max_height == other.max_height
    }

    /// Returns the image buffer of the layout.
    pub const fn get_image(&self) -> Option<&OsGraphics> {
        self.image.as_ref()
    }

    /// Returns the horizontal screen offset from the parent window, if attached.
    pub fn get_left(&self) -> VlcResult<i32> {
        self.window
            .as_ref()
            .map(|w| w.borrow().get_left())
            .ok_or(VlcError::NoObj)
    }

    /// Returns the vertical screen offset from the parent window, if attached.
    pub fn get_top(&self) -> VlcResult<i32> {
        self.window
            .as_ref()
            .map(|w| w.borrow().get_top())
            .ok_or(VlcError::NoObj)
    }

    pub const fn get_width(&self) -> i32 {
        self.rect.get_width()
    }

    pub const fn get_height(&self) -> i32 {
        self.rect.get_height()
    }

    pub const fn get_rect(&self) -> &SkinsRect {
        &self.rect
    }

    pub const fn get_original_width(&self) -> i32 {
        self.original_width
    }

    pub const fn get_original_height(&self) -> i32 {
        self.original_height
    }

    pub const fn get_min_width(&self) -> i32 {
        self.min_width
    }

    pub const fn get_max_width(&self) -> i32 {
        self.max_width
    }

    pub const fn get_min_height(&self) -> i32 {
        self.min_height
    }

    pub const fn get_max_height(&self) -> i32 {
        self.max_height
    }

    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn get_active_var(&self) -> &Rc<RefCell<VarBoolImpl>> {
        &self.var_active
    }

    pub fn debug_logs(&self) -> &[String] {
        &self.debug_logs
    }
}

impl Drop for GenericLayout {
    fn drop(&mut self) {
        self.image = None;
        self.anchor_list.clear();
        for entry in &self.control_list {
            entry.control.borrow_mut().unset_layout();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWindow {
        left: i32,
        top: i32,
        captured: Vec<u64>,
        released: Vec<u64>,
        shape_updates: usize,
        invalidated: Vec<LayoutRect>,
    }

    impl LayoutWindow for MockWindow {
        fn get_left(&self) -> i32 {
            self.left
        }

        fn get_top(&self) -> i32 {
            self.top
        }

        fn on_control_capture(&mut self, ctrl: &dyn SkinControl) {
            self.captured.push(ctrl.id());
        }

        fn on_control_release(&mut self, ctrl: &dyn SkinControl) {
            self.released.push(ctrl.id());
        }

        fn update_shape(&mut self) {
            self.shape_updates += 1;
        }

        fn invalidate_rect(&mut self, x: i32, y: i32, width: i32, height: i32) {
            self.invalidated
                .push(LayoutRect::new(x, y, width, height));
        }
    }

    #[test]
    fn layout_initialization_and_active_var_registration() {
        let mut var_mgr = VarManager::new();
        let layout = GenericLayout::with_var_manager(320, 240, 160, 640, 120, 480, &mut var_mgr);

        assert!(!layout.is_visible());
        assert_eq!(layout.get_width(), 320);
        assert_eq!(layout.get_height(), 240);
        assert_eq!(layout.get_original_width(), 320);
        assert_eq!(layout.get_original_height(), 240);
        assert_eq!(layout.get_min_width(), 160);
        assert_eq!(layout.get_max_width(), 640);
        assert_eq!(layout.get_min_height(), 120);
        assert_eq!(layout.get_max_height(), 480);
        assert_eq!(var_mgr.registered_count(), 1);
        assert!(!layout.get_active_var().borrow().get());

        let img = layout.get_image().expect("graphics buffer allocated");
        assert_eq!(img.get_width(), 320);
        assert_eq!(img.get_height(), 240);
        assert_eq!(layout.get_left(), Err(VlcError::NoObj));
    }

    #[test]
    fn add_control_layer_order_video_set_and_drop_unset() {
        let c1 = Rc::new(RefCell::new(GenericControl::new(1, "button", true)));
        let c2 = Rc::new(RefCell::new(GenericControl::new(2, "video", true)));
        let c3 = Rc::new(RefCell::new(GenericControl::new(3, "text", true)));
        let c4 = Rc::new(RefCell::new(GenericControl::new(4, "video", false)));

        {
            let mut layout = GenericLayout::new(400, 300, 100, 800, 100, 600);
            let pos = LayoutPosition::new(10, 20, 110, 70);

            layout.add_control(None, &pos, 0);
            assert_eq!(
                layout.debug_logs(),
                &["adding NULL control in the layout".to_string()]
            );

            layout.add_control(Some(c1.clone() as Rc<RefCell<dyn SkinControl>>), &pos, 5);
            layout.add_control(Some(c2.clone() as Rc<RefCell<dyn SkinControl>>), &pos, 1);
            layout.add_control(Some(c3.clone() as Rc<RefCell<dyn SkinControl>>), &pos, 1);
            layout.add_control(Some(c4.clone() as Rc<RefCell<dyn SkinControl>>), &pos, 3);

            let ordered_ids: Vec<(u64, i32)> = layout
                .get_control_list()
                .iter()
                .map(|lc| (lc.control.borrow().id(), lc.layer))
                .collect();
            assert_eq!(ordered_ids, vec![(2, 1), (3, 1), (4, 3), (1, 5)]);
            assert_eq!(c2.borrow().layout_id, Some(layout.id()));
            assert_eq!(
                layout.get_video_control_ids().iter().copied().collect::<Vec<_>>(),
                vec![2, 4]
            );
        }

        // Drop must invoke unset_layout() on every attached control.
        assert_eq!(c1.borrow().layout_id, None);
        assert_eq!(c2.borrow().layout_id, None);
        assert_eq!(c3.borrow().layout_id, None);
        assert_eq!(c4.borrow().layout_id, None);
    }

    #[test]
    fn visibility_and_clipped_control_update() {
        let win = Rc::new(RefCell::new(MockWindow {
            left: 50,
            top: 80,
            ..Default::default()
        }));
        let mut layout = GenericLayout::new(200, 100, 100, 400, 50, 200);
        layout.set_window(Some(win.clone() as Rc<RefCell<dyn LayoutWindow>>));

        let vis_ctrl = Rc::new(RefCell::new(GenericControl::new(10, "panel", true)));
        let hidden_ctrl = Rc::new(RefCell::new(GenericControl::new(11, "panel", false)));
        layout.add_control(
            Some(vis_ctrl.clone() as Rc<RefCell<dyn SkinControl>>),
            &LayoutPosition::new(150, 50, 250, 130),
            0,
        );
        layout.add_control(
            Some(hidden_ctrl.clone() as Rc<RefCell<dyn SkinControl>>),
            &LayoutPosition::new(0, 0, 50, 50),
            1,
        );

        // Hidden layout ignores updates.
        {
            let borrowed = vis_ctrl.borrow();
            layout.on_control_update(&*borrowed, 40, 40, 0, 0);
        }
        assert_eq!(win.borrow().shape_updates, 0);

        // Show triggers full refresh on visible controls only.
        layout.on_show();
        assert!(layout.is_visible());
        assert_eq!(
            *vis_ctrl.borrow().draw_calls.borrow(),
            vec![LayoutRect::new(0, 0, 200, 100)]
        );
        assert!(hidden_ctrl.borrow().draw_calls.borrow().is_empty());
        assert_eq!(win.borrow().shape_updates, 1);
        assert_eq!(
            win.borrow().invalidated,
            vec![LayoutRect::new(0, 0, 200, 100)]
        );

        // Partial update clips against layout bounds (150..200, 50..100).
        {
            let borrowed = vis_ctrl.borrow();
            layout.on_control_update(&*borrowed, 100, 80, 0, 0);
            // Non-positive dimensions and disjoint rects do not refresh.
            layout.on_control_update(&*borrowed, -5, 20, 0, 0);
            layout.on_control_update(&*borrowed, 20, 20, 100, 0);
        }
        assert_eq!(
            win.borrow().invalidated,
            vec![
                LayoutRect::new(0, 0, 200, 100),
                LayoutRect::new(150, 50, 50, 50),
            ]
        );
        assert_eq!(layout.get_left(), Ok(50));
        assert_eq!(layout.get_top(), Ok(80));

        layout.on_hide();
        assert!(!layout.is_visible());
    }

    #[test]
    fn resize_recreates_image_and_notifies_controls() {
        let mut layout = GenericLayout::new(300, 200, 100, 600, 100, 400);
        let ctrl = Rc::new(RefCell::new(GenericControl::new(7, "slider", true)));
        layout.add_control(
            Some(ctrl.clone() as Rc<RefCell<dyn SkinControl>>),
            &LayoutPosition::new(0, 0, 100, 20),
            0,
        );

        // Same dimensions: no-op.
        layout.resize(300, 200);
        assert_eq!(ctrl.borrow().resize_count, 0);

        // New dimensions: recreate buffer and notify controls.
        layout.resize(450, 250);
        assert_eq!(layout.get_width(), 450);
        assert_eq!(layout.get_height(), 250);
        assert_eq!(ctrl.borrow().resize_count, 1);
        let img = layout.get_image().expect("recreated graphics buffer");
        assert_eq!(img.get_width(), 450);
        assert_eq!(img.get_height(), 250);
    }

    #[test]
    fn window_capture_anchors_and_tight_coupling() {
        let win = Rc::new(RefCell::new(MockWindow::default()));
        let mut a = GenericLayout::new(500, 300, 200, 800, 150, 600);
        a.set_window(Some(win.clone() as Rc<RefCell<dyn LayoutWindow>>));

        let ctrl = GenericControl::new(42, "button", true);
        a.on_control_capture(&ctrl);
        a.on_control_release(&ctrl);
        assert_eq!(win.borrow().captured, vec![42]);
        assert_eq!(win.borrow().released, vec![42]);

        let anchor = Anchor::new(LayoutPosition::new(0, 0, 10, 10), 15, 2, 1);
        assert!(anchor.is_point());
        a.add_anchor(anchor);
        assert_eq!(a.get_anchor_list().len(), 1);

        let mut b = GenericLayout::new(500, 300, 200, 800, 150, 600);
        b.resize(600, 350);
        assert!(a.is_tightly_coupled_with(&b));

        let c = GenericLayout::new(500, 300, 201, 800, 150, 600);
        assert!(!a.is_tightly_coupled_with(&c));
    }
}
