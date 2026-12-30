//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/vlchotkeyconverter.hpp`
//! (and its corresponding hotkey/wheel conversion contract).
//!
//! Provenance: VideoLAN VLC (`modules/gui/qt/util/vlchotkeyconverter.hpp`),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;
use std::ops::{Add, AddAssign, BitAnd, BitOr, BitOrAssign};

/// Default wheel delta per discrete notch (`QWheelEvent::DefaultDeltasPerStep`).
pub const DEFAULT_DELTAS_PER_STEP: i32 = 120;

/// Cosine deadzone threshold for vertical wheel classification (~63 degrees).
pub const V_COS_DEADZONE: f64 = 0.45;

/// Cosine deadzone threshold for horizontal wheel classification (~15 degrees).
pub const H_COS_DEADZONE: f64 = 0.95;

// VLC key modifiers (`include/vlc_actions.h`).
pub const KEY_MODIFIER: u32 = 0xFF00_0000;
pub const KEY_MODIFIER_ALT: u32 = 0x0100_0000;
pub const KEY_MODIFIER_SHIFT: u32 = 0x0200_0000;
pub const KEY_MODIFIER_CTRL: u32 = 0x0400_0000;
pub const KEY_MODIFIER_META: u32 = 0x0800_0000;
pub const KEY_MODIFIER_COMMAND: u32 = 0x1000_0000;

// VLC special keycodes (`include/vlc_actions.h`).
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
pub const KEY_MOUSEWHEELUP: u32 = 0x00F0_0000;
pub const KEY_MOUSEWHEELDOWN: u32 = 0x00F1_0000;
pub const KEY_MOUSEWHEELLEFT: u32 = 0x00F2_0000;
pub const KEY_MOUSEWHEELRIGHT: u32 = 0x00F3_0000;

/// Subset of `Qt::Key` codes mapped to VLC keycodes.
pub mod qt_key {
    pub const ESCAPE: i32 = 0x0100_0000;
    pub const TAB: i32 = 0x0100_0001;
    pub const BACKSPACE: i32 = 0x0100_0003;
    pub const RETURN: i32 = 0x0100_0004;
    pub const ENTER: i32 = 0x0100_0005;
    pub const INSERT: i32 = 0x0100_0006;
    pub const DELETE: i32 = 0x0100_0007;
    pub const PAUSE: i32 = 0x0100_0008;
    pub const PRINT: i32 = 0x0100_0009;
    pub const HOME: i32 = 0x0100_0010;
    pub const END: i32 = 0x0100_0011;
    pub const LEFT: i32 = 0x0100_0012;
    pub const UP: i32 = 0x0100_0013;
    pub const RIGHT: i32 = 0x0100_0014;
    pub const DOWN: i32 = 0x0100_0015;
    pub const PAGE_UP: i32 = 0x0100_0016;
    pub const PAGE_DOWN: i32 = 0x0100_0017;
    pub const F1: i32 = 0x0100_0030;
    pub const F35: i32 = 0x0100_0052;
    pub const MENU: i32 = 0x0100_0055;
    pub const BACK: i32 = 0x0100_0061;
    pub const FORWARD: i32 = 0x0100_0062;
    pub const STOP: i32 = 0x0100_0063;
    pub const REFRESH: i32 = 0x0100_0064;
    pub const VOLUME_DOWN: i32 = 0x0100_0070;
    pub const VOLUME_MUTE: i32 = 0x0100_0071;
    pub const VOLUME_UP: i32 = 0x0100_0072;
    pub const MEDIA_PLAY: i32 = 0x0100_0080;
    pub const MEDIA_STOP: i32 = 0x0100_0081;
    pub const MEDIA_PREVIOUS: i32 = 0x0100_0082;
    pub const MEDIA_NEXT: i32 = 0x0100_0083;
    pub const HOME_PAGE: i32 = 0x0100_0090;
    pub const FAVORITES: i32 = 0x0100_0091;
    pub const SEARCH: i32 = 0x0100_0092;
    pub const RELOAD: i32 = 0x0100_0107;
}

/// Pure-Rust representation of `QPoint`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn is_null(self) -> bool {
        self.x == 0 && self.y == 0
    }
}

impl Add for Point {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self {
            x: self.x.saturating_add(rhs.x),
            y: self.y.saturating_add(rhs.y),
        }
    }
}

