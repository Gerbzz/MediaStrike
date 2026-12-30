//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_loop.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/win32/win32_loop.hpp` (videolan/vlc)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Main Win32 event loop declaration and safe Rust state-machine model for the
//! skins2 interface.

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::prelude::*;

/// Opaque Win32 window handle (`HWND`).
pub type Hwnd = usize;
/// Win32 unsigned integer message identifier (`UINT`).
pub type Uint = u32;
/// Win32 message word parameter (`WPARAM`).
pub type WParam = usize;
/// Win32 message long parameter (`LPARAM`).
pub type LParam = isize;
/// Win32 window procedure return value (`LRESULT`).
pub type LResult = isize;

/// Input modifier bitmasks mirroring `EvtInput::kMod*` / `KEY_MODIFIER_*`.
pub const K_MOD_NONE: i32 = 0;
pub const K_MOD_ALT: i32 = 0x0100_0000;
pub const K_MOD_SHIFT: i32 = 0x0200_0000;
pub const K_MOD_CTRL: i32 = 0x0400_0000;
pub const K_MOD_META: i32 = 0x0800_0000;
pub const K_MOD_CMD: i32 = 0x1000_0000;

/// Win32 mouse key state flags (`MK_*`) passed in `WPARAM`.
pub const MK_LBUTTON: WParam = 0x0001;
pub const MK_RBUTTON: WParam = 0x0002;
pub const MK_SHIFT: WParam = 0x0004;
pub const MK_CONTROL: WParam = 0x0008;
pub const MK_MBUTTON: WParam = 0x0010;

/// Win32 window message constants handled by `Win32Loop::process_event`.
pub const WM_PAINT: Uint = 0x000F;
pub const WM_QUIT: Uint = 0x0012;
pub const WM_KEYDOWN: Uint = 0x0100;
pub const WM_KEYUP: Uint = 0x0101;
pub const WM_SYSKEYDOWN: Uint = 0x0104;
pub const WM_SYSKEYUP: Uint = 0x0105;
pub const WM_COMMAND: Uint = 0x0111;
pub const WM_MOUSEMOVE: Uint = 0x0200;
pub const WM_LBUTTONDOWN: Uint = 0x0201;
pub const WM_LBUTTONUP: Uint = 0x0202;
pub const WM_LBUTTONDBLCLK: Uint = 0x0203;
pub const WM_RBUTTONDOWN: Uint = 0x0204;
pub const WM_RBUTTONUP: Uint = 0x0205;
pub const WM_RBUTTONDBLCLK: Uint = 0x0206;
pub const WM_MOUSEWHEEL: Uint = 0x020A;
pub const WM_MOUSELEAVE: Uint = 0x02A3;

/// Win32 virtual key codes (`VK_*`) mapped by `Win32Loop`.
pub const VK_RETURN: i32 = 0x0D;
pub const VK_SHIFT: i32 = 0x10;
pub const VK_CONTROL: i32 = 0x11;
pub const VK_MENU: i32 = 0x12;
pub const VK_ESCAPE: i32 = 0x1B;
pub const VK_SPACE: i32 = 0x20;
pub const VK_PRIOR: i32 = 0x21;
pub const VK_NEXT: i32 = 0x22;
pub const VK_END: i32 = 0x23;
pub const VK_HOME: i32 = 0x24;
pub const VK_LEFT: i32 = 0x25;
pub const VK_UP: i32 = 0x26;
pub const VK_RIGHT: i32 = 0x27;
pub const VK_DOWN: i32 = 0x28;
pub const VK_INSERT: i32 = 0x2D;
pub const VK_DELETE: i32 = 0x2E;
pub const VK_F1: i32 = 0x70;
pub const VK_F24: i32 = 0x87;
pub const VK_BROWSER_BACK: i32 = 0xA6;
pub const VK_BROWSER_FORWARD: i32 = 0xA7;
pub const VK_BROWSER_REFRESH: i32 = 0xA8;
pub const VK_BROWSER_STOP: i32 = 0xA9;
pub const VK_BROWSER_SEARCH: i32 = 0xAA;
pub const VK_BROWSER_FAVORITES: i32 = 0xAB;
pub const VK_BROWSER_HOME: i32 = 0xAC;
pub const VK_VOLUME_MUTE: i32 = 0xAD;
pub const VK_VOLUME_DOWN: i32 = 0xAE;
pub const VK_VOLUME_UP: i32 = 0xAF;
pub const VK_MEDIA_NEXT_TRACK: i32 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: i32 = 0xB1;
pub const VK_MEDIA_STOP: i32 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: i32 = 0xB3;

