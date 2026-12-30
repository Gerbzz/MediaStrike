//! Pure-Rust port of `videolan/vlc` `modules/video_output/caca.c`.
//!
//! Color ASCII Art `"vout display"` module using a pure-Rust `libcaca`-compatible
//! canvas, ditherer, display, and event model.
//!
//! Upstream provenance:
//! - File: `modules/video_output/caca.c`
//! - Copyright (C) 2003-2009 VLC authors and VideoLAN
//! - Authors: Sam Hocevar <sam@zoy.org>, Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// FourCC for 32-bit XRGB (`'R','V','3','2'`), matching `VLC_CODEC_XRGB`.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");

/// Sentinel deadline indicating no pending mouse-hide timer (`INT64_MAX`).
pub const INVALID_DEADLINE: VlcTick = i64::MAX;

/// Default display window title when `"video-title"` is unset.
pub const VOUT_TITLE_DEFAULT: &str = "VLC (Colour AsCii Art)";

/// Subcategory identifier matching `SUBCAT_VIDEO_VOUT`.
pub const SUBCAT_VIDEO_VOUT: u32 = 301;

/// Module capability string.
pub const VOUT_DISPLAY_CAPABILITY: &str = "vout display";

/// Module priority matching `set_callback_display(Open, 15)`.
pub const CACA_MODULE_PRIORITY: i32 = 15;

// ---------------------------------------------------------------------------
// libcaca color & key constants
// ---------------------------------------------------------------------------

pub const CACA_BLACK: u8 = 0x00;
pub const CACA_BLUE: u8 = 0x01;
pub const CACA_GREEN: u8 = 0x02;
pub const CACA_CYAN: u8 = 0x03;
pub const CACA_RED: u8 = 0x04;
pub const CACA_MAGENTA: u8 = 0x05;
pub const CACA_BROWN: u8 = 0x06;
pub const CACA_LIGHTGRAY: u8 = 0x07;
pub const CACA_DARKGRAY: u8 = 0x08;
pub const CACA_LIGHTBLUE: u8 = 0x09;
pub const CACA_LIGHTGREEN: u8 = 0x0a;
pub const CACA_LIGHTCYAN: u8 = 0x0b;
pub const CACA_LIGHTRED: u8 = 0x0c;
pub const CACA_LIGHTMAGENTA: u8 = 0x0d;
pub const CACA_YELLOW: u8 = 0x0e;
pub const CACA_WHITE: u8 = 0x0f;
pub const CACA_DEFAULT: u8 = 0x10;
pub const CACA_TRANSPARENT: u8 = 0x20;

pub const CACA_KEY_UNKNOWN: i32 = 0x00;
pub const CACA_KEY_CTRL_A: i32 = 0x01;
pub const CACA_KEY_CTRL_B: i32 = 0x02;
pub const CACA_KEY_CTRL_C: i32 = 0x03;
pub const CACA_KEY_CTRL_D: i32 = 0x04;
pub const CACA_KEY_CTRL_E: i32 = 0x05;
pub const CACA_KEY_CTRL_F: i32 = 0x06;
pub const CACA_KEY_CTRL_G: i32 = 0x07;
pub const CACA_KEY_BACKSPACE: i32 = 0x08;
pub const CACA_KEY_TAB: i32 = 0x09;
pub const CACA_KEY_CTRL_J: i32 = 0x0a;
pub const CACA_KEY_CTRL_K: i32 = 0x0b;
pub const CACA_KEY_CTRL_L: i32 = 0x0c;
pub const CACA_KEY_RETURN: i32 = 0x0d;
pub const CACA_KEY_CTRL_N: i32 = 0x0e;
pub const CACA_KEY_CTRL_O: i32 = 0x0f;
pub const CACA_KEY_CTRL_P: i32 = 0x10;
pub const CACA_KEY_CTRL_Q: i32 = 0x11;
pub const CACA_KEY_CTRL_R: i32 = 0x12;
pub const CACA_KEY_PAUSE: i32 = 0x13;
pub const CACA_KEY_CTRL_T: i32 = 0x14;
pub const CACA_KEY_CTRL_U: i32 = 0x15;
pub const CACA_KEY_CTRL_V: i32 = 0x16;
pub const CACA_KEY_CTRL_W: i32 = 0x17;
pub const CACA_KEY_CTRL_X: i32 = 0x18;
pub const CACA_KEY_CTRL_Y: i32 = 0x19;
pub const CACA_KEY_CTRL_Z: i32 = 0x1a;
pub const CACA_KEY_ESCAPE: i32 = 0x1b;
pub const CACA_KEY_DELETE: i32 = 0x7f;

