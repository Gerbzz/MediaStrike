//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_playlist.hpp`.
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream authors: Cyril Deguet <asmax@via.ecp.fr>,
//!                   Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later), and compatible with MediaStrike's LGPL-2.1-or-later /
//! GPL-2.0-or-later upstream VLC provenance.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type string for [`CmdPlaylistDel`].
pub const CMD_TYPE_PLAYLIST_DEL: &str = "playlist del";
/// Command type string for [`CmdPlaylistSort`].
pub const CMD_TYPE_PLAYLIST_SORT: &str = "playlist sort";
/// Command type string for [`CmdPlaylistNext`].
pub const CMD_TYPE_PLAYLIST_NEXT: &str = "playlist next";
/// Command type string for [`CmdPlaylistPrevious`].
pub const CMD_TYPE_PLAYLIST_PREVIOUS: &str = "playlist previous";
/// Command type string for [`CmdPlaylistFirst`].
pub const CMD_TYPE_PLAYLIST_FIRST: &str = "playlist first";
/// Command type string for [`CmdPlaylistRandom`].
pub const CMD_TYPE_PLAYLIST_RANDOM: &str = "playlist random";
/// Command type string for [`CmdPlaylistLoop`].
pub const CMD_TYPE_PLAYLIST_LOOP: &str = "playlist loop";
/// Command type string for [`CmdPlaylistRepeat`].
pub const CMD_TYPE_PLAYLIST_REPEAT: &str = "playlist repeat";
/// Command type string for [`CmdPlaylistLoad`].
pub const CMD_TYPE_PLAYLIST_LOAD: &str = "playlist load";
/// Command type string for [`CmdPlaylistSave`].
pub const CMD_TYPE_PLAYLIST_SAVE: &str = "playlist save";

/// Playback ordering mode mirroring `vlc_playlist_playback_order`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Playback repeat mode mirroring `vlc_playlist_playback_repeat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist export format module names used by `CmdPlaylistSave`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaylistExportFormat {
    Xspf,
    M3u,
    Html,
}

impl PlaylistExportFormat {
    /// Returns the VLC playlist export module name (`"export-*"`).
    pub const fn module_name(self) -> &'static str {
        match self {
            Self::Xspf => "export-xspf",
            Self::M3u => "export-m3u",
            Self::Html => "export-html",
        }
    }

    /// Detects the export format from a file path or name following upstream
    /// `CmdPlaylistSave::execute` substring rules (`.xsp`, `m3u`, `html`).
    pub fn from_filename(file: &str) -> VlcResult<Self> {
        if file.contains(".xsp") {
            Ok(Self::Xspf)
        } else if file.contains("m3u") {
            Ok(Self::M3u)
        } else if file.contains("html") {
            Ok(Self::Html)
        } else {
            Err(VlcError::Unsupported(format!(
                "did not recognise playlist export file type: {file}"
            )))
        }
    }
}

/// Entry stored inside [`PlaylistVarList`], mirroring `VarList::Elem_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VarListElem {
    pub text: String,
    pub selected: bool,
    pub playing: bool,
}

impl VarListElem {
    /// Creates a new list element with the given display string.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            selected: false,
            playing: false,
        }
    }

    /// Creates a new list element with explicit selection and playing flags.
    pub fn with_flags(text: impl Into<String>, selected: bool, playing: bool) -> Self {
        Self {
            text: text.into(),
            selected,
            playing,
        }
    }
}

/// Skins2 list variable model mirroring the subset of `VarList` used by [`CmdPlaylistDel`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PlaylistVarList {
    items: Vec<VarListElem>,
}

impl PlaylistVarList {
    /// Creates an empty `PlaylistVarList`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends an element to the list.
    pub fn add(&mut self, elem: VarListElem) {
        self.items.push(elem);
    }

    /// Removes all elements currently marked as selected (`VarList::delSelected`).
    pub fn del_selected(&mut self) -> usize {
        let before = self.items.len();
        self.items.retain(|elem| !elem.selected);
        before - self.items.len()
    }

    /// Removes all items from the list.
    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Returns the number of elements in the list.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the list contains no elements.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns an immutable slice of list elements.
    pub fn items(&self) -> &[VarListElem] {
        &self.items
    }