impl AddAssign for Point {
    fn add_assign(&mut self, rhs: Self) {
        self.x = self.x.saturating_add(rhs.x);
        self.y = self.y.saturating_add(rhs.y);
    }
}

/// Pure-Rust representation of `Qt::Orientations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Orientations(pub u32);

impl Orientations {
    pub const NONE: Self = Self(0x0);
    pub const HORIZONTAL: Self = Self(0x1);
    pub const VERTICAL: Self = Self(0x2);

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0 && other.0 != 0
    }
}

impl BitOr for Orientations {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for Orientations {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Pure-Rust representation of `Qt::KeyboardModifiers`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct KeyboardModifiers(pub u32);

impl KeyboardModifiers {
    pub const NONE: Self = Self(0x0000_0000);
    pub const SHIFT: Self = Self(0x0200_0000);
    pub const CONTROL: Self = Self(0x0400_0000);
    pub const ALT: Self = Self(0x0800_0000);
    pub const META: Self = Self(0x1000_0000);

    pub const fn from_int(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }
}

impl BitOr for KeyboardModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for KeyboardModifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Pure-Rust representation of `Qt::MouseButtons`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MouseButtons(pub u32);

impl MouseButtons {
    pub const NONE: Self = Self(0x0000_0000);
    pub const LEFT: Self = Self(0x0000_0001);
    pub const RIGHT: Self = Self(0x0000_0002);
    pub const MIDDLE: Self = Self(0x0000_0004);

    pub const fn from_int(bits: u32) -> Self {
        Self(bits)
    }
}

impl BitOr for MouseButtons {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

/// Abstract input event carrying keyboard modifiers (`QInputEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputEvent {
    pub modifiers: KeyboardModifiers,
}

/// Key press event (`QKeyEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KeyEvent {
    pub key: i32,
    pub modifiers: KeyboardModifiers,
}

impl KeyEvent {
    pub const fn as_input_event(&self) -> InputEvent {
        InputEvent {
            modifiers: self.modifiers,
        }
    }
}

/// Mouse/trackpad wheel event (`QWheelEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WheelEvent {
    pub pixel_delta: Point,
    pub angle_delta: Point,
    pub buttons: MouseButtons,
    pub modifiers: KeyboardModifiers,
    pub inverted: bool,
}

impl WheelEvent {
    pub const fn as_input_event(&self) -> InputEvent {
        InputEvent {
            modifiers: self.modifiers,
        }
    }
}

/// QML quick wheel event representation (`QQuickWheelEvent` properties).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QmlWheelEvent {
    pub pixel_delta: Point,
    pub angle_delta: Point,
    pub buttons: u32,
    pub modifiers: u32,
    pub inverted: bool,
}

impl From<&QmlWheelEvent> for WheelEvent {
    fn from(e: &QmlWheelEvent) -> Self {
        Self {
            pixel_delta: e.pixel_delta,
            angle_delta: e.angle_delta,
            buttons: MouseButtons::from_int(e.buttons),
            modifiers: KeyboardModifiers::from_int(e.modifiers),
            inverted: e.inverted,
        }
    }
}

/// Signals emitted by `WheelToVlcConverter` (corresponding to Qt signals in `WheelToVLCConverter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WheelSignal {
    /// Emitted with the VLC hotkey representation (`vlcWheelKey(int vlcKey)`).
    VlcWheelKey(i32),
    /// Emitted for vertical scroll steps; positive = UP, negative = DOWN (`wheelUpDown`).
    WheelUpDown {
        steps: i32,
        modifiers: KeyboardModifiers,
    },
    /// Emitted for horizontal scroll steps; positive = LEFT, negative = RIGHT (`wheelLeftRight`).
    WheelLeftRight {
        steps: i32,
        modifiers: KeyboardModifiers,
    },
}

