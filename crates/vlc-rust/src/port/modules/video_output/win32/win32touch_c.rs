//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/win32touch.c`
//! (and its companion declarations in `win32touch.h`).
//!
//! Copyright © 2013-2014 VideoLAN
//! Upstream authors: Ludovic Fauvet <etix@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Windows `WM_GESTURE` message identifier (`0x0119`, from `win32touch.h` / `WinUser.h`).
pub const WM_GESTURE: u32 = 0x0119;
/// Windows `WM_VSCROLL` message identifier (`0x0115`, from `WinUser.h`).
pub const WM_VSCROLL: u32 = 0x0115;

/// Gesture IDs (`GID_*` from `WinUser.h`).
pub const GID_BEGIN: u32 = 1;
pub const GID_END: u32 = 2;
pub const GID_ZOOM: u32 = 3;
pub const GID_PAN: u32 = 4;
pub const GID_ROTATE: u32 = 5;
pub const GID_TWOFINGERTAP: u32 = 6;
pub const GID_PRESSANDTAP: u32 = 7;

/// Gesture flags (`GF_*` from `WinUser.h`).
pub const GF_BEGIN: u32 = 0x0000_0001;
pub const GF_INERTIA: u32 = 0x0000_0002;
pub const GF_END: u32 = 0x0000_0004;

/// Gesture configuration flags (`GC_*` from `WinUser.h`).
pub const GC_PAN: u32 = 0x0000_0001;
pub const GC_PAN_WITH_SINGLE_FINGER_VERTICALLY: u32 = 0x0000_0002;
pub const GC_PAN_WITH_SINGLE_FINGER_HORIZONTALLY: u32 = 0x0000_0004;
pub const GC_PAN_WITH_GUTTER: u32 = 0x0000_0008;
pub const GC_PAN_WITH_INERTIA: u32 = 0x0000_0010;

/// Minimum Manhattan pan delta (in logical pixels) before classifying a pan gesture.
pub const GESTURE_PAN_DIRECTION_THRESHOLD: i32 = 50;
/// Minimum vertical delta before emitting a volume step action.
pub const GESTURE_VOLUME_STEP_THRESHOLD: i32 = 100;
/// Hysteresis multiplier for zooming FOV in during projection mode.
pub const GESTURE_PROJECTION_ZOOM_IN_RATIO: f64 = 1.01;
/// Hysteresis multiplier for zooming FOV out during projection mode.
pub const GESTURE_PROJECTION_ZOOM_OUT_RATIO: f64 = 0.99;

/// VLC object integer variable name used to dispatch key actions.
pub const KEY_ACTION_VAR: &str = "key-action";

/// Subset of `enum vlc_action_id` (`include/vlc_actions.h`) used by Win32 touch gestures.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcActionId {
    None = 0,
    PlayPause = 31,
    JumpBackwardShort = 39,
    JumpForwardShort = 40,
    JumpBackwardMedium = 41,
    JumpForwardMedium = 42,
    ViewpointFovIn = 82,
    ViewpointFovOut = 83,
    VolDown = 86,
    VolUp = 87,
    ToggleFullscreen = 90,
    LeaveFullscreen = 91,
}

impl VlcActionId {
    /// Returns the upstream `vlc_action_id_t` integer value.
    pub const fn as_i64(self) -> i64 {
        self as i32 as i64
    }
}

impl TryFrom<i64> for VlcActionId {
    type Error = VlcError;

    fn try_from(value: i64) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            31 => Ok(Self::PlayPause),
            39 => Ok(Self::JumpBackwardShort),
            40 => Ok(Self::JumpForwardShort),
            41 => Ok(Self::JumpBackwardMedium),
            42 => Ok(Self::JumpForwardMedium),
            82 => Ok(Self::ViewpointFovIn),
            83 => Ok(Self::ViewpointFovOut),
            86 => Ok(Self::VolDown),
            87 => Ok(Self::VolUp),
            90 => Ok(Self::ToggleFullscreen),
            91 => Ok(Self::LeaveFullscreen),
            other => Err(VlcError::InvalidArg(format!("unknown VlcActionId: {other}"))),
        }
    }
}

