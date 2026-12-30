//! Pure-Rust port of `videolan/vlc` `modules/video_output/kva.c`
//! (K Video Acceleration video output plugin for OS/2).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/kva.c` (~1049 LOC)
//! - Copyright (C) 2010, 2011, 2012 VLC authors and VideoLAN
//! - Author: KO Myung-Hun <komh@chollian.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

// ============================================================================
// Module Descriptor Constants
// ============================================================================

pub const KVA_MODULE_SHORTNAME: &str = "KVA";
pub const KVA_MODULE_DESCRIPTION: &str = "K Video Acceleration video output";
pub const KVA_MODULE_SHORTCUT: &str = "kva";
pub const KVA_MODULE_CAPABILITY_SCORE: u32 = 100;

pub const KVA_FIXT23_TEXT: &str = "Enable a workaround for T23";
pub const KVA_FIXT23_LONGTEXT: &str = "Enable this option if the diagonal stripes are displayed when the window size is equal to or smaller than the movie size.";
pub const KVA_VIDEO_MODE_TEXT: &str = "Video mode";
pub const KVA_VIDEO_MODE_LONGTEXT: &str = "Select a proper video mode to be used by KVA.";

pub const KVA_VIDEO_MODES: [(&str, &str); 5] = [
    ("auto", "Auto"),
    ("snap", "SNAP"),
    ("wo", "WarpOverlay!"),
    ("vman", "VMAN"),
    ("dive", "DIVE"),
];

pub const KVA_MODE_NAMES: [&str; 4] = ["DIVE", "WarpOverlay!", "SNAP", "VMAN"];

// ============================================================================
// OS/2 Presentation Manager & KVA Constants
// ============================================================================

pub const WC_VLC_KVA: &str = "WC_VLC_KVA";
pub const COLOR_KEY: u32 = 0x0000_0001;
pub const VOUT_TITLE: &str = "VLC media player";

pub const WM_USER: u32 = 0x1000;
pub const WM_VLC_MANAGE: u32 = WM_USER + 1;
pub const WM_VLC_SIZE_CHANGE: u32 = WM_USER + 2;
pub const WM_VLC_SET_POS: u32 = WM_USER + 3;

pub const TID_HIDE_MOUSE: u32 = 0x1010;

pub const WM_QUIT: u32 = 0x002A;
pub const WM_CLOSE: u32 = 0x0029;
pub const WM_TIMER: u32 = 0x0024;
pub const WM_CHAR: u32 = 0x007A;
pub const WM_TRANSLATEACCEL: u32 = 0x005B;
pub const WM_QUERYTRACKINFO: u32 = 0x0065;
pub const WM_ADJUSTWINDOWPOS: u32 = 0x0064;

pub const WM_MOUSEMOVE: u32 = 0x0070;
pub const WM_BUTTON1DOWN: u32 = 0x0071;
pub const WM_BUTTON1UP: u32 = 0x0072;
pub const WM_BUTTON1DBLCLK: u32 = 0x0073;
pub const WM_BUTTON2DOWN: u32 = 0x0074;
pub const WM_BUTTON2UP: u32 = 0x0075;
pub const WM_BUTTON3DOWN: u32 = 0x0077;
pub const WM_BUTTON3UP: u32 = 0x0078;
pub const WM_MOUSEFIRST: u32 = 0x0070;
pub const WM_MOUSELAST: u32 = 0x0079;
pub const WM_EXTMOUSEFIRST: u32 = 0x0410;
pub const WM_EXTMOUSELAST: u32 = 0x041E;
pub const WM_MOUSELEAVE: u32 = 0x041F;

// Frame and window flags
pub const WS_VISIBLE: u32 = 0x8000_0000;
pub const WS_CLIPCHILDREN: u32 = 0x2000_0000;

pub const FCF_TITLEBAR: u32 = 0x0000_0001;
pub const FCF_SYSMENU: u32 = 0x0000_0002;
pub const FCF_MENU: u32 = 0x0000_0004;
pub const FCF_SIZEBORDER: u32 = 0x0000_0008;
pub const FCF_MINMAX: u32 = 0x0000_0030;
pub const FCF_TASKLIST: u32 = 0x0000_0800;

// SWP flags
pub const SWP_SIZE: u32 = 0x0001;
pub const SWP_MOVE: u32 = 0x0002;
pub const SWP_ZORDER: u32 = 0x0004;
pub const SWP_SHOW: u32 = 0x0008;
pub const SWP_ACTIVATE: u32 = 0x0080;

// Key flags (KC_*)
pub const KC_CHAR: u16 = 0x0001;
pub const KC_VIRTUALKEY: u16 = 0x0002;
pub const KC_KEYUP: u16 = 0x0040;
pub const KC_SHIFT: u16 = 0x0400;
pub const KC_CTRL: u16 = 0x0800;
pub const KC_ALT: u16 = 0x1000;

// OS/2 PM virtual keys (VK_*)
pub const VK_BACKSPACE: u16 = 0x05;
pub const VK_TAB: u16 = 0x06;
pub const VK_NEWLINE: u16 = 0x08;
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

// VLC key codes and modifiers (matching vlc_actions.h)
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;

pub const KEY_LEFT: u32 = 0x0021_0000;
pub const KEY_RIGHT: u32 = 0x0022_0000;
pub const KEY_UP: u32 = 0x0023_0000;
pub const KEY_DOWN: u32 = 0x0024_0000;
pub const KEY_ENTER: u32 = 0x000D;
pub const KEY_TAB: u32 = 0x0009;
pub const KEY_ESC: u32 = 0x001B;
pub const KEY_BACKSPACE: u32 = 0x0008;
pub const KEY_F1: u32 = 0x0027_0000;
pub const KEY_F2: u32 = 0x0028_0000;
pub const KEY_F3: u32 = 0x0029_0000;
pub const KEY_F4: u32 = 0x002A_0000;
pub const KEY_F5: u32 = 0x002B_0000;
pub const KEY_F6: u32 = 0x002C_0000;
pub const KEY_F7: u32 = 0x002D_0000;
pub const KEY_F8: u32 = 0x002E_0000;
pub const KEY_F9: u32 = 0x002F_0000;
pub const KEY_F10: u32 = 0x0030_0000;
pub const KEY_F11: u32 = 0x0031_0000;
pub const KEY_F12: u32 = 0x0032_0000;
pub const KEY_HOME: u32 = 0x0033_0000;
pub const KEY_END: u32 = 0x0034_0000;
pub const KEY_INSERT: u32 = 0x0035_0000;
pub const KEY_DELETE: u32 = 0x0036_0000;
pub const KEY_PAGEUP: u32 = 0x0039_0000;
pub const KEY_PAGEDOWN: u32 = 0x003A_0000;

