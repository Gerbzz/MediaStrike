//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/xkb.c`.
//!
//! XKeyboard symbols mapping for VLC: translates X11/XKB keysyms (Latin-1,
//! direct Unicode range, special/keypad/XF86 keysyms, and legacy X11 symbols)
//! into VLC keycodes and applies active XKB modifier masks.
//!
//! Upstream provenance:
//! - File: `modules/video_output/xcb/xkb.c` (incorporating `xcb_keysym.h` and `keysym.h`)
//! - Copyright © 2009-2018 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Keycode type matching `uint_fast32_t` in `modules/video_output/xcb/xkb.c`.
pub type XkbKeycode = u32;

/// XKB keysym type matching `xkb_keysym_t`.
pub type XkbKeysym = u32;

/// VLC keycode with optional modifier flags (`uint_fast32_t`).
pub type VlcKeycode = u32;

/// Standard XKB keysym value representing no symbol (`XKB_KEY_NoSymbol`).
pub const XKB_KEY_NO_SYMBOL: XkbKeysym = 0x0000_0000;

/// Standard XKB modifier name for Shift (`XKB_MOD_NAME_SHIFT`).
pub const XKB_MOD_NAME_SHIFT: &str = "Shift";
/// Standard XKB modifier name for Control (`XKB_MOD_NAME_CTRL`).
pub const XKB_MOD_NAME_CTRL: &str = "Control";
/// Standard XKB modifier name for Alt (`XKB_MOD_NAME_ALT`).
pub const XKB_MOD_NAME_ALT: &str = "Mod1";
/// Standard XKB modifier name for Logo / Super (`XKB_MOD_NAME_LOGO`).
pub const XKB_MOD_NAME_LOGO: &str = "Mod4";

/// Mask covering all VLC key modifier bits (`KEY_MODIFIER`).
pub const KEY_MODIFIER: VlcKeycode = 0xFF00_0000;
/// Alt modifier bit (`KEY_MODIFIER_ALT`).
pub const KEY_MODIFIER_ALT: VlcKeycode = 0x0100_0000;
/// Shift modifier bit (`KEY_MODIFIER_SHIFT`).
pub const KEY_MODIFIER_SHIFT: VlcKeycode = 0x0200_0000;
/// Control modifier bit (`KEY_MODIFIER_CTRL`).
pub const KEY_MODIFIER_CTRL: VlcKeycode = 0x0400_0000;
/// Meta / Super modifier bit (`KEY_MODIFIER_META`).
pub const KEY_MODIFIER_META: VlcKeycode = 0x0800_0000;
/// Command modifier bit (`KEY_MODIFIER_COMMAND`).
pub const KEY_MODIFIER_COMMAND: VlcKeycode = 0x1000_0000;

/// Unset / unmapped VLC key value (`KEY_UNSET`).
pub const KEY_UNSET: VlcKeycode = 0x0000_0000;
/// Backspace key (`KEY_BACKSPACE`).
pub const KEY_BACKSPACE: VlcKeycode = 0x08;
/// Tab key (`KEY_TAB`).
pub const KEY_TAB: VlcKeycode = 0x09;
/// Enter / Return key (`KEY_ENTER`).
pub const KEY_ENTER: VlcKeycode = 0x0D;
/// Escape key (`KEY_ESC`).
pub const KEY_ESC: VlcKeycode = 0x1B;

/// Left arrow key (`KEY_LEFT`).
pub const KEY_LEFT: VlcKeycode = 0x0020_0000;
/// Right arrow key (`KEY_RIGHT`).
pub const KEY_RIGHT: VlcKeycode = 0x0021_0000;
/// Up arrow key (`KEY_UP`).
pub const KEY_UP: VlcKeycode = 0x0022_0000;
/// Down arrow key (`KEY_DOWN`).
pub const KEY_DOWN: VlcKeycode = 0x0023_0000;

/// Computes function key code `KEY_F(n)` from `include/vlc_actions.h`.
pub const fn key_f(n: u32) -> VlcKeycode {
    0x0023_0000 + (n << 16)
}

pub const KEY_F1: VlcKeycode = key_f(1);
pub const KEY_F2: VlcKeycode = key_f(2);
pub const KEY_F3: VlcKeycode = key_f(3);
pub const KEY_F4: VlcKeycode = key_f(4);
pub const KEY_F5: VlcKeycode = key_f(5);
pub const KEY_F6: VlcKeycode = key_f(6);
pub const KEY_F7: VlcKeycode = key_f(7);
pub const KEY_F8: VlcKeycode = key_f(8);
pub const KEY_F9: VlcKeycode = key_f(9);
pub const KEY_F10: VlcKeycode = key_f(10);
pub const KEY_F11: VlcKeycode = key_f(11);
pub const KEY_F12: VlcKeycode = key_f(12);

pub const KEY_HOME: VlcKeycode = 0x0047_0000;
pub const KEY_END: VlcKeycode = 0x0048_0000;
pub const KEY_INSERT: VlcKeycode = 0x0049_0000;
pub const KEY_DELETE: VlcKeycode = 0x004A_0000;
pub const KEY_MENU: VlcKeycode = 0x004B_0000;
pub const KEY_PAGEUP: VlcKeycode = 0x004C_0000;
pub const KEY_PAGEDOWN: VlcKeycode = 0x004D_0000;
pub const KEY_PRINT: VlcKeycode = 0x004E_0000;
pub const KEY_PAUSE: VlcKeycode = 0x004F_0000;
pub const KEY_BROWSER_BACK: VlcKeycode = 0x0050_0000;
pub const KEY_BROWSER_FORWARD: VlcKeycode = 0x0051_0000;
pub const KEY_BROWSER_REFRESH: VlcKeycode = 0x0052_0000;
pub const KEY_BROWSER_STOP: VlcKeycode = 0x0053_0000;
pub const KEY_BROWSER_SEARCH: VlcKeycode = 0x0054_0000;
pub const KEY_BROWSER_FAVORITES: VlcKeycode = 0x0055_0000;
pub const KEY_BROWSER_HOME: VlcKeycode = 0x0056_0000;
pub const KEY_VOLUME_MUTE: VlcKeycode = 0x0057_0000;
pub const KEY_VOLUME_DOWN: VlcKeycode = 0x0058_0000;
pub const KEY_VOLUME_UP: VlcKeycode = 0x0059_0000;
pub const KEY_MEDIA_NEXT_TRACK: VlcKeycode = 0x005A_0000;
pub const KEY_MEDIA_PREV_TRACK: VlcKeycode = 0x005B_0000;
pub const KEY_MEDIA_STOP: VlcKeycode = 0x005C_0000;
pub const KEY_MEDIA_PLAY_PAUSE: VlcKeycode = 0x005D_0000;
pub const KEY_MEDIA_RECORD: VlcKeycode = 0x005E_0000;
pub const KEY_MEDIA_REWIND: VlcKeycode = 0x005F_0000;
pub const KEY_MEDIA_FORWARD: VlcKeycode = 0x0060_0000;
pub const KEY_MEDIA_REPEAT: VlcKeycode = 0x0061_0000;
pub const KEY_MEDIA_SHUFFLE: VlcKeycode = 0x0062_0000;
pub const KEY_MEDIA_SUBTITLE: VlcKeycode = 0x0063_0000;
pub const KEY_MEDIA_AUDIO: VlcKeycode = 0x0064_0000;
pub const KEY_MEDIA_ANGLE: VlcKeycode = 0x0065_0000;
pub const KEY_MEDIA_TIME: VlcKeycode = 0x0066_0000;
pub const KEY_MEDIA_FRAME_PREV: VlcKeycode = 0x0067_0000;
pub const KEY_MEDIA_FRAME_NEXT: VlcKeycode = 0x0068_0000;
pub const KEY_MEDIA_SELECT: VlcKeycode = 0x0069_0000;
pub const KEY_MEDIA_VIEW: VlcKeycode = 0x006A_0000;
pub const KEY_MEDIA_MENU: VlcKeycode = 0x006B_0000;
pub const KEY_ZOOM_IN: VlcKeycode = 0x006C_0000;
pub const KEY_ZOOM_OUT: VlcKeycode = 0x006D_0000;
pub const KEY_BRIGHTNESS_UP: VlcKeycode = 0x006E_0000;
pub const KEY_BRIGHTNESS_DOWN: VlcKeycode = 0x006F_0000;

/// Single X11 keysym to VLC keycode mapping entry (`tab[]` / `old[]` in `xkb.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct KeysymEntry {
    pub x11: u32,
    pub vlc: u32,
}

/// XKB modifier name to VLC modifier mask mapping (`struct modifiers` in `xkb.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModifierEntry {
    pub name: &'static str,
    pub mask: u32,
}

/// Standard XKB modifiers mapped to VLC modifier flags (`modifiers[]` in `xkb.c`).
pub const MODIFIERS: [ModifierEntry; 4] = [
    ModifierEntry {
        name: XKB_MOD_NAME_SHIFT,
        mask: KEY_MODIFIER_SHIFT,
    },
    ModifierEntry {
        name: XKB_MOD_NAME_CTRL,
        mask: KEY_MODIFIER_CTRL,
    },
    ModifierEntry {
        name: XKB_MOD_NAME_ALT,
        mask: KEY_MODIFIER_ALT,
    },
    ModifierEntry {
        name: XKB_MOD_NAME_LOGO,
        mask: KEY_MODIFIER_META,
    },
];

