//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_enter.hpp`.
//!
//! Upstream copyright and license:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//!          Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later), compatible with the crate's
//! LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use std::fmt;

use crate::prelude::*;

/// Canonical skins2 event string returned by `EvtEnter::get_as_string`.
pub const EVT_ENTER_NAME: &str = "enter";

/// Modifier mask value representing no active modifier keys (`EvtInput::kModNone`).
pub const EVT_MOD_NONE: i32 = 0;

/// Base trait mirroring `EvtGeneric` from `modules/gui/skins2/events/evt_generic.hpp`.
pub trait EvtGeneric {
    /// Return the string representation of the event (`EvtGeneric::getAsString`).
    fn get_as_string(&self) -> String;
}

/// Mouse enter event (`EvtEnter`, subclass of `EvtInput` / `EvtGeneric`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtEnter {
    /// Opaque interface thread identifier replacing `intf_thread_t *pIntf`.
    intf_id: usize,
    /// Modifier key bitmask inherited from `EvtInput` (defaults to `EVT_MOD_NONE`).
    modifiers: i32,
}

impl EvtEnter {
    /// Construct a new mouse enter event for the given interface handle.
    ///
    /// Mirrors `EvtEnter::EvtEnter( intf_thread_t *pIntf ): EvtInput( pIntf ) {}`.
    pub const fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            modifiers: EVT_MOD_NONE,
        }
    }

    /// Return the associated interface identifier (`pIntf`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return the modifier mask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.modifiers
    }

    /// Return the static event name `"enter"`.
    pub const fn as_str(&self) -> &'static str {
        EVT_ENTER_NAME
    }

    /// Return the type of the event as a `String` (`EvtEnter::getAsString`).
    pub fn get_as_string(&self) -> String {
        EVT_ENTER_NAME.to_owned()
    }
}

impl EvtGeneric for EvtEnter {
    fn get_as_string(&self) -> String {
        EvtEnter::get_as_string(self)
    }
}

impl fmt::Display for EvtEnter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(EVT_ENTER_NAME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evt_enter_returns_enter_string() {
        let evt = EvtEnter::new(42);
        assert_eq!(evt.get_as_string(), "enter");
        assert_eq!(evt.as_str(), EVT_ENTER_NAME);
        assert_eq!(evt.to_string(), "enter");
    }

    #[test]
    fn evt_enter_preserves_intf_and_default_modifier() {
        let evt = EvtEnter::new(7);
        assert_eq!(evt.intf_id(), 7);
        assert_eq!(evt.get_mod(), EVT_MOD_NONE);

        let default_evt = EvtEnter::default();
        assert_eq!(default_evt.intf_id(), 0);
        assert_eq!(default_evt.get_mod(), 0);
    }

    #[test]
    fn evt_enter_implements_evt_generic_trait() {
        let evt = EvtEnter::new(1);
        let generic: &dyn EvtGeneric = &evt;
        assert_eq!(generic.get_as_string(), "enter");
    }
}
