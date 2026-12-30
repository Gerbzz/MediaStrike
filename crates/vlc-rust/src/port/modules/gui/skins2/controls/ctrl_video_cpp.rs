//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_video.cpp`
//! (and its paired declaration `modules/gui/skins2/controls/ctrl_video.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_video.cpp` (~248 LOC)
//! - Copyright (C) 2004 the VideoLAN team (Author: Cyril Deguet)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC media player)
//!
//! Implements the skins2 video display control (`CtrlVideo`), managing layout
//! alignment offsets, video output window (`VoutWindow`) attachment/detachment,
//! auto-resize coordination with `WindowManager`, black-backdrop clipping in
//! `draw`, and visibility/layout/fullscreen observer state transitions that
//! drive `VoutManager` vout requests and discards.

use std::fmt;

use crate::prelude::*;

/// Direction of a window/layout resize operation (`WindowManager::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ResizeDirection {
    /// Resize East (right edge).
    ResizeE,
    /// Resize South-East (bottom-right corner).
    ResizeSE,
    /// Resize South (bottom edge).
    ResizeS,
    /// No active resize direction.
    None,
}

/// Reference corner for `Position` coordinates (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Axis-aligned integer rectangle mirroring `skins2` `rect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` if `inner` is fully included within `outer`.
    pub const fn is_included(inner: Rect, outer: Rect) -> bool {
        let x1 = outer.x as i64;
        let y1 = outer.y as i64;
        let x2 = inner.x as i64;
        let y2 = inner.y as i64;
        x2 >= x1
            && x2 + inner.width as i64 <= x1 + outer.width as i64
            && y2 >= y1
            && y2 + inner.height as i64 <= y1 + outer.height as i64
    }

    /// Returns `true` if `rect2` and `rect1` have no overlapping pixels.
    pub const fn are_disjunct(rect2: Rect, rect1: Rect) -> bool {
        if rect1.width <= 0 || rect1.height <= 0 || rect2.width <= 0 || rect2.height <= 0 {
            return true;
        }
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
    pub const fn intersect(rect1: Rect, rect2: Rect) -> Option<Rect> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let x1 = rect1.x as i64;
        let y1 = rect1.y as i64;
        let r1 = x1 + rect1.width as i64 - 1;
        let b1 = y1 + rect1.height as i64 - 1;

        let x2 = rect2.x as i64;
        let y2 = rect2.y as i64;
        let r2 = x2 + rect2.width as i64 - 1;
        let b2 = y2 + rect2.height as i64 - 1;

        let left = if x1 > x2 { x1 } else { x2 };
        let right = if r1 < r2 { r1 } else { r2 };
        let top = if y1 > y2 { y1 } else { y2 };
        let bottom = if b1 < b2 { b1 } else { b2 };

        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Rect {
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
    pub const fn join(rect1: Rect, rect2: Rect) -> Option<Rect> {
        let x1 = rect1.x as i64;
        let y1 = rect1.y as i64;
        let r1 = x1 + rect1.width as i64 - 1;
        let b1 = y1 + rect1.height as i64 - 1;

        let x2 = rect2.x as i64;
        let y2 = rect2.y as i64;
        let r2 = x2 + rect2.width as i64 - 1;
        let b2 = y2 + rect2.height as i64 - 1;

        let left = if x1 < x2 { x1 } else { x2 };
        let right = if r1 > r2 { r1 } else { r2 };
        let top = if y1 < y2 { y1 } else { y2 };
        let bottom = if b1 > b2 { b1 } else { b2 };

        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Rect {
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

/// Relative position of a control within a parent layout box (`Position`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
    pub x_ratio: f64,
    pub y_ratio: f64,
}

impl Position {
    /// Creates a new `Position` relative to `container`, matching `Position::Position`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        container: Rect,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        let x_ratio = if x_keep_ratio {
            let free_space = container.width - (right - left);
            if free_space != 0 {
                left as f64 / free_space as f64
            } else {
                0.5
            }
        } else {
            0.0
        };

        let y_ratio = if y_keep_ratio {
            let free_space = container.height - (bottom - top);
            if free_space != 0 {
                top as f64 / free_space as f64
            } else {
                0.5
            }
        } else {
            0.0
        };

        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            x_ratio,
            y_ratio,
        }
    }

    /// Convenience constructor for a control anchored top-left with fixed margins
    /// inside `container` whose bottom-right corner follows `RightBottom` so it
    /// expands/shrinks along with the layout.
    pub fn anchored_to_layout(
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        container: Rect,
    ) -> Self {
        let right_offset = (left + width) - container.width;
        let bottom_offset = (top + height) - container.height;
        Self::new(
            left,
            top,
            right_offset,
            bottom_offset,
            container,
            PositionRef::LeftTop,
            PositionRef::RightBottom,
            false,
            false,
        )
    }

    /// Convenience constructor for a fixed-bounds control anchored to `LeftTop`.
    pub fn fixed(left: i32, top: i32, width: i32, height: i32) -> Self {
        let right = left + width - 1;
        let bottom = top + height - 1;
        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top: PositionRef::LeftTop,
            ref_right_bottom: PositionRef::LeftTop,
            x_keep_ratio: false,
            y_keep_ratio: false,
            x_ratio: 0.0,
            y_ratio: 0.0,
        }
    }

    pub fn left_in(&self, container: Rect) -> i32 {
        if self.x_keep_ratio {
            let free_space = container.width - (self.right - self.left);
            container.x + (self.x_ratio * free_space as f64) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::LeftBottom => container.x + self.left,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    container.x + container.width + self.left - 1
                }
            }
        }
    }

    pub fn top_in(&self, container: Rect) -> i32 {
        if self.y_keep_ratio {
            let free_space = container.height - (self.bottom - self.top);
            container.y + (self.y_ratio * free_space as f64) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::RightTop => container.y + self.top,
                PositionRef::RightBottom | PositionRef::LeftBottom => {
                    container.y + container.height + self.top - 1
                }
            }
        }
    }

    pub fn right_in(&self, container: Rect) -> i32 {
        if self.x_keep_ratio {
            self.left_in(container) + self.right - self.left
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::LeftBottom => container.x + self.right,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    container.x + container.width + self.right - 1
                }
            }
        }
    }

    pub fn bottom_in(&self, container: Rect) -> i32 {
        if self.y_keep_ratio {
            self.top_in(container) + self.bottom - self.top
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::RightTop => container.y + self.bottom,
                PositionRef::LeftBottom | PositionRef::RightBottom => {
                    container.y + container.height + self.bottom - 1
                }
            }
        }
    }

    pub fn width_in(&self, container: Rect) -> i32 {
        self.right_in(container) - self.left_in(container) + 1
    }

    pub fn height_in(&self, container: Rect) -> i32 {
        self.bottom_in(container) - self.top_in(container) + 1
    }

    pub fn rect_in(&self, container: Rect) -> Rect {
        Rect::new(
            self.left_in(container),
            self.top_in(container),
            self.width_in(container),
            self.height_in(container),
        )
    }
}

