//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_key.hpp`.
//!
//! Upstream provenance:
//! - `modules/gui/skins2/events/evt_key.hpp` (GPL-2.0-or-later, Copyright (C) 2003 the VideoLAN team)
//! - `modules/gui/skins2/events/evt_key.cpp` (GPL-2.0-or-later, Copyright (C) 2003 the VideoLAN team)
//! - `modules/gui/skins2/events/evt_input.hpp` / `evt_input.cpp` (GPL-2.0-or-later, modifier masks & formatting)
//! - `include/vlc_actions.h` / `src/misc/actions.c` (LGPL-2.1-or-later, keycode definitions & `vlc_keycode2str`)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Bitmask covering all modifier bits in a VLC key code (`KEY_MODIFIER`).
pub const KEY_MODIFIER: i32 = 0xFF00_0000_u32 as i32;

/// Modifier mask constants matching `EvtInput::kMod*` and `KEY_MODIFIER_*`.
pub const K_MOD_NONE: i32 = 0;
pub const K_MOD_ALT: i32 = 0x0100_0000;
pub const K_MOD_SHIFT: i32 = 0x0200_0000;
pub const K_MOD_CTRL: i32 = 0x0400_0000;
pub const K_MOD_META: i32 = 0x0800_0000;
pub const K_MOD_CMD: i32 = 0x1000_0000;

/// Common VLC key code constants from `include/vlc_actions.h`.
pub const KEY_UNSET: i32 = 0x0000_0000;
pub const KEY_BACKSPACE: i32 = 0x08;
pub const KEY_TAB: i32 = 0x09;
pub const KEY_ENTER: i32 = 0x0D;
pub const KEY_ESC: i32 = 0x1B;
pub const KEY_LEFT: i32 = 0x0020_0000;
pub const KEY_RIGHT: i32 = 0x0021_0000;
pub const KEY_UP: i32 = 0x0022_0000;
pub const KEY_DOWN: i32 = 0x0023_0000;
pub const KEY_F1: i32 = key_fn(1);
pub const KEY_F2: i32 = key_fn(2);
pub const KEY_F3: i32 = key_fn(3);
pub const KEY_F4: i32 = key_fn(4);
pub const KEY_F5: i32 = key_fn(5);
pub const KEY_F6: i32 = key_fn(6);
pub const KEY_F7: i32 = key_fn(7);
pub const KEY_F8: i32 = key_fn(8);
pub const KEY_F9: i32 = key_fn(9);
pub const KEY_F10: i32 = key_fn(10);
pub const KEY_F11: i32 = key_fn(11);
pub const KEY_F12: i32 = key_fn(12);
pub const KEY_HOME: i32 = 0x0047_0000;
pub const KEY_END: i32 = 0x0048_0000;
pub const KEY_INSERT: i32 = 0x0049_0000;
pub const KEY_DELETE: i32 = 0x004A_0000;
pub const KEY_MENU: i32 = 0x004B_0000;
pub const KEY_PAGEUP: i32 = 0x004C_0000;
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;
pub const KEY_PRINT: i32 = 0x004E_0000;
pub const KEY_PAUSE: i32 = 0x004F_0000;

/// Compute the VLC key code for function key `F{n}` (`KEY_F(n)` in `vlc_actions.h`).
pub const fn key_fn(n: i32) -> i32 {
    0x0023_0000 + (n << 16)
}

/// Key action state matching `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActionType {
    /// Key press event (`EvtKey::kDown`).
    Down,
    /// Key release event (`EvtKey::kUp`).
    Up,
}

impl ActionType {
    /// Upstream C++ alias `kDown`.
    pub const K_DOWN: Self = Self::Down;
    /// Upstream C++ alias `kUp`.
    pub const K_UP: Self = Self::Up;

    /// Returns the skins2 event suffix (`"down"` or `"up"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
        }
    }
}

impl fmt::Display for ActionType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Base trait mirroring `EvtGeneric::getAsString()`.
pub trait EvtGeneric {
    /// Return the string representation of the skins2 event.
    fn get_as_string(&self) -> String;
}

/// Keyboard event for skins2 (`EvtKey` in `modules/gui/skins2/events/evt_key.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EvtKey {
    /// The concerned key, stored according to the definitions in `vlc_actions.h`,
    /// without modifiers (which are stored separately in `mod_mask`).
    key: i32,
    /// Key action (`Down` or `Up`).
    action: ActionType,
    /// Modifier bitmask (`EvtInput::m_mod`).
    mod_mask: i32,
}

impl EvtKey {
    /// Create a keyboard event with no modifiers (`mod = kModNone`).
    pub const fn new(key: i32, action: ActionType) -> Self {
        Self {
            key,
            action,
            mod_mask: K_MOD_NONE,
        }
    }

    /// Create a keyboard event with an explicit modifier bitmask.
    pub const fn with_mod(key: i32, action: ActionType, mod_mask: i32) -> Self {
        Self {
            key,
            action,
            mod_mask,
        }
    }