// Mouse buttons (matching vlc_window.h)
pub const MOUSE_BUTTON_LEFT: u32 = 0;
pub const MOUSE_BUTTON_CENTER: u32 = 1;
pub const MOUSE_BUTTON_RIGHT: u32 = 2;

// KVA input format capability flags (KVAF_*)
pub const KVAF_YV12: u32 = 0x0000_0001;
pub const KVAF_YUY2: u32 = 0x0000_0002;
pub const KVAF_BGR32: u32 = 0x0000_0004;
pub const KVAF_BGR24: u32 = 0x0000_0008;
pub const KVAF_BGR16: u32 = 0x0000_0010;
pub const KVAF_BGR15: u32 = 0x0000_0020;

// KVA aspect ratio constants
pub const KVAR_NONE: u32 = 0;
pub const KVAR_ORIGINAL: u32 = 1;
pub const KVAR_FORCE43: u32 = 2;
pub const KVAR_FORCE169: u32 = 3;
pub const KVAR_FORCEANY: u32 = 4;

// VLC codec FourCCs used by KVA
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_RGB565: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB555: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

// KVA FourCCs
pub const FOURCC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const FOURCC_Y422: VlcFourcc = VlcFourcc::from_bytes(*b"Y422");
pub const FOURCC_R565: VlcFourcc = VlcFourcc::from_bytes(*b"R565");
pub const FOURCC_R555: VlcFourcc = VlcFourcc::from_bytes(*b"R555");
pub const FOURCC_BGR4: VlcFourcc = VlcFourcc::from_bytes(*b"BGR4");
pub const FOURCC_BGR3: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

// ============================================================================
// Key Translation Table
// ============================================================================

const PMKEYS_TO_VLCKEYS: &[(u16, u32)] = &[
    (VK_LEFT, KEY_LEFT),
    (VK_RIGHT, KEY_RIGHT),
    (VK_UP, KEY_UP),
    (VK_DOWN, KEY_DOWN),
    (VK_SPACE, b' ' as u32),
    (VK_NEWLINE, KEY_ENTER),
    (VK_ENTER, KEY_ENTER),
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
    (VK_HOME, KEY_HOME),
    (VK_END, KEY_END),
    (VK_INSERT, KEY_INSERT),
    (VK_DELETE, KEY_DELETE),
    (VK_ESC, KEY_ESC),
    (VK_PAGEUP, KEY_PAGEUP),
    (VK_PAGEDOWN, KEY_PAGEDOWN),
    (VK_TAB, KEY_TAB),
    (VK_BACKSPACE, KEY_BACKSPACE),
];

/// Translates an OS/2 PM virtual key code (`VK_*`) into a VLC key code.
pub fn convert_key(pm_key: u16) -> u32 {
    for &(vk, vlc_key) in PMKEYS_TO_VLCKEYS {
        if vk == pm_key {
            return vlc_key;
        }
    }
    0
}

// ============================================================================
// Core Types & Structures
// ============================================================================

/// KVA backend video mode (`KVAM_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum KvaMode {
    #[default]
    Auto = 0,
    Dive = 1,
    WarpOverlay = 2,
    Snap = 3,
    Vman = 4,
}

impl KvaMode {
    /// Parses a `kva-video-mode` configuration string.
    pub fn from_config_str(mode: &str) -> Self {
        match mode {
            "snap" => Self::Snap,
            "wo" => Self::WarpOverlay,
            "vman" => Self::Vman,
            "dive" => Self::Dive,
            _ => Self::Auto,
        }
    }

    /// Returns the human-readable mode name indexed by `ul_mode - 1`.
    pub fn mode_name(ul_mode: u32) -> Option<&'static str> {
        let idx = ul_mode.checked_sub(1)? as usize;
        KVA_MODE_NAMES.get(idx).copied()
    }
}

/// OS/2 PM rectangle (`RECTL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KvaRectL {
    pub x_left: i32,
    pub y_bottom: i32,
    pub x_right: i32,
    pub y_top: i32,
}

impl KvaRectL {
    pub const fn new(x_left: i32, y_bottom: i32, x_right: i32, y_top: i32) -> Self {
        Self {
            x_left,
            y_bottom,
            x_right,
            y_top,
        }
    }

    pub const fn width(&self) -> i32 {
        self.x_right - self.x_left
    }

    pub const fn height(&self) -> i32 {
        self.y_top - self.y_bottom
    }
}

/// OS/2 PM size (`SIZEL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KvaSizeL {
    pub cx: i32,
    pub cy: i32,
}

/// OS/2 PM point (`POINTL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KvaPointL {
    pub x: i32,
    pub y: i32,
}

/// OS/2 PM `SWP` window positioning structure.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Swp {
    pub fl: u32,
    pub cx: i32,
    pub cy: i32,
    pub x: i32,
    pub y: i32,
}

/// OS/2 PM `TRACKINFO` structure used by `WM_QUERYTRACKINFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TrackInfo {
    pub rcl_boundary: KvaRectL,
    pub ptl_min_track_size: KvaPointL,
    pub ptl_max_track_size: KvaPointL,
}

/// `KVASETUP` structure passed to `kvaSetup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KvaSetup {
    pub ul_length: usize,
    pub szl_src_size: KvaSizeL,
    pub rcl_src_rect: KvaRectL,
    pub ul_ratio: u32,
    pub ul_aspect_width: u32,
    pub ul_aspect_height: u32,
    pub fcc_src_color: VlcFourcc,
    pub f_dither: bool,
}

/// `KVACAPS` structure returned by `kvaCaps`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct KvaCaps {
    pub ul_mode: u32,
    pub ul_input_format_flags: u32,
}

impl Default for KvaCaps {
    fn default() -> Self {
        Self {
            ul_mode: KvaMode::Dive as u32,
            ul_input_format_flags: KVAF_YV12
                | KVAF_YUY2
                | KVAF_BGR32
                | KVAF_BGR24
                | KVAF_BGR16
                | KVAF_BGR15,
        }
    }
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

impl VideoOrientation {
    pub const fn swaps_dimensions(self) -> bool {
        matches!(
            self,
            Self::Rotated90 | Self::Rotated270 | Self::Transposed | Self::AntiTransposed
        )
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Applies orientation swap matching `video_format_ApplyRotation`.
    pub fn apply_rotation(&self) -> Self {
        if self.orientation.swaps_dimensions() {
            Self {
                chroma: self.chroma,
                width: self.height,
                height: self.width,
                x_offset: self.y_offset,
                y_offset: self.x_offset,
                visible_width: self.visible_height,
                visible_height: self.visible_width,
                orientation: VideoOrientation::Normal,
            }
        } else {
            let mut copy = *self;
            copy.orientation = VideoOrientation::Normal;
            copy
        }
    }
}

/// Display placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Window handle classification (`VLC_WINDOW_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcWindowType {
    Hwnd(u64),
    Other,
}

/// Window events emitted to VLC core (`vlc_window_Report*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcWindowEvent {
    Close,
    MouseMoved { x: i32, y: i32 },
    MousePressed(u32),
    MouseReleased(u32),
    MouseDoubleClick(u32),
    KeyPress(u32),
}

