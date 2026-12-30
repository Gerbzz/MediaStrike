//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_video.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/controls/ctrl_video.hpp`
//! - Copyright (C) 2004 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Provides the `CtrlVideo` skins2 video control, managing layout shifts,
//! automatic resizing, black-background clipping draws, visibility/usability
//! state transitions, and `VoutWindow` attachment/detachment.

use crate::prelude::*;

/// Control type string returned by `CtrlVideo::get_type` (custom skins2 RTTI).
pub const CTRL_VIDEO_TYPE: &str = "video";

/// Rectangle in skins2 window/layout coordinates (`rect` in `os_graphics.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SkinsRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SkinsRect {
    /// Creates a new rectangle.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    /// Computes the intersection of two rectangles, returning `None` if disjoint
    /// or empty.
    pub fn intersect(a: Self, b: Self) -> Option<Self> {
        let left = a.x.max(b.x);
        let top = a.y.max(b.y);
        let right = a.x.saturating_add(a.width).min(b.x.saturating_add(b.width));
        let bottom = a.y.saturating_add(a.height).min(b.y.saturating_add(b.height));
        let width = right - left;
        let height = bottom - top;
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

/// Control bounding position within a `GenericLayout` (`Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Position {
    /// Creates a new control position.
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    /// Left coordinate (`getLeft`).
    pub const fn left(&self) -> i32 {
        self.left
    }

    /// Top coordinate (`getTop`).
    pub const fn top(&self) -> i32 {
        self.top
    }

    /// Width (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Height (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Converts the position to a `SkinsRect`.
    pub const fn as_rect(&self) -> SkinsRect {
        SkinsRect::new(self.left, self.top, self.width, self.height)
    }
}

/// Observable boolean variable (`VarBool` / `Subject<VarBool>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VarBool {
    value: bool,
    observer_count: usize,
}

impl VarBool {
    /// Creates a new `VarBool` with an initial value.
    pub const fn new(value: bool) -> Self {
        Self {
            value,
            observer_count: 0,
        }
    }

    /// Gets the current boolean value (`VarBool::get`).
    pub const fn get(&self) -> bool {
        self.value
    }

    /// Sets the boolean value (`VarBool::set`).
    pub fn set(&mut self, value: bool) {
        self.value = value;
    }

    /// Registers an observer (`Subject::addObserver`).
    pub fn add_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_add(1);
    }

    /// Unregisters an observer (`Subject::delObserver`).
    pub fn del_observer(&mut self) {
        self.observer_count = self.observer_count.saturating_sub(1);
    }

    /// Returns the number of active observers.
    pub const fn observer_count(&self) -> usize {
        self.observer_count
    }
}

/// Skins2 generic event payload (`EvtGeneric`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EvtGeneric {
    pub name: String,
    pub mod_mask: u32,
}

impl EvtGeneric {
    /// Creates a new generic event.
    pub fn new(name: impl Into<String>, mod_mask: u32) -> Self {
        Self {
            name: name.into(),
            mod_mask,
        }
    }
}

/// Recorded rectangle fill command on `OSGraphics`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FillRectOp {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub color: u32,
}

/// Offscreen graphics surface (`OSGraphics`) used during `CtrlVideo::draw`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub fill_ops: Vec<FillRectOp>,
}

impl OSGraphics {
    /// Creates an `OSGraphics` surface of the given dimensions.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            fill_ops: Vec::new(),
        }
    }

    /// Fills a rectangle with `color` (`OSGraphics::fillRect`).
    pub fn fill_rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: u32) {
        self.fill_ops.push(FillRectOp {
            x,
            y,
            width,
            height,
            color,
        });
    }
}

/// Top-level skins2 window (`TopWindow`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TopWindow {
    pub id: u64,
    pub visible: VarBool,
    pub shown: bool,
}

impl TopWindow {
    /// Creates a new `TopWindow`.
    pub const fn new(id: u64, visible: bool) -> Self {
        Self {
            id,
            visible: VarBool::new(visible),
            shown: visible,
        }
    }

    /// Returns a reference to the window visibility variable (`getVisibleVar`).
    pub const fn visible_var(&self) -> &VarBool {
        &self.visible
    }

