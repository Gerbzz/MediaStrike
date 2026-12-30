//! Pure-Rust port of `videolan/vlc` `modules/video_output/window_os2.c`
//! ("OS/2 non-embedded video window provider").
//!
//! Upstream copyright & license:
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Authors: KO Myung-Hun <komh@chollian.net>
//! - GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Window class name registered with OS/2 Presentation Manager (`WC_VLC_WINDOW_OS2`).
pub const WC_VLC_WINDOW_OS2: &str = "WC_VLC_WINDOW_OS2";

/// Default frame title passed to `WinCreateStdWindow`.
pub const DEFAULT_WINDOW_TITLE: &str = "VLC Video Window";

/// Default mouse-hide timeout in milliseconds when not overridden by `"mouse-hide-timeout"`.
pub const DEFAULT_MOUSE_HIDE_TIMEOUT_MS: u32 = 1000;

/// Default simulated OS/2 desktop dimensions when not explicitly configured.
pub const DEFAULT_SCREEN_WIDTH: i32 = 1920;
pub const DEFAULT_SCREEN_HEIGHT: i32 = 1080;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Static module descriptor for `window_os2`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: "OS/2 window",
    description: "OS/2 non-embeded window video",
    subcategory: "SUBCAT_VIDEO_VOUT",
    capability: "vout window",
    score: 30,
};

// ---------------------------------------------------------------------------
// OS/2 Presentation Manager constants
// ---------------------------------------------------------------------------

pub const NULLHANDLE: usize = 0;
pub const HWND_DESKTOP: usize = 1;
pub const HWND_TOP: usize = 3;
pub const HWND_OBJECT: usize = 4;

pub const WM_SIZE: u32 = 0x0007;
pub const WM_TIMER: u32 = 0x0024;
pub const WM_CLOSE: u32 = 0x0029;
pub const WM_QUIT: u32 = 0x002A;
pub const WM_TRANSLATEACCEL: u32 = 0x005B;

pub const WM_MOUSEFIRST: u32 = 0x0070;
pub const WM_MOUSEMOVE: u32 = 0x0070;
pub const WM_BUTTON1DOWN: u32 = 0x0071;
pub const WM_BUTTON1UP: u32 = 0x0072;
pub const WM_BUTTON1DBLCLK: u32 = 0x0073;
pub const WM_BUTTON2DOWN: u32 = 0x0074;
pub const WM_BUTTON2UP: u32 = 0x0075;
pub const WM_BUTTON2DBLCLK: u32 = 0x0076;
pub const WM_BUTTON3DOWN: u32 = 0x0077;
pub const WM_BUTTON3UP: u32 = 0x0078;
pub const WM_BUTTON3DBLCLK: u32 = 0x0079;
pub const WM_MOUSELAST: u32 = 0x0079;

pub const WM_CHAR: u32 = 0x007A;

pub const WM_EXTMOUSEFIRST: u32 = 0x0410;
pub const WM_EXTMOUSELAST: u32 = 0x041E;
pub const WM_MOUSELEAVE: u32 = 0x041F;

pub const WM_USER: u32 = 0x1000;
pub const WM_VLC_ENABLE: u32 = WM_USER + 1;
pub const WM_VLC_RESIZE: u32 = WM_USER + 2;
pub const WM_VLC_SETSTATE: u32 = WM_USER + 3;
pub const WM_VLC_FULLSCREEN: u32 = WM_USER + 4;
pub const WM_VLC_SETTITLE: u32 = WM_USER + 5;

pub const TID_HIDE_MOUSE: u16 = 0x1010;

// OS/2 frame creation and style flags
pub const FCF_TITLEBAR: u32 = 0x0000_0001;
pub const FCF_SYSMENU: u32 = 0x0000_0002;
pub const FCF_MINMAX: u32 = 0x0000_000C;
pub const FCF_SIZEBORDER: u32 = 0x0000_0010;
pub const FCF_TASKLIST: u32 = 0x0000_0400;

pub const FID_SYSMENU: u16 = 0x8002;
pub const FID_TITLEBAR: u16 = 0x8003;
pub const FID_MINMAX: u16 = 0x8004;

pub const QWL_STYLE: i32 = -2;
pub const FS_SIZEBORDER: u32 = 0x0000_0002;

pub const CS_SIZEREDRAW: u32 = 0x0000_0004;
pub const CS_MOVENOTIFY: u32 = 0x0000_0008;
pub const WS_VISIBLE: u32 = 0x8000_0000;

pub const SWP_SIZE: u32 = 0x0001;
pub const SWP_MOVE: u32 = 0x0002;
pub const SWP_ZORDER: u32 = 0x0004;
pub const SWP_SHOW: u32 = 0x0008;
pub const SWP_ACTIVATE: u32 = 0x0080;

pub const SV_CXSCREEN: i32 = 20;
pub const SV_CYSCREEN: i32 = 21;

// OS/2 PM keyboard message flags (`KC_*`)
pub const KC_CHAR: u16 = 0x0001;
pub const KC_VIRTUALKEY: u16 = 0x0002;
pub const KC_KEYUP: u16 = 0x0040;
pub const KC_SHIFT: u16 = 0x0200;
pub const KC_CTRL: u16 = 0x0400;
pub const KC_ALT: u16 = 0x0800;

// OS/2 PM virtual keys (`VK_*`)
pub const VK_BACKSPACE: u16 = 0x05;
pub const VK_TAB: u16 = 0x06;
pub const VK_NEWLINE: u16 = 0x08;
pub const VK_ENTER: u16 = 0x1E;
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

// VLC mouse buttons (`<vlc_mouse.h>`)
pub const MOUSE_BUTTON_LEFT: u32 = 0;
pub const MOUSE_BUTTON_CENTER: u32 = 1;
pub const MOUSE_BUTTON_RIGHT: u32 = 2;

