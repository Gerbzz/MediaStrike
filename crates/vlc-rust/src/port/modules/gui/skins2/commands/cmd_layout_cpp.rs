//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_layout.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_layout.cpp` (and `cmd_layout.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with upstream VLC skins2 provenance)
//!
//! Implements [`CmdLayout`], the skins2 `"change layout"` command that switches
//! the active [`GenericLayout`] of a [`TopWindow`] through the active [`Theme`]'s
//! [`WindowManager`] when a theme is loaded on the interface thread.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream command type string returned by `CmdLayout::getType()`.
pub const CMD_LAYOUT_TYPE: &str = "change layout";

/// Base trait mirroring `CmdGeneric` from `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric {
    /// Execute the command.
    fn execute(&mut self);

    /// Return the command type identifier (`""` by default).
    fn get_type(&self) -> &str {
        ""
    }

    /// Check during queue reduction whether this command should be removed.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Pure-Rust representation of `GenericLayout` from skins2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericLayout {
    id: String,
    width: i32,
    height: i32,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    anchors: Vec<String>,
}

impl GenericLayout {
    /// Create a new layout with the given identifier and initial dimensions.
    pub fn new(id: impl Into<String>, width: i32, height: i32) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        Self {
            id: id.into(),
            width: w,
            height: h,
            min_width: 0,
            max_width: i32::MAX,
            min_height: 0,
            max_height: i32::MAX,
            anchors: Vec::new(),
        }
    }

    /// Layout identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Current layout width in pixels.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Current layout height in pixels.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Minimum allowed width.
    pub fn min_width(&self) -> i32 {
        self.min_width
    }

    /// Maximum allowed width.
    pub fn max_width(&self) -> i32 {
        self.max_width
    }

    /// Minimum allowed height.
    pub fn min_height(&self) -> i32 {
        self.min_height
    }

    /// Maximum allowed height.
    pub fn max_height(&self) -> i32 {
        self.max_height
    }

    /// Anchor identifiers attached to this layout.
    pub fn anchors(&self) -> &[String] {
        &self.anchors
    }

    /// Configure size constraints, clamping current dimensions if needed.
    pub fn set_size_bounds(
        &mut self,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) {
        self.min_width = min_width.max(0);
        self.max_width = max_width.max(self.min_width);
        self.min_height = min_height.max(0);
        self.max_height = max_height.max(self.min_height);
        self.width = self.width.clamp(self.min_width, self.max_width);
        self.height = self.height.clamp(self.min_height, self.max_height);
    }

    /// Add an anchor identifier to this layout.
    pub fn add_anchor(&mut self, anchor_id: impl Into<String>) {
        self.anchors.push(anchor_id.into());
    }
}

/// Pure-Rust representation of `TopWindow` from skins2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    id: String,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    visible: bool,
    active_layout: Option<GenericLayout>,
    layout_switch_count: usize,
}

impl TopWindow {
    /// Create a new top-level skin window at `(left, top)`.
    pub fn new(id: impl Into<String>, left: i32, top: i32) -> Self {
        Self {
            id: id.into(),
            left,
            top,
            width: 0,
            height: 0,
            visible: false,
            active_layout: None,
            layout_switch_count: 0,
        }
    }

    /// Window identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Left screen coordinate.
    pub fn left(&self) -> i32 {
        self.left
    }

    /// Top screen coordinate.
    pub fn top(&self) -> i32 {
        self.top
    }

    /// Window width derived from its active layout.
    pub fn width(&self) -> i32 {
        self.width
    }

    /// Window height derived from its active layout.
    pub fn height(&self) -> i32 {
        self.height
    }

    /// Whether the window is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Show the window.
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Hide the window.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Move the window to `(left, top)`.
    pub fn move_to(&mut self, left: i32, top: i32) {
        self.left = left;
        self.top = top;
    }

    /// Set the active layout of this window (`TopWindow::setActiveLayout`).
    pub fn set_active_layout(&mut self, layout: GenericLayout) {
        self.width = layout.width();
        self.height = layout.height();
        self.active_layout = Some(layout);
        self.layout_switch_count += 1;
    }

    /// Currently active layout, if one has been assigned.
    pub fn active_layout(&self) -> Option<&GenericLayout> {
        self.active_layout.as_ref()
    }

    /// Identifier of the currently active layout, if any.
    pub fn active_layout_id(&self) -> Option<&str> {
        self.active_layout.as_ref().map(GenericLayout::id)
    }

    /// Number of times `set_active_layout` has been applied to this window.
    pub fn layout_switch_count(&self) -> usize {
        self.layout_switch_count
    }
}

