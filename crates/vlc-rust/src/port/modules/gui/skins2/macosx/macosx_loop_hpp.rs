//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_loop.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/macosx/macosx_loop.hpp`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>, Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)
//!
//! Provides the macOS skins2 main event loop (`MacOSXLoop`), Cocoa modifier and
//! Unicode key translation helpers, double-click state tracking, menu action
//! handler metadata (`VlcSkinsMenuHandler`), and the `OsLoop` trait contract.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Default maximum interval between left-clicks to qualify as a double-click,
/// in microseconds (`MacOSXLoop::m_dblClickDelay = 400000`).
pub const DEFAULT_DBL_CLICK_DELAY_US: i32 = 400_000;

/// VLC key modifier bitmask constants from `include/vlc_actions.h`.
pub mod vlc_key_mod {
    pub const KEY_MODIFIER: u32 = 0xFF00_0000;
    pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
    pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
    pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
    pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
    pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;
}

/// VLC key code constants from `include/vlc_actions.h`.
pub mod vlc_key {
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
}

/// AppKit `NSEventModifierFlags` bitmasks mapped by `MacOSXLoop::cocoaModToMod`.
pub mod cocoa_mod {
    pub const NS_EVENT_MODIFIER_FLAG_SHIFT: u32 = 1 << 17;
    pub const NS_EVENT_MODIFIER_FLAG_CONTROL: u32 = 1 << 18;
    pub const NS_EVENT_MODIFIER_FLAG_OPTION: u32 = 1 << 19;
    pub const NS_EVENT_MODIFIER_FLAG_COMMAND: u32 = 1 << 20;
}

/// AppKit `unichar` constants mapped by `MacOSXLoop::cocoaCharToVlcKey`.
pub mod cocoa_char {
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
    pub const NS_HOME_FUNCTION_KEY: u16 = 0xF729;
    pub const NS_END_FUNCTION_KEY: u16 = 0xF72B;
    pub const NS_PAGE_UP_FUNCTION_KEY: u16 = 0xF72C;
    pub const NS_PAGE_DOWN_FUNCTION_KEY: u16 = 0xF72D;
    pub const NS_MENU_FUNCTION_KEY: u16 = 0xF735;
}

/// Abstract main event loop interface (`OSLoop` in `modules/gui/skins2/src/os_loop.hpp`).
pub trait OsLoop {
    /// Enter the main event loop.
    fn run(&mut self) -> VlcResult<()>;

    /// Exit the main event loop.
    fn exit(&mut self) -> VlcResult<()>;
}

/// Actions dispatched by the Cocoa skins2 menu bar (`VLCSkinsMenuHandler`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinsMenuAction {
    OpenFile,
    OpenDirectory,
    ToggleFullscreen,
}

/// Pure-Rust representation of `VLCSkinsMenuHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSkinsMenuHandler {
    pub intf_id: usize,
    pub dispatched_actions: Vec<SkinsMenuAction>,
}

impl VlcSkinsMenuHandler {
    /// Create a menu handler bound to the given skins2 interface identifier.
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            dispatched_actions: Vec::new(),
        }
    }

    /// Record an `openFile:` menu trigger.
    pub fn open_file(&mut self) {
        self.dispatched_actions.push(SkinsMenuAction::OpenFile);
    }

    /// Record an `openDirectory:` menu trigger.
    pub fn open_directory(&mut self) {
        self.dispatched_actions.push(SkinsMenuAction::OpenDirectory);
    }

    /// Record a `toggleFullscreen:` menu trigger.
    pub fn toggle_fullscreen(&mut self) {
        self.dispatched_actions.push(SkinsMenuAction::ToggleFullscreen);
    }
}

/// Mouse buttons corresponding to `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinMouseButton {
    Left,
    Right,
    Middle,
}

/// Mouse actions corresponding to `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinMouseAction {
    Down,
    Up,
    DblClick,
}

/// Scroll directions corresponding to `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinScrollDirection {
    Up,
    Down,
}

/// Key actions corresponding to `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SkinKeyAction {
    Down,
    Up,
}

