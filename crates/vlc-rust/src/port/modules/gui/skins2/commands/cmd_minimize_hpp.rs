//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_minimize.hpp`
//! (and its paired command semantics in `cmd_minimize.cpp` / `cmd_generic.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Mohammed Adnène Trojette <adn@via.ecp.fr>,
//!          Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later; VLC project dual/LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type identifier for [`CmdMinimize`].
pub const CMD_MINIMIZE_TYPE: &str = "minimize";
/// Command type identifier for [`CmdRestore`].
pub const CMD_RESTORE_TYPE: &str = "restore";
/// Command type identifier for [`CmdMaximize`].
pub const CMD_MAXIMIZE_TYPE: &str = "maximize";
/// Command type identifier for [`CmdUnmaximize`].
pub const CMD_UNMAXIMIZE_TYPE: &str = "unmaximize";
/// Command type identifier for [`CmdAddInTray`].
pub const CMD_ADD_IN_TRAY_TYPE: &str = "add in tray";
/// Command type identifier for [`CmdRemoveFromTray`].
pub const CMD_REMOVE_FROM_TRAY_TYPE: &str = "remove from tray";
/// Command type identifier for [`CmdAddInTaskBar`].
pub const CMD_ADD_IN_TASKBAR_TYPE: &str = "add in taskbar";
/// Command type identifier for [`CmdRemoveFromTaskBar`].
pub const CMD_REMOVE_FROM_TASKBAR_TYPE: &str = "remove from taskbar";

/// Enumeration of all command types declared in `cmd_minimize.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MinimizeCommandKind {
    Minimize,
    Restore,
    Maximize,
    Unmaximize,
    AddInTray,
    RemoveFromTray,
    AddInTaskBar,
    RemoveFromTaskBar,
}

impl MinimizeCommandKind {
    /// Returns the canonical skins2 command type string.
    pub const fn as_type_str(self) -> &'static str {
        match self {
            Self::Minimize => CMD_MINIMIZE_TYPE,
            Self::Restore => CMD_RESTORE_TYPE,
            Self::Maximize => CMD_MAXIMIZE_TYPE,
            Self::Unmaximize => CMD_UNMAXIMIZE_TYPE,
            Self::AddInTray => CMD_ADD_IN_TRAY_TYPE,
            Self::RemoveFromTray => CMD_REMOVE_FROM_TRAY_TYPE,
            Self::AddInTaskBar => CMD_ADD_IN_TASKBAR_TYPE,
            Self::RemoveFromTaskBar => CMD_REMOVE_FROM_TASKBAR_TYPE,
        }
    }

    /// Parses a skins2 command type string into a [`MinimizeCommandKind`].
    pub fn from_type_str(value: &str) -> VlcResult<Self> {
        match value {
            CMD_MINIMIZE_TYPE => Ok(Self::Minimize),
            CMD_RESTORE_TYPE => Ok(Self::Restore),
            CMD_MAXIMIZE_TYPE => Ok(Self::Maximize),
            CMD_UNMAXIMIZE_TYPE => Ok(Self::Unmaximize),
            CMD_ADD_IN_TRAY_TYPE => Ok(Self::AddInTray),
            CMD_REMOVE_FROM_TRAY_TYPE => Ok(Self::RemoveFromTray),
            CMD_ADD_IN_TASKBAR_TYPE => Ok(Self::AddInTaskBar),
            CMD_REMOVE_FROM_TASKBAR_TYPE => Ok(Self::RemoveFromTaskBar),
            other => Err(VlcError::InvalidArg(format!(
                "unknown skins2 minimize command type: {other}"
            ))),
        }
    }
}

/// Base trait for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric: Send {
    /// Executes the command.
    fn execute(&mut self) -> VlcResult<()>;

    /// Returns the command type string (`getType()`).
    fn get_type(&self) -> &'static str;

    /// During queue reductions, checks whether this command can be removed (`checkRemove()`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Reference-counted pointer to a generic command (`CmdGenericPtr`).
pub type CmdGenericPtr = Arc<Mutex<dyn CmdGeneric>>;

/// Operating-system windowing/tray/taskbar integration (`OSFactory` subset used by `cmd_minimize`).
pub trait OsFactory: Send + Sync {
    fn minimize(&mut self) -> VlcResult<()>;
    fn restore(&mut self) -> VlcResult<()>;
    fn add_in_tray(&mut self) -> VlcResult<()>;
    fn remove_from_tray(&mut self) -> VlcResult<()>;
    fn add_in_taskbar(&mut self) -> VlcResult<()>;
    fn remove_from_taskbar(&mut self) -> VlcResult<()>;
}

