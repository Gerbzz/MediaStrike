//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/window.c`.
//!
//! Upstream file: `modules/video_output/win32/window.c`
//! Upstream brief: Win32 non-embedded video window provider
//!
//! Copyright (C) 2007-2010 VLC authors and VideoLAN
//! Copyright (C) 2016-2019 VideoLabs, VLC authors and VideoLAN
//!
//! Authors:
//! - Filippo Carone <filippo@carone.org>
//! - Pierre d'Herbemont <pdherbemont # videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `window.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Returns the static VLC module metadata for this Win32 window provider.
pub const fn vlc_module_metadata() -> VlcModuleDescriptor {
    VlcModuleDescriptor {
        shortname: "Win32 window",
        description: "Win32 window",
        subcategory: "SUBCAT_VIDEO_VOUT",
        capability: "vout window",
        score: 10,
    }
}

/// Maximum ICC profile file size accepted by `UpdateICCProfile` (100 MiB).
pub const MAX_ICC_FILE_SIZE: usize = 100 * 1024 * 1024;

// Win32 message & menu constants.
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_MOVE: u32 = 0x0003;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_SYSCOMMAND: u32 = 0x0112;
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
pub const WM_KEYDOWN: u32 = 0x0100;
pub const WM_SYSKEYDOWN: u32 = 0x0104;
pub const WM_MOUSEFIRST: u32 = 0x0200;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_LBUTTONDOWN: u32 = 0x0201;
pub const WM_LBUTTONUP: u32 = 0x0202;
pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
pub const WM_RBUTTONDOWN: u32 = 0x0204;
pub const WM_RBUTTONUP: u32 = 0x0205;
pub const WM_RBUTTONDBLCLK: u32 = 0x0206;
pub const WM_MBUTTONDOWN: u32 = 0x0207;
pub const WM_MBUTTONUP: u32 = 0x0208;
pub const WM_MBUTTONDBLCLK: u32 = 0x0209;
pub const WM_MOUSELAST: u32 = 0x020E;
pub const WM_NCMOUSEMOVE: u32 = 0x00A0;
pub const WM_CAPTURECHANGED: u32 = 0x0215;
pub const WM_USER: u32 = 0x0400;
pub const WM_APP: u32 = 0x8000;

/// Custom Win32 message posted when updating the window title.
pub const WM_VLC_CHANGE_TEXT: u32 = WM_APP + 1;
/// Custom Win32 message posted when updating always-on-top / below stacking state.
pub const WM_VLC_SET_TOP_STATE: u32 = WM_APP + 2;
/// System menu item identifier for "Always on &Top".
pub const IDM_TOGGLE_ON_TOP: u32 = WM_USER + 1;

// Win32 window styles and extended styles.
pub const WS_OVERLAPPED: u32 = 0x0000_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_THICKFRAME: u32 = 0x0004_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
pub const WS_OVERLAPPEDWINDOW: u32 =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
pub const WS_SIZEBOX: u32 = WS_THICKFRAME;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_DISABLED: u32 = 0x0800_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;

pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
pub const WS_EX_NOPARENTNOTIFY: u32 = 0x0000_0004;

pub const CS_DBLCLKS: u32 = 0x0008;
pub const CS_OWNDC: u32 = 0x0020;

pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOW: i32 = 5;

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_FRAMECHANGED: u32 = 0x0020;

pub const HWND_TOP: isize = 0;
pub const HWND_BOTTOM: isize = 1;
pub const HWND_TOPMOST: isize = -1;
pub const HWND_NOTOPMOST: isize = -2;

pub const MF_BYCOMMAND: u32 = 0x0000_0000;
pub const MF_STRING: u32 = 0x0000_0000;
pub const MF_UNCHECKED: u32 = 0x0000_0000;
pub const MF_CHECKED: u32 = 0x0000_0008;
pub const MF_SEPARATOR: u32 = 0x0000_0800;

pub const CW_USEDEFAULT: i32 = i32::MIN;
pub const KF_UP: u16 = 0x8000;

// Win32 Virtual-Key constants referenced by `dxkeys_to_vlckeys`.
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

// VLC key constants from `vlc_actions.h`.
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;
pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

/// Equivalent to `KEY_F(n)` macro in `vlc_actions.h`.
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

/// Mapping table mirroring `dxkeys_to_vlckeys` in `window.c`.
pub const DXKEYS_TO_VLCKEYS: &[(u32, u32)] = &[
    (VK_F1, KEY_F1),
    (VK_F2, KEY_F2),
    (VK_F3, KEY_F3),
    (VK_F4, KEY_F4),
    (VK_F5, KEY_F5),
    (VK_F6, KEY_F6),
    (VK_F7, KEY_F7),
    (VK_F8, KEY_F8),
    (VK_F9, KEY_F9),
    (VK_F10, KEY_F10),
    (VK_F11, KEY_F11),
    (VK_F12, KEY_F12),
    (VK_F13, key_f(13)),
    (VK_F14, key_f(14)),
    (VK_F15, key_f(15)),
    (VK_F16, key_f(16)),
    (VK_F17, key_f(17)),
    (VK_F18, key_f(18)),
    (VK_F19, key_f(19)),
    (VK_F20, key_f(20)),
    (VK_F21, key_f(21)),
    (VK_F22, key_f(22)),
    (VK_F23, key_f(23)),
    (VK_F24, key_f(24)),
    (VK_RETURN, KEY_ENTER),
    (VK_SPACE, b' ' as u32),
    (VK_ESCAPE, KEY_ESC),
    (VK_LEFT, KEY_LEFT),
    (VK_RIGHT, KEY_RIGHT),
    (VK_UP, KEY_UP),
    (VK_DOWN, KEY_DOWN),
    (VK_HOME, KEY_HOME),
    (VK_END, KEY_END),
    (VK_PRIOR, KEY_PAGEUP),
    (VK_NEXT, KEY_PAGEDOWN),
    (VK_INSERT, KEY_INSERT),
    (VK_DELETE, KEY_DELETE),
    (VK_CONTROL, 0),
    (VK_SHIFT, 0),
    (VK_MENU, 0),
    (VK_BROWSER_BACK, KEY_BROWSER_BACK),
    (VK_BROWSER_FORWARD, KEY_BROWSER_FORWARD),
    (VK_BROWSER_REFRESH, KEY_BROWSER_REFRESH),
    (VK_BROWSER_STOP, KEY_BROWSER_STOP),
    (VK_BROWSER_SEARCH, KEY_BROWSER_SEARCH),
    (VK_BROWSER_FAVORITES, KEY_BROWSER_FAVORITES),
    (VK_BROWSER_HOME, KEY_BROWSER_HOME),
    (VK_VOLUME_MUTE, KEY_VOLUME_MUTE),
    (VK_VOLUME_DOWN, KEY_VOLUME_DOWN),
    (VK_VOLUME_UP, KEY_VOLUME_UP),
    (VK_MEDIA_NEXT_TRACK, KEY_MEDIA_NEXT_TRACK),
    (VK_MEDIA_PREV_TRACK, KEY_MEDIA_PREV_TRACK),
    (VK_MEDIA_STOP, KEY_MEDIA_STOP),
    (VK_MEDIA_PLAY_PAUSE, KEY_MEDIA_PLAY_PAUSE),
];