/// Abstract graphics surface mirroring `OSGraphics` used by `CtrlVideo::draw`.
pub trait OsGraphics {
    fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u32);
}

/// Recorded `fill_rect` call on an `OsGraphics` surface.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FillRectCall {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub color: u32,
}

/// In-memory `OsGraphics` implementation recording draw operations.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RecordingGraphics {
    pub fills: Vec<FillRectCall>,
}

impl RecordingGraphics {
    pub fn new() -> Self {
        Self::default()
    }
}

impl OsGraphics for RecordingGraphics {
    fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u32) {
        self.fills.push(FillRectCall {
            x,
            y,
            width,
            height,
            color,
        });
    }
}

/// Generic UI event passed to `CtrlVideo::handle_event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GenericEvent {
    Key { key_code: i32 },
    Scroll { delta: i32 },
    Motion { x: i32, y: i32 },
    Mouse { x: i32, y: i32, button: u8 },
    Other(String),
}

/// Observed boolean variables wired to `CtrlVideo::onUpdate`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoSubject {
    Visible,
    LayoutActive,
    WindowVisible,
    Fullscreen,
}

/// Embedded video output window (`VoutWindow`) managed by `CtrlVideo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutWindow {
    pub id: usize,
    pub original_width: i32,
    pub original_height: i32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub visible: bool,
    pub ctrl_video_id: Option<usize>,
    pub move_count: u64,
    pub resize_count: u64,
    pub show_count: u64,
}

