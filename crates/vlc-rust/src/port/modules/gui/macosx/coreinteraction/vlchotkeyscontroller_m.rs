//! Pure-Rust port of `modules/gui/macosx/coreinteraction/VLCHotkeysController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2003-2019 VLC authors and VideoLAN
//!
//! Upstream authors:
//! - Felix Paul Kühne `<fkuehne # videolan dot org>`
//! - David Fuhrmann `<dfuhrmann # videolan dot org>`
//! - Derk-Jan Hartman `<hartman # videolan dot org>`
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later / LGPL-2.1-or-later provenance for
//! associated VLC core headers).

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// VLC key & modifier constants (`include/vlc_actions.h`, `include/vlc_plugin.h`)
// ---------------------------------------------------------------------------

/// Configuration item type for hotkey bindings (`CONFIG_ITEM_KEY`).
pub const CONFIG_ITEM_KEY: u8 = (4 << 5) | 0x02;

pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;

pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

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

// ---------------------------------------------------------------------------
// Cocoa `NSEventModifierFlags` and AppKit `unichar` constants
// ---------------------------------------------------------------------------

pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;

pub const NS_ENTER_CHARACTER: u16 = 0x0003;
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
pub const NS_TAB_CHARACTER: u16 = 0x0009;
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
pub const NS_ESCAPE_CHARACTER: u16 = 0x001B;
pub const NS_DELETE_CHARACTER: u16 = 0x007F;

pub const NS_UP_ARROW_FUNCTION_KEY: u16 = 0xF700;
pub const NS_DOWN_ARROW_FUNCTION_KEY: u16 = 0xF701;
pub const NS_LEFT_ARROW_FUNCTION_KEY: u16 = 0xF702;
pub const NS_RIGHT_ARROW_FUNCTION_KEY: u16 = 0xF703;
pub const NS_F1_FUNCTION_KEY: u16 = 0xF704;
pub const NS_F2_FUNCTION_KEY: u16 = 0xF705;
pub const NS_F3_FUNCTION_KEY: u16 = 0xF706;
pub const NS_F4_FUNCTION_KEY: u16 = 0xF707;
pub const NS_F5_FUNCTION_KEY: u16 = 0xF708;
pub const NS_F6_FUNCTION_KEY: u16 = 0xF709;
pub const NS_F7_FUNCTION_KEY: u16 = 0xF70A;
pub const NS_F8_FUNCTION_KEY: u16 = 0xF70B;
pub const NS_F9_FUNCTION_KEY: u16 = 0xF70C;
pub const NS_F10_FUNCTION_KEY: u16 = 0xF70D;
pub const NS_F11_FUNCTION_KEY: u16 = 0xF70E;
pub const NS_F12_FUNCTION_KEY: u16 = 0xF70F;
pub const NS_INSERT_FUNCTION_KEY: u16 = 0xF727;
pub const NS_DELETE_FUNCTION_KEY: u16 = 0xF728;
pub const NS_HOME_FUNCTION_KEY: u16 = 0xF729;
pub const NS_END_FUNCTION_KEY: u16 = 0xF72B;
pub const NS_PAGE_UP_FUNCTION_KEY: u16 = 0xF72C;
pub const NS_PAGE_DOWN_FUNCTION_KEY: u16 = 0xF72D;
pub const NS_MENU_FUNCTION_KEY: u16 = 0xF735;
pub const NS_DELETE_CHAR_FUNCTION_KEY: u16 = 0xF73E;

/// Hotkey configuration options prioritized over Cocoa main-menu equivalents in
/// `performKeyEquivalent:`.
pub const ENFORCED_CORE_HOTKEY_NAMES: [&str; 7] = [
    "key-vol-up",
    "key-vol-down",
    "key-vol-mute",
    "key-prev",
    "key-next",
    "key-jump+short",
    "key-jump-short",
];

/// Bitmask wrapper representing Cocoa `NSEventModifierFlags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CocoaModifierFlags(pub u32);

