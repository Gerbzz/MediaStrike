//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_audio.hpp`.
//!
//! Upstream source: `modules/gui/skins2/commands/cmd_audio.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_AUDIO_HPP`).
pub const CMD_AUDIO_HPP: bool = true;

/// Command type string returned by `CmdSetEqualizer::getType()`.
pub const CMD_SET_EQUALIZER_TYPE: &str = "set equalizer";

/// Audio filter identifier toggled by `CmdSetEqualizer`.
pub const EQUALIZER_FILTER_NAME: &str = "equalizer";

/// Lightweight pure-Rust representation of `intf_thread_t` audio filter state
/// used by skins2 audio commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    /// Enabled state for named audio output filters (e.g. `"equalizer"`).
    pub aout_filters: BTreeMap<String, bool>,
}

impl IntfThread {
    /// Creates a new interface thread state with no active audio filters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables or disables a named audio filter, mirroring `vlc_player_aout_EnableFilter`.
    pub fn enable_aout_filter(&mut self, name: &str, enable: bool) {
        self.aout_filters.insert(name.to_owned(), enable);
    }

    /// Returns whether the named audio filter is currently enabled.
    pub fn is_aout_filter_enabled(&self, name: &str) -> bool {
        self.aout_filters.get(name).copied().unwrap_or(false)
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

/// Command to enable or disable the equalizer (`class CmdSetEqualizer`).
#[derive(Debug, Clone)]
pub struct CmdSetEqualizer {
    /// Interface thread target (`intf_thread_t *pIntf`).
    intf: Option<IntfThreadHandle>,
    /// Enable or disable the equalizer (`bool m_enable`).
    m_enable: bool,
}

impl CmdSetEqualizer {
    /// Constructs a new `CmdSetEqualizer` (`CmdSetEqualizer(intf_thread_t *pIntf, bool iEnable)`).
    pub fn new(intf: Option<IntfThreadHandle>, enable: bool) -> Self {
        Self {
            intf,
            m_enable: enable,
        }
    }

    /// Returns the target equalizer state (`m_enable`).
    pub fn is_enabled(&self) -> bool {
        self.m_enable
    }

    /// Updates the target equalizer state (`m_enable`).
    pub fn set_enabled(&mut self, enable: bool) {
        self.m_enable = enable;
    }

    /// Returns the bound interface thread handle, if any.
    pub fn intf(&self) -> Option<&IntfThreadHandle> {
        self.intf.as_ref()
    }

    /// Returns the static command type name (`"set equalizer"`).
    pub const fn command_type() -> &'static str {
        CMD_SET_EQUALIZER_TYPE
    }

    /// Executes the command and returns a `VlcResult<()>` indicating whether
    /// the equalizer filter state was applied to the attached interface.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = intf
            .lock()
            .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
        guard.enable_aout_filter(EQUALIZER_FILTER_NAME, self.m_enable);
        Ok(())
    }
}

impl CmdGeneric for CmdSetEqualizer {
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> String {
        CMD_SET_EQUALIZER_TYPE.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_and_constants_match_upstream() {
        assert!(CMD_AUDIO_HPP);
        assert_eq!(CmdSetEqualizer::command_type(), "set equalizer");
        let cmd = CmdSetEqualizer::new(None, true);
        assert_eq!(cmd.get_type(), "set equalizer");
        assert!(cmd.is_enabled());
        assert!(cmd.check_remove(&cmd));
    }

    #[test]
    fn execute_toggles_equalizer_on_intf_thread() {
        let intf = Arc::new(Mutex::new(IntfThread::new()));
        let mut enable_cmd = CmdSetEqualizer::new(Some(Arc::clone(&intf)), true);
        assert!(enable_cmd.try_execute().is_ok());
        assert!(intf.lock().unwrap().is_aout_filter_enabled(EQUALIZER_FILTER_NAME));

        let mut disable_cmd = CmdSetEqualizer::new(Some(Arc::clone(&intf)), false);
        CmdGeneric::execute(&mut disable_cmd);
        assert!(!intf.lock().unwrap().is_aout_filter_enabled(EQUALIZER_FILTER_NAME));
    }

    #[test]
    fn try_execute_without_intf_returns_no_obj() {
        let mut cmd = CmdSetEqualizer::new(None, false);
        cmd.set_enabled(true);
        assert!(cmd.is_enabled());
        assert_eq!(cmd.try_execute(), Err(VlcError::NoObj));
    }
}
