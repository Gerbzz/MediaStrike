//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCHotkeyChangeWindow.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCHotkeyChangeWindow.m`
//! - Copyright (C) 2008-2014 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne `<fkuehne at videolan dot org>`
//! - License: GPL-2.0-or-later (and compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later codebase)

use std::cell::RefCell;
use std::rc::{Rc, Weak};

#[allow(unused_imports)]
use crate::prelude::*;

/// AppKit `NSEventModifierFlagShift` (`1 << 17`).
pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u64 = 1 << 17;
/// AppKit `NSEventModifierFlagControl` (`1 << 18`).
pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u64 = 1 << 18;
/// AppKit `NSEventModifierFlagOption` (`1 << 19`).
pub const NS_EVENT_MODIFIER_FLAG_OPTION: u64 = 1 << 19;
/// AppKit `NSEventModifierFlagCommand` (`1 << 20`).
pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u64 = 1 << 20;

/// AppKit function and control key UTF-16 code units (`unichar`).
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
pub const NS_HOME_FUNCTION_KEY: u16 = 0xF729;
pub const NS_END_FUNCTION_KEY: u16 = 0xF72B;
pub const NS_PAGE_UP_FUNCTION_KEY: u16 = 0xF72C;
pub const NS_PAGE_DOWN_FUNCTION_KEY: u16 = 0xF72D;
pub const NS_MENU_FUNCTION_KEY: u16 = 0xF735;

pub const NS_ENTER_CHARACTER: u16 = 0x0003;
pub const NS_BACKSPACE_CHARACTER: u16 = 0x0008;
pub const NS_TAB_CHARACTER: u16 = 0x0009;
pub const NS_CARRIAGE_RETURN_CHARACTER: u16 = 0x000D;
pub const NS_ESCAPE_CHARACTER: u16 = 0x001B;
pub const NS_SPACE_CHARACTER: u16 = b' ' as u16;
pub const NS_DELETE_CHARACTER: u16 = 0x007F;

/// Delegate protocol mirroring `@protocol VLCHotkeyChangeWindowDelegate`.
pub trait VlcHotkeyChangeWindowDelegate {
    /// Called when a key equivalent is captured and formatted as a VLC hotkey string.
    fn change_hotkey_to(&mut self, key: &str) -> bool;
}

/// Pure-Rust representation of the relevant key-event fields from Cocoa `NSEvent`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HotkeyKeyEvent {
    pub characters: String,
    pub characters_ignoring_modifiers: String,
    pub modifier_flags: u64,
}

impl HotkeyKeyEvent {
    /// Creates a new key event with explicit `characters`, `characters_ignoring_modifiers`,
    /// and `modifier_flags`.
    pub fn new(
        characters: impl Into<String>,
        characters_ignoring_modifiers: impl Into<String>,
        modifier_flags: u64,
    ) -> Self {
        Self {
            characters: characters.into(),
            characters_ignoring_modifiers: characters_ignoring_modifiers.into(),
            modifier_flags,
        }
    }

    /// Creates a key event from a single UTF-16 `unichar` code unit (e.g. an AppKit function key)
    /// and modifier flags.
    pub fn from_unichar(key: u16, modifier_flags: u64) -> Self {
        let s = String::from_utf16_lossy(&[key]);
        Self {
            characters: s.clone(),
            characters_ignoring_modifiers: s,
            modifier_flags,
        }
    }
}

/// Preferences Hotkey Window subclass (`VLCHotkeyChangeWindow`).
#[derive(Default)]
pub struct VlcHotkeyChangeWindow {
    hotkey_delegate: Option<Weak<RefCell<dyn VlcHotkeyChangeWindowDelegate>>>,
}

impl VlcHotkeyChangeWindow {
    /// Creates a new `VlcHotkeyChangeWindow` with no delegate attached.
    pub fn new() -> Self {
        Self {
            hotkey_delegate: None,
        }
    }

    /// Sets the weak `hotkeyDelegate` reference.
    pub fn set_hotkey_delegate(
        &mut self,
        delegate: Option<Weak<RefCell<dyn VlcHotkeyChangeWindowDelegate>>>,
    ) {
        self.hotkey_delegate = delegate;
    }

