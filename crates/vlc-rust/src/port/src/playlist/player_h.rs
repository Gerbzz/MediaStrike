//! Pure-Rust port of `videolan/vlc` header `src/playlist/player.h`.
//!
//! Upstream source: `src/playlist/player.h` (Copyright (C) 2018 VLC authors and VideoLAN).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Declares the playlist-owned player lifecycle interface:
//! - [`vlc_playlist_t`] (`VlcPlaylist`) forward/opaque playlist handle
//! - [`vlc_playlist_PlayerInit`] to construct and attach a player and its listener
//! - [`vlc_playlist_PlayerDestroy`] to detach the listener and destroy the player

use crate::prelude::*;

/// Header include-guard mirror for `VLC_PLAYLIST_PLAYER_H`.
pub const VLC_PLAYLIST_PLAYER_H: bool = true;

/// Player locking mode matching `enum vlc_player_lock_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerLockType {
    /// Standard non-recursive mutex (`VLC_PLAYER_LOCK_NORMAL`).
    #[default]
    Normal,
    /// Reentrant mutex (`VLC_PLAYER_LOCK_REENTRANT`).
    Reentrant,
}

/// Lightweight parent VLC object descriptor mirroring `vlc_object_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct vlc_object_t {
    pub id: u64,
    pub type_name: String,
    pub name: String,
}

impl vlc_object_t {
    /// Creates a new `vlc_object_t` descriptor with the given ID and type name.
    pub fn new(id: u64, type_name: impl Into<String>) -> Self {
        Self {
            id,
            type_name: type_name.into(),
            name: String::new(),
        }
    }

    /// Creates a new named `vlc_object_t` descriptor.
    pub fn with_name(
        id: u64,
        type_name: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            id,
            type_name: type_name.into(),
            name: name.into(),
        }
    }
}

/// Idiomatic Rust alias for [`vlc_object_t`].
pub type VlcObject = vlc_object_t;

/// Opaque listener registration handle mirroring `struct vlc_player_listener_id`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct vlc_player_listener_id {
    pub id: u64,
}

/// Idiomatic Rust alias for [`vlc_player_listener_id`].
pub type VlcPlayerListenerId = vlc_player_listener_id;

/// Safe Rust representation of the playlist's owned `vlc_player_t` instance.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct vlc_player_t {
    parent: Option<vlc_object_t>,
    lock_type: VlcPlayerLockType,
    lock_depth: usize,
    next_listener_id: u64,
    listeners: Vec<vlc_player_listener_id>,
    created_at: VlcTick,
}

impl vlc_player_t {
    /// Allocates and initializes a new player handle (`vlc_player_New`).
    pub fn new(parent: Option<vlc_object_t>, lock_type: VlcPlayerLockType) -> Self {
        Self {
            parent,
            lock_type,
            lock_depth: 0,
            next_listener_id: 1,
            listeners: Vec::new(),
            created_at: VLC_TICK_0,
        }
    }

    /// Acquires the player lock (`vlc_player_Lock`).
    pub fn lock(&mut self) -> VlcResult<()> {
        if self.lock_type == VlcPlayerLockType::Normal && self.lock_depth > 0 {
            return Err(VlcError::Generic(
                "attempted recursive lock on VLC_PLAYER_LOCK_NORMAL player".to_string(),
            ));
        }
        self.lock_depth = self.lock_depth.saturating_add(1);
        Ok(())
    }

    /// Releases the player lock (`vlc_player_Unlock`).
    pub fn unlock(&mut self) -> VlcResult<()> {
        if self.lock_depth == 0 {
            return Err(VlcError::Generic(
                "attempted unlock on unlocked vlc_player_t".to_string(),
            ));
        }
        self.lock_depth -= 1;
        Ok(())
    }

    /// Returns `true` if the player lock is currently held (`vlc_player_assert_locked`).
    pub fn is_locked(&self) -> bool {
        self.lock_depth > 0
    }

    /// Registers a player listener while locked (`vlc_player_AddListener`).
    pub fn add_listener(&mut self) -> VlcResult<vlc_player_listener_id> {
        if !self.is_locked() {
            return Err(VlcError::Generic(
                "player must be locked before adding a listener".to_string(),
            ));
        }
        let listener = vlc_player_listener_id {
            id: self.next_listener_id,
        };
        self.next_listener_id = self.next_listener_id.saturating_add(1);
        self.listeners.push(listener);
        Ok(listener)
    }