/// VLC internal key codes from `include/vlc_actions.h`.
pub const KEY_UNSET: i32 = 0x0000_0000;
pub const KEY_ENTER: i32 = 0x0D;
pub const KEY_ESC: i32 = 0x1B;
pub const KEY_LEFT: i32 = 0x0020_0000;
pub const KEY_RIGHT: i32 = 0x0021_0000;
pub const KEY_UP: i32 = 0x0022_0000;
pub const KEY_DOWN: i32 = 0x0023_0000;
pub const KEY_HOME: i32 = 0x0047_0000;
pub const KEY_END: i32 = 0x0048_0000;
pub const KEY_INSERT: i32 = 0x0049_0000;
pub const KEY_DELETE: i32 = 0x004A_0000;
pub const KEY_PAGEUP: i32 = 0x004C_0000;
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;
pub const KEY_BROWSER_BACK: i32 = 0x0050_0000;
pub const KEY_BROWSER_FORWARD: i32 = 0x0051_0000;
pub const KEY_BROWSER_REFRESH: i32 = 0x0052_0000;
pub const KEY_BROWSER_STOP: i32 = 0x0053_0000;
pub const KEY_BROWSER_SEARCH: i32 = 0x0054_0000;
pub const KEY_BROWSER_FAVORITES: i32 = 0x0055_0000;
pub const KEY_BROWSER_HOME: i32 = 0x0056_0000;
pub const KEY_VOLUME_MUTE: i32 = 0x0057_0000;
pub const KEY_VOLUME_DOWN: i32 = 0x0058_0000;
pub const KEY_VOLUME_UP: i32 = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: i32 = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: i32 = 0x005B_0000;
pub const KEY_MEDIA_STOP: i32 = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: i32 = 0x005D_0000;

/// Compute VLC `KEY_F(n)` code for `n >= 1`.
pub const fn key_f(n: i32) -> i32 {
    0x0023_0000 + (n << 16)
}

/// Extract signed X coordinate from `LPARAM` (`GET_X_LPARAM`).
pub const fn get_x_lparam(l_param: LParam) -> i32 {
    (l_param as i16) as i32
}

/// Extract signed Y coordinate from `LPARAM` (`GET_Y_LPARAM`).
pub const fn get_y_lparam(l_param: LParam) -> i32 {
    ((l_param >> 16) as i16) as i32
}

/// Extract signed mouse wheel delta from `WPARAM` (`GET_WHEEL_DELTA_WPARAM`).
pub const fn get_wheel_delta_wparam(w_param: WParam) -> i16 {
    ((w_param >> 16) & 0xFFFF) as u16 as i16
}

/// Extract low-order 16-bit word from `WPARAM` (`LOWORD`).
pub const fn loword(w_param: WParam) -> u16 {
    (w_param & 0xFFFF) as u16
}

/// Mouse button enum mirroring `EvtMouse::ButtonType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse action enum mirroring `EvtMouse::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Key action enum mirroring `EvtKey::ActionType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyAction {
    Down,
    Up,
}