    /// Returns a mutable reference to the window visibility variable.
    pub fn visible_var_mut(&mut self) -> &mut VarBool {
        &mut self.visible
    }

    /// Marks the top window as shown (`WindowManager::show`).
    pub fn show(&mut self) {
        self.shown = true;
        self.visible.set(true);
    }
}

/// Skins2 layout container (`GenericLayout`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GenericLayout {
    pub width: i32,
    pub height: i32,
    pub active: VarBool,
    pub dirty_notified: bool,
}

impl GenericLayout {
    /// Creates a new `GenericLayout`.
    pub const fn new(width: i32, height: i32, active: bool) -> Self {
        Self {
            width,
            height,
            active: VarBool::new(active),
            dirty_notified: false,
        }
    }

    /// Layout width (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Layout height (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Resizes the layout dimensions.
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Returns the active variable (`getActiveVar`).
    pub const fn active_var(&self) -> &VarBool {
        &self.active
    }

    /// Returns a mutable reference to the active variable.
    pub fn active_var_mut(&mut self) -> &mut VarBool {
        &mut self.active
    }
}

/// Embedded video output window (`VoutWindow`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutWindow {
    pub id: u64,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub original_width: i32,
    pub original_height: i32,
    pub visible: bool,
    pub attached_to_ctrl: bool,
}

impl VoutWindow {
    /// Creates a new `VoutWindow` with intrinsic video dimensions.
    pub const fn new(id: u64, original_width: i32, original_height: i32) -> Self {
        Self {
            id,
            x: 0,
            y: 0,
            width: original_width,
            height: original_height,
            original_width,
            original_height,
            visible: false,
            attached_to_ctrl: false,
        }
    }

    /// Moves the video output window (`VoutWindow::move`).
    pub fn move_to(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// Resizes the video output window (`VoutWindow::resize`).
    pub fn resize(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }

    /// Shows the video output window (`VoutWindow::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Returns original video width (`getOriginalWidth`).
    pub const fn original_width(&self) -> i32 {
        self.original_width
    }

    /// Returns original video height (`getOriginalHeight`).
    pub const fn original_height(&self) -> i32 {
        self.original_height
    }

    /// Sets whether a `CtrlVideo` owns this `VoutWindow` (`setCtrlVideo`).
    pub fn set_ctrl_video_attached(&mut self, attached: bool) {
        self.attached_to_ctrl = attached;
    }
}

/// Resize anchor mode matching `WindowManager::ResizeMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ResizeMode {
    Se,
}

/// Resize command emitted when `CtrlVideo` updates layout geometry.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ResizeCommand {
    pub mode: ResizeMode,
    pub new_width: i32,
    pub new_height: i32,
}

/// Action requested of `VoutManager` when `CtrlVideo` state updates.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VoutAction {
    /// `VoutManager::requestVout(this)`
    RequestVout,
    /// `VoutManager::discardVout(this)`
    DiscardVout,
}

/// Which `Subject<VarBool>` triggered `CtrlVideo::on_update`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UpdateVariable {
    ControlVisible,
    LayoutActive,
    WindowVisible,
    Fullscreen,
}

/// Outcome returned by `CtrlVideo::attach_vout_window`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VoutAttachOutcome {
    pub resolved_width: i32,
    pub resolved_height: i32,
    pub window_shown: bool,
    pub layout_resize: Option<ResizeCommand>,
}

/// Base control state mirroring `CtrlGeneric`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CtrlGenericState {
    pub help: String,
    pub visible: VarBool,
    pub position: Option<Position>,
    pub window: Option<TopWindow>,
    pub layout_registered: bool,
}

impl CtrlGenericState {
    /// Creates a new `CtrlGenericState`.
    pub fn new(help: impl Into<String>, visible: bool) -> Self {
        Self {
            help: help.into(),
            visible: VarBool::new(visible),
            position: None,
            window: None,
            layout_registered: false,
        }
    }

    /// Returns whether the control is visible (`CtrlGeneric::isVisible`).
    pub const fn is_visible(&self) -> bool {
        self.visible.get()
    }