    /// Return the key code without modifiers (`EvtKey::getKey()`).
    pub const fn get_key(&self) -> i32 {
        self.key
    }

    /// Return the modifier bitmask (`EvtInput::getMod()`).
    pub const fn get_mod(&self) -> i32 {
        self.mod_mask
    }

    /// Return the key code combined with its modifier bits (`EvtKey::getModKey()`).
    pub const fn get_mod_key(&self) -> i32 {
        self.key | self.mod_mask
    }

    /// Return the key action state (`EvtKey::getKeyState()`).
    pub const fn get_key_state(&self) -> ActionType {
        self.action
    }

    /// Append the modifier string to `evt_string` (`EvtInput::addModifier()`).
    ///
    /// Appends `":none"` when `mod_mask == K_MOD_NONE`, or `":"` followed by
    /// comma-separated `"alt"`, `"ctrl"`, `"shift"`, `"meta"`, `"cmd"` tokens.
    pub fn add_modifier(&self, evt_string: &mut String) {
        if self.mod_mask == K_MOD_NONE {
            evt_string.push_str(":none");
            return;
        }

        let mut mods = String::new();
        if (self.mod_mask & K_MOD_ALT) != 0 {
            mods.push_str("alt,");
        }
        if (self.mod_mask & K_MOD_CTRL) != 0 {
            mods.push_str("ctrl,");
        }
        if (self.mod_mask & K_MOD_SHIFT) != 0 {
            mods.push_str("shift,");
        }
        if (self.mod_mask & K_MOD_META) != 0 {
            mods.push_str("meta,");
        }
        if (self.mod_mask & K_MOD_CMD) != 0 {
            mods.push_str("cmd,");
        }

        if mods.pop().is_some() {
            evt_string.push(':');
            evt_string.push_str(&mods);
        } else {
            evt_string.push_str(":none");
        }
    }

    /// Format the event as a skins2 event string (`EvtKey::getAsString()`),
    /// returning an error if the base key code cannot be represented.
    pub fn try_get_as_string(&self) -> VlcResult<String> {
        let mut event = String::from("key:");
        event.push_str(self.action.as_str());

        let base_key = (self.key as u32) & !(KEY_MODIFIER as u32);
        let key_name = keycode_to_name(base_key).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLC key code: {}", self.key))
        })?;
        event.push(':');
        event.push_str(&key_name);

        self.add_modifier(&mut event);
        Ok(event)
    }

    /// Format the event as a skins2 event string (`EvtKey::getAsString()`).
    ///
    /// Mirrors upstream behavior: if the key code is unknown, omits the key segment
    /// and still appends the modifier suffix.
    pub fn get_as_string(&self) -> String {
        let mut event = String::from("key:");
        event.push_str(self.action.as_str());

        let base_key = (self.key as u32) & !(KEY_MODIFIER as u32);
        if let Some(key_name) = keycode_to_name(base_key) {
            event.push(':');
            event.push_str(&key_name);
        }

        self.add_modifier(&mut event);
        event
    }
}

impl EvtGeneric for EvtKey {
    fn get_as_string(&self) -> String {
        EvtKey::get_as_string(self)
    }
}

impl fmt::Display for EvtKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.get_as_string())
    }
}