/// Scroll direction mirroring `EvtScroll::Direction_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Dispatched skins2 event produced by `Win32Loop::process_event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Win32SkinEvent {
    Refresh {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Menu {
        item_id: u16,
    },
    Motion {
        x: i32,
        y: i32,
    },
    Leave,
    Scroll {
        x: i32,
        y: i32,
        direction: ScrollDirection,
        mod_flags: i32,
    },
    Mouse {
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
        mod_flags: i32,
    },
    Key {
        key: i32,
        action: KeyAction,
        mod_flags: i32,
    },
}

/// Queued Win32 message (`MSG`) processed by `Win32Loop::run`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32Msg {
    pub hwnd: Hwnd,
    pub msg: Uint,
    pub w_param: WParam,
    pub l_param: LParam,
}

/// Window bounds and captured events for a registered `GenericWindow` handle.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Win32WindowState {
    pub left: i32,
    pub top: i32,
    pub paint_rect: [i32; 4],
    pub captured: bool,
    pub events: Vec<Win32SkinEvent>,
}

/// Abstract trait for the main skins2 event loop (`OSLoop` in `src/os_loop.hpp`).
pub trait OsLoop {
    /// Enter the main event loop.
    fn run(&mut self) -> VlcResult<()>;

    /// Exit the main event loop.
    fn exit(&mut self);
}

/// Interface thread state holder mirroring `intf_thread_t::p_sys->p_osLoop`.
#[derive(Debug, Default)]
pub struct Win32IntfState {
    pub intf_id: usize,
    pub os_loop: Option<Win32Loop>,
}

impl Win32IntfState {
    /// Create a new interface state context with the given identifier.
    pub fn new(intf_id: usize) -> Self {
        Self {
            intf_id,
            os_loop: None,
        }
    }
}

/// Main event loop for Win32 (`Win32Loop` in `modules/gui/skins2/win32/win32_loop.hpp`).
#[derive(Debug, Clone)]
pub struct Win32Loop {
    intf_id: usize,
    /// Map associating special (i.e. non-ASCII) virtual key codes with internal VLC key codes.
    virt_key_to_vlc_key: BTreeMap<i32, i32>,
    /// Registered windows keyed by `HWND` (mirrors `Win32Factory::m_windowMap`).
    windows: HashMap<Hwnd, Win32WindowState>,
    /// Pending message queue for deterministic headless execution of `run()`.
    message_queue: VecDeque<Win32Msg>,
    /// Unhandled messages forwarded to `DefWindowProc`.
    def_window_proc_log: Vec<Win32Msg>,
    /// Current keyboard modifier mask used when processing key events.
    key_mod_state: i32,
    /// Optional ASCII character mapping table (`MapVirtualKey(wParam, 2)`).
    ascii_key_map: HashMap<i32, u8>,
    /// Loop lifecycle state.
    running: bool,
    exit_requested: bool,
}