/// Ports `Win32VoutConvertKey`: maps a Win32 virtual key code to a VLC key code, or `0`.
pub fn win32_vout_convert_key(vk_key: u32) -> u32 {
    for &(dxkey, vlckey) in DXKEYS_TO_VLCKEYS {
        if dxkey == vk_key {
            return vlckey;
        }
    }
    0
}

/// Ports `isMouseEvent` in `window.c`.
pub const fn is_mouse_event(msg_type: u32) -> bool {
    msg_type >= WM_MOUSEFIRST && msg_type <= WM_MOUSELAST
}

/// Extracts `LOWORD` (signed 16-bit for mouse coordinates or unsigned for `WM_SIZE`).
pub const fn loword_u16(lparam: isize) -> u16 {
    (lparam & 0xFFFF) as u16
}

/// Extracts `HIWORD` (signed 16-bit for mouse coordinates or unsigned for `WM_SIZE`).
pub const fn hiword_u16(lparam: isize) -> u16 {
    ((lparam >> 16) & 0xFFFF) as u16
}

/// Extracts signed X/Y coordinates from Win32 `lParam` (matching `LOWORD`/`HIWORD` cast to `int`).
pub const fn decode_coords(lparam: isize) -> (i32, i32) {
    (loword_u16(lparam) as i16 as i32, hiword_u16(lparam) as i16 as i32)
}

/// Mouse button indices matching `enum vlc_mouse_button` in `vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcMouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

impl VlcMouseButton {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Left),
            1 => Some(Self::Center),
            2 => Some(Self::Right),
            3 => Some(Self::WheelUp),
            4 => Some(Self::WheelDown),
            5 => Some(Self::WheelLeft),
            6 => Some(Self::WheelRight),
            _ => None,
        }
    }
}

/// Window handle type matching `enum vlc_window_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
    Dcomp,
    Kms,
    Mmal,
}

/// Window stacking state matching `enum vlc_window_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

impl VlcWindowState {
    pub const fn from_u32(val: u32) -> Option<Self> {
        match val {
            0 => Some(Self::Normal),
            1 => Some(Self::Above),
            2 => Some(Self::Below),
            _ => None,
        }
    }
}

/// Window mouse event type matching `enum vlc_window_mouse_event_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowMouseEventType {
    Moved,
    Pressed,
    Released,
    DoubleClick,
}

/// Window mouse event matching `vlc_window_mouse_event_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowMouseEvent {
    pub event_type: VlcWindowMouseEventType,
    pub x: i32,
    pub y: i32,
    pub button_mask: i32,
}

/// Desired window configuration matching `vlc_window_cfg_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Window capabilities info matching `vlc_window_t::info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// ICC color profile payload matching `vlc_icc_profile_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcIccProfile {
    pub data: Vec<u8>,
}

/// Events reported from the window implementation to VLC core (`vlc_window_Report*`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcWindowReport {
    Size { width: u32, height: u32 },
    Close,
    MouseMoved { x: i32, y: i32 },
    MousePressed { button: u32 },
    MouseReleased { button: u32 },
    MouseDoubleClick { button: u32 },
    KeyPress { key: u32 },
    IccProfile(Option<VlcIccProfile>),
}

/// Win32 `RECT` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl WinRect {
    /// Ports `RECTWidth(r)`.
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    /// Ports `RECTHeight(r)`.
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

/// Win32 `POINT` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinPoint {
    pub x: i32,
    pub y: i32,
}

/// Win32 `WINDOWPLACEMENT` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WinWindowPlacement {
    pub length: u32,
    pub flags: u32,
    pub show_cmd: i32,
    pub min_position: WinPoint,
    pub max_position: WinPoint,
    pub normal_position: WinRect,
}

/// Win32 `MONITORINFOEXW` equivalent.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WinMonitorInfo {
    pub device_name: String,
    pub monitor_rect: WinRect,
    pub work_rect: WinRect,
    pub flags: u32,
}

/// Opaque Win32 handle representations (no raw pointers).
pub type Hwnd = u64;
pub type HMonitor = u64;
pub type HCursor = u64;
pub type HIcon = u64;

/// Win32 message packet processed by `WinVoutEventProc` and `EventThread`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WinMsg {
    pub hwnd: Hwnd,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
}

/// Safe pure-Rust implementation of `vlc_wasync_resize_compressor_t`
/// from `modules/video_output/wasync_resize_compressor.h`.
#[derive(Debug, Default)]
pub struct VlcWasyncResizeCompressor {
    state: Mutex<ResizeCompressorState>,
    disarmed: AtomicBool,
}

#[derive(Debug, Copy, Clone, Default)]
struct ResizeCompressorState {
    requested_width: u32,
    requested_height: u32,
    current_width: u32,
    current_height: u32,
    resizing: bool,
}

impl VlcWasyncResizeCompressor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn init(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("resize compressor mutex poisoned".to_string()))?;
        *guard = ResizeCompressorState::default();
        self.disarmed.store(false, Ordering::SeqCst);
        Ok(())
    }

    pub fn destroy(&self) {
        self.disarmed.store(true, Ordering::SeqCst);
    }

    pub fn drop_or_wait(&self) {
        self.disarmed.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.state.lock() {
            guard.resizing = false;
        }
    }

    /// Records a new resize request. Returns `true` if a timer flush was newly scheduled.
    pub fn report_size(&self, width: u32, height: u32) -> bool {
        if self.disarmed.load(Ordering::SeqCst) {
            return false;
        }
        if let Ok(mut guard) = self.state.lock() {
            guard.requested_width = width;
            guard.requested_height = height;
            if !guard.resizing {
                guard.resizing = true;
                return true;
            }
        }
        false
    }

    /// Executes `wasync_resize_compressor_callback` synchronously, invoking `report_cb`
    /// whenever `requested != current`, and returns the number of emitted resize reports.
    pub fn flush_pending<F>(&self, mut report_cb: F) -> usize
    where
        F: FnMut(u32, u32),
    {
        if self.disarmed.load(Ordering::SeqCst) {
            return 0;
        }
        let mut count = 0;
        loop {
            let next = {
                let Ok(mut guard) = self.state.lock() else {
                    return count;
                };
                if guard.requested_width != guard.current_width
                    || guard.requested_height != guard.current_height
                {
                    Some((guard.requested_width, guard.requested_height))
                } else {
                    guard.resizing = false;
                    None
                }
            };

            let Some((w, h)) = next else {
                break;
            };

            report_cb(w, h);
            count += 1;

            let Ok(mut guard) = self.state.lock() else {
                return count;
            };
            guard.current_width = w;
            guard.current_height = h;
        }
        count
    }
}

