//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/volume.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/volume.c` (`Volume related` Lua bindings)
//! - Upstream copyright: Copyright (C) 2007-2008 the VideoLAN team
//!   (Authors: Antoine Cellerier, Pierre d'Herbemont)
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with VLC core `include/vlc_aout.h` and `include/vlc_player.h`
//!   (LGPL-2.1-or-later).
//!
//! Exposes VLC audio output volume controls to Lua scripts (`vlc.volume.*`):
//! `get`, `set`, `up`, and `down`, plus `luaopen_volume` registration and
//! integer-to-float volume scaling around `AOUT_VOLUME_DEFAULT` (`256`).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Nominal audio output volume in VLC integer units (`AOUT_VOLUME_DEFAULT` in `include/vlc_aout.h`).
///
/// Corresponds to a normalized float gain of `1.0` (`100%`).
pub const AOUT_VOLUME_DEFAULT: i32 = 256;

/// Maximum audio output volume in VLC integer units (`AOUT_VOLUME_MAX` in `include/vlc_aout.h`).
///
/// Corresponds to a normalized float gain of `2.0` (`200%`).
pub const AOUT_VOLUME_MAX: i32 = 512;

/// Maximum normalized float volume corresponding to `AOUT_VOLUME_MAX` (`2.0`).
pub const AOUT_VOLUME_MAX_FLOAT: f32 = AOUT_VOLUME_MAX as f32 / AOUT_VOLUME_DEFAULT as f32;

/// Default step size in VLC integer units (`volume-step`, 5% of `AOUT_VOLUME_DEFAULT`).
pub const DEFAULT_VOLUME_STEP_INT: f32 = 12.8;

/// Default normalized step size (`12.8 / 256.0 = 0.05`).
pub const DEFAULT_VOLUME_STEP: f32 = DEFAULT_VOLUME_STEP_INT / AOUT_VOLUME_DEFAULT as f32;

/// VLC C return code for success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// VLC C return code for generic failure (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Lua table field name registered by `luaopen_volume`.
pub const VOLUME_LUA_TABLE_NAME: &str = "volume";

/// Ordered function names exported in `vlclua_volume_reg` (`modules/lua/libs/volume.c`).
pub const VLCLUA_VOLUME_REG: &[&str] = &["get", "set", "up", "down"];

/// Rounds a `f32` to the nearest `i64` matching C `lroundf` (halfway away from zero).
///
/// Non-finite values clamp to `0` to avoid undefined float-to-int conversions.
pub fn lround_f32(value: f32) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let rounded = value.round();
    if rounded >= i64::MAX as f32 {
        i64::MAX
    } else if rounded <= i64::MIN as f32 {
        i64::MIN
    } else {
        rounded as i64
    }
}

/// Converts a Lua integer volume (`i_volume`) to VLC's normalized float gain.
///
/// Negative inputs are clamped to `0` before dividing by `AOUT_VOLUME_DEFAULT`,
/// matching `vlclua_volume_set`.
pub fn volume_int_to_float(i_volume: i64) -> f32 {
    let clamped = if i_volume < 0 { 0 } else { i_volume };
    clamped as f32 / AOUT_VOLUME_DEFAULT as f32
}

/// Converts a normalized float gain to Lua integer volume using `lroundf(volume * AOUT_VOLUME_DEFAULT)`.
pub fn volume_float_to_int(volume: f32) -> i64 {
    lround_f32(volume * AOUT_VOLUME_DEFAULT as f32)
}

/// Result pair pushed by `vlclua_push_ret(L, ret)` (`modules/lua/libs/misc.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuaRetStatus {
    /// Numeric VLC status code (`0` for `VLC_SUCCESS`, negative on error).
    pub code: i32,
    /// Human-readable status string (`"Success"` or `"Generic error"` / error message).
    pub message: String,
}

