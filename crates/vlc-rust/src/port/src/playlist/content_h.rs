//! Pure-Rust port of `videolan/vlc` `src/playlist/content.h`.
//!
//! Provenance: Upstream `src/playlist/content.h` (Copyright (C) 2018 VLC authors and VideoLAN),
//! licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Pure-Rust representation of `input_item_t` forward-declared in `src/playlist/content.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new input item with the given URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Creates a new input item with an explicit duration tick value.
    pub fn with_duration(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
        }
    }
}

/// C typedef alias mirroring `typedef struct input_item_t input_item_t;`.
pub type input_item_t = InputItem;

/// Entry stored inside `VlcPlaylist`, binding a unique playlist ID to an `InputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPlaylistItem {
    pub id: u64,
    pub media: InputItem,
}

impl VlcPlaylistItem {
    /// Creates a playlist item with the given unique identifier and media.
    pub fn new(id: u64, media: InputItem) -> Self {
        Self { id, media }
    }
}

/// Pure-Rust representation of `vlc_playlist_t` forward-declared in `src/playlist/content.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPlaylist {
    pub items: Vec<VlcPlaylistItem>,
    pub current: Option<usize>,
    pub idgen: u64,
}

/// C typedef alias mirroring `typedef struct vlc_playlist vlc_playlist_t;`.
pub type vlc_playlist_t = VlcPlaylist;

impl VlcPlaylist {
    /// Creates an empty playlist.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of items in the playlist.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the playlist contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns a reference to the currently selected item, if valid.
    pub fn current_item(&self) -> Option<&VlcPlaylistItem> {
        self.current.and_then(|idx| self.items.get(idx))
    }

    /// Allocates the next monotonic playlist item ID.
    fn next_id(&mut self) -> u64 {
        let id = self.idgen;
        self.idgen = self.idgen.wrapping_add(1);
        id
    }

    /// Appends an `InputItem` to the end of the playlist and returns its assigned ID.
    pub fn push(&mut self, media: InputItem) -> u64 {
        let id = self.next_id();
        self.items.push(VlcPlaylistItem::new(id, media));
        id
    }

    /// Releases and clears all items from the playlist (`vlc_playlist_ClearItems`).
    pub fn clear_items(&mut self) {
        self.items.clear();
    }

    /// Expands the item at `index` by replacing it with `media` (`vlc_playlist_Expand`).
    ///
    /// - If `media` is empty, the item at `index` is removed and `current` is adjusted.
    /// - If `media` has 1 or more items, the item at `index` is replaced by `media[0]` and
    ///   any remaining items (`media[1..]`) are inserted immediately after `index`.
    pub fn expand(&mut self, index: usize, media: &[InputItem]) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist expand index {index} out of bounds (len={})",
                self.items.len()
            )));
        }

        if media.is_empty() {
            self.items.remove(index);
            if let Some(cur) = self.current {
                if cur == index {
                    self.current = if index < self.items.len() {
                        Some(index)
                    } else {
                        None
                    };
                } else if cur > index {
                    self.current = Some(cur - 1);
                }
            }
            return Ok(());
        }

        let first_id = self.next_id();
        self.items[index] = VlcPlaylistItem::new(first_id, media[0].clone());

        if media.len() > 1 {
            let extra_count = media.len() - 1;
            let mut extra_items = Vec::with_capacity(extra_count);
            for item_media in &media[1..] {
                let id = self.next_id();
                extra_items.push(VlcPlaylistItem::new(id, item_media.clone()));
            }
            self.items.splice((index + 1)..(index + 1), extra_items);

            if let Some(cur) = self.current {
                if cur > index {
                    self.current = Some(cur + extra_count);
                }
            }
        }

        Ok(())
    }
}

/// Trait abstracting the playlist content operations declared in `src/playlist/content.h`.
pub trait PlaylistContentOps {
    /// Clears all items held by the playlist (called during playlist teardown).
    fn clear_items(&mut self);

    /// Replaces the item at `index` with the supplied `media` slice.
    fn expand(&mut self, index: usize, media: &[InputItem]) -> VlcResult<()>;
}

impl PlaylistContentOps for VlcPlaylist {
    fn clear_items(&mut self) {
        VlcPlaylist::clear_items(self);
    }

    fn expand(&mut self, index: usize, media: &[InputItem]) -> VlcResult<()> {
        VlcPlaylist::expand(self, index, media)
    }
}

/// Clears all items from `playlist`.
///
/// Mirrors `void vlc_playlist_ClearItems(vlc_playlist_t *playlist);` in `src/playlist/content.h`.
pub fn vlc_playlist_ClearItems(playlist: &mut vlc_playlist_t) {
    playlist.clear_items();
}

/// Expands the item at `index` by replacing it with `media`.
///
/// Mirrors `int vlc_playlist_Expand(vlc_playlist_t *playlist, size_t index, input_item_t *const media[], size_t count);`
/// in `src/playlist/content.h`.
pub fn vlc_playlist_Expand(
    playlist: &mut vlc_playlist_t,
    index: usize,
    media: &[input_item_t],
) -> VlcResult<()> {
    playlist.expand(index, media)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_items_removes_all_entries() {
        let mut pl = VlcPlaylist::new();
        pl.push(InputItem::new("file:///a.mp4", "A"));
        pl.push(InputItem::new("file:///b.mp4", "B"));
        assert_eq!(pl.len(), 2);

        vlc_playlist_ClearItems(&mut pl);
        assert!(pl.is_empty());
        assert_eq!(pl.len(), 0);
        assert!(pl.current_item().is_none());
    }

    #[test]
    fn expand_replaces_and_inserts_subitems_and_shifts_current() {
        let mut pl = VlcPlaylist::new();
        pl.push(InputItem::new("file:///folder", "Folder"));
        pl.push(InputItem::new("file:///tail.mkv", "Tail"));
        pl.current = Some(1);

        let subitems = [
            InputItem::with_duration("file:///folder/01.mkv", "01", vlc_tick_from_sec(10)),
            InputItem::with_duration("file:///folder/02.mkv", "02", vlc_tick_from_sec(20)),
            InputItem::with_duration("file:///folder/03.mkv", "03", vlc_tick_from_sec(30)),
        ];

        vlc_playlist_Expand(&mut pl, 0, &subitems).expect("expand should succeed");

        let names: Vec<&str> = pl.items.iter().map(|i| i.media.name.as_str()).collect();
        assert_eq!(names, vec!["01", "02", "03", "Tail"]);
        assert_eq!(pl.current, Some(3));
        assert_eq!(pl.current_item().unwrap().media.name, "Tail");
    }

    #[test]
    fn expand_empty_removes_target_and_updates_current() {
        let mut pl = VlcPlaylist::new();
        pl.push(InputItem::new("file:///one.mp3", "One"));
        pl.push(InputItem::new("file:///two.mp3", "Two"));
        pl.current = Some(0);

        vlc_playlist_Expand(&mut pl, 0, &[]).expect("empty expand should remove item");
        assert_eq!(pl.len(), 1);
        assert_eq!(pl.items[0].media.name, "Two");
        assert_eq!(pl.current, Some(0));

        vlc_playlist_Expand(&mut pl, 0, &[]).expect("removing last item clears current");
        assert!(pl.is_empty());
        assert_eq!(pl.current, None);
    }

    #[test]
    fn expand_out_of_bounds_returns_invalid_arg() {
        let mut pl = VlcPlaylist::new();
        pl.push(InputItem::new("file:///only.mp4", "Only"));

        let err = vlc_playlist_Expand(&mut pl, 1, &[]).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(pl.len(), 1);
    }
}
