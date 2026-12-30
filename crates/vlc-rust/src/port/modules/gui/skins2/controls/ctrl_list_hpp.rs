//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_list.hpp`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream authors: Cyril Deguet, Olivier Teulière
//! Licensed under GPL-2.0-or-later / LGPL-2.1-or-later (matching upstream VLC).

use crate::prelude::*;
use std::fmt;

/// Default scroll step constant from skins2 `CtrlList`.
pub const SCROLL_STEP: f32 = 0.05;

/// Number of pixels inserted between two list rows (`LINE_INTERVAL`).
pub const LINE_INTERVAL: i32 = 1;

/// Custom RTTI control type identifier returned by `CtrlList::get_type()`.
pub const CTRL_LIST_TYPE: &str = "list";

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
        let x2 = (a.x.saturating_add(a.width)).min(b.x.saturating_add(b.width));
        let y2 = (a.y.saturating_add(a.height)).min(b.y.saturating_add(b.height));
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

/// Percentage variable clamped to `[0.0, 1.0]` (`VarPercent`).
#[derive(Debug, Clone, PartialEq)]
pub struct VarPercent {
    value: f64,
}

impl Default for VarPercent {
    fn default() -> Self {
        Self { value: 1.0 }
    }
}

impl VarPercent {
    pub fn new(value: f64) -> Self {
        let mut v = Self { value: 0.0 };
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
}

/// Boolean variable for control visibility (`VarBool`).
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

/// Element stored inside a `VarList` (`VarList::Elem_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VarListElem {
    pub text: String,
    pub selected: bool,
    pub playing: bool,
}

impl VarListElem {
    pub fn new(text: impl Into<String>, selected: bool, playing: bool) -> Self {
        Self {
            text: text.into(),
            selected,
            playing,
        }
    }
}

/// Observable list variable (`VarList`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VarList {
    items: Vec<VarListElem>,
    position: VarPercent,
    last_action_index: Option<usize>,
}

impl VarList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_type(&self) -> &'static str {
        "list"
    }

    pub fn add(&mut self, text: impl Into<String>) {
        self.items.push(VarListElem::new(text, false, false));
    }

    pub fn push_elem(&mut self, elem: VarListElem) {
        self.items.push(elem);
    }

    pub fn del_selected(&mut self) {
        self.items.retain(|e| !e.selected);
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.last_action_index = None;
    }

    pub fn size(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[VarListElem] {
        &self.items
    }

    pub fn items_mut(&mut self) -> &mut [VarListElem] {
        &mut self.items
    }

    pub fn get(&self, index: usize) -> Option<&VarListElem> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut VarListElem> {
        self.items.get_mut(index)
    }

    pub fn get_position_var(&self) -> &VarPercent {
        &self.position
    }

    pub fn get_position_var_mut(&mut self) -> &mut VarPercent {
        &mut self.position
    }

    /// Executes the action associated with the item at `index` (`VarList::action`).
    pub fn action(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "list item index {index} out of range (len={})",
                self.items.len()
            )));
        }
        self.last_action_index = Some(index);
        Ok(())
    }

    pub fn last_action_index(&self) -> Option<usize> {
        self.last_action_index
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

/// Font abstraction used to measure and render list entries (`GenericFont`).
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

/// Key codes handled by `CtrlList` (`KEY_UP`, `KEY_DOWN`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KeyCode {
    Up,
    Down,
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
            Self::Other(s) => s.clone(),
        }
    }
}