impl VoutWindow {
    pub fn new(id: usize, original_width: i32, original_height: i32) -> Self {
        Self {
            id,
            original_width,
            original_height,
            x: 0,
            y: 0,
            width: original_width,
            height: original_height,
            visible: false,
            ctrl_video_id: None,
            move_count: 0,
            resize_count: 0,
            show_count: 0,
        }
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        self.move_count += 1;
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.resize_count += 1;
    }

    pub fn show(&mut self) {
        self.visible = true;
        self.show_count += 1;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn set_ctrl_video(&mut self, ctrl_id: Option<usize>) {
        self.ctrl_video_id = ctrl_id;
    }

    pub fn original_width(&self) -> i32 {
        self.original_width
    }

    pub fn original_height(&self) -> i32 {
        self.original_height
    }
}

/// Skin layout state (`GenericLayout`) hosting `CtrlVideo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericLayout {
    pub id: usize,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub repaint_notifications: u64,
}

impl GenericLayout {
    pub fn new(id: usize, width: i32, height: i32, active: bool) -> Self {
        Self {
            id,
            left: 0,
            top: 0,
            width,
            height,
            active,
            repaint_notifications: 0,
        }
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.left, self.top, self.width, self.height)
    }

    pub fn notify(&mut self) {
        self.repaint_notifications += 1;
    }
}

/// Top-level skin window (`TopWindow`) associated with the control's layout.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TopWindow {
    pub id: usize,
    pub visible: bool,
    pub shown_count: u64,
}

impl TopWindow {
    pub fn new(id: usize, visible: bool) -> Self {
        Self {
            id,
            visible,
            shown_count: 0,
        }
    }

    pub fn show(&mut self) {
        self.visible = true;
        self.shown_count += 1;
    }
}

/// Recorded window-manager operations issued by `CtrlVideo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WindowManagerEvent {
    ShowWindow { window_id: usize },
    StartResize { layout_id: usize, direction: ResizeDirection },
    Resize { layout_id: usize, width: i32, height: i32 },
    StopResize,
}

/// Skins2 window manager subset used by `CtrlVideo`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WindowManager {
    pub active_resize: Option<(usize, ResizeDirection)>,
    pub events: Vec<WindowManagerEvent>,
}

impl WindowManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn show(&mut self, window: &mut TopWindow) {
        window.show();
        self.events.push(WindowManagerEvent::ShowWindow {
            window_id: window.id,
        });
    }

    pub fn start_resize(&mut self, layout: &GenericLayout, direction: ResizeDirection) {
        self.active_resize = Some((layout.id, direction));
        self.events.push(WindowManagerEvent::StartResize {
            layout_id: layout.id,
            direction,
        });
    }

    pub fn resize(&mut self, layout: &mut GenericLayout, width: i32, height: i32) {
        layout.width = width;
        layout.height = height;
        self.events.push(WindowManagerEvent::Resize {
            layout_id: layout.id,
            width,
            height,
        });
    }

    pub fn stop_resize(&mut self) {
        self.active_resize = None;
        self.events.push(WindowManagerEvent::StopResize);
    }
}

/// Actions sent by `CtrlVideo` to `VoutManager`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VoutManagerAction {
    RegisterCtrlVideo(usize),
    RequestVout(usize),
    DiscardVout(usize),
}

/// Skins2 `VoutManager` event/registration tracker.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VoutManager {
    pub registered_ctrls: Vec<usize>,
    pub actions: Vec<VoutManagerAction>,
}

