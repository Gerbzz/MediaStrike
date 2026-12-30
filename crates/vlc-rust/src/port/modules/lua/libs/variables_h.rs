//! Pure-Rust port of `videolan/vlc` header `modules/lua/libs/variables.h`.
//!
//! Upstream file: `modules/lua/libs/variables.h` (`VLC_LUA_VARIABLES_H`)
//! Upstream description: Generic `lua <-> vlc` variables interface.
//! Copyright (C) 2007-2008 the VideoLAN team
//! Authors: Antoine Cellerier, Pierre d'Herbemont
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`), consistent with upstream `modules/lua/libs/variables.h`.

use std::collections::HashMap;

use crate::prelude::*;

/// Parsed command derived from the Lua argument stack passed to
/// [`vlclua_var_toggle_or_set`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ToggleOrSetCommand {
    /// Zero arguments: toggle the boolean variable and return the new value.
    Toggle,
    /// One argument equal to `"on"`: set the variable to `true` if not already `true`.
    SetOn,
    /// One argument equal to `"off"`: set the variable to `false` if not already `false`.
    SetOff,
    /// One argument with any other string: read and return the current boolean value
    /// without mutating it.
    QueryCurrent,
}

/// Abstract boolean variable interface corresponding to `vlc_object_t *` operations
/// used by `vlclua_var_toggle_or_set` (`var_ToggleBool`, `var_GetBool`, `var_SetBool`).
pub trait VlcObjectVars {
    /// Reads a boolean VLC object variable (`var_GetBool`).
    fn var_get_bool(&self, name: &str) -> VlcResult<bool>;

    /// Sets a boolean VLC object variable (`var_SetBool`).
    fn var_set_bool(&mut self, name: &str, value: bool) -> VlcResult<()>;

    /// Toggles a boolean VLC object variable and returns its new value (`var_ToggleBool`).
    fn var_toggle_bool(&mut self, name: &str) -> VlcResult<bool> {
        let next = !self.var_get_bool(name)?;
        self.var_set_bool(name, next)?;
        Ok(next)
    }
}

/// Conversion trait mirroring the upstream `VLC_OBJECT(b)` macro coercion
/// applied by `#define vlclua_var_toggle_or_set(a, b, c) vlclua_var_toggle_or_set(a, VLC_OBJECT(b), c)`.
pub trait AsVlcObjectVars {
    /// Returns a mutable trait-object view over this object's VLC variables.
    fn as_vlc_object_vars(&mut self) -> &mut dyn VlcObjectVars;
}

impl<T: VlcObjectVars> AsVlcObjectVars for T {
    fn as_vlc_object_vars(&mut self) -> &mut dyn VlcObjectVars {
        self
    }
}

/// Self-contained in-memory VLC variable table implementing [`VlcObjectVars`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcVariableMap {
    vars: HashMap<String, VlcValue>,
}

impl VlcVariableMap {
    /// Creates an empty variable map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a typed variable entry.
    pub fn insert(&mut self, name: impl Into<String>, value: VlcValue) -> Option<VlcValue> {
        self.vars.insert(name.into(), value)
    }

    /// Returns a reference to the raw [`VlcValue`], if present.
    pub fn get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }
}

