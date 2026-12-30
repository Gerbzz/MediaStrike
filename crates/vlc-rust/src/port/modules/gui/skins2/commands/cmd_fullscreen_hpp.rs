//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_fullscreen.hpp`.
//!
//! Upstream source: `modules/gui/skins2/commands/cmd_fullscreen.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_FULLSCREEN_HPP`).
pub const CMD_FULLSCREEN_HPP: bool = true;

/// Command type identifier returned by `CmdFullscreen::get_type()`.
pub const CMD_FULLSCREEN_TYPE: &str = "fullscreen";

/// Lightweight pure-Rust representation of `intf_thread_t` / player video output
/// fullscreen state targeted by skins2 fullscreen commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    /// Whether the active video output is currently in fullscreen mode.
    pub fullscreen: bool,
}

impl IntfThread {
    /// Creates a new interface thread state with fullscreen initially disabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the video output fullscreen state, mirroring `vlc_player_vout_SetFullscreen`.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Returns whether the video output is currently in fullscreen mode.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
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

/// Command to switch the vout to fullscreen (`DEFINE_COMMAND( Fullscreen, "fullscreen" )`).
#[derive(Debug, Clone)]
pub struct CmdFullscreen {
    /// Interface thread target (`intf_thread_t *pIntf`).
    intf: Option<IntfThreadHandle>,
    /// Last error encountered by [`CmdGeneric::execute`], if any.
    last_error: Option<VlcError>,
}

impl CmdFullscreen {
    /// Constructs a new `CmdFullscreen` (`CmdFullscreen(intf_thread_t *pIntf)`).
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

    /// Returns the static command type name (`"fullscreen"`).
    pub const fn command_type() -> &'static str {
        CMD_FULLSCREEN_TYPE
    }

    /// Executes the command and switches the attached vout to fullscreen, returning
    /// `Err(VlcError::NoObj)` when no interface handle is attached.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = intf
            .lock()
            .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
        guard.set_fullscreen(true);
        Ok(())
    }
}

impl CmdGeneric for CmdFullscreen {
    fn execute(&mut self) {
        match self.try_execute() {
            Ok(()) => self.last_error = None,
            Err(err) => self.last_error = Some(err),
        }
    }

    fn get_type(&self) -> String {
        CMD_FULLSCREEN_TYPE.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_and_constants_match_upstream() {
        assert!(CMD_FULLSCREEN_HPP);
        assert_eq!(CmdFullscreen::command_type(), "fullscreen");
        let cmd = CmdFullscreen::new(None);
        assert_eq!(cmd.get_type(), "fullscreen");
        assert!(cmd.intf().is_none());
        assert!(cmd.last_error().is_none());
        assert!(cmd.check_remove(&cmd));
    }

    #[test]
    fn execute_switches_vout_to_fullscreen() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));
        assert!(!intf.lock().unwrap().is_fullscreen());

        let mut cmd = CmdFullscreen::new(Some(Arc::clone(&intf)));
        assert!(cmd.intf().is_some());
        assert!(cmd.try_execute().is_ok());
        assert!(intf.lock().unwrap().is_fullscreen());

        // Calling execute() via CmdGeneric keeps fullscreen enabled and clears last_error.
        intf.lock().unwrap().set_fullscreen(false);
        CmdGeneric::execute(&mut cmd);
        assert!(intf.lock().unwrap().is_fullscreen());
        assert!(cmd.last_error().is_none());
    }

    #[test]
    fn execute_without_intf_reports_no_obj() {
        let mut cmd = CmdFullscreen::new(None);
        assert_eq!(cmd.try_execute(), Err(VlcError::NoObj));

        CmdGeneric::execute(&mut cmd);
        assert_eq!(cmd.last_error(), Some(&VlcError::NoObj));
    }
}
