//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/misc.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/misc.h` (`VLC Lua <-> C miscellaneous helpers`)
//! - Upstream copyright: Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Pierre d'Herbemont
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with VLC core LGPL-2.1-or-later / GPL-2.0-or-later dual provenance.
//!
//! This module provides the safe, self-contained Rust equivalents of the
//! Lua registry object bindings, `this` object accessor, return-code stack
//! pusher (`vlclua_push_ret`), and internal player lookup declared in
//! `modules/lua/libs/misc.h`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// VLC status code for success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// VLC unspecified generic error (`VLC_EGENERIC`, `INT_MIN` in `vlc_common.h`).
pub const VLC_EGENERIC: i32 = i32::MIN;
/// VLC out-of-memory error (`VLC_ENOMEM = -ENOMEM`).
pub const VLC_ENOMEM: i32 = -12;
/// VLC operation timed out (`VLC_ETIMEOUT = -ETIMEDOUT`).
pub const VLC_ETIMEOUT: i32 = -110;
/// VLC entry not found (`VLC_ENOENT = -ENOENT`).
pub const VLC_ENOENT: i32 = -2;
/// VLC invalid argument / bad variable (`VLC_EINVAL = -EINVAL`).
pub const VLC_EINVAL: i32 = -22;
/// VLC operation forbidden (`VLC_EACCES = -EACCES`).
pub const VLC_EACCES: i32 = -13;
/// VLC operation not supported (`VLC_ENOTSUP = -ENOTSUP`).
pub const VLC_ENOTSUP: i32 = -95;

/// Well-known registry key identifying the bound `vlc_object_t` (`vlclua_set_this`).
pub const VLCLUA_THIS_OBJECT_ID: LuaObjectId = LuaObjectId::new("vlc.lua.this");
/// Well-known registry key identifying the internal `vlc_playlist_t`.
pub const VLCLUA_PLAYLIST_OBJECT_ID: LuaObjectId = LuaObjectId::new("vlc.lua.playlist_internal");
/// Well-known registry key identifying an explicit `vlc_player_t` override.
pub const VLCLUA_PLAYER_OBJECT_ID: LuaObjectId = LuaObjectId::new("vlc.lua.player_internal");

/// Stable key used to store and retrieve host objects in the Lua registry
/// (`LUA_REGISTRYINDEX` lightuserdata key in upstream C).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LuaObjectId(pub &'static str);

impl LuaObjectId {
    /// Creates a new registry object identifier.
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// Returns the underlying identifier name.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for LuaObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Safe descriptor representing a `vlc_object_t *` bound to a Lua state.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcObjectRef {
    /// Unique runtime object identifier.
    pub id: u64,
    /// VLC object type/class name (e.g., `"interface"`, `"extension"`, `"sd"`).
    pub object_type: String,
    /// Optional module or object name.
    pub name: Option<String>,
}

impl VlcObjectRef {
    /// Constructs a new `VlcObjectRef`.
    pub fn new(id: u64, object_type: impl Into<String>, name: Option<String>) -> Self {
        Self {
            id,
            object_type: object_type.into(),
            name,
        }
    }
}

/// Safe descriptor representing a `vlc_player_t *` returned by `vlclua_get_player_internal`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlayerRef {
    /// Unique runtime player instance identifier.
    pub id: u64,
    /// Optional human-readable label for diagnostics.
    pub label: String,
}

impl VlcPlayerRef {
    /// Constructs a new `VlcPlayerRef`.
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Safe descriptor representing a `vlc_playlist_t *` holding a `vlc_player_t`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcPlaylistRef {
    /// Unique runtime playlist instance identifier.
    pub id: u64,
    /// Associated player returned by `vlc_playlist_GetPlayer`.
    pub player: VlcPlayerRef,
}

impl VlcPlaylistRef {
    /// Constructs a new `VlcPlaylistRef` with its associated player.
    pub fn new(id: u64, player: VlcPlayerRef) -> Self {
        Self { id, player }
    }

    /// Pure-Rust equivalent of `vlc_playlist_GetPlayer(playlist)`.
    pub fn player(&self) -> &VlcPlayerRef {
        &self.player
    }
}

/// Typed host object handle stored inside the Lua registry (`void *value` in C).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum LuaObjectHandle {
    /// `vlc_object_t *`
    Object(VlcObjectRef),
    /// `vlc_playlist_t *`
    Playlist(VlcPlaylistRef),
    /// `vlc_player_t *`
    Player(VlcPlayerRef),
    /// Arbitrary opaque host handle identifier (`uintptr_t` / custom token).
    Opaque(u64),
}

/// Value stored on the pure-Rust Lua operand stack.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaStackValue {
    /// Lua `nil`
    Nil,
    /// Lua `boolean`
    Bool(bool),
    /// Lua `number`
    Number(f64),
    /// Lua `string`
    String(String),
    /// Light-userdata / host object handle
    Object(LuaObjectHandle),
}

