//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_layout.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_layout.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_LAYOUT_HPP`).
pub const CMD_LAYOUT_HPP: bool = true;

/// Command type string returned by [`CmdLayout::get_type`] (`"change layout"`).
pub const CMD_LAYOUT_TYPE: &str = "change layout";

/// Base command interface mirroring upstream `CmdGeneric` (`cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Performs the real job of the command (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type string (empty by default in `CmdGeneric`).
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Pure-Rust representation of skins2 `TopWindow` referenced by [`CmdLayout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    /// Unique window identifier within the theme.
    pub id: String,
    /// Identifier of the currently active layout, if one has been activated.
    pub active_layout_id: Option<String>,
    /// Current window width in pixels.
    pub width: u32,
    /// Current window height in pixels.
    pub height: u32,
    /// Whether the window is currently visible.
    pub visible: bool,
}

impl TopWindow {
    /// Creates a new hidden [`TopWindow`] with no active layout.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            active_layout_id: None,
            width: 0,
            height: 0,
            visible: false,
        }
    }
}

/// Pure-Rust representation of skins2 `GenericLayout` referenced by [`CmdLayout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericLayout {
    /// Unique layout identifier within the theme.
    pub id: String,
    /// Default layout width in pixels.
    pub width: u32,
    /// Default layout height in pixels.
    pub height: u32,
    /// Minimum allowed layout width in pixels.
    pub min_width: u32,
    /// Maximum allowed layout width in pixels.
    pub max_width: u32,
    /// Minimum allowed layout height in pixels.
    pub min_height: u32,
    /// Maximum allowed layout height in pixels.
    pub max_height: u32,
}

impl GenericLayout {
    /// Creates a [`GenericLayout`] with fixed dimensions (`min == max == initial`).
    pub fn new(id: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id: id.into(),
            width,
            height,
            min_width: width,
            max_width: width,
            min_height: height,
            max_height: height,
        }
    }

    /// Creates a resizable [`GenericLayout`] with explicit min/max bounds.
    pub fn with_bounds(
        id: impl Into<String>,
        width: u32,
        height: u32,
        min_width: u32,
        max_width: u32,
        min_height: u32,
        max_height: u32,
    ) -> VlcResult<Self> {
        if min_width > max_width || min_height > max_height {
            return Err(VlcError::InvalidArg(
                "layout minimum dimensions cannot exceed maximum dimensions".to_owned(),
            ));
        }
        Ok(Self {
            id: id.into(),
            width: width.clamp(min_width, max_width),
            height: height.clamp(min_height, max_height),
            min_width,
            max_width,
            min_height,
            max_height,
        })
    }
}

/// Shared handle to a [`TopWindow`] (`TopWindow &`).
pub type SharedTopWindow = Arc<Mutex<TopWindow>>;

/// Shared handle to a [`GenericLayout`] (`GenericLayout &`).
pub type SharedGenericLayout = Arc<Mutex<GenericLayout>>;

/// Window-manager interface targeted when switching a window's active layout.
pub trait WindowManager {
    /// Activates `layout` on `window`, mirroring `WindowManager::setActiveLayout`.
    fn set_active_layout(
        &mut self,
        window: &SharedTopWindow,
        layout: &SharedGenericLayout,
    ) -> VlcResult<()>;
}

/// Default in-memory skins2 window manager tracking active window-to-layout bindings.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct WindowManagerState {
    active_layouts: BTreeMap<String, String>,
}

impl WindowManagerState {
    /// Creates an empty [`WindowManagerState`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active layout identifier recorded for `window_id`, if any.
    pub fn active_layout_for(&self, window_id: &str) -> Option<&str> {
        self.active_layouts.get(window_id).map(String::as_str)
    }
}

impl WindowManager for WindowManagerState {
    fn set_active_layout(
        &mut self,
        window: &SharedTopWindow,
        layout: &SharedGenericLayout,
    ) -> VlcResult<()> {
        let layout_guard = layout
            .lock()
            .map_err(|_| VlcError::Generic("layout lock poisoned".to_owned()))?;
        let layout_id = layout_guard.id.clone();
        let layout_width = layout_guard.width;
        let layout_height = layout_guard.height;
        drop(layout_guard);

        let mut window_guard = window
            .lock()
            .map_err(|_| VlcError::Generic("window lock poisoned".to_owned()))?;
        let window_id = window_guard.id.clone();
        window_guard.active_layout_id = Some(layout_id.clone());
        window_guard.width = layout_width;
        window_guard.height = layout_height;
        drop(window_guard);

        self.active_layouts.insert(window_id, layout_id);
        Ok(())
    }
}

