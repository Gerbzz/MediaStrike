//! Pure-Rust port of `videolan/vlc` `src/playlist/control.h`.
//!
//! Upstream provenance:
//! - Source file: `src/playlist/control.h`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the internal playlist playback-control interface for
//! `vlc_playlist_t`: computing `has_prev` / `has_next` navigation state,
//! applying the current media item to the player, and updating the pre-queued
//! next media item.

use crate::prelude::*;

/// Playlist repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Action taken when the current media stops (`enum vlc_playlist_media_stopped_action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistMediaStoppedAction {
    #[default]
    Continue,
    Stop,
    Exit,
}

/// Lightweight media entry tracked by the playlist control layer.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylistMediaItem {
    pub id: u64,
    pub uri: String,
    pub meta: VlcMeta,
}

impl VlcPlaylistMediaItem {
    /// Creates a new playlist media item with the given identifier and URI.
    pub fn new(id: u64, uri: impl Into<String>) -> Self {
        Self {
            id,
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Randomizer navigation snapshot for random playback order.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylistRandomizerView {
    pub has_prev: bool,
    pub has_next: bool,
    pub next_index: Option<usize>,
}

/// Safe Rust representation of the forward-declared `vlc_playlist_t`
/// control state required by `src/playlist/control.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcPlaylist {
    pub items: Vec<VlcPlaylistMediaItem>,
    pub current: Option<usize>,
    pub has_prev: bool,
    pub has_next: bool,
    pub repeat: VlcPlaylistPlaybackRepeat,
    pub order: VlcPlaylistPlaybackOrder,
    pub stopped_action: VlcPlaylistMediaStoppedAction,
    pub randomizer: VlcPlaylistRandomizerView,
    pub current_media: Option<VlcPlaylistMediaItem>,
    pub next_media: Option<VlcPlaylistMediaItem>,
}

/// Upstream C alias matching `typedef struct vlc_playlist vlc_playlist_t;`.
pub type vlc_playlist_t = VlcPlaylist;

/// Internal playlist control contract declared by `src/playlist/control.h`.
pub trait VlcPlaylistControl {
    /// Computes whether a previous item is available under the current order
    /// and repeat settings (`vlc_playlist_ComputeHasPrev`).
    fn compute_has_prev(&self) -> bool;

    /// Computes whether a next item is available under the current order
    /// and repeat settings (`vlc_playlist_ComputeHasNext`).
    fn compute_has_next(&self) -> bool;

    /// Sets the player's current media from playlist item `index`, or clears it
    /// when `index == -1` (`vlc_playlist_SetCurrentMedia`).
    fn set_current_media(&mut self, index: isize) -> VlcResult<()>;

    /// Updates the player's queued next media according to the stopped action,
    /// repeat mode, and playback order (`vlc_playlist_UpdateNextMedia`).
    fn update_next_media(&mut self);
}

impl VlcPlaylist {
    /// Creates an empty playlist with default control settings.
    pub fn new(items: Vec<VlcPlaylistMediaItem>) -> Self {
        let mut playlist = Self {
            items,
            ..Self::default()
        };
        playlist.refresh_navigation_flags();
        playlist
    }

    /// Recomputes cached `has_prev` and `has_next` flags.
    pub fn refresh_navigation_flags(&mut self) {
        self.has_prev = self.compute_has_prev();
        self.has_next = self.compute_has_next();
    }

    fn normal_order_has_prev(&self) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        if self.repeat == VlcPlaylistPlaybackRepeat::All {
            return !self.items.is_empty();
        }
        current > 0
    }

    fn normal_order_has_next(&self) -> bool {
        if self.repeat == VlcPlaylistPlaybackRepeat::All {
            return !self.items.is_empty();
        }
        match self.current {
            None => !self.items.is_empty(),
            Some(idx) => idx.checked_add(1).is_some_and(|next| next < self.items.len()),
        }
    }

    fn normal_order_next_index(&self) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        match self.repeat {
            VlcPlaylistPlaybackRepeat::None | VlcPlaylistPlaybackRepeat::Current => {
                let next = match self.current {
                    Some(idx) => idx.checked_add(1)?,
                    None => 0,
                };
                (next < self.items.len()).then_some(next)
            }
            VlcPlaylistPlaybackRepeat::All => {
                let next = match self.current {
                    Some(idx) => (idx % self.items.len() + 1) % self.items.len(),
                    None => 0,
                };
                Some(next)
            }
        }
    }

    fn random_order_has_prev(&self) -> bool {
        self.randomizer.has_prev
    }

    fn random_order_has_next(&self) -> bool {
        if self.repeat == VlcPlaylistPlaybackRepeat::All {
            return !self.items.is_empty();
        }
        self.randomizer.has_next
    }

    fn get_next_index(&self) -> Option<usize> {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => self.normal_order_next_index(),
            VlcPlaylistPlaybackOrder::Random => self
                .randomizer
                .next_index
                .filter(|&idx| idx < self.items.len()),
        }
    }

    fn get_next_media_index(&self) -> Option<usize> {
        if self.repeat == VlcPlaylistPlaybackRepeat::Current {
            return self.current.filter(|&idx| idx < self.items.len());
        }
        if !self.compute_has_next() {
            return None;
        }
        self.get_next_index()
    }
}

