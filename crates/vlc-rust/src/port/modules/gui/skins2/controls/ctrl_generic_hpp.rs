//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/controls/ctrl_generic.hpp`
//! (and companion implementation contracts from `ctrl_generic.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/controls/ctrl_generic.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC media player)

use std::cmp::max;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_unique_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Reference count smart pointer equivalent to `CountedPtr<CtrlGeneric>`.
pub type CtrlGenericPtr<T> = Arc<Mutex<T>>;

/// Skins2 UTF-8 string wrapper mirroring `UString`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct UString(pub String);

impl UString {
    /// Create a new `UString` from any string slice or owned string.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Borrow the underlying UTF-8 string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Return `true` if the string is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Byte length of the underlying UTF-8 string.
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl From<&str> for UString {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for UString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// Rectangular dimension interface mirroring `Box` (`position.hpp`).
pub trait BoxRect {
    /// Width of the rectangular box in pixels.
    fn get_width(&self) -> i32;
    /// Height of the rectangular box in pixels.
    fn get_height(&self) -> i32;
}

/// Concrete rectangular box mirroring `SkinsRect` / `Box` usage in `notifyLayoutMaxSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SimpleBox {
    pub width: i32,
    pub height: i32,
}

impl SimpleBox {
    /// Construct a box with explicit width and height.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

impl BoxRect for SimpleBox {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }
}

/// Reference corner for layout-relative positioning (`Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Control position within a `GenericLayout` mirroring `Position`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub ref_left_top: PositionRef,
    pub ref_right_bottom: PositionRef,
    pub x_keep_ratio: bool,
    pub y_keep_ratio: bool,
}

impl Position {
    /// Create a new `Position` from bounding coordinates.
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

    /// Left coordinate relative to the layout origin.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top coordinate relative to the layout origin.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Right coordinate relative to the layout origin.
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Bottom coordinate relative to the layout origin.
    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    /// Reference corner for the top-left edge.
    pub const fn get_ref_left_top(&self) -> PositionRef {
        self.ref_left_top
    }

    /// Reference corner for the bottom-right edge.
    pub const fn get_ref_right_bottom(&self) -> PositionRef {
        self.ref_right_bottom
    }
}

impl BoxRect for Position {
    fn get_width(&self) -> i32 {
        self.right - self.left
    }

    fn get_height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Mouse button identifiers for skin events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Other(u8),
}

/// Scroll direction for wheel events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Generic UI event passed to `CtrlGeneric::handle_event` (`EvtGeneric`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvtKind {
    MouseMove { x: i32, y: i32 },
    MouseDown { x: i32, y: i32, button: MouseButton },
    MouseUp { x: i32, y: i32, button: MouseButton },
    MouseScroll { x: i32, y: i32, direction: ScrollDirection },
    MouseEnter,
    MouseLeave,
    KeyDown { key_code: u32, modifiers: u32 },
    KeyUp { key_code: u32, modifiers: u32 },
    FocusIn,
    FocusOut,
    Refresh,
}

/// Event wrapper with timestamp mirroring `EvtGeneric`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvtGeneric {
    pub kind: EvtKind,
    pub timestamp: VlcTick,
}

impl EvtGeneric {
    /// Construct an event with an invalid/unspecified timestamp.
    pub const fn new(kind: EvtKind) -> Self {
        Self {
            kind,
            timestamp: VLC_TICK_INVALID,
        }
    }

    /// Construct an event with an explicit VLC tick timestamp.
    pub const fn with_timestamp(kind: EvtKind, timestamp: VlcTick) -> Self {
        Self { kind, timestamp }
    }
}

/// Lightweight offscreen graphics surface abstraction mirroring `OSGraphics`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OSGraphics {
    pub width: i32,
    pub height: i32,
    pub draw_calls: Vec<DrawRect>,
}

/// Recorded draw operation on `OSGraphics`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DrawRect {
    pub x_dest: i32,
    pub y_dest: i32,
    pub width: i32,
    pub height: i32,
}

impl OSGraphics {
    /// Create a graphics target with given dimensions.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
            draw_calls: Vec::new(),
        }
    }

    /// Record a draw operation in the target graphics surface.
    pub fn record_draw(&mut self, x_dest: i32, y_dest: i32, width: i32, height: i32) {
        self.draw_calls.push(DrawRect {
            x_dest,
            y_dest,
            width,
            height,
        });
    }
}

/// Observer callback trait mirroring `Observer<S, ARG = void>`.
pub trait Observer<S>: Send + Sync {
    /// Called when an observed subject notifies its observers.
    fn on_update(&mut self, subject: &S);
}