const QT_VLC_KEY_TABLE: &[(i32, u32)] = &[
    (qt_key::ESCAPE, KEY_ESC),
    (qt_key::TAB, KEY_TAB),
    (qt_key::BACKSPACE, KEY_BACKSPACE),
    (qt_key::RETURN, KEY_ENTER),
    (qt_key::ENTER, KEY_ENTER),
    (qt_key::INSERT, KEY_INSERT),
    (qt_key::DELETE, KEY_DELETE),
    (qt_key::PAUSE, KEY_PAUSE),
    (qt_key::PRINT, KEY_PRINT),
    (qt_key::HOME, KEY_HOME),
    (qt_key::END, KEY_END),
    (qt_key::LEFT, KEY_LEFT),
    (qt_key::UP, KEY_UP),
    (qt_key::RIGHT, KEY_RIGHT),
    (qt_key::DOWN, KEY_DOWN),
    (qt_key::PAGE_UP, KEY_PAGEUP),
    (qt_key::PAGE_DOWN, KEY_PAGEDOWN),
    (qt_key::F1, KEY_F1),
    (qt_key::F1 + 1, KEY_F2),
    (qt_key::F1 + 2, KEY_F3),
    (qt_key::F1 + 3, KEY_F4),
    (qt_key::F1 + 4, KEY_F5),
    (qt_key::F1 + 5, KEY_F6),
    (qt_key::F1 + 6, KEY_F7),
    (qt_key::F1 + 7, KEY_F8),
    (qt_key::F1 + 8, KEY_F9),
    (qt_key::F1 + 9, KEY_F10),
    (qt_key::F1 + 10, KEY_F11),
    (qt_key::F1 + 11, KEY_F12),
    (qt_key::F1 + 12, key_f(13)),
    (qt_key::F1 + 13, key_f(14)),
    (qt_key::F1 + 14, key_f(15)),
    (qt_key::F1 + 15, key_f(16)),
    (qt_key::F1 + 16, key_f(17)),
    (qt_key::F1 + 17, key_f(18)),
    (qt_key::F1 + 18, key_f(19)),
    (qt_key::F1 + 19, key_f(20)),
    (qt_key::F1 + 20, key_f(21)),
    (qt_key::F1 + 21, key_f(22)),
    (qt_key::F1 + 22, key_f(23)),
    (qt_key::F1 + 23, key_f(24)),
    (qt_key::F1 + 24, key_f(25)),
    (qt_key::F1 + 25, key_f(26)),
    (qt_key::F1 + 26, key_f(27)),
    (qt_key::F1 + 27, key_f(28)),
    (qt_key::F1 + 28, key_f(29)),
    (qt_key::F1 + 29, key_f(30)),
    (qt_key::F1 + 30, key_f(31)),
    (qt_key::F1 + 31, key_f(32)),
    (qt_key::F1 + 32, key_f(33)),
    (qt_key::F1 + 33, key_f(34)),
    (qt_key::F35, key_f(35)),
    (qt_key::MENU, KEY_MENU),
    (qt_key::BACK, KEY_BROWSER_BACK),
    (qt_key::FORWARD, KEY_BROWSER_FORWARD),
    (qt_key::STOP, KEY_BROWSER_STOP),
    (qt_key::REFRESH, KEY_BROWSER_REFRESH),
    (qt_key::VOLUME_DOWN, KEY_VOLUME_DOWN),
    (qt_key::VOLUME_MUTE, KEY_VOLUME_MUTE),
    (qt_key::VOLUME_UP, KEY_VOLUME_UP),
    (qt_key::MEDIA_PLAY, KEY_MEDIA_PLAY_PAUSE),
    (qt_key::MEDIA_STOP, KEY_MEDIA_STOP),
    (qt_key::MEDIA_PREVIOUS, KEY_MEDIA_PREV_TRACK),
    (qt_key::MEDIA_NEXT, KEY_MEDIA_NEXT_TRACK),
    (qt_key::HOME_PAGE, KEY_BROWSER_HOME),
    (qt_key::FAVORITES, KEY_BROWSER_FAVORITES),
    (qt_key::SEARCH, KEY_BROWSER_SEARCH),
    (qt_key::RELOAD, KEY_BROWSER_REFRESH),
];

/// Converts Qt keyboard modifiers from an input event into VLC `KEY_MODIFIER_*` flags.
///
/// Mirrors `int qtKeyModifiersToVLC( const QInputEvent& e );`.
pub const fn qt_key_modifiers_to_vlc(e: &InputEvent) -> i32 {
    let mut i_key_modifiers: u32 = 0;
    if e.modifiers.contains(KeyboardModifiers::SHIFT) {
        i_key_modifiers |= KEY_MODIFIER_SHIFT;
    }
    if e.modifiers.contains(KeyboardModifiers::ALT) {
        i_key_modifiers |= KEY_MODIFIER_ALT;
    }
    if e.modifiers.contains(KeyboardModifiers::CONTROL) {
        i_key_modifiers |= KEY_MODIFIER_CTRL;
    }
    if e.modifiers.contains(KeyboardModifiers::META) {
        i_key_modifiers |= KEY_MODIFIER_META;
    }
    i_key_modifiers as i32
}

