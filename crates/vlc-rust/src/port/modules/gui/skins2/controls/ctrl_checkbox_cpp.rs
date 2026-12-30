//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_checkbox.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/controls/ctrl_checkbox.cpp` (and `ctrl_checkbox.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (preserving upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::collections::{BTreeMap, BTreeSet};
use crate::prelude::*;

/// Custom RTTI control type name returned by `CtrlCheckbox::getType()`.
pub const CTRL_CHECKBOX_TYPE: &str = "checkbox";

/// Finite-state machine state names registered by `CtrlCheckbox`.
pub const STATE_UP: &str = "up";
pub const STATE_DOWN: &str = "down";
pub const STATE_UP_OVER: &str = "upOver";
pub const STATE_DOWN_OVER: &str = "downOver";
pub const STATE_HIDDEN: &str = "hidden";

/// Event names handled by `CtrlCheckbox`.
pub const EVT_MOUSE_LEFT_DOWN: &str = "mouse:left:down";
pub const EVT_MOUSE_LEFT_DBLCLICK: &str = "mouse:left:dblclick";
pub const EVT_MOUSE_LEFT_UP: &str = "mouse:left:up";
pub const EVT_ENTER: &str = "enter";
pub const EVT_LEAVE: &str = "leave";
pub const EVT_SPECIAL_HIDE: &str = "special:hide";
pub const EVT_SPECIAL_SHOW: &str = "special:show";

/// Strongly typed view of the checkbox FSM states.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckboxState {
    Up,
    Down,
    UpOver,
    DownOver,
    Hidden,
}

impl CheckboxState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => STATE_UP,
            Self::Down => STATE_DOWN,
            Self::UpOver => STATE_UP_OVER,
            Self::DownOver => STATE_DOWN_OVER,
            Self::Hidden => STATE_HIDDEN,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            STATE_UP => Some(Self::Up),
            STATE_DOWN => Some(Self::Down),
            STATE_UP_OVER => Some(Self::UpOver),
            STATE_DOWN_OVER => Some(Self::DownOver),
            STATE_HIDDEN => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// Transition callbacks defined inside `CtrlCheckbox`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CheckboxAction {
    UpOverDownOver,
    DownOverUpOver,
    DownOverDown,
    DownDownOver,
    UpOverUp,
    UpUpOver,
    DownUp,
    UpHidden,
    HiddenUp,
}

/// Finite State Machine matching `FSM` (`modules/gui/skins2/utils/fsm.cpp`).
#[derive(Debug, Clone, Default)]
pub struct CheckboxFsm {
    current_state: String,
    states: BTreeSet<String>,
    transitions: BTreeMap<(String, String), (String, Option<CheckboxAction>)>,
}

impl CheckboxFsm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_state(&mut self, state: &str) {
        self.states.insert(state.to_string());
    }

    pub fn add_transition(
        &mut self,
        state1: &str,
        event: &str,
        state2: &str,
        action: Option<CheckboxAction>,
    ) -> VlcResult<()> {
        if !self.states.contains(state1) || !self.states.contains(state2) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: ignoring transition between invalid states ({state1} -> {state2})"
            )));
        }
        let key = (state1.to_string(), event.to_string());
        if self.transitions.contains_key(&key) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: transition already exists for ({state1}, {event})"
            )));
        }
        self.transitions.insert(key, (state2.to_string(), action));
        Ok(())
    }

    pub fn state(&self) -> &str {
        &self.current_state
    }

    pub fn checkbox_state(&self) -> Option<CheckboxState> {
        CheckboxState::from_name(&self.current_state)
    }

    pub fn set_state(&mut self, state: &str) -> VlcResult<()> {
        if !self.states.contains(state) {
            return Err(VlcError::InvalidArg(format!(
                "FSM: trying to set an invalid state: {state}"
            )));
        }
        self.current_state.clear();
        self.current_state.push_str(state);
        Ok(())
    }

    /// Find a transition from the current state for `event` (falling back to
    /// stripping trailing `:<modifier>` segments just like upstream `FSM::handleTransition`),
    /// update `current_state`, and return any associated action.
    pub fn handle_transition(&mut self, event: &str) -> Option<CheckboxAction> {
        let mut candidate = event;
        let found = loop {
            if let Some(entry) = self
                .transitions
                .get(&(self.current_state.clone(), candidate.to_string()))
            {
                break Some(entry.clone());
            }
            match candidate.rfind(':') {
                Some(idx) => candidate = &candidate[..idx],
                None => break None,
            }
        };

        let (next_state, action) = found?;
        self.current_state = next_state;
        action
    }
}

