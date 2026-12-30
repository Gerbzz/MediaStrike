//! Pure-Rust port of `videolan/vlc` `modules/control/globalhotkeys/xcb.c`.
//!
//! Upstream provenance:
//! - Source: `modules/control/globalhotkeys/xcb.c` (and included `modules/video_output/xcb/xcb_keysym.h`,
//!   `include/vlc_actions.h`)
//! - Copyright (C) 2009 the VideoLAN team (Laurent Aimar)
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later` for `vlc_actions.h`).
//!
//! Provides X11/XCB global hotkey mapping, modifier resolution, key grabbing, and
//! key-press event dispatching into VLC's `"global-key-pressed"` interface variable.

#![allow(dead_code)]

use std::collections::HashMap;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

// ============================================================================
// Module Descriptor Metadata (`vlc_module_begin` / `AutoRun`)
// ============================================================================

pub const MODULE_SHORTNAME: &str = "Global Hotkeys";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INTERFACE_HOTKEYS";
pub const MODULE_DESCRIPTION: &str = "Global Hotkeys interface";
pub const MODULE_CAPABILITY: &str = "interface";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "globalhotkeys";
pub const AUTORUN_CAPABILITY: &str = "autorun";
pub const AUTORUN_SCORE: i32 = 10;
pub const THREAD_NAME: &str = "vlc-hotkeys-xcb";
pub const GLOBAL_KEY_PRESSED_VAR: &str = "global-key-pressed";

// ============================================================================
// XCB & X11 Keysym / Modifier Constants
// ============================================================================

pub type XcbKeycode = u8;
pub type XcbKeysym = u32;
pub type XcbWindow = u32;

pub const XCB_NO_SYMBOL: XcbKeycode = 0;
pub const XCB_GRAB_MODE_ASYNC: u8 = 1;
pub const XCB_KEY_PRESS: u8 = 2;

pub const XCB_MOD_MASK_SHIFT: u32 = 1 << 0;
pub const XCB_MOD_MASK_LOCK: u32 = 1 << 1;
pub const XCB_MOD_MASK_CONTROL: u32 = 1 << 2;
pub const XCB_MOD_MASK_1: u32 = 1 << 3;
pub const XCB_MOD_MASK_2: u32 = 1 << 4;
pub const XCB_MOD_MASK_3: u32 = 1 << 5;
pub const XCB_MOD_MASK_4: u32 = 1 << 6;
pub const XCB_MOD_MASK_5: u32 = 1 << 7;

/// Modifier mask table matching `pi_mask[8]` in `GetModifier()`.
pub const XCB_MODIFIER_MASKS: [u32; 8] = [
    XCB_MOD_MASK_SHIFT,
    XCB_MOD_MASK_LOCK,
    XCB_MOD_MASK_CONTROL,
    XCB_MOD_MASK_1,
    XCB_MOD_MASK_2,
    XCB_MOD_MASK_3,
    XCB_MOD_MASK_4,
    XCB_MOD_MASK_5,
];

// X11 keysyms (`<X11/keysymdef.h>`)
pub const XK_BACKSPACE: XcbKeysym = 0xff08;
pub const XK_TAB: XcbKeysym = 0xff09;
pub const XK_RETURN: XcbKeysym = 0xff0d;
pub const XK_PAUSE: XcbKeysym = 0xff13;
pub const XK_SCROLL_LOCK: XcbKeysym = 0xff14;
pub const XK_ESCAPE: XcbKeysym = 0xff1b;
pub const XK_HOME: XcbKeysym = 0xff50;
pub const XK_LEFT: XcbKeysym = 0xff51;
pub const XK_UP: XcbKeysym = 0xff52;
pub const XK_RIGHT: XcbKeysym = 0xff53;
pub const XK_DOWN: XcbKeysym = 0xff54;
pub const XK_PAGE_UP: XcbKeysym = 0xff55;
pub const XK_PAGE_DOWN: XcbKeysym = 0xff56;
pub const XK_END: XcbKeysym = 0xff57;
pub const XK_BEGIN: XcbKeysym = 0xff58;
pub const XK_PRINT: XcbKeysym = 0xff61;
pub const XK_INSERT: XcbKeysym = 0xff63;
pub const XK_MENU: XcbKeysym = 0xff67;
pub const XK_CANCEL: XcbKeysym = 0xff69;
pub const XK_NUM_LOCK: XcbKeysym = 0xff7f;
pub const XK_KP_SPACE: XcbKeysym = 0xff80;
pub const XK_KP_TAB: XcbKeysym = 0xff89;
pub const XK_KP_ENTER: XcbKeysym = 0xff8d;
pub const XK_KP_F1: XcbKeysym = 0xff91;
pub const XK_KP_F2: XcbKeysym = 0xff92;
pub const XK_KP_F3: XcbKeysym = 0xff93;
pub const XK_KP_F4: XcbKeysym = 0xff94;
pub const XK_KP_HOME: XcbKeysym = 0xff95;
pub const XK_KP_LEFT: XcbKeysym = 0xff96;
pub const XK_KP_UP: XcbKeysym = 0xff97;
pub const XK_KP_RIGHT: XcbKeysym = 0xff98;
pub const XK_KP_DOWN: XcbKeysym = 0xff99;
pub const XK_KP_PAGE_UP: XcbKeysym = 0xff9a;
pub const XK_KP_PAGE_DOWN: XcbKeysym = 0xff9b;
pub const XK_KP_END: XcbKeysym = 0xff9c;
pub const XK_KP_BEGIN: XcbKeysym = 0xff9d;
pub const XK_KP_INSERT: XcbKeysym = 0xff9e;
pub const XK_KP_DELETE: XcbKeysym = 0xff9f;
pub const XK_KP_MULTIPLY: XcbKeysym = 0xffaa;
pub const XK_KP_ADD: XcbKeysym = 0xffab;
pub const XK_KP_SEPARATOR: XcbKeysym = 0xffac;
pub const XK_KP_SUBTRACT: XcbKeysym = 0xffad;
pub const XK_KP_DECIMAL: XcbKeysym = 0xffae;
pub const XK_KP_DIVIDE: XcbKeysym = 0xffaf;
pub const XK_KP_0: XcbKeysym = 0xffb0;
pub const XK_KP_1: XcbKeysym = 0xffb1;
pub const XK_KP_2: XcbKeysym = 0xffb2;
pub const XK_KP_3: XcbKeysym = 0xffb3;
pub const XK_KP_4: XcbKeysym = 0xffb4;
pub const XK_KP_5: XcbKeysym = 0xffb5;
pub const XK_KP_6: XcbKeysym = 0xffb6;
pub const XK_KP_7: XcbKeysym = 0xffb7;
pub const XK_KP_8: XcbKeysym = 0xffb8;
pub const XK_KP_9: XcbKeysym = 0xffb9;
pub const XK_KP_EQUAL: XcbKeysym = 0xffbd;
pub const XK_F1: XcbKeysym = 0xffbe;
pub const XK_F2: XcbKeysym = 0xffbf;
pub const XK_F3: XcbKeysym = 0xffc0;
pub const XK_F4: XcbKeysym = 0xffc1;
pub const XK_F5: XcbKeysym = 0xffc2;
pub const XK_F6: XcbKeysym = 0xffc3;
pub const XK_F7: XcbKeysym = 0xffc4;
pub const XK_F8: XcbKeysym = 0xffc5;
pub const XK_F9: XcbKeysym = 0xffc6;
pub const XK_F10: XcbKeysym = 0xffc7;
pub const XK_F11: XcbKeysym = 0xffc8;
pub const XK_F12: XcbKeysym = 0xffc9;
pub const XK_F13: XcbKeysym = 0xffca;
pub const XK_F14: XcbKeysym = 0xffcb;
pub const XK_F15: XcbKeysym = 0xffcc;
pub const XK_F16: XcbKeysym = 0xffcd;
pub const XK_F17: XcbKeysym = 0xffce;
pub const XK_F18: XcbKeysym = 0xffcf;
pub const XK_F19: XcbKeysym = 0xffd0;
pub const XK_F20: XcbKeysym = 0xffd1;
pub const XK_F21: XcbKeysym = 0xffd2;
pub const XK_F22: XcbKeysym = 0xffd3;
pub const XK_F23: XcbKeysym = 0xffd4;
pub const XK_F24: XcbKeysym = 0xffd5;
pub const XK_F25: XcbKeysym = 0xffd6;
pub const XK_F26: XcbKeysym = 0xffd7;
pub const XK_F27: XcbKeysym = 0xffd8;
pub const XK_F28: XcbKeysym = 0xffd9;
pub const XK_F29: XcbKeysym = 0xffda;
pub const XK_F30: XcbKeysym = 0xffdb;
pub const XK_F31: XcbKeysym = 0xffdc;
pub const XK_F32: XcbKeysym = 0xffdd;
pub const XK_F33: XcbKeysym = 0xffde;
pub const XK_F34: XcbKeysym = 0xffdf;
pub const XK_F35: XcbKeysym = 0xffe0;
pub const XK_SHIFT_L: XcbKeysym = 0xffe1;
pub const XK_SHIFT_R: XcbKeysym = 0xffe2;
pub const XK_CONTROL_L: XcbKeysym = 0xffe3;
pub const XK_CONTROL_R: XcbKeysym = 0xffe4;
pub const XK_CAPS_LOCK: XcbKeysym = 0xffe5;
pub const XK_META_L: XcbKeysym = 0xffe7;
pub const XK_META_R: XcbKeysym = 0xffe8;
pub const XK_ALT_L: XcbKeysym = 0xffe9;
pub const XK_ALT_R: XcbKeysym = 0xffea;
pub const XK_SUPER_L: XcbKeysym = 0xffeb;
pub const XK_SUPER_R: XcbKeysym = 0xffec;
pub const XK_DELETE: XcbKeysym = 0xffff;
pub const XK_VOID_SYMBOL: XcbKeysym = 0x00ff_ffff;

// XFree86 keysyms (`<X11/XF86keysym.h>`)
pub const XF86XK_MON_BRIGHTNESS_UP: XcbKeysym = 0x1008_ff02;
pub const XF86XK_MON_BRIGHTNESS_DOWN: XcbKeysym = 0x1008_ff03;
pub const XF86XK_AUDIO_LOWER_VOLUME: XcbKeysym = 0x1008_ff11;
pub const XF86XK_AUDIO_MUTE: XcbKeysym = 0x1008_ff12;
pub const XF86XK_AUDIO_RAISE_VOLUME: XcbKeysym = 0x1008_ff13;
pub const XF86XK_AUDIO_PLAY: XcbKeysym = 0x1008_ff14;
pub const XF86XK_AUDIO_STOP: XcbKeysym = 0x1008_ff15;
pub const XF86XK_AUDIO_PREV: XcbKeysym = 0x1008_ff16;
pub const XF86XK_AUDIO_NEXT: XcbKeysym = 0x1008_ff17;
pub const XF86XK_HOME_PAGE: XcbKeysym = 0x1008_ff18;
pub const XF86XK_SEARCH: XcbKeysym = 0x1008_ff1b;
pub const XF86XK_AUDIO_RECORD: XcbKeysym = 0x1008_ff1c;
pub const XF86XK_BACK: XcbKeysym = 0x1008_ff26;
pub const XF86XK_FORWARD: XcbKeysym = 0x1008_ff27;
pub const XF86XK_STOP: XcbKeysym = 0x1008_ff28;
pub const XF86XK_REFRESH: XcbKeysym = 0x1008_ff29;
pub const XF86XK_FAVORITES: XcbKeysym = 0x1008_ff30;
pub const XF86XK_AUDIO_PAUSE: XcbKeysym = 0x1008_ff31;
pub const XF86XK_AUDIO_REWIND: XcbKeysym = 0x1008_ff3e;
pub const XF86XK_RELOAD: XcbKeysym = 0x1008_ff73;
pub const XF86XK_ZOOM_IN: XcbKeysym = 0x1008_ff8b;
pub const XF86XK_ZOOM_OUT: XcbKeysym = 0x1008_ff8c;
pub const XF86XK_AUDIO_FORWARD: XcbKeysym = 0x1008_ff97;
pub const XF86XK_AUDIO_REPEAT: XcbKeysym = 0x1008_ff98;
pub const XF86XK_AUDIO_RANDOM_PLAY: XcbKeysym = 0x1008_ff99;
pub const XF86XK_SUBTITLE: XcbKeysym = 0x1008_ff9a;
pub const XF86XK_AUDIO_CYCLE_TRACK: XcbKeysym = 0x1008_ff9b;
pub const XF86XK_CYCLE_ANGLE: XcbKeysym = 0x1008_ff9c;
pub const XF86XK_FRAME_BACK: XcbKeysym = 0x1008_ff9d;
pub const XF86XK_FRAME_FORWARD: XcbKeysym = 0x1008_ff9e;
pub const XF86XK_TIME: XcbKeysym = 0x1008_ff9f;
pub const XF86XK_SELECT: XcbKeysym = 0x1008_ffa0;
pub const XF86XK_VIEW: XcbKeysym = 0x1008_ffa1;
pub const XF86XK_TOP_MENU: XcbKeysym = 0x1008_ffa2;

// ============================================================================
// VLC Action Key Constants (`include/vlc_actions.h`)
// ============================================================================

pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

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

/// Mapping entry from X11 keysym to VLC keycode (`x11keys_to_vlckeys` in `xcb.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct X11ToVlcKey {
    pub x11: XcbKeysym,
    pub vlc: u32,
}

