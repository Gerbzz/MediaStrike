//! Pure-Rust port of `videolan/vlc` `modules/video_output/wayland/input.c`
//! (and its internal declarations from `modules/video_output/wayland/input.h`).
//!
//! Wayland input event handling (`wl_seat`, `wl_pointer`, `wl_keyboard`, cursor
//! auto-hide deadlines, and XKB keymap/modifier state) for VLC's Wayland video
//! output window.
//!
//! # Provenance & License
//! Upstream source: `videolan/vlc` — `modules/video_output/wayland/input.c`
//! Copyright © 2018 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), consistent with upstream `videolan/vlc`.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Maximum representable VLC tick sentinel (`VLC_TICK_MAX` = `INT64_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Maximum `wl_seat` protocol version supported by this module (`version > 5 -> 5`).
pub const WL_SEAT_MAX_VERSION: u32 = 5;

/// `wl_seat` version at which `wl_seat_release` was introduced.
pub const WL_SEAT_RELEASE_SINCE_VERSION: u32 = 5;

/// `wl_pointer` version at which `wl_pointer_release` was introduced.
pub const WL_POINTER_RELEASE_SINCE_VERSION: u32 = 3;

/// `wl_keyboard` version at which `wl_keyboard_release` was introduced.
pub const WL_KEYBOARD_RELEASE_SINCE_VERSION: u32 = 3;

/// `wl_seat.capabilities` bitmask: seat has pointer device (`WL_SEAT_CAPABILITY_POINTER`).
pub const WL_SEAT_CAPABILITY_POINTER: u32 = 1 << 0;

/// `wl_seat.capabilities` bitmask: seat has keyboard device (`WL_SEAT_CAPABILITY_KEYBOARD`).
pub const WL_SEAT_CAPABILITY_KEYBOARD: u32 = 1 << 1;

/// `wl_seat.capabilities` bitmask: seat has touch device (`WL_SEAT_CAPABILITY_TOUCH`).
pub const WL_SEAT_CAPABILITY_TOUCH: u32 = 1 << 2;

/// Wayland pointer button state: released (`WL_POINTER_BUTTON_STATE_RELEASED`).
pub const WL_POINTER_BUTTON_STATE_RELEASED: u32 = 0;

/// Wayland pointer button state: pressed (`WL_POINTER_BUTTON_STATE_PRESSED`).
pub const WL_POINTER_BUTTON_STATE_PRESSED: u32 = 1;

/// Wayland pointer axis: vertical scroll (`WL_POINTER_AXIS_VERTICAL_SCROLL`).
pub const WL_POINTER_AXIS_VERTICAL_SCROLL: u32 = 0;

/// Wayland pointer axis: horizontal scroll (`WL_POINTER_AXIS_HORIZONTAL_SCROLL`).
pub const WL_POINTER_AXIS_HORIZONTAL_SCROLL: u32 = 1;

/// Wayland axis click step size (`wl_fixed_from_int(10)` = 2560 in 24.8 fixed-point).
pub const WL_POINTER_AXIS_STEP_FIXED: i32 = 10 * 256;

/// Wayland keyboard keymap format: no keymap (`WL_KEYBOARD_KEYMAP_FORMAT_NO_KEYMAP`).
pub const WL_KEYBOARD_KEYMAP_FORMAT_NO_KEYMAP: u32 = 0;

/// Wayland keyboard keymap format: XKB v1 (`WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1`).
pub const WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1: u32 = 1;

/// Wayland keyboard key state: released (`WL_KEYBOARD_KEY_STATE_RELEASED`).
pub const WL_KEYBOARD_KEY_STATE_RELEASED: u32 = 0;

/// Wayland keyboard key state: pressed (`WL_KEYBOARD_KEY_STATE_PRESSED`).
pub const WL_KEYBOARD_KEY_STATE_PRESSED: u32 = 1;

/// XKB keycode offset from Linux evdev keycodes (`keycode + 8`).
pub const WL_KEYBOARD_KEYCODE_OFFSET: u32 = 8;

/// Linux `input-event-codes.h`: left mouse button (`BTN_LEFT`).
pub const BTN_LEFT: u32 = 0x110;

/// Linux `input-event-codes.h`: right mouse button (`BTN_RIGHT`).
pub const BTN_RIGHT: u32 = 0x111;

/// Linux `input-event-codes.h`: middle mouse button (`BTN_MIDDLE`).
pub const BTN_MIDDLE: u32 = 0x112;

/// VLC mouse button codes (`vlc_mouse.h`).
pub const MOUSE_BUTTON_LEFT: i32 = 0;
pub const MOUSE_BUTTON_CENTER: i32 = 1;
pub const MOUSE_BUTTON_RIGHT: i32 = 2;
pub const MOUSE_BUTTON_WHEEL_UP: i32 = 3;
pub const MOUSE_BUTTON_WHEEL_DOWN: i32 = 4;
pub const MOUSE_BUTTON_WHEEL_LEFT: i32 = 5;
pub const MOUSE_BUTTON_WHEEL_RIGHT: i32 = 6;

/// Monotonic VLC tick clock (`vlc_tick_now()`).
pub fn vlc_tick_now() -> VlcTick {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    let elapsed_us = i64::try_from(start.elapsed().as_micros()).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(elapsed_us)
}

/// Wayland 24.8 signed fixed-point number (`wl_fixed_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct WlFixed(pub i32);

impl WlFixed {
    /// Converts an integer to `wl_fixed_t` (`wl_fixed_from_int`).
    pub const fn from_int(i: i32) -> Self {
        Self(i.saturating_mul(256))
    }

    /// Converts `wl_fixed_t` to a truncated integer (`wl_fixed_to_int`).
    pub const fn to_int(self) -> i32 {
        self.0 / 256
    }

    /// Converts a `f64` to `wl_fixed_t` (`wl_fixed_from_double`).
    pub fn from_f64(d: f64) -> Self {
        let scaled = (d * 256.0).round();
        if scaled >= i32::MAX as f64 {
            Self(i32::MAX)
        } else if scaled <= i32::MIN as f64 {
            Self(i32::MIN)
        } else {
            Self(scaled as i32)
        }
    }