    /// Returns a mutable slice of list elements.
    pub fn items_mut(&mut self) -> &mut [VarListElem] {
        &mut self.items
    }
}

/// Minimal pure-Rust skins2 playlist state operated on by playlist commands.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SkinsPlaylist {
    pub items: Vec<String>,
    pub current_index: Option<usize>,
    pub playback_order: PlaylistPlaybackOrder,
    pub playback_repeat: PlaylistPlaybackRepeat,
    pub last_export: Option<(String, PlaylistExportFormat)>,
}

impl SkinsPlaylist {
    /// Creates an empty playlist with normal playback order and no repeat.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a media URI/path and returns its index.
    pub fn append_one(&mut self, media: impl Into<String>) -> usize {
        self.items.push(media.into());
        self.items.len() - 1
    }

    /// Starts playback at `index` if it is within bounds.
    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index < self.items.len() {
            self.current_index = Some(index);
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of range (len={})",
                self.items.len()
            )))
        }
    }

    /// Advances to the next item according to `playback_repeat`.
    pub fn next(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current_index = None;
            return None;
        }
        let next_idx = match self.current_index {
            None => Some(0),
            Some(i) if i + 1 < self.items.len() => Some(i + 1),
            Some(_) => match self.playback_repeat {
                PlaylistPlaybackRepeat::All => Some(0),
                PlaylistPlaybackRepeat::Current => self.current_index,
                PlaylistPlaybackRepeat::None => None,
            },
        };
        if next_idx.is_some() {
            self.current_index = next_idx;
        }
        next_idx
    }

    /// Moves to the previous item according to `playback_repeat`.
    pub fn prev(&mut self) -> Option<usize> {
        if self.items.is_empty() {
            self.current_index = None;
            return None;
        }
        let prev_idx = match self.current_index {
            None => Some(0),
            Some(i) if i > 0 => Some(i - 1),
            Some(_) => match self.playback_repeat {
                PlaylistPlaybackRepeat::All => Some(self.items.len() - 1),
                PlaylistPlaybackRepeat::Current => self.current_index,
                PlaylistPlaybackRepeat::None => None,
            },
        };
        if prev_idx.is_some() {
            self.current_index = prev_idx;
        }
        prev_idx
    }

    /// Sorts playlist items lexicographically while keeping `current_index` pointed
    /// at the currently selected media entry if present.
    pub fn sort(&mut self) {
        let current_media = self.current_index.and_then(|idx| self.items.get(idx).cloned());
        self.items.sort();
        if let Some(media) = current_media {
            self.current_index = self.items.iter().position(|item| item == &media);
        }
    }
}

/// Thread-safe handle to a [`PlaylistVarList`].
pub type SharedVarList = Arc<Mutex<PlaylistVarList>>;

/// Thread-safe handle to a [`SkinsPlaylist`].
pub type SharedPlaylist = Arc<Mutex<SkinsPlaylist>>;

/// Base trait for skins2 commands, mirroring `CmdGeneric` in `cmd_generic.hpp`.
pub trait CmdGeneric: Send + Sync {
    /// Executes the command.
    fn execute(&mut self) -> VlcResult<()>;

    /// Returns the static command type identifier string.
    fn get_type(&self) -> &'static str;

    /// During command queue reductions, checks whether this command can be removed.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Validates and normalizes a `file://` URI or local path, mirroring the
/// `vlc_uri2path` guard in `CmdPlaylistLoad::execute`.
pub fn uri_to_path(uri_or_path: &str) -> VlcResult<String> {
    if uri_or_path.is_empty() {
        return Err(VlcError::InvalidArg("empty playlist path".to_owned()));
    }
    if let Some(rest) = uri_or_path.strip_prefix("file://") {
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        if path_part.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "unable to load playlist {uri_or_path}"
            )));
        }
        return percent_decode(path_part);
    }
    Ok(uri_or_path.to_owned())
}

fn percent_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "malformed percent-encoding in {input}"
                )));
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in URI path: {e}")))
}

fn hex_val(byte: u8) -> VlcResult<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex digit in URI: {}",
            byte as char
        ))),
    }
}