/// Complete X11-to-VLC keysym lookup table (`modules/video_output/xcb/xcb_keysym.h`),
/// kept in ascending `x11` keysym order.
pub const X11KEYS_TO_VLCKEYS: &[X11ToVlcKey] = &[
    X11ToVlcKey { x11: XK_BACKSPACE, vlc: KEY_BACKSPACE },
    X11ToVlcKey { x11: XK_TAB, vlc: KEY_TAB },
    X11ToVlcKey { x11: XK_RETURN, vlc: KEY_ENTER },
    X11ToVlcKey { x11: XK_PAUSE, vlc: KEY_PAUSE },
    X11ToVlcKey { x11: XK_ESCAPE, vlc: KEY_ESC },
    X11ToVlcKey { x11: XK_HOME, vlc: KEY_HOME },
    X11ToVlcKey { x11: XK_LEFT, vlc: KEY_LEFT },
    X11ToVlcKey { x11: XK_UP, vlc: KEY_UP },
    X11ToVlcKey { x11: XK_RIGHT, vlc: KEY_RIGHT },
    X11ToVlcKey { x11: XK_DOWN, vlc: KEY_DOWN },
    X11ToVlcKey { x11: XK_PAGE_UP, vlc: KEY_PAGEUP },
    X11ToVlcKey { x11: XK_PAGE_DOWN, vlc: KEY_PAGEDOWN },
    X11ToVlcKey { x11: XK_END, vlc: KEY_END },
    X11ToVlcKey { x11: XK_BEGIN, vlc: KEY_HOME },
    X11ToVlcKey { x11: XK_PRINT, vlc: KEY_PRINT },
    X11ToVlcKey { x11: XK_INSERT, vlc: KEY_INSERT },
    X11ToVlcKey { x11: XK_MENU, vlc: KEY_MENU },
    X11ToVlcKey { x11: XK_CANCEL, vlc: KEY_BROWSER_STOP },
    // Numeric pad keys
    X11ToVlcKey { x11: XK_KP_SPACE, vlc: b' ' as u32 },
    X11ToVlcKey { x11: XK_KP_TAB, vlc: KEY_TAB },
    X11ToVlcKey { x11: XK_KP_ENTER, vlc: KEY_ENTER },
    X11ToVlcKey { x11: XK_KP_F1, vlc: KEY_F1 },
    X11ToVlcKey { x11: XK_KP_F2, vlc: KEY_F2 },
    X11ToVlcKey { x11: XK_KP_F3, vlc: KEY_F3 },
    X11ToVlcKey { x11: XK_KP_F4, vlc: KEY_F4 },
    X11ToVlcKey { x11: XK_KP_HOME, vlc: KEY_HOME },
    X11ToVlcKey { x11: XK_KP_LEFT, vlc: KEY_LEFT },
    X11ToVlcKey { x11: XK_KP_UP, vlc: KEY_UP },
    X11ToVlcKey { x11: XK_KP_RIGHT, vlc: KEY_RIGHT },
    X11ToVlcKey { x11: XK_KP_DOWN, vlc: KEY_DOWN },
    X11ToVlcKey { x11: XK_KP_PAGE_UP, vlc: KEY_PAGEUP },
    X11ToVlcKey { x11: XK_KP_PAGE_DOWN, vlc: KEY_PAGEDOWN },
    X11ToVlcKey { x11: XK_KP_END, vlc: KEY_END },
    X11ToVlcKey { x11: XK_KP_BEGIN, vlc: KEY_HOME },
    X11ToVlcKey { x11: XK_KP_INSERT, vlc: KEY_INSERT },
    X11ToVlcKey { x11: XK_KP_DELETE, vlc: KEY_DELETE },
    X11ToVlcKey { x11: XK_KP_MULTIPLY, vlc: b'*' as u32 },
    X11ToVlcKey { x11: XK_KP_ADD, vlc: b'+' as u32 },
    X11ToVlcKey { x11: XK_KP_SEPARATOR, vlc: b',' as u32 },
    X11ToVlcKey { x11: XK_KP_SUBTRACT, vlc: b'-' as u32 },
    X11ToVlcKey { x11: XK_KP_DECIMAL, vlc: b',' as u32 },
    X11ToVlcKey { x11: XK_KP_DIVIDE, vlc: b'/' as u32 },
    X11ToVlcKey { x11: XK_KP_0, vlc: b'0' as u32 },
    X11ToVlcKey { x11: XK_KP_1, vlc: b'1' as u32 },
    X11ToVlcKey { x11: XK_KP_2, vlc: b'2' as u32 },
    X11ToVlcKey { x11: XK_KP_3, vlc: b'3' as u32 },
    X11ToVlcKey { x11: XK_KP_4, vlc: b'4' as u32 },
    X11ToVlcKey { x11: XK_KP_5, vlc: b'5' as u32 },
    X11ToVlcKey { x11: XK_KP_6, vlc: b'6' as u32 },
    X11ToVlcKey { x11: XK_KP_7, vlc: b'7' as u32 },
    X11ToVlcKey { x11: XK_KP_8, vlc: b'8' as u32 },
    X11ToVlcKey { x11: XK_KP_9, vlc: b'9' as u32 },
    X11ToVlcKey { x11: XK_KP_EQUAL, vlc: b'=' as u32 },
    X11ToVlcKey { x11: XK_F1, vlc: KEY_F1 },
    X11ToVlcKey { x11: XK_F2, vlc: KEY_F2 },
    X11ToVlcKey { x11: XK_F3, vlc: KEY_F3 },
    X11ToVlcKey { x11: XK_F4, vlc: KEY_F4 },
    X11ToVlcKey { x11: XK_F5, vlc: KEY_F5 },
    X11ToVlcKey { x11: XK_F6, vlc: KEY_F6 },
    X11ToVlcKey { x11: XK_F7, vlc: KEY_F7 },
    X11ToVlcKey { x11: XK_F8, vlc: KEY_F8 },
    X11ToVlcKey { x11: XK_F9, vlc: KEY_F9 },
    X11ToVlcKey { x11: XK_F10, vlc: KEY_F10 },
    X11ToVlcKey { x11: XK_F11, vlc: KEY_F11 },
    X11ToVlcKey { x11: XK_F12, vlc: KEY_F12 },
    X11ToVlcKey { x11: XK_F13, vlc: key_f(13) },
    X11ToVlcKey { x11: XK_F14, vlc: key_f(14) },
    X11ToVlcKey { x11: XK_F15, vlc: key_f(15) },
    X11ToVlcKey { x11: XK_F16, vlc: key_f(16) },
    X11ToVlcKey { x11: XK_F17, vlc: key_f(17) },
    X11ToVlcKey { x11: XK_F18, vlc: key_f(18) },
    X11ToVlcKey { x11: XK_F19, vlc: key_f(19) },
    X11ToVlcKey { x11: XK_F20, vlc: key_f(20) },
    X11ToVlcKey { x11: XK_F21, vlc: key_f(21) },
    X11ToVlcKey { x11: XK_F22, vlc: key_f(22) },
    X11ToVlcKey { x11: XK_F23, vlc: key_f(23) },
    X11ToVlcKey { x11: XK_F24, vlc: key_f(24) },
    X11ToVlcKey { x11: XK_F25, vlc: key_f(25) },
    X11ToVlcKey { x11: XK_F26, vlc: key_f(26) },
    X11ToVlcKey { x11: XK_F27, vlc: key_f(27) },
    X11ToVlcKey { x11: XK_F28, vlc: key_f(28) },
    X11ToVlcKey { x11: XK_F29, vlc: key_f(29) },
    X11ToVlcKey { x11: XK_F30, vlc: key_f(30) },
    X11ToVlcKey { x11: XK_F31, vlc: key_f(31) },
    X11ToVlcKey { x11: XK_F32, vlc: key_f(32) },
    X11ToVlcKey { x11: XK_F33, vlc: key_f(33) },
    X11ToVlcKey { x11: XK_F34, vlc: key_f(34) },
    X11ToVlcKey { x11: XK_F35, vlc: key_f(35) },
    X11ToVlcKey { x11: XK_DELETE, vlc: KEY_DELETE },
    // XFree86 extensions
    X11ToVlcKey { x11: XF86XK_MON_BRIGHTNESS_UP, vlc: KEY_BRIGHTNESS_UP },
    X11ToVlcKey { x11: XF86XK_MON_BRIGHTNESS_DOWN, vlc: KEY_BRIGHTNESS_DOWN },
    X11ToVlcKey { x11: XF86XK_AUDIO_LOWER_VOLUME, vlc: KEY_VOLUME_DOWN },
    X11ToVlcKey { x11: XF86XK_AUDIO_MUTE, vlc: KEY_VOLUME_MUTE },
    X11ToVlcKey { x11: XF86XK_AUDIO_RAISE_VOLUME, vlc: KEY_VOLUME_UP },
    X11ToVlcKey { x11: XF86XK_AUDIO_PLAY, vlc: KEY_MEDIA_PLAY_PAUSE },
    X11ToVlcKey { x11: XF86XK_AUDIO_STOP, vlc: KEY_MEDIA_STOP },
    X11ToVlcKey { x11: XF86XK_AUDIO_PREV, vlc: KEY_MEDIA_PREV_TRACK },
    X11ToVlcKey { x11: XF86XK_AUDIO_NEXT, vlc: KEY_MEDIA_NEXT_TRACK },
    X11ToVlcKey { x11: XF86XK_HOME_PAGE, vlc: KEY_BROWSER_HOME },
    X11ToVlcKey { x11: XF86XK_SEARCH, vlc: KEY_BROWSER_SEARCH },
    X11ToVlcKey { x11: XF86XK_AUDIO_RECORD, vlc: KEY_MEDIA_RECORD },
    X11ToVlcKey { x11: XF86XK_BACK, vlc: KEY_BROWSER_BACK },
    X11ToVlcKey { x11: XF86XK_FORWARD, vlc: KEY_BROWSER_FORWARD },
    X11ToVlcKey { x11: XF86XK_STOP, vlc: KEY_BROWSER_STOP },
    X11ToVlcKey { x11: XF86XK_REFRESH, vlc: KEY_BROWSER_REFRESH },
    X11ToVlcKey { x11: XF86XK_FAVORITES, vlc: KEY_BROWSER_FAVORITES },
    X11ToVlcKey { x11: XF86XK_AUDIO_PAUSE, vlc: KEY_MEDIA_PLAY_PAUSE },
    X11ToVlcKey { x11: XF86XK_AUDIO_REWIND, vlc: KEY_MEDIA_REWIND },
    X11ToVlcKey { x11: XF86XK_RELOAD, vlc: KEY_BROWSER_REFRESH },
    X11ToVlcKey { x11: XF86XK_ZOOM_IN, vlc: KEY_ZOOM_IN },
    X11ToVlcKey { x11: XF86XK_ZOOM_OUT, vlc: KEY_ZOOM_OUT },
    X11ToVlcKey { x11: XF86XK_AUDIO_FORWARD, vlc: KEY_MEDIA_FORWARD },
    X11ToVlcKey { x11: XF86XK_AUDIO_REPEAT, vlc: KEY_MEDIA_REPEAT },
    X11ToVlcKey { x11: XF86XK_AUDIO_RANDOM_PLAY, vlc: KEY_MEDIA_SHUFFLE },
    X11ToVlcKey { x11: XF86XK_SUBTITLE, vlc: KEY_MEDIA_SUBTITLE },
    X11ToVlcKey { x11: XF86XK_AUDIO_CYCLE_TRACK, vlc: KEY_MEDIA_AUDIO },
    X11ToVlcKey { x11: XF86XK_CYCLE_ANGLE, vlc: KEY_MEDIA_ANGLE },
    X11ToVlcKey { x11: XF86XK_FRAME_BACK, vlc: KEY_MEDIA_FRAME_PREV },
    X11ToVlcKey { x11: XF86XK_FRAME_FORWARD, vlc: KEY_MEDIA_FRAME_NEXT },
    X11ToVlcKey { x11: XF86XK_TIME, vlc: KEY_MEDIA_TIME },
    X11ToVlcKey { x11: XF86XK_SELECT, vlc: KEY_MEDIA_SELECT },
    X11ToVlcKey { x11: XF86XK_VIEW, vlc: KEY_MEDIA_VIEW },
    X11ToVlcKey { x11: XF86XK_TOP_MENU, vlc: KEY_MEDIA_MENU },
];

