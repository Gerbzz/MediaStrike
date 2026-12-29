//! Pure-Rust port of `videolan/vlc` `include/vlc_mouse.h`.
//!
//! Upstream provenance:
//! - Source: `include/vlc_mouse.h` (videolan/vlc)
//! - Copyright (C) 2009 Laurent Aimar
//! - License: LGPL-2.1-or-later (and GPL-2.0-or-later when combined with GPL VLC components)
//!
//! Provides mouse button constants, `VlcMouse` (`vlc_mouse_t`) state,
//! mouse event callback abstractions, and button/motion/transition helpers.

use std::convert::TryFrom;

#[allow(unused_imports)]
use crate::prelude::*;

/// Left mouse button index (`MOUSE_BUTTON_LEFT`).
pub const MOUSE_BUTTON_LEFT: i32 = 0;
/// Middle/center mouse button index (`MOUSE_BUTTON_CENTER`).
pub const MOUSE_BUTTON_CENTER: i32 = 1;
/// Right mouse button index (`MOUSE_BUTTON_RIGHT`).
pub const MOUSE_BUTTON_RIGHT: i32 = 2;
/// Mouse wheel up index (`MOUSE_BUTTON_WHEEL_UP`).
pub const MOUSE_BUTTON_WHEEL_UP: i32 = 3;
/// Mouse wheel down index (`MOUSE_BUTTON_WHEEL_DOWN`).
pub const MOUSE_BUTTON_WHEEL_DOWN: i32 = 4;
/// Mouse wheel left index (`MOUSE_BUTTON_WHEEL_LEFT`).
pub const MOUSE_BUTTON_WHEEL_LEFT: i32 = 5;
/// Mouse wheel right index (`MOUSE_BUTTON_WHEEL_RIGHT`).
pub const MOUSE_BUTTON_WHEEL_RIGHT: i32 = 6;
/// Number of defined mouse button indices (`MOUSE_BUTTON_MAX`).
pub const MOUSE_BUTTON_MAX: i32 = 7;

/// Mouse buttons (`enum vlc_mouse_button`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VlcMouseButton {
    Left = MOUSE_BUTTON_LEFT,
    Center = MOUSE_BUTTON_CENTER,
    Right = MOUSE_BUTTON_RIGHT,
    WheelUp = MOUSE_BUTTON_WHEEL_UP,
    WheelDown = MOUSE_BUTTON_WHEEL_DOWN,
    WheelLeft = MOUSE_BUTTON_WHEEL_LEFT,
    WheelRight = MOUSE_BUTTON_WHEEL_RIGHT,
}

impl VlcMouseButton {
    /// Returns the integer button index matching `enum vlc_mouse_button`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Returns the single-bit mask (`1 << button`) for this button.
    pub const fn mask(self) -> i32 {
        1_i32 << (self as i32)
    }
}

impl TryFrom<i32> for VlcMouseButton {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            MOUSE_BUTTON_LEFT => Ok(Self::Left),
            MOUSE_BUTTON_CENTER => Ok(Self::Center),
            MOUSE_BUTTON_RIGHT => Ok(Self::Right),
            MOUSE_BUTTON_WHEEL_UP => Ok(Self::WheelUp),
            MOUSE_BUTTON_WHEEL_DOWN => Ok(Self::WheelDown),
            MOUSE_BUTTON_WHEEL_LEFT => Ok(Self::WheelLeft),
            MOUSE_BUTTON_WHEEL_RIGHT => Ok(Self::WheelRight),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid mouse button index: {value}"
            ))),
        }
    }
}

/// Computes `1 << i_button` safely without panicking on out-of-range indices.
#[inline]
const fn button_mask(i_button: i32) -> i32 {
    if i_button >= 0 && i_button < 32 {
        (1_u32 << (i_button as u32)) as i32
    } else {
        0
    }
}

/// Mouse state (`struct vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VlcMouse {
    /// X coordinate.
    pub i_x: i32,
    /// Y coordinate.
    pub i_y: i32,
    /// Bitmask of pressed buttons.
    pub i_pressed: i32,
    /// Whether this state represents a double click.
    pub b_double_click: bool,
}

/// C-compatible type alias for `VlcMouse`.
#[allow(non_camel_case_types)]
pub type vlc_mouse_t = VlcMouse;