impl VoutManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_ctrl_video(&mut self, ctrl_id: usize) {
        if !self.registered_ctrls.contains(&ctrl_id) {
            self.registered_ctrls.push(ctrl_id);
        }
        self.actions.push(VoutManagerAction::RegisterCtrlVideo(ctrl_id));
    }

    pub fn request_vout(&mut self, ctrl_id: usize) {
        self.actions.push(VoutManagerAction::RequestVout(ctrl_id));
    }

    pub fn discard_vout(&mut self, ctrl_id: usize) {
        self.actions.push(VoutManagerAction::DiscardVout(ctrl_id));
    }
}

/// Runtime environment connecting `CtrlVideo` with `VlcProc`, `WindowManager`,
/// `VoutManager`, and configuration (`qt-video-autoresize`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinsEnvironment {
    pub fullscreen: bool,
    /// Mirrors `config_FindConfig("qt-video-autoresize")` + `var_InheritBool`.
    pub qt_video_autoresize: Option<bool>,
    pub layout: GenericLayout,
    pub window: TopWindow,
    pub window_manager: WindowManager,
    pub vout_manager: VoutManager,
    pub debug_logs: Vec<String>,
}

impl SkinsEnvironment {
    pub fn new(layout: GenericLayout, window: TopWindow) -> Self {
        Self {
            fullscreen: false,
            qt_video_autoresize: None,
            layout,
            window,
            window_manager: WindowManager::new(),
            vout_manager: VoutManager::new(),
            debug_logs: Vec::new(),
        }
    }

    pub fn log_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }
}

/// Video control (`CtrlVideo`) for VLC's skins2 interface.
#[derive(Debug, Clone, PartialEq)]
pub struct CtrlVideo {
    id: usize,
    help: String,
    /// `None` means always visible (matching `CtrlGeneric` with `pVisible == NULL`).
    visible_var: Option<bool>,
    auto_resize: bool,
    x_shift: i32,
    y_shift: i32,
    position: Option<Position>,
    layout_attached: bool,
    observing_fullscreen: bool,
    observing_layout_active: bool,
    observing_window_visible: bool,
    vout_window: Option<VoutWindow>,
}

impl CtrlVideo {
    /// Constructs a new `CtrlVideo`, observing fullscreen and applying the
    /// `qt-video-autoresize` configuration override when explicitly disabled.
    pub fn new(
        id: usize,
        env: &SkinsEnvironment,
        auto_resize: bool,
        help: impl Into<String>,
        visible_var: Option<bool>,
    ) -> Self {
        // If global parameter is present and set to false, override skins behavior.
        let effective_auto_resize = match env.qt_video_autoresize {
            Some(false) => false,
            _ => auto_resize,
        };

        Self {
            id,
            help: help.into(),
            visible_var,
            auto_resize: effective_auto_resize,
            x_shift: 0,
            y_shift: 0,
            position: None,
            layout_attached: false,
            observing_fullscreen: true,
            observing_layout_active: false,
            observing_window_visible: false,
            vout_window: None,
        }
    }

    /// Releases the fullscreen observer (mirrors `CtrlVideo::~CtrlVideo`).
    pub fn teardown(&mut self) {
        self.observing_fullscreen = false;
    }

    /// Custom RTTI control type string (`"video"`).
    pub const fn get_type(&self) -> &'static str {
        "video"
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn help_text(&self) -> &str {
        &self.help
    }

    pub fn auto_resize(&self) -> bool {
        self.auto_resize
    }

    pub fn x_shift(&self) -> i32 {
        self.x_shift
    }

    pub fn y_shift(&self) -> i32 {
        self.y_shift
    }

    pub fn position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    pub fn vout_window(&self) -> Option<&VoutWindow> {
        self.vout_window.as_ref()
    }

    pub fn vout_window_mut(&mut self) -> Option<&mut VoutWindow> {
        self.vout_window.as_mut()
    }

    pub fn is_observing_fullscreen(&self) -> bool {
        self.observing_fullscreen
    }

    pub fn is_observing_layout_active(&self) -> bool {
        self.observing_layout_active
    }

    pub fn is_observing_window_visible(&self) -> bool {
        self.observing_window_visible
    }