/// Pure-Rust stateful implementation of [`OsFactory`] for skins2 window/tray/taskbar state.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SkinsOsFactory {
    minimized: bool,
    in_tray: bool,
    in_taskbar: bool,
    minimize_count: u64,
    restore_count: u64,
}

impl SkinsOsFactory {
    /// Creates a new [`SkinsOsFactory`] with default shell state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the interface windows are currently minimized.
    pub const fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Returns whether the player icon is present in the system tray.
    pub const fn is_in_tray(&self) -> bool {
        self.in_tray
    }

    /// Returns whether the player entry is present in the taskbar.
    pub const fn is_in_taskbar(&self) -> bool {
        self.in_taskbar
    }

    /// Returns how many times `minimize` has been executed.
    pub const fn minimize_count(&self) -> u64 {
        self.minimize_count
    }

    /// Returns how many times `restore` has been executed.
    pub const fn restore_count(&self) -> u64 {
        self.restore_count
    }
}

impl OsFactory for SkinsOsFactory {
    fn minimize(&mut self) -> VlcResult<()> {
        self.minimized = true;
        self.minimize_count = self.minimize_count.saturating_add(1);
        Ok(())
    }

    fn restore(&mut self) -> VlcResult<()> {
        self.minimized = false;
        self.restore_count = self.restore_count.saturating_add(1);
        Ok(())
    }

    fn add_in_tray(&mut self) -> VlcResult<()> {
        self.in_tray = true;
        Ok(())
    }

    fn remove_from_tray(&mut self) -> VlcResult<()> {
        self.in_tray = false;
        Ok(())
    }

    fn add_in_taskbar(&mut self) -> VlcResult<()> {
        self.in_taskbar = true;
        Ok(())
    }

    fn remove_from_taskbar(&mut self) -> VlcResult<()> {
        self.in_taskbar = false;
        Ok(())
    }
}

/// Skins2 interface thread context (`intf_thread_t *pIntf`) carrying the active [`OsFactory`].
#[derive(Clone)]
pub struct IntfThread {
    id: u64,
    os_factory: Option<Arc<Mutex<dyn OsFactory>>>,
}

impl IntfThread {
    /// Creates an interface context without an attached [`OsFactory`].
    pub fn new(id: u64) -> Self {
        Self {
            id,
            os_factory: None,
        }
    }

    /// Creates an interface context with an attached [`OsFactory`].
    pub fn with_os_factory(id: u64, os_factory: Arc<Mutex<dyn OsFactory>>) -> Self {
        Self {
            id,
            os_factory: Some(os_factory),
        }
    }

    /// Returns the numeric interface identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the attached [`OsFactory`], if present.
    pub fn os_factory(&self) -> Option<&Arc<Mutex<dyn OsFactory>>> {
        self.os_factory.as_ref()
    }

    /// Replaces or clears the attached [`OsFactory`].
    pub fn set_os_factory(&mut self, os_factory: Option<Arc<Mutex<dyn OsFactory>>>) {
        self.os_factory = os_factory;
    }
}

/// Skins2 top-level window descriptor (`TopWindow` forward-declared in `cmd_minimize.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TopWindow {
    id: u64,
    name: String,
    maximized: bool,
    minimized: bool,
    visible: bool,
}

impl TopWindow {
    /// Creates a new visible, unmaximized [`TopWindow`].
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            maximized: false,
            minimized: false,
            visible: true,
        }
    }

    /// Returns the window identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the window name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether the window is currently maximized.
    pub const fn is_maximized(&self) -> bool {
        self.maximized
    }

    /// Returns whether the window is currently minimized.
    pub const fn is_minimized(&self) -> bool {
        self.minimized
    }

    /// Returns whether the window is visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Updates visibility state.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Updates minimized state.
    pub fn set_minimized(&mut self, minimized: bool) {
        self.minimized = minimized;
    }
}

/// Window manager operations required by [`CmdMaximize`] and [`CmdUnmaximize`].
pub trait WindowManager: Send + Sync {
    /// Maximizes `window`.
    fn maximize(&mut self, window: &mut TopWindow) -> VlcResult<()>;

    /// Restores `window` from the maximized state.
    fn unmaximize(&mut self, window: &mut TopWindow) -> VlcResult<()>;
}

