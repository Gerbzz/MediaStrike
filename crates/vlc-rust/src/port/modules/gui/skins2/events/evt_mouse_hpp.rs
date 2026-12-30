//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_mouse.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_mouse.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teuliere
//! - License: GPL-2.0-or-later (compatible with VLC skins2 upstream provenance;
//!   see also LGPL-2.1-or-later / GPL-2.0-or-later project headers).

use std::fmt;

use crate::prelude::*;

/// Modifier mask: no modifier keys pressed (`EvtInput::kModNone`).
pub const MOD_NONE: i32 = 0;
/// Modifier mask: Alt key (`EvtInput::kModAlt` / `KEY_MODIFIER_ALT`).
pub const MOD_ALT: i32 = 0x0100_0000;
/// Modifier mask: Shift key (`EvtInput::kModShift` / `KEY_MODIFIER_SHIFT`).
pub const MOD_SHIFT: i32 = 0x0200_0000;
/// Modifier mask: Ctrl key (`EvtInput::kModCtrl` / `KEY_MODIFIER_CTRL`).
pub const MOD_CTRL: i32 = 0x0400_0000;
/// Modifier mask: Meta key (`EvtInput::kModMeta` / `KEY_MODIFIER_META`).
pub const MOD_META: i32 = 0x0800_0000;
/// Modifier mask: Command key (`EvtInput::kModCmd` / `KEY_MODIFIER_COMMAND`).
pub const MOD_CMD: i32 = 0x1000_0000;

/// Mouse button involved in an [`EvtMouse`] event (`EvtMouse::ButtonType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ButtonType {
    /// Left mouse button (`kLeft`).
    Left,
    /// Middle mouse button (`kMiddle`).
    Middle,
    /// Right mouse button (`kRight`).
    Right,
}

/// Upstream C++ enum name alias for [`ButtonType`].
#[allow(non_camel_case_types)]
pub type ButtonType_t = ButtonType;

impl ButtonType {
    /// Returns the skins2 event string token for this button.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }
}

impl fmt::Display for ButtonType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Mouse action type for an [`EvtMouse`] event (`EvtMouse::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActionType {
    /// Button pressed (`kDown`).
    Down,
    /// Button released (`kUp`).
    Up,
    /// Button double-clicked (`kDblClick`).
    DblClick,
}

/// Upstream C++ enum name alias for [`ActionType`].
#[allow(non_camel_case_types)]
pub type ActionType_t = ActionType;

impl ActionType {
    /// Returns the skins2 event string token for this action.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::DblClick => "dblclick",
        }
    }
}

impl fmt::Display for ActionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Class for mouse button events (`EvtMouse`, inheriting `EvtInput`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtMouse {
    /// Coordinates of the mouse relative to the window (`m_xPos`, `m_yPos`).
    x_pos: i32,
    y_pos: i32,
    /// Mouse button involved in the event (`m_button`).
    button: ButtonType,
    /// Type of action (`m_action`).
    action: ActionType,
    /// Modifier bitmask (`EvtInput::m_mod`).
    mod_mask: i32,
}

impl EvtMouse {
    /// Creates a new mouse button event with explicit modifier flags.
    pub const fn new(
        x_pos: i32,
        y_pos: i32,
        button: ButtonType,
        action: ActionType,
        mod_mask: i32,
    ) -> Self {
        Self {
            x_pos,
            y_pos,
            button,
            action,
            mod_mask,
        }
    }

    /// Creates a new mouse button event with no active modifiers (`MOD_NONE`).
    pub const fn with_default_mod(
        x_pos: i32,
        y_pos: i32,
        button: ButtonType,
        action: ActionType,
    ) -> Self {
        Self::new(x_pos, y_pos, button, action, MOD_NONE)
    }

    /// Returns the horizontal event coordinate relative to the window (`getXPos`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the vertical event coordinate relative to the window (`getYPos`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the event coordinates as a [`VlcValue::Coords`].
    pub const fn as_coords(&self) -> VlcValue {
        VlcValue::Coords {
            x: self.x_pos,
            y: self.y_pos,
        }
    }

    /// Returns the mouse button (`getButton`).
    pub const fn get_button(&self) -> ButtonType {
        self.button
    }

    /// Returns the mouse action (`getAction`).
    pub const fn get_action(&self) -> ActionType {
        self.action
    }

    /// Returns the modifier bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Appends the modifier suffix to `evt_string` (`EvtInput::addModifier`).
    pub fn add_modifier(&self, evt_string: &mut String) {
        if self.mod_mask == MOD_NONE {
            evt_string.push_str(":none");
            return;
        }

        let modifiers = [
            (MOD_ALT, "alt"),
            (MOD_CTRL, "ctrl"),
            (MOD_SHIFT, "shift"),
            (MOD_META, "meta"),
            (MOD_CMD, "cmd"),
        ];

        let mut wrote_any = false;
        for (mask, name) in modifiers {
            if (self.mod_mask & mask) != 0 {
                evt_string.push(if wrote_any { ',' } else { ':' });
                evt_string.push_str(name);
                wrote_any = true;
            }
        }
    }

    /// Returns the canonical skins2 event string (`EvtMouse::getAsString`).
    pub fn get_as_string(&self) -> String {
        let mut event = String::from("mouse:");
        event.push_str(self.button.as_str());
        event.push(':');
        event.push_str(self.action.as_str());
        self.add_modifier(&mut event);
        event
    }
}

impl fmt::Display for EvtMouse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.get_as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_coordinates_button_action_and_default_mod() {
        let evt = EvtMouse::with_default_mod(120, -45, ButtonType::Left, ActionType::Down);
        assert_eq!(evt.get_x_pos(), 120);
        assert_eq!(evt.get_y_pos(), -45);
        assert_eq!(evt.get_button(), ButtonType::Left);
        assert_eq!(evt.get_action(), ActionType::Down);
        assert_eq!(evt.get_mod(), MOD_NONE);
        assert_eq!(evt.as_coords(), VlcValue::Coords { x: 120, y: -45 });
        assert_eq!(evt.get_as_string(), "mouse:left:down:none");
    }

    #[test]
    fn formats_all_buttons_and_actions_with_modifiers_in_upstream_order() {
        let mod_all = MOD_ALT | MOD_SHIFT | MOD_CTRL | MOD_META | MOD_CMD;
        let evt_mid = EvtMouse::new(0, 0, ButtonType::Middle, ActionType::Up, mod_all);
        assert_eq!(
            evt_mid.get_as_string(),
            "mouse:middle:up:alt,ctrl,shift,meta,cmd"
        );

        let evt_right = EvtMouse::new(
            320,
            240,
            ButtonType::Right,
            ActionType::DblClick,
            MOD_CTRL | MOD_SHIFT,
        );
        assert_eq!(evt_right.to_string(), "mouse:right:dblclick:ctrl,shift");
    }

    #[test]
    fn add_modifier_handles_unknown_nonzero_bits_without_trailing_comma() {
        let evt = EvtMouse::new(10, 20, ButtonType::Left, ActionType::Up, 1);
        assert_eq!(evt.get_as_string(), "mouse:left:up");
    }
}