// VLC keys & modifiers (`<vlc_actions.h>`)
pub const KEY_MODIFIER_ALT: i32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: i32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;

pub const KEY_LEFT: i32 = 0x0021_0000;
pub const KEY_RIGHT: i32 = 0x0022_0000;
pub const KEY_UP: i32 = 0x0023_0000;
pub const KEY_DOWN: i32 = 0x0024_0000;
pub const KEY_ENTER: i32 = 0x000D;
pub const KEY_TAB: i32 = 0x0009;
pub const KEY_ESC: i32 = 0x001B;
pub const KEY_BACKSPACE: i32 = 0x0008;
pub const KEY_HOME: i32 = 0x0025_0000;
pub const KEY_END: i32 = 0x0026_0000;
pub const KEY_INSERT: i32 = 0x0027_0000;
pub const KEY_DELETE: i32 = 0x0028_0000;
pub const KEY_PAGEUP: i32 = 0x0029_0000;
pub const KEY_PAGEDOWN: i32 = 0x002A_0000;
pub const KEY_F1: i32 = 0x0031_0000;
pub const KEY_F2: i32 = 0x0032_0000;
pub const KEY_F3: i32 = 0x0033_0000;
pub const KEY_F4: i32 = 0x0034_0000;
pub const KEY_F5: i32 = 0x0035_0000;
pub const KEY_F6: i32 = 0x0036_0000;
pub const KEY_F7: i32 = 0x0037_0000;
pub const KEY_F8: i32 = 0x0038_0000;
pub const KEY_F9: i32 = 0x0039_0000;
pub const KEY_F10: i32 = 0x003A_0000;
pub const KEY_F11: i32 = 0x003B_0000;
pub const KEY_F12: i32 = 0x003C_0000;

/// Entry in the `pmkeys_to_vlckeys` mapping table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PmKeyMapping {
    pub pm_key: u16,
    pub vlc_key: i32,
}

/// Static lookup table mapping OS/2 PM virtual key codes (`VK_*`) to VLC keys.
pub const PMKEYS_TO_VLCKEYS: &[PmKeyMapping] = &[
    PmKeyMapping { pm_key: VK_LEFT, vlc_key: KEY_LEFT },
    PmKeyMapping { pm_key: VK_RIGHT, vlc_key: KEY_RIGHT },
    PmKeyMapping { pm_key: VK_UP, vlc_key: KEY_UP },
    PmKeyMapping { pm_key: VK_DOWN, vlc_key: KEY_DOWN },
    PmKeyMapping { pm_key: VK_SPACE, vlc_key: ' ' as i32 },
    PmKeyMapping { pm_key: VK_NEWLINE, vlc_key: KEY_ENTER },
    PmKeyMapping { pm_key: VK_ENTER, vlc_key: KEY_ENTER },
    PmKeyMapping { pm_key: VK_F1, vlc_key: KEY_F1 },
    PmKeyMapping { pm_key: VK_F2, vlc_key: KEY_F2 },
    PmKeyMapping { pm_key: VK_F3, vlc_key: KEY_F3 },
    PmKeyMapping { pm_key: VK_F4, vlc_key: KEY_F4 },
    PmKeyMapping { pm_key: VK_F5, vlc_key: KEY_F5 },
    PmKeyMapping { pm_key: VK_F6, vlc_key: KEY_F6 },
    PmKeyMapping { pm_key: VK_F7, vlc_key: KEY_F7 },
    PmKeyMapping { pm_key: VK_F8, vlc_key: KEY_F8 },
    PmKeyMapping { pm_key: VK_F9, vlc_key: KEY_F9 },
    PmKeyMapping { pm_key: VK_F10, vlc_key: KEY_F10 },
    PmKeyMapping { pm_key: VK_F11, vlc_key: KEY_F11 },
    PmKeyMapping { pm_key: VK_F12, vlc_key: KEY_F12 },
    PmKeyMapping { pm_key: VK_HOME, vlc_key: KEY_HOME },
    PmKeyMapping { pm_key: VK_END, vlc_key: KEY_END },
    PmKeyMapping { pm_key: VK_INSERT, vlc_key: KEY_INSERT },
    PmKeyMapping { pm_key: VK_DELETE, vlc_key: KEY_DELETE },
    PmKeyMapping { pm_key: VK_ESC, vlc_key: KEY_ESC },
    PmKeyMapping { pm_key: VK_PAGEUP, vlc_key: KEY_PAGEUP },
    PmKeyMapping { pm_key: VK_PAGEDOWN, vlc_key: KEY_PAGEDOWN },
    PmKeyMapping { pm_key: VK_TAB, vlc_key: KEY_TAB },
    PmKeyMapping { pm_key: VK_BACKSPACE, vlc_key: KEY_BACKSPACE },
];