    /// Removes a previously registered player listener while locked (`vlc_player_RemoveListener`).
    pub fn remove_listener(&mut self, listener: vlc_player_listener_id) -> VlcResult<()> {
        if !self.is_locked() {
            return Err(VlcError::Generic(
                "player must be locked before removing a listener".to_string(),
            ));
        }
        if let Some(pos) = self.listeners.iter().position(|l| *l == listener) {
            self.listeners.remove(pos);
            Ok(())
        } else {
            Err(VlcError::NotFound(format!(
                "player listener {} not registered",
                listener.id
            )))
        }
    }

    /// Returns the parent object associated with this player, if any.
    pub fn parent(&self) -> Option<&vlc_object_t> {
        self.parent.as_ref()
    }

    /// Returns the configured lock type.
    pub fn lock_type(&self) -> VlcPlayerLockType {
        self.lock_type
    }

    /// Returns the number of active listeners.
    pub fn listener_count(&self) -> usize {
        self.listeners.len()
    }

    /// Returns the creation timestamp tick.
    pub fn created_at(&self) -> VlcTick {
        self.created_at
    }
}

/// Idiomatic Rust alias for [`vlc_player_t`].
pub type VlcPlayer = vlc_player_t;

/// Playlist handle (`typedef struct vlc_playlist vlc_playlist_t;`).
///
/// Holds the player instance and listener registration managed by
/// [`vlc_playlist_PlayerInit`] and [`vlc_playlist_PlayerDestroy`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct vlc_playlist_t {
    player: Option<vlc_player_t>,
    player_listener: Option<vlc_player_listener_id>,
    initialized: bool,
    last_error: Option<VlcError>,
}

impl vlc_playlist_t {
    /// Creates an uninitialized playlist handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` when the playlist's player has been initialized and not yet destroyed.
    pub fn is_initialized(&self) -> bool {
        self.initialized && self.player.is_some()
    }

    /// Returns an immutable reference to the owned player, if initialized.
    pub fn player(&self) -> Option<&vlc_player_t> {
        self.player.as_ref()
    }

    /// Returns a mutable reference to the owned player, if initialized.
    pub fn player_mut(&mut self) -> Option<&mut vlc_player_t> {
        self.player.as_mut()
    }

    /// Returns the active player listener ID, if registered.
    pub fn player_listener(&self) -> Option<vlc_player_listener_id> {
        self.player_listener
    }

    /// Returns the most recent initialization/destruction error, if any.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }
}

/// Idiomatic Rust alias for [`vlc_playlist_t`].
pub type VlcPlaylist = vlc_playlist_t;

/// Checked Rust version of [`vlc_playlist_PlayerInit`].
///
/// Creates a `vlc_player_t` with `VlcPlayerLockType::Normal`, locks it,
/// attaches the playlist's player listener, and unlocks it.
pub fn vlc_playlist_player_init(
    playlist: &mut vlc_playlist_t,
    parent: Option<&vlc_object_t>,
) -> VlcResult<()> {
    if playlist.initialized || playlist.player.is_some() {
        let err = VlcError::InvalidArg("playlist player is already initialized".to_string());
        playlist.last_error = Some(err.clone());
        return Err(err);
    }

    let mut player = vlc_player_t::new(parent.cloned(), VlcPlayerLockType::Normal);
    player.lock()?;

    let listener = match player.add_listener() {
        Ok(id) => id,
        Err(err) => {
            let _ = player.unlock();
            playlist.last_error = Some(err.clone());
            return Err(err);
        }
    };

    player.unlock()?;
    playlist.player = Some(player);
    playlist.player_listener = Some(listener);
    playlist.initialized = true;
    playlist.last_error = None;
    Ok(())
}

/// Checked Rust version of [`vlc_playlist_PlayerDestroy`].
///
/// Locks the player, removes the playlist's listener, unlocks it, and drops the player.
pub fn vlc_playlist_player_destroy(playlist: &mut vlc_playlist_t) -> VlcResult<()> {
    let mut player = match playlist.player.take() {
        Some(p) => p,
        None => {
            playlist.player_listener = None;
            playlist.initialized = false;
            return Err(VlcError::NoObj);
        }
    };

    let listener = playlist.player_listener.take();
    playlist.initialized = false;

    player.lock()?;
    if let Some(id) = listener {
        let remove_res = player.remove_listener(id);
        let unlock_res = player.unlock();
        remove_res?;
        unlock_res?;
    } else {
        player.unlock()?;
    }

    playlist.last_error = None;
    Ok(())
}

