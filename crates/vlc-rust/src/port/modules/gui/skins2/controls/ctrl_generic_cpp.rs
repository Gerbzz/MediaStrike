//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_generic.cpp`
//! (with interface contracts from `modules/gui/skins2/controls/ctrl_generic.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Unique identifier assigned to each control instance (`CtrlGeneric`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ControlId(u64);

impl ControlId {
    /// Allocates a new globally unique control identifier.
    pub fn next() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the raw numeric identifier.
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Unique identifier assigned to an observer registration on a [`Subject`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ObserverId(u64);

impl ObserverId {
    fn next() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

/// Unique identifier for a [`VarBool`] instance so `on_update` can compare
/// `&rVariable == m_pVisible` by identity.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VarId(u64);

impl VarId {
    fn next() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

/// Interface for rectangular objects (`Box` in `utils/position.hpp`).
pub trait SkinBox {
    /// Width of the box in pixels.
    fn get_width(&self) -> i32;
    /// Height of the box in pixels.
    fn get_height(&self) -> i32;
}

/// Concrete rectangular bounds helper implementing [`SkinBox`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BoxSize {
    pub width: i32,
    pub height: i32,
}

impl BoxSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

impl SkinBox for BoxSize {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }
}

/// Reference edge/corner for a [`Position`] (`Position::Ref_t` in `utils/position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Relative position of a control within a layout (`Position` in `utils/position.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub container_width: i32,
    pub container_height: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
}

impl Position {
    /// Creates a new [`Position`] relative to a container of `(container_width, container_height)`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        container_width: i32,
        container_height: i32,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            container_width,
            container_height,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
        }
    }

    /// Creates a simple fixed-position rectangle anchored to `LeftTop`.
    pub fn from_rect(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
            container_width: width,
            container_height: height,
            ref_left_top: PositionRef::LeftTop,
            ref_right_bottom: PositionRef::LeftTop,
            x_keep_ratio: false,
            y_keep_ratio: false,
        }
    }

    pub fn get_left(&self) -> i32 {
        match self.ref_left_top {
            PositionRef::LeftTop | PositionRef::LeftBottom => self.left,
            PositionRef::RightTop | PositionRef::RightBottom => self.container_width + self.left,
        }
    }

    pub fn get_top(&self) -> i32 {
        match self.ref_left_top {
            PositionRef::LeftTop | PositionRef::RightTop => self.top,
            PositionRef::LeftBottom | PositionRef::RightBottom => self.container_height + self.top,
        }
    }

    pub fn get_right(&self) -> i32 {
        match self.ref_right_bottom {
            PositionRef::LeftTop | PositionRef::LeftBottom => self.right,
            PositionRef::RightTop | PositionRef::RightBottom => self.container_width + self.right,
        }
    }

    pub fn get_bottom(&self) -> i32 {
        match self.ref_right_bottom {
            PositionRef::LeftTop | PositionRef::RightTop => self.bottom,
            PositionRef::LeftBottom | PositionRef::RightBottom => self.container_height + self.bottom,
        }
    }
}

impl SkinBox for Position {
    fn get_width(&self) -> i32 {
        self.get_right() - self.get_left()
    }

    fn get_height(&self) -> i32 {
        self.get_bottom() - self.get_top()
    }
}

/// Observer callback trait matching `Observer<VarBool>` in `utils/observer.hpp`.
pub trait VarBoolObserver: Send + Sync {
    /// Called when an observed [`VarBool`] changes.
    fn on_update(&self, variable: &VarBool);
}

/// Boolean skin variable with subject-observer notification (`VarBool` / `VarBoolImpl`).
pub struct VarBool {
    id: VarId,
    value: Mutex<bool>,
    observers: Mutex<BTreeMap<ObserverId, Weak<dyn VarBoolObserver>>>,
}

