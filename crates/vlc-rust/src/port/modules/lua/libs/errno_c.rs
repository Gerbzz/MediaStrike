//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/errno.c`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2007-2018 the VideoLAN team
//! - Author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (`GPL-2.0-or-later`).
//!
//! Exposes POSIX `errno` constants (`ENOENT`, `EEXIST`, `EACCES`, `EINVAL`)
//! into the VLC Lua `vlc.errno` table via [`luaopen_errno`].

use std::collections::BTreeMap;
use std::io::ErrorKind;

use crate::prelude::*;

/// POSIX `ENOENT` ("No such file or directory").
pub const ENOENT: i64 = 2;

/// POSIX `EACCES` ("Permission denied").
pub const EACCES: i64 = 13;

/// POSIX `EEXIST` ("File exists").
pub const EEXIST: i64 = 17;

/// POSIX `EINVAL` ("Invalid argument").
pub const EINVAL: i64 = 22;

/// Ordered table of `(name, value)` pairs registered into `vlc.errno`,
/// matching the exact sequence in `modules/lua/libs/errno.c`.
pub const ERRNO_CONSTANTS: [(&str, i64); 4] = [
    ("ENOENT", ENOENT),
    ("EEXIST", EEXIST),
    ("EACCES", EACCES),
    ("EINVAL", EINVAL),
];

/// Typed enumeration of the `errno` constants exposed by `vlc.errno`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ErrnoCode {
    Enoent,
    Eexist,
    Eacces,
    Einval,
}

impl ErrnoCode {
    /// Returns the numeric integer value exported to Lua.
    pub const fn as_i64(self) -> i64 {
        match self {
            Self::Enoent => ENOENT,
            Self::Eexist => EEXIST,
            Self::Eacces => EACCES,
            Self::Einval => EINVAL,
        }
    }

    /// Returns the exact field name used in the `vlc.errno` Lua table.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Enoent => "ENOENT",
            Self::Eexist => "EEXIST",
            Self::Eacces => "EACCES",
            Self::Einval => "EINVAL",
        }
    }

    /// Looks up an [`ErrnoCode`] from its numeric integer code.
    pub const fn from_i64(code: i64) -> Option<Self> {
        match code {
            ENOENT => Some(Self::Enoent),
            EEXIST => Some(Self::Eexist),
            EACCES => Some(Self::Eacces),
            EINVAL => Some(Self::Einval),
            _ => None,
        }
    }

    /// Looks up an [`ErrnoCode`] from its Lua field name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "ENOENT" => Some(Self::Enoent),
            "EEXIST" => Some(Self::Eexist),
            "EACCES" => Some(Self::Eacces),
            "EINVAL" => Some(Self::Einval),
            _ => None,
        }
    }

    /// Maps a `std::io::ErrorKind` to the matching exported VLC Lua errno, if any.
    pub const fn from_io_error_kind(kind: ErrorKind) -> Option<Self> {
        match kind {
            ErrorKind::NotFound => Some(Self::Enoent),
            ErrorKind::AlreadyExists => Some(Self::Eexist),
            ErrorKind::PermissionDenied => Some(Self::Eacces),
            ErrorKind::InvalidInput => Some(Self::Einval),
            _ => None,
        }
    }

    /// Converts this errno constant into a [`VlcError`].
    pub fn to_vlc_error(self) -> VlcError {
        match self {
            Self::Enoent => VlcError::NotFound("ENOENT: no such file or directory".to_owned()),
            Self::Eexist => VlcError::Io("EEXIST: file exists".to_owned()),
            Self::Eacces => VlcError::Io("EACCES: permission denied".to_owned()),
            Self::Einval => VlcError::InvalidArg("EINVAL: invalid argument".to_owned()),
        }
    }
}

/// Safe pure-Rust representation of a Lua stack slot used by `luaopen_errno`.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Integer(i64),
    Table(BTreeMap<String, LuaValue>),
}

impl LuaValue {
    /// Extracts the integer value if this slot holds a [`LuaValue::Integer`].
    pub const fn as_integer(&self) -> Option<i64> {
        match self {
            Self::Integer(v) => Some(*v),
            Self::Table(_) => None,
        }
    }

    /// Extracts the table map if this slot holds a [`LuaValue::Table`].
    pub const fn as_table(&self) -> Option<&BTreeMap<String, LuaValue>> {
        match self {
            Self::Table(map) => Some(map),
            Self::Integer(_) => None,
        }
    }

    /// Converts scalar [`LuaValue`] variants into [`VlcValue`].
    pub const fn to_vlc_value(&self) -> Option<VlcValue> {
        match self {
            Self::Integer(v) => Some(VlcValue::Int(*v)),
            Self::Table(_) => None,
        }
    }
}

/// Safe pure-Rust model of `lua_State` supporting the stack operations
/// required by `luaopen_errno`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaState {
    stack: Vec<LuaValue>,
}

impl LuaState {
    /// Creates an empty [`LuaState`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a [`LuaState`] pre-seeded with a single empty module table on top
    /// of the stack, matching the preconditions of `luaopen_errno`.
    pub fn with_table() -> Self {
        let mut state = Self::new();
        state.lua_newtable();
        state
    }

    /// Returns the number of elements currently on the Lua stack.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Returns `true` if the Lua stack is empty.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns a read-only slice of the Lua stack from bottom to top.
    pub fn stack(&self) -> &[LuaValue] {
        &self.stack
    }

    /// Returns the value at the top of the Lua stack, if any.
    pub fn top(&self) -> Option<&LuaValue> {
        self.stack.last()
    }