/// Converts a Qt key event into a VLC keycode with modifier flags.
///
/// Mirrors `int qtEventToVLCKey( QKeyEvent *e );`.
pub fn qt_event_to_vlc_key(e: &KeyEvent) -> i32 {
    let qtk = e.key;
    let mut i_vlck: u32 = 0;

    if (0..=0xff).contains(&qtk) {
        let u = qtk as u32;
        if (b'A' as u32..=b'Z' as u32).contains(&u)
            || ((0xC0..=0xDE).contains(&u) && u != 0xD7)
        {
            i_vlck = u + 32;
        } else {
            i_vlck = u;
        }
    } else if let Ok(idx) = QT_VLC_KEY_TABLE.binary_search_by_key(&qtk, |&(k, _)| k) {
        i_vlck = QT_VLC_KEY_TABLE[idx].1;
    }

    i_vlck |= qt_key_modifiers_to_vlc(&e.as_input_event()) as u32;
    i_vlck as i32
}

/// Converts a single Qt wheel event directly into a VLC keycode (`KEY_MOUSEWHEEL*` + modifiers).
///
/// Mirrors `int qtWheelEventToVLCKey( const QWheelEvent& e );`.
pub fn qt_wheel_event_to_vlc_key(e: &WheelEvent) -> i32 {
    let mut i_vlck = qt_key_modifiers_to_vlc(&e.as_input_event()) as u32;
    let mut delta = e.angle_delta;
    let orientation = WheelToVlcConverter::wheel_orientation(delta.x, delta.y);

    if e.inverted {
        if orientation == Orientations::VERTICAL {
            delta.y = -delta.y;
        } else if orientation == Orientations::HORIZONTAL {
            delta.x = -delta.x;
        }
    }

    if orientation == Orientations::VERTICAL && delta.y != 0 {
        i_vlck |= if delta.y > 0 {
            KEY_MOUSEWHEELUP
        } else {
            KEY_MOUSEWHEELDOWN
        };
    } else if orientation == Orientations::HORIZONTAL && delta.x != 0 {
        i_vlck |= if delta.x > 0 {
            KEY_MOUSEWHEELLEFT
        } else {
            KEY_MOUSEWHEELRIGHT
        };
    } else if delta.y != 0 {
        i_vlck |= if delta.y > 0 {
            KEY_MOUSEWHEELUP
        } else {
            KEY_MOUSEWHEELDOWN
        };
    } else if delta.x != 0 {
        i_vlck |= if delta.x > 0 {
            KEY_MOUSEWHEELLEFT
        } else {
            KEY_MOUSEWHEELRIGHT
        };
    }

    i_vlck as i32
}