pub const CACA_KEY_UP: i32 = 0x111;
pub const CACA_KEY_DOWN: i32 = 0x112;
pub const CACA_KEY_LEFT: i32 = 0x113;
pub const CACA_KEY_RIGHT: i32 = 0x114;
pub const CACA_KEY_INSERT: i32 = 0x115;
pub const CACA_KEY_HOME: i32 = 0x116;
pub const CACA_KEY_END: i32 = 0x117;
pub const CACA_KEY_PAGEUP: i32 = 0x118;
pub const CACA_KEY_PAGEDOWN: i32 = 0x119;
pub const CACA_KEY_F1: i32 = 0x11a;
pub const CACA_KEY_F2: i32 = 0x11b;
pub const CACA_KEY_F3: i32 = 0x11c;
pub const CACA_KEY_F4: i32 = 0x11d;
pub const CACA_KEY_F5: i32 = 0x11e;
pub const CACA_KEY_F6: i32 = 0x11f;
pub const CACA_KEY_F7: i32 = 0x120;
pub const CACA_KEY_F8: i32 = 0x121;
pub const CACA_KEY_F9: i32 = 0x122;
pub const CACA_KEY_F10: i32 = 0x123;
pub const CACA_KEY_F11: i32 = 0x124;
pub const CACA_KEY_F12: i32 = 0x125;
pub const CACA_KEY_F13: i32 = 0x126;
pub const CACA_KEY_F14: i32 = 0x127;
pub const CACA_KEY_F15: i32 = 0x128;

// ---------------------------------------------------------------------------
// VLC action & mouse constants (from include/vlc_actions.h & vlc_mouse.h)
// ---------------------------------------------------------------------------

pub const KEY_MODIFIER_CTRL: i32 = 0x0400_0000;
pub const KEY_BACKSPACE: i32 = 0x08;
pub const KEY_TAB: i32 = 0x09;
pub const KEY_ENTER: i32 = 0x0d;
pub const KEY_ESC: i32 = 0x1b;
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

pub const MOUSE_BUTTON_LEFT: i32 = 0;
pub const MOUSE_BUTTON_CENTER: i32 = 1;
pub const MOUSE_BUTTON_RIGHT: i32 = 2;
pub const MOUSE_BUTTON_WHEEL_UP: i32 = 3;
pub const MOUSE_BUTTON_WHEEL_DOWN: i32 = 4;

/// Mapping table from `CACA_KEY_*` to VLC keycodes (`keys[]` in `caca.c`).
pub const CACA_KEY_MAP: &[(i32, i32)] = &[
    (CACA_KEY_CTRL_A, KEY_MODIFIER_CTRL | ('a' as i32)),
    (CACA_KEY_CTRL_B, KEY_MODIFIER_CTRL | ('b' as i32)),
    (CACA_KEY_CTRL_C, KEY_MODIFIER_CTRL | ('c' as i32)),
    (CACA_KEY_CTRL_D, KEY_MODIFIER_CTRL | ('d' as i32)),
    (CACA_KEY_CTRL_E, KEY_MODIFIER_CTRL | ('e' as i32)),
    (CACA_KEY_CTRL_F, KEY_MODIFIER_CTRL | ('f' as i32)),
    (CACA_KEY_CTRL_G, KEY_MODIFIER_CTRL | ('g' as i32)),
    (CACA_KEY_BACKSPACE, KEY_BACKSPACE),
    (CACA_KEY_TAB, KEY_TAB),
    (CACA_KEY_CTRL_J, KEY_MODIFIER_CTRL | ('j' as i32)),
    (CACA_KEY_CTRL_K, KEY_MODIFIER_CTRL | ('k' as i32)),
    (CACA_KEY_CTRL_L, KEY_MODIFIER_CTRL | ('l' as i32)),
    (CACA_KEY_RETURN, KEY_ENTER),
    (CACA_KEY_CTRL_N, KEY_MODIFIER_CTRL | ('n' as i32)),
    (CACA_KEY_CTRL_O, KEY_MODIFIER_CTRL | ('o' as i32)),
    (CACA_KEY_CTRL_P, KEY_MODIFIER_CTRL | ('p' as i32)),
    (CACA_KEY_CTRL_Q, KEY_MODIFIER_CTRL | ('q' as i32)),
    (CACA_KEY_CTRL_R, KEY_MODIFIER_CTRL | ('r' as i32)),
    (CACA_KEY_PAUSE, -1),
    (CACA_KEY_CTRL_T, KEY_MODIFIER_CTRL | ('t' as i32)),
    (CACA_KEY_CTRL_U, KEY_MODIFIER_CTRL | ('u' as i32)),
    (CACA_KEY_CTRL_V, KEY_MODIFIER_CTRL | ('v' as i32)),
    (CACA_KEY_CTRL_W, KEY_MODIFIER_CTRL | ('w' as i32)),
    (CACA_KEY_CTRL_X, KEY_MODIFIER_CTRL | ('x' as i32)),
    (CACA_KEY_CTRL_Y, KEY_MODIFIER_CTRL | ('y' as i32)),
    (CACA_KEY_CTRL_Z, KEY_MODIFIER_CTRL | ('z' as i32)),
    (CACA_KEY_ESCAPE, KEY_ESC),
    (CACA_KEY_DELETE, KEY_DELETE),
    (CACA_KEY_F1, KEY_F1),
    (CACA_KEY_F2, KEY_F2),
    (CACA_KEY_F3, KEY_F3),
    (CACA_KEY_F4, KEY_F4),
    (CACA_KEY_F5, KEY_F5),
    (CACA_KEY_F6, KEY_F6),
    (CACA_KEY_F7, KEY_F7),
    (CACA_KEY_F8, KEY_F8),
    (CACA_KEY_F9, KEY_F9),
    (CACA_KEY_F10, KEY_F10),
    (CACA_KEY_F11, KEY_F11),
    (CACA_KEY_F12, KEY_F12),
    (CACA_KEY_F13, key_f(13)),
    (CACA_KEY_F14, key_f(14)),
    (CACA_KEY_F15, key_f(15)),
    (CACA_KEY_UP, KEY_UP),
    (CACA_KEY_DOWN, KEY_DOWN),
    (CACA_KEY_LEFT, KEY_LEFT),
    (CACA_KEY_RIGHT, KEY_RIGHT),
    (CACA_KEY_INSERT, KEY_INSERT),
    (CACA_KEY_HOME, KEY_HOME),
    (CACA_KEY_END, KEY_END),
    (CACA_KEY_PAGEUP, KEY_PAGEUP),
    (CACA_KEY_PAGEDOWN, KEY_PAGEDOWN),
];

