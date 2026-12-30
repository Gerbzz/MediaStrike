//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/xcb_keysym.h`.
//!
//! Sorted lookup table mapping X11 (`XK_*`) and XFree86 (`XF86XK_*`) special
//! keysyms to VLC keycodes (`KEY_*`, from `include/vlc_actions.h`), intended
//! for binary search by XCB/XKB keyboard translation (`modules/video_output/xcb/xkb.c`).
//!
//! Upstream provenance:
//! - File: `modules/video_output/xcb/xcb_keysym.h`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Single entry in the sorted X11-keysym-to-VLC-keycode table.
///
/// Upstream requires `x11` to be the first field and entries to be ordered in
/// strictly ascending `x11` keysym order so binary search works.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct XcbKeysymEntry {
    pub x11: u32,
    pub vlc: u32,
}

// ---------------------------------------------------------------------------
// VLC key constants (from `include/vlc_actions.h`)
// ---------------------------------------------------------------------------

pub const KEY_UNSET: u32 = 0x0000_0000;
pub const KEY_BACKSPACE: u32 = 0x08;
pub const KEY_TAB: u32 = 0x09;
pub const KEY_ENTER: u32 = 0x0D;
pub const KEY_ESC: u32 = 0x1B;

pub const KEY_LEFT: u32 = 0x0020_0000;
pub const KEY_RIGHT: u32 = 0x0021_0000;
pub const KEY_UP: u32 = 0x0022_0000;
pub const KEY_DOWN: u32 = 0x0023_0000;

/// Compute the VLC keycode for function key `F{n}` (`KEY_F(n)`).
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
pub const KEY_PRINT: u32 = 0x004E_0000;
pub const KEY_PAUSE: u32 = 0x004F_0000;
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
pub const KEY_MEDIA_RECORD: u32 = 0x005E_0000;
pub const KEY_MEDIA_REWIND: u32 = 0x005F_0000;
pub const KEY_MEDIA_FORWARD: u32 = 0x0060_0000;
pub const KEY_MEDIA_REPEAT: u32 = 0x0061_0000;
pub const KEY_MEDIA_SHUFFLE: u32 = 0x0062_0000;
pub const KEY_MEDIA_SUBTITLE: u32 = 0x0063_0000;
pub const KEY_MEDIA_AUDIO: u32 = 0x0064_0000;
pub const KEY_MEDIA_ANGLE: u32 = 0x0065_0000;
pub const KEY_MEDIA_TIME: u32 = 0x0066_0000;
pub const KEY_MEDIA_FRAME_PREV: u32 = 0x0067_0000;
pub const KEY_MEDIA_FRAME_NEXT: u32 = 0x0068_0000;
pub const KEY_MEDIA_SELECT: u32 = 0x0069_0000;
pub const KEY_MEDIA_VIEW: u32 = 0x006A_0000;
pub const KEY_MEDIA_MENU: u32 = 0x006B_0000;
pub const KEY_ZOOM_IN: u32 = 0x006C_0000;
pub const KEY_ZOOM_OUT: u32 = 0x006D_0000;
pub const KEY_BRIGHTNESS_UP: u32 = 0x006E_0000;
pub const KEY_BRIGHTNESS_DOWN: u32 = 0x006F_0000;

// ---------------------------------------------------------------------------
// X11 keysym constants (from `<X11/keysymdef.h>` and `<X11/XF86keysym.h>`)
// ---------------------------------------------------------------------------

pub const XK_BACKSPACE: u32 = 0xff08;
pub const XK_TAB: u32 = 0xff09;
pub const XK_RETURN: u32 = 0xff0d;
pub const XK_PAUSE: u32 = 0xff13;
pub const XK_ESCAPE: u32 = 0xff1b;
pub const XK_HOME: u32 = 0xff50;
pub const XK_LEFT: u32 = 0xff51;
pub const XK_UP: u32 = 0xff52;
pub const XK_RIGHT: u32 = 0xff53;
pub const XK_DOWN: u32 = 0xff54;
pub const XK_PAGE_UP: u32 = 0xff55;
pub const XK_PAGE_DOWN: u32 = 0xff56;
pub const XK_END: u32 = 0xff57;
pub const XK_BEGIN: u32 = 0xff58;
pub const XK_PRINT: u32 = 0xff61;
pub const XK_INSERT: u32 = 0xff63;
pub const XK_MENU: u32 = 0xff67;
pub const XK_CANCEL: u32 = 0xff69;

