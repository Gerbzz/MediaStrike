//! Pure-Rust port of `videolan/vlc` header `modules/lua/libs/input.h`.
//!
//! Upstream provenance:
//! - File: `modules/lua/libs/input.h`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Author: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares internal Lua-to-VLC accessor functions used by the Lua `input`,
//! `video`, `audio`, and `osd` libraries to obtain references to the active
//! player (`vlc_player_t`), video output (`vout_thread_t`), and audio output
//! (`audio_output_t`) bound to a `lua_State`.

use std::sync::{Arc, Mutex};

#[allow(unused_imports)]
use crate::prelude::*;

/// Handle representing a held reference to a VLC player (`vlc_player_t *`).
#[derive(Debug, Clone)]
pub struct VlcPlayerHandle {
    id: u64,
    vout: Arc<Mutex<Option<VoutThreadHandle>>>,
    aout: Arc<Mutex<Option<AudioOutputHandle>>>,
}

impl VlcPlayerHandle {
    /// Creates a new player handle with the given numeric identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            vout: Arc::new(Mutex::new(None)),
            aout: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns the player identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Attaches or clears the active video output (`vout_thread_t`) for this player.
    pub fn set_vout(&self, vout: Option<VoutThreadHandle>) -> VlcResult<()> {
        let mut guard = self
            .vout
            .lock()
            .map_err(|_| VlcError::Generic("player vout lock poisoned".to_string()))?;
        *guard = vout;
        Ok(())
    }

    /// Attaches or clears the active audio output (`audio_output_t`) for this player.
    pub fn set_aout(&self, aout: Option<AudioOutputHandle>) -> VlcResult<()> {
        let mut guard = self
            .aout
            .lock()
            .map_err(|_| VlcError::Generic("player aout lock poisoned".to_string()))?;
        *guard = aout;
        Ok(())
    }

    /// Equivalent to `vlc_player_vout_Hold(player)`.
    pub fn vout_hold(&self) -> VlcResult<VoutThreadHandle> {
        let guard = self
            .vout
            .lock()
            .map_err(|_| VlcError::Generic("player vout lock poisoned".to_string()))?;
        guard.clone().ok_or(VlcError::NoObj)
    }

    /// Equivalent to `vlc_player_aout_Hold(player)`.
    pub fn aout_hold(&self) -> VlcResult<AudioOutputHandle> {
        let guard = self
            .aout
            .lock()
            .map_err(|_| VlcError::Generic("player aout lock poisoned".to_string()))?;
        guard.clone().ok_or(VlcError::NoObj)
    }
}

/// Handle representing a held video output thread (`vout_thread_t *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutThreadHandle {
    pub id: u64,
    pub name: String,
}

impl VoutThreadHandle {
    /// Creates a new video output handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Handle representing a held audio output (`audio_output_t *`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioOutputHandle {
    pub id: u64,
    pub name: String,
}

impl AudioOutputHandle {
    /// Creates a new audio output handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Pure-Rust representation of a Lua VM state (`lua_State *`) holding VLC
/// internal context bindings for `modules/lua/libs/input.h`.
#[derive(Debug, Default, Clone)]
pub struct LuaInputState {
    player: Option<VlcPlayerHandle>,
}

impl LuaInputState {
    /// Creates an unbound Lua input state.
    pub fn new() -> Self {
        Self { player: None }
    }

    /// Creates a Lua input state bound to a `VlcPlayerHandle`.
    pub fn with_player(player: VlcPlayerHandle) -> Self {
        Self {
            player: Some(player),
        }
    }

    /// Binds or unbinds the active `VlcPlayerHandle` on this `lua_State`.
    pub fn bind_player(&mut self, player: Option<VlcPlayerHandle>) {
        self.player = player;
    }