/// Mapping table from libcaca mouse button IDs to VLC mouse buttons (`mouses[]` in `caca.c`).
pub const CACA_MOUSE_MAP: &[(i32, i32)] = &[
    (1, MOUSE_BUTTON_LEFT),
    (2, MOUSE_BUTTON_CENTER),
    (3, MOUSE_BUTTON_RIGHT),
    (4, MOUSE_BUTTON_WHEEL_UP),
    (5, MOUSE_BUTTON_WHEEL_DOWN),
];

/// Translate a libcaca key code to a VLC keycode.
///
/// Returns:
/// - `Some(Some(vlc_key))` when the key is recognized and should be reported,
/// - `Some(None)` when the key is explicitly mapped to `-1` (e.g. `CACA_KEY_PAUSE`),
/// - `None` when the key is not mapped and outside printable ASCII `0x20..=0x7f`.
pub fn translate_caca_key(caca_key: i32) -> Option<Option<i32>> {
    for &(caca, vlc) in CACA_KEY_MAP {
        if caca == caca_key {
            return if vlc >= 0 {
                Some(Some(vlc))
            } else {
                Some(None)
            };
        }
    }
    if (0x20..=0x7f).contains(&caca_key) {
        return Some(Some(caca_key));
    }
    None
}

/// Translate a libcaca mouse button number to a VLC mouse button constant.
pub fn translate_caca_mouse_button(caca_button: i32) -> Option<i32> {
    CACA_MOUSE_MAP
        .iter()
        .find(|&&(caca, _)| caca == caca_button)
        .map(|&(_, vlc)| vlc)
}

// ---------------------------------------------------------------------------
// Pure-Rust libcaca Canvas / Dither / Display / Event abstractions
// ---------------------------------------------------------------------------

/// Single ASCII character cell on a `CacaCanvas`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CacaCell {
    pub ch: char,
    pub fg: u8,
    pub bg: u8,
}

impl Default for CacaCell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: CACA_DEFAULT,
            bg: CACA_BLACK,
        }
    }
}

/// Pure-Rust representation of `caca_canvas_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CacaCanvas {
    pub width: usize,
    pub height: usize,
    pub fg: u8,
    pub bg: u8,
    pub cells: Vec<CacaCell>,
}

impl CacaCanvas {
    /// Mirrors `caca_create_canvas(width, height)`.
    ///
    /// Note: passing `(0, 0)` creates a default 80x24 character canvas as libcaca does
    /// when initialized with dynamic sizing.
    pub fn create(width: usize, height: usize) -> Self {
        let w = if width == 0 { 80 } else { width };
        let h = if height == 0 { 24 } else { height };
        Self {
            width: w,
            height: h,
            fg: CACA_DEFAULT,
            bg: CACA_BLACK,
            cells: vec![CacaCell::default(); w.saturating_mul(h)],
        }
    }

    pub fn set_size(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
        self.cells.resize(
            width.saturating_mul(height),
            CacaCell {
                ch: ' ',
                fg: self.fg,
                bg: self.bg,
            },
        );
    }

    /// Mirrors `caca_get_canvas_width`.
    pub fn get_width(&self) -> i32 {
        self.width as i32
    }

    /// Mirrors `caca_get_canvas_height`.
    pub fn get_height(&self) -> i32 {
        self.height as i32
    }

    /// Mirrors `caca_set_color_ansi`.
    pub fn set_color_ansi(&mut self, fg: u8, bg: u8) {
        self.fg = fg;
        self.bg = bg;
    }

    /// Mirrors `caca_clear_canvas`.
    pub fn clear(&mut self) {
        let fill = CacaCell {
            ch: ' ',
            fg: self.fg,
            bg: self.bg,
        };
        self.cells.fill(fill);
    }
}

/// Pure-Rust representation of `caca_dither_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CacaDither {
    pub bpp: u32,
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub rmask: u32,
    pub gmask: u32,
    pub bmask: u32,
    pub amask: u32,
}

