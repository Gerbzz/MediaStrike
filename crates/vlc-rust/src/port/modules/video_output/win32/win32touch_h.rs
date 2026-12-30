//! Pure-Rust port of `videolan/vlc` header `modules/video_output/win32/win32touch.h`.
//!
//! Copyright © 2013-2014 VideoLAN
//!
//! Upstream authors:
//! - Ludovic Fauvet <etix@videolan.org>
//! - Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free
//! Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version (`LGPL-2.1-or-later`).
//!
//! This module ports the public Win32 touch-gesture interface (`WM_GESTURE`,
//! opaque `win32_gesture_sys_t`, `InitGestures`, `DecodeGesture`, and
//! `CloseGestures`) into 100% self-contained safe Rust.

use std::collections::HashMap;

use crate::prelude::*;

/// Windows `WM_GESTURE` window message identifier (`0x0119`).
pub const WM_GESTURE: u32 = 0x0119;

/// Windows `WM_VSCROLL` message identifier passed through gesture handling.
pub const WM_VSCROLL: u32 = 0x0115;

/// Win32 `GESTUREINFO::dwID` values (`winuser.h`).
pub const GID_BEGIN: u32 = 1;
pub const GID_END: u32 = 2;
pub const GID_ZOOM: u32 = 3;
pub const GID_PAN: u32 = 4;
pub const GID_ROTATE: u32 = 5;
pub const GID_TWOFINGERTAP: u32 = 6;
pub const GID_PRESSANDTAP: u32 = 7;

/// Win32 `GESTUREINFO::dwFlags` bitmask values (`winuser.h`).
pub const GF_BEGIN: u32 = 0x0000_0001;
pub const GF_INERTIA: u32 = 0x0000_0002;
pub const GF_END: u32 = 0x0000_0004;

/// Win32 `GESTURECONFIG` pan flags (`winuser.h`).
pub const GC_PAN: u32 = 0x0000_0001;
pub const GC_PAN_WITH_SINGLE_FINGER_VERTICALLY: u32 = 0x0000_0002;
pub const GC_PAN_WITH_SINGLE_FINGER_HORIZONTALLY: u32 = 0x0000_0004;
pub const GC_PAN_WITH_GUTTER: u32 = 0x0000_0008;
pub const GC_PAN_WITH_INERTIA: u32 = 0x0000_0010;

/// Safe pure-Rust representation of a Win32 `HWND` window handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl From<usize> for Hwnd {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

/// Upstream Win32 `HWND` alias.
pub type HWND = Hwnd;

/// Safe pure-Rust representation of a Win32 `HGESTUREINFO` gesture handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HGestureInfo(pub usize);

impl HGestureInfo {
    /// Null gesture-info handle.
    pub const NULL: Self = Self(0);

    /// Returns `true` if the handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl From<usize> for HGestureInfo {
    fn from(value: usize) -> Self {
        Self(value)
    }
}

/// Upstream Win32 `HGESTUREINFO` alias.
pub type HGESTUREINFO = HGestureInfo;

/// Screen coordinates (`POINTS`) carried inside a Win32 `GESTUREINFO`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GesturePoints {
    pub x: i16,
    pub y: i16,
}

/// Win32 `GESTURECONFIG` specification passed to `SetGestureConfig`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GestureConfig {
    pub dw_id: u32,
    pub dw_want: u32,
    pub dw_block: u32,
}

/// Win32 `GESTUREINFO` payload decoded from an `HGESTUREINFO` handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GestureInfo {
    pub dw_flags: u32,
    pub dw_id: u32,
    pub hwnd_target: Hwnd,
    pub pts_location: GesturePoints,
    pub dw_instance_id: u32,
    pub dw_sequence_id: u32,
    pub ull_arguments: u64,
    pub cb_extra_args: u32,
}

/// Active pan gesture classification tracked across `WM_GESTURE` events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GestureAction {
    #[default]
    Undefined = 0,
    Volume = 1,
    Jump = 2,
    Brightness = 3,
}

/// Semantic player actions emitted by touch-gesture recognition.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GestureActionKind {
    PlayPause,
    VolumeUp,
    VolumeDown,
    JumpForwardShort,
    JumpBackwardShort,
    JumpForwardMedium,
    JumpBackwardMedium,
    ToggleFullscreen,
    LeaveFullscreen,
    ViewpointFovIn,
    ViewpointFovOut,
}