/// Safe Rust mouse event callback function pointer (`vlc_mouse_event`).
///
/// `mouse` is `None` to indicate an invalidated state (e.g. a new vout is
/// created or restarted), matching `NULL` in upstream C.
#[allow(non_camel_case_types)]
pub type vlc_mouse_event<T> = fn(mouse: Option<&VlcMouse>, user_data: &mut T);

/// Boxed mouse event callback without explicit `void *user_data`.
pub type VlcMouseEventCallback = Box<dyn FnMut(Option<&VlcMouse>) + Send>;

/// Trait for objects handling `vlc_mouse_event` notifications.
pub trait VlcMouseEventHandler {
    /// Processes a new mouse state, or `None` when the mouse state is invalidated.
    fn on_mouse_event(&mut self, mouse: Option<&VlcMouse>);
}

impl<F> VlcMouseEventHandler for F
where
    F: FnMut(Option<&VlcMouse>),
{
    fn on_mouse_event(&mut self, mouse: Option<&VlcMouse>) {
        self(mouse);
    }
}

impl VlcMouse {
    /// Creates a zero-initialized mouse state.
    pub const fn new() -> Self {
        Self {
            i_x: 0,
            i_y: 0,
            i_pressed: 0,
            b_double_click: false,
        }
    }

    /// Resets the mouse state (`vlc_mouse_Init`).
    #[inline]
    pub fn init(&mut self) {
        self.i_x = 0;
        self.i_y = 0;
        self.i_pressed = 0;
        self.b_double_click = false;
    }

    /// Marks `i_button` as pressed (`vlc_mouse_SetPressed`).
    #[inline]
    pub fn set_pressed(&mut self, i_button: i32) {
        self.i_pressed |= button_mask(i_button);
    }

    /// Marks a typed `VlcMouseButton` as pressed.
    #[inline]
    pub fn set_button_pressed(&mut self, button: VlcMouseButton) {
        self.i_pressed |= button.mask();
    }

    /// Marks `i_button` as released (`vlc_mouse_SetReleased`).
    #[inline]
    pub fn set_released(&mut self, i_button: i32) {
        self.i_pressed &= !button_mask(i_button);
    }

    /// Marks a typed `VlcMouseButton` as released.
    #[inline]
    pub fn set_button_released(&mut self, button: VlcMouseButton) {
        self.i_pressed &= !button.mask();
    }

    /// Sets the mouse coordinates (`vlc_mouse_SetPosition`).
    #[inline]
    pub fn set_position(&mut self, i_x: i32, i_y: i32) {
        self.i_x = i_x;
        self.i_y = i_y;
    }

    /// Returns `true` if `i_button` is currently pressed (`vlc_mouse_IsPressed`).
    #[inline]
    pub const fn is_pressed(&self, i_button: i32) -> bool {
        (self.i_pressed & button_mask(i_button)) != 0
    }

    /// Returns `true` if `button` is currently pressed.
    #[inline]
    pub const fn is_button_pressed(&self, button: VlcMouseButton) -> bool {
        (self.i_pressed & button.mask()) != 0
    }