    /// Upgrades and returns the `hotkeyDelegate` if still alive.
    pub fn hotkey_delegate(&self) -> Option<Rc<RefCell<dyn VlcHotkeyChangeWindowDelegate>>> {
        self.hotkey_delegate.as_ref().and_then(Weak::upgrade)
    }

    /// Mirrors `-[VLCHotkeyChangeWindow acceptsFirstResponder]`.
    pub fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCHotkeyChangeWindow becomeFirstResponder]`.
    pub fn become_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCHotkeyChangeWindow resignFirstResponder]`.
    ///
    /// Returns `false` so the window stays the first responder and does not miss user input.
    pub fn resign_first_responder(&self) -> bool {
        false
    }

    /// Formats a key event into VLC's hotkey string representation according to
    /// `-[VLCHotkeyChangeWindow performKeyEquivalent:]`.
    pub fn format_key_equivalent(event: &HotkeyKeyEvent) -> Option<String> {
        let key = event.characters.encode_utf16().next()?;
        let modifiers = event.modifier_flags;
        let mut temp_string = String::new();

        // Modifiers in exact upstream order
        if (modifiers & NS_EVENT_MODIFIER_FLAG_COMMAND) != 0 {
            temp_string.push_str("Command-");
        }
        if (modifiers & NS_EVENT_MODIFIER_FLAG_CONTROL) != 0 {
            temp_string.push_str("Ctrl-");
        }
        if (modifiers & NS_EVENT_MODIFIER_FLAG_SHIFT) != 0 {
            temp_string.push_str("Shift-");
        }
        if (modifiers & NS_EVENT_MODIFIER_FLAG_OPTION) != 0 {
            temp_string.push_str("Alt-");
        }

        // Non-character keys
        let key_name = match key {
            NS_UP_ARROW_FUNCTION_KEY => Some("Up"),
            NS_DOWN_ARROW_FUNCTION_KEY => Some("Down"),
            NS_LEFT_ARROW_FUNCTION_KEY => Some("Left"),
            NS_RIGHT_ARROW_FUNCTION_KEY => Some("Right"),
            NS_F1_FUNCTION_KEY => Some("F1"),
            NS_F2_FUNCTION_KEY => Some("F2"),
            NS_F3_FUNCTION_KEY => Some("F3"),
            NS_F4_FUNCTION_KEY => Some("F4"),
            NS_F5_FUNCTION_KEY => Some("F5"),
            NS_F6_FUNCTION_KEY => Some("F6"),
            NS_F7_FUNCTION_KEY => Some("F7"),
            NS_F8_FUNCTION_KEY => Some("F8"),
            NS_F9_FUNCTION_KEY => Some("F9"),
            NS_F10_FUNCTION_KEY => Some("F10"),
            NS_F11_FUNCTION_KEY => Some("F11"),
            NS_F12_FUNCTION_KEY => Some("F12"),
            NS_INSERT_FUNCTION_KEY => Some("Insert"),
            NS_HOME_FUNCTION_KEY => Some("Home"),
            NS_END_FUNCTION_KEY => Some("End"),
            NS_PAGE_UP_FUNCTION_KEY => Some("Page Up"),
            NS_PAGE_DOWN_FUNCTION_KEY => Some("Page Down"),
            NS_MENU_FUNCTION_KEY => Some("Menu"),
            NS_TAB_CHARACTER => Some("Tab"),
            NS_CARRIAGE_RETURN_CHARACTER | NS_ENTER_CHARACTER => Some("Enter"),
            NS_DELETE_CHARACTER => Some("Delete"),
            NS_BACKSPACE_CHARACTER => Some("Backspace"),
            NS_ESCAPE_CHARACTER => Some("Esc"),
            NS_SPACE_CHARACTER => Some("Space"),
            _ => None,
        };

        if let Some(name) = key_name {
            temp_string.push_str(name);
            return Some(temp_string);
        }

        // Plain characters
        let lower = event.characters_ignoring_modifiers.to_lowercase();
        if !lower.is_empty() {
            temp_string.push_str(&lower);
            Some(temp_string)
        } else {
            None
        }
    }

    /// Mirrors `-[VLCHotkeyChangeWindow performKeyEquivalent:]`.
    pub fn perform_key_equivalent(&self, event: &HotkeyKeyEvent) -> bool {
        let Some(hotkey) = Self::format_key_equivalent(event) else {
            return false;
        };

        if let Some(delegate) = self.hotkey_delegate() {
            delegate.borrow_mut().change_hotkey_to(&hotkey)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingDelegate {
        captured: Vec<String>,
        accept: bool,
    }

    impl VlcHotkeyChangeWindowDelegate for RecordingDelegate {
        fn change_hotkey_to(&mut self, key: &str) -> bool {
            self.captured.push(key.to_string());
            self.accept
        }
    }

    #[test]
    fn first_responder_contract() {
        let win = VlcHotkeyChangeWindow::new();
        assert!(win.accepts_first_responder());
        assert!(win.become_first_responder());
        assert!(!win.resign_first_responder());
    }

    #[test]
    fn formats_modifiers_and_plain_character_lowercased() {
        let flags = NS_EVENT_MODIFIER_FLAG_COMMAND
            | NS_EVENT_MODIFIER_FLAG_CONTROL
            | NS_EVENT_MODIFIER_FLAG_SHIFT
            | NS_EVENT_MODIFIER_FLAG_OPTION;
        let event = HotkeyKeyEvent::new("K", "K", flags);
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&event).as_deref(),
            Some("Command-Ctrl-Shift-Alt-k")
        );
    }

    #[test]
    fn formats_function_and_special_keys() {
        let f12 = HotkeyKeyEvent::from_unichar(
            NS_F12_FUNCTION_KEY,
            NS_EVENT_MODIFIER_FLAG_COMMAND | NS_EVENT_MODIFIER_FLAG_OPTION,
        );
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&f12).as_deref(),
            Some("Command-Alt-F12")
        );

        let page_up = HotkeyKeyEvent::from_unichar(NS_PAGE_UP_FUNCTION_KEY, 0);
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&page_up).as_deref(),
            Some("Page Up")
        );

        let esc = HotkeyKeyEvent::from_unichar(NS_ESCAPE_CHARACTER, NS_EVENT_MODIFIER_FLAG_SHIFT);
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&esc).as_deref(),
            Some("Shift-Esc")
        );

        let space = HotkeyKeyEvent::new(" ", " ", NS_EVENT_MODIFIER_FLAG_CONTROL);
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&space).as_deref(),
            Some("Ctrl-Space")
        );

        let enter = HotkeyKeyEvent::from_unichar(NS_ENTER_CHARACTER, 0);
        assert_eq!(
            VlcHotkeyChangeWindow::format_key_equivalent(&enter).as_deref(),
            Some("Enter")
        );
    }

    #[test]
    fn dispatches_to_weak_delegate_and_handles_missing_cases() {
        let mut win = VlcHotkeyChangeWindow::new();
        let event = HotkeyKeyEvent::from_unichar(NS_UP_ARROW_FUNCTION_KEY, NS_EVENT_MODIFIER_FLAG_COMMAND);

        // No delegate attached -> returns false
        assert!(!win.perform_key_equivalent(&event));

        let delegate = Rc::new(RefCell::new(RecordingDelegate {
            captured: Vec::new(),
            accept: true,
        }));
        {
            let delegate_ref: Rc<RefCell<dyn VlcHotkeyChangeWindowDelegate>> = delegate.clone();
            win.set_hotkey_delegate(Some(Rc::downgrade(&delegate_ref)));
        }

        assert!(win.perform_key_equivalent(&event));
        assert_eq!(delegate.borrow().captured, vec!["Command-Up".to_string()]);

        // Empty characters returns false without invoking delegate
        let empty = HotkeyKeyEvent::new("", "", NS_EVENT_MODIFIER_FLAG_COMMAND);
        assert!(!win.perform_key_equivalent(&empty));
        assert_eq!(delegate.borrow().captured.len(), 1);

        // Dropping delegate causes weak upgrade to fail -> returns false
        drop(delegate);
        assert!(!win.perform_key_equivalent(&event));
    }
}