/// Formats a VLC keycode (with optional modifier flags) into a human-readable string.
///
/// Mirrors `QString VLCKeyToString( unsigned val, bool );`.
pub fn vlc_key_to_string(val: u32, _locale: bool) -> String {
    if val == KEY_UNSET {
        return String::new();
    }

    let mut parts: Vec<&'static str> = Vec::new();
    if (val & KEY_MODIFIER_CTRL) != 0 {
        parts.push("Ctrl");
    }
    if (val & KEY_MODIFIER_ALT) != 0 {
        parts.push("Alt");
    }
    if (val & KEY_MODIFIER_SHIFT) != 0 {
        parts.push("Shift");
    }
    if (val & KEY_MODIFIER_META) != 0 {
        parts.push("Meta");
    }
    if (val & KEY_MODIFIER_COMMAND) != 0 {
        parts.push("Command");
    }

    let base_key = val & !KEY_MODIFIER;
    let owned_key: String;
    let key_str: &str = match base_key {
        KEY_UNSET => "",
        KEY_BACKSPACE => "Backspace",
        KEY_TAB => "Tab",
        KEY_ENTER => "Enter",
        KEY_ESC => "Esc",
        0x20 => "Space",
        KEY_LEFT => "Left",
        KEY_RIGHT => "Right",
        KEY_UP => "Up",
        KEY_DOWN => "Down",
        KEY_HOME => "Home",
        KEY_END => "End",
        KEY_INSERT => "Insert",
        KEY_DELETE => "Delete",
        KEY_MENU => "Menu",
        KEY_PAGEUP => "Page Up",
        KEY_PAGEDOWN => "Page Down",
        KEY_PRINT => "Print",
        KEY_PAUSE => "Pause",
        KEY_BROWSER_BACK => "Browser Back",
        KEY_BROWSER_FORWARD => "Browser Forward",
        KEY_BROWSER_REFRESH => "Browser Refresh",
        KEY_BROWSER_STOP => "Browser Stop",
        KEY_BROWSER_SEARCH => "Browser Search",
        KEY_BROWSER_FAVORITES => "Browser Favorites",
        KEY_BROWSER_HOME => "Browser Home",
        KEY_VOLUME_MUTE => "Volume Mute",
        KEY_VOLUME_DOWN => "Volume Down",
        KEY_VOLUME_UP => "Volume Up",
        KEY_MEDIA_NEXT_TRACK => "Media Next Track",
        KEY_MEDIA_PREV_TRACK => "Media Prev Track",
        KEY_MEDIA_STOP => "Media Stop",
        KEY_MEDIA_PLAY_PAUSE => "Media Play Pause",
        KEY_MOUSEWHEELUP => "Mouse Wheel Up",
        KEY_MOUSEWHEELDOWN => "Mouse Wheel Down",
        KEY_MOUSEWHEELLEFT => "Mouse Wheel Left",
        KEY_MOUSEWHEELRIGHT => "Mouse Wheel Right",
        k if (key_f(1)..=key_f(35)).contains(&k) && (k & 0x0000_FFFF) == 0 => {
            let fn_idx = (k - 0x0023_0000) >> 16;
            owned_key = format!("F{fn_idx}");
            &owned_key
        }
        k if k <= 0x0010_FFFF => {
            if let Some(ch) = char::from_u32(k) {
                if !ch.is_control() {
                    owned_key = ch.to_string();
                    &owned_key
                } else {
                    ""
                }
            } else {
                ""
            }
        }
        k => {
            owned_key = format!("0x{k:08X}");
            &owned_key
        }
    };

    if key_str.is_empty() {
        return parts.join("+");
    }
    if parts.is_empty() {
        return key_str.to_owned();
    }
    let mut out = parts.join("+");
    out.push('+');
    out.push_str(key_str);
    out
}

/// Aggregates wheel events and emits step/key signals once a full scroll step
/// (`DEFAULT_DELTAS_PER_STEP = 120`) is accumulated, since VLC does not handle
/// fractional scroll events.
///
/// Mirrors `class WheelToVLCConverter` in `modules/gui/qt/util/vlchotkeyconverter.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WheelToVlcConverter {
    scroll_amount: Point,
    modifiers: KeyboardModifiers,
    buttons: MouseButtons,
}

/// Upstream C++ class name alias.
pub type WheelToVLCConverter = WheelToVlcConverter;

impl WheelToVlcConverter {
    /// Creates a new `WheelToVlcConverter` with zero accumulated scroll delta.
    pub const fn new() -> Self {
        Self {
            scroll_amount: Point::new(0, 0),
            modifiers: KeyboardModifiers::NONE,
            buttons: MouseButtons::NONE,
        }
    }

    /// Returns the currently accumulated fractional scroll delta (`m_scrollAmount`).
    pub const fn scroll_amount(&self) -> Point {
        self.scroll_amount
    }

    /// Returns the last observed keyboard modifiers (`m_modifiers`).
    pub const fn modifiers(&self) -> KeyboardModifiers {
        self.modifiers
    }

    /// Returns the last observed mouse buttons (`m_buttons`).
    pub const fn buttons(&self) -> MouseButtons {
        self.buttons
    }

    /// Classifies wheel vector `(x, y)` into `Orientations::VERTICAL`,
    /// `Orientations::HORIZONTAL`, or `Orientations::NONE` using cosine deadzones.
    pub fn wheel_orientation(x: i32, y: i32) -> Orientations {
        if x == 0 && y == 0 {
            return Orientations::NONE;
        }
        let xf = x as f64;
        let yf = y as f64;
        let cos = xf.abs() / (xf * xf + yf * yf).sqrt();
        if cos < V_COS_DEADZONE {
            Orientations::VERTICAL
        } else if cos > H_COS_DEADZONE {
            Orientations::HORIZONTAL
        } else {
            Orientations::NONE
        }
    }