/// Observer notification interface matching `Observer<S>` in `observer.hpp`.
pub trait Observer<S> {
    fn on_update(&mut self, subject: &S);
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

/// Skins2 scrollable list control (`CtrlList` in `ctrl_list.hpp`).
#[derive(Debug, Clone)]
pub struct CtrlList {
    /// List variable associated with the control (`m_rList`).
    list: VarList,
    /// Font used to render list items (`m_rFont`).
    font: GenericFont,
    /// Optional background bitmap; when `None`, alternating background colors are used (`m_pBitmap`).
    bitmap: Option<GenericBitmap>,
    /// Normal item text color (`m_fgColor`).
    fg_color: u32,
    /// Currently playing item text color (`m_playColor`).
    play_color: u32,
    /// Alternating row background colors (`m_bgColor1`, `m_bgColor2`).
    bg_color1: u32,
    bg_color2: u32,
    /// Selected row background color (`m_selColor`).
    sel_color: u32,
    /// Index of the last selected item in `list` (`m_pLastSelected`).
    last_selected: Option<usize>,
    /// Cached rendered control image (`m_pImage`).
    image: Option<OSGraphics>,
    /// Index of the first displayed item (`m_lastPos`).
    last_pos: usize,
    /// Optional layout position (`CtrlGeneric::m_pPosition`).
    position: Option<SkinPosition>,
    /// Help text (`CtrlGeneric::m_help`).
    help: String,
    /// Optional visibility variable (`CtrlGeneric::m_pVisible`).
    visible: Option<VarBool>,
    /// Count of layout repaint notifications triggered (`notifyLayout`).
    layout_notifications: usize,
}

impl CtrlList {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        list: VarList,
        font: GenericFont,
        bitmap: Option<GenericBitmap>,
        fg_color: u32,
        play_color: u32,
        bg_color1: u32,
        bg_color2: u32,
        sel_color: u32,
        help: impl Into<String>,
        visible: Option<VarBool>,
    ) -> Self {
        let mut ctrl = Self {
            list,
            font,
            bitmap,
            fg_color,
            play_color,
            bg_color1,
            bg_color2,
            sel_color,
            last_selected: None,
            image: None,
            last_pos: 0,
            position: None,
            help: help.into(),
            visible,
            layout_notifications: 0,
        };
        ctrl.make_image();
        ctrl
    }

    pub fn list(&self) -> &VarList {
        &self.list
    }

    pub fn list_mut(&mut self) -> &mut VarList {
        &mut self.list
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

    pub fn last_pos(&self) -> usize {
        self.last_pos
    }

    pub fn last_selected(&self) -> Option<usize> {
        self.last_selected
    }

    pub fn cached_image(&self) -> Option<&OSGraphics> {
        self.image.as_ref()
    }

    pub fn layout_notifications(&self) -> usize {
        self.layout_notifications
    }

    fn item_height(&self) -> i32 {
        (self.font.get_size() + LINE_INTERVAL).max(1)
    }

    fn notify_layout(&mut self) {
        self.layout_notifications = self.layout_notifications.saturating_add(1);
    }

    /// Called when the underlying `VarList` is modified (`onUpdate(Subject<VarList>&, void*)`).
    pub fn on_update_list(&mut self) {
        self.auto_scroll();
        self.last_selected = None;
    }

    /// Called when the list's `VarPercent` scroll position is modified (`onUpdate(Subject<VarPercent>&, void*)`).
    pub fn on_update_percent(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.get_height();
        let item_height = self.item_height();
        let max_items = (height / item_height).max(0) as usize;

        let mut first_item = 0usize;
        let excess_items = self.list.size() as isize - max_items as isize;
        if excess_items > 0 {
            let pct = self.list.get_position_var().get();
            first_item = ((1.0 - pct) * excess_items as f64)
                .round()
                .clamp(0.0, excess_items as f64) as usize;
        }
        if self.last_pos != first_item {
            self.last_pos = first_item;
            self.make_image();
            self.notify_layout();
        }
    }

    /// Called when the control position is set (`onPositionChange()`).
    pub fn on_position_change(&mut self) {
        self.make_image();
    }

    /// Checks whether the list must be scrolled so the playing item stays visible (`autoScroll()`).
    pub fn auto_scroll(&mut self) {
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.get_height();
        let item_height = self.item_height();
        let max_items = (height / item_height).max(0) as usize;

        let play_index = self.list.items().iter().position(|item| item.playing);
        let should_scroll = match play_index {
            Some(idx) => idx < self.last_pos || idx >= self.last_pos.saturating_add(max_items),
            None => false,
        };
        if should_scroll {
            if let Some(idx) = play_index {
                let len = self.list.size();
                if len > 0 {
                    let target = 1.0 - (idx as f64) / (len as f64);
                    self.list.get_position_var_mut().set(target);
                    self.on_update_percent();
                }
            }
        } else {
            self.make_image();
            self.notify_layout();
        }
    }

    /// Re-renders the offscreen `OSGraphics` buffer for the visible slice (`makeImage()`).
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
        let item_height = self.item_height();
        let mut graphics = OSGraphics::new(width, height);
        let len = self.list.size();
        let start_idx = self.last_pos.min(len);

        if let Some(bmp) = &self.bitmap {
            let scaled = GenericBitmap::with_label(width, height, bmp.label.clone().unwrap_or_default());
            graphics.draw_bitmap(&scaled, 0, 0, 0, 0, width, height, false);

            let mut idx = start_idx;
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = item_height.min(height - y_pos);
                if let Some(item) = self.list.get(idx) {
                    if item.selected {
                        graphics.fill_rect(0, y_pos, width, rect_height, self.sel_color);
                    }
                    idx += 1;
                }
                y_pos += item_height;
            }
        } else {
            let mut bg_color = self.bg_color1;
            let mut idx = start_idx;
            let mut y_pos = 0;
            while y_pos < height {
                let rect_height = item_height.min(height - y_pos);
                if let Some(item) = self.list.get(idx) {
                    let color = if item.selected {
                        self.sel_color
                    } else {
                        bg_color
                    };
                    graphics.fill_rect(0, y_pos, width, rect_height, color);
                    idx += 1;
                } else {
                    graphics.fill_rect(0, y_pos, width, rect_height, bg_color);
                }
                bg_color = if bg_color == self.bg_color1 {
                    self.bg_color2
                } else {
                    self.bg_color1
                };
                y_pos += item_height;
            }
        }