    pub fn is_visible(&self) -> bool {
        self.visible_var.unwrap_or(true)
    }

    pub fn set_visible(&mut self, visible: bool) {
        if let Some(ref mut v) = self.visible_var {
            *v = visible;
        }
    }

    /// Event handler (`CtrlVideo::handleEvent`): intentionally a no-op.
    pub fn handle_event(&mut self, _event: &GenericEvent) {}

    /// Hit test (`CtrlVideo::mouseOver`): video controls always return `false`.
    pub const fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Repositions and resizes the attached `VoutWindow` after a layout resize.
    pub fn on_resize(&mut self, layout: &GenericLayout) {
        if let (Some(pos), Some(vout)) = (&self.position, &mut self.vout_window) {
            let r = pos.rect_in(layout.rect());
            vout.move_to(r.x, r.y);
            vout.resize(r.width, r.height);
        }
    }

    /// Computes the difference between layout dimensions and video control dimensions.
    pub fn on_position_change(&mut self, layout: &GenericLayout) {
        if let Some(pos) = &self.position {
            let layout_rect = layout.rect();
            self.x_shift = layout.width - pos.width_in(layout_rect);
            self.y_shift = layout.height - pos.height_in(layout_rect);
        }
    }

    /// Draws a black backdrop rectangle under the video control to prevent
    /// transparency artifacts, and ensures an attached `VoutWindow` is shown.
    pub fn draw<G: OsGraphics>(
        &mut self,
        image: &mut G,
        layout: &GenericLayout,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        if let Some(pos) = &self.position {
            let region = pos.rect_in(layout.rect());
            let clip = Rect::new(x_dest, y_dest, w, h);
            if let Some(inter) = Rect::intersect(region, clip) {
                image.fill_rect(inter.x, inter.y, inter.width, inter.height, 0);
            }
        }

        if let Some(vout) = &mut self.vout_window {
            vout.show();
        }
    }

    /// Attaches the control to a layout and position, registers observers, and
    /// registers this control with `VoutManager`.
    pub fn set_layout(&mut self, position: Position, env: &mut SkinsEnvironment) {
        self.position = Some(position);
        self.layout_attached = true;
        self.on_position_change(&env.layout);

        self.observing_layout_active = true;
        self.observing_window_visible = true;

        env.vout_manager.register_ctrl_video(self.id);

        let useable = self.is_useable(env);
        env.log_dbg(format!(
            "New VideoControl detected({}), usability={}",
            self.id,
            if useable { "true" } else { "false" }
        ));
    }

    /// Detaches layout/window observers and clears layout association.
    pub fn unset_layout(&mut self) {
        self.observing_layout_active = false;
        self.observing_window_visible = false;
        self.layout_attached = false;
        self.position = None;
    }

    /// Resizes the layout and attached `VoutWindow` to accommodate a new video size
    /// when `auto_resize` is enabled.
    pub fn resize_control(&mut self, width: i32, height: i32, env: &mut SkinsEnvironment) {
        if !self.auto_resize {
            return;
        }

        let Some(pos) = self.position else {
            return;
        };

        let cur_rect = pos.rect_in(env.layout.rect());
        if width != cur_rect.width || height != cur_rect.height {
            let new_width = width + self.x_shift;
            let new_height = height + self.y_shift;

            env.window_manager
                .start_resize(&env.layout, ResizeDirection::ResizeSE);
            env.window_manager
                .resize(&mut env.layout, new_width, new_height);
            env.window_manager.stop_resize();

            if let Some(vout) = &mut self.vout_window {
                let updated = pos.rect_in(env.layout.rect());
                vout.resize(updated.width, updated.height);
                vout.move_to(updated.x, updated.y);
            }
        }
    }