impl GestureActionKind {
    /// Returns the VLC variable identifier string for `"key-action"` logging.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PlayPause => "play-pause",
            Self::VolumeUp => "vol-up",
            Self::VolumeDown => "vol-down",
            Self::JumpForwardShort => "jump-forward-short",
            Self::JumpBackwardShort => "jump-backward-short",
            Self::JumpForwardMedium => "jump-forward-medium",
            Self::JumpBackwardMedium => "jump-backward-medium",
            Self::ToggleFullscreen => "toggle-fullscreen",
            Self::LeaveFullscreen => "leave-fullscreen",
            Self::ViewpointFovIn => "viewpoint-fov-in",
            Self::ViewpointFovOut => "viewpoint-fov-out",
        }
    }
}

/// Minimal pure-Rust VLC object context (`vlc_object_t`) receiving gesture
/// variable updates and diagnostic errors.
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    pub vars: HashMap<String, VlcValue>,
    pub dispatched_actions: Vec<GestureActionKind>,
    pub errors: Vec<VlcError>,
}

impl VlcObject {
    /// Creates an empty VLC object context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets an integer variable (mirroring `var_SetInteger`).
    pub fn set_integer(&mut self, name: &str, value: i64) {
        self.vars.insert(name.to_owned(), VlcValue::Int(value));
    }

    /// Records a semantic gesture action and updates `"key-action"`.
    pub fn emit_action(&mut self, action: GestureActionKind) {
        self.dispatched_actions.push(action);
        self.set_integer("key-action", action as i64);
    }

    /// Records a diagnostic error (mirroring `msg_Err`).
    pub fn log_error(&mut self, err: VlcError) {
        self.errors.push(err);
    }
}

/// Upstream `vlc_object_t` alias.
pub type vlc_object_t = VlcObject;

/// Pure-Rust representation of `struct win32_gesture_sys_t`.
#[derive(Debug, Clone)]
pub struct Win32GestureSys {
    hwnd: Hwnd,
    is_projected: bool,
    config: GestureConfig,
    gesture_type: i32,
    action: GestureAction,
    begin_x: i32,
    begin_y: i32,
    last_y: i32,
    last_zoom: f64,
    ull_arguments: u64,
    two_fingers: bool,
    next_handle_id: usize,
    pending_gestures: HashMap<usize, GestureInfo>,
}

/// Upstream `struct win32_gesture_sys_t` alias.
pub type win32_gesture_sys_t = Win32GestureSys;

impl Win32GestureSys {
    /// Initializes touch gesture state for `hwnd` (`InitGestures`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` when `hwnd` is null.
    pub fn init(hwnd: Hwnd, is_projected: bool) -> VlcResult<Self> {
        if hwnd.is_null() {
            return Err(VlcError::InvalidArg("hwnd must not be null".to_owned()));
        }

        let config = if is_projected {
            // Do not intercept single-finger pan in projected mode; mouse events handle it.
            GestureConfig {
                dw_id: GID_PAN,
                dw_want: GC_PAN,
                dw_block: GC_PAN_WITH_INERTIA,
            }
        } else {
            GestureConfig {
                dw_id: GID_PAN,
                dw_want: GC_PAN
                    | GC_PAN_WITH_SINGLE_FINGER_HORIZONTALLY
                    | GC_PAN_WITH_SINGLE_FINGER_VERTICALLY,
                dw_block: GC_PAN_WITH_INERTIA,
            }
        };

        Ok(Self {
            hwnd,
            is_projected,
            config,
            gesture_type: 0,
            action: GestureAction::Undefined,
            begin_x: -1,
            begin_y: -1,
            last_y: -1,
            last_zoom: 1.0,
            ull_arguments: 0,
            two_fingers: false,
            next_handle_id: 1,
            pending_gestures: HashMap::new(),
        })
    }

    /// Returns the associated target window handle.
    pub const fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Returns `true` if initialized in 360°/projected mode.
    pub const fn is_projected(&self) -> bool {
        self.is_projected
    }

    /// Returns the computed Win32 `GESTURECONFIG`.
    pub const fn config(&self) -> GestureConfig {
        self.config
    }

    /// Returns the current gesture action classification.
    pub const fn current_action(&self) -> GestureAction {
        self.action
    }

