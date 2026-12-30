//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_scroll.cpp`
//! (with companion interface definitions from `evt_scroll.hpp` and `evt_input.cpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_scroll.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Modifier mask indicating no modifier keys are held (`EvtInput::kModNone`).
pub const K_MOD_NONE: i32 = 0;
/// Modifier mask for the Alt key (`EvtInput::kModAlt` = `KEY_MODIFIER_ALT`).
pub const K_MOD_ALT: i32 = 0x0100_0000;
/// Modifier mask for the Shift key (`EvtInput::kModShift` = `KEY_MODIFIER_SHIFT`).
pub const K_MOD_SHIFT: i32 = 0x0200_0000;
/// Modifier mask for the Ctrl key (`EvtInput::kModCtrl` = `KEY_MODIFIER_CTRL`).
pub const K_MOD_CTRL: i32 = 0x0400_0000;
/// Modifier mask for the Meta key (`EvtInput::kModMeta` = `KEY_MODIFIER_META`).
pub const K_MOD_META: i32 = 0x0800_0000;
/// Modifier mask for the Command key (`EvtInput::kModCmd` = `KEY_MODIFIER_COMMAND`).
pub const K_MOD_CMD: i32 = 0x1000_0000;

/// Mouse scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Direction {
    /// Scroll wheel up (`EvtScroll::kUp`).
    Up = 0,
    /// Scroll wheel down (`EvtScroll::kDown`).
    Down = 1,
}

impl Direction {
    /// Returns the skins2 event token for this scroll direction.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// Converts a raw integer discriminant into a `Direction`, returning an error
    /// if the direction is unknown (matching the upstream `unknown scrolling direction` guard).
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Up),
            1 => Ok(Self::Down),
            other => Err(VlcError::InvalidArg(format!(
                "unknown scrolling direction: {other}"
            ))),
        }
    }
}

impl TryFrom<i32> for Direction {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

/// Mouse scroll event (`EvtScroll`, subclassing `EvtInput`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtScroll {
    /// X coordinate of the mouse relative to the window (`m_xPos`).
    x_pos: i32,
    /// Y coordinate of the mouse relative to the window (`m_yPos`).
    y_pos: i32,
    /// Scroll direction (`m_direction`).
    direction: Direction,
    /// Modifier key bitmask (`m_mod` from `EvtInput`).
    mod_mask: i32,
}

impl EvtScroll {
    /// Creates a new scroll event with the given window-relative coordinates,
    /// direction, and modifier bitmask (`K_MOD_*`).
    pub const fn new(x_pos: i32, y_pos: i32, direction: Direction, mod_mask: i32) -> Self {
        Self {
            x_pos,
            y_pos,
            direction,
            mod_mask,
        }
    }

    /// Creates a new scroll event with `K_MOD_NONE` (matching the upstream default argument).
    pub const fn with_no_mod(x_pos: i32, y_pos: i32, direction: Direction) -> Self {
        Self::new(x_pos, y_pos, direction, K_MOD_NONE)
    }

    /// Returns the X coordinate of the mouse relative to the window (`getXPos`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the Y coordinate of the mouse relative to the window (`getYPos`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the scroll direction (`getDirection`).
    pub const fn get_direction(&self) -> Direction {
        self.direction
    }

    /// Returns the modifier key bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Appends the modifier suffix to `evt_string`, matching `EvtInput::addModifier`.
    ///
    /// When `mod_mask == K_MOD_NONE`, appends `":none"`. Otherwise appends `":"` followed
    /// by comma-separated modifier names in upstream order (`alt`, `ctrl`, `shift`, `meta`, `cmd`).
    pub fn add_modifier(mod_mask: i32, evt_string: &mut String) {
        if mod_mask == K_MOD_NONE {
            evt_string.push_str(":none");
            return;
        }

        let mut suffix = String::from(":");
        if (mod_mask & K_MOD_ALT) != 0 {
            suffix.push_str("alt,");
        }
        if (mod_mask & K_MOD_CTRL) != 0 {
            suffix.push_str("ctrl,");
        }
        if (mod_mask & K_MOD_SHIFT) != 0 {
            suffix.push_str("shift,");
        }
        if (mod_mask & K_MOD_META) != 0 {
            suffix.push_str("meta,");
        }
        if (mod_mask & K_MOD_CMD) != 0 {
            suffix.push_str("cmd,");
        }

        // Append everything except the trailing ',' (or nothing if no known bits were set).
        if suffix.len() > 1 {
            evt_string.push_str(&suffix[..suffix.len() - 1]);
        }
    }

    /// Returns the canonical skins2 event string (`EvtScroll::getAsString`),
    /// e.g. `"scroll:up:none"` or `"scroll:down:alt,ctrl"`.
    pub fn get_as_string(&self) -> String {
        let mut event = String::from("scroll:");
        event.push_str(self.direction.as_str());
        Self::add_modifier(self.mod_mask, &mut event);
        event
    }

    /// Formats a scroll event from an optional/fallible direction, returning
    /// `VlcError::InvalidArg` if the direction is unknown (mirrors the upstream
    /// `unknown scrolling direction` warning branch).
    pub fn try_format_raw(raw_direction: i32, mod_mask: i32) -> VlcResult<String> {
        let dir = Direction::from_raw(raw_direction)?;
        Ok(Self::new(0, 0, dir, mod_mask).get_as_string())
    }
}

impl fmt::Display for EvtScroll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.get_as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_up_and_down_without_modifiers() {
        let up = EvtScroll::with_no_mod(120, 45, Direction::Up);
        assert_eq!(up.get_x_pos(), 120);
        assert_eq!(up.get_y_pos(), 45);
        assert_eq!(up.get_direction(), Direction::Up);
        assert_eq!(up.get_mod(), K_MOD_NONE);
        assert_eq!(up.get_as_string(), "scroll:up:none");
        assert_eq!(up.to_string(), "scroll:up:none");

        let down = EvtScroll::new(-10, 200, Direction::Down, K_MOD_NONE);
        assert_eq!(down.get_direction(), Direction::Down);
        assert_eq!(down.get_as_string(), "scroll:down:none");
    }

    #[test]
    fn scroll_with_combined_modifiers_preserves_upstream_order() {
        let mask = K_MOD_CMD | K_MOD_SHIFT | K_MOD_ALT | K_MOD_CTRL | K_MOD_META;
        let evt = EvtScroll::new(0, 0, Direction::Down, mask);
        assert_eq!(evt.get_as_string(), "scroll:down:alt,ctrl,shift,meta,cmd");

        let ctrl_shift = EvtScroll::new(10, 20, Direction::Up, K_MOD_SHIFT | K_MOD_CTRL);
        assert_eq!(ctrl_shift.get_as_string(), "scroll:up:ctrl,shift");
    }

    #[test]
    fn raw_direction_validation_and_unknown_modifier_bits() {
        assert_eq!(
            EvtScroll::try_format_raw(0, K_MOD_ALT),
            Ok(String::from("scroll:up:alt"))
        );
        assert_eq!(
            EvtScroll::try_format_raw(1, K_MOD_NONE),
            Ok(String::from("scroll:down:none"))
        );
        assert!(matches!(
            EvtScroll::try_format_raw(99, K_MOD_NONE),
            Err(VlcError::InvalidArg(_))
        ));

        // Unknown modifier bit with no known bits matches C++ `m.end() - 1` empty append.
        let unknown_mod = EvtScroll::new(0, 0, Direction::Up, 1);
        assert_eq!(unknown_mod.get_as_string(), "scroll:up");
    }
}