/// Abstract Win32 platform backend so `window.c` logic runs in 100% safe pure Rust
/// and remains testable without Win32 FFI or `unsafe`.
pub trait Win32WindowBackend {
    fn register_class(&mut self, class_name: &str, style: u32, cursor: HCursor, icon: HIcon) -> VlcResult<()>;
    fn unregister_class(&mut self, class_name: &str);
    fn extract_app_icon(&mut self) -> Option<HIcon>;
    fn destroy_icon(&mut self, icon: HIcon);
    fn load_arrow_cursor(&mut self) -> HCursor;
    fn create_empty_cursor(&mut self) -> Option<HCursor>;
    fn destroy_cursor(&mut self, cursor: HCursor);
    fn create_window(
        &mut self,
        ex_style: u32,
        class_name: &str,
        title: &str,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
    ) -> Option<Hwnd>;
    fn find_desktop_handle(&mut self) -> Option<Hwnd>;
    fn get_window_style(&self, hwnd: Hwnd) -> u32;
    fn set_window_style(&mut self, hwnd: Hwnd, style: u32);
    fn get_window_ex_style(&self, hwnd: Hwnd) -> u32;
    fn adjust_window_rect(&self, rect: WinRect, style: u32, has_menu: bool) -> WinRect;
    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    );
    fn move_window(&mut self, hwnd: Hwnd, x: i32, y: i32, width: i32, height: i32, repaint: bool);
    fn show_window(&mut self, hwnd: Hwnd, cmd_show: i32);
    fn get_window_placement(&self, hwnd: Hwnd) -> WinWindowPlacement;
    fn set_window_placement(&mut self, hwnd: Hwnd, placement: &WinWindowPlacement);
    fn set_window_text(&mut self, hwnd: Hwnd, title: &str);
    fn monitor_from_window(&self, hwnd: Hwnd, default_primary: bool) -> HMonitor;
    fn get_monitor_info(&self, monitor: HMonitor) -> Option<WinMonitorInfo>;
    fn get_icm_profile_path(&self, device_name: &str) -> Option<String>;
    fn read_icc_file(&self, path: &str, max_size: usize) -> VlcResult<Vec<u8>>;
    fn set_capture(&mut self, hwnd: Hwnd);
    fn release_capture(&mut self);
    fn set_class_cursor(&mut self, hwnd: Hwnd, cursor: HCursor);
    fn set_cursor(&mut self, cursor: HCursor);
    fn set_hide_cursor_timer(&mut self, hwnd: Hwnd, timeout_ms: i64);
    fn get_cursor_pos(&self) -> WinPoint;
    fn get_key_state(&self, vk: u32) -> u16;
    fn map_virtual_key_char(&self, vk: u32) -> u8;
    fn append_sysmenu_toggle_on_top(&mut self, hwnd: Hwnd);
    fn is_sysmenu_on_top_checked(&self, hwnd: Hwnd) -> bool;
    fn set_sysmenu_on_top_checked(&mut self, hwnd: Hwnd, checked: bool);
    fn post_message(&mut self, hwnd: Hwnd, message: u32, wparam: usize, lparam: isize);
    fn post_quit_message(&mut self, exit_code: i32);
}

/// In-memory simulation of the Win32 windowing subsystem for pure-Rust execution and testing.
#[derive(Debug, Clone)]
pub struct SimulatedWin32Backend {
    pub next_handle: u64,
    pub registered_classes: HashMap<String, (u32, HCursor, HIcon)>,
    pub windows: HashMap<Hwnd, SimulatedWindowRecord>,
    pub monitors: HashMap<HMonitor, (WinMonitorInfo, Option<String>)>,
    pub icc_files: HashMap<String, Vec<u8>>,
    pub key_states: HashMap<u32, u16>,
    pub virtual_key_chars: HashMap<u32, u8>,
    pub posted_messages: Vec<WinMsg>,
    pub cursor_pos: WinPoint,
    pub active_cursor: HCursor,
    pub captured_hwnd: Option<Hwnd>,
    pub quit_code: Option<i32>,
    pub desktop_hwnd: Option<Hwnd>,
    pub app_icon: Option<HIcon>,
    pub border_insets: (i32, i32, i32, i32),
}

/// Recorded state of a simulated Win32 `HWND`.
#[derive(Debug, Clone, Default)]
pub struct SimulatedWindowRecord {
    pub class_name: String,
    pub title: String,
    pub style: u32,
    pub ex_style: u32,
    pub rect: WinRect,
    pub parent: Hwnd,
    pub show_cmd: i32,
    pub z_order: isize,
    pub placement: WinWindowPlacement,
    pub monitor: HMonitor,
    pub class_cursor: HCursor,
    pub sysmenu_has_on_top: bool,
    pub sysmenu_on_top_checked: bool,
    pub hide_timer_ms: Option<i64>,
}

impl Default for SimulatedWin32Backend {
    fn default() -> Self {
        let mut monitors = HashMap::new();
        monitors.insert(
            1,
            (
                WinMonitorInfo {
                    device_name: r"\\.\DISPLAY1".to_string(),
                    monitor_rect: WinRect {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1080,
                    },
                    work_rect: WinRect {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1040,
                    },
                    flags: 1,
                },
                None,
            ),
        );
        Self {
            next_handle: 100,
            registered_classes: HashMap::new(),
            windows: HashMap::new(),
            monitors,
            icc_files: HashMap::new(),
            key_states: HashMap::new(),
            virtual_key_chars: HashMap::new(),
            posted_messages: Vec::new(),
            cursor_pos: WinPoint::default(),
            active_cursor: 0,
            captured_hwnd: None,
            quit_code: None,
            desktop_hwnd: Some(50),
            app_icon: Some(10),
            border_insets: (-8, -31, 8, 8),
        }
    }
}

impl SimulatedWin32Backend {
    fn alloc_handle(&mut self) -> u64 {
        self.next_handle += 1;
        self.next_handle
    }
}

impl Win32WindowBackend for SimulatedWin32Backend {
    fn register_class(&mut self, class_name: &str, style: u32, cursor: HCursor, icon: HIcon) -> VlcResult<()> {
        if self.registered_classes.contains_key(class_name) {
            return Err(VlcError::Generic(format!("class already registered: {class_name}")));
        }
        self.registered_classes
            .insert(class_name.to_string(), (style, cursor, icon));
        Ok(())
    }

    fn unregister_class(&mut self, class_name: &str) {
        self.registered_classes.remove(class_name);
    }

    fn extract_app_icon(&mut self) -> Option<HIcon> {
        self.app_icon
    }

    fn destroy_icon(&mut self, icon: HIcon) {
        if self.app_icon == Some(icon) {
            self.app_icon = None;
        }
    }

    fn load_arrow_cursor(&mut self) -> HCursor {
        1
    }

    fn create_empty_cursor(&mut self) -> Option<HCursor> {
        Some(2)
    }

    fn destroy_cursor(&mut self, _cursor: HCursor) {}