/// Rectangle geometry matching `rect` in `modules/gui/skins2/utils/position.hpp`.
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

    pub const fn are_disjunct(rect1: Self, rect2: Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    pub fn intersect(rect1: Self, rect2: Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

/// Control placement in layout coordinates (`Position`).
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
}

/// Source bitmap descriptor (`GenericBitmap`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericBitmap {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub nb_frames: i32,
    pub frame_rate: i32,
    pub nb_loops: i32,
    /// Optional per-pixel hit/alpha mask (`width * height` bytes; non-zero = visible).
    pub alpha_mask: Option<Vec<u8>>,
}

impl GenericBitmap {
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        Self {
            id: id.into(),
            width: width.max(0),
            height: height.max(0),
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            alpha_mask: None,
        }
    }

    pub fn animated(
        id: impl Into<String>,
        width: i32,
        height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    ) -> Self {
        Self {
            id: id.into(),
            width: width.max(0),
            height: height.max(0),
            nb_frames: nb_frames.max(1),
            frame_rate: frame_rate.max(0),
            nb_loops: nb_loops.max(0),
            alpha_mask: None,
        }
    }

    pub fn with_alpha_mask(mut self, mask: Vec<u8>) -> Self {
        self.alpha_mask = Some(mask);
        self
    }

    pub fn hit_raw(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return false;
        }
        match &self.alpha_mask {
            Some(mask) => {
                let idx = (y as usize)
                    .saturating_mul(self.width as usize)
                    .saturating_add(x as usize);
                mask.get(idx).copied().unwrap_or(0) > 0
            }
            None => true,
        }
    }
}

/// Recorded draw operation emitted into `OsGraphics`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawBlitOp {
    pub bitmap_id: String,
    pub x_src: i32,
    pub y_src: i32,
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
    pub blend: bool,
}

/// Target graphics surface (`OSGraphics`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OsGraphics {
    pub blits: Vec<DrawBlitOp>,
}

impl OsGraphics {
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_bitmap(
        &mut self,
        bitmap: &GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    ) {
        self.blits.push(DrawBlitOp {
            bitmap_id: bitmap.id.clone(),
            x_src,
            y_src,
            x_dest,
            y_dest,
            width,
            height,
            blend,
        });
    }
}

/// Animated bitmap wrapper (`AnimBitmap` from `modules/gui/skins2/src/anim_bitmap.cpp`).
#[derive(Debug, Clone)]
pub struct AnimBitmap {
    bitmap: GenericBitmap,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    cur_frame: i32,
    cur_loop: i32,
    animating: bool,
}

impl AnimBitmap {
    pub fn new(bitmap: GenericBitmap) -> Self {
        let nb_frames = bitmap.nb_frames.max(1);
        let frame_rate = bitmap.frame_rate.max(0);
        let nb_loops = bitmap.nb_loops.max(0);
        Self {
            bitmap,
            nb_frames,
            frame_rate,
            nb_loops,
            cur_frame: 0,
            cur_loop: 0,
            animating: false,
        }
    }

    pub fn start_anim(&mut self) {
        if self.nb_frames > 1 && self.frame_rate > 0 {
            self.animating = true;
        }
    }

    pub fn stop_anim(&mut self) {
        self.animating = false;
        self.cur_loop = 0;
        self.cur_frame = 0;
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }

    pub fn current_frame(&self) -> i32 {
        self.cur_frame
    }

