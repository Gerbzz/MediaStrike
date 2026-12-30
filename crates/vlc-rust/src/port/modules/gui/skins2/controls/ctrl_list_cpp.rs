//! Pure-Rust port of `modules/gui/skins2/controls/ctrl_list.cpp` from `videolan/vlc`.
//!
//! Original C++ implementation:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use std::cell::RefCell;
use std::rc::Rc;

use crate::prelude::*;

/// Default scroll step used by list controls (`SCROLL_STEP`).
pub const SCROLL_STEP: f32 = 0.05;

/// Number of pixels inserted between two lines (`LINE_INTERVAL`).
pub const LINE_INTERVAL: i32 = 1;

/// Key code for Up arrow (`KEY_UP` from `vlc_actions.h`).
pub const KEY_UP: i32 = 0x0022_0000;

/// Key code for Down arrow (`KEY_DOWN` from `vlc_actions.h`).
pub const KEY_DOWN: i32 = 0x0023_0000;

/// Integer rectangle matching `rect` in `modules/gui/skins2/utils/position.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn are_disjunct(r2: Self, r1: Self) -> bool {
        r2.y + r2.height - 1 < r1.y
            || r2.y > r1.y + r1.height - 1
            || r2.x > r1.x + r1.width - 1
            || r2.x + r2.width - 1 < r1.x
    }

    pub fn intersect(r1: Self, r2: Self) -> Option<Self> {
        if Self::are_disjunct(r1, r2) {
            return None;
        }
        let left = r1.x.max(r2.x);
        let right = (r1.x + r1.width - 1).min(r2.x + r2.width - 1);
        let top = r1.y.max(r2.y);
        let bottom = (r1.y + r1.height - 1).min(r2.y + r2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self {
                x: left,
                y: top,
                width,
                height,
            })
        } else {
            None
        }
    }
}

/// Control bounding position matching `Position` in `skins2`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ControlPosition {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl ControlPosition {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub const fn as_rect(self) -> SkinsRect {
        SkinsRect::new(self.left, self.top, self.width, self.height)
    }
}

/// Scroll direction matching `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Mouse button matching `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse action matching `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Keyboard action matching `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KeyAction {
    Down,
    Up,
}

/// Skins2 input/generic event abstraction matching `EvtGeneric`, `EvtKey`, `EvtMouse`, `EvtScroll`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinsEvent {
    Key {
        key: i32,
        action: KeyAction,
        event_str: String,
    },
    Mouse {
        x_pos: i32,
        y_pos: i32,
        button: MouseButton,
        action: MouseAction,
        event_str: String,
    },
    Scroll {
        x_pos: i32,
        y_pos: i32,
        direction: ScrollDirection,
        event_str: String,
    },
    Other(String),
}

impl SkinsEvent {
    pub fn key_down(key: i32) -> Self {
        Self::Key {
            key,
            action: KeyAction::Down,
            event_str: "key:down".to_string(),
        }
    }

    pub fn mouse_left_down(x_pos: i32, y_pos: i32, ctrl: bool, shift: bool) -> Self {
        let mut s = String::from("mouse:left:down");
        if ctrl && shift {
            s.push_str(":ctrl,shift");
        } else if ctrl {
            s.push_str(":ctrl");
        } else if shift {
            s.push_str(":shift");
        }
        Self::Mouse {
            x_pos,
            y_pos,
            button: MouseButton::Left,
            action: MouseAction::Down,
            event_str: s,
        }
    }

    pub fn mouse_left_dblclick(x_pos: i32, y_pos: i32) -> Self {
        Self::Mouse {
            x_pos,
            y_pos,
            button: MouseButton::Left,
            action: MouseAction::DblClick,
            event_str: "mouse:left:dblclick".to_string(),
        }
    }