/// Ignored lock modifiers iterated in `Mapping()` (`p_x11_modifier_ignored`).
pub const IGNORED_MODIFIER_KEYSYMS: [XcbKeysym; 4] =
    [0, XK_NUM_LOCK, XK_SCROLL_LOCK, XK_CAPS_LOCK];

// ============================================================================
// Core Data Structures & Traits
// ============================================================================

/// Screen descriptor returned by `xcb_setup_roots_iterator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XcbScreen {
    pub root: XcbWindow,
}

/// X11 setup information returned by `xcb_get_setup`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbSetup {
    pub screens: Vec<XcbScreen>,
    pub default_screen: usize,
}

/// X11 modifier-to-keycode mapping (`xcb_get_modifier_mapping_reply_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbModifierMapping {
    pub keycodes_per_modifier: usize,
    pub keycodes: Vec<XcbKeycode>,
}

/// Raw XCB event (`xcb_generic_event_t` / `xcb_key_press_event_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XcbRawEvent {
    pub response_type: u8,
    pub detail: XcbKeycode,
    pub state: u16,
}

/// Recorded `xcb_grab_key` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrabKeyRequest {
    pub owner_events: bool,
    pub grab_window: XcbWindow,
    pub modifiers: u16,
    pub key: XcbKeycode,
    pub pointer_mode: u8,
    pub keyboard_mode: u8,
}