#[derive(Debug)]
struct VarBoolInner {
    id: u64,
    value: bool,
    observers: Vec<u64>,
}

/// Observable boolean variable mirroring `VarBool` / `Subject<VarBool>`.
#[derive(Debug, Clone)]
pub struct VarBool {
    inner: Arc<Mutex<VarBoolInner>>,
}

impl PartialEq for VarBool {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl Eq for VarBool {}

impl VarBool {
    /// Create a new `VarBool` initialized to `initial`.
    pub fn new(initial: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VarBoolInner {
                id: next_unique_id(),
                value: initial,
                observers: Vec::new(),
            })),
        }
    }

    /// Unique identity of this variable (used to distinguish observed subjects).
    pub fn id(&self) -> u64 {
        match self.inner.lock() {
            Ok(guard) => guard.id,
            Err(poisoned) => poisoned.into_inner().id,
        }
    }

    /// Read the current boolean value.
    pub fn get(&self) -> bool {
        match self.inner.lock() {
            Ok(guard) => guard.value,
            Err(poisoned) => poisoned.into_inner().value,
        }
    }

    /// Update the boolean value.
    pub fn set(&self, value: bool) {
        let mut guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.value = value;
    }

    /// Register an observer token (`addObserver`). Duplicates are ignored.
    pub fn add_observer(&self, observer_id: u64) {
        let mut guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if !guard.observers.contains(&observer_id) {
            guard.observers.push(observer_id);
        }
    }

    /// Unregister an observer token (`delObserver`). Missing tokens are ignored.
    pub fn del_observer(&self, observer_id: u64) {
        let mut guard = match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.observers.retain(|&id| id != observer_id);
    }

    /// Snapshot of currently registered observer IDs.
    pub fn observer_count(&self) -> usize {
        match self.inner.lock() {
            Ok(guard) => guard.observers.len(),
            Err(poisoned) => poisoned.into_inner().observers.len(),
        }
    }
}

/// Top-level window notification target mirroring `TopWindow`.
pub trait TopWindow: Send + Sync {
    /// Window identifier.
    fn window_id(&self) -> u64;
    /// Called when a control's tooltip text changes (`onTooltipChange`).
    fn on_tooltip_change(&self, control_id: u64);
}

/// Layout callback target mirroring `GenericLayout` interactions from `CtrlGeneric`.
pub trait GenericLayout: Send + Sync {
    /// Notify the layout that a control region needs repainting (`onControlUpdate`).
    fn on_control_update(
        &self,
        control_id: u64,
        width: i32,
        height: i32,
        x_offset: i32,
        y_offset: i32,
    );

    /// Ask the layout to capture the mouse for `control_id` (`onControlCapture`).
    fn on_control_capture(&self, control_id: u64);

    /// Ask the layout to release the mouse from `control_id` (`onControlRelease`).
    fn on_control_release(&self, control_id: u64);

    /// Return the associated `TopWindow`, if any (`getWindow`).
    fn get_window(&self) -> Option<Arc<dyn TopWindow>>;
}

/// Shared control trait mirroring the public virtual interface of `CtrlGeneric`.
pub trait CtrlGeneric {
    /// Handle an event on the control (`handleEvent`).
    fn handle_event(&mut self, _event: &EvtGeneric) {}

    /// Check whether coordinates are inside the control (`mouseOver`).
    fn mouse_over(&self, _x: i32, _y: i32) -> bool {
        false
    }

    /// Draw the control on the given graphics (`draw = 0`).
    fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32);

    /// Set the position and the associated layout of the control (`setLayout`).
    fn set_layout(&mut self, layout: Arc<dyn GenericLayout>, position: Position) -> VlcResult<()>;

    /// Detach the control from its current layout (`unsetLayout`).
    fn unset_layout(&mut self) -> VlcResult<()>;

    /// Get the position of the control in the layout, if any (`getPosition`).
    fn get_position(&self) -> Option<&Position>;

    /// Get the text of the tooltip (`getTooltipText`).
    fn get_tooltip_text(&self) -> UString {
        UString::new("")
    }

    /// Overload this method to react when the layout is resized (`onResize`).
    fn on_resize(&mut self) {}

    /// Get the help text (`getHelpText`).
    fn get_help_text(&self) -> &UString;

    /// Return `true` if the control can gain focus (`isFocusable`).
    fn is_focusable(&self) -> bool {
        false
    }

    /// Return `true` if the control can be scrollable (`isScrollable`).
    fn is_scrollable(&self) -> bool {
        false
    }

    /// Return `true` if the control is visible (`isVisible`).
    fn is_visible(&self) -> bool;

    /// Get the type of control (custom RTTI, `getType`).
    fn get_type(&self) -> &str {
        ""
    }
}

