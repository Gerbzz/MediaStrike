//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_on_top.cpp`
//! (and its paired command interface in `cmd_on_top.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_on_top.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (project crate license: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the skins2 "always on top" toggle command (`CmdOnTop`) and
//! explicit "set on top" command (`CmdSetOnTop`), along with the abstract
//! window-manager interface (`OnTopWindowManager`) they drive.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Upstream command type string for [`CmdOnTop`] (`DEFINE_COMMAND( OnTop, "always on top" )`).
pub const CMD_ON_TOP_TYPE: &str = "always on top";

/// Upstream command type string for [`CmdSetOnTop`] (`CmdSetOnTop::getType()`).
pub const CMD_SET_ON_TOP_TYPE: &str = "set on top";

/// Upstream skins2 boolean variable name updated by `WindowManager::setOnTop`.
pub const VAR_IS_ON_TOP: &str = "vlc.isOnTop";

/// Minimal window-manager contract required by `cmd_on_top.cpp`
/// (`getIntf()->p_sys->p_theme->getWindowManager()`).
pub trait OnTopWindowManager {
    /// Toggle the "always on top" state of all registered skin windows
    /// (`WindowManager::toggleOnTop()`).
    fn toggle_on_top(&mut self);

    /// Explicitly set or clear the "always on top" state of all registered skin windows
    /// (`WindowManager::setOnTop(bool)`).
    fn set_on_top(&mut self, on_top: bool);

    /// Query the current "always on top" state (`vlc.isOnTop`).
    fn is_on_top(&self) -> bool;
}

/// Abstract skins2 command interface mirroring `CmdGeneric` in `cmd_generic.hpp`.
pub trait SkinsOnTopCommand {
    /// Execute the command against a skins2 window manager (`CmdGeneric::execute()`).
    fn execute(&mut self, window_manager: &mut dyn OnTopWindowManager) -> VlcResult<()>;

    /// Return the command type identifier (`CmdGeneric::getType()`).
    fn get_type(&self) -> &'static str;

    /// Queue-reduction hook (`CmdGeneric::checkRemove()`).
    fn check_remove(&self, _other: &dyn SkinsOnTopCommand) -> bool {
        true
    }
}

/// Concrete in-memory `OnTopWindowManager` tracking the `vlc.isOnTop` state and
/// per-window always-on-top flags, matching `WindowManager::setOnTop` and
/// `WindowManager::toggleOnTop`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowManagerOnTopState {
    on_top: bool,
    windows: BTreeMap<u64, bool>,
}

impl WindowManagerOnTopState {
    /// Create a new window-manager on-top state initialized to `false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a top-level window ID with the manager.
    pub fn register_window(&mut self, window_id: u64) {
        self.windows.insert(window_id, self.on_top);
    }

    /// Unregister a top-level window ID from the manager.
    pub fn unregister_window(&mut self, window_id: u64) -> Option<bool> {
        self.windows.remove(&window_id)
    }

    /// Inspect the on-top state of a specific registered window.
    pub fn window_on_top(&self, window_id: u64) -> Option<bool> {
        self.windows.get(&window_id).copied()
    }

    /// Return the current `vlc.isOnTop` value as a [`VlcValue`].
    pub fn var_value(&self) -> VlcValue {
        VlcValue::Bool(self.on_top)
    }
}

impl OnTopWindowManager for WindowManagerOnTopState {
    fn set_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
        for state in self.windows.values_mut() {
            *state = on_top;
        }
    }

    fn toggle_on_top(&mut self) {
        self.set_on_top(!self.on_top);
    }

    fn is_on_top(&self) -> bool {
        self.on_top
    }
}

/// Skins2 command that toggles the always-on-top state (`CmdOnTop`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CmdOnTop;

impl CmdOnTop {
    /// Command type string (`"always on top"`).
    pub const TYPE: &'static str = CMD_ON_TOP_TYPE;

    /// Construct a new [`CmdOnTop`].
    pub const fn new() -> Self {
        Self
    }

    /// Execute `WindowManager::toggleOnTop()` on the provided window manager.
    pub fn execute_on(&self, window_manager: &mut dyn OnTopWindowManager) {
        window_manager.toggle_on_top();
    }

    /// Execute when the window manager may be absent (e.g., uninitialized theme/intf).
    pub fn try_execute_on(
        &self,
        window_manager: Option<&mut dyn OnTopWindowManager>,
    ) -> VlcResult<()> {
        let Some(wm) = window_manager else {
            return Err(VlcError::NoObj);
        };
        wm.toggle_on_top();
        Ok(())
    }