/// Sorted table of special, keypad, function, and XF86 keysyms (`xcb_keysym.h`).
pub const SPECIAL_KEYSYMS: &[KeysymEntry] = &[
    KeysymEntry { x11: 0x0000_FF08, vlc: KEY_BACKSPACE },         // XK_BackSpace
    KeysymEntry { x11: 0x0000_FF09, vlc: KEY_TAB },               // XK_Tab
    KeysymEntry { x11: 0x0000_FF0D, vlc: KEY_ENTER },             // XK_Return
    KeysymEntry { x11: 0x0000_FF13, vlc: KEY_PAUSE },             // XK_Pause
    KeysymEntry { x11: 0x0000_FF1B, vlc: KEY_ESC },               // XK_Escape
    KeysymEntry { x11: 0x0000_FF50, vlc: KEY_HOME },              // XK_Home
    KeysymEntry { x11: 0x0000_FF51, vlc: KEY_LEFT },              // XK_Left
    KeysymEntry { x11: 0x0000_FF52, vlc: KEY_UP },                // XK_Up
    KeysymEntry { x11: 0x0000_FF53, vlc: KEY_RIGHT },             // XK_Right
    KeysymEntry { x11: 0x0000_FF54, vlc: KEY_DOWN },              // XK_Down
    KeysymEntry { x11: 0x0000_FF55, vlc: KEY_PAGEUP },            // XK_Page_Up
    KeysymEntry { x11: 0x0000_FF56, vlc: KEY_PAGEDOWN },          // XK_Page_Down
    KeysymEntry { x11: 0x0000_FF57, vlc: KEY_END },               // XK_End
    KeysymEntry { x11: 0x0000_FF58, vlc: KEY_HOME },              // XK_Begin
    KeysymEntry { x11: 0x0000_FF61, vlc: KEY_PRINT },             // XK_Print
    KeysymEntry { x11: 0x0000_FF63, vlc: KEY_INSERT },            // XK_Insert
    KeysymEntry { x11: 0x0000_FF67, vlc: KEY_MENU },              // XK_Menu
    KeysymEntry { x11: 0x0000_FF69, vlc: KEY_BROWSER_STOP },      // XK_Cancel
    // Numeric pad keys
    KeysymEntry { x11: 0x0000_FF80, vlc: ' ' as u32 },            // XK_KP_Space
    KeysymEntry { x11: 0x0000_FF89, vlc: KEY_TAB },               // XK_KP_Tab
    KeysymEntry { x11: 0x0000_FF8D, vlc: KEY_ENTER },             // XK_KP_Enter
    KeysymEntry { x11: 0x0000_FF91, vlc: KEY_F1 },                // XK_KP_F1
    KeysymEntry { x11: 0x0000_FF92, vlc: KEY_F2 },                // XK_KP_F2
    KeysymEntry { x11: 0x0000_FF93, vlc: KEY_F3 },                // XK_KP_F3
    KeysymEntry { x11: 0x0000_FF94, vlc: KEY_F4 },                // XK_KP_F4
    KeysymEntry { x11: 0x0000_FF95, vlc: KEY_HOME },              // XK_KP_Home
    KeysymEntry { x11: 0x0000_FF96, vlc: KEY_LEFT },              // XK_KP_Left
    KeysymEntry { x11: 0x0000_FF97, vlc: KEY_UP },                // XK_KP_Up
    KeysymEntry { x11: 0x0000_FF98, vlc: KEY_RIGHT },             // XK_KP_Right
    KeysymEntry { x11: 0x0000_FF99, vlc: KEY_DOWN },              // XK_KP_Down
    KeysymEntry { x11: 0x0000_FF9A, vlc: KEY_PAGEUP },            // XK_KP_Page_Up
    KeysymEntry { x11: 0x0000_FF9B, vlc: KEY_PAGEDOWN },          // XK_KP_Page_Down
    KeysymEntry { x11: 0x0000_FF9C, vlc: KEY_END },               // XK_KP_End
    KeysymEntry { x11: 0x0000_FF9D, vlc: KEY_HOME },              // XK_KP_Begin
    KeysymEntry { x11: 0x0000_FF9E, vlc: KEY_INSERT },            // XK_KP_Insert
    KeysymEntry { x11: 0x0000_FF9F, vlc: KEY_DELETE },            // XK_KP_Delete
    KeysymEntry { x11: 0x0000_FFAA, vlc: '*' as u32 },            // XK_KP_Multiply
    KeysymEntry { x11: 0x0000_FFAB, vlc: '+' as u32 },            // XK_KP_Add
    KeysymEntry { x11: 0x0000_FFAC, vlc: ',' as u32 },            // XK_KP_Separator
    KeysymEntry { x11: 0x0000_FFAD, vlc: '-' as u32 },            // XK_KP_Subtract
    KeysymEntry { x11: 0x0000_FFAE, vlc: ',' as u32 },            // XK_KP_Decimal
    KeysymEntry { x11: 0x0000_FFAF, vlc: '/' as u32 },            // XK_KP_Divide
    KeysymEntry { x11: 0x0000_FFB0, vlc: '0' as u32 },            // XK_KP_0
    KeysymEntry { x11: 0x0000_FFB1, vlc: '1' as u32 },            // XK_KP_1
    KeysymEntry { x11: 0x0000_FFB2, vlc: '2' as u32 },            // XK_KP_2
    KeysymEntry { x11: 0x0000_FFB3, vlc: '3' as u32 },            // XK_KP_3
    KeysymEntry { x11: 0x0000_FFB4, vlc: '4' as u32 },            // XK_KP_4
    KeysymEntry { x11: 0x0000_FFB5, vlc: '5' as u32 },            // XK_KP_5
    KeysymEntry { x11: 0x0000_FFB6, vlc: '6' as u32 },            // XK_KP_6
    KeysymEntry { x11: 0x0000_FFB7, vlc: '7' as u32 },            // XK_KP_7
    KeysymEntry { x11: 0x0000_FFB8, vlc: '8' as u32 },            // XK_KP_8
    KeysymEntry { x11: 0x0000_FFB9, vlc: '9' as u32 },            // XK_KP_9
    KeysymEntry { x11: 0x0000_FFBD, vlc: '=' as u32 },            // XK_KP_Equal
    KeysymEntry { x11: 0x0000_FFBE, vlc: KEY_F1 },                // XK_F1
    KeysymEntry { x11: 0x0000_FFBF, vlc: KEY_F2 },                // XK_F2
    KeysymEntry { x11: 0x0000_FFC0, vlc: KEY_F3 },                // XK_F3
    KeysymEntry { x11: 0x0000_FFC1, vlc: KEY_F4 },                // XK_F4
    KeysymEntry { x11: 0x0000_FFC2, vlc: KEY_F5 },                // XK_F5
    KeysymEntry { x11: 0x0000_FFC3, vlc: KEY_F6 },                // XK_F6
    KeysymEntry { x11: 0x0000_FFC4, vlc: KEY_F7 },                // XK_F7
    KeysymEntry { x11: 0x0000_FFC5, vlc: KEY_F8 },                // XK_F8
    KeysymEntry { x11: 0x0000_FFC6, vlc: KEY_F9 },                // XK_F9
    KeysymEntry { x11: 0x0000_FFC7, vlc: KEY_F10 },               // XK_F10
    KeysymEntry { x11: 0x0000_FFC8, vlc: KEY_F11 },               // XK_F11
    KeysymEntry { x11: 0x0000_FFC9, vlc: KEY_F12 },               // XK_F12
    KeysymEntry { x11: 0x0000_FFCA, vlc: key_f(13) },             // XK_F13
    KeysymEntry { x11: 0x0000_FFCB, vlc: key_f(14) },             // XK_F14
    KeysymEntry { x11: 0x0000_FFCC, vlc: key_f(15) },             // XK_F15
    KeysymEntry { x11: 0x0000_FFCD, vlc: key_f(16) },             // XK_F16
    KeysymEntry { x11: 0x0000_FFCE, vlc: key_f(17) },             // XK_F17
    KeysymEntry { x11: 0x0000_FFCF, vlc: key_f(18) },             // XK_F18
    KeysymEntry { x11: 0x0000_FFD0, vlc: key_f(19) },             // XK_F19
    KeysymEntry { x11: 0x0000_FFD1, vlc: key_f(20) },             // XK_F20
    KeysymEntry { x11: 0x0000_FFD2, vlc: key_f(21) },             // XK_F21
    KeysymEntry { x11: 0x0000_FFD3, vlc: key_f(22) },             // XK_F22
    KeysymEntry { x11: 0x0000_FFD4, vlc: key_f(23) },             // XK_F23
    KeysymEntry { x11: 0x0000_FFD5, vlc: key_f(24) },             // XK_F24
    KeysymEntry { x11: 0x0000_FFD6, vlc: key_f(25) },             // XK_F25
    KeysymEntry { x11: 0x0000_FFD7, vlc: key_f(26) },             // XK_F26
    KeysymEntry { x11: 0x0000_FFD8, vlc: key_f(27) },             // XK_F27
    KeysymEntry { x11: 0x0000_FFD9, vlc: key_f(28) },             // XK_F28
    KeysymEntry { x11: 0x0000_FFDA, vlc: key_f(29) },             // XK_F29
    KeysymEntry { x11: 0x0000_FFDB, vlc: key_f(30) },             // XK_F30
    KeysymEntry { x11: 0x0000_FFDC, vlc: key_f(31) },             // XK_F31
    KeysymEntry { x11: 0x0000_FFDD, vlc: key_f(32) },             // XK_F32
    KeysymEntry { x11: 0x0000_FFDE, vlc: key_f(33) },             // XK_F33
    KeysymEntry { x11: 0x0000_FFDF, vlc: key_f(34) },             // XK_F34
    KeysymEntry { x11: 0x0000_FFE0, vlc: key_f(35) },             // XK_F35
    KeysymEntry { x11: 0x0000_FFFF, vlc: KEY_DELETE },            // XK_Delete
    // XFree86 extensions
    KeysymEntry { x11: 0x1008_FF02, vlc: KEY_BRIGHTNESS_UP },     // XF86XK_MonBrightnessUp
    KeysymEntry { x11: 0x1008_FF03, vlc: KEY_BRIGHTNESS_DOWN },   // XF86XK_MonBrightnessDown
    KeysymEntry { x11: 0x1008_FF11, vlc: KEY_VOLUME_DOWN },       // XF86XK_AudioLowerVolume
    KeysymEntry { x11: 0x1008_FF12, vlc: KEY_VOLUME_MUTE },       // XF86XK_AudioMute
    KeysymEntry { x11: 0x1008_FF13, vlc: KEY_VOLUME_UP },         // XF86XK_AudioRaiseVolume
    KeysymEntry { x11: 0x1008_FF14, vlc: KEY_MEDIA_PLAY_PAUSE },  // XF86XK_AudioPlay
    KeysymEntry { x11: 0x1008_FF15, vlc: KEY_MEDIA_STOP },        // XF86XK_AudioStop
    KeysymEntry { x11: 0x1008_FF16, vlc: KEY_MEDIA_PREV_TRACK },  // XF86XK_AudioPrev
    KeysymEntry { x11: 0x1008_FF17, vlc: KEY_MEDIA_NEXT_TRACK },  // XF86XK_AudioNext
    KeysymEntry { x11: 0x1008_FF18, vlc: KEY_BROWSER_HOME },      // XF86XK_HomePage
    KeysymEntry { x11: 0x1008_FF1B, vlc: KEY_BROWSER_SEARCH },    // XF86XK_Search
    KeysymEntry { x11: 0x1008_FF1C, vlc: KEY_MEDIA_RECORD },      // XF86XK_AudioRecord
    KeysymEntry { x11: 0x1008_FF26, vlc: KEY_BROWSER_BACK },      // XF86XK_Back
    KeysymEntry { x11: 0x1008_FF27, vlc: KEY_BROWSER_FORWARD },   // XF86XK_Forward
    KeysymEntry { x11: 0x1008_FF28, vlc: KEY_BROWSER_STOP },      // XF86XK_Stop
    KeysymEntry { x11: 0x1008_FF29, vlc: KEY_BROWSER_REFRESH },   // XF86XK_Refresh
    KeysymEntry { x11: 0x1008_FF30, vlc: KEY_BROWSER_FAVORITES }, // XF86XK_Favorites
    KeysymEntry { x11: 0x1008_FF31, vlc: KEY_MEDIA_PLAY_PAUSE },  // XF86XK_AudioPause
    KeysymEntry { x11: 0x1008_FF3E, vlc: KEY_MEDIA_REWIND },      // XF86XK_AudioRewind
    KeysymEntry { x11: 0x1008_FF73, vlc: KEY_BROWSER_REFRESH },   // XF86XK_Reload
    KeysymEntry { x11: 0x1008_FF8B, vlc: KEY_ZOOM_IN },           // XF86XK_ZoomIn
    KeysymEntry { x11: 0x1008_FF8C, vlc: KEY_ZOOM_OUT },          // XF86XK_ZoomOut
    KeysymEntry { x11: 0x1008_FF97, vlc: KEY_MEDIA_FORWARD },     // XF86XK_AudioForward
    KeysymEntry { x11: 0x1008_FF98, vlc: KEY_MEDIA_REPEAT },      // XF86XK_AudioRepeat
    KeysymEntry { x11: 0x1008_FF99, vlc: KEY_MEDIA_SHUFFLE },     // XF86XK_AudioRandomPlay
    KeysymEntry { x11: 0x1008_FF9A, vlc: KEY_MEDIA_SUBTITLE },    // XF86XK_Subtitle
    KeysymEntry { x11: 0x1008_FF9B, vlc: KEY_MEDIA_AUDIO },       // XF86XK_AudioCycleTrack
    KeysymEntry { x11: 0x1008_FF9C, vlc: KEY_MEDIA_ANGLE },       // XF86XK_CycleAngle
    KeysymEntry { x11: 0x1008_FF9D, vlc: KEY_MEDIA_FRAME_PREV },  // XF86XK_FrameBack
    KeysymEntry { x11: 0x1008_FF9E, vlc: KEY_MEDIA_FRAME_NEXT },  // XF86XK_FrameForward
    KeysymEntry { x11: 0x1008_FF9F, vlc: KEY_MEDIA_TIME },        // XF86XK_Time
    KeysymEntry { x11: 0x1008_FFA0, vlc: KEY_MEDIA_SELECT },      // XF86XK_Select
    KeysymEntry { x11: 0x1008_FFA1, vlc: KEY_MEDIA_VIEW },        // XF86XK_View
    KeysymEntry { x11: 0x1008_FFA2, vlc: KEY_MEDIA_MENU },        // XF86XK_TopMenu
];