/// Pure-Rust stateful implementation of [`WindowManager`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SkinsWindowManager {
    maximized_windows: BTreeSet<u64>,
}

impl SkinsWindowManager {
    /// Creates an empty [`SkinsWindowManager`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether `window_id` is currently tracked as maximized.
    pub fn is_window_maximized(&self, window_id: u64) -> bool {
        self.maximized_windows.contains(&window_id)
    }

    /// Returns the count of currently maximized windows.
    pub fn maximized_count(&self) -> usize {
        self.maximized_windows.len()
    }
}

impl WindowManager for SkinsWindowManager {
    fn maximize(&mut self, window: &mut TopWindow) -> VlcResult<()> {
        window.maximized = true;
        window.minimized = false;
        self.maximized_windows.insert(window.id);
        Ok(())
    }

    fn unmaximize(&mut self, window: &mut TopWindow) -> VlcResult<()> {
        window.maximized = false;
        self.maximized_windows.remove(&window.id);
        Ok(())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum OsAction {
    Minimize,
    Restore,
    AddInTray,
    RemoveFromTray,
    AddInTaskBar,
    RemoveFromTaskBar,
}

impl OsAction {
    const fn command_type(self) -> &'static str {
        match self {
            Self::Minimize => CMD_MINIMIZE_TYPE,
            Self::Restore => CMD_RESTORE_TYPE,
            Self::AddInTray => CMD_ADD_IN_TRAY_TYPE,
            Self::RemoveFromTray => CMD_REMOVE_FROM_TRAY_TYPE,
            Self::AddInTaskBar => CMD_ADD_IN_TASKBAR_TYPE,
            Self::RemoveFromTaskBar => CMD_REMOVE_FROM_TASKBAR_TYPE,
        }
    }

    fn apply(self, factory: &mut dyn OsFactory) -> VlcResult<()> {
        match self {
            Self::Minimize => factory.minimize(),
            Self::Restore => factory.restore(),
            Self::AddInTray => factory.add_in_tray(),
            Self::RemoveFromTray => factory.remove_from_tray(),
            Self::AddInTaskBar => factory.add_in_taskbar(),
            Self::RemoveFromTaskBar => factory.remove_from_taskbar(),
        }
    }
}

fn execute_os_action(intf: &IntfThread, action: OsAction) -> VlcResult<()> {
    let factory_arc = intf.os_factory().ok_or(VlcError::NoObj)?;
    let mut factory = factory_arc
        .lock()
        .map_err(|_| VlcError::Generic("OSFactory mutex poisoned".into()))?;
    action.apply(&mut *factory)
}

fn execute_window_maximize(
    window_manager: &Arc<Mutex<dyn WindowManager>>,
    window: &Arc<Mutex<TopWindow>>,
    maximize: bool,
) -> VlcResult<()> {
    let mut wm = window_manager
        .lock()
        .map_err(|_| VlcError::Generic("WindowManager mutex poisoned".into()))?;
    let mut win = window
        .lock()
        .map_err(|_| VlcError::Generic("TopWindow mutex poisoned".into()))?;
    if maximize {
        wm.maximize(&mut win)
    } else {
        wm.unmaximize(&mut win)
    }
}

macro_rules! define_os_command {
    ($doc:literal, $name:ident, $action:expr) => {
        #[doc = $doc]
        #[derive(Clone)]
        pub struct $name {
            intf: Arc<IntfThread>,
        }

        impl $name {
            /// Creates a new command bound to `intf`.
            pub fn new(intf: Arc<IntfThread>) -> Self {
                Self { intf }
            }

            /// Returns the associated interface thread context.
            pub fn intf(&self) -> &Arc<IntfThread> {
                &self.intf
            }
        }

        impl CmdGeneric for $name {
            fn execute(&mut self) -> VlcResult<()> {
                execute_os_action(&self.intf, $action)
            }

            fn get_type(&self) -> &'static str {
                $action.command_type()
            }
        }
    };
}