    fn create_window(
        &mut self,
        ex_style: u32,
        class_name: &str,
        title: &str,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: Hwnd,
    ) -> Option<Hwnd> {
        let (_, class_cursor, _) = *self.registered_classes.get(class_name)?;
        let hwnd = self.alloc_handle();
        let left = if x == CW_USEDEFAULT { 100 } else { x };
        let top = if y == CW_USEDEFAULT { 100 } else { y };
        let w = if width == CW_USEDEFAULT { 640 } else { width };
        let h = if height == CW_USEDEFAULT { 480 } else { height };
        let rect = WinRect {
            left,
            top,
            right: left + w,
            bottom: top + h,
        };
        let default_monitor = self.monitors.keys().copied().min().unwrap_or(1);
        self.windows.insert(
            hwnd,
            SimulatedWindowRecord {
                class_name: class_name.to_string(),
                title: title.to_string(),
                style,
                ex_style,
                rect,
                parent,
                show_cmd: SW_HIDE,
                z_order: HWND_TOP,
                placement: WinWindowPlacement {
                    length: 0,
                    flags: 0,
                    show_cmd: SW_SHOWNORMAL,
                    min_position: WinPoint::default(),
                    max_position: WinPoint::default(),
                    normal_position: rect,
                },
                monitor: default_monitor,
                class_cursor,
                sysmenu_has_on_top: false,
                sysmenu_on_top_checked: false,
                hide_timer_ms: None,
            },
        );
        Some(hwnd)
    }

    fn find_desktop_handle(&mut self) -> Option<Hwnd> {
        self.desktop_hwnd
    }

    fn get_window_style(&self, hwnd: Hwnd) -> u32 {
        self.windows.get(&hwnd).map_or(0, |w| w.style)
    }

    fn set_window_style(&mut self, hwnd: Hwnd, style: u32) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.style = style;
        }
    }

    fn get_window_ex_style(&self, hwnd: Hwnd) -> u32 {
        self.windows.get(&hwnd).map_or(0, |w| w.ex_style)
    }

    fn adjust_window_rect(&self, rect: WinRect, style: u32, _has_menu: bool) -> WinRect {
        if (style & WS_CAPTION) != 0 || (style & WS_THICKFRAME) != 0 {
            WinRect {
                left: rect.left + self.border_insets.0,
                top: rect.top + self.border_insets.1,
                right: rect.right + self.border_insets.2,
                bottom: rect.bottom + self.border_insets.3,
            }
        } else {
            rect
        }
    }

    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        insert_after: isize,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            if (flags & SWP_NOZORDER) == 0 {
                w.z_order = insert_after;
                if insert_after == HWND_TOPMOST {
                    w.ex_style |= WS_EX_TOPMOST;
                } else if insert_after == HWND_NOTOPMOST || insert_after == HWND_BOTTOM {
                    w.ex_style &= !WS_EX_TOPMOST;
                }
            }
            let new_left = if (flags & SWP_NOMOVE) == 0 { x } else { w.rect.left };
            let new_top = if (flags & SWP_NOMOVE) == 0 { y } else { w.rect.top };
            let new_w = if (flags & SWP_NOSIZE) == 0 { cx } else { w.rect.width() };
            let new_h = if (flags & SWP_NOSIZE) == 0 { cy } else { w.rect.height() };
            w.rect = WinRect {
                left: new_left,
                top: new_top,
                right: new_left + new_w,
                bottom: new_top + new_h,
            };
        }
    }

    fn move_window(&mut self, hwnd: Hwnd, x: i32, y: i32, width: i32, height: i32, _repaint: bool) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.rect = WinRect {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
        }
    }

    fn show_window(&mut self, hwnd: Hwnd, cmd_show: i32) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.show_cmd = cmd_show;
        }
    }

    fn get_window_placement(&self, hwnd: Hwnd) -> WinWindowPlacement {
        self.windows.get(&hwnd).map_or_else(WinWindowPlacement::default, |w| {
            let mut p = w.placement;
            p.normal_position = w.rect;
            p
        })
    }

    fn set_window_placement(&mut self, hwnd: Hwnd, placement: &WinWindowPlacement) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.placement = *placement;
            w.rect = placement.normal_position;
        }
    }

    fn set_window_text(&mut self, hwnd: Hwnd, title: &str) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.title = title.to_string();
        }
    }

    fn monitor_from_window(&self, hwnd: Hwnd, _default_primary: bool) -> HMonitor {
        self.windows.get(&hwnd).map_or(1, |w| w.monitor)
    }

    fn get_monitor_info(&self, monitor: HMonitor) -> Option<WinMonitorInfo> {
        self.monitors.get(&monitor).map(|(info, _)| info.clone())
    }

    fn get_icm_profile_path(&self, device_name: &str) -> Option<String> {
        self.monitors
            .values()
            .find(|(info, _)| info.device_name == device_name)
            .and_then(|(_, path)| path.clone())
    }

    fn read_icc_file(&self, path: &str, max_size: usize) -> VlcResult<Vec<u8>> {
        let data = self
            .icc_files
            .get(path)
            .ok_or_else(|| VlcError::NotFound(path.to_string()))?;
        if data.len() > max_size {
            return Err(VlcError::InvalidArg("ICC profile exceeds MAX_ICC_FILE_SIZE".to_string()));
        }
        Ok(data.clone())
    }

    fn set_capture(&mut self, hwnd: Hwnd) {
        self.captured_hwnd = Some(hwnd);
    }

    fn release_capture(&mut self) {
        self.captured_hwnd = None;
    }

    fn set_class_cursor(&mut self, hwnd: Hwnd, cursor: HCursor) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.class_cursor = cursor;
        }
    }

    fn set_cursor(&mut self, cursor: HCursor) {
        self.active_cursor = cursor;
    }

    fn set_hide_cursor_timer(&mut self, hwnd: Hwnd, timeout_ms: i64) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.hide_timer_ms = Some(timeout_ms);
        }
    }

    fn get_cursor_pos(&self) -> WinPoint {
        self.cursor_pos
    }

    fn get_key_state(&self, vk: u32) -> u16 {
        self.key_states.get(&vk).copied().unwrap_or(0)
    }

    fn map_virtual_key_char(&self, vk: u32) -> u8 {
        self.virtual_key_chars.get(&vk).copied().unwrap_or(0)
    }

    fn append_sysmenu_toggle_on_top(&mut self, hwnd: Hwnd) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.sysmenu_has_on_top = true;
            w.sysmenu_on_top_checked = false;
        }
    }

    fn is_sysmenu_on_top_checked(&self, hwnd: Hwnd) -> bool {
        self.windows.get(&hwnd).is_some_and(|w| w.sysmenu_on_top_checked)
    }

    fn set_sysmenu_on_top_checked(&mut self, hwnd: Hwnd, checked: bool) {
        if let Some(w) = self.windows.get_mut(&hwnd) {
            w.sysmenu_on_top_checked = checked;
        }
    }

    fn post_message(&mut self, hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) {
        self.posted_messages.push(WinMsg {
            hwnd,
            message,
            wparam,
            lparam,
        });
    }

    fn post_quit_message(&mut self, exit_code: i32) {
        self.quit_code = Some(exit_code);
    }
}

