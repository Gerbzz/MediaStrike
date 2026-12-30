//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_window.hpp`
//! (with behavioral contract from `modules/gui/skins2/src/generic_window.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/src/generic_window.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Window role classification (`GenericWindow::WindowType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WindowType {
    /// Standard top-level skin window.
    #[default]
    TopWindow,
    /// Video output container window.
    VoutWindow,
    /// Fullscreen video/skin window.
    FullscreenWindow,
    /// Fullscreen controller overlay window.
    FscWindow,
}

/// Screen/monitor or window rectangle (`x`, `y`, `width`, `height`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Monitor geometry returned by `GenericWindow::get_monitor_info`.
pub type MonitorInfo = WindowRect;

/// Minimal pure-Rust representation of VLC's `struct vlc_window` configuration
/// populated by `GenericWindow::update_window_configuration`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindowConfig {
    pub os_handle: u64,
    pub window_type: WindowType,
    pub width: i32,
    pub height: i32,
}

/// Focus change event (`EvtFocus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtFocus {
    pub focused: bool,
}

/// Context/popup menu event (`EvtMenu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtMenu {
    pub item_id: i32,
}

/// Pointer motion event (`EvtMotion`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtMotion {
    pub x: i32,
    pub y: i32,
}

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtMouse {
    pub button: i32,
    pub x: i32,
    pub y: i32,
    pub action: i32,
}

/// Pointer leave event (`EvtLeave`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtLeave;

/// Keyboard event (`EvtKey`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtKey {
    pub key: i32,
    pub state: i32,
    pub modifiers: i32,
}

/// Repaint/refresh region event (`EvtRefresh`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtRefresh {
    pub x_start: i32,
    pub y_start: i32,
    pub width: i32,
    pub height: i32,
}

impl EvtRefresh {
    pub const fn new(x_start: i32, y_start: i32, width: i32, height: i32) -> Self {
        Self {
            x_start,
            y_start,
            width,
            height,
        }
    }

    pub const fn get_x_start(&self) -> i32 {
        self.x_start
    }

    pub const fn get_y_start(&self) -> i32 {
        self.y_start
    }

    pub const fn get_width(&self) -> i32 {
        self.width
    }

    pub const fn get_height(&self) -> i32 {
        self.height
    }
}

/// Mouse wheel / scroll event (`EvtScroll`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtScroll {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

/// Drag-and-drop enter event (`EvtDragEnter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragEnter;

/// Drag-and-drop leave event (`EvtDragLeave`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragLeave;

/// Drag-and-drop motion event (`EvtDragOver`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragOver {
    pub x: i32,
    pub y: i32,
}

/// Drag-and-drop payload event (`EvtDragDrop`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EvtDragDrop {
    pub files: Vec<String>,
    pub x: i32,
    pub y: i32,
}

/// Unified window event enum (`EvtGeneric` hierarchy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvtGeneric {
    Focus(EvtFocus),
    Menu(EvtMenu),
    Motion(EvtMotion),
    Mouse(EvtMouse),
    Leave(EvtLeave),
    Key(EvtKey),
    Refresh(EvtRefresh),
    Scroll(EvtScroll),
    DragEnter(EvtDragEnter),
    DragLeave(EvtDragLeave),
    DragOver(EvtDragOver),
    DragDrop(EvtDragDrop),
}

/// Read-only boolean skin variable interface (`VarBool`).
pub trait VarBool {
    /// Returns the variable type string (`"bool"`).
    fn var_type(&self) -> &'static str {
        "bool"
    }

    /// Returns the current boolean value.
    fn get(&self) -> bool;
}

/// Observable read/write boolean variable (`VarBoolImpl`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VarBoolImpl {
    value: bool,
    notify_count: u64,
}

impl VarBoolImpl {
    pub const fn new() -> Self {
        Self {
            value: false,
            notify_count: 0,
        }
    }

    pub const fn with_value(value: bool) -> Self {
        Self {
            value,
            notify_count: 0,
        }
    }

    /// Updates the internal value and increments the notification counter if it changed.
    /// Returns `true` if the value changed and observers should be notified.
    pub fn set(&mut self, value: bool) -> bool {
        if value != self.value {
            self.value = value;
            self.notify_count = self.notify_count.wrapping_add(1);
            true
        } else {
            false
        }
    }

    /// Total number of state-change notifications emitted.
    pub const fn notify_count(&self) -> u64 {
        self.notify_count
    }
}