/// Cocoa `NSEventType` subset handled by `MacOSXLoop::handleEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CocoaEventKind {
    LeftMouseDown,
    LeftMouseUp,
    RightMouseDown,
    RightMouseUp,
    OtherMouseDown,
    OtherMouseUp,
    MouseMoved,
    LeftMouseDragged,
    RightMouseDragged,
    OtherMouseDragged,
    MouseEntered,
    MouseExited,
    ScrollWheel { delta_y: i32 },
    KeyDown { key_char: Option<u16> },
    KeyUp { key_char: Option<u16> },
}

/// Snapshot of a Cocoa `NSEvent` passed into `MacOSXLoop::handle_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CocoaEvent {
    pub window_id: Option<usize>,
    pub kind: CocoaEventKind,
    pub location_in_window_x: i32,
    pub location_in_window_y: i32,
    pub content_height: i32,
    pub mouse_location_x: i32,
    pub mouse_location_y: i32,
    pub screen_height: i32,
    pub modifier_flags: u32,
    pub timestamp: VlcTick,
}

/// Skins2 event produced by `MacOSXLoop::handle_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DispatchedSkinEvent {
    Mouse {
        window_id: usize,
        x: i32,
        y: i32,
        button: SkinMouseButton,
        action: SkinMouseAction,
    },
    Motion {
        window_id: usize,
        x_abs: i32,
        y_abs: i32,
    },
    Leave {
        window_id: usize,
    },
    Scroll {
        window_id: usize,
        x: i32,
        y: i32,
        direction: SkinScrollDirection,
        modifiers: u32,
    },
    Key {
        window_id: usize,
        key: u32,
        action: SkinKeyAction,
        modifiers: u32,
    },
}

/// Loop lifecycle state for `MacOSXLoop`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LoopState {
    Idle,
    Running,
    Exited,
}

/// Main event loop for macOS (`MacOSXLoop` in `macosx_loop.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MacOSXLoop {
    intf_id: usize,
    has_monitor: bool,
    menu_handler: Option<VlcSkinsMenuHandler>,
    last_click_time: VlcTick,
    last_click_pos_x: i32,
    last_click_pos_y: i32,
    dbl_click_delay: i32,
    state: LoopState,
}

fn loop_registry() -> &'static Mutex<HashMap<usize, Arc<Mutex<MacOSXLoop>>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<usize, Arc<Mutex<MacOSXLoop>>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