    /// Instance method mirroring `Q_INVOKABLE Qt::Orientations getWheelOrientation(int x, int y)`.
    pub fn get_wheel_orientation(&self, x: i32, y: i32) -> Orientations {
        Self::wheel_orientation(x, y)
    }

    /// Handles a `WheelEvent` (`wheelEvent(const QWheelEvent* e)`), accumulating
    /// fractional deltas and returning all emitted `WheelSignal` events.
    pub fn wheel_event(&mut self, e: Option<&WheelEvent>) -> Vec<WheelSignal> {
        let Some(e) = e else {
            return Vec::new();
        };

        let delta_per_step = DEFAULT_DELTAS_PER_STEP;

        if e.modifiers != self.modifiers {
            self.scroll_amount = Point::default();
            self.modifiers = e.modifiers;
        }
        if e.buttons != self.buttons {
            self.scroll_amount = Point::default();
            self.buttons = e.buttons;
        }

        let mut p = e.angle_delta;
        if e.inverted {
            let preliminary_orientation = self.get_wheel_orientation(p.x, p.y);
            if preliminary_orientation == Orientations::VERTICAL {
                p.y = p.y.saturating_neg();
            } else if preliminary_orientation == Orientations::HORIZONTAL {
                p.x = p.x.saturating_neg();
            }
        }
        p += self.scroll_amount;

        if p.is_null() {
            return Vec::new();
        }

        let mut signals = Vec::new();
        let mut i_vlck = qt_key_modifiers_to_vlc(&e.as_input_event()) as u32;
        let orientation = self.get_wheel_orientation(p.x, p.y);

        if orientation == Orientations::VERTICAL && p.y.saturating_abs() >= delta_per_step {
            if p.y > 0 {
                i_vlck |= KEY_MOUSEWHEELUP;
            } else {
                i_vlck |= KEY_MOUSEWHEELDOWN;
            }

            let steps = p.y / delta_per_step;
            signals.push(WheelSignal::WheelUpDown {
                steps,
                modifiers: e.modifiers,
            });
            for _ in 0..steps.saturating_abs() {
                signals.push(WheelSignal::VlcWheelKey(i_vlck as i32));
            }

            self.scroll_amount = Point::new(0, p.y % delta_per_step);
        } else if orientation == Orientations::HORIZONTAL && p.x.saturating_abs() >= delta_per_step {
            if p.x > 0 {
                i_vlck |= KEY_MOUSEWHEELLEFT;
            } else {
                i_vlck |= KEY_MOUSEWHEELRIGHT;
            }

            let steps = p.x / delta_per_step;
            signals.push(WheelSignal::WheelLeftRight {
                steps,
                modifiers: e.modifiers,
            });
            for _ in 0..steps.saturating_abs() {
                signals.push(WheelSignal::VlcWheelKey(i_vlck as i32));
            }

            self.scroll_amount = Point::new(p.x % delta_per_step, 0);
        } else {
            self.scroll_amount = p;
        }

        signals
    }

    /// Handles a QML wheel event (`qmlWheelEvent(const QObject* wheelEvent)`).
    pub fn qml_wheel_event(&mut self, wheel_event: &QmlWheelEvent) -> Vec<WheelSignal> {
        let event = WheelEvent::from(wheel_event);
        self.wheel_event(Some(&event))
    }