/// Reusable base state and protected helper methods for `CtrlGeneric` subclasses.
///
/// Mirrors the protected and private fields of `CtrlGeneric`:
/// - `m_pLayout` -> `layout`
/// - `m_pVisible` -> `visible`
/// - `m_pPosition` -> `position`
/// - `m_help` -> `help`
#[derive(Clone)]
pub struct CtrlGenericBase {
    control_id: u64,
    layout: Option<Arc<dyn GenericLayout>>,
    visible: Option<VarBool>,
    position: Option<Position>,
    help: UString,
}

impl std::fmt::Debug for CtrlGenericBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CtrlGenericBase")
            .field("control_id", &self.control_id)
            .field("has_layout", &self.layout.is_some())
            .field("visible", &self.visible)
            .field("position", &self.position)
            .field("help", &self.help)
            .finish()
    }
}

impl CtrlGenericBase {
    /// Construct a new `CtrlGenericBase`.
    ///
    /// If `visible` is `None`, the control is always visible. Otherwise, this
    /// registers itself as an observer on `visible`.
    pub fn new(help: impl Into<UString>, visible: Option<VarBool>) -> Self {
        let control_id = next_unique_id();
        if let Some(ref vis) = visible {
            vis.add_observer(control_id);
        }
        Self {
            control_id,
            layout: None,
            visible,
            position: None,
            help: help.into(),
        }
    }

    /// Unique control instance identifier used in layout/window callbacks.
    pub const fn control_id(&self) -> u64 {
        self.control_id
    }

    /// Borrow the help text (`getHelpText`).
    pub const fn get_help_text(&self) -> &UString {
        &self.help
    }

    /// Borrow the current position in the layout, if any (`getPosition`).
    pub const fn get_position(&self) -> Option<&Position> {
        self.position.as_ref()
    }

    /// Borrow the associated visibility variable, if any.
    pub const fn get_visible_var(&self) -> Option<&VarBool> {
        self.visible.as_ref()
    }

    /// Return `true` if a layout is currently attached.
    pub const fn has_layout(&self) -> bool {
        self.layout.is_some()
    }

    /// Set the position and associated layout of the control (`setLayout`).
    ///
    /// Returns an error if a layout is already attached (matching `assert(!m_pLayout && pLayout)`).
    pub fn set_layout(
        &mut self,
        layout: Arc<dyn GenericLayout>,
        position: Position,
    ) -> VlcResult<()> {
        if self.layout.is_some() {
            return Err(VlcError::InvalidArg(
                "CtrlGeneric already has an attached layout".to_owned(),
            ));
        }
        self.layout = Some(layout);
        self.position = Some(position);
        Ok(())
    }

    /// Detach the control from its layout and clear its position (`unsetLayout`).
    ///
    /// Returns an error if no layout is attached (matching `assert(m_pLayout)`).
    pub fn unset_layout(&mut self) -> VlcResult<()> {
        if self.layout.is_none() {
            return Err(VlcError::InvalidArg(
                "CtrlGeneric has no attached layout to unset".to_owned(),
            ));
        }
        self.position = None;
        self.layout = None;
        Ok(())
    }

    /// Notify the layout that the control image has changed (`notifyLayout`).
    ///
    /// Non-positive `width` or `height` falls back to the attached `Position` size.
    pub fn notify_layout(&self, width: i32, height: i32, x_offset: i32, y_offset: i32) {
        if let Some(ref layout) = self.layout {
            let pos_w = self.position.map_or(0, |p| p.get_width());
            let pos_h = self.position.map_or(0, |p| p.get_height());
            let resolved_w = if width > 0 { width } else { pos_w };
            let resolved_h = if height > 0 { height } else { pos_h };
            layout.on_control_update(self.control_id, resolved_w, resolved_h, x_offset, y_offset);
        }
    }

    /// Notify the layout using default parameters (`(-1, -1, 0, 0)`).
    pub fn notify_layout_full(&self) {
        self.notify_layout(-1, -1, 0, 0);
    }

    /// Notify the layout using the maximum dimensions of optional boxes (`notifyLayoutMaxSize`).
    pub fn notify_layout_max_size(&self, img1: Option<&dyn BoxRect>, img2: Option<&dyn BoxRect>) {
        match (img1, img2) {
            (None, None) => self.notify_layout_full(),
            (None, Some(b2)) => self.notify_layout(b2.get_width(), b2.get_height(), 0, 0),
            (Some(b1), None) => self.notify_layout(b1.get_width(), b1.get_height(), 0, 0),
            (Some(b1), Some(b2)) => self.notify_layout(
                max(b1.get_width(), b2.get_width()),
                max(b1.get_height(), b2.get_height()),
                0,
                0,
            ),
        }
    }