    /// Pushes a new empty table onto the stack (`lua_newtable`).
    pub fn lua_newtable(&mut self) {
        self.stack.push(LuaValue::Table(BTreeMap::new()));
    }

    /// Pushes an integer value onto the stack (`lua_pushinteger`).
    pub fn lua_pushinteger(&mut self, value: i64) {
        self.stack.push(LuaValue::Integer(value));
    }

    /// Pops the top value from the stack and assigns `t[name] = value` on the
    /// table at stack `index` (`lua_setfield`).
    pub fn lua_setfield(&mut self, index: isize, name: &str) -> VlcResult<()> {
        if self.stack.len() < 2 {
            return Err(VlcError::InvalidArg(
                "lua_setfield requires at least a target table and a value on the stack".to_owned(),
            ));
        }

        let top_idx = self.stack.len() - 1;
        let resolved = if index < 0 {
            self.stack.len() as isize + index
        } else if index > 0 {
            index - 1
        } else {
            return Err(VlcError::InvalidArg(
                "lua_setfield stack index 0 is invalid".to_owned(),
            ));
        };

        if resolved < 0 || (resolved as usize) >= top_idx {
            return Err(VlcError::InvalidArg(format!(
                "lua_setfield stack index {index} out of bounds for stack length {}",
                self.stack.len()
            )));
        }

        let target_idx = resolved as usize;
        if !matches!(self.stack[target_idx], LuaValue::Table(_)) {
            return Err(VlcError::BadVar);
        }

        let value = self
            .stack
            .pop()
            .ok_or_else(|| VlcError::InvalidArg("lua_setfield stack underflow".to_owned()))?;
        if let LuaValue::Table(map) = &mut self.stack[target_idx] {
            map.insert(name.to_owned(), value);
        }

        Ok(())
    }
}

/// Returns a standalone map of all `vlc.errno` constant names and values.
pub fn errno_table() -> BTreeMap<String, i64> {
    ERRNO_CONSTANTS
        .iter()
        .map(|&(name, value)| (name.to_owned(), value))
        .collect()
}

/// Registers the `errno` subtable (`ENOENT`, `EEXIST`, `EACCES`, `EINVAL`) onto
/// the module table at the top of `state`'s stack (`luaopen_errno`).
pub fn luaopen_errno(state: &mut LuaState) -> VlcResult<()> {
    state.lua_newtable();

    for &(name, value) in &ERRNO_CONSTANTS {
        state.lua_pushinteger(value);
        state.lua_setfield(-2, name)?;
    }

    state.lua_setfield(-2, "errno")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luaopen_errno_populates_vlc_errno_table() {
        let mut state = LuaState::with_table();
        luaopen_errno(&mut state).expect("luaopen_errno should succeed");

        assert_eq!(state.len(), 1);
        let root = state.top().and_then(LuaValue::as_table).expect("root table");
        let errno = root
            .get("errno")
            .and_then(LuaValue::as_table)
            .expect("errno subtable");

        assert_eq!(errno.len(), 4);
        assert_eq!(errno.get("ENOENT").and_then(LuaValue::as_integer), Some(ENOENT));
        assert_eq!(errno.get("EEXIST").and_then(LuaValue::as_integer), Some(EEXIST));
        assert_eq!(errno.get("EACCES").and_then(LuaValue::as_integer), Some(EACCES));
        assert_eq!(errno.get("EINVAL").and_then(LuaValue::as_integer), Some(EINVAL));
    }

    #[test]
    fn luaopen_errno_requires_parent_table() {
        let mut empty = LuaState::new();
        let err = luaopen_errno(&mut empty).expect_err("empty stack must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let mut non_table = LuaState::new();
        non_table.lua_pushinteger(42);
        let err = luaopen_errno(&mut non_table).expect_err("integer at top must fail");
        assert_eq!(err, VlcError::BadVar);
    }

    #[test]
    fn errno_code_roundtrips_and_maps_io_errors() {
        for &(name, code) in &ERRNO_CONSTANTS {
            let parsed = ErrnoCode::from_name(name).expect("valid name");
            assert_eq!(parsed.name(), name);
            assert_eq!(parsed.as_i64(), code);
            assert_eq!(ErrnoCode::from_i64(code), Some(parsed));
        }

        assert_eq!(ErrnoCode::from_i64(9999), None);
        assert_eq!(ErrnoCode::from_name("EPERM"), None);
        assert_eq!(
            ErrnoCode::from_io_error_kind(ErrorKind::NotFound),
            Some(ErrnoCode::Enoent)
        );
        assert_eq!(
            ErrnoCode::from_io_error_kind(ErrorKind::AlreadyExists),
            Some(ErrnoCode::Eexist)
        );
        assert_eq!(
            ErrnoCode::from_io_error_kind(ErrorKind::PermissionDenied),
            Some(ErrnoCode::Eacces)
        );
        assert_eq!(
            ErrnoCode::from_io_error_kind(ErrorKind::InvalidInput),
            Some(ErrnoCode::Einval)
        );
        assert_eq!(ErrnoCode::from_io_error_kind(ErrorKind::Other), None);
    }

    #[test]
    fn standalone_errno_table_matches_constants() {
        let map = errno_table();
        assert_eq!(map.get("ENOENT"), Some(&2));
        assert_eq!(map.get("EACCES"), Some(&13));
        assert_eq!(map.get("EEXIST"), Some(&17));
        assert_eq!(map.get("EINVAL"), Some(&22));
        assert_eq!(
            LuaValue::Integer(EINVAL).to_vlc_value(),
            Some(VlcValue::Int(22))
        );
        assert!(matches!(
            ErrnoCode::Enoent.to_vlc_error(),
            VlcError::NotFound(_)
        ));
    }
}