    /// Advance animation by one timer tick; returns `true` when layout should be notified.
    pub fn advance_frame(&mut self) -> bool {
        if !self.animating || self.nb_frames <= 1 {
            return false;
        }
        self.cur_frame = (self.cur_frame + 1) % self.nb_frames;
        if self.nb_loops > 0 && self.cur_frame == 0 {
            self.cur_loop += 1;
            if self.cur_loop == self.nb_loops {
                self.stop_anim();
                self.cur_frame = self.nb_frames - 1;
            }
        }
        true
    }

    pub fn width(&self) -> i32 {
        self.bitmap.width
    }

    pub fn height(&self) -> i32 {
        self.bitmap.height / self.nb_frames.max(1)
    }

    pub fn hit(&self, x: i32, y: i32) -> bool {
        let h = self.height();
        y >= 0 && y < h && self.bitmap.hit_raw(x, self.cur_frame * h + y)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        image: &mut OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
        x_offset: i32,
        y_offset: i32,
    ) {
        let frame_h = self.height();
        let y_src = frame_h * self.cur_frame;
        image.draw_bitmap(&self.bitmap, x_offset, y_src + y_offset, x_dest, y_dest, w, h, true);
    }

    pub fn bitmap(&self) -> &GenericBitmap {
        &self.bitmap
    }
}

impl PartialEq for AnimBitmap {
    fn eq(&self, other: &Self) -> bool {
        self.bitmap == other.bitmap
            && self.nb_frames == other.nb_frames
            && self.frame_rate == other.frame_rate
            && self.nb_loops == other.nb_loops
    }
}

impl Eq for AnimBitmap {}

/// Observable boolean variable (`VarBool`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VarBool {
    value: bool,
    change_count: u64,
}

impl VarBool {
    pub const fn new(initial: bool) -> Self {
        Self {
            value: initial,
            change_count: 0,
        }
    }

    pub const fn get(&self) -> bool {
        self.value
    }

    /// Sets the value and returns `true` if it changed.
    pub fn set(&mut self, value: bool) -> bool {
        if self.value == value {
            return false;
        }
        self.value = value;
        self.change_count += 1;
        true
    }

    pub const fn change_count(&self) -> u64 {
        self.change_count
    }
}

/// Command executed when the checkbox is activated (`CmdGeneric`).
pub trait CheckboxCommand {
    fn execute(&mut self, variable: &mut VarBool);
}

/// Command implementation backed by a closure.
pub struct FnCommand<F>(pub F);

impl<F> CheckboxCommand for FnCommand<F>
where
    F: FnMut(&mut VarBool),
{
    fn execute(&mut self, variable: &mut VarBool) {
        (self.0)(variable);
    }
}

/// Default no-op command (`CmdDummy`).
#[derive(Debug, Copy, Clone, Default)]
pub struct NoopCommand;

impl CheckboxCommand for NoopCommand {
    fn execute(&mut self, _variable: &mut VarBool) {}
}

/// Command that toggles the observed `VarBool`.
#[derive(Debug, Copy, Clone, Default)]
pub struct ToggleVarCommand;

impl CheckboxCommand for ToggleVarCommand {
    fn execute(&mut self, variable: &mut VarBool) {
        let next = !variable.get();
        variable.set(next);
    }
}

/// Identifies which of the two button sets is currently active.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonSet {
    First,
    Second,
}

/// Identifies which of the six owned `AnimBitmap`s is currently displayed.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageSlot {
    Up1,
    Over1,
    Down1,
    Up2,
    Over2,
    Down2,
}

/// Side-effect notifications recorded from `CtrlGeneric` calls.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct LayoutNotifications {
    pub mouse_captured: bool,
    pub capture_count: u32,
    pub release_count: u32,
    pub tooltip_change_count: u32,
    /// `(width, height, x_offset, y_offset)` repaint notifications sent to the layout.
    pub layout_repaints: Vec<(i32, i32, i32, i32)>,
}

/// Input configuration used to construct [`CtrlCheckbox`].
pub struct CtrlCheckboxConfig {
    pub bmp_up1: GenericBitmap,
    pub bmp_over1: GenericBitmap,
    pub bmp_down1: GenericBitmap,
    pub bmp_up2: GenericBitmap,
    pub bmp_over2: GenericBitmap,
    pub bmp_down2: GenericBitmap,
    pub command1: Box<dyn CheckboxCommand>,
    pub command2: Box<dyn CheckboxCommand>,
    pub tooltip1: String,
    pub tooltip2: String,
    pub variable: VarBool,
    pub help: String,
    pub visible: Option<VarBool>,
}