    /// Ask the layout to capture the mouse (`captureMouse`).
    pub fn capture_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.on_control_capture(self.control_id);
        }
    }

    /// Ask the layout to release the mouse (`releaseMouse`).
    pub fn release_mouse(&self) {
        if let Some(ref layout) = self.layout {
            layout.on_control_release(self.control_id);
        }
    }

    /// Notify the associated window that the tooltip changed (`notifyTooltipChange`).
    pub fn notify_tooltip_change(&self) {
        if let Some(win) = self.get_window() {
            win.on_tooltip_change(self.control_id);
        }
    }

    /// Get the associated `TopWindow`, if any (`getWindow`).
    pub fn get_window(&self) -> Option<Arc<dyn TopWindow>> {
        self.layout.as_ref().and_then(|layout| layout.get_window())
    }

    /// Return `true` if the control is visible (`isVisible`).
    ///
    /// A control with no visibility variable (`None`) is always visible.
    pub fn is_visible(&self) -> bool {
        self.visible.as_ref().is_none_or(|v| v.get())
    }

    /// Dispatch a `VarBool` update (`onUpdate`).
    ///
    /// If `variable` is this control's visibility variable, the layout is
    /// notified to redraw; otherwise `on_var_bool_update` is invoked.
    pub fn on_update<F>(&self, variable: &VarBool, mut on_var_bool_update: F)
    where
        F: FnMut(&VarBool),
    {
        let is_visibility_var = self
            .visible
            .as_ref()
            .is_some_and(|vis| vis.id() == variable.id());
        if is_visibility_var {
            self.notify_layout_full();
        } else {
            on_var_bool_update(variable);
        }
    }
}