/// Pure-Rust representation of `WindowManager` from `modules/gui/skins2/src/window_manager.cpp`.
#[derive(Debug, Default)]
pub struct WindowManager {
    registered_windows: HashMap<String, Arc<Mutex<TopWindow>>>,
    moving_windows: Vec<String>,
    dependencies_rebuilt: usize,
    last_activated_layout: Option<(String, String)>,
}

impl WindowManager {
    /// Create a new window manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a window with the manager.
    pub fn register_window(&mut self, window: Arc<Mutex<TopWindow>>) -> VlcResult<()> {
        let id = window
            .lock()
            .map_err(|_| VlcError::Generic("window mutex poisoned".to_string()))?
            .id()
            .to_string();
        self.registered_windows.insert(id, window);
        Ok(())
    }

    /// Unregister a window by identifier.
    pub fn unregister_window(&mut self, window_id: &str) -> bool {
        self.moving_windows.retain(|id| id != window_id);
        self.registered_windows.remove(window_id).is_some()
    }

    /// Record that a move/resize interaction started for `window_id`.
    pub fn start_move(&mut self, window_id: impl Into<String>) {
        let id = window_id.into();
        if !self.moving_windows.iter().any(|existing| existing == &id) {
            self.moving_windows.push(id);
        }
    }

    /// End the current move and rebuild window anchor dependencies (`WindowManager::stopMove`).
    pub fn stop_move(&mut self) {
        self.moving_windows.clear();
        self.dependencies_rebuilt += 1;
    }

    /// Whether any window is currently tracked as moving.
    pub fn is_moving(&self) -> bool {
        !self.moving_windows.is_empty()
    }

    /// Count of dependency rebuilds performed via `stop_move`.
    pub fn dependencies_rebuilt(&self) -> usize {
        self.dependencies_rebuilt
    }

    /// Change the active layout of `window` and rebuild dependencies (`WindowManager::setActiveLayout`).
    pub fn set_active_layout(
        &mut self,
        window: &Arc<Mutex<TopWindow>>,
        layout: &GenericLayout,
    ) -> VlcResult<()> {
        let window_id = {
            let mut win_guard = window
                .lock()
                .map_err(|_| VlcError::Generic("window mutex poisoned".to_string()))?;
            win_guard.set_active_layout(layout.clone());
            win_guard.id().to_string()
        };
        self.last_activated_layout = Some((window_id, layout.id().to_string()));
        // Rebuild the dependencies, matching `stopMove()` in `WindowManager::setActiveLayout`.
        self.stop_move();
        Ok(())
    }

    /// Most recently activated `(window_id, layout_id)` pair.
    pub fn last_activated_layout(&self) -> Option<(&str, &str)> {
        self.last_activated_layout
            .as_ref()
            .map(|(w, l)| (w.as_str(), l.as_str()))
    }
}

/// Pure-Rust representation of `Theme` from `modules/gui/skins2/src/theme.hpp`.
#[derive(Debug, Default)]
pub struct Theme {
    window_manager: WindowManager,
    windows: HashMap<String, Arc<Mutex<TopWindow>>>,
    layouts: HashMap<String, Arc<Mutex<GenericLayout>>>,
}

impl Theme {
    /// Create an empty theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Access the theme's [`WindowManager`] (`Theme::getWindowManager`).
    pub fn window_manager(&self) -> &WindowManager {
        &self.window_manager
    }

    /// Mutably access the theme's [`WindowManager`].
    pub fn window_manager_mut(&mut self) -> &mut WindowManager {
        &mut self.window_manager
    }

    /// Store and register a [`TopWindow`] in the theme.
    pub fn add_window(&mut self, window: TopWindow) -> VlcResult<Arc<Mutex<TopWindow>>> {
        let id = window.id().to_string();
        let handle = Arc::new(Mutex::new(window));
        self.window_manager.register_window(Arc::clone(&handle))?;
        self.windows.insert(id, Arc::clone(&handle));
        Ok(handle)
    }

    /// Store a [`GenericLayout`] in the theme.
    pub fn add_layout(&mut self, layout: GenericLayout) -> Arc<Mutex<GenericLayout>> {
        let id = layout.id().to_string();
        let handle = Arc::new(Mutex::new(layout));
        self.layouts.insert(id, Arc::clone(&handle));
        handle
    }

    /// Look up a window by identifier (`Theme::getWindowById`).
    pub fn get_window_by_id(&self, id: &str) -> Option<&Arc<Mutex<TopWindow>>> {
        self.windows.get(id)
    }