    /// Returns the assigned position (`CtrlGeneric::getPosition`).
    pub const fn position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Returns the associated `TopWindow` (`CtrlGeneric::getWindow`).
    pub const fn window(&self) -> Option<&TopWindow> {
        self.window.as_ref()
    }

    /// Returns a mutable reference to the associated `TopWindow`.
    pub fn window_mut(&mut self) -> Option<&mut TopWindow> {
        self.window.as_mut()
    }
}

/// Skins2 video control (`CtrlVideo` in `modules/gui/skins2/controls/ctrl_video.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CtrlVideo {
    /// Inherited `CtrlGeneric` state.
    base: CtrlGenericState,
    /// Associated layout (`m_rLayout`).
    layout: GenericLayout,
    /// Autoresize parameter (`m_bAutoResize`).
    auto_resize: bool,
    /// Difference between layout width and video control width (`m_xShift`).
    x_shift: i32,
    /// Difference between layout height and video control height (`m_yShift`).
    y_shift: i32,
    /// Attached video output window (`m_pVoutWindow`).
    vout_window: Option<VoutWindow>,
    /// Cached fullscreen variable state (`VlcProc::getFullscreenVar`).
    fullscreen: bool,
    /// Whether this control is registered with `VoutManager`.
    registered_with_vout_manager: bool,
}

impl CtrlVideo {
    /// Constructs a new `CtrlVideo` (`CtrlVideo::CtrlVideo`).
    ///
    /// Mirrors upstream registration of the fullscreen observer (`m_xShift = 0`,
    /// `m_yShift = 0`, `m_pVoutWindow = NULL`).
    pub fn new(
        layout: GenericLayout,
        auto_resize: bool,
        help: impl Into<String>,
        visible: bool,
    ) -> Self {
        Self::with_qt_autoresize(layout, auto_resize, None, help, visible)
    }

    /// Constructs a new `CtrlVideo`, applying the optional `qt-video-autoresize`
    /// configuration override (`false` disables `auto_resize`).
    pub fn with_qt_autoresize(
        layout: GenericLayout,
        auto_resize: bool,
        qt_video_autoresize: Option<bool>,
        help: impl Into<String>,
        visible: bool,
    ) -> Self {
        let effective_auto_resize = match qt_video_autoresize {
            Some(false) => false,
            _ => auto_resize,
        };
        Self {
            base: CtrlGenericState::new(help, visible),
            layout,
            auto_resize: effective_auto_resize,
            x_shift: 0,
            y_shift: 0,
            vout_window: None,
            fullscreen: false,
            registered_with_vout_manager: false,
        }
    }

    /// Attaches a `TopWindow` to the underlying `CtrlGeneric` state.
    pub fn set_window(&mut self, window: TopWindow) {
        self.base.window = Some(window);
    }

    /// Returns the base `CtrlGenericState`.
    pub const fn base(&self) -> &CtrlGenericState {
        &self.base
    }

    /// Returns the associated `GenericLayout`.
    pub const fn layout(&self) -> &GenericLayout {
        &self.layout
    }

    /// Returns whether auto-resize is enabled (`m_bAutoResize`).
    pub const fn auto_resize(&self) -> bool {
        self.auto_resize
    }

    /// Returns `(x_shift, y_shift)` (`m_xShift`, `m_yShift`).
    pub const fn shift(&self) -> (i32, i32) {
        (self.x_shift, self.y_shift)
    }

    /// Returns whether this control has been registered with `VoutManager`.
    pub const fn is_registered_with_vout_manager(&self) -> bool {
        self.registered_with_vout_manager
    }

    /// Handles an event on the control (`CtrlVideo::handleEvent`).
    pub fn handle_event(&mut self, _event: &EvtGeneric) {}

    /// Checks whether coordinates are inside the control (`CtrlVideo::mouseOver`).
    ///
    /// Returns `false` because the embedded video output window receives pointer
    /// events directly.
    pub const fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Callback for layout resize (`CtrlVideo::onResize`).
    ///
    /// Moves and resizes the attached `VoutWindow` to match the control's
    /// current `Position`.
    pub fn on_resize(&mut self) {
        if let (Some(pos), Some(vout)) = (self.base.position, self.vout_window.as_mut()) {
            vout.move_to(pos.left(), pos.top());
            vout.resize(pos.width(), pos.height());
        }
    }

