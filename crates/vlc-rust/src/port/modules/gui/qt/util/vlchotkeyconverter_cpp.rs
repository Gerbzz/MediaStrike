//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlchotkeyconverter.cpp`
//! (and its associated declarations in `vlchotkeyconverter.hpp` and keycodes from
//! `include/vlc_actions.h` / `src/misc/actions.c`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/vlchotkeyconverter.cpp`
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (VLC authors and VideoLAN)
//!
//! Provides Qt-to-VLC hotkey conversion (`qt_key_modifiers_to_vlc`, `qt_event_to_vlc_key`),
//! VLC keycode-to-string formatting (`vlc_keycode2str`, `vlc_key_to_string`), and
//! `WheelToVLCConverter` for accumulating fractional mouse-wheel deltas into discrete
//! VLC wheel hotkey events.

use std::ops::{Add, AddAssign, BitAnd, BitOr, BitOrAssign};

#[allow(unused_imports)]
use crate::prelude::*;

// ============================================================================
// VLC Key & Modifier Constants (from `include/vlc_actions.h`)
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

pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: u32 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: u32 = 0x00F3_0000;

// ============================================================================
// Qt Value Types, Key Constants & Event Abstractions
// ============================================================================

/// Qt keyboard modifier flags (`Qt::KeyboardModifiers`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtModifiers(pub u32);

impl QtModifiers {
    pub const NONE: Self = Self(0x0000_0000);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);
    pub const KEYPAD: Self = Self(0x2000_0000);
    pub const GROUP_SWITCH: Self = Self(0x4000_0000);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for QtModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for QtModifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for QtModifiers {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Qt mouse button flags (`Qt::MouseButtons`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtMouseButtons(pub u32);

impl QtMouseButtons {
    pub const NONE: Self = Self(0x0000_0000);
    pub const LEFT: Self = Self(0x0000_0001);
    pub const RIGHT: Self = Self(0x0000_0002);
    pub const MIDDLE: Self = Self(0x0000_0004);
    pub const BACK: Self = Self(0x0000_0008);
    pub const FORWARD: Self = Self(0x0000_0010);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

impl BitOr for QtMouseButtons {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// Qt orientation flags (`Qt::Orientations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QtOrientations(pub u8);

impl QtOrientations {
    pub const NONE: Self = Self(0x0);
    pub const HORIZONTAL: Self = Self(0x1);
    pub const VERTICAL: Self = Self(0x2);

    pub const fn bits(self) -> u8 {
        self.0
    }
}

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPoint {
    pub x: i32,
    pub y: i32,
}

impl QPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

impl Add for QPoint {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x.wrapping_add(rhs.x),
            y: self.y.wrapping_add(rhs.y),
        }
    }
}

impl AddAssign for QPoint {
    fn add_assign(&mut self, rhs: Self) {
        self.x = self.x.wrapping_add(rhs.x);
        self.y = self.y.wrapping_add(rhs.y);
    }
}

/// Standard `Qt::Key` values matching `<QtCore/qnamespace.h>`.
#[allow(non_upper_case_globals)]
pub mod qt_key {
    pub const Key_Escape: i32 = 0x0100_0000;
    pub const Key_Tab: i32 = 0x0100_0001;
    pub const Key_Backtab: i32 = 0x0100_0002;
    pub const Key_Backspace: i32 = 0x0100_0003;
    pub const Key_Return: i32 = 0x0100_0004;
    pub const Key_Enter: i32 = 0x0100_0005;
    pub const Key_Insert: i32 = 0x0100_0006;
    pub const Key_Delete: i32 = 0x0100_0007;
    pub const Key_Pause: i32 = 0x0100_0008;
    pub const Key_Print: i32 = 0x0100_0009;
    pub const Key_Home: i32 = 0x0100_0010;
    pub const Key_End: i32 = 0x0100_0011;
    pub const Key_Left: i32 = 0x0100_0012;
    pub const Key_Up: i32 = 0x0100_0013;
    pub const Key_Right: i32 = 0x0100_0014;
    pub const Key_Down: i32 = 0x0100_0015;
    pub const Key_PageUp: i32 = 0x0100_0016;
    pub const Key_PageDown: i32 = 0x0100_0017;

    pub const Key_F1: i32 = 0x0100_0030;
    pub const Key_F2: i32 = 0x0100_0031;
    pub const Key_F3: i32 = 0x0100_0032;
    pub const Key_F4: i32 = 0x0100_0033;
    pub const Key_F5: i32 = 0x0100_0034;
    pub const Key_F6: i32 = 0x0100_0035;
    pub const Key_F7: i32 = 0x0100_0036;
    pub const Key_F8: i32 = 0x0100_0037;
    pub const Key_F9: i32 = 0x0100_0038;
    pub const Key_F10: i32 = 0x0100_0039;
    pub const Key_F11: i32 = 0x0100_003A;
    pub const Key_F12: i32 = 0x0100_003B;
    pub const Key_F13: i32 = 0x0100_003C;
    pub const Key_F14: i32 = 0x0100_003D;
    pub const Key_F15: i32 = 0x0100_003E;
    pub const Key_F16: i32 = 0x0100_003F;
    pub const Key_F17: i32 = 0x0100_0040;
    pub const Key_F18: i32 = 0x0100_0041;
    pub const Key_F19: i32 = 0x0100_0042;
    pub const Key_F20: i32 = 0x0100_0043;
    pub const Key_F21: i32 = 0x0100_0044;
    pub const Key_F22: i32 = 0x0100_0045;
    pub const Key_F23: i32 = 0x0100_0046;
    pub const Key_F24: i32 = 0x0100_0047;
    pub const Key_F25: i32 = 0x0100_0048;
    pub const Key_F26: i32 = 0x0100_0049;
    pub const Key_F27: i32 = 0x0100_004A;
    pub const Key_F28: i32 = 0x0100_004B;
    pub const Key_F29: i32 = 0x0100_004C;
    pub const Key_F30: i32 = 0x0100_004D;
    pub const Key_F31: i32 = 0x0100_004E;
    pub const Key_F32: i32 = 0x0100_004F;
    pub const Key_F33: i32 = 0x0100_0050;
    pub const Key_F34: i32 = 0x0100_0051;
    pub const Key_F35: i32 = 0x0100_0052;

    pub const Key_Menu: i32 = 0x0100_0055;
    pub const Key_Back: i32 = 0x0100_0061;
    pub const Key_Forward: i32 = 0x0100_0062;
    pub const Key_Stop: i32 = 0x0100_0063;
    pub const Key_Refresh: i32 = 0x0100_0064;
    pub const Key_VolumeDown: i32 = 0x0100_0070;
    pub const Key_VolumeMute: i32 = 0x0100_0071;
    pub const Key_VolumeUp: i32 = 0x0100_0072;
    pub const Key_MediaPlay: i32 = 0x0100_0080;
    pub const Key_MediaStop: i32 = 0x0100_0081;
    pub const Key_MediaPrevious: i32 = 0x0100_0082;
    pub const Key_MediaNext: i32 = 0x0100_0083;
    pub const Key_HomePage: i32 = 0x0100_0090;
    pub const Key_Favorites: i32 = 0x0100_0091;
    pub const Key_Search: i32 = 0x0100_0092;
    pub const Key_Reload: i32 = 0x0100_00E6;
}

/// Trait modeling `QInputEvent::modifiers()`.
pub trait QInputEvent {
    fn modifiers(&self) -> QtModifiers;
}

/// Keyboard event (`QKeyEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QKeyEvent {
    pub key: i32,
    pub modifiers: QtModifiers,
}

impl QKeyEvent {
    pub const fn new(key: i32, modifiers: QtModifiers) -> Self {
        Self { key, modifiers }
    }

    pub const fn key(&self) -> i32 {
        self.key
    }
}

impl QInputEvent for QKeyEvent {
    fn modifiers(&self) -> QtModifiers {
        self.modifiers
    }
}

/// Scroll phase (`Qt::ScrollPhase`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScrollPhase {
    #[default]
    NoScrollPhase,
    ScrollBegin,
    ScrollUpdate,
    ScrollEnd,
    ScrollMomentum,
}