/// Converts an OS/2 Presentation Manager virtual key code (`VK_*`) into a VLC key code (`ConvertKey`).
pub fn convert_key(pm_key: u16) -> i32 {
    if pm_key == 0 {
        return 0;
    }
    for entry in PMKEYS_TO_VLCKEYS {
        if entry.pm_key == pm_key {
            return entry.vlc_key;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// MPARAM helpers
// ---------------------------------------------------------------------------

/// Packs two 16-bit signed/unsigned values into a 32-bit `MPARAM`.
pub const fn mp_from_2short(low: u16, high: u16) -> usize {
    (low as usize) | ((high as usize) << 16)
}

/// Packs a 32-bit integer into `MPARAM` (`MPFROMLONG`).
pub const fn mp_from_long(val: i32) -> usize {
    (val as u32) as usize
}

/// Extracts the low 16 bits from `MPARAM` (`SHORT1FROMMP`).
pub const fn short1_from_mp(mp: usize) -> u16 {
    (mp & 0xFFFF) as u16
}

/// Extracts the high 16 bits from `MPARAM` (`SHORT2FROMMP`).
pub const fn short2_from_mp(mp: usize) -> u16 {
    ((mp >> 16) & 0xFFFF) as u16
}

/// Extracts the signed 32-bit value from `MPARAM` (`LONGFROMMP`).
pub const fn long_from_mp(mp: usize) -> i32 {
    (mp as u32) as i32
}

/// Extracts the high byte of a 16-bit value (`HIBYTE`).
pub const fn hibyte(val: u16) -> u8 {
    (val >> 8) as u8
}

// ---------------------------------------------------------------------------
// OS/2 geometry & process structures
// ---------------------------------------------------------------------------

/// OS/2 rectangle (`RECTL`). Note OS/2 PM uses bottom-left origin (`y_top >= y_bottom`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RectL {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

impl RectL {
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self { x_left, y_bottom, x_right, y_top }
    }

    pub const fn width(&self) -> i32 {
        self.x_right - self.x_left
    }

    pub const fn height(&self) -> i32 {
        self.y_top - self.y_bottom
    }

    pub const fn contains(&self, pt: PointL) -> bool {
        pt.x >= self.x_left && pt.x < self.x_right && pt.y >= self.y_bottom && pt.y < self.y_top
    }
}

/// OS/2 point (`POINTL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PointL {
    pub x: i32,
    pub y: i32,
}

/// OS/2 Set Window Position structure (`SWP`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Swp {
    pub fl: u32,
    pub cy: i32,
    pub cx: i32,
    pub y: i32,
    pub x: i32,
    pub hwnd_insert_behind: usize,
    pub hwnd: usize,
}

/// OS/2 Process Information Block (`PIB`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Pib {
    /// Application type (`2` = VIO / text-windowed, `3` = Presentation Manager).
    pub pib_ultype: u32,
}

impl Default for Pib {
    fn default() -> Self {
        Self { pib_ultype: 2 }
    }
}

/// Morphs a VIO process into a Presentation Manager process (`MorphToPM`).
pub fn morph_to_pm(pib: &mut Pib) {
    if pib.pib_ultype == 2 {
        pib.pib_ultype = 3;
    }
}

// ---------------------------------------------------------------------------
// VLC window types & callbacks
// ---------------------------------------------------------------------------

/// Window handle kind (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    /// Native OS/2 / Win32 HWND (`VLC_WINDOW_TYPE_HWND`).
    Hwnd,
}

/// Native window handle payload (`wnd->handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(usize),
}

/// Window capabilities reported by the provider (`wnd->info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Window enable configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            width: 640,
            height: 480,
        }
    }
}

/// Events emitted by the window via `vlc_window_Report*`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcWindowEvent {
    Close,
    Size { width: u16, height: u16 },
    MouseMoved { x: i16, y: i16 },
    MousePressed(u32),
    MouseReleased(u32),
    MouseDoubleClick(u32),
    KeyPress(i32),
}

/// Message payload carried through the OS/2 PM queue.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PmPayload {
    None,
    Enable(VlcWindowCfg),
    Title(String),
}

/// Message queued for `WndProc`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmMessage {
    pub hwnd: usize,
    pub msg: u32,
    pub mp1: usize,
    pub mp2: usize,
    pub payload: PmPayload,
}

impl PmMessage {
    pub fn new(hwnd: usize, msg: u32, mp1: usize, mp2: usize) -> Self {
        Self {
            hwnd,
            msg,
            mp1,
            mp2,
            payload: PmPayload::None,
        }
    }
}

/// Frame decoration insets used by `WinCalcFrameRect` in the pure-Rust PM model.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FrameInsets {
    pub border: i32,
    pub titlebar: i32,
}

impl Default for FrameInsets {
    fn default() -> Self {
        Self { border: 4, titlebar: 22 }
    }
}

/// Simulated Presentation Manager desktop/window state for deterministic headless operation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PmState {
    pub pib: Pib,
    pub class_registered: bool,
    pub screen_width: i32,
    pub screen_height: i32,
    pub focus_hwnd: usize,
    pub capture_hwnd: usize,
    pub pointer_visible: bool,
    pub pointer_pos: PointL,
    pub timer_active: bool,
    pub timer_timeout_ms: u32,
    pub frame_visible: bool,
    pub frame_style: u32,
    pub sysmenu_parent: usize,
    pub titlebar_parent: usize,
    pub minmax_parent: usize,
    pub client_enabled: bool,
    pub window_title: String,
    pub frame_rect: RectL,
    pub client_bounds: RectL,
    pub insets: FrameInsets,
    pub quit_posted: bool,
    pub queue: VecDeque<PmMessage>,
    pub create_frame_should_fail: bool,
}

impl Default for PmState {
    fn default() -> Self {
        Self {
            pib: Pib::default(),
            class_registered: false,
            screen_width: DEFAULT_SCREEN_WIDTH,
            screen_height: DEFAULT_SCREEN_HEIGHT,
            focus_hwnd: NULLHANDLE,
            capture_hwnd: NULLHANDLE,
            pointer_visible: true,
            pointer_pos: PointL { x: 100, y: 100 },
            timer_active: false,
            timer_timeout_ms: 0,
            frame_visible: false,
            frame_style: 0,
            sysmenu_parent: NULLHANDLE,
            titlebar_parent: NULLHANDLE,
            minmax_parent: NULLHANDLE,
            client_enabled: true,
            window_title: String::new(),
            frame_rect: RectL::default(),
            client_bounds: RectL::default(),
            insets: FrameInsets::default(),
            quit_posted: false,
            queue: VecDeque::new(),
            create_frame_should_fail: false,
        }
    }
}

