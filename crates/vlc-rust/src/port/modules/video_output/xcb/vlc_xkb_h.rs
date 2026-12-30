//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/vlc_xkb.h`.
//!
//! XKeyboard symbol mappings for VLC.
//!
//! Copyright © 2009 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), consistent with upstream `videolan/vlc`.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Keycode type matching `uint_fast32_t` in `modules/video_output/xcb/vlc_xkb.h`.
pub type XkbKeycode = u32;

/// XKB keysym type matching `xkb_keysym_t`.
pub type XkbKeysym = u32;

/// VLC keycode with optional modifier flags (`uint_fast32_t`).
pub type VlcKeycode = u32;

/// Unset / unmapped VLC key value (`KEY_UNSET`).
pub const KEY_UNSET: VlcKeycode = 0x0000_0000;

/// Mask covering all VLC key modifier bits (`KEY_MODIFIER`).
pub const KEY_MODIFIER_MASK: VlcKeycode = 0xFF00_0000;
/// Alt modifier bit (`KEY_MODIFIER_ALT`).
pub const KEY_MODIFIER_ALT: VlcKeycode = 0x0100_0000;
/// Shift modifier bit (`KEY_MODIFIER_SHIFT`).
pub const KEY_MODIFIER_SHIFT: VlcKeycode = 0x0200_0000;
/// Control modifier bit (`KEY_MODIFIER_CTRL`).
pub const KEY_MODIFIER_CTRL: VlcKeycode = 0x0400_0000;
/// Meta / Super modifier bit (`KEY_MODIFIER_META`).
pub const KEY_MODIFIER_META: VlcKeycode = 0x0800_0000;

/// Standard XKB modifier name for Shift (`XKB_MOD_NAME_SHIFT`).
pub const XKB_MOD_NAME_SHIFT: &str = "Shift";
/// Standard XKB modifier name for Control (`XKB_MOD_NAME_CTRL`).
pub const XKB_MOD_NAME_CTRL: &str = "Control";
/// Standard XKB modifier name for Alt (`XKB_MOD_NAME_ALT`).
pub const XKB_MOD_NAME_ALT: &str = "Mod1";
/// Standard XKB modifier name for Logo / Super (`XKB_MOD_NAME_LOGO`).
pub const XKB_MOD_NAME_LOGO: &str = "Mod4";

/// Standard XKB keysym value representing no symbol (`XKB_KEY_NoSymbol`).
pub const XKB_KEY_NO_SYMBOL: XkbKeysym = 0x0000_0000;

const VLC_KEY_BACKSPACE: VlcKeycode = 0x0000_0008;
const VLC_KEY_TAB: VlcKeycode = 0x0000_0009;
const VLC_KEY_ENTER: VlcKeycode = 0x0000_000D;
const VLC_KEY_ESC: VlcKeycode = 0x0000_001B;
const VLC_KEY_DELETE: VlcKeycode = 0x004A_0000;

const XKB_MODIFIERS: [(&str, VlcKeycode); 4] = [
    (XKB_MOD_NAME_SHIFT, KEY_MODIFIER_SHIFT),
    (XKB_MOD_NAME_CTRL, KEY_MODIFIER_CTRL),
    (XKB_MOD_NAME_ALT, KEY_MODIFIER_ALT),
    (XKB_MOD_NAME_LOGO, KEY_MODIFIER_META),
];

/// Pure-Rust representation of the forward-declared `struct xkb_state` from
/// `modules/video_output/xcb/vlc_xkb.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XkbState {
    keymap: HashMap<XkbKeycode, XkbKeysym>,
    effective_mods: HashSet<String>,
}

impl XkbState {
    /// Creates an empty `XkbState` with no key bindings or active modifiers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a hardware/XKB `keycode` to an X11/XKB `keysym`.
    pub fn bind_keycode(&mut self, keycode: XkbKeycode, keysym: XkbKeysym) {
        self.keymap.insert(keycode, keysym);
    }

    /// Removes any keysym binding for `keycode`, returning the previous keysym if any.
    pub fn unbind_keycode(&mut self, keycode: XkbKeycode) -> Option<XkbKeysym> {
        self.keymap.remove(&keycode)
    }

    /// Returns the single XKB keysym bound to `keycode`, or [`XKB_KEY_NO_SYMBOL`] if unmapped.
    pub fn key_get_one_sym(&self, keycode: XkbKeycode) -> XkbKeysym {
        self.keymap.get(&keycode).copied().unwrap_or(XKB_KEY_NO_SYMBOL)
    }

    /// Sets whether an effective XKB modifier (such as `"Shift"` or `"Control"`) is active.
    pub fn set_modifier_active(&mut self, name: impl Into<String>, active: bool) {
        let name = name.into();
        if active {
            self.effective_mods.insert(name);
        } else {
            self.effective_mods.remove(&name);
        }
    }

    /// Returns `true` if the named effective XKB modifier is currently active.
    pub fn mod_name_is_active(&self, name: &str) -> bool {
        self.effective_mods.contains(name)
    }