    /// Look up a layout by identifier (`Theme::getLayoutById`).
    pub fn get_layout_by_id(&self, id: &str) -> Option<&Arc<Mutex<GenericLayout>>> {
        self.layouts.get(id)
    }
}

/// Interface private state (`intf_sys_t`) holding the optional active [`Theme`].
#[derive(Debug, Default, Clone)]
pub struct IntfSys {
    pub p_theme: Option<Arc<Mutex<Theme>>>,
}

/// Interface thread context (`intf_thread_t`) owning [`IntfSys`].
#[derive(Debug, Clone)]
pub struct IntfThread {
    pub p_sys: IntfSys,
    pub last_exec_tick: VlcTick,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self::without_theme()
    }
}

impl IntfThread {
    /// Construct an interface thread context with an optional theme.
    pub fn new(p_theme: Option<Arc<Mutex<Theme>>>) -> Self {
        Self {
            p_sys: IntfSys { p_theme },
            last_exec_tick: VLC_TICK_INVALID,
        }
    }

    /// Construct an interface thread context bound to a loaded [`Theme`].
    pub fn with_theme(theme: Arc<Mutex<Theme>>) -> Self {
        Self::new(Some(theme))
    }

    /// Construct an interface thread context with `p_theme == None`.
    pub fn without_theme() -> Self {
        Self::new(None)
    }

    /// Borrow the active theme if present.
    pub fn theme(&self) -> Option<&Arc<Mutex<Theme>>> {
        self.p_sys.p_theme.as_ref()
    }

    /// Replace or clear the active theme.
    pub fn set_theme(&mut self, theme: Option<Arc<Mutex<Theme>>>) {
        self.p_sys.p_theme = theme;
    }
}

/// `"change layout"` skins2 command (`CmdLayout` in `cmd_layout.cpp`).
#[derive(Debug, Clone)]
pub struct CmdLayout {
    intf: Arc<Mutex<IntfThread>>,
    window: Arc<Mutex<TopWindow>>,
    layout: Arc<Mutex<GenericLayout>>,
    applied_count: usize,
}

impl CmdLayout {
    /// Construct a new [`CmdLayout`] (`CmdLayout::CmdLayout(pIntf, rWindow, rLayout)`).
    pub fn new(
        intf: Arc<Mutex<IntfThread>>,
        window: Arc<Mutex<TopWindow>>,
        layout: Arc<Mutex<GenericLayout>>,
    ) -> Self {
        Self {
            intf,
            window,
            layout,
            applied_count: 0,
        }
    }

    /// Execute the layout switch and report whether a theme was present (`Ok(true)`)
    /// or absent (`Ok(false)`).
    pub fn try_execute(&mut self) -> VlcResult<bool> {
        let maybe_theme = {
            let intf_guard = self
                .intf
                .lock()
                .map_err(|_| VlcError::Generic("intf mutex poisoned".to_string()))?;
            intf_guard.p_sys.p_theme.clone()
        };

        let Some(theme_arc) = maybe_theme else {
            return Ok(false);
        };

        let layout_snapshot = {
            let layout_guard = self
                .layout
                .lock()
                .map_err(|_| VlcError::Generic("layout mutex poisoned".to_string()))?;
            layout_guard.clone()
        };

        {
            let mut theme_guard = theme_arc
                .lock()
                .map_err(|_| VlcError::Generic("theme mutex poisoned".to_string()))?;
            theme_guard
                .window_manager_mut()
                .set_active_layout(&self.window, &layout_snapshot)?;
        }

        if let Ok(mut intf_guard) = self.intf.lock() {
            intf_guard.last_exec_tick = VLC_TICK_0;
        }
        self.applied_count += 1;
        Ok(true)
    }

    /// Number of times this command actually switched a layout with a theme present.
    pub fn applied_count(&self) -> usize {
        self.applied_count
    }

    /// Access the target window handle.
    pub fn window(&self) -> &Arc<Mutex<TopWindow>> {
        &self.window
    }

    /// Access the target layout handle.
    pub fn layout(&self) -> &Arc<Mutex<GenericLayout>> {
        &self.layout
    }

    /// Access the interface thread handle.
    pub fn intf(&self) -> &Arc<Mutex<IntfThread>> {
        &self.intf
    }
}