fn lock_playlist(playlist: &SharedPlaylist) -> VlcResult<std::sync::MutexGuard<'_, SkinsPlaylist>> {
    playlist
        .lock()
        .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_owned()))
}

/// Command to delete the selected items from a list (`CmdPlaylistDel`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistDel {
    list: SharedVarList,
}

impl CmdPlaylistDel {
    /// Creates a new `CmdPlaylistDel` operating on `list`.
    pub fn new(list: SharedVarList) -> Self {
        Self { list }
    }

    /// Returns the underlying list handle.
    pub fn list(&self) -> &SharedVarList {
        &self.list
    }
}

impl CmdGeneric for CmdPlaylistDel {
    fn execute(&mut self) -> VlcResult<()> {
        let mut guard = self
            .list
            .lock()
            .map_err(|_| VlcError::Generic("var list mutex poisoned".to_owned()))?;
        guard.del_selected();
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_DEL
    }
}

/// Command to sort the playlist (`CmdPlaylistSort`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistSort {
    playlist: SharedPlaylist,
}

impl CmdPlaylistSort {
    /// Creates a new `CmdPlaylistSort` operating on `playlist`.
    pub fn new(playlist: SharedPlaylist) -> Self {
        Self { playlist }
    }
}

impl CmdGeneric for CmdPlaylistSort {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.sort();
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_SORT
    }
}

/// Command to jump to the next item (`CmdPlaylistNext`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistNext {
    playlist: SharedPlaylist,
}

impl CmdPlaylistNext {
    /// Creates a new `CmdPlaylistNext` operating on `playlist`.
    pub fn new(playlist: SharedPlaylist) -> Self {
        Self { playlist }
    }
}

impl CmdGeneric for CmdPlaylistNext {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.next();
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_NEXT
    }
}

/// Command to jump to the previous item (`CmdPlaylistPrevious`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistPrevious {
    playlist: SharedPlaylist,
}

impl CmdPlaylistPrevious {
    /// Creates a new `CmdPlaylistPrevious` operating on `playlist`.
    pub fn new(playlist: SharedPlaylist) -> Self {
        Self { playlist }
    }
}

impl CmdGeneric for CmdPlaylistPrevious {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.prev();
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_PREVIOUS
    }
}

/// Command to start the playlist from the first item (`CmdPlaylistFirst`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistFirst {
    playlist: SharedPlaylist,
}

impl CmdPlaylistFirst {
    /// Creates a new `CmdPlaylistFirst` operating on `playlist`.
    pub fn new(playlist: SharedPlaylist) -> Self {
        Self { playlist }
    }
}

impl CmdGeneric for CmdPlaylistFirst {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        if !pl.items.is_empty() {
            pl.play_at(0)?;
        }
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_FIRST
    }
}

/// Command to set the random state (`CmdPlaylistRandom`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistRandom {
    playlist: SharedPlaylist,
    value: bool,
}

impl CmdPlaylistRandom {
    /// Creates a new `CmdPlaylistRandom` with target random flag `value`.
    pub fn new(playlist: SharedPlaylist, value: bool) -> Self {
        Self { playlist, value }
    }

    /// Returns the configured random state.
    pub fn value(&self) -> bool {
        self.value
    }
}

impl CmdGeneric for CmdPlaylistRandom {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.playback_order = if self.value {
            PlaylistPlaybackOrder::Random
        } else {
            PlaylistPlaybackOrder::Normal
        };
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_RANDOM
    }
}

/// Command to set the loop state (`CmdPlaylistLoop`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistLoop {
    playlist: SharedPlaylist,
    value: bool,
}

impl CmdPlaylistLoop {
    /// Creates a new `CmdPlaylistLoop` with target loop flag `value`.
    pub fn new(playlist: SharedPlaylist, value: bool) -> Self {
        Self { playlist, value }
    }

    /// Returns the configured loop state.
    pub fn value(&self) -> bool {
        self.value
    }
}

impl CmdGeneric for CmdPlaylistLoop {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.playback_repeat = if self.value {
            PlaylistPlaybackRepeat::All
        } else {
            PlaylistPlaybackRepeat::None
        };
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_LOOP
    }
}