/// Active gesture classification (`GESTURE_ACTION_*` in `win32touch.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GestureAction {
    #[default]
    Undefined = 0,
    Volume = 1,
    Jump = 2,
    Brightness = 3,
}

/// Selects between standard playback gesture actions and 360° projection viewpoint control.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GestureDecodeMode {
    Action,
    Projection,
}

/// Screen coordinates (`POINTS` from `WinDef.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GesturePoints {
    pub x: i16,
    pub y: i16,
}

impl GesturePoints {
    /// Creates a new `GesturePoints` coordinate pair.
    pub const fn new(x: i16, y: i16) -> Self {
        Self { x, y }
    }
}

/// Win32 `GESTUREINFO` structure representation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GestureInfo {
    pub cb_size: u32,
    pub dw_flags: u32,
    pub dw_id: u32,
    pub hwnd_target: usize,
    pub pts_location: GesturePoints,
    pub dw_instance_id: u32,
    pub dw_sequence_id: u32,
    pub ull_arguments: u64,
    pub cb_extra_args: u32,
}

impl Default for GestureInfo {
    fn default() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>() as u32,
            dw_flags: 0,
            dw_id: 0,
            hwnd_target: 0,
            pts_location: GesturePoints::default(),
            dw_instance_id: 0,
            dw_sequence_id: 0,
            ull_arguments: 0,
            cb_extra_args: 0,
        }
    }
}

/// Win32 `GESTURECONFIG` structure representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GestureConfig {
    pub dw_id: u32,
    pub dw_want: u32,
    pub dw_block: u32,
}

/// Gesture recognition state (`struct win32_gesture_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Win32GestureSys {
    /// Current or last gesture ID (`DWORD i_type`).
    pub i_type: u32,
    /// Current classified pan action (`GESTURE_ACTION_*`).
    pub i_action: GestureAction,
    /// Gesture start X position.
    pub i_beginx: i32,
    /// Gesture start Y position.
    pub i_beginy: i32,
    /// Last known Y position for pan volume adjustments.
    pub i_lasty: i32,
    /// Last zoom factor in projection mode.
    pub f_lastzoom: f64,
    /// Base `ullArguments` value to compare zoom gestures against.
    pub i_ull_arguments: u64,
    /// Whether two fingers were detected during the active pan gesture.
    pub b_2fingers: bool,
    /// Active decoder implementation (`DecodeGestureAction` vs `DecodeGestureProjection`).
    pub decode_mode: GestureDecodeMode,
}

impl Win32GestureSys {
    /// Creates an initialized `Win32GestureSys` matching `InitGestures` defaults.
    pub fn new(is_projected: bool) -> Self {
        Self {
            i_type: 0,
            i_action: GestureAction::Undefined,
            i_beginx: -1,
            i_beginy: -1,
            i_lasty: -1,
            f_lastzoom: 0.0,
            i_ull_arguments: 0,
            b_2fingers: false,
            decode_mode: if is_projected {
                GestureDecodeMode::Projection
            } else {
                GestureDecodeMode::Action
            },
        }
    }

    /// Resets gesture state on `GID_END`.
    fn reset_on_end(&mut self) {
        self.i_action = GestureAction::Undefined;
        self.i_type = u32::MAX;
        self.i_beginx = -1;
        self.i_beginy = -1;
        self.b_2fingers = false;
    }

    /// Initializes start coordinates on `GID_BEGIN`.
    fn begin_at(&mut self, pts: GesturePoints) {
        self.i_beginx = i32::from(pts.x);
        self.i_beginy = i32::from(pts.y);
        self.i_lasty = self.i_beginy;
        self.b_2fingers = false;
    }
}

/// Sink for VLC object variable updates and diagnostic messages (`vlc_object_t`).
pub trait VlcGestureObject {
    /// Sets an integer variable on the VLC instance (e.g., `"key-action"`).
    fn var_set_integer(&mut self, name: &str, value: i64);