    /// Called when the `Position` is set (`CtrlVideo::onPositionChange`).
    ///
    /// Computes the difference between layout size and video size.
    pub fn on_position_change(&mut self) -> VlcResult<()> {
        let pos = self
            .base
            .position
            .ok_or_else(|| VlcError::InvalidArg("CtrlVideo position is unset".to_owned()))?;
        self.x_shift = self.layout.width() - pos.width();
        self.y_shift = self.layout.height() - pos.height();
        Ok(())
    }

    /// Draws the control on the given graphics surface (`CtrlVideo::draw`).
    ///
    /// Fills the intersection of the control position and the clip rectangle
    /// with black (`0`) to avoid transparency beneath the video surface, and
    /// shows the attached `VoutWindow` if present.
    pub fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        if let Some(pos) = self.base.position {
            let region = pos.as_rect();
            let clip = SkinsRect::new(x_dest, y_dest, w, h);
            if let Some(inter) = SkinsRect::intersect(region, clip) {
                image.fill_rect(inter.x, inter.y, inter.width, inter.height, 0);
            }
        }
        if let Some(vout) = self.vout_window.as_mut() {
            vout.show();
        }
    }

    /// Gets the type of control (custom RTTI) (`CtrlVideo::getType`).
    pub const fn get_type(&self) -> &'static str {
        CTRL_VIDEO_TYPE
    }

    /// Called when visibility, active layout, window visibility, or fullscreen
    /// changes (`CtrlVideo::onUpdate`).
    ///
    /// Updates the corresponding tracked state and returns `Some(VoutAction)` when
    /// the usability vs. usage state requires requesting or discarding a vout.
    pub fn on_update(&mut self, variable: UpdateVariable, value: bool) -> Option<VoutAction> {
        match variable {
            UpdateVariable::ControlVisible => {
                self.base.visible.set(value);
                self.layout.dirty_notified = true;
            }
            UpdateVariable::LayoutActive => {
                self.layout.active.set(value);
            }
            UpdateVariable::WindowVisible => {
                if let Some(win) = self.base.window.as_mut() {
                    win.visible.set(value);
                }
            }
            UpdateVariable::Fullscreen => {
                self.fullscreen = value;
            }
        }

        if self.is_useable() && !self.is_used() {
            Some(VoutAction::RequestVout)
        } else if !self.is_useable() && self.is_used() {
            Some(VoutAction::DiscardVout)
        } else {
            None
        }
    }

    /// Attaches a `VoutWindow` to this `CtrlVideo` (`CtrlVideo::attachVoutWindow`).
    ///
    /// Negative `width` or `height` values fall back to `vout_window`'s
    /// `original_width()` / `original_height()`. If a `TopWindow` is present,
    /// it is shown; if `auto_resize` is enabled and both dimensions are non-zero,
    /// the layout is resized by `(width + x_shift, height + y_shift)`.
    pub fn attach_vout_window(
        &mut self,
        mut vout_window: VoutWindow,
        width: i32,
        height: i32,
    ) -> VoutAttachOutcome {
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

        let window_shown = if let Some(win) = self.base.window.as_mut() {
            win.show();
            true
        } else {
            false
        };

        let layout_resize = if self.auto_resize && resolved_width != 0 && resolved_height != 0 {
            let new_width = resolved_width + self.x_shift;
            let new_height = resolved_height + self.y_shift;
            self.layout.resize(new_width, new_height);
            if let Some(pos) = self.base.position.as_mut() {
                pos.width = resolved_width;
                pos.height = resolved_height;
            }
            Some(ResizeCommand {
                mode: ResizeMode::Se,
                new_width,
                new_height,
            })
        } else {
            None
        };

        if let Some(pos) = self.base.position {
            vout_window.move_to(pos.left(), pos.top());
            vout_window.resize(pos.width(), pos.height());
        }
        vout_window.set_ctrl_video_attached(true);
        self.vout_window = Some(vout_window);

        VoutAttachOutcome {
            resolved_width,
            resolved_height,
            window_shown,
            layout_resize,
        }
    }

    /// Detaches the `VoutWindow` from this `CtrlVideo` (`CtrlVideo::detachVoutWindow`).
    pub fn detach_vout_window(&mut self) -> Option<VoutWindow> {
        let mut vout = self.vout_window.take()?;
        vout.set_ctrl_video_attached(false);
        Some(vout)
    }

    /// Gets the `TopWindow` associated with this video control (`CtrlVideo::getWindow`).
    pub const fn get_window(&self) -> Option<&TopWindow> {
        self.base.window()
    }

    /// Gets a mutable reference to the associated `TopWindow`.
    pub fn get_window_mut(&mut self) -> Option<&mut TopWindow> {
        self.base.window_mut()
    }

    /// Gets the `VoutWindow` associated with this video control (`CtrlVideo::getVoutWindow`).
    pub const fn get_vout_window(&self) -> Option<&VoutWindow> {
        self.vout_window.as_ref()
    }

    /// Gets a mutable reference to the associated `VoutWindow`.
    pub fn get_vout_window_mut(&mut self) -> Option<&mut VoutWindow> {
        self.vout_window.as_mut()
    }

    /// Sets the position and associated layout of the control (`CtrlVideo::setLayout`).
    pub fn set_layout(&mut self, mut layout: GenericLayout, position: Position) {
        layout.active_var_mut().add_observer();
        if let Some(win) = self.base.window.as_mut() {
            win.visible_var_mut().add_observer();
        }
        self.layout = layout;
        self.base.position = Some(position);
        self.base.layout_registered = true;
        self.registered_with_vout_manager = true;
        let _ = self.on_position_change();
    }

    /// Unsets the layout and removes layout/window observers (`CtrlVideo::unsetLayout`).
    pub fn unset_layout(&mut self) {
        self.layout.active_var_mut().del_observer();
        if let Some(win) = self.base.window.as_mut() {
            win.visible_var_mut().del_observer();
        }
        self.base.position = None;
        self.base.layout_registered = false;
    }

    /// Resizes the video control and layout (`CtrlVideo::resizeControl`).
    ///
    /// Does nothing when `auto_resize` is disabled or when the requested size
    /// already matches the control's current position dimensions.
    pub fn resize_control(&mut self, width: i32, height: i32) -> Option<ResizeCommand> {
        if !self.auto_resize {
            return None;
        }
        let pos = self.base.position.as_mut()?;
        if width == pos.width() && height == pos.height() {
            return None;
        }

        let new_width = width + self.x_shift;
        let new_height = height + self.y_shift;
        self.layout.resize(new_width, new_height);
        pos.width = width;
        pos.height = height;

        let pos_copy = *pos;
        if let Some(vout) = self.vout_window.as_mut() {
            vout.resize(pos_copy.width(), pos_copy.height());
            vout.move_to(pos_copy.left(), pos_copy.top());
        }

        Some(ResizeCommand {
            mode: ResizeMode::Se,
            new_width,
            new_height,
        })
    }

    /// Returns whether this control is usable (`CtrlVideo::isUseable`).
    ///
    /// True iff the control is visible, its layout is active, its `TopWindow`
    /// is visible, and fullscreen mode is off.
    pub fn is_useable(&self) -> bool {
        let win_visible = self
            .base
            .window
            .as_ref()
            .is_some_and(|w| w.visible_var().get());
        self.base.is_visible()
            && self.layout.active_var().get()
            && win_visible
            && !self.fullscreen
    }

    /// Returns whether this control currently owns a `VoutWindow` (`CtrlVideo::isUsed`).
    pub const fn is_used(&self) -> bool {
        self.vout_window.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_defaults_and_qt_autoresize_override() {
        let layout = GenericLayout::new(800, 600, true);
        let mut ctrl = CtrlVideo::with_qt_autoresize(
            layout,
            true,
            Some(false),
            "Video area",
            true,
        );
        assert_eq!(ctrl.get_type(), "video");
        assert!(!ctrl.auto_resize());
        assert!(!ctrl.mouse_over(10, 20));
        assert!(!ctrl.is_used());
        assert_eq!(ctrl.shift(), (0, 0));

        ctrl.handle_event(&EvtGeneric::new("mouse_move", 0));
        assert!(!ctrl.is_used());
    }

    #[test]
    fn position_shift_and_resize_control() {
        let layout = GenericLayout::new(800, 600, true);
        let mut ctrl = CtrlVideo::new(layout.clone(), true, "Video", true);
        ctrl.set_window(TopWindow::new(1, true));
        ctrl.set_layout(layout, Position::new(10, 20, 640, 480));

        assert_eq!(ctrl.shift(), (160, 120));
        assert!(ctrl.is_registered_with_vout_manager());

        let vout = VoutWindow::new(7, 640, 480);
        let attach = ctrl.attach_vout_window(vout, -1, -1);
        assert_eq!(attach.resolved_width, 640);
        assert_eq!(attach.resolved_height, 480);
        assert!(attach.window_shown);
        assert_eq!(
            attach.layout_resize,
            Some(ResizeCommand {
                mode: ResizeMode::Se,
                new_width: 800,
                new_height: 600,
            })
        );

        let cmd = ctrl.resize_control(1280, 720).expect("resize expected");
        assert_eq!(
            cmd,
            ResizeCommand {
                mode: ResizeMode::Se,
                new_width: 1440,
                new_height: 840,
            }
        );
        assert_eq!(ctrl.layout().width(), 1440);
        assert_eq!(ctrl.layout().height(), 840);
        let vw = ctrl.get_vout_window().expect("vout attached");
        assert_eq!((vw.x, vw.y, vw.width, vw.height), (10, 20, 1280, 720));

        // No-op when dimensions already match
        assert!(ctrl.resize_control(1280, 720).is_none());
    }

    #[test]
    fn draw_fills_clipped_black_rect_and_shows_vout() {
        let layout = GenericLayout::new(400, 300, true);
        let mut ctrl = CtrlVideo::new(layout.clone(), false, "Video", true);
        ctrl.set_layout(layout, Position::new(50, 50, 200, 100));
        ctrl.attach_vout_window(VoutWindow::new(2, 200, 100), 200, 100);

        let mut gfx = OSGraphics::new(400, 300);
        // Disjoint clip: no fillRect, but vout_window is still shown
        ctrl.draw(&mut gfx, 0, 0, 20, 20);
        assert!(gfx.fill_ops.is_empty());
        assert!(ctrl.get_vout_window().unwrap().visible);

        // Intersecting clip: fills clipped region with black (0)
        ctrl.draw(&mut gfx, 100, 75, 200, 200);
        assert_eq!(
            gfx.fill_ops,
            vec![FillRectOp {
                x: 100,
                y: 75,
                width: 150,
                height: 75,
                color: 0,
            }]
        );
    }

    #[test]
    fn useability_and_vout_update_lifecycle() {
        let layout = GenericLayout::new(640, 480, false);
        let mut ctrl = CtrlVideo::new(layout.clone(), true, "Video", true);
        ctrl.set_window(TopWindow::new(42, true));
        ctrl.set_layout(layout, Position::new(0, 0, 640, 480));

        // Layout starts inactive -> not useable
        assert!(!ctrl.is_useable());
        assert_eq!(
            ctrl.on_update(UpdateVariable::LayoutActive, true),
            Some(VoutAction::RequestVout)
        );
        assert!(ctrl.is_useable());

        ctrl.attach_vout_window(VoutWindow::new(9, 640, 480), -1, -1);
        assert!(ctrl.is_used());

        // Entering fullscreen makes control unusable -> DiscardVout
        assert_eq!(
            ctrl.on_update(UpdateVariable::Fullscreen, true),
            Some(VoutAction::DiscardVout)
        );
        assert!(!ctrl.is_useable());

        let detached = ctrl.detach_vout_window().expect("detached vout");
        assert!(!detached.attached_to_ctrl);
        assert!(!ctrl.is_used());

        // Unsetting layout removes observers cleanly
        ctrl.unset_layout();
        assert_eq!(ctrl.layout().active_var().observer_count(), 0);
        assert_eq!(ctrl.get_window().unwrap().visible_var().observer_count(), 0);
    }
}