impl CocoaModifierFlags {
    pub const EMPTY: Self = Self(0);
    pub const SHIFT: Self = Self(NS_EVENT_MODIFIER_FLAG_SHIFT);
    pub const CONTROL: Self = Self(NS_EVENT_MODIFIER_FLAG_CONTROL);
    pub const OPTION: Self = Self(NS_EVENT_MODIFIER_FLAG_OPTION);
    pub const COMMAND: Self = Self(NS_EVENT_MODIFIER_FLAG_COMMAND);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Converts Cocoa modifier flags to VLC `KEY_MODIFIER_*` bits.
    pub const fn to_vlc_modifiers(self) -> u32 {
        let mut mask = 0u32;
        if self.contains(Self::SHIFT) {
            mask |= KEY_MODIFIER_SHIFT;
        }
        if self.contains(Self::CONTROL) {
            mask |= KEY_MODIFIER_CTRL;
        }
        if self.contains(Self::OPTION) {
            mask |= KEY_MODIFIER_ALT;
        }
        if self.contains(Self::COMMAND) {
            mask |= KEY_MODIFIER_COMMAND;
        }
        mask
    }

    /// Checks whether the 4 standard Cocoa hotkey modifiers match `other`.
    pub const fn matches_hotkey_modifiers(self, other: Self) -> bool {
        (self.0 & NS_EVENT_MODIFIER_FLAG_SHIFT) == (other.0 & NS_EVENT_MODIFIER_FLAG_SHIFT)
            && (self.0 & NS_EVENT_MODIFIER_FLAG_CONTROL)
                == (other.0 & NS_EVENT_MODIFIER_FLAG_CONTROL)
            && (self.0 & NS_EVENT_MODIFIER_FLAG_OPTION)
                == (other.0 & NS_EVENT_MODIFIER_FLAG_OPTION)
            && (self.0 & NS_EVENT_MODIFIER_FLAG_COMMAND)
                == (other.0 & NS_EVENT_MODIFIER_FLAG_COMMAND)
    }
}

/// Representation of a Cocoa `NSEvent` keyboard event for hotkey dispatch.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CocoaKeyEvent {
    pub characters_ignoring_modifiers: String,
    pub modifier_flags: CocoaModifierFlags,
}

impl CocoaKeyEvent {
    pub fn new(
        characters_ignoring_modifiers: impl Into<String>,
        modifier_flags: CocoaModifierFlags,
    ) -> Self {
        Self {
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            modifier_flags,
        }
    }
}

/// Representation of an entry in `module_config_t` for hotkey enumeration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ModuleConfigItem {
    pub item_type: u8,
    pub name: String,
    pub text: Option<String>,
    pub value: Option<String>,
}

// ---------------------------------------------------------------------------
// Cocoa <-> VLC key/modifier conversion helpers (`NSString+Helpers.m`)
// ---------------------------------------------------------------------------

const NSKEYS_TO_VLCKEYS: &[(u16, u32)] = &[
    (NS_UP_ARROW_FUNCTION_KEY, KEY_UP),
    (NS_DOWN_ARROW_FUNCTION_KEY, KEY_DOWN),
    (NS_LEFT_ARROW_FUNCTION_KEY, KEY_LEFT),
    (NS_RIGHT_ARROW_FUNCTION_KEY, KEY_RIGHT),
    (NS_F1_FUNCTION_KEY, KEY_F1),
    (NS_F2_FUNCTION_KEY, KEY_F2),
    (NS_F3_FUNCTION_KEY, KEY_F3),
    (NS_F4_FUNCTION_KEY, KEY_F4),
    (NS_F5_FUNCTION_KEY, KEY_F5),
    (NS_F6_FUNCTION_KEY, KEY_F6),
    (NS_F7_FUNCTION_KEY, KEY_F7),
    (NS_F8_FUNCTION_KEY, KEY_F8),
    (NS_F9_FUNCTION_KEY, KEY_F9),
    (NS_F10_FUNCTION_KEY, KEY_F10),
    (NS_F11_FUNCTION_KEY, KEY_F11),
    (NS_F12_FUNCTION_KEY, KEY_F12),
    (NS_INSERT_FUNCTION_KEY, KEY_INSERT),
    (NS_HOME_FUNCTION_KEY, KEY_HOME),
    (NS_END_FUNCTION_KEY, KEY_END),
    (NS_PAGE_UP_FUNCTION_KEY, KEY_PAGEUP),
    (NS_PAGE_DOWN_FUNCTION_KEY, KEY_PAGEDOWN),
    (NS_MENU_FUNCTION_KEY, KEY_MENU),
    (NS_TAB_CHARACTER, KEY_TAB),
    (NS_CARRIAGE_RETURN_CHARACTER, KEY_ENTER),
    (NS_ENTER_CHARACTER, KEY_ENTER),
    (NS_BACKSPACE_CHARACTER, KEY_BACKSPACE),
    (NS_DELETE_CHARACTER, KEY_DELETE),
];