    pub fn scroll(x_pos: i32, y_pos: i32, direction: ScrollDirection) -> Self {
        let dir = match direction {
            ScrollDirection::Up => "up",
            ScrollDirection::Down => "down",
        };
        Self::Scroll {
            x_pos,
            y_pos,
            direction,
            event_str: format!("scroll:{dir}"),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Key { event_str, .. }
            | Self::Mouse { event_str, .. }
            | Self::Scroll { event_str, .. } => event_str.as_str(),
            Self::Other(s) => s.as_str(),
        }
    }
}

/// Percentage variable matching `VarPercent`.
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
    pub const fn new() -> Self {
        Self {
            value: 0.0,
            step: SCROLL_STEP,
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

    pub fn get_step(&self) -> f32 {
        self.step
    }

    pub fn set_step(&mut self, step: f32) {
        self.step = step;
    }

    pub fn as_vlc_value(&self) -> VlcValue {
        VlcValue::Float(self.value)
    }
}

/// Single element in a `VarList` matching `VarList::Elem_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ListElem {
    pub text: String,
    pub selected: bool,
    pub playing: bool,
}

impl ListElem {
    pub fn new(text: impl Into<String>, selected: bool, playing: bool) -> Self {
        Self {
            text: text.into(),
            selected,
            playing,
        }
    }
}

/// List variable matching `VarList`.
#[derive(Debug, Clone, Default)]
pub struct VarList {
    items: Vec<ListElem>,
    position: Rc<RefCell<VarPercent>>,
    activated_indices: Vec<usize>,
}

impl VarList {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            position: Rc::new(RefCell::new(VarPercent::new())),
            activated_indices: Vec::new(),
        }
    }

    pub fn add(&mut self, text: impl Into<String>) {
        self.items.push(ListElem::new(text, false, false));
    }

    pub fn add_elem(&mut self, elem: ListElem) {
        self.items.push(elem);
    }

    pub fn del_selected(&mut self) {
        self.items.retain(|item| !item.selected);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[ListElem] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut [ListElem] {
        &mut self.items
    }

    pub fn get(&self, index: usize) -> Option<&ListElem> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut ListElem> {
        self.items.get_mut(index)
    }

    pub fn position_var(&self) -> &Rc<RefCell<VarPercent>> {
        &self.position
    }

    /// Execute the action associated with the item at `index`.
    pub fn action(&mut self, index: usize) {
        if index < self.items.len() {
            self.activated_indices.push(index);
        }
    }

    /// Return indices activated via double-click / `action`.
    pub fn activated_indices(&self) -> &[usize] {
        &self.activated_indices
    }
}

/// Bitmap image abstraction matching `GenericBitmap` / `ScaledBitmap`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub text: Option<String>,
    pub color: u32,
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            text: None,
            color: 0,
        }
    }

    pub fn scaled(&self, width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            text: self.text.clone(),
            color: self.color,
        }
    }
}

/// Font rendering trait matching `GenericFont`.
pub trait GenericFont {
    fn size(&self) -> i32;
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<Bitmap>;
}

/// Default monospace-metrics font implementation for headless / pure-Rust rendering.
#[derive(Debug, Clone)]
pub struct SimpleFont {
    pub point_size: i32,
    pub glyph_height: i32,
}

impl SimpleFont {
    pub const fn new(point_size: i32) -> Self {
        Self {
            point_size,
            glyph_height: point_size,
        }
    }
}

impl GenericFont for SimpleFont {
    fn size(&self) -> i32 {
        self.point_size
    }

    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<Bitmap> {
        if max_width < 0 || self.glyph_height <= 0 {
            return None;
        }
        let width = ((text.chars().count() as i32) * (self.point_size.max(1) / 2).max(1))
            .min(max_width.max(0));
        Some(Bitmap {
            width,
            height: self.glyph_height,
            text: Some(text.to_string()),
            color,
        })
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
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        blend: bool,
        bitmap: Bitmap,
    },
    BlitGraphics {
        x_src: i32,
        y_src: i32,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
    },
}

/// Graphics surface matching `OSGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsGraphics {
    pub width: i32,
    pub height: i32,
    pub ops: Vec<DrawOp>,
}

