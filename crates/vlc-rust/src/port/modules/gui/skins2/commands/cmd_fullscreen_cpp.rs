//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_fullscreen.cpp`
//! (with command declaration context from `modules/gui/skins2/commands/cmd_fullscreen.hpp`
//! and `modules/gui/skins2/commands/cmd_generic.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003-2009 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Canonical skins2 command type identifier defined by `DEFINE_COMMAND( Fullscreen, "fullscreen" )`.
pub const CMD_FULLSCREEN_TYPE: &str = "fullscreen";

/// Base trait mirroring `CmdGeneric` from `modules/gui/skins2/commands/cmd_generic.hpp`.
pub trait SkinCommand {
    /// Executes the command (`CmdGeneric::execute`).
    fn execute(&mut self) -> VlcResult<()>;

    /// Returns the skins2 command type identifier (`CmdGeneric::getType`).
    fn get_type(&self) -> &'static str {
        ""
    }

    /// Checks whether this command should be removed during queue reductions
    /// (`CmdGeneric::checkRemove`).
    fn check_remove(&self, _other_type: &str) -> bool {
        true
    }
}

/// Player video-output fullscreen control interface (`vlc_player_vout_SetFullscreen`).
pub trait PlayerVoutFullscreen {
    /// Sets the video-output fullscreen state on the player.
    fn set_fullscreen(&mut self, enabled: bool) -> VlcResult<()>;

    /// Returns the current video-output fullscreen state.
    fn is_fullscreen(&self) -> bool;
}

/// Skins2 playlist/interface context providing access to the underlying `vlc_player_t`
/// (`vlc_playlist_GetPlayer( getPL() )`).
pub trait SkinsPlaylistContext {
    type Player: PlayerVoutFullscreen;

    /// Acquires mutable access to the active player for the duration of the closure,
    /// returning `VlcError::NoObj` if no player or playlist is attached.
    fn with_player<R, F>(&mut self, f: F) -> VlcResult<R>
    where
        F: FnOnce(&mut Self::Player) -> VlcResult<R>;
}

/// Safe pure-Rust representation of `vlc_player_t` vout fullscreen state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPlayerVoutState {
    /// Whether fullscreen mode is currently active on the player's vout.
    pub fullscreen: bool,
    /// Number of `vlc_player_vout_SetFullscreen` calls observed.
    pub set_fullscreen_calls: usize,
}

impl VlcPlayerVoutState {
    /// Creates a new player vout state with the given initial fullscreen flag.
    pub const fn new(fullscreen: bool) -> Self {
        Self {
            fullscreen,
            set_fullscreen_calls: 0,
        }
    }
}

impl PlayerVoutFullscreen for VlcPlayerVoutState {
    fn set_fullscreen(&mut self, enabled: bool) -> VlcResult<()> {
        self.fullscreen = enabled;
        self.set_fullscreen_calls = self.set_fullscreen_calls.saturating_add(1);
        Ok(())
    }

    fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }
}

/// Shared playlist/player handle mirroring `getPL()` -> `vlc_playlist_GetPlayer(...)`.
#[derive(Debug, Clone, Default)]
pub struct SharedPlaylistContext {
    player: Option<Arc<Mutex<VlcPlayerVoutState>>>,
}

impl SharedPlaylistContext {
    /// Creates a context backed by an active player state.
    pub fn with_player_state(state: Arc<Mutex<VlcPlayerVoutState>>) -> Self {
        Self {
            player: Some(state),
        }
    }

    /// Creates an unbound context with no player attached (yields `VlcError::NoObj`).
    pub const fn unbound() -> Self {
        Self { player: None }
    }

    /// Returns a clone of the underlying player handle, if present.
    pub fn player_handle(&self) -> Option<Arc<Mutex<VlcPlayerVoutState>>> {
        self.player.clone()
    }
}

impl SkinsPlaylistContext for SharedPlaylistContext {
    type Player = VlcPlayerVoutState;

    fn with_player<R, F>(&mut self, f: F) -> VlcResult<R>
    where
        F: FnOnce(&mut Self::Player) -> VlcResult<R>,
    {
        let player = self.player.as_ref().ok_or(VlcError::NoObj)?;
        let mut guard = player
            .lock()
            .map_err(|_| VlcError::Generic("player mutex poisoned".to_owned()))?;
        f(&mut guard)
    }
}