/// Command to set the repeat-current state (`CmdPlaylistRepeat`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistRepeat {
    playlist: SharedPlaylist,
    value: bool,
}

impl CmdPlaylistRepeat {
    /// Creates a new `CmdPlaylistRepeat` with target repeat flag `value`.
    pub fn new(playlist: SharedPlaylist, value: bool) -> Self {
        Self { playlist, value }
    }

    /// Returns the configured repeat state.
    pub fn value(&self) -> bool {
        self.value
    }
}

impl CmdGeneric for CmdPlaylistRepeat {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = lock_playlist(&self.playlist)?;
        pl.playback_repeat = if self.value {
            PlaylistPlaybackRepeat::Current
        } else {
            PlaylistPlaybackRepeat::None
        };
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_REPEAT
    }
}

/// Command to load a playlist (`CmdPlaylistLoad`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistLoad {
    playlist: SharedPlaylist,
    file: String,
}

impl CmdPlaylistLoad {
    /// Creates a new `CmdPlaylistLoad` targeting `file`.
    pub fn new(playlist: SharedPlaylist, file: impl Into<String>) -> Self {
        Self {
            playlist,
            file: file.into(),
        }
    }

    /// Returns the configured playlist file or URI.
    pub fn file(&self) -> &str {
        &self.file
    }
}

impl CmdGeneric for CmdPlaylistLoad {
    fn execute(&mut self) -> VlcResult<()> {
        let _validated_path = uri_to_path(&self.file)?;
        let mut pl = lock_playlist(&self.playlist)?;
        let idx = pl.append_one(self.file.clone());
        pl.play_at(idx)?;
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_LOAD
    }
}

/// Command to save a playlist (`CmdPlaylistSave`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistSave {
    playlist: SharedPlaylist,
    file: String,
}

impl CmdPlaylistSave {
    /// Creates a new `CmdPlaylistSave` targeting `file`.
    pub fn new(playlist: SharedPlaylist, file: impl Into<String>) -> Self {
        Self {
            playlist,
            file: file.into(),
        }
    }

    /// Returns the configured playlist output file.
    pub fn file(&self) -> &str {
        &self.file
    }
}