/// Picture plane layout (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

/// Picture frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// KVA module runtime configuration.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KvaConfig {
    pub video_mode: String,
    pub fixt23: bool,
    pub video_title: Option<String>,
    pub mouse_hide_timeout_ms: u32,
    pub window_type: VlcWindowType,
    pub display_width: i32,
    pub display_height: i32,
}

impl Default for KvaConfig {
    fn default() -> Self {
        Self {
            video_mode: "auto".to_owned(),
            fixt23: false,
            video_title: None,
            mouse_hide_timeout_ms: 1000,
            window_type: VlcWindowType::Hwnd(1),
            display_width: 640,
            display_height: 480,
        }
    }
}

/// Internal driver state matching `vout_display_sys_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutDisplaySys {
    pub frame: u64,
    pub client: u64,
    pub parent: u64,
    pub kvas: KvaSetup,
    pub kvac: KvaCaps,
    pub i_screen_width: i32,
    pub i_screen_height: i32,
    pub b_fixt23: bool,
    pub client_rect: KvaRectL,
    pub button_pressed: u32,
    pub is_mouse_hidden: bool,
    pub cursor_timeout: u32,
    pub i_chroma_shift: u32,
    pub screen_saver_disabled: bool,
}

impl Default for VoutDisplaySys {
    fn default() -> Self {
        Self {
            frame: 0,
            client: 0,
            parent: 0,
            kvas: KvaSetup::default(),
            kvac: KvaCaps::default(),
            i_screen_width: 1920,
            i_screen_height: 1080,
            b_fixt23: false,
            client_rect: KvaRectL::default(),
            button_pressed: 0,
            is_mouse_hidden: false,
            cursor_timeout: 1000,
            i_chroma_shift: 0,
            screen_saver_disabled: false,
        }
    }
}

/// Abstraction over OS/2 PM and KVA driver operations so the plugin logic runs
/// identically on a real platform adapter or deterministic test harness.
pub trait KvaPlatform {
    fn init_kva(&mut self, mode: KvaMode, client: u64, color_key: u32) -> VlcResult<KvaCaps>;
    fn setup_kva(&mut self, setup: &KvaSetup) -> VlcResult<()>;
    fn done_kva(&mut self);
    fn disable_screen_saver(&mut self);
    fn enable_screen_saver(&mut self);

    fn lock_buffer(&mut self, total_bytes: usize, bpl: usize) -> VlcResult<()>;
    fn write_locked_buffer(&mut self, offset: usize, data: &[u8]) -> VlcResult<()>;
    fn unlock_buffer(&mut self);

    fn create_windows(&mut self, parent: u64, frame_flags: u32) -> VlcResult<(u64, u64)>;
    fn destroy_window(&mut self, hwnd: u64);
    fn set_window_text(&mut self, hwnd: u64, title: &str);
    fn query_screen_size(&self) -> (i32, i32);
    fn query_window_rect(&self, hwnd: u64) -> KvaRectL;
    fn calc_frame_rect(&self, hwnd: u64, rect: &mut KvaRectL, to_client: bool);
    fn set_window_pos(&mut self, hwnd: u64, x: i32, y: i32, cx: i32, cy: i32, fl: u32);
    fn query_window_pos(&self, hwnd: u64) -> Swp;

    fn show_pointer(&mut self, show: bool);
    fn start_timer(&mut self, hwnd: u64, timer_id: u32, timeout_ms: u32);
    fn stop_timer(&mut self, hwnd: u64, timer_id: u32);
    fn query_focus(&self) -> u64;
    fn set_focus(&mut self, hwnd: u64);
    fn set_capture(&mut self, hwnd: u64);
    fn window_from_pointer(&self) -> u64;
    fn post_message(&mut self, hwnd: u64, msg: u32, mp1: u32, mp2: u32);
    fn report_window_event(&mut self, event: VlcWindowEvent);
}

/// Pure-Rust in-memory simulation of the OS/2 PM + KVA platform for tests.
#[derive(Debug, Clone)]
pub struct MemoryKvaPlatform {
    pub caps: KvaCaps,
    pub screen_width: i32,
    pub screen_height: i32,
    pub frame_border_x: i32,
    pub frame_border_y: i32,
    pub titlebar_height: i32,
    pub parent_rect: KvaRectL,
    pub frame_pos: Swp,
    pub client_rect: KvaRectL,
    pub focus_hwnd: u64,
    pub capture_hwnd: u64,
    pub pointer_hwnd: u64,
    pub pointer_visible: bool,
    pub timer_active: bool,
    pub kva_initialized: bool,
    pub screen_saver_disabled: bool,
    pub window_title: String,
    pub locked: bool,
    pub locked_bpl: usize,
    pub vram: Vec<u8>,
    pub posted_messages: Vec<(u64, u32, u32, u32)>,
    pub events: Vec<VlcWindowEvent>,
    pub setups: Vec<KvaSetup>,
}

impl Default for MemoryKvaPlatform {
    fn default() -> Self {
        Self {
            caps: KvaCaps::default(),
            screen_width: 1920,
            screen_height: 1080,
            frame_border_x: 4,
            frame_border_y: 4,
            titlebar_height: 22,
            parent_rect: KvaRectL::new(0, 0, 640, 480),
            frame_pos: Swp {
                fl: 0,
                x: 0,
                y: 0,
                cx: 640,
                cy: 480,
            },
            client_rect: KvaRectL::new(0, 0, 640, 480),
            focus_hwnd: 0,
            capture_hwnd: 0,
            pointer_hwnd: 200,
            pointer_visible: true,
            timer_active: false,
            kva_initialized: false,
            screen_saver_disabled: false,
            window_title: String::new(),
            locked: false,
            locked_bpl: 0,
            vram: Vec::new(),
            posted_messages: Vec::new(),
            events: Vec::new(),
            setups: Vec::new(),
        }
    }
}

impl KvaPlatform for MemoryKvaPlatform {
    fn init_kva(&mut self, mode: KvaMode, _client: u64, _color_key: u32) -> VlcResult<KvaCaps> {
        self.kva_initialized = true;
        if mode != KvaMode::Auto {
            self.caps.ul_mode = mode as u32;
        }
        Ok(self.caps)
    }