    /// Returns `true` if the left button is pressed (`vlc_mouse_IsLeftPressed`).
    #[inline]
    pub const fn is_left_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_LEFT)
    }

    /// Returns `true` if the center button is pressed (`vlc_mouse_IsCenterPressed`).
    #[inline]
    pub const fn is_center_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_CENTER)
    }

    /// Returns `true` if the right button is pressed (`vlc_mouse_IsRightPressed`).
    #[inline]
    pub const fn is_right_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_RIGHT)
    }

    /// Returns `true` if wheel-up is pressed (`vlc_mouse_IsWheelUpPressed`).
    #[inline]
    pub const fn is_wheel_up_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_WHEEL_UP)
    }

    /// Returns `true` if wheel-down is pressed (`vlc_mouse_IsWheelDownPressed`).
    #[inline]
    pub const fn is_wheel_down_pressed(&self) -> bool {
        self.is_pressed(MOUSE_BUTTON_WHEEL_DOWN)
    }

    /// Computes `(dx, dy)` motion from `old` to `self` (`vlc_mouse_GetMotion`).
    #[inline]
    pub const fn motion_from(&self, old: &Self) -> (i32, i32) {
        (
            self.i_x.wrapping_sub(old.i_x),
            self.i_y.wrapping_sub(old.i_y),
        )
    }

    /// Returns `true` if position or pressed button mask changed (`vlc_mouse_HasChanged`).
    #[inline]
    pub const fn has_changed_from(&self, old: &Self) -> bool {
        old.i_x != self.i_x || old.i_y != self.i_y || old.i_pressed != self.i_pressed
    }

    /// Returns `true` if coordinates changed (`vlc_mouse_HasMoved`).
    #[inline]
    pub const fn has_moved_from(&self, old: &Self) -> bool {
        old.i_x != self.i_x || old.i_y != self.i_y
    }

    /// Returns `true` if left button is pressed in `self` and coordinates changed (`vlc_mouse_HasDragged`).
    #[inline]
    pub const fn has_dragged_from(&self, old: &Self) -> bool {
        self.is_left_pressed() && self.has_moved_from(old)
    }

    /// Returns `true` if pressed button mask changed (`vlc_mouse_HasButton`).
    #[inline]
    pub const fn has_button_changed_from(&self, old: &Self) -> bool {
        old.i_pressed != self.i_pressed
    }

    /// Returns `true` if `i_button` transitioned from released in `old` to pressed in `self` (`vlc_mouse_HasPressed`).
    #[inline]
    pub const fn has_pressed_since(&self, old: &Self, i_button: i32) -> bool {
        let i_mask = button_mask(i_button);
        (old.i_pressed & i_mask) == 0 && (self.i_pressed & i_mask) != 0
    }

    /// Returns `true` if `i_button` transitioned from pressed in `old` to released in `self` (`vlc_mouse_HasReleased`).
    #[inline]
    pub const fn has_released_since(&self, old: &Self, i_button: i32) -> bool {
        let i_mask = button_mask(i_button);
        (old.i_pressed & i_mask) != 0 && (self.i_pressed & i_mask) == 0
    }
}

/// Initializes a `VlcMouse` to zeroed coordinates, no pressed buttons, and `b_double_click = false`.
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mouse_Init(p_mouse: &mut VlcMouse) {
    p_mouse.init();
}

/// Marks `i_button` as pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mouse_SetPressed(p_mouse: &mut VlcMouse, i_button: i32) {
    p_mouse.set_pressed(i_button);
}

/// Marks `i_button` as released in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mouse_SetReleased(p_mouse: &mut VlcMouse, i_button: i32) {
    p_mouse.set_released(i_button);
}

/// Sets the `(i_x, i_y)` coordinates of `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mouse_SetPosition(p_mouse: &mut VlcMouse, i_x: i32, i_y: i32) {
    p_mouse.set_position(i_x, i_y);
}

/// Returns `true` if `i_button` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsPressed(p_mouse: &VlcMouse, i_button: i32) -> bool {
    p_mouse.is_pressed(i_button)
}

/// Returns `true` if `MOUSE_BUTTON_LEFT` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsLeftPressed(p_mouse: &VlcMouse) -> bool {
    vlc_mouse_IsPressed(p_mouse, MOUSE_BUTTON_LEFT)
}

/// Returns `true` if `MOUSE_BUTTON_CENTER` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsCenterPressed(p_mouse: &VlcMouse) -> bool {
    vlc_mouse_IsPressed(p_mouse, MOUSE_BUTTON_CENTER)
}

/// Returns `true` if `MOUSE_BUTTON_RIGHT` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsRightPressed(p_mouse: &VlcMouse) -> bool {
    vlc_mouse_IsPressed(p_mouse, MOUSE_BUTTON_RIGHT)
}

/// Returns `true` if `MOUSE_BUTTON_WHEEL_UP` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsWheelUpPressed(p_mouse: &VlcMouse) -> bool {
    vlc_mouse_IsPressed(p_mouse, MOUSE_BUTTON_WHEEL_UP)
}

/// Returns `true` if `MOUSE_BUTTON_WHEEL_DOWN` is pressed in `p_mouse`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_IsWheelDownPressed(p_mouse: &VlcMouse) -> bool {
    vlc_mouse_IsPressed(p_mouse, MOUSE_BUTTON_WHEEL_DOWN)
}