impl OsGraphics {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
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
        bitmap: &Bitmap,
        x_src: i32,
        y_src: i32,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.ops.push(DrawOp::DrawBitmap {
            x_src,
            y_src,
            x_dst,
            y_dst,
            width,
            height,
            blend,
            bitmap: bitmap.clone(),
        });
    }

    pub fn draw_graphics(
        &mut self,
        _src: &OsGraphics,
        x_src: i32,
        y_src: i32,
        x_dst: i32,
        y_dst: i32,
        width: i32,
        height: i32,
    ) {
        self.ops.push(DrawOp::BlitGraphics {
            x_src,
            y_src,
            x_dst,
            y_dst,
            width,
            height,
        });
    }
}

/// Visual styling parameters for [`CtrlList`].
#[derive(Debug, Clone)]
pub struct CtrlListStyle {
    pub fg_color: u32,
    pub play_color: u32,
    pub bg_color1: u32,
    pub bg_color2: u32,
    pub sel_color: u32,
    pub bg_bitmap: Option<Bitmap>,
}

/// Skins2 list control matching `CtrlList` in `ctrl_list.cpp`.
pub struct CtrlList<F: GenericFont> {
    list: Rc<RefCell<VarList>>,
    font: F,
    style: CtrlListStyle,
    help: String,
    position: Option<ControlPosition>,
    last_selected: Option<usize>,
    image: Option<OsGraphics>,
    last_pos: i32,
    layout_notify_count: u64,
}

impl<F: GenericFont> CtrlList<F> {
    /// Construct a new `CtrlList` and perform the initial `makeImage()`.
    pub fn new(
        list: Rc<RefCell<VarList>>,
        font: F,
        style: CtrlListStyle,
        help: impl Into<String>,
        position: Option<ControlPosition>,
    ) -> Self {
        let mut ctrl = Self {
            list,
            font,
            style,
            help: help.into(),
            position,
            last_selected: None,
            image: None,
            last_pos: 0,
            layout_notify_count: 0,
        };
        ctrl.make_image();
        ctrl
    }

    pub fn get_position(&self) -> Option<ControlPosition> {
        self.position
    }

    pub fn set_position(&mut self, position: Option<ControlPosition>) {
        self.position = position;
        self.on_position_change();
    }

    pub fn get_help_text(&self) -> &str {
        &self.help
    }

    pub fn is_focusable(&self) -> bool {
        true
    }

    pub fn is_scrollable(&self) -> bool {
        true
    }