/// Two-state skinnable checkbox control (`CtrlCheckbox`).
pub struct CtrlCheckbox {
    fsm: CheckboxFsm,
    variable: VarBool,
    visible: Option<VarBool>,
    command1: Box<dyn CheckboxCommand>,
    command2: Box<dyn CheckboxCommand>,
    tooltip1: String,
    tooltip2: String,
    help: String,
    img_up1: AnimBitmap,
    img_over1: AnimBitmap,
    img_down1: AnimBitmap,
    img_up2: AnimBitmap,
    img_over2: AnimBitmap,
    img_down2: AnimBitmap,
    active_set: ButtonSet,
    img_current: Option<ImageSlot>,
    position: Option<ControlPosition>,
    notifications: LayoutNotifications,
    observing_var: bool,
    observing_current_img: bool,
}

impl CtrlCheckbox {
    /// Construct a new checkbox control with 6 bitmaps and 2 commands/tooltips.
    pub fn new(cfg: CtrlCheckboxConfig) -> Self {
        let mut fsm = CheckboxFsm::new();

        // States
        fsm.add_state(STATE_UP);
        fsm.add_state(STATE_DOWN);
        fsm.add_state(STATE_UP_OVER);
        fsm.add_state(STATE_DOWN_OVER);
        fsm.add_state(STATE_HIDDEN);

        // Transitions (matching CtrlCheckbox::CtrlCheckbox in ctrl_checkbox.cpp)
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_MOUSE_LEFT_DOWN,
            STATE_DOWN_OVER,
            Some(CheckboxAction::UpOverDownOver),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_MOUSE_LEFT_DBLCLICK,
            STATE_DOWN_OVER,
            Some(CheckboxAction::UpOverDownOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_MOUSE_LEFT_UP,
            STATE_UP_OVER,
            Some(CheckboxAction::DownOverUpOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_LEAVE,
            STATE_DOWN,
            Some(CheckboxAction::DownOverDown),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_ENTER,
            STATE_DOWN_OVER,
            Some(CheckboxAction::DownDownOver),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_LEAVE,
            STATE_UP,
            Some(CheckboxAction::UpOverUp),
        );
        let _ = fsm.add_transition(
            STATE_UP,
            EVT_ENTER,
            STATE_UP_OVER,
            Some(CheckboxAction::UpUpOver),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_MOUSE_LEFT_UP,
            STATE_UP,
            Some(CheckboxAction::DownUp),
        );
        let _ = fsm.add_transition(
            STATE_UP,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxAction::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_DOWN,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxAction::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_UP_OVER,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxAction::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_DOWN_OVER,
            EVT_SPECIAL_HIDE,
            STATE_HIDDEN,
            Some(CheckboxAction::UpHidden),
        );
        let _ = fsm.add_transition(
            STATE_HIDDEN,
            EVT_SPECIAL_SHOW,
            STATE_UP,
            Some(CheckboxAction::HiddenUp),
        );

        let _ = fsm.set_state(STATE_UP);

        let (active_set, initial_slot) = if !cfg.variable.get() {
            (ButtonSet::First, ImageSlot::Up1)
        } else {
            (ButtonSet::Second, ImageSlot::Up2)
        };

        Self {
            fsm,
            variable: cfg.variable,
            visible: cfg.visible,
            command1: cfg.command1,
            command2: cfg.command2,
            tooltip1: cfg.tooltip1,
            tooltip2: cfg.tooltip2,
            help: cfg.help,
            img_up1: AnimBitmap::new(cfg.bmp_up1),
            img_over1: AnimBitmap::new(cfg.bmp_over1),
            img_down1: AnimBitmap::new(cfg.bmp_down1),
            img_up2: AnimBitmap::new(cfg.bmp_up2),
            img_over2: AnimBitmap::new(cfg.bmp_over2),
            img_down2: AnimBitmap::new(cfg.bmp_down2),
            active_set,
            img_current: Some(initial_slot),
            position: None,
            notifications: LayoutNotifications::default(),
            observing_var: true,
            observing_current_img: false,
        }
    }

    pub fn set_layout(&mut self, position: ControlPosition) {
        self.position = Some(position);
    }

    pub fn unset_layout(&mut self) {
        self.position = None;
    }

    pub fn position(&self) -> Option<&ControlPosition> {
        self.position.as_ref()
    }

    /// Handle an incoming generic event string (e.g. `"mouse:left:down"`).
    pub fn handle_event(&mut self, event_str: &str) {
        if let Some(action) = self.fsm.handle_transition(event_str) {
            self.execute_action(action);
        }
    }

    /// Check whether `(x, y)` (in control-local coordinates) hits the current image.
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.current_image().is_some_and(|img| img.hit(x, y))
    }