/// Mouse wheel event (`QWheelEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QWheelEvent {
    pub pixel_delta: QPoint,
    pub angle_delta: QPoint,
    pub buttons: QtMouseButtons,
    pub modifiers: QtModifiers,
    pub phase: ScrollPhase,
    pub inverted: bool,
}

impl QWheelEvent {
    /// Standard Qt wheel step delta (`QWheelEvent::DefaultDeltasPerStep == 120`).
    pub const DEFAULT_DELTAS_PER_STEP: i32 = 120;

    pub const fn new(
        pixel_delta: QPoint,
        angle_delta: QPoint,
        buttons: QtMouseButtons,
        modifiers: QtModifiers,
        phase: ScrollPhase,
        inverted: bool,
    ) -> Self {
        Self {
            pixel_delta,
            angle_delta,
            buttons,
            modifiers,
            phase,
            inverted,
        }
    }

    pub const fn pixel_delta(&self) -> QPoint {
        self.pixel_delta
    }

    pub const fn angle_delta(&self) -> QPoint {
        self.angle_delta
    }

    pub const fn buttons(&self) -> QtMouseButtons {
        self.buttons
    }

    pub const fn inverted(&self) -> bool {
        self.inverted
    }
}

impl QInputEvent for QWheelEvent {
    fn modifiers(&self) -> QtModifiers {
        self.modifiers
    }
}

/// Property-bag representation of a QML `QQuickWheelEvent`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QmlWheelEvent {
    pub class_name: String,
    pub pixel_delta: QPoint,
    pub angle_delta: QPoint,
    pub buttons: i32,
    pub modifiers: i32,
    pub inverted: bool,
}