impl VlcObjectVars for VlcVariableMap {
    fn var_get_bool(&self, name: &str) -> VlcResult<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Ok(*b),
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    fn var_set_bool(&mut self, name: &str, value: bool) -> VlcResult<()> {
        match self.vars.get_mut(name) {
            Some(slot @ VlcValue::Bool(_)) => {
                *slot = VlcValue::Bool(value);
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }
}

/// Validates and parses the Lua argument list (`0` or `1` string argument) for
/// [`vlclua_var_toggle_or_set`].
///
/// Mirrors the stack checks in upstream `vlclua_var_toggle_or_set`:
/// - `args.len() > 1` -> `Err(VlcError::InvalidArg(...))` (`vlclua_error`)
/// - `args.is_empty()` -> [`ToggleOrSetCommand::Toggle`]
/// - `args == ["on"]` -> [`ToggleOrSetCommand::SetOn`]
/// - `args == ["off"]` -> [`ToggleOrSetCommand::SetOff`]
/// - any other single string -> [`ToggleOrSetCommand::QueryCurrent`]
pub fn parse_toggle_or_set_args(args: &[&str]) -> VlcResult<ToggleOrSetCommand> {
    match args {
        [] => Ok(ToggleOrSetCommand::Toggle),
        ["on"] => Ok(ToggleOrSetCommand::SetOn),
        ["off"] => Ok(ToggleOrSetCommand::SetOff),
        [_other] => Ok(ToggleOrSetCommand::QueryCurrent),
        _ => Err(VlcError::InvalidArg(format!(
            "vlclua_var_toggle_or_set expects at most 1 argument, got {}",
            args.len()
        ))),
    }
}

/// Generic `lua <-> vlc` boolean variable toggle-or-set helper declared in
/// `modules/lua/libs/variables.h`.
///
/// Accepts any object implementing [`AsVlcObjectVars`] (mirroring the upstream
/// `VLC_OBJECT(b)` macro wrapper), the VLC variable name `name`, and the
/// Lua string arguments `args`:
/// - `[]` toggles the boolean variable and returns the updated value.
/// - `["on"]` ensures the variable is `true` (setting it only if currently `false`).
/// - `["off"]` ensures the variable is `false` (setting it only if currently `true`).
/// - Any other single string returns the current boolean value unchanged.
/// - More than one argument returns [`VlcError::InvalidArg`].
pub fn vlclua_var_toggle_or_set<O: AsVlcObjectVars + ?Sized>(
    obj: &mut O,
    name: &str,
    args: &[&str],
) -> VlcResult<bool> {
    let vars = obj.as_vlc_object_vars();
    match parse_toggle_or_set_args(args)? {
        ToggleOrSetCommand::Toggle => vars.var_toggle_bool(name),
        ToggleOrSetCommand::SetOn => {
            if !vars.var_get_bool(name)? {
                vars.var_set_bool(name, true)?;
            }
            Ok(true)
        }
        ToggleOrSetCommand::SetOff => {
            if vars.var_get_bool(name)? {
                vars.var_set_bool(name, false)?;
            }
            Ok(false)
        }
        ToggleOrSetCommand::QueryCurrent => vars.var_get_bool(name),
    }
}

/// Convenience wrapper over [`vlclua_var_toggle_or_set`] taking an optional single
/// string argument (`None` to toggle, `Some("on" | "off" | ...)` to set or query).
pub fn vlclua_var_toggle_or_set_opt<O: AsVlcObjectVars + ?Sized>(
    obj: &mut O,
    name: &str,
    arg: Option<&str>,
) -> VlcResult<bool> {
    match arg {
        None => vlclua_var_toggle_or_set(obj, name, &[]),
        Some(s) => vlclua_var_toggle_or_set(obj, name, &[s]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct WrapperObject {
        inner: VlcVariableMap,
        set_calls: usize,
    }

    impl VlcObjectVars for WrapperObject {
        fn var_get_bool(&self, name: &str) -> VlcResult<bool> {
            self.inner.var_get_bool(name)
        }

        fn var_set_bool(&mut self, name: &str, value: bool) -> VlcResult<()> {
            self.set_calls += 1;
            self.inner.var_set_bool(name, value)
        }
    }

    #[test]
    fn toggle_flips_boolean_value() {
        let mut vars = VlcVariableMap::new();
        vars.insert("fullscreen", VlcValue::Bool(false));

        assert_eq!(vlclua_var_toggle_or_set(&mut vars, "fullscreen", &[]), Ok(true));
        assert_eq!(vlclua_var_toggle_or_set(&mut vars, "fullscreen", &[]), Ok(false));
        assert_eq!(vars.get("fullscreen"), Some(&VlcValue::Bool(false)));
    }

    #[test]
    fn set_on_off_and_idempotent_no_redundant_set() {
        let mut obj = WrapperObject {
            inner: VlcVariableMap::new(),
            set_calls: 0,
        };
        obj.inner.insert("mute", VlcValue::Bool(false));

        assert_eq!(vlclua_var_toggle_or_set(&mut obj, "mute", &["on"]), Ok(true));
        assert_eq!(obj.set_calls, 1);

        // Already true: upstream skips redundant var_SetBool.
        assert_eq!(vlclua_var_toggle_or_set(&mut obj, "mute", &["on"]), Ok(true));
        assert_eq!(obj.set_calls, 1);

        assert_eq!(vlclua_var_toggle_or_set_opt(&mut obj, "mute", Some("off")), Ok(false));
        assert_eq!(obj.set_calls, 2);

        // Already false: skips redundant var_SetBool.
        assert_eq!(vlclua_var_toggle_or_set_opt(&mut obj, "mute", Some("off")), Ok(false));
        assert_eq!(obj.set_calls, 2);
    }

    #[test]
    fn unknown_single_arg_queries_without_mutating() {
        let mut vars = VlcVariableMap::new();
        vars.insert("loop", VlcValue::Bool(true));

        assert_eq!(vlclua_var_toggle_or_set(&mut vars, "loop", &["status"]), Ok(true));
        assert_eq!(vars.get("loop"), Some(&VlcValue::Bool(true)));
    }

    #[test]
    fn rejects_excess_args_missing_var_and_wrong_type() {
        let mut vars = VlcVariableMap::new();
        vars.insert("rate", VlcValue::Int(1));

        assert!(matches!(
            vlclua_var_toggle_or_set(&mut vars, "rate", &["on", "extra"]),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(vlclua_var_toggle_or_set(&mut vars, "missing", &[]), Err(VlcError::NoVar));
        assert_eq!(vlclua_var_toggle_or_set(&mut vars, "rate", &[]), Err(VlcError::BadVar));
    }
}
