//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/coreinteraction/VLCHotkeysController.h`.
//!
//! Upstream source: `modules/gui/macosx/coreinteraction/VLCHotkeysController.h`
//! Copyright (C) 2002-2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//!          David Fuhrmann <dfuhrmann # videolan dot org>
//!          Derk-Jan Hartman <hartman # videolan dot org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// VLC key modifier bitmask constants matching `<vlc_actions.h>`.
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

/// VLC special keycode mappings for common macOS Cocoa keys.
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;
pub const KEY_DELETE: u32 = 0x004A_0000;

/// Core hotkey config names prioritized over Cocoa main-menu equivalents in
/// `performKeyEquivalent:`.
pub const ENFORCED_CORE_HOTKEYS: [&str; 7] = [
    "key-vol-up",
    "key-vol-down",
    "key-vol-mute",
    "key-prev",
    "key-next",
    "key-jump+short",
    "key-jump-short",
];

/// Cocoa `NSEventModifierFlags` subset used by `VLCHotkeysController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CocoaModifierFlags(u32);

impl CocoaModifierFlags {
    pub const NONE: Self = Self(0);
    pub const SHIFT: Self = Self(1 << 17);
    pub const CONTROL: Self = Self(1 << 18);
    pub const OPTION: Self = Self(1 << 19);
    pub const COMMAND: Self = Self(1 << 20);

    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & (Self::SHIFT.0 | Self::CONTROL.0 | Self::OPTION.0 | Self::COMMAND.0))
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Converts Cocoa modifier flags into VLC `KEY_MODIFIER_*` bits.
    pub const fn to_vlc_modifiers(self) -> u32 {
        let mut out = 0u32;
        if self.contains(Self::SHIFT) {
            out |= KEY_MODIFIER_SHIFT;
        }
        if self.contains(Self::CONTROL) {
            out |= KEY_MODIFIER_CTRL;
        }
        if self.contains(Self::OPTION) {
            out |= KEY_MODIFIER_ALT;
        }
        if self.contains(Self::COMMAND) {
            out |= KEY_MODIFIER_COMMAND;
        }
        out
    }
}

/// Pure-Rust representation of a Cocoa key `NSEvent`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsKeyEvent {
    pub characters_ignoring_modifiers: String,
    pub modifier_flags: CocoaModifierFlags,
}

impl NsKeyEvent {
    pub fn new(
        characters_ignoring_modifiers: impl Into<String>,
        modifier_flags: CocoaModifierFlags,
    ) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            modifier_flags,
        }
    }

    /// Returns the first character lowercased, mirroring
    /// `[[anEvent charactersIgnoringModifiers] lowercaseString] characterAtIndex:0`.
    pub fn first_lowercase_char(&self) -> Option<char> {
        self.characters_ignoring_modifiers
            .chars()
            .next()
            .and_then(|c| c.to_lowercase().next())
    }

    /// Returns the raw first character without case folding.
    pub fn first_raw_char(&self) -> Option<char> {
        self.characters_ignoring_modifiers.chars().next()
    }
}

/// Normalized hotkey descriptor parsed from a VLC shortcut string (e.g. `"Command+Shift+f"`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct HotkeySpec {
    pub key: String,
    pub modifiers: u32,
}

impl HotkeySpec {
    /// Parses a VLC hotkey string such as `"Ctrl+Command+f"`, `"Alt+Left"`, or `"Space"`.
    pub fn parse(spec: &str) -> VlcResult<Self> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty hotkey specification".to_string()));
        }

        let mut modifiers = CocoaModifierFlags::empty();
        let mut key_part: Option<&str> = None;

        for token in trimmed.split('+') {
            let part = token.trim();
            if part.is_empty() {
                continue;
            }
            match part.to_ascii_lowercase().as_str() {
                "shift" => modifiers = modifiers.union(CocoaModifierFlags::SHIFT),
                "ctrl" | "control" => modifiers = modifiers.union(CocoaModifierFlags::CONTROL),
                "alt" | "option" | "opt" => {
                    modifiers = modifiers.union(CocoaModifierFlags::OPTION)
                }
                "cmd" | "command" | "meta" => {
                    modifiers = modifiers.union(CocoaModifierFlags::COMMAND)
                }
                _ => key_part = Some(part),
            }
        }

        let key = key_part
            .ok_or_else(|| VlcError::InvalidArg(format!("missing key in hotkey '{spec}'")))?;

        Ok(Self {
            key: normalize_key_name(key),
            modifiers: modifiers.bits(),
        })
    }

    pub fn matches_event(&self, event: &NsKeyEvent) -> bool {
        let Some(ch) = event.first_lowercase_char() else {
            return false;
        };
        let event_key = cocoa_char_to_normalized_name(ch);
        event_key == self.key && event.modifier_flags.bits() == self.modifiers
    }
}