impl QmlWheelEvent {
    pub fn new(
        pixel_delta: QPoint,
        angle_delta: QPoint,
        buttons: i32,
        modifiers: i32,
        inverted: bool,
    ) -> Self {
        Self {
            class_name: "QQuickWheelEvent".to_string(),
            pixel_delta,
            angle_delta,
            buttons,
            modifiers,
            inverted,
        }
    }
}

// ============================================================================
// Hotkeys Converters
// ============================================================================

/// Convert Qt keyboard modifiers on an input event into VLC `KEY_MODIFIER_*` bits.
pub fn qt_key_modifiers_to_vlc<E: QInputEvent + ?Sized>(e: &E) -> u32 {
    let mut key_modifiers: u32 = 0;
    let mods = e.modifiers();
    if mods.contains(QtModifiers::SHIFT) {
        key_modifiers |= KEY_MODIFIER_SHIFT;
    }
    if mods.contains(QtModifiers::ALT) {
        key_modifiers |= KEY_MODIFIER_ALT;
    }
    if mods.contains(QtModifiers::CONTROL) {
        key_modifiers |= KEY_MODIFIER_CTRL;
    }
    if mods.contains(QtModifiers::META) {
        key_modifiers |= KEY_MODIFIER_META;
    }
    key_modifiers
}

/// Mapping entry from a `Qt::Key` integer to a VLC keycode (`vlc_qt_key_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcQtKey {
    pub qt: i32,
    pub vlc: u32,
}

/// Sorted table of special `Qt::Key` values to VLC keycodes (`keys[]`).
/// Must remain sorted by `qt` ascending for binary search.
pub static KEYS: &[VlcQtKey] = &[
    VlcQtKey { qt: qt_key::Key_Escape, vlc: KEY_ESC },
    VlcQtKey { qt: qt_key::Key_Tab, vlc: b'\t' as u32 },
    VlcQtKey { qt: qt_key::Key_Backspace, vlc: 0x08 }, // '\b'
    VlcQtKey { qt: qt_key::Key_Return, vlc: b'\r' as u32 },
    VlcQtKey { qt: qt_key::Key_Enter, vlc: b'\r' as u32 }, // numeric pad
    VlcQtKey { qt: qt_key::Key_Insert, vlc: KEY_INSERT },
    VlcQtKey { qt: qt_key::Key_Delete, vlc: KEY_DELETE },
    VlcQtKey { qt: qt_key::Key_Pause, vlc: KEY_PAUSE },
    VlcQtKey { qt: qt_key::Key_Print, vlc: KEY_PRINT },
    VlcQtKey { qt: qt_key::Key_Home, vlc: KEY_HOME },
    VlcQtKey { qt: qt_key::Key_End, vlc: KEY_END },
    VlcQtKey { qt: qt_key::Key_Left, vlc: KEY_LEFT },
    VlcQtKey { qt: qt_key::Key_Up, vlc: KEY_UP },
    VlcQtKey { qt: qt_key::Key_Right, vlc: KEY_RIGHT },
    VlcQtKey { qt: qt_key::Key_Down, vlc: KEY_DOWN },
    VlcQtKey { qt: qt_key::Key_PageUp, vlc: KEY_PAGEUP },
    VlcQtKey { qt: qt_key::Key_PageDown, vlc: KEY_PAGEDOWN },
    /* F1 - F35 - Qt goes to F35, VLC stops at F12 */
    VlcQtKey { qt: qt_key::Key_F1, vlc: KEY_F1 },
    VlcQtKey { qt: qt_key::Key_F2, vlc: KEY_F2 },
    VlcQtKey { qt: qt_key::Key_F3, vlc: KEY_F3 },
    VlcQtKey { qt: qt_key::Key_F4, vlc: KEY_F4 },
    VlcQtKey { qt: qt_key::Key_F5, vlc: KEY_F5 },
    VlcQtKey { qt: qt_key::Key_F6, vlc: KEY_F6 },
    VlcQtKey { qt: qt_key::Key_F7, vlc: KEY_F7 },
    VlcQtKey { qt: qt_key::Key_F8, vlc: KEY_F8 },
    VlcQtKey { qt: qt_key::Key_F9, vlc: KEY_F9 },
    VlcQtKey { qt: qt_key::Key_F10, vlc: KEY_F10 },
    VlcQtKey { qt: qt_key::Key_F11, vlc: KEY_F11 },
    VlcQtKey { qt: qt_key::Key_F12, vlc: KEY_F12 },
    VlcQtKey { qt: qt_key::Key_F13, vlc: key_f(13) },
    VlcQtKey { qt: qt_key::Key_F14, vlc: key_f(14) },
    VlcQtKey { qt: qt_key::Key_F15, vlc: key_f(15) },
    VlcQtKey { qt: qt_key::Key_F16, vlc: key_f(16) },
    VlcQtKey { qt: qt_key::Key_F17, vlc: key_f(17) },
    VlcQtKey { qt: qt_key::Key_F18, vlc: key_f(18) },
    VlcQtKey { qt: qt_key::Key_F19, vlc: key_f(19) },
    VlcQtKey { qt: qt_key::Key_F20, vlc: key_f(20) },
    VlcQtKey { qt: qt_key::Key_F21, vlc: key_f(21) },
    VlcQtKey { qt: qt_key::Key_F22, vlc: key_f(22) },
    VlcQtKey { qt: qt_key::Key_F23, vlc: key_f(23) },
    VlcQtKey { qt: qt_key::Key_F24, vlc: key_f(24) },
    VlcQtKey { qt: qt_key::Key_F25, vlc: key_f(25) },
    VlcQtKey { qt: qt_key::Key_F26, vlc: key_f(26) },
    VlcQtKey { qt: qt_key::Key_F27, vlc: key_f(27) },
    VlcQtKey { qt: qt_key::Key_F28, vlc: key_f(28) },
    VlcQtKey { qt: qt_key::Key_F29, vlc: key_f(29) },
    VlcQtKey { qt: qt_key::Key_F30, vlc: key_f(30) },
    VlcQtKey { qt: qt_key::Key_F31, vlc: key_f(31) },
    VlcQtKey { qt: qt_key::Key_F32, vlc: key_f(32) },
    VlcQtKey { qt: qt_key::Key_F33, vlc: key_f(33) },
    VlcQtKey { qt: qt_key::Key_F34, vlc: key_f(34) },
    VlcQtKey { qt: qt_key::Key_F35, vlc: key_f(35) },
    VlcQtKey { qt: qt_key::Key_Menu, vlc: KEY_MENU },
    VlcQtKey { qt: qt_key::Key_Back, vlc: KEY_BROWSER_BACK },
    VlcQtKey { qt: qt_key::Key_Forward, vlc: KEY_BROWSER_FORWARD },
    VlcQtKey { qt: qt_key::Key_Stop, vlc: KEY_BROWSER_STOP },
    VlcQtKey { qt: qt_key::Key_Refresh, vlc: KEY_BROWSER_REFRESH },
    VlcQtKey { qt: qt_key::Key_VolumeDown, vlc: KEY_VOLUME_DOWN },
    VlcQtKey { qt: qt_key::Key_VolumeMute, vlc: KEY_VOLUME_MUTE },
    VlcQtKey { qt: qt_key::Key_VolumeUp, vlc: KEY_VOLUME_UP },
    VlcQtKey { qt: qt_key::Key_MediaPlay, vlc: KEY_MEDIA_PLAY_PAUSE },
    VlcQtKey { qt: qt_key::Key_MediaStop, vlc: KEY_MEDIA_STOP },
    VlcQtKey { qt: qt_key::Key_MediaPrevious, vlc: KEY_MEDIA_PREV_TRACK },
    VlcQtKey { qt: qt_key::Key_MediaNext, vlc: KEY_MEDIA_NEXT_TRACK },
    VlcQtKey { qt: qt_key::Key_HomePage, vlc: KEY_BROWSER_HOME },
    VlcQtKey { qt: qt_key::Key_Favorites, vlc: KEY_BROWSER_FAVORITES },
    VlcQtKey { qt: qt_key::Key_Search, vlc: KEY_BROWSER_SEARCH },
    VlcQtKey { qt: qt_key::Key_Reload, vlc: KEY_BROWSER_REFRESH },
];