impl CmdGeneric for CmdPlaylistSave {
    fn execute(&mut self) -> VlcResult<()> {
        let format = PlaylistExportFormat::from_filename(&self.file)?;
        let mut pl = lock_playlist(&self.playlist)?;
        pl.last_export = Some((self.file.clone(), format));
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        CMD_TYPE_PLAYLIST_SAVE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_types_match_upstream() {
        let list = Arc::new(Mutex::new(PlaylistVarList::new()));
        let pl = Arc::new(Mutex::new(SkinsPlaylist::new()));

        let commands: Vec<(Box<dyn CmdGeneric>, &str)> = vec![
            (Box::new(CmdPlaylistDel::new(Arc::clone(&list))), "playlist del"),
            (Box::new(CmdPlaylistSort::new(Arc::clone(&pl))), "playlist sort"),
            (Box::new(CmdPlaylistNext::new(Arc::clone(&pl))), "playlist next"),
            (Box::new(CmdPlaylistPrevious::new(Arc::clone(&pl))), "playlist previous"),
            (Box::new(CmdPlaylistFirst::new(Arc::clone(&pl))), "playlist first"),
            (Box::new(CmdPlaylistRandom::new(Arc::clone(&pl), true)), "playlist random"),
            (Box::new(CmdPlaylistLoop::new(Arc::clone(&pl), true)), "playlist loop"),
            (Box::new(CmdPlaylistRepeat::new(Arc::clone(&pl), true)), "playlist repeat"),
            (Box::new(CmdPlaylistLoad::new(Arc::clone(&pl), "file:///music/a.m3u")), "playlist load"),
            (Box::new(CmdPlaylistSave::new(Arc::clone(&pl), "out.xspf")), "playlist save"),
        ];

        for (cmd, expected_type) in commands {
            assert_eq!(cmd.get_type(), expected_type);
        }
    }

    #[test]
    fn test_cmd_playlist_del_removes_selected_only() {
        let list = Arc::new(Mutex::new(PlaylistVarList::new()));
        {
            let mut guard = list.lock().unwrap();
            guard.add(VarListElem::with_flags("Track 1", false, false));
            guard.add(VarListElem::with_flags("Track 2", true, false));
            guard.add(VarListElem::with_flags("Track 3", true, true));
            guard.add(VarListElem::with_flags("Track 4", false, false));
        }

        let mut cmd = CmdPlaylistDel::new(Arc::clone(&list));
        cmd.execute().unwrap();

        let guard = list.lock().unwrap();
        let remaining: Vec<&str> = guard.items().iter().map(|e| e.text.as_str()).collect();
        assert_eq!(remaining, vec!["Track 1", "Track 4"]);
    }

    #[test]
    fn test_playlist_navigation_modes_and_sort() {
        let pl = Arc::new(Mutex::new(SkinsPlaylist::new()));

        CmdPlaylistLoad::new(Arc::clone(&pl), "file:///media/c%20song.mp3")
            .execute()
            .unwrap();
        CmdPlaylistLoad::new(Arc::clone(&pl), "file:///media/a_song.mp3")
            .execute()
            .unwrap();
        CmdPlaylistLoad::new(Arc::clone(&pl), "file:///media/b_song.mp3")
            .execute()
            .unwrap();

        assert_eq!(pl.lock().unwrap().current_index, Some(2));

        CmdPlaylistSort::new(Arc::clone(&pl)).execute().unwrap();
        {
            let guard = pl.lock().unwrap();
            assert_eq!(
                guard.items,
                vec![
                    "file:///media/a_song.mp3",
                    "file:///media/b_song.mp3",
                    "file:///media/c%20song.mp3",
                ]
            );
            assert_eq!(guard.current_index, Some(1));
        }

        CmdPlaylistFirst::new(Arc::clone(&pl)).execute().unwrap();
        assert_eq!(pl.lock().unwrap().current_index, Some(0));

        CmdPlaylistLoop::new(Arc::clone(&pl), true).execute().unwrap();
        CmdPlaylistPrevious::new(Arc::clone(&pl)).execute().unwrap();
        assert_eq!(pl.lock().unwrap().current_index, Some(2));

        CmdPlaylistNext::new(Arc::clone(&pl)).execute().unwrap();
        assert_eq!(pl.lock().unwrap().current_index, Some(0));

        CmdPlaylistRandom::new(Arc::clone(&pl), true).execute().unwrap();
        assert_eq!(pl.lock().unwrap().playback_order, PlaylistPlaybackOrder::Random);

        CmdPlaylistRepeat::new(Arc::clone(&pl), true).execute().unwrap();
        assert_eq!(pl.lock().unwrap().playback_repeat, PlaylistPlaybackRepeat::Current);

        CmdPlaylistRepeat::new(Arc::clone(&pl), false).execute().unwrap();
        assert_eq!(pl.lock().unwrap().playback_repeat, PlaylistPlaybackRepeat::None);
    }

    #[test]
    fn test_cmd_playlist_save_and_uri_validation() {
        let pl = Arc::new(Mutex::new(SkinsPlaylist::new()));

        CmdPlaylistSave::new(Arc::clone(&pl), "/tmp/my.xspf")
            .execute()
            .unwrap();
        assert_eq!(
            pl.lock().unwrap().last_export,
            Some(("/tmp/my.xspf".to_owned(), PlaylistExportFormat::Xspf))
        );

        CmdPlaylistSave::new(Arc::clone(&pl), "playlist.m3u8")
            .execute()
            .unwrap();
        assert_eq!(
            pl.lock().unwrap().last_export.as_ref().map(|(_, f)| f.module_name()),
            Some("export-m3u")
        );

        CmdPlaylistSave::new(Arc::clone(&pl), "index.html")
            .execute()
            .unwrap();
        assert_eq!(
            pl.lock().unwrap().last_export.as_ref().map(|(_, f)| f.module_name()),
            Some("export-html")
        );

        let err = CmdPlaylistSave::new(Arc::clone(&pl), "playlist.txt")
            .execute()
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let bad_load = CmdPlaylistLoad::new(Arc::clone(&pl), "file://")
            .execute()
            .unwrap_err();
        assert!(matches!(bad_load, VlcError::InvalidArg(_)));
    }
}