/// Pure-Rust representation of `lua_State` holding the operand stack and
/// registry table (`LUA_REGISTRYINDEX`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LuaState {
    stack: Vec<LuaStackValue>,
    registry: HashMap<LuaObjectId, LuaObjectHandle>,
}

impl LuaState {
    /// Creates an empty `LuaState`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a value onto the Lua stack.
    pub fn push(&mut self, value: LuaStackValue) {
        self.stack.push(value);
    }

    /// Pushes a number onto the Lua stack (`lua_pushnumber`).
    pub fn push_number(&mut self, n: f64) {
        self.stack.push(LuaStackValue::Number(n));
    }

    /// Pushes a string onto the Lua stack (`lua_pushstring`).
    pub fn push_string(&mut self, s: impl Into<String>) {
        self.stack.push(LuaStackValue::String(s.into()));
    }

    /// Pops the top value from the Lua stack.
    pub fn pop(&mut self) -> Option<LuaStackValue> {
        self.stack.pop()
    }

    /// Returns the current stack depth (`lua_gettop`).
    pub fn top(&self) -> usize {
        self.stack.len()
    }

    /// Returns a slice of all values currently on the stack.
    pub fn stack(&self) -> &[LuaStackValue] {
        &self.stack
    }

    /// Returns a reference to a registry entry by key.
    pub fn registry_get(&self, id: LuaObjectId) -> Option<&LuaObjectHandle> {
        self.registry.get(&id)
    }

    /// Inserts or removes a registry entry by key.
    pub fn registry_set(&mut self, id: LuaObjectId, value: Option<LuaObjectHandle>) {
        match value {
            Some(handle) => {
                self.registry.insert(id, handle);
            }
            None => {
                self.registry.remove(&id);
            }
        }
    }
}

/// Translates a VLC status/error integer into a human-readable message,
/// matching `vlclua_push_ret` (`"Generic error"` for `VLC_EGENERIC`, or
/// `vlc_strerror_c(-i_error)`).
pub const fn vlc_error_message(i_error: i32) -> &'static str {
    match i_error {
        VLC_SUCCESS => "Success",
        VLC_EGENERIC => "Generic error",
        VLC_ENOENT => "No such file or directory",
        VLC_ENOMEM => "Out of memory",
        VLC_EACCES => "Permission denied",
        VLC_EINVAL => "Invalid argument",
        VLC_ENOTSUP => "Operation not supported",
        VLC_ETIMEOUT => "Connection timed out",
        _ if i_error > 0 => "Unexpected positive status",
        _ => "Unknown error",
    }
}

/// Maps a [`VlcError`] from `crate::prelude` to its corresponding VLC integer error code.
pub const fn vlc_error_to_code(err: &VlcError) -> i32 {
    match err {
        VlcError::Generic(_) => VLC_EGENERIC,
        VlcError::NoMem => VLC_ENOMEM,
        VlcError::Timeout => VLC_ETIMEOUT,
        VlcError::NoObj | VlcError::NotFound(_) => VLC_ENOENT,
        VlcError::NoVar | VlcError::BadVar | VlcError::InvalidArg(_) => VLC_EINVAL,
        VlcError::Unsupported(_) => VLC_ENOTSUP,
        VlcError::Io(_) | VlcError::Eof => VLC_EGENERIC,
    }
}

/// Stores an object handle under `id` in the Lua state's registry (`LUA_REGISTRYINDEX`).
/// Passing `None` clears the entry (equivalent to `NULL` in C).
///
/// Upstream C signature: `void vlclua_set_object( lua_State *, void *id, void *value );`
pub fn vlclua_set_object(state: &mut LuaState, id: LuaObjectId, value: Option<LuaObjectHandle>) {
    state.registry_set(id, value);
}

/// Retrieves the object handle stored under `id` from the Lua state's registry.
///
/// Upstream C signature: `void *vlclua_get_object( lua_State *, void *id );`
pub fn vlclua_get_object(state: &LuaState, id: LuaObjectId) -> Option<&LuaObjectHandle> {
    state.registry_get(id)
}

/// Associates the current `vlc_object_t` (`p_this`) with the Lua state.
///
/// Companion setter to [`vlclua_get_this`] defined in `modules/lua/libs/misc.c`
/// and `modules/lua/vlc.h`.
pub fn vlclua_set_this(state: &mut LuaState, obj: Option<VlcObjectRef>) {
    vlclua_set_object(state, VLCLUA_THIS_OBJECT_ID, obj.map(LuaObjectHandle::Object));
}

/// Retrieves the `vlc_object_t` (`p_this`) associated with the Lua state.
///
/// Upstream C signature: `vlc_object_t * vlclua_get_this( lua_State * );`
pub fn vlclua_get_this(state: &LuaState) -> Option<&VlcObjectRef> {
    match vlclua_get_object(state, VLCLUA_THIS_OBJECT_ID) {
        Some(LuaObjectHandle::Object(obj)) => Some(obj),
        _ => None,
    }
}