/// Convert a `QKeyEvent` into a VLC hotkey representation (`qtEventToVLCKey`).
pub fn qt_event_to_vlc_key(e: &QKeyEvent) -> u32 {
    let qtk = e.key();
    let mut i_vlck: u32 = 0;

    if (0..=0xff).contains(&qtk) {
        /* VLC and X11 use lowercase whereas Qt uses uppercase, this
         * method should be equal to towlower in case of latin1 */
        if (b'A' as i32..=b'Z' as i32).contains(&qtk) {
            i_vlck = (qtk + 32) as u32;
        } else if (0xC0..=0xDE).contains(&qtk) && qtk != 0xD7 {
            i_vlck = (qtk + 32) as u32;
        } else {
            i_vlck = qtk as u32;
        }
    } else if let Ok(idx) = KEYS.binary_search_by_key(&qtk, |entry| entry.qt) {
        i_vlck = KEYS[idx].vlc;
    }

    /* Handle modifiers */
    i_vlck |= qt_key_modifiers_to_vlc(e);
    i_vlck
}

// ============================================================================
// WheelToVLCConverter
// ============================================================================

/// Signals emitted by `WheelToVLCConverter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WheelSignal {
    /// Emitted once per discrete wheel step with the full VLC hotkey code (`vlcWheelKey`).
    VlcWheelKey(u32),
    /// Emitted when vertical steps are triggered (`steps > 0` up, `steps < 0` down).
    WheelUpDown { steps: i32, modifiers: QtModifiers },
    /// Emitted when horizontal steps are triggered (`steps > 0` left, `steps < 0` right).
    WheelLeftRight { steps: i32, modifiers: QtModifiers },
}