/// Shared handle to a window manager (`p_theme->getWindowManager()`).
pub type SharedWindowManager = Arc<Mutex<dyn WindowManager + Send>>;

/// Lightweight skins2 interface state (`intf_thread_t *`) holding an optional
/// theme window manager (`getIntf()->p_sys->p_theme`).
#[derive(Clone, Default)]
pub struct SkinsIntf {
    window_manager: Option<SharedWindowManager>,
}

impl fmt::Debug for SkinsIntf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SkinsIntf")
            .field("has_theme", &self.window_manager.is_some())
            .finish()
    }
}

impl SkinsIntf {
    /// Creates a skins2 interface state without an active theme.
    pub fn without_theme() -> Self {
        Self {
            window_manager: None,
        }
    }

    /// Creates a skins2 interface state bound to a [`WindowManager`].
    pub fn with_window_manager(window_manager: SharedWindowManager) -> Self {
        Self {
            window_manager: Some(window_manager),
        }
    }

    /// Returns the active window manager handle, if a theme is loaded.
    pub fn window_manager(&self) -> Option<&SharedWindowManager> {
        self.window_manager.as_ref()
    }

    /// Replaces or clears the active theme window manager.
    pub fn set_window_manager(&mut self, window_manager: Option<SharedWindowManager>) {
        self.window_manager = window_manager;
    }
}

/// Shared handle to a [`SkinsIntf`] (`intf_thread_t *`).
pub type SharedSkinsIntf = Arc<Mutex<SkinsIntf>>;

/// "Change layout" command (`CmdLayout` from `cmd_layout.hpp`).
#[derive(Clone)]
pub struct CmdLayout {
    /// Skins2 interface handle (`pIntf` passed to `CmdGeneric`).
    intf: Option<SharedSkinsIntf>,
    /// Target top-level window (`TopWindow &m_rWindow`).
    window: SharedTopWindow,
    /// Layout to activate (`GenericLayout &m_rLayout`).
    layout: SharedGenericLayout,
    /// Error captured by the most recent [`CmdGeneric::execute`] call, if any.
    last_error: Option<VlcError>,
}

impl fmt::Debug for CmdLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdLayout")
            .field("has_intf", &self.intf.is_some())
            .field("window", &self.window)
            .field("layout", &self.layout)
            .field("last_error", &self.last_error)
            .finish()
    }
}

impl CmdLayout {
    /// Constructs a new [`CmdLayout`] bound to `intf`, `window`, and `layout`.
    ///
    /// Mirrors `CmdLayout(intf_thread_t *pIntf, TopWindow &rWindow, GenericLayout &rLayout)`.
    pub fn new(
        intf: Option<SharedSkinsIntf>,
        window: SharedTopWindow,
        layout: SharedGenericLayout,
    ) -> Self {
        Self {
            intf,
            window,
            layout,
            last_error: None,
        }
    }

    /// Returns the static command type identifier (`"change layout"`).
    pub const fn command_type() -> &'static str {
        CMD_LAYOUT_TYPE
    }

    /// Returns the command type string `"change layout"` (`getType()`).
    pub fn get_type(&self) -> &str {
        CMD_LAYOUT_TYPE
    }

    /// Returns the target window handle (`m_rWindow`).
    pub fn window(&self) -> &SharedTopWindow {
        &self.window
    }

    /// Returns the target layout handle (`m_rLayout`).
    pub fn layout(&self) -> &SharedGenericLayout {
        &self.layout
    }

    /// Returns the bound interface handle, if any.
    pub fn intf(&self) -> Option<&SharedSkinsIntf> {
        self.intf.as_ref()
    }

    /// Returns the error from the most recent [`CmdGeneric::execute`] call, if it failed.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Executes the layout change directly against `manager`.
    pub fn execute_on(&mut self, manager: &mut dyn WindowManager) -> VlcResult<()> {
        manager.set_active_layout(&self.window, &self.layout)
    }

    /// Executes the layout change via the bound `intf` theme window manager.
    ///
    /// If `intf` is present and has a loaded theme (`p_theme`), calls
    /// `set_active_layout` on its window manager. When `p_theme` is `None`,
    /// mirrors upstream `if (p_theme)` by returning `Ok(())` as a no-op.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let intf_guard = intf
            .lock()
            .map_err(|_| VlcError::Generic("intf lock poisoned".to_owned()))?;
        let Some(manager) = intf_guard.window_manager().cloned() else {
            return Ok(());
        };
        drop(intf_guard);

        let mut manager_guard = manager
            .lock()
            .map_err(|_| VlcError::Generic("window manager lock poisoned".to_owned()))?;
        manager_guard.set_active_layout(&self.window, &self.layout)
    }
}

