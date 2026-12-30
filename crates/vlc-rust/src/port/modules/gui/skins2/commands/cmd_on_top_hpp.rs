//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_on_top.hpp`.
//!
//! Upstream source: `modules/gui/skins2/commands/cmd_on_top.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_ON_TOP_HPP`).
pub const CMD_ON_TOP_HPP: bool = true;

/// Command type identifier returned by `CmdOnTop::get_type()` (`"always on top"`).
pub const CMD_ON_TOP_TYPE: &str = "always on top";

/// Command type identifier returned by `CmdSetOnTop::get_type()` (`"set on top"`).
pub const CMD_SET_ON_TOP_TYPE: &str = "set on top";

/// Lightweight pure-Rust representation of `intf_thread_t` / `WindowManager`
/// "always on top" state targeted by skins2 on-top commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    /// Whether the skins2 window manager currently keeps windows always on top.
    pub on_top: bool,
}

impl IntfThread {
    /// Creates a new interface thread state with "always on top" initially disabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Toggles the "always on top" state, mirroring `WindowManager::toggleOnTop()`.
    pub fn toggle_on_top(&mut self) -> bool {
        self.on_top = !self.on_top;
        self.on_top
    }

    /// Explicitly sets the "always on top" state, mirroring `WindowManager::setOnTop(bool)`.
    pub fn set_on_top(&mut self, on_top: bool) {
        self.on_top = on_top;
    }

    /// Returns whether "always on top" is currently enabled.
    pub fn is_on_top(&self) -> bool {
        self.on_top
    }
}

/// Shared handle to an `IntfThread` (`intf_thread_t *`).
pub type IntfThreadHandle = Arc<Mutex<IntfThread>>;

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Performs the command action (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type identifier (`virtual std::string getType() const`).
    fn get_type(&self) -> String {
        String::new()
    }

    /// Checks whether this command should be removed during queue reduction
    /// (`virtual bool checkRemove(CmdGeneric *) const`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// "Always on top" toggle command (`DEFINE_COMMAND( OnTop, "always on top" )`).
#[derive(Debug, Clone)]
pub struct CmdOnTop {
    /// Interface thread target (`intf_thread_t *pIntf`).
    intf: Option<IntfThreadHandle>,
    /// Last error encountered by [`CmdGeneric::execute`], if any.
    last_error: Option<VlcError>,
}

impl CmdOnTop {
    /// Constructs a new `CmdOnTop` (`CmdOnTop(intf_thread_t *pIntf)`).
    pub fn new(intf: Option<IntfThreadHandle>) -> Self {
        Self {
            intf,
            last_error: None,
        }
    }

    /// Returns the bound interface thread handle, if any.
    pub fn intf(&self) -> Option<&IntfThreadHandle> {
        self.intf.as_ref()
    }

    /// Returns the error from the most recent [`CmdGeneric::execute`] call, if it failed.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Returns the static command type name (`"always on top"`).
    pub const fn command_type() -> &'static str {
        CMD_ON_TOP_TYPE
    }

    /// Executes the command and toggles the window manager's "always on top" flag,
    /// returning `Err(VlcError::NoObj)` when no interface handle is attached.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = intf
            .lock()
            .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
        guard.toggle_on_top();
        Ok(())
    }
}

impl CmdGeneric for CmdOnTop {
    fn execute(&mut self) {
        match self.try_execute() {
            Ok(()) => self.last_error = None,
            Err(err) => self.last_error = Some(err),
        }
    }

    fn get_type(&self) -> String {
        CMD_ON_TOP_TYPE.to_owned()
    }
}

/// Command to explicitly set the "always on top" flag (`class CmdSetOnTop`).
#[derive(Debug, Clone)]
pub struct CmdSetOnTop {
    /// Interface thread target (`intf_thread_t *pIntf`).
    intf: Option<IntfThreadHandle>,
    /// Target "always on top" state (`bool m_ontop`).
    m_ontop: bool,
    /// Last error encountered by [`CmdGeneric::execute`], if any.
    last_error: Option<VlcError>,
}