    /// Handles changes to observed boolean variables (`Visible`, `LayoutActive`,
    /// `WindowVisible`, `Fullscreen`) and requests/discards vouts accordingly.
    pub fn on_update(&mut self, subject: VideoSubject, env: &mut SkinsEnvironment) {
        match subject {
            VideoSubject::Visible => {
                env.log_dbg(format!(
                    "VideoCtrl({}) : control visibility changed ({})",
                    self.id,
                    i32::from(self.is_visible())
                ));
                env.layout.notify();
            }
            VideoSubject::LayoutActive => {
                env.log_dbg(format!(
                    "VideoCtrl({}) : Active Layout changed ({})",
                    self.id,
                    i32::from(env.layout.active)
                ));
            }
            VideoSubject::WindowVisible => {
                env.log_dbg(format!(
                    "VideoCtrl({}) : Window visibility changed ({})",
                    self.id,
                    i32::from(env.window.visible)
                ));
            }
            VideoSubject::Fullscreen => {
                env.log_dbg(format!(
                    "VideoCtrl({}) : fullscreen toggled ({})",
                    self.id,
                    i32::from(env.fullscreen)
                ));
            }
        }

        if self.is_useable(env) && !self.is_used() {
            env.vout_manager.request_vout(self.id);
        } else if !self.is_useable(env) && self.is_used() {
            env.vout_manager.discard_vout(self.id);
        }
    }

    /// Attaches a `VoutWindow` to this video control, showing its top-level window
    /// and optionally resizing the layout when `auto_resize` is enabled.
    pub fn attach_vout_window(
        &mut self,
        mut vout_window: VoutWindow,
        width: i32,
        height: i32,
        env: &mut SkinsEnvironment,
    ) {
        let resolved_width = if width < 0 {
            vout_window.original_width()
        } else {
            width
        };
        let resolved_height = if height < 0 {
            vout_window.original_height()
        } else {
            height
        };

        env.window_manager.show(&mut env.window);

        if self.auto_resize && resolved_width != 0 && resolved_height != 0 {
            let new_width = resolved_width + self.x_shift;
            let new_height = resolved_height + self.y_shift;

            env.window_manager
                .start_resize(&env.layout, ResizeDirection::ResizeSE);
            env.window_manager
                .resize(&mut env.layout, new_width, new_height);
            env.window_manager.stop_resize();
        }

        vout_window.set_ctrl_video(Some(self.id));
        self.vout_window = Some(vout_window);
    }

    /// Detaches the current `VoutWindow` from this control.
    pub fn detach_vout_window(&mut self) -> Option<VoutWindow> {
        let mut vout = self.vout_window.take()?;
        vout.set_ctrl_video(None);
        Some(vout)
    }

    /// Returns `true` when visibility, active layout, visible window, and
    /// non-fullscreen requirements are all satisfied.
    pub fn is_useable(&self, env: &SkinsEnvironment) -> bool {
        self.is_visible()
            && self.layout_attached
            && env.layout.active
            && env.window.visible
            && !env.fullscreen
    }

    /// Returns `true` when a `VoutWindow` is currently attached.
    pub fn is_used(&self) -> bool {
        self.vout_window.is_some()
    }
}

impl fmt::Display for CtrlVideo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "CtrlVideo(id={}, type={}, auto_resize={}, used={})",
            self.id,
            self.get_type(),
            self.auto_resize,
            self.is_used()
        )
    }
}