/// Converts the first UTF-16 code unit of a Cocoa key string to VLC's integer
/// keycode representation (`CocoaKeyToVLC`).
pub fn cocoa_key_to_vlc(key: u16) -> u32 {
    for &(ns_key, vlc_key) in NSKEYS_TO_VLCKEYS {
        if ns_key == key {
            return vlc_key;
        }
    }
    u32::from(key)
}

/// Parses modifier names (`Command`, `Alt`, `Shift`, `Ctrl`) from a VLC hotkey
/// config string into Cocoa modifier flags (`VLCModifiersToCocoa`).
pub fn vlc_modifiers_to_cocoa(hotkey: Option<&str>) -> CocoaModifierFlags {
    let Some(s) = hotkey else {
        return CocoaModifierFlags::EMPTY;
    };
    let mut flags = 0u32;
    if s.contains("Command") {
        flags |= NS_EVENT_MODIFIER_FLAG_COMMAND;
    }
    if s.contains("Alt") {
        flags |= NS_EVENT_MODIFIER_FLAG_OPTION;
    }
    if s.contains("Shift") {
        flags |= NS_EVENT_MODIFIER_FLAG_SHIFT;
    }
    if s.contains("Ctrl") {
        flags |= NS_EVENT_MODIFIER_FLAG_CONTROL;
    }
    CocoaModifierFlags(flags)
}

fn single_utf16_string(code_unit: u16) -> String {
    char::from_u32(u32::from(code_unit))
        .map(|c| c.to_string())
        .unwrap_or_default()
}

/// Converts a VLC hotkey string (e.g. `"Command+Shift+Left"` or `"+"`) to the
/// Cocoa `keyEquivalent` character string (`VLCKeyToString`).
pub fn vlc_key_to_string(hotkey: Option<&str>) -> String {
    let Some(raw) = hotkey else {
        return String::new();
    };
    let mut s = raw.to_string();

    if !s.is_empty() {
        let ends_with_plus = s.ends_with('+');
        s = s.replace('+', "");
        if ends_with_plus {
            s.push('+');
        }

        let ends_with_minus = s.ends_with('-');
        s = s.replace('-', "");
        if ends_with_minus {
            s.push('-');
        }

        s = s.replace("Command", "");
        s = s.replace("Alt", "");
        s = s.replace("Shift", "");
        s = s.replace("Ctrl", "");
    }

    if s.encode_utf16().count() > 1 {
        let named_keys: &[(&str, u16)] = &[
            ("Page Up", NS_PAGE_UP_FUNCTION_KEY),
            ("Page Down", NS_PAGE_DOWN_FUNCTION_KEY),
            ("Up", NS_UP_ARROW_FUNCTION_KEY),
            ("Down", NS_DOWN_ARROW_FUNCTION_KEY),
            ("Right", NS_RIGHT_ARROW_FUNCTION_KEY),
            ("Left", NS_LEFT_ARROW_FUNCTION_KEY),
            ("Enter", NS_ENTER_CHARACTER),
            ("Insert", NS_INSERT_FUNCTION_KEY),
            ("Home", NS_HOME_FUNCTION_KEY),
            ("End", NS_END_FUNCTION_KEY),
            ("Menu", NS_MENU_FUNCTION_KEY),
            ("Tab", NS_TAB_CHARACTER),
            ("Backspace", NS_BACKSPACE_CHARACTER),
            ("Delete", NS_DELETE_CHARACTER),
            ("F12", NS_F12_FUNCTION_KEY),
            ("F11", NS_F11_FUNCTION_KEY),
            ("F10", NS_F10_FUNCTION_KEY),
            ("F9", NS_F9_FUNCTION_KEY),
            ("F8", NS_F8_FUNCTION_KEY),
            ("F7", NS_F7_FUNCTION_KEY),
            ("F6", NS_F6_FUNCTION_KEY),
            ("F5", NS_F5_FUNCTION_KEY),
            ("F4", NS_F4_FUNCTION_KEY),
            ("F3", NS_F3_FUNCTION_KEY),
            ("F2", NS_F2_FUNCTION_KEY),
            ("F1", NS_F1_FUNCTION_KEY),
        ];
        for &(name, code_unit) in named_keys {
            if s.contains(name) {
                return single_utf16_string(code_unit);
            }
        }
        if s.contains("Space") {
            return " ".to_string();
        }
    }

    s
}