    fn setup_kva(&mut self, setup: &KvaSetup) -> VlcResult<()> {
        self.setups.push(*setup);
        Ok(())
    }

    fn done_kva(&mut self) {
        self.kva_initialized = false;
    }

    fn disable_screen_saver(&mut self) {
        self.screen_saver_disabled = true;
    }

    fn enable_screen_saver(&mut self) {
        self.screen_saver_disabled = false;
    }

    fn lock_buffer(&mut self, total_bytes: usize, bpl: usize) -> VlcResult<()> {
        self.vram.resize(total_bytes, 0);
        self.locked = true;
        self.locked_bpl = bpl;
        Ok(())
    }

    fn write_locked_buffer(&mut self, offset: usize, data: &[u8]) -> VlcResult<()> {
        if !self.locked {
            return Err(VlcError::Generic("KVA buffer not locked".to_owned()));
        }
        let end = offset
            .checked_add(data.len())
            .ok_or_else(|| VlcError::InvalidArg("buffer offset overflow".to_owned()))?;
        if end > self.vram.len() {
            self.vram.resize(end, 0);
        }
        self.vram[offset..end].copy_from_slice(data);
        Ok(())
    }

    fn unlock_buffer(&mut self) {
        self.locked = false;
    }

    fn create_windows(&mut self, _parent: u64, _frame_flags: u32) -> VlcResult<(u64, u64)> {
        Ok((100, 200))
    }

    fn destroy_window(&mut self, _hwnd: u64) {}

    fn set_window_text(&mut self, _hwnd: u64, title: &str) {
        self.window_title = title.to_owned();
    }

    fn query_screen_size(&self) -> (i32, i32) {
        (self.screen_width, self.screen_height)
    }

    fn query_window_rect(&self, hwnd: u64) -> KvaRectL {
        if hwnd == 200 {
            self.client_rect
        } else {
            self.parent_rect
        }
    }

    fn calc_frame_rect(&self, _hwnd: u64, rect: &mut KvaRectL, to_client: bool) {
        let sign = if to_client { 1 } else { -1 };
        rect.x_left += sign * self.frame_border_x;
        rect.x_right -= sign * self.frame_border_x;
        rect.y_bottom += sign * self.frame_border_y;
        rect.y_top -= sign * (self.frame_border_y + self.titlebar_height);
    }

    fn set_window_pos(&mut self, _hwnd: u64, x: i32, y: i32, cx: i32, cy: i32, fl: u32) {
        if fl & SWP_MOVE != 0 {
            self.frame_pos.x = x;
            self.frame_pos.y = y;
        }
        if fl & SWP_SIZE != 0 {
            self.frame_pos.cx = cx;
            self.frame_pos.cy = cy;
            let mut client = KvaRectL::new(
                self.frame_pos.x,
                self.frame_pos.y,
                self.frame_pos.x + cx,
                self.frame_pos.y + cy,
            );
            self.calc_frame_rect(100, &mut client, true);
            self.client_rect = KvaRectL::new(0, 0, client.width(), client.height());
        }
        self.frame_pos.fl = fl;
    }

    fn query_window_pos(&self, _hwnd: u64) -> Swp {
        self.frame_pos
    }

    fn show_pointer(&mut self, show: bool) {
        self.pointer_visible = show;
    }

    fn start_timer(&mut self, _hwnd: u64, _timer_id: u32, _timeout_ms: u32) {
        self.timer_active = true;
    }

    fn stop_timer(&mut self, _hwnd: u64, _timer_id: u32) {
        self.timer_active = false;
    }

    fn query_focus(&self) -> u64 {
        self.focus_hwnd
    }

    fn set_focus(&mut self, hwnd: u64) {
        self.focus_hwnd = hwnd;
    }

    fn set_capture(&mut self, hwnd: u64) {
        self.capture_hwnd = hwnd;
    }

    fn window_from_pointer(&self) -> u64 {
        self.pointer_hwnd
    }

    fn post_message(&mut self, hwnd: u64, msg: u32, mp1: u32, mp2: u32) {
        self.posted_messages.push((hwnd, msg, mp1, mp2));
    }

    fn report_window_event(&mut self, event: VlcWindowEvent) {
        self.events.push(event);
    }
}

// ============================================================================
// Chroma Negotiation Helpers (vlc_fourcc_GetYUVFallback / GetRGBFallback)
// ============================================================================

const YUV_FALLBACKS: [VlcFourcc; 3] = [VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_YUYV];
const RGB_FALLBACKS: [VlcFourcc; 4] = [
    VLC_CODEC_RGB565,
    VLC_CODEC_RGB555,
    VLC_CODEC_BGRX,
    VLC_CODEC_BGR24,
];

/// Returns the YUV fallback chain starting with `chroma` if YUV, then standard planar/packed YUV formats.
pub fn yuv_fallback_chain(chroma: VlcFourcc) -> Vec<VlcFourcc> {
    let mut list = Vec::with_capacity(4);
    if YUV_FALLBACKS.contains(&chroma) {
        list.push(chroma);
    }
    for &c in &YUV_FALLBACKS {
        if !list.contains(&c) {
            list.push(c);
        }
    }
    list
}

/// Returns the RGB fallback chain starting with `chroma` if RGB, then standard RGB/BGR formats.
pub fn rgb_fallback_chain(chroma: VlcFourcc) -> Vec<VlcFourcc> {
    let mut list = Vec::with_capacity(5);
    if RGB_FALLBACKS.contains(&chroma) {
        list.push(chroma);
    }
    for &c in &RGB_FALLBACKS {
        if !list.contains(&c) {
            list.push(c);
        }
    }
    list
}

fn match_kva_chroma(chroma: VlcFourcc, input_flags: u32) -> Option<(VlcFourcc, u32)> {
    if chroma == VLC_CODEC_YV12 && (input_flags & KVAF_YV12 != 0) {
        Some((FOURCC_YV12, 1))
    } else if chroma == VLC_CODEC_YUYV && (input_flags & KVAF_YUY2 != 0) {
        Some((FOURCC_Y422, 0))
    } else if chroma == VLC_CODEC_RGB565 && (input_flags & KVAF_BGR16 != 0) {
        Some((FOURCC_R565, 0))
    } else if chroma == VLC_CODEC_RGB555 && (input_flags & KVAF_BGR15 != 0) {
        Some((FOURCC_R555, 0))
    } else if chroma == VLC_CODEC_BGRX && (input_flags & KVAF_BGR32 != 0) {
        Some((FOURCC_BGR4, 0))
    } else if chroma == VLC_CODEC_BGR24 && (input_flags & KVAF_BGR24 != 0) {
        Some((FOURCC_BGR3, 0))
    } else {
        None
    }
}