    /// Registers a `GestureInfo` packet and returns a synthetic `HGestureInfo`
    /// handle suitable for passing to `DecodeGesture`.
    pub fn register_gesture_info(&mut self, info: GestureInfo) -> HGestureInfo {
        let id = self.next_handle_id;
        self.next_handle_id = self.next_handle_id.saturating_add(1).max(1);
        self.pending_gestures.insert(id, info);
        HGestureInfo(id)
    }

    /// Decodes a `GestureInfo` payload directly using either the projected or
    /// standard action recognizer.
    pub fn decode_info(&mut self, obj: &mut VlcObject, info: &GestureInfo) -> bool {
        if self.is_projected {
            self.decode_projection(obj, info)
        } else {
            self.decode_action(obj, info)
        }
    }

    /// Resolves `h_gesture_info` and processes the gesture (`DecodeGesture`).
    ///
    /// When the gesture is handled, the handle is closed (removed) and `true`
    /// is returned. Missing or null handles log an error and return `false`.
    pub fn decode(&mut self, obj: &mut VlcObject, h_gesture_info: HGestureInfo) -> bool {
        if h_gesture_info.is_null() {
            return false;
        }

        let Some(info) = self.pending_gestures.get(&h_gesture_info.0).copied() else {
            obj.log_error(VlcError::InvalidArg(
                "Could not retrieve a valid GESTUREINFO structure".to_owned(),
            ));
            return false;
        };

        if self.decode_info(obj, &info) {
            self.pending_gestures.remove(&h_gesture_info.0);
            true
        } else {
            false
        }
    }

    fn reset_gesture_state(&mut self) {
        self.action = GestureAction::Undefined;
        self.gesture_type = -1;
        self.begin_x = -1;
        self.begin_y = -1;
        self.two_fingers = false;
    }

    fn handle_begin(&mut self, info: &GestureInfo) {
        self.begin_x = i32::from(info.pts_location.x);
        self.begin_y = i32::from(info.pts_location.y);
        self.last_y = self.begin_y;
        self.two_fingers = false;
    }

    fn update_pan_volume(&mut self, obj: &mut VlcObject, y: i32) {
        let offset = self.last_y - y;
        if offset > 100 {
            obj.emit_action(GestureActionKind::VolumeUp);
            self.last_y = y;
        } else if offset < -100 {
            obj.emit_action(GestureActionKind::VolumeDown);
            self.last_y = y;
        }
    }

    fn decode_action(&mut self, obj: &mut VlcObject, info: &GestureInfo) -> bool {
        let x = i32::from(info.pts_location.x);
        let y = i32::from(info.pts_location.y);

        match info.dw_id {
            GID_BEGIN => {
                self.handle_begin(info);
                false
            }
            GID_END => {
                if self.gesture_type != 0 && self.action == GestureAction::Jump {
                    let kind = if self.begin_x > x {
                        if self.two_fingers {
                            GestureActionKind::JumpBackwardMedium
                        } else {
                            GestureActionKind::JumpBackwardShort
                        }
                    } else if self.two_fingers {
                        GestureActionKind::JumpForwardMedium
                    } else {
                        GestureActionKind::JumpForwardShort
                    };
                    obj.emit_action(kind);
                }
                self.reset_gesture_state();
                false
            }
            GID_PAN => {
                self.gesture_type = GID_PAN as i32;
                if (info.dw_flags & GF_BEGIN) != 0 {
                    self.begin_x = x;
                    self.begin_y = y;
                }
                if (info.ull_arguments as u32) > 0 {
                    self.two_fingers = true;
                }
                if self.action == GestureAction::Undefined {
                    let dx = (self.begin_x - x).abs();
                    let dy = (self.begin_y - y).abs();
                    if dx + dy > 50 {
                        self.action = if dx > dy {
                            GestureAction::Jump
                        } else if self.two_fingers {
                            GestureAction::Brightness
                        } else {
                            GestureAction::Volume
                        };
                    }
                }
                if self.action == GestureAction::Volume {
                    self.update_pan_volume(obj, y);
                }
                true
            }
            GID_TWOFINGERTAP => {
                self.gesture_type = GID_TWOFINGERTAP as i32;
                obj.emit_action(GestureActionKind::PlayPause);
                true
            }
            GID_ZOOM => {
                self.gesture_type = GID_ZOOM as i32;
                match info.dw_flags {
                    GF_BEGIN => {
                        self.ull_arguments = info.ull_arguments;
                    }
                    GF_END => {
                        if self.ull_arguments > 0 {
                            let k = (info.ull_arguments as f64) / (self.ull_arguments as f64);
                            if k > 1.0 {
                                obj.emit_action(GestureActionKind::ToggleFullscreen);
                            } else {
                                obj.emit_action(GestureActionKind::LeaveFullscreen);
                            }
                        }
                    }
                    other => {
                        obj.log_error(VlcError::Unsupported(format!(
                            "Unmanaged dwFlag: {other:#x}"
                        )));
                    }
                }
                true
            }
            WM_VSCROLL => true,
            _ => false,
        }
    }