impl PmState {
    /// Emulates `WinCalcFrameRect(frame, rcl, frame_to_client)`.
    pub fn calc_frame_rect(&self, rcl: &mut RectL, frame_to_client: bool) {
        let has_border = (self.frame_style & FS_SIZEBORDER) != 0;
        let has_title = self.titlebar_parent != HWND_OBJECT && self.titlebar_parent != NULLHANDLE;
        let bw = if has_border { self.insets.border } else { 0 };
        let th = if has_title { self.insets.titlebar } else { 0 };

        if frame_to_client {
            rcl.x_left += bw;
            rcl.x_right -= bw;
            rcl.y_bottom += bw;
            rcl.y_top -= bw + th;
        } else {
            rcl.x_left -= bw;
            rcl.x_right += bw;
            rcl.y_bottom -= bw;
            rcl.y_top += bw + th;
        }
    }

    fn update_client_bounds_from_frame(&mut self) {
        let mut r = self.frame_rect;
        self.calc_frame_rect(&mut r, true);
        self.client_bounds = r;
    }

    fn win_set_window_pos(&mut self, x: i32, y: i32, cx: i32, cy: i32, flags: u32) {
        if (flags & SWP_MOVE) != 0 {
            let w = self.frame_rect.width();
            let h = self.frame_rect.height();
            self.frame_rect.x_left = x;
            self.frame_rect.y_bottom = y;
            self.frame_rect.x_right = x + w;
            self.frame_rect.y_top = y + h;
        }
        if (flags & SWP_SIZE) != 0 {
            self.frame_rect.x_right = self.frame_rect.x_left + cx;
            self.frame_rect.y_top = self.frame_rect.y_bottom + cy;
        }
        if (flags & SWP_SHOW) != 0 {
            self.frame_visible = true;
        }
        self.update_client_bounds_from_frame();
    }
}

/// Private module state (`vout_window_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutWindowSys {
    pub tid: u32,
    pub hab: usize,
    pub hmq: usize,
    pub frame: usize,
    pub client: usize,
    pub i_screen_width: i32,
    pub i_screen_height: i32,
    pub client_rect: RectL,
    pub button_pressed: u32,
    pub is_mouse_hidden: bool,
    pub cursor_timeout: u32,
    pub pm: PmState,
}

/// Window operation table (`struct vlc_window_operations`).
#[derive(Debug, Copy, Clone)]
pub struct VlcWindowOps {
    pub enable: fn(&mut VlcWindow, &VlcWindowCfg) -> VlcResult<()>,
    pub disable: fn(&mut VlcWindow),
    pub resize: fn(&mut VlcWindow, u32, u32),
    pub destroy: fn(&mut VlcWindow),
    pub set_state: fn(&mut VlcWindow, u32),
    pub unset_fullscreen: fn(&mut VlcWindow),
    pub set_fullscreen: fn(&mut VlcWindow, Option<&str>),
    pub set_title: fn(&mut VlcWindow, &str),
}

/// Default operations table (`ops`) bound by [`open`].
pub const WINDOW_OPS: VlcWindowOps = VlcWindowOps {
    enable,
    disable,
    resize,
    destroy: close,
    set_state,
    unset_fullscreen,
    set_fullscreen,
    set_title,
};

/// Pure-Rust representation of `vlc_window_t` for the OS/2 PM window provider.
#[derive(Debug, Clone)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub ops: Option<VlcWindowOps>,
    pub info: VlcWindowInfo,
    pub sys: Option<VoutWindowSys>,
    vars: HashMap<String, VlcValue>,
    events: Vec<VlcWindowEvent>,
    errors: Vec<String>,
}

impl Default for VlcWindow {
    fn default() -> Self {
        let mut vars = HashMap::new();
        vars.insert("mouse-events".to_string(), VlcValue::Bool(true));
        vars.insert("keyboard-events".to_string(), VlcValue::Bool(true));
        vars.insert(
            "mouse-hide-timeout".to_string(),
            VlcValue::Int(DEFAULT_MOUSE_HIDE_TIMEOUT_MS as i64),
        );
        Self {
            window_type: VlcWindowType::Unknown,
            handle: VlcWindowHandle::None,
            ops: None,
            info: VlcWindowInfo::default(),
            sys: None,
            vars,
            events: Vec::new(),
            errors: Vec::new(),
        }
    }
}

impl VlcWindow {
    /// Creates a new `VlcWindow` with standard default variables.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a window variable (`var_Set*`).
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Reads an inherited boolean variable (`var_InheritBool`), defaulting to `false`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        matches!(self.vars.get(name), Some(VlcValue::Bool(true)))
    }

    /// Reads an inherited integer variable (`var_InheritInteger`), defaulting to `0`.
    pub fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }

    /// Returns all window events reported by `WndProc`.
    pub fn events(&self) -> &[VlcWindowEvent] {
        &self.events
    }

    /// Clears recorded events and returns them.
    pub fn drain_events(&mut self) -> Vec<VlcWindowEvent> {
        std::mem::take(&mut self.events)
    }

    /// Returns recorded error messages (`msg_Err`).
    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    fn report_close(&mut self) {
        self.events.push(VlcWindowEvent::Close);
    }

    fn report_size(&mut self, width: u16, height: u16) {
        self.events.push(VlcWindowEvent::Size { width, height });
    }

    fn report_mouse_moved(&mut self, x: i16, y: i16) {
        self.events.push(VlcWindowEvent::MouseMoved { x, y });
    }

    fn report_mouse_pressed(&mut self, button: u32) {
        self.events.push(VlcWindowEvent::MousePressed(button));
    }

    fn report_mouse_released(&mut self, button: u32) {
        self.events.push(VlcWindowEvent::MouseReleased(button));
    }

    fn report_mouse_double_click(&mut self, button: u32) {
        self.events.push(VlcWindowEvent::MouseDoubleClick(button));
    }

    fn report_key_press(&mut self, key: i32) {
        self.events.push(VlcWindowEvent::KeyPress(key));
    }
}