/// Sorted table of legacy X11 symbols outside the direct Unicode range (`keysym.h`).
pub const LEGACY_KEYSYMS: &[KeysymEntry] = &[
    KeysymEntry { x11: 0x0000_01a1, vlc: 0x0104 },
    KeysymEntry { x11: 0x0000_01a2, vlc: 0x02d8 },
    KeysymEntry { x11: 0x0000_01a3, vlc: 0x0141 },
    KeysymEntry { x11: 0x0000_01a5, vlc: 0x013d },
    KeysymEntry { x11: 0x0000_01a6, vlc: 0x015a },
    KeysymEntry { x11: 0x0000_01a9, vlc: 0x0160 },
    KeysymEntry { x11: 0x0000_01aa, vlc: 0x015e },
    KeysymEntry { x11: 0x0000_01ab, vlc: 0x0164 },
    KeysymEntry { x11: 0x0000_01ac, vlc: 0x0179 },
    KeysymEntry { x11: 0x0000_01ae, vlc: 0x017d },
    KeysymEntry { x11: 0x0000_01af, vlc: 0x017b },
    KeysymEntry { x11: 0x0000_01b1, vlc: 0x0105 },
    KeysymEntry { x11: 0x0000_01b2, vlc: 0x02db },
    KeysymEntry { x11: 0x0000_01b3, vlc: 0x0142 },
    KeysymEntry { x11: 0x0000_01b5, vlc: 0x013e },
    KeysymEntry { x11: 0x0000_01b6, vlc: 0x015b },
    KeysymEntry { x11: 0x0000_01b7, vlc: 0x02c7 },
    KeysymEntry { x11: 0x0000_01b9, vlc: 0x0161 },
    KeysymEntry { x11: 0x0000_01ba, vlc: 0x015f },
    KeysymEntry { x11: 0x0000_01bb, vlc: 0x0165 },
    KeysymEntry { x11: 0x0000_01bc, vlc: 0x017a },
    KeysymEntry { x11: 0x0000_01bd, vlc: 0x02dd },
    KeysymEntry { x11: 0x0000_01be, vlc: 0x017e },
    KeysymEntry { x11: 0x0000_01bf, vlc: 0x017c },
    KeysymEntry { x11: 0x0000_01c0, vlc: 0x0154 },
    KeysymEntry { x11: 0x0000_01c3, vlc: 0x0102 },
    KeysymEntry { x11: 0x0000_01c5, vlc: 0x0139 },
    KeysymEntry { x11: 0x0000_01c6, vlc: 0x0106 },
    KeysymEntry { x11: 0x0000_01c8, vlc: 0x010c },
    KeysymEntry { x11: 0x0000_01ca, vlc: 0x0118 },
    KeysymEntry { x11: 0x0000_01cc, vlc: 0x011a },
    KeysymEntry { x11: 0x0000_01cf, vlc: 0x010e },
    KeysymEntry { x11: 0x0000_01d0, vlc: 0x0110 },
    KeysymEntry { x11: 0x0000_01d1, vlc: 0x0143 },
    KeysymEntry { x11: 0x0000_01d2, vlc: 0x0147 },
    KeysymEntry { x11: 0x0000_01d5, vlc: 0x0150 },
    KeysymEntry { x11: 0x0000_01d8, vlc: 0x0158 },
    KeysymEntry { x11: 0x0000_01d9, vlc: 0x016e },
    KeysymEntry { x11: 0x0000_01db, vlc: 0x0170 },
    KeysymEntry { x11: 0x0000_01de, vlc: 0x0162 },
    KeysymEntry { x11: 0x0000_01e0, vlc: 0x0155 },
    KeysymEntry { x11: 0x0000_01e3, vlc: 0x0103 },
    KeysymEntry { x11: 0x0000_01e5, vlc: 0x013a },
    KeysymEntry { x11: 0x0000_01e6, vlc: 0x0107 },
    KeysymEntry { x11: 0x0000_01e8, vlc: 0x010d },
    KeysymEntry { x11: 0x0000_01ea, vlc: 0x0119 },
    KeysymEntry { x11: 0x0000_01ec, vlc: 0x011b },
    KeysymEntry { x11: 0x0000_01ef, vlc: 0x010f },
    KeysymEntry { x11: 0x0000_01f0, vlc: 0x0111 },
    KeysymEntry { x11: 0x0000_01f1, vlc: 0x0144 },
    KeysymEntry { x11: 0x0000_01f2, vlc: 0x0148 },
    KeysymEntry { x11: 0x0000_01f5, vlc: 0x0151 },
    KeysymEntry { x11: 0x0000_01f8, vlc: 0x0159 },
    KeysymEntry { x11: 0x0000_01f9, vlc: 0x016f },
    KeysymEntry { x11: 0x0000_01fb, vlc: 0x0171 },
    KeysymEntry { x11: 0x0000_01fe, vlc: 0x0163 },
    KeysymEntry { x11: 0x0000_01ff, vlc: 0x02d9 },
    KeysymEntry { x11: 0x0000_02a1, vlc: 0x0126 },
    KeysymEntry { x11: 0x0000_02a6, vlc: 0x0124 },
    KeysymEntry { x11: 0x0000_02a9, vlc: 0x0130 },
    KeysymEntry { x11: 0x0000_02ab, vlc: 0x011e },
    KeysymEntry { x11: 0x0000_02ac, vlc: 0x0134 },
    KeysymEntry { x11: 0x0000_02b1, vlc: 0x0127 },
    KeysymEntry { x11: 0x0000_02b6, vlc: 0x0125 },
    KeysymEntry { x11: 0x0000_02b9, vlc: 0x0131 },
    KeysymEntry { x11: 0x0000_02bb, vlc: 0x011f },
    KeysymEntry { x11: 0x0000_02bc, vlc: 0x0135 },
    KeysymEntry { x11: 0x0000_02c5, vlc: 0x010a },
    KeysymEntry { x11: 0x0000_02c6, vlc: 0x0108 },
    KeysymEntry { x11: 0x0000_02d5, vlc: 0x0120 },
    KeysymEntry { x11: 0x0000_02d8, vlc: 0x011c },
    KeysymEntry { x11: 0x0000_02dd, vlc: 0x016c },
    KeysymEntry { x11: 0x0000_02de, vlc: 0x015c },
    KeysymEntry { x11: 0x0000_02e5, vlc: 0x010b },
    KeysymEntry { x11: 0x0000_02e6, vlc: 0x0109 },
    KeysymEntry { x11: 0x0000_02f5, vlc: 0x0121 },
    KeysymEntry { x11: 0x0000_02f8, vlc: 0x011d },
    KeysymEntry { x11: 0x0000_02fd, vlc: 0x016d },
    KeysymEntry { x11: 0x0000_02fe, vlc: 0x015d },
    KeysymEntry { x11: 0x0000_03a2, vlc: 0x0138 },
    KeysymEntry { x11: 0x0000_03a3, vlc: 0x0156 },
    KeysymEntry { x11: 0x0000_03a5, vlc: 0x0128 },
    KeysymEntry { x11: 0x0000_03a6, vlc: 0x013b },
    KeysymEntry { x11: 0x0000_03aa, vlc: 0x0112 },
    KeysymEntry { x11: 0x0000_03ab, vlc: 0x0122 },
    KeysymEntry { x11: 0x0000_03ac, vlc: 0x0166 },
    KeysymEntry { x11: 0x0000_03b3, vlc: 0x0157 },
    KeysymEntry { x11: 0x0000_03b5, vlc: 0x0129 },
    KeysymEntry { x11: 0x0000_03b6, vlc: 0x013c },
    KeysymEntry { x11: 0x0000_03ba, vlc: 0x0113 },
    KeysymEntry { x11: 0x0000_03bb, vlc: 0x0123 },
    KeysymEntry { x11: 0x0000_03bc, vlc: 0x0167 },
    KeysymEntry { x11: 0x0000_03bd, vlc: 0x014a },
    KeysymEntry { x11: 0x0000_03bf, vlc: 0x014b },
    KeysymEntry { x11: 0x0000_03c0, vlc: 0x0100 },
    KeysymEntry { x11: 0x0000_03c7, vlc: 0x012e },
    KeysymEntry { x11: 0x0000_03cc, vlc: 0x0116 },
    KeysymEntry { x11: 0x0000_03cf, vlc: 0x012a },
    KeysymEntry { x11: 0x0000_03d1, vlc: 0x0145 },
    KeysymEntry { x11: 0x0000_03d2, vlc: 0x014c },
    KeysymEntry { x11: 0x0000_03d3, vlc: 0x0136 },
    KeysymEntry { x11: 0x0000_03d9, vlc: 0x0172 },
    KeysymEntry { x11: 0x0000_03dd, vlc: 0x0168 },
    KeysymEntry { x11: 0x0000_03de, vlc: 0x016a },
    KeysymEntry { x11: 0x0000_03e0, vlc: 0x0101 },
    KeysymEntry { x11: 0x0000_03e7, vlc: 0x012f },
    KeysymEntry { x11: 0x0000_03ec, vlc: 0x0117 },
    KeysymEntry { x11: 0x0000_03ef, vlc: 0x012b },
    KeysymEntry { x11: 0x0000_03f1, vlc: 0x0146 },
    KeysymEntry { x11: 0x0000_03f2, vlc: 0x014d },
    KeysymEntry { x11: 0x0000_03f3, vlc: 0x0137 },
    KeysymEntry { x11: 0x0000_03f9, vlc: 0x0173 },
    KeysymEntry { x11: 0x0000_03fd, vlc: 0x0169 },
    KeysymEntry { x11: 0x0000_03fe, vlc: 0x016b },
    KeysymEntry { x11: 0x0000_047e, vlc: 0x203e },
    KeysymEntry { x11: 0x0000_04a1, vlc: 0x3002 },
    KeysymEntry { x11: 0x0000_04a2, vlc: 0x300c },
    KeysymEntry { x11: 0x0000_04a3, vlc: 0x300d },
    KeysymEntry { x11: 0x0000_04a4, vlc: 0x3001 },
    KeysymEntry { x11: 0x0000_04a5, vlc: 0x30fb },
    KeysymEntry { x11: 0x0000_04a6, vlc: 0x30f2 },
    KeysymEntry { x11: 0x0000_04a7, vlc: 0x30a1 },
    KeysymEntry { x11: 0x0000_04a8, vlc: 0x30a3 },
    KeysymEntry { x11: 0x0000_04a9, vlc: 0x30a5 },
    KeysymEntry { x11: 0x0000_04aa, vlc: 0x30a7 },
    KeysymEntry { x11: 0x0000_04ab, vlc: 0x30a9 },
    KeysymEntry { x11: 0x0000_04ac, vlc: 0x30e3 },
    KeysymEntry { x11: 0x0000_04ad, vlc: 0x30e5 },
    KeysymEntry { x11: 0x0000_04ae, vlc: 0x30e7 },
    KeysymEntry { x11: 0x0000_04af, vlc: 0x30c3 },
    KeysymEntry { x11: 0x0000_04b0, vlc: 0x30fc },
    KeysymEntry { x11: 0x0000_04b1, vlc: 0x30a2 },
    KeysymEntry { x11: 0x0000_04b2, vlc: 0x30a4 },
    KeysymEntry { x11: 0x0000_04b3, vlc: 0x30a6 },
    KeysymEntry { x11: 0x0000_04b4, vlc: 0x30a8 },
    KeysymEntry { x11: 0x0000_04b5, vlc: 0x30aa },
    KeysymEntry { x11: 0x0000_04b6, vlc: 0x30ab },
    KeysymEntry { x11: 0x0000_04b7, vlc: 0x30ad },
    KeysymEntry { x11: 0x0000_04b8, vlc: 0x30af },
    KeysymEntry { x11: 0x0000_04b9, vlc: 0x30b1 },
    KeysymEntry { x11: 0x0000_04ba, vlc: 0x30b3 },
    KeysymEntry { x11: 0x0000_04bb, vlc: 0x30b5 },
    KeysymEntry { x11: 0x0000_04bc, vlc: 0x30b7 },
    KeysymEntry { x11: 0x0000_04bd, vlc: 0x30b9 },
    KeysymEntry { x11: 0x0000_04be, vlc: 0x30bb },
    KeysymEntry { x11: 0x0000_04bf, vlc: 0x30bd },
    KeysymEntry { x11: 0x0000_04c0, vlc: 0x30bf },
    KeysymEntry { x11: 0x0000_04c1, vlc: 0x30c1 },
    KeysymEntry { x11: 0x0000_04c2, vlc: 0x30c4 },
    KeysymEntry { x11: 0x0000_04c3, vlc: 0x30c6 },
    KeysymEntry { x11: 0x0000_04c4, vlc: 0x30c8 },
    KeysymEntry { x11: 0x0000_04c5, vlc: 0x30ca },
    KeysymEntry { x11: 0x0000_04c6, vlc: 0x30cb },
    KeysymEntry { x11: 0x0000_04c7, vlc: 0x30cc },
    KeysymEntry { x11: 0x0000_04c8, vlc: 0x30cd },
    KeysymEntry { x11: 0x0000_04c9, vlc: 0x30ce },
    KeysymEntry { x11: 0x0000_04ca, vlc: 0x30cf },
    KeysymEntry { x11: 0x0000_04cb, vlc: 0x30d2 },
    KeysymEntry { x11: 0x0000_04cc, vlc: 0x30d5 },
    KeysymEntry { x11: 0x0000_04cd, vlc: 0x30d8 },
    KeysymEntry { x11: 0x0000_04ce, vlc: 0x30db },
    KeysymEntry { x11: 0x0000_04cf, vlc: 0x30de },
    KeysymEntry { x11: 0x0000_04d0, vlc: 0x30df },
    KeysymEntry { x11: 0x0000_04d1, vlc: 0x30e0 },
    KeysymEntry { x11: 0x0000_04d2, vlc: 0x30e1 },
    KeysymEntry { x11: 0x0000_04d3, vlc: 0x30e2 },
    KeysymEntry { x11: 0x0000_04d4, vlc: 0x30e4 },
    KeysymEntry { x11: 0x0000_04d5, vlc: 0x30e6 },
    KeysymEntry { x11: 0x0000_04d6, vlc: 0x30e8 },
    KeysymEntry { x11: 0x0000_04d7, vlc: 0x30e9 },
    KeysymEntry { x11: 0x0000_04d8, vlc: 0x30ea },
    KeysymEntry { x11: 0x0000_04d9, vlc: 0x30eb },
    KeysymEntry { x11: 0x0000_04da, vlc: 0x30ec },
    KeysymEntry { x11: 0x0000_04db, vlc: 0x30ed },
    KeysymEntry { x11: 0x0000_04dc, vlc: 0x30ef },
    KeysymEntry { x11: 0x0000_04dd, vlc: 0x30f3 },
    KeysymEntry { x11: 0x0000_04de, vlc: 0x309b },
    KeysymEntry { x11: 0x0000_04df, vlc: 0x309c },
    KeysymEntry { x11: 0x0000_05ac, vlc: 0x060c },
    KeysymEntry { x11: 0x0000_05bb, vlc: 0x061b },
    KeysymEntry { x11: 0x0000_05bf, vlc: 0x061f },
    KeysymEntry { x11: 0x0000_05c1, vlc: 0x0621 },
    KeysymEntry { x11: 0x0000_05c2, vlc: 0x0622 },
    KeysymEntry { x11: 0x0000_05c3, vlc: 0x0623 },
    KeysymEntry { x11: 0x0000_05c4, vlc: 0x0624 },
    KeysymEntry { x11: 0x0000_05c5, vlc: 0x0625 },
    KeysymEntry { x11: 0x0000_05c6, vlc: 0x0626 },
    KeysymEntry { x11: 0x0000_05c7, vlc: 0x0627 },
    KeysymEntry { x11: 0x0000_05c8, vlc: 0x0628 },
    KeysymEntry { x11: 0x0000_05c9, vlc: 0x0629 },
    KeysymEntry { x11: 0x0000_05ca, vlc: 0x062a },
    KeysymEntry { x11: 0x0000_05cb, vlc: 0x062b },
    KeysymEntry { x11: 0x0000_05cc, vlc: 0x062c },
    KeysymEntry { x11: 0x0000_05cd, vlc: 0x062d },
    KeysymEntry { x11: 0x0000_05ce, vlc: 0x062e },
    KeysymEntry { x11: 0x0000_05cf, vlc: 0x062f },
    KeysymEntry { x11: 0x0000_05d0, vlc: 0x0630 },
    KeysymEntry { x11: 0x0000_05d1, vlc: 0x0631 },
    KeysymEntry { x11: 0x0000_05d2, vlc: 0x0632 },
    KeysymEntry { x11: 0x0000_05d3, vlc: 0x0633 },
    KeysymEntry { x11: 0x0000_05d4, vlc: 0x0634 },
    KeysymEntry { x11: 0x0000_05d5, vlc: 0x0635 },
    KeysymEntry { x11: 0x0000_05d6, vlc: 0x0636 },
    KeysymEntry { x11: 0x0000_05d7, vlc: 0x0637 },
    KeysymEntry { x11: 0x0000_05d8, vlc: 0x0638 },
    KeysymEntry { x11: 0x0000_05d9, vlc: 0x0639 },
    KeysymEntry { x11: 0x0000_05da, vlc: 0x063a },
    KeysymEntry { x11: 0x0000_05e0, vlc: 0x0640 },
    KeysymEntry { x11: 0x0000_05e1, vlc: 0x0641 },
    KeysymEntry { x11: 0x0000_05e2, vlc: 0x0642 },
    KeysymEntry { x11: 0x0000_05e3, vlc: 0x0643 },
    KeysymEntry { x11: 0x0000_05e4, vlc: 0x0644 },
    KeysymEntry { x11: 0x0000_05e5, vlc: 0x0645 },
    KeysymEntry { x11: 0x0000_05e6, vlc: 0x0646 },
    KeysymEntry { x11: 0x0000_05e7, vlc: 0x0647 },
    KeysymEntry { x11: 0x0000_05e8, vlc: 0x0648 },
    KeysymEntry { x11: 0x0000_05e9, vlc: 0x0649 },
    KeysymEntry { x11: 0x0000_05ea, vlc: 0x064a },
    KeysymEntry { x11: 0x0000_05eb, vlc: 0x064b },
    KeysymEntry { x11: 0x0000_05ec, vlc: 0x064c },
    KeysymEntry { x11: 0x0000_05ed, vlc: 0x064d },
    KeysymEntry { x11: 0x0000_05ee, vlc: 0x064e },
    KeysymEntry { x11: 0x0000_05ef, vlc: 0x064f },
    KeysymEntry { x11: 0x0000_05f0, vlc: 0x0650 },
    KeysymEntry { x11: 0x0000_05f1, vlc: 0x0651 },
    KeysymEntry { x11: 0x0000_05f2, vlc: 0x0652 },
    KeysymEntry { x11: 0x0000_06a1, vlc: 0x0452 },
    KeysymEntry { x11: 0x0000_06a2, vlc: 0x0453 },
    KeysymEntry { x11: 0x0000_06a3, vlc: 0x0451 },
    KeysymEntry { x11: 0x0000_06a4, vlc: 0x0454 },
    KeysymEntry { x11: 0x0000_06a5, vlc: 0x0455 },
    KeysymEntry { x11: 0x0000_06a6, vlc: 0x0456 },
    KeysymEntry { x11: 0x0000_06a7, vlc: 0x0457 },
    KeysymEntry { x11: 0x0000_06a8, vlc: 0x0458 },
    KeysymEntry { x11: 0x0000_06a9, vlc: 0x0459 },
    KeysymEntry { x11: 0x0000_06aa, vlc: 0x045a },
    KeysymEntry { x11: 0x0000_06ab, vlc: 0x045b },
    KeysymEntry { x11: 0x0000_06ac, vlc: 0x045c },
    KeysymEntry { x11: 0x0000_06ad, vlc: 0x0491 },
    KeysymEntry { x11: 0x0000_06ae, vlc: 0x045e },
    KeysymEntry { x11: 0x0000_06af, vlc: 0x045f },
    KeysymEntry { x11: 0x0000_06b0, vlc: 0x2116 },
    KeysymEntry { x11: 0x0000_06b1, vlc: 0x0402 },
    KeysymEntry { x11: 0x0000_06b2, vlc: 0x0403 },
    KeysymEntry { x11: 0x0000_06b3, vlc: 0x0401 },
    KeysymEntry { x11: 0x0000_06b4, vlc: 0x0404 },
    KeysymEntry { x11: 0x0000_06b5, vlc: 0x0405 },
    KeysymEntry { x11: 0x0000_06b6, vlc: 0x0406 },
    KeysymEntry { x11: 0x0000_06b7, vlc: 0x0407 },
    KeysymEntry { x11: 0x0000_06b8, vlc: 0x0408 },
    KeysymEntry { x11: 0x0000_06b9, vlc: 0x0409 },
    KeysymEntry { x11: 0x0000_06ba, vlc: 0x040a },
    KeysymEntry { x11: 0x0000_06bb, vlc: 0x040b },
    KeysymEntry { x11: 0x0000_06bc, vlc: 0x040c },
    KeysymEntry { x11: 0x0000_06bd, vlc: 0x0490 },
    KeysymEntry { x11: 0x0000_06be, vlc: 0x040e },
    KeysymEntry { x11: 0x0000_06bf, vlc: 0x040f },
    KeysymEntry { x11: 0x0000_06c0, vlc: 0x044e },
    KeysymEntry { x11: 0x0000_06c1, vlc: 0x0430 },
    KeysymEntry { x11: 0x0000_06c2, vlc: 0x0431 },
    KeysymEntry { x11: 0x0000_06c3, vlc: 0x0446 },
    KeysymEntry { x11: 0x0000_06c4, vlc: 0x0434 },
    KeysymEntry { x11: 0x0000_06c5, vlc: 0x0435 },
    KeysymEntry { x11: 0x0000_06c6, vlc: 0x0444 },
    KeysymEntry { x11: 0x0000_06c7, vlc: 0x0433 },
    KeysymEntry { x11: 0x0000_06c8, vlc: 0x0445 },
    KeysymEntry { x11: 0x0000_06c9, vlc: 0x0438 },
    KeysymEntry { x11: 0x0000_06ca, vlc: 0x0439 },
    KeysymEntry { x11: 0x0000_06cb, vlc: 0x043a },
    KeysymEntry { x11: 0x0000_06cc, vlc: 0x043b },
    KeysymEntry { x11: 0x0000_06cd, vlc: 0x043c },
    KeysymEntry { x11: 0x0000_06ce, vlc: 0x043d },
    KeysymEntry { x11: 0x0000_06cf, vlc: 0x043e },
    KeysymEntry { x11: 0x0000_06d0, vlc: 0x043f },
    KeysymEntry { x11: 0x0000_06d1, vlc: 0x044f },
    KeysymEntry { x11: 0x0000_06d2, vlc: 0x0440 },
    KeysymEntry { x11: 0x0000_06d3, vlc: 0x0441 },
    KeysymEntry { x11: 0x0000_06d4, vlc: 0x0442 },
    KeysymEntry { x11: 0x0000_06d5, vlc: 0x0443 },
    KeysymEntry { x11: 0x0000_06d6, vlc: 0x0436 },
    KeysymEntry { x11: 0x0000_06d7, vlc: 0x0432 },
    KeysymEntry { x11: 0x0000_06d8, vlc: 0x044c },
    KeysymEntry { x11: 0x0000_06d9, vlc: 0x044b },
    KeysymEntry { x11: 0x0000_06da, vlc: 0x0437 },
    KeysymEntry { x11: 0x0000_06db, vlc: 0x0448 },
    KeysymEntry { x11: 0x0000_06dc, vlc: 0x044d },
    KeysymEntry { x11: 0x0000_06dd, vlc: 0x0449 },
    KeysymEntry { x11: 0x0000_06de, vlc: 0x0447 },
    KeysymEntry { x11: 0x0000_06df, vlc: 0x044a },
    KeysymEntry { x11: 0x0000_06e0, vlc: 0x042e },
    KeysymEntry { x11: 0x0000_06e1, vlc: 0x0410 },
    KeysymEntry { x11: 0x0000_06e2, vlc: 0x0411 },
    KeysymEntry { x11: 0x0000_06e3, vlc: 0x0426 },
    KeysymEntry { x11: 0x0000_06e4, vlc: 0x0414 },
    KeysymEntry { x11: 0x0000_06e5, vlc: 0x0415 },
    KeysymEntry { x11: 0x0000_06e6, vlc: 0x0424 },
    KeysymEntry { x11: 0x0000_06e7, vlc: 0x0413 },
    KeysymEntry { x11: 0x0000_06e8, vlc: 0x0425 },
    KeysymEntry { x11: 0x0000_06e9, vlc: 0x0418 },
    KeysymEntry { x11: 0x0000_06ea, vlc: 0x0419 },
    KeysymEntry { x11: 0x0000_06eb, vlc: 0x041a },
    KeysymEntry { x11: 0x0000_06ec, vlc: 0x041b },
    KeysymEntry { x11: 0x0000_06ed, vlc: 0x041c },
    KeysymEntry { x11: 0x0000_06ee, vlc: 0x041d },
    KeysymEntry { x11: 0x0000_06ef, vlc: 0x041e },
    KeysymEntry { x11: 0x0000_06f0, vlc: 0x041f },
    KeysymEntry { x11: 0x0000_06f1, vlc: 0x042f },
    KeysymEntry { x11: 0x0000_06f2, vlc: 0x0420 },
    KeysymEntry { x11: 0x0000_06f3, vlc: 0x0421 },
    KeysymEntry { x11: 0x0000_06f4, vlc: 0x0422 },
    KeysymEntry { x11: 0x0000_06f5, vlc: 0x0423 },
    KeysymEntry { x11: 0x0000_06f6, vlc: 0x0416 },
    KeysymEntry { x11: 0x0000_06f7, vlc: 0x0412 },
    KeysymEntry { x11: 0x0000_06f8, vlc: 0x042c },
    KeysymEntry { x11: 0x0000_06f9, vlc: 0x042b },
    KeysymEntry { x11: 0x0000_06fa, vlc: 0x0417 },
    KeysymEntry { x11: 0x0000_06fb, vlc: 0x0428 },
    KeysymEntry { x11: 0x0000_06fc, vlc: 0x042d },
    KeysymEntry { x11: 0x0000_06fd, vlc: 0x0429 },
    KeysymEntry { x11: 0x0000_06fe, vlc: 0x0427 },
    KeysymEntry { x11: 0x0000_06ff, vlc: 0x042a },
    KeysymEntry { x11: 0x0000_07a1, vlc: 0x0386 },
    KeysymEntry { x11: 0x0000_07a2, vlc: 0x0388 },
    KeysymEntry { x11: 0x0000_07a3, vlc: 0x0389 },
    KeysymEntry { x11: 0x0000_07a4, vlc: 0x038a },
    KeysymEntry { x11: 0x0000_07a5, vlc: 0x03aa },
    KeysymEntry { x11: 0x0000_07a7, vlc: 0x038c },
    KeysymEntry { x11: 0x0000_07a8, vlc: 0x038e },
    KeysymEntry { x11: 0x0000_07a9, vlc: 0x03ab },
    KeysymEntry { x11: 0x0000_07ab, vlc: 0x038f },
    KeysymEntry { x11: 0x0000_07ae, vlc: 0x0385 },
    KeysymEntry { x11: 0x0000_07af, vlc: 0x2015 },
    KeysymEntry { x11: 0x0000_07b1, vlc: 0x03ac },
    KeysymEntry { x11: 0x0000_07b2, vlc: 0x03ad },
    KeysymEntry { x11: 0x0000_07b3, vlc: 0x03ae },
    KeysymEntry { x11: 0x0000_07b4, vlc: 0x03af },
    KeysymEntry { x11: 0x0000_07b5, vlc: 0x03ca },
    KeysymEntry { x11: 0x0000_07b6, vlc: 0x0390 },
    KeysymEntry { x11: 0x0000_07b7, vlc: 0x03cc },
    KeysymEntry { x11: 0x0000_07b8, vlc: 0x03cd },
    KeysymEntry { x11: 0x0000_07b9, vlc: 0x03cb },
    KeysymEntry { x11: 0x0000_07ba, vlc: 0x03b0 },
    KeysymEntry { x11: 0x0000_07bb, vlc: 0x03ce },
    KeysymEntry { x11: 0x0000_07c1, vlc: 0x0391 },
    KeysymEntry { x11: 0x0000_07c2, vlc: 0x0392 },
    KeysymEntry { x11: 0x0000_07c3, vlc: 0x0393 },
    KeysymEntry { x11: 0x0000_07c4, vlc: 0x0394 },
    KeysymEntry { x11: 0x0000_07c5, vlc: 0x0395 },
    KeysymEntry { x11: 0x0000_07c6, vlc: 0x0396 },
    KeysymEntry { x11: 0x0000_07c7, vlc: 0x0397 },
    KeysymEntry { x11: 0x0000_07c8, vlc: 0x0398 },
    KeysymEntry { x11: 0x0000_07c9, vlc: 0x0399 },
    KeysymEntry { x11: 0x0000_07ca, vlc: 0x039a },
    KeysymEntry { x11: 0x0000_07cb, vlc: 0x039b },
    KeysymEntry { x11: 0x0000_07cc, vlc: 0x039c },
    KeysymEntry { x11: 0x0000_07cd, vlc: 0x039d },
    KeysymEntry { x11: 0x0000_07ce, vlc: 0x039e },
    KeysymEntry { x11: 0x0000_07cf, vlc: 0x039f },
    KeysymEntry { x11: 0x0000_07d0, vlc: 0x03a0 },
    KeysymEntry { x11: 0x0000_07d1, vlc: 0x03a1 },
    KeysymEntry { x11: 0x0000_07d2, vlc: 0x03a3 },
    KeysymEntry { x11: 0x0000_07d4, vlc: 0x03a4 },
    KeysymEntry { x11: 0x0000_07d5, vlc: 0x03a5 },
    KeysymEntry { x11: 0x0000_07d6, vlc: 0x03a6 },
    KeysymEntry { x11: 0x0000_07d7, vlc: 0x03a7 },
    KeysymEntry { x11: 0x0000_07d8, vlc: 0x03a8 },
    KeysymEntry { x11: 0x0000_07d9, vlc: 0x03a9 },
    KeysymEntry { x11: 0x0000_07e1, vlc: 0x03b1 },
    KeysymEntry { x11: 0x0000_07e2, vlc: 0x03b2 },
    KeysymEntry { x11: 0x0000_07e3, vlc: 0x03b3 },
    KeysymEntry { x11: 0x0000_07e4, vlc: 0x03b4 },
    KeysymEntry { x11: 0x0000_07e5, vlc: 0x03b5 },
    KeysymEntry { x11: 0x0000_07e6, vlc: 0x03b6 },
    KeysymEntry { x11: 0x0000_07e7, vlc: 0x03b7 },
    KeysymEntry { x11: 0x0000_07e8, vlc: 0x03b8 },
    KeysymEntry { x11: 0x0000_07e9, vlc: 0x03b9 },
    KeysymEntry { x11: 0x0000_07ea, vlc: 0x03ba },
    KeysymEntry { x11: 0x0000_07eb, vlc: 0x03bb },
    KeysymEntry { x11: 0x0000_07ec, vlc: 0x03bc },
    KeysymEntry { x11: 0x0000_07ed, vlc: 0x03bd },
    KeysymEntry { x11: 0x0000_07ee, vlc: 0x03be },
    KeysymEntry { x11: 0x0000_07ef, vlc: 0x03bf },
    KeysymEntry { x11: 0x0000_07f0, vlc: 0x03c0 },
    KeysymEntry { x11: 0x0000_07f1, vlc: 0x03c1 },
    KeysymEntry { x11: 0x0000_07f2, vlc: 0x03c3 },
    KeysymEntry { x11: 0x0000_07f3, vlc: 0x03c2 },
    KeysymEntry { x11: 0x0000_07f4, vlc: 0x03c4 },
    KeysymEntry { x11: 0x0000_07f5, vlc: 0x03c5 },
    KeysymEntry { x11: 0x0000_07f6, vlc: 0x03c6 },
    KeysymEntry { x11: 0x0000_07f7, vlc: 0x03c7 },
    KeysymEntry { x11: 0x0000_07f8, vlc: 0x03c8 },
    KeysymEntry { x11: 0x0000_07f9, vlc: 0x03c9 },
    KeysymEntry { x11: 0x0000_08a1, vlc: 0x23b7 },
    KeysymEntry { x11: 0x0000_08a2, vlc: 0x250c },
    KeysymEntry { x11: 0x0000_08a3, vlc: 0x2500 },
    KeysymEntry { x11: 0x0000_08a4, vlc: 0x2320 },
    KeysymEntry { x11: 0x0000_08a5, vlc: 0x2321 },
    KeysymEntry { x11: 0x0000_08a6, vlc: 0x2502 },
    KeysymEntry { x11: 0x0000_08a7, vlc: 0x23a1 },
    KeysymEntry { x11: 0x0000_08a8, vlc: 0x23a3 },
    KeysymEntry { x11: 0x0000_08a9, vlc: 0x23a4 },
    KeysymEntry { x11: 0x0000_08aa, vlc: 0x23a6 },
    KeysymEntry { x11: 0x0000_08ab, vlc: 0x239b },
    KeysymEntry { x11: 0x0000_08ac, vlc: 0x239d },
    KeysymEntry { x11: 0x0000_08ad, vlc: 0x239e },
    KeysymEntry { x11: 0x0000_08ae, vlc: 0x23a0 },
    KeysymEntry { x11: 0x0000_08af, vlc: 0x23a8 },
    KeysymEntry { x11: 0x0000_08b0, vlc: 0x23ac },
    KeysymEntry { x11: 0x0000_08bc, vlc: 0x2264 },
    KeysymEntry { x11: 0x0000_08bd, vlc: 0x2260 },
    KeysymEntry { x11: 0x0000_08be, vlc: 0x2265 },
    KeysymEntry { x11: 0x0000_08bf, vlc: 0x222b },
    KeysymEntry { x11: 0x0000_08c0, vlc: 0x2234 },
    KeysymEntry { x11: 0x0000_08c1, vlc: 0x221d },
    KeysymEntry { x11: 0x0000_08c2, vlc: 0x221e },
    KeysymEntry { x11: 0x0000_08c5, vlc: 0x2207 },
    KeysymEntry { x11: 0x0000_08c8, vlc: 0x223c },
    KeysymEntry { x11: 0x0000_08c9, vlc: 0x2243 },
    KeysymEntry { x11: 0x0000_08cd, vlc: 0x21d4 },
    KeysymEntry { x11: 0x0000_08ce, vlc: 0x21d2 },
    KeysymEntry { x11: 0x0000_08cf, vlc: 0x2261 },
    KeysymEntry { x11: 0x0000_08d6, vlc: 0x221a },
    KeysymEntry { x11: 0x0000_08da, vlc: 0x2282 },
    KeysymEntry { x11: 0x0000_08db, vlc: 0x2283 },
    KeysymEntry { x11: 0x0000_08dc, vlc: 0x2229 },
    KeysymEntry { x11: 0x0000_08dd, vlc: 0x222a },
    KeysymEntry { x11: 0x0000_08de, vlc: 0x2227 },
    KeysymEntry { x11: 0x0000_08df, vlc: 0x2228 },
    KeysymEntry { x11: 0x0000_08ef, vlc: 0x2202 },
    KeysymEntry { x11: 0x0000_08f6, vlc: 0x0192 },
    KeysymEntry { x11: 0x0000_08fb, vlc: 0x2190 },
    KeysymEntry { x11: 0x0000_08fc, vlc: 0x2191 },
    KeysymEntry { x11: 0x0000_08fd, vlc: 0x2192 },
    KeysymEntry { x11: 0x0000_08fe, vlc: 0x2193 },
    KeysymEntry { x11: 0x0000_09e0, vlc: 0x25c6 },
    KeysymEntry { x11: 0x0000_09e1, vlc: 0x2592 },
    KeysymEntry { x11: 0x0000_09e2, vlc: 0x2409 },
    KeysymEntry { x11: 0x0000_09e3, vlc: 0x240c },
    KeysymEntry { x11: 0x0000_09e4, vlc: 0x240d },
    KeysymEntry { x11: 0x0000_09e5, vlc: 0x240a },
    KeysymEntry { x11: 0x0000_09e8, vlc: 0x2424 },
    KeysymEntry { x11: 0x0000_09e9, vlc: 0x240b },
    KeysymEntry { x11: 0x0000_09ea, vlc: 0x2518 },
    KeysymEntry { x11: 0x0000_09eb, vlc: 0x2510 },
    KeysymEntry { x11: 0x0000_09ec, vlc: 0x250c },
    KeysymEntry { x11: 0x0000_09ed, vlc: 0x2514 },
    KeysymEntry { x11: 0x0000_09ee, vlc: 0x253c },
    KeysymEntry { x11: 0x0000_09ef, vlc: 0x23ba },
    KeysymEntry { x11: 0x0000_09f0, vlc: 0x23bb },
    KeysymEntry { x11: 0x0000_09f1, vlc: 0x2500 },
    KeysymEntry { x11: 0x0000_09f2, vlc: 0x23bc },
    KeysymEntry { x11: 0x0000_09f3, vlc: 0x23bd },
    KeysymEntry { x11: 0x0000_09f4, vlc: 0x251c },
    KeysymEntry { x11: 0x0000_09f5, vlc: 0x2524 },
    KeysymEntry { x11: 0x0000_09f6, vlc: 0x2534 },
    KeysymEntry { x11: 0x0000_09f7, vlc: 0x252c },
    KeysymEntry { x11: 0x0000_09f8, vlc: 0x2502 },
    KeysymEntry { x11: 0x0000_0aa1, vlc: 0x2003 },
    KeysymEntry { x11: 0x0000_0aa2, vlc: 0x2002 },
    KeysymEntry { x11: 0x0000_0aa3, vlc: 0x2004 },
    KeysymEntry { x11: 0x0000_0aa4, vlc: 0x2005 },
    KeysymEntry { x11: 0x0000_0aa5, vlc: 0x2007 },
    KeysymEntry { x11: 0x0000_0aa6, vlc: 0x2008 },
    KeysymEntry { x11: 0x0000_0aa7, vlc: 0x2009 },
    KeysymEntry { x11: 0x0000_0aa8, vlc: 0x200a },
    KeysymEntry { x11: 0x0000_0aa9, vlc: 0x2014 },
    KeysymEntry { x11: 0x0000_0aaa, vlc: 0x2013 },
    KeysymEntry { x11: 0x0000_0aac, vlc: 0x2423 },
    KeysymEntry { x11: 0x0000_0aae, vlc: 0x2026 },
    KeysymEntry { x11: 0x0000_0aaf, vlc: 0x2025 },
    KeysymEntry { x11: 0x0000_0ab0, vlc: 0x2153 },
    KeysymEntry { x11: 0x0000_0ab1, vlc: 0x2154 },
    KeysymEntry { x11: 0x0000_0ab2, vlc: 0x2155 },
    KeysymEntry { x11: 0x0000_0ab3, vlc: 0x2156 },
    KeysymEntry { x11: 0x0000_0ab4, vlc: 0x2157 },
    KeysymEntry { x11: 0x0000_0ab5, vlc: 0x2158 },
    KeysymEntry { x11: 0x0000_0ab6, vlc: 0x2159 },
    KeysymEntry { x11: 0x0000_0ab7, vlc: 0x215a },
    KeysymEntry { x11: 0x0000_0ab8, vlc: 0x2105 },
    KeysymEntry { x11: 0x0000_0abb, vlc: 0x2012 },
    KeysymEntry { x11: 0x0000_0abc, vlc: 0x27e8 },
    KeysymEntry { x11: 0x0000_0abd, vlc: 0x002e },
    KeysymEntry { x11: 0x0000_0abe, vlc: 0x27e9 },
    KeysymEntry { x11: 0x0000_0ac3, vlc: 0x215b },
    KeysymEntry { x11: 0x0000_0ac4, vlc: 0x215c },
    KeysymEntry { x11: 0x0000_0ac5, vlc: 0x215d },
    KeysymEntry { x11: 0x0000_0ac6, vlc: 0x215e },
    KeysymEntry { x11: 0x0000_0ac9, vlc: 0x2122 },
    KeysymEntry { x11: 0x0000_0aca, vlc: 0x2613 },
    KeysymEntry { x11: 0x0000_0acc, vlc: 0x25c1 },
    KeysymEntry { x11: 0x0000_0acd, vlc: 0x25b7 },
    KeysymEntry { x11: 0x0000_0ace, vlc: 0x25cb },
    KeysymEntry { x11: 0x0000_0acf, vlc: 0x25af },
    KeysymEntry { x11: 0x0000_0ad0, vlc: 0x2018 },
    KeysymEntry { x11: 0x0000_0ad1, vlc: 0x2019 },
    KeysymEntry { x11: 0x0000_0ad2, vlc: 0x201c },
    KeysymEntry { x11: 0x0000_0ad3, vlc: 0x201d },
    KeysymEntry { x11: 0x0000_0ad4, vlc: 0x211e },
    KeysymEntry { x11: 0x0000_0ad5, vlc: 0x2030 },
    KeysymEntry { x11: 0x0000_0ad6, vlc: 0x2032 },
    KeysymEntry { x11: 0x0000_0ad7, vlc: 0x2033 },
    KeysymEntry { x11: 0x0000_0ad9, vlc: 0x271d },
    KeysymEntry { x11: 0x0000_0adb, vlc: 0x25ac },
    KeysymEntry { x11: 0x0000_0adc, vlc: 0x25c0 },
    KeysymEntry { x11: 0x0000_0add, vlc: 0x25b6 },
    KeysymEntry { x11: 0x0000_0ade, vlc: 0x25cf },
    KeysymEntry { x11: 0x0000_0adf, vlc: 0x25ae },
    KeysymEntry { x11: 0x0000_0ae0, vlc: 0x25e6 },
    KeysymEntry { x11: 0x0000_0ae1, vlc: 0x25ab },
    KeysymEntry { x11: 0x0000_0ae2, vlc: 0x25ad },
    KeysymEntry { x11: 0x0000_0ae3, vlc: 0x25b3 },
    KeysymEntry { x11: 0x0000_0ae4, vlc: 0x25bd },
    KeysymEntry { x11: 0x0000_0ae5, vlc: 0x2606 },
    KeysymEntry { x11: 0x0000_0ae6, vlc: 0x2022 },
    KeysymEntry { x11: 0x0000_0ae7, vlc: 0x25aa },
    KeysymEntry { x11: 0x0000_0ae8, vlc: 0x25b2 },
    KeysymEntry { x11: 0x0000_0ae9, vlc: 0x25bc },
    KeysymEntry { x11: 0x0000_0aea, vlc: 0x261c },
    KeysymEntry { x11: 0x0000_0aeb, vlc: 0x261e },
    KeysymEntry { x11: 0x0000_0aec, vlc: 0x2663 },
    KeysymEntry { x11: 0x0000_0aed, vlc: 0x2666 },
    KeysymEntry { x11: 0x0000_0aee, vlc: 0x2665 },
    KeysymEntry { x11: 0x0000_0af0, vlc: 0x2720 },
    KeysymEntry { x11: 0x0000_0af1, vlc: 0x2020 },
    KeysymEntry { x11: 0x0000_0af2, vlc: 0x2021 },
    KeysymEntry { x11: 0x0000_0af3, vlc: 0x2713 },
    KeysymEntry { x11: 0x0000_0af4, vlc: 0x2717 },
    KeysymEntry { x11: 0x0000_0af5, vlc: 0x266f },
    KeysymEntry { x11: 0x0000_0af6, vlc: 0x266d },
    KeysymEntry { x11: 0x0000_0af7, vlc: 0x2642 },
    KeysymEntry { x11: 0x0000_0af8, vlc: 0x2640 },
    KeysymEntry { x11: 0x0000_0af9, vlc: 0x260e },
    KeysymEntry { x11: 0x0000_0afa, vlc: 0x2315 },
    KeysymEntry { x11: 0x0000_0afb, vlc: 0x2117 },
    KeysymEntry { x11: 0x0000_0afc, vlc: 0x2038 },
    KeysymEntry { x11: 0x0000_0afd, vlc: 0x201a },
    KeysymEntry { x11: 0x0000_0afe, vlc: 0x201e },
    KeysymEntry { x11: 0x0000_0ba3, vlc: 0x003c },
    KeysymEntry { x11: 0x0000_0ba6, vlc: 0x003e },
    KeysymEntry { x11: 0x0000_0ba8, vlc: 0x2228 },
    KeysymEntry { x11: 0x0000_0ba9, vlc: 0x2227 },
    KeysymEntry { x11: 0x0000_0bc0, vlc: 0x00af },
    KeysymEntry { x11: 0x0000_0bc2, vlc: 0x22a4 },
    KeysymEntry { x11: 0x0000_0bc3, vlc: 0x2229 },
    KeysymEntry { x11: 0x0000_0bc4, vlc: 0x230a },
    KeysymEntry { x11: 0x0000_0bc6, vlc: 0x005f },
    KeysymEntry { x11: 0x0000_0bca, vlc: 0x2218 },
    KeysymEntry { x11: 0x0000_0bcc, vlc: 0x2395 },
    KeysymEntry { x11: 0x0000_0bce, vlc: 0x22a5 },
    KeysymEntry { x11: 0x0000_0bcf, vlc: 0x25cb },
    KeysymEntry { x11: 0x0000_0bd3, vlc: 0x2308 },
    KeysymEntry { x11: 0x0000_0bd6, vlc: 0x222a },
    KeysymEntry { x11: 0x0000_0bd8, vlc: 0x2283 },
    KeysymEntry { x11: 0x0000_0bda, vlc: 0x2282 },
    KeysymEntry { x11: 0x0000_0bdc, vlc: 0x22a3 },
    KeysymEntry { x11: 0x0000_0bfc, vlc: 0x22a2 },
    KeysymEntry { x11: 0x0000_0cdf, vlc: 0x2017 },
    KeysymEntry { x11: 0x0000_0ce0, vlc: 0x05d0 },
    KeysymEntry { x11: 0x0000_0ce1, vlc: 0x05d1 },
    KeysymEntry { x11: 0x0000_0ce2, vlc: 0x05d2 },
    KeysymEntry { x11: 0x0000_0ce3, vlc: 0x05d3 },
    KeysymEntry { x11: 0x0000_0ce4, vlc: 0x05d4 },
    KeysymEntry { x11: 0x0000_0ce5, vlc: 0x05d5 },
    KeysymEntry { x11: 0x0000_0ce6, vlc: 0x05d6 },
    KeysymEntry { x11: 0x0000_0ce7, vlc: 0x05d7 },
    KeysymEntry { x11: 0x0000_0ce8, vlc: 0x05d8 },
    KeysymEntry { x11: 0x0000_0ce9, vlc: 0x05d9 },
    KeysymEntry { x11: 0x0000_0cea, vlc: 0x05da },
    KeysymEntry { x11: 0x0000_0ceb, vlc: 0x05db },
    KeysymEntry { x11: 0x0000_0cec, vlc: 0x05dc },
    KeysymEntry { x11: 0x0000_0ced, vlc: 0x05dd },
    KeysymEntry { x11: 0x0000_0cee, vlc: 0x05de },
    KeysymEntry { x11: 0x0000_0cef, vlc: 0x05df },
    KeysymEntry { x11: 0x0000_0cf0, vlc: 0x05e0 },
    KeysymEntry { x11: 0x0000_0cf1, vlc: 0x05e1 },
    KeysymEntry { x11: 0x0000_0cf2, vlc: 0x05e2 },
    KeysymEntry { x11: 0x0000_0cf3, vlc: 0x05e3 },
    KeysymEntry { x11: 0x0000_0cf4, vlc: 0x05e4 },
    KeysymEntry { x11: 0x0000_0cf5, vlc: 0x05e5 },
    KeysymEntry { x11: 0x0000_0cf6, vlc: 0x05e6 },
    KeysymEntry { x11: 0x0000_0cf7, vlc: 0x05e7 },
    KeysymEntry { x11: 0x0000_0cf8, vlc: 0x05e8 },
    KeysymEntry { x11: 0x0000_0cf9, vlc: 0x05e9 },
    KeysymEntry { x11: 0x0000_0cfa, vlc: 0x05ea },
    KeysymEntry { x11: 0x0000_0da1, vlc: 0x0e01 },
    KeysymEntry { x11: 0x0000_0da2, vlc: 0x0e02 },
    KeysymEntry { x11: 0x0000_0da3, vlc: 0x0e03 },
    KeysymEntry { x11: 0x0000_0da4, vlc: 0x0e04 },
    KeysymEntry { x11: 0x0000_0da5, vlc: 0x0e05 },
    KeysymEntry { x11: 0x0000_0da6, vlc: 0x0e06 },
    KeysymEntry { x11: 0x0000_0da7, vlc: 0x0e07 },
    KeysymEntry { x11: 0x0000_0da8, vlc: 0x0e08 },
    KeysymEntry { x11: 0x0000_0da9, vlc: 0x0e09 },
    KeysymEntry { x11: 0x0000_0daa, vlc: 0x0e0a },
    KeysymEntry { x11: 0x0000_0dab, vlc: 0x0e0b },
    KeysymEntry { x11: 0x0000_0dac, vlc: 0x0e0c },
    KeysymEntry { x11: 0x0000_0dad, vlc: 0x0e0d },
    KeysymEntry { x11: 0x0000_0dae, vlc: 0x0e0e },
    KeysymEntry { x11: 0x0000_0daf, vlc: 0x0e0f },
    KeysymEntry { x11: 0x0000_0db0, vlc: 0x0e10 },
    KeysymEntry { x11: 0x0000_0db1, vlc: 0x0e11 },
    KeysymEntry { x11: 0x0000_0db2, vlc: 0x0e12 },
    KeysymEntry { x11: 0x0000_0db3, vlc: 0x0e13 },
    KeysymEntry { x11: 0x0000_0db4, vlc: 0x0e14 },
    KeysymEntry { x11: 0x0000_0db5, vlc: 0x0e15 },
    KeysymEntry { x11: 0x0000_0db6, vlc: 0x0e16 },
    KeysymEntry { x11: 0x0000_0db7, vlc: 0x0e17 },
    KeysymEntry { x11: 0x0000_0db8, vlc: 0x0e18 },
    KeysymEntry { x11: 0x0000_0db9, vlc: 0x0e19 },
    KeysymEntry { x11: 0x0000_0dba, vlc: 0x0e1a },
    KeysymEntry { x11: 0x0000_0dbb, vlc: 0x0e1b },
    KeysymEntry { x11: 0x0000_0dbc, vlc: 0x0e1c },
    KeysymEntry { x11: 0x0000_0dbd, vlc: 0x0e1d },
    KeysymEntry { x11: 0x0000_0dbe, vlc: 0x0e1e },
    KeysymEntry { x11: 0x0000_0dbf, vlc: 0x0e1f },
    KeysymEntry { x11: 0x0000_0dc0, vlc: 0x0e20 },
    KeysymEntry { x11: 0x0000_0dc1, vlc: 0x0e21 },
    KeysymEntry { x11: 0x0000_0dc2, vlc: 0x0e22 },
    KeysymEntry { x11: 0x0000_0dc3, vlc: 0x0e23 },
    KeysymEntry { x11: 0x0000_0dc4, vlc: 0x0e24 },
    KeysymEntry { x11: 0x0000_0dc5, vlc: 0x0e25 },
    KeysymEntry { x11: 0x0000_0dc6, vlc: 0x0e26 },
    KeysymEntry { x11: 0x0000_0dc7, vlc: 0x0e27 },
    KeysymEntry { x11: 0x0000_0dc8, vlc: 0x0e28 },
    KeysymEntry { x11: 0x0000_0dc9, vlc: 0x0e29 },
    KeysymEntry { x11: 0x0000_0dca, vlc: 0x0e2a },
    KeysymEntry { x11: 0x0000_0dcb, vlc: 0x0e2b },
    KeysymEntry { x11: 0x0000_0dcc, vlc: 0x0e2c },
    KeysymEntry { x11: 0x0000_0dcd, vlc: 0x0e2d },
    KeysymEntry { x11: 0x0000_0dce, vlc: 0x0e2e },
    KeysymEntry { x11: 0x0000_0dcf, vlc: 0x0e2f },
    KeysymEntry { x11: 0x0000_0dd0, vlc: 0x0e30 },
    KeysymEntry { x11: 0x0000_0dd1, vlc: 0x0e31 },
    KeysymEntry { x11: 0x0000_0dd2, vlc: 0x0e32 },
    KeysymEntry { x11: 0x0000_0dd3, vlc: 0x0e33 },
    KeysymEntry { x11: 0x0000_0dd4, vlc: 0x0e34 },
    KeysymEntry { x11: 0x0000_0dd5, vlc: 0x0e35 },
    KeysymEntry { x11: 0x0000_0dd6, vlc: 0x0e36 },
    KeysymEntry { x11: 0x0000_0dd7, vlc: 0x0e37 },
    KeysymEntry { x11: 0x0000_0dd8, vlc: 0x0e38 },
    KeysymEntry { x11: 0x0000_0dd9, vlc: 0x0e39 },
    KeysymEntry { x11: 0x0000_0dda, vlc: 0x0e3a },
    KeysymEntry { x11: 0x0000_0ddf, vlc: 0x0e3f },
    KeysymEntry { x11: 0x0000_0de0, vlc: 0x0e40 },
    KeysymEntry { x11: 0x0000_0de1, vlc: 0x0e41 },
    KeysymEntry { x11: 0x0000_0de2, vlc: 0x0e42 },
    KeysymEntry { x11: 0x0000_0de3, vlc: 0x0e43 },
    KeysymEntry { x11: 0x0000_0de4, vlc: 0x0e44 },
    KeysymEntry { x11: 0x0000_0de5, vlc: 0x0e45 },
    KeysymEntry { x11: 0x0000_0de6, vlc: 0x0e46 },
    KeysymEntry { x11: 0x0000_0de7, vlc: 0x0e47 },
    KeysymEntry { x11: 0x0000_0de8, vlc: 0x0e48 },
    KeysymEntry { x11: 0x0000_0de9, vlc: 0x0e49 },
    KeysymEntry { x11: 0x0000_0dea, vlc: 0x0e4a },
    KeysymEntry { x11: 0x0000_0deb, vlc: 0x0e4b },
    KeysymEntry { x11: 0x0000_0dec, vlc: 0x0e4c },
    KeysymEntry { x11: 0x0000_0ded, vlc: 0x0e4d },
    KeysymEntry { x11: 0x0000_0df0, vlc: 0x0e50 },
    KeysymEntry { x11: 0x0000_0df1, vlc: 0x0e51 },
    KeysymEntry { x11: 0x0000_0df2, vlc: 0x0e52 },
    KeysymEntry { x11: 0x0000_0df3, vlc: 0x0e53 },
    KeysymEntry { x11: 0x0000_0df4, vlc: 0x0e54 },
    KeysymEntry { x11: 0x0000_0df5, vlc: 0x0e55 },
    KeysymEntry { x11: 0x0000_0df6, vlc: 0x0e56 },
    KeysymEntry { x11: 0x0000_0df7, vlc: 0x0e57 },
    KeysymEntry { x11: 0x0000_0df8, vlc: 0x0e58 },
    KeysymEntry { x11: 0x0000_0df9, vlc: 0x0e59 },
    KeysymEntry { x11: 0x0000_0eff, vlc: 0x20a9 },
    KeysymEntry { x11: 0x0000_13bc, vlc: 0x0152 },
    KeysymEntry { x11: 0x0000_13bd, vlc: 0x0153 },
    KeysymEntry { x11: 0x0000_13be, vlc: 0x0178 },
    KeysymEntry { x11: 0x0000_20ac, vlc: 0x20ac },
];

