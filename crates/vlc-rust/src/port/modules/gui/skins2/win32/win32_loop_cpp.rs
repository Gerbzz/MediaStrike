//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_loop.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_loop.cpp` (and `win32_loop.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Windows virtual-key codes mapped in `Win32Loop::Win32Loop`.
pub const VK_RETURN: u32 = 0x0D;
pub const VK_SHIFT: u32 = 0x10;
pub const VK_CONTROL: u32 = 0x11;
pub const VK_MENU: u32 = 0x12;
pub const VK_ESCAPE: u32 = 0x1B;
pub const VK_SPACE: u32 = 0x20;
pub const VK_PRIOR: u32 = 0x21;
pub const VK_NEXT: u32 = 0x22;
pub const VK_END: u32 = 0x23;
pub const VK_HOME: u32 = 0x24;
pub const VK_LEFT: u32 = 0x25;
pub const VK_UP: u32 = 0x26;
pub const VK_RIGHT: u32 = 0x27;
pub const VK_DOWN: u32 = 0x28;
pub const VK_INSERT: u32 = 0x2D;
pub const VK_DELETE: u32 = 0x2E;
pub const VK_F1: u32 = 0x70;
pub const VK_F2: u32 = 0x71;
pub const VK_F3: u32 = 0x72;
pub const VK_F4: u32 = 0x73;
pub const VK_F5: u32 = 0x74;
pub const VK_F6: u32 = 0x75;
pub const VK_F7: u32 = 0x76;
pub const VK_F8: u32 = 0x77;
pub const VK_F9: u32 = 0x78;
pub const VK_F10: u32 = 0x79;
pub const VK_F11: u32 = 0x7A;
pub const VK_F12: u32 = 0x7B;
pub const VK_F13: u32 = 0x7C;
pub const VK_F14: u32 = 0x7D;
pub const VK_F15: u32 = 0x7E;
pub const VK_F16: u32 = 0x7F;
pub const VK_F17: u32 = 0x80;
pub const VK_F18: u32 = 0x81;
pub const VK_F19: u32 = 0x82;
pub const VK_F20: u32 = 0x83;
pub const VK_F21: u32 = 0x84;
pub const VK_F22: u32 = 0x85;
pub const VK_F23: u32 = 0x86;
pub const VK_F24: u32 = 0x87;
pub const VK_BROWSER_BACK: u32 = 0xA6;
pub const VK_BROWSER_FORWARD: u32 = 0xA7;
pub const VK_BROWSER_REFRESH: u32 = 0xA8;
pub const VK_BROWSER_STOP: u32 = 0xA9;
pub const VK_BROWSER_SEARCH: u32 = 0xAA;
pub const VK_BROWSER_FAVORITES: u32 = 0xAB;
pub const VK_BROWSER_HOME: u32 = 0xAC;
pub const VK_VOLUME_MUTE: u32 = 0xAD;
pub const VK_VOLUME_DOWN: u32 = 0xAE;
pub const VK_VOLUME_UP: u32 = 0xAF;
pub const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
pub const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
pub const VK_MEDIA_STOP: u32 = 0xB2;
pub const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;

/// Windows message identifiers handled by `Win32Loop::processEvent`.
pub const WM_PAINT: u32 = 0x000F;
pub const WM_QUIT: u32 = 0x0012;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_KEYUP: u32 = 0x0101;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_SYSKEYUP: u32 = 0x0105;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_RBUTTONDBLCLK: u32 = 0x0206;
pub const WM_MOUSEWHEEL: u32 = 0x020A;
pub const WM_MOUSELEAVE: u32 = 0x02A3;

/// Mouse modifier flags (`MK_*`) and tracking flags (`TME_*`).
pub const MK_SHIFT: usize = 0x0004;
pub const MK_CONTROL: usize = 0x0008;
pub const TME_LEAVE: u32 = 0x0000_0002;
pub const MAPVK_VK_TO_CHAR: u32 = 2;

/// VLC key modifier masks from `include/vlc_actions.h` and `evt_input.cpp`.
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

pub const K_MOD_NONE: u32 = 0;
pub const K_MOD_ALT: u32 = KEY_MODIFIER_ALT;
pub const K_MOD_SHIFT: u32 = KEY_MODIFIER_SHIFT;
pub const K_MOD_CTRL: u32 = KEY_MODIFIER_CTRL;
pub const K_MOD_META: u32 = KEY_MODIFIER_META;
pub const K_MOD_CMD: u32 = KEY_MODIFIER_COMMAND;

