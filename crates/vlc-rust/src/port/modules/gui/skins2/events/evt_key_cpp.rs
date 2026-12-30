//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_key.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/events/evt_key.cpp` (with supporting declarations
//!   from `evt_key.hpp`, `evt_input.cpp`, `include/vlc_actions.h`, and `src/misc/actions.c`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (as published by the Free Software Foundation)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Bitmask covering all VLC key modifier flags (`KEY_MODIFIER`).
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
/// Alt modifier mask (`KEY_MODIFIER_ALT` / `EvtInput::kModAlt`).
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
/// Shift modifier mask (`KEY_MODIFIER_SHIFT` / `EvtInput::kModShift`).
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
/// Control modifier mask (`KEY_MODIFIER_CTRL` / `EvtInput::kModCtrl`).
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
/// Meta modifier mask (`KEY_MODIFIER_META` / `EvtInput::kModMeta`).
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
/// Command modifier mask (`KEY_MODIFIER_COMMAND` / `EvtInput::kModCmd`).
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

/// Skins2 input modifier constants matching `EvtInput`.
pub const K_MOD_NONE: u32 = 0;
pub const K_MOD_ALT: u32 = KEY_MODIFIER_ALT;
pub const K_MOD_SHIFT: u32 = KEY_MODIFIER_SHIFT;
pub const K_MOD_CTRL: u32 = KEY_MODIFIER_CTRL;
pub const K_MOD_META: u32 = KEY_MODIFIER_META;
pub const K_MOD_CMD: u32 = KEY_MODIFIER_COMMAND;

/// Special VLC key codes from `vlc_actions.h`.
pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