/// Safe Rust representation of a `vout_thread_t *` video output target.
#[derive(Debug, Clone, PartialEq)]
pub struct VoutHandle {
    pub id: u64,
    pub fullscreen: bool,
    pub variables: BTreeMap<String, VlcValue>,
    pub pressed_keys: Vec<i64>,
}

impl VoutHandle {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            fullscreen: false,
            variables: BTreeMap::new(),
            pressed_keys: Vec::new(),
        }
    }

    pub fn var_set(&mut self, name: &str, value: VlcValue) {
        if name == "key-pressed" {
            if let VlcValue::Int(code) = value {
                self.pressed_keys.push(code);
            }
        }
        self.variables.insert(name.to_string(), value);
    }

    pub fn var_get_bool(&self, name: &str) -> bool {
        match self.variables.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            _ => false,
        }
    }
}

/// Pure-Rust port of `@interface VLCHotkeysController : NSObject` declared in
/// `modules/gui/macosx/coreinteraction/VLCHotkeysController.h`.
#[derive(Debug, Clone, Default)]
pub struct VLCHotkeysController {
    fullscreen: bool,
    config_hotkeys: BTreeMap<String, HotkeySpec>,
    used_hotkeys: BTreeSet<HotkeySpec>,
    menu_equivalents: BTreeSet<HotkeySpec>,
    dispatched_intf_keys: Vec<i64>,
}

impl VLCHotkeysController {
    /// Creates a new `VLCHotkeysController`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a named VLC hotkey configuration entry (e.g. `"key-vol-up"` -> `"Command+Up"`).
    pub fn register_config_hotkey(&mut self, name: &str, spec: &str) -> VlcResult<()> {
        let parsed = HotkeySpec::parse(spec)?;
        if !name.starts_with("global-") {
            self.used_hotkeys.insert(parsed.clone());
        }
        self.config_hotkeys.insert(name.to_string(), parsed);
        Ok(())
    }

    /// Registers a Cocoa main-menu key equivalent that takes priority unless enforced by VLC.
    pub fn register_menu_equivalent(&mut self, spec: &str) -> VlcResult<()> {
        let parsed = HotkeySpec::parse(spec)?;
        self.menu_equivalents.insert(parsed);
        Ok(())
    }