/// VLC key codes from `include/vlc_actions.h`.
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

/// Compute the VLC key code for function key `n` (`KEY_F(n)`).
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
pub const KEY_PAGEUP: u32 = 0x004C_0000;
pub const KEY_PAGEDOWN: u32 = 0x004D_0000;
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

/// Opaque Win32 window handle (`HWND`).
pub type Hwnd = u64;

/// Extract signed 16-bit X coordinate from `LPARAM` (`GET_X_LPARAM`).
pub const fn get_x_lparam(l_param: isize) -> i32 {
    (l_param as i16) as i32
}

/// Extract signed 16-bit Y coordinate from `LPARAM` (`GET_Y_LPARAM`).
pub const fn get_y_lparam(l_param: isize) -> i32 {
    ((l_param >> 16) as i16) as i32
}

/// Extract low-order 16-bit word from `WPARAM` (`LOWORD`).
pub const fn loword(w_param: usize) -> u16 {
    (w_param & 0xFFFF) as u16
}

/// Extract signed mouse wheel delta from `WPARAM` (`GET_WHEEL_DELTA_WPARAM`).
pub const fn get_wheel_delta_wparam(w_param: usize) -> i16 {
    ((w_param >> 16) & 0xFFFF) as i16
}

/// Pack signed 16-bit `(x, y)` coordinates into a Win32 `LPARAM`.
pub const fn pack_lparam(x: i16, y: i16) -> isize {
    ((((y as u16) as usize) << 16) | ((x as u16) as usize)) as isize
}

/// Pack a mouse wheel delta and key flags into a Win32 `WPARAM`.
pub const fn pack_wheel_wparam(delta: i16, key_flags: u16) -> usize {
    (((delta as u16) as usize) << 16) | (key_flags as usize)
}

/// Paint rectangle (`RECT`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaintRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Win32 `PAINTSTRUCT` subset used by `WM_PAINT`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaintStruct {
    pub rc_paint: PaintRect,
}

/// Win32 `TRACKMOUSEEVENT` descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackMouseEvent {
    pub cb_size: usize,
    pub dw_flags: u32,
    pub hwnd_track: Hwnd,
    pub dw_hover_time: u32,
}

/// Win32 message (`MSG`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Win32Msg {
    pub hwnd: Hwnd,
    pub msg: u32,
    pub w_param: usize,
    pub l_param: isize,
}

/// Key action (`EvtKey::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Down,
    Up,
}

/// Mouse button (`EvtMouse::ButtonType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse action (`EvtMouse::ActionType_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Scroll direction (`EvtScroll::Direction_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    Up,
    Down,
}

/// Typed skins2 events dispatched by `Win32Loop::processEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinEvent {
    Refresh {
        x_start: i32,
        y_start: i32,
        width: i32,
        height: i32,
    },
    Menu {
        item_id: i32,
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
        mod_mask: u32,
    },
    Mouse {
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
        mod_mask: u32,
    },
    Key {
        key: u32,
        action: KeyAction,
        mod_mask: u32,
    },
}

/// Minimal representation of a skins2 `GenericWindow` for event dispatch.
#[derive(Debug, Clone, Default)]
pub struct GenericWindow {
    pub hwnd: Hwnd,
    pub left: i32,
    pub top: i32,
    pub events: Vec<SkinEvent>,
}

impl GenericWindow {
    /// Create a new `GenericWindow` at `(left, top)`.
    pub fn new(hwnd: Hwnd, left: i32, top: i32) -> Self {
        Self {
            hwnd,
            left,
            top,
            events: Vec::new(),
        }
    }

    /// Window left coordinate (`getLeft()`).
    pub fn left(&self) -> i32 {
        self.left
    }

    /// Window top coordinate (`getTop()`).
    pub fn top(&self) -> i32 {
        self.top
    }

    /// Process a skins2 event (`processEvent`).
    pub fn process_event(&mut self, event: SkinEvent) {
        self.events.push(event);
    }
}