    /// Return the command type string (`"always on top"`).
    pub const fn command_type(&self) -> &'static str {
        Self::TYPE
    }
}

impl SkinsOnTopCommand for CmdOnTop {
    fn execute(&mut self, window_manager: &mut dyn OnTopWindowManager) -> VlcResult<()> {
        self.execute_on(window_manager);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }
}

/// Skins2 command that explicitly sets or unsets the always-on-top state (`CmdSetOnTop`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CmdSetOnTop {
    m_ontop: bool,
}

impl CmdSetOnTop {
    /// Command type string (`"set on top"`).
    pub const TYPE: &'static str = CMD_SET_ON_TOP_TYPE;

    /// Construct a new [`CmdSetOnTop`] with target state `on_top`.
    pub const fn new(on_top: bool) -> Self {
        Self { m_ontop: on_top }
    }

    /// Return the configured target on-top state (`m_ontop`).
    pub const fn is_on_top(&self) -> bool {
        self.m_ontop
    }

    /// Execute `WindowManager::setOnTop(m_ontop)` on the provided window manager.
    pub fn execute_on(&self, window_manager: &mut dyn OnTopWindowManager) {
        window_manager.set_on_top(self.m_ontop);
    }

    /// Execute when the window manager may be absent (e.g., uninitialized theme/intf).
    pub fn try_execute_on(
        &self,
        window_manager: Option<&mut dyn OnTopWindowManager>,
    ) -> VlcResult<()> {
        let Some(wm) = window_manager else {
            return Err(VlcError::NoObj);
        };
        wm.set_on_top(self.m_ontop);
        Ok(())
    }

    /// Return the command type string (`"set on top"`).
    pub const fn command_type(&self) -> &'static str {
        Self::TYPE
    }
}

impl SkinsOnTopCommand for CmdSetOnTop {
    fn execute(&mut self, window_manager: &mut dyn OnTopWindowManager) -> VlcResult<()> {
        self.execute_on(window_manager);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        Self::TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_strings_match_upstream() {
        let toggle = CmdOnTop::new();
        let set_true = CmdSetOnTop::new(true);
        let set_false = CmdSetOnTop::new(false);

        assert_eq!(toggle.get_type(), "always on top");
        assert_eq!(toggle.command_type(), CMD_ON_TOP_TYPE);
        assert_eq!(set_true.get_type(), "set on top");
        assert_eq!(set_false.command_type(), CMD_SET_ON_TOP_TYPE);
        assert!(set_true.is_on_top());
        assert!(!set_false.is_on_top());
    }

    #[test]
    fn cmd_on_top_toggles_manager_and_registered_windows() {
        let mut wm = WindowManagerOnTopState::new();
        wm.register_window(1);
        wm.register_window(2);
        assert!(!wm.is_on_top());
        assert_eq!(wm.var_value(), VlcValue::Bool(false));

        let mut cmd = CmdOnTop::new();
        assert_eq!(cmd.execute(&mut wm), Ok(()));
        assert!(wm.is_on_top());
        assert_eq!(wm.window_on_top(1), Some(true));
        assert_eq!(wm.window_on_top(2), Some(true));

        assert_eq!(cmd.execute(&mut wm), Ok(()));
        assert!(!wm.is_on_top());
        assert_eq!(wm.window_on_top(1), Some(false));
        assert_eq!(wm.window_on_top(2), Some(false));
    }

    #[test]
    fn cmd_set_on_top_sets_explicit_state_idempotently() {
        let mut wm = WindowManagerOnTopState::new();
        wm.register_window(10);

        let mut enable = CmdSetOnTop::new(true);
        assert_eq!(enable.execute(&mut wm), Ok(()));
        assert!(wm.is_on_top());
        assert_eq!(wm.window_on_top(10), Some(true));

        // Executing again with true keeps it enabled rather than toggling.
        assert_eq!(enable.execute(&mut wm), Ok(()));
        assert!(wm.is_on_top());

        let mut disable = CmdSetOnTop::new(false);
        assert_eq!(disable.execute(&mut wm), Ok(()));
        assert!(!wm.is_on_top());
        assert_eq!(wm.window_on_top(10), Some(false));
    }

    #[test]
    fn missing_window_manager_returns_no_obj() {
        let toggle = CmdOnTop::new();
        let set_cmd = CmdSetOnTop::new(true);

        assert_eq!(toggle.try_execute_on(None), Err(VlcError::NoObj));
        assert_eq!(set_cmd.try_execute_on(None), Err(VlcError::NoObj));
    }
}