pub const XK_KP_SPACE: u32 = 0xff80;
pub const XK_KP_TAB: u32 = 0xff89;
pub const XK_KP_ENTER: u32 = 0xff8d;
pub const XK_KP_F1: u32 = 0xff91;
pub const XK_KP_F2: u32 = 0xff92;
pub const XK_KP_F3: u32 = 0xff93;
pub const XK_KP_F4: u32 = 0xff94;
pub const XK_KP_HOME: u32 = 0xff95;
pub const XK_KP_LEFT: u32 = 0xff96;
pub const XK_KP_UP: u32 = 0xff97;
pub const XK_KP_RIGHT: u32 = 0xff98;
pub const XK_KP_DOWN: u32 = 0xff99;
pub const XK_KP_PAGE_UP: u32 = 0xff9a;
pub const XK_KP_PAGE_DOWN: u32 = 0xff9b;
pub const XK_KP_END: u32 = 0xff9c;
pub const XK_KP_BEGIN: u32 = 0xff9d;
pub const XK_KP_INSERT: u32 = 0xff9e;
pub const XK_KP_DELETE: u32 = 0xff9f;
pub const XK_KP_MULTIPLY: u32 = 0xffaa;
pub const XK_KP_ADD: u32 = 0xffab;
pub const XK_KP_SEPARATOR: u32 = 0xffac;
pub const XK_KP_SUBTRACT: u32 = 0xffad;
pub const XK_KP_DECIMAL: u32 = 0xffae;
pub const XK_KP_DIVIDE: u32 = 0xffaf;
pub const XK_KP_0: u32 = 0xffb0;
pub const XK_KP_1: u32 = 0xffb1;
pub const XK_KP_2: u32 = 0xffb2;
pub const XK_KP_3: u32 = 0xffb3;
pub const XK_KP_4: u32 = 0xffb4;
pub const XK_KP_5: u32 = 0xffb5;
pub const XK_KP_6: u32 = 0xffb6;
pub const XK_KP_7: u32 = 0xffb7;
pub const XK_KP_8: u32 = 0xffb8;
pub const XK_KP_9: u32 = 0xffb9;
pub const XK_KP_EQUAL: u32 = 0xffbd;

pub const XK_F1: u32 = 0xffbe;
pub const XK_F2: u32 = 0xffbf;
pub const XK_F3: u32 = 0xffc0;
pub const XK_F4: u32 = 0xffc1;
pub const XK_F5: u32 = 0xffc2;
pub const XK_F6: u32 = 0xffc3;
pub const XK_F7: u32 = 0xffc4;
pub const XK_F8: u32 = 0xffc5;
pub const XK_F9: u32 = 0xffc6;
pub const XK_F10: u32 = 0xffc7;
pub const XK_F11: u32 = 0xffc8;
pub const XK_F12: u32 = 0xffc9;
pub const XK_F13: u32 = 0xffca;
pub const XK_F14: u32 = 0xffcb;
pub const XK_F15: u32 = 0xffcc;
pub const XK_F16: u32 = 0xffcd;
pub const XK_F17: u32 = 0xffce;
pub const XK_F18: u32 = 0xffcf;
pub const XK_F19: u32 = 0xffd0;
pub const XK_F20: u32 = 0xffd1;
pub const XK_F21: u32 = 0xffd2;
pub const XK_F22: u32 = 0xffd3;
pub const XK_F23: u32 = 0xffd4;
pub const XK_F24: u32 = 0xffd5;
pub const XK_F25: u32 = 0xffd6;
pub const XK_F26: u32 = 0xffd7;
pub const XK_F27: u32 = 0xffd8;
pub const XK_F28: u32 = 0xffd9;
pub const XK_F29: u32 = 0xffda;
pub const XK_F30: u32 = 0xffdb;
pub const XK_F31: u32 = 0xffdc;
pub const XK_F32: u32 = 0xffdd;
pub const XK_F33: u32 = 0xffde;
pub const XK_F34: u32 = 0xffdf;
pub const XK_F35: u32 = 0xffe0;
pub const XK_DELETE: u32 = 0xffff;

