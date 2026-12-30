//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_loop.cpp`
//! (and its companion interface `modules/gui/skins2/os2/os2_loop.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_loop.cpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later (crate dual provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the OS/2 Presentation Manager (PM) event loop (`OS2Loop`),
//! virtual-key to VLC key mapping, bottom-left to top-left coordinate inversion,
//! mouse capture/button/motion/leave handling, menu command dispatch, and
//! keyboard modifier decoding for skins2.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// OS/2 window handle (`HWND`).
pub type Hwnd = usize;
/// OS/2 presentation space handle (`HPS`).
pub type Hps = usize;
/// OS/2 message queue handle (`HMQ`).
pub type Hmq = usize;
/// OS/2 message parameter (`MPARAM`, 32-bit packed pair of 16-bit values).
pub type MParam = u32;
/// OS/2 message result (`MRESULT`).
pub type MResult = usize;

/// Null OS/2 handle (`NULLHANDLE`).
pub const NULLHANDLE: usize = 0;
/// Desktop window handle (`HWND_DESKTOP`).
pub const HWND_DESKTOP: Hwnd = 1;
/// Current thread's message queue (`HMQ_CURRENT`).
pub const HMQ_CURRENT: Hmq = 0;

// OS/2 Presentation Manager window messages (`pmwin.h`).
pub const WM_COMMAND: u32 = 0x0020;
pub const WM_PAINT: u32 = 0x0023;
pub const WM_QUIT: u32 = 0x002A;
pub const WM_MOUSEMOVE: u32 = 0x0070;
pub const WM_BUTTON1DOWN: u32 = 0x0071;
pub const WM_BUTTON1UP: u32 = 0x0072;
pub const WM_BUTTON1DBLCLK: u32 = 0x0073;
pub const WM_BUTTON2DOWN: u32 = 0x0074;
pub const WM_BUTTON2UP: u32 = 0x0075;
pub const WM_BUTTON2DBLCLK: u32 = 0x0076;
pub const WM_CHAR: u32 = 0x007A;
/// Defined in `os2_loop.cpp` when missing from OS/2 headers.
pub const WM_MOUSELEAVE: u32 = 0x041F;

// OS/2 PM keyboard character flags (`KC_*` in `fsFlags`).
pub const KC_CHAR: u16 = 0x0001;
pub const KC_VIRTUALKEY: u16 = 0x0002;
pub const KC_SCANCODE: u16 = 0x0004;
pub const KC_SHIFT: u16 = 0x0008;
pub const KC_CTRL: u16 = 0x0010;
pub const KC_ALT: u16 = 0x0020;
pub const KC_KEYUP: u16 = 0x0040;

// OS/2 PM virtual key codes (`VK_*`) mapped in `OS2Loop::OS2Loop`.
pub const VK_NEWLINE: u16 = 0x06;
pub const VK_ESC: u16 = 0x0F;
pub const VK_SPACE: u16 = 0x10;
pub const VK_PAGEUP: u16 = 0x11;
pub const VK_PAGEDOWN: u16 = 0x12;
pub const VK_END: u16 = 0x13;
pub const VK_HOME: u16 = 0x14;
pub const VK_LEFT: u16 = 0x15;
pub const VK_UP: u16 = 0x16;
pub const VK_RIGHT: u16 = 0x17;
pub const VK_DOWN: u16 = 0x18;
pub const VK_INSERT: u16 = 0x1A;
pub const VK_DELETE: u16 = 0x1B;
pub const VK_ENTER: u16 = 0x1E;
pub const VK_F1: u16 = 0x20;
pub const VK_F2: u16 = 0x21;
pub const VK_F3: u16 = 0x22;
pub const VK_F4: u16 = 0x23;
pub const VK_F5: u16 = 0x24;
pub const VK_F6: u16 = 0x25;
pub const VK_F7: u16 = 0x26;
pub const VK_F8: u16 = 0x27;
pub const VK_F9: u16 = 0x28;
pub const VK_F10: u16 = 0x29;
pub const VK_F11: u16 = 0x2A;
pub const VK_F12: u16 = 0x2B;

// VLC key codes and modifiers from `include/vlc_actions.h` and `events/evt_input.cpp`.
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
pub const KEY_MODIFIER_META: i32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: i32 = 0x1000_0000;