    /// Converts `wl_fixed_t` to `f64` (`wl_fixed_to_double`).
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / 256.0
    }
}

/// Converts `wl_fixed_t` to integer (`wl_fixed_to_int`).
pub const fn wl_fixed_to_int(f: WlFixed) -> i32 {
    f.to_int()
}

/// Converts integer to `wl_fixed_t` (`wl_fixed_from_int`).
pub const fn wl_fixed_from_int(i: i32) -> WlFixed {
    WlFixed::from_int(i)
}

/// VLC mouse buttons reported via `vlc_window_ReportMouse*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MouseButton {
    Left,
    Center,
    Right,
    WheelUp,
    WheelDown,
    WheelLeft,
    WheelRight,
}

impl MouseButton {
    /// Maps a Linux `BTN_*` keycode to a `MouseButton`, matching `pointer_button_cb`.
    pub const fn from_linux_btn(keycode: u32) -> Option<Self> {
        match keycode {
            BTN_LEFT => Some(Self::Left),
            BTN_RIGHT => Some(Self::Right),
            BTN_MIDDLE => Some(Self::Center),
            _ => None,
        }
    }

    /// Returns the integer `MOUSE_BUTTON_*` constant.
    pub const fn to_vlc_code(self) -> i32 {
        match self {
            Self::Left => MOUSE_BUTTON_LEFT,
            Self::Center => MOUSE_BUTTON_CENTER,
            Self::Right => MOUSE_BUTTON_RIGHT,
            Self::WheelUp => MOUSE_BUTTON_WHEEL_UP,
            Self::WheelDown => MOUSE_BUTTON_WHEEL_DOWN,
            Self::WheelLeft => MOUSE_BUTTON_WHEEL_LEFT,
            Self::WheelRight => MOUSE_BUTTON_WHEEL_RIGHT,
        }
    }
}

/// Wayland pointer button transition state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PointerButtonState {
    Released,
    Pressed,
}

impl TryFrom<u32> for PointerButtonState {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            WL_POINTER_BUTTON_STATE_RELEASED => Ok(Self::Released),
            WL_POINTER_BUTTON_STATE_PRESSED => Ok(Self::Pressed),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown wl_pointer button state: {value}"
            ))),
        }
    }
}

/// Wayland pointer scroll axis.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PointerAxis {
    VerticalScroll,
    HorizontalScroll,
}

impl TryFrom<u32> for PointerAxis {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            WL_POINTER_AXIS_VERTICAL_SCROLL => Ok(Self::VerticalScroll),
            WL_POINTER_AXIS_HORIZONTAL_SCROLL => Ok(Self::HorizontalScroll),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported wl_pointer axis: {value}"
            ))),
        }
    }
}

/// Wayland keyboard key state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeyboardKeyState {
    Released,
    Pressed,
}

impl TryFrom<u32> for KeyboardKeyState {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            WL_KEYBOARD_KEY_STATE_RELEASED => Ok(Self::Released),
            WL_KEYBOARD_KEY_STATE_PRESSED => Ok(Self::Pressed),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown wl_keyboard key state: {value}"
            ))),
        }
    }
}

/// Wayland keyboard keymap format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum KeymapFormat {
    NoKeymap,
    XkbV1,
}

impl TryFrom<u32> for KeymapFormat {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            WL_KEYBOARD_KEYMAP_FORMAT_NO_KEYMAP => Ok(Self::NoKeymap),
            WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1 => Ok(Self::XkbV1),
            _ => Err(VlcError::Unsupported(format!(
                "unsupported keymap format {value}"
            ))),
        }
    }
}

/// Destruction method chosen based on protocol object version.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WlReleaseAction {
    Release,
    Destroy,
}

/// Cursor surface and hotspot returned by `window_get_cursor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CursorSurface {
    pub surface_id: u64,
    pub hotspot_x: i32,
    pub hotspot_y: i32,
}

/// Trait abstracting `vlc_window_t` callbacks and variables used by `input.c`.
pub trait WindowCallbacks {
    /// Reads a boolean inherited window variable (`var_InheritBool`).
    fn var_inherit_bool(&self, name: &str) -> bool;

    /// Reads an integer inherited window variable (`var_InheritInteger`).
    fn var_inherit_integer(&self, name: &str) -> i64;

    /// Queries the cursor surface and hotspot (`window_get_cursor`).
    fn window_get_cursor(&mut self) -> Option<CursorSurface>;

    /// Reports pointer movement (`vlc_window_ReportMouseMoved`).
    fn report_mouse_moved(&mut self, x: i32, y: i32);

    /// Reports a mouse button press (`vlc_window_ReportMousePressed`).
    fn report_mouse_pressed(&mut self, button: MouseButton);

    /// Reports a mouse button release (`vlc_window_ReportMouseReleased`).
    fn report_mouse_released(&mut self, button: MouseButton);

    /// Reports a translated VLC key press (`vlc_window_ReportKeyPress`).
    fn report_key_press(&mut self, vk: u32);

    /// Emits a debug log (`msg_Dbg`).
    fn msg_dbg(&mut self, msg: &str);

    /// Emits an error log (`msg_Err`).
    fn msg_err(&mut self, msg: &str);
}

/// Trait abstracting Wayland client registry, seat, pointer, and keyboard proxies.
pub trait WaylandSeatBackend {
    /// Binds `wl_seat` from `wl_registry` (`wl_registry_bind`).
    fn bind_seat(&mut self, name: u32, version: u32) -> Option<u64>;

    /// Releases or destroys a bound `wl_seat`.
    fn release_seat(&mut self, seat_id: u64, action: WlReleaseAction);

    /// Obtains a `wl_pointer` proxy (`wl_seat_get_pointer`).
    fn get_pointer(&mut self, seat_id: u64) -> Option<u64>;

    /// Releases or destroys a `wl_pointer` proxy.
    fn release_pointer(&mut self, pointer_id: u64, action: WlReleaseAction);

    /// Sets or hides (`surface_id == None`) the cursor surface (`wl_pointer_set_cursor`).
    fn pointer_set_cursor(
        &mut self,
        pointer_id: u64,
        serial: u32,
        surface_id: Option<u64>,
        hotspot_x: i32,
        hotspot_y: i32,
    );