pub const XF86XK_MON_BRIGHTNESS_UP: u32 = 0x1008_ff02;
pub const XF86XK_MON_BRIGHTNESS_DOWN: u32 = 0x1008_ff03;
pub const XF86XK_AUDIO_LOWER_VOLUME: u32 = 0x1008_ff11;
pub const XF86XK_AUDIO_MUTE: u32 = 0x1008_ff12;
pub const XF86XK_AUDIO_RAISE_VOLUME: u32 = 0x1008_ff13;
pub const XF86XK_AUDIO_PLAY: u32 = 0x1008_ff14;
pub const XF86XK_AUDIO_STOP: u32 = 0x1008_ff15;
pub const XF86XK_AUDIO_PREV: u32 = 0x1008_ff16;
pub const XF86XK_AUDIO_NEXT: u32 = 0x1008_ff17;
pub const XF86XK_HOME_PAGE: u32 = 0x1008_ff18;
pub const XF86XK_SEARCH: u32 = 0x1008_ff1b;
pub const XF86XK_AUDIO_RECORD: u32 = 0x1008_ff1c;
pub const XF86XK_BACK: u32 = 0x1008_ff26;
pub const XF86XK_FORWARD: u32 = 0x1008_ff27;
pub const XF86XK_STOP: u32 = 0x1008_ff28;
pub const XF86XK_REFRESH: u32 = 0x1008_ff29;
pub const XF86XK_FAVORITES: u32 = 0x1008_ff30;
pub const XF86XK_AUDIO_PAUSE: u32 = 0x1008_ff31;
pub const XF86XK_AUDIO_REWIND: u32 = 0x1008_ff3e;
pub const XF86XK_RELOAD: u32 = 0x1008_ff73;
pub const XF86XK_ZOOM_IN: u32 = 0x1008_ff8b;
pub const XF86XK_ZOOM_OUT: u32 = 0x1008_ff8c;
pub const XF86XK_AUDIO_FORWARD: u32 = 0x1008_ff97;
pub const XF86XK_AUDIO_REPEAT: u32 = 0x1008_ff98;
pub const XF86XK_AUDIO_RANDOM_PLAY: u32 = 0x1008_ff99;
pub const XF86XK_SUBTITLE: u32 = 0x1008_ff9a;
pub const XF86XK_AUDIO_CYCLE_TRACK: u32 = 0x1008_ff9b;
pub const XF86XK_CYCLE_ANGLE: u32 = 0x1008_ff9c;
pub const XF86XK_FRAME_BACK: u32 = 0x1008_ff9d;
pub const XF86XK_FRAME_FORWARD: u32 = 0x1008_ff9e;
pub const XF86XK_TIME: u32 = 0x1008_ff9f;
pub const XF86XK_SELECT: u32 = 0x1008_ffa0;
pub const XF86XK_VIEW: u32 = 0x1008_ffa1;
pub const XF86XK_TOP_MENU: u32 = 0x1008_ffa2;