    /// Logs an error message (`msg_Err`).
    fn msg_err(&mut self, message: &str);
}

/// Concrete in-memory `VlcGestureObject` using `crate::prelude::VlcValue`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct VlcGestureContext {
    pub vars: HashMap<String, VlcValue>,
    pub emitted_actions: Vec<VlcActionId>,
    pub errors: Vec<String>,
}

impl VlcGestureContext {
    /// Creates an empty gesture context.
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcGestureObject for VlcGestureContext {
    fn var_set_integer(&mut self, name: &str, value: i64) {
        self.vars.insert(name.to_owned(), VlcValue::Int(value));
        if name == KEY_ACTION_VAR {
            if let Ok(action) = VlcActionId::try_from(value) {
                self.emitted_actions.push(action);
            }
        }
    }

    fn msg_err(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
}

/// Abstraction over the Win32 gesture API (`SetGestureConfig`, `GetGestureInfo`,
/// `CloseGestureInfoHandle`) so gesture logic executes in 100% safe pure Rust.
pub trait Win32GestureHost {
    /// Configures gesture tracking for `hwnd` (`SetGestureConfig`).
    fn set_gesture_config(&mut self, hwnd: usize, configs: &[GestureConfig]) -> VlcResult<()>;

    /// Retrieves `GESTUREINFO` for `h_gesture_info`, returning Win32 error code on failure.
    fn get_gesture_info(&self, h_gesture_info: usize) -> Result<GestureInfo, u32>;

    /// Closes an `HGESTUREINFO` handle (`CloseGestureInfoHandle`).
    fn close_gesture_info_handle(&mut self, h_gesture_info: usize);
}

/// Deterministic in-memory `Win32GestureHost` for pure-Rust orchestration and testing.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MemoryGestureHost {
    pub configured: Vec<(usize, Vec<GestureConfig>)>,
    pub gestures: HashMap<usize, GestureInfo>,
    pub closed_handles: HashSet<usize>,
    pub fail_set_config: bool,
    pub get_info_error: Option<u32>,
}

impl MemoryGestureHost {
    /// Creates an empty in-memory gesture host.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a `GestureInfo` payload under `handle`.
    pub fn insert_gesture(&mut self, handle: usize, info: GestureInfo) {
        self.gestures.insert(handle, info);
    }
}

impl Win32GestureHost for MemoryGestureHost {
    fn set_gesture_config(&mut self, hwnd: usize, configs: &[GestureConfig]) -> VlcResult<()> {
        if self.fail_set_config {
            return Err(VlcError::Generic("SetGestureConfig failed".to_owned()));
        }
        self.configured.push((hwnd, configs.to_vec()));
        Ok(())
    }

    fn get_gesture_info(&self, h_gesture_info: usize) -> Result<GestureInfo, u32> {
        if let Some(err) = self.get_info_error {
            return Err(err);
        }
        self.gestures.get(&h_gesture_info).cloned().ok_or(6)
    }

