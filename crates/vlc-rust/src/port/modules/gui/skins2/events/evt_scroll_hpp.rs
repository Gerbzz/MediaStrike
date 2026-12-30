//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_scroll.hpp`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! SPDX-License-Identifier: GPL-2.0-or-later OR LGPL-2.1-or-later

use std::fmt;

use crate::prelude::*;

/// Modifier mask for no modifier keys (`EvtInput::kModNone`).
pub const K_MOD_NONE: i32 = 0;

/// Modifier mask for the Alt key (`EvtInput::kModAlt` / `KEY_MODIFIER_ALT`).
pub const K_MOD_ALT: i32 = 0x0100_0000;

/// Modifier mask for the Shift key (`EvtInput::kModShift` / `KEY_MODIFIER_SHIFT`).
pub const K_MOD_SHIFT: i32 = 0x0200_0000;

/// Modifier mask for the Control key (`EvtInput::kModCtrl` / `KEY_MODIFIER_CTRL`).
pub const K_MOD_CTRL: i32 = 0x0400_0000;

/// Modifier mask for the Meta key (`EvtInput::kModMeta` / `KEY_MODIFIER_META`).
pub const K_MOD_META: i32 = 0x0800_0000;

/// Modifier mask for the Command key (`EvtInput::kModCmd` / `KEY_MODIFIER_COMMAND`).
pub const K_MOD_CMD: i32 = 0x1000_0000;

/// Event prefix for scroll events (`EvtScroll::getAsString`).
pub const EVT_SCROLL_PREFIX: &str = "scroll";

/// Base trait mirroring `EvtGeneric` from `modules/gui/skins2/events/evt_generic.hpp`.
pub trait EvtGeneric {
    /// Returns the canonical string representation of the event (`getAsString()`).
    fn get_as_string(&self) -> String;
}

/// Mouse scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Direction {
    /// Scroll up (`EvtScroll::kUp`).
    #[default]
    Up,
    /// Scroll down (`EvtScroll::kDown`).
    Down,
}

/// Alias preserving the upstream `EvtScroll::Direction_t` type name.
pub type DirectionT = Direction;