fn bytes_per_pixel_top_plane(chroma: VlcFourcc) -> usize {
    if chroma == VLC_CODEC_YV12 || chroma == VLC_CODEC_I420 {
        1
    } else if chroma == VLC_CODEC_YUYV || chroma == VLC_CODEC_RGB565 || chroma == VLC_CODEC_RGB555 {
        2
    } else if chroma == VLC_CODEC_BGR24 {
        3
    } else {
        4
    }
}

// ============================================================================
// KvaDisplay Controller
// ============================================================================

/// Complete KVA video output display instance mirroring `vout_display_t` + `vout_display_sys_t`.
pub struct KvaDisplay<P: KvaPlatform> {
    pub sys: VoutDisplaySys,
    pub source: VideoFormat,
    pub fmt: VideoFormat,
    pub place: VoutDisplayPlace,
    pub config: KvaConfig,
    pub platform: P,
}

impl<P: KvaPlatform + fmt::Debug> fmt::Debug for KvaDisplay<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KvaDisplay")
            .field("sys", &self.sys)
            .field("source", &self.source)
            .field("fmt", &self.fmt)
            .field("place", &self.place)
            .field("config", &self.config)
            .finish()
    }
}

impl<P: KvaPlatform> KvaDisplay<P> {
    /// Port of `Open()`: initializes OS/2 PM windows, KVA mode, and display format.
    pub fn open(
        mut platform: P,
        source: VideoFormat,
        config: KvaConfig,
    ) -> VlcResult<Self> {
        let mut sys = VoutDisplaySys {
            b_fixt23: config.fixt23,
            cursor_timeout: config.mouse_hide_timeout_ms,
            ..Default::default()
        };

        let parent_hwnd = match config.window_type {
            VlcWindowType::Hwnd(hwnd) => hwnd,
            VlcWindowType::Other => {
                if !sys.b_fixt23 {
                    return Err(VlcError::Unsupported(
                        "KVA requires HWND window handle unless kva-fixt23 is enabled".to_owned(),
                    ));
                }
                0
            }
        };

        let mut fmt = source.apply_rotation();

        let frame_flags = if !sys.b_fixt23 {
            sys.parent = parent_hwnd;
            FCF_TITLEBAR
        } else {
            sys.parent = 0; // HWND_DESKTOP
            FCF_SYSMENU | FCF_TITLEBAR | FCF_MINMAX | FCF_SIZEBORDER | FCF_TASKLIST
        };

        let (frame, client) = platform.create_windows(sys.parent, frame_flags)?;
        sys.frame = frame;
        sys.client = client;

        let kva_mode = KvaMode::from_config_str(&config.video_mode);
        let caps = match platform.init_kva(kva_mode, sys.client, COLOR_KEY) {
            Ok(c) => c,
            Err(e) => {
                platform.destroy_window(sys.frame);
                return Err(e);
            }
        };
        sys.kvac = caps;

        let mut display = Self {
            sys,
            source,
            fmt,
            place: VoutDisplayPlace {
                x: 0,
                y: 0,
                width: fmt.width,
                height: fmt.height,
            },
            config,
            platform,
        };

        if let Err(e) = display.open_display(&mut fmt) {
            display.platform.done_kva();
            display.platform.destroy_window(display.sys.frame);
            return Err(e);
        }

        display.fmt = fmt;
        display.platform.disable_screen_saver();
        display.sys.screen_saver_disabled = true;

        // Post initial WM_VLC_SET_POS to avoid WinSetWindowPos locking during open.
        display.platform.post_message(display.sys.client, WM_VLC_SET_POS, 0, 0);

        Ok(display)
    }

