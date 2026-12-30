//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_minimize.cpp`
//! (with declarations from `modules/gui/skins2/commands/cmd_minimize.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Mohammed Adnène Trojette <adn@via.ecp.fr>,
//!   Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (project-wide VLC license context:
//!   LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::BTreeMap;

use crate::prelude::{VlcError, VlcResult};

/// Command type string returned by `CmdMinimize::getType()`.
pub const CMD_MINIMIZE_TYPE: &str = "minimize";
/// Command type string returned by `CmdRestore::getType()`.
pub const CMD_RESTORE_TYPE: &str = "restore";
/// Command type string returned by `CmdMaximize::getType()`.
pub const CMD_MAXIMIZE_TYPE: &str = "maximize";
/// Command type string returned by `CmdUnmaximize::getType()`.
pub const CMD_UNMAXIMIZE_TYPE: &str = "unmaximize";
/// Command type string returned by `CmdAddInTray::getType()`.
pub const CMD_ADD_IN_TRAY_TYPE: &str = "add in tray";
/// Command type string returned by `CmdRemoveFromTray::getType()`.
pub const CMD_REMOVE_FROM_TRAY_TYPE: &str = "remove from tray";
/// Command type string returned by `CmdAddInTaskBar::getType()`.
pub const CMD_ADD_IN_TASKBAR_TYPE: &str = "add in taskbar";
/// Command type string returned by `CmdRemoveFromTaskBar::getType()`.
pub const CMD_REMOVE_FROM_TASKBAR_TYPE: &str = "remove from taskbar";

/// Window and shell operations delegated to `OSFactory` in `cmd_minimize.cpp`.
pub trait OsFactoryOps {
    /// Minimize all skin windows (`OSFactory::minimize`).
    fn minimize(&mut self);

    /// Restore minimized skin windows (`OSFactory::restore`).
    fn restore(&mut self);

    /// Add an icon in the system tray (`OSFactory::addInTray`).
    fn add_in_tray(&mut self);

    /// Remove the icon from the system tray (`OSFactory::removeFromTray`).
    fn remove_from_tray(&mut self);

    /// Show the task in the task bar (`OSFactory::addInTaskBar`).
    fn add_in_taskbar(&mut self);

    /// Remove the task from the task bar (`OSFactory::removeFromTaskBar`).
    fn remove_from_taskbar(&mut self);
}

/// Window maximize/unmaximize operations delegated to `WindowManager` in `cmd_minimize.cpp`.
pub trait WindowManagerOps<W> {
    /// Maximize the given `TopWindow` (`WindowManager::maximize`).
    fn maximize(&mut self, window: &mut W);

    /// Unmaximize the given `TopWindow` (`WindowManager::unmaximize`).
    fn unmaximize(&mut self, window: &mut W);
}

/// Combined host context allowing polymorphic `SkinCommand` dispatch across
/// both `OSFactory` commands and `WindowManager` commands.
pub trait MinimizeHost {
    /// Access the `OSFactory` backend for the active skins2 interface.
    fn os_factory_mut(&mut self) -> VlcResult<&mut dyn OsFactoryOps>;

    /// Delegate `WindowManager::maximize` for the target window identifier.
    fn maximize_window(&mut self, window_id: u64) -> VlcResult<()>;

    /// Delegate `WindowManager::unmaximize` for the target window identifier.
    fn unmaximize_window(&mut self, window_id: u64) -> VlcResult<()>;
}

/// Base command trait mirroring skins2 `CmdGeneric`.
pub trait SkinCommand {
    /// Execute the command against a skins2 host environment.
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()>;

    /// Return the skins2 command type string (`CmdGeneric::getType`).
    fn get_type(&self) -> &'static str;

    /// Queue-reduction check mirroring `CmdGeneric::checkRemove`.
    fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
        true
    }
}

/// Pure-Rust representation of `OSFactory` minimize/tray/taskbar state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OsFactoryState {
    pub minimized: bool,
    pub in_tray: bool,
    pub in_taskbar: bool,
}

impl Default for OsFactoryState {
    fn default() -> Self {
        Self {
            minimized: false,
            in_tray: false,
            in_taskbar: true,
        }
    }
}

impl OsFactoryState {
    /// Create a default `OsFactoryState` (visible, not in tray, shown in taskbar).
    pub const fn new() -> Self {
        Self {
            minimized: false,
            in_tray: false,
            in_taskbar: true,
        }
    }
}