    /// Obtains a `wl_keyboard` proxy (`wl_seat_get_keyboard`).
    fn get_keyboard(&mut self, seat_id: u64) -> Option<u64>;

    /// Releases or destroys a `wl_keyboard` proxy.
    fn release_keyboard(&mut self, keyboard_id: u64, action: WlReleaseAction);
}

/// Trait abstracting `libxkbcommon` context, keymap, state, and `vlc_xkb_get_one`.
pub trait XkbBackend {
    /// Creates an `xkb_context` (`xkb_context_new`).
    fn create_context(&mut self) -> Option<u64>;

    /// Drops an `xkb_context` (`xkb_context_unref`).
    fn unref_context(&mut self, ctx_id: u64);

    /// Compiles an `xkb_keymap` from UTF-8 text bytes (`xkb_keymap_new_from_string`).
    fn keymap_from_string(&mut self, ctx_id: u64, keymap_text: &str) -> Option<u64>;

    /// Drops an `xkb_keymap` (`xkb_keymap_unref`).
    fn unref_keymap(&mut self, keymap_id: u64);

    /// Creates an `xkb_state` (`xkb_state_new`).
    fn state_new(&mut self, keymap_id: u64) -> Option<u64>;

    /// Drops an `xkb_state` (`xkb_state_unref`).
    fn unref_state(&mut self, state_id: u64);

    /// Updates modifier masks (`xkb_state_update_mask`).
    fn state_update_mask(
        &mut self,
        state_id: u64,
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    );

    /// Resolves an XKB keycode (`evdev + 8`) to a VLC keycode (`vlc_xkb_get_one`).
    fn get_one(&mut self, state_id: u64, xkb_keycode: u32) -> u32;
}

/// Recorded input event emitted by [`MockWindow`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RecordedWindowEvent {
    MouseMoved { x: i32, y: i32 },
    MousePressed(MouseButton),
    MouseReleased(MouseButton),
    KeyPress(u32),
    Dbg(String),
    Err(String),
}

/// In-memory pure-Rust [`WindowCallbacks`] implementation.
#[derive(Debug, Clone)]
pub struct MockWindow {
    pub vars: HashMap<String, VlcValue>,
    pub cursor: Option<CursorSurface>,
    pub events: Vec<RecordedWindowEvent>,
}

impl Default for MockWindow {
    fn default() -> Self {
        let mut vars = HashMap::new();
        vars.insert("mouse-events".to_string(), VlcValue::Bool(true));
        vars.insert("keyboard-events".to_string(), VlcValue::Bool(true));
        vars.insert("mouse-hide-timeout".to_string(), VlcValue::Int(1000));
        Self {
            vars,
            cursor: Some(CursorSurface {
                surface_id: 1,
                hotspot_x: 0,
                hotspot_y: 0,
            }),
            events: Vec::new(),
        }
    }
}

impl MockWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }
}

impl WindowCallbacks for MockWindow {
    fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => false,
        }
    }

    fn var_inherit_integer(&self, name: &str) -> i64 {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => 0,
        }
    }

    fn window_get_cursor(&mut self) -> Option<CursorSurface> {
        self.cursor
    }

    fn report_mouse_moved(&mut self, x: i32, y: i32) {
        self.events.push(RecordedWindowEvent::MouseMoved { x, y });
    }

    fn report_mouse_pressed(&mut self, button: MouseButton) {
        self.events.push(RecordedWindowEvent::MousePressed(button));
    }

    fn report_mouse_released(&mut self, button: MouseButton) {
        self.events.push(RecordedWindowEvent::MouseReleased(button));
    }

    fn report_key_press(&mut self, vk: u32) {
        self.events.push(RecordedWindowEvent::KeyPress(vk));
    }

    fn msg_dbg(&mut self, msg: &str) {
        self.events.push(RecordedWindowEvent::Dbg(msg.to_string()));
    }

    fn msg_err(&mut self, msg: &str) {
        self.events.push(RecordedWindowEvent::Err(msg.to_string()));
    }
}

/// Recorded Wayland protocol call for [`VirtualWaylandBackend`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WaylandCall {
    BindSeat {
        name: u32,
        version: u32,
        seat_id: u64,
    },
    ReleaseSeat {
        seat_id: u64,
        action: WlReleaseAction,
    },
    GetPointer {
        seat_id: u64,
        pointer_id: u64,
    },
    ReleasePointer {
        pointer_id: u64,
        action: WlReleaseAction,
    },
    SetCursor {
        pointer_id: u64,
        serial: u32,
        surface_id: Option<u64>,
        hotspot_x: i32,
        hotspot_y: i32,
    },
    GetKeyboard {
        seat_id: u64,
        keyboard_id: u64,
    },
    ReleaseKeyboard {
        keyboard_id: u64,
        action: WlReleaseAction,
    },
}

/// In-memory pure-Rust [`WaylandSeatBackend`] tracking proxy lifetimes and calls.
#[derive(Debug, Clone)]
pub struct VirtualWaylandBackend {
    next_id: u64,
    pub fail_bind_seat: bool,
    pub fail_get_pointer: bool,
    pub fail_get_keyboard: bool,
    pub calls: Vec<WaylandCall>,
}

impl Default for VirtualWaylandBackend {
    fn default() -> Self {
        Self {
            next_id: 1,
            fail_bind_seat: false,
            fail_get_pointer: false,
            fail_get_keyboard: false,
            calls: Vec::new(),
        }
    }
}

impl VirtualWaylandBackend {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

impl WaylandSeatBackend for VirtualWaylandBackend {
    fn bind_seat(&mut self, name: u32, version: u32) -> Option<u64> {
        if self.fail_bind_seat {
            return None;
        }
        let seat_id = self.alloc_id();
        self.calls.push(WaylandCall::BindSeat {
            name,
            version,
            seat_id,
        });
        Some(seat_id)
    }

    fn release_seat(&mut self, seat_id: u64, action: WlReleaseAction) {
        self.calls.push(WaylandCall::ReleaseSeat { seat_id, action });
    }

