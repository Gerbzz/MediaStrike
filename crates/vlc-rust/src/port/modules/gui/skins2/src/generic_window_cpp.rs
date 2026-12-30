//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/generic_window.cpp`
//! (with its corresponding interface definitions from `generic_window.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/generic_window.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with upstream VLC skins2 module)

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_unique_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// Window role classification (`GenericWindow::WindowType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Axis-aligned rectangle in window/screen coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl WindowRect {
    pub const fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

/// Monitor geometry returned by `OSFactory::getMonitorInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorInfo {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Safe representation of an external `struct vlc_window` handle.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcWindowHandle {
    pub id: u64,
    pub label: String,
}

impl VlcWindowHandle {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Refresh window event (`EvtRefresh` from `events/evt_refresh.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtRefresh {
    x_start: i32,
    y_start: i32,
    width: i32,
    height: i32,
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

    pub const fn as_str(&self) -> &'static str {
        "refresh"
    }

    pub const fn x_start(&self) -> i32 {
        self.x_start
    }

    pub const fn y_start(&self) -> i32 {
        self.y_start
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }
}

type BoolObserverFn = Box<dyn FnMut(u64, bool)>;

struct VarBoolInner {
    id: u64,
    value: bool,
    observers: Vec<(u64, Rc<RefCell<BoolObserverFn>>)>,
}

/// Observable boolean variable (`VarBool` / `VarBoolImpl` from `utils/var_bool.hpp`).
#[derive(Clone)]
pub struct VarBool {
    inner: Rc<RefCell<VarBoolInner>>,
}

impl VarBool {
    pub const TYPE_NAME: &'static str = "bool";

    /// Create a new boolean variable initialized to `false` (matching `VarBoolImpl::VarBoolImpl`).
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(VarBoolInner {
                id: next_unique_id(),
                value: false,
                observers: Vec::new(),
            })),
        }
    }

    pub fn id(&self) -> u64 {
        self.inner.borrow().id
    }

    pub fn var_type(&self) -> &'static str {
        Self::TYPE_NAME
    }

    pub fn get(&self) -> bool {
        self.inner.borrow().value
    }

    /// Set the boolean value and notify observers only when the value actually changes.
    pub fn set(&self, value: bool) {
        let notification = {
            let mut inner = self.inner.borrow_mut();
            if value == inner.value {
                None
            } else {
                inner.value = value;
                let id = inner.id;
                let snapshot: Vec<Rc<RefCell<BoolObserverFn>>> =
                    inner.observers.iter().map(|(_, cb)| cb.clone()).collect();
                Some((id, snapshot))
            }
        };

        if let Some((var_id, callbacks)) = notification {
            for cb in callbacks {
                if let Ok(mut func) = cb.try_borrow_mut() {
                    (func)(var_id, value);
                }
            }
        }
    }

    /// Register an observer callback and return its unique observer ID.
    pub fn add_observer<F>(&self, callback: F) -> u64
    where
        F: FnMut(u64, bool) + 'static,
    {
        let obs_id = next_unique_id();
        self.inner
            .borrow_mut()
            .observers
            .push((obs_id, Rc::new(RefCell::new(Box::new(callback)))));
        obs_id
    }

    /// Unregister an observer by ID.
    pub fn del_observer(&self, observer_id: u64) -> bool {
        let mut inner = self.inner.borrow_mut();
        let before = inner.observers.len();
        inner.observers.retain(|(id, _)| *id != observer_id);
        inner.observers.len() != before
    }

    pub fn observer_count(&self) -> usize {
        self.inner.borrow().observers.len()
    }
}

impl Default for VarBool {
    fn default() -> Self {
        Self::new()
    }
}

/// Minimal variable registry (`VarManager::registerVar`).
#[derive(Default)]
pub struct VarManager {
    vars: Vec<VarBool>,
}

impl VarManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_var(&mut self, var: VarBool) {
        self.vars.push(var);
    }

    pub fn len(&self) -> usize {
        self.vars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vars.is_empty()
    }

    pub fn find_by_id(&self, id: u64) -> Option<&VarBool> {
        self.vars.iter().find(|v| v.id() == id)
    }
}

/// OS-specific delegate interface (`OSWindow` from `src/os_window.hpp`).
pub trait OsWindow {
    fn id(&self) -> u64;
    fn show(&mut self);
    fn hide(&mut self);
    fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32);
    fn raise(&mut self);
    fn set_opacity(&mut self, value: u8);
    fn toggle_on_top(&mut self, on_top: bool);
    fn set_os_handle(&mut self, wnd: Option<&VlcWindowHandle>);
    fn reparent(
        &mut self,
        parent: Option<Rc<RefCell<dyn OsWindow>>>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    );
    fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool;
}

/// Abstract OS factory interface (`OSFactory` from `src/os_factory.hpp`).
pub trait OsFactory {
    fn create_os_window(
        &mut self,
        window_id: u64,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<Rc<RefCell<dyn OsWindow>>>,
        window_type: WindowType,
    ) -> Option<Rc<RefCell<dyn OsWindow>>>;

    fn get_monitor_info(&self, os_window: Option<&dyn OsWindow>) -> MonitorInfo;
}

/// Callback invoked when `GenericWindow::refresh` runs (models virtual subclass overrides).
pub type RefreshCallback = Box<dyn FnMut(i32, i32, i32, i32)>;

struct GenericWindowState {
    id: u64,
    window_type: WindowType,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    os_window: Option<Rc<RefCell<dyn OsWindow>>>,
    var_visible: VarBool,
    observer_id: u64,
    os_factory: Rc<RefCell<dyn OsFactory>>,
    refresh_callback: Option<RefreshCallback>,
    refreshed_rects: Vec<WindowRect>,
}

impl GenericWindowState {
    fn is_visible(&self) -> bool {
        self.var_visible.get()
    }

    fn inner_show(&self) {
        if let Some(ref os_win) = self.os_window {
            let mut os = os_win.borrow_mut();
            os.show();
            os.move_resize(self.left, self.top, self.width, self.height);
        }
    }

    fn inner_hide(&self) {
        if let Some(ref os_win) = self.os_window {
            os_win.borrow_mut().hide();
        }
    }

    fn on_update(&self, var_id: u64, visible: bool) {
        if var_id == self.var_visible.id() {
            if visible {
                self.inner_show();
            } else {
                self.inner_hide();
            }
        }
    }

    fn refresh(&mut self, left: i32, top: i32, width: i32, height: i32) {
        self.refreshed_rects
            .push(WindowRect::new(left, top, width, height));
        if let Some(ref mut cb) = self.refresh_callback {
            cb(left, top, width, height);
        }
    }
}

/// Generic skinnable window (`GenericWindow` from `generic_window.cpp` / `generic_window.hpp`).
pub struct GenericWindow {
    state: Rc<RefCell<GenericWindowState>>,
}

impl GenericWindow {
    /// Construct a new `GenericWindow`, allocate its `OSWindow` via `OSFactory`,
    /// register its visibility variable, and subscribe as an observer.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        os_factory: Rc<RefCell<dyn OsFactory>>,
        var_manager: Option<&mut VarManager>,
        left: i32,
        top: i32,
        drag_drop: bool,
        play_on_drop: bool,
        parent: Option<&GenericWindow>,
        window_type: WindowType,
    ) -> Self {
        let id = next_unique_id();
        let os_parent = parent.and_then(|p| p.os_window());

        let os_window = os_factory.borrow_mut().create_os_window(
            id,
            drag_drop,
            play_on_drop,
            os_parent,
            window_type,
        );

        let var_visible = VarBool::new();
        if let Some(vm) = var_manager {
            vm.register_var(var_visible.clone());
        }

        let state = Rc::new(RefCell::new(GenericWindowState {
            id,
            window_type,
            left,
            top,
            width: 0,
            height: 0,
            os_window,
            var_visible: var_visible.clone(),
            observer_id: 0,
            os_factory,
            refresh_callback: None,
            refreshed_rects: Vec::new(),
        }));

        let weak_state: Weak<RefCell<GenericWindowState>> = Rc::downgrade(&state);
        let observer_id = var_visible.add_observer(move |var_id, visible| {
            if let Some(strong) = weak_state.upgrade() {
                strong.borrow().on_update(var_id, visible);
            }
        });
        state.borrow_mut().observer_id = observer_id;

        Self { state }
    }

    pub fn id(&self) -> u64 {
        self.state.borrow().id
    }

    pub fn window_type(&self) -> WindowType {
        self.state.borrow().window_type
    }

    /// Window type name (`GenericWindow::getType() const`).
    pub fn type_name(&self) -> &'static str {
        "Generic"
    }

    pub fn left(&self) -> i32 {
        self.state.borrow().left
    }

    pub fn top(&self) -> i32 {
        self.state.borrow().top
    }

    pub fn width(&self) -> i32 {
        self.state.borrow().width
    }

    pub fn height(&self) -> i32 {
        self.state.borrow().height
    }

    pub fn is_visible(&self) -> bool {
        self.state.borrow().is_visible()
    }

    pub fn visible_var(&self) -> VarBool {
        self.state.borrow().var_visible.clone()
    }

    pub fn os_window(&self) -> Option<Rc<RefCell<dyn OsWindow>>> {
        self.state.borrow().os_window.clone()
    }

    /// Install a custom refresh handler (simulating subclass `virtual void refresh(...)`).
    pub fn set_refresh_handler<F>(&self, handler: F)
    where
        F: FnMut(i32, i32, i32, i32) + 'static,
    {
        self.state.borrow_mut().refresh_callback = Some(Box::new(handler));
    }

    /// Return the history of refreshed rectangles recorded by `refresh`.
    pub fn refreshed_rects(&self) -> Vec<WindowRect> {
        self.state.borrow().refreshed_rects.clone()
    }

    /// Clear recorded refreshed rectangles.
    pub fn clear_refreshed_rects(&self) {
        self.state.borrow_mut().refreshed_rects.clear();
    }

    /// Process a refresh event (`GenericWindow::processEvent(EvtRefresh &)`).
    pub fn process_event(&self, evt: &EvtRefresh) {
        self.refresh(evt.x_start(), evt.y_start(), evt.width(), evt.height());
    }

    /// Refresh an area of the window (`GenericWindow::refresh`).
    pub fn refresh(&self, left: i32, top: i32, width: i32, height: i32) {
        self.state
            .borrow_mut()
            .refresh(left, top, width, height);
    }

    /// Show the window (`GenericWindow::show`).
    pub fn show(&self) {
        let var = self.state.borrow().var_visible.clone();
        var.set(true);
    }

    /// Hide the window (`GenericWindow::hide`).
    pub fn hide(&self) {
        let var = self.state.borrow().var_visible.clone();
        var.set(false);
    }

    /// Called when the window is destroyed by the window manager (`GenericWindow::onDestroyed`).
    pub fn on_destroyed(&self) {
        self.hide();
    }

    /// Move the window (`GenericWindow::move`).
    pub fn move_to(&self, left: i32, top: i32) {
        let mut st = self.state.borrow_mut();
        st.left = left;
        st.top = top;

        if st.is_visible() {
            if let Some(ref os_win) = st.os_window {
                os_win.borrow_mut().move_resize(left, top, st.width, st.height);
            }
        }
    }

    /// Resize the window (`GenericWindow::resize`).
    ///
    /// Ignores zero width or height to avoid invalid OS window dimensions.
    pub fn resize(&self, width: i32, height: i32) {
        if width == 0 || height == 0 {
            return;
        }

        let mut st = self.state.borrow_mut();
        st.width = width;
        st.height = height;

        if st.is_visible() {
            if let Some(ref os_win) = st.os_window {
                os_win
                    .borrow_mut()
                    .move_resize(st.left, st.top, width, height);
            }
        }
    }

    /// Bring the window to the top of the stacking order (`GenericWindow::raise`).
    pub fn raise(&self) {
        if let Some(ref os_win) = self.state.borrow().os_window {
            os_win.borrow_mut().raise();
        }
    }

    /// Set window opacity (`0` = transparent, `255` = opaque) (`GenericWindow::setOpacity`).
    pub fn set_opacity(&self, value: u8) {
        if let Some(ref os_win) = self.state.borrow().os_window {
            os_win.borrow_mut().set_opacity(value);
        }
    }

    /// Toggle always-on-top state (`GenericWindow::toggleOnTop`).
    pub fn toggle_on_top(&self, on_top: bool) {
        if let Some(ref os_win) = self.state.borrow().os_window {
            os_win.borrow_mut().toggle_on_top(on_top);
        }
    }

    /// Update the native window handle configuration (`GenericWindow::updateWindowConfiguration`).
    pub fn update_window_configuration(&self, wnd: Option<&VlcWindowHandle>) {
        if let Some(ref os_win) = self.state.borrow().os_window {
            os_win.borrow_mut().set_os_handle(wnd);
        }
    }

    /// Reparent the window and optionally update position/size (`GenericWindow::setParent`).
    pub fn set_parent(
        &self,
        parent: Option<&GenericWindow>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        let parent_os_window = match parent {
            Some(p) if !Rc::ptr_eq(&self.state, &p.state) => p.os_window(),
            _ => None,
        };

        let mut st = self.state.borrow_mut();
        st.left = x;
        st.top = y;
        if w > 0 {
            st.width = w;
        }
        if h > 0 {
            st.height = h;
        }

        let (left, top, width, height) = (st.left, st.top, st.width, st.height);
        if let Some(ref os_win) = st.os_window {
            os_win
                .borrow_mut()
                .reparent(parent_os_window, left, top, width, height);
        }
    }

    /// Invalidate a rectangular client area (`GenericWindow::invalidateRect`).
    ///
    /// Falls back to calling `refresh` directly if the OS delegate does not support
    /// partial invalidation.
    pub fn invalidate_rect(&self, left: i32, top: i32, width: i32, height: i32) {
        let os_win_opt = self.state.borrow().os_window.clone();
        if let Some(os_win) = os_win_opt {
            let supported = os_win
                .borrow_mut()
                .invalidate_rect(left, top, width, height);
            if !supported {
                self.refresh(left, top, width, height);
            }
        }
    }

    /// Query monitor geometry for the screen containing this window (`GenericWindow::getMonitorInfo`).
    pub fn get_monitor_info(&self) -> MonitorInfo {
        let st = self.state.borrow();
        let factory = st.os_factory.borrow();
        match st.os_window {
            Some(ref os_win) => {
                let os_guard = os_win.borrow();
                factory.get_monitor_info(Some(&*os_guard))
            }
            None => factory.get_monitor_info(None),
        }
    }
}

impl Drop for GenericWindow {
    fn drop(&mut self) {
        let mut st = self.state.borrow_mut();
        let obs_id = st.observer_id;
        st.var_visible.del_observer(obs_id);
        st.os_window = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockOsWindow {
        id: u64,
        shown: bool,
        show_calls: usize,
        hide_calls: usize,
        move_resize_history: Vec<WindowRect>,
        raise_calls: usize,
        opacity: Option<u8>,
        on_top: Option<bool>,
        os_handle: Option<VlcWindowHandle>,
        reparent_history: Vec<(Option<u64>, WindowRect)>,
        invalidate_supported: bool,
        invalidated_rects: Vec<WindowRect>,
    }

    impl OsWindow for MockOsWindow {
        fn id(&self) -> u64 {
            self.id
        }

        fn show(&mut self) {
            self.shown = true;
            self.show_calls += 1;
        }

        fn hide(&mut self) {
            self.shown = false;
            self.hide_calls += 1;
        }

        fn move_resize(&mut self, left: i32, top: i32, width: i32, height: i32) {
            self.move_resize_history
                .push(WindowRect::new(left, top, width, height));
        }

        fn raise(&mut self) {
            self.raise_calls += 1;
        }

        fn set_opacity(&mut self, value: u8) {
            self.opacity = Some(value);
        }

        fn toggle_on_top(&mut self, on_top: bool) {
            self.on_top = Some(on_top);
        }

        fn set_os_handle(&mut self, wnd: Option<&VlcWindowHandle>) {
            self.os_handle = wnd.cloned();
        }

        fn reparent(
            &mut self,
            parent: Option<Rc<RefCell<dyn OsWindow>>>,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
        ) {
            let parent_id = parent.map(|p| p.borrow().id());
            self.reparent_history
                .push((parent_id, WindowRect::new(x, y, w, h)));
        }

        fn invalidate_rect(&mut self, x: i32, y: i32, w: i32, h: i32) -> bool {
            self.invalidated_rects.push(WindowRect::new(x, y, w, h));
            self.invalidate_supported
        }
    }

    struct MockOsFactory {
        invalidate_supported: bool,
        monitor: MonitorInfo,
        created: Vec<Rc<RefCell<MockOsWindow>>>,
    }

    impl MockOsFactory {
        fn new(invalidate_supported: bool, monitor: MonitorInfo) -> Self {
            Self {
                invalidate_supported,
                monitor,
                created: Vec::new(),
            }
        }
    }

    impl OsFactory for MockOsFactory {
        fn create_os_window(
            &mut self,
            _window_id: u64,
            _drag_drop: bool,
            _play_on_drop: bool,
            _parent: Option<Rc<RefCell<dyn OsWindow>>>,
            _window_type: WindowType,
        ) -> Option<Rc<RefCell<dyn OsWindow>>> {
            let win = Rc::new(RefCell::new(MockOsWindow {
                id: next_unique_id(),
                invalidate_supported: self.invalidate_supported,
                ..MockOsWindow::default()
            }));
            self.created.push(win.clone());
            Some(win)
        }

        fn get_monitor_info(&self, _os_window: Option<&dyn OsWindow>) -> MonitorInfo {
            self.monitor
        }
    }

    #[test]
    fn visibility_move_and_zero_resize_guard() {
        let factory = Rc::new(RefCell::new(MockOsFactory::new(
            true,
            MonitorInfo::new(0, 0, 1920, 1080),
        )));
        let mut var_mgr = VarManager::new();
        let win = GenericWindow::new(
            factory.clone(),
            Some(&mut var_mgr),
            10,
            20,
            true,
            false,
            None,
            WindowType::TopWindow,
        );

        assert_eq!(var_mgr.len(), 1);
        assert!(!win.is_visible());
        assert_eq!(win.type_name(), "Generic");

        // Hidden move & resize should update state without invoking OS move_resize.
        win.move_to(30, 40);
        win.resize(0, 200);
        assert_eq!(win.width(), 0);
        assert_eq!(win.height(), 0);
        win.resize(640, 480);
        assert_eq!(win.width(), 640);
        assert_eq!(win.height(), 480);
        assert!(factory.borrow().created[0]
            .borrow()
            .move_resize_history
            .is_empty());

        // Showing triggers inner_show() + move_resize; repeated show() is a no-op.
        win.show();
        win.show();
        assert!(win.is_visible());
        {
            let factory_ref = factory.borrow();
            let mock = factory_ref.created[0].borrow();
            assert!(mock.shown);
            assert_eq!(mock.show_calls, 1);
            assert_eq!(
                mock.move_resize_history,
                vec![WindowRect::new(30, 40, 640, 480)]
            );
        }

        // Visible move & resize immediately forward to OSWindow.
        win.move_to(50, 60);
        win.resize(800, 600);
        {
            let factory_ref = factory.borrow();
            let mock = factory_ref.created[0].borrow();
            assert_eq!(
                mock.move_resize_history,
                vec![
                    WindowRect::new(30, 40, 640, 480),
                    WindowRect::new(50, 60, 640, 480),
                    WindowRect::new(50, 60, 800, 600),
                ]
            );
        }

        // Hiding triggers inner_hide().
        win.hide();
        assert!(!win.is_visible());
        assert_eq!(factory.borrow().created[0].borrow().hide_calls, 1);
    }

    #[test]
    fn invalidate_rect_fallback_and_evt_refresh() {
        let factory = Rc::new(RefCell::new(MockOsFactory::new(
            false,
            MonitorInfo::new(100, 50, 2560, 1440),
        )));
        let win = GenericWindow::new(
            factory.clone(),
            None,
            0,
            0,
            false,
            false,
            None,
            WindowType::VoutWindow,
        );

        let callback_hits = Rc::new(RefCell::new(Vec::new()));
        let hits_clone = callback_hits.clone();
        win.set_refresh_handler(move |x, y, w, h| {
            hits_clone.borrow_mut().push(WindowRect::new(x, y, w, h));
        });

        // OSWindow returns false -> falls back to refresh().
        win.invalidate_rect(5, 10, 100, 50);
        let evt = EvtRefresh::new(15, 25, 200, 120);
        assert_eq!(evt.as_str(), "refresh");
        win.process_event(&evt);

        let expected = vec![
            WindowRect::new(5, 10, 100, 50),
            WindowRect::new(15, 25, 200, 120),
        ];
        assert_eq!(win.refreshed_rects(), expected);
        assert_eq!(*callback_hits.borrow(), expected);
        assert_eq!(
            win.get_monitor_info(),
            MonitorInfo::new(100, 50, 2560, 1440)
        );
    }

    #[test]
    fn reparent_os_controls_and_drop_unregisters_observer() {
        let factory = Rc::new(RefCell::new(MockOsFactory::new(
            true,
            MonitorInfo::default(),
        )));
        let parent = GenericWindow::new(
            factory.clone(),
            None,
            0,
            0,
            false,
            false,
            None,
            WindowType::TopWindow,
        );
        let parent_os_id = parent.os_window().unwrap().borrow().id();

        let child = GenericWindow::new(
            factory.clone(),
            None,
            10,
            10,
            true,
            true,
            Some(&parent),
            WindowType::FullscreenWindow,
        );
        child.resize(320, 240);

        // w <= 0 preserves existing width; h > 0 updates height.
        child.set_parent(Some(&parent), 12, 34, -1, 400);
        assert_eq!(child.left(), 12);
        assert_eq!(child.top(), 34);
        assert_eq!(child.width(), 320);
        assert_eq!(child.height(), 400);

        child.raise();
        child.set_opacity(180);
        child.toggle_on_top(true);
        let handle = VlcWindowHandle::new(42, "vout-embed");
        child.update_window_configuration(Some(&handle));

        {
            let factory_ref = factory.borrow();
            let child_mock = factory_ref.created[1].borrow();
            assert_eq!(
                child_mock.reparent_history,
                vec![(Some(parent_os_id), WindowRect::new(12, 34, 320, 400))]
            );
            assert_eq!(child_mock.raise_calls, 1);
            assert_eq!(child_mock.opacity, Some(180));
            assert_eq!(child_mock.on_top, Some(true));
            assert_eq!(child_mock.os_handle, Some(handle));
        }

        let vis_var = child.visible_var();
        assert_eq!(vis_var.observer_count(), 1);
        drop(child);
        assert_eq!(vis_var.observer_count(), 0);
    }
}