impl Win32Loop {
    /// Construct a new `Win32Loop` for `pIntf` and populate `virtKeyToVlcKey`.
    pub fn new(intf_id: usize) -> Self {
        let mut virt_key_to_vlc_key = BTreeMap::new();
        for n in 1..=24 {
            virt_key_to_vlc_key.insert(VK_F1 + (n - 1), key_f(n));
        }
        virt_key_to_vlc_key.insert(VK_RETURN, KEY_ENTER);
        virt_key_to_vlc_key.insert(VK_SPACE, b' ' as i32);
        virt_key_to_vlc_key.insert(VK_ESCAPE, KEY_ESC);
        virt_key_to_vlc_key.insert(VK_LEFT, KEY_LEFT);
        virt_key_to_vlc_key.insert(VK_RIGHT, KEY_RIGHT);
        virt_key_to_vlc_key.insert(VK_UP, KEY_UP);
        virt_key_to_vlc_key.insert(VK_DOWN, KEY_DOWN);
        virt_key_to_vlc_key.insert(VK_INSERT, KEY_INSERT);
        virt_key_to_vlc_key.insert(VK_DELETE, KEY_DELETE);
        virt_key_to_vlc_key.insert(VK_HOME, KEY_HOME);
        virt_key_to_vlc_key.insert(VK_END, KEY_END);
        virt_key_to_vlc_key.insert(VK_PRIOR, KEY_PAGEUP);
        virt_key_to_vlc_key.insert(VK_NEXT, KEY_PAGEDOWN);
        virt_key_to_vlc_key.insert(VK_BROWSER_BACK, KEY_BROWSER_BACK);
        virt_key_to_vlc_key.insert(VK_BROWSER_FORWARD, KEY_BROWSER_FORWARD);
        virt_key_to_vlc_key.insert(VK_BROWSER_REFRESH, KEY_BROWSER_REFRESH);
        virt_key_to_vlc_key.insert(VK_BROWSER_STOP, KEY_BROWSER_STOP);
        virt_key_to_vlc_key.insert(VK_BROWSER_SEARCH, KEY_BROWSER_SEARCH);
        virt_key_to_vlc_key.insert(VK_BROWSER_FAVORITES, KEY_BROWSER_FAVORITES);
        virt_key_to_vlc_key.insert(VK_BROWSER_HOME, KEY_BROWSER_HOME);
        virt_key_to_vlc_key.insert(VK_VOLUME_MUTE, KEY_VOLUME_MUTE);
        virt_key_to_vlc_key.insert(VK_VOLUME_DOWN, KEY_VOLUME_DOWN);
        virt_key_to_vlc_key.insert(VK_VOLUME_UP, KEY_VOLUME_UP);
        virt_key_to_vlc_key.insert(VK_MEDIA_NEXT_TRACK, KEY_MEDIA_NEXT_TRACK);
        virt_key_to_vlc_key.insert(VK_MEDIA_PREV_TRACK, KEY_MEDIA_PREV_TRACK);
        virt_key_to_vlc_key.insert(VK_MEDIA_STOP, KEY_MEDIA_STOP);
        virt_key_to_vlc_key.insert(VK_MEDIA_PLAY_PAUSE, KEY_MEDIA_PLAY_PAUSE);

        Self {
            intf_id,
            virt_key_to_vlc_key,
            windows: HashMap::new(),
            message_queue: VecDeque::new(),
            def_window_proc_log: Vec::new(),
            key_mod_state: K_MOD_NONE,
            ascii_key_map: HashMap::new(),
            running: false,
            exit_requested: false,
        }
    }

    /// Get or lazily initialize the `Win32Loop` instance for `pIntf` (`Win32Loop::instance`).
    pub fn instance(intf: &mut Win32IntfState) -> &mut Win32Loop {
        let intf_id = intf.intf_id;
        intf.os_loop.get_or_insert_with(|| Win32Loop::new(intf_id))
    }