/// Port of `vout_window_sys_t` from `modules/video_output/win32/window.c`.
#[derive(Debug)]
pub struct VoutWindowSys {
    pub hwnd: Option<Hwnd>,
    pub monitor: Option<HMonitor>,
    pub class_main: String,
    pub vlc_icon: Option<HIcon>,
    pub icc_profile: Option<String>,
    pub button_pressed: u32,
    pub is_cursor_hidden: bool,
    pub cursor_arrow: HCursor,
    pub cursor_empty: Option<HCursor>,
    pub hide_timeout: i64,
    pub last_moved: VlcTick,
    pub window_placement: WinWindowPlacement,
    pub i_window_style: u32,
    pub pwz_title: Arc<Mutex<Option<String>>>,
    pub compressor: Arc<VlcWasyncResizeCompressor>,
    pub old_mouse_pos: WinPoint,
    pub logs: Vec<String>,
}

/// VLC variable configuration read by `var_InheritBool` / `var_InheritString` / `var_InheritInteger`.
#[derive(Debug, Clone)]
pub struct VlcWindowVars {
    pub mouse_events: bool,
    pub keyboard_events: bool,
    pub video_wallpaper: bool,
    pub mouse_hide_timeout_ms: i64,
    pub video_title: Option<String>,
    pub vout_title: String,
}

impl Default for VlcWindowVars {
    fn default() -> Self {
        Self {
            mouse_events: true,
            keyboard_events: true,
            video_wallpaper: false,
            mouse_hide_timeout_ms: 1000,
            video_title: None,
            vout_title: "VLC".to_string(),
        }
    }
}

/// Pure-Rust representation of `vlc_window_t` backed by `Win32WindowBackend`.
#[derive(Debug)]
pub struct Win32VoutWindow<B: Win32WindowBackend> {
    pub window_type: VlcWindowType,
    pub info: VlcWindowInfo,
    pub vars: VlcWindowVars,
    pub sys: Option<VoutWindowSys>,
    pub backend: B,
    pub reports: Vec<VlcWindowReport>,
}

impl<B: Win32WindowBackend> Win32VoutWindow<B> {
    /// Ports `Open(vlc_window_t *wnd)` and `EventThread` window initialization.
    pub fn open(mut backend: B, vars: VlcWindowVars) -> VlcResult<Self> {
        let class_main = format!("VLC standalone window {:p}", &vars as *const VlcWindowVars);
        let vlc_icon = backend.extract_app_icon();
        let cursor_arrow = backend.load_arrow_cursor();
        let cursor_empty = backend.create_empty_cursor();

        if let Err(err) = backend.register_class(
            &class_main,
            CS_OWNDC | CS_DBLCLKS,
            cursor_arrow,
            vlc_icon.unwrap_or(0),
        ) {
            if let Some(icon) = vlc_icon {
                backend.destroy_icon(icon);
            }
            return Err(err);
        }

        let compressor = Arc::new(VlcWasyncResizeCompressor::new());
        if let Err(err) = compressor.init() {
            backend.unregister_class(&class_main);
            if let Some(empty) = cursor_empty {
                backend.destroy_cursor(empty);
            }
            if let Some(icon) = vlc_icon {
                backend.destroy_icon(icon);
            }
            return Err(err);
        }

        let mut sys = VoutWindowSys {
            hwnd: None,
            monitor: None,
            class_main,
            vlc_icon,
            icc_profile: None,
            button_pressed: 0,
            is_cursor_hidden: false,
            cursor_arrow,
            cursor_empty,
            hide_timeout: vars.mouse_hide_timeout_ms,
            last_moved: VLC_TICK_INVALID,
            window_placement: WinWindowPlacement::default(),
            i_window_style: 0,
            pwz_title: Arc::new(Mutex::new(None)),
            compressor,
            old_mouse_pos: WinPoint::default(),
            logs: Vec::new(),
        };

        // Mirrors EventThread window creation.
        let (hw_parent, mut i_window_style) = if vars.video_wallpaper {
            let parent = backend.find_desktop_handle().unwrap_or(0);
            (parent, WS_CLIPCHILDREN | WS_CHILD)
        } else {
            (0, WS_OVERLAPPEDWINDOW | WS_SIZEBOX | WS_CLIPCHILDREN)
        };

        if !vars.mouse_events && !vars.keyboard_events {
            i_window_style |= WS_DISABLED;
        }

        let title = format!("{} (VLC Video Output)", vars.vout_title);
        let hwnd = backend.create_window(
            WS_EX_NOPARENTNOTIFY,
            &sys.class_main,
            &title,
            i_window_style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            hw_parent,
        );

        let Some(hwnd) = hwnd else {
            sys.compressor.destroy();
            backend.unregister_class(&sys.class_main);
            if let Some(empty) = sys.cursor_empty {
                backend.destroy_cursor(empty);
            }
            if let Some(icon) = sys.vlc_icon {
                backend.destroy_icon(icon);
            }
            return Err(VlcError::Generic("CreateWindowEx failed".to_string()));
        };

        sys.hwnd = Some(hwnd);
        let monitor = backend.monitor_from_window(hwnd, true);
        sys.monitor = Some(monitor);
        backend.append_sysmenu_toggle_on_top(hwnd);

        let mut wnd = Self {
            window_type: VlcWindowType::Hwnd,
            info: VlcWindowInfo {
                has_double_click: true,
            },
            vars,
            sys: Some(sys),
            backend,
            reports: Vec::new(),
        };

        wnd.monitor_changed(monitor);
        Ok(wnd)
    }

    /// Ports `Enable(vlc_window_t *wnd, const vlc_window_cfg_t *cfg)`.
    pub fn enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        let mut i_window_style = if cfg.is_decorated {
            WS_OVERLAPPEDWINDOW | WS_SIZEBOX
        } else {
            WS_POPUP
        };
        i_window_style |= WS_CLIPCHILDREN;

        if !self.vars.mouse_events && !self.vars.keyboard_events {
            i_window_style |= WS_DISABLED;
        }
        self.backend.set_window_style(hwnd, i_window_style);

        if cfg.x != 0 || cfg.y != 0 {
            self.backend.move_window(
                hwnd,
                cfg.x,
                cfg.y,
                cfg.width as i32,
                cfg.height as i32,
                true,
            );
        }

