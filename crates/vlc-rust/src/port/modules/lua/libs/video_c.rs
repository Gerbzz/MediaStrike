//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/video.c`
//! (`vlc.video` — Generic Lua video output control interface).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/lua/libs/video.c`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan tod org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Name of the boolean vout object variable controlled by `vlclua_fullscreen`.
pub const VLC_VIDEO_FULLSCREEN_VAR: &str = "fullscreen";

/// Abstraction over a VLC video output thread (`vout_thread_t *` / `vlc_object_t *`)
/// exposing the boolean variable operations used by `vlclua_fullscreen`.
pub trait VlcVoutObject {
    /// Reads a boolean variable on the vout object (`var_GetBool`).
    fn var_get_bool(&self, name: &str) -> VlcResult<bool>;

    /// Writes a boolean variable on the vout object (`var_SetBool`).
    fn var_set_bool(&mut self, name: &str, value: bool) -> VlcResult<()>;

    /// Toggles a boolean variable on the vout object (`var_ToggleBool`) and returns
    /// the new value.
    fn var_toggle_bool(&mut self, name: &str) -> VlcResult<bool> {
        let next = !self.var_get_bool(name)?;
        self.var_set_bool(name, next)?;
        Ok(next)
    }
}

/// Host context mirroring the `lua_State *` vout acquisition and release hooks
/// (`vlclua_get_vout_internal` / `vout_Release`).
pub trait VlcVideoHost {
    type Vout: VlcVoutObject;

    /// Equivalent to `vlclua_get_vout_internal(L)`: borrows the active video output
    /// if one is currently held by the player, or returns `None`.
    fn get_vout_internal(&mut self) -> Option<&mut Self::Vout>;

    /// Equivalent to `vout_Release(p_vout)`: releases the hold acquired by
    /// [`Self::get_vout_internal`].
    fn release_vout(&mut self);
}

/// Pure-Rust in-memory video output object implementing [`VlcVoutObject`].
#[derive(Debug, Clone, Default)]
pub struct MemoryVout {
    bool_vars: BTreeMap<String, bool>,
    set_calls: usize,
}

impl MemoryVout {
    /// Creates a [`MemoryVout`] with `"fullscreen"` initialized to `false`.
    pub fn new() -> Self {
        let mut bool_vars = BTreeMap::new();
        bool_vars.insert(VLC_VIDEO_FULLSCREEN_VAR.to_owned(), false);
        Self {
            bool_vars,
            set_calls: 0,
        }
    }

    /// Creates a [`MemoryVout`] with the given initial `"fullscreen"` state.
    pub fn with_fullscreen(fullscreen: bool) -> Self {
        let mut vout = Self::new();
        vout.bool_vars
            .insert(VLC_VIDEO_FULLSCREEN_VAR.to_owned(), fullscreen);
        vout
    }

    /// Inserts or updates a boolean variable directly without incrementing `set_calls`.
    pub fn insert_bool_var(&mut self, name: impl Into<String>, value: bool) {
        self.bool_vars.insert(name.into(), value);
    }

    /// Returns the number of `var_set_bool` writes performed on this vout.
    pub const fn set_calls(&self) -> usize {
        self.set_calls
    }
}

impl VlcVoutObject for MemoryVout {
    fn var_get_bool(&self, name: &str) -> VlcResult<bool> {
        self.bool_vars.get(name).copied().ok_or(VlcError::NoVar)
    }

    fn var_set_bool(&mut self, name: &str, value: bool) -> VlcResult<()> {
        match self.bool_vars.get_mut(name) {
            Some(slot) => {
                *slot = value;
                self.set_calls += 1;
                Ok(())
            }
            None => Err(VlcError::NoVar),
        }
    }
}

/// Pure-Rust in-memory host implementing [`VlcVideoHost`] and tracking vout hold/release symmetry.
#[derive(Debug, Clone, Default)]
pub struct MemoryVideoHost {
    vout: Option<MemoryVout>,
    hold_count: usize,
    release_count: usize,
}

impl MemoryVideoHost {
    /// Creates a [`MemoryVideoHost`] with no active video output (`vlclua_get_vout_internal` returns `None`).
    pub const fn without_vout() -> Self {
        Self {
            vout: None,
            hold_count: 0,
            release_count: 0,
        }
    }