    pub fn get_type(&self) -> &'static str {
        "list"
    }

    pub fn last_pos(&self) -> i32 {
        self.last_pos
    }

    pub fn last_selected(&self) -> Option<usize> {
        self.last_selected
    }

    pub fn image(&self) -> Option<&OsGraphics> {
        self.image.as_ref()
    }

    pub fn layout_notify_count(&self) -> u64 {
        self.layout_notify_count
    }

    fn notify_layout(&mut self) {
        self.layout_notify_count = self.layout_notify_count.saturating_add(1);
    }

    fn item_height(&self) -> i32 {
        self.font.size() + LINE_INTERVAL
    }

    /// Called when the underlying `VarList` is modified (`onUpdate(Subject<VarList>&)`).
    pub fn on_update_list(&mut self) {
        self.auto_scroll();
        self.last_selected = None;
    }

    /// Called when the list's `VarPercent` scroll position changes (`onUpdate(Subject<VarPercent>&)`).
    pub fn on_update_percent(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.height;
        let item_height = self.item_height();
        if item_height <= 0 {
            return;
        }
        let max_items = height / item_height;

        let list_len = self.list.borrow().len() as i32;
        let var_pos_val = self.list.borrow().position_var().borrow().get() as f64;

        let mut first_item = 0;
        let excess_items = list_len - max_items;
        if excess_items > 0 {
            first_item = ((1.0 - var_pos_val) * (excess_items as f64)).round_ties_even() as i32;
        }

        if self.last_pos != first_item {
            self.last_pos = first_item;
            self.make_image();
            self.notify_layout();
        }
    }

    /// Called when the layout is resized (`onResize()`).
    pub fn on_resize(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.height;
        let item_height = self.item_height();
        if item_height <= 0 {
            self.make_image();
            return;
        }
        let max_items = height / item_height;

        let list_len = self.list.borrow().len() as i32;
        let excess_items = list_len - max_items;
        if excess_items > 0 {
            let new_val = 1.0 - (self.last_pos as f64) / (excess_items as f64);
            if new_val >= 0.0 {
                self.list
                    .borrow()
                    .position_var()
                    .borrow_mut()
                    .set(new_val as f32);
            } else {
                self.last_pos = excess_items;
            }
        }

        self.make_image();
    }

    /// Called when the position is set (`onPositionChange()`).
    pub fn on_position_change(&mut self) {
        self.make_image();
    }

    /// Handle an input event (`handleEvent(EvtGeneric&)`).
    pub fn handle_event(&mut self, event: &SkinsEvent) {
        let evt_str = event.as_str();

        if evt_str.contains("key:down") {
            let key = match event {
                SkinsEvent::Key { key, .. } => *key,
                _ => return,
            };

            {
                let mut list = self.list.borrow_mut();
                let len = list.len();
                let items = list.items_mut();
                let mut previous_was_selected = false;

                for idx in 0..len {
                    let next = idx + 1;
                    if key == KEY_UP {
                        if idx != 0 || Some(idx) != self.last_selected {
                            let next_was_selected =
                                next < len && Some(next) == self.last_selected;
                            items[idx].selected = next_was_selected;
                            if next_was_selected {
                                self.last_selected = Some(idx);
                            }
                        }
                    } else if key == KEY_DOWN {
                        if next != len || Some(idx) != self.last_selected {
                            items[idx].selected = previous_was_selected;
                        }
                        if previous_was_selected {
                            self.last_selected = Some(idx);
                            previous_was_selected = false;
                        } else {
                            previous_was_selected = Some(idx) == self.last_selected;
                        }
                    }
                }
            }

            self.make_image();
            self.notify_layout();
        } else if evt_str.contains("mouse:left") {
            let mouse_y = match event {
                SkinsEvent::Mouse { y_pos, .. } => *y_pos,
                _ => return,
            };
            let Some(pos) = self.position else {
                return;
            };
            let item_height = self.item_height();
            if item_height <= 0 {
                return;
            }
            let y_pos = self.last_pos + (mouse_y - pos.top).div_euclid(item_height);

            if evt_str.contains("mouse:left:down:ctrl,shift") {
                let mut list = self.list.borrow_mut();
                let mut select = false;
                for (index, item) in list.items_mut().iter_mut().enumerate() {
                    let mut next_select = select;
                    if index as i32 == y_pos || Some(index) == self.last_selected {
                        if select {
                            next_select = false;
                        } else {
                            select = true;
                            next_select = true;
                        }
                    }
                    item.selected = item.selected || select;
                    select = next_select;
                }
            } else if evt_str.contains("mouse:left:down:ctrl") {
                let mut list = self.list.borrow_mut();
                for (index, item) in list.items_mut().iter_mut().enumerate() {
                    if index as i32 == y_pos {
                        item.selected = !item.selected;
                        self.last_selected = Some(index);
                        break;
                    }
                }
            } else if evt_str.contains("mouse:left:down:shift") {
                let mut list = self.list.borrow_mut();
                let mut select = false;
                for (index, item) in list.items_mut().iter_mut().enumerate() {
                    let mut next_select = select;
                    if index as i32 == y_pos || Some(index) == self.last_selected {
                        if select {
                            next_select = false;
                        } else {
                            select = true;
                            next_select = true;
                        }
                    }
                    item.selected = select;
                    select = next_select;
                }
            } else if evt_str.contains("mouse:left:down") {
                let mut list = self.list.borrow_mut();
                for (index, item) in list.items_mut().iter_mut().enumerate() {
                    if index as i32 == y_pos {
                        item.selected = true;
                        self.last_selected = Some(index);
                    } else {
                        item.selected = false;
                    }
                }
            } else if evt_str.contains("mouse:left:dblclick") {
                let mut activated = None;
                {
                    let mut list = self.list.borrow_mut();
                    for (index, item) in list.items_mut().iter_mut().enumerate() {
                        if index as i32 == y_pos {
                            item.selected = true;
                            self.last_selected = Some(index);
                            activated = Some(index);
                        } else {
                            item.selected = false;
                        }
                    }
                }
                if let Some(idx) = activated {
                    self.list.borrow_mut().action(idx);
                }
            }

            self.make_image();
            self.notify_layout();
        } else if evt_str.contains("scroll") {
            let direction = match event {
                SkinsEvent::Scroll { direction, .. } => *direction,
                _ => return,
            };

            let list_len = self.list.borrow().len();
            if list_len == 0 {
                return;
            }
            let step = 2.0 / (list_len as f64);
            {
                let list = self.list.borrow();
                let mut pos_var = list.position_var().borrow_mut();
                let mut percentage = pos_var.get() as f64;
                match direction {
                    ScrollDirection::Up => percentage += step,
                    ScrollDirection::Down => percentage -= step,
                }
                pos_var.set(percentage as f32);
            }
            self.on_update_percent();
        }
    }

    /// Check whether coordinates are inside the control (`mouseOver(int x, int y)`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        if let Some(pos) = self.position {
            x >= 0 && x <= pos.width && y >= 0 && y <= pos.height
        } else {
            false
        }
    }

    /// Draw the control onto `target` (`draw(OSGraphics&, int, int, int, int)`).
    pub fn draw(&self, target: &mut OsGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        let Some(pos) = self.position else {
            return;
        };
        let Some(img) = self.image.as_ref() else {
            return;
        };
        let region = pos.as_rect();
        let clip = SkinsRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinsRect::intersect(region, clip) {
            target.draw_graphics(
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

    /// Validated draw returning a [`VlcResult`] if position or rendered image is absent.
    pub fn try_draw(
        &self,
        target: &mut OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        if self.position.is_none() || self.image.is_none() {
            return Err(VlcError::NoObj);
        }
        self.draw(target, x_dest, y_dest, w, h);
        Ok(())
    }

    /// Ensure the currently playing item is visible (`autoScroll()`).
    pub fn auto_scroll(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.height;
        let item_height = self.item_height();
        if item_height <= 0 {
            self.make_image();
            self.notify_layout();
            return;
        }
        let max_items = height / item_height;

        let (play_index, list_len) = {
            let list = self.list.borrow();
            let idx = list.items().iter().position(|item| item.playing);
            (idx, list.len())
        };

        if let Some(play_idx) = play_index {
            let play_i32 = play_idx as i32;
            if play_i32 < self.last_pos || play_i32 >= self.last_pos + max_items {
                let target_pct = 1.0 - (play_idx as f32) / (list_len as f32);
                self.list
                    .borrow()
                    .position_var()
                    .borrow_mut()
                    .set(target_pct);
                self.on_update_percent();
                return;
            }
        }

        self.make_image();
        self.notify_layout();
    }

    /// Render the internal control surface (`makeImage()`).
    pub fn make_image(&mut self) {
        self.image = None;

        let Some(pos) = self.position else {
            return;
        };
        let width = pos.width;
        let height = pos.height;
        let item_height = self.item_height();
        if width <= 0 || height <= 0 || item_height <= 0 {
            return;
        }

        let mut canvas = OsGraphics::new(width, height);
        let list = self.list.borrow();
        let start_idx = self.last_pos.max(0) as usize;
        let items = list.items();

        // Draw background
        if let Some(bg_bmp) = &self.style.bg_bitmap {
            let scaled = bg_bmp.scaled(width, height);
            canvas.draw_bitmap(&scaled, 0, 0, 0, 0, scaled.width, scaled.height, false);

            let mut idx = start_idx;
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = item_height.min(height - y_pos);
                if let Some(item) = items.get(idx) {
                    if item.selected {
                        canvas.fill_rect(0, y_pos, width, rect_height, self.style.sel_color);
                    }
                    idx += 1;
                }
                y_pos += item_height;
            }
        } else {
            let mut bg_color = self.style.bg_color1;
            let mut idx = start_idx;
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = item_height.min(height - y_pos);
                if let Some(item) = items.get(idx) {
                    let color = if item.selected {
                        self.style.sel_color
                    } else {
                        bg_color
                    };
                    canvas.fill_rect(0, y_pos, width, rect_height, color);
                    idx += 1;
                } else {
                    canvas.fill_rect(0, y_pos, width, rect_height, bg_color);
                }
                bg_color = if bg_color == self.style.bg_color1 {
                    self.style.bg_color2
                } else {
                    self.style.bg_color1
                };
                y_pos += item_height;
            }
        }

        // Draw visible text items
        let mut y_pos = 0;
        for item in items.iter().skip(start_idx) {
            if y_pos >= height {
                break;
            }
            let color = if item.playing {
                self.style.play_color
            } else {
                self.style.fg_color
            };
            let Some(text_bmp) = self.font.draw_string(&item.text, color, width) else {
                return;
            };
            y_pos += item_height - text_bmp.height;
            let mut y_src = 0;
            if y_pos < 0 {
                y_src = -y_pos;
                y_pos = 0;
            }
            let line_height = (text_bmp.height - y_src).min(height - y_pos);
            canvas.draw_bitmap(
                &text_bmp,
                0,
                y_src,
                0,
                y_pos,
                text_bmp.width,
                line_height,
                true,
            );
            y_pos += text_bmp.height - y_src;
        }

        self.image = Some(canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_list(count: usize) -> Rc<RefCell<VarList>> {
        let mut list = VarList::new();
        for i in 0..count {
            list.add(format!("Track {i}"));
        }
        Rc::new(RefCell::new(list))
    }

    fn default_style() -> CtrlListStyle {
        CtrlListStyle {
            fg_color: 0x00FF_FFFF,
            play_color: 0x0000_FF00,
            bg_color1: 0x0010_1010,
            bg_color2: 0x0020_2020,
            sel_color: 0x0033_6699,
            bg_bitmap: None,
        }
    }

    #[test]
    fn key_navigation_moves_selection_within_bounds() {
        let list = make_test_list(3);
        let pos = ControlPosition::new(0, 0, 200, 60);
        let mut ctrl = CtrlList::new(
            list.clone(),
            SimpleFont::new(10),
            default_style(),
            "Playlist",
            Some(pos),
        );

        assert!(ctrl.is_focusable());
        assert!(ctrl.is_scrollable());
        assert_eq!(ctrl.get_type(), "list");

        // Click item 0
        ctrl.handle_event(&SkinsEvent::mouse_left_down(10, 2, false, false));
        assert_eq!(ctrl.last_selected(), Some(0));
        assert!(list.borrow().get(0).unwrap().selected);
        assert!(!list.borrow().get(1).unwrap().selected);

        // KEY_DOWN moves selection from 0 -> 1 -> 2, and clamps at 2
        ctrl.handle_event(&SkinsEvent::key_down(KEY_DOWN));
        assert_eq!(ctrl.last_selected(), Some(1));
        assert!(!list.borrow().get(0).unwrap().selected);
        assert!(list.borrow().get(1).unwrap().selected);

        ctrl.handle_event(&SkinsEvent::key_down(KEY_DOWN));
        assert_eq!(ctrl.last_selected(), Some(2));
        ctrl.handle_event(&SkinsEvent::key_down(KEY_DOWN));
        assert_eq!(ctrl.last_selected(), Some(2));
        assert!(list.borrow().get(2).unwrap().selected);

        // KEY_UP moves selection back 2 -> 1 -> 0 and clamps at 0
        ctrl.handle_event(&SkinsEvent::key_down(KEY_UP));
        assert_eq!(ctrl.last_selected(), Some(1));
        ctrl.handle_event(&SkinsEvent::key_down(KEY_UP));
        assert_eq!(ctrl.last_selected(), Some(0));
        ctrl.handle_event(&SkinsEvent::key_down(KEY_UP));
        assert_eq!(ctrl.last_selected(), Some(0));
        assert!(list.borrow().get(0).unwrap().selected);
    }

    #[test]
    fn mouse_modifiers_and_double_click_action() {
        let list = make_test_list(5);
        // item_height = 9 + 1 = 10
        let pos = ControlPosition::new(10, 20, 200, 50);
        let mut ctrl = CtrlList::new(
            list.clone(),
            SimpleFont::new(9),
            default_style(),
            "Playlist",
            Some(pos),
        );

        // Select item 1
        ctrl.handle_event(&SkinsEvent::mouse_left_down(15, 20 + 12, false, false));
        assert_eq!(ctrl.last_selected(), Some(1));

        // Shift-click item 3 selects range 1..=3
        ctrl.handle_event(&SkinsEvent::mouse_left_down(15, 20 + 35, false, true));
        let selected: Vec<bool> = list.borrow().items().iter().map(|e| e.selected).collect();
        assert_eq!(selected, vec![false, true, true, true, false]);

        // Ctrl-click item 2 toggles it off while keeping others
        ctrl.handle_event(&SkinsEvent::mouse_left_down(15, 20 + 25, true, false));
        let selected: Vec<bool> = list.borrow().items().iter().map(|e| e.selected).collect();
        assert_eq!(selected, vec![false, true, false, true, false]);

        // Double-click item 4 activates it
        ctrl.handle_event(&SkinsEvent::mouse_left_dblclick(15, 20 + 41));
        assert_eq!(list.borrow().activated_indices(), &[4]);
        let selected: Vec<bool> = list.borrow().items().iter().map(|e| e.selected).collect();
        assert_eq!(selected, vec![false, false, false, false, true]);
    }

    #[test]
    fn auto_scroll_and_resize_preserve_visible_window() {
        let list = make_test_list(10);
        list.borrow_mut().get_mut(8).unwrap().playing = true;
        // item_height = 10, height = 30 -> max_items = 3, excess = 7
        let pos = ControlPosition::new(0, 0, 120, 30);
        let mut ctrl = CtrlList::new(
            list.clone(),
            SimpleFont::new(9),
            default_style(),
            "",
            Some(pos),
        );

        ctrl.on_update_list();
        assert!(ctrl.last_pos() > 0);
        let saved_pos = ctrl.last_pos();

        // Resizing to fit 5 items adjusts VarPercent so last_pos remains valid
        ctrl.set_position(Some(ControlPosition::new(0, 0, 120, 50)));
        ctrl.on_resize();
        assert!(ctrl.last_pos() <= saved_pos);
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(120, 50));
        assert!(!ctrl.mouse_over(121, 50));
    }

    #[test]
    fn draw_clips_to_intersection_and_renders_items() {
        let list = make_test_list(2);
        list.borrow_mut().get_mut(1).unwrap().playing = true;
        let pos = ControlPosition::new(10, 10, 100, 22);
        let ctrl = CtrlList::new(
            list,
            SimpleFont::new(10),
            default_style(),
            "",
            Some(pos),
        );

        let img = ctrl.image().expect("rendered image");
        // 2 background rows + 2 text bitmaps = 4 draw ops
        assert_eq!(img.ops.len(), 4);

        let mut screen = OsGraphics::new(200, 200);
        assert!(ctrl.try_draw(&mut screen, 15, 12, 20, 10).is_ok());
        assert_eq!(
            screen.ops,
            vec![DrawOp::BlitGraphics {
                x_src: 5,
                y_src: 2,
                x_dst: 15,
                y_dst: 12,
                width: 20,
                height: 10,
            }]
        );
    }
}