impl Drop for CtrlVideo {
    fn drop(&mut self) {
        self.teardown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_env(layout_w: i32, layout_h: i32) -> SkinsEnvironment {
        SkinsEnvironment::new(
            GenericLayout::new(1, layout_w, layout_h, true),
            TopWindow::new(1, true),
        )
    }

    #[test]
    fn config_autoresize_override_and_rtti() {
        let mut env = make_env(800, 600);
        let ctrl_default = CtrlVideo::new(10, &env, true, "video", None);
        assert!(ctrl_default.auto_resize());
        assert_eq!(ctrl_default.get_type(), "video");
        assert!(ctrl_default.is_visible());
        assert!(ctrl_default.is_observing_fullscreen());
        assert!(!ctrl_default.mouse_over(10, 10));

        env.qt_video_autoresize = Some(false);
        let ctrl_overridden = CtrlVideo::new(11, &env, true, "video", Some(false));
        assert!(!ctrl_overridden.auto_resize());
        assert!(!ctrl_overridden.is_visible());
    }

    #[test]
    fn layout_shift_attach_and_resize_control() {
        let mut env = make_env(800, 600);
        let mut ctrl = CtrlVideo::new(1, &env, true, "main video", None);
        let pos = Position::anchored_to_layout(10, 40, 640, 480, env.layout.rect());
        ctrl.set_layout(pos, &mut env);

        assert_eq!(ctrl.x_shift(), 160);
        assert_eq!(ctrl.y_shift(), 120);
        assert_eq!(
            env.vout_manager.actions,
            vec![VoutManagerAction::RegisterCtrlVideo(1)]
        );

        // Negative size falls back to original_width / original_height (1280x720)
        let vout = VoutWindow::new(7, 1280, 720);
        ctrl.attach_vout_window(vout, -1, -1, &mut env);
        assert!(ctrl.is_used());
        assert_eq!(env.layout.width, 1280 + 160);
        assert_eq!(env.layout.height, 720 + 120);
        assert_eq!(ctrl.vout_window().unwrap().ctrl_video_id, Some(1));

        // Now resize video control to 1920x1080 -> layout becomes 2080x1200, vout becomes 1920x1080 at (10, 40)
        ctrl.resize_control(1920, 1080, &mut env);
        assert_eq!(env.layout.width, 2080);
        assert_eq!(env.layout.height, 1200);
        let vout_after = ctrl.vout_window().unwrap();
        assert_eq!(vout_after.x, 10);
        assert_eq!(vout_after.y, 40);
        assert_eq!(vout_after.width, 1920);
        assert_eq!(vout_after.height, 1080);

        let detached = ctrl.detach_vout_window().unwrap();
        assert_eq!(detached.ctrl_video_id, None);
        assert!(!ctrl.is_used());
    }

    #[test]
    fn draw_clips_black_backdrop_and_shows_vout() {
        let mut env = make_env(800, 600);
        let mut ctrl = CtrlVideo::new(2, &env, false, "video", None);
        let pos = Position::fixed(20, 30, 320, 240);
        ctrl.set_layout(pos, &mut env);
        ctrl.attach_vout_window(VoutWindow::new(9, 320, 240), 320, 240, &mut env);

        let mut gfx = RecordingGraphics::new();
        ctrl.draw(&mut gfx, &env.layout, 0, 0, 100, 100);
        assert_eq!(
            gfx.fills,
            vec![FillRectCall {
                x: 20,
                y: 30,
                width: 80,
                height: 70,
                color: 0,
            }]
        );
        assert!(ctrl.vout_window().unwrap().visible);

        // Disjoint clip draws nothing
        gfx.fills.clear();
        ctrl.draw(&mut gfx, &env.layout, 500, 500, 50, 50);
        assert!(gfx.fills.is_empty());
    }

    #[test]
    fn observer_updates_request_and_discard_vout() {
        let mut env = make_env(800, 600);
        let mut ctrl = CtrlVideo::new(3, &env, true, "video", Some(true));
        let pos = Position::fixed(0, 0, 640, 480);
        ctrl.set_layout(pos, &mut env);

        // Usable and unused -> requests vout
        ctrl.on_update(VideoSubject::Visible, &mut env);
        assert_eq!(env.layout.repaint_notifications, 1);
        assert_eq!(
            env.vout_manager.actions.last(),
            Some(&VoutManagerAction::RequestVout(3))
        );

        // Attach vout, then toggle fullscreen -> unusable and used -> discards vout
        ctrl.attach_vout_window(VoutWindow::new(5, 640, 480), 640, 480, &mut env);
        env.fullscreen = true;
        ctrl.on_update(VideoSubject::Fullscreen, &mut env);
        assert!(!ctrl.is_useable(&env));
        assert_eq!(
            env.vout_manager.actions.last(),
            Some(&VoutManagerAction::DiscardVout(3))
        );

        ctrl.unset_layout();
        assert!(!ctrl.is_observing_layout_active());
        assert!(!ctrl.is_observing_window_visible());
        assert!(!ctrl.is_useable(&env));
    }
}