/// Stores the motion delta `(p_new - p_old)` into `pi_x` and `pi_y`.
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mouse_GetMotion(
    pi_x: &mut i32,
    pi_y: &mut i32,
    p_old: &VlcMouse,
    p_new: &VlcMouse,
) {
    let (dx, dy) = p_new.motion_from(p_old);
    *pi_x = dx;
    *pi_y = dy;
}

/// Returns `true` if position or pressed button mask differs between `p_old` and `p_new`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasChanged(p_old: &VlcMouse, p_new: &VlcMouse) -> bool {
    p_new.has_changed_from(p_old)
}

/// Returns `true` if position differs between `p_old` and `p_new`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasMoved(p_old: &VlcMouse, p_new: &VlcMouse) -> bool {
    p_new.has_moved_from(p_old)
}

/// Returns `true` if `p_new` has the left button pressed and position differs from `p_old`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasDragged(p_old: &VlcMouse, p_new: &VlcMouse) -> bool {
    vlc_mouse_IsLeftPressed(p_new) && vlc_mouse_HasMoved(p_old, p_new)
}

/// Returns `true` if the pressed button mask differs between `p_old` and `p_new`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasButton(p_old: &VlcMouse, p_new: &VlcMouse) -> bool {
    p_new.has_button_changed_from(p_old)
}

/// Returns `true` if `i_button` was pressed between `p_old` and `p_new`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasPressed(
    p_old: &VlcMouse,
    p_new: &VlcMouse,
    i_button: i32,
) -> bool {
    p_new.has_pressed_since(p_old, i_button)
}

