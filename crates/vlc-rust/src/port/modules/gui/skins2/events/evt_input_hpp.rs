//! Pure-Rust port of `modules/gui/skins2/events/evt_input.hpp` from `videolan/vlc`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//!          Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Key modifier bitmask: no modifier (`KEY_MODIFIER_NONE` / `0`).
pub const KEY_MODIFIER_NONE: i32 = 0;
/// Key modifier bitmask: Alt (`KEY_MODIFIER_ALT` from `vlc_actions.h`).
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
/// Key modifier bitmask: Shift (`KEY_MODIFIER_SHIFT` from `vlc_actions.h`).
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
/// Key modifier bitmask: Ctrl (`KEY_MODIFIER_CTRL` from `vlc_actions.h`).
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
/// Key modifier bitmask: Meta (`KEY_MODIFIER_META` from `vlc_actions.h`).
pub const KEY_MODIFIER_META: i32 = 0x0800_0000;
/// Key modifier bitmask: Command (`KEY_MODIFIER_COMMAND` from `vlc_actions.h`).
pub const KEY_MODIFIER_COMMAND: i32 = 0x1000_0000;

/// Base trait mirroring `EvtGeneric` (`modules/gui/skins2/events/evt_generic.hpp`).
pub trait EvtGeneric {
    /// Return the string representation of the event.
    fn get_as_string(&self) -> String;
}

/// Base struct for mouse and key events (`EvtInput` in `evt_input.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EvtInput {
    /// Modifiers (special key(s) pressed during the input event).
    mod_mask: i32,
}

impl EvtInput {
    /// No modifier key pressed (`EvtInput::kModNone`).
    pub const K_MOD_NONE: i32 = KEY_MODIFIER_NONE;
    /// Alt modifier mask (`EvtInput::kModAlt`).
    pub const K_MOD_ALT: i32 = KEY_MODIFIER_ALT;
    /// Shift modifier mask (`EvtInput::kModShift`).
    pub const K_MOD_SHIFT: i32 = KEY_MODIFIER_SHIFT;
    /// Ctrl modifier mask (`EvtInput::kModCtrl`).
    pub const K_MOD_CTRL: i32 = KEY_MODIFIER_CTRL;
    /// Meta modifier mask (`EvtInput::kModMeta`).
    pub const K_MOD_META: i32 = KEY_MODIFIER_META;
    /// Command modifier mask (`EvtInput::kModCmd`).
    pub const K_MOD_CMD: i32 = KEY_MODIFIER_COMMAND;

    /// Create a new `EvtInput` with the given modifier bitmask.
    pub const fn new(mod_mask: i32) -> Self {
        Self { mod_mask }
    }

    /// Return the modifier bitmask (`EvtInput::getMod`).
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Return `true` if all bits in `mask` are set (and `mask` is non-zero).
    pub const fn has_mod(&self, mask: i32) -> bool {
        mask != 0 && (self.mod_mask & mask) == mask
    }

    /// Append the formatted modifier suffix to `evt_string` (`EvtInput::addModifier`).
    ///
    /// Appends `":none"` when no modifiers are active; otherwise appends `":"` followed
    /// by a comma-separated list from `alt`, `ctrl`, `shift`, `meta`, `cmd` in upstream order.
    pub fn add_modifier(&self, evt_string: &mut String) {
        if self.mod_mask == Self::K_MOD_NONE {
            evt_string.push_str(":none");
            return;
        }

        let mut mods = String::from(":");
        if (self.mod_mask & Self::K_MOD_ALT) != 0 {
            mods.push_str("alt,");
        }
        if (self.mod_mask & Self::K_MOD_CTRL) != 0 {
            mods.push_str("ctrl,");
        }
        if (self.mod_mask & Self::K_MOD_SHIFT) != 0 {
            mods.push_str("shift,");
        }
        if (self.mod_mask & Self::K_MOD_META) != 0 {
            mods.push_str("meta,");
        }
        if (self.mod_mask & Self::K_MOD_CMD) != 0 {
            mods.push_str("cmd,");
        }

        // Mirror C++ `m.begin() .. m.end() - 1` (strip trailing comma if any modifier matched).
        if mods.len() > 1 {
            evt_string.push_str(&mods[..mods.len() - 1]);
        }
    }