// ---------------------------------------------------------------------------
// Mouse press / release helpers
// ---------------------------------------------------------------------------

/// Handles mouse button press (`MousePressed`).
pub fn mouse_pressed(wnd: &mut VlcWindow, hwnd: usize, button: u32) {
    if let Some(sys) = wnd.sys.as_mut() {
        if sys.pm.focus_hwnd != hwnd {
            sys.pm.focus_hwnd = hwnd;
        }
        if sys.button_pressed == 0 {
            sys.pm.capture_hwnd = hwnd;
        }
        if button < 32 {
            sys.button_pressed |= 1u32 << button;
        }
    }
    wnd.report_mouse_pressed(button);
}

/// Handles mouse button release (`MouseReleased`).
pub fn mouse_released(wnd: &mut VlcWindow, button: u32) {
    if let Some(sys) = wnd.sys.as_mut() {
        if button < 32 {
            sys.button_pressed &= !(1u32 << button);
        }
        if sys.button_pressed == 0 {
            sys.pm.capture_hwnd = NULLHANDLE;
        }
    }
    wnd.report_mouse_released(button);
}

// ---------------------------------------------------------------------------
// PM Window Procedure (`WndProc`)
// ---------------------------------------------------------------------------

fn is_mouse_message(msg: u32) -> bool {
    (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg)
        || (WM_EXTMOUSEFIRST..=WM_EXTMOUSELAST).contains(&msg)
        || msg == WM_MOUSELEAVE
}

/// Processes a single OS/2 Presentation Manager message (`WndProc`), returning the `MRESULT`.
pub fn wnd_proc(wnd: &mut VlcWindow, msg: &PmMessage) -> usize {
    let Some(mut sys) = wnd.sys.take() else {
        return 0;
    };

    if sys.is_mouse_hidden && is_mouse_message(msg.msg) {
        sys.pm.pointer_visible = true;
        sys.is_mouse_hidden = false;
        sys.pm.timer_active = true;
        sys.pm.timer_timeout_ms = sys.cursor_timeout;
    }

    let mut result: usize = 1; // TRUE

    match msg.msg {
        WM_CLOSE => {
            wnd.report_close();
            sys.pm.quit_posted = true;
            result = 0;
        }

        WM_SIZE => {
            let w = short1_from_mp(msg.mp2);
            let h = short2_from_mp(msg.mp2);
            wnd.report_size(w, h);
            result = 0;
        }

        WM_MOUSEMOVE => {
            let mouse_x = short1_from_mp(msg.mp1) as i16;
            let raw_y = short2_from_mp(msg.mp1) as i16 as i32;
            let h = sys.pm.client_bounds.height();
            let mouse_y = ((h - raw_y) - 1) as i16;
            wnd.report_mouse_moved(mouse_x, mouse_y);
            result = 0; // WinDefWindowProc
        }

        WM_BUTTON1DOWN => {
            wnd.sys = Some(sys);
            mouse_pressed(wnd, msg.hwnd, MOUSE_BUTTON_LEFT);
            return result;
        }
        WM_BUTTON2DOWN => {
            wnd.sys = Some(sys);
            mouse_pressed(wnd, msg.hwnd, MOUSE_BUTTON_RIGHT);
            return result;
        }
        WM_BUTTON3DOWN => {
            wnd.sys = Some(sys);
            mouse_pressed(wnd, msg.hwnd, MOUSE_BUTTON_CENTER);
            return result;
        }

        WM_BUTTON1UP => {
            wnd.sys = Some(sys);
            mouse_released(wnd, MOUSE_BUTTON_LEFT);
            return result;
        }
        WM_BUTTON2UP => {
            wnd.sys = Some(sys);
            mouse_released(wnd, MOUSE_BUTTON_RIGHT);
            return result;
        }
        WM_BUTTON3UP => {
            wnd.sys = Some(sys);
            mouse_released(wnd, MOUSE_BUTTON_CENTER);
            return result;
        }

        WM_BUTTON1DBLCLK => wnd.report_mouse_double_click(MOUSE_BUTTON_LEFT),
        WM_BUTTON2DBLCLK => wnd.report_mouse_double_click(MOUSE_BUTTON_RIGHT),
        WM_BUTTON3DBLCLK => wnd.report_mouse_double_click(MOUSE_BUTTON_CENTER),

        WM_TRANSLATEACCEL => {
            // We have no accelerator table at all
            result = 0;
        }

        WM_CHAR => {
            let flags = short1_from_mp(msg.mp1);
            let ch = short1_from_mp(msg.mp2);
            let vk = short2_from_mp(msg.mp2);
            let mut key: i32 = 0;

            if (flags & KC_KEYUP) == 0 {
                if (flags & KC_VIRTUALKEY) != 0 {
                    key = convert_key(vk);
                } else if (flags & KC_CHAR) != 0 && hibyte(ch) == 0 {
                    key = (ch as u8).to_ascii_lowercase() as i32;
                }

                if key != 0 {
                    if (flags & KC_SHIFT) != 0 {
                        key |= KEY_MODIFIER_SHIFT;
                    }
                    if (flags & KC_CTRL) != 0 {
                        key |= KEY_MODIFIER_CTRL;
                    }
                    if (flags & KC_ALT) != 0 {
                        key |= KEY_MODIFIER_ALT;
                    }
                    wnd.report_key_press(key);
                }
            }
        }

        WM_TIMER => {
            if !sys.is_mouse_hidden && short1_from_mp(msg.mp1) == TID_HIDE_MOUSE {
                let pt = sys.pm.pointer_pos;
                let inside_client = sys.pm.client_bounds.contains(pt);
                if inside_client {
                    sys.pm.pointer_visible = false;
                    sys.is_mouse_hidden = true;
                    sys.pm.timer_active = false;
                }
            }
        }

        WM_VLC_ENABLE => {
            if long_from_mp(msg.mp1) == 0 {
                sys.pm.frame_visible = false;
            } else if let PmPayload::Enable(cfg) = &msg.payload {
                if cfg.is_decorated {
                    sys.pm.sysmenu_parent = sys.frame;
                    sys.pm.titlebar_parent = sys.frame;
                    sys.pm.minmax_parent = sys.frame;
                    sys.pm.frame_style |= FS_SIZEBORDER;
                } else {
                    sys.pm.sysmenu_parent = HWND_OBJECT;
                    sys.pm.titlebar_parent = HWND_OBJECT;
                    sys.pm.minmax_parent = HWND_OBJECT;
                    sys.pm.frame_style &= !FS_SIZEBORDER;
                }

                let mouse_support = wnd.var_inherit_bool("mouse-events");
                let key_support = wnd.var_inherit_bool("keyboard-events");
                sys.pm.client_enabled = mouse_support || key_support;

                let w = cfg.width as i32;
                let h = cfg.height as i32;
                sys.client_rect.x_left = (sys.i_screen_width - w) / 2;
                sys.client_rect.y_bottom = (sys.i_screen_height - h) / 2;
                sys.client_rect.x_right = sys.client_rect.x_left + w;
                sys.client_rect.y_top = sys.client_rect.y_bottom + h;

                let mut rcl = if cfg.is_fullscreen {
                    RectL::new(0, 0, sys.i_screen_width, sys.i_screen_height)
                } else {
                    sys.client_rect
                };

                sys.pm.calc_frame_rect(&mut rcl, false);
                sys.pm.win_set_window_pos(
                    rcl.x_left,
                    rcl.y_bottom,
                    rcl.width(),
                    rcl.height(),
                    SWP_ZORDER | SWP_MOVE | SWP_SIZE | SWP_SHOW | SWP_ACTIVATE,
                );
            }
        }

        WM_VLC_RESIZE => {
            let mut rcl = RectL::new(0, 0, long_from_mp(msg.mp1), long_from_mp(msg.mp2));
            sys.pm.calc_frame_rect(&mut rcl, false);
            sys.pm.win_set_window_pos(0, 0, rcl.width(), rcl.height(), SWP_SIZE);

            let mut client_rect = sys.pm.frame_rect;
            sys.pm.calc_frame_rect(&mut client_rect, true);
            sys.client_rect = client_rect;
        }

        WM_VLC_SETSTATE => {
            // Upstream marks TODO; state message is acknowledged cleanly.
        }

        WM_VLC_FULLSCREEN => {
            let mut rcl = if long_from_mp(msg.mp1) != 0 {
                let mut saved = sys.pm.frame_rect;
                sys.pm.calc_frame_rect(&mut saved, true);
                sys.client_rect = saved;
                RectL::new(0, 0, sys.i_screen_width, sys.i_screen_height)
            } else {
                sys.client_rect
            };

            sys.pm.calc_frame_rect(&mut rcl, false);
            sys.pm.win_set_window_pos(
                rcl.x_left,
                rcl.y_bottom,
                rcl.width(),
                rcl.height(),
                SWP_MOVE | SWP_SIZE | SWP_ZORDER | SWP_SHOW | SWP_ACTIVATE,
            );
        }

        WM_VLC_SETTITLE => {
            if let PmPayload::Title(title) = &msg.payload {
                sys.pm.window_title = title.clone();
            }
        }

        _ => {
            result = 0; // WinDefWindowProc
        }
    }

    wnd.sys = Some(sys);
    result
}