/// Comparator matching `keysymcmp` in `modules/video_output/xcb/xkb.c`.
pub fn keysymcmp(a: u32, b: u32) -> Ordering {
    a.cmp(&b)
}

/// Converts an X11/XKB keysym into its VLC keycode without modifier flags
/// (`vlc_xkb_convert_keysym` in `modules/video_output/xcb/xkb.c`).
pub fn vlc_xkb_convert_keysym(sym: XkbKeysym) -> VlcKeycode {
    // X11 Latin-1 range (0x0000..=0x00ff; 0x0000 == XKB_KEY_NoSymbol == KEY_UNSET)
    if sym <= 0x00FF {
        return sym;
    }
    // X11 Unicode range (0x01000100..=0x0110ffff)
    if (0x0100_0100..=0x0110_FFFF).contains(&sym) {
        return sym - 0x0100_0000;
    }
    // Special keys
    if let Ok(idx) = SPECIAL_KEYSYMS.binary_search_by(|e| keysymcmp(e.x11, sym)) {
        return SPECIAL_KEYSYMS[idx].vlc;
    }
    // Legacy X11 symbols outside the Unicode range
    if let Ok(idx) = LEGACY_KEYSYMS.binary_search_by(|e| keysymcmp(e.x11, sym)) {
        return LEGACY_KEYSYMS[idx].vlc;
    }

    KEY_UNSET
}