/// Pure-Rust Win32 platform host abstraction replacing direct Win32 GDI/USER32 calls.
pub trait Win32Host {
    fn get_message(&mut self) -> Option<Win32Msg>;
    fn translate_message(&mut self, _msg: &Win32Msg) {}
    fn post_quit_message(&mut self, exit_code: i32);
    fn begin_paint(&mut self, hwnd: Hwnd) -> PaintStruct;
    fn end_paint(&mut self, hwnd: Hwnd, paint: &PaintStruct);
    fn track_mouse_event(&mut self, track: &TrackMouseEvent);
    fn set_capture(&mut self, hwnd: Hwnd);
    fn release_capture(&mut self);
    fn map_virtual_key(&self, code: u32, map_type: u32) -> u32;
    fn is_key_down(&self, virt_key: u32) -> bool;
    fn def_window_proc(&mut self, _hwnd: Hwnd, _msg: u32, _w_param: usize, _l_param: isize) -> isize {
        0
    }
    fn window_mut(&mut self, hwnd: Hwnd) -> Option<&mut GenericWindow>;
}

/// Deterministic in-memory `Win32Host` implementation for pure-Rust execution and testing.
#[derive(Debug, Default)]
pub struct MemoryWin32Host {
    pub windows: HashMap<Hwnd, GenericWindow>,
    pub queue: VecDeque<Win32Msg>,
    pub paint_rects: HashMap<Hwnd, PaintRect>,
    pub char_map: HashMap<u32, u32>,
    pub pressed_keys: HashMap<u32, bool>,
    pub captured_hwnd: Option<Hwnd>,
    pub tracked_events: Vec<TrackMouseEvent>,
    pub quit_code: Option<i32>,
    pub default_proc_calls: usize,
}

impl MemoryWin32Host {
    /// Create an empty `MemoryWin32Host`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a window in `m_windowMap`.
    pub fn insert_window(&mut self, window: GenericWindow) {
        self.windows.insert(window.hwnd, window);
    }

    /// Queue a message for `Win32Loop::run`.
    pub fn push_message(&mut self, msg: Win32Msg) {
        self.queue.push_back(msg);
    }
}

impl Win32Host for MemoryWin32Host {
    fn get_message(&mut self) -> Option<Win32Msg> {
        let msg = self.queue.pop_front()?;
        if msg.msg == WM_QUIT {
            self.quit_code = Some(msg.w_param as i32);
            None
        } else {
            Some(msg)
        }
    }

    fn post_quit_message(&mut self, exit_code: i32) {
        self.quit_code = Some(exit_code);
        self.queue.push_back(Win32Msg {
            hwnd: 0,
            msg: WM_QUIT,
            w_param: exit_code as usize,
            l_param: 0,
        });
    }

    fn begin_paint(&mut self, hwnd: Hwnd) -> PaintStruct {
        let rc_paint = self.paint_rects.get(&hwnd).copied().unwrap_or_default();
        PaintStruct { rc_paint }
    }

    fn end_paint(&mut self, _hwnd: Hwnd, _paint: &PaintStruct) {}

    fn track_mouse_event(&mut self, track: &TrackMouseEvent) {
        self.tracked_events.push(*track);
    }

    fn set_capture(&mut self, hwnd: Hwnd) {
        self.captured_hwnd = Some(hwnd);
    }

    fn release_capture(&mut self) {
        self.captured_hwnd = None;
    }

    fn map_virtual_key(&self, code: u32, map_type: u32) -> u32 {
        if map_type == MAPVK_VK_TO_CHAR {
            self.char_map.get(&code).copied().unwrap_or(0)
        } else {
            0
        }
    }

    fn is_key_down(&self, virt_key: u32) -> bool {
        self.pressed_keys.get(&virt_key).copied().unwrap_or(false)
    }

    fn def_window_proc(&mut self, _hwnd: Hwnd, _msg: u32, _w_param: usize, _l_param: isize) -> isize {
        self.default_proc_calls += 1;
        1
    }

    fn window_mut(&mut self, hwnd: Hwnd) -> Option<&mut GenericWindow> {
        self.windows.get_mut(&hwnd)
    }
}

/// Interface thread system state holding the singleton `Win32Loop`.
#[derive(Debug, Default)]
pub struct IntfSys {
    pub os_loop: Option<Win32Loop>,
}

/// Main Win32 skins2 event loop (`Win32Loop` in `win32_loop.cpp`).
#[derive(Debug, Clone)]
pub struct Win32Loop {
    intf_id: usize,
    virt_key_to_vlc_key: HashMap<u32, u32>,
}