impl CacaDither {
    /// Mirrors `caca_create_dither`.
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        bpp: u32,
        width: u32,
        height: u32,
        pitch: usize,
        rmask: u32,
        gmask: u32,
        bmask: u32,
        amask: u32,
    ) -> Option<Self> {
        if bpp != 32 || width == 0 || height == 0 || pitch < (width as usize) * 4 {
            return None;
        }
        Some(Self {
            bpp,
            width,
            height,
            pitch,
            rmask,
            gmask,
            bmask,
            amask,
        })
    }

    /// Mirrors `caca_dither_bitmap`, sampling the 32-bpp pixel buffer onto `cv`
    /// inside rectangle `(x, y, w, h)` using an ASCII luminance ramp and quantized ANSI color.
    pub fn dither_bitmap(
        &self,
        cv: &mut CacaCanvas,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        pixels: &[u8],
    ) {
        if w <= 0 || h <= 0 || cv.width == 0 || cv.height == 0 {
            return;
        }

        const RAMP: &[u8] = b" .:-=+*#%@";

        for row in 0..h {
            let cy = y + row;
            if cy < 0 || cy >= cv.height as i32 {
                continue;
            }
            let sy = ((row as u64) * (self.height as u64) / (h as u64)) as usize;
            let row_off = sy.saturating_mul(self.pitch);

            for col in 0..w {
                let cx = x + col;
                if cx < 0 || cx >= cv.width as i32 {
                    continue;
                }
                let sx = ((col as u64) * (self.width as u64) / (w as u64)) as usize;
                let px_off = row_off.saturating_add(sx.saturating_mul(4));
                if px_off + 4 > pixels.len() {
                    continue;
                }

                let word = u32::from_le_bytes([
                    pixels[px_off],
                    pixels[px_off + 1],
                    pixels[px_off + 2],
                    pixels[px_off + 3],
                ]);
                let r = extract_channel(word, self.rmask);
                let g = extract_channel(word, self.gmask);
                let b = extract_channel(word, self.bmask);

                // Rec.601 integer luma approximation
                let luma = (77u32 * u32::from(r) + 150u32 * u32::from(g) + 29u32 * u32::from(b)) >> 8;
                let ramp_idx = ((luma * (RAMP.len() as u32 - 1)) / 255) as usize;
                let ch = RAMP[ramp_idx] as char;

                let ansi_fg = rgb_to_ansi16(r, g, b);
                let cell_idx = (cy as usize) * cv.width + (cx as usize);
                cv.cells[cell_idx] = CacaCell {
                    ch,
                    fg: ansi_fg,
                    bg: CACA_BLACK,
                };
            }
        }
    }
}

fn extract_channel(word: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    (((word & mask) >> mask.trailing_zeros()) & 0xff) as u8
}

fn rgb_to_ansi16(r: u8, g: u8, b: u8) -> u8 {
    let bright = u16::from(r) + u16::from(g) + u16::from(b) > 384;
    let mut code = 0u8;
    if b >= 96 {
        code |= 0x01;
    }
    if g >= 96 {
        code |= 0x02;
    }
    if r >= 96 {
        code |= 0x04;
    }
    if bright {
        code |= 0x08;
    }
    code
}

/// Event types matching `enum caca_event_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CacaEventType {
    None,
    KeyPress,
    Resize,
    MouseMotion,
    MousePress,
    MouseRelease,
    Quit,
}

/// Event payload matching `struct caca_event`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CacaEvent {
    KeyPress { ch: i32 },
    Resize { width: i32, height: i32 },
    MouseMotion { x: i32, y: i32 },
    MousePress { button: i32 },
    MouseRelease { button: i32 },
    Quit,
}

impl CacaEvent {
    pub fn event_type(&self) -> CacaEventType {
        match self {
            Self::KeyPress { .. } => CacaEventType::KeyPress,
            Self::Resize { .. } => CacaEventType::Resize,
            Self::MouseMotion { .. } => CacaEventType::MouseMotion,
            Self::MousePress { .. } => CacaEventType::MousePress,
            Self::MouseRelease { .. } => CacaEventType::MouseRelease,
            Self::Quit => CacaEventType::Quit,
        }
    }
}

/// Pure-Rust representation of `caca_display_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CacaDisplay {
    pub driver: Option<String>,
    pub title: String,
    pub display_width: i32,
    pub display_height: i32,
    pub mouse_visible: bool,
    pub refresh_count: u64,
    pub events: VecDeque<CacaEvent>,
}

impl CacaDisplay {
    /// Mirrors `caca_create_display_with_driver`.
    pub fn create_with_driver(cv: &CacaCanvas, driver: Option<&str>) -> Self {
        Self {
            driver: driver.map(str::to_owned),
            title: String::new(),
            display_width: cv.get_width().saturating_mul(8),
            display_height: cv.get_height().saturating_mul(16),
            mouse_visible: true,
            refresh_count: 0,
            events: VecDeque::new(),
        }
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_owned();
    }