/// Sorted mapping of X11 special / keypad / XF86 keysyms to VLC keycodes.
///
/// Entries MUST remain in strictly ascending `x11` keysym order so that
/// binary search works.
pub const XCB_KEYSYM_TABLE: &[XcbKeysymEntry] = &[
    XcbKeysymEntry { x11: XK_BACKSPACE, vlc: KEY_BACKSPACE },
    XcbKeysymEntry { x11: XK_TAB, vlc: KEY_TAB },
    XcbKeysymEntry { x11: XK_RETURN, vlc: KEY_ENTER },
    XcbKeysymEntry { x11: XK_PAUSE, vlc: KEY_PAUSE },
    XcbKeysymEntry { x11: XK_ESCAPE, vlc: KEY_ESC },
    XcbKeysymEntry { x11: XK_HOME, vlc: KEY_HOME },
    XcbKeysymEntry { x11: XK_LEFT, vlc: KEY_LEFT },
    XcbKeysymEntry { x11: XK_UP, vlc: KEY_UP },
    XcbKeysymEntry { x11: XK_RIGHT, vlc: KEY_RIGHT },
    XcbKeysymEntry { x11: XK_DOWN, vlc: KEY_DOWN },
    XcbKeysymEntry { x11: XK_PAGE_UP, vlc: KEY_PAGEUP },
    XcbKeysymEntry { x11: XK_PAGE_DOWN, vlc: KEY_PAGEDOWN },
    XcbKeysymEntry { x11: XK_END, vlc: KEY_END },
    XcbKeysymEntry { x11: XK_BEGIN, vlc: KEY_HOME },
    XcbKeysymEntry { x11: XK_PRINT, vlc: KEY_PRINT },
    XcbKeysymEntry { x11: XK_INSERT, vlc: KEY_INSERT },
    XcbKeysymEntry { x11: XK_MENU, vlc: KEY_MENU },
    XcbKeysymEntry { x11: XK_CANCEL, vlc: KEY_BROWSER_STOP },
    // Numeric pad keys
    XcbKeysymEntry { x11: XK_KP_SPACE, vlc: b' ' as u32 },
    XcbKeysymEntry { x11: XK_KP_TAB, vlc: KEY_TAB },
    XcbKeysymEntry { x11: XK_KP_ENTER, vlc: KEY_ENTER },
    XcbKeysymEntry { x11: XK_KP_F1, vlc: KEY_F1 },
    XcbKeysymEntry { x11: XK_KP_F2, vlc: KEY_F2 },
    XcbKeysymEntry { x11: XK_KP_F3, vlc: KEY_F3 },
    XcbKeysymEntry { x11: XK_KP_F4, vlc: KEY_F4 },
    XcbKeysymEntry { x11: XK_KP_HOME, vlc: KEY_HOME },
    XcbKeysymEntry { x11: XK_KP_LEFT, vlc: KEY_LEFT },
    XcbKeysymEntry { x11: XK_KP_UP, vlc: KEY_UP },
    XcbKeysymEntry { x11: XK_KP_RIGHT, vlc: KEY_RIGHT },
    XcbKeysymEntry { x11: XK_KP_DOWN, vlc: KEY_DOWN },
    XcbKeysymEntry { x11: XK_KP_PAGE_UP, vlc: KEY_PAGEUP },
    XcbKeysymEntry { x11: XK_KP_PAGE_DOWN, vlc: KEY_PAGEDOWN },
    XcbKeysymEntry { x11: XK_KP_END, vlc: KEY_END },
    // KP middle (5 without numlock)
    XcbKeysymEntry { x11: XK_KP_BEGIN, vlc: KEY_HOME },
    XcbKeysymEntry { x11: XK_KP_INSERT, vlc: KEY_INSERT },
    XcbKeysymEntry { x11: XK_KP_DELETE, vlc: KEY_DELETE },
    XcbKeysymEntry { x11: XK_KP_MULTIPLY, vlc: b'*' as u32 },
    XcbKeysymEntry { x11: XK_KP_ADD, vlc: b'+' as u32 },
    XcbKeysymEntry { x11: XK_KP_SEPARATOR, vlc: b',' as u32 },
    XcbKeysymEntry { x11: XK_KP_SUBTRACT, vlc: b'-' as u32 },
    // FIXME in upstream: maps XK_KP_Decimal to ','
    XcbKeysymEntry { x11: XK_KP_DECIMAL, vlc: b',' as u32 },
    XcbKeysymEntry { x11: XK_KP_DIVIDE, vlc: b'/' as u32 },
    XcbKeysymEntry { x11: XK_KP_0, vlc: b'0' as u32 },
    XcbKeysymEntry { x11: XK_KP_1, vlc: b'1' as u32 },
    XcbKeysymEntry { x11: XK_KP_2, vlc: b'2' as u32 },
    XcbKeysymEntry { x11: XK_KP_3, vlc: b'3' as u32 },
    XcbKeysymEntry { x11: XK_KP_4, vlc: b'4' as u32 },
    XcbKeysymEntry { x11: XK_KP_5, vlc: b'5' as u32 },
    XcbKeysymEntry { x11: XK_KP_6, vlc: b'6' as u32 },
    XcbKeysymEntry { x11: XK_KP_7, vlc: b'7' as u32 },
    XcbKeysymEntry { x11: XK_KP_8, vlc: b'8' as u32 },
    XcbKeysymEntry { x11: XK_KP_9, vlc: b'9' as u32 },
    XcbKeysymEntry { x11: XK_KP_EQUAL, vlc: b'=' as u32 },
    // Function keys F1..F35 & Delete
    XcbKeysymEntry { x11: XK_F1, vlc: KEY_F1 },
    XcbKeysymEntry { x11: XK_F2, vlc: KEY_F2 },
    XcbKeysymEntry { x11: XK_F3, vlc: KEY_F3 },
    XcbKeysymEntry { x11: XK_F4, vlc: KEY_F4 },
    XcbKeysymEntry { x11: XK_F5, vlc: KEY_F5 },
    XcbKeysymEntry { x11: XK_F6, vlc: KEY_F6 },
    XcbKeysymEntry { x11: XK_F7, vlc: KEY_F7 },
    XcbKeysymEntry { x11: XK_F8, vlc: KEY_F8 },
    XcbKeysymEntry { x11: XK_F9, vlc: KEY_F9 },
    XcbKeysymEntry { x11: XK_F10, vlc: KEY_F10 },
    XcbKeysymEntry { x11: XK_F11, vlc: KEY_F11 },
    XcbKeysymEntry { x11: XK_F12, vlc: KEY_F12 },
    XcbKeysymEntry { x11: XK_F13, vlc: key_f(13) },
    XcbKeysymEntry { x11: XK_F14, vlc: key_f(14) },
    XcbKeysymEntry { x11: XK_F15, vlc: key_f(15) },
    XcbKeysymEntry { x11: XK_F16, vlc: key_f(16) },
    XcbKeysymEntry { x11: XK_F17, vlc: key_f(17) },
    XcbKeysymEntry { x11: XK_F18, vlc: key_f(18) },
    XcbKeysymEntry { x11: XK_F19, vlc: key_f(19) },
    XcbKeysymEntry { x11: XK_F20, vlc: key_f(20) },
    XcbKeysymEntry { x11: XK_F21, vlc: key_f(21) },
    XcbKeysymEntry { x11: XK_F22, vlc: key_f(22) },
    XcbKeysymEntry { x11: XK_F23, vlc: key_f(23) },
    XcbKeysymEntry { x11: XK_F24, vlc: key_f(24) },
    XcbKeysymEntry { x11: XK_F25, vlc: key_f(25) },
    XcbKeysymEntry { x11: XK_F26, vlc: key_f(26) },
    XcbKeysymEntry { x11: XK_F27, vlc: key_f(27) },
    XcbKeysymEntry { x11: XK_F28, vlc: key_f(28) },
    XcbKeysymEntry { x11: XK_F29, vlc: key_f(29) },
    XcbKeysymEntry { x11: XK_F30, vlc: key_f(30) },
    XcbKeysymEntry { x11: XK_F31, vlc: key_f(31) },
    XcbKeysymEntry { x11: XK_F32, vlc: key_f(32) },
    XcbKeysymEntry { x11: XK_F33, vlc: key_f(33) },
    XcbKeysymEntry { x11: XK_F34, vlc: key_f(34) },
    XcbKeysymEntry { x11: XK_F35, vlc: key_f(35) },
    XcbKeysymEntry { x11: XK_DELETE, vlc: KEY_DELETE },
    // XFree86 extensions
    XcbKeysymEntry { x11: XF86XK_MON_BRIGHTNESS_UP, vlc: KEY_BRIGHTNESS_UP },
    XcbKeysymEntry { x11: XF86XK_MON_BRIGHTNESS_DOWN, vlc: KEY_BRIGHTNESS_DOWN },
    XcbKeysymEntry { x11: XF86XK_AUDIO_LOWER_VOLUME, vlc: KEY_VOLUME_DOWN },
    XcbKeysymEntry { x11: XF86XK_AUDIO_MUTE, vlc: KEY_VOLUME_MUTE },
    XcbKeysymEntry { x11: XF86XK_AUDIO_RAISE_VOLUME, vlc: KEY_VOLUME_UP },
    XcbKeysymEntry { x11: XF86XK_AUDIO_PLAY, vlc: KEY_MEDIA_PLAY_PAUSE },
    XcbKeysymEntry { x11: XF86XK_AUDIO_STOP, vlc: KEY_MEDIA_STOP },
    XcbKeysymEntry { x11: XF86XK_AUDIO_PREV, vlc: KEY_MEDIA_PREV_TRACK },
    XcbKeysymEntry { x11: XF86XK_AUDIO_NEXT, vlc: KEY_MEDIA_NEXT_TRACK },
    XcbKeysymEntry { x11: XF86XK_HOME_PAGE, vlc: KEY_BROWSER_HOME },
    XcbKeysymEntry { x11: XF86XK_SEARCH, vlc: KEY_BROWSER_SEARCH },
    XcbKeysymEntry { x11: XF86XK_AUDIO_RECORD, vlc: KEY_MEDIA_RECORD },
    XcbKeysymEntry { x11: XF86XK_BACK, vlc: KEY_BROWSER_BACK },
    XcbKeysymEntry { x11: XF86XK_FORWARD, vlc: KEY_BROWSER_FORWARD },
    XcbKeysymEntry { x11: XF86XK_STOP, vlc: KEY_BROWSER_STOP },
    XcbKeysymEntry { x11: XF86XK_REFRESH, vlc: KEY_BROWSER_REFRESH },
    XcbKeysymEntry { x11: XF86XK_FAVORITES, vlc: KEY_BROWSER_FAVORITES },
    XcbKeysymEntry { x11: XF86XK_AUDIO_PAUSE, vlc: KEY_MEDIA_PLAY_PAUSE },
    XcbKeysymEntry { x11: XF86XK_AUDIO_REWIND, vlc: KEY_MEDIA_REWIND },
    XcbKeysymEntry { x11: XF86XK_RELOAD, vlc: KEY_BROWSER_REFRESH },
    XcbKeysymEntry { x11: XF86XK_ZOOM_IN, vlc: KEY_ZOOM_IN },
    XcbKeysymEntry { x11: XF86XK_ZOOM_OUT, vlc: KEY_ZOOM_OUT },
    XcbKeysymEntry { x11: XF86XK_AUDIO_FORWARD, vlc: KEY_MEDIA_FORWARD },
    XcbKeysymEntry { x11: XF86XK_AUDIO_REPEAT, vlc: KEY_MEDIA_REPEAT },
    XcbKeysymEntry { x11: XF86XK_AUDIO_RANDOM_PLAY, vlc: KEY_MEDIA_SHUFFLE },
    XcbKeysymEntry { x11: XF86XK_SUBTITLE, vlc: KEY_MEDIA_SUBTITLE },
    XcbKeysymEntry { x11: XF86XK_AUDIO_CYCLE_TRACK, vlc: KEY_MEDIA_AUDIO },
    XcbKeysymEntry { x11: XF86XK_CYCLE_ANGLE, vlc: KEY_MEDIA_ANGLE },
    XcbKeysymEntry { x11: XF86XK_FRAME_BACK, vlc: KEY_MEDIA_FRAME_PREV },
    XcbKeysymEntry { x11: XF86XK_FRAME_FORWARD, vlc: KEY_MEDIA_FRAME_NEXT },
    XcbKeysymEntry { x11: XF86XK_TIME, vlc: KEY_MEDIA_TIME },
    XcbKeysymEntry { x11: XF86XK_SELECT, vlc: KEY_MEDIA_SELECT },
    XcbKeysymEntry { x11: XF86XK_VIEW, vlc: KEY_MEDIA_VIEW },
    XcbKeysymEntry { x11: XF86XK_TOP_MENU, vlc: KEY_MEDIA_MENU },
];