/// Drains and dispatches all queued Presentation Manager messages via [`wnd_proc`].
pub fn pump_messages(wnd: &mut VlcWindow) -> usize {
    let mut processed = 0;
    loop {
        let next = wnd
            .sys
            .as_mut()
            .and_then(|sys| sys.pm.queue.pop_front());
        let Some(msg) = next else {
            break;
        };
        wnd_proc(wnd, &msg);
        processed += 1;
    }
    processed
}

// ---------------------------------------------------------------------------
// Module entry points & vlc_window_operations
// ---------------------------------------------------------------------------

/// Initializes the OS/2 PM video window (`Open` + `PMThread` initialization).
pub fn open(wnd: &mut VlcWindow) -> VlcResult<()> {
    let mut sys = VoutWindowSys {
        tid: 1,
        hab: 0x0001_0001,
        hmq: 0x0002_0001,
        frame: 0x0003_0001,
        client: 0x0004_0001,
        ..VoutWindowSys::default()
    };

    morph_to_pm(&mut sys.pm.pib);
    sys.pm.class_registered = true;

    let frame_flags = FCF_SYSMENU | FCF_TITLEBAR | FCF_MINMAX | FCF_SIZEBORDER | FCF_TASKLIST;
    if sys.pm.create_frame_should_fail {
        wnd.errors.push("cannot create a frame window".to_string());
        return Err(VlcError::Generic("cannot create a frame window".to_string()));
    }

    let _ = (CS_SIZEREDRAW | CS_MOVENOTIFY, WS_VISIBLE, frame_flags);
    sys.pm.frame_visible = true;
    sys.pm.frame_style = FS_SIZEBORDER;
    sys.pm.sysmenu_parent = sys.frame;
    sys.pm.titlebar_parent = sys.frame;
    sys.pm.minmax_parent = sys.frame;
    sys.pm.window_title = DEFAULT_WINDOW_TITLE.to_string();

    let timeout = wnd.var_inherit_integer("mouse-hide-timeout").max(0) as u32;
    sys.cursor_timeout = timeout;
    sys.pm.timer_active = true;
    sys.pm.timer_timeout_ms = timeout;

    sys.i_screen_width = sys.pm.screen_width;
    sys.i_screen_height = sys.pm.screen_height;

    let client_handle = sys.client;
    wnd.sys = Some(sys);
    wnd.window_type = VlcWindowType::Hwnd;
    wnd.handle = VlcWindowHandle::Hwnd(client_handle);
    wnd.ops = Some(WINDOW_OPS);
    wnd.info.has_double_click = true;

    Ok(())
}

