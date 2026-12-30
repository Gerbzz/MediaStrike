//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_special.cpp`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! SPDX-License-Identifier: GPL-2.0-or-later OR LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Canonical event name prefix for skins2 special events.
pub const EVT_SPECIAL_PREFIX: &str = "special";

/// Canonical event string for a special show action (`kShow`).
pub const EVT_SPECIAL_SHOW: &str = "special:show";

/// Canonical event string for a special hide action (`kHide`).
pub const EVT_SPECIAL_HIDE: &str = "special:hide";

/// Canonical event string for a special enable action (`kEnable`).
pub const EVT_SPECIAL_ENABLE: &str = "special:enable";

/// Canonical event string for a special disable action (`kDisable`).
pub const EVT_SPECIAL_DISABLE: &str = "special:disable";

/// Rust trait equivalent of the upstream `EvtGeneric` base class (`evt_generic.hpp`).
pub trait EvtGeneric {
    /// Returns the canonical string representation of this skins2 event (`getAsString`).
    fn get_as_string(&self) -> String;
}

/// Action kinds for non-genuine skins2 events (`EvtSpecial::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ActionType {
    /// Show action (`kShow`).
    #[default]
    Show,
    /// Hide action (`kHide`).
    Hide,
    /// Enable action (`kEnable`).
    Enable,
    /// Disable action (`kDisable`).
    Disable,
}

impl ActionType {
    /// Returns the action suffix appended after `"special:"` in `EvtSpecial::getAsString`.
    pub const fn as_suffix(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Hide => "hide",
            Self::Enable => "enable",
            Self::Disable => "disable",
        }
    }

    /// Returns the full canonical skins2 event string for this action.
    pub const fn as_event_str(self) -> &'static str {
        match self {
            Self::Show => EVT_SPECIAL_SHOW,
            Self::Hide => EVT_SPECIAL_HIDE,
            Self::Enable => EVT_SPECIAL_ENABLE,
            Self::Disable => EVT_SPECIAL_DISABLE,
        }
    }

    /// Converts an upstream integer discriminant (`0..=3`) into an `ActionType`.
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Show),
            1 => Some(Self::Hide),
            2 => Some(Self::Enable),
            3 => Some(Self::Disable),
            _ => None,
        }
    }

    /// Parses an action suffix (`"show"`, `"hide"`, `"enable"`, or `"disable"`).
    pub fn parse_suffix(s: &str) -> VlcResult<Self> {
        match s {
            "show" => Ok(Self::Show),
            "hide" => Ok(Self::Hide),
            "enable" => Ok(Self::Enable),
            "disable" => Ok(Self::Disable),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown skins2 special action type: {s:?}"
            ))),
        }
    }
}

impl fmt::Display for ActionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_suffix())
    }
}

/// Non-genuine skins2 event (`EvtSpecial` in `modules/gui/skins2/events/evt_special.cpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtSpecial {
    /// Type of special action (`m_action`).
    action: ActionType,
    /// Optional opaque interface identifier replacing `intf_thread_t *pIntf`.
    intf_id: Option<usize>,
}

impl EvtSpecial {
    /// Creates a new special event with the given action.
    ///
    /// Mirrors `EvtSpecial( intf_thread_t *pIntf, ActionType_t action )`.
    pub const fn new(action: ActionType) -> Self {
        Self {
            action,
            intf_id: None,
        }
    }

    /// Creates a new special event associated with an interface thread identifier.
    pub const fn with_intf(intf_id: usize, action: ActionType) -> Self {
        Self {
            action,
            intf_id: Some(intf_id),
        }
    }

    /// Returns the special event action (`m_action`).
    pub const fn action(&self) -> ActionType {
        self.action
    }

    /// Returns the associated interface identifier, if provided.
    pub const fn intf_id(&self) -> Option<usize> {
        self.intf_id
    }

    /// Returns the static canonical event string for this special event.
    pub const fn as_str(&self) -> &'static str {
        self.action.as_event_str()
    }

    /// Formats the event as `"special:<action>"`, mirroring `EvtSpecial::getAsString`.
    pub fn get_as_string(&self) -> String {
        let mut event = String::with_capacity(EVT_SPECIAL_PREFIX.len() + 1 + 7);
        event.push_str(EVT_SPECIAL_PREFIX);
        event.push(':');
        event.push_str(self.action.as_suffix());
        event
    }

    /// Parses a canonical skins2 special event string (`"special:show"`, etc.).
    pub fn parse(s: &str) -> VlcResult<Self> {
        let Some(suffix) = s
            .strip_prefix(EVT_SPECIAL_PREFIX)
            .and_then(|rest| rest.strip_prefix(':'))
        else {
            return Err(VlcError::InvalidArg(format!(
                "invalid skins2 special event string: {s:?}"
            )));
        };
        Ok(Self::new(ActionType::parse_suffix(suffix)?))
    }
}

impl EvtGeneric for EvtSpecial {
    fn get_as_string(&self) -> String {
        EvtSpecial::get_as_string(self)
    }
}

impl fmt::Display for EvtSpecial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<ActionType> for EvtSpecial {
    fn from(action: ActionType) -> Self {
        Self::new(action)
    }
}

impl TryFrom<&str> for EvtSpecial {
    type Error = VlcError;

    fn try_from(value: &str) -> VlcResult<Self> {
        Self::parse(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_action_types_format_like_upstream() {
        let cases = [
            (ActionType::Show, EVT_SPECIAL_SHOW, "special:show"),
            (ActionType::Hide, EVT_SPECIAL_HIDE, "special:hide"),
            (ActionType::Enable, EVT_SPECIAL_ENABLE, "special:enable"),
            (ActionType::Disable, EVT_SPECIAL_DISABLE, "special:disable"),
        ];

        for (action, expected_const, expected_str) in cases {
            let evt = EvtSpecial::new(action);
            assert_eq!(evt.action(), action);
            assert_eq!(evt.as_str(), expected_const);
            assert_eq!(evt.get_as_string(), expected_str);
            assert_eq!(EvtGeneric::get_as_string(&evt), expected_str);
            assert_eq!(evt.to_string(), expected_str);
        }
    }

    #[test]
    fn with_intf_and_conversions_preserve_fields() {
        let evt = EvtSpecial::with_intf(99, ActionType::Enable);
        assert_eq!(evt.intf_id(), Some(99));
        assert_eq!(evt.action(), ActionType::Enable);
        assert_eq!(evt.get_as_string(), "special:enable");

        let from_action: EvtSpecial = ActionType::Hide.into();
        assert_eq!(from_action, EvtSpecial::new(ActionType::Hide));
        assert_eq!(from_action.intf_id(), None);
    }

    #[test]
    fn parse_and_raw_action_handle_valid_and_invalid_inputs() {
        assert_eq!(
            EvtSpecial::parse("special:show"),
            Ok(EvtSpecial::new(ActionType::Show))
        );
        assert_eq!(
            EvtSpecial::try_from("special:disable"),
            Ok(EvtSpecial::new(ActionType::Disable))
        );
        assert_eq!(ActionType::from_raw(0), Some(ActionType::Show));
        assert_eq!(ActionType::from_raw(1), Some(ActionType::Hide));
        assert_eq!(ActionType::from_raw(2), Some(ActionType::Enable));
        assert_eq!(ActionType::from_raw(3), Some(ActionType::Disable));
        assert_eq!(ActionType::from_raw(4), None);

        assert!(matches!(
            EvtSpecial::parse("special"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            EvtSpecial::parse("special:unknown"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            EvtSpecial::parse("other:show"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
