//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/playlist/playlist_common.hpp`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Arc;

/// Forward-declared opaque playlist handle (`struct vlc_playlist` / `vlc_playlist_t`).
///
/// Mirrors the C forward declaration `typedef struct vlc_playlist vlc_playlist_t;`
/// used as a lightweight handle inside Qt metatype wrappers.
#[derive(Debug, Default)]
pub struct VlcPlaylist {
    _private: (),
}

impl VlcPlaylist {
    /// Creates a new opaque `VlcPlaylist` instance.
    pub const fn new() -> Self {
        Self { _private: () }
    }
}

/// C-compatible type alias matching upstream `vlc_playlist_t`.
#[allow(non_camel_case_types)]
pub type vlc_playlist_t = VlcPlaylist;

/// Qt metatype wrapper around a nullable playlist handle (`class Playlist`).
///
/// Mirrors `Playlist` from `playlist_common.hpp` (default-constructible,
/// cloneable, `Send + Sync` for Qt queued metatype dispatch, holding a
/// nullable handle `m_playlist`).
#[derive(Debug, Clone, Default)]
pub struct Playlist {
    /// Nullable handle to the underlying `vlc_playlist_t`.
    pub m_playlist: Option<Arc<VlcPlaylist>>,
}

impl Playlist {
    /// Constructs a `Playlist` wrapper from an optional `VlcPlaylist` handle.
    pub fn new(playlist: Option<Arc<VlcPlaylist>>) -> Self {
        Self {
            m_playlist: playlist,
        }
    }

    /// Constructs a non-null `Playlist` wrapper from an `Arc<VlcPlaylist>`.
    pub fn from_playlist(playlist: Arc<VlcPlaylist>) -> Self {
        Self {
            m_playlist: Some(playlist),
        }
    }

    /// Returns `true` if `m_playlist` is `None` (equivalent to `nullptr`).
    pub fn is_null(&self) -> bool {
        self.m_playlist.is_none()
    }

    /// Returns a shared reference to the underlying `VlcPlaylist`, if present.
    pub fn as_playlist(&self) -> Option<&VlcPlaylist> {
        self.m_playlist.as_deref()
    }
}

impl PartialEq for Playlist {
    fn eq(&self, other: &Self) -> bool {
        match (&self.m_playlist, &other.m_playlist) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for Playlist {}

impl From<Arc<VlcPlaylist>> for Playlist {
    fn from(playlist: Arc<VlcPlaylist>) -> Self {
        Self::from_playlist(playlist)
    }
}

impl From<Option<Arc<VlcPlaylist>>> for Playlist {
    fn from(playlist: Option<Arc<VlcPlaylist>>) -> Self {
        Self::new(playlist)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_playlist_is_null() {
        let p = Playlist::default();
        assert!(p.is_null());
        assert!(p.m_playlist.is_none());
        assert!(p.as_playlist().is_none());
    }

    #[test]
    fn playlist_wraps_and_clones_handle_identity() {
        let raw: Arc<vlc_playlist_t> = Arc::new(VlcPlaylist::new());
        let p1 = Playlist::from_playlist(Arc::clone(&raw));
        let p2 = p1.clone();

        assert!(!p1.is_null());
        assert!(p1.as_playlist().is_some());
        assert_eq!(p1, p2);

        let other: Arc<vlc_playlist_t> = Arc::new(VlcPlaylist::new());
        let p3 = Playlist::from(other);
        assert_ne!(p1, p3);
        assert_ne!(p1, Playlist::default());
    }

    #[test]
    fn playlist_is_send_and_sync_metatype_ready() {
        fn assert_metatype<T: Default + Clone + Send + Sync + 'static>() {}
        assert_metatype::<Playlist>();

        let p_none = Playlist::from(None);
        assert_eq!(p_none, Playlist::new(None));
    }
}