impl VarBool {
    /// Creates a new boolean variable with an initial value.
    pub fn new(initial: bool) -> Arc<Self> {
        Arc::new(Self {
            id: VarId::next(),
            value: Mutex::new(initial),
            observers: Mutex::new(BTreeMap::new()),
        })
    }

    /// Returns the unique identity of this variable.
    pub const fn id(&self) -> VarId {
        self.id
    }

    /// Returns the current boolean value (`VarBool::get`).
    pub fn get(&self) -> bool {
        *self.value.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sets a new value and notifies all registered observers if it changed.
    pub fn set(&self, value: bool) {
        {
            let mut guard = self.value.lock().unwrap_or_else(|e| e.into_inner());
            if *guard == value {
                return;
            }
            *guard = value;
        }
        self.notify();
    }

    /// Registers an observer (`Subject::addObserver`). Duplicate/dead entries are safely managed.
    pub fn add_observer(&self, observer: &Arc<dyn VarBoolObserver>) -> ObserverId {
        let obs_id = ObserverId::next();
        let mut map = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        map.insert(obs_id, Arc::downgrade(observer));
        obs_id
    }

    /// Removes a previously registered observer (`Subject::delObserver`).
    pub fn del_observer(&self, obs_id: ObserverId) {
        let mut map = self.observers.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(&obs_id);
    }

    /// Notifies all live observers without holding internal locks during callbacks.
    pub fn notify(&self) {
        let snapshot: Vec<(ObserverId, Option<Arc<dyn VarBoolObserver>>)> = {
            let map = self.observers.lock().unwrap_or_else(|e| e.into_inner());
            map.iter()
                .map(|(&id, weak)| (id, weak.upgrade()))
                .collect()
        };

        let mut stale = Vec::new();
        for (id, maybe_obs) in snapshot {
            if let Some(obs) = maybe_obs {
                obs.on_update(self);
            } else {
                stale.push(id);
            }
        }

        if !stale.is_empty() {
            let mut map = self.observers.lock().unwrap_or_else(|e| e.into_inner());
            for id in stale {
                map.remove(&id);
            }
        }
    }
}

/// Abstract skins2 event placeholder (`EvtGeneric`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinEvent {
    pub kind: String,
    pub x: i32,
    pub y: i32,
    pub key_or_button: i32,
}

/// Abstract graphics surface target (`OSGraphics`).
pub trait GraphicsSurface {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
}

/// Top-level window callback interface (`TopWindow` methods called by `CtrlGeneric`).
pub trait TopWindowOps: Send + Sync {
    /// Called by a control when its tooltip text changed (`TopWindow::onTooltipChange`).
    fn on_tooltip_change(&self, ctrl_id: ControlId, tooltip: &str);
}

/// Layout callback interface (`GenericLayout` methods called by `CtrlGeneric`).
pub trait GenericLayoutOps: Send + Sync {
    /// Returns the associated top-level window, if any (`GenericLayout::getWindow`).
    fn get_window(&self) -> Option<Arc<dyn TopWindowOps>>;

    /// Called when a control's image has changed (`GenericLayout::onControlUpdate`).
    fn on_control_update(
        &self,
        ctrl_id: ControlId,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    );

    /// Called when a control wants to capture the mouse (`GenericLayout::onControlCapture`).
    fn on_control_capture(&self, ctrl_id: ControlId);

    /// Called when a control wants to release the mouse (`GenericLayout::onControlRelease`).
    fn on_control_release(&self, ctrl_id: ControlId);
}

/// Virtual-method override hooks for subclasses of `CtrlGeneric`.
pub trait CtrlBehavior: Send + Sync {
    /// Handle an event on the control (`CtrlGeneric::handleEvent`).
    fn handle_event(&self, _event: &mut SkinEvent) {}

    /// Check whether coordinates are inside the control (`CtrlGeneric::mouseOver`).
    fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Draw the control on the given graphics surface (`CtrlGeneric::draw`).
    fn draw(&self, _surface: &mut dyn GraphicsSurface, _x_dest: i32, _y_dest: i32, _w: i32, _h: i32) {}

