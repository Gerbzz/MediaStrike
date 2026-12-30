//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_special.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_special.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Base interface mirroring `EvtGeneric` (`modules/gui/skins2/events/evt_generic.hpp`).
pub trait EvtGeneric {
    /// Return the string representation of the event (`EvtGeneric::getAsString`).
    fn get_as_string(&self) -> String;
}

/// Special non-genuine event action type (`EvtSpecial::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ActionType {
    /// Show action (`kShow`).
    Show,
    /// Hide action (`kHide`).
    Hide,
    /// Enable action (`kEnable`).
    Enable,
    /// Disable action (`kDisable`).
    Disable,
}

/// Upstream C++ type alias (`EvtSpecial::ActionType_t`).
#[allow(non_camel_case_types)]
pub type ActionType_t = ActionType;

impl ActionType {
    /// Upstream `EvtSpecial::kShow` alias.
    #[allow(non_upper_case_globals)]
    pub const kShow: Self = Self::Show;
    /// Upstream `EvtSpecial::kHide` alias.
    #[allow(non_upper_case_globals)]
    pub const kHide: Self = Self::Hide;
    /// Upstream `EvtSpecial::kEnable` alias.
    #[allow(non_upper_case_globals)]
    pub const kEnable: Self = Self::Enable;
    /// Upstream `EvtSpecial::kDisable` alias.
    #[allow(non_upper_case_globals)]
    pub const kDisable: Self = Self::Disable;

    /// Returns the action suffix used in `EvtSpecial::getAsString()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Hide => "hide",
            Self::Enable => "enable",
            Self::Disable => "disable",
        }
    }

    /// Parses a special event action suffix (`"show"`, `"hide"`, `"enable"`, `"disable"`).
    pub fn from_action_str(s: &str) -> VlcResult<Self> {
        match s {
            "show" => Ok(Self::Show),
            "hide" => Ok(Self::Hide),
            "enable" => Ok(Self::Enable),
            "disable" => Ok(Self::Disable),
            _ => Err(VlcError::InvalidArg(format!("unknown action type: {s}"))),
        }
    }
}

impl fmt::Display for ActionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Class for non-genuine skins2 events (`EvtSpecial`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtSpecial {
    /// Opaque interface handle (`intf_thread_t *pIntf` in upstream C++).
    intf_id: usize,
    /// Type of action (`m_action` in upstream C++).
    action: ActionType,
}

impl EvtSpecial {
    /// Constructs a special event bound to an interface handle and action (`EvtSpecial(pIntf, action)`).
    pub const fn new(intf_id: usize, action: ActionType) -> Self {
        Self { intf_id, action }
    }

    /// Constructs a special event with a default (`0`) interface handle.
    pub const fn with_action(action: ActionType) -> Self {
        Self {
            intf_id: 0,
            action,
        }
    }

    /// Returns the associated interface handle (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns the special action type (`m_action`).
    pub const fn action(&self) -> ActionType {
        self.action
    }

    /// Returns the event string (`"special:<action>"`), matching `EvtSpecial::getAsString()`.
    pub fn get_as_string(&self) -> String {
        format!("special:{}", self.action.as_str())
    }
}

impl EvtGeneric for EvtSpecial {
    fn get_as_string(&self) -> String {
        Self::get_as_string(self)
    }
}

impl fmt::Display for EvtSpecial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "special:{}", self.action.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_type_aliases_and_strings() {
        assert_eq!(ActionType::kShow, ActionType::Show);
        assert_eq!(ActionType::kHide, ActionType::Hide);
        assert_eq!(ActionType::kEnable, ActionType::Enable);
        assert_eq!(ActionType::kDisable, ActionType::Disable);

        assert_eq!(ActionType::Show.as_str(), "show");
        assert_eq!(ActionType::Hide.as_str(), "hide");
        assert_eq!(ActionType::Enable.as_str(), "enable");
        assert_eq!(ActionType::Disable.as_str(), "disable");
    }

    #[test]
    fn evt_special_get_as_string_matches_upstream() {
        let cases = [
            (ActionType::kShow, "special:show"),
            (ActionType::kHide, "special:hide"),
            (ActionType::kEnable, "special:enable"),
            (ActionType::kDisable, "special:disable"),
        ];

        for (action, expected) in cases {
            let evt = EvtSpecial::new(42, action);
            assert_eq!(evt.intf_id(), 42);
            assert_eq!(evt.action(), action);
            assert_eq!(evt.get_as_string(), expected);
            assert_eq!(EvtGeneric::get_as_string(&evt), expected);
            assert_eq!(evt.to_string(), expected);
        }
    }

    #[test]
    fn parse_action_str_and_invalid_arg() {
        assert_eq!(ActionType::from_action_str("show"), Ok(ActionType::Show));
        assert_eq!(ActionType::from_action_str("hide"), Ok(ActionType::Hide));
        assert_eq!(ActionType::from_action_str("enable"), Ok(ActionType::Enable));
        assert_eq!(ActionType::from_action_str("disable"), Ok(ActionType::Disable));

        let err = ActionType::from_action_str("bogus").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