    /// Destroy the `Win32Loop` instance for `pIntf` (`Win32Loop::destroy`).
    pub fn destroy(intf: &mut Win32IntfState) -> VlcResult<()> {
        if intf.os_loop.take().is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    /// Associated interface identifier (`getIntf()`).
    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Read-only view of the `virtKeyToVlcKey` map.
    pub fn virt_key_map(&self) -> &BTreeMap<i32, i32> {
        &self.virt_key_to_vlc_key
    }

    /// Look up a special virtual key code in `virtKeyToVlcKey`.
    pub fn lookup_virt_key(&self, virt_key: i32) -> Option<i32> {
        self.virt_key_to_vlc_key.get(&virt_key).copied()
    }

    /// Register or update a window entry for `hwnd`.
    pub fn register_window(&mut self, hwnd: Hwnd, state: Win32WindowState) {
        self.windows.insert(hwnd, state);
    }

    /// Inspect a registered window's state.
    pub fn window(&self, hwnd: Hwnd) -> Option<&Win32WindowState> {
        self.windows.get(&hwnd)
    }

    /// Mutably access a registered window's state.
    pub fn window_mut(&mut self, hwnd: Hwnd) -> Option<&mut Win32WindowState> {
        self.windows.get_mut(&hwnd)
    }

    /// Enqueue a `Win32Msg` for `run()`.
    pub fn post_message(&mut self, msg: Win32Msg) {
        self.message_queue.push_back(msg);
    }

    /// Set the current keyboard modifier state (`K_MOD_CTRL | K_MOD_SHIFT | K_MOD_ALT`).
    pub fn set_key_modifiers(&mut self, mod_flags: i32) {
        self.key_mod_state = mod_flags & (K_MOD_CTRL | K_MOD_SHIFT | K_MOD_ALT);
    }

    /// Register an ASCII fallback character for a virtual key (`MapVirtualKey(wParam, 2)`).
    pub fn set_ascii_mapping(&mut self, virt_key: i32, ch: u8) {
        self.ascii_key_map.insert(virt_key, ch);
    }

    /// Whether `exit()` has been requested.
    pub fn is_exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Whether `run()` is currently active.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Messages passed through to `DefWindowProc`.
    pub fn def_window_proc_messages(&self) -> &[Win32Msg] {
        &self.def_window_proc_log
    }

    /// Helper function to find the modifier flags in a Windows message (`Win32Loop::getMod`).
    pub fn get_mod(&self, w_param: WParam) -> i32 {
        let mut mod_flags = K_MOD_NONE;
        if (w_param & MK_CONTROL) != 0 {
            mod_flags |= K_MOD_CTRL;
        }
        if (w_param & MK_SHIFT) != 0 {
            mod_flags |= K_MOD_SHIFT;
        }
        mod_flags
    }

    /// Window procedure callback (`Win32Loop::processEvent`).
    pub fn process_event(
        &mut self,
        hwnd: Hwnd,
        msg: Uint,
        w_param: WParam,
        l_param: LParam,
    ) -> LResult {
        if !self.windows.contains_key(&hwnd) {
            self.def_window_proc_log.push(Win32Msg {
                hwnd,
                msg,
                w_param,
                l_param,
            });
            return 0;
        }

        match msg {
            WM_PAINT => {
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    let [left, top, right, bottom] = win.paint_rect;
                    win.events.push(Win32SkinEvent::Refresh {
                        x: left,
                        y: top,
                        width: right - left + 1,
                        height: bottom - top + 1,
                    });
                }
                0
            }
            WM_COMMAND => {
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    win.events.push(Win32SkinEvent::Menu {
                        item_id: loword(w_param),
                    });
                }
                0
            }
            WM_MOUSEMOVE => {
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    let x = get_x_lparam(l_param) + win.left;
                    let y = get_y_lparam(l_param) + win.top;
                    win.events.push(Win32SkinEvent::Motion { x, y });
                }
                0
            }
            WM_MOUSELEAVE => {
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    win.events.push(Win32SkinEvent::Leave);
                }
                0
            }
            WM_MOUSEWHEEL => {
                let mod_flags = self.get_mod(w_param);
                let direction = if get_wheel_delta_wparam(w_param) > 0 {
                    ScrollDirection::Up
                } else {
                    ScrollDirection::Down
                };
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    let x = get_x_lparam(l_param) - win.left;
                    let y = get_y_lparam(l_param) - win.top;
                    win.events.push(Win32SkinEvent::Scroll {
                        x,
                        y,
                        direction,
                        mod_flags,
                    });
                }
                0
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let mod_flags = self.get_mod(w_param);
                let button = if msg == WM_LBUTTONDOWN {
                    MouseButton::Left
                } else {
                    MouseButton::Right
                };
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    win.captured = true;
                    win.events.push(Win32SkinEvent::Mouse {
                        x: get_x_lparam(l_param),
                        y: get_y_lparam(l_param),
                        button,
                        action: MouseAction::Down,
                        mod_flags,
                    });
                }
                0
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDBLCLK => {
                let mod_flags = self.get_mod(w_param);
                let (button, action) = match msg {
                    WM_LBUTTONUP => (MouseButton::Left, MouseAction::Up),
                    WM_RBUTTONUP => (MouseButton::Right, MouseAction::Up),
                    WM_LBUTTONDBLCLK => (MouseButton::Left, MouseAction::DblClick),
                    _ => (MouseButton::Right, MouseAction::DblClick),
                };
                if let Some(win) = self.windows.get_mut(&hwnd) {
                    win.captured = false;
                    win.events.push(Win32SkinEvent::Mouse {
                        x: get_x_lparam(l_param),
                        y: get_y_lparam(l_param),
                        button,
                        action,
                        mod_flags,
                    });
                }
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let vk = w_param as i32;
                let mut key = self.lookup_virt_key(vk).unwrap_or(KEY_UNSET);
                if key == KEY_UNSET {
                    if let Some(&ch) = self.ascii_key_map.get(&vk) {
                        key = ch.to_ascii_lowercase() as i32;
                    } else if (b'A' as i32..=b'Z' as i32).contains(&vk)
                        || (b'0' as i32..=b'9' as i32).contains(&vk)
                    {
                        key = (vk as u8).to_ascii_lowercase() as i32;
                    }
                }

                if key != KEY_UNSET {
                    let action = if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        KeyAction::Down
                    } else {
                        KeyAction::Up
                    };
                    let mod_flags = self.key_mod_state;
                    if let Some(win) = self.windows.get_mut(&hwnd) {
                        win.events.push(Win32SkinEvent::Key {
                            key,
                            action,
                            mod_flags,
                        });
                    }
                }
                0
            }
            _ => {
                self.def_window_proc_log.push(Win32Msg {
                    hwnd,
                    msg,
                    w_param,
                    l_param,
                });
                0
            }
        }
    }
}