/// Compute function key code `KEY_F(n)` for `n` in `1..=35`.
pub const fn key_f(n: u32) -> u32 {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: u32 = key_f(1);
pub const KEY_F2: u32 = key_f(2);
pub const KEY_F3: u32 = key_f(3);
pub const KEY_F4: u32 = key_f(4);
pub const KEY_F5: u32 = key_f(5);
pub const KEY_F6: u32 = key_f(6);
pub const KEY_F7: u32 = key_f(7);
pub const KEY_F8: u32 = key_f(8);
pub const KEY_F9: u32 = key_f(9);
pub const KEY_F10: u32 = key_f(10);
pub const KEY_F11: u32 = key_f(11);
pub const KEY_F12: u32 = key_f(12);

pub const KEY_HOME: u32 = 0x0047_0000;
pub const KEY_END: u32 = 0x0048_0000;
pub const KEY_INSERT: u32 = 0x0049_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;
pub const KEY_MENU: u32 = 0x004B_0000;
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;
pub const KEY_PRINT: u32 = 0x004E_0000;
pub const KEY_PAUSE: u32 = 0x004F_0000;
pub const KEY_BROWSER_BACK: u32 = 0x0050_0000;
pub const KEY_BROWSER_FORWARD: u32 = 0x0051_0000;
pub const KEY_BROWSER_REFRESH: u32 = 0x0052_0000;
pub const KEY_BROWSER_STOP: u32 = 0x0053_0000;
pub const KEY_BROWSER_SEARCH: u32 = 0x0054_0000;
pub const KEY_BROWSER_FAVORITES: u32 = 0x0055_0000;
pub const KEY_BROWSER_HOME: u32 = 0x0056_0000;
pub const KEY_VOLUME_MUTE: u32 = 0x0057_0000;
pub const KEY_VOLUME_DOWN: u32 = 0x0058_0000;
pub const KEY_VOLUME_UP: u32 = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: u32 = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: u32 = 0x005B_0000;
pub const KEY_MEDIA_STOP: u32 = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: u32 = 0x005D_0000;
pub const KEY_MEDIA_RECORD: u32 = 0x005E_0000;
pub const KEY_MEDIA_REWIND: u32 = 0x005F_0000;
pub const KEY_MEDIA_FORWARD: u32 = 0x0060_0000;
pub const KEY_MEDIA_REPEAT: u32 = 0x0061_0000;
pub const KEY_MEDIA_SHUFFLE: u32 = 0x0062_0000;
pub const KEY_MEDIA_SUBTITLE: u32 = 0x0063_0000;
pub const KEY_MEDIA_AUDIO: u32 = 0x0064_0000;
pub const KEY_MEDIA_ANGLE: u32 = 0x0065_0000;
pub const KEY_MEDIA_TIME: u32 = 0x0066_0000;
pub const KEY_MEDIA_FRAME_PREV: u32 = 0x0067_0000;
pub const KEY_MEDIA_FRAME_NEXT: u32 = 0x0068_0000;
pub const KEY_MEDIA_SELECT: u32 = 0x0069_0000;
pub const KEY_MEDIA_VIEW: u32 = 0x006A_0000;
pub const KEY_MEDIA_MENU: u32 = 0x006B_0000;
pub const KEY_ZOOM_IN: u32 = 0x006C_0000;
pub const KEY_ZOOM_OUT: u32 = 0x006D_0000;
pub const KEY_BRIGHTNESS_UP: u32 = 0x006E_0000;
pub const KEY_BRIGHTNESS_DOWN: u32 = 0x006F_0000;
pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: u32 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: u32 = 0x00F3_0000;

/// Key descriptor table mirroring `s_keys` in `src/misc/actions.c`.
const KEY_DESCRIPTORS: &[(&str, u32)] = &[
    ("Backspace", KEY_BACKSPACE),
    ("Brightness Down", KEY_BRIGHTNESS_DOWN),
    ("Brightness Up", KEY_BRIGHTNESS_UP),
    ("Browser Back", KEY_BROWSER_BACK),
    ("Browser Favorites", KEY_BROWSER_FAVORITES),
    ("Browser Forward", KEY_BROWSER_FORWARD),
    ("Browser Home", KEY_BROWSER_HOME),
    ("Browser Refresh", KEY_BROWSER_REFRESH),
    ("Browser Search", KEY_BROWSER_SEARCH),
    ("Browser Stop", KEY_BROWSER_STOP),
    ("Delete", KEY_DELETE),
    ("Down", KEY_DOWN),
    ("End", KEY_END),
    ("Enter", KEY_ENTER),
    ("Esc", KEY_ESC),
    ("F1", KEY_F1),
    ("F10", KEY_F10),
    ("F11", KEY_F11),
    ("F12", KEY_F12),
    ("F13", key_f(13)),
    ("F14", key_f(14)),
    ("F15", key_f(15)),
    ("F16", key_f(16)),
    ("F17", key_f(17)),
    ("F18", key_f(18)),
    ("F19", key_f(19)),
    ("F2", KEY_F2),
    ("F20", key_f(20)),
    ("F21", key_f(21)),
    ("F22", key_f(22)),
    ("F23", key_f(23)),
    ("F24", key_f(24)),
    ("F25", key_f(25)),
    ("F26", key_f(26)),
    ("F27", key_f(27)),
    ("F28", key_f(28)),
    ("F29", key_f(29)),
    ("F3", KEY_F3),
    ("F30", key_f(30)),
    ("F31", key_f(31)),
    ("F32", key_f(32)),
    ("F33", key_f(33)),
    ("F34", key_f(34)),
    ("F35", key_f(35)),
    ("F4", KEY_F4),
    ("F5", KEY_F5),
    ("F6", KEY_F6),
    ("F7", KEY_F7),
    ("F8", KEY_F8),
    ("F9", KEY_F9),
    ("Home", KEY_HOME),
    ("Insert", KEY_INSERT),
    ("Left", KEY_LEFT),
    ("Media Angle", KEY_MEDIA_ANGLE),
    ("Media Audio Track", KEY_MEDIA_AUDIO),
    ("Media Forward", KEY_MEDIA_FORWARD),
    ("Media Menu", KEY_MEDIA_MENU),
    ("Media Next Frame", KEY_MEDIA_FRAME_NEXT),
    ("Media Next Track", KEY_MEDIA_NEXT_TRACK),
    ("Media Play Pause", KEY_MEDIA_PLAY_PAUSE),
    ("Media Prev Frame", KEY_MEDIA_FRAME_PREV),
    ("Media Prev Track", KEY_MEDIA_PREV_TRACK),
    ("Media Record", KEY_MEDIA_RECORD),
    ("Media Repeat", KEY_MEDIA_REPEAT),
    ("Media Rewind", KEY_MEDIA_REWIND),
    ("Media Select", KEY_MEDIA_SELECT),
    ("Media Shuffle", KEY_MEDIA_SHUFFLE),
    ("Media Stop", KEY_MEDIA_STOP),
    ("Media Subtitle", KEY_MEDIA_SUBTITLE),
    ("Media Time", KEY_MEDIA_TIME),
    ("Media View", KEY_MEDIA_VIEW),
    ("Menu", KEY_MENU),
    ("Mouse Wheel Down", KEY_MOUSEWHEELDOWN),
    ("Mouse Wheel Left", KEY_MOUSEWHEELLEFT),
    ("Mouse Wheel Right", KEY_MOUSEWHEELRIGHT),
    ("Mouse Wheel Up", KEY_MOUSEWHEELUP),
    ("Page Down", KEY_PAGEDOWN),
    ("Page Up", KEY_PAGEUP),
    ("Pause", KEY_PAUSE),
    ("Print", KEY_PRINT),
    ("Right", KEY_RIGHT),
    ("Space", b' ' as u32),
    ("Tab", KEY_TAB),
    ("Unset", KEY_UNSET),
    ("Up", KEY_UP),
    ("Volume Down", KEY_VOLUME_DOWN),
    ("Volume Mute", KEY_VOLUME_MUTE),
    ("Volume Up", KEY_VOLUME_UP),
    ("Zoom In", KEY_ZOOM_IN),
    ("Zoom Out", KEY_ZOOM_OUT),
];

/// Format a VLC key code into its human-readable string (`vlc_keycode2str`).
///
/// Mirrors `vlc_keycode2str(uint_fast32_t code, bool locale)` in `src/misc/actions.c`
/// using the canonical key names. Returns `None` when the base key is neither a
/// known special key nor a valid Unicode code point.
pub fn vlc_keycode2str(code: u32) -> Option<String> {
    let base_key = code & !KEY_MODIFIER;
    let mut out = String::new();

    if (code & KEY_MODIFIER_CTRL) != 0 {
        out.push_str("Ctrl+");
    }
    if (code & KEY_MODIFIER_ALT) != 0 {
        out.push_str("Alt+");
    }
    if (code & KEY_MODIFIER_SHIFT) != 0 {
        out.push_str("Shift+");
    }
    if (code & KEY_MODIFIER_META) != 0 {
        out.push_str("Meta+");
    }
    if (code & KEY_MODIFIER_COMMAND) != 0 {
        out.push_str("Command+");
    }

    if let Some(&(name, _)) = KEY_DESCRIPTORS.iter().find(|&&(_, k)| k == base_key) {
        out.push_str(name);
        return Some(out);
    }

    let ch = char::from_u32(base_key)?;
    out.push(ch);
    Some(out)
}

/// Append skins2 input modifiers (`EvtInput::addModifier`) to `event`.
fn append_modifiers(event: &mut String, mod_mask: u32) {
    if mod_mask == K_MOD_NONE {
        event.push_str(":none");
        return;
    }

    let mut mods = Vec::new();
    if (mod_mask & K_MOD_ALT) != 0 {
        mods.push("alt");
    }
    if (mod_mask & K_MOD_CTRL) != 0 {
        mods.push("ctrl");
    }
    if (mod_mask & K_MOD_SHIFT) != 0 {
        mods.push("shift");
    }
    if (mod_mask & K_MOD_META) != 0 {
        mods.push("meta");
    }
    if (mod_mask & K_MOD_CMD) != 0 {
        mods.push("cmd");
    }

    if !mods.is_empty() {
        event.push(':');
        event.push_str(&mods.join(","));
    }
}

/// Keyboard event action type (`EvtKey::ActionType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ActionType {
    /// Key press event (`kDown`).
    Down,
    /// Key release event (`kUp`).
    Up,
}