impl VlcPlaylistControl for VlcPlaylist {
    fn compute_has_prev(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => self.normal_order_has_prev(),
            VlcPlaylistPlaybackOrder::Random => self.random_order_has_prev(),
        }
    }

    fn compute_has_next(&self) -> bool {
        match self.order {
            VlcPlaylistPlaybackOrder::Normal => self.normal_order_has_next(),
            VlcPlaylistPlaybackOrder::Random => self.random_order_has_next(),
        }
    }

    fn set_current_media(&mut self, index: isize) -> VlcResult<()> {
        if index == -1 {
            self.current_media = None;
            return Ok(());
        }
        if index < -1 {
            return Err(VlcError::InvalidArg(format!(
                "invalid playlist index {index}"
            )));
        }
        let idx = index as usize;
        let Some(item) = self.items.get(idx) else {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {idx} out of bounds (len={})",
                self.items.len()
            )));
        };
        self.current_media = Some(item.clone());
        Ok(())
    }

    fn update_next_media(&mut self) {
        let next = match self.stopped_action {
            VlcPlaylistMediaStoppedAction::Continue | VlcPlaylistMediaStoppedAction::Exit => {
                self.get_next_media_index()
                    .and_then(|idx| self.items.get(idx).cloned())
            }
            VlcPlaylistMediaStoppedAction::Stop => None,
        };
        self.next_media = next;
    }
}

/// Computes whether the playlist has a previous item (`vlc_playlist_ComputeHasPrev`).
pub fn vlc_playlist_ComputeHasPrev<P: VlcPlaylistControl>(playlist: &P) -> bool {
    playlist.compute_has_prev()
}

/// Computes whether the playlist has a next item (`vlc_playlist_ComputeHasNext`).
pub fn vlc_playlist_ComputeHasNext<P: VlcPlaylistControl>(playlist: &P) -> bool {
    playlist.compute_has_next()
}

/// Sets the player's current media from playlist item `index` (`-1` clears it)
/// (`vlc_playlist_SetCurrentMedia`).
pub fn vlc_playlist_SetCurrentMedia<P: VlcPlaylistControl>(
    playlist: &mut P,
    index: isize,
) -> VlcResult<()> {
    playlist.set_current_media(index)
}

/// Updates the player's queued next media (`vlc_playlist_UpdateNextMedia`).
pub fn vlc_playlist_UpdateNextMedia<P: VlcPlaylistControl>(playlist: &mut P) {
    playlist.update_next_media();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items(count: usize) -> Vec<VlcPlaylistMediaItem> {
        (0..count)
            .map(|i| VlcPlaylistMediaItem::new(i as u64 + 1, format!("file:///track_{i}.mp3")))
            .collect()
    }

    #[test]
    fn compute_has_prev_and_next_normal_order() {
        let mut pl = vlc_playlist_t::new(sample_items(3));
        assert!(!vlc_playlist_ComputeHasPrev(&pl));
        assert!(vlc_playlist_ComputeHasNext(&pl));

        pl.current = Some(0);
        assert!(!vlc_playlist_ComputeHasPrev(&pl));
        assert!(vlc_playlist_ComputeHasNext(&pl));

        pl.current = Some(1);
        assert!(vlc_playlist_ComputeHasPrev(&pl));
        assert!(vlc_playlist_ComputeHasNext(&pl));

        pl.current = Some(2);
        assert!(vlc_playlist_ComputeHasPrev(&pl));
        assert!(!vlc_playlist_ComputeHasNext(&pl));

        pl.repeat = VlcPlaylistPlaybackRepeat::All;
        assert!(vlc_playlist_ComputeHasPrev(&pl));
        assert!(vlc_playlist_ComputeHasNext(&pl));
    }

    #[test]
    fn set_current_media_selects_clears_and_rejects_invalid() {
        let mut pl = vlc_playlist_t::new(sample_items(2));

        assert_eq!(vlc_playlist_SetCurrentMedia(&mut pl, 1), Ok(()));
        assert_eq!(
            pl.current_media.as_ref().map(|m| m.uri.as_str()),
            Some("file:///track_1.mp3")
        );

        assert_eq!(vlc_playlist_SetCurrentMedia(&mut pl, -1), Ok(()));
        assert_eq!(pl.current_media, None);

        assert!(matches!(
            vlc_playlist_SetCurrentMedia(&mut pl, -2),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_playlist_SetCurrentMedia(&mut pl, 5),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn update_next_media_respects_repeat_and_stopped_action() {
        let mut pl = vlc_playlist_t::new(sample_items(3));
        pl.current = Some(1);

        vlc_playlist_UpdateNextMedia(&mut pl);
        assert_eq!(
            pl.next_media.as_ref().map(|m| m.id),
            Some(3)
        );

        pl.repeat = VlcPlaylistPlaybackRepeat::Current;
        vlc_playlist_UpdateNextMedia(&mut pl);
        assert_eq!(
            pl.next_media.as_ref().map(|m| m.id),
            Some(2)
        );

        pl.stopped_action = VlcPlaylistMediaStoppedAction::Stop;
        vlc_playlist_UpdateNextMedia(&mut pl);
        assert_eq!(pl.next_media, None);
    }

    #[test]
    fn empty_and_random_order_edge_cases() {
        let mut empty = vlc_playlist_t::new(Vec::new());
        empty.repeat = VlcPlaylistPlaybackRepeat::All;
        assert!(!vlc_playlist_ComputeHasPrev(&empty));
        assert!(!vlc_playlist_ComputeHasNext(&empty));
        vlc_playlist_UpdateNextMedia(&mut empty);
        assert_eq!(empty.next_media, None);

        let mut random_pl = vlc_playlist_t::new(sample_items(3));
        random_pl.order = VlcPlaylistPlaybackOrder::Random;
        random_pl.randomizer = VlcPlaylistRandomizerView {
            has_prev: true,
            has_next: true,
            next_index: Some(0),
        };
        assert!(vlc_playlist_ComputeHasPrev(&random_pl));
        assert!(vlc_playlist_ComputeHasNext(&random_pl));
        vlc_playlist_UpdateNextMedia(&mut random_pl);
        assert_eq!(random_pl.next_media.as_ref().map(|m| m.id), Some(1));
    }
}