/// Aggregates fractional wheel events and emits discrete step signals once a full
/// scroll step (`QWheelEvent::DefaultDeltasPerStep == 120`) is accumulated.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WheelToVLCConverter {
    m_scroll_amount: QPoint,
    m_modifiers: QtModifiers,
    m_buttons: QtMouseButtons,
}

impl WheelToVLCConverter {
    pub const fn new() -> Self {
        Self {
            m_scroll_amount: QPoint::new(0, 0),
            m_modifiers: QtModifiers::NONE,
            m_buttons: QtMouseButtons::NONE,
        }
    }

    /// Current accumulated fractional scroll amount.
    pub const fn scroll_amount(&self) -> QPoint {
        self.m_scroll_amount
    }

    /// Determine whether a wheel delta `(x, y)` falls cleanly into vertical or
    /// horizontal orientation based on cosine deadzones.
    pub fn get_wheel_orientation(x: i32, y: i32) -> QtOrientations {
        const V_COS_DEADZONE: f64 = 0.45; // ~63 degrees
        const H_COS_DEADZONE: f64 = 0.95; // ~15 degrees

        if x == 0 && y == 0 {
            return QtOrientations::NONE;
        }

        let xf = x as f64;
        let yf = y as f64;
        let cos = xf.abs() / (xf * xf + yf * yf).sqrt();
        if cos < V_COS_DEADZONE {
            QtOrientations::VERTICAL
        } else if cos > H_COS_DEADZONE {
            QtOrientations::HORIZONTAL
        } else {
            QtOrientations::NONE
        }
    }

    /// Handle a `QWheelEvent` and return all emitted `WheelSignal`s.
    pub fn wheel_event(&mut self, e: Option<&QWheelEvent>) -> Vec<WheelSignal> {
        let mut signals = Vec::new();
        let Some(e) = e else {
            return signals;
        };

        const DELTA_PER_STEP: i32 = QWheelEvent::DEFAULT_DELTAS_PER_STEP;

        if e.modifiers() != self.m_modifiers {
            self.m_scroll_amount = QPoint::default();
            self.m_modifiers = e.modifiers();
        }
        if e.buttons() != self.m_buttons {
            self.m_scroll_amount = QPoint::default();
            self.m_buttons = e.buttons();
        }

        let mut p = e.angle_delta();
        if e.inverted() {
            let preliminary_orientation = Self::get_wheel_orientation(p.x, p.y);
            if preliminary_orientation == QtOrientations::VERTICAL {
                p.y = p.y.wrapping_neg();
            } else if preliminary_orientation == QtOrientations::HORIZONTAL {
                p.x = p.x.wrapping_neg();
            }
        }
        p += self.m_scroll_amount;

        if p.is_null() {
            return signals;
        }

        let mut i_vlck = qt_key_modifiers_to_vlc(e);
        let orientation = Self::get_wheel_orientation(p.x, p.y);

        if orientation == QtOrientations::VERTICAL && p.y.saturating_abs() >= DELTA_PER_STEP {
            if p.y > 0 {
                i_vlck |= KEY_MOUSEWHEELUP;
            } else {
                i_vlck |= KEY_MOUSEWHEELDOWN;
            }

            let steps = p.y / DELTA_PER_STEP;
            signals.push(WheelSignal::WheelUpDown {
                steps,
                modifiers: e.modifiers(),
            });
            for _ in 0..steps.unsigned_abs() {
                signals.push(WheelSignal::VlcWheelKey(i_vlck));
            }

            self.m_scroll_amount.x = 0;
            self.m_scroll_amount.y = p.y % DELTA_PER_STEP;
        } else if orientation == QtOrientations::HORIZONTAL
            && p.x.saturating_abs() >= DELTA_PER_STEP
        {
            if p.x > 0 {
                i_vlck |= KEY_MOUSEWHEELLEFT;
            } else {
                i_vlck |= KEY_MOUSEWHEELRIGHT;
            }

            let steps = p.x / DELTA_PER_STEP;
            signals.push(WheelSignal::WheelLeftRight {
                steps,
                modifiers: e.modifiers(),
            });
            for _ in 0..steps.unsigned_abs() {
                signals.push(WheelSignal::VlcWheelKey(i_vlck));
            }

            self.m_scroll_amount.y = 0;
            self.m_scroll_amount.x = p.x % DELTA_PER_STEP;
        } else {
            self.m_scroll_amount = p;
        }

        signals
    }

    /// Handle a QML `QQuickWheelEvent` property bag (`qmlWheelEvent`).
    pub fn qml_wheel_event(&mut self, e: &QmlWheelEvent) -> VlcResult<Vec<WheelSignal>> {
        if e.class_name != "QQuickWheelEvent" {
            return Err(VlcError::InvalidArg(format!(
                "expected QQuickWheelEvent, got {}",
                e.class_name
            )));
        }

        let event = QWheelEvent::new(
            e.pixel_delta,
            e.angle_delta,
            QtMouseButtons::from_bits(e.buttons as u32),
            QtModifiers::from_bits(e.modifiers as u32),
            ScrollPhase::NoScrollPhase,
            e.inverted,
        );
        Ok(self.wheel_event(Some(&event)))
    }