    /// Creates a [`MemoryVideoHost`] wrapping an active [`MemoryVout`].
    pub const fn with_vout(vout: MemoryVout) -> Self {
        Self {
            vout: Some(vout),
            hold_count: 0,
            release_count: 0,
        }
    }

    /// Inspects the underlying vout if present.
    pub fn vout(&self) -> Option<&MemoryVout> {
        self.vout.as_ref()
    }

    /// Returns the number of `get_vout_internal` acquisitions that yielded a vout.
    pub const fn hold_count(&self) -> usize {
        self.hold_count
    }

    /// Returns the number of `release_vout` calls executed.
    pub const fn release_count(&self) -> usize {
        self.release_count
    }
}

impl VlcVideoHost for MemoryVideoHost {
    type Vout = MemoryVout;

    fn get_vout_internal(&mut self) -> Option<&mut Self::Vout> {
        let vout = self.vout.as_mut()?;
        self.hold_count += 1;
        Some(vout)
    }

    fn release_vout(&mut self) {
        self.release_count += 1;
    }
}

/// Extracts a Lua string argument following `luaL_checkstring` semantics (strings and numbers).
fn check_lua_string(val: &VlcValue) -> VlcResult<String> {
    match val {
        VlcValue::String(s) => Ok(s.clone()),
        VlcValue::Int(i) => Ok(i.to_string()),
        VlcValue::Float(f) => Ok(f.to_string()),
        _ => Err(VlcError::InvalidArg(
            "expected string argument for toggle_or_set".to_owned(),
        )),
    }
}

/// Implements `vlclua_var_toggle_or_set(L, p_obj, psz_name)` from `modules/lua/libs/variables.c`
/// as invoked by `vlclua_fullscreen`:
/// - `> 1` argument: returns `Err(VlcError::InvalidArg(...))` (`vlclua_error(L)`).
/// - `0` arguments: toggles `name` via `var_ToggleBool` and returns the resulting boolean.
/// - `1` argument:
///   - `"on"` -> sets `true` only if currently `false`, returns `true`.
///   - `"off"` -> sets `false` only if currently `true`, returns `false`.
///   - any other string -> queries current value via `var_GetBool` without modifying it.
pub fn vlclua_var_toggle_or_set<V: VlcVoutObject + ?Sized>(
    vout: &mut V,
    name: &str,
    args: &[VlcValue],
) -> VlcResult<bool> {
    if args.len() > 1 {
        return Err(VlcError::InvalidArg(format!(
            "expected at most 1 argument, got {}",
            args.len()
        )));
    }

    if args.is_empty() {
        return vout.var_toggle_bool(name);
    }

    let arg = check_lua_string(&args[0])?;
    let desired = match arg.as_str() {
        "on" => true,
        "off" => false,
        _ => return vout.var_get_bool(name),
    };

    if desired != vout.var_get_bool(name)? {
        vout.var_set_bool(name, desired)?;
    }
    Ok(desired)
}

/// Controls or queries fullscreen state on the active vout (`vlclua_fullscreen` in `video.c`).
///
/// Acquires the vout via [`VlcVideoHost::get_vout_internal`], delegates to
/// [`vlclua_var_toggle_or_set`] for `"fullscreen"`, and always releases the vout via
/// [`VlcVideoHost::release_vout`] once acquired. Returns `Err(VlcError::NoObj)` when no vout
/// is available.
pub fn vlclua_fullscreen<H: VlcVideoHost>(host: &mut H, args: &[VlcValue]) -> VlcResult<bool> {
    let result = {
        let vout = host.get_vout_internal().ok_or(VlcError::NoObj)?;
        vlclua_var_toggle_or_set(vout, VLC_VIDEO_FULLSCREEN_VAR, args)
    };
    host.release_vout();
    result
}

/// Identifiers for every function exported in `vlclua_video_reg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LuaVideoFn {
    /// `vlc.video.fullscreen([status])`
    Fullscreen,
}

/// Entry in the `vlclua_video_reg` Lua registration table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaVideoRegEntry {
    pub name: &'static str,
    pub func: LuaVideoFn,
}

/// Static function table matching `vlclua_video_reg` in `modules/lua/libs/video.c`.
pub const VLCLUA_VIDEO_REG: &[LuaVideoRegEntry] = &[LuaVideoRegEntry {
    name: "fullscreen",
    func: LuaVideoFn::Fullscreen,
}];