/// Named non-Unicode / special key table matching `s_keys` in `src/misc/actions.c`.
const NAMED_KEYS: &[(u32, &str)] = &[
    (KEY_UNSET as u32, "Unset"),
    (KEY_BACKSPACE as u32, "Backspace"),
    (KEY_TAB as u32, "Tab"),
    (KEY_ENTER as u32, "Enter"),
    (KEY_ESC as u32, "Esc"),
    (b' ' as u32, "Space"),
    (KEY_LEFT as u32, "Left"),
    (KEY_RIGHT as u32, "Right"),
    (KEY_UP as u32, "Up"),
    (KEY_DOWN as u32, "Down"),
    (key_fn(1) as u32, "F1"),
    (key_fn(2) as u32, "F2"),
    (key_fn(3) as u32, "F3"),
    (key_fn(4) as u32, "F4"),
    (key_fn(5) as u32, "F5"),
    (key_fn(6) as u32, "F6"),
    (key_fn(7) as u32, "F7"),
    (key_fn(8) as u32, "F8"),
    (key_fn(9) as u32, "F9"),
    (key_fn(10) as u32, "F10"),
    (key_fn(11) as u32, "F11"),
    (key_fn(12) as u32, "F12"),
    (key_fn(13) as u32, "F13"),
    (key_fn(14) as u32, "F14"),
    (key_fn(15) as u32, "F15"),
    (key_fn(16) as u32, "F16"),
    (key_fn(17) as u32, "F17"),
    (key_fn(18) as u32, "F18"),
    (key_fn(19) as u32, "F19"),
    (key_fn(20) as u32, "F20"),
    (key_fn(21) as u32, "F21"),
    (key_fn(22) as u32, "F22"),
    (key_fn(23) as u32, "F23"),
    (key_fn(24) as u32, "F24"),
    (key_fn(25) as u32, "F25"),
    (key_fn(26) as u32, "F26"),
    (key_fn(27) as u32, "F27"),
    (key_fn(28) as u32, "F28"),
    (key_fn(29) as u32, "F29"),
    (key_fn(30) as u32, "F30"),
    (key_fn(31) as u32, "F31"),
    (key_fn(32) as u32, "F32"),
    (key_fn(33) as u32, "F33"),
    (key_fn(34) as u32, "F34"),
    (key_fn(35) as u32, "F35"),
    (KEY_HOME as u32, "Home"),
    (KEY_END as u32, "End"),
    (KEY_INSERT as u32, "Insert"),
    (KEY_DELETE as u32, "Delete"),
    (KEY_MENU as u32, "Menu"),
    (KEY_PAGEUP as u32, "Page Up"),
    (KEY_PAGEDOWN as u32, "Page Down"),
    (KEY_PRINT as u32, "Print"),
    (KEY_PAUSE as u32, "Pause"),
    (0x0050_0000, "Browser Back"),
    (0x0051_0000, "Browser Forward"),
    (0x0052_0000, "Browser Refresh"),
    (0x0053_0000, "Browser Stop"),
    (0x0054_0000, "Browser Search"),
    (0x0055_0000, "Browser Favorites"),
    (0x0056_0000, "Browser Home"),
    (0x0057_0000, "Volume Mute"),
    (0x0058_0000, "Volume Down"),
    (0x0059_0000, "Volume Up"),
    (0x005A_0000, "Media Next Track"),
    (0x005B_0000, "Media Prev Track"),
    (0x005C_0000, "Media Stop"),
    (0x005D_0000, "Media Play Pause"),
    (0x005E_0000, "Media Record"),
    (0x005F_0000, "Media Rewind"),
    (0x0060_0000, "Media Forward"),
    (0x0061_0000, "Media Repeat"),
    (0x0062_0000, "Media Shuffle"),
    (0x0063_0000, "Media Subtitle"),
    (0x0064_0000, "Media Audio Track"),
    (0x0065_0000, "Media Angle"),
    (0x0066_0000, "Media Time"),
    (0x0067_0000, "Media Prev Frame"),
    (0x0068_0000, "Media Next Frame"),
    (0x0069_0000, "Media Select"),
    (0x006A_0000, "Media View"),
    (0x006B_0000, "Media Menu"),
    (0x006C_0000, "Zoom In"),
    (0x006D_0000, "Zoom Out"),
    (0x006E_0000, "Brightness Up"),
    (0x006F_0000, "Brightness Down"),
    (0x00F0_0000, "Mouse Wheel Up"),
    (0x00F1_0000, "Mouse Wheel Down"),
    (0x00F2_0000, "Mouse Wheel Left"),
    (0x00F3_0000, "Mouse Wheel Right"),
];

/// Convert a modifier-free VLC key code into its display name (`vlc_keycode2str`).
fn keycode_to_name(base_key: u32) -> Option<String> {
    for &(code, name) in NAMED_KEYS {
        if code == base_key {
            return Some(name.to_string());
        }
    }
    char::from_u32(base_key).map(|ch| ch.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_and_modifiers_getters() {
        let evt = EvtKey::with_mod(b'a' as i32, ActionType::Down, K_MOD_CTRL | K_MOD_SHIFT);
        assert_eq!(evt.get_key(), b'a' as i32);
        assert_eq!(evt.get_mod(), K_MOD_CTRL | K_MOD_SHIFT);
        assert_eq!(evt.get_mod_key(), (b'a' as i32) | K_MOD_CTRL | K_MOD_SHIFT);
        assert_eq!(evt.get_key_state(), ActionType::Down);
    }

    #[test]
    fn default_no_modifier_and_string_format() {
        let evt = EvtKey::new(KEY_ENTER, ActionType::Up);
        assert_eq!(evt.get_mod(), K_MOD_NONE);
        assert_eq!(evt.get_mod_key(), KEY_ENTER);
        assert_eq!(evt.get_key_state(), ActionType::Up);
        assert_eq!(evt.get_as_string(), "key:up:Enter:none");
    }

    #[test]
    fn multiple_modifiers_order_matches_upstream() {
        let evt = EvtKey::with_mod(
            b' ' as i32,
            ActionType::Down,
            K_MOD_CMD | K_MOD_META | K_MOD_SHIFT | K_MOD_CTRL | K_MOD_ALT,
        );
        assert_eq!(
            evt.get_as_string(),
            "key:down:Space:alt,ctrl,shift,meta,cmd"
        );
    }

    #[test]
    fn unknown_key_code_handled_safely() {
        let invalid = 0x00FF_FFFF;
        let evt = EvtKey::new(invalid, ActionType::Down);
        assert!(evt.try_get_as_string().is_err());
        assert_eq!(evt.get_as_string(), "key:down:none");
    }
}