    /// Construct and process a custom wheel event (`customWheelEvent`).
    pub fn custom_wheel_event(
        &mut self,
        pixel_delta: QPoint,
        angle_delta: QPoint,
        buttons: QtMouseButtons,
        modifiers: QtModifiers,
        inverted: bool,
    ) -> Vec<WheelSignal> {
        let event = QWheelEvent::new(
            pixel_delta,
            angle_delta,
            buttons,
            modifiers,
            ScrollPhase::NoScrollPhase,
            inverted,
        );
        self.wheel_event(Some(&event))
    }
}

// ============================================================================
// VLCKeyToString & `vlc_keycode2str` (from `src/misc/actions.c`)
// ============================================================================

struct KeyDescriptor {
    name: &'static str,
    code: u32,
}

static VLC_KEY_DESCRIPTORS: &[KeyDescriptor] = &[
    KeyDescriptor { name: "Backspace", code: KEY_BACKSPACE },
    KeyDescriptor { name: "Brightness Down", code: KEY_BRIGHTNESS_DOWN },
    KeyDescriptor { name: "Brightness Up", code: KEY_BRIGHTNESS_UP },
    KeyDescriptor { name: "Browser Back", code: KEY_BROWSER_BACK },
    KeyDescriptor { name: "Browser Favorites", code: KEY_BROWSER_FAVORITES },
    KeyDescriptor { name: "Browser Forward", code: KEY_BROWSER_FORWARD },
    KeyDescriptor { name: "Browser Home", code: KEY_BROWSER_HOME },
    KeyDescriptor { name: "Browser Refresh", code: KEY_BROWSER_REFRESH },
    KeyDescriptor { name: "Browser Search", code: KEY_BROWSER_SEARCH },
    KeyDescriptor { name: "Browser Stop", code: KEY_BROWSER_STOP },
    KeyDescriptor { name: "Delete", code: KEY_DELETE },
    KeyDescriptor { name: "Down", code: KEY_DOWN },
    KeyDescriptor { name: "End", code: KEY_END },
    KeyDescriptor { name: "Enter", code: KEY_ENTER },
    KeyDescriptor { name: "Esc", code: KEY_ESC },
    KeyDescriptor { name: "F1", code: KEY_F1 },
    KeyDescriptor { name: "F10", code: KEY_F10 },
    KeyDescriptor { name: "F11", code: KEY_F11 },
    KeyDescriptor { name: "F12", code: KEY_F12 },
    KeyDescriptor { name: "F13", code: key_f(13) },
    KeyDescriptor { name: "F14", code: key_f(14) },
    KeyDescriptor { name: "F15", code: key_f(15) },
    KeyDescriptor { name: "F16", code: key_f(16) },
    KeyDescriptor { name: "F17", code: key_f(17) },
    KeyDescriptor { name: "F18", code: key_f(18) },
    KeyDescriptor { name: "F19", code: key_f(19) },
    KeyDescriptor { name: "F2", code: KEY_F2 },
    KeyDescriptor { name: "F20", code: key_f(20) },
    KeyDescriptor { name: "F21", code: key_f(21) },
    KeyDescriptor { name: "F22", code: key_f(22) },
    KeyDescriptor { name: "F23", code: key_f(23) },
    KeyDescriptor { name: "F24", code: key_f(24) },
    KeyDescriptor { name: "F25", code: key_f(25) },
    KeyDescriptor { name: "F26", code: key_f(26) },
    KeyDescriptor { name: "F27", code: key_f(27) },
    KeyDescriptor { name: "F28", code: key_f(28) },
    KeyDescriptor { name: "F29", code: key_f(29) },
    KeyDescriptor { name: "F3", code: KEY_F3 },
    KeyDescriptor { name: "F30", code: key_f(30) },
    KeyDescriptor { name: "F31", code: key_f(31) },
    KeyDescriptor { name: "F32", code: key_f(32) },
    KeyDescriptor { name: "F33", code: key_f(33) },
    KeyDescriptor { name: "F34", code: key_f(34) },
    KeyDescriptor { name: "F35", code: key_f(35) },
    KeyDescriptor { name: "F4", code: KEY_F4 },
    KeyDescriptor { name: "F5", code: KEY_F5 },
    KeyDescriptor { name: "F6", code: KEY_F6 },
    KeyDescriptor { name: "F7", code: KEY_F7 },
    KeyDescriptor { name: "F8", code: KEY_F8 },
    KeyDescriptor { name: "F9", code: KEY_F9 },
    KeyDescriptor { name: "Home", code: KEY_HOME },
    KeyDescriptor { name: "Insert", code: KEY_INSERT },
    KeyDescriptor { name: "Left", code: KEY_LEFT },
    KeyDescriptor { name: "Media Angle", code: KEY_MEDIA_ANGLE },
    KeyDescriptor { name: "Media Audio Track", code: KEY_MEDIA_AUDIO },
    KeyDescriptor { name: "Media Forward", code: KEY_MEDIA_FORWARD },
    KeyDescriptor { name: "Media Menu", code: KEY_MEDIA_MENU },
    KeyDescriptor { name: "Media Next Frame", code: KEY_MEDIA_FRAME_NEXT },
    KeyDescriptor { name: "Media Next Track", code: KEY_MEDIA_NEXT_TRACK },
    KeyDescriptor { name: "Media Play Pause", code: KEY_MEDIA_PLAY_PAUSE },
    KeyDescriptor { name: "Media Prev Frame", code: KEY_MEDIA_FRAME_PREV },
    KeyDescriptor { name: "Media Prev Track", code: KEY_MEDIA_PREV_TRACK },
    KeyDescriptor { name: "Media Record", code: KEY_MEDIA_RECORD },
    KeyDescriptor { name: "Media Repeat", code: KEY_MEDIA_REPEAT },
    KeyDescriptor { name: "Media Rewind", code: KEY_MEDIA_REWIND },
    KeyDescriptor { name: "Media Select", code: KEY_MEDIA_SELECT },
    KeyDescriptor { name: "Media Shuffle", code: KEY_MEDIA_SHUFFLE },
    KeyDescriptor { name: "Media Stop", code: KEY_MEDIA_STOP },
    KeyDescriptor { name: "Media Subtitle", code: KEY_MEDIA_SUBTITLE },
    KeyDescriptor { name: "Media Time", code: KEY_MEDIA_TIME },
    KeyDescriptor { name: "Media View", code: KEY_MEDIA_VIEW },
    KeyDescriptor { name: "Menu", code: KEY_MENU },
    KeyDescriptor { name: "Mouse Wheel Down", code: KEY_MOUSEWHEELDOWN },
    KeyDescriptor { name: "Mouse Wheel Left", code: KEY_MOUSEWHEELLEFT },
    KeyDescriptor { name: "Mouse Wheel Right", code: KEY_MOUSEWHEELRIGHT },
    KeyDescriptor { name: "Mouse Wheel Up", code: KEY_MOUSEWHEELUP },
    KeyDescriptor { name: "Page Down", code: KEY_PAGEDOWN },
    KeyDescriptor { name: "Page Up", code: KEY_PAGEUP },
    KeyDescriptor { name: "Pause", code: KEY_PAUSE },
    KeyDescriptor { name: "Print", code: KEY_PRINT },
    KeyDescriptor { name: "Right", code: KEY_RIGHT },
    KeyDescriptor { name: "Space", code: b' ' as u32 },
    KeyDescriptor { name: "Tab", code: KEY_TAB },
    KeyDescriptor { name: "Unset", code: KEY_UNSET },
    KeyDescriptor { name: "Up", code: KEY_UP },
    KeyDescriptor { name: "Volume Down", code: KEY_VOLUME_DOWN },
    KeyDescriptor { name: "Volume Mute", code: KEY_VOLUME_MUTE },
    KeyDescriptor { name: "Volume Up", code: KEY_VOLUME_UP },
    KeyDescriptor { name: "Zoom In", code: KEY_ZOOM_IN },
    KeyDescriptor { name: "Zoom Out", code: KEY_ZOOM_OUT },
];