    /// Draw the current image clipped against `(x_dest, y_dest, w, h)`.
    pub fn draw(
        &self,
        image: &mut OsGraphics,
        x_dest: i32,
        y_dest: i32,
        w: i32,
        h: i32,
    ) {
        let Some(img) = self.current_image() else {
            return;
        };
        let Some(pos) = self.position else {
            return;
        };
        let region = SkinRect::new(pos.left, pos.top, img.width(), img.height());
        let clip = SkinRect::new(x_dest, y_dest, w, h);
        if let Some(inter) = SkinRect::intersect(region, clip) {
            img.draw(
                image,
                inter.x,
                inter.y,
                inter.width,
                inter.height,
                inter.x - pos.left,
                inter.y - pos.top,
            );
        }
    }

    /// Get the tooltip text for the active button state.
    pub fn tooltip_text(&self) -> &str {
        match self.active_set {
            ButtonSet::First => &self.tooltip1,
            ButtonSet::Second => &self.tooltip2,
        }
    }

    pub fn help_text(&self) -> &str {
        &self.help
    }

    pub const fn control_type(&self) -> &'static str {
        CTRL_CHECKBOX_TYPE
    }

    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(VarBool::get)
    }

    pub fn state(&self) -> &str {
        self.fsm.state()
    }

    pub fn checkbox_state(&self) -> Option<CheckboxState> {
        self.fsm.checkbox_state()
    }

    pub const fn active_set(&self) -> ButtonSet {
        self.active_set
    }

    pub const fn current_slot(&self) -> Option<ImageSlot> {
        self.img_current
    }

    pub fn current_image(&self) -> Option<&AnimBitmap> {
        self.img_current.map(|slot| self.bitmap_for_slot(slot))
    }

    pub const fn variable(&self) -> &VarBool {
        &self.variable
    }

    pub const fn notifications(&self) -> &LayoutNotifications {
        &self.notifications
    }

    /// Update the observed `VarBool`; triggers `on_var_bool_update` if changed.
    pub fn set_variable(&mut self, value: bool) {
        if self.variable.set(value) {
            self.on_var_bool_update(value);
        }
    }

    /// Update the optional visibility `VarBool`; notifies the layout on change.
    pub fn set_visibility_variable(&mut self, visible: bool) {
        if let Some(vis) = &mut self.visible {
            if vis.set(visible) {
                self.notify_layout(-1, -1, 0, 0);
            }
        }
    }

    /// Called when the observed boolean variable changes (`CtrlCheckbox::onVarBoolUpdate`).
    pub fn on_var_bool_update(&mut self, new_value: bool) {
        self.variable.set(new_value);
        self.change_button();
    }

    /// Called when the current `AnimBitmap` advances a frame (`CtrlCheckbox::onUpdate`).
    pub fn on_anim_bitmap_update(&mut self) {
        if let Some(cur) = self.current_image() {
            let w = cur.width();
            let h = cur.height();
            self.notify_layout(w, h, 0, 0);
        }
    }

    /// Advance the current image's animation by one tick and notify layout if active.
    pub fn tick_animation(&mut self) {
        let Some(slot) = self.img_current else {
            return;
        };
        let changed = self.bitmap_for_slot_mut(slot).advance_frame();
        if changed {
            self.on_anim_bitmap_update();
        }
    }

    fn slot_up(&self) -> ImageSlot {
        match self.active_set {
            ButtonSet::First => ImageSlot::Up1,
            ButtonSet::Second => ImageSlot::Up2,
        }
    }

    fn slot_over(&self) -> ImageSlot {
        match self.active_set {
            ButtonSet::First => ImageSlot::Over1,
            ButtonSet::Second => ImageSlot::Over2,
        }
    }

    fn slot_down(&self) -> ImageSlot {
        match self.active_set {
            ButtonSet::First => ImageSlot::Down1,
            ButtonSet::Second => ImageSlot::Down2,
        }
    }

    fn bitmap_for_slot(&self, slot: ImageSlot) -> &AnimBitmap {
        match slot {
            ImageSlot::Up1 => &self.img_up1,
            ImageSlot::Over1 => &self.img_over1,
            ImageSlot::Down1 => &self.img_down1,
            ImageSlot::Up2 => &self.img_up2,
            ImageSlot::Over2 => &self.img_over2,
            ImageSlot::Down2 => &self.img_down2,
        }
    }

    fn bitmap_for_slot_mut(&mut self, slot: ImageSlot) -> &mut AnimBitmap {
        match slot {
            ImageSlot::Up1 => &mut self.img_up1,
            ImageSlot::Over1 => &mut self.img_over1,
            ImageSlot::Down1 => &mut self.img_down1,
            ImageSlot::Up2 => &mut self.img_up2,
            ImageSlot::Over2 => &mut self.img_over2,
            ImageSlot::Down2 => &mut self.img_down2,
        }
    }

    fn set_image(&mut self, new_slot: Option<ImageSlot>) {
        if new_slot == self.img_current {
            return;
        }
        if let (Some(new_s), Some(cur_s)) = (new_slot, self.img_current) {
            if self.bitmap_for_slot(new_s) == self.bitmap_for_slot(cur_s) {
                return;
            }
        }

        let old_slot = self.img_current;
        let old_dims = old_slot.map(|s| {
            let b = self.bitmap_for_slot(s);
            (b.width(), b.height())
        });
        let new_dims = new_slot.map(|s| {
            let b = self.bitmap_for_slot(s);
            (b.width(), b.height())
        });

        self.img_current = new_slot;

        if let Some(old_s) = old_slot {
            self.bitmap_for_slot_mut(old_s).stop_anim();
            self.observing_current_img = false;
        }

        if let Some(new_s) = new_slot {
            self.bitmap_for_slot_mut(new_s).start_anim();
            self.observing_current_img = true;
        }

        self.notify_layout_max_size(old_dims, new_dims);
    }

    fn notify_layout(&mut self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if let Some(pos) = self.position {
            let resolved_w = if width > 0 { width } else { pos.width };
            let resolved_h = if height > 0 { height } else { pos.height };
            self.notifications
                .layout_repaints
                .push((resolved_w, resolved_h, x_offset, y_offset));
        }
    }

    fn notify_layout_max_size(
        &mut self,
        img1: Option<(i32, i32)>,
        img2: Option<(i32, i32)>,
    ) {
        match (img1, img2) {
            (None, None) => self.notify_layout(-1, -1, 0, 0),
            (None, Some((w2, h2))) => self.notify_layout(w2, h2, 0, 0),
            (Some((w1, h1)), None) => self.notify_layout(w1, h1, 0, 0),
            (Some((w1, h1)), Some((w2, h2))) => {
                self.notify_layout(w1.max(w2), h1.max(h2), 0, 0);
            }
        }
    }

    fn capture_mouse(&mut self) {
        if self.position.is_some() {
            self.notifications.mouse_captured = true;
            self.notifications.capture_count += 1;
        }
    }

    fn release_mouse(&mut self) {
        if self.position.is_some() {
            self.notifications.mouse_captured = false;
            self.notifications.release_count += 1;
        }
    }

    fn notify_tooltip_change(&mut self) {
        if self.position.is_some() {
            self.notifications.tooltip_change_count += 1;
        }
    }

    fn execute_action(&mut self, action: CheckboxAction) {
        match action {
            CheckboxAction::UpOverDownOver => {
                self.capture_mouse();
                let down = self.slot_down();
                self.set_image(Some(down));
            }
            CheckboxAction::DownOverUpOver => {
                self.release_mouse();
                let up = self.slot_up();
                self.set_image(Some(up));
                let prev_val = self.variable.get();
                match self.active_set {
                    ButtonSet::First => self.command1.execute(&mut self.variable),
                    ButtonSet::Second => self.command2.execute(&mut self.variable),
                }
                if self.variable.get() != prev_val {
                    self.change_button();
                }
            }
            CheckboxAction::DownOverDown => {
                let up = self.slot_up();
                self.set_image(Some(up));
            }
            CheckboxAction::DownDownOver => {
                let down = self.slot_down();
                self.set_image(Some(down));
            }
            CheckboxAction::UpUpOver => {
                let over = self.slot_over();
                self.set_image(Some(over));
            }
            CheckboxAction::UpOverUp => {
                let up = self.slot_up();
                self.set_image(Some(up));
            }
            CheckboxAction::DownUp => {
                self.release_mouse();
            }
            CheckboxAction::UpHidden => {
                self.set_image(None);
            }
            CheckboxAction::HiddenUp => {
                let up = self.slot_up();
                self.set_image(Some(up));
            }
        }
    }

    fn change_button(&mut self) {
        self.active_set = match self.active_set {
            ButtonSet::First => ButtonSet::Second,
            ButtonSet::Second => ButtonSet::First,
        };
        let up = self.slot_up();
        self.set_image(Some(up));
        self.notify_tooltip_change();
    }
}