    pub fn get_width(&self) -> i32 {
        self.display_width
    }

    pub fn get_height(&self) -> i32 {
        self.display_height
    }

    pub fn set_mouse(&mut self, visible: bool) {
        self.mouse_visible = visible;
    }

    pub fn refresh(&mut self) {
        self.refresh_count = self.refresh_count.saturating_add(1);
    }

    pub fn push_event(&mut self, ev: CacaEvent) {
        self.events.push_back(ev);
    }

    /// Mirrors `caca_get_event(..., CACA_EVENT_ANY, &ev, 0)`.
    pub fn pop_event(&mut self) -> Option<CacaEvent> {
        self.events.pop_front()
    }
}

// ---------------------------------------------------------------------------
// VLC vout_display & window types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcWindowEvent {
    KeyPress(i32),
    MouseMoved { x: i32, y: i32 },
    MousePressed(i32),
    MouseReleased(i32),
    Close,
}

/// Pure-Rust `vlc_window_t` sink recording reported key/mouse/close events.
#[derive(Debug, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    events: Mutex<Vec<VlcWindowEvent>>,
}

impl VlcWindow {
    pub fn new(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            events: Mutex::new(Vec::new()),
        }
    }

    pub fn report_key_press(&self, key: i32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VlcWindowEvent::KeyPress(key));
        }
    }

    pub fn report_mouse_moved(&self, x: i32, y: i32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VlcWindowEvent::MouseMoved { x, y });
        }
    }

    pub fn report_mouse_pressed(&self, button: i32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VlcWindowEvent::MousePressed(button));
        }
    }

    pub fn report_mouse_released(&self, button: i32) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VlcWindowEvent::MouseReleased(button));
        }
    }

    pub fn report_close(&self) {
        if let Ok(mut guard) = self.events.lock() {
            guard.push(VlcWindowEvent::Close);
        }
    }

    pub fn take_events(&self) -> Vec<VlcWindowEvent> {
        self.events
            .lock()
            .map(|mut g| std::mem::take(&mut *g))
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct VoutDisplayCfg {
    pub window: Arc<VlcWindow>,
}

impl VoutDisplayCfg {
    pub fn is_windowed(&self) -> bool {
        self.window.window_type != VlcWindowType::Dummy
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

#[derive(Debug, Clone, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
}

/// Opaque subpicture placeholder matching `const struct vlc_render_subpicture *`.
#[derive(Debug, Clone, Default)]
pub struct RenderSubpicture;

/// Thread-safe killable key-event queue mirroring `vlc_queue_t` + `dead` flag.
#[derive(Debug, Default)]
pub struct KeyEventQueue {
    inner: Mutex<KeyEventQueueInner>,
    cv: Condvar,
}

#[derive(Debug, Default)]
struct KeyEventQueueInner {
    items: VecDeque<i32>,
    dead: bool,
}

impl KeyEventQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&self, key: i32) {
        if let Ok(mut guard) = self.inner.lock() {
            if !guard.dead {
                guard.items.push_back(key);
                self.cv.notify_one();
            }
        }
    }

    pub fn dequeue_killable(&self) -> Option<i32> {
        let mut guard = self.inner.lock().ok()?;
        loop {
            if let Some(item) = guard.items.pop_front() {
                return Some(item);
            }
            if guard.dead {
                return None;
            }
            guard = self.cv.wait(guard).ok()?;
        }
    }

    pub fn kill(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.dead = true;
            self.cv.notify_all();
        }
    }
}

/// Private state for the libcaca display (`vout_display_sys_t`).
#[derive(Debug)]
pub struct VoutDisplaySys {
    pub cv: CacaCanvas,
    pub dp: CacaDisplay,
    pub dither: Option<CacaDither>,
    pub dither_width: u32,
    pub dither_height: u32,
    pub dither_pitch: usize,
    pub update_dither: bool,

    pub queue: Arc<KeyEventQueue>,
    pub thread: Option<JoinHandle<()>>,
    pub place: VoutDisplayPlace,

    pub cursor_timeout: VlcTick,
    pub cursor_deadline: VlcTick,
}

/// Operations table matching `struct vlc_display_operations`.
#[derive(Copy, Clone)]
pub struct VlcDisplayOperations {
    pub close: fn(&mut VoutDisplay),
    pub prepare: fn(&mut VoutDisplay, &Picture, Option<&RenderSubpicture>, VlcTick),
    pub display: fn(&mut VoutDisplay, &Picture),
    pub video_place_changed: fn(&mut VoutDisplay, Option<&VoutDisplayPlace>) -> VlcResult<()>,
    pub set_source_crop: fn(&mut VoutDisplay, &VideoFormat) -> VlcResult<()>,
}

pub const CACA_OPS: VlcDisplayOperations = VlcDisplayOperations {
    close,
    prepare,
    display: picture_display,
    video_place_changed: placement_changed,
    set_source_crop: crop_changed,
};

/// Module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub subcategory: u32,
    pub description: &'static str,
    pub capability: &'static str,
    pub priority: i32,
}