impl MacOSXLoop {
    /// Private-style constructor mirroring `MacOSXLoop( intf_thread_t *pIntf )`.
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            has_monitor: false,
            menu_handler: None,
            last_click_time: 0,
            last_click_pos_x: 0,
            last_click_pos_y: 0,
            dbl_click_delay: DEFAULT_DBL_CLICK_DELAY_US,
            state: LoopState::Idle,
        }
    }

    /// Get or create the `MacOSXLoop` singleton instance for `intf_id`.
    pub fn instance(intf_id: usize) -> Arc<Mutex<Self>> {
        let mut guard = loop_registry()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Arc::clone(
            guard
                .entry(intf_id)
                .or_insert_with(|| Arc::new(Mutex::new(Self::new(intf_id)))),
        )
    }

    /// Destroy the `MacOSXLoop` singleton instance for `intf_id`.
    pub fn destroy(intf_id: usize) -> bool {
        let mut guard = loop_registry()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&intf_id).is_some()
    }

    /// Return the associated interface identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Return whether an event monitor is currently installed (`m_pMonitor != nil`).
    pub const fn has_monitor(&self) -> bool {
        self.has_monitor
    }

    /// Return the active menu handler (`m_pMenuHandler`), if initialized.
    pub const fn menu_handler(&self) -> Option<&VlcSkinsMenuHandler> {
        self.menu_handler.as_ref()
    }

    /// Mutable access to the active menu handler (`m_pMenuHandler`), if initialized.
    pub fn menu_handler_mut(&mut self) -> Option<&mut VlcSkinsMenuHandler> {
        self.menu_handler.as_mut()
    }

    /// Return the current lifecycle state.
    pub const fn state(&self) -> LoopState {
        self.state
    }

    /// Maximum interval between clicks for a double-click (in microseconds).
    pub const fn dbl_click_delay(&self) -> i32 {
        self.dbl_click_delay
    }

    /// Override the double-click delay (in microseconds).
    pub fn set_dbl_click_delay(&mut self, delay_us: i32) {
        self.dbl_click_delay = delay_us.max(0);
    }

    /// Return the timestamp and coordinates of the previous left-click.
    pub const fn last_click(&self) -> (VlcTick, i32, i32) {
        (self.last_click_time, self.last_click_pos_x, self.last_click_pos_y)
    }

    /// Enter the event loop (`MacOSXLoop::run`).
    pub fn run(&mut self) -> VlcResult<()> {
        self.has_monitor = true;
        if self.menu_handler.is_none() {
            self.menu_handler = Some(VlcSkinsMenuHandler::new(self.intf_id));
        }
        self.state = LoopState::Running;
        Ok(())
    }

    /// Exit the main loop (`MacOSXLoop::exit`).
    pub fn exit(&mut self) -> VlcResult<()> {
        self.has_monitor = false;
        self.state = LoopState::Exited;
        Ok(())
    }

    /// Translate and dispatch an incoming `NSEvent` (`MacOSXLoop::handleEvent`).
    pub fn handle_event(&mut self, event: &CocoaEvent) -> Option<DispatchedSkinEvent> {
        let window_id = event.window_id?;

        // Window-relative coordinates use top-left origin (`bounds.size.height - locationInWindow.y`).
        let x = event.location_in_window_x;
        let y = event.content_height - event.location_in_window_y;

        // Screen-absolute coordinates use top-left origin (`screenHeight - mouseLocation.y`).
        let x_abs = event.mouse_location_x;
        let y_abs = event.screen_height - event.mouse_location_y;

        match event.kind {
            CocoaEventKind::LeftMouseDown => {
                let mut action = SkinMouseAction::Down;
                if self.last_click_time != 0
                    && event.timestamp.saturating_sub(self.last_click_time)
                        < i64::from(self.dbl_click_delay)
                    && x == self.last_click_pos_x
                    && y == self.last_click_pos_y
                {
                    action = SkinMouseAction::DblClick;
                    self.last_click_time = 0;
                } else {
                    self.last_click_time = event.timestamp;
                    self.last_click_pos_x = x;
                    self.last_click_pos_y = y;
                }

                Some(DispatchedSkinEvent::Mouse {
                    window_id,
                    x,
                    y,
                    button: SkinMouseButton::Left,
                    action,
                })
            }
            CocoaEventKind::LeftMouseUp => Some(DispatchedSkinEvent::Mouse {
                window_id,
                x,
                y,
                button: SkinMouseButton::Left,
                action: SkinMouseAction::Up,
            }),
            CocoaEventKind::RightMouseDown => Some(DispatchedSkinEvent::Mouse {
                window_id,
                x,
                y,
                button: SkinMouseButton::Right,
                action: SkinMouseAction::Down,
            }),
            CocoaEventKind::RightMouseUp => Some(DispatchedSkinEvent::Mouse {
                window_id,
                x,
                y,
                button: SkinMouseButton::Right,
                action: SkinMouseAction::Up,
            }),
            CocoaEventKind::OtherMouseDown => Some(DispatchedSkinEvent::Mouse {
                window_id,
                x,
                y,
                button: SkinMouseButton::Middle,
                action: SkinMouseAction::Down,
            }),
            CocoaEventKind::OtherMouseUp => Some(DispatchedSkinEvent::Mouse {
                window_id,
                x,
                y,
                button: SkinMouseButton::Middle,
                action: SkinMouseAction::Up,
            }),
            CocoaEventKind::MouseMoved
            | CocoaEventKind::LeftMouseDragged
            | CocoaEventKind::RightMouseDragged
            | CocoaEventKind::OtherMouseDragged
            | CocoaEventKind::MouseEntered => Some(DispatchedSkinEvent::Motion {
                window_id,
                x_abs,
                y_abs,
            }),
            CocoaEventKind::MouseExited => Some(DispatchedSkinEvent::Leave { window_id }),
            CocoaEventKind::ScrollWheel { delta_y } => {
                let direction = if delta_y > 0 {
                    SkinScrollDirection::Up
                } else {
                    SkinScrollDirection::Down
                };
                let modifiers = Self::cocoa_mod_to_mod(event.modifier_flags);
                Some(DispatchedSkinEvent::Scroll {
                    window_id,
                    x,
                    y,
                    direction,
                    modifiers,
                })
            }
            CocoaEventKind::KeyDown { key_char } => {
                let modifiers = Self::cocoa_mod_to_mod(event.modifier_flags);
                let key = key_char.map_or(0, Self::cocoa_char_to_vlc_key);
                Some(DispatchedSkinEvent::Key {
                    window_id,
                    key,
                    action: SkinKeyAction::Down,
                    modifiers,
                })
            }
            CocoaEventKind::KeyUp { key_char } => {
                let modifiers = Self::cocoa_mod_to_mod(event.modifier_flags);
                let key = key_char.map_or(0, Self::cocoa_char_to_vlc_key);
                Some(DispatchedSkinEvent::Key {
                    window_id,
                    key,
                    action: SkinKeyAction::Up,
                    modifiers,
                })
            }
        }
    }

    /// Convert `NSEvent` modifier flags to VLC key modifiers (`MacOSXLoop::cocoaModToMod`).
    pub const fn cocoa_mod_to_mod(flags: u32) -> u32 {
        let mut mod_mask = 0;

        if (flags & cocoa_mod::NS_EVENT_MODIFIER_FLAG_SHIFT) != 0 {
            mod_mask |= vlc_key_mod::KEY_MODIFIER_SHIFT;
        }
        if (flags & cocoa_mod::NS_EVENT_MODIFIER_FLAG_CONTROL) != 0 {
            mod_mask |= vlc_key_mod::KEY_MODIFIER_CTRL;
        }
        if (flags & cocoa_mod::NS_EVENT_MODIFIER_FLAG_OPTION) != 0 {
            mod_mask |= vlc_key_mod::KEY_MODIFIER_ALT;
        }
        if (flags & cocoa_mod::NS_EVENT_MODIFIER_FLAG_COMMAND) != 0 {
            mod_mask |= vlc_key_mod::KEY_MODIFIER_META;
        }

        mod_mask
    }

    /// Convert a Cocoa UTF-16 `unichar` to a VLC key code (`MacOSXLoop::cocoaCharToVlcKey`).
    pub const fn cocoa_char_to_vlc_key(c: u16) -> u32 {
        if c >= 32 && c < 127 {
            return c as u32;
        }

        match c {
            cocoa_char::NS_CARRIAGE_RETURN_CHARACTER | cocoa_char::NS_ENTER_CHARACTER => {
                vlc_key::KEY_ENTER
            }
            cocoa_char::NS_TAB_CHARACTER => vlc_key::KEY_TAB,
            cocoa_char::NS_BACKSPACE_CHARACTER => vlc_key::KEY_BACKSPACE,
            cocoa_char::NS_DELETE_CHARACTER => vlc_key::KEY_DELETE,
            cocoa_char::NS_ESCAPE_CHARACTER => vlc_key::KEY_ESC,

            cocoa_char::NS_UP_ARROW_FUNCTION_KEY => vlc_key::KEY_UP,
            cocoa_char::NS_DOWN_ARROW_FUNCTION_KEY => vlc_key::KEY_DOWN,
            cocoa_char::NS_LEFT_ARROW_FUNCTION_KEY => vlc_key::KEY_LEFT,
            cocoa_char::NS_RIGHT_ARROW_FUNCTION_KEY => vlc_key::KEY_RIGHT,

            cocoa_char::NS_HOME_FUNCTION_KEY => vlc_key::KEY_HOME,
            cocoa_char::NS_END_FUNCTION_KEY => vlc_key::KEY_END,
            cocoa_char::NS_PAGE_UP_FUNCTION_KEY => vlc_key::KEY_PAGEUP,
            cocoa_char::NS_PAGE_DOWN_FUNCTION_KEY => vlc_key::KEY_PAGEDOWN,
            cocoa_char::NS_INSERT_FUNCTION_KEY => vlc_key::KEY_INSERT,
            cocoa_char::NS_MENU_FUNCTION_KEY => vlc_key::KEY_MENU,

            cocoa_char::NS_F1_FUNCTION_KEY => vlc_key::KEY_F1,
            cocoa_char::NS_F2_FUNCTION_KEY => vlc_key::KEY_F2,
            cocoa_char::NS_F3_FUNCTION_KEY => vlc_key::KEY_F3,
            cocoa_char::NS_F4_FUNCTION_KEY => vlc_key::KEY_F4,
            cocoa_char::NS_F5_FUNCTION_KEY => vlc_key::KEY_F5,
            cocoa_char::NS_F6_FUNCTION_KEY => vlc_key::KEY_F6,
            cocoa_char::NS_F7_FUNCTION_KEY => vlc_key::KEY_F7,
            cocoa_char::NS_F8_FUNCTION_KEY => vlc_key::KEY_F8,
            cocoa_char::NS_F9_FUNCTION_KEY => vlc_key::KEY_F9,
            cocoa_char::NS_F10_FUNCTION_KEY => vlc_key::KEY_F10,
            cocoa_char::NS_F11_FUNCTION_KEY => vlc_key::KEY_F11,
            cocoa_char::NS_F12_FUNCTION_KEY => vlc_key::KEY_F12,

            _ => 0,
        }
    }
}