impl CmdGeneric for CmdLayout {
    fn execute(&mut self) {
        match self.try_execute() {
            Ok(()) => self.last_error = None,
            Err(err) => self.last_error = Some(err),
        }
    }

    fn get_type(&self) -> &str {
        CMD_LAYOUT_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_and_header_guard_match_upstream() {
        assert!(CMD_LAYOUT_HPP);
        assert_eq!(CmdLayout::command_type(), "change layout");

        let window = Arc::new(Mutex::new(TopWindow::new("main")));
        let layout = Arc::new(Mutex::new(GenericLayout::new("compact", 320, 120)));
        let cmd = CmdLayout::new(None, window, layout);

        assert_eq!(cmd.get_type(), "change layout");
        assert_eq!(CmdGeneric::get_type(&cmd), CMD_LAYOUT_TYPE);
        assert!(cmd.check_remove(&cmd));
        assert!(cmd.intf().is_none());
    }

    #[test]
    fn execute_switches_active_layout_on_window_and_manager() {
        let manager = Arc::new(Mutex::new(WindowManagerState::new()));
        let intf = Arc::new(Mutex::new(SkinsIntf::with_window_manager(manager.clone())));
        let window = Arc::new(Mutex::new(TopWindow::new("main_window")));
        let compact = Arc::new(Mutex::new(GenericLayout::new("compact", 300, 100)));
        let expanded = Arc::new(Mutex::new(
            GenericLayout::with_bounds("expanded", 640, 480, 400, 1280, 300, 960).unwrap(),
        ));

        let mut cmd_compact = CmdLayout::new(Some(intf.clone()), window.clone(), compact);
        CmdGeneric::execute(&mut cmd_compact);
        assert!(cmd_compact.last_error().is_none());

        {
            let win_guard = window.lock().unwrap();
            assert_eq!(win_guard.active_layout_id.as_deref(), Some("compact"));
            assert_eq!(win_guard.width, 300);
            assert_eq!(win_guard.height, 100);
            assert_eq!(
                manager.lock().unwrap().active_layout_for("main_window"),
                Some("compact")
            );
        }

        let mut cmd_expanded = CmdLayout::new(Some(intf), window.clone(), expanded);
        assert_eq!(cmd_expanded.try_execute(), Ok(()));

        let win_guard = window.lock().unwrap();
        assert_eq!(win_guard.active_layout_id.as_deref(), Some("expanded"));
        assert_eq!(win_guard.width, 640);
        assert_eq!(win_guard.height, 480);
        assert_eq!(
            manager.lock().unwrap().active_layout_for("main_window"),
            Some("expanded")
        );
    }

    #[test]
    fn execute_handles_missing_theme_and_missing_intf() {
        let window = Arc::new(Mutex::new(TopWindow::new("player")));
        let layout = Arc::new(Mutex::new(GenericLayout::new("default", 500, 200)));

        // When intf exists but p_theme is null/None, execute is a clean no-op.
        let intf_no_theme = Arc::new(Mutex::new(SkinsIntf::without_theme()));
        let mut cmd_no_theme = CmdLayout::new(Some(intf_no_theme), window.clone(), layout.clone());
        CmdGeneric::execute(&mut cmd_no_theme);
        assert!(cmd_no_theme.last_error().is_none());
        assert_eq!(window.lock().unwrap().active_layout_id, None);

        // When intf itself is absent, try_execute returns VlcError::NoObj and execute_on still works.
        let mut detached = CmdLayout::new(None, window.clone(), layout);
        CmdGeneric::execute(&mut detached);
        assert_eq!(detached.last_error(), Some(&VlcError::NoObj));

        let mut local_manager = WindowManagerState::new();
        assert_eq!(detached.execute_on(&mut local_manager), Ok(()));
        assert_eq!(local_manager.active_layout_for("player"), Some("default"));
        assert_eq!(window.lock().unwrap().active_layout_id.as_deref(), Some("default"));
    }

    #[test]
    fn layout_bounds_validation_rejects_inverted_ranges() {
        let err = GenericLayout::with_bounds("bad", 100, 100, 500, 200, 100, 300);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));
    }
}