    /// Get the text of the tooltip (`CtrlGeneric::getTooltipText`).
    fn get_tooltip_text(&self) -> String {
        String::new()
    }

    /// Called when the layout is resized (`CtrlGeneric::onResize`).
    fn on_resize(&self) {}

    /// Return true if the control can gain the focus (`CtrlGeneric::isFocusable`).
    fn is_focusable(&self) -> bool {
        false
    }

    /// Return true if the control can be scrollable (`CtrlGeneric::isScrollable`).
    fn is_scrollable(&self) -> bool {
        false
    }

    /// Get the type of control (`CtrlGeneric::getType`).
    fn get_type(&self) -> &str {
        ""
    }

    /// Called when the `Position` object is set (`CtrlGeneric::onPositionChange`).
    fn on_position_change(&self, _ctrl: &CtrlGeneric) {}

    /// Called when an observed `VarBool` other than `m_pVisible` updates (`CtrlGeneric::onVarBoolUpdate`).
    fn on_var_bool_update(&self, _ctrl: &CtrlGeneric, _var: &VarBool) {}
}

/// Default no-op behavior implementation.
#[derive(Debug, Default)]
pub struct DefaultCtrlBehavior;

impl CtrlBehavior for DefaultCtrlBehavior {}

struct CtrlLayoutState {
    layout: Option<Arc<dyn GenericLayoutOps>>,
    position: Option<Position>,
}

struct VisibleSubscription {
    var: Arc<VarBool>,
    observer_id: ObserverId,
}

/// Base class for all skins2 controls (`CtrlGeneric` in `ctrl_generic.cpp`).
pub struct CtrlGeneric {
    id: ControlId,
    help: String,
    visible: Option<Arc<VarBool>>,
    visible_subscription: Mutex<Option<VisibleSubscription>>,
    layout_state: Mutex<CtrlLayoutState>,
    behavior: Arc<dyn CtrlBehavior>,
}

/// Shared handle mirroring `CountedPtr<CtrlGeneric>` (`CtrlGenericPtr`).
pub type CtrlGenericPtr = Arc<CtrlGeneric>;

impl CtrlGeneric {
    /// Constructs a new `CtrlGeneric` (`CtrlGeneric::CtrlGeneric`) and registers it
    /// as an observer of `visible` if provided.
    pub fn new(help: impl Into<String>, visible: Option<Arc<VarBool>>) -> Arc<Self> {
        Self::with_behavior(help, visible, Arc::new(DefaultCtrlBehavior))
    }

    /// Constructs a new `CtrlGeneric` with custom subclass behavior hooks.
    pub fn with_behavior(
        help: impl Into<String>,
        visible: Option<Arc<VarBool>>,
        behavior: Arc<dyn CtrlBehavior>,
    ) -> Arc<Self> {
        let ctrl = Arc::new(Self {
            id: ControlId::next(),
            help: help.into(),
            visible: visible.clone(),
            visible_subscription: Mutex::new(None),
            layout_state: Mutex::new(CtrlLayoutState {
                layout: None,
                position: None,
            }),
            behavior,
        });

        // Observe the visibility variable
        if let Some(vis) = visible {
            let obs: Arc<dyn VarBoolObserver> = ctrl.clone();
            let observer_id = vis.add_observer(&obs);
            *ctrl
                .visible_subscription
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = Some(VisibleSubscription {
                var: vis,
                observer_id,
            });
        }

        ctrl
    }

    /// Returns this control's unique identifier.
    pub const fn id(&self) -> ControlId {
        self.id
    }

    /// Sets the associated layout and position (`CtrlGeneric::setLayout`).
    ///
    /// Matches upstream precondition `assert( !m_pLayout && pLayout )`.
    pub fn set_layout(&self, layout: Arc<dyn GenericLayoutOps>, position: Position) {
        {
            let mut state = self.layout_state.lock().unwrap_or_else(|e| e.into_inner());
            assert!(
                state.layout.is_none(),
                "CtrlGeneric::set_layout called when layout is already set"
            );
            state.layout = Some(layout);
            state.position = Some(position);
        }
        self.behavior.on_position_change(self);
    }