    /// Returns whether a player is currently bound to this Lua state.
    pub fn has_player(&self) -> bool {
        self.player.is_some()
    }
}

/// Trait abstracting the `modules/lua/libs/input.h` internal accessors over
/// any Lua state wrapper.
pub trait LuaInputProvider {
    /// Returns the internal player (`vlc_player_t *`) associated with `self`.
    fn get_player_internal(&self) -> VlcResult<VlcPlayerHandle>;

    /// Returns the held video output (`vout_thread_t *`) from the bound player.
    fn get_vout_internal(&self) -> VlcResult<VoutThreadHandle> {
        let player = self.get_player_internal()?;
        player.vout_hold()
    }

    /// Returns the held audio output (`audio_output_t *`) from the bound player.
    fn get_aout_internal(&self) -> VlcResult<AudioOutputHandle> {
        let player = self.get_player_internal()?;
        player.aout_hold()
    }
}

impl LuaInputProvider for LuaInputState {
    fn get_player_internal(&self) -> VlcResult<VlcPlayerHandle> {
        self.player.clone().ok_or(VlcError::NoObj)
    }
}

/// Pure-Rust counterpart to C declaration:
/// `vlc_player_t *vlclua_get_player_internal(lua_State *);`
pub fn vlclua_get_player_internal(state: &LuaInputState) -> VlcResult<VlcPlayerHandle> {
    state.get_player_internal()
}

/// Pure-Rust counterpart to C declaration:
/// `vout_thread_t *vlclua_get_vout_internal(lua_State *L);`
pub fn vlclua_get_vout_internal(state: &LuaInputState) -> VlcResult<VoutThreadHandle> {
    state.get_vout_internal()
}

/// Pure-Rust counterpart to C declaration:
/// `audio_output_t *vlclua_get_aout_internal(lua_State *L);`
pub fn vlclua_get_aout_internal(state: &LuaInputState) -> VlcResult<AudioOutputHandle> {
    state.get_aout_internal()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbound_state_returns_no_obj() {
        let state = LuaInputState::new();
        assert!(!state.has_player());
        assert_eq!(vlclua_get_player_internal(&state).unwrap_err(), VlcError::NoObj);
        assert_eq!(vlclua_get_vout_internal(&state).unwrap_err(), VlcError::NoObj);
        assert_eq!(vlclua_get_aout_internal(&state).unwrap_err(), VlcError::NoObj);
    }

    #[test]
    fn bound_player_resolves_vout_and_aout() {
        let player = VlcPlayerHandle::new(42);
        let vout = VoutThreadHandle::new(10, "gl");
        let aout = AudioOutputHandle::new(20, "wasapi");
        player.set_vout(Some(vout.clone())).expect("set_vout");
        player.set_aout(Some(aout.clone())).expect("set_aout");

        let state = LuaInputState::with_player(player);
        assert!(state.has_player());

        let got_player = vlclua_get_player_internal(&state).expect("player");
        assert_eq!(got_player.id(), 42);
        assert_eq!(vlclua_get_vout_internal(&state).expect("vout"), vout);
        assert_eq!(vlclua_get_aout_internal(&state).expect("aout"), aout);
    }

    #[test]
    fn missing_vout_or_aout_on_bound_player_returns_no_obj() {
        let player = VlcPlayerHandle::new(7);
        let mut state = LuaInputState::new();
        state.bind_player(Some(player.clone()));

        assert_eq!(vlclua_get_vout_internal(&state).unwrap_err(), VlcError::NoObj);
        assert_eq!(vlclua_get_aout_internal(&state).unwrap_err(), VlcError::NoObj);

        let aout = AudioOutputHandle::new(3, "pulse");
        player.set_aout(Some(aout.clone())).expect("set_aout");
        assert_eq!(vlclua_get_vout_internal(&state).unwrap_err(), VlcError::NoObj);
        assert_eq!(vlclua_get_aout_internal(&state).expect("aout"), aout);

        state.bind_player(None);
        assert!(!state.has_player());
        assert_eq!(vlclua_get_player_internal(&state).unwrap_err(), VlcError::NoObj);
    }
}