pub const K_MOD_NONE: i32 = 0;
pub const K_MOD_ALT: i32 = KEY_MODIFIER_ALT;
pub const K_MOD_SHIFT: i32 = KEY_MODIFIER_SHIFT;
pub const K_MOD_CTRL: i32 = KEY_MODIFIER_CTRL;
pub const K_MOD_META: i32 = KEY_MODIFIER_META;
pub const K_MOD_CMD: i32 = KEY_MODIFIER_COMMAND;

pub const KEY_UNSET: i32 = 0x0000_0000;
pub const KEY_ENTER: i32 = 0x0000_000D;
pub const KEY_ESC: i32 = 0x0000_001B;
pub const KEY_LEFT: i32 = 0x0020_0000;
pub const KEY_RIGHT: i32 = 0x0021_0000;
pub const KEY_UP: i32 = 0x0022_0000;
pub const KEY_DOWN: i32 = 0x0023_0000;
pub const fn key_f(n: i32) -> i32 {
    0x0023_0000 + (n << 16)
}
pub const KEY_F1: i32 = key_f(1);
pub const KEY_F2: i32 = key_f(2);
pub const KEY_F3: i32 = key_f(3);
pub const KEY_F4: i32 = key_f(4);
pub const KEY_F5: i32 = key_f(5);
pub const KEY_F6: i32 = key_f(6);
pub const KEY_F7: i32 = key_f(7);
pub const KEY_F8: i32 = key_f(8);
pub const KEY_F9: i32 = key_f(9);
pub const KEY_F10: i32 = key_f(10);
pub const KEY_F11: i32 = key_f(11);
pub const KEY_F12: i32 = key_f(12);
pub const KEY_HOME: i32 = 0x0047_0000;
pub const KEY_END: i32 = 0x0048_0000;
pub const KEY_INSERT: i32 = 0x0049_0000;
pub const KEY_DELETE: i32 = 0x004A_0000;
pub const KEY_PAGEUP: i32 = 0x004C_0000;
pub const KEY_PAGEDOWN: i32 = 0x004D_0000;

/// Extract signed low 16-bit half (`SHORT1FROMMP(mp)`).
#[inline]
pub const fn short1_from_mp(mp: MParam) -> i16 {
    (mp & 0xFFFF) as u16 as i16
}

/// Extract signed high 16-bit half (`SHORT2FROMMP(mp)`).
#[inline]
pub const fn short2_from_mp(mp: MParam) -> i16 {
    ((mp >> 16) & 0xFFFF) as u16 as i16
}

/// Extract unsigned low 16-bit half (`USHORT` via `SHORT1FROMMP(mp)`).
#[inline]
pub const fn short1_from_mp_u16(mp: MParam) -> u16 {
    (mp & 0xFFFF) as u16
}

/// Extract unsigned high 16-bit half (`USHORT` via `SHORT2FROMMP(mp)`).
#[inline]
pub const fn short2_from_mp_u16(mp: MParam) -> u16 {
    ((mp >> 16) & 0xFFFF) as u16
}

/// Pack two 16-bit values into an `MParam` (`MPFROM2SHORT(s1, s2)`).
#[inline]
pub const fn mp_from_2short(s1: i16, s2: i16) -> MParam {
    ((s1 as u16 as u32) & 0xFFFF) | (((s2 as u16 as u32) & 0xFFFF) << 16)
}

/// Pack two unsigned 16-bit values into an `MParam`.
#[inline]
pub const fn mp_from_2ushort(u1: u16, u2: u16) -> MParam {
    (u1 as u32) | ((u2 as u32) << 16)
}

/// Convert a scalar boolean/long return value into `MResult` (`MRFROMLONG(l)`).
#[inline]
pub const fn mr_from_long(val: i32) -> MResult {
    val as isize as usize
}

/// Compute window-relative X coordinate (`GET_X_MP(mp)`).
#[inline]
pub const fn get_x_mp(mp: MParam) -> i32 {
    short1_from_mp(mp) as i32
}