define_os_command!(
    "Command to minimize skins2 windows (`DEFINE_COMMAND(Minimize, \"minimize\")`).",
    CmdMinimize,
    OsAction::Minimize
);
define_os_command!(
    "Command to restore skins2 windows (`DEFINE_COMMAND(Restore, \"restore\")`).",
    CmdRestore,
    OsAction::Restore
);
define_os_command!(
    "Command to add the skins2 icon in the system tray (`DEFINE_COMMAND(AddInTray, \"add in tray\")`).",
    CmdAddInTray,
    OsAction::AddInTray
);
define_os_command!(
    "Command to remove the skins2 icon from the system tray (`DEFINE_COMMAND(RemoveFromTray, \"remove from tray\")`).",
    CmdRemoveFromTray,
    OsAction::RemoveFromTray
);
define_os_command!(
    "Command to add the skins2 entry in the taskbar (`DEFINE_COMMAND(AddInTaskBar, \"add in taskbar\")`).",
    CmdAddInTaskBar,
    OsAction::AddInTaskBar
);
define_os_command!(
    "Command to remove the skins2 entry from the taskbar (`DEFINE_COMMAND(RemoveFromTaskBar, \"remove from taskbar\")`).",
    CmdRemoveFromTaskBar,
    OsAction::RemoveFromTaskBar
);

/// Command to maximize a window (`CmdMaximize` in `cmd_minimize.hpp`).
#[derive(Clone)]
pub struct CmdMaximize {
    intf: Arc<IntfThread>,
    window_manager: Arc<Mutex<dyn WindowManager>>,
    window: Arc<Mutex<TopWindow>>,
}

impl CmdMaximize {
    /// Creates a command to maximize `window` via `window_manager`.
    pub fn new(
        intf: Arc<IntfThread>,
        window_manager: Arc<Mutex<dyn WindowManager>>,
        window: Arc<Mutex<TopWindow>>,
    ) -> Self {
        Self {
            intf,
            window_manager,
            window,
        }
    }

    /// Returns the associated interface thread context.
    pub fn intf(&self) -> &Arc<IntfThread> {
        &self.intf
    }

    /// Returns the associated window manager handle.
    pub fn window_manager(&self) -> &Arc<Mutex<dyn WindowManager>> {
        &self.window_manager
    }

    /// Returns the target window handle.
    pub fn window(&self) -> &Arc<Mutex<TopWindow>> {
        &self.window
    }
}

impl CmdGeneric for CmdMaximize {
    fn execute(&mut self) -> VlcResult<()> {
        execute_window_maximize(&self.window_manager, &self.window, true)
    }

    fn get_type(&self) -> &'static str {
        CMD_MAXIMIZE_TYPE
    }
}

/// Command to unmaximize a window (`CmdUnmaximize` in `cmd_minimize.hpp`).
#[derive(Clone)]
pub struct CmdUnmaximize {
    intf: Arc<IntfThread>,
    window_manager: Arc<Mutex<dyn WindowManager>>,
    window: Arc<Mutex<TopWindow>>,
}

impl CmdUnmaximize {
    /// Creates a command to unmaximize `window` via `window_manager`.
    pub fn new(
        intf: Arc<IntfThread>,
        window_manager: Arc<Mutex<dyn WindowManager>>,
        window: Arc<Mutex<TopWindow>>,
    ) -> Self {
        Self {
            intf,
            window_manager,
            window,
        }
    }

    /// Returns the associated interface thread context.
    pub fn intf(&self) -> &Arc<IntfThread> {
        &self.intf
    }

    /// Returns the associated window manager handle.
    pub fn window_manager(&self) -> &Arc<Mutex<dyn WindowManager>> {
        &self.window_manager
    }

    /// Returns the target window handle.
    pub fn window(&self) -> &Arc<Mutex<TopWindow>> {
        &self.window
    }
}

impl CmdGeneric for CmdUnmaximize {
    fn execute(&mut self) -> VlcResult<()> {
        execute_window_maximize(&self.window_manager, &self.window, false)
    }