// ---------------------------------------------------------------------------
// Host bridge trait & in-memory host state
// ---------------------------------------------------------------------------

/// Host abstraction bridging `VLCHotkeysController` to VLC core config,
/// player controller, vout objects, interface object, and Cocoa main menu.
pub trait HotkeysHost {
    /// Returns the main module's configuration items (`module_get_main` + `module_config_get`).
    fn main_module_config(&self) -> VlcResult<Vec<ModuleConfigItem>>;

    /// Reads a string config option (`config_GetPsz`).
    fn config_get_psz(&self, name: &str) -> Option<String>;

    /// Returns whether `getIntf()` is non-null.
    fn has_intf(&self) -> bool;

    /// Sets an integer variable on the interface object (`var_SetInteger(vlc_object_instance(p_intf), ...)`).
    fn set_intf_var_integer(&mut self, name: &str, value: i64);

    /// Returns whether `playerController.fullscreen` is currently active.
    fn is_player_fullscreen(&self) -> bool;

    /// Toggles fullscreen on `playerController` (`[playerController toggleFullscreen]`).
    fn toggle_fullscreen(&mut self);

    /// Sets a variable on a specific video output (`var_Set(vlc_object_instance(p_vout), ...)`).
    fn set_vout_var(&mut self, vout_id: u64, name: &str, value: VlcValue);

    /// Acquires `playerController.mainVideoOutputThread` (matching `vout_Release` via `release_vout`).
    fn acquire_main_vout(&mut self) -> Option<u64>;

    /// Releases a previously acquired video output reference (`vout_Release`).
    fn release_vout(&mut self, vout_id: u64);

    /// Reads a boolean variable on a video output (`var_GetBool(p_vout, ...)`).
    fn vout_get_bool(&self, vout_id: u64, name: &str) -> bool;

    /// Dispatches `[[NSApp mainMenu] performKeyEquivalent:anEvent]`.
    fn main_menu_perform_key_equivalent(&mut self, event: &CocoaKeyEvent) -> bool;

    /// Logs a debug message (`msg_Dbg(getIntf(), ...)`).
    fn log_dbg(&mut self, message: &str);
}

/// Deterministic in-memory `HotkeysHost` implementation for standalone use and testing.
#[derive(Debug, Clone, Default)]
pub struct MemoryHotkeysHost {
    pub has_main_module: bool,
    pub main_config: Vec<ModuleConfigItem>,
    pub config_strings: HashMap<String, String>,
    pub has_intf_obj: bool,
    pub intf_vars: BTreeMap<String, i64>,
    pub player_fullscreen: bool,
    pub fullscreen_toggles: usize,
    pub main_vout_id: Option<u64>,
    pub vout_vars: HashMap<(u64, String), VlcValue>,
    pub vout_refcounts: HashMap<u64, usize>,
    pub main_menu_handled_keys: Vec<String>,
    pub menu_activations: usize,
    pub debug_logs: Vec<String>,
}

impl MemoryHotkeysHost {
    pub fn new() -> Self {
        Self {
            has_main_module: true,
            has_intf_obj: true,
            ..Self::default()
        }
    }
}