    /// Format the modifier suffix into a new `String`.
    pub fn modifier_string(&self) -> String {
        let mut s = String::new();
        self.add_modifier(&mut s);
        s
    }
}

impl Default for EvtInput {
    fn default() -> Self {
        Self::new(Self::K_MOD_NONE)
    }
}

/// Extension trait for concrete input events (mouse, key, wheel) embedding `EvtInput`.
pub trait InputEvent: EvtGeneric {
    /// Access the underlying `EvtInput` base state.
    fn input(&self) -> &EvtInput;

    /// Get the modifier bitmask (`getMod`).
    fn get_mod(&self) -> i32 {
        self.input().get_mod()
    }

    /// Append the modifier suffix to `evt_string` (`addModifier`).
    fn add_modifier(&self, evt_string: &mut String) {
        self.input().add_modifier(evt_string);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyKeyEvent {
        base: EvtInput,
        key: &'static str,
    }

    impl EvtGeneric for DummyKeyEvent {
        fn get_as_string(&self) -> String {
            let mut s = format!("key:{}", self.key);
            self.add_modifier(&mut s);
            s
        }
    }

    impl InputEvent for DummyKeyEvent {
        fn input(&self) -> &EvtInput {
            &self.base
        }
    }

    #[test]
    fn default_and_constants_match_vlc_actions() {
        let evt = EvtInput::default();
        assert_eq!(evt.get_mod(), EvtInput::K_MOD_NONE);
        assert_eq!(EvtInput::K_MOD_NONE, 0);
        assert_eq!(EvtInput::K_MOD_ALT, 0x0100_0000);
        assert_eq!(EvtInput::K_MOD_SHIFT, 0x0200_0000);
        assert_eq!(EvtInput::K_MOD_CTRL, 0x0400_0000);
        assert_eq!(EvtInput::K_MOD_META, 0x0800_0000);
        assert_eq!(EvtInput::K_MOD_CMD, 0x1000_0000);
        assert!(!evt.has_mod(EvtInput::K_MOD_NONE));
        assert!(!evt.has_mod(EvtInput::K_MOD_CTRL));
    }

    #[test]
    fn add_modifier_none_and_single() {
        let mut s_none = String::from("mouse:left:down");
        EvtInput::new(EvtInput::K_MOD_NONE).add_modifier(&mut s_none);
        assert_eq!(s_none, "mouse:left:down:none");

        let mut s_ctrl = String::from("mouse:left:down");
        EvtInput::new(EvtInput::K_MOD_CTRL).add_modifier(&mut s_ctrl);
        assert_eq!(s_ctrl, "mouse:left:down:ctrl");
    }

    #[test]
    fn add_modifier_multiple_in_upstream_order() {
        let mask = EvtInput::K_MOD_CMD
            | EvtInput::K_MOD_META
            | EvtInput::K_MOD_SHIFT
            | EvtInput::K_MOD_CTRL
            | EvtInput::K_MOD_ALT;
        let evt = EvtInput::new(mask);
        assert!(evt.has_mod(EvtInput::K_MOD_ALT | EvtInput::K_MOD_CTRL));
        assert_eq!(evt.modifier_string(), ":alt,ctrl,shift,meta,cmd");

        let unknown_bits = EvtInput::new(0x0000_0001);
        let mut s = String::from("key:a");
        unknown_bits.add_modifier(&mut s);
        assert_eq!(s, "key:a");
    }

    #[test]
    fn input_event_trait_integration() {
        let key_evt = DummyKeyEvent {
            base: EvtInput::new(EvtInput::K_MOD_CTRL | EvtInput::K_MOD_SHIFT),
            key: "space:down",
        };
        assert_eq!(key_evt.get_mod(), EvtInput::K_MOD_CTRL | EvtInput::K_MOD_SHIFT);
        assert_eq!(key_evt.get_as_string(), "key:space:down:ctrl,shift");
    }
}