        let mut y_pos = 0;
        for item in self.list.items().iter().skip(start_idx) {
            if y_pos >= height {
                break;
            }
            let color = if item.playing {
                self.play_color
            } else {
                self.fg_color
            };
            let Some(text_bmp) = self.font.draw_string(&item.text, color, width) else {
                return;
            };
            y_pos += item_height - text_bmp.get_height();
            let mut y_src = 0;
            if y_pos < 0 {
                y_src = -y_pos;
                y_pos = 0;
            }
            let line_height = (text_bmp.get_height() - y_src).min(height - y_pos);
            if line_height > 0 {
                graphics.draw_bitmap(
                    &text_bmp,
                    0,
                    y_src,
                    0,
                    y_pos,
                    text_bmp.get_width(),
                    line_height,
                    true,
                );
            }
            y_pos += text_bmp.get_height() - y_src;
        }

        self.image = Some(graphics);
    }

    fn handle_key_down(&mut self, key: KeyCode) {
        let len = self.list.size();
        if len == 0 {
            self.make_image();
            self.notify_layout();
            return;
        }
        match key {
            KeyCode::Up => {
                if let Some(sel) = self.last_selected {
                    if sel > 0 && sel < len {
                        for item in self.list.items_mut() {
                            item.selected = false;
                        }
                        if let Some(prev) = self.list.get_mut(sel - 1) {
                            prev.selected = true;
                        }
                        self.last_selected = Some(sel - 1);
                    }
                } else {
                    for item in self.list.items_mut() {
                        item.selected = false;
                    }
                }
            }
            KeyCode::Down => {
                if let Some(sel) = self.last_selected {
                    if sel + 1 < len {
                        for item in self.list.items_mut() {
                            item.selected = false;
                        }
                        if let Some(next) = self.list.get_mut(sel + 1) {
                            next.selected = true;
                        }
                        self.last_selected = Some(sel + 1);
                    }
                } else {
                    for item in self.list.items_mut() {
                        item.selected = false;
                    }
                }
            }
            KeyCode::Other(_) => {}
        }
        self.make_image();
        self.notify_layout();
    }

    fn apply_range_selection(&mut self, y_pos: isize, preserve_existing: bool) {
        let mut select = false;
        let last_sel = self.last_selected;
        for (index, item) in self.list.items_mut().iter_mut().enumerate() {
            let mut next_select = select;
            if index as isize == y_pos || last_sel == Some(index) {
                if select {
                    next_select = false;
                } else {
                    select = true;
                    next_select = true;
                }
            }
            item.selected = if preserve_existing {
                item.selected || select
            } else {
                select
            };
            select = next_select;
        }
    }
}