    /// Returns whether fullscreen mode is currently active on the controller.
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Sets fullscreen state (mirroring `VLCPlayerController.fullscreen`).
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
    }

    /// Toggles fullscreen mode (mirroring `[playerController toggleFullscreen]`).
    pub fn toggle_fullscreen(&mut self) -> bool {
        self.fullscreen = !self.fullscreen;
        self.fullscreen
    }

    /// Returns the history of `"key-pressed"` keycodes dispatched at the interface level.
    pub fn dispatched_intf_keys(&self) -> &[i64] {
        &self.dispatched_intf_keys
    }

    /// Port of `- (BOOL)handleVideoOutputKeyDown:(id)anEvent forVideoOutput:(vout_thread_t *)p_vout;`.
    ///
    /// Handles Escape (exits fullscreen when active), macOS Lion `Ctrl+Cmd+F` fullscreen toggle,
    /// and forwards other key events with VLC modifier bits to `vout` via `"key-pressed"`.
    pub fn handle_video_output_key_down(
        &mut self,
        an_event: &NsKeyEvent,
        p_vout: Option<&mut VoutHandle>,
    ) -> bool {
        let Some(key) = an_event.first_lowercase_char() else {
            return false;
        };

        let mods = an_event.modifier_flags;

        if key == '\u{001b}' {
            if self.fullscreen {
                self.toggle_fullscreen();
                if let Some(vout) = p_vout {
                    vout.fullscreen = self.fullscreen;
                }
            }
            return true;
        }

        if key == 'f'
            && mods.contains(CocoaModifierFlags::CONTROL)
            && mods.contains(CocoaModifierFlags::COMMAND)
        {
            self.toggle_fullscreen();
            if let Some(vout) = p_vout {
                vout.fullscreen = self.fullscreen;
            }
            return true;
        }

        if let Some(vout) = p_vout {
            let vlc_key = mods.to_vlc_modifiers() | cocoa_key_to_vlc(key);
            vout.var_set("key-pressed", VlcValue::Int(i64::from(vlc_key)));
        }

        true
    }

    /// Port of `- (BOOL)performKeyEquivalent:(NSEvent *)anEvent;`.
    ///
    /// Prioritizes Cocoa menu equivalents except for VLC core enforced audio/navigation hotkeys,
    /// then checks defined VLC hotkeys and fallback Escape-to-exit-fullscreen handling.
    pub fn perform_key_equivalent(&mut self, an_event: &NsKeyEvent) -> bool {
        let is_enforced = ENFORCED_CORE_HOTKEYS
            .iter()
            .any(|key_name| self.is_event_for_key(an_event, key_name));

        if !is_enforced && self.perform_menu_key_equivalent(an_event) {
            return true;
        }

        self.has_defined_shortcut_key(an_event, is_enforced) || self.key_event(an_event)
    }

    /// Checks whether `an_event` matches the configured hotkey string for `key_name`.
    pub fn is_event_for_key(&self, an_event: &NsKeyEvent, key_name: &str) -> bool {
        self.config_hotkeys
            .get(key_name)
            .is_some_and(|spec| spec.matches_event(an_event))
    }

    fn perform_menu_key_equivalent(&self, an_event: &NsKeyEvent) -> bool {
        self.menu_equivalents
            .iter()
            .any(|spec| spec.matches_event(an_event))
    }

    fn key_event(&mut self, an_event: &NsKeyEvent) -> bool {
        if let Some('\u{001b}') = an_event.first_raw_char() {
            if self.fullscreen {
                self.toggle_fullscreen();
                return true;
            }
        }
        false
    }

    fn has_defined_shortcut_key(&mut self, an_event: &NsKeyEvent, enforced: bool) -> bool {
        let Some(key) = an_event.first_lowercase_char() else {
            return false;
        };
        let mods = an_event.modifier_flags;

        if key == 'f'
            && mods.contains(CocoaModifierFlags::CONTROL)
            && mods.contains(CocoaModifierFlags::COMMAND)
        {
            self.toggle_fullscreen();
            return true;
        }

        if !enforced && is_non_enforced_navigation_or_edit_key(key) {
            return false;
        }

        if self
            .used_hotkeys
            .iter()
            .any(|spec| spec.matches_event(an_event))
        {
            let vlc_key = mods.to_vlc_modifiers() | cocoa_key_to_vlc(key);
            self.dispatched_intf_keys.push(i64::from(vlc_key));
            return true;
        }

        false
    }
}

/// Maps a Cocoa key character (`unichar`) to a VLC keycode (`CocoaKeyToVLC`).
pub const fn cocoa_key_to_vlc(key: char) -> u32 {
    match key {
        '\u{0008}' | '\u{007f}' => KEY_BACKSPACE,
        '\t' => KEY_TAB,
        '\r' | '\n' => KEY_ENTER,
        '\u{001b}' => KEY_ESC,
        '\u{F700}' => KEY_UP,
        '\u{F701}' => KEY_DOWN,
        '\u{F702}' => KEY_LEFT,
        '\u{F703}' => KEY_RIGHT,
        '\u{F728}' => KEY_DELETE,
        _ => key as u32,
    }
}

fn is_non_enforced_navigation_or_edit_key(key: char) -> bool {
    matches!(
        key,
        '\u{0008}' | '\u{007f}' | '\r' | '\u{0003}' | '\u{F700}' | '\u{F701}' | '\u{F728}'
    )
}

fn normalize_key_name(key: &str) -> String {
    match key.to_ascii_lowercase().as_str() {
        "space" => " ".to_string(),
        "esc" | "escape" => "esc".to_string(),
        "left" => "left".to_string(),
        "right" => "right".to_string(),
        "up" => "up".to_string(),
        "down" => "down".to_string(),
        "enter" | "return" => "enter".to_string(),
        "tab" => "tab".to_string(),
        "backspace" => "backspace".to_string(),
        "delete" => "delete".to_string(),
        other => other.to_string(),
    }
}