    /// Computes the combined VLC modifier bitmask (`KEY_MODIFIER_*`) for active XKB modifiers.
    pub fn active_modifier_mask(&self) -> VlcKeycode {
        let mut mask = 0;
        for (name, flag) in XKB_MODIFIERS {
            if self.mod_name_is_active(name) {
                mask |= flag;
            }
        }
        mask
    }

    /// Resolves `keycode` into a VLC keycode, returning [`VlcError::NotFound`] when unmapped.
    pub fn get_one(&self, keycode: XkbKeycode) -> VlcResult<VlcKeycode> {
        let vk = vlc_xkb_get_one(self, keycode);
        if vk == KEY_UNSET {
            Err(VlcError::NotFound(format!("unmapped XKB keycode {keycode}")))
        } else {
            Ok(vk)
        }
    }
}

/// Converts an X11/XKB keysym into its base VLC keycode without modifier flags.
pub const fn vlc_xkb_convert_keysym(sym: XkbKeysym) -> VlcKeycode {
    if sym == XKB_KEY_NO_SYMBOL {
        return KEY_UNSET;
    }
    // X11 Latin-1 range (0x0001..=0x00ff)
    if sym <= 0x00FF {
        return sym;
    }
    // X11 Unicode range (0x01000100..=0x0110ffff)
    if sym >= 0x0100_0100 && sym <= 0x0110_FFFF {
        return sym - 0x0100_0000;
    }
    // Core X11 control/edit keysyms
    match sym {
        0xFF08 => VLC_KEY_BACKSPACE,
        0xFF09 => VLC_KEY_TAB,
        0xFF0D => VLC_KEY_ENTER,
        0xFF1B => VLC_KEY_ESC,
        0xFFFF => VLC_KEY_DELETE,
        _ => KEY_UNSET,
    }
}

fn normalize_unicode_lowercase(vk: VlcKeycode) -> VlcKeycode {
    if vk < 0x0011_0000 {
        if let Some(ch) = char::from_u32(vk) {
            let mut lower = ch.to_lowercase();
            if let (Some(first), None) = (lower.next(), lower.next()) {
                return first as u32;
            }
        }
    }
    vk
}

/// Resolves a keycode against an [`XkbState`] into a VLC keycode with active modifier flags.
///
/// Direct Rust counterpart to `uint_fast32_t vlc_xkb_get_one(struct xkb_state *state, uint_fast32_t keycode)`
/// declared in `modules/video_output/xcb/vlc_xkb.h`.
pub fn vlc_xkb_get_one(state: &XkbState, keycode: XkbKeycode) -> VlcKeycode {
    let keysym = state.key_get_one_sym(keycode);
    let mut vk = vlc_xkb_convert_keysym(keysym);
    if vk != KEY_UNSET {
        vk = normalize_unicode_lowercase(vk);
        vk |= state.active_modifier_mask();
    }
    vk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmapped_keycode_returns_key_unset() {
        let state = XkbState::new();
        assert_eq!(vlc_xkb_get_one(&state, 42), KEY_UNSET);
        assert!(matches!(state.get_one(42), Err(VlcError::NotFound(_))));
    }

    #[test]
    fn latin1_and_unicode_keysyms_normalize_to_lowercase() {
        let mut state = XkbState::new();
        state.bind_keycode(38, b'A' as u32);
        state.bind_keycode(39, 0x0100_03A9); // X11 Unicode Greek capital Omega -> U+03A9 -> U+03C9

        assert_eq!(vlc_xkb_get_one(&state, 38), b'a' as u32);
        assert_eq!(vlc_xkb_get_one(&state, 39), 0x03C9);
    }

    #[test]
    fn modifiers_apply_to_mapped_keys_only() {
        let mut state = XkbState::new();
        state.bind_keycode(24, b'q' as u32);
        state.set_modifier_active(XKB_MOD_NAME_CTRL, true);
        state.set_modifier_active(XKB_MOD_NAME_SHIFT, true);

        assert_eq!(
            vlc_xkb_get_one(&state, 24),
            (b'q' as u32) | KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT
        );
        // Unmapped keys must remain KEY_UNSET even when modifiers are held.
        assert_eq!(vlc_xkb_get_one(&state, 99), KEY_UNSET);
    }

    #[test]
    fn core_control_keysyms_and_modifier_toggle_work() {
        let mut state = XkbState::new();
        state.bind_keycode(36, 0xFF0D); // XK_Return
        state.set_modifier_active(XKB_MOD_NAME_ALT, true);
        assert_eq!(vlc_xkb_get_one(&state, 36), VLC_KEY_ENTER | KEY_MODIFIER_ALT);

        state.set_modifier_active(XKB_MOD_NAME_ALT, false);
        state.set_modifier_active(XKB_MOD_NAME_LOGO, true);
        assert_eq!(vlc_xkb_get_one(&state, 36), VLC_KEY_ENTER | KEY_MODIFIER_META);
    }
}