impl OsLoop for MacOSXLoop {
    fn run(&mut self) -> VlcResult<()> {
        MacOSXLoop::run(self)
    }

    fn exit(&mut self) -> VlcResult<()> {
        MacOSXLoop::exit(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cocoa_mod_to_mod() {
        assert_eq!(MacOSXLoop::cocoa_mod_to_mod(0), 0);

        let all_flags = cocoa_mod::NS_EVENT_MODIFIER_FLAG_SHIFT
            | cocoa_mod::NS_EVENT_MODIFIER_FLAG_CONTROL
            | cocoa_mod::NS_EVENT_MODIFIER_FLAG_OPTION
            | cocoa_mod::NS_EVENT_MODIFIER_FLAG_COMMAND;
        assert_eq!(
            MacOSXLoop::cocoa_mod_to_mod(all_flags),
            vlc_key_mod::KEY_MODIFIER_SHIFT
                | vlc_key_mod::KEY_MODIFIER_CTRL
                | vlc_key_mod::KEY_MODIFIER_ALT
                | vlc_key_mod::KEY_MODIFIER_META
        );
    }

    #[test]
    fn test_cocoa_char_to_vlc_key() {
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(b' ' as u16), b' ' as u32);
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(b'a' as u16), b'a' as u32);
        assert_eq!(
            MacOSXLoop::cocoa_char_to_vlc_key(cocoa_char::NS_CARRIAGE_RETURN_CHARACTER),
            vlc_key::KEY_ENTER
        );
        assert_eq!(
            MacOSXLoop::cocoa_char_to_vlc_key(cocoa_char::NS_ENTER_CHARACTER),
            vlc_key::KEY_ENTER
        );
        assert_eq!(
            MacOSXLoop::cocoa_char_to_vlc_key(cocoa_char::NS_UP_ARROW_FUNCTION_KEY),
            vlc_key::KEY_UP
        );
        assert_eq!(
            MacOSXLoop::cocoa_char_to_vlc_key(cocoa_char::NS_F12_FUNCTION_KEY),
            vlc_key::KEY_F12
        );
        assert_eq!(MacOSXLoop::cocoa_char_to_vlc_key(0xFFFF), 0);
    }