impl CtrlGeneric for CtrlList {
    fn handle_event(&mut self, event: &EvtGeneric) {
        match event {
            EvtGeneric::KeyDown(key) => self.handle_key_down(*key),
            EvtGeneric::MouseLeftDown { y, modifiers, .. } => {
                let Some(pos) = self.position else {
                    return;
                };
                let y_pos = self.last_pos as isize
                    + ((*y - pos.get_top()) as isize) / (self.item_height() as isize);

                match (modifiers.ctrl, modifiers.shift) {
                    (true, true) => self.apply_range_selection(y_pos, true),
                    (true, false) => {
                        if y_pos >= 0 {
                            if let Some(item) = self.list.get_mut(y_pos as usize) {
                                item.selected = !item.selected;
                                self.last_selected = Some(y_pos as usize);
                            }
                        }
                    }
                    (false, true) => self.apply_range_selection(y_pos, false),
                    (false, false) => {
                        for (index, item) in self.list.items_mut().iter_mut().enumerate() {
                            if index as isize == y_pos {
                                item.selected = true;
                                self.last_selected = Some(index);
                            } else {
                                item.selected = false;
                            }
                        }
                    }
                }
                self.make_image();
                self.notify_layout();
            }
            EvtGeneric::MouseLeftDblClick { y, .. } => {
                let Some(pos) = self.position else {
                    return;
                };
                let y_pos = self.last_pos as isize
                    + ((*y - pos.get_top()) as isize) / (self.item_height() as isize);
                let mut action_idx = None;
                for (index, item) in self.list.items_mut().iter_mut().enumerate() {
                    if index as isize == y_pos {
                        item.selected = true;
                        self.last_selected = Some(index);
                        action_idx = Some(index);
                    } else {
                        item.selected = false;
                    }
                }
                if let Some(idx) = action_idx {
                    let _ = self.list.action(idx);
                }
                self.make_image();
                self.notify_layout();
            }
            EvtGeneric::Scroll { direction } => {
                let len = self.list.size();
                if len == 0 {
                    return;
                }
                let mut percentage = self.list.get_position_var().get();
                let step = 2.0 / (len as f64);
                match direction {
                    ScrollDirection::Up => percentage += step,
                    ScrollDirection::Down => percentage -= step,
                }
                self.list.get_position_var_mut().set(percentage);
                self.on_update_percent();
            }
            EvtGeneric::Other(_) => {}
        }
    }

    fn mouse_over(&self, x: i32, y: i32) -> bool {
        if let Some(pos) = self.position {
            x >= 0 && x <= pos.get_width() && y >= 0 && y <= pos.get_height()
        } else {
            false
        }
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
        let Some(pos) = self.position else {
            return;
        };
        let height = pos.get_height();
        let item_height = self.item_height();
        let max_items = (height / item_height).max(0) as usize;

        let excess_items = self.list.size() as isize - max_items as isize;
        if excess_items > 0 {
            let new_val = 1.0 - (self.last_pos as f64) / (excess_items as f64);
            if new_val >= 0.0 {
                self.list.get_position_var_mut().set(new_val);
            } else {
                self.last_pos = excess_items as usize;
            }
        }
        self.make_image();
    }

    fn is_focusable(&self) -> bool {
        true
    }

    fn is_scrollable(&self) -> bool {
        true
    }

    fn get_type(&self) -> &'static str {
        CTRL_LIST_TYPE
    }
}

impl Observer<VarList> for CtrlList {
    fn on_update(&mut self, _subject: &VarList) {
        self.on_update_list();
    }
}

impl Observer<VarPercent> for CtrlList {
    fn on_update(&mut self, _subject: &VarPercent) {
        self.on_update_percent();
    }
}