impl Direction {
    /// Returns the canonical direction token (`"up"` or `"down"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    /// Parses a scroll direction token (`"up"` or `"down"`).
    pub fn parse(s: &str) -> VlcResult<Self> {
        match s {
            "up" => Ok(Self::Up),
            "down" => Ok(Self::Down),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown scrolling direction: {s:?}"
            ))),
        }
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Mouse scroll event (`EvtScroll` in `modules/gui/skins2/events/evt_scroll.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EvtScroll {
    /// Optional opaque interface identifier corresponding to `intf_thread_t *pIntf`.
    intf_id: Option<usize>,
    /// Mouse X coordinate relative to the window (`m_xPos`).
    x_pos: i32,
    /// Mouse Y coordinate relative to the window (`m_yPos`).
    y_pos: i32,
    /// Scroll direction (`m_direction`).
    direction: Direction,
    /// Active modifier key bitmask inherited from `EvtInput` (`m_mod`).
    modifier: i32,
}

impl EvtScroll {
    /// Creates a new mouse scroll event with no modifier keys (`mod = kModNone`).
    ///
    /// Mirrors `EvtScroll( intf_thread_t *pIntf, int xPos, int yPos, Direction_t direction, int mod = kModNone )`.
    pub const fn new(x_pos: i32, y_pos: i32, direction: Direction) -> Self {
        Self {
            intf_id: None,
            x_pos,
            y_pos,
            direction,
            modifier: K_MOD_NONE,
        }
    }

    /// Creates a new mouse scroll event with an explicit modifier bitmask.
    pub const fn with_mod(x_pos: i32, y_pos: i32, direction: Direction, modifier: i32) -> Self {
        Self {
            intf_id: None,
            x_pos,
            y_pos,
            direction,
            modifier,
        }
    }

    /// Creates a new mouse scroll event with an interface handle ID and modifier bitmask.
    pub const fn with_intf(
        intf_id: usize,
        x_pos: i32,
        y_pos: i32,
        direction: Direction,
        modifier: i32,
    ) -> Self {
        Self {
            intf_id: Some(intf_id),
            x_pos,
            y_pos,
            direction,
            modifier,
        }
    }

    /// Returns the mouse X coordinate relative to the window (`getXPos()`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the mouse Y coordinate relative to the window (`getYPos()`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the scroll direction (`getDirection()`).
    pub const fn get_direction(&self) -> Direction {
        self.direction
    }

    /// Returns the modifier bitmask (`EvtInput::getMod()`).
    pub const fn get_mod(&self) -> i32 {
        self.modifier
    }

    /// Returns the associated interface handle ID, if provided.
    pub const fn intf_id(&self) -> Option<usize> {
        self.intf_id
    }

    /// Appends the formatted modifier suffix to `evt_string` (`EvtInput::addModifier()`).
    pub fn add_modifier(&self, evt_string: &mut String) {
        append_modifier_string(self.modifier, evt_string);
    }

    /// Returns the canonical event string (`EvtScroll::getAsString()`), e.g. `"scroll:up:none"`.
    pub fn get_as_string(&self) -> String {
        let mut event = String::from(EVT_SCROLL_PREFIX);
        event.push(':');
        event.push_str(self.direction.as_str());
        self.add_modifier(&mut event);
        event
    }
}

impl EvtGeneric for EvtScroll {
    fn get_as_string(&self) -> String {
        EvtScroll::get_as_string(self)
    }
}

impl fmt::Display for EvtScroll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.get_as_string())
    }
}

/// Formats an `EvtInput` modifier bitmask onto `evt_string` matching upstream `EvtInput::addModifier`.
fn append_modifier_string(modifier: i32, evt_string: &mut String) {
    if modifier == K_MOD_NONE {
        evt_string.push_str(":none");
        return;
    }

    let flags = [
        (K_MOD_ALT, "alt"),
        (K_MOD_CTRL, "ctrl"),
        (K_MOD_SHIFT, "shift"),
        (K_MOD_META, "meta"),
        (K_MOD_CMD, "cmd"),
    ];

    let mut wrote_any = false;
    for (mask, name) in flags {
        if (modifier & mask) != 0 {
            evt_string.push(if wrote_any { ',' } else { ':' });
            evt_string.push_str(name);
            wrote_any = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_event_getters_and_default_modifier() {
        let evt = EvtScroll::new(120, -45, Direction::Up);
        assert_eq!(evt.get_x_pos(), 120);
        assert_eq!(evt.get_y_pos(), -45);
        assert_eq!(evt.get_direction(), Direction::Up);
        assert_eq!(evt.get_mod(), K_MOD_NONE);
        assert_eq!(evt.intf_id(), None);
        assert_eq!(evt.get_as_string(), "scroll:up:none");
        assert_eq!(EvtGeneric::get_as_string(&evt), "scroll:up:none");
        assert_eq!(evt.to_string(), "scroll:up:none");
    }

    #[test]
    fn scroll_event_formats_single_and_combined_modifiers() {
        let down_ctrl = EvtScroll::with_mod(10, 20, Direction::Down, K_MOD_CTRL);
        assert_eq!(down_ctrl.get_direction(), Direction::Down);
        assert_eq!(down_ctrl.get_mod(), K_MOD_CTRL);
        assert_eq!(down_ctrl.get_as_string(), "scroll:down:ctrl");

        let all_mods = K_MOD_ALT | K_MOD_SHIFT | K_MOD_CTRL | K_MOD_META | K_MOD_CMD;
        let up_all = EvtScroll::with_intf(7, 0, 0, Direction::Up, all_mods);
        assert_eq!(up_all.intf_id(), Some(7));
        assert_eq!(
            up_all.get_as_string(),
            "scroll:up:alt,ctrl,shift,meta,cmd"
        );
    }

    #[test]
    fn direction_parse_and_unknown_modifier_bits() {
        assert_eq!(Direction::parse("up"), Ok(Direction::Up));
        assert_eq!(Direction::parse("down"), Ok(Direction::Down));
        assert!(matches!(
            Direction::parse("left"),
            Err(VlcError::InvalidArg(_))
        ));

        let unknown_mod = EvtScroll::with_mod(1, 2, Direction::Down, 1);
        assert_eq!(unknown_mod.get_as_string(), "scroll:down");
    }
}