    /// Handles a synthetic/custom wheel event (`customWheelEvent(...)`).
    pub fn custom_wheel_event(
        &mut self,
        pixel_delta: Point,
        angle_delta: Point,
        buttons: MouseButtons,
        modifiers: KeyboardModifiers,
        inverted: bool,
    ) -> Vec<WheelSignal> {
        let event = WheelEvent {
            pixel_delta,
            angle_delta,
            buttons,
            modifiers,
            inverted,
        };
        self.wheel_event(Some(&event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_modifiers_and_ascii_mapping() {
        let event = KeyEvent {
            key: 'A' as i32,
            modifiers: KeyboardModifiers::CONTROL | KeyboardModifiers::SHIFT,
        };
        let vlc_key = qt_event_to_vlc_key(&event) as u32;
        assert_eq!(vlc_key, ('a' as u32) | KEY_MODIFIER_CTRL | KEY_MODIFIER_SHIFT);
        assert_eq!(vlc_key_to_string(vlc_key, false), "Ctrl+Shift+a");

        let f12 = KeyEvent {
            key: qt_key::F1 + 11,
            modifiers: KeyboardModifiers::ALT,
        };
        assert_eq!(
            qt_event_to_vlc_key(&f12) as u32,
            KEY_F12 | KEY_MODIFIER_ALT
        );
        assert_eq!(vlc_key_to_string(KEY_F12 | KEY_MODIFIER_ALT, false), "Alt+F12");
    }

    #[test]
    fn wheel_orientation_deadzones() {
        assert_eq!(WheelToVlcConverter::wheel_orientation(0, 0), Orientations::NONE);
        assert_eq!(WheelToVlcConverter::wheel_orientation(0, 120), Orientations::VERTICAL);
        assert_eq!(WheelToVlcConverter::wheel_orientation(120, 0), Orientations::HORIZONTAL);
        // 45 degrees: cos = 0.7071 falls inside deadzone between 0.45 and 0.95
        assert_eq!(WheelToVlcConverter::wheel_orientation(100, 100), Orientations::NONE);
    }

    #[test]
    fn wheel_converter_accumulates_fractional_steps_and_resets_on_modifier_change() {
        let mut conv = WheelToVlcConverter::new();

        // Two half-steps (60 + 60 = 120) emit 1 step up
        let sig1 = conv.custom_wheel_event(
            Point::default(),
            Point::new(0, 60),
            MouseButtons::NONE,
            KeyboardModifiers::NONE,
            false,
        );
        assert!(sig1.is_empty());
        assert_eq!(conv.scroll_amount(), Point::new(0, 60));

        let sig2 = conv.custom_wheel_event(
            Point::default(),
            Point::new(0, 60),
            MouseButtons::NONE,
            KeyboardModifiers::NONE,
            false,
        );
        assert_eq!(
            sig2,
            vec![
                WheelSignal::WheelUpDown {
                    steps: 1,
                    modifiers: KeyboardModifiers::NONE,
                },
                WheelSignal::VlcWheelKey(KEY_MOUSEWHEELUP as i32),
            ]
        );
        assert_eq!(conv.scroll_amount(), Point::new(0, 0));

        // Partial 80 discarded when modifiers change, then inverted horizontal step
        let sig3 = conv.custom_wheel_event(
            Point::default(),
            Point::new(80, 0),
            MouseButtons::NONE,
            KeyboardModifiers::NONE,
            false,
        );
        assert!(sig3.is_empty());

        let sig4 = conv.custom_wheel_event(
            Point::default(),
            Point::new(240, 0),
            MouseButtons::NONE,
            KeyboardModifiers::CONTROL,
            true,
        );
        assert_eq!(
            sig4,
            vec![
                WheelSignal::WheelLeftRight {
                    steps: -2,
                    modifiers: KeyboardModifiers::CONTROL,
                },
                WheelSignal::VlcWheelKey((KEY_MOUSEWHEELRIGHT | KEY_MODIFIER_CTRL) as i32),
                WheelSignal::VlcWheelKey((KEY_MOUSEWHEELRIGHT | KEY_MODIFIER_CTRL) as i32),
            ]
        );
    }

    #[test]
    fn qml_and_single_wheel_event_conversion() {
        let qml = QmlWheelEvent {
            pixel_delta: Point::default(),
            angle_delta: Point::new(0, -120),
            buttons: MouseButtons::LEFT.0,
            modifiers: KeyboardModifiers::SHIFT.0,
            inverted: false,
        };
        let we = WheelEvent::from(&qml);
        assert_eq!(
            qt_wheel_event_to_vlc_key(&we) as u32,
            KEY_MOUSEWHEELDOWN | KEY_MODIFIER_SHIFT
        );

        let mut conv = WheelToVlcConverter::new();
        let out = conv.qml_wheel_event(&qml);
        assert_eq!(
            out,
            vec![
                WheelSignal::WheelUpDown {
                    steps: -1,
                    modifiers: KeyboardModifiers::SHIFT,
                },
                WheelSignal::VlcWheelKey((KEY_MOUSEWHEELDOWN | KEY_MODIFIER_SHIFT) as i32),
            ]
        );
    }
}