/// Format a human-readable and unique representation of a VLC keycode
/// (`vlc_keycode2str`).
pub fn vlc_keycode2str(code: u32, _locale: bool) -> Option<String> {
    let key = code & !KEY_MODIFIER;
    let mut buf = [0u8; 4];

    let name: &str = if let Some(desc) = VLC_KEY_DESCRIPTORS.iter().find(|d| d.code == key) {
        desc.name
    } else if let Some(ch) = char::from_u32(key) {
        ch.encode_utf8(&mut buf)
    } else {
        return None;
    };

    let mut out = String::new();
    if (code & KEY_MODIFIER_CTRL) != 0 {
        out.push_str("Ctrl+");
    }
    if (code & KEY_MODIFIER_ALT) != 0 {
        out.push_str("Alt+");
    }
    if (code & KEY_MODIFIER_SHIFT) != 0 {
        out.push_str("Shift+");
    }
    if (code & KEY_MODIFIER_META) != 0 {
        out.push_str("Meta+");
    }
    if (code & KEY_MODIFIER_COMMAND) != 0 {
        out.push_str("Command+");
    }
    out.push_str(name);
    Some(out)
}

/// Convert a VLC keycode to a string (`VLCKeyToString`), returning `""` on failure.
pub fn vlc_key_to_string(val: u32, locale: bool) -> String {
    vlc_keycode2str(val, locale).unwrap_or_default()
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_table_is_strictly_sorted_for_binary_search() {
        for pair in KEYS.windows(2) {
            assert!(
                pair[0].qt < pair[1].qt,
                "KEYS must be strictly sorted by Qt key code: {:#x} >= {:#x}",
                pair[0].qt,
                pair[1].qt
            );
        }
        assert_eq!(KEYS.len(), 68);
    }

    #[test]
    fn qt_key_and_modifier_conversion() {
        // ASCII uppercase -> lowercase + Ctrl+Shift modifiers
        let ev = QKeyEvent::new(b'A' as i32, QtModifiers::CONTROL | QtModifiers::SHIFT);
        let vlc = qt_event_to_vlc_key(&ev);
        assert_eq!(vlc, (b'a' as u32) | KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT);
        assert_eq!(vlc_key_to_string(vlc, false), "Ctrl+Shift+a");

        // Latin-1 uppercase À (0xC0) -> à (0xE0), while × (0xD7) stays 0xD7
        let latin1 = QKeyEvent::new(0xC0, QtModifiers::ALT);
        assert_eq!(qt_event_to_vlc_key(&latin1), 0xE0 | KEY_MODIFIER_ALT);
        let mult = QKeyEvent::new(0xD7, QtModifiers::NONE);
        assert_eq!(qt_event_to_vlc_key(&mult), 0xD7);

        // Special key via binary search
        let f12 = QKeyEvent::new(qt_key::Key_F12, QtModifiers::META);
        let vlc_f12 = qt_event_to_vlc_key(&f12);
        assert_eq!(vlc_f12, KEY_F12 | KEY_MODIFIER_META);
        assert_eq!(vlc_key_to_string(vlc_f12, false), "Meta+F12");
    }

    #[test]
    fn wheel_orientation_deadzones() {
        assert_eq!(WheelToVLCConverter::get_wheel_orientation(0, 0), QtOrientations::NONE);
        assert_eq!(WheelToVLCConverter::get_wheel_orientation(0, 120), QtOrientations::VERTICAL);
        assert_eq!(WheelToVLCConverter::get_wheel_orientation(120, 0), QtOrientations::HORIZONTAL);
        // 45 degrees -> cos ~ 0.707, in deadzone between 0.45 and 0.95
        assert_eq!(WheelToVLCConverter::get_wheel_orientation(100, 100), QtOrientations::NONE);
    }

    #[test]
    fn wheel_converter_accumulates_resets_and_inverts() {
        let mut conv = WheelToVLCConverter::new();

        // Fractional vertical deltas accumulate until >= 120
        let s1 = conv.custom_wheel_event(
            QPoint::default(),
            QPoint::new(0, 70),
            QtMouseButtons::NONE,
            QtModifiers::CONTROL,
            false,
        );
        assert!(s1.is_empty());
        assert_eq!(conv.scroll_amount(), QPoint::new(0, 70));

        // Second delta pushes total to 190 -> 1 step up, remainder 70
        let s2 = conv.custom_wheel_event(
            QPoint::default(),
            QPoint::new(0, 120),
            QtMouseButtons::NONE,
            QtModifiers::CONTROL,
            false,
        );
        assert_eq!(
            s2,
            vec![
                WheelSignal::WheelUpDown { steps: 1, modifiers: QtModifiers::CONTROL },
                WheelSignal::VlcWheelKey(KEY_MOUSEWHEELUP | KEY_MODIFIER_CTRL),
            ]
        );
        assert_eq!(conv.scroll_amount(), QPoint::new(0, 70));

        // Modifier change resets accumulated scroll amount; inverted flips direction
        let s3 = conv.custom_wheel_event(
            QPoint::default(),
            QPoint::new(0, 240),
            QtMouseButtons::NONE,
            QtModifiers::NONE,
            true,
        );
        assert_eq!(
            s3,
            vec![
                WheelSignal::WheelUpDown { steps: -2, modifiers: QtModifiers::NONE },
                WheelSignal::VlcWheelKey(KEY_MOUSEWHEELDOWN),
                WheelSignal::VlcWheelKey(KEY_MOUSEWHEELDOWN),
            ]
        );
        assert_eq!(conv.scroll_amount(), QPoint::new(0, 0));
    }

    #[test]
    fn qml_wheel_event_validation_and_keycode_invalid_handling() {
        let mut conv = WheelToVLCConverter::new();
        let mut bad = QmlWheelEvent::new(QPoint::default(), QPoint::new(120, 0), 0, 0, false);
        bad.class_name = "QObject".to_string();
        assert!(conv.qml_wheel_event(&bad).is_err());

        let good = QmlWheelEvent::new(QPoint::default(), QPoint::new(120, 0), 0, 0, false);
        let sigs = conv.qml_wheel_event(&good).expect("valid QQuickWheelEvent");
        assert_eq!(
            sigs,
            vec![
                WheelSignal::WheelLeftRight { steps: 1, modifiers: QtModifiers::NONE },
                WheelSignal::VlcWheelKey(KEY_MOUSEWHEELLEFT),
            ]
        );

        // Non-Unicode unmapped keycode produces empty string in VLCKeyToString
        assert_eq!(vlc_key_to_string(0x00FF_FFFF, false), "");
    }
}