pub const CACA_MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    shortname: "Caca",
    subcategory: SUBCAT_VIDEO_VOUT,
    description: "Color ASCII art video output",
    capability: VOUT_DISPLAY_CAPABILITY,
    priority: CACA_MODULE_PRIORITY,
};

/// Video output display context (`vout_display_t`).
pub struct VoutDisplay {
    pub cfg: VoutDisplayCfg,
    pub source: VideoFormat,
    pub place: VoutDisplayPlace,
    pub fmt: VideoFormat,
    pub sys: Option<VoutDisplaySys>,
    pub ops: Option<VlcDisplayOperations>,
}

impl VoutDisplay {
    pub fn new(cfg: VoutDisplayCfg, source: VideoFormat, place: VoutDisplayPlace) -> Self {
        Self {
            cfg,
            source,
            place,
            fmt: source,
            sys: None,
            ops: None,
        }
    }
}

impl Drop for VoutDisplay {
    fn drop(&mut self) {
        if self.sys.is_some() {
            close(self);
        }
    }
}

/// Returns current wall/monotonic microsecond tick matching `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    VLC_TICK_0.saturating_add(dur.as_micros().min(i64::MAX as u128) as i64)
}

fn vout_display_event_key(sys: &VoutDisplaySys, key: i32) {
    sys.queue.enqueue(key);
}

/// Compute the placement rectangle in canvas units (`Place()` in `caca.c`).
pub fn place(vd: &mut VoutDisplay) {
    let Some(sys) = vd.sys.as_mut() else {
        return;
    };

    let canvas_width = sys.cv.get_width();
    let canvas_height = sys.cv.get_height();
    let display_width = sys.dp.get_width();
    let display_height = sys.dp.get_height();

    if display_width > 0 && display_height > 0 {
        sys.place.x = sys.place.x * canvas_width / display_width;
        sys.place.y = sys.place.y * canvas_height / display_height;
        sys.place.width = ((sys.place.width as i64 * canvas_width as i64 + (display_width as i64) / 2)
            / display_width as i64)
            .max(0) as u32;
        sys.place.height = ((sys.place.height as i64 * canvas_height as i64 + (display_height as i64) / 2)
            / display_height as i64)
            .max(0) as u32;
    } else {
        sys.place.x = 0;
        sys.place.y = 0;
        sys.place.width = canvas_width.max(0) as u32;
        sys.place.height = display_height.max(0) as u32;
    }
}

/// Process pending libcaca events using an explicit timestamp `now` (`Manage()` in `caca.c`).
pub fn manage_at(vd: &mut VoutDisplay, now: VlcTick) {
    let window = Arc::clone(&vd.cfg.window);
    let Some(sys) = vd.sys.as_mut() else {
        return;
    };

    if sys.cursor_deadline != INVALID_DEADLINE && sys.cursor_deadline < now {
        sys.dp.set_mouse(false);
        sys.cursor_deadline = INVALID_DEADLINE;
    }

    while let Some(ev) = sys.dp.pop_event() {
        match ev {
            CacaEvent::KeyPress { ch } => {
                if let Some(mapped) = translate_caca_key(ch) {
                    if let Some(vlc_key) = mapped {
                        vout_display_event_key(sys, vlc_key);
                    }
                    return;
                }
            }
            CacaEvent::Resize { width, height } => {
                let _ = (width, height);
            }
            CacaEvent::MouseMotion { x, y } => {
                sys.dp.set_mouse(true);
                sys.cursor_deadline = now.saturating_add(sys.cursor_timeout);
                window.report_mouse_moved(x, y);
            }
            CacaEvent::MousePress { button } => {
                sys.dp.set_mouse(true);
                sys.cursor_deadline = now.saturating_add(sys.cursor_timeout);
                if let Some(vlc_btn) = translate_caca_mouse_button(button) {
                    window.report_mouse_pressed(vlc_btn);
                    return;
                }
            }
            CacaEvent::MouseRelease { button } => {
                sys.dp.set_mouse(true);
                sys.cursor_deadline = now.saturating_add(sys.cursor_timeout);
                if let Some(vlc_btn) = translate_caca_mouse_button(button) {
                    window.report_mouse_released(vlc_btn);
                    return;
                }
            }
            CacaEvent::Quit => {
                window.report_close();
            }
        }
    }
}

/// Process pending libcaca events using `vlc_tick_now()`.
pub fn manage(vd: &mut VoutDisplay) {
    manage_at(vd, vlc_tick_now());
}