impl OsFactoryOps for OsFactoryState {
    fn minimize(&mut self) {
        self.minimized = true;
    }

    fn restore(&mut self) {
        self.minimized = false;
    }

    fn add_in_tray(&mut self) {
        self.in_tray = true;
    }

    fn remove_from_tray(&mut self) {
        self.in_tray = false;
    }

    fn add_in_taskbar(&mut self) {
        self.in_taskbar = true;
    }

    fn remove_from_taskbar(&mut self) {
        self.in_taskbar = false;
    }
}

/// Pure-Rust representation of a skins2 `TopWindow` maximization state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindowState {
    pub id: u64,
    pub title: String,
    pub maximized: bool,
}

impl TopWindowState {
    /// Create a new `TopWindowState` with the given identifier and title.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            maximized: false,
        }
    }
}

/// Pure-Rust `WindowManager` implementation tracking `TopWindowState` entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowManagerState {
    windows: BTreeMap<u64, TopWindowState>,
}

impl WindowManagerState {
    /// Create an empty `WindowManagerState`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a window with the window manager.
    pub fn register_window(&mut self, window: TopWindowState) {
        self.windows.insert(window.id, window);
    }

    /// Retrieve a shared reference to a registered window by id.
    pub fn window(&self, id: u64) -> Option<&TopWindowState> {
        self.windows.get(&id)
    }

    /// Retrieve a mutable reference to a registered window by id.
    pub fn window_mut(&mut self, id: u64) -> Option<&mut TopWindowState> {
        self.windows.get_mut(&id)
    }
}

impl WindowManagerOps<TopWindowState> for WindowManagerState {
    fn maximize(&mut self, window: &mut TopWindowState) {
        window.maximized = true;
        if let Some(tracked) = self.windows.get_mut(&window.id) {
            tracked.maximized = true;
        }
    }

    fn unmaximize(&mut self, window: &mut TopWindowState) {
        window.maximized = false;
        if let Some(tracked) = self.windows.get_mut(&window.id) {
            tracked.maximized = false;
        }
    }
}

/// Combined skins2 environment owning an `OsFactoryState` and `WindowManagerState`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkinsMinimizeEnv {
    pub os_factory: OsFactoryState,
    pub window_manager: WindowManagerState,
}

impl SkinsMinimizeEnv {
    /// Create a new environment with default OS factory and empty window manager.
    pub fn new() -> Self {
        Self::default()
    }
}

impl MinimizeHost for SkinsMinimizeEnv {
    fn os_factory_mut(&mut self) -> VlcResult<&mut dyn OsFactoryOps> {
        Ok(&mut self.os_factory)
    }

    fn maximize_window(&mut self, window_id: u64) -> VlcResult<()> {
        let mut window = self
            .window_manager
            .window(window_id)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("TopWindow {window_id} not registered")))?;
        self.window_manager.maximize(&mut window);
        Ok(())
    }

    fn unmaximize_window(&mut self, window_id: u64) -> VlcResult<()> {
        let mut window = self
            .window_manager
            .window(window_id)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("TopWindow {window_id} not registered")))?;
        self.window_manager.unmaximize(&mut window);
        Ok(())
    }
}

/// Command to minimize all windows (`CmdMinimize`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdMinimize {
    intf_id: usize,
}

impl CmdMinimize {
    /// Construct a `CmdMinimize` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdMinimize` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"minimize"` (`CmdMinimize::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_MINIMIZE_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->minimize()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.minimize();
    }
}

impl SkinCommand for CmdMinimize {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdMinimize::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdMinimize::get_type(self)
    }
}

/// Command to restore minimized windows (`CmdRestore`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdRestore {
    intf_id: usize,
}

impl CmdRestore {
    /// Construct a `CmdRestore` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdRestore` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"restore"` (`CmdRestore::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_RESTORE_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->restore()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.restore();
    }
}

impl SkinCommand for CmdRestore {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdRestore::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdRestore::get_type(self)
    }
}

/// Command to maximize a window (`CmdMaximize`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdMaximize {
    intf_id: usize,
    window_id: u64,
}

impl CmdMaximize {
    /// Construct a `CmdMaximize` targeting `window_id`.
    pub const fn new(window_id: u64) -> Self {
        Self {
            intf_id: 0,
            window_id,
        }
    }