/// Compute inverted window-relative Y coordinate (`GET_Y_MP(mp)`).
///
/// OS/2 Presentation Manager uses a bottom-left origin, whereas skins2 uses top-left.
#[inline]
pub const fn get_y_mp(mp: MParam, rcl: &Rectl) -> i32 {
    (rcl.y_top - 1) - (short2_from_mp(mp) as i32)
}

/// OS/2 rectangle (`RECTL`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rectl {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

/// OS/2 2D point (`POINTL`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pointl {
    pub x: i32,
    pub y: i32,
}

/// OS/2 queued message (`QMSG`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QMsg {
    pub hwnd: Hwnd,
    pub msg: u32,
    pub mp1: MParam,
    pub mp2: MParam,
    pub time: u32,
    pub ptl: Pointl,
}

/// Mouse button identifiers matching `EvtMouse::ButtonType_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Mouse action identifiers matching `EvtMouse::ActionType_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseAction {
    Down,
    Up,
    DblClick,
}

/// Key action identifiers matching `EvtKey::ActionType_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyAction {
    Down,
    Up,
}

/// Skins2 event types emitted by `OS2Loop::process_event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkinsEvent {
    Refresh {
        x: i32,
        y: i32,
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
    Mouse {
        x: i32,
        y: i32,
        button: MouseButton,
        action: MouseAction,
        modifiers: i32,
    },
    Key {
        key: i32,
        action: KeyAction,
        modifiers: i32,
    },
}

/// Host abstraction providing OS/2 PM API and `OS2Factory` services to `OS2Loop`.
pub trait OS2Host {
    /// Fetch the next queued message (`WinGetMsg`). Returns `None` on `WM_QUIT` or empty termination.
    fn get_msg(&mut self) -> Option<QMsg>;

    /// Dispatch a queued message to its target window procedure (`WinDispatchMsg`).
    fn dispatch_msg(&mut self, qmsg: &QMsg) -> MResult;

    /// Post `WM_QUIT` to the current message queue (`WinPostQueueMsg(HMQ_CURRENT, WM_QUIT, 0, 0)`).
    fn post_quit_msg(&mut self);

    /// Check whether `hwnd` is registered in `OS2Factory::m_windowMap`.
    fn has_window(&self, hwnd: Hwnd) -> bool;

    /// Query window bounds (`WinQueryWindowRect`).
    fn query_window_rect(&self, hwnd: Hwnd) -> Option<Rectl>;

    /// Begin painting `hwnd`, returning a presentation space handle and paint rectangle (`WinBeginPaint`).
    fn begin_paint(&mut self, hwnd: Hwnd) -> (Hps, Rectl);

    /// End painting (`WinEndPaint`).
    fn end_paint(&mut self, hps: Hps);

    /// Query pointer position in desktop coordinates (`WinQueryPointerPos(HWND_DESKTOP, &ptl)`).
    fn query_pointer_pos(&self) -> Pointl;

    /// Refresh the cursor using `OS2Factory::changeCursor(getCursorType())`.
    fn refresh_cursor(&mut self);

    /// Return screen height from `OS2Factory::getScreenHeight()`.
    fn screen_height(&self) -> i32;

    /// Set or release desktop mouse capture (`WinSetCapture(HWND_DESKTOP, hwnd)`).
    fn set_capture(&mut self, hwnd: Hwnd);

    /// Deliver a constructed skins2 event to `GenericWindow::processEvent`.
    fn dispatch_skin_event(&mut self, hwnd: Hwnd, event: SkinsEvent);

    /// Fallback default window procedure (`WinDefWindowProc`).
    fn def_window_proc(&mut self, hwnd: Hwnd, msg: u32, mp1: MParam, mp2: MParam) -> MResult;
}

/// Deterministic in-memory `OS2Host` implementation for simulation and testing.
#[derive(Debug, Default)]
pub struct InMemoryOS2Host {
    pub screen_height_px: i32,
    pub pointer_pos: Pointl,
    pub capture_hwnd: Hwnd,
    pub cursor_refreshes: usize,
    pub quit_posted: bool,
    pub windows: HashMap<Hwnd, Rectl>,
    pub paint_rects: HashMap<Hwnd, Rectl>,
    pub queue: VecDeque<QMsg>,
    pub dispatched_events: Vec<(Hwnd, SkinsEvent)>,
    pub default_proc_calls: Vec<(Hwnd, u32, MParam, MParam)>,
    pub active_paint_hps: Vec<Hps>,
    next_hps: Hps,
}