impl Drop for CtrlCheckbox {
    fn drop(&mut self) {
        if let Some(slot) = self.img_current {
            self.bitmap_for_slot_mut(slot).stop_anim();
            self.observing_current_img = false;
        }
        self.observing_var = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_checkbox(initial: bool) -> CtrlCheckbox {
        let mut cb = CtrlCheckbox::new(CtrlCheckboxConfig {
            bmp_up1: GenericBitmap::new("up1", 20, 16),
            bmp_over1: GenericBitmap::new("over1", 22, 16),
            bmp_down1: GenericBitmap::new("down1", 20, 18),
            bmp_up2: GenericBitmap::new("up2", 24, 16),
            bmp_over2: GenericBitmap::new("over2", 24, 16),
            bmp_down2: GenericBitmap::new("down2", 24, 16),
            command1: Box::new(ToggleVarCommand),
            command2: Box::new(ToggleVarCommand),
            tooltip1: "Play".to_string(),
            tooltip2: "Pause".to_string(),
            variable: VarBool::new(initial),
            help: "Play/Pause toggle".to_string(),
            visible: None,
        });
        cb.set_layout(ControlPosition::new(10, 20, 20, 16));
        cb
    }

    #[test]
    fn initial_state_and_fsm_click_cycle_toggles_button_set() {
        let mut cb = make_checkbox(false);
        assert_eq!(cb.control_type(), "checkbox");
        assert_eq!(cb.state(), STATE_UP);
        assert_eq!(cb.active_set(), ButtonSet::First);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up1));
        assert_eq!(cb.tooltip_text(), "Play");