/// Prepare a picture for display (`Prepare()` in `caca.c`).
pub fn prepare(
    vd: &mut VoutDisplay,
    picture: &Picture,
    _subpicture: Option<&RenderSubpicture>,
    _date: VlcTick,
) {
    manage(vd);

    let source = vd.source;
    let Some(sys) = vd.sys.as_mut() else {
        return;
    };
    let Some(plane0) = picture.planes.first() else {
        return;
    };

    let needs_new_dither = sys.dither.is_none()
        || (sys.update_dither
            && (sys.dither_width != source.visible_width
                || sys.dither_height != source.visible_height
                || sys.dither_pitch != plane0.pitch));

    if needs_new_dither {
        let Some(dither) = CacaDither::create(
            32,
            source.visible_width,
            source.visible_height,
            plane0.pitch,
            0x00ff_0000,
            0x0000_ff00,
            0x0000_00ff,
            0x0000_0000,
        ) else {
            return;
        };
        sys.dither = Some(dither);
        sys.dither_width = source.visible_width;
        sys.dither_height = source.visible_height;
        sys.dither_pitch = plane0.pitch;
        sys.update_dither = false;
    }

    sys.cv.set_color_ansi(CACA_DEFAULT, CACA_BLACK);
    sys.cv.clear();

    let crop_offset = (source.y_offset as usize)
        .saturating_mul(plane0.pitch)
        .saturating_add((source.x_offset as usize).saturating_mul(plane0.pixel_pitch));

    if let Some(dither) = sys.dither.as_ref() {
        if crop_offset <= plane0.pixels.len() {
            dither.dither_bitmap(
                &mut sys.cv,
                sys.place.x,
                sys.place.y,
                sys.place.width as i32,
                sys.place.height as i32,
                &plane0.pixels[crop_offset..],
            );
        }
    }
}

/// Display a prepared picture (`PictureDisplay()` in `caca.c`).
pub fn picture_display(vd: &mut VoutDisplay, _picture: &Picture) {
    if let Some(sys) = vd.sys.as_mut() {
        sys.dp.refresh();
    }
}

/// Notify placement change (`PlacementChanged()` in `caca.c`).
pub fn placement_changed(
    vd: &mut VoutDisplay,
    _place: Option<&VoutDisplayPlace>,
) -> VlcResult<()> {
    if let Some(sys) = vd.sys.as_mut() {
        sys.update_dither = true;
    }
    Ok(())
}

/// Notify source crop change (`CropChanged()` in `caca.c`).
pub fn crop_changed(vd: &mut VoutDisplay, _source: &VideoFormat) -> VlcResult<()> {
    placement_changed(vd, None)
}

/// Close the libcaca video output (`Close()` in `caca.c`).
pub fn close(vd: &mut VoutDisplay) {
    if let Some(mut sys) = vd.sys.take() {
        sys.queue.kill();
        if let Some(handle) = sys.thread.take() {
            let _ = handle.join();
        }
        sys.dither.take();
    }
    vd.ops = None;
}