/// Hotkey mapping entry (`hotkey_mapping_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyMapping {
    pub keys: Vec<XcbKeycode>,
    pub modifier: u32,
    pub vlc_key: u32,
}

/// Safe pure-Rust abstraction over an XCB connection and key-symbol table.
pub trait XcbBackend {
    /// Connects to the X11 server (`xcb_connect`) and resolves setup (`xcb_get_setup`).
    fn connect(&mut self) -> VlcResult<XcbSetup>;

    /// Allocates/initializes key symbols (`xcb_key_symbols_alloc`).
    fn alloc_key_symbols(&mut self) -> VlcResult<()>;

    /// Queries the active modifier mapping (`xcb_get_modifier_mapping`).
    fn get_modifier_mapping(&self) -> Option<XcbModifierMapping>;

    /// Resolves keycodes for an X11 keysym (`xcb_key_symbols_get_keycode`).
    /// Implementations may omit trailing `XCB_NO_SYMBOL` or include it; callers stop at `XCB_NO_SYMBOL`.
    fn key_symbols_get_keycode(&self, sym: XcbKeysym) -> Option<Vec<XcbKeycode>>;

    /// Issues `xcb_grab_key`.
    fn grab_key(
        &mut self,
        owner_events: bool,
        grab_window: XcbWindow,
        modifiers: u16,
        key: XcbKeycode,
        pointer_mode: u8,
        keyboard_mode: u8,
    );