fn post_msg(wnd: &mut VlcWindow, msg: u32, mp1: usize, mp2: usize, payload: PmPayload) {
    if let Some(sys) = wnd.sys.as_mut() {
        let hwnd = sys.client;
        sys.pm.queue.push_back(PmMessage {
            hwnd,
            msg,
            mp1,
            mp2,
            payload,
        });
    }
}

/// Posts `WM_VLC_ENABLE` with `TRUE` and the configuration (`Enable`).
pub fn enable(wnd: &mut VlcWindow, cfg: &VlcWindowCfg) -> VlcResult<()> {
    if wnd.sys.is_none() {
        return Err(VlcError::NoObj);
    }
    post_msg(wnd, WM_VLC_ENABLE, mp_from_long(1), 0, PmPayload::Enable(*cfg));
    Ok(())
}

/// Posts `WM_VLC_ENABLE` with `FALSE` (`Disable`).
pub fn disable(wnd: &mut VlcWindow) {
    post_msg(wnd, WM_VLC_ENABLE, mp_from_long(0), 0, PmPayload::None);
}

/// Posts `WM_VLC_RESIZE` (`Resize`).
pub fn resize(wnd: &mut VlcWindow, width: u32, height: u32) {
    post_msg(
        wnd,
        WM_VLC_RESIZE,
        mp_from_long(width as i32),
        mp_from_long(height as i32),
        PmPayload::None,
    );
}

/// Tears down the OS/2 PM window and restores pointer visibility if hidden (`Close`).
pub fn close(wnd: &mut VlcWindow) {
    if let Some(mut sys) = wnd.sys.take() {
        sys.pm.quit_posted = true;
        sys.pm.frame_visible = false;
        if sys.is_mouse_hidden {
            sys.pm.pointer_visible = true;
            sys.is_mouse_hidden = false;
        }
        sys.pm.queue.clear();
    }
    wnd.handle = VlcWindowHandle::None;
    wnd.window_type = VlcWindowType::Unknown;
    wnd.ops = None;
}

/// Posts `WM_VLC_SETSTATE` (`SetState`).
pub fn set_state(wnd: &mut VlcWindow, state: u32) {
    post_msg(wnd, WM_VLC_SETSTATE, mp_from_long(state as i32), 0, PmPayload::None);
}

/// Posts `WM_VLC_FULLSCREEN` with `FALSE` (`UnsetFullscreen`).
pub fn unset_fullscreen(wnd: &mut VlcWindow) {
    post_msg(wnd, WM_VLC_FULLSCREEN, mp_from_long(0), 0, PmPayload::None);
}

/// Posts `WM_VLC_FULLSCREEN` with `TRUE` (`SetFullscreen`).
pub fn set_fullscreen(wnd: &mut VlcWindow, _id: Option<&str>) {
    post_msg(wnd, WM_VLC_FULLSCREEN, mp_from_long(1), 0, PmPayload::None);
}