    fn get_type(&self) -> &'static str {
        CMD_UNMAXIMIZE_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_match_upstream() {
        let os = Arc::new(Mutex::new(SkinsOsFactory::new()));
        let intf = Arc::new(IntfThread::with_os_factory(1, os));
        let wm: Arc<Mutex<dyn WindowManager>> = Arc::new(Mutex::new(SkinsWindowManager::new()));
        let win = Arc::new(Mutex::new(TopWindow::new(10, "main")));

        assert_eq!(CmdMinimize::new(Arc::clone(&intf)).get_type(), "minimize");
        assert_eq!(CmdRestore::new(Arc::clone(&intf)).get_type(), "restore");
        assert_eq!(
            CmdMaximize::new(Arc::clone(&intf), Arc::clone(&wm), Arc::clone(&win)).get_type(),
            "maximize"
        );
        assert_eq!(
            CmdUnmaximize::new(Arc::clone(&intf), Arc::clone(&wm), Arc::clone(&win)).get_type(),
            "unmaximize"
        );
        assert_eq!(CmdAddInTray::new(Arc::clone(&intf)).get_type(), "add in tray");
        assert_eq!(
            CmdRemoveFromTray::new(Arc::clone(&intf)).get_type(),
            "remove from tray"
        );
        assert_eq!(
            CmdAddInTaskBar::new(Arc::clone(&intf)).get_type(),
            "add in taskbar"
        );
        assert_eq!(
            CmdRemoveFromTaskBar::new(Arc::clone(&intf)).get_type(),
            "remove from taskbar"
        );

        assert_eq!(
            MinimizeCommandKind::from_type_str("add in taskbar"),
            Ok(MinimizeCommandKind::AddInTaskBar)
        );
        assert!(MinimizeCommandKind::from_type_str("unknown").is_err());
    }

    #[test]
    fn os_factory_commands_update_state() {
        let factory = Arc::new(Mutex::new(SkinsOsFactory::new()));
        let factory_dyn: Arc<Mutex<dyn OsFactory>> = factory.clone();
        let intf = Arc::new(IntfThread::with_os_factory(1, factory_dyn));

        let mut cmd_min = CmdMinimize::new(Arc::clone(&intf));
        let mut cmd_res = CmdRestore::new(Arc::clone(&intf));
        let mut cmd_tray_add = CmdAddInTray::new(Arc::clone(&intf));
        let mut cmd_tray_rm = CmdRemoveFromTray::new(Arc::clone(&intf));
        let mut cmd_tb_add = CmdAddInTaskBar::new(Arc::clone(&intf));
        let mut cmd_tb_rm = CmdRemoveFromTaskBar::new(Arc::clone(&intf));

        cmd_min.execute().unwrap();
        assert!(factory.lock().unwrap().is_minimized());
        assert_eq!(factory.lock().unwrap().minimize_count(), 1);

        cmd_res.execute().unwrap();
        assert!(!factory.lock().unwrap().is_minimized());
        assert_eq!(factory.lock().unwrap().restore_count(), 1);

        cmd_tray_add.execute().unwrap();
        assert!(factory.lock().unwrap().is_in_tray());
        cmd_tray_rm.execute().unwrap();
        assert!(!factory.lock().unwrap().is_in_tray());

        cmd_tb_add.execute().unwrap();
        assert!(factory.lock().unwrap().is_in_taskbar());
        cmd_tb_rm.execute().unwrap();
        assert!(!factory.lock().unwrap().is_in_taskbar());
    }

    #[test]
    fn window_maximize_and_unmaximize() {
        let os = Arc::new(Mutex::new(SkinsOsFactory::new()));
        let intf = Arc::new(IntfThread::with_os_factory(2, os));
        let wm = Arc::new(Mutex::new(SkinsWindowManager::new()));
        let wm_dyn: Arc<Mutex<dyn WindowManager>> = wm.clone();
        let win = Arc::new(Mutex::new(TopWindow::new(42, "equalizer")));
        win.lock().unwrap().set_minimized(true);

        let mut cmd_max = CmdMaximize::new(Arc::clone(&intf), Arc::clone(&wm_dyn), Arc::clone(&win));
        let mut cmd_unmax =
            CmdUnmaximize::new(Arc::clone(&intf), Arc::clone(&wm_dyn), Arc::clone(&win));

        cmd_max.execute().unwrap();
        {
            let w = win.lock().unwrap();
            assert!(w.is_maximized());
            assert!(!w.is_minimized());
        }
        assert!(wm.lock().unwrap().is_window_maximized(42));
        assert_eq!(wm.lock().unwrap().maximized_count(), 1);

        cmd_unmax.execute().unwrap();
        assert!(!win.lock().unwrap().is_maximized());
        assert!(!wm.lock().unwrap().is_window_maximized(42));
        assert_eq!(wm.lock().unwrap().maximized_count(), 0);
    }

    #[test]
    fn missing_os_factory_returns_no_obj() {
        let intf = Arc::new(IntfThread::new(99));
        let mut cmd = CmdMinimize::new(intf);
        assert_eq!(cmd.execute(), Err(VlcError::NoObj));
        assert!(cmd.check_remove(&cmd));
    }
}