    fn get_pointer(&mut self, seat_id: u64) -> Option<u64> {
        if self.fail_get_pointer {
            return None;
        }
        let pointer_id = self.alloc_id();
        self.calls.push(WaylandCall::GetPointer {
            seat_id,
            pointer_id,
        });
        Some(pointer_id)
    }

    fn release_pointer(&mut self, pointer_id: u64, action: WlReleaseAction) {
        self.calls
            .push(WaylandCall::ReleasePointer { pointer_id, action });
    }

    fn pointer_set_cursor(
        &mut self,
        pointer_id: u64,
        serial: u32,
        surface_id: Option<u64>,
        hotspot_x: i32,
        hotspot_y: i32,
    ) {
        self.calls.push(WaylandCall::SetCursor {
            pointer_id,
            serial,
            surface_id,
            hotspot_x,
            hotspot_y,
        });
    }

    fn get_keyboard(&mut self, seat_id: u64) -> Option<u64> {
        if self.fail_get_keyboard {
            return None;
        }
        let keyboard_id = self.alloc_id();
        self.calls.push(WaylandCall::GetKeyboard {
            seat_id,
            keyboard_id,
        });
        Some(keyboard_id)
    }

    fn release_keyboard(&mut self, keyboard_id: u64, action: WlReleaseAction) {
        self.calls.push(WaylandCall::ReleaseKeyboard {
            keyboard_id,
            action,
        });
    }
}

/// Modifier state tracked per `xkb_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XkbModifierMask {
    pub depressed: u32,
    pub latched: u32,
    pub locked: u32,
    pub group: u32,
}

/// Pure-Rust XKB keymap + modifier state implementation.
#[derive(Debug, Clone)]
pub struct PureXkbBackend {
    next_id: u64,
    pub contexts: HashMap<u64, ()>,
    pub keymaps: HashMap<u64, HashMap<u32, u32>>,
    pub states: HashMap<u64, (u64, XkbModifierMask)>,
    /// Default `xkb_keycode -> vk` table applied to compiled keymaps.
    pub default_key_table: HashMap<u32, u32>,
    /// Optional rejection flag to simulate malformed keymap parse failure.
    pub reject_keymaps: bool,
}

impl Default for PureXkbBackend {
    fn default() -> Self {
        let mut default_key_table = HashMap::new();
        // Common XKB keycodes (evdev + 8): Space=65, Esc=9, Return=36, 'a'=38, 'q'=24.
        default_key_table.insert(65, b' ' as u32);
        default_key_table.insert(9, 0x001b);
        default_key_table.insert(36, 0x000d);
        default_key_table.insert(38, b'a' as u32);
        default_key_table.insert(24, b'q' as u32);
        Self {
            next_id: 1,
            contexts: HashMap::new(),
            keymaps: HashMap::new(),
            states: HashMap::new(),
            default_key_table,
            reject_keymaps: false,
        }
    }
}

impl PureXkbBackend {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }
}

impl XkbBackend for PureXkbBackend {
    fn create_context(&mut self) -> Option<u64> {
        let id = self.alloc_id();
        self.contexts.insert(id, ());
        Some(id)
    }

    fn unref_context(&mut self, ctx_id: u64) {
        self.contexts.remove(&ctx_id);
    }

    fn keymap_from_string(&mut self, ctx_id: u64, keymap_text: &str) -> Option<u64> {
        if self.reject_keymaps || !self.contexts.contains_key(&ctx_id) || keymap_text.is_empty() {
            return None;
        }
        let mut table = self.default_key_table.clone();
        // Parse optional `key <K> = <VK>;` directives if present in test keymaps.
        for line in keymap_text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("key ") {
                if let Some((lhs, rhs)) = rest.split_once('=') {
                    let rhs_clean = rhs.trim().trim_end_matches(';');
                    if let (Ok(kc), Ok(vk)) = (lhs.trim().parse::<u32>(), rhs_clean.parse::<u32>()) {
                        table.insert(kc, vk);
                    }
                }
            }
        }
        let id = self.alloc_id();
        self.keymaps.insert(id, table);
        Some(id)
    }

    fn unref_keymap(&mut self, keymap_id: u64) {
        self.keymaps.remove(&keymap_id);
    }

    fn state_new(&mut self, keymap_id: u64) -> Option<u64> {
        if !self.keymaps.contains_key(&keymap_id) {
            return None;
        }
        let id = self.alloc_id();
        self.states
            .insert(id, (keymap_id, XkbModifierMask::default()));
        Some(id)
    }

    fn unref_state(&mut self, state_id: u64) {
        self.states.remove(&state_id);
    }

    fn state_update_mask(
        &mut self,
        state_id: u64,
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    ) {
        if let Some((_, mask)) = self.states.get_mut(&state_id) {
            mask.depressed = depressed;
            mask.latched = latched;
            mask.locked = locked;
            mask.group = group;
        }
    }

    fn get_one(&mut self, state_id: u64, xkb_keycode: u32) -> u32 {
        let Some((keymap_id, mask)) = self.states.get(&state_id) else {
            return 0;
        };
        let Some(table) = self.keymaps.get(keymap_id) else {
            return 0;
        };
        let base = table.get(&xkb_keycode).copied().unwrap_or(0);
        if base == 0 {
            return 0;
        }
        // Apply simple Shift bit (bit 0) to ASCII lowercase letters if depressed/locked.
        let shifted = ((mask.depressed | mask.locked) & 0x1) != 0;
        if shifted && (b'a' as u32..=b'z' as u32).contains(&base) {
            base - 32
        } else {
            base
        }
    }
}

/// Per-seat input state (`struct seat_data` in `input.c`).
#[derive(Debug, Clone)]
pub struct SeatData {
    pub name: u32,
    pub version: u32,
    pub seat_id: u64,
    pub seat_name: Option<String>,

    pub pointer_id: Option<u64>,
    pub cursor_timeout: VlcTick,
    pub cursor_deadline: VlcTick,
    pub cursor_serial: u32,

    pub xkb_ctx_id: Option<u64>,
    pub keyboard_id: Option<u64>,
    pub keymap_id: Option<u64>,
    pub keystate_id: Option<u64>,
    pub repeat_rate: Option<i32>,
    pub repeat_delay: Option<i32>,
}