impl InMemoryOS2Host {
    pub fn new(screen_height_px: i32) -> Self {
        Self {
            screen_height_px,
            next_hps: 1,
            ..Self::default()
        }
    }

    pub fn register_window(&mut self, hwnd: Hwnd, rect: Rectl) {
        self.windows.insert(hwnd, rect);
    }

    pub fn push_msg(&mut self, qmsg: QMsg) {
        self.queue.push_back(qmsg);
    }
}

impl OS2Host for InMemoryOS2Host {
    fn get_msg(&mut self) -> Option<QMsg> {
        let qmsg = self.queue.pop_front()?;
        if qmsg.msg == WM_QUIT {
            None
        } else {
            Some(qmsg)
        }
    }

    fn dispatch_msg(&mut self, qmsg: &QMsg) -> MResult {
        self.def_window_proc(qmsg.hwnd, qmsg.msg, qmsg.mp1, qmsg.mp2)
    }

    fn post_quit_msg(&mut self) {
        self.quit_posted = true;
        self.queue.push_back(QMsg {
            hwnd: NULLHANDLE,
            msg: WM_QUIT,
            mp1: 0,
            mp2: 0,
            time: 0,
            ptl: Pointl::default(),
        });
    }

    fn has_window(&self, hwnd: Hwnd) -> bool {
        self.windows.contains_key(&hwnd)
    }

    fn query_window_rect(&self, hwnd: Hwnd) -> Option<Rectl> {
        self.windows.get(&hwnd).copied()
    }

    fn begin_paint(&mut self, hwnd: Hwnd) -> (Hps, Rectl) {
        let hps = self.next_hps;
        self.next_hps = self.next_hps.wrapping_add(1).max(1);
        self.active_paint_hps.push(hps);
        let rcl_paint = self
            .paint_rects
            .get(&hwnd)
            .copied()
            .or_else(|| self.windows.get(&hwnd).copied())
            .unwrap_or_default();
        (hps, rcl_paint)
    }

    fn end_paint(&mut self, hps: Hps) {
        if let Some(pos) = self.active_paint_hps.iter().rposition(|&h| h == hps) {
            self.active_paint_hps.remove(pos);
        }
    }

    fn query_pointer_pos(&self) -> Pointl {
        self.pointer_pos
    }

    fn refresh_cursor(&mut self) {
        self.cursor_refreshes += 1;
    }

    fn screen_height(&self) -> i32 {
        self.screen_height_px
    }

    fn set_capture(&mut self, hwnd: Hwnd) {
        self.capture_hwnd = hwnd;
    }

    fn dispatch_skin_event(&mut self, hwnd: Hwnd, event: SkinsEvent) {
        self.dispatched_events.push((hwnd, event));
    }

    fn def_window_proc(&mut self, hwnd: Hwnd, msg: u32, mp1: MParam, mp2: MParam) -> MResult {
        self.default_proc_calls.push((hwnd, msg, mp1, mp2));
        0
    }
}

/// Main event loop for OS/2 skins2 (`OS2Loop` in `os2_loop.hpp` / `os2_loop.cpp`).
#[derive(Debug, Clone)]
pub struct OS2Loop {
    /// Map associating non-ASCII OS/2 virtual key codes (`VK_*`) with internal VLC key codes.
    virt_key_to_vlc_key: HashMap<u16, i32>,
}

impl Default for OS2Loop {
    fn default() -> Self {
        Self::new()
    }
}