    /// Fallible variant of [`Self::set_layout`] returning [`VlcResult`] for safe callers.
    pub fn try_set_layout(
        &self,
        layout: Arc<dyn GenericLayoutOps>,
        position: Position,
    ) -> VlcResult<()> {
        {
            let mut state = self.layout_state.lock().unwrap_or_else(|e| e.into_inner());
            if state.layout.is_some() {
                return Err(VlcError::InvalidArg(
                    "layout is already set on CtrlGeneric".to_string(),
                ));
            }
            state.layout = Some(layout);
            state.position = Some(position);
        }
        self.behavior.on_position_change(self);
        Ok(())
    }

    /// Unsets the associated layout and position (`CtrlGeneric::unsetLayout`).
    ///
    /// Matches upstream precondition `assert( m_pLayout )`.
    pub fn unset_layout(&self) {
        let mut state = self.layout_state.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            state.layout.is_some(),
            "CtrlGeneric::unset_layout called when no layout is set"
        );
        state.position = None;
        state.layout = None;
    }

    /// Fallible variant of [`Self::unset_layout`] returning [`VlcResult`] for safe callers.
    pub fn try_unset_layout(&self) -> VlcResult<()> {
        let mut state = self.layout_state.lock().unwrap_or_else(|e| e.into_inner());
        if state.layout.is_none() {
            return Err(VlcError::InvalidArg(
                "no layout is currently set on CtrlGeneric".to_string(),
            ));
        }
        state.position = None;
        state.layout = None;
        Ok(())
    }

    /// Returns a cloned snapshot of the control's [`Position`] in the layout, if any
    /// (`CtrlGeneric::getPosition`).
    pub fn position(&self) -> Option<Position> {
        self.layout_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .position
            .clone()
    }

    /// Tells the layout when the control image has changed (`CtrlGeneric::notifyLayout`).
    ///
    /// When `width <= 0` or `height <= 0`, falls back to the stored `Position` dimensions.
    pub fn notify_layout(&self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        let (maybe_layout, pos_dims) = {
            let state = self.layout_state.lock().unwrap_or_else(|e| e.into_inner());
            let dims = state
                .position
                .as_ref()
                .map(|p| (p.get_width(), p.get_height()));
            (state.layout.clone(), dims)
        };

        if let Some(layout) = maybe_layout {
            let (pos_w, pos_h) = pos_dims.unwrap_or((0, 0));
            let resolved_w = if width > 0 { width } else { pos_w };
            let resolved_h = if height > 0 { height } else { pos_h };
            layout.on_control_update(self.id, resolved_w, resolved_h, x_offset, y_offset);
        }
    }

    /// Convenience wrapper using upstream default arguments `notifyLayout(-1, -1, 0, 0)`.
    pub fn notify_layout_default(&self) {
        self.notify_layout(-1, -1, 0, 0);
    }

    /// Same as [`Self::notify_layout`], but takes optional boxes and uses the maximum
    /// width and height (`CtrlGeneric::notifyLayoutMaxSize`).
    pub fn notify_layout_max_size(
        &self,
        img1: Option<&dyn SkinBox>,
        img2: Option<&dyn SkinBox>,
    ) {
        match (img1, img2) {
            (None, None) => self.notify_layout_default(),
            (None, Some(b2)) => self.notify_layout(b2.get_width(), b2.get_height(), 0, 0),
            (Some(b1), None) => self.notify_layout(b1.get_width(), b1.get_height(), 0, 0),
            (Some(b1), Some(b2)) => self.notify_layout(
                b1.get_width().max(b2.get_width()),
                b1.get_height().max(b2.get_height()),
                0,
                0,
            ),
        }
    }

    /// Asks the layout to capture the mouse (`CtrlGeneric::captureMouse`).
    pub fn capture_mouse(&self) {
        let layout = self
            .layout_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .layout
            .clone();
        if let Some(layout) = layout {
            layout.on_control_capture(self.id);
        }
    }

    /// Asks the layout to release the mouse (`CtrlGeneric::releaseMouse`).
    pub fn release_mouse(&self) {
        let layout = self
            .layout_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .layout
            .clone();
        if let Some(layout) = layout {
            layout.on_control_release(self.id);
        }
    }

    /// Notifies the associated window that the tooltip has changed (`CtrlGeneric::notifyTooltipChange`).
    pub fn notify_tooltip_change(&self) {
        if let Some(win) = self.get_window() {
            let tooltip = self.get_tooltip_text();
            win.on_tooltip_change(self.id, &tooltip);
        }
    }

    /// Returns the associated top-level window, if any (`CtrlGeneric::getWindow`).
    pub fn get_window(&self) -> Option<Arc<dyn TopWindowOps>> {
        let layout = self
            .layout_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .layout
            .clone();
        layout.and_then(|l| l.get_window())
    }

    /// Returns `true` if the control is visible (`CtrlGeneric::isVisible`).
    ///
    /// A control with no visibility variable (`None`) is always visible.
    pub fn is_visible(&self) -> bool {
        match &self.visible {
            None => true,
            Some(vis) => vis.get(),
        }
    }

    /// Returns the help text (`CtrlGeneric::getHelpText`).
    pub fn help_text(&self) -> &str {
        &self.help
    }

    /// Returns the tooltip text (`CtrlGeneric::getTooltipText`).
    pub fn get_tooltip_text(&self) -> String {
        self.behavior.get_tooltip_text()
    }

    /// Handles an event on the control (`CtrlGeneric::handleEvent`).
    pub fn handle_event(&self, event: &mut SkinEvent) {
        self.behavior.handle_event(event);
    }

    /// Checks whether coordinates are inside the control (`CtrlGeneric::mouseOver`).
    pub fn mouse_over(&self, x: i32, y: i32) -> bool {
        self.behavior.mouse_over(x, y)
    }

    /// Draws the control on the given graphics surface (`CtrlGeneric::draw`).
    pub fn draw(&self, surface: &mut dyn GraphicsSurface, x_dest: i32, y_dest: i32, w: i32, h: i32) {
        self.behavior.draw(surface, x_dest, y_dest, w, h);
    }

    /// Called when the layout is resized (`CtrlGeneric::onResize`).
    pub fn on_resize(&self) {
        self.behavior.on_resize();
    }

    /// Returns `true` if the control can gain focus (`CtrlGeneric::isFocusable`).
    pub fn is_focusable(&self) -> bool {
        self.behavior.is_focusable()
    }

    /// Returns `true` if the control is scrollable (`CtrlGeneric::isScrollable`).
    pub fn is_scrollable(&self) -> bool {
        self.behavior.is_scrollable()
    }

    /// Returns the control type name (`CtrlGeneric::getType`).
    pub fn get_type(&self) -> &str {
        self.behavior.get_type()
    }

    /// Handles an observed `VarBool` notification (`CtrlGeneric::onUpdate`).
    ///
    /// If `variable` is the control's visibility variable, triggers `notify_layout()`.
    /// Otherwise forwards to `CtrlBehavior::on_var_bool_update`.
    pub fn handle_var_update(&self, variable: &VarBool) {
        let is_vis_var = self
            .visible
            .as_ref()
            .is_some_and(|vis| vis.id() == variable.id());

        if is_vis_var {
            self.notify_layout_default();
        } else {
            self.behavior.on_var_bool_update(self, variable);
        }
    }
}