    /// Flushes queued XCB requests (`xcb_flush`).
    fn flush(&mut self);

    /// Non-blocking poll for the next X11 event (`xcb_poll_for_event`).
    fn poll_for_event(&mut self) -> Option<XcbRawEvent>;

    /// Waits up to `timeout` for readable X11 events (`poll()` on `xcb_get_file_descriptor`),
    /// returning `Ok(true)` if events may be available or `Ok(false)` on timeout/cancellation.
    fn wait_for_events(&mut self, timeout: Duration, cancel: &AtomicBool) -> VlcResult<bool>;

    /// Releases key symbols and disconnects (`xcb_key_symbols_free` + `xcb_disconnect`).
    fn disconnect(&mut self);
}

/// Host callbacks corresponding to `vlc_actions_*` and `var_SetInteger` in VLC core.
pub trait HotkeyHost {
    /// Returns all action key names (`vlc_actions_get_key_names`).
    fn key_names(&self) -> Vec<String>;

    /// Returns configured VLC keycodes for an action (`vlc_actions_get_keycodes(..., global, ...)`).
    fn keycodes(&self, key_name: &str, global: bool) -> Vec<u32>;

    /// Sets `"global-key-pressed"` on the root VLC instance (`var_SetInteger`).
    fn set_global_key_pressed(&mut self, vlc_key: u32);
}

// ============================================================================
// Ported Functions (`GetModifier`, `GetX11Modifier`, `GetX11Key`, `Mapping`,
// `Register`, `Open`, `Close`, `Thread`)
// ============================================================================

/// Ports `GetX11Key(unsigned i_vlc)` from `modules/control/globalhotkeys/xcb.c`.
pub fn get_x11_key(vlc_key: u32) -> XcbKeysym {
    // X11 and VLC use ASCII for printable ASCII characters (32..=127).
    if (32..=127).contains(&vlc_key) {
        return vlc_key;
    }

    for entry in X11KEYS_TO_VLCKEYS {
        if entry.vlc == vlc_key {
            return entry.x11;
        }
    }

    XK_VOID_SYMBOL
}

/// Ports `GetModifier()` from `modules/control/globalhotkeys/xcb.c`.
pub fn get_modifier<B: XcbBackend + ?Sized>(backend: &B, sym: XcbKeysym) -> u32 {
    if sym == 0 {
        return 0; // no modifier
    }

    let Some(mod_map) = backend.get_modifier_mapping() else {
        return 0;
    };

    let Some(keys) = backend.key_symbols_get_keycode(sym) else {
        return 0;
    };

    let has_valid_key = keys.iter().copied().take_while(|&k| k != XCB_NO_SYMBOL).any(|k| k != 0);
    if !has_valid_key {
        return 0;
    }

    let kpm = mod_map.keycodes_per_modifier;
    if kpm == 0 {
        return 0;
    }

    for (i, &mask) in XCB_MODIFIER_MASKS.iter().enumerate() {
        for j in 0..kpm {
            let Some(&map_kc) = mod_map.keycodes.get(i * kpm + j) else {
                continue;
            };
            if keys
                .iter()
                .copied()
                .take_while(|&k| k != XCB_NO_SYMBOL)
                .any(|k| k == map_kc)
            {
                return mask;
            }
        }
    }

    0
}