impl ActionType {
    /// Returns the skins2 event action suffix (`"down"` or `"up"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
        }
    }
}

/// Skins2 keyboard event (`EvtKey`, inheriting `EvtInput`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EvtKey {
    /// Key code according to `vlc_actions.h`, without modifiers.
    key: u32,
    /// Key action (`Down` or `Up`).
    action: ActionType,
    /// Modifier bitmask stored by `EvtInput`.
    mod_mask: u32,
}

impl EvtKey {
    /// Construct a keyboard event (`EvtKey::EvtKey`).
    pub const fn new(key: u32, action: ActionType, mod_mask: u32) -> Self {
        Self {
            key,
            action,
            mod_mask,
        }
    }

    /// Construct a keyboard event with no modifiers (`mod = kModNone`).
    pub const fn with_no_mod(key: u32, action: ActionType) -> Self {
        Self::new(key, action, K_MOD_NONE)
    }

    /// Return the base key code without modifiers (`EvtKey::getKey`).
    pub const fn key(&self) -> u32 {
        self.key
    }

    /// Return the modifier bitmask (`EvtInput::getMod`).
    pub const fn mod_mask(&self) -> u32 {
        self.mod_mask
    }

    /// Return the combined key and modifier bitmask (`EvtKey::getModKey`).
    pub const fn mod_key(&self) -> u32 {
        self.key | self.mod_mask
    }