impl LuaRetStatus {
    /// Builds a `LuaRetStatus` from a `VlcResult<()>`.
    pub fn from_vlc_result(res: &VlcResult<()>) -> Self {
        match res {
            Ok(()) => Self {
                code: VLC_SUCCESS,
                message: "Success".to_string(),
            },
            Err(VlcError::Generic(msg)) => Self {
                code: VLC_EGENERIC,
                message: if msg.is_empty() {
                    "Generic error".to_string()
                } else {
                    msg.clone()
                },
            },
            Err(err) => Self {
                code: VLC_EGENERIC,
                message: err.to_string(),
            },
        }
    }
}

/// Player audio-output volume interface corresponding to `vlc_player_aout_*Volume`
/// (`include/vlc_player.h`).
pub trait PlayerAoutVolumeTarget {
    /// Corresponds to `vlc_player_aout_GetVolume(player)`.
    ///
    /// Returns volume in `[0.0, 2.0]` or `-1.0` if no audio output is available.
    fn aout_get_volume(&self) -> f32;

    /// Corresponds to `vlc_player_aout_SetVolume(player, volume)`.
    fn aout_set_volume(&mut self, volume: f32) -> VlcResult<()>;

    /// Corresponds to `vlc_player_aout_IncrementVolume(player, steps, &volume)`.
    fn aout_increment_volume(&mut self, steps: i32) -> VlcResult<f32>;

    /// Corresponds to `vlc_player_aout_DecrementVolume(player, steps, &volume)`.
    fn aout_decrement_volume(&mut self, steps: i32) -> VlcResult<f32> {
        let neg_steps = steps.saturating_neg();
        self.aout_increment_volume(neg_steps)
    }
}

/// Pure-Rust audio output volume state modeling `vlc_player_aout_*` and `aout_Volume*`
/// (`src/player/aout.c` and `src/audio_output/output.c`).
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeController {
    volume: f32,
    step_size: f32,
    has_aout: bool,
}

impl Default for VolumeController {
    fn default() -> Self {
        Self::new()
    }
}

impl VolumeController {
    /// Creates a controller with an active audio output at nominal volume (`1.0` == `256`).
    pub fn new() -> Self {
        Self {
            volume: 1.0,
            step_size: DEFAULT_VOLUME_STEP,
            has_aout: true,
        }
    }

    /// Creates a controller with no active audio output (`has_aout = false`).
    pub fn without_aout() -> Self {
        Self {
            volume: 1.0,
            step_size: DEFAULT_VOLUME_STEP,
            has_aout: false,
        }
    }

    /// Attaches or detaches the simulated audio output.
    pub fn set_has_aout(&mut self, has_aout: bool) {
        self.has_aout = has_aout;
    }

    /// Returns whether an audio output is currently attached.
    pub fn has_aout(&self) -> bool {
        self.has_aout
    }

    /// Overrides the normalized step size (must be finite and strictly positive).
    pub fn set_step_size(&mut self, step_size: f32) -> VlcResult<()> {
        if !step_size.is_finite() || step_size <= 0.0 {
            return Err(VlcError::InvalidArg(
                "volume step size must be finite and > 0".to_string(),
            ));
        }
        self.step_size = step_size;
        Ok(())
    }

    /// Returns the configured normalized step size.
    pub fn step_size(&self) -> f32 {
        self.step_size
    }
}

impl PlayerAoutVolumeTarget for VolumeController {
    fn aout_get_volume(&self) -> f32 {
        if self.has_aout {
            self.volume
        } else {
            -1.0
        }
    }

    fn aout_set_volume(&mut self, volume: f32) -> VlcResult<()> {
        if !self.has_aout {
            return Err(VlcError::NoObj);
        }
        if !volume.is_finite() || volume < 0.0 {
            return Err(VlcError::InvalidArg(
                "volume must be finite and non-negative".to_string(),
            ));
        }
        self.volume = volume.clamp(0.0, AOUT_VOLUME_MAX_FLOAT);
        Ok(())
    }