/// Ports `GetX11Modifier()` from `modules/control/globalhotkeys/xcb.c`.
pub fn get_x11_modifier<B: XcbBackend + ?Sized>(backend: &B, vlc_mod: u32) -> u32 {
    let mut mask = 0;

    if (vlc_mod & KEY_MODIFIER_ALT) != 0 {
        mask |= get_modifier(backend, XK_ALT_L) | get_modifier(backend, XK_ALT_R);
    }
    if (vlc_mod & KEY_MODIFIER_SHIFT) != 0 {
        mask |= get_modifier(backend, XK_SHIFT_L) | get_modifier(backend, XK_SHIFT_R);
    }
    if (vlc_mod & KEY_MODIFIER_CTRL) != 0 {
        mask |= get_modifier(backend, XK_CONTROL_L) | get_modifier(backend, XK_CONTROL_R);
    }
    if (vlc_mod & KEY_MODIFIER_META) != 0 {
        mask |= get_modifier(backend, XK_META_L)
            | get_modifier(backend, XK_META_R)
            | get_modifier(backend, XK_SUPER_L)
            | get_modifier(backend, XK_SUPER_R);
    }

    mask
}

/// Active global-hotkeys XCB state (`intf_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalHotkeysXcb {
    pub root: XcbWindow,
    pub mappings: Vec<HotkeyMapping>,
}

impl GlobalHotkeysXcb {
    /// Ports `Mapping()` from `modules/control/globalhotkeys/xcb.c`.
    /// Returns `(active, mappings)` where `active` is `true` if at least one mapping was built.
    pub fn build_mappings<B: XcbBackend + ?Sized, H: HotkeyHost + ?Sized>(
        backend: &B,
        host: &H,
    ) -> (bool, Vec<HotkeyMapping>) {
        let mut active = false;
        let mut mappings = Vec::new();

        for name in host.key_names() {
            let vlc_keys = host.keycodes(&name, true);
            for vlc_key in vlc_keys {
                let modifier = get_x11_modifier(backend, vlc_key & KEY_MODIFIER);
                let base_sym = get_x11_key(vlc_key & !KEY_MODIFIER);

                for (j, &ignored_sym) in IGNORED_MODIFIER_KEYSYMS.iter().enumerate() {
                    let ignored = get_modifier(backend, ignored_sym);
                    if j != 0 && ignored == 0 {
                        continue;
                    }

                    let Some(raw_keycodes) = backend.key_symbols_get_keycode(base_sym) else {
                        break;
                    };

                    let keys: Vec<XcbKeycode> = raw_keycodes
                        .into_iter()
                        .take_while(|&k| k != XCB_NO_SYMBOL)
                        .collect();

                    mappings.push(HotkeyMapping {
                        keys,
                        modifier: modifier | ignored,
                        vlc_key,
                    });
                    active = true;
                }
            }
        }

        (active, mappings)
    }

    /// Ports `Register()` from `modules/control/globalhotkeys/xcb.c`.
    pub fn register<B: XcbBackend + ?Sized>(&self, backend: &mut B) {
        for mapping in &self.mappings {
            for &keycode in &mapping.keys {
                if keycode == XCB_NO_SYMBOL {
                    break;
                }
                backend.grab_key(
                    true,
                    self.root,
                    mapping.modifier as u16,
                    keycode,
                    XCB_GRAB_MODE_ASYNC,
                    XCB_GRAB_MODE_ASYNC,
                );
            }
        }
    }

    /// Ports `Open()` (up to thread launch) from `modules/control/globalhotkeys/xcb.c`.
    ///
    /// Returns `Ok(None)` when no global hotkeys are configured (`Mapping()` returns `false`),
    /// matching VLC's disabled-success behavior (`ret = VLC_SUCCESS; p_intf->p_sys = NULL;`).
    pub fn open<B: XcbBackend + ?Sized, H: HotkeyHost + ?Sized>(
        backend: &mut B,
        host: &H,
    ) -> VlcResult<Option<Self>> {
        let setup = match backend.connect() {
            Ok(s) => s,
            Err(err) => {
                backend.disconnect();
                return Err(err);
            }
        };

        let Some(screen) = setup.screens.get(setup.default_screen) else {
            backend.disconnect();
            return Err(VlcError::Generic(format!(
                "default X11 screen {} not found",
                setup.default_screen
            )));
        };
        let root = screen.root;

        if let Err(err) = backend.alloc_key_symbols() {
            backend.disconnect();
            return Err(err);
        }

        let (active, mappings) = Self::build_mappings(backend, host);
        if !active {
            backend.disconnect();
            return Ok(None);
        }

        let sys = Self { root, mappings };
        sys.register(backend);
        Ok(Some(sys))
    }

    /// Matches a single X11 KeyPress event (`detail`, `state`) against the registered mappings.
    pub fn match_key_press(&self, detail: XcbKeycode, state: u16) -> Option<u32> {
        let state = u32::from(state);
        for mapping in &self.mappings {
            if mapping.modifier == state
                && mapping
                    .keys
                    .iter()
                    .copied()
                    .take_while(|&k| k != XCB_NO_SYMBOL)
                    .any(|k| k == detail)
            {
                return Some(mapping.vlc_key);
            }
        }
        None
    }

    /// Drains pending XCB events (`xcb_poll_for_event`) and dispatches matching hotkeys via
    /// `host.set_global_key_pressed(vlc_key)`. Returns the number of dispatched hotkeys.
    pub fn process_pending_events<B: XcbBackend + ?Sized, H: HotkeyHost + ?Sized>(
        &self,
        backend: &mut B,
        host: &mut H,
    ) -> usize {
        let mut dispatched = 0;
        while let Some(event) = backend.poll_for_event() {
            if (event.response_type & 0x7f) != XCB_KEY_PRESS {
                continue;
            }
            if let Some(vlc_key) = self.match_key_press(event.detail, event.state) {
                host.set_global_key_pressed(vlc_key);
                dispatched += 1;
            }
        }
        dispatched
    }