    /// Construct a `CmdMaximize` bound to an `intf_thread_t` identifier and target `window_id`.
    pub const fn with_intf(intf_id: usize, window_id: u64) -> Self {
        Self { intf_id, window_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return the target `TopWindow` identifier.
    pub const fn window_id(&self) -> u64 {
        self.window_id
    }

    /// Return `"maximize"` (`CmdMaximize::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_MAXIMIZE_TYPE
    }

    /// Delegate to `WindowManager::maximize(TopWindow &)` (`CmdMaximize::execute()`).
    pub fn execute<W, M: WindowManagerOps<W> + ?Sized>(
        &self,
        window_manager: &mut M,
        window: &mut W,
    ) {
        window_manager.maximize(window);
    }
}

impl SkinCommand for CmdMaximize {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        host.maximize_window(self.window_id)
    }

    fn get_type(&self) -> &'static str {
        CmdMaximize::get_type(self)
    }
}

/// Command to unmaximize a window (`CmdUnmaximize`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdUnmaximize {
    intf_id: usize,
    window_id: u64,
}

impl CmdUnmaximize {
    /// Construct a `CmdUnmaximize` targeting `window_id`.
    pub const fn new(window_id: u64) -> Self {
        Self {
            intf_id: 0,
            window_id,
        }
    }

    /// Construct a `CmdUnmaximize` bound to an `intf_thread_t` identifier and target `window_id`.
    pub const fn with_intf(intf_id: usize, window_id: u64) -> Self {
        Self { intf_id, window_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return the target `TopWindow` identifier.
    pub const fn window_id(&self) -> u64 {
        self.window_id
    }

    /// Return `"unmaximize"` (`CmdUnmaximize::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_UNMAXIMIZE_TYPE
    }

    /// Delegate to `WindowManager::unmaximize(TopWindow &)` (`CmdUnmaximize::execute()`).
    pub fn execute<W, M: WindowManagerOps<W> + ?Sized>(
        &self,
        window_manager: &mut M,
        window: &mut W,
    ) {
        window_manager.unmaximize(window);
    }
}

impl SkinCommand for CmdUnmaximize {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        host.unmaximize_window(self.window_id)
    }

    fn get_type(&self) -> &'static str {
        CmdUnmaximize::get_type(self)
    }
}

/// Command to add an icon in the system tray (`CmdAddInTray`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdAddInTray {
    intf_id: usize,
}

impl CmdAddInTray {
    /// Construct a `CmdAddInTray` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdAddInTray` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"add in tray"` (`CmdAddInTray::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_ADD_IN_TRAY_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->addInTray()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.add_in_tray();
    }
}

impl SkinCommand for CmdAddInTray {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdAddInTray::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdAddInTray::get_type(self)
    }
}

/// Command to remove the icon from the system tray (`CmdRemoveFromTray`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdRemoveFromTray {
    intf_id: usize,
}

impl CmdRemoveFromTray {
    /// Construct a `CmdRemoveFromTray` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdRemoveFromTray` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"remove from tray"` (`CmdRemoveFromTray::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_REMOVE_FROM_TRAY_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->removeFromTray()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.remove_from_tray();
    }
}

impl SkinCommand for CmdRemoveFromTray {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdRemoveFromTray::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdRemoveFromTray::get_type(self)
    }
}

/// Command to show the task in the task bar (`CmdAddInTaskBar`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdAddInTaskBar {
    intf_id: usize,
}

impl CmdAddInTaskBar {
    /// Construct a `CmdAddInTaskBar` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdAddInTaskBar` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"add in taskbar"` (`CmdAddInTaskBar::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_ADD_IN_TASKBAR_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->addInTaskBar()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.add_in_taskbar();
    }
}

impl SkinCommand for CmdAddInTaskBar {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdAddInTaskBar::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdAddInTaskBar::get_type(self)
    }
}

/// Command to remove the task from the task bar (`CmdRemoveFromTaskBar`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CmdRemoveFromTaskBar {
    intf_id: usize,
}

impl CmdRemoveFromTaskBar {
    /// Construct a `CmdRemoveFromTaskBar` command without an explicit interface handle.
    pub const fn new() -> Self {
        Self { intf_id: 0 }
    }