    fn aout_increment_volume(&mut self, steps: i32) -> VlcResult<f32> {
        if !self.has_aout {
            return Err(VlcError::NoObj);
        }
        let current = self.aout_get_volume();
        if current < 0.0 {
            return Err(VlcError::Generic("no active volume".to_string()));
        }

        // Mirrors `aout_VolumeUpdate` in `src/audio_output/output.c`.
        let step = self.step_size;
        let mut next = current + (steps as f32 * step);
        next = (next / step).round() * step;
        next = next.clamp(0.0, AOUT_VOLUME_MAX_FLOAT);
        self.aout_set_volume(next)?;
        Ok(self.volume)
    }
}

/// Port of `vlclua_volume_set(lua_State *L)`.
///
/// Clamps negative integer volumes to `0`, converts to `volume / AOUT_VOLUME_DEFAULT`,
/// calls `vlc_player_aout_SetVolume`, and returns the `vlclua_push_ret` status pair.
pub fn vlclua_volume_set<P: PlayerAoutVolumeTarget>(
    player: &mut P,
    i_volume: i64,
) -> LuaRetStatus {
    let volume = volume_int_to_float(i_volume);
    let res = player.aout_set_volume(volume);
    LuaRetStatus::from_vlc_result(&res)
}

/// Port of `vlclua_volume_get(lua_State *L)`.
///
/// Returns `lroundf(vlc_player_aout_GetVolume(player) * AOUT_VOLUME_DEFAULT)`.
pub fn vlclua_volume_get<P: PlayerAoutVolumeTarget>(player: &P) -> i64 {
    let volume = player.aout_get_volume();
    volume_float_to_int(volume)
}

/// Port of `vlclua_volume_up(lua_State *L)`.
///
/// Defaults `steps` to `1` when `None` (matching `luaL_optinteger(L, 1, 1)`).
/// Returns `lroundf(volume * AOUT_VOLUME_DEFAULT)` on `VLC_SUCCESS`, or `0` on failure.
pub fn vlclua_volume_up<P: PlayerAoutVolumeTarget>(player: &mut P, steps: Option<i32>) -> i64 {
    let steps = steps.unwrap_or(1);
    match player.aout_increment_volume(steps) {
        Ok(volume) => volume_float_to_int(volume),
        Err(_) => 0,
    }
}

/// Port of `vlclua_volume_down(lua_State *L)`.
///
/// Defaults `steps` to `1` when `None` (matching `luaL_optinteger(L, 1, 1)`).
/// Returns `lroundf(volume * AOUT_VOLUME_DEFAULT)` on `VLC_SUCCESS`, or `0` on failure.
pub fn vlclua_volume_down<P: PlayerAoutVolumeTarget>(player: &mut P, steps: Option<i32>) -> i64 {
    let steps = steps.unwrap_or(1);
    match player.aout_decrement_volume(steps) {
        Ok(volume) => volume_float_to_int(volume),
        Err(_) => 0,
    }
}

/// Self-contained Lua value representation for stack-based `luaopen_volume` dispatch.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaVolumeValue {
    Nil,
    Integer(i64),
    Number(f64),
    String(String),
    Function(&'static str),
    Table(BTreeMap<String, LuaVolumeValue>),
}

/// Self-contained Lua state slice supporting `luaopen_volume` and `vlc.volume.*` stack calls.
#[derive(Debug, Clone, Default)]
pub struct LuaVolumeState {
    /// Registered `vlc` root table (or global tables).
    pub globals: BTreeMap<String, LuaVolumeValue>,
    /// Evaluation stack (top of stack is the last element).
    pub stack: Vec<LuaVolumeValue>,
}

impl LuaVolumeState {
    /// Creates an empty `LuaVolumeState`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a value onto the Lua stack.
    pub fn push(&mut self, value: LuaVolumeValue) {
        self.stack.push(value);
    }