        // Enter -> upOver
        cb.handle_event(EVT_ENTER);
        assert_eq!(cb.state(), STATE_UP_OVER);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Over1));

        // Left down (with modifier suffix fallback) -> downOver, captures mouse
        cb.handle_event("mouse:left:down:ctrl");
        assert_eq!(cb.state(), STATE_DOWN_OVER);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Down1));
        assert!(cb.notifications().mouse_captured);

        // Left up -> upOver, executes command1 which flips VarBool & switches to Set 2
        cb.handle_event(EVT_MOUSE_LEFT_UP);
        assert_eq!(cb.state(), STATE_UP_OVER);
        assert!(!cb.notifications().mouse_captured);
        assert!(cb.variable().get());
        assert_eq!(cb.active_set(), ButtonSet::Second);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up2));
        assert_eq!(cb.tooltip_text(), "Pause");
        assert_eq!(cb.notifications().tooltip_change_count, 1);
    }

    #[test]
    fn leave_while_pressed_and_hide_show_transitions() {
        let mut cb = make_checkbox(false);
        cb.handle_event(EVT_ENTER);
        cb.handle_event(EVT_MOUSE_LEFT_DOWN);
        assert_eq!(cb.state(), STATE_DOWN_OVER);

        // Leave while pressed -> down, shows Up1, still captures mouse
        cb.handle_event(EVT_LEAVE);
        assert_eq!(cb.state(), STATE_DOWN);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up1));
        assert!(cb.notifications().mouse_captured);

        // Release outside -> up, releases mouse without firing command
        cb.handle_event(EVT_MOUSE_LEFT_UP);
        assert_eq!(cb.state(), STATE_UP);
        assert!(!cb.notifications().mouse_captured);
        assert_eq!(cb.active_set(), ButtonSet::First);

        // Hide -> hidden, image cleared; Show -> up, Up1 restored
        cb.handle_event(EVT_SPECIAL_HIDE);
        assert_eq!(cb.state(), STATE_HIDDEN);
        assert_eq!(cb.current_slot(), None);
        assert!(!cb.mouse_over(5, 5));

        cb.handle_event(EVT_SPECIAL_SHOW);
        assert_eq!(cb.state(), STATE_UP);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up1));
    }

    #[test]
    fn draw_clips_intersection_and_skips_disjunct_regions() {
        let cb = make_checkbox(false); // at (10, 20), image up1 is 20x16 -> [10..30, 20..36)
        let mut gfx = OsGraphics::new();

        // Disjunct clip region emits no blits
        cb.draw(&mut gfx, 40, 40, 10, 10);
        assert!(gfx.blits.is_empty());

        // Partial overlap at (15, 25, 10, 8)
        cb.draw(&mut gfx, 15, 25, 10, 8);
        assert_eq!(gfx.blits.len(), 1);
        assert_eq!(
            gfx.blits[0],
            DrawBlitOp {
                bitmap_id: "up1".to_string(),
                x_src: 5,
                y_src: 5,
                x_dest: 15,
                y_dest: 25,
                width: 10,
                height: 8,
                blend: true,
            }
        );
    }

    #[test]
    fn equal_bitmap_skips_redundant_set_image_and_animation_notifies_layout() {
        let shared = GenericBitmap::animated("anim", 16, 32, 2, 10, 0);
        let mut cb = CtrlCheckbox::new(CtrlCheckboxConfig {
            bmp_up1: shared.clone(),
            bmp_over1: shared,
            bmp_down1: GenericBitmap::new("down1", 16, 16),
            bmp_up2: GenericBitmap::new("up2", 16, 16),
            bmp_over2: GenericBitmap::new("over2", 16, 16),
            bmp_down2: GenericBitmap::new("down2", 16, 16),
            command1: Box::new(NoopCommand),
            command2: Box::new(NoopCommand),
            tooltip1: "A".to_string(),
            tooltip2: "B".to_string(),
            variable: VarBool::new(false),
            help: String::new(),
            visible: None,
        });
        cb.set_layout(ControlPosition::new(0, 0, 16, 16));

        // Transition up -> upOver where over1 == up1 should keep Up1 and emit no repaint
        cb.handle_event(EVT_ENTER);
        assert_eq!(cb.state(), STATE_UP_OVER);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up1));
        assert!(cb.notifications().layout_repaints.is_empty());

        // Transition to Down1 then back to Up1 starts anim on Up1, then tick advances frame
        cb.handle_event(EVT_MOUSE_LEFT_DOWN);
        cb.handle_event(EVT_MOUSE_LEFT_UP);
        assert_eq!(cb.current_slot(), Some(ImageSlot::Up1));
        assert!(cb.current_image().unwrap().is_animating());

        let repaints_before = cb.notifications().layout_repaints.len();
        cb.tick_animation();
        assert_eq!(cb.current_image().unwrap().current_frame(), 1);
        assert_eq!(cb.notifications().layout_repaints.len(), repaints_before + 1);
    }
}
