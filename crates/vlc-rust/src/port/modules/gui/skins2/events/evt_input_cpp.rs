//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_input.cpp`
//! (and its companion declaration `modules/gui/skins2/events/evt_input.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_input.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;

/// Modifier bitmask constants mirrored from `include/vlc_actions.h`.
pub const KEY_MODIFIER: i32 = 0xFF00_0000_u32 as i32;
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
pub const KEY_MODIFIER_META: i32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: i32 = 0x1000_0000;

/// Base trait for skins2 OS events (`EvtGeneric` in `evt_generic.hpp`).
pub trait EvtGeneric {
    /// Return the string representation of the event.
    fn get_as_string(&self) -> String;
}

/// Base struct for mouse and key input events (`EvtInput`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtInput {
    /// Modifiers (special key(s) pressed during the input event).
    mod_mask: i32,
}

impl EvtInput {
    /// No modifier key pressed (`EvtInput::kModNone`).
    pub const K_MOD_NONE: i32 = 0;
    /// Alt modifier mask (`EvtInput::kModAlt`).
    pub const K_MOD_ALT: i32 = KEY_MODIFIER_ALT;
    /// Shift modifier mask (`EvtInput::kModShift`).
    pub const K_MOD_SHIFT: i32 = KEY_MODIFIER_SHIFT;
    /// Control modifier mask (`EvtInput::kModCtrl`).
    pub const K_MOD_CTRL: i32 = KEY_MODIFIER_CTRL;
    /// Meta modifier mask (`EvtInput::kModMeta`).
    pub const K_MOD_META: i32 = KEY_MODIFIER_META;
    /// Command modifier mask (`EvtInput::kModCmd`).
    pub const K_MOD_CMD: i32 = KEY_MODIFIER_COMMAND;

    /// Construct a new `EvtInput` with the given modifier mask.
    pub const fn new(mod_mask: i32) -> Self {
        Self { mod_mask }
    }

    /// Construct a new `EvtInput` with `K_MOD_NONE`.
    pub const fn with_default_mod() -> Self {
        Self {
            mod_mask: Self::K_MOD_NONE,
        }
    }

    /// Get the modifiers bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Append the modifier suffix (e.g. `:none` or `:alt,ctrl,shift`) to `evt_string`
    /// (`EvtInput::addModifier`).
    pub fn add_modifier(&self, evt_string: &mut String) {
        if self.mod_mask == Self::K_MOD_NONE {
            evt_string.push_str(":none");
        } else {
            let mut m = String::from(":");
            if (self.mod_mask & Self::K_MOD_ALT) != 0 {
                m.push_str("alt,");
            }
            if (self.mod_mask & Self::K_MOD_CTRL) != 0 {
                m.push_str("ctrl,");
            }
            if (self.mod_mask & Self::K_MOD_SHIFT) != 0 {
                m.push_str("shift,");
            }
            if (self.mod_mask & Self::K_MOD_META) != 0 {
                m.push_str("meta,");
            }
            if (self.mod_mask & Self::K_MOD_CMD) != 0 {
                m.push_str("cmd,");
            }
            // Append the result except the trailing ',' (or nothing if no known bit matched).
            if m.len() > 1 {
                evt_string.push_str(&m[..m.len() - 1]);
            }
        }
    }
}

impl Default for EvtInput {
    fn default() -> Self {
        Self::with_default_mod()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_constants_match_vlc_actions() {
        assert_eq!(EvtInput::K_MOD_NONE, 0);
        assert_eq!(EvtInput::K_MOD_ALT, 0x0100_0000);
        assert_eq!(EvtInput::K_MOD_SHIFT, 0x0200_0000);
        assert_eq!(EvtInput::K_MOD_CTRL, 0x0400_0000);
        assert_eq!(EvtInput::K_MOD_META, 0x0800_0000);
        assert_eq!(EvtInput::K_MOD_CMD, 0x1000_0000);
    }

    #[test]
    fn add_modifier_none_and_single() {
        let none = EvtInput::default();
        assert_eq!(none.get_mod(), EvtInput::K_MOD_NONE);
        let mut s = String::from("mouse:left:down");
        none.add_modifier(&mut s);
        assert_eq!(s, "mouse:left:down:none");

        let alt = EvtInput::new(EvtInput::K_MOD_ALT);
        let mut s = String::from("key:enter");
        alt.add_modifier(&mut s);
        assert_eq!(s, "key:enter:alt");
    }

    #[test]
    fn add_modifier_multiple_preserves_canonical_order() {
        let combined = EvtInput::new(
            EvtInput::K_MOD_CMD
                | EvtInput::K_MOD_SHIFT
                | EvtInput::K_MOD_ALT
                | EvtInput::K_MOD_CTRL
                | EvtInput::K_MOD_META,
        );
        let mut s = String::from("key:a");
        combined.add_modifier(&mut s);
        assert_eq!(s, "key:a:alt,ctrl,shift,meta,cmd");
    }

    #[test]
    fn add_modifier_unknown_bits_append_nothing() {
        let unknown = EvtInput::new(0x0000_0001);
        let mut s = String::from("mouse:move");
        unknown.add_modifier(&mut s);
        assert_eq!(s, "mouse:move");
    }
}