impl OsLoop for Win32Loop {
    /// Drain queued Win32 messages until `WM_QUIT` or `exit()` is requested.
    fn run(&mut self) -> VlcResult<()> {
        if self.running {
            return Err(VlcError::Generic("Win32Loop is already running".into()));
        }
        self.running = true;
        self.exit_requested = false;

        while !self.exit_requested {
            let Some(msg) = self.message_queue.pop_front() else {
                break;
            };
            if msg.msg == WM_QUIT {
                self.exit_requested = true;
                break;
            }
            self.process_event(msg.hwnd, msg.msg, msg.w_param, msg.l_param);
        }

        self.running = false;
        Ok(())
    }

    /// Post quit and request loop exit (`Win32Loop::exit`).
    fn exit(&mut self) {
        self.exit_requested = true;
        self.message_queue.push_back(Win32Msg {
            hwnd: 0,
            msg: WM_QUIT,
            w_param: 0,
            l_param: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_lparam(x: i16, y: i16) -> LParam {
        (((y as u16) as isize) << 16) | ((x as u16) as isize)
    }

    #[test]
    fn instance_and_destroy_lifecycle() {
        let mut intf = Win32IntfState::new(42);
        assert_eq!(Win32Loop::destroy(&mut intf), Err(VlcError::NoObj));

        let loop_ref = Win32Loop::instance(&mut intf);
        assert_eq!(loop_ref.intf_id(), 42);
        assert_eq!(loop_ref.lookup_virt_key(VK_F1), Some(key_f(1)));
        assert_eq!(loop_ref.lookup_virt_key(VK_F24), Some(key_f(24)));
        assert_eq!(loop_ref.lookup_virt_key(VK_ESCAPE), Some(KEY_ESC));
        assert_eq!(
            loop_ref.lookup_virt_key(VK_MEDIA_PLAY_PAUSE),
            Some(KEY_MEDIA_PLAY_PAUSE)
        );

        assert_eq!(Win32Loop::destroy(&mut intf), Ok(()));
        assert!(intf.os_loop.is_none());
    }

    #[test]
    fn modifier_extraction_and_mouse_dispatch() {
        let mut win_loop = Win32Loop::new(1);
        let hwnd: Hwnd = 0x1001;
        win_loop.register_window(
            hwnd,
            Win32WindowState {
                left: 100,
                top: 50,
                paint_rect: [0, 0, 10, 20],
                captured: false,
                events: Vec::new(),
            },
        );

        assert_eq!(win_loop.get_mod(0), K_MOD_NONE);
        assert_eq!(
            win_loop.get_mod(MK_CONTROL | MK_SHIFT),
            K_MOD_CTRL | K_MOD_SHIFT
        );

        win_loop.process_event(
            hwnd,
            WM_LBUTTONDOWN,
            MK_CONTROL,
            pack_lparam(-12, 34),
        );
        assert!(win_loop.window(hwnd).unwrap().captured);

        win_loop.process_event(hwnd, WM_MOUSEMOVE, 0, pack_lparam(5, 10));
        win_loop.process_event(
            hwnd,
            WM_MOUSEWHEEL,
            ((120_i16 as u16 as usize) << 16) | MK_SHIFT,
            pack_lparam(150, 90),
        );
        win_loop.process_event(hwnd, WM_LBUTTONUP, 0, pack_lparam(5, 10));

        let win = win_loop.window(hwnd).unwrap();
        assert!(!win.captured);
        assert_eq!(
            win.events,
            vec![
                Win32SkinEvent::Mouse {
                    x: -12,
                    y: 34,
                    button: MouseButton::Left,
                    action: MouseAction::Down,
                    mod_flags: K_MOD_CTRL,
                },
                Win32SkinEvent::Motion { x: 105, y: 60 },
                Win32SkinEvent::Scroll {
                    x: 50,
                    y: 40,
                    direction: ScrollDirection::Up,
                    mod_flags: K_MOD_SHIFT,
                },
                Win32SkinEvent::Mouse {
                    x: 5,
                    y: 10,
                    button: MouseButton::Left,
                    action: MouseAction::Up,
                    mod_flags: K_MOD_NONE,
                },
            ]
        );
    }

    #[test]
    fn key_translation_and_run_exit_loop() {
        let mut win_loop = Win32Loop::new(7);
        let hwnd: Hwnd = 0x2002;
        win_loop.register_window(hwnd, Win32WindowState::default());
        win_loop.set_key_modifiers(K_MOD_ALT | K_MOD_CTRL);

        win_loop.post_message(Win32Msg {
            hwnd,
            msg: WM_KEYDOWN,
            w_param: VK_LEFT as WParam,
            l_param: 0,
        });
        win_loop.post_message(Win32Msg {
            hwnd,
            msg: WM_KEYUP,
            w_param: b'K' as WParam,
            l_param: 0,
        });
        win_loop.post_message(Win32Msg {
            hwnd,
            msg: WM_QUIT,
            w_param: 0,
            l_param: 0,
        });
        // Message after WM_QUIT must not be processed.
        win_loop.post_message(Win32Msg {
            hwnd,
            msg: WM_MOUSELEAVE,
            w_param: 0,
            l_param: 0,
        });

        assert_eq!(win_loop.run(), Ok(()));
        assert!(!win_loop.is_running());
        assert!(win_loop.is_exit_requested());

        let events = &win_loop.window(hwnd).unwrap().events;
        assert_eq!(
            events,
            &[
                Win32SkinEvent::Key {
                    key: KEY_LEFT,
                    action: KeyAction::Down,
                    mod_flags: K_MOD_ALT | K_MOD_CTRL,
                },
                Win32SkinEvent::Key {
                    key: b'k' as i32,
                    action: KeyAction::Up,
                    mod_flags: K_MOD_ALT | K_MOD_CTRL,
                },
            ]
        );

        win_loop.exit();
        assert!(win_loop.is_exit_requested());
    }
}