    fn close_gesture_info_handle(&mut self, h_gesture_info: usize) {
        self.closed_handles.insert(h_gesture_info);
    }
}

/// Builds the Win32 `GESTURECONFIG` matching `InitGestures(hwnd, b_isProjected)`.
pub fn build_gesture_config(is_projected: bool) -> GestureConfig {
    if is_projected {
        // Don't handle single-finger pan in projected mode; it is interpreted as mouse events.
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
    }
}

/// Shared pan initialization: updates type, `GF_BEGIN` origin, and two-finger detection.
fn begin_pan_update(gesture: &mut Win32GestureSys, gi: &GestureInfo) {
    gesture.i_type = GID_PAN;
    if (gi.dw_flags & GF_BEGIN) != 0 {
        gesture.i_beginx = i32::from(gi.pts_location.x);
        gesture.i_beginy = i32::from(gi.pts_location.y);
    }
    if (gi.ull_arguments as u32) > 0 {
        gesture.b_2fingers = true;
    }
}

/// Shared vertical volume stepping during `GESTURE_ACTION_VOLUME`.
fn handle_pan_volume(
    ctx: &mut impl VlcGestureObject,
    gesture: &mut Win32GestureSys,
    pts: GesturePoints,
) {
    let y = i32::from(pts.y);
    let offset = gesture.i_lasty - y;
    if offset > GESTURE_VOLUME_STEP_THRESHOLD {
        ctx.var_set_integer(KEY_ACTION_VAR, VlcActionId::VolUp.as_i64());
        gesture.i_lasty = y;
    } else if offset < -GESTURE_VOLUME_STEP_THRESHOLD {
        ctx.var_set_integer(KEY_ACTION_VAR, VlcActionId::VolDown.as_i64());
        gesture.i_lasty = y;
    }
}

/// Decodes standard playback gestures (`DecodeGestureAction` in `win32touch.c`).
pub fn decode_gesture_action(
    ctx: &mut impl VlcGestureObject,
    gesture: &mut Win32GestureSys,
    gi: &GestureInfo,
) -> bool {
    let mut handled = false;
    match gi.dw_id {
        GID_BEGIN => {
            gesture.begin_at(gi.pts_location);
        }
        GID_END => {
            if gesture.i_type != 0 && gesture.i_action == GestureAction::Jump {
                let action_id = if gesture.i_beginx > i32::from(gi.pts_location.x) {
                    if gesture.b_2fingers {
                        VlcActionId::JumpBackwardMedium
                    } else {
                        VlcActionId::JumpBackwardShort
                    }
                } else if gesture.b_2fingers {
                    VlcActionId::JumpForwardMedium
                } else {
                    VlcActionId::JumpForwardShort
                };
                ctx.var_set_integer(KEY_ACTION_VAR, action_id.as_i64());
            }
            gesture.reset_on_end();
        }
        GID_PAN => {
            begin_pan_update(gesture, gi);
            handled = true;

            if gesture.i_action == GestureAction::Undefined {
                let dx = (gesture.i_beginx - i32::from(gi.pts_location.x)).abs();
                let dy = (gesture.i_beginy - i32::from(gi.pts_location.y)).abs();
                if dx + dy > GESTURE_PAN_DIRECTION_THRESHOLD {
                    if dx > dy {
                        gesture.i_action = GestureAction::Jump;
                    } else if gesture.b_2fingers {
                        gesture.i_action = GestureAction::Brightness;
                    } else {
                        gesture.i_action = GestureAction::Volume;
                    }
                }
            }

            if gesture.i_action == GestureAction::Volume {
                handle_pan_volume(ctx, gesture, gi.pts_location);
            }
            // GESTURE_ACTION_BRIGHTNESS is currently unimplemented upstream.
        }
        GID_TWOFINGERTAP => {
            gesture.i_type = GID_TWOFINGERTAP;
            ctx.var_set_integer(KEY_ACTION_VAR, VlcActionId::PlayPause.as_i64());
            handled = true;
        }
        GID_ZOOM => {
            gesture.i_type = GID_ZOOM;
            match gi.dw_flags {
                GF_BEGIN => {
                    gesture.i_ull_arguments = gi.ull_arguments;
                }
                GF_END => {
                    let k = (gi.ull_arguments as f64) / (gesture.i_ull_arguments as f64);
                    let action_id = if k > 1.0 {
                        VlcActionId::ToggleFullscreen
                    } else {
                        VlcActionId::LeaveFullscreen
                    };
                    ctx.var_set_integer(KEY_ACTION_VAR, action_id.as_i64());
                }
                other => {
                    ctx.msg_err(&format!("Unmanaged dwFlag: {other:x}"));
                }
            }
            handled = true;
        }
        WM_VSCROLL => {
            handled = true;
        }
        _ => {}
    }
    handled
}

/// Decodes 360° projection viewpoint gestures (`DecodeGestureProjection` in `win32touch.c`).
pub fn decode_gesture_projection(
    ctx: &mut impl VlcGestureObject,
    gesture: &mut Win32GestureSys,
    gi: &GestureInfo,
) -> bool {
    let mut handled = false;
    match gi.dw_id {
        GID_BEGIN => {
            gesture.begin_at(gi.pts_location);
        }
        GID_END => {
            if gesture.i_type != 0
                && gesture.i_action == GestureAction::Jump
                && gesture.b_2fingers
            {
                let action_id = if gesture.i_beginx > i32::from(gi.pts_location.x) {
                    VlcActionId::JumpBackwardShort
                } else {
                    VlcActionId::JumpForwardShort
                };
                ctx.var_set_integer(KEY_ACTION_VAR, action_id.as_i64());
            }
            gesture.reset_on_end();
        }
        GID_PAN => {
            begin_pan_update(gesture, gi);
            handled = true;

            if gesture.b_2fingers && gesture.i_action == GestureAction::Undefined {
                let dx = (gesture.i_beginx - i32::from(gi.pts_location.x)).abs();
                let dy = (gesture.i_beginy - i32::from(gi.pts_location.y)).abs();
                if dx + dy > GESTURE_PAN_DIRECTION_THRESHOLD {
                    if dx > dy {
                        gesture.i_action = GestureAction::Jump;
                    } else {
                        gesture.i_action = GestureAction::Volume;
                    }
                }
            }

            if gesture.i_action == GestureAction::Volume {
                handle_pan_volume(ctx, gesture, gi.pts_location);
            }
        }
        GID_TWOFINGERTAP => {
            gesture.i_type = GID_TWOFINGERTAP;
            ctx.var_set_integer(KEY_ACTION_VAR, VlcActionId::PlayPause.as_i64());
            handled = true;
        }
        GID_ZOOM => {
            gesture.i_type = GID_ZOOM;
            handled = true;
            match gi.dw_flags {
                GF_BEGIN => {
                    gesture.i_ull_arguments = gi.ull_arguments;
                    gesture.f_lastzoom = 1.0;
                }
                _ => {
                    let k = (gi.ull_arguments as f64) / (gesture.i_ull_arguments as f64);
                    if k > gesture.f_lastzoom * GESTURE_PROJECTION_ZOOM_IN_RATIO {
                        ctx.var_set_integer(
                            KEY_ACTION_VAR,
                            VlcActionId::ViewpointFovIn.as_i64(),
                        );
                        gesture.f_lastzoom = k;
                    } else if k < gesture.f_lastzoom * GESTURE_PROJECTION_ZOOM_OUT_RATIO {
                        ctx.var_set_integer(
                            KEY_ACTION_VAR,
                            VlcActionId::ViewpointFovOut.as_i64(),
                        );
                        gesture.f_lastzoom = k;
                    }
                }
            }
        }
        WM_VSCROLL => {
            handled = true;
        }
        _ => {}
    }
    handled
}

/// Dispatches a decoded `GestureInfo` according to `gesture.decode_mode`.
pub fn decode_gesture_info(
    ctx: &mut impl VlcGestureObject,
    gesture: &mut Win32GestureSys,
    gi: &GestureInfo,
) -> bool {
    match gesture.decode_mode {
        GestureDecodeMode::Action => decode_gesture_action(ctx, gesture, gi),
        GestureDecodeMode::Projection => decode_gesture_projection(ctx, gesture, gi),
    }
}

/// Decodes a Win32 `HGESTUREINFO` handle (`DecodeGesture` in `win32touch.c`).
///
/// Closes the handle via `host.close_gesture_info_handle` if and only if the
/// gesture was handled, matching upstream behavior.
pub fn decode_gesture(
    ctx: &mut impl VlcGestureObject,
    host: &mut impl Win32GestureHost,
    gesture: Option<&mut Win32GestureSys>,
    h_gesture_info: usize,
) -> bool {
    let Some(gesture) = gesture else {
        return false;
    };

    match host.get_gesture_info(h_gesture_info) {
        Ok(gi) => {
            if decode_gesture_info(ctx, gesture, &gi) {
                host.close_gesture_info_handle(h_gesture_info);
                true
            } else {
                false
            }
        }
        Err(dw_err) => {
            if dw_err > 0 {
                ctx.msg_err("Could not retrieve a valid GESTUREINFO structure");
            }
            false
        }
    }
}

/// Initializes Win32 touch gesture recognition (`InitGestures` in `win32touch.c`).
pub fn init_gestures(
    host: &mut impl Win32GestureHost,
    hwnd: usize,
    is_projected: bool,
) -> Option<Win32GestureSys> {
    let config = build_gesture_config(is_projected);
    if host.set_gesture_config(hwnd, &[config]).is_err() {
        return None;
    }
    Some(Win32GestureSys::new(is_projected))
}

/// Releases gesture recognition state (`CloseGestures` in `win32touch.c`).
pub fn close_gestures(gesture: Option<Win32GestureSys>) {
    drop(gesture);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gesture_info(id: u32, flags: u32, x: i16, y: i16, args: u64) -> GestureInfo {
        GestureInfo {
            dw_id: id,
            dw_flags: flags,
            pts_location: GesturePoints::new(x, y),
            ull_arguments: args,
            ..GestureInfo::default()
        }
    }

    #[test]
    fn init_gestures_builds_expected_configs_and_handles_failure() {
        let mut host = MemoryGestureHost::new();

        let std_sys = init_gestures(&mut host, 0x1001, false).expect("action init succeeds");
        assert_eq!(std_sys.decode_mode, GestureDecodeMode::Action);
        assert_eq!(std_sys.i_type, 0);
        assert_eq!(std_sys.i_beginx, -1);
        assert_eq!(std_sys.i_beginy, -1);
        assert_eq!(std_sys.i_lasty, -1);
        assert!(!std_sys.b_2fingers);
        assert_eq!(std_sys.i_action, GestureAction::Undefined);

        let proj_sys = init_gestures(&mut host, 0x1002, true).expect("projection init succeeds");
        assert_eq!(proj_sys.decode_mode, GestureDecodeMode::Projection);

        assert_eq!(host.configured.len(), 2);
        assert_eq!(
            host.configured[0].1[0],
            GestureConfig {
                dw_id: GID_PAN,
                dw_want: GC_PAN
                    | GC_PAN_WITH_SINGLE_FINGER_HORIZONTALLY
                    | GC_PAN_WITH_SINGLE_FINGER_VERTICALLY,
                dw_block: GC_PAN_WITH_INERTIA,
            }
        );
        assert_eq!(
            host.configured[1].1[0],
            GestureConfig {
                dw_id: GID_PAN,
                dw_want: GC_PAN,
                dw_block: GC_PAN_WITH_INERTIA,
            }
        );

        host.fail_set_config = true;
        assert!(init_gestures(&mut host, 0x1003, false).is_none());
    }

    #[test]
    fn action_mode_pan_jump_volume_two_finger_tap_and_zoom() {
        let mut ctx = VlcGestureContext::new();
        let mut sys = Win32GestureSys::new(false);

        // Two-finger horizontal swipe left -> medium backward jump on GID_END.
        assert!(!decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_BEGIN, 0, 200, 100, 0)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, GF_BEGIN, 200, 100, 1)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 120, 110, 1)));
        assert_eq!(sys.i_action, GestureAction::Jump);
        assert!(!decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_END, 0, 120, 110, 0)));
        assert_eq!(ctx.emitted_actions, vec![VlcActionId::JumpBackwardMedium]);
        assert_eq!(sys.i_type, u32::MAX);
        assert_eq!(sys.i_action, GestureAction::Undefined);

        // Single-finger vertical pan -> volume up and down.
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_BEGIN, 0, 300, 400, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, GF_BEGIN, 300, 400, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 300, 340, 0));
        assert_eq!(sys.i_action, GestureAction::Volume);
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 300, 290, 0)); // offset = 110 -> VolUp
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 300, 410, 0)); // offset = -120 -> VolDown
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_END, 0, 300, 410, 0));

        // Two-finger tap -> PlayPause.
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_TWOFINGERTAP, 0, 0, 0, 0)));

        // Zoom in -> ToggleFullscreen; Zoom out -> LeaveFullscreen; unknown flag -> error log.
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, GF_BEGIN, 0, 0, 100)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, GF_END, 0, 0, 150)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, GF_BEGIN, 0, 0, 100)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, GF_END, 0, 0, 80)));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, 0x20, 0, 0, 90)));

        assert_eq!(
            ctx.emitted_actions,
            vec![
                VlcActionId::JumpBackwardMedium,
                VlcActionId::VolUp,
                VlcActionId::VolDown,
                VlcActionId::PlayPause,
                VlcActionId::ToggleFullscreen,
                VlcActionId::LeaveFullscreen,
            ]
        );
        assert_eq!(ctx.errors, vec!["Unmanaged dwFlag: 20"]);
    }

    #[test]
    fn projection_mode_requires_two_fingers_for_pan_and_tracks_fov_zoom() {
        let mut ctx = VlcGestureContext::new();
        let mut sys = Win32GestureSys::new(true);

        // Single-finger pan in projection mode stays Undefined and emits nothing.
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_BEGIN, 0, 100, 100, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, GF_BEGIN, 100, 100, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 200, 100, 0));
        assert_eq!(sys.i_action, GestureAction::Undefined);
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_END, 0, 200, 100, 0));
        assert!(ctx.emitted_actions.is_empty());

        // Two-finger swipe right in projection mode emits JumpForwardShort.
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_BEGIN, 0, 100, 100, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, GF_BEGIN, 100, 100, 2));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 180, 105, 2));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_END, 0, 180, 105, 0));

        // Zoom hysteresis in projection mode: within 1% -> no event; >1% -> FOV in; <1% -> FOV out.
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, GF_BEGIN, 0, 0, 1000));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, 0, 0, 0, 1005));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, 0, 0, 0, 1020));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_ZOOM, 0, 0, 0, 990));

        assert_eq!(
            ctx.emitted_actions,
            vec![
                VlcActionId::JumpForwardShort,
                VlcActionId::ViewpointFovIn,
                VlcActionId::ViewpointFovOut,
            ]
        );
    }

    #[test]
    fn decode_gesture_closes_handle_only_when_handled_and_logs_get_error() {
        let mut ctx = VlcGestureContext::new();
        let mut host = MemoryGestureHost::new();
        let mut sys = Win32GestureSys::new(false);

        assert!(!decode_gesture(&mut ctx, &mut host, None, 1));

        host.insert_gesture(10, gesture_info(GID_BEGIN, 0, 50, 50, 0));
        host.insert_gesture(11, gesture_info(GID_TWOFINGERTAP, 0, 50, 50, 0));

        assert!(!decode_gesture(&mut ctx, &mut host, Some(&mut sys), 10));
        assert!(!host.closed_handles.contains(&10));

        assert!(decode_gesture(&mut ctx, &mut host, Some(&mut sys), 11));
        assert!(host.closed_handles.contains(&11));
        assert_eq!(ctx.emitted_actions, vec![VlcActionId::PlayPause]);

        host.get_info_error = Some(87);
        assert!(!decode_gesture(&mut ctx, &mut host, Some(&mut sys), 99));
        assert_eq!(
            ctx.errors,
            vec!["Could not retrieve a valid GESTUREINFO structure"]
        );
    }

    #[test]
    fn wm_vscroll_and_brightness_pan_branch_behave_safely() {
        let mut ctx = VlcGestureContext::new();
        let mut sys = Win32GestureSys::new(false);

        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(WM_VSCROLL, 0, 0, 0, 0)));

        // Two-finger vertical drag classifies as Brightness without emitting actions.
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_BEGIN, 0, 100, 100, 0));
        decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, GF_BEGIN, 100, 100, 1));
        assert!(decode_gesture_info(&mut ctx, &mut sys, &gesture_info(GID_PAN, 0, 100, 180, 1)));
        assert_eq!(sys.i_action, GestureAction::Brightness);
        assert!(ctx.emitted_actions.is_empty());

        close_gestures(Some(sys));
    }
}