    /// Pops the top value from the Lua stack.
    pub fn pop(&mut self) -> Option<LuaVolumeValue> {
        self.stack.pop()
    }

    /// Pops an integer argument (`luaL_checkinteger`) from the stack.
    pub fn check_integer(&mut self) -> VlcResult<i64> {
        match self.stack.pop() {
            Some(LuaVolumeValue::Integer(v)) => Ok(v),
            Some(LuaVolumeValue::Number(v)) if v.is_finite() => Ok(v.trunc() as i64),
            Some(_) => Err(VlcError::InvalidArg(
                "expected integer argument on Lua stack".to_string(),
            )),
            None => Err(VlcError::InvalidArg(
                "missing integer argument on Lua stack".to_string(),
            )),
        }
    }

    /// Pops an optional integer argument (`luaL_optinteger`) from the stack, returning `default` on `Nil` or empty stack.
    pub fn opt_integer(&mut self, default: i32) -> VlcResult<i32> {
        match self.stack.pop() {
            None | Some(LuaVolumeValue::Nil) => Ok(default),
            Some(LuaVolumeValue::Integer(v)) => i32::try_from(v)
                .map_err(|_| VlcError::InvalidArg("integer step out of i32 range".to_string())),
            Some(LuaVolumeValue::Number(v)) if v.is_finite() => {
                let t = v.trunc() as i64;
                i32::try_from(t)
                    .map_err(|_| VlcError::InvalidArg("number step out of i32 range".to_string()))
            }
            Some(_) => Err(VlcError::InvalidArg(
                "expected optional integer argument on Lua stack".to_string(),
            )),
        }
    }

    /// Pushes a `LuaRetStatus` matching `vlclua_push_ret(L, ret)` (pushes 2 values: code + message).
    pub fn push_ret(&mut self, status: LuaRetStatus) -> usize {
        self.stack
            .push(LuaVolumeValue::Number(f64::from(status.code)));
        self.stack.push(LuaVolumeValue::String(status.message));
        2
    }

    /// Dispatches a `vlc.volume.<method>` call using the Lua stack.
    ///
    /// Returns the number of values pushed onto the stack (`2` for `set`, `1` for `get`/`up`/`down`).
    pub fn call<P: PlayerAoutVolumeTarget>(
        &mut self,
        player: &mut P,
        method: &str,
    ) -> VlcResult<usize> {
        match method {
            "set" => {
                let i_volume = self.check_integer()?;
                let status = vlclua_volume_set(player, i_volume);
                Ok(self.push_ret(status))
            }
            "get" => {
                let vol = vlclua_volume_get(player);
                self.stack.push(LuaVolumeValue::Number(vol as f64));
                Ok(1)
            }
            "up" => {
                let steps = self.opt_integer(1)?;
                let vol = vlclua_volume_up(player, Some(steps));
                self.stack.push(LuaVolumeValue::Number(vol as f64));
                Ok(1)
            }
            "down" => {
                let steps = self.opt_integer(1)?;
                let vol = vlclua_volume_down(player, Some(steps));
                self.stack.push(LuaVolumeValue::Number(vol as f64));
                Ok(1)
            }
            _ => Err(VlcError::NotFound(format!(
                "unknown vlc.volume function: {method}"
            ))),
        }
    }
}