    #[test]
    fn test_double_click_detection_and_reset() {
        let mut loop_inst = MacOSXLoop::new(42);
        let base_event = CocoaEvent {
            window_id: Some(7),
            kind: CocoaEventKind::LeftMouseDown,
            location_in_window_x: 120,
            location_in_window_y: 80,
            content_height: 200,
            mouse_location_x: 500,
            mouse_location_y: 400,
            screen_height: 1080,
            modifier_flags: 0,
            timestamp: 1_000_000,
        };

        // First click -> Down and records click time/pos.
        assert_eq!(
            loop_inst.handle_event(&base_event),
            Some(DispatchedSkinEvent::Mouse {
                window_id: 7,
                x: 120,
                y: 120,
                button: SkinMouseButton::Left,
                action: SkinMouseAction::Down,
            })
        );

        // Second click within DEFAULT_DBL_CLICK_DELAY_US (400_000 us) at same coords -> DblClick and resets last_click_time.
        let second_click = CocoaEvent {
            timestamp: 1_250_000,
            ..base_event
        };
        assert_eq!(
            loop_inst.handle_event(&second_click),
            Some(DispatchedSkinEvent::Mouse {
                window_id: 7,
                x: 120,
                y: 120,
                button: SkinMouseButton::Left,
                action: SkinMouseAction::DblClick,
            })
        );
        assert_eq!(loop_inst.last_click().0, 0);

        // Third click right after a double-click -> Down again (no triple-click).
        let third_click = CocoaEvent {
            timestamp: 1_300_000,
            ..base_event
        };
        assert_eq!(
            loop_inst.handle_event(&third_click),
            Some(DispatchedSkinEvent::Mouse {
                window_id: 7,
                x: 120,
                y: 120,
                button: SkinMouseButton::Left,
                action: SkinMouseAction::Down,
            })
        );
    }