impl Drop for CtrlGenericBase {
    fn drop(&mut self) {
        if let Some(ref vis) = self.visible {
            vis.del_observer(self.control_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockWindow {
        tooltip_notifications: Mutex<Vec<u64>>,
    }

    impl TopWindow for MockWindow {
        fn window_id(&self) -> u64 {
            42
        }

        fn on_tooltip_change(&self, control_id: u64) {
            self.tooltip_notifications.lock().unwrap().push(control_id);
        }
    }

    #[derive(Default)]
    struct MockLayout {
        updates: Mutex<Vec<(u64, i32, i32, i32, i32)>>,
        captures: Mutex<Vec<u64>>,
        releases: Mutex<Vec<u64>>,
        window: Option<Arc<MockWindow>>,
    }

    impl GenericLayout for MockLayout {
        fn on_control_update(
            &self,
            control_id: u64,
            width: i32,
            height: i32,
            x_offset: i32,
            y_offset: i32,
        ) {
            self.updates
                .lock()
                .unwrap()
                .push((control_id, width, height, x_offset, y_offset));
        }

        fn on_control_capture(&self, control_id: u64) {
            self.captures.lock().unwrap().push(control_id);
        }

        fn on_control_release(&self, control_id: u64) {
            self.releases.lock().unwrap().push(control_id);
        }

        fn get_window(&self) -> Option<Arc<dyn TopWindow>> {
            self.window
                .as_ref()
                .map(|w| Arc::clone(w) as Arc<dyn TopWindow>)
        }
    }

    struct DummyCtrl {
        base: CtrlGenericBase,
        position_changes: usize,
        last_bool_update: Option<bool>,
    }

    impl DummyCtrl {
        fn new(help: &str, visible: Option<VarBool>) -> Self {
            Self {
                base: CtrlGenericBase::new(help, visible),
                position_changes: 0,
                last_bool_update: None,
            }
        }
    }

    impl CtrlGeneric for DummyCtrl {
        fn draw(&mut self, image: &mut OSGraphics, x_dest: i32, y_dest: i32, w: i32, h: i32) {
            image.record_draw(x_dest, y_dest, w, h);
        }

        fn set_layout(
            &mut self,
            layout: Arc<dyn GenericLayout>,
            position: Position,
        ) -> VlcResult<()> {
            self.base.set_layout(layout, position)?;
            self.position_changes += 1;
            Ok(())
        }

        fn unset_layout(&mut self) -> VlcResult<()> {
            self.base.unset_layout()
        }

        fn get_position(&self) -> Option<&Position> {
            self.base.get_position()
        }

        fn get_help_text(&self) -> &UString {
            self.base.get_help_text()
        }

        fn is_visible(&self) -> bool {
            self.base.is_visible()
        }

        fn get_type(&self) -> &str {
            "dummy"
        }
    }

    #[test]
    fn visibility_and_observer_lifecycle() {
        let always_vis = DummyCtrl::new("always", None);
        assert!(always_vis.is_visible());
        assert_eq!(always_vis.get_help_text().as_str(), "always");
        assert!(!always_vis.is_focusable());
        assert!(!always_vis.is_scrollable());
        assert!(!always_vis.mouse_over(10, 10));
        assert_eq!(always_vis.get_tooltip_text().as_str(), "");

        let vis = VarBool::new(false);
        assert_eq!(vis.observer_count(), 0);
        {
            let ctrl = DummyCtrl::new("toggleable", Some(vis.clone()));
            assert_eq!(vis.observer_count(), 1);
            assert!(!ctrl.is_visible());
            vis.set(true);
            assert!(ctrl.is_visible());
        }
        assert_eq!(vis.observer_count(), 0);
    }

    #[test]
    fn layout_attachment_notify_and_max_size() {
        let win = Arc::new(MockWindow::default());
        let layout = Arc::new(MockLayout {
            window: Some(Arc::clone(&win)),
            ..Default::default()
        });
        let mut ctrl = DummyCtrl::new("help", None);
        let pos = Position::new(10, 20, 110, 70);

        ctrl.set_layout(Arc::clone(&layout) as Arc<dyn GenericLayout>, pos)
            .unwrap();
        assert_eq!(ctrl.position_changes, 1);
        assert!(ctrl.set_layout(layout.clone(), pos).is_err());

        ctrl.base.notify_layout_full();
        ctrl.base
            .notify_layout_max_size(Some(&SimpleBox::new(30, 80)), Some(&SimpleBox::new(50, 40)));
        ctrl.base
            .notify_layout_max_size(None, Some(&SimpleBox::new(15, 25)));
        ctrl.base.notify_layout_max_size(None, None);

        let updates = layout.updates.lock().unwrap();
        assert_eq!(updates.len(), 4);
        assert_eq!(updates[0], (ctrl.base.control_id(), 100, 50, 0, 0));
        assert_eq!(updates[1], (ctrl.base.control_id(), 50, 80, 0, 0));
        assert_eq!(updates[2], (ctrl.base.control_id(), 15, 25, 0, 0));
        assert_eq!(updates[3], (ctrl.base.control_id(), 100, 50, 0, 0));
        drop(updates);

        ctrl.base.capture_mouse();
        ctrl.base.release_mouse();
        ctrl.base.notify_tooltip_change();
        assert_eq!(&*layout.captures.lock().unwrap(), &[ctrl.base.control_id()]);
        assert_eq!(&*layout.releases.lock().unwrap(), &[ctrl.base.control_id()]);
        assert_eq!(
            &*win.tooltip_notifications.lock().unwrap(),
            &[ctrl.base.control_id()]
        );

        ctrl.unset_layout().unwrap();
        assert!(ctrl.get_position().is_none());
        assert!(ctrl.unset_layout().is_err());
    }

    #[test]
    fn on_update_routes_visibility_vs_other_var() {
        let vis = VarBool::new(true);
        let other = VarBool::new(false);
        let layout = Arc::new(MockLayout::default());
        let mut ctrl = DummyCtrl::new("ctx", Some(vis.clone()));
        ctrl.set_layout(layout.clone(), Position::new(0, 0, 64, 32))
            .unwrap();

        let last_bool = &mut ctrl.last_bool_update;
        ctrl.base.on_update(&vis, |v| {
            *last_bool = Some(v.get());
        });
        assert!(ctrl.last_bool_update.is_none());
        assert_eq!(layout.updates.lock().unwrap().len(), 1);

        let last_bool = &mut ctrl.last_bool_update;
        ctrl.base.on_update(&other, |v| {
            *last_bool = Some(v.get());
        });
        assert_eq!(ctrl.last_bool_update, Some(false));
        assert_eq!(layout.updates.lock().unwrap().len(), 1);
    }

    #[test]
    fn draw_records_into_graphics() {
        let mut ctrl = DummyCtrl::new("draw", None);
        let mut gfx = OSGraphics::new(200, 100);
        ctrl.draw(&mut gfx, 5, 10, 40, 20);
        assert_eq!(
            gfx.draw_calls,
            vec![DrawRect {
                x_dest: 5,
                y_dest: 10,
                width: 40,
                height: 20,
            }]
        );
    }
}
