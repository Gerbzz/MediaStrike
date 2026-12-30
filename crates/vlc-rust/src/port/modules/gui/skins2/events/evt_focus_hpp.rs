//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_focus.hpp`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! SPDX-License-Identifier: GPL-2.0-or-later OR LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Event string returned when a skins2 window gains focus.
pub const EVT_FOCUS_IN: &str = "focus:in";

/// Event string returned when a skins2 window loses focus.
pub const EVT_FOCUS_OUT: &str = "focus:out";

/// Rust trait equivalent of the upstream `EvtGeneric` base class (`evt_generic.hpp`).
pub trait EvtGeneric {
    /// Returns the canonical string representation of this skins2 event.
    fn get_as_string(&self) -> String;
}

/// Focus change event (`EvtFocus` in `modules/gui/skins2/events/evt_focus.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtFocus {
    /// `true` for a focus-in event, `false` for a focus-out event (`m_focus`).
    focus: bool,
    /// Optional opaque interface identifier corresponding to `intf_thread_t *pIntf`.
    intf_id: Option<usize>,
}

impl EvtFocus {
    /// Creates a new focus change event.
    ///
    /// Mirrors `EvtFocus( intf_thread_t *pIntf, bool focus )`.
    pub const fn new(focus: bool) -> Self {
        Self {
            focus,
            intf_id: None,
        }
    }

    /// Creates a new focus change event associated with an interface handle ID.
    pub const fn with_intf(intf_id: usize, focus: bool) -> Self {
        Self {
            focus,
            intf_id: Some(intf_id),
        }
    }

    /// Returns `true` if this is a focus-in event, or `false` for focus-out.
    pub const fn is_focus_in(&self) -> bool {
        self.focus
    }

    /// Returns `true` if this is a focus-out event.
    pub const fn is_focus_out(&self) -> bool {
        !self.focus
    }

    /// Returns the associated interface handle ID, if provided.
    pub const fn intf_id(&self) -> Option<usize> {
        self.intf_id
    }

    /// Returns the static canonical event string (`"focus:in"` or `"focus:out"`).
    pub const fn as_str(&self) -> &'static str {
        if self.focus {
            EVT_FOCUS_IN
        } else {
            EVT_FOCUS_OUT
        }
    }

    /// Returns the event string (`getAsString()` in upstream C++).
    pub fn get_as_string(&self) -> String {
        self.as_str().to_owned()
    }

    /// Parses a canonical skins2 focus event string (`"focus:in"` or `"focus:out"`).
    pub fn parse(s: &str) -> VlcResult<Self> {
        match s {
            EVT_FOCUS_IN => Ok(Self::new(true)),
            EVT_FOCUS_OUT => Ok(Self::new(false)),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid skins2 focus event string: {s:?}"
            ))),
        }
    }
}

impl EvtGeneric for EvtFocus {
    fn get_as_string(&self) -> String {
        EvtFocus::get_as_string(self)
    }
}

impl fmt::Display for EvtFocus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<bool> for EvtFocus {
    fn from(focus: bool) -> Self {
        Self::new(focus)
    }
}

impl TryFrom<&str> for EvtFocus {
    type Error = VlcError;

    fn try_from(value: &str) -> VlcResult<Self> {
        Self::parse(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_in_and_out_strings_match_upstream() {
        let evt_in = EvtFocus::new(true);
        assert!(evt_in.is_focus_in());
        assert!(!evt_in.is_focus_out());
        assert_eq!(evt_in.as_str(), "focus:in");
        assert_eq!(evt_in.get_as_string(), "focus:in");
        assert_eq!(EvtGeneric::get_as_string(&evt_in), "focus:in");
        assert_eq!(evt_in.to_string(), "focus:in");

        let evt_out = EvtFocus::new(false);
        assert!(!evt_out.is_focus_in());
        assert!(evt_out.is_focus_out());
        assert_eq!(evt_out.as_str(), "focus:out");
        assert_eq!(evt_out.get_as_string(), "focus:out");
        assert_eq!(EvtGeneric::get_as_string(&evt_out), "focus:out");
        assert_eq!(evt_out.to_string(), "focus:out");
    }

    #[test]
    fn with_intf_and_from_bool_preserve_fields() {
        let evt = EvtFocus::with_intf(42, true);
        assert_eq!(evt.intf_id(), Some(42));
        assert!(evt.is_focus_in());
        assert_eq!(evt.as_str(), EVT_FOCUS_IN);

        let from_bool: EvtFocus = false.into();
        assert_eq!(from_bool, EvtFocus::new(false));
        assert_eq!(from_bool.intf_id(), None);
    }

    #[test]
    fn parse_and_try_from_handle_valid_and_invalid_inputs() {
        assert_eq!(EvtFocus::parse("focus:in"), Ok(EvtFocus::new(true)));
        assert_eq!(EvtFocus::try_from("focus:out"), Ok(EvtFocus::new(false)));

        let err = EvtFocus::parse("focus:unknown").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