impl VarBoolObserver for CtrlGeneric {
    fn on_update(&self, variable: &VarBool) {
        self.handle_var_update(variable);
    }
}

impl Drop for CtrlGeneric {
    /// Unregisters the visibility observer (`CtrlGeneric::~CtrlGeneric`).
    fn drop(&mut self) {
        if let Some(sub) = self
            .visible_subscription
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            sub.var.del_observer(sub.observer_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWindow {
        tooltip_events: Mutex<Vec<(ControlId, String)>>,
    }

    impl TopWindowOps for MockWindow {
        fn on_tooltip_change(&self, ctrl_id: ControlId, tooltip: &str) {
            self.tooltip_events
                .lock()
                .unwrap()
                .push((ctrl_id, tooltip.to_string()));
        }
    }

    struct MockLayout {
        window: Option<Arc<MockWindow>>,
        updates: Mutex<Vec<(ControlId, i32, i32, i32, i32)>>,
        captures: Mutex<Vec<ControlId>>,
        releases: Mutex<Vec<ControlId>>,
    }

    impl MockLayout {
        fn new(window: Option<Arc<MockWindow>>) -> Arc<Self> {
            Arc::new(Self {
                window,
                updates: Mutex::new(Vec::new()),
                captures: Mutex::new(Vec::new()),
                releases: Mutex::new(Vec::new()),
            })
        }
    }

    impl GenericLayoutOps for MockLayout {
        fn get_window(&self) -> Option<Arc<dyn TopWindowOps>> {
            self.window.clone().map(|w| w as Arc<dyn TopWindowOps>)
        }

        fn on_control_update(
            &self,
            ctrl_id: ControlId,
            width: i32,
            height: i32,
            x_offset: i32,
            y_offset: i32,
        ) {
            self.updates
                .lock()
                .unwrap()
                .push((ctrl_id, width, height, x_offset, y_offset));
        }

        fn on_control_capture(&self, ctrl_id: ControlId) {
            self.captures.lock().unwrap().push(ctrl_id);
        }

        fn on_control_release(&self, ctrl_id: ControlId) {
            self.releases.lock().unwrap().push(ctrl_id);
        }
    }

    #[derive(Default)]
    struct TrackingBehavior {
        pos_changes: Mutex<usize>,
        other_var_updates: Mutex<Vec<(VarId, bool)>>,
        tooltip: String,
    }

    impl CtrlBehavior for TrackingBehavior {
        fn get_tooltip_text(&self) -> String {
            self.tooltip.clone()
        }

        fn on_position_change(&self, _ctrl: &CtrlGeneric) {
            *self.pos_changes.lock().unwrap() += 1;
        }

        fn on_var_bool_update(&self, _ctrl: &CtrlGeneric, var: &VarBool) {
            self.other_var_updates
                .lock()
                .unwrap()
                .push((var.id(), var.get()));
        }
    }

    #[test]
    fn visibility_observer_and_other_var_routing() {
        let always_visible = CtrlGeneric::new("always", None);
        assert!(always_visible.is_visible());
        assert_eq!(always_visible.help_text(), "always");

        let vis_var = VarBool::new(false);
        let other_var = VarBool::new(false);
        let behavior = Arc::new(TrackingBehavior::default());
        let ctrl = CtrlGeneric::with_behavior("toggle", Some(vis_var.clone()), behavior.clone());
        let layout = MockLayout::new(None);
        ctrl.set_layout(layout.clone(), Position::from_rect(10, 20, 100, 40));

        assert!(!ctrl.is_visible());
        vis_var.set(true);
        assert!(ctrl.is_visible());
        assert_eq!(
            *layout.updates.lock().unwrap(),
            vec![(ctrl.id(), 100, 40, 0, 0)]
        );
        assert!(behavior.other_var_updates.lock().unwrap().is_empty());

        // A non-visibility VarBool passed to on_update routes to on_var_bool_update
        other_var.set(true);
        ctrl.handle_var_update(&other_var);
        assert_eq!(
            *behavior.other_var_updates.lock().unwrap(),
            vec![(other_var.id(), true)]
        );

        // Dropping ctrl cleans up its observer entry on the next notification
        drop(ctrl);
        vis_var.set(false);
        assert_eq!(layout.updates.lock().unwrap().len(), 1);
    }

    #[test]
    fn layout_lifecycle_and_notify_dimensions() {
        let behavior = Arc::new(TrackingBehavior::default());
        let ctrl = CtrlGeneric::with_behavior("help", None, behavior.clone());
        let layout = MockLayout::new(None);

        // Unsetting before setting returns an error via try_unset_layout
        assert!(ctrl.try_unset_layout().is_err());

        ctrl.set_layout(layout.clone(), Position::from_rect(5, 8, 64, 32));
        assert_eq!(*behavior.pos_changes.lock().unwrap(), 1);
        assert_eq!(ctrl.position().as_ref().map(SkinBox::get_width), Some(64));
        assert_eq!(ctrl.position().as_ref().map(SkinBox::get_height), Some(32));

        // Double set_layout returns an error via try_set_layout
        assert!(ctrl
            .try_set_layout(layout.clone(), Position::from_rect(0, 0, 10, 10))
            .is_err());

        // Negative/zero dimensions fall back to Position dimensions
        ctrl.notify_layout(-1, 0, 3, 4);
        ctrl.notify_layout(80, -1, 1, 2);
        ctrl.notify_layout(50, 25, 0, 0);

        assert_eq!(
            *layout.updates.lock().unwrap(),
            vec![
                (ctrl.id(), 64, 32, 3, 4),
                (ctrl.id(), 80, 32, 1, 2),
                (ctrl.id(), 50, 25, 0, 0),
            ]
        );

        ctrl.unset_layout();
        assert!(ctrl.position().is_none());
    }

    #[test]
    fn notify_layout_max_size_combinations() {
        let ctrl = CtrlGeneric::new("", None);
        let layout = MockLayout::new(None);
        ctrl.set_layout(layout.clone(), Position::from_rect(0, 0, 120, 90));

        let b1 = BoxSize::new(40, 70);
        let b2 = BoxSize::new(85, 30);

        ctrl.notify_layout_max_size(None, None);
        ctrl.notify_layout_max_size(None, Some(&b2));
        ctrl.notify_layout_max_size(Some(&b1), None);
        ctrl.notify_layout_max_size(Some(&b1), Some(&b2));

        assert_eq!(
            *layout.updates.lock().unwrap(),
            vec![
                (ctrl.id(), 120, 90, 0, 0),
                (ctrl.id(), 85, 30, 0, 0),
                (ctrl.id(), 40, 70, 0, 0),
                (ctrl.id(), 85, 70, 0, 0),
            ]
        );
    }

    #[test]
    fn mouse_capture_release_and_tooltip_window_forwarding() {
        let win = Arc::new(MockWindow::default());
        let layout = MockLayout::new(Some(win.clone()));
        let behavior = Arc::new(TrackingBehavior {
            tooltip: "Play/Pause".to_string(),
            ..Default::default()
        });
        let ctrl = CtrlGeneric::with_behavior("Play button", None, behavior);

        // Before layout is attached, window is None and calls are safe no-ops
        assert!(ctrl.get_window().is_none());
        ctrl.capture_mouse();
        ctrl.release_mouse();
        ctrl.notify_tooltip_change();
        assert!(win.tooltip_events.lock().unwrap().is_empty());

        ctrl.set_layout(layout.clone(), Position::from_rect(0, 0, 24, 24));
        assert!(ctrl.get_window().is_some());
        ctrl.capture_mouse();
        ctrl.release_mouse();
        ctrl.notify_tooltip_change();

        assert_eq!(*layout.captures.lock().unwrap(), vec![ctrl.id()]);
        assert_eq!(*layout.releases.lock().unwrap(), vec![ctrl.id()]);
        assert_eq!(
            *win.tooltip_events.lock().unwrap(),
            vec![(ctrl.id(), "Play/Pause".to_string())]
        );
    }
}