/// Returns `true` if `table` has strictly increasing `x11` keysym values.
pub const fn is_strictly_ascending(table: &[XcbKeysymEntry]) -> bool {
    let mut i = 1;
    while i < table.len() {
        if table[i - 1].x11 >= table[i].x11 {
            return false;
        }
        i += 1;
    }
    true
}

/// Binary-search `XCB_KEYSYM_TABLE` for `x11_sym`, returning the mapped VLC keycode.
pub fn lookup_xcb_keysym(x11_sym: u32) -> Option<u32> {
    XCB_KEYSYM_TABLE
        .binary_search_by_key(&x11_sym, |entry| entry.x11)
        .ok()
        .map(|idx| XCB_KEYSYM_TABLE[idx].vlc)
}

/// Binary-search `XCB_KEYSYM_TABLE` for `x11_sym`, returning `KEY_UNSET` when absent.
pub fn lookup_xcb_keysym_or_unset(x11_sym: u32) -> u32 {
    lookup_xcb_keysym(x11_sym).unwrap_or(KEY_UNSET)
}

/// Binary-search `XCB_KEYSYM_TABLE` for `x11_sym`, returning `VlcError::NotFound` when absent.
pub fn lookup_xcb_keysym_checked(x11_sym: u32) -> VlcResult<u32> {
    lookup_xcb_keysym(x11_sym)
        .ok_or_else(|| VlcError::NotFound(format!("unmapped X11 keysym 0x{x11_sym:08x}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_strictly_ordered_for_binary_search() {
        assert_eq!(XCB_KEYSYM_TABLE.len(), 123);
        assert!(is_strictly_ascending(XCB_KEYSYM_TABLE));
    }

    #[test]
    fn lookup_standard_keypad_and_function_keys() {
        assert_eq!(lookup_xcb_keysym(XK_BACKSPACE), Some(KEY_BACKSPACE));
        assert_eq!(lookup_xcb_keysym(XK_RETURN), Some(KEY_ENTER));
        assert_eq!(lookup_xcb_keysym(XK_BEGIN), Some(KEY_HOME));
        assert_eq!(lookup_xcb_keysym(XK_CANCEL), Some(KEY_BROWSER_STOP));

        assert_eq!(lookup_xcb_keysym(XK_KP_SPACE), Some(b' ' as u32));
        assert_eq!(lookup_xcb_keysym(XK_KP_DECIMAL), Some(b',' as u32));
        assert_eq!(lookup_xcb_keysym(XK_KP_0), Some(b'0' as u32));
        assert_eq!(lookup_xcb_keysym(XK_KP_9), Some(b'9' as u32));
        assert_eq!(lookup_xcb_keysym(XK_KP_EQUAL), Some(b'=' as u32));

        assert_eq!(lookup_xcb_keysym(XK_F1), Some(KEY_F1));
        assert_eq!(lookup_xcb_keysym(XK_F13), Some(key_f(13)));
        assert_eq!(lookup_xcb_keysym(XK_F35), Some(key_f(35)));
        assert_eq!(lookup_xcb_keysym(XK_DELETE), Some(KEY_DELETE));
    }

    #[test]
    fn lookup_xf86_media_and_browser_keys() {
        assert_eq!(lookup_xcb_keysym(XF86XK_MON_BRIGHTNESS_UP), Some(KEY_BRIGHTNESS_UP));
        assert_eq!(lookup_xcb_keysym(XF86XK_AUDIO_MUTE), Some(KEY_VOLUME_MUTE));
        assert_eq!(lookup_xcb_keysym(XF86XK_AUDIO_PLAY), Some(KEY_MEDIA_PLAY_PAUSE));
        assert_eq!(lookup_xcb_keysym(XF86XK_AUDIO_PAUSE), Some(KEY_MEDIA_PLAY_PAUSE));
        assert_eq!(lookup_xcb_keysym(XF86XK_RELOAD), Some(KEY_BROWSER_REFRESH));
        assert_eq!(lookup_xcb_keysym(XF86XK_TOP_MENU), Some(KEY_MEDIA_MENU));
    }

    #[test]
    fn lookup_missing_keysym_returns_none_unset_and_err() {
        assert_eq!(lookup_xcb_keysym(0x0020), None);
        assert_eq!(lookup_xcb_keysym_or_unset(0x0100_0100), KEY_UNSET);
        assert!(matches!(
            lookup_xcb_keysym_checked(0xffff_ffff),
            Err(VlcError::NotFound(_))
        ));
    }
}