/// Descriptor for the `vlc.video` Lua submodule created by [`luaopen_video`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LuaVideoModule {
    pub namespace: &'static str,
    pub entries: &'static [LuaVideoRegEntry],
}

impl LuaVideoModule {
    /// Looks up a registered `vlc.video` function by Lua name.
    pub fn lookup(&self, name: &str) -> Option<LuaVideoFn> {
        self.entries.iter().find(|e| e.name == name).map(|e| e.func)
    }
}

/// Registers the `video` submodule (`luaopen_video` in `modules/lua/libs/video.c`).
pub const fn luaopen_video() -> LuaVideoModule {
    LuaVideoModule {
        namespace: "video",
        entries: VLCLUA_VIDEO_REG,
    }
}

/// Dispatches a `vlc.video.<func_name>(args...)` invocation against `host`.
pub fn vlclua_video_dispatch<H: VlcVideoHost>(
    host: &mut H,
    func_name: &str,
    args: &[VlcValue],
) -> VlcResult<VlcValue> {
    let func = luaopen_video()
        .lookup(func_name)
        .ok_or_else(|| VlcError::NotFound(format!("vlc.video.{func_name}")))?;

    match func {
        LuaVideoFn::Fullscreen => vlclua_fullscreen(host, args).map(VlcValue::Bool),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luaopen_video_registers_fullscreen_and_namespace() {
        let module = luaopen_video();
        assert_eq!(module.namespace, "video");
        assert_eq!(module.entries.len(), 1);
        assert_eq!(module.lookup("fullscreen"), Some(LuaVideoFn::Fullscreen));
        assert_eq!(module.lookup("missing"), None);
    }

    #[test]
    fn fullscreen_toggle_on_off_and_query_behavior() {
        let mut host = MemoryVideoHost::with_vout(MemoryVout::with_fullscreen(false));

        // 0 args -> toggle false -> true
        assert!(vlclua_fullscreen(&mut host, &[]).unwrap());
        assert_eq!(host.vout().unwrap().set_calls(), 1);

        // "on" when already true -> returns true without redundant var_SetBool
        assert!(vlclua_fullscreen(&mut host, &[VlcValue::String("on".to_owned())]).unwrap());
        assert_eq!(host.vout().unwrap().set_calls(), 1);

        // Arbitrary string -> queries current state without modifying it
        assert!(vlclua_fullscreen(&mut host, &[VlcValue::String("status".to_owned())]).unwrap());
        assert_eq!(host.vout().unwrap().set_calls(), 1);

        // "off" -> transitions true -> false
        assert!(!vlclua_fullscreen(&mut host, &[VlcValue::String("off".to_owned())]).unwrap());
        assert_eq!(host.vout().unwrap().set_calls(), 2);

        assert_eq!(host.hold_count(), 4);
        assert_eq!(host.release_count(), 4);
    }

    #[test]
    fn fullscreen_missing_vout_returns_no_obj_without_release() {
        let mut host = MemoryVideoHost::without_vout();
        assert_eq!(vlclua_fullscreen(&mut host, &[]), Err(VlcError::NoObj));
        assert_eq!(host.hold_count(), 0);
        assert_eq!(host.release_count(), 0);
    }

    #[test]
    fn fullscreen_invalid_args_still_release_held_vout() {
        let mut host = MemoryVideoHost::with_vout(MemoryVout::with_fullscreen(true));

        let too_many = vlclua_fullscreen(
            &mut host,
            &[
                VlcValue::String("on".to_owned()),
                VlcValue::String("off".to_owned()),
            ],
        );
        assert!(matches!(too_many, Err(VlcError::InvalidArg(_))));

        let bad_type = vlclua_fullscreen(&mut host, &[VlcValue::Bool(true)]);
        assert!(matches!(bad_type, Err(VlcError::InvalidArg(_))));

        // Unchanged value and balanced hold/release
        assert_eq!(
            vlclua_video_dispatch(
                &mut host,
                "fullscreen",
                &[VlcValue::String("query".to_owned())],
            )
            .unwrap(),
            VlcValue::Bool(true)
        );
        assert_eq!(host.hold_count(), 3);
        assert_eq!(host.release_count(), 3);
    }
}