    /// Return the action state (`EvtKey::getKeyState`).
    pub const fn key_state(&self) -> ActionType {
        self.action
    }

    /// Format the event string matching `EvtKey::getAsString()`.
    ///
    /// Format: `"key:<down|up>[:<keyName>]:<none|alt,ctrl,shift,meta,cmd>"`.
    /// When `vlc_keycode2str(self.key & !KEY_MODIFIER)` returns `None` (unknown key),
    /// the key name segment is omitted, matching upstream `evt_key.cpp`.
    pub fn get_as_string(&self) -> String {
        let mut event = String::from("key:");
        event.push_str(self.action.as_str());

        if let Some(key_name) = vlc_keycode2str(self.key & !KEY_MODIFIER) {
            event.push(':');
            event.push_str(&key_name);
        }

        append_modifiers(&mut event, self.mod_mask);
        event
    }

    /// Strict formatting variant returning `VlcError::InvalidArg` on unknown key codes.
    pub fn try_get_as_string(&self) -> VlcResult<String> {
        let key_name = vlc_keycode2str(self.key & !KEY_MODIFIER).ok_or_else(|| {
            VlcError::InvalidArg(format!("Unknown key: {}", self.key))
        })?;

        let mut event = format!("key:{}:{}", self.action.as_str(), key_name);
        append_modifiers(&mut event, self.mod_mask);
        Ok(event)
    }
}

impl fmt::Display for EvtKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.get_as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_down_without_modifiers_formats_expected_string() {
        let evt = EvtKey::with_no_mod(b'a' as u32, ActionType::Down);
        assert_eq!(evt.key(), b'a' as u32);
        assert_eq!(evt.mod_mask(), K_MOD_NONE);
        assert_eq!(evt.mod_key(), b'a' as u32);
        assert_eq!(evt.key_state(), ActionType::Down);
        assert_eq!(evt.get_as_string(), "key:down:a:none");
        assert_eq!(evt.to_string(), "key:down:a:none");
    }

    #[test]
    fn key_up_with_multiple_modifiers_preserves_upstream_order() {
        let mods = K_MOD_CMD | K_MOD_SHIFT | K_MOD_ALT | K_MOD_CTRL;
        let evt = EvtKey::new(KEY_ENTER, ActionType::Up, mods);
        assert_eq!(evt.mod_key(), KEY_ENTER | mods);
        assert_eq!(evt.get_as_string(), "key:up:Enter:alt,ctrl,shift,cmd");
    }

    #[test]
    fn masks_modifiers_out_of_key_before_keycode_lookup() {
        let evt = EvtKey::new(KEY_SPACE_OR_F1(), ActionType::Down, K_MOD_META);
        assert_eq!(evt.get_as_string(), "key:down:F1:meta");
        assert_eq!(EvtKey::with_no_mod(b' ' as u32, ActionType::Up).get_as_string(), "key:up:Space:none");
    }

    #[test]
    fn unknown_key_code_omits_key_name_in_lenient_mode_and_errors_in_strict_mode() {
        // Surrogate code point 0xD800 is not a valid Unicode scalar value or named key.
        let evt = EvtKey::new(0xD800, ActionType::Down, K_MOD_CTRL);
        assert_eq!(evt.get_as_string(), "key:down:ctrl");
        assert!(matches!(evt.try_get_as_string(), Err(VlcError::InvalidArg(_))));
    }

    #[allow(non_snake_case)]
    const fn KEY_SPACE_OR_F1() -> u32 {
        KEY_F1 | KEY_MODIFIER_ALT
    }
}