        self.resize(cfg.width, cfg.height)?;
        self.backend.show_window(hwnd, SW_SHOW);
        Ok(())
    }

    /// Ports `Disable(struct vlc_window *wnd)`.
    pub fn disable(&mut self) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        self.backend.show_window(hwnd, SW_HIDE);
        Ok(())
    }

    /// Ports `Resize(vlc_window_t *wnd, unsigned width, unsigned height)`.
    pub fn resize(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        let requested = WinRect {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        let style = self.backend.get_window_style(hwnd);
        let decorated_window = self.backend.adjust_window_rect(requested, style, false);
        self.backend.set_window_pos(
            hwnd,
            0,
            0,
            0,
            decorated_window.width(),
            decorated_window.height(),
            SWP_NOZORDER | SWP_NOMOVE,
        );
        Ok(())
    }

    /// Ports `SetState(vlc_window_t *wnd, unsigned state)`.
    pub fn set_state(&mut self, state: VlcWindowState) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        self.backend
            .post_message(hwnd, WM_VLC_SET_TOP_STATE, state as usize, 0);
        Ok(())
    }

    /// Ports `SetTitle(vlc_window_t *wnd, const char *title)`.
    pub fn set_title(&mut self, title: &str) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        let resolved = self
            .vars
            .video_title
            .as_deref()
            .unwrap_or(title)
            .to_string();
        if let Some(sys) = self.sys.as_ref() {
            if let Ok(mut slot) = sys.pwz_title.lock() {
                *slot = Some(resolved);
            }
        }
        self.backend.post_message(hwnd, WM_VLC_CHANGE_TEXT, 0, 0);
        Ok(())
    }

    /// Ports `SetFullscreen(vlc_window_t *wnd, const char *id)`.
    pub fn set_fullscreen(&mut self, _id: Option<&str>) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        if let Some(sys) = self.sys.as_mut() {
            sys.logs.push("entering fullscreen mode".to_string());
            let mut placement = self.backend.get_window_placement(hwnd);
            placement.length = std::mem::size_of::<WinWindowPlacement>() as u32;
            sys.window_placement = placement;
            sys.i_window_style = self.backend.get_window_style(hwnd);
        }

        self.backend
            .set_window_style(hwnd, WS_CLIPCHILDREN | WS_VISIBLE);

        let hmon = self.backend.monitor_from_window(hwnd, false);
        if let Some(mi) = self.backend.get_monitor_info(hmon) {
            self.backend.set_window_pos(
                hwnd,
                0,
                mi.monitor_rect.left,
                mi.monitor_rect.top,
                mi.monitor_rect.width(),
                mi.monitor_rect.height(),
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
        Ok(())
    }

    /// Ports `UnsetFullscreen(vlc_window_t *wnd)`.
    pub fn unset_fullscreen(&mut self) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        if let Some(sys) = self.sys.as_mut() {
            sys.logs.push("leaving fullscreen mode".to_string());
            if sys.window_placement.length != 0 {
                self.backend.set_window_style(hwnd, sys.i_window_style);
                self.backend
                    .set_window_placement(hwnd, &sys.window_placement);
                sys.window_placement.length = 0;
            }
        }
        self.backend.show_window(hwnd, SW_SHOWNORMAL);
        Ok(())
    }

    /// Ports `SetAbove(vlc_window_t *wnd, enum vlc_window_state state)`.
    pub fn set_above(&mut self, state: VlcWindowState) -> VlcResult<()> {
        let hwnd = self.require_hwnd()?;
        let ex_style = self.backend.get_window_ex_style(hwnd);
        match state {
            VlcWindowState::Normal => {
                if (ex_style & WS_EX_TOPMOST) != 0 {
                    self.backend.set_sysmenu_on_top_checked(hwnd, false);
                    self.backend.set_window_pos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOMOVE,
                    );
                }
            }
            VlcWindowState::Above => {
                if (ex_style & WS_EX_TOPMOST) == 0 {
                    self.backend.set_sysmenu_on_top_checked(hwnd, true);
                    self.backend.set_window_pos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOMOVE,
                    );
                }
            }
            VlcWindowState::Below => {
                self.backend.set_window_pos(
                    hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOMOVE,
                );
            }
        }
        Ok(())
    }

    /// Ports `MousePressed(vlc_window_t *wnd, HWND hwnd, unsigned button)`.
    pub fn mouse_pressed(&mut self, hwnd: Hwnd, button: u32) {
        let should_capture = if let Some(sys) = self.sys.as_mut() {
            let was_empty = sys.button_pressed == 0;
            sys.button_pressed |= 1u32.checked_shl(button).unwrap_or(0);
            was_empty
        } else {
            false
        };
        if should_capture {
            self.backend.set_capture(hwnd);
        }
        self.reports.push(VlcWindowReport::MousePressed { button });
    }

    /// Ports `MouseReleased(vlc_window_t *wnd, unsigned button)`.
    pub fn mouse_released(&mut self, button: u32) {
        let should_release = if let Some(sys) = self.sys.as_mut() {
            sys.button_pressed &= !(1u32.checked_shl(button).unwrap_or(0));
            sys.button_pressed == 0
        } else {
            false
        };
        if should_release {
            self.backend.release_capture();
        }
        self.reports.push(VlcWindowReport::MouseReleased { button });
    }

    /// Ports `UpdateICCProfile(vlc_window_t *wnd, const wchar_t *pathw)`.
    pub fn update_icc_profile(&mut self, path: Option<&str>) {
        let Some(path) = path else {
            if let Some(sys) = self.sys.as_mut() {
                if sys.icc_profile.take().is_some() {
                    self.reports.push(VlcWindowReport::IccProfile(None));
                }
            }
            return;
        };

        if let Some(sys) = self.sys.as_mut() {
            if sys.icc_profile.as_deref() == Some(path) {
                return;
            }
            sys.icc_profile = Some(path.to_string());
        }

        match self.backend.read_icc_file(path, MAX_ICC_FILE_SIZE) {
            Ok(data) => {
                self.reports
                    .push(VlcWindowReport::IccProfile(Some(VlcIccProfile { data })));
            }
            Err(_) => {
                if let Some(sys) = self.sys.as_mut() {
                    sys.logs
                        .push(format!("Failed to open ICC profile: {path}"));
                }
                self.reports.push(VlcWindowReport::IccProfile(None));
            }
        }
    }

    /// Ports `MonitorChanged(vlc_window_t *wnd, HMONITOR monitor)`.
    pub fn monitor_changed(&mut self, monitor: HMonitor) {
        let Some(mi) = self.backend.get_monitor_info(monitor) else {
            return;
        };
        let icc_path = self.backend.get_icm_profile_path(&mi.device_name);
        self.update_icc_profile(icc_path.as_deref());
    }

    /// Ports `UpdateCursor(vlc_window_t *wnd, bool b_show)`.
    pub fn update_cursor(&mut self, show: bool) {
        let (hwnd, cursor) = {
            let Some(sys) = self.sys.as_mut() else {
                return;
            };
            if sys.is_cursor_hidden == !show {
                return;
            }
            sys.is_cursor_hidden = !show;
            let Some(hwnd) = sys.hwnd else {
                return;
            };
            let cursor = if show {
                sys.cursor_arrow
            } else {
                sys.cursor_empty.unwrap_or(0)
            };
            (hwnd, cursor)
        };
        self.backend.set_class_cursor(hwnd, cursor);
        self.backend.set_cursor(cursor);
    }

    /// Ports `UpdateCursorMoved(vlc_window_t *wnd)`.
    pub fn update_cursor_moved(&mut self, now: VlcTick) {
        self.update_cursor(true);
        let Some((hwnd, hide_timeout)) = self.sys.as_mut().and_then(|sys| {
            sys.last_moved = now;
            sys.hwnd.map(|h| (h, sys.hide_timeout))
        }) else {
            return;
        };
        self.backend.set_hide_cursor_timer(hwnd, hide_timeout);
    }

    /// Ports the cursor pre-dispatch logic in `EventThread` + `WinVoutEventProc`.
    pub fn dispatch_message(&mut self, msg: WinMsg, now: VlcTick) -> isize {
        if msg.message == WM_MOUSEMOVE || msg.message == WM_NCMOUSEMOVE {
            let mouse_pos = self.backend.get_cursor_pos();
            let moved_enough = self.sys.as_mut().is_some_and(|sys| {
                if (mouse_pos.x - sys.old_mouse_pos.x).abs() > 2
                    || (mouse_pos.y - sys.old_mouse_pos.y).abs() > 2
                {
                    sys.old_mouse_pos = mouse_pos;
                    true
                } else {
                    false
                }
            });
            if moved_enough {
                self.update_cursor_moved(now);
            }
        } else if is_mouse_event(msg.message) {
            self.update_cursor_moved(now);
        }

        self.win_vout_event_proc(msg)
    }

    /// Ports `WinVoutEventProc(HWND hwnd, UINT message, WPARAM wParam, LPARAM lParam)`.
    pub fn win_vout_event_proc(&mut self, msg: WinMsg) -> isize {
        if self.sys.is_none() {
            return 0;
        }
        let hwnd = msg.hwnd;
        match msg.message {
            WM_CREATE => 0,
            WM_CLOSE => {
                if let Some(sys) = self.sys.as_ref() {
                    sys.compressor.drop_or_wait();
                }
                self.reports.push(VlcWindowReport::Close);
                0
            }
            WM_DESTROY => {
                self.backend.post_quit_message(0);
                0
            }
            WM_SIZE => {
                let w = u32::from(loword_u16(msg.lparam));
                let h = u32::from(hiword_u16(msg.lparam));
                if let Some(sys) = self.sys.as_ref() {
                    sys.compressor.report_size(w, h);
                }
                0
            }
            WM_MOUSEMOVE => {
                let (x, y) = decode_coords(msg.lparam);
                self.reports.push(VlcWindowReport::MouseMoved { x, y });
                0
            }
            WM_NCMOUSEMOVE => 0,
            WM_DISPLAYCHANGE => {
                if let Some(sys) = self.sys.as_mut() {
                    sys.monitor = None;
                }
                self.handle_monitor_move(hwnd);
                0
            }
            WM_MOVE => {
                self.handle_monitor_move(hwnd);
                0
            }
            WM_CAPTURECHANGED => {
                let buttons_to_release: Vec<u32> = if let Some(sys) = self.sys.as_mut() {
                    let mut list = Vec::new();
                    let mut button = 0u32;
                    while sys.button_pressed != 0 && button < 32 {
                        let mask = 1u32 << button;
                        if (sys.button_pressed & mask) != 0 {
                            list.push(button);
                        }
                        sys.button_pressed &= !mask;
                        button += 1;
                    }
                    sys.button_pressed = 0;
                    list
                } else {
                    Vec::new()
                };
                for button in buttons_to_release {
                    self.reports.push(VlcWindowReport::MouseReleased { button });
                }
                0
            }
            WM_LBUTTONDOWN => {
                self.mouse_pressed(hwnd, VlcMouseButton::Left as u32);
                0
            }
            WM_LBUTTONUP => {
                self.mouse_released(VlcMouseButton::Left as u32);
                0
            }
            WM_LBUTTONDBLCLK => {
                self.reports.push(VlcWindowReport::MouseDoubleClick {
                    button: VlcMouseButton::Left as u32,
                });
                0
            }
            WM_MBUTTONDOWN => {
                self.mouse_pressed(hwnd, VlcMouseButton::Center as u32);
                0
            }
            WM_MBUTTONUP => {
                self.mouse_released(VlcMouseButton::Center as u32);
                0
            }
            WM_MBUTTONDBLCLK => {
                self.reports.push(VlcWindowReport::MouseDoubleClick {
                    button: VlcMouseButton::Center as u32,
                });
                0
            }
            WM_RBUTTONDOWN => {
                self.mouse_pressed(hwnd, VlcMouseButton::Right as u32);
                0
            }
            WM_RBUTTONUP => {
                self.mouse_released(VlcMouseButton::Right as u32);
                0
            }
            WM_RBUTTONDBLCLK => {
                self.reports.push(VlcWindowReport::MouseDoubleClick {
                    button: VlcMouseButton::Right as u32,
                });
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let mut i_key = win32_vout_convert_key(msg.wparam as u32);
                if i_key == 0 {
                    let ch = self.backend.map_virtual_key_char(msg.wparam as u32);
                    i_key = u32::from(ch.to_ascii_lowercase());
                }
                if i_key != 0 {
                    if (self.backend.get_key_state(VK_CONTROL) & KF_UP) != 0 {
                        i_key |= KEY_MODIFIER_CTRL;
                    }
                    if (self.backend.get_key_state(VK_SHIFT) & KF_UP) != 0 {
                        i_key |= KEY_MODIFIER_SHIFT;
                    }
                    if (self.backend.get_key_state(VK_MENU) & KF_UP) != 0 {
                        i_key |= KEY_MODIFIER_ALT;
                    }
                    self.reports.push(VlcWindowReport::KeyPress { key: i_key });
                }
                0
            }
            WM_SYSCOMMAND => {
                if msg.wparam as u32 == IDM_TOGGLE_ON_TOP {
                    let is_on_top = !self.backend.is_sysmenu_on_top_checked(hwnd);
                    let target_state = if is_on_top {
                        VlcWindowState::Above
                    } else {
                        VlcWindowState::Normal
                    };
                    let _ = self.set_above(target_state);
                    return 0;
                }
                0
            }
            WM_VLC_SET_TOP_STATE => {
                if let Some(state) = VlcWindowState::from_u32(msg.wparam as u32) {
                    let _ = self.set_above(state);
                }
                0
            }
            WM_VLC_CHANGE_TEXT => {
                let next_title = self.sys.as_ref().and_then(|sys| {
                    sys.pwz_title.lock().ok().and_then(|mut guard| guard.take())
                });
                if let Some(title) = next_title {
                    self.backend.set_window_text(hwnd, &title);
                }
                0
            }
            _ => 0,
        }
    }

    /// Flushes any compressed resize events queued by `WM_SIZE` into `VlcWindowReport::Size`.
    pub fn flush_resize_compressor(&mut self) -> usize {
        let Some(compressor) = self.sys.as_ref().map(|s| Arc::clone(&s.compressor)) else {
            return 0;
        };
        let reports = &mut self.reports;
        compressor.flush_pending(|width, height| {
            reports.push(VlcWindowReport::Size { width, height });
        })
    }

    /// Ports `Close(vlc_window_t *wnd)`.
    pub fn close(&mut self) {
        let Some(mut sys) = self.sys.take() else {
            return;
        };
        if let Some(hwnd) = sys.hwnd {
            self.backend.post_message(hwnd, WM_CLOSE, 0, 0);
        }
        if let Ok(mut slot) = sys.pwz_title.lock() {
            *slot = None;
        }
        sys.compressor.destroy();
        self.backend.unregister_class(&sys.class_main);
        if let Some(empty) = sys.cursor_empty.take() {
            self.backend.destroy_cursor(empty);
        }
        if let Some(icon) = sys.vlc_icon.take() {
            self.backend.destroy_icon(icon);
        }
    }

    fn handle_monitor_move(&mut self, hwnd: Hwnd) {
        let hmon = self.backend.monitor_from_window(hwnd, false);
        let changed = self.sys.as_mut().is_some_and(|sys| {
            if Some(hmon) != sys.monitor {
                sys.monitor = Some(hmon);
                true
            } else {
                false
            }
        });
        if changed {
            self.monitor_changed(hmon);
        }
    }

    fn require_hwnd(&self) -> VlcResult<Hwnd> {
        self.sys
            .as_ref()
            .and_then(|s| s.hwnd)
            .ok_or(VlcError::NoObj)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_conversion_and_modifiers() {
        assert_eq!(win32_vout_convert_key(VK_F1), KEY_F1);
        assert_eq!(win32_vout_convert_key(VK_F24), key_f(24));
        assert_eq!(win32_vout_convert_key(VK_RETURN), KEY_ENTER);
        assert_eq!(win32_vout_convert_key(VK_SPACE), b' ' as u32);
        assert_eq!(win32_vout_convert_key(VK_CONTROL), 0);
        assert_eq!(win32_vout_convert_key(0x41), 0);
        assert!(is_mouse_event(WM_MOUSEMOVE));
        assert!(is_mouse_event(WM_RBUTTONDBLCLK));
        assert!(!is_mouse_event(WM_KEYDOWN));

        let mut backend = SimulatedWin32Backend::default();
        backend.virtual_key_chars.insert(0x41, b'A');
        backend.key_states.insert(VK_CONTROL, KF_UP);
        backend.key_states.insert(VK_SHIFT, KF_UP);

        let mut wnd = Win32VoutWindow::open(backend, VlcWindowVars::default()).unwrap();
        let hwnd = wnd.sys.as_ref().unwrap().hwnd.unwrap();
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_KEYDOWN,
            wparam: 0x41,
            lparam: 0,
        });
        assert_eq!(
            wnd.reports.last(),
            Some(&VlcWindowReport::KeyPress {
                key: (b'a' as u32) | KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT
            })
        );
    }

    #[test]
    fn enable_resize_fullscreen_and_set_above() {
        let backend = SimulatedWin32Backend::default();
        let mut wnd = Win32VoutWindow::open(backend, VlcWindowVars::default()).unwrap();
        assert_eq!(wnd.window_type, VlcWindowType::Hwnd);
        assert!(wnd.info.has_double_click);

        let hwnd = wnd.sys.as_ref().unwrap().hwnd.unwrap();
        wnd.enable(&VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            x: 50,
            y: 60,
            width: 1280,
            height: 720,
        })
        .unwrap();

        let rec = wnd.backend.windows.get(&hwnd).unwrap();
        assert_eq!(rec.show_cmd, SW_SHOW);
        // Border insets (-8, -31, 8, 8) add 16px width and 39px height.
        assert_eq!(rec.rect.width(), 1296);
        assert_eq!(rec.rect.height(), 759);

        wnd.set_fullscreen(None).unwrap();
        let rec_fs = wnd.backend.windows.get(&hwnd).unwrap();
        assert_eq!(rec_fs.rect.width(), 1920);
        assert_eq!(rec_fs.rect.height(), 1080);

        wnd.unset_fullscreen().unwrap();
        let rec_restored = wnd.backend.windows.get(&hwnd).unwrap();
        assert_eq!(rec_restored.show_cmd, SW_SHOWNORMAL);
        assert_eq!(rec_restored.rect.width(), 1296);
        assert_eq!(rec_restored.rect.height(), 759);

        // Toggle always-on-top via WM_SYSCOMMAND.
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_SYSCOMMAND,
            wparam: IDM_TOGGLE_ON_TOP as usize,
            lparam: 0,
        });
        assert!(wnd.backend.is_sysmenu_on_top_checked(hwnd));
        assert_ne!(wnd.backend.get_window_ex_style(hwnd) & WS_EX_TOPMOST, 0);

        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_SYSCOMMAND,
            wparam: IDM_TOGGLE_ON_TOP as usize,
            lparam: 0,
        });
        assert!(!wnd.backend.is_sysmenu_on_top_checked(hwnd));
        assert_eq!(wnd.backend.get_window_ex_style(hwnd) & WS_EX_TOPMOST, 0);
    }

    #[test]
    fn mouse_capture_resize_compressor_title_and_icc() {
        let mut backend = SimulatedWin32Backend::default();
        backend
            .icc_files
            .insert("srgb.icc".to_string(), vec![1, 2, 3, 4]);
        backend.monitors.get_mut(&1).unwrap().1 = Some("srgb.icc".to_string());

        let mut wnd = Win32VoutWindow::open(backend, VlcWindowVars::default()).unwrap();
        let hwnd = wnd.sys.as_ref().unwrap().hwnd.unwrap();
        assert_eq!(
            wnd.reports.first(),
            Some(&VlcWindowReport::IccProfile(Some(VlcIccProfile {
                data: vec![1, 2, 3, 4]
            })))
        );

        // Coalesced WM_SIZE events flush only the latest requested dimensions.
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_SIZE,
            wparam: 0,
            lparam: ((480isize) << 16) | 640isize,
        });
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_SIZE,
            wparam: 0,
            lparam: ((1080isize) << 16) | 1920isize,
        });
        assert_eq!(wnd.flush_resize_compressor(), 1);
        assert_eq!(
            wnd.reports.last(),
            Some(&VlcWindowReport::Size {
                width: 1920,
                height: 1080
            })
        );

        // Mouse capture + WM_CAPTURECHANGED releases all pressed buttons.
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_LBUTTONDOWN,
            wparam: 0,
            lparam: 0,
        });
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_RBUTTONDOWN,
            wparam: 0,
            lparam: 0,
        });
        assert_eq!(wnd.backend.captured_hwnd, Some(hwnd));
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_CAPTURECHANGED,
            wparam: 0,
            lparam: 0,
        });
        assert_eq!(wnd.sys.as_ref().unwrap().button_pressed, 0);

        // Title update via SetTitle + WM_VLC_CHANGE_TEXT.
        wnd.set_title("My Video").unwrap();
        wnd.win_vout_event_proc(WinMsg {
            hwnd,
            message: WM_VLC_CHANGE_TEXT,
            wparam: 0,
            lparam: 0,
        });
        assert_eq!(wnd.backend.windows.get(&hwnd).unwrap().title, "My Video");

        wnd.close();
        assert!(wnd.sys.is_none());
        assert_eq!(vlc_module_metadata().capability, "vout window");
    }
}