impl CmdGeneric for CmdLayout {
    /// Port of `CmdLayout::execute()`.
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    /// Port of `CmdLayout::getType()`.
    fn get_type(&self) -> &str {
        CMD_LAYOUT_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_layout_type_and_defaults_match_upstream() {
        let theme = Arc::new(Mutex::new(Theme::new()));
        let (window, layout) = {
            let mut t = theme.lock().expect("theme lock");
            let w = t.add_window(TopWindow::new("main", 10, 20)).expect("add window");
            let l = t.add_layout(GenericLayout::new("default", 640, 480));
            (w, l)
        };
        let intf = Arc::new(Mutex::new(IntfThread::with_theme(theme)));
        let cmd = CmdLayout::new(intf, window, layout);

        assert_eq!(cmd.get_type(), "change layout");
        assert_eq!(CMD_LAYOUT_TYPE, "change layout");
        assert_eq!(cmd.applied_count(), 0);
        assert!(cmd.check_remove(&cmd));
    }

    #[test]
    fn execute_switches_active_layout_and_rebuilds_dependencies() {
        let theme = Arc::new(Mutex::new(Theme::new()));
        let (window, default_layout, compact_layout) = {
            let mut t = theme.lock().expect("theme lock");
            let w = t.add_window(TopWindow::new("main_win", 0, 0)).expect("add window");
            let l1 = t.add_layout(GenericLayout::new("default", 800, 600));
            let l2 = t.add_layout(GenericLayout::new("compact", 320, 180));
            t.window_manager_mut()
                .set_active_layout(&w, &*l1.lock().expect("layout lock"))
                .expect("initial layout");
            t.window_manager_mut().start_move("main_win");
            (w, l1, l2)
        };

        assert!(theme.lock().expect("theme lock").window_manager().is_moving());
        assert_eq!(
            window.lock().expect("window lock").active_layout_id(),
            Some("default")
        );
        let _ = default_layout;

        let intf = Arc::new(Mutex::new(IntfThread::with_theme(Arc::clone(&theme))));
        let mut cmd = CmdLayout::new(Arc::clone(&intf), Arc::clone(&window), compact_layout);
        let applied = cmd.try_execute().expect("try_execute");

        assert!(applied);
        assert_eq!(cmd.applied_count(), 1);
        assert_eq!(intf.lock().expect("intf lock").last_exec_tick, VLC_TICK_0);

        let win = window.lock().expect("window lock");
        assert_eq!(win.active_layout_id(), Some("compact"));
        assert_eq!(win.width(), 320);
        assert_eq!(win.height(), 180);
        assert_eq!(win.layout_switch_count(), 2);
        drop(win);

        let t = theme.lock().expect("theme lock");
        let wm = t.window_manager();
        assert!(!wm.is_moving());
        assert_eq!(wm.dependencies_rebuilt(), 2);
        assert_eq!(wm.last_activated_layout(), Some(("main_win", "compact")));
    }

    #[test]
    fn execute_is_noop_when_theme_is_none() {
        let mut initial = GenericLayout::new("default", 640, 480);
        initial.set_size_bounds(100, 1920, 100, 1080);

        let mut win = TopWindow::new("main_win", 5, 10);
        win.set_active_layout(initial);
        let window = Arc::new(Mutex::new(win));
        let next_layout = Arc::new(Mutex::new(GenericLayout::new("mini", 200, 100)));
        let intf = Arc::new(Mutex::new(IntfThread::without_theme()));

        let mut cmd = CmdLayout::new(intf, Arc::clone(&window), next_layout);
        let applied = cmd.try_execute().expect("try_execute without theme");

        assert!(!applied);
        assert_eq!(cmd.applied_count(), 0);
        let win_guard = window.lock().expect("window lock");
        assert_eq!(win_guard.active_layout_id(), Some("default"));
        assert_eq!(win_guard.width(), 640);
        assert_eq!(win_guard.height(), 480);
        assert_eq!(win_guard.layout_switch_count(), 1);
    }

    #[test]
    fn execute_through_cmd_generic_trait_object() {
        let theme = Arc::new(Mutex::new(Theme::new()));
        let (window, layout) = {
            let mut t = theme.lock().expect("theme lock");
            let w = t.add_window(TopWindow::new("player", 0, 0)).expect("add window");
            let l = t.add_layout(GenericLayout::new("shade", 400, 64));
            (w, l)
        };
        let intf = Arc::new(Mutex::new(IntfThread::with_theme(theme)));
        let mut cmd: Box<dyn CmdGeneric> = Box::new(CmdLayout::new(intf, window.clone(), layout));

        assert_eq!(cmd.get_type(), "change layout");
        cmd.execute();

        let win = window.lock().expect("window lock");
        assert_eq!(win.active_layout_id(), Some("shade"));
        assert_eq!(win.width(), 400);
        assert_eq!(win.height(), 64);
    }
}