/// Pure-Rust representation of `struct xkb_state` for `vlc_xkb_get_one`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XkbState {
    keymap: HashMap<XkbKeycode, XkbKeysym>,
    effective_mods: HashSet<String>,
}

impl XkbState {
    /// Creates an empty `XkbState` with no key bindings or active modifiers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a keycode to an X11/XKB keysym.
    pub fn bind_keycode(&mut self, keycode: XkbKeycode, keysym: XkbKeysym) {
        self.keymap.insert(keycode, keysym);
    }

    /// Removes the keysym binding for `keycode`, returning the previous keysym if present.
    pub fn unbind_keycode(&mut self, keycode: XkbKeycode) -> Option<XkbKeysym> {
        self.keymap.remove(&keycode)
    }

    /// Looks up the single keysym associated with `keycode` (`xkb_state_key_get_one_sym`).
    pub fn key_get_one_sym(&self, keycode: XkbKeycode) -> XkbKeysym {
        self.keymap.get(&keycode).copied().unwrap_or(XKB_KEY_NO_SYMBOL)
    }

    /// Sets whether an effective XKB modifier is active.
    pub fn set_modifier_active(&mut self, name: impl Into<String>, active: bool) {
        let name = name.into();
        if active {
            self.effective_mods.insert(name);
        } else {
            self.effective_mods.remove(&name);
        }
    }