impl Win32Loop {
    /// Construct a `Win32Loop` and populate `virtKeyToVlcKey`.
    pub fn new(intf_id: usize) -> Self {
        let mut map = HashMap::with_capacity(52);
        map.insert(VK_F1, KEY_F1);
        map.insert(VK_F2, KEY_F2);
        map.insert(VK_F3, KEY_F3);
        map.insert(VK_F4, KEY_F4);
        map.insert(VK_F5, KEY_F5);
        map.insert(VK_F6, KEY_F6);
        map.insert(VK_F7, KEY_F7);
        map.insert(VK_F8, KEY_F8);
        map.insert(VK_F9, KEY_F9);
        map.insert(VK_F10, KEY_F10);
        map.insert(VK_F11, KEY_F11);
        map.insert(VK_F12, KEY_F12);
        map.insert(VK_F13, key_f(13));
        map.insert(VK_F14, key_f(14));
        map.insert(VK_F15, key_f(15));
        map.insert(VK_F16, key_f(16));
        map.insert(VK_F17, key_f(17));
        map.insert(VK_F18, key_f(18));
        map.insert(VK_F19, key_f(19));
        map.insert(VK_F20, key_f(20));
        map.insert(VK_F21, key_f(21));
        map.insert(VK_F22, key_f(22));
        map.insert(VK_F23, key_f(23));
        map.insert(VK_F24, key_f(24));
        map.insert(VK_RETURN, KEY_ENTER);
        map.insert(VK_SPACE, u32::from(b' '));
        map.insert(VK_ESCAPE, KEY_ESC);
        map.insert(VK_LEFT, KEY_LEFT);
        map.insert(VK_RIGHT, KEY_RIGHT);
        map.insert(VK_UP, KEY_UP);
        map.insert(VK_DOWN, KEY_DOWN);
        map.insert(VK_INSERT, KEY_INSERT);
        map.insert(VK_DELETE, KEY_DELETE);
        map.insert(VK_HOME, KEY_HOME);
        map.insert(VK_END, KEY_END);
        map.insert(VK_PRIOR, KEY_PAGEUP);
        map.insert(VK_NEXT, KEY_PAGEDOWN);
        map.insert(VK_BROWSER_BACK, KEY_BROWSER_BACK);
        map.insert(VK_BROWSER_FORWARD, KEY_BROWSER_FORWARD);
        map.insert(VK_BROWSER_REFRESH, KEY_BROWSER_REFRESH);
        map.insert(VK_BROWSER_STOP, KEY_BROWSER_STOP);
        map.insert(VK_BROWSER_SEARCH, KEY_BROWSER_SEARCH);
        map.insert(VK_BROWSER_FAVORITES, KEY_BROWSER_FAVORITES);
        map.insert(VK_BROWSER_HOME, KEY_BROWSER_HOME);
        map.insert(VK_VOLUME_MUTE, KEY_VOLUME_MUTE);
        map.insert(VK_VOLUME_DOWN, KEY_VOLUME_DOWN);
        map.insert(VK_VOLUME_UP, KEY_VOLUME_UP);
        map.insert(VK_MEDIA_NEXT_TRACK, KEY_MEDIA_NEXT_TRACK);
        map.insert(VK_MEDIA_PREV_TRACK, KEY_MEDIA_PREV_TRACK);
        map.insert(VK_MEDIA_STOP, KEY_MEDIA_STOP);
        map.insert(VK_MEDIA_PLAY_PAUSE, KEY_MEDIA_PLAY_PAUSE);

        Self {
            intf_id,
            virt_key_to_vlc_key: map,
        }
    }

    /// Return the interface identifier (`getIntf()`).
    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Look up a virtual key code in `virtKeyToVlcKey`.
    pub fn lookup_virt_key(&self, virt_key: u32) -> Option<u32> {
        self.virt_key_to_vlc_key.get(&virt_key).copied()
    }

    /// Get or create the `Win32Loop` instance stored on `IntfSys` (`Win32Loop::instance`).
    pub fn instance(sys: &mut IntfSys, intf_id: usize) -> &mut Win32Loop {
        sys.os_loop.get_or_insert_with(|| Win32Loop::new(intf_id))
    }

    /// Destroy the `Win32Loop` instance stored on `IntfSys` (`Win32Loop::destroy`).
    pub fn destroy(sys: &mut IntfSys) -> VlcResult<()> {
        if sys.os_loop.is_none() {
            return Err(VlcError::NoObj);
        }
        sys.os_loop = None;
        Ok(())
    }