impl VarBool for VarBoolImpl {
    fn get(&self) -> bool {
        self.value
    }
}

/// OS-specific delegate interface for [`GenericWindow`] (`OSWindow`).
pub trait OsWindow {
    /// Show the OS window.
    fn show(&mut self);

    /// Hide the OS window.
    fn hide(&mut self);

    /// Move and resize the OS window.
    fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32);

    /// Bring the OS window to the top of the Z-order.
    fn raise(&mut self);

    /// Set window opacity (`0` = transparent, `255` = opaque).
    fn set_opacity(&mut self, value: u8);

    /// Toggle always-on-top behavior.
    fn toggle_on_top(&mut self, on_top: bool);

    /// Populate native window handle configuration (`setOSHandle`).
    fn set_os_handle(&self, wnd: &mut VlcWindowConfig);

    /// Reparent this OS window under `parent_id` with updated geometry.
    fn reparent(&mut self, parent_id: Option<u64>, x: i32, y: i32, w: i32, h: i32);

    /// Request OS invalidation of a client rectangle.
    /// Returning `false` signals that the caller must fall back to `refresh`.
    fn invalidate_rect(&mut self, left: i32, top: i32, width: i32, height: i32) -> bool;

    /// Opaque identifier of this OS window for reparenting.
    fn os_window_id(&self) -> u64;

    /// Query the monitor bounds containing this OS window.
    fn monitor_info(&self) -> MonitorInfo;
}

/// Overridable subclass hooks matching virtual methods on C++ `GenericWindow`.
pub trait GenericWindowDelegate {
    fn type_name(&self) -> &str {
        "Generic"
    }

    fn process_focus(&mut self, _evt: &EvtFocus) {}
    fn process_menu(&mut self, _evt: &EvtMenu) {}
    fn process_motion(&mut self, _evt: &EvtMotion) {}
    fn process_mouse(&mut self, _evt: &EvtMouse) {}
    fn process_leave(&mut self, _evt: &EvtLeave) {}
    fn process_key(&mut self, _evt: &EvtKey) {}
    fn process_scroll(&mut self, _evt: &EvtScroll) {}
    fn process_drag_enter(&mut self, _evt: &EvtDragEnter) {}
    fn process_drag_leave(&mut self, _evt: &EvtDragLeave) {}
    fn process_drag_over(&mut self, _evt: &EvtDragOver) {}
    fn process_drag_drop(&mut self, _evt: &EvtDragDrop) {}

    fn refresh(&mut self, _left: i32, _top: i32, _width: i32, _height: i32) {}
}

/// Default no-op delegate for standalone [`GenericWindow`] instances.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultWindowDelegate;

impl GenericWindowDelegate for DefaultWindowDelegate {}

/// Generic skinnable window (`GenericWindow` in `generic_window.hpp`).
pub struct GenericWindow {
    window_type: WindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    drag_drop: bool,
    play_on_drop: bool,
    os_window: Option<Box<dyn OsWindow>>,
    var_visible: VarBoolImpl,
    observed_visible: bool,
    delegate: Box<dyn GenericWindowDelegate>,
}

impl fmt::Debug for GenericWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GenericWindow")
            .field("window_type", &self.window_type)
            .field("left", &self.left)
            .field("top", &self.top)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("drag_drop", &self.drag_drop)
            .field("play_on_drop", &self.play_on_drop)
            .field("has_os_window", &self.os_window.is_some())
            .field("visible", &self.var_visible.get())
            .finish()
    }
}

impl GenericWindow {
    /// Constructs a new `GenericWindow` (`m_width = 0`, `m_height = 0`, initially hidden).
    pub fn new(
        x_pos: i32,
        y_pos: i32,
        drag_drop: bool,
        play_on_drop: bool,
        window_type: WindowType,
        os_window: Option<Box<dyn OsWindow>>,
    ) -> Self {
        Self::with_delegate(
            x_pos,
            y_pos,
            drag_drop,
            play_on_drop,
            window_type,
            os_window,
            Box::new(DefaultWindowDelegate),
        )
    }

    /// Constructs a `GenericWindow` with a custom [`GenericWindowDelegate`] for virtual overrides.
    pub fn with_delegate(
        x_pos: i32,
        y_pos: i32,
        drag_drop: bool,
        play_on_drop: bool,
        window_type: WindowType,
        os_window: Option<Box<dyn OsWindow>>,
        delegate: Box<dyn GenericWindowDelegate>,
    ) -> Self {
        Self {
            window_type,
            left: x_pos,
            top: y_pos,
            width: 0,
            height: 0,
            drag_drop,
            play_on_drop,
            os_window,
            var_visible: VarBoolImpl::new(),
            observed_visible: false,
            delegate,
        }
    }