    #[test]
    fn test_event_coordinate_mapping_and_dispatch() {
        let mut loop_inst = MacOSXLoop::new(1);

        // Event without a window is ignored.
        let no_win = CocoaEvent {
            window_id: None,
            kind: CocoaEventKind::MouseExited,
            location_in_window_x: 0,
            location_in_window_y: 0,
            content_height: 300,
            mouse_location_x: 0,
            mouse_location_y: 0,
            screen_height: 900,
            modifier_flags: 0,
            timestamp: 10,
        };
        assert_eq!(loop_inst.handle_event(&no_win), None);

        let scroll_evt = CocoaEvent {
            window_id: Some(9),
            kind: CocoaEventKind::ScrollWheel { delta_y: 5 },
            location_in_window_x: 45,
            location_in_window_y: 50,
            content_height: 300,
            mouse_location_x: 200,
            mouse_location_y: 100,
            screen_height: 900,
            modifier_flags: cocoa_mod::NS_EVENT_MODIFIER_FLAG_COMMAND,
            timestamp: 20,
        };
        assert_eq!(
            loop_inst.handle_event(&scroll_evt),
            Some(DispatchedSkinEvent::Scroll {
                window_id: 9,
                x: 45,
                y: 250,
                direction: SkinScrollDirection::Up,
                modifiers: vlc_key_mod::KEY_MODIFIER_META,
            })
        );

        let motion_evt = CocoaEvent {
            kind: CocoaEventKind::MouseMoved,
            ..scroll_evt
        };
        assert_eq!(
            loop_inst.handle_event(&motion_evt),
            Some(DispatchedSkinEvent::Motion {
                window_id: 9,
                x_abs: 200,
                y_abs: 800,
            })
        );
    }

    #[test]
    fn test_singleton_lifecycle_and_run_exit() {
        let intf_id = 9991;
        let inst_a = MacOSXLoop::instance(intf_id);
        let inst_b = MacOSXLoop::instance(intf_id);
        assert!(Arc::ptr_eq(&inst_a, &inst_b));

        {
            let mut guard = inst_a.lock().unwrap();
            assert_eq!(guard.state(), LoopState::Idle);
            assert!(!guard.has_monitor());
            assert_eq!(guard.dbl_click_delay(), DEFAULT_DBL_CLICK_DELAY_US);

            OsLoop::run(&mut *guard).unwrap();
            assert_eq!(guard.state(), LoopState::Running);
            assert!(guard.has_monitor());
            assert!(guard.menu_handler().is_some());

            OsLoop::exit(&mut *guard).unwrap();
            assert_eq!(guard.state(), LoopState::Exited);
            assert!(!guard.has_monitor());
        }

        assert!(MacOSXLoop::destroy(intf_id));
        assert!(!MacOSXLoop::destroy(intf_id));
    }
}