impl SeatData {
    /// Shows the cursor surface and schedules the cursor auto-hide deadline (`pointer_show`).
    pub fn pointer_show_at(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        now: VlcTick,
    ) {
        let Some(pointer_id) = self.pointer_id else {
            return;
        };
        if let Some(cursor) = window.window_get_cursor() {
            wayland.pointer_set_cursor(
                pointer_id,
                self.cursor_serial,
                Some(cursor.surface_id),
                cursor.hotspot_x,
                cursor.hotspot_y,
            );
            self.cursor_deadline = now.saturating_add(self.cursor_timeout);
        }
    }

    /// Shows the cursor using [`vlc_tick_now`].
    pub fn pointer_show(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
    ) {
        self.pointer_show_at(window, wayland, vlc_tick_now());
    }

    /// `wl_pointer.enter` callback (`pointer_enter_cb`) with explicit timestamp.
    pub fn pointer_enter_cb_at(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        serial: u32,
        _surface_id: u64,
        _sx: WlFixed,
        _sy: WlFixed,
        now: VlcTick,
    ) {
        self.cursor_serial = serial;
        self.pointer_show_at(window, wayland, now);
    }

    /// `wl_pointer.enter` callback (`pointer_enter_cb`).
    pub fn pointer_enter_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        serial: u32,
        surface_id: u64,
        sx: WlFixed,
        sy: WlFixed,
    ) {
        self.pointer_enter_cb_at(window, wayland, serial, surface_id, sx, sy, vlc_tick_now());
    }

    /// `wl_pointer.leave` callback (`pointer_leave_cb`).
    pub fn pointer_leave_cb(&mut self, _serial: u32, _surface_id: u64) {}

    /// `wl_pointer.motion` callback (`pointer_motion_cb`) with explicit timestamp.
    pub fn pointer_motion_cb_at(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        _time: u32,
        sx: WlFixed,
        sy: WlFixed,
        now: VlcTick,
    ) {
        self.pointer_show_at(window, wayland, now);
        window.report_mouse_moved(wl_fixed_to_int(sx), wl_fixed_to_int(sy));
    }

    /// `wl_pointer.motion` callback (`pointer_motion_cb`).
    pub fn pointer_motion_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        time: u32,
        sx: WlFixed,
        sy: WlFixed,
    ) {
        self.pointer_motion_cb_at(window, wayland, time, sx, sy, vlc_tick_now());
    }

    /// `wl_pointer.button` callback (`pointer_button_cb`) with explicit timestamp.
    pub fn pointer_button_cb_at(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        _serial: u32,
        _time: u32,
        keycode: u32,
        state: u32,
        now: VlcTick,
    ) {
        self.pointer_show_at(window, wayland, now);
        let Some(button) = MouseButton::from_linux_btn(keycode) else {
            return;
        };
        match PointerButtonState::try_from(state) {
            Ok(PointerButtonState::Released) => window.report_mouse_released(button),
            Ok(PointerButtonState::Pressed) => window.report_mouse_pressed(button),
            Err(_) => {}
        }
    }

    /// `wl_pointer.button` callback (`pointer_button_cb`).
    pub fn pointer_button_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        serial: u32,
        time: u32,
        keycode: u32,
        state: u32,
    ) {
        self.pointer_button_cb_at(window, wayland, serial, time, keycode, state, vlc_tick_now());
    }

    /// `wl_pointer.axis` callback (`pointer_axis_cb`) with explicit timestamp.
    pub fn pointer_axis_cb_at(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        _serial: u32,
        axis_type: u32,
        value: WlFixed,
        now: VlcTick,
    ) {
        let plus = value.0 > 0;
        self.pointer_show_at(window, wayland, now);
        let mut mag = value.0.saturating_abs();

        let button = match PointerAxis::try_from(axis_type) {
            Ok(PointerAxis::VerticalScroll) => {
                if plus {
                    MouseButton::WheelDown
                } else {
                    MouseButton::WheelUp
                }
            }
            Ok(PointerAxis::HorizontalScroll) => {
                if plus {
                    MouseButton::WheelRight
                } else {
                    MouseButton::WheelLeft
                }
            }
            Err(_) => return,
        };

        while mag > 0 {
            window.report_mouse_pressed(button);
            window.report_mouse_released(button);
            mag -= WL_POINTER_AXIS_STEP_FIXED;
        }
    }

    /// `wl_pointer.axis` callback (`pointer_axis_cb`).
    pub fn pointer_axis_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        serial: u32,
        axis_type: u32,
        value: WlFixed,
    ) {
        self.pointer_axis_cb_at(window, wayland, serial, axis_type, value, vlc_tick_now());
    }

    /// `wl_pointer.frame` callback (`pointer_frame_cb`).
    pub fn pointer_frame_cb(&mut self) {}

    /// `wl_pointer.axis_source` callback (`pointer_axis_source`).
    pub fn pointer_axis_source(&mut self, _source: u32) {}

    /// `wl_pointer.axis_stop` callback (`pointer_axis_stop`).
    pub fn pointer_axis_stop(&mut self, _time: u32, _axis: u32) {}

    /// `wl_pointer.axis_discrete` callback (`pointer_axis_discrete`).
    pub fn pointer_axis_discrete(&mut self, _axis_type: u32, _steps: i32) {}

    /// Creates and registers the `wl_pointer` proxy (`pointer_create`).
    pub fn pointer_create(
        &mut self,
        window: &impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
    ) {
        if self.pointer_id.is_some() {
            return;
        }
        self.pointer_id = wayland.get_pointer(self.seat_id);
        self.cursor_timeout = vlc_tick_from_ms(window.var_inherit_integer("mouse-hide-timeout"));
        self.cursor_deadline = VLC_TICK_MAX;
    }

    /// Releases or destroys the `wl_pointer` proxy (`pointer_destroy`).
    pub fn pointer_destroy(&mut self, wayland: &mut impl WaylandSeatBackend) {
        let Some(pointer_id) = self.pointer_id.take() else {
            return;
        };
        let action = if self.version >= WL_POINTER_RELEASE_SINCE_VERSION {
            WlReleaseAction::Release
        } else {
            WlReleaseAction::Destroy
        };
        wayland.release_pointer(pointer_id, action);
    }

    /// `wl_keyboard.keymap` callback (`keyboard_keymap_cb`).
    ///
    /// Mirrors upstream `size++` NUL-terminated `mmap` handling in safe Rust:
    /// accepts either `size` bytes (raw keymap text) or `size + 1` bytes with a
    /// trailing `b'\0'`.
    pub fn keyboard_keymap_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        xkb: &mut impl XkbBackend,
        format: u32,
        keymap_bytes: &[u8],
        size: u32,
    ) -> VlcResult<()> {
        window.msg_dbg(&format!("format {format} keymap of {size} bytes"));

        if KeymapFormat::try_from(format).ok() != Some(KeymapFormat::XkbV1) {
            let msg = format!("unsupported keymap format {format}");
            window.msg_err(&msg);
            return Err(VlcError::Unsupported(msg));
        }

        let Some(ctx_id) = self.xkb_ctx_id else {
            return Err(VlcError::NoObj);
        };

        let expected_len = usize::try_from(size)
            .map_err(|_| VlcError::InvalidArg("keymap size overflow".to_string()))?;
        let text_bytes = if keymap_bytes.len() == expected_len.saturating_add(1) {
            if keymap_bytes.last() != Some(&0) {
                return Err(VlcError::InvalidArg(
                    "keymap buffer missing trailing NUL".to_string(),
                ));
            }
            &keymap_bytes[..expected_len]
        } else if keymap_bytes.len() == expected_len {
            keymap_bytes.strip_suffix(&[0]).unwrap_or(keymap_bytes)
        } else {
            return Err(VlcError::InvalidArg(format!(
                "keymap length mismatch: expected {expected_len}, got {}",
                keymap_bytes.len()
            )));
        };

        let keymap_text = std::str::from_utf8(text_bytes)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in keymap: {e}")))?;

        // Clean up any previously compiled keymap/state before installing a new one.
        if let Some(old_state) = self.keystate_id.take() {
            xkb.unref_state(old_state);
        }
        if let Some(old_keymap) = self.keymap_id.take() {
            xkb.unref_keymap(old_keymap);
        }

        self.keymap_id = xkb.keymap_from_string(ctx_id, keymap_text);
        if let Some(keymap_id) = self.keymap_id {
            self.keystate_id = xkb.state_new(keymap_id);
            Ok(())
        } else {
            window.msg_err("keymap parse error");
            Err(VlcError::Generic("keymap parse error".to_string()))
        }
    }

    /// `wl_keyboard.enter` callback (`keyboard_enter_cb`).
    pub fn keyboard_enter_cb(&mut self, _serial: u32, _surface_id: u64, _keys: &[u32]) {}

    /// `wl_keyboard.leave` callback (`keyboard_leave_cb`).
    pub fn keyboard_leave_cb(&mut self, _serial: u32, _surface_id: u64) {}

    /// `wl_keyboard.key` callback (`keyboard_key_cb`).
    pub fn keyboard_key_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        xkb: &mut impl XkbBackend,
        _serial: u32,
        _time: u32,
        keycode: u32,
        state: u32,
    ) {
        if KeyboardKeyState::try_from(state).ok() != Some(KeyboardKeyState::Pressed) {
            return;
        }
        let Some(keystate_id) = self.keystate_id else {
            return;
        };

        let Some(xkb_keycode) = keycode.checked_add(WL_KEYBOARD_KEYCODE_OFFSET) else {
            return;
        };
        let vk = xkb.get_one(keystate_id, xkb_keycode);
        if vk != 0 {
            window.msg_dbg(&format!("key: 0x{vk:08x} (XKB: 0x{keycode:04x})"));
            window.report_key_press(vk);
        }
    }

    /// `wl_keyboard.modifiers` callback (`keyboard_modifiers_cb`).
    pub fn keyboard_modifiers_cb(
        &mut self,
        xkb: &mut impl XkbBackend,
        _serial: u32,
        depressed: u32,
        latched: u32,
        locked: u32,
        group: u32,
    ) {
        let Some(keystate_id) = self.keystate_id else {
            return;
        };
        xkb.state_update_mask(keystate_id, depressed, latched, locked, group);
    }

    /// `wl_keyboard.repeat_info` callback (`keyboard_repeat_info_cb`).
    pub fn keyboard_repeat_info_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        rate: i32,
        delay: i32,
    ) {
        self.repeat_rate = Some(rate);
        self.repeat_delay = Some(delay);
        window.msg_dbg(&format!("keyboard repeat info: {rate} Hz after {delay} ms"));
    }

    /// Creates and registers the `wl_keyboard` proxy (`keyboard_create`).
    pub fn keyboard_create(&mut self, wayland: &mut impl WaylandSeatBackend) {
        if self.keyboard_id.is_some() {
            return;
        }
        self.keyboard_id = wayland.get_keyboard(self.seat_id);
        if self.keyboard_id.is_some() {
            self.keymap_id = None;
            self.keystate_id = None;
        }
    }

    /// Releases or destroys the `wl_keyboard` proxy and XKB state (`keyboard_destroy`).
    pub fn keyboard_destroy(
        &mut self,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
    ) {
        let Some(keyboard_id) = self.keyboard_id.take() else {
            return;
        };
        let action = if self.version >= WL_KEYBOARD_RELEASE_SINCE_VERSION {
            WlReleaseAction::Release
        } else {
            WlReleaseAction::Destroy
        };
        wayland.release_keyboard(keyboard_id, action);

        if let Some(keymap_id) = self.keymap_id.take() {
            if let Some(keystate_id) = self.keystate_id.take() {
                xkb.unref_state(keystate_id);
            }
            xkb.unref_keymap(keymap_id);
        }
    }

    /// `wl_seat.capabilities` callback (`seat_capabilities_cb`).
    pub fn seat_capabilities_cb(
        &mut self,
        window: &mut impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
        capabilities: u32,
    ) {
        window.msg_dbg(&format!("seat capabilities: 0x{capabilities:x}"));

        if (capabilities & WL_SEAT_CAPABILITY_POINTER) != 0 {
            if window.var_inherit_bool("mouse-events") {
                self.pointer_create(window, wayland);
            }
        } else {
            self.pointer_destroy(wayland);
        }

        if (capabilities & WL_SEAT_CAPABILITY_KEYBOARD) != 0 {
            if self.xkb_ctx_id.is_some() {
                self.keyboard_create(wayland);
            }
        } else {
            self.keyboard_destroy(wayland, xkb);
        }
    }

    /// `wl_seat.name` callback (`seat_name_cb`).
    pub fn seat_name_cb(&mut self, window: &mut impl WindowCallbacks, name: &str) {
        self.seat_name = Some(name.to_string());
        window.msg_dbg(&format!("seat name: {name}"));
    }

    /// Returns the next cursor hide deadline for this seat (`seat_next_deadline`).
    pub fn next_deadline(&self) -> VlcTick {
        if self.pointer_id.is_some() {
            self.cursor_deadline
        } else {
            VLC_TICK_MAX
        }
    }

    /// Hides the pointer cursor if its deadline has elapsed (`seat_refresh`).
    pub fn refresh(&mut self, wayland: &mut impl WaylandSeatBackend, now: VlcTick) {
        if let Some(pointer_id) = self.pointer_id {
            if self.cursor_deadline <= now {
                wayland.pointer_set_cursor(pointer_id, self.cursor_serial, None, 0, 0);
                self.cursor_deadline = VLC_TICK_MAX;
            }
        }
    }

    /// Destroys all resources owned by this seat (`seat_destroy`).
    pub fn destroy(
        mut self,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
    ) {
        self.keyboard_destroy(wayland, xkb);
        if let Some(ctx_id) = self.xkb_ctx_id.take() {
            xkb.unref_context(ctx_id);
        }
        self.pointer_destroy(wayland);

        let action = if self.version >= WL_SEAT_RELEASE_SINCE_VERSION {
            WlReleaseAction::Release
        } else {
            WlReleaseAction::Destroy
        };
        wayland.release_seat(self.seat_id, action);
    }
}