    /// Construct a `CmdRemoveFromTaskBar` bound to an `intf_thread_t` identifier.
    pub const fn with_intf(intf_id: usize) -> Self {
        Self { intf_id }
    }

    /// Return the associated interface identifier.
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return `"remove from taskbar"` (`CmdRemoveFromTaskBar::getType()`).
    pub const fn get_type(&self) -> &'static str {
        CMD_REMOVE_FROM_TASKBAR_TYPE
    }

    /// Execute `OSFactory::instance(getIntf())->removeFromTaskBar()`.
    pub fn execute(&self, os_factory: &mut dyn OsFactoryOps) {
        os_factory.remove_from_taskbar();
    }
}

impl SkinCommand for CmdRemoveFromTaskBar {
    fn execute_on_host(&mut self, host: &mut dyn MinimizeHost) -> VlcResult<()> {
        let os_factory = host.os_factory_mut()?;
        CmdRemoveFromTaskBar::execute(self, os_factory);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CmdRemoveFromTaskBar::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_strings_match_upstream() {
        assert_eq!(CmdMinimize::new().get_type(), "minimize");
        assert_eq!(CmdRestore::new().get_type(), "restore");
        assert_eq!(CmdMaximize::new(1).get_type(), "maximize");
        assert_eq!(CmdUnmaximize::new(1).get_type(), "unmaximize");
        assert_eq!(CmdAddInTray::new().get_type(), "add in tray");
        assert_eq!(CmdRemoveFromTray::new().get_type(), "remove from tray");
        assert_eq!(CmdAddInTaskBar::new().get_type(), "add in taskbar");
        assert_eq!(
            CmdRemoveFromTaskBar::new().get_type(),
            "remove from taskbar"
        );
    }

    #[test]
    fn os_factory_commands_mutate_minimize_tray_and_taskbar_state() {
        let mut os = OsFactoryState::new();
        assert!(!os.minimized);
        assert!(!os.in_tray);
        assert!(os.in_taskbar);

        CmdMinimize::with_intf(7).execute(&mut os);
        assert!(os.minimized);
        CmdRestore::with_intf(7).execute(&mut os);
        assert!(!os.minimized);

        CmdAddInTray::new().execute(&mut os);
        assert!(os.in_tray);
        CmdRemoveFromTray::new().execute(&mut os);
        assert!(!os.in_tray);

        CmdRemoveFromTaskBar::new().execute(&mut os);
        assert!(!os.in_taskbar);
        CmdAddInTaskBar::new().execute(&mut os);
        assert!(os.in_taskbar);
    }

    #[test]
    fn maximize_and_unmaximize_delegate_to_window_manager() {
        let mut wm = WindowManagerState::new();
        let mut win = TopWindowState::new(10, "MainWindow");
        wm.register_window(win.clone());

        let max_cmd = CmdMaximize::with_intf(3, 10);
        assert_eq!(max_cmd.intf_id(), 3);
        assert_eq!(max_cmd.window_id(), 10);
        max_cmd.execute(&mut wm, &mut win);
        assert!(win.maximized);
        assert!(wm.window(10).unwrap().maximized);

        let unmax_cmd = CmdUnmaximize::with_intf(3, 10);
        unmax_cmd.execute(&mut wm, &mut win);
        assert!(!win.maximized);
        assert!(!wm.window(10).unwrap().maximized);
    }

    #[test]
    fn skin_command_polymorphic_dispatch_and_missing_window_error() {
        let mut env = SkinsMinimizeEnv::new();
        env.window_manager
            .register_window(TopWindowState::new(42, "Player"));

        let mut cmds: Vec<Box<dyn SkinCommand>> = vec![
            Box::new(CmdMinimize::new()),
            Box::new(CmdAddInTray::new()),
            Box::new(CmdRemoveFromTaskBar::new()),
            Box::new(CmdMaximize::new(42)),
            Box::new(CmdUnmaximize::new(42)),
            Box::new(CmdRestore::new()),
        ];

        for cmd in &mut cmds {
            assert!(cmd.check_remove(&CmdMinimize::new()));
            cmd.execute_on_host(&mut env).unwrap();
        }

        assert!(!env.os_factory.minimized);
        assert!(env.os_factory.in_tray);
        assert!(!env.os_factory.in_taskbar);
        assert!(!env.window_manager.window(42).unwrap().maximized);

        let err = CmdMaximize::new(999).execute_on_host(&mut env).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }
}