impl fmt::Display for CtrlList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CtrlList(items={}, last_pos={}, help={:?})",
            self.list.size(),
            self.last_pos,
            self.help
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctrl(count: usize, height: i32) -> CtrlList {
        let mut list = VarList::new();
        for i in 0..count {
            list.add(format!("Track {i}"));
        }
        let mut ctrl = CtrlList::new(
            list,
            GenericFont::new(10),
            None,
            0xFFFFFF,
            0x00FF00,
            0x111111,
            0x222222,
            0x336699,
            "Playlist",
            None,
        );
        ctrl.set_position(SkinPosition::new(10, 20, 200, height));
        ctrl
    }

    #[test]
    fn rtti_flags_and_hit_testing() {
        let ctrl = sample_ctrl(3, 55);
        assert!(ctrl.is_focusable());
        assert!(ctrl.is_scrollable());
        assert_eq!(ctrl.get_type(), "list");
        assert!(ctrl.mouse_over(0, 0));
        assert!(ctrl.mouse_over(200, 55));
        assert!(!ctrl.mouse_over(-1, 10));
        assert!(!ctrl.mouse_over(201, 10));
    }

    #[test]
    fn selection_keyboard_and_double_click_action() {
        let mut ctrl = sample_ctrl(4, 55);
        // Click item 1 (row height = 10 + 1 = 11; top = 20 -> y = 32 -> row 1)
        ctrl.handle_event(&EvtGeneric::MouseLeftDown {
            x: 15,
            y: 32,
            modifiers: MouseModifiers::default(),
        });
        assert_eq!(ctrl.last_selected(), Some(1));
        assert!(ctrl.list().get(1).unwrap().selected);
        assert!(!ctrl.list().get(0).unwrap().selected);

        // Key down moves selection to item 2
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Down));
        assert_eq!(ctrl.last_selected(), Some(2));
        assert!(ctrl.list().get(2).unwrap().selected);
        assert!(!ctrl.list().get(1).unwrap().selected);

        // Key up moves selection back to item 1
        ctrl.handle_event(&EvtGeneric::KeyDown(KeyCode::Up));
        assert_eq!(ctrl.last_selected(), Some(1));
        assert!(ctrl.list().get(1).unwrap().selected);

        // Shift+click row 3 selects range 1..=3
        ctrl.handle_event(&EvtGeneric::MouseLeftDown {
            x: 15,
            y: 20 + 3 * 11 + 2,
            modifiers: MouseModifiers {
                ctrl: false,
                shift: true,
            },
        });
        assert!(!ctrl.list().get(0).unwrap().selected);
        assert!(ctrl.list().get(1).unwrap().selected);
        assert!(ctrl.list().get(2).unwrap().selected);
        assert!(ctrl.list().get(3).unwrap().selected);

        // Double click row 2 triggers VarList::action(2)
        ctrl.handle_event(&EvtGeneric::MouseLeftDblClick { x: 15, y: 20 + 2 * 11 + 2 });
        assert_eq!(ctrl.list().last_action_index(), Some(2));
    }

    #[test]
    fn scroll_auto_scroll_resize_and_draw_clipping() {
        // Height 22 -> max_items = 22 / 11 = 2; 6 items -> excess = 4
        let mut ctrl = sample_ctrl(6, 22);
        assert_eq!(ctrl.last_pos(), 0);

        // Scroll down updates VarPercent and advances last_pos
        ctrl.handle_event(&EvtGeneric::Scroll {
            direction: ScrollDirection::Down,
        });
        assert!(ctrl.list().get_position_var().get() < 1.0);
        assert!(ctrl.last_pos() > 0);

        // Mark item 5 as playing and auto-scroll updates position
        ctrl.list_mut().get_mut(5).unwrap().playing = true;
        ctrl.on_update_list();
        assert_eq!(ctrl.last_pos(), 3);

        // Resize taller so excess shrinks and position clamps to excess_items
        ctrl.set_position(SkinPosition::new(10, 20, 200, 44));
        ctrl.on_resize();
        assert_eq!(ctrl.last_pos(), 2);

        // Draw into destination surface with overlapping clip rect
        let mut dest = OSGraphics::new(300, 300);
        ctrl.draw(&mut dest, 0, 0, 100, 100);
        assert_eq!(
            dest.ops,
            vec![DrawOp::DrawGraphics {
                x_src: 0,
                y_src: 0,
                x_dest: 10,
                y_dest: 20,
                width: 90,
                height: 44,
            }]
        );
    }
}