fn cocoa_char_to_normalized_name(ch: char) -> String {
    match ch {
        '\u{001b}' => "esc".to_string(),
        '\u{F700}' => "up".to_string(),
        '\u{F701}' => "down".to_string(),
        '\u{F702}' => "left".to_string(),
        '\u{F703}' => "right".to_string(),
        '\r' | '\n' => "enter".to_string(),
        '\t' => "tab".to_string(),
        '\u{0008}' | '\u{007f}' => "backspace".to_string(),
        '\u{F728}' => "delete".to_string(),
        c => c.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_flags_map_to_vlc_modifiers() {
        let flags = CocoaModifierFlags::SHIFT
            .union(CocoaModifierFlags::CONTROL)
            .union(CocoaModifierFlags::OPTION)
            .union(CocoaModifierFlags::COMMAND);

        assert_eq!(
            flags.to_vlc_modifiers(),
            KEY_MODIFIER_SHIFT | KEY_MODIFIER_CTRL | KEY_MODIFIER_ALT | KEY_MODIFIER_COMMAND
        );
    }

    #[test]
    fn handle_video_output_key_down_dispatches_to_vout() {
        let mut controller = VLCHotkeysController::new();
        let mut vout = VoutHandle::new(1);

        let event = NsKeyEvent::new("P", CocoaModifierFlags::SHIFT);
        assert!(controller.handle_video_output_key_down(&event, Some(&mut vout)));

        let expected = i64::from(KEY_MODIFIER_SHIFT | ('p' as u32));
        assert_eq!(vout.pressed_keys, vec![expected]);
        assert_eq!(vout.variables.get("key-pressed"), Some(&VlcValue::Int(expected)));

        let empty = NsKeyEvent::new("", CocoaModifierFlags::NONE);
        assert!(!controller.handle_video_output_key_down(&empty, Some(&mut vout)));
    }

    #[test]
    fn handle_video_output_key_down_escape_and_ctrl_cmd_f_toggle_fullscreen() {
        let mut controller = VLCHotkeysController::new();
        let mut vout = VoutHandle::new(7);

        let ctrl_cmd_f = NsKeyEvent::new(
            "f",
            CocoaModifierFlags::CONTROL.union(CocoaModifierFlags::COMMAND),
        );
        assert!(controller.handle_video_output_key_down(&ctrl_cmd_f, Some(&mut vout)));
        assert!(controller.is_fullscreen());
        assert!(vout.fullscreen);
        assert!(vout.pressed_keys.is_empty());

        let esc = NsKeyEvent::new("\u{001b}", CocoaModifierFlags::NONE);
        assert!(controller.handle_video_output_key_down(&esc, Some(&mut vout)));
        assert!(!controller.is_fullscreen());
        assert!(!vout.fullscreen);
    }

    #[test]
    fn perform_key_equivalent_respects_menu_priority_and_enforced_hotkeys() {
        let mut controller = VLCHotkeysController::new();
        controller
            .register_menu_equivalent("Command+m")
            .expect("valid menu shortcut");
        controller
            .register_config_hotkey("key-vol-up", "Command+Up")
            .expect("valid enforced shortcut");
        controller
            .register_menu_equivalent("Command+Up")
            .expect("valid menu conflict");

        // Non-enforced shortcut goes to Cocoa menu first without dispatching to VLC intf.
        let menu_event = NsKeyEvent::new("m", CocoaModifierFlags::COMMAND);
        assert!(controller.perform_key_equivalent(&menu_event));
        assert!(controller.dispatched_intf_keys().is_empty());

        // Enforced core hotkey ("key-vol-up") bypasses menu priority and dispatches to VLC.
        let vol_up_event = NsKeyEvent::new("\u{F700}", CocoaModifierFlags::COMMAND);
        assert!(controller.perform_key_equivalent(&vol_up_event));
        assert_eq!(
            controller.dispatched_intf_keys(),
            &[i64::from(KEY_MODIFIER_COMMAND | KEY_UP)]
        );
    }
}
