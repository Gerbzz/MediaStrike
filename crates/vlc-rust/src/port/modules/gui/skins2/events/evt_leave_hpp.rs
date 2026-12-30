//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_leave.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_leave.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Default modifier mask (`EvtInput::kModNone`) passed by `EvtLeave(pIntf)`.
pub const K_MOD_NONE: i32 = 0;

/// Canonical string identifier returned by `EvtLeave::getAsString()`.
pub const EVT_LEAVE_STRING: &str = "leave";

/// Mouse leave event (`EvtLeave` in `modules/gui/skins2/events/evt_leave.hpp`).
///
/// Mirrors the C++ `EvtLeave : public EvtInput` class, which initializes the
/// base `EvtInput` modifier state to `kModNone` (`0`) and identifies itself as
/// `"leave"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EvtLeave {
    mod_flags: i32,
}

impl EvtLeave {
    /// Creates a new mouse leave event (`EvtLeave(intf_thread_t *pIntf)`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            mod_flags: K_MOD_NONE,
        }
    }

    /// Returns the modifier mask inherited from `EvtInput::getMod()`.
    #[must_use]
    pub const fn get_mod(&self) -> i32 {
        self.mod_flags
    }

    /// Returns the event string slice (`"leave"`).
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        EVT_LEAVE_STRING
    }

    /// Returns the event string (`EvtLeave::getAsString()`).
    #[must_use]
    pub fn get_as_string(&self) -> String {
        EVT_LEAVE_STRING.to_owned()
    }
}

impl Default for EvtLeave {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for EvtLeave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<EvtLeave> for String {
    fn from(evt: EvtLeave) -> Self {
        evt.get_as_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_as_string_returns_leave() {
        let evt = EvtLeave::new();
        assert_eq!(evt.get_as_string(), "leave");
        assert_eq!(evt.as_str(), "leave");
        assert_eq!(String::from(evt), "leave");
    }

    #[test]
    fn default_modifiers_are_none() {
        let evt = EvtLeave::default();
        assert_eq!(evt.get_mod(), K_MOD_NONE);
        assert_eq!(evt, EvtLeave::new());
    }

    #[test]
    fn display_formats_as_leave() {
        let evt = EvtLeave::new();
        assert_eq!(format!("{evt}"), EVT_LEAVE_STRING);
    }
}