impl OS2Loop {
    /// Construct a new `OS2Loop` and populate the virtual-key translation table.
    pub fn new() -> Self {
        let mut virt_key_to_vlc_key = HashMap::with_capacity(26);
        virt_key_to_vlc_key.insert(VK_F1, KEY_F1);
        virt_key_to_vlc_key.insert(VK_F2, KEY_F2);
        virt_key_to_vlc_key.insert(VK_F3, KEY_F3);
        virt_key_to_vlc_key.insert(VK_F4, KEY_F4);
        virt_key_to_vlc_key.insert(VK_F5, KEY_F5);
        virt_key_to_vlc_key.insert(VK_F6, KEY_F6);
        virt_key_to_vlc_key.insert(VK_F7, KEY_F7);
        virt_key_to_vlc_key.insert(VK_F8, KEY_F8);
        virt_key_to_vlc_key.insert(VK_F9, KEY_F9);
        virt_key_to_vlc_key.insert(VK_F10, KEY_F10);
        virt_key_to_vlc_key.insert(VK_F11, KEY_F11);
        virt_key_to_vlc_key.insert(VK_F12, KEY_F12);
        virt_key_to_vlc_key.insert(VK_ENTER, KEY_ENTER);
        virt_key_to_vlc_key.insert(VK_NEWLINE, KEY_ENTER);
        virt_key_to_vlc_key.insert(VK_SPACE, b' ' as i32);
        virt_key_to_vlc_key.insert(VK_ESC, KEY_ESC);
        virt_key_to_vlc_key.insert(VK_LEFT, KEY_LEFT);
        virt_key_to_vlc_key.insert(VK_RIGHT, KEY_RIGHT);
        virt_key_to_vlc_key.insert(VK_UP, KEY_UP);
        virt_key_to_vlc_key.insert(VK_DOWN, KEY_DOWN);
        virt_key_to_vlc_key.insert(VK_INSERT, KEY_INSERT);
        virt_key_to_vlc_key.insert(VK_DELETE, KEY_DELETE);
        virt_key_to_vlc_key.insert(VK_HOME, KEY_HOME);
        virt_key_to_vlc_key.insert(VK_END, KEY_END);
        virt_key_to_vlc_key.insert(VK_PAGEUP, KEY_PAGEUP);
        virt_key_to_vlc_key.insert(VK_PAGEDOWN, KEY_PAGEDOWN);
        Self {
            virt_key_to_vlc_key,
        }
    }

    /// Look up the VLC key code for an OS/2 virtual key (`VK_*`).
    pub fn lookup_virtual_key(&self, vk: u16) -> Option<i32> {
        self.virt_key_to_vlc_key.get(&vk).copied()
    }

    /// Enter the OS/2 PM message loop (`WinGetMsg` / `WinDispatchMsg`).
    pub fn run(&self, host: &mut dyn OS2Host) {
        while let Some(qmsg) = host.get_msg() {
            host.dispatch_msg(&qmsg);
        }
    }

    /// Exit the main loop by posting `WM_QUIT` (`OS2Loop::exit`).
    pub fn exit(&self, host: &mut dyn OS2Host) {
        host.post_quit_msg();
    }

    /// Process a window message (`OS2Loop::processEvent`), returning an error if the
    /// target window is not registered in the host's window map.
    pub fn try_process_event(
        &self,
        host: &mut dyn OS2Host,
        hwnd: Hwnd,
        msg: u32,
        mp1: MParam,
        mp2: MParam,
    ) -> VlcResult<MResult> {
        if !host.has_window(hwnd) {
            return Err(VlcError::NoObj);
        }
        Ok(self.process_event(host, hwnd, msg, mp1, mp2))
    }