    /// Dispatches any [`EvtGeneric`] variant to the corresponding event handler.
    pub fn process_event(&mut self, evt: &EvtGeneric) {
        match evt {
            EvtGeneric::Focus(e) => self.process_focus(e),
            EvtGeneric::Menu(e) => self.process_menu(e),
            EvtGeneric::Motion(e) => self.process_motion(e),
            EvtGeneric::Mouse(e) => self.process_mouse(e),
            EvtGeneric::Leave(e) => self.process_leave(e),
            EvtGeneric::Key(e) => self.process_key(e),
            EvtGeneric::Scroll(e) => self.process_scroll(e),
            EvtGeneric::DragEnter(e) => self.process_drag_enter(e),
            EvtGeneric::DragLeave(e) => self.process_drag_leave(e),
            EvtGeneric::DragOver(e) => self.process_drag_over(e),
            EvtGeneric::DragDrop(e) => self.process_drag_drop(e),
            EvtGeneric::Refresh(e) => self.process_refresh(e),
        }
    }

    pub fn process_focus(&mut self, evt: &EvtFocus) {
        self.delegate.process_focus(evt);
    }

    pub fn process_menu(&mut self, evt: &EvtMenu) {
        self.delegate.process_menu(evt);
    }

    pub fn process_motion(&mut self, evt: &EvtMotion) {
        self.delegate.process_motion(evt);
    }

    pub fn process_mouse(&mut self, evt: &EvtMouse) {
        self.delegate.process_mouse(evt);
    }

    pub fn process_leave(&mut self, evt: &EvtLeave) {
        self.delegate.process_leave(evt);
    }

    pub fn process_key(&mut self, evt: &EvtKey) {
        self.delegate.process_key(evt);
    }

    pub fn process_scroll(&mut self, evt: &EvtScroll) {
        self.delegate.process_scroll(evt);
    }

    pub fn process_drag_enter(&mut self, evt: &EvtDragEnter) {
        self.delegate.process_drag_enter(evt);
    }

    pub fn process_drag_leave(&mut self, evt: &EvtDragLeave) {
        self.delegate.process_drag_leave(evt);
    }

    pub fn process_drag_over(&mut self, evt: &EvtDragOver) {
        self.delegate.process_drag_over(evt);
    }

    pub fn process_drag_drop(&mut self, evt: &EvtDragDrop) {
        self.delegate.process_drag_drop(evt);
    }

    /// Handles `EvtRefresh` by forwarding its bounds to [`Self::refresh`].
    pub fn process_refresh(&mut self, evt: &EvtRefresh) {
        self.refresh(
            evt.get_x_start(),
            evt.get_y_start(),
            evt.get_width(),
            evt.get_height(),
        );
    }

    /// Resizes the window. Ignores zero `width` or `height` (matching upstream guard).
    pub fn resize(&mut self, width: i32, height: i32) {
        if width == 0 || height == 0 {
            return;
        }
        self.width = width;
        self.height = height;

        let visible = self.is_visible();
        if visible && let Some(os_win) = self.os_window.as_mut() {
            os_win.move_resize(self.left, self.top, width, height);
        }
    }

    /// Refreshes a rectangular area of the window.
    pub fn refresh(&mut self, left: i32, top: i32, width: i32, height: i32) {
        self.delegate.refresh(left, top, width, height);
    }

    /// Invalidates a rectangular area on the OS window, falling back to [`Self::refresh`]
    /// if the OS window reports invalidation is unsupported.
    pub fn invalidate_rect(&mut self, left: i32, top: i32, width: i32, height: i32) {
        let supported = match self.os_window.as_mut() {
            Some(os_win) => Some(os_win.invalidate_rect(left, top, width, height)),
            None => None,
        };
        if supported == Some(false) {
            self.refresh(left, top, width, height);
        }
    }

    /// Returns the window X coordinate (`getLeft`).
    pub const fn left(&self) -> i32 {
        self.left
    }

    /// Returns the window Y coordinate (`getTop`).
    pub const fn top(&self) -> i32 {
        self.top
    }

    /// Returns the window width (`getWidth`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the window height (`getHeight`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Whether drag-and-drop was requested for this window.
    pub const fn drag_drop(&self) -> bool {
        self.drag_drop
    }