    /// Checks whether an effective modifier is active (`xkb_state_mod_name_is_active`).
    pub fn mod_name_is_active(&self, name: &str) -> bool {
        self.effective_mods.contains(name)
    }

    /// Resolves `keycode` into a VLC keycode, returning [`VlcError::NotFound`] when unmapped.
    pub fn get_one(&self, keycode: XkbKeycode) -> VlcResult<VlcKeycode> {
        let vk = vlc_xkb_get_one(self, keycode);
        if vk == KEY_UNSET {
            Err(VlcError::NotFound(format!("unmapped XKB keycode {keycode}")))
        } else {
            Ok(vk)
        }
    }
}

/// Lowercases a Unicode code point in `[0, 0x110000)` matching C `towlower(vk)`.
fn towlower_codepoint(vk: VlcKeycode) -> VlcKeycode {
    if vk < 0x0011_0000 {
        if let Some(ch) = char::from_u32(vk) {
            let mut lower = ch.to_lowercase();
            if let (Some(first), None) = (lower.next(), lower.next()) {
                return first as u32;
            }
        }
    }
    vk
}

/// Translates `keycode` in `state` to a VLC keycode with active modifier flags
/// (`vlc_xkb_get_one` in `modules/video_output/xcb/xkb.c`).
pub fn vlc_xkb_get_one(state: &XkbState, keycode: XkbKeycode) -> VlcKeycode {
    let keysym = state.key_get_one_sym(keycode);
    let mut vk = vlc_xkb_convert_keysym(keysym);

    if vk != KEY_UNSET {
        if vk < 0x0011_0000 {
            vk = towlower_codepoint(vk);
        }
        for modifier in MODIFIERS {
            if state.mod_name_is_active(modifier.name) {
                vk |= modifier.mask;
            }
        }
    }

    vk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_tables_are_strictly_ascending() {
        assert!(SPECIAL_KEYSYMS.windows(2).all(|w| w[0].x11 < w[1].x11));
        assert!(LEGACY_KEYSYMS.windows(2).all(|w| w[0].x11 < w[1].x11));
    }

    #[test]
    fn converts_latin1_and_unicode_ranges() {
        assert_eq!(vlc_xkb_convert_keysym(XKB_KEY_NO_SYMBOL), KEY_UNSET);
        assert_eq!(vlc_xkb_convert_keysym(b'A' as u32), b'A' as u32);
        assert_eq!(vlc_xkb_convert_keysym(0x00FF), 0x00FF);
        assert_eq!(vlc_xkb_convert_keysym(0x0100_0100), 0x0100);
        assert_eq!(vlc_xkb_convert_keysym(0x0100_03A9), 0x03A9);
        assert_eq!(vlc_xkb_convert_keysym(0x0110_FFFF), 0x0010_FFFF);
        assert_eq!(vlc_xkb_convert_keysym(0x0100_00FF), KEY_UNSET);
        assert_eq!(vlc_xkb_convert_keysym(0x0111_0000), KEY_UNSET);
    }

    #[test]
    fn converts_special_keypad_function_and_xf86_keysyms() {
        assert_eq!(vlc_xkb_convert_keysym(0xFF08), KEY_BACKSPACE);
        assert_eq!(vlc_xkb_convert_keysym(0xFF0D), KEY_ENTER);
        assert_eq!(vlc_xkb_convert_keysym(0xFF80), ' ' as u32);
        assert_eq!(vlc_xkb_convert_keysym(0xFFB5), '5' as u32);
        assert_eq!(vlc_xkb_convert_keysym(0xFFBE), KEY_F1);
        assert_eq!(vlc_xkb_convert_keysym(0xFFCA), key_f(13));
        assert_eq!(vlc_xkb_convert_keysym(0xFFE0), key_f(35));
        assert_eq!(vlc_xkb_convert_keysym(0xFFFF), KEY_DELETE);
        assert_eq!(vlc_xkb_convert_keysym(0x1008_FF02), KEY_BRIGHTNESS_UP);
        assert_eq!(vlc_xkb_convert_keysym(0x1008_FF12), KEY_VOLUME_MUTE);
        assert_eq!(vlc_xkb_convert_keysym(0x1008_FF73), KEY_BROWSER_REFRESH);
        assert_eq!(vlc_xkb_convert_keysym(0x1008_FFA2), KEY_MEDIA_MENU);
    }

    #[test]
    fn converts_legacy_x11_keysyms() {
        assert_eq!(vlc_xkb_convert_keysym(0x01A1), 0x0104); // XK_Aogonek
        assert_eq!(vlc_xkb_convert_keysym(0x06E1), 0x0410); // XK_Cyrillic_A
        assert_eq!(vlc_xkb_convert_keysym(0x07D9), 0x03A9); // XK_Greek_OMEGA
        assert_eq!(vlc_xkb_convert_keysym(0x0DA1), 0x0E01); // XK_Thai_kokai
        assert_eq!(vlc_xkb_convert_keysym(0x20AC), 0x20AC); // XK_EuroSign
    }

    #[test]
    fn vlc_xkb_get_one_lowercases_and_applies_modifiers() {
        let mut state = XkbState::new();
        assert_eq!(vlc_xkb_get_one(&state, 10), KEY_UNSET);
        assert!(matches!(state.get_one(10), Err(VlcError::NotFound(_))));

        state.bind_keycode(24, b'Q' as u32);
        state.bind_keycode(25, 0x07D9); // XK_Greek_OMEGA -> U+03A9 -> U+03C9
        state.bind_keycode(26, 0xFFC9); // XK_F12 (above 0x110000, not lowercased)
        state.set_modifier_active(XKB_MOD_NAME_CTRL, true);
        state.set_modifier_active(XKB_MOD_NAME_SHIFT, true);
        state.set_modifier_active(XKB_MOD_NAME_ALT, true);
        state.set_modifier_active(XKB_MOD_NAME_LOGO, true);

        let all_mods = KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT | KEY_MODIFIER_ALT | KEY_MODIFIER_META;
        assert_eq!(vlc_xkb_get_one(&state, 24), (b'q' as u32) | all_mods);
        assert_eq!(vlc_xkb_get_one(&state, 25), 0x03C9 | all_mods);
        assert_eq!(vlc_xkb_get_one(&state, 26), KEY_F12 | all_mods);
        assert_eq!(vlc_xkb_get_one(&state, 99), KEY_UNSET);
    }
}