/// Associates the internal `vlc_playlist_t` with the Lua state.
pub fn vlclua_set_playlist_internal(state: &mut LuaState, playlist: Option<VlcPlaylistRef>) {
    vlclua_set_object(
        state,
        VLCLUA_PLAYLIST_OBJECT_ID,
        playlist.map(LuaObjectHandle::Playlist),
    );
}

/// Retrieves the internal `vlc_playlist_t` associated with the Lua state.
pub fn vlclua_get_playlist_internal(state: &LuaState) -> Option<&VlcPlaylistRef> {
    match vlclua_get_object(state, VLCLUA_PLAYLIST_OBJECT_ID) {
        Some(LuaObjectHandle::Playlist(playlist)) => Some(playlist),
        _ => None,
    }
}

/// Pushes `(i_error, error_string)` onto the Lua stack and returns `2`
/// (the number of pushed stack return values).
///
/// Upstream C signature: `int vlclua_push_ret( lua_State *, int );`
pub fn vlclua_push_ret(state: &mut LuaState, i_error: i32) -> usize {
    state.push_number(f64::from(i_error));
    let msg = vlc_error_message(i_error);
    state.push_string(msg);
    2
}

/// Convenience helper pushing a `VlcResult<()>` via [`vlclua_push_ret`].
pub fn vlclua_push_vlc_result(state: &mut LuaState, res: &VlcResult<()>) -> usize {
    let code = match res {
        Ok(()) => VLC_SUCCESS,
        Err(err) => vlc_error_to_code(err),
    };
    vlclua_push_ret(state, code)
}

/// Retrieves the internal `vlc_player_t` associated with the Lua state.
///
/// Mirrors upstream `vlclua_get_player_internal(L)`: resolves the internal
/// playlist (`vlclua_get_playlist_internal`) and returns its player
/// (`vlc_playlist_GetPlayer`), falling back to an explicitly bound player entry
/// if present.
///
/// Upstream C signature: `vlc_player_t *vlclua_get_player_internal(lua_State *L);`
pub fn vlclua_get_player_internal(state: &LuaState) -> Option<VlcPlayerRef> {
    if let Some(playlist) = vlclua_get_playlist_internal(state) {
        return Some(playlist.player().clone());
    }
    match vlclua_get_object(state, VLCLUA_PLAYER_OBJECT_ID) {
        Some(LuaObjectHandle::Player(player)) => Some(player.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_and_get_object_roundtrip_and_clear() {
        let mut lua = LuaState::new();
        let key = LuaObjectId::new("custom.handle");
        assert_eq!(vlclua_get_object(&lua, key), None);

        vlclua_set_object(&mut lua, key, Some(LuaObjectHandle::Opaque(42)));
        assert_eq!(vlclua_get_object(&lua, key), Some(&LuaObjectHandle::Opaque(42)));

        vlclua_set_object(&mut lua, key, None);
        assert_eq!(vlclua_get_object(&lua, key), None);
    }

    #[test]
    fn test_get_this_returns_bound_vlc_object() {
        let mut lua = LuaState::new();
        assert_eq!(vlclua_get_this(&lua), None);

        let obj = VlcObjectRef::new(7, "interface", Some("luaintf".to_string()));
        vlclua_set_this(&mut lua, Some(obj.clone()));
        assert_eq!(vlclua_get_this(&lua), Some(&obj));

        vlclua_set_this(&mut lua, None);
        assert_eq!(vlclua_get_this(&lua), None);
    }

    #[test]
    fn test_push_ret_pushes_code_and_message() {
        let mut lua = LuaState::new();

        let pushed = vlclua_push_ret(&mut lua, VLC_EGENERIC);
        assert_eq!(pushed, 2);
        assert_eq!(lua.top(), 2);
        assert_eq!(
            lua.stack(),
            &[
                LuaStackValue::Number(f64::from(VLC_EGENERIC)),
                LuaStackValue::String("Generic error".to_string()),
            ]
        );

        let mut lua2 = LuaState::new();
        let pushed_ok = vlclua_push_vlc_result(&mut lua2, &Ok(()));
        assert_eq!(pushed_ok, 2);
        assert_eq!(
            lua2.stack(),
            &[
                LuaStackValue::Number(0.0),
                LuaStackValue::String("Success".to_string()),
            ]
        );

        let mut lua3 = LuaState::new();
        let pushed_err = vlclua_push_vlc_result(&mut lua3, &Err(VlcError::NoMem));
        assert_eq!(pushed_err, 2);
        assert_eq!(
            lua3.stack(),
            &[
                LuaStackValue::Number(f64::from(VLC_ENOMEM)),
                LuaStackValue::String("Out of memory".to_string()),
            ]
        );
    }

    #[test]
    fn test_get_player_internal_via_playlist() {
        let mut lua = LuaState::new();
        assert_eq!(vlclua_get_player_internal(&lua), None);

        let player = VlcPlayerRef::new(99, "main-player");
        let playlist = VlcPlaylistRef::new(10, player.clone());
        vlclua_set_playlist_internal(&mut lua, Some(playlist));

        assert_eq!(vlclua_get_player_internal(&lua), Some(player));
    }
}