    /// Enter the event loop (`Win32Loop::run`), dispatching messages until `WM_QUIT` or queue end.
    pub fn run(&self, host: &mut dyn Win32Host) -> usize {
        let mut dispatched = 0usize;
        while let Some(msg) = host.get_message() {
            host.translate_message(&msg);
            let _ = self.process_event(host, msg.hwnd, msg.msg, msg.w_param, msg.l_param);
            dispatched += 1;
        }
        dispatched
    }

    /// Exit the main loop (`Win32Loop::exit`).
    pub fn exit(&self, host: &mut dyn Win32Host) {
        host.post_quit_message(0);
    }

    /// Helper function to extract mouse/wheel modifier flags from `WPARAM` (`Win32Loop::getMod`).
    pub fn get_mod(&self, w_param: usize) -> u32 {
        let mut mod_mask = K_MOD_NONE;
        if (w_param & MK_CONTROL) != 0 {
            mod_mask |= K_MOD_CTRL;
        }
        if (w_param & MK_SHIFT) != 0 {
            mod_mask |= K_MOD_SHIFT;
        }
        mod_mask
    }

    /// Window procedure callback dispatcher (`Win32Loop::processEvent`).
    pub fn process_event(
        &self,
        host: &mut dyn Win32Host,
        hwnd: Hwnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        match self.try_process_event(host, hwnd, msg, w_param, l_param) {
            Ok(res) => res,
            Err(_) => host.def_window_proc(hwnd, msg, w_param, l_param),
        }
    }