/// Posts `WM_VLC_SETTITLE` (`SetTitle`).
pub fn set_title(wnd: &mut VlcWindow, title: &str) {
    post_msg(
        wnd,
        WM_VLC_SETTITLE,
        0,
        0,
        PmPayload::Title(title.to_string()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_and_key_conversion() {
        assert_eq!(MODULE_DESCRIPTOR.shortname, "OS/2 window");
        assert_eq!(MODULE_DESCRIPTOR.description, "OS/2 non-embeded window video");
        assert_eq!(MODULE_DESCRIPTOR.capability, "vout window");
        assert_eq!(MODULE_DESCRIPTOR.score, 30);

        assert_eq!(convert_key(0), 0);
        assert_eq!(convert_key(0xFFFF), 0);
        assert_eq!(convert_key(VK_LEFT), KEY_LEFT);
        assert_eq!(convert_key(VK_SPACE), ' ' as i32);
        assert_eq!(convert_key(VK_NEWLINE), KEY_ENTER);
        assert_eq!(convert_key(VK_ENTER), KEY_ENTER);
        assert_eq!(convert_key(VK_F12), KEY_F12);
        assert_eq!(convert_key(VK_BACKSPACE), KEY_BACKSPACE);

        let mut pib = Pib::default();
        assert_eq!(pib.pib_ultype, 2);
        morph_to_pm(&mut pib);
        assert_eq!(pib.pib_ultype, 3);
    }

    #[test]
    fn open_enable_resize_fullscreen_title_and_close() {
        let mut wnd = VlcWindow::new();
        wnd.set_var("mouse-hide-timeout", VlcValue::Int(2500));
        open(&mut wnd).expect("open must succeed");

        assert_eq!(wnd.window_type, VlcWindowType::Hwnd);
        assert!(matches!(wnd.handle, VlcWindowHandle::Hwnd(h) if h != 0));
        assert!(wnd.info.has_double_click);
        assert!(wnd.ops.is_some());

        let cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            width: 800,
            height: 600,
        };
        enable(&mut wnd, &cfg).unwrap();
        assert_eq!(pump_messages(&mut wnd), 1);

        {
            let sys = wnd.sys.as_ref().unwrap();
            assert_eq!(sys.cursor_timeout, 2500);
            assert_eq!(sys.client_rect.width(), 800);
            assert_eq!(sys.client_rect.height(), 600);
            assert_eq!(sys.client_rect.x_left, (DEFAULT_SCREEN_WIDTH - 800) / 2);
            assert_eq!(sys.client_rect.y_bottom, (DEFAULT_SCREEN_HEIGHT - 600) / 2);
            assert_eq!(sys.pm.frame_style & FS_SIZEBORDER, FS_SIZEBORDER);
        }

        resize(&mut wnd, 1280, 720);
        set_fullscreen(&mut wnd, None);
        set_title(&mut wnd, "MediaStrike OS/2");
        assert_eq!(pump_messages(&mut wnd), 3);

        {
            let sys = wnd.sys.as_ref().unwrap();
            assert_eq!(sys.client_rect.width(), 1280);
            assert_eq!(sys.client_rect.height(), 720);
            assert_eq!(sys.pm.window_title, "MediaStrike OS/2");
            assert_eq!(sys.pm.client_bounds.width(), DEFAULT_SCREEN_WIDTH);
            assert_eq!(sys.pm.client_bounds.height(), DEFAULT_SCREEN_HEIGHT);
        }

        unset_fullscreen(&mut wnd);
        disable(&mut wnd);
        assert_eq!(pump_messages(&mut wnd), 2);
        assert!(!wnd.sys.as_ref().unwrap().pm.frame_visible);

        close(&mut wnd);
        assert!(wnd.sys.is_none());
        assert_eq!(wnd.handle, VlcWindowHandle::None);
    }

    #[test]
    fn mouse_inversion_capture_and_cursor_autohide() {
        let mut wnd = VlcWindow::new();
        open(&mut wnd).unwrap();
        enable(
            &mut wnd,
            &VlcWindowCfg {
                is_fullscreen: false,
                is_decorated: false,
                width: 400,
                height: 300,
            },
        )
        .unwrap();
        pump_messages(&mut wnd);

        let client = wnd.sys.as_ref().unwrap().client;
        {
            let sys = wnd.sys.as_mut().unwrap();
            // Place pointer inside client bounds so timer hides cursor.
            sys.pm.pointer_pos = PointL {
                x: sys.pm.client_bounds.x_left + 10,
                y: sys.pm.client_bounds.y_bottom + 10,
            };
        }

        wnd_proc(&mut wnd, &PmMessage::new(client, WM_TIMER, TID_HIDE_MOUSE as usize, 0));
        assert!(wnd.sys.as_ref().unwrap().is_mouse_hidden);
        assert!(!wnd.sys.as_ref().unwrap().pm.pointer_visible);

        // Moving mouse unhides pointer and inverts Y coordinate: (300 - 40) - 1 = 259.
        wnd_proc(
            &mut wnd,
            &PmMessage::new(client, WM_MOUSEMOVE, mp_from_2short(25, 40), 0),
        );
        assert!(!wnd.sys.as_ref().unwrap().is_mouse_hidden);
        assert!(wnd.sys.as_ref().unwrap().pm.pointer_visible);

        wnd_proc(&mut wnd, &PmMessage::new(client, WM_BUTTON1DOWN, 0, 0));
        wnd_proc(&mut wnd, &PmMessage::new(client, WM_BUTTON3DOWN, 0, 0));
        assert_eq!(
            wnd.sys.as_ref().unwrap().button_pressed,
            (1 << MOUSE_BUTTON_LEFT) | (1 << MOUSE_BUTTON_CENTER)
        );
        assert_eq!(wnd.sys.as_ref().unwrap().pm.capture_hwnd, client);

        wnd_proc(&mut wnd, &PmMessage::new(client, WM_BUTTON1UP, 0, 0));
        assert_eq!(wnd.sys.as_ref().unwrap().pm.capture_hwnd, client);
        wnd_proc(&mut wnd, &PmMessage::new(client, WM_BUTTON3UP, 0, 0));
        assert_eq!(wnd.sys.as_ref().unwrap().pm.capture_hwnd, NULLHANDLE);

        assert_eq!(
            wnd.events(),
            &[
                VlcWindowEvent::MouseMoved { x: 25, y: 259 },
                VlcWindowEvent::MousePressed(MOUSE_BUTTON_LEFT),
                VlcWindowEvent::MousePressed(MOUSE_BUTTON_CENTER),
                VlcWindowEvent::MouseReleased(MOUSE_BUTTON_LEFT),
                VlcWindowEvent::MouseReleased(MOUSE_BUTTON_CENTER),
            ]
        );
    }

    #[test]
    fn keyboard_translation_and_modifiers() {
        let mut wnd = VlcWindow::new();
        open(&mut wnd).unwrap();
        let client = wnd.sys.as_ref().unwrap().client;

        // Virtual key with Ctrl+Shift
        wnd_proc(
            &mut wnd,
            &PmMessage::new(
                client,
                WM_CHAR,
                mp_from_2short(KC_VIRTUALKEY | KC_CTRL | KC_SHIFT, 0),
                mp_from_2short(0, VK_RIGHT),
            ),
        );

        // ASCII 'A' lowercased with Alt
        wnd_proc(
            &mut wnd,
            &PmMessage::new(
                client,
                WM_CHAR,
                mp_from_2short(KC_CHAR | KC_ALT, 0),
                mp_from_2short(b'A' as u16, 0),
            ),
        );

        // Key-up must be ignored
        wnd_proc(
            &mut wnd,
            &PmMessage::new(
                client,
                WM_CHAR,
                mp_from_2short(KC_CHAR | KC_KEYUP, 0),
                mp_from_2short(b'b' as u16, 0),
            ),
        );

        assert_eq!(
            wnd.events(),
            &[
                VlcWindowEvent::KeyPress(KEY_RIGHT | KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT),
                VlcWindowEvent::KeyPress(('a' as i32) | KEY_MODIFIER_ALT),
            ]
        );
    }
}