    /// Process a window message (`OS2Loop::processEvent`).
    pub fn process_event(
        &self,
        host: &mut dyn OS2Host,
        hwnd: Hwnd,
        msg: u32,
        mp1: MParam,
        mp2: MParam,
    ) -> MResult {
        if !host.has_window(hwnd) {
            return host.def_window_proc(hwnd, msg, mp1, mp2);
        }

        // Query window rect to invert Y from OS/2 bottom-left to skins2 top-left.
        let rcl = host.query_window_rect(hwnd).unwrap_or_default();

        match msg {
            WM_PAINT => {
                let (hps, rcl_paint) = host.begin_paint(hwnd);
                let evt = SkinsEvent::Refresh {
                    x: rcl_paint.x_left,
                    // Find top and invert it
                    y: (rcl.y_top - 1) - (rcl_paint.y_top - 1),
                    width: rcl_paint.x_right - rcl_paint.x_left + 1,
                    height: rcl_paint.y_top - rcl_paint.y_bottom + 1,
                };
                host.dispatch_skin_event(hwnd, evt);
                host.end_paint(hps);
                0
            }
            WM_COMMAND => {
                let evt = SkinsEvent::Menu {
                    item_id: short1_from_mp_u16(mp1) as i32,
                };
                host.dispatch_skin_event(hwnd, evt);
                0
            }
            WM_MOUSEMOVE => {
                host.refresh_cursor();

                // Compute the absolute position of the mouse
                let ptl = host.query_pointer_pos();
                let x = ptl.x;
                let y = (host.screen_height() - 1) - ptl.y;
                host.dispatch_skin_event(hwnd, SkinsEvent::Motion { x, y });
                mr_from_long(1)
            }
            WM_MOUSELEAVE => {
                host.dispatch_skin_event(hwnd, SkinsEvent::Leave);
                mr_from_long(1)
            }
            WM_BUTTON1DOWN => self.handle_mouse_button(
                host,
                hwnd,
                hwnd,
                &rcl,
                mp1,
                mp2,
                MouseButton::Left,
                MouseAction::Down,
            ),
            WM_BUTTON2DOWN => self.handle_mouse_button(
                host,
                hwnd,
                hwnd,
                &rcl,
                mp1,
                mp2,
                MouseButton::Right,
                MouseAction::Down,
            ),
            WM_BUTTON1UP => self.handle_mouse_button(
                host,
                hwnd,
                NULLHANDLE,
                &rcl,
                mp1,
                mp2,
                MouseButton::Left,
                MouseAction::Up,
            ),
            WM_BUTTON2UP => self.handle_mouse_button(
                host,
                hwnd,
                NULLHANDLE,
                &rcl,
                mp1,
                mp2,
                MouseButton::Right,
                MouseAction::Up,
            ),
            WM_BUTTON1DBLCLK => self.handle_mouse_button(
                host,
                hwnd,
                NULLHANDLE,
                &rcl,
                mp1,
                mp2,
                MouseButton::Left,
                MouseAction::DblClick,
            ),
            WM_BUTTON2DBLCLK => self.handle_mouse_button(
                host,
                hwnd,
                NULLHANDLE,
                &rcl,
                mp1,
                mp2,
                MouseButton::Right,
                MouseAction::DblClick,
            ),
            WM_CHAR => {
                // Key events are processed here rather than translated so modifier
                // states remain available.
                let fs_flags = short1_from_mp_u16(mp1);
                let us_ch = short1_from_mp_u16(mp2);
                let us_vk = short2_from_mp_u16(mp2);

                let mut key = if (fs_flags & KC_VIRTUALKEY) != 0 {
                    self.virt_key_to_vlc_key.get(&us_vk).copied().unwrap_or(0)
                } else {
                    0
                };
                if key == 0 {
                    // Normal (ASCII) key
                    key = c_tolower(us_ch);
                }

                if key != 0 {
                    let mut modifiers = K_MOD_NONE;
                    if (fs_flags & KC_CTRL) != 0 {
                        modifiers |= K_MOD_CTRL;
                    }
                    if (fs_flags & KC_SHIFT) != 0 {
                        modifiers |= K_MOD_SHIFT;
                    }
                    if (fs_flags & KC_ALT) != 0 {
                        modifiers |= K_MOD_ALT;
                    }

                    let action = if (fs_flags & KC_KEYUP) != 0 {
                        KeyAction::Up
                    } else {
                        KeyAction::Down
                    };

                    host.dispatch_skin_event(
                        hwnd,
                        SkinsEvent::Key {
                            key,
                            action,
                            modifiers,
                        },
                    );
                }
                mr_from_long(1)
            }
            _ => host.def_window_proc(hwnd, msg, mp1, mp2),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_mouse_button(
        &self,
        host: &mut dyn OS2Host,
        hwnd: Hwnd,
        capture_target: Hwnd,
        rcl: &Rectl,
        mp1: MParam,
        mp2: MParam,
        button: MouseButton,
        action: MouseAction,
    ) -> MResult {
        host.set_capture(capture_target);
        let evt = SkinsEvent::Mouse {
            x: get_x_mp(mp1),
            y: get_y_mp(mp1, rcl),
            button,
            action,
            modifiers: Self::get_mod(mp2),
        };
        host.dispatch_skin_event(hwnd, evt);
        mr_from_long(1)
    }

    /// Extract Ctrl/Shift modifiers from mouse `MPARAM` (`OS2Loop::getMod`).
    pub const fn get_mod(mp: MParam) -> i32 {
        let flags = short2_from_mp_u16(mp);
        let mut modifiers = K_MOD_NONE;
        if (flags & KC_CTRL) != 0 {
            modifiers |= K_MOD_CTRL;
        }
        if (flags & KC_SHIFT) != 0 {
            modifiers |= K_MOD_SHIFT;
        }
        modifiers
    }
}

/// Manages singleton `OS2Loop` ownership on an interface sys-context
/// (`OS2Loop::instance` / `OS2Loop::destroy`).
#[derive(Debug, Default)]
pub struct OS2LoopSlot {
    inner: Option<Box<OS2Loop>>,
}

impl OS2LoopSlot {
    pub const fn new() -> Self {
        Self { inner: None }
    }

    /// Lazily create and return a reference to the `OS2Loop` singleton.
    pub fn instance(&mut self) -> &OS2Loop {
        self.inner.get_or_insert_with(|| Box::new(OS2Loop::new()))
    }

    /// Destroy the singleton `OS2Loop` (`assert(p_osLoop)` in upstream C++).
    pub fn destroy(&mut self) -> VlcResult<()> {
        if self.inner.take().is_some() {
            Ok(())
        } else {
            Err(VlcError::NoObj)
        }
    }

    pub fn is_initialized(&self) -> bool {
        self.inner.is_some()
    }
}

#[inline]
const fn c_tolower(ch: u16) -> i32 {
    if ch <= 0xFF {
        (ch as u8).to_ascii_lowercase() as i32
    } else {
        ch as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_key_table_maps_all_expected_keys() {
        let lp = OS2Loop::new();
        assert_eq!(lp.lookup_virtual_key(VK_F1), Some(KEY_F1));
        assert_eq!(lp.lookup_virtual_key(VK_F12), Some(KEY_F12));
        assert_eq!(lp.lookup_virtual_key(VK_ENTER), Some(KEY_ENTER));
        assert_eq!(lp.lookup_virtual_key(VK_NEWLINE), Some(KEY_ENTER));
        assert_eq!(lp.lookup_virtual_key(VK_SPACE), Some(b' ' as i32));
        assert_eq!(lp.lookup_virtual_key(VK_ESC), Some(KEY_ESC));
        assert_eq!(lp.lookup_virtual_key(VK_LEFT), Some(KEY_LEFT));
        assert_eq!(lp.lookup_virtual_key(VK_PAGEUP), Some(KEY_PAGEUP));
        assert_eq!(lp.lookup_virtual_key(VK_PAGEDOWN), Some(KEY_PAGEDOWN));
        assert_eq!(lp.lookup_virtual_key(0xFFFF), None);
    }

    #[test]
    fn paint_and_mouse_invert_y_and_track_capture() {
        let lp = OS2Loop::new();
        let mut host = InMemoryOS2Host::new(1080);
        let hwnd = 42;
        host.register_window(
            hwnd,
            Rectl {
                x_left: 0,
                y_bottom: 0,
                x_right: 200,
                y_top: 100,
            },
        );
        host.paint_rects.insert(
            hwnd,
            Rectl {
                x_left: 10,
                y_bottom: 20,
                x_right: 49,
                y_top: 70,
            },
        );

        let res_paint = lp.process_event(&mut host, hwnd, WM_PAINT, 0, 0);
        assert_eq!(res_paint, 0);
        assert!(host.active_paint_hps.is_empty());

        let mp1 = mp_from_2short(25, 10);
        let mp2 = mp_from_2ushort(0, KC_CTRL | KC_SHIFT);
        assert_eq!(
            lp.process_event(&mut host, hwnd, WM_BUTTON1DOWN, mp1, mp2),
            1
        );
        assert_eq!(host.capture_hwnd, hwnd);

        assert_eq!(
            lp.process_event(&mut host, hwnd, WM_BUTTON2UP, mp1, 0),
            1
        );
        assert_eq!(host.capture_hwnd, NULLHANDLE);

        assert_eq!(
            host.dispatched_events,
            vec![
                (
                    hwnd,
                    SkinsEvent::Refresh {
                        x: 10,
                        y: 30,
                        width: 40,
                        height: 51,
                    }
                ),
                (
                    hwnd,
                    SkinsEvent::Mouse {
                        x: 25,
                        y: 89,
                        button: MouseButton::Left,
                        action: MouseAction::Down,
                        modifiers: K_MOD_CTRL | K_MOD_SHIFT,
                    }
                ),
                (
                    hwnd,
                    SkinsEvent::Mouse {
                        x: 25,
                        y: 89,
                        button: MouseButton::Right,
                        action: MouseAction::Up,
                        modifiers: K_MOD_NONE,
                    }
                ),
            ]
        );
    }

    #[test]
    fn wm_char_decodes_virtual_ascii_modifiers_and_up_down() {
        let lp = OS2Loop::new();
        let mut host = InMemoryOS2Host::new(768);
        let hwnd = 7;
        host.register_window(
            hwnd,
            Rectl {
                x_left: 0,
                y_bottom: 0,
                x_right: 100,
                y_top: 100,
            },
        );

        // Virtual key F5 with Alt+Ctrl down
        lp.process_event(
            &mut host,
            hwnd,
            WM_CHAR,
            mp_from_2ushort(KC_VIRTUALKEY | KC_ALT | KC_CTRL, 0),
            mp_from_2ushort(0, VK_F5),
        );
        // ASCII 'A' -> lowercased 'a', Shift + KeyUp
        lp.process_event(
            &mut host,
            hwnd,
            WM_CHAR,
            mp_from_2ushort(KC_CHAR | KC_SHIFT | KC_KEYUP, 0),
            mp_from_2ushort(b'A' as u16, 0),
        );

        assert_eq!(
            host.dispatched_events,
            vec![
                (
                    hwnd,
                    SkinsEvent::Key {
                        key: KEY_F5,
                        action: KeyAction::Down,
                        modifiers: K_MOD_ALT | K_MOD_CTRL,
                    }
                ),
                (
                    hwnd,
                    SkinsEvent::Key {
                        key: b'a' as i32,
                        action: KeyAction::Up,
                        modifiers: K_MOD_SHIFT,
                    }
                ),
            ]
        );
    }

    #[test]
    fn mousemove_command_leave_and_singleton_lifecycle() {
        let lp = OS2Loop::new();
        let mut host = InMemoryOS2Host::new(720);
        let hwnd = 9;
        host.register_window(
            hwnd,
            Rectl {
                x_left: 0,
                y_bottom: 0,
                x_right: 320,
                y_top: 240,
            },
        );
        host.pointer_pos = Pointl { x: 120, y: 19 };

        assert_eq!(lp.process_event(&mut host, hwnd, WM_MOUSEMOVE, 0, 0), 1);
        assert_eq!(host.cursor_refreshes, 1);
        assert_eq!(
            lp.process_event(&mut host, hwnd, WM_COMMAND, mp_from_2ushort(314, 0), 0),
            0
        );
        assert_eq!(lp.process_event(&mut host, hwnd, WM_MOUSELEAVE, 0, 0), 1);

        assert_eq!(
            host.dispatched_events,
            vec![
                (hwnd, SkinsEvent::Motion { x: 120, y: 700 }),
                (hwnd, SkinsEvent::Menu { item_id: 314 }),
                (hwnd, SkinsEvent::Leave),
            ]
        );

        // Run & exit loop
        host.push_msg(QMsg {
            hwnd,
            msg: 0x9999,
            ..QMsg::default()
        });
        lp.exit(&mut host);
        lp.run(&mut host);
        assert!(host.quit_posted);
        assert_eq!(host.default_proc_calls, vec![(hwnd, 0x9999, 0, 0)]);

        // Singleton slot lifecycle
        let mut slot = OS2LoopSlot::new();
        assert!(!slot.is_initialized());
        assert_eq!(slot.destroy(), Err(VlcError::NoObj));
        let _ = slot.instance();
        assert!(slot.is_initialized());
        assert_eq!(slot.destroy(), Ok(()));
        assert!(!slot.is_initialized());
    }
}