    fn decode_projection(&mut self, obj: &mut VlcObject, info: &GestureInfo) -> bool {
        let x = i32::from(info.pts_location.x);
        let y = i32::from(info.pts_location.y);

        match info.dw_id {
            GID_BEGIN => {
                self.handle_begin(info);
                false
            }
            GID_END => {
                if self.gesture_type != 0
                    && self.action == GestureAction::Jump
                    && self.two_fingers
                {
                    let kind = if self.begin_x > x {
                        GestureActionKind::JumpBackwardShort
                    } else {
                        GestureActionKind::JumpForwardShort
                    };
                    obj.emit_action(kind);
                }
                self.reset_gesture_state();
                false
            }
            GID_PAN => {
                self.gesture_type = GID_PAN as i32;
                if (info.dw_flags & GF_BEGIN) != 0 {
                    self.begin_x = x;
                    self.begin_y = y;
                }
                if (info.ull_arguments as u32) > 0 {
                    self.two_fingers = true;
                }
                if self.two_fingers && self.action == GestureAction::Undefined {
                    let dx = (self.begin_x - x).abs();
                    let dy = (self.begin_y - y).abs();
                    if dx + dy > 50 {
                        self.action = if dx > dy {
                            GestureAction::Jump
                        } else {
                            GestureAction::Volume
                        };
                    }
                }
                if self.action == GestureAction::Volume {
                    self.update_pan_volume(obj, y);
                }
                true
            }
            GID_TWOFINGERTAP => {
                self.gesture_type = GID_TWOFINGERTAP as i32;
                obj.emit_action(GestureActionKind::PlayPause);
                true
            }
            GID_ZOOM => {
                self.gesture_type = GID_ZOOM as i32;
                if info.dw_flags == GF_BEGIN {
                    self.ull_arguments = info.ull_arguments;
                    self.last_zoom = 1.0;
                } else if self.ull_arguments > 0 {
                    let k = (info.ull_arguments as f64) / (self.ull_arguments as f64);
                    if k > self.last_zoom * 1.01 {
                        obj.emit_action(GestureActionKind::ViewpointFovIn);
                        self.last_zoom = k;
                    } else if k < self.last_zoom * 0.99 {
                        obj.emit_action(GestureActionKind::ViewpointFovOut);
                        self.last_zoom = k;
                    }
                }
                true
            }
            WM_VSCROLL => true,
            _ => false,
        }
    }
}

/// Initializes Win32 touch gesture recognition (`InitGestures` in `win32touch.h`).
///
/// Returns `None` if `hwnd` is null.
pub fn InitGestures(hwnd: HWND, b_is_projected: bool) -> Option<Box<win32_gesture_sys_t>> {
    Win32GestureSys::init(hwnd, b_is_projected)
        .ok()
        .map(Box::new)
}

/// Decodes a Win32 gesture handle (`DecodeGesture` in `win32touch.h`).
pub fn DecodeGesture(
    p_this: &mut vlc_object_t,
    p_gesture: Option<&mut win32_gesture_sys_t>,
    h_gesture_info: HGESTUREINFO,
) -> bool {
    let Some(gesture) = p_gesture else {
        return false;
    };
    gesture.decode(p_this, h_gesture_info)
}