    /// Runs the `Thread()` event loop until `cancel` is signalled or `wait_for_events` errors.
    pub fn run_event_loop<B: XcbBackend + ?Sized, H: HotkeyHost + ?Sized>(
        &self,
        backend: &mut B,
        host: &mut H,
        cancel: &AtomicBool,
        poll_interval: Duration,
    ) {
        backend.flush();

        while !cancel.load(Ordering::Acquire) {
            match backend.wait_for_events(poll_interval, cancel) {
                Ok(true) => {
                    self.process_pending_events(backend, host);
                }
                Ok(false) => {
                    if cancel.load(Ordering::Acquire) {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }

    /// Ports `Close()` cleanup for a synchronous (non-threaded) session.
    pub fn close<B: XcbBackend + ?Sized>(self, backend: &mut B) {
        backend.disconnect();
    }
}

/// Handle to a background `"vlc-hotkeys-xcb"` listener thread (`Open` + `Close`).
pub struct GlobalHotkeysXcbThread<B: XcbBackend + Send + 'static, H: HotkeyHost + Send + 'static> {
    cancel: Arc<AtomicBool>,
    join: Option<JoinHandle<(GlobalHotkeysXcb, B, H)>>,
}

impl<B: XcbBackend + Send + 'static, H: HotkeyHost + Send + 'static> GlobalHotkeysXcbThread<B, H> {
    /// Opens the XCB global-hotkeys module and spawns the `"vlc-hotkeys-xcb"` thread if active.
    /// Returns `Ok(None)` if no global hotkeys were configured.
    pub fn open(
        mut backend: B,
        mut host: H,
        poll_interval: Duration,
    ) -> VlcResult<Option<Self>> {
        let Some(sys) = GlobalHotkeysXcb::open(&mut backend, &host)? else {
            return Ok(None);
        };

        let cancel = Arc::new(AtomicBool::new(false));
        let thread_cancel = Arc::clone(&cancel);

        let join = thread::Builder::new()
            .name(THREAD_NAME.to_string())
            .spawn(move || {
                sys.run_event_loop(&mut backend, &mut host, &thread_cancel, poll_interval);
                (sys, backend, host)
            })
            .map_err(|e| VlcError::Io(format!("failed to spawn {THREAD_NAME}: {e}")))?;

        Ok(Some(Self {
            cancel,
            join: Some(join),
        }))
    }

    /// Signals cancellation (`vlc_cancel`), joins the thread (`vlc_join`), and disconnects.
    pub fn close(mut self) -> VlcResult<(GlobalHotkeysXcb, B, H)> {
        self.cancel.store(true, Ordering::Release);
        let handle = self
            .join
            .take()
            .ok_or_else(|| VlcError::Generic("thread already joined".into()))?;
        let (sys, mut backend, host) = handle
            .join()
            .map_err(|_| VlcError::Generic(format!("{THREAD_NAME} panicked")))?;
        backend.disconnect();
        Ok((sys, backend, host))
    }
}

impl<B: XcbBackend + Send + 'static, H: HotkeyHost + Send + 'static> Drop
    for GlobalHotkeysXcbThread<B, H>
{
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(handle) = self.join.take() {
            if let Ok((_sys, mut backend, _host)) = handle.join() {
                backend.disconnect();
            }
        }
    }
}

// ============================================================================
// Pure-Rust In-Memory Backend & Host (for testing & standalone usage)
// ============================================================================

/// Pure-Rust in-memory XCB backend implementing `XcbBackend`.
#[derive(Debug, Default)]
pub struct InMemoryXcbBackend {
    pub setup: Option<XcbSetup>,
    pub connect_error: Option<String>,
    pub symbols_alloc_fail: bool,
    pub modifier_mapping: Option<XcbModifierMapping>,
    pub keysym_to_keycodes: HashMap<XcbKeysym, Vec<XcbKeycode>>,
    pub grabbed_keys: Vec<GrabKeyRequest>,
    pub pending_events: VecDeque<XcbRawEvent>,
    pub flushed_count: usize,
    pub disconnected: bool,
}

impl InMemoryXcbBackend {
    pub fn new(root: XcbWindow) -> Self {
        Self {
            setup: Some(XcbSetup {
                screens: vec![XcbScreen { root }],
                default_screen: 0,
            }),
            ..Self::default()
        }
    }
}

impl XcbBackend for InMemoryXcbBackend {
    fn connect(&mut self) -> VlcResult<XcbSetup> {
        if let Some(ref msg) = self.connect_error {
            return Err(VlcError::Io(msg.clone()));
        }
        self.setup
            .clone()
            .ok_or_else(|| VlcError::Generic("missing X11 setup".into()))
    }

    fn alloc_key_symbols(&mut self) -> VlcResult<()> {
        if self.symbols_alloc_fail {
            return Err(VlcError::NoMem);
        }
        Ok(())
    }

    fn get_modifier_mapping(&self) -> Option<XcbModifierMapping> {
        self.modifier_mapping.clone()
    }

    fn key_symbols_get_keycode(&self, sym: XcbKeysym) -> Option<Vec<XcbKeycode>> {
        self.keysym_to_keycodes.get(&sym).cloned()
    }

    fn grab_key(
        &mut self,
        owner_events: bool,
        grab_window: XcbWindow,
        modifiers: u16,
        key: XcbKeycode,
        pointer_mode: u8,
        keyboard_mode: u8,
    ) {
        self.grabbed_keys.push(GrabKeyRequest {
            owner_events,
            grab_window,
            modifiers,
            key,
            pointer_mode,
            keyboard_mode,
        });
    }

    fn flush(&mut self) {
        self.flushed_count += 1;
    }

    fn poll_for_event(&mut self) -> Option<XcbRawEvent> {
        self.pending_events.pop_front()
    }

    fn wait_for_events(&mut self, _timeout: Duration, cancel: &AtomicBool) -> VlcResult<bool> {
        if cancel.load(Ordering::Acquire) {
            return Ok(false);
        }
        Ok(!self.pending_events.is_empty())
    }

    fn disconnect(&mut self) {
        self.disconnected = true;
    }
}

/// Pure-Rust in-memory `HotkeyHost` recording `"global-key-pressed"` variables via `VlcValue`.
#[derive(Debug, Default)]
pub struct InMemoryHotkeyHost {
    pub actions: Vec<(String, Vec<u32>)>,
    pub variables: HashMap<String, VlcValue>,
    pub pressed_history: Vec<u32>,
}

impl HotkeyHost for InMemoryHotkeyHost {
    fn key_names(&self) -> Vec<String> {
        self.actions.iter().map(|(n, _)| n.clone()).collect()
    }

    fn keycodes(&self, key_name: &str, global: bool) -> Vec<u32> {
        if !global {
            return Vec::new();
        }
        self.actions
            .iter()
            .find(|(n, _)| n == key_name)
            .map(|(_, codes)| codes.clone())
            .unwrap_or_default()
    }

    fn set_global_key_pressed(&mut self, vlc_key: u32) {
        self.variables
            .insert(GLOBAL_KEY_PRESSED_VAR.to_string(), VlcValue::Int(i64::from(vlc_key)));
        self.pressed_history.push(vlc_key);
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_x11_key_maps_ascii_special_and_xf86_keys() {
        assert_eq!(get_x11_key(b'a' as u32), b'a' as u32);
        assert_eq!(get_x11_key(b' ' as u32), b' ' as u32);
        assert_eq!(get_x11_key(KEY_ENTER), XK_RETURN);
        assert_eq!(get_x11_key(KEY_F12), XK_F12);
        assert_eq!(get_x11_key(key_f(24)), XK_F24);
        assert_eq!(get_x11_key(KEY_VOLUME_UP), XF86XK_AUDIO_RAISE_VOLUME);
        assert_eq!(get_x11_key(KEY_MEDIA_PLAY_PAUSE), XF86XK_AUDIO_PLAY);
        assert_eq!(get_x11_key(0x00DE_AD00), XK_VOID_SYMBOL);
    }

    #[test]
    fn modifier_resolution_matches_x11_modifier_table() {
        let mut backend = InMemoryXcbBackend::new(0x100);
        // 8 modifier rows * 2 keycodes per modifier
        let mut keycodes = vec![0u8; 16];
        keycodes[0 * 2] = 50; // Shift_L -> XCB_MOD_MASK_SHIFT
        keycodes[1 * 2] = 66; // Caps_Lock -> XCB_MOD_MASK_LOCK
        keycodes[2 * 2] = 37; // Control_L -> XCB_MOD_MASK_CONTROL
        keycodes[3 * 2] = 64; // Alt_L -> XCB_MOD_MASK_1
        keycodes[4 * 2] = 77; // Num_Lock -> XCB_MOD_MASK_2
        keycodes[6 * 2] = 133; // Super_L -> XCB_MOD_MASK_4

        backend.modifier_mapping = Some(XcbModifierMapping {
            keycodes_per_modifier: 2,
            keycodes,
        });
        backend.keysym_to_keycodes.insert(XK_SHIFT_L, vec![50, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_CONTROL_L, vec![37, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_ALT_L, vec![64, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_SUPER_L, vec![133, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_NUM_LOCK, vec![77, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_CAPS_LOCK, vec![66, XCB_NO_SYMBOL]);

        assert_eq!(get_modifier(&backend, 0), 0);
        assert_eq!(get_modifier(&backend, XK_NUM_LOCK), XCB_MOD_MASK_2);
        assert_eq!(
            get_x11_modifier(&backend, KEY_MODIFIER_CTRL | KEY_MODIFIER_ALT),
            XCB_MOD_MASK_CONTROL | XCB_MOD_MASK_1
        );
        assert_eq!(
            get_x11_modifier(&backend, KEY_MODIFIER_SHIFT | KEY_MODIFIER_META),
            XCB_MOD_MASK_SHIFT | XCB_MOD_MASK_4
        );
    }

    #[test]
    fn open_returns_none_and_disconnects_when_no_hotkeys_mapped() {
        let mut backend = InMemoryXcbBackend::new(0x42);
        let host = InMemoryHotkeyHost::default();

        let res = GlobalHotkeysXcb::open(&mut backend, &host).expect("open should succeed");
        assert!(res.is_none());
        assert!(backend.disconnected);
        assert!(backend.grabbed_keys.is_empty());
    }

    #[test]
    fn open_registers_ignored_locks_and_dispatches_keypress_events() {
        let mut backend = InMemoryXcbBackend::new(0xABCD);
        let mut mod_table = vec![0u8; 8];
        mod_table[1] = 66; // Lock -> Caps_Lock
        mod_table[2] = 37; // Control -> Control_L
        mod_table[4] = 77; // Mod2 -> Num_Lock
        backend.modifier_mapping = Some(XcbModifierMapping {
            keycodes_per_modifier: 1,
            keycodes: mod_table,
        });
        backend.keysym_to_keycodes.insert(XK_CONTROL_L, vec![37, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_NUM_LOCK, vec![77, XCB_NO_SYMBOL]);
        backend.keysym_to_keycodes.insert(XK_CAPS_LOCK, vec![66, XCB_NO_SYMBOL]);
        // Notice Scroll_Lock is intentionally unmapped (ignored == 0 -> skipped).
        backend.keysym_to_keycodes.insert(b' ' as u32, vec![65, XCB_NO_SYMBOL]);

        let vlc_hotkey = KEY_MODIFIER_CTRL | (b' ' as u32);
        let mut host = InMemoryHotkeyHost {
            actions: vec![("play-pause".to_string(), vec![vlc_hotkey])],
            ..Default::default()
        };

        let sys = GlobalHotkeysXcb::open(&mut backend, &host)
            .expect("open should succeed")
            .expect("mapping should be active");

        // Expect 3 variants: base Ctrl, Ctrl|NumLock, Ctrl|CapsLock (ScrollLock skipped)
        assert_eq!(sys.mappings.len(), 3);
        assert_eq!(backend.grabbed_keys.len(), 3);
        assert_eq!(
            backend.grabbed_keys[0],
            GrabKeyRequest {
                owner_events: true,
                grab_window: 0xABCD,
                modifiers: XCB_MOD_MASK_CONTROL as u16,
                key: 65,
                pointer_mode: XCB_GRAB_MODE_ASYNC,
                keyboard_mode: XCB_GRAB_MODE_ASYNC,
            }
        );

        // Non-keypress event is ignored; SendEvent KeyPress (0x80 | 2) with NumLock matches.
        backend.pending_events.push_back(XcbRawEvent {
            response_type: 3, // KeyRelease
            detail: 65,
            state: XCB_MOD_MASK_CONTROL as u16,
        });
        backend.pending_events.push_back(XcbRawEvent {
            response_type: 0x80 | XCB_KEY_PRESS,
            detail: 65,
            state: (XCB_MOD_MASK_CONTROL | XCB_MOD_MASK_2) as u16,
        });

        let count = sys.process_pending_events(&mut backend, &mut host);
        assert_eq!(count, 1);
        assert_eq!(host.pressed_history, vec![vlc_hotkey]);
        assert_eq!(
            host.variables.get(GLOBAL_KEY_PRESSED_VAR),
            Some(&VlcValue::Int(i64::from(vlc_hotkey)))
        );

        sys.close(&mut backend);
        assert!(backend.disconnected);
    }
}