impl HotkeysHost for MemoryHotkeysHost {
    fn main_module_config(&self) -> VlcResult<Vec<ModuleConfigItem>> {
        if !self.has_main_module {
            return Err(VlcError::NoObj);
        }
        Ok(self.main_config.clone())
    }

    fn config_get_psz(&self, name: &str) -> Option<String> {
        self.config_strings.get(name).cloned()
    }

    fn has_intf(&self) -> bool {
        self.has_intf_obj
    }

    fn set_intf_var_integer(&mut self, name: &str, value: i64) {
        self.intf_vars.insert(name.to_string(), value);
    }

    fn is_player_fullscreen(&self) -> bool {
        self.player_fullscreen
    }

    fn toggle_fullscreen(&mut self) {
        self.player_fullscreen = !self.player_fullscreen;
        self.fullscreen_toggles += 1;
        if let Some(vout_id) = self.main_vout_id {
            self.vout_vars.insert(
                (vout_id, "fullscreen".to_string()),
                VlcValue::Bool(self.player_fullscreen),
            );
        }
    }

    fn set_vout_var(&mut self, vout_id: u64, name: &str, value: VlcValue) {
        self.vout_vars.insert((vout_id, name.to_string()), value);
    }

    fn acquire_main_vout(&mut self) -> Option<u64> {
        let id = self.main_vout_id?;
        *self.vout_refcounts.entry(id).or_insert(0) += 1;
        Some(id)
    }

    fn release_vout(&mut self, vout_id: u64) {
        if let Some(count) = self.vout_refcounts.get_mut(&vout_id) {
            *count = count.saturating_sub(1);
        }
    }

    fn vout_get_bool(&self, vout_id: u64, name: &str) -> bool {
        matches!(
            self.vout_vars.get(&(vout_id, name.to_string())),
            Some(VlcValue::Bool(true))
        )
    }

    fn main_menu_perform_key_equivalent(&mut self, event: &CocoaKeyEvent) -> bool {
        let lower = event.characters_ignoring_modifiers.to_lowercase();
        if self.main_menu_handled_keys.iter().any(|k| k == &lower) {
            self.menu_activations += 1;
            true
        } else {
            false
        }
    }

    fn log_dbg(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }
}

// ---------------------------------------------------------------------------
// `VLCHotkeysController`
// ---------------------------------------------------------------------------

/// Pure-Rust port of macOS `VLCHotkeysController`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHotkeysController {
    used_hotkeys: Vec<String>,
}

impl VlcHotkeysController {
    /// Initializes a new controller and populates `used_hotkeys` from the host's
    /// main module configuration.
    pub fn try_new(host: &dyn HotkeysHost) -> VlcResult<Self> {
        let mut controller = Self::default();
        controller.try_update_currently_used_hotkeys(host)?;
        Ok(controller)
    }

    /// Initializes a new controller, populating `used_hotkeys` when the main
    /// module is available.
    pub fn new(host: &dyn HotkeysHost) -> Self {
        let mut controller = Self::default();
        controller.update_currently_used_hotkeys(host);
        controller
    }

    /// Returns the currently registered non-global hotkey strings.
    pub fn used_hotkeys(&self) -> &[String] {
        &self.used_hotkeys
    }

    /// Refreshes the cached list of non-global hotkey values from the main module
    /// configuration (`updateCurrentlyUsedHotkeys`).
    pub fn try_update_currently_used_hotkeys(&mut self, host: &dyn HotkeysHost) -> VlcResult<()> {
        let items = host.main_module_config()?;
        let mut collected = Vec::new();
        for item in items {
            let has_text = item.text.as_deref().is_some_and(|t| !t.is_empty());
            if item.item_type == CONFIG_ITEM_KEY
                && !item.name.starts_with("global-")
                && has_text
            {
                if let Some(val) = item.value {
                    collected.push(val);
                }
            }
        }
        self.used_hotkeys = collected;
        Ok(())
    }

    /// Refreshes the cached list of non-global hotkey values from the main module
    /// configuration (`updateCurrentlyUsedHotkeys`), leaving the list unchanged on error.
    pub fn update_currently_used_hotkeys(&mut self, host: &dyn HotkeysHost) {
        let _ = self.try_update_currently_used_hotkeys(host);
    }