    /// Checked window procedure callback returning `Err(VlcError::NoObj)` if `hwnd` is unknown.
    pub fn try_process_event(
        &self,
        host: &mut dyn Win32Host,
        hwnd: Hwnd,
        msg: u32,
        w_param: usize,
        l_param: isize,
    ) -> VlcResult<isize> {
        if host.window_mut(hwnd).is_none() {
            return Err(VlcError::NoObj);
        }

        match msg {
            WM_PAINT => {
                let infos = host.begin_paint(hwnd);
                let width = infos.rc_paint.right - infos.rc_paint.left + 1;
                let height = infos.rc_paint.bottom - infos.rc_paint.top + 1;
                let evt = SkinEvent::Refresh {
                    x_start: infos.rc_paint.left,
                    y_start: infos.rc_paint.top,
                    width,
                    height,
                };
                if let Some(win) = host.window_mut(hwnd) {
                    win.process_event(evt);
                }
                host.end_paint(hwnd, &infos);
                Ok(0)
            }
            WM_COMMAND => {
                let evt = SkinEvent::Menu {
                    item_id: i32::from(loword(w_param)),
                };
                if let Some(win) = host.window_mut(hwnd) {
                    win.process_event(evt);
                }
                Ok(0)
            }
            WM_MOUSEMOVE => {
                let track = TrackMouseEvent {
                    cb_size: std::mem::size_of::<TrackMouseEvent>(),
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 1,
                };
                host.track_mouse_event(&track);
                if let Some(win) = host.window_mut(hwnd) {
                    let x = get_x_lparam(l_param) + win.left();
                    let y = get_y_lparam(l_param) + win.top();
                    win.process_event(SkinEvent::Motion { x, y });
                }
                Ok(0)
            }
            WM_MOUSELEAVE => {
                if let Some(win) = host.window_mut(hwnd) {
                    win.process_event(SkinEvent::Leave);
                }
                Ok(0)
            }
            WM_MOUSEWHEEL => {
                let mod_mask = self.get_mod(w_param);
                let direction = if get_wheel_delta_wparam(w_param) > 0 {
                    ScrollDirection::Up
                } else {
                    ScrollDirection::Down
                };
                if let Some(win) = host.window_mut(hwnd) {
                    let x = get_x_lparam(l_param) - win.left();
                    let y = get_y_lparam(l_param) - win.top();
                    win.process_event(SkinEvent::Scroll {
                        x,
                        y,
                        direction,
                        mod_mask,
                    });
                }
                Ok(0)
            }
            WM_LBUTTONDOWN => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Left, MouseAction::Down, true),
            WM_RBUTTONDOWN => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Right, MouseAction::Down, true),
            WM_LBUTTONUP => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Left, MouseAction::Up, false),
            WM_RBUTTONUP => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Right, MouseAction::Up, false),
            WM_LBUTTONDBLCLK => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Left, MouseAction::DblClick, false),
            WM_RBUTTONDBLCLK => self.dispatch_mouse(host, hwnd, w_param, l_param, MouseButton::Right, MouseAction::DblClick, false),
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
                let mut key = self.lookup_virt_key(w_param as u32).unwrap_or(0);
                if key == 0 {
                    let mapped = host.map_virtual_key(w_param as u32, MAPVK_VK_TO_CHAR);
                    key = u32::from((mapped as u8).to_ascii_lowercase());
                }
                if key != 0 {
                    let mut mod_mask = K_MOD_NONE;
                    if host.is_key_down(VK_CONTROL) {
                        mod_mask |= K_MOD_CTRL;
                    }
                    if host.is_key_down(VK_SHIFT) {
                        mod_mask |= K_MOD_SHIFT;
                    }
                    if host.is_key_down(VK_MENU) {
                        mod_mask |= K_MOD_ALT;
                    }
                    let action = if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                        KeyAction::Down
                    } else {
                        KeyAction::Up
                    };
                    if let Some(win) = host.window_mut(hwnd) {
                        win.process_event(SkinEvent::Key {
                            key,
                            action,
                            mod_mask,
                        });
                    }
                }
                Ok(0)
            }
            _ => Ok(host.def_window_proc(hwnd, msg, w_param, l_param)),
        }
    }

    fn dispatch_mouse(
        &self,
        host: &mut dyn Win32Host,
        hwnd: Hwnd,
        w_param: usize,
        l_param: isize,
        button: MouseButton,
        action: MouseAction,
        capture: bool,
    ) -> VlcResult<isize> {
        if capture {
            host.set_capture(hwnd);
        } else {
            host.release_capture();
        }
        let mod_mask = self.get_mod(w_param);
        let x = get_x_lparam(l_param);
        let y = get_y_lparam(l_param);
        if let Some(win) = host.window_mut(hwnd) {
            win.process_event(SkinEvent::Mouse {
                x,
                y,
                button,
                action,
                mod_mask,
            });
        }
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_key_table_and_lparam_helpers() {
        let loop_inst = Win32Loop::new(42);
        assert_eq!(loop_inst.intf_id(), 42);
        assert_eq!(loop_inst.lookup_virt_key(VK_F1), Some(KEY_F1));
        assert_eq!(loop_inst.lookup_virt_key(VK_F13), Some(key_f(13)));
        assert_eq!(loop_inst.lookup_virt_key(VK_F24), Some(key_f(24)));
        assert_eq!(loop_inst.lookup_virt_key(VK_RETURN), Some(KEY_ENTER));
        assert_eq!(loop_inst.lookup_virt_key(VK_SPACE), Some(u32::from(b' ')));
        assert_eq!(loop_inst.lookup_virt_key(VK_ESCAPE), Some(KEY_ESC));
        assert_eq!(loop_inst.lookup_virt_key(VK_MEDIA_PLAY_PAUSE), Some(KEY_MEDIA_PLAY_PAUSE));

        let lp = pack_lparam(-25, 310);
        assert_eq!(get_x_lparam(lp), -25);
        assert_eq!(get_y_lparam(lp), 310);
        assert_eq!(get_wheel_delta_wparam(pack_wheel_wparam(-120, 0)), -120);
        assert_eq!(get_wheel_delta_wparam(pack_wheel_wparam(120, 0)), 120);
    }

    #[test]
    fn paint_mouse_wheel_and_capture_events() {
        let loop_inst = Win32Loop::new(1);
        let mut host = MemoryWin32Host::new();
        let hwnd = 0x1001;
        host.insert_window(GenericWindow::new(hwnd, 100, 200));
        host.paint_rects.insert(
            hwnd,
            PaintRect {
                left: 10,
                top: 20,
                right: 30,
                bottom: 50,
            },
        );

        assert_eq!(loop_inst.process_event(&mut host, hwnd, WM_PAINT, 0, 0), 0);
        assert_eq!(
            loop_inst.process_event(&mut host, hwnd, WM_MOUSEMOVE, 0, pack_lparam(15, 25)),
            0
        );
        assert_eq!(host.tracked_events.len(), 1);
        assert_eq!(host.tracked_events[0].dw_flags, TME_LEAVE);

        assert_eq!(
            loop_inst.process_event(
                &mut host,
                hwnd,
                WM_MOUSEWHEEL,
                pack_wheel_wparam(120, (MK_CONTROL | MK_SHIFT) as u16),
                pack_lparam(150, 260)
            ),
            0
        );
        assert_eq!(
            loop_inst.process_event(&mut host, hwnd, WM_LBUTTONDOWN, MK_CONTROL, pack_lparam(5, 6)),
            0
        );
        assert_eq!(host.captured_hwnd, Some(hwnd));
        assert_eq!(
            loop_inst.process_event(&mut host, hwnd, WM_LBUTTONUP, 0, pack_lparam(5, 6)),
            0
        );
        assert_eq!(host.captured_hwnd, None);

        let events = &host.windows.get(&hwnd).unwrap().events;
        assert_eq!(
            events,
            &[
                SkinEvent::Refresh {
                    x_start: 10,
                    y_start: 20,
                    width: 21,
                    height: 31,
                },
                SkinEvent::Motion { x: 115, y: 225 },
                SkinEvent::Scroll {
                    x: 50,
                    y: 60,
                    direction: ScrollDirection::Up,
                    mod_mask: K_MOD_CTRL | K_MOD_SHIFT,
                },
                SkinEvent::Mouse {
                    x: 5,
                    y: 6,
                    button: MouseButton::Left,
                    action: MouseAction::Down,
                    mod_mask: K_MOD_CTRL,
                },
                SkinEvent::Mouse {
                    x: 5,
                    y: 6,
                    button: MouseButton::Left,
                    action: MouseAction::Up,
                    mod_mask: K_MOD_NONE,
                },
            ]
        );
    }

    #[test]
    fn key_events_lookup_ascii_fallback_and_modifiers() {
        let loop_inst = Win32Loop::new(7);
        let mut host = MemoryWin32Host::new();
        let hwnd = 0x2002;
        host.insert_window(GenericWindow::new(hwnd, 0, 0));
        host.char_map.insert(0x41, u32::from(b'A'));
        host.pressed_keys.insert(VK_CONTROL, true);
        host.pressed_keys.insert(VK_MENU, true);

        assert_eq!(loop_inst.process_event(&mut host, hwnd, WM_KEYDOWN, 0x41, 0), 0);
        assert_eq!(loop_inst.process_event(&mut host, hwnd, WM_SYSKEYUP, VK_F4 as usize, 0), 0);
        // Unmapped virtual key with MapVirtualKey returning 0 emits no event.
        assert_eq!(loop_inst.process_event(&mut host, hwnd, WM_KEYDOWN, 0xFF, 0), 0);

        let events = &host.windows.get(&hwnd).unwrap().events;
        assert_eq!(
            events,
            &[
                SkinEvent::Key {
                    key: u32::from(b'a'),
                    action: KeyAction::Down,
                    mod_mask: K_MOD_CTRL | K_MOD_ALT,
                },
                SkinEvent::Key {
                    key: KEY_F4,
                    action: KeyAction::Up,
                    mod_mask: K_MOD_CTRL | K_MOD_ALT,
                },
            ]
        );
    }

    #[test]
    fn instance_lifecycle_and_run_until_quit() {
        let mut sys = IntfSys::default();
        assert_eq!(Win32Loop::destroy(&mut sys), Err(VlcError::NoObj));

        let hwnd = 0x3003;
        let mut host = MemoryWin32Host::new();
        host.insert_window(GenericWindow::new(hwnd, 0, 0));
        host.push_message(Win32Msg {
            hwnd,
            msg: WM_COMMAND,
            w_param: 0x0001_002A,
            l_param: 0,
        });
        host.push_message(Win32Msg {
            hwnd,
            msg: WM_MOUSELEAVE,
            w_param: 0,
            l_param: 0,
        });

        let loop_ref = Win32Loop::instance(&mut sys, 99).clone();
        loop_ref.exit(&mut host);
        let processed = loop_ref.run(&mut host);
        assert_eq!(processed, 2);
        assert_eq!(host.quit_code, Some(0));
        assert_eq!(
            host.windows.get(&hwnd).unwrap().events,
            vec![SkinEvent::Menu { item_id: 0x2A }, SkinEvent::Leave]
        );
        assert_eq!(Win32Loop::destroy(&mut sys), Ok(()));
    }
}