/// Initializes the player attached to `playlist` under `parent`.
///
/// Upstream signature: `bool vlc_playlist_PlayerInit(vlc_playlist_t *playlist, vlc_object_t *parent);`
pub fn vlc_playlist_PlayerInit(
    playlist: &mut vlc_playlist_t,
    parent: Option<&vlc_object_t>,
) -> bool {
    vlc_playlist_player_init(playlist, parent).is_ok()
}

/// Detaches the player listener and destroys the player owned by `playlist`.
///
/// Upstream signature: `void vlc_playlist_PlayerDestroy(vlc_playlist_t *playlist);`
pub fn vlc_playlist_PlayerDestroy(playlist: &mut vlc_playlist_t) {
    let _ = vlc_playlist_player_destroy(playlist);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_destroy_lifecycle() {
        assert!(VLC_PLAYLIST_PLAYER_H);

        let mut playlist = vlc_playlist_t::new();
        assert!(!playlist.is_initialized());
        assert!(playlist.player().is_none());

        let parent = vlc_object_t::with_name(42, "libvlc", "main-playlist");
        assert!(vlc_playlist_PlayerInit(&mut playlist, Some(&parent)));
        assert!(playlist.is_initialized());
        assert!(playlist.player_listener().is_some());

        let player = playlist.player().expect("player must exist after init");
        assert_eq!(player.parent(), Some(&parent));
        assert_eq!(player.lock_type(), VlcPlayerLockType::Normal);
        assert_eq!(player.listener_count(), 1);
        assert!(!player.is_locked());

        vlc_playlist_PlayerDestroy(&mut playlist);
        assert!(!playlist.is_initialized());
        assert!(playlist.player().is_none());
        assert!(playlist.player_listener().is_none());
        assert!(playlist.last_error().is_none());
    }

    #[test]
    fn init_without_parent_and_reject_double_init() {
        let mut playlist = VlcPlaylist::new();
        assert!(vlc_playlist_PlayerInit(&mut playlist, None));
        assert!(playlist.is_initialized());

        // Second init must fail without clobbering the active player.
        assert!(!vlc_playlist_PlayerInit(&mut playlist, None));
        assert!(matches!(playlist.last_error(), Some(VlcError::InvalidArg(_))));
        assert!(playlist.is_initialized());

        vlc_playlist_PlayerDestroy(&mut playlist);
        assert!(!playlist.is_initialized());
    }

    #[test]
    fn destroy_uninitialized_is_safe_and_reinit_works() {
        let mut playlist = VlcPlaylist::new();
        // C void destructor is safe to call cleanly; checked helper reports NoObj.
        assert_eq!(vlc_playlist_player_destroy(&mut playlist), Err(VlcError::NoObj));
        vlc_playlist_PlayerDestroy(&mut playlist);
        assert!(!playlist.is_initialized());

        // Can still initialize normally afterward.
        let parent = VlcObject::new(7, "playlist");
        assert!(vlc_playlist_PlayerInit(&mut playlist, Some(&parent)));
        assert!(playlist.is_initialized());
        vlc_playlist_PlayerDestroy(&mut playlist);
        assert!(!playlist.is_initialized());
    }

    #[test]
    fn player_lock_and_listener_invariants() {
        let mut player = VlcPlayer::new(None, VlcPlayerLockType::Normal);
        // Listener operations require holding the lock.
        assert!(player.add_listener().is_err());

        player.lock().expect("first lock succeeds");
        assert!(player.is_locked());
        // Normal lock rejects recursive acquisition.
        assert!(player.lock().is_err());

        let listener = player.add_listener().expect("listener added while locked");
        assert_eq!(player.listener_count(), 1);
        player.remove_listener(listener).expect("listener removed while locked");
        assert_eq!(player.listener_count(), 0);

        player.unlock().expect("unlock succeeds");
        assert!(!player.is_locked());
        assert!(player.unlock().is_err());
    }
}