/// Initialize the libcaca vout display module (`Open()` in `caca.c`).
pub fn open(
    vd: &mut VoutDisplay,
    fmtp: &mut VideoFormat,
    video_title: Option<&str>,
    mouse_hide_timeout_ms: i64,
) -> VlcResult<()> {
    if vd.cfg.is_windowed() {
        return Err(VlcError::Generic(
            "caca vout requires a non-windowed (dummy) display configuration".to_owned(),
        ));
    }

    let cv = CacaCanvas::create(0, 0);
    let driver = if cfg!(target_os = "macos") {
        Some("ncurses")
    } else {
        None
    };

    let mut dp = CacaDisplay::create_with_driver(&cv, driver);
    dp.set_title(video_title.unwrap_or(VOUT_TITLE_DEFAULT));

    let queue = Arc::new(KeyEventQueue::new());
    let thread_queue = Arc::clone(&queue);
    let thread_window = Arc::clone(&vd.cfg.window);

    let handle = thread::Builder::new()
        .name("vlc-caca".to_owned())
        .spawn(move || {
            while let Some(key) = thread_queue.dequeue_killable() {
                thread_window.report_key_press(key);
            }
        })
        .map_err(|e| VlcError::Generic(format!("cannot spawn vlc-caca thread: {e}")))?;

    let mut sys = VoutDisplaySys {
        cv,
        dp,
        dither: None,
        dither_width: 0,
        dither_height: 0,
        dither_pitch: 0,
        update_dither: false,
        queue,
        thread: Some(handle),
        place: vd.place,
        cursor_timeout: vlc_tick_from_ms(mouse_hide_timeout_ms),
        cursor_deadline: INVALID_DEADLINE,
    };

    fmtp.chroma = VLC_CODEC_XRGB;
    vd.fmt = *fmtp;
    vd.ops = Some(CACA_OPS);

    sys.dp.refresh();
    vd.sys = Some(sys);

    place(vd);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dummy_display(width: u32, height: u32) -> VoutDisplay {
        let window = Arc::new(VlcWindow::new(VlcWindowType::Dummy));
        let cfg = VoutDisplayCfg { window };
        let source = VideoFormat {
            chroma: VLC_CODEC_XRGB,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
        };
        let initial_place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 640,
            height: 384,
        };
        VoutDisplay::new(cfg, source, initial_place)
    }

    #[test]
    fn key_and_mouse_translations_match_caca_c() {
        assert_eq!(
            translate_caca_key(CACA_KEY_CTRL_C),
            Some(Some(KEY_MODIFIER_CTRL | ('c' as i32)))
        );
        assert_eq!(translate_caca_key(CACA_KEY_RETURN), Some(Some(KEY_ENTER)));
        assert_eq!(translate_caca_key(CACA_KEY_DELETE), Some(Some(KEY_DELETE)));
        assert_eq!(translate_caca_key(CACA_KEY_PAUSE), Some(None));
        assert_eq!(translate_caca_key(CACA_KEY_F13), Some(Some(key_f(13))));
        assert_eq!(translate_caca_key('q' as i32), Some(Some('q' as i32)));
        assert_eq!(translate_caca_key(0x00), None);

        assert_eq!(translate_caca_mouse_button(1), Some(MOUSE_BUTTON_LEFT));
        assert_eq!(translate_caca_mouse_button(5), Some(MOUSE_BUTTON_WHEEL_DOWN));
        assert_eq!(translate_caca_mouse_button(99), None);
    }

    #[test]
    fn windowed_cfg_is_rejected_by_open() {
        let window = Arc::new(VlcWindow::new(VlcWindowType::Xid));
        let mut vd = VoutDisplay::new(
            VoutDisplayCfg { window },
            VideoFormat::default(),
            VoutDisplayPlace::default(),
        );
        let mut fmt = VideoFormat::default();
        let res = open(&mut vd, &mut fmt, None, 1000);
        assert!(res.is_err());
        assert!(vd.sys.is_none());
    }

    #[test]
    fn open_place_prepare_display_and_close_lifecycle() {
        let mut vd = make_dummy_display(4, 2);
        let mut fmt = vd.source;

        open(&mut vd, &mut fmt, Some("Test Caca"), 1000).expect("open should succeed");
        assert_eq!(fmt.chroma, VLC_CODEC_XRGB);
        assert_eq!(vd.sys.as_ref().unwrap().dp.title, "Test Caca");
        assert_eq!(vd.sys.as_ref().unwrap().dp.refresh_count, 1);

        // 80x24 canvas over 640x384 display -> full 80x24 placement
        let placed = vd.sys.as_ref().unwrap().place;
        assert_eq!(placed.x, 0);
        assert_eq!(placed.y, 0);
        assert_eq!(placed.width, 80);
        assert_eq!(placed.height, 24);

        // White 4x2 XRGB image (little-endian BGRX: B=0xff, G=0xff, R=0xff, X=0x00)
        let pic = Picture {
            planes: vec![PicturePlane {
                pixels: vec![0xff; 4 * 2 * 4],
                pitch: 4 * 4,
                pixel_pitch: 4,
            }],
        };

        prepare(&mut vd, &pic, None, VLC_TICK_0);
        picture_display(&mut vd, &pic);

        let sys = vd.sys.as_ref().unwrap();
        assert!(sys.dither.is_some());
        assert_eq!(sys.cv.cells[0].ch, '@');
        assert_eq!(sys.dp.refresh_count, 2);

        close(&mut vd);
        assert!(vd.sys.is_none());
        assert!(vd.ops.is_none());
    }

    #[test]
    fn manage_at_handles_cursor_timeout_mouse_and_quit() {
        let mut vd = make_dummy_display(4, 2);
        let mut fmt = vd.source;
        open(&mut vd, &mut fmt, None, 500).expect("open should succeed");

        let t0 = vlc_tick_from_ms(10_000);
        {
            let sys = vd.sys.as_mut().unwrap();
            sys.dp.push_event(CacaEvent::MouseMotion { x: 12, y: 7 });
            sys.dp.push_event(CacaEvent::Quit);
        }

        manage_at(&mut vd, t0);
        {
            let sys = vd.sys.as_ref().unwrap();
            assert!(sys.dp.mouse_visible);
            assert_eq!(sys.cursor_deadline, t0 + vlc_tick_from_ms(500));
        }

        let events = vd.cfg.window.take_events();
        assert_eq!(
            events,
            vec![
                VlcWindowEvent::MouseMoved { x: 12, y: 7 },
                VlcWindowEvent::Close,
            ]
        );

        // Advance past deadline -> mouse hidden and deadline reset to INVALID_DEADLINE
        manage_at(&mut vd, t0 + vlc_tick_from_ms(501));
        {
            let sys = vd.sys.as_ref().unwrap();
            assert!(!sys.dp.mouse_visible);
            assert_eq!(sys.cursor_deadline, INVALID_DEADLINE);
        }

        close(&mut vd);
    }

    #[test]
    fn crop_and_placement_change_marks_dither_for_update() {
        let mut vd = make_dummy_display(4, 2);
        let mut fmt = vd.source;
        open(&mut vd, &mut fmt, None, 500).expect("open should succeed");

        let pic = Picture {
            planes: vec![PicturePlane {
                pixels: vec![0x80; 4 * 2 * 4],
                pitch: 4 * 4,
                pixel_pitch: 4,
            }],
        };
        prepare(&mut vd, &pic, None, VLC_TICK_0);
        assert!(!vd.sys.as_ref().unwrap().update_dither);

        crop_changed(&mut vd, &fmt).expect("crop_changed should succeed");
        assert!(vd.sys.as_ref().unwrap().update_dither);

        close(&mut vd);
    }
}