/// Collection of active Wayland seats (`struct wl_list` of `seat_data` in `input.c`).
#[derive(Debug, Clone, Default)]
pub struct SeatList {
    pub seats: Vec<SeatData>,
}

impl SeatList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates and binds a new seat (`seat_create`).
    pub fn seat_create(
        &mut self,
        window: &impl WindowCallbacks,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
        name: u32,
        version: u32,
    ) -> VlcResult<()> {
        let clamped_version = version.min(WL_SEAT_MAX_VERSION);
        let seat_id = wayland
            .bind_seat(name, clamped_version)
            .ok_or(VlcError::NoObj)?;

        let xkb_ctx_id = if window.var_inherit_bool("keyboard-events") {
            xkb.create_context()
        } else {
            None
        };

        let seat = SeatData {
            name,
            version: clamped_version,
            seat_id,
            seat_name: None,
            pointer_id: None,
            cursor_timeout: 0,
            cursor_deadline: VLC_TICK_MAX,
            cursor_serial: 0,
            xkb_ctx_id,
            keyboard_id: None,
            keymap_id: None,
            keystate_id: None,
            repeat_rate: None,
            repeat_delay: None,
        };
        // `wl_list_insert(list, &sd->node)` inserts at the head of the list.
        self.seats.insert(0, seat);
        Ok(())
    }

    /// Finds and destroys the seat matching `name` (`seat_destroy_one`).
    pub fn seat_destroy_one(
        &mut self,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
        name: u32,
    ) -> VlcResult<()> {
        let Some(pos) = self.seats.iter().position(|sd| sd.name == name) else {
            return Err(VlcError::NotFound(format!("seat {name} not found")));
        };
        let sd = self.seats.remove(pos);
        sd.destroy(wayland, xkb);
        Ok(())
    }

    /// Destroys every seat in the list (`seat_destroy_all`).
    pub fn seat_destroy_all(
        &mut self,
        wayland: &mut impl WaylandSeatBackend,
        xkb: &mut impl XkbBackend,
    ) {
        while !self.seats.is_empty() {
            let sd = self.seats.remove(0);
            sd.destroy(wayland, xkb);
        }
    }

    /// Computes the next `poll()` timeout in milliseconds at `now` (`seat_next_timeout`).
    ///
    /// Returns `-1` when no cursor hide deadline is armed, `0` when already
    /// expired, or `(deadline - now) / 1000 + 1` ms otherwise.
    pub fn seat_next_timeout_at(&self, now: VlcTick) -> i32 {
        let mut deadline = VLC_TICK_MAX;
        for sd in &self.seats {
            let d = sd.next_deadline();
            if deadline > d {
                deadline = d;
            }
        }
        if deadline == VLC_TICK_MAX {
            return -1;
        }
        if now >= deadline {
            return 0;
        }
        i32::try_from((deadline - now) / 1000 + 1).unwrap_or(i32::MAX)
    }

    /// Computes the next timeout in milliseconds relative to [`vlc_tick_now`].
    pub fn seat_next_timeout(&self) -> i32 {
        self.seat_next_timeout_at(vlc_tick_now())
    }

    /// Refreshes all seats at `now`, hiding expired cursors (`seat_timeout`).
    pub fn seat_timeout_at(&mut self, wayland: &mut impl WaylandSeatBackend, now: VlcTick) {
        for sd in &mut self.seats {
            sd.refresh(wayland, now);
        }
    }

    /// Refreshes all seats using [`vlc_tick_now`] (`seat_timeout`).
    pub fn seat_timeout(&mut self, wayland: &mut impl WaylandSeatBackend) {
        self.seat_timeout_at(wayland, vlc_tick_now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_point_and_button_mapping() {
        assert_eq!(wl_fixed_from_int(10), WlFixed(2560));
        assert_eq!(wl_fixed_to_int(WlFixed(2560)), 10);
        assert_eq!(wl_fixed_to_int(WlFixed(-2560)), -10);
        assert_eq!(WlFixed::from_f64(12.5).to_f64(), 12.5);

        assert_eq!(MouseButton::from_linux_btn(BTN_LEFT), Some(MouseButton::Left));
        assert_eq!(MouseButton::from_linux_btn(BTN_RIGHT), Some(MouseButton::Right));
        assert_eq!(
            MouseButton::from_linux_btn(BTN_MIDDLE),
            Some(MouseButton::Center)
        );
        assert_eq!(MouseButton::from_linux_btn(0x113), None);
        assert_eq!(MouseButton::WheelDown.to_vlc_code(), MOUSE_BUTTON_WHEEL_DOWN);
    }

    #[test]
    fn pointer_axis_scroll_and_cursor_timeout_lifecycle() {
        let mut window = MockWindow::new();
        window.set_var("mouse-hide-timeout", VlcValue::Int(500));
        let mut wayland = VirtualWaylandBackend::new();
        let mut xkb = PureXkbBackend::new();
        let mut list = SeatList::new();

        list.seat_create(&window, &mut wayland, &mut xkb, 7, 9)
            .expect("seat_create should succeed");
        assert_eq!(list.seats[0].version, WL_SEAT_MAX_VERSION);
        assert_eq!(list.seat_next_timeout_at(1_000), -1);

        list.seats[0].seat_capabilities_cb(
            &mut window,
            &mut wayland,
            &mut xkb,
            WL_SEAT_CAPABILITY_POINTER,
        );
        assert!(list.seats[0].pointer_id.is_some());

        // Enter at t=10_000 us -> deadline = 10_000 + 500_000 = 510_000 us.
        list.seats[0].pointer_enter_cb_at(
            &mut window,
            &mut wayland,
            42,
            1,
            wl_fixed_from_int(100),
            wl_fixed_from_int(200),
            10_000,
        );
        assert_eq!(list.seat_next_timeout_at(10_000), 501);
        assert_eq!(list.seat_next_timeout_at(510_000), 0);

        // Scroll -15.0 units vertically => 2 wheel-up press+release pairs.
        list.seats[0].pointer_axis_cb_at(
            &mut window,
            &mut wayland,
            43,
            WL_POINTER_AXIS_VERTICAL_SCROLL,
            WlFixed::from_int(-15),
            20_000,
        );
        let wheel_events: Vec<_> = window
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    RecordedWindowEvent::MousePressed(MouseButton::WheelUp)
                        | RecordedWindowEvent::MouseReleased(MouseButton::WheelUp)
                )
            })
            .collect();
        assert_eq!(wheel_events.len(), 4);

        // Deadline pushed to 20_000 + 500_000 = 520_000 us; refresh at 520_000 hides cursor.
        list.seat_timeout_at(&mut wayland, 520_000);
        assert_eq!(list.seat_next_timeout_at(520_000), -1);
        assert!(matches!(
            wayland.calls.last(),
            Some(WaylandCall::SetCursor {
                surface_id: None,
                hotspot_x: 0,
                hotspot_y: 0,
                ..
            })
        ));

        list.seat_destroy_all(&mut wayland, &mut xkb);
        assert!(list.seats.is_empty());
        assert!(xkb.contexts.is_empty());
    }

    #[test]
    fn keyboard_keymap_modifiers_and_key_press() {
        let mut window = MockWindow::new();
        let mut wayland = VirtualWaylandBackend::new();
        let mut xkb = PureXkbBackend::new();
        let mut list = SeatList::new();

        list.seat_create(&window, &mut wayland, &mut xkb, 1, 2)
            .unwrap();
        // Version 2 uses `Destroy` rather than `Release`.
        list.seats[0].seat_capabilities_cb(
            &mut window,
            &mut wayland,
            &mut xkb,
            WL_SEAT_CAPABILITY_KEYBOARD,
        );
        assert!(list.seats[0].keyboard_id.is_some());

        // Unsupported keymap format is rejected cleanly.
        assert!(list.seats[0]
            .keyboard_keymap_cb(
                &mut window,
                &mut xkb,
                WL_KEYBOARD_KEYMAP_FORMAT_NO_KEYMAP,
                b"",
                0,
            )
            .is_err());

        // Valid XKB_V1 keymap with trailing NUL (`size + 1` semantics).
        let raw_keymap = b"key 38 = 97;\0";
        list.seats[0]
            .keyboard_keymap_cb(
                &mut window,
                &mut xkb,
                WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1,
                raw_keymap,
                (raw_keymap.len() - 1) as u32,
            )
            .expect("XKB_V1 keymap should parse");

        // evdev keycode 30 + 8 = 38 => 'a' (97), and with Shift (bit 0) => 'A' (65).
        list.seats[0].keyboard_key_cb(
            &mut window,
            &mut xkb,
            1,
            100,
            30,
            WL_KEYBOARD_KEY_STATE_PRESSED,
        );
        list.seats[0].keyboard_modifiers_cb(&mut xkb, 2, 1, 0, 0, 0);
        list.seats[0].keyboard_key_cb(
            &mut window,
            &mut xkb,
            3,
            110,
            30,
            WL_KEYBOARD_KEY_STATE_PRESSED,
        );
        // Released events must not emit a keypress.
        list.seats[0].keyboard_key_cb(
            &mut window,
            &mut xkb,
            4,
            120,
            30,
            WL_KEYBOARD_KEY_STATE_RELEASED,
        );

        let keys: Vec<u32> = window
            .events
            .iter()
            .filter_map(|e| match e {
                RecordedWindowEvent::KeyPress(vk) => Some(*vk),
                _ => None,
            })
            .collect();
        assert_eq!(keys, vec![b'a' as u32, b'A' as u32]);

        assert!(list.seat_destroy_one(&mut wayland, &mut xkb, 1).is_ok());
        assert!(list.seat_destroy_one(&mut wayland, &mut xkb, 1).is_err());
        assert!(wayland.calls.iter().any(|c| matches!(
            c,
            WaylandCall::ReleaseKeyboard {
                action: WlReleaseAction::Destroy,
                ..
            }
        )));
        assert!(wayland.calls.iter().any(|c| matches!(
            c,
            WaylandCall::ReleaseSeat {
                action: WlReleaseAction::Destroy,
                ..
            }
        )));
    }
}