/// Returns `true` if `i_button` was released between `p_old` and `p_new`.
#[allow(non_snake_case)]
#[inline]
pub const fn vlc_mouse_HasReleased(
    p_old: &VlcMouse,
    p_new: &VlcMouse,
    i_button: i32,
) -> bool {
    p_new.has_released_since(p_old, i_button)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mouse_button_constants_and_conversion() {
        assert_eq!(MOUSE_BUTTON_LEFT, 0);
        assert_eq!(MOUSE_BUTTON_CENTER, 1);
        assert_eq!(MOUSE_BUTTON_RIGHT, 2);
        assert_eq!(MOUSE_BUTTON_WHEEL_UP, 3);
        assert_eq!(MOUSE_BUTTON_WHEEL_DOWN, 4);
        assert_eq!(MOUSE_BUTTON_WHEEL_LEFT, 5);
        assert_eq!(MOUSE_BUTTON_WHEEL_RIGHT, 6);
        assert_eq!(MOUSE_BUTTON_MAX, 7);

        assert_eq!(VlcMouseButton::try_from(0), Ok(VlcMouseButton::Left));
        assert_eq!(VlcMouseButton::try_from(6), Ok(VlcMouseButton::WheelRight));
        assert_eq!(VlcMouseButton::WheelRight.as_i32(), 6);
        assert_eq!(VlcMouseButton::Right.mask(), 1 << 2);
        assert!(VlcMouseButton::try_from(-1).is_err());
        assert!(VlcMouseButton::try_from(MOUSE_BUTTON_MAX).is_err());
    }

    #[test]
    fn test_init_and_button_press_release() {
        let mut mouse = VlcMouse {
            i_x: 42,
            i_y: 99,
            i_pressed: 0b111,
            b_double_click: true,
        };
        vlc_mouse_Init(&mut mouse);
        assert_eq!(mouse.i_x, 0);
        assert_eq!(mouse.i_y, 0);
        assert_eq!(mouse.i_pressed, 0);
        assert!(!mouse.b_double_click);

        vlc_mouse_SetPressed(&mut mouse, MOUSE_BUTTON_LEFT);
        vlc_mouse_SetPressed(&mut mouse, MOUSE_BUTTON_CENTER);
        vlc_mouse_SetPressed(&mut mouse, MOUSE_BUTTON_RIGHT);
        vlc_mouse_SetPressed(&mut mouse, MOUSE_BUTTON_WHEEL_UP);
        vlc_mouse_SetPressed(&mut mouse, MOUSE_BUTTON_WHEEL_DOWN);

        assert!(vlc_mouse_IsLeftPressed(&mouse));
        assert!(vlc_mouse_IsCenterPressed(&mouse));
        assert!(vlc_mouse_IsRightPressed(&mouse));
        assert!(vlc_mouse_IsWheelUpPressed(&mouse));
        assert!(vlc_mouse_IsWheelDownPressed(&mouse));
        assert!(!vlc_mouse_IsPressed(&mouse, MOUSE_BUTTON_WHEEL_LEFT));

        vlc_mouse_SetReleased(&mut mouse, MOUSE_BUTTON_CENTER);
        assert!(!vlc_mouse_IsCenterPressed(&mouse));
        assert!(vlc_mouse_IsLeftPressed(&mouse));

        // Out-of-range button indices must be safe no-ops.
        vlc_mouse_SetPressed(&mut mouse, -1);
        vlc_mouse_SetPressed(&mut mouse, 64);
        assert!(!vlc_mouse_IsPressed(&mouse, -1));
        assert!(!vlc_mouse_IsPressed(&mouse, 64));
    }

    #[test]
    fn test_position_and_motion() {
        let mut old = VlcMouse::new();
        vlc_mouse_SetPosition(&mut old, 100, 250);

        let mut current = old;
        vlc_mouse_SetPosition(&mut current, 145, 210);

        let mut dx = 0;
        let mut dy = 0;
        vlc_mouse_GetMotion(&mut dx, &mut dy, &old, &current);
        assert_eq!(dx, 45);
        assert_eq!(dy, -40);
        assert_eq!(current.motion_from(&old), (45, -40));
    }

    #[test]
    fn test_state_transitions_and_drag() {
        let mut old = VlcMouse::new();
        vlc_mouse_SetPosition(&mut old, 10, 20);
        vlc_mouse_SetPressed(&mut old, MOUSE_BUTTON_RIGHT);

        // Changing only b_double_click does not count as vlc_mouse_HasChanged.
        let mut only_dbl = old;
        only_dbl.b_double_click = true;
        assert!(!vlc_mouse_HasChanged(&old, &only_dbl));
        assert!(!vlc_mouse_HasMoved(&old, &only_dbl));
        assert!(!vlc_mouse_HasButton(&old, &only_dbl));

        // Press left, release right, and move -> dragged + changed + button transitions.
        let mut next = old;
        vlc_mouse_SetPosition(&mut next, 25, 30);
        vlc_mouse_SetPressed(&mut next, MOUSE_BUTTON_LEFT);
        vlc_mouse_SetReleased(&mut next, MOUSE_BUTTON_RIGHT);

        assert!(vlc_mouse_HasChanged(&old, &next));
        assert!(vlc_mouse_HasMoved(&old, &next));
        assert!(vlc_mouse_HasDragged(&old, &next));
        assert!(vlc_mouse_HasButton(&old, &next));
        assert!(vlc_mouse_HasPressed(&old, &next, MOUSE_BUTTON_LEFT));
        assert!(!vlc_mouse_HasReleased(&old, &next, MOUSE_BUTTON_LEFT));
        assert!(vlc_mouse_HasReleased(&old, &next, MOUSE_BUTTON_RIGHT));
        assert!(!vlc_mouse_HasPressed(&old, &next, MOUSE_BUTTON_RIGHT));

        // Moving without left button pressed is not dragging.
        let mut moved_only = VlcMouse::new();
        vlc_mouse_SetPosition(&mut moved_only, 50, 60);
        assert!(vlc_mouse_HasMoved(&old, &moved_only));
        assert!(!vlc_mouse_HasDragged(&old, &moved_only));
    }

    #[test]
    fn test_mouse_event_callback() {
        fn on_event(mouse: Option<&VlcMouse>, events: &mut Vec<Option<(i32, i32)>>) {
            events.push(mouse.map(|m| (m.i_x, m.i_y)));
        }

        let cb: vlc_mouse_event<Vec<Option<(i32, i32)>>> = on_event;
        let mut log = Vec::new();
        let mut m = VlcMouse::new();
        vlc_mouse_SetPosition(&mut m, 320, 240);

        cb(Some(&m), &mut log);
        cb(None, &mut log);

        assert_eq!(log, vec![Some((320, 240)), None]);

        let mut invalidations = 0usize;
        let mut handler = |mouse: Option<&VlcMouse>| {
            if mouse.is_none() {
                invalidations += 1;
            }
        };
        handler.on_mouse_event(Some(&m));
        handler.on_mouse_event(None);
        assert_eq!(invalidations, 1);
    }
}
