//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_mouse.cpp`
//! (with declarations from `evt_mouse.hpp` and modifier masks from `evt_input.hpp`/`vlc_actions.h`).
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/events/evt_mouse.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (upstream `evt_mouse.cpp`) / LGPL-2.1-or-later (`vlc_actions.h`)

use crate::prelude::*;
use std::fmt;

/// No modifier key pressed (`EvtInput::kModNone`).
pub const K_MOD_NONE: u32 = 0;
/// Alt modifier mask (`EvtInput::kModAlt` = `KEY_MODIFIER_ALT`).
pub const K_MOD_ALT: u32 = 0x0100_0000;
/// Shift modifier mask (`EvtInput::kModShift` = `KEY_MODIFIER_SHIFT`).
pub const K_MOD_SHIFT: u32 = 0x0200_0000;
/// Control modifier mask (`EvtInput::kModCtrl` = `KEY_MODIFIER_CTRL`).
pub const K_MOD_CTRL: u32 = 0x0400_0000;
/// Meta modifier mask (`EvtInput::kModMeta` = `KEY_MODIFIER_META`).
pub const K_MOD_META: u32 = 0x0800_0000;
/// Command modifier mask (`EvtInput::kModCmd` = `KEY_MODIFIER_COMMAND`).
pub const K_MOD_CMD: u32 = 0x1000_0000;

/// Mouse button involved in the event (`EvtMouse::ButtonType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ButtonType {
    /// Left mouse button (`EvtMouse::kLeft`).
    Left = 0,
    /// Middle mouse button (`EvtMouse::kMiddle`).
    Middle = 1,
    /// Right mouse button (`EvtMouse::kRight`).
    Right = 2,
}

impl ButtonType {
    /// Returns the skins2 event token for this mouse button.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }

    /// Converts a raw C enum discriminant into [`ButtonType`].
    pub fn try_from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Left),
            1 => Ok(Self::Middle),
            2 => Ok(Self::Right),
            _ => Err(VlcError::InvalidArg(format!("unknown button type: {raw}"))),
        }
    }
}

/// Mouse action type (`EvtMouse::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum ActionType {
    /// Button pressed (`EvtMouse::kDown`).
    Down = 0,
    /// Button released (`EvtMouse::kUp`).
    Up = 1,
    /// Button double-clicked (`EvtMouse::kDblClick`).
    DblClick = 2,
}

impl ActionType {
    /// Returns the skins2 event token for this mouse action.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::DblClick => "dblclick",
        }
    }

    /// Converts a raw C enum discriminant into [`ActionType`].
    pub fn try_from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Down),
            1 => Ok(Self::Up),
            2 => Ok(Self::DblClick),
            _ => Err(VlcError::InvalidArg(format!("unknown action type: {raw}"))),
        }
    }
}

/// Mouse button event (`EvtMouse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtMouse {
    x_pos: i32,
    y_pos: i32,
    button: ButtonType,
    action: ActionType,
    mod_mask: u32,
}

impl EvtMouse {
    /// Constructs a mouse event with window-relative coordinates, button, action, and modifier mask.
    pub const fn new(
        x_pos: i32,
        y_pos: i32,
        button: ButtonType,
        action: ActionType,
        mod_mask: u32,
    ) -> Self {
        Self {
            x_pos,
            y_pos,
            button,
            action,
            mod_mask,
        }
    }

    /// Constructs a mouse event with no modifier keys (`K_MOD_NONE`).
    pub const fn with_no_mod(
        x_pos: i32,
        y_pos: i32,
        button: ButtonType,
        action: ActionType,
    ) -> Self {
        Self::new(x_pos, y_pos, button, action, K_MOD_NONE)
    }

    /// Constructs a mouse event from raw C enum discriminants, mirroring the upstream
    /// unknown-button / unknown-action checks.
    pub fn try_from_raw(
        x_pos: i32,
        y_pos: i32,
        button_raw: i32,
        action_raw: i32,
        mod_mask: u32,
    ) -> VlcResult<Self> {
        let button = ButtonType::try_from_raw(button_raw)?;
        let action = ActionType::try_from_raw(action_raw)?;
        Ok(Self::new(x_pos, y_pos, button, action, mod_mask))
    }