/// Releases a gesture recognizer instance (`CloseGestures` in `win32touch.h`).
pub fn CloseGestures(p_gesture: Option<Box<win32_gesture_sys_t>>) {
    drop(p_gesture);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wm_gesture_constant_and_null_hwnd_check() {
        assert_eq!(WM_GESTURE, 0x0119);
        assert!(InitGestures(Hwnd::NULL, false).is_none());
        assert!(InitGestures(Hwnd::NULL, true).is_none());
    }

    #[test]
    fn init_gestures_config_differs_between_standard_and_projected() {
        let standard = InitGestures(Hwnd(0x1001), false).expect("valid hwnd should init");
        assert!(!standard.is_projected());
        assert_eq!(standard.config().dw_id, GID_PAN);
        assert_eq!(
            standard.config().dw_want,
            GC_PAN | GC_PAN_WITH_SINGLE_FINGER_HORIZONTALLY | GC_PAN_WITH_SINGLE_FINGER_VERTICALLY
        );
        assert_eq!(standard.config().dw_block, GC_PAN_WITH_INERTIA);
        CloseGestures(Some(standard));

        let projected = InitGestures(Hwnd(0x1002), true).expect("valid hwnd should init");
        assert!(projected.is_projected());
        assert_eq!(projected.config().dw_id, GID_PAN);
        assert_eq!(projected.config().dw_want, GC_PAN);
        assert_eq!(projected.config().dw_block, GC_PAN_WITH_INERTIA);
        CloseGestures(Some(projected));
    }

    #[test]
    fn decode_gesture_two_finger_tap_and_pan_volume() {
        let mut sys = InitGestures(Hwnd(42), false).unwrap();
        let mut obj = VlcObject::new();

        let tap_handle = sys.register_gesture_info(GestureInfo {
            dw_id: GID_TWOFINGERTAP,
            ..GestureInfo::default()
        });
        assert!(DecodeGesture(&mut obj, Some(sys.as_mut()), tap_handle));
        assert_eq!(obj.dispatched_actions, vec![GestureActionKind::PlayPause]);
        // Handled gesture closes the handle; reusing it fails.
        assert!(!DecodeGesture(&mut obj, Some(sys.as_mut()), tap_handle));

        let begin_handle = sys.register_gesture_info(GestureInfo {
            dw_id: GID_BEGIN,
            pts_location: GesturePoints { x: 200, y: 400 },
            ..GestureInfo::default()
        });
        assert!(!DecodeGesture(&mut obj, Some(sys.as_mut()), begin_handle));

        let pan_begin = sys.register_gesture_info(GestureInfo {
            dw_id: GID_PAN,
            dw_flags: GF_BEGIN,
            pts_location: GesturePoints { x: 200, y: 400 },
            ..GestureInfo::default()
        });
        assert!(DecodeGesture(&mut obj, Some(sys.as_mut()), pan_begin));
        assert_eq!(sys.current_action(), GestureAction::Undefined);

        let pan_move = sys.register_gesture_info(GestureInfo {
            dw_id: GID_PAN,
            dw_flags: 0,
            pts_location: GesturePoints { x: 200, y: 250 },
            ..GestureInfo::default()
        });
        assert!(DecodeGesture(&mut obj, Some(sys.as_mut()), pan_move));
        assert_eq!(sys.current_action(), GestureAction::Volume);
        assert_eq!(
            obj.dispatched_actions,
            vec![GestureActionKind::PlayPause, GestureActionKind::VolumeUp]
        );

        CloseGestures(Some(sys));
    }

    #[test]
    fn decode_gesture_projected_zoom_and_error_on_missing_handle() {
        let mut sys = InitGestures(Hwnd(99), true).unwrap();
        let mut obj = VlcObject::new();

        assert!(!DecodeGesture(&mut obj, None, HGestureInfo(1)));
        assert!(!DecodeGesture(
            &mut obj,
            Some(sys.as_mut()),
            HGestureInfo::NULL
        ));
        assert!(!DecodeGesture(&mut obj, Some(sys.as_mut()), HGestureInfo(999)));
        assert_eq!(obj.errors.len(), 1);

        let zoom_begin = sys.register_gesture_info(GestureInfo {
            dw_id: GID_ZOOM,
            dw_flags: GF_BEGIN,
            ull_arguments: 100,
            ..GestureInfo::default()
        });
        assert!(DecodeGesture(&mut obj, Some(sys.as_mut()), zoom_begin));

        let zoom_in = sys.register_gesture_info(GestureInfo {
            dw_id: GID_ZOOM,
            dw_flags: 0,
            ull_arguments: 120,
            ..GestureInfo::default()
        });
        assert!(DecodeGesture(&mut obj, Some(sys.as_mut()), zoom_in));
        assert_eq!(
            obj.dispatched_actions,
            vec![GestureActionKind::ViewpointFovIn]
        );

        CloseGestures(Some(sys));
    }
}