    /// Handles a key-down event targeted at a video output (`handleVideoOutputKeyDown:forVideoOutput:`).
    pub fn handle_video_output_key_down(
        &self,
        event: &CocoaKeyEvent,
        vout_id: Option<u64>,
        host: &mut dyn HotkeysHost,
    ) -> bool {
        let mods = event.modifier_flags;
        let mut val_int = mods.to_vlc_modifiers();

        let lower = event.characters_ignoring_modifiers.to_lowercase();
        if let Some(key) = lower.encode_utf16().next() {
            if key != 0 {
                // Escape should always get you out of fullscreen.
                if key == NS_ESCAPE_CHARACTER {
                    if host.is_player_fullscreen() {
                        host.toggle_fullscreen();
                    }
                } else if key == ('f' as u16)
                    && mods.contains(CocoaModifierFlags::CONTROL)
                    && mods.contains(CocoaModifierFlags::COMMAND)
                {
                    // Handle Lion's default key combo for fullscreen-toggle in addition to VLC hotkeys.
                    host.toggle_fullscreen();
                } else if let Some(vout) = vout_id {
                    val_int |= cocoa_key_to_vlc(key);
                    host.set_vout_var(vout, "key-pressed", VlcValue::Int(i64::from(val_int)));
                } else {
                    host.log_dbg("could not send keyevent to VLC core");
                }
                return true;
            }
        }

        false
    }

    /// Dispatches a Cocoa key equivalent (`performKeyEquivalent:`).
    pub fn perform_key_equivalent(
        &self,
        event: &CocoaKeyEvent,
        host: &mut dyn HotkeysHost,
    ) -> bool {
        let is_enforced_core_key = ENFORCED_CORE_HOTKEY_NAMES
            .iter()
            .any(|key_name| self.is_event_for_key(event, key_name, host));

        let enforced = if !is_enforced_core_key {
            if host.main_menu_perform_key_equivalent(event) {
                return true;
            }
            false
        } else {
            true
        };

        self.has_defined_shortcut_key(event, enforced, host) || self.key_event(event, host)
    }

    /// Checks whether `event` matches the configured hotkey string for `key_name` (`isEvent:forKey:`).
    pub fn is_event_for_key(
        &self,
        event: &CocoaKeyEvent,
        key_name: &str,
        host: &dyn HotkeysHost,
    ) -> bool {
        let key = host.config_get_psz(key_name);
        let key_modifiers = vlc_modifiers_to_cocoa(key.as_deref());
        let vlc_key_string = vlc_key_to_string(key.as_deref());

        let chars = &event.characters_ignoring_modifiers;
        if chars.is_empty() {
            return false;
        }

        chars.to_lowercase() == vlc_key_string
            && key_modifiers.matches_hotkey_modifiers(event.modifier_flags)
    }

    /// Fallback key handler for Escape exiting vout fullscreen (`keyEvent:`).
    pub fn key_event(&self, event: &CocoaKeyEvent, host: &mut dyn HotkeysHost) -> bool {
        let mut event_handled = false;
        if let Some(key) = event.characters_ignoring_modifiers.encode_utf16().next() {
            if key != 0 {
                if let Some(vout_id) = host.acquire_main_vout() {
                    if key == NS_ESCAPE_CHARACTER && host.vout_get_bool(vout_id, "fullscreen") {
                        host.toggle_fullscreen();
                        event_handled = true;
                    }
                    host.release_vout(vout_id);
                }
            }
        }
        event_handled
    }