impl CmdSetOnTop {
    /// Constructs a new `CmdSetOnTop` (`CmdSetOnTop(intf_thread_t *pIntf, bool b_ontop)`).
    pub fn new(intf: Option<IntfThreadHandle>, b_ontop: bool) -> Self {
        Self {
            intf,
            m_ontop: b_ontop,
            last_error: None,
        }
    }

    /// Returns the bound interface thread handle, if any.
    pub fn intf(&self) -> Option<&IntfThreadHandle> {
        self.intf.as_ref()
    }

    /// Returns the target "always on top" flag (`m_ontop`).
    pub fn is_on_top(&self) -> bool {
        self.m_ontop
    }

    /// Updates the target "always on top" flag (`m_ontop`).
    pub fn set_on_top(&mut self, b_ontop: bool) {
        self.m_ontop = b_ontop;
    }

    /// Returns the error from the most recent [`CmdGeneric::execute`] call, if it failed.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Returns the static command type name (`"set on top"`).
    pub const fn command_type() -> &'static str {
        CMD_SET_ON_TOP_TYPE
    }

    /// Executes the command and sets the window manager's "always on top" flag to `m_ontop`,
    /// returning `Err(VlcError::NoObj)` when no interface handle is attached.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = intf
            .lock()
            .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
        guard.set_on_top(self.m_ontop);
        Ok(())
    }
}

impl CmdGeneric for CmdSetOnTop {
    fn execute(&mut self) {
        match self.try_execute() {
            Ok(()) => self.last_error = None,
            Err(err) => self.last_error = Some(err),
        }
    }

    fn get_type(&self) -> String {
        CMD_SET_ON_TOP_TYPE.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_constants_match_upstream() {
        assert!(CMD_ON_TOP_HPP);
        assert_eq!(CmdOnTop::command_type(), "always on top");
        assert_eq!(CmdSetOnTop::command_type(), "set on top");

        let on_top = CmdOnTop::new(None);
        let set_on_top = CmdSetOnTop::new(None, true);
        assert_eq!(on_top.get_type(), "always on top");
        assert_eq!(set_on_top.get_type(), "set on top");
        assert!(on_top.intf().is_none());
        assert!(set_on_top.is_on_top());
        assert!(on_top.check_remove(&set_on_top));
    }

    #[test]
    fn cmd_on_top_toggles_state() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));
        assert!(!intf.lock().unwrap().is_on_top());

        let mut cmd = CmdOnTop::new(Some(Arc::clone(&intf)));
        assert!(cmd.try_execute().is_ok());
        assert!(intf.lock().unwrap().is_on_top());

        CmdGeneric::execute(&mut cmd);
        assert!(!intf.lock().unwrap().is_on_top());
        assert!(cmd.last_error().is_none());
    }

    #[test]
    fn cmd_set_on_top_sets_explicit_state() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));

        let mut enable_cmd = CmdSetOnTop::new(Some(Arc::clone(&intf)), true);
        assert!(enable_cmd.try_execute().is_ok());
        assert!(intf.lock().unwrap().is_on_top());

        // Calling again with true keeps it true; switching target to false clears it.
        enable_cmd.set_on_top(false);
        assert!(!enable_cmd.is_on_top());
        CmdGeneric::execute(&mut enable_cmd);
        assert!(!intf.lock().unwrap().is_on_top());
        assert!(enable_cmd.last_error().is_none());
    }

    #[test]
    fn missing_intf_reports_no_obj() {
        let mut cmd_toggle = CmdOnTop::new(None);
        assert_eq!(cmd_toggle.try_execute(), Err(VlcError::NoObj));
        CmdGeneric::execute(&mut cmd_toggle);
        assert_eq!(cmd_toggle.last_error(), Some(&VlcError::NoObj));

        let mut cmd_set = CmdSetOnTop::new(None, false);
        assert_eq!(cmd_set.try_execute(), Err(VlcError::NoObj));
        CmdGeneric::execute(&mut cmd_set);
        assert_eq!(cmd_set.last_error(), Some(&VlcError::NoObj));
    }
}