    /// Port of `OpenDisplay()`: negotiates KVA hardware chroma and configures `KVASETUP`.
    fn open_display(&mut self, fmt: &mut VideoFormat) -> VlcResult<()> {
        let mut found: Option<(VlcFourcc, VlcFourcc, u32)> = None;

        for pass in 0..2 {
            let candidates = if pass == 0 {
                yuv_fallback_chain(fmt.chroma)
            } else {
                rgb_fallback_chain(fmt.chroma)
            };

            for candidate in candidates {
                if let Some((kva_fcc, chroma_shift)) =
                    match_kva_chroma(candidate, self.sys.kvac.ul_input_format_flags)
                {
                    found = Some((candidate, kva_fcc, chroma_shift));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }

        let (selected_chroma, kva_fourcc, chroma_shift) = found.ok_or_else(|| {
            VlcError::Generic("Ooops. There is no fourcc supported by KVA at all.".to_owned())
        })?;

        fmt.chroma = selected_chroma;
        let w = fmt.width as i32;
        let h = fmt.height as i32;

        self.sys.kvas = KvaSetup {
            ul_length: std::mem::size_of::<KvaSetup>(),
            szl_src_size: KvaSizeL { cx: w, cy: h },
            rcl_src_rect: KvaRectL {
                x_left: fmt.x_offset as i32,
                y_top: fmt.y_offset as i32,
                x_right: (fmt.x_offset + fmt.visible_width) as i32,
                y_bottom: (fmt.y_offset + fmt.visible_height) as i32,
            },
            ul_ratio: KVAR_FORCEANY,
            ul_aspect_width: fmt.width,
            ul_aspect_height: fmt.height,
            fcc_src_color: kva_fourcc,
            f_dither: true,
        };

        self.platform.setup_kva(&self.sys.kvas)?;
        self.sys.i_chroma_shift = chroma_shift;

        let mode_str = KvaMode::mode_name(self.sys.kvac.ul_mode).unwrap_or("Unknown");
        let title = self.config.video_title.clone().unwrap_or_else(|| {
            format!(
                "{} ({} to {} - {} mode KVA output)",
                VOUT_TITLE, fmt.chroma, self.sys.kvas.fcc_src_color, mode_str
            )
        });
        self.platform.set_window_text(self.sys.frame, &title);

        self.sys.cursor_timeout = self.config.mouse_hide_timeout_ms;
        self.platform
            .start_timer(self.sys.client, TID_HIDE_MOUSE, self.sys.cursor_timeout);

        let (sw, sh) = self.platform.query_screen_size();
        self.sys.i_screen_width = sw;
        self.sys.i_screen_height = sh;

        if !self.sys.b_fixt23 {
            self.sys.client_rect = self.platform.query_window_rect(self.sys.parent);
        } else {
            let x_left = (sw - w) / 2;
            let y_bottom = (sh - h) / 2;
            self.sys.client_rect = KvaRectL {
                x_left,
                y_bottom,
                x_right: x_left + w,
                y_top: y_bottom + h,
            };
        }

        Ok(())
    }

    /// Port of `Close()`: restores pointer/screensaver, shuts down KVA, and destroys windows.
    pub fn close(mut self) {
        self.platform
            .post_message(self.sys.client, WM_QUIT, 0, 0);
        if self.sys.screen_saver_disabled {
            self.platform.enable_screen_saver();
            self.sys.screen_saver_disabled = false;
        }
        self.platform.done_kva();
        self.platform.destroy_window(self.sys.frame);
        if self.sys.is_mouse_hidden {
            self.platform.show_pointer(true);
            self.sys.is_mouse_hidden = false;
        }
    }

    /// Port of `Prepare()`: locks the KVA buffer, copies picture planes, and unlocks.
    pub fn prepare(&mut self, pic: &Picture) -> VlcResult<()> {
        let bpl = pic.format.width as usize * bytes_per_pixel_top_plane(self.fmt.chroma);
        let plane_layouts = self.compute_locked_plane_layouts(pic, bpl);
        let total_bytes: usize = plane_layouts
            .iter()
            .map(|(offset, pitch, lines)| offset + pitch * lines)
            .max()
            .unwrap_or(0);

        self.platform.lock_buffer(total_bytes, bpl)?;
        let copy_res = (|| -> VlcResult<()> {
            for (plane_idx, &(offset, dst_pitch, dst_lines)) in plane_layouts.iter().enumerate() {
                let src_plane = &pic.planes[plane_idx];
                let rows = src_plane.lines.min(dst_lines);
                let row_bytes = src_plane.pitch.min(dst_pitch);
                for y in 0..rows {
                    let src_start = y * src_plane.pitch;
                    let src_end = src_start + row_bytes;
                    if src_end <= src_plane.pixels.len() {
                        let dst_offset = offset + y * dst_pitch;
                        self.platform
                            .write_locked_buffer(dst_offset, &src_plane.pixels[src_start..src_end])?;
                    }
                }
            }
            Ok(())
        })();
        self.platform.unlock_buffer();
        copy_res
    }

    /// Computes `(byte_offset, pitch, lines)` for each plane matching `KVALock()`.
    pub fn compute_locked_plane_layouts(
        &self,
        pic: &Picture,
        kva_bpl: usize,
    ) -> Vec<(usize, usize, usize)> {
        let mut layouts = Vec::with_capacity(pic.planes.len());
        if pic.planes.is_empty() {
            return layouts;
        }

        let base_lines = pic.format.height as usize;
        layouts.push((0usize, kva_bpl, base_lines));

        for _n in 1..pic.planes.len() {
            let &(prev_offset, prev_pitch, prev_lines) = layouts.last().expect("non-empty");
            let offset = prev_offset + prev_lines * prev_pitch;
            let pitch = kva_bpl >> self.sys.i_chroma_shift;
            let lines = base_lines >> self.sys.i_chroma_shift;
            layouts.push((offset, pitch, lines));
        }

        layouts
    }

    /// Port of `Display()`: posts `WM_VLC_MANAGE` to the client window.
    pub fn display(&mut self) {
        self.platform
            .post_message(self.sys.client, WM_VLC_MANAGE, 0, 0);
    }

    /// Port of `SetDisplaySize()`: posts `WM_VLC_SIZE_CHANGE` to the client window.
    pub fn set_display_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        self.platform
            .post_message(self.sys.client, WM_VLC_SIZE_CHANGE, width, height);
        Ok(())
    }

    /// Port of `PlacementChanged()`: updates aspect dimensions and calls `kvaSetup`.
    pub fn placement_changed(&mut self, place: VoutDisplayPlace) -> VlcResult<()> {
        self.place = place;
        self.sys.kvas.ul_aspect_width = place.width;
        self.sys.kvas.ul_aspect_height = place.height;
        self.platform.setup_kva(&self.sys.kvas)
    }

    /// Port of `AspectChanged()`: reapplies current placement aspect.
    pub fn aspect_changed(&mut self, _source: &VideoFormat) -> VlcResult<()> {
        let place = self.place;
        self.placement_changed(place)
    }

    /// Port of `CropChanged()`: updates `rclSrcRect` from rotated source format and calls `kvaSetup`.
    pub fn crop_changed(&mut self, source: &VideoFormat) -> VlcResult<()> {
        let src_rot = source.apply_rotation();
        self.sys.kvas.rcl_src_rect.x_left = src_rot.x_offset as i32;
        self.sys.kvas.rcl_src_rect.y_top = src_rot.y_offset as i32;
        self.sys.kvas.rcl_src_rect.x_right = (src_rot.x_offset + src_rot.visible_width) as i32;
        self.sys.kvas.rcl_src_rect.y_bottom = (src_rot.y_offset + src_rot.visible_height) as i32;
        self.platform.setup_kva(&self.sys.kvas)
    }

    /// Port of `MyFrameWndProc()` for T23 minimum/maximum window size enforcement.
    pub fn handle_frame_message(
        &mut self,
        msg: u32,
        track_info: Option<&mut TrackInfo>,
        swp: Option<&mut Swp>,
    ) -> bool {
        match msg {
            WM_QUERYTRACKINFO => {
                if !self.sys.b_fixt23 {
                    return false;
                }
                if let Some(pti) = track_info {
                    pti.rcl_boundary = KvaRectL::new(
                        0,
                        0,
                        self.sys.i_screen_width,
                        self.sys.i_screen_height,
                    );
                    self.platform
                        .calc_frame_rect(self.sys.frame, &mut pti.rcl_boundary, false);

                    pti.ptl_max_track_size = KvaPointL {
                        x: pti.rcl_boundary.width(),
                        y: pti.rcl_boundary.height(),
                    };

                    let mut rcl = KvaRectL::new(
                        0,
                        0,
                        self.sys.kvas.szl_src_size.cx + 1,
                        self.sys.kvas.szl_src_size.cy + 1,
                    );
                    self.platform
                        .calc_frame_rect(self.sys.frame, &mut rcl, false);

                    pti.ptl_min_track_size = KvaPointL {
                        x: rcl.width(),
                        y: rcl.height(),
                    };
                    return true;
                }
                false
            }
            WM_ADJUSTWINDOWPOS => {
                if !self.sys.b_fixt23 {
                    return false;
                }
                if let Some(pswp) = swp {
                    if pswp.fl & SWP_SIZE != 0 {
                        let mut rcl = KvaRectL::new(
                            pswp.x,
                            pswp.y,
                            pswp.x + pswp.cx,
                            pswp.y + pswp.cy,
                        );
                        self.platform
                            .calc_frame_rect(self.sys.frame, &mut rcl, true);

                        if rcl.width() <= self.sys.kvas.szl_src_size.cx {
                            rcl.x_right = rcl.x_left + (self.sys.kvas.szl_src_size.cx + 1);
                        }
                        if rcl.height() <= self.sys.kvas.szl_src_size.cy {
                            rcl.y_top = rcl.y_bottom + (self.sys.kvas.szl_src_size.cy + 1);
                        }
                        if rcl.width() > self.sys.i_screen_width {
                            rcl.x_left = 0;
                            rcl.x_right = self.sys.i_screen_width;
                        }
                        if rcl.height() > self.sys.i_screen_height {
                            rcl.y_bottom = 0;
                            rcl.y_top = self.sys.i_screen_height;
                        }

                        self.platform
                            .calc_frame_rect(self.sys.frame, &mut rcl, false);

                        if pswp.x != rcl.x_left || pswp.y != rcl.y_bottom {
                            pswp.fl |= SWP_MOVE;
                        }
                        pswp.x = rcl.x_left;
                        pswp.y = rcl.y_bottom;
                        pswp.cx = rcl.width();
                        pswp.cy = rcl.height();
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn mouse_pressed(&mut self, button: u32) {
        if self.platform.query_focus() != self.sys.client {
            self.platform.set_focus(self.sys.client);
        }
        if self.sys.button_pressed == 0 {
            self.platform.set_capture(self.sys.client);
        }
        self.sys.button_pressed |= 1 << button;
        self.platform
            .report_window_event(VlcWindowEvent::MousePressed(button));
    }

    fn mouse_released(&mut self, button: u32) {
        self.sys.button_pressed &= !(1 << button);
        if self.sys.button_pressed == 0 {
            self.platform.set_capture(0);
        }
        self.platform
            .report_window_event(VlcWindowEvent::MouseReleased(button));
    }

    /// Port of `WndProc()` for client window message dispatch.
    pub fn handle_client_message(&mut self, msg: u32, mp1: u32, mp2: u32) -> bool {
        if self.sys.is_mouse_hidden
            && ((WM_MOUSEFIRST..=WM_MOUSELAST).contains(&msg)
                || (WM_EXTMOUSEFIRST..=WM_EXTMOUSELAST).contains(&msg)
                || msg == WM_MOUSELEAVE)
        {
            self.platform.show_pointer(true);
            self.sys.is_mouse_hidden = false;
            self.platform
                .start_timer(self.sys.client, TID_HIDE_MOUSE, self.sys.cursor_timeout);
        }

        let mut result = true;
        match msg {
            WM_CLOSE => {
                self.platform.report_window_event(VlcWindowEvent::Close);
                result = false;
            }
            WM_MOUSEMOVE => {
                let x = (mp1 & 0xFFFF) as i16 as i32;
                let raw_y = ((mp1 >> 16) & 0xFFFF) as i16 as i32;
                let y = self.config.display_height - raw_y;
                self.platform
                    .report_window_event(VlcWindowEvent::MouseMoved { x, y });
            }
            WM_BUTTON1DOWN => self.mouse_pressed(MOUSE_BUTTON_LEFT),
            WM_BUTTON2DOWN => self.mouse_pressed(MOUSE_BUTTON_RIGHT),
            WM_BUTTON3DOWN => self.mouse_pressed(MOUSE_BUTTON_CENTER),
            WM_BUTTON1UP => self.mouse_released(MOUSE_BUTTON_LEFT),
            WM_BUTTON2UP => self.mouse_released(MOUSE_BUTTON_RIGHT),
            WM_BUTTON3UP => self.mouse_released(MOUSE_BUTTON_CENTER),
            WM_BUTTON1DBLCLK => {
                self.platform
                    .report_window_event(VlcWindowEvent::MouseDoubleClick(MOUSE_BUTTON_LEFT));
            }
            WM_TRANSLATEACCEL => {
                result = false;
            }
            WM_CHAR => {
                let flags = (mp1 & 0xFFFF) as u16;
                let ch = (mp2 & 0xFFFF) as u16;
                let vk = ((mp2 >> 16) & 0xFFFF) as u16;

                if !self.sys.b_fixt23 {
                    self.platform.post_message(self.sys.parent, msg, mp1, mp2);
                } else if flags & KC_KEYUP == 0 {
                    let mut key = if flags & KC_VIRTUALKEY != 0 {
                        convert_key(vk)
                    } else if (flags & KC_CHAR != 0) && (ch & 0xFF00 == 0) {
                        ((ch as u8) as char).to_ascii_lowercase() as u32
                    } else {
                        0
                    };

                    if key != 0 {
                        if flags & KC_SHIFT != 0 {
                            key |= KEY_MODIFIER_SHIFT;
                        }
                        if flags & KC_CTRL != 0 {
                            key |= KEY_MODIFIER_CTRL;
                        }
                        if flags & KC_ALT != 0 {
                            key |= KEY_MODIFIER_ALT;
                        }
                        self.platform
                            .report_window_event(VlcWindowEvent::KeyPress(key));
                    }
                }
            }
            WM_TIMER => {
                let timer_id = mp1 & 0xFFFF;
                if !self.sys.is_mouse_hidden
                    && timer_id == TID_HIDE_MOUSE
                    && self.platform.window_from_pointer() == self.sys.client
                {
                    self.platform.show_pointer(false);
                    self.sys.is_mouse_hidden = true;
                    self.platform.stop_timer(self.sys.client, TID_HIDE_MOUSE);
                }
            }
            WM_VLC_MANAGE => {}
            WM_VLC_SIZE_CHANGE => {
                let mut rcl = KvaRectL::new(0, 0, mp1 as i32, mp2 as i32);
                self.platform
                    .calc_frame_rect(self.sys.frame, &mut rcl, false);
                self.platform.set_window_pos(
                    self.sys.frame,
                    0,
                    0,
                    rcl.width(),
                    rcl.height(),
                    SWP_SIZE,
                );
                let swp = self.platform.query_window_pos(self.sys.frame);
                self.sys.client_rect =
                    KvaRectL::new(swp.x, swp.y, swp.x + swp.cx, swp.y + swp.cy);
                self.platform
                    .calc_frame_rect(self.sys.frame, &mut self.sys.client_rect, true);
            }
            WM_VLC_SET_POS => {
                let mut rcl = self.sys.client_rect;
                self.platform
                    .calc_frame_rect(self.sys.frame, &mut rcl, false);
                self.platform.set_window_pos(
                    self.sys.frame,
                    rcl.x_left,
                    rcl.y_bottom,
                    rcl.width(),
                    rcl.height(),
                    SWP_MOVE | SWP_SIZE | SWP_ZORDER | SWP_SHOW | SWP_ACTIVATE,
                );
            }
            _ => return false,
        }

        // If embedded window, sync frame size to parent window rect.
        if !self.sys.b_fixt23 {
            let mut rcl = self.platform.query_window_rect(self.sys.parent);
            let rect = self.platform.query_window_rect(self.sys.client);
            if rcl != rect {
                self.platform
                    .calc_frame_rect(self.sys.frame, &mut rcl, false);
                self.platform.set_window_pos(
                    self.sys.frame,
                    rcl.x_left,
                    rcl.y_bottom,
                    rcl.width(),
                    rcl.height(),
                    SWP_SIZE | SWP_MOVE,
                );
            }
        }

        result
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_source(chroma: VlcFourcc) -> VideoFormat {
        VideoFormat {
            chroma,
            width: 320,
            height: 240,
            x_offset: 8,
            y_offset: 4,
            visible_width: 304,
            visible_height: 232,
            orientation: VideoOrientation::Normal,
        }
    }

    #[test]
    fn key_and_mode_mappings() {
        assert_eq!(convert_key(VK_LEFT), KEY_LEFT);
        assert_eq!(convert_key(VK_ENTER), KEY_ENTER);
        assert_eq!(convert_key(VK_SPACE), b' ' as u32);
        assert_eq!(convert_key(VK_F12), KEY_F12);
        assert_eq!(convert_key(0x9999), 0);

        assert_eq!(KvaMode::from_config_str("snap"), KvaMode::Snap);
        assert_eq!(KvaMode::from_config_str("wo"), KvaMode::WarpOverlay);
        assert_eq!(KvaMode::from_config_str("vman"), KvaMode::Vman);
        assert_eq!(KvaMode::from_config_str("dive"), KvaMode::Dive);
        assert_eq!(KvaMode::from_config_str("auto"), KvaMode::Auto);
        assert_eq!(KvaMode::mode_name(1), Some("DIVE"));
        assert_eq!(KvaMode::mode_name(4), Some("VMAN"));
        assert_eq!(KvaMode::mode_name(0), None);
    }

    #[test]
    fn open_negotiates_chroma_and_prepare_copies_planes() {
        let mut plat = MemoryKvaPlatform::default();
        plat.caps.ul_mode = KvaMode::Snap as u32;
        plat.caps.ul_input_format_flags = KVAF_YV12 | KVAF_BGR32;

        let src = sample_source(VLC_CODEC_I420);
        let cfg = KvaConfig {
            video_mode: "snap".to_owned(),
            fixt23: true,
            ..Default::default()
        };

        let mut disp = KvaDisplay::open(plat, src, cfg).expect("open should succeed");
        assert_eq!(disp.fmt.chroma, VLC_CODEC_YV12);
        assert_eq!(disp.sys.kvas.fcc_src_color, FOURCC_YV12);
        assert_eq!(disp.sys.i_chroma_shift, 1);
        assert!(disp.platform.window_title.contains("SNAP mode KVA output"));

        let pic = Picture {
            format: disp.fmt,
            planes: vec![
                Plane {
                    pixels: vec![0xAA; 320 * 240],
                    pitch: 320,
                    lines: 240,
                },
                Plane {
                    pixels: vec![0x55; 160 * 120],
                    pitch: 160,
                    lines: 120,
                },
                Plane {
                    pixels: vec![0x33; 160 * 120],
                    pitch: 160,
                    lines: 120,
                },
            ],
        };

        disp.prepare(&pic).expect("prepare should succeed");
        assert!(!disp.platform.locked);
        assert_eq!(disp.platform.vram[0], 0xAA);
        assert_eq!(disp.platform.vram[320 * 240], 0x55);
        assert_eq!(disp.platform.vram[320 * 240 + 160 * 120], 0x33);

        disp.close();
    }

    #[test]
    fn fixt23_frame_constraints_and_crop_updates() {
        let plat = MemoryKvaPlatform::default();
        let src = sample_source(VLC_CODEC_YV12);
        let cfg = KvaConfig {
            fixt23: true,
            ..Default::default()
        };

        let mut disp = KvaDisplay::open(plat, src, cfg).expect("open");
        let mut ti = TrackInfo::default();
        assert!(disp.handle_frame_message(WM_QUERYTRACKINFO, Some(&mut ti), None));
        assert!(ti.ptl_min_track_size.x > 320);
        assert!(ti.ptl_min_track_size.y > 240);

        let mut swp = Swp {
            fl: SWP_SIZE,
            x: 100,
            y: 100,
            cx: 120,
            cy: 90,
        };
        disp.handle_frame_message(WM_ADJUSTWINDOWPOS, None, Some(&mut swp));
        // Enforces minimum client size > szl_src_size (320x240) plus frame decorations
        assert!(swp.cx >= 321);
        assert!(swp.cy >= 241);

        let mut rotated = src;
        rotated.orientation = VideoOrientation::Rotated90;
        disp.crop_changed(&rotated).expect("crop_changed");
        assert_eq!(disp.sys.kvas.rcl_src_rect.x_left, 4);
        assert_eq!(disp.sys.kvas.rcl_src_rect.y_top, 8);
        assert_eq!(disp.sys.kvas.rcl_src_rect.x_right, 236);
        assert_eq!(disp.sys.kvas.rcl_src_rect.y_bottom, 312);
    }

    #[test]
    fn client_wndproc_mouse_char_and_timer_hide() {
        let plat = MemoryKvaPlatform::default();
        let src = sample_source(VLC_CODEC_BGRX);
        let cfg = KvaConfig {
            fixt23: true,
            display_height: 480,
            ..Default::default()
        };

        let mut disp = KvaDisplay::open(plat, src, cfg).expect("open");

        // Mouse move inverts Y relative to display_height
        let mp1_move = (120u32 & 0xFFFF) | ((80u32 & 0xFFFF) << 16);
        disp.handle_client_message(WM_MOUSEMOVE, mp1_move, 0);
        assert_eq!(
            disp.platform.events.last(),
            Some(&VlcWindowEvent::MouseMoved { x: 120, y: 400 })
        );

        // Timer hides pointer when over client; subsequent mouse move reveals it
        disp.handle_client_message(WM_TIMER, TID_HIDE_MOUSE, 0);
        assert!(disp.sys.is_mouse_hidden);
        assert!(!disp.platform.pointer_visible);

        disp.handle_client_message(WM_MOUSEMOVE, mp1_move, 0);
        assert!(!disp.sys.is_mouse_hidden);
        assert!(disp.platform.pointer_visible);

        // Keyboard char with Ctrl modifier
        let flags = (KC_CHAR | KC_CTRL) as u32;
        let ch_mp2 = b'A' as u32;
        disp.handle_client_message(WM_CHAR, flags, ch_mp2);
        assert_eq!(
            disp.platform.events.last(),
            Some(&VlcWindowEvent::KeyPress((b'a' as u32) | KEY_MODIFIER_CTRL))
        );
    }
}