/// Port of `void luaopen_volume(lua_State *L)` (`modules/lua/libs/volume.c`).
///
/// Registers the `"volume"` sub-table containing `get`, `set`, `up`, and `down`.
pub fn luaopen_volume(state: &mut LuaVolumeState) {
    let mut table = BTreeMap::new();
    for &name in VLCLUA_VOLUME_REG {
        table.insert(
            name.to_string(),
            LuaVolumeValue::Function(match name {
                "get" => "vlclua_volume_get",
                "set" => "vlclua_volume_set",
                "up" => "vlclua_volume_up",
                "down" => "vlclua_volume_down",
                _ => "vlclua_volume_unknown",
            }),
        );
    }
    state.globals.insert(
        VOLUME_LUA_TABLE_NAME.to_string(),
        LuaVolumeValue::Table(table),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_luaopen_volume_registers_all_functions() {
        let mut state = LuaVolumeState::new();
        luaopen_volume(&mut state);

        let Some(LuaVolumeValue::Table(tbl)) = state.globals.get(VOLUME_LUA_TABLE_NAME) else {
            panic!("expected volume table registered in globals");
        };

        assert_eq!(tbl.len(), 4);
        assert_eq!(
            tbl.get("get"),
            Some(&LuaVolumeValue::Function("vlclua_volume_get"))
        );
        assert_eq!(
            tbl.get("set"),
            Some(&LuaVolumeValue::Function("vlclua_volume_set"))
        );
        assert_eq!(
            tbl.get("up"),
            Some(&LuaVolumeValue::Function("vlclua_volume_up"))
        );
        assert_eq!(
            tbl.get("down"),
            Some(&LuaVolumeValue::Function("vlclua_volume_down"))
        );
    }

    #[test]
    fn test_volume_set_clamps_negative_and_scales_around_default() {
        let mut player = VolumeController::new();
        assert_eq!(vlclua_volume_get(&player), i64::from(AOUT_VOLUME_DEFAULT));

        // Negative integer volume clamps to 0 in `vlclua_volume_set`.
        let status = vlclua_volume_set(&mut player, -42);
        assert_eq!(status.code, VLC_SUCCESS);
        assert_eq!(vlclua_volume_get(&player), 0);

        // 128 corresponds to 0.5x nominal gain; 512 corresponds to 2.0x max gain.
        assert_eq!(vlclua_volume_set(&mut player, 128).code, VLC_SUCCESS);
        assert_eq!(vlclua_volume_get(&player), 128);
        assert!((player.aout_get_volume() - 0.5).abs() < 1e-6);

        assert_eq!(vlclua_volume_set(&mut player, 512).code, VLC_SUCCESS);
        assert_eq!(vlclua_volume_get(&player), 512);
    }

    #[test]
    fn test_volume_up_and_down_step_math_and_clamping() {
        let mut player = VolumeController::new();

        // Default step is 5% (12.8 / 256); 256 + 12.8 = 268.8 -> lroundf = 269.
        let up1 = vlclua_volume_up(&mut player, None);
        assert_eq!(up1, 269);

        // Stepping back down 1 step returns to nominal 256.
        let down1 = vlclua_volume_down(&mut player, None);
        assert_eq!(down1, 256);

        // Large step up clamps to AOUT_VOLUME_MAX (512); large step down clamps to 0.
        assert_eq!(vlclua_volume_up(&mut player, Some(100)), 512);
        assert_eq!(vlclua_volume_down(&mut player, Some(200)), 0);
    }

    #[test]
    fn test_missing_aout_behavior_and_stack_dispatch() {
        let mut player = VolumeController::without_aout();
        // When no aout is present, GetVolume returns -1.0 -> lroundf(-256.0) == -256.
        assert_eq!(vlclua_volume_get(&player), -256);
        // Up/down return 0 on error (`res == VLC_SUCCESS ? ... : 0`).
        assert_eq!(vlclua_volume_up(&mut player, Some(1)), 0);
        assert_eq!(vlclua_volume_down(&mut player, Some(1)), 0);

        let mut state = LuaVolumeState::new();
        luaopen_volume(&mut state);
        state.push(LuaVolumeValue::Integer(256));
        let pushed = state
            .call(&mut player, "set")
            .expect("set call should push error tuple");
        assert_eq!(pushed, 2);
        let msg = state.pop();
        let code = state.pop();
        assert_eq!(code, Some(LuaVolumeValue::Number(f64::from(VLC_EGENERIC))));
        assert!(matches!(msg, Some(LuaVolumeValue::String(_))));
    }
}