    /// Whether dropped media should start playback automatically.
    pub const fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    /// Returns the monitor geometry for this window (`getMonitorInfo`).
    pub fn get_monitor_info(&self) -> VlcResult<MonitorInfo> {
        self.os_window
            .as_ref()
            .map(|os_win| os_win.monitor_info())
            .ok_or(VlcError::NoObj)
    }

    /// Read-only access to the visibility variable (`getVisibleVar`).
    pub const fn visible_var(&self) -> &VarBoolImpl {
        &self.var_visible
    }

    /// Mutable access to the visibility variable. Call [`Self::sync_visibility`] after
    /// external mutations to run `on_update`.
    pub fn visible_var_mut(&mut self) -> &mut VarBoolImpl {
        &mut self.var_visible
    }

    /// Synchronizes window visibility if [`Self::visible_var_mut`] was modified directly.
    pub fn sync_visibility(&mut self) {
        let current = self.var_visible.get();
        if current != self.observed_visible {
            self.observed_visible = current;
            self.on_update();
        }
    }

    /// String type name (`getType()` returning `"Generic"` by default).
    pub fn type_name(&self) -> &str {
        self.delegate.type_name()
    }

    /// Updates `wnd` with the underlying OS window handle (`updateWindowConfiguration`).
    pub fn update_window_configuration(&self, wnd: &mut VlcWindowConfig) -> VlcResult<()> {
        let os_win = self.os_window.as_ref().ok_or(VlcError::NoObj)?;
        wnd.window_type = self.window_type;
        wnd.width = self.width;
        wnd.height = self.height;
        os_win.set_os_handle(wnd);
        Ok(())
    }

    /// Returns the structural [`WindowType`] (`getType()`).
    pub const fn window_type(&self) -> WindowType {
        self.window_type
    }