    /// Checks whether `event` matches one of the active non-global VLC hotkeys
    /// (or Cmd+Ctrl+F) and forwards it to `p_intf` `"key-pressed"` (`hasDefinedShortcutKey:force:`).
    pub fn has_defined_shortcut_key(
        &self,
        event: &CocoaKeyEvent,
        enforced: bool,
        host: &mut dyn HotkeysHost,
    ) -> bool {
        if !host.has_intf() {
            return false;
        }

        let pressed_modifiers = event.modifier_flags;
        let mut val_int = pressed_modifiers.to_vlc_modifiers();

        let lower = event.characters_ignoring_modifiers.to_lowercase();
        let Some(key) = lower.encode_utf16().next() else {
            return false;
        };

        // Handle Lion's default key combo for fullscreen-toggle in addition to VLC hotkeys.
        if key == ('f' as u16)
            && pressed_modifiers.contains(CocoaModifierFlags::CONTROL)
            && pressed_modifiers.contains(CocoaModifierFlags::COMMAND)
        {
            host.toggle_fullscreen();
            return true;
        }

        if !enforced {
            match key {
                NS_DELETE_CHARACTER
                | NS_DELETE_FUNCTION_KEY
                | NS_DELETE_CHAR_FUNCTION_KEY
                | NS_BACKSPACE_CHARACTER
                | NS_UP_ARROW_FUNCTION_KEY
                | NS_DOWN_ARROW_FUNCTION_KEY
                | NS_ENTER_CHARACTER
                | NS_CARRIAGE_RETURN_CHARACTER => return false,
                _ => {}
            }
        }

        val_int |= cocoa_key_to_vlc(key);

        let mut found_key = false;
        for hotkey in &self.used_hotkeys {
            let key_modifiers = vlc_modifiers_to_cocoa(Some(hotkey.as_str()));
            if lower == vlc_key_to_string(Some(hotkey.as_str()))
                && key_modifiers.matches_hotkey_modifiers(pressed_modifiers)
            {
                found_key = true;
                break;
            }
        }

        if found_key {
            host.set_intf_var_integer("key-pressed", i64::from(val_int));
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_host() -> MemoryHotkeysHost {
        let mut host = MemoryHotkeysHost::new();
        host.main_vout_id = Some(42);
        host.main_config = vec![
            ModuleConfigItem {
                item_type: CONFIG_ITEM_KEY,
                name: "key-play-pause".to_string(),
                text: Some("Play/Pause".to_string()),
                value: Some("Space".to_string()),
            },
            ModuleConfigItem {
                item_type: CONFIG_ITEM_KEY,
                name: "key-vol-up".to_string(),
                text: Some("Volume Up".to_string()),
                value: Some("Command+Up".to_string()),
            },
            ModuleConfigItem {
                item_type: CONFIG_ITEM_KEY,
                name: "global-key-play-pause".to_string(),
                text: Some("Global Play/Pause".to_string()),
                value: Some("Command+Shift+p".to_string()),
            },
            ModuleConfigItem {
                item_type: CONFIG_ITEM_KEY,
                name: "key-empty-text".to_string(),
                text: Some(String::new()),
                value: Some("x".to_string()),
            },
            ModuleConfigItem {
                item_type: 0x40, // CONFIG_ITEM_INTEGER, not a key
                name: "some-int".to_string(),
                text: Some("Integer".to_string()),
                value: Some("10".to_string()),
            },
        ];
        host.config_strings
            .insert("key-vol-up".to_string(), "Command+Up".to_string());
        host
    }

    #[test]
    fn filters_main_module_hotkeys_excluding_global_and_empty_text() {
        let host = sample_host();
        let ctrl = VlcHotkeysController::try_new(&host).expect("main module present");
        assert_eq!(ctrl.used_hotkeys(), &["Space", "Command+Up"]);

        let mut missing_host = host;
        missing_host.has_main_module = false;
        assert_eq!(
            VlcHotkeysController::try_new(&missing_host),
            Err(VlcError::NoObj)
        );
    }

    #[test]
    fn cocoa_key_and_modifier_conversions_match_vlc_actions() {
        assert_eq!(cocoa_key_to_vlc(NS_UP_ARROW_FUNCTION_KEY), KEY_UP);
        assert_eq!(cocoa_key_to_vlc(NS_F12_FUNCTION_KEY), KEY_F12);
        assert_eq!(cocoa_key_to_vlc('a' as u16), 'a' as u32);

        let mods = vlc_modifiers_to_cocoa(Some("Command+Shift+Alt+Ctrl+Up"));
        assert!(mods.contains(CocoaModifierFlags::COMMAND));
        assert!(mods.contains(CocoaModifierFlags::SHIFT));
        assert!(mods.contains(CocoaModifierFlags::OPTION));
        assert!(mods.contains(CocoaModifierFlags::CONTROL));
        assert_eq!(
            mods.to_vlc_modifiers(),
            KEY_MODIFIER_COMMAND | KEY_MODIFIER_SHIFT | KEY_MODIFIER_ALT | KEY_MODIFIER_CTRL
        );

        assert_eq!(vlc_key_to_string(Some("Command+Up")), "\u{F700}");
        assert_eq!(vlc_key_to_string(Some("Command++")), "+");
        assert_eq!(vlc_key_to_string(Some("Shift+-")), "-");
        assert_eq!(vlc_key_to_string(Some("Space")), " ");
        assert_eq!(vlc_key_to_string(None), "");
    }

    #[test]
    fn perform_key_equivalent_enforces_volume_over_menu_and_blocks_unenforced_nav_keys() {
        let mut host = sample_host();
        let up_char = single_utf16_string(NS_UP_ARROW_FUNCTION_KEY);
        host.main_menu_handled_keys.push(up_char.to_lowercase());
        host.main_menu_handled_keys.push("q".to_string());

        let ctrl = VlcHotkeysController::new(&host);

        // Enforced hotkey (`key-vol-up` = Command+Up) bypasses main menu and sets intf `key-pressed`.
        let vol_up_event = CocoaKeyEvent::new(up_char.clone(), CocoaModifierFlags::COMMAND);
        assert!(ctrl.perform_key_equivalent(&vol_up_event, &mut host));
        assert_eq!(host.menu_activations, 0);
        assert_eq!(
            host.intf_vars.get("key-pressed").copied(),
            Some(i64::from(KEY_MODIFIER_COMMAND | KEY_UP))
        );

        // Non-enforced key handled by main menu delegates to main menu.
        let quit_event = CocoaKeyEvent::new("Q", CocoaModifierFlags::COMMAND);
        assert!(ctrl.perform_key_equivalent(&quit_event, &mut host));
        assert_eq!(host.menu_activations, 1);

        // Unenforced Up arrow without Command is rejected by `has_defined_shortcut_key`.
        let bare_up = CocoaKeyEvent::new(up_char, CocoaModifierFlags::EMPTY);
        assert!(!ctrl.has_defined_shortcut_key(&bare_up, false, &mut host));
    }

    #[test]
    fn handle_video_output_key_down_and_escape_fullscreen_lifecycle() {
        let mut host = sample_host();
        let ctrl = VlcHotkeysController::new(&host);

        // Ctrl+Cmd+F toggles fullscreen.
        let lion_fs = CocoaKeyEvent::new(
            "F",
            CocoaModifierFlags::CONTROL.union(CocoaModifierFlags::COMMAND),
        );
        assert!(ctrl.handle_video_output_key_down(&lion_fs, Some(42), &mut host));
        assert!(host.player_fullscreen);
        assert_eq!(host.fullscreen_toggles, 1);

        // Escape in `key_event` exits fullscreen and releases vout reference.
        let esc = CocoaKeyEvent::new("\u{001B}", CocoaModifierFlags::EMPTY);
        assert!(ctrl.key_event(&esc, &mut host));
        assert!(!host.player_fullscreen);
        assert_eq!(host.vout_refcounts.get(&42).copied(), Some(0));

        // Regular key with vout dispatches `key-pressed`; without vout logs debug message.
        let space = CocoaKeyEvent::new(" ", CocoaModifierFlags::SHIFT);
        assert!(ctrl.handle_video_output_key_down(&space, Some(42), &mut host));
        assert_eq!(
            host.vout_vars.get(&(42, "key-pressed".to_string())),
            Some(&VlcValue::Int(i64::from(KEY_MODIFIER_SHIFT | (' ' as u32))))
        );

        assert!(ctrl.handle_video_output_key_down(&space, None, &mut host));
        assert_eq!(
            host.debug_logs.last().map(String::as_str),
            Some("could not send keyevent to VLC core")
        );
    }
}