/// Direct equivalent of `vlc_player_vout_SetFullscreen( player, enabled )`.
pub fn vlc_player_vout_set_fullscreen<P: PlayerVoutFullscreen>(
    player: &mut P,
    enabled: bool,
) -> VlcResult<()> {
    player.set_fullscreen(enabled)
}

/// Direct equivalent of `vlc_playlist_GetPlayer( getPL() )` followed by
/// `vlc_player_vout_SetFullscreen( player, enabled )`.
pub fn vlc_playlist_set_vout_fullscreen<C: SkinsPlaylistContext>(
    playlist: &mut C,
    enabled: bool,
) -> VlcResult<()> {
    playlist.with_player(|player| vlc_player_vout_set_fullscreen(player, enabled))
}

/// Command to switch the video output to fullscreen (`CmdFullscreen` in
/// `modules/gui/skins2/commands/cmd_fullscreen.cpp`).
#[derive(Debug, Clone, Default)]
pub struct CmdFullscreen<C = SharedPlaylistContext> {
    playlist: C,
}

impl<C> CmdFullscreen<C> {
    /// Constructs a new `CmdFullscreen` bound to the given skins2 playlist context
    /// (`CmdFullscreen::CmdFullscreen( intf_thread_t *pIntf )`).
    pub const fn new(playlist: C) -> Self {
        Self { playlist }
    }

    /// Returns a reference to the underlying playlist context.
    pub const fn playlist(&self) -> &C {
        &self.playlist
    }

    /// Returns a mutable reference to the underlying playlist context.
    pub const fn playlist_mut(&mut self) -> &mut C {
        &mut self.playlist
    }

    /// Returns `"fullscreen"` (`CmdFullscreen::getType()`).
    pub const fn command_type() -> &'static str {
        CMD_FULLSCREEN_TYPE
    }
}

impl<C: SkinsPlaylistContext> CmdFullscreen<C> {
    /// Executes `CmdFullscreen::execute()`:
    /// retrieves the player from the playlist and sets fullscreen to `true`.
    pub fn execute_cmd(&mut self) -> VlcResult<()> {
        vlc_playlist_set_vout_fullscreen(&mut self.playlist, true)
    }
}

impl<C: SkinsPlaylistContext> SkinCommand for CmdFullscreen<C> {
    fn execute(&mut self) -> VlcResult<()> {
        self.execute_cmd()
    }

    fn get_type(&self) -> &'static str {
        Self::command_type()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_fullscreen_type_and_check_remove() {
        let cmd = CmdFullscreen::new(SharedPlaylistContext::unbound());
        assert_eq!(CMD_FULLSCREEN_TYPE, "fullscreen");
        assert_eq!(cmd.get_type(), "fullscreen");
        assert!(cmd.check_remove("fullscreen"));
        assert!(cmd.check_remove("other"));
    }

    #[test]
    fn test_cmd_fullscreen_execute_enables_fullscreen() {
        let player = Arc::new(Mutex::new(VlcPlayerVoutState::new(false)));
        let ctx = SharedPlaylistContext::with_player_state(Arc::clone(&player));
        let mut cmd = CmdFullscreen::new(ctx);

        cmd.execute().expect("execute should succeed");

        let guard = player.lock().expect("lock should succeed");
        assert!(guard.is_fullscreen());
        assert_eq!(guard.set_fullscreen_calls, 1);
    }

    #[test]
    fn test_cmd_fullscreen_execute_sets_true_non_toggling() {
        let player = Arc::new(Mutex::new(VlcPlayerVoutState::new(true)));
        let ctx = SharedPlaylistContext::with_player_state(Arc::clone(&player));
        let mut cmd = CmdFullscreen::new(ctx);

        cmd.execute().expect("execute should succeed");

        let guard = player.lock().expect("lock should succeed");
        assert!(guard.is_fullscreen());
        assert_eq!(guard.set_fullscreen_calls, 1);
    }

    #[test]
    fn test_cmd_fullscreen_execute_without_player_returns_no_obj() {
        let mut cmd = CmdFullscreen::new(SharedPlaylistContext::unbound());
        let err = cmd.execute().expect_err("missing player must return NoObj");
        assert_eq!(err, VlcError::NoObj);
    }
}