    /// Reparents this window under `parent` (`setParent`), keeping existing width/height
    /// when `w <= 0` or `h <= 0` (matching upstream defaults `x=0, y=0, w=-1, h=-1`).
    pub fn set_parent(
        &mut self,
        parent: Option<&GenericWindow>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> VlcResult<()> {
        self.left = x;
        self.top = y;
        if w > 0 {
            self.width = w;
        }
        if h > 0 {
            self.height = h;
        }

        let parent_id = parent
            .and_then(|p| p.os_window.as_ref())
            .map(|os| os.os_window_id());
        let os_win = self.os_window.as_mut().ok_or(VlcError::NoObj)?;
        os_win.reparent(parent_id, self.left, self.top, self.width, self.height);
        Ok(())
    }

    /// Returns a reference to the underlying OS window delegate (`getOSWindow`).
    pub fn os_window(&self) -> Option<&dyn OsWindow> {
        self.os_window.as_deref()
    }

    /// Returns a mutable reference to the underlying OS window delegate.
    pub fn os_window_mut(&mut self) -> Option<&mut (dyn OsWindow + 'static)> {
        match self.os_window.as_deref_mut() {
            Some(w) => Some(w),
            None => None,
        }
    }

    /// Called when the window is destroyed by the window manager (`onDestroyed`).
    pub fn on_destroyed(&mut self) {
        self.set_visible(false);
    }

    /// Shows the window by setting its visibility variable to `true` (`show`).
    pub fn show(&mut self) {
        self.set_visible(true);
    }

    /// Hides the window by setting its visibility variable to `false` (`hide`).
    pub fn hide(&mut self) {
        self.set_visible(false);
    }

    /// Moves the window to `(left, top)` (`GenericWindow::move`).
    pub fn move_window(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;

        let visible = self.is_visible();
        if visible && let Some(os_win) = self.os_window.as_mut() {
            os_win.move_resize(left, top, self.width, self.height);
        }
    }

    /// Brings the window to the top (`raise`).
    pub fn raise(&mut self) {
        if let Some(os_win) = self.os_window.as_mut() {
            os_win.raise();
        }
    }

    /// Sets the window opacity (`0` = transparent, `255` = opaque).
    pub fn set_opacity(&mut self, value: u8) -> VlcResult<()> {
        let os_win = self.os_window.as_mut().ok_or(VlcError::NoObj)?;
        os_win.set_opacity(value);
        Ok(())
    }

    /// Toggles always-on-top mode (`toggleOnTop`).
    pub fn toggle_on_top(&mut self, on_top: bool) {
        if let Some(os_win) = self.os_window.as_mut() {
            os_win.toggle_on_top(on_top);
        }
    }

    /// Returns whether the window is currently visible (`isVisible`).
    pub fn is_visible(&self) -> bool {
        self.var_visible.get()
    }

    /// Internal visibility transition helper (`VarBoolImpl::set` + `onUpdate`).
    fn set_visible(&mut self, visible: bool) {
        if self.var_visible.set(visible) {
            self.observed_visible = visible;
            self.on_update();
        }
    }

    /// Observer callback invoked when `var_visible` changes (`onUpdate`).
    fn on_update(&mut self) {
        if self.var_visible.get() {
            self.inner_show();
        } else {
            self.inner_hide();
        }
    }

    /// Actually shows the underlying OS window (`innerShow`).
    pub fn inner_show(&mut self) {
        let left = self.left;
        let top = self.top;
        let width = self.width;
        let height = self.height;
        if let Some(os_win) = self.os_window.as_mut() {
            os_win.show();
            os_win.move_resize(left, top, width, height);
        }
    }

    /// Actually hides the underlying OS window (`innerHide`).
    pub fn inner_hide(&mut self) {
        if let Some(os_win) = self.os_window.as_mut() {
            os_win.hide();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockOsState {
        id: u64,
        shown_count: u32,
        hidden_count: u32,
        raise_count: u32,
        last_move_resize: Option<WindowRect>,
        last_opacity: Option<u8>,
        last_on_top: Option<bool>,
        last_reparent: Option<(Option<u64>, WindowRect)>,
        invalidate_supported: bool,
        monitor: MonitorInfo,
    }

    struct MockOsWindow {
        state: Rc<RefCell<MockOsState>>,
    }

    impl MockOsWindow {
        fn new(id: u64, invalidate_supported: bool) -> (Self, Rc<RefCell<MockOsState>>) {
            let state = Rc::new(RefCell::new(MockOsState {
                id,
                invalidate_supported,
                monitor: MonitorInfo::new(0, 0, 1920, 1080),
                ..Default::default()
            }));
            (
                Self {
                    state: Rc::clone(&state),
                },
                state,
            )
        }
    }

    impl OsWindow for MockOsWindow {
        fn show(&mut self) {
            self.state.borrow_mut().shown_count += 1;
        }

        fn hide(&mut self) {
            self.state.borrow_mut().hidden_count += 1;
        }

        fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32) {
            self.state.borrow_mut().last_move_resize = Some(WindowRect::new(left, top, width, height));
        }

        fn raise(&mut self) {
            self.state.borrow_mut().raise_count += 1;
        }

        fn set_opacity(&mut self, value: u8) {
            self.state.borrow_mut().last_opacity = Some(value);
        }

        fn toggle_on_top(&mut self, on_top: bool) {
            self.state.borrow_mut().last_on_top = Some(on_top);
        }

        fn set_os_handle(&self, wnd: &mut VlcWindowConfig) {
            wnd.os_handle = self.state.borrow().id;
        }

        fn reparent(&mut self, parent_id: Option<u64>, x: i32, y: i32, w: i32, h: i32) {
            self.state.borrow_mut().last_reparent = Some((parent_id, WindowRect::new(x, y, w, h)));
        }

        fn invalidate_rect(&mut self, _left: i32, _top: i32, _width: i32, _height: i32) -> bool {
            self.state.borrow().invalidate_supported
        }

        fn os_window_id(&self) -> u64 {
            self.state.borrow().id
        }

        fn monitor_info(&self) -> MonitorInfo {
            self.state.borrow().monitor
        }
    }

    struct RecordingDelegate {
        refreshed: Rc<RefCell<Vec<WindowRect>>>,
    }

    impl GenericWindowDelegate for RecordingDelegate {
        fn refresh(&mut self, left: i32, top: i32, width: i32, height: i32) {
            self.refreshed
                .borrow_mut()
                .push(WindowRect::new(left, top, width, height));
        }
    }

    #[test]
    fn defaults_and_initial_state() {
        let win = GenericWindow::new(100, 200, true, false, WindowType::default(), None);
        assert_eq!(win.window_type(), WindowType::TopWindow);
        assert_eq!(win.type_name(), "Generic");
        assert_eq!(win.left(), 100);
        assert_eq!(win.top(), 200);
        assert_eq!(win.width(), 0);
        assert_eq!(win.height(), 0);
        assert!(win.drag_drop());
        assert!(!win.play_on_drop());
        assert!(!win.is_visible());
        assert_eq!(win.visible_var().var_type(), "bool");
        assert!(win.os_window().is_none());
    }

    #[test]
    fn show_hide_move_resize_and_destroyed_lifecycle() {
        let (os_win, state) = MockOsWindow::new(42, true);
        let mut win = GenericWindow::new(10, 20, false, false, WindowType::VoutWindow, Some(Box::new(os_win)));

        // Move and resize while hidden do not dispatch move_resize yet, and zero size is ignored.
        win.resize(0, 300);
        assert_eq!(win.width(), 0);
        assert_eq!(win.height(), 0);
        win.resize(640, 480);
        win.move_window(30, 40);
        assert!(state.borrow().last_move_resize.is_none());

        // Show triggers innerShow -> show + moveResize; repeated show is a no-op.
        win.show();
        win.show();
        assert!(win.is_visible());
        assert_eq!(state.borrow().shown_count, 1);
        assert_eq!(
            state.borrow().last_move_resize,
            Some(WindowRect::new(30, 40, 640, 480))
        );

        // Moving/resizing while visible dispatches immediately.
        win.move_window(50, 60);
        win.resize(800, 600);
        assert_eq!(
            state.borrow().last_move_resize,
            Some(WindowRect::new(50, 60, 800, 600))
        );

        // Window manager destruction hides via var_visible.
        win.on_destroyed();
        assert!(!win.is_visible());
        assert_eq!(state.borrow().hidden_count, 1);
        win.hide();
        assert_eq!(state.borrow().hidden_count, 1);
    }

    #[test]
    fn invalidate_rect_fallback_and_refresh_event() {
        let refreshed = Rc::new(RefCell::new(Vec::new()));
        let (os_win, state) = MockOsWindow::new(7, false);
        let mut win = GenericWindow::with_delegate(
            0,
            0,
            false,
            false,
            WindowType::TopWindow,
            Some(Box::new(os_win)),
            Box::new(RecordingDelegate {
                refreshed: Rc::clone(&refreshed),
            }),
        );

        // When OS invalidation is unsupported (returns false), invalidate_rect falls back to refresh.
        win.invalidate_rect(1, 2, 30, 40);
        assert_eq!(refreshed.borrow().as_slice(), &[WindowRect::new(1, 2, 30, 40)]);

        // When OS invalidation is supported (returns true), refresh is not invoked.
        state.borrow_mut().invalidate_supported = true;
        win.invalidate_rect(5, 6, 10, 20);
        assert_eq!(refreshed.borrow().len(), 1);

        // EvtRefresh routes to refresh().
        win.process_event(&EvtGeneric::Refresh(EvtRefresh::new(12, 14, 100, 50)));
        assert_eq!(
            refreshed.borrow().as_slice(),
            &[
                WindowRect::new(1, 2, 30, 40),
                WindowRect::new(12, 14, 100, 50),
            ]
        );
    }

    #[test]
    fn set_parent_monitor_info_and_window_config() {
        let (parent_os, _) = MockOsWindow::new(1001, true);
        let parent = GenericWindow::new(0, 0, false, false, WindowType::TopWindow, Some(Box::new(parent_os)));

        let (child_os, child_state) = MockOsWindow::new(2002, true);
        let mut child = GenericWindow::new(0, 0, false, false, WindowType::FscWindow, Some(Box::new(child_os)));
        child.resize(320, 240);

        // Negative w/h preserve existing dimensions.
        child.set_parent(Some(&parent), 15, 25, -1, -1).unwrap();
        assert_eq!(
            child_state.borrow().last_reparent,
            Some((Some(1001), WindowRect::new(15, 25, 320, 240)))
        );

        let mut wnd = VlcWindowConfig::default();
        child.update_window_configuration(&mut wnd).unwrap();
        assert_eq!(wnd.os_handle, 2002);
        assert_eq!(wnd.window_type, WindowType::FscWindow);
        assert_eq!(wnd.width, 320);
        assert_eq!(wnd.height, 240);

        assert_eq!(
            child.get_monitor_info().unwrap(),
            MonitorInfo::new(0, 0, 1920, 1080)
        );
        child.set_opacity(180).unwrap();
        child.raise();
        child.toggle_on_top(true);
        assert_eq!(child_state.borrow().last_opacity, Some(180));
        assert_eq!(child_state.borrow().raise_count, 1);
        assert_eq!(child_state.borrow().last_on_top, Some(true));
    }
}