    /// Returns the X coordinate relative to the window (`EvtMouse::getXPos`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the Y coordinate relative to the window (`EvtMouse::getYPos`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the mouse button involved in the event (`EvtMouse::getButton`).
    pub const fn get_button(&self) -> ButtonType {
        self.button
    }

    /// Returns the mouse action type (`EvtMouse::getAction`).
    pub const fn get_action(&self) -> ActionType {
        self.action
    }

    /// Returns the modifier bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> u32 {
        self.mod_mask
    }

    /// Appends the skins2 modifier suffix to `evt_string` (`EvtInput::addModifier`).
    pub fn add_modifier(mod_mask: u32, evt_string: &mut String) {
        if mod_mask == K_MOD_NONE {
            evt_string.push_str(":none");
            return;
        }

        const FLAGS: [(u32, &str); 5] = [
            (K_MOD_ALT, "alt"),
            (K_MOD_CTRL, "ctrl"),
            (K_MOD_SHIFT, "shift"),
            (K_MOD_META, "meta"),
            (K_MOD_CMD, "cmd"),
        ];

        let mut first = true;
        for (flag, name) in FLAGS {
            if (mod_mask & flag) != 0 {
                evt_string.push(if first { ':' } else { ',' });
                evt_string.push_str(name);
                first = false;
            }
        }
    }

    /// Formats the mouse event as a skins2 event string (`EvtMouse::getAsString`).
    ///
    /// Format: `"mouse:<button>:<action>:<modifiers>"`.
    pub fn get_as_string(&self) -> String {
        let mut event = String::with_capacity(32);
        event.push_str("mouse:");
        event.push_str(self.button.as_str());
        event.push(':');
        event.push_str(self.action.as_str());
        Self::add_modifier(self.mod_mask, &mut event);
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
    fn formats_all_buttons_and_actions_without_modifiers() {
        let cases = [
            (ButtonType::Left, ActionType::Down, "mouse:left:down:none"),
            (ButtonType::Middle, ActionType::Up, "mouse:middle:up:none"),
            (
                ButtonType::Right,
                ActionType::DblClick,
                "mouse:right:dblclick:none",
            ),
        ];

        for (button, action, expected) in cases {
            let evt = EvtMouse::with_no_mod(120, 45, button, action);
            assert_eq!(evt.get_x_pos(), 120);
            assert_eq!(evt.get_y_pos(), 45);
            assert_eq!(evt.get_button(), button);
            assert_eq!(evt.get_action(), action);
            assert_eq!(evt.get_mod(), K_MOD_NONE);
            assert_eq!(evt.get_as_string(), expected);
            assert_eq!(evt.to_string(), expected);
        }
    }

    #[test]
    fn formats_single_and_combined_modifiers_in_upstream_order() {
        let single = EvtMouse::new(0, 0, ButtonType::Left, ActionType::Down, K_MOD_SHIFT);
        assert_eq!(single.get_as_string(), "mouse:left:down:shift");

        // Upstream order in EvtInput::addModifier is alt, ctrl, shift, meta, cmd.
        let all_mods = K_MOD_CMD | K_MOD_META | K_MOD_SHIFT | K_MOD_CTRL | K_MOD_ALT;
        let combined = EvtMouse::new(-10, 20, ButtonType::Right, ActionType::Up, all_mods);
        assert_eq!(
            combined.get_as_string(),
            "mouse:right:up:alt,ctrl,shift,meta,cmd"
        );
    }

    #[test]
    fn handles_unknown_modifier_bits_without_trailing_separator() {
        let evt = EvtMouse::new(5, 10, ButtonType::Middle, ActionType::DblClick, 0x0000_0001);
        assert_eq!(evt.get_as_string(), "mouse:middle:dblclick");
    }

    #[test]
    fn rejects_invalid_raw_button_and_action_values() {
        let valid = EvtMouse::try_from_raw(10, 20, 2, 1, K_MOD_CTRL).unwrap();
        assert_eq!(valid.get_as_string(), "mouse:right:up:ctrl");

        assert!(matches!(
            EvtMouse::try_from_raw(0, 0, 99, 0, K_MOD_NONE),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            EvtMouse::try_from_raw(0, 0, 0, -1, K_MOD_NONE),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
